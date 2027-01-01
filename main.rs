//! Linux broker for quartz applications.
mod files;
mod gem;
mod media;
mod profile;
mod udp;
mod volume;
mod worker;

use composition::{Job, Outcome, SLOTS};
use libquartz::{BLOCK, INVALID, READ, WRITE};
use std::io::{self, Read, Write};
use std::process::{Command, Stdio};

unsafe extern "C" {
    fn memfd_create(name: *const i8, flags: u32) -> i32;
    fn mmap(addr: usize, size: usize, prot: i32, flags: i32, fd: i32, offset: i64) -> isize;
}

fn output(bytes: &[u8]) -> i32 {
    io::stdout()
        .write_all(bytes)
        .map_or(libquartz::GONE, |_| bytes.len() as i32)
}

const SNAPSHOT_LIMIT: usize = 768 * 1024 * 1024;

fn bounded_plan(path: &str) -> io::Result<Vec<u8>> {
    gem::bounded(std::fs::File::open(path)?, 8192)
}

fn main() -> io::Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let (bundle, volume, destination, parts) = match args.as_slice() {
        [cmd, ..] if cmd == "--worker" => worker::start(),
        [cmd, path] if cmd == "--desktop" => {
            let app = gem::portable::Volume::open(path)?;
            return execute(vec![b"display console\n".to_vec(), app.main()?], None, None);
        }
        [cmd, rest @ ..] if cmd == "profile" => return profile::command(rest),
        [cmd, op, parts @ ..] if cmd == "gem" && op == "run" => (true, None, None, parts),
        [cmd, rest @ ..] if cmd == "gem" => return gem::command(rest),
        [flag, volume, cmd, session, app, plan, asset]
            if flag == "--volume" && matches!(cmd.as_str(), "--packed" | "--mount") =>
        {
            let disk = gem::portable::Volume::open(app)?;
            let mut data = vec![bounded_plan(session)?, disk.main()?, bounded_plan(plan)?];
            let used: usize = data.iter().map(Vec::len).sum();
            if !composition::gem::asset(asset) || used > SNAPSHOT_LIMIT {
                return Err(io::Error::other("invalid packed launch"));
            }
            if cmd == "--mount" {
                let parts = [&data[0][..], &data[1], &data[2]];
                std::process::exit(disk.mount(asset, volume, &parts)? as i32);
            }
            data.push(disk.entry("assets/", asset, SNAPSHOT_LIMIT - used)?);
            return execute(data, Some(volume), None);
        }
        [flag, path, parts @ ..] if flag == "--volume" => (false, Some(path), None, parts),
        [flag, path, parts @ ..] if flag == "--publish" => {
            (false, None, Some(std::path::Path::new(path)), parts)
        }
        parts => (false, None, None, parts),
    };
    if !(2..=32).contains(&parts.len()) {
        return Err(io::Error::other(
            "runner PLAN GEM [DOCUMENT ...] or runner [--publish FILE | --volume IMAGE] SESSION PART ...",
        ));
    }
    // Keep the preview's launch snapshots bounded, even for special files.
    let mut remaining = SNAPSHOT_LIMIT;
    let mut data = Vec::new();
    let source = if bundle {
        Some(gem::Bundle::open(&parts[1])?)
    } else {
        None
    };
    for (i, path) in parts.iter().enumerate() {
        let bytes = match (&source, i, path.strip_prefix("--asset=")) {
            (Some(app), 1, _) => app.executable()?,
            (Some(app), 2, Some(key)) if parts.len() == 3 => app.asset(key, remaining)?,
            _ => {
                let mut bytes = Vec::new();
                std::fs::File::open(path)?
                    .take(remaining as u64 + 1)
                    .read_to_end(&mut bytes)?;
                bytes
            }
        };
        if bytes.len() > remaining {
            std::process::exit(20);
        }
        remaining -= bytes.len();
        data.push(bytes);
    }
    execute(data, volume, destination)
}

fn execute(
    data: Vec<Vec<u8>>,
    volume: Option<&String>,
    destination: Option<&std::path::Path>,
) -> io::Result<()> {
    let parts: Vec<_> = data.iter().map(Vec::as_slice).collect();

    if let Some(path) = volume {
        std::process::exit(volume::run(path, &parts, None)? as i32);
    }
    let mut drafts = Box::new([[0u8; 128 * 1024 + composition::layout::META]; 2]);
    let status = composition::session(&parts, None, None, &mut [], &mut drafts, run, |bytes| {
        let Some(path) = destination else {
            return true;
        };
        match files::publish(path, bytes) {
            Ok(()) => true,
            Err(err) => {
                eprintln!("Cannot publish {}: {err}", path.display());
                false
            }
        }
    });
    std::process::exit(status as i32)
}

use std::os::fd::{AsRawFd, OwnedFd};
use std::os::unix::net::UnixStream;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct PollFd {
    fd: i32,
    events: i16,
    ready: i16,
}
unsafe extern "C" {
    fn poll(fds: *mut PollFd, count: usize, timeout: i32) -> i32;
}

fn backing() -> io::Result<std::fs::File> {
    use std::os::fd::FromRawFd;
    let fd = unsafe { memfd_create(c"quartz".as_ptr(), 1) };
    if fd < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(unsafe { std::fs::File::from_raw_fd(fd) })
}

fn cpu_ms(pid: u32) -> Option<u64> {
    unsafe extern "C" {
        fn clock_getcpuclockid(pid: i32, id: *mut i32) -> i32;
        fn clock_gettime(id: i32, ts: *mut i64) -> i32;
    }
    let mut id = 0;
    let mut ts = [0i64; 2];
    unsafe {
        if clock_getcpuclockid(pid as i32, &mut id) != 0 || clock_gettime(id, ts.as_mut_ptr()) != 0
        {
            return None;
        }
    }
    Some(ts[0] as u64 * 1000 + ts[1] as u64 / 1000000)
}

struct Worker {
    udp: [udp::Endpoint; libquartz::MAX_BINDINGS],
    heap: std::fs::File,
    committed: usize,
    child: std::process::Child,
    socket: UnixStream,
    start: std::time::Instant,
    frame: std::time::Instant,
    input_at: Option<std::time::Instant>,
    read_bytes: usize,
    bytes: [u8; 12 + BLOCK],
    used: usize,
    pending: bool,
}

impl Drop for Worker {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Worker {
    fn start(job: &Job, shared: &mut Option<std::fs::File>) -> io::Result<Self> {
        let heap = backing()?;
        let region = if job.scope.shared().is_some() {
            if shared.is_none() {
                let file = backing()?;
                file.set_len(libquartz::SHARED_SIZE as u64)?;
                *shared = Some(file);
            }
            Stdio::from(shared.as_ref().unwrap().try_clone()?)
        } else {
            Stdio::null()
        };
        let (socket, peer) = UnixStream::pair()?;
        let child = Command::new(std::env::current_exe()?)
            .arg("--worker")
            .env_clear()
            .stdin(Stdio::from(heap.try_clone()?))
            .stderr(region)
            .stdout(Stdio::from(OwnedFd::from(peer)))
            .spawn()?;
        let mut w = Self {
            udp: Default::default(),
            heap,
            committed: 0,
            child,
            socket,
            start: std::time::Instant::now(),
            frame: std::time::Instant::now(),
            input_at: None,
            read_bytes: 0,
            bytes: [0; 12 + BLOCK],
            used: 0,
            pending: false,
        };
        worker::send(&mut w.socket, job)?;
        w.socket.set_nonblocking(true)?;
        Ok(w)
    }

    fn header(&self) -> [u32; 3] {
        core::array::from_fn(|i| {
            u32::from_le_bytes(self.bytes[i * 4..i * 4 + 4].try_into().unwrap())
        })
    }

    fn status(&mut self) -> io::Result<Outcome> {
        let status = self.child.wait()?;
        Ok(status
            .code()
            .map_or(Outcome::Fault, |n| Outcome::Exit(n as u8)))
    }

    // A partial message must never block another worker.
    fn receive(&mut self) -> io::Result<Option<Outcome>> {
        if self.pending {
            return if self.child.try_wait()?.is_some() {
                self.status().map(Some)
            } else {
                Ok(None)
            };
        }
        loop {
            let mut end = 12;
            if self.used >= 12 {
                let [op, _, n] = self.header();
                if n as usize > BLOCK {
                    return Ok(Some(Outcome::HostFailure));
                }
                if matches!(op, WRITE | libquartz::RESOLVE) {
                    end += n as usize;
                }
                if self.used == end {
                    self.pending = true;
                    return Ok(None);
                }
            }
            match self.socket.read(&mut self.bytes[self.used..end]) {
                Ok(0) => return self.status().map(Some),
                Ok(n) => self.used += n,
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => return Ok(None),
                Err(e) => return Err(e),
            }
        }
    }
}

fn wait_gpu(flag: &std::sync::atomic::AtomicU32) -> bool {
    use std::sync::atomic::Ordering::Acquire;
    // Most calls finish in microseconds. Slow swaps and shader builds can sleep.
    for _ in 0..1024 {
        if flag.load(Acquire) == 0 {
            return true;
        }
        std::hint::spin_loop();
    }
    let start = std::time::Instant::now();
    while start.elapsed().as_secs() < 5 {
        match flag.load(Acquire) {
            0 => return true,
            1..=7 => std::thread::sleep(std::time::Duration::from_micros(50)),
            _ => return false,
        }
    }
    false
}

fn graphics_queue() -> Option<composition::gpu::Queue> {
    use std::os::fd::AsRawFd;
    let file = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(std::env::var_os("QUARTZ_DISPLAY_QUEUE")?)
        .ok()?;
    let hosted = std::env::var("QUARTZ_HOST_GL").as_deref() == Ok("1");
    let size = if hosted {
        264 << 20
    } else {
        composition::gpu::SIZE
    };
    if file.metadata().ok()?.len() != size as u64 {
        return None;
    }
    unsafe {
        let p = mmap(0, size, 3, 1, file.as_raw_fd(), 0);
        (p > 0).then(|| {
            if hosted {
                composition::gpu::Queue::hosted(p as *mut u8, wait_gpu)
            } else {
                composition::gpu::Queue::new(p as *mut u8)
            }
        })
    }
}
const MAX_HEAP: usize = 1536 * 1024 * 1024;
fn run(group: &mut composition::Group) {
    let measure = std::env::var_os("QUARTZ_FRAME_STATS").is_some();
    let heap_limit = std::env::var("QUARTZ_HEAP_MIB")
        .ok()
        .and_then(|s| s.parse::<usize>().ok())
        .map_or(libquartz::HEAP_LIMIT, |m| m.clamp(1, MAX_HEAP >> 20) << 20);
    let load_ms = std::env::var("QUARTZ_LOAD_SECONDS")
        .ok()
        .and_then(|s| s.parse::<u128>().ok())
        .map(|s| s.clamp(2, 120) * 1000);
    let mut window = media::Window::default();
    let mut gpu = graphics_queue();
    let mut sound = media::Sound::default();
    let peers = udp::peers();
    let mut processes = composition::Processes::default();
    let mut shared = None;
    let mut workers: [Option<Worker>; SLOTS] = core::array::from_fn(|i| {
        let job = group[i].as_mut()?;
        match Worker::start(job, &mut shared) {
            Ok(w) => Some(w),
            Err(_) => {
                job.finish(Outcome::HostFailure);
                None
            }
        }
    });
    loop {
        let mut progress = false;
        let mut fds = [PollFd::default(); SLOTS];
        let mut count = 0;
        let mut runnable = false;
        let mut wait = -1;
        for i in 0..SLOTS {
            let Some(mut w) = workers[i].take() else {
                continue;
            };
            let job = group[i].as_mut().unwrap();
            // Allow one bounded loading interval per frame, even on a headless run.
            let limit = if gpu.is_some() || w.read_bytes >= 256 * 1024 {
                load_ms.unwrap_or(if w.read_bytes >= 256 * 1024 {
                    10000
                } else {
                    2000
                })
            } else {
                2000
            };
            let elapsed = w.frame.elapsed().as_millis();
            if elapsed >= limit {
                job.finish(Outcome::Timeout);
                progress = true;
                continue;
            }
            let remaining = (limit - elapsed) as i32;
            if wait < 0 || remaining < wait {
                wait = remaining;
            }
            if let Some(outcome) = w.receive().unwrap_or(Some(Outcome::HostFailure)) {
                job.finish(outcome);
                progress = true;
                continue;
            }
            // Watch blocked workers for hangup too.
            fds[count] = PollFd {
                fd: w.socket.as_raw_fd(),
                events: i16::from(!w.pending),
                ready: 0,
            };
            count += 1;
            runnable |= !w.pending;
            if w.pending && job.scope.ready() {
                let [op, handle, n] = w.header();
                let data = &mut w.bytes[12..12 + n as usize];
                let scope = &mut job.scope;
                let mode = scope.mode();
                // Growth and process requests reuse the handle field for other arguments.
                let peer = match op {
                    READ | WRITE | libquartz::SEAL => scope.datagram(handle),
                    libquartz::RESOLVE if data.first() == Some(&libquartz::MATCH_PEER) => {
                        scope.datagram(handle)
                    }
                    _ => None,
                };
                let answer = if let Some(peer) = peer {
                    let endpoint = &mut w.udp[handle as usize - 1];
                    match peer {
                        composition::Datagram::Peer(addr) => endpoint.request(addr, op, data),
                        composition::Datagram::List => endpoint.list(&peers, op, data),
                    }
                } else {
                    match op {
                        WRITE if scope.capture(handle) => window.capture(data),
                        READ if scope.input(handle) => 'input: {
                            let event = window.poll(mode, data);
                            if event == 8 && data[0] == 5 {
                                let next = [
                                    u16::from_le_bytes([data[4], data[5]]),
                                    u16::from_le_bytes([data[6], data[7]]),
                                ];
                                if !gpu
                                    .as_mut()
                                    .is_some_and(|q| window.resize(next, || q.resize(next)))
                                {
                                    break 'input 0;
                                }
                                scope.resize(next);
                            }
                            if measure && event > 0 && w.input_at.is_none() {
                                w.input_at = Some(std::time::Instant::now());
                            }
                            event
                        }
                        READ => {
                            let pixels = if scope.graphics(handle) {
                                gpu.as_mut().and_then(|q| q.read_pixels(data))
                            } else {
                                None
                            };
                            pixels.unwrap_or_else(|| {
                                scope.read(
                                    handle,
                                    data,
                                    || w.start.elapsed().as_millis() as u64,
                                    || cpu_ms(w.child.id()),
                                )
                            })
                        }
                        WRITE if data == b"QGL" && scope.graphics(handle) => {
                            if gpu
                                .as_mut()
                                .is_some_and(|q| q.open_gl(|| window.drawable(mode)))
                            {
                                3
                            } else {
                                -1
                            }
                        }
                        WRITE => scope
                            .playback(
                                gpu.is_some(),
                                handle,
                                data,
                                |pos, b, renew| {
                                    let ok = if pos == usize::MAX {
                                        gpu.as_mut().is_some_and(|q| {
                                            q.push(mode, b, |pixels| window.show(mode, 0, pixels))
                                        })
                                    } else {
                                        window.show(mode, pos, b)
                                    };
                                    if ok && renew {
                                        if let Some(t) = w.input_at.take() {
                                            eprintln!("QINPUT {}", t.elapsed().as_micros());
                                        }
                                        w.read_bytes = 0;
                                        w.frame = std::time::Instant::now()
                                    }
                                    ok
                                },
                                |b| sound.play(b),
                            )
                            .unwrap_or_else(|| scope.write(handle, data, output)),
                        libquartz::RESOLVE if data == [libquartz::GROW] => {
                            match composition::growth(w.committed, handle, heap_limit) {
                                Err(e) => e,
                                Ok(end) if w.heap.set_len(end as u64).is_ok() => {
                                    let base = libquartz::HEAP_BASE + w.committed;
                                    w.committed = end;
                                    base as i32
                                }
                                _ => libquartz::FULL,
                            }
                        }
                        libquartz::SEAL if n == 0 => scope.seal(handle),
                        libquartz::RESOLVE
                            if matches!(
                                data.first(),
                                Some(&libquartz::SPAWN | &libquartz::WAIT | &libquartz::TERMINATE)
                            ) =>
                        {
                            processes.request(group, i, handle, data, |slot, job| {
                                workers[slot] =
                                    job.and_then(|job| Worker::start(job, &mut shared).ok());
                                job.is_none() || workers[slot].is_some()
                            })
                        }
                        libquartz::RESOLVE => scope.resolve(handle, data),
                        _ => INVALID,
                    }
                };
                if op == READ && answer > 0 {
                    w.read_bytes += answer as usize;
                }
                if answer != libquartz::AGAIN {
                    progress = true;
                    // The payload already follows the last four header bytes.
                    let payload = if op == READ && answer > 0 {
                        answer as usize
                    } else {
                        0
                    };
                    w.bytes[8..12].copy_from_slice(&answer.to_le_bytes());
                    if payload > n as usize
                        || w.socket.write_all(&w.bytes[8..12 + payload]).is_err()
                    {
                        group[i].as_mut().unwrap().finish(Outcome::HostFailure);
                        continue;
                    }
                    w.pending = false;
                    w.used = 0;
                }
            }
            workers[i] = Some(w);
        }
        if progress {
            continue;
        }
        if runnable && unsafe { poll(fds.as_mut_ptr(), count, wait) } >= 0 {
            continue;
        }
        if runnable && io::Error::last_os_error().kind() == io::ErrorKind::Interrupted {
            continue;
        }
        for job in group.iter_mut().flatten().filter(|j| !j.finished()) {
            job.finish(if !runnable {
                Outcome::Deadlock
            } else {
                Outcome::HostFailure
            });
        }
        return;
    }
}

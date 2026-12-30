// Linux host for the x86-64 document benchmark.
use composition::{Image, MAX_GEM, Outcome, Scope};
use libquartz::{BLOCK, INVALID, Launch, READ, WRITE};
use std::arch::asm;
use std::io::{self, Read, Write};
use std::os::unix::process::ExitStatusExt;
use std::process::{Command, Stdio};

#[repr(C)]
struct Filter(u16, u8, u8, u32);

#[repr(C)]
struct Program {
    len: u16,
    filters: *const Filter,
}

unsafe extern "C" {
    fn mmap(addr: usize, size: usize, prot: i32, flags: i32, fd: i32, offset: i64) -> isize;
    fn mprotect(addr: usize, size: usize, prot: i32) -> i32;
    fn alarm(seconds: u32) -> u32;
    fn prctl(op: i32, arg: usize, arg2: usize, arg3: usize, arg4: usize) -> i32;
}

// The worker can only exchange bytes on its two pipes and terminate.
fn confine() {
    const LOAD: u16 = 0x20;
    const EQUAL: u16 = 0x15;
    const RET: u16 = 6;
    let filter = [
        Filter(LOAD, 0, 0, 4),
        Filter(EQUAL, 0, 9, 0xc000003e), // AUDIT_ARCH_X86_64
        Filter(LOAD, 0, 0, 0),
        Filter(EQUAL, 6, 0, 60), // exit
        Filter(EQUAL, 0, 2, 0),  // read
        Filter(LOAD, 0, 0, 16),
        Filter(EQUAL, 3, 4, 0),
        Filter(EQUAL, 0, 3, 1), // write
        Filter(LOAD, 0, 0, 16),
        Filter(EQUAL, 0, 1, 1),
        Filter(RET, 0, 0, 0x7fff0000), // allow
        Filter(RET, 0, 0, 0x50001),    // EPERM
    ];
    let program = Program {
        len: filter.len() as u16,
        filters: filter.as_ptr(),
    };
    unsafe {
        assert_eq!(prctl(4, 0, 0, 0, 0), 0); // no worker core dumps
        assert_eq!(prctl(38, 1, 0, 0, 0), 0); // no_new_privs
        assert_eq!(prctl(22, 2, &program as *const _ as usize, 0, 0), 0);
    }
}

extern "C" fn exit(status: u8) -> ! {
    unsafe { asm!("syscall", in("rax") 60usize, in("rdi") status as usize, options(noreturn)) }
}

fn transfer(op: usize, mut address: usize, mut len: usize) {
    while len != 0 {
        let count: isize;
        unsafe {
            asm!("syscall", inlateout("rax") op => count, in("rdi") op,
                in("rsi") address, in("rdx") len, lateout("rcx") _, lateout("r11") _);
        }
        if count <= 0 {
            exit(125);
        }
        address += count as usize;
        len -= count as usize;
    }
}

fn receive(bytes: &mut [u8]) {
    transfer(0, bytes.as_mut_ptr() as usize, bytes.len());
}

fn call(op: u32, handle: u32, address: usize, len: usize) -> i32 {
    if len > BLOCK {
        return INVALID;
    }
    let request = [op, handle, len as u32];
    transfer(1, request.as_ptr() as usize, size_of_val(&request));
    if op == WRITE || op == libquartz::RESOLVE {
        transfer(1, address, len);
    }
    let mut answer = [0; 4];
    receive(&mut answer);
    let count = i32::from_le_bytes(answer);
    if op == READ && count > 0 {
        if count as usize > len {
            exit(125);
        }
        transfer(0, address, count as usize);
    }
    count
}

unsafe extern "C" fn read(handle: u32, ptr: *mut u8, len: usize) -> i32 {
    call(READ, handle, ptr as usize, len)
}

unsafe extern "C" fn resolve(handle: u32, ptr: *const u8, len: usize) -> i32 {
    call(libquartz::RESOLVE, handle, ptr as usize, len)
}

extern "C" fn seal(handle: u32) -> i32 {
    call(libquartz::SEAL, handle, 0, 0)
}

unsafe extern "C" fn write(handle: u32, ptr: *const u8, len: usize) -> i32 {
    call(WRITE, handle, ptr as usize, len)
}

// Only integer fields cross the pipe. Function addresses are local to the worker.
fn worker() -> ! {
    let mut header = [0; 8];
    receive(&mut header);
    let len = u32::from_le_bytes(header[..4].try_into().unwrap()) as usize;
    assert!((1..=MAX_GEM).contains(&len));
    let mut env = Scope::EMPTY.launch(read, write, exit, seal, resolve);
    env.count = u32::from_le_bytes(header[4..].try_into().unwrap());
    assert!(env.count as usize <= env.bindings.len());
    // Binding contains only integers and has no padding (libquartz layout assertion).
    unsafe {
        receive(std::slice::from_raw_parts_mut(
            env.bindings.as_mut_ptr().cast(),
            size_of_val(&env.bindings),
        ));
        let mut package = vec![0; len];
        receive(&mut package);
        let image = Image::parse(&package).unwrap();
        let len = image.size();
        let code = mmap(0, len, 3, 0x22, -1, 0);
        assert_ne!(code, -1);
        image.load(std::slice::from_raw_parts_mut(code as *mut u8, len));
        assert_eq!(mprotect(code as usize, image.writable(), 5), 0);
        let start: extern "C" fn(&Launch) -> ! = std::mem::transmute(code);
        alarm(2);
        confine();
        start(&env)
    }
}

fn output(bytes: &[u8]) -> i32 {
    io::stdout()
        .write_all(bytes)
        .map_or(libquartz::GONE, |_| bytes.len() as i32)
}

mod volume;

mod gem;
fn main() -> io::Result<()> {
    let args: Vec<_> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("--worker") {
        worker();
    }
    let (bundle, volume, destination, parts) = match &args[1..] {
        [cmd, op, plan, app, id, policy, docs @ ..] if cmd == "gem" && op == "run-verified" => {
            return execute(gem::verified(plan, app, id, policy, docs)?, None, None);
        }
        [cmd, op, args @ ..]
            if cmd == "gem"
                && matches!(op.as_str(), "publish" | "promote" | "audit" | "rotate") =>
        {
            return gem::admin::run(op, args);
        }
        [cmd, op, args @ ..] if cmd == "gem" && op == "rebuild" => return gem::rebuild(args),
        [cmd, op, args @ ..] if cmd == "gem" && op == "manifest" => return gem::manifest(args),
        [cmd, op, root] if cmd == "gem" && matches!(op.as_str(), "list" | "watch") => {
            return match gem::list(root.as_ref(), op == "watch") {
                Err(e) if e.kind() == io::ErrorKind::BrokenPipe => Ok(()),
                result => result,
            };
        }
        [cmd, op, parts @ ..] if cmd == "gem" && op == "run" && parts.len() >= 2 => {
            (true, None, None, parts)
        }
        [cmd, op, root, args @ ..]
            if cmd == "gem"
                && matches!(
                    op.as_str(),
                    "install"
                        | "install-from"
                        | "update"
                        | "rollback"
                        | "attach"
                        | "detach"
                        | "sync"
                        | "status"
                        | "verify"
                        | "pin"
                        | "unpin"
                        | "export"
                ) =>
        {
            return gem::change(root, op, args);
        }
        [cmd, ..] if cmd == "gem" => {
            return Err(io::Error::other(
                "gem list|watch ROOT | gem install|update ROOT NAME.gem VERSION FILE | gem rollback ROOT NAME.gem | gem run PLAN PATH [DOCUMENT ...]",
            ));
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
    let mut remaining = 6 * 1024 * 1024;
    let mut data = Vec::new();
    let release = if bundle {
        Some(gem::open(parts[1].as_ref())?)
    } else {
        None
    };
    for path in parts {
        let mut bytes = Vec::new();
        let file = match (&release, data.len(), path.strip_prefix("--asset=")) {
            (Some(dir), 1, _) => dir.file("main")?,
            (Some(dir), 2, Some(key)) if parts.len() == 3 => dir.asset(key)?,
            _ => std::fs::File::open(path)?,
        };
        file.take(remaining as u64 + 1).read_to_end(&mut bytes)?;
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
        std::process::exit(volume::run(path, &parts)? as i32);
    }
    let mut drafts = Box::new([[0u8; composition::layout::SNAPSHOT]; 2]);
    let status = composition::session(&parts, None, None, &mut [], &mut drafts, run, |bytes| {
        let Some(path) = destination else {
            return true;
        };
        match publish(path, bytes) {
            Ok(()) => true,
            Err(err) => {
                eprintln!("Cannot publish {}: {err}", path.display());
                false
            }
        }
    });
    std::process::exit(status as i32)
}

// Only the broker knows the host path. Never truncate the previous file.
fn publish(path: &std::path::Path, bytes: &[u8]) -> io::Result<()> {
    use std::fs;
    use std::os::unix::fs::OpenOptionsExt;
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(std::path::Path::new("."));
    let directory = fs::File::open(parent)?;
    let tmp = parent.join(format!(".quartz-{}.tmp", std::process::id()));
    if path.file_name().is_none() || tmp.file_name() == path.file_name() {
        return Err(io::Error::other("reserved temporary path"));
    }
    match path.symlink_metadata() {
        Ok(meta) if !meta.is_file() => {
            return Err(io::Error::other("destination must be a regular file"));
        }
        Err(err) if err.kind() != io::ErrorKind::NotFound => return Err(err),
        _ => (),
    }
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&tmp)?;
    let result = file
        .write_all(bytes)
        .and_then(|_| file.sync_all())
        .and_then(|_| fs::rename(&tmp, path));
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result?;
    // Rename is the visibility boundary. A later sync error cannot undo it.
    if let Err(err) = directory.sync_all() {
        eprintln!("Published but directory sync failed: {err}");
    }
    Ok(())
}

struct Progress {
    active: usize,
    waiting: usize,
    epoch: u64,
    deadlocked: bool,
}

struct Wake {
    lock: std::sync::Mutex<Progress>,
    changed: std::sync::Condvar,
}

impl Wake {
    // Once a peer moves bytes or closes, every sleeper must recheck readiness
    // before it can count toward a deadlock again.
    fn notify(&self, finished: bool) {
        let mut state = self.lock.lock().unwrap();
        if finished {
            state.active -= 1;
        }
        state.epoch += 1;
        state.waiting = 0;
        self.changed.notify_all();
    }

    fn wait(&self, scope: &Scope) -> io::Result<()> {
        let mut state = self.lock.lock().unwrap();
        while !state.deadlocked && !scope.ready() {
            state.waiting += 1;
            if state.waiting == state.active {
                state.deadlocked = true;
                self.changed.notify_all();
                break;
            }
            let epoch = state.epoch;
            state = self
                .changed
                .wait_while(state, |s| !s.deadlocked && epoch == s.epoch)
                .unwrap();
        }
        if state.deadlocked {
            return Err(io::ErrorKind::WouldBlock.into());
        }
        Ok(())
    }
}

fn run(group: &mut composition::Group) {
    let active = group.iter().flatten().count();
    let wake = &Wake {
        lock: std::sync::Mutex::new(Progress {
            active,
            waiting: 0,
            epoch: 0,
            deadlocked: false,
        }),
        changed: std::sync::Condvar::new(),
    };
    std::thread::scope(|threads| {
        for job in group.iter_mut().flatten() {
            threads.spawn(move || {
                let outcome =
                    broker(&job.image, &mut job.scope, wake).unwrap_or(Outcome::HostFailure);
                job.finish(outcome);
                wake.notify(true);
            });
        }
    });
}

fn broker(image: &Image, scope: &mut Scope, wake: &Wake) -> io::Result<Outcome> {
    let env = scope.launch(read, write, exit, seal, resolve);
    let mut child = Command::new(std::env::current_exe()?)
        .arg("--worker")
        .env_clear()
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let result = exchange(&mut child, image, &env, scope, wake);
    if result.is_err() {
        let _ = child.kill();
    }
    let status = child.wait()?;
    if status.signal() == Some(14) {
        return Ok(Outcome::Timeout);
    }
    if result
        .as_ref()
        .is_err_and(|err| err.kind() == io::ErrorKind::WouldBlock)
    {
        return Ok(Outcome::Deadlock);
    }
    result?;
    Ok(status
        .code()
        .map_or(Outcome::Fault, |n| Outcome::Exit(n as u8)))
}

fn exchange(
    child: &mut std::process::Child,
    image: &Image,
    env: &Launch,
    scope: &mut Scope,
    wake: &Wake,
) -> io::Result<()> {
    let mut pipe = child.stdout.take().unwrap();
    let mut reply = child.stdin.take().unwrap();
    reply.write_all(&(image.package.len() as u32).to_le_bytes())?;
    reply.write_all(&env.count.to_le_bytes())?;
    unsafe {
        reply.write_all(std::slice::from_raw_parts(
            env.bindings.as_ptr().cast(),
            size_of_val(&env.bindings),
        ))?;
    }
    reply.write_all(image.package)?;
    let mut request = [0; 12];
    let mut buffer = [0; BLOCK];
    let start = std::time::Instant::now();
    std::thread::scope(|threads| {
        let mut running = None;
        let mut generation = 0u32;
        while pipe.read(&mut request[..1])? != 0 {
            pipe.read_exact(&mut request[1..])?;
            let op = u32::from_le_bytes(request[..4].try_into().unwrap());
            let handle = u32::from_le_bytes(request[4..8].try_into().unwrap());
            let len = u32::from_le_bytes(request[8..].try_into().unwrap()) as usize;
            if len > BLOCK {
                return Err(io::Error::other("oversized message"));
            }
            let payload = &mut buffer[..len];
            let answer = match op {
                READ => scope.read(handle, payload, || start.elapsed().as_millis() as u64),
                libquartz::SEAL if len == 0 => scope.seal(handle),
                libquartz::RESOLVE => {
                    pipe.read_exact(payload)?;
                    match payload {
                        [libquartz::SPAWN, ..]
                            if running.is_some() || generation == i32::MAX as u32 =>
                        {
                            libquartz::FULL
                        }
                        [libquartz::SPAWN, grants @ ..] => match scope.child(handle, grants) {
                            Err(error) => error,
                            Ok(mut job) => {
                                let worker = std::thread::Builder::new().spawn_scoped(
                                    threads,
                                    move || {
                                        let result = broker(&job.image, &mut job.scope, wake)
                                            .unwrap_or(Outcome::HostFailure);
                                        job.finish(result);
                                        result
                                    },
                                )?;
                                running = Some(worker);
                                generation += 1;
                                generation as i32
                            }
                        },
                        [libquartz::WAIT] if generation == handle => match running.take() {
                            Some(worker) => {
                                worker.join().unwrap_or(Outcome::HostFailure).code() as i32
                            }
                            None => libquartz::GONE,
                        },
                        [libquartz::WAIT] => libquartz::GONE,
                        [libquartz::WAIT, ..] => INVALID,
                        _ => scope.resolve(handle, payload),
                    }
                }
                WRITE => {
                    pipe.read_exact(payload)?;
                    scope.write(handle, payload, output)
                }
                _ => INVALID,
            };
            if answer == libquartz::AGAIN {
                wake.wait(scope)?;
            } else if answer > 0 {
                wake.notify(false);
            }
            reply.write_all(&answer.to_le_bytes())?;
            if op == READ && answer > 0 {
                reply.write_all(&payload[..answer as usize])?;
            }
        }
        Ok(())
    })
}

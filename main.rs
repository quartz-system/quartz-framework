// Linux host for the x86-64 document benchmark.
use composition::{Image, MAX_GEM, Scope};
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
    if op == WRITE {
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

unsafe extern "C" fn write(handle: u32, ptr: *const u8, len: usize) -> i32 {
    call(WRITE, handle, ptr as usize, len)
}

// Only integer fields cross the pipe. Function addresses are local to the worker.
fn worker() -> ! {
    let mut header = [0; 8];
    receive(&mut header);
    let len = u32::from_le_bytes(header[..4].try_into().unwrap()) as usize;
    assert!((1..=MAX_GEM).contains(&len));
    let mut env = Scope::EMPTY.launch(read, write, exit);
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
        let len = image.code.len();
        let code = mmap(0, len, 3, 0x22, -1, 0);
        assert_ne!(code, -1);
        image.load(std::slice::from_raw_parts_mut(code as *mut u8, len));
        assert_eq!(mprotect(code as usize, len, 5), 0);
        let start: extern "C" fn(&Launch) -> ! = std::mem::transmute(code);
        alarm(2);
        confine();
        start(&env)
    }
}

fn output(bytes: &[u8]) -> bool {
    io::stdout().write_all(bytes).is_ok()
}

fn main() -> io::Result<()> {
    let args: Vec<_> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("--worker") {
        worker();
    }
    if !(3..=33).contains(&args.len()) {
        return Err(io::Error::other(
            "runner PLAN GEM [DOCUMENT ...] or runner SESSION PART ...",
        ));
    }
    // Keep the preview's launch snapshots bounded, even for special files.
    let mut remaining = 6 * 1024 * 1024;
    let mut data = Vec::new();
    for path in &args[1..] {
        let mut bytes = Vec::new();
        std::fs::File::open(path)?
            .take(remaining as u64 + 1)
            .read_to_end(&mut bytes)?;
        if bytes.len() > remaining {
            std::process::exit(20);
        }
        remaining -= bytes.len();
        data.push(bytes);
    }
    let parts: Vec<_> = data.iter().map(Vec::as_slice).collect();
    std::process::exit(composition::session(&parts, run) as i32)
}

fn run(image: &Image, scope: Scope) -> u8 {
    broker(image, scope).unwrap_or(126)
}

fn broker(image: &Image, mut scope: Scope) -> io::Result<u8> {
    let env = scope.launch(read, write, exit);
    let mut child = Command::new(std::env::current_exe()?)
        .arg("--worker")
        .env_clear()
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let result = exchange(&mut child, image, &env, &mut scope);
    if result.is_err() {
        let _ = child.kill();
    }
    let status = child.wait()?;
    if status.signal() == Some(14) {
        return Ok(22);
    }
    result?;
    Ok(status.code().unwrap_or(21) as u8)
}

fn exchange(
    child: &mut std::process::Child,
    image: &Image,
    env: &Launch,
    scope: &mut Scope,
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
            READ => scope.read(handle, payload),
            WRITE => {
                pipe.read_exact(payload)?;
                scope.write(handle, payload, output)
            }
            _ => INVALID,
        };
        reply.write_all(&answer.to_le_bytes())?;
        if op == READ && answer > 0 {
            reply.write_all(&payload[..answer as usize])?;
        }
    }
    Ok(())
}

//! Confined guest bootstrap and its end of the broker protocol.
use crate::mmap;
use composition::{Image, MAX_GEM, Scope};
use libquartz::{BLOCK, INVALID, Launch, READ, WRITE};
use std::arch::asm;

#[repr(C)]
struct Filter(u16, u8, u8, u32);

#[repr(C)]
struct Program {
    len: u16,
    filters: *const Filter,
}

unsafe extern "C" {
    fn dup2(old: i32, new: i32) -> i32;
    fn close(fd: i32) -> i32;
    fn mprotect(addr: usize, size: usize, prot: i32) -> i32;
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

const SHARED_NOREPLACE: i32 = 0x01 | 0x100000; // MAP_SHARED | MAP_FIXED_NOREPLACE

// Only integer fields cross the socket. Function addresses are local to the worker.
fn launch(scope: &Scope) -> Launch {
    scope.launch(read, write, exit, seal, resolve)
}

pub fn send(mut socket: impl std::io::Write, job: &composition::Job) -> std::io::Result<()> {
    let env = launch(&job.scope);
    socket.write_all(&(job.image.package.len() as u32).to_le_bytes())?;
    socket.write_all(&env.count.to_le_bytes())?;
    unsafe {
        socket.write_all(std::slice::from_raw_parts(
            env.bindings.as_ptr().cast(),
            size_of_val(&env.bindings),
        ))?;
    }
    socket.write_all(job.image.package)
}

pub fn start() -> ! {
    // Bootstrap descriptors 0 and 2 carry private and optional shared backing.
    // The broker alone retains the power to grow the private file.
    unsafe {
        assert_eq!(
            mmap(
                libquartz::HEAP_BASE,
                libquartz::HEAP_LIMIT,
                3,
                SHARED_NOREPLACE,
                0,
                0
            ) as usize,
            libquartz::HEAP_BASE
        );
        assert_eq!(dup2(1, 0), 0);
    }
    let mut header = [0; 8];
    receive(&mut header);
    let len = u32::from_le_bytes(header[..4].try_into().unwrap()) as usize;
    assert!((1..=MAX_GEM).contains(&len));
    let mut env = launch(&Scope::EMPTY);
    env.count = u32::from_le_bytes(header[4..].try_into().unwrap());
    assert!(env.count as usize <= env.bindings.len());
    // Binding contains only integers and has no padding (libquartz layout assertion).
    unsafe {
        receive(std::slice::from_raw_parts_mut(
            env.bindings.as_mut_ptr().cast(),
            size_of_val(&env.bindings),
        ));
        if let Some(b) = env.bindings[..env.count as usize]
            .iter()
            .find(|b| b.interface == libquartz::SHARED)
        {
            let prot = if b.rights as u32 & WRITE != 0 { 3 } else { 1 };
            assert_eq!(
                mmap(
                    libquartz::SHARED_BASE,
                    libquartz::SHARED_SIZE,
                    prot,
                    SHARED_NOREPLACE,
                    2,
                    0
                ) as usize,
                libquartz::SHARED_BASE
            );
        }
        close(2);
        let mut package = vec![0; len];
        receive(&mut package);
        let image = Image::parse(&package).unwrap();
        let len = image.size();
        let code = mmap(0, len, 3, 0x22, -1, 0);
        assert_ne!(code, -1);
        image.load(std::slice::from_raw_parts_mut(code as *mut u8, len));
        for (start, _, data, _) in image.regions() {
            assert_eq!(mprotect(code as usize + start, data - start, 5), 0);
        }
        let start: extern "C" fn(&Launch) -> ! = std::mem::transmute(code);
        confine();
        start(&env)
    }
}

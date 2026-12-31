// Only values and bounded byte strings cross the display capability.
use super::*;

unsafe extern "C" {
    fn glGetShaderiv(id: u32, key: u32, out: *mut i32);
    fn glGetShaderInfoLog(id: u32, n: i32, len: *mut i32, out: *mut u8);
    fn glGetProgramInfoLog(id: u32, n: i32, len: *mut i32, out: *mut u8);
}

#[derive(Default)]
pub(super) struct Provider {
    upload: Vec<u8>,
    pending_error: u32,
    pub(super) reply: Vec<u8>,
}
impl Provider {
    pub(super) fn call(&mut self, words: &[u32]) -> u32 {
        let &[op, a, b, n, ref rest @ ..] = words else {
            return !0;
        };
        let bytes =
            unsafe { std::slice::from_raw_parts(rest.as_ptr().cast::<u8>(), size_of_val(rest)) };
        let Some(data) = bytes.get(..n as usize) else {
            return !0;
        };
        unsafe {
            match op {
                1 => return glCreateShader(a),
                2 | 30 => {
                    let limit = if op == 2 { 131072 } else { 64 << 20 };
                    if b == 0 {
                        self.upload.clear()
                    }
                    if self.upload.len() != b as usize || self.upload.len() + data.len() > limit {
                        return !0;
                    }
                    self.upload.extend_from_slice(data);
                }
                3 => {
                    if self.upload.len() != b as usize || b > 131072 {
                        return !0;
                    }
                    glShaderSource(a, 1, &self.upload.as_ptr(), &(b as i32));
                    self.upload.clear()
                }
                5 => return glCreateProgram(),
                11 | 12 => {
                    let mut value = [0; 4];
                    if op == 11 {
                        glGetShaderiv(a, b, value.as_mut_ptr())
                    } else {
                        glGetProgramiv(a, b, value.as_mut_ptr())
                    }
                    return value[0] as u32;
                }
                13 if self.pending_error != 0 => return std::mem::take(&mut self.pending_error),
                13 => return glGetError(),
                24 => {
                    if let Ok(name) = CStr::from_bytes_with_nul(data) {
                        return glGetUniformLocation(a, name.as_ptr()) as u32;
                    } else {
                        return !0;
                    }
                }
                21 | 22 => {
                    let mut log = [0; 1024];
                    let mut len = 0;
                    if op == 21 {
                        glGetShaderInfoLog(a, 1024, &mut len, log.as_mut_ptr())
                    } else {
                        glGetProgramInfoLog(a, 1024, &mut len, log.as_mut_ptr())
                    }
                    if let Some(chunk) = log.get(b as usize..b as usize + 4) {
                        return u32::from_le_bytes(chunk.try_into().unwrap());
                    }
                    return 0;
                }
                238 => {
                    // Bounded sequence of ordinary commands. Never nest batches.
                    if n % 4 != 0 {
                        return !0;
                    }
                    let mut batch = &rest[..n as usize / 4];
                    while !batch.is_empty() {
                        if batch.len() < 4 || !batchable(batch[0]) {
                            return !0;
                        }
                        let size = 4 + (batch[3] as usize).div_ceil(4);
                        let Some((cmd, tail)) = batch.split_at_checked(size) else {
                            return !0;
                        };
                        if self.call(cmd) != 0 {
                            return !0;
                        }
                        batch = tail;
                    }
                    return 0;
                }
                160..=171 => return object(op, a),
                180..=185 => return query(op, a),
                200..=229 => return vector(op, a, data),
                230..=237 => return uniform(op, a, b, data),
                239.. => return self.extra(op, a, b, rest, data),
                _ => return scalar(op, data),
            }
        }
        0
    }
}

// Wire values are little endian and contain no native addresses.
macro_rules! scalars {
    ($($op:literal $name:ident($($arg:ident: $ty:ty),*);)*) => {
        fn scalar(op:u32, mut data:&[u8])->u32 {
            match op {
                $($op => {
                    unsafe extern "C" {fn $name($($arg:$ty),*);}
                    $(let Some((head,tail))=data.split_at_checked(size_of::<$ty>()) else{return !0};
                      let $arg=<$ty>::from_le_bytes(head.try_into().unwrap());
                      data=tail;)*
                    if !data.is_empty(){return !0}
                    unsafe{$name($($arg),*)}
                    0
                })*
                _=>!0
            }
        }
    }
}
macro_rules! objects {
    ($($op:literal $gen:ident $del:ident;)*) => {
        fn object(op:u32, mut id:u32)->u32{
            $(unsafe extern "C" {fn $gen(n:i32,p:*mut u32);fn $del(n:i32,p:*const u32);}
              if op==$op {unsafe{$gen(1,&mut id)} return id}
              if op==$op+1 {unsafe{$del(1,&id)} return 0})*
            !0
        }
    }
}
macro_rules! queries {
    ($($op:literal $get:ident $ty:ty;)*) => {
        fn query(op:u32,id:u32)->u32{
            $(unsafe extern "C" {fn $get(id:u32)->$ty;}
              if op==$op{return unsafe{$get(id)} as u32})*
            !0
        }
    }
}
macro_rules! vectors {
    ($($op:literal $fn:ident $ty:ident $n:literal;)*)=>{
        fn vector(op:u32,index:u32,data:&[u8])->u32{
            match op{
                $($op=>{
                    unsafe extern "C"{fn $fn(i:u32,p:*const $ty);}
                    if data.len()!=$n*size_of::<$ty>(){return !0}
                    let mut v=[0 as $ty;$n];
                    unsafe{std::ptr::copy_nonoverlapping(data.as_ptr(),v.as_mut_ptr().cast(),data.len());$fn(index,v.as_ptr())}
                    0
                })*
                _=>!0
            }
        }
    }
}
macro_rules! uniforms {
    ($($op:literal $fn:ident $ty:ident $n:literal;)*)=>{
        fn uniform(op:u32,loc:u32,n:u32,data:&[u8])->u32{
            match op{
                $($op=>{
                    unsafe extern "C"{fn $fn(i:i32,n:i32,p:*const $ty);}
                    if data.len()!=n as usize*$n*4{return !0}
                    unsafe{$fn(loc as i32,n as i32,data.as_ptr().cast())}
                    0
                })*
                _=>!0
            }
        }
    }
}
include!("transfer.rs");
include!("../quartz/userspace/graphics/scalars.rs");

#[test]
fn reject_invalid_packets_before_calling_driver() {
    let mut p = Provider::default();
    for words in [
        &[1, 2][..],
        &[2, 0, 0, 4],
        &[2, 0, 1, 0],
        &[3, 1, 2, 0],
        &[
            290, 0xde1, 0, 44, 0, 0, 0, 2, 2, 1, 0x1908, 0x1908, 0x1401, 16, 0,
        ],
        &[249, 0x8892, 0, 4, 512],
        &[259, 0, 1, 4, 0],
        &[254, 2, 0, 4, 0],
        &[245, 0x88eb, 1, 0], // no caller-controlled pixel pack buffer
        &[200, 0, 0, 0],
        &[145, 0, 0, 0],
        &[999, 0, 0, 0],
    ] {
        assert_eq!(p.call(words), !0);
    }
}

#[test]
fn transfer_byte_bounds() {
    assert_eq!(pixel_bytes(3, 2, 1, 0x1907, 0x1401, 4), Some(21));
    assert_eq!(pixel_bytes(3, 2, 2, 0x1907, 0x1401, 1), Some(36));
    assert_eq!(
        pixel_bytes(4096, 4096, 1, 0x1908, 0x1401, 4),
        Some(64 << 20)
    );
    assert_eq!(pixel_bytes(4096, 4096, 2, 0x1908, 0x1401, 4), None);
    assert_eq!(pixel_bytes(1, 1, 1, 0x1908, 0x1401, 3), None);
}

#[test]
fn batch_bounds() {
    let mut provider = Provider::default();
    assert_eq!(provider.call(&[238, 0, 0, 0]), 0);
    assert_eq!(provider.call(&[238, 0, 0, 16, 30, 0, 0, 0]), 0);
    // Reject recursion, queries, incomplete headers and truncated bodies.
    for packet in [
        [238, 0, 0, 16, 238, 0, 0, 0],
        [238, 0, 0, 16, 13, 0, 0, 0],
        [238, 0, 0, 12, 64, 0, 0, 0],
        [238, 0, 0, 16, 64, 0, 0, 8],
    ] {
        assert_eq!(provider.call(&packet), !0);
    }
}

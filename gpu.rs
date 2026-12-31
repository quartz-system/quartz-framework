// Optional virtual display device for Linux and QEMU. Only this process loads GL.
use std::{
    ffi::CStr,
    os::fd::AsRawFd,
    ptr::null,
    sync::atomic::{AtomicU32, Ordering},
};
type P = *mut std::ffi::c_void;
#[link(name = "libEGL.so.1", kind = "dylib", modifiers = "+verbatim")]
unsafe extern "C" {
    fn eglGetPlatformDisplay(api: u32, d: P, attrs: *const isize) -> P;
    fn eglInitialize(d: P, a: *mut i32, b: *mut i32) -> u32;
    fn eglBindAPI(api: u32) -> u32;
    fn eglChooseConfig(d: P, attrs: *const i32, c: *mut P, n: i32, count: *mut i32) -> u32;
    fn eglCreateWindowSurface(d: P, c: P, w: usize, attrs: *const i32) -> P;
    fn eglSwapInterval(d: P, interval: i32) -> i32;
    fn eglSwapBuffers(d: P, s: P) -> i32;
    fn eglDestroySurface(d: P, s: P) -> i32;
    fn eglCreatePbufferSurface(d: P, c: P, attrs: *const i32) -> P;
    fn eglCreateContext(d: P, c: P, share: P, attrs: *const i32) -> P;
    fn eglMakeCurrent(d: P, draw: P, read: P, ctx: P) -> u32;
    fn mmap(addr: usize, size: usize, prot: i32, flags: i32, fd: i32, off: i64) -> isize;
}
#[link(name = "libGL.so.1", kind = "dylib", modifiers = "+verbatim")]
unsafe extern "C" {
    fn glGetString(k: u32) -> *const i8;
    fn glGetError() -> u32;
    fn glCreateProgram() -> u32;
    fn glCreateShader(kind: u32) -> u32;
    fn glShaderSource(id: u32, n: i32, src: *const *const u8, len: *const i32);
    fn glCompileShader(id: u32);
    fn glAttachShader(program: u32, id: u32);
    fn glDeleteShader(id: u32);
    fn glLinkProgram(program: u32);
    fn glGetProgramiv(program: u32, key: u32, value: *mut i32);
    fn glGetUniformLocation(program: u32, name: *const i8) -> i32;
    fn glUniform3f(location: i32, x: f32, y: f32, z: f32);
    fn glUniform1i(location: i32, value: i32);
    fn glDeleteProgram(program: u32);
    fn glUseProgram(program: u32);
    fn glMultiTexCoord4fv(unit: u32, p: *const f32);
    fn glBegin(m: u32);
    fn glEnd();
    fn glColor4fv(p: *const f32);
    fn glVertex4fv(p: *const f32);
    fn glMultiTexCoord2fv(unit: u32, p: *const f32);
    fn glEnable(k: u32);
    fn glDisable(k: u32);
    fn glClear(m: u32);
    fn glClearColor(r: f32, g: f32, b: f32, a: f32);
    fn glClearDepth(x: f64);
    fn glClearStencil(x: i32);
    fn glDepthRange(a: f64, b: f64);
    fn glDepthFunc(k: u32);
    fn glDepthMask(k: u8);
    fn glColorMask(r: u8, g: u8, b: u8, a: u8);
    fn glStencilFunc(k: u32, r: i32, m: u32);
    fn glStencilOp(a: u32, b: u32, c: u32);
    fn glStencilMask(m: u32);
    fn glAlphaFunc(k: u32, x: f32);
    fn glBlendFuncSeparate(a: u32, b: u32, c: u32, d: u32);
    fn glBlendEquation(mode: u32);
    fn glCullFace(k: u32);
    fn glViewport(x: i32, y: i32, w: i32, h: i32);
    fn glScissor(x: i32, y: i32, w: i32, h: i32);
    fn glPolygonMode(face: u32, mode: u32);
    fn glLineWidth(w: f32);
    fn glShadeModel(m: u32);
    fn glPolygonOffset(x: f32, y: f32);
    fn glActiveTexture(t: u32);
    fn glBindTexture(t: u32, id: u32);
    fn glDeleteTextures(n: i32, p: *const u32);
    fn glTexEnvi(t: u32, k: u32, v: i32);
    fn glTexParameteri(t: u32, k: u32, v: i32);
    fn glTexImage2D(
        t: u32,
        l: i32,
        fmt: i32,
        w: i32,
        h: i32,
        b: i32,
        f: u32,
        ty: u32,
        p: *const u32,
    );
    fn glReadPixels(x: i32, y: i32, w: i32, h: i32, f: u32, t: u32, p: *mut u32);
}
fn init(w: i32, h: i32) -> (P, P, P, P, bool) {
    unsafe {
        let mut x11 = std::env::var("QUARTZ_HOST_GL").as_deref() == Ok("1")
            && std::env::var_os("DISPLAY").is_some()
            && std::env::var_os("QUARTZ_GL_COPY").is_none();
        let mut d = std::ptr::null_mut();
        if x11 {
            d = eglGetPlatformDisplay(0x31d5, std::ptr::null_mut(), null());
            x11 = !d.is_null() && eglInitialize(d, std::ptr::null_mut(), std::ptr::null_mut()) != 0;
        }
        if !x11 {
            d = eglGetPlatformDisplay(0x31dd, std::ptr::null_mut(), null());
            assert_ne!(
                eglInitialize(d, std::ptr::null_mut(), std::ptr::null_mut()),
                0
            );
        }
        let mut c = std::ptr::null_mut();
        let mut n = 0;
        assert_ne!(eglBindAPI(0x30a2), 0);
        let attrs = [
            0x3033,
            if x11 { 5 } else { 1 },
            0x3040,
            8,
            0x3024,
            8,
            0x3023,
            8,
            0x3022,
            8,
            0x3021,
            8,
            0x3025,
            24,
            0x3026,
            8,
            0x3038,
        ];
        assert_ne!(eglChooseConfig(d, attrs.as_ptr(), &mut c, 1, &mut n), 0);
        assert_eq!(n, 1);
        let s = eglCreatePbufferSurface(d, c, [0x3057, w, 0x3056, h, 0x3038].as_ptr());
        let core = [0x3098, 4, 0x30fb, 5, 0x30fd, 1, 0x3038];
        let profile = if std::env::var("QUARTZ_HOST_GL").as_deref() == Ok("1") {
            core.as_ptr()
        } else {
            null()
        };
        let ctx = eglCreateContext(d, c, std::ptr::null_mut(), profile);
        assert!(!s.is_null() && !ctx.is_null() && eglMakeCurrent(d, s, s, ctx) != 0);
        let name = CStr::from_ptr(glGetString(0x1f01)).to_string_lossy();
        eprintln!("Quartz GL {w}x{h} on {name}");
        assert!(
            !name.contains("llvmpipe") && !name.contains("softpipe"),
            "use software mode"
        );
        (d, c, ctx, s, x11)
    }
}
// Only driver-owned source reaches the host compiler.
const PIXEL: usize = 1 << 24;
fn pixel_expression(mut code: usize) -> String {
    let mut r = ["a".to_owned(), "b".to_owned(), String::new(), String::new()];
    for i in 2..=4 {
        let a = &r[..i][(code >> 4) & 3];
        let b = &r[..i][(code >> 6) & 3];
        let result = match code & 15 {
            2 => format!("({a}*{b})"),
            3 => format!("({a}+{b})"),
            4 => format!("({a}-{b})"),
            5 => format!("vec4(normalize(({a}).xyz),0.0)"),
            6 => format!("min({a},{b})"),
            7 => format!("max({a},{b})"),
            8 => format!("clamp({a},0.0,1.0)"),
            9 => format!("vec4(pow(({a}).x,({b}).x))"),
            12 => format!("({a}/{b})"),
            13 => format!("abs({a})"),
            14 => format!("vec4(dot(({a}).xyz,({b}).xyz))"),
            15 => format!("vec4(dot({a},{b}))"),
            _ => panic!("invalid fragment operation"),
        };
        code >>= 8;
        if code == 0 {
            return result;
        }
        if i < 4 {
            r[i] = result
        }
    }
    panic!("invalid fragment size")
}
fn fragment(op: usize) -> u32 {
    let generated;
    let expression = match op {
        1 => "a",
        5 => "a*texture2D(image,b.xy)",
        8 => "vec4(a.rgb*texture2D(image,b.xy).rgb,a.a)",
        9 => "a*texture2D(image,b.xy)*texture2D(second,b.zw)",
        10 => "a*texture2D(image,b.xy)+texture2D(second,b.zw)",
        11 => "mix(a*texture2D(image,b.xy),texture2D(second,b.zw),texture2D(second,b.zw).a)",
        16 => "mix(texture2D(image,b.xy),a,a.a)",
        17 => "texture2D(image,b.xy)+clamp(texture2D(second,b.zw)-a,0.0,1.0)",
        25 => "texture2D(image,b.xy)*(a+vec4(texture2D(second,b.zw).rgb*diffuse,0.0))",
        24 => "vec4(a.a < 0.0 ? a.rgb : b.rgb,1.0)",
        23 => "a*visibility()",
        19 => "a*step(b.z,texture2D(image,b.xy).r)",
        _ => {
            generated = pixel_expression(if op >= PIXEL { op ^ PIXEL } else { op | 0x40 });
            generated.as_str()
        }
    };
    let vs = "#version 120\nvarying vec4 a,b; void main(){gl_Position=gl_Vertex;a=gl_MultiTexCoord0;b=gl_MultiTexCoord1;}";
    let fs = if op == 23 {
        "#version 130
uniform sampler2D image;
varying vec4 a,b;
float visibility(){
    vec2 size=vec2(textureSize(image,0));
    vec2 p=b.xy*size-0.5, f=fract(p), uv=(floor(p)+0.5)/size;
    vec4 d=vec4(texture2D(image,uv).r,texture2D(image,uv+vec2(1,0)/size).r,
                texture2D(image,uv+vec2(0,1)/size).r,texture2D(image,uv+1.0/size).r);
    vec4 t=step(vec4(b.z),d);
    return mix(mix(t.x,t.y,f.x),mix(t.z,t.w,f.x),f.y);
}
void main(){gl_FragColor=a*visibility();}"
            .to_owned()
    } else {
        format!(
            "#version 120\nuniform sampler2D image,second; uniform vec3 diffuse; varying vec4 a,b; void main(){{gl_FragColor={expression};}}"
        )
    };
    unsafe {
        let program = glCreateProgram();
        for (kind, src) in [(0x8b31, vs), (0x8b30, fs.as_str())] {
            let sh = glCreateShader(kind);
            glShaderSource(sh, 1, &src.as_ptr(), &(src.len() as i32));
            glCompileShader(sh);
            glAttachShader(program, sh);
            glDeleteShader(sh);
        }
        glLinkProgram(program);
        let mut linked = 0;
        glGetProgramiv(program, 0x8b82, &mut linked);
        assert_eq!(linked, 1);
        if matches!(op, 9..=11 | 17 | 25) {
            glUseProgram(program);
            glUniform1i(glGetUniformLocation(program, c"second".as_ptr()), 1);
        }
        program
    }
}
const TEX: u32 = 0xde1;
fn state(s: &[u32]) {
    let f = |i: usize| f32::from_bits(s[i]);
    let mask = |i: u32| ((s[3] >> i) & 1) as u8;
    unsafe {
        for (i, cap) in [0xb71, 0xb90, 0xbe2, 0xbc0, 0xb44, 0xc11, 0, 0x8037]
            .into_iter()
            .enumerate()
        {
            if cap != 0 {
                if s[2] & (1 << i) != 0 {
                    glEnable(cap)
                } else {
                    glDisable(cap)
                }
            }
        }
        glColorMask(mask(16), mask(8), mask(0), mask(24));
        glDepthMask(s[4] as u8);
        glDepthFunc(s[5]);
        glAlphaFunc(s[6], f(7));
        let alpha = |v: u32| ((v >> 16) & 0xfff).checked_sub(1).unwrap_or(v & 0xffff);
        glBlendFuncSeparate(s[8] & 0xffff, s[9] & 0xffff, alpha(s[8]), alpha(s[9]));
        glBlendEquation(0x8006 + (s[8] >> 28));
        glCullFace(s[10]);
        glDepthRange(f(14) as f64, f(15) as f64);
        glPolygonOffset(f(16), f(17));
        glStencilFunc(s[18], s[19] as i32, s[20]);
        glStencilMask(s[21]);
        glStencilOp(s[22], s[42], s[23]);
        glViewport(s[24] as i32, s[25] as i32, s[26] as i32, s[27] as i32);
        glScissor(s[28] as i32, s[29] as i32, s[30] as i32, s[31] as i32);
        if s[0] == 4 {
            let [a, r, g, b] = s[11].to_be_bytes().map(|c| c as f32 / 255.);
            glClearColor(r, g, b, a);
            glClearDepth(f(12) as f64);
            glClearStencil(s[13] as i32);
            glClear(s[1]);
            return;
        }
        for (i, u) in s[32..42].chunks_exact(5).enumerate() {
            glActiveTexture(0x84c0 + i as u32);
            if u[0] == 0 {
                glDisable(TEX);
                continue;
            }
            assert!(u[0] < 65536);
            glEnable(TEX);
            glBindTexture(TEX, u[0]);
            glTexEnvi(0x2300, 0x2200, u[1] as i32);
            glTexParameteri(TEX, 0x2801, u[2] as i32);
            glTexParameteri(TEX, 0x2800, u[3] as i32);
            for j in 0..2 {
                glTexParameteri(
                    TEX,
                    0x2802 + j,
                    if u[4] & (1 << j) != 0 { 0x2901 } else { 0x812f },
                )
            }
        }
        glPolygonMode(0x408, if s[44] & 2 != 0 { 0x1b01 } else { 0x1b02 });
        glLineWidth(f(43));
        glShadeModel(0x1d01 - (s[44] & 1));
        glBegin(s[1]);
    }
}
#[derive(Default)]
struct Decoder {
    drawing: bool,
    programs: [u32; 26],
    dynamic: u32,
    op: usize,
    level: i32,
    gamma: Option<Vec<u32>>,
    image: Vec<u32>,
    width: usize,
    left: usize,
}
impl Decoder {
    fn decode(&mut self, mut s: &[u32]) {
        while !s.is_empty() {
            let op = s[0];
            assert_eq!(self.drawing, matches!(op, 2 | 3));
            if self.left != 0 {
                assert_eq!(op, 6)
            }
            let n = unsafe {
                match op {
                    1 | 4 => {
                        let mode = (s[44] >> 2) as usize;
                        if mode != self.op {
                            if mode >= PIXEL {
                                if self.dynamic != 0 {
                                    glDeleteProgram(self.dynamic)
                                }
                                self.dynamic = fragment(mode);
                                glUseProgram(self.dynamic);
                            } else {
                                if mode != 0 && self.programs[mode] == 0 {
                                    self.programs[mode] = fragment(mode)
                                }
                                glUseProgram(self.programs[mode]);
                            }
                            self.op = mode;
                        }
                        if mode == 25 {
                            let location =
                                glGetUniformLocation(self.programs[mode], c"diffuse".as_ptr());
                            glUniform3f(
                                location,
                                f32::from_bits(s[11]),
                                f32::from_bits(s[12]),
                                f32::from_bits(s[13]),
                            );
                        }
                        state(&s[..45]);
                        self.drawing = op == 1;
                        45
                    }
                    2 => {
                        let p = s[..13].as_ptr().cast::<f32>();
                        if self.op != 0 {
                            glMultiTexCoord4fv(0x84c0, p.add(5));
                            glMultiTexCoord4fv(0x84c1, p.add(9));
                        } else {
                            glColor4fv(p.add(5));
                            glMultiTexCoord2fv(0x84c0, p.add(9));
                            glMultiTexCoord2fv(0x84c1, p.add(11));
                        }
                        glVertex4fv(p.add(1));
                        13
                    }
                    3 => {
                        glEnd();
                        self.drawing = false;
                        1
                    }
                    5 => {
                        assert!(
                            s[1] < 65536
                                && (1..=4096).contains(&s[2])
                                && (1..=4096).contains(&s[3])
                        );
                        assert!(s[4] <= 12);
                        self.level = s[4] as i32;
                        self.width = s[2] as usize;
                        self.left = (s[2] * s[3]) as usize;
                        self.image.clear();
                        glActiveTexture(0x84c0);
                        glBindTexture(TEX, s[1]);
                        5
                    }
                    6 => {
                        let n = s[1] as usize;
                        assert!(n > 0 && n <= self.left);
                        self.image.extend_from_slice(&s[2..2 + n]);
                        self.left -= n;
                        if self.left == 0 {
                            glTexImage2D(
                                TEX,
                                self.level,
                                0x1908,
                                self.width as i32,
                                (self.image.len() / self.width) as i32,
                                0,
                                0x80e1,
                                0x1401,
                                self.image.as_ptr(),
                            )
                        }
                        2 + n
                    }
                    7 => {
                        glDeleteTextures(1, &s[1]);
                        2
                    }
                    8 => {
                        self.gamma = Some(s[1..257].to_vec());
                        257
                    }
                    _ => panic!("invalid graphics command {op}"),
                }
            };
            s = &s[n..];
        }
    }
}
mod opengl;
fn main() {
    let args: Vec<_> = std::env::args().collect();
    let (w, h) = args[2].split_once('x').unwrap();
    let (mut w, mut h) = (w.parse::<i32>().unwrap(), h.parse::<i32>().unwrap());
    let hosted = std::env::var("QUARTZ_HOST_GL").as_deref() == Ok("1");
    let size = if hosted { 264 << 20 } else { 16 << 20 };
    assert!(
        (320..=8192).contains(&w) && (200..=8192).contains(&h) && (hosted || w * h <= 2048 * 1024)
    );
    let (display, config, ctx, mut surface, x11) = init(w, h);
    let mut swap = false;
    let file = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create_new(true)
        .open(&args[1])
        .unwrap();
    file.set_len(size as u64).unwrap();
    let mut decoder = Decoder::default();
    let mut pixels = Vec::new();
    let mut provider = opengl::Provider::default();
    let measure = std::env::var_os("QUARTZ_FRAME_STATS").is_some();
    let mut previous = std::time::Instant::now();
    let mut calls = 0u64;
    let mut count = 0;
    let mut direct = false;
    unsafe {
        let addr = mmap(0, size, 3, 1, file.as_raw_fd(), 0);
        assert!(addr > 0);
        let base = addr as *mut u8;
        let flag = &*base.cast::<AtomicU32>();
        if std::env::var("QUARTZ_HOST_GL").as_deref() == Ok("1") {
            base.add(16).write_volatile(x11 as u8);
            base.add(8)
                .cast::<u32>()
                .write_volatile(u32::from_le_bytes(*b"QGL1"));
            eprintln!("Quartz host OpenGL provider available");
        }
        std::fs::write(format!("{}.ready", args[1]), "").unwrap();
        let mut last = std::time::Instant::now();
        loop {
            let op = flag.load(Ordering::Acquire);
            if op == 0 {
                if direct && last.elapsed().as_micros() < 150 {
                    std::thread::yield_now();
                } else {
                    std::thread::sleep(std::time::Duration::from_micros(300));
                }
                continue;
            }
            if x11 && op == 7 && !swap {
                let window = base.add(12).cast::<u32>().read_volatile();
                let next = eglCreateWindowSurface(display, config, window as usize, null());
                if !next.is_null() && eglMakeCurrent(display, next, next, ctx) != 0 {
                    eglDestroySurface(display, surface);
                    surface = next;
                    // Avoid waiting for compositor callbacks on hidden windows.
                    eglSwapInterval(display, 0);
                    swap = true;
                    base.add(16).write_volatile(2);
                    eprintln!("Quartz GL direct EGL presentation");
                } else {
                    if !next.is_null() {
                        eglDestroySurface(display, next);
                    }
                    eprintln!("Quartz GL using image fallback");
                }
                flag.store(0, Ordering::Release);
                continue;
            }
            if hosted && op == 6 {
                let mode = base.add(12).cast::<u32>().read_volatile();
                w = (mode & 65535) as i32;
                h = (mode >> 16) as i32;
                assert!((320..=8192).contains(&w) && (200..=8192).contains(&h));
                if !swap {
                    let next = eglCreatePbufferSurface(
                        display,
                        config,
                        [0x3057, w, 0x3056, h, 0x3038].as_ptr(),
                    );
                    assert!(!next.is_null() && eglMakeCurrent(display, next, next, ctx) != 0);
                    eglDestroySurface(display, surface);
                    surface = next;
                }
                eprintln!("Quartz GL resized to {w}x{h}");
                flag.store(0, Ordering::Release);
                continue;
            }
            let n = base.add(4).cast::<u32>().read_volatile() as usize;
            assert!(n <= (8 << 20) - 4096 && n % 4 == 0);
            let words = std::slice::from_raw_parts(base.add(4096).cast::<u32>(), n / 4).to_vec();
            if op == 5 {
                calls += 1;
                direct = true;
                last = std::time::Instant::now();
                let dst = base.add(8 << 20);
                if words.first() == Some(&33) {
                    let block = std::slice::from_raw_parts_mut(dst, 4096);
                    block.fill(0);
                    if let Some(bytes) = words
                        .get(1)
                        .and_then(|&offset| provider.reply.get(offset as usize..))
                    {
                        let n = bytes.len().min(block.len());
                        block[..n].copy_from_slice(&bytes[..n]);
                    }
                } else {
                    dst.cast::<u32>().write(provider.call(&words));
                }
                flag.store(0, Ordering::Release);
                continue;
            }
            decoder.decode(&words);
            if matches!(op, 2..=4) {
                assert!(!decoder.drawing && decoder.left == 0);
                let check = op == 2 && matches!(count + 1, 1 | 10 | 60);
                if op != 2 || !swap || check {
                    // Diagnostics only need a narrow strip across the middle.
                    let (y, rows) = if swap && op == 2 { (h / 2, 1) } else { (0, h) };
                    pixels.resize((w * rows) as usize, 0u32);
                    let (format, ty) = if op == 4 {
                        (0x84f9, 0x84fa)
                    } else {
                        (0x80e1, 0x1401)
                    };
                    // Presentation uses tightly packed rows even if the app changed PACK_ALIGNMENT.
                    let pack = if direct { provider.before_read() } else { 4 };
                    glReadPixels(0, y, w, rows, format, ty, pixels.as_mut_ptr());
                    if pack != 4 {
                        provider.after_read(pack)
                    }
                    let error = glGetError();
                    if error != 0 {
                        panic!("GL error {error:x}")
                    }
                    if op == 2
                        && let Some(t) = &decoder.gamma
                    {
                        for p in &mut pixels {
                            let [b, g, r, _] = p.to_le_bytes();
                            *p = ((t[r as usize] & 255) << 16)
                                | (t[g as usize] & 0xff00)
                                | (t[b as usize] >> 16 & 255);
                        }
                    }
                    if !swap || op != 2 {
                        let mut dst = base.add(8 << 20).cast::<u32>();
                        for row in pixels.chunks(w as usize).rev() {
                            std::ptr::copy_nonoverlapping(row.as_ptr(), dst, row.len());
                            dst = dst.add(row.len());
                        }
                    }
                }
                if op == 2 {
                    if swap {
                        assert_ne!(eglSwapBuffers(display, surface), 0);
                    }
                    count += 1;
                    if measure {
                        let now = std::time::Instant::now();
                        let us = now.duration_since(previous).as_micros();
                        eprintln!("QFRAME {count} {us} {calls}");
                        previous = now;
                        calls = 0;
                    }
                }
                if check {
                    let varied = pixels.iter().any(|p| (p ^ pixels[0]) & 0xffffff != 0);
                    eprintln!("Quartz GL frame {count} varied={varied}")
                }
            }
            flag.store(0, Ordering::Release);
        }
    }
}

#[test]
fn triangle_over_clear() {
    init(320, 200);
    let mut decoder = Decoder::default();
    let mut s = [0; 45];
    s[..12].copy_from_slice(&[
        4, 0x4000, 0, !0, 1, 0x201, 0x207, 0, 1, 0, 0x405, 0xff0000ff,
    ]);
    s[15] = 1f32.to_bits();
    s[18..24].copy_from_slice(&[0x207, 0, 255, 255, 0x1e00, 0x1e00]);
    s[26..28].copy_from_slice(&[320, 200]);
    s[42] = 0x1e00;
    s[43] = 1f32.to_bits();
    decoder.decode(&s);
    s[..2].copy_from_slice(&[1, 4]);
    decoder.decode(&s);
    for (x, y) in [(-0.5f32, -0.5f32), (0.5, -0.5), (0., 0.5)] {
        let mut v = [0; 13];
        v[0] = 2;
        v[1..9].copy_from_slice(&[x, y, 0., 1., 1., 0., 0., 1.].map(f32::to_bits));
        decoder.decode(&v);
    }
    decoder.decode(&[3]);
    let mut pixels = vec![0; 320 * 200];
    unsafe {
        glReadPixels(0, 0, 320, 200, 0x80e1, 0x1401, pixels.as_mut_ptr());
        assert_eq!(glGetError(), 0);
    }
    assert_eq!(pixels[0] & 0xffffff, 0x0000ff);
    assert_eq!(pixels[100 * 320 + 160] & 0xffffff, 0xff0000);
}

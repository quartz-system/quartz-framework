unsafe extern "C" {
    fn glBindFragDataLocation(program: u32, index: u32, name: *const i8);
    fn glBindAttribLocation(x0: u32, x1: u32, x2: *const i8);
    fn glBindBuffer(x0: u32, x1: u32);
    fn glBindBufferBase(x0: u32, x1: u32, x2: u32);
    fn glBindBufferRange(x0: u32, x1: u32, x2: u32, x3: isize, x4: isize);
    fn glBufferData(x0: u32, x1: isize, x2: *const u8, x3: u32);
    fn glBufferSubData(x0: u32, x1: isize, x2: isize, x3: *const u8);
    fn glCompressedTexImage2D(
        x0: u32,
        x1: i32,
        x2: u32,
        x3: i32,
        x4: i32,
        x5: i32,
        x6: i32,
        x7: *const u8,
    );
    fn glCompressedTexImage3D(
        x0: u32,
        x1: i32,
        x2: u32,
        x3: i32,
        x4: i32,
        x5: i32,
        x6: i32,
        x7: i32,
        x8: *const u8,
    );
    fn glCompressedTexSubImage2D(
        x0: u32,
        x1: i32,
        x2: i32,
        x3: i32,
        x4: i32,
        x5: i32,
        x6: u32,
        x7: i32,
        x8: *const u8,
    );
    fn glCompressedTexSubImage3D(
        x0: u32,
        x1: i32,
        x2: i32,
        x3: i32,
        x4: i32,
        x5: i32,
        x6: i32,
        x7: i32,
        x8: u32,
        x9: i32,
        x10: *const u8,
    );
    fn glDrawBuffers(x0: i32, x1: *const u32);
    fn glDrawElements(x0: u32, x1: i32, x2: u32, x3: *const u8);
    fn glEnableVertexAttribArray(x0: u32);
    fn glGetActiveAttrib(
        x0: u32,
        x1: u32,
        x2: i32,
        x3: *mut i32,
        x4: *mut i32,
        x5: *mut u32,
        x6: *mut i8,
    );
    fn glGetActiveUniform(
        x0: u32,
        x1: u32,
        x2: i32,
        x3: *mut i32,
        x4: *mut i32,
        x5: *mut u32,
        x6: *mut i8,
    );
    fn glGetActiveUniformBlockName(x0: u32, x1: u32, x2: i32, x3: *mut i32, x4: *mut i8);
    fn glGetActiveUniformBlockiv(x0: u32, x1: u32, x2: u32, x3: *mut i32);
    fn glGetActiveUniformName(x0: u32, x1: u32, x2: i32, x3: *mut i32, x4: *mut i8);
    fn glGetActiveUniformsiv(x0: u32, x1: i32, x2: *const u32, x3: u32, x4: *mut i32);
    fn glGetAttachedShaders(x0: u32, x1: i32, x2: *mut i32, x3: *mut u32);
    fn glGetAttribLocation(x0: u32, x1: *const i8) -> i32;
    fn glGetBooleanv(x0: u32, x1: *mut u8);
    fn glGetDoublev(x0: u32, x1: *mut f64);
    fn glGetFloatv(x0: u32, x1: *mut f32);
    fn glGetFramebufferAttachmentParameteriv(x0: u32, x1: u32, x2: u32, x3: *mut i32);
    fn glGetIntegeri_v(x0: u32, x1: u32, x2: *mut i32);
    fn glGetIntegerv(x0: u32, x1: *mut i32);
    fn glGetQueryObjectiv(x0: u32, x1: u32, x2: *mut i32);
    fn glGetQueryObjectuiv(x0: u32, x1: u32, x2: *mut u32);
    fn glGetQueryiv(x0: u32, x1: u32, x2: *mut i32);
    fn glGetRenderbufferParameteriv(x0: u32, x1: u32, x2: *mut i32);
    fn glGetShaderSource(x0: u32, x1: i32, x2: *mut i32, x3: *mut i8);
    fn glGetStringi(x0: u32, x1: u32) -> *const u8;
    fn glGetTexLevelParameterfv(x0: u32, x1: i32, x2: u32, x3: *mut f32);
    fn glGetTexLevelParameteriv(x0: u32, x1: i32, x2: u32, x3: *mut i32);
    fn glGetTexParameterfv(x0: u32, x1: u32, x2: *mut f32);
    fn glGetTexParameteriv(x0: u32, x1: u32, x2: *mut i32);
    fn glGetUniformBlockIndex(x0: u32, x1: *const i8) -> u32;
    fn glGetUniformIndices(x0: u32, x1: i32, x2: *const *const i8, x3: *mut u32);
    fn glGetVertexAttribPointerv(x0: u32, x1: u32, x2: *mut *mut u8);
    fn glGetVertexAttribdv(x0: u32, x1: u32, x2: *mut f64);
    fn glGetVertexAttribfv(x0: u32, x1: u32, x2: *mut f32);
    fn glGetVertexAttribiv(x0: u32, x1: u32, x2: *mut i32);
    fn glPixelStorei(x0: u32, x1: i32);
    fn glTexImage3D(
        x0: u32,
        x1: i32,
        x2: u32,
        x3: i32,
        x4: i32,
        x5: i32,
        x6: i32,
        x7: u32,
        x8: u32,
        x9: *const u8,
    );
    fn glTexParameterfv(x0: u32, x1: u32, x2: *mut f32);
    fn glTexSubImage2D(
        x0: u32,
        x1: i32,
        x2: i32,
        x3: i32,
        x4: i32,
        x5: i32,
        x6: u32,
        x7: u32,
        x8: *const u8,
    );
    fn glTexSubImage3D(
        x0: u32,
        x1: i32,
        x2: i32,
        x3: i32,
        x4: i32,
        x5: i32,
        x6: i32,
        x7: i32,
        x8: u32,
        x9: u32,
        x10: *const u8,
    );
    fn glUniformMatrix2fv(x0: i32, x1: i32, x2: u8, x3: *const f32);
    fn glUniformMatrix3fv(x0: i32, x1: i32, x2: u8, x3: *const f32);
    fn glUniformMatrix4fv(x0: i32, x1: i32, x2: u8, x3: *const f32);
    fn glVertexAttribPointer(x0: u32, x1: i32, x2: u32, x3: u8, x4: i32, x5: *const u8);
}
unsafe extern "C" {
    fn glGetBufferParameteriv(t: u32, key: u32, v: *mut i32);
    fn glGetBufferSubData(t: u32, o: isize, n: isize, p: *mut u8);
    fn glGetnUniformfv(p: u32, l: i32, n: i32, data: *mut f32);
    fn glGetnUniformiv(p: u32, l: i32, n: i32, data: *mut i32);
    fn glGetnTexImage(t: u32, l: i32, f: u32, ty: u32, n: i32, p: *mut u8);
    fn glGetnCompressedTexImage(t: u32, l: i32, n: i32, p: *mut u8);
}
fn integer(k: u32) -> i32 {
    let mut v = 0;
    unsafe { glGetIntegerv(k, &mut v) };
    v
}
fn buffer(t: u32) -> bool {
    matches!(t, 0x8892 | 0x8893 | 0x8a11)
}
impl Provider {
    fn extra(&mut self, op: u32, a: u32, b: u32, w: &[u32], data: &[u8]) -> u32 {
        self.reply.clear();
        let p = self.upload.as_ptr();
        let len = self.upload.len();
        unsafe {
            match op {
                240 => {
                    let s = if b == !0 {
                        glGetString(a).cast::<i8>()
                    } else {
                        glGetStringi(a, b).cast()
                    };
                    if s.is_null() {
                        return 0;
                    }
                    self.reply
                        .extend_from_slice(CStr::from_ptr(s).to_bytes_with_nul());
                }
                239 | 241..=244 => {
                    let Ok(name) = CStr::from_bytes_with_nul(data) else {
                        return !0;
                    };
                    let ptr = name.as_ptr();
                    match op {
                        239 => glBindFragDataLocation(a, b, ptr),
                        241 => glBindAttribLocation(a, b, ptr),
                        242 => return glGetAttribLocation(a, ptr) as u32,
                        243 => return glGetUniformBlockIndex(a, ptr),
                        _ => {
                            let mut id = !0;
                            glGetUniformIndices(a, 1, &ptr, &mut id);
                            return id;
                        }
                    }
                }
                245 if buffer(a) => glBindBuffer(a, b),
                246 if a == 0x8a11 && w.len() == 1 => glBindBufferBase(a, b, w[0]),
                247 if a == 0x8a11 && w.len() == 3 => {
                    glBindBufferRange(a, b, w[0], w[1] as isize, w[2] as isize)
                }
                248 if buffer(a) && w.len() == 2 && w[0] <= 64 << 20 => {
                    if w[1] == 0 && w[0] as usize != len {
                        return !0;
                    }
                    glBufferData(a, w[0] as isize, if w[1] == 0 { p } else { null() }, b)
                }
                249 if buffer(a) && w.len() == 1 && w[0] as usize == len => {
                    glBufferSubData(a, b as isize, len as isize, p)
                }
                250 if buffer(a) && matches!(b, 0x88b8..=0x88ba) => {
                    let mut n = 0;
                    glGetBufferParameteriv(a, 0x8764, &mut n);
                    if !(1..=64 << 20).contains(&n) {
                        return !0;
                    }
                    if b == 0x88b9 {
                        return n as u32;
                    }
                    self.reply.resize(n as usize, 0);
                    glGetBufferSubData(a, 0, n as isize, self.reply.as_mut_ptr())
                }
                251 => glEnableVertexAttribArray(a),
                252 if w.len() == 4 && integer(0x8894) != 0 => glVertexAttribPointer(
                    a,
                    w[0] as i32,
                    b,
                    w[1] as u8,
                    w[2] as i32,
                    w[3] as usize as *const u8,
                ),
                253 if w.len() == 2 && integer(0x8895) != 0 => {
                    glDrawElements(a, w[0] as i32, b, w[1] as usize as *const u8)
                }
                254 if data.len() == a as usize * 4 => glDrawBuffers(a as i32, w.as_ptr()),
                255 if matches!(a, 0xd05 | 0xcf5) && matches!(b, 1 | 2 | 4 | 8) => {
                    glPixelStorei(a, b as i32)
                }
                256 if w.len() == (if matches!(b, 0x1004 | 0x8e46) { 4 } else { 1 }) => {
                    glTexParameterfv(a, b, w.as_ptr() as *mut f32)
                }
                257..=259 if w.len() == 1 && len == b as usize * (op as usize - 255).pow(2) * 4 => {
                    let set = match op {
                        257 => glUniformMatrix2fv,
                        258 => glUniformMatrix3fv,
                        _ => glUniformMatrix4fv,
                    };
                    set(a as i32, b as i32, w[0] as u8, p.cast());
                }
                260..=279 => return self.values(op, a, b, w),
                280..=287 => return self.reflect(op, a, b, w),
                290..=299 => return self.image(op, a, b, w),
                _ => return !0,
            }
        }
        self.reply.len() as u32
    }
}
impl Provider {
    fn values(&mut self, op: u32, a: u32, b: u32, w: &[u32]) -> u32 {
        let mut storage = [0u64; 1024];
        let ptr = storage.as_mut_ptr();
        let c = w.first().copied().unwrap_or(0);
        let n = match op {
            260..=264 => match a {
                0x0ba2 | 0x0c10 | 0x0c22 | 0x0c23 | 0x8005 => 4,
                0x0b70 | 0x0d3a | 0x846d | 0x846e | 0x0b12 | 0x0b22 => 2,
                0x86a3 => integer(0x86a2),
                0x8df8 => integer(0x8df9),
                0x87ff => integer(0x87fe),
                _ => 1,
            },
            271 | 272 if matches!(b, 0x1004 | 0x8e46) => 4,
            273..=275 if b == 0x8626 => 4,
            278 | 279 => uniform_width(a, b as i32),
            _ => 1,
        };
        if !(1..=1024).contains(&n) {
            return !0;
        }
        let size = unsafe {
            match op {
                260 => {
                    glGetBooleanv(a, ptr.cast());
                    size_of::<u8>()
                }
                261 => {
                    glGetDoublev(a, ptr.cast());
                    size_of::<f64>()
                }
                262 => {
                    glGetFloatv(a, ptr.cast());
                    size_of::<f32>()
                }
                263 => {
                    glGetIntegerv(a, ptr.cast());
                    size_of::<i32>()
                }
                264 => {
                    glGetIntegeri_v(a, b, ptr.cast());
                    size_of::<i32>()
                }
                265 => {
                    glGetQueryObjectiv(a, b, ptr.cast());
                    size_of::<i32>()
                }
                266 => {
                    glGetQueryObjectuiv(a, b, ptr.cast());
                    size_of::<u32>()
                }
                267 => {
                    glGetQueryiv(a, b, ptr.cast());
                    size_of::<i32>()
                }
                268 => {
                    glGetRenderbufferParameteriv(a, b, ptr.cast());
                    size_of::<i32>()
                }
                269 => {
                    glGetTexLevelParameterfv(a, b as i32, c, ptr.cast());
                    size_of::<f32>()
                }
                270 => {
                    glGetTexLevelParameteriv(a, b as i32, c, ptr.cast());
                    size_of::<i32>()
                }
                271 => {
                    glGetTexParameterfv(a, b, ptr.cast());
                    size_of::<f32>()
                }
                272 => {
                    glGetTexParameteriv(a, b, ptr.cast());
                    size_of::<i32>()
                }
                273 => {
                    glGetVertexAttribdv(a, b, ptr.cast());
                    size_of::<f64>()
                }
                274 => {
                    glGetVertexAttribfv(a, b, ptr.cast());
                    size_of::<f32>()
                }
                275 => {
                    glGetVertexAttribiv(a, b, ptr.cast());
                    size_of::<i32>()
                }
                276 => {
                    glGetVertexAttribPointerv(a, b, ptr.cast());
                    size_of::<*mut u8>()
                }
                277 => {
                    glGetFramebufferAttachmentParameteriv(a, b, c, ptr.cast());
                    size_of::<i32>()
                }
                278 => {
                    glGetnUniformfv(a, b as i32, 64, ptr.cast());
                    size_of::<f32>()
                }
                279 => {
                    glGetnUniformiv(a, b as i32, 64, ptr.cast());
                    size_of::<i32>()
                }
                _ => return !0,
            }
        };
        self.reply.extend_from_slice(unsafe {
            std::slice::from_raw_parts(ptr.cast(), size * n as usize)
        });
        self.reply.len() as u32
    }
}
fn uniform_width(program: u32, location: i32) -> i32 {
    unsafe {
        let mut count = 0;
        glGetProgramiv(program, 0x8b86, &mut count);
        let mut name = [0i8; 1024];
        for i in 0..count {
            let (mut size, mut ty) = (0, 0);
            glGetActiveUniform(
                program,
                i as u32,
                1024,
                std::ptr::null_mut(),
                &mut size,
                &mut ty,
                name.as_mut_ptr(),
            );
            let start = glGetUniformLocation(program, name.as_ptr());
            if start >= 0 && location >= start && location - start < size {
                return match ty {
                    0x8b50 | 0x8b53 | 0x8b57 | 0x8dc6 => 2,
                    0x8b51 | 0x8b54 | 0x8b58 | 0x8dc7 => 3,
                    0x8b52 | 0x8b55 | 0x8b59 | 0x8dc8 | 0x8b5a => 4,
                    0x8b5b => 9,
                    0x8b5c => 16,
                    0x8b65 | 0x8b67 => 6,
                    0x8b66 | 0x8b69 => 8,
                    0x8b68 | 0x8b6a => 12,
                    _ => 1,
                };
            }
        }
    }
    1
}
impl Provider {
    fn reflect(&mut self, op: u32, a: u32, b: u32, w: &[u32]) -> u32 {
        let (mut len, mut size, mut ty) = (0, 0i32, 0u32);
        let mut result = vec![0u32; 32769];
        let p = result.as_mut_ptr();
        unsafe {
            match op {
                280 | 281 => {
                    let get = if op == 280 {
                        glGetActiveAttrib
                    } else {
                        glGetActiveUniform
                    };
                    get(a, b, 131064, &mut len, &mut size, &mut ty, p.add(2).cast());
                    result[0] = size as u32;
                    result[1] = ty;
                    len += 8
                }
                282 => glGetActiveUniformBlockName(a, b, 131072, &mut len, p.cast()),
                283 => glGetActiveUniformName(a, b, 131072, &mut len, p.cast()),
                284 => glGetShaderSource(a, 131073, &mut len, p.cast()),
                285 => {
                    glGetAttachedShaders(a, b.min(32768) as i32, &mut len, p);
                    len *= 4
                }
                286 if w.len() == 1 => {
                    let mut count = 1;
                    if w[0] == 0x8a43 {
                        glGetActiveUniformBlockiv(a, b, 0x8a42, &mut count)
                    }
                    if !(0..=32768).contains(&count) {
                        return !0;
                    }
                    glGetActiveUniformBlockiv(a, b, w[0], p.cast());
                    len = count * 4;
                }
                287 => {
                    glGetActiveUniformsiv(a, w.len() as i32, w.as_ptr(), b, p.cast());
                    len = w.len() as i32 * 4
                }
                _ => return !0,
            }
            self.reply
                .extend_from_slice(std::slice::from_raw_parts(p.cast(), len as usize));
        }
        len as u32
    }
}
impl Provider {
    fn image(&mut self, op: u32, t: u32, level: u32, w: &[u32]) -> u32 {
        let l = level as i32;
        if op >= 298 {
            let dim = |key| {
                let mut n = 0;
                unsafe { glGetTexLevelParameteriv(t, l, key, &mut n) }
                n as u32
            };
            let n = if op == 299 {
                dim(0x86a0) as usize
            } else {
                let &[f, ty] = w else { return !0 };
                let Some(n) = pixel_bytes(
                    dim(0x1000),
                    dim(0x1001),
                    dim(0x8071),
                    f,
                    ty,
                    integer(0xd05) as u32,
                ) else {
                    return !0;
                };
                n
            };
            if n > 64 << 20 {
                return !0;
            }
            self.reply.resize(n, 0);
            let p = self.reply.as_mut_ptr();
            unsafe {
                if op == 299 {
                    glGetnCompressedTexImage(t, l, n as i32, p)
                } else {
                    glGetnTexImage(t, l, w[0], w[1], n as i32, p)
                }
            }
            return n as u32;
        }
        let &[x, y, z, w, h, d, i, f, ty, size, n] = w else {
            return !0;
        };
        if w > 16384 || h > 16384 || d > 2048 || op % 2 == 0 && d != 1 || n > 64 << 20 {
            return !0;
        }
        let p = if size == 0 {
            if matches!(op, 292 | 293 | 296 | 297) {
                return !0;
            }
            null()
        } else {
            let expected = if op >= 294 {
                Some(n as usize)
            } else {
                pixel_bytes(w, h, d, f, ty, integer(0xcf5) as u32)
            };
            if expected != Some(size as usize) || self.upload.len() != size as usize {
                return !0;
            }
            self.upload.as_ptr()
        };
        let [x, y, z, w, h, d, n] = [x, y, z, w, h, d, n].map(|v| v as i32);
        unsafe {
            match op {
                290 => glTexImage2D(t, l, i as i32, w, h, 0, f, ty, p.cast()),
                291 => glTexImage3D(t, l, i, w, h, d, 0, f, ty, p),
                292 => glTexSubImage2D(t, l, x, y, w, h, f, ty, p),
                293 => glTexSubImage3D(t, l, x, y, z, w, h, d, f, ty, p),
                294 => glCompressedTexImage2D(t, l, i, w, h, 0, n, p),
                295 => glCompressedTexImage3D(t, l, i, w, h, d, 0, n, p),
                296 => glCompressedTexSubImage2D(t, l, x, y, w, h, i, n, p),
                297 => glCompressedTexSubImage3D(t, l, x, y, z, w, h, d, i, n, p),
                _ => return !0,
            }
        }
        self.upload.clear();
        0
    }
}
impl Provider {
    pub(super) fn before_read(&mut self)->i32{
        unsafe {
            let mut err=glGetError();
            while err!=0{
                if self.pending_error==0{self.pending_error=err;}
                err=glGetError()
            }
            let pack=integer(0xd05);
            if pack!=4{glPixelStorei(0xd05,4)}
            pack
        }
    }
    pub(super) fn after_read(&self,pack:i32){unsafe{glPixelStorei(0xd05,pack)}}
}

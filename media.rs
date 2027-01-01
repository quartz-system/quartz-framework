//! Broker-only X11 and PulseAudio. CLI launches need neither installed.
use std::ffi::{c_char, c_void};
use std::ptr::null_mut;
type Ptr = *mut c_void;
unsafe extern "C" {
    fn dlopen(name: *const c_char, flags: i32) -> Ptr;
    fn dlsym(lib: Ptr, name: *const c_char) -> Ptr;
    fn dlclose(lib: Ptr) -> i32;
}
struct Library(Ptr);
impl Drop for Library {
    fn drop(&mut self) {
        unsafe {
            dlclose(self.0);
        }
    }
}
// Resolve the small host ABI once, keeping the library alive with its functions.
macro_rules! api {
    ($name:ident,$file:literal,$($func:ident($($arg:ty),*)->$result:ty;)+)=>{
        #[allow(non_snake_case)]
        struct $name { _lib:Library,$($func:unsafe extern "C" fn($($arg),*)->$result,)+ }
        impl $name {
            fn load()->Option<Self>{unsafe{
                let handle=dlopen($file.as_ptr(),2);
                if handle.is_null(){return None}
                let lib=Library(handle);
                Some(Self{ $($func:{
                    let p=dlsym(handle,concat!(stringify!($func),"\0").as_ptr().cast());
                    if p.is_null(){return None}
                    std::mem::transmute::<Ptr,unsafe extern "C" fn($($arg),*)->$result>(p)
                },)+ _lib:lib })
            }}
        }
    };
}

api!(Pulse,c"libpulse-simple.so.0",
    pa_simple_new(Ptr,*const c_char,i32,Ptr,*const c_char,*const Spec,Ptr,Ptr,Ptr)->Ptr;
    pa_simple_write(Ptr,*const u8,usize,Ptr)->i32;
    pa_simple_free(Ptr)->();
);
#[repr(C)]
struct Spec {
    format: i32,
    rate: u32,
    channels: u8,
}
// Keep blocking Pulse calls off the dispatcher. Backpressure after 40 ms.
use std::sync::mpsc::{SyncSender, TrySendError, sync_channel};
type Period = [u8; 1920];
#[derive(Default)]
pub struct Sound(Option<SyncSender<Period>>);
impl Sound {
    pub fn play(&mut self, b: &[u8]) -> i32 {
        if self.0.is_none() {
            let (tx, rx) = sync_channel::<Period>(4);
            let worker = std::thread::Builder::new().spawn(move || unsafe {
                let Some(api) = Pulse::load() else { return };
                let spec = Spec {
                    format: 3,
                    rate: 48000,
                    channels: 2,
                };
                let nil = null_mut();
                let p = (api.pa_simple_new)(
                    nil,
                    c"quartz".as_ptr(),
                    1,
                    nil,
                    c"playback".as_ptr(),
                    &spec,
                    nil,
                    nil,
                    nil,
                );
                if p.is_null() {
                    return;
                }
                for period in rx {
                    if (api.pa_simple_write)(p, period.as_ptr(), period.len(), nil) < 0 {
                        break;
                    }
                }
                (api.pa_simple_free)(p);
            });
            if worker.is_err() {
                return -1;
            }
            self.0 = Some(tx);
        }
        let Ok(period) = Period::try_from(b) else {
            return -1;
        };
        match self.0.as_ref().unwrap().try_send(period) {
            Ok(()) => 1920,
            Err(TrySendError::Full(_)) => libquartz::WOULD_BLOCK,
            Err(TrySendError::Disconnected(_)) => -1,
        }
    }
}

api!(X,c"libX11.so.6",
    XOpenDisplay(Ptr)->Ptr;
    XCloseDisplay(Ptr)->i32;
    XDefaultRootWindow(Ptr)->usize;
    XDefaultScreen(Ptr)->i32;
    XDefaultVisual(Ptr,i32)->Ptr;
    XDefaultDepth(Ptr,i32)->i32;
    XDefaultGC(Ptr,i32)->Ptr;
    XCreateSimpleWindow(Ptr,usize,i32,i32,u32,u32,u32,usize,usize)->usize;
    XStoreName(Ptr,usize,*const c_char)->i32;
    XSelectInput(Ptr,usize,i64)->i32;
    XkbSetDetectableAutoRepeat(Ptr,i32,*mut i32)->i32;
    XDefineCursor(Ptr,usize,usize)->i32;
    XMapWindow(Ptr,usize)->i32;
    XCreateImage(Ptr,Ptr,u32,i32,i32,Ptr,u32,u32,i32,i32)->Ptr;
    XPutImage(Ptr,usize,Ptr,Ptr,i32,i32,i32,i32,u32,u32)->i32;
    XFree(Ptr)->i32;
    XSync(Ptr,i32)->i32;
    XFlush(Ptr)->i32;
    XGrabPointer(Ptr,usize,i32,u32,i32,i32,usize,usize,usize)->i32;
    XUngrabPointer(Ptr,usize)->i32;
    XWarpPointer(Ptr,usize,usize,i32,i32,u32,u32,i32,i32)->i32;
    XGetInputFocus(Ptr,*mut usize,*mut i32)->i32;
    XCreateBitmapFromData(Ptr,usize,*const u8,u32,u32)->usize;
    XCreatePixmapCursor(Ptr,usize,usize,Ptr,Ptr,u32,u32)->usize;
    XFreePixmap(Ptr,usize)->i32;
    XCheckTypedWindowEvent(Ptr,usize,i32,*mut Event)->i32;
    XPutBackEvent(Ptr,*mut Event)->i32;
    XPending(Ptr)->i32;
    XNextEvent(Ptr,*mut Event)->i32;
    XSendEvent(Ptr,usize,i32,i64,*mut Event)->i32;
    XInternAtom(Ptr,*const c_char,i32)->usize;
    XSetWMProtocols(Ptr,usize,*mut usize,i32)->i32;
);
#[repr(C)]
#[derive(Default)]
struct Event {
    kind: i32,
    serial: usize,
    send: i32,
    display: Ptr,
    window: usize,
    root: usize,
    sub: usize,
    time: usize,
    x: i32,
    y: i32,
    rx: i32,
    ry: i32,
    state: u32,
    code: u32,
    rest: [usize; 16],
}
unsafe fn image(api: &X, d: Ptr, mode: [u16; 2]) -> (Vec<u8>, Ptr) {
    unsafe {
        let s = (api.XDefaultScreen)(d);
        let [width, height] = mode.map(u32::from);
        let mut pixels = vec![0; (4 * width * height) as usize];
        let image = (api.XCreateImage)(
            d,
            (api.XDefaultVisual)(d, s),
            24,
            2,
            0,
            pixels.as_mut_ptr().cast(),
            width,
            height,
            32,
            (width * 4) as i32,
        );

        (pixels, image)
    }
}
struct Surface {
    api: X,
    d: Ptr,
    w: usize,
    gc: Ptr,
    image: Ptr,
    pixels: Vec<u8>,
    last: Option<(i32, i32)>,
    buttons: u8,
    close: usize,
    cursor: usize,
    captured: bool,
    center: (i32, i32),
    menu: Option<(i32, i32)>,
}
impl Surface {
    fn release(&mut self) {
        if self.captured {
            unsafe {
                (self.api.XUngrabPointer)(self.d, 0);
                (self.api.XFlush)(self.d);
            }
            self.captured = false;
            self.last = self.menu;
            self.buttons = 0;
        }
    }
    fn recenter(&self) {
        // A compositor can coalesce the synthetic center event. Never wait for it.
        unsafe {
            (self.api.XWarpPointer)(self.d, 0, self.w, 0, 0, 0, 0, self.center.0, self.center.1);
            (self.api.XFlush)(self.d);
        }
    }
}
impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            // The Vec owns the image data.
            if !self.image.is_null() {
                (self.api.XFree)(self.image);
            }
            (self.api.XCloseDisplay)(self.d);
        }
    }
}
#[derive(Default)]
pub struct Window(Option<Surface>);
impl Window {
    fn open(&mut self, mode: [u16; 2]) -> Option<&mut Surface> {
        if self.0.is_none() {
            unsafe {
                let api = X::load()?;
                let d = (api.XOpenDisplay)(null_mut());
                if d.is_null() {
                    return None;
                }
                let s = (api.XDefaultScreen)(d);
                if (api.XDefaultDepth)(d, s) != 24 {
                    (api.XCloseDisplay)(d);
                    return None;
                }
                let [width, height] = mode.map(u32::from);
                let w = (api.XCreateSimpleWindow)(
                    d,
                    (api.XDefaultRootWindow)(d),
                    0,
                    0,
                    width,
                    height,
                    0,
                    0,
                    0,
                );
                let gc = (api.XDefaultGC)(d, s);
                let mut close = (api.XInternAtom)(d, c"WM_DELETE_WINDOW".as_ptr(), 0);
                (api.XSetWMProtocols)(d, w, &mut close, 1);
                let title = std::env::var("QUARTZ_APP_TITLE").ok().and_then(|s| std::ffi::CString::new(s).ok());
                (api.XStoreName)(d, w, title.as_deref().unwrap_or(c"quartz").as_ptr());
                (api.XSelectInput)(d, w, 1 | 2 | 4 | 8 | 64 | 32 | (1 << 17) | (1 << 21));
                // Keep repeat presses for text entry without synthesizing key releases.
                (api.XkbSetDetectableAutoRepeat)(d, 1, null_mut());
                let mask = (api.XCreateBitmapFromData)(d, w, [0].as_ptr(), 1, 1);
                let mut black = [0usize; 2];
                let color = black.as_mut_ptr().cast();
                let cursor = (api.XCreatePixmapCursor)(d, mask, mask, color, color, 0, 0);
                (api.XFreePixmap)(d, mask);
                // A client can draw its own pointer even in an uncaptured menu.
                let center = (width as i32 / 2, height as i32 / 2);
                let menu = std::env::var_os("QUARTZ_APP_CURSOR").map(|_| center);
                if menu.is_some() {
                    (api.XDefineCursor)(d, w, cursor);
                }
                (api.XMapWindow)(d, w);
                if std::env::var_os("QUARTZ_FRAME_STATS").is_some() {
                    eprintln!("Quartz X11 window {w}");
                }
                self.0 = Some(Surface {
                    api,
                    d,
                    w,
                    gc,
                    image: null_mut(),
                    pixels: Vec::new(),
                    last: menu,
                    buttons: 0,
                    close,
                    cursor,
                    captured: false,
                    menu,
                    center,
                });
            }
        }
        self.0.as_mut()
    }
    pub fn drawable(&mut self, mode: [u16; 2]) -> Option<u32> {
        let s = self.open(mode)?;
        unsafe {
            (s.api.XSync)(s.d, 0);
        }
        Some(s.w as u32)
    }
    pub fn capture(&mut self, b: &[u8]) -> i32 {
        let Some(s) = self.0.as_mut() else { return -1 };
        if b == [0] {
            s.release();
            return 1;
        }
        if b != [1] {
            return -1;
        }
        if s.captured {
            return 1;
        }
        unsafe {
            let mut focus = 0;
            let mut revert = 0;
            (s.api.XGetInputFocus)(s.d, &mut focus, &mut revert);
            if focus != s.w {
                return -1;
            }
            if (s.api.XGrabPointer)(s.d, s.w, 0, 4 | 8 | 64, 1, 1, s.w, s.cursor, 0) != 0 {
                return -1;
            }
        }
        s.captured = true;
        s.last = Some(s.center);
        s.recenter();
        1
    }
    pub fn resize(&mut self, mode: [u16; 2], apply: impl FnOnce() -> bool) -> bool {
        let Some(s) = self.0.as_mut() else {
            return false;
        };
        if !apply() {
            return false;
        }
        if !s.image.is_null() {
            unsafe {
                (s.api.XFree)(s.image);
            }
            s.image = null_mut();
            s.pixels.clear();
        }
        s.center = (mode[0] as i32 / 2, mode[1] as i32 / 2);
        s.last = if s.captured { Some(s.center) } else { s.menu };
        if s.captured {
            s.recenter()
        }
        true
    }
    pub fn show(&mut self, mode: [u16; 2], pos: usize, b: &[u8]) -> bool {
        let Some(s) = self.open(mode) else {
            return false;
        };
        if s.image.is_null() {
            (s.pixels, s.image) = unsafe { image(&s.api, s.d, mode) };
            if s.image.is_null() {
                return false;
            }
        }
        let end = pos + b.len();
        s.pixels[pos..end].copy_from_slice(b);
        if end == s.pixels.len() {
            unsafe {
                // A client can keep presenting without reading input. Release
                // the grab now and preserve the focus event for its next poll.
                if s.captured {
                    let mut e = Event::default();
                    if (s.api.XCheckTypedWindowEvent)(s.d, s.w, 10, &mut e) != 0 {
                        s.release();
                        (s.api.XPutBackEvent)(s.d, &mut e);
                    }
                }
                (s.api.XPutImage)(
                    s.d,
                    s.w,
                    s.gc,
                    s.image,
                    0,
                    0,
                    0,
                    0,
                    mode[0].into(),
                    mode[1].into(),
                );
                (s.api.XFlush)(s.d);
            }
        }
        true
    }
    pub fn poll(&mut self, mode: [u16; 2], b: &mut [u8]) -> i32 {
        if b.len() < 8 {
            return -1;
        }
        let Some(s) = self.open(mode) else { return -1 };
        let mut e = Event::default();
        for _ in 0..32 {
            unsafe {
                if (s.api.XPending)(s.d) == 0 {
                    return 0;
                }
                (s.api.XNextEvent)(s.d, &mut e);
            }
            match e.kind {
                22 => {
                    unsafe { while (s.api.XCheckTypedWindowEvent)(s.d, s.w, 22, &mut e) != 0 {} }
                    // XConfigureEvent width and height overlap XKeyEvent.time on x86_64.
                    let w = (e.time as u32).clamp(320, 8192) as u16;
                    let h = ((e.time >> 32) as u32).clamp(200, 8192) as u16;
                    if [w, h] == mode {
                        continue;
                    }
                    b[..4].copy_from_slice(&[5, 0, 0, 0]);
                    b[4..6].copy_from_slice(&w.to_le_bytes());
                    b[6..8].copy_from_slice(&h.to_le_bytes());
                    return 8;
                }
                2 | 3 if e.code == 36 && e.state & 8 != 0 => {
                    // Alt+Enter. Ask the window manager and let ConfigureNotify resize the surface.
                    if e.kind == 2 {
                        unsafe {
                            let atom = s.api.XInternAtom;
                            // XClientMessageEvent overlays message_type, format and data on XKeyEvent.
                            let mut request = Event {
                                kind: 33,
                                display: s.d,
                                window: s.w,
                                root: atom(s.d, c"_NET_WM_STATE".as_ptr(), 0),
                                sub: 32,
                                time: 2, // toggle
                                x: atom(s.d, c"_NET_WM_STATE_FULLSCREEN".as_ptr(), 0) as i32,
                                state: 1,
                                ..Event::default()
                            };
                            (s.api.XSendEvent)(
                                s.d,
                                (s.api.XDefaultRootWindow)(s.d),
                                0,
                                (1 << 19) | (1 << 20),
                                &mut request,
                            );
                        }
                    }
                    continue;
                }
                2 | 3 => {
                    let key = match e.code {
                        9..=96 => (e.code - 8) as u8,
                        111 => 200,
                        113 => 203,
                        114 => 205,
                        116 => 208,
                        _ => continue,
                    };
                    if key == 1 {
                        s.release()
                    }
                    b[..8].copy_from_slice(&[1, key, (e.kind == 2) as u8, 0, 0, 0, 0, 0]);
                }
                4..=6 => {
                    if e.kind != 6 {
                        let bit = match e.code {
                            1 => 1,
                            2 => 4,
                            3 => 2,
                            _ => continue,
                        };
                        if e.kind == 4 {
                            s.buttons |= bit
                        } else {
                            s.buttons &= !bit
                        }
                    }
                    // The application integrates menu deltas from its previous
                    // cursor, independently of the crosshair and desktop pointer.
                    if !s.captured && s.menu.is_some() {
                        e.x = e.x.clamp(0, mode[0] as i32 - 1);
                        e.y = e.y.clamp(0, mode[1] as i32 - 1);
                        s.menu = Some((e.x, e.y));
                    }
                    let (x, y) = s.last.replace((e.x, e.y)).unwrap_or((e.x, e.y));
                    if s.captured && e.kind == 6 {
                        if (e.x, e.y) == s.center {
                            continue;
                        }
                        s.recenter();
                    }
                    b[..4].copy_from_slice(&[2, 0, 0, s.buttons]);
                    b[4..6].copy_from_slice(&((e.x - x) as i16).to_le_bytes());
                    b[6..8].copy_from_slice(&((e.y - y) as i16).to_le_bytes());
                }
                10 => {
                    s.release();
                    b[..8].copy_from_slice(&[4, 0, 0, 0, 0, 0, 0, 0]);
                }
                8 => {
                    s.last = if s.captured { Some(s.center) } else { s.menu };
                    continue;
                }
                // XClientMessageEvent.data.l[0] overlaps XKeyEvent.time on x86-64.
                33 if e.time == s.close => b[..8].copy_from_slice(&[3, 0, 0, 0, 0, 0, 0, 0]),
                _ => continue,
            }
            return 8;
        }
        0
    }
}

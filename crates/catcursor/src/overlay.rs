#[cfg(target_os = "linux")]
use crate::ev_sock::EventSocket;
#[cfg(target_os = "linux")]
use crate::hypr::HyprIpc;
#[cfg(target_os = "linux")]
use crate::wayland::WaylandOverlay;

pub const SURF_CAT: i32 = 0;
pub const SURF_CURSOR: i32 = 1;
pub const SURF_YARN: i32 = 2;

#[cfg(target_os = "linux")]
pub struct PlatformHost {
    wl: WaylandOverlay,
    hypr: HyprIpc,
    ev_sock: Option<EventSocket>,
    mon_w: i32,
    mon_h: i32,
    reserved_bottom: i32,
    fullscreen: bool,
}

#[cfg(target_os = "linux")]
impl PlatformHost {
    pub fn connect() -> Result<Self, &'static str> {
        let hypr = HyprIpc::connect().ok_or(
            "Hyprland IPC not found (HYPRLAND_INSTANCE_SIGNATURE / XDG_RUNTIME_DIR missing).",
        )?;
        let (mon_w, mon_h, reserved_bottom) = hypr.query_monitor();
        let fullscreen = hypr.query_fullscreen();
        let wl = WaylandOverlay::connect().ok_or("failed to connect to Wayland wlr-layer-shell overlay.")?;
        let ev_sock = EventSocket::bind();
        Ok(Self { wl, hypr, ev_sock, mon_w, mon_h, reserved_bottom, fullscreen })
    }

    pub fn init_surfaces(&mut self, cat_sz: i32, yarn_sz: i32) -> bool {
        let ok = self.wl.init_surface(SURF_CAT, cat_sz, cat_sz, "catcursor-cat")
            && self.wl.init_surface(SURF_CURSOR, 64, 64, "catcursor-wand")
            && self.wl.init_surface(SURF_YARN, yarn_sz, yarn_sz, "catcursor-yarn");
        self.wl.roundtrip();
        ok
    }

    pub fn resize_surfaces(&mut self, cat_sz: i32, yarn_sz: i32) {
        let _ = self.wl.resize_surface(SURF_CAT, cat_sz, cat_sz);
        let _ = self.wl.resize_surface(SURF_YARN, yarn_sz, yarn_sz);
    }

    pub fn poll_dispatch(&mut self) -> (bool, bool) {
        if self.wl.has_error() || !self.wl.poll_dispatch() {
            return (false, false);
        }
        let mut mon_changed = false;
        self.hypr.poll_events(&mut self.fullscreen, &mut mon_changed);
        if mon_changed {
            let (nw, nh, nr) = self.hypr.query_monitor();
            self.mon_w = nw;
            self.mon_h = nh;
            self.reserved_bottom = nr;
        }
        (true, mon_changed)
    }

    pub fn monitor_info(&self) -> (i32, i32, i32) { (self.mon_w, self.mon_h, self.reserved_bottom) }
    pub fn cursor_pos(&self) -> Option<(f64, f64)> { self.hypr.cursor_pos() }
    pub fn is_fullscreen(&self) -> bool { self.fullscreen }
    pub fn begin_frame(&mut self, id: i32) -> Option<*mut u32> { self.wl.begin_frame(id) }
    pub fn present(&mut self, id: i32, x: i32, y: i32, alpha: u8) { self.wl.present(id, x, y, alpha) }
    pub fn hide(&mut self, id: i32) { self.wl.hide(id) }
    pub fn flush(&mut self) { self.wl.flush() }

    pub fn poll_events(&mut self, buf: &mut [u8]) -> usize {
        self.ev_sock.as_ref().map(|s| s.drain(buf)).unwrap_or(0)
    }
}

// ---------------- Windows (native Win32 UpdateLayeredWindow, ~4 MB RAM) ----------------
#[cfg(target_os = "windows")]
mod win_ffi {
    use std::ffi::{c_char, c_int};
    #[repr(C)]
    pub struct WinOverlayCtx { _p: [u8; 0] }
    unsafe extern "C" {
        pub fn win_ov_create() -> *mut WinOverlayCtx;
        pub fn win_ov_destroy(ctx: *mut WinOverlayCtx);
        pub fn win_ov_poll_dispatch(ctx: *mut WinOverlayCtx) -> c_int;
        pub fn win_ov_init_surface(ctx: *mut WinOverlayCtx, id: c_int, w: c_int, h: c_int, name: *const c_char) -> c_int;
        pub fn win_ov_resize_surface(ctx: *mut WinOverlayCtx, id: c_int, w: c_int, h: c_int) -> c_int;
        pub fn win_ov_begin_frame(ctx: *mut WinOverlayCtx, id: c_int) -> *mut u32;
        pub fn win_ov_present(ctx: *mut WinOverlayCtx, id: c_int, x: c_int, y: c_int, alpha: u8);
        pub fn win_ov_hide(ctx: *mut WinOverlayCtx, id: c_int);
        pub fn win_ov_monitor_info(ctx: *mut WinOverlayCtx, w: *mut c_int, h: *mut c_int, rb: *mut c_int);
        pub fn win_ov_cursor_pos(ctx: *mut WinOverlayCtx, x: *mut f64, y: *mut f64) -> c_int;
        pub fn win_ov_is_fullscreen(ctx: *mut WinOverlayCtx) -> c_int;
        pub fn win_ov_poll_events(ctx: *mut WinOverlayCtx, buf: *mut u8, max_len: c_int) -> c_int;
    }
}

#[cfg(target_os = "windows")]
pub struct PlatformHost {
    ctx: std::ptr::NonNull<win_ffi::WinOverlayCtx>,
    mon_w: i32,
    mon_h: i32,
    reserved_bottom: i32,
}

#[cfg(target_os = "windows")]
impl PlatformHost {
    pub fn connect() -> Result<Self, &'static str> {
        let raw = unsafe { win_ffi::win_ov_create() };
        let ctx = std::ptr::NonNull::new(raw).ok_or("failed to initialize Win32 layered overlay")?;
        let (mut w, mut h, mut rb) = (1920, 1080, 0);
        unsafe { win_ffi::win_ov_monitor_info(ctx.as_ptr(), &mut w, &mut h, &mut rb) };
        Ok(Self { ctx, mon_w: w, mon_h: h, reserved_bottom: rb })
    }

    pub fn init_surfaces(&mut self, cat_sz: i32, yarn_sz: i32) -> bool {
        let n = std::ffi::CString::new("cat").unwrap();
        unsafe {
            win_ffi::win_ov_init_surface(self.ctx.as_ptr(), SURF_CAT, cat_sz, cat_sz, n.as_ptr()) == 0
                && win_ffi::win_ov_init_surface(self.ctx.as_ptr(), SURF_CURSOR, 64, 64, n.as_ptr()) == 0
                && win_ffi::win_ov_init_surface(self.ctx.as_ptr(), SURF_YARN, yarn_sz, yarn_sz, n.as_ptr()) == 0
        }
    }

    pub fn resize_surfaces(&mut self, cat_sz: i32, yarn_sz: i32) {
        unsafe {
            let _ = win_ffi::win_ov_resize_surface(self.ctx.as_ptr(), SURF_CAT, cat_sz, cat_sz);
            let _ = win_ffi::win_ov_resize_surface(self.ctx.as_ptr(), SURF_YARN, yarn_sz, yarn_sz);
        }
    }

    pub fn poll_dispatch(&mut self) -> (bool, bool) {
        let ok = unsafe { win_ffi::win_ov_poll_dispatch(self.ctx.as_ptr()) == 0 };
        let (mut w, mut h, mut rb) = (self.mon_w, self.mon_h, self.reserved_bottom);
        unsafe { win_ffi::win_ov_monitor_info(self.ctx.as_ptr(), &mut w, &mut h, &mut rb) };
        let changed = w != self.mon_w || h != self.mon_h || rb != self.reserved_bottom;
        self.mon_w = w;
        self.mon_h = h;
        self.reserved_bottom = rb;
        (ok, changed)
    }

    pub fn monitor_info(&self) -> (i32, i32, i32) { (self.mon_w, self.mon_h, self.reserved_bottom) }
    pub fn cursor_pos(&self) -> Option<(f64, f64)> {
        let (mut x, mut y) = (0.0, 0.0);
        if unsafe { win_ffi::win_ov_cursor_pos(self.ctx.as_ptr(), &mut x, &mut y) } == 0 {
            Some((x, y))
        } else {
            None
        }
    }
    pub fn is_fullscreen(&self) -> bool { unsafe { win_ffi::win_ov_is_fullscreen(self.ctx.as_ptr()) != 0 } }
    pub fn begin_frame(&mut self, id: i32) -> Option<*mut u32> {
        let p = unsafe { win_ffi::win_ov_begin_frame(self.ctx.as_ptr(), id) };
        if p.is_null() { None } else { Some(p) }
    }
    pub fn present(&mut self, id: i32, x: i32, y: i32, alpha: u8) { unsafe { win_ffi::win_ov_present(self.ctx.as_ptr(), id, x, y, alpha) } }
    pub fn hide(&mut self, id: i32) { unsafe { win_ffi::win_ov_hide(self.ctx.as_ptr(), id) } }
    pub fn flush(&mut self) {}
    pub fn poll_events(&mut self, buf: &mut [u8]) -> usize {
        unsafe { win_ffi::win_ov_poll_events(self.ctx.as_ptr(), buf.as_mut_ptr(), buf.len() as i32).max(0) as usize }
    }
}

#[cfg(target_os = "windows")]
impl Drop for PlatformHost {
    fn drop(&mut self) { unsafe { win_ffi::win_ov_destroy(self.ctx.as_ptr()) } }
}

// ---------------- macOS (native Cocoa NSPanel + CGBitmapContext, ~10 MB RAM) ----------------
#[cfg(target_os = "macos")]
mod mac_ffi {
    use std::ffi::{c_char, c_int};
    #[repr(C)]
    pub struct MacOverlayCtx { _p: [u8; 0] }
    unsafe extern "C" {
        pub fn mac_ov_create() -> *mut MacOverlayCtx;
        pub fn mac_ov_destroy(ctx: *mut MacOverlayCtx);
        pub fn mac_ov_poll_dispatch(ctx: *mut MacOverlayCtx) -> c_int;
        pub fn mac_ov_init_surface(ctx: *mut MacOverlayCtx, id: c_int, w: c_int, h: c_int, name: *const c_char) -> c_int;
        pub fn mac_ov_resize_surface(ctx: *mut MacOverlayCtx, id: c_int, w: c_int, h: c_int) -> c_int;
        pub fn mac_ov_begin_frame(ctx: *mut MacOverlayCtx, id: c_int) -> *mut u32;
        pub fn mac_ov_present(ctx: *mut MacOverlayCtx, id: c_int, x: c_int, y: c_int, alpha: u8);
        pub fn mac_ov_hide(ctx: *mut MacOverlayCtx, id: c_int);
        pub fn mac_ov_monitor_info(ctx: *mut MacOverlayCtx, w: *mut c_int, h: *mut c_int, rb: *mut c_int);
        pub fn mac_ov_cursor_pos(ctx: *mut MacOverlayCtx, x: *mut f64, y: *mut f64) -> c_int;
        pub fn mac_ov_is_fullscreen(ctx: *mut MacOverlayCtx) -> c_int;
        pub fn mac_ov_poll_events(ctx: *mut MacOverlayCtx, buf: *mut u8, max_len: c_int) -> c_int;
    }
}

#[cfg(target_os = "macos")]
pub struct PlatformHost {
    ctx: std::ptr::NonNull<mac_ffi::MacOverlayCtx>,
    mon_w: i32,
    mon_h: i32,
    reserved_bottom: i32,
}

#[cfg(target_os = "macos")]
impl PlatformHost {
    pub fn connect() -> Result<Self, &'static str> {
        let raw = unsafe { mac_ffi::mac_ov_create() };
        let ctx = std::ptr::NonNull::new(raw).ok_or("failed to initialize Cocoa overlay")?;
        let (mut w, mut h, mut rb) = (1440, 900, 0);
        unsafe { mac_ffi::mac_ov_monitor_info(ctx.as_ptr(), &mut w, &mut h, &mut rb) };
        Ok(Self { ctx, mon_w: w, mon_h: h, reserved_bottom: rb })
    }

    pub fn init_surfaces(&mut self, cat_sz: i32, yarn_sz: i32) -> bool {
        let n = std::ffi::CString::new("cat").unwrap();
        unsafe {
            mac_ffi::mac_ov_init_surface(self.ctx.as_ptr(), SURF_CAT, cat_sz, cat_sz, n.as_ptr()) == 0
                && mac_ffi::mac_ov_init_surface(self.ctx.as_ptr(), SURF_CURSOR, 64, 64, n.as_ptr()) == 0
                && mac_ffi::mac_ov_init_surface(self.ctx.as_ptr(), SURF_YARN, yarn_sz, yarn_sz, n.as_ptr()) == 0
        }
    }

    pub fn resize_surfaces(&mut self, cat_sz: i32, yarn_sz: i32) {
        unsafe {
            let _ = mac_ffi::mac_ov_resize_surface(self.ctx.as_ptr(), SURF_CAT, cat_sz, cat_sz);
            let _ = mac_ffi::mac_ov_resize_surface(self.ctx.as_ptr(), SURF_YARN, yarn_sz, yarn_sz);
        }
    }

    pub fn poll_dispatch(&mut self) -> (bool, bool) {
        let ok = unsafe { mac_ffi::mac_ov_poll_dispatch(self.ctx.as_ptr()) == 0 };
        let (mut w, mut h, mut rb) = (self.mon_w, self.mon_h, self.reserved_bottom);
        unsafe { mac_ffi::mac_ov_monitor_info(self.ctx.as_ptr(), &mut w, &mut h, &mut rb) };
        let changed = w != self.mon_w || h != self.mon_h || rb != self.reserved_bottom;
        self.mon_w = w;
        self.mon_h = h;
        self.reserved_bottom = rb;
        (ok, changed)
    }

    pub fn monitor_info(&self) -> (i32, i32, i32) { (self.mon_w, self.mon_h, self.reserved_bottom) }
    pub fn cursor_pos(&self) -> Option<(f64, f64)> {
        let (mut x, mut y) = (0.0, 0.0);
        if unsafe { mac_ffi::mac_ov_cursor_pos(self.ctx.as_ptr(), &mut x, &mut y) } == 0 {
            Some((x, y))
        } else {
            None
        }
    }
    pub fn is_fullscreen(&self) -> bool { unsafe { mac_ffi::mac_ov_is_fullscreen(self.ctx.as_ptr()) != 0 } }
    pub fn begin_frame(&mut self, id: i32) -> Option<*mut u32> {
        let p = unsafe { mac_ffi::mac_ov_begin_frame(self.ctx.as_ptr(), id) };
        if p.is_null() { None } else { Some(p) }
    }
    pub fn present(&mut self, id: i32, x: i32, y: i32, alpha: u8) { unsafe { mac_ffi::mac_ov_present(self.ctx.as_ptr(), id, x, y, alpha) } }
    pub fn hide(&mut self, id: i32) { unsafe { mac_ffi::mac_ov_hide(self.ctx.as_ptr(), id) } }
    pub fn flush(&mut self) {}
    pub fn poll_events(&mut self, buf: &mut [u8]) -> usize {
        unsafe { mac_ffi::mac_ov_poll_events(self.ctx.as_ptr(), buf.as_mut_ptr(), buf.len() as i32).max(0) as usize }
    }
}

#[cfg(target_os = "macos")]
impl Drop for PlatformHost {
    fn drop(&mut self) { unsafe { mac_ffi::mac_ov_destroy(self.ctx.as_ptr()) } }
}

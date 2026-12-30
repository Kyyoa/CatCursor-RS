use std::ffi::{CString, c_char, c_int};
use std::ptr::NonNull;

#[repr(C)]
pub struct WlOverlayCtx {
    _private: [u8; 0],
}

unsafe extern "C" {
    fn wl_ov_connect() -> *mut WlOverlayCtx;
    fn wl_ov_disconnect(ctx: *mut WlOverlayCtx);
    fn wl_ov_get_error(ctx: *mut WlOverlayCtx) -> c_int;
    fn wl_ov_poll_dispatch(ctx: *mut WlOverlayCtx) -> c_int;
    fn wl_ov_flush(ctx: *mut WlOverlayCtx);
    fn wl_ov_roundtrip(ctx: *mut WlOverlayCtx);
    fn wl_ov_init_surface(ctx: *mut WlOverlayCtx, id: c_int, w: c_int, h: c_int, ns: *const c_char) -> c_int;
    fn wl_ov_resize_surface(ctx: *mut WlOverlayCtx, id: c_int, w: c_int, h: c_int) -> c_int;
    fn wl_ov_begin_frame(ctx: *mut WlOverlayCtx, id: c_int) -> *mut u32;
    fn wl_ov_present(ctx: *mut WlOverlayCtx, id: c_int, mx: c_int, my: c_int, alpha_mul: u8);
    fn wl_ov_hide(ctx: *mut WlOverlayCtx, id: c_int);
}

pub const SURF_CAT: i32 = 0;
pub const SURF_CURSOR: i32 = 1;
pub const SURF_YARN: i32 = 2;

pub struct WaylandOverlay {
    ctx: NonNull<WlOverlayCtx>,
}

impl WaylandOverlay {
    pub fn connect() -> Option<Self> {
        let raw = unsafe { wl_ov_connect() };
        NonNull::new(raw).map(|ctx| Self { ctx })
    }

    pub fn init_surface(&mut self, id: i32, w: i32, h: i32, ns_name: &str) -> bool {
        let Ok(cns) = CString::new(ns_name) else { return false };
        unsafe { wl_ov_init_surface(self.ctx.as_ptr(), id, w, h, cns.as_ptr()) == 0 }
    }

    pub fn resize_surface(&mut self, id: i32, w: i32, h: i32) -> bool {
        unsafe { wl_ov_resize_surface(self.ctx.as_ptr(), id, w, h) == 0 }
    }

    pub fn begin_frame(&mut self, id: i32) -> Option<*mut u32> {
        let p = unsafe { wl_ov_begin_frame(self.ctx.as_ptr(), id) };
        if p.is_null() { None } else { Some(p) }
    }

    pub fn present(&mut self, id: i32, mx: i32, my: i32, alpha_mul: u8) {
        unsafe { wl_ov_present(self.ctx.as_ptr(), id, mx, my, alpha_mul) }
    }

    pub fn hide(&mut self, id: i32) {
        unsafe { wl_ov_hide(self.ctx.as_ptr(), id) }
    }

    pub fn roundtrip(&mut self) { unsafe { wl_ov_roundtrip(self.ctx.as_ptr()) } }
    pub fn flush(&mut self) { unsafe { wl_ov_flush(self.ctx.as_ptr()) } }
    pub fn has_error(&self) -> bool { unsafe { wl_ov_get_error(self.ctx.as_ptr()) != 0 } }
    pub fn poll_dispatch(&mut self) -> bool { unsafe { wl_ov_poll_dispatch(self.ctx.as_ptr()) == 0 } }
}

impl Drop for WaylandOverlay {
    fn drop(&mut self) {
        unsafe { wl_ov_disconnect(self.ctx.as_ptr()) }
    }
}

use std::ffi::{CString, c_char, c_int};
use std::ptr::NonNull;

#[repr(C)]
pub struct CatEngineHandle {
    _private: [u8; 0],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct CatFrameOut {
    pub x: f64,
    pub y: f64,
    pub hot_x: f64,
    pub hot_y: f64,
    pub scale: f64,
    pub grip_x: f64,
    pub grip_y: f64,
    pub grip_g: f64,
    pub grip_valid: c_int,
    pub yaw: f64,
    pub motion_tier: c_int,
    pub yarn_x: f64,
    pub yarn_z: f64,
    pub yarn_r: f64,
    pub yarn_ground_y: f64,
}

unsafe extern "C" {
    fn cat_engine_create(init_x: f64, init_y: f64, scale: f64) -> *mut CatEngineHandle;
    fn cat_engine_destroy(h: *mut CatEngineHandle);
    fn cat_engine_set_bounds(h: *mut CatEngineHandle, w: f64, h_px: f64);
    fn cat_engine_set_scale(h: *mut CatEngineHandle, scale: f64);
    fn cat_engine_set_speed(h: *mut CatEngineHandle, speed: c_int);
    fn cat_engine_set_fun_anims(h: *mut CatEngineHandle, enabled: c_int);
    fn cat_engine_set_edge_perch(h: *mut CatEngineHandle, on_edge: c_int);
    fn cat_engine_set_wall_edge(h: *mut CatEngineHandle, side: c_int);
    fn cat_engine_pointer_move(h: *mut CatEngineHandle, x: f64, y: f64, now_ms: f64);
    fn cat_engine_press(h: *mut CatEngineHandle, side: c_int, x: f64, y: f64, now_ms: f64);
    fn cat_engine_scroll(h: *mut CatEngineHandle, dy: f64, now_ms: f64);
    fn cat_engine_meow(h: *mut CatEngineHandle, loud: f64);
    fn cat_engine_trigger(h: *mut CatEngineHandle, action: c_int);
    fn cat_engine_last_state(h: *mut CatEngineHandle) -> *const c_char;
    fn cat_engine_grab(h: *mut CatEngineHandle, height: f64, dy: f64) -> c_int;
    fn cat_engine_drop(h: *mut CatEngineHandle);
    fn cat_engine_yarn_begin(h: *mut CatEngineHandle, px: f64, py: f64, view_w: f64, view_h: f64, scale: f64);
    fn cat_engine_yarn_carry(h: *mut CatEngineHandle, nx: f64, nz: f64, dt: f64);
    fn cat_engine_yarn_release(h: *mut CatEngineHandle);
    fn cat_engine_yarn_step(h: *mut CatEngineHandle, dt: f64, held: c_int);
    fn cat_engine_step(h: *mut CatEngineHandle, dt: f64, now_ms: f64) -> CatFrameOut;
    fn cat_engine_render_cat(
        h: *mut CatEngineHandle,
        pixels: *mut u32, w: c_int, h_px: c_int,
        ideal_x: f64, ideal_y: f64,
        view_w: f64, view_h: f64,
        coat: c_int, show_paw_pads: c_int,
    );
    fn cat_engine_render_yarn(
        h: *mut CatEngineHandle,
        pixels: *mut u32, w: c_int, h_px: c_int,
        ideal_x: f64, ideal_y: f64,
    );
    fn cat_cursor_render(
        pixels: *mut u32, w: c_int, h_px: c_int,
        style: c_int, unit_scale: f64, bx: f64, by: f64,
    );
    fn cat_cursor_hot_x() -> f64;
    fn cat_cursor_hot_y() -> f64;
    fn cat_yarn_se() -> f64;
    fn cat_yarn_ce() -> f64;
    fn cat_render_preview_ppm(
        kind: *const c_char, val: *const c_char,
        coat: c_int, pads: c_int, opacity_pct: c_int, bg_rgb: u32,
        out_path: *const c_char,
    ) -> c_int;
}

pub struct CatEngine {
    ptr: NonNull<CatEngineHandle>,
}

impl CatEngine {
    pub fn new(init_x: f64, init_y: f64, scale: f64) -> Option<Self> {
        let raw = unsafe { cat_engine_create(init_x, init_y, scale) };
        NonNull::new(raw).map(|ptr| Self { ptr })
    }

    pub fn set_bounds(&mut self, w: f64, h: f64) { unsafe { cat_engine_set_bounds(self.ptr.as_ptr(), w, h) } }
    pub fn set_scale(&mut self, scale: f64) { unsafe { cat_engine_set_scale(self.ptr.as_ptr(), scale) } }
    pub fn set_speed(&mut self, speed: i32) { unsafe { cat_engine_set_speed(self.ptr.as_ptr(), speed) } }
    pub fn set_fun_anims(&mut self, on: bool) { unsafe { cat_engine_set_fun_anims(self.ptr.as_ptr(), on as c_int) } }
    pub fn set_edge_perch(&mut self, on: bool) { unsafe { cat_engine_set_edge_perch(self.ptr.as_ptr(), on as c_int) } }
    pub fn set_wall_edge(&mut self, side: i32) { unsafe { cat_engine_set_wall_edge(self.ptr.as_ptr(), side) } }
    pub fn pointer_move(&mut self, x: f64, y: f64, now_ms: f64) { unsafe { cat_engine_pointer_move(self.ptr.as_ptr(), x, y, now_ms) } }
    pub fn press(&mut self, side: i32, x: f64, y: f64, now_ms: f64) { unsafe { cat_engine_press(self.ptr.as_ptr(), side, x, y, now_ms) } }
    pub fn scroll(&mut self, dy: f64, now_ms: f64) { unsafe { cat_engine_scroll(self.ptr.as_ptr(), dy, now_ms) } }
    pub fn meow(&mut self, loud: f64) { unsafe { cat_engine_meow(self.ptr.as_ptr(), loud) } }
    pub fn trigger(&mut self, action: i32) { unsafe { cat_engine_trigger(self.ptr.as_ptr(), action) } }
    #[allow(dead_code)]
    pub fn last_state(&self) -> String {
        unsafe {
            let p = cat_engine_last_state(self.ptr.as_ptr());
            if p.is_null() {
                return String::new();
            }
            std::ffi::CStr::from_ptr(p).to_string_lossy().into_owned()
        }
    }
    pub fn grab(&mut self, height: f64, dy: f64) -> bool { unsafe { cat_engine_grab(self.ptr.as_ptr(), height, dy) != 0 } }
    pub fn drop_grab(&mut self) { unsafe { cat_engine_drop(self.ptr.as_ptr()) } }

    pub fn yarn_begin(&mut self, px: f64, py: f64, view_w: f64, view_h: f64, scale: f64) {
        unsafe { cat_engine_yarn_begin(self.ptr.as_ptr(), px, py, view_w, view_h, scale) }
    }
    pub fn yarn_carry(&mut self, nx: f64, nz: f64, dt: f64) {
        unsafe { cat_engine_yarn_carry(self.ptr.as_ptr(), nx, nz, dt) }
    }
    pub fn yarn_release(&mut self) { unsafe { cat_engine_yarn_release(self.ptr.as_ptr()) } }
    pub fn yarn_step(&mut self, dt: f64, held: bool) { unsafe { cat_engine_yarn_step(self.ptr.as_ptr(), dt, held as c_int) } }

    pub fn step(&mut self, dt: f64, now_ms: f64) -> CatFrameOut {
        unsafe { cat_engine_step(self.ptr.as_ptr(), dt, now_ms) }
    }

    pub fn render_cat(
        &mut self,
        pixels: *mut u32, w: i32, h: i32,
        ideal_x: f64, ideal_y: f64,
        view_w: f64, view_h: f64,
        coat: i32, pads: bool,
    ) {
        unsafe {
            cat_engine_render_cat(self.ptr.as_ptr(), pixels, w, h, ideal_x, ideal_y, view_w, view_h, coat, pads as c_int)
        }
    }

    pub fn render_yarn(&mut self, pixels: *mut u32, w: i32, h: i32, ideal_x: f64, ideal_y: f64) {
        unsafe { cat_engine_render_yarn(self.ptr.as_ptr(), pixels, w, h, ideal_x, ideal_y) }
    }
}

impl Drop for CatEngine {
    fn drop(&mut self) {
        unsafe { cat_engine_destroy(self.ptr.as_ptr()) }
    }
}

pub fn render_cursor(pixels: *mut u32, w: i32, h: i32, style: i32, unit_scale: f64, bx: f64, by: f64) {
    unsafe { cat_cursor_render(pixels, w, h, style, unit_scale, bx, by) }
}

pub fn cursor_hot() -> (f64, f64) { unsafe { (cat_cursor_hot_x(), cat_cursor_hot_y()) } }
pub fn yarn_se() -> f64 { unsafe { cat_yarn_se() } }
pub fn yarn_ce() -> f64 { unsafe { cat_yarn_ce() } }

pub fn render_preview_ppm(
    kind: &str, val: &str, coat: i32, pads: bool, opacity_pct: i32, bg_rgb: u32, out_path: &str,
) -> bool {
    let Ok(k) = CString::new(kind) else { return false };
    let Ok(v) = CString::new(val) else { return false };
    let Ok(o) = CString::new(out_path) else { return false };
    unsafe { cat_render_preview_ppm(k.as_ptr(), v.as_ptr(), coat, pads as c_int, opacity_pct, bg_rgb, o.as_ptr()) == 0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trigger_paw_roll_stretch_animate() {
        let mut eng = CatEngine::new(500.0, 500.0, 0.78).expect("engine init");
        eng.set_bounds(1920.0, 1080.0);
        let mut ms = 0.0;
        for _ in 0..5 {
            ms += 16.0;
            eng.step(0.016, ms);
        }

        // Action 1: PawBoth
        eng.trigger(1);
        let mut saw_paw = false;
        for _ in 0..30 {
            ms += 16.0;
            let f = eng.step(0.016, ms);
            if eng.last_state().contains("paw") || f.motion_tier == 0 {
                saw_paw = true;
            }
        }
        assert!(saw_paw, "paw trigger did not animate (state={})", eng.last_state());

        // Action 2: Roll
        eng.trigger(2);
        let mut saw_roll = false;
        for _ in 0..20 {
            ms += 16.0;
            eng.step(0.016, ms);
            if eng.last_state().contains("roll") {
                saw_roll = true;
            }
        }
        assert!(saw_roll, "roll trigger did not enter roll state (state={})", eng.last_state());

        // Action 3: Stretch
        eng.trigger(3);
        let mut saw_stretch = false;
        for _ in 0..20 {
            ms += 16.0;
            eng.step(0.016, ms);
            if eng.last_state().contains("stretch") {
                saw_stretch = true;
            }
        }
        assert!(saw_stretch, "stretch trigger did not enter stretch state (state={})", eng.last_state());
    }
}

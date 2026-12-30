use crate::core::canvas2d::Canvas2D;
use crate::core::cat_clips::ClipId;
use crate::core::cat_controller::{CatController, FrameOut as CoreFrameOut, PawSide};
use crate::core::cat_rig::{CatCoat, CatRig, DrawOpts};
use crate::core::laser;
use crate::core::yarn::YarnBall;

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
    pub grip_valid: i32,
    pub yaw: f64,
    pub motion_tier: i32,
    pub yarn_x: f64,
    pub yarn_z: f64,
    pub yarn_r: f64,
    pub yarn_ground_y: f64,
}

/// Pure safe Rust desktop cat engine (CatRig + CatController + YarnBall + Canvas2D).
/// Zero C++ engine FFI, zero crates.io dependencies, zero GPU VRAM.
pub struct CatEngine {
    rig: CatRig,
    yarn: YarnBall,
    ctrl: CatController,
    cat_canvas: Canvas2D,
    yarn_canvas: Canvas2D,
    cursor_canvas: Canvas2D,
    last: CoreFrameOut,
    has_last: bool,
}

impl CatEngine {
    pub fn new(init_x: f64, init_y: f64, scale: f64) -> Option<Self> {
        Some(Self {
            rig: CatRig::new(),
            yarn: YarnBall::new(),
            ctrl: CatController::new(init_x, init_y, scale, false),
            cat_canvas: Canvas2D::new(0, 0),
            yarn_canvas: Canvas2D::new(0, 0),
            cursor_canvas: Canvas2D::new(64, 64),
            last: CoreFrameOut::default(),
            has_last: false,
        })
    }

    pub fn set_bounds(&mut self, w: f64, h: f64) { self.ctrl.set_bounds(w, h); }
    pub fn set_scale(&mut self, scale: f64) { self.ctrl.set_scale(scale); }
    pub fn set_speed(&mut self, speed: i32) { self.ctrl.set_follow_speed(speed); }
    pub fn set_fun_anims(&mut self, on: bool) { self.ctrl.set_fun_animations(on); }
    pub fn set_edge_perch(&mut self, on: bool) { self.ctrl.set_edge_perch(on); }
    pub fn set_wall_edge(&mut self, side: i32) { self.ctrl.set_wall_edge(side); }
    pub fn pointer_move(&mut self, x: f64, y: f64, now_ms: f64) { self.ctrl.pointer_move(x, y, now_ms); }
    pub fn press(&mut self, side: i32, x: f64, y: f64, now_ms: f64) {
        self.ctrl.press(PawSide::from_i32(side), x, y, now_ms);
    }
    pub fn scroll(&mut self, dy: f64, now_ms: f64) { self.ctrl.scroll(0.0, dy, now_ms); }
    pub fn meow(&mut self, loud: f64) { self.ctrl.meow(loud); }

    pub fn trigger(&mut self, action: i32) {
        match action {
            0 => self.ctrl.trigger(ClipId::Meow),
            1 => {
                self.ctrl.trigger(ClipId::Idle);
                self.ctrl.trigger(ClipId::PawBoth);
            }
            2 => self.ctrl.trigger(ClipId::Roll),
            3 => self.ctrl.trigger(ClipId::Stretch),
            _ => {}
        }
    }

    #[allow(dead_code)]
    pub fn last_state(&self) -> String {
        if self.has_last { self.last.state.to_string() } else { "idle".to_string() }
    }

    pub fn grab(&mut self, height: f64, dy: f64) -> bool { self.ctrl.grab(height, dy, 1e30) }
    pub fn drop_grab(&mut self) { self.ctrl.drop_grab(); }

    pub fn yarn_begin(&mut self, px: f64, py: f64, view_w: f64, view_h: f64, scale: f64) {
        self.yarn.begin_at(px, py, view_w, view_h, scale);
    }
    pub fn yarn_carry(&mut self, nx: f64, nz: f64, dt: f64) { self.yarn.carry(nx, nz, dt); }
    pub fn yarn_release(&mut self) { self.yarn.release_velocity(); }
    pub fn yarn_step(&mut self, dt: f64, held: bool) { self.yarn.step(dt, held); }

    pub fn step(&mut self, dt: f64, now_ms: f64) -> CatFrameOut {
        self.last = *self.ctrl.update(dt, now_ms);
        self.has_last = true;
        CatFrameOut {
            x: self.last.x,
            y: self.last.y,
            hot_x: self.last.hot_x,
            hot_y: self.last.hot_y,
            scale: self.last.scale,
            grip_x: self.last.grip.x,
            grip_y: self.last.grip.y,
            grip_g: self.last.grip.g,
            grip_valid: i32::from(self.last.grip.valid),
            yaw: self.last.pose.root.yaw,
            motion_tier: self.ctrl.motion_tier(),
            yarn_x: self.yarn.x,
            yarn_z: self.yarn.z,
            yarn_r: self.yarn.r,
            yarn_ground_y: self.yarn.z * YarnBall::SE,
        }
    }

    pub fn render_cat(
        &mut self,
        pixels: *mut u32,
        w: i32,
        h: i32,
        ideal_x: f64,
        ideal_y: f64,
        view_w: f64,
        view_h: f64,
        coat: i32,
        pads: bool,
    ) {
        if pixels.is_null() || !self.has_last || w <= 0 || h <= 0 {
            return;
        }
        let (wu, hu) = (w as usize, h as usize);
        self.cat_canvas.resize(wu, hu);
        self.cat_canvas.reset_state();
        self.cat_canvas.clear();
        self.cat_canvas.save();
        self.cat_canvas.translate(-ideal_x, -ideal_y);

        let opts = DrawOpts {
            x: self.last.x,
            y: self.last.y,
            scale: self.last.scale,
            coat: CatCoat::from_i32(coat),
            has_view: true,
            view: [0.0, 0.0, view_w, view_h],
            show_paw_pads: pads,
            clip_note_alpha: self.last.clip_note_alpha,
            clip_note_toss: self.last.clip_note_toss,
            ..DrawOpts::default()
        };
        self.rig.draw(&mut self.cat_canvas, &self.last.pose, &opts);
        self.cat_canvas.restore();

        let src = self.cat_canvas.pixels();
        unsafe {
            std::ptr::copy_nonoverlapping(src.as_ptr(), pixels, wu * hu);
        }
    }

    pub fn render_yarn(&mut self, pixels: *mut u32, w: i32, h: i32, ideal_x: f64, ideal_y: f64) {
        if pixels.is_null() || w <= 0 || h <= 0 {
            return;
        }
        let (wu, hu) = (w as usize, h as usize);
        self.yarn_canvas.resize(wu, hu);
        self.yarn_canvas.reset_state();
        self.yarn_canvas.clear();
        self.yarn_canvas.save();
        self.yarn_canvas.translate(-ideal_x, -ideal_y);
        self.yarn.draw(&mut self.yarn_canvas);
        self.yarn_canvas.restore();

        let src = self.yarn_canvas.pixels();
        unsafe {
            std::ptr::copy_nonoverlapping(src.as_ptr(), pixels, wu * hu);
        }
    }

    pub fn render_cursor(&mut self, pixels: *mut u32, w: i32, h: i32, style: i32, unit_scale: f64, bx: f64, by: f64) {
        if pixels.is_null() || w <= 0 || h <= 0 {
            return;
        }
        let (wu, hu) = (w as usize, h as usize);
        self.cursor_canvas.resize(wu, hu);
        self.cursor_canvas.reset_state();
        self.cursor_canvas.clear();
        match style {
            0 => laser::draw_catnip_wand(&mut self.cursor_canvas, 0.0, 0.0, unit_scale, bx, by),
            3 => laser::draw_laser_dot(&mut self.cursor_canvas, 0.0, 0.0, unit_scale),
            4 => laser::draw_dot(&mut self.cursor_canvas, 0.0, 0.0, unit_scale),
            _ => {}
        }
        let src = self.cursor_canvas.pixels();
        unsafe {
            std::ptr::copy_nonoverlapping(src.as_ptr(), pixels, wu * hu);
        }
    }
}

pub fn cursor_hot() -> (f64, f64) { (laser::HOT_X, laser::HOT_Y) }
pub fn yarn_se() -> f64 { YarnBall::SE }
pub fn yarn_ce() -> f64 { YarnBall::CE }

pub fn render_preview_ppm(
    kind: &str,
    val: &str,
    coat: i32,
    pads: bool,
    opacity_pct: i32,
    bg_rgb: u32,
    out_path: &str,
) -> bool {
    let is_cursor = kind == "cursor";
    let is_yarn = kind == "yarn";
    let sz = if is_cursor { 96usize } else if is_yarn { 120usize } else { 180usize };
    let (w, h) = (sz as f64, sz as f64);

    let mut c = Canvas2D::new(sz, sz);
    c.reset_state();
    c.clear();

    if kind == "cat" {
        let cc = match val {
            "black" => CatCoat::Black,
            "orange" => CatCoat::Orange,
            "jianzhou" => CatCoat::Jianzhou,
            "calico" => CatCoat::Calico,
            _ => CatCoat::from_i32(coat),
        };
        let mut rig = CatRig::new();
        let mut ctrl = CatController::new(w * 0.5, h * 0.62, 1.05, false);
        ctrl.set_bounds(w, h);
        let mut t = 0.0;
        for _ in 0..6 {
            t += 16.0;
            ctrl.update(0.016, t);
        }
        let p = ctrl.update(0.016, t + 16.0);
        let opts = DrawOpts {
            x: w * 0.5,
            y: h * 0.66,
            scale: 1.08,
            coat: cc,
            has_view: false,
            show_paw_pads: pads,
            ..DrawOpts::default()
        };
        rig.draw(&mut c, &p.pose, &opts);
    } else if is_cursor {
        match val {
            "wand" => laser::draw_catnip_wand(&mut c, 16.0, 14.0, 2.8, -0.3, 0.1),
            "laser" => laser::draw_laser_dot(&mut c, 12.0, 12.0, 3.0),
            "dot" => laser::draw_dot(&mut c, 12.0, 12.0, 3.0),
            _ => {}
        }
    } else if is_yarn {
        let mut yb = YarnBall::new();
        yb.begin_at(w * 0.34, h * 0.64, w, h, 1.05);
        yb.draw(&mut c);
    }

    let br = (bg_rgb >> 16) & 0xFF;
    let bg = (bg_rgb >> 8) & 0xFF;
    let bb = bg_rgb & 0xFF;
    let op_scale = opacity_pct.clamp(20, 100) as f64 / 100.0;

    let mut out = Vec::with_capacity(32 + sz * sz * 3);
    out.extend_from_slice(format!("P6\n{sz} {sz}\n255\n").as_bytes());
    for &px in c.pixels() {
        let sa = ((((px >> 24) & 0xFF) as f64) * op_scale).round() as u32;
        let sr = ((((px >> 16) & 0xFF) as f64) * op_scale).round() as u32;
        let sg = ((((px >> 8) & 0xFF) as f64) * op_scale).round() as u32;
        let sb = (((px & 0xFF) as f64) * op_scale).round() as u32;
        let inv = 255u32.saturating_sub(sa.min(255));
        out.push(sr.saturating_add((br * inv + 127) / 255).min(255) as u8);
        out.push(sg.saturating_add((bg * inv + 127) / 255).min(255) as u8);
        out.push(sb.saturating_add((bb * inv + 127) / 255).min(255) as u8);
    }
    std::fs::write(out_path, out).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trigger_paw_roll_stretch_meow_animate() {
        let mut eng = CatEngine::new(500.0, 500.0, 0.78).expect("engine init");
        eng.set_bounds(1920.0, 1080.0);
        let mut ms = 0.0;
        for _ in 0..5 {
            ms += 16.0;
            eng.step(0.016, ms);
        }

        // Action 0: Meow (lasts 1.1s; let it finish before testing Roll state label)
        eng.trigger(0);
        let mut saw_meow = false;
        for _ in 0..75 {
            ms += 16.0;
            eng.step(0.016, ms);
            if eng.last_state().contains("meow") {
                saw_meow = true;
            }
        }
        assert!(saw_meow, "meow trigger did not enter meow state (state={})", eng.last_state());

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

    #[test]
    fn render_cat_yarn_cursor_produces_pixels() {
        let mut eng = CatEngine::new(500.0, 500.0, 0.78).expect("engine init");
        eng.set_bounds(1920.0, 1080.0);
        let mut buf = vec![0u32; 180 * 180];
        let p = eng.step(0.016, 16.0);
        eng.render_cat(buf.as_mut_ptr(), 180, 180, p.x - 90.0, p.y - 115.0, 1920.0, 1080.0, 2, true);
        assert!(buf.iter().any(|&px| (px >> 24) != 0), "cat frame was empty");

        let mut ybuf = vec![0u32; 120 * 120];
        eng.yarn_begin(40.0, 70.0, 120.0, 120.0, 1.0);
        eng.yarn_step(0.016, false);
        eng.render_yarn(ybuf.as_mut_ptr(), 120, 120, 0.0, 0.0);
        assert!(ybuf.iter().any(|&px| (px >> 24) != 0), "yarn frame was empty");

        let mut cbuf = vec![0u32; 64 * 64];
        eng.render_cursor(cbuf.as_mut_ptr(), 64, 64, 0, 1.6, -0.2, 0.1);
        assert!(cbuf.iter().any(|&px| (px >> 24) != 0), "wand cursor frame was empty");
    }
}

pub const PI: f64 = std::f64::consts::PI;
pub const TAU: f64 = std::f64::consts::TAU;
pub const DEG: f64 = PI / 180.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgba {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Default for Rgba {
    fn default() -> Self {
        Self { r: 0, g: 0, b: 0, a: 255 }
    }
}

impl Rgba {
    pub const fn new(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    pub const fn from_hex(rgb: u32, alpha: u8) -> Self {
        Self {
            r: ((rgb >> 16) & 0xFF) as u8,
            g: ((rgb >> 8) & 0xFF) as u8,
            b: (rgb & 0xFF) as u8,
            a: alpha,
        }
    }

    pub fn from_float_alpha(r: u8, g: u8, b: u8, alpha: f64) -> Self {
        let ia = (alpha.clamp(0.0, 1.0) * 255.0).round() as i32;
        Self { r, g, b, a: ia.clamp(0, 255) as u8 }
    }
}

#[derive(Default)]
pub struct RasterScratch {
    pub cover: Vec<f32>,
    pub clip_mask: Vec<u8>,
}

impl RasterScratch {
    pub fn ensure_cover(&mut self, stride: usize, h: usize) {
        let need = stride * h;
        if self.cover.len() < need {
            self.cover.resize(need, 0.0);
        }
    }

    pub fn ensure_clip_mask(&mut self, w: usize, h: usize) {
        let need = w * h;
        if self.clip_mask.len() < need {
            self.clip_mask.resize(need, 0);
        }
    }
}

#[derive(Clone, Copy)]
struct Mat2D {
    a: f64,
    b: f64,
    c: f64,
    d: f64,
    e: f64,
    f: f64,
}

impl Default for Mat2D {
    fn default() -> Self {
        Self { a: 1.0, b: 0.0, c: 0.0, d: 1.0, e: 0.0, f: 0.0 }
    }
}

impl Mat2D {
    #[inline]
    fn transform_point(&self, x: f64, y: f64) -> (f64, f64) {
        (self.a * x + self.c * y + self.e, self.b * x + self.d * y + self.f)
    }

    #[inline]
    fn scale_factor(&self) -> f64 {
        self.a.hypot(self.b)
    }
}

#[derive(Clone, Copy)]
struct State {
    mat: Mat2D,
    global_alpha: f64,
    fill_style: Rgba,
    stroke_style: Rgba,
    line_width: f64,
    clip_active: bool,
}

impl Default for State {
    fn default() -> Self {
        Self {
            mat: Mat2D::default(),
            global_alpha: 1.0,
            fill_style: Rgba::new(0, 0, 0, 255),
            stroke_style: Rgba::new(0, 0, 0, 255),
            line_width: 1.0,
            clip_active: false,
        }
    }
}

#[derive(Clone, Copy)]
struct Pt {
    x: f32,
    y: f32,
}

#[derive(Default)]
struct Subpath {
    pts: Vec<Pt>,
    closed: bool,
}

const FLAT_TOL_SQ: f32 = 0.04;

/// Pure safe Rust premultiplied BGRA32 software 2D vector canvas with exact analytic
/// scanline anti-aliasing (non-zero winding), anti-aliased clip mask, dirty-row clear,
/// and round-cap/round-join stroking. Zero GPU / zero VRAM.
pub struct Canvas2D {
    width: usize,
    height: usize,
    stride: usize,
    dirty_min_y: i32,
    dirty_max_y: i32,
    pixels: Vec<u32>,
    scratch: RasterScratch,
    state: State,
    stack: Vec<State>,
    subpaths: Vec<Subpath>,
    subpath_count: usize,
    stroke_scratch: Vec<Pt>,
    cur_sub: i32,
}

impl Default for Canvas2D {
    fn default() -> Self {
        Self::new(0, 0)
    }
}

impl Canvas2D {
    pub fn new(w: usize, h: usize) -> Self {
        let mut c = Self {
            width: 0,
            height: 0,
            stride: 0,
            dirty_min_y: 0,
            dirty_max_y: -1,
            pixels: Vec::new(),
            scratch: RasterScratch::default(),
            state: State::default(),
            stack: Vec::new(),
            subpaths: Vec::new(),
            subpath_count: 0,
            stroke_scratch: Vec::new(),
            cur_sub: -1,
        };
        if w > 0 && h > 0 {
            c.resize(w, h);
        }
        c
    }

    pub fn resize(&mut self, w: usize, h: usize) {
        if self.width == w && self.height == h && self.pixels.len() == w * h {
            self.reset_state();
            return;
        }
        self.width = w;
        self.height = h;
        self.stride = w + 2;
        self.pixels.clear();
        self.pixels.resize(w * h, 0);
        if w > 0 && h > 0 {
            self.scratch.ensure_cover(self.stride, h);
        }
        self.dirty_min_y = 0;
        self.dirty_max_y = h as i32 - 1;
        self.reset_state();
    }

    #[allow(dead_code)]
    pub fn width(&self) -> usize { self.width }
    #[allow(dead_code)]
    pub fn height(&self) -> usize { self.height }
    pub fn pixels(&self) -> &[u32] { &self.pixels }

    pub fn reset_state(&mut self) {
        self.state = State::default();
        self.stack.clear();
        self.subpath_count = 0;
        self.cur_sub = -1;
    }

    pub fn clear(&mut self) {
        if self.width == 0 || self.height == 0 {
            return;
        }
        if self.dirty_min_y <= self.dirty_max_y {
            let y0 = self.dirty_min_y.clamp(0, self.height as i32 - 1) as usize;
            let y1 = self.dirty_max_y.clamp(0, self.height as i32 - 1) as usize;
            let start = y0 * self.width;
            let end = (y1 + 1) * self.width;
            self.pixels[start..end].fill(0);
        }
        self.dirty_min_y = self.height as i32;
        self.dirty_max_y = -1;
    }

    pub fn save(&mut self) { self.stack.push(self.state); }
    pub fn restore(&mut self) {
        if let Some(s) = self.stack.pop() {
            self.state = s;
        }
    }

    pub fn translate(&mut self, tx: f64, ty: f64) {
        self.state.mat.e += self.state.mat.a * tx + self.state.mat.c * ty;
        self.state.mat.f += self.state.mat.b * tx + self.state.mat.d * ty;
    }

    pub fn scale(&mut self, sx: f64, sy: f64) {
        self.state.mat.a *= sx;
        self.state.mat.b *= sx;
        self.state.mat.c *= sy;
        self.state.mat.d *= sy;
    }

    #[allow(dead_code)]
    pub fn rotate(&mut self, rad: f64) {
        let (sn, cs) = rad.sin_cos();
        let m = self.state.mat;
        self.state.mat.a = m.a * cs + m.c * sn;
        self.state.mat.b = m.b * cs + m.d * sn;
        self.state.mat.c = -m.a * sn + m.c * cs;
        self.state.mat.d = -m.b * sn + m.d * cs;
    }

    pub fn transform(&mut self, a: f64, b: f64, c: f64, d: f64, e: f64, f: f64) {
        let m = self.state.mat;
        self.state.mat.a = m.a * a + m.c * b;
        self.state.mat.b = m.b * a + m.d * b;
        self.state.mat.c = m.a * c + m.c * d;
        self.state.mat.d = m.b * c + m.d * d;
        self.state.mat.e = m.a * e + m.c * f + m.e;
        self.state.mat.f = m.b * e + m.d * f + m.f;
    }

    pub fn get_transform_scale(&self) -> f64 { self.state.mat.scale_factor() }
    pub fn set_global_alpha(&mut self, a: f64) { self.state.global_alpha = a.clamp(0.0, 1.0); }
    #[allow(dead_code)]
    pub fn global_alpha(&self) -> f64 { self.state.global_alpha }
    pub fn set_fill_style(&mut self, c: Rgba) { self.state.fill_style = c; }
    pub fn set_stroke_style(&mut self, c: Rgba) { self.state.stroke_style = c; }
    pub fn set_line_width(&mut self, w: f64) { self.state.line_width = w; }

    pub fn begin_path(&mut self) {
        self.subpath_count = 0;
        self.cur_sub = -1;
    }

    pub fn move_to(&mut self, x: f64, y: f64) {
        let (dx, dy) = self.state.mat.transform_point(x, y);
        if self.subpath_count >= self.subpaths.len() {
            self.subpaths.push(Subpath { pts: Vec::with_capacity(32), closed: false });
        }
        let sp = &mut self.subpaths[self.subpath_count];
        sp.pts.clear();
        sp.pts.push(Pt { x: dx as f32, y: dy as f32 });
        sp.closed = false;
        self.cur_sub = self.subpath_count as i32;
        self.subpath_count += 1;
    }

    pub fn line_to(&mut self, x: f64, y: f64) {
        if self.cur_sub < 0 {
            self.move_to(x, y);
            return;
        }
        let (dx, dy) = self.state.mat.transform_point(x, y);
        self.subpaths[self.cur_sub as usize].pts.push(Pt { x: dx as f32, y: dy as f32 });
    }

    pub fn close_path(&mut self) {
        if self.cur_sub >= 0 {
            let sp = &mut self.subpaths[self.cur_sub as usize];
            if !sp.pts.is_empty() {
                sp.closed = true;
            }
        }
    }

    pub fn quadratic_curve_to(&mut self, cx: f64, cy: f64, x: f64, y: f64) {
        if self.cur_sub < 0 || self.subpaths[self.cur_sub as usize].pts.is_empty() {
            self.move_to(cx, cy);
        }
        let (x1, y1) = self.state.mat.transform_point(cx, cy);
        let (x2, y2) = self.state.mat.transform_point(x, y);
        let p0 = *self.subpaths[self.cur_sub as usize].pts.last().unwrap();
        let idx = self.cur_sub as usize;
        let mut pts = std::mem::take(&mut self.subpaths[idx].pts);
        flatten_quad(&mut pts, p0.x, p0.y, x1 as f32, y1 as f32, x2 as f32, y2 as f32, 0);
        self.subpaths[idx].pts = pts;
    }

    pub fn bezier_curve_to(&mut self, c1x: f64, c1y: f64, c2x: f64, c2y: f64, x: f64, y: f64) {
        if self.cur_sub < 0 || self.subpaths[self.cur_sub as usize].pts.is_empty() {
            self.move_to(c1x, c1y);
        }
        let (x1, y1) = self.state.mat.transform_point(c1x, c1y);
        let (x2, y2) = self.state.mat.transform_point(c2x, c2y);
        let (x3, y3) = self.state.mat.transform_point(x, y);
        let p0 = *self.subpaths[self.cur_sub as usize].pts.last().unwrap();
        let idx = self.cur_sub as usize;
        let mut pts = std::mem::take(&mut self.subpaths[idx].pts);
        flatten_cubic(&mut pts, p0.x, p0.y, x1 as f32, y1 as f32, x2 as f32, y2 as f32, x3 as f32, y3 as f32, 0);
        self.subpaths[idx].pts = pts;
    }

    pub fn arc(&mut self, cx: f64, cy: f64, r: f64, a0: f64, a1: f64) {
        self.ellipse(cx, cy, r, r, 0.0, a0, a1);
    }

    pub fn ellipse(&mut self, cx: f64, cy: f64, rx: f64, ry: f64, rot: f64, a0: f64, a1: f64) {
        let da = a1 - a0;
        if da.abs() < 1e-7 {
            return;
        }
        let s = self.state.mat.scale_factor();
        let max_r = rx.max(ry) * s.max(1.0);
        let segs = ((da.abs() * max_r.max(4.0).sqrt() * 1.15).ceil() as i32).clamp(12, 96);
        let (sn_r, cs_r) = rot.sin_cos();
        let first_need_move = self.cur_sub < 0 || self.subpaths[self.cur_sub as usize].pts.is_empty();
        for i in 0..=segs {
            let ang = a0 + da * (i as f64 / segs as f64);
            let lx = rx * ang.cos();
            let ly = ry * ang.sin();
            let wx = cx + lx * cs_r - ly * sn_r;
            let wy = cy + lx * sn_r + ly * cs_r;
            if i == 0 && first_need_move {
                self.move_to(wx, wy);
            } else {
                self.line_to(wx, wy);
            }
        }
    }

    pub fn clip(&mut self) {
        if self.width == 0 || self.height == 0 {
            return;
        }
        self.scratch.ensure_cover(self.stride, self.height);
        self.scratch.ensure_clip_mask(self.width, self.height);
        self.scratch.clip_mask[..self.width * self.height].fill(0);
        let (mut min_x, mut min_y, mut max_x, mut max_y) = (self.width as i32, self.height as i32, -1i32, -1i32);
        let w = self.width;
        let h = self.height;
        let stride = self.stride;
        for i in 0..self.subpath_count {
            rasterize_polygon_edges(&self.subpaths[i].pts, &mut self.scratch.cover, w, h, stride, &mut min_x, &mut min_y, &mut max_x, &mut max_y);
        }
        if min_y <= max_y {
            let x_end = (w as i32 - 1).min(max_x + 1) as usize;
            for y in min_y as usize..=max_y as usize {
                let row_off = y * stride;
                let mask_off = y * w;
                let mut acc = 0.0f32;
                for x in 0..=x_end {
                    acc += self.scratch.cover[row_off + x];
                    self.scratch.cover[row_off + x] = 0.0;
                    let cov = acc.abs().min(1.0);
                    self.scratch.clip_mask[mask_off + x] = (cov * 255.0 + 0.5) as u8;
                }
                self.scratch.cover[row_off + w] = 0.0;
                self.scratch.cover[row_off + w + 1] = 0.0;
            }
        }
        self.state.clip_active = true;
    }

    pub fn fill(&mut self) {
        if self.width == 0 || self.height == 0 {
            return;
        }
        let eff_alpha = (self.state.fill_style.a as f64 / 255.0) * self.state.global_alpha;
        if eff_alpha <= 1e-4 {
            return;
        }
        self.scratch.ensure_cover(self.stride, self.height);
        let (mut min_x, mut min_y, mut max_x, mut max_y) = (self.width as i32, self.height as i32, -1i32, -1i32);
        let w = self.width;
        let h = self.height;
        let stride = self.stride;
        for i in 0..self.subpath_count {
            rasterize_polygon_edges(&self.subpaths[i].pts, &mut self.scratch.cover, w, h, stride, &mut min_x, &mut min_y, &mut max_x, &mut max_y);
        }
        if min_y <= max_y {
            self.composite_coverage(min_y, max_y, max_x, self.state.fill_style, eff_alpha);
        }
    }

    pub fn stroke(&mut self) {
        if self.width == 0 || self.height == 0 {
            return;
        }
        let eff_alpha = (self.state.stroke_style.a as f64 / 255.0) * self.state.global_alpha;
        if eff_alpha <= 1e-4 {
            return;
        }
        let hw = (0.5 * self.state.line_width * self.state.mat.scale_factor()) as f32;
        if hw <= 1e-3 {
            return;
        }
        self.scratch.ensure_cover(self.stride, self.height);
        let (mut min_x, mut min_y, mut max_x, mut max_y) = (self.width as i32, self.height as i32, -1i32, -1i32);
        let arc_segs = ((hw.max(2.0).sqrt() * 3.0).ceil() as usize).clamp(6, 20);
        let w = self.width;
        let h = self.height;
        let stride = self.stride;

        for si in 0..self.subpath_count {
            let n = self.subpaths[si].pts.len();
            if n == 0 {
                continue;
            }
            if n == 1 {
                let p0 = self.subpaths[si].pts[0];
                emit_circle(&mut self.stroke_scratch, p0.x, p0.y, hw, arc_segs * 2);
                rasterize_polygon_edges(&self.stroke_scratch, &mut self.scratch.cover, w, h, stride, &mut min_x, &mut min_y, &mut max_x, &mut max_y);
                continue;
            }
            let closed = self.subpaths[si].closed;
            let seg_count = if closed { n } else { n - 1 };
            let mut any_seg = false;
            for i in 0..seg_count {
                let p0 = self.subpaths[si].pts[i];
                let p1 = self.subpaths[si].pts[(i + 1) % n];
                let dx = p1.x - p0.x;
                let dy = p1.y - p0.y;
                let len = dx.hypot(dy);
                if len < 1e-3 {
                    continue;
                }
                any_seg = true;
                emit_capsule(&mut self.stroke_scratch, p0.x, p0.y, p1.x, p1.y, dx / len, dy / len, hw, arc_segs);
                rasterize_polygon_edges(&self.stroke_scratch, &mut self.scratch.cover, w, h, stride, &mut min_x, &mut min_y, &mut max_x, &mut max_y);
            }
            if !any_seg {
                let p0 = self.subpaths[si].pts[0];
                emit_circle(&mut self.stroke_scratch, p0.x, p0.y, hw, arc_segs * 2);
                rasterize_polygon_edges(&self.stroke_scratch, &mut self.scratch.cover, w, h, stride, &mut min_x, &mut min_y, &mut max_x, &mut max_y);
            }
        }
        if min_y <= max_y {
            self.composite_coverage(min_y, max_y, max_x, self.state.stroke_style, eff_alpha);
        }
    }

    fn composite_coverage(&mut self, min_y: i32, max_y: i32, max_x: i32, color: Rgba, eff_alpha: f64) {
        if min_y < self.dirty_min_y { self.dirty_min_y = min_y; }
        if max_y > self.dirty_max_y { self.dirty_max_y = max_y; }

        let alpha_scale = (eff_alpha * 255.0) as f32;
        let sr = color.r as u32;
        let sg = color.g as u32;
        let sb = color.b as u32;
        let clipped = self.state.clip_active;
        let x_end = (self.width as i32 - 1).min(max_x.max(0) + 1) as usize;

        for y in min_y as usize..=max_y as usize {
            let row_off = y * self.stride;
            let dst_off = y * self.width;
            let mut acc = 0.0f32;
            for x in 0..=x_end {
                acc += self.scratch.cover[row_off + x];
                self.scratch.cover[row_off + x] = 0.0;
                let cov = acc.abs();
                if cov <= 1e-4 {
                    continue;
                }
                let cov = cov.min(1.0);
                let mut sa = (cov * alpha_scale + 0.5) as u32;
                if clipped {
                    sa = div255(sa * self.scratch.clip_mask[dst_off + x] as u32);
                }
                if sa == 0 {
                    continue;
                }
                let psb = div255(sb * sa);
                let psg = div255(sg * sa);
                let psr = div255(sr * sa);
                if sa >= 255 {
                    self.pixels[dst_off + x] = (255u32 << 24) | (psr << 16) | (psg << 8) | psb;
                } else {
                    let d = self.pixels[dst_off + x];
                    let inv = 255u32 - sa;
                    let db = psb + div255((d & 0xFF) * inv);
                    let dg = psg + div255(((d >> 8) & 0xFF) * inv);
                    let dr = psr + div255(((d >> 16) & 0xFF) * inv);
                    let da = sa + div255(((d >> 24) & 0xFF) * inv);
                    self.pixels[dst_off + x] = (da.min(255) << 24) | (dr.min(255) << 16) | (dg.min(255) << 8) | db.min(255);
                }
            }
            self.scratch.cover[row_off + self.width] = 0.0;
            self.scratch.cover[row_off + self.width + 1] = 0.0;
        }
    }
}

#[inline]
fn div255(x: u32) -> u32 {
    (x + 128 + ((x + 128) >> 8)) >> 8
}

fn flatten_quad(pts: &mut Vec<Pt>, x0: f32, y0: f32, x1: f32, y1: f32, x2: f32, y2: f32, depth: i32) {
    let mx = 0.5 * (x0 + x2) - x1;
    let my = 0.5 * (y0 + y2) - y1;
    if depth >= 7 || (mx * mx + my * my) <= FLAT_TOL_SQ {
        pts.push(Pt { x: x2, y: y2 });
        return;
    }
    let (x01, y01) = (0.5 * (x0 + x1), 0.5 * (y0 + y1));
    let (x12, y12) = (0.5 * (x1 + x2), 0.5 * (y1 + y2));
    let (x012, y012) = (0.5 * (x01 + x12), 0.5 * (y01 + y12));
    flatten_quad(pts, x0, y0, x01, y01, x012, y012, depth + 1);
    flatten_quad(pts, x012, y012, x12, y12, x2, y2, depth + 1);
}

#[allow(clippy::too_many_arguments)]
fn flatten_cubic(pts: &mut Vec<Pt>, x0: f32, y0: f32, x1: f32, y1: f32, x2: f32, y2: f32, x3: f32, y3: f32, depth: i32) {
    let dx = x3 - x0;
    let dy = y3 - y0;
    let d1 = ((x1 - x3) * dy - (y1 - y3) * dx).abs();
    let d2 = ((x2 - x3) * dy - (y2 - y3) * dx).abs();
    let len_sq = dx * dx + dy * dy;
    let err = d1 + d2;
    if depth >= 7 || err * err <= FLAT_TOL_SQ * 4.0 * (len_sq + 1e-4) {
        pts.push(Pt { x: x3, y: y3 });
        return;
    }
    let (x01, y01) = (0.5 * (x0 + x1), 0.5 * (y0 + y1));
    let (x12, y12) = (0.5 * (x1 + x2), 0.5 * (y1 + y2));
    let (x23, y23) = (0.5 * (x2 + x3), 0.5 * (y2 + y3));
    let (x012, y012) = (0.5 * (x01 + x12), 0.5 * (y01 + y12));
    let (x123, y123) = (0.5 * (x12 + x23), 0.5 * (y12 + y23));
    let (x0123, y0123) = (0.5 * (x012 + x123), 0.5 * (y012 + y123));
    flatten_cubic(pts, x0, y0, x01, y01, x012, y012, x0123, y0123, depth + 1);
    flatten_cubic(pts, x0123, y0123, x123, y123, x23, y23, x3, y3, depth + 1);
}

fn emit_circle(out: &mut Vec<Pt>, cx: f32, cy: f32, r: f32, segs: usize) {
    out.clear();
    out.reserve(segs);
    for i in 0..segs {
        let a = (TAU * i as f64 / segs as f64) as f32;
        out.push(Pt { x: cx + r * a.cos(), y: cy + r * a.sin() });
    }
}

#[allow(clippy::too_many_arguments)]
fn emit_capsule(out: &mut Vec<Pt>, x0: f32, y0: f32, x1: f32, y1: f32, tx: f32, ty: f32, r: f32, arc_segs: usize) {
    let (nx, ny) = (-ty, tx);
    out.clear();
    out.reserve(arc_segs * 2 + 2);
    for i in 0..=arc_segs {
        let a = (PI * i as f64 / arc_segs as f64) as f32;
        let (sn, cs) = a.sin_cos();
        out.push(Pt { x: x1 + (-nx * cs + tx * sn) * r, y: y1 + (-ny * cs + ty * sn) * r });
    }
    for i in 0..=arc_segs {
        let a = (PI * i as f64 / arc_segs as f64) as f32;
        let (sn, cs) = a.sin_cos();
        out.push(Pt { x: x0 + (nx * cs - tx * sn) * r, y: y0 + (ny * cs - ty * sn) * r });
    }
}

#[allow(clippy::too_many_arguments)]
fn rasterize_polygon_edges(
    pts: &[Pt],
    cover: &mut [f32],
    w: usize,
    h: usize,
    stride: usize,
    min_x: &mut i32,
    min_y: &mut i32,
    max_x: &mut i32,
    max_y: &mut i32,
) {
    let n = pts.len();
    if n < 3 {
        return;
    }
    for i in 0..n {
        let a = pts[i];
        let b = pts[(i + 1) % n];
        add_edge(a.x, a.y, b.x, b.y, cover, w, h, stride, min_x, min_y, max_x, max_y);
    }
}

#[allow(clippy::too_many_arguments)]
fn add_edge(
    mut x0: f32,
    mut y0: f32,
    mut x1: f32,
    mut y1: f32,
    cover: &mut [f32],
    w: usize,
    h: usize,
    stride: usize,
    min_x: &mut i32,
    min_y: &mut i32,
    max_x: &mut i32,
    max_y: &mut i32,
) {
    if !x0.is_finite() || !y0.is_finite() || !x1.is_finite() || !y1.is_finite() {
        return;
    }
    if y0 == y1 {
        return;
    }
    let mut dir = 1.0f32;
    if y0 > y1 {
        std::mem::swap(&mut x0, &mut x1);
        std::mem::swap(&mut y0, &mut y1);
        dir = -1.0;
    }
    let hf = h as f32;
    let wf = w as f32;
    if y1 <= 0.0 || y0 >= hf {
        return;
    }
    let dxdy = (x1 - x0) / (y1 - y0);
    if y0 < 0.0 {
        x0 += -y0 * dxdy;
        y0 = 0.0;
    }
    if y1 > hf {
        x1 -= (y1 - hf) * dxdy;
        y1 = hf;
    }
    let iy_start = (y0.floor() as i32).max(0);
    let iy_end = ((y1 - 1e-6).floor() as i32).min(h as i32 - 1);
    if iy_start > iy_end {
        return;
    }
    if iy_start < *min_y { *min_y = iy_start; }
    if iy_end > *max_y { *max_y = iy_end; }

    let mut cur_y = y0;
    let mut cur_x = x0;
    for iy in iy_start..=iy_end {
        let next_y = y1.min((iy + 1) as f32);
        let next_x = if next_y == y1 { x1 } else { x0 + (next_y - y0) * dxdy };
        let dy = next_y - cur_y;
        if dy > 0.0 {
            let row_off = iy as usize * stride;
            let (mut x_l, mut x_r) = (cur_x, next_x);
            if x_l > x_r {
                std::mem::swap(&mut x_l, &mut x_r);
            }
            if x_r <= 0.0 {
                cover[row_off] += dir * dy;
                if 0 < *min_x { *min_x = 0; }
                if w as i32 - 1 > *max_x { *max_x = w as i32 - 1; }
            } else if x_l >= wf {
                if w as i32 - 1 > *max_x { *max_x = w as i32 - 1; }
            } else {
                let seg_dx = x_r - x_l;
                if seg_dx < 1e-5 {
                    let mid_x = 0.5 * (x_l + x_r);
                    let ix = (mid_x.floor() as i32).clamp(0, w as i32 - 1);
                    let frac = (mid_x - ix as f32).clamp(0.0, 1.0);
                    cover[row_off + ix as usize] += dir * dy * (1.0 - frac);
                    cover[row_off + ix as usize + 1] += dir * dy * frac;
                    if ix < *min_x { *min_x = ix; }
                    if ix + 1 > *max_x { *max_x = ix + 1; }
                } else {
                    let dy_per_x = dy / seg_dx;
                    if x_l < 0.0 {
                        cover[row_off] += dir * (-x_l) * dy_per_x;
                        x_l = 0.0;
                        if 0 < *min_x { *min_x = 0; }
                        if w as i32 - 1 > *max_x { *max_x = w as i32 - 1; }
                    }
                    if x_r > wf {
                        x_r = wf;
                    }
                    let ix0 = x_l.floor() as i32;
                    let ix1 = ((x_r - 1e-6).floor() as i32).min(w as i32 - 1);
                    if ix0 < *min_x { *min_x = ix0; }
                    if ix1 + 1 > *max_x { *max_x = ix1 + 1; }
                    let mut sx = x_l;
                    for ix in ix0..=ix1 {
                        let ex = x_r.min((ix + 1) as f32);
                        let sub_dx = ex - sx;
                        if sub_dx > 0.0 {
                            let sub_dy = sub_dx * dy_per_x;
                            let mid = 0.5 * (sx + ex) - ix as f32;
                            cover[row_off + ix as usize] += dir * sub_dy * (1.0 - mid);
                            cover[row_off + ix as usize + 1] += dir * sub_dy * mid;
                        }
                        sx = ex;
                    }
                }
            }
        }
        cur_y = next_y;
        cur_x = next_x;
    }
}

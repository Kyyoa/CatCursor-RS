use crate::core::canvas2d::{Canvas2D, DEG, Rgba, TAU};

#[derive(Clone, Copy, Debug, Default)]
pub struct TailNode {
    pub x: f64,
    pub z: f64,
}

/// Pure safe Rust port of the 3D rotating golden yarn ball with 15-segment trailing string.
pub struct YarnBall {
    pub x: f64,
    pub z: f64,
    pub y: f64,
    pub vx: f64,
    pub vz: f64,
    pub vy: f64,
    pub r: f64,
    pub m: [f64; 9],
    pub tail: Vec<TailNode>,
    pub bx0: f64,
    pub bx1: f64,
    pub bz0: f64,
    pub bz1: f64,
    pub inited: bool,
    strands: Vec<Vec<[f64; 3]>>,
}

impl Default for YarnBall {
    fn default() -> Self {
        Self::new()
    }
}

impl YarnBall {
    #[allow(dead_code)]
    pub const ELEV: f64 = 22.0 * DEG;
    pub const SE: f64 = 0.3746065934159120; // sin(22 deg)
    pub const CE: f64 = 0.9271838545667874; // cos(22 deg)

    pub fn new() -> Self {
        let mut strands = Vec::new();
        for e in 0..3usize {
            for s in [1.0f64, -1.0f64] {
                for u_idx in -2..=2i32 {
                    let m_axis = (e + 1) % 3;
                    let o_axis = 3 - e - m_axis;
                    let d = u_idx as f64 * 0.27;
                    let u = (1.0 - d * d).sqrt();
                    let mut curve = Vec::new();
                    for f in -9..=9i32 {
                        let v = (f as f64 / 9.0) * 0.86;
                        let mut pt = [0.0f64; 3];
                        pt[m_axis] = d;
                        pt[e] = s * u * v.cos();
                        pt[o_axis] = u * v.sin();
                        if pt[e].abs() >= pt[m_axis].abs().max(pt[o_axis].abs()) - 0.03 {
                            curve.push(pt);
                        }
                    }
                    if curve.len() > 1 {
                        strands.push(curve);
                    }
                }
            }
        }
        Self {
            x: 0.0,
            z: 0.0,
            y: 0.0,
            vx: 0.0,
            vz: 0.0,
            vy: 0.0,
            r: 20.0,
            m: [0.8, 0.36, 0.48, -0.6, 0.48, 0.64, 0.0, -0.8, 0.6],
            tail: Vec::new(),
            bx0: 0.0,
            bx1: 1.0,
            bz0: 0.0,
            bz1: 1.0,
            inited: false,
            strands,
        }
    }

    pub fn set_bounds(&mut self, x0: f64, w: f64, y0: f64, h: f64, scale: f64, reset: bool) {
        self.r = 17.0 * scale;
        if reset {
            self.inited = false;
            self.tail.clear();
            self.vx = 0.0;
            self.vz = 0.0;
            self.vy = 0.0;
            self.y = 0.0;
            self.m = [0.8, 0.36, 0.48, -0.6, 0.48, 0.64, 0.0, -0.8, 0.6];
        }
        let k = self.r + 8.0;
        self.bx0 = x0 + k;
        self.bx1 = x0 + w - k - self.r * 0.4;
        self.bz0 = (y0 + k * 1.2) / Self::SE;
        self.bz1 = (h - self.r * 0.6) / Self::SE;
        if !self.inited {
            self.inited = true;
            self.x = x0 + w * if w < 560.0 { 0.8 } else { 0.74 };
            self.z = (y0 + (h - y0) * if w < 560.0 { 0.88 } else { 0.78 }) / Self::SE;
            self.tail.resize(15, TailNode::default());
            for f in 0..15 {
                let ff = f as f64;
                self.tail[f] = TailNode {
                    x: self.x + self.r * 0.2 + ff * self.r * 0.2,
                    z: self.z + self.r * 0.5 + (ff * 0.62).sin() * self.r * 0.42,
                };
            }
        }
        self.x = self.x.clamp(self.bx0, self.bx1.max(self.bx0));
        self.z = self.z.clamp(self.bz0, self.bz1.max(self.bz0));
    }

    pub fn begin_at(&mut self, px: f64, py: f64, view_w: f64, view_h: f64, scale: f64) {
        self.set_bounds(0.0, view_w, 0.0, view_h, scale, true);
        self.x = px;
        self.z = (py + self.r * Self::CE) / Self::SE;
        for i in 0..self.tail.len() {
            let fi = i as f64;
            self.tail[i].x = px + fi * self.r * 0.2;
            self.tail[i].z = self.z + (fi * 0.62).sin() * self.r * 0.42;
        }
    }

    pub fn carry(&mut self, nx: f64, nz: f64, dt: f64) {
        let dx = nx - self.x;
        let dz = nz - self.z;
        let u = 1.0 - (-dt / 0.06).exp();
        let inv = 1.0 / dt.max(0.004);
        self.x = nx;
        self.z = nz;
        self.y = 0.0;
        self.vy = 0.0;
        self.roll_matrix(dx, dz);
        self.vx += (dx * inv - self.vx) * u;
        self.vz += (dz * inv - self.vz) * u;
    }

    pub fn release_velocity(&mut self) {
        let spd = self.vx.hypot(self.vz);
        let factor = if spd < 60.0 {
            0.0
        } else {
            (1100.0 / spd).min(1.0)
        };
        self.vx *= factor;
        self.vz *= factor;
    }

    pub fn step(&mut self, dt: f64, held: bool) {
        let spd = if held { 0.0 } else { self.vx.hypot(self.vz) };
        let pull = 1.0 - (-dt / 0.09).exp();
        if !held {
            let ox = if self.x < self.bx0 {
                self.bx0 - self.x
            } else if self.x > self.bx1 {
                self.bx1 - self.x
            } else {
                0.0
            };
            if ox != 0.0 {
                self.x += if ox.abs() < 0.5 { ox } else { ox * pull };
                self.vx = 0.0;
            }
            let oz = if self.z < self.bz0 {
                self.bz0 - self.z
            } else if self.z > self.bz1 {
                self.bz1 - self.z
            } else {
                0.0
            };
            if oz != 0.0 {
                self.z += if oz.abs() < 0.5 { oz } else { oz * pull };
                self.vz = 0.0;
            }
        }
        if spd > 0.0 {
            let nf = (spd * (-1.05 * dt).exp() - 46.0 * dt).max(0.0);
            let sc = nf / spd;
            self.vx *= sc;
            self.vz *= sc;
            let dx = self.vx * dt;
            let dz = self.vz * dt;
            self.x += dx;
            self.z += dz;
            self.roll_matrix(dx, dz);
            if self.x < self.bx0 && self.vx < 0.0 {
                self.x = self.bx0;
                self.vx = self.vx.abs() * 0.72;
            }
            if self.x > self.bx1 && self.vx > 0.0 {
                self.x = self.bx1;
                self.vx = -self.vx.abs() * 0.72;
            }
            if self.z < self.bz0 && self.vz < 0.0 {
                self.z = self.bz0;
                self.vz = self.vz.abs() * 0.72;
            }
            if self.z > self.bz1 && self.vz > 0.0 {
                self.z = self.bz1;
                self.vz = -self.vz.abs() * 0.72;
            }
        }
        if self.y > 0.0 || self.vy > 0.0 {
            self.vy -= 1500.0 * dt;
            self.y += self.vy * dt;
            if self.y <= 0.0 {
                self.y = 0.0;
                self.vy = if self.vy < -90.0 {
                    -self.vy * 0.42
                } else {
                    0.0
                };
            }
        }
        let mut px = self.x;
        let mut pz = self.z;
        let mut seg = self.r * 0.55;
        for f in 0..self.tail.len() {
            let dx = self.tail[f].x - px;
            let dz = self.tail[f].z - pz;
            let mut dist = dx.hypot(dz);
            if dist < 1e-6 {
                dist = 1.0;
            }
            if dist > seg {
                let nx = dx / dist;
                let nz = dz / dist;
                let wobble = (dist - seg).min(seg) * 0.5 * (f as f64 * 0.75).sin();
                self.tail[f].x = px + nx * seg - nz * wobble;
                self.tail[f].z = pz + nz * seg + nx * wobble;
            }
            px = self.tail[f].x;
            pz = self.tail[f].z;
            seg = self.r * 0.24;
        }
    }

    pub fn draw(&self, ctx: &mut Canvas2D) {
        let cx = self.x;
        let cy = self.z * Self::SE - (self.y + self.r) * Self::CE;
        ctx.save();

        // Soft ground shadow (6 concentric alpha-0.03 ellipses)
        let sh_x = self.x + self.r * 0.5 + self.y * 0.34;
        let sh_y = self.z * Self::SE + self.r * 0.1 + self.y * 0.08;
        ctx.set_fill_style(Rgba::from_float_alpha(0, 0, 0, 0.03));
        for d in 0..6 {
            let rad = self.r * (1.22 - d as f64 * 0.12);
            ctx.begin_path();
            ctx.ellipse(sh_x, sh_y, rad, rad * Self::SE, 0.0, 0.0, TAU);
            ctx.fill();
        }

        // Tail spline points
        let mut pts = Vec::with_capacity(self.tail.len() + 1);
        pts.push((self.x, self.z * Self::SE - 2.0));
        for t in &self.tail {
            pts.push((t.x, t.z * Self::SE - 1.5));
        }

        let trace_tail = |ctx: &mut Canvas2D| {
            ctx.begin_path();
            ctx.move_to(pts[0].0, pts[0].1);
            let mut i = 1;
            while i + 1 < pts.len() {
                ctx.quadratic_curve_to(
                    pts[i].0,
                    pts[i].1,
                    0.5 * (pts[i].0 + pts[i + 1].0),
                    0.5 * (pts[i].1 + pts[i + 1].1),
                );
                i += 1;
            }
            if let Some(last) = pts.last() {
                ctx.line_to(last.0, last.1);
            }
        };

        // White sticker outline for tail and ball
        trace_tail(ctx);
        ctx.set_stroke_style(Rgba::from_hex(0xF6F6F3, 255));
        ctx.set_line_width(self.r * 0.135 + 5.0);
        ctx.stroke();

        ctx.begin_path();
        ctx.arc(cx, cy, self.r + 3.4, 0.0, TAU);
        ctx.set_fill_style(Rgba::from_hex(0xF6F6F3, 255));
        ctx.fill();

        // Golden tail
        trace_tail(ctx);
        ctx.set_stroke_style(Rgba::from_hex(0xE9B53A, 255));
        ctx.set_line_width(self.r * 0.135);
        ctx.stroke();

        // Golden ball clipped for strands
        ctx.begin_path();
        ctx.arc(cx, cy, self.r, 0.0, TAU);
        ctx.set_fill_style(Rgba::from_hex(0xE9B53A, 255));
        ctx.fill();
        ctx.clip();

        // 3D rotated yarn strand lines
        ctx.set_stroke_style(Rgba::from_hex(0xB98717, 255));
        ctx.set_line_width((self.r * 0.085).max(1.3));
        ctx.begin_path();
        for curve in &self.strands {
            let mut pen = false;
            for pt in curve {
                let rx = self.m[0] * pt[0] + self.m[1] * pt[1] + self.m[2] * pt[2];
                let ry = self.m[3] * pt[0] + self.m[4] * pt[1] + self.m[5] * pt[2];
                let rz = self.m[6] * pt[0] + self.m[7] * pt[1] + self.m[8] * pt[2];
                if rz * Self::CE + ry * Self::SE < 0.0 {
                    pen = false;
                    continue;
                }
                let sx = cx + rx * self.r;
                let sy = cy + (rz * Self::SE - ry * Self::CE) * self.r;
                if pen {
                    ctx.line_to(sx, sy);
                } else {
                    ctx.move_to(sx, sy);
                }
                pen = true;
            }
        }
        ctx.stroke();
        ctx.restore();
    }

    fn roll_matrix(&mut self, dx: f64, dz: f64) {
        let dist = dx.hypot(dz);
        if dist < 1e-4 {
            return;
        }
        let ang = dist / self.r;
        let ax = dz / dist;
        let az = -dx / dist;
        let (sn, cs) = ang.sin_cos();
        let oc = 1.0 - cs;
        let rot = [
            oc * ax * ax + cs, -sn * az, oc * ax * az,
            sn * az,           cs,       -sn * ax,
            oc * ax * az,      sn * ax,  oc * az * az + cs,
        ];
        let mut res = [0.0f64; 9];
        for row in 0..3 {
            for col in 0..3 {
                res[row * 3 + col] =
                    rot[row * 3] * self.m[col]
                    + rot[row * 3 + 1] * self.m[3 + col]
                    + rot[row * 3 + 2] * self.m[6 + col];
            }
        }
        self.m = res;
    }
}

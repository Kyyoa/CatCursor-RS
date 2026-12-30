use std::sync::OnceLock;

use crate::core::canvas2d::{Canvas2D, DEG, PI, Rgba, TAU};
use crate::core::cat_pose::{CatPose, Ear};

#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CatCoat {
    Black = 0,
    Orange = 1,
    Calico = 2,
    Jianzhou = 3,
}

impl CatCoat {
    pub fn from_i32(v: i32) -> Self {
        match v.clamp(0, 3) {
            0 => Self::Black,
            1 => Self::Orange,
            2 => Self::Calico,
            _ => Self::Jianzhou,
        }
    }
}

pub struct DrawOpts {
    pub x: f64,
    pub y: f64,
    pub scale: f64,
    pub coat: CatCoat,
    pub has_view: bool,
    pub view: [f64; 4],
    pub shadow: bool,
    pub outline: bool,
    pub rim: bool,
    pub fx: bool,
    pub show_paw_pads: bool,
    pub clip_note_alpha: f64,
    pub clip_note_toss: f64,
}

impl Default for DrawOpts {
    fn default() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            scale: 1.0,
            coat: CatCoat::Black,
            has_view: false,
            view: [0.0; 4],
            shadow: true,
            outline: true,
            rim: true,
            fx: true,
            show_paw_pads: true,
            clip_note_alpha: 0.0,
            clip_note_toss: 0.0,
        }
    }
}

#[derive(Clone, Copy, Default)]
struct Vec3 {
    x: f64,
    y: f64,
    z: f64,
}

#[derive(Clone, Copy, Default)]
struct Proj2 {
    x: f64,
    y: f64,
    depth: f64,
}

struct CoatPalette {
    fur: Rgba,
    rim: Rgba,
    eye: Rgba,
    lid: Rgba,
    mouth: Rgba,
    stripe: Rgba,
    pad: Rgba,
    has_pupil: bool,
    pupil: Rgba,
    has_stripe: bool,
    spin0: [u8; 3],
    spin1: [u8; 3],
}

const COL_INK: Rgba = Rgba::from_hex(0x050505, 255);
const COL_STICKER: Rgba = Rgba::from_hex(0xF6F6F3, 255);
const COL_AMBER: Rgba = Rgba::from_hex(0xEAB73C, 255);
const COL_GREY: Rgba = Rgba::from_hex(0x8D8D8D, 255);
const JIANZHOU_TABBY: Rgba = Rgba::from_hex(0xA38B73, 255);

const BLACK_PAL: CoatPalette = CoatPalette {
    fur: Rgba::from_hex(0x050505, 255),
    rim: Rgba::from_hex(0x414141, 255),
    eye: Rgba::from_hex(0xEAB73C, 255),
    lid: Rgba::from_hex(0xEAB73C, 255),
    mouth: Rgba::from_hex(0xA32A38, 255),
    stripe: Rgba::from_hex(0x000000, 255),
    pad: Rgba::from_hex(0xEC93A8, 255),
    has_pupil: false,
    pupil: Rgba::from_hex(0x000000, 255),
    has_stripe: false,
    spin0: [255, 255, 255],
    spin1: [62, 62, 62],
};
const ORANGE_PAL: CoatPalette = CoatPalette {
    fur: Rgba::from_hex(0xEE8E35, 255),
    rim: Rgba::from_hex(0xB4520F, 255),
    eye: Rgba::from_hex(0xFFF3D6, 255),
    lid: Rgba::from_hex(0x4A1F06, 255),
    mouth: Rgba::from_hex(0x6B1420, 255),
    stripe: Rgba::from_hex(0xC55F14, 255),
    pad: Rgba::from_hex(0xFFD0DC, 255),
    has_pupil: true,
    pupil: Rgba::from_hex(0x1D0D04, 255),
    has_stripe: true,
    spin0: [255, 255, 255],
    spin1: [190, 92, 20],
};
const CALICO_PAL: CoatPalette = CoatPalette {
    fur: Rgba::from_hex(0xEBE5D9, 255),
    rim: Rgba::from_hex(0xABA193, 255),
    eye: Rgba::from_hex(0xEAB73C, 255),
    lid: Rgba::from_hex(0x3B281C, 255),
    mouth: Rgba::from_hex(0x7A1E2A, 255),
    stripe: Rgba::from_hex(0xEE8E35, 255),
    pad: Rgba::from_hex(0xF48FA6, 255),
    has_pupil: true,
    pupil: Rgba::from_hex(0x1D0D04, 255),
    has_stripe: false,
    spin0: [255, 255, 255],
    spin1: [140, 102, 68],
};
const JIANZHOU_PAL: CoatPalette = CoatPalette {
    fur: Rgba::from_hex(0xEBE5D9, 255),
    rim: Rgba::from_hex(0x9B8D7E, 255),
    eye: Rgba::from_hex(0xC9D97A, 255),
    lid: Rgba::from_hex(0x382A21, 255),
    mouth: Rgba::from_hex(0x7A1E2A, 255),
    stripe: Rgba::from_hex(0x4C3A2E, 255),
    pad: Rgba::from_hex(0xF48FA6, 255),
    has_pupil: true,
    pupil: Rgba::from_hex(0x1D1612, 255),
    has_stripe: false,
    spin0: [255, 255, 255],
    spin1: [122, 100, 82],
};

pub const SE: f64 = 0.3746065934159120; // sin(22 deg)
pub const CE: f64 = 0.9271838545667874; // cos(22 deg)
const HEAD_SCALE: f64 = 0.8;
const HEAD_PULL: f64 = 0.85;
const SKULL: [f64; 3] = [26.0, 20.0, 21.5];
const THIGH: f64 = 11.5;
const SHIN: f64 = 11.0;
const UPPER: f64 = 10.5;
const FORE: f64 = 10.5;
const TAIL_N: usize = 12;
const TAIL_LEN: f64 = 52.0;
const TAIL_R0: f64 = 4.5;
const TAIL_R1: f64 = 1.7;
const OUTLINE_ISO: f64 = 3.1;
const EYE_AZ: f64 = 0.485;
const EYE_EL: f64 = 0.12;
const EYE_R: f64 = 5.6;
const EYE_W: f64 = 1.5;
const SPIN_EL: f64 = 0.99;
const SPIN_R: f64 = 7.4;
const SPOKE_L: f64 = 5.4;
const SPOKE_W: f64 = 3.5;
const EAR_MELT: f64 = 2.0;

const PART_BODY: usize = 0;
const PART_TAIL: usize = 5;
const PART_SKULL: usize = 6;
const PART_EARL: usize = 7;
const PART_EARR: usize = 8;

const MAX_ELL: usize = 150;
const L_ANG: usize = 48;
const SDF_PAD: f64 = 7.0;
const SDF_INF: f32 = 30.0;

#[inline]
fn clamp(o: f64, lo: f64, hi: f64) -> f64 { o.clamp(lo, hi) }
#[inline]
fn smooth(o: f64, lo: f64, hi: f64) -> f64 {
    let t = clamp((o - lo) / (hi - lo), 0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
#[inline]
fn mix(a: f64, b: f64, t: f64) -> f64 { a + (b - a) * t }
#[inline]
fn v3(x: f64, y: f64, z: f64) -> Vec3 { Vec3 { x, y, z } }
#[inline]
fn add(a: Vec3, b: Vec3, s: f64) -> Vec3 { v3(a.x + b.x * s, a.y + b.y * s, a.z + b.z * s) }
#[inline]
fn sub(a: Vec3, b: Vec3) -> Vec3 { v3(a.x - b.x, a.y - b.y, a.z - b.z) }
#[inline]
fn dot(a: Vec3, b: Vec3) -> f64 { a.x * b.x + a.y * b.y + a.z * b.z }
#[inline]
fn vlen(a: Vec3) -> f64 { (a.x * a.x + a.y * a.y + a.z * a.z).sqrt() }
#[inline]
fn nrm(a: Vec3, fallback: Vec3) -> Vec3 {
    let l = vlen(a);
    if l > 1e-6 { v3(a.x / l, a.y / l, a.z / l) } else { fallback }
}
#[inline]
fn nrm_z(a: Vec3) -> Vec3 { nrm(a, v3(0.0, 0.0, 1.0)) }
#[inline]
fn lerp_v(a: Vec3, b: Vec3, t: f64) -> Vec3 { v3(mix(a.x, b.x, t), mix(a.y, b.y, t), mix(a.z, b.z, t)) }
#[inline]
fn cross(a: Vec3, b: Vec3) -> Vec3 {
    v3(a.y * b.z - a.z * b.y, a.z * b.x - a.x * b.z, a.x * b.y - a.y * b.x)
}
#[inline]
fn bez(a: Vec3, b: Vec3, c: Vec3, t: f64) -> Vec3 {
    let u = 1.0 - t;
    let u2 = u * u;
    let uv = 2.0 * u * t;
    let t2 = t * t;
    v3(a.x * u2 + b.x * uv + c.x * t2, a.y * u2 + b.y * uv + c.y * t2, a.z * u2 + b.z * uv + c.z * t2)
}
#[inline]
fn rot_axis(v: Vec3, axis: Vec3, ang: f64) -> Vec3 {
    let (s, c) = ang.sin_cos();
    let d = dot(v, axis) * (1.0 - c);
    let k = cross(axis, v);
    v3(v.x * c + k.x * s + axis.x * d, v.y * c + k.y * s + axis.y * d, v.z * c + k.z * s + axis.z * d)
}
#[inline]
fn project(o: Vec3) -> Proj2 {
    Proj2 { x: o.x, y: o.z * SE - o.y * CE, depth: o.z * CE + o.y * SE }
}
#[inline]
fn smin_f(i: f32, j: f32, e: f32) -> f32 {
    let s = e - (i - j).abs();
    i.min(j) - if s > 0.0 { s * s / e * 0.25 } else { 0.0 }
}
#[inline]
fn hash_noise(o: f64) -> f64 {
    let q = (o * 127.1 + 3.7).sin() * 43758.5453;
    (q - q.floor()) * 2.0 - 1.0
}

#[derive(Clone, Copy)]
struct RootFrame {
    lift: f64,
    kx: f64,
    sq: f64,
    pivot_y: f64,
    ox: f64,
    oy: f64,
    oz: f64,
    cy: f64,
    sy: f64,
    cp: f64,
    sp: f64,
    cr: f64,
    sr: f64,
}

impl Default for RootFrame {
    fn default() -> Self {
        Self {
            lift: 0.0, kx: 1.0, sq: 1.0, pivot_y: 0.0,
            ox: 0.0, oy: 0.0, oz: 0.0,
            cy: 1.0, sy: 0.0, cp: 1.0, sp: 0.0, cr: 1.0, sr: 0.0,
        }
    }
}

impl RootFrame {
    fn rot(&self, p: f64, t: f64, r: f64) -> Vec3 {
        let ia = p * self.cr - t * self.sr;
        let w = p * self.sr + t * self.cr;
        let b = w * self.cp - r * self.sp;
        let qa = w * self.sp + r * self.cp;
        v3(ia * self.cy + qa * self.sy, b, -ia * self.sy + qa * self.cy)
    }
    fn dir(&self, p: Vec3) -> Vec3 { self.rot(p.x, p.y, p.z) }
    fn vec(&self, p: Vec3) -> Vec3 { self.rot(p.x * self.kx, p.y * self.sq, p.z * self.kx) }
    fn pt(&self, p: Vec3) -> Vec3 {
        let t = self.rot(p.x * self.kx, p.y * self.sq - self.pivot_y, p.z * self.kx);
        v3(t.x + self.ox, t.y + self.pivot_y + self.oy + self.lift, t.z + self.oz)
    }
}

#[derive(Clone, Copy, Default)]
struct SolvedLeg {
    hip: Vec3,
    knee: Vec3,
    paw: Vec3,
    foot: Vec3,
    dir: Vec3,
    side: f64,
    front: bool,
}

struct SolvedRig {
    jianzhou: bool,
    f: RootFrame,
    pelvis: Vec3,
    chest: Vec3,
    mid: Vec3,
    neck_ctl: Vec3,
    head: Vec3,
    hx: Vec3,
    hy: Vec3,
    hz: Vec3,
    back: Vec3,
    ear_l_tip: Vec3,
    ear_r_tip: Vec3,
    legs: [SolvedLeg; 4],
    tail: [Vec3; TAIL_N + 1],
    up: f64,
    sl: f64,
    chest_at: usize,
}

impl SolvedRig {
    fn hp(&self, x: f64, y: f64, z: f64) -> Vec3 {
        v3(
            self.head.x + self.hx.x * x + self.hy.x * y + self.hz.x * z,
            self.head.y + self.hx.y * x + self.hy.y * y + self.hz.y * z,
            self.head.z + self.hx.z * x + self.hy.z * y + self.hz.z * z,
        )
    }
    fn tail_r(i: f64) -> f64 {
        mix(TAIL_R0, TAIL_R1, (i / TAIL_N as f64).powf(0.9))
    }
}

struct EarSlice {
    x: f64, y: f64, z: f64, hw: f64, th: f64, a: f64, b: f64,
}

fn ear_sample(side: f64, ear: &Ear, y: f64) -> EarSlice {
    let curve = |o: f64, q: f64, p: f64| q * (1.0 - (1.0 - (o / 34.0).min(1.0)).powf(p)).powf(0.86);
    let fo = 1.0 + curve(y, 10.4, 1.9);
    let fi = 1.0 + curve(y, 12.5, 1.6);
    let th = 1.0 + curve(y, 9.5, 1.5);
    let j = smooth(-y, -34.0, -10.0);
    let g = 15.5 + (fo - fi) * 0.5;
    let x = 41.0 - y;
    let a = -2.5 + 0.06 * y;
    const E: f64 = 15.0;
    const A0: f64 = 13.0;
    const C0: f64 = -2.0;
    let h = -ear.pitch * j;
    let p = -ear.splay * j;
    let t0 = g - E;
    let mut r = x - A0;
    let mut ia = a - C0;
    let w = r * h.cos() - ia * h.sin();
    ia = r * h.sin() + ia * h.cos();
    r = w;
    let w2 = t0 * p.cos() - r * p.sin();
    r = t0 * p.sin() + r * p.cos();
    let t = w2;
    EarSlice {
        x: side * (E + t),
        y: A0 + r,
        z: C0 + ia,
        hw: (fo + fi) * 0.5,
        th,
        a: h,
        b: side * p,
    }
}

fn solve_two_bone_ik(hip: Vec3, target: Vec3, mut l1: f64, mut l2: f64, bend: Vec3) -> (Vec3, Vec3) {
    let mut g = sub(target, hip);
    let mut x = vlen(g);
    let a_max = (l1 + l2) * 0.985;
    let mut paw = target;
    if x > a_max {
        let r = (x / a_max).min(1.7);
        l1 *= r;
        l2 *= r;
        if x > a_max * 1.7 {
            paw = add(hip, g, a_max * 1.7 / x);
            g = sub(paw, hip);
            x = a_max * 1.7;
        }
    }
    let a = nrm(g, v3(0.0, -1.0, 0.0));
    let c = x.max((l1 - l2).abs() + 0.5);
    let mut h = add(bend, a, -dot(bend, a));
    if vlen(h) < 0.05 {
        h = add(v3(0.0, 1.0, 0.0), a, -a.y);
    }
    h = nrm(h, v3(0.0, 1.0, 0.0));
    let p = clamp((l1 * l1 - l2 * l2 + c * c) / (2.0 * c), -l1, l1);
    let t = (l1 * l1 - p * p).max(0.0).sqrt();
    (add(add(hip, a, p), h, t), paw)
}

fn solve_pose(q: &CatPose, coat: CatCoat) -> SolvedRig {
    let mut y = RootFrame::default();
    y.sq = clamp(q.root.squash, 0.4, 2.0);
    y.kx = 1.0 / y.sq.sqrt();
    y.pivot_y = q.root.pivot_y;
    y.ox = q.root.x;
    y.oy = q.root.y;
    y.oz = q.root.z;
    (y.sy, y.cy) = q.root.yaw.sin_cos();
    (y.sp, y.cp) = q.root.pitch.sin_cos();
    (y.sr, y.cr) = q.root.roll.sin_cos();

    let fv = v3(q.pelvis.x, q.pelvis.y, q.pelvis.z);
    let jv = v3(q.chest.x, q.chest.y, q.chest.z);
    let gv = sub(jv, fv);
    let xv = nrm_z(gv);
    let av = vlen(gv);
    let ev = smooth(xv.y, 0.05, 0.85);
    let a_dir = nrm_z(v3(gv.x, 0.0, gv.z.max(-6.0) + 9.0 + 6.0 * ev));
    let c_dir = v3(a_dir.z, 0.0, -a_dir.x);

    let hip_off = |base: Vec3, side: f64, sq: f64, vq: f64, mq: f64, roll: f64| -> Vec3 {
        let (sn, cs) = roll.sin_cos();
        let cv = side * sq;
        let uv = -vq;
        let dv = cv * cs - uv * sn;
        let gv2 = cv * sn + uv * cs;
        add(add(v3(base.x, base.y + gv2, base.z), c_dir, dv), a_dir, mq)
    };

    let p_back = nrm(add(v3(-a_dir.x * ev, 1.0 - ev, -a_dir.z * ev), xv, -dot(v3(-a_dir.x * ev, 1.0 - ev, -a_dir.z * ev), xv)), v3(0.0, 1.0, 0.0));
    let t_arch = clamp(1.5 + (28.0 - av) * 0.35, -2.0, 7.0) + q.spine_bend;
    let r_mid = add(lerp_v(fv, jv, 0.5), p_back, t_arch);
    let ia = 8.0 - (y.pt(fv).y - q.root.y).min(y.pt(jv).y - q.root.y);
    y.lift = ia.max(0.0);

    let w = &q.head;
    let (hqa, hb) = w.yaw.sin_cos();
    let (hi_s, hi) = w.pitch.sin_cos();
    let (hs, he) = w.roll.sin_cos();
    let head_rot = |hx: f64, hy: f64, hz: f64| -> Vec3 {
        let vq = hx * he - hy * hs;
        let mq = hx * hs + hy * he;
        let jq = mq * hi - hz * hi_s;
        let sv = mq * hi_s + hz * hi;
        v3(vq * hb + sv * hqa, jq, -vq * hqa + sv * hb)
    };
    let d_ax = y.vec(head_rot(HEAD_SCALE, 0.0, 0.0));
    let u_ax = y.vec(head_rot(0.0, HEAD_SCALE, 0.0));
    let k_ax = y.vec(head_rot(0.0, 0.0, HEAD_SCALE));
    let mut head_pos = y.pt(lerp_v(jv, v3(w.x, w.y, w.z), HEAD_PULL));
    let ba = ((d_ax.y * SKULL[0]).powi(2) + (u_ax.y * SKULL[1]).powi(2) + (k_ax.y * SKULL[2]).powi(2)).sqrt();
    head_pos.y += (ba - (head_pos.y - q.root.y)).max(0.0);

    let mut legs = [SolvedLeg::default(); 4];
    for (idx, leg_slot) in legs.iter_mut().enumerate() {
        let is_front = idx < 2;
        let side = if idx % 2 == 0 { 1.0 } else { -1.0 };
        let vq = q.leg(idx);
        let mq = if is_front {
            hip_off(jv, side, 8.6, 5.0 + 1.0 * ev, 1.0 + 9.5 * ev, q.chest.roll)
        } else {
            hip_off(fv, side, 9.2 + 2.0 * ev, 5.0 - 4.0 * ev, 2.5 * ev, q.pelvis.roll)
        };
        let jq = smooth(vq.y, 4.0, 16.0);
        let sv = clamp(vq.curl, 0.0, 1.0);
        let cv = nrm_z(add(v3(0.1 * side, 0.0, 1.0), a_dir, 0.6));
        let cv_pos = v3(vq.x, vq.y + 4.6, vq.z);
        let uv = nrm(sub(cv_pos, mq), v3(0.0, -1.0, 0.0));
        let dv = cross(uv, c_dir);
        let gv2 = if is_front { -1.0 } else { 1.0 };
        let uc = dot(uv, c_dir);
        let fv2 = add(
            add(v3(dv.x * gv2, dv.y * gv2, dv.z * gv2), if is_front { v3(0.0, 1.0, 0.0) } else { a_dir }, 0.7 * gv2 * uc * uc),
            c_dir,
            0.28 * side,
        );
        let (knee, paw) = if is_front {
            solve_two_bone_ik(mq, cv_pos, UPPER, FORE, fv2)
        } else {
            solve_two_bone_ik(mq, cv_pos, THIGH, SHIN, fv2)
        };
        let lv = nrm_z(add(nrm(sub(paw, knee), v3(0.0, -1.0, 0.0)), a_dir, if is_front { 0.9 } else { 0.0 }));
        let mut fv_dir = nrm(lerp_v(cv, lv, jq * 0.85), cv);
        fv_dir = nrm(lerp_v(fv_dir, v3(0.0, -1.0, -0.25), sv * 0.8), cv);
        let mut tv = add(paw, fv_dir, 1.8);
        tv.y -= 0.2;
        *leg_slot = SolvedLeg {
            hip: y.pt(mq),
            knee: y.pt(knee),
            paw: y.pt(paw),
            foot: y.pt(tv),
            dir: fv_dir,
            side,
            front: is_front,
        };
    }

    // Tail (12 segments + ground collision)
    let o = &q.tail;
    let a_len = TAIL_LEN / TAIL_N as f64;
    let mut ma = v3(-a_dir.x * o.lift.cos(), o.lift.sin(), -a_dir.z * o.lift.cos());
    let mut tx = v3(a_dir.x * o.lift.sin(), o.lift.cos(), a_dir.z * o.lift.sin());
    ma = rot_axis(ma, v3(0.0, 1.0, 0.0), -o.side);
    tx = rot_axis(tx, v3(0.0, 1.0, 0.0), -o.side);
    let ga = add(add(add(fv, xv, -9.0 - 1.0 * ev), a_dir, -3.0 - 7.0 * ev), p_back, 3.0 * (1.0 - ev));
    ma = y.dir(ma);
    tx = y.dir(tx);
    let mut tail = [Vec3::default(); TAIL_N + 1];
    tail[0] = y.pt(ga);
    let na = q.root.y;
    let cq = clamp(o.ground, 0.0, 1.0);
    if cq > 0.0 {
        tail[0].y = tail[0].y.max(mix(tail[0].y, na + SolvedRig::tail_r(0.0), cq));
    }
    let mut sa = 0.0;
    let mut dax = 0.0;
    let mut daz = 1.0;
    {
        let yq = y.dir(rot_axis(v3(-a_dir.x, 0.0, -a_dir.z), v3(0.0, 1.0, 0.0), -o.side));
        let ca = yq.x.hypot(yq.z);
        if ca > 0.05 {
            dax = yq.x / ca;
            daz = yq.z / ca;
        }
    }
    for i in 1..=TAIL_N {
        let ca = cross(tx, ma);
        let sq = i as f64 / TAIL_N as f64;
        let vq = o.wave * (o.phase - 3.6 * sq).sin() * (0.15 + 0.85 * sq);
        let mq = o.curl_side / TAIL_N as f64 + (vq - sa);
        let jq = o.curl_up / TAIL_N as f64;
        sa = vq;
        let sv = nrm_z(add(ma, ca, -clamp(mq, -1.2, 1.2).tan()));
        let cv = add(v3(sv.x * jq.cos(), sv.y * jq.cos(), sv.z * jq.cos()), tx, jq.sin());
        tx = nrm_z(add(tx, sv, -jq.sin() / jq.cos().max(0.2)));
        ma = nrm_z(cv);
        tx = nrm_z(add(tx, ma, -dot(tx, ma)));
        let cv_pos = tail[i - 1];
        let mut uv = add(cv_pos, ma, a_len);
        let dv = na + SolvedRig::tail_r(i as f64);
        if cq > 0.0 && uv.y < dv {
            let gv = uv;
            let fv2 = tx;
            let kv = ((dv - uv.y) / a_len).min(1.0);
            let lv = mix(uv.y, dv, cq);
            let fv_y = clamp(lv - cv_pos.y, -a_len, a_len);
            let tv = (a_len * a_len - fv_y * fv_y).max(0.05).sqrt();
            let zv = (0.45 - (ma.x * dax + ma.z * daz)).max(0.0);
            let mut z_x = ma.x + dax * zv;
            let mut w_z = ma.z + daz * zv;
            let jv2 = z_x.hypot(w_z);
            if jv2 > 1e-9 {
                z_x /= jv2;
                w_z /= jv2;
            }
            uv = v3(cv_pos.x + z_x * tv, lv, cv_pos.z + w_z * tv);
            ma = nrm_z(sub(uv, cv_pos));
            tx = add(tx, v3(0.0, 1.0, 0.0), 3.0 * kv * cq);
            tx = nrm(add(tx, ma, -dot(tx, ma)), v3(0.0, 1.0, 0.0));
            if cq < 1.0 {
                uv = lerp_v(gv, uv, cq);
                ma = nrm_z(sub(uv, cv_pos));
                tx = lerp_v(fv2, tx, cq);
                tx = nrm(add(tx, ma, -dot(tx, ma)), fv2);
            }
        }
        let gv = ma.x.hypot(ma.z);
        let fv_x = dax * (1.0 - gv) + ma.x;
        let kv_z = daz * (1.0 - gv) + ma.z;
        let mut lv = fv_x.hypot(kv_z);
        if lv < 1e-9 {
            lv = 1.0;
        }
        dax = fv_x / lv;
        daz = kv_z / lv;
        tail[i] = uv;
    }

    let mut rig = SolvedRig {
        jianzhou: coat == CatCoat::Jianzhou,
        f: y,
        pelvis: y.pt(fv),
        chest: y.pt(jv),
        mid: y.pt(r_mid),
        neck_ctl: y.pt(add(jv, xv, 6.0)),
        head: head_pos,
        hx: d_ax,
        hy: u_ax,
        hz: k_ax,
        back: y.dir(p_back),
        ear_l_tip: Vec3::default(),
        ear_r_tip: Vec3::default(),
        legs,
        tail,
        up: ev,
        sl: av,
        chest_at: 0,
    };
    let el_tip = ear_sample(1.0, &q.ear_l, 0.0);
    let er_tip = ear_sample(-1.0, &q.ear_r, 0.0);
    rig.ear_l_tip = rig.hp(el_tip.x, el_tip.y, el_tip.z);
    rig.ear_r_tip = rig.hp(er_tip.x, er_tip.y, er_tip.z);
    rig
}

#[derive(Clone, Copy)]
struct PartRange {
    part: usize,
    a: usize,
    b: usize,
    rim: i32,
}

#[derive(Default)]
struct MsBuf {
    next: Vec<i32>,
    contours: Vec<Vec<f64>>,
    contour_count: usize,
    smooth_tmp: Vec<f64>,
}

struct SdfGrid {
    fa: usize,
    pa: usize,
    cap: usize,
    mq: f64,
    qv: f64,
    uq: f64,
    part_sdf: [Vec<f32>; 9],
    x_a: Vec<f32>,
    e_a: Vec<f32>,
    y_a: Vec<f32>,
}

impl Default for SdfGrid {
    fn default() -> Self {
        Self {
            fa: 0,
            pa: 0,
            cap: 0,
            mq: 0.0,
            qv: 0.0,
            uq: 1.0,
            part_sdf: std::array::from_fn(|_| Vec::new()),
            x_a: Vec::new(),
            e_a: Vec::new(),
            y_a: Vec::new(),
        }
    }
}

impl MsBuf {
    fn marching_squares(&mut self, o: &[f32], fa: usize, pa: usize, mq: f64, qv: f64, uq: f64, iso: f64, smooth_iters: i32, rbox: Option<[usize; 4]>) {
        let j = fa * pa;
        self.next[..j * 2].fill(-1);
        let (x0, y0, x1, y1) = match rbox {
            Some(b) => (b[0], b[1], b[2], b[3]),
            None => (0, 0, fa - 1, pa - 1),
        };
        let iso_f = iso as f32;
        for c in y0..y1 {
            let start = c * fa + x0;
            let end = c * fa + x1;
            for h in start..end {
                let t = (if o[h] < iso_f { 1 } else { 0 })
                    | (if o[h + 1] < iso_f { 2 } else { 0 })
                    | (if o[h + fa + 1] < iso_f { 4 } else { 0 })
                    | (if o[h + fa] < iso_f { 8 } else { 0 });
                if t == 0 || t == 15 {
                    continue;
                }
                let r = (h * 2) as i32;
                let ia = ((h + 1) * 2 + 1) as i32;
                let w = ((h + fa) * 2) as i32;
                let b = (h * 2 + 1) as i32;
                match t {
                    1 => self.next[b as usize] = r,
                    2 => self.next[r as usize] = ia,
                    3 => self.next[b as usize] = ia,
                    4 => self.next[ia as usize] = w,
                    6 => self.next[r as usize] = w,
                    7 => self.next[b as usize] = w,
                    8 => self.next[w as usize] = b,
                    9 => self.next[w as usize] = r,
                    11 => self.next[w as usize] = ia,
                    12 => self.next[ia as usize] = b,
                    13 => self.next[ia as usize] = r,
                    14 => self.next[r as usize] = b,
                    5 => {
                        self.next[b as usize] = r;
                        self.next[ia as usize] = w;
                    }
                    10 => {
                        self.next[r as usize] = ia;
                        self.next[w as usize] = b;
                    }
                    _ => {}
                }
            }
        }

        self.contour_count = 0;
        let end_edge = j.min((y1 + 1) * fa) * 2;
        for c in (y0 * fa * 2)..end_edge {
            if self.next[c] < 0 {
                continue;
            }
            if self.contour_count >= self.contours.len() {
                self.contours.push(Vec::new());
            }
            let p = &mut self.contours[self.contour_count];
            p.clear();
            let mut t = c as i32;
            while t >= 0 && self.next[t as usize] >= 0 {
                let r = (t >> 1) as usize;
                let ia = (t & 1) != 0;
                let w = o[r] as f64;
                let b = o[if ia { r + fa } else { r + 1 }] as f64;
                let denom = b - w;
                let qa = if denom.abs() > 1e-9 { clamp((iso - w) / denom, 0.0, 1.0) } else { 0.5 };
                let ix = r % fa;
                let iy = (r - ix) / fa;
                p.push(mq + (ix as f64 + if ia { 0.0 } else { qa }) * uq);
                p.push(qv + (iy as f64 + if ia { qa } else { 0.0 }) * uq);
                let e = self.next[t as usize];
                self.next[t as usize] = -1;
                t = e;
            }
            if p.len() < 12 {
                continue;
            }
            for _ in 0..smooth_iters {
                let r = p.len();
                self.smooth_tmp.resize(r, 0.0);
                for w in 0..r {
                    self.smooth_tmp[w] = (p[(w + r - 2) % r] + 2.0 * p[w] + p[(w + 2) % r]) * 0.25;
                }
                std::mem::swap(p, &mut self.smooth_tmp);
            }
            self.contour_count += 1;
        }
    }

    fn trace_contours(&self, ctx: &mut Canvas2D) {
        ctx.begin_path();
        for ci in 0..self.contour_count {
            let y = &self.contours[ci];
            let f = y.len();
            ctx.move_to((y[f - 2] + y[0]) * 0.5, (y[f - 1] + y[1]) * 0.5);
            let mut j = 0;
            while j < f {
                let g = (j + 2) % f;
                ctx.quadratic_curve_to(y[j], y[j + 1], (y[j] + y[g]) * 0.5, (y[j + 1] + y[g + 1]) * 0.5);
                j += 2;
            }
            ctx.close_path();
        }
    }
}

struct EllData {
    count: usize,
    parts: Vec<PartRange>,
    ex: [f64; MAX_ELL],
    ey: [f64; MAX_ELL],
    ez: [f64; MAX_ELL],
    py3: [f64; MAX_ELL],
    c_xx: [f64; MAX_ELL],
    c_xy: [f64; MAX_ELL],
    c_yy: [f64; MAX_ELL],
    inv_xx: [f64; MAX_ELL],
    inv_xy: [f64; MAX_ELL],
    inv_yy: [f64; MAX_ELL],
    dz_x: [f64; MAX_ELL],
    dz_y: [f64; MAX_ELL],
    dz_var: [f64; MAX_ELL],
    r_sq_sum: [f64; MAX_ELL],
    r_avg: [f64; MAX_ELL],
    sh_x: [f64; MAX_ELL],
    sh_z: [f64; MAX_ELL],
    sh_xx: [f64; MAX_ELL],
    sh_xz: [f64; MAX_ELL],
    sh_zz: [f64; MAX_ELL],
    sh_min_r: [f64; MAX_ELL],
    part: [u8; MAX_ELL],
    cos_tbl: [f64; L_ANG],
    sin_tbl: [f64; L_ANG],
    cos_tbl_f: [f32; L_ANG],
    sin_tbl_f: [f32; L_ANG],
    sup_x: Vec<f64>,
    sup_y: Vec<f64>,
    sup_d: Vec<f64>,
    sh_cap: Vec<f64>,
}

impl EllData {
    fn new() -> Self {
        let mut cos_tbl = [0.0f64; L_ANG];
        let mut sin_tbl = [0.0f64; L_ANG];
        let mut cos_tbl_f = [0.0f32; L_ANG];
        let mut sin_tbl_f = [0.0f32; L_ANG];
        for i in 0..L_ANG {
            let (sn, cs) = (i as f64 / L_ANG as f64 * TAU).sin_cos();
            cos_tbl[i] = cs;
            sin_tbl[i] = sn;
            cos_tbl_f[i] = cs as f32;
            sin_tbl_f[i] = sn as f32;
        }
        Self {
            count: 0,
            parts: Vec::with_capacity(16),
            ex: [0.0; MAX_ELL],
            ey: [0.0; MAX_ELL],
            ez: [0.0; MAX_ELL],
            py3: [0.0; MAX_ELL],
            c_xx: [0.0; MAX_ELL],
            c_xy: [0.0; MAX_ELL],
            c_yy: [0.0; MAX_ELL],
            inv_xx: [0.0; MAX_ELL],
            inv_xy: [0.0; MAX_ELL],
            inv_yy: [0.0; MAX_ELL],
            dz_x: [0.0; MAX_ELL],
            dz_y: [0.0; MAX_ELL],
            dz_var: [0.0; MAX_ELL],
            r_sq_sum: [0.0; MAX_ELL],
            r_avg: [0.0; MAX_ELL],
            sh_x: [0.0; MAX_ELL],
            sh_z: [0.0; MAX_ELL],
            sh_xx: [0.0; MAX_ELL],
            sh_xz: [0.0; MAX_ELL],
            sh_zz: [0.0; MAX_ELL],
            sh_min_r: [0.0; MAX_ELL],
            part: [0; MAX_ELL],
            cos_tbl,
            sin_tbl,
            cos_tbl_f,
            sin_tbl_f,
            sup_x: vec![0.0; MAX_ELL * L_ANG],
            sup_y: vec![0.0; MAX_ELL * L_ANG],
            sup_d: vec![0.0; MAX_ELL * L_ANG],
            sh_cap: vec![0.0; MAX_ELL * L_ANG],
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn push_ellipsoid(&mut self, part: usize, q: Vec3, xx: f64, mut xy: f64, mut xz: f64, mut yy: f64, mut yz: f64, mut zz: f64, has_floor: bool, floor_y: f64) -> usize {
        let mut xx = xx;
        let a = self.count;
        self.count += 1;
        if has_floor {
            let e = yy.sqrt();
            let s = q.y - floor_y;
            if s < e {
                let u = (s / e).max(0.3);
                let m = u.powf(-0.22);
                xy *= u * m;
                yz *= u * m;
                yy *= u * u;
                xx *= m * m;
                xz *= m * m;
                zz *= m * m;
            }
        }
        self.part[a] = part as u8;
        self.py3[a] = q.y;
        self.ex[a] = q.x;
        self.ey[a] = q.z * SE - q.y * CE;
        self.ez[a] = q.z * CE + q.y * SE;

        let c = xx;
        let h = xz * SE - xy * CE;
        let p = zz * SE * SE - 2.0 * yz * SE * CE + yy * CE * CE;
        let t = xz * CE + xy * SE;
        let r = zz * SE * CE + yz * (SE * SE - CE * CE) - yy * SE * CE;
        let ia = zz * CE * CE + 2.0 * yz * SE * CE + yy * SE * SE;

        self.c_xx[a] = c;
        self.c_xy[a] = h;
        self.c_yy[a] = p;
        let det = (c * p - h * h).max(1e-6);
        self.inv_xx[a] = p / det;
        self.inv_xy[a] = -h / det;
        self.inv_yy[a] = c / det;
        self.dz_x[a] = self.inv_xx[a] * t + self.inv_xy[a] * r;
        self.dz_y[a] = self.inv_xy[a] * t + self.inv_yy[a] * r;
        self.dz_var[a] = (ia - (self.dz_x[a] * t + self.dz_y[a] * r)).max(0.0);
        self.r_sq_sum[a] = c + p;
        self.r_avg[a] = ((c + p) * 0.5).sqrt();

        const L: f64 = 0.34;
        const P: f64 = 0.13;
        const EA: f64 = 34.0;
        let b = (-q.y.max(0.0) / EA).exp();
        let qa = L * b;
        let i_val = P * b;
        let big_i = EA * (1.0 - b);
        self.sh_x[a] = q.x + L * big_i;
        self.sh_z[a] = q.z + P * big_i;
        self.sh_xx[a] = xx + 2.0 * qa * xy + qa * qa * yy;
        self.sh_xz[a] = xz + qa * yz + i_val * xy + qa * i_val * yy;
        self.sh_zz[a] = zz + 2.0 * i_val * yz + i_val * i_val * yy;
        let mid = (self.sh_xx[a] + self.sh_zz[a]) * 0.5;
        let rad = ((self.sh_xx[a] - self.sh_zz[a]) * 0.5).hypot(self.sh_xz[a]);
        self.sh_min_r[a] = (if part >= PART_EARL { mid + rad } else { mid - rad }).max(0.0).sqrt();
        a
    }

    fn build_ellipsoids(&mut self, rig: &mut SolvedRig, q: &CatPose, hi: bool) {
        self.count = 0;
        self.parts.clear();
        let j = rig.f;
        let g = rig.up;
        let x_floor = q.root.y;

        let ax_x = j.vec(v3(1.0, 0.0, 0.0));
        let ax_y = j.vec(v3(0.0, 1.0, 0.0));
        let ax_z = j.vec(v3(0.0, 0.0, 1.0));
        let p = [
            ax_x.x * ax_x.x + ax_y.x * ax_y.x + ax_z.x * ax_z.x,
            ax_x.x * ax_x.y + ax_y.x * ax_y.y + ax_z.x * ax_z.y,
            ax_x.x * ax_x.z + ax_y.x * ax_y.z + ax_z.x * ax_z.z,
            ax_y.y * ax_y.y + ax_x.y * ax_x.y + ax_z.y * ax_z.y,
            ax_x.y * ax_x.z + ax_y.y * ax_y.z + ax_z.y * ax_z.z,
            ax_x.z * ax_x.z + ax_y.z * ax_y.z + ax_z.z * ax_z.z,
        ];
        let push_sphere = |s: &mut Self, part: usize, pos: Vec3, rad: f64, has_floor: bool, floor_y: f64| {
            let r2 = rad * rad;
            s.push_ellipsoid(part, pos, p[0] * r2, p[1] * r2, p[2] * r2, p[3] * r2, p[4] * r2, p[5] * r2, has_floor, floor_y)
        };
        let push_axis_ell = |s: &mut Self, part: usize, pos: Vec3, ax: Vec3, ay: Vec3, az: Vec3, rx: f64, ry: f64, rz: f64| {
            let (nx, ny, nz) = (rx * rx, ry * ry, rz * rz);
            s.push_ellipsoid(
                part,
                pos,
                ax.x * ax.x * nx + ay.x * ay.x * ny + az.x * az.x * nz,
                ax.x * ax.y * nx + ay.x * ay.y * ny + az.x * az.y * nz,
                ax.x * ax.z * nx + ay.x * ay.z * ny + az.x * az.z * nz,
                ax.y * ax.y * nx + ay.y * ay.y * ny + az.y * az.y * nz,
                ax.y * ax.z * nx + ay.y * ay.z * ny + az.y * az.z * nz,
                ax.z * ax.z * nx + ay.z * ay.z * ny + az.z * az.z * nz,
                false,
                0.0,
            )
        };

        // Torso & neck
        let b0 = self.count;
        let qa = clamp((28.0 / rig.sl.max(8.0)).powf(0.25), 0.93, 1.13);
        let big_i = mix(14.8, 19.0, g) * qa;
        let big_e = mix(14.4, 19.0, g) * qa;
        let big_s = mix(14.6, 16.4, g) * qa;
        let big_u = mix(10.6, 12.6, g);
        let m = if hi { 10 } else { 5 };
        let d = if hi { 8 } else { 3 };
        for n in 0..=m {
            let o = n as f64 / m as f64;
            let h = (1.0 - o) * (1.0 - o) * big_i + 2.0 * o * (1.0 - o) * big_e + o * o * big_s;
            push_sphere(self, PART_BODY, bez(rig.pelvis, rig.mid, rig.chest, o), h, true, x_floor);
        }
        for n in 1..=d {
            let o = n as f64 / d as f64;
            push_sphere(self, PART_BODY, bez(rig.chest, rig.neck_ctl, rig.head, o), mix(big_s, big_u, o.sqrt()), true, x_floor);
        }
        self.parts.push(PartRange { part: PART_BODY, a: b0, b: self.count - 1, rim: 0 });
        rig.chest_at = b0 + m;

        // 4 Legs + feet
        for idx in 0..4 {
            let h = &rig.legs[idx];
            let aa = lerp_v(h.hip, if h.front { rig.chest } else { rig.pelvis }, 0.22);
            let b = self.count;
            let ma = v3(
                h.knee.x * 1.7 - (h.hip.x + h.paw.x) * 0.35,
                h.knee.y * 1.7 - (h.hip.y + h.paw.y) * 0.35,
                h.knee.z * 1.7 - (h.hip.z + h.paw.z) * 0.35,
            );
            let r0 = if h.front { 7.4 } else { mix(8.6, 12.0, g) };
            let r1 = if h.front { 6.4 } else { mix(7.2, 9.5, g) };
            let na = if hi { 8 } else { 4 };
            for dq in 0..=na {
                let bq = dq as f64 / na as f64;
                let rad = (1.0 - bq) * (1.0 - bq) * r0 + 2.0 * bq * (1.0 - bq) * r1 + bq * bq * 5.1;
                push_sphere(self, 1 + idx, bez(aa, ma, h.paw, bq), rad, true, x_floor);
            }
            let cq = j.vec(h.dir);
            let k = 4.5 * 4.5;
            let sa = 7.0 * 7.0 - k;
            let da = nrm(cross(v3(0.0, 1.0, 0.0), h.dir), v3(1.0, 0.0, 0.0));
            let sd = j.vec(da);
            let ka = 5.2 * 5.2 - k;
            self.push_ellipsoid(
                1 + idx,
                h.foot,
                p[0] * k + cq.x * cq.x * sa + sd.x * sd.x * ka,
                p[1] * k + cq.x * cq.y * sa + sd.x * sd.y * ka,
                p[2] * k + cq.x * cq.z * sa + sd.x * sd.z * ka,
                p[3] * k + cq.y * cq.y * sa + sd.y * sd.y * ka,
                p[4] * k + cq.y * cq.z * sa + sd.y * sd.z * ka,
                p[5] * k + cq.z * cq.z * sa + sd.z * sd.z * ka,
                true,
                x_floor,
            );
            self.parts.push(PartRange { part: 1 + idx, a: b, b: self.count - 1, rim: 1 });
        }

        // Tail
        let b = self.count;
        for n in 0..=TAIL_N {
            push_sphere(self, PART_TAIL, rig.tail[n], SolvedRig::tail_r(n as f64), false, 0.0);
            if hi && n < TAIL_N {
                let o = rig.tail[n.saturating_sub(1)];
                let h = rig.tail[n];
                let aa = rig.tail[n + 1];
                let ma = rig.tail[(n + 2).min(TAIL_N)];
                push_sphere(
                    self,
                    PART_TAIL,
                    v3(
                        (9.0 * (h.x + aa.x) - o.x - ma.x) / 16.0,
                        (9.0 * (h.y + aa.y) - o.y - ma.y) / 16.0,
                        (9.0 * (h.z + aa.z) - o.z - ma.z) / 16.0,
                    ),
                    SolvedRig::tail_r(n as f64 + 0.5),
                    false,
                    0.0,
                );
            }
        }
        self.parts.push(PartRange { part: PART_TAIL, a: b, b: self.count - 1, rim: 1 });

        // Skull
        let b = self.count;
        push_axis_ell(self, PART_SKULL, rig.head, rig.hx, rig.hy, rig.hz, SKULL[0], SKULL[1], SKULL[2]);
        self.parts.push(PartRange { part: PART_SKULL, a: b, b: self.count - 1, rim: 2 });

        // Ears
        for ei in 0..2 {
            let part_id = if ei == 0 { PART_EARL } else { PART_EARR };
            let side = if ei == 0 { 1.0 } else { -1.0 };
            let ear = if ei == 0 { &q.ear_l } else { &q.ear_r };
            let b_start = self.count;
            let ma = if hi { 12 } else { 6 };
            for x in 0..ma {
                let ga = x as f64 / (ma - 1) as f64;
                let ta = 25.0 * (0.4 * ga + 0.6 * ga * ga);
                let es = ear_sample(side, ear, ta);
                let (sa, ca) = es.a.sin_cos();
                let (sb, cb) = es.b.sin_cos();
                let rot_e = |ex: f64, ey: f64, ez: f64| -> Vec3 {
                    let qv = ey * ca - ez * sa;
                    let hv = ey * sa + ez * ca;
                    let yq = ex * cb - qv * sb;
                    let ca2 = ex * sb + qv * cb;
                    v3(
                        rig.hx.x * yq + rig.hy.x * ca2 + rig.hz.x * hv,
                        rig.hx.y * yq + rig.hy.y * ca2 + rig.hz.y * hv,
                        rig.hx.z * yq + rig.hy.z * ca2 + rig.hz.z * hv,
                    )
                };
                push_axis_ell(
                    self,
                    part_id,
                    rig.hp(es.x, es.y, es.z),
                    rot_e(1.0, 0.0, 0.0),
                    rot_e(0.0, 1.0, 0.0),
                    rot_e(0.0, 0.0, 1.0),
                    es.hw,
                    1.0 + 0.03 * ta,
                    es.th,
                );
            }
            self.parts.push(PartRange { part: part_id, a: b_start, b: self.count - 1, rim: 3 });
            let b_melt = self.count - 1;
            push_axis_ell(
                self,
                PART_SKULL,
                rig.head,
                rig.hx,
                rig.hy,
                rig.hz,
                SKULL[0] * 0.995,
                SKULL[1] * 0.995,
                SKULL[2] * 0.995,
            );
            self.parts.push(PartRange { part: part_id, a: b_melt, b: self.count - 1, rim: 0 });
        }
    }

    fn precompute_support(&mut self, step: usize) {
        for q in 0..self.count {
            let (y, f, j) = (self.c_xx[q], self.c_xy[q], self.c_yy[q]);
            let (g, x) = (self.ex[q], self.ey[q]);
            let a = q * L_ANG;
            let mut e = 0;
            while e < L_ANG {
                let cs = self.cos_tbl[e];
                let sn = self.sin_tbl[e];
                let h = y * cs + f * sn;
                let p = f * cs + j * sn;
                let t = (h * cs + p * sn).sqrt();
                self.sup_x[a + e] = g + h / t;
                self.sup_y[a + e] = x + p / t;
                self.sup_d[a + e] = g * cs + x * sn + t;
                e += step;
            }
        }
    }

    fn depth_at(&self, x: f64, y: f64, skip_mask: u32) -> f64 {
        let mut best = -1e9f64;
        for j in 0..self.count {
            if ((skip_mask >> self.part[j]) & 1) != 0 {
                continue;
            }
            let g = x - self.ex[j];
            let x_d = y - self.ey[j];
            if g * g + x_d * x_d > self.r_sq_sum[j] {
                continue;
            }
            let a = 1.0 - (g * g * self.inv_xx[j] + 2.0 * g * x_d * self.inv_xy[j] + x_d * x_d * self.inv_yy[j]);
            if a <= 0.0 {
                continue;
            }
            let e = self.ez[j] + self.dz_x[j] * g + self.dz_y[j] * x_d + (a * self.dz_var[j]).sqrt();
            if e > best {
                best = e;
            }
        }
        best
    }

    fn part_box(&self, grid: &SdfGrid, part_id: usize) -> [usize; 4] {
        let (mut min_x, mut min_y, mut max_x, mut max_y) = (1e9f64, 1e9f64, -1e9f64, -1e9f64);
        for g in 0..self.count {
            let p = self.part[g] as usize;
            if p == part_id || (part_id >= PART_EARL && p == PART_SKULL) {
                let x = self.r_avg[g] * 1.5 + 4.0;
                min_x = min_x.min(self.ex[g] - x);
                max_x = max_x.max(self.ex[g] + x);
                min_y = min_y.min(self.ey[g] - x);
                max_y = max_y.max(self.ey[g] + x);
            }
        }
        [
            (((min_x - grid.mq) / grid.uq).floor() as i32).max(0) as usize,
            (((min_y - grid.qv) / grid.uq).floor() as i32).max(0) as usize,
            (((max_x - grid.mq) / grid.uq).ceil() as i32).min(grid.fa as i32 - 1).max(0) as usize,
            (((max_y - grid.qv) / grid.uq).ceil() as i32).min(grid.pa as i32 - 1).max(0) as usize,
        ]
    }

    #[allow(clippy::too_many_arguments)]
    fn stamp_capsule_sdf(&self, o: &mut [f32], fa: usize, pa: usize, mq: f64, qv: f64, uq: f64, q: usize, y: usize, step: usize, smin_k: f64, shrink: f64) {
        let x_off = q * L_ANG;
        let a_off = y * L_ANG;
        const A_STEP: usize = L_ANG / 8;
        let mut env = [0.0f32; L_ANG];
        let mut d = 0;
        while d < L_ANG {
            env[d] = (self.sup_d[x_off + d].max(self.sup_d[a_off + d]) - shrink) as f32;
            d += step;
        }
        let c = (((-env[L_ANG / 2] as f64 - SDF_PAD - mq) / uq).floor() as i32).max(0) as usize;
        let h = (((env[0] as f64 + SDF_PAD - mq) / uq).ceil() as i32).min(fa as i32 - 1).max(0) as usize;
        let p = (((-env[L_ANG * 3 / 4] as f64 - SDF_PAD - qv) / uq).floor() as i32).max(0) as usize;
        let t = (((env[L_ANG / 4] as f64 + SDF_PAD - qv) / uq).ceil() as i32).min(pa as i32 - 1).max(0) as usize;

        let (r, ia, w, b) = (env[0], env[A_STEP], env[2 * A_STEP], env[3 * A_STEP]);
        let (qa, i_v, big_i, big_e) = (env[4 * A_STEP], env[5 * A_STEP], env[6 * A_STEP], env[7 * A_STEP]);
        let s = ((self.ex[q] + self.ex[y]) * 0.5) as f32;
        let u_c = ((self.ey[q] + self.ey[y]) * 0.5) as f32;
        let m = ((self.c_xx[q].max(self.c_yy[q]) + self.c_xy[q].abs()).sqrt()
            .max((self.c_xx[y].max(self.c_yy[y]) + self.c_xy[y].abs()).sqrt())
            + (self.ex[q] - self.ex[y]).hypot(self.ey[q] - self.ey[y]) * 0.5 - shrink) as f32;
        const INV_SQRT2: f32 = std::f32::consts::FRAC_1_SQRT_2;
        let f_pad = SDF_PAD as f32;
        let f_k = smin_k as f32;
        let f_mq = mq as f32;
        let f_qv = qv as f32;
        let f_uq = uq as f32;

        for row in p..=t {
            let u = f_qv + row as f32 * f_uq;
            let k = (u - u_c) * (u - u_c);
            let row_base = row * fa;
            for col in c..=h {
                let v = f_mq + col as f32 * f_uq;
                let ba = row_base + col;
                let ua = o[ba];
                if ua < -7.0 {
                    continue;
                }
                let aa = m + (ua + f_k).min(f_pad);
                if aa < 0.0 || (v - s) * (v - s) + k > aa * aa {
                    continue;
                }
                let big_n = (v + u) * INV_SQRT2;
                let big_o = (u - v) * INV_SQRT2;
                let mut hv = v - r;
                let mut aa_idx = 0usize;
                let mut ma = big_n - ia;
                if ma > hv { hv = ma; aa_idx = A_STEP; }
                ma = u - w;
                if ma > hv { hv = ma; aa_idx = 2 * A_STEP; }
                ma = big_o - b;
                if ma > hv { hv = ma; aa_idx = 3 * A_STEP; }
                ma = -v - qa;
                if ma > hv { hv = ma; aa_idx = 4 * A_STEP; }
                ma = -big_n - i_v;
                if ma > hv { hv = ma; aa_idx = 5 * A_STEP; }
                ma = -u - big_i;
                if ma > hv { hv = ma; aa_idx = 6 * A_STEP; }
                ma = -big_o - big_e;
                if ma > hv { hv = ma; aa_idx = 7 * A_STEP; }
                if hv > ua + f_k || hv > f_pad {
                    continue;
                }

                let mut x = aa_idx + step;
                if x == L_ANG { x = 0; }
                let mut ga = v * self.cos_tbl_f[x] + u * self.sin_tbl_f[x] - env[x];
                x = if aa_idx != 0 { aa_idx - step } else { L_ANG - step };
                let mut ta = v * self.cos_tbl_f[x] + u * self.sin_tbl_f[x] - env[x];
                if ga > hv {
                    loop {
                        ta = hv;
                        hv = ga;
                        aa_idx = if aa_idx + step == L_ANG { 0 } else { aa_idx + step };
                        x = if aa_idx + step == L_ANG { 0 } else { aa_idx + step };
                        ga = v * self.cos_tbl_f[x] + u * self.sin_tbl_f[x] - env[x];
                        if ga <= hv { break; }
                    }
                } else {
                    while ta > hv {
                        ga = hv;
                        hv = ta;
                        aa_idx = if aa_idx != 0 { aa_idx - step } else { L_ANG - step };
                        x = if aa_idx != 0 { aa_idx - step } else { L_ANG - step };
                        ta = v * self.cos_tbl_f[x] + u * self.sin_tbl_f[x] - env[x];
                    }
                }
                let na = 2.0 * hv - ta - ga;
                if na > 1e-6 {
                    hv += (ga - ta) * (ga - ta) / (8.0 * na);
                }
                if f_k > 0.0 {
                    let cq = (f_k - (hv - ua).abs()).max(0.0) / f_k;
                    o[ba] = hv.min(ua) - cq * cq * f_k * 0.25;
                } else if hv < ua {
                    o[ba] = hv;
                }
            }
        }
    }
}

fn blur_sdf(o: &mut [f32], tmp: &mut [f32], fa: usize, pa: usize, mut iters: i32, rbox: Option<[usize; 4]>) {
    let (x0, y0, x1, y1) = match rbox {
        Some(b) => (b[0], b[1], b[2], b[3]),
        None => (0, 0, fa - 1, pa - 1),
    };
    while iters > 0 {
        iters -= 1;
        for a in y0..=y1 {
            let e = a * fa + x0;
            let end = a * fa + x1;
            tmp[e] = o[e];
            tmp[end] = o[end];
            if e + 1 < end {
                for c in (e + 1)..end {
                    tmp[c] = (o[c - 1] + 2.0 * o[c] + o[c + 1]) * 0.25;
                }
            }
        }
        if y0 + 1 < y1 {
            for a in (y0 + 1)..y1 {
                let e = a * fa + x0;
                let end = a * fa + x1;
                for idx in e..=end {
                    o[idx] = (tmp[idx - fa] + 2.0 * tmp[idx] + tmp[idx + fa]) * 0.25;
                }
            }
        }
    }
}

struct BandPt {
    p: Vec3,
    n: Vec3,
    t: Vec3,
}

#[derive(Clone, Copy)]
struct EllipsoidFrame {
    q: Vec3,
    e1: Vec3,
    e2: Vec3,
    center: Proj2,
    ax: [Proj2; 3],
    depth: f64,
}

impl EllipsoidFrame {
    fn at(&self, x: f64, y: f64, z: f64) -> (f64, f64) {
        (
            self.center.x + self.ax[0].x * x + self.ax[1].x * y + self.ax[2].x * z,
            self.center.y + self.ax[0].y * x + self.ax[1].y * y + self.ax[2].y * z,
        )
    }
    fn rim(&self, ang: f64) -> (f64, f64) {
        let (sn, cs) = ang.sin_cos();
        self.at(
            self.e1.x * cs + self.e2.x * sn,
            self.e1.y * cs + self.e2.y * sn,
            self.e1.z * cs + self.e2.z * sn,
        )
    }
}

fn make_ellipsoid_frame(center: Vec3, a0: Vec3, a1: Vec3, a2: Vec3) -> EllipsoidFrame {
    let view_dir = v3(0.0, SE, CE);
    let d0 = dot(a0, view_dir) / dot(a0, a0).max(1e-9);
    let d1 = dot(a1, view_dir) / dot(a1, a1).max(1e-9);
    let d2 = dot(a2, view_dir) / dot(a2, a2).max(1e-9);
    let q = nrm_z(v3(d0, d1, d2));
    let up_ref = if q.y.abs() < 0.9 { v3(0.0, 1.0, 0.0) } else { v3(1.0, 0.0, 0.0) };
    let e1 = nrm_z(cross(up_ref, q));
    let e2 = cross(q, e1);
    let cp = project(center);
    EllipsoidFrame {
        q,
        e1,
        e2,
        center: cp,
        ax: [project(a0), project(a1), project(a2)],
        depth: cp.depth,
    }
}

fn fill_ellipsoid_outline(ctx: &mut Canvas2D, ef: &EllipsoidFrame, col: Rgba, segs: usize) {
    ctx.set_fill_style(col);
    ctx.begin_path();
    for i in 0..segs {
        let pt = ef.rim(i as f64 / segs as f64 * TAU);
        if i == 0 { ctx.move_to(pt.0, pt.1); } else { ctx.line_to(pt.0, pt.1); }
    }
    ctx.close_path();
    ctx.fill();
}

fn trace_ellipsoid_cap(ctx: &mut Canvas2D, ef: &EllipsoidFrame, dir: Vec3, cos_rad: f64, steps: usize) -> bool {
    let dir = nrm_z(dir);
    let s = ef.q;
    let t = dot(dir, s);
    let sin_r = (1.0 - cos_rad * cos_rad).max(0.0).sqrt();
    let q = sub(s, v3(dir.x * t, dir.y * t, dir.z * t));
    let v = vlen(q);
    let fallback = if dir.y.abs() < 0.9 { nrm_z(v3(dir.z, 0.0, -dir.x)) } else { v3(1.0, 0.0, 0.0) };
    let r = nrm(q, fallback);
    let g = cross(dir, r);
    let c = if v < 1e-5 { if t > 0.0 { -2.0 } else { 2.0 } } else { -cos_rad * t / (sin_r * v) };
    if c >= 1.0 && t < cos_rad {
        return false;
    }
    ctx.begin_path();
    if c >= 1.0 {
        for i in 0..36 {
            let pt = ef.rim(i as f64 / 36.0 * TAU);
            if i == 0 { ctx.move_to(pt.0, pt.1); } else { ctx.line_to(pt.0, pt.1); }
        }
        ctx.close_path();
        return true;
    }
    let l = if c <= -1.0 { PI } else { c.acos() };
    let cap_pt = |ang: f64| -> Vec3 {
        let cs = sin_r * ang.cos();
        let sn = sin_r * ang.sin();
        v3(
            dir.x * cos_rad + r.x * cs + g.x * sn,
            dir.y * cos_rad + r.y * cs + g.y * sn,
            dir.z * cos_rad + r.z * cs + g.z * sn,
        )
    };
    let n_arc = ((steps as f64 * l / PI).ceil() as usize).max(8);
    let mut poly = Vec::with_capacity(n_arc + 24);
    for i in 0..=n_arc {
        let p = cap_pt(l * (2.0 * i as f64 / n_arc as f64 - 1.0));
        poly.push(ef.at(p.x, p.y, p.z));
    }
    if l < PI {
        let end_p = cap_pt(l);
        let a_start = dot(end_p, ef.e2).atan2(dot(end_p, ef.e1));
        let a_dir = dot(dir, ef.e2).atan2(dot(dir, ef.e1)) - a_start;
        let da = a_dir.sin().atan2(a_dir.cos());
        let n_rim = ((da.abs() * 6.0).ceil() as usize).max(2);
        for i in 1..(2 * n_rim) {
            poly.push(ef.rim(a_start + da * i as f64 / n_rim as f64));
        }
    }
    if poly.len() < 3 {
        return false;
    }
    let n = poly.len();
    ctx.move_to(0.5 * (poly[n - 1].0 + poly[0].0), 0.5 * (poly[n - 1].1 + poly[0].1));
    for i in 0..n {
        let cur = poly[i];
        let nxt = poly[(i + 1) % n];
        ctx.quadratic_curve_to(cur.0, cur.1, 0.5 * (cur.0 + nxt.0), 0.5 * (cur.1 + nxt.1));
    }
    ctx.close_path();
    true
}

fn fill_ellipsoid_cap(ctx: &mut Canvas2D, ef: &EllipsoidFrame, dir: Vec3, cos_rad: f64, col: Rgba, steps: usize) {
    if !trace_ellipsoid_cap(ctx, ef, dir, cos_rad, steps) {
        return;
    }
    ctx.set_fill_style(col);
    ctx.fill();
}

fn draw_jianzhou_head(ctx: &mut Canvas2D, head: &EllipsoidFrame, pal: &CoatPalette) {
    const SLICES: usize = 48;
    const ROWS: usize = 7;
    let sphere = |lon: f64, lat: f64| -> Vec3 {
        v3(lon.sin() * lat.cos(), lat.sin(), lon.cos() * lat.cos())
    };
    static CAP: OnceLock<Vec<[Vec3; ROWS + 1]>> = OnceLock::new();
    let cap = CAP.get_or_init(|| {
        let mut mesh = vec![[Vec3::default(); ROWS + 1]; SLICES + 1];
        for (i, row) in mesh.iter_mut().enumerate() {
            let lon = TAU * i as f64 / SLICES as f64 - PI;
            let a = lon.abs();
            let edge = -0.17 + 1.17 * (-a * a / (0.37 * 0.37)).exp() + 0.15 * (a * 4.6).cos()
                - 0.28 * smooth(a, 1.5, 2.6) + 0.03 * (6.0 * lon).sin();
            for (j, cell) in row.iter_mut().enumerate() {
                *cell = sphere(lon, mix(edge, PI * 0.5, j as f64 / ROWS as f64));
            }
        }
        mesh
    });

    fill_ellipsoid_outline(ctx, head, pal.fur, 32);
    ctx.set_fill_style(JIANZHOU_TABBY);
    ctx.begin_path();
    for i in 0..SLICES {
        let mut first = ROWS;
        let mut last = 0;
        for j in 0..ROWS {
            let mid = add(add(cap[i][j], cap[i + 1][j], 1.0), add(cap[i][j + 1], cap[i + 1][j + 1], 1.0), 1.0);
            if dot(mid, head.q) <= 0.0 {
                continue;
            }
            first = first.min(j);
            last = j + 1;
        }
        if first >= last {
            continue;
        }
        for j in first..=last {
            let v = cap[i][j];
            let sc = if j > 0 { 1.045 } else { 1.0 };
            let (x, y) = head.at(v.x * sc, v.y * sc, v.z * sc);
            if j == first { ctx.move_to(x, y); } else { ctx.line_to(x, y); }
        }
        for j in (first..=last).rev() {
            let v = cap[i + 1][j];
            let sc = if j > 0 { 1.045 } else { 1.0 };
            let (x, y) = head.at(v.x * sc, v.y * sc, v.z * sc);
            ctx.line_to(x, y);
        }
        ctx.close_path();
    }
    ctx.fill();

    const MARKS: [[f64; 5]; 6] = [
        [0.29, 0.57, 0.36, 1.25, 1.25],
        [0.55, 0.63, 0.79, 1.14, 1.18],
        [0.88, 0.18, 1.55, -0.05, 1.08],
        [1.04, -0.06, 1.53, -0.29, 0.85],
        [2.45, 0.14, 2.68, 1.26, 1.55],
        [2.96, 0.06, 3.03, 1.37, 1.65],
    ];
    ctx.set_fill_style(pal.stripe);
    ctx.begin_path();
    for side in [-1.0f64, 1.0f64] {
        for &[a, b, c, e, w] in &MARKS {
            let m = sphere(side * (a + c) * 0.5, (b + e) * 0.5);
            let vis = smooth(dot(m, head.q), 0.0, 0.42);
            if vis <= 0.0 {
                continue;
            }
            let p = sphere(side * a, b);
            let r = sphere(side * c, e);
            let (x0, y0) = head.at(p.x, p.y, p.z);
            let (x1, y1) = head.at(m.x, m.y, m.z);
            let (x2, y2) = head.at(r.x, r.y, r.z);
            let width = w * vis / (x2 - x0).hypot(y2 - y0).max(0.1);
            let dx = (y2 - y0) * width;
            let dy = (x0 - x2) * width;
            ctx.move_to(x0, y0);
            ctx.quadratic_curve_to(x1 + 2.0 * dx, y1 + 2.0 * dy, x2, y2);
            ctx.quadratic_curve_to(x1 - 2.0 * dx, y1 - 2.0 * dy, x0, y0);
            ctx.close_path();
        }
    }
    ctx.fill();
}

fn draw_calico_head(ctx: &mut Canvas2D, head: &EllipsoidFrame, col_white: Rgba, col_orange: Rgba, col_black: Rgba) {
    const SLICES: usize = 48;
    const ROWS: usize = 10;
    let sphere = |lon: f64, lat: f64| -> Vec3 {
        v3(lon.sin() * lat.cos(), lat.sin(), lon.cos() * lat.cos())
    };
    static CAP: OnceLock<Vec<[Vec3; ROWS + 1]>> = OnceLock::new();
    let cap = CAP.get_or_init(|| {
        let mut mesh = vec![[Vec3::default(); ROWS + 1]; SLICES + 1];
        for (i, row) in mesh.iter_mut().enumerate() {
            let lon = TAU * i as f64 / SLICES as f64 - PI;
            let a = lon.abs();
            let edge = 0.33 + 0.68 * (-a * a / (0.58 * 0.58)).exp() - 0.42 * smooth(a, 1.85, 2.75) + 0.025 * (2.0 * lon).sin();
            for (j, cell) in row.iter_mut().enumerate() {
                *cell = sphere(lon, mix(edge, PI * 0.5, j as f64 / ROWS as f64));
            }
        }
        mesh
    });

    fill_ellipsoid_outline(ctx, head, col_white, 36);
    let project_cap_vert = |v: Vec3, sc: f64| -> (f64, f64) {
        let d = dot(v, head.q);
        let p = if d < 0.0 { nrm(add(v, head.q, -d), v) } else { v };
        head.at(p.x * sc, p.y * sc, p.z * sc)
    };
    let paint_half = |ctx: &mut Canvas2D, col: Rgba, black_half: bool| {
        ctx.set_fill_style(col);
        ctx.begin_path();
        for i in 0..SLICES {
            let is_black_slice = i < SLICES / 2;
            if black_half {
                if !is_black_slice { continue; }
            } else if is_black_slice && i != 0 && i != SLICES / 2 - 1 {
                continue;
            }
            let mut first = ROWS;
            let mut last = 0;
            for j in 0..ROWS {
                let d_max = dot(cap[i][j], head.q)
                    .max(dot(cap[i + 1][j], head.q))
                    .max(dot(cap[i][j + 1], head.q).max(dot(cap[i + 1][j + 1], head.q)));
                if d_max <= 0.0 {
                    continue;
                }
                first = first.min(j);
                last = j + 1;
            }
            if first >= last {
                continue;
            }
            for j in first..=last {
                let sc = if j > 0 { 1.02 } else { 1.0 };
                let (x, y) = project_cap_vert(cap[i][j], sc);
                if j == first { ctx.move_to(x, y); } else { ctx.line_to(x, y); }
            }
            for j in (first..=last).rev() {
                let sc = if j > 0 { 1.02 } else { 1.0 };
                let (x, y) = project_cap_vert(cap[i + 1][j], sc);
                ctx.line_to(x, y);
            }
            ctx.close_path();
        }
        ctx.fill();
    };
    paint_half(ctx, col_orange, false);
    paint_half(ctx, col_black, true);
}

#[derive(Clone, Copy)]
struct DecalPt {
    u: f64,
    v: f64,
    f: f64,
    ok: bool,
}

struct DecalProjector<'a> {
    ell: &'a EllData,
    solved: &'a SolvedRig,
    h: f64,
    p: f64,
    t: f64,
    f_bias: f64,
    ia: Vec3,
    w: Vec3,
}

impl<'a> DecalProjector<'a> {
    fn eval(&self, b: f64, qa: f64) -> DecalPt {
        let mut i = self.h + self.ia.x * b + self.w.x * qa;
        let mut big_i = self.p + self.ia.y * b + self.w.y * qa;
        let mut e = self.t + self.ia.z * b + self.w.z * qa;
        let s = 1.0 / ((i / SKULL[0]).powi(2) + (big_i / SKULL[1]).powi(2) + (e / SKULL[2]).powi(2)).sqrt();
        i *= s;
        big_i *= s;
        e *= s;
        let u = i / (SKULL[0] * SKULL[0]);
        let m = big_i / (SKULL[1] * SKULL[1]);
        let d = e / (SKULL[2] * SKULL[2]);
        let u_len = (u * u + m * m + d * d).sqrt();
        let k = self.solved.hx.y * u + self.solved.hy.y * m + self.solved.hz.y * d;
        let f = self.solved.hx.z * u + self.solved.hy.z * m + self.solved.hz.z * d;
        let v = self.solved.hp(i, big_i, e);
        let ba = (k * SE + f * CE) / u_len / HEAD_SCALE;
        let ua = v.x;
        let aa = v.z * SE - v.y * CE;
        let n = v.z * CE + v.y * SE;
        DecalPt {
            u: ua,
            v: aa,
            f: ba,
            ok: ba > 0.06 && self.ell.depth_at(ua, aa, 1 << PART_SKULL) < n + self.f_bias,
        }
    }
}

fn stroke_decal(ctx: &mut Canvas2D, q: &[DecalPt], closed: bool, f: f64, min_w: f64) {
    let g = q.len();
    let mut x = 0.0;
    let mut a = 0usize;
    for e in q {
        if e.ok {
            x += e.f;
            a += 1;
        }
    }
    if a < 2 {
        return;
    }
    ctx.set_line_width(min_w.max(f * (0.45 + 0.55 * clamp(x / a as f64 * 1.15, 0.0, 1.0))));
    ctx.begin_path();
    if closed && a == g {
        for (idx, pt) in q.iter().enumerate() {
            if idx == 0 { ctx.move_to(pt.u, pt.v); } else { ctx.line_to(pt.u, pt.v); }
        }
        ctx.close_path();
    } else {
        let mut e = 0usize;
        if closed {
            while e < g && q[e].ok {
                e += 1;
            }
        }
        let mut pen = false;
        for c in 0..g {
            let h = q[(e + c) % g];
            if h.ok {
                if pen { ctx.line_to(h.u, h.v); } else { ctx.move_to(h.u, h.v); }
                pen = true;
            } else {
                pen = false;
            }
        }
    }
    ctx.stroke();
}

fn draw_sticker<F: FnMut(&mut Canvas2D)>(ctx: &mut Canvas2D, mut path_fn: F, has_fill: bool, fill_col: Rgba, has_stroke: bool, stroke_col: Rgba, stroke_w: f64) {
    ctx.set_stroke_style(COL_STICKER);
    ctx.set_line_width((if has_stroke { stroke_w } else { 0.0 }) + 2.6);
    path_fn(ctx);
    ctx.stroke();
    if has_fill {
        ctx.set_fill_style(fill_col);
        path_fn(ctx);
        ctx.fill();
    }
    if has_stroke {
        ctx.set_stroke_style(stroke_col);
        ctx.set_line_width(stroke_w);
        path_fn(ctx);
        ctx.stroke();
    }
}

fn draw_ink_line<W: Fn(f64) -> f64>(ctx: &mut Canvas2D, q: &[(f64, f64)], width_fn: W) {
    let f = q.len();
    if f < 2 {
        return;
    }
    let mut left = Vec::with_capacity(f);
    let mut right = Vec::with_capacity(f);
    for a in 0..f {
        let e = q[a.saturating_sub(1)];
        let nxt = q[(a + 1).min(f - 1)];
        let mut c = (nxt.0 - e.0).hypot(nxt.1 - e.1);
        if c < 1e-9 { c = 1.0; }
        let h = width_fn(a as f64 / (f - 1) as f64) * 0.5;
        let p = -(nxt.1 - e.1) / c * h;
        let t = (nxt.0 - e.0) / c * h;
        left.push((q[a].0 + p, q[a].1 + t));
        right.push((q[a].0 - p, q[a].1 - t));
    }
    ctx.begin_path();
    for (i, pt) in left.iter().enumerate() {
        if i == 0 { ctx.move_to(pt.0, pt.1); } else { ctx.line_to(pt.0, pt.1); }
    }
    for pt in right.iter().rev() {
        ctx.line_to(pt.0, pt.1);
    }
    ctx.close_path();
    ctx.fill();
    ctx.begin_path();
    ctx.arc(q[0].0, q[0].1, width_fn(0.0) * 0.5, 0.0, TAU);
    ctx.fill();
    ctx.begin_path();
    ctx.arc(q[f - 1].0, q[f - 1].1, width_fn(1.0) * 0.5, 0.0, TAU);
    ctx.fill();
}

fn draw_meow_bubble(ctx: &mut Canvas2D, rig: &SolvedRig, fx: &crate::core::cat_pose::Fx, has_view: bool, view: Option<&[f64; 4]>, base_alpha: f64) {
    struct Letter {
        ch: char,
        w: f64,
        strokes: Vec<Vec<(f64, f64)>>,
    }
    static LETTERS: OnceLock<Vec<Letter>> = OnceLock::new();
    let letters = LETTERS.get_or_init(|| vec![
        Letter { ch: 'M', w: 10.6, strokes: vec![vec![(0.2, 10.3), (0.9, 0.1), (4.7, 6.6), (8.5, -0.3), (9.5, 10.0)]] },
        Letter { ch: 'E', w: 6.6, strokes: vec![vec![(6.3, 0.2), (0.5, 0.0), (0.0, 9.8), (6.6, 10.1)], vec![(-0.3, 5.1), (5.3, 4.6)]] },
        Letter { ch: 'O', w: 9.4, strokes: vec![vec![(5.4, -0.2), (1.5, 0.9), (-0.1, 5.2), (1.8, 9.4), (5.2, 10.1), (8.8, 8.0), (9.3, 4.0), (7.3, 0.6), (4.0, 0.1)]] },
        Letter { ch: 'W', w: 12.0, strokes: vec![vec![(0.0, -0.2), (2.8, 10.1), (6.0, 2.6), (8.9, 9.8), (12.1, -0.6)]] },
        Letter { ch: '!', w: 1.2, strokes: vec![vec![(0.9, -0.9), (0.4, 6.3)], vec![(0.1, 9.7), (0.4, 10.0)]] },
    ]);
    const TILTS: [[f64; 2]; 5] = [[-7.0, 0.7], [4.0, -0.8], [-3.0, 0.5], [6.0, -0.3], [9.0, -0.9]];

    let g = clamp(fx.loud, 0.0, 1.0);
    let x_amt = clamp(fx.meow, 0.0, 1.0);
    let word_len = if g > 0.5 { 5 } else { 4 };
    let e = 3.1;
    let a = fx.boil * 31.0;
    let c = mix(0.72, 1.0, g) * mix(0.35, 1.0, x_amt);

    let mut h = -e;
    for l in &letters[..word_len] {
        h += l.w + e;
    }
    let p = (h * 0.5 + 10.5) * c;
    let t = 13.6 * c;
    let r = project(rig.head);
    let ia = clamp(rig.hz.x / HEAD_SCALE * 1.5, -1.0, 1.0);
    let mut w = r.x + ia * 24.0;
    let mut b = r.y - 53.5 - 4.0 * g;
    if has_view && let Some(v) = view {
        w = clamp(w, v[0] + p + 5.0, v[2] - p - 5.0);
        b = clamp(b, v[1] + t + 4.5, v[3]);
    }

    let blob_pt = |d: f64, u: f64, k: f64, f: f64, v: f64, ba: f64, ua: f64| -> (f64, f64) {
        let (n, aa) = v.sin_cos();
        let o = 1.0 + ua * ((2.0 * v + ba).sin() * 0.5 + (3.0 * v + ba * 1.7).sin() * 0.35 + (5.0 * v + ba * 2.3).sin() * 0.18);
        let h_pow = if k > 9.0 * c { 0.86 } else { 1.0 };
        let sx = (if aa >= 0.0 { 1.0 } else { -1.0 }) * aa.abs().powf(h_pow);
        let sy = (if n >= 0.0 { 1.0 } else { -1.0 }) * n.abs().powf(h_pow);
        (d + sx * k * o, u + sy * f * o)
    };
    let draw_bubble_shape = |ctx: &mut Canvas2D, d: f64, u: f64, k: f64, f: f64, v: f64, ba: f64, ua: f64, aa: f64| {
        let o_cnt = if k > 9.0 * c { 64 } else { 24 };
        let h0 = -2.2;
        ctx.set_fill_style(Rgba::from_hex(0xFFFFFF, 255));
        ctx.begin_path();
        for ma in 0..o_cnt {
            let pt = blob_pt(d, u, k, f, h0 + ma as f64 / o_cnt as f64 * TAU, v, ba);
            if ma == 0 { ctx.move_to(pt.0, pt.1); } else { ctx.line_to(pt.0, pt.1); }
        }
        ctx.close_path();
        ctx.fill();
        let mut ring = Vec::with_capacity(o_cnt + 1);
        for ma in 0..=o_cnt {
            let x = ma as f64 / o_cnt as f64;
            let ga = h0 + x * (TAU + ua);
            let ta = blob_pt(d, u, k, f, ga, v, ba);
            let na = 1.0 + ba * 1.5 * (smooth(x, 0.8, 1.0) - smooth(1.0 - x, 0.86, 1.0) * 0.5);
            ring.push((d + (ta.0 - d) * na, u + (ta.1 - u) * na));
        }
        if k < 9.0 * c {
            ctx.set_stroke_style(Rgba::from_hex(0xFFFFFF, 255));
            ctx.set_line_width(aa + 3.0 * c);
            ctx.stroke();
        }
        ctx.set_fill_style(COL_INK);
        draw_ink_line(ctx, &ring, |ma| {
            aa * (0.8 + 0.3 * (ma * 9.0 + v).sin() * (ma * 4.0 + 1.0).sin())
                * (0.45 + 0.55 * smooth(ma.min(1.0 - ma), 0.0, 0.09))
        });
    };

    ctx.set_global_alpha(base_alpha * smooth(x_amt, 0.05, 0.4));
    let big_i = r.x + ia * 5.0;
    let big_e = w + clamp((big_i - w) * 0.55, -p * 0.62, p * 0.62);
    let big_s = t * (1.0 - ((big_e - w) / p).powi(2)).max(0.0).sqrt() + 1.2 * c;
    let big_u = clamp(big_i - big_e, -8.0, 8.0) * c;
    draw_bubble_shape(ctx, big_e + big_u * 0.35, b + big_s + 4.6 * c, 3.9 * c, 3.0 * c, 1.3 + a, 0.1, 0.4, 1.7 * c);
    draw_bubble_shape(ctx, big_e + big_u, b + big_s + 11.2 * c, 2.2 * c, 1.8 * c, 4.1 + a, 0.1, 0.4, 1.4 * c);
    draw_bubble_shape(ctx, w, b, p, t, 0.6 + a * 0.4, 0.045, 0.3, 3.0 * c);

    ctx.set_stroke_style(COL_INK);
    let mut m = w - h * 0.5 * c;
    for (u, l) in letters[..word_len].iter().enumerate() {
        let ba = (TILTS[u][0] + 1.6 * hash_noise(u as f64 + a)) * DEG;
        let (aa, ua) = ba.sin_cos();
        for (o_idx, n) in l.strokes.iter().enumerate() {
            let mut h_pts = Vec::with_capacity(n.len());
            for (x_idx, pt) in n.iter().enumerate() {
                let ga = u as f64 * 40.0 + o_idx as f64 * 9.0 + x_idx as f64 + a;
                let ta = (pt.0 - l.w * 0.5 + hash_noise(ga) * 0.32) * c;
                let na = (pt.1 - 5.0 + hash_noise(ga + 0.5) * 0.32) * c;
                h_pts.push((m + l.w * 0.5 * c + ta * ua - na * aa, b + TILTS[u][1] * c + ta * aa + na * ua));
            }
            ctx.set_line_width((2.45 + 0.35 * hash_noise(u as f64 * 3.0 + o_idx as f64)) * c);
            ctx.begin_path();
            ctx.move_to(h_pts[0].0, h_pts[0].1);
            for a_i in 1..h_pts.len() {
                let ma = h_pts[a_i - 1];
                let x = h_pts[a_i];
                if l.ch == 'O' {
                    if a_i + 1 < h_pts.len() {
                        ctx.quadratic_curve_to(x.0, x.1, 0.5 * (x.0 + h_pts[a_i + 1].0), 0.5 * (x.1 + h_pts[a_i + 1].1));
                    } else {
                        ctx.line_to(x.0, x.1);
                    }
                } else {
                    let ga = 0.045 * hash_noise(u as f64 * 7.0 + o_idx as f64 * 3.0 + a_i as f64);
                    ctx.quadratic_curve_to(
                        0.5 * (ma.0 + x.0) - (x.1 - ma.1) * ga,
                        0.5 * (ma.1 + x.1) + (x.0 - ma.0) * ga,
                        x.0,
                        x.1,
                    );
                }
            }
            ctx.stroke();
        }
        m += (l.w + e) * c;
    }
}

/// Pure safe Rust metaball SDF cat renderer with marching squares, 4 coats, face decals,
/// 3D pink paw pads, rim highlights, FX, and clipboard note. Zero unsafe, zero GPU/VRAM.
pub struct CatRig {
    ell: EllData,
    grid: SdfGrid,
    ms: MsBuf,
    rim_t: Vec<f32>,
    rim_r: Vec<f32>,
    rim_i: Vec<f32>,
    rim_tmp: Vec<f32>,
}

impl Default for CatRig {
    fn default() -> Self {
        Self::new()
    }
}

impl CatRig {
    pub fn new() -> Self {
        Self {
            ell: EllData::new(),
            grid: SdfGrid::default(),
            ms: MsBuf::default(),
            rim_t: Vec::new(),
            rim_r: Vec::new(),
            rim_i: Vec::new(),
            rim_tmp: Vec::new(),
        }
    }

    pub fn draw(&mut self, ctx: &mut Canvas2D, q: &CatPose, opts: &DrawOpts) {
        let pal = match opts.coat {
            CatCoat::Orange => &ORANGE_PAL,
            CatCoat::Calico => &CALICO_PAL,
            CatCoat::Jianzhou => &JIANZHOU_PAL,
            CatCoat::Black => &BLACK_PAL,
        };
        let j = opts.scale;
        let g = j * ctx.get_transform_scale().max(1.0);
        let hi = g > 3.0;
        let ang_step = if hi { 1 } else { 2 };

        let mut rig = solve_pose(q, opts.coat);
        self.ell.build_ellipsoids(&mut rig, q, false);

        ctx.save();
        ctx.translate(opts.x, opts.y);
        ctx.scale(j, j);

        if opts.shadow {
            self.draw_shadow(ctx, q, hi);
        }
        if opts.fx {
            Self::draw_fx(ctx, q, &rig, -1, false, None);
        }

        if hi {
            self.ell.build_ellipsoids(&mut rig, q, true);
        }
        self.ell.precompute_support(ang_step);
        self.build_sdf(g, ang_step, &rig, q);

        if opts.outline {
            ctx.set_fill_style(COL_STICKER);
            self.ms.marching_squares(&self.grid.x_a, self.grid.fa, self.grid.pa, self.grid.mq, self.grid.qv, self.grid.uq, OUTLINE_ISO, 6, None);
            self.ms.trace_contours(ctx);
            ctx.fill();
        }

        ctx.set_fill_style(pal.fur);
        self.ms.marching_squares(&self.grid.x_a, self.grid.fa, self.grid.pa, self.grid.mq, self.grid.qv, self.grid.uq, 0.0, 1, None);
        self.ms.trace_contours(ctx);
        ctx.fill();

        if pal.has_stripe {
            ctx.save();
            ctx.clip();
            self.draw_stripes(ctx, &rig, q, pal, hi);
            ctx.restore();
        } else if opts.coat == CatCoat::Calico || opts.coat == CatCoat::Jianzhou {
            ctx.save();
            ctx.clip();
            self.draw_patched_coat(ctx, &rig, pal, hi);
            ctx.restore();
        }

        self.draw_face(ctx, &rig, q, pal, g, hi);
        if opts.show_paw_pads {
            self.draw_paw_pads(ctx, &rig, q, pal);
        }
        if opts.rim {
            self.draw_rim(ctx, g, &rig, pal);
        }
        if opts.clip_note_alpha > 0.01 {
            Self::draw_clip_note(ctx, &rig, q, opts.clip_note_alpha, opts.clip_note_toss);
        }

        if opts.fx {
            let local_view = if opts.has_view {
                Some([
                    (opts.view[0] - opts.x) / j,
                    (opts.view[1] - opts.y) / j,
                    (opts.view[2] - opts.x) / j,
                    (opts.view[3] - opts.y) / j,
                ])
            } else {
                None
            };
            Self::draw_fx(ctx, q, &rig, 1, opts.has_view, local_view.as_ref());
        }

        ctx.restore();
    }

    fn draw_shadow(&mut self, ctx: &mut Canvas2D, q: &CatPose, hi: bool) {
        let f = clamp(q.shadow.alpha, 0.0, 1.0) * 0.16;
        if f <= 0.002 {
            return;
        }
        let j = q.shadow.scale;
        let g = if hi { 11usize } else { 8usize };
        let (x, a_z) = (q.root.x, q.root.z);
        const STEP: usize = 4;

        ctx.save();
        ctx.transform(1.0, 0.0, 0.0, SE, 0.0, 0.0);
        for a in 0..self.ell.count {
            let c = a * L_ANG;
            let h = x + (self.ell.sh_x[a] - x) * j;
            let p = a_z + (self.ell.sh_z[a] - a_z) * j;
            let (t, r, ia) = (self.ell.sh_xx[a] * j * j, self.ell.sh_xz[a] * j * j, self.ell.sh_zz[a] * j * j);
            let mut w = 0;
            while w < L_ANG {
                let (b, qa) = (self.ell.cos_tbl[w], self.ell.sin_tbl[w]);
                let i = t * b + r * qa;
                let big_i = r * b + ia * qa;
                let e = (i * b + big_i * qa).sqrt();
                self.ell.sup_x[c + w] = h + i / e;
                self.ell.sup_y[c + w] = p + big_i / e;
                self.ell.sup_d[c + w] = h * b + p * qa + e;
                self.ell.sh_cap[c + w] = e * 0.95;
                w += STEP;
            }
        }
        let layer_alpha = 1.0 - (1.0 - f).powf(1.0 / g as f64);
        ctx.set_fill_style(Rgba::from_float_alpha(0, 0, 0, layer_alpha));
        for a in 0..g {
            let c = mix(-4.5, 4.5, a as f64 / (g - 1) as f64);
            ctx.begin_path();
            for h in &self.ell.parts {
                let p = if h.part >= PART_EARL && h.b > h.a {
                    h.b - h.a
                } else if h.a == h.b || h.part != PART_TAIL {
                    1
                } else {
                    2
                };
                let t = h.b.max(h.a + 1);
                let mut r = h.a;
                while r < t {
                    let ia = (r + p).min(h.b);
                    let w = r * L_ANG;
                    let b = ia * L_ANG;
                    let qa = c * (0.55 + self.ell.py3[r].max(0.0) / 38.0);
                    let i = c * (0.55 + self.ell.py3[ia].max(0.0) / 38.0);
                    if qa < -self.ell.sh_min_r[r] && i < -self.ell.sh_min_r[ia] {
                        r += p;
                        continue;
                    }
                    let mut big_i = 0;
                    while big_i < L_ANG {
                        let (e, s) = (self.ell.cos_tbl[big_i], self.ell.sin_tbl[big_i]);
                        let (u, m) = (self.ell.sup_d[w + big_i], self.ell.sup_d[b + big_i]);
                        let d = qa.max(-self.ell.sh_cap[w + big_i]);
                        let u2 = i.max(-self.ell.sh_cap[b + big_i]);
                        let k = u + d >= m + u2;
                        let f_idx = (if k { w } else { b }) + big_i;
                        let v = if k { d } else { u2 };
                        let (px, py) = (self.ell.sup_x[f_idx] + e * v, self.ell.sup_y[f_idx] + s * v);
                        if big_i == 0 { ctx.move_to(px, py); } else { ctx.line_to(px, py); }
                        big_i += STEP;
                    }
                    ctx.close_path();
                    r += p;
                }
            }
            ctx.fill();
        }
        ctx.restore();
    }

    fn ensure_sdf_grid(&mut self, scale: f64) {
        let (mut min_x, mut min_y, mut max_x, mut max_y) = (1e9f64, 1e9f64, -1e9f64, -1e9f64);
        for i in 0..self.ell.count {
            let rx = self.ell.c_xx[i].sqrt();
            let ry = self.ell.c_yy[i].sqrt();
            min_x = min_x.min(self.ell.ex[i] - rx);
            max_x = max_x.max(self.ell.ex[i] + rx);
            min_y = min_y.min(self.ell.ey[i] - ry);
            max_y = max_y.max(self.ell.ey[i] + ry);
        }
        self.grid.uq = if scale > 3.0 { 0.55 } else { clamp(3.2 / scale, 1.0, 1.25) };
        self.grid.mq = ((min_x - SDF_PAD) / self.grid.uq).floor() * self.grid.uq;
        self.grid.qv = ((min_y - SDF_PAD) / self.grid.uq).floor() * self.grid.uq;
        self.grid.fa = (((max_x + SDF_PAD - self.grid.mq) / self.grid.uq).ceil() as usize) + 1;
        self.grid.pa = (((max_y + SDF_PAD - self.grid.qv) / self.grid.uq).ceil() as usize) + 1;
        let g = self.grid.fa * self.grid.pa;
        if g > self.grid.cap {
            self.grid.cap = (g as f64 * 1.3).ceil() as usize;
            for buf in &mut self.grid.part_sdf {
                buf.resize(self.grid.cap, SDF_INF);
            }
            self.grid.x_a.resize(self.grid.cap, SDF_INF);
            self.grid.e_a.resize(self.grid.cap, SDF_INF);
            self.grid.y_a.resize(self.grid.cap, SDF_INF);
            self.ms.next.resize(self.grid.cap * 2, -1);
        }
    }

    fn build_sdf(&mut self, scale: f64, ang_step: usize, rig: &SolvedRig, f_pose: &CatPose) {
        self.ensure_sdf_grid(scale);
        let j = self.grid.fa * self.grid.pa;
        let fa = self.grid.fa;
        let pa = self.grid.pa;
        let mq = self.grid.mq;
        let qv = self.grid.qv;
        let uq = self.grid.uq;
        let mut seen = [false; 9];

        for i in &self.ell.parts {
            if !seen[i.part] {
                seen[i.part] = true;
                self.grid.part_sdf[i.part][..j].fill(SDF_INF);
            }
            let e = i.b.max(i.a + 1);
            let s = i.rim == 1 && i.part != PART_TAIL;
            let dst = &mut self.grid.part_sdf[i.part];
            for u in i.a..e {
                self.ell.stamp_capsule_sdf(dst, fa, pa, mq, qv, uq, u, (u + 1).min(i.b), ang_step, if s && u == e - 1 { 2.5 } else { 0.0 }, 0.0);
            }
        }

        let x_floor = f_pose.root.y;
        let a_up = rig.up;
        let e = (1.0 - smooth(rig.pelvis.y - x_floor, 17.0, 24.0)) * (1.0 - smooth(f_pose.root.roll.abs(), 0.2, 0.6));
        if e > 0.02 {
            let mut legs = [(0usize, 0.0f64); 4];
            let mut cnt = 0usize;
            for i in &self.ell.parts {
                if i.rim == 1 && i.part != PART_TAIL && cnt < 4 {
                    legs[cnt] = (i.b, (self.ell.py3[i.b] - x_floor - 5.0).max(0.0));
                    cnt += 1;
                }
            }
            let body_dst = &mut self.grid.part_sdf[PART_BODY];
            for i in 0..cnt {
                for j_i in (i + 1)..cnt {
                    self.ell.stamp_capsule_sdf(
                        body_dst, fa, pa, mq, qv, uq,
                        legs[i].0, legs[j_i].0, ang_step, 0.0,
                        14.0 * (1.0 - e) + 1.2 * legs[i].1.max(legs[j_i].1),
                    );
                }
                if i < 2 && a_up > 0.05 {
                    self.ell.stamp_capsule_sdf(
                        body_dst, fa, pa, mq, qv, uq,
                        rig.chest_at, legs[i].0, ang_step, 0.0,
                        14.0 * (1.0 - e * a_up) + 1.2 * legs[i].1,
                    );
                }
            }
        }

        let a_blend = (0.5 + 4.5 * (1.0 - e)) as f32;
        let blur_steps = |r: f64| (2.0 * r * r / (uq * uq)).round() as i32;

        for i in 1..=4 {
            if seen[i] {
                let rbox = self.ell.part_box(&self.grid, i);
                blur_sdf(&mut self.grid.part_sdf[i], &mut self.grid.y_a, fa, pa, blur_steps(1.1), Some(rbox));
            }
        }
        {
            let c = &self.grid.part_sdf[PART_BODY];
            let l1 = &self.grid.part_sdf[1];
            let l2 = &self.grid.part_sdf[2];
            let l3 = &self.grid.part_sdf[3];
            let l4 = &self.grid.part_sdf[4];
            let t = &self.grid.part_sdf[PART_SKULL];
            let r = &self.grid.part_sdf[PART_EARL];
            let ia = &self.grid.part_sdf[PART_EARR];
            for i in 0..j {
                let bi = c[i];
                let mut ev = smin_f(bi, t[i], 4.0);
                ev = ev.min(smin_f(bi, l1[i], a_blend));
                ev = ev.min(smin_f(bi, l2[i], a_blend));
                ev = ev.min(smin_f(bi, l3[i], a_blend));
                ev = ev.min(smin_f(bi, l4[i], a_blend));
                self.grid.x_a[i] = ev.min(smin_f(t[i], r[i].min(ia[i]), EAR_MELT as f32));
            }
        }
        self.grid.e_a[..j].copy_from_slice(&self.grid.x_a[..j]);
        blur_sdf(&mut self.grid.x_a, &mut self.grid.y_a, fa, pa, blur_steps(1.7), None);

        let b_tip = project(rig.ear_l_tip);
        let qa_tip = project(rig.ear_r_tip);
        let tail_sdf = &self.grid.part_sdf[PART_TAIL];
        let mut idx = 0usize;
        for row in 0..pa {
            let u = qv + row as f64 * uq;
            for col in 0..fa {
                let s = mq + col as f64 * uq;
                let m = (s - b_tip.x).powi(2) + (u - b_tip.y).powi(2);
                let d = (s - qa_tip.x).powi(2) + (u - qa_tip.y).powi(2);
                let u_d = m.min(d);
                if u_d < 144.0 {
                    self.grid.x_a[idx] = mix(self.grid.e_a[idx] as f64, self.grid.x_a[idx] as f64, smooth(u_d.sqrt(), 4.0, 12.0)) as f32;
                }
                self.grid.x_a[idx] = smin_f(self.grid.x_a[idx], tail_sdf[idx], 5.0);
                idx += 1;
            }
        }
        blur_sdf(&mut self.grid.x_a, &mut self.grid.y_a, fa, pa, 1, None);
    }

    fn draw_rim(&mut self, ctx: &mut Canvas2D, q: f64, rig: &SolvedRig, pal: &CoatPalette) {
        let f = (1.0 / q).max(0.85);
        ctx.set_fill_style(pal.rim);
        ctx.begin_path();

        for part_idx in 0..self.ell.parts.len() {
            let j = self.ell.parts[part_idx];
            if j.rim == 0 {
                continue;
            }
            let g = j.rim;
            let x = 1u32 << j.part;
            let a = match g {
                1 => x,
                2 => x | (1 << PART_EARL) | (1 << PART_EARR),
                _ => x | (1 << PART_SKULL),
            };
            let e = if g == 3 { 5.0 } else if g == 2 { 0.8 } else { 0.6 };
            let a_max = if g == 3 { 14.0 } else if g == 2 { 5.0 } else { 3.6 };
            let has_ear_tip = g == 3;
            let c_tip = if has_ear_tip {
                project(if j.part == PART_EARL { rig.ear_l_tip } else { rig.ear_r_tip })
            } else {
                Proj2::default()
            };

            let rbox = self.ell.part_box(&self.grid, j.part);
            self.ms.marching_squares(
                &self.grid.part_sdf[j.part], self.grid.fa, self.grid.pa,
                self.grid.mq, self.grid.qv, self.grid.uq, 0.0, 3, Some(rbox),
            );
            for ci in 0..self.ms.contour_count {
                let h = &self.ms.contours[ci];
                let p = h.len() / 2;
                self.rim_t.clear();
                self.rim_t.resize(p, 0.0);
                self.rim_r.clear();
                self.rim_r.resize(p, 0.0);
                self.rim_i.clear();
                self.rim_i.resize(p, 0.0);
                let mut any = false;
                for i in 0..p {
                    let e_i = (i + p - 2) % p;
                    let s_i = (i + 2) % p;
                    let u_d = h[s_i * 2] - h[e_i * 2];
                    let m_d = h[s_i * 2 + 1] - h[e_i * 2 + 1];
                    let mut d = u_d.hypot(m_d);
                    if d < 1e-9 { d = 1.0; }
                    self.rim_r[i] = (m_d / d) as f32;
                    self.rim_i[i] = (-u_d / d) as f32;
                    let u = h[i * 2];
                    let k = h[i * 2 + 1];
                    let mut f_d = 0.0;
                    let mut v_w = 0.0;
                    for aa in j.a..=j.b {
                        let n_dx = u - self.ell.ex[aa];
                        let o_dy = k - self.ell.ey[aa];
                        let hv = (n_dx * n_dx + o_dy * o_dy).sqrt() - self.ell.r_avg[aa];
                        if hv > 12.0 { continue; }
                        let aa_w = if hv > 0.0 { (-hv / 1.5).exp() } else { 1.0 };
                        f_d += aa_w * (self.ell.ez[aa] + self.ell.dz_x[aa] * n_dx + self.ell.dz_y[aa] * o_dy);
                        v_w += aa_w;
                    }
                    if v_w < 1e-9 { continue; }
                    f_d /= v_w;
                    let ba = self.ell.depth_at(u + self.rim_r[i] as f64 * 0.6, k + self.rim_i[i] as f64 * 0.6, a);
                    let gy = (((k - self.grid.qv) / self.grid.uq).round() as i32).clamp(0, self.grid.pa as i32 - 1) as usize;
                    let gx = (((u - self.grid.mq) / self.grid.uq).round() as i32).clamp(0, self.grid.fa as i32 - 1) as usize;
                    let ua = -self.grid.x_a[gy * self.grid.fa + gx] as f64;
                    if ba > -1e8 && ba < f_d + 0.4 {
                        let ear_fade = if has_ear_tip {
                            1.0 - smooth((u - c_tip.x).hypot(k - c_tip.y), 7.0, 15.0)
                        } else {
                            1.0
                        };
                        let val = smooth(f_d - ba, e, a_max) * smooth(ua, 0.8, 2.6) * ear_fade;
                        self.rim_t[i] = val as f32;
                        if val > 0.0 { any = true; }
                    }
                }
                if !any { continue; }
                let b = ((2.6 / self.grid.uq).round() as i32).max(1);
                let mut morph = |take_max: bool| {
                    self.rim_tmp.resize(p, 0.0);
                    for s in 0..p {
                        let mut u_v = self.rim_t[s];
                        for m in -b..=b {
                            let idx = ((s as i32 + m).rem_euclid(p as i32)) as usize;
                            let val = self.rim_t[idx];
                            u_v = if take_max { u_v.max(val) } else { u_v.min(val) };
                        }
                        self.rim_tmp[s] = u_v;
                    }
                    std::mem::swap(&mut self.rim_t, &mut self.rim_tmp);
                };
                morph(true); morph(false); morph(false); morph(true);
                for _ in 0..2 {
                    self.rim_tmp.resize(p, 0.0);
                    let denom = (2 * b + 1) as f32;
                    for s in 0..p {
                        let mut sum = 0.0f32;
                        for m in -b..=b {
                            let idx = ((s as i32 + m).rem_euclid(p as i32)) as usize;
                            sum += self.rim_t[idx];
                        }
                        self.rim_tmp[s] = sum / denom;
                    }
                    std::mem::swap(&mut self.rim_t, &mut self.rim_tmp);
                }
                let mut i0 = 0usize;
                while i0 < p && self.rim_t[i0] > 0.04 { i0 += 1; }
                if i0 == p { i0 = 0; }
                let mut i_cur = 0usize;
                while i_cur < p {
                    if self.rim_t[(i0 + i_cur) % p] <= 0.04 {
                        i_cur += 1;
                        continue;
                    }
                    let mut e_end = i_cur;
                    let mut s_len = 0.0f64;
                    let mut u_max = 0.0f64;
                    while e_end < p && self.rim_t[(i0 + e_end) % p] > 0.04 {
                        let m = (i0 + e_end) % p;
                        let d = (m + 1) % p;
                        s_len += (h[d * 2] - h[m * 2]).hypot(h[d * 2 + 1] - h[m * 2 + 1]);
                        u_max = u_max.max(self.rim_t[m] as f64);
                        e_end += 1;
                    }
                    if s_len > 9.0 && u_max > 0.45 {
                        for m in i_cur..e_end {
                            let d = (i0 + m) % p;
                            if m == i_cur { ctx.move_to(h[d * 2], h[d * 2 + 1]); } else { ctx.line_to(h[d * 2], h[d * 2 + 1]); }
                        }
                        for m in (i_cur..e_end).rev() {
                            let d = (i0 + m) % p;
                            let u_w = self.rim_t[d] as f64 * f;
                            ctx.line_to(h[d * 2] - self.rim_r[d] as f64 * u_w, h[d * 2 + 1] - self.rim_i[d] as f64 * u_w);
                        }
                        ctx.close_path();
                    }
                    i_cur = e_end;
                }
            }
        }
        ctx.fill();
    }

    fn draw_stripe_band<F: Fn(f64) -> BandPt>(&self, ctx: &mut Canvas2D, sample_fn: F, half_w: f64, steps: i32, depth_bias: f64, taper: bool) {
        Self::draw_stripe_band_ell(&self.ell, ctx, sample_fn, half_w, steps, depth_bias, taper);
    }

    fn draw_stripe_band_ell<F: Fn(f64) -> BandPt>(ell: &EllData, ctx: &mut Canvas2D, sample_fn: F, half_w: f64, steps: i32, depth_bias: f64, taper: bool) {
        #[derive(Clone, Copy)]
        struct Node { k: f64, p: Vec3, t: Vec3, q: Proj2, no: i32 }
        let eval_node = |k: f64| -> Node {
            let s = sample_fn(k);
            let q = project(s.p);
            let no = if s.n.y * SE + s.n.z * CE < -0.12 {
                1
            } else if ell.depth_at(q.x, q.y, 0) > q.depth + depth_bias {
                2
            } else {
                0
            };
            Node { k, p: s.p, t: s.t, q, no }
        };
        let bisect = |p: Node, t: Node| -> (Node, bool) {
            let (mut r, mut ia) = (p, t);
            for _ in 0..4 {
                let b = eval_node(0.5 * (r.k + ia.k));
                if b.no != 0 { ia = b; } else { r = b; }
            }
            (r, ia.no == 2)
        };

        let mut seg: Vec<Node> = Vec::new();
        let mut start_cut = false;
        let flush = |ctx: &mut Canvas2D, seg: &mut Vec<Node>, start_cut: bool, end_cut: bool| {
            let t = seg.len();
            if t < 2 { seg.clear(); return; }
            let mut r = vec![0.0f64; t];
            for qa in 1..t {
                r[qa] = r[qa - 1] + (seg[qa].q.x - seg[qa - 1].q.x).hypot(seg[qa].q.y - seg[qa - 1].q.y);
            }
            let ia = r[t - 1];
            let w = smooth(ia, half_w * 1.4, half_w * 4.0);
            let b = half_w * 4.0;
            if w > 0.05 {
                let mut left_side = Vec::with_capacity(t);
                let mut right_side = Vec::with_capacity(t);
                for s in 0..t {
                    let e = seg[s];
                    let mut u = half_w * w * if taper { (1.0 - e.k * e.k).max(0.0).powf(0.6) } else { 1.0 };
                    if taper && start_cut { u *= (r[s] / b).min(1.0).sqrt(); }
                    if taper && end_cut { u *= ((ia - r[s]) / b).min(1.0).sqrt(); }
                    left_side.push(project(add(e.p, e.t, u)));
                    right_side.push(project(add(e.p, e.t, -u)));
                }
                let trace_side = |ctx: &mut Canvas2D, pts: &[Proj2]| {
                    for s in 1..t {
                        ctx.quadratic_curve_to(pts[s - 1].x, pts[s - 1].y, 0.5 * (pts[s - 1].x + pts[s].x), 0.5 * (pts[s - 1].y + pts[s].y));
                    }
                    ctx.line_to(pts[t - 1].x, pts[t - 1].y);
                };
                ctx.move_to(left_side[0].x, left_side[0].y);
                trace_side(ctx, &left_side);
                right_side.reverse();
                ctx.line_to(right_side[0].x, right_side[0].y);
                trace_side(ctx, &right_side);
                ctx.close_path();
            }
            seg.clear();
        };

        let mut prev: Option<Node> = None;
        for p in 0..=steps {
            let t = eval_node(p as f64 / steps as f64 * 2.0 - 1.0);
            if t.no != 0 {
                if let Some(pr) = prev && pr.no == 0 {
                    let (edge, cut) = bisect(pr, t);
                    if edge.k != pr.k { seg.push(edge); }
                    flush(ctx, &mut seg, start_cut, cut);
                }
            } else {
                if let Some(pr) = prev {
                    if pr.no != 0 {
                        let (edge, cut) = bisect(t, pr);
                        start_cut = cut;
                        if edge.k != t.k { seg.push(edge); }
                    }
                } else {
                    start_cut = false;
                }
                seg.push(t);
            }
            prev = Some(t);
        }
        flush(ctx, &mut seg, start_cut, false);
    }

    fn draw_stripes(&self, ctx: &mut Canvas2D, rig: &SolvedRig, y: &CatPose, pal: &CoatPalette, hi: bool) {
        let x_steps = if hi { 28 } else { 16 };
        ctx.set_fill_style(pal.stripe);
        ctx.begin_path();

        let ring_fn = |m: Vec3, d: Vec3, u: Vec3, k: f64, f: f64| {
            let v = nrm(add(u, d, -dot(u, d)), v3(0.0, 1.0, 0.0));
            let ba = cross(d, v);
            move |ua: f64| -> BandPt {
                let aa = ua * f;
                let (sn, cs) = aa.sin_cos();
                let n = add(v3(v.x * cs, v.y * cs, v.z * cs), ba, sn);
                BandPt { p: add(m, n, k), n, t: d }
            }
        };
        let bez_tan = |m: Vec3, d: Vec3, u: Vec3, k: f64| {
            nrm_z(sub(bez(m, d, u, (k + 0.05).min(1.0)), bez(m, d, u, (k - 0.05).max(0.0))))
        };

        let a = rig.up;
        let c = clamp((28.0 / rig.sl.max(8.0)).powf(0.25), 0.93, 1.13);
        let h = mix(14.8, 19.0, a) * c;
        let p = mix(14.4, 19.0, a) * c;
        let t = mix(14.6, 16.4, a) * c;

        const SPINE_BANDS: [[f64; 3]; 5] = [
            [-0.02, 1.5, 1.9], [0.24, 1.95, 2.1], [0.49, 1.5, 2.1], [0.74, 1.95, 2.1], [0.98, 1.45, 1.9],
        ];
        for &[m, d, u] in &SPINE_BANDS {
            let k = bez(rig.pelvis, rig.mid, rig.chest, m);
            let f = (1.0 - m) * (1.0 - m) * h + 2.0 * m * (1.0 - m) * p + m * m * t;
            self.draw_stripe_band(ctx, ring_fn(k, bez_tan(rig.pelvis, rig.mid, rig.chest, clamp(m, 0.0, 1.0)), rig.back, f, d), u, x_steps, 4.0, true);
        }

        for d in &rig.legs {
            let u = lerp_v(d.hip, if d.front { rig.chest } else { rig.pelvis }, 0.22);
            let k = rig.f.dir(v3(d.side, 0.0, 0.35));
            let f = v3(
                d.knee.x * 1.7 - (d.hip.x + d.paw.x) * 0.35,
                d.knee.y * 1.7 - (d.hip.y + d.paw.y) * 0.35,
                d.knee.z * 1.7 - (d.hip.z + d.paw.z) * 0.35,
            );
            let v = if d.front { 7.4 } else { mix(8.6, 12.0, a) };
            let ba = if d.front { 6.4 } else { mix(7.2, 9.5, a) };
            for ua in [0.56, 0.86] {
                let rad = (1.0 - ua) * (1.0 - ua) * v + 2.0 * ua * (1.0 - ua) * ba + ua * ua * 5.1;
                self.draw_stripe_band(ctx, ring_fn(bez(u, f, d.paw, ua), bez_tan(u, f, d.paw, ua), k, rad, 1.35), 1.35, 10, 2.5, true);
            }
        }

        for m in [2.5f64, 4.7, 6.9, 9.1] {
            let d = m.floor() as usize;
            let u = lerp_v(rig.tail[d], rig.tail[d + 1], m - d as f64);
            let k = nrm(sub(rig.tail[d + 1], rig.tail[d]), v3(0.0, 1.0, 0.0));
            self.draw_stripe_band(ctx, ring_fn(u, k, v3(0.0, SE, CE), SolvedRig::tail_r(m), 1.75), 1.25, 10, 2.0, false);
        }
        ctx.fill();

        let tip_p = project(rig.tail[TAIL_N]);
        if self.ell.depth_at(tip_p.x, tip_p.y, 1 << PART_TAIL) < tip_p.depth + 1.0 {
            ctx.begin_path();
            for u in [10.9f64, 11.4, 12.0] {
                let k = (u.floor() as usize).min(TAIL_N - 1);
                let f = project(lerp_v(rig.tail[k], rig.tail[k + 1], u - k as f64));
                ctx.move_to(f.x + 3.2, f.y);
                ctx.arc(f.x, f.y, SolvedRig::tail_r(u) + 0.9, 0.0, TAU);
            }
            ctx.fill();
        }

        let (ax0, ax1, ax2) = (nrm_z(rig.hx), nrm_z(rig.hy), nrm_z(rig.hz));
        let skull_pt = |az: f64, el: f64| -> (Vec3, Vec3) {
            let u = SKULL[0] * az.sin();
            let k = SKULL[1] * az.cos() * el.sin();
            let f = SKULL[2] * az.cos() * el.cos();
            let v = u / (SKULL[0] * SKULL[0]);
            let ba = k / (SKULL[1] * SKULL[1]);
            let ua = f / (SKULL[2] * SKULL[2]);
            let n = nrm_z(add(add(v3(ax0.x * v, ax0.y * v, ax0.z * v), ax1, ba), ax2, ua));
            (rig.hp(u, k, f), n)
        };
        let head_stripe = |ctx: &mut Canvas2D, az0: f64, el0: f64, az1: f64, el1: f64, w: f64, steps: i32| {
            self.draw_stripe_band(ctx, |ba| {
                let ua = (ba + 1.0) * 0.5;
                let (p0, n0) = skull_pt(mix(az0, az1, ua), mix(el0, el1, ua));
                let (p1, _) = skull_pt(mix(az0, az1, ua + 0.03), mix(el0, el1, ua + 0.03));
                BandPt { p: p0, n: n0, t: nrm_z(cross(sub(p1, p0), n0)) }
            }, w, steps, 1.2, true);
        };

        let s_alpha = 1.0 - clamp(y.spinner.alpha, 0.0, 1.0);
        let u_alpha = ctx.global_alpha();
        ctx.begin_path();
        for m in [1.0f64, -1.0f64] {
            head_stripe(ctx, m * 0.98, 0.02, m * 1.5, -0.25, 1.25, 8);
            head_stripe(ctx, m * 0.94, -0.42, m * 1.42, -0.95, 1.2, 8);
            head_stripe(ctx, m * 0.36, 1.85, m * 0.42, 2.75, 1.5, 10);
        }
        head_stripe(ctx, 0.0, 1.75, 0.0, 2.95, 1.7, 12);
        ctx.fill();

        if s_alpha > 0.01 {
            ctx.set_global_alpha(u_alpha * s_alpha);
            ctx.begin_path();
            head_stripe(ctx, 0.0, 0.62, 0.0, 1.6, 1.7, 12);
            for m in [1.0f64, -1.0f64] {
                head_stripe(ctx, m * 0.27, 0.68, m * 0.3, 1.5, 1.5, 12);
            }
            ctx.fill();
            ctx.set_global_alpha(u_alpha);
        }
    }

    fn draw_jianzhou_bands_ell(ell: &EllData, ctx: &mut Canvas2D, body_center: Vec3, right: Vec3, up: Vec3, fwd: Vec3, rx: f64, ry: f64, rz: f64, saddle_dir: Vec3, saddle_cos: f64, color: Rgba, hi: bool) {
        ctx.set_fill_style(color);
        ctx.begin_path();
        for z_u in [-0.54f64, -0.18, 0.16, 0.46] {
            let r_sec = (1.0 - z_u * z_u).max(0.0).sqrt();
            if r_sec < 0.25 { continue; }
            let cos_min = (saddle_cos - z_u * saddle_dir.z) / (r_sec * saddle_dir.y).max(1e-4);
            if cos_min >= 0.96 { continue; }
            let max_a = clamp(cos_min, -0.98, 0.98).acos() * 0.95;
            if max_a < 0.22 { continue; }
            Self::draw_stripe_band_ell(ell, ctx, |k| {
                let a = k * max_a;
                let (sn, cs) = a.sin_cos();
                let ux = r_sec * sn;
                let uy = r_sec * cs;
                let uz = z_u;
                let pt = add(add(add(body_center, right, ux * rx), up, uy * ry), fwd, uz * rz);
                let n = nrm(
                    add(add(v3(right.x * (ux / rx), right.y * (ux / rx), right.z * (ux / rx)), up, uy / ry), fwd, uz / rz),
                    up,
                );
                BandPt { p: pt, n, t: fwd }
            }, 2.15, if hi { 24 } else { 16 }, 6.5, true);
        }
        ctx.fill();
    }

    fn draw_patched_coat(&mut self, ctx: &mut Canvas2D, rig: &SolvedRig, pal: &CoatPalette, hi: bool) {
        let col_orange = Rgba::from_hex(0xEE8E35, 255);
        let col_black = Rgba::from_hex(0x231F1E, 255);
        let col_white = pal.fur;

        let spine_vec = sub(rig.chest, rig.pelvis);
        let half_len = vlen(spine_vec) * 0.5;
        let fwd = nrm_z(spine_vec);
        let up = nrm(add(rig.back, fwd, -dot(rig.back, fwd)), v3(0.0, 1.0, 0.0));
        let right = cross(up, fwd);
        let g_up = rig.up;
        let sl_scale = clamp((28.0 / rig.sl.max(8.0)).powf(0.25), 0.93, 1.13);
        let body_r = mix(15.2, 19.2, g_up) * sl_scale;
        let body_center = lerp_v(rig.pelvis, rig.chest, 0.48);
        let body_ef = make_ellipsoid_frame(
            body_center,
            v3(right.x * (body_r + 1.4), right.y * (body_r + 1.4), right.z * (body_r + 1.4)),
            v3(up.x * (body_r + 1.2), up.y * (body_r + 1.2), up.z * (body_r + 1.2)),
            v3(fwd.x * (half_len + body_r + 1.5), fwd.y * (half_len + body_r + 1.5), fwd.z * (half_len + body_r + 1.5)),
        );
        let head_ef = make_ellipsoid_frame(
            rig.head,
            v3(rig.hx.x * (SKULL[0] * 1.08), rig.hx.y * (SKULL[0] * 1.08), rig.hx.z * (SKULL[0] * 1.08)),
            v3(rig.hy.x * (SKULL[1] * 1.08), rig.hy.y * (SKULL[1] * 1.08), rig.hy.z * (SKULL[1] * 1.08)),
            v3(rig.hz.x * (SKULL[2] * 1.08), rig.hz.y * (SKULL[2] * 1.08), rig.hz.z * (SKULL[2] * 1.08)),
        );

        let ms = &mut self.ms;
        let ell = &self.ell;
        let grid = &self.grid;
        let mut paint_ear_patch = |ctx: &mut Canvas2D, ear_part: usize, col: Rgba| {
            let rbox = ell.part_box(grid, ear_part);
            ms.marching_squares(
                &grid.part_sdf[ear_part], grid.fa, grid.pa,
                grid.mq, grid.qv, grid.uq, 0.3, 2, Some(rbox),
            );
            ctx.set_fill_style(col);
            ms.trace_contours(ctx);
            ctx.fill();
        };
        let paint_pure_ear = |ctx: &mut Canvas2D, ear_part: usize, col: Rgba| {
            let step = if hi { 1 } else { 2 };
            ctx.set_fill_style(col);
            ctx.begin_path();
            for pr in &ell.parts {
                if pr.part != ear_part || pr.rim != 3 { continue; }
                let last = pr.b.max(pr.a + 1);
                for r in pr.a..last {
                    let n = (r + 1).min(pr.b);
                    let (r_off, n_off) = (r * L_ANG, n * L_ANG);
                    let mut first_pt = true;
                    let mut e = 0;
                    while e < L_ANG {
                        let pick = if ell.sup_d[r_off + e] >= ell.sup_d[n_off + e] { r_off + e } else { n_off + e };
                        let px = ell.sup_x[pick] + 1.15 * ell.cos_tbl[e];
                        let py = ell.sup_y[pick] + 1.15 * ell.sin_tbl[e];
                        if first_pt { ctx.move_to(px, py); first_pt = false; } else { ctx.line_to(px, py); }
                        e += step;
                    }
                    ctx.close_path();
                }
            }
            ctx.fill();
        };

        let paint_tail_patches = |ctx: &mut Canvas2D, only_front_of_head: bool, check_head_split: bool| {
            let sample_tail = |u: f64| -> Vec3 {
                let cu = clamp(u, 0.0, TAIL_N as f64);
                let idx = (cu.floor() as usize).min(TAIL_N - 1);
                lerp_v(rig.tail[idx], rig.tail[idx + 1], cu - idx as f64)
            };
            let tail_visible_at = |u: f64| -> Option<(Proj2, f64)> {
                let out_p = project(sample_tail(u));
                let out_r = SolvedRig::tail_r(u);
                if check_head_split && (out_p.depth > head_ef.depth) != only_front_of_head {
                    return None;
                }
                let other_d = ell.depth_at(out_p.x, out_p.y, 1 << PART_TAIL);
                let tol = if u < 2.5 { out_r + 3.2 } else { out_r + 2.2 };
                if other_d <= out_p.depth + tol { Some((out_p, out_r)) } else { None }
            };
            let paint_tail_span = |ctx: &mut Canvas2D, u_start: f64, u_end: f64, col: Rgba, pad_r: f64| {
                ctx.set_fill_style(col);
                ctx.begin_path();
                let steps = (((u_end - u_start) * 4.0).ceil() as usize).max(1);
                for s in 0..=steps {
                    let u = mix(u_start, u_end, s as f64 / steps as f64);
                    if let Some((p0, r_base)) = tail_visible_at(u) {
                        let r0 = r_base + pad_r;
                        ctx.move_to(p0.x + r0, p0.y);
                        ctx.arc(p0.x, p0.y, r0, 0.0, TAU);
                    }
                }
                ctx.fill();
            };

            if rig.jianzhou {
                paint_tail_span(ctx, 0.0, TAIL_N as f64, JIANZHOU_TABBY, 1.65);
                ctx.set_fill_style(pal.stripe);
                ctx.begin_path();
                for m in [1.4, 3.2, 5.0, 6.8, 8.6, 10.2] {
                    let Some((_, r_base)) = tail_visible_at(m) else { continue };
                    let pt3 = sample_tail(m);
                    let tan3 = nrm(sub(sample_tail(m + 0.35), sample_tail(m - 0.35)), v3(0.0, 1.0, 0.0));
                    let vd = v3(0.0, SE, CE);
                    let ref_n = nrm(add(vd, tan3, -dot(vd, tan3)), v3(0.0, 1.0, 0.0));
                    let side_n = cross(tan3, ref_n);
                    let rad = r_base + 1.25;
                    Self::draw_stripe_band_ell(ell, ctx, |k| {
                        let a = k * 1.65;
                        let n = add(add(Vec3::default(), ref_n, a.cos()), side_n, a.sin());
                        BandPt { p: add(pt3, n, rad), n, t: tan3 }
                    }, 1.05, 10, r_base + 2.8, false);
                }
                ctx.fill();
                paint_tail_span(ctx, TAIL_N as f64 - 1.15, TAIL_N as f64, pal.stripe, 1.45);
                return;
            }
            paint_tail_span(ctx, 0.0, 6.35, col_orange, 1.55);
            paint_tail_span(ctx, 6.2, TAIL_N as f64, col_black, 1.55);
        };

        let paint_body_patches = |ctx: &mut Canvas2D| {
            if rig.jianzhou {
                let saddle_dir = nrm_z(v3(0.0, 0.96, -0.34));
                const SADDLE_COS: f64 = 0.36;
                fill_ellipsoid_cap(ctx, &body_ef, saddle_dir, SADDLE_COS, JIANZHOU_TABBY, 32);
                Self::draw_jianzhou_bands_ell(
                    ell, ctx, body_center, right, up, fwd,
                    body_r + 1.4, body_r + 1.2, half_len + body_r + 1.5,
                    saddle_dir, SADDLE_COS, pal.stripe, hi,
                );
                return;
            }
            fill_ellipsoid_cap(ctx, &body_ef, v3(-0.58, 0.72, 0.24), 0.55, col_orange, 28);
            fill_ellipsoid_cap(ctx, &body_ef, v3(0.58, 0.68, -0.34), 0.52, col_black, 28);
            fill_ellipsoid_cap(ctx, &body_ef, v3(0.84, 0.26, -0.48), 0.72, col_orange, 28);
            fill_ellipsoid_cap(ctx, &body_ef, v3(-0.80, 0.38, -0.46), 0.74, col_black, 28);
        };

        let paint_closer_white_legs = |ctx: &mut Canvas2D, ref_depth: f64, front_paws_over_head: bool| {
            ctx.set_fill_style(col_white);
            for (idx, lg) in rig.legs.iter().enumerate() {
                if front_paws_over_head && !lg.front { continue; }
                let paw_p = project(lg.paw);
                let knee_p = project(lg.knee);
                if paw_p.depth.max(knee_p.depth) <= ref_depth + 1.5 { continue; }
                let leg_mask = 1u32 << (idx + 1);
                let z_tol = if front_paws_over_head { 0.5 } else { 2.0 };
                let aa = lerp_v(lg.hip, if lg.front { rig.chest } else { rig.pelvis }, 0.22);
                let mid_k = v3(
                    lg.knee.x * 1.7 - (lg.hip.x + lg.paw.x) * 0.35,
                    lg.knee.y * 1.7 - (lg.hip.y + lg.paw.y) * 0.35,
                    lg.knee.z * 1.7 - (lg.hip.z + lg.paw.z) * 0.35,
                );
                let s_start = if lg.front { 3 } else { 4 };
                let r0 = if lg.front { 6.2 } else { 6.0 };
                let r1 = if lg.front { 5.6 } else { 5.4 };
                ctx.begin_path();
                for s in s_start..=6 {
                    let t = s as f64 / 6.0;
                    let pt = project(bez(aa, mid_k, lg.paw, t));
                    if ell.depth_at(pt.x, pt.y, leg_mask) > pt.depth + z_tol { continue; }
                    let rad = (1.0 - t) * (1.0 - t) * r0 + 2.0 * t * (1.0 - t) * r1 + t * t * 5.0;
                    ctx.move_to(pt.x + rad, pt.y);
                    ctx.arc(pt.x, pt.y, rad, 0.0, TAU);
                }
                let fp = project(lg.foot);
                if ell.depth_at(fp.x, fp.y, leg_mask) <= fp.depth + z_tol {
                    ctx.move_to(fp.x + 5.5, fp.y);
                    ctx.arc(fp.x, fp.y, 5.5, 0.0, TAU);
                }
                ctx.fill();
            }
        };

        let mut paint_head_and_ears = |ctx: &mut Canvas2D| {
            if rig.jianzhou {
                paint_ear_patch(ctx, PART_EARL, JIANZHOU_TABBY);
                paint_ear_patch(ctx, PART_EARR, JIANZHOU_TABBY);
                draw_jianzhou_head(ctx, &head_ef, pal);
                return;
            }
            let left_closer = project(rig.ear_l_tip).depth >= project(rig.ear_r_tip).depth;
            let cal_head_ef = make_ellipsoid_frame(
                rig.head,
                v3(rig.hx.x * (SKULL[0] * 1.065), rig.hx.y * (SKULL[0] * 1.065), rig.hx.z * (SKULL[0] * 1.065)),
                v3(rig.hy.x * (SKULL[1] * 1.065), rig.hy.y * (SKULL[1] * 1.065), rig.hy.z * (SKULL[1] * 1.065)),
                v3(rig.hz.x * (SKULL[2] * 1.065), rig.hz.y * (SKULL[2] * 1.065), rig.hz.z * (SKULL[2] * 1.065)),
            );
            paint_pure_ear(ctx, if left_closer { PART_EARR } else { PART_EARL }, if left_closer { col_black } else { col_orange });
            paint_pure_ear(ctx, if left_closer { PART_EARL } else { PART_EARR }, if left_closer { col_orange } else { col_black });
            draw_calico_head(ctx, &cal_head_ef, col_white, col_orange, col_black);
        };

        let head_in_front = head_ef.depth >= body_ef.depth - 2.0;
        if !head_in_front {
            paint_head_and_ears(ctx);
            paint_body_patches(ctx);
            paint_closer_white_legs(ctx, body_ef.depth, false);
            paint_tail_patches(ctx, false, false);
        } else {
            paint_body_patches(ctx);
            paint_closer_white_legs(ctx, body_ef.depth, false);
            paint_tail_patches(ctx, false, true);
            paint_head_and_ears(ctx);
            paint_tail_patches(ctx, true, true);
            paint_closer_white_legs(ctx, head_ef.depth + 4.0, true);
        }
    }

    fn make_decal<'a>(&'a self, solved: &'a SolvedRig, az: f64, el: f64, bias: f64) -> DecalProjector<'a> {
        let a = az.sin() * el.cos();
        let e = el.sin();
        let a_z = az.cos() * el.cos();
        let c = 1.0 / ((a / SKULL[0]).powi(2) + (e / SKULL[1]).powi(2) + (a_z / SKULL[2]).powi(2)).sqrt();
        let (h, p, t) = (a * c, e * c, a_z * c);
        let r = nrm_z(v3(h / (SKULL[0] * SKULL[0]), p / (SKULL[1] * SKULL[1]), t / (SKULL[2] * SKULL[2])));
        let ia = nrm(v3(r.z, 0.0, -r.x), v3(1.0, 0.0, 0.0));
        let w = cross(r, ia);
        DecalProjector { ell: &self.ell, solved, h, p, t, f_bias: bias, ia, w }
    }

    fn draw_face(&self, ctx: &mut Canvas2D, rig: &SolvedRig, y: &CatPose, pal: &CoatPalette, scale: f64, hi: bool) {
        let g = &y.eyes;
        let min_w = 0.95 / scale;
        let base_alpha = ctx.global_alpha();
        let a = clamp(g.open, 0.0, 1.25);
        let c = clamp(g.happy, 0.0, 1.0);
        let h = clamp(g.dizzy, 0.0, 1.0);

        for side in [1.0f64, -1.0f64] {
            let w = self.make_decal(rig, side * EYE_AZ + clamp(g.look_x, -1.0, 1.0) * 0.09, EYE_EL + clamp(g.look_y, -1.0, 1.0) * 0.09, 0.3);
            let b = smooth(w.eval(0.0, 0.0).f, 0.08, 0.26);
            if b <= 0.0 { continue; }
            ctx.set_global_alpha(base_alpha * b);
            let i_closed = c.max(1.0 - smooth(a, 0.3, 0.55));
            ctx.set_stroke_style(if h > 0.5 || i_closed > 0.5 { pal.lid } else { pal.eye });

            if h > 0.5 {
                let k = if hi { 44usize } else { 30usize };
                let f = g.phase * side;
                let v = EYE_R + 0.5;
                let mut qa = Vec::with_capacity(k + 1);
                for ba in 0..=k {
                    let ua = ba as f64 / k as f64;
                    let aa = ua * TAU * 2.15 + f;
                    let n = v * (0.06 + 0.94 * ua);
                    qa.push(w.eval(aa.cos() * n * side, aa.sin() * n));
                }
                stroke_decal(ctx, &qa, false, EYE_W * 0.92, min_w);
                continue;
            }

            let big_i = EYE_R * mix(1.0, 0.75, h * 2.0);
            let e_cnt = if hi { 40usize } else { 26usize };
            let s = a.min(1.0);
            let mut u_hi = if s > 0.12 { mix(0.3, 1.0, (s - 0.12) / 0.88) } else { mix(-0.5, 0.3, s / 0.12) };
            let mut m_lo = mix(-0.5, -1.0, (s / 0.3).min(1.0));
            let d = 0.16 * smooth(s, 0.0, 0.3) * (1.0 - smooth(s, 0.45, 0.95)) * (1.0 - c) * side;
            if a > 1.0 {
                u_hi = a;
                m_lo = -a;
            }
            u_hi = mix(u_hi, 0.62, c);
            m_lo = mix(m_lo, 0.62, c);
            let u_off = mix(mix(1.2, 0.0, s), -2.0, c);
            let mut qa = Vec::with_capacity(e_cnt);
            let stretch_x = mix(1.0, 1.04, c.max(1.0 - s));
            for k in 0..e_cnt {
                let f = k as f64 / e_cnt as f64 * TAU;
                let (v, cf) = f.sin_cos();
                let y_e = u_off + big_i * (if v > 0.0 { u_hi * v - d * cf * v } else { -m_lo * v });
                qa.push(w.eval(cf * big_i * stretch_x, y_e));
            }
            if pal.has_pupil && i_closed <= 0.5 && qa.iter().filter(|pt| pt.ok).count() > 5 {
                ctx.set_fill_style(pal.pupil);
                ctx.begin_path();
                let mut first = true;
                for pt in &qa {
                    if !pt.ok { continue; }
                    if first { ctx.move_to(pt.u, pt.v); first = false; } else { ctx.line_to(pt.u, pt.v); }
                }
                ctx.close_path();
                ctx.fill();
            }
            stroke_decal(ctx, &qa, true, EYE_W * mix(1.0, 1.12, c), min_w);
        }
        ctx.set_global_alpha(base_alpha);

        // Mouth
        let p = clamp(y.mouth.open, 0.0, 1.15);
        if p > 0.03 {
            let ia = self.make_decal(rig, 0.0, -0.3, 0.6);
            let w = smooth(ia.eval(0.0, 0.0).f, 0.06, 0.24);
            if w > 0.0 {
                let b = mix(2.8, 8.0, p.min(1.0).sqrt());
                let qa = 12.5 * p;
                let big_i = 3.2;
                let s_cnt = if hi { 36usize } else { 22usize };
                let fill_poly = |ctx: &mut Canvas2D, pts: &[(f64, f64)], col: Rgba| {
                    let mut ok_pts = Vec::with_capacity(pts.len());
                    for &(px, py) in pts {
                        let dp = ia.eval(px, py);
                        if dp.ok { ok_pts.push(dp); }
                    }
                    if ok_pts.len() < 3 { return; }
                    ctx.set_fill_style(col);
                    ctx.begin_path();
                    for (idx, pt) in ok_pts.iter().enumerate() {
                        if idx == 0 { ctx.move_to(pt.u, pt.v); } else { ctx.line_to(pt.u, pt.v); }
                    }
                    ctx.close_path();
                    ctx.fill();
                };
                ctx.set_global_alpha(base_alpha * w);
                let mut outer = Vec::with_capacity(s_cnt);
                let mut tongue = Vec::with_capacity(s_cnt);
                for d in 0..s_cnt {
                    let ang = d as f64 / s_cnt as f64 * TAU;
                    let (sn, cs) = ang.sin_cos();
                    outer.push((cs * b * if sn < 0.0 { 1.0 - 0.1 * sn * sn } else { 1.0 }, big_i - 1.6 * p + sn * if sn > 0.0 { 2.2 * p } else { qa }));
                    tongue.push((cs * b * 0.62, big_i - 1.6 * p - qa * 0.72 + sn * qa * if sn > 0.0 { 0.26 } else { 0.2 }));
                }
                fill_poly(ctx, &outer, pal.mouth);
                fill_poly(ctx, &tongue, Rgba::from_hex(0xF2878C, 255));
                if p > 0.35 {
                    for m in [1.0f64, -1.0f64] {
                        fill_poly(ctx, &[(m * b * 0.74, big_i - 0.5 * p), (m * b * 0.34, big_i + 0.3 * p), (m * b * 0.52, big_i - 4.2 * p)], Rgba::from_hex(0xFFFFFF, 255));
                    }
                }
                ctx.set_global_alpha(base_alpha);
            }
        }

        // Loading spinner on top of head
        let r_sp = clamp(y.spinner.alpha, 0.0, 1.0) * smooth(rig.hz.y * SE + rig.hz.z * CE, -0.5, -0.15);
        if r_sp > 0.01 {
            let ia = self.make_decal(rig, 0.0, SPIN_EL, 5.0);
            let b = (SPOKE_L - SPOKE_W) * 0.5;
            let qa = SPOKE_W * 0.5;
            let ph = y.spinner.phase - y.spinner.phase.floor();
            for i in 0..8 {
                let e = i as f64 / 8.0 * TAU;
                let (s, u) = e.sin_cos();
                let m = |ba: f64, ua: f64| ia.eval(-(s * ba) - u * ua, u * ba - s * ua);
                let d = m(SPIN_R, 0.0);
                let u_a = if d.ok { smooth(d.f, 0.16, 0.42) } else { 0.0 };
                if u_a < 0.02 { continue; }
                let mut k = ph - i as f64 / 8.0;
                k -= k.floor();
                let f = smooth(k, 0.12, 0.98);
                let cr = mix(pal.spin0[0] as f64, pal.spin1[0] as f64, f).round() as u8;
                let cg = mix(pal.spin0[1] as f64, pal.spin1[1] as f64, f).round() as u8;
                let cb = mix(pal.spin0[2] as f64, pal.spin1[2] as f64, f).round() as u8;
                ctx.set_fill_style(Rgba::from_float_alpha(cr, cg, cb, r_sp * u_a));
                ctx.begin_path();
                for ba in 0..14 {
                    let ua = if ba < 7 { 1.0 } else { -1.0 };
                    let aa = (ba % 7) as f64 / 6.0 * PI - PI * 0.5 + if ua < 0.0 { PI } else { 0.0 };
                    let n = m(SPIN_R + ua * b + aa.cos() * qa, aa.sin() * qa);
                    if ba == 0 { ctx.move_to(n.u, n.v); } else { ctx.line_to(n.u, n.v); }
                }
                ctx.close_path();
                ctx.fill();
            }
        }
    }

    fn draw_paw_pads(&self, ctx: &mut Canvas2D, rig: &SolvedRig, q: &CatPose, pal: &CoatPalette) {
        let view_dir = v3(0.0, SE, CE);
        let base_alpha = ctx.global_alpha();
        let j = &rig.f;
        for (idx, lg) in rig.legs.iter().enumerate() {
            let raw_leg = q.leg(idx);
            if raw_leg.y < 2.0 && raw_leg.curl > 0.35 && j.vec(v3(0.0, 1.0, 0.0)).y > 0.55 {
                continue;
            }
            let da = nrm(cross(v3(0.0, 1.0, 0.0), lg.dir), v3(1.0, 0.0, 0.0));
            let sole_local = nrm(cross(da, lg.dir), v3(0.0, -1.0, 0.0));
            let mut fwd_w = nrm_z(j.vec(lg.dir));
            let mut side_w = nrm(j.vec(da), v3(1.0, 0.0, 0.0));
            let mut sole_w = nrm(j.vec(sole_local), v3(0.0, -1.0, 0.0));

            let high_lift = if lg.front { smooth(lg.foot.y - q.root.y, 11.0, 26.0) } else { 0.0 };
            if high_lift > 0.01 && dot(sole_w, view_dir) < 0.45 {
                sole_w = nrm(lerp_v(sole_w, fwd_w, 0.56 * high_lift), sole_w);
                fwd_w = nrm(add(fwd_w, sole_w, -dot(fwd_w, sole_w)), fwd_w);
                side_w = nrm(cross(fwd_w, sole_w), side_w);
            }
            let facing = dot(sole_w, view_dir);
            let vis = smooth(facing, 0.04, 0.26);
            if vis <= 0.01 { continue; }
            let sole_center = add(lg.foot, sole_w, 4.35);
            let pc = project(sole_center);
            if self.ell.depth_at(pc.x, pc.y, 1u32 << (1 + idx)) > pc.depth + 1.2 {
                continue;
            }
            let eval_foot_surface = |mut u: f64, mut v: f64| -> Proj2 {
                let mut r2 = u * u + v * v;
                if r2 > 0.88 {
                    let s = (0.88 / r2).sqrt();
                    u *= s;
                    v *= s;
                    r2 = 0.88;
                }
                let w = (1.0 - r2).max(0.05).sqrt();
                project(add(add(add(lg.foot, side_w, u * 5.0), fwd_w, v * 6.4), sole_w, w * 4.45))
            };
            let fill_bean = |ctx: &mut Canvas2D, cu: f64, cv: f64, ru: f64, rv: f64, segs: usize, with_edge: bool| {
                ctx.begin_path();
                for s in 0..segs {
                    let a = s as f64 / segs as f64 * TAU;
                    let pt = eval_foot_surface(cu + a.cos() * ru, cv + a.sin() * rv);
                    if s == 0 { ctx.move_to(pt.x, pt.y); } else { ctx.line_to(pt.x, pt.y); }
                }
                ctx.close_path();
                if with_edge {
                    ctx.set_stroke_style(Rgba::from_float_alpha(196, 86, 108, 0.52));
                    ctx.set_line_width(0.75);
                    ctx.stroke();
                }
                ctx.set_fill_style(pal.pad);
                ctx.fill();
            };

            ctx.save();
            ctx.set_global_alpha(base_alpha * vis * 0.96);
            let need_edge = pal.has_stripe;
            fill_bean(ctx, 0.0, -0.14, 0.43, 0.31, 14, need_edge);
            fill_bean(ctx, -0.40, 0.27, 0.19, 0.18, 10, need_edge);
            fill_bean(ctx, 0.00, 0.43, 0.20, 0.19, 10, need_edge);
            fill_bean(ctx, 0.40, 0.27, 0.19, 0.18, 10, need_edge);
            ctx.restore();
        }
        ctx.set_global_alpha(base_alpha);
    }

    fn draw_fx(ctx: &mut Canvas2D, q: &CatPose, a: &SolvedRig, layer: i32, has_view: bool, view: Option<&[f64; 4]>) {
        let g = &q.fx;
        if !(g.zzz > 0.01 || g.hearts > 0.01 || g.stars > 0.01 || g.impact_l > 0.01 || g.impact_r > 0.01 || g.purr > 0.01 || g.meow > 0.01) {
            return;
        }
        let e = g.phase - g.phase.floor();
        let draw_front = layer != -1;
        let draw_back = layer != 1;
        ctx.save();
        let h = project(a.head);
        let p = ctx.global_alpha();

        if g.stars > 0.01 {
            let qa = 24.0 * (0.7 + 0.3 * g.stars);
            let iy = a.head.y + 40.0;
            let mut stars = [Vec3::default(); 5];
            for (idx, st) in stars.iter_mut().enumerate() {
                let s = (idx as f64 / 5.0 + e) * TAU;
                *st = v3(a.head.x + s.cos() * qa, iy + 1.5 * (s * 2.0).sin(), a.head.z + s.sin() * qa);
            }
            stars.sort_by(|x, y| x.z.total_cmp(&y.z));
            for st in &stars {
                if if st.z < a.head.z { !draw_back } else { !draw_front } {
                    continue;
                }
                let u = project(*st);
                let m = 4.1 * (0.85 + 0.15 * (st.z - a.head.z) / qa) * mix(0.4, 1.0, g.stars);
                ctx.set_global_alpha(p * clamp(g.stars * 1.5, 0.0, 1.0));
                draw_sticker(ctx, |ctx| {
                    ctx.begin_path();
                    for d in 0..10 {
                        let ang = -PI * 0.5 + d as f64 * PI / 5.0;
                        let k = if (d & 1) != 0 { m * 0.52 } else { m };
                        if d == 0 { ctx.move_to(u.x + ang.cos() * k, u.y + ang.sin() * k); } else { ctx.line_to(u.x + ang.cos() * k, u.y + ang.sin() * k); }
                    }
                    ctx.close_path();
                }, true, COL_AMBER, false, Rgba::default(), 0.0);
            }
        }

        if draw_front && g.zzz > 0.01 {
            for b in 0..3 {
                let qa = (e + b as f64 / 3.0) % 1.0;
                let i = smooth(qa, 0.0, 0.18) * (1.0 - smooth(qa, 0.72, 1.0)) * g.zzz;
                if i < 0.02 { continue; }
                let sz = mix(2.4, 5.4, qa);
                let ex = h.x + 17.0 + qa * 17.0 + (qa * 7.0).sin() * 2.2;
                let sy = h.y - 20.0 - qa * 30.0;
                let rot = -0.14 + 0.1 * (qa * 6.0).sin();
                ctx.set_global_alpha(p * i);
                ctx.save();
                ctx.translate(ex, sy);
                ctx.rotate(rot);
                draw_sticker(ctx, |ctx| {
                    ctx.begin_path();
                    ctx.move_to(-sz * 0.8, -sz);
                    ctx.line_to(sz * 0.8, -sz);
                    ctx.line_to(-sz * 0.8, sz);
                    ctx.line_to(sz * 0.8, sz);
                }, false, Rgba::default(), true, Rgba::from_hex(0x3A3A3A, 255), mix(1.5, 2.2, qa));
                ctx.restore();
            }
        }

        if draw_front && g.hearts > 0.01 {
            for b in 0..3 {
                let qa = (e + b as f64 / 3.0) % 1.0;
                let i = smooth(qa, 0.0, 0.15) * (1.0 - smooth(qa, 0.7, 1.0)) * g.hearts;
                if i < 0.02 { continue; }
                let sgn = if b == 1 { -1.0 } else { 1.0 };
                let sc = mix(2.6, 4.8, smooth(qa, 0.0, 0.5));
                let sx = h.x + sgn * (22.0 + 9.0 * qa + 2.5 * (qa * 9.0 + b as f64).sin());
                let sy = h.y - 14.0 - qa * 32.0;
                ctx.set_global_alpha(p * i);
                ctx.save();
                ctx.translate(sx, sy);
                ctx.rotate(0.16 * (qa * 8.0 + b as f64).sin());
                ctx.scale(sc, sc);
                let heart_path = |ctx: &mut Canvas2D| {
                    ctx.begin_path();
                    ctx.move_to(0.0, 1.0);
                    ctx.bezier_curve_to(-1.5, -0.05, -1.15, -1.15, -0.5, -1.05);
                    ctx.bezier_curve_to(-0.2, -1.0, 0.0, -0.75, 0.0, -0.5);
                    ctx.bezier_curve_to(0.0, -0.75, 0.2, -1.0, 0.5, -1.05);
                    ctx.bezier_curve_to(1.15, -1.15, 1.5, -0.05, 0.0, 1.0);
                    ctx.close_path();
                };
                ctx.set_stroke_style(COL_STICKER);
                ctx.set_line_width(2.6 / sc);
                heart_path(ctx);
                ctx.stroke();
                ctx.set_fill_style(COL_AMBER);
                heart_path(ctx);
                ctx.fill();
                ctx.restore();
            }
        }

        if draw_front && g.meow > 0.01 {
            draw_meow_bubble(ctx, a, g, has_view, view, p);
        }

        if draw_back && g.purr > 0.01 {
            let b = project(lerp_v(a.chest, a.head, 0.15));
            let lo = (a.pelvis.x - 17.0).min(a.chest.x - 18.0).min(h.x - 24.0);
            let hi = (a.pelvis.x + 17.0).max(a.chest.x + 18.0).max(h.x + 24.0);
            for s in [-1.0f64, 1.0f64] {
                for u_i in 0..3 {
                    let m = (e * 2.0 + u_i as f64 / 3.0) % 1.0;
                    let d = 29.0 + m * 11.0;
                    let u_a = smooth(m, 0.0, 0.25) * (1.0 - smooth(m, 0.55, 1.0)) * g.purr;
                    if u_a < 0.02 { continue; }
                    ctx.set_global_alpha(p * u_a);
                    ctx.set_stroke_style(COL_GREY);
                    ctx.set_line_width(1.5);
                    let k = 0.3;
                    ctx.begin_path();
                    ctx.arc(if s > 0.0 { hi - 24.0 } else { lo + 24.0 }, b.y, d, if s > 0.0 { -k } else { PI - k }, if s > 0.0 { k } else { PI + k });
                    ctx.stroke();
                }
            }
        }

        let t = a.f.dir(v3(0.0, 0.0, 1.0));
        let (r, ia) = (g.impact_l, g.impact_r);
        let both = r > 0.01 && ia > 0.01;
        if if t.z > 0.1 { draw_front } else { draw_back } {
            let impacts: [(f64, Vec3); 2] = if both {
                [(r.max(ia), lerp_v(a.legs[0].foot, a.legs[1].foot, 0.5)), (0.0, Vec3::default())]
            } else {
                [(r, a.legs[0].foot), (ia, a.legs[1].foot)]
            };
            let cnt = if both { 1 } else { 2 };
            for &(b, i) in &impacts[..cnt] {
                if b < 0.01 { continue; }
                let big_i = q.root.y;
                let big_e = (if both { 17.0 } else { 11.0 }) + (1.0 - b) * 7.0;
                let big_s = (3.0 + 5.0 * b) * if both { 1.15 } else { 1.0 };
                let big_u = t.x.atan2(t.z);
                ctx.set_global_alpha(p * clamp(b * 1.8, 0.0, 1.0));
                for m in 0..2 {
                    ctx.begin_path();
                    for d in -2..=2i32 {
                        let u = big_u + d as f64 * 0.62;
                        let k = if (d & 1) != 0 { 0.6 } else { 1.0 };
                        let (f, v) = u.sin_cos();
                        ctx.move_to(i.x + f * big_e, (i.z + v * big_e) * SE - big_i * CE);
                        ctx.line_to(i.x + f * (big_e + big_s * k), (i.z + v * (big_e + big_s * k)) * SE - big_i * CE);
                    }
                    ctx.set_stroke_style(if m != 0 { Rgba::from_hex(0x2B2B2B, 255) } else { COL_STICKER });
                    ctx.set_line_width(if m != 0 { 2.0 } else { 4.4 });
                    ctx.stroke();
                }
            }
        }
        ctx.restore();
    }

    fn draw_clip_note(ctx: &mut Canvas2D, rig: &SolvedRig, q: &CatPose, alpha: f64, toss: f64) {
        let a = clamp(alpha, 0.0, 1.0);
        let t = clamp(toss, 0.0, 1.0);
        let mouth_w = rig.hp(0.0, -12.5, SKULL[2] * 1.15);
        let fwd = nrm_z(v3(rig.hz.x, 0.0, rig.hz.z));
        let fly_dist = 30.0 * (1.0 - (1.0 - t) * (1.0 - t));
        let arc_y = 12.0 * (PI * t).sin();
        let p = project(v3(mouth_w.x + fwd.x * fly_dist, mouth_w.y + arc_y, mouth_w.z + fwd.z * fly_dist));
        let facing = project(rig.hz).depth / HEAD_SCALE;
        let vis = if t > 0.02 { 1.0 } else { smooth(facing, -0.12, 0.25) };
        let total_alpha = a * vis;
        if total_alpha <= 0.02 {
            return;
        }
        let sgn = if fwd.x >= 0.0 { 1.0 } else { -1.0 };
        let sway = (q.tail.phase * 0.6 + t * 5.0).sin() * 6.0 * DEG;
        let tilt = 0.16 * sgn + sway + t * 0.45 * sgn;
        let sc = mix(1.0, 0.72, t);
        const HW: f64 = 5.6;
        const HH: f64 = 6.8;
        const FOLD: f64 = 3.0;

        ctx.save();
        ctx.set_global_alpha(ctx.global_alpha() * total_alpha);
        ctx.translate(p.x, p.y);
        ctx.rotate(tilt);
        ctx.scale(sc, sc);
        let trace_page = |ctx: &mut Canvas2D, pad: f64| {
            let (w, h) = (HW + pad, HH + pad);
            ctx.begin_path();
            ctx.move_to(-w, -h);
            ctx.line_to(w - FOLD, -h);
            ctx.line_to(w, -h + FOLD);
            ctx.line_to(w, h);
            ctx.line_to(-w, h);
            ctx.close_path();
        };

        ctx.save();
        ctx.translate(0.9, 1.3);
        ctx.set_fill_style(Rgba::new(0, 0, 0, 42));
        trace_page(ctx, 1.8);
        ctx.fill();
        ctx.restore();

        ctx.set_fill_style(COL_STICKER);
        trace_page(ctx, 1.7);
        ctx.fill();

        ctx.set_fill_style(Rgba::from_hex(0xFFFDF7, 255));
        ctx.set_stroke_style(Rgba::from_hex(0xB8ADA0, 255));
        ctx.set_line_width(0.9);
        trace_page(ctx, 0.0);
        ctx.fill();
        ctx.stroke();

        ctx.set_fill_style(Rgba::from_hex(0xE2D9CC, 255));
        ctx.begin_path();
        ctx.move_to(HW - FOLD, -HH);
        ctx.line_to(HW - FOLD, -HH + FOLD);
        ctx.line_to(HW, -HH + FOLD);
        ctx.close_path();
        ctx.fill();

        ctx.set_stroke_style(Rgba::from_hex(0x8D8275, 255));
        ctx.set_line_width(1.0);
        ctx.begin_path();
        ctx.move_to(-3.4, -1.6);
        ctx.line_to(1.8, -1.6);
        ctx.move_to(-3.4, 1.1);
        ctx.line_to(3.2, 1.1);
        ctx.move_to(-3.4, 3.7);
        ctx.line_to(2.2, 3.7);
        ctx.stroke();

        ctx.restore();
    }
}

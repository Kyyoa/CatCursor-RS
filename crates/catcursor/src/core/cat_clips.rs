use std::sync::OnceLock;

use crate::core::canvas2d::{DEG, PI, TAU};
use crate::core::cat_pose::{CatPose, Ear, Leg, TOTAL_FIELDS};

pub const CLIP_COUNT: usize = 22;

#[repr(usize)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClipId {
    Idle = 0,
    Walk = 1,
    Run = 2,
    Sit = 3,
    Loading = 4,
    LieDown = 5,
    Sleep = 6,
    Wake = 7,
    PawLeft = 8,
    PawRight = 9,
    PawBoth = 10,
    SpinFall = 11,
    Purr360 = 12,
    Stretch = 13,
    Meow = 14,
    Roll = 15,
    PounceWiggle = 16,
    BigStretch = 17,
    HeadShake = 18,
    GroomPaw = 19,
    TailChase = 20,
    WallStretch = 21,
}

#[allow(dead_code)]
#[derive(Clone, Copy, Debug)]
pub struct ClipMeta {
    pub id: ClipId,
    pub name: &'static str,
    pub duration: f64,
    pub loop_: bool,
    pub stride_length: f64,
    pub hit: f64,
    pub reach_x: f64,
    pub reach_z: f64,
}

struct Keyframe {
    t: f64,
    pose: CatPose,
    hit: bool,
}

impl Keyframe {
    fn new(t: f64, pose: CatPose) -> Self {
        Self { t, pose, hit: false }
    }

    fn hit(t: f64, pose: CatPose) -> Self {
        Self { t, pose, hit: true }
    }
}

#[derive(Clone, Copy, Default)]
struct LagCfg {
    head: f64,
    ear_l: f64,
    ear_r: f64,
    tail: f64,
}

impl LagCfg {
    fn for_group(self, grp: usize) -> f64 {
        match grp {
            1 => self.head,
            2 => self.ear_l,
            3 => self.ear_r,
            4 => self.tail,
            _ => 0.0,
        }
    }
}

struct ClipSeq {
    ts: Vec<f64>,
    v: Vec<[f64; TOTAL_FIELDS]>,
    mi: Vec<[f64; TOTAL_FIELDS]>,
    mo: Vec<[f64; TOTAL_FIELDS]>,
    lag: LagCfg,
}

impl ClipSeq {
    fn build(keys: &[Keyframe], lag: LagCfg) -> Self {
        let n = keys.len();
        let mut ts = Vec::with_capacity(n);
        let mut v = Vec::with_capacity(n);
        let mut mi = vec![[0.0f64; TOTAL_FIELDS]; n];
        let mut mo = vec![[0.0f64; TOTAL_FIELDS]; n];
        for k in keys {
            ts.push(k.t);
            v.push(k.pose.pack_all());
        }
        let mut slope = vec![0.0f64; n - 1];
        for f in 0..TOTAL_FIELDS {
            for i in 0..(n - 1) {
                slope[i] = (v[i + 1][f] - v[i][f]) / (ts[i + 1] - ts[i]);
            }
            for i in 1..(n - 1) {
                if keys[i].hit {
                    mi[i][f] = 2.0 * slope[i - 1];
                    mo[i][f] = 0.0;
                    continue;
                }
                if slope[i - 1] * slope[i] > 0.0 {
                    let h0 = ts[i] - ts[i - 1];
                    let h1 = ts[i + 1] - ts[i];
                    let w0 = 2.0 * h1 + h0;
                    let w1 = h1 + 2.0 * h0;
                    let m = (w0 + w1) / (w0 / slope[i - 1] + w1 / slope[i]);
                    mi[i][f] = m;
                    mo[i][f] = m;
                }
            }
        }
        Self { ts, v, mi, mo, lag }
    }

    fn eval_field(&self, f: usize, t: f64) -> f64 {
        let n = self.ts.len();
        let mut z = 0usize;
        while z + 2 < n && t >= self.ts[z + 1] {
            z += 1;
        }
        let dt = self.ts[z + 1] - self.ts[z];
        let u = clamp01((t - self.ts[z]) / dt);
        let u2 = u * u;
        let u3 = u2 * u;
        (2.0 * u3 - 3.0 * u2 + 1.0) * self.v[z][f]
            + (u3 - 2.0 * u2 + u) * dt * self.mo[z][f]
            + (3.0 * u2 - 2.0 * u3) * self.v[z + 1][f]
            + (u3 - u2) * dt * self.mi[z + 1][f]
    }

    fn eval(&self, p: f64) -> CatPose {
        let mut tp = [0.0f64; 5];
        for (grp, slot) in tp.iter_mut().enumerate() {
            let lg = self.lag.for_group(grp);
            *slot = if lg > 0.0 {
                clamp01(p - lg * ss(0.0, 3.0 * lg, p) * (1.0 - ss(1.0 - 3.0 * lg, 1.0, p)))
            } else {
                p
            };
        }
        let mut out = [0.0f64; TOTAL_FIELDS];
        for (f, slot) in out.iter_mut().enumerate() {
            *slot = self.eval_field(f, tp[CatPose::part_group(f)]);
        }
        CatPose::from_packed(&out)
    }
}

pub struct CatClips {
    metas: [ClipMeta; CLIP_COUNT],
    yq: CatPose,
    idle0: CatPose,
    sit_base: CatPose,
    sleep_base: CatPose,
    roll_base: CatPose,
    lie_down_seq: ClipSeq,
    wake_seq: ClipSeq,
    paw_l_wide: ClipSeq,
    paw_l_narrow: ClipSeq,
    paw_r_wide: ClipSeq,
    paw_r_narrow: ClipSeq,
    paw_both_seq: ClipSeq,
    purr_seq: ClipSeq,
    spin_seq: ClipSeq,
    spin_table: [f64; 201],
}

#[inline]
fn tsin(q: f64) -> f64 { (q * TAU).sin() }
#[inline]
fn tcos(q: f64) -> f64 { (q * TAU).cos() }
#[inline]
fn clamp(x: f64, lo: f64, hi: f64) -> f64 { x.clamp(lo, hi) }
#[inline]
fn clamp01(x: f64) -> f64 { x.clamp(0.0, 1.0) }
#[inline]
fn mix(a: f64, b: f64, t: f64) -> f64 { a + (b - a) * t }
#[inline]
fn ss(a: f64, b: f64, x: f64) -> f64 {
    let t = clamp01((x - a) / (b - a));
    t * t * (3.0 - 2.0 * t)
}
#[inline]
fn frac(x: f64) -> f64 { x - x.floor() }
#[inline]
fn bump(q: f64, c: f64, r: f64) -> f64 {
    let g = (q - c).abs() / r;
    if g >= 1.0 { 0.0 } else { 0.5 * (1.0 + (g * PI).cos()) }
}
#[inline]
fn win(q: f64, a: f64, b: f64, g: f64) -> f64 {
    ss(a, a + g, q) * (1.0 - ss(b - g, b, q))
}

fn stand_base() -> CatPose {
    let mut p = CatPose::rest();
    p.pelvis.y = 28.0;
    p.pelvis.z = -16.5;
    p.chest.y = 29.5;
    p.chest.z = 14.0;
    p.head.y = 53.0;
    p.head.z = 23.0;
    p
}

fn mirror_pose(q: &CatPose) -> CatPose {
    let mut v = *q;
    v.ear_l = q.ear_r;
    v.ear_r = q.ear_l;
    v.leg_fl = q.leg_fr;
    v.leg_fr = q.leg_fl;
    v.leg_bl = q.leg_br;
    v.leg_br = q.leg_bl;
    v.root.x = -v.root.x;
    v.root.yaw = -v.root.yaw;
    v.root.roll = -v.root.roll;
    v.pelvis.x = -v.pelvis.x;
    v.pelvis.roll = -v.pelvis.roll;
    v.chest.x = -v.chest.x;
    v.chest.roll = -v.chest.roll;
    v.head.x = -v.head.x;
    v.head.yaw = -v.head.yaw;
    v.head.roll = -v.head.roll;
    v.leg_fl.x = -v.leg_fl.x;
    v.leg_fr.x = -v.leg_fr.x;
    v.leg_bl.x = -v.leg_bl.x;
    v.leg_br.x = -v.leg_br.x;
    v.tail.side = -v.tail.side;
    v.tail.curl_side = -v.tail.curl_side;
    v.eyes.look_x = -v.eyes.look_x;
    std::mem::swap(&mut v.fx.impact_l, &mut v.fx.impact_r);
    v
}

fn head_shake(q: &mut CatPose, v: f64, r: f64, g: f64, c: f64) {
    if v <= r || v >= g {
        return;
    }
    let w = (v - r) / (g - r);
    let l = (PI * w).sin().powf(1.2);
    let p = tsin(c * w);
    let ea = tsin(c * w - 0.16);
    q.head.roll += 15.0 * DEG * l * p;
    q.head.yaw += 13.0 * DEG * l * p;
    q.ear_l.splay += 20.0 * DEG * l * (0.6 - ea);
    q.ear_r.splay += 20.0 * DEG * l * (0.6 + ea);
    q.chest.roll += 4.0 * DEG * l * tsin(c * w - 0.1);
    q.tail.curl_side -= 14.0 * DEG * l * tsin(c * w - 0.3);
    q.eyes.open *= 1.0 - 0.95 * ss(0.0, 0.2, w) * (1.0 - ss(0.8, 1.0, w));
}

struct StepSample {
    z: f64,
    y: f64,
    curl: f64,
    swing: f64,
}

fn gait_leg(mut q: f64, stride: f64, duty: f64, lift_h: f64) -> StepSample {
    q = frac(q);
    let c = stride * duty * 0.5;
    if q < duty {
        return StepSample { z: c - stride * q, y: 0.0, curl: 0.0, swing: 0.0 };
    }
    let w = (q - duty) / (1.0 - duty);
    let l = 1.0 - duty;
    let p = -stride * l;
    let w2 = w * w;
    let w3 = w2 * w;
    let z = (2.0 * w3 - 3.0 * w2 + 1.0) * (-c)
        + (w3 - 2.0 * w2 + w) * p
        + (3.0 * w2 - 2.0 * w3) * c
        + (w3 - w2) * p;
    let y = lift_h * (PI * w.powf(0.85)).sin().powf(1.25);
    let curl = (PI * w.powf(0.7)).sin().powf(2.0);
    StepSample { z, y, curl, swing: (PI * w).sin() }
}

fn turn_steps(q: &mut CatPose, v: f64, r: f64, g: f64, c: f64, w: f64) {
    const PHASES: [f64; 4] = [0.0, 0.5, 0.54, 0.04];
    for (i, &ph) in PHASES.iter().enumerate() {
        let ea = frac(v / r - ph);
        let leg = q.leg_mut(i);
        let ia;
        let mut z_a = 0.0;
        let mut rq = 0.0;
        if ea < g {
            ia = r * (g * 0.5 - ea);
        } else {
            let wa = (ea - g) / (1.0 - g);
            ia = r * g * (ss(0.0, 1.0, wa) - 0.5);
            z_a = (PI * wa).sin();
            rq = z_a * z_a;
        }
        let ia = ia * w;
        let ox = leg.x;
        let oz = leg.z;
        leg.x = ox * ia.cos() + oz * ia.sin();
        leg.z = oz * ia.cos() - ox * ia.sin();
        leg.y += c * w * z_a;
        leg.curl = leg.curl.max(0.9 * w * rq);
    }
}

fn make_paw_seq(base: &CatPose, wide: bool) -> ClipSeq {
    let mut r = *base;
    if wide {
        r.root.yaw = 24.0 * DEG;
        r.pelvis.x = 0.0;
        r.pelvis.y = 21.0;
        r.pelvis.z = -13.0;
        r.chest.x = -4.0;
        r.chest.y = 36.0;
        r.chest.z = 7.0;
        r.chest.roll = 10.0 * DEG;
        r.head.x = -9.0;
        r.head.y = 57.0;
        r.head.z = 14.0;
        r.head.yaw = 2.0 * DEG;
        r.head.pitch = 2.0 * DEG;
        r.head.roll = -16.0 * DEG;
        r.leg_fl = Leg { x: 38.0, y: 55.0, z: 10.0, curl: 0.1 };
    } else {
        r.root.yaw = 0.0;
        r.pelvis.x = 0.0;
        r.pelvis.y = 21.0;
        r.pelvis.z = -15.0;
        r.chest.x = -4.0;
        r.chest.y = 36.0;
        r.chest.z = 2.0;
        r.chest.roll = 10.0 * DEG;
        r.head.x = -9.0;
        r.head.y = 57.0;
        r.head.z = 6.0;
        r.head.yaw = 4.0 * DEG;
        r.head.pitch = 2.0 * DEG;
        r.head.roll = -14.0 * DEG;
        r.leg_fl = Leg { x: 27.0, y: 47.0, z: 26.0, curl: 0.15 };
    }
    r.leg_fr.z = 16.0;
    r.ear_l.pitch = 10.0 * DEG;
    r.ear_r.pitch = 10.0 * DEG;
    r.tail.side = -10.0 * DEG;
    r.tail.curl_side = -24.0 * DEG;

    let mut g = *base;
    g.pelvis.x = 0.0;
    g.pelvis.y = 26.5;
    g.pelvis.z = -12.0;
    g.chest.x = 2.0;
    g.chest.y = 20.5;
    g.chest.z = 18.0;
    g.chest.roll = 7.0 * DEG;
    g.head.x = 0.0;
    g.head.y = 39.0;
    g.head.z = 25.0;
    g.head.yaw = 6.0 * DEG;
    g.head.pitch = 14.0 * DEG;
    g.head.roll = 5.0 * DEG;
    g.leg_fl = Leg { x: CatClips::REACH_X, y: 0.0, z: CatClips::REACH_Z, curl: 0.0 };
    g.leg_fr.z = 16.0;
    g.ear_l.pitch = 24.0 * DEG;
    g.ear_l.splay = 6.0 * DEG;
    g.ear_r.pitch = 24.0 * DEG;
    g.ear_r.splay = 6.0 * DEG;
    g.tail.lift = 60.0 * DEG;
    g.tail.side = 4.0 * DEG;
    g.tail.curl_side = 4.0 * DEG;

    let mut c = g;
    c.chest.y = 19.8;
    c.head.y = 38.0;
    c.leg_fl.z = CatClips::REACH_Z + 0.6;

    let mut w = *base;
    w.chest.y = 28.0;
    w.chest.z = 14.5;
    w.head.y = 50.0;
    w.head.z = 23.5;
    w.head.pitch = 4.0 * DEG;
    w.leg_fl = Leg { x: 9.0, y: 7.0, z: 25.0, curl: 0.5 };

    ClipSeq::build(
        &[
            Keyframe::new(0.0, *base),
            Keyframe::new(0.24, r),
            Keyframe::hit(CatClips::PAW_HIT, g),
            Keyframe::new(0.55, c),
            Keyframe::new(0.76, w),
            Keyframe::new(1.0, *base),
        ],
        LagCfg { head: 0.0, ear_l: 0.03, ear_r: 0.03, tail: 0.07 },
    )
}

impl CatClips {
    pub const PAW_HIT: f64 = 0.4;
    pub const REACH_X: f64 = 5.0;
    pub const REACH_Z: f64 = 40.0;
    pub const WALK_STRIDE: f64 = 40.0;
    pub const WALK_DUTY: f64 = 0.62;
    pub const RUN_STRIDE: f64 = 100.0;
    pub const RUN_DUTY: f64 = 0.27;
    pub const MEOW_UP: f64 = 0.17;
    pub const MEOW_DOWN: f64 = 0.72;
    pub const MEOW_END: f64 = 0.95;

    pub fn instance() -> &'static CatClips {
        static INST: OnceLock<CatClips> = OnceLock::new();
        INST.get_or_init(CatClips::new)
    }

    pub fn meta(&self, id: ClipId) -> &ClipMeta {
        &self.metas[id as usize]
    }

    pub fn meow_at(q: f64) -> f64 {
        ss(0.03, Self::MEOW_UP, q) * (1.0 - ss(Self::MEOW_DOWN, Self::MEOW_END, q))
            - 0.16 * bump(q, 0.03, 0.05)
    }

    pub fn scream(q: &mut CatPose, v: f64, r: f64, g: f64) {
        let c = v * (0.6 + 0.4 * r);
        let w = clamp01(v);
        let l = v.max(0.0) * r;
        q.pelvis.y += -1.5 * c;
        q.chest.y += 3.0 * c;
        q.chest.z += 1.5 * c;
        q.head.y += 6.0 * c;
        q.head.z += 3.0 * c;
        q.head.pitch += -19.0 * DEG * c;
        q.ear_l.pitch += 20.0 * DEG * c;
        q.ear_l.splay += 16.0 * DEG * c;
        q.ear_r.pitch += 20.0 * DEG * c;
        q.ear_r.splay += 16.0 * DEG * c;
        q.tail.lift += 16.0 * DEG * c;
        q.tail.curl_up += -22.0 * DEG * c;

        q.mouth.open = q.mouth.open.max(w * (0.62 + 0.38 * r) * (1.0 + 0.07 * (g * 41.0).sin()));
        q.head.x += 0.5 * l * (g * 67.0).sin();
        q.head.roll += 1.6 * DEG * l * (g * 53.0).sin();
        q.eyes.happy = q.eyes.happy.max(ss(0.3, 0.7, v));
        q.fx.meow = q.fx.meow.max(w);
        q.fx.loud = r;
        q.fx.boil = ((g * 7.0).floor() as i32).rem_euclid(3) as f64;
    }

    pub fn eval(&self, id: ClipId, t: f64, yaw: f64, spin_dir: f64) -> CatPose {
        match id {
            ClipId::Idle => self.eval_idle(t),
            ClipId::Walk => self.eval_walk(t),
            ClipId::Run => self.eval_run(t),
            ClipId::Sit => self.eval_sit(t),
            ClipId::Loading => self.eval_loading(t),
            ClipId::LieDown => self.eval_lie_down(t),
            ClipId::Sleep => self.eval_sleep(t),
            ClipId::Wake => self.eval_wake(t),
            ClipId::PawLeft => self.eval_paw_left(t, yaw),
            ClipId::PawRight => self.eval_paw_right(t, yaw),
            ClipId::PawBoth => self.eval_paw_both(t, yaw),
            ClipId::SpinFall => self.eval_spin_fall(t, spin_dir),
            ClipId::Purr360 => self.eval_purr360(t),
            ClipId::Stretch => self.eval_stretch_at(t, 0.0),
            ClipId::Meow => self.eval_meow_clip(t),
            ClipId::Roll => self.eval_roll(t),
            ClipId::PounceWiggle => self.eval_pounce_wiggle(t),
            ClipId::BigStretch => self.eval_big_stretch(t),
            ClipId::HeadShake => self.eval_head_shake(t),
            ClipId::GroomPaw => self.eval_groom_paw(t),
            ClipId::TailChase => self.eval_tail_chase(t),
            ClipId::WallStretch => self.eval_wall_stretch(t, yaw),
        }
    }

    pub fn eval_stretch_at(&self, q: f64, height: f64) -> CatPose {
        let r = clamp01(height / 34.0);
        let g = 0.5 - 0.5 * tcos(2.0 * q);
        let c = 0.5 - 0.5 * tcos(q);
        let mut w = self.idle0;
        w.pelvis.x = 0.0;
        w.pelvis.y = 32.0 - 2.0 * r;
        w.pelvis.z = -20.0 - 1.5 * c;
        w.chest.x = 0.0;
        w.chest.y = 15.5 + 8.0 * r + 0.6 * g;
        w.chest.z = 11.0 - c;
        w.head.x = 0.0;
        w.head.y = 32.0 + 27.0 * r + 0.8 * g;
        w.head.z = 21.0 - 9.0 * r - c;
        w.head.yaw = 0.0;
        w.head.roll = 3.0 * DEG * tsin(q);
        w.head.pitch = (4.0 - 2.0 * r) * DEG;
        w.ear_l.pitch = 14.0 * DEG;
        w.ear_l.splay = 8.0 * DEG;
        w.ear_r.pitch = 14.0 * DEG;
        w.ear_r.splay = 8.0 * DEG;
        w.tail.lift = 74.0 * DEG;
        w.tail.curl_up = 34.0 * DEG;
        w.tail.side = 12.0 * DEG * tsin(q);
        w.tail.curl_side = 34.0 * DEG * tsin(q - 0.14);
        w.leg_fl = Leg { x: 6.5 - r, y: height, z: Self::REACH_Z, curl: 0.0 };
        w.leg_fr = Leg { x: -(6.5 - r), y: height, z: Self::REACH_Z, curl: 0.0 };
        w.leg_bl.z = -22.0;
        w.leg_br.z = -22.0;
        w.eyes.open = 1.0 - bump(q, 0.5, 0.05);
        w
    }

    fn new() -> Self {
        let metas = [
            ClipMeta { id: ClipId::Idle, name: "idle", duration: 4.0, loop_: true, stride_length: 0.0, hit: 0.0, reach_x: 0.0, reach_z: 0.0 },
            ClipMeta { id: ClipId::Walk, name: "walk", duration: 0.72, loop_: true, stride_length: Self::WALK_STRIDE, hit: 0.0, reach_x: 0.0, reach_z: 0.0 },
            ClipMeta { id: ClipId::Run, name: "run", duration: 0.44, loop_: true, stride_length: Self::RUN_STRIDE, hit: 0.0, reach_x: 0.0, reach_z: 0.0 },
            ClipMeta { id: ClipId::Sit, name: "sit", duration: 4.0, loop_: true, stride_length: 0.0, hit: 0.0, reach_x: 0.0, reach_z: 0.0 },
            ClipMeta { id: ClipId::Loading, name: "loading", duration: 3.2, loop_: true, stride_length: 0.0, hit: 0.0, reach_x: 0.0, reach_z: 0.0 },
            ClipMeta { id: ClipId::LieDown, name: "lieDown", duration: 2.1, loop_: false, stride_length: 0.0, hit: 0.0, reach_x: 0.0, reach_z: 0.0 },
            ClipMeta { id: ClipId::Sleep, name: "sleep", duration: 3.6, loop_: true, stride_length: 0.0, hit: 0.0, reach_x: 0.0, reach_z: 0.0 },
            ClipMeta { id: ClipId::Wake, name: "wake", duration: 2.8, loop_: false, stride_length: 0.0, hit: 0.0, reach_x: 0.0, reach_z: 0.0 },
            ClipMeta { id: ClipId::PawLeft, name: "pawLeft", duration: 0.42, loop_: false, stride_length: 0.0, hit: Self::PAW_HIT, reach_x: Self::REACH_X, reach_z: Self::REACH_Z },
            ClipMeta { id: ClipId::PawRight, name: "pawRight", duration: 0.42, loop_: false, stride_length: 0.0, hit: Self::PAW_HIT, reach_x: -Self::REACH_X, reach_z: Self::REACH_Z },
            ClipMeta { id: ClipId::PawBoth, name: "pawBoth", duration: 0.52, loop_: false, stride_length: 0.0, hit: Self::PAW_HIT, reach_x: 0.0, reach_z: Self::REACH_Z },
            ClipMeta { id: ClipId::SpinFall, name: "spinFall", duration: 3.6, loop_: false, stride_length: 0.0, hit: 0.0, reach_x: 0.0, reach_z: 0.0 },
            ClipMeta { id: ClipId::Purr360, name: "purr360", duration: 2.6, loop_: false, stride_length: 0.0, hit: 0.0, reach_x: 0.0, reach_z: 0.0 },
            ClipMeta { id: ClipId::Stretch, name: "stretch", duration: 2.8, loop_: true, stride_length: 0.0, hit: 0.0, reach_x: 0.0, reach_z: 0.0 },
            ClipMeta { id: ClipId::Meow, name: "meow", duration: 1.1, loop_: false, stride_length: 0.0, hit: 0.0, reach_x: 0.0, reach_z: 0.0 },
            ClipMeta { id: ClipId::Roll, name: "roll", duration: 0.64, loop_: true, stride_length: 0.0, hit: 0.0, reach_x: 0.0, reach_z: 0.0 },
            ClipMeta { id: ClipId::PounceWiggle, name: "pounceWiggle", duration: 0.68, loop_: false, stride_length: 0.0, hit: 0.0, reach_x: 0.0, reach_z: 0.0 },
            ClipMeta { id: ClipId::BigStretch, name: "bigStretch", duration: 1.05, loop_: false, stride_length: 0.0, hit: 0.0, reach_x: 0.0, reach_z: 0.0 },
            ClipMeta { id: ClipId::HeadShake, name: "headShake", duration: 0.45, loop_: false, stride_length: 0.0, hit: 0.0, reach_x: 0.0, reach_z: 0.0 },
            ClipMeta { id: ClipId::GroomPaw, name: "groomPaw", duration: 2.1, loop_: false, stride_length: 0.0, hit: 0.0, reach_x: 0.0, reach_z: 0.0 },
            ClipMeta { id: ClipId::TailChase, name: "tailChase", duration: 1.65, loop_: false, stride_length: 0.0, hit: 0.0, reach_x: 0.0, reach_z: 0.0 },
            ClipMeta { id: ClipId::WallStretch, name: "wallStretch", duration: 4.60, loop_: false, stride_length: 0.0, hit: 0.0, reach_x: 0.0, reach_z: 0.0 },
        ];

        let mut yq = stand_base();
        yq.tail.lift = 50.0 * DEG;
        yq.tail.curl_up = 55.0 * DEG;
        yq.tail.side = 0.0;
        yq.tail.curl_side = 0.0;

        let eval_idle_from = |base: &CatPose, q: f64| -> CatPose {
            let mut v = *base;
            let r = 0.5 - 0.5 * tcos(2.0 * q);
            v.chest.y += 0.9 * r;
            v.pelvis.y += 0.5 * r;
            v.head.y += 1.4 * (0.5 - 0.5 * tcos(2.0 * q - 0.08));
            v.head.x += 0.9 * tsin(q);
            v.head.yaw += 6.0 * DEG * bump(q, 0.62, 0.2);
            v.head.roll += 4.0 * DEG * bump(q, 0.62, 0.22);
            v.pelvis.x += 0.7 * tsin(q);
            v.chest.x += 0.7 * tsin(q);
            v.tail.side += 14.0 * DEG * tsin(q);
            v.tail.curl_side += 30.0 * DEG * tsin(q - 0.14);
            v.tail.curl_up += 8.0 * DEG * tsin(2.0 * q - 0.2);
            v.eyes.open = 1.0 - bump(q, 0.3, 0.035);
            let g = bump(q, 0.545, 0.022) + 0.7 * bump(q, 0.6, 0.022);
            v.ear_l.splay += 24.0 * DEG * g;
            v.ear_l.pitch += 14.0 * DEG * g;
            v
        };
        let idle0 = eval_idle_from(&yq, 0.0);

        let mut sit_base = CatPose::rest();
        sit_base.pelvis.y = 14.0;
        sit_base.pelvis.z = -6.0;
        sit_base.chest.y = 33.0;
        sit_base.chest.z = 3.5;
        sit_base.head.y = 62.5;
        sit_base.head.z = 12.0;
        sit_base.head.yaw = 0.47;
        sit_base.head.roll = 0.15;
        sit_base.head.pitch = -0.04;
        sit_base.leg_fl.x = 7.5;
        sit_base.leg_fl.z = 18.0;
        sit_base.leg_fr.x = -7.5;
        sit_base.leg_fr.z = 18.0;
        sit_base.leg_bl.x = 16.0;
        sit_base.leg_bl.z = 8.0;
        sit_base.leg_br.x = -16.0;
        sit_base.leg_br.z = 8.0;
        sit_base.tail.lift = 0.0;
        sit_base.tail.side = 2.35;
        sit_base.tail.curl_up = 0.0;
        sit_base.tail.curl_side = -2.1;

        let mut sleep_base = CatPose::rest();
        sleep_base.pelvis.x = 6.0;
        sleep_base.pelvis.y = 12.0;
        sleep_base.pelvis.z = -15.0;
        sleep_base.chest.x = -2.0;
        sleep_base.chest.y = 12.0;
        sleep_base.chest.z = 5.0;
        sleep_base.head.x = 4.0;
        sleep_base.head.y = 14.0;
        sleep_base.head.z = 22.0;
        sleep_base.head.yaw = 52.0 * DEG;
        sleep_base.head.pitch = 10.0 * DEG;
        sleep_base.head.roll = 14.0 * DEG;
        sleep_base.ear_l = Ear { pitch: 8.0 * DEG, splay: 6.0 * DEG };
        sleep_base.ear_r = Ear { pitch: 8.0 * DEG, splay: 4.0 * DEG };
        sleep_base.leg_fl = Leg { x: 13.0, y: 0.0, z: 9.0, curl: 1.0 };
        sleep_base.leg_fr = Leg { x: -4.0, y: 0.0, z: 16.0, curl: 1.0 };
        sleep_base.leg_bl = Leg { x: 17.0, y: 0.0, z: 1.0, curl: 0.6 };
        sleep_base.leg_br = Leg { x: -9.0, y: 0.0, z: -10.0, curl: 0.6 };
        sleep_base.tail.lift = -10.0 * DEG;
        sleep_base.tail.side = 84.0 * DEG;
        sleep_base.tail.curl_up = 0.0;
        sleep_base.tail.curl_side = 140.0 * DEG;
        sleep_base.eyes.open = 0.0;
        sleep_base.shadow.scale = 1.05;

        let mut sleep0 = sleep_base;
        sleep0.fx.zzz = 1.0;
        sleep0.fx.phase = 0.0;

        // lieDown sequence
        let mut k1 = sit_base;
        k1.eyes.open = 1.0;
        k1.head.pitch = 3.0 * DEG;
        let mut k2 = k1;
        k2.head.y = 61.0;
        let mut k3 = sit_base;
        k3.pelvis.y = 11.0;
        k3.pelvis.z = -12.0;
        k3.chest.y = 12.0;
        k3.chest.z = 6.0;
        k3.head.y = 32.0;
        k3.head.z = 16.0;
        k3.head.pitch = 6.0 * DEG;
        k3.head.yaw = 8.0 * DEG;
        k3.leg_fl.x = 8.0;
        k3.leg_fl.z = 24.0;
        k3.leg_fr.x = -8.0;
        k3.leg_fr.z = 24.0;
        k3.leg_bl.x = 13.0;
        k3.leg_bl.z = -5.0;
        k3.leg_br.x = -12.0;
        k3.leg_br.z = -6.0;
        k3.tail.side = 112.0 * DEG;
        k3.tail.curl_side = 0.0;
        k3.eyes.open = 0.78;
        let mut k4 = sleep_base;
        k4.pelvis.y = 13.0;
        k4.chest.y = 13.0;
        k4.head.y = 22.0;
        k4.head.x = 5.0;
        k4.head.z = 21.0;
        k4.head.yaw = 36.0 * DEG;
        k4.head.roll = 5.0 * DEG;
        k4.head.pitch = 2.0 * DEG;
        k4.leg_fl.z = 19.0;
        k4.leg_fl.curl = 0.6;
        k4.leg_fr.z = 19.0;
        k4.leg_fr.curl = 0.6;
        k4.tail.curl_side = 100.0 * DEG;
        k4.eyes.open = 0.08;
        let mut k5 = sleep0;
        k5.root.squash = 0.95;
        k5.head.y = 13.2;
        k5.fx.zzz = 0.0;
        let lie_down_seq = ClipSeq::build(
            &[
                Keyframe::new(0.0, idle0),
                Keyframe::new(0.26, k1),
                Keyframe::new(0.36, k2),
                Keyframe::new(0.58, k3),
                Keyframe::new(0.78, k4),
                Keyframe::new(0.9, k5),
                Keyframe::new(1.0, sleep0),
            ],
            LagCfg { head: 0.02, ear_l: 0.03, ear_r: 0.03, tail: 0.05 },
        );

        // wake sequence
        let mut w1 = sleep_base;
        w1.head.y = 24.0;
        w1.head.x = 8.0;
        w1.head.yaw = 26.0 * DEG;
        w1.head.roll = 4.0 * DEG;
        w1.head.pitch = 0.0;
        w1.eyes.open = 0.55;
        w1.fx.zzz = 0.0;
        let mut w2 = w1;
        w2.head.y = 24.6;
        let mut w3 = idle0;
        w3.pelvis.y = 21.0;
        w3.pelvis.z = -14.0;
        w3.chest.y = 19.0;
        w3.chest.z = 7.0;
        w3.head.y = 40.0;
        w3.head.z = 18.0;
        w3.head.pitch = 4.0 * DEG;
        w3.leg_fl.z = 20.0;
        w3.leg_fr.z = 20.0;
        w3.tail.lift = 30.0 * DEG;
        w3.tail.side = 20.0 * DEG;
        w3.tail.curl_side = 30.0 * DEG;
        w3.eyes.open = 0.6;
        let mut w4 = idle0;
        w4.pelvis.y = 32.0;
        w4.pelvis.z = -18.0;
        w4.chest.y = 13.0;
        w4.chest.z = 7.0;
        w4.head.y = 27.0;
        w4.head.z = 21.0;
        w4.head.pitch = -8.0 * DEG;
        w4.leg_fl.x = 11.0;
        w4.leg_fl.z = 38.0;
        w4.leg_fr.x = -11.0;
        w4.leg_fr.z = 38.0;
        w4.leg_bl.x = 11.0;
        w4.leg_bl.z = -18.0;
        w4.leg_br.x = -11.0;
        w4.leg_br.z = -18.0;
        w4.ear_l = Ear { pitch: 13.0 * DEG, splay: 10.0 * DEG };
        w4.ear_r = Ear { pitch: 13.0 * DEG, splay: 10.0 * DEG };
        w4.tail.lift = 88.0 * DEG;
        w4.tail.curl_up = 55.0 * DEG;
        w4.eyes.open = 0.0;
        let mut w5 = w4;
        w5.pelvis.y = 33.5;
        w5.pelvis.z = -19.0;
        w5.chest.y = 11.5;
        w5.head.y = 25.0;
        w5.head.pitch = -14.0 * DEG;
        w5.leg_fl.z = 40.0;
        w5.leg_fr.z = 40.0;
        w5.tail.lift = 96.0 * DEG;
        w5.tail.curl_up = 40.0 * DEG;
        let mut w6 = idle0;
        w6.pelvis.y = 27.0;
        w6.chest.y = 31.0;
        w6.chest.z = 15.0;
        w6.head.y = 55.0;
        w6.head.z = 24.0;
        w6.head.pitch = -3.0 * DEG;
        w6.eyes.open = 0.35;
        let wake_seq = ClipSeq::build(
            &[
                Keyframe::new(0.0, sleep0),
                Keyframe::new(0.13, w1),
                Keyframe::new(0.2, w2),
                Keyframe::new(0.34, w3),
                Keyframe::new(0.46, w4),
                Keyframe::new(0.6, w5),
                Keyframe::new(0.74, w6),
                Keyframe::new(0.9, idle0),
                Keyframe::new(1.0, idle0),
            ],
            LagCfg { head: 0.0, ear_l: 0.025, ear_r: 0.025, tail: 0.035 },
        );

        let paw_l_wide = make_paw_seq(&idle0, true);
        let paw_l_narrow = make_paw_seq(&idle0, false);
        let mir_idle = mirror_pose(&idle0);
        let paw_r_wide = make_paw_seq(&mir_idle, true);
        let paw_r_narrow = make_paw_seq(&mir_idle, false);

        // pawBoth
        let make_both = |mut base: CatPose, lf: Leg| -> CatPose {
            base.leg_fl = lf;
            base.leg_fr = Leg { x: -lf.x, ..lf };
            base
        };
        let mut b1 = idle0;
        b1.pelvis.y = 22.0;
        b1.pelvis.z = -15.0;
        b1.chest.y = 25.0;
        b1.chest.z = 9.0;
        b1.head.x = 0.0;
        b1.head.y = 46.0;
        b1.head.z = 19.0;
        b1.head.pitch = 6.0 * DEG;
        b1.ear_l.pitch = 8.0 * DEG;
        b1.ear_r.pitch = 8.0 * DEG;
        let b1 = make_both(b1, Leg { x: 11.0, y: 4.0, z: 19.0, curl: 0.5 });

        let mut b2 = idle0;
        b2.pelvis.x = 0.0;
        b2.pelvis.y = 21.0;
        b2.pelvis.z = -13.0;
        b2.chest.x = 0.0;
        b2.chest.y = 43.0;
        b2.chest.z = 0.0;
        b2.head.x = 0.0;
        b2.head.y = 65.0;
        b2.head.z = 6.0;
        b2.head.yaw = 0.0;
        b2.head.pitch = -4.0 * DEG;
        b2.head.roll = 0.0;
        b2.ear_l = Ear { pitch: 10.0 * DEG, splay: 8.0 * DEG };
        b2.ear_r = Ear { pitch: 10.0 * DEG, splay: 8.0 * DEG };
        b2.tail.lift = 25.0 * DEG;
        b2.tail.curl_up = 50.0 * DEG;
        b2.tail.side = 0.0;
        b2.tail.curl_side = 0.0;
        b2.eyes.open = 1.12;
        let b2 = make_both(b2, Leg { x: 39.0, y: 58.0, z: 9.0, curl: 0.1 });

        let mut b3 = idle0;
        b3.pelvis.x = 0.0;
        b3.pelvis.y = 28.0;
        b3.pelvis.z = -11.0;
        b3.chest.x = 0.0;
        b3.chest.y = 19.5;
        b3.chest.z = 18.0;
        b3.head.x = 0.0;
        b3.head.y = 37.0;
        b3.head.z = 26.0;
        b3.head.yaw = 0.0;
        b3.head.pitch = 16.0 * DEG;
        b3.head.roll = 0.0;
        b3.ear_l = Ear { pitch: 28.0 * DEG, splay: 10.0 * DEG };
        b3.ear_r = Ear { pitch: 28.0 * DEG, splay: 10.0 * DEG };
        b3.tail.lift = 72.0 * DEG;
        b3.tail.side = 0.0;
        b3.tail.curl_side = 0.0;
        let b3 = make_both(b3, Leg { x: 7.5, y: 0.0, z: Self::REACH_Z, curl: 0.0 });

        let mut b4 = b3;
        b4.chest.y = 18.6;
        b4.head.y = 35.5;

        let mut b5 = idle0;
        b5.chest.y = 28.0;
        b5.chest.z = 14.5;
        b5.head.x = 0.0;
        b5.head.y = 50.0;
        b5.head.z = 23.5;
        b5.head.pitch = 4.0 * DEG;
        let b5 = make_both(b5, Leg { x: 9.5, y: 6.0, z: 25.0, curl: 0.5 });

        let paw_both_seq = ClipSeq::build(
            &[
                Keyframe::new(0.0, idle0),
                Keyframe::new(0.07, b1),
                Keyframe::new(0.27, b2),
                Keyframe::hit(Self::PAW_HIT, b3),
                Keyframe::new(0.56, b4),
                Keyframe::new(0.78, b5),
                Keyframe::new(1.0, idle0),
            ],
            LagCfg { head: 0.0, ear_l: 0.03, ear_r: 0.03, tail: 0.07 },
        );

        // purr360
        let mut p1 = idle0;
        p1.chest.y = 27.0;
        p1.head.y = 49.0;
        p1.head.pitch = 6.0 * DEG;
        p1.pelvis.y = 26.0;
        p1.tail.lift = 60.0 * DEG;
        let mut p2 = idle0;
        p2.chest.y = 32.0;
        p2.chest.z = 14.0;
        p2.pelvis.y = 29.5;
        p2.head.y = 57.0;
        p2.head.z = 22.0;
        p2.head.pitch = -7.0 * DEG;
        p2.tail.lift = 90.0 * DEG;
        p2.tail.curl_up = 6.0 * DEG;
        let mut p3 = idle0;
        p3.chest.y = 28.5;
        p3.head.y = 51.0;
        let purr_seq = ClipSeq::build(
            &[
                Keyframe::new(0.0, idle0),
                Keyframe::new(0.07, p1),
                Keyframe::new(0.17, p2),
                Keyframe::new(0.84, p2),
                Keyframe::new(0.93, p3),
                Keyframe::new(1.0, idle0),
            ],
            LagCfg { head: 0.0, ear_l: 0.02, ear_r: 0.02, tail: 0.03 },
        );

        // spinFall table & sequence
        let mut spin_table = [0.0f64; 201];
        for i in 0..200 {
            let g = (i as f64 + 0.5) / 200.0;
            let v = (g / 0.14).min(1.0) * (1.0 - g).powf(0.75);
            spin_table[i + 1] = spin_table[i] + v;
        }
        let wide_legs = |mut p: CatPose| -> CatPose {
            p.leg_fl.x = 14.0;
            p.leg_fl.z = 19.0;
            p.leg_fr.x = -14.0;
            p.leg_fr.z = 19.0;
            p.leg_bl.x = 14.0;
            p.leg_bl.z = -19.0;
            p.leg_br.x = -14.0;
            p.leg_br.z = -19.0;
            p
        };
        let mut sv = idle0;
        sv.root.yaw = -26.0 * DEG;
        sv.chest.y = 22.0;
        sv.pelvis.y = 21.0;
        sv.head.y = 42.0;
        sv.head.yaw = -14.0 * DEG;
        sv.tail.side = -16.0 * DEG;
        sv.tail.curl_side = -34.0 * DEG;
        sv.ear_l.pitch = 8.0 * DEG;
        sv.ear_r.pitch = 8.0 * DEG;

        let mut sr = wide_legs(idle0);
        sr.chest.y = 26.0;
        sr.pelvis.y = 24.0;
        sr.head.y = 48.0;
        sr.head.pitch = -2.0 * DEG;
        sr.ear_l = Ear { pitch: 8.0 * DEG, splay: 14.0 * DEG };
        sr.ear_r = Ear { pitch: 8.0 * DEG, splay: 14.0 * DEG };
        sr.tail.lift = 24.0 * DEG;
        sr.tail.curl_up = 8.0 * DEG;
        sr.tail.side = 26.0 * DEG;
        sr.tail.curl_side = 82.0 * DEG;
        sr.eyes.dizzy = 0.7;

        let mut sg = wide_legs(idle0);
        sg.root.roll = -10.0 * DEG;
        sg.chest.x = 6.0;
        sg.chest.y = 24.0;
        sg.pelvis.x = 3.0;
        sg.pelvis.y = 22.0;
        sg.head.x = 12.0;
        sg.head.y = 44.0;
        sg.head.roll = -18.0 * DEG;
        sg.head.pitch = 4.0 * DEG;
        sg.tail.lift = 45.0 * DEG;
        sg.tail.side = 25.0 * DEG;
        sg.tail.curl_side = 60.0 * DEG;
        sg.eyes.dizzy = 1.0;
        sg.leg_fr = Leg { x: -14.0, y: 9.0, z: 21.0, curl: 0.3 };
        sg.leg_br.y = 4.0;

        let mut sc = wide_legs(idle0);
        sc.root.roll = 13.0 * DEG;
        sc.root.yaw = -10.0 * DEG;
        sc.chest.x = -6.0;
        sc.chest.y = 25.0;
        sc.pelvis.x = -4.0;
        sc.pelvis.y = 22.0;
        sc.head.x = -14.0;
        sc.head.y = 45.0;
        sc.head.roll = 20.0 * DEG;
        sc.head.pitch = -6.0 * DEG;
        sc.tail.lift = 60.0 * DEG;
        sc.tail.side = -20.0 * DEG;
        sc.tail.curl_side = -50.0 * DEG;
        sc.eyes.dizzy = 1.0;
        sc.leg_fl = Leg { x: 18.0, y: 17.0, z: 22.0, curl: 0.2 };
        sc.leg_bl.y = 9.0;
        sc.leg_bl.x = 17.0;

        let mut sw = idle0;
        sw.root.roll = 90.0 * DEG;
        sw.root.yaw = -30.0 * DEG;
        sw.root.x = 24.0;
        sw.root.z = 6.0;
        sw.root.y = 7.0;
        sw.chest.y = 25.0;
        sw.chest.z = 11.0;
        sw.pelvis.y = 25.0;
        sw.head.x = -2.0;
        sw.head.y = 38.0;
        sw.head.z = 27.0;
        sw.head.yaw = 8.0 * DEG;
        sw.head.pitch = 40.0 * DEG;
        sw.leg_fl = Leg { x: 12.0, y: -6.0, z: 18.0, curl: 0.0 };
        sw.leg_fr = Leg { x: -6.0, y: -8.0, z: 23.0, curl: 0.0 };
        sw.leg_bl = Leg { x: 12.0, y: -6.0, z: -18.0, curl: 0.0 };
        sw.leg_br = Leg { x: -6.0, y: -8.0, z: -23.0, curl: 0.0 };
        sw.tail.lift = 25.0 * DEG;
        sw.tail.side = -10.0 * DEG;
        sw.tail.curl_up = 25.0 * DEG;
        sw.tail.curl_side = 0.0;
        sw.eyes.dizzy = 1.0;

        let mut sl = sw;
        sl.root.roll = 150.0 * DEG;
        sl.root.yaw = -35.0 * DEG;
        sl.root.x = 12.0;
        sl.root.z = 9.0;
        sl.root.y = 9.0;
        sl.head.y = 34.0;
        sl.head.yaw = -25.0 * DEG;
        sl.head.pitch = 62.0 * DEG;
        sl.leg_fl = Leg { x: 24.0, y: -13.0, z: 13.0, curl: 0.0 };
        sl.leg_fr = Leg { x: -24.0, y: -9.0, z: 12.0, curl: 0.0 };
        sl.leg_bl = Leg { x: 26.0, y: -8.0, z: -22.0, curl: 0.0 };
        sl.leg_br = Leg { x: -18.0, y: -13.0, z: -22.0, curl: 0.0 };
        sl.tail.side = 0.0;
        sl.tail.curl_up = -20.0 * DEG;
        sl.tail.curl_side = -55.0 * DEG;

        let mut sp = sl;
        sp.root.roll = 162.0 * DEG;
        sp.root.y = 13.0;
        sp.head.pitch = 50.0 * DEG;
        sp.leg_fl = Leg { x: 28.0, y: -14.0, z: 18.0, curl: 0.0 };
        sp.leg_bl = Leg { x: 30.0, y: -8.0, z: -28.0, curl: 0.0 };
        sp.leg_fr.x = -23.0;
        sp.leg_fr.y = -10.0;
        sp.leg_br.x = -21.0;
        sp.leg_br.y = -14.0;
        sp.tail.curl_up = 20.0 * DEG;

        let mut sea = idle0;
        sea.root.roll = 34.0 * DEG;
        sea.root.yaw = -14.0 * DEG;
        sea.root.x = 8.0;
        sea.root.y = 3.0;
        sea.chest.y = 18.0;
        sea.pelvis.y = 17.0;
        sea.head.x = 5.0;
        sea.head.y = 37.0;
        sea.head.z = 21.0;
        sea.head.pitch = 14.0 * DEG;
        sea.head.roll = -16.0 * DEG;
        sea.eyes.dizzy = 0.5;
        sea.leg_fl.x = 15.0;
        sea.leg_fl.z = 20.0;
        sea.leg_fr.x = -6.0;
        sea.leg_fr.z = 17.0;
        sea.leg_bl.x = 14.0;
        sea.leg_br.x = -7.0;

        let mut sz = wide_legs(idle0);
        sz.chest.y = 25.0;
        sz.pelvis.y = 23.5;
        sz.head.y = 46.0;
        sz.head.pitch = 5.0 * DEG;

        let spin_seq = ClipSeq::build(
            &[
                Keyframe::new(0.0, idle0),
                Keyframe::new(0.05, sv),
                Keyframe::new(0.13, sr),
                Keyframe::new(0.34, sr),
                Keyframe::new(0.43, sg),
                Keyframe::new(0.51, sc),
                Keyframe::hit(0.57, sw),
                Keyframe::new(0.61, sp),
                Keyframe::new(0.65, sl),
                Keyframe::new(0.82, sl),
                Keyframe::new(0.885, sea),
                Keyframe::new(0.925, sz),
                Keyframe::new(1.0, idle0),
            ],
            LagCfg { head: 0.0, ear_l: 0.012, ear_r: 0.012, tail: 0.02 },
        );

        let mut roll_base = CatPose::rest();
        roll_base.root.pivot_y = 22.0;
        roll_base.pelvis.y = 18.0;
        roll_base.pelvis.z = -10.0;
        roll_base.chest.y = 26.0;
        roll_base.chest.z = 0.0;
        roll_base.head.y = 21.0;
        roll_base.head.z = 14.0;
        roll_base.head.pitch = 32.0 * DEG;
        roll_base.leg_fl = Leg { x: 7.0, y: 3.0, z: 6.0, curl: 1.0 };
        roll_base.leg_fr = Leg { x: -7.0, y: 3.0, z: 6.0, curl: 1.0 };
        roll_base.leg_bl = Leg { x: 9.0, y: 2.0, z: -2.0, curl: 1.0 };
        roll_base.leg_br = Leg { x: -9.0, y: 2.0, z: -2.0, curl: 1.0 };
        roll_base.tail.lift = -115.0 * DEG;
        roll_base.tail.curl_up = -120.0 * DEG;
        roll_base.tail.ground = 0.0;

        Self {
            metas,
            yq,
            idle0,
            sit_base,
            sleep_base,
            roll_base,
            lie_down_seq,
            wake_seq,
            paw_l_wide,
            paw_l_narrow,
            paw_r_wide,
            paw_r_narrow,
            paw_both_seq,
            purr_seq,
            spin_seq,
            spin_table,
        }
    }

    fn eval_idle(&self, q: f64) -> CatPose {
        let mut v = self.yq;
        let r = 0.5 - 0.5 * tcos(2.0 * q);
        v.chest.y += 0.9 * r;
        v.pelvis.y += 0.5 * r;
        v.head.y += 1.4 * (0.5 - 0.5 * tcos(2.0 * q - 0.08));
        v.head.x += 0.9 * tsin(q);
        v.head.yaw += 6.0 * DEG * bump(q, 0.62, 0.2);
        v.head.roll += 4.0 * DEG * bump(q, 0.62, 0.22);
        v.pelvis.x += 0.7 * tsin(q);
        v.chest.x += 0.7 * tsin(q);
        v.tail.side += 14.0 * DEG * tsin(q);
        v.tail.curl_side += 30.0 * DEG * tsin(q - 0.14);
        v.tail.curl_up += 8.0 * DEG * tsin(2.0 * q - 0.2);
        v.eyes.open = 1.0 - bump(q, 0.3, 0.035);
        let g = bump(q, 0.545, 0.022) + 0.7 * bump(q, 0.6, 0.022);
        v.ear_l.splay += 24.0 * DEG * g;
        v.ear_l.pitch += 14.0 * DEG * g;
        v
    }

    fn eval_walk(&self, q: f64) -> CatPose {
        let mut v = stand_base();
        const PHASES: [f64; 4] = [0.25, 0.75, 0.0, 0.5];
        for (i, &ph) in PHASES.iter().enumerate() {
            let is_front = i < 2;
            let side = if i % 2 == 0 { 1.0 } else { -1.0 };
            let g = gait_leg(q - ph, Self::WALK_STRIDE, Self::WALK_DUTY, if is_front { 10.5 } else { 9.0 });
            let w = v.leg_mut(i);
            w.z += g.z;
            w.y = g.y;
            w.curl = 0.8 * g.curl;
            w.x = side * (8.6 - 1.4 * g.swing);
        }
        v.pelvis.y = 27.4 + 1.3 * tcos(2.0 * q - 0.62);
        v.chest.y = 29.0 + 1.3 * tcos(2.0 * q - 0.62 - 0.5);
        v.pelvis.x = 1.6 * tcos(q - 0.31);
        v.chest.x = 1.4 * tcos(q - 0.56);
        v.pelvis.roll = 6.0 * DEG * tcos(q - 0.31);
        v.chest.roll = 5.0 * DEG * tcos(q - 0.56);
        v.head.y = 52.0 + 1.2 * tcos(2.0 * q - 1.28);
        v.head.z = 24.5 + 0.8 * tcos(2.0 * q - 0.3);
        v.head.x = 1.0 * tcos(q - 0.62);
        v.head.pitch = 3.0 * DEG + 2.2 * DEG * tcos(2.0 * q - 0.2);
        v.head.roll = -2.0 * DEG * tcos(q - 0.6);
        let ep = 5.0 * DEG + 3.0 * DEG * tcos(2.0 * q - 0.45);
        v.ear_l.pitch = ep;
        v.ear_r.pitch = ep;
        v.tail.lift = 48.0 * DEG + 4.0 * DEG * tcos(2.0 * q - 0.8);
        v.tail.curl_up = 62.0 * DEG + 9.0 * DEG * tcos(2.0 * q - 1.05);
        v.tail.side = 12.0 * DEG * tcos(q - 0.45);
        v.tail.curl_side = 30.0 * DEG * tcos(q - 0.68);
        v
    }

    fn eval_run(&self, q: f64) -> CatPose {
        let mut v = stand_base();
        let r = tcos(q - 0.36);
        let g = 0.5 + 0.5 * tcos(2.0 * q - 0.74);
        const PHASES: [f64; 4] = [0.51, 0.43, 0.0, 0.07];
        for (i, &ph) in PHASES.iter().enumerate() {
            let is_front = i < 2;
            let side = if i % 2 == 0 { 1.0 } else { -1.0 };
            let p = gait_leg(q - ph, Self::RUN_STRIDE, Self::RUN_DUTY, if is_front { 13.0 } else { 12.0 });
            let ea = v.leg_mut(i);
            ea.z = (if is_front { 22.0 } else { -16.0 }) + p.z;
            ea.y = p.y;
            ea.curl = 0.9 * p.curl;
            ea.x = side * if is_front { 7.5 } else { 9.0 };
        }
        v.pelvis.y = 26.0 + 4.0 * g + 4.5 * tcos(q - 0.86);
        v.chest.y = 27.0 + 4.0 * g + 4.5 * tcos(q - 0.3);
        v.pelvis.z = -16.0 - 4.5 * r;
        v.chest.z = 14.0 + 5.0 * r;
        v.head.y = 47.0 + 4.0 * g + 2.6 * tcos(q - 0.36);
        v.head.z = 27.0 + 5.0 * r;
        v.head.pitch = 7.0 * DEG - 6.0 * DEG * tcos(q - 0.42);
        let ep = 18.0 * DEG + 7.0 * DEG * tcos(q - 0.62);
        v.ear_l.pitch = ep;
        v.ear_r.pitch = ep;
        v.ear_l.splay = 6.0 * DEG;
        v.ear_r.splay = 6.0 * DEG;
        v.tail.lift = 20.0 * DEG + 13.0 * DEG * tcos(q - 0.16);
        v.tail.curl_up = 12.0 * DEG + 28.0 * DEG * tcos(q - 0.42);
        v.tail.side = 5.0 * DEG * tsin(q);
        v.tail.curl_side = 10.0 * DEG * tsin(q - 0.15);
        v.tail.wave = 0.1;
        v.tail.phase = -TAU * q;
        v.shadow.scale = 1.0 - 0.1 * g;
        v.shadow.alpha = 1.0 - 0.15 * g;
        v
    }

    fn eval_sit(&self, q: f64) -> CatPose {
        let mut v = self.sit_base;
        let r = 0.5 - 0.5 * tcos(2.0 * q);
        v.chest.y += 0.9 * r;
        v.head.y += 1.3 * (0.5 - 0.5 * tcos(2.0 * q - 0.08));
        v.head.x += 0.5 * tsin(q);
        v.head.roll += 3.0 * DEG * tsin(q);
        v.tail.curl_side += 16.0 * DEG * tsin(q - 0.1);
        v.tail.side += 4.0 * DEG * tsin(q);
        v.tail.curl_up += 14.0 * DEG * bump(q, 0.55, 0.13);
        v.eyes.open = 1.0 - bump(q, 0.4, 0.035);
        let g = bump(q, 0.7, 0.025);
        v.ear_r.splay += 22.0 * DEG * g;
        v.ear_r.pitch += 12.0 * DEG * g;
        v
    }

    fn eval_loading(&self, q: f64) -> CatPose {
        let mut v = self.sit_base;
        let r = 0.5 - 0.5 * tcos(2.0 * q);
        v.chest.y += 0.8 * r;
        v.head.y += 1.3 * (0.5 - 0.5 * tcos(2.0 * q - 0.08));
        let g = win(q, 0.12, 0.46, 0.09);
        let c = win(q, 0.58, 0.92, 0.09);
        v.head.roll += 9.0 * DEG * g - 8.0 * DEG * c;
        v.head.x += 1.6 * g - 1.4 * c;
        v.ear_l.splay += 5.0 * DEG * g;
        v.ear_r.splay += 5.0 * DEG * c;
        v.eyes.look_x = 0.0;
        v.eyes.open = 1.0 - bump(q, 0.53, 0.03);
        v.tail.curl_side += 16.0 * DEG * tsin(q - 0.1);
        v.tail.side += 4.0 * DEG * tsin(q);
        v.spinner.alpha = 1.0;
        v.spinner.phase = frac(0.75 + 4.0 * q);
        v
    }

    fn eval_sleep(&self, q: f64) -> CatPose {
        let mut v = self.sleep_base;
        let r = 0.5 - 0.5 * tcos(q);
        v.root.squash = 1.0 + 0.035 * r;
        v.chest.y += 1.3 * r;
        v.pelvis.y += 1.0 * r;
        v.head.y += 0.7 * (0.5 - 0.5 * tcos(q - 0.08));
        v.tail.curl_side += 5.0 * DEG * r;
        let g = bump(q, 0.72, 0.03) + 0.6 * bump(q, 0.79, 0.03);
        v.ear_l.splay += 14.0 * DEG * g;
        v.fx.zzz = 1.0;
        v.fx.phase = q;
        v
    }

    fn eval_lie_down(&self, q: f64) -> CatPose {
        let mut v = self.lie_down_seq.eval(q);
        v.eyes.open *= 1.0 - bump(q, 0.33, 0.045);
        v.leg_bl.y += 3.5 * bump(q, 0.12, 0.07);
        v.leg_br.y += 3.5 * bump(q, 0.19, 0.07);
        v.leg_fl.y += 3.0 * bump(q, 0.43, 0.05);
        v.leg_fr.y += 3.0 * bump(q, 0.5, 0.05);
        v.fx.zzz = ss(0.92, 1.0, q);
        v.fx.phase = 0.0;
        v
    }

    fn eval_wake(&self, q: f64) -> CatPose {
        let mut v = self.wake_seq.eval(q);
        v.fx.zzz = 1.0 - ss(0.0, 0.09, q);
        v.fx.phase = 0.0;
        v.leg_fl.y += 4.0 * bump(q, 0.27, 0.05) + 3.0 * bump(q, 0.4, 0.05) + 5.0 * bump(q, 0.66, 0.05);
        v.leg_fr.y += 4.0 * bump(q, 0.31, 0.05) + 3.0 * bump(q, 0.43, 0.05) + 5.0 * bump(q, 0.7, 0.05);
        let r = win(q, 0.44, 0.62, 0.05) * (q * 230.0).sin();
        v.tail.curl_side += 8.0 * DEG * r;
        head_shake(&mut v, q, 0.76, 0.93, 3.5);
        v.eyes.open *= 1.0 - bump(q, 0.17, 0.03);
        v
    }

    fn eval_paw_side(&self, q: f64, blend: f64, side: i32) -> CatPose {
        let mut g = if side > 0 {
            CatPose::lerp(&self.paw_l_narrow.eval(q), &self.paw_l_wide.eval(q), blend)
        } else {
            CatPose::lerp(&self.paw_r_narrow.eval(q), &self.paw_r_wide.eval(q), blend)
        };
        let (w, c) = g.root.yaw.sin_cos();
        for idx in [1usize, 2, 3] {
            let p = g.leg_mut(idx);
            let ox = p.x;
            let oz = p.z;
            p.x = ox * c - oz * w;
            p.z = oz * c + ox * w;
        }
        g.fx.impact_l = if q < Self::PAW_HIT {
            0.0
        } else {
            clamp01(1.0 - (q - Self::PAW_HIT) / 0.36).powf(1.4)
        };
        if q >= Self::PAW_HIT {
            g.fx.phase = if q < 1.0 { clamp01((q - Self::PAW_HIT) / 0.36) } else { 0.0 };
        }
        if side > 0 { g } else { mirror_pose(&g) }
    }

    fn eval_paw_left(&self, q: f64, yaw: f64) -> CatPose {
        let blend = ss(-0.6, 0.6, -yaw.sin()).max(ss(-0.1, 0.6, -yaw.cos()));
        self.eval_paw_side(q, blend, 1)
    }

    fn eval_paw_right(&self, q: f64, yaw: f64) -> CatPose {
        let blend = ss(-0.6, 0.6, yaw.sin()).max(ss(-0.1, 0.6, -yaw.cos()));
        self.eval_paw_side(q, blend, -1)
    }

    fn eval_paw_both(&self, q: f64, yaw: f64) -> CatPose {
        let mut r = self.paw_both_seq.eval(q);
        let g = -38.0 * DEG * yaw.sin() * ss(0.04, 0.24, q) * (1.0 - ss(0.28, Self::PAW_HIT, q));
        r.root.yaw += g;
        let (sn, cs) = g.sin_cos();
        for idx in [2usize, 3] {
            let w = r.leg_mut(idx);
            let ox = w.x;
            let oz = w.z;
            w.x = ox * cs - oz * sn;
            w.z = oz * cs + ox * sn;
        }
        let imp = if q < Self::PAW_HIT {
            0.0
        } else {
            clamp01(1.0 - (q - Self::PAW_HIT) / 0.36).powf(1.4)
        };
        r.fx.impact_l = imp;
        r.fx.impact_r = imp;
        if q >= Self::PAW_HIT {
            r.fx.phase = if q < 1.0 { clamp01((q - Self::PAW_HIT) / 0.36) } else { 0.0 };
        }
        r
    }

    fn eval_purr360(&self, q: f64) -> CatPose {
        let mut v = self.purr_seq.eval(q);
        let r = win(q, 0.07, 0.95, 0.1);
        let g = clamp01((q - 0.09) / 0.8);
        let c = 0.16;
        let w = TAU
            * (if g < c {
                g * g / (2.0 * c)
            } else if g > 1.0 - c {
                1.0 - c - (1.0 - g) * (1.0 - g) / (2.0 * c)
            } else {
                g - c * 0.5
            })
            / (1.0 - c);
        v.root.yaw = if q >= 0.89 { TAU } else { w };
        let l = 6.0;
        let yaw_now = v.root.yaw;
        let p = yaw_now / TAU * l;
        turn_steps(&mut v, yaw_now, TAU / l, 0.56, 12.0, win(q, 0.08, 0.92, 0.07));
        let ea = 0.5 - 0.5 * tcos(2.0 * p - 0.05);
        v.chest.y += 1.9 * r * ea;
        v.pelvis.y += 1.6 * r * (0.5 - 0.5 * tcos(2.0 * p - 0.12));
        v.head.y += 2.0 * r * (0.5 - 0.5 * tcos(2.0 * p - 0.16));
        v.head.roll += 7.0 * DEG * r * tsin(p - 0.1);
        v.head.yaw += 14.0 * DEG * r;
        v.chest.roll += 4.0 * DEG * r * tsin(p);
        v.pelvis.roll -= 4.0 * DEG * r * tsin(p);
        v.tail.wave += 0.1 * r;
        v.tail.phase = -TAU * 9.0 * q;
        v.tail.curl_side += 9.0 * DEG * r * (TAU * 17.0 * q).sin() - 10.0 * DEG * r * win(q, 0.1, 0.9, 0.15);
        v.eyes.happy = ss(0.09, 0.14, q) * (1.0 - ss(0.9, 0.95, q));
        v.fx.purr = r;
        v.fx.hearts = win(q, 0.16, 0.97, 0.1);
        v.fx.phase = if q < 1.0 { frac(q * 2.0) } else { 0.0 };
        v
    }

    fn spin_angle(&self, g: f64) -> f64 {
        let c = clamp01((g - 0.05) / (0.4 - 0.05)) * 200.0;
        let w = (c.floor() as usize).min(199);
        3.0 * TAU * mix(self.spin_table[w], self.spin_table[w + 1], c - w as f64) / self.spin_table[200]
    }

    fn eval_spin_fall(&self, q: f64, spin_dir: f64) -> CatPose {
        let mut v = self.spin_seq.eval(q);
        {
            let rx = v.root.x;
            let rz = v.root.z;
            let (sn, cs) = v.root.roll.sin_cos();
            v.root.x = 0.0;
            v.root.z = 0.0;
            v.pelvis.x += rx * cs;
            v.pelvis.y -= rx * sn;
            v.pelvis.z += rz;
            v.chest.x += rx * cs;
            v.chest.y -= rx * sn;
            v.chest.z += rz;
            v.head.x += rx * cs;
            v.head.y -= rx * sn;
            v.head.z += rz;
            for i in 0..4 {
                let lg = v.leg_mut(i);
                lg.x += rx * cs;
                lg.y -= rx * sn;
                lg.z += rz;
            }
        }
        let r = clamp01((q - 0.05) / (0.4 - 0.05));
        let g = self.spin_angle(q);
        let c = win(q, 0.07, 0.43, 0.05);
        v.root.yaw += g;
        turn_steps(&mut v, g, TAU * 0.42, 0.5, 12.0, c);
        v.root.x += 3.5 * c * tsin(g / TAU);
        v.root.z += 3.5 * c * tcos(g / TAU);
        v.root.roll += 6.0 * DEG * c * tsin(r * 3.0);
        v.head.roll += 9.0 * DEG * c * tsin(r * 3.0 - 0.12);
        let w = win(q, 0.64, 0.85, 0.05);
        let l = (q - 0.64) / 0.115;
        v.leg_fl.z += 3.5 * w * tsin(l);
        v.leg_bl.z += 3.0 * w * tsin(l - 0.3);
        v.leg_fr.z += 2.0 * w * tsin(l - 0.5);
        v.leg_br.y += 2.0 * w * tsin(l - 0.2);
        v.head.roll += 7.0 * DEG * w * tsin(l * 0.5);
        v.tail.curl_up += 24.0 * DEG * bump(q, 0.745, 0.05);
        v.eyes.dizzy = ss(0.12, 0.2, q) * (1.0 - ss(0.885, 0.9, q));
        head_shake(&mut v, q, 0.885, 0.985, 3.0);
        v.eyes.phase = if q < 0.92 { 3.0 * q * TAU } else { 0.0 };
        v.fx.stars = ss(0.52, 0.6, q) * (1.0 - ss(0.85, 0.9, q));
        v.fx.phase = if q < 0.95 { frac(q * 3.0) } else { 0.0 };
        if spin_dir < 0.0 {
            v = mirror_pose(&v);
            v.eyes.phase = -v.eyes.phase;
        }
        v
    }

    fn eval_meow_clip(&self, q: f64) -> CatPose {
        let mut p = self.idle0;
        Self::scream(&mut p, Self::meow_at(q), 1.0, q * 1.1);
        p
    }

    fn eval_roll(&self, q: f64) -> CatPose {
        let mut v = self.roll_base;
        let r = TAU * q;
        v.root.pitch = r;
        let g = (0.5 + 0.5 * (r - 130.0 * DEG).cos()).powf(1.5);
        let ep = (10.0 + 85.0 * g) * DEG;
        v.ear_l.pitch = ep;
        v.ear_r.pitch = ep;
        v.root.y = 2.0 * g;
        v.shadow.scale = 1.0 - 0.06 * g;
        v
    }

    fn eval_pounce_wiggle(&self, q: f64) -> CatPose {
        let mut p = self.idle0;
        let crouch = ss(0.0, 0.16, q) * (1.0 - ss(0.90, 1.0, q));
        let wig_env = win(q, 0.12, 0.88, 0.10);
        let w_phase = clamp((q - 0.12) / 0.76, 0.0, 1.0).powf(1.15);
        let wig = (w_phase * 3.5 * TAU).sin() * wig_env;
        let spring_load = ss(0.82, 0.96, q) * (1.0 - ss(0.96, 1.0, q));
        p.chest.y = mix(p.chest.y, 13.0, crouch) - 2.0 * spring_load;
        p.chest.z = mix(p.chest.z, 16.5, crouch) - 2.5 * spring_load;
        p.pelvis.y = mix(p.pelvis.y, 35.0, crouch) - 3.0 * spring_load;
        p.pelvis.z = mix(p.pelvis.z, -19.5, crouch) - 2.0 * spring_load;
        p.pelvis.x += wig * 7.2;
        p.pelvis.roll += wig * 20.0 * DEG;
        p.head.y = mix(p.head.y, 28.5, crouch);
        p.head.z = mix(p.head.z, 26.0, crouch);
        p.head.pitch = mix(p.head.pitch, -11.0 * DEG, crouch);
        p.ear_l.pitch = 20.0 * DEG * crouch;
        p.ear_r.pitch = 20.0 * DEG * crouch;
        p.ear_l.splay = 15.0 * DEG * crouch;
        p.ear_r.splay = 15.0 * DEG * crouch;
        p.leg_fl = Leg { x: 11.5, y: 0.0, z: 22.5, curl: 0.0 };
        p.leg_fr = Leg { x: -11.5, y: 0.0, z: 22.5, curl: 0.0 };
        p.leg_bl = Leg { x: 12.5 + wig * 2.0, y: wig.max(0.0) * 3.8, z: -19.5, curl: 0.0 };
        p.leg_br = Leg { x: -12.5 + wig * 2.0, y: (-wig).max(0.0) * 3.8, z: -19.5, curl: 0.0 };
        p.tail.lift = mix(p.tail.lift, 54.0 * DEG, crouch);
        p.tail.side = -wig * 42.0 * DEG;
        p.tail.curl_side = -wig * 36.0 * DEG;
        p.tail.curl_up = 28.0 * DEG;
        p.root.squash = 1.0 - 0.08 * spring_load;
        p.eyes.open = mix(1.0, 1.20, crouch);
        p
    }

    fn eval_big_stretch(&self, q: f64) -> CatPose {
        let mut p = self.idle0;
        let bow = win(q, 0.02, 0.56, 0.14);
        let arch = win(q, 0.52, 0.96, 0.15);
        p.chest.y += -13.0 * bow + 7.5 * arch;
        p.chest.z += 3.5 * bow - 3.0 * arch;
        p.pelvis.y += 8.0 * bow + 5.5 * arch;
        p.pelvis.z += -6.0 * bow + 4.5 * arch;
        p.head.y += -17.0 * bow + 3.0 * arch;
        p.head.z += 6.0 * bow - 3.5 * arch;
        p.head.pitch += -12.0 * DEG * bow + 16.0 * DEG * arch;
        let ep = 14.0 * DEG * bow + 8.0 * DEG * arch;
        p.ear_l.pitch = ep;
        p.ear_r.pitch = ep;
        p.ear_l.splay = 10.0 * DEG * bow;
        p.ear_r.splay = 10.0 * DEG * bow;
        p.leg_fl.z += 16.0 * bow - 3.5 * arch;
        p.leg_fr.z += 16.0 * bow - 3.5 * arch;
        p.leg_bl.z += -5.0 * bow + 4.5 * arch;
        p.leg_br.z += -5.0 * bow + 4.5 * arch;
        p.tail.lift = mix(p.tail.lift, 84.0 * DEG, bow.max(arch));
        p.tail.curl_up = mix(p.tail.curl_up, 42.0 * DEG, bow) + 22.0 * DEG * arch;
        p.eyes.happy = 0.85 * bow.max(arch);
        p.eyes.open = 1.0 - 0.85 * bow.max(arch);
        p.mouth.open = 0.42 * bump(q, 0.36, 0.16);
        p
    }

    fn eval_head_shake(&self, q: f64) -> CatPose {
        let mut p = self.idle0;
        head_shake(&mut p, q, 0.04, 0.92, 3.5);
        let env = win(q, 0.04, 0.92, 0.14);
        p.chest.roll += (q * 3.5 * TAU).sin() * 5.0 * DEG * env;
        p.ear_l.splay += 18.0 * DEG * env;
        p.ear_r.splay += 18.0 * DEG * env;
        p.eyes.open = 1.0 - 0.85 * env;
        p.tail.wave = 0.25 * env;
        p.tail.phase = q * 2.0 * TAU;
        p
    }

    fn eval_groom_paw(&self, q: f64) -> CatPose {
        let mut p = self.sit_base;
        let lift = win(q, 0.06, 0.92, 0.16);
        let rub = (q * 3.0 * TAU).sin() * win(q, 0.18, 0.84, 0.12);
        p.chest.roll += -6.0 * DEG * lift;
        p.head.yaw = mix(p.head.yaw, 18.0 * DEG, lift) + rub * 8.0 * DEG;
        p.head.pitch = mix(p.head.pitch, 16.0 * DEG, lift) - rub * 6.0 * DEG;
        p.head.roll = mix(p.head.roll, 14.0 * DEG, lift) + rub * 5.0 * DEG;
        p.ear_l.pitch = 10.0 * DEG * lift;
        p.ear_r.pitch = 6.0 * DEG * lift;
        p.leg_fl.x = mix(p.leg_fl.x, 5.0, lift) + rub * 1.8;
        p.leg_fl.y = mix(0.0, 29.0, lift) + rub * 4.5;
        p.leg_fl.z = mix(p.leg_fl.z, 23.0, lift);
        p.leg_fl.curl = 0.88 * lift;
        p.eyes.happy = 0.85 * lift;
        p.eyes.open = 1.0 - 0.85 * lift;
        p.tail.side += 6.0 * DEG * (q * TAU).sin();
        p
    }

    fn eval_tail_chase(&self, q: f64) -> CatPose {
        let mut p = self.idle0;
        let env = win(q, 0.04, 0.95, 0.12);
        let spin = ss(0.05, 0.95, q) * TAU;
        p.root.yaw += spin;
        turn_steps(&mut p, spin, TAU * 0.45, 0.5, 11.0, env);
        p.pelvis.z += -2.0 * env;
        p.chest.y += -3.0 * env;
        p.head.yaw += 56.0 * DEG * env;
        p.head.pitch += 14.0 * DEG * env;
        p.head.roll += -10.0 * DEG * env;
        p.ear_l.pitch = 8.0 * DEG * env;
        p.ear_r.pitch = 8.0 * DEG * env;
        p.tail.lift = mix(p.tail.lift, 42.0 * DEG, env);
        p.tail.side = 58.0 * DEG * env;
        p.tail.curl_side = 48.0 * DEG * env;
        p.tail.wave = 0.45 * env;
        p.tail.phase = -q * 4.0 * TAU;
        p.eyes.look_x = 0.9 * env;
        p.eyes.open = mix(1.0, 1.12, env);
        p
    }

    fn eval_wall_stretch(&self, q: f64, yaw: f64) -> CatPose {
        let mut p = self.idle0;
        let dip = bump(q, 0.035, 0.035);
        let stand = ss(0.03, 0.12, q) * (1.0 - ss(0.84, 0.96, q));
        let paw_env = win(q, 0.11, 0.50, 0.04);
        let paw_l1 = bump(q, 0.165, 0.048);
        let paw_r1 = bump(q, 0.255, 0.048);
        let paw_l2 = bump(q, 0.345, 0.048);
        let paw_r2 = bump(q, 0.435, 0.048);
        let paw_l = 0.76 * paw_l1 + 1.00 * paw_l2;
        let paw_r = 0.86 * paw_r1 + 1.12 * paw_r2;
        let paw_delta = paw_r - paw_l;
        let paw_sum = paw_l + paw_r;
        let climb_step = ss(0.18, 0.46, q) * (1.0 - ss(0.82, 0.92, q));
        let stretch = ss(0.47, 0.59, q) * (1.0 - ss(0.79, 0.89, q));
        let quiver = (q * 48.0 * TAU).sin() * win(q, 0.56, 0.79, 0.06);
        let slide_out = win(q, 0.82, 0.95, 0.04);
        let land_squash = bump(q, 0.955, 0.035);

        p.pelvis.y = mix(p.pelvis.y, 29.0, stand) + 4.5 * stretch + 0.50 * quiver - 3.0 * dip;
        p.pelvis.z = mix(p.pelvis.z, -16.0, stand) - 4.5 * stretch - 1.5 * paw_sum;
        p.pelvis.roll += (5.0 * paw_delta) * DEG;

        p.chest.y = mix(p.chest.y, 58.0, stand) + 12.0 * stretch + 0.70 * quiver - 4.5 * dip - 2.0 * paw_sum;
        p.chest.z = mix(p.chest.z, 9.5, stand) + 3.0 * stretch + 2.0 * paw_sum;
        p.chest.roll += (9.0 * paw_delta) * DEG;

        p.spine_bend = -9.5 * stand - 4.5 * paw_sum - 6.0 * stretch;

        let to_viewer_sign = if yaw < 0.0 { 1.0 } else { -1.0 };
        p.head.y = mix(p.head.y, 78.5, stand) + 11.5 * stretch + 0.55 * quiver - 5.0 * dip - 1.5 * paw_sum;
        p.head.z = mix(p.head.z, 10.5, stand) - 3.5 * stretch + 1.5 * paw_sum;
        p.head.pitch += (-11.0 * stand - 15.0 * stretch) * DEG;
        p.head.roll += (7.5 * paw_delta) * DEG;
        p.head.yaw += (-6.5 * paw_delta + to_viewer_sign * (8.0 * paw_env + 15.0 * stretch)) * DEG;

        p.ear_l.pitch += (-6.0 * paw_env + 16.0 * stretch) * DEG;
        p.ear_r.pitch += (-6.0 * paw_env + 16.0 * stretch) * DEG;
        p.ear_l.splay += (14.0 * stretch) * DEG;
        p.ear_r.splay += (14.0 * stretch) * DEG;

        p.leg_bl.x = mix(p.leg_bl.x, 11.0, stand);
        p.leg_br.x = mix(p.leg_br.x, -11.0, stand);
        p.leg_bl.z = mix(p.leg_bl.z, -14.5, stand) - 4.0 * stretch;
        p.leg_br.z = mix(p.leg_br.z, -14.5, stand) - 4.0 * stretch;

        p.leg_fl.x = mix(p.leg_fl.x, 8.6, stand) + 1.4 * paw_l;
        p.leg_fr.x = mix(p.leg_fr.x, -8.6, stand) - 1.4 * paw_r;
        p.leg_fl.y = mix(0.0, 56.0, stand) + 23.0 * paw_l + 13.0 * climb_step + 26.0 * stretch + 0.9 * quiver;
        p.leg_fr.y = mix(0.0, 56.0, stand) + 23.0 * paw_r + 13.0 * climb_step + 26.0 * stretch - 0.9 * quiver;
        p.leg_fl.z = mix(p.leg_fl.z, 32.0, stand) + 4.0 * paw_l + 1.5 * climb_step + 4.0 * stretch + 4.5 * slide_out;
        p.leg_fr.z = mix(p.leg_fr.z, 32.0, stand) + 4.0 * paw_r + 1.5 * climb_step + 4.0 * stretch + 4.5 * slide_out;
        p.leg_fl.curl = clamp(0.24 * stand - 0.16 * paw_l - 0.10 * stretch + 0.25 * slide_out, 0.0, 1.0);
        p.leg_fr.curl = clamp(0.24 * stand - 0.16 * paw_r - 0.10 * stretch + 0.25 * slide_out, 0.0, 1.0);

        p.tail.lift = mix(p.tail.lift, 22.0 * DEG, stand) + 32.0 * DEG * stretch;
        p.tail.curl_up = mix(p.tail.curl_up, 58.0 * DEG, stand) + 20.0 * DEG * stretch;
        p.tail.side += (10.0 * paw_delta) * DEG + 9.0 * DEG * (q * 4.0 * TAU).sin() * stand;
        p.tail.wave = 0.22 * stand;
        p.tail.phase = q * 4.0 * TAU;

        p.eyes.open = mix(mix(1.0, 1.12, paw_env), 0.08, stretch);
        p.eyes.happy = 0.95 * stretch;
        p.eyes.look_y = -0.60 * paw_env;
        p.mouth.open = 0.52 * bump(q, 0.66, 0.12);

        p.root.squash = 1.0 - 0.05 * dip + 0.08 * stand + 0.10 * stretch - 0.05 * land_squash;
        p
    }
}

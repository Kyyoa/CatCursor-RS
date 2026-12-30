use std::collections::VecDeque;

use crate::core::canvas2d::{DEG, PI, TAU};
use crate::core::cat_clips::{CatClips, ClipId};
use crate::core::cat_pose::{BLEND_FIELDS, CatPose, TOTAL_FIELDS};
use crate::core::cat_rig::SE;

#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PawSide {
    Left = 0,
    Right = 1,
    Both = 2,
}

impl PawSide {
    pub fn from_i32(v: i32) -> Self {
        match v {
            1 => Self::Right,
            2 => Self::Both,
            _ => Self::Left,
        }
    }
}

pub const FOLLOW_SPEED_MIN_PCT: i32 = 50;
pub const FOLLOW_SPEED_DEFAULT: i32 = 100;
pub const FOLLOW_SPEED_MAX_PCT: i32 = 300;
pub const FOLLOW_SPEED_CLASSIC: i32 = 2;

pub fn normalize_follow_speed(raw: i32) -> i32 {
    if raw == 0 {
        FOLLOW_SPEED_DEFAULT
    } else if raw == 1 {
        200
    } else if raw == FOLLOW_SPEED_CLASSIC {
        FOLLOW_SPEED_CLASSIC
    } else if (FOLLOW_SPEED_MIN_PCT..=FOLLOW_SPEED_MAX_PCT).contains(&raw) {
        raw.clamp(FOLLOW_SPEED_MIN_PCT, FOLLOW_SPEED_MAX_PCT)
    } else {
        FOLLOW_SPEED_DEFAULT
    }
}

const DV: f64 = SE;
const FQ: f64 = 0.5441628894385094; // pow(sin(22 deg), 0.62)
const HA: f64 = -PI * 0.25;
const TUNE_JUMP_PX: f64 = 150.0;
const TUNE_WALK_ON: f64 = 20.0;
const TUNE_WALK_OFF: f64 = 9.0;
const TUNE_RUN_ON: f64 = 185.0;
const TUNE_RUN_OFF: f64 = 130.0;
const TUNE_ROLL_QUIET: f64 = 0.16;

#[inline]
fn clamp(x: f64, lo: f64, hi: f64) -> f64 { x.clamp(lo, hi) }
#[inline]
fn ss(a: f64, b: f64, x: f64) -> f64 {
    let t = clamp((x - a) / (b - a), 0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
#[inline]
fn mix(a: f64, b: f64, t: f64) -> f64 { a + (b - a) * t }
#[inline]
fn frac(x: f64) -> f64 { x - x.floor() }
#[inline]
fn soft_sat(x: f64, lim: f64) -> f64 { lim * (x / lim).tanh() }
#[inline]
fn is_trick(c: ClipId) -> bool { matches!(c, ClipId::SpinFall | ClipId::Purr360) }
#[inline]
fn is_rest_clip(c: ClipId) -> bool { matches!(c, ClipId::Sit | ClipId::LieDown | ClipId::Sleep) }
#[inline]
fn is_fun_clip(c: ClipId) -> bool {
    matches!(
        c,
        ClipId::PounceWiggle
            | ClipId::BigStretch
            | ClipId::HeadShake
            | ClipId::GroomPaw
            | ClipId::TailChase
            | ClipId::WallStretch
    )
}
#[inline]
fn quintic_hermite(dur: f64, t: f64) -> (f64, f64) {
    let s = (t / dur).min(1.0);
    let s3 = s * s * s;
    let s4 = s3 * s;
    let s5 = s4 * s;
    (1.0 - 10.0 * s3 + 15.0 * s4 - 6.0 * s5, (s - 6.0 * s3 + 8.0 * s4 - 3.0 * s5) * dur)
}

#[derive(Clone, Copy, Default)]
pub struct GripOut {
    pub valid: bool,
    pub x: f64,
    pub y: f64,
    pub g: f64,
}

#[derive(Clone, Copy)]
pub struct FrameOut {
    pub pose: CatPose,
    pub x: f64,
    pub y: f64,
    pub scale: f64,
    pub hot_x: f64,
    pub hot_y: f64,
    pub grip: GripOut,
    pub clip_note_alpha: f64,
    pub clip_note_toss: f64,
    pub state: &'static str,
}

impl Default for FrameOut {
    fn default() -> Self {
        Self {
            pose: CatPose::rest(),
            x: 0.0,
            y: 0.0,
            scale: 1.0,
            hot_x: 0.0,
            hot_y: 0.0,
            grip: GripOut::default(),
            clip_note_alpha: 0.0,
            clip_note_toss: 0.0,
            state: "idle",
        }
    }
}

#[derive(Clone, Copy, Default)]
struct Vec2 { x: f64, z: f64 }

#[derive(Clone, Copy, Default)]
struct HistPt { x: f64, y: f64, t: f64 }

#[derive(Clone, Copy)]
struct ShakeResult {
    kind: i32,
    n: i32,
    x: f64,
    y: f64,
    len: f64,
    spin_dir: f64,
}

impl Default for ShakeResult {
    fn default() -> Self {
        Self { kind: 0, n: 0, x: 0.0, y: 0.0, len: 0.0, spin_dir: 1.0 }
    }
}

#[derive(Clone, Copy)]
struct Stroke {
    len: f64,
    dur: f64,
    path: f64,
    ux: f64,
    uy: f64,
    t0: f64,
    t: f64,
    mx: f64,
    my: f64,
}

#[derive(Clone, Copy, Default)]
struct Cur {
    px: f64, py: f64, pt: f64, ex: f64, ey: f64, et: f64, path: f64, path_e: f64,
}

#[derive(Default)]
struct ShakeDetector {
    s: Vec<Stroke>,
    ring: VecDeque<HistPt>,
    has_l: bool,
    l: HistPt,
    k: Cur,
}

impl ShakeDetector {
    fn reset(&mut self) {
        self.s.clear();
        self.ring.clear();
        self.has_l = false;
    }

    fn check_circle_fast(&self, now_ms: f64) -> bool {
        self.ring.len() >= 10 && self.ring.front().is_some_and(|f| now_ms - f.t >= 180.0)
    }

    fn add(&mut self, x: f64, y: f64, t: f64) -> bool {
        if !self.has_l {
            self.has_l = true;
            self.l = HistPt { x, y, t };
            self.k = Cur { px: x, py: y, pt: t, ex: x, ey: y, et: t, path: 0.0, path_e: 0.0 };
            self.ring.push_back(HistPt { x, y, t });
            return false;
        }
        let ga = (x - self.l.x).hypot(y - self.l.y);
        if ga < 2.5 {
            if (self.k.ex - self.k.px).hypot(self.k.ey - self.k.py) < 4.0 {
                self.k.pt = t;
            }
            return false;
        }
        self.l = HistPt { x, y, t };
        self.ring.push_back(HistPt { x, y, t });
        while self.ring.len() > 64 || (self.ring.len() > 2 && self.ring.front().is_some_and(|f| t - f.t > 1050.0)) {
            self.ring.pop_front();
        }
        let circle_hit = self.check_circle_fast(t);

        self.k.path += ga;
        let pa = self.k.ex - self.k.px;
        let uq = self.k.ey - self.k.py;
        let pq = pa.hypot(uq);
        if pq < 4.0 {
            self.k.ex = x;
            self.k.ey = y;
            self.k.et = t;
            self.k.path_e = self.k.path;
            return circle_hit;
        }
        let pq_proj = ((x - self.k.ex) * pa + (y - self.k.ey) * uq) / pq;
        if pq_proj >= 0.0 {
            self.k.ex = x;
            self.k.ey = y;
            self.k.et = t;
            self.k.path_e = self.k.path;
            return circle_hit;
        }
        if -pq_proj < (0.1 * pq).max(5.0) {
            return circle_hit;
        }
        self.s.push(Stroke {
            len: pq,
            dur: ((self.k.et - self.k.pt) / 1000.0).max(0.004),
            path: self.k.path_e,
            ux: pa / pq,
            uy: uq / pq,
            t0: self.k.pt,
            t: self.k.et,
            mx: 0.5 * (self.k.ex + self.k.px),
            my: 0.5 * (self.k.ey + self.k.py),
        });
        if self.s.len() > 24 {
            self.s.remove(0);
        }
        let d = (x - self.k.ex).hypot(y - self.k.ey);
        self.k = Cur { px: self.k.ex, py: self.k.ey, pt: self.k.et, ex: x, ey: y, et: t, path: d, path_e: d };
        true
    }

    fn read(&self, now_ms: f64) -> ShakeResult {
        let mut res = ShakeResult::default();
        let mut best_ring_ang = 0.0f64;
        if self.ring.len() >= 10 && self.ring.back().is_some_and(|b| now_ms - b.t < 150.0) {
            let mut sum_ang = 0.0;
            let mut path_len = 0.0;
            let (mut min_x, mut max_x, mut min_y, mut max_y) = (1e9f64, -1e9f64, 1e9f64, -1e9f64);
            let mut prev_dir = 0.0;
            let mut has_prev_dir = false;
            let back_t = self.ring.back().unwrap().t;
            let mut t_first;
            for i in (1..self.ring.len()).rev() {
                let b = self.ring[i];
                let a = self.ring[i - 1];
                if now_ms - a.t > 950.0 { break; }
                let (dx, dy) = (b.x - a.x, b.y - a.y);
                let seg = dx.hypot(dy);
                if seg < 2.0 { continue; }
                path_len += seg;
                t_first = a.t;
                min_x = min_x.min(a.x).min(b.x);
                max_x = max_x.max(a.x).max(b.x);
                min_y = min_y.min(a.y).min(b.y);
                max_y = max_y.max(a.y).max(b.y);
                let dir = dy.atan2(dx);
                if has_prev_dir {
                    let da = CatPose::wrap(prev_dir - dir);
                    if da.abs() < 2.2 { sum_ang += da; }
                }
                prev_dir = dir;
                has_prev_dir = true;
                if sum_ang.abs() > best_ring_ang.abs() { best_ring_ang = sum_ang; }
                let dur = ((back_t - t_first) / 1000.0).max(0.08);
                let span = (max_x - min_x).hypot(max_y - min_y);
                if sum_ang.abs() >= 1.55 * TAU && path_len / dur >= 520.0 && (32.0..=480.0).contains(&span) {
                    res.kind = 1;
                    res.n = 4;
                    res.x = 0.5 * (min_x + max_x);
                    res.y = 0.5 * (min_y + max_y);
                    res.len = 0.5 * span;
                    res.spin_dir = if sum_ang > 0.0 { -1.0 } else { 1.0 };
                    return res;
                }
            }
        }

        let mut chain: Vec<Stroke> = Vec::new();
        for &ga in self.s.iter().rev() {
            if ga.len < 7.0 || ga.dur > 0.65 || ga.path / ga.len > 1.48 + if ga.len < 32.0 { 5.0 } else { 1.8 } / ga.len {
                break;
            }
            if let Some(prev) = chain.last()
                && (ga.ux * prev.ux + ga.uy * prev.uy > -0.52 || prev.t0 - ga.t > 110.0)
            {
                break;
            }
            chain.push(ga);
        }
        if chain.is_empty() || now_ms - chain[0].t >= 450.0 {
            return res;
        }
        res.n = chain.len() as i32;
        let uq = chain.len().min(2);
        for s in &chain[..uq] {
            res.x += s.mx / uq as f64;
            res.y += s.my / uq as f64;
            res.len = res.len.max(s.len);
        }
        let evenness = |a: &[Stroke]| -> f64 {
            let mut mn = 1e9f64;
            let mut mx = 0.0f64;
            for s in a {
                mn = mn.min(s.len);
                mx = mx.max(s.len);
            }
            if mx > 0.0 { mn / mx } else { 0.0 }
        };
        if chain.len() >= 3 {
            let cnt = chain.len().min(4);
            let mut sum_l = 0.0;
            let mut sum_d = 0.0;
            let mut all_fast = true;
            for s in &chain[..cnt] {
                sum_l += s.len;
                sum_d += s.dur;
                if s.len / s.dur < 320.0 { all_fast = false; }
            }
            if sum_d <= 1.05 && sum_l / cnt as f64 >= 40.0 && sum_l / sum_d >= 780.0 && all_fast && evenness(&chain[..cnt]) >= 0.22 {
                res.kind = 1;
                res.spin_dir = if best_ring_ang.abs() >= 0.65 * TAU {
                    if best_ring_ang > 0.0 { -1.0 } else { 1.0 }
                } else if chain[0].ux >= 0.0 {
                    -1.0
                } else {
                    1.0
                };
                return res;
            }
        }
        let soft: Vec<Stroke> = chain
            .iter()
            .copied()
            .filter(|s| now_ms - s.t0 < 2600.0 && s.len <= 200.0 && s.dur >= 0.06)
            .collect();
        if soft.len() >= 3 && soft.len() == chain.len() && self.has_l {
            let (sum_l, sum_d) = soft.iter().fold((0.0, 0.0), |(l, d), s| (l + s.len, d + s.dur));
            let avg_spd = |a: &[Stroke]| -> f64 {
                let (l, d) = a.iter().fold((0.0, 0.0), |(l, d), s| (l + s.len, d + s.dur));
                if d > 0.0 { l / d } else { 0.0 }
            };
            let lv = (soft[0].mx - soft[2].mx).hypot(soft[0].my - soft[2].my);
            let rv = ((self.k.et - self.k.pt) / 1000.0).max(0.03);
            let ev = (self.k.ex - self.k.px).hypot(self.k.ey - self.k.py);
            let spd02 = avg_spd(&soft[..2]);
            let spd_rest = if soft.len() > 2 { avg_spd(&soft[2..]) } else { 0.0 };
            let growing = (spd_rest > 0.0 && spd02 > 1.5 * spd_rest)
                || (ev > 0.6 * soft[0].len && ev / rv > 1.5 * 1.25 * sum_l / sum_d);
            if (now_ms - soft.last().unwrap().t0) / 1000.0 >= 0.45
                && sum_d / soft.len() as f64 <= 0.36
                && sum_l / sum_d >= 40.0
                && sum_l / sum_d < 780.0
                && spd02 < 780.0
                && evenness(&soft[..3]) >= 0.3
                && lv < 1.1 * sum_l / soft.len() as f64
                && !growing
            {
                res.kind = 2;
            }
        }
        res
    }
}

struct GaitFact {
    stride: f64,
    mid: [f64; 4],
    air: [f64; 72],
}

impl Default for GaitFact {
    fn default() -> Self {
        Self { stride: 60.0, mid: [0.0; 4], air: [0.0; 72] }
    }
}

impl GaitFact {
    fn air_at(&self, p: f64) -> f64 {
        let idx = ((p - p.floor()) * 72.0).floor() as i32;
        self.air[idx.rem_euclid(72) as usize]
    }
}

#[derive(Default)]
struct PtrState { x: f64, y: f64, t: f64, has_t: bool, seen: bool, hist: Vec<HistPt> }
#[derive(Default)]
struct DashState { active: bool, v: f64, max: f64 }
#[derive(Default)]
struct TurnGoal { active: bool, to: f64, w: f64 }
#[derive(Default)]
struct IdleAnchor { active: bool, px: f64, py: f64 }

struct PlayState {
    name: ClipId,
    t: f64,
    hx: f64,
    hz: f64,
    len: f64,
    far_time: f64,
    v: f64,
    sum: f64,
    spin_dir: f64,
    full: bool,
}

impl Default for PlayState {
    fn default() -> Self {
        Self {
            name: ClipId::Idle, t: 0.0, hx: 0.0, hz: 0.0, len: 40.0,
            far_time: 0.0, v: 0.0, sum: 0.0, spin_dir: 1.0, full: false,
        }
    }
}

struct PawState {
    active: bool,
    side: PawSide,
    t: f64,
    hx: f64,
    hz: f64,
    mv: f64,
    cx: f64,
    cz: f64,
    hit: bool,
    has_mv: bool,
    chained: bool,
}

impl Default for PawState {
    fn default() -> Self {
        Self {
            active: false, side: PawSide::Left, t: 0.0, hx: 0.0, hz: 0.0,
            mv: 0.0, cx: 0.0, cz: 0.0, hit: false, has_mv: false, chained: false,
        }
    }
}

struct MeowState { active: bool, t: f64, clock: f64, loud: f64, to: f64 }
impl Default for MeowState {
    fn default() -> Self { Self { active: false, t: 0.0, clock: 0.0, loud: 1.0, to: 1.0 } }
}

struct GrabState {
    active: bool, on: bool, tug: bool, g: f64, tug_w: f64,
    h: f64, dy: f64, off: f64, t: f64, until: f64, x: f64, z: f64,
}
impl Default for GrabState {
    fn default() -> Self {
        Self { active: false, on: false, tug: false, g: 0.0, tug_w: 0.0, h: 0.0, dy: 0.0, off: 0.0, t: 0.0, until: 1e30, x: 0.0, z: 0.0 }
    }
}

struct RollState { d: f64, dir: f64, rate: f64, until: f64, demo: f64 }
impl Default for RollState {
    fn default() -> Self { Self { d: 0.0, dir: 1.0, rate: 0.0, until: -1e9, demo: -1e9 } }
}

struct BlendState { active: bool, dur: f64, t: f64, fresh: bool }
impl Default for BlendState {
    fn default() -> Self { Self { active: false, dur: 0.16, t: 0.0, fresh: false } }
}

#[derive(Default)]
struct EvSpring { vx: f64, vz: f64, tx: f64, tz: f64, ax: f64, az: f64 }
#[derive(Default)]
struct MvSpring { x: f64, v: f64 }
struct GazeState { yaw: f64, ex: f64, ey: f64, w: f64 }
impl Default for GazeState {
    fn default() -> Self { Self { yaw: 0.0, ex: 0.0, ey: 0.0, w: 1.0 } }
}

#[derive(Clone, Copy, Default)]
struct FootStep { u: f64, dur: f64, x: f64, z: f64, tx: f64, tz: f64, h: f64, has_target: bool }

#[derive(Clone, Copy)]
struct Foot {
    inited: bool, down: bool, stepping: bool,
    x: f64, z: f64, y: f64, bx: f64, bz: f64, rx: f64, rz: f64, h: f64, curl: f64,
    step: FootStep,
}
impl Default for Foot {
    fn default() -> Self {
        Self { inited: false, down: true, stepping: false, x: 0.0, z: 0.0, y: 0.0, bx: 0.0, bz: 0.0, rx: 0.0, rz: 0.0, h: 0.0, curl: 0.0, step: FootStep::default() }
    }
}

/// Pure safe Rust desktop cat state machine, physics, shake detector, spring dynamics,
/// and foot IK pinning. Zero unsafe, zero external dependencies.
pub struct CatController {
    sit_at: f64, rise_at: f64, oa: f64, hit_at: f64, spin_rate: f64, spin0: f64,
    gait_walk: GaitFact, gait_run: GaitFact,
    blend_map: [usize; BLEND_FIELDS],
    blend_is_angle: [bool; BLEND_FIELDS],
    blend_is_tail: [bool; BLEND_FIELDS],
    root_yaw_blend_idx: usize,

    ga: f64, ka: bool, pa: f64, uq_bound: f64,

    ra: PtrState,
    shake: ShakeDetector,
    shake_res: ShakeResult,
    lv: f64, ev: f64, mv_x: f64, mv_z: f64,
    ha_ok: bool, s_trick: bool,
    d_ms: f64, da_ms: f64, n_ms: f64,
    pending_trick: Option<ClipId>,
    pending_spin_dir: f64,

    t_pos: Vec2, l_vel: Vec2, c_pos: Vec2,
    q_yaw: f64, v_yaw: f64, r_turn: f64, g_yaw: f64,
    dash: DashState,
    follow_speed: i32,
    chase_v: f64,
    l_evade: f64, ea_dir: f64,
    p_follow: bool,
    turn_goal: TurnGoal,
    ia: IdleAnchor,
    za: Option<ClipId>,

    rq: f64, wa: f64, va: f64, jq: f64, ya: f64, vq: f64, hq: f64, oq: f64, xa: f64, fa: f64,
    na: ClipId,
    sq_pt: (f64, f64),
    play: PlayState,
    mq: bool,
    qv: f64, uq_spin: f64, yv: f64,

    fun_anims: bool, edge_perch: bool, idle_play_toggle: bool,
    wall_edge: i32, wall_stretch_side: i32, last_wall_side: i32,
    wall_stretched_this_visit: bool,
    wall_hold_dur: f64, wall_start_x: f64, next_wall_stretch_ms: f64,
    perch_w: f64, perch_clock: f64,
    run_dur: f64, calm_still_dur: f64,
    startle_t: f64, clip_pop_t: f64, clip_deliver_t: f64,
    clip_note_alpha: f64, clip_toss_t: f64,
    has_prev_ptr: bool,
    prev_ptr_x: f64, prev_ptr_y: f64, prev_head_dist: f64, head_aim_hold: f64,
    pounce_armed_until: f64,
    click_times: [f64; 3],
    click_idx: usize,
    clip_carry_until: f64,
    next_triple_meow_ms: f64, next_wake_meow_ms: f64,
    next_pounce_ms: f64, next_big_stretch_ms: f64, next_head_shake_ms: f64,
    next_idle_play_ms: f64, next_startle_ms: f64,

    paw: PawState,
    paw_q: Vec<PawSide>,
    dash_q: Vec<PawSide>,
    has_queued_dash_press: bool,
    meow_s: MeowState,
    grab_s: GrabState,
    roll_s: RollState,

    xq: [f64; BLEND_FIELDS], zq: [f64; BLEND_FIELDS], nq: [f64; BLEND_FIELDS],
    zq_b: [f64; BLEND_FIELDS], aq_b: [f64; BLEND_FIELDS],
    blend: BlendState,
    lq: f64, nv: f64, sv: f64,

    ev_s: EvSpring, mv_s: MvSpring, gaze: GazeState,
    feet: [Foot; 4],

    last_out: FrameOut,
    has_last_out: bool,
}

impl CatController {
    pub fn new(init_x: f64, init_y: f64, init_scale: f64, reduced_motion: bool) -> Self {
        let mut c = Self {
            sit_at: 0.0, rise_at: 0.35, oa: 41.8, hit_at: 0.4, spin_rate: 1.0, spin0: 0.0,
            gait_walk: GaitFact::default(), gait_run: GaitFact::default(),
            blend_map: [0; BLEND_FIELDS], blend_is_angle: [false; BLEND_FIELDS], blend_is_tail: [false; BLEND_FIELDS],
            root_yaw_blend_idx: 3,
            ga: init_scale, ka: reduced_motion, pa: 1e30, uq_bound: 1e30,
            ra: PtrState::default(), shake: ShakeDetector::default(), shake_res: ShakeResult::default(),
            lv: 0.0, ev: 0.0, mv_x: 0.0, mv_z: 0.0,
            ha_ok: true, s_trick: false, d_ms: -1e9, da_ms: -1e9, n_ms: -1e9,
            pending_trick: None, pending_spin_dir: 1.0,
            t_pos: Vec2::default(), l_vel: Vec2::default(), c_pos: Vec2::default(),
            q_yaw: HA, v_yaw: 0.0, r_turn: 0.0, g_yaw: HA,
            dash: DashState::default(), follow_speed: FOLLOW_SPEED_DEFAULT, chase_v: 720.0,
            l_evade: 0.0, ea_dir: 0.0, p_follow: false,
            turn_goal: TurnGoal::default(), ia: IdleAnchor::default(), za: None,
            rq: 0.0, wa: 0.0, va: 0.0, jq: 0.0, ya: 0.0, vq: 0.0, hq: 0.0, oq: 0.0, xa: 0.0, fa: 0.0,
            na: ClipId::Idle, sq_pt: (init_x, init_y), play: PlayState::default(),
            mq: false, qv: 0.0, uq_spin: 0.0, yv: 0.0,
            fun_anims: true, edge_perch: false, idle_play_toggle: false,
            wall_edge: 0, wall_stretch_side: -1, last_wall_side: 0,
            wall_stretched_this_visit: false, wall_hold_dur: 0.0, wall_start_x: 0.0, next_wall_stretch_ms: -1e9,
            perch_w: 0.0, perch_clock: 0.0, run_dur: 0.0, calm_still_dur: 0.0,
            startle_t: 0.0, clip_pop_t: 0.0, clip_deliver_t: 0.0, clip_note_alpha: 0.0, clip_toss_t: 0.0,
            has_prev_ptr: false, prev_ptr_x: 0.0, prev_ptr_y: 0.0, prev_head_dist: 1e9, head_aim_hold: 0.0,
            pounce_armed_until: -1e9, click_times: [0.0; 3], click_idx: 0, clip_carry_until: -1e9,
            next_triple_meow_ms: -1e9, next_wake_meow_ms: -1e9, next_pounce_ms: -1e9, next_big_stretch_ms: -1e9,
            next_head_shake_ms: -1e9, next_idle_play_ms: -1e9, next_startle_ms: -1e9,
            paw: PawState::default(), paw_q: Vec::new(), dash_q: Vec::new(), has_queued_dash_press: false,
            meow_s: MeowState::default(), grab_s: GrabState::default(), roll_s: RollState::default(),
            xq: [0.0; BLEND_FIELDS], zq: [0.0; BLEND_FIELDS], nq: [0.0; BLEND_FIELDS],
            zq_b: [0.0; BLEND_FIELDS], aq_b: [0.0; BLEND_FIELDS],
            blend: BlendState::default(), lq: 1.0 / 60.0, nv: 0.0, sv: 0.0,
            ev_s: EvSpring::default(), mv_s: MvSpring::default(), gaze: GazeState::default(),
            feet: [Foot::default(); 4],
            last_out: FrameOut::default(), has_last_out: false,
        };
        c.init_facts();
        c.ra.x = init_x;
        c.ra.y = init_y;
        c.t_pos = Vec2 { x: c.wq(init_x) - c.oa * HA.sin(), z: c.bq(init_y) - c.oa * HA.cos() };
        c.c_pos = Vec2 { x: c.wq(init_x), z: c.bq(init_y) };
        let idle0 = CatClips::instance().eval(ClipId::Idle, 0.0, HA, 1.0);
        c.xq = c.pack_blend(&idle0);
        c.zq = c.xq;
        c
    }

    #[inline] fn wq(&self, x: f64) -> f64 { x / self.ga }
    #[inline] fn bq(&self, y: f64) -> f64 { y / (self.ga * DV) }
    #[inline] fn to_scr_x(&self, x: f64) -> f64 { x * self.ga }
    #[inline] fn to_scr_y(&self, z: f64) -> f64 { z * self.ga * DV }
    #[inline] fn is_classic_follow(&self) -> bool { self.follow_speed == FOLLOW_SPEED_CLASSIC }
    #[inline] fn follow_multiplier(&self) -> f64 {
        if self.is_classic_follow() { 1.0 } else { self.follow_speed.clamp(FOLLOW_SPEED_MIN_PCT, FOLLOW_SPEED_MAX_PCT) as f64 / 100.0 }
    }

    pub fn set_bounds(&mut self, w: f64, h: f64) {
        self.pa = if w > 0.0 { w } else { 1e30 };
        self.uq_bound = if h > 0.0 { h } else { 1e30 };
        let nx = clamp(self.ra.x, 0.0, self.pa);
        let ny = clamp(self.ra.y, 0.0, self.uq_bound);
        if nx != self.ra.x || ny != self.ra.y {
            self.ra.x = nx;
            self.ra.y = ny;
            self.ra.hist.clear();
            self.shake.reset();
            self.start_dash();
        }
    }

    pub fn set_scale(&mut self, s: f64) {
        if !(s > 0.0) || s == self.ga {
            return;
        }
        let (ox, oz) = (self.wq(self.ra.x), self.bq(self.ra.y));
        self.ga = s;
        let (dx, dz) = (self.wq(self.ra.x) - ox, self.bq(self.ra.y) - oz);
        self.t_pos.x += dx; self.t_pos.z += dz;
        self.c_pos.x += dx; self.c_pos.z += dz;
        self.mv_x += dx; self.mv_z += dz;
        if self.play.name != ClipId::Idle { self.play.hx += dx; self.play.hz += dz; }
        if self.grab_s.active { self.grab_s.x += dx; self.grab_s.z += dz; }
        if self.paw.active { self.paw.hx += dx; self.paw.hz += dz; }
        for f in &mut self.feet {
            if !f.inited { continue; }
            f.x += dx; f.z += dz;
            if f.stepping {
                f.step.x += dx; f.step.z += dz;
                if f.step.has_target { f.step.tx += dx; f.step.tz += dz; }
            }
        }
    }

    pub fn set_follow_speed(&mut self, speed_val: i32) {
        let norm = normalize_follow_speed(speed_val);
        if norm == self.follow_speed { return; }
        self.follow_speed = norm;
        self.chase_v = 720.0 * self.follow_multiplier();
        if self.dash.active { self.start_dash(); }
    }

    pub fn set_fun_animations(&mut self, enabled: bool) {
        self.fun_anims = enabled;
        if !enabled {
            self.mq = false;
            self.edge_perch = false;
            self.perch_w = 0.0;
            self.wall_edge = 0;
            self.wall_hold_dur = 0.0;
            self.wall_stretched_this_visit = false;
            self.startle_t = 0.0;
            self.head_aim_hold = 0.0;
            self.clip_pop_t = 0.0;
            self.clip_deliver_t = 0.0;
            self.clip_carry_until = -1e9;
            self.clip_note_alpha = 0.0;
            self.clip_toss_t = 0.0;
            if is_fun_clip(self.play.name) {
                self.switch_state(ClipId::Idle, 0.14, 0.0);
                self.na = ClipId::Idle;
                self.wa = 0.0;
            }
        }
    }

    pub fn set_edge_perch(&mut self, on_edge: bool) {
        self.edge_perch = self.fun_anims && on_edge;
    }

    pub fn set_wall_edge(&mut self, side: i32) {
        let next = if self.fun_anims { side.clamp(-1, 1) } else { 0 };
        if next != self.wall_edge {
            self.wall_edge = next;
            self.wall_hold_dur = 0.0;
            if next == 0 || next != self.last_wall_side {
                self.wall_stretched_this_visit = false;
            }
        }
    }

    pub fn pointer_move(&mut self, x: f64, y: f64, mut now_ms: f64) {
        if !x.is_finite() || !y.is_finite() { return; }
        let x = clamp(x, 0.0, self.pa);
        let y = clamp(y, 0.0, self.uq_bound);
        let dist = (x - self.ra.x).hypot(y - self.ra.y);
        let dt_ms = if self.ra.has_t { now_ms - self.ra.t } else { 1e9 };
        if dt_ms < 0.0 { now_ms = self.ra.t; }
        let jumped = dist > TUNE_JUMP_PX && (dt_ms > 70.0 || !self.ra.seen);
        self.ra.x = x;
        self.ra.y = y;
        self.ra.t = now_ms;
        self.ra.has_t = true;
        self.ra.seen = true;
        if jumped {
            self.start_dash();
            self.shake.reset();
            self.ra.hist.clear();
        }
        self.ra.hist.push(HistPt { x, y, t: now_ms });
        if self.ra.hist.len() > 400 {
            self.ra.hist.drain(0..200);
        }
        if self.ia.active && (x - self.ia.px).hypot(y - self.ia.py) > 18.0 {
            self.ia.active = false;
        }
        if !jumped && !self.ia.active && self.shake.add(x, y, now_ms) {
            self.check_shake(now_ms);
        }
    }

    pub fn scroll(&mut self, dx: f64, dy: f64, now_ms: f64) {
        let s = if dy.abs() >= dx.abs() { dy } else { dx };
        if s == 0.0 || !s.is_finite() { return; }
        self.roll_s.d += clamp(s, -600.0, 600.0);
        self.roll_s.dir = if s >= 0.0 { 1.0 } else { -1.0 };
        self.roll_s.until = self.roll_s.until.max(now_ms.min(self.lv + 100.0) + TUNE_ROLL_QUIET * 1000.0);
    }

    pub fn press(&mut self, side: PawSide, x: f64, y: f64, now_ms: f64) {
        self.pointer_move(x, y, now_ms);
        self.ia.active = false;
        self.za = None;
        self.xa = 0.0;
        self.sq_pt = (self.ra.x, self.ra.y);
        self.fa = 0.0;
        if self.play.name == ClipId::SpinFall || (self.grab_s.active && self.grab_s.on) {
            return;
        }
        if is_fun_clip(self.play.name) {
            self.switch_state(ClipId::Idle, 0.12, 0.0);
            self.wa = 0.0;
            self.na = ClipId::Idle;
        }
        if self.fun_anims {
            self.click_times[self.click_idx] = now_ms;
            self.click_idx = (self.click_idx + 1) % 3;
            let oldest = self.click_times[self.click_idx];
            if oldest > 0.0 && (now_ms - oldest) < 650.0 && now_ms >= self.next_triple_meow_ms {
                self.next_triple_meow_ms = now_ms + 4000.0;
                self.click_times = [0.0; 3];
                self.meow(0.95);
            }
        }
        if self.has_queued_dash_press {
            self.dash_q.push(side);
            if self.dash_q.len() > 3 { self.dash_q.remove(0); }
            return;
        }
        if self.dash.active {
            self.wake_up(true);
            self.has_queued_dash_press = true;
            self.dash_q.clear();
            self.dash_q.push(side);
            return;
        }
        self.queue_paw(side);
    }

    pub fn meow(&mut self, loud: f64) {
        if self.play.name == ClipId::SpinFall { return; }
        let loud = clamp(loud, 0.0, 1.0);
        self.xa = 0.0;
        self.fa = 0.0;
        self.sq_pt = (self.ra.x, self.ra.y);
        if matches!(self.play.name, ClipId::LieDown | ClipId::Sleep | ClipId::Wake) {
            self.switch_state(ClipId::Idle, 0.16, 0.0);
            self.wa = 0.0;
            self.na = ClipId::Idle;
        }
        if !self.meow_s.active {
            self.meow_s = MeowState { active: true, t: 0.0, clock: 0.0, loud, to: loud };
            return;
        }
        self.meow_s.to = loud;
        if self.meow_s.t > CatClips::MEOW_DOWN {
            let s = CatClips::meow_at(self.meow_s.t);
            let mut u = 0.05;
            let mut m = CatClips::MEOW_UP;
            for _ in 0..12 {
                let mid = 0.5 * (u + m);
                if CatClips::meow_at(mid) < s { u = mid; } else { m = mid; }
            }
            self.meow_s.t = u;
        } else if self.meow_s.t > CatClips::MEOW_UP {
            self.meow_s.t = CatClips::MEOW_UP;
        }
    }

    pub fn grab(&mut self, height: f64, dy: f64, until_ms: f64) -> bool {
        if self.play.name == ClipId::SpinFall { return false; }
        self.ia.active = false;
        self.turn_goal.active = false;
        self.za = None;
        self.has_queued_dash_press = false;
        self.dash_q.clear();
        self.paw.active = false;
        self.paw_q.clear();
        self.fa = 0.0;
        if self.play.name != ClipId::Idle {
            self.switch_state(ClipId::Idle, 0.16, 0.0);
            self.wa = 0.0;
            self.na = ClipId::Idle;
        }
        let had = self.grab_s.active;
        self.grab_s.active = true;
        self.grab_s.on = true;
        if !had {
            self.grab_s.g = 0.0;
            self.grab_s.off = 0.0;
            self.grab_s.t = 0.0;
        }
        self.grab_s.h = height;
        self.grab_s.dy = dy;
        self.grab_s.until = until_ms;
        self.grab_s.x = 0.0;
        self.grab_s.z = 0.0;
        true
    }

    pub fn drop_grab(&mut self) {
        if self.grab_s.active {
            self.grab_s.on = false;
            self.grab_s.tug = false;
        }
    }

    pub fn trigger(&mut self, id: ClipId) {
        if self.grab_s.active && self.grab_s.until < 1e29 {
            self.drop_grab();
        }
        self.ia.active = false;
        self.dash.active = false;
        self.turn_goal.active = false;
        self.za = None;
        let reset_idle = |s: &mut Self| {
            s.xa = 0.0;
            s.sq_pt = (s.ra.x, s.ra.y);
            s.fa = 24.0;
        };
        if matches!(id, ClipId::PawLeft | ClipId::PawRight | ClipId::PawBoth) {
            if self.play.name != ClipId::SpinFall {
                let side = match id {
                    ClipId::PawLeft => PawSide::Left,
                    ClipId::PawRight => PawSide::Right,
                    _ => PawSide::Both,
                };
                self.queue_paw(side);
                self.xa = 0.0;
            }
            return;
        }
        self.paw.active = false;
        self.paw_q.clear();
        self.has_queued_dash_press = false;
        self.dash_q.clear();
        if matches!(id, ClipId::SpinFall | ClipId::Purr360) {
            self.pending_trick = Some(id);
            self.ha_ok = false;
            reset_idle(self);
            return;
        }
        if id == ClipId::Meow {
            self.meow(1.0);
            return;
        }
        if id == ClipId::Stretch {
            reset_idle(self);
            self.grab(0.0, 0.0, self.lv + 2400.0);
            return;
        }
        if id == ClipId::Roll {
            self.roll_s.dir = 1.0;
            self.roll_s.rate = 1800.0;
            self.roll_s.demo = self.lv + 1600.0;
            self.roll_s.until = self.roll_s.demo;
            reset_idle(self);
            return;
        }
        if id == ClipId::Loading {
            self.qv = self.lv + 4000.0;
            reset_idle(self);
            return;
        }
        reset_idle(self);
        if is_rest_clip(id) {
            self.enter_rest(id);
        } else if id == ClipId::Idle {
            self.switch_state(ClipId::Idle, 0.16, 0.0);
            self.wa = 0.0;
            self.na = ClipId::Idle;
        } else {
            self.switch_state(id, 0.32, 0.0);
            self.play.full = true;
        }
    }

    pub fn motion_tier(&self) -> i32 {
        if is_fun_clip(self.play.name) || self.startle_t > 0.0 || self.clip_pop_t > 0.0 || self.clip_deliver_t > 0.0 || self.clip_toss_t > 0.0 {
            return 0;
        }
        if self.perch_w > 0.05 && (self.play.name == ClipId::Sit || (self.play.name == ClipId::Idle && self.na == ClipId::Idle)) {
            return 1;
        }
        if (self.play.name == ClipId::Sleep || self.play.name == ClipId::Sit || (self.play.name == ClipId::Idle && self.na == ClipId::Idle))
            && !self.paw.active && !self.grab_s.active && !self.meow_s.active && !self.dash.active
            && !self.turn_goal.active && !self.blend.active && self.v_yaw.abs() < 0.1 && self.rq < 2.0 && self.lv >= self.roll_s.until
        {
            return 2;
        }
        if is_rest_clip(self.play.name) && !self.paw.active && !self.grab_s.active && !self.dash.active && self.v_yaw.abs() < 0.5 && self.rq < 5.0 {
            return 1;
        }
        0
    }

    pub fn update(&mut self, mut dt: f64, now_ms: f64) -> &FrameOut {
        let clips = CatClips::instance();
        dt = clamp(dt, 0.0, 0.05);
        self.lv = now_ms;
        if dt < 1e-4 {
            if self.has_last_out { return &self.last_out; }
            dt = 1e-4;
        }

        let e_vel = self.pointer_vel();
        let s_spd = e_vel.0.hypot(e_vel.1);
        let u_dist = (self.ra.x - self.sq_pt.0).hypot(self.ra.y - self.sq_pt.1);
        self.xa += dt;
        let m_thr = self.fa.max(if matches!(self.play.name, ClipId::Sleep | ClipId::LieDown) { 5.0 } else if is_rest_clip(self.play.name) { 3.5 } else { 2.5 });
        let d_moved = u_dist > m_thr;

        if self.shake_res.n > 0 && self.lv - self.d_ms > 350.0 {
            self.shake_res = ShakeResult::default();
        }
        if self.lv - self.d_ms > 350.0 && self.lv > self.da_ms && !is_trick(self.play.name) {
            self.ha_ok = true;
            self.s_trick = false;
        }
        if self.grab_s.active {
            self.xa = 0.0;
            if self.lv > self.grab_s.until { self.drop_grab(); }
        }

        if let Some(ca) = self.pending_trick.take()
            && !(ca == ClipId::Purr360 && self.play.name == ClipId::SpinFall)
        {
            self.paw.active = false;
            self.paw_q.clear();
            self.has_queued_dash_press = false;
            self.dash_q.clear();
            self.turn_goal.active = false;
            self.ia.active = false;
            self.dash.active = false;
            self.startle_t = 0.0;
            self.head_aim_hold = 0.0;
            self.switch_state(ca, 0.1, 0.0);
            self.play.spin_dir = self.pending_spin_dir;
            self.play.hx = if self.ev > 0.0 { self.mv_x } else { self.c_pos.x };
            self.play.hz = if self.ev > 0.0 { self.mv_z } else { self.c_pos.z };
            self.play.len = self.wq(if self.shake_res.len > 0.0 { self.shake_res.len } else { 40.0 });
            if ca == ClipId::Purr360 {
                self.ha_ok = true;
                self.play.far_time = 0.0;
            }
            self.s_trick = true;
        }

        if dt > 0.0 {
            let target_rate = if self.lv < self.roll_s.demo { 1800.0 } else { self.roll_s.d.abs() / dt };
            self.roll_s.rate += (target_rate - self.roll_s.rate) * (1.0 - (-dt / 0.14).exp());
        }
        self.roll_s.d = 0.0;
        let u_roll = self.lv < self.roll_s.until;
        if u_roll && self.play.name != ClipId::Roll && self.play.name != ClipId::SpinFall && !self.paw.active && !self.has_queued_dash_press && !self.grab_s.active {
            self.ia.active = false;
            self.turn_goal.active = false;
            self.za = None;
            self.startle_t = 0.0;
            self.head_aim_hold = 0.0;
            self.switch_state(ClipId::Roll, 0.15, 0.0);
            self.play.v = 0.0;
            self.play.sum = 0.0;
            let ca = 65.0 * DEG * if self.q_yaw.sin() > 0.0 { 1.0 } else { -1.0 };
            if !self.dash.active && self.rq < TUNE_WALK_ON {
                self.turn_goal = TurnGoal { active: true, to: ca, w: 260.0 / self.oa };
            }
        }

        let meta = clips.meta(self.play.name);
        let dur = if self.ka && is_trick(self.play.name) { 1.5 } else { meta.duration };
        match self.play.name {
            ClipId::SpinFall => {
                self.play.t += dt / dur;
                self.xa = 0.0;
                self.sq_pt = (self.ra.x, self.ra.y);
                if self.play.t >= 1.0 {
                    self.switch_state(ClipId::Idle, 0.12, 0.0);
                    self.na = ClipId::Idle;
                    self.wa = 0.0;
                    self.da_ms = self.lv + 1200.0;
                    self.ha_ok = false;
                    if (self.wq(self.ra.x) - self.t_pos.x).hypot(self.bq(self.ra.y) - self.t_pos.z) > self.oa + 30.0 {
                        self.start_dash();
                    }
                }
            }
            ClipId::Purr360 => {
                self.play.t += dt / dur;
                self.xa = 0.0;
                self.sq_pt = (self.ra.x, self.ra.y);
                self.play.far_time = if (self.wq(self.ra.x) - self.play.hx).hypot(self.bq(self.ra.y) - self.play.hz) > 80.0f64.max(self.play.len * 1.2) {
                    self.play.far_time + dt
                } else {
                    0.0
                };
                let ca = self.play.far_time > 0.14;
                if self.play.t >= 1.0 || ca {
                    self.switch_state(ClipId::Idle, if ca { 0.14 } else { 0.1 }, 0.0);
                    self.na = ClipId::Idle;
                    self.wa = 0.0;
                    self.n_ms = self.lv + 1200.0;
                }
            }
            ClipId::PounceWiggle => {
                self.play.t += dt / meta.duration;
                self.xa = 0.0;
                let dist_now = (self.wq(self.ra.x) - self.t_pos.x).hypot(self.bq(self.ra.y) - self.t_pos.z) - self.oa;
                let aim_yaw = (self.wq(self.ra.x) - self.t_pos.x).atan2(self.bq(self.ra.y) - self.t_pos.z);
                self.q_yaw = CatPose::wrap(self.q_yaw + CatPose::wrap(aim_yaw - self.q_yaw) * (1.0 - (-dt / 0.045).exp()));
                self.g_yaw = self.q_yaw;
                if dist_now < 85.0 {
                    self.switch_state(ClipId::Idle, 0.10, 0.0);
                    self.na = ClipId::Idle;
                    self.wa = 0.0;
                } else if self.play.t >= 1.0 {
                    self.switch_state(ClipId::Idle, 0.09, 0.0);
                    self.na = ClipId::Idle;
                    self.wa = 0.0;
                    self.start_dash();
                }
            }
            ClipId::BigStretch => {
                self.play.t += dt / meta.duration;
                if d_moved || self.mq {
                    self.switch_state(ClipId::Idle, 0.14, 0.0);
                    self.na = ClipId::Idle; self.wa = 0.0; self.xa = 0.0; self.sq_pt = (self.ra.x, self.ra.y); self.fa = 0.0;
                } else if self.play.t >= 1.0 {
                    self.switch_state(ClipId::Idle, 0.18, 0.0);
                    self.na = ClipId::Idle; self.wa = 0.0; self.xa = 0.0; self.sq_pt = (self.ra.x, self.ra.y); self.fa = 0.0;
                    if self.fun_anims && self.lv >= self.next_wake_meow_ms {
                        self.next_wake_meow_ms = self.lv + 20000.0;
                        self.meow(0.55);
                    }
                }
            }
            ClipId::HeadShake => {
                self.play.t += dt / meta.duration;
                if d_moved || self.mq || self.play.t >= 1.0 {
                    self.switch_state(ClipId::Idle, if d_moved || self.mq { 0.12 } else { 0.14 }, 0.0);
                    self.na = ClipId::Idle;
                    self.wa = 0.0;
                }
            }
            ClipId::GroomPaw | ClipId::TailChase => {
                self.play.t += dt / meta.duration;
                if d_moved || self.mq {
                    self.switch_state(ClipId::Idle, 0.14, 0.0);
                    self.na = ClipId::Idle; self.wa = 0.0; self.xa = 0.0; self.sq_pt = (self.ra.x, self.ra.y); self.fa = 0.0;
                } else if self.play.t >= 1.0 {
                    self.switch_state(ClipId::Sit, 0.22, 0.0);
                    self.xa = 1.95;
                }
            }
            ClipId::WallStretch => {
                self.play.t += dt / meta.duration;
                let wall_yaw = (if self.wall_stretch_side < 0 { -78.0 } else { 78.0 }) * DEG;
                self.q_yaw = CatPose::wrap(self.q_yaw + CatPose::wrap(wall_yaw - self.q_yaw) * (1.0 - (-dt / 0.10).exp()));
                self.g_yaw = self.q_yaw;
                if self.pa < 1e20 && self.play.t < 0.30 {
                    let edge_target_x = if self.wall_stretch_side < 0 { 42.0 } else { (self.wq(self.pa) - 42.0).max(42.0) };
                    let clamped_target = clamp(edge_target_x, self.wall_start_x - 54.0, self.wall_start_x + 54.0);
                    self.t_pos.x += (clamped_target - self.t_pos.x) * (1.0 - (-dt / 0.11).exp());
                }
                if d_moved || self.mq {
                    self.switch_state(ClipId::Idle, 0.14, 0.0);
                    self.na = ClipId::Idle; self.wa = 0.0; self.xa = 0.0; self.sq_pt = (self.ra.x, self.ra.y); self.fa = 0.0;
                } else if self.play.t >= 1.0 {
                    self.switch_state(ClipId::Sit, 0.24, 0.0);
                    self.xa = 1.65;
                }
            }
            ClipId::Wake => {
                let fast = !self.play.full;
                self.play.t += dt / if fast { 0.16 / self.rise_at } else { meta.duration };
                if fast {
                    let aim_yaw = (self.wq(self.ra.x) - self.t_pos.x).atan2(self.bq(self.ra.y) - self.t_pos.z);
                    self.q_yaw = CatPose::wrap(self.q_yaw + CatPose::wrap(aim_yaw - self.q_yaw) * (1.0 - (-dt / 0.08).exp()));
                    self.g_yaw = self.q_yaw;
                }
                if self.play.full && (u_dist > self.fa.max(26.0) || (s_spd > 260.0 && u_dist > self.fa + 8.0)) {
                    self.wake_up(true);
                }
                if if fast { self.play.t >= self.rise_at } else { self.play.t >= 1.0 } {
                    if !fast && self.fun_anims && !d_moved && self.lv >= self.next_big_stretch_ms {
                        self.next_big_stretch_ms = self.lv + 16000.0;
                        self.switch_state(ClipId::BigStretch, 0.18, 0.0);
                        self.xa = 0.0; self.sq_pt = (self.ra.x, self.ra.y); self.fa = 0.0;
                    } else {
                        self.switch_state(ClipId::Idle, if fast { 0.14 } else { 0.05 }, 0.0);
                        self.na = ClipId::Idle; self.wa = 0.0; self.xa = 0.0; self.sq_pt = (self.ra.x, self.ra.y); self.fa = 0.0;
                    }
                }
            }
            ClipId::Sit | ClipId::LieDown | ClipId::Sleep => {
                self.play.t += dt / meta.duration;
                if d_moved || (self.mq && !self.paw.active) {
                    self.wake_up(u_dist > 26.0 || s_spd > 260.0 || self.mq);
                } else if self.play.name == ClipId::LieDown && self.play.t >= 1.0 {
                    self.switch_state(ClipId::Sleep, 0.05, 0.0);
                } else if self.play.name == ClipId::Sit && self.fun_anims && !self.edge_perch && self.xa > 1.45 && self.lv >= self.next_idle_play_ms {
                    self.next_idle_play_ms = self.lv + 20000.0;
                    self.idle_play_toggle = !self.idle_play_toggle;
                    self.switch_state(if self.idle_play_toggle { ClipId::GroomPaw } else { ClipId::TailChase }, 0.22, 0.0);
                } else if self.play.name == ClipId::Sit && self.xa > 2.2 {
                    let sit_at = self.sit_at;
                    self.switch_state(ClipId::LieDown, 0.12, sit_at);
                }
            }
            ClipId::Loading => {
                self.play.t += dt / meta.duration;
            }
            ClipId::Roll => {
                self.xa = 0.0;
                let sq = if u_roll {
                    self.roll_s.dir * mix(1.15, 3.0, ss(250.0, 4500.0, self.roll_s.rate))
                } else {
                    (if self.play.v < 0.0 { -1.0 } else { 1.0 }) * self.play.v.abs().max(3.3)
                };
                self.play.v += (sq - self.play.v) * (1.0 - (-dt / 0.07).exp());
                let vq = self.play.t - 0.9;
                self.play.t += self.play.v * dt;
                self.play.sum += self.play.v.abs() * dt;
                let mq_t = self.play.t - 0.9;
                let jq = vq.floor() != mq_t.floor() || self.ka;
                if !u_roll && jq && (self.play.sum > 0.6 || self.ka) {
                    if !self.ka { self.play.t = 0.9; }
                    self.switch_state(ClipId::Idle, 0.26, 0.0);
                    self.na = ClipId::Idle; self.wa = 0.0; self.sq_pt = (self.ra.x, self.ra.y); self.fa = 0.0;
                }
            }
            _ => {}
        }

        if d_moved && self.play.name != ClipId::Wake {
            self.xa = 0.0;
            self.sq_pt = (self.ra.x, self.ra.y);
            self.fa = 0.0;
            if self.turn_goal.active && u_dist > 0.0 { self.turn_goal.active = false; }
        }
        if self.paw.active || self.dash.active || self.ia.active {
            self.xa = self.xa.min(0.05);
        }

        let ua_busy = self.mq || self.lv < self.qv;
        let aa_shake = !self.grab_s.active && self.shake_res.n >= 2 && !is_trick(self.play.name) && !self.ia.active;
        if self.grab_s.active {
            let tgt = if self.grab_s.on { self.grab_s.dy } else { 0.0 };
            self.grab_s.off += (tgt - self.grab_s.off) * (1.0 - (-dt / 0.06).exp());
        }
        let n_w = self.wq(self.ra.x);
        let o_w = self.bq(self.ra.y + if self.grab_s.active { self.grab_s.off } else { 0.0 });
        let mut h_vel = Vec2 { x: e_vel.0 / self.ga, z: e_vel.1 / (self.ga * DV) };
        let mut aa_tgt = Vec2 { x: n_w, z: o_w };

        if aa_shake {
            let ca = self.wq(self.shake_res.x);
            let sq = self.bq(self.shake_res.y);
            if self.ev < 0.02 { self.mv_x = ca; self.mv_z = sq; }
            self.mv_x += (ca - self.mv_x) * (1.0 - (-dt / 0.1).exp());
            self.mv_z += (sq - self.mv_z) * (1.0 - (-dt / 0.1).exp());
            if (n_w - self.mv_x).hypot(o_w - self.mv_z) > self.wq(self.shake_res.len) * 1.25 + 40.0 {
                self.shake_res = ShakeResult::default();
            }
        }
        self.ev += ((if aa_shake { 1.0 } else { 0.0 }) - self.ev) * (1.0 - (-dt / 0.05).exp());
        if self.ev < 0.003 { self.ev = 0.0; }
        if self.ev > 0.0 {
            aa_tgt.x = mix(aa_tgt.x, self.mv_x, self.ev);
            aa_tgt.z = mix(aa_tgt.z, self.mv_z, self.ev);
            h_vel.x *= 1.0 - self.ev;
            h_vel.z *= 1.0 - self.ev;
        }
        if self.play.name == ClipId::Purr360 {
            aa_tgt.x = self.play.hx;
            aa_tgt.z = self.play.hz;
            h_vel.x = 0.0;
            h_vel.z = 0.0;
        }

        if self.za.is_some() && (d_moved || self.play.name != ClipId::Idle) {
            self.za = None;
        }
        if let Some(rest_clip) = self.za
            && !self.turn_goal.active
            && (n_w - self.t_pos.x - self.oa * self.q_yaw.sin()).hypot(o_w - self.t_pos.z - self.oa * self.q_yaw.cos()) < 6.0
        {
            let ca = self.pick_rest_yaw();
            if CatPose::wrap(ca - self.q_yaw).abs() > 0.05 {
                self.turn_goal = TurnGoal { active: true, to: ca, w: 150.0 / self.oa };
            } else {
                self.enter_rest(rest_clip);
            }
        }

        let wall_pending = self.fun_anims && !self.ka && self.wall_edge != 0 && !self.wall_stretched_this_visit && self.lv >= self.next_wall_stretch_ms;
        let ma_idle = self.play.name == ClipId::Idle && !self.grab_s.active && !self.paw.active && !self.dash.active && self.ev == 0.0 && self.na == ClipId::Idle && self.za.is_none();
        if ma_idle && !self.turn_goal.active && !is_trick(self.play.name) && !wall_pending && self.xa > if ua_busy { 0.2 } else { 0.5 } {
            let ca = self.pick_rest_yaw();
            if CatPose::wrap(ca - self.q_yaw).abs() > 0.25 {
                self.turn_goal = TurnGoal { active: true, to: ca, w: 95.0 / self.oa };
            }
        }
        if ma_idle && !self.turn_goal.active && self.meow_s.active && self.meow_s.t < 0.5 && self.q_yaw.cos() < 0.45 {
            self.turn_goal = TurnGoal { active: true, to: self.pick_rest_yaw(), w: 330.0 / self.oa };
        }
        if self.turn_goal.active && (CatPose::wrap(self.turn_goal.to - self.q_yaw).abs() < 0.03 || self.paw.active) {
            self.turn_goal.active = false;
        }
        if self.play.name == ClipId::SpinFall && self.play.t > 0.05 && self.play.t < 0.4 {
            let rest_target = if self.play.spin_dir < 0.0 { -HA } else { HA };
            let alpha = (dt / (0.4 - self.play.t) / clips.meta(ClipId::SpinFall).duration).min(1.0);
            self.q_yaw = CatPose::wrap(self.q_yaw + CatPose::wrap(rest_target - self.q_yaw) * alpha);
            self.g_yaw = self.q_yaw;
        }

        // Head-boop startle
        let mut head_aiming = false;
        let petting_or_shaking = self.shake_res.n >= 2 || self.ev > 0.05 || (self.lv - self.d_ms) < 450.0 || self.lv < self.n_ms || self.pending_trick.is_some();
        {
            let (hx, hy, hz, yaw_h) = if self.has_last_out {
                let lp = &self.last_out.pose;
                (mix(lp.chest.x, lp.head.x, 0.85), mix(lp.chest.y, lp.head.y, 0.85) + lp.root.y, mix(lp.chest.z, lp.head.z, 0.85), lp.root.yaw)
            } else {
                (0.0, 44.0, 18.0, self.q_yaw)
            };
            let (sn_h, cs_h) = yaw_h.sin_cos();
            let wx_h = hx * cs_h + hz * sn_h;
            let wz_h = -hx * sn_h + hz * cs_h;
            let head_scr_x = self.to_scr_x(self.t_pos.x) + wx_h * self.ga;
            let head_scr_y = self.to_scr_y(self.t_pos.z) + (wz_h * SE - hy * crate::core::cat_rig::CE) * self.ga;
            if !self.has_prev_ptr {
                self.prev_ptr_x = self.ra.x;
                self.prev_ptr_y = self.ra.y;
                self.has_prev_ptr = true;
                self.prev_head_dist = (self.ra.x - head_scr_x).hypot(self.ra.y - head_scr_y);
            }
            let step_x = self.ra.x - self.prev_ptr_x;
            let step_y = self.ra.y - self.prev_ptr_y;
            let step_len = step_x.hypot(step_y);
            let inst_spd = step_len / dt.max(0.004);
            let poke_spd = s_spd.max(inst_spd);
            let seg_t = if step_len > 1e-4 {
                clamp(((head_scr_x - self.prev_ptr_x) * step_x + (head_scr_y - self.prev_ptr_y) * step_y) / (step_len * step_len), 0.0, 1.0)
            } else {
                0.0
            };
            let seg_head_dist = (self.prev_ptr_x + step_x * seg_t - head_scr_x).hypot(self.prev_ptr_y + step_y * seg_t - head_scr_y);
            let head_dist = (self.ra.x - head_scr_x).hypot(self.ra.y - head_scr_y);
            let rx_h = head_scr_x - self.prev_ptr_x;
            let ry_h = head_scr_y - self.prev_ptr_y;
            let r_len_h = rx_h.hypot(ry_h);
            let vel_approach = if r_len_h > 1.0 { (e_vel.0 * rx_h + e_vel.1 * ry_h) / r_len_h } else { 0.0 };
            let inst_approach = if r_len_h > 1.0 { (step_x * rx_h + step_y * ry_h) / (r_len_h * dt.max(0.004)) } else { 0.0 };
            let poke_approach = vel_approach.max(inst_approach);
            let mut cos_to_head = -1.0f64;
            if r_len_h > 1.0 {
                if step_len > 0.3 { cos_to_head = cos_to_head.max((step_x * rx_h + step_y * ry_h) / (step_len * r_len_h)); }
                if s_spd > 12.0 { cos_to_head = cos_to_head.max((e_vel.0 * rx_h + e_vel.1 * ry_h) / (s_spd * r_len_h)); }
            }
            let awake_not_running = !matches!(
                self.play.name,
                ClipId::Sleep | ClipId::LieDown | ClipId::Wake | ClipId::SpinFall | ClipId::Purr360
                    | ClipId::Roll | ClipId::PounceWiggle | ClipId::BigStretch | ClipId::WallStretch
            ) && self.na != ClipId::Run && !self.dash.active && self.rq < 150.0;
            let can_startle = self.fun_anims && !self.ka && awake_not_running && !petting_or_shaking && !self.grab_s.active && !self.paw.active && self.lv >= self.next_startle_ms;
            if can_startle && seg_head_dist < 38.0 * self.ga && ((poke_approach > 420.0 && cos_to_head > 0.40) || (poke_spd > 480.0 && cos_to_head > 0.55 && self.prev_head_dist > 26.0 * self.ga)) {
                self.startle_t = 1.0;
                self.next_startle_ms = self.lv + 2800.0;
                self.head_aim_hold = 0.0;
                self.dash.active = false;
                if matches!(self.play.name, ClipId::Sit | ClipId::GroomPaw | ClipId::Loading) {
                    self.wake_up(true);
                }
            } else if can_startle && head_dist < 95.0 * self.ga && cos_to_head > 0.58 && poke_approach > 260.0 {
                if self.head_aim_hold < 0.20 {
                    self.head_aim_hold += dt;
                    head_aiming = true;
                }
            } else {
                self.head_aim_hold = (self.head_aim_hold - dt * 4.0).max(0.0);
            }
            self.prev_ptr_x = self.ra.x;
            self.prev_ptr_y = self.ra.y;
            self.prev_head_dist = head_dist;
        }

        // Pounce wiggle trigger
        if self.fun_anims && !self.ka && !head_aiming && !petting_or_shaking && self.startle_t <= 0.0
            && self.play.name == ClipId::Idle && !self.paw.active && !self.grab_s.active && !self.turn_goal.active
            && self.run_dur < 0.30 && self.lv <= self.pounce_armed_until && self.lv >= self.next_pounce_ms
        {
            let far_dist = (n_w - self.t_pos.x).hypot(o_w - self.t_pos.z) - self.oa;
            let scr_far = (self.ra.x - self.to_scr_x(self.t_pos.x)).hypot(self.ra.y - self.to_scr_y(self.t_pos.z));
            if far_dist > 135.0 && scr_far > 155.0 * self.ga {
                self.pounce_armed_until = -1e9;
                self.next_pounce_ms = self.lv + 4500.0;
                self.hq = 0.0;
                self.dash.active = false;
                self.na = ClipId::Idle;
                self.wa = 0.0;
                self.run_dur = 0.0;
                self.switch_state(ClipId::PounceWiggle, 0.08, 0.0);
            }
        }

        let startle_freeze = self.startle_t > 0.42 || head_aiming;
        if self.play.name != ClipId::SpinFall && !is_rest_clip(self.play.name) && !is_fun_clip(self.play.name) && self.play.name != ClipId::Wake && !startle_freeze {
            let sub = ((dt / 0.006).ceil() as usize).max(1);
            let sdt = dt / sub as f64;
            let (mut vx_sum, mut vz_sum) = (0.0, 0.0);
            for k in 1..=sub {
                let f = k as f64 / sub as f64;
                self.step_move(sdt, Vec2 { x: mix(self.c_pos.x, aa_tgt.x, f), z: mix(self.c_pos.z, aa_tgt.z, f) }, h_vel);
                vx_sum += self.l_vel.x / sub as f64;
                vz_sum += self.l_vel.z / sub as f64;
            }
            self.l_vel.x = vx_sum;
            self.l_vel.z = vz_sum;
        } else {
            self.l_vel.x = 0.0;
            self.l_vel.z = 0.0;
            self.v_yaw *= (-dt / 0.05).exp();
        }
        self.c_pos = aa_tgt;

        let (sx, cx) = self.q_yaw.sin_cos();
        let ta = sx.hypot(cx * 0.72);
        let na_vel = self.l_vel.x * sx + self.l_vel.z * cx;
        let cq_spd = self.l_vel.x.hypot(self.l_vel.z);
        self.rq += (na_vel.hypot(0.45 * (self.l_vel.x * cx - self.l_vel.z * sx)) - self.rq) * (1.0 - (-dt / 0.045).exp());

        if self.has_queued_dash_press {
            let ca = (n_w - self.t_pos.x).hypot(o_w - self.t_pos.z) - self.oa;
            let sq = if self.dash.active { ca / self.dash.v.max(1.0) } else { 0.0 };
            if !self.dash.active || sq < 0.07 {
                let queued = std::mem::take(&mut self.dash_q);
                self.has_queued_dash_press = false;
                for ps in queued { self.queue_paw(ps); }
            }
        }

        let k_spd = self.rq * ta;
        if self.play.name == ClipId::Idle {
            let prev_gait = self.na;
            if self.grab_s.active && self.na == ClipId::Run { self.na = ClipId::Walk; }
            self.jq = if k_spd < TUNE_WALK_OFF { self.jq + dt } else { 0.0 };
            if self.ka {
                self.na = if k_spd > TUNE_WALK_ON { ClipId::Walk } else if self.jq > 0.05 { ClipId::Idle } else { self.na };
            } else if self.na == ClipId::Run {
                if k_spd < TUNE_RUN_OFF {
                    self.na = if k_spd < TUNE_WALK_ON { ClipId::Idle } else { ClipId::Walk };
                }
            } else if k_spd > TUNE_RUN_ON && !self.grab_s.active {
                self.ya += dt;
                if self.ya > 0.07 * (1.0 - ss(190.0, 290.0, k_spd)) {
                    self.na = ClipId::Run;
                }
            } else if self.na == ClipId::Walk {
                if self.jq > 0.05 { self.na = ClipId::Idle; }
            } else if k_spd > TUNE_WALK_ON && !self.turn_goal.active {
                self.na = ClipId::Walk;
            }
            if k_spd <= TUNE_RUN_ON { self.ya = 0.0; }
            if self.na == ClipId::Run {
                self.run_dur += dt;
                self.calm_still_dur = 0.0;
                if self.run_dur >= 0.30 { self.pounce_armed_until = -1e9; }
            } else if self.na == ClipId::Idle {
                self.calm_still_dur += dt;
                if self.calm_still_dur >= 0.30 { self.pounce_armed_until = self.lv + 850.0; }
            } else {
                self.calm_still_dur = 0.0;
            }
            if self.na != prev_gait {
                if self.na == ClipId::Idle {
                    self.wa = 0.0;
                    if self.fun_anims && !self.ka && self.run_dur >= 0.75 && self.lv >= self.next_head_shake_ms && !self.paw.active && !self.grab_s.active && self.startle_t <= 0.0 && !petting_or_shaking {
                        self.next_head_shake_ms = self.lv + 14000.0;
                        self.run_dur = 0.0;
                        self.switch_state(ClipId::HeadShake, 0.10, 0.0);
                    } else {
                        self.run_dur = 0.0;
                        self.start_blend(0.17);
                    }
                } else {
                    self.calm_still_dur = 0.0;
                    self.va = self.match_gait_phase(self.na);
                    self.start_blend(if prev_gait == ClipId::Idle { 0.13 } else { 0.11 });
                }
            }
            if self.na == ClipId::Idle {
                self.wa += dt / clips.meta(ClipId::Idle).duration;
            }
        } else {
            if is_rest_clip(self.play.name) || matches!(self.play.name, ClipId::GroomPaw | ClipId::TailChase | ClipId::Loading) {
                self.calm_still_dur += dt;
                if self.calm_still_dur >= 0.30 { self.pounce_armed_until = self.lv + 850.0; }
            } else if self.play.name == ClipId::Wake {
                self.pounce_armed_until = self.pounce_armed_until.max(self.lv + 650.0);
            } else {
                self.calm_still_dur = 0.0;
            }
            if self.play.name != ClipId::Idle { self.run_dur = 0.0; }
        }

        let mut sa = 1.0;
        self.vq = 0.0;
        let mut da_hop = 0.0;
        if self.play.name == ClipId::Idle && self.na != ClipId::Idle {
            let g_fact = if self.na == ClipId::Walk { &self.gait_walk } else { &self.gait_run };
            let rate = if self.na == ClipId::Walk { 3.5 } else { 4.6 };
            let ease = if self.na == ClipId::Walk { 2.4 } else { 2.9 };
            let vq_max = mix(1.32, 1.8, cx * cx * cx * cx);
            sa = clamp(self.rq / (g_fact.stride * ease), 1.0, vq_max);
            let mut mq_rate = (if na_vel.abs() > 0.4 * cq_spd { na_vel } else { 0.0 }) / (g_fact.stride * sa);
            let jq_lim = rate * 1.02;
            self.vq = if self.na == ClipId::Run || self.ka { ss(1.0, 1.25, mq_rate.abs() / jq_lim) } else { 0.0 };
            if self.na == ClipId::Run && self.vq > 0.0 {
                let sv = clamp(mq_rate.abs() / jq_lim, 1.0, 4.0);
                let cv = g_fact.air_at(self.va);
                let sgn = if mq_rate >= 0.0 { 1.0 } else { -1.0 };
                mq_rate = sgn * if cv >= 0.0 { mix(jq_lim, 2.7, ss(1.0, 2.0, sv)) } else { jq_lim * mix(1.0, 1.45, ss(1.0, 2.0, sv)) };
                da_hop = if cv >= 0.0 { (PI * cv).sin() * 9.0 * ss(1.0, 2.4, sv) } else { 0.0 };
            } else {
                mq_rate = clamp(mq_rate, -jq_lim, jq_lim);
            }
            if self.na == ClipId::Run && mq_rate.abs() < 1.6 && mq_rate >= -0.3 {
                mq_rate = 1.6;
            }
            self.va = frac(self.va + mq_rate * dt);
        }
        self.oq += (da_hop - self.oq) * (1.0 - (-dt / 0.03).exp());

        // WallStretch trigger
        let wall_ready = self.fun_anims && !self.ka && self.wall_edge != 0 && !self.wall_stretched_this_visit && !d_moved && !ua_busy
            && !self.paw.active && !self.has_queued_dash_press && !self.dash.active && !self.ia.active && !self.grab_s.active
            && !petting_or_shaking && self.startle_t <= 0.0 && self.lv >= self.next_wall_stretch_ms
            && ((self.play.name == ClipId::Idle && self.na == ClipId::Idle) || self.play.name == ClipId::Sit);
        if wall_ready {
            self.wall_hold_dur += dt;
            if self.wall_hold_dur >= 1.25 {
                self.wall_hold_dur = 0.0;
                self.wall_stretched_this_visit = true;
                self.wall_stretch_side = self.wall_edge;
                self.last_wall_side = self.wall_edge;
                self.wall_start_x = self.t_pos.x;
                self.next_wall_stretch_ms = self.lv + 3500.0;
                self.turn_goal.active = false;
                self.switch_state(ClipId::WallStretch, 0.16, 0.0);
                self.xa = 0.0; self.sq_pt = (self.ra.x, self.ra.y); self.fa = 0.0;
            }
        } else {
            self.wall_hold_dur = 0.0;
        }

        if self.play.name == ClipId::Idle && !self.paw.active && !self.has_queued_dash_press && !self.dash.active && !self.ia.active
            && !self.turn_goal.active && self.ev == 0.0 && self.na == ClipId::Idle && self.za.is_none() && (ma_idle || self.ka)
        {
            if ua_busy {
                if self.xa > 0.22 { self.switch_state(ClipId::Loading, 0.3, 0.0); }
            } else if self.xa > if wall_ready { 1.50 } else { 1.0 } {
                self.switch_state(ClipId::Sit, 0.34, 0.0);
            }
        }
        if self.play.name == ClipId::Loading {
            if d_moved {
                self.switch_state(ClipId::Idle, 0.16, 0.0);
                self.na = ClipId::Idle;
                self.wa = 0.0;
            } else if !ua_busy {
                let tcur = self.play.t;
                self.switch_state(ClipId::Sit, 0.2, tcur % 1.0);
                self.xa = self.xa.max(1.0);
            }
        }

        let ka_clip = self.play.name;
        let mut pose = if ka_clip == ClipId::Idle {
            if self.na == ClipId::Idle {
                clips.eval(ClipId::Idle, if self.ka { 0.0 } else { frac(self.wa) }, -45.0 * DEG, 1.0)
            } else if self.ka && self.vq > 0.0 {
                clips.eval(ClipId::Idle, 0.0, -45.0 * DEG, 1.0)
            } else {
                let mut p = clips.eval(self.na, self.va, -45.0 * DEG, 1.0);
                if sa > 1.0 {
                    let g_fact = if self.na == ClipId::Walk { &self.gait_walk } else { &self.gait_run };
                    for i in 0..4 {
                        p.leg_mut(i).z = g_fact.mid[i] + (p.leg(i).z - g_fact.mid[i]) * sa;
                    }
                }
                p
            }
        } else if self.ka && ka_clip == ClipId::Roll {
            clips.eval(ClipId::Roll, 0.86, -45.0 * DEG, 1.0)
        } else if self.ka && is_trick(ka_clip) {
            let mut p = clips.eval(ka_clip, if ka_clip == ClipId::SpinFall { 0.74 } else { 0.5 }, self.q_yaw, self.play.spin_dir);
            if ka_clip == ClipId::Purr360 { p.root.yaw = 0.0; }
            p
        } else {
            let pt = if clips.meta(ka_clip).loop_ { frac(self.play.t) } else { self.play.t.min(1.0) };
            clips.eval(ka_clip, pt, self.q_yaw, self.play.spin_dir)
        };

        if self.paw.active { self.apply_paw_overlay(&mut pose, dt); }

        if self.grab_s.active {
            let close = !self.dash.active && (n_w - self.t_pos.x).hypot(o_w - self.t_pos.z) < self.oa + 34.0;
            self.grab_s.t += dt;
            let tgt_g = if self.grab_s.on && close && ka_clip == ClipId::Idle { 1.0 } else { 0.0 };
            self.grab_s.g += (tgt_g - self.grab_s.g) * (1.0 - (-dt / 0.075).exp());
            let tgt_tw = if self.grab_s.tug && self.grab_s.on && ka_clip == ClipId::Idle { 1.0 } else { 0.0 };
            self.grab_s.tug_w += (tgt_tw - self.grab_s.tug_w) * (1.0 - (-dt / 0.08).exp());
            if ka_clip == ClipId::SpinFall || (!self.grab_s.on && self.grab_s.g < 0.01) {
                self.grab_s.active = false;
                self.grab_s.tug = false;
                self.grab_s.tug_w = 0.0;
            } else {
                let sq = clips.eval_stretch_at(if self.ka { 0.0 } else { frac(self.grab_s.t / clips.meta(ClipId::Stretch).duration) }, self.grab_s.h);
                let vq = self.grab_s.g;
                let (wp, wc, wh, we, wt) = (vq * 0.85, vq * 0.9, vq * 0.9, vq, vq * 0.9);
                pose.pelvis.x = mix(pose.pelvis.x, sq.pelvis.x, wp);
                pose.pelvis.y = mix(pose.pelvis.y, sq.pelvis.y, wp);
                pose.pelvis.z = mix(pose.pelvis.z, sq.pelvis.z, wp);
                pose.pelvis.roll = mix(pose.pelvis.roll, sq.pelvis.roll, wp);
                pose.chest.x = mix(pose.chest.x, sq.chest.x, wc);
                pose.chest.y = mix(pose.chest.y, sq.chest.y, wc);
                pose.chest.z = mix(pose.chest.z, sq.chest.z, wc);
                pose.chest.roll = mix(pose.chest.roll, sq.chest.roll, wc);
                pose.head.x = mix(pose.head.x, sq.head.x, wh);
                pose.head.y = mix(pose.head.y, sq.head.y, wh);
                pose.head.z = mix(pose.head.z, sq.head.z, wh);
                pose.head.yaw = mix(pose.head.yaw, sq.head.yaw, wh);
                pose.head.pitch = mix(pose.head.pitch, sq.head.pitch, wh);
                pose.head.roll = mix(pose.head.roll, sq.head.roll, wh);
                pose.ear_l.pitch = mix(pose.ear_l.pitch, sq.ear_l.pitch, we);
                pose.ear_l.splay = mix(pose.ear_l.splay, sq.ear_l.splay, we);
                pose.ear_r.pitch = mix(pose.ear_r.pitch, sq.ear_r.pitch, we);
                pose.ear_r.splay = mix(pose.ear_r.splay, sq.ear_r.splay, we);
                pose.tail.lift = mix(pose.tail.lift, sq.tail.lift, wt);
                pose.tail.side = mix(pose.tail.side, sq.tail.side, wt);
                pose.tail.curl_up = mix(pose.tail.curl_up, sq.tail.curl_up, wt);
                pose.tail.curl_side = mix(pose.tail.curl_side, sq.tail.curl_side, wt);
                pose.tail.wave = mix(pose.tail.wave, sq.tail.wave, wt);
                pose.tail.phase = mix(pose.tail.phase, sq.tail.phase, wt);
                pose.tail.ground = mix(pose.tail.ground, sq.tail.ground, wt);
                pose.leg_bl.z += -5.0 * vq;
                pose.leg_br.z += -5.0 * vq;
                for i in 0..2 {
                    let src = *sq.leg(i);
                    let dst = pose.leg_mut(i);
                    dst.x = mix(dst.x, src.x, vq);
                    dst.y = mix(dst.y, src.y, vq);
                    dst.z = mix(dst.z, src.z, vq);
                    dst.curl = mix(dst.curl, src.curl, vq);
                }
            }
        }

        if self.meow_s.active {
            self.meow_s.t += dt / clips.meta(ClipId::Meow).duration;
            self.meow_s.clock += dt;
            self.meow_s.loud += (self.meow_s.to - self.meow_s.loud) * (1.0 - (-dt / 0.05).exp());
            self.xa = self.xa.min(0.1);
            if self.meow_s.t >= 1.0 || ka_clip == ClipId::SpinFall {
                self.meow_s.active = false;
            } else {
                CatClips::scream(&mut pose, CatClips::meow_at(self.meow_s.t), self.meow_s.loud, if self.ka { 0.0 } else { self.meow_s.clock });
            }
        }

        let paw_mask = if self.paw.active {
            match self.paw.side { PawSide::Left => 1, PawSide::Right => 2, PawSide::Both => 3 }
        } else if self.grab_s.active && self.grab_s.g > 0.02 {
            3
        } else {
            0
        };

        // Quintic Hermite pose transition blend
        self.nq = self.pack_blend(&pose);
        if self.blend.active {
            if self.blend.fresh {
                self.blend.fresh = false;
                for i in 0..BLEND_FIELDS {
                    let mut mq = self.xq[i] - self.nq[i];
                    let mut jq = self.xq[i] - self.zq[i];
                    if self.blend_is_angle[i] {
                        mq = CatPose::wrap(mq);
                        jq = CatPose::wrap(jq);
                    }
                    jq /= self.lq;
                    let sv = 3.0 * mq.abs() / self.blend.dur;
                    self.zq_b[i] = mq;
                    let sgn_j = if jq >= 0.0 { 1.0 } else { -1.0 };
                    self.aq_b[i] = if jq * mq > 0.0 { sgn_j * jq.abs().min(sv * 0.5) } else { sgn_j * jq.abs().min(sv) };
                }
            }
            self.blend.t += dt;
            let h_main = quintic_hermite(self.blend.dur, self.blend.t);
            let h_tail = quintic_hermite(self.blend.dur * 1.6, self.blend.t);
            for i in 0..BLEND_FIELDS {
                let hh = if self.blend_is_tail[i] { h_tail } else { h_main };
                self.nq[i] += self.zq_b[i] * hh.0 + self.aq_b[i] * hh.1;
            }
            self.unpack_blend(&self.nq, &mut pose);
            pose.fx.zzz = clamp(pose.fx.zzz, 0.0, 1.0);
            pose.fx.hearts = clamp(pose.fx.hearts, 0.0, 1.0);
            pose.fx.stars = clamp(pose.fx.stars, 0.0, 1.0);
            pose.fx.impact_l = clamp(pose.fx.impact_l, 0.0, 1.0);
            pose.fx.impact_r = clamp(pose.fx.impact_r, 0.0, 1.0);
            pose.fx.purr = clamp(pose.fx.purr, 0.0, 1.0);
            pose.fx.meow = clamp(pose.fx.meow, 0.0, 1.0);
            pose.fx.loud = clamp(pose.fx.loud, 0.0, 1.0);
            pose.eyes.open = clamp(pose.eyes.open, 0.0, 1.0);
            pose.eyes.happy = clamp(pose.eyes.happy, 0.0, 1.0);
            pose.eyes.dizzy = clamp(pose.eyes.dizzy, 0.0, 1.0);
            for i in 0..4 {
                let roll = pose.root.roll;
                let leg = pose.leg_mut(i);
                leg.curl = clamp(leg.curl, 0.0, 1.0);
                if roll == 0.0 { leg.y = leg.y.max(0.0); }
            }
            if self.blend.t >= self.blend.dur * 1.6 { self.blend.active = false; }
        }
        self.zq = self.xq;
        self.xq = self.nq;
        self.lq = dt;

        self.nv = if matches!(ka_clip, ClipId::Sleep | ClipId::SpinFall | ClipId::Purr360) {
            pose.fx.phase
        } else {
            frac(self.nv + dt * 0.35)
        };
        pose.fx.phase = self.nv;
        if ka_clip == ClipId::SpinFall { self.sv = pose.eyes.phase; } else { pose.eyes.phase = self.sv; }

        self.yv += ((if ua_busy { 1.0 } else { 0.0 }) - self.yv) * (1.0 - (-dt / 0.06).exp());
        if self.yv < 0.004 { self.yv = 0.0; self.uq_spin = 0.0; } else { self.uq_spin += dt * self.spin_rate; }
        pose.spinner.alpha = (self.yv * 1.02).min(1.0);
        pose.spinner.phase = frac(self.spin0 + self.uq_spin);

        self.apply_secondary_springs(&mut pose, dt, h_vel, n_w, o_w);

        let want_perch = self.fun_anims && self.edge_perch && !self.grab_s.active && !self.paw.active && !self.dash.active
            && (ka_clip == ClipId::Sit || (ka_clip == ClipId::Idle && self.na == ClipId::Idle && self.xa > 0.4));
        self.perch_w += ((if want_perch { 1.0 } else { 0.0 }) - self.perch_w) * (1.0 - (-dt / 0.18).exp());
        if self.perch_w < 0.005 { self.perch_w = 0.0; }
        if self.perch_w > 0.0 && !self.ka {
            self.perch_clock += dt;
            let sw = (self.perch_clock * 2.1).sin();
            let sw_lag = (self.perch_clock * 2.1 - 0.55).sin();
            pose.tail.lift = mix(pose.tail.lift, -22.0 * DEG, self.perch_w);
            pose.tail.ground = mix(pose.tail.ground, 0.0, self.perch_w);
            pose.tail.side = mix(pose.tail.side, sw * 34.0 * DEG, self.perch_w);
            pose.tail.curl_side = mix(pose.tail.curl_side, sw_lag * 30.0 * DEG, self.perch_w);
            pose.tail.curl_up = mix(pose.tail.curl_up, -14.0 * DEG, self.perch_w);
            let flick = (self.perch_clock * 1.15).sin().max(0.0).powi(16);
            pose.ear_r.splay += 14.0 * DEG * flick * self.perch_w;
        }

        let mut bonus_hop = 0.0;
        if self.clip_pop_t > 0.0 {
            self.clip_pop_t = (self.clip_pop_t - dt / 0.50).max(0.0);
            let u_pop = 1.0 - self.clip_pop_t;
            let arc = (PI * u_pop).sin();
            if !self.ka {
                bonus_hop += 18.0 * arc;
                pose.root.squash *= 1.0 + 0.14 * (TAU * u_pop).sin();
                pose.ear_l.pitch += -18.0 * DEG * arc;
                pose.ear_r.pitch += -18.0 * DEG * arc;
                pose.ear_l.splay += -10.0 * DEG * arc;
                pose.ear_r.splay += -10.0 * DEG * arc;
                pose.head.pitch += -14.0 * DEG * arc;
                pose.tail.lift += 28.0 * DEG * arc;
                pose.tail.wave += 0.35 * arc;
                pose.eyes.happy = pose.eyes.happy.max(0.75 * arc);
            }
        }
        if self.clip_deliver_t > 0.0 {
            self.clip_deliver_t = (self.clip_deliver_t - dt / 0.38).max(0.0);
            let arc = (PI * (1.0 - self.clip_deliver_t)).sin();
            if !self.ka {
                pose.chest.z += 5.5 * arc;
                pose.head.z += 6.0 * arc;
                pose.head.pitch += 10.0 * DEG * arc;
                pose.tail.lift += 18.0 * DEG * arc;
                pose.eyes.happy = pose.eyes.happy.max(0.85 * arc);
            }
        }
        if self.clip_toss_t > 0.0 {
            self.clip_toss_t += dt / 0.40;
            if self.clip_toss_t >= 1.0 {
                self.clip_toss_t = 0.0;
                self.clip_note_alpha = 0.0;
            } else {
                self.clip_note_alpha = 1.0 - ss(0.45, 1.0, self.clip_toss_t);
            }
        } else if self.lv < self.clip_carry_until {
            let rem = (self.clip_carry_until - self.lv) / 1000.0;
            self.clip_note_alpha = if rem < 0.7 { clamp(rem / 0.7, 0.0, 1.0) } else { 1.0 };
        } else {
            self.clip_note_alpha = (self.clip_note_alpha - dt / 0.25).max(0.0);
        }

        if self.startle_t > 0.0 {
            self.startle_t = (self.startle_t - dt / 0.58).max(0.0);
            let u_st = 1.0 - self.startle_t;
            let hop_u = clamp(u_st / 0.28, 0.0, 1.0);
            let hop_arc = if u_st < 0.28 { 4.0 * hop_u * (1.0 - hop_u) } else { 0.0 };
            let arch_env = ss(0.05, 0.20, u_st) * (1.0 - ss(0.72, 1.0, u_st));
            let ear_env = ss(0.0, 0.08, u_st) * (1.0 - ss(0.75, 1.0, u_st));
            let hiss_env = ss(0.04, 0.15, u_st) * (1.0 - ss(0.62, 0.90, u_st));
            if !self.ka {
                bonus_hop += 15.0 * hop_arc;
                pose.root.squash *= 1.0 + 0.10 * hop_arc - 0.08 * ss(0.25, 0.34, u_st) * (1.0 - ss(0.34, 0.48, u_st));
                pose.root.z += -5.5 * arch_env;
                pose.chest.y += 7.5 * arch_env;
                pose.pelvis.y += 9.0 * arch_env;
                pose.chest.z += -4.5 * arch_env;
                pose.pelvis.z += 5.5 * arch_env;
                pose.head.y += -6.5 * arch_env;
                pose.head.z += -7.0 * ear_env;
                pose.head.pitch += -14.0 * DEG * ear_env;
                pose.ear_l.pitch += 44.0 * DEG * ear_env;
                pose.ear_r.pitch += 44.0 * DEG * ear_env;
                pose.ear_l.splay += 48.0 * DEG * ear_env;
                pose.ear_r.splay += 48.0 * DEG * ear_env;
                pose.tail.lift = mix(pose.tail.lift, 92.0 * DEG, ear_env);
                pose.tail.curl_up = mix(pose.tail.curl_up, 4.0 * DEG, ear_env);
                pose.tail.wave += 0.32 * arch_env;
                pose.tail.phase += u_st * 5.5 * TAU;
                pose.eyes.open = clamp(pose.eyes.open + 0.25 * ear_env, 0.0, 1.25);
                pose.eyes.happy = 0.0;
                pose.mouth.open = pose.mouth.open.max(0.55 * hiss_env);
            }
        }

        self.hq = (self.hq - dt / 0.3).max(0.0);
        let qv = if self.ka { 0.0 } else { 4.5 * ss(9.0, 15.0, self.v_yaw.abs()) * if ka_clip == ClipId::Idle { 1.0 } else { 0.0 } };
        let hv = if self.ka { 0.0 } else { self.oq + 11.0 * (PI * self.hq).sin() + qv + bonus_hop };
        if hv > 0.0 {
            pose.root.y += hv;
            pose.shadow.scale *= 1.0 - 0.012 * hv;
            pose.shadow.alpha *= 1.0 - 0.015 * hv;
        }
        self.apply_foot_pinning(&mut pose, dt, ka_clip, paw_mask, hv);
        pose.root.yaw += self.q_yaw;

        let st_name = if ka_clip == ClipId::SpinFall {
            "spinFall"
        } else if self.paw.active {
            match self.paw.side { PawSide::Left => "pawLeft", PawSide::Right => "pawRight", PawSide::Both => "pawBoth" }
        } else if self.grab_s.active && self.grab_s.on {
            "stretch"
        } else if self.meow_s.active {
            "meow"
        } else if ka_clip == ClipId::Purr360 || ka_clip == ClipId::Roll {
            clips.meta(ka_clip).name
        } else if ua_busy {
            "loading"
        } else if ka_clip == ClipId::Idle {
            if self.turn_goal.active { "walk" } else { clips.meta(self.na).name }
        } else {
            clips.meta(ka_clip).name
        };

        self.last_out = FrameOut {
            pose,
            x: self.to_scr_x(self.t_pos.x),
            y: self.to_scr_y(self.t_pos.z),
            scale: self.ga,
            hot_x: self.ra.x,
            hot_y: self.ra.y,
            grip: if self.grab_s.active && self.grab_s.g > 0.02 {
                GripOut { valid: true, x: self.to_scr_x(self.grab_s.x), y: self.to_scr_y(self.grab_s.z), g: self.grab_s.g }
            } else {
                GripOut::default()
            },
            clip_note_alpha: self.clip_note_alpha,
            clip_note_toss: self.clip_toss_t,
            state: st_name,
        };
        self.has_last_out = true;
        &self.last_out
    }

    fn init_facts(&mut self) {
        let clips = CatClips::instance();
        let mut bi = 0usize;
        for i in 0..TOTAL_FIELDS {
            if CatPose::is_excluded_from_blend(i) { continue; }
            self.blend_map[bi] = i;
            self.blend_is_angle[bi] = CatPose::is_angle_field(i);
            self.blend_is_tail[bi] = CatPose::part_group(i) == 4;
            if i == 3 { self.root_yaw_blend_idx = bi; }
            bi += 1;
        }
        let sit0 = clips.eval(ClipId::Sit, 0.0, -45.0 * DEG, 1.0);
        let mut best_err = 1e9f64;
        self.sit_at = 0.0;
        for w in 0..=80 {
            let t = 0.6 * w as f64 / 80.0;
            let p = clips.eval(ClipId::LieDown, t, -45.0 * DEG, 1.0);
            let e = (p.pelvis.x - sit0.pelvis.x).powi(2) + (p.pelvis.y - sit0.pelvis.y).powi(2) + (p.pelvis.z - sit0.pelvis.z).powi(2)
                + (p.chest.x - sit0.chest.x).powi(2) + (p.chest.y - sit0.chest.y).powi(2) + (p.chest.z - sit0.chest.z).powi(2)
                + (p.head.x - sit0.head.x).powi(2) + (p.head.y - sit0.head.y).powi(2) + (p.head.z - sit0.head.z).powi(2);
            if e < best_err { best_err = e; self.sit_at = t; }
        }
        let idle0 = clips.eval(ClipId::Idle, 0.0, -45.0 * DEG, 1.0);
        self.rise_at = 0.35;
        for g in 0..=100 {
            if clips.eval(ClipId::Wake, g as f64 / 100.0, -45.0 * DEG, 1.0).pelvis.y > 0.8 * idle0.pelvis.y {
                self.rise_at = g as f64 / 100.0;
                break;
            }
        }
        let build_gait = |id: ClipId| -> GaitFact {
            let mut out = GaitFact { stride: clips.meta(id).stride_length, mid: [0.0; 4], air: [0.0; 72] };
            let mut mn = [1e9f64; 4];
            let mut mx = [-1e9f64; 4];
            let mut uq = [false; 72];
            for k in 0..72 {
                let p = clips.eval(id, k as f64 / 72.0, -45.0 * DEG, 1.0);
                let mut min_y = 1e9f64;
                for i in 0..4 {
                    min_y = min_y.min(p.leg(i).y);
                    mn[i] = mn[i].min(p.leg(i).z);
                    mx[i] = mx[i].max(p.leg(i).z);
                }
                uq[k] = min_y > 0.4;
            }
            for i in 0..4 { out.mid[i] = 0.5 * (mn[i] + mx[i]); }
            for k in 0..72 {
                if !uq[k] { out.air[k] = -1.0; continue; }
                let mut pq = 0usize;
                let mut wq = 0usize;
                while pq < 72 && uq[(k + 72 - pq - 1) % 72] { pq += 1; }
                while wq < 72 && uq[(k + wq + 1) % 72] { wq += 1; }
                out.air[k] = (pq as f64 + 0.5) / (pq + wq + 1) as f64;
            }
            out
        };
        self.gait_walk = build_gait(ClipId::Walk);
        self.gait_run = build_gait(ClipId::Run);
        self.oa = CatClips::REACH_Z + 1.8;
        self.hit_at = CatClips::PAW_HIT;
        let sp0 = clips.eval(ClipId::Loading, 0.0, -45.0 * DEG, 1.0).spinner.phase;
        let sp1 = clips.eval(ClipId::Loading, 0.02, -45.0 * DEG, 1.0).spinner.phase;
        self.spin0 = sp0;
        self.spin_rate = ((sp1 - sp0 + 1.0) % 1.0) / 0.02 / clips.meta(ClipId::Loading).duration;
    }

    fn pack_blend(&self, pose: &CatPose) -> [f64; BLEND_FIELDS] {
        let all = pose.pack_all();
        let mut out = [0.0f64; BLEND_FIELDS];
        for i in 0..BLEND_FIELDS {
            out[i] = all[self.blend_map[i]];
        }
        out
    }

    fn unpack_blend(&self, input: &[f64; BLEND_FIELDS], pose: &mut CatPose) {
        let mut all = pose.pack_all();
        for i in 0..BLEND_FIELDS {
            all[self.blend_map[i]] = input[i];
        }
        *pose = CatPose::from_packed(&all);
    }

    fn start_blend(&mut self, dur: f64) {
        self.blend = BlendState { active: true, dur, t: 0.0, fresh: true };
    }

    fn switch_state(&mut self, next: ClipId, blend_dur: f64, start_t: f64) {
        if is_trick(self.play.name) || matches!(self.play.name, ClipId::LieDown | ClipId::TailChase) {
            let s = self.xq[self.root_yaw_blend_idx];
            self.q_yaw = CatPose::wrap(self.q_yaw + s);
            self.g_yaw = CatPose::wrap(self.g_yaw + s);
            self.zq[self.root_yaw_blend_idx] -= s;
            self.xq[self.root_yaw_blend_idx] = 0.0;
            self.v_yaw = 0.0;
        }
        self.play = PlayState { name: next, t: start_t, ..PlayState::default() };
        self.start_blend(blend_dur);
    }

    fn start_dash(&mut self) {
        let dist = ((self.wq(self.ra.x) - self.t_pos.x).hypot(self.bq(self.ra.y) - self.t_pos.z) - self.oa).max(0.0);
        if self.is_classic_follow() {
            self.dash = DashState { active: true, v: 0.0, max: clamp(dist / 0.3, 500.0, 9000.0) };
            return;
        }
        let factor = self.follow_multiplier();
        let cur_spd = self.l_vel.x.hypot(self.l_vel.z).min(900.0 * factor);
        self.dash = DashState { active: true, v: cur_spd.max(220.0 * factor), max: clamp(dist / 0.32, 650.0, 2600.0) * factor };
    }

    fn check_shake(&mut self, now_ms: f64) {
        self.shake_res = self.shake.read(now_ms);
        if self.shake_res.n >= 2 { self.d_ms = now_ms; }
        if self.shake_res.kind != 0 {
            if self.play.name == ClipId::SpinFall || self.grab_s.active || !self.ha_ok || now_ms < self.da_ms { return; }
            if self.shake_res.kind == 2 && (self.s_trick || now_ms < self.n_ms || self.play.name == ClipId::Purr360) { return; }
            self.pending_trick = Some(if self.shake_res.kind == 1 { ClipId::SpinFall } else { ClipId::Purr360 });
            self.pending_spin_dir = if self.shake_res.kind == 1 { self.shake_res.spin_dir } else { 1.0 };
            self.ha_ok = false;
        }
    }

    fn wake_up(&mut self, fast: bool) {
        let i = self.play.name;
        if matches!(i, ClipId::Sit | ClipId::Loading | ClipId::Roll) || (i == ClipId::LieDown && self.play.t < self.sit_at + 0.12) {
            self.switch_state(ClipId::Idle, 0.17, 0.0);
            self.na = ClipId::Idle;
            self.wa = 0.0;
        } else if i == ClipId::Purr360 || is_fun_clip(i) {
            self.switch_state(ClipId::Idle, 0.14, 0.0);
            self.na = ClipId::Idle;
            self.wa = 0.0;
        } else if matches!(i, ClipId::LieDown | ClipId::Sleep) {
            self.switch_state(ClipId::Wake, if i == ClipId::Sleep { 0.05 } else { 0.12 }, if fast { 0.08 } else { 0.0 });
            self.play.full = !fast;
        } else if i == ClipId::Wake && fast && self.play.full {
            if self.play.t > self.rise_at {
                self.switch_state(ClipId::Idle, 0.16, 0.0);
                self.na = ClipId::Idle;
                self.wa = 0.0;
            } else {
                self.play.full = false;
            }
        }
    }

    fn queue_paw(&mut self, side: PawSide) {
        if self.play.name == ClipId::Purr360 {
            self.switch_state(ClipId::Idle, 0.12, 0.0);
        }
        if is_rest_clip(self.play.name) || matches!(self.play.name, ClipId::Wake | ClipId::Loading | ClipId::Roll) {
            self.switch_state(ClipId::Idle, 0.13, 0.0);
            self.wa = 0.0;
            self.na = ClipId::Idle;
        }
        if !self.paw.active {
            self.paw = PawState { active: true, side, ..PawState::default() };
            self.paw_q.clear();
            return;
        }
        if self.paw_q.len() < 3 { self.paw_q.push(side); } else { self.paw_q[2] = side; }
    }

    fn enter_rest(&mut self, id: ClipId) {
        self.za = None;
        self.xa = if id == ClipId::Sleep { 2.2 } else { 1.0 };
        self.switch_state(id, if id == ClipId::LieDown { 0.16 } else { 0.32 }, 0.0);
    }

    fn pointer_vel(&self) -> (f64, f64) {
        let h = &self.ra.hist;
        if h.len() < 2 { return (0.0, 0.0); }
        let big_i = self.lv.max(h.last().unwrap().t);
        let e = big_i - 50.0;
        let mut s = h.len() - 1;
        while s > 0 && h[s].t > e { s -= 1; }
        let mut u = h[s];
        if u.t < e && s + 1 < h.len() {
            let d = h[s + 1];
            let frac_t = clamp((e - u.t) / (d.t - u.t).max(1.0), 0.0, 1.0);
            u = if d.t - u.t > 120.0 { d } else { HistPt { x: mix(u.x, d.x, frac_t), y: mix(u.y, d.y, frac_t), t: e } };
        }
        let m = h.last().unwrap();
        ((m.x - u.x) / 0.05, (m.y - u.y) / 0.05)
    }

    fn pick_rest_yaw(&self) -> f64 {
        let i = CatPose::wrap(self.q_yaw);
        const LO: f64 = -1.35;
        const HI: f64 = -0.5;
        let penalty = |d: f64| -> f64 {
            let (sn, cs) = d.sin_cos();
            let u = self.to_scr_x(self.wq(self.ra.x) - self.oa * sn);
            let k = self.to_scr_y(self.bq(self.ra.y) - self.oa * cs);
            let px = (20.0 - u / self.ga).max(0.0).max(u / self.ga - (self.pa / self.ga - 20.0));
            let north_cover = ((-cs - 0.35) / 0.65).clamp(0.0, 1.0) * ((0.75 - sn.abs()) / 0.75).clamp(0.0, 1.0);
            0.06 * px + 18.0 * north_cover + if k > 60.0 * self.ga && k < self.uq_bound { 0.0 } else { 50.0 }
        };
        if i > LO && i < HI && penalty(i) == 0.0 { return i; }
        let mut best_u = i;
        let mut best_cost = 1e9f64;
        for d in -20..=20i32 {
            let u = d as f64 * PI / 20.0;
            let cost = CatPose::wrap(u - i).abs() + 3.0 * CatPose::wrap(u - clamp(u, LO + 0.25, HI - 0.25)).abs() + penalty(u);
            if cost < best_cost { best_cost = cost; best_u = u; }
        }
        best_u
    }

    fn step_move(&mut self, dt: f64, target: Vec2, vel: Vec2) {
        let mut s = target.x - self.t_pos.x;
        let mut u = target.z - self.t_pos.z;
        let mut m = s.hypot(u).max(1e-6);
        let d = vel.x.hypot(vel.z * FQ);
        if !self.p_follow && self.l_evade > 7.0 && d > 110.0 && self.ev == 0.0 && !self.turn_goal.active && m < 1.25 * self.oa {
            self.p_follow = true;
        }
        if self.p_follow && (d < 70.0 || self.ev > 0.0 || m > 1.35 * self.oa || s * vel.x + u * vel.z > 0.3 * self.oa * vel.x.hypot(vel.z)) {
            self.p_follow = false;
        }
        let u_lead = mix(0.045, 0.115, ss(150.0, 420.0, d)) * (1.0 - self.ev);
        let (mut kx, mut fz) = (vel.x * u_lead, vel.z * u_lead);
        let v_lead = kx.hypot(fz);
        let ba = 1.6 * self.oa;
        if v_lead > ba { kx *= ba / v_lead; fz *= ba / v_lead; }
        let (ua, aa) = (s + kx, u + fz);
        if self.turn_goal.active {
            self.g_yaw = CatPose::wrap(self.g_yaw + clamp(CatPose::wrap(self.turn_goal.to - self.g_yaw), -self.turn_goal.w * dt, self.turn_goal.w * dt));
        } else if self.p_follow {
            self.g_yaw = vel.x.atan2(vel.z);
        } else if self.ev < 0.3 && ua.hypot(aa) > mix(0.45, 0.2, ss(150.0, 420.0, d)) * self.oa {
            self.g_yaw = ua.atan2(aa);
        }

        let mut n = CatPose::wrap(self.g_yaw - self.q_yaw);
        if n.abs() > 2.6 && self.r_turn == 0.0 {
            self.r_turn = if self.q_yaw.sin() > 0.0 { -1.0 } else { 1.0 };
        }
        let sgn_n = if n > 0.0 { 1.0 } else if n < 0.0 { -1.0 } else { 0.0 };
        if n.abs() > 2.4 && self.r_turn != 0.0 && sgn_n != self.r_turn {
            n += TAU * self.r_turn;
        } else {
            self.r_turn = if n.abs() > 0.6 { sgn_n } else { 0.0 };
        }

        const OMEGA: f64 = 21.0;
        let acc = OMEGA * OMEGA * n - 2.0 * OMEGA * self.v_yaw;
        self.v_yaw = clamp(self.v_yaw + acc * dt, -17.0, 17.0);
        self.q_yaw = CatPose::wrap(self.q_yaw + self.v_yaw * dt);

        let (prev_x, prev_z) = (self.t_pos.x, self.t_pos.z);
        if self.turn_goal.active {
            let dx = target.x - self.oa * self.q_yaw.sin() - self.t_pos.x;
            let dz = target.z - self.oa * self.q_yaw.cos() - self.t_pos.z;
            let dist = dx.hypot(dz).max(1e-9);
            let ta = (700.0 * dt / dist).min(1.0);
            self.t_pos.x += dx * ta;
            self.t_pos.z += dz * ta;
        } else if m > self.oa {
            let x = m - self.oa;
            let ga;
            if self.dash.active {
                if self.is_classic_follow() {
                    self.dash.max = self.dash.max.max(x / 0.35);
                    self.dash.v = (self.dash.v + self.dash.max / 0.07 * dt).min(self.dash.max).min(x / 0.055 + 40.0);
                } else {
                    let factor = self.follow_multiplier();
                    self.dash.max = (2600.0 * factor).min(self.dash.max.max(x / 0.35 * factor));
                    self.dash.v = (self.dash.v + (self.dash.max / 0.09).max(3600.0 * factor) * dt).min(self.dash.max).min(x / 0.065 + 60.0);
                }
                ga = (x - self.dash.v * dt).max(0.0);
                if ga < 5.0 { self.dash.active = false; }
            } else if self.is_classic_follow() {
                ga = (x * (-dt / 0.026).exp()).min(34.0);
            } else {
                let factor = self.follow_multiplier();
                let target_spd = mix(720.0, 2400.0, ss(35.0, 380.0, x)) * factor;
                self.chase_v = target_spd.min(self.chase_v + 6800.0 * factor * dt);
                let tau = clamp(0.028 / factor.sqrt(), 0.015, 0.056);
                let want_step = x * (1.0 - (-dt / tau).exp());
                ga = (x - want_step.min(self.chase_v * dt)).max(0.0);
            }
            self.t_pos.x += s / m * (x - ga);
            self.t_pos.z += u / m * (x - ga);
        } else {
            self.dash.active = false;
            self.chase_v = (720.0 * self.follow_multiplier()).max(self.chase_v * (-dt / 0.08).exp());
        }

        if !self.turn_goal.active && !self.dash.active {
            s = target.x - self.t_pos.x;
            u = target.z - self.t_pos.z;
            m = s.hypot(u).max(1e-6);
            let (x_sn, g_cs) = self.q_yaw.sin_cos();
            let ta = if m < 0.45 * self.oa { 1.0 } else { ss(-0.1, 0.7, (s * x_sn + u * g_cs) / m) };
            let (na, cq) = (s - self.oa * x_sn, u - self.oa * g_cs);
            let k = na.hypot(cq);
            let denom = na.hypot(cq * FQ).max(1e-9);
            let sa = 200.0 * (k / denom) * ta * (1.0 - 0.92 * ss(260.0, 700.0, d)) * (if m < self.oa + 0.5 { 1.0 } else { 0.4 }) * (if self.p_follow { 0.15 } else { 1.0 });
            let da = ss(4.0, 13.0, self.l_evade) * (1.0 - ss(95.0, 125.0, d));
            let proj = vel.x * x_sn + vel.z * g_cs;
            let ka = (1.0 - 0.85 * da * ss(4.0, 25.0, -proj)) * (k * (1.0 - (-dt / 0.06).exp())).min(sa * dt);
            if k > 1e-6 { self.t_pos.x += na / k * ka; self.t_pos.z += cq / k * ka; }
            if proj < -4.0 {
                self.l_evade = (self.l_evade - proj * dt * x_sn.hypot(g_cs * FQ)).min(60.0);
                let dq = vel.x * g_cs - vel.z * x_sn;
                if if dq.abs() > 0.3 * d { self.l_evade < 10.0 } else { self.ea_dir == 0.0 } {
                    self.ea_dir = if dq.abs() > 0.3 * d { if dq > 0.0 { -1.0 } else { 1.0 } } else if x_sn > 0.0 { 1.0 } else { -1.0 };
                }
                let bq = (5.5 * da * -proj).min(430.0) * dt;
                self.t_pos.x += g_cs * bq * self.ea_dir;
                self.t_pos.z -= x_sn * bq * self.ea_dir;
            } else {
                self.l_evade = (self.l_evade - 40.0 * dt - proj.max(0.0) * dt).max(0.0);
                if self.l_evade == 0.0 { self.ea_dir = 0.0; }
            }
        }
        self.l_vel.x = (self.t_pos.x - prev_x) / dt;
        self.l_vel.z = (self.t_pos.z - prev_z) / dt;
    }

    fn match_gait_phase(&self, id: ClipId) -> f64 {
        let clips = CatClips::instance();
        let mut best_p = 0.0;
        let mut best_err = 1e9f64;
        let (sn, cs) = self.q_yaw.sin_cos();
        for m in 0..24 {
            let d = clips.eval(id, m as f64 / 24.0, -45.0 * DEG, 1.0);
            let mut u = 0.0;
            for k in 0..4 {
                if !self.feet[k].inited { return 0.0; }
                let (vx, vz) = (self.feet[k].x - self.t_pos.x, self.feet[k].z - self.t_pos.z);
                let ua = vx * sn + vz * cs;
                u += (ua - d.leg(k).z).powi(2) + 2.0 * (self.feet[k].y - d.leg(k).y).powi(2);
            }
            if u < best_err { best_err = u; best_p = m as f64 / 24.0; }
        }
        best_p
    }

    fn apply_paw_overlay(&mut self, pose: &mut CatPose, dt: f64) {
        let clips = CatClips::instance();
        let cid = match self.paw.side { PawSide::Left => ClipId::PawLeft, PawSide::Right => ClipId::PawRight, PawSide::Both => ClipId::PawBoth };
        let s = if self.paw_q.is_empty() { 1.0 } else { 1.7 };
        self.paw.t += dt / clips.meta(cid).duration * if self.paw.t < self.hit_at { s } else { s * 1.25 };
        if self.paw.t >= self.hit_at && !self.paw.hit {
            self.paw.hit = true;
            self.paw.hx = self.c_pos.x;
            self.paw.hz = self.c_pos.z;
        }
        if !self.paw_q.is_empty() && self.paw.hit && self.paw.t > self.hit_at + 0.08 {
            let nxt = self.paw_q.remove(0);
            self.paw = PawState { active: true, side: nxt, t: 0.1, chained: true, ..PawState::default() };
            self.start_blend(0.07);
        }
        if self.paw.t >= 1.0 {
            self.paw.active = false;
            self.xa = 0.0;
            return;
        }
        let cid = match self.paw.side { PawSide::Left => ClipId::PawLeft, PawSide::Right => ClipId::PawRight, PawSide::Both => ClipId::PawBoth };
        let m = clips.eval(cid, self.paw.t, self.q_yaw, 1.0);
        let d = clips.eval(cid, 0.0, self.q_yaw, 1.0);
        let mask = match self.paw.side { PawSide::Left => 1, PawSide::Right => 2, PawSide::Both => 3 };
        let k = if self.na == ClipId::Idle { 0.0 } else { 1.0 };
        if !self.paw.has_mv { self.paw.mv = k; self.paw.has_mv = true; } else { self.paw.mv += (k - self.paw.mv) * (1.0 - (-dt / 0.05).exp()); }
        let f = (if self.paw.chained { 1.0 } else { ss(0.0, 0.1, self.paw.t) }) * (1.0 - ss(0.76, 1.0, self.paw.t));
        let v = self.paw.mv;
        let (wr, wp, wc, wo, wl) = (1.0 - 0.6 * v, 1.0 - 0.55 * v, 1.0 - 0.3 * v, 1.0 - 0.15 * v, 1.0 - v);

        pose.root.x += (m.root.x - d.root.x) * wr; pose.root.y += (m.root.y - d.root.y) * wr; pose.root.z += (m.root.z - d.root.z) * wr;
        pose.root.yaw += (m.root.yaw - d.root.yaw) * wr; pose.root.pitch += (m.root.pitch - d.root.pitch) * wr; pose.root.roll += (m.root.roll - d.root.roll) * wr;
        pose.root.pivot_y += (m.root.pivot_y - d.root.pivot_y) * wr; pose.root.squash += (m.root.squash - d.root.squash) * wr;
        pose.pelvis.x += (m.pelvis.x - d.pelvis.x) * wp; pose.pelvis.y += (m.pelvis.y - d.pelvis.y) * wp; pose.pelvis.z += (m.pelvis.z - d.pelvis.z) * wp; pose.pelvis.roll += (m.pelvis.roll - d.pelvis.roll) * wp;
        pose.chest.x += (m.chest.x - d.chest.x) * wc; pose.chest.y += (m.chest.y - d.chest.y) * wc; pose.chest.z += (m.chest.z - d.chest.z) * wc; pose.chest.roll += (m.chest.roll - d.chest.roll) * wc;
        pose.head.x += (m.head.x - d.head.x) * wo; pose.head.y += (m.head.y - d.head.y) * wo; pose.head.z += (m.head.z - d.head.z) * wo;
        pose.head.yaw += (m.head.yaw - d.head.yaw) * wo; pose.head.pitch += (m.head.pitch - d.head.pitch) * wo; pose.head.roll += (m.head.roll - d.head.roll) * wo;
        pose.ear_l.pitch += (m.ear_l.pitch - d.ear_l.pitch) * wo; pose.ear_l.splay += (m.ear_l.splay - d.ear_l.splay) * wo;
        pose.ear_r.pitch += (m.ear_r.pitch - d.ear_r.pitch) * wo; pose.ear_r.splay += (m.ear_r.splay - d.ear_r.splay) * wo;
        pose.tail.lift += (m.tail.lift - d.tail.lift) * wo; pose.tail.side += (m.tail.side - d.tail.side) * wo;
        pose.tail.curl_up += (m.tail.curl_up - d.tail.curl_up) * wo; pose.tail.curl_side += (m.tail.curl_side - d.tail.curl_side) * wo;
        pose.tail.wave += (m.tail.wave - d.tail.wave) * wo; pose.tail.phase += (m.tail.phase - d.tail.phase) * wo; pose.tail.ground += (m.tail.ground - d.tail.ground) * wo;
        pose.eyes.open += (m.eyes.open - d.eyes.open) * wo; pose.eyes.look_x += (m.eyes.look_x - d.eyes.look_x) * wo; pose.eyes.look_y += (m.eyes.look_y - d.eyes.look_y) * wo;
        pose.eyes.happy += (m.eyes.happy - d.eyes.happy) * wo; pose.eyes.dizzy += (m.eyes.dizzy - d.eyes.dizzy) * wo; pose.eyes.phase += (m.eyes.phase - d.eyes.phase) * wo;
        pose.mouth.open += (m.mouth.open - d.mouth.open) * wo;
        pose.fx.impact_l += m.fx.impact_l - d.fx.impact_l;
        pose.fx.impact_r += m.fx.impact_r - d.fx.impact_r;
        for i in 0..4 {
            let ml = *m.leg(i);
            let d0 = *d.leg(i);
            let dl = pose.leg_mut(i);
            if ((mask >> i) & 1) != 0 {
                dl.x = mix(dl.x, ml.x, f); dl.y = mix(dl.y, ml.y, f); dl.z = mix(dl.z, ml.z, f); dl.curl = mix(dl.curl, ml.curl, f);
            } else {
                dl.x += (ml.x - d0.x) * wl; dl.y += (ml.y - d0.y) * wl; dl.z += (ml.z - d0.z) * wl; dl.curl += (ml.curl - d0.curl) * wl;
            }
        }
    }

    fn apply_secondary_springs(&mut self, i: &mut CatPose, dt: f64, e: Vec2, s: f64, u: f64) {
        let d = self.play.name;
        let idle_active = d == ClipId::Idle && !self.ka;
        let target_w = if idle_active { 1.0 } else if matches!(d, ClipId::Sit | ClipId::Loading) { 0.25 } else { 0.0 };
        self.gaze.w += (target_w - self.gaze.w) * (1.0 - (-dt / 0.09).exp());
        let f = dt * 0.25;
        let dec = 1.0 - (-f / 0.03).exp();
        for _ in 0..4 {
            self.ev_s.vx += (self.l_vel.x - self.ev_s.vx) * dec;
            self.ev_s.vz += (self.l_vel.z - self.ev_s.vz) * dec;
            self.ev_s.ax += ((self.ev_s.vx - self.ev_s.tx) * 300.0 - self.ev_s.ax * 17.0) * f;
            self.ev_s.az += ((self.ev_s.vz - self.ev_s.tz) * 300.0 - self.ev_s.az * 17.0) * f;
            self.ev_s.tx += self.ev_s.ax * f;
            self.ev_s.tz += self.ev_s.az * f;
            self.mv_s.v += ((clamp(self.v_yaw, -9.0, 9.0) * 0.075 - self.mv_s.x) * 210.0 - self.mv_s.v * 13.0) * f;
            self.mv_s.x += self.mv_s.v * f;
        }
        if self.ka { return; }
        let (ba, v) = self.q_yaw.sin_cos();
        let (ua, aa) = (self.ev_s.tx - self.ev_s.vx, self.ev_s.tz - self.ev_s.vz);
        let n = self.gaze.w;
        let o = soft_sat((ua * ba + aa * v) * 0.02, 6.0) * n;
        let h = soft_sat((ua * v - aa * ba) * 0.016, 4.0) * n;
        i.pelvis.z += o * 0.4; i.chest.z += o * 0.8; i.head.z += o * 1.35;
        i.head.y -= o.abs() * 0.3; i.chest.y -= o.abs() * 0.15; i.head.pitch += o * 0.022;
        i.pelvis.x += h * 0.3; i.chest.x += h * 0.6; i.head.x += h * 1.1; i.head.roll -= h * 0.02;
        i.ear_l.pitch += (-o).max(0.0) * 0.02;
        i.ear_r.pitch += (-o).max(0.0) * 0.02;
        let aa_tail = soft_sat(self.mv_s.x, 0.75) * n;
        i.tail.side -= aa_tail * 0.6;
        i.tail.curl_side -= aa_tail * 1.5;
        i.tail.curl_up += soft_sat(o * 0.05, 0.3);

        let ma = s + e.x * 0.12 - self.t_pos.x;
        let x = u + e.z * 0.12 - self.t_pos.z;
        let ga = ma.hypot(x);
        let (mut ta, mut na, mut cq) = (0.0, 0.0, 0.0);
        if idle_active && ga > 0.5 * self.oa {
            let sa = CatPose::wrap(ma.atan2(x) - self.q_yaw);
            ta = clamp(sa, -0.85, 0.85) * if sa.abs() > 2.6 { 0.3 } else { 1.0 };
            na = clamp(sa * 1.4, -1.0, 1.0);
            cq = -clamp((self.oa - ga) / self.oa, 0.0, 0.6) - if self.paw.active { 0.35 } else { 0.0 };
        }
        let k = 1.0 - (-dt / 0.055).exp();
        self.gaze.yaw += (ta * 0.8 - self.gaze.yaw) * k;
        self.gaze.ex += (na - self.gaze.ex) * k;
        self.gaze.ey += (cq - self.gaze.ey) * k;
        i.head.yaw += self.gaze.yaw * n;
        i.head.roll -= self.gaze.yaw * 0.12 * n;
        i.eyes.look_x = clamp(i.eyes.look_x + self.gaze.ex * n, -1.0, 1.0);
        i.eyes.look_y = clamp(i.eyes.look_y + self.gaze.ey * n, -1.0, 1.0);
    }

    fn apply_foot_pinning(&mut self, pose: &mut CatPose, dt: f64, e: ClipId, paw_mask: i32, hop_y: f64) {
        let clips = CatClips::instance();
        let m = self.q_yaw + pose.root.yaw;
        let (u, d) = m.sin_cos();
        let (k, f) = (self.t_pos.x + pose.root.x, self.t_pos.z + pose.root.z);
        let v = matches!(e, ClipId::Idle | ClipId::Sit | ClipId::Loading);
        let ba = hop_y > 1.2 || !v;
        let active_steps = self.feet.iter().filter(|ft| ft.inited && ft.stepping).count();
        let aa = self.rq < 14.0 && self.v_yaw.abs() < 0.6;
        let n_spd = self.l_vel.x.hypot(self.l_vel.z * FQ) + self.v_yaw.abs() * 20.0;
        let o_dur = clamp(0.17 - n_spd * 2e-4, 0.09, 0.17);

        let mut cands: Vec<(f64, usize)> = Vec::with_capacity(4);
        for idx in 0..4 {
            let na = *pose.leg(idx);
            let cq = k + na.x * d + na.z * u;
            let k_z = f - na.x * u + na.z * d;
            let sa = &mut self.feet[idx];
            if !sa.inited {
                *sa = Foot { inited: true, x: cq, z: k_z, y: na.y, down: true, ..Foot::default() };
            }
            sa.bx = cq;
            sa.bz = k_z;
            sa.curl = na.curl;
            let is_paw = ((paw_mask >> idx) & 1) != 0;
            if ba || na.y > 0.9 || is_paw {
                sa.stepping = false;
                sa.down = false;
                let dec = (-dt / if is_paw { 0.03 } else if ba { 0.05 } else { 0.04 }).exp();
                sa.rx *= dec; sa.rz *= dec; sa.h *= dec;
            } else if sa.stepping {
                sa.step.u = (sa.step.u + dt / sa.step.dur).min(1.0);
                let ka = ss(0.0, 1.0, sa.step.u);
                let dq = if sa.step.has_target { 1.0 - ss(0.35, 0.7, sa.step.u) } else { 1.0 };
                let bq = cq + clamp(self.l_vel.x * sa.step.dur * 0.6, -14.0, 14.0);
                let qv = k_z + clamp(self.l_vel.z * sa.step.dur * 0.6, -14.0, 14.0);
                if !sa.step.has_target || dq == 1.0 {
                    sa.step.tx = bq; sa.step.tz = qv; sa.step.has_target = true;
                } else {
                    sa.step.tx = mix(sa.step.tx, bq, dq); sa.step.tz = mix(sa.step.tz, qv, dq);
                }
                sa.rx = mix(sa.step.x, sa.step.tx, ka) - cq;
                sa.rz = mix(sa.step.z, sa.step.tz, ka) - k_z;
                sa.h = sa.step.h * (PI * sa.step.u).sin();
                sa.curl = sa.curl.max(0.5 * (PI * sa.step.u).sin());
                if sa.step.u >= 1.0 {
                    sa.stepping = false;
                    sa.down = true;
                    sa.h = 0.0;
                }
            } else {
                if sa.down { sa.rx = sa.x - cq; sa.rz = sa.z - k_z; } else { sa.down = true; }
                sa.h *= (-dt / 0.03).exp();
                if self.vq > 0.0 && self.na != ClipId::Idle {
                    let dec = (-dt / 0.05 * self.vq).exp();
                    sa.rx *= dec; sa.rz *= dec;
                }
                cands.push((sa.rx.hypot(sa.rz * FQ), idx));
            }
        }
        cands.sort_by(|a, b| b.0.total_cmp(&a.0));
        const PAIR_LEG: [usize; 4] = [1, 0, 3, 2];
        let ma_thr = if aa && self.na == ClipId::Idle { 2.2 } else { 9.0 };
        let x_thr = 17.0 * if self.na == ClipId::Run { 1.4 } else { 1.0 };
        let mut ga = active_steps;
        for (err, idx) in cands {
            if err > x_thr || (err > ma_thr && ga < 2 && !self.feet[PAIR_LEG[idx]].stepping) {
                let sa = &mut self.feet[idx];
                sa.stepping = true;
                sa.step = FootStep {
                    u: 0.0,
                    dur: if err > x_thr { o_dur * 0.75 } else { o_dur },
                    x: sa.x,
                    z: sa.z,
                    tx: 0.0,
                    tz: 0.0,
                    h: clamp(3.0 + err * 0.35, 3.0, 9.0),
                    has_target: false,
                };
                ga += 1;
            }
        }

        let paw_count = ((paw_mask & 1) != 0) as i32 + ((paw_mask & 2) != 0) as i32;
        for idx in 0..4 {
            let mut k_x = self.feet[idx].bx + self.feet[idx].rx;
            let mut s_z = self.feet[idx].bz + self.feet[idx].rz;
            let is_paw = ((paw_mask >> idx) & 1) != 0;
            if self.grab_s.active && !self.paw.active && is_paw {
                let (bq, dq) = self.q_yaw.sin_cos();
                let qv = self.grab_s.g;
                let mut hv = self.c_pos.x - (self.t_pos.x + self.oa * bq);
                let mut yq = self.c_pos.z - (self.t_pos.z + self.oa * dq);
                let ca = hv.hypot(yq);
                if ca > 26.0 { hv *= 26.0 / ca; yq *= 26.0 / ca; }
                self.grab_s.x = self.t_pos.x + self.oa * bq + hv;
                self.grab_s.z = self.t_pos.z + self.oa * dq + yq;
                k_x += hv * qv;
                s_z += yq * qv;
                pose.chest.x += (hv * dq - yq * bq) * 0.15 * qv;
                pose.chest.z += (hv * bq + yq * dq) * 0.15 * qv;
            } else if is_paw && self.paw.active {
                let cid = match self.paw.side { PawSide::Left => ClipId::PawLeft, PawSide::Right => ClipId::PawRight, PawSide::Both => ClipId::PawBoth };
                let hit_pose = clips.eval(cid, self.hit_at, self.q_yaw, 1.0);
                let qvx = if paw_count > 1 { 0.0 } else { hit_pose.leg(idx).x };
                let qvz = hit_pose.leg(idx).z;
                let hv = 0.25 / paw_count.max(1) as f64;
                let yq = ss(0.12, self.hit_at, self.paw.t) * (1.0 - ss(0.56, 0.86, self.paw.t));
                let (sq, ca) = self.q_yaw.sin_cos();
                let vq = qvz + 1.8;
                let mq = if self.paw.hit { self.paw.hx } else { self.c_pos.x };
                let jq = if self.paw.hit { self.paw.hz } else { self.c_pos.z };
                let mut sv = mq - (self.t_pos.x + qvx * ca + vq * sq);
                let mut cv = jq - (self.t_pos.z - qvx * sq + vq * ca);
                let c_len = sv.hypot(cv);
                if c_len > 26.0 { sv *= 26.0 / c_len; cv *= 26.0 / c_len; }
                self.paw.cx = sv * yq;
                self.paw.cz = cv * yq;
                k_x += self.paw.cx;
                s_z += self.paw.cz;
                pose.chest.x += (self.paw.cx * ca - self.paw.cz * sq) * hv;
                pose.chest.z += (self.paw.cx * sq + self.paw.cz * ca) * hv;
            }
            let h_ft = self.feet[idx].h;
            let curl_ft = self.feet[idx].curl;
            self.feet[idx].x = k_x;
            self.feet[idx].z = s_z;
            let leg_out = pose.leg_mut(idx);
            let y_ft = leg_out.y + h_ft;
            self.feet[idx].y = y_ft;
            let dx = k_x - k;
            let dz = s_z - f;
            leg_out.x = dx * d - dz * u;
            leg_out.z = dx * u + dz * d;
            leg_out.y = y_ft;
            leg_out.curl = curl_ft;
        }
    }
}

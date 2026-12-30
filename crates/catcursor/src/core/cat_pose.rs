use crate::core::canvas2d::DEG;

pub const TOTAL_FIELDS: usize = 71;
pub const BLEND_FIELDS: usize = 67;

#[derive(Clone, Copy, Debug)]
pub struct Root {
    pub x: f64, pub y: f64, pub z: f64,
    pub yaw: f64, pub pitch: f64, pub roll: f64,
    pub pivot_y: f64, pub squash: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct Pelvis { pub x: f64, pub y: f64, pub z: f64, pub roll: f64 }

#[derive(Clone, Copy, Debug)]
pub struct Chest { pub x: f64, pub y: f64, pub z: f64, pub roll: f64 }

#[derive(Clone, Copy, Debug)]
pub struct Head {
    pub x: f64, pub y: f64, pub z: f64,
    pub yaw: f64, pub pitch: f64, pub roll: f64,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Ear { pub pitch: f64, pub splay: f64 }

#[derive(Clone, Copy, Debug)]
pub struct Leg { pub x: f64, pub y: f64, pub z: f64, pub curl: f64 }

#[derive(Clone, Copy, Debug)]
pub struct Tail {
    pub lift: f64, pub side: f64, pub curl_up: f64, pub curl_side: f64,
    pub wave: f64, pub phase: f64, pub ground: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct Eyes {
    pub open: f64, pub look_x: f64, pub look_y: f64,
    pub happy: f64, pub dizzy: f64, pub phase: f64,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Mouth { pub open: f64 }

#[derive(Clone, Copy, Debug, Default)]
pub struct Spinner { pub alpha: f64, pub phase: f64 }

#[derive(Clone, Copy, Debug)]
pub struct Shadow { pub alpha: f64, pub scale: f64 }

#[derive(Clone, Copy, Debug)]
pub struct Fx {
    pub zzz: f64, pub hearts: f64, pub stars: f64,
    pub impact_l: f64, pub impact_r: f64,
    pub purr: f64, pub meow: f64, pub loud: f64,
    pub boil: f64, pub phase: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct CatPose {
    pub root: Root,
    pub pelvis: Pelvis,
    pub chest: Chest,
    pub head: Head,
    pub ear_l: Ear,
    pub ear_r: Ear,
    pub leg_fl: Leg,
    pub leg_fr: Leg,
    pub leg_bl: Leg,
    pub leg_br: Leg,
    pub tail: Tail,
    pub eyes: Eyes,
    pub mouth: Mouth,
    pub spinner: Spinner,
    pub shadow: Shadow,
    pub fx: Fx,
    pub spine_bend: f64,
}

impl Default for CatPose {
    fn default() -> Self {
        Self::rest()
    }
}

impl CatPose {
    pub const fn rest() -> Self {
        Self {
            root: Root { x: 0.0, y: 0.0, z: 0.0, yaw: 0.0, pitch: 0.0, roll: 0.0, pivot_y: 0.0, squash: 1.0 },
            pelvis: Pelvis { x: 0.0, y: 25.0, z: -15.0, roll: 0.0 },
            chest: Chest { x: 0.0, y: 27.0, z: 13.0, roll: 0.0 },
            head: Head { x: 0.0, y: 50.0, z: 22.0, yaw: 0.0, pitch: 0.0, roll: 0.0 },
            ear_l: Ear { pitch: 0.0, splay: 0.0 },
            ear_r: Ear { pitch: 0.0, splay: 0.0 },
            leg_fl: Leg { x: 10.0, y: 0.0, z: 17.0, curl: 0.0 },
            leg_fr: Leg { x: -10.0, y: 0.0, z: 17.0, curl: 0.0 },
            leg_bl: Leg { x: 10.0, y: 0.0, z: -17.0, curl: 0.0 },
            leg_br: Leg { x: -10.0, y: 0.0, z: -17.0, curl: 0.0 },
            tail: Tail { lift: 35.0 * DEG, side: 0.0, curl_up: 40.0 * DEG, curl_side: 0.0, wave: 0.0, phase: 0.0, ground: 1.0 },
            eyes: Eyes { open: 1.0, look_x: 0.0, look_y: 0.0, happy: 0.0, dizzy: 0.0, phase: 0.0 },
            mouth: Mouth { open: 0.0 },
            spinner: Spinner { alpha: 0.0, phase: 0.0 },
            shadow: Shadow { alpha: 1.0, scale: 1.0 },
            fx: Fx { zzz: 0.0, hearts: 0.0, stars: 0.0, impact_l: 0.0, impact_r: 0.0, purr: 0.0, meow: 0.0, loud: 1.0, boil: 0.0, phase: 0.0 },
            spine_bend: 0.0,
        }
    }

    #[inline]
    pub fn wrap(a: f64) -> f64 {
        a.sin().atan2(a.cos())
    }

    pub fn leg(&self, idx: usize) -> &Leg {
        match idx {
            0 => &self.leg_fl,
            1 => &self.leg_fr,
            2 => &self.leg_bl,
            _ => &self.leg_br,
        }
    }

    pub fn leg_mut(&mut self, idx: usize) -> &mut Leg {
        match idx {
            0 => &mut self.leg_fl,
            1 => &mut self.leg_fr,
            2 => &mut self.leg_bl,
            _ => &mut self.leg_br,
        }
    }

    pub fn pack_all(&self) -> [f64; TOTAL_FIELDS] {
        [
            self.root.x, self.root.y, self.root.z, self.root.yaw,
            self.root.pitch, self.root.roll, self.root.pivot_y, self.root.squash,
            self.pelvis.x, self.pelvis.y, self.pelvis.z, self.pelvis.roll,
            self.chest.x, self.chest.y, self.chest.z, self.chest.roll,
            self.head.x, self.head.y, self.head.z, self.head.yaw, self.head.pitch, self.head.roll,
            self.ear_l.pitch, self.ear_l.splay,
            self.ear_r.pitch, self.ear_r.splay,
            self.leg_fl.x, self.leg_fl.y, self.leg_fl.z, self.leg_fl.curl,
            self.leg_fr.x, self.leg_fr.y, self.leg_fr.z, self.leg_fr.curl,
            self.leg_bl.x, self.leg_bl.y, self.leg_bl.z, self.leg_bl.curl,
            self.leg_br.x, self.leg_br.y, self.leg_br.z, self.leg_br.curl,
            self.tail.lift, self.tail.side, self.tail.curl_up, self.tail.curl_side,
            self.tail.wave, self.tail.phase, self.tail.ground,
            self.eyes.open, self.eyes.look_x, self.eyes.look_y, self.eyes.happy, self.eyes.dizzy, self.eyes.phase,
            self.mouth.open,
            self.spinner.alpha, self.spinner.phase,
            self.shadow.alpha, self.shadow.scale,
            self.fx.zzz, self.fx.hearts, self.fx.stars, self.fx.impact_l, self.fx.impact_r,
            self.fx.purr, self.fx.meow, self.fx.loud, self.fx.boil, self.fx.phase,
            self.spine_bend,
        ]
    }

    pub fn from_packed(p: &[f64; TOTAL_FIELDS]) -> Self {
        Self {
            root: Root { x: p[0], y: p[1], z: p[2], yaw: p[3], pitch: p[4], roll: p[5], pivot_y: p[6], squash: p[7] },
            pelvis: Pelvis { x: p[8], y: p[9], z: p[10], roll: p[11] },
            chest: Chest { x: p[12], y: p[13], z: p[14], roll: p[15] },
            head: Head { x: p[16], y: p[17], z: p[18], yaw: p[19], pitch: p[20], roll: p[21] },
            ear_l: Ear { pitch: p[22], splay: p[23] },
            ear_r: Ear { pitch: p[24], splay: p[25] },
            leg_fl: Leg { x: p[26], y: p[27], z: p[28], curl: p[29] },
            leg_fr: Leg { x: p[30], y: p[31], z: p[32], curl: p[33] },
            leg_bl: Leg { x: p[34], y: p[35], z: p[36], curl: p[37] },
            leg_br: Leg { x: p[38], y: p[39], z: p[40], curl: p[41] },
            tail: Tail { lift: p[42], side: p[43], curl_up: p[44], curl_side: p[45], wave: p[46], phase: p[47], ground: p[48] },
            eyes: Eyes { open: p[49], look_x: p[50], look_y: p[51], happy: p[52], dizzy: p[53], phase: p[54] },
            mouth: Mouth { open: p[55] },
            spinner: Spinner { alpha: p[56], phase: p[57] },
            shadow: Shadow { alpha: p[58], scale: p[59] },
            fx: Fx { zzz: p[60], hearts: p[61], stars: p[62], impact_l: p[63], impact_r: p[64], purr: p[65], meow: p[66], loud: p[67], boil: p[68], phase: p[69] },
            spine_bend: p[70],
        }
    }

    pub const fn is_angle_field(i: usize) -> bool {
        matches!(i, 3 | 4 | 5 | 19 | 47)
    }

    pub const fn is_excluded_from_blend(i: usize) -> bool {
        matches!(i, 54 | 56 | 57 | 69)
    }

    pub const fn part_group(i: usize) -> usize {
        if i >= 16 && i <= 21 {
            1
        } else if i == 22 || i == 23 {
            2
        } else if i == 24 || i == 25 {
            3
        } else if i >= 42 && i <= 48 {
            4
        } else {
            0
        }
    }

    pub fn lerp(a: &CatPose, b: &CatPose, t: f64) -> CatPose {
        let pa = a.pack_all();
        let pb = b.pack_all();
        let mut pr = [0.0; TOTAL_FIELDS];
        for i in 0..TOTAL_FIELDS {
            pr[i] = if Self::is_angle_field(i) {
                pa[i] + Self::wrap(pb[i] - pa[i]) * t
            } else {
                pa[i] + (pb[i] - pa[i]) * t
            };
        }
        Self::from_packed(&pr)
    }
}

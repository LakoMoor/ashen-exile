//! Jointed low-poly characters, posed every frame.
use crate::mesh::*;
use crate::sim::Kind;
use macroquad::prelude::*;

pub struct Pose {
    pub at: Vec3,
    /// Facing on the ground plane.
    pub dir: Vec2,
    pub scale: f32,
    /// Walk cycle angle; `moving` 0..1 scales the stride.
    pub walk: f32,
    pub moving: f32,
    /// 0 at rest, rising to 1 as the weapon is raised or swung.
    pub attack: f32,
    /// Overrides every colour (hit flash).
    pub flash: bool,
    pub chilled: bool,
}

struct Rig<'a> {
    b: &'a mut Builder,
    p: &'a Pose,
    f: Vec3,
    r: Vec3,
}

impl Rig<'_> {
    /// Local coordinates: right, up, forward.
    fn at(&self, x: f32, y: f32, z: f32) -> Vec3 {
        self.p.at + (self.r * x + Vec3::Y * y + self.f * z) * self.p.scale
    }
    fn paint(&self, c: Color) -> Color {
        if self.p.flash {
            Color::new(1.0, 0.92, 0.85, 1.0)
        } else if self.p.chilled {
            Color::new(c.r * 0.55, c.g * 0.85, (c.b * 1.5 + 0.1).min(1.0), 1.0)
        } else {
            c
        }
    }
    fn limb(&mut self, a: (f32, f32, f32), b: (f32, f32, f32), ra: f32, rb: f32, c: Color) {
        let (a, b, c) = (self.at(a.0, a.1, a.2), self.at(b.0, b.1, b.2), self.paint(c));
        let s = self.p.scale;
        self.b.limb(a, b, ra * s, rb * s, 6, c, PLAIN);
    }
    fn ball(&mut self, p: (f32, f32, f32), r: f32, c: Color) {
        let (p, c) = (self.at(p.0, p.1, p.2), self.paint(c));
        let r = Vec3::splat(r * self.p.scale);
        self.b.blob(p, r, 0.06, 5, c, PLAIN);
    }
    fn glow(&mut self, p: (f32, f32, f32), r: f32, c: Color) {
        let p = self.at(p.0, p.1, p.2);
        let r = Vec3::splat(r * self.p.scale);
        self.b.blob(p, r, 0.0, 1, c, GLOW);
    }
    /// Legs with knees; returns the hip bob.
    fn legs(&mut self, spread: f32, hip: f32, thick: f32, c: Color) -> f32 {
        let bob = (self.p.walk * 2.0).sin().abs() * 0.05 * self.p.moving;
        for side in [-1.0f32, 1.0] {
            let swing = (self.p.walk).sin() * side * self.p.moving;
            let lift = (self.p.walk).cos().max(0.0) * side.max(0.0) * 0.1 * self.p.moving;
            let knee = (side * spread, hip * 0.52, swing * 0.18 + 0.07);
            let foot = (side * spread * 1.15, 0.06 + lift, swing * 0.42);
            self.limb((side * spread * 0.8, hip + bob, 0.0), knee, thick * 1.2, thick, c);
            self.limb(knee, foot, thick, thick * 0.75, c);
            self.limb(foot, (foot.0, foot.1 - 0.02, foot.2 + 0.2), thick * 0.9, thick * 0.6, c);
        }
        bob
    }
}

fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::from_rgba(r, g, b, 255)
}

fn rig<'a>(b: &'a mut Builder, p: &'a Pose) -> Rig<'a> {
    let d = p.dir.try_normalize().unwrap_or(vec2(1.0, 1.0).normalize());
    let f = vec3(d.x, 0.0, d.y);
    let r = f.cross(Vec3::Y);
    Rig { b, p, f, r }
}

pub fn hero(b: &mut Builder, p: &Pose) {
    let mut m = rig(b, p);
    let (leather, cloth, skin) = (rgb(112, 82, 56), rgb(138, 40, 28), rgb(206, 158, 122));
    let steel = rgb(196, 204, 216);
    let bob = m.legs(0.17, 0.78, 0.095, rgb(66, 50, 40));
    let y = bob;
    m.limb((0.0, 0.74 + y, 0.0), (0.0, 1.32 + y, 0.04), 0.2, 0.31, leather);
    m.limb((0.0, 0.82 + y, 0.0), (0.0, 0.92 + y, 0.0), 0.25, 0.25, rgb(222, 120, 36));
    // Cloak flows behind while moving.
    let flow = 0.25 + p.moving * 0.35;
    for x in [-0.14f32, 0.14] {
        m.limb((x, 1.34 + y, -0.16), (x * 1.9, 0.28 + y + p.moving * 0.2, -flow), 0.15, 0.25, cloth);
    }
    for x in [-0.34f32, 0.34] {
        m.ball((x, 1.3 + y, 0.0), 0.15, rgb(120, 112, 104));
    }
    m.ball((0.0, 1.56 + y, 0.04), 0.17, skin);
    m.ball((0.0, 1.62 + y, -0.04), 0.21, rgb(82, 60, 48));
    // Off hand holds embers.
    m.limb((-0.36, 1.26 + y, 0.0), (-0.46, 0.98 + y, 0.16), 0.09, 0.07, leather);
    m.limb((-0.46, 0.98 + y, 0.16), (-0.4, 0.96 + y, 0.42), 0.07, 0.055, skin);
    m.glow((-0.4, 1.02 + y, 0.5), 0.09, rgb(255, 150, 40));
    // Sword arm sweeps from over the shoulder across the body.
    let k = p.attack;
    let a = if k > 0.0 { 2.2 - k * 3.6 } else { -0.5 };
    let hand = (0.48 - k * 0.55, 1.05 + y + k * 0.1, 0.22 + k * 0.28);
    m.limb((0.36, 1.26 + y, 0.0), hand, 0.095, 0.065, leather);
    let tip = (hand.0 + a.sin() * 0.45, hand.1 + a.sin() * 0.55, hand.2 + a.cos() * 0.95);
    m.limb(hand, tip, 0.055, 0.012, steel);
    m.limb((hand.0 - 0.12, hand.1, hand.2), (hand.0 + 0.12, hand.1, hand.2), 0.035, 0.035, rgb(180, 140, 60));
}

pub fn enemy(b: &mut Builder, kind: Kind, p: &Pose) {
    let mut m = rig(b, p);
    let bone = rgb(200, 190, 164);
    let eye = rgb(255, 80, 30);
    let k = p.attack;
    match kind {
        Kind::Skeleton | Kind::Archer => {
            let y = m.legs(0.14, 0.74, 0.05, bone);
            m.limb((0.0, 0.7 + y, 0.0), (0.0, 1.26 + y, 0.03), 0.06, 0.06, bone);
            for (i, w) in [0.17f32, 0.22, 0.24].into_iter().enumerate() {
                let h = 0.93 + i as f32 * 0.13 + y;
                for x in [-w, w] {
                    m.limb((0.0, h, -0.06), (x, h - 0.02, 0.06), 0.035, 0.03, bone);
                    m.limb((x, h - 0.02, 0.06), (0.0, h - 0.04, 0.16), 0.03, 0.025, bone);
                }
            }
            m.limb((-0.14, 0.74 + y, 0.0), (0.14, 0.74 + y, 0.0), 0.09, 0.09, bone);
            m.ball((0.0, 1.48 + y, 0.03), 0.17, bone);
            for x in [-0.065f32, 0.065] {
                m.glow((x, 1.5 + y, 0.18), 0.032, eye);
            }
            if kind == Kind::Skeleton {
                let hand = (0.4, 1.0 + y + k * 0.55, 0.2 - k * 0.25);
                m.limb((0.26, 1.2 + y, 0.0), hand, 0.05, 0.04, bone);
                m.limb(hand, (hand.0, hand.1 + 0.45 + k * 0.2, hand.2 + 0.55 - k * 0.8), 0.05, 0.015, rgb(140, 104, 80));
                m.limb((-0.26, 1.2 + y, 0.0), (-0.38, 0.95 + y, 0.2), 0.05, 0.04, bone);
                m.limb((-0.38, 0.96 + y, 0.24), (-0.38, 0.96 + y, 0.32), 0.27, 0.22, rgb(98, 68, 48));
                m.ball((-0.38, 0.96 + y, 0.34), 0.07, rgb(120, 114, 104));
            } else {
                m.ball((0.0, 1.56 + y, -0.04), 0.19, rgb(54, 82, 50));
                let wood = rgb(132, 92, 56);
                let grip = (-0.1, 1.18 + y, 0.52);
                m.limb((-0.26, 1.2 + y, 0.0), grip, 0.05, 0.04, bone);
                m.limb(grip, (-0.1, 1.72 + y, 0.36), 0.04, 0.02, wood);
                m.limb(grip, (-0.1, 0.64 + y, 0.36), 0.04, 0.02, wood);
                let pull = (0.0, 1.18 + y, 0.36 - k * 0.34);
                m.limb((0.26, 1.2 + y, 0.0), pull, 0.05, 0.04, bone);
                m.limb((-0.1, 1.72 + y, 0.36), pull, 0.008, 0.008, bone);
                m.limb((-0.1, 0.64 + y, 0.36), pull, 0.008, 0.008, bone);
                if k > 0.0 {
                    m.limb(pull, (-0.1, 1.18 + y, 0.8), 0.016, 0.016, rgb(220, 200, 150));
                }
            }
        }
        Kind::Brute => {
            let flesh = rgb(118, 128, 94);
            let y = m.legs(0.2, 0.6, 0.14, rgb(70, 62, 52));
            m.limb((0.0, 0.56 + y, 0.0), (0.0, 1.14 + y, 0.18), 0.28, 0.48, flesh);
            m.ball((0.0, 1.2 + y, 0.02), 0.44, flesh);
            m.ball((0.0, 1.34 + y, 0.44), 0.2, rgb(140, 146, 108));
            for x in [-0.08f32, 0.08] {
                m.glow((x, 1.38 + y, 0.62), 0.035, eye);
            }
            for (x, z) in [(-0.2, -0.3), (0.15, -0.36), (0.0, -0.2)] {
                m.limb((x, 1.4 + y, z), (x * 1.3, 1.82 + y, z - 0.2), 0.08, 0.0, bone);
            }
            m.limb((-0.5, 1.2 + y, 0.05), (-0.72, 0.5 + y, 0.3), 0.18, 0.13, flesh);
            m.ball((-0.72, 0.46 + y, 0.32), 0.15, flesh);
            let hand = (0.66, 0.72 + y + k * 1.0, 0.42 - k * 0.35);
            m.limb((0.5, 1.2 + y, 0.05), hand, 0.18, 0.13, flesh);
            let head = (0.68, hand.1 + 0.15 + k * 0.5, hand.2 + 0.65 - k * 0.7);
            m.limb(hand, head, 0.07, 0.07, rgb(92, 64, 44));
            m.ball(head, 0.27, rgb(124, 118, 108));
        }
        Kind::Boss => {
            let hide = rgb(92, 62, 62);
            let belly = rgb(176, 150, 132);
            let pale = rgb(196, 182, 170);
            let spectral = rgb(170, 232, 232);
            // Serpent body: rises from a coil that trails and sways behind.
            let sway = (m.p.walk * 0.5).sin();
            let spine = |i: f32| {
                let t = i / 22.0;
                let a = t * 6.4;
                let coil = if t < 0.25 { 0.0 } else { ((t - 0.25) / 0.2).min(1.0) };
                (
                    (a.sin() * 0.75 + sway * 0.12 * t) * coil,
                    (1.05 - t * 2.6).max(0.17 - t * 0.08),
                    -((t * 3.0).min(1.0) * 0.35) - (1.0 - a.cos()) * 0.38 * coil - t * 0.5,
                )
            };
            for i in 0..22 {
                let (a, b) = (spine(i as f32), spine(i as f32 + 1.0));
                let w = 0.34 * (1.0 - i as f32 / 25.0);
                m.limb(a, b, w, w * 0.94, if i % 2 == 0 { hide } else { rgb(72, 46, 50) });
                if i < 7 {
                    m.ball((a.0, a.1, a.2 + w * 0.55), w * 0.62, belly);
                }
            }
            // Torso, arms, head.
            m.limb((0.0, 1.0, 0.0), (0.0, 1.62, 0.08), 0.24, 0.34, belly);
            m.limb((0.0, 1.15, -0.08), (0.0, 1.7, -0.04), 0.22, 0.28, hide);
            for i in 0..4 {
                let h = 1.05 + i as f32 * 0.13;
                m.limb((-0.2, h, 0.25), (0.2, h, 0.25), 0.035, 0.035, hide);
            }
            m.limb((0.0, 1.66, 0.08), (0.0, 1.86, 0.12), 0.1, 0.09, pale);
            m.ball((0.0, 1.98, 0.14), 0.17, pale);
            for x in [-0.065f32, 0.065] {
                m.glow((x, 2.0, 0.3), 0.03, rgb(255, 90, 60));
            }
            for (x, h) in [(-0.34f32, 2.42f32), (-0.16, 2.55), (0.0, 2.62), (0.16, 2.55), (0.34, 2.42)] {
                m.limb((x * 0.4, 2.08, 0.06), (x, h, -0.18), 0.05, 0.0, rgb(38, 28, 30));
            }
            for side in [-1.0f32, 1.0] {
                let raise = k * 0.8;
                let shoulder = (side * 0.36, 1.56, 0.05);
                let elbow = (side * 0.72, 1.28 + raise * 0.7, 0.1);
                let hand = (side * 0.86, 1.34 + raise * 1.3, 0.5 - k * 0.3);
                m.ball(shoulder, 0.16, hide);
                m.limb(shoulder, elbow, 0.12, 0.085, pale);
                m.limb(elbow, hand, 0.085, 0.06, pale);
                m.ball(hand, 0.09, pale);
                let mid = (side * 1.1, hand.1 + 0.22 + k * 0.4, hand.2 + 0.65 - k * 0.7);
                let tip = (side * 1.2, mid.1 + 0.12 + k * 0.3, mid.2 + 0.85 - k * 0.8);
                if side > 0.0 {
                    let (a, b) = (m.at(hand.0, hand.1, hand.2), m.at(mid.0, mid.1, mid.2));
                    let c = m.at(tip.0, tip.1, tip.2);
                    let s = m.p.scale;
                    m.b.limb(a, b, 0.07 * s, 0.15 * s, 4, spectral, GLOW);
                    m.b.limb(b, c, 0.15 * s, 0.0, 4, spectral, GLOW);
                } else {
                    m.limb(hand, mid, 0.05, 0.12, rgb(58, 52, 56));
                    m.limb(mid, tip, 0.12, 0.0, rgb(84, 76, 80));
                }
            }
            m.limb((-0.26, 1.04, 0.22), (0.26, 1.04, 0.22), 0.07, 0.07, rgb(120, 40, 30));
        }
    }
}

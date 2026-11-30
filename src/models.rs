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
    /// Tints everything blood red (the hero taking a hit).
    pub hurt: bool,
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
        } else if self.p.hurt {
            Color::new(c.r * 0.65 + 0.33, c.g * 0.6 + 0.04, c.b * 0.6 + 0.03, 1.0)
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
    /// Flattened piece (plate, cloth panel) aligned with the body.
    fn slab(&mut self, p: (f32, f32, f32), half: (f32, f32, f32), c: Color) {
        let (at, c) = (self.at(p.0, p.1, p.2), self.paint(c));
        let s = self.p.scale;
        self.b.tilt = Quat::from_mat3(&Mat3::from_cols(-self.r, Vec3::Y, self.f));
        self.b.blob(at, vec3(half.0, half.1, half.2) * s, 0.0, 3, c, PLAIN);
        self.b.tilt = Quat::IDENTITY;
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
    let leather = rgb(92, 66, 46);
    let cloth = rgb(128, 30, 24);
    let cloth_dark = rgb(84, 20, 18);
    let skin = rgb(196, 150, 116);
    let steel = rgb(168, 172, 180);
    let steel_dark = rgb(96, 98, 108);
    let brass = rgb(186, 140, 64);
    let bob = m.legs(0.16, 0.78, 0.09, rgb(52, 42, 36));
    let y = bob;
    // Greaves and boots over the legs.
    for side in [-1.0f32, 1.0] {
        let swing = p.walk.sin() * side * p.moving;
        let knee = (side * 0.16, 0.42, swing * 0.18 + 0.07);
        let foot = (side * 0.18, 0.08, swing * 0.42);
        m.limb(knee, (foot.0, foot.1 + 0.06, foot.2), 0.085, 0.075, steel_dark);
        m.ball((knee.0, knee.1, knee.2 + 0.04), 0.08, steel);
        m.limb((foot.0, 0.05, foot.2 - 0.04), (foot.0, 0.05, foot.2 + 0.18), 0.085, 0.07, leather);
    }
    // Torso: gambeson under a breastplate, a belt and a tabard front and back.
    m.limb((0.0, 0.74 + y, 0.0), (0.0, 1.32 + y, 0.02), 0.2, 0.29, leather);
    m.slab((0.0, 1.14 + y, 0.12), (0.27, 0.24, 0.2), steel);
    m.slab((0.0, 1.18 + y, 0.3), (0.05, 0.17, 0.04), rgb(214, 218, 226));
    m.limb((0.0, 0.82 + y, 0.0), (0.0, 0.9 + y, 0.0), 0.24, 0.24, rgb(40, 30, 26));
    m.ball((0.0, 0.86 + y, 0.22), 0.05, brass);
    let flap = p.moving * 0.12;
    m.slab((0.0, 0.62 + y, 0.17 + flap * 0.3), (0.14, 0.2, 0.03), cloth);
    m.slab((0.0, 0.62 + y, -0.16), (0.15, 0.22, 0.03), cloth_dark);
    // Long cloak from the shoulders, flowing back as the hero runs.
    let flow = 0.2 + p.moving * 0.4;
    for x in [-0.2f32, 0.0, 0.2] {
        m.limb((x * 0.8, 1.36 + y, -0.18), (x * 1.6, 0.2 + y + p.moving * 0.25, -0.2 - flow), 0.09, 0.17, if x == 0.0 { cloth_dark } else { cloth });
    }
    // Layered pauldrons.
    for side in [-1.0f32, 1.0] {
        m.slab((side * 0.34, 1.34 + y, 0.0), (0.17, 0.11, 0.17), steel);
        m.slab((side * 0.38, 1.24 + y, 0.0), (0.15, 0.08, 0.15), steel_dark);
        m.ball((side * 0.36, 1.42 + y, 0.0), 0.04, brass);
    }
    // Gorget, helm with a visor slit and a red crest.
    m.limb((0.0, 1.36 + y, 0.02), (0.0, 1.48 + y, 0.03), 0.12, 0.1, steel_dark);
    m.ball((0.0, 1.6 + y, 0.03), 0.17, steel);
    m.slab((0.0, 1.58 + y, 0.15), (0.1, 0.015, 0.03), rgb(14, 12, 12));
    m.limb((0.0, 1.62 + y, 0.17), (0.0, 1.5 + y, 0.18), 0.03, 0.03, steel_dark);
    for i in 0..5 {
        let t = i as f32 / 4.0;
        m.limb((0.0, 1.76 + y + t * 0.02, 0.1 - t * 0.28), (0.0, 1.66 + y - t * 0.1, 0.02 - t * 0.36), 0.05, 0.02, cloth);
    }
    let _ = skin;
    // Off hand, gauntleted, holds embers.
    m.limb((-0.36, 1.26 + y, 0.0), (-0.46, 0.98 + y, 0.16), 0.09, 0.07, leather);
    m.limb((-0.46, 0.98 + y, 0.16), (-0.4, 0.96 + y, 0.42), 0.075, 0.06, steel);
    m.glow((-0.4, 1.02 + y, 0.5), 0.09, rgb(255, 150, 40));
    // Sword arm sweeps from over the shoulder across the body.
    let k = p.attack;
    let a = if k > 0.0 { 2.2 - k * 3.6 } else { -0.5 };
    let hand = (0.48 - k * 0.55, 1.05 + y + k * 0.1, 0.22 + k * 0.28);
    m.limb((0.36, 1.26 + y, 0.0), hand, 0.095, 0.07, leather);
    m.ball(hand, 0.075, steel);
    let dir = (a.sin() * 0.45, a.sin() * 0.55, a.cos() * 0.95);
    let len = 1.18;
    let tip = (hand.0 + dir.0 * len, hand.1 + dir.1 * len, hand.2 + dir.2 * len);
    let base = (hand.0 + dir.0 * 0.12, hand.1 + dir.1 * 0.12, hand.2 + dir.2 * 0.12);
    m.limb(base, tip, 0.06, 0.008, rgb(206, 212, 222));
    m.limb(base, (base.0 + dir.0 * 0.7, base.1 + dir.1 * 0.7, base.2 + dir.2 * 0.7), 0.015, 0.012, rgb(120, 124, 134));
    m.limb((base.0 - 0.16, base.1, base.2), (base.0 + 0.16, base.1, base.2), 0.035, 0.035, brass);
    let pommel = (hand.0 - dir.0 * 0.16, hand.1 - dir.1 * 0.16, hand.2 - dir.2 * 0.16);
    m.limb(hand, pommel, 0.035, 0.035, rgb(50, 32, 22));
    m.ball(pommel, 0.05, brass);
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
            // Rags: a torn loincloth and a strip of cloth over one shoulder.
            let rag = rgb(70, 56, 44);
            m.slab((0.0, 0.6 + y, 0.08), (0.13, 0.16, 0.02), rag);
            m.slab((0.0, 0.58 + y, -0.08), (0.14, 0.18, 0.02), rgb(56, 44, 36));
            m.limb((0.2, 1.3 + y, 0.02), (-0.12, 0.8 + y, 0.08), 0.035, 0.03, rag);
            m.ball((0.0, 1.48 + y, 0.03), 0.17, bone);
            // Jaw and dark eye sockets.
            m.slab((0.0, 1.36 + y, 0.1), (0.1, 0.04, 0.07), rgb(178, 168, 142));
            let variant = crate::mesh::hash((p.at.x * 13.0 + p.at.z * 7.0).abs() as u32);
            if variant < 0.45 {
                // A rusted kettle helm.
                let rust = rgb(96, 70, 52);
                m.slab((0.0, 1.58 + y, 0.02), (0.2, 0.09, 0.2), rust);
                m.limb((0.0, 1.55 + y, 0.02), (0.0, 1.55 + y, 0.02), 0.27, 0.27, rgb(76, 56, 42));
            }
            for x in [-0.065f32, 0.065] {
                m.glow((x, 1.5 + y, 0.18), 0.032, eye);
            }
            if kind == Kind::Skeleton {
                let hand = (0.4, 1.0 + y + k * 0.55, 0.2 - k * 0.25);
                m.limb((0.26, 1.2 + y, 0.0), hand, 0.05, 0.04, bone);
                m.limb((-0.26, 1.2 + y, 0.0), (-0.38, 0.95 + y, 0.2), 0.05, 0.04, bone);
                // Round shield: planks, an iron rim and a boss.
                m.limb((-0.38, 0.98 + y, 0.25), (-0.38, 0.98 + y, 0.3), 0.3, 0.3, rgb(82, 58, 40));
                m.limb((-0.38, 0.98 + y, 0.3), (-0.38, 0.98 + y, 0.31), 0.31, 0.31, rgb(60, 56, 54));
                m.limb((-0.38, 0.98 + y, 0.31), (-0.38, 0.98 + y, 0.32), 0.26, 0.26, rgb(96, 68, 46));
                m.ball((-0.38, 0.98 + y, 0.34), 0.08, rgb(130, 124, 112));
                // A notched blade instead of a stick.
                let tip = (hand.0, hand.1 + 0.5 + k * 0.2, hand.2 + 0.6 - k * 0.85);
                m.limb(hand, tip, 0.045, 0.012, rgb(150, 146, 138));
                m.limb((hand.0 - 0.09, hand.1 + 0.04, hand.2 + 0.03), (hand.0 + 0.09, hand.1 + 0.04, hand.2 + 0.03), 0.025, 0.025, rgb(90, 70, 50));
            } else {
                // Hood and a ragged cape, a quiver of arrows on the back.
                let green = rgb(48, 70, 44);
                m.ball((0.0, 1.56 + y, -0.04), 0.2, green);
                m.limb((0.0, 1.66 + y, -0.08), (0.0, 1.82 + y, -0.26), 0.12, 0.0, green);
                m.limb((0.0, 1.36 + y, -0.12), (0.0, 0.7 + y, -0.32 - p.moving * 0.2), 0.16, 0.24, rgb(40, 56, 38));
                m.limb((0.12, 0.95 + y, -0.18), (0.2, 1.5 + y, -0.2), 0.07, 0.08, rgb(90, 60, 38));
                for dx in [0.13f32, 0.19, 0.25] {
                    m.limb((dx, 1.5 + y, -0.2), (dx + 0.02, 1.64 + y, -0.21), 0.012, 0.012, rgb(220, 210, 190));
                }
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
            // A beast skull worn as a helm, with curling horns.
            m.slab((0.0, 1.46 + y, 0.46), (0.17, 0.1, 0.16), bone);
            for side in [-1.0f32, 1.0] {
                m.limb((side * 0.14, 1.5 + y, 0.4), (side * 0.36, 1.66 + y, 0.3), 0.06, 0.045, bone);
                m.limb((side * 0.36, 1.66 + y, 0.3), (side * 0.4, 1.78 + y, 0.48), 0.045, 0.0, bone);
                // Tusks.
                m.limb((side * 0.08, 1.24 + y, 0.6), (side * 0.12, 1.38 + y, 0.7), 0.03, 0.0, rgb(230, 220, 196));
            }
            // Rusted plates strapped to the shoulders and chest, a chain across.
            let rust = rgb(102, 72, 52);
            for side in [-1.0f32, 1.0] {
                m.slab((side * 0.46, 1.36 + y, 0.06), (0.2, 0.1, 0.22), rust);
                m.limb((side * 0.46, 1.44 + y, 0.06), (side * 0.52, 1.62 + y, 0.02), 0.04, 0.0, rgb(150, 146, 138));
            }
            m.slab((0.0, 1.06 + y, 0.32), (0.26, 0.2, 0.06), rgb(86, 62, 46));
            for i in 0..7 {
                let t = i as f32 / 6.0;
                m.ball((-0.4 + t * 0.8, 1.38 - t * 0.5 + y, 0.36 - (t - 0.5).abs() * 0.2), 0.035, rgb(110, 108, 104));
            }
            m.limb((-0.3, 0.62 + y, 0.18), (0.3, 0.62 + y, 0.18), 0.06, 0.06, rgb(60, 46, 36));
            m.limb((-0.5, 1.2 + y, 0.05), (-0.72, 0.5 + y, 0.3), 0.18, 0.13, flesh);
            m.ball((-0.72, 0.46 + y, 0.32), 0.15, flesh);
            let hand = (0.66, 0.72 + y + k * 1.0, 0.42 - k * 0.35);
            m.limb((0.5, 1.2 + y, 0.05), hand, 0.18, 0.13, flesh);
            let head = (0.68, hand.1 + 0.15 + k * 0.5, hand.2 + 0.65 - k * 0.7);
            m.limb(hand, head, 0.07, 0.07, rgb(92, 64, 44));
            m.ball(head, 0.27, rgb(124, 118, 108));
            // Spikes on the maul.
            for (dx, dy, dz) in [(0.3, 0.0, 0.0), (-0.3, 0.0, 0.0), (0.0, 0.3, 0.0), (0.0, 0.0, 0.3)] {
                m.limb(head, (head.0 + dx, head.1 + dy, head.2 + dz), 0.06, 0.0, rgb(150, 146, 138));
            }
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
            // Cobra hood flaring behind the head, ribbed and patterned.
            let gold = rgb(200, 156, 70);
            for i in 0..7 {
                let t = i as f32 / 6.0 - 0.5;
                let (x, h) = (t * 1.1, 2.0 - t.abs() * 0.5);
                m.limb((t * 0.2, 1.72, -0.05), (x, h, -0.12), 0.09, 0.05, if i % 2 == 0 { hide } else { rgb(120, 70, 58) });
                m.ball((x * 0.7, h - 0.05, -0.06), 0.045, rgb(220, 190, 120));
            }
            // Circlet with a burning gem, collar and armbands.
            m.limb((-0.15, 2.07, 0.12), (0.15, 2.07, 0.12), 0.035, 0.035, gold);
            m.glow((0.0, 2.1, 0.3), 0.045, rgb(255, 60, 90));
            m.limb((-0.3, 1.6, 0.12), (0.3, 1.6, 0.12), 0.05, 0.05, gold);
            for x in [-0.18f32, 0.0, 0.18] {
                m.ball((x, 1.52, 0.3), 0.04, rgb(255, 80, 60));
            }
            // A ridge of fins down the back of the coil.
            for i in 1..12 {
                let (a, w) = (spine(i as f32), 0.34 * (1.0 - i as f32 / 25.0));
                m.limb((a.0, a.1 + w * 0.8, a.2), (a.0, a.1 + w * 0.8 + 0.22, a.2 - 0.12), 0.05, 0.0, rgb(150, 50, 44));
            }
            for side in [-1.0f32, 1.0] {
                let raise = k * 0.8;
                let shoulder = (side * 0.36, 1.56, 0.05);
                let elbow = (side * 0.72, 1.28 + raise * 0.7, 0.1);
                let hand = (side * 0.86, 1.34 + raise * 1.3, 0.5 - k * 0.3);
                m.ball(shoulder, 0.16, hide);
                m.limb(shoulder, elbow, 0.12, 0.085, pale);
                m.limb(elbow, hand, 0.085, 0.06, pale);
                m.limb((elbow.0 * 0.95, elbow.1, elbow.2), (elbow.0 * 0.9 + hand.0 * 0.1, elbow.1 * 0.9 + hand.1 * 0.1, elbow.2 + 0.05), 0.1, 0.1, gold);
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

/// Camp folk. `smith` swings a hammer at the anvil; otherwise a hooded trader.
pub fn villager(b: &mut Builder, smith: bool, p: &Pose) {
    let mut m = rig(b, p);
    let skin = rgb(190, 142, 108);
    if smith {
        let shirt = rgb(150, 120, 96);
        let apron = rgb(74, 50, 34);
        m.legs(0.18, 0.74, 0.11, rgb(58, 46, 38));
        m.limb((0.0, 0.7, 0.0), (0.0, 1.34, 0.04), 0.26, 0.34, shirt);
        m.slab((0.0, 0.95, 0.2), (0.24, 0.38, 0.04), apron);
        m.limb((0.0, 0.8, 0.0), (0.0, 0.86, 0.0), 0.29, 0.29, rgb(40, 28, 20));
        m.ball((0.0, 1.58, 0.05), 0.2, skin);
        // Bald head, a thick braided beard.
        m.limb((0.0, 1.5, 0.18), (0.0, 1.22, 0.24), 0.13, 0.05, rgb(120, 60, 30));
        m.ball((0.0, 1.66, -0.02), 0.17, rgb(176, 130, 100));
        // Off hand holds the work on the anvil; the hammer arm rises and falls.
        m.limb((-0.36, 1.26, 0.0), (-0.3, 0.98, 0.44), 0.12, 0.1, skin);
        let k = p.attack;
        let hand = (0.36, 1.0 + k * 0.7, 0.42 - k * 0.2);
        m.limb((0.36, 1.26, 0.0), hand, 0.12, 0.1, skin);
        let head = (hand.0, hand.1 + 0.05, hand.2 + 0.36);
        m.limb(hand, head, 0.03, 0.03, rgb(90, 64, 40));
        m.slab(head, (0.07, 0.07, 0.12), rgb(70, 70, 76));
    } else {
        let robe = rgb(54, 76, 90);
        let trim = rgb(170, 140, 70);
        // Long robe to the ground, hood, a satchel and a lantern on a staff.
        m.limb((0.0, 0.02, 0.0), (0.0, 1.3, 0.02), 0.4, 0.22, robe);
        m.limb((0.0, 0.08, 0.0), (0.0, 0.12, 0.0), 0.41, 0.41, trim);
        m.limb((0.0, 0.88, 0.0), (0.0, 0.94, 0.0), 0.26, 0.26, rgb(80, 54, 34));
        m.ball((0.0, 1.5, 0.05), 0.15, skin);
        m.ball((0.0, 1.54, -0.03), 0.2, rgb(40, 58, 70));
        m.limb((0.0, 1.6, -0.08), (0.0, 1.38, -0.36), 0.12, 0.02, rgb(40, 58, 70));
        m.limb((0.24, 1.25, -0.1), (-0.24, 0.85, 0.2), 0.03, 0.03, rgb(90, 60, 36));
        m.slab((-0.26, 0.8, 0.12), (0.1, 0.12, 0.06), rgb(110, 76, 46));
        m.limb((0.3, 1.24, 0.0), (0.44, 1.0, 0.24), 0.08, 0.06, robe);
        m.limb((0.46, 0.0, 0.3), (0.46, 1.9, 0.3), 0.03, 0.03, rgb(96, 70, 46));
        m.limb((0.46, 1.9, 0.3), (0.46, 1.9, 0.5), 0.02, 0.02, rgb(96, 70, 46));
        m.glow((0.46, 1.78, 0.5), 0.07, rgb(255, 196, 100));
        m.limb((-0.3, 1.24, 0.0), (-0.36, 1.0, 0.26), 0.08, 0.06, robe);
    }
}

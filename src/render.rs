//! 3D world seen through an orthographic isometric camera.
//! Game plane (x, y) maps to world (x, height, z = y).
use crate::items::Rarity;
use crate::mesh::*;
use crate::models::{self, Pose};
use crate::shaders::{Materials, LIGHTS};
use crate::sim::*;
use macroquad::camera::Camera;
use macroquad::texture::RenderPass;
use macroquad::models::Mesh;
use macroquad::prelude::*;

const FONT: u16 = 32;
/// World units visible from top to bottom of the window.
const VIEW_HEIGHT: f32 = 17.0;
const SHADOW_SIZE: u32 = 2048;
const SHADOW_SPAN: f32 = 19.0;

thread_local! {
    /// Marcellus SC, SIL Open Font License (assets/fonts/OFL.txt).
    static FACE: Font = load_ttf_font_from_bytes(include_bytes!("../assets/fonts/MarcellusSC-Regular.ttf"))
        .expect("bundled font");
}

/// All text uses one cached glyph size and is scaled, so the font atlas is not rebuilt mid-frame.
pub fn label(text: &str, x: f32, y: f32, size: f32, color: Color) {
    let size = size * 1.05;
    FACE.with(|face| {
    let params = TextParams { font: Some(face), font_size: FONT, font_scale: size / FONT as f32, color, ..Default::default() };
    draw_text_ex(text, x, y, params);
    });
}
pub fn label_width(text: &str, size: f32) -> f32 {
    FACE.with(|face| measure_text(text, Some(face), FONT, size * 1.05 / FONT as f32).width)
}

fn p3(p: Vec2, h: f32) -> Vec3 {
    vec3(p.x, h, p.y)
}

fn view_dir() -> Vec3 {
    // True isometric: equal angles to all three axes.
    vec3(1.0, 1.0, 1.0).normalize()
}

fn sun_dir() -> Vec3 {
    vec3(-0.75, 1.05, 0.35).normalize()
}

struct FixedCamera {
    matrix: Mat4,
    target: Option<RenderPass>,
}

impl Camera for FixedCamera {
    fn matrix(&self) -> Mat4 {
        self.matrix
    }
    fn depth_enabled(&self) -> bool {
        true
    }
    fn render_pass(&self) -> Option<RenderPass> {
        self.target.clone()
    }
    fn viewport(&self) -> Option<(i32, i32, i32, i32)> {
        None
    }
}

pub struct View {
    focus: Vec3,
    matrix: Mat4,
    /// UI pixel scale.
    pub zoom: f32,
}

impl View {
    pub fn new(g: &Game, time: f32, camera: Vec2) -> View {
        let shake = vec3((time * 71.0).sin(), (time * 93.0).cos(), 0.0) * g.shake * 0.35;
        let focus = p3(camera, 0.6);
        let aspect = screen_width() / screen_height();
        let top = VIEW_HEIGHT / 2.0;
        let eye = focus + shake + view_dir() * 40.0;
        let matrix = Mat4::orthographic_rh_gl(-top * aspect, top * aspect, -top, top, 1.0, 90.0)
            * Mat4::look_at_rh(eye, focus + shake, Vec3::Y);
        View { focus, matrix, zoom: (screen_height() / 720.0).clamp(0.55, 2.0) }
    }

    /// Close camera on the hero for the character select screen, with the hero
    /// a little right of centre so the list on the left does not cover them.
    pub fn showcase(g: &Game) -> View {
        let aspect = screen_width() / screen_height();
        let top = 2.9;
        let right = vec3(1.0, 0.0, -1.0).normalize();
        let focus = p3(g.player.pos, 1.05) - right * (top * aspect * 0.28);
        // Lower, more cinematic angle than the play camera.
        let dir = vec3(1.0, 0.55, 1.0).normalize();
        let matrix = Mat4::orthographic_rh_gl(-top * aspect, top * aspect, -top, top, 1.0, 90.0)
            * Mat4::look_at_rh(focus + dir * 40.0, focus, Vec3::Y);
        View { focus, matrix, zoom: 1.0 }
    }

    pub fn screen(&self, w: Vec2, h: f32) -> Vec2 {
        let n = self.matrix.project_point3(p3(w, h));
        vec2((n.x * 0.5 + 0.5) * screen_width(), (0.5 - n.y * 0.5) * screen_height())
    }

    /// Point on the ground under a screen position.
    pub fn world(&self, s: Vec2) -> Vec2 {
        let x = s.x / screen_width() * 2.0 - 1.0;
        let y = 1.0 - s.y / screen_height() * 2.0;
        let inv = self.matrix.inverse();
        let a = inv.project_point3(vec3(x, y, -1.0));
        let b = inv.project_point3(vec3(x, y, 1.0));
        let p = a + (b - a) * (a.y / (a.y - b.y));
        vec2(p.x, p.z)
    }
}

fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::from_rgba(r, g, b, 255)
}
fn alpha(c: Color, a: f32) -> Color {
    Color::new(c.r, c.g, c.b, a.clamp(0.0, 1.0))
}
fn shade(c: Color, k: f32) -> Color {
    Color::new((c.r * k).min(1.0), (c.g * k).min(1.0), (c.b * k).min(1.0), 1.0)
}

pub fn rarity_color(r: Rarity) -> Color {
    match r {
        Rarity::Normal => rgb(210, 205, 196),
        Rarity::Magic => rgb(120, 140, 255),
        Rarity::Rare => rgb(240, 220, 90),
        Rarity::Unique => rgb(230, 130, 50),
    }
}

/// Scenery that only changes with the area.
struct Terrain {
    key: (u32, u32),
    flat: Vec<Mesh>,
    solid: Vec<(Vec2, Vec<Mesh>)>,
}

fn ground_height(x: f32, z: f32) -> f32 {
    // Flat where the game is played, falling away into cliffs outside.
    let out = vec2(x, z).distance(Vec2::splat(ARENA / 2.0)) - (RADIUS + 1.5);
    if out <= 0.0 {
        0.0
    } else {
        -(out * 0.55).min(4.5)
    }
}

fn build_terrain(key: (u32, u32)) -> Terrain {
    let mut floor = Builder::default();
    const PAD: i32 = 12;
    let n = ARENA as i32;
    let middle = Vec2::splat(ARENA / 2.0);
    let sand = rgb(126, 117, 103);
    for x in -6..n + 6 {
        for z in -6..n + 6 {
            let from = vec2(x as f32 + 0.5, z as f32 + 0.5).distance(middle);
            if from > RADIUS + 10.0 {
                continue;
            }
            let p = [(0, 0), (1, 0), (1, 1), (0, 1)].map(|(dx, dz)| {
                let (px, pz) = ((x + dx) as f32, (z + dz) as f32);
                vec3(px, ground_height(px, pz) - 0.01, pz)
            });
            let mut normal = (p[3] - p[0]).cross(p[1] - p[0]).normalize_or_zero();
            if normal.y < 0.0 {
                normal = -normal;
            }
            let outside = from > RADIUS + 1.0;
            let color = if outside { rgb(120, 116, 104) } else { sand };
            floor.quad(p, [Vec2::ZERO; 4], normal, color, if outside { ROCK } else { GROUND });
        }
    }
    let (lo, hi) = (-(PAD as f32) - 10.0, ARENA + PAD as f32 + 10.0);
    floor.quad(
        [vec3(lo, -3.2, lo), vec3(hi, -3.2, lo), vec3(hi, -3.2, hi), vec3(lo, -3.2, hi)],
        [Vec2::ZERO; 4],
        Vec3::Y,
        rgb(34, 104, 92),
        WATER,
    );

    // Solid scenery in square chunks so that distant ones can be skipped.
    const CELL: f32 = 8.0;
    let cells = ((ARENA + 2.0 * PAD as f32) / CELL).ceil() as i32;
    let mut chunks: Vec<(Vec2, Builder)> = vec![];
    for i in 0..cells {
        for j in 0..cells {
            let c = vec2(i as f32 + 0.5, j as f32 + 0.5) * CELL - Vec2::splat(PAD as f32);
            chunks.push((c, Builder::default()));
        }
    }
    let at = |p: Vec2| {
        let i = (((p.x + PAD as f32) / CELL) as i32).clamp(0, cells - 1);
        let j = (((p.y + PAD as f32) / CELL) as i32).clamp(0, cells - 1);
        (i * cells + j) as usize
    };
    let seed = key.1;
    let r = |k: u32| hash(seed.wrapping_add(k));
    let stone = [rgb(172, 168, 156), rgb(146, 141, 130), rgb(190, 183, 168), rgb(122, 117, 108)];
    let on_circle = |a: f32, d: f32| middle + Vec2::from_angle(a) * d;
    // Strata lean the same way, like a real outcrop.
    let lean = |k: u32| {
        Quat::from_rotation_z(-0.45 + r(k) * 0.3) * Quat::from_rotation_x(0.3 + r(k + 1) * 0.35)
    };

    // Crags around the arena.
    let mut k = 0;
    let mut x = -10.0;
    while x < ARENA + 10.0 {
        let mut z = -10.0;
        while z < ARENA + 10.0 {
            k += 17;
            let p = vec2(x + r(k) * 1.2 - 0.6, z + r(k + 1) * 1.2 - 0.6);
            let out = p.distance(middle) - RADIUS;
            // A ragged coastline with the sea beyond it.
            let coast = 6.5 + (p.y - p.x) * 0.06 + r(k + 8) * 2.5;
            if out > 1.5 && out < coast {
                let s = 0.45 + r(k + 2) * 0.8;
                // Rocks on the near side stay low so they do not wall off the view.
                let near = p.x + p.y > ARENA;
                let tall = s * if near { 0.6 } else { 0.8 + r(k + 3) * 0.7 };
                let y = ground_height(p.x, p.y) + tall * 0.2;
                let b = &mut chunks[at(p)].1;
                b.tilt = lean(k + 4);
                b.blob(p3(p, y), vec3(s * 1.25, tall, s * 0.7), 0.4, seed + k, stone[k as usize % 4], ROCK);
                // Moss and dry grass cling to the tops of the outcrops.
                if r(k + 11) < 0.6 {
                    let moss = [rgb(104, 100, 52), rgb(122, 112, 60), rgb(88, 92, 48)][k as usize % 3];
                    b.tilt = Quat::IDENTITY;
                    b.blob(p3(p, y + tall * 0.72), vec3(s * 0.95, tall * 0.22, s * 0.6), 0.5, seed + k + 3, moss, GROUND);
                }
                // Big boulders further out build stepped cliffs, as on a sea crag.
                if out > 3.0 && r(k + 12) < 0.35 {
                    let big = s * 2.1;
                    b.tilt = lean(k + 13);
                    b.blob(p3(p + vec2(0.4, 0.3), y - 0.2), vec3(big * 1.1, big * 0.75, big * 0.8), 0.35, seed + k + 21, stone[(k as usize + 2) % 4], ROCK);
                }
                if r(k + 5) < 0.55 {
                    let q = p + vec2(r(k + 6) - 0.5, r(k + 7) - 0.5) * 1.5;
                    let slab = vec3(s * 0.3, tall * 0.95, s * 0.45);
                    b.blob(p3(q, y + 0.15), slab, 0.45, seed + k + 9, stone[(k as usize + 1) % 4], ROCK);
                }
                b.tilt = Quat::IDENTITY;
            }
            z += 1.15;
        }
        x += 1.15;
    }

    // The fence of broken remains and black cauldrons around the arena.
    let iron = rgb(40, 34, 34);
    let bone = rgb(152, 140, 118);
    for i in 0..430u32 {
        let k = 40_000 + i * 11;
        let a = i as f32 / 430.0 * std::f32::consts::TAU;
        let p = on_circle(a, RADIUS + 0.15 + r(k) * 0.55);
        let d = Vec2::from_angle(a + 1.57 + (r(k + 1) - 0.5) * 2.4) * (0.15 + r(k + 2) * 0.3);
        let b = &mut chunks[at(p)].1;
        let color = if i % 3 == 0 { rgb(86, 78, 68) } else { bone };
        b.limb(p3(p - d, 0.06), p3(p + d, 0.08 + r(k + 3) * 0.45), 0.11, 0.05, 5, color, PLAIN);
    }
    for i in 0..84u32 {
        let k = 60_000 + i * 13;
        // Gaps and doubles make the ring look dropped rather than placed.
        if r(k) < 0.18 {
            continue;
        }
        let p = on_circle(i as f32 / 84.0 * std::f32::consts::TAU, RADIUS + 1.0 + r(k + 1) * 0.5);
        let s = 0.42 + r(k + 2) * 0.16;
        let b = &mut chunks[at(p)].1;
        b.blob(p3(p, s * 0.85), vec3(s, s, s), 0.04, k, iron, PLAIN);
        b.limb(p3(p, s * 1.6), p3(p, s * 1.95), s * 0.55, s * 0.68, 9, iron, PLAIN);
        b.limb(p3(p, s * 1.96), p3(p, s * 1.98), s * 0.46, s * 0.46, 9, rgb(12, 9, 10), PLAIN);
        if i % 3 == 0 {
            let top = p3(p, s * 2.02);
            let orange = rgb(214, 128, 40);
            b.limb(top + vec3(-0.18, 0.0, 0.0), top + vec3(0.18, 0.0, 0.0), 0.028, 0.028, 4, orange, GLOW);
            b.limb(top, top + vec3(0.0, 0.0, 0.2), 0.028, 0.028, 4, orange, GLOW);
        }
    }

    // Loose stones and dry grass inside.
    for i in 0..900u32 {
        let k = 100_000 + i * 7;
        let p = on_circle(r(k) * 6.283, r(k + 1).sqrt() * RADIUS);
        let rim = p.distance(middle) / RADIUS;
        let b = &mut chunks[at(p)].1;
        if i % 9 == 1 && rim > 0.6 {
            // Low moss patches toward the edge.
            let s = 0.3 + r(k + 4) * 0.5;
            b.blob(p3(p, 0.0), vec3(s, 0.03, s * 0.8), 0.6, k, rgb(96, 92, 50), GROUND);
        } else if i % 4 == 0 && rim > 0.72 {
            for blade in 0..6 {
                let o = p + Vec2::from_angle(blade as f32 * 1.05) * 0.09;
                let tip = p + Vec2::from_angle(blade as f32 * 1.05) * 0.26;
                b.limb(p3(o, 0.0), p3(tip, 0.12 + r(k + blade) * 0.16), 0.022, 0.0, 3, rgb(124, 98, 54), PLAIN);
            }
        } else {
            let s = 0.03 + r(k + 2).powi(4) * 0.17;
            b.blob(p3(p, s * 0.2), vec3(s, s * 0.45, s), 0.4, k, stone[i as usize % 4], ROCK);
        }
    }

    Terrain {
        key,
        flat: floor.finish(),
        solid: chunks.into_iter().map(|(c, b)| (c, b.finish())).collect(),
    }
}

pub struct Renderer {
    materials: Materials,
    shadow: RenderTarget,
    terrain: Option<Terrain>,
    walk: f32,
    pub shadows: bool,
    /// Names and bars over the world; off on the character select screen.
    pub labels: bool,
}

#[derive(Default)]
struct Lights {
    pos: Vec<Vec4>,
    color: Vec<Vec4>,
}

impl Lights {
    fn add(&mut self, p: Vec3, radius: f32, c: Color, strength: f32) {
        if self.pos.len() < LIGHTS {
            self.pos.push(p.extend(radius));
            self.color.push(vec4(c.r * strength, c.g * strength, c.b * strength, 1.0));
        }
    }
}

/// Everything that is rebuilt each frame.
#[derive(Default)]
struct Frame {
    solid: Builder,
    marks: Builder,
    smoke: Builder,
    glow: Builder,
}

fn characters(f: &mut Frame, g: &Game, time: f32, walking: bool) {
    let p = &g.player;
    if !g.dead {
        let leap = p.leap.map_or(0.0, |(t, ..)| (t / 0.4 * std::f32::consts::PI).sin().max(0.0) * 2.2);
        if p.dodge_t > 0.0 {
            // Tumbling ball with a spinning sash.
            let c = p3(p.pos, 0.42);
            f.solid.blob(c, Vec3::splat(0.42), 0.15, (p.dodge_t * 40.0) as u32, rgb(108, 74, 52), PLAIN);
            let a = p.dodge_t * 28.0;
            let d = vec3(p.facing.x * a.cos(), a.sin(), p.facing.y * a.cos()) * 0.52;
            f.solid.limb(c - d, c + d, 0.08, 0.08, 5, rgb(222, 120, 36), PLAIN);
        } else {
            let moving = if walking { 1.0 } else { 0.0 };
            models::hero(
                &mut f.solid,
                &Pose {
                    at: p3(p.pos, leap),
                    dir: p.facing,
                    scale: 1.0,
                    walk: p.walk * 2.2,
                    moving,
                    attack: if p.swing > 0.0 { 1.0 - p.swing / 0.2 } else { 0.0 },
                    flash: p.flash > 0.0,
                    chilled: false,
                },
            );
        }
        f.marks.ring(p3(p.pos, 0.03), 0.5, 0.56, alpha(rgb(255, 170, 80), 0.7));
    }
    for e in &g.enemies {
        if e.pos.distance(p.pos) > 22.0 {
            continue;
        }
        let (aim, attack) = match e.ai {
            Ai::Windup { attack, t, total, target } => {
                let dir = if matches!(attack, Attack::Ring | Attack::Summon) { p.pos } else { target };
                (dir - e.pos, 1.0 - t / total)
            }
            Ai::Idle => (Vec2::from_angle(e.pos.x * 7.3), 0.0),
            _ => (p.pos - e.pos, 0.0),
        };
        let scale = match e.kind {
            Kind::Skeleton => 0.95,
            Kind::Archer => 0.92,
            Kind::Brute => 1.15,
            Kind::Boss => 2.2,
        } * if e.rare.is_some() { 1.25 } else { 1.0 };
        let moving = matches!(e.ai, Ai::Chase);
        models::enemy(
            &mut f.solid,
            e.kind,
            &Pose {
                at: p3(e.pos, 0.0),
                dir: aim,
                scale,
                walk: time * 8.0 + e.pos.x * 3.0,
                moving: if moving { 1.0 } else { 0.0 },
                attack,
                flash: e.flash > 0.0,
                chilled: e.chill > 0.0,
            },
        );
        if e.rare.is_some() {
            f.marks.ring(p3(e.pos, 0.04), e.radius + 0.12, e.radius + 0.22, rgb(240, 220, 90));
        }
    }
}

fn telegraphs(f: &mut Frame, g: &Game) {
    let red = rgb(255, 56, 30);
    for e in &g.enemies {
        if let Ai::Windup { attack, t, total, target } = e.ai {
            let k = 1.0 - t / total;
            match attack {
                Attack::Slam => {
                    let r = slam_radius(e.kind);
                    let c = p3(target, 0.05);
                    f.marks.ring(c, 0.0, r, alpha(red, 0.13));
                    f.marks.ring(c, 0.0, r * k, alpha(red, 0.22));
                    f.marks.ring(c, r - 0.09, r, alpha(red, 0.95));
                }
                Attack::Ring => {
                    let r = 1.0 + k * 2.0;
                    f.marks.ring(p3(e.pos, 0.05), r - 0.14, r, alpha(rgb(200, 90, 255), 0.9));
                }
                Attack::Summon => {
                    let r = 3.0 - k * 1.5;
                    f.marks.ring(p3(e.pos, 0.05), r - 0.14, r, alpha(rgb(90, 230, 130), 0.9));
                }
                Attack::Arrow => {
                    let d = (target - e.pos).normalize_or_zero();
                    let side = d.perp() * 0.035;
                    let (a, b) = (e.pos + d * 0.5, e.pos + d * 4.0);
                    let q = [p3(a - side, 0.06), p3(a + side, 0.06), p3(b + side, 0.06), p3(b - side, 0.06)];
                    f.marks.quad(q, [Vec2::ZERO; 4], Vec3::Y, alpha(red, 0.2 + k * 0.5), PLAIN);
                }
                Attack::Melee => {
                    let r = e.radius + 0.3 + 0.3 * (1.0 - k);
                    f.marks.ring(p3(e.pos, 0.05), r - 0.07, r, alpha(red, k));
                }
            }
        }
    }
}

fn effects(f: &mut Frame, lights: &mut Lights, g: &Game, time: f32, right: Vec3, up: Vec3) {
    for s in &g.shots {
        let c = p3(s.pos, 0.9);
        let (core, halo) = if s.hostile {
            (rgb(255, 220, 255), rgb(180, 60, 240))
        } else {
            (rgb(255, 240, 180), rgb(255, 104, 24))
        };
        f.solid.blob(c, Vec3::splat(0.13), 0.0, 1, core, GLOW);
        let back = vec3(s.vel.x, 0.0, s.vel.y).normalize_or_zero();
        for i in 0..6 {
            let t = i as f32 / 6.0;
            let wob = vec3(0.0, (time * 30.0 + i as f32).sin() * 0.05, 0.0);
            f.glow.sprite(c - back * t * 1.1 + wob, 0.55 * (1.0 - t * 0.7), right, up, alpha(halo, 0.9 * (1.0 - t)));
        }
        lights.add(c, 4.5, halo, 1.4);
    }

    for fx in &g.fx {
        let k = (fx.t / fx.life).clamp(0.0, 1.0);
        let a = 1.0 - k;
        match fx.kind {
            FxKind::Swing => {
                let base = fx.dir.y.atan2(fx.dir.x);
                let end = (k * 2.0).min(1.0);
                for i in 0..14 {
                    let ang = |j: i32| Vec2::from_angle(base - 1.2 + j as f32 / 14.0 * 2.4 * end);
                    let (d0, d1) = (ang(i), ang(i + 1));
                    let q = [
                        p3(fx.pos + d0 * fx.radius * 0.55, 0.9),
                        p3(fx.pos + d0 * fx.radius, 1.0),
                        p3(fx.pos + d1 * fx.radius, 1.0),
                        p3(fx.pos + d1 * fx.radius * 0.55, 0.9),
                    ];
                    f.marks.quad(q, [Vec2::ZERO; 4], Vec3::Y, alpha(rgb(255, 232, 196), a * i as f32 / 14.0), PLAIN);
                }
            }
            FxKind::Nova => {
                let r = fx.radius * k.sqrt();
                let ice = rgb(150, 220, 255);
                f.marks.ring(p3(fx.pos, 0.06), 0.0, r, alpha(ice, a * 0.28));
                f.marks.ring(p3(fx.pos, 0.07), (r - 0.18).max(0.0), r, alpha(rgb(220, 245, 255), a));
                for i in 0..22 {
                    let d = Vec2::from_angle(i as f32 * 0.2856) * r;
                    let base = p3(fx.pos + d, 0.0);
                    let tip = base + vec3(d.x * 0.1, 0.9 * a * (0.6 + hash(i) * 0.8), d.y * 0.1);
                    f.solid.limb(base, tip, 0.11 * a, 0.0, 4, rgb(205, 238, 255), GLOW);
                    f.glow.sprite(base + Vec3::Y * 0.3, 0.5, right, up, alpha(ice, a * 0.45));
                }
                lights.add(p3(fx.pos, 1.2), fx.radius * 2.0, ice, a * 1.6);
            }
            FxKind::Slam | FxKind::EnemySlam => {
                let c = if fx.kind == FxKind::Slam { rgb(255, 160, 50) } else { rgb(255, 78, 34) };
                let r = fx.radius * (0.4 + k * 0.65);
                f.marks.ring(p3(fx.pos, 0.06), 0.0, fx.radius, alpha(c, a * 0.35));
                f.marks.ring(p3(fx.pos, 0.08), r - 0.25 * a, r, alpha(c, a));
                for i in 0..16u32 {
                    let d = Vec2::from_angle(i as f32 * 0.3927) * r * (0.6 + hash(i) * 0.5);
                    let h = (k * std::f32::consts::PI).sin() * (0.5 + hash(i + 3));
                    f.solid.blob(p3(fx.pos + d, h), Vec3::splat(0.14 * a), 0.4, i, rgb(110, 96, 80), PLAIN);
                    f.smoke.sprite(p3(fx.pos + d, 0.35), 0.5 + k, right, up, alpha(rgb(150, 128, 104), a * 0.4));
                }
                lights.add(p3(fx.pos, 1.0), fx.radius * 2.2, c, a * 2.0);
            }
            FxKind::Burst => {
                for i in 0..14u32 {
                    let d = Vec2::from_angle(i as f32 * 0.449 + fx.pos.x) * fx.radius * k.sqrt() * (0.5 + hash(i));
                    let h = 0.8 + (hash(i + 7) - 0.3) * k * 2.0;
                    f.glow.sprite(p3(fx.pos + d, h), 0.18 * a + 0.04, right, up, alpha(rgb(255, 150, 60), a));
                }
                f.glow.sprite(p3(fx.pos, 0.8), fx.radius * (0.5 + k), right, up, alpha(rgb(255, 120, 40), a * 0.8));
                lights.add(p3(fx.pos, 1.0), 4.0, rgb(255, 130, 40), a * 1.4);
            }
            FxKind::Heal => {
                let red = rgb(255, 90, 90);
                for i in 0..10 {
                    let d = Vec2::from_angle(i as f32 * 0.628 + k * 3.0) * 0.55;
                    f.glow.sprite(p3(g.player.pos + d, 0.2 + k * 1.6 + hash(i) * 0.3), 0.16, right, up, alpha(red, a));
                }
            }
        }
    }

    if let Some(p) = g.portal {
        let blue = rgb(90, 200, 255);
        for i in 0..3 {
            let r = 1.0 - i as f32 * 0.26 + (time * 4.0 + i as f32).sin() * 0.05;
            f.marks.ring(p3(p, 0.07 + i as f32 * 0.01), r - 0.09, r, alpha(blue, 0.9));
        }
        for i in 0..40 {
            let t = (time * 0.5 + hash(i)).fract();
            let d = Vec2::from_angle(i as f32 * 1.7 + time * 2.0) * (0.85 - t * 0.5);
            f.glow.sprite(p3(p + d, t * 2.6), 0.2, right, up, alpha(blue, 1.0 - t));
        }
        lights.add(p3(p, 1.5), 7.0, blue, 1.6);
    }

    for d in &g.drops {
        let (c, beam) = match &d.loot {
            Loot::Item(i) => (rarity_color(i.rarity), i.rarity >= Rarity::Rare),
            Loot::Gem(_) => (rgb(80, 230, 195), true),
        };
        f.solid.blob(p3(d.pos, 0.14), vec3(0.18, 0.13, 0.18), 0.2, d.pos.x as u32, shade(c, 0.85), PLAIN);
        f.glow.sprite(p3(d.pos, 0.2), 0.42, right, up, alpha(c, 0.4));
        if beam {
            for i in 0..14 {
                f.glow.sprite(p3(d.pos, 0.2 + i as f32 * 0.2), 0.2, right, up, alpha(c, 0.55 * (1.0 - i as f32 / 14.0)));
            }
        }
    }
}

/// Drifting dust and embers around the hero.
fn atmosphere(f: &mut Frame, g: &Game, time: f32, right: Vec3, up: Vec3) {
    let c = g.player.pos;
    for i in 0..26u32 {
        // Mist banks sit in fixed places along the arena edge and drift slowly.
        // Mostly along the far left, as in the reference.
        let edge = Vec2::splat(ARENA / 2.0) + Vec2::from_angle(1.9 + hash(i * 5) * 2.8) * (RADIUS + 0.5);
        let p = edge + vec2((time * 0.13 + i as f32).sin(), (time * 0.1 + i as f32 * 2.0).cos()) * 1.2;
        if p.distance(c) < 20.0 {
            f.smoke.sprite(p3(p, 0.6), 2.4 + hash(i) * 1.8, right, up, alpha(rgb(176, 168, 156), 0.28));
        }
    }
    for i in 0..60u32 {
        let wrap = |v: f32| (v.rem_euclid(24.0)) - 12.0;
        let p = c + vec2(
            wrap(hash(i) * 24.0 + time * 0.35 - c.x),
            wrap(hash(i + 100) * 24.0 - time * 0.2 - c.y),
        );
        let h = (hash(i + 200) * 3.0 + time * (0.15 + hash(i + 300) * 0.2)).rem_euclid(3.0);
        let color = if i % 4 == 0 { rgb(255, 130, 50) } else { rgb(190, 178, 160) };
        f.glow.sprite(p3(p, h), 0.045, right, up, alpha(color, 0.6));
    }
}

impl Renderer {
    pub fn new() -> Renderer {
        let shadow = render_target_ex(SHADOW_SIZE, SHADOW_SIZE, RenderTargetParams { sample_count: 1, depth: true });
        shadow.texture.set_filter(FilterMode::Nearest);
        Renderer { materials: Materials::load(), shadow, terrain: None, walk: 0.0, shadows: true, labels: true }
    }

    pub fn world(&mut self, v: &View, g: &Game, time: f32) {
        let shadows = self.shadows;
        let key = (g.area, g.seed);
        if self.terrain.as_ref().map_or(true, |t| t.key != key) {
            self.terrain = Some(build_terrain(key));
        }

        let right = vec3(1.0, 0.0, -1.0).normalize();
        let up = view_dir().cross(right);
        let mut frame = Frame::default();
        let mut lights = Lights::default();
        // A soft warm light keeps the hero readable.
        lights.add(p3(g.player.pos, 2.2), 5.5, rgb(255, 180, 110), 0.55);
        // Walking is whatever advanced the walk cycle since the last frame.
        let moving = (g.player.walk - self.walk).abs() > 0.0001;
        self.walk = g.player.walk;
        characters(&mut frame, g, time, moving);
        for remote in crate::online::players(g.area) {
            models::hero(&mut frame.solid, &Pose {
                at: p3(remote.pos, 0.0), dir: remote.facing, scale: 1.0,
                walk: remote.walk * 2.2, moving: remote.moving,
                attack: remote.attack, flash: false, chilled: false,
            });
            frame.marks.ring(p3(remote.pos, 0.03), 0.5, 0.56, alpha(rgb(80, 180, 255), 0.8));
        }
        if g.area == crate::sim::TOWN {
            town(&mut frame, &mut lights, g, time, right, up);
        }
        telegraphs(&mut frame, g);
        effects(&mut frame, &mut lights, g, time, right, up);
        atmosphere(&mut frame, g, time, right, up);
        if let Some(b) = g.enemies.iter().find(|e| e.kind == Kind::Boss) {
            lights.add(p3(b.pos, 2.0), 6.0, rgb(130, 220, 230), 0.8);
        }
        lights.pos.resize(LIGHTS, Vec4::ZERO);
        lights.color.resize(LIGHTS, Vec4::ZERO);

        let Some(terrain) = &self.terrain else { return };
        let (flat, marks, smoke, glow) =
            (&terrain.flat, frame.marks.finish(), frame.smoke.finish(), frame.glow.finish());
        let moving = frame.solid.finish();
        let near: Vec<&Mesh> = terrain
            .solid
            .iter()
            .filter(|(c, _)| c.distance(g.player.pos) < 23.0)
            .flat_map(|(_, m)| m)
            .collect();

        // Shadow map from the sun, centred on the hero and snapped to its texels.
        let sun = sun_dir();
        let light_view = Mat4::look_at_rh(sun * 45.0, Vec3::ZERO, Vec3::Y);
        let texel = SHADOW_SPAN * 2.0 / SHADOW_SIZE as f32;
        let c = light_view.transform_point3(v.focus);
        let c = vec2((c.x / texel).floor() * texel, (c.y / texel).floor() * texel);
        let depth = light_view.transform_point3(v.focus).z;
        let light_matrix = Mat4::orthographic_rh_gl(
            c.x - SHADOW_SPAN,
            c.x + SHADOW_SPAN,
            c.y - SHADOW_SPAN,
            c.y + SHADOW_SPAN,
            -depth - 30.0,
            -depth + 30.0,
        ) * light_view;

        set_camera(&FixedCamera { matrix: light_matrix, target: Some(self.shadow.render_pass.clone()) });
        clear_background(WHITE);
        gl_use_material(&self.materials.depth);
        if shadows {
            for m in near.iter().copied().chain(&moving) {
                draw_mesh(m);
            }
        }

        set_camera(&FixedCamera { matrix: v.matrix, target: None });
        clear_background(rgb(10, 30, 30));
        let lit = &self.materials.lit;
        let tint = match g.area.wrapping_sub(1) % 3 {
            _ if g.area == crate::sim::TOWN => vec3(1.08, 0.95, 0.85),
            0 => vec3(1.0, 0.97, 0.93),
            1 => vec3(0.82, 0.94, 1.12),
            _ => vec3(1.14, 0.84, 0.76),
        };
        lit.set_texture("ShadowMap", self.shadow.texture.clone());
        lit.set_uniform("LightMatrix", light_matrix);
        lit.set_uniform("SunDir", sun);
        lit.set_uniform("Hero", p3(g.player.pos, 0.8));
        lit.set_uniform("ViewDir", view_dir());
        lit.set_uniform("Tint", tint);
        lit.set_uniform("Clock", vec4(time, 0.0, 0.0, 0.0));
        lit.set_uniform_array("LightPos", &lights.pos[..]);
        lit.set_uniform_array("LightColor", &lights.color[..]);
        gl_use_material(lit);
        for m in flat.iter().chain(near.iter().copied()).chain(&moving) {
            draw_mesh(m);
        }
        for (material, meshes) in
            [(&self.materials.flat, &marks), (&self.materials.smoke, &smoke), (&self.materials.glow, &glow)]
        {
            gl_use_material(material);
            for m in meshes {
                draw_mesh(m);
            }
        }
        gl_use_default_material();
        set_default_camera();
        grade(g);
        if self.labels {
            overlay(v, g);
        }
    }
}

/// Camp props: stash chest, trader, waypoint, tents and a campfire.
fn town(f: &mut Frame, lights: &mut Lights, g: &Game, time: f32, right: Vec3, up: Vec3) {
    use crate::sim::{SMITH_POS, STASH_POS, VENDOR_POS, WAYPOINT_POS};
    let b = &mut f.solid;
    // Stash: an iron-banded chest.
    let c = p3(STASH_POS, 0.0);
    let wood = rgb(120, 46, 32);
    for i in 0..5 {
        let z = -0.45 + i as f32 * 0.225;
        b.limb(c + vec3(-0.7, 0.35, z), c + vec3(0.7, 0.35, z), 0.13, 0.13, 6, if i % 2 == 0 { wood } else { rgb(100, 38, 26) }, PLAIN);
    }
    b.limb(c + vec3(-0.7, 0.62, 0.0), c + vec3(0.7, 0.62, 0.0), 0.42, 0.42, 10, rgb(130, 52, 36), PLAIN);
    for x in [-0.55f32, 0.0, 0.55] {
        b.limb(c + vec3(x, 0.0, -0.5), c + vec3(x, 0.0, 0.5), 0.05, 0.05, 4, rgb(70, 70, 76), PLAIN);
        b.limb(c + vec3(x, 0.25, -0.5), c + vec3(x, 0.95, 0.0), 0.05, 0.05, 4, rgb(70, 70, 76), PLAIN);
    }
    b.blob(c + vec3(0.0, 0.62, 0.5), Vec3::splat(0.1), 0.0, 3, rgb(200, 170, 80), PLAIN);
    // Trader: robed figure behind a table of wares.
    let v = p3(VENDOR_POS, 0.0);
    b.limb(v, v + vec3(0.0, 1.35, 0.0), 0.42, 0.24, 8, rgb(60, 82, 96), PLAIN);
    b.blob(v + vec3(0.0, 1.55, 0.0), Vec3::splat(0.2), 0.0, 5, rgb(206, 158, 122), PLAIN);
    b.limb(v + vec3(0.0, 1.55, -0.05), v + vec3(0.0, 1.95, -0.12), 0.26, 0.04, 8, rgb(40, 56, 66), PLAIN);
    let t = v + vec3(-0.4, 0.0, 1.0);
    b.limb(t + vec3(-0.9, 0.7, 0.0), t + vec3(0.9, 0.7, 0.0), 0.32, 0.32, 4, rgb(96, 70, 48), PLAIN);
    for (i, col) in [rgb(200, 60, 50), rgb(60, 110, 200), rgb(220, 190, 90)].into_iter().enumerate() {
        b.limb(t + vec3(-0.5 + i as f32 * 0.5, 1.0, 0.0), t + vec3(-0.5 + i as f32 * 0.5, 1.3, 0.0), 0.09, 0.06, 6, col, PLAIN);
    }
    // Weaponsmith: a broad figure at an anvil beside a glowing forge.
    let m = p3(SMITH_POS, 0.0);
    b.limb(m, m + vec3(0.0, 1.4, 0.0), 0.5, 0.3, 8, rgb(92, 62, 44), PLAIN);
    b.blob(m + vec3(0.0, 1.62, 0.0), Vec3::splat(0.21), 0.0, 6, rgb(190, 140, 108), PLAIN);
    let anvil = m + vec3(0.9, 0.0, 0.6);
    b.limb(anvil, anvil + vec3(0.0, 0.55, 0.0), 0.16, 0.2, 4, rgb(60, 60, 66), PLAIN);
    b.limb(anvil + vec3(-0.35, 0.62, 0.0), anvil + vec3(0.35, 0.62, 0.0), 0.14, 0.09, 4, rgb(80, 80, 88), PLAIN);
    let forge = m + vec3(-1.1, 0.0, 0.4);
    b.limb(forge, forge + vec3(0.0, 0.7, 0.0), 0.45, 0.4, 6, rgb(96, 90, 84), ROCK);
    let glow = 0.8 + 0.2 * (time * 6.0).sin();
    f.glow.sprite(forge + vec3(0.0, 0.8, 0.0), 0.7 * glow, right, up, alpha(rgb(255, 120, 40), 0.7));
    lights.add(forge + vec3(0.0, 1.0, 0.0), 4.0, rgb(255, 120, 50), 0.9 * glow);
    let b = &mut f.solid;
    // Tents around the edge.
    for (i, (x, z)) in [(9.0f32, 14.0f32), (11.0, 26.5), (26.0, 9.0), (28.5, 17.0)].into_iter().enumerate() {
        let p = vec3(x, 0.0, z);
        let cloth = if i % 2 == 0 { rgb(150, 120, 86) } else { rgb(122, 54, 40) };
        b.limb(p, p + vec3(0.0, 2.4, 0.0), 1.5, 0.05, 8, cloth, PLAIN);
        b.limb(p + vec3(0.0, 2.3, 0.0), p + vec3(0.0, 2.9, 0.0), 0.05, 0.05, 4, rgb(70, 50, 36), PLAIN);
    }
    // Campfire.
    let fire = vec3(18.0, 0.0, 19.0);
    for i in 0..7 {
        let a = i as f32 / 7.0 * std::f32::consts::TAU;
        b.blob(fire + vec3(a.cos() * 0.6, 0.1, a.sin() * 0.6), Vec3::splat(0.17), 0.2, i, rgb(90, 86, 80), ROCK);
    }
    let flick = 0.85 + 0.15 * (time * 9.0).sin() * (time * 5.3).cos();
    for i in 0..4 {
        let a = i as f32 * 0.8;
        f.solid.limb(fire + vec3(a.cos() * 0.4, 0.08, a.sin() * 0.4), fire + vec3(-a.cos() * 0.4, 0.15, -a.sin() * 0.4), 0.07, 0.06, 5, rgb(60, 40, 28), PLAIN);
    }
    f.solid.blob(fire + vec3(0.0, 0.2, 0.0), vec3(0.22, 0.3 * flick, 0.22), 0.1, 1, rgb(255, 210, 120), GLOW);
    f.glow.sprite(fire + vec3(0.0, 0.5, 0.0), 1.6 * flick, right, up, alpha(rgb(255, 120, 40), 0.55));
    for i in 0..24u32 {
        let t = (time * (0.9 + hash(i) * 0.6) + hash(i + 50)).fract();
        let d = Vec2::from_angle(i as f32 * 2.4 + time) * 0.28 * (1.0 - t);
        let c = if t < 0.4 { rgb(255, 220, 130) } else { rgb(255, 110, 30) };
        f.glow.sprite(fire + vec3(d.x, 0.2 + t * 1.6, d.y), 0.45 * (1.0 - t) + 0.08, right, up, alpha(c, 1.0 - t));
    }
    for i in 0..8u32 {
        let t = (time * 0.4 + hash(i + 90)).fract();
        f.smoke.sprite(fire + vec3((time * 0.5 + i as f32).sin() * 0.3, 1.6 + t * 2.5, 0.0), 0.6 + t * 1.2, right, up, alpha(rgb(90, 80, 72), 0.3 * (1.0 - t)));
    }
    lights.add(fire + vec3(0.0, 1.0, 0.0), 7.0, rgb(255, 150, 70), 1.1 * flick);
    // Waypoint: a ring of standing stones around a glowing seal.
    let w = p3(WAYPOINT_POS, 0.0);
    for i in 0..6 {
        let a = i as f32 / 6.0 * std::f32::consts::TAU;
        let q = w + vec3(a.cos() * 1.3, 0.0, a.sin() * 1.3);
        f.solid.limb(q, q + vec3(0.0, 1.1, 0.0), 0.16, 0.1, 5, rgb(150, 146, 140), ROCK);
    }
    f.marks.ring(w + vec3(0.0, 0.04, 0.0), 0.5, 1.0, alpha(rgb(110, 200, 255), 0.55 + 0.2 * (time * 2.0).sin()));
    lights.add(w + vec3(0.0, 0.8, 0.0), 4.0, rgb(110, 190, 255), 0.7);
    let _ = g;
}

/// Screen-space colour grade: cool shadows at the edges, warm haze in the middle,
/// and a soft vignette, like a cinematic action RPG camera.
fn grade(g: &Game) {
    let (w, h) = (screen_width(), screen_height());
    let c = vec2(w, h) * 0.5;
    let rings = 24;
    let mut vertices = vec![];
    let mut indices: Vec<u16> = vec![];
    // Two rings: inner fully clear, outer dark; triangles blend between them.
    for i in 0..rings {
        let a = i as f32 / rings as f32 * std::f32::consts::TAU;
        let d = vec2(a.cos(), a.sin());
        let inner = c + d * vec2(w * 0.42, h * 0.38);
        let outer = c + d * vec2(w * 0.82, h * 0.82);
        vertices.push(Vertex::new(inner.x, inner.y, 0.0, 0.0, 0.0, Color::new(0.0, 0.02, 0.03, 0.0)));
        vertices.push(Vertex::new(outer.x, outer.y, 0.0, 0.0, 0.0, Color::new(0.0, 0.02, 0.03, 0.72)));
    }
    for i in 0..rings as u16 {
        let j = (i + 1) % rings as u16;
        indices.extend([i * 2, i * 2 + 1, j * 2 + 1, i * 2, j * 2 + 1, j * 2]);
    }
    draw_mesh(&Mesh { vertices, indices, texture: None });
    // Warm lift over the play area, cooler toward the top of the screen.
    let warm = if g.area == crate::sim::TOWN { 0.07 } else { 0.05 };
    draw_rectangle(0.0, 0.0, w, h, Color::new(1.0, 0.72, 0.45, warm));
    draw_rectangle(0.0, 0.0, w, h * 0.25, Color::new(0.2, 0.35, 0.4, 0.06));
}

/// Flat text and bars drawn over the 3D scene.
fn overlay(v: &View, g: &Game) {
    for e in &g.enemies {
        let height = match e.kind {
            Kind::Boss => 5.4,
            Kind::Brute => 2.5,
            _ => 1.95,
        } * if e.rare.is_some() { 1.25 } else { 1.0 };
        let top = v.screen(e.pos, height);
        if e.hp < e.max_hp && e.kind != Kind::Boss {
            let w = 36.0 * v.zoom;
            draw_rectangle(top.x - w / 2.0, top.y, w, 4.0 * v.zoom, alpha(BLACK, 0.7));
            draw_rectangle(top.x - w / 2.0, top.y, w * (e.hp / e.max_hp).max(0.0), 4.0 * v.zoom, rgb(200, 50, 40));
        }
        if let Some(m) = e.rare {
            let name = format!("{m:?}");
            let size = 17.0 * v.zoom;
            label(&name, top.x - label_width(&name, size) / 2.0, top.y - 6.0, size, rgb(240, 220, 90));
        }
    }
    if g.area == crate::sim::TOWN {
        for n in crate::sim::Npc::ALL {
            let s = v.screen(n.pos(), 2.6);
            let size = 19.0 * v.zoom;
            let near = n.pos().distance(g.player.pos) < 2.3;
            let w = label_width(n.name(), size);
            draw_rectangle(s.x - w / 2.0 - 6.0, s.y - size * 0.9, w + 12.0, size * 1.2, alpha(BLACK, 0.6));
            label(n.name(), s.x - w / 2.0, s.y, size, if near { rgb(255, 230, 150) } else { rgb(210, 200, 180) });
        }
    }
    if let Some(p) = g.portal {
        let s = v.screen(p, 2.9);
        let size = 20.0 * v.zoom;
        label("NEXT AREA", s.x - label_width("NEXT AREA", size) / 2.0, s.y, size, rgb(160, 220, 255));
    }
    for t in &g.texts {
        let p = v.screen(t.pos, 1.8 + t.t * 1.4);
        let size = if t.crit { 32.0 } else { 21.0 };
        let c = if t.on_player {
            rgb(255, 80, 70)
        } else if t.crit {
            rgb(255, 210, 60)
        } else {
            WHITE
        };
        label(&t.text, p.x - 8.0, p.y, size * v.zoom, alpha(c, 1.0 - t.t));
    }
}

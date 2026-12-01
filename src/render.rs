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

thread_local! {
    static SEAL: Material = crate::shaders::seal_material();
}

/// Makes the finished frame fully opaque. Blended 2D layers lower the
/// framebuffer's alpha, which lets the page behind a web canvas (or the
/// background of a screenshot viewer) wash the picture out.
pub fn seal_alpha() {
    set_default_camera();
    SEAL.with(|m| {
        gl_use_material(m);
        draw_rectangle(0.0, 0.0, screen_width(), screen_height(), WHITE);
        gl_use_default_material();
    });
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
        // Tall screens keep about 10 units across: closer than landscape, so on a
        // phone the hero and monsters are big enough to read under the thumbs.
        // A phone on its side is short: show less height so the hero keeps a
        // readable size (12 units tall below 560 logical pixels, easing up to 17).
        let short = ((screen_height() - 400.0) / 300.0).clamp(0.0, 1.0);
        let top = (6.0 + (VIEW_HEIGHT / 2.0 - 6.0) * short).max(5.0 / aspect);
        // On a phone the controls cover the bottom, so the hero sits a little higher.
        let lift = if aspect < 0.95 { top * 0.12 } else { 0.0 };
        let right = vec3(1.0, 0.0, -1.0).normalize();
        let up = view_dir().cross(right);
        let focus = focus - up * lift;
        let eye = focus + shake + view_dir() * 40.0;
        let matrix = Mat4::orthographic_rh_gl(-top * aspect, top * aspect, -top, top, 1.0, 90.0)
            * Mat4::look_at_rh(eye, focus + shake, Vec3::Y);
        View { focus, matrix, zoom: (screen_height() / 720.0).min(screen_width() / 600.0).clamp(0.55, 2.0) }
    }

    /// Close camera on the hero for the character select screen, with the hero
    /// a little right of centre so the list on the left does not cover them.
    pub fn showcase(g: &Game) -> View {
        let aspect = screen_width() / screen_height();
        let top = 2.9;
        let right = vec3(1.0, 0.0, -1.0).normalize();
        let up = vec3(1.0, 0.55, 1.0).normalize().cross(right);
        let focus = if aspect < 0.95 {
            // Portrait: the hero stands in the upper half, above the list.
            p3(g.player.pos, 1.05) - up * top * 1.1
        } else {
            p3(g.player.pos, 1.05) - right * (top * aspect * 0.28)
        };
        let top = if aspect < 0.95 { top * 1.6 } else { top };
        // Lower, more cinematic angle than the play camera.
        let dir = vec3(1.0, 0.55, 1.0).normalize();
        let matrix = Mat4::orthographic_rh_gl(-top * aspect, top * aspect, -top, top, 1.0, 90.0)
            * Mat4::look_at_rh(focus + dir * 40.0, focus, Vec3::Y);
        View { focus, matrix, zoom: 1.0 }
    }

    /// Slow, low sweep over the camp for the title screen.
    pub fn title(time: f32) -> View {
        let aspect = screen_width() / screen_height();
        let top = if aspect < 1.0 { 9.0 } else { 5.8 };
        let a = 0.6 + (time * 0.04).sin() * 0.35;
        let focus = vec3(18.0, 3.6, 18.5);
        let dir = vec3(a.cos(), 0.34, a.sin()).normalize();
        let matrix = Mat4::orthographic_rh_gl(-top * aspect, top * aspect, -top, top, 1.0, 120.0)
            * Mat4::look_at_rh(focus + dir * 50.0, focus, Vec3::Y);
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
    /// Brazier flames: light sources.
    fires: Vec<Vec3>,
    /// Where mist banks gather along the edge.
    mist: Vec<Vec2>,
}

fn ground_height(level: &crate::level::Level, x: f32, z: f32) -> f32 {
    // Flat where the game is played, falling away into cliffs outside.
    let out = level.dist(vec2(x, z)) - 1.5;
    if out <= 0.0 {
        0.0
    } else {
        -(out * 0.55).min(4.5)
    }
}

/// Ground, rock, moss and sea colours of an area, so each one has its own look.
struct Biome {
    sand: Color,
    outside: Color,
    stone: [Color; 4],
    moss: [Color; 3],
    sea: Color,
    moss_chance: f32,
}

/// The second act's lands are the same kinds of ground, scorched: darker, with a
/// reddish cast in earth and stone and a murkier sea.
fn biome(area: u32) -> Biome {
    let b = zone_biome(area);
    if area == crate::sim::TOWN || ((area - 1) / 8) % 2 == 0 {
        return b;
    }
    let burn = |c: Color| Color::new((c.r * 0.86 + 0.03).min(1.0), c.g * 0.78, c.b * 0.72, c.a);
    Biome {
        sand: burn(b.sand),
        outside: burn(b.outside),
        stone: b.stone.map(burn),
        moss: b.moss.map(|c| Color::new(c.r * 0.8, c.g * 0.7, c.b * 0.6, c.a)),
        sea: Color::new(b.sea.r * 0.7 + 0.04, b.sea.g * 0.55, b.sea.b * 0.55, b.sea.a),
        moss_chance: b.moss_chance * 0.6,
    }
}

fn zone_biome(area: u32) -> Biome {
    let base = Biome {
        sand: rgb(126, 117, 103),
        outside: rgb(120, 116, 104),
        stone: [rgb(172, 168, 156), rgb(146, 141, 130), rgb(190, 183, 168), rgb(122, 117, 108)],
        moss: [rgb(104, 100, 52), rgb(122, 112, 60), rgb(88, 92, 48)],
        sea: rgb(26, 80, 74),
        moss_chance: 0.6,
    };
    if area == crate::sim::TOWN {
        return base;
    }
    match (area - 1) % 8 {
        // Ashen Hollow: grey ash over dark stone.
        1 => Biome {
            sand: rgb(112, 108, 102),
            outside: rgb(100, 98, 94),
            stone: [rgb(120, 118, 116), rgb(98, 96, 94), rgb(140, 136, 132), rgb(84, 82, 82)],
            moss: [rgb(90, 88, 80), rgb(110, 104, 92), rgb(76, 74, 70)],
            sea: rgb(30, 50, 56),
            moss_chance: 0.4,
        },
        // Saltmarsh: wet olive mud, mossy rock, a green sea.
        2 => Biome {
            sand: rgb(104, 104, 82),
            outside: rgb(96, 100, 80),
            stone: [rgb(140, 146, 128), rgb(118, 124, 108), rgb(158, 160, 142), rgb(100, 106, 92)],
            moss: [rgb(84, 110, 52), rgb(100, 124, 60), rgb(70, 96, 46)],
            sea: rgb(30, 76, 58),
            moss_chance: 0.9,
        },
        // The Coil: rust-red earth and stone.
        3 => Biome {
            sand: rgb(128, 98, 84),
            outside: rgb(118, 92, 80),
            stone: [rgb(160, 120, 104), rgb(136, 102, 90), rgb(176, 140, 120), rgb(112, 86, 76)],
            moss: [rgb(110, 80, 52), rgb(124, 94, 60), rgb(94, 70, 48)],
            sea: rgb(44, 54, 60),
            moss_chance: 0.35,
        },
        // Bone Garden: bleached, chalky ground.
        4 => Biome {
            sand: rgb(150, 142, 124),
            outside: rgb(140, 134, 118),
            stone: [rgb(204, 198, 182), rgb(180, 174, 160), rgb(220, 212, 196), rgb(160, 154, 140)],
            moss: [rgb(150, 140, 100), rgb(170, 160, 112), rgb(132, 126, 92)],
            sea: rgb(36, 76, 80),
            moss_chance: 0.3,
        },
        // Weeping Woods: dark loam, deep green moss everywhere.
        5 => Biome {
            sand: rgb(88, 80, 64),
            outside: rgb(82, 78, 62),
            stone: [rgb(120, 124, 110), rgb(98, 102, 90), rgb(136, 140, 124), rgb(84, 88, 78)],
            moss: [rgb(60, 92, 42), rgb(74, 108, 50), rgb(50, 80, 38)],
            sea: rgb(22, 60, 50),
            moss_chance: 1.0,
        },
        // Drowned Steps: cold blue-grey stone and dark water.
        6 => Biome {
            sand: rgb(104, 110, 112),
            outside: rgb(96, 102, 106),
            stone: [rgb(140, 150, 158), rgb(116, 126, 134), rgb(160, 168, 174), rgb(98, 106, 114)],
            moss: [rgb(80, 100, 90), rgb(94, 116, 104), rgb(68, 88, 80)],
            sea: rgb(20, 52, 76),
            moss_chance: 0.6,
        },
        // Vashra's Maw: bruised purple-red ground.
        7 => Biome {
            sand: rgb(104, 80, 82),
            outside: rgb(96, 74, 78),
            stone: [rgb(130, 108, 116), rgb(108, 88, 96), rgb(148, 126, 132), rgb(90, 72, 80)],
            moss: [rgb(96, 60, 70), rgb(112, 72, 80), rgb(80, 50, 60)],
            sea: rgb(40, 30, 50),
            moss_chance: 0.45,
        },
        _ => base,
    }
}

/// Tents, palisade, crates and barrels of the camp. They never move, so they are
/// built once with the terrain, in pieces that can be culled by distance.
fn camp_static() -> Vec<(Vec2, Builder)> {
    fn piece(pieces: &mut Vec<(Vec2, Builder)>, at: Vec2) -> &mut Builder {
        let i = match pieces.iter().position(|(c, _)| c.distance(at) < 6.0) {
            Some(i) => i,
            None => {
                pieces.push((at, Builder::default()));
                pieces.len() - 1
            }
        };
        &mut pieces[i].1
    }
    let mut pieces: Vec<(Vec2, Builder)> = vec![];
    let centre = vec2(18.0, 18.0);
    // A-frame tents with a dark opening facing the fire.
    for (i, (x, z)) in [(9.0f32, 14.0f32), (11.0, 26.5), (26.0, 9.0), (17.5, 30.5)].into_iter().enumerate() {
        let p = vec3(x, 0.0, z);
        let b = piece(&mut pieces, vec2(x, z));
        let (cloth, dark) = if i % 2 == 0 { (rgb(150, 120, 86), rgb(110, 86, 60)) } else { (rgb(122, 54, 40), rgb(90, 38, 30)) };
        let to_fire = (vec3(18.0, 0.0, 19.0) - p).normalize();
        let side = to_fire.cross(Vec3::Y);
        let (lx, hh, hw) = (1.6, 1.9, 1.5);
        let top_f = p + to_fire * lx + Vec3::Y * hh;
        let top_b = p - to_fire * lx + Vec3::Y * hh;
        for s_ in [-1.0f32, 1.0] {
            let (fa, ba) = (p + to_fire * lx + side * hw * s_, p - to_fire * lx + side * hw * s_);
            let inside = p + Vec3::Y * 0.4;
            let col = if s_ > 0.0 { cloth } else { dark };
            b.tri(fa, ba, top_b, inside, col, PLAIN);
            b.tri(fa, top_b, top_f, inside, col, PLAIN);
            // Darker stripes along the canvas.
            for k in [0.3f32, 0.62] {
                let (a1, b1) = (fa.lerp(top_f, k), ba.lerp(top_b, k));
                b.limb(a1, b1, 0.03, 0.03, 3, if s_ > 0.0 { dark } else { rgb(60, 40, 30) }, PLAIN);
            }
            // Guy ropes and stakes.
            let stake = p + side * s_ * (hw + 1.0);
            b.limb(top_f, stake + to_fire * lx, 0.012, 0.012, 3, rgb(180, 160, 120), PLAIN);
            b.limb(stake + to_fire * lx, stake + to_fire * lx + Vec3::Y * 0.25, 0.04, 0.02, 3, rgb(80, 60, 40), PLAIN);
        }
        // Back wall, open dark front, ridge pole.
        let back = [p - to_fire * lx - side * hw, p - to_fire * lx + side * hw, top_b];
        b.tri(back[0], back[1], back[2], p - to_fire * 3.0, dark, PLAIN);
        let front = [p + to_fire * lx - side * hw * 0.55, p + to_fire * lx + side * hw * 0.55, top_f - Vec3::Y * 0.5];
        b.tri(front[0], front[1], front[2], p, rgb(14, 10, 8), PLAIN);
        b.limb(top_f + to_fire * 0.2, top_b - to_fire * 0.2, 0.05, 0.05, 4, rgb(70, 50, 36), PLAIN);
        b.limb(top_f, top_f + Vec3::Y * 0.6, 0.04, 0.04, 4, rgb(70, 50, 36), PLAIN);
    }
    // Palisade of sharpened logs around the camp, open to the road east.
    for i in 0..96u32 {
        let a = i as f32 / 96.0 * std::f32::consts::TAU;
        if (a + 0.1).cos() > 0.972 {
            continue;
        }
        let d = Vec2::from_angle(a);
        let q = centre + d * 18.2;
        let h = 2.0 + hash(i) * 0.6;
        let tilt = vec3(d.x, 0.0, d.y) * 0.12;
        let base = p3(q, 0.0);
        let b = piece(&mut pieces, q);
        let col = if i % 3 == 0 { rgb(84, 62, 44) } else { rgb(98, 72, 50) };
        b.limb(base, base + Vec3::Y * h + tilt, 0.2, 0.18, 5, col, PLAIN);
        b.limb(base + Vec3::Y * h + tilt, base + Vec3::Y * (h + 0.45) + tilt * 1.2, 0.18, 0.0, 5, rgb(120, 92, 66), PLAIN);
        if i % 6 == 0 {
            b.limb(base + Vec3::Y * 1.2 - vec3(d.y, 0.0, -d.x) * 0.9, base + Vec3::Y * 1.2 + vec3(d.y, 0.0, -d.x) * 0.9, 0.05, 0.05, 3, rgb(70, 52, 36), PLAIN);
        }
    }
    // Crates and barrels by the trader and the stash.
    for (q, crate_) in [(vec2(24.6, 11.2), true), (vec2(25.4, 12.6), false), (vec2(10.6, 23.6), true), (vec2(11.2, 24.9), false), (vec2(12.4, 25.0), false)] {
        let at = p3(q, 0.0);
        let b = piece(&mut pieces, q);
        if crate_ {
            b.limb(at, at + Vec3::Y * 0.8, 0.5, 0.5, 4, rgb(120, 90, 56), PLAIN);
            b.limb(at + vec3(-0.35, 0.0, 0.35), at + vec3(0.35, 0.8, -0.35), 0.05, 0.05, 3, rgb(80, 58, 36), PLAIN);
        } else {
            b.limb(at, at + Vec3::Y * 0.9, 0.32, 0.32, 8, rgb(104, 70, 44), PLAIN);
            for y in [0.15f32, 0.75] {
                b.limb(at + Vec3::Y * y, at + Vec3::Y * (y + 0.06), 0.34, 0.34, 8, rgb(60, 58, 60), PLAIN);
            }
        }
    }
    pieces
}

fn build_terrain(key: (u32, u32)) -> Terrain {
    use crate::level::{Level, Prop};
    let level = Level::new(key.0, key.1);
    let bounds = level.bounds();
    let mut floor = Builder::default();
    let (x0, z0) = ((bounds.x - 12.0).floor() as i32, (bounds.y - 12.0).floor() as i32);
    let (x1, z1) = ((bounds.x + bounds.w + 12.0).ceil() as i32, (bounds.y + bounds.h + 12.0).ceil() as i32);
    let bio = biome(key.0);
    let sand = bio.sand;
    for x in x0..x1 {
        for z in z0..z1 {
            let d = level.dist(vec2(x as f32 + 0.5, z as f32 + 0.5));
            if d > 10.0 {
                continue;
            }
            let p = [(0, 0), (1, 0), (1, 1), (0, 1)].map(|(dx, dz)| {
                let (px, pz) = ((x + dx) as f32, (z + dz) as f32);
                vec3(px, ground_height(&level, px, pz) - 0.01, pz)
            });
            let mut normal = (p[3] - p[0]).cross(p[1] - p[0]).normalize_or_zero();
            if normal.y < 0.0 {
                normal = -normal;
            }
            let outside = d > 1.0;
            // Alpha carries how close the edge is; the shader turns it into dry scrub.
            let rim = (1.0 + d / 6.0).clamp(0.0, 1.0);
            let color = if outside { bio.outside } else { Color::new(sand.r, sand.g, sand.b, 1.0 - rim) };
            floor.quad(p, [Vec2::ZERO; 4], normal, color, if outside { ROCK } else { GROUND });
        }
    }
    let (lo, hi) = (vec2(x0 as f32 - 30.0, z0 as f32 - 30.0), vec2(x1 as f32 + 30.0, z1 as f32 + 30.0));
    floor.quad(
        [vec3(lo.x, -3.2, lo.y), vec3(hi.x, -3.2, lo.y), vec3(hi.x, -3.2, hi.y), vec3(lo.x, -3.2, hi.y)],
        [Vec2::ZERO; 4],
        Vec3::Y,
        bio.sea,
        WATER,
    );

    // Solid scenery in square chunks so that distant ones can be skipped.
    const CELL: f32 = 8.0;
    let origin = vec2(x0 as f32, z0 as f32);
    let (ci, cj) = ((((x1 - x0) as f32) / CELL).ceil() as i32, (((z1 - z0) as f32) / CELL).ceil() as i32);
    let mut chunks: Vec<(Vec2, Builder)> = vec![];
    for i in 0..ci {
        for j in 0..cj {
            let c = origin + vec2(i as f32 + 0.5, j as f32 + 0.5) * CELL;
            chunks.push((c, Builder::default()));
        }
    }
    let at = |p: Vec2| {
        let i = (((p.x - origin.x) / CELL) as i32).clamp(0, ci - 1);
        let j = (((p.y - origin.y) / CELL) as i32).clamp(0, cj - 1);
        (i * cj + j) as usize
    };
    let seed = key.1;
    let r = |k: u32| hash(seed.wrapping_add(k));
    let stone = bio.stone;
    // Strata lean the same way, like a real outcrop.
    let lean = |k: u32| {
        Quat::from_rotation_z(-0.45 + r(k) * 0.3) * Quat::from_rotation_x(0.3 + r(k + 1) * 0.35)
    };

    // Crags along both sides of the path.
    let mut k = 0;
    let mut x = x0 as f32;
    while x < x1 as f32 {
        let mut z = z0 as f32;
        while z < z1 as f32 {
            k += 17;
            let p = vec2(x + r(k) * 1.2 - 0.6, z + r(k + 1) * 1.2 - 0.6);
            let out = level.dist(p);
            // A ragged coastline with the sea beyond it.
            let coast = 6.5 + r(k + 8) * 2.5;
            if out > 1.5 && out < coast {
                let s = 0.45 + r(k + 2) * 0.8;
                // Rocks between the camera and the path stay low so they do not wall off the view.
                let (q, _, _) = level.nearest(p);
                let near = (p - q).dot(vec2(1.0, 1.0)) > 0.0;
                let tall = s * if near { 0.55 } else { 0.9 + r(k + 3) * 0.9 };
                let y = ground_height(&level, p.x, p.y) + tall * 0.2;
                let b = &mut chunks[at(p)].1;
                b.tilt = lean(k + 4);
                b.blob(p3(p, y), vec3(s * 1.25, tall, s * 0.7), 0.4, seed + k, stone[k as usize % 4], ROCK);
                // Moss and dry grass cling to the tops of the outcrops.
                if r(k + 11) < bio.moss_chance {
                    let moss = bio.moss[k as usize % 3];
                    b.tilt = Quat::IDENTITY;
                    b.blob(p3(p, y + tall * 0.72), vec3(s * 0.95, tall * 0.22, s * 0.6), 0.5, seed + k + 3, moss, GROUND);
                }
                // Big boulders further out build stepped cliffs, as on a sea crag.
                if out > 3.0 && r(k + 12) < 0.35 {
                    let big = s * 2.1;
                    b.tilt = lean(k + 13);
                    b.blob(p3(p + vec2(0.4, 0.3), y - 0.2), vec3(big * 1.1, big * if near { 0.5 } else { 0.85 }, big * 0.8), 0.35, seed + k + 21, stone[(k as usize + 2) % 4], ROCK);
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

    // A fence of broken remains and black cauldrons along the edge.
    let iron = rgb(40, 34, 34);
    let bone = rgb(152, 140, 118);
    let mut i = 0u32;
    for run in level.edge(0.26, 0.2) {
        for w in run.windows(2) {
            i += 1;
            let k = 40_000 + i * 11;
            // Patchy rather than a dotted line: whole stretches stay bare.
            let patch = ((i / 7) as f32 * 1.37).sin() * 0.5 + 0.5;
            if r(k + 4) > patch * 0.9 {
                continue;
            }
            let p = w[0] + (w[1] - w[0]) * r(k) + Vec2::from_angle(r(k + 5) * 6.28) * r(k + 6) * 0.5;
            let along = (w[1] - w[0]).normalize_or_zero();
            let d = Vec2::from_angle(along.to_angle() + (r(k + 1) - 0.5) * 2.4) * (0.15 + r(k + 2) * 0.3);
            let b = &mut chunks[at(p)].1;
            let color = if i % 3 == 0 { rgb(86, 78, 68) } else { bone };
            b.limb(p3(p - d, 0.06), p3(p + d, 0.08 + r(k + 3) * 0.45), 0.11, 0.05, 5, color, PLAIN);
        }
    }
    let mut mist = vec![];
    let mut i = 0u32;
    for run in level.edge(1.35, 1.1) {
        for &p in &run {
            i += 1;
            let k = 60_000 + i * 13;
            if i % 5 == 0 {
                mist.push(p);
            }
            // Gaps and a mix of rubble, cairns and the odd cauldron make the rim
            // look dropped rather than placed.
            if r(k) < 0.4 {
                continue;
            }
            let s = 0.42 + r(k + 2) * 0.16;
            let b = &mut chunks[at(p)].1;
            let pick = r(k + 5);
            let stone = bio.stone[(i % 4) as usize];
            if pick < 0.22 {
                b.blob(p3(p, s * 0.85), vec3(s, s, s), 0.04, k, iron, PLAIN);
                b.limb(p3(p, s * 1.6), p3(p, s * 1.95), s * 0.55, s * 0.68, 9, iron, PLAIN);
                b.limb(p3(p, s * 1.96), p3(p, s * 1.98), s * 0.46, s * 0.46, 9, rgb(12, 9, 10), PLAIN);
                if i % 2 == 0 {
                    // Smouldering coals heaped in the bowl.
                    for c in 0..4u32 {
                        let o = Vec2::from_angle(c as f32 * 1.7 + r(k + 6) * 6.0) * s * 0.25 * (c as f32).min(1.0);
                        b.blob(p3(p + o, s * 2.0), vec3(0.11, 0.06, 0.11), 0.3, k + c, if c == 0 { rgb(255, 150, 50) } else { rgb(190, 60, 24) }, GLOW);
                    }
                }
            } else if pick < 0.7 {
                // Broken masonry: a tilted block and a chip beside it.
                let a = r(k + 7) * 6.28;
                let d = Vec2::from_angle(a);
                b.blob(p3(p, s * 0.45), vec3(s * 1.1, s * 0.6, s * 0.75), 0.12, k, stone, ROCK);
                b.blob(p3(p + d * s * 1.3, s * 0.2), vec3(s * 0.45, s * 0.3, s * 0.4), 0.2, k + 1, stone, ROCK);
            } else {
                // A cairn of stacked stones.
                let mut y = 0.0;
                for c in 0..3u32 {
                    let rr = s * (0.75 - c as f32 * 0.2);
                    b.blob(p3(p, y + rr * 0.55), vec3(rr, rr * 0.6, rr), 0.15, k + c, stone, ROCK);
                    y += rr * 1.05;
                }
            }
    }
    }

    // Trees, ruins, graves and braziers along the way.
    let zone = if key.0 == crate::sim::TOWN { 0 } else { (key.0 - 1) % 8 };
    let weeping = zone == 5 || zone == 2;
    // The Bone Garden is strewn with the dead: skulls, long bones and ribcages
    // half sunk in the dust, thickest towards the path's edges.
    if zone == 4 {
        let bone = rgb(188, 178, 150);
        let aged = rgb(150, 138, 110);
        let total = level.length();
        let mut s = 3.0;
        let mut n = 0u32;
        while s < total - 3.0 {
            n += 1;
            s += 0.9 + r(90_000 + n) * 1.2;
            let (mid, half, dir) = level.at(s);
            let across = (r(90_100 + n) * 2.0 - 1.0).signum() * (0.25 + r(90_200 + n).sqrt() * 0.75);
            let p = mid + dir.perp() * across * half * 0.9;
            if level.dist(p) > -0.6 {
                continue;
            }
            let k = 91_000 + n * 7;
            let b = &mut chunks[at(p)].1;
            let col = if r(k) < 0.5 { bone } else { aged };
            let a = Vec2::from_angle(r(k + 1) * std::f32::consts::TAU);
            // Bones are flat strips lit from above: thin round limbs turn dark
            // on the side the camera sees.
            let face = vec3(1.0, 0.0, -1.0).normalize();
            let strip = |b: &mut crate::mesh::Builder, u: Vec3, v: Vec3, w: f32| {
                let d = v - u;
                let flat = vec3(-d.z, 0.0, d.x).normalize_or_zero();
                let side = if d.y.abs() > d.length() * 0.4 { face } else { flat } * w;
                b.quad([u - side, u + side, v + side, v - side], [Vec2::ZERO; 4], Vec3::Y, col, PLAIN);
            };
            match (r(k + 2) * 5.0) as u32 {
                0 | 1 => {
                    // Skull: a pale dome with a jaw and two dark sockets facing the camera.
                    let c = p3(p, 0.16);
                    b.blob(c, vec3(0.22, 0.19, 0.24), 0.05, k, col, PLAIN);
                    b.blob(c + vec3(0.1, -0.08, 0.1), vec3(0.14, 0.07, 0.14), 0.05, k + 1, col, PLAIN);
                    for side in [-1.0f32, 1.0] {
                        let e = c + vec3(0.14, 0.02, 0.14) + face * side * 0.08;
                        b.blob(e, Vec3::splat(0.05), 0.0, k + 2, rgb(20, 16, 14), PLAIN);
                    }
                }
                2 | 3 => {
                    // A long bone with knobbed ends, lying in the dust.
                    let h = a * (0.3 + r(k + 3) * 0.2);
                    strip(b, p3(p - h, 0.05), p3(p + h, 0.05), 0.05);
                    for e in [p - h, p + h] {
                        b.blob(p3(e, 0.06), Vec3::splat(0.08), 0.1, k + 4, col, PLAIN);
                    }
                }
                _ => {
                    // A ribcage: a spine and curved ribs arching up out of the ground.
                    let h = a * 0.55;
                    strip(b, p3(p - h, 0.07), p3(p + h, 0.07), 0.06);
                    for i in 0..5 {
                        let t = -0.8 + i as f32 * 0.4;
                        let base = p + h * t;
                        for side in [-1.0f32, 1.0] {
                            let out = a.perp() * side;
                            // Three segments bowing out and down, shorter towards the ends.
                            let span = 1.0 - t.abs() * 0.35;
                            let p1 = p3(base + out * 0.16 * span, 0.2 * span);
                            let p2 = p3(base + out * 0.34 * span + h * 0.06, 0.16 * span);
                            let p3_ = p3(base + out * 0.44 * span + h * 0.1, 0.02);
                            strip(b, p3(base, 0.08), p1, 0.03);
                            strip(b, p1, p2, 0.028);
                            strip(b, p2, p3_, 0.024);
                        }
                    }
                }
            }
        }
    }
    // Ashen Hollow: drifts of pale ash along the path, some still smouldering
    // with a few coals and charred sticks poking out.
    if zone == 1 {
        let ash = [rgb(196, 192, 186), rgb(172, 168, 162), rgb(214, 208, 200)];
        let total = level.length();
        let mut s = 3.0;
        let mut n = 0u32;
        while s < total - 3.0 {
            n += 1;
            s += 1.6 + r(95_000 + n) * 2.4;
            let (mid, half, dir) = level.at(s);
            let across = (r(95_100 + n) * 2.0 - 1.0).signum() * (0.5 + r(95_200 + n) * 0.5);
            let p = mid + dir.perp() * across * half;
            if level.dist(p) > -0.5 {
                continue;
            }
            let k = 96_000 + n * 9;
            let b = &mut chunks[at(p)].1;
            let size = 0.8 + r(k) * 0.8;
            for j in 0..3u32 {
                let o = Vec2::from_angle(r(k + j) * 6.28) * size * 0.5 * r(k + 3 + j);
                b.blob(p3(p + o, 0.0), vec3(size * (0.7 - j as f32 * 0.15), size * 0.24, size * (0.6 - j as f32 * 0.12)), 0.25, k + j, ash[(j + n) as usize % 3], GROUND);
            }
            if r(k + 6) < 0.55 {
                for j in 0..3u32 {
                    let o = Vec2::from_angle(r(k + 10 + j) * 6.28) * size * 0.3;
                    b.blob(p3(p + o, size * 0.18), Vec3::splat(0.09 + r(k + 13 + j) * 0.06), 0.2, k + 13 + j, rgb(255, 120, 36), GLOW);
                }
                let a = Vec2::from_angle(r(k + 20) * 6.28);
                b.limb(p3(p - a * size * 0.5, 0.05), p3(p + a * size * 0.6, 0.3), 0.05, 0.035, 4, rgb(30, 24, 20), PLAIN);
            }
        }
    }
    // The Coil: long shed serpent skins lie in S-curves by the path, pale and
    // banded like scales.
    if zone == 3 {
        let total = level.length();
        let mut s = 4.0;
        let mut n = 0u32;
        while s < total - 4.0 {
            n += 1;
            s += 4.0 + r(97_000 + n) * 5.0;
            let (mid, half, dir) = level.at(s);
            let across = (r(97_100 + n) * 2.0 - 1.0).signum() * (0.45 + r(97_200 + n) * 0.4);
            let p = mid + dir.perp() * across * half;
            if level.dist(p) > -1.2 {
                continue;
            }
            let k = 98_000 + n * 13;
            let b = &mut chunks[at(p)].1;
            let a = Vec2::from_angle(r(k) * 6.28);
            let len = 2.6 + r(k + 1) * 1.8;
            let wig = 0.35 + r(k + 2) * 0.25;
            let segs = 16;
            let pt = |i: usize| {
                let t = i as f32 / segs as f32;
                p + a * (t - 0.5) * len + a.perp() * (t * 9.0 + r(k + 3) * 6.0).sin() * wig
            };
            for i in 0..segs {
                let t = i as f32 / segs as f32;
                let (u, v) = (pt(i), pt(i + 1));
                let d = (v - u).normalize_or_zero().perp();
                // Widest a third of the way along, tapering to a tail.
                let w = |t: f32| 0.2 * (1.0 - ((t - 0.3) / 0.75).abs()).max(0.15);
                let (wu, wv) = (w(t), w(t + 1.0 / segs as f32));
                let col = if i % 2 == 0 { rgb(176, 166, 128) } else { rgb(148, 136, 102) };
                b.quad([p3(u - d * wu, 0.03), p3(u + d * wu, 0.03), p3(v + d * wv, 0.03), p3(v - d * wv, 0.03)], [Vec2::ZERO; 4], Vec3::Y, col, PLAIN);
                // A darker spine line down the middle.
                b.quad([p3(u - d * wu * 0.2, 0.035), p3(u + d * wu * 0.2, 0.035), p3(v + d * wv * 0.2, 0.035), p3(v - d * wv * 0.2, 0.035)], [Vec2::ZERO; 4], Vec3::Y, rgb(110, 98, 70), PLAIN);
            }
        }
    }
    // Drowned Steps: rainwater stands in shallow, ragged puddles on the path.
    if zone == 6 {
        let total = level.length();
        let mut s = 3.0;
        let mut n = 0u32;
        while s < total - 3.0 {
            n += 1;
            s += 1.8 + r(99_000 + n) * 2.6;
            let (mid, half, dir) = level.at(s);
            let p = mid + dir.perp() * (r(99_100 + n) * 2.0 - 1.0) * half * 0.75;
            let size = 0.4 + r(99_200 + n) * 0.7;
            if level.dist(p) > -size - 0.3 {
                continue;
            }
            let k = 99_500 + n * 17;
            let b = &mut chunks[at(p)].1;
            let stretch = Vec2::from_angle(r(k) * 6.28);
            let rim: Vec<Vec3> = (0..12)
                .map(|i| {
                    let a = Vec2::from_angle(i as f32 / 12.0 * std::f32::consts::TAU);
                    let rad = size * (0.7 + r(k + 1 + i) * 0.45);
                    let d = a * rad + stretch * a.dot(stretch) * rad * 0.5;
                    p3(p + d, 0.025)
                })
                .collect();
            let c = p3(p, 0.025);
            for i in 0..12 {
                b.tri(c, rim[i], rim[(i + 1) % 12], c - Vec3::Y, rgb(40, 52, 62), WATER);
            }
        }
    }
    // Clifftop Ruin: stubs of old walls in cut blocks run beside the path,
    // broken to ragged heights, with fallen blocks at their feet.
    if key.0 != crate::sim::TOWN && zone == 0 {
        let total = level.length();
        let mut s = 6.0;
        let mut n = 0u32;
        while s < total - 6.0 {
            n += 1;
            s += 7.0 + r(88_000 + n) * 7.0;
            let side = if r(88_100 + n) < 0.5 { -1.0 } else { 1.0 };
            let blocks = 4 + (r(88_200 + n) * 4.0) as u32;
            for i in 0..blocks {
                let (mid, half, dir) = level.at(s + i as f32 * 0.86);
                let p = mid + dir.perp() * side * (half - 0.9);
                if level.dist(p) > -0.4 {
                    continue;
                }
                let k = 89_000 + n * 23 + i * 3;
                let b = &mut chunks[at(p)].1;
                let col = bio.stone[(k % 4) as usize];
                // Taller in the middle of the run, crumbling at the ends.
                let mid_t = 1.0 - ((i as f32 + 0.5) / blocks as f32 - 0.5).abs() * 2.0;
                let courses = 1 + (mid_t * (2.0 + r(k) * 3.0)).round() as u32;
                for c in 0..courses {
                    let y = c as f32 * 0.42;
                    let off = dir * (if c % 2 == 0 { 0.0 } else { 0.18 });
                    b.limb(p3(p + off, y), p3(p + off, y + 0.4), 0.56, 0.54, 4, col, ROCK);
                }
                if r(k + 1) < 0.35 {
                    let fall = p + dir.perp() * -side * (0.7 + r(k + 2) * 0.6) + dir * (r(k + 3) - 0.5);
                    b.blob(p3(fall, 0.16), vec3(0.32, 0.18, 0.26), 0.15, k + 4, col, ROCK);
                }
            }
        }
    }
    // Vashra's Maw: the ribs of something vast rise from both edges of the path
    // and curl inward overhead without meeting.
    if zone == 7 {
        let face = vec3(1.0, 0.0, -1.0).normalize();
        let total = level.length();
        let mut s = 8.0;
        let mut n = 0u32;
        while s < total - 8.0 {
            n += 1;
            s += 9.0 + r(93_000 + n) * 6.0;
            for (rib, side) in (0..3u32).flat_map(|q| [(q, -1.0f32), (q, 1.0)]) {
                let (mid, half, dir) = level.at(s + rib as f32 * 1.3);
                let out = dir.perp() * side;
                let root = mid + out * (half + 0.4);
                let k = 94_000 + n * 11 + rib * 2 + (side > 0.0) as u32;
                let b = &mut chunks[at(root)].1;
                let col = [rgb(168, 156, 128), rgb(142, 130, 104)][(n % 2) as usize];
                // The middle rib of each set stands tallest.
                let tall = (3.0 + r(k) * 0.8) * if rib == 1 { 1.2 } else { 0.95 };
                // Points along a hook: up out of the ground, then bending over the path.
                let pts: Vec<Vec3> = (0..=6)
                    .map(|i| {
                        let t = i as f32 / 6.0;
                        let a = t * 2.0;
                        p3(root - out * (1.0 - a.cos()) * 1.3 + dir * t * 0.4, a.sin() * tall * 0.55 + t * 0.6)
                    })
                    .collect();
                for (i, w) in pts.windows(2).enumerate() {
                    let wd = 0.28 * (1.0 - i as f32 / 7.0);
                    let d = w[1] - w[0];
                    let flat = vec3(-d.z, 0.0, d.x).normalize_or_zero();
                    let sd = if d.y.abs() > d.length() * 0.4 { face } else { flat } * wd;
                    b.quad([w[0] - sd, w[0] + sd, w[1] + sd * 0.85, w[1] - sd * 0.85], [Vec2::ZERO; 4], Vec3::Y, col, PLAIN);
                }
                // A knuckle of vertebra where it leaves the ground.
                b.blob(p3(root, 0.15), vec3(0.45, 0.3, 0.45), 0.2, k + 1, col, ROCK);
            }
        }
    }
    let mut fires = vec![];
    for (n, (p, kind, sz)) in level.props(seed).into_iter().enumerate() {
        let k = 80_000 + n as u32 * 29;
        let b = &mut chunks[at(p)].1;
        let c = p3(p, 0.0);
        match kind {
            Prop::Tree => {
                let bark = rgb(52, 44, 38);
                let top = c + vec3(r(k) - 0.5, 2.6 * sz, r(k + 1) - 0.5) * vec3(0.6, 1.0, 0.6);
                b.limb(c, top, 0.24 * sz, 0.08 * sz, 6, bark, PLAIN);
                // Roots splayed on the ground.
                for j in 0..4 {
                    let d = Vec2::from_angle(j as f32 * 1.57 + r(k + j) ) * 0.7 * sz;
                    b.limb(c + vec3(0.0, 0.25, 0.0), p3(p + d, 0.0), 0.12 * sz, 0.03, 4, bark, PLAIN);
                }
                // Bare, crooked branches.
                for j in 0..6 {
                    let h = 0.45 + j as f32 * 0.09;
                    let from = c.lerp(top, h);
                    let a = r(k + 10 + j) * std::f32::consts::TAU;
                    let len = (1.4 - h) * 1.6 * sz;
                    let mid = from + vec3(a.cos() * len * 0.55, len * 0.35, a.sin() * len * 0.55);
                    let tip = mid + vec3(a.cos() * len * 0.5 + (r(k + 20 + j) - 0.5) * 0.6, len * 0.45, a.sin() * len * 0.5);
                    b.limb(from, mid, 0.07 * sz, 0.04 * sz, 4, bark, PLAIN);
                    b.limb(mid, tip, 0.04 * sz, 0.0, 3, bark, PLAIN);
                    // The Weeping Woods (and some marsh trees) trail curtains of
                    // grey-green moss from their boughs.
                    if weeping && (zone == 5 || j % 2 == 0) {
                        for q in 0..3u32 {
                            let t = 0.35 + q as f32 * 0.25;
                            let hang = mid.lerp(tip, t) + vec3(0.0, -0.02, 0.0);
                            let drop = (0.9 + r(k + 40 + j * 3 + q) * 1.3) * sz * (1.0 - t * 0.4);
                            let sway = vec3(r(k + 60 + j + q) - 0.5, 0.0, r(k + 70 + j + q) - 0.5) * 0.25;
                            let moss = [rgb(70, 84, 54), rgb(80, 92, 60), rgb(60, 74, 48)][(j + q) as usize % 3];
                            let end = hang + vec3(0.0, -drop, 0.0) + sway;
                            // A ribbon turned to the camera and lit from above, so it reads
                            // as soft moss rather than a dark stake.
                            let side = vec3(1.0, 0.0, -1.0).normalize() * 0.09 * sz;
                            let midp = hang.lerp(end, 0.55) + sway * 0.3;
                            b.quad([hang - side, hang + side, midp + side * 0.8, midp - side * 0.8], [Vec2::ZERO; 4], Vec3::Y, moss, PLAIN);
                            b.quad([midp - side * 0.8, midp + side * 0.8, end + side * 0.15, end - side * 0.15], [Vec2::ZERO; 4], Vec3::Y, moss, PLAIN);
                        }
                    }
                }
            }
            Prop::Pillar => {
                let marble = rgb(150, 144, 132);
                let h = (1.2 + r(k) * 2.2) * sz;
                b.limb(c, c + vec3(0.0, 0.25, 0.0), 0.62 * sz, 0.6 * sz, 4, rgb(120, 114, 104), ROCK);
                b.limb(c + vec3(0.0, 0.25, 0.0), c + vec3(0.0, h, 0.0), 0.4 * sz, 0.36 * sz, 8, marble, ROCK);
                // Fallen drum beside it.
                let fall = p + Vec2::from_angle(r(k + 2) * 6.28) * 1.1 * sz;
                let dir = Vec2::from_angle(r(k + 3) * 6.28) * 0.45 * sz;
                b.limb(p3(fall - dir, 0.33 * sz), p3(fall + dir, 0.33 * sz), 0.34 * sz, 0.34 * sz, 8, marble, ROCK);
            }
            Prop::Grave => {
                let tilt = vec3(r(k) - 0.5, 0.0, r(k + 1) - 0.5) * 0.5;
                b.blob(c + vec3(0.0, 0.45, 0.0) * sz + tilt * 0.4, vec3(0.32, 0.5, 0.1) * sz, 0.12, k, rgb(110, 106, 98), ROCK);
                b.blob(c + vec3(0.0, 0.04, 0.5) * sz, vec3(0.32, 0.06, 0.55) * sz, 0.3, k + 1, rgb(84, 70, 52), GROUND);
            }
            Prop::Brazier => {
                let iron = rgb(46, 40, 38);
                for j in 0..3 {
                    let d = Vec2::from_angle(j as f32 * 2.09) * 0.35 * sz;
                    b.limb(p3(p + d, 0.0), c + vec3(0.0, 0.85 * sz, 0.0), 0.05 * sz, 0.04 * sz, 4, iron, PLAIN);
                }
                let bowl = c + vec3(0.0, 0.95 * sz, 0.0);
                b.limb(bowl - vec3(0.0, 0.15 * sz, 0.0), bowl + vec3(0.0, 0.1 * sz, 0.0), 0.22 * sz, 0.42 * sz, 9, iron, PLAIN);
                b.blob(bowl + vec3(0.0, 0.06 * sz, 0.0), vec3(0.36, 0.08, 0.36) * sz, 0.3, k, rgb(120, 30, 14), GLOW);
                for j in 0..6u32 {
                    let o = Vec2::from_angle(j as f32 * 1.05 + r(k + j)) * (0.08 + r(k + j + 7) * 0.2) * sz;
                    let hot = if j % 2 == 0 { rgb(255, 170, 60) } else { rgb(220, 80, 26) };
                    b.blob(bowl + vec3(o.x, 0.1 * sz, o.y), vec3(0.08, 0.06, 0.08) * sz, 0.4, k + j, hot, GLOW);
                }
                fires.push(bowl + vec3(0.0, 0.3 * sz, 0.0));
            }
        }
    }

    // Loose stones and dry grass inside.
    let area = level.length() * 12.0;
    let mut placed = 0;
    let mut tries = 0u32;
    while placed < area as u32 && tries < area as u32 * 8 {
        tries += 1;
        let k = 100_000 + tries * 7;
        let p = vec2(bounds.x + r(k) * bounds.w, bounds.y + r(k + 1) * bounds.h);
        let d = level.dist(p);
        if d > -0.2 {
            continue;
        }
        placed += 1;
        let i = placed;
        let rim = (1.0 + d / 8.0).clamp(0.0, 1.0);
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

    if level.town {
        chunks.extend(camp_static());
    }
    Terrain {
        key,
        flat: floor.finish(),
        solid: chunks.into_iter().map(|(c, b)| (c, b.finish())).collect(),
        fires,
        mist,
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
                    flash: false,
                    hurt: p.flash > 0.0,
                    chilled: false,
                },
            );
        }
        f.marks.ring(p3(p.pos, 0.03), 0.5, 0.56, alpha(rgb(255, 170, 80), 0.7));
    } else {
        // The fallen hero lies on their back where they died, in a dark pool.
        let mut body = Builder::default();
        models::hero(
            &mut body,
            &Pose { at: p3(p.pos, 0.0), dir: p.facing, scale: 1.0, walk: 0.0, moving: 0.0, attack: 0.0, flash: false, hurt: false, chilled: false },
        );
        let side = vec3(p.facing.y, 0.0, -p.facing.x);
        let q = Quat::from_axis_angle(side, -1.45);
        f.solid.append_rotated(body, q, p3(p.pos, 0.34));
        let head = q * Vec3::Y;
        let towards = vec2(head.x, head.z).normalize_or_zero();
        // A thin dark disc in the solid pass, so the body lies in it rather than under it.
        let blood = rgb(48, 6, 6);
        for (o, r) in [(1.6, 0.6), (2.1, 0.34), (1.15, 0.4)] {
            let c = p3(p.pos + towards * o, 0.0);
            f.solid.limb(c, c + vec3(0.0, 0.015, 0.0), r, r, 12, blood, PLAIN);
        }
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
                hurt: false,
                chilled: e.chill > 0.0,
            },
        );
        if e.rare.is_some() {
            f.marks.ring(p3(e.pos, 0.04), e.radius + 0.12, e.radius + 0.22, rgb(240, 220, 90));
        }
        // A faint halo round the eyes keeps monsters readable in the dark.
        let eyes = match e.kind {
            Kind::Skeleton | Kind::Archer => Some((1.5, 0.18, 0.065)),
            Kind::Brute => Some((1.38, 0.62, 0.08)),
            Kind::Boss => None,
        };
        if let Some((h, fwd, side)) = eyes {
            let right = vec3(1.0, 0.0, -1.0).normalize();
            let up = view_dir().cross(right);
            let look = aim.normalize_or_zero();
            let sd = vec2(-look.y, look.x);
            for sgn in [-1.0f32, 1.0] {
                let o = (look * fwd + sd * side * sgn) * scale;
                let at = p3(e.pos + o, h * scale);
                f.glow.sprite(at, 0.16 * scale, right, up, alpha(rgb(255, 70, 30), 0.55));
            }
        }
        // A spray of sparks and bone chips from the hit.
        if e.flash > 0.0 {
            let k = 1.0 - (e.flash / 0.1).clamp(0.0, 1.0);
            let right = vec3(1.0, 0.0, -1.0).normalize();
            let up = view_dir().cross(right);
            let from = (e.pos - p.pos).normalize_or_zero();
            let seed = e.id * 37;
            let centre = p3(e.pos, 1.0 * scale);
            for i in 0..8u32 {
                let ang = from.to_angle() + (hash(seed + i) - 0.5) * 2.0;
                let d = Vec2::from_angle(ang) * (0.3 + k * (0.6 + hash(seed + i + 9) * 0.6));
                let lift = (hash(seed + i + 20) - 0.3) * 0.8 * k - k * k * 0.4;
                let c = if i % 3 == 0 { rgb(255, 240, 200) } else { rgb(255, 170, 70) };
                let at = centre + vec3(d.x, lift, d.y);
                f.glow.sprite(at, 0.16 * (1.0 - k * 0.5), right, up, alpha(c, 1.0 - k * 0.5));
                // A short streak behind each spark.
                let back = vec3(d.x, lift, d.y).normalize_or_zero() * 0.18;
                f.glow.sprite(at - back, 0.1 * (1.0 - k * 0.5), right, up, alpha(c, 0.6 * (1.0 - k)));
            }
            f.glow.sprite(centre, 0.8 * (1.0 - k * 0.7), right, up, alpha(rgb(255, 210, 140), 0.7 * (1.0 - k)));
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
        let (core, halo, deep) = if s.hostile {
            (rgb(255, 220, 255), rgb(180, 60, 240), rgb(90, 20, 140))
        } else {
            (rgb(255, 244, 200), rgb(255, 120, 28), rgb(200, 40, 10))
        };
        let seed = (s.pos.x * 7.0 + s.pos.y * 13.0) as i32 as u32;
        f.solid.blob(c, Vec3::splat(0.14), 0.0, 1, core, GLOW);
        let back = vec3(s.vel.x, 0.0, s.vel.y).normalize_or_zero();
        // Flickering head of flame.
        for i in 0..5u32 {
            let j = vec3(hash(seed + i * 3) - 0.5, hash(seed + i * 3 + 1) * 0.6, hash(seed + i * 3 + 2) - 0.5) * 0.35;
            f.glow.sprite(c + j, 0.32 + hash(seed + i) * 0.2, right, up, alpha(halo, 0.7));
        }
        // A tapering tail that sheds embers and smoke.
        for i in 0..10 {
            let t = i as f32 / 10.0;
            let wob = vec3(0.0, (time * 30.0 + i as f32).sin() * 0.06 + t * 0.25, 0.0);
            let col = if t < 0.5 { halo } else { deep };
            f.glow.sprite(c - back * t * 1.8 + wob, 0.6 * (1.0 - t * 0.75), right, up, alpha(col, 0.85 * (1.0 - t)));
        }
        for i in 0..6u32 {
            let t = (time * 3.0 + hash(i * 17)).fract();
            let side = vec3(hash(i * 5 + seed) - 0.5, 0.0, hash(i * 7 + seed) - 0.5) * 0.9 * t;
            f.glow.sprite(c - back * (0.4 + t * 2.2) + side + Vec3::Y * t * 0.6, 0.07, right, up, alpha(rgb(255, 210, 120), 1.0 - t));
            if !s.hostile {
                f.smoke.sprite(c - back * (1.2 + t * 2.0) + Vec3::Y * (0.2 + t * 0.8), 0.3 + t * 0.4, right, up, alpha(rgb(60, 50, 46), 0.25 * (1.0 - t)));
            }
        }
        lights.add(c, 5.0, halo, 1.6);
    }

    for fx in &g.fx {
        let k = (fx.t / fx.life).clamp(0.0, 1.0);
        let a = 1.0 - k;
        match fx.kind {
            FxKind::Swing => {
                let base = fx.dir.y.atan2(fx.dir.x);
                let end = (k * 2.2).min(1.0);
                let n = 20;
                for i in 0..n {
                    let ang = |j: i32| Vec2::from_angle(base - 1.3 + j as f32 / n as f32 * 2.6 * end);
                    let (d0, d1) = (ang(i), ang(i + 1));
                    let lead = i as f32 / n as f32;
                    // Broad, fading trail.
                    let q = [
                        p3(fx.pos + d0 * fx.radius * 0.4, 0.85),
                        p3(fx.pos + d0 * fx.radius, 1.0),
                        p3(fx.pos + d1 * fx.radius, 1.0),
                        p3(fx.pos + d1 * fx.radius * 0.4, 0.85),
                    ];
                    f.marks.quad(q, [Vec2::ZERO; 4], Vec3::Y, alpha(rgb(255, 196, 140), a * lead * lead * 0.6), PLAIN);
                    // Bright cutting edge.
                    let q = [
                        p3(fx.pos + d0 * fx.radius * 0.9, 1.0),
                        p3(fx.pos + d0 * fx.radius * 1.04, 1.02),
                        p3(fx.pos + d1 * fx.radius * 1.04, 1.02),
                        p3(fx.pos + d1 * fx.radius * 0.9, 1.0),
                    ];
                    f.marks.quad(q, [Vec2::ZERO; 4], Vec3::Y, alpha(rgb(255, 250, 235), a * lead), PLAIN);
                }
                let tip = fx.pos + Vec2::from_angle(base - 1.3 + 2.6 * end) * fx.radius;
                for i in 0..5u32 {
                    let d = vec3(hash(i) - 0.5, hash(i + 9), hash(i + 4) - 0.5) * k * 1.2;
                    f.glow.sprite(p3(tip, 1.0) + d, 0.08, right, up, alpha(rgb(255, 220, 160), a));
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
                // Snow and frost motes drifting up from the wave.
                for i in 0..30u32 {
                    let d = Vec2::from_angle(i as f32 * 0.2094 + hash(i) * 0.3) * r * (0.4 + hash(i + 3) * 0.6);
                    f.glow.sprite(p3(fx.pos + d, 0.2 + k * (0.6 + hash(i + 8) * 1.4)), 0.07, right, up, alpha(rgb(235, 250, 255), a));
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
                // Cracks split from the impact and glow as they cool.
                for i in 0..9u32 {
                    let mut at = fx.pos;
                    let mut dir = Vec2::from_angle(i as f32 * 0.698 + hash(i + 40) * 0.4);
                    let reach = fx.radius * (0.7 + hash(i + 50) * 0.4) * (k * 3.0).min(1.0);
                    let steps = 4;
                    for j in 0..steps {
                        dir = Vec2::from_angle(dir.y.atan2(dir.x) + (hash(i * 7 + j) - 0.5) * 0.7);
                        let next = at + dir * reach / steps as f32;
                        let w = 0.09 * (1.0 - j as f32 / steps as f32) + 0.02;
                        let side = (next - at).perp().normalize_or_zero() * w;
                        let q = [p3(at - side, 0.07), p3(at + side, 0.07), p3(next + side, 0.07), p3(next - side, 0.07)];
                        f.marks.quad(q, [Vec2::ZERO; 4], Vec3::Y, alpha(rgb(20, 12, 8), a * 0.9), PLAIN);
                        let q = [p3(at - side * 0.4, 0.075), p3(at + side * 0.4, 0.075), p3(next + side * 0.4, 0.075), p3(next - side * 0.4, 0.075)];
                        f.marks.quad(q, [Vec2::ZERO; 4], Vec3::Y, alpha(c, a), PLAIN);
                        at = next;
                    }
                }
                lights.add(p3(fx.pos, 1.0), fx.radius * 2.2, c, a * 2.0);
            }
            FxKind::Burst => {
                // Layered fireball: white core, orange body, red rim, then smoke rising.
                let grow = k.sqrt();
                // A ring of fire racing out along the ground, then gone.
                let wave = fx.radius * (0.3 + k.powf(0.4) * 1.0);
                let fire_a = (1.0 - k).powi(2);
                if fire_a > 0.02 {
                    for i in 0..28u32 {
                        let d = Vec2::from_angle(i as f32 / 28.0 * std::f32::consts::TAU + fx.pos.y);
                        let at = p3(fx.pos + d * wave, 0.2 + hash(i + 80) * 0.15);
                        let c = if i % 3 == 0 { rgb(255, 220, 140) } else { rgb(255, 120, 36) };
                        f.glow.sprite(at, 0.28 + 0.15 * (1.0 - k), right, up, alpha(c, fire_a * 0.85));
                    }
                }
                f.glow.sprite(p3(fx.pos, 0.9), fx.radius * (0.4 + grow * 0.9), right, up, alpha(rgb(200, 50, 16), a * 0.7));
                f.glow.sprite(p3(fx.pos, 0.9), fx.radius * (0.3 + grow * 0.6), right, up, alpha(rgb(255, 140, 40), a * 0.9));
                f.glow.sprite(p3(fx.pos, 0.9), fx.radius * 0.35 * (1.0 - k), right, up, alpha(rgb(255, 245, 210), a));
                for i in 0..20u32 {
                    let d = Vec2::from_angle(i as f32 * 0.314 + fx.pos.x) * fx.radius * grow * (0.5 + hash(i) * 0.8);
                    let h = 0.8 + (hash(i + 7) - 0.2) * k * 2.4 - k * k * 1.2;
                    f.glow.sprite(p3(fx.pos + d, h.max(0.1)), 0.12 * a + 0.03, right, up, alpha(rgb(255, 190, 90), a));
                }
                for i in 0..6u32 {
                    let d = Vec2::from_angle(i as f32 * 1.05 + fx.pos.y) * fx.radius * 0.5 * grow;
                    f.smoke.sprite(p3(fx.pos + d, 0.9 + k * 1.8), 0.5 + k * 0.9, right, up, alpha(rgb(54, 46, 42), 0.5 * a * k.min(0.5) * 2.0));
                }
                lights.add(p3(fx.pos, 1.0), 5.5, rgb(255, 130, 40), a * 2.0);
            }
            FxKind::LevelUp => {
                // Follows the hero: a ring bursting out at the feet, a shaft of gold
                // light that thins as it fades, and motes spiralling up it.
                let at = g.player.pos;
                let rise = (k * 4.0).min(1.0);
                let fade = (1.0 - k).powf(1.5);
                let ring = 0.4 + k.sqrt() * 1.6;
                for i in 0..24u32 {
                    let d = Vec2::from_angle(i as f32 / 24.0 * std::f32::consts::TAU);
                    f.glow.sprite(p3(at + d * ring, 0.15), 0.22, right, up, alpha(rgb(255, 210, 110), fade * 0.8));
                }
                for i in 0..14 {
                    let h = i as f32 * 0.35 * rise;
                    let w = (0.9 - i as f32 * 0.04) * (0.6 + 0.4 * fade);
                    f.glow.sprite(p3(at, 0.3 + h), w, right, up, alpha(rgb(255, 200, 90), fade * 0.6));
                }
                f.glow.sprite(p3(at, 1.0), 1.4 * (1.0 - k * 0.5), right, up, alpha(rgb(255, 240, 200), fade * 0.6));
                for i in 0..20u32 {
                    let t = (k * 1.6 + hash(i + 300)).fract();
                    let a = hash(i + 320) * std::f32::consts::TAU + t * 6.0;
                    let r = 0.55 * (1.0 - t * 0.5);
                    let m = p3(at + Vec2::from_angle(a) * r, 0.2 + t * 4.5);
                    f.glow.sprite(m, 0.1, right, up, alpha(rgb(255, 236, 170), fade * (1.0 - t)));
                }
                lights.add(p3(at, 1.5), 6.0, rgb(255, 200, 110), 2.0 * fade);
            }
            FxKind::Death => {
                let kind = fx.dir.x as u32;
                let seed = (fx.pos.x * 31.0 + fx.pos.y * 17.0) as i32 as u32;
                let fade = ((fx.life - fx.t) / 2.0).clamp(0.0, 1.0);
                let (bone, flesh) = match kind {
                    2 => (rgb(200, 190, 164), rgb(96, 104, 76)),
                    3 => (rgb(196, 182, 170), rgb(92, 62, 62)),
                    _ => (rgb(200, 190, 164), rgb(170, 160, 136)),
                };
                let scale = fx.radius / 0.4;
                // Pieces burst up and settle into a heap.
                let n = if kind >= 2 { 14 } else { 10 };
                for i in 0..n {
                    let h = |k: u32| hash(seed + i * 13 + k);
                    let dir = Vec2::from_angle(h(1) * 6.283);
                    let dist = (0.25 + h(2) * 0.7) * scale;
                    let fly = (fx.t / 0.55).min(1.0);
                    let height = (fly * std::f32::consts::PI).sin() * (0.5 + h(3) * 0.8) * (1.0 - fly * 0.3) + 0.06;
                    let p = fx.pos + dir * dist * (1.0 - (1.0 - fly).powi(2));
                    let rest = p3(p, height * (1.0 - fly) + 0.06);
                    let tilt = vec3(h(4) - 0.5, 0.0, h(5) - 0.5).normalize_or_zero() * (0.1 + h(6) * 0.1) * scale.sqrt();
                    let col = if i % 3 == 0 { flesh } else { bone };
                    let col = Color::new(col.r, col.g, col.b, 1.0);
                    if fade > 0.05 {
                        let sink = Vec3::Y * (1.0 - fade) * -0.15;
                        if i % 4 == 0 {
                            f.solid.blob(rest + sink, Vec3::splat(0.09 * scale), 0.3, seed + i, col, PLAIN);
                        } else {
                            f.solid.limb(rest + sink - tilt, rest + sink + tilt, 0.045 * scale.sqrt(), 0.04 * scale.sqrt(), 4, col, PLAIN);
                        }
                    }
                }
                // The skull (or head) rolls a little way and stays.
                if fade > 0.05 {
                    let roll = (fx.t / 0.7).min(1.0);
                    let d = Vec2::from_angle(hash(seed + 99) * 6.283) * 0.45 * roll;
                    let c = p3(fx.pos + d, 0.12 + (roll * std::f32::consts::PI).sin() * 0.4 - (1.0 - fade) * 0.15);
                    let r = if kind == 2 { 0.16 } else { 0.13 } * scale.sqrt();
                    f.solid.blob(c, Vec3::splat(r), 0.08, seed + 5, if kind == 2 { flesh } else { bone }, PLAIN);
                }
                // Dust or bone powder in the first moment.
                if fx.t < 0.8 {
                    let a = 1.0 - fx.t / 0.8;
                    for i in 0..6u32 {
                        let d = Vec2::from_angle(i as f32 * 1.05 + hash(seed + i)) * 0.5 * scale * (fx.t * 2.0).min(1.0);
                        f.smoke.sprite(p3(fx.pos + d, 0.3 + fx.t * 0.6), (0.4 + fx.t) * scale, right, up, alpha(rgb(140, 128, 110), 0.4 * a));
                    }
                }
                // The eye-light goes out.
                if fx.t < 0.35 && kind != 2 {
                    f.glow.sprite(p3(fx.pos, 1.4 * scale * (1.0 - fx.t * 2.0)), 0.2, right, up, alpha(rgb(255, 90, 40), 1.0 - fx.t / 0.35));
                }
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

    // While the boss lives its arena burns with a ritual circle.
    if g.enemies.iter().any(|e| e.kind == Kind::Boss && e.hp > 0.0) {
        let c = g.level.arena();
        let pulse = 0.75 + 0.25 * (time * 2.0).sin();
        let red = rgb(220, 40, 60);
        for (r, w) in [(8.6, 0.12), (8.2, 0.05), (5.4, 0.08)] {
            f.marks.ring(p3(c, 0.05), r - w, r, alpha(red, 0.55 * pulse));
        }
        // Runes between the rings and a slowly turning star.
        for i in 0..24u32 {
            let ang = i as f32 / 24.0 * std::f32::consts::TAU + time * 0.05;
            let d = Vec2::from_angle(ang);
            let (a, b) = (c + d * 6.2, c + d * 7.5);
            let side = d.perp() * (0.12 + hash(i) * 0.12);
            let q = [p3(a - side, 0.055), p3(a + side, 0.055), p3(b + side * 0.3, 0.055), p3(b - side * 0.3, 0.055)];
            f.marks.quad(q, [Vec2::ZERO; 4], Vec3::Y, alpha(red, 0.4 * pulse), PLAIN);
        }
        for i in 0..5 {
            let ang = |j: i32| Vec2::from_angle(j as f32 * std::f32::consts::TAU * 2.0 / 5.0 - time * 0.08);
            let (a, b) = (c + ang(i) * 5.3, c + ang(i + 1) * 5.3);
            let side = (b - a).perp().normalize() * 0.05;
            let q = [p3(a - side, 0.056), p3(a + side, 0.056), p3(b + side, 0.056), p3(b - side, 0.056)];
            f.marks.quad(q, [Vec2::ZERO; 4], Vec3::Y, alpha(red, 0.45 * pulse), PLAIN);
        }
        for i in 0..18u32 {
            let t = (time * 0.4 + hash(i)).fract();
            let d = Vec2::from_angle(hash(i + 5) * 6.283) * 8.4;
            f.glow.sprite(p3(c + d, t * 2.5), 0.1, right, up, alpha(rgb(255, 90, 90), 1.0 - t));
        }
        lights.add(p3(c, 0.8), 9.0, red, 0.5 * pulse);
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
            // A tall shaft of light, as valuable drops are marked in the genre.
            let pulse = 0.85 + 0.15 * (d.pos.x * 3.0 + d.pos.y).sin();
            for i in 0..36 {
                let t = i as f32 / 36.0;
                let y = 0.2 + t * 8.0;
                f.glow.sprite(p3(d.pos, y), 0.34 * (1.0 - t * 0.6), right, up, alpha(c, 0.32 * (1.0 - t) * pulse));
                f.glow.sprite(p3(d.pos, y), 0.12, right, up, alpha(Color::new(1.0, 1.0, 1.0, 1.0), 0.35 * (1.0 - t)));
            }
            f.marks.ring(p3(d.pos, 0.03), 0.45, 0.6, alpha(c, 0.55 * pulse));
        }
    }
}

/// Drifting dust and embers around the hero.
fn atmosphere(f: &mut Frame, g: &Game, time: f32, right: Vec3, up: Vec3, mist: &[Vec2]) {
    let c = g.player.pos;
    // A tall phone view takes in more of the rim, so the banks are a little thinner there.
    let thick = if crate::touch::portrait() { 0.16 } else { 0.22 };
    for (i, &edge) in mist.iter().enumerate() {
        let i = i as u32;
        // Mist banks sit in fixed places along the edge and drift slowly.
        let p = edge + vec2((time * 0.13 + i as f32).sin(), (time * 0.1 + i as f32 * 2.0).cos()) * 1.2;
        if p.distance(c) < 20.0 {
            f.smoke.sprite(p3(p, 0.6), 2.4 + hash(i) * 1.8, right, up, alpha(rgb(74, 80, 86), thick));
        }
    }
    // Dust kicked up behind the hero's feet while running, more in a dodge roll.
    let speed = g.player.vel.length();
    if speed > 0.5 && !g.dead {
        let back = -g.player.vel / speed;
        let dust = biome(g.area).sand;
        let dust = Color::new((dust.r * 1.6).min(1.0), (dust.g * 1.55).min(1.0), (dust.b * 1.5).min(1.0), 1.0);
        let rolling = g.player.dodge_t > 0.0;
        let n = if rolling { 8 } else { 4 };
        for k in 0..n {
            let t = (g.player.walk * 0.35 + k as f32 / n as f32).fract();
            let side = back.perp() * (hash(k + 70) - 0.5) * 0.5;
            let p = c + back * (0.25 + t * 1.1) + side;
            let a = (1.0 - t) * if rolling { 0.75 } else { 0.5 } * (speed / 5.0).min(1.0);
            f.smoke.sprite(p3(p, 0.12 + t * 0.35), 0.25 + t * 0.55, right, up, alpha(dust, a));
        }
    }
    let wrap = |v: f32| (v.rem_euclid(24.0)) - 12.0;
    let zone = if g.area == crate::sim::TOWN { 0 } else { (g.area - 1) % 8 };
    // The Emberwaste (act 2): sparks drift up off the scorched ground everywhere.
    if g.area != crate::sim::TOWN && ((g.area - 1) / 8) % 2 == 1 {
        for i in 0..50u32 {
            let p = c + vec2(wrap(hash(i + 700) * 24.0 + time * 0.3 - c.x), wrap(hash(i + 800) * 24.0 - time * 0.15 - c.y));
            let t = (time * (0.12 + hash(i + 900) * 0.1) + hash(i + 950)).fract();
            let sway = vec3((time * 1.7 + i as f32).sin() * 0.25, 0.0, (time * 1.3 + i as f32).cos() * 0.2);
            let a = (t * 6.0).min(1.0) * (1.0 - t);
            f.glow.sprite(p3(p, 0.1 + t * 5.0) + sway, 0.1 + hash(i + 990) * 0.07, right, up, alpha(rgb(255, 150, 50), (a * 1.6).min(1.0)));
        }
    }
    match zone {
        // Ashen Hollow: grey flakes drifting down.
        1 => {
            for i in 0..90u32 {
                let p = c + vec2(wrap(hash(i) * 24.0 + time * 0.25 - c.x), wrap(hash(i + 100) * 24.0 + time * 0.1 - c.y));
                let h = 6.0 - (hash(i + 200) * 6.0 + time * (0.35 + hash(i + 300) * 0.25)).rem_euclid(6.0);
                let sway = vec3((time * 1.3 + i as f32).sin() * 0.15, 0.0, 0.0);
                f.smoke.sprite(p3(p, h) + sway, 0.1 + hash(i + 7) * 0.08, right, up, alpha(rgb(205, 200, 194), 0.9));
            }
        }
        // Drowned Steps: slanted rain and rings where it lands.
        6 => {
            for i in 0..140u32 {
                let p = c + vec2(wrap(hash(i) * 24.0 + time * 1.4 - c.x), wrap(hash(i + 100) * 24.0 + time * 0.6 - c.y));
                let h = 7.0 - (hash(i + 200) * 7.0 + time * 9.0).rem_euclid(7.0);
                let top = p3(p, h);
                f.solid.limb(top, top + vec3(-0.1, -0.5, -0.04), 0.009, 0.009, 3, rgb(120, 150, 180), GLOW);
            }
            for i in 0..24u32 {
                let t = (time * 1.6 + hash(i + 50)).fract();
                let p = c + vec2(wrap(hash(i + 900) * 24.0 + (time * 1.6 + hash(i + 50)).floor() * 7.3 - c.x), wrap(hash(i + 950) * 24.0 + (time * 1.6 + hash(i + 50)).floor() * 3.1 - c.y));
                f.marks.ring(p3(p, 0.05), 0.05 + t * 0.35, 0.08 + t * 0.38, alpha(rgb(170, 200, 220), 0.5 * (1.0 - t)));
            }
        }
        // Saltmarsh and the woods: dead leaves tumbling in the wind.
        2 | 5 => {
            let n = if zone == 5 { 70 } else { 30 };
            for i in 0..n {
                let p = c + vec2(wrap(hash(i) * 24.0 + time * 0.9 - c.x), wrap(hash(i + 100) * 24.0 + time * 0.3 - c.y));
                let h = 5.0 - (hash(i + 200) * 5.0 + time * (0.5 + hash(i + 300) * 0.3)).rem_euclid(5.0);
                let spin = time * (2.0 + hash(i + 400) * 3.0) + i as f32;
                let a = vec3(spin.cos(), (spin * 0.7).sin(), spin.sin()) * 0.13;
                let b = vec3(-spin.sin(), 0.3, spin.cos()) * 0.09;
                let o = p3(p, h) + vec3((time * 2.0 + i as f32).sin() * 0.2, 0.0, 0.0);
                let col = [rgb(130, 90, 40), rgb(110, 70, 34), rgb(96, 104, 46), rgb(150, 110, 50)][i as usize % 4];
                f.solid.tri(o - a, o + b, o + a, o - Vec3::Y, col, PLAIN);
                f.solid.tri(o - a, o + a, o - b, o + Vec3::Y, col, PLAIN);
            }
        }
        _ => {}
    }
    for i in 0..60u32 {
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
        lights.add(p3(g.player.pos, 2.4), 6.5, rgb(255, 176, 108), 0.75);
        // Walking is whatever advanced the walk cycle since the last frame.
        let moving = (g.player.walk - self.walk).abs() > 0.0001;
        self.walk = g.player.walk;
        characters(&mut frame, g, time, moving);
        for remote in crate::online::players(g.area) {
            models::hero(&mut frame.solid, &Pose {
                at: p3(remote.pos, 0.0), dir: remote.facing, scale: 1.0,
                walk: remote.walk * 2.2, moving: remote.moving,
                attack: remote.attack, flash: false, hurt: false, chilled: false,
            });
            frame.marks.ring(p3(remote.pos, 0.03), 0.5, 0.56, alpha(rgb(80, 180, 255), 0.8));
        }
        if g.area == crate::sim::TOWN {
            town(&mut frame, &mut lights, g, time, right, up);
        }
        ways(&mut frame, &mut lights, g, time, right, up);
        telegraphs(&mut frame, g);
        effects(&mut frame, &mut lights, g, time, right, up);
        let mist = self.terrain.as_ref().map(|t| t.mist.clone()).unwrap_or_default();
        atmosphere(&mut frame, g, time, right, up, &mist);
        // The nearest braziers light the path.
        if let Some(t) = &self.terrain {
            let mut fires: Vec<Vec3> = t.fires.iter().copied().filter(|f| vec2(f.x, f.z).distance(g.player.pos) < 24.0).collect();
            fires.sort_by(|a, b| vec2(a.x, a.z).distance(g.player.pos).total_cmp(&vec2(b.x, b.z).distance(g.player.pos)));
            for (n, f) in fires.into_iter().enumerate() {
                let flicker = 0.85 + 0.15 * (time * 9.0 + f.x).sin() * (time * 5.3 + f.z).cos();
                if n < 3 {
                    lights.add(f, 5.0, rgb(255, 130, 50), 1.0 * flicker);
                }
                frame.glow.sprite(f - vec3(0.0, 0.1, 0.0), 0.8 * flicker, right, up, alpha(rgb(255, 120, 40), 0.5));
                // Tongues of flame licking up from the bowl, each on its own cycle.
                let seed = (f.x * 13.0 + f.z * 7.0) as u32;
                for j in 0..6u32 {
                    let t = (time * (1.6 + hash(seed + j) * 0.8) + hash(seed + j + 9)) % 1.0;
                    let o = Vec2::from_angle(hash(seed + j + 3) * 6.28) * 0.12 * (1.0 - t);
                    let at = f + vec3(o.x * 1.5, -0.25 + t * 1.1, o.y * 1.5);
                    let c = if t < 0.35 { rgb(255, 230, 150) } else if t < 0.7 { rgb(255, 150, 50) } else { rgb(220, 70, 30) };
                    frame.glow.sprite(at, 0.5 * (1.0 - t * 0.6), right, up, alpha(c, 0.95 * (1.0 - t)));
                }
                // Sparks drifting up and away.
                for j in 0..3u32 {
                    let t = (time * 0.6 + hash(seed + 20 + j)) % 1.0;
                    let o = Vec2::from_angle(hash(seed + 30 + j) * 6.28 + t * 2.0) * t * 0.4;
                    frame.glow.sprite(f + vec3(o.x, t * 1.8, o.y), 0.06, right, up, alpha(rgb(255, 190, 90), 1.0 - t));
                }
                if n >= 3 {
                    continue;
                }
                frame.smoke.sprite(f + vec3(0.0, 0.8 + (time * 0.7 + f.x).sin() * 0.2, 0.0), 0.7, right, up, alpha(rgb(40, 34, 32), 0.35));
            }
        }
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

/// Stone arch over a way between areas, facing along `d`.
fn arch(b: &mut Builder, c: Vec2, d: Vec2, half: f32) {
    let side = d.perp();
    let stone = rgb(118, 112, 102);
    let dark = rgb(84, 78, 70);
    for s in [-1.0f32, 1.0] {
        let foot = c + side * s * (half + 0.4);
        b.limb(p3(foot, 0.0), p3(foot, 0.35), 0.55, 0.5, 4, dark, ROCK);
        b.limb(p3(foot, 0.35), p3(foot, 3.1), 0.36, 0.32, 6, stone, ROCK);
    }
    let (l, r) = (c + side * (half + 0.4), c - side * (half + 0.4));
    b.limb(p3(l, 3.25), p3(r, 3.25), 0.34, 0.34, 4, stone, ROCK);
    b.limb(p3(c, 3.55), p3(c, 3.95), 0.32, 0.12, 4, dark, ROCK);
}

/// The ways in and out of an area, and the boss's gate with its portcullis.
fn ways(f: &mut Frame, lights: &mut Lights, g: &Game, time: f32, right: Vec3, up: Vec3) {
    let level = &g.level;
    let total = level.length();
    let mut list = vec![(level.at(total - 2.6), true)];
    if level.entrance().is_some() {
        list.push((level.at(2.4), false));
    }
    for ((c, w, d), out) in list {
        if c.distance(g.player.pos) > 24.0 {
            continue;
        }
        arch(&mut f.solid, c, d, w);
        // A pale glow on the ground marks the way through.
        let pulse = 0.75 + 0.25 * (time * 2.0).sin();
        let tip = c + d * if out { 1.2 } else { -1.2 };
        f.marks.ring(p3(tip, 0.03), 0.6 * pulse, 1.0 * pulse, alpha(rgb(255, 214, 140), 0.35));
        f.glow.sprite(p3(tip, 1.4), 1.6, right, up, alpha(rgb(255, 200, 130), 0.18 * pulse));
        lights.add(p3(c, 2.6), 4.5, rgb(255, 190, 120), 0.5);
    }
    let (neck, d) = level.gate();
    if level.entrance().is_some() && neck.distance(g.player.pos) < 24.0 && crate::sim::has_boss(g.area) {
        let w = 2.6;
        arch(&mut f.solid, neck, d, w);
        if g.gate.is_some() {
            // Iron bars dropped across the neck.
            let side = d.perp();
            let iron = rgb(46, 42, 40);
            for i in 0..9 {
                let p = neck + side * (-w - 0.1 + i as f32 * (2.0 * w + 0.2) / 8.0);
                f.solid.limb(p3(p, 0.0), p3(p, 3.1), 0.06, 0.06, 4, iron, PLAIN);
            }
            for y in [0.8f32, 2.0, 3.0] {
                f.solid.limb(p3(neck + side * (w + 0.2), y), p3(neck - side * (w + 0.2), y), 0.07, 0.07, 4, iron, PLAIN);
            }
            // Warding embers on the bars.
            let flick = 0.6 + 0.4 * (time * 6.0).sin();
            f.glow.sprite(p3(neck, 1.6), 1.0 * flick, right, up, alpha(rgb(255, 80, 40), 0.25));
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
    let pose = |at: Vec3, attack: f32| crate::models::Pose {
        at,
        dir: (vec2(18.0, 19.0) - vec2(at.x, at.z)).normalize_or_zero(),
        scale: 1.0,
        walk: 0.0,
        moving: 0.0,
        attack,
        flash: false,
        hurt: false,
        chilled: false,
    };
    crate::models::villager(b, false, &pose(v, 0.0));
    let t = v + vec3(-0.4, 0.0, 1.0);
    b.limb(t + vec3(-0.9, 0.7, 0.0), t + vec3(0.9, 0.7, 0.0), 0.32, 0.32, 4, rgb(96, 70, 48), PLAIN);
    for (i, col) in [rgb(200, 60, 50), rgb(60, 110, 200), rgb(220, 190, 90)].into_iter().enumerate() {
        b.limb(t + vec3(-0.5 + i as f32 * 0.5, 1.0, 0.0), t + vec3(-0.5 + i as f32 * 0.5, 1.3, 0.0), 0.09, 0.06, 6, col, PLAIN);
    }
    // Weaponsmith: a broad figure at an anvil beside a glowing forge.
    let m = p3(SMITH_POS, 0.0);
    let strike = ((time * 2.2).sin() * 0.5 + 0.5).powf(3.0);
    let mut sp = pose(m, strike);
    sp.dir = vec2(0.9, 0.6).normalize();
    crate::models::villager(b, true, &sp);
    let anvil = m + vec3(0.9, 0.0, 0.6);
    b.limb(anvil, anvil + vec3(0.0, 0.55, 0.0), 0.16, 0.2, 4, rgb(60, 60, 66), PLAIN);
    b.limb(anvil + vec3(-0.35, 0.62, 0.0), anvil + vec3(0.35, 0.62, 0.0), 0.14, 0.09, 4, rgb(80, 80, 88), PLAIN);
    let forge = m + vec3(-1.1, 0.0, 0.4);
    b.limb(forge, forge + vec3(0.0, 0.7, 0.0), 0.45, 0.4, 6, rgb(96, 90, 84), ROCK);
    let glow = 0.8 + 0.2 * (time * 6.0).sin();
    f.glow.sprite(forge + vec3(0.0, 0.8, 0.0), 0.7 * glow, right, up, alpha(rgb(255, 120, 40), 0.7));
    lights.add(forge + vec3(0.0, 1.0, 0.0), 4.0, rgb(255, 120, 50), 0.9 * glow);
    let b = &mut f.solid;
    let centre = vec2(18.0, 18.0);
    for s_ in [-1.0f32, 1.0] {
        let q = p3(centre + vec2(17.4, -1.8 + s_ * 4.1), 0.0);
        b.limb(q, q + Vec3::Y * 3.6, 0.07, 0.06, 4, rgb(70, 50, 36), PLAIN);
        b.limb(q + Vec3::Y * 3.5 - Vec3::Z * 0.0, q + Vec3::Y * 3.5 + vec3(-0.9, 0.0, 0.0), 0.04, 0.04, 3, rgb(70, 50, 36), PLAIN);
        let wave = (time * 2.0 + s_).sin() * 0.1;
        let top = [q + vec3(-0.1, 3.45, 0.0), q + vec3(-0.85, 3.45, 0.0), q + vec3(-0.85 + wave, 1.9, 0.1), q + vec3(-0.1, 2.1, 0.0)];
        b.quad(top, [Vec2::ZERO; 4], Vec3::Z, rgb(130, 30, 24), PLAIN);
        b.tri(q + vec3(-0.85, 2.0, 0.05), q + vec3(-0.1, 2.15, 0.05), q + vec3(-0.45 + wave, 1.6, 0.1), q, rgb(130, 30, 24), PLAIN);
        b.blob(q + vec3(-0.47, 2.8, 0.06), Vec3::splat(0.14), 0.0, 3, rgb(220, 170, 70), PLAIN);
        f.glow.sprite(q + Vec3::Y * 3.8, 0.5, right, up, alpha(rgb(255, 140, 50), 0.8));
        lights.add(q + Vec3::Y * 3.8, 5.0, rgb(255, 140, 60), 0.8);
    }
    let b = &mut f.solid;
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
    f.solid.blob(fire + vec3(0.0, 0.12, 0.0), vec3(0.2, 0.12 * flick, 0.2), 0.3, 1, rgb(255, 120, 40), GLOW);
    f.glow.sprite(fire + vec3(0.0, 0.5, 0.0), 1.6 * flick, right, up, alpha(rgb(255, 110, 36), 0.4));
    for i in 0..24u32 {
        let t = (time * (0.9 + hash(i) * 0.6) + hash(i + 50)).fract();
        let d = Vec2::from_angle(i as f32 * 2.4 + time) * 0.28 * (1.0 - t);
        // Fewer stacked layers near the base keep the core from burning out to white.
        let c = if t < 0.25 { rgb(255, 200, 110) } else if t < 0.6 { rgb(255, 120, 36) } else { rgb(200, 56, 20) };
        f.glow.sprite(fire + vec3(d.x * 1.3, 0.2 + t * 1.7, d.y * 1.3), 0.4 * (1.0 - t) + 0.08, right, up, alpha(c, 0.55 * (1.0 - t)));
    }
    for i in 0..8u32 {
        let t = (time * 0.4 + hash(i + 90)).fract();
        f.smoke.sprite(fire + vec3((time * 0.5 + i as f32).sin() * 0.3, 1.6 + t * 2.5, 0.0), 0.6 + t * 1.2, right, up, alpha(rgb(90, 80, 72), 0.3 * (1.0 - t)));
    }
    lights.add(fire + vec3(0.0, 1.0, 0.0), 7.0, rgb(255, 150, 70), 1.1 * flick);
    // Waypoint: a raised stone dais, six carved pillars with glowing crystals,
    // a rune circle on the floor and a slow vortex of motes rising from the seal.
    let w = p3(WAYPOINT_POS, 0.0);
    let blue = rgb(110, 200, 255);
    let pulse = 0.5 + 0.5 * (time * 2.0).sin();
    f.solid.limb(w, w + vec3(0.0, 0.08, 0.0), 1.75, 1.6, 12, rgb(96, 92, 88), ROCK);
    f.solid.limb(w + vec3(0.0, 0.06, 0.0), w + vec3(0.0, 0.12, 0.0), 1.1, 1.05, 12, rgb(70, 68, 72), ROCK);
    for i in 0..6 {
        let a = i as f32 / 6.0 * std::f32::consts::TAU + 0.26;
        let q = w + vec3(a.cos() * 1.45, 0.12, a.sin() * 1.45);
        f.solid.limb(q, q + vec3(0.0, 0.18, 0.0), 0.24, 0.22, 6, rgb(110, 106, 100), ROCK);
        f.solid.limb(q + vec3(0.0, 0.18, 0.0), q + vec3(0.0, 1.15, 0.0), 0.15, 0.11, 6, rgb(150, 146, 140), ROCK);
        f.solid.limb(q + vec3(0.0, 1.15, 0.0), q + vec3(0.0, 1.25, 0.0), 0.17, 0.17, 6, rgb(120, 116, 110), ROCK);
        // A crystal on each pillar, bobbing slightly.
        let top = q + vec3(0.0, 1.5 + (time * 1.7 + i as f32).sin() * 0.05, 0.0);
        f.solid.limb(top - vec3(0.0, 0.18, 0.0), top, 0.0, 0.09, 4, blue, GLOW);
        f.solid.limb(top, top + vec3(0.0, 0.18, 0.0), 0.09, 0.0, 4, blue, GLOW);
        f.glow.sprite(top, 0.45, right, up, alpha(blue, 0.35 + 0.2 * pulse));
    }
    let floor = w + vec3(0.0, 0.135, 0.0);
    f.marks.ring(floor, 0.95, 1.05, alpha(blue, 0.7));
    f.marks.ring(floor, 0.55, 0.6, alpha(blue, 0.5 + 0.3 * pulse));
    f.marks.ring(floor, 0.0, 0.5, alpha(rgb(60, 140, 230), 0.25 + 0.2 * pulse));
    // Runes around the circle, turning slowly.
    for i in 0..12 {
        let a = i as f32 / 12.0 * std::f32::consts::TAU + time * 0.15;
        let c = floor + vec3(a.cos() * 0.78, 0.0, a.sin() * 0.78);
        let t = vec3(-a.sin(), 0.0, a.cos()) * 0.07;
        let n = vec3(a.cos(), 0.0, a.sin()) * 0.09;
        f.marks.tri(c - t - n, c + t - n, c + n * (1.0 + (i % 3) as f32 * 0.4), c + vec3(0.0, -1.0, 0.0), alpha(blue, 0.8), GLOW);
    }
    // Rising vortex of motes.
    for i in 0..18 {
        let k = ((time * 0.35 + hash(i as u32 * 7) ) % 1.0 + 1.0) % 1.0;
        let a = hash(i as u32 * 7 + 1) * std::f32::consts::TAU + time * 1.4 + k * 3.0;
        let r = 0.45 * (1.0 - k * 0.6);
        let m = floor + vec3(a.cos() * r, 0.1 + k * 2.2, a.sin() * r);
        let fade = (k * 6.0).min(1.0) * (1.0 - k);
        f.glow.sprite(m, 0.26, right, up, alpha(rgb(170, 225, 255), fade * 1.6));
        f.glow.sprite(m - vec3(0.0, 0.12, 0.0), 0.16, right, up, alpha(rgb(120, 200, 255), fade));
    }
    f.glow.sprite(floor + vec3(0.0, 0.5, 0.0), 1.6, right, up, alpha(blue, 0.18 + 0.1 * pulse));
    lights.add(w + vec3(0.0, 1.0, 0.0), 5.0, blue, 0.9);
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
        let inner = c + d * vec2(w * 0.34, h * 0.32);
        let outer = c + d * vec2(w * 0.78, h * 0.8);
        vertices.push(Vertex::new(inner.x, inner.y, 0.0, 0.0, 0.0, Color::new(0.0, 0.01, 0.02, 0.0)));
        vertices.push(Vertex::new(outer.x, outer.y, 0.0, 0.0, 0.0, Color::new(0.0, 0.01, 0.02, 0.85)));
    }
    for i in 0..rings as u16 {
        let j = (i + 1) % rings as u16;
        indices.extend([i * 2, i * 2 + 1, j * 2 + 1, i * 2, j * 2 + 1, j * 2]);
    }
    draw_mesh(&Mesh { vertices, indices, texture: None });
    // Low life: the edges of the screen throb red, faster as death nears.
    let max = g.player.stats().max_hp.max(1.0);
    let frac = (g.player.hp / max).clamp(0.0, 1.0);
    if frac < 0.35 && !g.dead {
        let danger = 1.0 - frac / 0.35;
        let t = get_time() as f32;
        let beat = (t * (4.0 + danger * 4.0)).sin() * 0.5 + 0.5;
        let a = (0.45 + 0.4 * danger) * (0.5 + 0.5 * beat);
        let mut vertices = vec![];
        let mut indices: Vec<u16> = vec![];
        for i in 0..rings {
            let ang = i as f32 / rings as f32 * std::f32::consts::TAU;
            let d = vec2(ang.cos(), ang.sin());
            let inner = c + d * vec2(w * 0.34, h * 0.3);
            let outer = c + d * vec2(w * 0.72, h * 0.74);
            vertices.push(Vertex::new(inner.x, inner.y, 0.0, 0.0, 0.0, Color::new(0.5, 0.0, 0.0, 0.0)));
            vertices.push(Vertex::new(outer.x, outer.y, 0.0, 0.0, 0.0, Color::new(0.75, 0.05, 0.02, a)));
        }
        for i in 0..rings as u16 {
            let j = (i + 1) % rings as u16;
            indices.extend([i * 2, i * 2 + 1, j * 2 + 1, i * 2, j * 2 + 1, j * 2]);
        }
        draw_mesh(&Mesh { vertices, indices, texture: None });
    }
    // Cold air toward the top of the screen.
    let (top, bottom) = (Color::new(0.04, 0.08, 0.12, 0.22), Color::new(0.04, 0.08, 0.12, 0.0));
    let v = |x: f32, y: f32, c: Color| Vertex::new(x, y, 0.0, 0.0, 0.0, c);
    draw_mesh(&Mesh {
        vertices: vec![v(0.0, 0.0, top), v(w, 0.0, top), v(w, h * 0.3, bottom), v(0.0, h * 0.3, bottom)],
        indices: vec![0, 1, 2, 0, 2, 3],
        texture: None,
    });
}

/// Flat text and bars drawn over the 3D scene.
fn overlay(v: &View, g: &Game) {
    if g.dead {
        return;
    }
    // Names over the ways in and out, as area transitions are labelled in the genre.
    let total = g.level.length();
    let mut ways = vec![(g.level.at(total - 2.6).0, if g.area == crate::sim::TOWN { 1 } else { g.area + 1 })];
    if g.level.entrance().is_some() {
        ways.push((g.level.at(2.4).0, g.area - 1));
    }
    for (p, to) in ways {
        if p.distance(g.player.pos) > 16.0 {
            continue;
        }
        let s = v.screen(p, 4.4);
        let name = crate::hud::area_name(to);
        let size = 17.0 * v.zoom;
        let w = label_width(name, size);
        draw_rectangle(s.x - w / 2.0 - 8.0 * v.zoom, s.y - size, w + 16.0 * v.zoom, size * 1.35, alpha(BLACK, 0.72));
        draw_rectangle_lines(s.x - w / 2.0 - 8.0 * v.zoom, s.y - size, w + 16.0 * v.zoom, size * 1.35, 1.0, alpha(rgb(200, 170, 110), 0.7));
        label(name, s.x - w / 2.0, s.y + size * 0.1, size, rgb(236, 214, 160));
    }
    // The enemy under the cursor gets a plate at the top of the screen, as in the genre.
    let mouse = Vec2::from(mouse_position());
    let hovered = g
        .enemies
        .iter()
        .filter(|e| e.hp > 0.0 && e.kind != Kind::Boss)
        .map(|e| (e, v.screen(e.pos, 0.9).distance(mouse)))
        .filter(|(_, d)| *d < 46.0 * v.zoom)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(e, _)| e.id);
    for e in &g.enemies {
        let height = match e.kind {
            Kind::Boss => 5.4,
            Kind::Brute => 2.5,
            _ => 1.95,
        } * if e.rare.is_some() { 1.25 } else { 1.0 };
        let top = v.screen(e.pos, height);
        let frac = (e.hp / e.max_hp).clamp(0.0, 1.0);
        let rare = e.rare.is_some();
        if (e.hp < e.max_hp || rare) && e.kind != Kind::Boss && e.hp > 0.0 {
            let (w, h) = if rare { (64.0 * v.zoom, 6.0 * v.zoom) } else { (40.0 * v.zoom, 4.5 * v.zoom) };
            let (x, y) = (top.x - w / 2.0, top.y);
            draw_rectangle(x - 1.5, y - 1.5, w + 3.0, h + 3.0, alpha(BLACK, 0.85));
            draw_rectangle(x, y, w * frac, h, rgb(168, 26, 20));
            draw_rectangle(x, y, w * frac, h * 0.4, rgb(226, 70, 52));
            let rim = if rare { rgb(212, 186, 90) } else { rgb(90, 76, 60) };
            draw_rectangle_lines(x - 1.5, y - 1.5, w + 3.0, h + 3.0, 1.2, rim);
        }
        if rare {
            let name = rare_name(e.id);
            let size = 17.0 * v.zoom;
            let tw = label_width(&name, size);
            let x = (top.x - tw / 2.0).clamp(6.0, (screen_width() - tw - 6.0).max(6.0));
            shadowed(&name, x, top.y - 6.0 * v.zoom, size, rgb(250, 226, 96));
        }
        if hovered == Some(e.id) {
            enemy_plate(e, g.enemies.iter().any(|b| b.kind == Kind::Boss && b.hp > 0.0));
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
        let size = size * v.zoom * if t.crit { 1.0 + (1.0 - t.t).powi(6) * 0.4 } else { 1.0 };
        let w = label_width(&t.text, size);
        let a = 1.0 - t.t * t.t;
        label(&t.text, p.x - w / 2.0 + 1.5, p.y + 1.5, size, alpha(BLACK, a * 0.85));
        label(&t.text, p.x - w / 2.0, p.y, size, alpha(c, a));
    }
}

fn shadowed(text: &str, x: f32, y: f32, size: f32, c: Color) {
    label(text, x + 1.5, y + 1.5, size, alpha(BLACK, 0.85));
    label(text, x, y, size, c);
}

fn kind_name(k: Kind) -> &'static str {
    match k {
        Kind::Skeleton => "Restless Bones",
        Kind::Archer => "Hollow Bowman",
        Kind::Brute => "Mire Brute",
        Kind::Boss => "Vashra",
    }
}

/// A rare monster's name, two grim words picked from its id.
fn rare_name(id: u32) -> String {
    const A: [&str; 12] = ["Gloom", "Ash", "Grave", "Blight", "Rot", "Dread", "Cinder", "Hollow", "Murk", "Bone", "Woe", "Pale"];
    const B: [&str; 12] = ["Ripper", "Gnaw", "Maw", "Wail", "Spike", "Mangler", "Shroud", "Howl", "Rend", "Crawler", "Thorn", "Husk"];
    format!("{} {}", A[(hash(id * 7 + 1) * 12.0) as usize % 12], B[(hash(id * 13 + 5) * 12.0) as usize % 12])
}

/// Name, kind and life of the enemy under the cursor, centred at the top.
fn enemy_plate(e: &crate::sim::Enemy, boss: bool) {
    let w = screen_width();
    let k = screen_height() / 720.0;
    let (pw, ph) = (300.0 * k, 16.0 * k);
    let y = if boss { 96.0 * k } else { 22.0 * k };
    let x = w / 2.0 - pw / 2.0;
    let rare = e.rare.is_some();
    let title = if rare { rare_name(e.id) } else { kind_name(e.kind).to_string() };
    let size = 20.0 * k;
    let tc = if rare { rgb(250, 226, 96) } else { rgb(236, 228, 214) };
    draw_rectangle(x - 4.0 * k, y - 4.0 * k, pw + 8.0 * k, ph + 8.0 * k, alpha(BLACK, 0.8));
    let frac = (e.hp / e.max_hp).clamp(0.0, 1.0);
    draw_rectangle(x, y, pw * frac, ph, rgb(140, 20, 16));
    draw_rectangle(x, y, pw * frac, ph * 0.35, rgb(200, 60, 44));
    draw_rectangle_lines(x - 4.0 * k, y - 4.0 * k, pw + 8.0 * k, ph + 8.0 * k, 1.5 * k, rgb(150, 124, 80));
    let tw = label_width(&title, size);
    shadowed(&title, w / 2.0 - tw / 2.0, y + ph * 0.82, size * 0.85, tc);
    let mut sub = kind_name(e.kind).to_string();
    if let Some(m) = e.rare {
        sub = format!("{sub}  ·  {m:?}");
    }
    if rare {
        let ss = 15.0 * k;
        let sw = label_width(&sub, ss);
        shadowed(&sub, w / 2.0 - sw / 2.0, y + ph + 22.0 * k, ss, rgb(170, 160, 200));
    }
}

//! Combat HUD. Coordinates are written on a 2000x1125 sheet (the layout reference)
//! and anchored to the screen edge or centre they belong to.
use crate::render::{label, label_width};
use crate::sim::*;
use crate::ui::{Panel, Ui};
use macroquad::models::{Mesh, Vertex};
use macroquad::prelude::*;

#[derive(Clone, Copy)]
struct Pen {
    o: Vec2,
    k: f32,
}

#[derive(Clone, Copy)]
enum Anchor {
    TopLeft,
    TopCenter,
    BottomLeft,
    BottomCenter,
    BottomRight,
}

/// A phone on its side is short: the HUD grows up to 30% there (capped by width)
/// so globes, flasks and skill keys stay big enough to read and tap.
fn short_boost() -> f32 {
    1.0 + 0.3 * (1.0 - ((screen_height() - 400.0) / 300.0).clamp(0.0, 1.0))
}

fn pen(a: Anchor) -> Pen {
    let (w, h) = (screen_width(), screen_height());
    let k = (h / 1125.0 * short_boost()).min(w / 2000.0);
    let o = match a {
        Anchor::TopLeft => vec2(0.0, 0.0),
        Anchor::TopCenter => vec2(w / 2.0 - 1000.0 * k, 0.0),
        Anchor::BottomLeft => vec2(0.0, h - 1125.0 * k),
        Anchor::BottomCenter => vec2(w / 2.0 - 1000.0 * k, h - 1125.0 * k),
        Anchor::BottomRight => vec2(w - 2000.0 * k, h - 1125.0 * k),
    };
    Pen { o, k }
}

fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::from_rgba(r, g, b, 255)
}
fn mix(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    Color::new(a.r + (b.r - a.r) * t, a.g + (b.g - a.g) * t, a.b + (b.b - a.b) * t, a.a + (b.a - a.a) * t)
}
fn alpha(c: Color, a: f32) -> Color {
    Color::new(c.r, c.g, c.b, a)
}

const BRONZE: Color = Color::new(0.50, 0.40, 0.25, 1.0);
const GOLD: Color = Color::new(0.83, 0.69, 0.45, 1.0);
const PARCHMENT: Color = Color::new(0.86, 0.82, 0.72, 1.0);
const DIM: Color = Color::new(0.62, 0.58, 0.54, 1.0);

fn vert(p: Vec2, c: Color) -> Vertex {
    Vertex::new(p.x, p.y, 0.0, 0.0, 0.0, c)
}

impl Pen {
    fn at(&self, x: f32, y: f32) -> Vec2 {
        self.o + vec2(x, y) * self.k
    }
    fn mouse_in(&self, x: f32, y: f32, w: f32, h: f32) -> bool {
        let p = self.at(x, y);
        Rect::new(p.x, p.y, w * self.k, h * self.k).contains(Vec2::from(mouse_position()))
    }
    fn rect(&self, x: f32, y: f32, w: f32, h: f32, c: Color) {
        let p = self.at(x, y);
        draw_rectangle(p.x, p.y, w * self.k, h * self.k, c);
    }
    /// Vertical gradient.
    fn shade(&self, x: f32, y: f32, w: f32, h: f32, top: Color, bottom: Color) {
        let v = vec![
            vert(self.at(x, y), top),
            vert(self.at(x + w, y), top),
            vert(self.at(x + w, y + h), bottom),
            vert(self.at(x, y + h), bottom),
        ];
        draw_mesh(&Mesh { vertices: v, indices: vec![0, 1, 2, 0, 2, 3], texture: None });
    }
    fn line(&self, a: (f32, f32), b: (f32, f32), w: f32, c: Color) {
        let (a, b) = (self.at(a.0, a.1), self.at(b.0, b.1));
        draw_line(a.x, a.y, b.x, b.y, w * self.k, c);
    }
    fn tri(&self, a: (f32, f32), b: (f32, f32), c: (f32, f32), col: Color) {
        draw_triangle(self.at(a.0, a.1), self.at(b.0, b.1), self.at(c.0, c.1), col);
    }
    fn circle(&self, x: f32, y: f32, r: f32, c: Color) {
        let p = self.at(x, y);
        draw_circle(p.x, p.y, r * self.k, c);
    }
    fn hoop(&self, x: f32, y: f32, r: f32, w: f32, c: Color) {
        let p = self.at(x, y);
        draw_circle_lines(p.x, p.y, r * self.k, w * self.k, c);
    }
    fn text(&self, t: &str, x: f32, y: f32, size: f32, c: Color) {
        let p = self.at(x, y);
        let s = size * self.k;
        label(t, p.x + 1.5 * self.k, p.y + 1.5 * self.k, s, alpha(BLACK, c.a * 0.85));
        label(t, p.x, p.y, s, c);
    }
    fn centered(&self, t: &str, x: f32, y: f32, size: f32, c: Color) {
        self.text(t, x - label_width(t, size * self.k) / self.k / 2.0, y, size, c);
    }
    /// Carved stone plate with a metal rim.
    fn plate(&self, x: f32, y: f32, w: f32, h: f32) {
        self.rect(x - 4.0, y - 4.0, w + 8.0, h + 8.0, rgb(12, 11, 10));
        self.shade(x, y, w, h, rgb(66, 61, 54), rgb(28, 26, 24));
        // Chiselled speckle.
        for i in 0..(w * h / 260.0) as u32 {
            let a = crate::mesh::hash(i * 3 + x as u32);
            let b = crate::mesh::hash(i * 3 + 1 + y as u32);
            let light = i % 2 == 0;
            let c = if light { alpha(rgb(150, 138, 118), 0.16) } else { alpha(BLACK, 0.35) };
            self.rect(x + a * (w - 5.0), y + b * (h - 3.0), 3.0 + a * 3.0, 2.0, c);
        }
        self.bevel(x, y, w, h);
        for (cx, cy) in [(x + 7.0, y + 7.0), (x + w - 7.0, y + 7.0), (x + 7.0, y + h - 7.0), (x + w - 7.0, y + h - 7.0)] {
            self.circle(cx, cy, 3.2, rgb(16, 14, 12));
            self.circle(cx - 0.6, cy - 0.6, 2.2, BRONZE);
        }
    }
    fn bevel(&self, x: f32, y: f32, w: f32, h: f32) {
        let (hi, lo) = (rgb(132, 114, 82), rgb(14, 12, 10));
        self.line((x, y), (x + w, y), 3.0, hi);
        self.line((x, y), (x, y + h), 3.0, hi);
        self.line((x, y + h), (x + w, y + h), 3.0, lo);
        self.line((x + w, y), (x + w, y + h), 3.0, lo);
    }
    /// Recessed square for an icon.
    fn socket(&self, x: f32, y: f32, w: f32, h: f32) {
        self.rect(x - 3.0, y - 3.0, w + 6.0, h + 6.0, BRONZE);
        self.rect(x - 1.5, y - 1.5, w + 3.0, h + 3.0, rgb(10, 9, 8));
        self.shade(x, y, w, h, rgb(22, 20, 19), rgb(40, 36, 32));
    }
    /// Curling ornament made of shrinking strokes.
    fn scroll(&self, x: f32, y: f32, r: f32, dir: f32, c: Color) {
        let mut prev = (x + r * dir, y);
        for i in 1..26 {
            let t = i as f32 / 25.0;
            let a = t * 4.6;
            let rr = r * (1.0 - t * 0.78);
            let next = (x + a.cos() * rr * dir, y + a.sin() * rr);
            self.line(prev, next, 5.0 * (1.0 - t) + 1.5, c);
            prev = next;
        }
    }
}

/// Glass sphere with liquid up to `frac`, lit from the upper left.
fn orb(p: Pen, cx: f32, cy: f32, r: f32, frac: f32, color: Color) {
    const ROWS: usize = 36;
    const COLS: usize = 24;
    let level = 1.0 - 2.0 * frac.clamp(0.0, 1.0);
    let light = vec3(-0.45, -0.6, 0.66).normalize();
    let mut vertices = vec![];
    let mut indices: Vec<u16> = vec![];
    for row in 0..=ROWS {
        let ny = -1.0 + 2.0 * row as f32 / ROWS as f32;
        let half = (1.0 - ny * ny).max(0.0).sqrt();
        for col in 0..=COLS {
            let nx = half * (-1.0 + 2.0 * col as f32 / COLS as f32);
            let n = vec3(nx, ny, (1.0 - nx * nx - ny * ny).max(0.0).sqrt());
            let diff = n.dot(light).max(0.0);
            let spec = diff.powf(28.0);
            let swirl = ((nx * 7.0 + (ny * 5.0).sin() * 2.0 + get_time() as f32 * 0.7).sin() * 0.5 + 0.5) * 0.14;
            let base = if ny >= level {
                mix(BLACK, color, 0.28 + diff * 0.72 + swirl)
            } else {
                mix(rgb(8, 7, 8), rgb(60, 56, 60), diff * 0.7)
            };
            vertices.push(vert(p.at(cx + nx * r, cy + ny * r), mix(base, WHITE, spec * 0.7)));
        }
    }
    for row in 0..ROWS {
        for col in 0..COLS {
            let a = (row * (COLS + 1) + col) as u16;
            let b = a + COLS as u16 + 1;
            indices.extend([a, a + 1, b + 1, a, b + 1, b]);
        }
    }
    draw_mesh(&Mesh { vertices, indices, texture: None });
}

/// Metal collar around a globe, with a segmented arc.
fn collar(p: Pen, cx: f32, cy: f32, r: f32, mirror: f32, segment: Color, filled: f32) {
    p.hoop(cx, cy, r + 8.0, 18.0, rgb(24, 21, 18));
    p.hoop(cx, cy, r + 2.0, 4.0, BRONZE);
    p.hoop(cx, cy, r + 17.0, 4.0, rgb(112, 94, 64));
    const N: usize = 22;
    for i in 0..N {
        // From the bottom, up the inner side, to the top.
        let a = 1.35 - (i as f32 / N as f32) * 3.0;
        let d = vec2(a.cos() * mirror, a.sin());
        let on = (i as f32 + 0.5) / N as f32 <= filled;
        p.line(
            (cx + d.x * (r + 5.0), cy + d.y * (r + 5.0)),
            (cx + d.x * (r + 14.0), cy + d.y * (r + 14.0)),
            8.0,
            if on { segment } else { rgb(46, 40, 34) },
        );
    }
}

/// Weathered figure holding the globe.
fn statue(p: Pen, x: f32, m: f32) {
    let stone = rgb(70, 64, 56);
    let lit = rgb(118, 108, 92);
    let at = |dx: f32, y: f32| (x + dx * m, y);
    // Rock base.
    p.tri(at(-45.0, 1125.0), at(40.0, 1125.0), at(-30.0, 1030.0), rgb(30, 28, 25));
    p.tri(at(-45.0, 1125.0), at(-30.0, 1030.0), at(-55.0, 1050.0), rgb(48, 44, 39));
    // Body, head, raised arm.
    p.line(at(-8.0, 1060.0), at(8.0, 990.0), 26.0, stone);
    p.line(at(-14.0, 1058.0), at(2.0, 988.0), 7.0, lit);
    p.line(at(8.0, 990.0), at(4.0, 945.0), 30.0, stone);
    p.circle(x + 8.0 * m, 925.0, 15.0, stone);
    p.circle(x + 5.0 * m, 920.0, 8.0, lit);
    p.line(at(12.0, 955.0), at(48.0, 928.0), 11.0, stone);
    p.line(at(48.0, 928.0), at(66.0, 944.0), 8.0, lit);
    p.line(at(-8.0, 952.0), at(-28.0, 995.0), 11.0, stone);
    p.line(at(-8.0, 1060.0), at(-26.0, 1112.0), 14.0, stone);
    p.line(at(2.0, 1062.0), at(22.0, 1118.0), 14.0, stone);
    p.scroll(x - 26.0 * m, 950.0, 20.0, m, rgb(88, 76, 56));
    p.scroll(x + 22.0 * m, 1085.0, 26.0, -m, rgb(104, 88, 60));
}

fn glow(p: Pen, x: f32, y: f32, r: f32, c: Color) {
    for i in (1..=7).rev() {
        p.circle(x, y, r * i as f32 / 7.0, alpha(c, 0.09));
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Icon {
    Skill(usize),
    Dodge,
    Passives,
    Gems,
    Rage,
    Chill,
}

fn icon(p: Pen, kind: Icon, x: f32, y: f32, w: f32) {
    let (cx, cy, k) = (x + w / 2.0, y + w / 2.0, w / 52.0);
    let (back, hot) = match kind {
        Icon::Skill(STRIKE) => (rgb(74, 50, 26), rgb(255, 214, 150)),
        Icon::Skill(FIREBALL) => (rgb(96, 36, 10), rgb(255, 140, 40)),
        Icon::Skill(NOVA) => (rgb(18, 40, 110), rgb(120, 210, 255)),
        Icon::Skill(_) => (rgb(24, 72, 24), rgb(140, 250, 110)),
        Icon::Dodge => (rgb(56, 48, 40), rgb(230, 220, 190)),
        Icon::Passives => (rgb(60, 24, 90), rgb(206, 130, 255)),
        Icon::Gems => (rgb(12, 52, 74), rgb(90, 220, 230)),
        Icon::Rage => (rgb(90, 16, 12), rgb(255, 110, 80)),
        Icon::Chill => (rgb(18, 50, 90), rgb(170, 230, 255)),
    };
    p.shade(x, y, w, w, mix(back, BLACK, 0.45), back);
    glow(p, cx, cy, w * 0.46, hot);
    let l = |a: (f32, f32), b: (f32, f32), t: f32, c: Color| {
        p.line((cx + a.0 * k, cy + a.1 * k), (cx + b.0 * k, cy + b.1 * k), t * k, c)
    };
    let white = rgb(255, 248, 230);
    match kind {
        Icon::Skill(STRIKE) => {
            for i in 0..12 {
                let a = -2.6 + i as f32 * 0.17;
                let b = a + 0.19;
                l((a.cos() * 18.0, a.sin() * 18.0 + 6.0), (b.cos() * 18.0, b.sin() * 18.0 + 6.0), 1.0 + i as f32 * 0.45, hot);
            }
            l((-14.0, 16.0), (14.0, -14.0), 4.0, white);
            l((-16.0, 8.0), (-6.0, 18.0), 3.0, GOLD);
        }
        Icon::Skill(FIREBALL) => {
            for (dx, dy, t) in [(-8.0, 0.0, 5.0), (0.0, 8.0, 5.0), (-4.0, 4.0, 8.0)] {
                l((-18.0 + dx * 0.3, 18.0 + dy * 0.3), (4.0 + dx, -4.0 + dy), t, alpha(hot, 0.8));
            }
            p.circle(cx + 5.0 * k, cy - 5.0 * k, 11.0 * k, hot);
            p.circle(cx + 7.0 * k, cy - 7.0 * k, 5.5 * k, white);
        }
        Icon::Skill(NOVA) | Icon::Chill => {
            for i in 0..6 {
                let d = Vec2::from_angle(i as f32 * 1.047) * 19.0;
                l((0.0, 0.0), (d.x, d.y), 2.5, hot);
                let m = d * 0.6;
                let s = d.perp() * 0.22;
                l((m.x, m.y), (m.x + s.x + d.x * 0.15, m.y + s.y + d.y * 0.15), 2.0, white);
                l((m.x, m.y), (m.x - s.x + d.x * 0.15, m.y - s.y + d.y * 0.15), 2.0, white);
            }
            p.circle(cx, cy, 4.5 * k, white);
        }
        Icon::Skill(_) => {
            l((-16.0, -14.0), (2.0, -16.0), 3.0, hot);
            l((2.0, -16.0), (12.0, -4.0), 5.0, hot);
            l((12.0, -4.0), (13.0, 12.0), 8.0, white);
            for dx in [-18.0, -9.0, 8.0, 17.0] {
                l((3.0 + dx * 0.4, 16.0), (3.0 + dx, 9.0 - dx.abs() * 0.2), 2.5, hot);
            }
        }
        Icon::Dodge => {
            for (dx, dy) in [(-8.0, 5.0), (8.0, -7.0)] {
                p.circle(cx + dx * k, cy + dy * k, 7.0 * k, white);
                p.circle(cx + (dx - 2.0) * k, cy + (dy + 9.0) * k, 4.5 * k, white);
            }
        }
        Icon::Passives => {
            let pts = [(0.0, 0.0), (-14.0, -10.0), (14.0, -10.0), (-10.0, 14.0), (12.0, 13.0), (0.0, -18.0)];
            for q in &pts[1..] {
                l((0.0, 0.0), *q, 2.0, hot);
            }
            for q in pts {
                p.circle(cx + q.0 * k, cy + q.1 * k, 4.0 * k, white);
            }
        }
        Icon::Gems => {
            p.tri((cx, cy - 18.0 * k), (cx - 14.0 * k, cy), (cx + 14.0 * k, cy), white);
            p.tri((cx, cy + 18.0 * k), (cx - 14.0 * k, cy), (cx + 14.0 * k, cy), hot);
        }
        Icon::Rage => {
            for i in 0..9 {
                let d = Vec2::from_angle(i as f32 * 0.698 + 0.2) * 20.0;
                l((d.x * 0.25, d.y * 0.25), (d.x, d.y), 3.0, hot);
            }
            p.circle(cx, cy, 6.0 * k, white);
        }
    }
}

/// Used by the gem window, which lays itself out in UI units.
pub fn skill_icon(ui: &Ui, i: usize, r: Rect) {
    let p = Pen { o: Vec2::ZERO, k: ui.s };
    p.socket(r.x, r.y, r.w, r.h);
    icon(p, Icon::Skill(i), r.x, r.y, r.w);
}

fn cooldown(p: Pen, x: f32, y: f32, w: f32, left: f32, total: f32) {
    if left > 0.0 {
        let f = (left / total).min(1.0);
        p.rect(x, y, w, w * f, alpha(BLACK, 0.72));
        p.line((x, y + w * f), (x + w, y + w * f), 2.0, alpha(GOLD, 0.8));
        if left >= 0.3 {
            let t = if left < 10.0 { format!("{:.1}", left) } else { format!("{:.0}", left) };
            p.centered(&t, x + w / 2.0 + 1.0, y + w / 2.0 + 8.0, 20.0, BLACK);
            p.centered(&t, x + w / 2.0, y + w / 2.0 + 7.0, 20.0, WHITE);
        }
    }
}

fn keycap(p: Pen, x: f32, y: f32, key: &str) {
    // Touch play has no keys to name.
    if crate::touch::enabled() {
        return;
    }
    p.rect(x - 13.0, y - 9.0, 26.0, 19.0, rgb(14, 12, 11));
    p.bevel(x - 13.0, y - 9.0, 26.0, 19.0);
    if key == "1" {
        // The small-caps face draws 1 like I.
        let c = p.at(x, y);
        crate::ui::one(1.0, c, 7.0 * p.k, PARCHMENT);
    } else {
        p.centered(key, x, y + 7.0, 19.0, PARCHMENT);
    }
}

/// Little mouse with one button highlighted (0 left, 1 middle, 2 right).
fn mousecap(p: Pen, x: f32, y: f32, button: usize) {
    if crate::touch::enabled() {
        return;
    }
    // A rounded mouse: dark outline, pale body, the used button lit in gold.
    let (w, top, h) = (16.0, y - 10.0, 21.0);
    p.circle(x, top + 7.0, w / 2.0 + 1.5, rgb(14, 12, 11));
    p.circle(x, top + h - 7.0, w / 2.0 + 1.5, rgb(14, 12, 11));
    p.rect(x - w / 2.0 - 1.5, top + 7.0, w + 3.0, h - 14.0, rgb(14, 12, 11));
    let body = rgb(170, 160, 140);
    p.circle(x, top + 7.0, w / 2.0, body);
    p.circle(x, top + h - 7.0, w / 2.0, body);
    p.rect(x - w / 2.0, top + 7.0, w, h - 14.0, body);
    let lit = rgb(250, 196, 80);
    match button {
        0 => p.rect(x - w / 2.0 + 1.0, top + 2.0, w / 2.0 - 1.5, 8.0, lit),
        2 => p.rect(x + 0.5, top + 2.0, w / 2.0 - 1.5, 8.0, lit),
        _ => p.rect(x - 1.5, top + 2.0, 3.0, 7.0, lit),
    }
    p.line((x, top + 1.0), (x, top + 10.0), 1.0, rgb(60, 54, 46));
    p.line((x - w / 2.0, top + 10.0), (x + w / 2.0, top + 10.0), 1.0, rgb(60, 54, 46));
}

fn flask(p: Pen, x: f32, kind: usize, charges: f32, active: bool, key: &str) {
    let fill = (charges / 3.0).clamp(0.0, 1.0);
    let liquid = if kind == 0 { rgb(214, 36, 26) } else { rgb(40, 92, 224) };
    // Niche, then a round-bellied bottle: glass, liquid to its level, neck, cork.
    p.socket(x - 4.0, 998.0, 50.0, 108.0);
    let (cx, cy, r) = (x + 21.0, 1070.0, 19.0);
    let (neck_top, neck_w) = (1030.0, 12.0);
    let glass = rgb(30, 28, 30);
    p.circle(cx, cy, r + 2.5, rgb(90, 84, 76));
    p.circle(cx, cy, r, glass);
    p.rect(cx - neck_w / 2.0 - 2.0, neck_top, neck_w + 4.0, cy - r - neck_top + 6.0, rgb(90, 84, 76));
    p.rect(cx - neck_w / 2.0, neck_top, neck_w, cy - r - neck_top + 8.0, glass);
    // Liquid: horizontal slices of the belly and neck up to the fill height.
    let bottom = cy + r;
    let top = neck_top + 2.0;
    let level = bottom - (bottom - top) * fill;
    let mut y = bottom - 1.0;
    while y > level {
        let dy = y - cy;
        let half = if dy.abs() < r { (r * r - dy * dy).sqrt() } else { 0.0 };
        let half = if y < cy - r * 0.6 { half.max(neck_w / 2.0).min(if y < cy - r + 4.0 { neck_w / 2.0 } else { r }) } else { half };
        let t = (bottom - y) / (bottom - top);
        let c = mix(mix(liquid, BLACK, 0.45), mix(liquid, WHITE, 0.2), t);
        p.rect(cx - half + 1.0, y - 2.0, (half - 1.0) * 2.0, 2.2, c);
        y -= 2.0;
    }
    if fill > 0.02 {
        let dy = level - cy;
        let half = if dy.abs() < r && level > cy - r + 4.0 { (r * r - dy * dy).sqrt() } else { neck_w / 2.0 };
        p.line((cx - half + 2.0, level), (cx + half - 2.0, level), 1.5, alpha(mix(liquid, WHITE, 0.6), 0.9));
    }
    // Glass shine, a rim at the lip and the cork.
    p.circle(cx - r * 0.4, cy - r * 0.35, r * 0.28, alpha(WHITE, 0.22));
    p.rect(cx - r * 0.62, cy - r * 0.1, 3.0, r * 0.7, alpha(WHITE, 0.14));
    p.rect(cx - neck_w / 2.0 - 3.0, neck_top - 2.0, neck_w + 6.0, 5.0, BRONZE);
    p.shade(cx - neck_w / 2.0 + 1.0, neck_top - 16.0, neck_w - 2.0, 15.0, rgb(150, 112, 70), rgb(96, 68, 40));
    p.circle(cx, neck_top - 16.0, neck_w / 2.0 - 1.0, rgb(160, 122, 80));
    if active {
        p.bevel(x - 4.0, 998.0, 50.0, 108.0);
        glow(p, x + 21.0, 1070.0, 34.0, liquid);
    }
    keycap(p, x + 21.0, 1108.0, key);
}

struct Slot {
    x: f32,
    y: f32,
    skill: Option<usize>,
}

const SLOT: f32 = 44.0;

/// True when the pointer is over a HUD block, so the click is not a move order.
/// Height of the MAP and pause buttons: taller under a finger.
fn top_button_h() -> f32 {
    if crate::touch::enabled() { 64.0 } else { 40.0 }
}

pub fn over_hud() -> bool {
    if crate::touch::covers(Vec2::from(mouse_position())) {
        return true;
    }
    if crate::touch::portrait() {
        return false;
    }
    pen(Anchor::BottomLeft).mouse_in(0.0, 900.0, 520.0, 225.0)
        || pen(Anchor::BottomRight).mouse_in(1480.0, 905.0, 520.0, 220.0)
        || pen(Anchor::TopLeft).mouse_in(0.0, 0.0, 190.0, 100.0 + top_button_h())
}

thread_local! {
    static PAUSE_TAP: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Whether the touch pause button was tapped this frame.
pub fn take_pause() -> bool {
    PAUSE_TAP.with(|c| c.replace(false))
}

/// Draws the HUD and returns a window the player asked for by clicking it,
/// plus a flag when the map button was clicked.
pub fn draw(ui: &Ui, g: &Game, map: bool) -> (Option<Panel>, bool) {
    let pl = &g.player;
    let st = pl.stats();
    let mut open = None;
    let mut map_click = false;
    let mut tip: Option<(String, Vec<String>)> = None;

    // Top left: things waiting for the player.
    let tl = pen(Anchor::TopLeft);
    let notices = [
        (Icon::Passives, 14.0, pl.points as usize, Panel::Passives, "Unspent passive points"),
        (Icon::Gems, 117.0, pl.gems.len(), Panel::Gems, "Spare support gems"),
    ];
    for (kind, x, count, panel, name) in notices {
        if count == 0 {
            continue;
        }
        // A breathing halo asks to be clicked; the count sits in a round badge.
        let pulse = 0.5 + (get_time() as f32 * 2.5 + x * 0.1).sin() * 0.5;
        glow(tl, x + 27.0, 39.0, 40.0 + pulse * 8.0, if kind == Icon::Passives { rgb(200, 120, 255) } else { rgb(90, 220, 230) });
        tl.socket(x, 12.0, 54.0, 54.0);
        icon(tl, kind, x, 12.0, 54.0);
        tl.bevel(x, 12.0, 54.0, 54.0);
        let (bx, by) = (x + 52.0, 62.0);
        tl.circle(bx, by, 14.0, BRONZE);
        tl.circle(bx, by, 11.5, if kind == Icon::Passives { rgb(160, 30, 24) } else { rgb(24, 60, 70) });
        tl.centered(&count.to_string(), bx, by + 7.0, 19.0, WHITE);
        if tl.mouse_in(x, 12.0, 68.0, 66.0) {
            tip = Some((name.into(), vec!["Click to open".into()]));
            if ui.left {
                open = Some(panel);
            }
        }
    }

    // Map button under the area tag (top left).
    let bh = top_button_h();
    let map_btn = tl.mouse_in(14.0, 92.0, 66.0, bh);
    tl.socket(14.0, 92.0, 66.0, bh);
    tl.centered("MAP", 47.0, 98.0 + bh / 2.0, 20.0, if map { GOLD } else { DIM });
    if map_btn {
        tip = Some(("Map".into(), vec![if map { "Click to close" } else { "Click to open" }.into()]));
        if ui.left {
            map_click = true;
        }
    }

    // Touch has no Esc key: a pause button beside the map button.
    if crate::touch::enabled() {
        tl.socket(88.0, 92.0, 64.0, bh);
        tl.rect(109.0, 92.0 + bh / 2.0 - 14.0, 7.0, 28.0, DIM);
        tl.rect(124.0, 92.0 + bh / 2.0 - 14.0, 7.0, 28.0, DIM);
        if tl.mouse_in(88.0, 92.0, 64.0, bh) && ui.left {
            PAUSE_TAP.with(|c| c.set(true));
        }
    }

    // Party members on the left: name, level and a life bar, as in an action RPG party frame.
    for (i, m) in crate::online::party().iter().take(5).enumerate() {
        let y = 180.0 + i as f32 * 46.0;
        tl.rect(14.0, y, 170.0, 40.0, alpha(BLACK, 0.6));
        let name = if m.leader { format!("{} *", m.name) } else { m.name.clone() };
        tl.text(&name, 20.0, y + 16.0, 15.0, if m.area == g.area { PARCHMENT } else { DIM });
        tl.text(&format!("{}", m.level), 160.0, y + 16.0, 15.0, GOLD);
        tl.rect(20.0, y + 24.0, 158.0, 9.0, rgb(40, 8, 8));
        tl.rect(20.0, y + 24.0, 158.0 * m.life, 9.0, rgb(190, 30, 24));
    }

    boss_splash(g);
    area_splash(g);
    // Boss bar.
    let tc = pen(Anchor::TopCenter);
    if let Some(b) = g.enemies.iter().find(|e| e.kind == Kind::Boss && !matches!(e.ai, Ai::Idle)) {
        let frac = (b.hp / b.max_hp).clamp(0.0, 1.0);
        tc.rect(600.0, 36.0, 800.0, 50.0, rgb(10, 9, 8));
        tc.shade(620.0, 44.0, 760.0 * frac, 34.0, rgb(122, 24, 30), rgb(64, 10, 16));
        tc.line((620.0, 44.0), (620.0 + 760.0 * frac, 44.0), 2.0, rgb(190, 70, 70));
        for y in [38.0, 84.0] {
            tc.line((598.0, y), (1402.0, y), 5.0, BRONZE);
            tc.line((612.0, y + if y < 50.0 { 5.0 } else { -5.0 }), (1388.0, y + if y < 50.0 { 5.0 } else { -5.0 }), 1.5, rgb(110, 90, 56));
        }
        for (x, m) in [(600.0, 1.0), (1400.0, -1.0)] {
            tc.circle(x, 61.0, 26.0, rgb(18, 15, 12));
            tc.scroll(x, 48.0, 17.0, m, GOLD);
            tc.scroll(x, 74.0, 17.0, m, BRONZE);
        }
        tc.scroll(975.0, 24.0, 18.0, 1.0, BRONZE);
        tc.scroll(1025.0, 24.0, 18.0, -1.0, BRONZE);
        tc.circle(1000.0, 25.0, 10.0, GOLD);
        tc.circle(1000.0, 25.0, 5.0, rgb(50, 36, 18));
        tc.centered(BOSS_NAME, 1000.0, 70.0, 28.0, rgb(232, 176, 108));
        // Life inside the bar at its right end, as current / max.
        let life = format!("{:.0} / {:.0}", b.hp.ceil(), b.max_hp);
        let lw = label_width(&life, 18.0 * tc.k) / tc.k;
        tc.text(&life, 1360.0 - lw + 1.0, 69.0, 18.0, alpha(BLACK, 0.8));
        tc.text(&life, 1360.0 - lw, 68.0, 18.0, rgb(236, 214, 180));
        tc.circle(962.0, 100.0, 9.0, rgb(214, 70, 50));
        tc.text("Naga", 980.0, 108.0, 22.0, PARCHMENT);
        let mut states = vec![];
        if frac < 0.5 {
            states.push(Icon::Rage);
        }
        if b.chill > 0.0 {
            states.push(Icon::Chill);
        }
        let x0 = 1000.0 - states.len() as f32 * 24.0;
        for (i, s) in states.into_iter().enumerate() {
            let x = x0 + i as f32 * 50.0 + 3.0;
            tc.socket(x, 120.0, 40.0, 40.0);
            icon(tc, s, x, 120.0, 40.0);
        }
    }
    if g.message.1 > 0.0 {
        tc.centered(&g.message.0, 1000.0, 205.0, 34.0, Color::new(0.96, 0.86, 0.64, g.message.1.min(1.0)));
    }

    // Experience bar.
    let bc = pen(Anchor::BottomCenter);
    bc.rect(596.0, 1105.0, 808.0, 20.0, rgb(14, 12, 11));
    bc.shade(600.0, 1109.0, 800.0, 12.0, rgb(40, 34, 28), rgb(20, 18, 15));
    let xf = (pl.xp as f32 / pl.xp_needed() as f32).clamp(0.0, 1.0);
    let fw = 800.0 * xf;
    bc.shade(600.0, 1109.0, fw, 12.0, rgb(238, 200, 124), rgb(120, 86, 40));
    bc.rect(600.0, 1110.0, fw, 2.0, alpha(rgb(255, 240, 200), 0.45));
    if xf > 0.0 {
        // A bright leading edge that breathes.
        let pulse = 0.6 + (get_time() as f32 * 3.0).sin() * 0.25;
        bc.rect(600.0 + fw - 3.0, 1109.0, 3.0, 12.0, alpha(rgb(255, 248, 220), pulse));
        glow(bc, 600.0 + fw, 1115.0, 14.0, rgb(255, 210, 120));
    }
    // Tenths marked with fine notches, the half with a stronger one.
    for i in 1..10 {
        let x = 600.0 + i as f32 * 80.0;
        let (w, c) = if i == 5 { (2.5, BRONZE) } else { (1.5, alpha(BRONZE, 0.7)) };
        bc.line((x, 1109.0), (x, 1121.0), w, c);
    }
    for y in [1106.0, 1124.0] {
        bc.line((596.0, y), (1404.0, y), 2.0, BRONZE);
    }
    for x in [596.0, 1404.0] {
        bc.circle(x, 1115.0, 6.0, BRONZE);
        bc.circle(x, 1115.0, 3.0, rgb(40, 30, 20));
    }
    if bc.mouse_in(600.0, 1100.0, 800.0, 25.0) {
        tip = Some((format!("Level {}", pl.level), vec![format!("Experience {} / {}", pl.xp, pl.xp_needed()), format!("Area {}", g.area)]));
    }

    // Bottom left: life, flasks, menu buttons, charges.
    let bl = pen(Anchor::BottomLeft);
    bl.plate(236.0, 975.0, 280.0, 146.0);
    for i in 0..2 {
        flask(bl, 252.0 + i as f32 * 54.0, i, pl.flasks[i], pl.flask_active[i] > 0.0, if i == 0 { "1" } else { "2" });
    }
    bl.plate(366.0, 990.0, 136.0, 52.0);
    for (i, panel) in [Panel::Inventory, Panel::Gems].into_iter().enumerate() {
        let x = 380.0 + i as f32 * 58.0;
        let over = bl.mouse_in(x, 1000.0, 50.0, 32.0);
        bl.socket(x, 1000.0, 50.0, 32.0);
        let c = if over { WHITE } else { PARCHMENT };
        if i == 0 {
            for dy in [8.0, 16.0, 24.0] {
                bl.line((x + 14.0, 1000.0 + dy), (x + 36.0, 1000.0 + dy), 4.0, c);
            }
        } else {
            for (dx, dy) in [(18.0, 20.0), (30.0, 14.0)] {
                bl.hoop(x + dx, 1000.0 + dy, 8.0, 3.0, c);
            }
        }
        if over {
            tip = Some(((if i == 0 { "Inventory (I)" } else { "Skill Gems (G)" }).into(), vec![]));
            if ui.left {
                open = Some(panel);
            }
        }
    }
    let charges = [(Some(Icon::Dodge), pl.dodge_cd), (Some(Icon::Skill(LEAP)), pl.cooldowns[LEAP]), (None, 0.0)];
    for (i, (kind, cd)) in charges.into_iter().enumerate() {
        let x = 366.0 + i as f32 * 49.0;
        bl.socket(x, 1060.0, 42.0, 42.0);
        if let Some(k) = kind {
            icon(bl, k, x, 1060.0, 42.0);
            bl.centered(if cd > 0.0 { "0/1" } else { "1/1" }, x + 27.0, 1104.0, 18.0, WHITE);
        }
    }
    collar(bl, 140.0, 1015.0, 82.0, 1.0, rgb(150, 214, 240), (st.armour / 60.0).min(1.0));
    orb(bl, 140.0, 1015.0, 82.0, pl.hp / st.max_hp, rgb(176, 14, 20));
    statue(bl, 42.0, 1.0);
    p_label(bl, 140.0, &format!("{:.0}/{:.0}", pl.hp.ceil(), st.max_hp), bl.mouse_in(55.0, 930.0, 170.0, 170.0));
    bl.scroll(235.0, 1095.0, 24.0, -1.0, BRONZE);
    bl.scroll(524.0, 1090.0, 26.0, 1.0, rgb(96, 80, 54));

    // Bottom right: mana, skills.
    let br = pen(Anchor::BottomRight);
    br.plate(1488.0, 975.0, 285.0, 146.0);
    let over = br.mouse_in(1512.0, 1002.0, 62.0, 36.0);
    br.socket(1512.0, 1002.0, 62.0, 36.0);
    let c = if over { WHITE } else { PARCHMENT };
    for i in 0..22 {
        let at = |k: i32| {
            let a = k as f32 * 0.5;
            let r = 2.0 + k as f32 * 0.55;
            (1543.0 + a.cos() * r * 1.4, 1020.0 + a.sin() * r)
        };
        br.line(at(i), at(i + 1), 2.5, c);
    }
    if over {
        tip = Some(("Passive Tree (P)".into(), vec![]));
        if ui.left {
            open = Some(Panel::Passives);
        }
    }
    let slots = [
        Slot { x: 1597.0, y: 996.0, skill: Some(STRIKE) },
        Slot { x: 1650.0, y: 996.0, skill: None },
        Slot { x: 1703.0, y: 996.0, skill: Some(FIREBALL) },
        Slot { x: 1493.0, y: 1062.0, skill: Some(NOVA) },
        Slot { x: 1546.0, y: 1062.0, skill: Some(LEAP) },
    ];
    for x in [1599.0, 1652.0, 1705.0] {
        br.socket(x, 1062.0, SLOT, SLOT);
    }
    for (i, s) in slots.iter().enumerate() {
        br.socket(s.x, s.y, SLOT, SLOT);
        icon(br, s.skill.map_or(Icon::Dodge, Icon::Skill), s.x, s.y, SLOT);
        match s.skill {
            Some(k) => {
                cooldown(br, s.x, s.y, SLOT, pl.cooldowns[k], SKILLS[k].cooldown);
                if pl.mana < pl.mana_cost(k) {
                    br.rect(s.x, s.y, SLOT, SLOT, alpha(rgb(20, 30, 120), 0.6));
                }
            }
            None => cooldown(br, s.x, s.y, SLOT, pl.dodge_cd, 0.75),
        }
        if i < 3 {
            mousecap(br, s.x + SLOT / 2.0, 1046.0, i);
        }
        if br.mouse_in(s.x, s.y, SLOT, SLOT) {
            tip = Some(match s.skill {
                Some(k) => {
                    let mut lines = vec![format!("Mana {:.0}   Cooldown {:.1}s", pl.mana_cost(k), SKILLS[k].cooldown)];
                    lines.extend(pl.sockets[k].iter().flatten().map(|s| format!("+ {}", s.name())));
                    (SKILLS[k].name.into(), lines)
                }
                None => ("Dodge Roll (Space)".into(), vec!["Invulnerable while rolling".into()]),
            });
        }
    }
    for (i, key) in ["Q", "E", "R", "T", "F"].into_iter().enumerate() {
        keycap(br, 1515.0 + i as f32 * 53.0, 1112.0, key);
    }
    collar(br, 1862.0, 1015.0, 82.0, -1.0, GOLD, pl.xp as f32 / pl.xp_needed() as f32);
    orb(br, 1862.0, 1015.0, 82.0, pl.mana / st.max_mana, rgb(20, 62, 188));
    statue(br, 1958.0, -1.0);
    p_label(br, 1862.0, &format!("{:.0}/{:.0}", pl.mana, st.max_mana), br.mouse_in(1777.0, 930.0, 170.0, 170.0));
    br.scroll(1765.0, 1095.0, 24.0, 1.0, BRONZE);
    br.scroll(1480.0, 1050.0, 24.0, 1.0, rgb(96, 80, 54));

    if map {
        // Map button on top of the overlay, to close it.
        let bh = top_button_h();
        tl.socket(14.0, 92.0, 66.0, bh);
        tl.centered("MAP", 47.0, 98.0 + bh / 2.0, 20.0, GOLD);
        if tl.mouse_in(14.0, 92.0, 66.0, bh) {
            tip = Some(("Map".into(), vec!["Click to close".into()]));
            if ui.left {
                map_click = true;
            }
        }
    }
    if let Some((title, lines)) = tip {
        ui.tooltip(&title, GOLD, &lines);
    }
    (open, map_click)
}

/// Numbers on a globe appear on hover, or always when nearly empty.
fn p_label(p: Pen, x: f32, text: &str, hover: bool) {
    if hover {
        p.centered(text, x, 1022.0, 28.0, WHITE);
    }
}


/// Names of the areas, cycling through the list as the run progresses.
pub fn area_name(area: u32) -> &'static str {
    if area == crate::sim::TOWN {
        return "Ember Camp";
    }
    const NAMES: [&str; 8] = [
        "Clifftop Ruin",
        "Ashen Hollow",
        "Saltmarsh Crossing",
        "The Coil",
        "Bone Garden",
        "Weeping Woods",
        "Drowned Steps",
        "Vashra's Maw",
    ];
    // The second act walks the same kinds of ground further east, under its own names.
    const ACT_TWO: [&str; 8] = [
        "Sunken Bastion",
        "Cinder Fields",
        "Brinewater Fen",
        "The Shedding Pits",
        "Ossuary Road",
        "Hollowmere Thicket",
        "The Flooded Stair",
        "Vashra's Lair",
    ];
    let i = (area.max(1) - 1) as usize;
    if (i / 8) % 2 == 1 { ACT_TWO[i % 8] } else { NAMES[i % 8] }
}

/// Tab map: an automap in the manner of the classic action RPGs. Only ground the hero
/// has seen is drawn: a faint floor, bright edge lines, the ways in and out and the gate.
/// It is turned like the camera and centred on the hero.
pub fn map_overlay(v: &crate::render::View, g: &Game, time: f32) {
    let (w, h) = (screen_width(), screen_height());
    automap(v, g, time, vec2(w / 2.0, h / 2.0), 0.42, h.min(w * 1.4) / 720.0, true);
}

thread_local! {
    /// When the boss last woke, so her name can be announced once.
    static BOSS_WOKE: std::cell::Cell<Option<f64>> = const { std::cell::Cell::new(None) };
}

thread_local! {
    /// Set while a window, the map or the pause menu covers the screen.
    static QUIET: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Title splashes stay hidden while something covers the screen.
pub fn set_quiet(q: bool) {
    QUIET.with(|c| c.set(q));
}

thread_local! {
    static AREA_SEEN: std::cell::Cell<(u32, f64)> = const { std::cell::Cell::new((u32::MAX, 0.0)) };
}

/// The area's name fades in near the top for a moment after arriving.
fn area_splash(g: &Game) {
    let now = get_time();
    let (_, t0) = AREA_SEEN.with(|c| {
        if c.get().0 != g.area {
            c.set((g.area, now));
        }
        c.get()
    });
    let t = (now - t0) as f32;
    // The boss bar takes the top of the screen once she wakes.
    let boss_bar = g.enemies.iter().any(|e| e.kind == Kind::Boss && !matches!(e.ai, Ai::Idle));
    if t > 3.5 || g.dead || boss_bar || QUIET.with(|c| c.get()) {
        return;
    }
    let a = ((t - 0.2) / 0.5).clamp(0.0, 1.0) * ((3.5 - t) / 0.9).min(1.0);
    let (w, h) = (screen_width(), screen_height());
    let k = h / 720.0 * if crate::touch::portrait() { 0.8 } else { 1.0 };
    let cy = h * if crate::touch::portrait() { 0.2 } else { 0.12 };
    let name = area_name(g.area);
    let size = 34.0 * k;
    let nw = label_width(name, size);
    label(name, w / 2.0 - nw / 2.0 + 2.0, cy + 2.0, size, Color::new(0.0, 0.0, 0.0, a * 0.9));
    label(name, w / 2.0 - nw / 2.0, cy, size, Color::new(0.93, 0.82, 0.58, a));
    let sub = if g.area == TOWN { "Sanctuary".to_string() } else { format!("Area level {}", g.area) };
    let ss = 17.0 * k;
    let sw = label_width(&sub, ss);
    label(&sub, w / 2.0 - sw / 2.0, cy + 30.0 * k, ss, Color::new(0.75, 0.72, 0.66, a * 0.9));
    let rule = (nw / 2.0 + 30.0 * k) * (t / 0.9).min(1.0);
    draw_line(w / 2.0 - rule, cy + 11.0 * k, w / 2.0 + rule, cy + 11.0 * k, 1.2 * k, Color::new(0.75, 0.55, 0.3, a * 0.8));
}

/// The boss's name sweeps across the middle of the screen as she wakes.
fn boss_splash(g: &Game) {
    let awake = g.enemies.iter().any(|e| e.kind == Kind::Boss && e.hp > 0.0 && !matches!(e.ai, Ai::Idle));
    let now = get_time();
    let woke = BOSS_WOKE.with(|c| {
        match (awake, c.get()) {
            (true, None) => c.set(Some(now)),
            (false, Some(_)) => c.set(None),
            _ => {}
        }
        c.get()
    });
    let Some(t0) = woke else { return };
    if QUIET.with(|c| c.get()) {
        return;
    }
    let t = (now - t0) as f32;
    if t > 4.0 {
        return;
    }
    let a = (t / 0.6).min(1.0) * ((4.0 - t) / 1.0).min(1.0);
    let (w, h) = (screen_width(), screen_height());
    let k = h / 720.0;
    let cy = h * 0.34;
    // A dark band, the name in large red capitals, the title beneath.
    let band = 70.0 * k;
    let v = |x: f32, y: f32, al: f32| Vertex::new(x, y, 0.0, 0.0, 0.0, Color::new(0.0, 0.0, 0.0, al));
    draw_mesh(&Mesh {
        vertices: vec![v(0.0, cy - band, 0.0), v(w, cy - band, 0.0), v(w, cy, 0.7 * a), v(0.0, cy, 0.7 * a), v(w, cy + band, 0.0), v(0.0, cy + band, 0.0)],
        indices: vec![0, 1, 2, 0, 2, 3, 3, 2, 4, 3, 4, 5],
        texture: None,
    });
    let spread = 1.0 + (1.0 - (t / 0.8).min(1.0)) * 0.15;
    let size = 54.0 * k * spread;
    let (name, sub) = BOSS_NAME.split_once(", ").unwrap_or((BOSS_NAME, ""));
    let nw = label_width(name, size);
    label(name, w / 2.0 - nw / 2.0 + 2.0 * k, cy + 6.0 * k + 2.0 * k, size, Color::new(0.0, 0.0, 0.0, a));
    label(name, w / 2.0 - nw / 2.0, cy + 6.0 * k, size, Color::new(0.85, 0.18, 0.12, a));
    let sub = &sub[..1].to_uppercase().chars().chain(sub.chars().skip(1)).collect::<String>();
    let ss = 22.0 * k;
    let sw = label_width(sub, ss);
    label(sub, w / 2.0 - sw / 2.0, cy + 40.0 * k, ss, Color::new(0.9, 0.78, 0.55, a));
    let rule = 220.0 * k * (t / 0.8).min(1.0);
    for side in [-1.0f32, 1.0] {
        draw_line(w / 2.0 + side * 30.0 * k, cy + 18.0 * k, w / 2.0 + side * (30.0 * k + rule), cy + 18.0 * k, 1.5 * k, Color::new(0.75, 0.55, 0.3, a));
    }
}

/// Corner minimap: the same automap, smaller, in a bronze-rimmed window at the top right.
pub fn minimap(v: &crate::render::View, g: &Game, time: f32) {
    let (w, h) = (screen_width(), screen_height());
    let size = (h * 0.24 * short_boost()).min(w * 0.2);
    let k = h / 1125.0 * short_boost();
    let r = Rect::new(w - size - 14.0 * k, 14.0 * k, size, size);
    // A short touch screen puts the dodge button right under the map, so the
    // area name goes.
    let labels = !(crate::touch::enabled() && h < 560.0);
    minimap_in(v, g, time, r, k, labels);
}

/// Phones: a small automap under the mana globe, no name under it (the top bar
/// already names the area). Hidden while the boss bar holds the top.
pub fn minimap_portrait(v: &crate::render::View, g: &Game, time: f32) {
    if g.enemies.iter().any(|e| e.kind == Kind::Boss && !matches!(e.ai, Ai::Idle)) {
        return;
    }
    // Wait for the area title to clear; it sits across the same spot.
    let (seen, t0) = AREA_SEEN.with(|c| c.get());
    if seen != g.area || get_time() - t0 < 3.5 {
        return;
    }
    let l = crate::touch::layout();
    let u = l.u;
    let size = 25.0 * u;
    let r = Rect::new(screen_width() - size - 3.0 * u, l.top + 19.0 * u, size, size * 0.8);
    minimap_in(v, g, time, r, u * 0.22, false);
}

fn minimap_in(v: &crate::render::View, g: &Game, time: f32, r: Rect, k: f32, labels: bool) {
    draw_rectangle(r.x - 6.0 * k, r.y - 6.0 * k, r.w + 12.0 * k, r.h + 12.0 * k, rgb(12, 11, 10));
    draw_rectangle(r.x, r.y, r.w, r.h, Color::new(0.02, 0.03, 0.05, 0.78));
    // The clip is in framebuffer pixels; the UI is in logical ones.
    let dpi = macroquad::miniquad::window::dpi_scale();
    unsafe { get_internal_gl() }.quad_gl.scissor(Some(((r.x * dpi) as i32, (r.y * dpi) as i32, (r.w * dpi) as i32, (r.h * dpi) as i32)));
    automap(v, g, time, r.center(), if labels { 0.16 } else { 0.11 }, k * 1.1, false);
    unsafe { get_internal_gl() }.quad_gl.scissor(None);
    let p = Pen { o: Vec2::ZERO, k: 1.0 };
    draw_rectangle_lines(r.x - 3.0 * k, r.y - 3.0 * k, r.w + 6.0 * k, r.h + 6.0 * k, 4.0 * k, BRONZE);
    draw_rectangle_lines(r.x - 6.0 * k, r.y - 6.0 * k, r.w + 12.0 * k, r.h + 12.0 * k, 1.5 * k, rgb(150, 124, 80));
    for (x, y) in [(r.x, r.y), (r.x + r.w, r.y), (r.x, r.y + r.h), (r.x + r.w, r.y + r.h)] {
        draw_poly(x, y, 4, 9.0 * k, 45.0, BRONZE);
        draw_circle(x, y, 3.5 * k, rgb(170, 40, 28));
    }
    if !labels {
        return;
    }
    let name = area_name(g.area);
    let size_t = 24.0 * k;
    p.centered(name, r.x + r.w / 2.0, r.y + r.h + 30.0 * k, size_t, GOLD);
    let sub = if g.area == TOWN { "Sanctuary".to_string() } else { format!("Area level {}", g.area) };
    p.centered(&sub, r.x + r.w / 2.0, r.y + r.h + 52.0 * k, 16.0 * k, alpha(PARCHMENT, 0.75));
}

fn automap(v: &crate::render::View, g: &Game, time: f32, centre: Vec2, scale: f32, k: f32, full: bool) {
    use crate::sim::{Npc, MAP_CELL, MAP_CELLS, TOWN};
    let (w, h) = (screen_width(), screen_height());
    let me = v.screen(g.player.pos, 0.0);
    let at = |p: Vec2| centre + (v.screen(p, 0.0) - me) * scale;
    let line = |a: Vec2, b: Vec2, c: Color, t: f32| {
        draw_line(a.x, a.y, b.x, b.y, (t + 2.0) * k, alpha(BLACK, 0.45 * c.a));
        draw_line(a.x, a.y, b.x, b.y, t * k, c);
    };
    if full {
        draw_rectangle(0.0, 0.0, w, h, Color::new(0.0, 0.0, 0.02, 0.45));
    }
    let empty = vec![];
    let seen = g.explored.get(&g.area).unwrap_or(&empty);
    let known = |p: Vec2| {
        let (x, y) = ((p.x / MAP_CELL) as i64, (p.y / MAP_CELL) as i64);
        x >= 0 && y >= 0 && (x as usize) < MAP_CELLS && (y as usize) < MAP_CELLS && seen.get(x as usize * MAP_CELLS + y as usize).copied().unwrap_or(false)
    };
    // Floor of the explored cells.
    for x in 0..MAP_CELLS {
        for y in 0..MAP_CELLS {
            if !seen.get(x * MAP_CELLS + y).copied().unwrap_or(false) {
                continue;
            }
            let o = vec2(x as f32, y as f32) * MAP_CELL;
            if g.level.dist(o + Vec2::splat(MAP_CELL / 2.0)) > 0.8 {
                continue;
            }
            let q = [o, o + vec2(MAP_CELL, 0.0), o + Vec2::splat(MAP_CELL), o + vec2(0.0, MAP_CELL)].map(at);
            let c = Color::new(0.35, 0.42, 0.55, 0.1);
            draw_triangle(q[0], q[1], q[2], c);
            draw_triangle(q[0], q[2], q[3], c);
        }
    }
    // Edges, drawn as they are discovered.
    let edge_col = Color::new(0.86, 0.8, 0.66, 0.9);
    for run in g.level.edge(0.6, 0.0) {
        for s in run.windows(2) {
            if known(s[0]) && known(s[1]) {
                line(at(s[0]), at(s[1]), edge_col, 2.2);
            }
        }
    }
    // Obstacles.
    for &(p, r) in &g.pillars {
        if !known(p) {
            continue;
        }
        let ring: Vec<Vec2> = (0..10).map(|i| at(p + Vec2::from_angle(i as f32 / 10.0 * std::f32::consts::TAU) * r)).collect();
        for i in 0..10 {
            line(ring[i], ring[(i + 1) % 10], Color::new(0.86, 0.8, 0.66, 0.55), 1.0);
        }
    }
    // Ways in and out, with the name of where they lead.
    let mut ways = vec![(g.level.exit(), if g.area == TOWN { 1 } else { g.area + 1 })];
    if let Some(e) = g.level.entrance() {
        ways.push((e, g.area - 1));
    }
    for (p, to) in ways {
        if !known(p) {
            continue;
        }
        let q = at(p);
        let pulse = 1.0 + (time * 3.0).sin() * 0.12;
        draw_poly(q.x, q.y, 4, 7.0 * k * pulse, 45.0, rgb(240, 200, 110));
        draw_poly_lines(q.x, q.y, 4, 7.0 * k * pulse, 45.0, 1.5 * k, BLACK);
        if !full {
            continue;
        }
        let name = area_name(to);
        let size = 15.0 * k;
        label(name, q.x - label_width(name, size) / 2.0 + 1.0, q.y - 11.0 * k + 1.0, size, alpha(BLACK, 0.8));
        label(name, q.x - label_width(name, size) / 2.0, q.y - 11.0 * k, size, rgb(240, 214, 150));
    }
    if let Some(gp) = g.gate.filter(|p| known(*p)) {
        let q = at(gp);
        for dx in [-4.0, 0.0, 4.0] {
            draw_line(q.x + dx * k, q.y - 6.0 * k, q.x + dx * k, q.y + 6.0 * k, 2.0 * k, rgb(220, 70, 50));
        }
    }
    // Town icons.
    if g.area == TOWN {
        for n in Npc::ALL {
            let q = at(n.pos());
            match n {
                Npc::Stash => {
                    draw_rectangle(q.x - 6.0 * k, q.y - 4.5 * k, 12.0 * k, 9.0 * k, rgb(214, 170, 70));
                    draw_rectangle_lines(q.x - 6.0 * k, q.y - 4.5 * k, 12.0 * k, 9.0 * k, 1.5 * k, BLACK);
                }
                Npc::Vendor => {
                    draw_circle(q.x, q.y, 5.5 * k, rgb(250, 220, 110));
                    draw_circle_lines(q.x, q.y, 5.5 * k, 1.5 * k, BLACK);
                }
                Npc::Smith => {
                    draw_poly(q.x, q.y, 3, 6.5 * k, 90.0, rgb(230, 150, 90));
                    draw_poly_lines(q.x, q.y, 3, 6.5 * k, 90.0, 1.5 * k, BLACK);
                }
                Npc::Waypoint => {
                    draw_poly(q.x, q.y, 4, 7.0 * k, 0.0, rgb(110, 200, 255));
                    draw_poly_lines(q.x, q.y, 4, 7.0 * k, 0.0, 1.5 * k, BLACK);
                }
            }
            if full {
                let size = 15.0 * k;
                label(n.name(), q.x - label_width(n.name(), size) / 2.0, q.y - 9.0 * k, size, alpha(WHITE, 0.9));
            }
        }
    }
    // Loot, enemies, portal.
    for d in &g.drops {
        let q = at(d.pos);
        draw_circle(q.x, q.y, 2.0 * k, alpha(GOLD, 0.9));
    }
    // The Tab automap shows no monsters, as in the classic genre; the corner
    // minimap marks those close by, rares a little larger.
    if !full {
        for e in g.enemies.iter().filter(|e| e.kind != Kind::Boss && e.hp > 0.0 && e.pos.distance(g.player.pos) < 22.0) {
            let q = at(e.pos);
            let r = if e.rare.is_some() { 3.6 } else { 2.4 } * k;
            draw_circle(q.x, q.y, r + 1.0 * k, BLACK);
            draw_circle(q.x, q.y, r, if e.rare.is_some() { rgb(250, 220, 90) } else { rgb(225, 50, 40) });
        }
    }
    // A boss whose lair is known is always marked.
    for e in g.enemies.iter().filter(|e| e.kind == Kind::Boss && known(e.pos)) {
        let q = at(e.pos);
        draw_poly(q.x, q.y, 3, 8.0 * k, 90.0, rgb(240, 70, 40));
        draw_poly_lines(q.x, q.y, 3, 8.0 * k, 90.0, 1.5 * k, BLACK);
    }
    if let Some(p) = g.portal {
        let q = at(p);
        let pulse = 1.0 + (time * 3.0).sin() * 0.15;
        draw_circle_lines(q.x, q.y, 7.0 * k * pulse, 2.0 * k, rgb(120, 200, 255));
        draw_circle(q.x, q.y, 3.0 * k, rgb(200, 235, 255));
    }
    for r in crate::online::players(g.area) {
        let q = at(r.pos);
        draw_circle(q.x, q.y, 4.0 * k, rgb(80, 160, 255));
        draw_circle_lines(q.x, q.y, 4.0 * k, 1.2 * k, BLACK);
    }
    // The player: an arrow pointing along the facing, as seen on screen.
    let f = (v.screen(g.player.pos + g.player.facing, 0.0) - me).normalize_or_zero();
    let side = vec2(-f.y, f.x);
    let tip = centre + f * 9.0 * k;
    let (l, r) = (centre - f * 5.0 * k + side * 6.0 * k, centre - f * 5.0 * k - side * 6.0 * k);
    draw_triangle(tip, l, r, rgb(90, 230, 110));
    draw_triangle_lines(tip, l, r, 1.5 * k, BLACK);
    if !full {
        return;
    }
    // Area name in the top-right corner.
    let title = if g.area == TOWN { area_name(g.area).to_string() } else { format!("{}  ·  Area {}", area_name(g.area), g.area) };
    let _ = Npc::ALL;
    let size = 22.0 * k;
    label(&title, w - label_width(&title, size) - 24.0 * k, 92.0 * k, size, GOLD);
    let touch = crate::touch::enabled();
    let sub = if g.area == TOWN { if touch { "Waypoint: travel   ·   Pause: portal back" } else { "Waypoint: travel   ·   T: return through portal" }.to_string() } else {
        let left = g.enemies.iter().filter(|e| e.kind != Kind::Boss).count();
        let explored = g.explored.get(&g.area).map_or(0, |v| v.iter().filter(|&&b| b).count());
        let _ = explored;
        format!("{left} monsters remain   ·   {}", if touch { "Pause: town portal" } else { "T: town portal" })
    };
    let ss = 15.0 * k;
    label(&sub, w - label_width(&sub, ss) - 24.0 * k, 114.0 * k, ss, alpha(WHITE, 0.8));
}

/// Pie of `frac` drawn clockwise from the top, for cooldowns on round buttons.
fn pie(c: Vec2, r: f32, frac: f32, col: Color) {
    let n = (frac * 40.0).ceil().max(1.0) as usize;
    for i in 0..n {
        let a0 = -std::f32::consts::FRAC_PI_2 + frac * std::f32::consts::TAU * i as f32 / n as f32;
        let a1 = -std::f32::consts::FRAC_PI_2 + frac * std::f32::consts::TAU * (i + 1) as f32 / n as f32;
        draw_triangle(c, c + Vec2::from_angle(a0) * r, c + Vec2::from_angle(a1) * r, col);
    }
}

/// Round bronze-rimmed button holding an icon.
fn round_button(c: Vec2, r: f32, held: bool, draw: impl Fn(Pen, f32, f32, f32)) {
    draw_circle(c.x, c.y + r * 0.08, r * 1.12, alpha(BLACK, 0.45));
    draw_circle(c.x, c.y, r * 1.08, rgb(14, 12, 10));
    draw_circle_lines(c.x, c.y, r * 1.02, r * 0.1, if held { GOLD } else { BRONZE });
    draw_circle(c.x, c.y, r * 0.95, rgb(22, 19, 17));
    let w = r * 1.34;
    draw(Pen { o: Vec2::ZERO, k: 1.0 }, c.x - w / 2.0, c.y - w / 2.0, w);
    if held {
        draw_circle(c.x, c.y, r * 0.95, alpha(WHITE, 0.12));
    }
}

/// The phone controls: stick, attack, skills, dodge and flasks.
/// A gold bracket ring under the enemy the touch controls will strike, so the
/// thumb knows who the attack button goes for.
pub fn aim_marker(v: &crate::render::View, at: Vec2) {
    let c = v.screen(at, 0.0);
    let k = v.zoom;
    // A bobbing chevron over the head reads even when the body hides the ring.
    let bob = (get_time() as f32 * 4.0).sin() * 4.0 * k;
    let t = v.screen(at, 2.6) + vec2(0.0, bob);
    let (hw, hh) = (11.0 * k, 12.0 * k);
    draw_triangle(t + vec2(-hw - 2.0 * k, -2.0 * k), t + vec2(hw + 2.0 * k, -2.0 * k), t + vec2(0.0, hh + 3.0 * k), alpha(BLACK, 0.6));
    draw_triangle(t + vec2(-hw, 0.0), t + vec2(hw, 0.0), t + vec2(0.0, hh), rgb(255, 214, 120));
    draw_triangle(t + vec2(-hw * 0.45, 0.0), t + vec2(hw * 0.45, 0.0), t + vec2(0.0, hh * 0.45), rgb(255, 245, 210));
    let spin = get_time() as f32 * 1.6;
    let (rx, ry) = (44.0 * k, 22.0 * k);
    for i in 0..4 {
        let a0 = spin + i as f32 * std::f32::consts::FRAC_PI_2;
        let mut prev = None;
        for j in 0..7 {
            let a = a0 + j as f32 * 0.12;
            let p = c + vec2(a.cos() * rx, a.sin() * ry);
            if let Some(q) = prev {
                let q: Vec2 = q;
                draw_line(q.x, q.y, p.x, p.y, 6.0 * k, alpha(BLACK, 0.6));
                draw_line(q.x, q.y, p.x, p.y, 3.5 * k, rgb(255, 214, 120));
            }
            prev = Some(p);
        }
    }
}

pub fn touch_controls(t: &crate::touch::Touch, g: &Game) {
    use crate::touch::*;
    let l = layout();
    let u = l.u;
    let pl = &g.player;
    // Stick: a faint home ring until a thumb lands, then a base under the thumb.
    let base = t.stick_origin().unwrap_or(l.stick_home);
    let on = t.stick_origin().is_some();
    draw_circle(base.x, base.y, l.stick_r, alpha(BLACK, if on { 0.35 } else { 0.22 }));
    draw_circle_lines(base.x, base.y, l.stick_r, 0.6 * u, alpha(GOLD, if on { 0.7 } else { 0.35 }));
    for i in 0..4 {
        let d = Vec2::from_angle(i as f32 * std::f32::consts::FRAC_PI_2) * (l.stick_r - 2.2 * u);
        let s = d.perp().normalize() * 1.1 * u;
        let tip = base + d * 1.06;
        let back = base + d * 0.9;
        draw_triangle(tip, back + s, back - s, alpha(PARCHMENT, if on { 0.6 } else { 0.3 }));
    }
    let knob = base + t.knob.clamp_length_max(1.0) * l.stick_r;
    draw_circle(knob.x, knob.y, 6.2 * u, alpha(BLACK, 0.5));
    draw_circle(knob.x, knob.y, 5.6 * u, if on { rgb(120, 96, 60) } else { alpha(rgb(90, 72, 46), 0.7) });
    draw_circle(knob.x - 1.2 * u, knob.y - 1.4 * u, 3.4 * u, alpha(rgb(210, 180, 120), if on { 0.6 } else { 0.35 }));
    draw_circle_lines(knob.x, knob.y, 5.6 * u, 0.4 * u, GOLD);

    let skills = [(ATTACK, STRIKE), (FIREBALL_B, FIREBALL), (NOVA_B, NOVA), (LEAP_B, LEAP)];
    let talk = g.npc_near();
    // With nobody to fight and loot at the feet, the big button picks it up.
    let pos = pl.pos;
    let grab = talk.is_none()
        && !g.enemies.iter().any(|e| e.hp > 0.0 && e.pos.distance(pos) < 11.0)
        && g.drops.iter().any(|d| d.pos.distance(pos) < 5.0);
    for (b, k) in skills {
        let (c, r) = l.buttons[b];
        let r = r * u;
        if b == ATTACK && grab {
            round_button(c, r, t.held[b], |_, _, _, _| {});
            let glow = 0.5 + 0.5 * (get_time() as f32 * 3.0).sin();
            draw_circle_lines(c.x, c.y, r * 1.08, 0.5 * u, alpha(GOLD, 0.4 + glow * 0.5));
            // A tied pouch.
            let (bc, br) = (c + vec2(0.0, r * 0.1), r * 0.36);
            let leather = rgb(170, 120, 70);
            draw_circle(bc.x, bc.y, br, leather);
            draw_triangle(bc + vec2(-br * 0.45, -br * 0.7), bc + vec2(br * 0.45, -br * 0.7), bc + vec2(0.0, -br * 0.2), leather);
            draw_triangle(bc + vec2(-br * 0.6, -br * 1.25), bc + vec2(br * 0.6, -br * 1.25), bc + vec2(0.0, -br * 0.75), leather);
            draw_line(bc.x - br * 0.5, bc.y - br * 0.78, bc.x + br * 0.5, bc.y - br * 0.78, 0.8 * u, GOLD);
            draw_circle(bc.x - br * 0.35, bc.y - br * 0.25, br * 0.22, alpha(rgb(240, 210, 160), 0.6));
            continue;
        }
        if b == ATTACK {
            if talk.is_some() {
                // Next to someone in camp the big button opens them, so it shows
                // a speech bubble in a pulsing ring (their name is over their head).
                round_button(c, r, t.held[b], |_, _, _, _| {});
                let glow = 0.5 + 0.5 * (get_time() as f32 * 3.0).sin();
                draw_circle_lines(c.x, c.y, r * 1.08, 0.5 * u, alpha(GOLD, 0.4 + glow * 0.5));
                let (bc, br) = (c + vec2(0.0, -r * 0.08), r * 0.42);
                draw_ellipse(bc.x, bc.y, br * 1.25, br, 0.0, PARCHMENT);
                draw_triangle(bc + vec2(-br * 0.5, br * 0.6), bc + vec2(-br * 0.05, br * 0.8), bc + vec2(-br * 0.8, br * 1.35), PARCHMENT);
                for dx in [-0.5f32, 0.0, 0.5] {
                    draw_circle(bc.x + dx * br, bc.y, br * 0.14, rgb(60, 44, 30));
                }
                continue;
            }
        }
        round_button(c, r, t.held[b], |p, x, y, w| icon(p, Icon::Skill(k), x, y, w));
        let left = pl.cooldowns[k];
        if left > 0.0 {
            pie(c, r * 0.95, (left / SKILLS[k].cooldown).min(1.0), alpha(BLACK, 0.62));
            // Seconds left, big enough to read at a glance under a thumb.
            let txt = if left >= 1.0 { format!("{:.0}", left.ceil()) } else { format!("{:.1}", left) };
            let size = r * 0.62;
            let tw = label_width(&txt, size);
            label(&txt, c.x - tw / 2.0 + r * 0.04, c.y + size * 0.36 + r * 0.04, size, alpha(BLACK, 0.85));
            label(&txt, c.x - tw / 2.0, c.y + size * 0.36, size, rgb(250, 236, 210));
        }
        if pl.mana < pl.mana_cost(k) {
            draw_circle(c.x, c.y, r * 0.95, alpha(rgb(20, 30, 120), 0.5));
        }
    }
    let (c, r) = l.buttons[DODGE_B];
    round_button(c, r * u, t.held[DODGE_B], |p, x, y, w| icon(p, Icon::Dodge, x, y, w));
    if pl.dodge_cd > 0.0 {
        pie(c, r * u * 0.95, (pl.dodge_cd / 0.75).min(1.0), alpha(BLACK, 0.62));
    }
    for (b, i) in [(LIFE_B, 0usize), (MANA_B, 1)] {
        let (c, r) = l.buttons[b];
        let r = r * u;
        let fill = pl.flasks[i];
        let active = pl.flask_active[i] > 0.0;
        round_button(c, r, t.held[b], |_, _, _, _| {});
        let liquid = if i == 0 { rgb(214, 36, 26) } else { rgb(40, 92, 224) };
        // A corked bottle like the desktop flasks: rim, glass, liquid level, glint.
        let (cy, br) = (c.y + r * 0.16, r * 0.5);
        let (nw, ntop) = (r * 0.26, c.y - r * 0.55);
        let rim = rgb(90, 84, 76);
        let glass = rgb(26, 24, 26);
        draw_circle(c.x, cy, br + r * 0.06, rim);
        draw_rectangle(c.x - nw / 2.0 - r * 0.05, ntop, nw + r * 0.1, cy - ntop, rim);
        draw_circle(c.x, cy, br, glass);
        draw_rectangle(c.x - nw / 2.0, ntop, nw, cy - ntop, glass);
        let f = (fill / 3.0).clamp(0.0, 1.0);
        let bottom = cy + br;
        let level = bottom - (bottom - ntop - r * 0.04) * f;
        let step = (r * 0.04).max(1.0);
        let mut y = bottom - step;
        while y + step > level {
            let dy = y + step / 2.0 - cy;
            let half = if y > cy - br * 0.75 { (br * br - dy * dy).max(0.0).sqrt() } else { nw / 2.0 };
            let half = half.max(if y < cy { nw / 2.0 } else { 0.0 });
            let k = 0.55 + (bottom - y) / (bottom - ntop) * 0.45;
            let top = y.max(level);
            draw_rectangle(c.x - half + 1.0, top, (half - 1.0) * 2.0, y + step - top, Color::new(liquid.r * k, liquid.g * k, liquid.b * k, 1.0));
            y -= step;
        }
        draw_circle(c.x - br * 0.4, cy - br * 0.35, br * 0.25, alpha(WHITE, 0.25));
        draw_rectangle(c.x - nw / 2.0 - r * 0.07, ntop - r * 0.04, nw + r * 0.14, r * 0.08, BRONZE);
        draw_rectangle(c.x - nw / 2.0 + 1.0, ntop - r * 0.24, nw - 2.0, r * 0.2, rgb(150, 112, 70));
        if active {
            draw_circle_lines(c.x, c.y, r * 1.02, r * 0.12, alpha(liquid, 0.9));
        }
        let n = format!("{}", fill.floor() as i32);
        label(&n, c.x + r * 0.55, c.y + r * 1.05, 3.6 * u, PARCHMENT);
    }
}

pub enum TopTap {
    Panel(Panel),
    Map,
    Pause,
}

/// Portrait HUD: globes in the top corners with the menu between them,
/// a full-width boss bar and messages below.
pub fn draw_portrait(ui: &Ui, g: &Game, map: bool) -> Option<TopTap> {
    boss_splash(g);
    area_splash(g);
    let l = crate::touch::layout();
    let u = l.u;
    let w = screen_width();
    let p = Pen { o: Vec2::ZERO, k: 1.0 };
    let pl = &g.player;
    let st = pl.stats();
    let mut out = None;
    // Dark band behind the top bar.
    p.shade(0.0, 0.0, w, l.top * 1.15, alpha(BLACK, 0.75), alpha(BLACK, 0.0));
    let r = 9.5 * u;
    let (lc, mc) = (vec2(13.5 * u, 14.0 * u), vec2(w - 13.5 * u, 14.0 * u));
    collar(p, lc.x, lc.y, r, 1.0, rgb(150, 214, 240), (st.armour / 60.0).min(1.0));
    orb(p, lc.x, lc.y, r, pl.hp / st.max_hp, rgb(176, 14, 20));
    collar(p, mc.x, mc.y, r, -1.0, GOLD, pl.xp as f32 / pl.xp_needed() as f32);
    orb(p, mc.x, mc.y, r, pl.mana / st.max_mana, rgb(20, 62, 188));
    p.centered(&format!("{:.0}", pl.hp.ceil()), lc.x, lc.y + r + 6.5 * u, 3.6 * u, PARCHMENT);
    p.centered(&format!("{:.0}", pl.mana), mc.x, mc.y + r + 6.5 * u, 3.6 * u, PARCHMENT);
    // Area and level.
    let name = if g.area == TOWN { area_name(g.area).to_string() } else { format!("{}  ·  {}", area_name(g.area), g.area) };
    p.centered(&name, w / 2.0, 5.0 * u, 3.4 * u, alpha(PARCHMENT, 0.9));
    // Experience bar.
    let (bx, bw) = (28.0 * u, w - 56.0 * u);
    p.rect(bx - 0.4 * u, 7.0 * u, bw + 0.8 * u, 2.0 * u, rgb(14, 12, 11));
    p.rect(bx, 7.4 * u, bw * pl.xp as f32 / pl.xp_needed() as f32, 1.2 * u, rgb(220, 180, 100));
    p.centered(&format!("Level {}", pl.level), w / 2.0, 12.6 * u, 3.0 * u, GOLD);
    // Menu buttons.
    let items: [(Icon, TopTap, usize); 5] = [
        (Icon::Gems, TopTap::Panel(Panel::Inventory), 0),
        (Icon::Gems, TopTap::Panel(Panel::Gems), pl.gems.len()),
        (Icon::Passives, TopTap::Panel(Panel::Passives), pl.points as usize),
        (Icon::Chill, TopTap::Map, 0),
        (Icon::Dodge, TopTap::Pause, 0),
    ];
    let size = 8.2 * u;
    let gap = (w - 56.0 * u - 5.0 * size) / 4.0;
    for (i, (kind, tap, badge)) in items.into_iter().enumerate() {
        let x = 28.0 * u + i as f32 * (size + gap);
        let y = 14.5 * u;
        p.socket(x, y, size, size);
        let over = p.mouse_in(x, y, size, size) && ui.left;
        match i {
            0 => {
                for dy in [0.3, 0.5, 0.7] {
                    p.line((x + size * 0.25, y + size * dy), (x + size * 0.75, y + size * dy), 0.8 * u, PARCHMENT);
                }
            }
            3 => {
                p.rect(x + size * 0.2, y + size * 0.22, size * 0.6, size * 0.56, rgb(150, 120, 80));
                p.line((x + size * 0.3, y + size * 0.6), (x + size * 0.5, y + size * 0.35), 0.5 * u, rgb(50, 36, 20));
                p.line((x + size * 0.5, y + size * 0.35), (x + size * 0.7, y + size * 0.55), 0.5 * u, rgb(50, 36, 20));
                if map {
                    p.bevel(x, y, size, size);
                }
            }
            4 => {
                for dx in [0.36, 0.58] {
                    p.rect(x + size * dx, y + size * 0.26, size * 0.1, size * 0.48, PARCHMENT);
                }
            }
            _ => icon(p, kind, x, y, size),
        }
        if badge > 0 {
            p.circle(x + size, y + 0.6 * u, 2.2 * u, rgb(170, 30, 24));
            p.centered(&badge.to_string(), x + size, y + 1.8 * u, 3.0 * u, WHITE);
        }
        if over {
            out = Some(tap);
        }
    }
    // Boss bar across the screen under the top bar.
    if let Some(b) = g.enemies.iter().find(|e| e.kind == Kind::Boss && !matches!(e.ai, Ai::Idle)) {
        let frac = (b.hp / b.max_hp).clamp(0.0, 1.0);
        // Set below the globes' numbers, with a bronze rim, a lit edge on the
        // fill, bronze end caps, and life as current / max at the right.
        let (x, y, bw, bh) = (7.0 * u, l.top + 4.5 * u, w - 14.0 * u, 5.4 * u);
        p.rect(x - 0.8 * u, y - 0.8 * u, bw + 1.6 * u, bh + 1.6 * u, rgb(14, 12, 10));
        p.rect(x - 0.5 * u, y - 0.5 * u, bw + 1.0 * u, bh + 1.0 * u, BRONZE);
        p.rect(x, y, bw, bh, rgb(10, 9, 8));
        p.shade(x, y, bw * frac, bh, rgb(140, 28, 34), rgb(64, 10, 16));
        p.rect(x, y, bw * frac, 0.4 * u, alpha(rgb(220, 110, 100), 0.7));
        for cx in [x - 0.5 * u, x + bw + 0.5 * u] {
            draw_poly(cx, y + bh / 2.0, 4, 1.8 * u, 45.0, BRONZE);
            draw_circle(cx, y + bh / 2.0, 0.7 * u, rgb(170, 40, 28));
        }
        p.centered(BOSS_NAME, w / 2.0, y + bh * 0.76, 3.3 * u, rgb(236, 184, 116));
        let life = format!("{:.0}", b.hp.ceil());
        let lw = label_width(&life, 2.8 * u);
        label(&life, x + bw - lw - 1.5 * u, y + bh * 0.74, 2.8 * u, rgb(236, 214, 180));
    }
    if g.message.1 > 0.0 {
        p.centered(&g.message.0, w / 2.0, l.top + 13.0 * u, 3.8 * u, Color::new(0.96, 0.86, 0.64, g.message.1.min(1.0)));
    }
    out
}

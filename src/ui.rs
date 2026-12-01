//! HUD, loot labels and the inventory, gem and passive panels.
use crate::hud::skill_icon;
use crate::items::*;
use crate::render::{label, label_width, rarity_color, View};
use crate::sim::*;
use macroquad::models::{Mesh, Vertex};
use macroquad::prelude::*;

#[derive(Clone, Copy, PartialEq)]
pub enum Panel {
    None,
    Inventory,
    Gems,
    Passives,
    Character,
    Stash,
    Vendor,
    Smith,
    Waypoint,
    Party,
    Options,
}

const GOLD_TEXT: Color = Color::new(0.86, 0.72, 0.45, 1.0);
const DIM: Color = Color::new(0.62, 0.58, 0.54, 1.0);

/// UI is laid out on a canvas about 720 units tall and scaled to the window.
#[derive(Clone, Copy)]
pub struct Ui {
    pub s: f32,
    pub w: f32,
    pub h: f32,
    pub mouse: Vec2,
    pub left: bool,
    pub right: bool,
}

impl Ui {
    pub fn new() -> Ui {
        // Portrait phones get a 640-unit-wide canvas so text stays readable;
        // windows wider than that shrink to fit (see `fit`).
        let s = if crate::touch::portrait() { screen_width() / 640.0 } else { (screen_height() / 720.0).min(screen_width() / 960.0) }.max(0.3);
        Ui {
            s,
            w: screen_width() / s,
            h: screen_height() / s,
            mouse: Vec2::from(mouse_position()) / s,
            left: is_mouse_button_pressed(MouseButton::Left),
            right: is_mouse_button_pressed(MouseButton::Right),
        }
    }
    fn rect(&self, r: Rect, c: Color) {
        draw_rectangle(r.x * self.s, r.y * self.s, r.w * self.s, r.h * self.s, c);
    }
    fn border(&self, r: Rect, c: Color) {
        draw_rectangle_lines(r.x * self.s, r.y * self.s, r.w * self.s, r.h * self.s, 2.0 * self.s, c);
    }
    fn text(&self, t: &str, x: f32, y: f32, size: f32, c: Color) {
        label(t, (x * self.s).round(), (y * self.s).round(), size * self.s, c);
    }
    fn width(&self, t: &str, size: f32) -> f32 {
        label_width(t, size * self.s) / self.s
    }
    fn centered(&self, t: &str, x: f32, y: f32, size: f32, c: Color) {
        self.text(t, x - self.width(t, size) / 2.0, y, size, c);
    }
    /// The same canvas, scaled down if needed so a window `width` units wide fits the screen.
    /// Scales a `width` x `height` window up or down to fill the screen.
    pub fn fill(&self, width: f32, height: f32) -> Ui {
        let s = (screen_width() / (width + 70.0)).min(screen_height() / (height + 200.0));
        Ui { s, w: screen_width() / s, h: screen_height() / s, mouse: Vec2::from(mouse_position()) / s, left: self.left, right: self.right }
    }
    /// Wide windows on a short screen (a phone on its side) grow to the full
    /// height, so their grid cells can be tapped; elsewhere the same as `fit`.
    pub fn fit_short(&self, width: f32, height: f32) -> Ui {
        if screen_height() < 560.0 {
            let s = (screen_width() / (width + 20.0)).min(screen_height() / (height + 70.0));
            Ui { s, w: screen_width() / s, h: screen_height() / s, mouse: Vec2::from(mouse_position()) / s, left: self.left, right: self.right }
        } else {
            self.fit(width)
        }
    }
    pub fn fit(&self, width: f32) -> Ui {
        let s = self.s.min(screen_width() / (width + 40.0));
        Ui { s, w: screen_width() / s, h: screen_height() / s, mouse: Vec2::from(mouse_position()) / s, left: self.left, right: self.right }
    }
    fn line(&self, a: Vec2, b: Vec2, w: f32, c: Color) {
        draw_line(a.x * self.s, a.y * self.s, b.x * self.s, b.y * self.s, w * self.s, c);
    }
    /// Vertical gradient fill.
    fn grad(&self, r: Rect, top: Color, bottom: Color) {
        let v = |x: f32, y: f32, c: Color| Vertex::new(x * self.s, y * self.s, 0.0, 0.0, 0.0, c);
        draw_mesh(&Mesh {
            vertices: vec![v(r.x, r.y, top), v(r.x + r.w, r.y, top), v(r.x + r.w, r.y + r.h, bottom), v(r.x, r.y + r.h, bottom)],
            indices: vec![0, 1, 2, 0, 2, 3],
            texture: None,
        });
    }
    /// Left-to-right gradient.
    fn grad_h(&self, r: Rect, left: Color, right: Color) {
        let v = |x: f32, y: f32, c: Color| Vertex::new(x * self.s, y * self.s, 0.0, 0.0, 0.0, c);
        draw_mesh(&Mesh {
            vertices: vec![v(r.x, r.y, left), v(r.x + r.w, r.y, right), v(r.x + r.w, r.y + r.h, right), v(r.x, r.y + r.h, left)],
            indices: vec![0, 1, 2, 0, 2, 3],
            texture: None,
        });
    }
    /// Text with a dark drop shadow, for legibility over the scene.
    fn shadowed(&self, t: &str, x: f32, y: f32, size: f32, c: Color) {
        let w = self.width(t, size);
        self.text(t, x - w / 2.0 + 2.0, y + 2.0, size, Color::new(0.0, 0.0, 0.0, 0.8 * c.a));
        self.text(t, x - w / 2.0, y, size, c);
    }
    /// Copper-red plate button with a lit top edge, as on the in-game menu of an action RPG.
    pub fn button(&self, r: Rect, label: &str) -> bool {
        let over = r.contains(self.mouse);
        self.rect(Rect::new(r.x - 3.0, r.y - 3.0, r.w + 6.0, r.h + 6.0), Color::new(0.05, 0.035, 0.025, 1.0));
        self.border(Rect::new(r.x - 3.0, r.y - 3.0, r.w + 6.0, r.h + 6.0), Color::new(0.42, 0.32, 0.2, 1.0));
        let (top, bottom) = if over {
            (Color::new(0.93, 0.5, 0.2, 1.0), Color::new(0.55, 0.2, 0.07, 1.0))
        } else {
            (Color::new(0.62, 0.27, 0.13, 1.0), Color::new(0.33, 0.12, 0.06, 1.0))
        };
        self.grad(Rect::new(r.x, r.y, r.w, r.h * 0.5), top, Color::new((top.r + bottom.r) / 2.0, (top.g + bottom.g) / 2.0, (top.b + bottom.b) / 2.0, 1.0));
        self.grad(Rect::new(r.x, r.y + r.h * 0.5, r.w, r.h * 0.5), Color::new((top.r + bottom.r) / 2.0, (top.g + bottom.g) / 2.0, (top.b + bottom.b) / 2.0, 1.0), bottom);
        // Worn speckle so the plate does not look like flat paint.
        for i in 0..(r.w / 9.0) as u32 {
            let a = crate::mesh::hash(i * 7 + r.y as u32);
            let b = crate::mesh::hash(i * 7 + 3 + r.x as u32);
            self.rect(Rect::new(r.x + 3.0 + a * (r.w - 8.0), r.y + 3.0 + b * (r.h - 6.0), 3.0, 1.5), Color::new(0.0, 0.0, 0.0, 0.18));
        }
        self.rect(Rect::new(r.x + 2.0, r.y + 1.0, r.w - 4.0, 1.5), Color::new(1.0, 0.75, 0.5, if over { 0.7 } else { 0.4 }));
        self.rect(Rect::new(r.x, r.y + r.h - 2.0, r.w, 2.0), Color::new(0.0, 0.0, 0.0, 0.45));
        self.border(r, Color::new(0.14, 0.07, 0.04, 1.0));
        let size = if r.h < 36.0 { 18.0 } else { 21.0 };
        self.shadowed(&label.to_uppercase(), r.x + r.w / 2.0, r.y + r.h / 2.0 + size * 0.33, size, Color::new(1.0, 0.95, 0.86, 1.0));
        over && self.left
    }
    pub fn tooltip(&self, title: &str, color: Color, lines: &[String]) {
        // Header plate tinted by rarity, then centred property lines with separators.
        let w = lines.iter().map(|l| self.width(l, 17.0)).fold(self.width(title, 21.0), f32::max) + 48.0;
        let h = 48.0 + lines.len() as f32 * 21.0;
        let x = (self.mouse.x + 18.0).clamp(4.0, self.w - w - 4.0);
        let y = (self.mouse.y - h - 8.0).max(4.0);
        self.rect(Rect::new(x - 2.0, y - 2.0, w + 4.0, h + 4.0), Color::new(0.0, 0.0, 0.0, 0.6));
        self.rect(Rect::new(x, y, w, h), Color::new(0.02, 0.02, 0.025, 0.95));
        let head = Rect::new(x, y, w, 32.0);
        self.grad(head, Color::new(color.r * 0.42, color.g * 0.42, color.b * 0.42, 1.0), Color::new(color.r * 0.16, color.g * 0.16, color.b * 0.16, 1.0));
        self.border(head, Color::new(color.r * 0.8, color.g * 0.8, color.b * 0.8, 1.0));
        self.border(Rect::new(x, y, w, h), Color::new(color.r * 0.6, color.g * 0.6, color.b * 0.6, 1.0));
        for cx in [x + 10.0, x + w - 10.0] {
            draw_poly(cx * self.s, (y + 16.0) * self.s, 4, 5.0 * self.s, 45.0, Color::new(color.r * 0.9, color.g * 0.9, color.b * 0.9, 1.0));
        }
        self.centered(title, x + w / 2.0, y + 23.0, 21.0, color);
        let blue = Color::new(0.53, 0.53, 1.0, 1.0);
        for (i, l) in lines.iter().enumerate() {
            let ly = y + 54.0 + i as f32 * 21.0;
            let c = if i == 0 { Color::new(0.5, 0.5, 0.5, 1.0) } else if l.starts_with("---") || l.starts_with("Sells") { DIM } else { blue };
            if i == 1 {
                self.rect(Rect::new(x + w * 0.2, ly - 18.0, w * 0.6, 1.0), Color::new(color.r * 0.5, color.g * 0.5, color.b * 0.5, 1.0));
            }
            self.centered(l, x + w / 2.0, ly, 17.0, c);
        }
    }
}

/// Labels under loot. Returns the hovered drop so a click picks it up instead of moving.
pub fn loot_labels(ui: &Ui, v: &View, g: &Game) -> Option<usize> {
    let mut placed: Vec<Rect> = vec![];
    let mut hovered = None;
    for (i, d) in g.drops.iter().enumerate() {
        let (name, c, tier) = match &d.loot {
            Loot::Item(it) => (it.name.clone(), rarity_color(it.rarity), it.rarity as u32),
            Loot::Gem(s) => (format!("Gem: {}", s.name()), Color::new(0.3, 0.86, 0.75, 1.0), 2),
        };
        let p = v.screen(d.pos, 0.5) / ui.s;
        let w = ui.width(&name, 17.0) + 12.0;
        let mut r = Rect::new(p.x - w / 2.0, p.y - 10.0, w, 20.0);
        // Stack instead of overlapping.
        while placed.iter().any(|o| o.overlaps(&r)) {
            r.y -= 21.0;
        }
        placed.push(r);
        let over = r.contains(ui.mouse);
        if over {
            hovered = Some(i);
        }
        // Plates get richer with rarity: a tinted wash and a rim for magic and above,
        // a doubled rim for rares and uniques.
        let a = if over { 0.96 } else { 0.78 };
        ui.grad(r, Color::new(c.r * 0.16, c.g * 0.16, c.b * 0.16, a), Color::new(0.0, 0.0, 0.0, a));
        if tier >= 1 || over {
            ui.border(r, Color::new(c.r, c.g, c.b, if over { 1.0 } else { 0.55 }));
        }
        if tier >= 2 {
            ui.border(Rect::new(r.x - 2.0, r.y - 2.0, r.w + 4.0, r.h + 4.0), Color::new(c.r * 0.6, c.g * 0.6, c.b * 0.6, 0.6));
        }
        ui.text(&name, r.x + 7.0, r.y + 16.0, 17.0, Color::new(0.0, 0.0, 0.0, 0.8));
        ui.text(&name, r.x + 6.0, r.y + 15.0, 17.0, c);
    }
    hovered
}

thread_local! {
    static CLOSE: std::cell::Cell<bool> = std::cell::Cell::new(false);
}

/// True once if the close button of a window was clicked this frame.
pub fn take_close() -> bool {
    CLOSE.with(|c| c.replace(false))
}

fn close_button(ui: &Ui, r: Rect) {
    let b = Rect::new(r.x + r.w - 40.0, r.y + 12.0, 28.0, 28.0);
    let over = b.contains(ui.mouse);
    ui.rect(Rect::new(b.x - 3.0, b.y - 3.0, b.w + 6.0, b.h + 6.0), Color::new(0.04, 0.03, 0.02, 1.0));
    ui.border(Rect::new(b.x - 2.0, b.y - 2.0, b.w + 4.0, b.h + 4.0), BRONZE);
    if over {
        ui.grad(b, Color::new(0.95, 0.42, 0.22, 1.0), Color::new(0.55, 0.12, 0.06, 1.0));
    } else {
        ui.grad(b, Color::new(0.74, 0.27, 0.15, 1.0), Color::new(0.38, 0.08, 0.04, 1.0));
    }
    ui.rect(Rect::new(b.x + 1.0, b.y + 1.0, b.w - 2.0, 1.5), Color::new(1.0, 0.75, 0.55, 0.5));
    let c = vec2(b.x + b.w / 2.0, b.y + b.h / 2.0);
    for (d, w, col) in [(1.0, 5.0, Color::new(0.2, 0.04, 0.02, 0.8)), (0.0, 3.0, Color::new(1.0, 0.94, 0.86, 1.0))] {
        ui.line(c + vec2(-7.0, -7.0 + d), c + vec2(7.0, 7.0 + d), w, col);
        ui.line(c + vec2(7.0, -7.0 + d), c + vec2(-7.0, 7.0 + d), w, col);
    }
    if over && ui.left {
        CLOSE.with(|c| c.set(true));
    }
}

fn window(ui: &Ui, w: f32, h: f32, title: &str) -> Rect {
    let r = frame(ui, w, h, title);
    close_button(ui, r);
    r
}

fn frame(ui: &Ui, w: f32, h: f32, title: &str) -> Rect {
    ui.rect(Rect::new(0.0, 0.0, ui.w, ui.h), Color::new(0.0, 0.0, 0.0, 0.55));
    let r = Rect::new((ui.w - w) / 2.0, (ui.h - h) / 2.0 - 20.0, w, h);
    ornate(ui, r);
    ui.shadowed(title, ui.w / 2.0, r.y + 40.0, 30.0, GOLD_TEXT);
    let (a, b) = (ui.width(title, 30.0) / 2.0 + 16.0, r.w / 2.0 - 40.0);
    if b > a {
        for side in [-1.0f32, 1.0] {
            let cx = ui.w / 2.0;
            ui.line(vec2(cx + side * a, r.y + 30.0), vec2(cx + side * b, r.y + 30.0), 1.5, Color::new(0.55, 0.44, 0.27, 0.8));
            draw_poly((cx + side * a) * ui.s, (r.y + 30.0) * ui.s, 4, 4.0 * ui.s, 45.0, GOLD_TEXT);
        }
    }
    r
}

const BRONZE: Color = Color::new(0.55, 0.43, 0.26, 1.0);
const BRONZE_LIT: Color = Color::new(0.82, 0.68, 0.42, 1.0);
const IRON: Color = Color::new(0.06, 0.05, 0.04, 1.0);

/// Dark carved stone: a vertical gradient with worn speckle and darker edges.
fn stone(ui: &Ui, r: Rect) {
    ui.grad(r, Color::new(0.1, 0.09, 0.08, 1.0), Color::new(0.045, 0.04, 0.035, 1.0));
    let n = ((r.w * r.h) / 340.0) as u32;
    for i in 0..n {
        let a = crate::mesh::hash(i * 3 + 11);
        let b = crate::mesh::hash(i * 3 + 12);
        let c = crate::mesh::hash(i * 3 + 13);
        let col = if i % 3 == 0 { Color::new(0.6, 0.52, 0.4, 0.05) } else { Color::new(0.0, 0.0, 0.0, 0.16) };
        ui.rect(Rect::new(r.x + a * (r.w - 8.0), r.y + b * (r.h - 4.0), 2.0 + c * 7.0, 1.5 + c * 1.5), col);
    }
    // Inner shadow along the rim.
    for (k, t) in [(0.0, 0.3), (3.0, 0.18), (7.0, 0.08)] {
        let w = 3.0;
        ui.rect(Rect::new(r.x + k, r.y + k, r.w - 2.0 * k, w), Color::new(0.0, 0.0, 0.0, t));
        ui.rect(Rect::new(r.x + k, r.y + r.h - k - w, r.w - 2.0 * k, w), Color::new(0.0, 0.0, 0.0, t));
        ui.rect(Rect::new(r.x + k, r.y + k, w, r.h - 2.0 * k), Color::new(0.0, 0.0, 0.0, t));
        ui.rect(Rect::new(r.x + r.w - k - w, r.y + k, w, r.h - 2.0 * k), Color::new(0.0, 0.0, 0.0, t));
    }
}

/// Curling filigree stroke: a spiral that thins toward its centre.
fn curl(ui: &Ui, c: Vec2, r: f32, start: f32, dir: f32, col: Color) {
    let mut prev = c + Vec2::from_angle(start) * r;
    for i in 1..22 {
        let t = i as f32 / 21.0;
        let a = start + dir * t * 4.4;
        let p = c + Vec2::from_angle(a) * r * (1.0 - t * 0.72);
        ui.line(prev, p, 3.2 * (1.0 - t) + 1.0, col);
        prev = p;
    }
}

/// Wrought-metal corner piece. `sx`, `sy` point away from the frame's interior.
fn corner(ui: &Ui, p: Vec2, sx: f32, sy: f32) {
    let d = vec2(sx, sy);
    let at = |x: f32, y: f32| p + vec2(x * sx, y * sy);
    // Dark backing so the ornament reads over any scene.
    draw_poly((p.x) * ui.s, (p.y) * ui.s, 4, 22.0 * ui.s, 45.0, IRON);
    for (w, col) in [(7.0, IRON), (3.5, BRONZE), (1.2, BRONZE_LIT)] {
        ui.line(at(-2.0, -2.0), at(46.0, -2.0), w, col);
        ui.line(at(-2.0, -2.0), at(-2.0, 46.0), w, col);
    }
    curl(ui, at(34.0, 9.0), 9.0, if sx > 0.0 { std::f32::consts::PI } else { 0.0 }, sx * -sy, BRONZE);
    curl(ui, at(9.0, 34.0), 9.0, if sy > 0.0 { -std::f32::consts::FRAC_PI_2 } else { std::f32::consts::FRAC_PI_2 }, sx * sy, BRONZE);
    draw_poly(p.x * ui.s, p.y * ui.s, 4, 13.0 * ui.s, 45.0, BRONZE);
    draw_poly(p.x * ui.s, p.y * ui.s, 4, 9.0 * ui.s, 45.0, Color::new(0.2, 0.15, 0.09, 1.0));
    draw_circle(p.x * ui.s, p.y * ui.s, 4.0 * ui.s, Color::new(0.68, 0.16, 0.1, 1.0));
    draw_circle((p.x - 1.2) * ui.s, (p.y - 1.2) * ui.s, 1.5 * ui.s, Color::new(1.0, 0.6, 0.5, 0.8));
    let _ = d;
}

/// Bronze frame: an iron outer lip, a lit bronze band, an inner groove and wrought corners.
fn ornate_border(ui: &Ui, r: Rect) {
    let o = Rect::new(r.x - 7.0, r.y - 7.0, r.w + 14.0, r.h + 14.0);
    ui.border(Rect::new(o.x - 2.0, o.y - 2.0, o.w + 4.0, o.h + 4.0), IRON);
    for (k, col) in [(0.0, Color::new(0.3, 0.23, 0.14, 1.0)), (2.0, BRONZE), (4.0, Color::new(0.36, 0.28, 0.17, 1.0))] {
        ui.border(Rect::new(o.x + k, o.y + k, o.w - 2.0 * k, o.h - 2.0 * k), col);
    }
    // Lit top and left edges, shadowed bottom and right.
    ui.rect(Rect::new(o.x + 2.0, o.y + 2.0, o.w - 4.0, 1.0), Color::new(1.0, 0.85, 0.55, 0.55));
    ui.rect(Rect::new(o.x + 2.0, o.y + 2.0, 1.0, o.h - 4.0), Color::new(1.0, 0.85, 0.55, 0.35));
    ui.border(Rect::new(r.x + 4.0, r.y + 4.0, r.w - 8.0, r.h - 8.0), Color::new(0.24, 0.19, 0.12, 0.9));
    for (x, y, sx, sy) in [(o.x, o.y, -1.0, -1.0), (o.x + o.w, o.y, 1.0, -1.0), (o.x, o.y + o.h, -1.0, 1.0), (o.x + o.w, o.y + o.h, 1.0, 1.0)] {
        corner(ui, vec2(x, y), -sx, -sy);
    }
}

/// Mask-like crest that crowns a window, as the horned crest above a menu.
fn crest(ui: &Ui, c: Vec2, k: f32) {
    let s = ui.s;
    let pt = |x: f32, y: f32| (c + vec2(x, y) * k) * s;
    // Horns sweeping outwards.
    for side in [-1.0f32, 1.0] {
        let mut prev = c + vec2(side * 10.0, 2.0) * k;
        for i in 1..14 {
            let t = i as f32 / 13.0;
            let q = c + vec2(side * (10.0 + t * 40.0), 2.0 - (t * 3.0).sin() * 12.0 + t * 6.0) * k;
            ui.line(prev, q, (6.0 * (1.0 - t) + 1.5) * k, BRONZE);
            prev = q;
        }
    }
    draw_triangle(pt(-20.0, -6.0), pt(20.0, -6.0), pt(0.0, 18.0), IRON);
    draw_triangle(pt(-17.0, -4.0), pt(17.0, -4.0), pt(0.0, 15.0), BRONZE);
    draw_triangle(pt(-20.0, -6.0), pt(20.0, -6.0), pt(0.0, -16.0), BRONZE_LIT);
    draw_triangle(pt(-11.0, -2.0), pt(-3.0, -2.0), pt(-6.0, 3.0), IRON);
    draw_triangle(pt(11.0, -2.0), pt(3.0, -2.0), pt(6.0, 3.0), IRON);
    draw_circle(c.x * s, (c.y - 9.0 * k) * s, 3.0 * k * s, Color::new(0.75, 0.15, 0.1, 1.0));
}

fn item_lines(i: &Item) -> Vec<String> {
    let mut v = vec![format!("{:?} {:?}", i.rarity, i.slot)];
    v.extend(i.mods.iter().map(|&(s, x)| s.describe(x)));
    v
}

/// A panel docked to the left or right half of the screen, full height above the
/// orbs, with a carved header plate, as the inventory and gem panels of an action RPG.
fn docked(ui: &Ui, right: bool, title: &str) -> Rect {
    let r = if crate::touch::portrait() {
        // One panel at a time across the screen, below the top bar.
        let top = crate::touch::layout().top / ui.s + 40.0;
        Rect::new(18.0, top, ui.w - 36.0, (ui.h - top - 30.0).min(640.0))
    } else {
        let w = (ui.w * 0.36).clamp(380.0, 520.0);
        Rect::new(if right { ui.w - w - 16.0 } else { 16.0 }, 100.0, w, ui.h - 182.0)
    };
    stone(ui, r);
    ornate_border(ui, r);
    let cx = r.x + r.w / 2.0;
    title_plate(ui, cx, r.y - 26.0, title);
    close_button(ui, Rect::new(r.x, r.y - 6.0, r.w, r.h));
    r
}

/// Recessed slot with an inner bevel.
fn slot_box(ui: &Ui, b: Rect, tint: Option<Color>, hover: bool) {
    ui.rect(b, Color::new(0.03, 0.03, 0.035, 1.0));
    if let Some(c) = tint {
        ui.grad(Rect::new(b.x + 2.0, b.y + 2.0, b.w - 4.0, b.h - 4.0), Color::new(c.r * 0.1, c.g * 0.1, c.b * 0.14, 1.0), Color::new(c.r * 0.26, c.g * 0.26, c.b * 0.32, 1.0));
    }
    ui.border(b, if hover { GOLD_TEXT } else { Color::new(0.22, 0.2, 0.2, 1.0) });
}

/// Drawn picture of an item, by slot, with the rarity in its gem or trim.
/// The art varies by a hash of the name so two swords do not look alike.
/// A round-bellied flask with a cork, filled to `fill` with `liquid`.
fn bottle(ui: &Ui, b: Rect, fill: f32, liquid: Color) {
    let s = ui.s;
    let cx = (b.x + b.w / 2.0) * s;
    let r = b.w * 0.36 * s;
    let cy = (b.y + b.h) * s - r - 8.0 * s;
    let neck_w = r * 0.6;
    let neck_top = (b.y + 16.0) * s;
    let rim = Color::new(0.36, 0.33, 0.3, 1.0);
    let glass = Color::new(0.11, 0.1, 0.11, 1.0);
    draw_circle(cx, cy, r + 2.0 * s, rim);
    draw_rectangle(cx - neck_w / 2.0 - 2.0 * s, neck_top, neck_w + 4.0 * s, cy - neck_top, rim);
    draw_circle(cx, cy, r, glass);
    draw_rectangle(cx - neck_w / 2.0, neck_top, neck_w, cy - neck_top, glass);
    let bottom = cy + r;
    let level = bottom - (bottom - neck_top - 2.0 * s) * fill;
    let step = 2.0 * s;
    let mut y = bottom - step;
    while y + step > level {
        let dy = y + step / 2.0 - cy;
        let half = if y > cy - r * 0.75 { (r * r - dy * dy).max(0.0).sqrt() } else { neck_w / 2.0 };
        let half = half.max(if y < cy { neck_w / 2.0 } else { 0.0 });
        let t = (bottom - y) / (bottom - neck_top);
        let k = 0.55 + t * 0.45;
        let top = y.max(level);
        draw_rectangle(cx - half + 1.0 * s, top, (half - 1.0 * s) * 2.0, y + step - top, Color::new(liquid.r * k, liquid.g * k, liquid.b * k, 1.0));
        y -= step;
    }
    draw_circle(cx - r * 0.4, cy - r * 0.35, r * 0.25, Color::new(1.0, 1.0, 1.0, 0.2));
    draw_rectangle(cx - neck_w / 2.0 - 3.0 * s, neck_top - 2.0 * s, neck_w + 6.0 * s, 4.0 * s, BRONZE);
    draw_rectangle(cx - neck_w / 2.0 + 1.0 * s, neck_top - 13.0 * s, neck_w - 2.0 * s, 12.0 * s, Color::new(0.55, 0.4, 0.25, 1.0));
}

#[derive(Clone, Copy)]
enum Ghost {
    Helm,
    Gloves,
    Boots,
    Belt,
    Shield,
    Sword,
    Chest,
    Ring,
    Amulet,
}

/// A faint outline of what belongs in an empty equipment slot.
fn slot_ghost(ui: &Ui, b: Rect, g: Ghost) {
    let s = ui.s;
    let k = b.w.min(b.h) * s / 40.0;
    let (cx, cy) = ((b.x + b.w / 2.0) * s, (b.y + b.h / 2.0) * s);
    let col = Color::new(0.5, 0.45, 0.38, 0.32);
    let p = |x: f32, y: f32| vec2(cx + x * k, cy + y * k);
    let w = 1.6 * k;
    let ln = |a: Vec2, b: Vec2| draw_line(a.x, a.y, b.x, b.y, w, col);
    let poly = |pts: &[(f32, f32)]| {
        for i in 0..pts.len() {
            let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
            ln(p(a.0, a.1), p(b.0, b.1));
        }
    };
    match g {
        Ghost::Helm => {
            poly(&[(-11.0, 8.0), (-12.0, -2.0), (-7.0, -10.0), (0.0, -12.0), (7.0, -10.0), (12.0, -2.0), (11.0, 8.0), (4.0, 8.0), (4.0, 0.0), (-4.0, 0.0), (-4.0, 8.0)]);
        }
        Ghost::Gloves => {
            poly(&[(-7.0, 12.0), (-8.0, -2.0), (-11.0, -6.0), (-9.0, -8.0), (-5.0, -4.0), (-5.0, -12.0), (-2.0, -12.0), (-1.0, -5.0), (1.0, -13.0), (4.0, -12.0), (4.0, -4.0), (7.0, -10.0), (9.0, -9.0), (8.0, 12.0)]);
        }
        Ghost::Boots => {
            poly(&[(-6.0, -12.0), (4.0, -12.0), (4.0, 4.0), (12.0, 7.0), (12.0, 12.0), (-6.0, 12.0)]);
        }
        Ghost::Belt => {
            poly(&[(-16.0, -4.0), (16.0, -4.0), (16.0, 4.0), (-16.0, 4.0)]);
            poly(&[(-4.0, -6.0), (4.0, -6.0), (4.0, 6.0), (-4.0, 6.0)]);
        }
        Ghost::Shield => {
            poly(&[(-11.0, -13.0), (11.0, -13.0), (11.0, 2.0), (0.0, 14.0), (-11.0, 2.0)]);
            ln(p(0.0, -13.0), p(0.0, 14.0));
        }
        Ghost::Sword => {
            poly(&[(-2.0, -16.0), (0.0, -19.0), (2.0, -16.0), (2.0, 8.0), (-2.0, 8.0)]);
            ln(p(-8.0, 8.0), p(8.0, 8.0));
            ln(p(0.0, 8.0), p(0.0, 16.0));
        }
        Ghost::Chest => {
            poly(&[(-6.0, -13.0), (-13.0, -10.0), (-16.0, -2.0), (-11.0, 0.0), (-10.0, 13.0), (10.0, 13.0), (11.0, 0.0), (16.0, -2.0), (13.0, -10.0), (6.0, -13.0), (0.0, -8.0)]);
        }
        Ghost::Ring => {
            draw_circle_lines(cx, cy + 2.0 * k, 9.0 * k, w, col);
            poly(&[(-3.0, -7.0), (0.0, -11.0), (3.0, -7.0)]);
        }
        Ghost::Amulet => {
            ln(p(-9.0, -12.0), p(0.0, 2.0));
            ln(p(9.0, -12.0), p(0.0, 2.0));
            poly(&[(0.0, 2.0), (5.0, 7.0), (0.0, 12.0), (-5.0, 7.0)]);
        }
    }
}

fn item_glyph(ui: &Ui, b: Rect, it: &Item) {
    let c = rarity_color(it.rarity);
    let s = ui.s;
    let k = b.w.min(b.h) * s / 40.0;
    let (cx, cy) = ((b.x + b.w / 2.0) * s, (b.y + b.h / 2.0) * s);
    let v = it.name.bytes().fold(7u32, |a, x| a.wrapping_mul(31).wrapping_add(x as u32));
    let var = crate::mesh::hash(v);
    let steel = Color::new(0.74, 0.74, 0.76, 1.0);
    let steel_dark = Color::new(0.38, 0.38, 0.42, 1.0);
    let gold = Color::new(0.86, 0.68, 0.32, 1.0);
    let gold_dark = Color::new(0.48, 0.34, 0.14, 1.0);
    let leather = Color::new(0.36, 0.22, 0.12, 1.0);
    let p = |x: f32, y: f32| vec2(cx + x * k, cy + y * k);
    let ln = |a: Vec2, b: Vec2, w: f32, col: Color| draw_line(a.x, a.y, b.x, b.y, w * k, col);
    // Soft glow of the rarity behind the item.
    if it.rarity != Rarity::Normal {
        for r in [18.0, 13.0, 8.0] {
            draw_circle(cx, cy, r * k, Color::new(c.r, c.g, c.b, 0.06));
        }
    }
    match it.slot {
        Slot::Weapon => {
            if var < 0.5 {
                // Sword: diagonal blade with a fuller, crossguard, wrapped grip and pommel.
                let (tip, base) = (p(13.0, -15.0), p(-5.0, 3.0));
                let n = vec2(1.0, 1.0).normalize() * 2.6 * k;
                draw_triangle(tip, base + n, base - n, steel);
                draw_triangle(tip, base, base - n, steel_dark);
                ln(p(11.0, -13.0), p(-3.0, 1.0), 0.8, Color::new(1.0, 1.0, 1.0, 0.6));
                ln(p(-9.0, -1.0), p(-1.0, 7.0), 3.0, gold);
                ln(p(-5.0, 3.0), p(-11.0, 9.0), 3.2, leather);
                for t in [0.25, 0.5, 0.75] {
                    let q = p(-5.0, 3.0).lerp(p(-11.0, 9.0), t);
                    ln(q + vec2(-1.2, -1.2) * k, q + vec2(1.2, 1.2) * k, 0.8, gold_dark);
                }
                draw_circle(p(-12.5, 10.5).x, p(-12.5, 10.5).y, 2.4 * k, gold);
                draw_circle(p(-12.5, 10.5).x, p(-12.5, 10.5).y, 1.2 * k, c);
            } else {
                // Axe: long haft and a crescent head.
                ln(p(-12.0, 14.0), p(8.0, -12.0), 2.6, leather);
                ln(p(-12.0, 14.0), p(-9.0, 10.0), 3.0, gold_dark);
                let hc = p(7.0, -9.0);
                for i in 0..10 {
                    let a0 = -2.2 + i as f32 * 0.22;
                    let a1 = a0 + 0.22;
                    let (o0, o1) = (hc + Vec2::from_angle(a0) * 10.0 * k, hc + Vec2::from_angle(a1) * 10.0 * k);
                    draw_triangle(hc, o0, o1, if i % 2 == 0 { steel } else { steel_dark });
                }
                draw_circle(hc.x, hc.y, 2.2 * k, c);
            }
        }
        Slot::Armour => {
            // Breastplate with pauldrons, plates and rivets.
            let plate = if var < 0.5 { steel_dark } else { Color::new(0.42, 0.3, 0.2, 1.0) };
            let hi = if var < 0.5 { steel } else { Color::new(0.6, 0.45, 0.3, 1.0) };
            draw_triangle(p(-11.0, -10.0), p(11.0, -10.0), p(0.0, 15.0), plate);
            draw_rectangle(p(-10.0, -10.0).x, p(-10.0, -10.0).y, 20.0 * k, 14.0 * k, plate);
            draw_triangle(p(-11.0, -10.0), p(0.0, -10.0), p(-6.0, 6.0), hi);
            for side in [-1.0f32, 1.0] {
                draw_ellipse(p(side * 11.0, -9.5).x, p(side * 11.0, -9.5).y, 5.5 * k, 3.2 * k, side * 20.0, hi);
                draw_ellipse(p(side * 11.0, -8.5).x, p(side * 11.0, -8.5).y, 4.4 * k, 2.2 * k, side * 20.0, plate);
            }
            draw_triangle(p(-4.0, -11.0), p(4.0, -11.0), p(0.0, -6.0), Color::new(0.05, 0.04, 0.04, 1.0));
            for y in [-2.0, 3.0, 8.0] {
                ln(p(-8.0 + y * 0.3, y), p(8.0 - y * 0.3, y), 0.8, Color::new(0.0, 0.0, 0.0, 0.5));
            }
            for (x, y) in [(-7.0, -6.0), (7.0, -6.0), (-5.0, 5.0), (5.0, 5.0)] {
                draw_circle(p(x, y).x, p(x, y).y, 0.9 * k, gold);
            }
            draw_poly(p(0.0, -1.0).x, p(0.0, -1.0).y, 4, 2.4 * k, 45.0, c);
        }
        Slot::Ring => {
            draw_circle_lines(cx, cy + 3.0 * k, 9.0 * k, 3.6 * k, gold_dark);
            draw_circle_lines(cx, cy + 3.0 * k, 9.0 * k, 2.0 * k, gold);
            // Setting and stone on top.
            draw_poly(cx, cy - 6.0 * k, 6, 5.0 * k, 0.0, gold);
            draw_poly(cx, cy - 6.0 * k, 6, 3.6 * k, 0.0, c);
            draw_circle(cx - 1.2 * k, cy - 7.2 * k, 1.1 * k, Color::new(1.0, 1.0, 1.0, 0.7));
        }
        Slot::Amulet => {
            // Chain links in a V and a teardrop pendant.
            for side in [-1.0f32, 1.0] {
                for i in 0..6 {
                    let t = i as f32 / 5.0;
                    let q = p(side * (12.0 - t * 11.0), -14.0 + t * 12.0);
                    draw_circle_lines(q.x, q.y, 1.3 * k, 0.7 * k, gold);
                }
            }
            draw_circle(p(0.0, 7.0).x, p(0.0, 7.0).y, 6.0 * k, gold);
            draw_triangle(p(-5.5, 5.0), p(5.5, 5.0), p(0.0, -3.0), gold);
            draw_circle(p(0.0, 7.0).x, p(0.0, 7.0).y, 4.2 * k, c);
            draw_triangle(p(-3.8, 5.6), p(3.8, 5.6), p(0.0, 0.0), c);
            draw_circle(p(-1.5, 5.5).x, p(-1.5, 5.5).y, 1.3 * k, Color::new(1.0, 1.0, 1.0, 0.7));
        }
    }
}

fn item_tip(ui: &Ui, it: &Item, compare: Option<&Option<Item>>) {
    let mut lines = item_lines(it);
    lines.push(format!("Sells for {} gold", crate::sim::sell_price(it)));
    if let Some(old) = compare {
        lines.push("--- equipped ---".into());
        match old {
            Some(o) => {
                lines.push(o.name.clone());
                lines.extend(o.mods.iter().map(|&(s, x)| s.describe(x)));
            }
            None => lines.push("nothing".into()),
        }
    }
    ui.tooltip(&it.name, rarity_color(it.rarity), &lines);
}

thread_local! {
    /// Backpack slot picked by a tap on a touch screen.
    static PICKED: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) };
}

/// Picks a backpack slot as if tapped (screenshot staging).
pub fn pick(i: usize) {
    PICKED.with(|c| c.set(Some(i)));
}

pub fn inventory(ui: &Ui, g: &mut Game) {
    let r = docked(ui, true, "Inventory");
    let mut tip: Option<(Item, Option<Option<Item>>)> = None;
    // Paper doll: weapon on the left, body in the middle, jewellery on the right.
    let cx = r.x + r.w / 2.0;
    let cell = ((r.w - 28.0) / 12.0).floor().min(38.0);
    let top = r.y + 30.0;
    let doll = [
        Rect::new(cx - 150.0, top + 20.0, 2.0 * cell, 4.0 * cell), // weapon
        Rect::new(cx - cell, top + 10.0 + cell * 1.2, 2.0 * cell, 3.0 * cell), // armour
        Rect::new(cx + cell + 22.0, top + 10.0 + cell * 2.4, cell, cell), // ring
        Rect::new(cx + cell + 22.0, top + 10.0 + cell * 1.1, cell, cell), // amulet
    ];
    // Empty helmet, gloves, boots and belt slots frame the doll as decoration.
    for b in [
        Rect::new(cx - cell, top + 6.0, 2.0 * cell, cell * 1.1),
        Rect::new(cx - 150.0, top + 30.0 + 4.0 * cell, 2.0 * cell, 2.0 * cell),
        Rect::new(cx + 100.0, top + 30.0 + 4.0 * cell, 2.0 * cell, 2.0 * cell),
        Rect::new(cx - cell, top + 18.0 + 4.2 * cell, 2.0 * cell, cell * 0.8),
        Rect::new(cx + 100.0, top + 20.0, 2.0 * cell, 4.0 * cell),
    ]
    .into_iter()
    .zip([Ghost::Helm, Ghost::Gloves, Ghost::Boots, Ghost::Belt, Ghost::Shield])
    {
        slot_box(ui, b.0, None, false);
        slot_ghost(ui, b.0, b.1);
    }
    for (k, b) in doll.iter().enumerate() {
        let item = g.player.equipped[k].clone();
        let over = b.contains(ui.mouse);
        slot_box(ui, *b, item.as_ref().map(|i| rarity_color(i.rarity)), over);
        match &item {
            Some(it) => {
                item_glyph(ui, *b, it);
                if over { tip = Some((it.clone(), None)); }
            }
            None => slot_ghost(ui, *b, [Ghost::Sword, Ghost::Chest, Ghost::Ring, Ghost::Amulet][k.min(3)]),
        }
    }
    // Flask belt, between the boots and gloves, kept clear of the backpack.
    let fy = top + 18.0 + 5.1 * cell;
    let grid_top = r.y + r.h - 5.0 * cell - 44.0;
    let fh = (grid_top - 8.0 - fy).min(cell * 1.8);
    for (i, fill) in g.player.flasks.iter().enumerate() {
        let b = Rect::new(cx - cell * 1.1 + i as f32 * cell * 1.2, fy, cell, fh);
        slot_box(ui, b, None, false);
        let col = if i == 0 { Color::new(0.84, 0.14, 0.1, 1.0) } else { Color::new(0.16, 0.36, 0.88, 1.0) };
        bottle(ui, b, (fill / 3.0).clamp(0.0, 1.0), col);
    }
    // Backpack grid, 12 by 5.
    let gx = r.x + (r.w - 12.0 * cell) / 2.0;
    let gy = r.y + r.h - 5.0 * cell - 44.0;
    let mut equip = None;
    let mut discard = None;
    // With touch there is no hover or right button: a tap picks an item (showing
    // its tooltip) and buttons in the footer equip or discard it.
    let touch = crate::touch::enabled();
    let mut picked = PICKED.with(|c| c.get()).filter(|&i| i < g.player.inventory.len());
    for i in 0..crate::sim::INVENTORY_SIZE {
        let b = Rect::new(gx + (i % 12) as f32 * cell, gy + (i / 12) as f32 * cell, cell - 1.0, cell - 1.0);
        let item = g.player.inventory.get(i);
        let over = b.contains(ui.mouse);
        ui.rect(b, Color::new(0.035, 0.04, 0.055, 1.0));
        if let Some(it) = item {
            let rc = rarity_color(it.rarity);
            ui.grad(Rect::new(b.x + 1.0, b.y + 1.0, b.w - 2.0, b.h - 2.0), Color::new(0.03, 0.04, 0.07, 1.0), Color::new(rc.r * 0.16, rc.g * 0.16, rc.b * 0.2 + 0.04, 1.0));
            item_glyph(ui, b, it);
            if touch {
                if over && ui.left {
                    picked = if picked == Some(i) { None } else { Some(i) };
                }
            } else if over {
                let k = SLOTS.iter().position(|&s| s == it.slot).unwrap_or(0);
                tip = Some((it.clone(), Some(g.player.equipped[k].clone())));
                if ui.left { equip = Some(i); }
                if ui.right { discard = Some(i); }
            }
        }
        let lit = if touch { picked == Some(i) } else { over && item.is_some() };
        ui.border(b, if lit { GOLD_TEXT } else { Color::new(0.12, 0.13, 0.16, 1.0) });
    }
    ui.text(&format!("{} gold", g.gold), gx, r.y + r.h - 16.0, 16.0, GOLD_TEXT);
    if touch {
        match picked.and_then(|i| g.player.inventory.get(i).map(|it| (i, it))) {
            Some((i, it)) => {
                let k = SLOTS.iter().position(|&s| s == it.slot).unwrap_or(0);
                tip = Some((it.clone(), Some(g.player.equipped[k].clone())));
                let bw = 92.0;
                let by = r.y + r.h - 38.0;
                if ui.button(Rect::new(r.x + r.w - 2.0 * bw - 22.0, by, bw, 28.0), "Equip") {
                    equip = Some(i);
                }
                if ui.button(Rect::new(r.x + r.w - bw - 12.0, by, bw, 28.0), "Discard") {
                    discard = Some(i);
                }
            }
            None => {
                let hint = "Tap an item to inspect it";
                ui.text(hint, r.x + r.w - ui.width(hint, 15.0) - 14.0, r.y + r.h - 16.0, 15.0, DIM);
            }
        }
        if equip.is_some() || discard.is_some() {
            picked = None;
        }
        PICKED.with(|c| c.set(picked));
    } else {
        let hint = "LMB equip  ·  RMB discard";
        ui.text(hint, r.x + r.w - ui.width(hint, 15.0) - 14.0, r.y + r.h - 16.0, 15.0, DIM);
    }
    if let Some((it, cmp)) = tip {
        // A tapped item's tooltip stands over the backpack, not under the finger.
        let anchored = Ui { mouse: vec2(r.x + 4.0, gy - 6.0), ..*ui };
        item_tip(if touch { &anchored } else { ui }, &it, cmp.as_ref());
    }
    if let Some(i) = equip {
        g.equip(i);
    }
    if let Some(i) = discard {
        g.player.inventory.remove(i);
    }
}

/// Socket gem orb: green for supports, red ring for the active skill.
fn gem_orb(ui: &Ui, x: f32, y: f32, filled: Option<Color>, hover: bool) {
    let s = ui.s;
    let (x, y) = (x * s, y * s);
    // Bronze setting with a lit upper rim, then a dark recess.
    draw_circle(x, y, 14.5 * s, Color::new(0.04, 0.03, 0.02, 1.0));
    draw_circle(x, y, 13.0 * s, if hover { GOLD_TEXT } else { Color::new(0.5, 0.4, 0.22, 1.0) });
    draw_circle(x, y - 1.0 * s, 11.5 * s, Color::new(0.72, 0.58, 0.32, 1.0));
    draw_circle(x, y, 10.5 * s, Color::new(0.03, 0.03, 0.03, 1.0));
    match filled {
        Some(c) => {
            // A cut gem: dark crown, lighter table facet, a bright glint.
            let dark = Color::new(c.r * 0.4, c.g * 0.4, c.b * 0.4, 1.0);
            let light = Color::new((c.r * 1.3).min(1.0), (c.g * 1.3).min(1.0), (c.b * 1.3).min(1.0), 1.0);
            draw_poly(x, y, 8, 9.5 * s, 22.5, dark);
            draw_poly(x, y - 0.5 * s, 8, 8.0 * s, 22.5, c);
            draw_poly(x - 0.8 * s, y - 1.5 * s, 8, 4.5 * s, 22.5, light);
            for a in 0..8 {
                let t = (a as f32 * 45.0 + 22.5).to_radians();
                let (u, v) = (t.cos(), t.sin());
                draw_line(x + u * 4.5 * s, y + v * 4.5 * s, x + u * 9.0 * s, y + v * 9.0 * s, 0.8 * s, Color::new(dark.r, dark.g, dark.b, 0.6));
            }
            draw_circle(x - 3.0 * s, y - 3.5 * s, 1.8 * s, Color::new(1.0, 1.0, 1.0, 0.85));
            draw_circle(x, y, 13.0 * s, Color::new(c.r, c.g, c.b, if hover { 0.25 } else { 0.1 }));
        }
        None => {
            // Empty: a shallow bowl catching a little light at the bottom.
            draw_circle(x, y + 1.5 * s, 8.0 * s, Color::new(0.09, 0.08, 0.07, 1.0));
            draw_circle(x, y - 1.0 * s, 7.5 * s, Color::new(0.03, 0.03, 0.03, 1.0));
        }
    }
}

pub fn gems(ui: &Ui, g: &mut Game, selected: &mut Option<usize>) {
    let r = docked(ui, false, "Skill Gems");
    let mut action = None;
    let mut tip: Option<(String, String)> = None;
    let green = Color::new(0.3, 0.8, 0.3, 1.0);
    for k in 0..4 {
        let y = r.y + 40.0 + k as f32 * 74.0;
        let row = Rect::new(r.x + 12.0, y, r.w - 24.0, 64.0);
        ui.rect(row, Color::new(0.0, 0.0, 0.0, 0.25));
        // Item column on the left, as the gear that holds the gems.
        let holder = Rect::new(r.x + 18.0, y + 6.0, 40.0, 52.0);
        slot_box(ui, holder, Some(Color::new(0.2, 0.3, 0.8, 1.0)), false);
        skill_icon(ui, k, Rect::new(holder.x + 2.0, holder.y + 8.0, 36.0, 36.0));
        // Active gem, linked to its supports.
        let ax = r.x + 90.0;
        let cy = y + 32.0;
        let links = 2;
        for j in 0..links {
            let x0 = ax + j as f32 * 44.0;
            ui.rect(Rect::new(x0 + 12.0, cy - 4.0, 20.0, 8.0), Color::new(0.06, 0.05, 0.03, 1.0));
            ui.grad(Rect::new(x0 + 12.0, cy - 3.0, 20.0, 6.0), Color::new(0.86, 0.7, 0.4, 1.0), Color::new(0.45, 0.33, 0.16, 1.0));
        }
        gem_orb(ui, ax, cy, Some(Color::new(0.85, 0.2, 0.15, 1.0)), false);
        if Rect::new(ax - 14.0, cy - 14.0, 28.0, 28.0).contains(ui.mouse) {
            tip = Some((SKILLS[k].name.to_string(), format!("Cooldown {:.1}s", SKILLS[k].cooldown)));
        }
        for j in 0..2 {
            let x = ax + 44.0 * (j + 1) as f32;
            let b = Rect::new(x - 14.0, cy - 14.0, 28.0, 28.0);
            let over = b.contains(ui.mouse);
            let gem = g.player.sockets[k][j];
            gem_orb(ui, x, cy, gem.map(|_| green), over);
            if over {
                if let Some(s) = gem { tip = Some((s.name().into(), s.text().into())); }
                if ui.left { action = Some((k, j)); }
            }
        }
        ui.text(SKILLS[k].name, ax + 150.0, cy - 4.0, 17.0, WHITE);
        let sup: Vec<&str> = g.player.sockets[k].iter().flatten().map(|s| s.name()).collect();
        ui.text(&if sup.is_empty() { "no supports".to_string() } else { sup.join(", ") }, ax + 150.0, cy + 16.0, 14.0, DIM);
    }
    let sy = r.y + 40.0 + 4.0 * 74.0 + 14.0;
    ui.text("SPARE SUPPORT GEMS", r.x + 18.0, sy + 14.0, 16.0, GOLD_TEXT);
    if g.player.gems.is_empty() {
        ui.text("none yet - slay rare monsters", r.x + 18.0, sy + 40.0, 15.0, DIM);
    }
    for (i, s) in g.player.gems.iter().enumerate() {
        let b = Rect::new(r.x + 18.0 + (i % 2) as f32 * ((r.w - 44.0) / 2.0 + 8.0), sy + 26.0 + (i / 2) as f32 * 40.0, (r.w - 44.0) / 2.0, 34.0);
        let over = b.contains(ui.mouse);
        slot_box(ui, b, Some(green), over || *selected == Some(i));
        if *selected == Some(i) { ui.border(b, WHITE); }
        gem_orb(ui, b.x + 18.0, b.y + 17.0, Some(green), false);
        ui.text(s.name(), b.x + 38.0, b.y + 23.0, 15.0, WHITE);
        if over {
            tip = Some((s.name().into(), s.text().into()));
            if ui.left { *selected = Some(i); }
        }
    }
    ui.text(if crate::touch::enabled() { "Pick a gem, then tap a socket." } else { "Pick a gem, then click a socket." }, r.x + 18.0, r.y + r.h - 16.0, 15.0, DIM);
    if let Some((t, l)) = tip {
        ui.tooltip(&t, Color::new(0.3, 0.86, 0.75, 1.0), &[l]);
    }
    if let Some((k, j)) = action {
        let pick = selected.take().or(if g.player.sockets[k][j].is_none() {
            g.player.gems.iter().position(|s| s.fits(k))
        } else {
            None
        });
        if pick.map_or(true, |i| g.player.gems.get(i).is_some_and(|s| s.fits(k))) {
            g.toggle_socket(k, j, pick);
        }
    }
}

thread_local! {
    /// Passive node picked by a first tap on a touch screen.
    static PASSIVE_PICK: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) };
}

/// Picks a passive node as if tapped once (screenshot staging).
pub fn pick_passive(i: usize) {
    PASSIVE_PICK.with(|c| c.set(Some(i)));
}

pub fn passives(ui: &Ui, g: &mut Game) {
    // On a phone the tree stands upright (axes swapped) and fills the screen,
    // so the nodes are big enough to tap.
    let tall = crate::touch::portrait();
    let (w, h) = if tall { (440.0, 760.0) } else { (760.0, 480.0) };
    let ui = &if tall { ui.fill(w, h) } else { ui.fit_short(w, h) };
    let r = window(ui, w, h, &match g.player.points { 0 => "Passive Tree".to_string(), 1 => "Passive Tree  ·  1 point".to_string(), n => format!("Passive Tree  ·  {} points", n) });
    let c = vec2(r.x + r.w / 2.0, r.y + r.h / 2.0 + 10.0);
    let at = |i: usize| if tall { c + vec2(TREE[i].pos.1 * 118.0, TREE[i].pos.0 * 104.0) } else { c + vec2(TREE[i].pos.0 * 108.0, TREE[i].pos.1 * 100.0) };
    let sc = ui.s;
    let time = get_time() as f32;
    // A dim starfield and faint orbits behind the tree.
    let cs = c * sc;
    for k in 0..6 {
        let rad = (60.0 + k as f32 * 55.0) * sc;
        draw_circle_lines(cs.x, cs.y, rad, 1.0 * sc, Color::new(0.55, 0.45, 0.3, 0.07));
    }
    for k in 0..80u32 {
        let p = vec2(r.x + 20.0 + crate::mesh::hash(k * 3 + 11) * (r.w - 40.0), r.y + 60.0 + crate::mesh::hash(k * 3 + 12) * (r.h - 80.0));
        let tw = 0.3 + 0.3 * (time * 1.3 + k as f32).sin().abs();
        draw_circle(p.x * sc, p.y * sc, (0.8 + crate::mesh::hash(k + 400)) * sc, Color::new(0.9, 0.85, 0.7, tw * 0.5));
    }
    draw_circle(cs.x, cs.y, 90.0 * sc, Color::new(0.9, 0.6, 0.25, 0.05));
    let notable = |i: usize| i != 0 && TREE[i].links.len() == 1;
    for i in 0..TREE.len() {
        for &l in TREE[i].links {
            let (a, b) = (at(i) * sc, at(l) * sc);
            let (ai, bi) = (g.player.passives[i], g.player.passives[l]);
            draw_line(a.x, a.y, b.x, b.y, 7.0 * sc, Color::new(0.05, 0.04, 0.03, 1.0));
            if ai && bi {
                draw_line(a.x, a.y, b.x, b.y, 8.0 * sc, Color::new(1.0, 0.7, 0.3, 0.18));
                draw_line(a.x, a.y, b.x, b.y, 3.5 * sc, Color::new(0.98, 0.82, 0.48, 1.0));
            } else if ai || bi {
                draw_line(a.x, a.y, b.x, b.y, 3.0 * sc, Color::new(0.62, 0.5, 0.3, 0.9));
            } else {
                draw_line(a.x, a.y, b.x, b.y, 3.0 * sc, Color::new(0.3, 0.26, 0.22, 1.0));
            }
        }
    }
    let mut tip = None;
    let mut take = None;
    let touch = crate::touch::enabled();
    let mut picked = PASSIVE_PICK.with(|c| c.get());
    let bronze = Color::new(0.62, 0.48, 0.28, 1.0);
    for i in 0..TREE.len() {
        let p = at(i);
        let q = p * sc;
        let on = g.player.passives[i];
        let open = !on && g.player.points > 0 && can_allocate(&g.player.passives, i);
        let rad = if i == 0 { 26.0 } else if notable(i) { 23.0 } else { 16.0 };
        let hover = p.distance(ui.mouse) < rad + 4.0;
        let lit = if touch { picked == Some(i) } else { hover };
        if on {
            draw_circle(q.x, q.y, (rad + 10.0) * sc, Color::new(1.0, 0.7, 0.3, 0.14));
        }
        if open {
            let pulse = 0.5 + 0.5 * (time * 3.0).sin();
            draw_circle_lines(q.x, q.y, (rad + 6.0 + pulse * 2.0) * sc, 2.0 * sc, Color::new(0.6, 0.9, 0.5, 0.4 + pulse * 0.4));
        }
        // Frame: notables get spikes and a double ring; the start node rays.
        if i == 0 {
            for k in 0..12 {
                let a = k as f32 / 12.0 * std::f32::consts::TAU + time * 0.1;
                let d = Vec2::from_angle(a);
                let side = d.perp() * 4.0 * sc;
                draw_triangle(q + side, q - side, q + d * (rad + 12.0) * sc, Color::new(0.85, 0.65, 0.3, 0.8));
            }
        } else if notable(i) {
            for k in 0..4 {
                let d = Vec2::from_angle(k as f32 * std::f32::consts::FRAC_PI_2 + std::f32::consts::FRAC_PI_4);
                let side = d.perp() * 6.0 * sc;
                draw_triangle(q + side, q - side, q + d * (rad + 9.0) * sc, bronze);
            }
        }
        draw_circle(q.x, q.y, (rad + 3.0) * sc, Color::new(0.06, 0.05, 0.04, 1.0));
        draw_circle_lines(q.x, q.y, (rad + 2.0) * sc, 3.0 * sc, if on || lit { Color::new(0.95, 0.78, 0.42, 1.0) } else { bronze });
        if notable(i) || i == 0 {
            draw_circle_lines(q.x, q.y, (rad - 3.0) * sc, 1.2 * sc, Color::new(0.4, 0.3, 0.18, 1.0));
        }
        // Face: lit gold when taken, a muted gem otherwise.
        let (face, hi) = if on {
            (Color::new(0.85, 0.55, 0.2, 1.0), Color::new(1.0, 0.9, 0.6, 1.0))
        } else if open {
            (Color::new(0.24, 0.32, 0.2, 1.0), Color::new(0.45, 0.6, 0.38, 1.0))
        } else {
            (Color::new(0.16, 0.14, 0.13, 1.0), Color::new(0.3, 0.27, 0.24, 1.0))
        };
        draw_circle(q.x, q.y, (rad - 5.0) * sc, face);
        draw_circle(q.x - (rad * 0.25) * sc, q.y - (rad * 0.25) * sc, (rad * 0.32) * sc, Color::new(hi.r, hi.g, hi.b, 0.55));
        let size = if notable(i) || i == 0 { 17.0 } else { 15.0 };
        let col = if on { GOLD_TEXT } else if open { Color::new(0.75, 0.9, 0.7, 1.0) } else { DIM };
        // Names sit on a dark tab so links never run through them, kept inside the window.
        let nw = ui.width(TREE[i].name, size);
        let nx = p.x.clamp(r.x + nw / 2.0 + 14.0, r.x + r.w - nw / 2.0 - 14.0);
        let ny = if TREE[i].pos.1 < -1.5 { p.y - rad - 12.0 } else { p.y + rad + 22.0 };
        ui.rect(Rect::new(nx - nw / 2.0 - 4.0, ny - size * 0.85, nw + 8.0, size * 1.1), Color::new(0.05, 0.04, 0.03, 0.75));
        ui.shadowed(TREE[i].name, nx, ny, size, col);
        if touch {
            // First tap reads the node, a second tap on it takes it.
            if hover && ui.left {
                if picked == Some(i) {
                    take = Some(i);
                } else {
                    picked = Some(i);
                }
            }
        } else if hover {
            tip = Some(i);
            if ui.left {
                take = Some(i);
            }
        }
    }
    if touch {
        if take.is_some() {
            picked = None;
        }
        tip = picked;
        PASSIVE_PICK.with(|c| c.set(picked));
    }
    if let Some(i) = tip {
        let mut lines = vec![if i == 0 { "Starting point".into() } else { TREE[i].stat.describe(TREE[i].value) }];
        if touch && !g.player.passives[i] && g.player.points > 0 && can_allocate(&g.player.passives, i) {
            lines.push("--- tap again to allocate ---".into());
        }
        let anchored = Ui { mouse: at(i) - vec2(60.0, 30.0), ..*ui };
        (if touch { &anchored } else { ui }).tooltip(TREE[i].name, GOLD_TEXT, &lines);
    }
    if let Some(i) = take {
        g.allocate(i);
    }
}

/// Bust of the armoured hero: cloak, pauldrons, helm with a visor slit and crest,
/// drawn into an 84 x 60 frame.
fn hero_bust(ui: &Ui, pr: Rect) {
            let s = ui.s;
            let q = |x: f32, y: f32| vec2(pr.x + x, pr.y + y) * s;
            let steel = Color::new(0.7, 0.71, 0.74, 1.0);
            let steel_d = Color::new(0.4, 0.41, 0.46, 1.0);
            let red = Color::new(0.55, 0.12, 0.1, 1.0);
            // Warm firelight behind.
            draw_circle(q(42.0, 30.0).x, q(42.0, 30.0).y, 26.0 * s, Color::new(1.0, 0.5, 0.2, 0.12));
            draw_triangle(q(8.0, 60.0), q(76.0, 60.0), q(42.0, 30.0), red);
            draw_rectangle(q(24.0, 40.0).x, q(24.0, 40.0).y, 36.0 * s, 20.0 * s, Color::new(0.5, 0.5, 0.54, 1.0));
            draw_triangle(q(30.0, 40.0), q(54.0, 40.0), q(42.0, 58.0), steel);
            for x in [22.0f32, 62.0] {
                draw_ellipse(q(x, 41.0).x, q(x, 41.0).y, 12.0 * s, 7.0 * s, 0.0, steel);
                draw_ellipse(q(x, 43.0).x, q(x, 43.0).y, 10.0 * s, 4.5 * s, 0.0, steel_d);
            }
            draw_rectangle(q(34.0, 30.0).x, q(34.0, 30.0).y, 16.0 * s, 8.0 * s, steel_d);
            draw_circle(q(42.0, 21.0).x, q(42.0, 21.0).y, 12.0 * s, steel);
            draw_rectangle(q(30.0, 21.0).x, q(30.0, 21.0).y, 24.0 * s, 10.0 * s, steel);
            draw_rectangle(q(33.0, 20.0).x, q(33.0, 20.0).y, 18.0 * s, 2.5 * s, Color::new(0.05, 0.04, 0.04, 1.0));
            draw_rectangle(q(41.0, 20.0).x, q(41.0, 20.0).y, 2.0 * s, 10.0 * s, Color::new(0.05, 0.04, 0.04, 1.0));
            draw_triangle(q(36.0, 10.0), q(48.0, 10.0), q(42.0, 0.5), Color::new(0.75, 0.14, 0.1, 1.0));
            draw_rectangle(q(39.0, 3.0).x, q(39.0, 3.0).y, 6.0 * s, 8.0 * s, Color::new(0.75, 0.14, 0.1, 1.0));
        }

pub fn character(ui: &Ui, g: &Game) {
    let p = &g.player;
    let s = p.stats();
    let r = window(ui, 440.0, 560.0, "Character");
    // Header: portrait, name and class, experience bar.
    let pr = Rect::new(r.x + 26.0, r.y + 56.0, 84.0, 60.0);
    ui.rect(pr, Color::new(0.22, 0.07, 0.05, 1.0));
    hero_bust(ui, pr);
    ui.border(pr, Color::new(0.62, 0.48, 0.28, 1.0));
    ui.text(&hero_name(HERO.with(|c| c.get())), pr.x + 100.0, pr.y + 22.0, 24.0, GOLD_TEXT);
    ui.text(&format!("Level {} Exile", p.level), pr.x + 100.0, pr.y + 46.0, 18.0, DIM);
    let xb = Rect::new(r.x + 26.0, pr.y + 72.0, r.w - 52.0, 10.0);
    ui.rect(xb, Color::new(0.04, 0.04, 0.05, 1.0));
    let frac = (p.xp as f32 / p.xp_needed().max(1) as f32).clamp(0.0, 1.0);
    ui.grad(Rect::new(xb.x, xb.y, xb.w * frac, xb.h), Color::new(0.95, 0.85, 0.5, 1.0), Color::new(0.6, 0.45, 0.15, 1.0));
    ui.border(xb, Color::new(0.4, 0.32, 0.2, 1.0));
    ui.centered(&format!("{} / {} experience", p.xp, p.xp_needed()), xb.x + xb.w / 2.0, xb.y + 28.0, 15.0, DIM);
    let red = Color::new(0.95, 0.4, 0.35, 1.0);
    let blue = Color::new(0.5, 0.65, 1.0, 1.0);
    let sections: [(&str, Vec<(&str, String, Color)>); 3] = [
        ("Offence", vec![
            ("Damage", format!("{:.0}%", s.damage * 100.0), WHITE),
            ("Critical strike chance", format!("{:.1}%", s.crit), WHITE),
            ("Area of effect", format!("{:.0}%", s.area * 100.0), WHITE),
        ]),
        ("Defence", vec![
            ("Life", format!("{:.0} / {:.0}", p.hp, s.max_hp), red),
            ("Armour", format!("{:.0}", s.armour), WHITE),
            ("Life leech", format!("{:.0}%", s.leech), red),
        ]),
        ("Resources", vec![
            ("Mana", format!("{:.0} / {:.0}", p.mana, s.max_mana), blue),
            ("Mana regeneration", format!("{:.1} /s", s.mana_regen), blue),
            ("Movement speed", format!("{:.2}", s.speed), WHITE),
            ("Unspent passives", p.points.to_string(), GOLD_TEXT),
        ]),
    ];
    let mut y = xb.y + 60.0;
    for (title, rows) in sections.iter() {
        // Section header between two gold rules.
        let tw = ui.width(title, 18.0);
        let cx = r.x + r.w / 2.0;
        ui.rect(Rect::new(r.x + 26.0, y - 6.0, cx - tw / 2.0 - 12.0 - (r.x + 26.0), 1.0), Color::new(0.62, 0.48, 0.28, 0.8));
        ui.rect(Rect::new(cx + tw / 2.0 + 12.0, y - 6.0, r.x + r.w - 26.0 - (cx + tw / 2.0 + 12.0), 1.0), Color::new(0.62, 0.48, 0.28, 0.8));
        ui.centered(title, cx, y, 18.0, GOLD_TEXT);
        y += 14.0;
        for (k, (name, value, col)) in rows.iter().enumerate() {
            let row = Rect::new(r.x + 26.0, y, r.w - 52.0, 26.0);
            if k % 2 == 0 {
                ui.rect(row, Color::new(1.0, 1.0, 1.0, 0.03));
            }
            ui.text(name, row.x + 8.0, row.y + 19.0, 17.0, DIM);
            ui.text(value, row.x + row.w - ui.width(value, 17.0) - 8.0, row.y + 19.0, 17.0, *col);
            y += 26.0;
        }
        y += 26.0;
    }
}

pub fn help(ui: &Ui) -> bool {
    let r = frame(ui, if crate::touch::enabled() { 600.0 } else { 680.0 }, 486.0, "ASHEN EXILE");
    let touch_lines = [
        "Left thumb      move: the stick appears where you touch",
        "Big button      attack the nearest enemy (hold)",
        "                       nothing near: pick up loot, talk in camp",
        "Fire / Frost / Leap   skills, aimed at the nearest enemy",
        "Small button     dodge roll - no damage while rolling",
        "Red / blue        life and mana flasks",
        "Tap the ground  walk there;  tap loot to pick it up",
        if crate::touch::portrait() { "Top bar             bag, gems, passives, map, pause" } else { "Corners             bag, gems, map, pause" },
        "Pause menu       town portal, character, party",
        "",
        "Red shapes on the ground are about to hurt: get out.",
        "Camp: walk up to the stash, trader or waypoint.",
    ];
    if crate::touch::enabled() {
        for (i, l) in touch_lines.iter().enumerate() {
            columns(ui, l, r.x + 36.0, r.x + 220.0, r.y + 82.0 + i as f32 * 27.0, 19.0);
        }
        return ui.button(Rect::new(ui.w / 2.0 - 100.0, r.y + r.h - 68.0, 200.0, 44.0), "Enter");
    }
    let keys = [
        ("WASD / LMB", "Move, attack (hold to repeat)"),
        ("RMB", "Fireball"),
        ("Q", "Frost Nova (chills)"),
        ("E", "Leap Slam to the cursor"),
        ("Space / MMB", "Dodge roll: no damage while rolling"),
        ("1 / 2", "Life and mana flasks (kills refill)"),
        ("I G P C O", "Bag, gems, passives, hero, party"),
        ("Tab / U / T", "Map overlay, world map, town portal"),
        ("H / M / Esc", "Help, mute, pause menu"),
    ];
    for (i, (k, d)) in keys.iter().enumerate() {
        let y = r.y + 84.0 + i as f32 * 27.0;
        keycaps(ui, k, r.x + 40.0, y);
        ui.text(d, r.x + 250.0, y, 19.0, WHITE);
    }
    let y = r.y + 84.0 + keys.len() as f32 * 27.0 + 18.0;
    ui.text("Red shapes on the ground are about to hurt: get out.", r.x + 40.0, y, 18.0, DIM);
    ui.text("Camp: click the stash, trader or waypoint to use them.", r.x + 40.0, y + 25.0, 18.0, DIM);
    ui.button(Rect::new(ui.w / 2.0 - 100.0, r.y + r.h - 68.0, 200.0, 44.0), "Enter")
}

/// A help line split at its first run of spaces into a gold key and a description.
fn columns(ui: &Ui, l: &str, x0: f32, x1: f32, y: f32, size: f32) {
    let t = l.trim_start();
    match t.find("  ") {
        Some(i) if !l.starts_with(' ') => {
            ui.text(&t[..i], x0, y, size, GOLD_TEXT);
            ui.text(t[i..].trim(), x1, y, size, WHITE);
        }
        _ if l.starts_with(' ') => ui.text(t, x1, y, size, WHITE),
        _ => ui.text(t, x0, y, size, DIM),
    }
}

/// Returns (retry area, new character).
pub fn death(ui: &Ui, g: &Game) -> (bool, bool) {
    // A blood-dark wash over the world and a broad band across the middle.
    ui.rect(Rect::new(0.0, 0.0, ui.w, ui.h), Color::new(0.12, 0.0, 0.0, 0.45));
    // The title sits high and the buttons low, leaving the fallen hero in view.
    let cy = ui.h * 0.25;
    let band = Rect::new(0.0, cy - 110.0, ui.w, 220.0);
    ui.grad(Rect::new(0.0, band.y, ui.w, band.h / 2.0), Color::new(0.0, 0.0, 0.0, 0.0), Color::new(0.03, 0.0, 0.0, 0.85));
    ui.grad(Rect::new(0.0, cy, ui.w, band.h / 2.0), Color::new(0.03, 0.0, 0.0, 0.85), Color::new(0.0, 0.0, 0.0, 0.0));
    let red = Color::new(0.78, 0.1, 0.08, 1.0);
    let title = "You Have Died";
    ui.centered(title, ui.w / 2.0 + 2.0, cy - 8.0 + 2.0, 64.0, BLACK);
    ui.centered(title, ui.w / 2.0, cy - 8.0, 64.0, red);
    // Ornamental rules either side of the subtitle.
    let half = 260.0f32.min(ui.w * 0.4);
    for side in [-1.0f32, 1.0] {
        let x0 = ui.w / 2.0 + side * 70.0;
        let x1 = ui.w / 2.0 + side * half;
        ui.rect(Rect::new(x0.min(x1), cy + 26.0, (x1 - x0).abs(), 1.5), Color::new(0.6, 0.18, 0.12, 0.9));
    }
    ui.centered(&format!("{}", crate::hud::area_name(g.area)), ui.w / 2.0, cy + 34.0, 22.0, GOLD_TEXT);
    ui.centered(&format!("Level {}   ·   {} kills", g.player.level, g.kills), ui.w / 2.0, cy + 64.0, 18.0, DIM);
    let bw = 280.0;
    let by = (ui.h * 0.66).max(cy + 110.0);
    let a = ui.button(Rect::new(ui.w / 2.0 - bw / 2.0, by, bw, 46.0), if crate::touch::enabled() { "Resurrect" } else { "Resurrect (R)" });
    let b = ui.button(Rect::new(ui.w / 2.0 - bw / 2.0, by + 56.0, bw, 40.0), "New character");
    (a, b)
}

pub enum PauseChoice {
    Resume,
    Help,
    Options,
    CharacterSelect,
    Portal,
    Character,
    Party,
}

/// Pause menu. `confirm` asks twice before wiping the character.
pub fn pause(ui: &Ui, g: &Game) -> Option<PauseChoice> {
    // Phones have no T key, so the town portal is a menu entry for them.
    let portal = crate::touch::enabled() && !g.dead;
    // Touch adds two entries: beside the others when wide, below them when upright.
    let wide = portal && !crate::touch::portrait();
    let r = window(ui, if wide { 640.0 } else { 420.0 }, if portal && !wide { 514.0 } else { 340.0 }, "PAUSED");
    ui.centered(&format!("Level {}  ·  {}  ·  {} kills", g.player.level, crate::hud::area_name(g.area), g.kills), ui.w / 2.0, r.y + 70.0, 19.0, DIM);
    // Touch: a second column for what keys reach on a keyboard (sheet, portal).
    let x = if wide { r.x + 30.0 } else { r.x + 70.0 };
    let mut out = None;
    if ui.button(Rect::new(x, r.y + 96.0, 280.0, 46.0), if crate::touch::enabled() { "Resume" } else { "Resume (Esc)" }) {
        out = Some(PauseChoice::Resume);
    }
    if ui.button(Rect::new(x, r.y + 154.0, 280.0, 46.0), "Controls") {
        out = Some(PauseChoice::Help);
    }
    if ui.button(Rect::new(x, r.y + 212.0, 280.0, 46.0), "Options") {
        out = Some(PauseChoice::Options);
    }
    if ui.button(Rect::new(x, r.y + 270.0, 280.0, 46.0), "Character Selection") {
        out = Some(PauseChoice::CharacterSelect);
    }
    if portal {
        let (x2, y2) = if wide { (r.x + r.w - 310.0, r.y + 96.0) } else { (x, r.y + 328.0) };
        if ui.button(Rect::new(x2, y2, 280.0, 46.0), "Character") {
            out = Some(PauseChoice::Character);
        }
        let label = if g.area == crate::sim::TOWN { "Portal Out" } else { "Town Portal" };
        if ui.button(Rect::new(x2, y2 + 58.0, 280.0, 46.0), label) {
            out = Some(PauseChoice::Portal);
        }
        if ui.button(Rect::new(x2, y2 + 116.0, 280.0, 46.0), "Party") {
            out = Some(PauseChoice::Party);
        }
    }
    out
}

/// Ornate panel used by the front-end screens.
fn ornate(ui: &Ui, r: Rect) {
    ui.rect(Rect::new(r.x - 14.0, r.y - 14.0, r.w + 28.0, r.h + 28.0), Color::new(0.0, 0.0, 0.0, 0.35));
    stone(ui, r);
    ornate_border(ui, r);
    crest(ui, vec2(r.x + r.w / 2.0, r.y - 12.0), 1.0);
}

/// Carved header plaque: a bronze-rimmed bar with pointed ends and the title in caps.
fn title_plate(ui: &Ui, cx: f32, y: f32, title: &str) {
    let t = title.to_uppercase();
    let w = (ui.width(&t, 21.0) + 90.0).max(240.0);
    let r = Rect::new(cx - w / 2.0, y, w, 38.0);
    let s = ui.s;
    for (grow, col) in [(5.0, IRON), (3.0, BRONZE), (0.0, Color::new(0.14, 0.1, 0.07, 1.0))] {
        let (x0, x1, y0, y1) = (r.x - grow, r.x + r.w + grow, r.y - grow, r.y + r.h + grow);
        let m = r.y + r.h / 2.0;
        draw_rectangle(x0 * s, y0 * s, (x1 - x0) * s, (y1 - y0) * s, col);
        draw_triangle(vec2(x0, y0) * s, vec2(x0, y1) * s, vec2(x0 - 18.0 - grow, m) * s, col);
        draw_triangle(vec2(x1, y0) * s, vec2(x1, y1) * s, vec2(x1 + 18.0 + grow, m) * s, col);
    }
    ui.grad(Rect::new(r.x, r.y, r.w, r.h / 2.0), Color::new(0.3, 0.22, 0.13, 1.0), Color::new(0.16, 0.11, 0.07, 1.0));
    ui.rect(Rect::new(r.x + 6.0, r.y + 4.0, r.w - 12.0, 1.0), Color::new(1.0, 0.85, 0.55, 0.35));
    ui.border(Rect::new(r.x + 5.0, r.y + 5.0, r.w - 10.0, r.h - 10.0), Color::new(0.4, 0.31, 0.19, 0.8));
    crest(ui, vec2(cx, y - 8.0), 0.7);
    ui.shadowed(&t, cx, y + 27.0, 21.0, Color::new(0.95, 0.87, 0.68, 1.0));
}

/// Black hint bar along the bottom of the front-end screens.
fn hint_bar(ui: &Ui, hints: &[(&str, &str)]) {
    let y = ui.h - 56.0;
    ui.rect(Rect::new(ui.w * 0.18, y, ui.w * 0.64, 34.0), Color::new(0.0, 0.0, 0.0, 0.8));
    let total: f32 = hints.iter().map(|(k, t)| ui.width(k, 17.0) + ui.width(t, 18.0) + 56.0).sum();
    let mut x = ui.w / 2.0 - total / 2.0;
    for (k, t) in hints {
        let kw = ui.width(k, 17.0) + 14.0;
        ui.border(Rect::new(x, y + 7.0, kw, 21.0), Color::new(0.6, 0.6, 0.6, 1.0));
        ui.text(k, x + 7.0, y + 23.0, 17.0, WHITE);
        x += kw + 10.0;
        ui.text(t, x, y + 23.0, 18.0, Color::new(0.85, 0.83, 0.8, 1.0));
        x += ui.width(t, 18.0) + 32.0;
    }
}

/// Title screen. Returns true when the player asks to play.
pub fn title(ui: &Ui, time: f32) -> bool {
    let s = ui.s;
    let (w, h) = (ui.w, ui.h);
    // Dusk sky over the far rim: deep blue overhead, a smouldering band at the horizon.
    let sky = h * 0.42;
    ui.grad(Rect::new(0.0, 0.0, w, sky * 0.55), Color::new(0.03, 0.04, 0.09, 1.0), Color::new(0.1, 0.07, 0.13, 0.97));
    ui.grad(Rect::new(0.0, sky * 0.55, w, sky * 0.3), Color::new(0.1, 0.07, 0.13, 0.97), Color::new(0.55, 0.2, 0.08, 0.75));
    ui.grad(Rect::new(0.0, sky * 0.85, w, sky * 0.25), Color::new(0.55, 0.2, 0.08, 0.75), Color::new(0.2, 0.06, 0.03, 0.0));
    // Two ranges of jagged peaks along the horizon, drifting with the camera's
    // slow sweep; their feet melt into the haze over the plain.
    let sweep = (time * 0.04).sin();
    for (layer, (peak, shade, drift)) in [(0u32, (sky * 0.56, 0.16, 0.18)), (1, (sky * 0.68, 0.07, 0.32))] {
        let foot = sky * 1.06;
        let n = 64;
        let mut vertices = vec![];
        let mut indices: Vec<u16> = vec![];
        for i in 0..=n {
            let x = i as f32 / n as f32 * w;
            let wx = x / 220.0 + sweep * drift * 9.0 + layer as f32 * 4.0;
            let jag = (crate::mesh::hash((wx * 3.0).floor() as u32 + layer * 500) - 0.5) * 0.25;
            // Sharp tent-shaped peaks of varying height, with smaller crags on their flanks.
            let tri = |f: f32| 1.0 - ((f.rem_euclid(1.0)) * 2.0 - 1.0).abs();
            let cell = (wx * 0.9).floor() as u32 + layer * 97;
            let tall = 0.5 + crate::mesh::hash(cell) * 0.5;
            let k = tri(wx * 0.9) * tall + tri(wx * 2.3 + 0.3) * 0.22 + tri(wx * 5.7) * 0.07 + jag * 0.4;
            let y = peak + (1.0 - k) * sky * 0.16;
            let c = Color::new(shade * 1.2, shade * 0.75, shade * 0.75, 0.95);
            vertices.push(Vertex::new(x * s, y * s, 0.0, 0.0, 0.0, c));
            vertices.push(Vertex::new(x * s, foot * s, 0.0, 0.0, 0.0, Color::new(c.r, c.g, c.b, 0.0)));
            if i > 0 {
                let a = (i as u16 - 1) * 2;
                indices.extend([a, a + 1, a + 2, a + 1, a + 3, a + 2]);
            }
        }
        draw_mesh(&Mesh { vertices, indices, texture: None });
    }
    // Ground darkens toward the bottom, leaving the camp fire as the light.
    ui.grad(Rect::new(0.0, h * 0.55, w, h * 0.45), Color::new(0.0, 0.0, 0.0, 0.0), Color::new(0.0, 0.0, 0.0, 0.75));
    // Falling ash and rising embers.
    for i in 0..90 {
        let a = crate::mesh::hash(i * 3 + 101);
        let b = crate::mesh::hash(i * 3 + 102);
        let ember = i % 5 == 0;
        let speed = if ember { -24.0 - b * 30.0 } else { 14.0 + b * 22.0 };
        let y = (b * h + time * speed).rem_euclid(h);
        let x = a * w + (time * 0.7 + i as f32).sin() * 18.0;
        if ember {
            let f = 0.5 + 0.5 * (time * 4.0 + i as f32).sin();
            draw_circle(x * s, y * s, (1.2 + f) * s, Color::new(1.0, 0.55, 0.2, 0.5 + f * 0.4));
        } else {
            ui.rect(Rect::new(x, y, 2.0 + a * 2.0, 2.0), Color::new(0.75, 0.72, 0.7, 0.35));
        }
    }
    let cx = w / 2.0;
    let cy = h * if crate::touch::portrait() { 0.25 } else { 0.27 };
    emblem(ui, vec2(cx, cy), time);
    // Subtitle on a dark ribbon with fine gold rules, fading out to both sides.
    let sy = cy + 172.0;
    let hband = |y0: f32, y1: f32, c: Color| {
        let v = |x: f32, y: f32, a: f32| Vertex::new(x * s, y * s, 0.0, 0.0, 0.0, Color::new(c.r, c.g, c.b, c.a * a));
        draw_mesh(&Mesh {
            vertices: vec![v(cx - 270.0, y0, 0.0), v(cx, y0, 1.0), v(cx + 270.0, y0, 0.0), v(cx + 270.0, y1, 0.0), v(cx, y1, 1.0), v(cx - 270.0, y1, 0.0)],
            indices: vec![0, 1, 4, 0, 4, 5, 1, 2, 3, 1, 3, 4],
            texture: None,
        });
    };
    hband(sy - 22.0, sy + 10.0, Color::new(0.02, 0.01, 0.01, 0.8));
    hband(sy - 23.5, sy - 22.0, Color::new(0.82, 0.64, 0.34, 0.9));
    hband(sy + 10.0, sy + 11.5, Color::new(0.82, 0.64, 0.34, 0.9));
    ui.shadowed("AN ACTION ROLE-PLAYING GAME", cx, sy, 18.0, Color::new(0.93, 0.8, 0.54, 1.0));
    let touch = crate::touch::enabled();
    let pulse = 0.55 + 0.45 * (time * 2.2).sin().abs();
    let prompt = if touch { "TAP TO PLAY" } else { "PRESS ENTER TO PLAY" };
    ui.shadowed(prompt, cx, h * 0.86, 26.0, Color::new(0.95, 0.9, 0.8, pulse));
    ui.text("Ashen Exile 0.3", w - 150.0, h - 16.0, 16.0, DIM);
    if !touch {
        hint_bar(ui, &[("H", "Controls")]);
    }
    ui.left || is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::Space)
}

/// The game's crest: a crimson shield in a wrought frame, spread wings of blades and
/// the name across it in chiselled capitals.
fn emblem(ui: &Ui, c: Vec2, time: f32) {
    let s = ui.s;
    let at = |x: f32, y: f32| (c + vec2(x, y)) * s;
    // Wings: fans of tapered blades either side.
    for side in [-1.0f32, 1.0] {
        for k in 0..7 {
            let t = k as f32 / 6.0;
            let a = (-0.55 + t * 1.05) * side;
            let root = vec2(side * 70.0, -10.0 + t * 30.0);
            let len = 190.0 - t * 85.0;
            let dir = vec2(side * a.cos().abs(), -a.sin() * side) ;
            let dir = vec2(dir.x, dir.y - 0.25).normalize();
            let tip = root + dir * len;
            let n = vec2(-dir.y, dir.x) * (15.0 - t * 5.0);
            for (grow, col) in [(3.0, IRON), (0.0, Color::new(0.62 - t * 0.2, 0.58 - t * 0.2, 0.54 - t * 0.2, 1.0))] {
                let g = n.normalize() * grow;
                draw_triangle(at(root.x + n.x + g.x, root.y + n.y + g.y), at(root.x - n.x - g.x, root.y - n.y - g.y), at(tip.x + dir.x * grow, tip.y + dir.y * grow), col);
            }
            draw_line(at(root.x, root.y).x, at(root.x, root.y).y, at(tip.x, tip.y).x, at(tip.x, tip.y).y, 1.2 * s, Color::new(0.95, 0.9, 0.8, 0.5));
        }
    }
    // Shield: pointed at the bottom, iron rim, bronze band, crimson field.
    let shield = |grow: f32| -> Vec<Vec2> {
        let (hw, top, mid, bot) = (88.0 + grow, -96.0 - grow, 30.0, 128.0 + grow * 1.6);
        vec![vec2(-hw, top), vec2(hw, top), vec2(hw, mid), vec2(0.0, bot), vec2(-hw, mid)]
    };
    for (grow, col) in [(12.0, IRON), (8.0, BRONZE), (4.0, Color::new(0.2, 0.15, 0.1, 1.0)), (0.0, Color::new(0.4, 0.05, 0.05, 1.0))] {
        let p = shield(grow);
        let o = vec2(0.0, 0.0);
        for i in 1..p.len() - 1 {
            draw_triangle(at(p[0].x + o.x, p[0].y), at(p[i].x, p[i].y), at(p[i + 1].x, p[i + 1].y), col);
        }
    }
    // Darker lower field and a glow behind the letters.
    let p = shield(0.0);
    draw_triangle(at(p[4].x, p[4].y), at(p[2].x, p[2].y), at(p[3].x, p[3].y), Color::new(0.25, 0.02, 0.03, 1.0));
    let glow = 0.75 + 0.25 * (time * 1.5).sin();
    for i in (1..=6).rev() {
        draw_circle(c.x * s, (c.y + 10.0) * s, (14.0 * i as f32) * s, Color::new(0.9, 0.3, 0.1, 0.03 * glow));
    }
    // Spikes on the crown of the shield.
    for k in -2..=2 {
        let x = k as f32 * 36.0;
        let hgt = if k == 0 { 46.0 } else { 26.0 - (k as f32).abs() * 4.0 };
        draw_triangle(at(x - 10.0, -100.0), at(x + 10.0, -100.0), at(x, -100.0 - hgt), IRON);
        draw_triangle(at(x - 6.0, -102.0), at(x + 6.0, -102.0), at(x, -96.0 - hgt), BRONZE);
    }
    draw_circle(c.x * s, (c.y - 112.0) * s, 7.0 * s, Color::new(0.8, 0.2, 0.12, 1.0));
    // Name.
    let carve = |t: &str, y: f32, size: f32| {
        let tw = ui.width(t, size);
        let x = c.x - tw / 2.0;
        for (dx, dy) in [(-2.0, 0.0), (2.0, 0.0), (0.0, -2.0), (0.0, 3.0), (2.0, 3.0), (-2.0, 3.0)] {
            ui.text(t, x + dx, y + dy, size, Color::new(0.05, 0.02, 0.01, 0.95));
        }
        ui.text(t, x, y, size, Color::new(0.9 * glow + 0.1, 0.82, 0.66, 1.0));
        ui.text(t, x, y - 1.0, size, Color::new(1.0, 0.95, 0.82, 0.35));
    };
    carve("ASHEN", c.y - 18.0, 50.0);
    carve("EXILE", c.y + 46.0, 76.0);
}

pub enum SelectChoice {
    Play,
    Create,
    Delete,
    Back,
}

thread_local! {
    static HERO: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Which roster slot is being played, so panels can name the hero.
pub fn set_hero(i: usize) {
    HERO.with(|c| c.set(i));
}

/// Heroes have no chosen names yet; they are known by their roster slot.
fn hero_name(i: usize) -> String {
    format!("EXILE_{}", i + 1)
}

/// Name plate at the feet of the hero standing in the select scene.
pub fn hero_plate(ui: &Ui, feet: Vec2, index: usize, level: u32) {
    let p = feet / ui.s + vec2(0.0, 34.0);
    let name = hero_name(index);
    let sub = format!("Level {} Exile", level);
    let w = ui.width(&name, 24.0).max(ui.width(&sub, 16.0)) + 70.0;
    let r = Rect::new(p.x - w * 0.8, p.y, w * 1.6, 58.0);
    // A dark band fading at both ends, gold rules above and below.
    let s = ui.s;
    let v = |x: f32, y: f32, a: f32| Vertex::new(x * s, y * s, 0.0, 0.0, 0.0, Color::new(0.02, 0.015, 0.01, a));
    draw_mesh(&Mesh {
        vertices: vec![v(r.x, r.y, 0.0), v(p.x, r.y, 1.0), v(r.x + r.w, r.y, 0.0), v(r.x + r.w, r.y + r.h, 0.0), v(p.x, r.y + r.h, 1.0), v(r.x, r.y + r.h, 0.0)],
        indices: vec![0, 1, 4, 0, 4, 5, 1, 2, 3, 1, 3, 4],
        texture: None,
    });
    for y in [r.y, r.y + r.h] {
        let g = |x: f32, a: f32| Vertex::new(x * s, y * s, 0.0, 0.0, 0.0, Color::new(0.85, 0.66, 0.34, a));
        let h = 1.5 * s;
        let (l, m, rr) = (g(r.x, 0.0), g(p.x, 0.9), g(r.x + r.w, 0.0));
        let below = |mut x: Vertex| { x.position.y += h; x };
        draw_mesh(&Mesh {
            vertices: vec![l, m, rr, below(rr), below(m), below(l)],
            indices: vec![0, 1, 4, 0, 4, 5, 1, 2, 3, 1, 3, 4],
            texture: None,
        });
    }
    draw_poly(p.x * s, r.y * s, 4, 5.0 * s, 45.0, GOLD_TEXT);
    ui.shadowed(&name, p.x, r.y + 28.0, 24.0, GOLD_TEXT);
    ui.centered(&sub, p.x, r.y + 49.0, 16.0, Color::new(0.82, 0.78, 0.7, 1.0));
}

/// Character selection: a framed list on the left with "Create Character" and every saved hero.
/// `chosen` is the highlighted row; `confirm` is set while a delete waits for a second press.
pub fn select(ui: &Ui, heroes: &[crate::save::Summary], chosen: &mut usize, confirm: bool) -> Option<SelectChoice> {
    // Sky gradient at the top and dark ground at the bottom frame the 3D hero.
    let r = if crate::touch::portrait() {
        // Hero on top, list below it.
        let top = ui.h * 0.52;
        Rect::new(24.0, top, ui.w - 48.0, ui.h - top - 96.0)
    } else {
        Rect::new(60.0, 130.0, 400.0, ui.h - 230.0)
    };
    ornate(ui, r);
    ui.text("Filter Characters:", r.x + 16.0, r.y + 32.0, 17.0, DIM);
    let fx = r.x + 16.0 + ui.width("Filter Characters:", 17.0) + 10.0;
    let filter = Rect::new(fx, r.y + 14.0, r.x + r.w - 54.0 - fx, 26.0);
    ui.rect(filter, Color::new(0.0, 0.0, 0.0, 0.85));
    ui.border(filter, Color::new(0.3, 0.27, 0.24, 1.0));
    ui.text("[Show All]", filter.x + 8.0, r.y + 33.0, 17.0, WHITE);
    // Bin icon for delete.
    let bin = Rect::new(r.x + r.w - 44.0, r.y + 14.0, 26.0, 26.0);
    ui.border(bin, Color::new(0.45, 0.42, 0.38, 1.0));
    ui.centered("x", bin.x + 13.0, bin.y + 19.0, 17.0, DIM);
    let mut out = None;
    if bin.contains(ui.mouse) && ui.left {
        out = Some(SelectChoice::Delete);
    }
    let full = heroes.len() >= crate::save::MAX_CHARACTERS;
    let list = Rect::new(r.x + 10.0, r.y + 50.0, r.w - 32.0, r.h - 60.0);
    let create = Rect::new(list.x, list.y, list.w, 74.0);
    let over_c = create.contains(ui.mouse) && !full;
    ui.rect(create, Color::new(0.0, 0.0, 0.0, if over_c { 0.75 } else { 0.55 }));
    ui.text(if full { "Character slots full" } else { "Create Character" }, create.x + 6.0, create.y + 20.0, 20.0, if full { DIM } else { GOLD_TEXT });
    ui.centered("+", create.x + create.w / 2.0, create.y + 60.0, 40.0, Color::new(0.85, 0.7, 0.4, if full { 0.3 } else { 1.0 }));
    if over_c && ui.left {
        out = Some(SelectChoice::Create);
    }
    // Scroll bar on the right edge of the list.
    let bar = Rect::new(r.x + r.w - 18.0, list.y, 6.0, list.h);
    ui.rect(bar, Color::new(0.0, 0.0, 0.0, 0.7));
    let rows_fit = ((list.h - create.h) / 96.0).floor().max(1.0);
    let frac = (rows_fit / heroes.len().max(1) as f32).min(1.0);
    ui.rect(Rect::new(bar.x, bar.y, bar.w, bar.h * frac), Color::new(0.4, 0.36, 0.3, 1.0));
    for (i, h) in heroes.iter().enumerate() {
        let row = Rect::new(list.x, create.y + create.h + 4.0 + i as f32 * 96.0, list.w, 92.0);
        if row.y + row.h > r.y + r.h { break; }
        let over = row.contains(ui.mouse);
        if over && ui.left {
            if *chosen == i { out = Some(SelectChoice::Play); }
            *chosen = i;
        }
        let picked = *chosen == i;
        ui.rect(row, Color::new(0.0, 0.0, 0.0, 0.6));
        if picked && r.x < 50.0 {
            ui.border(row, Color::new(0.95, 0.88, 0.45, 1.0));
        } else if picked {
            ui.border(row, Color::new(0.95, 0.88, 0.45, 1.0));
            // Arrow marker outside the frame, pointing at the chosen hero.
            let ay = row.y + row.h / 2.0;
            draw_triangle(vec2(r.x - 46.0, ay - 14.0) * ui.s, vec2(r.x - 46.0, ay + 14.0) * ui.s, vec2(r.x - 18.0, ay) * ui.s, Color::new(0.95, 0.75, 0.3, 1.0));
        } else if over {
            ui.border(row, DIM);
        }
        ui.text(&hero_name(i), row.x + 6.0, row.y + 19.0, 20.0, GOLD_TEXT);
        // Portrait.
        let pr = Rect::new(row.x + 10.0, row.y + 26.0, 84.0, 60.0);
        ui.rect(pr, Color::new(0.22 + 0.05 * (i % 3) as f32, 0.07, 0.05, 1.0));
        ui.border(pr, Color::new(0.35, 0.38, 0.5, 1.0));
        hero_bust(ui, pr);
        let act = (h.area.max(1) - 1) / AREAS_PER_ACT + 1;
        let lines = [
            format!("Level {} Exile", h.level),
            format!("Act {}: {}", act, crate::hud::area_name(h.area)),
            "Standard League".to_string(),
        ];
        for (j, l) in lines.iter().enumerate() {
            let y = row.y + 26.0 + j as f32 * 21.0;
            ui.rect(Rect::new(row.x + 100.0, y, row.w - 150.0, 19.0), Color::new(0.28, 0.2, 0.1, if j == 0 { 0.7 } else { 0.4 }));
            ui.text(l, row.x + 108.0, y + 15.0, 15.0, Color::new(0.72, 0.65, 0.52, 1.0));
        }
        // League banner with a pointed tail.
        let b = Rect::new(row.x + row.w - 42.0, row.y + 6.0, 32.0, 72.0);
        ui.rect(b, Color::new(0.08, 0.17, 0.4, 1.0));
        draw_triangle(vec2(b.x, b.y + b.h) * ui.s, vec2(b.x + b.w, b.y + b.h) * ui.s, vec2(b.x + b.w / 2.0, b.y + b.h + 10.0) * ui.s, Color::new(0.08, 0.17, 0.4, 1.0));
        draw_circle_lines((b.x + 16.0) * ui.s, (b.y + 30.0) * ui.s, 9.0 * ui.s, 1.5 * ui.s, Color::new(0.7, 0.6, 0.35, 1.0));
    }
    if confirm {
        let c = Rect::new(ui.w / 2.0 - 220.0, ui.h / 2.0 - 70.0, 440.0, 140.0);
        ornate(ui, c);
        ui.centered(&format!("Delete Exile_{}?", *chosen + 1), c.x + c.w / 2.0, c.y + 40.0, 22.0, WHITE);
        ui.centered("This cannot be undone.", c.x + c.w / 2.0, c.y + 68.0, 18.0, DIM);
        if crate::touch::enabled() {
            if ui.button(Rect::new(c.x + 50.0, c.y + 88.0, 150.0, 34.0), "Delete") {
                out = Some(SelectChoice::Delete);
            }
            if ui.button(Rect::new(c.x + c.w - 200.0, c.y + 88.0, 150.0, 34.0), "Cancel") {
                out = Some(SelectChoice::Back);
            }
        } else {
            ui.centered("Press Delete again to confirm, Esc to cancel", c.x + c.w / 2.0, c.y + 104.0, 17.0, GOLD_TEXT);
        }
    }
    if crate::touch::enabled() {
        // Touch: a play button under the list and a back button in the corner.
        if !heroes.is_empty() && ui.button(Rect::new(ui.w / 2.0 - 110.0, ui.h - 66.0, 220.0, 44.0), "Play") {
            out = Some(SelectChoice::Play);
        }
        if ui.button(Rect::new(16.0, 16.0, 90.0, 34.0), "Back") {
            out = Some(SelectChoice::Back);
        }
    } else {
        hint_bar(ui, &[("Enter", "Select Character"), ("Del", "Delete Character"), ("Esc", "Log Out"), ("N", "Create Character")]);
    }
    if is_key_pressed(KeyCode::Up) { *chosen = chosen.saturating_sub(1); }
    if is_key_pressed(KeyCode::Down) { *chosen = (*chosen + 1).min(heroes.len().saturating_sub(1)); }
    if is_key_pressed(KeyCode::Enter) { out = Some(SelectChoice::Play); }
    if is_key_pressed(KeyCode::N) && !full { out = Some(SelectChoice::Create); }
    if is_key_pressed(KeyCode::Delete) || is_key_pressed(KeyCode::Backspace) { out = Some(SelectChoice::Delete); }
    if is_key_pressed(KeyCode::Escape) { out = Some(SelectChoice::Back); }
    out
}

/// Party window: room code, members with level, area and life, invite and leave.
pub fn party(ui: &Ui, g: &Game) {
    let r = window(ui, 520.0, 470.0, "Party");
    let online = crate::online::in_room();
    let code = crate::online::room_code();
    if online {
        ui.text(&format!("Room {code}"), r.x + 30.0, r.y + 70.0, 19.0, DIM);
    } else {
        ui.text("You are not in a party.", r.x + 30.0, r.y + 70.0, 19.0, DIM);
    }
    let mut rows = vec![crate::online::Member {
        name: "You".into(), level: g.player.level, area: g.area,
        life: (g.player.hp / g.player.stats().max_hp).clamp(0.0, 1.0), leader: crate::online::is_leader(),
    }];
    if online { rows.extend(crate::online::party()); }
    for (i, m) in rows.iter().enumerate() {
        let y = r.y + 92.0 + i as f32 * 62.0;
        let row = Rect::new(r.x + 24.0, y, r.w - 48.0, 54.0);
        ui.rect(row, Color::new(0.0, 0.0, 0.0, 0.45));
        ui.border(row, Color::new(0.3, 0.24, 0.16, 1.0));
        let name = if m.leader { format!("{}  (leader)", m.name) } else { m.name.clone() };
        ui.text(&name, row.x + 12.0, row.y + 22.0, 19.0, if i == 0 { GOLD_TEXT } else { WHITE });
        ui.text(&format!("Level {}  ·  {}", m.level, crate::hud::area_name(m.area)), row.x + 12.0, row.y + 44.0, 16.0, DIM);
        let bar = Rect::new(row.x + row.w - 150.0, row.y + 20.0, 136.0, 12.0);
        ui.rect(bar, Color::new(0.15, 0.03, 0.03, 1.0));
        ui.rect(Rect::new(bar.x, bar.y, bar.w * m.life, bar.h), Color::new(0.75, 0.12, 0.1, 1.0));
        ui.border(bar, Color::new(0.4, 0.3, 0.2, 1.0));
    }
    let y = r.y + r.h - 70.0;
    if online {
        if ui.button(Rect::new(r.x + 40.0, y, 200.0, 44.0), "Invite") { crate::online::action(1); }
        if ui.button(Rect::new(r.x + r.w - 240.0, y, 200.0, 44.0), "Leave Party") { crate::online::action(2); }
    } else if cfg!(target_arch = "wasm32") {
        if ui.button(Rect::new(r.x + r.w / 2.0 - 120.0, y, 240.0, 44.0), "Find a Party") { crate::online::action(3); }
    } else {
        ui.centered("Parties are available in the browser version.", ui.w / 2.0, y + 26.0, 17.0, DIM);
    }
}

/// Options window. Returns true when something changed.
/// Keys drawn on small caps, with "/" and "·" left as plain separators.
/// A hand-drawn digit one with a flag and foot, `h` half its height, in UI units.
pub fn one(s: f32, c: Vec2, h: f32, col: Color) {
    let w = 1.6 * s;
    let p = |x: f32, y: f32| vec2((c.x + x) * s, (c.y + y) * s);
    let ln = |a: Vec2, b: Vec2| draw_line(a.x, a.y, b.x, b.y, w, col);
    ln(p(0.5, -h), p(0.5, h));
    ln(p(0.5, -h), p(-h * 0.45, -h * 0.5));
    ln(p(-h * 0.4, h), p(h * 0.5, h));
}

fn keycaps(ui: &Ui, keys: &str, x0: f32, y: f32) -> f32 {
    let mut x = x0;
    for part in keys.split(' ').filter(|p| !p.is_empty()) {
        if part == "/" || part == "·" {
            ui.text(part, x, y, 15.0, DIM);
            x += ui.width(part, 15.0) + 6.0;
            continue;
        }
        let w = ui.width(part, 14.0) + 12.0;
        let cap = Rect::new(x, y - 15.0, w, 20.0);
        ui.grad(cap, Color::new(0.2, 0.18, 0.16, 1.0), Color::new(0.08, 0.07, 0.06, 1.0));
        ui.border(cap, Color::new(0.5, 0.42, 0.3, 1.0));
        if part == "1" {
            // The small-caps face draws 1 like I, so the digit is inked by hand.
            one(ui.s, vec2(cap.x + cap.w / 2.0, cap.y + cap.h / 2.0), 6.5, WHITE);
        } else {
            ui.text(part, x + 6.0, y, 14.0, WHITE);
        }
        x += w + 6.0;
    }
    x - x0
}

/// Section title centred between two gold rules across a window.
fn section(ui: &Ui, r: Rect, title: &str, y: f32) {
    let tw = ui.width(title, 18.0);
    let cx = r.x + r.w / 2.0;
    let gold = Color::new(0.62, 0.48, 0.28, 0.8);
    ui.rect(Rect::new(r.x + 30.0, y - 6.0, cx - tw / 2.0 - 12.0 - (r.x + 30.0), 1.0), gold);
    ui.rect(Rect::new(cx + tw / 2.0 + 12.0, y - 6.0, r.x + r.w - 30.0 - (cx + tw / 2.0 + 12.0), 1.0), gold);
    ui.centered(title, cx, y, 18.0, GOLD_TEXT);
}

pub fn options(ui: &Ui, s: &mut crate::save::Settings) -> bool {
    let r = window(ui, 560.0, if crate::touch::enabled() { 594.0 } else { 560.0 }, "Options");
    let before = *s;
    section(ui, r, "Audio", r.y + 76.0);
    ui.text("Master volume", r.x + 30.0, r.y + 108.0, 18.0, WHITE);
    let bar = Rect::new(r.x + 220.0, r.y + 94.0, 260.0, 16.0);
    ui.rect(bar, Color::new(0.0, 0.0, 0.0, 0.8));
    ui.grad(Rect::new(bar.x, bar.y, bar.w * s.volume, bar.h), Color::new(0.9, 0.72, 0.4, 1.0), Color::new(0.55, 0.4, 0.18, 1.0));
    ui.border(bar, Color::new(0.5, 0.4, 0.25, 1.0));
    // Knob: a bronze diamond on the end of the fill.
    let kx = (bar.x + bar.w * s.volume) * ui.s;
    let ky = (bar.y + bar.h / 2.0) * ui.s;
    draw_poly(kx, ky, 4, 13.0 * ui.s, 0.0, Color::new(0.1, 0.08, 0.06, 1.0));
    draw_poly(kx, ky, 4, 10.0 * ui.s, 0.0, Color::new(0.78, 0.6, 0.32, 1.0));
    draw_poly(kx, ky, 4, 4.0 * ui.s, 0.0, Color::new(0.65, 0.12, 0.08, 1.0));
    ui.text(&format!("{:.0}%", s.volume * 100.0), bar.x + bar.w + 10.0, r.y + 108.0, 17.0, DIM);
    let grab = Rect::new(bar.x - 6.0, bar.y - 8.0, bar.w + 12.0, bar.h + 16.0);
    if grab.contains(ui.mouse) && is_mouse_button_down(MouseButton::Left) {
        s.volume = ((ui.mouse.x - bar.x) / bar.w).clamp(0.0, 1.0);
    }
    let toggle = |label: &str, y: f32, on: &mut bool| {
        ui.text(label, r.x + 30.0, y + 18.0, 18.0, WHITE);
        let b = Rect::new(r.x + 220.0, y, 110.0, 26.0);
        let over = b.contains(ui.mouse);
        // A two-position switch: the lit half shows the setting.
        ui.rect(b, Color::new(0.06, 0.05, 0.04, 1.0));
        let half = Rect::new(if *on { b.x + b.w / 2.0 } else { b.x }, b.y, b.w / 2.0, b.h);
        if *on {
            ui.grad(half, Color::new(0.75, 0.5, 0.2, 1.0), Color::new(0.45, 0.26, 0.08, 1.0));
        } else {
            ui.grad(half, Color::new(0.3, 0.27, 0.24, 1.0), Color::new(0.16, 0.14, 0.12, 1.0));
        }
        ui.border(b, if over { GOLD_TEXT } else { Color::new(0.5, 0.4, 0.25, 1.0) });
        ui.centered("Off", b.x + b.w / 4.0, b.y + 19.0, 16.0, if *on { DIM } else { WHITE });
        ui.centered("On", b.x + b.w * 0.75, b.y + 19.0, 16.0, if *on { WHITE } else { DIM });
        if over && ui.left { *on = !*on; }
    };
    let mut sound = !s.muted;
    toggle(if crate::touch::enabled() { "Sound" } else { "Sound (M)" }, r.y + 126.0, &mut sound);
    s.muted = !sound;
    // Phones get a vibration switch; everything below moves down to make room.
    let o = if crate::touch::enabled() {
        toggle("Vibration", r.y + 160.0, &mut s.vibration);
        34.0
    } else {
        0.0
    };
    section(ui, r, "Graphics", r.y + 190.0 + o);
    toggle("Shadows", r.y + 202.0 + o, &mut s.shadows);
    toggle(if crate::touch::enabled() { "Show FPS" } else { "Show FPS (F3)" }, r.y + 238.0 + o, &mut s.show_fps);
    section(ui, r, "Controls", r.y + 300.0 + o);
    let keys = [
        ("Move", "WASD / LMB"), ("Fireball", "RMB"), ("Frost Nova / Leap Slam", "Q / E"),
        ("Dodge roll", "Space"), ("Flasks", "1 / 2"), ("Inventory · Gems · Passives", "I · G · P"),
        ("Character · Party", "C · O"), ("Map · World map · Portal", "Tab · U · T"),
    ];
    if crate::touch::enabled() {
        // No keyboard on a phone: what each on-screen control does instead.
        let touch = [
            ("Move", "left thumb: stick under it"), ("Attack · loot · talk", "big button"),
            ("Fireball · Nova · Leap", "the three round buttons"), ("Dodge roll", "small top button"),
            ("Flasks", "red and blue bottles"),
            ("Bag · Gems · Passives", if crate::touch::portrait() { "top bar" } else { "bottom left · top left" }),
            ("Map · Pause", if crate::touch::portrait() { "top bar" } else { "top left" }),
            ("Portal · Character · Party", "pause menu"),
        ];
        for (i, (k, v)) in touch.iter().enumerate() {
            let y = r.y + 326.0 + o + i as f32 * 24.0;
            ui.text(k, r.x + 30.0, y, 16.0, DIM);
            ui.text(v, r.x + 270.0, y, 16.0, WHITE);
        }
    } else {
        for (i, (k, v)) in keys.iter().enumerate() {
            let y = r.y + 326.0 + o + i as f32 * 24.0;
            ui.text(k, r.x + 30.0, y, 16.0, DIM);
            keycaps(ui, v, r.x + 300.0, y);
        }
    }
    *s != before
}

/// A column of item rows; returns the clicked row. `price` adds a gold figure.
/// A grid of item icons, `cols` wide with `slots` cells. Returns the clicked item.
fn item_grid(ui: &Ui, x: f32, y: f32, cols: usize, slots: usize, items: &[Item], tip: &mut Option<Item>, hover: &mut Option<usize>) -> Option<usize> {
    let cell = 37.0;
    let mut hit = None;
    for i in 0..slots {
        let b = Rect::new(x + (i % cols) as f32 * cell, y + (i / cols) as f32 * cell, cell - 2.0, cell - 2.0);
        ui.rect(b, Color::new(0.05, 0.045, 0.04, 1.0));
        ui.border(b, Color::new(0.2, 0.17, 0.12, 1.0));
        if let Some(it) = items.get(i) {
            let rc = rarity_color(it.rarity);
            ui.grad(Rect::new(b.x + 1.0, b.y + 1.0, b.w - 2.0, b.h - 2.0), Color::new(0.03, 0.04, 0.07, 1.0), Color::new(rc.r * 0.16, rc.g * 0.16, rc.b * 0.2 + 0.04, 1.0));
            item_glyph(ui, b, it);
            if b.contains(ui.mouse) {
                ui.border(b, GOLD_TEXT);
                *tip = Some(it.clone());
                *hover = Some(i);
                if ui.left {
                    hit = Some(i);
                }
            }
        }
    }
    hit
}

fn item_column(ui: &Ui, x: f32, y: f32, w: f32, rows: usize, items: &[Item], price: &dyn Fn(&Item) -> Option<u32>, budget: u32, tip: &mut Option<Item>) -> Option<usize> {
    let mut hit = None;
    for i in 0..rows {
        let b = Rect::new(x, y + i as f32 * 27.0, w, 24.0);
        ui.rect(b, Color::new(0.12, 0.1, 0.09, 1.0));
        if let Some(it) = items.get(i) {
            let rc = rarity_color(it.rarity);
            // Rarity wash fading across the row, a small picture of the item, its name.
            ui.grad_h(b, Color::new(rc.r * 0.2, rc.g * 0.2, rc.b * 0.24, 1.0), Color::new(0.12, 0.1, 0.09, 1.0));
            let icon = Rect::new(b.x + 2.0, b.y + 1.0, 22.0, 22.0);
            ui.rect(icon, Color::new(0.03, 0.03, 0.035, 1.0));
            item_glyph(ui, icon, it);
            // Wares the hero cannot afford are dimmed, their price in red.
            let short = price(it).is_some_and(|p| p > budget);
            let name_c = if short { Color::new(rc.r * 0.55, rc.g * 0.55, rc.b * 0.55, 1.0) } else { rc };
            ui.text(&it.name, b.x + 30.0, b.y + 17.0, 15.0, name_c);
            if let Some(p) = price(it) {
                let t = format!("{p}");
                let tw = ui.width(&t, 15.0);
                ui.text(&t, b.x + b.w - tw - 22.0, b.y + 17.0, 15.0, if short { Color::new(0.85, 0.25, 0.2, 1.0) } else { GOLD_TEXT });
                coin(ui, vec2(b.x + b.w - 12.0, b.y + 12.0));
            }
            if b.contains(ui.mouse) {
                ui.border(b, GOLD_TEXT);
                *tip = Some(it.clone());
                if ui.left {
                    hit = Some(i);
                }
            }
        }
    }
    hit
}

/// A ragged ink blot: a fan of triangles with a wobbling rim.
fn blot(s: f32, c: Vec2, r: f32, seed: u32, rough: f32, col: Color) {
    blot_ellipse(s, c, vec2(r, r), seed, rough, col);
}

fn blot_ellipse(s: f32, c: Vec2, r: Vec2, seed: u32, rough: f32, col: Color) {
    let n = 20;
    let mut vertices = vec![Vertex::new(c.x * s, c.y * s, 0.0, 0.0, 0.0, col)];
    for i in 0..n {
        let a = i as f32 / n as f32 * std::f32::consts::TAU;
        let k = 1.0 + (crate::mesh::hash(seed + i as u32) - 0.5) * 2.0 * rough;
        let p = c + vec2(a.cos() * r.x, a.sin() * r.y) * k;
        vertices.push(Vertex::new(p.x * s, p.y * s, 0.0, 0.0, 0.0, col));
    }
    let mut indices = vec![];
    for i in 0..n as u16 {
        indices.extend([0, i + 1, (i + 1) % n as u16 + 1]);
    }
    draw_mesh(&Mesh { vertices, indices, texture: None });
}

/// A small gold coin with a rim and a stamped mark.
fn coin(ui: &Ui, c: Vec2) {
    let s = ui.s;
    draw_circle(c.x * s, c.y * s, 6.5 * s, Color::new(0.45, 0.3, 0.08, 1.0));
    draw_circle(c.x * s, c.y * s, 5.2 * s, Color::new(0.9, 0.7, 0.28, 1.0));
    draw_circle((c.x - 1.4) * s, (c.y - 1.4) * s, 1.6 * s, Color::new(1.0, 0.92, 0.6, 0.9));
    draw_poly(c.x * s, c.y * s, 4, 2.0 * s, 45.0, Color::new(0.55, 0.38, 0.1, 1.0));
}

fn show_tip(ui: &Ui, tip: Option<Item>) {
    if let Some(it) = tip {
        let mut lines = item_lines(&it);
        lines.push(format!("Sells for {} gold", crate::sim::sell_price(&it)));
        ui.tooltip(&it.name, rarity_color(it.rarity), &lines);
    }
}

pub fn stash(ui: &Ui, g: &mut Game) {
    // Side by side on a wide screen; stacked on a phone so the cells stay big enough to tap.
    let tall = crate::touch::portrait();
    let (w, h, d) = if tall { (420.0, 620.0, vec2(-400.0, 270.0)) } else { (820.0, 370.0, Vec2::ZERO) };
    let ui = &if tall { ui.fill(w, h) } else { ui.fit_short(w, h) };
    let r = window(ui, w, h, "Stash");
    let mut tip = None;
    let (rx, ry) = (r.x + 424.0 + d.x, r.y + d.y);
    ui.text(&format!("Personal tab  {} / {}", g.stash.len(), STASH_SIZE), r.x + 24.0, r.y + 66.0, 18.0, GOLD_TEXT);
    ui.text(&format!("Inventory  {} / {}", g.player.inventory.len(), crate::sim::INVENTORY_SIZE), rx, ry + 66.0, 18.0, GOLD_TEXT);
    // Both sides as icon grids with a cell for every slot, so nothing is out of reach.
    let a = item_grid(ui, r.x + 24.0, r.y + 84.0, 10, STASH_SIZE, &g.stash, &mut tip, &mut None);
    let inv = item_grid(ui, rx, ry + 84.0, 10, crate::sim::INVENTORY_SIZE, &g.player.inventory, &mut tip, &mut None);
    let hint = if crate::touch::enabled() { "Tap an item to move it across." } else { "Click an item to move it between stash and inventory." };
    ui.text(hint, r.x + 24.0, r.y + r.h - 18.0, 16.0, DIM);
    show_tip(ui, tip);
    if let Some(i) = a {
        g.from_stash(i);
    }
    if let Some(i) = inv {
        g.to_stash(i);
    }
}

thread_local! {
    /// Item picked by a tap at a vendor: (from the inventory side, index).
    static VENDOR_PICK: std::cell::Cell<Option<(bool, usize)>> = const { std::cell::Cell::new(None) };
}

/// Picks a ware at a vendor as if tapped (screenshot staging).
pub fn pick_buy(i: usize) {
    VENDOR_PICK.with(|c| c.set(Some((false, i))));
}

/// Picks an inventory item at a vendor as if tapped (screenshot staging).
pub fn pick_sell(i: usize) {
    VENDOR_PICK.with(|c| c.set(Some((true, i))));
}

pub fn vendor(ui: &Ui, g: &mut Game, smith: bool) {
    let tall = crate::touch::portrait();
    let (w, h, d) = if tall { (420.0, 650.0, vec2(-400.0, 262.0)) } else { (820.0, 390.0, Vec2::ZERO) };
    let ui = &if tall { ui.fill(w, h) } else { ui.fit_short(w, h) };
    let r = window(ui, w, h, if smith { "Brannoc, the Weaponsmith" } else { "Orla, the Trader" });
    let mut tip = None;
    let gold = format!("{}", g.gold);
    let gw = ui.width(&gold, 20.0);
    ui.text(&gold, r.x + r.w - 28.0 - gw - 22.0, r.y + r.h - 16.0, 20.0, GOLD_TEXT);
    coin(ui, vec2(r.x + r.w - 38.0, r.y + r.h - 22.0));
    let (rx, ry) = (r.x + 424.0 + d.x, r.y + d.y);
    let (wares, yours) = if crate::touch::enabled() { ("Wares", "Your items") } else { ("Wares (click to buy)", "Your items (click to sell)") };
    ui.text(wares, r.x + 24.0, r.y + 66.0, 18.0, GOLD_TEXT);
    ui.text(yours, rx, ry + 66.0, 18.0, GOLD_TEXT);
    let stock = if smith { &g.smith_stock } else { &g.vendor_stock };
    let buy = item_column(ui, r.x + 24.0, r.y + 84.0, 372.0, 8, stock, &|i| Some(buy_price(i)), g.gold, &mut tip);
    // Every inventory slot as an icon; the price of the one under the pointer below.
    let mut over = None;
    let sell = item_grid(ui, rx, ry + 84.0, 10, crate::sim::INVENTORY_SIZE, &g.player.inventory, &mut tip, &mut over);
    let line_y = ry + 84.0 + 6.0 * 37.0 + 26.0;
    match over.and_then(|i| g.player.inventory.get(i)) {
        Some(it) => {
            ui.text(&it.name, rx, line_y, 17.0, rarity_color(it.rarity));
            let t = format!("{}", sell_price(it));
            let tw = ui.width(&t, 17.0);
            ui.text(&t, rx + 370.0 - tw - 22.0, line_y, 17.0, GOLD_TEXT);
            coin(ui, vec2(rx + 370.0 - 12.0, line_y - 5.0));
        }
        None if !tall => ui.text(if crate::touch::enabled() { "Tap an item to see what it fetches." } else { "Hover an item to see what it fetches." }, rx, line_y, 15.0, DIM),
        None => {}
    }
    let (mut buy, mut sell) = (buy, sell);
    if crate::touch::enabled() {
        // A tap only picks; the deal is made with a button that names the price.
        let mut picked = VENDOR_PICK.with(|c| c.get());
        if let Some(i) = buy { picked = Some((false, i)); }
        if let Some(i) = sell { picked = Some((true, i)); }
        let (stock, inv) = (if smith { &g.smith_stock } else { &g.vendor_stock }, &g.player.inventory);
        let item = picked.and_then(|(selling, i)| if selling { inv.get(i) } else { stock.get(i) }.map(|it| (selling, i, it)));
        buy = None;
        sell = None;
        tip = None;
        match item {
            Some((selling, i, it)) => {
                let price = if selling { sell_price(it) } else { buy_price(it) };
                let label = format!("{} {}", if selling { "Sell" } else { "Buy" }, price);
                let br = Rect::new(r.x + r.w / 2.0 - 70.0, r.y + r.h - 40.0, 140.0, 30.0);
                if ui.button(br, &label) {
                    if selling { sell = Some(i) } else { buy = Some(i) }
                    picked = None;
                }
                // Gold frame on the picked cell or row; the tooltip goes over the
                // other half so the picked side stays in view.
                let cell = if selling {
                    Rect::new(rx + (i % 10) as f32 * 37.0, ry + 84.0 + (i / 10) as f32 * 37.0, 35.0, 35.0)
                } else {
                    Rect::new(r.x + 24.0, r.y + 84.0 + i as f32 * 27.0, 372.0, 24.0)
                };
                ui.border(cell, GOLD_TEXT);
                ui.border(Rect::new(cell.x - 1.0, cell.y - 1.0, cell.w + 2.0, cell.h + 2.0), GOLD_TEXT);
                let anchor = if selling || !tall { vec2(r.x + 4.0, r.y + 300.0) } else { vec2(r.x + 4.0, br.y - 8.0) };
                let anchored = Ui { mouse: anchor, ..*ui };
                item_tip(&anchored, it, None);
            }
            None => {
                picked = None;
                ui.text("Tap an item to see it and its price.", r.x + 24.0, r.y + r.h - 18.0, 16.0, DIM);
            }
        }
        VENDOR_PICK.with(|c| c.set(picked));
    } else {
        let foot = if tall { "New stock on each return." } else { "Stock changes each time you return to camp." };
        ui.text(foot, r.x + 24.0, r.y + r.h - 18.0, 16.0, DIM);
    }
    show_tip(ui, tip);
    if let Some(i) = buy {
        if !g.buy_from(smith, i) {
            g.message = ("Not enough gold or inventory space".into(), 2.0);
        }
    }
    if let Some(i) = sell {
        g.sell(i);
    }
}

pub const AREAS_PER_ACT: u32 = 8;
/// Node layout of one act on the world map, as fractions of the parchment.
const NODES: [(f32, f32); 9] = [
    (0.12, 0.72), // camp
    (0.22, 0.52),
    (0.34, 0.66),
    (0.44, 0.42),
    (0.56, 0.58),
    (0.63, 0.30),
    (0.74, 0.48),
    (0.82, 0.70),
    (0.90, 0.36),
];

/// World map in the style of an illustrated survey. Returns the chosen area when travel is allowed.
pub fn world_map(ui: &Ui, g: &Game, act: &mut u32, travel: bool, time: f32) -> Option<u32> {
    use crate::mesh::hash;
    let s = ui.s;
    ui.rect(Rect::new(0.0, 0.0, ui.w, ui.h), Color::new(0.0, 0.0, 0.0, 0.6));
    let r = Rect::new(30.0, 40.0, ui.w - 60.0, ui.h - 170.0);
    let acts = (g.max_area.max(1) - 1) / AREAS_PER_ACT + 1;
    *act = (*act).clamp(1, acts);
    let seed = *act * 977;
    // Parchment with burnt edges.
    ui.rect(Rect::new(r.x - 8.0, r.y - 8.0, r.w + 16.0, r.h + 16.0), Color::new(0.05, 0.04, 0.03, 1.0));
    ui.rect(r, Color::new(0.47, 0.37, 0.24, 1.0));
    for i in 0..14 {
        let t = i as f32 * 4.0;
        ui.border(Rect::new(r.x + t, r.y + t, r.w - 2.0 * t, r.h - 2.0 * t), Color::new(0.12, 0.08, 0.04, 0.2 - i as f32 * 0.013));
    }
    let at = |f: (f32, f32)| vec2(r.x + f.0 * r.w, r.y + f.1 * r.h);
    // Stains and lowlands: soft, ragged blots rather than circles.
    for i in 0..34 {
        let p = at((hash(seed + i * 7), hash(seed + i * 7 + 1)));
        let rad = 24.0 + hash(seed + i * 7 + 2) * 70.0;
        blot(s, p, rad, seed + i * 31, 0.35, Color::new(0.26, 0.18, 0.09, 0.1));
    }
    // Fibres in the parchment.
    for i in 0..60 {
        let p = at((hash(seed + 500 + i), hash(seed + 600 + i)));
        let d = Vec2::from_angle(hash(seed + 700 + i) * 0.6 - 0.3) * (10.0 + hash(seed + 800 + i) * 30.0);
        draw_line(p.x * s, p.y * s, (p.x + d.x) * s, (p.y + d.y) * s, 1.0 * s, Color::new(0.3, 0.22, 0.12, 0.18));
    }
    // A lake with a pale shore and ripples, and a river winding across.
    let lake = at((0.5 + hash(seed + 3) * 0.2 - 0.1, 0.82));
    blot_ellipse(s, lake, vec2(150.0, 58.0), seed + 9, 0.22, Color::new(0.62, 0.54, 0.38, 0.9));
    blot_ellipse(s, lake, vec2(138.0, 48.0), seed + 9, 0.22, Color::new(0.24, 0.27, 0.25, 0.92));
    for k in 0..7u32 {
        let q = lake + vec2((hash(seed + k * 3) - 0.5) * 180.0, (hash(seed + k * 3 + 1) - 0.5) * 50.0);
        draw_line((q.x - 9.0) * s, q.y * s, (q.x + 9.0) * s, q.y * s, 1.2 * s, Color::new(0.5, 0.55, 0.5, 0.6));
    }
    let mut prev = at((0.0, 0.2));
    for k in 1..=60 {
        let t = k as f32 / 60.0;
        let p = at((t, 0.2 + t * 0.55 + (t * 9.0 + *act as f32).sin() * 0.05));
        let w = 4.0 + t * 6.0;
        draw_line(prev.x * s, prev.y * s, p.x * s, p.y * s, (w + 3.0) * s, Color::new(0.6, 0.52, 0.36, 0.7));
        draw_line(prev.x * s, prev.y * s, p.x * s, p.y * s, w * s, Color::new(0.25, 0.28, 0.26, 0.9));
        draw_circle(p.x * s, p.y * s, w * 0.5 * s, Color::new(0.25, 0.28, 0.26, 0.9));
        prev = p;
    }
    // Forests: clusters of little inked trees, kept off the route, the
    // waypoints, their names and the region names.
    // Each act's sheet names its own lands; the lake is the middle name.
    let names: [&str; 3] = if *act % 2 == 0 { ["Emberwaste", "The Black Mere", "Thornwold"] } else { ["Cinder Reach", "The Salt Fens", "Greywood"] };
    let regions: Vec<(String, Vec2)> = names
        .iter()
        .enumerate()
        .map(|(i, n)| (n.to_string(), at((0.18 + i as f32 * 0.3, 0.14 + (i % 2) as f32 * 0.74))))
        .collect();
    let clear = |p: Vec2| {
        let near_node = NODES.iter().any(|&n| {
            let c = at(n);
            p.distance(c) < 30.0 || Rect::new(c.x - 105.0, c.y + 8.0, 210.0, 42.0).contains(p)
        });
        let near_trail = NODES.windows(2).any(|w| {
            let (a, b) = (at(w[0]), at(w[1]));
            let t = ((p - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
            p.distance(a.lerp(b, t)) < 12.0
        });
        let near_region = regions.iter().any(|(n, q)| Rect::new(q.x - 8.0, q.y - 30.0, ui.width(n, 26.0) + 16.0, 40.0).contains(p));
        !(near_node || near_trail || near_region)
    };
    for c in 0..26 {
        let centre = (hash(seed + 100 + c * 3), hash(seed + 101 + c * 3));
        if NODES.iter().any(|n| (n.0 - centre.0).abs() < 0.06 && (n.1 - centre.1).abs() < 0.08) {
            continue;
        }
        for t in 0..18 {
            let p = at((centre.0 + (hash(seed + c * 50 + t) - 0.5) * 0.09, centre.1 + (hash(seed + c * 50 + t + 25) - 0.5) * 0.12));
            if !r.contains(p) || !clear(p) {
                continue;
            }
            let (x, y) = (p.x * s, p.y * s);
            draw_triangle(vec2(x, y - 10.0 * s), vec2(x - 6.0 * s, y + 4.0 * s), vec2(x + 6.0 * s, y + 4.0 * s), Color::new(0.16, 0.13, 0.08, 0.95));
            draw_triangle_lines(vec2(x, y - 10.0 * s), vec2(x - 6.0 * s, y + 4.0 * s), vec2(x + 6.0 * s, y + 4.0 * s), 1.0 * s, Color::new(0.08, 0.06, 0.03, 1.0));
        }
    }
    // Region names in faded ink.
    for (i, name) in names.iter().enumerate() {
        let p = at((0.18 + i as f32 * 0.3, 0.14 + (i % 2) as f32 * 0.74));
        let ink = if i == 1 { Color::new(0.75, 0.7, 0.58, 0.7) } else { Color::new(0.2, 0.15, 0.09, 0.55) };
        ui.text(name, p.x, p.y, 26.0, ink);
    }
    // Areas of this act.
    let first = (*act - 1) * AREAS_PER_ACT + 1;
    let area_at = |i: usize| if i == 0 { TOWN } else { first + i as u32 - 1 };
    // Dashed trail between consecutive nodes.
    for i in 0..NODES.len() - 1 {
        let (a, b) = (at(NODES[i]), at(NODES[i + 1]));
        let open = area_at(i + 1) <= g.max_area;
        let n = (a.distance(b) / 12.0) as usize;
        for k in (0..n).step_by(2) {
            let p = a.lerp(b, k as f32 / n as f32);
            let q = a.lerp(b, (k as f32 + 1.0) / n as f32);
            draw_line(p.x * s, p.y * s, q.x * s, q.y * s, 2.5 * s, if open { Color::new(0.93, 0.88, 0.74, 0.9) } else { Color::new(0.2, 0.15, 0.1, 0.5) });
        }
    }
    let mut out = None;
    let mut tip = None;
    for i in 0..NODES.len() {
        let area = area_at(i);
        let p = at(NODES[i]);
        let open = area <= g.max_area;
        let here = area == g.area;
        // An inked landmark beside the node: the camp's tent, a skull where a boss
        // waits, or a broken tower elsewhere.
        let ink = Color::new(0.16, 0.11, 0.06, if open { 0.95 } else { 0.4 });
        let fill = Color::new(0.78, 0.7, 0.54, if open { 0.95 } else { 0.4 });
        let o = vec2(p.x + 30.0, p.y - 6.0);
        let q = |x: f32, y: f32| (o + vec2(x, y)) * s;
        if area == TOWN {
            draw_triangle(q(-12.0, 8.0), q(12.0, 8.0), q(0.0, -12.0), fill);
            draw_triangle_lines(q(-12.0, 8.0), q(12.0, 8.0), q(0.0, -12.0), 1.5 * s, ink);
            draw_triangle(q(-4.0, 8.0), q(4.0, 8.0), q(0.0, -2.0), ink);
            draw_line(q(0.0, -12.0).x, q(0.0, -12.0).y, q(0.0, -18.0).x, q(0.0, -18.0).y, 1.5 * s, ink);
            draw_triangle(q(0.0, -18.0), q(7.0, -16.0), q(0.0, -14.0), Color::new(0.6, 0.12, 0.08, fill.a));
        } else if crate::sim::has_boss(area) {
            draw_circle(q(0.0, -3.0).x, q(0.0, -3.0).y, 10.0 * s, fill);
            draw_rectangle(q(-6.0, 4.0).x, q(-6.0, 4.0).y, 12.0 * s, 6.0 * s, fill);
            draw_circle_lines(q(0.0, -3.0).x, q(0.0, -3.0).y, 10.0 * s, 1.5 * s, ink);
            for x in [-4.0f32, 4.0] {
                draw_circle(q(x, -3.0).x, q(x, -3.0).y, 3.0 * s, ink);
            }
            draw_triangle(q(-1.5, 3.0), q(1.5, 3.0), q(0.0, 0.0), ink);
            for x in [-3.0f32, 0.0, 3.0] {
                draw_line(q(x, 5.0).x, q(x, 5.0).y, q(x, 9.0).x, q(x, 9.0).y, 1.2 * s, ink);
            }
        } else {
            let h = 14.0 + hash(seed + i as u32 * 9) * 8.0;
            draw_rectangle(q(-6.0, 8.0 - h).x, q(-6.0, 8.0 - h).y, 12.0 * s, h * s, fill);
            draw_rectangle_lines(q(-6.0, 8.0 - h).x, q(-6.0, 8.0 - h).y, 12.0 * s, h * s, 1.5 * s, ink);
            // Broken battlement and a window slit.
            draw_triangle(q(-6.0, 8.0 - h), q(2.0, 8.0 - h), q(-6.0, 3.0 - h), fill);
            draw_rectangle(q(-1.0, 12.0 - h).x, q(-1.0, 12.0 - h).y, 2.0 * s, 5.0 * s, ink);
            draw_rectangle(q(6.0, 2.0).x, q(6.0, 2.0).y, 7.0 * s, 6.0 * s, fill);
            draw_rectangle_lines(q(6.0, 2.0).x, q(6.0, 2.0).y, 7.0 * s, 6.0 * s, 1.2 * s, ink);
        }
        let over = p.distance(ui.mouse) < 16.0;
        let rad = if over { 13.0 } else { 11.0 };
        // Waypoint seal: dark ring, gilt rim, a cut gem that glows once discovered.
        if open {
            draw_circle(p.x * s, p.y * s, (rad + 9.0) * s, Color::new(0.4, 0.7, 1.0, 0.12 + 0.06 * (time * 2.0 + i as f32).sin()));
        }
        draw_circle(p.x * s, p.y * s, (rad + 4.0) * s, Color::new(0.08, 0.06, 0.04, 1.0));
        draw_circle_lines(p.x * s, p.y * s, (rad + 2.0) * s, 2.5 * s, if open { Color::new(0.85, 0.68, 0.32, 1.0) } else { Color::new(0.35, 0.3, 0.24, 1.0) });
        let (gem, hi) = if open { (Color::new(0.18, 0.45, 0.9, 1.0), Color::new(0.7, 0.88, 1.0, 1.0)) } else { (Color::new(0.24, 0.22, 0.2, 1.0), Color::new(0.36, 0.33, 0.3, 1.0)) };
        draw_poly(p.x * s, p.y * s, 4, rad * 0.85 * s, 0.0, gem);
        draw_triangle(vec2(p.x, p.y - rad * 0.85) * s, vec2(p.x - rad * 0.85, p.y) * s, vec2(p.x, p.y) * s, hi);
        if here {
            draw_circle_lines(p.x * s, p.y * s, (rad + 7.0 + (time * 3.0).sin() * 1.5) * s, 1.5 * s, Color::new(0.95, 0.85, 0.3, 0.9));
        }
        if here {
            let bob = (time * 3.0).sin() * 3.0;
            let y = p.y - 26.0 + bob;
            draw_triangle(vec2(p.x * s, (y + 12.0) * s), vec2((p.x - 7.0) * s, y * s), vec2((p.x + 7.0) * s, y * s), Color::new(0.95, 0.85, 0.3, 1.0));
        }
        let name = crate::hud::area_name(area);
        ui.centered(name, p.x, p.y + 30.0, if i == 0 { 22.0 } else { 18.0 }, if open { Color::new(0.97, 0.94, 0.85, 1.0) } else { Color::new(0.25, 0.19, 0.12, 0.8) });
        if over {
            tip = Some((area, open));
            if open && travel && ui.left && !here {
                out = Some(area);
            }
        }
    }
    // Cartouche and compass.
    let c = Rect::new(r.x + 40.0, r.y + r.h - 110.0, 250.0, 80.0);
    ui.rect(c, Color::new(0.55, 0.45, 0.3, 0.95));
    ui.border(c, Color::new(0.2, 0.15, 0.09, 1.0));
    for (k, l) in (if *act % 2 == 0 { ["The Emberwaste past the fens,", "as walked by exiles of the camp.", "Survey of the second year."] } else { ["The Ashen Reach, as walked", "by exiles of the Ember Camp.", "Survey of the year of cinders."] }).iter().enumerate() {
        ui.centered(l, c.x + c.w / 2.0, c.y + 24.0 + k as f32 * 20.0, 15.0, Color::new(0.2, 0.14, 0.08, 1.0));
    }
    let cp = vec2(r.x + r.w - 90.0, r.y + 90.0);
    for k in 0..8 {
        let a = k as f32 / 8.0 * std::f32::consts::TAU;
        let len = if k % 2 == 0 { 55.0 } else { 30.0 };
        let tipp = cp + Vec2::from_angle(a) * len;
        let side = Vec2::from_angle(a + 1.57) * 8.0;
        draw_triangle((cp + side) * s, (cp - side) * s, tipp * s, Color::new(0.6, 0.48, 0.2, 0.9));
    }
    draw_circle_lines(cp.x * s, cp.y * s, 34.0 * s, 2.0 * s, Color::new(0.3, 0.22, 0.1, 1.0));
    // Title banner and act tabs.
    let t = Rect::new(ui.w / 2.0 - 110.0, r.y - 22.0, 220.0, 38.0);
    ui.rect(t, Color::new(0.1, 0.08, 0.06, 1.0));
    ui.border(t, GOLD_TEXT);
    ui.centered("WORLD", t.x + t.w / 2.0, t.y + 28.0, 26.0, GOLD_TEXT);
    for a in 1..=acts.min(6) {
        let b = Rect::new(ui.w / 2.0 - acts.min(6) as f32 * 40.0 + (a - 1) as f32 * 80.0, t.y + 42.0, 76.0, 24.0);
        ui.rect(b, Color::new(0.08, 0.06, 0.05, if a == *act { 1.0 } else { 0.7 }));
        ui.border(b, if a == *act { GOLD_TEXT } else { DIM });
        ui.centered(&format!("ACT {a}"), b.x + b.w / 2.0, b.y + 18.0, 16.0, if a == *act { WHITE } else { DIM });
        if b.contains(ui.mouse) && ui.left {
            *act = a;
        }
    }
    close_button(ui, Rect::new(r.x, r.y - 8.0, r.w + 8.0, 60.0));
    let touch = crate::touch::enabled();
    let hint = match (travel, touch) {
        (true, true) => "Tap a discovered waypoint to travel",
        (true, false) => "Click a discovered waypoint to travel",
        (false, true) => "Travel from the waypoint in Ember Camp",
        (false, false) => "Travel from the waypoint in Ember Camp   ·   Esc: close",
    };
    ui.centered(hint, ui.w / 2.0, r.y + r.h + 26.0, 18.0, WHITE);
    if let Some((area, open)) = tip {
        let name = crate::hud::area_name(area).to_string();
        let line = if area == TOWN { "Town".to_string() } else if open { format!("Area level {area}") } else { "Undiscovered".to_string() };
        ui.tooltip(&name, GOLD_TEXT, &[line]);
    }
    out
}

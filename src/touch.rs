//! On-screen controls for phones: a floating stick on the left, an attack button
//! ringed by skills on the right and two flasks. They appear in portrait windows
//! and whenever the screen has been touched. Without touches the mouse acts as one
//! finger, so the controls also work in a narrow desktop window.
use crate::sim::*;
use macroquad::prelude::*;
use std::sync::atomic::{AtomicBool, Ordering};

pub const ATTACK: usize = 0;
pub const FIREBALL_B: usize = 1;
pub const NOVA_B: usize = 2;
pub const LEAP_B: usize = 3;
pub const DODGE_B: usize = 4;
pub const LIFE_B: usize = 5;
pub const MANA_B: usize = 6;
pub const BUTTONS: usize = 7;

static TOUCHED: AtomicBool = AtomicBool::new(false);

pub fn portrait() -> bool {
    screen_height() > screen_width() * 1.05
}

/// True when the on-screen controls are shown and used.
#[cfg(target_arch = "wasm32")]
extern "C" {
    fn touch_device() -> i32;
    fn haptic(ms: u32);
}

/// Vibrates the phone for `ms` milliseconds where the browser allows it.
pub fn buzz(ms: u32) {
    #[cfg(target_arch = "wasm32")]
    unsafe {
        haptic(ms)
    };
    let _ = ms;
}

/// Called once at start: a browser whose main pointer is a finger starts in
/// touch mode, so even the title screen says "tap".
pub fn detect() {
    #[cfg(target_arch = "wasm32")]
    if unsafe { touch_device() } != 0 {
        TOUCHED.store(true, Ordering::Relaxed);
    }
    // Screenshot runs can ask for the touch layout on a wide window: ASHEN_TOUCH=1.
    #[cfg(not(target_arch = "wasm32"))]
    if std::env::var("ASHEN_TOUCH").is_ok() {
        TOUCHED.store(true, Ordering::Relaxed);
    }
}

pub fn enabled() -> bool {
    // Any touch counts, including on the title and select screens, so touch
    // buttons replace key hints there too.
    if !touches().is_empty() {
        TOUCHED.store(true, Ordering::Relaxed);
    }
    portrait() || TOUCHED.load(Ordering::Relaxed)
}

pub struct Layout {
    /// One hundredth of the short screen side, in pixels.
    pub u: f32,
    pub buttons: [(Vec2, f32); BUTTONS],
    pub stick_home: Vec2,
    pub stick_r: f32,
    /// Where a finger that lands starts the stick.
    pub zone: Rect,
    /// Portrait top bar with the globes and menu buttons.
    pub top: f32,
}

pub fn layout() -> Layout {
    let (w, h) = (screen_width(), screen_height());
    let portrait = portrait();
    // On a short landscape phone the buttons grow so the small ones still clear
    // a fingertip (about 44 points across).
    let side = if h < 560.0 { 0.78 } else { 0.62 };
    let u = w.min(h) / 100.0 * if portrait { 1.0 } else { side };
    // In landscape the controls sit above the globes of the regular HUD.
    let floor = if portrait { h - 3.0 * u } else { h - h * 0.2 };
    let r = |x: f32, y: f32| vec2(w - x * u, floor - y * u);
    let l = |x: f32, y: f32| vec2(x * u, floor - y * u);
    let buttons = [
        (r(17.0, 15.0), 11.5),
        (r(39.5, 9.0), 7.5),
        (r(37.0, 30.0), 7.5),
        (r(18.0, 37.5), 7.5),
        (r(8.5, 51.0), 6.0),
        (l(9.0, 47.0), 5.5),
        (l(22.0, 47.0), 5.5),
    ];
    Layout {
        u,
        buttons,
        stick_home: l(21.0, 18.0),
        stick_r: 13.0 * u,
        zone: Rect::new(0.0, floor - 40.0 * u, w * 0.5, h - (floor - 40.0 * u)),
        top: if portrait { 27.0 * u } else { 0.0 },
    }
}

/// True when a screen point lies on a control, so a tap there is not a move order.
pub fn covers(p: Vec2) -> bool {
    if !enabled() {
        return false;
    }
    let l = layout();
    l.zone.contains(p) || p.y < l.top || l.buttons.iter().any(|(c, r)| c.distance(p) < r * l.u * 1.2)
}

struct Pointer {
    id: u64,
    pos: Vec2,
    started: bool,
}

fn pointers() -> Vec<Pointer> {
    let t = touches();
    if !t.is_empty() {
        TOUCHED.store(true, Ordering::Relaxed);
        return t
            .into_iter()
            .filter(|t| !matches!(t.phase, TouchPhase::Ended | TouchPhase::Cancelled))
            // Touches arrive in physical pixels; the layout (like the mouse) is in
            // logical ones, so on a 2x or 3x phone screen every tap missed its button.
            .map(|t| Pointer { id: t.id, pos: t.position / miniquad::window::dpi_scale(), started: t.phase == TouchPhase::Started })
            .collect();
    }
    if TOUCHED.load(Ordering::Relaxed) {
        return vec![];
    }
    if is_mouse_button_down(MouseButton::Left) {
        return vec![Pointer { id: u64::MAX, pos: Vec2::from(mouse_position()), started: is_mouse_button_pressed(MouseButton::Left) }];
    }
    vec![]
}

#[derive(Default)]
pub struct Touch {
    stick: Option<(u64, Vec2)>,
    /// Stick deflection, -1..1 on each screen axis.
    pub knob: Vec2,
    pub held: [bool; BUTTONS],
    /// Enemy the controls aim at this frame, for the marker under it.
    pub target: Option<Vec2>,
    pub pressed: [bool; BUTTONS],
}

impl Touch {
    pub fn stick_origin(&self) -> Option<Vec2> {
        self.stick.map(|s| s.1)
    }

    pub fn update(&mut self) {
        let l = layout();
        let ps = pointers();
        let mut held = [false; BUTTONS];
        for p in &ps {
            for (i, (c, r)) in l.buttons.iter().enumerate() {
                if c.distance(p.pos) < r * l.u * 1.2 {
                    held[i] = true;
                }
            }
        }
        for i in 0..BUTTONS {
            self.pressed[i] = held[i] && !self.held[i];
        }
        self.held = held;
        // The stick follows the finger that started it.
        if let Some((id, origin)) = self.stick {
            match ps.iter().find(|p| p.id == id) {
                Some(p) => {
                    let d = p.pos - origin;
                    let len = d.length();
                    // Drag past the rim and the base follows, so the stick never runs out.
                    let origin = if len > l.stick_r { p.pos - d / len * l.stick_r } else { origin };
                    self.stick = Some((id, origin));
                    self.knob = (p.pos - origin) / l.stick_r;
                }
                None => {
                    self.stick = None;
                    self.knob = Vec2::ZERO;
                }
            }
        }
        if self.stick.is_none() {
            if let Some(p) = ps.iter().find(|p| p.started && l.zone.contains(p.pos)) {
                self.stick = Some((p.id, p.pos));
                self.knob = Vec2::ZERO;
            }
        }
    }

    pub fn reset(&mut self) {
        *self = Touch::default();
    }

    /// Feed the controls into the step input. `to_world` turns a screen
    /// direction into a world direction, as the WASD keys do.
    pub fn apply(&mut self, g: &Game, input: &mut Input, to_world: impl Fn(Vec2) -> Vec2) {
        let dead = 0.18;
        let k = self.knob.length();
        let dir = if k > dead { to_world(self.knob / k) } else { Vec2::ZERO };
        if dir != Vec2::ZERO {
            input.dir = dir;
        }
        let pos = g.player.pos;
        // Aim at the nearest living enemy in reach, preferring the stick's direction.
        let target = g
            .enemies
            .iter()
            .filter(|e| e.hp > 0.0 && e.pos.distance(pos) < 11.0)
            .min_by(|a, b| {
                let score = |e: &&Enemy| {
                    let to = e.pos - pos;
                    let ahead = if dir != Vec2::ZERO { to.normalize_or_zero().dot(dir) } else { 0.0 };
                    to.length() * (1.25 - ahead * 0.35)
                };
                score(a).total_cmp(&score(b))
            })
            .map(|e| e.pos);
        self.target = target;
        let facing = if dir != Vec2::ZERO { dir } else { g.player.facing };
        // A tap on the ground keeps the aim of the tap; the controls aim for themselves.
        if dir != Vec2::ZERO || self.held.iter().any(|&h| h) {
            input.aim = target.unwrap_or(pos + facing * 5.0);
        }
        if self.held[ATTACK] {
            if target.is_some() {
                input.primary = true;
                input.primary_pressed |= self.pressed[ATTACK];
            } else if self.pressed[ATTACK] {
                // Nothing to fight: pick up the closest drop instead.
                input.pick = g
                    .drops
                    .iter()
                    .enumerate()
                    .filter(|(_, d)| d.pos.distance(pos) < 5.0)
                    .min_by(|a, b| a.1.pos.distance(pos).total_cmp(&b.1.pos.distance(pos)))
                    .map(|(i, _)| i);
            }
        }
        input.skills[0] |= self.held[FIREBALL_B];
        input.skills[1] |= self.held[NOVA_B];
        input.skills[2] |= self.held[LEAP_B];
        input.dodge |= self.pressed[DODGE_B];
        input.life_flask |= self.pressed[LIFE_B];
        input.mana_flask |= self.pressed[MANA_B];
    }
}

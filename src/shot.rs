//! Screenshot runs for checking the look: `ASHEN_SHOT=<scene> ASHEN_OUT=<file.png>`.
//! The scene is staged, a number of frames pass, the frame is saved and the game exits.
use crate::sim::*;
use crate::ui::Panel;
use macroquad::prelude::*;
use std::cell::Cell;

pub struct Shot {
    scene: String,
    out: String,
    frames: Cell<u32>,
}

impl Shot {
    pub fn from_env() -> Option<Shot> {
        if cfg!(target_arch = "wasm32") {
            return None;
        }
        let scene = std::env::var("ASHEN_SHOT").ok()?;
        let out = std::env::var("ASHEN_OUT").unwrap_or_else(|_| format!("{scene}.png"));
        Some(Shot { scene, out, frames: Cell::new(0) })
    }

    pub fn setup(&self, g: &mut Game, front: &mut u8, panel: &mut Panel, map: &mut bool, paused: &mut bool, help: &mut bool) {
        let mut rng = crate::rng::Rng::new(7);
        // A seasoned character so the panels have something to show.
        g.player.level = 14;
        g.player.points = 3;
        g.player.xp = g.player.xp_needed() * 62 / 100;
        g.max_area = 11;
        g.gold = 1240;
        for i in 0..4 {
            g.player.equipped[i] = Some(crate::items::roll_item(&mut rng, 10, 1.0));
            while g.player.equipped[i].as_ref().unwrap().slot != crate::items::SLOTS[i] {
                g.player.equipped[i] = Some(crate::items::roll_item(&mut rng, 10, 1.0));
            }
        }
        for _ in 0..17 {
            g.player.inventory.push(crate::items::roll_item(&mut rng, 10, 0.6));
        }
        g.player.gems = vec![crate::items::Support::Pierce, crate::items::Support::Leech, crate::items::Support::Haste];
        g.player.sockets[FIREBALL][0] = Some(crate::items::Support::Multishot);
        *front = 2;
        match self.scene.as_str() {
            "title" => *front = 0,
            "select" => *front = 1,
            "help" => *help = true,
            "town" => {}
            "waypoint" => { g.player.pos = WAYPOINT_POS + vec2(-1.5, -2.5); }
            "talk" => { g.player.pos = Npc::Vendor.pos() + vec2(1.2, 1.0); }
            "camp_south" => { g.player.pos = vec2(18.0, 26.0); }
            "gate_camp" => { g.player.pos = vec2(31.0, 17.0); }
            "inventory" => *panel = Panel::Inventory,
            "inventory_pick" => { *panel = Panel::Inventory; crate::ui::pick(2); }
            "gems" => *panel = Panel::Gems,
            "passives" => *panel = Panel::Passives,
            "passives_pick" => { *panel = Panel::Passives; crate::ui::pick_passive(1); }
            "character" => *panel = Panel::Character,
            "options" => *panel = Panel::Options,
            "vendor" => { *panel = Panel::Vendor; g.gold = 120; }
            "vendor_pick" => { *panel = Panel::Vendor; g.gold = 120; crate::ui::pick_sell(3); }
            "vendor_buy" => { *panel = Panel::Vendor; g.gold = 120; crate::ui::pick_buy(2); }
            "stash" => *panel = Panel::Stash,
            "world" => *panel = Panel::Waypoint,
            "world2" => { g.max_area = 16; g.enter_area(10); g.enemies.clear(); *panel = Panel::Waypoint; }
            "pause" => { g.enter_area(3); *paused = true; }
            "map" => {
                g.enter_area(3);
                // Walk partway in so the automap has something to show.
                for k in 3..34 {
                    g.player.pos = g.level.at(k as f32 * 2.0).0;
                    g.update(&Input::default(), 0.0);
                }
                g.enemies.clear();
                *map = true;
            }
            "field" | "loot" => {
                g.enter_area(3);
                if self.scene == "loot" { g.enemies.clear(); }
                g.player.pos = g.level.at(26.0).0;
                for (k, r) in [crate::items::Rarity::Rare, crate::items::Rarity::Unique, crate::items::Rarity::Magic].into_iter().enumerate() {
                    let mut it = crate::items::roll_item(&mut rng, 10, 1.0);
                    it.rarity = r;
                    g.drops.push(Drop { pos: g.player.pos + vec2(1.5 + k as f32 * 1.4, -1.0), loot: Loot::Item(it) });
                }
            }
            "bestiary" | "hit" => {
                g.enter_area(3);
                g.enemies.clear();
                g.player.pos = g.level.at(26.0).0;
                let at = g.player.pos;
                for (k, kind) in [Kind::Skeleton, Kind::Archer, Kind::Brute, Kind::Skeleton].into_iter().enumerate() {
                    g.spawn(kind, at + vec2(4.0 + k as f32 * 2.2, -3.5 + k as f32 * 2.2), if k == 2 { Some(Modifier::Burning) } else { None });
                }
                for e in &mut g.enemies {
                    e.hp *= 0.6;
                }
                for (k, code) in [0.0f32, 2.0, 1.0].into_iter().enumerate() {
                    g.fx.push(Fx { kind: FxKind::Death, pos: at + vec2(-3.0 + k as f32 * 1.6, 2.0 + k as f32), radius: if code == 2.0 { 0.75 } else { 0.4 }, dir: vec2(code, 0.0), t: -0.0, life: 9.0 });
                }
            }
            "exit" => {
                g.enter_area(3);
                g.enemies.clear();
                g.player.pos = g.level.back_start() - (g.level.exit() - g.level.back_start()).normalize() * 4.0;
            }
            "gate" => {
                g.enter_area(4);
                g.enemies.clear();
                let (neck, d) = g.level.gate();
                g.player.pos = neck - d * 6.0;
            }
            "boss" => {
                g.enter_area(4);
                g.enemies.retain(|e| e.kind == Kind::Boss);
                let (neck, d) = g.level.gate();
                g.player.pos = g.level.arena() - d * 4.0 + d.perp() * 2.0;
                let _ = neck;
            }
            "levelup" => {
                g.enter_area(1);
                g.enemies.clear();
                g.player.pos = g.level.at(26.0).0;
                g.fx.push(Fx { kind: FxKind::LevelUp, pos: g.player.pos, radius: 1.0, dir: Vec2::X, t: 0.0, life: 1000.0 });
            }
            "fx" | "fx_early" => {
                g.enter_area(3);
                g.enemies.clear();
                g.player.pos = g.level.at(26.0).0;
                let at = g.player.pos;
                for (kind, d, r) in [(FxKind::Nova, vec2(-3.5, 3.5), 3.0), (FxKind::Slam, vec2(3.5, -3.5), 2.6), (FxKind::Burst, vec2(4.0, 3.0), 1.6), (FxKind::Swing, vec2(0.0, 0.0), 1.8)] {
                    g.fx.push(Fx { kind, pos: at + d, radius: r, dir: vec2(1.0, 1.0).normalize(), t: 0.0, life: if kind == FxKind::Swing { 4.2 } else { 3.4 } });
                }
            }
            "area" => {
                let a = std::env::var("ASHEN_AREA").ok().and_then(|v| v.parse().ok()).unwrap_or(1);
                g.enter_area(a);
                g.enemies.clear();
                g.player.pos = g.level.at(30.0).0;
            }
            "run" => {
                g.enter_area(1);
                g.enemies.clear();
                g.player.pos = g.level.at(20.0).0;
                g.player.move_to = Some(g.level.at(60.0).0);
            }
            "lowlife" => { g.enter_area(3); g.player.cooldowns[FIREBALL] = 4.0; g.enemies.clear(); g.player.pos = g.level.at(26.0).0; g.player.flasks = [1.2, 2.4]; }
            "death" => { g.enter_area(2); g.dead = true; }
            _ => {}
        }
        let st = g.player.stats();
        g.player.hp = match self.scene.as_str() { "boss" => st.max_hp * 0.7, "lowlife" => st.max_hp * 0.12, "death" => 0.0, _ => st.max_hp };
        g.player.mana = st.max_mana * 0.8;
        g.message.1 = 0.0;
    }

    /// Per-frame staging for moments too short to set up once.
    pub fn stage(&self, g: &mut Game) {
        if self.scene == "levelup" {
            for f in &mut g.fx {
                f.life = 2.2;
                f.t = 0.45;
            }
        }
        if self.scene == "fx_early" {
            for f in &mut g.fx {
                f.t = f.life * 0.18;
            }
        }
        if self.scene == "hit" && self.frames.get() >= 86 {
            for e in &mut g.enemies {
                e.flash = 0.1 - (self.frames.get() - 86) as f32 * 0.016;
            }
        }
    }

    pub fn frame(&self) {
        let n = self.frames.get() + 1;
        self.frames.set(n);
        if n == 90 {
            get_screen_data().export_png(&self.out);
            std::process::exit(0);
        }
    }
}

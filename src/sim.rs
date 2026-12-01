//! Game rules. No drawing or input reading here: everything is driven by `Input` and `dt`.
use crate::items::*;
use crate::rng::Rng;
use macroquad::math::{vec2, Vec2};

/// Every area fits in a square this size (see `level.rs`).
pub const ARENA: f32 = crate::level::WORLD;
pub const BOSS_NAME: &str = "Vashra, the Coil Mother";
/// Area 0 is the town: no enemies, a stash, a trader and a waypoint.
pub const TOWN: u32 = 0;
/// Every fourth area ends in the boss's arena; its gate opens when she falls.
pub fn has_boss(area: u32) -> bool {
    area > 0 && area % 4 == 0
}
/// Explored-map cells are this many world units across.
pub const MAP_CELL: f32 = 2.0;
pub const MAP_CELLS: usize = (ARENA / MAP_CELL) as usize;
pub const STASH_POS: Vec2 = Vec2::new(13.0, 22.5);
pub const VENDOR_POS: Vec2 = Vec2::new(22.5, 12.5);
pub const WAYPOINT_POS: Vec2 = Vec2::new(25.0, 24.0);
pub const SMITH_POS: Vec2 = Vec2::new(15.5, 12.5);
pub const STASH_SIZE: usize = 60;
/// Backpack cells: a 12 by 5 grid.
pub const INVENTORY_SIZE: usize = 60;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Npc {
    Stash,
    Vendor,
    Smith,
    Waypoint,
}
impl Npc {
    pub const ALL: [Npc; 4] = [Npc::Stash, Npc::Vendor, Npc::Smith, Npc::Waypoint];
    pub fn pos(self) -> Vec2 {
        match self {
            Npc::Stash => STASH_POS,
            Npc::Vendor => VENDOR_POS,
            Npc::Smith => SMITH_POS,
            Npc::Waypoint => WAYPOINT_POS,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Npc::Stash => "Stash",
            Npc::Vendor => "Orla, the Trader",
            Npc::Smith => "Brannoc, the Weaponsmith",
            Npc::Waypoint => "Waypoint",
        }
    }
}

/// Gold a trader pays for an item.
pub fn sell_price(i: &Item) -> u32 {
    (match i.rarity {
        Rarity::Normal => 2,
        Rarity::Magic => 6,
        Rarity::Rare => 18,
        _ => 40,
    }) + i.mods.len() as u32
}
pub fn buy_price(i: &Item) -> u32 {
    sell_price(i) * 4
}

pub const STRIKE: usize = 0;
pub const FIREBALL: usize = 1;
pub const NOVA: usize = 2;
pub const LEAP: usize = 3;

pub struct SkillDef {
    pub name: &'static str,
    pub mana: f32,
    pub cooldown: f32,
    pub damage: f32,
}
pub const SKILLS: [SkillDef; 4] = [
    SkillDef { name: "Strike", mana: 0.0, cooldown: 0.42, damage: 16.0 },
    SkillDef { name: "Fireball", mana: 9.0, cooldown: 0.5, damage: 22.0 },
    SkillDef { name: "Frost Nova", mana: 18.0, cooldown: 4.0, damage: 20.0 },
    SkillDef { name: "Leap Slam", mana: 14.0, cooldown: 3.0, damage: 30.0 },
];

const DODGE_TIME: f32 = 0.32;
const DODGE_COOLDOWN: f32 = 0.75;
const LEAP_TIME: f32 = 0.4;
const LEAP_RANGE: f32 = 7.0;
const STRIKE_RANGE: f32 = 1.5;

#[derive(Default, Clone)]
pub struct Input {
    /// Cursor position in world units.
    pub aim: Vec2,
    /// Direction from movement keys, in world units.
    pub dir: Vec2,
    /// Left button held on the world (not on UI).
    pub primary: bool,
    pub primary_pressed: bool,
    /// Skills 1..3 held.
    pub skills: [bool; 3],
    pub dodge: bool,
    pub life_flask: bool,
    pub mana_flask: bool,
    /// Index of a ground item whose label was clicked.
    pub pick: Option<usize>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Sound {
    Swing,
    Hit,
    Fire,
    Nova,
    Slam,
    Dodge,
    Hurt,
    Death,
    Drop,
    Rare,
    Pick,
    Level,
    Drink,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Skeleton,
    Archer,
    Brute,
    Boss,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Modifier {
    Hasted,
    Armoured,
    Burning,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Attack {
    Melee,
    Arrow,
    /// Circle on the ground at a fixed point.
    Slam,
    Ring,
    Summon,
}

#[derive(Clone, Copy, Debug)]
pub enum Ai {
    Idle,
    Chase,
    Windup { attack: Attack, t: f32, total: f32, target: Vec2 },
    Recover(f32),
}

pub struct Enemy {
    /// Stable for the lifetime of an area, including after other enemies die.
    pub id: u32,
    pub kind: Kind,
    pub pos: Vec2,
    pub hp: f32,
    pub max_hp: f32,
    pub radius: f32,
    pub ai: Ai,
    pub rare: Option<Modifier>,
    pub chill: f32,
    pub flash: f32,
    pub facing: f32,
    pub(crate) pattern: usize,
}

pub struct Shot {
    pub pos: Vec2,
    pub vel: Vec2,
    pub life: f32,
    pub damage: f32,
    pub hostile: bool,
    pierce: u32,
    leech: f32,
    splash: f32,
    hit: Vec<usize>,
}

#[derive(Clone, Copy, PartialEq)]
pub enum FxKind {
    Swing,
    Nova,
    Slam,
    Burst,
    Heal,
    EnemySlam,
    /// A body falling apart and its remains; `dir.x` holds the enemy kind
    /// (0 skeleton, 1 archer, 2 brute, 3 boss).
    Death,
    /// A column of golden light on the hero after gaining a level.
    LevelUp,
}

pub struct Fx {
    pub kind: FxKind,
    pub pos: Vec2,
    pub radius: f32,
    pub dir: Vec2,
    pub t: f32,
    pub life: f32,
}

pub struct FloatText {
    pub pos: Vec2,
    pub text: String,
    pub t: f32,
    pub crit: bool,
    pub on_player: bool,
}

pub enum Loot {
    Item(Item),
    Gem(Support),
}

pub struct Drop {
    pub pos: Vec2,
    pub loot: Loot,
}

pub struct Player {
    pub pos: Vec2,
    pub facing: Vec2,
    /// Current velocity; eases toward the wanted direction so starts and stops are smooth.
    pub vel: Vec2,
    pub hp: f32,
    pub mana: f32,
    pub level: u32,
    pub xp: u32,
    pub points: u32,
    pub passives: [bool; 16],
    pub equipped: [Option<Item>; 4],
    pub inventory: Vec<Item>,
    pub gems: Vec<Support>,
    pub sockets: [[Option<Support>; 2]; 4],
    pub cooldowns: [f32; 4],
    pub flasks: [f32; 2],
    pub flask_active: [f32; 2],
    pub dodge_t: f32,
    pub dodge_cd: f32,
    dodge_dir: Vec2,
    /// Remaining time, start, destination.
    pub leap: Option<(f32, Vec2, Vec2)>,
    pub move_to: Option<Vec2>,
    pub swing: f32,
    pub walk: f32,
    pub flash: f32,
}

#[derive(Default)]
pub struct Stats {
    pub damage: f32,
    pub max_hp: f32,
    pub max_mana: f32,
    pub speed: f32,
    pub crit: f32,
    pub armour: f32,
    pub leech: f32,
    pub mana_regen: f32,
    pub cooldown: f32,
    pub area: f32,
}

impl Player {
    fn new() -> Self {
        let mut passives = [false; 16];
        passives[0] = true;
        let mut p = Player {
            pos: Vec2::ZERO,
            facing: vec2(1.0, 0.0),
            vel: Vec2::ZERO,
            hp: 0.0,
            mana: 0.0,
            level: 1,
            xp: 0,
            points: 1,
            passives,
            equipped: [None, None, None, None],
            inventory: vec![],
            gems: vec![Support::Multishot],
            sockets: [[None; 2]; 4],
            cooldowns: [0.0; 4],
            flasks: [3.0; 2],
            flask_active: [0.0; 2],
            dodge_t: 0.0,
            dodge_cd: 0.0,
            dodge_dir: Vec2::ZERO,
            leap: None,
            move_to: None,
            swing: 0.0,
            walk: 0.0,
            flash: 0.0,
        };
        let s = p.stats();
        p.hp = s.max_hp;
        p.mana = s.max_mana;
        p
    }

    pub fn stats(&self) -> Stats {
        let l = self.level as f32 - 1.0;
        let mut s = Stats {
            damage: 1.0 + l * 0.08,
            max_hp: 110.0 + l * 12.0,
            max_mana: 60.0 + l * 5.0,
            speed: 5.2,
            crit: 5.0,
            armour: 0.0,
            leech: 0.0,
            mana_regen: 4.0,
            cooldown: 1.0,
            area: 1.0,
        };
        let (mut dmg, mut spd, mut cd, mut area) = (0.0, 0.0, 0.0, 0.0);
        let item_mods = self.equipped.iter().flatten().flat_map(|i| i.mods.iter().copied());
        let tree_mods = (1..TREE.len()).filter(|&i| self.passives[i]).map(|i| (TREE[i].stat, TREE[i].value));
        for (stat, v) in item_mods.chain(tree_mods) {
            match stat {
                Stat::Damage => dmg += v,
                Stat::Life => s.max_hp += v,
                Stat::Mana => s.max_mana += v,
                Stat::Speed => spd += v,
                Stat::Crit => s.crit += v,
                Stat::Armour => s.armour += v,
                Stat::Leech => s.leech += v,
                Stat::ManaRegen => s.mana_regen += v,
                Stat::CooldownRec => cd += v,
                Stat::Area => area += v,
            }
        }
        s.damage *= 1.0 + dmg / 100.0;
        s.speed *= 1.0 + spd.min(60.0) / 100.0;
        s.cooldown = 1.0 / (1.0 + cd / 100.0);
        s.area = 1.0 + area / 100.0;
        s
    }

    pub fn xp_needed(&self) -> u32 {
        40 + self.level * self.level * 20
    }
    pub fn has_support(&self, skill: usize, s: Support) -> bool {
        self.sockets[skill].contains(&Some(s))
    }
    pub fn mana_cost(&self, skill: usize) -> f32 {
        SKILLS[skill].mana * if self.has_support(skill, Support::Brutality) { 1.4 } else { 1.0 }
    }
    pub fn invulnerable(&self) -> bool {
        self.dodge_t > 0.0 || self.leap.is_some()
    }
}

pub struct Game {
    pub rng: Rng,
    pub player: Player,
    pub enemies: Vec<Enemy>,
    pub shots: Vec<Shot>,
    pub fx: Vec<Fx>,
    pub texts: Vec<FloatText>,
    pub drops: Vec<Drop>,
    pub pillars: Vec<(Vec2, f32)>,
    pub area: u32,
    /// Changes with every generated area; scenery is built from it.
    pub seed: u32,
    pub portal: Option<Vec2>,
    pub dead: bool,
    pub sounds: Vec<Sound>,
    pub message: (String, f32),
    pub shake: f32,
    pub kills: u32,
    pub(crate) next_enemy_id: u32,
    target: Option<usize>,
    picking: Option<usize>,
    /// Damage dealt during the current step, as (enemy id, damage).
    /// The browser adapter forwards these to the room leader so shared
    /// enemies take damage on every screen.
    pub hits: Vec<(u32, f32)>,
    /// True when this world is a shared frame: enemies are replaced by the
    /// room leader's frame and the local enemy simulation is not run.
    pub shared: bool,
    /// Sequence number for hits sent to the room leader; increases per batch.
    pub hit_sequence: u32,
    /// Furthest area reached; the waypoint offers 1..=max_area.
    pub max_area: u32,
    /// Area a town portal returns to.
    pub return_area: u32,
    pub stash: Vec<Item>,
    pub gold: u32,
    pub vendor_stock: Vec<Item>,
    /// The weaponsmith only sells weapons.
    pub smith_stock: Vec<Item>,
    /// Walkable shape of the current area.
    pub level: crate::level::Level,
    /// Fixed for the session, so an area keeps its layout when revisited (a new game, a new world).
    pub world_seed: u32,
    /// Cells of each area the player has seen, for the automap.
    pub explored: std::collections::HashMap<u32, Vec<bool>>,
    /// Closed gate between the boss's arena and the way out.
    pub gate: Option<Vec2>,
}

impl Game {
    /// Replace a replicated enemy list without retargeting a projectile to an unrelated enemy.
    pub(crate) fn replace_enemies(&mut self, enemies: Vec<Enemy>) {
        let old_ids: Vec<_> = self.enemies.iter().map(|enemy| enemy.id).collect();
        let new_indices: std::collections::HashMap<_, _> = enemies.iter().enumerate().map(|(i, enemy)| (enemy.id, i)).collect();
        self.target = self.target.and_then(|i| old_ids.get(i)).and_then(|id| new_indices.get(id)).copied();
        for shot in &mut self.shots {
            shot.hit = shot.hit.iter().filter_map(|i| old_ids.get(*i)).filter_map(|id| new_indices.get(id).copied()).collect();
        }
        if self.shared {
            let (gone, _): (Vec<Enemy>, Vec<Enemy>) = std::mem::take(&mut self.enemies).into_iter().partition(|e| !new_indices.contains_key(&e.id));
            for e in &gone {
                self.reward(e);
            }
        }
        self.enemies = enemies;
    }

    pub fn new(seed: u64) -> Self {
        let mut g = Game {
            rng: Rng::new(seed),
            player: Player::new(),
            enemies: vec![],
            shots: vec![],
            fx: vec![],
            texts: vec![],
            drops: vec![],
            pillars: vec![],
            area: 1,
            seed: 0,
            portal: None,
            dead: false,
            sounds: vec![],
            message: (String::new(), 0.0),
            shake: 0.0,
            kills: 0,
            next_enemy_id: 1,
            target: None,
            picking: None,
            hits: vec![],
            shared: false,
            hit_sequence: 1,
            max_area: 1,
            return_area: 1,
            stash: vec![],
            gold: 0,
            vendor_stock: vec![],
            smith_stock: vec![],
            level: crate::level::Level::new(TOWN, 0),
            world_seed: 0,
            explored: Default::default(),
            gate: None,
        };
        g.world_seed = g.rng.next_u64() as u32;
        g.enter_area(TOWN);
        g
    }

    /// A new game placed straight into the first combat area (tests).
    #[cfg(test)]
    pub fn field(seed: u64) -> Self {
        let mut g = Game::new(seed);
        g.enter_area(1);
        g
    }

    pub fn enter_area(&mut self, area: u32) {
        self.arrive(area, false);
    }

    /// Walk into a neighbouring area: forward arrives at its way in, back at its way out.
    fn walk_to(&mut self, area: u32, back: bool) {
        let (hp, mana, flasks) = (self.player.hp, self.player.mana, self.player.flasks);
        self.arrive(area, back);
        // Walking on is not a rest: life, mana and flasks carry over.
        if area != TOWN {
            self.player.hp = hp;
            self.player.mana = mana;
            self.player.flasks = flasks;
        }
        self.say(crate::hud::area_name(area).to_string());
    }

    /// Rebuild the area's shape when a party leader's frame names another layout.
    pub fn adopt_seed(&mut self, seed: u32) {
        if seed != self.seed {
            self.seed = seed;
            self.level = crate::level::Level::new(self.area, seed);
            self.player.pos = self.level.clamp(self.player.pos, 0.4);
        }
    }

    fn arrive(&mut self, area: u32, back: bool) {
        self.area = area;
        self.gate = None;
        self.next_enemy_id = 1;
        self.enemies.clear();
        self.shots.clear();
        self.fx.clear();
        self.texts.clear();
        self.drops.clear();
        self.pillars.clear();
        self.portal = None;
        self.target = None;
        self.picking = None;
        self.dead = false;
        let s = self.player.stats();
        let p = &mut self.player;

        p.hp = s.max_hp;
        p.mana = s.max_mana;
        p.flasks = [3.0; 2];
        p.flask_active = [0.0; 2];
        p.cooldowns = [0.0; 4];
        p.dodge_t = 0.0;
        p.leap = None;
        p.move_to = None;

        self.seed = (crate::mesh::hash(self.world_seed ^ area.wrapping_mul(0x9E37_79B9)) * 4.0e9) as u32 ^ area;
        self.level = crate::level::Level::new(area, self.seed);
        self.player.pos = if back { self.level.back_start() } else { self.level.start() };
        self.explored.entry(area).or_insert_with(|| vec![false; MAP_CELLS * MAP_CELLS]);
        if area == TOWN {
            // The trader restocks every visit.
            let level = self.max_area;
            self.vendor_stock = (0..6).map(|i| roll_item(&mut self.rng, level, if i < 2 { 1.0 } else { 0.0 })).collect();
            let mut weapons = vec![];
            for i in 0..200 {
                if weapons.len() >= 6 { break; }
                let it = roll_item(&mut self.rng, level, if i % 3 == 0 { 1.0 } else { 0.3 });
                if it.slot == Slot::Weapon { weapons.push(it); }
            }
            self.smith_stock = weapons;
            self.pillars = vec![(SMITH_POS, 0.6), (STASH_POS, 0.85), (VENDOR_POS, 0.5), (VENDOR_POS + vec2(-0.4, 1.0), 0.7), (vec2(18.0, 19.0), 0.8)];
            self.say("Ember Camp. Stash, traders and waypoint are here.".into());
            return;
        }
        self.max_area = self.max_area.max(area);
        self.return_area = area;
        // Packs line the path from the entrance to the boss's arena, a few to a clearing.
        let total = self.level.length();
        let mut packs: Vec<Vec2> = vec![];
        let mut along = 14.0;
        while along < total - 14.0 {
            let (c, w, d) = self.level.at(along);
            let side = self.rng.range(-1.0, 1.0) * (w - 2.2).max(0.0);
            packs.push(c + d.perp() * side);
            if w > 7.0 {
                // Clearings hold a second pack.
                packs.push(c - d.perp() * side * 0.6 + d * 2.5);
            }
            along += self.rng.range(10.0, 14.0);
        }
        let boss_pos = self.level.arena();
        self.pillars = self.level.props(self.seed).into_iter().filter_map(|(p, k, sz)| k.solid().map(|r| (p, r * sz))).collect();
        if has_boss(area) {
            let (neck, _) = self.level.gate();
            self.gate = Some(neck);
            self.pillars.push((neck, 2.9));
        } else {
            // Without a boss the arena holds a guardian pack.
            packs.push(boss_pos);
        }
        for (i, c) in packs.into_iter().enumerate() {
            let guardian = !has_boss(area) && c == boss_pos;
            let rare = if i % 3 == 2 || guardian {
                Some([Modifier::Hasted, Modifier::Armoured, Modifier::Burning][self.rng.below(3)])
            } else {
                None
            };
            let n = 3 + self.rng.below(3);
            for j in 0..n {
                // A party shares one frame of at most 60 monsters; leave room for summons.
                if self.enemies.len() >= 52 {
                    break;
                }
                let kind = match self.rng.below(10) {
                    0..=5 => Kind::Skeleton,
                    6..=8 => Kind::Archer,
                    _ => Kind::Brute,
                };
                let off = vec2(self.rng.range(-1.8, 1.8), self.rng.range(-1.8, 1.8));
                let at = self.level.clamp(c + off, 0.6);
                self.spawn(kind, at, if j == 0 { rare } else { None });
            }
        }
        if has_boss(area) {
            self.spawn(Kind::Boss, boss_pos, None);
            self.say(format!("{}: {BOSS_NAME} bars the way", crate::hud::area_name(area)));
        } else {
            self.say(crate::hud::area_name(area).to_string());
        }
    }

    /// The NPC within reach of the player, if any.
    pub fn npc_near(&self) -> Option<Npc> {
        if self.area != TOWN {
            return None;
        }
        Npc::ALL.into_iter().find(|n| n.pos().distance(self.player.pos) < 2.3)
    }

    /// Open a town portal: from an area to town, or from town back.
    pub fn town_portal(&mut self) {
        if self.area == TOWN {
            let back = self.return_area.max(1);
            self.enter_area(back);
        } else {
            self.enter_area(TOWN);
        }
    }

    pub fn to_stash(&mut self, i: usize) {
        if i < self.player.inventory.len() && self.stash.len() < STASH_SIZE {
            let it = self.player.inventory.remove(i);
            self.stash.push(it);
        }
    }
    pub fn from_stash(&mut self, i: usize) {
        if i < self.stash.len() && self.player.inventory.len() < INVENTORY_SIZE {
            let it = self.stash.remove(i);
            self.player.inventory.push(it);
        }
    }
    pub fn sell(&mut self, i: usize) {
        if i < self.player.inventory.len() {
            let it = self.player.inventory.remove(i);
            self.gold += sell_price(&it);
        }
    }
    pub fn buy(&mut self, i: usize) -> bool {
        self.buy_from(false, i)
    }
    pub fn buy_from(&mut self, smith: bool, i: usize) -> bool {
        let gold = self.gold;
        let full = self.player.inventory.len() >= INVENTORY_SIZE;
        let stock = if smith { &mut self.smith_stock } else { &mut self.vendor_stock };
        if i < stock.len() && !full && gold >= buy_price(&stock[i]) {
            let it = stock.remove(i);
            self.gold -= buy_price(&it);
            self.player.inventory.push(it);
            return true;
        }
        false
    }

    fn say(&mut self, text: String) {
        self.message = (text, 3.5);
    }

    pub fn spawn(&mut self, kind: Kind, pos: Vec2, rare: Option<Modifier>) {
        let (hp, radius) = match kind {
            Kind::Skeleton => (40.0, 0.4),
            Kind::Archer => (28.0, 0.38),
            Kind::Brute => (110.0, 0.65),
            Kind::Boss => (900.0, 1.1),
        };
        let hp = hp * (1.0 + self.area.saturating_sub(1) as f32 * 0.45) * if rare.is_some() { 3.0 } else { 1.0 };
        let pos = self.resolve(pos, radius);
        let id = self.next_enemy_id;
        self.next_enemy_id = self.next_enemy_id.checked_add(1).expect("enemy id exhausted");
        self.enemies.push(Enemy {
            id,
            kind,
            pos,
            hp,
            max_hp: hp,
            radius: radius * if rare.is_some() { 1.25 } else { 1.0 },
            ai: Ai::Idle,
            rare,
            chill: 0.0,
            flash: 0.0,
            facing: 1.0,
            pattern: 0,
        });
    }

    /// Pushes a body out of pillars and walls.
    pub fn resolve(&self, mut p: Vec2, r: f32) -> Vec2 {
        for &(c, cr) in &self.pillars {
            let d = p - c;
            let min = r + cr;
            if d.length_squared() < min * min {
                p = c + d.try_normalize().unwrap_or(Vec2::X) * min;
            }
        }
        self.level.clamp(p, r)
    }

    pub fn enemy_at(&self, p: Vec2) -> Option<usize> {
        self.enemies
            .iter()
            .enumerate()
            .filter(|(_, e)| e.pos.distance(p) < e.radius + 0.6)
            .min_by(|a, b| a.1.pos.distance(p).total_cmp(&b.1.pos.distance(p)))
            .map(|(i, _)| i)
    }

    /// Drain the damage dealt during this step, leaving the list empty.
    pub fn drain_hits(&mut self) -> Vec<(u32, f32)> {
        std::mem::take(&mut self.hits)
    }

    pub fn update(&mut self, input: &Input, dt: f32) {
        self.message.1 -= dt;
        self.shake = (self.shake - dt * 2.0).max(0.0);
        for f in &mut self.fx {
            f.t += dt;
        }
        self.fx.retain(|f| f.t < f.life);
        for t in &mut self.texts {
            t.t += dt;
        }
        self.texts.retain(|t| t.t < 0.8);
        if self.dead {
            return;
        }
        self.update_player(input, dt);
        if !self.shared {
            self.update_enemies(dt);
        }
        self.update_shots(dt);
        if !self.shared {
            self.reap();
        }
    }

    fn update_player(&mut self, input: &Input, dt: f32) {
        let s = self.player.stats();
        let p = &mut self.player;
        for c in &mut p.cooldowns {
            *c -= dt;
        }
        p.dodge_cd -= dt;
        p.swing -= dt;
        p.flash -= dt;
        for i in 0..2 {
            if p.flask_active[i] > 0.0 {
                p.flask_active[i] -= dt;
                // 45% over two seconds.
                if i == 0 {
                    p.hp += s.max_hp * 0.225 * dt;
                } else {
                    p.mana += s.max_mana * 0.3 * dt;
                }
            }
        }
        p.mana = (p.mana + s.mana_regen * dt).min(s.max_mana);
        p.hp = p.hp.min(s.max_hp);

        for (i, want) in [input.life_flask, input.mana_flask].into_iter().enumerate() {
            if want && p.flasks[i] >= 1.0 && p.flask_active[i] <= 0.0 {
                p.flasks[i] -= 1.0;
                p.flask_active[i] = 2.0;
                self.sounds.push(Sound::Drink);
                self.fx.push(Fx { kind: FxKind::Heal, pos: p.pos, radius: 0.8, dir: Vec2::X, t: 0.0, life: 0.5 });
            }
        }

        // Leap in progress: nothing else can be done.
        if let Some((t, from, to)) = p.leap {
            let t = t - dt;
            p.pos = from.lerp(to, 1.0 - (t / LEAP_TIME).max(0.0));
            if t <= 0.0 {
                p.leap = None;
                self.player.pos = self.resolve(to, 0.4);
                let radius = 2.4 * self.area_of(LEAP);
                let at = self.player.pos;
                self.area_hit(at, radius, LEAP, 0.0);
                self.fx.push(Fx { kind: FxKind::Slam, pos: at, radius, dir: Vec2::X, t: 0.0, life: 0.4 });
                self.sounds.push(Sound::Slam);
                self.shake = 0.35;
            } else {
                p.leap = Some((t, from, to));
            }
            return;
        }

        let aim_dir = (input.aim - p.pos).try_normalize().unwrap_or(p.facing);

        // Dodge roll cancels anything and ignores damage.
        if input.dodge && p.dodge_cd <= 0.0 {
            p.dodge_t = DODGE_TIME;
            p.dodge_cd = DODGE_COOLDOWN;
            p.dodge_dir = input.dir.try_normalize().unwrap_or(aim_dir);
            p.facing = p.dodge_dir;
            p.move_to = None;
            self.target = None;
            self.picking = None;
            self.sounds.push(Sound::Dodge);
        }
        if p.dodge_t > 0.0 {
            p.dodge_t -= dt;
            let next = p.pos + p.dodge_dir * 12.0 * dt;
            self.player.pos = self.resolve(next, 0.4);
            return;
        }

        for k in 0..3 {
            if input.skills[k] {
                self.cast(k + 1, input.aim);
            }
        }
        if self.player.leap.is_some() {
            return;
        }

        // Left button: attack the enemy under the cursor, otherwise walk there.
        if let Some(i) = input.pick {
            self.picking = Some(i);
            self.target = None;
        } else if input.primary {
            if input.primary_pressed {
                self.picking = None;
                self.target = self.enemy_at(input.aim);
            }
            if self.picking.is_none() {
                if self.target.is_none() {
                    self.target = self.enemy_at(input.aim);
                }
                self.player.move_to = Some(input.aim);
            }
        }

        let mut dir = Vec2::ZERO;
        let p = &mut self.player;
        if input.dir != Vec2::ZERO {
            dir = input.dir.normalize();
            p.move_to = None;
            self.picking = None;
        } else if let Some(i) = self.target.filter(|&i| i < self.enemies.len()) {
            let e = &self.enemies[i];
            let to = e.pos - p.pos;
            if to.length() <= STRIKE_RANGE + e.radius {
                p.move_to = None;
                let at = e.pos;
                self.cast(STRIKE, at);
                // A single click is one attack; holding keeps attacking.
                if !input.primary && self.player.swing > 0.0 {
                    self.target = None;
                }
            } else {
                dir = to.normalize();
            }
        } else if let Some(i) = self.picking.filter(|&i| i < self.drops.len()) {
            let to = self.drops[i].pos - p.pos;
            if to.length() < 1.0 {
                self.pick_up(i);
            } else {
                dir = to.normalize();
            }
        } else if let Some(m) = p.move_to {
            let to = m - p.pos;
            if to.length() < 0.15 {
                p.move_to = None;
            } else {
                dir = to.normalize();
            }
        }
        let want = if self.player.swing <= 0.0 { dir * s.speed } else { Vec2::ZERO };
        // Quick ease in and out: about 0.1 s to full speed.
        let k = 1.0 - (-dt * 22.0).exp();
        self.player.vel = self.player.vel.lerp(want, k);
        if self.player.vel.length() < 0.05 && want == Vec2::ZERO {
            self.player.vel = Vec2::ZERO;
        }
        if dir != Vec2::ZERO && self.player.swing <= 0.0 {
            // Turn toward the movement direction instead of snapping.
            let f = self.player.facing.lerp(dir, 1.0 - (-dt * 18.0).exp());
            self.player.facing = f.try_normalize().unwrap_or(dir);
        }
        if self.player.vel != Vec2::ZERO {
            let speed = self.player.vel.length();
            let next = self.player.pos + self.player.vel * dt;
            self.player.walk += dt * speed;
            self.player.pos = self.resolve(next, 0.4);
        }

        if let Some(portal) = self.portal {
            if self.player.pos.distance(portal) < 0.9 {
                self.town_portal();
                return;
            }
        }
        // Mark what the hero can see on the automap.
        let pos = self.player.pos;
        if let Some(seen) = self.explored.get_mut(&self.area) {
            let reach = 11.0;
            let (lo, hi) = (((pos - reach) / MAP_CELL).floor(), ((pos + reach) / MAP_CELL).ceil());
            for x in (lo.x.max(0.0) as usize)..(hi.x as usize).min(MAP_CELLS) {
                for y in (lo.y.max(0.0) as usize)..(hi.y as usize).min(MAP_CELLS) {
                    if (vec2(x as f32 + 0.5, y as f32 + 0.5) * MAP_CELL).distance(pos) < reach {
                        seen[x * MAP_CELLS + y] = true;
                    }
                }
            }
        }
        // Walking off either end of the path leads to the neighbouring area.
        if self.player.pos.distance(self.level.exit()) < 1.8 {
            let next = if self.area == TOWN { 1 } else { self.area + 1 };
            self.walk_to(next, false);
        } else if let Some(e) = self.level.entrance().filter(|e| self.player.pos.distance(*e) < 1.8) {
            let _ = e;
            let prev = self.area - 1;
            self.walk_to(prev, true);
        }
    }

    fn area_of(&self, skill: usize) -> f32 {
        self.player.stats().area * if self.player.has_support(skill, Support::BiggerArea) { 1.4 } else { 1.0 }
    }

    /// Damage of one hit before crits, with supports applied.
    fn power(&self, skill: usize) -> f32 {
        let mut d = SKILLS[skill].damage * self.player.stats().damage;
        if self.player.has_support(skill, Support::Brutality) {
            d *= 1.35;
        }
        if skill == FIREBALL && self.player.has_support(skill, Support::Multishot) {
            d *= 0.75;
        }
        d
    }

    fn leech_of(&self, skill: usize) -> f32 {
        (self.player.stats().leech + if self.player.has_support(skill, Support::Leech) { 6.0 } else { 0.0 }) / 100.0
    }

    pub fn cast(&mut self, skill: usize, aim: Vec2) {
        let cost = self.player.mana_cost(skill);
        if self.player.cooldowns[skill] > 0.0 || self.player.dead_or_busy() {
            return;
        }
        if self.player.mana < cost {
            if self.message.1 <= 0.0 {
                self.message = ("Not enough mana".into(), 0.8);
            }
            return;
        }
        let haste = if self.player.has_support(skill, Support::Haste) { 0.7 } else { 1.0 };
        self.player.mana -= cost;
        self.player.cooldowns[skill] = SKILLS[skill].cooldown * self.player.stats().cooldown * haste;
        let pos = self.player.pos;
        let dir = (aim - pos).try_normalize().unwrap_or(self.player.facing);
        self.player.facing = dir;
        match skill {
            STRIKE => {
                self.player.swing = 0.2;
                let reach = (STRIKE_RANGE + 0.3) * self.area_of(STRIKE).sqrt();
                self.sounds.push(Sound::Swing);
                self.fx.push(Fx { kind: FxKind::Swing, pos, radius: reach, dir, t: 0.0, life: 0.18 });
                let hits: Vec<usize> = (0..self.enemies.len())
                    .filter(|&i| {
                        let to = self.enemies[i].pos - pos;
                        to.length() < reach + self.enemies[i].radius
                            && to.normalize_or_zero().dot(dir) > 0.3
                    })
                    .collect();
                let (d, l) = (self.power(STRIKE), self.leech_of(STRIKE));
                for i in hits {
                    self.hit_enemy(i, d, l);
                }
            }
            FIREBALL => {
                self.player.swing = 0.15;
                self.sounds.push(Sound::Fire);
                let n: i32 = if self.player.has_support(skill, Support::Multishot) { 3 } else { 1 };
                let pierce = if self.player.has_support(skill, Support::Pierce) { 3 } else { 0 };
                let (damage, leech, splash) = (self.power(skill), self.leech_of(skill), 0.9 * self.area_of(skill));
                for k in 0..n {
                    let a = (k - n / 2) as f32 * 0.22;
                    let v = Vec2::from_angle(a).rotate(dir);
                    self.shots.push(Shot {
                        pos: pos + v * 0.5,
                        vel: v * 13.0,
                        life: 1.1,
                        damage,
                        hostile: false,
                        pierce,
                        leech,
                        splash,
                        hit: vec![],
                    });
                }
            }
            NOVA => {
                let radius = 3.4 * self.area_of(skill);
                self.area_hit(pos, radius, NOVA, 2.5);
                self.sounds.push(Sound::Nova);
                self.fx.push(Fx { kind: FxKind::Nova, pos, radius, dir, t: 0.0, life: 0.45 });
            }
            _ => {
                let dist = aim.distance(pos).min(LEAP_RANGE);
                let to = self.resolve(pos + dir * dist, 0.4);
                self.player.leap = Some((LEAP_TIME, pos, to));
                self.player.move_to = None;
                self.target = None;
            }
        }
    }

    fn area_hit(&mut self, at: Vec2, radius: f32, skill: usize, chill: f32) {
        let (d, l) = (self.power(skill), self.leech_of(skill));
        for i in 0..self.enemies.len() {
            if self.enemies[i].pos.distance(at) < radius + self.enemies[i].radius {
                // Bosses resist chill.
                let c = if self.enemies[i].kind == Kind::Boss { chill * 0.4 } else { chill };
                self.enemies[i].chill = self.enemies[i].chill.max(c);
                self.hit_enemy(i, d, l);
            }
        }
    }

    fn hit_enemy(&mut self, i: usize, base: f32, leech: f32) {
        let s = self.player.stats();
        let crit = self.rng.f32() * 100.0 < s.crit;
        let mut d = base * self.rng.range(0.85, 1.15) * if crit { 1.8 } else { 1.0 };
        let e = &mut self.enemies[i];
        if e.rare == Some(Modifier::Armoured) {
            d *= 0.65;
        }
        e.hp -= d;
        e.flash = 0.1;
        self.hits.push((e.id, d));
        if matches!(e.ai, Ai::Idle) {
            e.ai = Ai::Chase;
        }
        let pos = e.pos;
        self.player.hp = (self.player.hp + d * leech).min(s.max_hp);
        self.texts.push(FloatText { pos, text: format!("{d:.0}"), t: 0.0, crit, on_player: false });
        self.sounds.push(Sound::Hit);
    }

    pub fn hurt_player(&mut self, damage: f32) {
        if self.player.invulnerable() || self.dead {
            return;
        }
        let armour = self.player.stats().armour;
        let d = damage * 100.0 / (100.0 + armour);
        self.player.hp -= d;
        self.player.flash = 0.15;
        self.shake = self.shake.max(0.18);
        self.texts.push(FloatText {
            pos: self.player.pos,
            text: format!("{d:.0}"),
            t: 0.0,
            crit: false,
            on_player: true,
        });
        self.sounds.push(Sound::Hurt);
        if self.player.hp <= 0.0 {
            self.player.hp = 0.0;
            self.dead = true;
            self.sounds.push(Sound::Death);
        }
    }

    fn update_enemies(&mut self, dt: f32) {
        let target = self.player.pos;
        let scale = 1.0 + self.area.saturating_sub(1) as f32 * 0.3;
        let mut hits: Vec<f32> = vec![];
        let mut summons: Vec<Vec2> = vec![];
        for i in 0..self.enemies.len() {
            let (kind, pos, radius) = (self.enemies[i].kind, self.enemies[i].pos, self.enemies[i].radius);
            let mut push = Vec2::ZERO;
            for (j, o) in self.enemies.iter().enumerate() {
                let d = pos - o.pos;
                let min = radius + o.radius;
                if i != j && d.length_squared() < min * min {
                    push += d.try_normalize().unwrap_or(Vec2::from_angle(i as f32)) * (min - d.length()) * 0.5;
                }
            }
            let to = target - pos;
            let dist = to.length();
            let e = &mut self.enemies[i];
            e.flash -= dt;
            e.chill -= dt;
            let mut rate = if e.chill > 0.0 { 0.45 } else { 1.0 };
            if e.rare == Some(Modifier::Hasted) {
                rate *= 1.5;
            }
            let enraged = kind == Kind::Boss && e.hp < e.max_hp * 0.5;
            if enraged {
                rate *= 1.35;
            }
            let t = dt * rate;
            let mut step = Vec2::ZERO;
            match e.ai {
                Ai::Idle => {
                    if dist < if kind == Kind::Boss { 9.0 } else { 8.0 } {
                        e.ai = Ai::Chase;
                    }
                }
                Ai::Chase => {
                    e.facing = if to.x - to.y >= 0.0 { 1.0 } else { -1.0 };
                    let (reach, speed) = match kind {
                        Kind::Skeleton => (1.2, 3.2),
                        Kind::Archer => (7.5, 2.8),
                        Kind::Brute => (2.0, 2.1),
                        Kind::Boss => (9.0, 2.6),
                    };
                    if dist < reach + radius {
                        let (attack, total, aim) = match kind {
                            Kind::Skeleton => (Attack::Melee, 0.5, target),
                            Kind::Archer => (Attack::Arrow, 0.7, target),
                            Kind::Brute => (Attack::Slam, 1.0, target),
                            Kind::Boss => {
                                let a = [Attack::Slam, Attack::Ring, Attack::Slam, Attack::Summon][e.pattern % 4];
                                e.pattern += 1;
                                match a {
                                    Attack::Slam => (a, 1.15, target),
                                    Attack::Ring => (a, 0.9, pos),
                                    _ => (a, 1.0, pos),
                                }
                            }
                        };
                        e.ai = Ai::Windup { attack, t: total, total, target: aim };
                    } else {
                        step = to.normalize_or_zero() * speed * t;
                    }
                }
                Ai::Windup { attack, t: left, total, target: aim } => {
                    let left = left - t;
                    if left > 0.0 {
                        e.ai = Ai::Windup { attack, t: left, total, target: aim };
                    } else {
                        e.ai = Ai::Recover(match kind {
                            Kind::Archer => 1.2,
                            Kind::Boss => 0.9,
                            _ => 0.7,
                        });
                        let burning = if e.rare == Some(Modifier::Burning) { 1.5 } else { 1.0 };
                        match attack {
                            Attack::Melee => {
                                if dist < 1.5 + radius {
                                    hits.push(9.0 * scale * burning);
                                }
                            }
                            Attack::Slam => {
                                let r = slam_radius(kind);
                                if target.distance(aim) < r {
                                    hits.push(if kind == Kind::Boss { 46.0 } else { 26.0 } * scale * burning);
                                }
                                self.fx.push(Fx { kind: FxKind::EnemySlam, pos: aim, radius: r, dir: Vec2::X, t: 0.0, life: 0.35 });
                                self.sounds.push(Sound::Slam);
                                if kind == Kind::Boss {
                                    self.shake = 0.35;
                                }
                            }
                            Attack::Arrow => {
                                let d = (aim - pos).normalize_or_zero();
                                self.shots.push(enemy_shot(pos, d * 9.0, 10.0 * scale * burning));
                            }
                            Attack::Ring => {
                                let n = if enraged { 20 } else { 14 };
                                for k in 0..n {
                                    let d = Vec2::from_angle(k as f32 / n as f32 * std::f32::consts::TAU);
                                    self.shots.push(enemy_shot(pos, d * 6.0, 14.0 * scale));
                                }
                                self.sounds.push(Sound::Fire);
                            }
                            Attack::Summon => {
                                for k in 0..3 {
                                    summons.push(pos + Vec2::from_angle(k as f32 * 2.1) * 2.5);
                                }
                            }
                        }
                    }
                }
                Ai::Recover(left) => {
                    let left = left - t;
                    e.ai = if left > 0.0 { Ai::Recover(left) } else { Ai::Chase };
                }
            }
            let next = pos + step + push;
            let next = self.resolve(next, radius);
            self.enemies[i].pos = next;
        }
        for d in hits {
            self.hurt_player(d);
        }
        // Cap the minions so a long fight stays readable.
        for p in summons {
            if self.enemies.len() < 60 {
                self.spawn(Kind::Skeleton, p, None);
                if let Some(e) = self.enemies.last_mut() {
                    e.ai = Ai::Chase;
                }
            }
        }
    }

    fn update_shots(&mut self, dt: f32) {
        let mut shots = std::mem::take(&mut self.shots);
        shots.retain_mut(|s| {
            s.pos += s.vel * dt;
            s.life -= dt;
            let wall = self.level.dist(s.pos) > 0.2
                || self.pillars.iter().any(|&(c, r)| c.distance(s.pos) < r);
            if s.life <= 0.0 || wall {
                return false;
            }
            if s.hostile {
                if !self.player.invulnerable() && self.player.pos.distance(s.pos) < 0.5 {
                    self.hurt_player(s.damage);
                    return false;
                }
                return true;
            }
            let first = (0..self.enemies.len()).find(|&i| {
                !s.hit.contains(&i) && self.enemies[i].pos.distance(s.pos) < self.enemies[i].radius + 0.3
            });
            if let Some(i) = first {
                for j in 0..self.enemies.len() {
                    if !s.hit.contains(&j) && (j == i || self.enemies[j].pos.distance(s.pos) < s.splash) {
                        s.hit.push(j);
                        self.hit_enemy(j, s.damage, s.leech);
                    }
                }
                self.fx.push(Fx { kind: FxKind::Burst, pos: s.pos, radius: s.splash, dir: Vec2::X, t: 0.0, life: 0.25 });
                if s.pierce == 0 {
                    return false;
                }
                s.pierce -= 1;
            }
            true
        });
        self.shots.append(&mut shots);
    }

    /// Removes dead enemies and hands out their rewards. Runs after shots, which index enemies.
    fn reap(&mut self) {
        let mut i = 0;
        let mut removed = false;
        while i < self.enemies.len() {
            if self.enemies[i].hp > 0.0 {
                i += 1;
                continue;
            }
            let e = self.enemies.remove(i);
            removed = true;
            self.reward(&e);
        }
        // Indices shifted.
        if removed {
            self.reindex_after_removal();
        }
    }

    /// Experience, gold, flask charges and personal loot for one defeated enemy.
    /// Guests call this for enemies the leader's frame no longer contains, so
    /// every party member gets their own drops.
    pub(crate) fn reward(&mut self, e: &Enemy) {
        {
            self.kills += 1;
            let code = match e.kind { Kind::Skeleton => 0.0, Kind::Archer => 1.0, Kind::Brute => 2.0, Kind::Boss => 3.0 };
            self.fx.push(Fx { kind: FxKind::Death, pos: e.pos, radius: e.radius, dir: vec2(code, e.facing), t: 0.0, life: 7.0 });
            if e.kind == Kind::Boss || e.rare == Some(Modifier::Burning) {
                self.fx.push(Fx { kind: FxKind::Burst, pos: e.pos, radius: e.radius * 2.0, dir: Vec2::X, t: 0.0, life: 0.4 });
            }
            let boss = e.kind == Kind::Boss;
            let rare = e.rare.is_some();
            let xp = match e.kind {
                Kind::Brute => 20,
                Kind::Boss => 200,
                _ => 9,
            } * if rare { 4 } else { 1 };
            self.gain_xp(xp * self.area);
            self.gold += 1 + self.area * if e.kind == Kind::Boss { 25 } else { 1 };
            let charge = if boss { 3.0 } else if rare { 1.0 } else { 0.18 };
            for f in &mut self.player.flasks {
                *f = (*f + charge).min(3.0);
            }
            let drops = if boss { 4 } else if rare { 2 } else if self.rng.f32() < 0.2 { 1 } else { 0 };
            for k in 0..drops {
                let bonus = if boss && k == 0 { 0.8 } else if rare || boss { 0.2 } else { 0.0 };
                let item = roll_item(&mut self.rng, self.area, bonus);
                self.drop_loot(e.pos, Loot::Item(item));
            }
            if boss || (rare && self.rng.f32() < 0.7) {
                self.drop_gem(e.pos);
            }
            if boss {
                if let Some(g) = self.gate.take() {
                    self.pillars.retain(|p| p.0 != g);
                }
                self.say("The Coil Mother falls. The gate grinds open.".into());
            }
        }
    }

    fn reindex_after_removal(&mut self) {
        {
            self.target = None;
            for s in &mut self.shots {
                s.hit.clear();
                // A piercing shot must not hit survivors again after the indices move.
                if !s.hostile {
                    for (j, e) in self.enemies.iter().enumerate() {
                        if e.pos.distance(s.pos) < s.splash.max(e.radius + 0.3) {
                            s.hit.push(j);
                        }
                    }
                }
            }
        }
    }

    fn drop_gem(&mut self, at: Vec2) {
        let p = &self.player;
        let missing: Vec<Support> = SUPPORTS
            .into_iter()
            .filter(|s| {
                !p.gems.contains(s)
                    && !p.sockets.iter().any(|k| k.contains(&Some(*s)))
                    && !self.drops.iter().any(|d| matches!(&d.loot, Loot::Gem(g) if g == s))
            })
            .collect();
        if !missing.is_empty() {
            let g = missing[self.rng.below(missing.len())];
            self.drop_loot(at, Loot::Gem(g));
        }
    }

    fn drop_loot(&mut self, at: Vec2, loot: Loot) {
        let off = vec2(self.rng.range(-1.4, 1.4), self.rng.range(-1.4, 1.4));
        let pos = self.resolve(at + off, 0.4);
        let special = match &loot {
            Loot::Gem(_) => true,
            Loot::Item(i) => i.rarity >= Rarity::Rare,
        };
        self.sounds.push(if special { Sound::Rare } else { Sound::Drop });
        self.drops.push(Drop { pos, loot });
    }

    pub fn pick_up(&mut self, i: usize) {
        self.picking = None;
        self.player.move_to = None;
        if matches!(self.drops[i].loot, Loot::Item(_)) && self.player.inventory.len() >= INVENTORY_SIZE {
            self.say("Inventory full".into());
            return;
        }
        match self.drops.remove(i).loot {
            Loot::Item(it) => self.player.inventory.push(it),
            Loot::Gem(g) => {
                self.say(format!("{} gem found - press G", g.name()));
                self.player.gems.push(g);
            }
        }
        self.sounds.push(Sound::Pick);
    }

    fn gain_xp(&mut self, xp: u32) {
        self.player.xp += xp;
        while self.player.xp >= self.player.xp_needed() {
            self.player.xp -= self.player.xp_needed();
            self.player.level += 1;
            self.player.points += 1;
            let s = self.player.stats();
            self.player.hp = s.max_hp;
            self.player.mana = s.max_mana;
            self.sounds.push(Sound::Level);
            self.fx.push(Fx { kind: FxKind::LevelUp, pos: self.player.pos, radius: 1.0, dir: Vec2::X, t: 0.0, life: 2.2 });
            self.say(format!("Level {}! Press P to spend a passive point", self.player.level));
        }
    }

    pub fn equip(&mut self, index: usize) {
        if index >= self.player.inventory.len() {
            return;
        }
        let item = self.player.inventory.remove(index);
        let slot = SLOTS.iter().position(|&s| s == item.slot).unwrap_or(0);
        if let Some(old) = self.player.equipped[slot].replace(item) {
            self.player.inventory.insert(index, old);
        }
        let s = self.player.stats();
        self.player.hp = self.player.hp.min(s.max_hp);
        self.player.mana = self.player.mana.min(s.max_mana);
    }

    pub fn allocate(&mut self, i: usize) {
        if self.player.points > 0 && can_allocate(&self.player.passives, i) {
            self.player.points -= 1;
            self.player.passives[i] = true;
            self.sounds.push(Sound::Pick);
        }
    }

    /// Removes the gem in a socket, or inserts the first spare gem that fits.
    pub fn toggle_socket(&mut self, skill: usize, socket: usize, gem: Option<usize>) {
        let p = &mut self.player;
        if let Some(old) = p.sockets[skill][socket].take() {
            p.gems.push(old);
        }
        if let Some(g) = gem {
            if g < p.gems.len() && p.gems[g].fits(skill) {
                p.sockets[skill][socket] = Some(p.gems.remove(g));
            }
        }
    }
}

impl Player {
    fn dead_or_busy(&self) -> bool {
        self.hp <= 0.0 || self.leap.is_some() || self.dodge_t > 0.0
    }
}

pub fn slam_radius(kind: Kind) -> f32 {
    if kind == Kind::Boss {
        3.4
    } else {
        2.0
    }
}

fn enemy_shot(pos: Vec2, vel: Vec2, damage: f32) -> Shot {
    Shot { pos, vel, life: 2.4, damage, hostile: true, pierce: 0, leech: 0.0, splash: 0.0, hit: vec![] }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enemy_ids_survive_removal_and_are_not_reused_within_an_area() {
        let mut game = Game::field(42);
        let old_ids: Vec<u32> = game.enemies.iter().map(|e| e.id).collect();
        assert!(old_ids.len() > 1);
        let survivor = old_ids[1];
        game.enemies.remove(0);
        assert_eq!(game.enemies[0].id, survivor);
        game.spawn(Kind::Skeleton, vec2(10.0, 10.0), None);
        let new_id = game.enemies.last().unwrap().id;
        assert!(!old_ids.contains(&new_id));
    }

    #[test]
    fn replacing_enemies_keeps_projectiles_and_targets_bound_to_ids() {
        let mut game = Game::field(42);
        game.target = Some(1);
        game.shots.push(Shot { pos: Vec2::ZERO, vel: Vec2::ZERO, life: 1.0, damage: 1.0,
            hostile: false, pierce: 1, leech: 0.0, splash: 0.0, hit: vec![0, 1] });
        // Construct the new list via the network frame and then reverse its order.
        let frame = crate::replication::WorldFrame::capture(&game);
        let mut fresh = Game::field(5);
        assert!(frame.apply(&mut fresh));
        fresh.enemies.reverse();
        let wanted = game.enemies[1].id;
        game.replace_enemies(fresh.enemies);
        assert_eq!(game.enemies[game.target.unwrap()].id, wanted);
        assert_eq!(game.shots[0].hit.len(), 2);
        assert_eq!(game.enemies[game.shots[0].hit[1]].id, wanted);
    }

    fn empty() -> Game {
        let mut g = Game::field(7);
        g.enemies.clear();
        g.pillars.clear();
        g.player.pos = vec2(10.0, 10.0);
        g
    }

    fn run(g: &mut Game, input: &Input, secs: f32) {
        for _ in 0..(secs * 60.0) as usize {
            g.update(input, 1.0 / 60.0);
        }
    }

    #[test]
    fn dodge_avoids_damage_and_moves() {
        let mut g = empty();
        let input = Input { dodge: true, aim: vec2(20.0, 10.0), ..Default::default() };
        g.update(&input, 1.0 / 60.0);
        let hp = g.player.hp;
        g.hurt_player(50.0);
        assert_eq!(g.player.hp, hp);
        run(&mut g, &Input::default(), 0.5);
        assert!(g.player.pos.x > 13.0);
        g.hurt_player(50.0);
        assert!(g.player.hp < hp);
    }

    #[test]
    fn clicking_an_enemy_walks_up_and_kills_it() {
        let mut g = empty();
        g.spawn(Kind::Archer, vec2(14.0, 10.0), None);
        let first = Input { primary: true, primary_pressed: true, aim: vec2(14.0, 10.0), ..Default::default() };
        g.update(&first, 1.0 / 60.0);
        for _ in 0..400 {
            let aim = g.enemies.first().map_or(g.player.pos, |e| e.pos);
            g.update(&Input { primary: true, aim, ..Default::default() }, 1.0 / 60.0);
        }
        assert!(g.enemies.is_empty());
        assert!(g.player.xp > 0 || g.player.level > 1);
    }

    #[test]
    fn one_click_moves_to_the_spot() {
        let mut g = empty();
        let click = Input { primary: true, primary_pressed: true, aim: vec2(13.0, 10.0), ..Default::default() };
        g.update(&click, 1.0 / 60.0);
        run(&mut g, &Input::default(), 1.0);
        assert!(g.player.pos.distance(vec2(13.0, 10.0)) < 0.2);
    }

    #[test]
    fn multishot_and_mana() {
        let mut g = empty();
        g.toggle_socket(FIREBALL, 0, Some(0));
        let mana = g.player.mana;
        g.cast(FIREBALL, vec2(20.0, 10.0));
        assert_eq!(g.shots.len(), 3);
        assert!(g.player.mana < mana);
    }

    #[test]
    fn killing_the_boss_opens_the_gate_and_the_path_leads_on() {
        let mut g = Game::new(3);
        g.enter_area(4);
        assert!(g.gate.is_some());
        // The closed gate stops the hero short of the way out.
        let exit = g.level.exit();
        g.player.pos = g.level.arena();
        let walk = Input { dir: (exit - g.player.pos).normalize(), ..Default::default() };
        run(&mut g, &walk, 6.0);
        assert_eq!(g.area, 4);
        g.dead = false;
        g.player.hp = g.player.stats().max_hp;
        g.enemies.retain(|e| e.kind == Kind::Boss);
        g.enemies[0].hp = 0.0;
        g.update(&Input::default(), 1.0 / 60.0);
        assert!(g.gate.is_none());
        assert!(!g.drops.is_empty());
        g.player.pos = g.level.arena();
        for _ in 0..600 {
            if g.area != 4 { break; }
            let d = (g.level.exit() - g.player.pos).normalize_or_zero();
            g.update(&Input { dir: d, ..Default::default() }, 1.0 / 60.0);
            if g.dead { g.dead = false; g.player.hp = 100.0; }
        }
        assert_eq!(g.area, 5);
        // And back the way we came.
        let layout = g.level.points.clone();
        g.player.pos = g.level.start();
        for _ in 0..600 {
            if g.area != 5 { break; }
            let d = (g.level.entrance().unwrap() - g.player.pos).normalize_or_zero();
            g.update(&Input { dir: d, ..Default::default() }, 1.0 / 60.0);
        }
        assert_eq!(g.area, 4);
        assert!(g.player.pos.distance(g.level.exit()) < 6.0);
        // Areas keep their layout within a session.
        g.enter_area(5);
        assert_eq!(g.level.points, layout);
    }

    #[test]
    fn the_camp_road_leads_to_the_first_area() {
        let mut g = Game::new(9);
        assert_eq!(g.area, TOWN);
        for _ in 0..1200 {
            if g.area != TOWN { break; }
            let d = (g.level.exit() - g.player.pos).normalize_or_zero();
            g.update(&Input { dir: d, ..Default::default() }, 1.0 / 60.0);
        }
        assert_eq!(g.area, 1);
    }

    #[test]
    fn lethal_damage_kills_and_restart_keeps_the_character() {
        let mut g = Game::field(1);
        g.player.level = 4;
        g.hurt_player(10_000.0);
        assert!(g.dead);
        g.enter_area(g.area);
        assert!(!g.dead && g.player.hp > 0.0 && g.player.level == 4);
    }

    #[test]
    fn passives_need_a_path() {
        let mut g = empty();
        g.allocate(3);
        assert!(!g.player.passives[3]);
        g.allocate(1);
        assert!(g.player.passives[1] && g.player.points == 0);
    }

    #[test]
    fn long_random_play_stays_sane() {
        for seed in 0..8 {
            let mut g = Game::field(seed);
            let mut r = Rng::new(seed + 100);
            g.player.sockets[FIREBALL] = [Some(Support::Multishot), Some(Support::Pierce)];
            for step in 0..4000 {
                let aim = g.enemies.first().map_or(g.player.pos, |e| e.pos);
                let input = Input {
                    aim,
                    primary: true,
                    primary_pressed: step % 20 == 0,
                    skills: [true, r.f32() < 0.1, r.f32() < 0.05],
                    dodge: r.f32() < 0.02,
                    life_flask: r.f32() < 0.01,
                    ..Default::default()
                };
                g.update(&input, 1.0 / 60.0);
                if g.dead {
                    g.enter_area(g.area);
                }
                assert!(g.player.pos.is_finite());
                assert!(g.enemies.iter().all(|e| e.pos.is_finite()));
            }
        }
    }

    #[test]
    fn camp_stash_trader_and_portals_work() {
        let mut g = Game::new(5);
        assert_eq!(g.area, TOWN);
        assert!(g.enemies.is_empty());
        assert_eq!(g.vendor_stock.len(), 6);
        g.player.pos = STASH_POS + vec2(1.5, 0.0);
        assert_eq!(g.npc_near(), Some(Npc::Stash));
        let item = g.vendor_stock[0].clone();
        g.player.inventory.push(item.clone());
        g.to_stash(g.player.inventory.len() - 1);
        assert_eq!(g.stash.len(), 1);
        g.from_stash(0);
        assert!(g.stash.is_empty());
        let before = g.player.inventory.len();
        g.sell(before - 1);
        assert_eq!(g.gold, sell_price(&item));
        assert!(!g.buy(0), "cannot afford wares");
        g.gold = 10_000;
        assert!(g.buy(0));
        g.town_portal();
        assert_eq!(g.area, 1);
        assert!(!g.enemies.is_empty());
        g.town_portal();
        assert_eq!(g.area, TOWN);
    }
}

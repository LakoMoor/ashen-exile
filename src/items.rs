//! Items, affixes, support gems and the passive tree.
use crate::rng::Rng;

#[derive(Clone, Copy, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Stat {
    Damage,   // %
    Life,     // flat
    Mana,     // flat
    Speed,    // %
    Crit,     // % chance
    Armour,   // flat
    Leech,    // % of damage
    ManaRegen, // per second
    CooldownRec, // %
    Area,     // %
}

impl Stat {
    pub fn describe(self, v: f32) -> String {
        match self {
            Stat::Damage => format!("+{v:.0}% damage"),
            Stat::Life => format!("+{v:.0} life"),
            Stat::Mana => format!("+{v:.0} mana"),
            Stat::Speed => format!("+{v:.0}% move speed"),
            Stat::Crit => format!("+{v:.0}% critical chance"),
            Stat::Armour => format!("+{v:.0} armour"),
            Stat::Leech => format!("{v:.0}% life leech"),
            Stat::ManaRegen => format!("+{v:.0} mana per second"),
            Stat::CooldownRec => format!("+{v:.0}% cooldown recovery"),
            Stat::Area => format!("+{v:.0}% area"),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Slot {
    Weapon,
    Armour,
    Ring,
    Amulet,
}
pub const SLOTS: [Slot; 4] = [Slot::Weapon, Slot::Armour, Slot::Ring, Slot::Amulet];

#[derive(Clone, Copy, PartialEq, PartialOrd, Debug, serde::Serialize, serde::Deserialize)]
pub enum Rarity {
    Normal,
    Magic,
    Rare,
    Unique,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Item {
    pub name: String,
    pub slot: Slot,
    pub rarity: Rarity,
    pub mods: Vec<(Stat, f32)>,
}

const AFFIXES: [(Stat, f32, f32); 10] = [
    (Stat::Damage, 8.0, 20.0),
    (Stat::Life, 10.0, 28.0),
    (Stat::Mana, 8.0, 20.0),
    (Stat::Speed, 3.0, 8.0),
    (Stat::Crit, 3.0, 8.0),
    (Stat::Armour, 8.0, 20.0),
    (Stat::Leech, 1.0, 3.0),
    (Stat::ManaRegen, 1.0, 3.0),
    (Stat::CooldownRec, 6.0, 14.0),
    (Stat::Area, 6.0, 14.0),
];

pub fn roll_item(rng: &mut Rng, level: u32, bonus: f32) -> Item {
    let slot = SLOTS[rng.below(4)];
    let r = rng.f32() - bonus;
    let rarity = if r < 0.03 {
        Rarity::Unique
    } else if r < 0.20 {
        Rarity::Rare
    } else if r < 0.60 {
        Rarity::Magic
    } else {
        Rarity::Normal
    };
    let scale = 1.0 + (level.saturating_sub(1)) as f32 * 0.18;
    let base = match slot {
        Slot::Weapon => "Iron Blade",
        Slot::Armour => "Scale Vest",
        Slot::Ring => "Bone Ring",
        Slot::Amulet => "Ember Amulet",
    };
    // Every base has an implicit stat.
    let mut mods = vec![match slot {
        Slot::Weapon => (Stat::Damage, (10.0 * scale).round()),
        Slot::Armour => (Stat::Armour, (10.0 * scale).round()),
        Slot::Ring => (Stat::Mana, (6.0 * scale).round()),
        Slot::Amulet => (Stat::Life, (8.0 * scale).round()),
    }];
    let (count, power) = match rarity {
        Rarity::Normal => (0, 1.0),
        Rarity::Magic => (1 + rng.below(2), 1.0),
        Rarity::Rare => (3 + rng.below(2), 1.1),
        Rarity::Unique => (4, 1.6),
    };
    let mut pool: Vec<usize> = (0..AFFIXES.len()).collect();
    for _ in 0..count {
        let (stat, lo, hi) = AFFIXES[pool.swap_remove(rng.below(pool.len()))];
        // Percentages that would break the game scale with level more slowly.
        let s = match stat {
            Stat::Speed | Stat::Crit | Stat::Leech => 1.0,
            _ => scale,
        };
        mods.push((stat, (rng.range(lo, hi) * s * power).round()));
    }
    let name = match rarity {
        Rarity::Normal => base.to_string(),
        Rarity::Magic => format!("{} {}", ["Keen", "Sturdy", "Glowing", "Swift"][rng.below(4)], base),
        Rarity::Rare => format!(
            "{} {}",
            ["Doom", "Grim", "Ash", "Storm", "Blood"][rng.below(5)],
            ["Bite", "Ward", "Coil", "Heart", "Song"][rng.below(5)]
        ),
        Rarity::Unique => match slot {
            Slot::Weapon => "Kingsfall",
            Slot::Armour => "The Cinder Shroud",
            Slot::Ring => "Hollow Oath",
            Slot::Amulet => "Eye of the Pyre",
        }
        .to_string(),
    };
    Item { name, slot, rarity, mods }
}

#[derive(Clone, Copy, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Support {
    Multishot,
    Pierce,
    BiggerArea,
    Leech,
    Brutality,
    Haste,
}
pub const SUPPORTS: [Support; 6] =
    [Support::Multishot, Support::Pierce, Support::BiggerArea, Support::Leech, Support::Brutality, Support::Haste];

impl Support {
    pub fn name(self) -> &'static str {
        match self {
            Support::Multishot => "Multiple Projectiles",
            Support::Pierce => "Pierce",
            Support::BiggerArea => "Increased Area",
            Support::Leech => "Life Leech",
            Support::Brutality => "Brutality",
            Support::Haste => "Quickening",
        }
    }
    pub fn text(self) -> &'static str {
        match self {
            Support::Multishot => "Fireball: +2 projectiles, 25% less damage",
            Support::Pierce => "Fireball: pierces 3 enemies",
            Support::BiggerArea => "40% more area",
            Support::Leech => "Heals 6% of damage dealt",
            Support::Brutality => "35% more damage, 40% more mana cost",
            Support::Haste => "30% shorter cooldown",
        }
    }
    pub fn fits(self, skill: usize) -> bool {
        match self {
            Support::Multishot | Support::Pierce => skill == crate::sim::FIREBALL,
            _ => true,
        }
    }
}

pub struct Passive {
    pub name: &'static str,
    pub pos: (f32, f32),
    pub stat: Stat,
    pub value: f32,
    pub links: &'static [usize],
}

macro_rules! p {
    ($n:expr, $x:expr, $y:expr, $s:ident, $v:expr, $l:expr) => {
        Passive { name: $n, pos: ($x, $y), stat: Stat::$s, value: $v, links: $l }
    };
}

/// Node 0 is the start and is always allocated.
pub const TREE: [Passive; 16] = [
    p!("Exile", 0.0, 0.0, Life, 0.0, &[1, 4, 7, 10]),
    p!("Might", -1.0, -0.6, Damage, 10.0, &[0, 2]),
    p!("Savagery", -2.0, -1.0, Damage, 14.0, &[1, 3, 13]),
    p!("Executioner", -3.0, -1.2, Crit, 12.0, &[2]),
    p!("Vigour", 1.0, -0.6, Life, 20.0, &[0, 5]),
    p!("Iron Skin", 2.0, -1.0, Armour, 25.0, &[4, 6, 14]),
    p!("Colossus", 3.0, -1.2, Life, 50.0, &[5]),
    p!("Focus", -1.0, 0.8, Mana, 20.0, &[0, 8]),
    p!("Clarity", -2.0, 1.3, ManaRegen, 3.0, &[7, 9, 13]),
    p!("Archmage", -3.0, 1.6, Area, 25.0, &[8]),
    p!("Fleet", 1.0, 0.8, Speed, 7.0, &[0, 11]),
    p!("Momentum", 2.0, 1.3, CooldownRec, 15.0, &[10, 12, 14]),
    p!("Wind Dancer", 3.0, 1.6, Speed, 12.0, &[11]),
    p!("Blood Magic", -2.4, 0.15, Leech, 3.0, &[2, 8]),
    p!("Juggernaut", 2.4, 0.15, Armour, 30.0, &[5, 11]),
    p!("Ascendant", 0.0, -1.6, Damage, 20.0, &[1, 4]),
];

pub fn can_allocate(alloc: &[bool], i: usize) -> bool {
    !alloc[i]
        && (TREE[i].links.iter().any(|&l| alloc[l])
            || (0..TREE.len()).any(|j| alloc[j] && TREE[j].links.contains(&i)))
}

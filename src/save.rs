//! Versioned character progress. The browser adapter uses OhMyGame storage.
use crate::{items::{Item, Support, SLOTS}, sim::Game};
use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize)]
struct CharacterSave {
    version: u32,
    area: u32,
    level: u32,
    xp: u32,
    points: u32,
    passives: [bool; 16],
    equipped: [Option<Item>; 4],
    inventory: Vec<Item>,
    gems: Vec<Support>,
    sockets: [[Option<Support>; 2]; 4],
    #[serde(default)]
    stash: Vec<Item>,
    #[serde(default)]
    gold: u32,
    #[serde(default)]
    max_area: u32,
}
impl CharacterSave {
    fn capture(g: &Game) -> Self {
        let p = &g.player;
        Self { version: 2, area: g.area, stash: g.stash.clone(), gold: g.gold, max_area: g.max_area, level: p.level, xp: p.xp, points: p.points,
            passives: p.passives, equipped: p.equipped.clone(), inventory: p.inventory.clone(),
            gems: p.gems.clone(), sockets: p.sockets }
    }
    fn valid(&self) -> bool {
        (self.version == 1 || self.version == 2) && (0..=10000).contains(&self.area) && self.max_area <= 10000 && self.stash.len() <= crate::sim::STASH_SIZE && (1..=10000).contains(&self.level)
            && self.passives[0] && self.inventory.len() <= crate::sim::INVENTORY_SIZE && self.gems.len() <= 256
            && self.equipped.iter().enumerate().all(|(i, item)| item.as_ref().is_none_or(|it| it.slot == SLOTS[i]))
            && self.inventory.iter().chain(self.stash.iter()).chain(self.equipped.iter().flatten()).all(|it|
                it.name.len() <= 128 && it.mods.len() <= 16 && it.mods.iter().all(|(_,v)| v.is_finite() && v.abs() <= 100000.0))
            && self.sockets.iter().enumerate().all(|(i, slots)| slots.iter().flatten().all(|gem| gem.fits(i)))
    }
    fn apply(self, g: &mut Game) -> bool {
        if !self.valid() { return false; }
        let p = &mut g.player;
        p.level = self.level; p.xp = self.xp; p.points = self.points; p.passives = self.passives;
        p.equipped = self.equipped; p.inventory = self.inventory; p.gems = self.gems; p.sockets = self.sockets;
        g.stash = self.stash; g.gold = self.gold;
        g.max_area = self.max_area.max(self.area).max(1);
        g.return_area = self.area.max(1);
        // Characters always log in to town, as in the camp of an action RPG.
        g.enter_area(crate::sim::TOWN);
        true
    }
}

pub const MAX_CHARACTERS: usize = 6;

/// Player options, kept next to the characters.
#[derive(Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct Settings {
    pub volume: f32,
    pub shadows: bool,
    pub show_fps: bool,
    pub muted: bool,
    /// Phone vibration on hits, level ups and death.
    #[serde(default = "yes")]
    pub vibration: bool,
}
fn yes() -> bool { true }
impl Default for Settings {
    fn default() -> Self { Self { volume: 0.7, shadows: true, show_fps: false, muted: false, vibration: true } }
}

/// Every character on this account plus the options. Version 3 of the save.
#[derive(Clone, Serialize, Deserialize)]
struct Roster {
    version: u32,
    active: usize,
    characters: Vec<CharacterSave>,
    #[serde(default)]
    settings: Settings,
}

/// A line on the character select screen.
pub struct Summary { pub level: u32, pub area: u32 }

/// Reads a roster, or a single version 1/2 character from before rosters.
fn parse(bytes: &[u8]) -> Option<Roster> {
    if let Ok(r) = serde_json::from_slice::<Roster>(bytes) {
        let ok = r.version == 3 && !r.characters.is_empty() && r.characters.len() <= MAX_CHARACTERS
            && r.active < r.characters.len() && r.characters.iter().all(|c| c.valid())
            && r.settings.volume.is_finite() && (0.0..=1.0).contains(&r.settings.volume);
        return ok.then_some(r);
    }
    let one = serde_json::from_slice::<CharacterSave>(bytes).ok().filter(|c| c.valid())?;
    Some(Roster { version: 3, active: 0, characters: vec![one], settings: Settings::default() })
}

#[cfg(target_arch = "wasm32")]
extern "C" {
    fn save_status() -> i32;
    fn save_length() -> u32;
    fn save_read(ptr: *mut u8, len: u32);
    fn save_write(ptr: *const u8, len: u32);
    fn save_invalid();
}

pub struct Saves {
    roster: Option<Roster>,
    pub settings: Settings,
    loaded: bool,
    elapsed: f32,
    previous: String,
    #[cfg(not(target_arch = "wasm32"))]
    path: Option<std::path::PathBuf>,
    #[cfg(not(target_arch = "wasm32"))]
    writable: bool,
}
impl Saves {
    pub fn new() -> Self {
        Self { roster: None, settings: Settings::default(), loaded: false, elapsed: 0.0, previous: String::new(),
            #[cfg(not(target_arch = "wasm32"))]
            path: native_path(),
            #[cfg(not(target_arch = "wasm32"))]
            writable: true,
        }
    }
    /// Saves that never touch the disk (screenshot runs).
    #[allow(dead_code)]
    pub fn ephemeral() -> Self {
        let mut s = Self::new();
        s.loaded = true;
        #[cfg(not(target_arch = "wasm32"))]
        { s.writable = false; s.path = None; }
        s
    }
    pub fn update(&mut self, game: &mut Game, dt: f32) -> bool {
        #[cfg(target_arch = "wasm32")]
        unsafe {
            if !self.loaded {
                match save_status() {
                    0 => return false,
                    1 => {},
                    2 => {
                        let len = save_length() as usize;
                        if len > 65536 { save_invalid(); return false; }
                        let mut bytes = vec![0; len]; save_read(bytes.as_mut_ptr(), len as u32);
                        if !self.load(&bytes, game) { save_invalid(); return false; }
                    },
                    _ => return false,
                }
                self.loaded = true;
            }
            self.elapsed += dt;
            if self.elapsed >= 3.0 {
                self.elapsed = 0.0;
                if let Ok(json) = serde_json::to_string(&self.snapshot(game)) {
                    if json != self.previous { save_write(json.as_ptr(), json.len() as u32); self.previous = json; }
                }
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            if !self.loaded {
                if let Some(path) = &self.path {
                    match std::fs::read(path) {
                        Ok(bytes) => {
                            if !self.load(&bytes, game) {
                                self.writable = false; game.message = ("Save is invalid; progress will not be overwritten".into(), 12.0);
                            }
                        },
                        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {},
                        Err(_) => { self.writable = false; game.message = ("Cannot read save; progress will not be overwritten".into(), 12.0); },
                    }
                } else {
                    self.writable = false;
                    game.message = ("Save directory unavailable".into(), 12.0);
                }
                self.loaded = true;
            }
            self.elapsed += dt;
            if self.writable && self.elapsed >= 3.0 {
                self.elapsed = 0.0;
                if let Ok(json) = serde_json::to_string(&self.snapshot(game)) {
                    if json != self.previous {
                        if let Some(path) = &self.path {
                            if atomic_write(path, json.as_bytes()).is_ok() { self.previous = json; }
                            else { game.message = ("Could not save character; retrying".into(), 5.0); }
                        }
                    }
                }
            }
        }
        self.loaded
    }
}

impl Saves {
    fn load(&mut self, bytes: &[u8], game: &mut Game) -> bool {
        let Some(r) = parse(bytes) else { return false };
        if !r.characters[r.active].clone().apply(game) { return false; }
        self.settings = r.settings;
        self.roster = Some(r);
        true
    }
    fn roster(&mut self, game: &Game) -> &mut Roster {
        let r = self.roster.get_or_insert_with(|| Roster { version: 3, active: 0, characters: vec![CharacterSave::capture(game)], settings: Settings::default() });
        r.characters[r.active] = CharacterSave::capture(game);
        r.settings = self.settings;
        r
    }
    fn snapshot(&mut self, game: &Game) -> Roster { self.roster(game).clone() }
    pub fn active(&self) -> usize { self.roster.as_ref().map_or(0, |r| r.active) }
    pub fn summaries(&mut self, game: &Game) -> Vec<Summary> {
        self.roster(game).characters.iter().map(|c| Summary { level: c.level, area: c.max_area.max(c.area) }).collect()
    }
    /// Store the live character and load another one into `game`.
    pub fn switch(&mut self, game: &mut Game, index: usize, seed: u64) {
        let r = self.roster(game);
        if index >= r.characters.len() || index == r.active { return; }
        r.active = index;
        let save = r.characters[index].clone();
        *game = Game::new(seed);
        save.apply(game);
        self.elapsed = 3.0;
    }
    /// Add a fresh level 1 character and play it. False when the roster is full.
    pub fn create(&mut self, game: &mut Game, seed: u64) -> bool {
        let fresh = CharacterSave::capture(&Game::new(seed));
        let r = self.roster(game);
        if r.characters.len() >= MAX_CHARACTERS { return false; }
        r.characters.push(fresh);
        let last = r.characters.len() - 1;
        self.switch(game, last, seed);
        true
    }
    /// Remove a character. The last one left is replaced by a fresh exile.
    pub fn delete(&mut self, game: &mut Game, index: usize, seed: u64) {
        let fresh = CharacterSave::capture(&Game::new(seed));
        let r = self.roster(game);
        if index >= r.characters.len() { return; }
        r.characters.remove(index);
        if r.characters.is_empty() { r.characters.push(fresh); }
        if r.active > index || r.active >= r.characters.len() { r.active = r.active.saturating_sub(1); }
        let save = r.characters[r.active].clone();
        *game = Game::new(seed);
        save.apply(game);
        self.elapsed = 3.0;
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn native_path() -> Option<std::path::PathBuf> {
    #[cfg(target_os = "windows")]
    let base = std::env::var_os("APPDATA").map(std::path::PathBuf::from);
    #[cfg(target_os = "macos")]
    let base = std::env::var_os("HOME").map(|p| std::path::PathBuf::from(p).join("Library/Application Support"));
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let base = std::env::var_os("XDG_DATA_HOME").map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|p| std::path::PathBuf::from(p).join(".local/share")));
    base.map(|p| p.join("AshenExile").join("character-v1.json"))
}

#[cfg(not(target_arch = "wasm32"))]
fn atomic_write(path: &std::path::Path, data: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let dir = path.parent().ok_or_else(|| std::io::Error::new(std::io::ErrorKind::InvalidInput, "save path has no parent"))?;
    std::fs::create_dir_all(dir)?;
    let temp = path.with_extension("tmp");
    let mut file = std::fs::File::create(&temp)?;
    file.write_all(data)?;
    file.sync_all()?;
    std::fs::rename(temp, path)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn progress_roundtrip_and_rejects_bad_version() {
        let mut source = Game::field(7); source.player.level = 5; source.player.points = 4;
        source.player.passives[1] = true;
        source.player.inventory.push(crate::items::roll_item(&mut source.rng, 3, 0.5));
        source.player.sockets[crate::sim::FIREBALL][0] = Some(Support::Multishot);
        let item_name = source.player.inventory[0].name.clone();
        source.enter_area(3);
        let text = serde_json::to_string(&CharacterSave::capture(&source)).unwrap();
        let mut target = Game::field(8);
        assert!(serde_json::from_str::<CharacterSave>(&text).unwrap().apply(&mut target));
        assert_eq!((target.area, target.max_area, target.return_area, target.player.level, target.player.points), (crate::sim::TOWN, 3, 3, 5, 4));
        source.stash.push(source.player.inventory[0].clone()); source.gold = 77;
        let text2 = serde_json::to_string(&CharacterSave::capture(&source)).unwrap();
        let mut t2 = Game::field(9);
        assert!(serde_json::from_str::<CharacterSave>(&text2).unwrap().apply(&mut t2));
        assert_eq!((t2.stash.len(), t2.gold), (1, 77));
        assert!(target.player.passives[1]);
        assert_eq!(target.player.inventory[0].name, item_name);
        assert_eq!(target.player.sockets[crate::sim::FIREBALL][0], Some(Support::Multishot));
        let mut bad = CharacterSave::capture(&source); bad.version = 99;
        assert!(!bad.apply(&mut target));
        assert_eq!(target.area, crate::sim::TOWN);
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn native_save_roundtrip_and_invalid_file_is_preserved() {
        let dir = std::env::temp_dir().join(format!("ashen-save-test-{}-{:?}", std::process::id(), std::thread::current().id()));
        let path = dir.join("character.json");
        let make = || Saves { roster: None, settings: Settings::default(), loaded: false, elapsed: 0.0, previous: String::new(), path: Some(path.clone()), writable: true };
        let mut first = Game::field(1);
        let mut saves = make();
        assert!(saves.update(&mut first, 0.0));
        first.player.level = 7;
        saves.update(&mut first, 3.1);
        let mut second = Game::field(2);
        assert!(make().update(&mut second, 0.0));
        assert_eq!(second.player.level, 7);
        // A second character is kept alongside the first.
        let mut roster = make();
        let mut g = Game::field(3);
        assert!(roster.update(&mut g, 0.0));
        assert_eq!(g.player.level, 7);
        assert!(roster.create(&mut g, 5));
        assert_eq!((g.player.level, roster.active()), (1, 1));
        roster.settings.volume = 0.3;
        roster.update(&mut g, 3.1);
        let mut h = Game::field(4);
        let mut again = make();
        assert!(again.update(&mut h, 0.0));
        assert_eq!((again.summaries(&h).len(), again.active(), again.settings.volume), (2, 1, 0.3));
        again.switch(&mut h, 0, 6);
        assert_eq!(h.player.level, 7);
        again.delete(&mut h, 0, 7);
        assert_eq!((again.summaries(&h).len(), h.player.level), (1, 1));
        std::fs::write(&path, b"broken").unwrap();
        let mut bad = make();
        bad.update(&mut second, 3.1);
        assert_eq!(std::fs::read(&path).unwrap(), b"broken");
        std::fs::remove_dir_all(dir).unwrap();
    }
}

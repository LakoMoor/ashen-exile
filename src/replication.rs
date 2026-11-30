//! Compact, validated world frames for the future shared combat transport.
//! Players and their personal progress are deliberately not part of this frame.
use crate::sim::{Ai, Attack, Enemy, Game, Kind, Modifier, ARENA};
use macroquad::math::vec2;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

const SCALE: f32 = 100.0;
const LIMIT: usize = 60;
fn pack(v: f32) -> i32 { (v * SCALE).round() as i32 }
fn unpack(v: i32) -> f32 { v as f32 / SCALE }

// id, kind, modifier, x, y, hp, max hp, radius, AI phase, attack, remaining,
// total, target x/y, chilled, facing, attack pattern. Integers keep frames small.
#[derive(Clone, Debug, Serialize, Deserialize)]
struct Mob(u32, u8, u8, i32, i32, i32, i32, i32, u8, u8, i32, i32, i32, i32, i32, i32, u32);

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct WorldFrame {
    v: u8,
    area: u32,
    seed: u32,
    next: u32,
    mobs: Vec<Mob>,
}

/// A guest's hit request, scoped to a particular generated area.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct HitRequest {
    pub area: u32,
    pub seed: u32,
    pub sequence: u32,
    pub enemy: u32,
    pub damage: f32,
}

/// A batch of hits dealt by a guest, published in the room state.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct HitPayload {
    pub from: String,
    pub area: u32,
    pub seed: u32,
    pub sequence: u32,
    pub enemy: u32,
    pub damage: f32,
}

/// Keeps duplicate deliveries from applying damage twice. Reset on room/area change.
#[derive(Default)]
pub(crate) struct HitLedger { last: HashMap<String, u32> }
impl HitLedger {
    pub(crate) fn apply(&mut self, sender: &str, hit: &HitRequest, game: &mut Game) -> bool {
        if sender.is_empty() || sender.len() > 128 || hit.area != game.area || hit.seed != game.seed
            || hit.sequence == 0 || !hit.damage.is_finite() || hit.damage <= 0.0 || hit.damage > 100000.0
            || self.last.get(sender).is_some_and(|last| hit.sequence <= *last) { return false; }
        let Some(enemy) = game.enemies.iter_mut().find(|enemy| enemy.id == hit.enemy && enemy.hp > 0.0) else { return false };
        enemy.hp -= hit.damage;
        enemy.flash = 0.1;
        if matches!(enemy.ai, Ai::Idle) { enemy.ai = Ai::Chase; }
        self.last.insert(sender.to_owned(), hit.sequence);
        true
    }
}
fn attack_code(a: Attack) -> u8 { match a { Attack::Melee => 1, Attack::Arrow => 2, Attack::Slam => 3, Attack::Ring => 4, Attack::Summon => 5 } }
fn attack_from(c: u8) -> Option<Attack> { Some(match c { 1 => Attack::Melee, 2 => Attack::Arrow, 3 => Attack::Slam, 4 => Attack::Ring, 5 => Attack::Summon, _ => return None }) }
impl WorldFrame {
    pub(crate) fn capture(game: &Game) -> Self {
        let mobs = game.enemies.iter().map(|e| {
            let (phase, attack, t, total, tx, ty) = match e.ai {
                Ai::Idle => (0, 0, 0, 0, 0, 0),
                Ai::Chase => (1, 0, 0, 0, 0, 0),
                Ai::Windup { attack, t, total, target } => (2, attack_code(attack), pack(t), pack(total), pack(target.x), pack(target.y)),
                Ai::Recover(t) => (3, 0, pack(t), 0, 0, 0),
            };
            let kind = match e.kind { Kind::Skeleton => 0, Kind::Archer => 1, Kind::Brute => 2, Kind::Boss => 3 };
            let rare = match e.rare { None => 0, Some(Modifier::Hasted) => 1, Some(Modifier::Armoured) => 2, Some(Modifier::Burning) => 3 };
            Mob(e.id, kind, rare, pack(e.pos.x), pack(e.pos.y), pack(e.hp.max(0.0)), pack(e.max_hp), pack(e.radius), phase, attack, t, total, tx, ty, pack(e.chill.max(0.0)), pack(e.facing), e.pattern as u32)
        }).collect();
        Self { v: 1, area: game.area, seed: game.seed, next: game.next_enemy_id, mobs }
    }
    /// Decode the entire untrusted frame before touching the live world.
    fn decode(self, area: u32) -> Option<(u32, u32, Vec<Enemy>)> {
        if self.v != 1 || self.area != area || self.mobs.len() > LIMIT || self.next == 0 { return None; }
        let mut ids = HashSet::new();
        let mut enemies = Vec::with_capacity(self.mobs.len());
        for Mob(id, kind, rare, x, y, hp, max_hp, radius, phase, attack, t, total, tx, ty, chill, facing, pattern) in self.mobs {
            if id == 0 || id >= self.next || !ids.insert(id) || kind > 3 || rare > 3 || hp < 0 || max_hp <= 0 || hp > max_hp || radius <= 0 || radius > 500
                || x < -500 || y < -500 || x > pack(ARENA + 5.0) || y > pack(ARENA + 5.0)
                || t < 0 || t > 100000 || total < 0 || total > 100000 || chill < 0 || chill > 100000 || facing.unsigned_abs() > 100000 || pattern > 100000 { return None; }
            let ai = match phase {
                0 if attack == 0 => Ai::Idle,
                1 if attack == 0 => Ai::Chase,
                2 if total > 0 && tx >= -500 && ty >= -500 && tx <= pack(ARENA + 5.0) && ty <= pack(ARENA + 5.0) => {
                    let a = attack_from(attack)?;
                    Ai::Windup { attack: a, t: unpack(t), total: unpack(total), target: vec2(unpack(tx), unpack(ty)) }
                },
                3 if attack == 0 => Ai::Recover(unpack(t)),
                _ => return None,
            };
            enemies.push(Enemy {
                id, kind: match kind { 0 => Kind::Skeleton, 1 => Kind::Archer, 2 => Kind::Brute, _ => Kind::Boss },
                rare: match rare { 0 => None, 1 => Some(Modifier::Hasted), 2 => Some(Modifier::Armoured), _ => Some(Modifier::Burning) },
                pos: vec2(unpack(x), unpack(y)), hp: unpack(hp), max_hp: unpack(max_hp), radius: unpack(radius), ai,
                chill: unpack(chill), flash: 0.0, facing: unpack(facing), pattern: pattern as usize,
            });
        }
        Some((self.seed, self.next, enemies))
    }
    pub(crate) fn valid_for(&self, area: u32) -> bool { self.clone().decode(area).is_some() }
    /// Reject the entire untrusted frame before touching the live world.
    pub(crate) fn apply(self, game: &mut Game) -> bool {
        let Some((seed, next, enemies)) = self.decode(game.area) else { return false };
        game.replace_enemies(enemies);
        game.adopt_seed(seed);
        game.next_enemy_id = next;
        true
    }
}

/// A received frame is staged separately, never silently replacing the local fight.
#[derive(Default)]
pub(crate) struct WorldInbox { pub(crate) frame: Option<WorldFrame> }
impl WorldInbox {
    pub(crate) fn accept(&mut self, area: u32, bytes: &[u8]) -> bool {
        if bytes.len() > 3600 { self.frame = None; return false; }
        match serde_json::from_slice::<WorldFrame>(bytes) {
            Ok(frame) if frame.valid_for(area) => { self.frame = Some(frame); true }
            _ => { self.frame = None; false }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn frames_round_trip_and_invalid_packets_do_not_change_the_world() {
        let mut source = Game::field(55);
        source.enemies[0].ai = Ai::Windup { attack: Attack::Slam, t: 0.4, total: 1.2, target: vec2(12.0, 15.0) };
        source.enemies[0].hp -= 3.0;
        let frame = WorldFrame::capture(&source);
        let bytes = serde_json::to_vec(&frame).unwrap();
        let mut target = Game::field(123);
        assert!(serde_json::from_slice::<WorldFrame>(&bytes).unwrap().apply(&mut target));
        assert_eq!(target.enemies.len(), source.enemies.len());
        assert_eq!(target.enemies[0].id, source.enemies[0].id);
        assert!((target.enemies[0].hp - source.enemies[0].hp).abs() < 0.011);
        assert!(matches!(target.enemies[0].ai, Ai::Windup { attack: Attack::Slam, .. }));
        let before = target.enemies.len();
        let mut invalid = frame.clone(); invalid.mobs.push(invalid.mobs[0].clone());
        assert!(!invalid.apply(&mut target));
        assert_eq!(target.enemies.len(), before);
        let mut invalid_facing = frame.clone(); invalid_facing.mobs[0].15 = i32::MIN;
        assert!(!invalid_facing.apply(&mut target));
        let mut wrong_area = frame; wrong_area.area += 1;
        assert!(!wrong_area.apply(&mut target));
        assert_eq!(target.enemies.len(), before);
    }
    #[test]
    fn representative_frame_fits_owner_state_limit() {
        let mut game = Game::field(42);
        while game.enemies.len() < LIMIT { game.spawn(Kind::Skeleton, vec2(18.0, 18.0), None); }
        let bytes = serde_json::to_vec(&WorldFrame::capture(&game)).unwrap();
        assert!(bytes.len() < 3800, "frame uses {} bytes", bytes.len());
    }

    #[test]
    fn inbox_stages_only_complete_valid_frames_for_the_local_area() {
        let game = Game::field(22);
        let frame = WorldFrame::capture(&game);
        let bytes = serde_json::to_vec(&frame).unwrap();
        let mut inbox = WorldInbox::default();
        assert!(inbox.accept(game.area, &bytes));
        assert!(inbox.frame.is_some());
        assert!(!inbox.accept(game.area + 1, &bytes));
        assert!(inbox.frame.is_none());
        assert!(!inbox.accept(game.area, &bytes[..bytes.len() / 2]));
        assert!(inbox.frame.is_none());
        assert!(!inbox.accept(game.area, &vec![b' '; 3601]));
    }

    #[test]
    fn hit_requests_are_scoped_and_not_applied_twice() {
        let mut game = Game::field(3);
        let enemy = game.enemies[0].id;
        let before = game.enemies[0].hp;
        let mut ledger = HitLedger::default();
        let hit = HitRequest { area: game.area, seed: game.seed, sequence: 1, enemy, damage: 5.0 };
        assert!(ledger.apply("guest", &hit, &mut game));
        assert!(!ledger.apply("guest", &hit, &mut game));
        assert_eq!(game.enemies[0].hp, before - 5.0);
        let mut stale = hit.clone(); stale.sequence = 2; stale.seed ^= 1;
        assert!(!ledger.apply("guest", &stale, &mut game));
        let mut invalid = hit; invalid.sequence = 2; invalid.damage = f32::NAN;
        assert!(!ledger.apply("guest", &invalid, &mut game));
        assert_eq!(game.enemies[0].hp, before - 5.0);
    }

    #[test]
    fn guests_are_rewarded_for_enemies_the_leader_removed() {
        let mut leader = Game::field(9);
        let mut guest = Game::field(10);
        assert!(WorldFrame::capture(&leader).apply(&mut guest));
        guest.shared = true;
        let (xp, gold, kills) = (guest.player.xp, guest.gold, guest.kills);
        leader.enemies.remove(0);
        assert!(WorldFrame::capture(&leader).apply(&mut guest));
        assert_eq!(guest.kills, kills + 1);
        assert!(guest.gold > gold && (guest.player.xp > xp || guest.player.level > 1));
        assert_eq!(guest.enemies.len(), leader.enemies.len());
    }
}

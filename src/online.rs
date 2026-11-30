//! Browser room bridge. Native builds remain offline until a native transport is added.
use macroquad::prelude::*;
use crate::sim::Game;

pub struct Remote { pub pos: Vec2, pub facing: Vec2, pub walk: f32, pub moving: f32, pub attack: f32 }

#[cfg(target_arch = "wasm32")]
extern "C" {
    fn online_publish(x: f32, y: f32, dx: f32, dy: f32, walk: f32, swing: f32, area: u32, dead: u32, level: u32, life: f32);
    fn online_text(kind: u32, index: u32, ptr: *mut u8, cap: u32) -> u32;
    fn online_action(kind: u32);
    fn online_in_room() -> u32;
    fn online_count() -> u32;
    fn online_field(index: u32, field: u32) -> f32;
    fn online_is_leader() -> u32;
    fn online_follows_leader(area: u32) -> u32;
    fn online_world_publish(ptr: *const u8, len: u32);
    fn online_world_revision() -> u32;
    fn online_world_length() -> u32;
    fn online_world_read(ptr: *mut u8, len: u32);
    fn online_world_ack(revision: u32, accepted: u32);
    fn online_hit_publish(ptr: *const u8, len: u32);
    fn online_hit_length() -> u32;
    fn online_hit_read(ptr: *mut u8, len: u32);
}

#[derive(Default)]
pub struct WorldReceiver {
    #[cfg(target_arch = "wasm32")]
    revision: u32,
    #[cfg(target_arch = "wasm32")]
    inbox: crate::replication::WorldInbox,
}
impl WorldReceiver {
    /// Apply the room leader's frame to this world when a new one arrives.
    /// A frame replaces the local enemies so every screen sees the same fight;
    /// the local simulation is not run for them.
    pub fn poll(&mut self, game: &mut Game) {
        #[cfg(target_arch = "wasm32")]
        unsafe {
            let revision = online_world_revision();
            if revision == self.revision { return; }
            self.revision = revision;
            let len = online_world_length() as usize;
            if len == 0 || len > 3600 {
                self.inbox.frame = None;
                online_world_ack(revision, 0);
                return;
            }
            let mut bytes = vec![0; len];
            online_world_read(bytes.as_mut_ptr(), len as u32);
            let accepted = self.inbox.accept(game.area, &bytes);
            online_world_ack(revision, accepted as u32);
            if let Some(frame) = self.inbox.frame.take() {
                if frame.apply(game) {
                    game.shared = true;
                }
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        let _ = game;
    }
}

/// Send a bounded world frame from the current room leader; recipients do not yet apply it.
pub fn publish_world(game: &Game, elapsed: &mut f32, dt: f32) {
    #[cfg(target_arch = "wasm32")]
    unsafe {
        if online_is_leader() == 0 { *elapsed = 0.2; return; }
        *elapsed += dt;
        if *elapsed >= 0.2 {
            *elapsed = 0.0;
            if let Ok(bytes) = serde_json::to_vec(&crate::replication::WorldFrame::capture(game)) {
                online_world_publish(bytes.as_ptr(), bytes.len() as u32);
            }
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    { let _ = (game, elapsed, dt); }
}

/// Apply hits sent by room guests to the shared enemies. The room leader owns
/// the world; guests forward their damage through the room state and the leader
/// applies it here so every screen sees the same enemies.
pub struct HitInbox {
    #[cfg(target_arch = "wasm32")]
    ledger: crate::replication::HitLedger,
}

impl Default for HitInbox {
    fn default() -> Self {
        Self {
            #[cfg(target_arch = "wasm32")]
            ledger: crate::replication::HitLedger::default(),
        }
    }
}

impl HitInbox {
    pub fn poll(&mut self, game: &mut Game) {
        #[cfg(target_arch = "wasm32")]
        unsafe {
            let len = online_hit_length() as usize;
            if len == 0 || len > 1600 { return; }
            let mut bytes = vec![0; len];
            online_hit_read(bytes.as_mut_ptr(), len as u32);
            if let Ok(hits) = serde_json::from_slice::<Vec<crate::replication::HitPayload>>(&bytes) {
                for hit in hits {
                    let request = crate::replication::HitRequest { area: hit.area, seed: hit.seed, sequence: hit.sequence, enemy: hit.enemy, damage: hit.damage };
                    self.ledger.apply(&hit.from, &request, game);
                }
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        let _ = game;
    }
}

/// Send a batch of hits dealt by this guest to the room leader.
pub fn publish_hits(game: &mut Game) {
    let hits = game.drain_hits();
    if hits.is_empty() { return; }
    let sequence = game.hit_sequence;
    let payload: Vec<crate::replication::HitPayload> = hits.iter().map(|(enemy, damage)| crate::replication::HitPayload {
        from: String::new(),
        area: game.area,
        seed: game.seed,
        sequence,
        enemy: *enemy,
        damage: *damage,
    }).collect();
    game.hit_sequence += payload.len() as u32;
    if let Ok(bytes) = serde_json::to_vec(&payload) {
        #[cfg(target_arch = "wasm32")]
        unsafe { online_hit_publish(bytes.as_ptr(), bytes.len() as u32); }
        #[cfg(not(target_arch = "wasm32"))]
        let _ = bytes;
    }
}

/// True when another player leads this room and is in the same area, so the
/// enemies here come from their frames rather than the local simulation.
pub fn follows_leader(area: u32) -> bool {
    #[cfg(target_arch = "wasm32")]
    unsafe { online_follows_leader(area) != 0 }
    #[cfg(not(target_arch = "wasm32"))]
    { let _ = area; false }
}

pub fn update(game: &Game) {
    #[cfg(target_arch = "wasm32")]
    unsafe { online_publish(game.player.pos.x, game.player.pos.y, game.player.facing.x, game.player.facing.y, game.player.walk, game.player.swing, game.area, game.dead as u32, game.player.level, (game.player.hp / game.player.stats().max_hp).clamp(0.0, 1.0)); }
    #[cfg(not(target_arch = "wasm32"))]
    let _ = game;
}

pub fn players(area: u32) -> Vec<Remote> {
    #[cfg(target_arch = "wasm32")]
    unsafe {
        (0..online_count().min(8)).filter_map(|i| {
            let f = |n| online_field(i, n);
            if f(7) as u32 != area || f(8) != 0.0 { return None; }
            let values = [f(0), f(1), f(2), f(3), f(4), f(5), f(6)];
            if !values.iter().all(|v| v.is_finite()) { return None; }
            Some(Remote { pos: vec2(values[0], values[1]), facing: vec2(values[2], values[3]), walk: values[4], moving: values[5], attack: values[6] })
        }).collect()
    }
    #[cfg(not(target_arch = "wasm32"))]
    { let _ = area; Vec::new() }
}

/// One party member as the party window shows them.
pub struct Member { pub name: String, pub level: u32, pub area: u32, pub life: f32, pub leader: bool }

#[cfg(target_arch = "wasm32")]
fn text(kind: u32, index: u32) -> String {
    let mut buf = vec![0u8; 64];
    let n = unsafe { online_text(kind, index, buf.as_mut_ptr(), 64) } as usize;
    buf.truncate(n.min(64));
    String::from_utf8_lossy(&buf).into_owned()
}

/// Whether this browser is in a room.
pub fn in_room() -> bool {
    #[cfg(target_arch = "wasm32")]
    unsafe { online_in_room() != 0 }
    #[cfg(not(target_arch = "wasm32"))]
    false
}

/// The room code, empty when offline.
pub fn room_code() -> String {
    #[cfg(target_arch = "wasm32")]
    { text(0, 0) }
    #[cfg(not(target_arch = "wasm32"))]
    String::new()
}

/// Other players in the room (the local player is not included).
pub fn party() -> Vec<Member> {
    #[cfg(target_arch = "wasm32")]
    unsafe {
        (0..online_count().min(8)).map(|i| {
            let f = |n| online_field(i, n);
            Member { name: text(1, i), level: f(9) as u32, area: f(7) as u32, life: f(10).clamp(0.0, 1.0), leader: f(11) != 0.0 }
        }).collect()
    }
    #[cfg(not(target_arch = "wasm32"))]
    Vec::new()
}

pub fn is_leader() -> bool {
    #[cfg(target_arch = "wasm32")]
    unsafe { online_is_leader() != 0 }
    #[cfg(not(target_arch = "wasm32"))]
    false
}

/// 1 = copy invite link, 2 = leave the room, 3 = find a party.
pub fn action(kind: u32) {
    #[cfg(target_arch = "wasm32")]
    unsafe { online_action(kind) }
    #[cfg(not(target_arch = "wasm32"))]
    let _ = kind;
}

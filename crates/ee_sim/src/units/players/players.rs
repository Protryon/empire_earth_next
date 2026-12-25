//! The players' diplomacy table (RUST_PLAN R5b.4 leaf 5; the combat lane's store fields (5)): each player object's id
//! and stances toward the 17 player ids (`EEPlayer::mEnemies`: non-zero, at war), readable by the player object (the
//! combat reads' player handle) without a call into C++.
//!
//! The C++ reports a player's whole table where it writes `enemies` (`EEPlayer::Reset`, the loads,
//! `SetDiplomaticStance`) and drops it with the player object (`~RTSPlayer`); the capture's USCK check compares the
//! world's players with it.
//!
//! Determinism: a `BTreeMap` by the player's handle, read by key only; plain stores of the C++ values.

use crate::ids::{PlayerHandle, PlayerId, RecordedPlayer};
use std::collections::BTreeMap;

/// The player ids (`gWorld.players`, `enemies`: 17 entries).
pub const EE_UNITS_PLAYER_COUNT: usize = PlayerId::MAX_SLOTS;

/// One player object's table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlayerRecord {
    /// `player_id`
    pub id: RecordedPlayer,
    /// `enemies` (the `unsigned long`s' low 32 bits: the stances are 0 and 1, the scenario's diplomacy values)
    pub enemies: [u32; EE_UNITS_PLAYER_COUNT],
}

impl Default for PlayerRecord {
    fn default() -> Self {
        Self { id: PlayerId::GAIA.into(), enemies: [0; EE_UNITS_PLAYER_COUNT] }
    }
}

impl From<&crate::world::Player> for PlayerRecord {
    fn from(player: &crate::world::Player) -> Self {
        Self { id: player.player_id().into(), enemies: player.saved.enemies }
    }
}

impl PlayerRecord {
    /// A recorded player number need not name one of this table's 17 slots.
    pub(crate) fn stance(&self, other: RecordedPlayer) -> Option<u32> {
        Some(self.enemies[other.slot()?.index()])
    }

    pub(crate) fn at_war(&self, other: RecordedPlayer) -> bool {
        self.stance(other).is_some_and(|v| v != 0)
    }
}

/// The tables by player object.
#[derive(Debug, Default)]
pub struct Players {
    players: BTreeMap<PlayerHandle, PlayerRecord>,
}

impl Players {
    pub const fn new() -> Self {
        Players { players: BTreeMap::new() }
    }

    /// A player's table as the C++ has it now (replacing any).
    pub fn set(&mut self, object: PlayerHandle, record: PlayerRecord) {
        self.players.insert(object, record);
    }

    /// The player object goes. True when it had a table.
    pub fn drop_player(&mut self, object: PlayerHandle) -> bool {
        self.players.remove(&object).is_some()
    }

    pub(super) fn hostile_to(&self, owner: PlayerHandle, player: PlayerHandle) -> bool {
        hostile_to(&self.players, owner, player)
    }

    pub fn get(&self, object: PlayerHandle) -> Option<&PlayerRecord> {
        self.players.get(&object)
    }

    /// `enemies[other]` of the player object (None: no table, or an id out of range).
    pub fn enemy(&self, object: PlayerHandle, other: u32) -> Option<u32> {
        self.players.get(&object)?.stance(RecordedPlayer::from_record(other))
    }

    /// TEST ONLY: the world's players (object, as the C++ has it) against the tables: the count that differ or
    /// have none.
    pub fn check(&self, objects: &[(PlayerHandle, PlayerRecord)]) -> u32 {
        objects.iter().filter(|(o, r)| self.players.get(o) != Some(r)).count() as u32
    }

    pub fn len(&self) -> usize {
        self.players.len()
    }

    pub fn is_empty(&self) -> bool {
        self.players.is_empty()
    }
}

/// Publish while the same player and its saved record are still owned by
/// the same World. No call into the selection or sight systems occurs here.
pub(super) fn set_stance(world: &mut crate::World, player: PlayerHandle, target: PlayerId, stance: u32) {
    let p = world.player_by_handle_mut(player).expect("player handle not in World");
    p.saved.enemies[target.index()] = stance;
    super::us_fill::publish_player(world, player);
}

pub(super) fn load_stances(world: &mut crate::World, player: PlayerHandle, enemies: [u32; 17], send_chat: [bool; 17]) {
    if let Some(p) = world.player_by_handle_mut(player) {
        p.saved.enemies = enemies;
        p.saved.send_chat_message = send_chat;
    }
    super::us_fill::publish_player(world, player);
}

pub(super) fn reset_record(world: &mut crate::World, player: PlayerHandle) {
    if let Some(p) = world.player_by_handle_mut(player) {
        let id = p.raw_id();
        super::player_tick::reset(&mut p.saved, id);
        super::player_objects::clear_statistics(p);
        p.statistics.name.assign(&p.names.name);
    }
    super::us_fill::publish_player(world, player);
    let classes = world.unit_classes().len();
    if let Some(p) = world.player_by_handle_mut(player) {
        p.objects.upgrades.resize(classes, None);
    }
}

pub(super) fn hostile_to(
    records: &BTreeMap<PlayerHandle, PlayerRecord>,
    owner: PlayerHandle,
    player: PlayerHandle,
) -> bool {
    let Some(me) = records.get(&player) else { return false };
    records.get(&owner).is_some_and(|p| p.at_war(me.id))
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn player(tag: usize) -> PlayerHandle {
        PlayerHandle::fixture(tag)
    }

    fn rec(id: u32) -> PlayerRecord {
        let mut r = PlayerRecord { id: RecordedPlayer::from_record(id), ..Default::default() };
        for (i, e) in r.enemies.iter_mut().enumerate() {
            *e = u32::from(i as u32 != id);
        }
        r
    }

    #[test]
    fn staged_players_publish_stances_without_touching_the_installed_player() {
        let mut w = crate::World::new();
        let slot = crate::ids::PlayerId::new(1).unwrap();
        let mut p = Box::new(crate::world::Player::new());
        p.rts.player_id = PlayerId::new(1).unwrap();
        w.set_player(slot, p);
        let live = w.player_key(slot).unwrap();
        let mut staged = Box::new(crate::world::Player::new());
        staged.rts.player_id = PlayerId::new(1).unwrap();
        let staged = w.register_unplaced_player(staged);
        reset_record(&mut w, staged);
        assert_eq!(w.unit_players.enemy(staged, 1), Some(0));
        assert_eq!(w.unit_players.enemy(staged, 2), Some(1));
        load_stances(&mut w, staged, [9; 17], [false; 17]);
        set_stance(&mut w, staged, PlayerId::new(2).unwrap(), 7);
        assert_eq!(w.unit_players.enemy(staged, 2), Some(7));
        assert_eq!(w.unit_players.enemy(staged, 3), Some(9));
        assert_eq!(w.unit_players.get(staged).unwrap().enemies, w.player_by_handle(staged).unwrap().saved.enemies);
        assert!(!w.player_by_handle(staged).unwrap().saved.send_chat_message[2]);
        assert!(w.unit_players.get(live).is_none());
    }

    #[test]
    fn a_table_is_read_by_its_object() {
        let mut p = Players::new();
        p.set(player(0x100), rec(1));
        p.set(player(0x200), rec(2));
        assert!(p.hostile_to(player(0x100), player(0x200)));
        assert!(!p.hostile_to(player(0x100), player(0x300)));
        assert_eq!(p.enemy(player(0x100), 1), Some(0));
        assert_eq!(p.enemy(player(0x100), 2), Some(1));
        assert_eq!(p.enemy(player(0x100), 17), None);
        assert_eq!(p.enemy(player(0x300), 1), None);
        // an alliance written over
        let mut allied = rec(1);
        allied.enemies[2] = 0;
        p.set(player(0x100), allied);
        assert!(!p.hostile_to(player(0x100), player(0x200)));
        assert!(p.hostile_to(player(0x200), player(0x100)));
        assert_eq!(p.enemy(player(0x100), 2), Some(0));
        assert_eq!(p.check(&[(player(0x100), allied), (player(0x200), rec(2))]), 0);
        assert_eq!(p.check(&[(player(0x100), rec(1)), (player(0x400), rec(4))]), 2);
        assert!(p.drop_player(player(0x100)));
        assert!(!p.drop_player(player(0x100)));
        assert_eq!(p.len(), 1);
    }

    #[test]
    fn diplomacy_preserves_stances_and_rejects_invalid_words_before_indexing() {
        let mut record = rec(3);
        record.enemies[0] = 9;
        record.enemies[16] = 7;
        for (slot, value) in [(0, 9), (3, 0), (16, 7)] {
            let other = RecordedPlayer::from_record(slot);
            assert_eq!(record.stance(other), Some(value));
            assert_eq!(record.at_war(other), value != 0);
        }
        for word in [17, 256, 257, 0x1_0010, u32::MAX] {
            let other = RecordedPlayer::from_record(word);
            assert_eq!(record.stance(other), None);
            assert!(!record.at_war(other));
        }
    }

    #[test]
    fn diplomacy_helpers_round_trip() {
        let words: [u32; EE_UNITS_PLAYER_COUNT] = std::array::from_fn(|i| i as u32);
        let mut w = crate::World::new();
        let record = PlayerRecord { id: RecordedPlayer::from_record(5), enemies: words };
        w.unit_players.set(player(0xfe00_0000), record);
        assert_eq!(w.unit_players.enemy(player(0xfe00_0000), 16), Some(16));
        assert_eq!(w.unit_players.check(&[(player(0xfe00_0000), record)]), 0);
        assert_eq!(crate::units::us_fill::clear_player(&mut w, player(0xfe00_0000)), 0);
        assert!(w.unit_players.is_empty());
    }
}

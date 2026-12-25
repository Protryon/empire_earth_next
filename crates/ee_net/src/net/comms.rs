//! What a network session's threads tell each other: the next tick, the players, the pause, the physics' progress
//! (NESynchronousCommunications' state, the base class of the lock-step server and client). The game's session holds
//! one and shares it with its server or client.
//!
//! The clock of the game, the physics, the server's and the client's threads read and write the fields, each for
//! itself, so each is an atomic of its own.

use std::sync::atomic::Ordering::SeqCst;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU8};

#[derive(Debug)]
pub struct Comms {
    /// The number of the communications tick that comes next, [`UNCONNECTED`] before a connection.
    next_tick: AtomicU32,
    player_number: AtomicU32,
    /// The communications ticks the physics has worked off.
    cts_processed: AtomicU32,
    /// The average time of a physics tick, in milliseconds.
    average_physics_update: AtomicU32,
    human_players: AtomicU8,
    paused: AtomicBool,
    multiplayer: AtomicBool,
}

const UNCONNECTED: u32 = u32::MAX;

impl Comms {
    /// `cts_processed`: the first communications tick for a server, 0 for a client.
    pub fn new(cts_processed: u32) -> Self {
        Self {
            next_tick: AtomicU32::new(UNCONNECTED),
            player_number: AtomicU32::new(0),
            cts_processed: AtomicU32::new(cts_processed),
            average_physics_update: AtomicU32::new(0),
            human_players: AtomicU8::new(0),
            paused: AtomicBool::new(false),
            multiplayer: AtomicBool::new(false),
        }
    }

    /// The number of the communications tick that comes next: none before the host has let this machine in.
    pub fn next_tick(&self) -> Option<u32> {
        Some(self.next_tick.load(SeqCst)).filter(|&tick| tick != UNCONNECTED)
    }
    pub fn set_next_tick(&self, tick: Option<u32>) {
        self.next_tick.store(tick.unwrap_or(UNCONNECTED), SeqCst);
    }

    pub fn player_number(&self) -> u32 {
        self.player_number.load(SeqCst)
    }
    pub fn set_player_number(&self, player: u32) {
        self.player_number.store(player, SeqCst);
    }

    /// The communications ticks the physics has worked off.
    pub fn cts_processed(&self) -> u32 {
        self.cts_processed.load(SeqCst)
    }
    pub fn set_cts_processed(&self, ticks: u32) {
        self.cts_processed.store(ticks, SeqCst);
    }
    pub fn increment_cts_processed(&self) {
        self.cts_processed.fetch_add(1, SeqCst);
    }

    /// The average time of a physics tick, in milliseconds.
    pub fn average_physics_update(&self) -> u32 {
        self.average_physics_update.load(SeqCst)
    }
    pub fn set_average_physics_update(&self, ms: u32) {
        self.average_physics_update.store(ms, SeqCst);
    }

    pub fn human_players(&self) -> u8 {
        self.human_players.load(SeqCst)
    }
    pub fn set_human_players(&self, players: u8) {
        self.human_players.store(players, SeqCst);
    }

    pub fn is_paused(&self) -> bool {
        self.paused.load(SeqCst)
    }
    pub fn set_paused(&self, paused: bool) {
        self.paused.store(paused, SeqCst);
    }

    pub fn is_multiplayer(&self) -> bool {
        self.multiplayer.load(SeqCst)
    }
    pub fn set_multiplayer(&self, multiplayer: bool) {
        self.multiplayer.store(multiplayer, SeqCst);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_session_has_no_tick_and_no_players() {
        let c = Comms::new(50);
        assert_eq!((c.next_tick(), c.cts_processed()), (None, 50));
        assert_eq!((c.player_number(), c.average_physics_update(), c.human_players()), (0, 0, 0));
        assert!(!c.is_paused() && !c.is_multiplayer());
    }

    #[test]
    fn the_fields_keep_what_they_are_given() {
        let c = Comms::new(0);
        c.set_next_tick(Some(0));
        assert_eq!(c.next_tick(), Some(0));
        c.set_next_tick(None);
        assert_eq!(c.next_tick(), None);
        c.set_cts_processed(u32::MAX);
        c.increment_cts_processed();
        assert_eq!(c.cts_processed(), 0);
        c.set_player_number(3);
        c.set_average_physics_update(123);
        c.set_human_players(2);
        c.set_paused(true);
        assert_eq!((c.player_number(), c.average_physics_update(), c.human_players()), (3, 123, 2));
        assert!(c.is_paused() && !c.is_multiplayer());
        c.set_multiplayer(true);
        assert!(c.is_multiplayer());
    }
}

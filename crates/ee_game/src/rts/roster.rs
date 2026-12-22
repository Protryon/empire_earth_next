//! Which player slots of the running game hold a player, for threads without the World.
//!
//! The network asks while it holds its communications tick lock, and another thread can wait for that lock with the
//! World in hand. So the answer is one atomic word: reading it never waits. Every change of the world's roster goes
//! through [`Present::edit`], which writes the word before the record is released.

use std::sync::atomic::{AtomicU32, Ordering};

use ee_sim::records::EeRtsWorldFields;

/// The world's player slots, for one edit.
pub struct Roster<'a>(&'a mut EeRtsWorldFields);

impl Roster<'_> {
    /// The player in `slot` (0: none).
    pub fn set_player(&mut self, slot: usize, player: usize) {
        self.0.mPlayers[slot] = player;
    }
    /// The slots in use, player zero included.
    pub fn set_count(&mut self, count: u32) {
        self.0.mNumPlayers = count;
    }
    pub fn clear(&mut self) {
        self.0.mPlayers.fill(0);
        self.0.mNumPlayers = 0;
    }
}

/// One bit per slot that counts and holds a player.
#[derive(Debug, Default)]
pub struct Present(AtomicU32);

impl Present {
    pub fn has(&self, player: u8) -> bool {
        self.0.load(Ordering::Acquire).checked_shr(u32::from(player)).is_some_and(|bits| bits & 1 != 0)
    }

    /// Change the roster and this mask together. The caller has the record to itself.
    pub(crate) fn edit<R>(&self, record: &mut EeRtsWorldFields, edit: impl FnOnce(&mut Roster<'_>) -> R) -> R {
        let result = edit(&mut Roster(record));
        self.0.store(mask(record), Ordering::Release);
        result
    }

    /// The mask still says what the World's roster does.
    pub(crate) fn follows(&self, record: &EeRtsWorldFields) -> bool {
        self.0.load(Ordering::Acquire) == mask(record)
    }
}

fn mask(record: &EeRtsWorldFields) -> u32 {
    let slots = record.mPlayers.iter().take(record.mNumPlayers as usize).enumerate();
    slots.fold(0, |mask, (slot, player)| mask | u32::from(*player != 0) << slot)
}

/// Two records name the same players in the same slots.
pub(crate) fn same(a: &EeRtsWorldFields, b: &EeRtsWorldFields) -> bool {
    a.mNumPlayers == b.mNumPlayers && a.mPlayers == b.mPlayers
}

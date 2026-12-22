//! Which player slots of the running game hold a player, and where the network sends to each, for callers without the
//! World.
//!
//! The network asks while it holds its communications tick lock, and another thread can wait for that lock with the
//! World in hand. It also asks on the thread that has the World, when the host leaves or an edict vote ends. So the
//! answers are atomics: reading them never waits and never enters the World. Every change of the world's roster goes
//! through [`Present::edit`], which writes the mask before the record is released. The send slots follow at the end of
//! each edit ([`Present::note`]): during one they are what the last edit left, or none for a player who has just come.

use std::sync::atomic::{AtomicU32, AtomicU8, Ordering};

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

/// `kSlotNone`: the network sends to no one.
const NO_SEND_SLOT: u8 = 0xff;

/// One bit per slot that counts and holds a player, and each player's send slot.
#[derive(Debug)]
pub struct Present {
    mask: AtomicU32,
    send_slots: [AtomicU8; SLOTS],
}

/// `mPlayers`' length.
const SLOTS: usize = 17;

impl Default for Present {
    fn default() -> Self {
        Self { mask: AtomicU32::new(0), send_slots: std::array::from_fn(|_| AtomicU8::new(NO_SEND_SLOT)) }
    }
}

impl Present {
    pub fn has(&self, player: u8) -> bool {
        self.mask.load(Ordering::Acquire).checked_shr(u32::from(player)).is_some_and(|bits| bits & 1 != 0)
    }

    /// The network slot of `player`, [`NO_SEND_SLOT`] without one.
    pub(crate) fn send_slot(&self, player: u8) -> u8 {
        if !self.has(player) {
            return NO_SEND_SLOT;
        }
        self.send_slots.get(usize::from(player)).map_or(NO_SEND_SLOT, |slot| slot.load(Ordering::Acquire))
    }

    /// Follow the players' send slots at the end of an edit.
    pub(crate) fn note(&self, world: &ee_sim::World) {
        let record = crate::gamecpp::records::world_rts(&world.shared);
        for (slot, &player) in self.send_slots.iter().zip(&record.mPlayers).take(record.mNumPlayers as usize) {
            let to = ee_sim::ids::PlayerHandle::from_raw(player)
                .and_then(|player| world.player_by_handle(player))
                .map_or(NO_SEND_SLOT, |player| player.rts.mSlot);
            slot.store(to, Ordering::Release);
        }
    }

    /// Change the roster and this mask together. The caller has the record to itself.
    pub(crate) fn edit<R>(&self, record: &mut EeRtsWorldFields, edit: impl FnOnce(&mut Roster<'_>) -> R) -> R {
        let before = record.mPlayers;
        let result = edit(&mut Roster(record));
        for (slot, _) in
            self.send_slots.iter().zip(before.iter().zip(&record.mPlayers)).filter(|(_, (old, new))| old != new)
        {
            slot.store(NO_SEND_SLOT, Ordering::Release);
        }
        self.mask.store(mask(record), Ordering::Release);
        result
    }

    /// The mask still says what the World's roster does.
    pub(crate) fn follows(&self, record: &EeRtsWorldFields) -> bool {
        self.mask.load(Ordering::Acquire) == mask(record)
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

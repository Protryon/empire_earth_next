//! Compare live player lists, the unit chain, diplomacy and update order
//! with the store. Emit USCK and stop on divergence.

use crate::app::capture_record::{flush, Record};
use crate::units::store::{EeUnitRecord, EeUnitStoreCheck};
use crate::units::us_fill::Roster;

/// "USCK", as `EE_COMBAT_TAG` builds it (the first letter in the low byte)
pub const USCK: u32 = u32::from_le_bytes(*b"USCK");

/// The world's objects and the store's checks.
trait UsHost {
    fn roster(&mut self, slot: usize) -> Option<Roster>;
    fn live_record(&mut self, unit: u64, list: Option<(u32, u64)>) -> (EeUnitRecord, u64);
    fn chain_first(&mut self) -> u64;
    fn chain_entry(&mut self, unit: u64) -> (u32, [u32; 2], u64);
    fn update_order(&mut self) -> Vec<u32>;
    fn tick(&mut self) -> u32;
    fn stop(&mut self);
    /// `ee_units_store_check`
    fn store_check(&mut self, objects: &[EeUnitRecord]) -> EeUnitStoreCheck;
    /// `ee_units_store_unlisted`
    fn store_unlisted(&mut self) -> Vec<u64>;
    /// `ee_units_store_check_unlisted`
    fn store_check_unlisted(&mut self, objects: &[EeUnitRecord], check: &mut EeUnitStoreCheck) -> u32;
    /// `ee_units_store_check_on_map`
    fn store_check_on_map(&mut self, ids: &[u32], objects: &[u64]) -> u32;
    /// Both store checksums in a single traversal.
    fn store_checksum_flags(&mut self) -> (u64, u64);
    /// `ee_units_player_check`
    fn player_check(&mut self, objects: &[u64], ids: &[u32], enemies: &[u32]) -> u32;
    /// `ee_units_order_check` (the index plus one of the first difference, 0 for none; a new peak unrecorded count)
    fn order_check(&mut self, ids: &[u32]) -> (u32, Option<u32>);
    /// `ee_units_order_count`
    fn order_count(&mut self) -> u32;
    /// the USCK record
    fn record(&mut self, r: &Record);
}

/// `EEUnitStoreCheck(where)`: the listed units' count; a difference reports and stops the process (exit 3).
fn check<H: UsHost + ?Sized>(h: &mut H, at: u64) -> u64 {
    let mut objects = Vec::new();
    for i in 0..crate::units::players::EE_UNITS_PLAYER_COUNT {
        let Some(list) = h.roster(i) else { continue };
        let mut unit = list.first;
        while unit != 0 {
            let (record, next) = h.live_record(unit, Some((list.owner, list.player)));
            objects.push(record);
            unit = next;
        }
    }
    let listed = objects.len() as u64;
    let mut check = h.store_check(&objects);
    // the unlisted units' records (the shots, a scenario's path points) against their objects; a difference counts
    // like a field's (the compared count stays the listed units', so the USCK record is unchanged while there is none)
    let unlisted = h.store_unlisted();
    let records: Vec<EeUnitRecord> = unlisted.iter().map(|&u| h.live_record(u, None).0).collect();
    let unlisted_bad = h.store_check_unlisted(&records, &mut check);
    if unlisted_bad != 0 {
        eprintln!("EE-UNIT-STORE: {} of the {} unlisted units differ from the store", unlisted_bad, unlisted.len());
        check.mismatches = check.mismatches.wrapping_add(unlisted_bad);
    }
    // the world's unit chain (the out-of-sync checksum's walk) against the records' on-the-map flags, and the
    // checksum's flags 1 and 2 over it (EEComplexUnit::GetChecksum) against the store's sums; a mismatch counts like a
    // field's
    let mut chain_ids = Vec::new();
    let mut chain_objects = Vec::new();
    let mut flag1: u32 = 0;
    let mut flag2: u32 = 0;
    let mut unit = h.chain_first();
    while unit != 0 {
        let (id, flags, next) = h.chain_entry(unit);
        chain_ids.push(id);
        chain_objects.push(unit);
        flag1 = flag1.wrapping_add(flags[0]);
        flag2 = flag2.wrapping_add(flags[1]);
        unit = next;
    }
    let off_map = h.store_check_on_map(&chain_ids, &chain_objects);
    let (store1, store2) = h.store_checksum_flags();
    let (store1, store2) = (store1 as u32, store2 as u32);
    if off_map != 0 || store1 != flag1 || store2 != flag2 {
        eprintln!(
            "EE-UNIT-STORE: the unit chain ({} units) and the store's on-the-map records differ: {}; flag 1 {:08x} over \
             the chain, {:08x} over the store; flag 2 {:08x}, {:08x}",
            chain_ids.len(),
            off_map,
            flag1,
            store1,
            flag2,
            store2
        );
        check.mismatches = check.mismatches.wrapping_add(if off_map != 0 { off_map } else { 1 });
    }
    // the world's players' diplomacy tables (players.rs); a difference counts like a field's
    let mut player_objects = Vec::new();
    let mut player_ids = Vec::new();
    let mut enemies = Vec::new();
    for i in 0..crate::units::players::EE_UNITS_PLAYER_COUNT {
        let Some(list) = h.roster(i) else { continue };
        player_objects.push(list.player);
        player_ids.push(list.owner);
        enemies.extend_from_slice(&list.enemies);
    }
    let differ = h.player_check(&player_objects, &player_ids, &enemies);
    if differ != 0 {
        eprintln!(
            "EE-UNIT-STORE: {} of the {} players' diplomacy tables differ from the store",
            differ,
            player_objects.len()
        );
        check.mismatches = check.mismatches.wrapping_add(differ);
    }
    // the stepped units' deque against the Rust list (order.rs), in order; a difference counts like a field's
    let order_ids = h.update_order();
    let (order_at, unrecorded) = h.order_check(&order_ids);
    if order_at != 0 {
        let rust_count = h.order_count();
        eprintln!(
            "EE-UNIT-STORE: the stepped units ({}) and the Rust list ({}) differ at index {}",
            order_ids.len(),
            rust_count,
            order_at - 1
        );
        check.mismatches = check.mismatches.wrapping_add(1);
    }
    if let Some(unrecorded) = unrecorded {
        let tick = h.tick();
        eprintln!(
            "EE-UNIT-ORDER: {} stepped units without a store record at {} (tick {})",
            unrecorded, at as u32, tick
        );
    }
    let mut record = Record::new(USCK);
    record.u32(at as u32);
    record.u32(check.compared);
    record.u32(check.mismatches);
    h.record(&record);
    if check.mismatches != 0 {
        eprintln!(
            "EE-UNIT-STORE: {} of {} units differ from the store ({} records) at {}: first id 0x{:08x} field {}",
            check.mismatches, check.compared, check.records, at as u32, check.first_id, check.first_field
        );
        flush();
        h.stop();
    }
    listed
}

#[cfg(not(test))]
pub mod game {
    use super::*;
    use crate::units::ffi::*;
    use crate::units::players::check_players;

    struct Game;

    impl UsHost for Game {
        fn roster(&mut self, slot: usize) -> Option<Roster> {
            let id = crate::ids::PlayerId::from_index(slot)?;
            crate::world::game_hooks::with_world(|w| w.player(id).map(Roster::read))
        }
        fn live_record(&mut self, unit: u64, list: Option<(u32, u64)>) -> (EeUnitRecord, u64) {
            crate::units::us_fill::game::checked_record(unit, list)
        }
        fn chain_first(&mut self) -> u64 {
            crate::world::game_hooks::world_units_first()
        }
        fn chain_entry(&mut self, unit: u64) -> (u32, [u32; 2], u64) {
            use crate::units::rec;
            let (id, kind) = rec::with_unit(unit, |u| (u.rts.mUnitID, u.rts.mObjectKind.mValue)).unwrap_or_default();
            // Checksum callbacks can read the World. Drop the unit borrow first,
            // and follow the link only once both checksums have been computed.
            let flags = if kind >= crate::units::kinds::EE_OBJECT_COMPLEX_UNIT {
                [1, 2].map(|flag| {
                    crate::units::cu_life::get_checksum(&mut crate::units::cu_body::game::Game::default(), unit, flag)
                        as u32
                })
            } else {
                [0; 2]
            };
            let next = rec::with_world_unit(unit, crate::units::us_fill::tile_link)
                .flatten()
                .map_or(0, |link| link.next as u64);
            (id, flags, next)
        }
        fn update_order(&mut self) -> Vec<u32> {
            crate::app::active_ffi::active_list(0)
        }
        fn tick(&mut self) -> u32 {
            crate::units::rec::current_tick().number
        }
        fn stop(&mut self) {
            std::process::exit(3)
        }
        fn store_check(&mut self, objects: &[EeUnitRecord]) -> EeUnitStoreCheck {
            store_check(objects)
        }
        fn store_unlisted(&mut self) -> Vec<u64> {
            store_unlisted()
        }
        fn store_check_unlisted(&mut self, objects: &[EeUnitRecord], check: &mut EeUnitStoreCheck) -> u32 {
            store_check_unlisted(objects, check)
        }
        fn store_check_on_map(&mut self, ids: &[u32], objects: &[u64]) -> u32 {
            store_check_on_map(ids, objects)
        }
        fn store_checksum_flags(&mut self) -> (u64, u64) {
            store_checksums()
        }
        fn player_check(&mut self, objects: &[u64], ids: &[u32], enemies: &[u32]) -> u32 {
            check_players(objects, ids, enemies)
        }
        fn order_check(&mut self, ids: &[u32]) -> (u32, Option<u32>) {
            order_check(ids)
        }
        fn order_count(&mut self) -> u32 {
            ee_units_order_count()
        }
        fn record(&mut self, r: &Record) {
            r.commit();
        }
    }

    /// TEST ONLY: `EEUnitStoreCheck(where)`.
    pub fn ee_units_us_check(at: u64) -> u64 {
        check(&mut Game, at)
    }
}

#[cfg(test)]
#[path = "us_check_tests.rs"]
mod tests;

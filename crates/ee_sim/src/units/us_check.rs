//! Compare live player lists, the unit chain, diplomacy and update order
//! with the store. Emit USCK and stop on divergence.

use crate::app::capture_record::{flush, Record};
use crate::units::store::{EeUnitRecord, EeUnitStoreCheck};
use crate::units::us_fill::Roster;

/// "USCK", as `EE_COMBAT_TAG` builds it (the first letter in the low byte)
pub const USCK: u32 = u32::from_le_bytes(*b"USCK");

/// The base unit contributes zero, and the complex unit contributes the
/// record portions of flags 1 and 2. Neither flag visits goals or effects.
fn chain_entry(world: &crate::World, u: &crate::world::unit::Unit) -> (u32, [u32; 2], u64) {
    let flags = if u.rts.mObjectKind.mValue >= crate::units::kinds::EE_OBJECT_COMPLEX_UNIT {
        crate::units::cu_life::record_checksums(3, |q| q.get(world, u.as_handle()))
    } else {
        [0; 2]
    };
    let next = crate::units::us_fill::tile_link(world.units(), u).map_or(0, |l| l.next as u64);
    (u.rts.mUnitID, flags, next)
}

struct OrderCheck {
    first_difference: u32,
    stored_count: u32,
    new_peak: Option<u32>,
}

/// The world's objects and the store's checks.
trait UsHost {
    fn roster(&mut self, slot: usize) -> Option<Roster>;
    fn live_record(&mut self, unit: u64, list: Option<(u32, u64)>) -> (EeUnitRecord, u64);
    fn chain_first(&mut self) -> u64;
    fn chain_entry(&mut self, unit: u64) -> (u32, [u32; 2], u64);
    fn update_order(&mut self) -> Vec<u32>;
    fn tick(&mut self) -> u32;
    fn stop(&mut self);
    /// Compare the listed records and collect the next group under the same borrow.
    fn store_check(&mut self, objects: &[EeUnitRecord]) -> (EeUnitStoreCheck, Vec<u64>);
    /// `ee_units_store_check_unlisted`
    fn store_check_unlisted(&mut self, objects: &[EeUnitRecord], check: &mut EeUnitStoreCheck) -> u32;
    /// `ee_units_store_check_on_map`
    fn store_check_on_map(&mut self, ids: &[u32], objects: &[u64]) -> u32;
    /// Both store checksums in a single traversal.
    fn store_checksum_flags(&mut self) -> (u64, u64);
    /// `ee_units_player_check`
    fn player_check(&mut self, objects: &[u64], ids: &[u32], enemies: &[u32]) -> u32;
    fn order_check(&mut self, ids: &[u32]) -> OrderCheck;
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
    let (mut check, unlisted) = h.store_check(&objects);
    // the unlisted units' records (the shots, a scenario's path points) against their objects; a difference counts
    // like a field's (the compared count stays the listed units', so the USCK record is unchanged while there is none)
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
    let OrderCheck { first_difference: order_at, stored_count: rust_count, new_peak: unrecorded } =
        h.order_check(&order_ids);
    if order_at != 0 {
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
            crate::units::rec::with_world_unit(unit, super::chain_entry).unwrap_or_default()
        }
        fn update_order(&mut self) -> Vec<u32> {
            crate::app::active_ffi::active_list(crate::app::active::StepList::Update)
        }
        fn tick(&mut self) -> u32 {
            crate::units::rec::current_tick().number
        }
        fn stop(&mut self) {
            std::process::exit(3)
        }
        fn store_check(&mut self, objects: &[EeUnitRecord]) -> (EeUnitStoreCheck, Vec<u64>) {
            crate::units::store::with_store(|s| (s.check(objects), s.unlisted_objects()))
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
        fn order_check(&mut self, ids: &[u32]) -> OrderCheck {
            crate::world::game_hooks::with_world_mut(|world| {
                let first_difference = world.update_order.check(ids);
                let missing = world.update_order.ids().iter().filter(|&&id| !world.unit_store.contains(id)).count();
                OrderCheck {
                    first_difference,
                    stored_count: world.update_order.len() as u32,
                    new_peak: world.unit_diagnostics.new_peak(missing as u32),
                }
            })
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

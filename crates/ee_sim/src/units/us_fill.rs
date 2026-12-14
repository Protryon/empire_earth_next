//! Snapshot unit records against one World. Store updates and membership
//! flags share the same mutable borrow, including saved-ID synchronization.

use crate::units::kinds::{EE_OBJECT_COMPLEX_UNIT, EE_OBJECT_UNIT};
use crate::units::players::EE_UNITS_PLAYER_COUNT;
use crate::units::store::EeUnitRecord;
use crate::world::unit::Unit;

pub(super) struct Roster {
    pub player: u64,
    pub owner: u32,
    pub first: u64,
    pub enemies: [u32; EE_UNITS_PLAYER_COUNT],
}

impl Roster {
    pub(super) fn read(p: &crate::world::player::Player) -> Self {
        Self {
            player: p.as_handle(),
            owner: p.rts.mPlayerID,
            first: p.objects.mFirstUnit.raw() as u64,
            enemies: p.saved.mEnemies,
        }
    }
}

/// The previous link distinguishes a member of the map chain from a detached node.
pub(super) fn tile_link(units: &crate::world::unit::Units, u: &Unit) -> Option<crate::world::unit::RtsUnitLink> {
    let node = crate::ids::TileNodeHandle::opt_u64(u.rts.mTileNode);
    units.get(crate::ids::UnitId::from_raw(node)?)?.tile_node
}

struct Snapshot {
    record: EeUnitRecord,
    next: u64,
}

impl Snapshot {
    /// A listed unit uses its list's owner, even when its own player differs.
    /// Unlisted objects below EEUnit have no owner.
    fn empty(object: u64, list: Option<(u32, u64)>) -> Self {
        let mut record = EeUnitRecord { object, category: -1, unit_type: -1, goal_kind: -1, ..Default::default() };
        if let Some((owner, player)) = list {
            record.owner = owner;
            record.player = player;
        }
        Self { record, next: 0 }
    }
    fn read(world: &crate::World, u: &Unit, list: Option<(u32, u64)>) -> Self {
        let mut record = Self::empty(u.as_handle(), list).record;
        record.id = u.rts.mUnitID;
        record.object_kind = u.rts.mObjectKind.mValue;
        record.on_map = u8::from(tile_link(world.units(), u).is_some_and(|l| l.prev != 0));
        // These are the existing read-only store mirrors of pinned arena records.
        record.rts_fields = std::ptr::addr_of!(u.rts) as u64;
        if record.object_kind >= EE_OBJECT_UNIT {
            if list.is_none() {
                record.player = u.rts.mPlayer.map_or(0, |id| world.player_handle(id));
                record.owner = world.player_by_handle(record.player).map_or(0, |p| p.rts.mPlayerID);
            }
            record.unit_fields = std::ptr::addr_of!(u.unit) as u64;
        }
        if record.object_kind == EE_OBJECT_COMPLEX_UNIT {
            record.location = std::array::from_fn(|i| u.physical_model.location.m[i][3].to_bits());
            record.complex_fields = std::ptr::addr_of!(u.complex) as u64;
        }
        crate::units::store::refresh_in(world, &mut record);
        Self { record, next: world.units().handle_of_opt(u.rts.mNext) }
    }

    fn from_handle(world: &crate::World, object: u64, list: Option<(u32, u64)>) -> Self {
        match world.units().get_by_handle(object) {
            Some(u) => Self::read(world, u, list),
            None => Self::empty(object, list),
        }
    }
}

/// Publish the record before marking its source as stored. A listed unit
/// may also have the none ID, but an unlisted unit must have it.
fn insert(world: &mut crate::World, object: u64, list: Option<(u32, u64)>) {
    if list.is_none()
        && !world
            .units()
            .get_by_handle(object)
            .is_some_and(|u| !u.rts.mInUnitStore && u.rts.mUnitID == crate::units::store::EE_UNIT_ID_UNLISTED)
    {
        return;
    }
    let record = Snapshot::from_handle(world, object, list).record;
    world.with_unit_store_ctx(|store, _| {
        if list.is_some() {
            store.insert(record);
        } else {
            store.insert_unlisted(record);
        }
    });
    if let Some(u) = world.units_mut().get_by_handle_mut(object) {
        u.rts.mInUnitStore = true;
    }
}

#[cfg(not(test))]
pub mod game {
    use super::*;
    use crate::units::store::with_store;

    pub(crate) fn checked_record(unit: u64, list: Option<(u32, u64)>) -> (EeUnitRecord, u64) {
        let data = crate::units::rec::with_world_unit(unit, |w, u| Snapshot::read(w, u, list))
            .unwrap_or_else(|| Snapshot::empty(unit, list));
        (data.record, data.next)
    }
    fn insert_object(unit: u64, list: Option<(u32, u64)>) {
        crate::world::game_hooks::with_world_mut(|w| insert(w, unit, list));
    }
    pub fn ee_units_store_insert_object(unit: u64, owner: u32, player: u64) {
        insert_object(unit, Some((owner, player)));
    }
    pub fn ee_units_store_insert_unlisted_object(unit: u64) {
        if unit != 0 {
            insert_object(unit, None);
        }
    }
    pub fn ee_units_store_remove_object(unit: u64) {
        with_store(|s| s.remove_stored_unit(unit));
    }
    pub fn ee_units_store_linked(unit: u64) {
        with_store(|s| s.sync_map_link(unit));
    }
    pub fn ee_units_store_clear_player_object(player: u64) {
        crate::units::ffi::ee_units_store_clear_player(player);
        crate::units::players::drop_player(player);
    }
    pub fn ee_units_order_reset_world() {
        crate::units::ffi::order_reset(&crate::app::active_ffi::active_list(crate::app::active::StepList::Update));
    }
    pub fn ee_units_store_player_table(player: u64) {
        let table = crate::units::player::with_player(player, Roster::read);
        let (id, enemies) = table.map_or((0, [0; EE_UNITS_PLAYER_COUNT]), |r| (r.owner, r.enemies));
        crate::units::players::set_player_diplomacy(player, id, &enemies);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::player::Player;

    #[test]
    fn a_complex_units_record_has_its_stats_location_and_three_subobjects() {
        let mut w = crate::World::new();
        let (id, object) = w.units_mut().insert(Box::new(Unit::new(true)), false);
        let u = w.units_mut().get_mut(id).unwrap();
        u.rts.mUnitID = 42;
        u.rts.mObjectKind.mValue = EE_OBJECT_COMPLEX_UNIT;
        u.rts.mTileNode = crate::ids::TileNodeHandle::from_u64(id.to_raw());
        u.tile_node = Some(crate::world::unit::RtsUnitLink { prev: 10, next: 30 });
        u.unit.mStats = crate::ids::StatsHandle::from_raw(0x700);
        for i in 0..3 {
            u.physical_model.location.m[i][3] = f32::from_bits(0x4000_0000 + i as u32);
        }
        let u = w.units().get(id).unwrap();
        let data = Snapshot::read(&w, u, Some((1, 0x80)));
        let rec = data.record;
        assert_eq!((rec.id, rec.owner, rec.object, rec.player, rec.on_map, rec.stats), (42, 1, object, 0x80, 1, 0x700));
        assert_eq!(rec.location, [0x4000_0000, 0x4000_0001, 0x4000_0002]);
        assert_eq!(
            [rec.rts_fields, rec.unit_fields, rec.complex_fields],
            [std::ptr::addr_of!(u.rts) as u64, std::ptr::addr_of!(u.unit) as u64, std::ptr::addr_of!(u.complex) as u64]
        );
        assert_eq!(data.next, 0);
        assert_eq!(rec.on_map, 1);
        assert_eq!(tile_link(w.units(), u).unwrap().next, 30);
    }

    #[test]
    fn a_plain_objects_record_has_no_stats_location_or_unit_subobjects() {
        let w = crate::World::new();
        let mut unit = Unit::new(false);
        unit.rts.mObjectKind.mValue = 0;
        unit.unit.mStats = crate::ids::StatsHandle::from_raw(0x700);
        unit.physical_model.location.m[0][3] = 10.;
        let snap = Snapshot::read(&w, &unit, None);
        assert_eq!((snap.record.stats, snap.record.location), (0, [0; 3]));
        assert_eq!(
            [snap.record.rts_fields, snap.record.unit_fields, snap.record.complex_fields],
            [std::ptr::addr_of!(unit.rts) as u64, 0, 0]
        );
    }

    #[test]
    fn the_order_and_the_player_table() {
        let mut w = crate::World::new();
        crate::app::active_ffi::active_set_list_in(&mut w, crate::app::active::StepList::Update, &[10, 11, 12]);
        assert_eq!(crate::app::active_ffi::active_list_in(&w, crate::app::active::StepList::Update), [10, 11, 12]);
        let mut p = Player::new();
        p.rts.mPlayerID = 2;
        p.saved.mEnemies[3] = 1;
        let table = Roster::read(&p);
        assert_eq!((table.player, table.owner, table.enemies[3], table.enemies[0]), (p.as_handle(), 2, 1, 0));
        assert_eq!(table.first, 0);
    }

    #[test]
    fn insert_and_remove_sync_saved_identity_membership_and_link_state() {
        let mut w = crate::World::new();
        let (id, unit) = w.units_mut().insert(Box::new(Unit::new(false)), false);
        let u = w.units_mut().get_mut(id).unwrap();
        u.rts.mObjectKind.mValue = EE_OBJECT_UNIT;
        u.rts.mUnitID = 42;
        u.unit.mHitPoints = 71;
        u.rts.mTileNode = crate::ids::TileNodeHandle::from_u64(id.to_raw());
        u.tile_node = Some(crate::world::unit::RtsUnitLink { prev: 0, next: 0 });
        let saved = crate::ids::SavedUnitId::new(42);
        w.with_unit_store_ctx(|s, _| {
            s.remove_stored_unit(unit);
            s.sync_map_link(unit);
            assert!(s.is_empty());
        });
        insert(&mut w, unit, Some((3, 0x80)));
        assert!(w.units().get(id).unwrap().rts.mInUnitStore);
        assert_eq!(w.units().id_by_saved(saved), Some(id));
        w.with_unit_store_ctx(|s, _| {
            let record = s.get(42).unwrap();
            assert_eq!(
                (record.object, record.owner, record.player, record.hit_points, record.on_map),
                (unit, 3, 0x80, 71, 0)
            );
        });
        w.units_mut().get_mut(id).unwrap().tile_node.as_mut().unwrap().prev = 1;
        w.with_unit_store_ctx(|s, _| {
            s.sync_map_link(unit);
            assert_eq!(s.get(42).unwrap().on_map, 1);
            s.remove_stored_unit(unit);
            assert!(s.is_empty());
        });
        assert!(!w.units().get(id).unwrap().rts.mInUnitStore);
        assert_eq!(w.units().id_by_saved(saved), None);
    }
    #[test]
    fn an_unlisted_unit_needs_the_none_id_and_no_store_and_takes_its_owner() {
        let mut w = crate::World::new();
        let player = crate::ids::PlayerId::new(1).unwrap();
        let mut p = Box::new(Player::new());
        p.rts.mPlayerID = 2;
        let handle = p.as_handle();
        w.set_player(player, p);
        let (id, unit) = w.units_mut().insert(Box::new(Unit::new(false)), false);
        let u = w.units_mut().get_mut(id).unwrap();
        u.rts.mObjectKind.mValue = EE_OBJECT_UNIT;
        u.rts.mPlayer = Some(player);
        u.rts.mUnitID = 42;
        insert(&mut w, unit, None);
        insert(&mut w, 0, None);
        let u = w.units_mut().get_mut(id).unwrap();
        u.rts.mUnitID = u32::MAX;
        u.rts.mInUnitStore = true;
        insert(&mut w, unit, None);
        w.with_unit_store_ctx(|s, _| assert!(s.unlisted_objects().is_empty()));
        w.units_mut().get_mut(id).unwrap().rts.mInUnitStore = false;
        insert(&mut w, unit, None);
        w.with_unit_store_ctx(|s, _| {
            assert_eq!(s.unlisted_objects(), [unit]);
            let record = s.by_object(unit).unwrap();
            assert_eq!((record.owner, record.player), (2, handle));
        });
        let listed = Snapshot::from_handle(&w, unit, Some((5, 0x80)));
        assert_eq!((listed.record.owner, listed.record.player), (5, 0x80));
    }
}

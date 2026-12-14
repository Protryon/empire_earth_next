//! Snapshot the unit's live fields together, then refresh the store mirrors
//! after releasing the World borrow. Refresh resolves related objects itself.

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
pub(super) fn tile_link(world: &crate::World, u: &Unit) -> Option<crate::world::unit::RtsUnitLink> {
    let node = crate::ids::TileNodeHandle::opt_u64(u.rts.mTileNode);
    world.units().get(crate::ids::UnitId::from_raw(node)?)?.tile_node
}

struct Snapshot {
    record: EeUnitRecord,
    fields: [u64; 3],
    stored: bool,
    next: u64,
}

impl Snapshot {
    /// A listed unit uses its list's owner, even when its own player differs.
    /// Unlisted objects below EEUnit have no owner.
    fn empty(object: u64, list: Option<(u32, u64)>) -> Self {
        let mut record = EeUnitRecord { object, ..Default::default() };
        if let Some((owner, player)) = list {
            record.owner = owner;
            record.player = player;
        }
        Self { record, fields: [0; 3], stored: false, next: 0 }
    }
    fn read(world: &crate::World, u: &Unit, list: Option<(u32, u64)>) -> Self {
        let mut record = Self::empty(u.as_handle(), list).record;
        record.id = u.rts.mUnitID;
        record.object_kind = u.rts.mObjectKind.mValue;
        record.on_map = u8::from(tile_link(world, u).is_some_and(|l| l.prev != 0));
        // These are the existing read-only store mirrors of pinned arena records.
        let mut fields = [std::ptr::addr_of!(u.rts) as u64, 0, 0];
        if record.object_kind >= EE_OBJECT_UNIT {
            if list.is_none() {
                record.player = u.rts.mPlayer.map_or(0, |id| world.player_handle(id));
                record.owner = world.player_by_handle(record.player).map_or(0, |p| p.rts.mPlayerID);
            }
            record.stats = crate::ids::StatsHandle::opt_raw(u.unit.mStats) as u64;
            fields[1] = std::ptr::addr_of!(u.unit) as u64;
        }
        if record.object_kind == EE_OBJECT_COMPLEX_UNIT {
            record.location = std::array::from_fn(|i| u.physical_model.location.m[i][3].to_bits());
            fields[2] = std::ptr::addr_of!(u.complex) as u64;
        }
        Self { record, fields, stored: u.rts.mInUnitStore, next: world.units().handle_of_opt(u.rts.mNext) }
    }

    fn refresh(mut self, sink: &mut impl StoreSink) -> EeUnitRecord {
        sink.set_fields(&mut self.record, self.fields);
        self.record
    }

    fn insert(self, sink: &mut impl StoreSink, unlisted: bool) {
        if unlisted && (self.record.object == 0 || self.stored || self.record.id != u32::MAX) {
            return;
        }
        let record = self.refresh(sink);
        if unlisted {
            sink.insert_unlisted(&record);
        } else {
            sink.insert(&record);
        }
        sink.mark_stored(record.object, true);
    }
}

#[derive(Default)]
struct Membership {
    id: u32,
    stored: bool,
    on_map: bool,
}

impl Membership {
    fn read(world: &crate::World, u: &Unit) -> Self {
        Self { id: u.rts.mUnitID, stored: u.rts.mInUnitStore, on_map: tile_link(world, u).is_some_and(|l| l.prev != 0) }
    }
    fn remove(&self, sink: &mut impl StoreSink, object: u64) {
        if self.stored {
            sink.remove(self.id, object);
            sink.mark_stored(object, false);
        }
    }
    fn linked(&self, sink: &mut impl StoreSink, object: u64) {
        if self.stored {
            sink.set_on_map(self.id, object, self.on_map);
        }
    }
}

trait StoreSink {
    fn mark_stored(&mut self, object: u64, stored: bool);
    fn set_fields(&mut self, record: &mut EeUnitRecord, fields: [u64; 3]);
    fn insert(&mut self, record: &EeUnitRecord);
    fn insert_unlisted(&mut self, record: &EeUnitRecord);
    fn remove(&mut self, id: u32, object: u64);
    fn set_on_map(&mut self, id: u32, object: u64, on_map: bool);
}

#[cfg(not(test))]
pub mod game {
    use super::*;

    fn snapshot(unit: u64, list: Option<(u32, u64)>) -> Snapshot {
        crate::units::rec::with_world_unit(unit, |w, u| Snapshot::read(w, u, list))
            .unwrap_or_else(|| Snapshot::empty(unit, list))
    }

    pub(crate) fn checked_record(unit: u64, list: Option<(u32, u64)>) -> (EeUnitRecord, u64) {
        let snapshot = snapshot(unit, list);
        let next = snapshot.next;
        (snapshot.refresh(&mut Store), next)
    }

    struct Store;

    impl StoreSink for Store {
        fn mark_stored(&mut self, object: u64, stored: bool) {
            crate::units::rec::with_unit_mut(object, |u| u.rts.mInUnitStore = stored);
        }
        fn set_fields(&mut self, record: &mut EeUnitRecord, f: [u64; 3]) {
            crate::units::ffi::store_set_fields(record, f[0], f[1], f[2]);
        }
        fn insert(&mut self, record: &EeUnitRecord) {
            crate::units::ffi::store_insert(*record);
        }
        fn insert_unlisted(&mut self, record: &EeUnitRecord) {
            crate::units::ffi::store_insert_unlisted(*record);
        }
        fn remove(&mut self, id: u32, object: u64) {
            crate::units::ffi::ee_units_store_remove(id, object);
        }

        fn set_on_map(&mut self, id: u32, object: u64, on_map: bool) {
            crate::units::ffi::ee_units_store_set(
                id,
                object,
                crate::units::store::EE_UNIT_FIELD_ON_MAP,
                i64::from(on_map),
            );
        }
    }

    pub fn ee_units_store_insert_object(unit: u64, owner: u32, player: u64) {
        snapshot(unit, Some((owner, player))).insert(&mut Store, false);
    }
    pub fn ee_units_store_insert_unlisted_object(unit: u64) {
        if unit != 0 {
            snapshot(unit, None).insert(&mut Store, true);
        }
    }
    fn membership(unit: u64) -> Membership {
        crate::units::rec::with_world_unit(unit, Membership::read).unwrap_or_default()
    }
    pub fn ee_units_store_remove_object(unit: u64) {
        membership(unit).remove(&mut Store, unit);
    }
    pub fn ee_units_store_linked(unit: u64) {
        membership(unit).linked(&mut Store, unit);
    }
    pub fn ee_units_store_clear_player_object(player: u64) {
        crate::units::ffi::ee_units_store_clear_player(player);
        crate::units::players::drop_player(player);
    }
    pub fn ee_units_order_reset_world() {
        crate::units::ffi::order_reset(&crate::app::active_ffi::active_list(0));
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
            data.fields,
            [std::ptr::addr_of!(u.rts) as u64, std::ptr::addr_of!(u.unit) as u64, std::ptr::addr_of!(u.complex) as u64]
        );
        assert_eq!(data.next, 0);
        assert!(Membership::read(&w, u).on_map);
        assert_eq!(tile_link(&w, u).unwrap().next, 30);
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
        assert_eq!(snap.fields, [std::ptr::addr_of!(unit.rts) as u64, 0, 0]);
    }

    #[test]
    fn the_order_and_the_player_table() {
        let mut w = crate::World::new();
        crate::app::active_ffi::active_set_list_in(&mut w, 0, &[10, 11, 12]);
        assert_eq!(crate::app::active_ffi::active_list_in(&w, 0), [10, 11, 12]);
        let mut p = Player::new();
        p.rts.mPlayerID = 2;
        p.saved.mEnemies[3] = 1;
        let table = Roster::read(&p);
        assert_eq!((table.player, table.owner, table.enemies[3], table.enemies[0]), (p.as_handle(), 2, 1, 0));
        assert_eq!(table.first, 0);
    }

    #[derive(Default)]
    struct Sink(Vec<String>);
    impl StoreSink for Sink {
        fn mark_stored(&mut self, object: u64, stored: bool) {
            self.0.push(format!("mark {object:x} {stored}"));
        }
        fn set_fields(&mut self, record: &mut EeUnitRecord, f: [u64; 3]) {
            self.0.push(format!("fields {:x} {:x} {:x}", f[0], f[1], f[2]));
            record.category = 7;
        }
        fn insert(&mut self, r: &EeUnitRecord) {
            self.0.push(format!("insert {} {} {:x} {}", r.id, r.owner, r.player, r.category));
        }
        fn insert_unlisted(&mut self, r: &EeUnitRecord) {
            self.0.push(format!("unlisted {} {} {:x}", r.id, r.owner, r.player));
        }
        fn remove(&mut self, id: u32, object: u64) {
            self.0.push(format!("remove {id} {object:x}"));
        }
        fn set_on_map(&mut self, id: u32, object: u64, on_map: bool) {
            self.0.push(format!("map {id} {object:x} {on_map}"));
        }
    }

    #[test]
    fn insert_fills_the_record_then_marks_the_unit_stored() {
        let mut sink = Sink::default();
        let mut snap = Snapshot::empty(0x5000, Some((3, 0x80)));
        snap.record.id = 42;
        snap.fields[0] = 0x900;
        snap.insert(&mut sink, false);
        assert_eq!(sink.0, ["fields 900 0 0", "insert 42 3 80 7", "mark 5000 true"]);
    }
    #[test]
    fn remove_and_linked_act_only_on_a_stored_unit() {
        let mut sink = Sink::default();
        let mut m = Membership { id: 42, stored: false, on_map: true };
        m.remove(&mut sink, 0x5000);
        m.linked(&mut sink, 0x5000);
        assert!(sink.0.is_empty());
        m.stored = true;
        m.linked(&mut sink, 0x5000);
        m.remove(&mut sink, 0x5000);
        assert_eq!(sink.0, ["map 42 5000 true", "remove 42 5000", "mark 5000 false"]);
    }
    #[test]
    fn an_unlisted_unit_needs_the_none_id_and_no_store_and_takes_its_owner() {
        let mut w = crate::World::new();
        let id = crate::ids::PlayerId::new(1).unwrap();
        let mut p = Box::new(Player::new());
        p.rts.mPlayerID = 2;
        let handle = p.as_handle();
        w.set_player(id, p);
        let mut u = Unit::new(false);
        u.rts.mObjectKind.mValue = EE_OBJECT_UNIT;
        u.rts.mPlayer = Some(id);
        let mut sink = Sink::default();
        u.rts.mUnitID = 42;
        Snapshot::read(&w, &u, None).insert(&mut sink, true);
        Snapshot::empty(0, None).insert(&mut sink, true);
        u.rts.mUnitID = u32::MAX;
        u.rts.mInUnitStore = true;
        Snapshot::read(&w, &u, None).insert(&mut sink, true);
        assert!(sink.0.is_empty());
        u.rts.mInUnitStore = false;
        Snapshot::read(&w, &u, None).insert(&mut sink, true);
        assert_eq!(sink.0[1], format!("unlisted {} 2 {handle:x}", u32::MAX));
        assert_eq!(sink.0[2], format!("mark {:x} true", u.as_handle()));
        let listed = Snapshot::read(&w, &u, Some((5, 0x80)));
        assert_eq!((listed.record.owner, listed.record.player), (5, 0x80));
    }
}

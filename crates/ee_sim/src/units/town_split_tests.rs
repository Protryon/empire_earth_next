use super::*;
use std::collections::HashMap;

/// A player (0x100) whose towns are objects with fields; the calls made.
#[derive(Default)]
struct World {
    context_player: u64,
    towns: Vec<u64>,
    fields: HashMap<u64, EeTownFields>,
    registered: Vec<u64>,
    deleted: Vec<u64>,
    next: u64,
    readable: bool,
}

struct NoFile;

impl SaveIo for NoFile {
    fn transfer(&mut self, field: Primitive<'_>) -> i32 {
        match field {
            Primitive::ReadI32(_) => 7,
            _ => panic!("unexpected town field"),
        }
    }
}
impl FilePrims for NoFile {
    fn read_u32(&mut self, _: &mut u32) -> i32 {
        7
    }
    fn read_i32(&mut self, _: &mut i32) -> i32 {
        7
    }
    fn read_f32(&mut self, _: &mut f32) -> i32 {
        7
    }
    fn read_bool(&mut self, _: &mut u8) -> i32 {
        7
    }
    fn read_u16(&mut self, _: &mut u16) -> i32 {
        7
    }
    fn read_bytes(&mut self, data: &mut [u8], read: &mut u32) -> i32 {
        *read = data.len() as u32;
        0
    }
    fn write_u32(&mut self, _: u32) -> i32 {
        0
    }
    fn write_i32(&mut self, _: i32) -> i32 {
        0
    }
    fn write_f32(&mut self, _: f32) -> i32 {
        0
    }
    fn write_bool(&mut self, _: bool) -> i32 {
        0
    }
    fn write_u16(&mut self, _: u16) -> i32 {
        0
    }
    fn write_bytes(&mut self, _: &[u8], _: &mut u32) -> i32 {
        0
    }
}

impl TownSplitHost for &mut World {
    fn town(&mut self, op: i32, _: u32, _: u32, io: &mut EeUnitsTownIo) -> i32 {
        match op {
            EE_UNITS_TOWN_X_CONTEXT_PLAYER => io.prim.i = self.context_player as i64,
            EE_UNITS_TOWN_PLAYERS => io.prim.i = 2,
            EE_UNITS_TOWN_X_WORLD_PLAYER => io.prim.i = 0x100,
            _ => {}
        }
        0
    }
    fn fields(&self, town: u64) -> EeTownFields {
        self.fields[&town]
    }
    fn edit_fields(&mut self, town: u64, edit: impl FnOnce(&mut EeTownFields)) {
        edit(self.fields.get_mut(&town).unwrap());
    }
    fn hull_count(&self, _: u64) -> u32 {
        1
    }
    fn hull_point(&self, _: u64, _: usize) -> (i32, i32) {
        (5, 6)
    }
    fn create(&mut self, player: u64, id: i32) -> u64 {
        assert_eq!(player, 0x100);
        self.next += 1;
        let town = self.next;
        self.fields.insert(town, EeTownFields { mTownID: id, ..Default::default() });
        town
    }
    fn restore_area(&mut self, _: u64, _: &[u8]) -> bool {
        self.readable
    }
    fn delete(&mut self, town: u64) {
        self.deleted.push(town);
        self.fields.remove(&town);
    }
    fn register_area(&mut self, town: u64) {
        self.registered.push(town);
    }
    fn file(&mut self) -> impl FilePrims + SaveIo {
        NoFile
    }
    fn towns(&mut self, p: u64, op: ListOp) -> u64 {
        assert_eq!(p, 0x100);
        crate::units::player_lists::apply_vec(&mut self.towns, crate::units::player_lists::EE_UNITS_LISTS_TOWNS, op)
    }
}

#[test]
fn a_town_is_read_by_slot_of_the_world_player() {
    let mut w = World { towns: vec![0x10, 0], ..Default::default() };
    w.fields.insert(0x10, EeTownFields { mTownID: 42, mNumWonders: 9, mNearWater: true, ..Default::default() });
    let mut s = TownSplit::new(&mut w);
    let mut io = EeUnitsTownIo::default();
    assert_eq!(s.call(EE_UNITS_TOWN_SLOTS, 1, 0, &mut io), 2);
    assert_eq!(s.call(EE_UNITS_TOWN_GET, 1, 0, &mut io), 1);
    assert_eq!((io.id, io.counters[3], io.near_water), (42, 9, 1));
    assert_eq!(s.call(EE_UNITS_TOWN_GET, 1, 1, &mut io), 0, "an empty slot");
    assert_eq!(s.call(EE_UNITS_TOWN_GET, 1, 2, &mut io), 0, "past the slots");
    s.call(EE_UNITS_TOWN_HULL_POINT, 1, 0, &mut io);
    assert_eq!((io.x, io.y), (5, 6));
    // past the world's players: none
    assert_eq!(s.call(EE_UNITS_TOWN_SLOTS, 2, 0, &mut io), 0);
}

#[test]
fn repairing_a_saved_slot_replaces_counters_but_keeps_its_continent() {
    let mut w = World { context_player: 0x100, towns: vec![1], ..Default::default() };
    w.fields.insert(1, EeTownFields { mContinent: 7, ..Default::default() });
    let mut s = TownSplit::new(&mut w);
    let counters = [-1, 12, 13, 14, 15, 16, 17, 18];
    let mut saved =
        EeUnitsTownIo { id: 22, counters, near_map_edge: 1, near_water: 1, continent: 9, ..Default::default() };
    s.call(EE_UNITS_TOWN_SET_SAVED, 0, 0, &mut saved);
    let mut actual = EeUnitsTownIo::default();
    assert_eq!(s.call(EE_UNITS_TOWN_GET, 0, 0, &mut actual), 1);
    assert_eq!(actual.counters, counters);
    assert_eq!((actual.id, actual.continent, actual.near_map_edge, actual.near_water), (22, 7, 1, 1));
}

#[test]
fn made_towns_are_committed_in_order_or_discarded() {
    let mut w = World { context_player: 0x100, readable: true, ..Default::default() };
    let mut s = TownSplit::new(&mut w);
    let mut io = EeUnitsTownIo { id: 7, continent: 0x1_0003, ..Default::default() };
    io.counters[0] = 11;
    assert_eq!(s.call(EE_UNITS_TOWN_MAKE, 0, 0, &mut io), 1);
    assert_eq!(s.call(EE_UNITS_TOWN_MAKE, 0, 0, &mut io), 1);
    s.call(EE_UNITS_TOWN_MAKE_COMMIT, 0, 0, &mut io);
    assert!(s.made.is_empty());
    assert_eq!(s.h.towns, vec![1, 2]);
    assert_eq!(s.h.registered, [1, 2]);
    assert_eq!(s.h.fields[&1].mContinent, 3);
    assert_eq!(s.h.fields[&2].mValue, 11);
    s.h.readable = false;
    assert_eq!(s.call(EE_UNITS_TOWN_MAKE, 0, 0, &mut io), 0);
    assert_eq!(s.h.deleted, [3]);
}

#[test]
fn the_order_is_the_slots_and_the_primitives_are_the_file() {
    let mut w = World { context_player: 0x100, towns: vec![0x10, 0x20, 0x30], ..Default::default() };
    let mut s = TownSplit::new(&mut w);
    let mut io = EeUnitsTownIo { slots: vec![2, 0], ..Default::default() };
    s.call(EE_UNITS_TOWN_REORDER, 0, 0, &mut io);
    assert_eq!(s.h.towns, vec![0x30, 0x10]);
    assert_eq!(s.read_long(&mut 0), 7);
    let mut io = EeUnitsTownIo { bytes: vec![0u8; 4], ..Default::default() };
    assert_eq!(s.call(EE_UNITS_TOWN_READ_BYTES, 0, 0, &mut io), 0);
    assert_eq!(io.prim.i, 4);
}

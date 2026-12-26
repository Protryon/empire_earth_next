use super::*;
use crate::ids::PlayerHandle;
use std::collections::HashMap;

fn player(number: u8) -> PlayerId {
    PlayerId::new(number).unwrap()
}

/// A player (0x100) whose towns are objects with fields; the calls made.
#[derive(Default)]
struct World {
    context_player: Option<PlayerHandle>,
    towns: Vec<Option<TownHandle>>,
    fields: HashMap<TownHandle, EeTownFields>,
    registered: Vec<TownHandle>,
    deleted: Vec<TownHandle>,
    next: u64,
    readable: bool,
}

struct NoFile;

impl SaveIo for NoFile {
    fn transfer(&mut self, field: Primitive<'_>) -> ee_base::fs::Result<()> {
        match field {
            Primitive::ReadI32(_) => ee_base::fs::Error::check(7),
            _ => panic!("unexpected town field"),
        }
    }
}
impl FilePrims for NoFile {
    fn read_bytes(&mut self, data: &mut [u8]) -> ee_base::fs::Result<usize> {
        Ok(data.len())
    }
    fn write_bytes(&mut self, _: &[u8]) -> ee_base::fs::Result<usize> {
        Ok(0)
    }
}

impl TownSplitHost for &mut World {
    fn player(&self, index: PlayerId) -> Option<PlayerHandle> {
        self.context_player.or((index.index() < 2).then_some(PlayerHandle::fixture(0x100)))
    }
    fn players(&self) -> u32 {
        2
    }
    fn counter(&self) -> i32 {
        0
    }
    fn area(&self, _: TownHandle) -> Vec<u8> {
        Vec::new()
    }
    fn debug(&mut self, _: &str) {}
    fn snapshot(&self, owner: PlayerHandle, index: usize) -> SavedTown {
        assert_eq!(owner.raw(), 0x100);
        saved_town(&self.fields[&self.towns[index].unwrap()], vec![(5, 6)])
    }
    fn edit_fields(&mut self, town: TownHandle, edit: impl FnOnce(&mut EeTownFields)) {
        edit(self.fields.get_mut(&town).unwrap());
    }
    fn create(&mut self, player: PlayerHandle, id: i32) -> TownHandle {
        assert_eq!(player.raw(), 0x100);
        self.next += 1;
        let town = TownHandle::from_u64(self.next).unwrap();
        self.fields.insert(town, EeTownFields { town_id: id, ..Default::default() });
        town
    }
    fn restore_area(&mut self, _: TownHandle, _: &[u8]) -> bool {
        self.readable
    }
    fn delete(&mut self, town: TownHandle) {
        self.deleted.push(town);
        self.fields.remove(&town);
    }
    fn register_area(&mut self, town: TownHandle) {
        self.registered.push(town);
    }
    fn file(&mut self) -> impl FilePrims + SaveIo {
        NoFile
    }
    fn read_towns<R>(&self, p: PlayerHandle, read: impl FnOnce(&[Option<TownHandle>]) -> R) -> R {
        assert_eq!(p.raw(), 0x100);
        read(&self.towns)
    }
    fn edit_towns(&mut self, p: PlayerHandle, edit: impl FnOnce(&mut Vec<Option<TownHandle>>)) {
        assert_eq!(p.raw(), 0x100);
        edit(&mut self.towns)
    }
}

fn town(handle: u64) -> TownHandle {
    TownHandle::from_u64(handle).unwrap()
}
fn town_slots<const N: usize>(towns: [u64; N]) -> Vec<Option<TownHandle>> {
    towns.map(TownHandle::from_u64).to_vec()
}

#[test]
fn a_town_is_read_by_slot_of_the_world_player() {
    let mut w = World { towns: town_slots([0x10, 0]), ..Default::default() };
    w.fields.insert(town(0x10), EeTownFields { town_id: 42, num_wonders: 9, near_water: true, ..Default::default() });
    let mut s = TownSplit::new(&mut w);
    assert_eq!(s.occupied(player(1)), [0]);
    let row = s.snapshot(player(1), 0);
    assert_eq!((row.id, row.counters[3], row.near_water), (42, 9, true));
    assert_eq!(row.hull, [(5, 6)]);
    assert_eq!(s.handle(player(1), 1), None);
    assert_eq!(s.handle(player(1), 2), None);
    assert!(s.occupied(player(2)).is_empty());
}

#[test]
fn repairing_a_saved_slot_replaces_counters_but_keeps_its_continent() {
    let mut w =
        World { context_player: Some(PlayerHandle::fixture(0x100)), towns: town_slots([1]), ..Default::default() };
    w.fields.insert(town(1), EeTownFields { continent: 7, ..Default::default() });
    let mut s = TownSplit::new(&mut w);
    let counters = [-1, 12, 13, 14, 15, 16, 17, 18];
    let saved =
        SavedTown { id: 22, counters, near_map_edge: true, near_water: true, continent: 9, ..Default::default() };
    s.restore(PlayerId::GAIA, 0, &saved);
    let actual = s.snapshot(PlayerId::GAIA, 0);
    assert_eq!(actual.counters, counters);
    assert_eq!((actual.id, actual.continent, actual.near_map_edge, actual.near_water), (22, 7, true, true));
}

#[test]
fn made_towns_are_committed_in_order_or_discarded() {
    let mut w = World { context_player: Some(PlayerHandle::fixture(0x100)), readable: true, ..Default::default() };
    let mut s = TownSplit::new(&mut w);
    let mut io = SavedTown { id: 7, continent: 0x1_0003, ..Default::default() };
    io.counters[0] = 11;
    assert!(s.stage(PlayerId::GAIA, &io));
    assert!(s.stage(PlayerId::GAIA, &io));
    s.commit(PlayerId::GAIA);
    assert!(s.made.is_empty());
    assert_eq!(s.h.towns, town_slots([1, 2]));
    assert_eq!(s.h.registered, [1, 2].map(town));
    assert_eq!(s.h.fields[&town(1)].continent, 3);
    assert_eq!(s.h.fields[&town(2)].value, 11);
    s.h.readable = false;
    assert!(!s.stage(PlayerId::GAIA, &io));
    assert_eq!(s.h.deleted, [3].map(town));
}

#[test]
fn the_order_is_the_slots_and_the_primitives_are_the_file() {
    let mut w = World {
        context_player: Some(PlayerHandle::fixture(0x100)),
        towns: town_slots([0x10, 0x20, 0x30]),
        ..Default::default()
    };
    let mut s = TownSplit::new(&mut w);
    s.reorder(PlayerId::GAIA, &[2, 0]);
    assert_eq!(s.h.towns, town_slots([0x30, 0x10]));
    assert_eq!(s.read_long(&mut 0), Err(ee_base::fs::Error::NoMoreFiles));
    assert_eq!(s.read_bytes(&mut [0; 4]), Ok(4));
}

#[test]
fn saved_slot_reads_the_matching_fields_and_hull() {
    let mut world = crate::World::new();
    let mut owner = Box::new(crate::world::Player::new());
    let owner_handle = world.name_player(&mut owner);
    let town = world.towns_mut().alloc_town(owner_handle).1;
    let record = world.towns_mut().get_mut(town).unwrap();
    record.town.town_id = 31;
    record.area.area.hull.push(crate::astar::continent_grid::TilePoint::new(5, -11));
    owner.lists = Some(Box::default());
    owner.lists.as_mut().unwrap().towns.extend([None, Some(town)]);
    let handle = world.register_unplaced_player(owner);
    let row = TownRepair::new(&mut world, handle).snapshot(PlayerId::GAIA, 1);
    assert_eq!(row.id, 31);
    assert_eq!(row.hull, [(5, -11)]);
}

#[test]
fn native_area_serials_survive_new_handles_and_equal_town_and_herd_ids() {
    use crate::astar::{cm::EeAStarCmRecord, cm_io, objects};
    use crate::ids::PlayerId;
    let slot = PlayerId::new(1).unwrap();
    let install = |world: &mut crate::World| {
        let mut player = Box::new(crate::world::Player::new());
        player.rts.player_id = crate::ids::PlayerId::new(1).unwrap();
        let (_, herd) = world.areas_mut().alloc_herd(crate::astar::kinds::AreaType::Herd);
        world.areas_mut().herd_fields_mut(herd).unwrap().id = 17;
        player.lists = Some(Box::default());
        player.lists.as_mut().unwrap().herds.push(Some(herd));
        world.set_player(slot, player);
        (world.player_key(slot).unwrap(), herd)
    };
    let mut source = crate::World::new();
    let (owner, herd) = install(&mut source);
    let (_, town) = source.towns_mut().alloc_town(owner);
    source.towns_mut().get_mut(town).unwrap().town.town_id = 17;
    slots_mut(&mut source, owner).push(Some(town));
    let mut record = EeAStarCmRecord::new();
    record.last_serial = 101;
    for (handle, serial) in [(crate::ids::AreaRef::Town(town), 43), (crate::ids::AreaRef::Herd(herd), 22)] {
        objects::with_area_in(&mut source, handle, |a, _| a.serial = serial).unwrap();
        record.tables_mut().add_area(serial, handle);
    }
    let encoded = cm_io::write_regions_in(&source, &record);
    let saved = SavedTown { area: cm_io::area_bytes(&source, town), ..snapshot(&source, town) };
    assert!(archive(&source).1.is_empty());
    source.set_standalone_rate(2, 1.);
    assert_eq!(archive(&source).1, vec![vec![], vec![saved.clone()]]);
    let mut dst = crate::World::new();
    dst.install_map(Box::new(crate::world::Map::new(1.0)));
    let (owner, herd) = install(&mut dst);
    let mut restored = EeAStarCmRecord::new();
    let unmatched = restored.restore_loaded_in(&mut dst, &encoded).unwrap();
    assert!(!unmatched.all_player_areas_matched());
    stage_native(&mut dst, owner, &[saved]).unwrap();
    let status = restored.restore_loaded_in(&mut dst, &encoded).unwrap();
    assert!(status.all_player_areas_matched());
    restored.finish_region_restore(status);
    assert_eq!(restored.tables().area(43), slots(&dst, owner)[0].map(Into::into));
    assert_eq!(restored.tables().area(22), Some(herd.into()));
    assert_eq!(restored.last_serial, 101);
}

#[test]
fn town_restart_recomputes_saved_flags_across_empty_slots() {
    let mut world = crate::World::new();
    let mut player = Box::new(crate::world::Player::new());
    player.lists = Some(Box::default());
    let owner = world.register_unplaced_player(player);
    let towns = [10, 11].map(|id| {
        let (_, town) = world.towns_mut().alloc_town(owner);
        let fields = &mut world.towns_mut().get_mut(town).unwrap().town;
        fields.town_id = id;
        fields.near_water = true;
        fields.near_map_edge = true;
        fields.continent = 0;
        town
    });
    slots_mut(&mut world, owner).extend([Some(towns[0]), None, Some(towns[1])]);
    restart(&mut world, owner);
    assert_eq!(slots(&world, owner), &[Some(towns[0]), None, Some(towns[1])]);
    for (index, town) in towns.into_iter().enumerate() {
        let fields = &world.towns().get(town).unwrap().town;
        assert_eq!(fields.town_id, index as i32 + 10);
        assert!(!fields.near_water && !fields.near_map_edge);
    }
}

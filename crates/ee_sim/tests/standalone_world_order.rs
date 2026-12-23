//! Exercise the production order sections and the first-tick queue without
//! publishing an RTS header or prepopulating the live unit registry.
use ee_base::fs::{spec::MemoryFile, FileHandle, MemoryBuffer};
use ee_sim::app::{active::StepList, active_ffi};
use ee_sim::ids::UnitHandle;
use ee_sim::ids::{PlayerId, SavedUnitId};
use ee_sim::units::{
    kinds::EE_OBJECT_COMPLEX_UNIT,
    placement,
    player_save::SaveCtx,
    world_save::{OrderSection, SavedOrder},
};
use ee_sim::world::{
    game_hooks::{LoadQueue, WorldStore},
    unit::Before,
    Map, Player, Unit,
};
use ee_sim::World;

const A: u32 = 0x0200_0002;
const B: u32 = 0x0200_0005;

fn session(ids: [u32; 2]) -> WorldStore {
    let mut world = World::new();
    let slot = PlayerId::new(2).unwrap();
    let mut player = Box::new(Player::new());
    player.rts.mPlayerID = 2;
    player.rts.mUnitCount = 2;
    let [(first, a), (last, b)] = ids.map(|id| {
        let mut unit = Box::new(Unit::new(true));
        unit.rts.mObjectKind.mValue = EE_OBJECT_COMPLEX_UNIT;
        unit.rts.mUnitID = id;
        unit.rts.mPlayer = Some(slot);
        unit.rts.mIsValid = true;
        unit.tile_node = Some(Default::default());
        let (key, handle) = world.units_mut().insert(unit, false);
        let bucket = &mut player.buckets[id as usize & 127];
        bucket.first = ee_sim::ids::UnitHandle::from_u64(handle);
        bucket.count = 1;
        (key, handle)
    });
    world.units_mut().get_mut(first).unwrap().rts.mNext = Some(last);
    world.units_mut().get_mut(last).unwrap().rts.mPrevious = Some(first);
    player.objects.mFirstUnit = ee_sim::ids::UnitHandle::from_u64(a);
    player.objects.mLastUnit = ee_sim::ids::UnitHandle::from_u64(b);
    world.set_player(slot, player);
    placement::link_in(&mut world, UnitHandle::from_u64(a).unwrap(), Before::Head);
    placement::link_in(&mut world, UnitHandle::from_u64(b).unwrap(), Before::Unit(UnitHandle::from_u64(a).unwrap()));
    let mut map = Box::new(Map::new(1.));
    map.rts.mSize = 1;
    map.reserve_tiles(1);
    map.reset_grid(1);
    let (tile, _) = map.take_next_tile(0.).unwrap();
    map.set_grid_slot(0, 0, Some(tile));
    let tile = map.tile_by_grid_index_mut(0).unwrap();
    tile.add_unit_raw(UnitHandle::from_u64(a).unwrap());
    tile.add_unit_raw(UnitHandle::from_u64(b).unwrap());
    map.init_unit_regions(1, 1);
    let regions = map.unit_regions_mut().unwrap();
    regions.add(0, 0, ee_sim::ids::UnitHandle::from_u64(a));
    regions.add(0, 0, ee_sim::ids::UnitHandle::from_u64(b));
    world.install_map(map);
    WorldStore::new(world)
}

fn encode(owner: &WorldStore, part: OrderSection) -> MemoryFile {
    let saved = owner.inspect(|world| part.capture(world));
    let mut file = MemoryFile::new(MemoryBuffer::new(256, true, 1));
    assert_eq!(FileHandle::lend_memory(&mut file, |file| saved.write(&mut SaveCtx::of(file))), 0);
    file
}

#[test]
fn restore_order_sections_between_independent_worlds_without_duplicate_holders() {
    use OrderSection::*;
    let source = session([A, B]);
    source.update(|world| {
        active_ffi::active_set_list_in(world, StepList::Update, &[B, A]);
        active_ffi::active_set_list_in(world, StepList::Activate, &[A]);
        active_ffi::active_set_list_in(world, StepList::Deactivate, &[B]);
    });
    let mut files = [Units, Tiles, Regions, Players].map(|part| (part, encode(&source, part)));
    assert_eq!(source.inspect(|world| Players.capture(world)), SavedOrder::Players(vec![vec![], vec![], vec![A, B]]));
    assert_eq!(source.inspect(|world| Tiles.capture(world)), SavedOrder::Tiles(vec![(0, vec![B, A])]));
    assert_eq!(source.inspect(|world| Regions.capture(world)), SavedOrder::Regions(vec![1, 0, 2, A, B]));
    drop(source);

    let target = session([B, A]);
    for _ in 0..2 {
        for (part, file) in &mut files {
            file.state_mut().rewind();
            let record = FileHandle::lend_memory(file, |file| part.read(&mut SaveCtx::of(file))).unwrap();
            target.update(|world| world.fixups.restore_world(record));
        }
        assert!(target.update(|sim_world| LoadQueue::records_for(&target, sim_world).next().is_none()));
        for (part, file) in &files {
            assert_eq!(encode(&target, *part).state().contents(), file.state().contents(), "{part:?}");
        }
        target.inspect(|world| {
            assert_eq!(active_ffi::active_list_in(world, StepList::Update), [B, A]);
            for id in [A, B] {
                let owner = world.player(PlayerId::new(2).unwrap()).unwrap();
                let handle = owner.buckets[id as usize & 127].first;
                let key = world.unit_id_of_handle(handle).unwrap();
                assert_eq!(world.units().holders(key), Some(4));
            }
        });
    }
}

#[test]
fn unit_order_can_be_restored_from_the_saved_id_index_before_players_are_installed() {
    let source = session([B, A]);
    source.update(|world| active_ffi::active_set_list_in(world, StepList::Update, &[A, B]));
    let mut file = encode(&source, OrderSection::Units);
    let target = session([A, B]);
    target.update(|world| {
        let owner = world.take_player(PlayerId::new(2).unwrap()).unwrap();
        for id in [A, B] {
            let handle = owner.buckets[id as usize & 127].first;
            let key = world.unit_id_of_handle(handle).unwrap();
            world.units_mut().register_saved_id(SavedUnitId::new(id), key);
        }
    });
    file.state_mut().rewind();
    let record = FileHandle::lend_memory(&mut file, |h| OrderSection::Units.read(&mut SaveCtx::of(h))).unwrap();
    target.update(|world| world.fixups.restore_world(record));
    assert!(target.update(|sim_world| LoadQueue::records_for(&target, sim_world).next().is_none()));
    assert_eq!(
        target.inspect(|world| OrderSection::Units.capture(world)),
        SavedOrder::Units { chain: vec![B, A], steps: [vec![A, B], vec![], vec![]] }
    );
}

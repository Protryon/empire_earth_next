//! A preinstalled match owns the roster and the units. Only supported unit
//! properties and stable identities cross the checkpoint boundary.
use ee_sim::ids::PlayerHandle;
use ee_sim::ids::UnitHandle;
use ee_sim::{
    ids::{ClassId, PlayerId, SavedUnitId, StatsHandle, UnitId},
    units::{
        kinds::{EE_OBJECT_COMPLEX_UNIT, EE_OBJECT_UNIT},
        tick_driver::offline::UnitArchive,
    },
    world::{Player, Unit, UnitClass, UnitClassUpgrade},
    World,
};

fn seat() -> PlayerId {
    PlayerId::new(2).unwrap()
}

fn installed(reverse: bool) -> (World, [UnitId; 2]) {
    roster(reverse, false)
}

/// A destination without units. Two worlds number their records alike, so it leaves out the first serials: a handle of
/// the source is then foreign to it.
fn content(complex: bool) -> (World, Box<Player>, ClassId, Option<StatsHandle>) {
    content_after(9, complex)
}

fn content_after(serial: u32, complex: bool) -> (World, Box<Player>, ClassId, Option<StatsHandle>) {
    let mut world = World::new();
    world.skip_handles(serial);
    let mut player = Box::new(Player::new());
    player.rts.mPlayerID = 2;
    let class_id = ClassId::new(5);
    let mut class = UnitClass::new();
    class.fields.mUnitType = 91;
    class.fields.mIsComplex = i32::from(complex);
    world.unit_classes_mut().insert(class_id, class);
    let mut stats = UnitClassUpgrade::new(Some(class_id));
    stats.fields.mMaxHitPoints = 100_000_000;
    let upgrade = Some(world.register_upgrade(stats));
    (world, player, class_id, upgrade)
}

fn roster(reverse: bool, complex: bool) -> (World, [UnitId; 2]) {
    let (mut world, mut player, class_id, upgrade) = content_after(if reverse { 9 } else { 0 }, complex);
    let mut order = [1, 2];
    if reverse {
        order.reverse();
    }
    let mut keys = order.map(|seq| {
        let idle = complex && seq == 2;
        let mut u = Box::new(Unit::new(idle));
        u.rts.mObjectKind.mValue = if idle { EE_OBJECT_COMPLEX_UNIT } else { EE_OBJECT_UNIT };
        let id = SavedUnitId::from_parts(seat(), seq);
        u.rts.mUnitID = id.raw();
        u.rts.mPlayer = Some(seat());
        u.unit.mHitPoints = 10;
        if seq == 2 {
            u.unit.mUnitClass = Some(class_id);
            u.unit.mStats = upgrade;
        }
        let (key, h) = world.units_mut().insert(u, false);
        if idle {
            world.units_mut().get_mut(key).unwrap().unit.mComplexUnit = Some(key);
        }
        player.buckets[seq as usize].first = ee_sim::ids::UnitHandle::from_u64(h);
        player.buckets[seq as usize].count = 1;
        if seq == 2 {
            world.units_mut().register_saved_id(id, key);
        }
        key
    });
    if reverse {
        keys.reverse();
    }
    let [a, b] = keys;
    world.units_mut().get_mut(a).unwrap().rts.mNext = Some(b);
    world.units_mut().get_mut(b).unwrap().rts.mPrevious = Some(a);
    player.objects.mFirstUnit = ee_sim::ids::UnitHandle::from_raw(world.units().handle_of(a).unwrap() as usize);
    player.objects.mLastUnit = ee_sim::ids::UnitHandle::from_raw(world.units().handle_of(b).unwrap() as usize);
    player.rts.mUnitCount = 2;
    world.set_player(seat(), player);
    (world, keys)
}

#[test]
fn properties_rebind_by_saved_id_without_moving_the_destination_roster() {
    let (mut source, [first, second]) = installed(false);
    source.units_mut().get_mut(first).unwrap().unit.mHitPoints = 7;
    let actor = source.units_mut().get_mut(second).unwrap();
    actor.rts.mTileX = 37;
    actor.rts.mTileY = 12;
    actor.rts.mIsValid = true;
    actor.unit.mHitPoints = 67_108_865;
    actor.unit.mResourceType = 4;
    actor.unit.mResourceAmount = 19;
    actor.physical_model.location.m[0][3] = 37.25;
    actor.physical_model.location.m[1][3] = 12.5;
    actor.physical_model.location.m[2][3] = -3.;
    actor.physical_model.scale = 1.5;
    actor.physical_model.frame = 55;
    let bytes = UnitArchive::capture(&source).unwrap().encode().unwrap();
    assert_eq!(&bytes[..4], b"EEU1");
    let saved = UnitArchive::decode(&bytes).unwrap();
    let (mut target, [a, b]) = installed(true);
    assert_ne!(second, b);
    let handle = target.units().handle_of(b);
    let stats = target.units().get(b).unwrap().unit.mStats;
    assert_ne!(stats, source.units().get(second).unwrap().unit.mStats);
    saved.restore(&mut target).unwrap();
    assert_eq!(target.units().get(a).unwrap().unit.mHitPoints, 7);
    let restored = target.units().get(b).unwrap();
    assert_eq!(restored.unit.mHitPoints, 67_108_865);
    assert_eq!(restored.rts.mPrevious, Some(a));
    assert_eq!(restored.unit.mStats, stats);
    assert_eq!(target.units().handle_of(b), handle);
    assert_eq!(restored.physical_model.location.m[2][3], -3.);
    assert_eq!(UnitArchive::capture(&target).unwrap().encode().unwrap(), bytes);
}

#[test]
fn a_complete_classless_opponent_seat_can_resume_in_a_mixed_match() {
    let (mut world, [a, b]) = installed(false);
    world.units_mut().remove(b).unwrap();
    world.units_mut().get_mut(a).unwrap().rts.mNext = None;
    let player = world.player_mut(seat()).unwrap();
    player.objects.mLastUnit = player.objects.mFirstUnit;
    player.buckets[2] = Default::default();
    player.rts.mUnitCount = 0;
    let mut other = Box::new(Unit::new(true));
    other.rts.mObjectKind.mValue = EE_OBJECT_COMPLEX_UNIT;
    other.rts.mPlayer = PlayerId::new(1);
    other.rts.mUnitID = 0x0100_0001;
    let key = world.units_mut().insert(other, false).0;
    assert!(UnitArchive::capture(&world).is_err());
    let bytes = UnitArchive::capture_player(&world, seat()).unwrap().encode().unwrap();
    let saved = UnitArchive::decode(&bytes).unwrap();
    assert_eq!(saved.player(), Some(seat()));
    world.units_mut().get_mut(a).unwrap().unit.mHitPoints = 1;
    world.units_mut().get_mut(key).unwrap().unit.mHitPoints = 80;
    saved.restore(&mut world).unwrap();
    assert_eq!(world.units().get(a).unwrap().unit.mHitPoints, 10);
    assert_eq!(world.units().get(key).unwrap().unit.mHitPoints, 80);
}

#[test]
fn malformed_or_unmatched_units_never_apply_a_prefix() {
    let (source, _) = installed(false);
    let archive = UnitArchive::capture(&source).unwrap();
    let mut bytes = archive.encode().unwrap();
    for end in 0..bytes.len() {
        assert!(UnitArchive::decode(&bytes[..end]).is_err());
    }
    bytes.push(0);
    assert!(UnitArchive::decode(&bytes).is_err());
    let (mut target, [a, b]) = installed(false);
    target.units_mut().get_mut(a).unwrap().unit.mHitPoints = 3;
    target.class_mut(ClassId::new(5)).unwrap().fields.mUnitType = 93;
    assert!(archive.restore(&mut target).is_err());
    assert_eq!(target.units().get(a).unwrap().unit.mHitPoints, 3);
    target.units_mut().get_mut(b).unwrap().rts.mPlayer = PlayerId::new(1);
    assert!(UnitArchive::capture_player(&target, seat()).is_err());
    target.units_mut().get_mut(b).unwrap().rts.mPlayer = Some(seat());
    target.units_mut().get_mut(b).unwrap().rts.mUnitID = 0x0200_0001;
    assert!(UnitArchive::capture(&target).is_err());
}

#[test]
fn unsupported_links_and_nonfinite_transforms_are_rejected() {
    let (mut world, [a, _]) = installed(false);
    world.units_mut().get_mut(a).unwrap().unit.mComplexUnit = Some(a);
    assert!(UnitArchive::capture(&world).is_err());
    let u = world.units_mut().get_mut(a).unwrap();
    u.unit.mComplexUnit = None;
    u.physical_model.location.m[2][3] = f32::NAN;
    assert!(UnitArchive::capture(&world).is_err());
    let u = world.units_mut().get_mut(a).unwrap();
    u.physical_model.location.m[2][3] = 0.;
    u.tile_node = Some(Default::default());
    assert!(UnitArchive::capture(&world).is_err());
}

#[test]
fn idle_timers_and_registration_resume_on_new_complex_handles() {
    use ee_sim::units::step::{countdown, heal_countdown};
    let (mut source, [_, old]) = roster(false, true);
    let u = source.units_mut().get_mut(old).unwrap();
    u.unit.mHitPoints = 67_108_865;
    u.complex.mLastHitPoints = 67_108_866;
    u.complex.mPower = 9;
    u.complex.mRegenerationTimer = 42;
    u.complex.mPowerRegenTimer = 43;
    u.complex.mReloadTimer = 120;
    u.complex.mTargetSearchTimer = 40;
    u.complex.mHealSearchTimer = 0.25;
    u.complex.mWakeTimer = -1;
    u.complex.mWorkTimer = 13;
    u.complex.mNextTriggerTime = u32::MAX;
    u.complex.mTimesUpdated = 92;
    u.complex.mIsBuilt = true;
    u.complex.mIsCommandable = true;
    u.complex.mIsPaidFor = true;
    let bytes = UnitArchive::capture(&source).unwrap().encode().unwrap();
    assert_eq!(&bytes[..4], b"EEU2");
    let archive = UnitArchive::decode(&bytes).unwrap();
    let (mut target, [first, new]) = roster(true, true);
    assert_ne!(old, new);
    archive.restore(&mut target).unwrap();
    let unit = target.units().get(new).unwrap();
    assert_eq!(unit.unit.mComplexUnit, Some(new));
    assert_eq!(unit.rts.mPrevious, Some(first));
    assert_eq!(unit.rts.mPlayer, Some(seat()));
    assert_eq!(unit.unit.mHitPoints, 67_108_865);
    assert_eq!(target.units().id_by_saved(SavedUnitId::from_parts(seat(), 2)), Some(new));
    assert_eq!(unit.complex, source.units().get(old).unwrap().complex);
    assert_eq!(countdown(i64::from(unit.complex.mReloadTimer), 50), Some(70));
    assert_eq!(heal_countdown(unit.complex.mHealSearchTimer, 125.), Some(0.125));
    assert_eq!(UnitArchive::capture(&target).unwrap().encode().unwrap(), bytes);
    let mut damaged = bytes;
    // A unit cannot be both an ambient actor and a land worker.
    *damaged.last_mut().unwrap() |= 0x60;
    assert!(UnitArchive::decode(&damaged).is_err());
    damaged.pop();
    assert!(UnitArchive::decode(&damaged).is_err());
}

#[test]
fn active_state_and_changed_registration_reject_the_whole_restore() {
    let (source, _) = roster(false, true);
    let archive = UnitArchive::capture_player(&source, seat()).unwrap();
    let (mut ordinary, _) = installed(false);
    assert!(archive.restore(&mut ordinary).is_err());
    let (mut target, [first, key]) = roster(true, true);
    target.units_mut().get_mut(first).unwrap().unit.mHitPoints = 3;
    let goal = target.goals_mut().alloc(4, true, 123);
    target.units_mut().get_mut(key).unwrap().complex.mActiveGoal = Some(goal);
    assert!(UnitArchive::capture(&target).is_err());
    assert!(archive.restore(&mut target).is_err());
    let cx = &mut target.units_mut().get_mut(key).unwrap().complex;
    cx.mActiveGoal = None;
    cx.mNumPathRequests = 1;
    assert!(UnitArchive::capture(&target).is_err());
    let cx = &mut target.units_mut().get_mut(key).unwrap().complex;
    cx.mNumPathRequests = 0;
    cx.mHealSearchTimer = f32::INFINITY;
    assert!(UnitArchive::capture(&target).is_err());
    target.units_mut().get_mut(key).unwrap().complex.mHealSearchTimer = 0.;
    target.units_mut().unregister_saved_id(SavedUnitId::from_parts(seat(), 2), key);
    assert!(archive.restore(&mut target).is_err());
    assert_eq!(target.units().get(first).unwrap().unit.mHitPoints, 3);
}

fn terrain(world: &mut World) {
    let mut map = Box::new(ee_sim::world::Map::new(1.));
    map.rts.mSize = 4;
    map.reserve_tiles(1);
    map.reset_grid(16);
    let (index, _) = map.take_next_tile(3.).unwrap();
    map.set_grid_slot(2, 1, Some(index));
    map.init_unit_regions(2, 2);
    world.install_map(map);
}

fn placed() -> (World, [UnitId; 2]) {
    linked([true, true])
}

fn linked(tiles: [bool; 2]) -> (World, [UnitId; 2]) {
    use ee_sim::{
        ids::{TileNodeHandle, TilePos},
        units::placement::{link_in, HEAD},
    };
    let (mut world, keys) = roster(false, true);
    if tiles.contains(&true) {
        terrain(&mut world);
    }
    let mut after = HEAD;
    for (key, tiled) in keys.into_iter().zip(tiles) {
        let u = world.units_mut().get_mut(key).unwrap();
        u.rts.mIsValid = true;
        u.rts.mTile = tiled.then_some(TilePos::new(2, 1));
        u.rts.mTileX = 2;
        u.rts.mTileY = 1;
        u.rts.mTileNode = TileNodeHandle::from_u64(key.to_raw());
        u.tile_node = Some(Default::default());
        let handle = u.as_handle();
        let complex = u.is_complex_alloc();
        link_in(&mut world, UnitHandle::from_u64(handle).unwrap(), after);
        after = handle as usize;
        if !tiled {
            continue;
        }
        world.units_mut().add_holder(key);
        let map = world.map_mut().unwrap();
        map.tile_mut(2, 1).unwrap().add_unit_raw(UnitHandle::from_u64(handle).unwrap());
        map.unit_regions_mut().unwrap().add(
            1,
            0,
            if complex { ee_sim::ids::UnitHandle::from_u64(handle) } else { None },
        );
    }
    world.units_mut().get_mut(keys[1]).unwrap().complex.mReloadTimer = 472;
    (world, keys)
}

#[test]
fn restore_keeps_chain_tile_and_region_order_with_new_handles() {
    let (source, _) = placed();
    let bytes = UnitArchive::capture(&source).unwrap().encode().unwrap();
    assert_eq!(&bytes[..4], b"EEU3");
    let saved = UnitArchive::decode(&bytes).unwrap();
    let (mut target, [a, b]) = roster(true, true);
    terrain(&mut target);
    saved.restore(&mut target).unwrap();
    saved.restore(&mut target).unwrap();
    let first = target.units().handle_of(a).unwrap();
    let second = target.units().handle_of(b).unwrap();
    assert_eq!(target.units().first_placed().unwrap().as_handle(), first);
    assert_eq!(target.units().get(a).unwrap().tile_node.unwrap().next as u64, second);
    assert_eq!(target.units().get(b).unwrap().tile_node.unwrap().prev as u64, first);
    assert_eq!(target.units().get(b).unwrap().complex.mReloadTimer, 472);
    let map = target.map().unwrap();
    assert_eq!(map.tile(2, 1).unwrap().units(), ee_sim::ids::UnitHandle::list(vec![second, first]));
    assert_eq!(
        map.unit_regions_ref().unwrap().region(1, 0).unwrap().as_slice(),
        &[None, ee_sim::ids::UnitHandle::from_u64(second)]
    );
    assert_eq!(target.units().holders(b), Some(2));
    assert_eq!(UnitArchive::capture(&target).unwrap().encode().unwrap(), bytes);

    let mut corrupt = bytes;
    let len = corrupt.len();
    corrupt[len - 4..].fill(0xff);
    assert!(UnitArchive::decode(&corrupt).is_err());
}

#[test]
fn building_regions_cover_the_class_square_across_terrain_holes() {
    fn building(world: &mut World, width: i32) {
        let class = world.unit_classes_mut().get_mut(ClassId::new(5)).unwrap();
        class.fields.mCategory = 2;
        class.fields.mTileSize = width;
    }

    let (mut source, [_, key]) = placed();
    building(&mut source, 2);
    let handle = source.units().handle_of(key).unwrap();
    // The class square fits in a single large region. Existing EEU3
    // records for this case must still restore and re-save unchanged.
    let map = source.map_mut().unwrap();
    map.init_unit_regions(1, 4);
    let regions = map.unit_regions_mut().unwrap();
    regions.add(0, 0, None);
    regions.add(0, 0, ee_sim::ids::UnitHandle::from_u64(handle));
    let single = UnitArchive::capture(&source).unwrap().encode().unwrap();
    assert_eq!(&single[..4], b"EEU3");
    UnitArchive::decode(&single).unwrap().restore(&mut source).unwrap();
    assert_eq!(UnitArchive::capture(&source).unwrap().encode().unwrap(), single);

    let map = source.map_mut().unwrap();
    map.init_unit_regions(2, 2);
    let regions = map.unit_regions_mut().unwrap();
    regions.add(1, 0, None);
    regions.add(1, 0, ee_sim::ids::UnitHandle::from_u64(handle));
    // At (2,1) the class square reaches region (1,1), even though
    // only the origin tile exists. The model is not the tile anchor.
    let unit = source.units_mut().get_mut(key).unwrap();
    unit.physical_model.location.m[1][3] = 2.25;
    assert!(UnitArchive::capture(&source).is_err());
    source.map_mut().unwrap().unit_regions_mut().unwrap().add(1, 1, ee_sim::ids::UnitHandle::from_u64(handle));
    let bytes = UnitArchive::capture(&source).unwrap().encode().unwrap();
    assert_eq!(&bytes[..4], b"EEUH");
    let saved = UnitArchive::decode(&bytes).unwrap();
    let (mut target, [_, key]) = roster(true, true);
    terrain(&mut target);
    building(&mut target, 1);
    assert!(saved.restore(&mut target).is_err());
    assert!(target.units().first_placed().is_none());
    building(&mut target, 2);
    saved.restore(&mut target).unwrap();
    let unit = target.units().get(key).unwrap();
    assert_eq!(unit.physical_model.location.m[1][3], 2.25);
    let table = target.map().unwrap().unit_regions_ref().unwrap();
    assert_eq!(table.region(1, 0).unwrap().as_slice(), &[None, ee_sim::ids::UnitHandle::from_u64(unit.as_handle())]);
    assert_eq!(table.region(1, 1).unwrap().as_slice(), &[ee_sim::ids::UnitHandle::from_u64(unit.as_handle())]);
    assert_eq!(UnitArchive::capture(&target).unwrap().encode().unwrap(), bytes);
    let mut damaged = bytes;
    let end = damaged.len();
    damaged[end - 4..].fill(0xff);
    assert!(UnitArchive::decode(&damaged).is_err());
}

#[test]
fn reject_stale_placements_and_missing_terrain_before_writing() {
    let (mut source, [a, b]) = placed();
    let saved = UnitArchive::capture_player(&source, seat()).unwrap();
    let (mut target, [first, _]) = roster(true, true);
    target.units_mut().get_mut(first).unwrap().unit.mHitPoints = 2;
    assert!(saved.restore(&mut target).is_err());
    terrain(&mut target);
    target.map_mut().unwrap().set_grid_slot(2, 1, None);
    assert!(saved.restore(&mut target).is_err());
    assert_eq!(target.units().get(first).unwrap().unit.mHitPoints, 2);
    assert!(target.units().first_placed().is_none());
    assert_eq!(target.units().holders(first), Some(1));

    let second = source.units().handle_of(b).unwrap();
    source.map_mut().unwrap().tile_mut(2, 1).unwrap().add_unit_raw(UnitHandle::from_u64(second).unwrap());
    assert!(UnitArchive::capture(&source).is_err());
    source.map_mut().unwrap().tile_mut(2, 1).unwrap().remove_unit_raw(UnitHandle::from_u64(second).unwrap());
    source.units_mut().get_mut(b).unwrap().tile_node.as_mut().unwrap().next =
        source.units().handle_of(a).unwrap() as usize;
    assert!(UnitArchive::capture(&source).is_err());
}

#[test]
fn install_rebuilds_placed_units_without_a_preallocated_unit_list() {
    let (source, _) = placed();
    let bytes = UnitArchive::capture(&source).unwrap().encode().unwrap();
    let archive = UnitArchive::decode(&bytes).unwrap();
    let (mut target, mut player, _, upgrade) = content(true);
    player.objects.upgrades.resize(92, 0);
    player.objects.upgrades[91] = upgrade.unwrap().raw_u64();
    target.set_player(seat(), player);
    assert!(archive.install(&mut target).is_err());
    assert_eq!(target.units().entries().count(), 0);
    terrain(&mut target);
    archive.install(&mut target).unwrap();
    assert_eq!(target.player(seat()).unwrap().rts.mUnitCount, 2);
    assert_eq!(UnitArchive::capture(&target).unwrap().encode().unwrap(), bytes);
    assert!(archive.install(&mut target).is_err());
    assert_eq!(UnitArchive::capture(&target).unwrap().encode().unwrap(), bytes);
}

#[test]
fn chain_only_actors_resume_without_tiles_or_extra_references() {
    let (source, _) = linked([false, false]);
    let bytes = UnitArchive::capture(&source).unwrap().encode().unwrap();
    assert_eq!(&bytes[..4], b"EEU4");
    let archive = UnitArchive::decode(&bytes).unwrap();
    let (mut target, mut owner, _, upgrade) = content(true);
    owner.objects.upgrades.resize(92, 0);
    owner.objects.upgrades[91] = upgrade.unwrap().raw_u64();
    target.set_player(seat(), owner);
    archive.install(&mut target).unwrap();
    assert!(target.map().is_none());
    let first = target.units().first_placed().unwrap();
    assert_eq!(first.rts.mUnitID, SavedUnitId::from_parts(seat(), 1).raw());
    let second = target.units().get_by_handle(first.tile_node.unwrap().next as u64).unwrap();
    assert_eq!(second.complex.mReloadTimer, 472);
    for actor in [first, second] {
        assert!(actor.rts.mTile.is_none());
        assert!(actor.rts.mTileNode.is_some());
        assert_eq!(actor.reference_count, 1);
    }
    assert_eq!(UnitArchive::capture(&target).unwrap().encode().unwrap(), bytes);
    // Two empty lists follow the last per-node tile membership byte.
    let marker = bytes.len() - 9;
    for bad in [1, 2] {
        let mut changed = bytes.clone();
        changed[marker] = bad;
        assert!(UnitArchive::decode(&changed).is_err());
    }
}

#[test]
fn a_mixed_chain_restores_only_tiled_members_to_the_combat_region() {
    let (mut source, [a, _]) = linked([false, true]);
    let archive = UnitArchive::capture(&source).unwrap();
    let bytes = archive.encode().unwrap();
    let archive = UnitArchive::decode(&bytes).unwrap();
    let (mut target, [first, second]) = roster(true, true);
    terrain(&mut target);
    archive.restore(&mut target).unwrap();
    archive.restore(&mut target).unwrap();
    let handle = target.units().handle_of(second).unwrap();
    assert_eq!(target.units().get(first).unwrap().tile_node.unwrap().next as u64, handle);
    assert!(target.units().get(first).unwrap().rts.mTile.is_none());
    assert_eq!(target.units().holders(first), Some(1));
    assert_eq!(target.units().holders(second), Some(2));
    let map = target.map().unwrap();
    assert_eq!(map.tile(2, 1).unwrap().units(), ee_sim::ids::UnitHandle::list(vec![handle]));
    assert_eq!(
        map.unit_regions_ref().unwrap().region(1, 0).unwrap().as_slice(),
        &[ee_sim::ids::UnitHandle::from_u64(handle)]
    );
    assert_eq!(UnitArchive::capture(&target).unwrap().encode().unwrap(), bytes);
    let actor = source.units().handle_of(a).unwrap();
    source.map_mut().unwrap().tile_mut(2, 1).unwrap().add_unit_raw(UnitHandle::from_u64(actor).unwrap());
    assert!(UnitArchive::capture(&source).is_err());
    source.map_mut().unwrap().tile_mut(2, 1).unwrap().remove_unit_raw(UnitHandle::from_u64(actor).unwrap());
    source.units_mut().add_holder(a);
    assert!(UnitArchive::capture(&source).is_err());
}

#[test]
fn roster_registration_is_republished_with_the_destination_handle() {
    use ee_sim::units::{
        ffi::UnitLookup,
        player::{refs_of, with_ref},
    };
    use ee_sim::world::game_hooks::WorldStore;
    let id = SavedUnitId::from_parts(seat(), 9);
    let empty = |serial| {
        let (mut world, player, _, _) = content_after(serial, false);
        world.set_player(seat(), player);
        let tree = world.tech_mut().new_tree();
        world.player_mut(seat()).unwrap().objects.mTechnologies = Some(tree);
        let epoch = world.tech_mut().prepare_epoch(tree, 0);
        let citizen = world.tech_mut().prepare_node(epoch);
        world.tech_mut().node_data_mut(citizen).unwrap().fields.mID =
            ee_sim::tech_tree_ids::EETechTreeTechID::kTechCitizen as i32;
        world.tech_mut().index_database_node(epoch, 0, citizen);
        world
    };
    let mut source = empty(0);
    let mut u = Box::new(Unit::new(false));
    u.rts.mPlayer = Some(seat());
    u.rts.mObjectKind.mValue = EE_OBJECT_UNIT;
    u.rts.mUnitID = id.raw();
    let (key, handle) = source.units_mut().insert_unit(u, false);
    let owner = source.player_handle(seat());
    let store = WorldStore::new(source);
    with_ref(&refs_of(&store, PlayerHandle::from_u64(owner)).unwrap(), |p| {
        store.update(|sim_world| p.add_unit(&store, handle, true, sim_world))
    });
    let bytes = store.update(|source| {
        assert!(UnitArchive::capture(source).is_err());
        assert_eq!(source.units_mut().release_holder(key), Some(1));
        UnitArchive::capture(source).unwrap().encode().unwrap()
    });
    let archive = UnitArchive::decode(&bytes).unwrap();
    let mut target = empty(9);
    archive.install(&mut target).unwrap();
    archive.restore(&mut target).unwrap();
    let live = UnitLookup::Live.resolve_in(&target, id.raw()) as u64;
    assert_ne!(live, handle.raw_u64());
    assert_eq!(target.units().get_by_saved(id).unwrap().as_handle(), live);
    assert!(target.units().get_by_handle(live).unwrap().rts.mInUnitStore);
    assert_eq!(UnitArchive::capture(&target).unwrap().encode().unwrap(), bytes);
}

#[test]
fn roster_only_excludes_detached_objects_but_never_drops_a_member() {
    let (mut source, _) = installed(false);
    let mut external = Box::new(Unit::new(false));
    external.rts.mUnitID = 99;
    external.rts.mPlayer = Some(seat());
    let (key, _) = source.units_mut().insert(external, false);
    assert!(UnitArchive::capture(&source).is_err());
    let bytes = UnitArchive::capture_roster(&source).unwrap().encode().unwrap();
    let (mut target, mut player, _, upgrade) = content(false);
    player.objects.upgrades.resize(92, 0);
    player.objects.upgrades[91] = upgrade.unwrap().raw_u64();
    target.set_player(seat(), player);
    let mut other = Box::new(Unit::new(false));
    other.rts.mUnitID = 88;
    let (local, _) = target.units_mut().insert(other, false);
    UnitArchive::decode(&bytes).unwrap().install(&mut target).unwrap();
    assert_eq!(target.units().get(local).unwrap().rts.mUnitID, 88);
    assert_eq!(UnitArchive::capture_roster(&target).unwrap().encode().unwrap(), bytes);
    source.units_mut().get_mut(key).unwrap().rts.mIsValid = true;
    assert!(UnitArchive::capture_roster(&source).is_err());
    source.units_mut().get_mut(key).unwrap().rts.mIsValid = false;
    source.player_mut(seat()).unwrap().rts.mUnitCount += 1;
    assert!(UnitArchive::capture_roster(&source).is_err());
}

#[test]
fn complex_status_follows_saved_ids_and_rejects_corrupt_values() {
    for opening in [0.375_f32, -0.] {
        let (mut source, [_, old]) = roster(false, true);
        let cx = &mut source.units_mut().get_mut(old).unwrap().complex;
        cx.mOpenFraction = opening;
        cx.mGateDirection = 3;
        cx.mIsDisabled = true;
        cx.mDisabledReason = 0x10;
        cx.mIsTinted = true;
        cx.mExperience = 137;
        let bytes = UnitArchive::capture(&source).unwrap().encode().unwrap();
        assert_eq!(&bytes[..4], b"EEUD");
        let (mut target, [_, new]) = roster(true, true);
        UnitArchive::decode(&bytes).unwrap().restore(&mut target).unwrap();
        let restored = &target.units().get(new).unwrap().complex;
        assert_eq!(restored.mOpenFraction.to_bits(), opening.to_bits());
        assert_eq!(restored, &source.units().get(old).unwrap().complex);
        assert_eq!(UnitArchive::capture(&target).unwrap().encode().unwrap(), bytes);
        let mut damaged = bytes.clone();
        *damaged.last_mut().unwrap() = 4;
        assert!(UnitArchive::decode(&damaged).is_err());
        let start = bytes.len() - 15;
        for (offset, word) in [(start, f32::NAN.to_bits()), (start - 4, u32::MAX), (start - 8, 0)] {
            let mut damaged = bytes.clone();
            damaged[offset..offset + 4].copy_from_slice(&word.to_le_bytes());
            assert!(UnitArchive::decode(&damaged).is_err());
        }
        source.units_mut().get_mut(old).unwrap().complex.mOpenFraction = f32::INFINITY;
        assert!(UnitArchive::capture(&source).is_err());
    }
}

#[test]
fn morale_calamity_and_concealment_require_canonical_nonempty_extensions() {
    let (mut source, [_, old]) = roster(false, true);
    let cx = &mut source.units_mut().get_mut(old).unwrap().complex;
    cx.mPositiveMorale = i32::MIN;
    cx.mNegativeMorale = i32::MAX;
    cx.mCalamityFlags = 0x8000_0080;
    cx.mCloaked = u32::MAX;
    cx.mCamouflageTimer = 13;
    cx.mU32C = 23;
    cx.mIsCloaked = true;
    cx.mCanBeHidden = true;
    let bytes = UnitArchive::capture(&source).unwrap().encode().unwrap();
    let (mut target, [_, new]) = roster(true, true);
    UnitArchive::decode(&bytes).unwrap().restore(&mut target).unwrap();
    assert_eq!(source.units().get(old).unwrap().complex, target.units().get(new).unwrap().complex);
    let concealment = bytes.len() - 13;
    let start = concealment - 12;
    for end in start..bytes.len() {
        assert!(UnitArchive::decode(&bytes[..end]).is_err());
    }
    let mut unknown_flag = bytes.clone();
    *unknown_flag.last_mut().unwrap() |= 8;
    assert!(UnitArchive::decode(&unknown_flag).is_err());
    for empty in [start..start + 8, start + 8..concealment, concealment..bytes.len()] {
        let mut malformed = bytes.clone();
        malformed[empty].fill(0);
        assert!(UnitArchive::decode(&malformed).is_err());
    }
}

#[test]
fn resource_footprint_rebinds_tile_only_occupants_without_fabricating_regions() {
    use ee_sim::{ids::TilePos, unit_ids::EEUnitCategory};
    fn setup(reverse: bool, size: i32) -> (World, [UnitId; 2]) {
        let (mut world, keys) = roster(reverse, false);
        let class = world.unit_classes_mut().get_mut(ClassId::new(5)).unwrap();
        class.fields.mCategory = EEUnitCategory::kUnitCategoryResource as u32;
        class.fields.mTileSize = size;
        let mut map = Box::new(ee_sim::world::Map::new(1.));
        map.rts.mSize = 4;
        map.reserve_tiles(3);
        map.reset_grid(16);
        // The fourth corner lies outside this terrain.
        for (x, y) in [(2, 1), (3, 1), (2, 2)] {
            let (index, _) = map.take_next_tile(3.).unwrap();
            map.set_grid_slot(x, y, Some(index));
        }
        map.init_unit_regions(2, 2);
        world.install_map(map);
        (world, keys)
    }
    let (mut source, keys) = setup(false, 2);
    for key in keys {
        let unit = source.units_mut().get_mut(key).unwrap();
        unit.rts.mIsValid = true;
        unit.rts.mTile = Some(TilePos::new(2, 1));
        unit.rts.mTileX = 2;
        unit.rts.mTileY = 1;
        let h = unit.as_handle();
        let count = if key == keys[0] { 1 } else { 3 };
        for (x, y) in [(2, 1), (3, 1), (2, 2)].into_iter().take(count) {
            source.map_mut().unwrap().tile_mut(x, y).unwrap().add_unit_raw(UnitHandle::from_u64(h).unwrap());
            source.units_mut().add_holder(key);
        }
    }
    let bytes = UnitArchive::capture(&source).unwrap().encode().unwrap();
    assert_eq!(&bytes[..4], b"EEUE");
    let archive = UnitArchive::decode(&bytes).unwrap();
    let (mut wrong, [_, second]) = setup(true, 1);
    assert!(archive.restore(&mut wrong).is_err());
    assert_eq!(wrong.units().holders(second), Some(1));
    assert!(wrong.units().get(second).unwrap().rts.mTile.is_none());
    let (mut target, [a, b]) = setup(true, 2);
    archive.restore(&mut target).unwrap();
    archive.restore(&mut target).unwrap();
    let first = target.units().get(a).unwrap();
    let second = target.units().get(b).unwrap();
    for unit in [first, second] {
        assert_eq!(unit.rts.mTile, Some(TilePos::new(2, 1)));
        assert!(unit.rts.mTileNode.is_none() && unit.tile_node.is_none());
    }
    assert!(target.units().first_placed().is_none());
    assert_eq!(target.units().holders(a), Some(2));
    assert_eq!(target.units().holders(b), Some(4));
    let map = target.map().unwrap();
    assert_eq!(map.tile(2, 1).unwrap().units(), &[second.key().unwrap(), first.key().unwrap()]);
    assert_eq!(map.tile(3, 1).unwrap().units(), &[second.key().unwrap()]);
    assert_eq!(map.tile(2, 2).unwrap().units(), &[second.key().unwrap()]);
    assert!(map.unit_regions_ref().unwrap().region(1, 0).unwrap().is_empty());
    assert_eq!(UnitArchive::capture(&target).unwrap().encode().unwrap(), bytes);
    source.units_mut().release_holder(keys[1]);
    assert!(UnitArchive::capture(&source).is_err());
    let h = source.units().handle_of(keys[1]).unwrap();
    source.map_mut().unwrap().tile_mut(3, 1).unwrap().remove_unit_raw(UnitHandle::from_u64(h).unwrap());
    assert!(UnitArchive::capture(&source).is_err());
}

#[test]
fn unresolved_native_unit_links_still_block_a_portable_checkpoint() {
    let (mut source, [_, old]) = roster(false, true);
    source.units_mut().get_mut(old).unwrap().pending_load_refs_mut().last_attacker = 42;
    assert!(UnitArchive::capture(&source).is_err());
}

#[test]
fn portable_roster_keeps_a_retained_last_attacker_outside_the_live_population() {
    use ee_sim::units::ffi::UnitLookup;
    let (mut source, [_, victim]) = roster(false, true);
    let attacker = SavedUnitId::from_parts(seat(), 8);
    // Form a dead, unindexed actor and mark its wire status as a
    // native ghost. Only installation can create its lookup-only ID.
    let mut unit = Box::new(Unit::new(true));
    unit.rts.mUnitID = attacker.raw();
    unit.rts.mPlayer = Some(seat());
    unit.rts.mObjectKind.mValue = EE_OBJECT_COMPLEX_UNIT;
    unit.unit.mUnitClass = Some(ClassId::new(5));
    unit.unit.mHitPoints = -5;
    unit.complex.mExperience = 12;
    let (dead, _) = source.units_mut().insert(unit, false);
    source.units_mut().get_mut(dead).unwrap().unit.mComplexUnit = Some(dead);
    let mut orphan = UnitArchive::capture(&source).unwrap().encode().unwrap();
    *orphan.last_mut().unwrap() |= 32;
    assert!(UnitArchive::decode(&orphan).is_err());
    source.units_mut().get_mut(victim).unwrap().complex.mLastAttacker = Some(dead);
    source.units_mut().add_holder(dead);
    let mut bytes = UnitArchive::capture(&source).unwrap().encode().unwrap();
    assert_eq!(&bytes[..4], b"EEUD");
    *bytes.last_mut().unwrap() |= 32;
    let archive = UnitArchive::decode(&bytes).unwrap();
    let (mut replay, mut owner, _, upgrade) = content(true);
    owner.objects.upgrades.resize(92, 0);
    owner.objects.upgrades[91] = upgrade.unwrap().raw_u64();
    replay.set_player(seat(), owner);
    archive.install(&mut replay).unwrap();
    archive.restore(&mut replay).unwrap();
    let victim = SavedUnitId::from_parts(seat(), 2);
    let key = replay.units().get_by_saved(victim).unwrap().complex.mLastAttacker.unwrap();
    let ghost = replay.units().get(key).unwrap();
    assert_eq!(ghost.rts.mUnitID, attacker.raw());
    assert_eq!(ghost.reference_count, 1);
    assert!(!ghost.rts.mIsValid && ghost.tile_node == Some(Default::default()));
    assert_eq!(UnitLookup::Live.resolve_in(&replay, attacker.raw()), ghost.as_handle() as usize);
    assert!(replay.units().first_placed().is_none());
    assert!(replay.units().get_by_saved(attacker).is_none());
    assert_eq!(replay.player(seat()).unwrap().rts.mUnitCount, 2);
    UnitArchive::capture_roster(&replay).unwrap();
    assert_eq!(UnitArchive::capture(&replay).unwrap().encode().unwrap(), bytes);
    replay.units_mut().add_holder(key);
    assert!(UnitArchive::capture(&replay).is_err());
}

#[test]
fn collision_lists_rebind_in_order_and_repeated_restore_keeps_one_holder_per_edge() {
    fn fixture(reverse: bool) -> (World, UnitId, [UnitId; 2]) {
        let (mut world, [_, actor]) = roster(reverse, true);
        let peers = [7, 9].map(|n| {
            let mut unit = Box::new(Unit::new(true));
            let id = SavedUnitId::from_parts(seat(), n);
            unit.rts.mUnitID = id.raw();
            unit.rts.mPlayer = Some(seat());
            unit.rts.mObjectKind.mValue = EE_OBJECT_COMPLEX_UNIT;
            unit.unit.mUnitClass = Some(ClassId::new(5));
            let (key, _) = world.units_mut().insert(unit, false);
            world.units_mut().get_mut(key).unwrap().unit.mComplexUnit = Some(key);
            world.units_mut().register_saved_id(id, key);
            key
        });
        (world, actor, peers)
    }
    let (mut source, actor, peers) = fixture(false);
    for key in peers {
        let handle = source.units().handle_of(key).unwrap();
        source.units_mut().get_mut(actor).unwrap().add_contact_head(handle);
        source.units_mut().add_holder(key);
    }
    let bytes = UnitArchive::capture(&source).unwrap().encode().unwrap();
    assert_eq!(&bytes[..4], b"EEUF");
    let archive = UnitArchive::decode(&bytes).unwrap();
    let (mut target, other, [first, second]) = fixture(true);
    let expected = [second, first].map(|key| target.units().handle_of(key).unwrap());
    for _ in 0..2 {
        archive.restore(&mut target).unwrap();
        assert_eq!(target.units().get(other).unwrap().contacts(), expected);
        assert_eq!(UnitArchive::capture(&target).unwrap().encode().unwrap(), bytes);
    }
    let end = bytes.len();
    for bad in [2, 9, 99] {
        let mut corrupt = bytes.clone();
        corrupt[end - 4..].copy_from_slice(&SavedUnitId::from_parts(seat(), bad).raw().to_le_bytes());
        assert!(UnitArchive::decode(&corrupt).is_err());
    }
    assert!(UnitArchive::decode(&bytes[..end - 1]).is_err());
    source.units_mut().get_mut(actor).unwrap().clear_contacts();
    assert!(UnitArchive::capture(&source).is_err());
}

#[test]
fn behavior_slots_rebind_without_source_handles_and_reject_changed_content_before_install() {
    use ee_data::tables::{EeDataUnitBehaviorFields, SimulationData};
    use ee_sim::ids::BehaviorId;

    fn behavior(world: &mut World, handle: usize, can_flee: bool) {
        let mut data = SimulationData::default();
        let fields = EeDataUnitBehaviorFields {
            mCanFlee: can_flee,
            mCanTargetEnemies: true,
            mCanPursuePastInitialContactLOS: true,
            ..Default::default()
        };
        data.behaviors = vec![Some((handle, fields)), None, Some((handle + 1, fields))];
        world.install_data(data.into());
        world.unit_classes_mut().get_mut(ClassId::new(5)).unwrap().links.mBehavior = Some(BehaviorId::new(2));
    }

    let (mut source, [_, actor]) = roster(false, true);
    behavior(&mut source, 0x1234, true);
    source.units_mut().get_mut(actor).unwrap().complex.mBehavior = Some(BehaviorId::new(1));
    assert!(UnitArchive::capture(&source).is_err());
    let id = BehaviorId::new(0);
    source.units_mut().get_mut(actor).unwrap().complex.mBehavior = Some(id);
    let bytes = UnitArchive::capture(&source).unwrap().encode().unwrap();
    let archive = UnitArchive::decode(&bytes).unwrap();
    let mut bad = bytes.clone();
    *bad.last_mut().unwrap() |= 128;
    assert!(UnitArchive::decode(&bad).is_err());
    assert!(UnitArchive::decode(&bytes[..bytes.len() - 1]).is_err());

    let (mut fresh, mut owner, _, upgrade) = content(true);
    owner.objects.upgrades.resize(92, 0);
    owner.objects.upgrades[91] = upgrade.unwrap().raw_u64();
    fresh.set_player(seat(), owner);
    assert!(archive.install(&mut fresh).is_err());
    assert!(fresh.units().is_empty());
    behavior(&mut fresh, 0x5678, false);
    assert!(archive.install(&mut fresh).is_err());
    assert!(fresh.units().is_empty());
    behavior(&mut fresh, 0x5678, true);
    archive.install(&mut fresh).unwrap();
    let installed = fresh.units().get_by_saved(SavedUnitId::from_parts(seat(), 2)).unwrap();
    assert_eq!(installed.complex.mBehavior, Some(id));
    assert_eq!(fresh.data().behavior_handle(id.index()), 0x5678);
    assert_eq!(UnitArchive::capture(&fresh).unwrap().encode().unwrap(), bytes);

    let (mut target, [first, second]) = roster(true, true);
    target.units_mut().get_mut(first).unwrap().unit.mHitPoints = 3;
    behavior(&mut target, 0x9000, false);
    assert!(archive.restore(&mut target).is_err());
    assert_eq!(target.units().get(first).unwrap().unit.mHitPoints, 3);
    behavior(&mut target, 0x9000, true);
    archive.restore(&mut target).unwrap();
    assert_eq!(target.units().get(second).unwrap().complex.mBehavior, Some(id));
    assert_eq!(UnitArchive::capture(&target).unwrap().encode().unwrap(), bytes);
}

fn complex_roster(reverse: bool) -> (World, [UnitId; 3]) {
    let (mut world, mut player, class, _) = content_after(if reverse { 9 } else { 0 }, true);
    let order = if reverse { [3, 2, 1] } else { [1, 2, 3] };
    let mut keys = order.map(|seq| {
        let mut u = Box::new(Unit::new(true));
        let id = SavedUnitId::from_parts(seat(), seq);
        u.rts.mUnitID = id.raw();
        u.rts.mPlayer = Some(seat());
        u.rts.mIsValid = true;
        u.rts.mObjectKind.mValue = EE_OBJECT_COMPLEX_UNIT;
        u.unit.mUnitClass = Some(class);
        let (key, h) = world.units_mut().insert(u, false);
        world.units_mut().get_mut(key).unwrap().unit.mComplexUnit = Some(key);
        world.units_mut().register_saved_id(id, key);
        player.buckets[seq as usize].first = ee_sim::ids::UnitHandle::from_u64(h);
        player.buckets[seq as usize].count = 1;
        key
    });
    if reverse {
        keys.reverse();
    }
    for pair in keys.windows(2) {
        world.units_mut().get_mut(pair[0]).unwrap().rts.mNext = Some(pair[1]);
        world.units_mut().get_mut(pair[1]).unwrap().rts.mPrevious = Some(pair[0]);
    }
    player.objects.mFirstUnit = ee_sim::ids::UnitHandle::from_raw(world.units().handle_of(keys[0]).unwrap() as usize);
    player.objects.mLastUnit = ee_sim::ids::UnitHandle::from_raw(world.units().handle_of(keys[2]).unwrap() as usize);
    player.rts.mUnitCount = 3;
    world.set_player(seat(), player);
    (world, keys)
}

#[test]
fn compound_unit_chains_rebind_both_ways_and_retain_each_neighbor_once() {
    let (mut source, [middle, head, tail]) = complex_roster(false);
    for (a, b) in [(head, middle), (middle, tail)] {
        source.units_mut().get_mut(a).unwrap().complex.mNextPart = Some(b);
        source.units_mut().get_mut(b).unwrap().complex.mPreviousPart = Some(a);
        source.units_mut().add_holder(a).unwrap();
        source.units_mut().add_holder(b).unwrap();
    }
    assert!(UnitArchive::capture_player(&source, seat()).is_err());
    let bytes = UnitArchive::capture(&source).unwrap().encode().unwrap();
    assert_eq!(&bytes[..4], b"EEUL");
    let archive = UnitArchive::decode(&bytes).unwrap();
    let (mut fresh, owner, _, _) = content(true);
    fresh.set_player(seat(), owner);
    archive.install(&mut fresh).unwrap();
    assert_eq!(UnitArchive::capture(&fresh).unwrap().encode().unwrap(), bytes);
    let (mut target, [m, h, t]) = complex_roster(true);
    assert_ne!(m, middle);
    for _ in 0..2 {
        archive.restore(&mut target).unwrap();
        let units = target.units();
        assert_eq!(units.get(m).unwrap().complex.mNextPart, Some(t));
        assert_eq!(units.get(m).unwrap().complex.mPreviousPart, Some(h));
        assert_eq!(
            ee_sim::units::cu_inline::outermost_carrier(units, units.get(t).unwrap()).rts.mUnitID,
            units.get(h).unwrap().rts.mUnitID
        );
        assert_eq!([h, m, t].map(|id| units.holders(id)), [Some(2), Some(3), Some(2)]);
        assert_eq!(UnitArchive::capture(&target).unwrap().encode().unwrap(), bytes);
    }
    // Sorted edges are 1 -> 3 and 2 -> 1. Reject cycles, duplicate predecessors and missing parts.
    for bad in [2, 1, 99] {
        let mut corrupt = bytes.clone();
        let pos = bytes.len() - 12;
        corrupt[pos..pos + 4].copy_from_slice(&SavedUnitId::from_parts(seat(), bad).raw().to_le_bytes());
        assert!(UnitArchive::decode(&corrupt).is_err());
    }
    source.units_mut().release_holder(middle);
    assert!(UnitArchive::capture(&source).is_err());
    source.units_mut().add_holder(middle).unwrap();
    source.units_mut().get_mut(tail).unwrap().complex.mPreviousPart = None;
    assert!(UnitArchive::capture(&source).is_err());
}

#[test]
fn citizen_build_targets_preserve_slot_order_gaps_repeated_holders_and_shift() {
    let (mut source, [worker, a, b]) = complex_roster(false);
    let cx = &mut source.units_mut().get_mut(worker).unwrap().complex;
    cx.mHasShiftQueuedBuild = true;
    cx.mCitizenBuildQueue = vec![Some(b), None, Some(a), Some(b)];
    for key in [a, b, b] {
        source.units_mut().add_holder(key).unwrap();
    }
    assert!(UnitArchive::capture_player(&source, seat()).is_err());
    let bytes = UnitArchive::capture(&source).unwrap().encode().unwrap();
    assert_eq!(&bytes[..4], b"EEUM");
    let archive = UnitArchive::decode(&bytes).unwrap();
    let (mut fresh, owner, _, _) = content(true);
    fresh.set_player(seat(), owner);
    archive.install(&mut fresh).unwrap();
    assert_eq!(UnitArchive::capture(&fresh).unwrap().encode().unwrap(), bytes);

    let (mut target, [other, first, second]) = complex_roster(true);
    assert_ne!(worker, other);
    for _ in 0..2 {
        archive.restore(&mut target).unwrap();
        let units = target.units();
        let cx = &units.get(other).unwrap().complex;
        assert_eq!(cx.mCitizenBuildQueue, [Some(second), None, Some(first), Some(second)]);
        assert!(cx.mHasShiftQueuedBuild);
        assert_eq!(units.holders(first), Some(2));
        assert_eq!(units.holders(second), Some(3));
        assert_eq!(UnitArchive::capture(&target).unwrap().encode().unwrap(), bytes);
    }
    target.units_mut().get_mut(other).unwrap().complex.mCitizenBuildQueue.swap(0, 1);
    let prior = UnitArchive::capture(&target).unwrap();
    assert!(archive.restore(&mut target).is_err());
    assert_eq!(UnitArchive::capture(&target).unwrap(), prior);

    for (offset, raw) in
        [(4, SavedUnitId::from_parts(seat(), 99).raw()), (4, SavedUnitId::from_parts(seat(), 1).raw()), (20, u32::MAX)]
    {
        let mut corrupt = bytes.clone();
        let pos = bytes.len() - offset;
        corrupt[pos..pos + 4].copy_from_slice(&raw.to_le_bytes());
        assert!(UnitArchive::decode(&corrupt).is_err());
    }
    assert!(UnitArchive::decode(&bytes[..bytes.len() - 1]).is_err());
    source.units_mut().release_holder(b);
    assert!(UnitArchive::capture(&source).is_err());
}

#[test]
fn projectile_launches_rejoin_the_firing_unit_and_validate_the_original_class() {
    use ee_base::math::types::Ge3DPoint;
    use ee_sim::{unit_ids::EEUnitCategory, units::pm};

    const SHOT: ClassId = ClassId::new(289);
    const LAUNCHER: ClassId = ClassId::new(6);
    fn definitions(world: &mut World) {
        let mut shot = UnitClass::new();
        shot.fields.mCategory = EEUnitCategory::kUnitCategoryProjectile as u32;
        shot.fields.mIsComplex = 1;
        shot.fields.mIsProjectile = true;
        shot.fields.mAcceleration = 4.5;
        shot.links.mPhysicsModel = Some(pm::Kind::Projectile);
        world.unit_classes_mut().insert(SHOT, shot);
        let mut launcher = UnitClass::new();
        launcher.fields.mUnitType = 87;
        launcher.fields.mMissileDelayTime = 500;
        world.unit_classes_mut().insert(LAUNCHER, launcher);
    }
    fn fixture(reverse: bool) -> (World, [UnitId; 3]) {
        let (mut world, keys) = complex_roster(reverse);
        definitions(&mut world);
        for &key in &keys[..2] {
            world.units_mut().get_mut(key).unwrap().unit.mUnitClass = Some(SHOT);
        }
        (world, keys)
    }

    let (mut source, [a, b, owner]) = fixture(false);
    let start = Ge3DPoint::new(1.5, -3.5, 15.);
    for (key, time) in [(a, 73), (b, 90)] {
        let cx = &mut source.units_mut().get_mut(key).unwrap().complex;
        cx.mLauncherClass = Some(LAUNCHER);
        cx.mOwner = Some(owner);
        cx.mProjectileStart = start;
        cx.mFlightTime = time;
        source.units_mut().add_holder(owner).unwrap();
    }
    assert!(UnitArchive::capture_player(&source, seat()).is_err());
    let bytes = UnitArchive::capture(&source).unwrap().encode().unwrap();
    assert_eq!(&bytes[..4], b"EEUP");
    let archive = UnitArchive::decode(&bytes).unwrap();

    let (mut fresh, player, _, _) = content(true);
    fresh.set_player(seat(), player);
    definitions(&mut fresh);
    fresh.class_mut(LAUNCHER).unwrap().fields.mMissileDelayTime = 501;
    assert!(archive.install(&mut fresh).is_err());
    assert!(fresh.units().is_empty());
    fresh.class_mut(LAUNCHER).unwrap().fields.mMissileDelayTime = 500;
    archive.install(&mut fresh).unwrap();
    assert_eq!(UnitArchive::capture(&fresh).unwrap().encode().unwrap(), bytes);

    let (mut target, [shot, _, launcher]) = fixture(true);
    assert_ne!(owner, launcher);
    for _ in 0..2 {
        archive.restore(&mut target).unwrap();
        let cx = &target.units().get(shot).unwrap().complex;
        assert_eq!(cx.mOwner, Some(launcher));
        assert_eq!(cx.mLauncherClass, Some(LAUNCHER));
        assert_eq!(cx.mFlightTime, 73);
        assert_eq!(cx.mProjectileStart, start);
        assert_eq!(target.units().holders(launcher), Some(3));
        assert_eq!(UnitArchive::capture(&target).unwrap().encode().unwrap(), bytes);
        target.units_mut().get_mut(shot).unwrap().complex.mFlightTime = 100;
    }
    for (offset, raw) in [
        (4, SavedUnitId::from_parts(seat(), 2).raw()),
        (4, SavedUnitId::from_parts(seat(), 99).raw()),
        (8, f32::NAN.to_bits()),
    ] {
        let mut corrupt = bytes.clone();
        let pos = bytes.len() - offset;
        corrupt[pos..pos + 4].copy_from_slice(&raw.to_le_bytes());
        assert!(UnitArchive::decode(&corrupt).is_err());
    }
    source.units_mut().release_holder(owner);
    assert!(UnitArchive::capture(&source).is_err());
}

#[test]
fn growth_links_rebind_stale_parent_lists_and_charge_each_slot() {
    let (mut source, [young, old, parent]) = complex_roster(false);
    let units = source.units_mut();
    // Reparenting leaves the old parent's list intact. Repeated holds also
    // append slots, while the child retains only its current parent.
    units.get_mut(young).unwrap().complex.mHolder = Some(parent);
    units.get_mut(old).unwrap().complex.mHeldUnits = vec![Some(young)];
    units.get_mut(parent).unwrap().complex.mHeldUnits = vec![Some(young), Some(old), Some(young)];
    for id in [parent, young, young, old, young] {
        units.add_holder(id).unwrap();
    }
    assert!(UnitArchive::capture_player(&source, seat()).is_err());
    let bytes = UnitArchive::capture(&source).unwrap().encode().unwrap();
    assert_eq!(&bytes[..4], b"EEUR");
    let archive = UnitArchive::decode(&bytes).unwrap();
    let (mut fresh, owner, _, _) = content(true);
    fresh.set_player(seat(), owner);
    archive.install(&mut fresh).unwrap();
    assert_eq!(UnitArchive::capture(&fresh).unwrap().encode().unwrap(), bytes);

    let (mut target, [child, former, current]) = complex_roster(true);
    assert_ne!(child, young);
    let clear = UnitArchive::capture(&target).unwrap();
    let units = target.units_mut();
    units.get_mut(child).unwrap().complex.mHolder = Some(former);
    units.get_mut(former).unwrap().complex.mHeldUnits = vec![Some(child)];
    units.add_holder(former).unwrap();
    units.add_holder(child).unwrap();
    let before = UnitArchive::capture(&target).unwrap();
    for _ in 0..2 {
        archive.restore(&mut target).unwrap();
        let units = target.units();
        assert_eq!(units.get(child).unwrap().complex.mHolder, Some(current));
        assert_eq!(units.get(former).unwrap().complex.mHeldUnits, [Some(child)]);
        assert_eq!(units.get(current).unwrap().complex.mHeldUnits, [Some(child), Some(former), Some(child)]);
        assert_eq!([child, former, current].map(|id| units.holders(id)), [Some(4), Some(2), Some(2)]);
        assert_eq!(UnitArchive::capture(&target).unwrap().encode().unwrap(), bytes);
    }
    before.restore(&mut target).unwrap();
    assert_eq!(UnitArchive::capture(&target).unwrap(), before);
    clear.restore(&mut target).unwrap();
    assert_eq!(UnitArchive::capture(&target).unwrap(), clear);
    assert_eq!([child, former, current].map(|id| target.units().holders(id)), [Some(1); 3]);

    // Count, parent, second owner, child, parent cycle, and final slot count.
    let start = bytes.len() - 56;
    let raw = |seq| SavedUnitId::from_parts(seat(), seq).raw();
    for (offset, value) in [(0, 4), (8, raw(99)), (16, raw(1)), (28, raw(2)), (36, raw(1)), (40, u32::MAX)] {
        let mut bad = bytes.clone();
        bad[start + offset..start + offset + 4].copy_from_slice(&value.to_le_bytes());
        assert!(UnitArchive::decode(&bad).is_err());
    }
    assert!(UnitArchive::decode(&bytes[..bytes.len() - 1]).is_err());
    source.units_mut().release_holder(young);
    assert!(UnitArchive::capture(&source).is_err());
    source.units_mut().add_holder(young).unwrap();
    source.units_mut().get_mut(old).unwrap().complex.mHeldUnits[0] = None;
    assert!(UnitArchive::capture(&source).is_err());
}

#[test]
fn airport_controller_rebinds_queues_and_keeps_cargo_weight_separate_from_holders() {
    use ee_sim::{
        unit_ids::EEUnitCategory,
        units::{
            atc::{Item, Slot},
            group::EE_MOVEMENT_AIR,
        },
    };
    const BASE: ClassId = ClassId::new(5);
    const PLANE: ClassId = ClassId::new(6);
    fn setup(w: &mut World, used: i32) -> ee_sim::ids::AtcId {
        let base = &mut w.class_mut(BASE).unwrap().fields;
        base.mCategory = EEUnitCategory::kUnitCategoryBuilding as u32;
        base.mAirTrafficType = 1;
        base.mTransportCapacity = 5;
        let mut plane = UnitClass::new();
        plane.fields.mCategory = EEUnitCategory::kUnitCategoryAirplane as u32;
        plane.fields.mIsComplex = 1;
        plane.fields.mUnitType = 92;
        plane.fields.mDomains = EE_MOVEMENT_AIR;
        plane.fields.mAirTrafficType = 1;
        plane.fields.mWeight = 2;
        w.unit_classes_mut().insert(PLANE, plane);
        let id = w.atcs_mut().insert(Default::default());
        w.player_mut(seat()).unwrap().objects.mAirTraffic[0] = Some(id);
        w.atcs_mut().get_mut(id).unwrap().used_cargo = used;
        id
    }
    let (mut empty, _) = complex_roster(false);
    let idle = setup(&mut empty, 1);
    assert!(UnitArchive::capture(&empty).is_err());
    empty.atcs_mut().get_mut(idle).unwrap().used_cargo = 0;
    let archive = UnitArchive::capture(&empty).unwrap();
    let (mut target, player, _, _) = content(true);
    target.set_player(seat(), player);
    setup(&mut target, 1);
    assert!(archive.install(&mut target).is_err());
    assert!(target.units().is_empty());

    let (mut source, [base, arrival, departure]) = complex_roster(false);
    let key = setup(&mut source, 4);
    for id in [arrival, departure] {
        source.units_mut().get_mut(id).unwrap().unit.mUnitClass = Some(PLANE);
    }
    let slot = Slot {
        airport: base.into(),
        landing: [Item::new(arrival, 1)].into(),
        takeoff: [Item::new(departure, 7)].into(),
    };
    let control = source.atcs_mut().get_mut(key).unwrap();
    control.slots.push(slot);
    control.max_cargo = 5;
    for id in [base, arrival, departure] {
        source.units_mut().add_holder(id).unwrap();
    }
    assert!(UnitArchive::capture_player(&source, seat()).is_err());
    let bytes = UnitArchive::capture(&source).unwrap().encode().unwrap();
    assert_eq!(&bytes[..4], b"EEUV");
    let archive = UnitArchive::decode(&bytes).unwrap();
    let (mut dest, player, _, _) = content(true);
    dest.set_player(seat(), player);
    dest.atcs_mut().insert(Default::default());
    let control = setup(&mut dest, 0);
    assert_ne!(control, key);
    dest.class_mut(BASE).unwrap().fields.mTransportCapacity = 6;
    assert!(archive.install(&mut dest).is_err());
    assert!(dest.units().is_empty());
    dest.class_mut(BASE).unwrap().fields.mTransportCapacity = 5;
    archive.install(&mut dest).unwrap();
    archive.restore(&mut dest).unwrap();
    let traffic = dest.atcs().get(control).unwrap();
    assert_eq!((traffic.max_cargo, traffic.used_cargo), (5, 4));
    let slot = &traffic.slots[0];
    for (n, unit) in [(1, slot.airport), (2, slot.landing[0].unit), (3, slot.takeoff[0].unit)] {
        let id = dest.units().id_by_saved(SavedUnitId::from_parts(seat(), n)).unwrap();
        assert_eq!(unit.live(), Some(id));
        assert_eq!(dest.units().holders(id), Some(2));
    }
    assert_eq!(slot.takeoff[0].kind, 7);
    assert_eq!(UnitArchive::capture(&dest).unwrap().encode().unwrap(), bytes);
    let mut bad = bytes.clone();
    let n = bad.len();
    bad[n - 4..].copy_from_slice(&1u32.to_le_bytes());
    assert!(UnitArchive::decode(&bad).is_err());
    source.units_mut().release_holder(base);
    assert!(UnitArchive::capture(&source).is_err());
}

#[test]
fn retained_dying_units_remain_readable_after_install() {
    let (mut source, [_, key]) = placed();
    let id = SavedUnitId::new(source.units().get(key).unwrap().rts.mUnitID);
    assert!(source.units_mut().mark_dying(key));
    let bytes = UnitArchive::capture(&source).unwrap().encode().unwrap();
    assert!(bytes.starts_with(b"EUDY"));
    let archive = UnitArchive::decode(&bytes).unwrap();
    let (mut live, _) = placed();
    assert!(archive.restore(&mut live).is_err());
    let (mut fresh, mut owner, _, stats) = content(true);
    owner.objects.upgrades.resize(92, 0);
    owner.objects.upgrades[91] = stats.unwrap().raw_u64();
    fresh.set_player(seat(), owner);
    terrain(&mut fresh);
    archive.install(&mut fresh).unwrap();
    let restored = fresh.units().id_by_saved(id).unwrap();
    assert_eq!(fresh.units().life(restored), Some(ee_sim::world::UnitLife::Dying));
    assert_eq!(fresh.units().holders(restored), source.units().holders(key));
    assert_eq!(UnitArchive::capture(&fresh).unwrap().encode().unwrap(), bytes);
    let mut invalid = bytes;
    let end = invalid.len();
    invalid[end - 4..].copy_from_slice(&u32::MAX.to_le_bytes());
    assert_eq!(UnitArchive::decode(&invalid).err(), Some("unknown dying unit"));
}

#[test]
fn retired_projectile_and_tree_keep_only_activity_and_resource_references() {
    use ee_sim::{
        app::active::update_active_units,
        ids::{ActionHandle, TilePos},
        unit_ids::{EEUnitActionID::kActionDead, EEUnitCategory},
        units::{ffi::UnitLookup, pm, script},
        world::game_hooks::WorldStore,
    };
    const TREE: ClassId = ClassId::new(342);
    const SHOT: ClassId = ClassId::new(289);
    fn classes(w: &mut World) {
        for (id, category, complex) in [
            (TREE, EEUnitCategory::kUnitCategoryResource, false),
            (SHOT, EEUnitCategory::kUnitCategoryProjectile, true),
        ] {
            let mut class = UnitClass::new();
            class.fields.mCategory = category as u32;
            class.fields.mUnitType = id.raw() as u32;
            class.fields.mIsComplex = i32::from(complex);
            if complex {
                let mut commands = Box::<script::Script>::default();
                commands.actions.insert(kActionDead as i32, Box::new(script::Action::new(kActionDead as u32)));
                class.links.mAIScript = commands.install(w, b"spent projectile");
                class.links.mPhysicsModel = Some(pm::Kind::Projectile);
            }
            w.unit_classes_mut().insert(id, class);
        }
    }
    let (mut source, [_, worker]) = roster(false, true);
    classes(&mut source);
    let tree = SavedUnitId::from_parts(seat(), 7);
    let shot = SavedUnitId::from_parts(seat(), 8);
    for (saved, class, complex) in [(tree, TREE, false), (shot, SHOT, true)] {
        let mut unit = Box::new(Unit::new(complex));
        unit.rts.mUnitID = saved.raw();
        unit.rts.mPlayer = Some(seat());
        unit.rts.mObjectKind.mValue = if complex { EE_OBJECT_COMPLEX_UNIT } else { EE_OBJECT_UNIT };
        unit.rts.mTileX = 2;
        unit.rts.mTileY = 1;
        unit.unit.mUnitClass = Some(class);
        if complex {
            unit.complex.mCommand =
                ActionHandle::from_u64(script::class_action(&source, source.class(SHOT).unwrap(), kActionDead as i32));
        }
        let (key, _) = source.units_mut().insert(unit, false);
        if complex {
            source.units_mut().get_mut(key).unwrap().unit.mComplexUnit = Some(key);
        } else {
            source.units_mut().get_mut(worker).unwrap().complex.mLastResource = Some(key);
            source.units_mut().add_holder(key);
        }
    }
    // Only a load can register a lookup-only ID. Both IDs were removed
    // from the player list, with the shot still awaiting deactivation.
    let mut bytes = b"EEUXEEU5".to_vec();
    let body = UnitArchive::capture(&source).unwrap().encode().unwrap();
    assert_eq!(&body[..4], b"EEU2");
    bytes.extend(body);
    for word in [1, shot.raw(), 0, 1, shot.raw(), 2, tree.raw(), shot.raw()] {
        bytes.extend(word.to_le_bytes());
    }
    let archive = UnitArchive::decode(&bytes).unwrap();
    let mut bad = bytes.clone();
    let last = bad.len() - 4;
    bad[last..].copy_from_slice(&tree.raw().to_le_bytes());
    assert!(UnitArchive::decode(&bad).is_err());
    let (mut target, mut owner, _, upgrade) = content(true);
    classes(&mut target);
    owner.objects.upgrades.resize(92, 0);
    owner.objects.upgrades[91] = upgrade.unwrap().raw_u64();
    target.set_player(seat(), owner);
    assert!(archive.install(&mut target).is_err());
    assert!(target.units().is_empty());
    terrain(&mut target);
    archive.install(&mut target).unwrap();
    archive.restore(&mut target).unwrap();
    for (id, count, complex) in [(tree, 1, false), (shot, 3, true)] {
        let handle = UnitLookup::Live.resolve_in(&target, id.raw());
        let unit = target.units().get_by_handle(handle as u64).unwrap();
        assert_eq!(unit.reference_count, count);
        if complex {
            assert_eq!(script::registered_command(&target, unit.complex.mCommand), Some(kActionDead as u32));
        }
        assert_eq!(unit.rts.mTile, Some(TilePos::new(2, 1)));
        assert!(unit.rts.mIsQueuedForDelete && !unit.rts.mIsValid);
        assert_eq!(unit.tile_node.is_some(), complex);
        assert!(target.units().id_by_saved(id).is_none());
    }
    assert!(target.units().first_placed().is_none());
    assert!(target.map().unwrap().tile(2, 1).unwrap().is_units_empty());
    assert_eq!(UnitArchive::capture(&target).unwrap().encode().unwrap(), bytes);
    let store = WorldStore::new(target);
    store.update(|sim_world| update_active_units(&store, sim_world));
    store.inspect(|world| {
        assert_eq!(UnitLookup::Live.resolve_in(world, shot.raw()), 0);
        assert_ne!(UnitLookup::Live.resolve_in(world, tree.raw()), 0);
    });
}

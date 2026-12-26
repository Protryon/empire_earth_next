//! A preinstalled match owns the roster and the units. Only supported unit
//! properties and stable identities cross the checkpoint boundary.
use ee_data::known;
use ee_sim::game_ids::ResourceType;
use ee_sim::unit_ids::{Domains, EEUnitCategory};
use ee_sim::{
    ids::{ClassId, PlayerId, SavedUnitId, StatsHandle, UnitId},
    units::{kinds::ObjectKind, tick_driver::offline::UnitArchive},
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
    player.rts.player_id = PlayerId::new(2).unwrap();
    let class_id = ClassId::new(5);
    let mut class = UnitClass::new();
    class.fields.unit_type = ClassId::new(91);
    class.fields.is_complex = i32::from(complex);
    world.unit_classes_mut().insert(class_id, class);
    let mut stats = UnitClassUpgrade::new(Some(class_id));
    stats.fields.max_hit_points = 100_000_000;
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
        u.rts.object_kind = if idle { ObjectKind::ComplexUnit } else { ObjectKind::Unit };
        let id = SavedUnitId::from_parts(seat(), seq);
        u.rts.unit_id = id.raw();
        u.rts.player = Some(seat());
        u.unit.hit_points = 10;
        if seq == 2 {
            u.unit.unit_class = Some(class_id);
            u.unit.stats = upgrade;
        }
        let (key, h) = world.units_mut().insert(u, false);
        if idle {
            world.units_mut().get_mut(key).unwrap().unit.complex_unit = Some(key);
        }
        player.buckets[seq as usize].first = Some(h);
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
    world.units_mut().get_mut(a).unwrap().rts.next = Some(b);
    world.units_mut().get_mut(b).unwrap().rts.previous = Some(a);
    player.objects.first_unit = world.units().key_of(a);
    player.objects.last_unit = world.units().key_of(b);
    player.rts.unit_count = 2;
    world.set_player(seat(), player);
    (world, keys)
}

#[test]
fn properties_rebind_by_saved_id_without_moving_the_destination_roster() {
    let (mut source, [first, second]) = installed(false);
    source.units_mut().get_mut(first).unwrap().unit.hit_points = 7;
    let actor = source.units_mut().get_mut(second).unwrap();
    actor.rts.tile_xy = Some([37, 12]);
    actor.rts.is_valid = true;
    actor.unit.hit_points = 67_108_865;
    actor.unit.resource_type = ResourceType::STONE;
    actor.unit.resource_amount = 19;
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
    let handle = target.units().key_of(b);
    let stats = target.units().get(b).unwrap().unit.stats;
    assert_ne!(stats, source.units().get(second).unwrap().unit.stats);
    saved.restore(&mut target).unwrap();
    assert_eq!(target.units().get(a).unwrap().unit.hit_points, 7);
    let restored = target.units().get(b).unwrap();
    assert_eq!(restored.unit.hit_points, 67_108_865);
    assert_eq!(restored.rts.previous, Some(a));
    assert_eq!(restored.unit.stats, stats);
    assert_eq!(target.units().key_of(b), handle);
    assert_eq!(restored.physical_model.location.m[2][3], -3.);
    assert_eq!(UnitArchive::capture(&target).unwrap().encode().unwrap(), bytes);
}

#[test]
fn a_complete_classless_opponent_seat_can_resume_in_a_mixed_match() {
    let (mut world, [a, b]) = installed(false);
    world.units_mut().remove(b).unwrap();
    world.units_mut().get_mut(a).unwrap().rts.next = None;
    let player = world.player_mut(seat()).unwrap();
    player.objects.last_unit = player.objects.first_unit;
    player.buckets[2] = Default::default();
    player.rts.unit_count = 0;
    let mut other = Box::new(Unit::new(true));
    other.rts.object_kind = ObjectKind::ComplexUnit;
    other.rts.player = PlayerId::new(1);
    other.rts.unit_id = 0x0100_0001;
    let key = world.units_mut().insert(other, false).0;
    assert!(UnitArchive::capture(&world).is_err());
    let bytes = UnitArchive::capture_player(&world, seat()).unwrap().encode().unwrap();
    let saved = UnitArchive::decode(&bytes).unwrap();
    assert_eq!(saved.player(), Some(seat()));
    world.units_mut().get_mut(a).unwrap().unit.hit_points = 1;
    world.units_mut().get_mut(key).unwrap().unit.hit_points = 80;
    saved.restore(&mut world).unwrap();
    assert_eq!(world.units().get(a).unwrap().unit.hit_points, 10);
    assert_eq!(world.units().get(key).unwrap().unit.hit_points, 80);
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
    target.units_mut().get_mut(a).unwrap().unit.hit_points = 3;
    target.class_mut(ClassId::new(5)).unwrap().fields.unit_type = ClassId::new(93);
    assert!(archive.restore(&mut target).is_err());
    assert_eq!(target.units().get(a).unwrap().unit.hit_points, 3);
    target.units_mut().get_mut(b).unwrap().rts.player = PlayerId::new(1);
    assert!(UnitArchive::capture_player(&target, seat()).is_err());
    target.units_mut().get_mut(b).unwrap().rts.player = Some(seat());
    target.units_mut().get_mut(b).unwrap().rts.unit_id = 0x0200_0001;
    assert!(UnitArchive::capture(&target).is_err());
}

#[test]
fn unsupported_links_and_nonfinite_transforms_are_rejected() {
    let (mut world, [a, _]) = installed(false);
    world.units_mut().get_mut(a).unwrap().unit.complex_unit = Some(a);
    assert!(UnitArchive::capture(&world).is_err());
    let u = world.units_mut().get_mut(a).unwrap();
    u.unit.complex_unit = None;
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
    u.unit.hit_points = 67_108_865;
    u.complex.last_hit_points = 67_108_866;
    u.complex.power = 9;
    u.complex.regeneration_timer = 42;
    u.complex.power_regen_timer = 43;
    u.complex.reload_timer = 120;
    u.complex.target_search_timer = 40;
    u.complex.heal_search_timer = 0.25;
    u.complex.wake_timer = -1;
    u.complex.work_timer = 13;
    u.complex.next_trigger_time = u32::MAX;
    u.complex.times_updated = 92;
    u.complex.is_built = true;
    u.complex.is_commandable = true;
    u.complex.is_paid_for = true;
    let bytes = UnitArchive::capture(&source).unwrap().encode().unwrap();
    assert_eq!(&bytes[..4], b"EEU2");
    let archive = UnitArchive::decode(&bytes).unwrap();
    let (mut target, [first, new]) = roster(true, true);
    assert_ne!(old, new);
    archive.restore(&mut target).unwrap();
    let unit = target.units().get(new).unwrap();
    assert_eq!(unit.unit.complex_unit, Some(new));
    assert_eq!(unit.rts.previous, Some(first));
    assert_eq!(unit.rts.player, Some(seat()));
    assert_eq!(unit.unit.hit_points, 67_108_865);
    assert_eq!(target.units().id_by_saved(SavedUnitId::from_parts(seat(), 2)), Some(new));
    assert_eq!(unit.complex, source.units().get(old).unwrap().complex);
    assert_eq!(countdown(i64::from(unit.complex.reload_timer), 50), Some(70));
    assert_eq!(heal_countdown(unit.complex.heal_search_timer, 125.), Some(0.125));
    assert_eq!(UnitArchive::capture(&target).unwrap().encode().unwrap(), bytes);
    let mut damaged = bytes;
    // A unit cannot be both an ambient actor and a land worker.
    *damaged.last_mut().unwrap() |= 0x60;
    assert!(UnitArchive::decode(&damaged).is_err());
    damaged.pop();
    assert!(UnitArchive::decode(&damaged).is_err());
}

#[test]
fn unit_color_survives_a_calamity_without_an_active_tint_flag() {
    let (mut source, [_, old]) = roster(false, true);
    let cx = &mut source.units_mut().get_mut(old).unwrap().complex;
    [cx.color.red, cx.color.green, cx.color.blue] = [0.2, -0.0, 1.0];
    let bytes = UnitArchive::capture(&source).unwrap().encode().unwrap();
    let (mut target, [_, new]) = roster(true, true);
    UnitArchive::decode(&bytes).unwrap().restore(&mut target).unwrap();
    let restored = &target.units().get(new).unwrap().complex;
    assert!(!restored.is_tinted);
    assert_eq!(
        [restored.color.red, restored.color.green, restored.color.blue].map(f32::to_bits),
        [0.2, -0.0, 1.0].map(f32::to_bits)
    );
    assert_eq!(UnitArchive::capture(&target).unwrap().encode().unwrap(), bytes);
    source.units_mut().get_mut(old).unwrap().complex.color.blue = f32::INFINITY;
    assert!(UnitArchive::capture(&source).is_err());
}

#[test]
fn active_state_and_changed_registration_reject_the_whole_restore() {
    let (source, _) = roster(false, true);
    let archive = UnitArchive::capture_player(&source, seat()).unwrap();
    let (mut ordinary, _) = installed(false);
    assert!(archive.restore(&mut ordinary).is_err());
    let (mut target, [first, key]) = roster(true, true);
    target.units_mut().get_mut(first).unwrap().unit.hit_points = 3;
    let goal = target.goals_mut().alloc(ee_sim::unit_ids::EEUnitGoalKind::kGoalBuildRepair, true, 123);
    target.units_mut().get_mut(key).unwrap().complex.active_goal = Some(goal);
    assert!(UnitArchive::capture(&target).is_err());
    assert!(archive.restore(&mut target).is_err());
    let cx = &mut target.units_mut().get_mut(key).unwrap().complex;
    cx.active_goal = None;
    cx.num_path_requests = 1;
    assert!(UnitArchive::capture(&target).is_err());
    let cx = &mut target.units_mut().get_mut(key).unwrap().complex;
    cx.num_path_requests = 0;
    cx.heal_search_timer = f32::INFINITY;
    assert!(UnitArchive::capture(&target).is_err());
    target.units_mut().get_mut(key).unwrap().complex.heal_search_timer = 0.;
    target.units_mut().unregister_saved_id(SavedUnitId::from_parts(seat(), 2), key);
    assert!(archive.restore(&mut target).is_err());
    assert_eq!(target.units().get(first).unwrap().unit.hit_points, 3);
}

fn terrain(world: &mut World) {
    let mut map = Box::new(ee_sim::world::Map::new(1.));
    map.rts.size = 4;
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
    use ee_sim::{ids::TilePos, units::placement::link_in};
    let (mut world, keys) = roster(false, true);
    if tiles.contains(&true) {
        terrain(&mut world);
    }
    let mut after = ee_sim::world::unit::Before::Head;
    for (key, tiled) in keys.into_iter().zip(tiles) {
        let u = world.units_mut().get_mut(key).unwrap();
        u.rts.is_valid = true;
        u.rts.tile = tiled.then_some(TilePos::new(2, 1));
        u.rts.tile_xy = Some([2, 1]);
        u.rts.tile_node = Some(key);
        u.tile_node = Some(Default::default());
        let handle = u.key().unwrap();
        let complex = u.is_complex_alloc();
        let linked = handle;
        link_in(&mut world, linked, after);
        after = ee_sim::world::unit::Before::Unit(linked);
        if !tiled {
            continue;
        }
        world.units_mut().add_holder(key);
        let map = world.map_mut().unwrap();
        map.tile_mut(2, 1).unwrap().add_unit_raw(handle);
        map.unit_regions_mut().unwrap().add(1, 0, if complex { Some(handle) } else { None });
    }
    world.units_mut().get_mut(keys[1]).unwrap().complex.reload_timer = 472;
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
    let first = target.units().key_of(a).unwrap();
    let second = target.units().key_of(b).unwrap();
    assert_eq!(target.units().first_placed().unwrap().key(), Some(first));
    assert_eq!(target.units().get(a).unwrap().tile_node.unwrap().next, Some(second));
    assert_eq!(target.units().get(b).unwrap().tile_node.unwrap().prev, Some(ee_sim::world::unit::Before::Unit(first)));
    assert_eq!(target.units().get(b).unwrap().complex.reload_timer, 472);
    let map = target.map().unwrap();
    assert_eq!(map.tile(2, 1).unwrap().units(), &[second, first]);
    assert_eq!(map.unit_regions_ref().unwrap().region(1, 0).unwrap().as_slice(), &[None, Some(second)]);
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
        class.fields.category = EEUnitCategory::kUnitCategoryBuilding;
        class.fields.tile_size = width;
    }

    let (mut source, [_, key]) = placed();
    building(&mut source, 2);
    let handle = source.units().key_of(key).unwrap();
    // The class square fits in a single large region. Existing EEU3
    // records for this case must still restore and re-save unchanged.
    let map = source.map_mut().unwrap();
    map.init_unit_regions(1, 4);
    let regions = map.unit_regions_mut().unwrap();
    regions.add(0, 0, None);
    regions.add(0, 0, Some(handle));
    let single = UnitArchive::capture(&source).unwrap().encode().unwrap();
    assert_eq!(&single[..4], b"EEU3");
    UnitArchive::decode(&single).unwrap().restore(&mut source).unwrap();
    assert_eq!(UnitArchive::capture(&source).unwrap().encode().unwrap(), single);

    let map = source.map_mut().unwrap();
    map.init_unit_regions(2, 2);
    let regions = map.unit_regions_mut().unwrap();
    regions.add(1, 0, None);
    regions.add(1, 0, Some(handle));
    // At (2,1) the class square reaches region (1,1), even though
    // only the origin tile exists. The model is not the tile anchor.
    let unit = source.units_mut().get_mut(key).unwrap();
    unit.physical_model.location.m[1][3] = 2.25;
    assert!(UnitArchive::capture(&source).is_err());
    source.map_mut().unwrap().unit_regions_mut().unwrap().add(1, 1, Some(handle));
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
    assert_eq!(table.region(1, 0).unwrap().as_slice(), &[None, unit.key()]);
    assert_eq!(table.region(1, 1).unwrap().as_slice(), &[unit.key()]);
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
    target.units_mut().get_mut(first).unwrap().unit.hit_points = 2;
    assert!(saved.restore(&mut target).is_err());
    terrain(&mut target);
    target.map_mut().unwrap().set_grid_slot(2, 1, None);
    assert!(saved.restore(&mut target).is_err());
    assert_eq!(target.units().get(first).unwrap().unit.hit_points, 2);
    assert!(target.units().first_placed().is_none());
    assert_eq!(target.units().holders(first), Some(1));

    let second = source.units().key_of(b).unwrap();
    source.map_mut().unwrap().tile_mut(2, 1).unwrap().add_unit_raw(second);
    assert!(UnitArchive::capture(&source).is_err());
    source.map_mut().unwrap().tile_mut(2, 1).unwrap().remove_unit_raw(second);
    source.units_mut().get_mut(b).unwrap().tile_node.as_mut().unwrap().next = source.units().key_of(a);
    assert!(UnitArchive::capture(&source).is_err());
}

#[test]
fn install_rebuilds_placed_units_without_a_preallocated_unit_list() {
    let (source, _) = placed();
    let bytes = UnitArchive::capture(&source).unwrap().encode().unwrap();
    let archive = UnitArchive::decode(&bytes).unwrap();
    let (mut target, mut player, _, upgrade) = content(true);
    player.objects.upgrades.resize(92, None);
    player.objects.upgrades[91] = Some(upgrade.unwrap());
    target.set_player(seat(), player);
    assert!(archive.install(&mut target).is_err());
    assert_eq!(target.units().entries().count(), 0);
    terrain(&mut target);
    archive.install(&mut target).unwrap();
    assert_eq!(target.player(seat()).unwrap().rts.unit_count, 2);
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
    owner.objects.upgrades.resize(92, None);
    owner.objects.upgrades[91] = Some(upgrade.unwrap());
    target.set_player(seat(), owner);
    archive.install(&mut target).unwrap();
    assert!(target.map().is_none());
    let first = target.units().first_placed().unwrap();
    assert_eq!(first.rts.unit_id, SavedUnitId::from_parts(seat(), 1).raw());
    let second = target.units().get_by_handle(first.tile_node.unwrap().next).unwrap();
    assert_eq!(second.complex.reload_timer, 472);
    for actor in [first, second] {
        assert!(actor.rts.tile.is_none());
        assert!(actor.rts.tile_node.is_some());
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
    let handle = target.units().key_of(second).unwrap();
    assert_eq!(target.units().get(first).unwrap().tile_node.unwrap().next, Some(handle));
    assert!(target.units().get(first).unwrap().rts.tile.is_none());
    assert_eq!(target.units().holders(first), Some(1));
    assert_eq!(target.units().holders(second), Some(2));
    let map = target.map().unwrap();
    assert_eq!(map.tile(2, 1).unwrap().units(), &[handle]);
    assert_eq!(map.unit_regions_ref().unwrap().region(1, 0).unwrap().as_slice(), &[Some(handle)]);
    assert_eq!(UnitArchive::capture(&target).unwrap().encode().unwrap(), bytes);
    let actor = source.units().key_of(a).unwrap();
    source.map_mut().unwrap().tile_mut(2, 1).unwrap().add_unit_raw(actor);
    assert!(UnitArchive::capture(&source).is_err());
    source.map_mut().unwrap().tile_mut(2, 1).unwrap().remove_unit_raw(actor);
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
        world.player_mut(seat()).unwrap().objects.technologies = Some(tree);
        let epoch = world.tech_mut().prepare_epoch(tree, 0);
        let citizen = world.tech_mut().prepare_node(epoch);
        world.tech_mut().node_data_mut(citizen).unwrap().fields.id = known::tech::CITIZEN;
        world.tech_mut().index_database_node(epoch, 0, citizen);
        world
    };
    let mut source = empty(0);
    let mut u = Box::new(Unit::new(false));
    u.rts.player = Some(seat());
    u.rts.object_kind = ObjectKind::Unit;
    u.rts.unit_id = id.raw();
    let (key, handle) = source.units_mut().insert(u, false);
    let owner = source.player_key(seat());
    let store = WorldStore::new(source);
    with_ref(&refs_of(&store, owner).unwrap(), |p| {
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
    let live = UnitLookup::Live.resolve_in(&target, id.raw());
    assert!(live.is_some() && live != Some(handle));
    assert_eq!(target.units().get_by_saved(id).unwrap().key(), live);
    assert!(target.units().get_by_handle(live).unwrap().rts.in_unit_store);
    assert_eq!(UnitArchive::capture(&target).unwrap().encode().unwrap(), bytes);
}

#[test]
fn roster_only_excludes_detached_objects_but_never_drops_a_member() {
    let (mut source, _) = installed(false);
    let mut external = Box::new(Unit::new(false));
    external.rts.unit_id = 99;
    external.rts.player = Some(seat());
    let (key, _) = source.units_mut().insert(external, false);
    assert!(UnitArchive::capture(&source).is_err());
    let bytes = UnitArchive::capture_roster(&source).unwrap().encode().unwrap();
    let (mut target, mut player, _, upgrade) = content(false);
    player.objects.upgrades.resize(92, None);
    player.objects.upgrades[91] = Some(upgrade.unwrap());
    target.set_player(seat(), player);
    let mut other = Box::new(Unit::new(false));
    other.rts.unit_id = 88;
    let (local, _) = target.units_mut().insert(other, false);
    UnitArchive::decode(&bytes).unwrap().install(&mut target).unwrap();
    assert_eq!(target.units().get(local).unwrap().rts.unit_id, 88);
    assert_eq!(UnitArchive::capture_roster(&target).unwrap().encode().unwrap(), bytes);
    source.units_mut().get_mut(key).unwrap().rts.is_valid = true;
    assert!(UnitArchive::capture_roster(&source).is_err());
    source.units_mut().get_mut(key).unwrap().rts.is_valid = false;
    source.player_mut(seat()).unwrap().rts.unit_count += 1;
    assert!(UnitArchive::capture_roster(&source).is_err());
}

#[test]
fn complex_status_follows_saved_ids_and_rejects_corrupt_values() {
    for opening in [0.375_f32, -0.] {
        let (mut source, [_, old]) = roster(false, true);
        let cx = &mut source.units_mut().get_mut(old).unwrap().complex;
        cx.open_fraction = opening;
        cx.gate_direction = 3;
        cx.is_disabled = true;
        cx.disabled_reason = Some(ee_data::known::calamity::TELEPORT);
        cx.is_tinted = true;
        cx.experience = 137;
        let bytes = UnitArchive::capture(&source).unwrap().encode().unwrap();
        assert_eq!(&bytes[..4], b"EEUD");
        let (mut target, [_, new]) = roster(true, true);
        UnitArchive::decode(&bytes).unwrap().restore(&mut target).unwrap();
        let restored = &target.units().get(new).unwrap().complex;
        assert_eq!(restored.open_fraction.to_bits(), opening.to_bits());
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
        source.units_mut().get_mut(old).unwrap().complex.open_fraction = f32::INFINITY;
        assert!(UnitArchive::capture(&source).is_err());
    }
}

#[test]
fn morale_calamity_and_concealment_require_canonical_nonempty_extensions() {
    let (mut source, [_, old]) = roster(false, true);
    let cx = &mut source.units_mut().get_mut(old).unwrap().complex;
    cx.positive_morale = i32::MIN;
    cx.negative_morale = i32::MAX;
    cx.calamity_flags = 0x8000_0080;
    cx.cloaked = u32::MAX;
    cx.camouflage_timer = 13;
    cx.u32c = 23;
    cx.is_cloaked = true;
    cx.can_be_hidden = true;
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
        class.fields.category = EEUnitCategory::kUnitCategoryResource;
        class.fields.tile_size = size;
        let mut map = Box::new(ee_sim::world::Map::new(1.));
        map.rts.size = 4;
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
        unit.rts.is_valid = true;
        unit.rts.tile = Some(TilePos::new(2, 1));
        unit.rts.tile_xy = Some([2, 1]);
        let h = unit.key().unwrap();
        let count = if key == keys[0] { 1 } else { 3 };
        for (x, y) in [(2, 1), (3, 1), (2, 2)].into_iter().take(count) {
            source.map_mut().unwrap().tile_mut(x, y).unwrap().add_unit_raw(h);
            source.units_mut().add_holder(key);
        }
    }
    let bytes = UnitArchive::capture(&source).unwrap().encode().unwrap();
    assert_eq!(&bytes[..4], b"EEUE");
    let archive = UnitArchive::decode(&bytes).unwrap();
    let (mut wrong, [_, second]) = setup(true, 1);
    assert!(archive.restore(&mut wrong).is_err());
    assert_eq!(wrong.units().holders(second), Some(1));
    assert!(wrong.units().get(second).unwrap().rts.tile.is_none());
    let (mut target, [a, b]) = setup(true, 2);
    archive.restore(&mut target).unwrap();
    archive.restore(&mut target).unwrap();
    let first = target.units().get(a).unwrap();
    let second = target.units().get(b).unwrap();
    for unit in [first, second] {
        assert_eq!(unit.rts.tile, Some(TilePos::new(2, 1)));
        assert!(unit.rts.tile_node.is_none() && unit.tile_node.is_none());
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
    let h = source.units().key_of(keys[1]).unwrap();
    source.map_mut().unwrap().tile_mut(3, 1).unwrap().remove_unit_raw(h);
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
    unit.rts.unit_id = attacker.raw();
    unit.rts.player = Some(seat());
    unit.rts.object_kind = ObjectKind::ComplexUnit;
    unit.unit.unit_class = Some(ClassId::new(5));
    unit.unit.hit_points = -5;
    unit.complex.experience = 12;
    let (dead, _) = source.units_mut().insert(unit, false);
    source.units_mut().get_mut(dead).unwrap().unit.complex_unit = Some(dead);
    let mut orphan = UnitArchive::capture(&source).unwrap().encode().unwrap();
    *orphan.last_mut().unwrap() |= 32;
    assert!(UnitArchive::decode(&orphan).is_err());
    source.units_mut().get_mut(victim).unwrap().complex.last_attacker = Some(dead);
    source.units_mut().add_holder(dead);
    let mut bytes = UnitArchive::capture(&source).unwrap().encode().unwrap();
    assert_eq!(&bytes[..4], b"EEUD");
    *bytes.last_mut().unwrap() |= 32;
    let archive = UnitArchive::decode(&bytes).unwrap();
    let (mut replay, mut owner, _, upgrade) = content(true);
    owner.objects.upgrades.resize(92, None);
    owner.objects.upgrades[91] = Some(upgrade.unwrap());
    replay.set_player(seat(), owner);
    archive.install(&mut replay).unwrap();
    archive.restore(&mut replay).unwrap();
    let victim = SavedUnitId::from_parts(seat(), 2);
    let key = replay.units().get_by_saved(victim).unwrap().complex.last_attacker.unwrap();
    let ghost = replay.units().get(key).unwrap();
    assert_eq!(ghost.rts.unit_id, attacker.raw());
    assert_eq!(ghost.reference_count, 1);
    assert!(!ghost.rts.is_valid && ghost.tile_node == Some(Default::default()));
    assert_eq!(UnitLookup::Live.resolve_in(&replay, attacker.raw()), ghost.key());
    assert!(replay.units().first_placed().is_none());
    assert!(replay.units().get_by_saved(attacker).is_none());
    assert_eq!(replay.player(seat()).unwrap().rts.unit_count, 2);
    UnitArchive::capture_roster(&replay).unwrap();
    assert_eq!(UnitArchive::capture(&replay).unwrap().encode().unwrap(), bytes);

    // A native save may retain a detached node and the last tile together.
    // It must resolve to real terrain without joining any spatial chain.
    let tile = ee_sim::ids::TilePos::new(2, 1);
    let ghost = replay.units_mut().get_mut(key).unwrap();
    ghost.rts.tile_xy = Some([2, 1]);
    ghost.rts.tile = Some(tile);
    assert_eq!(UnitArchive::capture(&replay).err(), Some("missing retired unit tile"));
    terrain(&mut replay);
    let mut retained = UnitArchive::capture(&replay).unwrap().encode().unwrap();
    assert_eq!(&retained[..4], b"EUGT");
    let archive = UnitArchive::decode(&retained).unwrap();
    let (mut target, mut player, _, upgrade) = content(true);
    player.objects.upgrades.resize(92, None);
    player.objects.upgrades[91] = Some(upgrade.unwrap());
    target.set_player(seat(), player);
    assert!(archive.install(&mut target).is_err());
    assert!(target.units().get_by_saved(victim).is_none());
    terrain(&mut target);
    archive.install(&mut target).unwrap();
    archive.restore(&mut target).unwrap();
    let dead = target.units().get_by_saved(victim).unwrap().complex.last_attacker.unwrap();
    assert_eq!(target.units().get(dead).unwrap().rts.tile, Some(tile));
    assert!(target.units().first_placed().is_none());
    assert_eq!(target.units().holders(dead), Some(1));
    assert_eq!(UnitArchive::capture(&target).unwrap().encode().unwrap(), retained);
    let end = retained.len() - 4;
    retained[end..].copy_from_slice(&victim.raw().to_le_bytes());
    assert_eq!(UnitArchive::decode(&retained).err(), Some("invalid ghost tile ID"));
    retained[end..].copy_from_slice(&u32::MAX.to_le_bytes());
    assert_eq!(UnitArchive::decode(&retained).err(), Some("unknown ghost tile ID"));
    replay.units_mut().add_holder(key);
    assert!(UnitArchive::capture(&replay).is_err());
}

#[test]
fn an_obstacle_is_retained_independently_of_collision_list_membership() {
    for contact in [false, true] {
        let (mut source, [actor, obstacle, _]) = complex_roster(false);
        source.units_mut().get_mut(actor).unwrap().complex.blocking_unit = Some(obstacle);
        assert!(UnitArchive::capture(&source).is_err());
        source.units_mut().add_holder(obstacle).unwrap();
        if contact {
            let peer = source.units().key_of(obstacle).unwrap();
            source.units_mut().get_mut(actor).unwrap().add_contact_head(peer);
            source.units_mut().add_holder(obstacle).unwrap();
        }
        assert!(UnitArchive::capture_player(&source, seat()).is_err());
        let bytes = UnitArchive::capture(&source).unwrap().encode().unwrap();
        let archive = UnitArchive::decode(&bytes).unwrap();
        let (mut dest, [walker, target, _]) = complex_roster(true);
        assert_ne!(actor, walker);
        for _ in 0..2 {
            archive.restore(&mut dest).unwrap();
            let unit = dest.units().get(walker).unwrap();
            assert_eq!(unit.complex.blocking_unit, Some(target));
            assert_eq!(unit.contacts().len(), usize::from(contact));
            assert_eq!(dest.units().holders(target), Some(2 + u32::from(contact)));
            assert_eq!(UnitArchive::capture(&dest).unwrap().encode().unwrap(), bytes);
        }
        let (mut fresh, player, _, _) = content(true);
        fresh.set_player(seat(), player);
        archive.install(&mut fresh).unwrap();
        assert_eq!(UnitArchive::capture(&fresh).unwrap().encode().unwrap(), bytes);
        if !contact {
            // The single target precedes the empty contact-list count.
            let end = bytes.len();
            for bad in [1, 7] {
                let mut malformed = bytes.clone();
                malformed[end - 8..end - 4].copy_from_slice(&SavedUnitId::from_parts(seat(), bad).raw().to_le_bytes());
                assert!(UnitArchive::decode(&malformed).is_err());
            }
        }
    }
}

#[test]
fn collision_lists_rebind_in_order_and_repeated_restore_keeps_one_holder_per_edge() {
    fn fixture(reverse: bool) -> (World, UnitId, [UnitId; 2]) {
        let (mut world, [_, actor]) = roster(reverse, true);
        let peers = [7, 9].map(|n| {
            let mut unit = Box::new(Unit::new(true));
            let id = SavedUnitId::from_parts(seat(), n);
            unit.rts.unit_id = id.raw();
            unit.rts.player = Some(seat());
            unit.rts.object_kind = ObjectKind::ComplexUnit;
            unit.unit.unit_class = Some(ClassId::new(5));
            let (key, _) = world.units_mut().insert(unit, false);
            world.units_mut().get_mut(key).unwrap().unit.complex_unit = Some(key);
            world.units_mut().register_saved_id(id, key);
            key
        });
        (world, actor, peers)
    }
    let (mut source, actor, peers) = fixture(false);
    for key in peers {
        let handle = source.units().key_of(key).unwrap();
        source.units_mut().get_mut(actor).unwrap().add_contact_head(handle);
        source.units_mut().add_holder(key);
    }
    let bytes = UnitArchive::capture(&source).unwrap().encode().unwrap();
    assert_eq!(&bytes[..4], b"EEUF");
    let archive = UnitArchive::decode(&bytes).unwrap();
    let (mut target, other, [first, second]) = fixture(true);
    let expected = [second, first].map(|key| target.units().key_of(key).unwrap());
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

    fn behavior(world: &mut World, handle: u64, can_flee: bool) {
        let mut data = SimulationData::default();
        let fields = EeDataUnitBehaviorFields {
            can_flee,
            can_target_enemies: true,
            can_pursue_past_initial_contact_los: true,
            ..Default::default()
        };
        data.behaviors = vec![Some((handle, fields)), None, Some((handle + 1, fields))];
        world.install_data(data.into());
        world.unit_classes_mut().get_mut(ClassId::new(5)).unwrap().links.behavior = Some(BehaviorId::new(2));
    }

    let (mut source, [_, actor]) = roster(false, true);
    behavior(&mut source, 0x1234, true);
    source.units_mut().get_mut(actor).unwrap().complex.behavior = Some(BehaviorId::new(1));
    assert!(UnitArchive::capture(&source).is_err());
    let id = BehaviorId::new(0);
    source.units_mut().get_mut(actor).unwrap().complex.behavior = Some(id);
    let bytes = UnitArchive::capture(&source).unwrap().encode().unwrap();
    let archive = UnitArchive::decode(&bytes).unwrap();
    let mut bad = bytes.clone();
    *bad.last_mut().unwrap() |= 128;
    assert!(UnitArchive::decode(&bad).is_err());
    assert!(UnitArchive::decode(&bytes[..bytes.len() - 1]).is_err());

    let (mut fresh, mut owner, _, upgrade) = content(true);
    owner.objects.upgrades.resize(92, None);
    owner.objects.upgrades[91] = Some(upgrade.unwrap());
    fresh.set_player(seat(), owner);
    assert!(archive.install(&mut fresh).is_err());
    assert!(fresh.units().is_empty());
    let new_handle = 0x1_0000_1234;
    behavior(&mut fresh, new_handle, false);
    assert!(archive.install(&mut fresh).is_err());
    assert!(fresh.units().is_empty());
    behavior(&mut fresh, new_handle, true);
    archive.install(&mut fresh).unwrap();
    let installed = fresh.units().get_by_saved(SavedUnitId::from_parts(seat(), 2)).unwrap();
    assert_eq!(installed.complex.behavior, Some(id));
    assert_eq!(fresh.data().behavior_handle(id.index()), new_handle);
    assert_eq!(UnitArchive::capture(&fresh).unwrap().encode().unwrap(), bytes);

    let (mut target, [first, second]) = roster(true, true);
    target.units_mut().get_mut(first).unwrap().unit.hit_points = 3;
    behavior(&mut target, 0x9000, false);
    assert!(archive.restore(&mut target).is_err());
    assert_eq!(target.units().get(first).unwrap().unit.hit_points, 3);
    behavior(&mut target, 0x9000, true);
    archive.restore(&mut target).unwrap();
    assert_eq!(target.units().get(second).unwrap().complex.behavior, Some(id));
    assert_eq!(UnitArchive::capture(&target).unwrap().encode().unwrap(), bytes);
}

fn complex_roster(reverse: bool) -> (World, [UnitId; 3]) {
    let (mut world, mut player, class, _) = content_after(if reverse { 9 } else { 0 }, true);
    let order = if reverse { [3, 2, 1] } else { [1, 2, 3] };
    let mut keys = order.map(|seq| {
        let mut u = Box::new(Unit::new(true));
        let id = SavedUnitId::from_parts(seat(), seq);
        u.rts.unit_id = id.raw();
        u.rts.player = Some(seat());
        u.rts.is_valid = true;
        u.rts.object_kind = ObjectKind::ComplexUnit;
        u.unit.unit_class = Some(class);
        let (key, h) = world.units_mut().insert(u, false);
        world.units_mut().get_mut(key).unwrap().unit.complex_unit = Some(key);
        world.units_mut().register_saved_id(id, key);
        player.buckets[seq as usize].first = Some(h);
        player.buckets[seq as usize].count = 1;
        key
    });
    if reverse {
        keys.reverse();
    }
    for pair in keys.windows(2) {
        world.units_mut().get_mut(pair[0]).unwrap().rts.next = Some(pair[1]);
        world.units_mut().get_mut(pair[1]).unwrap().rts.previous = Some(pair[0]);
    }
    player.objects.first_unit = world.units().key_of(keys[0]);
    player.objects.last_unit = world.units().key_of(keys[2]);
    player.rts.unit_count = 3;
    world.set_player(seat(), player);
    (world, keys)
}

#[test]
fn compound_unit_chains_rebind_both_ways_and_retain_each_neighbor_once() {
    let (mut source, [middle, head, tail]) = complex_roster(false);
    for (a, b) in [(head, middle), (middle, tail)] {
        source.units_mut().get_mut(a).unwrap().complex.next_part = Some(b);
        source.units_mut().get_mut(b).unwrap().complex.previous_part = Some(a);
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
        assert_eq!(units.get(m).unwrap().complex.next_part, Some(t));
        assert_eq!(units.get(m).unwrap().complex.previous_part, Some(h));
        assert_eq!(
            ee_sim::units::cu_inline::outermost_carrier(units, units.get(t).unwrap()).rts.unit_id,
            units.get(h).unwrap().rts.unit_id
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
    source.units_mut().get_mut(tail).unwrap().complex.previous_part = None;
    assert!(UnitArchive::capture(&source).is_err());
}

#[test]
fn wall_sites_rebind_in_search_order_and_retain_once() {
    let class = ClassId::new(5);
    let (mut source, [_, first, second]) = complex_roster(false);
    source.class_mut(class).unwrap().fields.is_wall = true;
    for id in [second, first] {
        let handle = source.units().key_of(id).unwrap();
        source.player_mut(seat()).unwrap().lists.get_or_insert_with(Default::default).sites.push(handle);
        source.units_mut().add_holder(id).unwrap();
    }
    let bytes = UnitArchive::capture(&source).unwrap().encode().unwrap();
    assert_eq!(&bytes[..4], b"EUSI");
    let archive = UnitArchive::decode(&bytes).unwrap();
    let (mut fresh, owner, _, _) = content(true);
    fresh.set_player(seat(), owner);
    assert_eq!(archive.install(&mut fresh), Err("construction site requires a wall"));
    assert!(fresh.units().is_empty());
    fresh.class_mut(class).unwrap().fields.is_wall = true;
    archive.install(&mut fresh).unwrap();
    assert_eq!(UnitArchive::capture(&fresh).unwrap().encode().unwrap(), bytes);
    let (mut dest, [_, a, b]) = complex_roster(true);
    dest.class_mut(class).unwrap().fields.is_wall = true;
    for _ in 0..2 {
        archive.restore(&mut dest).unwrap();
        let sites = &dest.player(seat()).unwrap().lists.as_ref().unwrap().sites;
        assert_eq!(sites.as_slice(), [b, a].map(|id| dest.units().key_of(id).unwrap()));
        assert_eq!([dest.units().holders(a), dest.units().holders(b)], [Some(2); 2]);
        assert_eq!(UnitArchive::capture(&dest).unwrap().encode().unwrap(), bytes);
    }
    dest.player_mut(seat()).unwrap().lists.as_mut().unwrap().sites.reverse();
    assert!(archive.restore(&mut dest).is_err());
    for seq in [3, 99] {
        let mut corrupt = bytes.clone();
        let n = corrupt.len();
        corrupt[n - 4..].copy_from_slice(&SavedUnitId::from_parts(seat(), seq).raw().to_le_bytes());
        assert!(UnitArchive::decode(&corrupt).is_err());
    }
    source.units_mut().release_holder(first);
    assert!(UnitArchive::capture(&source).is_err());
    source.units_mut().add_holder(first);
    source.units_mut().get_mut(first).unwrap().complex.is_built = true;
    assert_eq!(UnitArchive::capture(&source).err(), Some("invalid construction site"));
}

#[test]
fn citizen_build_targets_preserve_slot_order_gaps_repeated_holders_and_shift() {
    let (mut source, [worker, a, b]) = complex_roster(false);
    let cx = &mut source.units_mut().get_mut(worker).unwrap().complex;
    cx.has_shift_queued_build = true;
    cx.citizen_build_queue = vec![Some(b), None, Some(a), Some(b)];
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
        assert_eq!(cx.citizen_build_queue, [Some(second), None, Some(first), Some(second)]);
        assert!(cx.has_shift_queued_build);
        assert_eq!(units.holders(first), Some(2));
        assert_eq!(units.holders(second), Some(3));
        assert_eq!(UnitArchive::capture(&target).unwrap().encode().unwrap(), bytes);
    }
    target.units_mut().get_mut(other).unwrap().complex.citizen_build_queue.swap(0, 1);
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
fn a_bomb_rebinds_its_projectile_motion_and_retains_the_launcher_once() {
    use ee_sim::{
        unit_ids::EEUnitActionID::kActionAdvance,
        units::{pm, script},
    };
    const SHOT: ClassId = known::unit::BOMB_FOR_SAS_EXPLOSIVE_EXPERT;
    const LAUNCHER: ClassId = known::unit::INF10_SAS_EXPLOSIVE_EXPERT;
    fn content_for_bomb(world: &mut World) {
        let mut shot = UnitClass::new();
        shot.fields.category = EEUnitCategory::kUnitCategoryBomb;
        shot.fields.unit_type = SHOT;
        shot.fields.is_complex = 1;
        shot.fields.is_projectile = true;
        shot.links.physics_model = Some(pm::Kind::Projectile);
        let mut commands = Box::<script::Script>::default();
        commands.actions.insert(kActionAdvance, Box::new(script::Action::new(kActionAdvance)));
        shot.links.ai_script = Some(commands.install(world, b"bomb movement"));
        world.unit_classes_mut().insert(SHOT, shot);
        let mut launcher = UnitClass::new();
        launcher.fields.unit_type = LAUNCHER;
        launcher.fields.category = EEUnitCategory::kUnitCategoryLand;
        world.unit_classes_mut().insert(LAUNCHER, launcher);
    }

    let (mut source, [shot, _, actor]) = complex_roster(false);
    content_for_bomb(&mut source);
    let action = script::class_action(&source, source.class(SHOT).unwrap(), kActionAdvance).unwrap();
    let bomb = source.units_mut().get_mut(shot).unwrap();
    bomb.unit.unit_class = Some(SHOT);
    bomb.complex.command = Some(action);
    bomb.complex.launcher_class = Some(LAUNCHER);
    bomb.complex.flight_time = 48;
    bomb.complex.owner = Some(actor);
    source.units_mut().add_holder(actor).unwrap();
    let bytes = UnitArchive::capture(&source).unwrap().encode().unwrap();
    let archive = UnitArchive::decode(&bytes).unwrap();

    let (mut dest, player, _, _) = content(true);
    dest.set_player(seat(), player);
    content_for_bomb(&mut dest);
    dest.class_mut(SHOT).unwrap().links.physics_model = Some(pm::Kind::Missile);
    assert!(archive.install(&mut dest).is_err());
    assert!(dest.units().is_empty());
    dest.class_mut(SHOT).unwrap().links.physics_model = Some(pm::Kind::Projectile);
    archive.install(&mut dest).unwrap();
    let id = |seq| dest.units().id_by_saved(SavedUnitId::from_parts(seat(), seq)).unwrap();
    let (source_shot, source_owner) = (shot, actor);
    let (shot, actor) = (id(1), id(3));
    for _ in 0..2 {
        archive.restore(&mut dest).unwrap();
        let bomb = &dest.units().get(shot).unwrap().complex;
        assert_eq!(script::registered_command(&dest, bomb.command), Some(kActionAdvance));
        assert_eq!((bomb.owner, bomb.launcher_class, bomb.flight_time), (Some(actor), Some(LAUNCHER), 48));
        assert_eq!(dest.units().holders(actor), Some(2));
        assert_eq!(UnitArchive::capture(&dest).unwrap().encode().unwrap(), bytes);
    }

    // A spell drops the same bomb without an external launcher. Its own
    // class, owner and reference count must all describe the same launch.
    source.units_mut().release_holder(source_owner).unwrap();
    source.units_mut().add_holder(source_shot).unwrap();
    source.units_mut().get_mut(source_shot).unwrap().complex.owner = Some(source_shot);
    assert_eq!(UnitArchive::capture(&source).err(), Some("invalid projectile owner"));
    source.units_mut().get_mut(source_shot).unwrap().complex.launcher_class = Some(SHOT);
    let bytes = UnitArchive::capture(&source).unwrap().encode().unwrap();
    let drop = UnitArchive::decode(&bytes).unwrap();
    assert!(drop.restore(&mut dest).is_err());
    let (mut new, player, _, _) = content(true);
    new.set_player(seat(), player);
    content_for_bomb(&mut new);
    drop.install(&mut new).unwrap();
    let bomb = new.units().id_by_saved(SavedUnitId::from_parts(seat(), 1)).unwrap();
    for _ in 0..2 {
        drop.restore(&mut new).unwrap();
        assert_eq!(new.units().get(bomb).unwrap().complex.owner, Some(bomb));
        assert_eq!(new.units().holders(bomb), Some(2));
        assert_eq!(UnitArchive::capture(&new).unwrap().encode().unwrap(), bytes);
    }
    new.units_mut().release_holder(bomb).unwrap();
    assert!(UnitArchive::capture(&new).is_err());
}

#[test]
fn projectile_launches_rejoin_the_firing_unit_and_validate_the_original_class() {
    use ee_base::math::types::Ge3DPoint;
    use ee_sim::{unit_ids::EEUnitCategory, units::pm};

    const SHOT: ClassId = ClassId::new(289);
    const LAUNCHER: ClassId = ClassId::new(6);
    fn definitions(world: &mut World) {
        let mut shot = UnitClass::new();
        shot.fields.category = EEUnitCategory::kUnitCategoryProjectile;
        shot.fields.is_complex = 1;
        shot.fields.is_projectile = true;
        shot.fields.acceleration = 4.5;
        shot.links.physics_model = Some(pm::Kind::Projectile);
        world.unit_classes_mut().insert(SHOT, shot);
        let mut launcher = UnitClass::new();
        launcher.fields.unit_type = ClassId::new(87);
        launcher.fields.missile_delay_time = 500;
        world.unit_classes_mut().insert(LAUNCHER, launcher);
    }
    fn fixture(reverse: bool) -> (World, [UnitId; 3]) {
        let (mut world, keys) = complex_roster(reverse);
        definitions(&mut world);
        for &key in &keys[..2] {
            world.units_mut().get_mut(key).unwrap().unit.unit_class = Some(SHOT);
        }
        (world, keys)
    }

    let (mut source, [a, b, owner]) = fixture(false);
    let start = Ge3DPoint::new(1.5, -3.5, 15.);
    for (key, time) in [(a, 73), (b, 90)] {
        let cx = &mut source.units_mut().get_mut(key).unwrap().complex;
        cx.launcher_class = Some(LAUNCHER);
        cx.owner = Some(owner);
        cx.projectile_start = start;
        cx.flight_time = time;
        source.units_mut().add_holder(owner).unwrap();
    }
    assert!(UnitArchive::capture_player(&source, seat()).is_err());
    let bytes = UnitArchive::capture(&source).unwrap().encode().unwrap();
    assert_eq!(&bytes[..4], b"EEUP");
    let archive = UnitArchive::decode(&bytes).unwrap();

    let (mut fresh, player, _, _) = content(true);
    fresh.set_player(seat(), player);
    definitions(&mut fresh);
    fresh.class_mut(LAUNCHER).unwrap().fields.missile_delay_time = 501;
    assert!(archive.install(&mut fresh).is_err());
    assert!(fresh.units().is_empty());
    fresh.class_mut(LAUNCHER).unwrap().fields.missile_delay_time = 500;
    archive.install(&mut fresh).unwrap();
    assert_eq!(UnitArchive::capture(&fresh).unwrap().encode().unwrap(), bytes);

    let (mut target, [shot, _, launcher]) = fixture(true);
    assert_ne!(owner, launcher);
    for _ in 0..2 {
        archive.restore(&mut target).unwrap();
        let cx = &target.units().get(shot).unwrap().complex;
        assert_eq!(cx.owner, Some(launcher));
        assert_eq!(cx.launcher_class, Some(LAUNCHER));
        assert_eq!(cx.flight_time, 73);
        assert_eq!(cx.projectile_start, start);
        assert_eq!(target.units().holders(launcher), Some(3));
        assert_eq!(UnitArchive::capture(&target).unwrap().encode().unwrap(), bytes);
        target.units_mut().get_mut(shot).unwrap().complex.flight_time = 100;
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
    units.get_mut(young).unwrap().complex.holder = Some(parent);
    units.get_mut(old).unwrap().complex.held_units = vec![Some(young)];
    units.get_mut(parent).unwrap().complex.held_units = vec![Some(young), Some(old), Some(young)];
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
    units.get_mut(child).unwrap().complex.holder = Some(former);
    units.get_mut(former).unwrap().complex.held_units = vec![Some(child)];
    units.add_holder(former).unwrap();
    units.add_holder(child).unwrap();
    let before = UnitArchive::capture(&target).unwrap();
    for _ in 0..2 {
        archive.restore(&mut target).unwrap();
        let units = target.units();
        assert_eq!(units.get(child).unwrap().complex.holder, Some(current));
        assert_eq!(units.get(former).unwrap().complex.held_units, [Some(child)]);
        assert_eq!(units.get(current).unwrap().complex.held_units, [Some(child), Some(former), Some(child)]);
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
    source.units_mut().get_mut(old).unwrap().complex.held_units[0] = None;
    assert!(UnitArchive::capture(&source).is_err());
}

#[test]
fn airport_controller_rebinds_queues_and_keeps_cargo_weight_separate_from_holders() {
    use ee_sim::{
        unit_ids::EEUnitCategory,
        units::atc::{Item, RequestKind, Slot},
    };
    const BASE: ClassId = ClassId::new(5);
    const PLANE: ClassId = ClassId::new(6);
    fn setup(w: &mut World, used: i32) -> ee_sim::ids::AtcId {
        let base = &mut w.class_mut(BASE).unwrap().fields;
        base.category = EEUnitCategory::kUnitCategoryBuilding;
        base.air_traffic_type = 1;
        base.transport_capacity = 5;
        let mut plane = UnitClass::new();
        plane.fields.category = EEUnitCategory::kUnitCategoryAirplane;
        plane.fields.is_complex = 1;
        plane.fields.unit_type = ClassId::new(92);
        plane.fields.domains = Domains::AIR;
        plane.fields.air_traffic_type = 1;
        plane.fields.weight = 2;
        w.unit_classes_mut().insert(PLANE, plane);
        let id = w.atcs_mut().insert(Default::default());
        w.player_mut(seat()).unwrap().objects.air_traffic[0] = Some(id);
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
        source.units_mut().get_mut(id).unwrap().unit.unit_class = Some(PLANE);
    }
    let slot = Slot {
        airport: base.into(),
        landing: [Item::new(arrival, RequestKind::LANDING)].into(),
        takeoff: [Item::new(departure, RequestKind::from_saved(7))].into(),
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
    dest.class_mut(BASE).unwrap().fields.transport_capacity = 6;
    assert!(archive.install(&mut dest).is_err());
    assert!(dest.units().is_empty());
    dest.class_mut(BASE).unwrap().fields.transport_capacity = 5;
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
    assert_eq!(slot.takeoff[0].kind.saved(), 7);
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
    let id = SavedUnitId::new(source.units().get(key).unwrap().rts.unit_id);
    assert!(source.units_mut().mark_dying(key));
    let bytes = UnitArchive::capture(&source).unwrap().encode().unwrap();
    assert!(bytes.starts_with(b"EUDY"));
    let archive = UnitArchive::decode(&bytes).unwrap();
    let (mut live, _) = placed();
    assert!(archive.restore(&mut live).is_err());
    let (mut fresh, mut owner, _, stats) = content(true);
    owner.objects.upgrades.resize(92, None);
    owner.objects.upgrades[91] = Some(stats.unwrap());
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
        ids::TilePos,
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
            class.fields.category = category;
            class.fields.unit_type = id;
            class.fields.is_complex = i32::from(complex);
            if complex {
                let mut commands = Box::<script::Script>::default();
                commands.actions.insert(kActionDead, Box::new(script::Action::new(kActionDead)));
                class.links.ai_script = Some(commands.install(w, b"spent projectile"));
                class.links.physics_model = Some(pm::Kind::Projectile);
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
        unit.rts.unit_id = saved.raw();
        unit.rts.player = Some(seat());
        unit.rts.object_kind = if complex { ObjectKind::ComplexUnit } else { ObjectKind::Unit };
        unit.rts.tile_xy = Some([2, 1]);
        unit.unit.unit_class = Some(class);
        if complex {
            unit.complex.command = script::class_action(&source, source.class(SHOT).unwrap(), kActionDead);
        }
        let (key, _) = source.units_mut().insert(unit, false);
        if complex {
            source.units_mut().get_mut(key).unwrap().unit.complex_unit = Some(key);
        } else {
            source.units_mut().get_mut(worker).unwrap().complex.last_resource = Some(key);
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
    owner.objects.upgrades.resize(92, None);
    owner.objects.upgrades[91] = Some(upgrade.unwrap());
    target.set_player(seat(), owner);
    assert!(archive.install(&mut target).is_err());
    assert!(target.units().is_empty());
    terrain(&mut target);
    archive.install(&mut target).unwrap();
    archive.restore(&mut target).unwrap();
    for (id, count, complex) in [(tree, 1, false), (shot, 3, true)] {
        let handle = UnitLookup::Live.resolve_in(&target, id.raw());
        let unit = target.units().get_by_handle(handle).unwrap();
        assert_eq!(unit.reference_count, count);
        if complex {
            assert_eq!(script::registered_command(&target, unit.complex.command), Some(kActionDead));
        }
        assert_eq!(unit.rts.tile, Some(TilePos::new(2, 1)));
        assert!(unit.rts.is_queued_for_delete && !unit.rts.is_valid);
        assert_eq!(unit.tile_node.is_some(), complex);
        assert!(target.units().id_by_saved(id).is_none());
    }
    assert!(target.units().first_placed().is_none());
    assert!(target.map().unwrap().tile(2, 1).unwrap().is_units_empty());
    assert_eq!(UnitArchive::capture(&target).unwrap().encode().unwrap(), bytes);
    let store = WorldStore::new(target);
    store.update(|sim_world| update_active_units(&store, sim_world));
    store.inspect(|world| {
        assert_eq!(UnitLookup::Live.resolve_in(world, shot.raw()), None);
        assert!(UnitLookup::Live.resolve_in(world, tree.raw()).is_some());
    });
}

#[test]
fn a_victim_can_retain_its_dead_attacker_after_removal() {
    check_dead_attacker(false);
    check_dead_attacker(true);
}

fn check_dead_attacker(dying: bool) {
    use ee_sim::{
        unit_ids::EEUnitActionID::kActionDead,
        units::{ffi::UnitLookup, pm, script},
    };

    const SOLDIER: ClassId = ClassId::new(24);
    fn soldier_class(world: &mut World) {
        let mut class = UnitClass::new();
        class.fields.category = EEUnitCategory::kUnitCategoryLand;
        class.fields.unit_type = SOLDIER;
        class.fields.domains = Domains::LAND;
        class.fields.is_complex = 1;
        let mut commands = Box::<script::Script>::default();
        commands.actions.insert(kActionDead, Box::new(script::Action::new(kActionDead)));
        class.links.ai_script = Some(commands.install(world, b"dead soldier"));
        class.links.physics_model = Some(pm::Kind::Land);
        world.unit_classes_mut().insert(SOLDIER, class);
    }

    let (mut source, [_, victim]) = roster(false, true);
    soldier_class(&mut source);
    let saved = SavedUnitId::from_parts(seat(), 8);
    let mut unit = Box::new(Unit::new(true));
    unit.rts.unit_id = saved.raw();
    unit.rts.player = Some(seat());
    unit.rts.object_kind = ObjectKind::ComplexUnit;
    unit.rts.tile_xy = Some([2, 1]);
    unit.unit.unit_class = Some(SOLDIER);
    unit.complex.command = script::class_action(&source, source.class(SOLDIER).unwrap(), kActionDead);
    unit.complex.is_detached_from_ai = true;
    unit.complex.is_deletable = true;
    let (soldier, _) = source.units_mut().insert(unit, false);
    source.units_mut().get_mut(soldier).unwrap().unit.complex_unit = Some(soldier);

    // A fresh arena cannot register a lookup-only ID. Mark the saved
    // row retired as the native loader would after removing the unit.
    let retired = |world: &World| {
        let mut bytes = Vec::new();
        if dying {
            bytes.extend(b"EUDY");
        }
        bytes.extend(b"EEUX");
        bytes.extend(UnitArchive::capture(world).unwrap().encode().unwrap());
        if dying {
            bytes.extend(1u32.to_le_bytes());
            bytes.extend(saved.raw().to_le_bytes());
        }
        bytes.extend(1u32.to_le_bytes());
        bytes.extend(saved.raw().to_le_bytes());
        bytes
    };
    assert_eq!(UnitArchive::decode(&retired(&source)).err(), Some("unretained retired attacker"));
    let destination = || {
        let (mut target, mut owner, _, upgrade) = content(true);
        soldier_class(&mut target);
        owner.objects.upgrades.resize(92, None);
        owner.objects.upgrades[91] = Some(upgrade.unwrap());
        target.set_player(seat(), owner);
        terrain(&mut target);
        target
    };
    if dying {
        use ee_sim::{app::active::update_active_units, world::game_hooks::WorldStore};

        // A unit removed during this batch can still be on Update
        // (two holds) and Deactivate (one) even without a victim.
        let mut bytes = b"EUDYEEUXEEU5".to_vec();
        bytes.extend(UnitArchive::capture(&source).unwrap().encode().unwrap());
        for word in [1, saved.raw(), 0, 1, saved.raw(), 1, saved.raw(), 1, saved.raw()] {
            bytes.extend(word.to_le_bytes());
        }
        let archive = UnitArchive::decode(&bytes).unwrap();
        let mut target = destination();
        archive.install(&mut target).unwrap();
        archive.restore(&mut target).unwrap();
        let handle = UnitLookup::Live.resolve_in(&target, saved.raw());
        assert_eq!(target.units().get_by_handle(handle).unwrap().reference_count, 3);
        assert_eq!(UnitArchive::capture(&target).unwrap().encode().unwrap(), bytes);
        let store = WorldStore::new(target);
        store.update(|w| update_active_units(&store, w));
        store.inspect(|w| assert!(UnitLookup::Live.resolve_in(w, saved.raw()).is_none()));
    }

    source.units_mut().get_mut(victim).unwrap().complex.last_attacker = Some(soldier);
    source.units_mut().add_holder(soldier);
    source.units_mut().get_mut(soldier).unwrap().complex.is_commandable = true;
    assert_eq!(
        UnitArchive::decode(&retired(&source)).err(),
        Some(if dying { "invalid dying unit" } else { "invalid retired unit class" })
    );
    source.units_mut().get_mut(soldier).unwrap().complex.is_commandable = false;
    let bytes = retired(&source);
    let archive = UnitArchive::decode(&bytes).unwrap();

    let mut target = destination();
    archive.install(&mut target).unwrap();
    archive.restore(&mut target).unwrap();
    let victim = SavedUnitId::from_parts(seat(), 2);
    let dead = target.units().get_by_saved(victim).unwrap().complex.last_attacker.unwrap();
    let unit = target.units().get(dead).unwrap();
    use ee_sim::world::UnitLife;
    assert_eq!(target.units().life(dead), Some(if dying { UnitLife::Dying } else { UnitLife::Live }));
    assert_eq!(unit.rts.unit_id, saved.raw());
    assert!(unit.rts.is_queued_for_delete && !unit.rts.is_valid);
    assert_eq!(script::registered_command(&target, unit.complex.command), Some(kActionDead));
    assert_eq!(unit.reference_count, 1);
    assert!(target.units().id_by_saved(saved).is_none());
    assert!(target.map().unwrap().tile(2, 1).unwrap().is_units_empty());
    assert_eq!(UnitArchive::capture(&target).unwrap().encode().unwrap(), bytes);
    let handle = UnitLookup::Live.resolve_in(&target, saved.raw()).unwrap();
    let victim = target.units().id_by_saved(victim).unwrap();
    target.units_mut().get_mut(victim).unwrap().complex.last_attacker = None;
    let store = ee_sim::world::game_hooks::WorldStore::new(target);
    store.update(|world| {
        ee_sim::units::cu_fwd_view::release_unit_ref_in(&store, Some(handle), world);
        assert!(UnitLookup::Live.resolve_in(world, saved.raw()).is_none());
        assert!(world.units().get(dead).is_none());
    });
}

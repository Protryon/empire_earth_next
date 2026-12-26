use super::*;
use crate::ids::{PlayerHandle, PlayerId};

fn rect(left: i32, top: i32, right: i32, bottom: i32) -> EeCpRect {
    EeCpRect { left, top, right, bottom }
}

#[test]
fn the_grid_is_the_ceiling_of_the_map_over_nine_tiles() {
    let t = EeCpInfluence::new(100, 9, 3);
    // 100 / 9 = 11.1: 12 regions a side, 4 entries each
    assert_eq!((t.regions_x, t.regions_y, t.values.len()), (12, 12, 12 * 12 * 4));
    let t = EeCpInfluence::new(99, 9, 2);
    assert_eq!(t.regions_x, 11);
    assert_eq!(ceil_unsigned(10.5), 11);
    assert_eq!(ceil_unsigned(10.4), 11);
    assert_eq!(ceil_unsigned(11.0), 11);
}

#[test]
fn units_add_to_their_owner_and_the_total_and_removals_clamp_at_zero() {
    let mut t = EeCpInfluence::new(90, 9, 3);
    t.add(PlayerId::new(1).unwrap(), 50, [20, 30]); // region (2, 3)
    t.add(PlayerId::new(2).unwrap(), 7, [26, 35]);
    t.add(PlayerId::new(1).unwrap(), 5, [-1, 3]); // -1 / 9 truncates to 0: region (0, 0)
    assert_eq!(t.value(1, [2, 3]), 50);
    assert_eq!(t.value(2, [2, 3]), 7);
    assert_eq!(t.value(3, [2, 3]), 57, "the total");
    assert_eq!(t.value(1, [0, 0]), 5);
    t.add(PlayerId::new(1).unwrap(), 5, [-10000, -10000]); // a unit off the map: no region
    assert_eq!(t.sum_value(3, rect(0, 0, 9, 9)), 62);
    assert_eq!(t.others_value(PlayerId::new(1).unwrap(), [2, 3]), 7);
    assert_eq!(t.others_value(PlayerId::new(2).unwrap(), [2, 3]), 50);
    assert_eq!(t.others_value(PlayerId::new(1).unwrap(), [20, 3]), 0, "off the grid");
    // a player past the entries (the route planner's -1) reads 0
    assert_eq!(t.value(u32::MAX, [2, 3]), 0);
    t.remove(PlayerId::new(2).unwrap(), 10, [26, 35]);
    assert_eq!((t.value(2, [2, 3]), t.value(3, [2, 3])), (0, 47));
    t.remove(PlayerId::new(1).unwrap(), 100, [20, 30]);
    assert_eq!((t.value(1, [2, 3]), t.value(3, [2, 3])), (0, 0));
}

#[test]
fn the_total_and_the_next_region_are_never_owner_columns() {
    let mut table = EeCpInfluence::new(18, 9, 2);
    let own = PlayerId::new(1).unwrap();
    table.add(own, 13, [0, 9]);
    table.add(own, 23, [9, 0]);
    assert_eq!(table.value(2, [0, 1]), 13);
    assert_eq!(table.value(2, [1, 0]), 23);
    let saved = table.values.clone();
    for player in [2, 3, 16].map(|n| PlayerId::new(n).unwrap()) {
        table.add(player, 3, [0, 0]);
        table.remove(player, 7, [9, 9]);
    }
    assert_eq!(table.values, saved);
}

#[test]
fn sums_clip_the_start_corner_only_for_the_others_and_the_enemies() {
    let mut t = EeCpInfluence::new(90, 9, 2);
    t.add(PlayerId::new(0).unwrap(), 10, [0, 0]);
    t.add(PlayerId::new(1).unwrap(), 3, [0, 0]);
    t.add(PlayerId::new(0).unwrap(), 4, [9, 9]);
    // a rectangle from -1: SumValue reads the -1 rows as off the grid (0), the others' and enemies' sums start at 0
    assert_eq!(t.sum_value(0, rect(-1, -1, 1, 1)), 14);
    assert_eq!(t.sum_others_value(PlayerId::new(1).unwrap(), rect(-1, -1, 1, 1)), 14);
    assert_eq!(t.sum_others_value(PlayerId::new(0).unwrap(), rect(-1, -1, 0, 0)), 3);
    assert_eq!(t.enemy_value(&[0], 0, 0), 10);
    assert_eq!(t.enemy_value(&[0, 1], 1, 1), 4);
    assert_eq!(t.enemy_value(&[0, 1], -1, 0), 0);
    assert_eq!(t.sum_enemy_value(&[0], rect(-5, -5, 1, 1)), 14);
    assert_eq!(t.sum_enemy_value(&[], rect(0, 0, 1, 1)), 0);
}

#[test]
fn war_uses_the_player_number_and_influence_uses_the_slot() {
    let slot = |i| match i {
        1 => Some((PlayerHandle::fixture(0x2001), PlayerId::new(16).unwrap())),
        2 => Some((PlayerHandle::fixture(0x2002), PlayerId::new(1).unwrap())),
        _ => None,
    };
    let result = enemy_indices(3, true, Some(PlayerHandle::fixture(0x2002)), slot, |id| id.index() == 16);
    assert_eq!(result, Some(vec![1]));
}

#[test]
fn the_enemies_are_the_other_players_at_war_from_slot_one_unless_asked() {
    // slots: 0 nature (id 0), 1 me (id 1), 2 at war (id 2), 3 an ally (id 3), 4 empty
    let slot = |i: usize| match i {
        0..=3 => Some((PlayerHandle::fixture(0x1000 + i), PlayerId::from_index(i).unwrap())),
        _ => None,
    };
    let war = |id: PlayerId| id == PlayerId::GAIA || id == PlayerId::new(2).unwrap();
    assert_eq!(enemy_indices(5, false, Some(PlayerHandle::fixture(0x1001)), slot, war), Some(vec![2]));
    assert_eq!(enemy_indices(5, true, Some(PlayerHandle::fixture(0x1001)), slot, war), Some(vec![0, 2]));
    // me at war with myself counts nothing
    assert_eq!(enemy_indices(5, true, Some(PlayerHandle::fixture(0x1002)), slot, |_| true), Some(vec![0, 1, 3]));
    // the table's players bound the loop
    assert_eq!(enemy_indices(2, true, Some(PlayerHandle::fixture(0x1001)), slot, war), Some(vec![0]));
    assert_eq!(enemy_indices(5, true, None, slot, war), None);
}

#[test]
fn unit_reads_follow_the_owner_and_reject_an_expired_generation() {
    let sim_world = &mut crate::World::new();
    let mut f = crate::world::view_tests::fixture(sim_world);
    let handle = f.soldier_addr;
    let old_id = f.soldier_id;
    let unit_influence = |unit: Option<crate::ids::UnitHandle>| {
        crate::world::game_hooks::with_world(|world| {
            crate::cp::read_unit_in(world, unit, |w, u| {
                let change = InfluenceChange::Remove.read(w, u)?;
                Some((change.player, change.value))
            })
        })
        .flatten()
    };
    assert_eq!(unit_influence(Some(handle)).map(|(owner, _)| owner), PlayerId::new(1));
    assert_eq!(unit_influence(Some(f.tree_addr)), None, "no class");
    assert_eq!(unit_influence(None), None);
    let (new_id, reused) = crate::world::game_hooks::with_world_mut(|w| {
        let mut unit = w.units_mut().remove(old_id).unwrap().unit;
        unit.rts.player = None;
        w.units_mut().insert(unit, false)
    });
    f.soldier_id = new_id;
    assert_eq!(handle, reused);
    assert_ne!(old_id, new_id);
    assert!(crate::world::game_hooks::with_world(|w| crate::cp::read_unit_in(w, old_id, |_, _| ())).is_none());
    assert_eq!(
        crate::world::game_hooks::with_world(|w| crate::cp::read_unit_in(w, handle, |_, u| u.unit_id())).flatten(),
        Some(new_id),
    );
    assert_eq!(unit_influence(Some(handle)), None, "no longer owned");
}

#[test]
fn influence_changes_capture_the_source_or_destination_before_the_table_write() {
    let sim_world = &mut crate::World::new();
    let f = crate::world::view_tests::fixture(sim_world);
    let set = |value| {
        crate::world::game_hooks::with_world_mut(|world| {
            let unit = world.units_mut().get_mut(f.soldier_id).unwrap();
            unit.rts.tile_xy = Some([1, 3]);
            let class = unit.unit.unit_class.unwrap();
            world.class_mut(class).unwrap().fields.influence = value;
        })
    };
    let read = |change: InfluenceChange| {
        crate::world::game_hooks::with_world(|world| {
            crate::cp::read_unit_in(world, f.soldier_id, |world, unit| change.read(world, unit))
        })
        .flatten()
    };
    let mut table = EeCpInfluence::new(18, 9, 2);
    set(17);
    let handle = f.soldier_addr;
    assert!(
        !crate::world::game_hooks::with_world_mut(|world| InfluenceChange::Place.apply_in(world, handle)),
        "no published influence table"
    );
    let place = read(InfluenceChange::Place).unwrap();
    let enter = read(InfluenceChange::Enter([10, 11])).unwrap();
    let leave = read(InfluenceChange::Leave).unwrap();
    set(0);
    place.apply(&mut table);
    enter.apply(&mut table);
    assert_eq!((table.value(1, [0, 0]), table.value(1, [1, 1])), (17, 17));
    leave.apply(&mut table);
    assert_eq!(table.value(1, [0, 0]), 0);
    assert!(read(InfluenceChange::Leave).is_none());
    table.add(PlayerId::new(1).unwrap(), -3, [1, 3]);
    read(InfluenceChange::Remove).unwrap().apply(&mut table);
    assert_eq!(table.value(1, [0, 0]), 0);
}

#[test]
fn standalone_rebuild_matches_movement_and_skips_unplaced_units() {
    use crate::{
        ids::{ClassId, TilePos, UnitId},
        world::{Map, Player, Unit, UnitClass},
    };
    let mut world = crate::World::new();
    let id = PlayerId::new(5).unwrap();
    let mut player = Box::new(Player::new());
    player.rts.player_id = crate::ids::PlayerId::new(5).unwrap();
    world.set_player(id, player);
    let mut observer = Box::new(Player::new());
    observer.rts.player_id = crate::ids::PlayerId::new(1).unwrap();
    observer.saved.enemies[5] = 1;
    world.set_player(PlayerId::new(1).unwrap(), observer);
    let class = ClassId::new(2);
    let mut row = UnitClass::new();
    row.fields.influence = 7;
    world.unit_classes_mut().insert(class, row);
    let mut map = Box::new(Map::new(1.));
    map.rts.size = 18;
    map.reserve_tiles(2);
    map.reset_grid(18 * 18);
    for x in [2, 11] {
        let (tile, _) = map.take_next_tile(0.).unwrap();
        map.set_grid_slot(x, 2, Some(tile));
    }
    map.init_unit_regions(6, 3);
    let map_handle = world.install_map(map);
    let mut unit = Box::new(Unit::new(true));
    unit.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    unit.rts.is_valid = true;
    unit.rts.player = Some(id);
    unit.unit.unit_class = Some(class);
    unit.rts.tile = Some(TilePos::new(2, 2));
    unit.rts.tile_xy = Some([2, 2]);
    let (key, handle) = world.units_mut().insert(unit, false);
    let snapshot = |w: &mut crate::World| {
        EeCpInfluence::ensure_installed(w).unwrap();
        let table = w.map().unwrap().standalone_influence.as_deref().unwrap();
        let area = rect(0, 0, 1, 0);
        assert_eq!(table.installed_enemy_sum(w, PlayerId::new(5).unwrap(), area), 0);
        let values = (table.value(5, [0, 0]), table.value(5, [1, 0]));
        assert_eq!(table.installed_enemy_sum(w, PlayerId::new(1).unwrap(), area), values.0 + values.1);
        values
    };
    assert_eq!(snapshot(&mut world), (0, 0));
    world.units_mut().get_mut(key).unwrap().rts.tile_node = Some(UnitId::from_parts(1, u32::MAX));
    assert!(InfluenceChange::Place.apply_in(&mut world, handle));
    assert_eq!(snapshot(&mut world), (7, 0));
    let matches_placement =
        |w: &crate::World| w.map().unwrap().standalone_influence.as_ref().unwrap().matches_placement(w);
    assert!(matches_placement(&world));
    assert!(InfluenceChange::Leave.apply_in(&mut world, handle));
    assert!(!matches_placement(&world));
    assert!(InfluenceChange::Enter([11, 2]).apply_in(&mut world, handle));
    let unit = world.units_mut().get_mut(key).unwrap();
    unit.rts.tile_xy.get_or_insert_default()[0] = 11;
    unit.rts.tile = Some(TilePos::new(11, 2));
    assert_eq!(snapshot(&mut world), (0, 7));
    assert!(matches_placement(&world));
    world.map_mut().unwrap().init_unit_regions(6, 3);
    assert!(world.map().unwrap().standalone_influence.is_none());
    assert_eq!(snapshot(&mut world), (0, 7));
    assert!(InfluenceChange::Remove.apply_in(&mut world, handle));
    assert_eq!(snapshot(&mut world), (0, 0));
    // An attack victim still holds the dead attacker by ID. Its tile
    // and private node survive, but it must no longer bias a route.
    world.units_mut().get_mut(key).unwrap().rts.is_valid = false;
    assert!(matches_placement(&world));
    world.map_mut().unwrap().init_unit_regions(6, 3);
    assert_eq!(snapshot(&mut world), (0, 0));
    let map = world.remove_map(map_handle).unwrap();
    world.install_map(map);
    assert!(world.map().unwrap().standalone_influence.is_none());
}

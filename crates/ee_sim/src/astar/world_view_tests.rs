use super::*;
use crate::astar::machine::test_step;
use crate::astar::search_note::NoteKind;
use crate::game_ids::TerrainType;
use crate::ids::ClassId;
use crate::unit_ids::EEUnitActionID;

#[test]
fn tile_facts_keep_signed_ai_values_and_null_nodes() {
    let mut map = Map::new(1.);
    map.rts.size = 2;
    map.rts.u19561c = 2;
    map.rts.f1955f4 = 2.;
    map.reserve_tiles(4);
    map.reset_grid(4);
    let (index, _) = map.take_next_tile(-0.5).unwrap();
    map.set_grid_slot(1, 0, Some(index));
    assert!(TileFacts::at(&map, -1, 0).is_none());
    assert!(TileFacts::at(&map, 0, 1).is_none());
    assert!(!TileFacts::at(&map, 1, 0).unwrap().occupied);
    let tile = map.tile_mut(1, 0).unwrap();
    tile.set_terrain_type(TerrainType::new(15));
    tile.set_ai_value(-17);
    tile.add_unit_raw(crate::ids::UnitHandle::fixture(usize::MAX));
    let facts = TileFacts::at(&map, 1, 0).unwrap();
    assert_eq!((facts.terrain, facts.ai), (TerrainType::new(15), -17));
    assert_eq!(height_level(facts.height, facts.step), -1);
    assert!(facts.occupied);
}

fn unit() -> TileUnit {
    TileUnit {
        id: Some(SavedUnitId::new(7)),
        hit_points: 10,
        category: Some(EEUnitCategory::kUnitCategoryAirplane),
        unit_type: ClassId::default(),
        blocks_tile: true,
        is_wall: false,
        foundation: false,
        player_id: PlayerId::new(2).unwrap(),
    }
}

#[test]
fn the_area_blocker_is_a_live_tile_blocker_or_gate_not_a_foundation() {
    assert!(unit().blocks_area());
    assert!(!TileUnit { blocks_tile: false, ..unit() }.blocks_area());
    assert!(TileUnit { blocks_tile: false, category: Some(EEUnitCategory::kUnitCategoryGate), ..unit() }.blocks_area());
    assert!(!TileUnit { foundation: true, ..unit() }.blocks_area());
    assert!(!TileUnit { hit_points: 0, ..unit() }.blocks_area());
    // a dead resource still blocks
    assert!(TileUnit { hit_points: 0, category: Some(EEUnitCategory::kUnitCategoryResource), ..unit() }.blocks_area());
    // the obstacle test: a gate foundation is an obstacle, a blocking foundation is not
    assert!(TileUnit { foundation: true, category: Some(EEUnitCategory::kUnitCategoryGate), ..unit() }.is_obstacle());
    assert!(!TileUnit { foundation: true, ..unit() }.is_obstacle());
    assert!(!TileUnit { foundation: true, category: Some(EEUnitCategory::kUnitCategoryGate), ..unit() }.blocks_area());
}

#[test]
fn the_wood_kinds_by_tree_type() {
    for t in [0xee, 0xef, 0x151, 0x152, 0x153, 0x154, 0x155, 0x156, 0x157, 0x158] {
        assert_eq!(resource_kind(ClassId::new(t)) as i32, 1, "{t:#x}");
    }
    for t in [0x159, 0x15a, 0x15e, 0x15f, 0x160, 0x161] {
        assert_eq!(resource_kind(ClassId::new(t)) as i32, 3, "{t:#x}");
    }
    for t in [0, 0xed, 0xf0, 0x150, 0x15b, 0x15c, 0x15d, 0x162] {
        assert_eq!(resource_kind(ClassId::new(t)) as i32, 2, "{t:#x}");
    }
}

#[test]
fn the_height_level_floors_the_half_step_count() {
    assert_eq!(height_level(0.0, 2.0), 0);
    assert_eq!(height_level(1.0, 2.0), 1);
    assert_eq!(height_level(2.5, 2.0), 2);
    assert_eq!(height_level(-0.5, 2.0), -1);
}

fn group(n: u32) -> Option<GroupId> {
    Some(GroupId::from_parts(n, 1))
}

fn mover() -> Mover {
    Mover {
        handle: UnitHandle::fixture(10),
        collidable: true,
        foundation: false,
        active_group: None,
        collision_radius: 0.5,
        command_type: EEUnitActionID::kActionIdle,
        velocity: 0.0,
        domains: Domains::SEA,
        category: Some(EEUnitCategory::kUnitCategoryAmbient),
        air_traffic_type: 0,
    }
}

#[test]
fn the_crowd_cost_counts_idle_and_attacking_collidable_units() {
    let m = mover();
    assert_eq!(crowd_step(&m, Some(UnitHandle::fixture(1)), None, true), 50);
    assert_eq!(crowd_step(&m, Some(UnitHandle::fixture(10)), None, true), 0, "the walker itself");
    assert_eq!(crowd_step(&Mover { collidable: false, ..m }, Some(UnitHandle::fixture(1)), None, true), 0);
    assert_eq!(crowd_step(&Mover { foundation: true, ..m }, Some(UnitHandle::fixture(1)), None, true), 0);
    // a small unit of the walker's group is no crowd, a big one is
    assert_eq!(crowd_step(&Mover { active_group: group(5), ..m }, Some(UnitHandle::fixture(1)), group(5), true), 0);
    assert_eq!(
        crowd_step(
            &Mover { active_group: group(5), collision_radius: 1.0, ..m },
            Some(UnitHandle::fixture(1)),
            group(5),
            true
        ),
        150
    );
    assert_eq!(
        crowd_step(
            &Mover { active_group: group(5), collision_radius: 1.0, ..m },
            Some(UnitHandle::fixture(1)),
            group(5),
            false
        ),
        50
    );
    assert_eq!(
        crowd_step(
            &Mover { command_type: EEUnitActionID::kActionAttackEnemyUnit, ..m },
            Some(UnitHandle::fixture(1)),
            None,
            true
        ),
        50
    );
    assert_eq!(
        crowd_step(
            &Mover { command_type: EEUnitActionID::kActionPrepareToMove, ..m },
            Some(UnitHandle::fixture(1)),
            None,
            true
        ),
        0,
        "moving units are no crowd"
    );
}

#[test]
fn the_step_blockers_at_sea_and_in_space() {
    let m = mover();
    assert!(sea_blocker(&m, UnitHandle::fixture(1), None, Some(EEUnitCategory::kUnitCategoryAmbient)));
    assert!(
        !sea_blocker(
            &Mover { velocity: 1.0, ..m },
            UnitHandle::fixture(1),
            None,
            Some(EEUnitCategory::kUnitCategoryAmbient)
        ),
        "a moving unit"
    );
    assert!(!sea_blocker(&m, UnitHandle::fixture(10), None, Some(EEUnitCategory::kUnitCategoryAmbient)), "the walker");
    assert!(
        !sea_blocker(
            &Mover { domains: Domains::LAND, ..m },
            UnitHandle::fixture(1),
            None,
            Some(EEUnitCategory::kUnitCategoryAmbient)
        ),
        "not sea-going"
    );
    assert!(
        !sea_blocker(
            &Mover { active_group: group(3), ..m },
            UnitHandle::fixture(1),
            group(3),
            Some(EEUnitCategory::kUnitCategoryAmbient)
        ),
        "its own group"
    );
    // a naval building with air traffic blocks in any group
    let yard = Mover {
        active_group: group(3),
        category: Some(EEUnitCategory::kUnitCategoryNavalBuilding),
        air_traffic_type: 1,
        ..m
    };
    assert!(sea_blocker(&yard, UnitHandle::fixture(1), group(3), Some(EEUnitCategory::kUnitCategoryAmbient)));
    // submerged against surfaced do not block each other
    assert!(!sea_blocker(
        &Mover { category: Some(EEUnitCategory::kUnitCategorySubmergedNaval), ..m },
        UnitHandle::fixture(1),
        None,
        Some(EEUnitCategory::kUnitCategoryAmbient)
    ));
    assert!(sea_blocker(
        &Mover { category: Some(EEUnitCategory::kUnitCategorySubmergedNaval), ..m },
        UnitHandle::fixture(1),
        None,
        Some(EEUnitCategory::kUnitCategorySeaAnimal)
    ));
    let ship = Mover { domains: Domains::SPACE, ..m };
    assert!(land_blocker(&ship, UnitHandle::fixture(1), None));
    assert!(!land_blocker(&m, UnitHandle::fixture(1), None), "not space-going");
    assert!(!land_blocker(&Mover { active_group: group(3), ..ship }, UnitHandle::fixture(1), group(3)));
    assert!(land_blocker(&Mover { active_group: group(3), ..ship }, UnitHandle::fixture(1), group(4)));
}

#[test]
fn a_quiet_view_notes_nothing_a_loud_one_notes_its_answer() {
    let mut quiet = EeAStarWorldView { map: None, quiet: true, ..Default::default() };
    let mut loud = EeAStarWorldView { map: None, quiet: false, ..Default::default() };
    quiet.record(Answer::Terrain([1, 2], TerrainType::new(5)));
    let blocker = EeAStarBlocker {
        unit_id: Some(SavedUnitId::new(9)),
        player_id: PlayerId::new(2).unwrap(),
        is_gate: true,
        is_wall: false,
    };
    loud.record(Answer::FirstBlocker([3, 4], Some(blocker)));
    assert!(quiet.notes.take().is_empty());
    let notes = loud.notes.take();
    assert_eq!(notes, vec![(NoteKind::View, [18, 3, 4, 9, 2], 1), (NoteKind::View, [18, 3, 4, 0, 0], 1)]);
}

#[test]
fn bound_views_use_their_own_world_even_when_unit_ids_match() {
    fn session(state: i32) -> (crate::World, Option<crate::ids::UnitId>) {
        let mut world = crate::World::new();
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.complex.water_state = state;
        let (id, _) = world.units_mut().insert(unit, false);
        (world, Some(id))
    }
    let (a, first) = session(2);
    let (mut b, second) = session(3);
    assert_eq!(first, second);
    let only_in_b = b.units_mut().insert(Box::new(crate::world::Unit::new(true)), false).0;
    b.units_mut().get_mut(only_in_b).unwrap().complex.water_state = 4;
    let mut view = EeAStarWorldView::default();
    let mut left = view.bind(&a);
    let mut other = EeAStarWorldView::default();
    let mut right = other.bind(&b);
    assert_eq!(left.water_state(first), 2);
    assert_eq!(right.water_state(second), 3);
    assert_eq!(right.water_state(Some(only_in_b)), 4);
    assert_eq!(left.water_state(Some(only_in_b)), 0);
    assert_eq!(left.water_state(None), 0);
    assert_eq!(left.water_state(first), 2);
}

#[test]
fn a_quiet_modifier_runs_inside_the_search_read_and_only_its_result_is_noted() {
    use crate::world::game_hooks::{GameWorld, TestOwner};
    let owner: &dyn GameWorld = &TestOwner::default();
    let walls = modifier_obj::TilePlan::walls().inputs(&crate::astar::path_search::EeAStarPathGoalRec::new());
    let mut search = EeAStarWorldView { quiet: false, ..Default::default() };
    owner.inspect(|world| {
        let mut view = search.bind(world);
        // The modifier checks the edge, terrain and walker. No walker is present.
        assert!(!view.can_enter(walls, 3, 4, true));
        assert_eq!(view.modifier_cost(walls, test_step((2, 3), (3, 4), Some((1, 2)))), 14);
    });
    assert_eq!(
        search.notes.take(),
        vec![
            (NoteKind::View, [32, 3, 4, 1, 0], 0),
            (NoteKind::View, [33, 3, 4, 2, 3], 14),
            (NoteKind::View, [33, 3, 4, 1, 2], 14),
        ]
    );
}

#[test]
fn standalone_search_reads_session_continents_and_signed_tile_flags() {
    let mut world = crate::World::new();
    let mut map = Box::new(Map::new(1.));
    map.rts.size = 2;
    map.reserve_tiles(1);
    map.reset_grid(4);
    let (index, _) = map.take_next_tile(0.).unwrap();
    map.set_grid_slot(1, 0, Some(index));
    map.tile_mut(1, 0).unwrap().set_ai_value(-17);
    let handle = world.install_map(map);
    assert_eq!(astar_tile_flag(&world, 1, 0), 0);
    world.set_standalone_rate(2, 1.);
    let mut terrain = EeAStarCmRecord::new();
    terrain.width = 2;
    terrain.height = 2;
    terrain.continent_ids = Some(Box::new([0, 4, 7, 0]));
    terrain.tile_values = Some(Box::new([0, 14, 21, 0]));
    let mut view = EeAStarWorldView { map: Some(handle), ..Default::default() };
    // The installed grid slot is empty while a region pass owns it.
    assert!(!view.bind(&world).has_tile(1, 0));
    assert!(view.bind_grid(&world, &terrain).has_tile(1, 0));
    crate::astar::pm::install_standalone(&mut world, terrain);
    let mut search = view.bind(&world);
    assert_eq!(search.continent_id(1, 0), 7);
    assert_eq!(search.tile_value(1, 0), 21);
    assert_eq!(search.tile_flag(1, 0), -17);
}

#[test]
fn a_blocking_unit_without_a_saved_number_keeps_its_player() {
    let tile = TileUnit { id: None, player_id: PlayerId::new(16).unwrap(), ..unit() };
    let blocker = tile.blocker();
    assert!(tile.blocks_area());
    assert_eq!(blocker.unit_id, None);
    assert_eq!(blocker.player_id.raw(), 16);
}

#[test]
fn search_records_distinguish_missing_walkers_from_missing_blockers_and_keep_both_area_rows() {
    let mut view = EeAStarWorldView { quiet: false, ..Default::default() };
    let info =
        EeAStarPathAreaInfo { found: true, id: 15, continent_id: 8, kind: Some(crate::astar::kinds::TileKind::Forest) };
    view.record(Answer::PathAreaAt([-3, 2], info));
    view.record(Answer::PathArea(23, info));
    view.record(Answer::FirstBlocker([-3, 2], None));
    view.record(Answer::FormationRank(None, 4));
    view.record(Answer::RankProbe([-3, 2], Some(SavedUnitId::new(0xff00_0002)), 8, true));
    view.record(Answer::ChokeTile(33, Some(0)));
    view.record(Answer::ChokeTile(33, None));
    assert_eq!(
        view.notes.take(),
        vec![
            (NoteKind::View, [11, -3, 2, 15, 8], 1),
            (NoteKind::View, [11, -3, 2, 0, 0], 4),
            (NoteKind::View, [12, 23, 0, 8, 4], 15),
            (NoteKind::View, [18, -3, 2, -1, 0], 0),
            (NoteKind::View, [18, -3, 2, 0, 0], 0),
            (NoteKind::View, [29, 0, 0, 0, 0], 4),
            (NoteKind::View, [31, -3, 2, -16777214, 8], 1),
            (NoteKind::View, [14, 33, 0, 0, 0], 1),
            (NoteKind::View, [14, 33, 0, 0, 0], 0),
        ]
    );
}

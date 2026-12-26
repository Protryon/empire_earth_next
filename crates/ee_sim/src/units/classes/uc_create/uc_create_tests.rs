use super::*;
use crate::ids::{GoalId, PlayerHandle, UnitHandle};
use crate::unit_ids::EEUnitActionID;
use crate::units::uc_mock::Mock;
use crate::world::graphic_effects::GraphicEffectId;
use ee_data::known;

#[test]
fn a_simple_unit_is_created_on_its_tile_and_queued() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default().allocating(Some(UnitHandle::fixture(70)));
    let made = create_at_point(
        &mut h,
        Some(UnitClassHandle::fixture(1)),
        Some(PlayerHandle::fixture(50)),
        [3.5, 4.5, 0.0],
        3,
        4,
        Some(crate::ids::MapHandle::fixture(9)),
        0.0,
        sim_world,
    );
    assert_eq!(made, Some(UnitHandle::fixture(70)));
    assert_eq!(h.creation_reads, [(0, 1)]);
    assert_eq!(h.allocations, [(1, 50, Placement::Tile { tile: [3, 4], initialize: true })]);
    assert_eq!(
        h.notices,
        [
            CreationEvent::Publish(Publication::Pending {
                player: Some(PlayerHandle::fixture(50)),
                unit: Some(UnitHandle::fixture(70))
            }),
            CreationEvent::Release(Some(UnitHandle::fixture(70)))
        ]
    );
}

#[test]
fn pending_simple_load_without_a_map_leaves_health_and_resources_to_the_archive() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default().allocating(Some(UnitHandle::fixture(70)));
    create_at_point(
        &mut h,
        Some(UnitClassHandle::fixture(1)),
        Some(PlayerHandle::fixture(50)),
        [0.; 3],
        -10000,
        -10000,
        None,
        0.0,
        sim_world,
    );
    assert_eq!(h.allocations, [(1, 50, Placement::Tile { tile: [-10000, -10000], initialize: false })]);
    assert_eq!(
        h.notices,
        [
            CreationEvent::Publish(Publication::Pending {
                player: Some(PlayerHandle::fixture(50)),
                unit: Some(UnitHandle::fixture(70))
            }),
            CreationEvent::Release(Some(UnitHandle::fixture(70))),
        ]
    );
}

#[test]
fn a_complex_unit_is_grounded_turned_and_levelled_on_the_map() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default().complex(1).pitch().allocating(Some(UnitHandle::fixture(80)));
    h.grounded = Some([3.5, 4.5, 2.25]);
    h.projected = Some([3.5, 4.5, 2.]);
    h.leveled = Some(2.5);
    let made = create_at_point(
        &mut h,
        Some(UnitClassHandle::fixture(1)),
        Some(PlayerHandle::fixture(50)),
        [3.5, 4.5, 0.0],
        3,
        4,
        Some(crate::ids::MapHandle::fixture(9)),
        1.0,
        sim_world,
    );
    assert_eq!(made, Some(UnitHandle::fixture(80)));
    assert_eq!(h.ground_calls, [(1, [3.5, 4.5, 2.])]);
    assert_eq!(h.pitch_maps, [Some(crate::ids::MapHandle::fixture(9))]);
    assert!(h.roll_maps.is_empty());
    assert_eq!(h.levels, [2.25]);
    let Placement::Complex { matrix, .. } = h.allocations[0].2 else { panic!() };
    assert_eq!(matrix[2][3], 2.5);
    assert_eq!(h.notices[0], CreationEvent::ComplexCreated(Some(UnitHandle::fixture(80))));
}

#[test]
fn placement_reads_the_current_class_and_only_reorients_tile_creations() {
    let mut world = crate::World::new();
    let class = world.unit_classes_mut().insert(crate::ids::ClassId::new(1), crate::world::UnitClass::new());
    let (id, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    world.units_mut().get_mut(id).unwrap().complex.planet_id = 9;
    let orientation = GeOrientation { yaw: 1.5, pitch: 0.25, roll: -0.5 };
    settle_complex(&mut world, Some(class), Some(unit), Some(orientation));
    assert_eq!(world.units().get(id).unwrap().complex.planet_id, 9);
    world.unit_classes_mut().by_handle_mut(class).unwrap().fields.domains = Domains::AIR;
    settle_complex(&mut world, Some(class), Some(unit), None);
    let placed = &world.units().get(id).unwrap().complex;
    assert_eq!(placed.planet_id, 1);
    assert_eq!(placed.orientation, orientation);
}

#[test]
fn base_create_unit_faces_pi_and_lists_the_shot() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default()
        .complex(1)
        .allocating(Some(UnitHandle::fixture(80)))
        .unit_type(known::unit::B_AIRPORT)
        .domains(crate::unit_ids::Domains::AIR);
    let player = PlayerHandle::fixture(50);
    h.placed_for = Some(player);
    let made = base_create_unit(
        &mut h,
        Some(UnitClassHandle::fixture(1)),
        3,
        4,
        RecordedPlayer::from(crate::ids::PlayerId::new(2).unwrap()),
        false,
        None,
        sim_world,
    );
    assert_eq!(made, Some(UnitHandle::fixture(80)));
    assert_eq!(h.projections[0][..2], [3.5, 4.5]);
    assert_eq!(h.orientation(Some(UnitHandle::fixture(80))).yaw, YAW_PI);
    assert_eq!(h.planet_units, [80]);
    assert!(h.notices.windows(2).any(|events| events
        == [
            CreationEvent::ComplexCreated(Some(UnitHandle::fixture(80))),
            CreationEvent::UnitMedia { unit: Some(UnitHandle::fixture(80)), foundation: false },
        ]));
    assert!(h.notices.contains(&CreationEvent::Publish(Publication::Place {
        unit: Some(UnitHandle::fixture(80)),
        complex: Some(UnitHandle::fixture(80)),
        creator: None,
        player: Some(player),
        foundation: false,
        keep: false
    })));
    assert!(h.notices.ends_with(&[
        CreationEvent::Publish(Publication::Count { unlisted: Some(Some(UnitHandle::fixture(80))) }),
        CreationEvent::Release(Some(UnitHandle::fixture(80)))
    ]));
}

#[test]
fn base_create_unit_at_floors_the_point_and_keeps_the_foundation_unloaded() {
    let sim_world = &mut crate::World::new();
    let mut m = GeTransformation::IDENTITY.m;
    m[0][3] = -0.5;
    m[1][3] = 7.25;
    let mut h = Mock::default().complex(0).allocating(Some(UnitHandle::fixture(70)));
    base_create_unit_at(
        &mut h,
        Some(UnitClassHandle::fixture(1)),
        m,
        RecordedPlayer::from(crate::ids::PlayerId::new(2).unwrap()),
        true,
        None,
        sim_world,
    );
    assert_eq!(h.allocations[0].2, Placement::Tile { tile: [-1, 7], initialize: true });
    assert!(!h.notices.iter().any(|e| matches!(e, CreationEvent::Publish(Publication::Count { unlisted: Some(_) }))));
    assert!(h.notices.contains(&CreationEvent::UnitMedia { unit: Some(UnitHandle::fixture(70)), foundation: true }));
}

#[test]
fn replant_farm_plants_the_eight_plots_around_the_unit() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default().tile_size(2).with_coords(10, 20);
    h.farm = Some(ClassId::new(0x2a));
    h.takes = true;
    replant_farm(&mut h, Some(UnitHandle::fixture(2)), Some(PlayerHandle::fixture(3)), sim_world);
    // the 3x3 grid from (8, 22) by steps of 2; the centre plot (10, 20) is skipped
    assert_eq!(h.spawn_tiles.len(), 8);
    assert_eq!(h.spawn_tiles[0].2, [8, 22]);
    assert_eq!(h.spawn_tiles[0].1, 0);
    assert_eq!(h.moves[0].1, [8, 22]);
    assert!(!h.edits.iter().any(|(_, _, e)| matches!(e, UnitEdit::Transform(_))));
}

#[test]
fn preview_counts_the_plots_the_granary_can_plant() {
    let plot = FarmPlot {
        kind: ClassId::new(42),
        class: None,
        center: [10, 20],
        size: 2,
        owner: crate::ids::PlayerId::new(1).unwrap(),
        technology: Some(TechnologyId::new(0)),
    };
    let all = |_, _| true;
    let mut tested = Vec::new();
    assert_eq!(
        plot.count_available(all, |at| {
            tested.push(at);
            true
        }),
        8
    );
    let mut host = Mock::default().tile_size(2).with_coords(10, 20);
    host.farm = Some(ClassId::new(42));
    host.takes = true;
    replant_farm(&mut host, Some(UnitHandle::fixture(2)), Some(PlayerHandle::fixture(3)), &mut crate::World::new());
    assert_eq!(tested, host.spawn_tiles.iter().map(|s| s.2).collect::<Vec<_>>());
    assert_eq!(plot.count_available(all, |[x, _]| x < 10), 3);
    assert_eq!(plot.count_available(all, |[x, y]| x < 10 && y < 22), 2);
    assert_eq!(plot.count_available(all, |_| false), 0);
}

#[test]
fn preview_skips_occupancy_checks_for_any_partly_unexplored_plot() {
    for kind in [ClassId::new(42), known::unit::B_ROBOTIC_FARM] {
        let plot = FarmPlot {
            kind,
            class: None,
            center: [10, 20],
            size: 2,
            owner: crate::ids::PlayerId::new(1).unwrap(),
            technology: Some(TechnologyId::new(0)),
        };
        let count = plot.count_available(
            |x, y| (x, y) != (13, 23),
            |at| {
                assert_ne!(at, [12, 22]);
                true
            },
        );
        assert_eq!(count, 7);
        assert_eq!(plot.count_available(|_, _| false, |_| panic!("unexplored")), 0);
    }
}

#[test]
fn size_five_replant_preserves_the_double_offset_and_original_piece_indices() {
    let plot = FarmPlot {
        kind: ClassId::new(42),
        class: None,
        center: [10, 20],
        size: 5,
        owner: crate::ids::PlayerId::GAIA,
        technology: Some(TechnologyId::new(0)),
    };
    assert_eq!(
        plot.positions().collect::<Vec<_>>(),
        [
            (0, [0, 30]),
            (1, [5, 30]),
            (2, [10, 30]),
            (3, [0, 25]),
            (4, [5, 25]),
            (5, [10, 25]),
            (6, [0, 20]),
            (7, [5, 20]),
        ]
    );
}

#[test]
fn replant_farm_stops_when_the_player_cannot_produce() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default().tile_size(1);
    h.takes = true;
    replant_farm(&mut h, Some(UnitHandle::fixture(2)), Some(PlayerHandle::fixture(3)), sim_world);
    assert!(h.spawn_tiles.is_empty());
}

#[test]
fn a_wall_farm_turns_its_pieces() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default().tile_size(1);
    h.farm = Some(known::unit::B_ROBOTIC_FARM);
    h.takes = true;
    replant_farm(&mut h, Some(UnitHandle::fixture(2)), Some(PlayerHandle::fixture(3)), sim_world);
    // the corner pieces (0, 2, 6, 8) are animated; the centre (4) is the unit's own tile
    assert_eq!(h.animations.iter().map(|a| a.1).collect::<Vec<_>>(), [0xb; 4]);
    assert_eq!(h.edits.iter().filter(|(_, _, e)| matches!(e, UnitEdit::Transform(_))).count(), 8);
}

#[test]
fn remains_rise_to_a_minimum_height() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock { placement: true, ..Default::default() };
    let site = RemainsSite {
        class: UnitClassHandle::fixture(40),
        transform: GeTransformation::IDENTITY,
        tile: [0, 0],
        size: 1,
        human: true,
    };
    let (request, mut transform) = site.placement(Some(UnitHandle::fixture(2)));
    assert!(h.find_placement(&request, &mut transform.m, sim_world));
    spawn_placed_remains(&mut h, request, transform, sim_world);
    let search = h.placements[0];
    assert!(!search.corners && !search.include_center && !search.face_point && !search.linked);
    assert_eq!(h.placements[0].target, Some(UnitHandle::fixture(2)));
    assert_eq!(h.spawn_points.len(), 1);
    let (class, creator, m, _) = h.spawn_points[0];
    assert_eq!((class, creator, m[2][3]), (40, 0, 0.3));
}

#[test]
fn a_shot_is_created_where_the_launch_puts_it_and_armed() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default()
        .with_tile(1)
        .allocating(Some(UnitHandle::fixture(90)))
        .with_complex(Some(UnitHandle::fixture(91)));
    h.projectile = Some(UnitClassHandle::fixture(30));
    h.attack_goal = Some(GoalId::fixture(92));
    h.creation.creation_effect = GraphicEffectId::from_handle(1);
    h.velocity = 2.5;
    launch_shot(
        &mut h,
        Some(UnitClassHandle::fixture(1)),
        Some(UnitHandle::fixture(2)),
        Some(UnitHandle::fixture(60)),
        [5.0, 6.0, 0.0],
        None,
        sim_world,
    );
    assert_eq!(h.launch_tags, [TAG_CBLS]);
    assert!(h.notices.contains(&CreationEvent::Attach {
        unit: Some(UnitHandle::fixture(90)),
        effect: GraphicEffectId::from_handle(1).unwrap(),
        keep: false
    }));
    assert_eq!(h.assigned, [(91, GoalId::fixture(92))]);
    assert!(h.edits.iter().any(|(_, _, e)| matches!(e, UnitEdit::Velocity(2.5))));
    assert!(h.edits[..h.launches[0].0]
        .iter()
        .any(|&(_, target, edit)| target == 91 && matches!(edit, UnitEdit::Height(_))));
    assert_eq!(h.launches[0].1, 30);
    assert!(h.projections_to_tile.is_empty());
}

#[test]
fn a_carried_cargo_is_launched_instead_of_a_new_shot() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default().with_complex(Some(UnitHandle::fixture(77)));
    h.class_by_unit.insert(UnitHandle::fixture(77), UnitClassHandle::fixture(33));
    h.velocity = 2.5;
    launch_shot(
        &mut h,
        Some(UnitClassHandle::fixture(1)),
        Some(UnitHandle::fixture(2)),
        None,
        [5.0, 6.0, 0.0],
        Some(UnitHandle::fixture(77)),
        sim_world,
    );
    assert!(!h.projections_to_tile.is_empty());
    assert!(h.spawn_tiles.is_empty());
    assert_eq!(h.launches[0].1, 33);
    assert_eq!(h.attacks.len(), 1);
    assert_eq!(h.assigned, [(77, GoalId::fixture(77))]);
    assert_eq!(h.owners, [(77, 2)]);
}

#[test]
fn without_a_turret_part_the_turret_launch_is_a_plain_shot() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default().with_tile(1);
    h.velocity = 2.5;
    launch_from_turret(
        &mut h,
        Some(UnitClassHandle::fixture(1)),
        Some(UnitHandle::fixture(2)),
        None,
        [1.0, 2.0, 0.0],
        sim_world,
    );
    assert_eq!(h.tag_reads, [2]);
    assert_eq!(h.launch_tags, [TAG_CBLS]);
}

#[test]
fn the_turret_launch_fires_from_the_part() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default().allocating(Some(UnitHandle::fixture(90)));
    h.turret = Some(2);
    h.velocity = 2.5;
    launch_from_turret(
        &mut h,
        Some(UnitClassHandle::fixture(1)),
        Some(UnitHandle::fixture(2)),
        None,
        [1.0, 2.0, 0.0],
        sim_world,
    );
    assert_eq!(h.spawn_points[0].1, 2);
    assert_eq!(h.turret_reads, [2]);
    assert_eq!(h.launch_tags, [TAG_CBLT]);
    assert!(h.notices.is_empty());
    assert!(h.edits.iter().any(|(_, _, e)| matches!(e, UnitEdit::Velocity(2.5))));
}

#[test]
fn a_dying_unit_spawns_plays_and_stops() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock { sound_params: [0.5, 0.25, 1.], ..Default::default() };
    h.death_audio = 7;
    h.creation.death_effect = GraphicEffectId::from_handle(8);
    unit_died(&mut h, Some(UnitClassHandle::fixture(1)), Some(UnitHandle::fixture(2)), sim_world);
    assert_eq!(h.death_calls, [(1, 2)]);
    assert!(h.notices.contains(&CreationEvent::Attach {
        unit: Some(UnitHandle::fixture(2)),
        effect: GraphicEffectId::from_handle(8).unwrap(),
        keep: false
    }));
    assert_eq!(h.sounds_played, [(7, [0.5, 0.25, 1.])]);
    assert_eq!(h.animations, [(2, 4)]);
    assert_eq!(h.path_drops, [(2, h.log.len(), h.edits.len())]);
}

#[test]
fn an_icbm_dies_silently() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default().unit_type(known::unit::CP_ICBM);
    h.wall = true;
    h.death_audio = 7;
    h.creation.death_effect = GraphicEffectId::from_handle(8);
    unit_died(&mut h, Some(UnitClassHandle::fixture(1)), Some(UnitHandle::fixture(2)), sim_world);
    assert!(h.sounds_played.is_empty() && h.notices.is_empty());
    assert!(h.animations.is_empty());
}

#[test]
fn a_safe_location_is_sought_by_computer_players_only() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock { escape: Some([1.0, 2.0]), ..Default::default() };
    find_safe_location(&mut h, Some(UnitHandle::fixture(2)), sim_world);
    assert!(h.start_actions.is_empty() && h.path_drops.is_empty());
    let mut h = Mock { computer: true, ..Default::default() };
    h.new_goal_2d = Some(GoalId::fixture(44));
    h.escape = Some([1.0, 2.0]);
    find_safe_location(&mut h, Some(UnitHandle::fixture(2)), sim_world);
    assert_eq!(h.start_actions[0].1, EEUnitActionID::kActionPrepareToMove);
    assert_eq!(h.assigned, [(2, GoalId::fixture(44))]);
}

#[test]
fn a_goalless_unit_walks_to_its_tile_centre() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default().with_coords(4, 5).at_height(1.5);
    h.forced_move = Some(GoalId::fixture(5));
    move_to_tile_centre(&mut h, Some(UnitHandle::fixture(2)), sim_world);
    assert_eq!(h.locations_3d[0], [4.5, 5.5, 1.5]);
    h.flying = Some(10.0);
    move_to_tile_centre(&mut h, Some(UnitHandle::fixture(2)), sim_world);
    assert_eq!(h.locations_3d[1], [4.5, 5.5, 10.0]);
}

#[test]
fn a_unit_with_a_goal_steps_toward_its_tile_centre() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default().with_goal(Some(GoalId::fixture(3))).with_coords(4, 5).with_physical([4.5, 4.0, 0.0]);
    move_to_tile_centre(&mut h, Some(UnitHandle::fixture(2)), sim_world);
    assert_eq!(h.orientation(Some(UnitHandle::fixture(2))).yaw, 0.0);
    assert_eq!(h.tile_updates, [(2, 1, [4.5, 6.25, 0.0])]);
}

#[test]
fn a_created_unit_is_set_up_in_order() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default();
    base_unit_created(&mut h, Some(UnitClassHandle::fixture(1)), Some(UnitHandle::fixture(2)), sim_world);
    assert_eq!(h.restored, [2]);
    assert_eq!(h.class_actions, [(1, 2, 0, 4)]);
    assert_eq!(h.start_actions[0].1, EEUnitActionID::kActionIdle);
    assert_eq!(
        h.edits,
        [
            (0, 2, UnitEdit::HealDelayFrom(Some(UnitClassHandle::fixture(1)))),
            (0, 2, UnitEdit::RememberMaxHitPoints),
            (0, 2, UnitEdit::Velocity(0.)),
            (0, 2, UnitEdit::LoadoutFrom(Some(UnitClassHandle::fixture(1))))
        ]
    );
}

#[test]
fn a_farm_placement_preserves_signed_tile_coordinates() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default().tile_size(2).with_coords(-9998, 5);
    h.farm = Some(ClassId::new(0x2a));
    h.takes = true;
    replant_farm(&mut h, Some(UnitHandle::fixture(2)), Some(PlayerHandle::fixture(3)), sim_world);
    assert_eq!(h.spawn_tiles[0].2, [-10000, 7]);
}

#[test]
fn the_launch_tags_are_ee_combat_tags() {
    // EE_COMBAT_TAG(a, b, c, d) = a | b << 8 | c << 16 | d << 24
    assert_eq!(TAG_CBLS, 0x534c_4243);
    assert_eq!(TAG_CBLT, 0x544c_4243);
}

#[test]
fn transform_chains_are_owned_by_each_launch() {
    let identity = flatten(&GeTransformation::IDENTITY);
    let mut lift = identity;
    lift[11] = 2.0;
    let mut mock =
        Mock { launch_tag: Some(TagChain { point: [0.0, 0.0, 3.0], transforms: vec![lift] }), ..Default::default() };
    let mut first = EeCombatLaunchIn { location: identity, point_count: 1, scale: 1.0, ..Default::default() };
    let chain = mock.launch_tag.take();
    let result = chained_launch(&mut mock, &mut first, chain, TAG_CBLS, Default::default());
    assert_eq!(result.launch[11], 5.0);
    assert_eq!(first.chain, 1);
    let mut second = EeCombatLaunchIn { location: identity, scale: 1.0, ..Default::default() };
    let result = chained_launch(&mut mock, &mut second, None, TAG_CBLS, Default::default());
    assert_eq!(result.launch[11], 0.5);
    assert_eq!(second.chain, 0);
}

#[test]
fn tag_offset_applies_child_before_parent() {
    let mut child = GeTransformation::IDENTITY;
    child.m[0][3] = 3.0;
    let mut parent = GeTransformation::IDENTITY;
    parent.m[0][0] = 2.0;
    let chain = TagChain { point: [1.0, -2.0, 5.0], transforms: vec![flatten(&child), flatten(&parent)] };
    assert_eq!(chain.offset(), Ge3DPoint::new(8.0, -2.0, 5.0));
}

#[test]
fn counting_an_unlisted_unit_publishes_it_in_the_same_world() {
    let mut w = crate::World::new();
    let class = w.unit_classes_mut().insert(crate::ids::ClassId::new(2), crate::world::UnitClass::new());
    let (id, unit) = w.units_mut().insert(Box::new(crate::world::Unit::new(false)), false);
    w.units_mut().get_mut(id).unwrap().rts.unit_id = u32::MAX;
    assert!(Publication::Count { unlisted: None }.publish(&mut w, Some(class)).is_none());
    assert!(!w.units().get(id).unwrap().rts.in_unit_store);
    assert!(Publication::Count { unlisted: Some(Some(unit)) }.publish(&mut w, Some(class)).is_none());
    assert!(w.units().get(id).unwrap().rts.in_unit_store);
    assert_eq!(w.unit_classes().by_handle(class).unwrap().fields.num_units, 2);
    assert_eq!(w.unit_store.unlisted_objects(), [unit]);
}

#[test]
fn remains_resolve_the_original_class_size_and_live_players_kind() {
    use crate::ids::{ClassId, PlayerId};
    use crate::units::player_kind::EeUnitsPlayerKindTag;
    use crate::world::{player::Player, Unit, UnitClass};
    let mut w = crate::World::new();
    let source = ClassId::new(4);
    let target = ClassId::new(5);
    let mut class = UnitClass::new();
    class.links.remains_class = Some(target);
    class.fields.tile_size = 3;
    let handle = w.unit_classes_mut().insert(source, class);
    let id = PlayerId::new(1).unwrap();
    let mut player = Box::new(Player::new());
    player.kind.kind = EeUnitsPlayerKindTag::Human;
    w.set_player(id, player);
    let mut u = Box::new(Unit::new(true));
    u.rts.player = Some(id);
    u.rts.tile_xy = Some([-1, 5]);
    u.physical_model.location.m[0][3] = 3.75;
    let (_, unit) = w.units_mut().insert(u, true);
    let query = crate::units::unit_queries::UnitQueries { class: Some(handle), unit };
    assert!(query.resolve(&w).dispatch().unwrap().remains().is_none());
    let other = w.unit_classes_mut().insert(target, UnitClass::new());
    let site = query.resolve(&w).dispatch().unwrap().remains().unwrap();
    assert_eq!((site.class, site.tile, site.size), (other, [-1, 5], 3));
    assert_eq!(site.transform.m[0][3], 3.75);
    assert!(site.human);
    let no_unit = crate::units::unit_queries::UnitQueries { class: Some(handle), unit: None::<UnitHandle> };
    let missing = no_unit.resolve(&w).dispatch().unwrap().remains().unwrap();
    assert!(!missing.human);
    assert_eq!(missing.tile, [0; 2]);
    assert_eq!(missing.transform.m, GeTransformation::IDENTITY.m);
}

#[test]
fn shot_resolves_launcher_projectile_and_source_separately_then_rechecks_special() {
    use crate::ids::{ClassId, PlayerId};
    use crate::units::step::UnitStep;
    use crate::world::{Player, Unit, UnitClass, UnitClassUpgrade};
    let mut world = crate::World::new();
    let owner = PlayerId::new(1).unwrap();
    let mut player = Box::new(Player::new());
    player.rts.player_id = crate::ids::PlayerId::new(4).unwrap();
    world.set_player(owner, player);
    let fallback = world.unit_classes_mut().insert(ClassId::new(0), UnitClass::new());
    let source = ClassId::new(4);
    let mut base = UnitClass::new();
    base.fields.unit_type = known::unit::SP15_CAPITAL_SHIP;
    world.unit_classes_mut().insert(source, base);
    let bomb = ClassId::new(5);
    let mut warhead = UnitClass::new();
    warhead.fields.category = EEUnitCategory::kUnitCategoryBomb;
    let projectile = world.unit_classes_mut().insert(bomb, warhead);
    let mut launcher = UnitClass::new();
    launcher.fields.category = EEUnitCategory::kUnitCategoryBuilding;
    launcher.fields.has_special_attack = true;
    launcher.links.projectile_class = Some(bomb);
    let class = world.unit_classes_mut().insert(ClassId::new(6), launcher);
    let mut stats = UnitClassUpgrade::new(Some(source));
    stats.fields.scale = 0.75;
    let mut unit = Box::new(Unit::new(true));
    unit.rts.player = Some(owner);
    unit.unit.unit_class = Some(source);
    unit.unit.stats = Some(world.register_upgrade(stats));
    unit.complex.weapon_tag_point = 3;
    unit.complex.turret_angles = vec![1.25, -0.5];
    unit.complex.velocity = 0.625;
    unit.physical_model.location.m[2][3] = 3.;
    unit.physical_model.location.m[1][3] = 3.25;
    let (key, handle) = world.units_mut().insert(unit, true);
    let (mount, scale, yaw) = TurretLaunch::read(&world, Some(handle), 1);
    assert_eq!((mount.m[1][3], scale, yaw), (3.25, 0.75, -0.5));
    let mut parts = [crate::units::turret::EeUnitsTurretPart::default(); 2];
    let input =
        crate::units::turret::EeUnitsTurretsIn { alive: true, turn_rate: 10., tick_seconds: 0.1, ..Default::default() };
    UnitStep::new(&mut world, handle, false).turn_mounts(&input, &mut parts);
    assert_eq!(world.units().get(key).unwrap().complex.turret_angles, [0.25, 0.]);
    let (shot_id, created) = world.units_mut().insert(Box::new(Unit::new(true)), false);
    let stats = world.units().get(key).unwrap().unit.stats;
    let created_record = world.units_mut().get_mut(shot_id).unwrap();
    created_record.unit.complex_unit = Some(shot_id);
    created_record.unit.stats = stats;
    assert_eq!(UnitStep::new(&mut world, handle, false).inherit_motion(Some(created)), Some(created));
    let launched = &world.units().get(shot_id).unwrap().complex;
    assert_eq!((launched.velocity, launched.height), (0.625, 3.));
    let shot = UnitStep::new(&mut world, handle, false).shot(Some(class));
    assert_eq!(shot.projectile, Some(projectile));
    assert_eq!(shot.unit_type, known::unit::SP15_CAPITAL_SHIP);
    assert!(shot.has_special && shot.bomb && shot.building && !shot.special);
    assert_eq!((shot.scale, shot.tag, shot.location.m[1][3]), (0.75, 3, 3.25));
    let prepared = shot.prepare(4, Default::default(), |index| {
        assert_eq!(index, 3);
        Some(TagChain { point: [1., 2., 3.], transforms: Vec::new() })
    });
    assert_eq!(prepared.chain.unwrap().point, [1., 2., 3.]);
    assert_eq!(UnitStep::new(&mut world, handle, false).special_shot(true), SpecialShot::Ordinary);
    world.units_mut().get_mut(key).unwrap().complex.is_special_attack = true;
    assert_eq!(UnitStep::new(&mut world, handle, false).special_shot(false), SpecialShot::Special);
    assert_eq!(
        UnitStep::new(&mut world, handle, false).special_shot(true),
        SpecialShot::Flaming { class: Some(fallback), player: crate::ids::PlayerId::new(4).unwrap() }
    );
    let power = known::civ_power::FLAMING_ARROWS;
    let index = power.row() as usize;
    world.tech_mut().civ_mut().powers.resize(index + 1, Default::default());
    world.tech_mut().civ_mut().powers[index] =
        crate::tech::civ::EeTechCivPower { id: power.raw(), unit_type: 5, ..Default::default() };
    assert_eq!(
        UnitStep::new(&mut world, handle, false).special_shot(true),
        SpecialShot::Flaming { class: Some(projectile), player: crate::ids::PlayerId::new(4).unwrap() }
    );
}

#[test]
fn buffered_launches_never_retry_tile_selection_or_clear_a_new_special_attack() {
    use crate::world::{Map, Unit};
    let mut world = crate::World::new();
    let mut map = Box::new(Map::new(1.));
    map.rts.size = 2;
    map.reserve_tiles(1);
    map.reset_grid(4);
    let (id, _) = map.take_next_tile(0.).unwrap();
    map.set_grid_slot(1, 1, Some(id));
    world.install_map(map);
    let mut source = Box::new(Unit::new(true));
    source.complex.is_special_attack = true;
    let (key, unit) = world.units_mut().insert(source, true);
    let mut pass = ShotPass {
        source: UnitQueries { unit: Some(unit), class: None },
        target: None,
        cargo: None,
        launch: GeTransformation::IDENTITY,
        tile: [1, 1],
        created: None,
        carried: None,
    };
    world.announce_result(false, vec![]);
    let ShotCall::Publish(next) = pass.advance(&mut world, ShotStage::Tile(false)) else {
        panic!("expected the launch site to be settled")
    };
    assert!(matches!(pass.advance(&mut world, next), ShotCall::Idle));
    let ShotCall::Publish(next) = pass.advance(&mut world, ShotStage::Clear) else {
        panic!("expected a completed special attack")
    };
    assert!(!world.units().get(key).unwrap().complex.is_special_attack);
    world.units_mut().get_mut(key).unwrap().complex.is_special_attack = true;
    assert!(matches!(pass.advance(&mut world, next), ShotCall::Spawn(None, crate::ids::PlayerId::GAIA)));
    assert!(world.units().get(key).unwrap().complex.is_special_attack);
    assert!(world.has_outputs());
}

#[test]
fn a_death_effect_can_replace_the_sound_without_restarting_the_effect() {
    use crate::world::{Unit, UnitClass};
    let mut world = crate::World::new();
    let mut class = UnitClass::new();
    class.links.death_effect = GraphicEffectId::from_handle(41);
    let class = world.unit_classes_mut().insert(crate::ids::ClassId::new(2), class);
    let (key, unit) = world.units_mut().insert(Box::new(Unit::new(true)), true);
    assert!(
        matches!(DeathMedia::read(&world, Some(class), Some(unit), false), DeathMedia::Effect(effect) if effect.handle() == 41)
    );
    let mut stats = crate::world::UnitClassUpgrade::new(None);
    stats.links.death_sound = Some(crate::ids::SoundObjectHandle::fixture(55));
    let handle = world.register_upgrade(stats);
    world.units_mut().get_mut(key).unwrap().unit.stats = Some(handle);
    assert!(
        matches!(DeathMedia::read(&world,Some(class),Some(unit),true),DeathMedia::Sound(cue,_) if cue.handle.raw()==55)
    );
    world.units_mut().get_mut(key).unwrap().unit.stats = Default::default();
    assert!(matches!(DeathMedia::read(&world, Some(class), Some(unit), true), DeathMedia::Done));
}

#[test]
fn immediate_death_uses_the_installed_gaia_seat_only_for_active_matches() {
    use crate::ids::{ClassId, PlayerId, TilePos};
    use crate::world::{Map, Player, Unit, UnitClass};

    let mut world = crate::World::new();
    let mut map = Box::new(Map::new(1.));
    map.rts.size = 2;
    map.reserve_tiles(1);
    map.reset_grid(4);
    let (index, _) = map.take_next_tile(0.).unwrap();
    map.set_grid_slot(1, 0, Some(index));
    world.install_map(map);
    let mut source = UnitClass::new();
    source.links.death_class = Some(ClassId::new(3));
    let class = world.unit_classes_mut().insert(ClassId::new(2), source);
    let death = world.unit_classes_mut().insert(ClassId::new(3), UnitClass::new());
    let mut dying = Box::new(Unit::new(true));
    dying.rts.tile = Some(TilePos::new(1, 0));
    dying.rts.tile_xy = Some([1, 0]);
    dying.rts.player = PlayerId::new(1);
    dying.unit.unit_class = Some(ClassId::new(2));
    let (id, unit) = world.units_mut().insert(dying, true);
    let query = crate::units::unit_queries::UnitQueries { class: Some(class), unit };
    let mut gaia = Box::new(Player::new());
    gaia.rts.player_id = crate::ids::PlayerId::new(0).unwrap();
    world.set_player(PlayerId::new(0).unwrap(), gaia);
    assert!(query.resolve(&world).dispatch().unwrap().immediate().is_none());
    world.set_standalone_rate(2, 1.);
    assert_eq!(
        query.resolve(&world).dispatch().unwrap().immediate(),
        Some((death, crate::ids::PlayerId::GAIA, [1, 0]))
    );
    world.units_mut().get_mut(id).unwrap().rts.tile = None;
    assert!(query.resolve(&world).dispatch().unwrap().immediate().is_none());
}

#[test]
fn death_spawn_takes_the_containers_position_but_the_dying_units_owner() {
    use crate::ids::{ClassId, PlayerId};
    use crate::world::{Player, Unit, UnitClass};
    let mut world = crate::World::new();
    let mut source = UnitClass::new();
    source.links.death_spawn_class = Some(ClassId::new(3));
    let class = world.unit_classes_mut().insert(ClassId::new(2), source);
    let id = PlayerId::new(1).unwrap();
    let mut player = Box::new(Player::new());
    player.rts.player_id = crate::ids::PlayerId::new(6).unwrap();
    world.set_player(id, player);
    let mut container = Box::new(Unit::new(true));
    container.rts.tile_xy.get_or_insert_default()[0] = 42;
    container.physical_model.location.m[1][3] = 18.0;
    let (carrier, _) = world.units_mut().insert(container, true);
    let mut unit = Box::new(Unit::new(true));
    unit.rts.player = Some(id);
    unit.rts.tile_xy.get_or_insert_default()[0] = -4;
    unit.unit.unit_class = Some(ClassId::new(2));
    unit.complex.container = Some(carrier);
    let (_, u) = world.units_mut().insert(unit, true);
    let query = crate::units::unit_queries::UnitQueries { class: Some(class), unit: u };
    assert!(query.resolve(&world).dispatch().unwrap().spawn().is_none());
    let target = world.unit_classes_mut().insert(ClassId::new(3), UnitClass::new());
    let (record, source_class) = crate::units::rec::unit_and_class_in(&world, u).unwrap();
    world.shared.camera.set_free(true);
    assert!(death_spawn(&world, record, source_class).is_none());
    world.shared.camera.set_free(false);
    let spawned = death_spawn(&world, record, source_class).unwrap();
    assert_eq!(
        (spawned.class, spawned.tile[0], spawned.position[1], spawned.owner),
        (target, 42, 18., PlayerId::new(6))
    );
    world.units_mut().remove(carrier);
    world.units_mut().insert(Box::new(Unit::new(true)), true);
    assert_eq!(query.resolve(&world).dispatch().unwrap().spawn().unwrap().tile[0], -4);
}

#[test]
fn pending_and_placement_own_distinct_holders_in_the_creation_world() {
    let mut w = crate::World::new();
    let id = crate::ids::PlayerId::new(1).unwrap();
    let mut p = Box::new(crate::world::Player::new());
    p.lists = Some(Box::default());
    w.set_player(id, p);
    let player = w.player_key(id);
    let (key, unit) = w.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    let (other, second) = w.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    let start = w.units().holders(key).unwrap();
    let before = w.units().holders(other).unwrap();
    let mut record = crate::world::UnitClass::new();
    record.links.attached_effect = GraphicEffectId::from_handle(55);
    let class = w.unit_classes_mut().insert(crate::ids::ClassId::new(2), record);
    assert!(Publication::Pending { player, unit: Some(unit) }.publish(&mut w, Some(class)).is_none());
    assert!(Publication::Place {
        player,
        unit: Some(second),
        creator: None,
        complex: Some(second),
        foundation: false,
        keep: true
    }
    .publish(&mut w, Some(class))
    .is_none());
    assert_eq!(w.unit_classes().by_handle(class).unwrap().fields.num_units, 1);
    use crate::world::{
        effects::{EffectPlace, EffectRequest},
        outputs::Output,
    };
    assert_eq!(
        w.take_outputs().unwrap(),
        [Output::Effect {
            request: EffectRequest {
                graphic_effect: GraphicEffectId::from_handle(55),
                place: EffectPlace::Unit { unit: Some(second), keeps_unit: true, tag_point: 0, goal_index: 0 }
            },
            reserved: None
        }]
    );
    assert_eq!(w.units().holders(key), Some(start + 1));
    assert_eq!(w.units().holders(other), Some(before + 2));
    assert_eq!(w.active_lists.placements, [(second, None)]);
    let lists = w.player(id).unwrap().lists.as_deref().unwrap();
    assert_eq!(lists.pending, [unit, second]);

    w.unit_classes_mut().by_handle_mut(class).unwrap().fields.unit_type = known::unit::B_AIRPORT;
    let (_, third) = w.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    let Airport { unit, keep, foundation, player: slot, plan } = Publication::Place {
        player,
        unit: Some(third),
        creator: None,
        complex: Some(third),
        foundation: true,
        keep: false,
    }
    .publish(&mut w, Some(class))
    .unwrap();
    assert_eq!(
        (unit, keep, foundation, slot),
        (Some(third), false, true, w.player_by_handle(player).unwrap().player_id())
    );
    drop(plan);
    assert!(!w.has_outputs(), "airport attachment must wait until runway callbacks return");
}

#[test]
fn farm_plan_reads_the_requested_slot_and_signed_plot_position() {
    let mut world = crate::World::new();
    let mut class = crate::world::UnitClass::new();
    class.fields.tile_size = 5;
    class.fields.technology = Some(TechnologyId::new(98));
    let handle = world.unit_classes_mut().insert(crate::ids::ClassId::new(42), class);
    let mut plot = Box::new(crate::world::Unit::new(true));
    plot.rts.tile_xy = Some([-3, 7]);
    let (_, unit) = world.units_mut().insert(plot, true);
    let p = FarmPlot::read(&world, (Some(unit), None), ClassId::new(42)).unwrap();
    assert_eq!(
        (p.kind, p.class, p.center, p.size, p.owner, p.technology),
        (ClassId::new(42), Some(handle), [-3, 7], 5, crate::ids::PlayerId::GAIA, Some(TechnologyId::new(98)))
    );
    assert!(FarmPlot::read(&world, (Some(unit), None), ClassId::new(43)).is_none());
}

#[test]
fn tile_creation_projects_only_units_that_need_a_transform() {
    let sim_world = &mut crate::World::new();
    let mut simple = Mock::default().allocating(Some(UnitHandle::fixture(79)));
    base_create_unit(
        &mut simple,
        Some(UnitClassHandle::fixture(1)),
        2,
        3,
        RecordedPlayer::from(crate::ids::PlayerId::new(2).unwrap()),
        false,
        None,
        sim_world,
    );
    assert!(simple.projections.is_empty());
    let mut path = Mock::default().allocating(Some(UnitHandle::fixture(80))).unit_type(known::unit::PATHPOINT);
    path.projected = Some([2.5, 3.5, 6.25]);
    base_create_unit(
        &mut path,
        Some(UnitClassHandle::fixture(1)),
        2,
        3,
        RecordedPlayer::from(crate::ids::PlayerId::new(2).unwrap()),
        false,
        None,
        sim_world,
    );
    assert_eq!(path.projections, [[2.5, 3.5, 0.]]);
    assert_eq!(path.levels, [6.25]);
}

#[test]
fn a_weapon_on_a_part_binds_the_complex_owner_before_inheriting_motion() {
    use crate::ids::ClassId;
    use crate::world::{
        game_hooks::{GameWorld, TestOwner},
        GoalKind, Unit, UnitClass, UnitClassUpgrade,
    };
    let mut w = crate::World::new();
    w.goals_mut().enable_fixture_orders();
    let class_id = ClassId::new(4);
    let class = w.unit_classes_mut().insert(class_id, UnitClass::new());
    let mut source = Box::new(Unit::new(true));
    source.complex.velocity = 0.625;
    source.physical_model.location.m[2][3] = 3.;
    let (launcher, source) = w.units_mut().insert(source, false);
    let (target_id, target) = w.units_mut().insert(Box::new(Unit::new(true)), false);
    let mut body = Box::new(Unit::new(true));
    body.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    body.unit.stats = Some(w.register_upgrade(UnitClassUpgrade::new(Some(class_id))));
    w.units_mut().name(&mut body);
    crate::units::goals::grow_unit_goal_queues(&mut body, 1);
    let (id, complex) = w.units_mut().insert(body, false);
    let mut part = Box::new(Unit::new(false));
    part.unit.complex_unit = Some(id);
    let (_, shot) = w.units_mut().insert(part, false);
    let owner: &dyn GameWorld = &TestOwner(std::sync::Mutex::new(w));
    let weapon = Projectile::Weapon { class: Some(class), target: Some(target) };
    assert_eq!(
        owner.update(|sim_world| weapon.arm(owner, Some(source), Some(shot), [1., 2., 0.], sim_world)),
        Some(complex)
    );
    owner.inspect(|world| {
        let c = &world.units().get(id).unwrap().complex;
        assert_eq!(c.owner, Some(launcher));
        assert_eq!(c.launcher_class, Some(class_id));
        assert_eq!((c.velocity, c.height), (0.625, 3.));
        assert_eq!(world.units().holders(launcher), Some(2));
        assert_eq!(world.units().holders(target_id), Some(2));
        let goal = c.active_goal.unwrap();
        let Some(GoalKind::AttackUnit(a)) = world.goals().kind_state(goal) else { panic!("missing attack") };
        assert_eq!((a.attacker, a.target), (Some(complex), Some(target)));
    });
}

#[test]
fn death_spawn_reserves_its_ground_order_before_the_previous_owner_retires() {
    use crate::units::step::UnitStep;
    use crate::world::{GoalKind, Unit};
    let mut w = crate::World::new();
    w.goals_mut().enable_fixture_orders();
    let (launcher, source) = w.units_mut().insert(Box::new(Unit::new(true)), false);
    let (previous, old) = w.units_mut().insert(Box::new(Unit::new(false)), false);
    let mut body = Box::new(Unit::new(true));
    body.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    body.unit.unit_class = Some(crate::ids::ClassId::new(3));
    body.complex.owner = Some(previous);
    w.units_mut().name(&mut body);
    crate::units::goals::grow_unit_goal_queues(&mut body, 1);
    let (id, shot) = w.units_mut().insert(body, false);
    let point = [1., 2., 0.3];
    let mut launch =
        Arming { projectile: Projectile::Death, source: Some(source), shot: Some(shot), point, ground: None };
    let ArmResult::Release(link, last) = launch.advance(UnitStep::for_tick(&mut w, shot), ArmStage::Launcher) else {
        panic!("expected final release");
    };
    assert_eq!(last.unit, Some(old));
    let c = &w.units().get(id).unwrap().complex;
    assert_eq!(c.owner, Some(previous));
    assert_eq!(c.launcher_class, Some(crate::ids::ClassId::new(3)));
    assert!(c.goal_state.is_none());
    let goal = launch.ground.unwrap();
    assert!(
        matches!(w.goals().kind_state(goal), Some(GoalKind::AttackGround(g)) if g.target == point.map(f32::to_bits))
    );
    w.units_mut().remove(previous).unwrap();
    let next = launch.advance(UnitStep::for_tick(&mut w, shot), ArmStage::Owner(link));
    assert!(matches!(next, ArmResult::Armed(h) if h == Some(shot)));
    let c = &w.units().get(id).unwrap().complex;
    assert_eq!(c.owner, Some(launcher));
    assert_eq!(w.units().holders(launcher), Some(2));
    assert_eq!(c.projectile_start, Ge3DPoint::new(1., 2., 0.3));
    assert_eq!(c.active_goal.unwrap(), goal);
}

#[test]
fn bomber_transfer_keeps_projectile_but_refreshes_effect_and_recipient() {
    use crate::ids::ClassId;
    use crate::world::{Unit, UnitClass};

    let mut world = crate::World::new();
    let bomber = ClassId::new(3);
    let projectile_id = ClassId::new(5);
    let projectile = world.unit_classes_mut().insert(projectile_id, UnitClass::new());
    let mut launcher = UnitClass::new();
    launcher.fields.is_paratrooper_bomber = true;
    launcher.links.projectile_class = Some(projectile_id);
    let class = world.unit_classes_mut().insert(bomber, launcher);
    let mut actor = Box::new(Unit::new(true));
    actor.unit.unit_class = Some(bomber);
    let (_, unit) = world.units_mut().insert(actor, false);
    let source = UnitQueries { unit: Some(unit), class: Some(class) };
    let (id, shot) = world.units_mut().insert(Box::new(Unit::new(true)), false);
    world.units_mut().get_mut(id).unwrap().unit.complex_unit = Some(id);
    let mut t = GeTransformation::IDENTITY;
    t.m[0][3] = 37.5;
    let ShotPlacement::Transfer { recipient, projectile: retained } =
        position_shot_in(&mut world, source, Some(shot), None, t, None)
    else {
        panic!("expected passenger handoff")
    };
    assert_eq!((recipient, retained), (Some(shot), Some(projectile)));
    assert_ne!(world.units().get(id).unwrap().physical_model.location.m[0][3], 37.5);

    let links = &mut world.unit_classes_mut().by_handle_mut(class).unwrap().links;
    links.projectile_class = None;
    links.creation_effect = GraphicEffectId::from_handle(9);
    let (new, _) = world.units_mut().insert(Box::new(Unit::new(true)), false);
    world.units_mut().get_mut(id).unwrap().unit.complex_unit = Some(new);
    let ShotPlacement::Ready { projectile: actual, effect } =
        position_shot_in(&mut world, source, Some(shot), None, t, Some(retained))
    else {
        panic!("second passenger handoff")
    };
    assert_eq!((actual, effect), (Some(projectile), GraphicEffectId::from_handle(9)));
    assert_eq!(world.units().get(new).unwrap().physical_model.location.m, t.m);
    assert_ne!(world.units().get(id).unwrap().physical_model.location.m[0][3], 37.5);
}

#[test]
fn farm_rotation_updates_the_linked_piece_without_moving_it() {
    use crate::world::Unit;
    let mut world = crate::World::new();
    let (part, _) = world.units_mut().insert(Box::new(Unit::new(true)), false);
    let mut wall = Box::new(Unit::new(true));
    wall.unit.complex_unit = Some(part);
    let (_, wall) = world.units_mut().insert(wall, false);
    let mut t = GeTransformation::IDENTITY;
    t.m[0][3] = 37.5;
    world.units_mut().get_mut(part).unwrap().physical_model.location = t;
    UnitEdit::TurnFarmPiece(PI).apply_in(&mut world, wall).unwrap();
    let rotated = world.units().get(part).unwrap().physical_model.location;
    assert_eq!(position(&rotated), position(&t));
    assert_ne!(rotated.m, t.m);
}

use super::*;
use crate::units::uc_mock::Mock;

#[test]
fn a_simple_unit_is_created_on_its_tile_and_queued() {
    let mut h = Mock::default().allocating(70);
    let made = create_at_point(&mut h, 1, 50, [3.5, 4.5, 0.0], 3, 4, 9, 0.0);
    assert_eq!(made, 70);
    assert_eq!(h.creation_reads, [(0, 1)]);
    assert_eq!(h.allocations, [(1, 50, Placement::Tile([3, 4]))]);
    assert_eq!(
        h.notices,
        [
            CreationEvent::SimpleCreated(70),
            CreationEvent::Pending { player: 50, unit: 70 },
            CreationEvent::Count,
            CreationEvent::Release(70)
        ]
    );
}

#[test]
fn a_complex_unit_is_grounded_turned_and_levelled_on_the_map() {
    let mut h = Mock::default().complex(1).pitch().allocating(80);
    h.grounded = Some([3.5, 4.5, 2.25]);
    h.projected = Some([3.5, 4.5, 2.]);
    h.leveled = Some(2.5);
    let made = create_at_point(&mut h, 1, 50, [3.5, 4.5, 0.0], 3, 4, 9, 1.0);
    assert_eq!(made, 80);
    assert!(h.has(EE_UNITS_UC_TERRAIN_PITCH));
    assert!(!h.has(EE_UNITS_UC_TERRAIN_ROLL));
    assert_eq!(h.levels, [2.25]);
    let Placement::Complex { matrix, .. } = h.allocations[0].2 else { panic!() };
    assert_eq!(matrix[2][3], 2.5);
    assert_eq!(h.notices[0], CreationEvent::ComplexCreated(80));
}

#[test]
fn base_create_unit_faces_pi_and_lists_the_shot() {
    let mut h = Mock::default().complex(1).allocating(80).unit_type(UNIT_TYPE_AIRPORT).domains(1);
    h.creation.attached_effect = 5;
    let made = base_create_unit(&mut h, 1, 3, 4, 2, false, 0);
    assert_eq!(made, 80);
    assert_eq!(h.projections[0][..2], [3.5, 4.5]);
    assert_eq!(h.orientation(80).yaw, YAW_PI);
    assert_eq!(h.planet_units, [80]);
    assert!(h.notices.contains(&CreationEvent::Runways { unit: 80, player: 0, foundation: false }));
    assert!(h.notices.contains(&CreationEvent::Attach { unit: 80, effect: 5, keep: false }));
    assert!(h.notices.ends_with(&[CreationEvent::Count, CreationEvent::Unlisted(80), CreationEvent::Release(80)]));
}

#[test]
fn base_create_unit_at_floors_the_point_and_keeps_the_foundation_unloaded() {
    let mut m = GeTransformation::IDENTITY.m;
    m[0][3] = -0.5;
    m[1][3] = 7.25;
    let mut h = Mock::default().complex(0).allocating(70);
    base_create_unit_at(&mut h, 1, m, 2, true, 0);
    assert_eq!(h.allocations[0].2, Placement::Tile([-1, 7]));
    assert!(!h
        .notices
        .iter()
        .any(|e| matches!(e, CreationEvent::ClassMedia { buttons: false, .. } | CreationEvent::Unlisted(_))));
    assert!(h.notices.contains(&CreationEvent::UnitMedia { unit: 70, foundation: true }));
}

#[test]
fn replant_farm_plants_the_eight_plots_around_the_unit() {
    let mut h = Mock::default()
        .answer(EE_UNITS_UC_FARM_TYPE, 0x2a)
        .tile_size(2)
        .with_coords(10, 20)
        .answer(EE_UNITS_UC_CAN_PRODUCE, 1);
    h.takes = true;
    replant_farm(&mut h, 1, 2, 3);
    // the 3x3 grid from (8, 22) by steps of 2; the centre plot (10, 20) is skipped
    assert_eq!(h.spawn_tiles.len(), 8);
    assert_eq!(h.spawn_tiles[0].2, [8, 22]);
    assert_eq!(h.spawn_tiles[0].1, 0);
    let first = h.args(EE_UNITS_UC_MOVE_TO)[0];
    assert_eq!((first.1, first.2), (8, 22));
    assert!(!h.has(EE_UNITS_UC_SET_PHYSICAL_LOCATION));
}

#[test]
fn replant_farm_stops_when_the_player_cannot_produce() {
    let mut h = Mock::default().tile_size(1);
    h.takes = true;
    replant_farm(&mut h, 1, 2, 3);
    assert!(h.spawn_tiles.is_empty());
}

#[test]
fn a_wall_farm_turns_its_pieces() {
    let mut h = Mock::default()
        .answer(EE_UNITS_UC_FARM_TYPE, UNIT_TYPE_ROBOTIC_FARM)
        .tile_size(1)
        .answer(EE_UNITS_UC_CAN_PRODUCE, 1);
    h.takes = true;
    replant_farm(&mut h, 1, 2, 3);
    // the corner pieces (0, 2, 6, 8) are animated; the centre (4) is the unit's own tile
    assert_eq!(h.count(EE_UNITS_UC_SET_ANIMATION_OF), 4);
    assert_eq!(h.count(EE_UNITS_UC_SET_PHYSICAL_LOCATION), 8);
}

#[test]
fn remains_rise_to_a_minimum_height() {
    let mut h = Mock { remains: 40, human: true, placement: true, ..Default::default() };
    create_remains_unit(&mut h, 1, 2);
    assert_eq!(h.placements[0].flags, [false, false, false, false]);
    assert_eq!(h.placements[0].target, 2);
    assert_eq!(h.spawn_points.len(), 1);
    let (class, creator, m, _) = h.spawn_points[0];
    assert_eq!((class, creator, m[2][3]), (40, 0, 0.3));
}

#[test]
fn a_shot_is_created_where_the_launch_puts_it_and_armed() {
    let mut h = Mock::default().answer(EE_UNITS_UC_PROJECTILE_CLASS, 30).with_tile(1).allocating(90).with_complex(91);
    h.attack_goal = 92;
    h.creation.creation_effect = 1;
    h.velocity = 2.5;
    launch_shot(&mut h, 1, 2, 60, [5.0, 6.0, 0.0], 0);
    assert!(h.has(EE_UNITS_UC_CHAIN_CAPTURE));
    assert_eq!(h.args(EE_UNITS_UC_CHAIN_CAPTURE)[0].0, TAG_CBLS);
    assert!(h.notices.contains(&CreationEvent::Attach { unit: 90, effect: 1, keep: false }));
    assert_eq!(h.args(EE_UNITS_UC_SET_GOAL), [(91, 92, 0)]);
    assert!(h.edits.iter().any(|(_, _, e)| matches!(e, UnitEdit::Velocity(2.5))));
    assert!(h.edits.iter().any(|&(pos, target, edit)| pos <= h.at(EE_UNITS_UC_LAUNCH_PROJECTILE)
        && target == 91
        && matches!(edit, UnitEdit::Height(_))));
    assert_eq!(h.args(EE_UNITS_UC_LAUNCH_PROJECTILE)[0].0, 30);
    assert!(!h.has(EE_UNITS_UC_CLOSEST_TILE));
}

#[test]
fn a_carried_cargo_is_launched_instead_of_a_new_shot() {
    let mut h = Mock::default().with_complex(77);
    h.class_by_unit.insert(77, 33);
    h.velocity = 2.5;
    launch_shot(&mut h, 1, 2, 0, [5.0, 6.0, 0.0], 77);
    assert!(h.has(EE_UNITS_UC_CLOSEST_TILE));
    assert!(h.spawn_tiles.is_empty());
    assert_eq!(h.args(EE_UNITS_UC_LAUNCH_PROJECTILE)[0].0, 33);
    assert!(h.has(EE_UNITS_UC_NEW_ATTACK_GROUND));
}

#[test]
fn without_a_turret_part_the_turret_launch_is_a_plain_shot() {
    let mut h = Mock::default().with_tile(1);
    h.velocity = 2.5;
    launch_from_turret(&mut h, 1, 2, 0, [1.0, 2.0, 0.0]);
    assert_eq!(h.tag_reads, [2]);
    assert_eq!(h.args(EE_UNITS_UC_CHAIN_CAPTURE)[0].0, TAG_CBLS);
}

#[test]
fn the_turret_launch_fires_from_the_part() {
    let mut h = Mock::default().allocating(90);
    h.turret = Some(2);
    h.velocity = 2.5;
    launch_from_turret(&mut h, 1, 2, 0, [1.0, 2.0, 0.0]);
    assert_eq!(h.spawn_points[0].1, 2);
    assert_eq!(h.args(EE_UNITS_UC_TURRET_ANGLE), [(0, 2, 0)]);
    assert_eq!(h.args(EE_UNITS_UC_CHAIN_CAPTURE)[0].0, TAG_CBLT);
    assert!(h.notices.is_empty());
    assert!(h.edits.iter().any(|(_, _, e)| matches!(e, UnitEdit::Velocity(2.5))));
}

#[test]
fn a_dying_unit_spawns_plays_and_stops() {
    let mut h = Mock::default().float(EE_UNITS_UC_SOUND_PARAMETERS, [0.5, 0.25, 1.0, 0.0]);
    h.death_audio = 7;
    h.creation.death_effect = 8;
    unit_died(&mut h, 1, 2);
    assert_eq!(h.death_calls, [(1, 2)]);
    assert!(h.notices.contains(&CreationEvent::Attach { unit: 2, effect: 8, keep: false }));
    assert_eq!(h.sounds_played, [(7, [0.5, 0.25, 1.])]);
    assert_eq!(h.args(EE_UNITS_UC_SET_ANIMATION), [(0, 4, 0)]);
    assert_eq!(*h.ops().last().unwrap(), EE_UNITS_UC_DROP_PATH);
}

#[test]
fn an_icbm_dies_silently() {
    let mut h = Mock::default().unit_type(UNIT_TYPE_CP_ICBM).answer(EE_UNITS_UC_UNIT_IS_WALL, 1);
    h.death_audio = 7;
    h.creation.death_effect = 8;
    unit_died(&mut h, 1, 2);
    assert!(h.sounds_played.is_empty() && h.notices.is_empty());
    assert!(!h.has(EE_UNITS_UC_SET_ANIMATION));
}

#[test]
fn a_safe_location_is_sought_by_computer_players_only() {
    let mut h = Mock { escape: Some([1.0, 2.0]), ..Default::default() };
    find_safe_location(&mut h, 1, 2);
    assert_eq!(h.ops(), [EE_UNITS_UC_COMPUTER_PLAYER]);
    let mut h = Mock::default().answer(EE_UNITS_UC_COMPUTER_PLAYER, 9);
    h.new_goal_2d = 44;
    h.escape = Some([1.0, 2.0]);
    find_safe_location(&mut h, 1, 2);
    assert_eq!(h.start_actions[0].1, ACTION_PREPARE_TO_MOVE);
    assert_eq!(h.args(EE_UNITS_UC_SET_GOAL_SELF), [(44, 0, 0)]);
}

#[test]
fn a_goalless_unit_walks_to_its_tile_centre() {
    let mut h = Mock::default().with_coords(4, 5).at_height(1.5);
    move_to_tile_centre(&mut h, 1, 2);
    assert_eq!(h.locations_3d[0], [4.5, 5.5, 1.5]);
}

#[test]
fn a_unit_with_a_goal_steps_toward_its_tile_centre() {
    let mut h = Mock::default()
        .with_goal(3)
        .with_coords(4, 5)
        .with_physical([4.5, 4.0, 0.0])
        .float(EE_UNITS_UC_WORLD_FLOAT, [0.25, 0.0, 0.0, 0.0]);
    move_to_tile_centre(&mut h, 1, 2);
    assert_eq!(h.orientation(2).yaw, 0.0);
    assert!(h.has(EE_UNITS_UC_UPDATE_UNIT_TILE));
}

#[test]
fn a_created_unit_is_set_up_in_order() {
    let mut h = Mock::default();
    base_unit_created(&mut h, 1, 2);
    assert_eq!(h.ops(), [EE_UNITS_UC_SET_FULL_HIT_POINTS]);
    assert_eq!(h.class_actions, [(1, 2, 1, 4)]);
    assert_eq!(h.start_actions[0].1, ACTION_IDLE);
    assert_eq!(
        h.edits,
        [
            (0, 2, UnitEdit::HealDelayFrom(1)),
            (1, 2, UnitEdit::RememberMaxHitPoints),
            (1, 2, UnitEdit::Velocity(0.)),
            (1, 2, UnitEdit::LoadoutFrom(1))
        ]
    );
}

#[test]
fn a_farm_placement_preserves_signed_tile_coordinates() {
    let mut h = Mock::default()
        .answer(EE_UNITS_UC_FARM_TYPE, 0x2a)
        .tile_size(2)
        .with_coords(-9998, 5)
        .answer(EE_UNITS_UC_CAN_PRODUCE, 1);
    h.takes = true;
    replant_farm(&mut h, 1, 2, 3);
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
    let result = chained_launch(&mut mock, 1, &mut first, 0, TAG_CBLS);
    assert_eq!(result.launch[11], 5.0);
    assert_eq!(first.chain, 1);
    let mut second = EeCombatLaunchIn { location: identity, scale: 1.0, ..Default::default() };
    let result = chained_launch(&mut mock, 1, &mut second, -1, TAG_CBLS);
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

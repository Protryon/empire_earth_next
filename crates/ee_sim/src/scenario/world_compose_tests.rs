//! Verify the order and arguments of the steps in each effect.

use crate::scenario::world_route::WorldOp;
use std::collections::HashMap;

use super::*;

/// The statements a composed operation runs (op and its first arguments), answering from a table (0 otherwise).
fn run(op: WorldOp, a: [i64; 6], answers: &[(WorldOp, i64)]) -> (Option<i64>, Vec<(WorldOp, Vec<i64>)>) {
    let table: HashMap<WorldOp, i64> = answers.iter().copied().collect();
    let mut seen = Vec::new();
    let mut cpp = |op: WorldOp, args: [i64; 6]| {
        let used = args.iter().rposition(|&v| v != 0).map_or(0, |i| i + 1);
        seen.push((op, args[..used].to_vec()));
        *table.get(&op).unwrap_or(&0)
    };
    let r = compose(&mut cpp, op, a);
    (r, seen)
}

fn ops(seen: &[(WorldOp, Vec<i64>)]) -> Vec<WorldOp> {
    seen.iter().map(|s| s.0).collect()
}

#[test]
fn an_operation_the_cpp_answers_is_not_composed() {
    let (r, seen) = run(WorldOp::Unit, [1, 2, 0, 0, 0, 0], &[]);
    assert_eq!(r, None);
    assert!(seen.is_empty());
}

#[test]
fn a_task_preparation_detaches_enables_and_copies_the_class_deletable_flag() {
    let (r, seen) = run(WorldOp::TaskPrepare, [7, 0, 0, 0, 0, 0], &[(WorldOp::Unit, 1)]);
    assert_eq!(r, Some(0));
    assert_eq!(
        seen,
        vec![
            (WorldOp::Detach, vec![7]),
            (WorldOp::SetDisabled, vec![7]),
            (WorldOp::SetCommandable, vec![7, 1]),
            (WorldOp::Unit, vec![7, EE_SCENARIO_UV_CLASS_DELETABLE]),
            (WorldOp::SetDeletable, vec![7, 1]),
        ]
    );
}

#[test]
fn a_gather_makes_its_goal_after_clearing_the_old_one_then_sets_acts_and_plans() {
    let (_, seen) = run(WorldOp::GroupGather, [5, 0, 0, 0, 0, 0], &[]);
    assert_eq!(
        ops(&seen),
        vec![
            WorldOp::GroupSpreadAtUnit,
            WorldOp::GroupClearGoal,
            WorldOp::GoalGather,
            WorldOp::GroupSetGoal,
            WorldOp::GroupAction,
            WorldOp::GroupPlan,
        ]
    );
    assert_eq!(seen[4].1, vec![4004]);
}

#[test]
fn a_gather_test_searches_both_kinds_before_testing_either() {
    let (r, seen) =
        run(WorldOp::GroupCanGather, [3, 0, 0, 0, 0, 0], &[(WorldOp::Found, 1), (WorldOp::FoundCanGather, 0)]);
    assert_eq!(r, Some(0));
    assert_eq!(
        ops(&seen),
        vec![
            WorldOp::GroupFind,
            WorldOp::GroupFindNaval,
            WorldOp::Found,
            WorldOp::FoundCanGather,
            WorldOp::Found,
            WorldOp::FoundCanGather,
        ]
    );
    assert_eq!(seen[5].1, vec![1, 3]);
}

#[test]
fn a_load_goal_reuses_a_current_goal_of_its_kind() {
    let (r, seen) =
        run(WorldOp::LoadGoal, [1, 9, 0, 0, 0, 0], &[(WorldOp::Unit, 1), (WorldOp::GoalKind, GOAL_LOAD_TRANSPORT)]);
    assert_eq!(r, Some(0));
    assert_eq!(ops(&seen)[2..], [WorldOp::GoalCastTransport, WorldOp::GoalAddLoad]);
    let (r, seen) = run(WorldOp::LoadGoal, [0, 9, 0, 0, 0, 0], &[]);
    assert_eq!(r, Some(1));
    assert_eq!(seen.last().unwrap(), &(WorldOp::GoalNewLoad, vec![GOAL_LOAD_GARRISON, 9]));
}

#[test]
fn an_unload_falls_back_to_a_move_when_the_transport_cannot_unload() {
    let (_, seen) = run(WorldOp::Unload, [4, 10, 11, 0, 0, 0], &[(WorldOp::Unit, 1)]);
    assert_eq!(
        ops(&seen),
        vec![
            WorldOp::UgoalUnload,
            WorldOp::Unit,
            WorldOp::Unit,
            WorldOp::UgoalCanUnload,
            WorldOp::UgoalDelete,
            WorldOp::ClearGoals,
            WorldOp::UgoalPoint,
            WorldOp::UnitSetGoal,
            WorldOp::StartAction,
            WorldOp::ActionChanged,
        ]
    );
}

#[test]
fn a_kill_holds_the_unit_and_removes_it_from_its_player_when_it_left_the_map() {
    let (_, seen) = run(WorldOp::Kill, [2, 1, 0, 0, 0, 0], &[]);
    assert_eq!(ops(&seen), vec![WorldOp::Hold, WorldOp::HeldKill, WorldOp::HeldOnNode, WorldOp::HeldPlayerKill]);
    let (_, seen) = run(WorldOp::Kill, [2, 1, 0, 0, 0, 0], &[(WorldOp::HeldOnNode, 1)]);
    assert_eq!(seen.len(), 3);
}

#[test]
fn the_facing_test_compares_the_heading_within_one_degree() {
    // the location's elements (1, 0) and (0, 0) both 1: the heading is atan2(1, 1)
    let element = [(WorldOp::LocationAt, bits(1.0))];
    let heading = um_arctan2(1.0, 1.0);
    let near = run(WorldOp::FaceTest, [1, bits(heading + 0.01), 0, 0, 0, 0], &element);
    assert_eq!(near.0, Some(0));
    let far = run(WorldOp::FaceTest, [1, bits(heading + 0.1), 0, 0, 0, 0], &element);
    assert_eq!(far.0, Some(1));
    assert_eq!(far.1[0].1, vec![1, 1]); // the element (1, 0) first
}

#[test]
fn a_lock_sets_only_what_differs() {
    let (_, seen) = run(
        WorldOp::Lock,
        [6, 1, 0, 0, 0, 0],
        &[(WorldOp::Locked, 1), (WorldOp::GateSecond, 1), (WorldOp::GateFourth, 0)],
    );
    assert_eq!(
        ops(&seen),
        vec![WorldOp::Locked, WorldOp::GateSecond, WorldOp::PartLocked, WorldOp::PartSetLocked, WorldOp::GateFourth,]
    );
}

#[test]
fn the_placed_effect_point_is_the_tile_centre_on_the_ground_or_the_water() {
    let (_, seen) =
        run(WorldOp::GfxPlaced, [3, 4, 0, 0, 0, 0], &[(WorldOp::TileGetHeight, bits(2.5)), (WorldOp::TileWater, 1)]);
    let point = seen.iter().find(|s| s.0 == WorldOp::PointSet).unwrap();
    assert_eq!(point.1, vec![bits(3.5), bits(4.5)]); // z 0 for water
}

#[test]
fn the_graphic_effect_kinds_answer_their_flags() {
    let weather = run(WorldOp::GfxBegin, [1, 0, 0, 0, 0, 0], &[(WorldOp::GfxGet, 1), (WorldOp::GfxKind, 0x3d)]);
    assert_eq!(weather.0, Some(EE_SCENARIO_GFX_WEATHER));
    let pair = run(WorldOp::GfxBegin, [1, 0, 0, 0, 0, 0], &[(WorldOp::GfxGet, 1), (WorldOp::GfxKind, 0x21)]);
    assert_eq!(pair.0, Some(EE_SCENARIO_GFX_PAIR));
    let none = run(WorldOp::GfxBegin, [1, 0, 0, 0, 0, 0], &[]);
    assert_eq!(none.0, Some(-1));
}

#[test]
fn the_flare_tile_is_the_units_or_its_containers() {
    let own = run(
        WorldOp::FlareUnitTile,
        [1, 0, 0, 0, 0, 0],
        &[(WorldOp::UnitHasComplex, 1), (WorldOp::UnitOnTile, 1), (WorldOp::UnitTileX, 3), (WorldOp::UnitTileY, -2)],
    );
    assert_eq!(own.0, Some(pack(3, -2)));
    let held =
        run(WorldOp::FlareUnitTile, [1, 0, 0, 0, 0, 0], &[(WorldOp::UnitHasComplex, 1), (WorldOp::UnitInContainer, 1)]);
    assert_eq!(held.0, Some(-1));
}

#[test]
fn a_town_patrol_without_a_target_does_nothing_more() {
    let (r, seen) = run(WorldOp::StanceTownPatrol, [1, 0, 0, 0, 0, 0], &[(WorldOp::TownFind, 1)]);
    assert_eq!(r, Some(0));
    assert_eq!(ops(&seen), vec![WorldOp::TownFind, WorldOp::TownPatrol]);
}

#[test]
fn a_class_value_is_its_flags_and_nothing_for_a_missing_class() {
    let (r, _) = run(WorldOp::Class, [5, 0, 0, 0, 0, 0], &[(WorldOp::ClassCount, 3)]);
    assert_eq!(r, Some(0));
    let answers =
        [(WorldOp::ClassCount, 10), (WorldOp::ClassExists, 1), (WorldOp::ClassSea, 1), (WorldOp::ClassCategory, 4)];
    let (r, _) = run(WorldOp::Class, [5, 0, 0, 0, 0, 0], &answers);
    assert_eq!(r, Some(EE_SCENARIO_CLASS_EXISTS | EE_SCENARIO_CLASS_SEA | EE_SCENARIO_CLASS_NOT_LAND));
}

#[test]
fn a_tech_add_of_an_epoch_raises_the_range_and_makes_it_available() {
    let (_, seen) = run(
        WorldOp::TechAdd,
        [2, 0, 0, 0, 0, 0],
        &[(WorldOp::EffectTech, 3), (WorldOp::EpochCount, 15), (WorldOp::TreeEndEpoch, 1)],
    );
    assert_eq!(ops(&seen)[3..], [WorldOp::TreeResetRange, WorldOp::TechMakeAvailable]);
    let (_, seen) = run(
        WorldOp::TechAdd,
        [2, 0, 0, 0, 0, 0],
        &[(WorldOp::EffectTech, 300), (WorldOp::EpochCount, 15), (WorldOp::ApplyTechKind, 4)],
    );
    assert!(ops(&seen).contains(&WorldOp::TreeWondersZero));
    assert_eq!(*ops(&seen).last().unwrap(), WorldOp::TechResearch);
}

#[test]
fn a_placement_in_an_area_restores_the_objects_checks() {
    let (_, seen) = run(
        WorldOp::AreaPlace,
        [8, 0, 0, 0, 0, 0],
        &[(WorldOp::ObjInAreaCheck, 5), (WorldOp::ObjArea, 6), (WorldOp::ObjNearCheck, 7)],
    );
    let tail: Vec<(WorldOp, Vec<i64>)> = seen[seen.len() - 3..].to_vec();
    assert_eq!(
        tail,
        vec![
            (WorldOp::ObjSetInAreaCheck, vec![5]),
            (WorldOp::ObjSetArea, vec![6]),
            (WorldOp::ObjSetNearCheck, vec![7]),
        ]
    );
}

#[test]
fn a_created_aircraft_faces_the_map_centre() {
    let mut seen = Vec::new();
    let mut cpp = |op: WorldOp, args: [i64; 6]| {
        seen.push((op, args[0]));
        match op {
            WorldOp::FindPlacement | WorldOp::Air | WorldOp::Create => 1,
            WorldOp::MapSize => 100,
            WorldOp::LocationX => bits(50.0),
            WorldOp::LocationY => bits(10.0),
            _ => 0,
        }
    };
    create_unit(&mut cpp, 1, 2, true, 0);
    let orient = seen.iter().find(|s| s.0 == WorldOp::TOrient).unwrap();
    // the centre is straight up the y axis: heading atan2(-0, 1)
    assert_eq!(float(orient.1), um_arctan2(-0.0, 1.0));
    assert!(seen.iter().any(|s| s.0 == WorldOp::PushCreated));
}

#[test]
fn ai_toggles_keep_their_distinct_actions_and_trace_ids() {
    for (index, operation) in [
        WorldOp::AiSetActive,
        WorldOp::AiSetCheating,
        WorldOp::AiSetAttack,
        WorldOp::AiSetDefense,
        WorldOp::AiSetBuilding,
        WorldOp::AiSetExploration,
        WorldOp::AiIgnoreOthers,
        WorldOp::AiSetGathering,
    ]
    .into_iter()
    .enumerate()
    {
        let (result, steps) = run(WorldOp::AiToggle, [2, index as i64, 1, 0, 0, 0], &[]);
        assert_eq!(result, Some(0));
        assert_eq!(steps, [(operation, vec![2, 1])]);
        assert_eq!(operation.to_string(), (546 + index).to_string());
    }
}

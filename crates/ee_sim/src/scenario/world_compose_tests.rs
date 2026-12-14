//! Verify the order and arguments of the steps in each effect.

use crate::scenario::world_route::{ee_scenario_f32_bits as bits, Trace, WorldOp};
use std::collections::HashMap;

use super::*;

/// The statements a composed operation runs (op and its first arguments), answering from a table (0 otherwise).
fn run(op: WorldOp, answers: &[(Trace, i64)]) -> (Option<i64>, Vec<(Trace, Vec<i64>)>) {
    let table: HashMap<Trace, i64> = answers.iter().copied().collect();
    let mut seen = Vec::new();
    let mut cpp = |request: WorldOp| {
        let (op, args) = request.trace();
        let used = args.iter().rposition(|&v| v != 0).map_or(0, |i| i + 1);
        seen.push((op, args[..used].to_vec()));
        *table.get(&op).unwrap_or(&0)
    };
    let r = compose(&mut cpp, op);
    (r, seen)
}

fn ops(seen: &[(Trace, Vec<i64>)]) -> Vec<Trace> {
    seen.iter().map(|s| s.0).collect()
}

#[test]
fn an_operation_the_cpp_answers_is_not_composed() {
    let (r, seen) = run(WorldOp::Unit(1, EffectUnitField::HitPoints), &[]);
    assert_eq!(r, None);
    assert!(seen.is_empty());
}

#[test]
fn a_task_preparation_detaches_enables_and_copies_the_class_deletable_flag() {
    let (r, seen) = run(WorldOp::TaskPrepare(7), &[(Trace::Unit, 1)]);
    assert_eq!(r, Some(0));
    assert_eq!(
        seen,
        vec![
            (Trace::Detach, vec![7]),
            (Trace::SetDisabled, vec![7]),
            (Trace::SetCommandable, vec![7, 1]),
            (Trace::Unit, vec![7, 14]),
            (Trace::SetDeletable, vec![7, 1]),
        ]
    );
}

#[test]
fn a_gather_makes_its_goal_after_clearing_the_old_one_then_sets_acts_and_plans() {
    let (_, seen) = run(WorldOp::GroupGather(5), &[]);
    assert_eq!(
        ops(&seen),
        vec![
            Trace::GroupSpreadAtUnit,
            Trace::GroupClearGoal,
            Trace::GoalGather,
            Trace::GroupSetGoal,
            Trace::GroupAction,
            Trace::GroupPlan,
        ]
    );
    assert_eq!(seen[4].1, vec![4004]);
}

#[test]
fn a_gather_test_searches_both_kinds_before_testing_either() {
    let (r, seen) = run(WorldOp::GroupCanGather(3), &[(Trace::Found, 1), (Trace::FoundCanGather, 0)]);
    assert_eq!(r, Some(0));
    assert_eq!(
        ops(&seen),
        vec![
            Trace::GroupFind,
            Trace::GroupFindNaval,
            Trace::Found,
            Trace::FoundCanGather,
            Trace::Found,
            Trace::FoundCanGather,
        ]
    );
    assert_eq!(seen[5].1, vec![1, 3]);
}

#[test]
fn a_load_goal_reuses_a_current_goal_of_its_kind() {
    let (r, seen) = run(WorldOp::LoadGoal(LoadKind::Transport, 9), &[(Trace::Unit, 1), (Trace::GoalKind, 7)]);
    assert_eq!(r, Some(0));
    assert_eq!(ops(&seen)[2..], [Trace::GoalCastTransport, Trace::GoalAddLoad]);
    let (r, seen) = run(WorldOp::LoadGoal(LoadKind::Garrison, 9), &[]);
    assert_eq!(r, Some(1));
    assert_eq!(seen.last().unwrap(), &(Trace::GoalNewLoad, vec![12, 9]));
}

#[test]
fn an_unload_falls_back_to_a_move_when_the_transport_cannot_unload() {
    let (_, seen) = run(WorldOp::Unload(4, f32::from_bits(10), f32::from_bits(11)), &[(Trace::Unit, 1)]);
    assert_eq!(
        ops(&seen),
        vec![
            Trace::UgoalUnload,
            Trace::Unit,
            Trace::Unit,
            Trace::UgoalCanUnload,
            Trace::UgoalDelete,
            Trace::ClearGoals,
            Trace::UgoalPoint,
            Trace::UnitSetGoal,
            Trace::StartAction,
            Trace::ActionChanged,
        ]
    );
}

#[test]
fn a_kill_holds_the_unit_and_removes_it_from_its_player_when_it_left_the_map() {
    let (_, seen) = run(WorldOp::Kill(2, true), &[]);
    assert_eq!(ops(&seen), vec![Trace::Hold, Trace::HeldKill, Trace::HeldOnNode, Trace::HeldPlayerKill]);
    let (_, seen) = run(WorldOp::Kill(2, true), &[(Trace::HeldOnNode, 1)]);
    assert_eq!(seen.len(), 3);
}

#[test]
fn the_facing_test_compares_the_heading_within_one_degree() {
    // the location's elements (1, 0) and (0, 0) both 1: the heading is atan2(1, 1)
    let element = [(Trace::LocationAt, bits(1.0))];
    let heading = um_arctan2(1.0, 1.0);
    let near = run(WorldOp::FaceTest(1, heading + 0.01), &element);
    assert_eq!(near.0, Some(0));
    let far = run(WorldOp::FaceTest(1, heading + 0.1), &element);
    assert_eq!(far.0, Some(1));
    assert_eq!(far.1[0].1, vec![1, 1]); // the element (1, 0) first
}

#[test]
fn a_lock_sets_only_what_differs() {
    let (_, seen) = run(WorldOp::Lock(6, true), &[(Trace::Locked, 1), (Trace::GateSecond, 1), (Trace::GateFourth, 0)]);
    assert_eq!(
        ops(&seen),
        vec![Trace::Locked, Trace::GateSecond, Trace::PartLocked, Trace::PartSetLocked, Trace::GateFourth,]
    );
}

#[test]
fn the_placed_effect_point_is_the_tile_centre_on_the_ground_or_the_water() {
    let (_, seen) = run(WorldOp::GfxPlaced(3, 4), &[(Trace::TileGetHeight, bits(2.5)), (Trace::TileWater, 1)]);
    let point = seen.iter().find(|s| s.0 == Trace::PointSet).unwrap();
    assert_eq!(point.1, vec![bits(3.5), bits(4.5)]); // z 0 for water
}

#[test]
fn the_graphic_effect_kinds_answer_their_flags() {
    let weather = run(WorldOp::GfxBegin(1), &[(Trace::GfxGet, 1), (Trace::GfxKind, 0x3d)]);
    assert_eq!(weather.0, Some(EE_SCENARIO_GFX_WEATHER));
    let pair = run(WorldOp::GfxBegin(1), &[(Trace::GfxGet, 1), (Trace::GfxKind, 0x21)]);
    assert_eq!(pair.0, Some(EE_SCENARIO_GFX_PAIR));
    let none = run(WorldOp::GfxBegin(1), &[]);
    assert_eq!(none.0, Some(-1));
}

#[test]
fn player_effects_keep_callback_order_and_only_redraw_for_the_current_player() {
    for (won, result) in [(true, 1), (false, 2)] {
        let (_, seen) = run(WorldOp::PlayerResult(7, won), &[]);
        assert_eq!(seen, [(Trace::SetGameResult, vec![7, result]), (Trace::RemovePlayer, vec![i64::from(won), 7])]);
    }
    let (_, seen) = run(WorldOp::SeesAll(7, true), &[(Trace::PlayerIsCurrent, 1)]);
    assert_eq!(
        seen,
        [(Trace::SetSeesAll, vec![7, 1]), (Trace::PlayerIsCurrent, vec![7]), (Trace::MinimapRedraw, vec![])]
    );
    let (_, seen) = run(WorldOp::SeesAll(2, false), &[]);
    assert_eq!(seen, [(Trace::SetSeesAll, vec![2]), (Trace::PlayerIsCurrent, vec![2])]);
    let (_, seen) = run(WorldOp::CivPoints(7, u32::MAX), &[(Trace::Trumpets, 1)]);
    assert_eq!(seen[0], (Trace::CivAdd, vec![7, i64::from(u32::MAX)]));
    assert_eq!(ops(&seen), [Trace::CivAdd, Trace::CivBlink, Trace::Trumpets, Trace::TrumpetsPlay]);
}

#[test]
fn trigger_changes_address_exactly_one_field() {
    use crate::scenario::world_route::TriggerChange::*;
    for (change, op, args) in [
        (ResetTimer, Trace::TriggerStart, vec![5]),
        (SetOn(true), Trace::ApplyTriggerOn, vec![5, 1]),
        (SetFired(false), Trace::ApplyTriggerFired, vec![5]),
    ] {
        assert_eq!(run(WorldOp::TriggerSet(5, change), &[]).1, [(op, args)]);
    }
}

#[test]
fn the_flare_tile_is_the_units_or_its_containers() {
    let own = run(
        WorldOp::FlareUnitTile(1),
        &[(Trace::UnitHasComplex, 1), (Trace::UnitOnTile, 1), (Trace::UnitTileX, 3), (Trace::UnitTileY, -2)],
    );
    assert_eq!(own.0, Some(pack(3, -2)));
    let held = run(WorldOp::FlareUnitTile(1), &[(Trace::UnitHasComplex, 1), (Trace::UnitInContainer, 1)]);
    assert_eq!(held.0, Some(-1));
}

#[test]
fn a_town_patrol_without_a_target_does_nothing_more() {
    let (r, seen) = run(WorldOp::StanceTownPatrol(1), &[(Trace::TownFind, 1)]);
    assert_eq!(r, Some(0));
    assert_eq!(ops(&seen), vec![Trace::TownFind, Trace::TownPatrol]);
}

#[test]
fn missing_area_and_object_skip_evaluation_and_keep_unsigned_indices() {
    for (op, probe) in
        [(WorldOp::AreaState(u32::MAX), Trace::AreaExists), (WorldOp::ObjectEvaluate(u32::MAX), Trace::ObjectExists)]
    {
        assert_eq!(run(op, &[]), (Some(-1), vec![(probe, vec![i64::from(u32::MAX)])]));
    }
}

#[test]
fn a_class_value_is_its_flags_and_nothing_for_a_missing_class() {
    assert_eq!(run(WorldOp::Class(-1), &[]), (Some(0), vec![]));
    let (r, _) = run(WorldOp::Class(5), &[(Trace::ClassCount, 3)]);
    assert_eq!(r, Some(0));
    let answers = [(Trace::ClassCount, 10), (Trace::ClassExists, 1), (Trace::ClassSea, 1), (Trace::ClassCategory, 4)];
    let (r, _) = run(WorldOp::Class(5), &answers);
    assert_eq!(r, Some(EE_SCENARIO_CLASS_EXISTS | EE_SCENARIO_CLASS_SEA | EE_SCENARIO_CLASS_NOT_LAND));
}

#[test]
fn a_tech_add_of_an_epoch_raises_the_range_and_makes_it_available() {
    let (_, seen) =
        run(WorldOp::TechAdd(2), &[(Trace::EffectTech, 3), (Trace::EpochCount, 15), (Trace::TreeEndEpoch, 1)]);
    assert_eq!(ops(&seen)[3..], [Trace::TreeResetRange, Trace::TechMakeAvailable]);
    let (_, seen) =
        run(WorldOp::TechAdd(2), &[(Trace::EffectTech, 300), (Trace::EpochCount, 15), (Trace::ApplyTechKind, 4)]);
    assert!(ops(&seen).contains(&Trace::TreeWondersZero));
    assert_eq!(*ops(&seen).last().unwrap(), Trace::TechResearch);
}

#[test]
fn a_placement_in_an_area_restores_the_objects_checks() {
    let (_, seen) =
        run(WorldOp::AreaPlace(8), &[(Trace::ObjInAreaCheck, 5), (Trace::ObjArea, 6), (Trace::ObjNearCheck, 7)]);
    let tail: Vec<(Trace, Vec<i64>)> = seen[seen.len() - 3..].to_vec();
    assert_eq!(
        tail,
        vec![(Trace::ObjSetInAreaCheck, vec![5]), (Trace::ObjSetArea, vec![6]), (Trace::ObjSetNearCheck, vec![7]),]
    );
}

#[test]
fn a_created_aircraft_faces_the_map_centre() {
    let mut seen = Vec::new();
    let mut cpp = |request: WorldOp| {
        let (op, args) = request.trace();
        seen.push((op, args[0]));
        match op {
            Trace::FindPlacement | Trace::Air | Trace::Create => 1,
            Trace::MapSize => 100,
            Trace::LocationX => bits(50.0),
            Trace::LocationY => bits(10.0),
            _ => 0,
        }
    };
    create_unit(&mut cpp, 1, 2, true, 0);
    let orient = seen.iter().find(|s| s.0 == Trace::TOrient).unwrap();
    // the centre is straight up the y axis: heading atan2(-0, 1)
    assert_eq!(float(orient.1), um_arctan2(-0.0, 1.0));
    assert!(seen.iter().any(|s| s.0 == Trace::PushCreated));
}

#[test]
fn ai_toggles_keep_their_distinct_actions_and_trace_ids() {
    for (index, (toggle, operation)) in [
        (AiToggle::Active, Trace::AiSetActive),
        (AiToggle::Cheating, Trace::AiSetCheating),
        (AiToggle::Attack, Trace::AiSetAttack),
        (AiToggle::Defense, Trace::AiSetDefense),
        (AiToggle::Building, Trace::AiSetBuilding),
        (AiToggle::Exploration, Trace::AiSetExploration),
        (AiToggle::IgnoreOthers, Trace::AiIgnoreOthers),
        (AiToggle::Gathering, Trace::AiSetGathering),
    ]
    .into_iter()
    .enumerate()
    {
        let (result, steps) = run(WorldOp::AiToggle(2, toggle, true), &[]);
        assert_eq!(result, Some(0));
        assert_eq!(steps, [(operation, vec![2, 1])]);
        assert_eq!(operation.to_string(), (546 + index).to_string());
    }
}

#[test]
fn aircraft_queue_keeps_float_bits_and_enqueues_both_goals_before_time() {
    let (x, y) = (-0.0f32, 4.75f32);
    let (_, seen) = run(WorldOp::AirQueue(17, x, y, true), &[]);
    assert_eq!(
        seen,
        [
            (Trace::ClearQueue, vec![17]),
            (Trace::ClearQueue, vec![17, 1]),
            (Trace::QueueLocation, vec![17, bits(x), bits(y), 1]),
            (Trace::QueueLocation, vec![17, bits(x), bits(y), 1, 1]),
            (Trace::QueueAddTime, vec![17, 1, 1])
        ]
    );
}

#[test]
fn a_turn_keeps_the_yaw_bits_and_unit_identity() {
    let yaw = -0.5;
    let id = u32::MAX - 2;
    let (_, immediate) = run(WorldOp::FaceSet(id, yaw), &[]);
    assert_eq!(
        immediate,
        vec![
            (Trace::FaceFromUnit, vec![i64::from(id)]),
            (Trace::FaceOrient, vec![bits(yaw)]),
            (Trace::FaceApply, vec![i64::from(id)]),
            (Trace::FacePoint, vec![]),
            (Trace::ApplyPlaceOnGround, vec![i64::from(id)]),
        ]
    );
    let (_, goal) = run(WorldOp::FaceGoal(id, yaw), &[]);
    assert_eq!(goal[1], (Trace::UgoalFace, vec![i64::from(id), bits(yaw)]));
}

#[test]
fn weather_is_changed_only_with_an_environment_manager() {
    for enabled in [false, true] {
        let (_, no_manager) = run(WorldOp::Weather(enabled), &[]);
        assert_eq!(ops(&no_manager), vec![Trace::EnvExists]);
        let (_, manager) = run(WorldOp::Weather(enabled), &[(Trace::EnvExists, 1)]);
        assert_eq!(ops(&manager), vec![Trace::EnvExists, Trace::EnvSet]);
        assert_eq!(manager[1].1, if enabled { vec![1] } else { vec![] });
    }
}

#[test]
fn cast_keeps_unit_and_tile_trace_slots_and_uses_only_the_first_compatible_node() {
    use crate::scenario::world_route::TaskTarget;
    for (target, id, x, y) in
        [(TaskTarget::Unit(0xffff_fffe), 0xffff_fffe, -10000, -10000), (TaskTarget::Tile(-5, 7), -1, -5, 7)]
    {
        let cast = WorldOp::Cast(11, 3, target);
        assert_eq!(cast.trace(), (Trace::Cast, [11, id, x, 3, y, 0]));
        let mut seen = Vec::new();
        let mut host = |request: WorldOp| {
            seen.push(request.trace());
            match request {
                WorldOp::CalCount => 3,
                WorldOp::CalContains(11, 3, 1) => 1,
                _ => 0,
            }
        };
        assert_eq!(compose(&mut host, cast), Some(0));
        assert_eq!(
            seen,
            [
                (Trace::CalCount, [0; 6]),
                (Trace::CalContains, [11, 3, 0, 0, 0, 0]),
                (Trace::CalContains, [11, 3, 1, 0, 0, 0]),
                (Trace::UgoalCast, [11, id, x, y, 1, 0]),
                (Trace::ClearGoals, [11, 0, 0, 0, 0, 0]),
                (Trace::UnitSetGoal, [11, 0, 0, 0, 0, 0]),
                (Trace::StartAction, [11, ACTION_PREPARE_TO_MOVE, 0, 0, 0, 0]),
                (Trace::ActionChanged, [11, 0, 0, 0, 0, 0]),
            ]
        );
    }
}

#[test]
fn incompatible_calamity_skips_native_target_validation() {
    for (request, wrong_kind) in [
        (WorldOp::CalValidTarget(7, 5), CALAMITY_TARGET_LOCATION),
        (WorldOp::CalValidLocation(7, -1, 5), CALAMITY_TARGET_UNIT),
    ] {
        let (result, seen) = run(request, &[(Trace::CalHas, 1), (Trace::CalKind, wrong_kind)]);
        assert_eq!(result, Some(0));
        assert_eq!(ops(&seen), [Trace::CalHas, Trace::CalKind]);
    }
}

#[test]
fn taking_an_airport_off_map_checks_its_list_after_removal() {
    let unit = 0xf000_0001;
    let (_, seen) = run(WorldOp::AreaTakeOffMap(unit), &[(Trace::Airport, 1), (Trace::OffMapInfo, 1)]);
    assert_eq!(
        ops(&seen),
        [
            Trace::LandBuilding,
            Trace::LandBuilding,
            Trace::TFromUnit,
            Trace::Set2DFromT,
            Trace::Airport,
            Trace::AirportRemove,
            Trace::SelectedLocally,
            Trace::TakeOffMap,
            Trace::OffMapInfo,
            Trace::OffMapReason,
            Trace::Airport,
            Trace::AirportRemove,
            Trace::SelectedLocally,
        ]
    );
    assert!(seen.iter().all(|(_, args)| args == &[i64::from(unit)]));
}

#[test]
fn aircraft_placement_sets_tile_center_and_cruise_before_rejoining_air_traffic() {
    let unit = 0x8100_0003;
    let (_, seen) = run(
        WorldOp::AreaPlace(unit),
        &[
            (Trace::TaskFindPlacement, 1),
            (Trace::PlaceX, bits(6.0)),
            (Trace::PlaceY, bits(2.0)),
            (Trace::TileExists, 1),
            (Trace::UnitAir, 1),
            (Trace::UnitZ, bits(-1.0)),
            (Trace::ApplyTileHeight, bits(0.25)),
            (Trace::Cruise, bits(3.125)),
            (Trace::ContainerNull, 1),
            (Trace::Airport, 1),
            (Trace::Category, CATEGORY_AIRPLANE),
            (Trace::HomeBase, 1),
            (Trace::ObjArea, i64::from(u32::MAX)),
        ],
    );
    let changes: Vec<_> = seen
        .iter()
        .filter(|(tag, _)| {
            matches!(
                tag,
                Trace::TSetX
                    | Trace::TSetY
                    | Trace::TSetZ
                    | Trace::ApplyTApply
                    | Trace::AirportAdd
                    | Trace::StartAction
                    | Trace::ActionChanged
            )
        })
        .cloned()
        .collect();
    let id = i64::from(unit);
    assert_eq!(
        changes,
        [
            (Trace::TSetX, vec![bits(6.5)]),
            (Trace::TSetY, vec![bits(2.5)]),
            (Trace::TSetZ, vec![bits(3.125)]),
            (Trace::ApplyTApply, vec![id]),
            (Trace::AirportAdd, vec![id]),
            (Trace::StartAction, vec![id, 1008]),
            (Trace::ActionChanged, vec![id]),
        ]
    );
    assert_eq!(seen[seen.len() - 2], (Trace::ObjSetArea, vec![i64::from(u32::MAX)]));
}

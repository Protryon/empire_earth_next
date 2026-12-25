//! The dry host's log over the mock host (its reads): the words the C++ dry host wrote, in its order.

use super::*;
use crate::ids::{PlayerHandle, TechnologyId};
use crate::unit_ids::EEUnitGoalKind;
use crate::units::host::tests::{Call, MockHost};
use crate::units::host::ConstructionHost;
use ee_data::known;

#[test]
fn command_player_ids_are_frozen_with_the_selection() {
    let mut world = crate::World::new();
    let slot = crate::ids::PlayerId::new(1).unwrap();
    let mut player = Box::new(crate::world::Player::new());
    player.rts.player_id = crate::ids::PlayerId::new(7).unwrap();
    let handle = world.register_unplaced_player(player);
    world.stage_player(slot, handle);
    assert!(!SweepInputs::read(&world, std::iter::empty()).players.contains_key(&handle));
    world.install_player_from_handle(slot, handle);
    let snapshot = SweepInputs::read(&world, std::iter::empty());
    world.take_player(slot);
    assert_eq!(snapshot.players.get(&handle), Some(&7));
}

#[test]
fn mobile_filter_respects_reload_shadowing_and_preserves_duplicate_airports() {
    let mut world = crate::World::new();
    let class_id = crate::ids::ClassId::new(1);
    let mut class = crate::world::UnitClass::new();
    class.fields.unit_type = known::unit::B_AIRPORT;
    world.unit_classes_mut().insert(class_id, class);
    let mut add = |hp| {
        let mut u = Box::new(crate::world::Unit::new(true));
        u.unit.hit_points = hp;
        u.unit.unit_class = Some(class_id);
        u.complex.is_commandable = true;
        world.units_mut().insert(u, false).1
    };
    let generations = [(7, add(1)), (7, add(0))];
    for (clearing, expected) in [(false, vec![]), (true, vec![7, 7])] {
        world.unit_ids = crate::units::ffi::UnitIds::reload_fixture(&generations, clearing);
        let mut group = vec![7, 9, EE_UNIT_ID_NONE, 7];
        let snapshot = SweepInputs::read(&world, group.iter().copied());
        snapshot.filter(&mut group, None);
        assert_eq!(group, expected);
    }
}

fn dry(units: &[u32]) -> DryHost<'static, MockHost> {
    DryHost::new(MockHost::default(), units, &())
}

fn player() -> Option<PlayerHandle> {
    Some(PlayerHandle::fixture(7))
}

#[test]
fn the_selection_is_group_zero() {
    let sim_world = &mut crate::World::new();
    let mut h = dry(&[5, 6]);
    let selection = h.selection();
    let mut ids = Vec::new();
    h.group_ids(selection, &mut ids, sim_world);
    assert_eq!(ids, vec![5, 6]);
    assert_eq!(h.player_selection(player(), sim_world), selection);
    let (log, mismatches) = h.finish();
    assert_eq!((log, mismatches), (vec![DryEvent::PlayerSelection as u32, 7], 0));
}

#[test]
fn route_queries_use_the_dry_selection_and_skip_missing_slots() {
    let sim_world = &mut crate::World::new();
    let mut h = dry(&[7, 8]);
    let selection = h.selection();
    let absent = OrderMember::Slot(selection, 2);
    assert_eq!(h.path_to_point(absent, 2., 3., sim_world), None);
    assert_eq!(h.patrol_leader(absent, true, sim_world), None);
    assert!(h.patrol_target(absent, player(), sim_world).is_none());
    assert!(h.game.calls.is_empty());
    h.game.path_point = Some((5., 6., 7.));
    let first = OrderMember::Slot(selection, 0);
    assert_eq!(h.path_to_point(first, 2., 3., sim_world), Some((5., 6., 7.)));
    assert_eq!(h.patrol_leader(first, false, sim_world), Some((7, None)));
    assert_eq!(h.finish().0, vec![DryEvent::PathPoint as u32, 7, bits(2.), bits(3.), bits(5.), bits(6.), bits(7.)]);
}

#[test]
fn a_carrier_part_logs_the_complex_id_before_its_load_goal() {
    let sim_world = &mut crate::World::new();
    use crate::units::host::LoadTraits;
    let transport = LoadTraits { transport: true, ..Default::default() };
    let mut h = dry(&[]);
    h.game.complex_of.insert(5, 9);
    h.game.load_traits.insert(9, transport);
    h.game.load_goals.insert(9, 0x7000);
    let carrier = h.load_carrier(5, EEUnitGoalKind::kGoalLoadTransport, sim_world).unwrap();
    assert_eq!((carrier.id, carrier.traits), (9, transport));
    assert_eq!(h.load_goal(carrier.goal).real.index(), 0x7000);
    h.game.complex_of.insert(5, EE_UNIT_ID_NONE);
    assert!(h.load_carrier(5, EEUnitGoalKind::kGoalLoadTransport, sim_world).is_none());
    assert_eq!(
        h.finish().0,
        vec![
            DryEvent::ComplexOf as u32,
            5,
            9,
            DryEvent::LoadGoal as u32,
            9,
            EEUnitGoalKind::kGoalLoadTransport as u32,
            1,
            DryEvent::ComplexOf as u32,
            5,
            EE_UNIT_ID_NONE,
        ]
    );
}

#[test]
fn groups_get_tags_and_their_calls_log_them() {
    let sim_world = &mut crate::World::new();
    let mut h = dry(&[]);
    let selection = h.selection();
    let g = h.active_group_new(player(), sim_world);
    assert_ne!(g, selection);
    h.group_order(g, GroupGoal::Prepared(None), false, EEUnitActionID::kActionIdle, GroupStart::Replace, sim_world);
    h.pending_push(player(), g, sim_world);
    h.group_add_unit(g, 0xffff_fff0, sim_world);
    let mut ids = Vec::new();
    h.group_ids(g, &mut ids, sim_world);
    // a unit no id resolves is kept as none
    assert_eq!(ids, vec![EE_UNIT_ID_NONE]);
    h.group_remove_unit(g, 0xffff_fff0, sim_world);
    h.group_ids(g, &mut ids, sim_world);
    assert!(ids.is_empty());
    assert!(h.game.calls.is_empty(), "no world call");
    let (log, _) = h.finish();
    assert_eq!(
        log,
        vec![
            DryEvent::NewGroup as u32,
            1,
            DryEvent::ClearGoal as u32,
            1,
            DryEvent::SetAction as u32,
            1,
            EEUnitActionID::kActionIdle as u32,
            DryEvent::Plan as u32,
            1,
            DryEvent::Pending as u32,
            7,
            1,
            DryEvent::AddUnit as u32,
            1,
            0xffff_fff0,
            DryEvent::RemoveUnit as u32,
            1,
            0xffff_fff0
        ]
    );
}

#[test]
fn goals_are_records_of_their_arguments() {
    let sim_world = &mut crate::World::new();
    let mut h = dry(&[]);
    let spec = EeGoalSpec::Explore { b1c: true };
    let goal = h.goal_new(&spec, sim_world).expect("an explore goal is made");
    assert_eq!(goal_trace(spec).kind, 10);
    assert_eq!(h.goal_of(goal.index()).constructor, goal_trace(spec).constructor);
    let clone = h.goal_clone(&goal, sim_world).unwrap();
    assert_ne!(clone, goal);
    h.goal_release(clone, sim_world);
    // a heal goal of a unit no id resolves is not made
    let heal = EeGoalSpec::Heal { target: EE_UNIT_ID_NONE, b1c: false };
    assert!(h.goal_new(&heal, sim_world).is_none());
    let (log, _) = h.finish();
    let none = EE_UNIT_ID_NONE;
    let mut expected = vec![DryEvent::LogGoalNew as u32, 1, none, none, 0, 0, 0, 1, 0, 0, none, 1];
    expected.extend([DryEvent::Clone as u32, 1, DryEvent::LogGoalRelease as u32, 1]);
    expected.extend([DryEvent::LogGoalNew as u32, 5, none, none, 0, 0, 0, 0, 0, 0, none, 0]);
    assert_eq!(log, expected);
}

#[test]
fn the_draws_walk_the_range_without_drawing() {
    let mut h = dry(&[]);
    assert_eq!([h.random(2, 4), h.random(2, 4), h.random(2, 4), h.random(2, 4)], [2, 3, 4, 2]);
    assert_eq!(h.random(5, 1), 5);
    assert!(h.game.calls.is_empty());
    let (log, _) = h.finish();
    assert_eq!(&log[..4], &[DryEvent::Random as u32, 2, 4, 2]);
    assert_eq!(&log[log.len() - 4..], &[DryEvent::Random as u32, 5, 1, 5]);
}

#[test]
fn reads_go_to_the_game_and_are_logged() {
    let sim_world = &mut crate::World::new();
    let mut h = dry(&[]);
    h.game.height = 2.5;
    h.game.town_point = Some(42);
    assert_eq!(h.map_height(1.0, 2.0, sim_world), Some(2.5));
    assert_eq!(h.patrol_leader(OrderMember::Unit(9), true, sim_world), Some((9, Some(42))));
    assert_eq!(h.game.calls, vec![Call::MapHeight(1.0f32.to_bits(), 2.0f32.to_bits()), Call::TownPoint(9)]);
    let (log, _) = h.finish();
    assert_eq!(
        log,
        vec![
            DryEvent::MapHeight as u32,
            1.0f32.to_bits(),
            2.0f32.to_bits(),
            2.5f32.to_bits(),
            DryEvent::TownPoint as u32,
            9,
            1,
            42
        ]
    );
}

#[test]
fn the_dry_answers_never_ask_the_game() {
    let sim_world = &mut crate::World::new();
    let mut h = dry(&[]);
    assert!(h.can_produce(player(), TechnologyId::new(12)));
    assert_eq!(h.make_building(player(), ClassId::new(3), [4, 5], sim_world), DRY_BUILDING);
    let mut farms = Vec::new();
    h.free_farms(EE_UNIT_ID_NONE, &mut farms, sim_world);
    assert_eq!(farms, DRY_FARMS.to_vec());
    assert_eq!(h.wall_plan(player(), TechnologyId::new(1), (0.0, 0.0), (1.0, 1.0), sim_world).len(), 2);
    assert!(h.game.calls.is_empty());
    let (log, _) = h.finish();
    assert_eq!(&log[..5], &[DryEvent::CanProduce as u32, 7, 12, DryEvent::MakeBuilding as u32, 7]);
    assert_eq!(&log[8..13], &[DryEvent::FreeFarms as u32, EE_UNIT_ID_NONE, 2, DRY_FARMS[0], DRY_FARMS[1]]);
}

#[test]
fn a_load_goal_the_dry_host_made_reads_its_carrier() {
    let sim_world = &mut crate::World::new();
    let mut h = dry(&[]);
    let goal = h.load_goal_new(EEUnitGoalKind::kGoalLoadGarrison, 8, &[1, 2], true, sim_world);
    assert_eq!(h.load_goal_fields(goal, sim_world), (true, 8, 9));
    let odd = h.load_goal_new(EEUnitGoalKind::kGoalLoadGarrison, 9, &[], false, sim_world);
    assert!(!h.load_goal_fields(odd, sim_world).0);
    let (log, _) = h.finish();
    assert_eq!(&log[..8], &[DryEvent::NewLoad as u32, 12, 8, 1, 2, 1, 2, DryEvent::LoadFields as u32]);
    assert_eq!(&log[8..12], &[DryConstructor::NewLoad as u32, 1, 8, 9]);
}

#[test]
fn a_keep_counts_the_disagreements_of_the_two_tests() {
    let sim_world = &mut crate::World::new();
    // the store holds none of the units: its test keeps none, the objects' (the tests' reads) keep every one
    let mut h = dry(&[0x5eed_0003, 0x5eed_0004]);
    let selection = h.selection();
    h.group_keep_ground_attackers(selection, sim_world);
    let mut ids = Vec::new();
    h.group_ids(selection, &mut ids, sim_world);
    assert!(ids.is_empty());
    let (log, mismatches) = h.finish();
    assert_eq!((log, mismatches), (vec![DryEvent::KeepGround as u32, 0, 0], 2));
}

#[test]
fn interleaved_cases_keep_their_draws_and_logs_separate() {
    let sim_world = &mut crate::World::new();
    let mut a = dry(&[5]);
    let mut b = dry(&[6]);
    assert_eq!(a.random(10, 12), 10);
    assert_eq!(b.random(10, 12), 10);
    assert_eq!(a.random(10, 12), 11);
    let mut ids = Vec::new();
    a.group_ids(a.selection(), &mut ids, sim_world);
    assert_eq!(ids, vec![5]);
    b.group_ids(b.selection(), &mut ids, sim_world);
    assert_eq!(ids, vec![6]);
    assert_eq!(a.finish(), (vec![DryEvent::Random as u32, 10, 12, 10, DryEvent::Random as u32, 10, 12, 11], 0));
    assert_eq!(b.finish(), (vec![DryEvent::Random as u32, 10, 12, 10], 0));
}

#[test]
fn preview_skips_live_production_and_stops_after_a_duplicate_capitol() {
    let sim_world = &mut crate::World::new();
    use crate::units::host::BuildingRequest;
    let mut h = dry(&[42]);
    h.game.capitols = 1;
    h.game.tech_classes.insert(8, known::unit::B_CAPITOL);
    let order = BuildingRequest::Group(h.selection());
    assert!(h.building_technology(player(), TechnologyId::new(8), order, sim_world).is_none());
    assert_eq!(h.game.calls, vec![Call::TechClass(8), Call::Capitols]);
    h.game.capitols = 0;
    h.game.produce = false;
    assert_eq!(
        h.building_technology(player(), TechnologyId::new(8), order, sim_world),
        Some((42, known::unit::B_CAPITOL, 0))
    );
    assert_eq!(h.game.calls, vec![Call::TechClass(8), Call::Capitols, Call::TechClass(8), Call::Capitols]);
}

#[test]
fn technology_and_caster_reads_preserve_capture_order_and_short_circuiting() {
    let sim_world = &mut crate::World::new();
    let mut h = dry(&[]);
    h.game.capitols = 2;
    h.game.tech_classes.insert(8, known::unit::B_CAPITOL);
    assert_eq!(
        h.building_technology(
            player(),
            TechnologyId::new(8),
            crate::units::host::BuildingRequest::Preview(42),
            sim_world
        ),
        Some((42, known::unit::B_CAPITOL, 2))
    );
    h.game.object_hp.insert(42, 1);
    h.game.object_types.insert(42, ClassId::new(3));
    h.game.power.insert(42, 7);
    h.game.cost = 9;
    assert!(h.caster(player(), TechnologyId::new(8), 42, CastCheck::RejectedTarget, sim_world).is_none());
    assert!(!h.caster(player(), TechnologyId::new(8), 42, CastCheck::All, sim_world).unwrap().allowed());
    h.game.contains.push(ClassId::new(3));
    assert!(!h
        .caster(
            player(),
            TechnologyId::new(8),
            42,
            CastCheck::Single(Some(crate::ids::CalamityClassHandle::fixture(1))),
            sim_world
        )
        .unwrap()
        .allowed());
    assert!(h.caster(player(), TechnologyId::new(8), 42, CastCheck::All, sim_world).unwrap().allowed());
    let (log, _) = h.finish();
    assert_eq!(
        log,
        [
            DryEvent::TechClass as u32,
            7,
            8,
            1,
            known::unit::B_CAPITOL.raw().into(),
            DryEvent::Capitols as u32,
            7,
            2,
            DryEvent::Contains as u32,
            7,
            8,
            3,
            0,
            DryEvent::Contains as u32,
            7,
            8,
            3,
            1,
            DryEvent::Power as u32,
            42,
            7,
            DryEvent::Cost as u32,
            9,
            DryEvent::Contains as u32,
            7,
            8,
            3,
            1
        ]
    );
}

#[test]
fn group_acknowledgement_draws_only_for_nonempty_groups_in_member_order() {
    let sim_world = &mut crate::World::new();
    let mut h = dry(&[5, 6]);
    let selection = h.selection();
    let empty = h.active_group_new(player(), sim_world);
    h.acknowledge_group(player(), empty, sim_world);
    h.acknowledge_group(player(), selection, sim_world);
    h.acknowledge_group(player(), selection, sim_world);
    let (log, mismatches) = h.finish();
    assert_eq!(mismatches, 0);
    assert_eq!(
        log,
        [
            DryEvent::NewGroup as u32,
            1,
            DryEvent::Random as u32,
            0,
            1,
            0,
            DryEvent::Acknowledge as u32,
            7,
            0,
            0,
            5,
            DryEvent::Random as u32,
            0,
            1,
            1,
            DryEvent::Acknowledge as u32,
            7,
            0,
            1,
            6
        ]
    );
}

#[test]
fn dry_inputs_keep_the_registered_tile_goal_and_route_after_the_world_changes() {
    use crate::units::patrol_group::EeUnitsPatrolGroup;
    let mut world = crate::World::new();
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.rts.tile_xy = Some([3, 7]);
    unit.rts.unit_id = 41;
    let goal = world.goals_mut().alloc(EEUnitGoalKind::kGoalPatrol, false, 0);
    unit.complex.goal_state = Some(goal);
    let (id, handle) = world.units_mut().insert(unit, false);
    world.unit_ids = crate::units::ffi::UnitIds::reload_fixture(&[(41, handle)], false);
    let group = world.patrol_groups_mut().alloc(EeUnitsPatrolGroup::for_test(vec![handle; 2]));
    let inputs = SweepInputs::read(&world, [41].into_iter());
    world.units_mut().get_mut(id).unwrap().rts.tile_xy.get_or_insert_default()[1] = 99;
    world.patrol_groups_mut().remove(group);
    let row = &inputs.live[&41];
    assert_eq!((row.tile, row.goal), ((3, 7), Some(EEUnitGoalKind::kGoalPatrol)));
    assert_eq!(inputs.route_words(Some(group)), [3, 41]);
    assert_eq!(inputs.route_words(None), [0, EE_UNIT_ID_NONE]);
    let later = SweepInputs::read(&world, [41].into_iter());
    assert_eq!(later.live[&41].tile, (3, 99));
    assert_eq!(later.route_words(Some(group)), [1, EE_UNIT_ID_NONE]);
}

#[test]
fn rejected_boarders_publish_their_order_before_the_first_plan() {
    let sim_world = &mut crate::World::new();
    let mut h = dry(&[]);
    let group = h.active_group_new(player(), sim_world);
    let spec = EeGoalSpec::Move { point: [12., 19.], b1c: true };
    h.group_order(
        group,
        GroupGoal::Create(spec),
        false,
        crate::unit_ids::EEUnitActionID::kActionPrepareToMove,
        GroupStart::Publish(player()),
        sim_world,
    );
    let (log, _) = h.finish();
    assert!(log.ends_with(&[
        DryEvent::SetGoal as u32,
        1,
        goal_trace(spec).constructor as u32,
        0,
        DryEvent::SetAction as u32,
        1,
        8000,
        DryEvent::Pending as u32,
        7,
        1,
        DryEvent::Plan as u32,
        1
    ]));
}

#[test]
fn failed_group_constructor_still_sets_the_action_and_plans() {
    let sim_world = &mut crate::World::new();
    let mut h = dry(&[]);
    let group = h.active_group_new(player(), sim_world);
    let spec = EeGoalSpec::Heal { target: EE_UNIT_ID_NONE, b1c: false };
    h.group_order(
        group,
        GroupGoal::Create(spec),
        true,
        crate::unit_ids::EEUnitActionID::kActionDying,
        GroupStart::Replace,
        sim_world,
    );
    let (log, _) = h.finish();
    let none = EE_UNIT_ID_NONE;
    assert_eq!(
        log,
        [
            DryEvent::NewGroup as u32,
            1,
            DryEvent::ClearGoal as u32,
            1,
            DryEvent::LogGoalNew as u32,
            5,
            none,
            none,
            0,
            0,
            0,
            0,
            0,
            0,
            none,
            0,
            DryEvent::SetAction as u32,
            1,
            6000,
            DryEvent::Plan as u32,
            1
        ]
    );
}

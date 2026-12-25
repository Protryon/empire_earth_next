use super::*;
use crate::ids::{GoalId, UnitClassHandle, UnitHandle};
use crate::unit_ids::EEUnitActionID;
use crate::unit_ids::EEUnitGoalKind;
use std::collections::BTreeMap;

const U: UnitHandle = UnitHandle::fixture(7);

/// Test-only observation tags. Production calls typed methods directly.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Step {
    Behavior,
    GoalKind,
    GoalForcedMove,
    GoalB1C,
    SearchTimer,
    ContactHeading,
    ContactLocation,
    FindTargetNear,
    FindNearbyTarget,
    GoalState,
    IsLandBuilding,
    AttackOf,
    Category,
    AsComplex,
    NewAttack,
    SetGoal,
    NoticeForeign,
    RestartSearch,
    FindDrop,
    PopBuildTarget,
    NewBuildRepair,
    StartAction,
    SelectToRelease,
    EruptVolcano,
    HasSunk,
}
#[derive(Default)]
struct Mock {
    behavior: ee_data::tables::EeDataUnitBehaviorFields,
    log: Vec<(Step, u64, i64, i64)>,
    answers: BTreeMap<(Step, u64), i64>,
    floats: BTreeMap<(Step, u64), f32>,
    point: [f32; 3],
    radius: Option<f32>,
    conversion: (bool, Option<bool>),
    point_input: Option<[f32; 3]>,
}

impl Mock {
    fn answer(mut self, op: Step, b: u64, value: i64) -> Self {
        self.answers.insert((op, b), value);
        self
    }
    fn float(mut self, op: Step, b: u64, value: f32) -> Self {
        self.floats.insert((op, b), value);
        self
    }
    fn ops(&self) -> Vec<Step> {
        self.log.iter().map(|e| e.0).collect()
    }
    fn asked(&self, op: Step) -> Option<&(Step, u64, i64, i64)> {
        self.log.iter().find(|e| e.0 == op)
    }
}

struct Search<'a> {
    host: &'a mut Mock,
    goal: Option<GoalId>,
}

impl SearchInput for Search<'_> {
    fn kind(&mut self) -> Option<EEUnitGoalKind> {
        if self.goal.is_none() {
            None
        } else {
            self.host.goal_kind(self.goal)
        }
    }
    fn forced_move(&mut self) -> bool {
        self.host.log.push((Step::GoalForcedMove, GoalId::tag(self.goal), 0, 0));
        self.host.answers.get(&(Step::GoalForcedMove, GoalId::tag(self.goal))).copied().unwrap_or(0) != 0
    }
    fn timer(&mut self) -> i32 {
        self.host.log.push((Step::SearchTimer, 0, 0, 0));
        self.host.answers.get(&(Step::SearchTimer, 0)).copied().unwrap_or(0) as i32
    }
    fn heading(&mut self) -> f32 {
        self.host.log.push((Step::ContactHeading, 0, 0, 0));
        self.host.floats.get(&(Step::ContactHeading, 0)).copied().unwrap_or_default()
    }
    fn returns_to_contact(&mut self) -> bool {
        self.host.log.push((Step::Behavior, 0, 0, 0));
        self.host.behavior.returns_to_initial_contact_location
    }
    fn suppress_contact(&mut self) -> bool {
        self.goal.is_some() && self.host.goal_b1c(self.goal)
    }
    fn location(&mut self) -> [f32; 3] {
        self.host.log.push((Step::ContactLocation, 0, 0, 0));
        self.host.point
    }
}

impl Mock {
    fn goal_kind(&mut self, goal: Option<GoalId>) -> Option<EEUnitGoalKind> {
        self.log.push((Step::GoalKind, GoalId::tag(goal), 0, 0));
        let kind = self.answers.get(&(Step::GoalKind, GoalId::tag(goal))).copied()?;
        EEUnitGoalKind::from_id(kind as u32)
    }
    fn goal_b1c(&mut self, goal: Option<GoalId>) -> bool {
        self.log.push((Step::GoalB1C, GoalId::tag(goal), 0, 0));
        self.answers.get(&(Step::GoalB1C, GoalId::tag(goal))).copied().unwrap_or(0) != 0
    }
}
impl TargetInput for Mock {
    fn allocate_attack(&mut self, unit: UnitHandle, target: UnitHandle) -> GoalId {
        let sim_world = &mut crate::World::new();
        self.new_attack(unit, target, sim_world)
    }
    fn current_goal(&mut self, unit: UnitHandle) -> Option<(EEUnitGoalKind, bool)> {
        assert_eq!(unit, U);
        self.log.push((Step::GoalState, 0, 0, 0));
        let goal = self.answers.get(&(Step::GoalState, 0)).copied().unwrap_or(0) as u64;
        if goal == 0 {
            return None;
        }
        let kind = self.goal_kind(GoalId::tagged(goal))?;
        Some((kind, kind == EEUnitGoalKind::kGoalAttackUnit && self.goal_b1c(GoalId::tagged(goal))))
    }
    fn is_land_building(&mut self, target: UnitHandle) -> bool {
        self.log.push((Step::IsLandBuilding, target.raw_u64(), 0, 0));
        self.answers.get(&(Step::IsLandBuilding, target.raw_u64())).copied().unwrap_or(0) != 0
    }
    fn attack_of(&mut self, target: UnitHandle) -> f32 {
        self.log.push((Step::AttackOf, target.raw_u64(), 0, 0));
        self.floats.get(&(Step::AttackOf, target.raw_u64())).copied().unwrap_or_default()
    }
    fn category(&mut self, unit: UnitHandle) -> Option<EEUnitCategory> {
        assert_eq!(unit, U);
        self.log.push((Step::Category, 0, 0, 0));
        EEUnitCategory::from_id(self.answers.get(&(Step::Category, 0)).copied().unwrap_or(0) as u32)
    }
    fn as_complex(&mut self, target: UnitHandle) -> Option<UnitHandle> {
        self.log.push((Step::AsComplex, target.raw_u64(), 0, 0));
        UnitHandle::from_u64(self.answers.get(&(Step::AsComplex, target.raw_u64())).copied().unwrap_or(0) as u64)
    }
}

fn attack_nearby(host: &mut Mock, unit: UnitHandle, goal: Option<GoalId>, sim_world: &mut crate::World) -> bool {
    assert_eq!(unit, U);
    let search = Search { host, goal }.plan();
    let search = search.map(|search| {
        let target = if let Some([x, y]) = search.contact_tile() {
            host.find_target_near(unit, x, y, 1.)
        } else {
            host.find_nearby_target(unit)
        };
        (search.kind, target)
    });
    super::attack_nearby(host, unit, goal, search, sim_world)
}
impl Mock {
    fn find_target_near(&mut self, unit: UnitHandle, x: i32, y: i32, radius: f32) -> Option<UnitHandle> {
        assert_eq!(unit, U);
        self.log.push((Step::FindTargetNear, 0, i64::from(x), i64::from(y)));
        self.radius = Some(radius);
        UnitHandle::from_u64(self.answers.get(&(Step::FindTargetNear, 0)).copied().unwrap_or(0) as u64)
    }
    fn find_nearby_target(&mut self, unit: UnitHandle) -> Option<UnitHandle> {
        assert_eq!(unit, U);
        self.log.push((Step::FindNearbyTarget, 0, 0, 0));
        UnitHandle::from_u64(self.answers.get(&(Step::FindNearbyTarget, 0)).copied().unwrap_or(0) as u64)
    }
}
impl UaiHost for Mock {
    fn conversion(
        &mut self,
        priest: UnitHandle,
        target: UnitHandle,
        _sim_world: &mut crate::World,
    ) -> (bool, Option<bool>) {
        assert_eq!((priest, target), (U, UnitHandle::fixture(56)));
        self.conversion
    }
    fn target_decision(
        &mut self,
        unit: UnitHandle,
        target: UnitHandle,
        sim_world: &mut crate::World,
    ) -> TargetDecision {
        let decision = self.decide(unit, target);
        if matches!(decision, TargetDecision::Ignore) {
            self.finish_search(unit, None, sim_world);
        }
        decision
    }
    fn new_attack(&mut self, unit: UnitHandle, target: UnitHandle, _sim_world: &mut crate::World) -> GoalId {
        assert_eq!(unit, U);
        self.log.push((Step::NewAttack, target.raw_u64(), 0, 0));
        GoalId::tagged(self.answers.get(&(Step::NewAttack, target.raw_u64())).copied().unwrap_or(0) as u64).unwrap()
    }
    fn set_goal(&mut self, unit: UnitHandle, goal: GoalId, keep: bool, _sim_world: &mut crate::World) {
        assert_eq!(unit, U);
        self.log.push((Step::SetGoal, GoalId::tag(goal), i64::from(keep), 0));
    }
    fn finish_search(&mut self, unit: UnitHandle, attacked: Option<UnitHandle>, _sim_world: &mut crate::World) {
        assert_eq!(unit, U);
        if let Some(target) = attacked {
            self.log.push((Step::NoticeForeign, target.raw_u64(), 0, 0));
        }
        self.log.push((Step::RestartSearch, 0, 0, 0));
    }
    fn find_drop(
        &mut self,
        unit: UnitHandle,
        point: &mut [f32; 3],
        _sim_world: &mut crate::World,
    ) -> Option<UnitHandle> {
        assert_eq!(unit, U);
        self.log.push((Step::FindDrop, 0, 0, 0));
        self.point_input = Some(*point);
        *point = self.point;
        UnitHandle::from_u64(self.answers.get(&(Step::FindDrop, 0)).copied().unwrap_or(0) as u64)
    }
    fn pop_build_target(&mut self, unit: UnitHandle, _sim_world: &mut crate::World) -> Option<UnitHandle> {
        assert_eq!(unit, U);
        self.log.push((Step::PopBuildTarget, 0, 0, 0));
        UnitHandle::from_u64(self.answers.get(&(Step::PopBuildTarget, 0)).copied().unwrap_or(0) as u64)
    }
    fn new_build_repair(&mut self, unit: UnitHandle, site: UnitHandle, _sim_world: &mut crate::World) -> GoalId {
        assert_eq!(unit, U);
        self.log.push((Step::NewBuildRepair, site.raw_u64(), 0, 0));
        GoalId::tagged(self.answers.get(&(Step::NewBuildRepair, site.raw_u64())).copied().unwrap_or(0) as u64).unwrap()
    }
    fn start_action(&mut self, unit: UnitHandle, action: EEUnitActionID, _sim_world: &mut crate::World) {
        assert_eq!(unit, U);
        self.log.push((Step::StartAction, 0, action as i64, 0));
    }
    fn select_to_release(
        &mut self,
        unit: UnitHandle,
        class: Option<UnitClassHandle>,
        _sim_world: &mut crate::World,
    ) -> bool {
        assert_eq!(unit, U);
        self.log.push((Step::SelectToRelease, UnitClassHandle::opt_u64(class), 0, 0));
        self.answers.get(&(Step::SelectToRelease, UnitClassHandle::opt_u64(class))).copied().unwrap_or(0) != 0
    }
    fn erupt_volcano(
        &mut self,
        unit: UnitHandle,
        class: Option<UnitClassHandle>,
        _sim_world: &mut crate::World,
    ) -> bool {
        assert_eq!(unit, U);
        self.log.push((Step::EruptVolcano, UnitClassHandle::opt_u64(class), 0, 0));
        self.answers.get(&(Step::EruptVolcano, UnitClassHandle::opt_u64(class))).copied().unwrap_or(0) != 0
    }
    fn has_sunk(&mut self, unit: UnitHandle, class: Option<UnitClassHandle>, _sim_world: &crate::World) -> bool {
        assert_eq!(unit, U);
        self.log.push((Step::HasSunk, UnitClassHandle::opt_u64(class), 0, 0));
        self.answers.get(&(Step::HasSunk, UnitClassHandle::opt_u64(class))).copied().unwrap_or(0) != 0
    }
}

#[test]
fn empty_queue_does_not_set_a_goal() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default();
    assert!(!start_next_build(&mut h, U, sim_world));
    assert_eq!(h.ops(), vec![Step::PopBuildTarget]);
}

#[test]
fn attack_nearby_waits_for_the_search_timer() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default().answer(Step::SearchTimer, 0, 5);
    assert!(!attack_nearby(&mut h, U, None, sim_world));
    assert_eq!(h.ops(), vec![Step::SearchTimer]);
}

#[test]
fn attack_nearby_near_the_initial_contact_keeps_a_move_goal() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default()
        .answer(Step::GoalKind, 40, 1)
        .answer(Step::SearchTimer, 0, 9)
        .float(Step::ContactHeading, 0, 0.5)
        .answer(Step::FindTargetNear, 0, 55)
        .answer(Step::IsLandBuilding, 55, 0)
        .answer(Step::NewAttack, 55, 66);
    h.behavior.returns_to_initial_contact_location = true;
    h.point = [3.7, -0.5, 0.0];
    assert!(attack_nearby(&mut h, U, Some(GoalId::fixture(40)), sim_world));
    let near = *h.asked(Step::FindTargetNear).unwrap();
    assert_eq!((near.2, near.3), (3, -1));
    let set = *h.asked(Step::SetGoal).unwrap();
    assert_eq!((set.1, set.2), (66, 1));
    assert_eq!(
        h.ops(),
        vec![
            Step::GoalKind,
            Step::GoalForcedMove,
            Step::SearchTimer,
            Step::ContactHeading,
            Step::Behavior,
            Step::GoalB1C,
            Step::ContactLocation,
            Step::FindTargetNear,
            Step::GoalState,
            Step::Category,
            Step::NewAttack,
            Step::SetGoal,
            Step::NoticeForeign,
            Step::RestartSearch,
        ]
    );
    // the range was 1.0
    assert_eq!(h.radius, Some(1.0));
}

#[test]
fn a_priest_does_not_attack_a_unit_it_cannot_convert() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default()
        .float(Step::ContactHeading, 0, NO_HEADING)
        .answer(Step::FindNearbyTarget, 0, 55)
        .answer(Step::GoalState, 0, 30)
        .answer(Step::GoalKind, 30, 2)
        .answer(Step::IsLandBuilding, 55, 1)
        .float(Step::AttackOf, 55, 2.0)
        .answer(Step::Category, 0, EEUnitCategory::kUnitCategoryBuildingPriest as i64)
        .answer(Step::AsComplex, 55, 56)
        .answer(Step::NewAttack, 55, 40);
    h.conversion = (true, Some(true));
    assert!(!attack_nearby(&mut h, U, None, sim_world));
    assert!(h.asked(Step::NewAttack).is_none());
    assert_eq!(*h.ops().last().unwrap(), Step::RestartSearch);
    h.conversion = (false, None);
    assert!(!attack_nearby(&mut h, U, None, sim_world));

    // A shielded result must not veto the next target when cyber units skip
    // the shield check and the conversion succeeds without writing that flag.
    h.conversion = (false, Some(true));
    assert!(!attack_nearby(&mut h, U, None, sim_world));
    h.conversion = (true, None);
    assert!(attack_nearby(&mut h, U, None, sim_world));
    assert!(h.asked(Step::NewAttack).is_some());
}

#[test]
fn an_attack_on_a_defenceless_building_is_kept() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default()
        .float(Step::ContactHeading, 0, NO_HEADING)
        .answer(Step::FindNearbyTarget, 0, 55)
        .answer(Step::GoalState, 0, 30)
        .answer(Step::GoalKind, 30, 2)
        .answer(Step::IsLandBuilding, 55, 1)
        .float(Step::AttackOf, 55, 0.0);
    assert!(!attack_nearby(&mut h, U, None, sim_world));
    assert!(h.asked(Step::Category).is_none());
}

#[test]
fn obstacle_wait_rounds_motion_and_keeps_the_original_goal() {
    use super::super::step::UnitStep;
    use crate::world::game_hooks::TestOwner;
    let mut world = crate::World::new();
    let class = crate::ids::ClassId::new(1);
    let mut cls = crate::world::UnitClass::new();
    cls.fields.is_melee = true;
    world.unit_classes_mut().insert(class, cls);
    let goal = world.goals_mut().alloc(EEUnitGoalKind::kGoalAttackUnit, false, 0);
    let (id, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    let u = world.units_mut().get_mut(id).unwrap();
    u.unit.unit_class = Some(class);
    u.complex.velocity = 1.;
    u.complex.collision_resolution_count = 2000.5;
    u.complex.active_goal = Some(goal);
    u.complex.blocking_unit = Some(id);
    world.restore_gameplay_seed(7);
    let blocked = TestOwner(std::sync::Mutex::new(world));
    assert!((&blocked as &dyn crate::world::game_hooks::GameWorld).update(|world| obstacle(&blocked, unit, world)));
    let mut world = blocked.0.into_inner().unwrap();
    assert_eq!(world.gameplay_seed(), 7);
    world.units_mut().get_mut(id).unwrap().complex.blocking_unit = None;
    world.units_mut().get_mut(id).unwrap().complex.active_goal = None;
    assert!(UnitStep::for_tick(&mut world, unit).finish_obstacle_wait(Some(goal), 1.0));
    assert_eq!(world.units().get(id).unwrap().complex.collision_resolution_count, 0.);
    world.units_mut().get_mut(id).unwrap().complex.collision_resolution_count = 4000.;
    assert!(!UnitStep::for_tick(&mut world, unit).finish_obstacle_wait(None, 1.0));
    world.units_mut().get_mut(id).unwrap().complex.collision_resolution_count = 0.;
    world.units_mut().get_mut(id).unwrap().complex.active_goal = Some(goal);
    // The original melee attack expires below 2501. A fresh no-goal wait
    // would require at least 3000, even on the lowest draw.
    world.observe_draws(move |_, world| {
        world.ignore_draws();
        let u = world.units_mut().get_mut(id).unwrap();
        u.complex.collision_resolution_count = 2600.;
        u.complex.active_goal = None;
    });
    let owner = std::rc::Rc::new(crate::world::game_hooks::WorldStore::new(world));
    assert!((owner.as_ref() as &dyn crate::world::game_hooks::GameWorld).update(|world| obstacle(
        owner.as_ref(),
        unit,
        world
    )));
    assert_eq!(owner.inspect(|w| w.gameplay_seed()), ee_base::random::URandom::new(7).next_in_series());
    assert_eq!(owner.inspect(|w| w.units().get(id).unwrap().complex.collision_resolution_count), 0.);
}

#[test]
fn owner_range_resolves_the_attached_computer_and_missing_brain() {
    let mut world = crate::World::new();
    let id = crate::ids::PlayerId::new(3).unwrap();
    let mut item = Box::new(crate::world::Unit::new(true));
    item.rts.player = Some(id);
    let (_, unit) = world.units_mut().insert(item, true);
    assert_eq!(OwnerState::read(&world, world.units().get_by_handle(unit)).flags, Owner::default());
    let mut cp = Box::new(crate::world::Player::new_computer());
    cp.rts.player_id = crate::ids::PlayerId::new(3).unwrap();
    cp.objects.computer_player = Some(crate::ids::PlayerHandle::fixture(1));
    cp.computer_mut().unwrap().fields.max_attack_response_range = 27.5;
    world.set_player(id, cp);
    let state = OwnerState::read(&world, world.units().get_by_handle(unit));
    assert!(state.flags.computer && !state.flags.human);
    assert_eq!(state.range, 27.5);
    let mut pending = Box::new(crate::world::Player::new());
    pending.rts.player_id = crate::ids::PlayerId::new(3).unwrap();
    pending.objects.computer_player = Some(crate::ids::PlayerHandle::fixture(1));
    world.set_player(id, pending);
    let state = OwnerState::read(&world, world.units().get_by_handle(unit));
    assert!(state.flags.computer);
    assert_eq!(state.range, 0.);
}

#[test]
fn owner_and_ranges() {
    let sim_world = &mut crate::World::new();
    let human = OwnerState { flags: Owner { human: true, computer: false }, range: 0. };
    assert_eq!(human.response(|| 12.), 12.);
    let computer = OwnerState { flags: Owner { human: false, computer: true }, range: 0. };
    assert_eq!(computer.response(|| panic!("computer without a brain uses zero")), 0.);
    let mut h = Mock::default().answer(Step::HasSunk, 4, 1);
    assert!(member(&mut h, U, Some(UnitClassHandle::fixture(4)), Member::HasSunk, sim_world));
}

#[test]
fn drop_location_starts_clear() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock { point: [1., 2., 3.], ..Default::default() }.answer(Step::FindDrop, 0, 44);
    let (target, point) = drop_location(&mut h, U, sim_world);
    assert_eq!(h.point_input, Some([0.0; 3]));
    assert_eq!((target, point), (Some(UnitHandle::fixture(44)), [1.0, 2.0, 3.0]));
    assert_eq!(h.ops(), vec![Step::FindDrop]);
}

#[test]
fn the_build_queue_starts_the_next_site() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default().answer(Step::PopBuildTarget, 0, 31).answer(Step::NewBuildRepair, 31, 32);
    assert!(start_next_build(&mut h, U, sim_world));
    let set = *h.asked(Step::SetGoal).unwrap();
    assert_eq!((set.1, set.2), (32, 0));
    assert_eq!(h.asked(Step::StartAction).unwrap().2, 8017);
}

#[test]
fn a_launch_drops_a_vanished_exiting_unit() {
    use crate::units::{atc, step::UnitStep};
    use crate::world::{game_hooks::GameSession, view_tests::FakeWorld, WorldView};
    let mut world = crate::World::new();
    let pid = crate::ids::PlayerId::new(1).unwrap();
    let class = crate::ids::ClassId::new(1);
    let mut object = crate::world::UnitClass::new();
    object.fields.air_traffic_type = 1;
    world.unit_classes_mut().insert(class, object);
    let mut airport = Box::new(crate::world::Unit::new(true));
    airport.unit.unit_class = Some(class);
    airport.rts.player = Some(pid);
    airport.complex.exiting_unit_id = 0x0100_0001;
    let (key, unit) = world.units_mut().insert(airport, true);
    let mut plane = Box::new(crate::world::Unit::new(true));
    plane.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    plane.rts.unit_id = 0x0100_0001;
    let (id, plane) = world.units_mut().insert(plane, true);
    world.units_mut().get_mut(id).unwrap().unit.complex_unit = Some(id);
    let slot = atc::Slot {
        airport: key.into(),
        landing: Default::default(),
        takeoff: [atc::Item::new(id, atc::RequestKind::TAKEOFF)].into(),
    };
    let controller = world.atcs_mut().insert(atc::EeUnitsAtc { slots: vec![slot], ..Default::default() });
    let mut player = Box::new(crate::world::Player::new());
    player.rts.player_id = crate::ids::PlayerId::new(1).unwrap();
    player.objects.air_traffic[0] = Some(controller);
    player.buckets[1].first = Some(plane);
    player.buckets[1].count = 1;
    let mut header = FakeWorld::default();
    header.rts.num_players = 2;
    header.rts.players[1] = Some(world.name_player(&mut player));
    GameSession::publish(&mut world, WorldView::fixture(&header).fixture_records());
    world.set_player(pid, player);
    assert_eq!(UnitStep::new(&mut world, unit, false).departure(false), Departure::Ready(false));
    assert_eq!(UnitStep::new(&mut world, unit, false).departure(true), Departure::Remove { controller, plane });
    assert_eq!(world.units().get(key).unwrap().complex.exiting_unit_id, -1);
    assert_eq!(world.atcs().get(controller).unwrap().queue_length(key), 1);
    assert_eq!(UnitStep::new(&mut world, unit, false).departure(false), Departure::Ready(true));
}

#[test]
fn launch_preserves_high_passenger_ids_and_short_circuits_empty_traffic() {
    use crate::units::step::UnitStep;
    let mut world = crate::World::new();
    let mut plane = Box::new(crate::world::Unit::new(true));
    plane.rts.unit_id = u32::MAX - 1;
    plane.complex.is_clearance_granted = true;
    let (id, _) = world.units_mut().insert(plane, true);
    let mut airport = Box::new(crate::world::Unit::new(true));
    airport.complex.cargo.push(Some(id));
    airport.complex.exiting_unit_id = -2;
    let (key, unit) = world.units_mut().insert(airport, true);
    assert_eq!(UnitStep::new(&mut world, unit, false).departure(true), Departure::Ready(true));
    world.units_mut().get_mut(id).unwrap().complex.is_clearance_granted = false;
    assert_eq!(UnitStep::new(&mut world, unit, false).departure(true), Departure::Ready(false));
    assert_eq!(UnitStep::new(&mut world, unit, false).departure(false), Departure::Ready(true));
    assert_eq!(world.units().get(key).unwrap().complex.exiting_unit_id, -2);
}

#[test]
fn a_spotted_enemy_bypasses_targeting_but_an_idle_search_requires_a_live_order() {
    use crate::units::cls_condition::NearbyRequest;
    use crate::units::goals::EeUnitsGoalQueue;
    let mut world = crate::World::new();
    let order = world.goals_mut().alloc(EEUnitGoalKind::kGoalLocation, false, 0);
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.complex.target_search_timer = 0;
    unit.complex.initial_contact_heading = NO_HEADING;
    unit.push_owned_goal_queue(Box::new(EeUnitsGoalQueue { goals: vec![Some(order)], ..Default::default() }));
    let (key, _) = world.units_mut().insert(unit, false);
    let permitted = |world: &crate::World, check_targeting| {
        NearbyRequest { goal: None, check_targeting }.plan(world, world.units().get(key)).is_some()
    };
    assert!(permitted(&world, true));
    world.goals_mut().remove(order);
    assert!(!permitted(&world, true));
    assert!(permitted(&world, false));
    world.units_mut().get_mut(key).unwrap().complex.target_search_timer = 1;
    assert!(!permitted(&world, false));
}

#[test]
fn a_forced_move_waits_and_search_reset_reads_the_post_callback_class() {
    use crate::units::cu_records::Change;
    use crate::units::location::EeUnitsLocationGoal;
    use crate::world::goal::GoalKind;
    let mut world = crate::World::new();
    let mut u = Box::new(crate::world::Unit::new(true));
    u.complex.target_search_timer = 42;
    u.complex.initial_contact_heading = NO_HEADING;
    let (id, unit) = world.units_mut().insert(u, true);
    let goal = world.goals_mut().alloc(EEUnitGoalKind::kGoalLocation, false, 0);
    let movement = |forced_move| GoalKind::Location(EeUnitsLocationGoal { forced_move, ..Default::default() });
    let request = crate::units::cls_condition::NearbyRequest { goal: Some(goal), check_targeting: false };
    world.goals_mut().get_mut(goal).unwrap().state = movement(true);
    assert_eq!(request.plan(&world, world.units().get_by_handle(unit)), None);
    world.goals_mut().get_mut(goal).unwrap().state = movement(false);
    assert_eq!(
        request.plan(&world, world.units().get_by_handle(unit)),
        Some(NearbySearch { kind: Some(EEUnitGoalKind::kGoalLocation), contact: None })
    );
    world.goals_mut().remove(goal);
    assert_eq!(request.plan(&world, world.units().get_by_handle(unit)), None);
    let mut class = crate::world::UnitClass::new();
    class.fields.target_search_interval = 777;
    let key = crate::ids::ClassId::new(3);
    world.unit_classes_mut().insert(key, class);
    world.units_mut().get_mut(id).unwrap().unit.unit_class = Some(key);
    Change::RestartSearch.apply(&mut world, Some(unit));
    assert_eq!(world.units().get(id).unwrap().complex.target_search_timer, 777);
    world.units_mut().get_mut(id).unwrap().unit.unit_class = None;
    Change::RestartSearch.apply(&mut world, Some(unit));
    assert_eq!(world.units().get(id).unwrap().complex.target_search_timer, 0);
}

#[test]
fn moving_builders_wait_through_the_long_threshold() {
    let mut motion = Motion {
        category: Some(EEUnitCategory::kUnitCategoryLandCitizen),
        velocity: 1.0,
        collisions: 6000.0,
        ..Default::default()
    };
    assert!(!motion.wait_expired(Some(EEUnitGoalKind::kGoalBuildRepair), 1.0));
    assert!(motion.wait_expired(Some(EEUnitGoalKind::kGoalAttackUnit), 1.0));
    motion.collisions += 0.5;
    assert!(motion.wait_expired(Some(EEUnitGoalKind::kGoalBuildRepair), 1.0));
}

#[test]
fn a_priest_defers_goal_allocation_until_after_conversion() {
    use crate::units::goal_obj::GoalMutation;
    let mut world = crate::World::new();
    let class = crate::ids::ClassId::new(2);
    let mut priest = crate::world::UnitClass::new();
    priest.fields.category = EEUnitCategory::kUnitCategoryBuildingPriest;
    world.unit_classes_mut().insert(class, priest);
    let mut actor = Box::new(crate::world::Unit::new(true));
    actor.unit.unit_class = Some(class);
    let (id, unit) = world.units_mut().insert(actor, true);
    let mut candidate = Box::new(crate::world::Unit::new(true));
    candidate.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    let (_, target) = world.units_mut().insert(candidate, true);
    world.goals_mut().set_counter(17);
    assert!(matches!(NearbyTarget{unit,target}.prepare_in(&mut world),TargetDecision::Convert(other) if other==target));
    world.units_mut().get_mut(id).unwrap().unit.unit_class = None;
    let TargetDecision::Attack(goal) = (NearbyTarget { unit, target }).prepare_in(&mut world) else {
        panic!("attack goal")
    };
    let made = world.goals().get(goal).unwrap();
    assert_eq!((made.kind, made.id), (EEUnitGoalKind::kGoalAttackUnit, 18));
}

#[test]
fn notice_foreign_uses_the_current_owners_and_keeps_active_combat_state() {
    use crate::units::step::UnitStep;
    let mut world = crate::World::new();
    let mut add = |slot| {
        let pid = crate::ids::PlayerId::new(slot).unwrap();
        let mut player = Box::new(crate::world::Player::new());
        player.rts.player_id = crate::ids::PlayerId::new(slot).unwrap();
        world.set_player(pid, player);
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.rts.player = Some(pid);
        (pid, world.units_mut().insert(unit, true))
    };
    let (observer, (_, actor)) = add(1);
    let (other, (key, target)) = add(2);
    world.player_mut(observer).unwrap().saved.combat_state = 0;
    world.units_mut().get_mut(key).unwrap().rts.player = None;
    UnitStep::for_tick(&mut world, actor).finish_search(Some(target));
    assert_eq!(world.player(observer).unwrap().saved.combat_state, 0);
    world.units_mut().get_mut(key).unwrap().rts.player = Some(other);
    UnitStep::for_tick(&mut world, actor).finish_search(Some(target));
    assert_eq!(world.player(observer).unwrap().saved.combat_state, 1);
    world.player_mut(observer).unwrap().saved.combat_state = 2;
    UnitStep::for_tick(&mut world, actor).finish_search(Some(target));
    assert_eq!(world.player(observer).unwrap().saved.combat_state, 2);
}

use super::*;
use std::collections::BTreeMap;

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
    HasComputer,
    CpResponseRange,
    DefaultResponseRange,
    HasHuman,
    ValidTile,
    SpaceTile,
    Stray,
    HasBlocking,
    Random,
    ActiveGoal,
    Motion,
    ClearCollisionCount,
    Herd,
    AnimalFields,
    GroundPoint,
    CitizenQueueSize,
    PopBuildTarget,
    NewBuildRepair,
    StartAction,
    AttackGoal,
    AttackTarget,
    OnMap,
    Disabled,
    Protected,
    SamePlayer,
    Stance,
    ConvertAttack,
    SelectToRelease,
    EruptVolcano,
    HasSunk,
    EnemiesNear,
    PasserNear,
    TrafficQueueLength,
    ExitingId,
    FindPassenger,
    Clearance,
    SetExiting,
    WorldUnit,
    ComplexOf,
    RemovePlane,
}
#[derive(Default)]
struct Mock {
    behavior: ee_data::tables::EeDataUnitBehaviorFields,
    log: Vec<(Step, u64, i64, i64)>,
    answers: BTreeMap<(Step, u64), i64>,
    floats: BTreeMap<(Step, u64), f32>,
    location: [f32; 3],
    motion: Motion,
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

impl UaiHost for Mock {
    fn behavior(&mut self, unit: u64) -> ee_data::tables::EeDataUnitBehaviorFields {
        assert_eq!(unit, 7);
        self.log.push((Step::Behavior, 0, 0, 0));

        self.behavior
    }
    fn conversion(&mut self, priest: u64, target: u64) -> (bool, Option<bool>) {
        assert_eq!((priest, target), (7, 56));
        self.conversion
    }

    fn goal_kind(&mut self, goal: u64) -> u8 {
        self.log.push((Step::GoalKind, goal, 0, 0));
        self.answers.get(&(Step::GoalKind, goal)).copied().unwrap_or(0) as u8
    }
    fn goal_forced_move(&mut self, goal: u64) -> bool {
        self.log.push((Step::GoalForcedMove, goal, 0, 0));
        self.answers.get(&(Step::GoalForcedMove, goal)).copied().unwrap_or(0) != 0
    }
    fn goal_b1c(&mut self, goal: u64) -> bool {
        self.log.push((Step::GoalB1C, goal, 0, 0));
        self.answers.get(&(Step::GoalB1C, goal)).copied().unwrap_or(0) != 0
    }
    fn search_timer(&mut self, unit: u64) -> i32 {
        assert_eq!(unit, 7);
        self.log.push((Step::SearchTimer, 0, 0, 0));
        self.answers.get(&(Step::SearchTimer, 0)).copied().unwrap_or(0) as i32
    }
    fn contact_heading(&mut self, unit: u64) -> f32 {
        assert_eq!(unit, 7);
        self.log.push((Step::ContactHeading, 0, 0, 0));
        self.floats.get(&(Step::ContactHeading, 0)).copied().unwrap_or_default()
    }
    fn contact_location(&mut self, unit: u64) -> [f32; 3] {
        assert_eq!(unit, 7);
        self.log.push((Step::ContactLocation, 0, 0, 0));
        self.point
    }
    fn find_target_near(&mut self, unit: u64, x: i32, y: i32, radius: f32) -> u64 {
        assert_eq!(unit, 7);
        self.log.push((Step::FindTargetNear, 0, i64::from(x), i64::from(y)));
        self.radius = Some(radius);
        self.answers.get(&(Step::FindTargetNear, 0)).copied().unwrap_or(0) as u64
    }
    fn find_nearby_target(&mut self, unit: u64) -> u64 {
        assert_eq!(unit, 7);
        self.log.push((Step::FindNearbyTarget, 0, 0, 0));
        self.answers.get(&(Step::FindNearbyTarget, 0)).copied().unwrap_or(0) as u64
    }
    fn goal_state(&mut self, unit: u64) -> u64 {
        assert_eq!(unit, 7);
        self.log.push((Step::GoalState, 0, 0, 0));
        self.answers.get(&(Step::GoalState, 0)).copied().unwrap_or(0) as u64
    }
    fn obstacle_state(&mut self, unit: u64) -> ObstacleState {
        assert_eq!(unit, 7);
        self.log.push((Step::HasBlocking, 0, 0, 0));
        if self.answers.get(&(Step::HasBlocking, 0)).copied().unwrap_or(0) != 0 {
            return ObstacleState::Blocked;
        }
        self.log.push((Step::ActiveGoal, 0, 0, 0));
        ObstacleState::Waiting { goal: self.answers.get(&(Step::ActiveGoal, 0)).copied().unwrap_or(0) as u64 }
    }
    fn is_land_building(&mut self, target: u64) -> bool {
        self.log.push((Step::IsLandBuilding, target, 0, 0));
        self.answers.get(&(Step::IsLandBuilding, target)).copied().unwrap_or(0) != 0
    }
    fn attack_of(&mut self, target: u64) -> f32 {
        self.log.push((Step::AttackOf, target, 0, 0));
        self.floats.get(&(Step::AttackOf, target)).copied().unwrap_or_default()
    }
    fn category(&mut self, unit: u64) -> u32 {
        assert_eq!(unit, 7);
        self.log.push((Step::Category, 0, 0, 0));
        self.answers.get(&(Step::Category, 0)).copied().unwrap_or(0) as u32
    }
    fn as_complex(&mut self, target: u64) -> u64 {
        self.log.push((Step::AsComplex, target, 0, 0));
        self.answers.get(&(Step::AsComplex, target)).copied().unwrap_or(0) as u64
    }
    fn new_attack(&mut self, unit: u64, target: u64) -> u64 {
        assert_eq!(unit, 7);
        self.log.push((Step::NewAttack, target, 0, 0));
        self.answers.get(&(Step::NewAttack, target)).copied().unwrap_or(0) as u64
    }
    fn set_goal(&mut self, unit: u64, goal: u64, keep: bool) {
        assert_eq!(unit, 7);
        self.log.push((Step::SetGoal, goal, i64::from(keep), 0));
    }
    fn notice_foreign(&mut self, unit: u64, target: u64) {
        assert_eq!(unit, 7);
        self.log.push((Step::NoticeForeign, target, 0, 0));
    }
    fn restart_search(&mut self, unit: u64) {
        assert_eq!(unit, 7);
        self.log.push((Step::RestartSearch, 0, 0, 0));
    }
    fn find_drop(&mut self, unit: u64, point: &mut [f32; 3]) -> u64 {
        assert_eq!(unit, 7);
        self.log.push((Step::FindDrop, 0, 0, 0));
        self.point_input = Some(*point);
        *point = self.point;
        self.answers.get(&(Step::FindDrop, 0)).copied().unwrap_or(0) as u64
    }
    fn owner_state(&mut self, unit: u64) -> OwnerState {
        assert_eq!(unit, 7);
        self.log.push((Step::HasComputer, 0, 0, 0));
        self.log.push((Step::HasHuman, 0, 0, 0));
        let flags = Owner {
            computer: self.answers.get(&(Step::HasComputer, 0)).copied().unwrap_or(0) != 0,
            human: self.answers.get(&(Step::HasHuman, 0)).copied().unwrap_or(0) != 0,
        };
        OwnerState { flags, range: self.floats.get(&(Step::CpResponseRange, 0)).copied().unwrap_or_default() }
    }
    fn disabled(&mut self, target: u64) -> bool {
        self.log.push((Step::Disabled, target, 0, 0));
        self.answers.get(&(Step::Disabled, target)).copied().unwrap_or(0) != 0
    }
    fn protected(&mut self, target: u64) -> bool {
        self.log.push((Step::Protected, target, 0, 0));
        self.answers.get(&(Step::Protected, target)).copied().unwrap_or(0) != 0
    }
    fn same_player(&mut self, unit: u64, target: u64) -> bool {
        assert_eq!(unit, 7);
        self.log.push((Step::SamePlayer, target, 0, 0));
        self.answers.get(&(Step::SamePlayer, target)).copied().unwrap_or(0) != 0
    }
    fn friendly_stance(&mut self, unit: u64, target: u64) -> bool {
        assert_eq!(unit, 7);
        self.log.push((Step::Stance, target, 0, 0));
        self.answers.get(&(Step::Stance, target)).copied().unwrap_or(0) == 0
    }
    fn default_response_range(&mut self) -> f32 {
        self.log.push((Step::DefaultResponseRange, 0, 0, 0));
        self.floats.get(&(Step::DefaultResponseRange, 0)).copied().unwrap_or_default()
    }
    fn valid_tile(&mut self, x: u32, y: u32) -> bool {
        self.log.push((Step::ValidTile, 0, i64::from(x), i64::from(y)));
        self.answers.get(&(Step::ValidTile, 0)).copied().unwrap_or(0) != 0
    }
    fn in_space(&mut self, unit: u64) -> bool {
        let [x, y, _] = self.uai_location(unit);
        let (x, y) = (floor_unsigned(x), floor_unsigned(y));
        self.log.push((Step::SpaceTile, 0, i64::from(x), i64::from(y)));
        self.answers.get(&(Step::SpaceTile, 0)).copied().unwrap_or(0) != 0
    }
    fn stray(&mut self, unit: u64) -> bool {
        assert_eq!(unit, 7);
        self.log.push((Step::Stray, 0, 0, 0));
        self.answers.get(&(Step::Stray, 0)).copied().unwrap_or(0) != 0
    }
    fn random(&mut self, low: f32, high: f32) -> f32 {
        self.log.push((Step::Random, 0, 0, 0));
        assert_eq!((low, high), (0.75, 1.25));
        self.floats.get(&(Step::Random, 0)).copied().unwrap_or_default()
    }
    fn motion(&mut self, unit: u64) -> Motion {
        assert_eq!(unit, 7);
        self.log.push((Step::Motion, 0, 0, 0));
        self.motion
    }
    fn clear_collision_count(&mut self, unit: u64) {
        assert_eq!(unit, 7);
        self.log.push((Step::ClearCollisionCount, 0, 0, 0));
    }
    fn herd(&mut self, unit: u64) -> u64 {
        assert_eq!(unit, 7);
        self.log.push((Step::Herd, 0, 0, 0));
        self.answers.get(&(Step::Herd, 0)).copied().unwrap_or(0) as u64
    }
    fn animal_fields(&mut self, herd: u64) -> ee_data::tables::EeDataAnimalFields {
        self.log.push((Step::AnimalFields, herd, 0, 0));
        ee_data::tables::EeDataAnimalFields {
            mHasGroupFlee: self.answers.get(&(Step::AnimalFields, herd)).copied().unwrap_or_default() != 0,
            ..Default::default()
        }
    }
    fn ground_point(&mut self, point: [f32; 3]) -> f32 {
        self.log.push((Step::GroundPoint, 0, 0, 0));
        self.point_input = Some(point);
        self.floats.get(&(Step::GroundPoint, 0)).copied().unwrap_or_default()
    }
    fn has_queued_build(&mut self, unit: u64) -> bool {
        assert_eq!(unit, 7);
        self.log.push((Step::CitizenQueueSize, 0, 0, 0));
        self.answers.get(&(Step::CitizenQueueSize, 0)).copied().unwrap_or(0) > 0
    }
    fn pop_build_target(&mut self, unit: u64) -> u64 {
        assert_eq!(unit, 7);
        self.log.push((Step::PopBuildTarget, 0, 0, 0));
        self.answers.get(&(Step::PopBuildTarget, 0)).copied().unwrap_or(0) as u64
    }
    fn new_build_repair(&mut self, unit: u64, site: u64) -> u64 {
        assert_eq!(unit, 7);
        self.log.push((Step::NewBuildRepair, site, 0, 0));
        self.answers.get(&(Step::NewBuildRepair, site)).copied().unwrap_or(0) as u64
    }
    fn start_action(&mut self, unit: u64, action: i32) {
        assert_eq!(unit, 7);
        self.log.push((Step::StartAction, 0, i64::from(action), 0));
    }
    fn attack_goal(&mut self, unit: u64) -> u64 {
        assert_eq!(unit, 7);
        self.log.push((Step::AttackGoal, 0, 0, 0));
        self.answers.get(&(Step::AttackGoal, 0)).copied().unwrap_or(0) as u64
    }
    fn attack_target(&mut self, goal: u64) -> u64 {
        self.log.push((Step::AttackTarget, goal, 0, 0));
        self.answers.get(&(Step::AttackTarget, goal)).copied().unwrap_or(0) as u64
    }
    fn on_map(&mut self, target: u64) -> bool {
        self.log.push((Step::OnMap, target, 0, 0));
        self.answers.get(&(Step::OnMap, target)).copied().unwrap_or(0) != 0
    }
    fn convert_attack(&mut self, goal: u64) -> bool {
        self.log.push((Step::ConvertAttack, goal, 0, 0));
        self.answers.get(&(Step::ConvertAttack, goal)).copied().unwrap_or(0) != 0
    }
    fn select_to_release(&mut self, unit: u64, class: u64) -> bool {
        assert_eq!(unit, 7);
        self.log.push((Step::SelectToRelease, class, 0, 0));
        self.answers.get(&(Step::SelectToRelease, class)).copied().unwrap_or(0) != 0
    }
    fn erupt_volcano(&mut self, unit: u64, class: u64) -> bool {
        assert_eq!(unit, 7);
        self.log.push((Step::EruptVolcano, class, 0, 0));
        self.answers.get(&(Step::EruptVolcano, class)).copied().unwrap_or(0) != 0
    }
    fn has_sunk(&mut self, unit: u64, class: u64) -> bool {
        assert_eq!(unit, 7);
        self.log.push((Step::HasSunk, class, 0, 0));
        self.answers.get(&(Step::HasSunk, class)).copied().unwrap_or(0) != 0
    }
    fn enemies_near(&mut self, unit: u64, class: u64) -> bool {
        assert_eq!(unit, 7);
        self.log.push((Step::EnemiesNear, class, 0, 0));
        self.answers.get(&(Step::EnemiesNear, class)).copied().unwrap_or(0) != 0
    }
    fn passer_near(&mut self, unit: u64, class: u64) -> bool {
        assert_eq!(unit, 7);
        self.log.push((Step::PasserNear, class, 0, 0));
        self.answers.get(&(Step::PasserNear, class)).copied().unwrap_or(0) != 0
    }
    fn traffic_queue_length(&mut self, unit: u64) -> u32 {
        assert_eq!(unit, 7);
        self.log.push((Step::TrafficQueueLength, 0, 0, 0));
        self.answers.get(&(Step::TrafficQueueLength, 0)).copied().unwrap_or(0) as u32
    }
    fn exiting_id(&mut self, unit: u64) -> Option<u32> {
        assert_eq!(unit, 7);
        self.log.push((Step::ExitingId, 0, 0, 0));
        let id = self.answers.get(&(Step::ExitingId, 0)).copied().unwrap_or(0) as i32;
        (id != -1).then_some(id as u32)
    }
    fn find_passenger(&mut self, unit: u64, id: u32) -> u64 {
        assert_eq!(unit, 7);
        self.log.push((Step::FindPassenger, 0, i64::from(id), 0));
        self.answers.get(&(Step::FindPassenger, 0)).copied().unwrap_or(0) as u64
    }
    fn clearance(&mut self, cargo: u64) -> bool {
        self.log.push((Step::Clearance, cargo, 0, 0));
        self.answers.get(&(Step::Clearance, cargo)).copied().unwrap_or(0) != 0
    }
    fn clear_exiting(&mut self, unit: u64) {
        assert_eq!(unit, 7);
        self.log.push((Step::SetExiting, 0, -1, 0));
    }
    fn world_unit(&mut self, id: u32) -> u64 {
        self.log.push((Step::WorldUnit, 0, i64::from(id), 0));
        self.answers.get(&(Step::WorldUnit, 0)).copied().unwrap_or(0) as u64
    }
    fn complex_of(&mut self, target: u64) -> u64 {
        self.log.push((Step::ComplexOf, target, 0, 0));
        self.answers.get(&(Step::ComplexOf, target)).copied().unwrap_or(0) as u64
    }
    fn remove_plane(&mut self, unit: u64, plane: u64) {
        assert_eq!(unit, 7);
        self.log.push((Step::RemovePlane, plane, 0, 0));
    }
    fn uai_location(&mut self, _unit: u64) -> [f32; 3] {
        self.location
    }
}

#[test]
fn empty_queue_does_not_set_a_goal() {
    let mut h = Mock::default();
    assert!(!start_next_build(&mut h, 7));
    assert_eq!(h.ops(), vec![Step::PopBuildTarget]);
}

#[test]
fn attack_nearby_waits_for_the_search_timer() {
    let mut h = Mock::default().answer(Step::SearchTimer, 0, 5);
    assert!(!attack_nearby(&mut h, 7, 0));
    assert_eq!(h.ops(), vec![Step::SearchTimer]);
}

#[test]
fn attack_nearby_near_the_initial_contact_keeps_a_move_goal() {
    let mut h = Mock::default()
        .answer(Step::GoalKind, 40, 1)
        .answer(Step::SearchTimer, 0, 9)
        .float(Step::ContactHeading, 0, 0.5)
        .answer(Step::FindTargetNear, 0, 55)
        .answer(Step::IsLandBuilding, 55, 0)
        .answer(Step::NewAttack, 55, 66);
    h.behavior.mReturnsToInitialContactLocation = true;
    h.point = [3.7, -0.5, 0.0];
    assert!(attack_nearby(&mut h, 7, 40));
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
    let mut h = Mock::default()
        .float(Step::ContactHeading, 0, NO_HEADING)
        .answer(Step::FindNearbyTarget, 0, 55)
        .answer(Step::GoalState, 0, 30)
        .answer(Step::GoalKind, 30, 2)
        .answer(Step::IsLandBuilding, 55, 1)
        .float(Step::AttackOf, 55, 2.0)
        .answer(Step::Category, 0, i64::from(CATEGORY_BUILDING_PRIEST))
        .answer(Step::AsComplex, 55, 56);
    h.conversion = (true, Some(true));
    assert!(!attack_nearby(&mut h, 7, 0));
    assert!(h.asked(Step::NewAttack).is_none());
    assert_eq!(*h.ops().last().unwrap(), Step::RestartSearch);
    h.conversion = (false, None);
    assert!(!attack_nearby(&mut h, 7, 0));

    // A shielded result must not veto the next target when cyber units skip
    // the shield check and the conversion succeeds without writing that flag.
    h.conversion = (false, Some(true));
    assert!(!attack_nearby(&mut h, 7, 0));
    h.conversion = (true, None);
    assert!(attack_nearby(&mut h, 7, 0));
    assert!(h.asked(Step::NewAttack).is_some());
}

#[test]
fn an_attack_on_a_defenceless_building_is_kept() {
    let mut h = Mock::default()
        .float(Step::ContactHeading, 0, NO_HEADING)
        .answer(Step::FindNearbyTarget, 0, 55)
        .answer(Step::GoalState, 0, 30)
        .answer(Step::GoalKind, 30, 2)
        .answer(Step::IsLandBuilding, 55, 1)
        .float(Step::AttackOf, 55, 0.0);
    assert!(!attack_nearby(&mut h, 7, 0));
    assert!(h.asked(Step::Category).is_none());
}

#[test]
fn the_obstacle_wait_rounds_as_the_original() {
    // 1.0 * 4000 = 4000; melee attacking: 2000; count 2000.5 > 2000
    let mut h = Mock {
        motion: Motion { melee: true, velocity: 1.0, collisions: 2000.5, ..Default::default() },
        ..Default::default()
    }
    .answer(Step::ActiveGoal, 0, 30)
    .float(Step::Random, 0, 1.0)
    .answer(Step::GoalKind, 30, 2);
    assert!(obstacle(&mut h, 7));

    assert_eq!(*h.ops().last().unwrap(), Step::ClearCollisionCount);
    let mut h = Mock { motion: Motion { collisions: 4000.0, ..Default::default() }, ..Default::default() }.float(
        Step::Random,
        0,
        1.0,
    );
    assert!(!obstacle(&mut h, 7));
    let at = h.ops().iter().position(|o| *o == Step::Random).unwrap();
    assert_eq!(h.log[at + 1].0, Step::Motion);
    let mut h = Mock::default().answer(Step::HasBlocking, 0, 1);
    assert!(obstacle(&mut h, 7));
    assert_eq!(h.ops(), vec![Step::HasBlocking]);
}

#[test]
fn owner_range_resolves_the_attached_computer_and_missing_brain() {
    use crate::units::player_objects::ComputerPlayerHandle;
    let mut world = crate::World::new();
    let id = crate::ids::PlayerId::new(3).unwrap();
    let mut item = Box::new(crate::world::Unit::new(true));
    item.rts.mPlayer = Some(id);
    let (_, unit) = world.units_mut().insert(item, true);
    assert_eq!(OwnerState::read(&world, unit).flags, Owner::default());
    let mut cp = Box::new(crate::world::Player::new_computer());
    cp.rts.mPlayerID = 3;
    cp.objects.mComputerPlayer = ComputerPlayerHandle::from_raw(1);
    cp.computer_mut().unwrap().fields.mMaxAttackResponseRange = 27.5;
    world.set_player(id, cp);
    let state = OwnerState::read(&world, unit);
    assert!(state.flags.computer && !state.flags.human);
    assert_eq!(state.range, 27.5);
    let mut pending = Box::new(crate::world::Player::new());
    pending.rts.mPlayerID = 3;
    pending.objects.mComputerPlayer = ComputerPlayerHandle::from_raw(1);
    world.set_player(id, pending);
    let state = OwnerState::read(&world, unit);
    assert!(state.flags.computer);
    assert_eq!(state.range, 0.);
}

#[test]
fn owner_herd_and_ranges() {
    let mut h = Mock::default().answer(Step::HasHuman, 0, 1);
    assert_eq!(owner(&mut h, 7), Owner { computer: false, human: true });
    let mut h = Mock::default().float(Step::DefaultResponseRange, 0, 12.0);
    assert_eq!(response_range(&mut h, 7), 12.0);
    let mut h = Mock::default().answer(Step::HasComputer, 0, 1).float(Step::DefaultResponseRange, 0, 12.0);
    assert_eq!(response_range(&mut h, 7), 0.);
    assert!(h.asked(Step::DefaultResponseRange).is_none());
    let mut h = Mock::default().answer(Step::Herd, 0, 9).answer(Step::AnimalFields, 9, 1);
    let herd = herd_behavior(&mut h, 7).unwrap();
    assert!(herd.mHasGroupFlee && !herd.mHasGroupAttack && !herd.mHasParentalVengeance);
    let mut h = Mock::default().answer(Step::EnemiesNear, 4, 1);
    assert!(member(&mut h, 7, 4, Member::EnemiesNear));
}

#[test]
fn off_map_tests_floor_the_location() {
    let mut h = Mock { location: [2.6, 5.2, 0.0], ..Default::default() };
    assert!(map_test(&mut h, 7, MapCheck::OffMap));
    let t = *h.asked(Step::ValidTile).unwrap();
    assert_eq!((t.2, t.3), (2, 5));
    let mut h = Mock::default().answer(Step::Stray, 0, 1);
    assert!(map_test(&mut h, 7, MapCheck::Stray));
}

#[test]
fn drop_location_starts_clear_but_ground_height_uses_the_input_position() {
    let mut h = Mock { point: [1.0, 2.0, 3.0], ..Default::default() }.answer(Step::FindDrop, 0, 44).float(
        Step::GroundPoint,
        0,
        -1.5,
    );
    let (target, point) = drop_location(&mut h, 7);
    assert_eq!(h.point_input, Some([0.0; 3]));
    assert_eq!((target, point), (44, [1.0, 2.0, 3.0]));
    assert_eq!(h.ground_point(point), -1.5);
    assert_eq!(h.point_input, Some(point));
    assert_eq!(h.ops(), vec![Step::FindDrop, Step::GroundPoint]);
}

#[test]
fn the_build_queue_starts_the_next_site() {
    let mut h = Mock::default().answer(Step::PopBuildTarget, 0, 31).answer(Step::NewBuildRepair, 31, 32);
    assert!(start_next_build(&mut h, 7));
    let set = *h.asked(Step::SetGoal).unwrap();
    assert_eq!((set.1, set.2), (32, 0));
    assert_eq!(h.asked(Step::StartAction).unwrap().2, 8017);
    let mut h = Mock::default().answer(Step::CitizenQueueSize, 0, 3);
    assert!(h.has_queued_build(7));
}

#[test]
fn the_attack_goal_flags() {
    let mut h = Mock::default()
        .answer(Step::AttackGoal, 0, 20)
        .answer(Step::AttackTarget, 20, 21)
        .answer(Step::OnMap, 21, 1)
        .answer(Step::Disabled, 21, 1)
        .answer(Step::Stance, 21, 1)
        .answer(Step::ConvertAttack, 20, 1);
    assert_eq!(attack_goal_info(&mut h, 7), Some(AttackGoal { valid: false, conversion: true, friendly: false }));
    let mut h = Mock::default();
    assert_eq!(attack_goal_info(&mut h, 7), None);
    let mut h = Mock::default().answer(Step::AttackGoal, 0, 20);
    assert_eq!(attack_goal_info(&mut h, 7), Some(AttackGoal::default()));
}

#[test]
fn a_launch_drops_a_vanished_exiting_unit() {
    let mut h = Mock::default().answer(Step::ExitingId, 0, 12).answer(Step::WorldUnit, 0, 13);
    h.answers.insert((Step::ComplexOf, 13), 14);
    assert!(!launch(&mut h, 7, true));
    assert_eq!(h.asked(Step::SetExiting).unwrap().2, -1);
    assert_eq!(h.asked(Step::RemovePlane).unwrap().1, 14);
    let mut h = Mock::default().answer(Step::ExitingId, 0, -1).answer(Step::TrafficQueueLength, 0, 2);
    assert!(launch(&mut h, 7, false));
}

#[test]
fn launch_preserves_high_passenger_ids_and_short_circuits_empty_traffic() {
    let mut h = Mock::default().answer(Step::ExitingId, 0, -2).answer(Step::FindPassenger, 0, 42).answer(
        Step::Clearance,
        42,
        1,
    );
    assert!(launch(&mut h, 7, true));
    assert_eq!(h.asked(Step::FindPassenger).unwrap().2, i64::from(u32::MAX - 1));
    assert_eq!(h.ops(), [Step::ExitingId, Step::FindPassenger, Step::Clearance]);
    let mut h = Mock::default();
    assert!(launch(&mut h, 7, false));
    assert_eq!(h.ops(), [Step::TrafficQueueLength]);
}

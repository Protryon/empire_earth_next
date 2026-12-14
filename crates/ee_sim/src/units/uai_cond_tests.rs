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
    HerdGroupAttack,
    HerdParental,
    HerdGroupFlee,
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

    fn goal_kind(&mut self, goal: u64) -> i64 {
        self.log.push((Step::GoalKind, goal, 0, 0));
        self.answers.get(&(Step::GoalKind, goal)).copied().unwrap_or(0)
    }
    fn goal_forced_move(&mut self, goal: u64) -> bool {
        self.log.push((Step::GoalForcedMove, goal, 0, 0));
        self.answers.get(&(Step::GoalForcedMove, goal)).copied().unwrap_or(0) != 0
    }
    fn goal_b1c(&mut self, goal: u64) -> bool {
        self.log.push((Step::GoalB1C, goal, 0, 0));
        self.answers.get(&(Step::GoalB1C, goal)).copied().unwrap_or(0) != 0
    }
    fn search_timer(&mut self, unit: u64) -> i64 {
        assert_eq!(unit, 7);
        self.log.push((Step::SearchTimer, 0, 0, 0));
        self.answers.get(&(Step::SearchTimer, 0)).copied().unwrap_or(0)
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
    fn find_target_near(&mut self, unit: u64, x: i64, y: i64, radius: f32) -> u64 {
        assert_eq!(unit, 7);
        self.log.push((Step::FindTargetNear, 0, x, y));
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
    fn is_land_building(&mut self, target: u64) -> i64 {
        self.log.push((Step::IsLandBuilding, target, 0, 0));
        self.answers.get(&(Step::IsLandBuilding, target)).copied().unwrap_or(0)
    }
    fn attack_of(&mut self, target: u64) -> f32 {
        self.log.push((Step::AttackOf, target, 0, 0));
        self.floats.get(&(Step::AttackOf, target)).copied().unwrap_or_default()
    }
    fn category(&mut self, unit: u64) -> i64 {
        assert_eq!(unit, 7);
        self.log.push((Step::Category, 0, 0, 0));
        self.answers.get(&(Step::Category, 0)).copied().unwrap_or(0)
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
    fn find_drop(&mut self, unit: u64, point: &mut [f32; 3]) -> i64 {
        assert_eq!(unit, 7);
        self.log.push((Step::FindDrop, 0, 0, 0));
        self.point_input = Some(*point);
        *point = self.point;
        self.answers.get(&(Step::FindDrop, 0)).copied().unwrap_or(0)
    }
    fn has_computer(&mut self, unit: u64) -> bool {
        assert_eq!(unit, 7);
        self.log.push((Step::HasComputer, 0, 0, 0));
        self.answers.get(&(Step::HasComputer, 0)).copied().unwrap_or(0) != 0
    }
    fn has_human(&mut self, unit: u64) -> bool {
        assert_eq!(unit, 7);
        self.log.push((Step::HasHuman, 0, 0, 0));
        self.answers.get(&(Step::HasHuman, 0)).copied().unwrap_or(0) != 0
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
    fn stance(&mut self, unit: u64, target: u64) -> i64 {
        assert_eq!(unit, 7);
        self.log.push((Step::Stance, target, 0, 0));
        self.answers.get(&(Step::Stance, target)).copied().unwrap_or(0)
    }
    fn cp_response_range(&mut self, unit: u64) -> Option<f32> {
        assert_eq!(unit, 7);
        self.log.push((Step::CpResponseRange, 0, 0, 0));
        self.floats.get(&(Step::CpResponseRange, 0)).copied()
    }
    fn default_response_range(&mut self) -> f32 {
        self.log.push((Step::DefaultResponseRange, 0, 0, 0));
        self.floats.get(&(Step::DefaultResponseRange, 0)).copied().unwrap_or_default()
    }
    fn valid_tile(&mut self, x: i64, y: i64) -> bool {
        self.log.push((Step::ValidTile, 0, x, y));
        self.answers.get(&(Step::ValidTile, 0)).copied().unwrap_or(0) != 0
    }
    fn space_tile(&mut self, x: i64, y: i64) -> i64 {
        self.log.push((Step::SpaceTile, 0, x, y));
        self.answers.get(&(Step::SpaceTile, 0)).copied().unwrap_or(0)
    }
    fn stray(&mut self, unit: u64) -> i64 {
        assert_eq!(unit, 7);
        self.log.push((Step::Stray, 0, 0, 0));
        self.answers.get(&(Step::Stray, 0)).copied().unwrap_or(0)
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
    fn herd_group_attack(&mut self, herd: u64) -> bool {
        self.log.push((Step::HerdGroupAttack, herd, 0, 0));
        self.answers.get(&(Step::HerdGroupAttack, herd)).copied().unwrap_or(0) != 0
    }
    fn herd_parental(&mut self, herd: u64) -> bool {
        self.log.push((Step::HerdParental, herd, 0, 0));
        self.answers.get(&(Step::HerdParental, herd)).copied().unwrap_or(0) != 0
    }
    fn herd_group_flee(&mut self, herd: u64) -> bool {
        self.log.push((Step::HerdGroupFlee, herd, 0, 0));
        self.answers.get(&(Step::HerdGroupFlee, herd)).copied().unwrap_or(0) != 0
    }
    fn ground_point(&mut self, point: [f32; 3]) -> f32 {
        self.log.push((Step::GroundPoint, 0, 0, 0));
        self.point_input = Some(point);
        self.floats.get(&(Step::GroundPoint, 0)).copied().unwrap_or_default()
    }
    fn citizen_queue_size(&mut self, unit: u64) -> i64 {
        assert_eq!(unit, 7);
        self.log.push((Step::CitizenQueueSize, 0, 0, 0));
        self.answers.get(&(Step::CitizenQueueSize, 0)).copied().unwrap_or(0)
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
    fn start_action(&mut self, unit: u64, action: i64) {
        assert_eq!(unit, 7);
        self.log.push((Step::StartAction, 0, action, 0));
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
    fn select_to_release(&mut self, unit: u64, class: u64) -> i64 {
        assert_eq!(unit, 7);
        self.log.push((Step::SelectToRelease, class, 0, 0));
        self.answers.get(&(Step::SelectToRelease, class)).copied().unwrap_or(0)
    }
    fn erupt_volcano(&mut self, unit: u64, class: u64) -> i64 {
        assert_eq!(unit, 7);
        self.log.push((Step::EruptVolcano, class, 0, 0));
        self.answers.get(&(Step::EruptVolcano, class)).copied().unwrap_or(0)
    }
    fn has_sunk(&mut self, unit: u64, class: u64) -> i64 {
        assert_eq!(unit, 7);
        self.log.push((Step::HasSunk, class, 0, 0));
        self.answers.get(&(Step::HasSunk, class)).copied().unwrap_or(0)
    }
    fn enemies_near(&mut self, unit: u64, class: u64) -> i64 {
        assert_eq!(unit, 7);
        self.log.push((Step::EnemiesNear, class, 0, 0));
        self.answers.get(&(Step::EnemiesNear, class)).copied().unwrap_or(0)
    }
    fn passer_near(&mut self, unit: u64, class: u64) -> i64 {
        assert_eq!(unit, 7);
        self.log.push((Step::PasserNear, class, 0, 0));
        self.answers.get(&(Step::PasserNear, class)).copied().unwrap_or(0)
    }
    fn traffic_queue_length(&mut self, unit: u64) -> i64 {
        assert_eq!(unit, 7);
        self.log.push((Step::TrafficQueueLength, 0, 0, 0));
        self.answers.get(&(Step::TrafficQueueLength, 0)).copied().unwrap_or(0)
    }
    fn exiting_id(&mut self, unit: u64) -> i64 {
        assert_eq!(unit, 7);
        self.log.push((Step::ExitingId, 0, 0, 0));
        self.answers.get(&(Step::ExitingId, 0)).copied().unwrap_or(0)
    }
    fn find_passenger(&mut self, unit: u64, id: i64) -> u64 {
        assert_eq!(unit, 7);
        self.log.push((Step::FindPassenger, 0, id, 0));
        self.answers.get(&(Step::FindPassenger, 0)).copied().unwrap_or(0) as u64
    }
    fn clearance(&mut self, cargo: u64) -> i64 {
        self.log.push((Step::Clearance, cargo, 0, 0));
        self.answers.get(&(Step::Clearance, cargo)).copied().unwrap_or(0)
    }
    fn set_exiting(&mut self, unit: u64, id: i64) {
        assert_eq!(unit, 7);
        self.log.push((Step::SetExiting, 0, id, 0));
    }
    fn world_unit(&mut self, id: i64) -> u64 {
        self.log.push((Step::WorldUnit, 0, id, 0));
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

fn run(h: &mut Mock, op: i32, b: u64, c: i64) -> (Option<i64>, EeUnitsCondIo) {
    let mut io = EeUnitsCondIo::default();
    let v = compound(h, op, 7, b, c, &mut io);
    (v, io)
}

#[test]
fn other_operations_are_not_answered() {
    let mut h = Mock::default();
    assert_eq!(run(&mut h, EE_UNITS_COND_MOVE_FREELY, 0, 0).0, None);
    assert!(h.log.is_empty());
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
        .answer(Step::Category, 0, CATEGORY_BUILDING_PRIEST)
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
    let (answer, io) = run(&mut h, EE_UNITS_COND_OBSTACLE, 0, 0);
    assert_eq!(answer, Some(1));
    assert_eq!(io.f, 2000.5);
    assert_eq!(io.p, [0.75, 1.25, 0.0]);
    assert_eq!(*h.ops().last().unwrap(), Step::ClearCollisionCount);
    let mut h = Mock { motion: Motion { collisions: 4000.0, ..Default::default() }, ..Default::default() }.float(
        Step::Random,
        0,
        1.0,
    );
    assert_eq!(run(&mut h, EE_UNITS_COND_OBSTACLE, 0, 0).0, Some(0));
    let at = h.ops().iter().position(|o| *o == Step::Random).unwrap();
    assert_eq!(h.log[at + 1].0, Step::Motion);
    let mut h = Mock::default().answer(Step::HasBlocking, 0, 1);
    assert_eq!(run(&mut h, EE_UNITS_COND_OBSTACLE, 0, 0).0, Some(1));
    assert_eq!(h.ops(), vec![Step::HasBlocking]);
}

#[test]
fn flags_and_ranges() {
    let mut h = Mock::default();
    for mask in 0..16 {
        h.behavior.mCanTargetEnemies = mask & 1 != 0;
        h.behavior.mCanFlee = mask & 2 != 0;
        h.behavior.mCanPursuePastInitialContactLOS = mask & 4 != 0;
        h.behavior.mReturnsToInitialContactLocation = mask & 8 != 0;
        assert_eq!(run(&mut h, EE_UNITS_COND_BEHAVIOR, 0, 0).0, Some(mask));
        assert_eq!(h.ops(), vec![Step::Behavior]);
        h.log.clear();
    }
    let mut h = Mock::default().answer(Step::HasHuman, 0, 1);
    assert_eq!(run(&mut h, EE_UNITS_COND_OWNER, 0, 0).0, Some(2));
    let mut h = Mock::default().float(Step::DefaultResponseRange, 0, 12.0);
    let (v, io) = run(&mut h, EE_UNITS_COND_RESPONSE_RANGE, 0, 0);
    assert_eq!((v, io.f), (Some(0), 12.0));
    let mut h = Mock::default().answer(Step::Herd, 0, 9).answer(Step::HerdGroupFlee, 9, 1);
    assert_eq!(run(&mut h, EE_UNITS_COND_HERD, 0, 0).0, Some(9));
    let mut h = Mock::default().answer(Step::EnemiesNear, 4, 1);
    assert_eq!(run(&mut h, EE_UNITS_COND_MEMBER, 4, 3).0, Some(1));
}

#[test]
fn off_map_tests_floor_the_location() {
    let mut h = Mock { location: [2.6, 5.2, 0.0], ..Default::default() };
    assert_eq!(run(&mut h, EE_UNITS_COND_OFF_MAP, 0, 0).0, Some(1));
    let t = *h.asked(Step::ValidTile).unwrap();
    assert_eq!((t.2, t.3), (2, 5));
    let mut h = Mock::default().answer(Step::Stray, 0, 1);
    assert_eq!(run(&mut h, EE_UNITS_COND_OFF_MAP, 0, 2).0, Some(1));
}

#[test]
fn drop_location_starts_clear_but_ground_height_uses_the_input_position() {
    let mut h = Mock { point: [1.0, 2.0, 3.0], ..Default::default() }.answer(Step::FindDrop, 0, 44).float(
        Step::GroundPoint,
        0,
        -1.5,
    );
    let mut io = EeUnitsCondIo { p: [99.0; 3], f: 2.0 };
    let target = compound(&mut h, EE_UNITS_COND_DROP_LOCATION, 7, 0, 0, &mut io);
    assert_eq!(h.point_input, Some([0.0; 3]));
    assert_eq!((target, io.p), (Some(44), [1.0, 2.0, 3.0]));
    assert_eq!(compound(&mut h, EE_UNITS_COND_GROUND_Z, 7, 0, 0, &mut io), Some(0));
    assert_eq!(h.point_input, Some([1.0, 2.0, 3.0]));
    assert_eq!(io.p, [1.0, 2.0, 3.0]);
    assert_eq!(io.f, -1.5);
    assert_eq!(h.ops(), vec![Step::FindDrop, Step::GroundPoint]);
}

#[test]
fn the_build_queue_starts_the_next_site() {
    let mut h = Mock::default().answer(Step::PopBuildTarget, 0, 31).answer(Step::NewBuildRepair, 31, 32);
    assert_eq!(run(&mut h, EE_UNITS_COND_BUILD_QUEUE, 0, 1).0, Some(1));
    let set = *h.asked(Step::SetGoal).unwrap();
    assert_eq!((set.1, set.2), (32, 0));
    assert_eq!(h.asked(Step::StartAction).unwrap().2, 8017);
    let mut h = Mock::default().answer(Step::CitizenQueueSize, 0, 3);
    assert_eq!(run(&mut h, EE_UNITS_COND_BUILD_QUEUE, 0, 0).0, Some(3));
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
    assert_eq!(run(&mut h, EE_UNITS_COND_ATTACK_GOAL, 0, 0).0, Some(5));
    let mut h = Mock::default();
    assert_eq!(run(&mut h, EE_UNITS_COND_ATTACK_GOAL, 0, 0).0, Some(0));
}

#[test]
fn a_launch_drops_a_vanished_exiting_unit() {
    let mut h = Mock::default().answer(Step::ExitingId, 0, 12).answer(Step::WorldUnit, 0, 13);
    h.answers.insert((Step::ComplexOf, 13), 14);
    assert_eq!(run(&mut h, EE_UNITS_COND_LAUNCH, 0, 1).0, Some(0));
    assert_eq!(h.asked(Step::SetExiting).unwrap().2, -1);
    assert_eq!(h.asked(Step::RemovePlane).unwrap().1, 14);
    let mut h = Mock::default().answer(Step::ExitingId, 0, -1).answer(Step::TrafficQueueLength, 0, 2);
    assert_eq!(run(&mut h, EE_UNITS_COND_LAUNCH, 0, 0).0, Some(1));
}

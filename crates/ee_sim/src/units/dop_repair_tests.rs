use super::*;

const OLD: Version = Version { major: 0, minor: 0xd0 };
const NEW: Version = Version { major: 1, minor: 0 };

#[test]
fn classless_units_forget_links_orders_and_pending_cargo_but_keep_held_slots() {
    let mut w = crate::World::new();
    let (id, _) = w.units_mut().insert(Box::new(Unit::new(true)), false);
    let mut u = Unit::new(true);
    u.complex.mOwner = Some(id);
    u.complex.mMine = Some(id);
    u.complex.mHeldUnits = vec![Some(id), None, Some(id)];
    u.complex.mCurrentResearch = 11;
    u.complex.mBuildQueue.push(EeUnitsProductionEntry::default());
    u.pending_load_refs_mut().cargo.push(77);
    assert!(carries(&u, id, 77));
    assert!(!carries(&u, id, 88));
    UnitEdit::RestoreCargo(vec![Some(id)]).apply(&mut u);
    assert!(carries(&u, id, 88));
    UnitEdit::EraseHeld(1).apply(&mut u);
    assert_eq!(u.complex.mHeldUnits, [Some(id), Some(id)]);
    UnitEdit::ClearClassless.apply(&mut u);
    assert_eq!(u.complex.mHeldUnits, [None, None]);
    assert_eq!(u.complex.mCurrentResearch, TECH_NONE);
    assert!(u.complex.mOwner.is_none() && u.complex.mMine.is_none());
    assert!(u.complex.mBuildQueue.is_empty());
    assert!(!carries(&u, id, 77));
}

#[test]
fn turret_storage_follows_the_model_preserving_only_serialized_angles() {
    let mut u = Unit::new(true);
    u.complex.mNumTurretAngles = 1;
    u.complex.mTurretAngles = vec![1., 2.];
    UnitEdit::ResizeTurrets(3).apply(&mut u);
    assert_eq!(u.complex.mTurretAngles, [1., 0., 0.]);
    assert_eq!(u.complex.mNumTurretAngles, 1);
    u.complex.mNumTurretAngles = 3;
    UnitEdit::ResizeTurrets(1).apply(&mut u);
    assert_eq!(u.complex.mTurretAngles, [1.]);
}

#[test]
fn old_saves_drop_harass_and_prefer_class_behavior_to_default() {
    let id = BehaviorId::from_index;
    for index in [3, 4] {
        assert_eq!(behavior(OLD, index, None, None, id), id(5));
        assert_eq!(behavior(OLD, index, None, id(1), id), id(1));
        assert_eq!(behavior(NEW, index, None, id(1), id), id(index as usize));
    }
    assert_eq!(behavior(NEW, 99, id(7), id(1), id), id(7));
    assert_eq!(behavior(NEW, 99, id(8), id(1), id), id(1));
}

#[test]
fn repair_restores_live_built_wonders_and_starts_timers_only_for_old_saves() {
    let wonder = Some(NODE_KIND_WONDER);
    assert_eq!(wonder_timer(OLD, wonder, 1, true), Some(false));
    assert_eq!(wonder_timer(Version { major: 0, minor: 0xe2 }, wonder, 1, true), Some(true));
    assert_eq!(wonder_timer(NEW, wonder, 1, true), Some(true));
    assert_eq!(wonder_timer(NEW, wonder, 0, true), None);
    assert_eq!(wonder_timer(NEW, wonder, 1, false), None);
    assert_eq!(wonder_timer(NEW, None, 1, true), None);
}

#[test]
fn queue_keeps_flags_and_duplicates_across_nested_repairs() {
    let entry = |tech, flag| EeUnitsProductionEntry { mTechnology: tech, mFlag: flag };
    let queue = vec![entry(1, -1), entry(3, 3), entry(200000, 5), entry(-1, 6), entry(2, 7), entry(1, 9)];
    let mut checked = Vec::new();
    let queue = repair_build_queue(queue, |id| {
        checked.push(id);
        if id == 2 {
            let nested = repair_build_queue(vec![entry(2, 42), entry(1, 13)], |inner| inner == 2);
            assert_eq!(nested, [entry(2, 42)]);
        }
        matches!(id, 1 | 2)
    });
    assert_eq!(checked, [1, 3, -1, 2, 1]);
    assert_eq!(queue, [entry(1, -1), entry(2, 7), entry(1, 9)]);
}

#[derive(Default)]
struct Goals {
    queues: Vec<Vec<u64>>,
    append: Option<u64>,
    log: Vec<&'static str>,
}
impl GoalRepair for Goals {
    fn queues(&self) -> usize {
        self.queues.len()
    }
    fn repair(&mut self, q: usize, i: usize) -> Option<(u64, i32)> {
        let g = self.queues[q].get(i).copied()?;
        self.log.push("repair");
        if let Some(extra) = self.append.take() {
            self.queues[0].push(extra);
        }
        Some((g, if g == Goal::kGoalPatrol as u64 { 3 } else { 0 }))
    }
    fn finish(&mut self, repaired: Repaired) -> bool {
        match repaired.follow_up(repaired.goal as u8) {
            FollowUp::RestoreAttacker => self.log.push("restore"),
            FollowUp::Repatrol => self.log.push("repatrol"),
            FollowUp::CheckWaypoint => return true,
            FollowUp::ResumeBuild => self.log.push("build"),
            FollowUp::None => {}
        }
        false
    }
    fn clear(&mut self, q: usize) {
        self.log.push("clear");
        self.queues[q].clear()
    }
    fn idle_after_failure(&mut self) {
        assert_eq!((ACTION_IDLE, PHYSICS_ACTION_REPAIRED), (5000, 3));
        self.log.push("idle");
    }
}

#[test]
fn repair_reads_new_goals_after_callbacks_and_clears_only_failing_queues() {
    let build = Goal::kGoalBuildRepair as u64;
    let mut goals = Goals {
        queues: vec![vec![Goal::kGoalPatrol as u64], vec![build, Goal::kGoalLocation as u64]],
        append: Some(build),
        ..Default::default()
    };
    assert_eq!(repair_goals(&mut goals, OLD, true), (0, true));
    assert_eq!(goals.log, ["repair", "repatrol", "repair", "build", "clear", "idle", "repair", "repair"]);
    assert!(goals.queues[0].is_empty());
    assert_eq!(goals.queues[1].len(), 2);
}

#[test]
fn classless_repairs_do_not_idle_or_repatrol_and_only_restore_attackers_in_old_saves() {
    let mut goals =
        Goals { queues: vec![vec![Goal::kGoalAttackUnit as u64, Goal::kGoalPatrol as u64]], ..Default::default() };
    assert_eq!(repair_goals(&mut goals, OLD, false), (3, false));
    assert_eq!(goals.log, ["repair", "restore", "repair", "clear"]);
    goals.log.clear();
    goals.queues[0].push(Goal::kGoalAttackUnit as u64);
    assert_eq!(repair_goals(&mut goals, NEW, false), (0, false));
    assert_eq!(goals.log, ["repair"]);
}

#[test]
fn only_trailing_auto_waypoints_are_popped() {
    let mut auto = vec![true, false, true, true];
    trim_waypoints(auto.len(), || {
        if auto.last() != Some(&true) {
            return false;
        }
        auto.pop();
        true
    });
    assert_eq!(auto, [true, false]);
}

#[test]
fn repaired_records_follow_the_post_callback_goal_generation() {
    use crate::units::dop_records::RecordUpdate;
    use crate::world::GoalKind;
    let mut world = crate::World::new();
    let (_, unit) = world.units_mut().insert(Box::new(Unit::new(true)), true);
    let goal = world.goals_mut().alloc(Goal::kGoalAttackUnit as u8, false, 0);
    let fix = Repaired { goal: goal.to_raw(), version: OLD, classed: false, primary: true, success: true };
    assert!(!fix.apply(&mut world, unit));
    let Some(GoalKind::AttackUnit(attack)) = world.goals().kind_state(goal.to_raw()) else {
        panic!("missing restored attacker")
    };
    assert_eq!(attack.attacker, unit);
    world.goals_mut().remove(goal);
    let next = world.goals_mut().alloc(Goal::kGoalLocation as u8, false, 0);
    world.goals_mut().set_kind_state(
        next.to_raw(),
        GoalKind::Location(crate::units::location::EeUnitsLocationGoal { auto_waypoint: true, ..Default::default() }),
    );
    let fix = Repaired { classed: true, ..fix };
    assert!(!fix.apply(&mut world, unit));
    assert!(Repaired { goal: next.to_raw(), ..fix }.apply(&mut world, unit));
}

#[test]
fn only_a_successful_primary_build_restores_current_research() {
    use crate::units::dop_records::RecordUpdate;
    let mut world = crate::World::new();
    let (id, unit) = world.units_mut().insert(Box::new(Unit::new(true)), true);
    world.units_mut().get_mut(id).unwrap().complex.mCurrentResearch = 37;
    let goal = world.goals_mut().alloc(Goal::kGoalBuildRepair as u8, false, 0).to_raw();
    world.goals_mut().set_kind_state(goal, crate::world::GoalKind::Build(crate::units::build::Build::empty()));
    let restored = Repaired { goal, version: NEW, classed: true, primary: true, success: true };
    for skip in [
        Repaired { primary: false, ..restored },
        Repaired { success: false, ..restored },
        Repaired { classed: false, ..restored },
    ] {
        assert!(!skip.apply(&mut world, unit));
        assert_eq!(world.units().get(id).unwrap().complex.mCurrentResearch, 37);
    }
    assert!(!restored.apply(&mut world, unit));
    assert_eq!(
        world.units().get(id).unwrap().complex.mCurrentResearch,
        crate::units::build::technology_in(&world, goal)
    );
}

#[test]
fn roster_repair_prepares_one_complex_unit_then_follows_its_live_link() {
    use crate::units::player_body::{begin_repair, RepairCallback};
    use crate::units::player_objects::UnitPtrHandle;

    let mut world = crate::World::new();
    let (head, first) = world.units_mut().insert(Box::new(Unit::new(false)), false);
    let mut complex = || {
        let mut u = Box::new(Unit::new(true));
        u.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        u.complex.mCurrentResearch = 12;
        world.units_mut().insert(u, true)
    };
    let (saved, saved_handle) = complex();
    let (old, _) = complex();
    let (new, new_handle) = complex();
    world.units_mut().get_mut(head).unwrap().rts.mNext = Some(saved);
    world.units_mut().get_mut(saved).unwrap().rts.mNext = Some(old);
    let mut player = Box::new(crate::world::Player::new());
    player.objects.mFirstUnit = UnitPtrHandle::from_raw(first as usize);
    let player = world.register_unplaced_player(player);
    let mut repair = begin_repair(player, (1, 2));
    let RepairCallback::Unit(next) = repair.advance(&mut world) else { panic!("first complex unit") };
    assert_eq!(next.unit, saved_handle);
    assert_eq!((next.version.major, next.version.minor), (1, 2));
    assert!(matches!(next.phase, RepairPhase::Classless));
    assert_eq!(world.units().get(saved).unwrap().complex.mCurrentResearch, TECH_NONE);

    world.units_mut().get_mut(saved).unwrap().rts.mNext = Some(new);
    let RepairCallback::Unit(next) = repair.advance(&mut world) else { panic!("replacement unit") };
    assert_eq!(next.unit, new_handle);
    assert_eq!(world.units().get(old).unwrap().complex.mCurrentResearch, 12);
}

#[test]
fn idle_repair_checks_class_again_before_restoring_saved_links() {
    use crate::units::dop_records::RecordUpdate;
    let mut world = crate::World::new();
    let mut unit = Box::new(Unit::new(true));
    unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
    unit.unit.mUnitClass = Some(crate::ids::ClassId::new(1));
    unit.complex.mCurrentResearch = 12;
    let (id, handle) = world.units_mut().insert(unit, true);
    let repair = BeginRepair((0, 123)).apply(&mut world, handle).unwrap();
    assert!(matches!(repair.phase, RepairPhase::StartIdle));
    assert_eq!(world.units().get(id).unwrap().complex.mCurrentResearch, 12);
    world.units_mut().get_mut(id).unwrap().unit.mUnitClass = None;
    assert!(matches!(RestoreLinks.apply(&mut world, handle), RepairPhase::Classless));
    assert_eq!(world.units().get(id).unwrap().complex.mCurrentResearch, TECH_NONE);
}

use super::*;
use crate::units::location::EeUnitsLocationGoal;
use crate::world::{goal::Goals, GoalKind};

/// A priest walks to the point it was sent to, and an order of the player keeps it from fleeing: a loaded heal goal
/// must be the saved one, not a fresh order to (0, 0).
#[test]
fn a_heal_goal_is_the_same_order_after_a_save() {
    use crate::combat::goal_heal::EeCombatHealGoal;
    use ee_base::fs::{spec::MemoryFile, GameFile, MemoryBuffer};
    for target in [true, false] {
        for (minor, whole) in [(296, false), (297, true)] {
            let mut world = crate::World::new();
            world.goals_mut().enable_fixture_orders();
            let mut unit = Box::new(crate::world::Unit::new(true));
            unit.rts.unit_id = 41;
            let (_, patient) = world.units_mut().insert(unit, true);
            let heal = EeCombatHealGoal {
                target: if target { Some(patient) } else { None },
                saved: None,
                elapsed: 640,
                location: [3f32, 4., 5.].map(f32::to_bits),
            };
            let saved = world.goals_mut().alloc(EEUnitGoalKind::kGoalHealUnit, true, 900);
            world.goals_mut().set_kind_state(saved, GoalKind::Heal(heal));
            let base = GoalBase {
                action: EEUnitActionID::kActionTurnToFaceHealee,
                b1c: true,
                id: 77,
                b1d: true,
                start_time: 1000,
                creation_time: 900,
                path_attempts: 2,
                inactive: true,
            };
            GoalUpdate::Restore(base).apply_in(world.goals_mut(), saved);
            let loaded = world.goals_mut().alloc(EEUnitGoalKind::kGoalHealUnit, false, 0);
            let fresh = GoalBase::from(goal_obj::goal_base_in(&world, loaded).unwrap());
            world.goals_mut().set_kind_state(loaded, GoalKind::Heal(EeCombatHealGoal::default()));
            let mut file = MemoryFile::new(MemoryBuffer::new(256, true, 1));
            {
                let file = GameFile::of_memory(&mut file);
                for (goal, action) in [(saved, GoalAction::Save), (loaded, GoalAction::Load)] {
                    file.as_file_mut().set_position(0, 0, false).unwrap();
                    let (kind, call) = goal_obj::GoalCall::queue_entry(TEST_GOAL_OWNER, goal, action, &world);
                    assert_eq!(kind, Some(EEUnitGoalKind::kGoalHealUnit));
                    assert_eq!(call.archive_in(TEST_GOAL_OWNER, file, SaveVersion::minor(minor), &mut world), 0);
                }
                let end = file.as_file().length().unwrap();
                assert_eq!(file.position().unwrap() as u32, end, "the load reads what the save wrote");
            }
            let goal = world.goals().get(loaded).unwrap();
            let GoalKind::Heal(state) = goal.state else { panic!() };
            assert_eq!(
                goal_obj::goal_base_in(&world, loaded).map(GoalBase::from),
                Some(if whole { base } else { fresh })
            );
            let (id, elapsed) = if target { (41, 640) } else { (0, 0) };
            let location = if whole { heal.location } else { [0; 3] };
            assert_eq!(
                state,
                EeCombatHealGoal { target: None, saved: std::num::NonZeroU32::new(id), elapsed, location }
            );
        }
    }
}

#[test]
fn body_load_starts_from_the_live_state_after_base_field_callbacks() {
    let mut arena = Goals::new();
    let id = arena.alloc(EEUnitGoalKind::kGoalLocation, true, 0);
    let handle = id;
    arena.set_kind_state(handle, GoalKind::Location(EeUnitsLocationGoal::default()));
    let base = GoalBase { action: EEUnitActionID::kActionIdle, id: 77, ..Default::default() };
    // A stream callback can update the live goal between the initial
    // dispatch and the last base field. Older versions omit some fields.
    let updated = EeUnitsLocationGoal { forced_move: true, location: [9., -7., 3.], ..Default::default() };
    arena.set_kind_state(handle, GoalKind::Location(updated));
    let start = GoalUpdate::Restore(base).apply_in(&mut arena, handle);
    assert!(matches!(start,GoalEffect::Restored(BodySnapshot::Location(location)) if location==updated));
    let record = arena.get(id).unwrap();
    assert!(record.is_active);
    assert_eq!(record.id, 77);
    arena.remove(id);
    let replacement = arena.alloc(EEUnitGoalKind::kGoalLocation, false, 0);
    let current_id = arena.get(replacement).unwrap().id;
    assert!(matches!(
        GoalUpdate::Restore(base).apply_in(&mut arena, handle),
        GoalEffect::Restored(BodySnapshot::Other)
    ));
    assert_eq!(arena.get(replacement).unwrap().id, current_id);
}

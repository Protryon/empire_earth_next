use super::*;
use crate::combat::goal_objects::test_file::File;
use crate::combat::goals::CombatGoal;
use crate::ids::GoalId;
use crate::units::goal_obj::GoalFile;
use crate::units::rust_goal::{GoalAction, GoalArgs};

/// What a goal's step was called with: the kind, the unit, its goal and the target.
pub(in crate::combat) type StepCall = (CombatGoal, Option<UnitHandle>, Option<GoalId>, Option<UnitHandle>);
/// What a goal's condition was called with: the kind, the unit, the event, the target and the goal.
pub(in crate::combat) type ConditionCall = (CombatGoal, Option<UnitHandle>, u32, Option<UnitHandle>, Option<GoalId>);

/// A host that logs every operation and answers from a small table.
#[derive(Default)]
struct Log {
    session: std::sync::Arc<crate::world::game_hooks::TestOwner>,
    file: File<3>,
    capture: Option<(Option<UnitHandle>, Option<UnitHandle>, GoalCapture)>,
    step: Option<StepCall>,
    condition: Option<ConditionCall>,
    id: u32,
    hp: i32,
}

impl GoalHost for Log {
    fn session(&self) -> &dyn crate::world::game_hooks::GameWorld {
        self.session.as_ref()
    }
    fn file(&mut self) -> impl GoalFile + '_ {
        &mut self.file
    }
    fn capture(&mut self, unit: Option<UnitHandle>, target: Option<UnitHandle>, sample: GoalCapture) {
        self.capture = Some((unit, target, sample));
    }
    fn step(&mut self, kind: CombatGoal, unit: Option<UnitHandle>, goal: Option<GoalId>, sim_world: &mut crate::World) {
        let target =
            crate::combat::goal_objects::read_goal(self.session(), goal, |state| state.target(kind, unit), sim_world);
        self.step = Some((kind, unit, goal, target));
    }
    fn evaluate(
        &mut self,
        kind: CombatGoal,
        unit: Option<UnitHandle>,
        event: u32,
        goal: Option<GoalId>,
        sim_world: &mut crate::World,
    ) -> i32 {
        let target =
            crate::combat::goal_objects::read_goal(self.session(), goal, |state| state.target(kind, unit), sim_world);
        self.condition = Some((kind, unit, event, target, goal));
        1
    }

    fn text_id(&mut self, _: Option<UnitHandle>, _world: &crate::World) -> u32 {
        self.id
    }
    fn text_health(&mut self, _: Option<UnitHandle>) -> i32 {
        self.hp
    }
}

#[allow(clippy::too_many_arguments)]
fn run(
    op: GoalAction,
    kind: u8,
    goal: Option<GoalId>,
    args: GoalArgs,
    h: &mut Log,
    point: &mut [f32; 3],
    sim_world: &mut crate::World,
) -> (i64, String) {
    let mut text = String::new();
    let r = body(op, kind, goal, args, point, h, &mut |t: &str| text.push_str(t), sim_world);
    (r, text)
}

#[test]
fn the_ground_goal_through_the_dispatch() {
    let goal = Some(GoalId::fixture(0x9001));
    let mut h = Log::default();
    let mut p = [1.5f32, -2.25, 0.0];
    (h.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
        run(GoalAction::NewGround, GOAL_ATTACK_GROUND, goal, GoalArgs::None, &mut h, &mut p, sim_world)
    });
    let mut q = [0.0f32; 3];
    (h.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
        run(GoalAction::Location, GOAL_ATTACK_GROUND, goal, GoalArgs::None, &mut h, &mut q, sim_world)
    });
    assert_eq!(q, p);
    let (_, line) = (h.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
        run(GoalAction::DebugLine, GOAL_ATTACK_GROUND, goal, GoalArgs::None, &mut h, &mut q, sim_world)
    });
    assert_eq!(line, " attack grnd 1.50,-2.25:");
    let (_, dump) = (h.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| run(GoalAction::Dump, GOAL_ATTACK_GROUND, goal, GoalArgs::None, &mut h, &mut q, sim_world));
    assert_eq!(dump, "OUT OF SYNCH DUMP:  Attack Ground Location(1.500000, -2.250000, 0.000000)\n");
    assert_eq!(
        (h.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| run(
                GoalAction::StartAction,
                GOAL_ATTACK_GROUND,
                goal,
                GoalArgs::None,
                &mut h,
                &mut q,
                sim_world
            ))
            .0,
        2013
    );
    assert_eq!(
        (h.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| run(
                GoalAction::MaxPathAttempts,
                GOAL_ATTACK_GROUND,
                goal,
                GoalArgs::None,
                &mut h,
                &mut q,
                sim_world
            ))
            .0,
        3
    );
    // Suits: the projectile class, CBGO with the target point
    let projectile = crate::ids::ClassId::new(1);
    let unit = h.session().update(|world| {
        let shooter = crate::ids::ClassId::new(0);
        let mut class = crate::world::UnitClass::new();
        class.links.mProjectileClass = Some(projectile);
        world.unit_classes_mut().insert(shooter, class);
        let mut u = Box::new(crate::world::Unit::new(true));
        u.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        u.unit.mUnitClass = Some(shooter);
        world.units_mut().insert(u, false).1
    });
    for result in [false, true] {
        if result {
            h.session().update(|world| {
                world.unit_classes_mut().insert(projectile, crate::world::UnitClass::new());
            });
        }
        assert_eq!(
            (h.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
                .update(|sim_world| run(
                    GoalAction::Suits,
                    GOAL_ATTACK_GROUND,
                    goal,
                    GoalArgs::Unit(UnitHandle::from_u64(unit)),
                    &mut h,
                    &mut q,
                    sim_world
                ))
                .0,
            i64::from(result)
        );
        assert_eq!(
            h.capture,
            Some((
                UnitHandle::from_u64(unit),
                None,
                GoalCapture::Suits { kind: GOAL_ATTACK_GROUND, result, point: bits_of(p) }
            ))
        );
    }
    // the clone: a new goal object of the kind with the base goal's flag, the same target

    let copy = (h.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| clone_goal(h.session.as_ref(), GOAL_ATTACK_GROUND, goal, true, sim_world));
    h.session().inspect(|world| {
        let record = world.goals().get(copy).unwrap();
        assert_eq!((record.kind, record.b1c), (GOAL_ATTACK_GROUND, true));
    });
    let mut r = [0.0f32; 3];
    (h.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
        run(GoalAction::Location, GOAL_ATTACK_GROUND, Some(copy), GoalArgs::None, &mut h, &mut r, sim_world)
    });
    assert_eq!(r, p);
    (h.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
        run(GoalAction::Destroy, GOAL_ATTACK_GROUND, goal, GoalArgs::None, &mut h, &mut q, sim_world)
    });
    (h.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
        run(GoalAction::Destroy, GOAL_ATTACK_GROUND, Some(copy), GoalArgs::None, &mut h, &mut q, sim_world)
    });
    (h.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
        run(GoalAction::Location, GOAL_ATTACK_GROUND, goal, GoalArgs::None, &mut h, &mut q, sim_world)
    });
    assert_eq!(q, [0.0; 3], "the record went");
}

#[test]
fn the_attack_goal_through_the_dispatch() {
    let mut h = Log::default();
    let goal = h.session().update(|world| Some(world.goals_mut().alloc(GOAL_ATTACK_UNIT, false, 0)));
    let mut p = [0.0f32; 3];
    (h.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
        body(GoalAction::AttackNewEmpty, GOAL_ATTACK_UNIT, goal, GoalArgs::None, &mut p, &mut h, &mut |_| {}, sim_world)
    });
    let mut x = (h.session.as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| attack_of_for(h.session.as_ref(), goal, sim_world));
    x.sidestep = 4;
    x.target = UnitHandle::from_raw(0x77);
    (h.session.as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| crate::combat::goal_attack::put(h.session.as_ref(), goal, x, sim_world));
    // SetPathAttempts(0) clears the sidestep count; another value keeps it
    (h.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
        run(
            GoalAction::SetPathAttempts,
            GOAL_ATTACK_UNIT,
            goal,
            GoalArgs::Unit(UnitHandle::from_u64(5)),
            &mut h,
            &mut p,
            sim_world,
        )
    });
    assert_eq!(
        (h.session.as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| attack_of_for(h.session.as_ref(), goal, sim_world))
            .sidestep,
        4
    );
    (h.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
        run(GoalAction::SetPathAttempts, GOAL_ATTACK_UNIT, goal, GoalArgs::None, &mut h, &mut p, sim_world)
    });
    assert_eq!(
        (h.session.as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| attack_of_for(h.session.as_ref(), goal, sim_world))
            .sidestep,
        0
    );
    // the path attempts plus one
    h.session().update(|world| crate::units::goal_obj::goal_set_path_attempts_in(world, goal, 6));
    assert_eq!(
        (h.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| run(
                GoalAction::MaxPathAttempts,
                GOAL_ATTACK_UNIT,
                goal,
                GoalArgs::None,
                &mut h,
                &mut p,
                sim_world
            ))
            .0,
        7
    );
    // the owner
    (h.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
        run(
            GoalAction::SetOwner,
            GOAL_ATTACK_UNIT,
            goal,
            GoalArgs::Unit(Some(UnitHandle::fixture(0x66))),
            &mut h,
            &mut p,
            sim_world,
        )
    });
    assert_eq!(
        (h.session.as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| attack_of_for(h.session.as_ref(), goal, sim_world))
            .attacker,
        UnitHandle::from_raw(0x66)
    );
    // the step and the trigger test preserve the kind, the target and the goal
    (h.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
        run(
            GoalAction::Step,
            GOAL_ATTACK_UNIT,
            goal,
            GoalArgs::Unit(Some(UnitHandle::fixture(0x66))),
            &mut h,
            &mut p,
            sim_world,
        )
    });
    assert_eq!(h.step, Some((CombatGoal::AttackUnit, UnitHandle::from_raw(0x66), goal, UnitHandle::from_raw(0x77))));
    assert_eq!(
        (h.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| run(
                GoalAction::Evaluate,
                GOAL_ATTACK_UNIT,
                goal,
                GoalArgs::Event(Some(UnitHandle::fixture(0x66)), 2013),
                &mut h,
                &mut p,
                sim_world
            ))
            .0,
        1
    );
    assert_eq!(
        h.condition,
        Some((CombatGoal::AttackUnit, UnitHandle::from_raw(0x66), 2013, UnitHandle::from_raw(0x77), goal))
    );
    // the debug line
    h.id = 0x0300_0042;
    h.hp = 25;
    assert_eq!(
        (h.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| run(
                GoalAction::DebugLine,
                GOAL_ATTACK_UNIT,
                goal,
                GoalArgs::None,
                &mut h,
                &mut p,
                sim_world
            ))
            .1,
        "attack unit (uid 66, hp 25):"
    );
    (h.session.as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| crate::combat::goal_objects::goal_drop(h.session.as_ref(), goal, sim_world));
}

#[test]
fn live_goal_diagnostics_preserve_unanswered_read_defaults() {
    let table = EeCombatGoalTable::default();
    let owner = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(crate::World::new()));
    let mut host = TableHost(&table, &owner);
    assert_eq!(host.text_id(UnitHandle::from_raw(0x100), &crate::World::new()), 0);
    assert_eq!(host.text_tile(UnitHandle::from_raw(0x100)), (0, 0));
    assert_eq!(host.text_health(UnitHandle::from_raw(0x100)), 0);
}

#[test]
fn combat_callbacks_keep_the_unit_goal_session() {
    use crate::world::game_hooks::{GameWorld, TestOwner};
    let table = EeCombatGoalTable::default();
    let owner: &dyn GameWorld = &TestOwner(std::sync::Mutex::new(crate::World::new()));
    let host = TableHost(&table, owner);
    let unit_host = host.unit_host();
    let nested = crate::units::rust_goal::GoalHost::world_owner(&unit_host);
    assert!(std::ptr::eq(owner, nested));
}

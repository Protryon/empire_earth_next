use super::*;
use crate::combat::goal_objects::test_file::Field;
use crate::combat::goal_objects::test_file::File;
use crate::combat::goals::CombatGoal;
use crate::ids::GoalId;
use crate::units::goal_obj::GoalFile;

use crate::combat::goal_dispatch::body;
use crate::combat::goal_dispatch::tests::{ConditionCall, StepCall};
use crate::units::rust_goal::{GoalAction, GoalArgs};
use crate::units::FinalRelease;
use std::collections::BTreeMap;

#[derive(Debug, PartialEq)]
enum Event {
    Read,
    Dereference,
    Release,
    Tell(Option<crate::ids::UnitHandle>, [u32; 3]),
    Heal,
}

/// Real unit records with a log of the external callbacks.
#[derive(Default)]
struct World {
    session: std::sync::Arc<crate::world::game_hooks::TestOwner>,
    capture: Option<(usize, Option<crate::ids::UnitHandle>, Option<crate::ids::UnitHandle>, GoalCapture)>,
    step: Option<StepCall>,
    condition: Option<ConditionCall>,
    next_goal: u32,
    units: BTreeMap<Option<crate::ids::UnitHandle>, Unit>,
    actors: [Option<crate::ids::UnitHandle>; 2],
    file: File<7>,
    log: Vec<Event>,
    retarget_on_heal: Option<(Option<GoalId>, Option<crate::ids::UnitHandle>)>,
}

#[derive(Clone, Default)]
struct Unit {
    released: i32,
    hp: i32,
}

impl World {
    fn refs(&self, handle: Option<crate::ids::UnitHandle>) -> u32 {
        self.session().inspect(|w| w.units().holders(w.units().id_of_handle(handle).unwrap()).unwrap() - 1)
    }
    fn place(&self, handle: Option<crate::ids::UnitHandle>, p: [f32; 3]) {
        self.session().update(|w| {
            let loc = &mut w.units_mut().get_by_handle_mut(handle).unwrap().physical_model.location;
            for (i, x) in p.into_iter().enumerate() {
                loc.m[i][3] = x;
            }
        });
    }
    fn new_goal(&mut self) -> Option<GoalId> {
        let goal = GoalId::fixture(0x7_0000 + self.next_goal);
        self.next_goal += 0x10;
        Some(goal)
    }

    fn unit(&mut self, h: Option<crate::ids::UnitHandle>) -> &mut Unit {
        self.units.entry(h).or_default()
    }
}

impl GoalHost for World {
    fn session(&self) -> &dyn crate::world::game_hooks::GameWorld {
        self.session.as_ref()
    }
    fn file(&mut self) -> impl GoalFile + '_ {
        &mut self.file
    }
    fn capture(
        &mut self,
        unit: Option<crate::ids::UnitHandle>,
        target: Option<crate::ids::UnitHandle>,
        sample: GoalCapture,
    ) {
        self.capture = Some((self.log.len(), unit, target, sample));
    }
    fn step(
        &mut self,
        kind: CombatGoal,
        unit: Option<crate::ids::UnitHandle>,
        goal: Option<GoalId>,
        sim_world: &mut crate::World,
    ) {
        let target =
            crate::combat::goal_objects::read_goal(self.session(), goal, |state| state.target(kind, unit), sim_world);
        self.step = Some((kind, unit, goal, target));
    }
    fn evaluate(
        &mut self,
        kind: CombatGoal,
        unit: Option<crate::ids::UnitHandle>,
        event: u32,
        goal: Option<GoalId>,
        sim_world: &mut crate::World,
    ) -> i32 {
        let target =
            crate::combat::goal_objects::read_goal(self.session(), goal, |state| state.target(kind, unit), sim_world);
        self.condition = Some((kind, unit, event, target, goal));
        1
    }

    fn dereference(&mut self, u: Option<crate::ids::UnitHandle>, sim_world: &mut crate::World) {
        self.log.push(Event::Dereference);
        {
            let w = &mut *sim_world;
            assert!(FinalRelease::take(w, u).is_none())
        };
    }
    fn release_heal_effect(&mut self, u: Option<crate::ids::UnitHandle>, _sim_world: &mut crate::World) {
        self.log.push(Event::Release);
        self.unit(u).released += 1;
    }
    fn text_id(&mut self, u: Option<crate::ids::UnitHandle>, _world: &crate::World) -> u32 {
        self.log.push(Event::Read);
        _world.units().get_by_handle(u).unwrap().rts.mUnitID
    }
    fn set_hit_points(&mut self, u: Option<crate::ids::UnitHandle>, hp: i32, sim_world: &mut crate::World) {
        self.log.push(Event::Heal);
        self.unit(u).hp = hp;
        if let Some((goal, target)) = self.retarget_on_heal.take() {
            put(self.session.as_ref(), goal, EeCombatHealGoal { target, ..Default::default() }, sim_world);
        }
    }
    fn text_health(&mut self, u: Option<crate::ids::UnitHandle>) -> i32 {
        self.log.push(Event::Read);
        self.unit(u).hp
    }
    fn text_tile(&mut self, _: Option<crate::ids::UnitHandle>) -> (i32, i32) {
        self.log.push(Event::Read);
        (12, 34)
    }
    fn tell_group(&mut self, u: Option<crate::ids::UnitHandle>, point: [u32; 3]) {
        self.log.push(Event::Tell(u, point));
    }
    fn description(&mut self, _unit: Option<crate::ids::UnitHandle>, _sim_world: &crate::World) -> (String, i32) {
        self.log.push(Event::Read);
        ("Medic".to_owned(), 200)
    }
}

fn bits(p: [f32; 3]) -> [u32; 3] {
    [p[0].to_bits(), p[1].to_bits(), p[2].to_bits()]
}

fn world() -> World {
    let mut w = World::default();
    w.actors = (w.session().update(|world| {
        [0x41, 0x43].map(|id| {
            let mut unit = Box::new(crate::world::Unit::new(id == 0x41));
            unit.rts.mUnitID = if id == 0x41 { 0x0200_0041 } else { 0x0200_0042 };
            let (key, handle) = world.units_mut().insert(unit, false);
            world.units_mut().get_mut(key).unwrap().unit.mComplexUnit = (id == 0x41).then_some(key);
            world.unit_ids.register(id, handle as usize);
            handle
        })
    }))
    .map(crate::ids::UnitHandle::from_u64);
    let [first, second] = w.actors;
    w.place(first, [3.5, -1.25, 2.0]);
    w.place(second, [7.0, 8.0, 0.0]);
    w.unit(first).hp = 50;
    w.unit(second).hp = 90;
    w
}

#[test]
fn the_goal_is_made_at_its_targets_position_and_holds_it() {
    let mut w = world();
    let [first, second] = w.actors;
    let goal = w.new_goal();
    (w.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| create(&mut w, goal, first, sim_world));
    assert_eq!(
        (w.session.as_ref() as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| heal_of_for(
            w.session.as_ref(),
            goal,
            sim_world
        )),
        EeCombatHealGoal { location: bits([3.5, -1.25, 2.0]), target: first, saved: None, elapsed: 0 }
    );
    assert_eq!(w.refs(first), 1);
    // the load's goal: nothing
    let empty = w.new_goal();
    (w.session.as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| create_empty(w.session.as_ref(), empty, sim_world));
    assert_eq!(
        (w.session.as_ref() as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| heal_of_for(
            w.session.as_ref(),
            empty,
            sim_world
        )),
        EeCombatHealGoal::default()
    );
    // a new target: the reference moved, the clock restarted, the location kept
    (w.session.as_ref() as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
        put(
            w.session.as_ref(),
            goal,
            EeCombatHealGoal { elapsed: 300, ..heal_of_for(w.session.as_ref(), goal, sim_world) },
            sim_world,
        )
    });
    (w.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| replace_unit(&mut w, goal, crate::ids::UnitHandle::from_raw(0x999), second, sim_world));
    assert_eq!(
        (w.session.as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| heal_of_for(w.session.as_ref(), goal, sim_world))
            .target,
        first,
        "another unit replaced: nothing"
    );
    (w.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| replace_unit(&mut w, goal, first, second, sim_world));
    let x = (w.session.as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| heal_of_for(w.session.as_ref(), goal, sim_world));
    assert_eq!((x.target, x.elapsed, x.location), (second, 0, bits([3.5, -1.25, 2.0])));
    assert_eq!((w.refs(first), w.refs(second)), (0, 1));
    // the destructor ends the target's heal effect and lets it go
    (w.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| destroy(&mut w, goal, sim_world));
    assert_eq!((w.refs(second), w.unit(second).released), (0, 1));
    assert!(matches!(w.log.as_slice(), [.., Event::Release, Event::Dereference]));
    (w.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| destroy(&mut w, empty, sim_world));
    assert_eq!(w.log.iter().filter(|o| **o == Event::Release).count(), 1);
    (w.session.as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| crate::combat::goal_objects::goal_drop(w.session.as_ref(), goal, sim_world));
    (w.session.as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| crate::combat::goal_objects::goal_drop(w.session.as_ref(), empty, sim_world));
}

#[test]
fn the_checksum_and_the_location() {
    let mut w = world();
    let first = w.actors[0];
    let goal = w.new_goal();
    (w.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| create(&mut w, goal, first, sim_world));
    (w.session.as_ref() as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
        put(
            w.session.as_ref(),
            goal,
            EeCombatHealGoal { elapsed: 0x7fff_ffff, ..heal_of_for(w.session.as_ref(), goal, sim_world) },
            sim_world,
        )
    });
    // the id plus the elapsed time, wrapping as the original's long sum
    assert_eq!(
        (w.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| checksum(&mut w, goal, sim_world)),
        0x0200_0041i32.wrapping_add(0x7fff_ffff)
    );
    // the goal location is where the target is now; the destination tells the group
    w.place(first, [9.0, 9.5, 1.0]);
    assert_eq!(
        (w.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| location(
            &mut w,
            goal,
            [1, 2, 3],
            sim_world
        )),
        bits([9.0, 9.5, 1.0])
    );
    assert_eq!(
        (w.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| destination(
            &mut w,
            goal,
            crate::ids::UnitHandle::from_raw(0x300),
            [1, 2, 3],
            sim_world
        )),
        bits([9.0, 9.5, 1.0])
    );
    let told = w.log.last().unwrap();
    assert_eq!(told, &Event::Tell(crate::ids::UnitHandle::from_raw(0x300), bits([9.0, 9.5, 1.0])));
    // without a target: 0, and the point as it was
    let empty = w.new_goal();
    (w.session.as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| create_empty(w.session.as_ref(), empty, sim_world));
    assert_eq!(
        (w.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| checksum(&mut w, empty, sim_world)),
        0
    );
    assert_eq!(
        (w.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| location(
            &mut w,
            empty,
            [1, 2, 3],
            sim_world
        )),
        [1, 2, 3]
    );
    (w.session.as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| crate::combat::goal_objects::goal_drop(w.session.as_ref(), goal, sim_world));
    (w.session.as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| crate::combat::goal_objects::goal_drop(w.session.as_ref(), empty, sim_world));
}

#[test]
fn a_save_before_0_296_has_no_location_and_loads_the_saved_id() {
    let sim_world = &mut crate::World::new();
    let mut w = world();
    let first = w.actors[0];
    let goal = w.new_goal();
    (w.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| create(&mut w, goal, first, sim_world));
    (w.session.as_ref() as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
        put(
            w.session.as_ref(),
            goal,
            EeCombatHealGoal { elapsed: 640, ..heal_of_for(w.session.as_ref(), goal, sim_world) },
            sim_world,
        )
    });
    assert_eq!(
        (w.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| save(&mut w, goal, sim_world)),
        0
    );
    assert_eq!(w.file.fields, [Field::Bool(true), Field::U32(0x0200_0041), Field::U32(640)]);
    let loaded = w.new_goal();
    (w.session.as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| create_empty(w.session.as_ref(), loaded, sim_world));
    assert_eq!(
        (w.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| load(&mut w, loaded, sim_world)),
        0
    );
    // the saved id, no target and no location (0, 0, 0 as the load's goal had)
    assert_eq!(
        (w.session.as_ref() as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| heal_of_for(
            w.session.as_ref(),
            loaded,
            sim_world
        )),
        EeCombatHealGoal { location: [0; 3], target: None, saved: NonZeroU32::new(0x0200_0041), elapsed: 640 }
    );
    // a goal without a target writes the flag only
    let empty = w.new_goal();
    (w.session.as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| create_empty(w.session.as_ref(), empty, sim_world));
    let mut v = World::default();
    assert_eq!(save(&mut v, empty, sim_world), 0);
    assert_eq!(v.file.fields, [Field::Bool(false)]);
    assert_eq!(load(&mut v, empty, sim_world), 0);
    assert_eq!(
        (w.session.as_ref() as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| heal_of_for(
            w.session.as_ref(),
            empty,
            sim_world
        )),
        EeCombatHealGoal::default()
    );
    // a failed read of the elapsed time keeps the id read before it
    w.file.read_at = 0;
    w.file.fail_at = Some(2);
    let failed = w.new_goal();
    (w.session.as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| create_empty(w.session.as_ref(), failed, sim_world));
    assert_eq!(
        (w.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| load(&mut w, failed, sim_world)),
        7
    );
    assert_eq!(
        (
            (w.session.as_ref() as &dyn crate::world::game_hooks::GameWorld)
                .update(|sim_world| heal_of_for(w.session.as_ref(), failed, sim_world))
                .saved,
            (w.session.as_ref() as &dyn crate::world::game_hooks::GameWorld)
                .update(|sim_world| heal_of_for(w.session.as_ref(), failed, sim_world))
                .elapsed
        ),
        (NonZeroU32::new(0x0200_0041), 0)
    );
    // a failed id read keeps no target
    w.file.read_at = 0;
    w.file.fail_at = Some(1);
    let failed2 = w.new_goal();
    (w.session.as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| create_empty(w.session.as_ref(), failed2, sim_world));
    assert_eq!(
        (w.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| load(&mut w, failed2, sim_world)),
        7
    );
    assert_eq!(
        (w.session.as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| heal_of_for(w.session.as_ref(), failed2, sim_world))
            .target,
        None
    );
    for k in [goal, loaded, empty, failed, failed2] {
        (w.session.as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| crate::combat::goal_objects::goal_drop(w.session.as_ref(), k, sim_world));
    }
}

#[test]
fn repair_finds_the_complex_unit_or_answers_three() {
    let mut w = world();
    let first = w.actors[0];
    let goal = w.new_goal();
    (w.session.as_ref() as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
        put(
            w.session.as_ref(),
            goal,
            EeCombatHealGoal { saved: NonZeroU32::new(0x41), elapsed: 5, ..Default::default() },
            sim_world,
        )
    });
    assert_eq!(
        (w.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| repair(&mut w, goal, sim_world)),
        0
    );
    assert_eq!(
        (
            (w.session.as_ref() as &dyn crate::world::game_hooks::GameWorld)
                .update(|sim_world| heal_of_for(w.session.as_ref(), goal, sim_world))
                .target,
            w.refs(first)
        ),
        (first, 1)
    );
    // the unit gone: 3, no target
    (w.session.as_ref() as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
        put(
            w.session.as_ref(),
            goal,
            EeCombatHealGoal { saved: NonZeroU32::new(0x42), ..Default::default() },
            sim_world,
        )
    });
    assert_eq!(
        (w.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| repair(&mut w, goal, sim_world)),
        3
    );
    assert_eq!(
        (w.session.as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| heal_of_for(w.session.as_ref(), goal, sim_world))
            .target,
        None
    );
    // a unit without a complex unit: 3, no target
    (w.session.as_ref() as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
        put(
            w.session.as_ref(),
            goal,
            EeCombatHealGoal { saved: NonZeroU32::new(0x43), ..Default::default() },
            sim_world,
        )
    });
    assert_eq!(
        (w.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| repair(&mut w, goal, sim_world)),
        3
    );
    assert_eq!(
        (w.session.as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| heal_of_for(w.session.as_ref(), goal, sim_world))
            .target,
        None
    );
    // no target: nothing looked up
    let before = w.log.len();
    assert_eq!(
        (w.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| repair(&mut w, goal, sim_world)),
        0
    );
    assert_eq!(w.log.len(), before);
    (w.session.as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| crate::combat::goal_objects::goal_drop(w.session.as_ref(), goal, sim_world));
}

#[test]
fn the_work_heals_each_full_second_over_the_stores_reads() {
    use crate::combat::store::{EeCombatStoredStats, EeCombatStoredUnit};
    let mut records = crate::World::new();
    let mut header = crate::world::view_tests::FakeWorld::default();
    let header_records = crate::world::WorldView::fixture(&header).fixture_records().records;
    let published = crate::world::view::PublishedWorld::new(header_records, &records.shared);
    records.install_legacy_physics(crate::units::physics_save::EeUnitsPhysicsSaved {
        mTickTimeMs: 400,
        ..records.shared.clock.saved()
    });
    records.publish_clock();
    crate::world::game_hooks::GameSession::publish(&mut records, published);
    let (healer, target) = (0x7_1100u64, 0x7_1200u64);
    records.combat_records.put_unit(EeCombatStoredUnit {
        object: crate::ids::UnitHandle::from_u64(healer),
        player: crate::ids::PlayerHandle::from_raw(0x9),
        command: 16001,
        stats: crate::ids::StatsHandle::from_raw(0x7_1300),
        ..Default::default()
    });
    records.combat_records.put_unit(EeCombatStoredUnit {
        object: crate::ids::UnitHandle::from_u64(target),
        player: crate::ids::PlayerHandle::from_raw(0x9),
        hit_points: 150,
        stats: crate::ids::StatsHandle::from_raw(0x7_1400),
        ..Default::default()
    });
    records.combat_records.put_stats(0x7_1300, EeCombatStoredStats { healing_points: 30, ..Default::default() });
    records.combat_records.put_stats(0x7_1400, EeCombatStoredStats { max_hit_points: 170, ..Default::default() });
    let mut w = World {
        session: crate::world::game_hooks::TestOwner(std::sync::Mutex::new(records)).into(),
        ..Default::default()
    };
    let goal = w.new_goal();
    (w.session.as_ref() as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
        put(
            w.session.as_ref(),
            goal,
            EeCombatHealGoal { target: crate::ids::UnitHandle::from_u64(target), elapsed: 700, ..Default::default() },
            sim_world,
        )
    });
    (w.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| work(&mut w, goal, crate::ids::UnitHandle::from_u64(healer), sim_world));
    // 700 + 400 past a second: 100 left, the target healed to its maximum
    assert_eq!(
        (w.session.as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| heal_of_for(w.session.as_ref(), goal, sim_world))
            .elapsed,
        100
    );
    assert_eq!(w.unit(crate::ids::UnitHandle::from_u64(target)).hp, 170);
    assert_eq!(
        w.capture,
        Some((
            w.log.len(),
            crate::ids::UnitHandle::from_u64(healer),
            crate::ids::UnitHandle::from_u64(target),
            GoalCapture::HealWork { elapsed: 100 }
        ))
    );
    // A health callback can switch patients. Capture the newly bound
    // target and clock, never the record that requested the heal.
    let replacement = target + 1;
    w.retarget_on_heal = Some((goal, crate::ids::UnitHandle::from_u64(replacement)));
    (w.session.as_ref() as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
        put(
            w.session.as_ref(),
            goal,
            EeCombatHealGoal { target: crate::ids::UnitHandle::from_u64(target), elapsed: 700, ..Default::default() },
            sim_world,
        )
    });
    (w.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| work(&mut w, goal, crate::ids::UnitHandle::from_u64(healer), sim_world));
    assert_eq!(
        w.capture,
        Some((
            w.log.len(),
            crate::ids::UnitHandle::from_u64(healer),
            crate::ids::UnitHandle::from_u64(replacement),
            GoalCapture::HealWork { elapsed: 0 }
        ))
    );
    (w.session.as_ref() as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
        put(
            w.session.as_ref(),
            goal,
            EeCombatHealGoal { target: crate::ids::UnitHandle::from_u64(target), elapsed: 100, ..Default::default() },
            sim_world,
        )
    });
    // not yet a second: the clock only
    w.unit(crate::ids::UnitHandle::from_u64(target)).hp = 0;
    (w.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| work(&mut w, goal, crate::ids::UnitHandle::from_u64(healer), sim_world));
    assert_eq!(
        (
            (w.session.as_ref() as &dyn crate::world::game_hooks::GameWorld)
                .update(|sim_world| heal_of_for(w.session.as_ref(), goal, sim_world))
                .elapsed,
            w.unit(crate::ids::UnitHandle::from_u64(target)).hp
        ),
        (500, 0)
    );
    assert_eq!(
        w.capture,
        Some((
            w.log.len(),
            crate::ids::UnitHandle::from_u64(healer),
            crate::ids::UnitHandle::from_u64(target),
            GoalCapture::HealWork { elapsed: 500 }
        ))
    );
    // in a cinematic: nothing, the capture still made
    header.fields.mInCinematic = true;
    let header_records = crate::world::WorldView::fixture(&header).fixture_records().records;
    w.session().update(|w| {
        let published = crate::world::view::PublishedWorld::new(header_records, &w.shared);
        crate::world::game_hooks::GameSession::publish(w, published)
    });
    (w.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| work(&mut w, goal, crate::ids::UnitHandle::from_u64(healer), sim_world));
    assert_eq!(
        (w.session.as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| heal_of_for(w.session.as_ref(), goal, sim_world))
            .elapsed,
        500
    );
    assert_eq!(
        w.capture,
        Some((
            w.log.len(),
            crate::ids::UnitHandle::from_u64(healer),
            crate::ids::UnitHandle::from_u64(target),
            GoalCapture::HealWork { elapsed: 500 }
        ))
    );
    (w.session.as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| crate::combat::goal_objects::goal_drop(w.session.as_ref(), goal, sim_world));
}

fn run(
    op: GoalAction,
    goal: Option<GoalId>,
    args: GoalArgs,
    w: &mut World,
    point: &mut [f32; 3],
    sim_world: &mut crate::World,
) -> (i64, String) {
    let mut text = String::new();
    let r = body(op, GOAL_HEAL_UNIT, goal, args, point, w, &mut |t: &str| text.push_str(t), sim_world);
    (r, text)
}

#[test]
fn the_heal_goal_through_the_dispatch() {
    let mut w = world();
    let [first, second] = w.actors;
    let goal = w.new_goal();
    let mut p = [0.0f32; 3];
    (w.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| run(GoalAction::NewHeal, goal, GoalArgs::Unit(first), &mut w, &mut p, sim_world));
    assert_eq!(
        (w.session.as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| heal_of_for(w.session.as_ref(), goal, sim_world))
            .target,
        first
    );
    (w.session.as_ref() as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
        put(
            w.session.as_ref(),
            goal,
            EeCombatHealGoal { elapsed: 250, ..heal_of_for(w.session.as_ref(), goal, sim_world) },
            sim_world,
        )
    });
    // the inherited debug line (the location goal's, the auto-waypoint flag false) and the texts
    assert_eq!(
        (w.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| run(GoalAction::DebugLine, goal, GoalArgs::None, &mut w, &mut p, sim_world))
            .1,
        "loc 3.50,-1.25,2.00: auto(0)"
    );
    assert_eq!(
        (w.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| run(GoalAction::Dump, goal, GoalArgs::None, &mut w, &mut p, sim_world))
            .1,
        "OUT OF SYNCH DUMP:  EEUGHealUnit - Healee unit id is #02000041\n\
         OUT OF SYNCH DUMP:  EEUGHealUnit - Elasped Time in Milliseconds 250\n"
    );
    assert_eq!(
        (w.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| run(GoalAction::DebugText, goal, GoalArgs::None, &mut w, &mut p, sim_world))
            .1,
        "Heal\nTarget Unit: Medic at (12,34)\nTarget Health: 50/200 (25.00%)\n"
    );
    assert_eq!(
        (w.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| run(GoalAction::Checksum, goal, GoalArgs::None, &mut w, &mut p, sim_world))
            .0,
        0x0200_0041 + 250
    );
    assert_eq!(
        (w.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| run(GoalAction::StartAction, goal, GoalArgs::None, &mut w, &mut p, sim_world))
            .0,
        16002
    );
    assert_eq!(
        (w.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| run(GoalAction::MaxPathAttempts, goal, GoalArgs::None, &mut w, &mut p, sim_world))
            .0,
        3
    );
    // Start does nothing
    let before = w.log.len();
    (w.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
        run(GoalAction::Start, goal, GoalArgs::Unit(crate::ids::UnitHandle::from_raw(0x300)), &mut w, &mut p, sim_world)
    });
    assert_eq!(w.log.len(), before);
    // the location and destination are the target's position
    (w.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| run(GoalAction::Location, goal, GoalArgs::None, &mut w, &mut p, sim_world));
    assert_eq!(p, [3.5, -1.25, 2.0]);
    let mut q = [0.0f32; 3];
    (w.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
        run(
            GoalAction::Destination,
            goal,
            GoalArgs::Unit(crate::ids::UnitHandle::from_raw(0x300)),
            &mut w,
            &mut q,
            sim_world,
        )
    });
    assert_eq!(q, p);
    // the step and the trigger test preserve the heal kind (2), the target and the goal
    (w.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
        run(GoalAction::Step, goal, GoalArgs::Unit(crate::ids::UnitHandle::from_raw(0x300)), &mut w, &mut p, sim_world)
    });
    assert_eq!(w.step, Some((CombatGoal::Heal, crate::ids::UnitHandle::from_raw(0x300), goal, first)));
    (w.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
        run(
            GoalAction::Evaluate,
            goal,
            GoalArgs::Event(crate::ids::UnitHandle::from_raw(0x300), 9015),
            &mut w,
            &mut p,
            sim_world,
        )
    });
    assert_eq!(w.condition, Some((CombatGoal::Heal, crate::ids::UnitHandle::from_raw(0x300), 9015, first, goal)));
    // Suits: EECanHeal on the target, CBGO with the heal kind
    assert_eq!(
        (w.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| run(GoalAction::Suits, goal, GoalArgs::Unit(second), &mut w, &mut p, sim_world))
            .0,
        0
    );
    w.session().update(|world| {
        use crate::ids::ClassId;
        use crate::world::{unit_class_upgrade::UnitClassUpgrade, UnitClass};
        let id = ClassId::new(2);
        let mut class = UnitClass::new();
        class.fields.mUnitType = 7;
        class.fields.mHealThreshold = 0.9;
        world.unit_classes_mut().insert(id, class);
        let mut stats = UnitClassUpgrade::new(Some(id));
        stats.fields.mWonderUnitSet = 2;
        stats.fields.mMaxHitPoints = 100;
        let handle = world.register_upgrade(stats);
        for unit in [first, second] {
            let u = world.units_mut().get_by_handle_mut(unit).unwrap();
            u.unit.mUnitClass = Some(id);
            u.unit.mStats = crate::ids::StatsHandle::from_u64(handle);
            u.unit.mHitPoints = 50;
            u.complex.mIsBuilt = true;
        }
        let mut row = [0u8; 184];
        for _ in 0..2 {
            crate::app::unit_sets::load_record_in(world, &row);
        }
        row[0x68] = 2;
        row[0x8c] = 7;
        crate::app::unit_sets::load_record_in(world, &row);
    });
    assert_eq!(
        (w.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| run(GoalAction::Suits, goal, GoalArgs::Unit(second), &mut w, &mut p, sim_world))
            .0,
        1
    );
    assert_eq!(
        w.capture,
        Some((w.log.len(), second, first, GoalCapture::Suits { kind: GOAL_HEAL_UNIT, result: true, point: [0; 3] }))
    );
    // the clone: a new goal of the kind for the same target at its position now
    w.place(first, [1.0, 2.0, 3.0]);
    let copy = (w.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
        super::super::goal_dispatch::clone_goal(w.session.as_ref(), GOAL_HEAL_UNIT, goal, true, sim_world)
    });
    w.session().inspect(|world| {
        let record = world.goals().get(copy).unwrap();
        assert_eq!((record.kind, record.b1c), (GOAL_HEAL_UNIT, true));
    });
    assert_eq!(
        (w.session.as_ref() as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| heal_of_for(
            w.session.as_ref(),
            Some(copy),
            sim_world
        )),
        EeCombatHealGoal { location: bits([1.0, 2.0, 3.0]), target: first, saved: None, elapsed: 0 }
    );
    assert_eq!(w.refs(first), 2);
    // replace and save through the dispatch
    (w.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
        run(
            GoalAction::ReplaceUnit,
            Some(copy),
            GoalArgs::Replace { old: first, new: second, owner: None },
            &mut w,
            &mut p,
            sim_world,
        )
    });
    assert_eq!(
        (w.session.as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| heal_of_for(w.session.as_ref(), Some(copy), sim_world))
            .target,
        second
    );
    assert_eq!(
        (w.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| run(GoalAction::Save, Some(copy), GoalArgs::None, &mut w, &mut p, sim_world))
            .0,
        0
    );
    assert_eq!(w.file.fields[1], Field::U32(0x0200_0042));
    // work goes to the body (no store records: the target's command is none, nothing healed)
    (w.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
        run(
            GoalAction::Work,
            Some(copy),
            GoalArgs::Unit(crate::ids::UnitHandle::from_raw(0x300)),
            &mut w,
            &mut p,
            sim_world,
        )
    });
    assert_eq!(
        w.capture,
        Some((
            w.log.len(),
            crate::ids::UnitHandle::from_raw(0x300),
            second,
            GoalCapture::HealWork {
                elapsed: (w.session.as_ref() as &dyn crate::world::game_hooks::GameWorld)
                    .update(|sim_world| heal_of_for(w.session.as_ref(), Some(copy), sim_world))
                    .elapsed
            }
        ))
    );
    (w.session.as_ref() as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
        put(
            w.session.as_ref(),
            Some(copy),
            EeCombatHealGoal {
                target: None,
                saved: NonZeroU32::new(0x77),
                ..heal_of_for(w.session.as_ref(), Some(copy), sim_world)
            },
            sim_world,
        )
    });
    assert_eq!(
        (w.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| run(GoalAction::Repair, Some(copy), GoalArgs::None, &mut w, &mut p, sim_world))
            .0,
        3
    );
    // the destructor: the effect released, the record gone
    (w.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| run(GoalAction::Destroy, goal, GoalArgs::None, &mut w, &mut p, sim_world));
    (w.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| run(GoalAction::Destroy, Some(copy), GoalArgs::None, &mut w, &mut p, sim_world));
    assert_eq!(w.unit(first).released, 1);
    assert_eq!(
        (
            (w.session.as_ref() as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| has_heal_state(
                w.session.as_ref(),
                goal,
                sim_world
            )),
            (w.session.as_ref() as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| has_heal_state(
                w.session.as_ref(),
                Some(copy),
                sim_world
            ))
        ),
        (false, false)
    );
}

#[test]
fn a_debug_text_without_a_target_and_the_load_kind() {
    let sim_world = &mut crate::World::new();
    let mut w = World::default();
    let goal = w.new_goal();
    let mut p = [0.0f32; 3];
    body(GoalAction::HealNewEmpty, GOAL_HEAL_UNIT, goal, GoalArgs::None, &mut p, &mut w, &mut |_| {}, sim_world);
    assert_eq!(heal_of_for(w.session.as_ref(), goal, sim_world), EeCombatHealGoal::default());
    assert_eq!(run(GoalAction::DebugText, goal, GoalArgs::None, &mut w, &mut p, sim_world).1, "Heal\n");
    assert_eq!(
        run(GoalAction::Dump, goal, GoalArgs::None, &mut w, &mut p, sim_world).1,
        "OUT OF SYNCH DUMP:  EEUGHealUnit - Healee unit id is #ffffffff\n\
         OUT OF SYNCH DUMP:  EEUGHealUnit - Elasped Time in Milliseconds 0\n"
    );
    assert_eq!(
        run(GoalAction::DebugLine, goal, GoalArgs::None, &mut w, &mut p, sim_world).1,
        "loc 0.00,0.00,0.00: auto(0)"
    );
    // the carrier landing's SetLocation
    put(
        w.session.as_ref(),
        goal,
        EeCombatHealGoal { location: [1.0f32.to_bits(), 0, 0], ..heal_of_for(w.session.as_ref(), goal, sim_world) },
        sim_world,
    );
    assert_eq!(
        run(GoalAction::DebugLine, goal, GoalArgs::None, &mut w, &mut p, sim_world).1,
        "loc 1.00,0.00,0.00: auto(0)"
    );
    let out = heal_of_for(w.session.as_ref(), goal, sim_world);
    assert_eq!(out.location[0], 1.0f32.to_bits());
    crate::combat::goal_objects::goal_drop(w.session.as_ref(), goal, sim_world);
}

fn save(h: &mut impl GoalHost, goal: Option<GoalId>, sim_world: &crate::World) -> i32 {
    let snapshot = read_goal(h.session(), goal, patient_in, sim_world);
    save_patient(h, snapshot, (0, 295))
}
fn load(h: &mut impl GoalHost, goal: Option<GoalId>, sim_world: &mut crate::World) -> i32 {
    let state = heal_of_for(h.session(), goal, sim_world);
    load_patient(h, goal, state, (0, 295), sim_world)
}
fn destroy(h: &mut impl GoalHost, goal: Option<GoalId>, sim_world: &mut crate::World) {
    let state = heal_of_for(h.session(), goal, sim_world);
    destroy_patient(h, goal, state, sim_world)
}

#[test]
fn patient_is_visible_during_last_release_and_keeps_the_reentrant_location() {
    use crate::combat::goal_objects::GoalPatch;
    let mut w = world();
    let [old, new] = w.actors;
    let goal = w.new_goal();
    (w.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| create(&mut w, goal, old, sim_world));
    let next = w.session().update(|world| {
        let key = world.units().id_of_handle(old).unwrap();
        assert_eq!(world.units_mut().release_holder(key), Some(1));
        let (_, next) = GoalPatch::ReplacePatient { goal, old, new }.prepare_in(world).expect("last holder");
        let mut observed = GoalRecord::in_world(world, goal).heal();
        assert_eq!(observed.target, old);
        observed.location = bits([42., 11., 3.]);
        observed.elapsed = 517;
        world.goals_mut().set_kind_state(goal, GoalKind::Heal(observed));
        next
    });
    assert_eq!(w.refs(new), 0);
    w.session().update(|sim_world| next.run(w.session(), sim_world));
    let state = w.session().update(|sim_world| heal_of_for(w.session(), goal, sim_world));
    assert_eq!((state.target, state.elapsed, state.location), (new, 0, bits([42., 11., 3.])));
    assert_eq!(w.refs(new), 1);
}

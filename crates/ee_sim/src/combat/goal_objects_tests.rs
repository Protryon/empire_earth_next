use super::*;
use crate::combat::goal_objects::test_file::Field;
use crate::combat::goal_objects::test_file::File;
use crate::ids::GoalId;
use crate::units::goal_obj::GoalFile;

#[derive(Debug, PartialEq)]
enum Event {
    Reach(Option<UnitHandle>, [i32; 2]),
    Location(Option<UnitHandle>),
    Tell(Option<UnitHandle>, [u32; 3]),
}

/// A mock world: a reachable flag, the unit's location, a file of float bits; every operation logged.
#[derive(Default)]
struct Mock {
    session: std::sync::Arc<crate::world::game_hooks::TestOwner>,
    reach: bool,
    join_on_reach: bool,
    location: [u32; 3],
    file: File<3>,
    log: Vec<Event>,
}

impl GoalHost for Mock {
    fn session(&self) -> &dyn crate::world::game_hooks::GameWorld {
        self.session.as_ref()
    }
    fn file(&mut self) -> impl GoalFile + '_ {
        &mut self.file
    }
    fn can_reach(&mut self, u: Option<UnitHandle>, tile: [i32; 2], _sim_world: &mut crate::World) -> bool {
        self.log.push(Event::Reach(u, tile));
        if self.join_on_reach {
            {
                let world = _sim_world;
                let group = world.groups_mut().alloc(Default::default());
                world.units_mut().get_by_handle_mut(u).unwrap().complex.mActiveGroup = Some(group);
            }
        }
        self.reach
    }
    fn location(&mut self, u: Option<UnitHandle>, _sim_world: &crate::World) -> [u32; 3] {
        self.log.push(Event::Location(u));
        self.location
    }
    fn tell_group(&mut self, u: Option<UnitHandle>, point: [u32; 3]) {
        self.log.push(Event::Tell(u, point));
    }
}

const GOAL: Option<GoalId> = Some(GoalId::fixture(0x5000));
const UNIT: Option<UnitHandle> = UnitHandle::from_raw(0x600);

#[test]
fn the_destination_is_the_unit_when_the_tile_is_reachable_else_the_target() {
    let sim_world = &mut crate::World::new();
    let mut h =
        Mock { reach: true, location: [1.0f32.to_bits(), 2.0f32.to_bits(), 0.5f32.to_bits()], ..Default::default() };
    ground_create(h.session.as_ref(), GOAL, [10.75, -3.25, 1.5], sim_world);
    let (out, capture) = ground_destination(&mut h, GOAL, UNIT, sim_world);
    assert!(matches!(capture.sample, GoalCapture::Destination { point, grouped: false, .. } if point == out));
    assert_eq!(out, h.location);
    // UMFloor of the target's x and y: 10 and -4
    assert_eq!(h.log, [Event::Reach(UNIT, [10, -4]), Event::Location(UNIT), Event::Tell(UNIT, h.location)]);
    h = Mock { session: h.session, ..Default::default() };
    let (out, capture) = ground_destination(&mut h, GOAL, UNIT, sim_world);
    assert!(matches!(capture.sample, GoalCapture::Destination { point, grouped: false, .. } if point == out));
    assert_eq!(out, bits([10.75, -3.25, 1.5]));
    assert_eq!(h.log, [Event::Reach(UNIT, [10, -4]), Event::Tell(UNIT, out)]);
    goal_drop(h.session.as_ref(), GOAL, sim_world);
}

#[test]
fn destination_capture_uses_group_membership_after_reachability_returns() {
    let mut h = Mock { join_on_reach: true, ..Default::default() };
    let unit = h.session().update(|world| {
        let mut actor = Box::new(crate::world::Unit::new(true));
        actor.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        world.units_mut().insert(actor, true).1
    });
    ((h.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| ground_create(h.session(), GOAL, [4., 5., 0.], sim_world)));
    let (out, capture) = (h.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| ground_destination(&mut h, GOAL, UnitHandle::from_u64(unit), sim_world));
    assert!(matches!(capture.sample, GoalCapture::Destination { point, grouped: true, .. } if point == out));
}

#[test]
fn matching_handles_are_isolated_across_combat_sessions() {
    let first = Mock::default();
    let second = Mock::default();
    ground_create(first.session(), GOAL, [1., 2., 3.], &mut first.session.0.lock().unwrap());
    ground_create(second.session(), GOAL, [4., 5., 6.], &mut second.session.0.lock().unwrap());
    assert_eq!(ground_of_for(first.session(), GOAL, &first.session.0.lock().unwrap()).target, bits([1., 2., 3.]));
    goal_drop(first.session(), GOAL, &mut first.session.0.lock().unwrap());
    assert_eq!(ground_of_for(second.session(), GOAL, &second.session.0.lock().unwrap()).target, bits([4., 5., 6.]));
}

#[test]
fn the_checksum_sums_the_raw_bits() {
    let sim_world = &mut crate::World::new();
    let h = Mock::default();
    let goal = Some(GoalId::fixture(0x5001));
    ground_create(h.session.as_ref(), goal, [-1.0, 2.0, 3.0], sim_world);
    let want = ((-1.0f32).to_bits() as i32).wrapping_add(2.0f32.to_bits() as i32).wrapping_add(3.0f32.to_bits() as i32);
    assert_eq!(ground_of_for(h.session.as_ref(), goal, sim_world).checksum(), want);
    goal_drop(h.session.as_ref(), goal, sim_world);
    assert_eq!(ground_of_for(h.session.as_ref(), goal, sim_world).checksum(), 0, "no record: 0, 0, 0");
}

#[test]
fn save_and_load_round_trip_and_stop_at_the_first_error() {
    let sim_world = &mut crate::World::new();
    let goal = Some(GoalId::fixture(0x5002));
    let mut h = Mock::default();
    ground_create(h.session.as_ref(), goal, [4.0, 5.0, 6.0], sim_world);
    assert_eq!(ground_save(&mut h, goal, sim_world), 0);
    assert_eq!(h.file.fields, bits([4.0, 5.0, 6.0]).map(Field::Float));
    let other = Some(GoalId::fixture(0x5003));
    ground_create(h.session.as_ref(), other, [0.0, 0.0, 0.0], sim_world);
    assert_eq!(ground_load(&mut h, other, sim_world), 0);
    let p = ground_target_point_for(h.session.as_ref(), other, sim_world);
    let t = [p.x, p.y, p.z];
    assert_eq!(t, [4.0, 5.0, 6.0]);
    // a failed second write: one coordinate written, the error answered
    h.file = Default::default();
    h.file.fail_at = Some(1);
    assert_eq!(ground_save(&mut h, goal, sim_world), 3);
    assert_eq!(h.file.fields.len(), 1);
    // a failed second read: the first coordinate read is kept, the rest as before
    h.file = Default::default();
    h.file.fields = bits([7.0, 8.0, 9.0]).map(Field::Float).to_vec();
    h.file.fail_at = Some(1);
    assert_eq!(ground_load(&mut h, other, sim_world), 3);
    let p = ground_target_point_for(h.session.as_ref(), other, sim_world);
    let t = [p.x, p.y, p.z];
    assert_eq!(t, [7.0, 5.0, 6.0]);
    h.file.closed = true;
    assert_eq!(ground_load(&mut h, other, sim_world), 4);
    assert_eq!(ground_save(&mut h, goal, sim_world), 4);
    assert_eq!(ground_of_for(h.session.as_ref(), other, sim_world).target, bits(t));
    goal_drop(h.session.as_ref(), goal, sim_world);
    goal_drop(h.session.as_ref(), other, sim_world);
}

#[test]
fn goal_reads_follow_the_live_complex_parent_and_default_for_stale_handles() {
    let mut host = Mock::default();
    let (key, parent, part) = host.session().update(|w| {
        let (key, parent) = w.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
        let mut part = Box::new(crate::world::Unit::new(false));
        part.rts.mUnitID = 91;
        part.rts.mTileX = -2;
        part.rts.mTileY = 7;
        part.unit.mComplexUnit = Some(key);
        let (_, part) = w.units_mut().insert(part, false);
        w.unit_ids.register(91, crate::ids::UnitHandle::from_u64(part));
        assert!(w.unit_ids.unregister(91, crate::ids::UnitHandle::from_u64(part)));
        (key, parent, part)
    });
    let before = host.session().inspect(|w| w.units().holders(key).unwrap());
    assert_eq!(host.session().inspect(|w| crate::units::ffi::UnitLookup::Live.resolve_in(w, 91)), None);
    use crate::combat::goal_heal::{heal_of_for, repair, EeCombatHealGoal};
    let goal = Some(GoalId::fixture(0x71000));
    let saved = GoalKind::Heal(EeCombatHealGoal { saved: std::num::NonZeroU32::new(91), ..Default::default() });
    host.session().update(|sim_world| set_goal_kind_for(host.session(), goal, saved.clone(), sim_world));
    assert_eq!(
        ((host.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| repair(&mut host, goal, sim_world))),
        0
    );
    assert_eq!(
        host.session().update(|sim_world| heal_of_for(host.session(), goal, sim_world)).target,
        UnitHandle::from_u64(parent)
    );
    assert_eq!(host.session().inspect(|w| w.units().holders(key)), Some(before + 1));
    assert_eq!(
        host.session().inspect(|w| rec::complex_of(w, UnitHandle::from_u64(part))),
        UnitHandle::from_u64(parent)
    );
    assert_eq!(host.session().inspect(|w| super::super::goal_attack::tile(w, UnitHandle::from_u64(part))), [-2, 7]);
    host.session().update(|w| {
        w.units_mut().remove(key).unwrap();
        w.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    });
    assert_eq!(host.session().inspect(|w| rec::complex_of(w, UnitHandle::from_u64(part))), None);
    host.session().update(|sim_world| set_goal_kind_for(host.session(), goal, saved, sim_world));
    assert_eq!(
        ((host.session.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| repair(&mut host, goal, sim_world))),
        3
    );
    assert_eq!(host.session().update(|sim_world| heal_of_for(host.session(), goal, sim_world)).target, None);
}

#[test]
fn part_flags_follow_the_owning_world_and_reject_removed_links() {
    use crate::world::Unit;
    let mut w = crate::World::new();
    let (prev, _) = w.units_mut().insert(Box::new(Unit::new(true)), false);
    let (next, _) = w.units_mut().insert(Box::new(Unit::new(true)), false);
    let mut middle = Box::new(Unit::new(true));
    middle.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
    middle.complex.mNextPart = Some(next);
    middle.complex.mPreviousPart = Some(prev);
    let (_, handle) = w.units_mut().insert(middle, false);
    let flags = |world: &crate::World| linked_parts(world, world.units().get_by_handle(handle).unwrap());
    assert_eq!(flags(&w), 3);
    w.units_mut().remove(next).unwrap();
    assert_eq!(flags(&w), 2);
    w.units_mut().remove(prev).unwrap();
    assert_eq!(flags(&w), 0);
}

#[test]
fn goal_records_preserve_float_bits_signed_tiles_and_heal_status() {
    use crate::combat::capture_fold::Batch;
    fn check(sample: GoalCapture, expected: Batch, words: &[u32]) {
        sample.emit([0x01020304, 8], -4, |batch, bytes| {
            assert_eq!(batch, expected);
            assert_eq!(bytes, words.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<_>>());
        });
    }
    let point = [0x7fc0_0102, 0x8000_0000, 12];
    check(
        GoalCapture::Destination { kind: 2, grouped: true, point, tile: [-7, i32::MIN] },
        Batch::GoalObjects,
        &[1, 2, 0x01020304, 8, 1, 0x7fc0_0102, 0x8000_0000, 12, 0xfffffff9, 0x80000000],
    );
    check(
        GoalCapture::Suits { kind: 3, result: false, point },
        Batch::GoalObjects,
        &[2, 3, 0x01020304, 8, 0, 0x7fc0_0102, 0x8000_0000, 12, 0, 0],
    );
    check(GoalCapture::HealWork { elapsed: 100 }, Batch::Shots, &[6, 0x01020304, 8, 0xfffffffc, 100]);
}

#[test]
fn clearing_a_ground_body_preserves_the_base_goal() {
    let host = Mock::default();
    let goal = host.session().update(|w| {
        let key = w.goals_mut().alloc(3, false, 0);
        w.goals_mut().get_mut(key).unwrap().path_attempts = 4;
        Some(key)
    });
    host.session().update(|sim_world| ground_create(host.session(), goal, [1., 2., 3.], sim_world));
    assert_eq!(host.session().inspect(|world| crate::units::goal_obj::goal_path_attempts_in(world, goal)), 4);
    let actual = host.session().inspect(|w| GroundGoal::read(w, goal));
    assert_eq!(actual.target, bits([1., 2., 3.]));
    host.session().update(|sim_world| goal_drop(host.session(), goal, sim_world));
    assert_eq!(host.session().inspect(|world| crate::units::goal_obj::goal_path_attempts_in(world, goal)), 4);
    assert_eq!(
        host.session().update(|sim_world| ground_of_for(host.session(), goal, sim_world)),
        GroundGoal::default()
    );
}

fn ground_save(h: &mut impl GoalHost, goal: Option<GoalId>, sim_world: &crate::World) -> i32 {
    let target = ground_of_for(h.session(), goal, sim_world).target;
    save_ground(h, target)
}
fn ground_load(h: &mut impl GoalHost, goal: Option<GoalId>, sim_world: &mut crate::World) -> i32 {
    let target = ground_of_for(h.session(), goal, sim_world).target;
    load_ground(h, goal, target, sim_world)
}
fn ground_destination(
    h: &mut impl GoalHost,
    goal: Option<GoalId>,
    unit: Option<UnitHandle>,
    sim_world: &mut crate::World,
) -> ([u32; 3], GoalObservation) {
    let target = ground_of_for(h.session(), goal, sim_world).target;
    reserve_ground(h, goal, unit, target, sim_world)
}

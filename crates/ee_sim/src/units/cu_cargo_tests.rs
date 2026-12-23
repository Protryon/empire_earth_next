use super::*;
use crate::ids::{PlayerHandle, UnitHandle};

use crate::units::cu_records::{ClassField, Link, LinkedUnit, Query, Trace};
use std::collections::BTreeMap;

/// A recording host: each statement asked (op, a, b, c), its answer from `answers` keyed by (op, a) or
/// `sequences` (popped front first); the placement searches answer `placed`.
#[derive(Default)]
struct Mock {
    jit_at: Option<usize>,
    log: Vec<(Trace, u64, i64, i64)>,
    answers: BTreeMap<(Trace, u64), i64>,
    sequences: BTreeMap<(Trace, u64), Vec<i64>>,
    placements: Vec<Placement>,
    placed: bool,
}

impl Mock {
    fn answer(mut self, op: Trace, a: u64, value: i64) -> Self {
        self.answers.insert((op, a), value);
        self
    }
    fn sequence(mut self, op: Trace, a: u64, values: &[i64]) -> Self {
        self.sequences.insert((op, a), values.to_vec());
        self
    }
    fn count(&self, op: Trace) -> usize {
        self.log.iter().filter(|e| e.0 == op).count()
    }
    fn ops(&self) -> Vec<Trace> {
        self.log.iter().map(|e| e.0).collect()
    }
}

impl CuHost for Mock {
    fn post_jit(&mut self, _: ProductionNotice, _: &mut crate::World) {
        self.jit_at = Some(self.log.len());
    }

    fn record(
        &mut self,
        op: Trace,
        unit: Option<UnitHandle>,
        a: u64,
        b: i64,
        c: i64,
        _f: &mut [f32; 4],
        _sim_world: &crate::World,
    ) -> i64 {
        assert_eq!(unit, op.subject(UnitHandle::from_raw(1)));
        let unit = UnitHandle::opt_u64(unit);
        self.log.push((op, a, b, c));
        if let Some(values) = self.sequences.get_mut(&(op, a)) {
            if !values.is_empty() {
                return values.remove(0);
            }
        }
        *self.answers.get(&(op, a)).unwrap_or(&0)
    }
}

impl CuCargoHost for Mock {
    fn find_placement(&mut self, p: &Placement, m: &mut [[f32; 4]; 4], _sim_world: &crate::World) -> bool {
        assert_eq!(m[0][0], 1.0, "the search starts from the identity");
        self.placements.push(*p);
        self.placed
    }
}

#[test]
fn update_jit_releases_the_research_and_the_queue_from_the_back() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default()
        .answer(Trace::CurrentNode, 0, 40)
        .sequence(Trace::Read(Query::QueueSize), 0, &[2, 1, 0])
        .sequence(Trace::Read(Query::BackTech), 0, &[301, 300])
        .answer(Trace::ResearchNode, 0, 41)
        .answer(Trace::NodeUnitClass, 41, 5)
        .answer(Trace::Read(Query::LookupClass(0)), 0, 50)
        .answer(Trace::Read(Query::SelectedClass(None, ClassField::AiKind)), 50, 0x1b)
        .sequence(Trace::Read(Query::HeroesInProduction), 0, &[2, 2, 1, 1]);
    update_jit(&mut h, UnitHandle::from_raw(1), sim_world);
    // the current research is a technology (class index 0): allowed again, the JIT list told
    assert!(h.log.contains(&(Trace::SetNodeAllowed, 40, 1, 0)));
    let heroes: Vec<i64> = h.log.iter().filter(|e| e.0 == Trace::HeroesInProduction).map(|e| e.2).collect();
    assert_eq!(heroes, [1, 0]);
    assert_eq!(h.count(Trace::RefundTechnology), 2);
    assert_eq!(h.count(Trace::SetPopQueue), 2);
    assert_eq!(h.jit_at, Some(h.log.len()));
}

#[test]
fn remove_research_keeps_the_rest_in_order() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default()
        .sequence(Trace::Read(Query::QueueSize), 0, &[3, 2, 1, 0])
        .sequence(Trace::Read(Query::Technology(0)), 0, &[5, 7, 5])
        .sequence(Trace::Read(Query::FrontFlag), 0, &[0, 1, 0]);
    remove_research(&mut h, UnitHandle::from_raw(1), 5, 0, sim_world);
    // the first 5 removed, the second kept (not remove-all)
    let pushed: Vec<(i64, i64)> =
        h.log.iter().filter(|e| e.0 == Trace::SetAppendProduction).map(|e| (e.2, e.3)).collect();
    assert_eq!(pushed, [(7, 1), (5, 0)]);
    assert_eq!(h.count(Trace::RefundTechnology), 1);
    assert_eq!(h.count(Trace::IsLandBuilding), 0, "a removed entry ends it");
}

#[test]
fn replace_research_renames_or_drops_from_the_back() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default()
        .answer(Trace::Read(Query::Research), 0, 5)
        .answer(Trace::Read(Query::QueueSize), 0, 3)
        .sequence(Trace::Read(Query::Technology(0)), 0, &[5, 6, 5]);
    replace_research(&mut h, UnitHandle::from_raw(1), 5, 100000, sim_world);
    assert!(h.log.contains(&(Trace::SetProductionTime, 0, 0, 0)));
    let erased: Vec<i64> = h.log.iter().filter(|e| e.0 == Trace::SetRemoveProduction).map(|e| e.2).collect();
    assert_eq!(erased, [2, 0]);
}

#[test]
fn queue_research_pays_and_counts_a_hero_within_the_limit() {
    let sim_world = &mut crate::World::new();
    let base = || {
        Mock::default()
            .answer(Trace::ResearchNode, 0, 40)
            .answer(Trace::CanAfford, 40, 1)
            .answer(Trace::NodeAllowed, 40, 1)
            .answer(Trace::NodeUnitClass, 40, 5)
            .answer(Trace::Read(Query::LookupClass(0)), 0, 50)
            .answer(Trace::Read(Query::SelectedClass(None, ClassField::AiKind)), 50, 0x1b)
            .answer(Trace::Read(Query::HeroLimit), 0, 2)
    };
    let mut scenario = base().answer(Trace::ScenarioGame, 0, 1);
    queue_research(&mut scenario, UnitHandle::from_raw(1), 300, false, sim_world);
    assert_eq!(scenario.count(Trace::Pay), 1);
    assert_eq!(scenario.count(Trace::Read(Query::HeroLimit)), 0);
    assert_eq!(scenario.count(Trace::HeroCount), 0);
    let mut h = base().answer(Trace::HeroCount, 0, 2);
    queue_research(&mut h, UnitHandle::from_raw(1), 300, false, sim_world);
    assert_eq!(h.count(Trace::Pay), 0, "the hero limit is reached");
    let mut h = base().answer(Trace::HeroCount, 0, 1).answer(Trace::Read(Query::JitManufacturing), 0, 1);
    queue_research(&mut h, UnitHandle::from_raw(1), 300, true, sim_world);
    assert!(h.log.contains(&(Trace::SetPrependProduction, 0, 300, 1)));
    assert!(h.log.contains(&(Trace::HeroesInProduction, 0, 1, 0)));
    assert_eq!(h.count(Trace::Pay), 1);
    assert_eq!(h.count(Trace::SetNodeAllowed), 0, "a unit stays allowed");
}

#[test]
fn load_cargo_takes_a_living_unit_that_fits() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default().answer(Trace::Peer(Query::Class(ClassField::Weight)), 9, 3).answer(
        Trace::Read(Query::CargoRoom),
        0,
        2,
    );
    assert_eq!(load_cargo(&mut h, UnitHandle::from_raw(1), UnitHandle::from_raw(9), false, false, sim_world), 7);
    let mut h = Mock::default()
        .answer(Trace::Peer(Query::Class(ClassField::Weight)), 9, 3)
        .answer(Trace::Read(Query::CargoRoom), 0, 5)
        .answer(Trace::Peer(Query::HitPoints), 9, 10)
        .answer(Trace::OffMapInfo, 9, 70)
        .answer(Trace::IsTransport, 0, 1)
        .answer(Trace::Read(Query::Class(ClassField::UnitType)), 0, 0x2a0);
    assert_eq!(load_cargo(&mut h, UnitHandle::from_raw(1), UnitHandle::from_raw(9), false, true, sim_world), 0);
    assert!(h.log.contains(&(Trace::SetCargoRoom, 0, 2, 0)));
    assert!(h.log.contains(&(Trace::SetOffMapReason, 70, 6, 0)), "a fortress' reason");
    assert!(h.log.contains(&(Trace::CargoAdded, 9, 1, 0)));
    assert_eq!(h.count(Trace::ReferenceUnit), 1);
}

#[test]
fn garrison_and_kill_cargo_count_the_dead() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default()
        .answer(Trace::Peer(Query::Class(ClassField::Weight)), 9, 1)
        .answer(Trace::Read(Query::Class(ClassField::GarrisonCapacity)), 0, 4)
        .answer(Trace::UnitDeadStatistic, 9, 2);
    assert!(garrison_unit(&mut h, UnitHandle::from_raw(1), UnitHandle::from_raw(9), sim_world));
    assert!(h.log.contains(&(Trace::LowerStatistics, 0, 2, 0)));
    let mut h = Mock::default()
        .sequence(Trace::Read(Query::CargoCount), 0, &[1, 1, 0])
        .answer(Trace::Linked(LinkedUnit::Cargo(0)), 0, 9)
        .answer(Trace::Peer(Query::Class(ClassField::Category)), 9, 2);
    kill_cargo(&mut h, UnitHandle::from_raw(1), sim_world);
    assert!(h.log.contains(&(Trace::KillUnit, 9, 0, 0)));
    assert!(h.log.contains(&(Trace::UnitStatsReset, 9, 1, 0)));
}

#[test]
fn passenger_deaths_count_the_previous_owner_and_follow_the_live_tail() {
    let mut world = crate::World::new();
    let slot = crate::ids::PlayerId::new(1).unwrap();
    world.set_player(slot, Box::default());
    let (key, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    let (first, passenger) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    let (second, replacement) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    for id in [key, first, second] {
        world.units_mut().get_mut(id).unwrap().rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
    }
    world.units_mut().get_mut(first).unwrap().rts.mPlayer = Some(slot);
    assert_eq!(CargoLoss::Passengers { killed: None }.advance(UnitStep::for_tick(&mut world, unit)), None);
    world.units_mut().get_mut(key).unwrap().complex.mCargo.push(Some(first));
    let start = CargoLoss::Passengers { killed: None };
    assert_eq!(start.advance(UnitStep::for_tick(&mut world, unit)), Some(UnitHandle::from_u64(passenger)));
    world.units_mut().get_mut(key).unwrap().complex.mCargo[0] = Some(second);
    let resume = CargoLoss::Passengers { killed: Some(UnitHandle::from_u64(passenger)) };
    assert_eq!(resume.advance(UnitStep::for_tick(&mut world, unit)), Some(UnitHandle::from_u64(replacement)));
    assert_eq!(world.player(slot).unwrap().stats_store.last(4), 1);
    assert_eq!(
        CargoLoss::Garrison(UnitHandle::from_u64(passenger)).advance(UnitStep::for_tick(&mut world, unit)),
        None
    );
    assert_eq!(world.player(slot).unwrap().stats_store.last(4), 1);
}

#[test]
fn carrier_death_resumes_after_contacts_and_kills_before_clearing_the_garrison() {
    use crate::units::cu_world::{ReleasePause, UnitRelease};
    use std::ops::ControlFlow::{Break, Continue};
    let mut world = crate::World::new();
    let mut add = || world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    let (key, unit) = add();
    let (_, peer) = add();
    let (passenger, cargo) = add();
    let u = world.units_mut().get_mut(key).unwrap();
    u.complex.mGarrisonCount = 3;
    u.add_contact_head(UnitHandle::from_u64(peer).unwrap());
    let mut pass = UnitRelease::Death;
    let Continue(ReleasePause::Last(_, last)) = pass.advance(UnitStep::for_tick(&mut world, unit), &[]) else {
        panic!("the last contact must be released before inspecting cargo");
    };
    assert_eq!(last.unit, UnitHandle::from_u64(peer));
    // The contact destructor loads a passenger and leaves a pending output.
    world.units_mut().get_mut(key).unwrap().complex.mCargo.push(Some(passenger));
    world.request_replant(7);
    assert!(matches!(pass.advance(UnitStep::for_tick(&mut world, unit), &[]), Continue(ReleasePause::Commit)));
    world.take_outputs().unwrap();
    let Continue(ReleasePause::Kill(target)) = pass.advance(UnitStep::for_tick(&mut world, unit), &[]) else {
        panic!("new passenger was skipped");
    };
    assert_eq!(target, UnitHandle::from_u64(cargo));
    let cx = &mut world.units_mut().get_mut(key).unwrap().complex;
    assert_eq!(cx.mGarrisonCount, 3);
    cx.mCargo.clear();
    assert!(matches!(pass.advance(UnitStep::for_tick(&mut world, unit), &[]), Break(false)));
    assert_eq!(world.units().get(key).unwrap().complex.mGarrisonCount, 0);

    // A combat shot can instead request cargo loss on a surviving carrier.
    world.units_mut().get_mut(key).unwrap().complex.mGarrisonCount = 2;
    let mut loss = UnitRelease::Cargo { loss: CargoLoss::Passengers { killed: None }, dying: false };
    assert!(matches!(loss.advance(UnitStep::for_tick(&mut world, unit), &[]), Break(false)));
    assert_eq!(world.units().get(key).unwrap().complex.mGarrisonCount, 2);
}

#[test]
fn release_and_replace_cargo() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default().answer(Trace::Read(Query::CargoCount), 0, 2).sequence(
        Trace::Linked(LinkedUnit::Cargo(0)),
        0,
        &[8, 9, 9],
    );
    release_cargo(&mut h, UnitHandle::from_raw(1), UnitHandle::from_raw(9), sim_world);
    assert!(h.log.contains(&(Trace::UnloadCargo, 9, 0, 0)));
    assert_eq!(h.ops().last(), Some(&Trace::PeerLink(Link::Container)));
    let mut h = Mock::default()
        .answer(Trace::Read(Query::CargoCount), 0, 1)
        .answer(Trace::Linked(LinkedUnit::Cargo(0)), 0, 8)
        .answer(Trace::Peer(Query::Class(ClassField::Weight)), 8, 2)
        .answer(Trace::Peer(Query::Class(ClassField::Weight)), 7, 5);
    replace_cargo(&mut h, UnitHandle::from_raw(1), UnitHandle::from_raw(8), UnitHandle::from_raw(7), sim_world);
    assert!(h.log.contains(&(Trace::Link(Link::CargoAt(0)), 7, 0, 0)));
    let rooms: Vec<i64> = h.log.iter().filter(|e| e.0 == Trace::SetCargoRoom).map(|e| e.2).collect();
    assert_eq!(rooms, [2, -3, 0]);
}

#[test]
fn unloading_at_a_tile_searches_each_cargo_from_the_back() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock { placed: true, ..Default::default() }
        .answer(Trace::Read(Query::CargoCount), 0, 2)
        .sequence(Trace::Read(Query::Class(ClassField::UnitType)), 0, &[UNIT_TYPE_TELEPORTER, 0])
        .answer(Trace::Linked(LinkedUnit::Cargo(0)), 0, 9)
        .answer(Trace::Peer(Query::HitPoints), 9, 3)
        .answer(Trace::ReadFloat(FloatField::Range), 0, i64::from(2.5f32.to_bits()));
    unload_cargo_at_tile(&mut h, UnitHandle::from_raw(1), 10, 11, true, sim_world);
    assert_eq!(h.placements.len(), 2);
    assert_eq!(h.placements[0].rings, 2, "2.5 rounds to even");
    assert!(h.placements[0].corners && h.placements[0].include_center);
    let unloaded: Vec<i64> = h.log.iter().filter(|e| e.0 == Trace::UnloadCargoAt).map(|e| e.2).collect();
    assert_eq!(unloaded, [1, 0]);
    let calls: Vec<_> =
        h.log.iter().filter(|e| matches!(e.0, Trace::UnloadCargoAt | Trace::TeleportInEffect)).map(|e| e.0).collect();
    assert_eq!(calls, [Trace::UnloadCargoAt, Trace::TeleportInEffect, Trace::UnloadCargoAt]);
    assert!(h.log.contains(&(Trace::AddEvent, 0, -1, 0)), "still aboard: the event");
}

#[test]
fn immediate_unload_selects_the_last_matching_live_slot() {
    let mut world = crate::World::new();
    let (carrier, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    let (cargo, passenger) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    let hold = &mut world.units_mut().get_mut(carrier).unwrap().complex;
    hold.mCargo = vec![Some(cargo), None, Some(cargo)];
    let selected = Passenger::aboard(&world, UnitHandle::from_u64(unit), UnitHandle::from_u64(passenger)).unwrap();
    assert_eq!((selected.index, selected.cargo), (2, UnitHandle::from_u64(passenger)));
    world.units_mut().remove(cargo).unwrap();
    assert!(Passenger::aboard(&world, UnitHandle::from_u64(unit), UnitHandle::from_u64(passenger)).is_none());
}

#[test]
fn unloading_now_needs_the_cargo_aboard() {
    let sim_world = &mut crate::World::new();
    let mut h =
        Mock::default().answer(Trace::Read(Query::CargoCount), 0, 1).answer(Trace::Linked(LinkedUnit::Cargo(0)), 0, 8);
    assert!(!unload_cargo_now(&mut h, UnitHandle::from_raw(1), UnitHandle::from_raw(9), sim_world));
    let mut h =
        Mock::default().answer(Trace::Read(Query::CargoCount), 0, 1).answer(Trace::Linked(LinkedUnit::Cargo(0)), 0, 9);
    assert!(
        unload_cargo_now(&mut h, UnitHandle::from_raw(1), UnitHandle::from_raw(9), sim_world),
        "a dead cargo is released"
    );
    assert!(h.log.contains(&(Trace::ReleaseCargo, 9, 0, 0)));
}

#[test]
fn unload_cargo_at_answers_a_still_referenced_cargo() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default()
        .answer(Trace::Linked(LinkedUnit::Cargo(0)), 0, 9)
        .answer(Trace::Peer(Query::HitPoints), 9, 3)
        .answer(Trace::Peer(Query::TileX), 9, 4)
        .answer(Trace::UnloadCargo, 9, 1);
    let m = [[0.0f32; 4]; 4];
    assert_eq!(unload_cargo_at(&mut h, UnitHandle::from_raw(1), 0, &m, sim_world), UnitHandle::from_raw(9));
    assert!(h.log.contains(&(Trace::ActivateUnit, 9, 0, 0)));
    assert!(h.log.contains(&(Trace::UnitStartAction, 9, 5000, 0)));
    assert_eq!(h.count(Trace::PeerLink(Link::Container)), 1);
}

#[test]
fn aircraft_unload_assigns_the_queried_planet_before_activation() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default()
        .answer(Trace::Linked(LinkedUnit::Cargo(0)), 0, 9)
        .answer(Trace::Peer(Query::HitPoints), 9, 3)
        .answer(Trace::Peer(Query::Class(ClassField::Domains)), 9, MOVEMENT_AIR)
        .answer(Trace::LandContinent, 9, 0x1_0007);
    unload_cargo_at(&mut h, UnitHandle::from_raw(1), 0, &identity(), sim_world);
    let trace = h
        .log
        .iter()
        .copied()
        .filter(|e| matches!(e.0, Trace::LandContinent | Trace::UnitSetPlanet | Trace::ActivateUnit))
        .collect::<Vec<_>>();
    assert_eq!(
        trace,
        [(Trace::LandContinent, 9, 0, 0), (Trace::UnitSetPlanet, 9, 7, 0), (Trace::ActivateUnit, 9, 0, 0)]
    );
}

#[test]
fn shift_build_follows_the_actor_link_and_repair_reuses_its_holder() {
    let mut world = crate::World::new();
    let (actor, handle) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    let (linked, worker) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    world.units_mut().get_mut(actor).unwrap().unit.mComplexUnit = Some(linked);
    world.unit_ids.register(10, UnitHandle::from_u64(handle));
    let mut site = |id| {
        let (key, handle) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
        world.unit_ids.register(id, UnitHandle::from_u64(handle));
        (key, handle)
    };
    let (first, _) = site(11);
    let (second, target) = site(12);
    let holders = world.units().holders(second).unwrap();
    for id in [11, 12, 12] {
        let order = BuildOrder::Linked { part: 10, target: id };
        assert!(order.issue(&mut world, BuildAction::Append).is_none());
    }
    let repair = BuildOrder::Direct { unit: UnitHandle::from_u64(worker), target: UnitHandle::from_u64(target) };
    let pending = repair.issue(&mut world, BuildAction::Repair).unwrap();
    assert_eq!((pending.worker, pending.target), (UnitHandle::from_u64(worker), UnitHandle::from_u64(target)));
    assert!(matches!(pending.finished, Some((_, None))));
    {
        let queue = &world.units().get(linked).unwrap().complex;
        assert_eq!(queue.mCitizenBuildQueue, [Some(first), Some(second)]);
        assert!(queue.mHasShiftQueuedBuild);
        assert!(world.units().get(actor).unwrap().complex.mCitizenBuildQueue.is_empty());
    }
    assert!(repair.issue(&mut world, BuildAction::Prioritize).is_none());
    {
        let queue = &world.units().get(linked).unwrap().complex;
        assert_eq!(queue.mCitizenBuildQueue, [Some(second), Some(first)]);
        assert!(!queue.mHasShiftQueuedBuild);
        assert_eq!(world.units().holders(second), Some(holders + 1));
    }
    // A farm assignment uses the named unit even when it has a complex
    // link. It must not set the group command's shift flag.
    let farm = BuildOrder::Live { unit: 10, target: 12 };
    for _ in 0..2 {
        assert!(farm.issue(&mut world, BuildAction::Append).is_none());
    }
    {
        let queue = &world.units().get(actor).unwrap().complex;
        assert_eq!(queue.mCitizenBuildQueue, [Some(second)]);
        assert!(!queue.mHasShiftQueuedBuild);
        assert_eq!(world.units().holders(second), Some(holders + 2));
    }
}

#[test]
fn repair_saves_the_interrupted_target_before_refreshing_live_goal_links() {
    use crate::units::{
        build::{Build, GOAL_BUILD_REPAIR},
        goals::EeUnitsGoalQueue,
        rust_goal::Held,
    };
    for deferred in [false, true] {
        let mut world = crate::World::new();
        let mut add = || world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
        let (worker, unit) = add();
        let (old, interrupted) = add();
        let (_, target) = add();
        let goals = world.goals_mut();
        let linked = goals.alloc(GOAL_BUILD_REPAIR, false, 0);
        let current = goals.alloc(GOAL_BUILD_REPAIR, false, 0);
        goals.get_mut(linked).unwrap().state = crate::world::GoalKind::Build(Build {
            target: Held::Object(UnitHandle::from_u64(interrupted).unwrap()),
            ..Build::empty()
        });
        let record = world.units_mut().get_mut(worker).unwrap();
        record.complex.mGoalState = Some(linked);
        record.push_owned_goal_queue(Box::new(EeUnitsGoalQueue {
            unit: UnitHandle::from_u64(unit),
            goals: vec![Some(current)],
            ..Default::default()
        }));
        let order = BuildOrder::Direct { unit: UnitHandle::from_u64(unit), target: UnitHandle::from_u64(target) };
        if deferred {
            world.request_replant(7);
        }
        let mut pending = order.prepare(UnitStep::for_tick(&mut world, unit), BuildAction::Repair).unwrap();
        if deferred {
            assert!(pending.finished.is_none());
            assert_eq!(world.units().get(worker).unwrap().complex.mGoalState, Some(linked));
            world.take_outputs().unwrap();
            pending = order.prepare(UnitStep::for_tick(&mut world, unit), BuildAction::AfterDelivery).unwrap();
        }
        assert!(matches!(pending.finished, Some((_, None))));
        let cx = &world.units().get(worker).unwrap().complex;
        assert_eq!(cx.mGoalState, Some(current));
        assert_eq!(cx.mActiveGoal, Some(current));
        assert_eq!(cx.mCitizenBuildQueue, [Some(old)]);
        assert_eq!(world.units().holders(old), Some(2));
    }
}

#[test]
fn order_repair_puts_the_target_first() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default().answer(Trace::GoalIsBuild, 0, 1).answer(Trace::BuildGoalTarget, 0, 79);
    order_repair(&mut h, UnitHandle::from_raw(1), UnitHandle::from_raw(9), sim_world);
    assert!(h.log.contains(&(Trace::ReferenceOther, 79, 0, 0)));
    let ops = h.ops();
    assert!(
        ops.iter().position(|&step| step == Trace::ReferenceOther).unwrap()
            < ops.iter().position(|&step| step == Trace::DropFinishedGoals).unwrap()
    );
    let mut h = Mock::default().answer(Trace::Read(Query::BuildQueueIndex(None)), 9, 2);
    order_repair(&mut h, UnitHandle::from_raw(1), UnitHandle::from_raw(9), sim_world);
    assert!(h.log.contains(&(Trace::SetRemoveTarget, 0, 2, 0)));
    assert_eq!(h.count(Trace::ReferenceOther), 0, "a queued target is referenced already");
    assert_eq!(h.ops().last(), Some(&Trace::SetClearShiftQueued));
    let mut h = Mock::default().answer(Trace::Read(Query::BuildQueueIndex(None)), 9, -1).answer(
        Trace::Read(Query::ContactMissing(None)),
        9,
        1,
    );
    add_build_target(&mut h, UnitHandle::from_raw(1), UnitHandle::from_raw(9), sim_world);
    add_contact(&mut h, UnitHandle::from_raw(1), UnitHandle::from_raw(9), sim_world);
    assert_eq!(h.count(Trace::ReferenceOther), 2);
}

#[test]
fn unload_message_rechecks_the_class_and_remaining_cargo() {
    use crate::units::cu_records::RecordQuery;
    let mut world = crate::World::new();
    let class = crate::ids::ClassId::new(1);
    let mut item = crate::world::UnitClass::new();
    item.fields.mCategory = crate::unit_ids::EEUnitCategory::kUnitCategoryLandTransport as u32;
    world.unit_classes_mut().insert(class, item);
    let mut carrier = Box::new(crate::world::Unit::new(true));
    carrier.unit.mUnitClass = Some(class);
    carrier.complex.mCargo.push(None);
    let (key, unit) = world.units_mut().insert(carrier, true);
    let failure = UnloadFailure { transport: true };
    assert_eq!(failure.resolve(&world, UnitHandle::from_u64(unit)), Some(0x7c38));
    assert_eq!(UnloadFailure { transport: false }.resolve(&world, UnitHandle::from_u64(unit)), Some(-1));
    world.units_mut().get_mut(key).unwrap().unit.mUnitClass = None;
    assert_eq!(failure.resolve(&world, UnitHandle::from_u64(unit)), Some(0));
    world.units_mut().get_mut(key).unwrap().complex.mCargo.clear();
    assert_eq!(failure.resolve(&world, UnitHandle::from_u64(unit)), None);
}

#[test]
fn unload_uses_the_last_matching_passenger_and_rechecks_live_links() {
    use crate::units::cu_records::RecordQuery;
    let mut world = crate::World::new();
    let class = crate::ids::ClassId::new(1);
    let mut item = crate::world::UnitClass::new();
    item.fields.mCategory = crate::unit_ids::EEUnitCategory::kUnitCategoryLandTransport as u32;
    let transport = world.unit_classes_mut().insert(class, item);
    let (id, passenger) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    world.units_mut().get_mut(id).unwrap().unit.mComplexUnit = Some(id);
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.unit.mUnitClass = Some(class);
    unit.complex.mCargo = vec![Some(id), None, Some(id)];
    let (_, carrier) = world.units_mut().insert(unit, true);
    assert_eq!(
        CargoIndex::First(UnitHandle::from_u64(passenger)).resolve(&world, UnitHandle::from_u64(carrier)),
        Some(0)
    );
    assert_eq!(
        CargoIndex::Last(UnitHandle::from_u64(passenger)).resolve(&world, UnitHandle::from_u64(carrier)),
        Some(2)
    );
    let found =
        UnloadSlot::LastMatch(UnitHandle::from_u64(passenger)).resolve(&world, UnitHandle::from_u64(carrier)).unwrap();
    assert_eq!(found.index, 2);
    assert_eq!(found.check, Some(RoomCheck { class: Some(transport), complex: UnitHandle::from_u64(passenger) }));
    world.units_mut().remove(id).unwrap();
    assert!(UnloadSlot::LastMatch(UnitHandle::from_u64(passenger))
        .resolve(&world, UnitHandle::from_u64(carrier))
        .is_none());
    let slot = UnloadSlot::At(0).resolve(&world, UnitHandle::from_u64(carrier)).unwrap();
    assert_eq!(slot.cargo, None);
    assert_eq!(slot.check.unwrap().complex, None);
}

#[test]
fn production_tail_reads_the_current_entry_and_handles_a_retired_unit() {
    use crate::units::cu_records::{production_entry, RecordQuery};
    let mut world = crate::World::new();
    let mut u = Box::new(crate::world::Unit::new(true));
    u.complex.mBuildQueue.push(production_entry(-77, 0));
    let (_, handle) = world.units_mut().insert(u, false);
    assert!(matches!(QueueTail { changed: true }.resolve(&world, UnitHandle::from_u64(handle)), Tail::Technology(-77)));
    Change::Field(Field::PopQueue).apply(&mut world, UnitHandle::from_u64(handle));
    assert!(matches!(QueueTail { changed: true }.resolve(&world, UnitHandle::from_u64(handle)), Tail::Empty(Some(_))));
    world.shared.begin_shutdown();
    assert!(matches!(QueueTail { changed: true }.resolve(&world, UnitHandle::from_u64(handle)), Tail::Empty(None)));
    assert!(matches!(QueueTail { changed: true }.resolve(&world, None), Tail::Empty(_)));
}

#[test]
fn queued_orders_are_refetched_after_refund_and_restored_in_order() {
    use super::super::step::UnitStep;
    use crate::units::cu_records::production_entry;
    let mut world = crate::World::new();
    let (id, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    assert_eq!(UnitStep::new(&mut world, unit, false).take_order(), None);
    UnitStep::new(&mut world, unit, false).restore_orders(vec![(-5, -1), (7, 0), (7, 3), (-5, 0)]);
    assert_eq!(UnitStep::new(&mut world, unit, false).take_order(), Some((-5, 1)));
    world.units_mut().get_mut(id).unwrap().complex.mBuildQueue.insert(0, production_entry(13, 0));
    assert_eq!(UnitStep::new(&mut world, unit, false).take_order(), Some((13, 0)));
    UnitStep::new(&mut world, unit, false).replace_orders(7, -8);
    assert_eq!(UnitStep::new(&mut world, unit, false).take_order(), Some((-8, 0)));
    UnitStep::new(&mut world, unit, false).replace_orders(-8, TECH_NONE as i32);
    assert_eq!(UnitStep::new(&mut world, unit, false).take_order(), Some((-5, 0)));
    assert_eq!(UnitStep::new(&mut world, unit, false).take_order(), None);
}

#[test]
fn a_hero_slot_tracks_only_the_current_owner_and_a_live_hero_class() {
    use crate::units::step::UnitStep;
    let mut world = crate::World::new();
    let player = crate::ids::PlayerId::new(2).unwrap();
    let mut owner = Box::new(crate::world::Player::new());
    owner.rts.mPlayerID = 2;
    world.set_player(player, owner);
    let mut source = Box::new(crate::world::Unit::new(true));
    source.rts.mPlayer = Some(player);
    let (_, handle) = world.units_mut().insert(source, true);
    let mut class = crate::world::UnitClass::new();
    class.fields.mAIKind = AI_KIND_HERO as u32;
    world.unit_classes_mut().insert(crate::ids::ClassId::new(3), class);
    let mut change = |op: HeroSlot, index| {
        op.apply_in(&mut UnitStep::new(&mut world, handle, false), HeroClass(index));
        world.player(player).unwrap().fields.mNumHeroesInProduction
    };
    assert_eq!(change(HeroSlot::Reserve, 65539), 0);
    assert_eq!(change(HeroSlot::Reserve, 3), 1);
    assert_eq!(change(HeroSlot::Release, 4), 1);
    assert_eq!(change(HeroSlot::Release, 3), 0);
    assert_eq!(change(HeroSlot::Release, 3), 0);
    assert_eq!(HeroSlot::Reserve.next(i32::MAX), Some(i32::MIN));
}

#[test]
fn queue_filter_leaves_the_suffix_visible_at_each_refund() {
    use crate::units::step::UnitStep;
    let mut world = crate::World::new();
    let (id, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    let mut kept = Vec::new();
    UnitStep::new(&mut world, unit, false).restore_orders(vec![(11, 1), (0x432, 0), (12, 0), (0x5ab, 1)]);
    assert_eq!(UnitStep::new(&mut world, unit, false).remove_until(0x5ab, true, &mut kept), Some(0x432));
    assert_eq!(world.units().get(id).unwrap().complex.mBuildQueue.len(), 2);
    assert_eq!(kept, [(11, 1)]);
    assert_eq!(UnitStep::new(&mut world, unit, false).remove_until(0x5ab, false, &mut kept), None);
    assert_eq!(kept, [(11, 1), (12, 0), (0x5ab, 1)]);
}

#[test]
fn admission_uses_the_borrowed_cargo_and_host_records() {
    use crate::units::step::UnitStep;
    let mut world = crate::World::new();
    let class = crate::ids::ClassId::new(3);
    let mut fields = crate::world::UnitClass::new();
    fields.fields.mGarrisonCapacity = 5;
    fields.fields.mWeight = 3;
    world.unit_classes_mut().insert(class, fields);
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.unit.mUnitClass = Some(class);
    unit.complex.mCargoRoom = 1;
    let (id, handle) = world.units_mut().insert(unit, true);
    let mut passenger = Box::new(crate::world::Unit::new(true));
    passenger.unit.mUnitClass = Some(class);
    let (passenger, cargo) = world.units_mut().insert(passenger, true);
    let mut step = UnitStep::new(&mut world, handle, false);
    step.world.units_mut().get_mut(passenger).unwrap().unit.mHitPoints = 0;
    assert!(!(Admission::Load { cargo: UnitHandle::from_u64(cargo), ignore_room: true }).update(&mut step));
    step.world.units_mut().get_mut(passenger).unwrap().unit.mHitPoints = 1;
    assert!(!(Admission::Load { cargo: UnitHandle::from_u64(cargo), ignore_room: false }).update(&mut step));
    assert_eq!(
        AdmissionRequest::Ready(Admission::Load { cargo: UnitHandle::from_u64(cargo), ignore_room: true })
            .begin(UnitStep::for_tick(step.world, handle)),
        Some(UnitHandle::from_u64(cargo))
    );
    assert!(Admission::Garrison(UnitHandle::from_u64(cargo)).update(&mut step));
    assert!(!Admission::Garrison(UnitHandle::from_u64(cargo)).update(&mut step));
    let cx = &step.world.units().get(id).unwrap().complex;
    assert_eq!(cx.mCargoRoom, -2);
    assert_eq!(cx.mCargo, [Some(passenger)]);
    assert_eq!((cx.mGarrisonCount, cx.mGarrisonPopulation), (3, 3));
    assert!((Admission::Adjust { amount: -5, population: 17 }).update(&mut step));
    let cx = &step.world.units().get(id).unwrap().complex;
    assert_eq!((cx.mGarrisonCount, cx.mGarrisonPopulation), (0, 17));
}

#[test]
fn stowing_updates_only_the_latest_record_and_unload_rechecks_the_passenger() {
    use crate::ids::{ClassId, PlayerId};
    use crate::units::cu_records::RecordQuery;
    use crate::units::player_lists::EeUnitsOffMapInfo;
    use crate::units::player_objects::RtsUnitHandle;
    let mut world = crate::World::new();
    let owner = PlayerId::new(1).unwrap();
    let mut cargo = Box::new(crate::world::Unit::new(true));
    cargo.rts.mPlayer = Some(owner);
    cargo.unit.mHitPoints = 1;
    let (id, cargo) = world.units_mut().insert(cargo, true);
    let mut player = Box::new(crate::world::Player::new());
    player.lists = Some(Box::default());
    player.lists.as_mut().unwrap().off_map =
        vec![EeUnitsOffMapInfo { mUnit: RtsUnitHandle::from_raw(cargo as usize), ..Default::default() }; 2];
    world.set_player(owner, player);
    let key = ClassId::new(1);
    let mut class = crate::world::UnitClass::new();
    class.fields.mCategory = crate::unit_ids::EEUnitCategory::kUnitCategoryFortress as u32;
    class.fields.mUnitType = UNIT_TYPE_FORTRESS as u32;
    class.fields.mUnloadRange = 3.;
    world.unit_classes_mut().insert(key, class);
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.unit.mUnitClass = Some(key);
    let (_, unit) = world.units_mut().insert(unit, true);
    Stow::Load { preserve_population: true }.apply(&mut world, UnitHandle::from_u64(unit), UnitHandle::from_u64(cargo));
    let records = &world.player(owner).unwrap().lists.as_ref().unwrap().off_map;
    assert_eq!((records[0].mReason, records[1].mReason), (0, 6));
    Stow::Garrison.apply(&mut world, UnitHandle::from_u64(unit), UnitHandle::from_u64(cargo));
    assert_eq!(world.player(owner).unwrap().lists.as_ref().unwrap().off_map[1].mReason, 7);
    let transport = UnloadStart.resolve(&world, UnitHandle::from_u64(unit));
    assert!(transport);
    let search = UnloadSearch { cargo: UnitHandle::from_u64(cargo), transport, at: Some((3, 4, true)) };
    let p = search.resolve(&world, UnitHandle::from_u64(unit)).unwrap();
    assert_eq!((p.x, p.y, p.rings, p.corners, p.linked), (3, 4, 3, true, false));
    world.units_mut().get_mut(id).unwrap().unit.mHitPoints = 0;
    assert!(search.resolve(&world, UnitHandle::from_u64(unit)).is_none());
}

fn research_queue() -> (crate::World, crate::ids::UnitId, u64, crate::ids::TechNodeId, crate::ids::PlayerId) {
    let mut world = crate::World::new();
    let slot = crate::ids::PlayerId::new(1).unwrap();
    let mut source = Box::new(crate::world::Unit::new(true));
    source.rts.mPlayer = Some(slot);
    source.complex.mCurrentResearch = 0;
    let (id, unit) = world.units_mut().insert(source, true);
    let store = world.tech_mut();
    let tree = store.new_tree();
    let epoch = store.new_node(true);
    let data = store.new_data();
    store.data_mut(data).unwrap().fields.mID = 0;
    store.data_mut(data).unwrap().fields.mUnitClass = 0;
    store.fields_mut(epoch).mData = Some(data);
    store.fields_mut(epoch).mIsAllowed = false;
    store.tree_fields_mut(tree).epochs_mut().push(epoch);
    let mut owner = Box::new(crate::world::Player::new());
    owner.objects.mTechnologies = Some(tree);
    world.set_player(slot, owner);
    (world, id, unit, epoch, slot)
}

#[test]
fn paid_research_only_closes_the_node_for_a_non_upgrade_without_a_live_class() {
    let (mut world, _, _, node, _) = research_queue();
    world.unit_classes_mut().insert(crate::ids::ClassId::new(3), crate::world::UnitClass::new());
    for (class, kind, closes) in [(3, 1, false), (-1, 3, false), (4, 1, true), (-1, 1, true)] {
        world.tech_mut().fields_mut(node).mIsAllowed = true;
        let fields = &mut world.tech_mut().node_data_mut(node).unwrap().fields;
        fields.mUnitClass = class;
        fields.mKind = kind;
        assert_eq!(finish_paid_research(&mut world, node), closes);
        assert_eq!(world.tech().fields(node).mIsAllowed, !closes);
    }
}

#[test]
fn scenario_hero_admission_agrees_with_the_player_and_still_requires_an_allowed_node() {
    use crate::units::{
        cu_records::RecordQuery,
        player::{PlayerQuery, Scenario},
    };
    use crate::world::{game_hooks::GameSession, view_tests::FakeWorld, Map, WorldView};

    let mut scenario = FakeWorld::default();
    scenario.options.mIsScenarioGame = true;
    let ordinary = FakeWorld::default();
    let (mut world, _, unit, node, slot) = research_queue();
    let mut class = crate::world::UnitClass::new();
    class.fields.mAIKind = AI_KIND_HERO as u32;
    world.unit_classes_mut().insert(crate::ids::ClassId::new(3), class);
    world.tech_mut().node_data_mut(node).unwrap().fields.mUnitClass = 3;
    world.tech_mut().fields_mut(node).mIsAllowed = true;
    world.player_mut(slot).unwrap().fields.mHeroLimit = 2;
    let owner = world.player(slot).unwrap().as_handle();
    let order = ResearchAdmission(node.to_raw());
    let check = |w: &crate::World, scenario| {
        assert_eq!(Scenario.read(w, PlayerHandle::from_u64(owner)), scenario);
        if scenario {
            assert!(matches!(order.resolve(w, UnitHandle::from_u64(unit)), Eligibility::Allowed));
        } else {
            assert!(matches!(order.resolve(w, UnitHandle::from_u64(unit)), Eligibility::CheckHeroes(2)));
        }
    };

    world.install_map(Box::new(Map::new(1.)));
    world.standalone_options =
        Some(crate::app::options_fields::EeAppOptionsFields { mIsScenarioGame: true, ..Default::default() });
    check(&world, false); // Staged data alone cannot authorize an order.
    world.set_standalone_rate(2, 1.);
    check(&world, true);
    world.tech_mut().fields_mut(node).mIsAllowed = false;
    assert!(matches!(order.resolve(&world, UnitHandle::from_u64(unit)), Eligibility::Disallowed));
    world.tech_mut().fields_mut(node).mIsAllowed = true;
    world.standalone_options.as_mut().unwrap().mIsScenarioGame = false;
    check(&world, false);

    for published in [&scenario, &ordinary] {
        world.standalone_options.as_mut().unwrap().mIsScenarioGame = !published.options.mIsScenarioGame;
        GameSession::publish(&mut world, WorldView::fixture(published).fixture_records());
        // A staged player retains its own publication until installed again.
        let player = world.take_player(slot).unwrap();
        world.set_player(slot, player);
        check(&world, published.options.mIsScenarioGame);
    }
}

#[test]
fn cancelling_a_hero_releases_the_slot_once_and_restores_the_node() {
    let (mut world, _, unit, epoch, slot) = research_queue();
    let mut class = crate::world::UnitClass::new();
    class.fields.mAIKind = AI_KIND_HERO as u32;
    world.unit_classes_mut().insert(crate::ids::ClassId::new(3), class);
    let data = world.tech().fields(epoch).mData.unwrap();
    world.tech_mut().data_mut(data).unwrap().fields.mUnitClass = 3;
    world.player_mut(slot).unwrap().fields.mNumHeroesInProduction = 2;
    let mut step = UnitStep::for_tick(&mut world, unit);
    assert_eq!(step.cancel_order(0), epoch.to_raw());
    assert!(step.world.tech().fields(epoch).mIsAllowed);
    assert_eq!(step.world.player(slot).unwrap().fields.mNumHeroesInProduction, 1);
    assert_eq!(step.release_current_hero().unwrap().handle(), epoch.to_raw());
    assert_eq!(world.player(slot).unwrap().fields.mNumHeroesInProduction, 0);
}

#[test]
fn jit_refetches_the_live_tail_and_tree_after_refunds() {
    use std::ops::ControlFlow;
    let (mut world, id, unit, epoch, slot) = research_queue();
    UnitStep::for_tick(&mut world, unit).restore_orders(vec![(0, 0)]);
    let mut jit = Jit::default();
    assert!(
        matches!(jit.advance(UnitStep::for_tick(&mut world, unit)), ControlFlow::Continue(node) if node == epoch.to_raw())
    );
    assert!(world.tech().fields(epoch).mIsAllowed);
    assert_eq!(world.units().get(id).unwrap().complex.mBuildQueue.len(), 1);
    // The callback replaces both the build queue and the technology tree.
    UnitStep::for_tick(&mut world, unit).restore_orders(vec![(0, 1), (0, 0)]);
    world.player_mut(slot).unwrap().objects.mTechnologies = None;
    assert!(matches!(jit.advance(UnitStep::for_tick(&mut world, unit)), ControlFlow::Continue(0)));
    assert_eq!(world.units().get(id).unwrap().complex.mBuildQueue.len(), 1);
    assert!(matches!(jit.advance(UnitStep::for_tick(&mut world, unit)), ControlFlow::Break(Some(_))));
    assert!(world.units().get(id).unwrap().complex.mBuildQueue.is_empty());
}

#[test]
fn fortress_release_and_unload_only_credit_the_passengers_they_find() {
    use crate::ids::{ClassId, PlayerId};
    let mut world = crate::World::new();
    let slot = PlayerId::new(1).unwrap();
    let mut player = Box::new(crate::world::Player::new());
    player.saved.mPopulationCount = 12;
    world.set_player(slot, player);
    let mut fortress = crate::world::UnitClass::new();
    fortress.fields.mCategory = crate::unit_ids::EEUnitCategory::kUnitCategoryFortress as u32;
    world.unit_classes_mut().insert(ClassId::new(1), fortress);
    let mut troop = crate::world::UnitClass::new();
    troop.fields.mWeight = 3;
    world.unit_classes_mut().insert(ClassId::new(2), troop);
    let mut passenger = Box::new(crate::world::Unit::new(true));
    passenger.unit.mUnitClass = Some(ClassId::new(2));
    passenger.unit.mHitPoints = 1;
    let (id, cargo) = world.units_mut().insert(passenger, true);
    let mut transport = Box::new(crate::world::Unit::new(true));
    transport.unit.mUnitClass = Some(ClassId::new(1));
    transport.rts.mPlayer = Some(slot);
    transport.complex.mCargo.push(Some(id));
    let (_, unit) = world.units_mut().insert(transport, true);
    Stow::Load { preserve_population: false }.apply(
        &mut world,
        UnitHandle::from_u64(unit),
        UnitHandle::from_u64(cargo),
    );
    assert_eq!(world.player(slot).unwrap().saved.mPopulationCount, 9);
    assert_eq!(
        Removal::Release.remove_from(&mut UnitStep::for_tick(&mut world, cargo), None, UnitHandle::from_u64(cargo)),
        None
    );
    let carrier = world.units().id_of_handle(unit);
    world.units_mut().get_mut(id).unwrap().complex.mContainer = carrier;
    assert_eq!(
        Removal::Release
            .remove_from(&mut UnitStep::for_tick(&mut world, cargo), None, UnitHandle::from_u64(cargo))
            .map(|pair| pair.0),
        Some(UnitHandle::from_u64(unit))
    );
    assert!(Removal::Release.apply(&mut UnitStep::for_tick(&mut world, unit), UnitHandle::from_u64(cargo)).is_none());
    assert_eq!(world.player(slot).unwrap().saved.mPopulationCount, 12);
    super::super::rec::unit_mut_in(&mut world, unit).unwrap().complex.mCargo.push(Some(id));
    world.units_mut().get_mut(id).unwrap().unit.mHitPoints = 0;
    assert_eq!(prepare_unload(&mut UnitStep::for_tick(&mut world, unit), 0), (UnitHandle::from_u64(cargo), false));
    assert_eq!(world.player(slot).unwrap().saved.mPopulationCount, 12);
    world.units_mut().get_mut(id).unwrap().unit.mHitPoints = 1;
    assert_eq!(prepare_unload(&mut UnitStep::for_tick(&mut world, unit), 0), (UnitHandle::from_u64(cargo), true));
    assert_eq!(world.player(slot).unwrap().saved.mPopulationCount, 15);
    assert!(Removal::Unload(0).apply(&mut UnitStep::for_tick(&mut world, unit), UnitHandle::from_u64(cargo)).is_some());
    assert!(world.units().get_by_handle(unit).unwrap().complex.mCargo.is_empty());
    assert_eq!(world.player(slot).unwrap().saved.mPopulationCount, 15);
}

#[test]
fn cargo_exchange_releases_the_live_container_and_keeps_the_slot_until_the_callback() {
    use std::ops::ControlFlow;
    let mut world = crate::World::new();
    let mut spawn = || world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    let (carrier, unit) = spawn();
    let (a, old) = spawn();
    let (b, new) = spawn();
    let (other, _) = spawn();
    world.units_mut().get_mut(carrier).unwrap().complex.mCargo.push(Some(a));
    world.units_mut().get_mut(a).unwrap().complex.mContainer = Some(carrier);
    world.units_mut().set_holders(a, 1);
    world.units_mut().set_holders(carrier, 2);
    world.units_mut().set_holders(other, 2);
    world.units_mut().set_holders(b, 1);
    let request =
        TransferStep::Begin(CargoTransfer::Replace { old: UnitHandle::from_u64(old), new: UnitHandle::from_u64(new) });
    let ControlFlow::Continue((phase, TransferCallback::Release(release))) =
        request.advance(UnitStep::for_tick(&mut world, unit), &mut TransferEnd::Plain)
    else {
        panic!("expected final release")
    };
    assert_eq!(release.unit, UnitHandle::from_u64(old));
    assert_eq!(world.units().get(carrier).unwrap().complex.mCargo, [Some(a)]);
    world.units_mut().get_mut(a).unwrap().complex.mContainer = Some(other);
    assert!(matches!(
        phase.advance(UnitStep::for_tick(&mut world, unit), &mut TransferEnd::Plain),
        ControlFlow::Break(None)
    ));
    assert_eq!(world.units().holders(other), Some(1));
    assert_eq!(world.units().holders(carrier), Some(3));
    assert_eq!(world.units().holders(b), Some(2));
    assert_eq!(world.units().get(carrier).unwrap().complex.mCargo, [Some(b)]);
    assert_eq!(world.units().get(a).unwrap().complex.mContainer, None);
    assert_eq!(world.units().get(b).unwrap().complex.mContainer, Some(carrier));
    let release = TransferStep::Remove { transport: None, cargo: UnitHandle::from_u64(new), kind: Removal::Release };
    assert!(matches!(
        release.advance(UnitStep::for_tick(&mut world, unit), &mut TransferEnd::Plain),
        ControlFlow::Break(None)
    ));
    assert_eq!(world.units().get(b).unwrap().complex.mContainer, None);
    assert_eq!(world.units().holders(carrier), Some(2));
    assert_eq!(world.units().holders(b), Some(1));
}

#[test]
fn replacing_a_part_takes_the_last_matching_cargo_slot() {
    let mut world = crate::World::new();
    let (carrier, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    let (a, old) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    let (b, new) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    world.units_mut().set_holders(a, 2);
    world.units_mut().set_holders(carrier, 2);
    world.units_mut().get_mut(carrier).unwrap().complex.mCargo.extend([Some(a), Some(a)]);
    let pass =
        TransferStep::Begin(CargoTransfer::Relink { old: UnitHandle::from_u64(old), new: UnitHandle::from_u64(new) });
    assert!(pass
        .advance(UnitStep::for_tick(&mut world, unit), &mut TransferEnd::CheckPart(UnitHandle::from_u64(old)))
        .is_break());
    assert_eq!(world.units().get(carrier).unwrap().complex.mCargo, [Some(a), Some(b)]);
    assert_eq!(world.units().get(b).unwrap().complex.mContainer, Some(carrier));
    let pass = TransferStep::ReleaseContainer { cargo: UnitHandle::from_u64(new), swap: None };
    assert!(pass.advance(UnitStep::for_tick(&mut world, unit), &mut TransferEnd::Plain).is_break());
    assert_eq!(world.units().get(b).unwrap().complex.mContainer, None);
}

#[test]
fn boarding_follows_the_created_objects_live_aircraft_link() {
    let mut world = crate::World::new();
    let (carrier, handle) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    let mut plane = Box::new(crate::world::Unit::new(true));
    plane.unit.mHitPoints = 1;
    plane.complex.mCollisionState = 8;
    plane.physical_model.location.m[0][3] = 27.;
    let (aircraft, cargo) = world.units_mut().insert(plane, true);
    let mut base = Box::new(crate::world::Unit::new(false));
    base.unit.mComplexUnit = Some(aircraft);
    let (_, created) = world.units_mut().insert(base, false);
    assert!(matches!(
        TransferStep::Admit(AdmissionRequest::Fighter(UnitHandle::from_u64(created))).advance(UnitStep::for_tick(&mut world, handle),&mut TransferEnd::Plain),
        std::ops::ControlFlow::Break(Some(loaded)) if loaded == UnitHandle::from_u64(cargo)
    ));
    let passenger = &world.units().get(aircraft).unwrap().complex;
    assert_eq!(passenger.mContainer, Some(carrier));
    assert_eq!(passenger.mLastMapPosition.x, 27.);
    assert_eq!(passenger.mCollisionState, 0);
    assert_eq!(world.units().get(carrier).unwrap().complex.mCargo, [Some(aircraft)]);
    world.units_mut().remove(aircraft);
    assert_eq!(
        AdmissionRequest::Fighter(UnitHandle::from_u64(created)).begin(UnitStep::for_tick(&mut world, handle)),
        None
    );
    assert_eq!(world.units().get(carrier).unwrap().complex.mCargo.len(), 1);
}

#[test]
fn replacement_admits_only_the_excess_and_always_clears_the_source() {
    let mut world = crate::World::new();
    let class = crate::ids::ClassId::new(3);
    let mut fields = crate::world::UnitClass::new();
    fields.fields.mGarrisonCapacity = 3;
    fields.fields.mInitialGarrisonCount = 1;
    world.unit_classes_mut().insert(class, fields);
    let mut receiver = Box::new(crate::world::Unit::new(true));
    receiver.unit.mUnitClass = Some(class);
    receiver.complex.mGarrisonCount = 1;
    let (id, handle) = world.units_mut().insert(receiver, true);
    let (source, other) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    for (count, pop) in [(3, 6), (2, 5)] {
        let donor = &mut world.units_mut().get_mut(source).unwrap().complex;
        donor.mGarrisonCount = count;
        donor.mGarrisonPopulation = pop;
        take_over_load(&mut crate::units::step::UnitStep::new(&mut world, handle, false), UnitHandle::from_u64(other));
        let cx = &world.units().get(id).unwrap().complex;
        assert_eq!((cx.mGarrisonCount, cx.mGarrisonPopulation), (3, 6));
        let donor = &world.units().get(source).unwrap().complex;
        assert_eq!((donor.mGarrisonCount, donor.mGarrisonPopulation), (0, 0));
    }
}

#[test]
fn cancellation_resumes_with_the_callback_suffix_and_keeps_later_matches() {
    let (mut world, id, unit, epoch, _) = research_queue();
    UnitStep::for_tick(&mut world, unit).restore_orders(vec![(8, 0), (0, 1), (9, 0)]);
    let mut removal = Cancellation::Matching { technology: 0, all: false, refunded: false, kept: Vec::new() };
    assert_eq!(removal.advance(UnitStep::for_tick(&mut world, unit)), Some(RefundTarget::Queued(epoch.to_raw())));
    assert_eq!(world.units().get(id).unwrap().complex.mBuildQueue[0].mTechnology, 9);
    UnitStep::for_tick(&mut world, unit).restore_orders(vec![(11, 1), (0, 1)]);
    assert_eq!(removal.advance(UnitStep::for_tick(&mut world, unit)), None);
    let queue = &world.units().get(id).unwrap().complex.mBuildQueue;
    assert_eq!(
        queue.iter().map(|entry| (entry.mTechnology, entry.mFlag)).collect::<Vec<_>>(),
        [(8, 0), (11, 1), (0, 1)]
    );
}

#[test]
fn unloading_rechecks_the_container_after_idle_and_removes_the_slot_before_last_release() {
    use std::ops::ControlFlow;
    let mut world = crate::World::new();
    let (carrier, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    let (other, _) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    let (id, cargo) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    world.units_mut().get_mut(carrier).unwrap().complex.mCargo.push(Some(id));
    let passenger = world.units_mut().get_mut(id).unwrap();
    passenger.unit.mHitPoints = 1;
    passenger.complex.mContainer = Some(carrier);
    passenger.complex.mPreviousPart = Some(carrier);
    world.units_mut().set_holders(carrier, 2);
    world.units_mut().set_holders(other, 2);
    world.units_mut().set_holders(id, 1);
    let destination = identity();
    let mut phase = TransferStep::StartUnload { index: 0, location: destination };
    let mut events = vec![];
    loop {
        match phase.advance(UnitStep::for_tick(&mut world, unit), &mut TransferEnd::Plain) {
            ControlFlow::Break(retained) => {
                assert_eq!(retained, None);
                break;
            }
            ControlFlow::Continue((next, event)) => {
                match event {
                    TransferCallback::Place { cargo: handle, location, lift } => {
                        assert_eq!(handle, UnitHandle::from_u64(cargo));
                        assert_eq!(location, destination);
                        assert_eq!(lift, None);
                        events.push("place");
                    }
                    TransferCallback::Idle(handle) => {
                        assert_eq!(handle, UnitHandle::from_u64(cargo));
                        assert_eq!(world.units().get(carrier).unwrap().complex.mCargo, [Some(id)]);
                        assert_eq!(world.units().get(id).unwrap().complex.mContainer, Some(carrier));
                        world.units_mut().get_mut(id).unwrap().complex.mContainer = Some(other);
                        events.push("idle");
                    }
                    TransferCallback::Release(last) => {
                        assert_eq!(last.unit, UnitHandle::from_u64(cargo));
                        assert!(world.units().get(carrier).unwrap().complex.mCargo.is_empty());
                        assert_eq!(world.units().get(id).unwrap().complex.mContainer, None);
                        events.push("release");
                    }
                    TransferCallback::Panel(panel) => {
                        panel.deliver(&mut world);
                        events.push("panel");
                    }
                }
                phase = next;
            }
        }
    }
    assert_eq!(events, ["place", "idle", "release"]);
    assert_eq!(world.units().holders(other), Some(1));
    assert_eq!(world.units().holders(carrier), Some(2));
}

#[test]
fn aircraft_lift_uses_the_class_after_first_placement_and_retains_the_passenger() {
    use std::ops::ControlFlow;
    let mut world = crate::World::new();
    let (carrier, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    let (id, cargo) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    world.units_mut().get_mut(carrier).unwrap().complex.mCargo.push(Some(id));
    let passenger = world.units_mut().get_mut(id).unwrap();
    passenger.unit.mHitPoints = 1;
    passenger.complex.mPreviousPart = Some(carrier);
    world.units_mut().set_holders(id, 2);
    let location = identity();
    world.units_mut().get_mut(id).unwrap().rts.mUnitID = u32::MAX - 1;
    let missing = TransferStep::Passenger { id: -2, location };
    assert!(matches!(
        missing.advance(UnitStep::for_tick(&mut world, unit), &mut TransferEnd::Plain),
        ControlFlow::Break(None)
    ));
    assert_eq!(world.units().get(carrier).unwrap().complex.mCargo, [Some(id)]);
    let start = TransferStep::Passenger { id: i64::from(u32::MAX - 1), location };
    let ControlFlow::Continue((ground, TransferCallback::Place { lift: None, .. })) =
        start.advance(UnitStep::for_tick(&mut world, unit), &mut TransferEnd::Plain)
    else {
        panic!("expected initial placement")
    };
    let class = crate::ids::ClassId::new(1);
    let mut aircraft = crate::world::UnitClass::new();
    aircraft.fields.mDomains = MOVEMENT_AIR as u8;
    aircraft.fields.mCruiseAltitude = 23.5;
    world.unit_classes_mut().insert(class, aircraft);
    world.units_mut().get_mut(id).unwrap().unit.mUnitClass = Some(class);
    let ControlFlow::Continue((lifted, TransferCallback::Place { lift, .. })) =
        ground.advance(UnitStep::for_tick(&mut world, unit), &mut TransferEnd::Plain)
    else {
        panic!("expected cruise adjustment")
    };
    assert_eq!(lift, Some(23.5));
    assert_eq!(world.units().get(id).unwrap().complex.mPlanetID, 1);
    let mut orders = super::super::ucb_release::ReleaseOrders::Return;
    let mut end = TransferEnd::Land { yaw: 0.75, orders: &mut orders };
    assert!(
        matches!(lifted.advance(UnitStep::for_tick(&mut world, unit), &mut end), ControlFlow::Break(Some(handle)) if handle == UnitHandle::from_u64(cargo))
    );
    assert_eq!(world.units().get(id).unwrap().complex.mOrientation.yaw, 0.75);
    assert_eq!(world.units().holders(id), Some(1));
}

#[test]
fn tile_manifest_rescans_the_next_slot_but_keeps_the_initial_transport_check() {
    use crate::world::{Unit, UnitClass};
    let mut world = crate::World::new();
    let class = crate::ids::ClassId::new(1);
    let mut item = UnitClass::new();
    item.fields.mCategory = crate::unit_ids::EEUnitCategory::kUnitCategoryLandTransport as u32;
    world.unit_classes_mut().insert(class, item);
    let (a, first) = world.units_mut().insert(Box::new(Unit::new(true)), true);
    let (b, second) = world.units_mut().insert(Box::new(Unit::new(true)), true);
    let (c, third) = world.units_mut().insert(Box::new(Unit::new(true)), true);
    let mut carrier = Box::new(Unit::new(true));
    carrier.unit.mUnitClass = Some(class);
    carrier.complex.mCargo = vec![Some(a), Some(b)];
    let (id, unit) = world.units_mut().insert(carrier, true);
    let mut tile =
        Manifest::Tile { walk: UnloadWalk { index: None, arrival: None }, at: (10, 21, true), transport: None };
    let UnloadAction::Passenger(p) = tile.next(&world, UnitHandle::from_u64(unit)) else { panic!("tail passenger") };
    assert_eq!((p.index, p.cargo), (1, UnitHandle::from_u64(second)));
    assert!(p.check.is_some());
    let current = world.units_mut().get_mut(id).unwrap();
    current.unit.mUnitClass = None;
    current.complex.mCargo = vec![Some(c), Some(a)];
    let UnloadAction::Passenger(p) = tile.next(&world, UnitHandle::from_u64(unit)) else {
        panic!("new first passenger")
    };
    assert_eq!((p.index, p.cargo, p.check), (0, UnitHandle::from_u64(third), None));
    assert!(matches!(tile.next(&world, UnitHandle::from_u64(unit)), UnloadAction::Done));
    assert!(matches!(tile, Manifest::Tile { transport: Some(true), at: (10, 21, true), .. }));
    assert_ne!(first, third);
}

#[test]
fn evacuation_and_stored_missiles_match_the_last_slot_for_the_original_handle() {
    use crate::world::Unit;
    let mut world = crate::World::new();
    let (a, first) = world.units_mut().insert(Box::new(Unit::new(true)), true);
    let (b, second) = world.units_mut().insert(Box::new(Unit::new(true)), true);
    let (c, third) = world.units_mut().insert(Box::new(Unit::new(true)), true);
    let mut carrier = Box::new(Unit::new(true));
    carrier.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
    carrier.complex.mCargo = vec![Some(a), Some(b), Some(a), Some(c)];
    let (id, unit) = world.units_mut().insert(carrier, true);
    let mut stored = Manifest::Stored { first: None };
    let mut emergency = Manifest::Evacuate([first, second, third].map(UnitHandle::from_u64).to_vec().into_iter());
    for source in [&mut stored, &mut emergency] {
        let UnloadAction::Passenger(p) = source.next(&world, UnitHandle::from_u64(unit)) else {
            panic!("first passenger")
        };
        assert_eq!((p.index, p.cargo), (2, UnitHandle::from_u64(first)));
    }
    // A placement callback removed the second passenger. A missile launch
    // never substitutes a new first slot. Evacuation skips the missing one.
    world.units_mut().get_mut(id).unwrap().complex.mCargo = vec![Some(c)];
    assert!(matches!(stored.next(&world, UnitHandle::from_u64(unit)), UnloadAction::Done));
    assert!(matches!(stored,Manifest::Stored{first:Some(handle)} if handle==UnitHandle::from_u64(first)));
    let UnloadAction::Passenger(p) = emergency.next(&world, UnitHandle::from_u64(unit)) else {
        panic!("third passenger")
    };
    assert_eq!((p.index, p.cargo), (0, UnitHandle::from_u64(third)));
    assert!(matches!(emergency.next(&world, UnitHandle::from_u64(unit)), UnloadAction::Done));
}

#[test]
fn manifest_remembers_the_arrival_but_unloads_the_live_slot_after_placement() {
    use std::ops::ControlFlow;
    let mut world = crate::World::new();
    let (carrier, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    let (a, original) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    let (b, replacement) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    world.units_mut().get_mut(carrier).unwrap().complex.mCargo = vec![Some(a)];
    world.units_mut().get_mut(b).unwrap().unit.mHitPoints = 1;
    let mut manifest =
        Manifest::Tile { walk: UnloadWalk { index: None, arrival: None }, at: (10, 21, true), transport: Some(false) };
    let UnloadAction::Passenger(p) = manifest.next(&world, UnitHandle::from_u64(unit)) else {
        panic!("missing passenger")
    };
    assert_eq!(p.cargo, UnitHandle::from_u64(original));
    world.units_mut().get_mut(carrier).unwrap().complex.mCargo[0] = Some(b);
    let mut matrix = identity();
    matrix[2][3] = 22.;
    let phase = manifest.placed(p.cargo, p.index as usize, matrix);
    let ControlFlow::Continue((_, TransferCallback::Place { cargo, location, .. })) =
        phase.advance(UnitStep::for_tick(&mut world, unit), &mut TransferEnd::Plain)
    else {
        panic!("replacement must be placed")
    };
    assert_eq!(cargo, UnitHandle::from_u64(replacement));
    assert_eq!(location, matrix);
    assert!(
        matches!(manifest, Manifest::Tile { walk: UnloadWalk {arrival: Some(handle), index: Some(-1)}, .. } if handle == UnitHandle::from_u64(original))
    );
}

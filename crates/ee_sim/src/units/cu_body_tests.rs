use super::*;
use crate::ids::{PlayerHandle, UnitHandle};
use crate::units::cu_records::{ClassField, Link, LinkedUnit, Query, Trace};
use std::collections::BTreeMap;

#[test]
fn order_action_follows_the_registration_after_camouflage() {
    let mut world = crate::World::new();
    let actor = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false).1;
    let (id, replacement) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    let recipient = ActionRecipient::Order { id: 7, linked: false };
    assert_eq!(recipient.change(&world), None);
    world.unit_ids.register(7, actor as usize);
    assert_eq!(recipient.change(&world), Some(super::super::uck_kinds::ActionChange::for_unit(&world, actor)));
    world.unit_ids.register(7, replacement as usize);
    let key = world.units().id_of_handle(actor);
    world.units_mut().get_mut(id).unwrap().unit.mComplexUnit = key;
    assert_eq!(recipient.change(&world), Some(super::super::uck_kinds::ActionChange::for_unit(&world, replacement)));
    let saved = ActionRecipient::Saved(7);
    assert_eq!(saved.change(&world), Some(super::super::uck_kinds::ActionChange::for_unit(&world, 0)));
    let waypoint = ActionRecipient::Actor(UnitHandle::from_u64(actor));
    assert_eq!(waypoint.change(&world), Some(super::super::uck_kinds::ActionChange::for_unit(&world, actor)));
    let linked = ActionRecipient::Order { id: 7, linked: true };
    assert_eq!(linked.change(&world), Some(super::super::uck_kinds::ActionChange::for_unit(&world, actor)));
}

#[test]
fn defender_notification_rechecks_the_hit_parts_complex_link() {
    use crate::units::uck_kinds::ActionChange;
    let mut world = crate::World::new();
    let (part_id, part) = world.units_mut().insert(Box::new(crate::world::Unit::new(false)), false);
    let recipient = ActionRecipient::Part(UnitHandle::from_u64(part));
    for _ in 0..2 {
        let (id, defender) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
        world.units_mut().get_mut(part_id).unwrap().unit.mComplexUnit = Some(id);
        assert_eq!(recipient.change(&world), Some(ActionChange::for_unit(&world, defender)));
    }
}

/// A recording host: each statement asked (op, a, b, c), its answer from `answers` keyed by (op, a) (0 else).
#[derive(Default)]
struct Mock {
    jit_count: usize,
    cancelled: Option<usize>,
    log: Vec<(Trace, u64, i64, i64)>,
    answers: BTreeMap<(Trace, u64), i64>,
    /// answers that change with each ask of (op, a): popped front first
    sequences: BTreeMap<(Trace, u64), Vec<i64>>,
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
    fn ops(&self) -> Vec<Trace> {
        self.log.iter().map(|e| e.0).collect()
    }
    fn count(&self, op: Trace) -> usize {
        self.log.iter().filter(|e| e.0 == op).count()
    }
}

impl CuHost for Mock {
    fn cancel_paths(&mut self, _unit: Option<UnitHandle>) {
        self.cancelled = Some(self.log.len());
    }
    fn post_jit(&mut self, _: ProductionNotice, _: &mut crate::World) {
        self.jit_count += 1;
    }

    fn record(
        &mut self,
        op: Trace,
        unit: Option<UnitHandle>,
        a: u64,
        b: i64,
        c: i64,
        f: &mut [f32; 4],
        _sim_world: &crate::World,
    ) -> i64 {
        assert_eq!(unit, op.subject(UnitHandle::from_raw(1)));
        let unit = UnitHandle::opt_u64(unit);
        self.log.push((op, a, b, c));
        if op == Trace::SoundParameters {
            f[0] = 0.25;
        }
        if op == Trace::PlayFrameSound {
            assert_eq!(f[0], 0.25);
        }
        if let Some(values) = self.sequences.get_mut(&(op, a)) {
            if !values.is_empty() {
                return values.remove(0);
            }
        }
        *self.answers.get(&(op, a)).unwrap_or(&0)
    }
}

impl crate::units::cu_cargo::CuCargoHost for Mock {
    fn find_placement(
        &mut self,
        _p: &crate::units::cu_cargo::Placement,
        _m: &mut [[f32; 4]; 4],
        _sim_world: &crate::World,
    ) -> bool {
        unreachable!("no body here searches")
    }
}

#[test]
fn death_pass_rechecks_remaining_enemies_after_each_power_callback() {
    let mut pass = DeathPass::default();
    assert_eq!(
        pass.next_enemy(true, |q| match q {
            Query::WorldClearing | Query::PlayerAt(0) => 0,
            Query::UnitSet(0x92) | Query::SetHasType(1) => 1,
            Query::EnemyState(player) if player == PlayerHandle::from_raw(11) => 1,
            Query::NumPlayers => 3,
            Query::PlayerAt(1) => 11,
            _ => panic!("unexpected query {q:?}"),
        }),
        PlayerHandle::from_raw(11)
    );
    assert_eq!(
        pass.next_enemy(true, |q| match q {
            Query::NumPlayers => 2,
            _ => panic!("visited a removed player or rechecked the unit set"),
        }),
        None
    );
}

#[test]
fn free_unit_power_visits_sparse_installed_enemies_and_rechecks_diplomacy() {
    use crate::app::unit_sets::{DbUnitSet, ReplaceSets};
    use crate::ids::PlayerId;
    use crate::world::{game_hooks::GameSession, view_tests::FakeWorld, Player, Unit, WorldView};
    let published = FakeWorld::default();
    let mut world = crate::World::new();
    let mut sets = vec![DbUnitSet::default(); 0x93];
    sets[0x92].mID = 0x92;
    ReplaceSets(&sets).apply_in(&mut world);
    let owner = PlayerId::new(1).unwrap();
    let first = PlayerId::new(5).unwrap();
    let last = PlayerId::new(16).unwrap();
    for id in [owner, first, last] {
        let mut player = Box::new(Player::new());
        player.rts.mPlayerID = id.index() as u32;
        player.saved.mEnemies[1] = u32::from(id != owner);
        world.set_player(id, player);
    }
    let mut lost = Box::new(Unit::new(true));
    lost.rts.mPlayer = Some(owner);
    let (_, unit) = world.units_mut().insert(lost, true);
    let scan = |world: &crate::World, pass: &mut DeathPass| pass.next_enemy_in(world, UnitHandle::from_u64(unit), true);
    assert_eq!(scan(&world, &mut DeathPass::default()), None, "staged slots");
    world.set_standalone_rate(2, 1.);
    let mut pass = DeathPass::default();
    assert_eq!(scan(&world, &mut pass), PlayerHandle::from_u64(world.player_handle(first)));
    world.player_mut(last).unwrap().saved.mEnemies[1] = 0;
    assert_eq!(scan(&world, &mut pass), None, "new ally after the first power");
    world.player_mut(last).unwrap().saved.mEnemies[1] = 1;
    assert!(world.take_player(first).is_some());
    assert_eq!(scan(&world, &mut DeathPass::default()), PlayerHandle::from_u64(world.player_handle(last)));
    GameSession::publish(&mut world, WorldView::fixture(&published).fixture_records());
    assert_eq!(scan(&world, &mut DeathPass::default()), None, "published empty roster");
}

#[test]
fn a_dead_unit_is_not_killed_again() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default();
    kill(&mut h, UnitHandle::from_raw(1), true, false, false, sim_world);
    assert_eq!(h.ops(), [Trace::Read(Query::HitPoints)]);
}

#[test]
fn kill_releases_the_world_in_order() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default()
        .answer(Trace::Read(Query::HitPoints), 0, 10)
        .answer(Trace::Read(Query::UnitSet(0)), 0, 50)
        .answer(Trace::Read(Query::SetHasType(0)), 50, 1)
        .sequence(Trace::Read(Query::NumPlayers), 0, &[2, 2, 2])
        .answer(Trace::Read(Query::PlayerAt(0)), 0, 60)
        .answer(Trace::Read(Query::EnemyState(None)), 60, 1)
        .answer(Trace::SwapKind, 0, 0)
        .answer(Trace::Read(Query::Class(ClassField::Category)), 0, 0x19)
        .answer(Trace::AddDeadStatistic, 0, 3)
        .answer(Trace::Linked(LinkedUnit::LastAttacker), 0, 70)
        .sequence(Trace::Linked(LinkedUnit::Holder), 0, &[80, 80])
        .answer(Trace::Read(Query::Class(ClassField::AirTrafficType)), 0, 2)
        .answer(Trace::Linked(LinkedUnit::NextPart), 0, 90)
        .sequence(Trace::GoalQueueCount, 0, &[2, 2, 2]);
    kill(&mut h, UnitHandle::from_raw(1), true, false, false, sim_world);
    assert_eq!(h.count(Trace::UpdateFreeUnitPower), 2);
    assert!(h.log.contains(&(Trace::ResetStatistics, 0, 1, 0)));
    assert!(h.log.contains(&(Trace::LowerStatistics, 0, 3, 0)));
    assert!(h.log.contains(&(Trace::Dereference, 70, 0, 0)));
    assert!(h.log.contains(&(Trace::Dereference, 80, 0, 0)));
    assert!(h.log.contains(&(Trace::AtcRemoveCargo, 0, 2, 0)));
    assert!(h.log.contains(&(Trace::StartAction, 0, 6000, 0)));
    assert!(h.log.contains(&(Trace::KillPart, 90, 1, 0)));
    assert_eq!(h.count(Trace::ClearGoalQueue), 2);
    assert_eq!(h.count(Trace::CancelQueuedProduction), 1);
    assert_eq!(h.count(Trace::CreateDeathUnit), 0);
    // the order of the releases
    let ops = h.ops();
    let at = |op| ops.iter().position(|&o| o == op).unwrap();
    assert!(at(Trace::UnitTaken) < at(Trace::SwapKind));
    assert!(at(Trace::HolderRelease) < at(Trace::Link(Link::Holder)));
    assert_eq!(h.cancelled, Some(at(Trace::DropPath)));
    assert!(at(Trace::StartAction) < at(Trace::ActionChanged));
    assert_eq!(ops.last(), Some(&Trace::UnitKill));
    assert_eq!(h.log.last().unwrap().2, 1);
}

#[test]
fn death_spawn_and_remains_sample_the_camera_on_opposite_sides_of_the_callback() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default()
        .answer(Trace::Read(Query::HitPoints), 0, 10)
        .answer(Trace::Read(Query::Class(ClassField::HasDeathSpawn)), 0, 1)
        .answer(Trace::Read(Query::Class(ClassField::HasRemains)), 0, 1)
        .sequence(Trace::FreeCamera, 0, &[0, 1]);
    kill(&mut h, UnitHandle::from_raw(1), true, false, false, sim_world);
    let seen: Vec<_> = h
        .ops()
        .into_iter()
        .filter(|op| matches!(op, Trace::FreeCamera | Trace::CreateDeathUnit | Trace::CreateRemainsUnit))
        .collect();
    assert_eq!(seen, [Trace::FreeCamera, Trace::CreateDeathUnit, Trace::FreeCamera]);
}

#[test]
fn a_research_keeping_kill_suppresses_the_death_units_and_keeps_production() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default()
        .answer(Trace::Read(Query::HitPoints), 0, 10)
        .answer(Trace::Read(Query::Class(ClassField::HasDeathSpawn)), 0, 1)
        .answer(Trace::SwapKind, 0, 1);
    kill(&mut h, UnitHandle::from_raw(1), false, true, false, sim_world);
    assert_eq!(h.count(Trace::CreateDeathUnit), 0);
    assert_eq!(h.count(Trace::CancelQueuedProduction), 0);
    assert_eq!(h.count(Trace::AddDeadStatistic), 0);
    assert!(h.log.contains(&(Trace::StartAction, 0, 6003, 0)));
    assert!(h.log.contains(&(Trace::UnitTaken, 0, 1, 0)));
    assert_eq!(h.log.last().unwrap().2, 2);
}

#[test]
fn insurance_uses_the_live_power_set_and_unrounded_amount() {
    let mut world = crate::World::new();
    let mut db = [0u8; 184];
    db[0x68..0x6c].copy_from_slice(&1i32.to_le_bytes());
    db[0x8c..0x90].copy_from_slice(&(UNIT_TYPE_FARM as i32).to_le_bytes());
    crate::app::unit_sets::load_record_in(&mut world, &db);
    crate::app::unit_sets::link_in(&mut world);
    let id = crate::ids::ClassId::new(UNIT_TYPE_FARM as u16);
    let mut class = crate::world::UnitClass::new();
    class.fields.mUnitType = UNIT_TYPE_FARM as u32;
    world.unit_classes_mut().insert(id, class);
    let mut record = Box::new(crate::world::Unit::new(true));
    record.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
    let slot = crate::ids::PlayerId::new(1).unwrap();
    world.set_player(slot, Box::default());
    record.rts.mPlayer = Some(slot);
    record.unit.mUnitClass = Some(id);
    record.complex.mIsBuilt = false;
    let (uid, unit) = world.units_mut().insert(record, true);
    let index = (Insurance::POWER - crate::tech::civ::POWER_FIRST) as usize;
    assert_eq!(Insurance.resolve(&world, UnitHandle::from_u64(unit)), None);
    world.tech_mut().civ_mut().powers.resize(index + 1, Default::default());
    world.tech_mut().civ_mut().powers[index] =
        crate::tech::civ::EeTechCivPower { mID: Insurance::POWER, mUnitSet: 0, mAmount: 0.375, ..Default::default() };
    assert_eq!(Insurance.resolve(&world, UnitHandle::from_u64(unit)), None);
    world.units_mut().get_mut(uid).unwrap().complex.mIsBuilt = true;
    assert_eq!(Insurance.resolve(&world, UnitHandle::from_u64(unit)), None, "without the purchased power");
    let player = world.player_handle(slot);
    crate::units::player_civ::grant_for_test(&mut world, PlayerHandle::from_u64(player).unwrap(), Insurance::POWER);
    world.units_mut().get_mut(uid).unwrap().complex.mIsBuilt = false;
    assert_eq!(Insurance.resolve(&world, UnitHandle::from_u64(unit)), None, "unbuilt farm");
    world.units_mut().get_mut(uid).unwrap().complex.mIsBuilt = true;
    assert_eq!(Insurance.resolve(&world, UnitHandle::from_u64(unit)), Some(0.375));
    let mut activity = |killed, suppress| {
        death_activity(&mut crate::units::step::UnitStep::for_tick(&mut world, unit), killed, suppress)
    };
    assert_eq!(activity(false, false), None);
    assert_eq!(activity(true, true), None);
    assert_eq!(activity(true, false), Some(0.375));
    world.tech_mut().civ_mut().powers[index].mUnitSet = -1;
    assert_eq!(Insurance.resolve(&world, UnitHandle::from_u64(unit)), None);
}

#[test]
fn the_insurance_pays_a_covered_unit() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default()
        .answer(Trace::Read(Query::HitPoints), 0, 10)
        .answer(Trace::HasInsurance, 0, 1)
        .answer(Trace::GetInsurance, 0, 1)
        .answer(Trace::Read(Query::InUnitSet(0)), 0, 1)
        .answer(Trace::Read(Query::Class(ClassField::UnitType)), 0, 0x2a);
    kill(&mut h, UnitHandle::from_raw(1), true, false, false, sim_world);
    assert_eq!(h.count(Trace::PayInsurance), 0, "an unbuilt farm is not covered");
    let mut h = h.answer(Trace::Read(Query::Built), 0, 1);
    kill(&mut h, UnitHandle::from_raw(1), true, false, false, sim_world);
    // (the power record is the host's to fill: the mock leaves its amount 0)
    assert!(h.log.contains(&(Trace::PayInsurance, 0, bits(0.0), 0)));
}

#[test]
fn link_drain_pauses_before_clearing_the_last_holder_and_resumes_in_order() {
    use crate::units::{cu_records::Release, step::UnitStep};
    let mut world = crate::World::new();
    let mut add = || world.units_mut().insert(Box::new(crate::world::Unit::new(false)), false);
    let (source, unit) = add();
    let (old, old_handle) = add();
    let (next, _) = add();
    let (fresh, _) = add();
    world.units_mut().add_holder(next);
    world.units_mut().add_holder(fresh);
    let cx = &mut world.units_mut().get_mut(source).unwrap().complex;
    cx.mOwner = Some(old);
    cx.mLastAttacker = Some(next);
    let mut drain = LinkDrain::default();
    let slots = [LinkSlot::Owner, LinkSlot::LastAttacker];
    let last = drain.advance(UnitStep::new(&mut world, unit, false), &slots).unwrap();
    assert_eq!(last.unit, UnitHandle::from_u64(old_handle));
    assert_eq!(last.release, Release::Simple);
    assert_eq!(world.units().get(source).unwrap().complex.mOwner, Some(old));
    assert_eq!(world.units().holders(next), Some(2));
    world.units_mut().remove(old);
    world.units_mut().get_mut(source).unwrap().complex.mLastAttacker = Some(fresh);
    assert!(drain.advance(UnitStep::new(&mut world, unit, false), &slots).is_none());
    let cx = &world.units().get(source).unwrap().complex;
    assert_eq!((cx.mOwner, cx.mLastAttacker), (None, None));
    assert_eq!(world.units().holders(next), Some(2));
    assert_eq!(world.units().holders(fresh), Some(1));
}

#[test]
fn invalidation_rechecks_build_targets_before_releasing_the_owner() {
    use crate::units::step::UnitStep;
    let mut world = crate::World::new();
    let mut add = || world.units_mut().insert(Box::new(crate::world::Unit::new(false)), false);
    let (source, unit) = add();
    let (old, old_handle) = add();
    let (next, _) = add();
    let (owner, _) = add();
    world.units_mut().add_holder(next);
    world.units_mut().add_holder(owner);
    let cx = &mut world.units_mut().get_mut(source).unwrap().complex;
    cx.mOwner = Some(owner);
    cx.mCitizenBuildQueue = vec![Some(old), Some(next)];
    let mut drain = LinkDrain { targets: Some(0), ..Default::default() };
    let last = drain.advance(UnitStep::new(&mut world, unit, false), &[LinkSlot::Owner]).unwrap();
    assert_eq!(last.unit, UnitHandle::from_u64(old_handle));
    assert_eq!(world.units().holders(owner), Some(2));
    let queue = &mut world.units_mut().get_mut(source).unwrap().complex.mCitizenBuildQueue;
    assert_eq!(queue.len(), 2);
    queue.truncate(1);
    assert!(drain.advance(UnitStep::new(&mut world, unit, false), &[LinkSlot::Owner]).is_none());
    assert_eq!(world.units().holders(next), Some(2));
    assert_eq!(world.units().holders(owner), Some(1));
    assert!(world.units().get(source).unwrap().complex.mCitizenBuildQueue.is_empty());
}

#[test]
fn invalidate_releases_every_reference() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default()
        .answer(Trace::Read(Query::Research), 0, 5)
        .sequence(Trace::Read(Query::TargetCount), 0, &[2, 2, 2])
        .sequence(Trace::Read(Query::PatrolGroup), 0, &[7, 0])
        .answer(Trace::Linked(LinkedUnit::NextPart), 0, 9)
        .answer(Trace::IsLandBuilding, 0, 1);
    invalidate(&mut h, UnitHandle::from_raw(1), sim_world);
    assert!(h.log.contains(&(Trace::PlayEffect, 0, 100000, 0)));
    assert_eq!(h.count(Trace::BuildTargetDereference), 2);
    assert_eq!(h.count(Trace::PatrolRemove), 1);
    assert_eq!(h.count(Trace::PatrolDereference), 0);
    assert!(h.log.contains(&(Trace::Dereference, 9, 0, 0)));
    assert_eq!(h.count(Trace::Link(Link::NextPart)), 1);
    assert_eq!(h.count(Trace::Link(Link::Mine)), 0);
    assert_eq!(h.count(Trace::Link(Link::Owner)), 2);
    // the held units released by cu_world.rs (no held unit here: the list cleared)
    assert_eq!(h.count(Trace::SetClearHeld), 1);
    assert_eq!(h.count(Trace::UnloadButtons), 0, "an unbuilt building keeps its buttons");
    assert_eq!(h.ops().last(), Some(&Trace::SetFoundation));
}

#[test]
fn start_production_starts_the_first_available_entry() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default()
        .answer(Trace::Read(Query::Built), 0, 1)
        .answer(Trace::Read(Query::Technology(0)), 0, 300)
        .answer(Trace::ResearchNode, 0, 40)
        .answer(Trace::NodeAvailable, 40, 1)
        .answer(Trace::CanProduce, 0, 1)
        .answer(Trace::NodeMakesUnit, 40, 1)
        .answer(Trace::NodeUnitClass, 40, 12)
        .answer(Trace::Read(Query::LookupClass(0)), 0, 120)
        .answer(Trace::BuildTimeScale, 0, bits(1.5))
        .answer(Trace::NodeBuildTime, 40, 7);
    start_production(&mut h, UnitHandle::from_raw(1), sim_world);
    assert!(h.log.contains(&(Trace::PlayEffect, 0, 300, 0)));
    assert!(h.log.contains(&(Trace::SetProductionTime, 0, 10, 0)), "7 * 1.5 rounds to even");
    assert_eq!(h.jit_count, 0);
    assert_eq!(h.ops().last(), Some(&Trace::SetRemoveProduction));
    assert_eq!(h.count(Trace::Random), 0, "no draw for a class other than the citizen");
}

#[test]
fn aircraft_admission_precedes_the_citizen_draw() {
    let sim_world = &mut crate::World::new();
    let mut host = Mock::default()
        .answer(Trace::Read(Query::Built), 0, 1)
        .answer(Trace::Read(Query::Technology(0)), 0, 300)
        .answer(Trace::ResearchNode, 0, 40)
        .answer(Trace::NodeAvailable, 40, 1)
        .answer(Trace::CanProduce, 0, 1)
        .answer(Trace::NodeMakesUnit, 40, 1)
        .answer(Trace::NodeUnitClass, 40, 12)
        .answer(Trace::Read(Query::LookupClass(0)), 0, 120)
        .answer(Trace::BuildTimeScale, 0, bits(1.5))
        .answer(Trace::ClassIsAircraft, 120, 1)
        .answer(Trace::Read(Query::SelectedClass(None, ClassField::Weight)), 120, 4)
        .answer(Trace::Read(Query::SelectedClass(None, ClassField::UnsignedType)), 120, UNIT_TYPE_CITIZEN)
        .answer(Trace::Random, 0, bits(0.5))
        .sequence(Trace::Read(Query::AtcCargoRoom(None)), 120, &[3, 4]);
    start_production(&mut host, UnitHandle::from_raw(1), sim_world);
    assert_eq!(host.count(Trace::Random), 0);
    assert_eq!(host.count(Trace::PlayEffect), 0);
    assert_eq!(host.count(Trace::SetRemoveProduction), 0);
    start_production(&mut host, UnitHandle::from_raw(1), sim_world);
    assert_eq!(host.count(Trace::Random), 1);
    let ops = host.ops();
    let at = |op| ops.iter().position(|&x| x == op).unwrap();
    assert!(at(Trace::Random) < at(Trace::PlayEffect));
    assert!(at(Trace::PlayEffect) < at(Trace::SetProductionTime));
    assert!(at(Trace::SetProductionTime) < at(Trace::SetRemoveProduction));
}

#[test]
fn production_notifications_precede_refunds_and_final_queue_removal() {
    let sim_world = &mut crate::World::new();
    let mut host = Mock::default()
        .answer(Trace::Read(Query::Built), 0, 1)
        .sequence(Trace::Read(Query::Technology(0)), 0, &[300, 301, 301])
        .sequence(Trace::ResearchNode, 0, &[40, 41, 41])
        .answer(Trace::NodeAvailable, 41, 1)
        .answer(Trace::CanProduce, 0, 1);
    let Some(ProductionPause::Notice(_, refund)) =
        ProductionPhase::Start.advance(&mut (&mut host, UnitHandle::from_raw(1), &mut *sim_world))
    else {
        panic!("missing removal notice")
    };
    assert_eq!(host.count(Trace::SetRemoveProduction), 1);
    assert_eq!(host.count(Trace::RefundTechnology), 0);
    let Some(ProductionPause::Play { technology: 301, time, .. }) =
        refund.advance(&mut (&mut host, UnitHandle::from_raw(1), &mut *sim_world))
    else {
        panic!("missing next order")
    };
    assert_eq!(host.count(Trace::RefundTechnology), 1);
    assert_eq!(host.count(Trace::Read(Query::Built)), 2);
    assert_eq!(host.count(Trace::SetProductionTime), 0);
    let Some(ProductionPause::Notice(_, remove)) =
        ProductionPhase::SetTime(time).advance(&mut (&mut host, UnitHandle::from_raw(1), &mut *sim_world))
    else {
        panic!("missing start notice")
    };
    assert_eq!(host.count(Trace::SetProductionTime), 1);
    assert_eq!(host.count(Trace::SetRemoveProduction), 1);
    assert!(remove.advance(&mut (&mut host, UnitHandle::from_raw(1), &mut *sim_world)).is_none());
    assert_eq!(host.count(Trace::SetRemoveProduction), 2);
}

#[test]
fn start_production_refunds_unavailable_entries() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default()
        .answer(Trace::Read(Query::Built), 0, 1)
        .sequence(Trace::Read(Query::Technology(0)), 0, &[300, 301])
        .sequence(Trace::ResearchNode, 0, &[40, 41])
        .sequence(Trace::Read(Query::QueueEmpty), 0, &[0, 1, 1]);
    start_production(&mut h, UnitHandle::from_raw(1), sim_world);
    assert_eq!(h.count(Trace::RefundTechnology), 2);
    assert!(h.log.contains(&(Trace::RefundTechnology, 41, bits(1.0), 0)));
    assert_eq!(h.jit_count, 2);
}

impl Completion {
    fn resume(&mut self, world: &mut crate::World) -> PartAction {
        self.advance(crate::units::step::UnitStep::for_tick(world, self.part), |_| PartAction::Done)
    }
}

#[test]
fn site_completion_runs_after_payment_and_resumes_without_repaying() {
    use crate::units::step::UnitStep;
    let mut world = crate::World::new();
    let mut building = Box::new(crate::world::Unit::new(true));
    building.complex.mIsBuilt = true;
    let (key, unit) = world.units_mut().insert(building, false);
    let mut walk = Completion {
        part: UnitHandle::from_u64(unit),
        phase: PartPhase::Inspect,
        update_sight: true,
        load_buttons: true,
    };
    let first = walk.advance(UnitStep::for_tick(&mut world, unit), |w| {
        assert!(w.units().get(key).unwrap().complex.mIsPaidFor);
        PartAction::Refresh
    });
    assert_eq!(first, PartAction::Refresh);
    world.units_mut().get_mut(key).unwrap().complex.mIsPaidFor = false;
    let resumed = walk.advance(UnitStep::for_tick(&mut world, unit), |w| {
        assert!(!w.units().get(key).unwrap().complex.mIsPaidFor);
        PartAction::Done
    });
    assert_eq!(resumed, PartAction::Done);
}

#[test]
fn spawned_completion_resolves_the_current_complex_generation_before_building() {
    let mut world = crate::World::new();
    let (part, handle) = world.units_mut().insert(Box::new(crate::world::Unit::new(false)), false);
    let (head, _) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    world.units_mut().get_mut(part).unwrap().unit.mComplexUnit = Some(head);
    let begin = || Completion {
        part: UnitHandle::from_u64(handle),
        phase: PartPhase::ResolveComplex,
        update_sight: false,
        load_buttons: true,
    };
    world.units_mut().remove(head);
    let (replacement, live) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    world.units_mut().get_mut(replacement).unwrap().complex.mIsBuilt = false;
    assert_eq!(begin().resume(&mut world), PartAction::Done);
    assert!(!world.units().get(replacement).unwrap().complex.mIsBuilt);
    world.units_mut().get_mut(part).unwrap().unit.mComplexUnit = Some(replacement);
    let mut completion = begin();
    assert_eq!(completion.resume(&mut world), PartAction::Refresh);
    assert_eq!(completion.part, UnitHandle::from_u64(live));
    assert!(world.units().get(replacement).unwrap().complex.mIsBuilt);
}

#[test]
fn completion_restores_sight_then_notifies_and_replants_each_live_granary_before_payment() {
    use crate::world::outputs::Output;
    let mut world = crate::World::new();
    let slot = crate::ids::PlayerId::new(1).unwrap();
    world.set_player(slot, Box::default());
    let player = world.player_handle(slot);
    let mut granary = |kind: i64, id: u32| {
        let class_id = crate::ids::ClassId::new(kind as u16);
        let mut class = crate::world::UnitClass::new();
        class.fields.mUnitType = kind as u32;
        class.fields.mCategory = 0x13;
        world.unit_classes_mut().insert(class_id, class);
        let mut record = Box::new(crate::world::Unit::new(true));
        record.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        record.rts.mPlayer = Some(slot);
        record.rts.mUnitID = id;
        record.unit.mUnitClass = Some(class_id);
        record.complex.mIsBuilt = false;
        record.complex.mIsPaidFor = false;
        world.units_mut().insert(record, true)
    };
    let (first, unit) = granary(UNIT_TYPE_GRANARY, 0x8000_0001);
    let (second, next) = granary(UNIT_TYPE_GRANARY_IMPROVED, 555);
    world.units_mut().get_mut(first).unwrap().complex.mNextPart = Some(second);
    let mut walk = Completion {
        part: UnitHandle::from_u64(unit),
        phase: PartPhase::Inspect,
        update_sight: true,
        load_buttons: true,
    };
    for (key, handle, id) in [(first, unit, 0x8000_0001), (second, next, 555)] {
        assert_eq!(walk.resume(&mut world), PartAction::Sight { on: false });
        assert_eq!(walk.part, UnitHandle::from_u64(handle));
        assert!(!world.units().get(key).unwrap().complex.mIsBuilt);
        assert_eq!(walk.resume(&mut world), PartAction::Sight { on: true });
        assert!(world.units().get(key).unwrap().complex.mIsBuilt);
        assert_eq!(walk.resume(&mut world), PartAction::Notify { player: PlayerHandle::from_u64(player) });
        assert!(world.take_outputs().is_none());
        assert_eq!(walk.resume(&mut world), PartAction::Refresh);
        assert!(
            matches!(world.take_outputs().unwrap().as_slice(),[Output::ProposeReplant{unit_id}] if unit_id.raw()==id)
        );
        assert!(!world.units().get(key).unwrap().complex.mIsPaidFor);
    }
    assert_eq!(walk.resume(&mut world), PartAction::Done);
    for key in [first, second] {
        assert!(world.units().get(key).unwrap().complex.mIsPaidFor);
    }
    let mut removal = Completion {
        part: UnitHandle::from_u64(unit),
        phase: PartPhase::Clear,
        update_sight: true,
        load_buttons: true,
    };
    assert_eq!(removal.resume(&mut world), PartAction::Done);
    assert!(world.take_outputs().is_none());
    for key in [first, second] {
        let part = &world.units().get(key).unwrap().complex;
        assert!(!part.mIsBuilt);
        assert!(part.mIsPaidFor);
    }
}

#[test]
fn completion_resolves_the_live_granary_id_after_notification_even_without_buttons() {
    let mut world = crate::World::new();
    let slot = crate::ids::PlayerId::new(1).unwrap();
    world.set_player(slot, Box::default());
    let player = world.player_handle(slot);
    let mut record = Box::new(crate::world::Unit::new(true));
    record.rts.mPlayer = Some(slot);
    record.complex.mIsBuilt = false;
    record.complex.mIsPaidFor = false;
    let (key, unit) = world.units_mut().insert(record, true);
    let mut walk = Completion {
        part: UnitHandle::from_u64(unit),
        phase: PartPhase::Inspect,
        update_sight: false,
        load_buttons: false,
    };
    assert_eq!(walk.resume(&mut world), PartAction::Notify { player: PlayerHandle::from_u64(player) });
    let class_id = crate::ids::ClassId::new(3);
    let mut class = crate::world::UnitClass::new();
    class.fields.mUnitType = UNIT_TYPE_GRANARY as u32;
    world.unit_classes_mut().insert(class_id, class);
    let part = world.units_mut().get_mut(key).unwrap();
    part.rts.mUnitID = 89;
    part.unit.mUnitClass = Some(class_id);
    assert_eq!(walk.resume(&mut world), PartAction::Refresh);
    assert!(matches!(
        world.take_outputs().unwrap().as_slice(),
        [crate::world::outputs::Output::ProposeReplant { unit_id }] if unit_id.raw()==89
    ));
    assert!(!world.units().get(key).unwrap().complex.mIsPaidFor);
    assert_eq!(walk.resume(&mut world), PartAction::Done);
    assert!(world.units().get(key).unwrap().complex.mIsPaidFor);
}

#[test]
fn a_dying_unit_refuses_other_actions() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default().answer(Trace::Read(Query::HasCommand), 0, 1).answer(Trace::CommandType, 0, 6001);
    start_action(&mut h, UnitHandle::from_raw(1), 2000, sim_world);
    assert_eq!(h.count(Trace::SetCommand), 0);
    h = h.answer(Trace::SetCommand, 0, 73);
    start_action(&mut h, UnitHandle::from_raw(1), 6005, sim_world);
    assert_eq!(h.log.last(), Some(&(Trace::ApplyCommand, 73, 0, 0)));
    assert!(h.log.contains(&(Trace::SetCommand, 0, 6005, 0)));
    let mut h = h.answer(Trace::IsLandBuilding, 0, 1);
    start_action(&mut h, UnitHandle::from_raw(1), 2000, sim_world);
    assert!(h.log.contains(&(Trace::SetCommand, 0, 2000, 0)));
}

#[test]
fn set_animation_plays_the_frames_sound() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default()
        .answer(Trace::Model, 0, 30)
        .answer(Trace::ModelStartFrame, 30, 4)
        .answer(Trace::ModelLastFrame, 30, 9)
        .answer(Trace::ModelFrame, 0, 4)
        .answer(Trace::ModelSound2Frame, 30, 4)
        .answer(Trace::ModelSound1Frame, 30, 3)
        .answer(Trace::ModelSound2, 30, 44);
    set_animation(&mut h, UnitHandle::from_raw(1), 3, -1, false, sim_world);
    assert!(h.log.contains(&(Trace::SetModelFrame, 0, 4, 0)));
    assert!(h.log.contains(&(Trace::SetNextFrame, 0, 5, 0)));
    assert!(h.log.contains(&(Trace::PlayFrameSound, 44, 0, 0)));
    // the same death animation again: nothing
    let mut h = Mock::default().answer(Trace::Read(Query::Animation), 0, 0xd);
    set_animation(&mut h, UnitHandle::from_raw(1), 0xd, 2, false, sim_world);
    assert_eq!(h.ops(), [Trace::Model, Trace::Read(Query::Animation)]);
}

#[test]
fn insurance_notices_pass_the_thresholds() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default()
        .sequence(Trace::UnitPlayer, 0, &[60, 60])
        .answer(Trace::ClassTechNode, 60, 40)
        .answer(Trace::CurrentPlayerHandle, 0, 60)
        .sequence(Trace::InsuranceSound, 0, &[120, 0])
        // food 90 -> 150 (passes 100: shown 100), wood 0 -> 10 (under 20: shown as is), the rest unchanged
        .sequence(Trace::RefundTotal, 60, &[90, 0, 0, 0, 0, 90, 0, 0, 0, 0, 150, 10, 0, 0, 0]);
    pay_insurance(&mut h, UnitHandle::from_raw(1), 0.5, sim_world);
    // one notice each for food and wood (units round 22: the text is cu_small.rs insurance_text's)
    assert_eq!(h.count(Trace::SInsuranceChatLine), 2);
    let cues: Vec<_> = h
        .log
        .iter()
        .filter_map(|&(op, handle, _, _)| {
            matches!(op, Trace::SInsuranceChatLine | Trace::InsuranceSound | Trace::PlayAtVolume)
                .then_some((op, handle))
        })
        .collect();
    assert_eq!(
        cues,
        [
            (Trace::SInsuranceChatLine, 60),
            (Trace::InsuranceSound, 0),
            (Trace::PlayAtVolume, 120),
            (Trace::SInsuranceChatLine, 60),
            (Trace::InsuranceSound, 0)
        ]
    );
    assert!(h.log.contains(&(Trace::RefundTechnology, 40, bits(0.5), 0)));
    assert_eq!(h.count(Trace::DisbandEffect), 1);
}

#[test]
fn contacts_are_mutual_ordered_and_retained_once_per_layer() {
    use crate::{
        ids::ClassId,
        world::{Map, Unit, UnitClass},
        World,
    };
    let mut world = World::new();
    let class = ClassId::new(1);
    let mut fields = UnitClass::new();
    fields.fields.mInnerCollisionSphere = 0.5;
    world.unit_classes_mut().insert(class, fields);
    let mut make = || {
        let mut unit = Box::new(Unit::new(true));
        unit.unit.mHitPoints = 5;
        unit.unit.mUnitClass = Some(class);
        unit.complex.mIsCollidable = 1;
        unit.rts.mObjectKind.mValue = super::super::kinds::EE_OBJECT_COMPLEX_UNIT;
        unit.physical_model.location.m[0][3] = 1.5;
        unit.physical_model.location.m[1][3] = 1.5;
        let (id, h) = world.units_mut().insert(unit, true);
        world.units_mut().get_mut(id).unwrap().unit.mComplexUnit = Some(id);
        (id, h)
    };
    let ((actor, unit), (first, a), (last, b), (hidden, c), (other, d)) = (make(), make(), make(), make(), make());
    world.units_mut().get_mut(hidden).unwrap().complex.mIsFoundation = true;
    let mut second = UnitClass::new();
    second.fields.mDomains = 8;
    world.unit_classes_mut().insert(ClassId::new(2), second);
    world.units_mut().get_mut(other).unwrap().unit.mUnitClass = Some(ClassId::new(2));
    let mut map = Box::new(Map::new(1.));
    map.rts.mSize = 4;
    map.reserve_tiles(4);
    map.reset_grid(16);
    for (x, y, h) in [(1, 1, a), (1, 2, c), (2, 1, d), (2, 2, b)] {
        let (index, _) = map.take_next_tile(0.).unwrap();
        map.set_grid_slot(x, y, Some(index));
        map.tile_mut(x as i64, y as i64).unwrap().add_unit_raw(UnitHandle::from_u64(h).unwrap());
    }
    world.install_map(map);
    let u = world.units_mut().get_mut(actor).unwrap();
    u.rts.mIsValid = true;
    u.rts.mTileX = 1;
    u.tile_node = Some(Default::default());
    assert!(crate::units::step::UnitStep::for_tick(&mut world, unit).place_and_refresh(0, 1).is_none());
    assert_eq!(world.units().get(actor).unwrap().contacts(), [b, a]);
    find_contacts_in(&mut world, UnitHandle::from_u64(unit));
    assert_eq!(world.units().get(actor).unwrap().contacts(), [b, a]);
    assert_eq!(world.units().holders(actor), Some(3));
    for id in [first, last] {
        assert_eq!(world.units().get(id).unwrap().contacts(), [unit]);
        assert_eq!(world.units().holders(id), Some(2));
    }
    for id in [hidden, other] {
        assert_eq!(world.units().holders(id), Some(1));
    }
    // The second placement must defer rebuilding until both old holders are released.
    assert!(crate::units::step::UnitStep::for_tick(&mut world, unit).place_and_refresh(0, 1).is_some());
    assert!(world.units().get(actor).unwrap().contacts().is_empty());
    assert!(world.units().get(last).unwrap().contacts().is_empty());
    assert_eq!(world.units().get(first).unwrap().contacts(), [unit]);
}

#[test]
fn floor_is_the_originals() {
    assert_eq!(floor(10.0), 10);
    assert_eq!(floor(10.5), 10);
    assert_eq!(floor(11.5), 11);
    assert_eq!(floor(-0.5), -1);
    assert_eq!(floor(-1.5), -2);
}

#[test]
fn animation_and_command_use_the_live_unit_and_preserve_repeated_swim() {
    use crate::units::step::UnitStep;
    let mut world = crate::World::new();
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.complex.mIsFoundation = true;
    unit.complex.mCommand = crate::ids::ActionHandle::from_u64(7);
    unit.complex.mSound = crate::ids::SoundInstanceHandle::from_raw(2);
    let (id, handle) = world.units_mut().insert(unit, true);
    UnitStep::new(&mut world, handle, false).install_command(5);
    assert!(world.units().get(id).unwrap().complex.mCommand.is_none());
    assert_eq!(UnitStep::new(&mut world, handle, false).switch_part(0xd, true), Some(true));
    assert_eq!(UnitStep::new(&mut world, handle, false).switch_part(0xd, false), None);
    assert!(world.units().get(id).unwrap().complex.mIsAnimationPaused);
    assert!(UnitStep::new(&mut world, handle, false).advance_animation(-1));
    assert_eq!(world.units().get(id).unwrap().complex.mNextFrame, -1);
    assert_eq!(UnitStep::new(&mut world, 0, false).switch_part(2, false), Some(false));
}

#[test]
fn area_templates_keep_their_owner_but_recheck_each_upgrade_slot() {
    fn data(bonus: i32) -> std::sync::Arc<ee_data::tables::SimulationData> {
        let mut data = ee_data::tables::SimulationData::default();
        data.variants.push(Default::default());
        data.variants.push(ee_data::tables::EeDataGameVariantFields { mMoraleBonus: bonus, ..Default::default() });
        std::sync::Arc::new(data)
    }

    let mut world = crate::World::new();
    world.install_data(data(2));
    world.set_game_variant(1);
    let mut stats = crate::world::UnitClassUpgrade::new(None);
    stats.fields.mAreaEffectTemplates = [-1, 0, 2, 3];
    let key = world.register_upgrade(stats);
    assert!(AreaTemplate::read(&world, key.raw_u64(), 0).is_none());
    assert!(AreaTemplate::read(&world, key.raw_u64(), 1).is_none());
    let first = AreaTemplate::read(&world, key.raw_u64(), 2).unwrap();
    world.install_data(data(5));
    world.upgrade_mut(key).unwrap().fields.mAreaEffectTemplates[3] = 9;
    let second = AreaTemplate::read(&world, key.raw_u64(), 3).unwrap();
    world.set_game_variant(0);
    assert_eq!((first.index, second.index), (2, 9));
    assert_eq!((first.variant.morale_bonus(), second.variant.morale_bonus()), (2, 5));
    assert!(std::sync::Arc::ptr_eq(&first.records, &world.shared.areas));
    assert!(std::sync::Arc::ptr_eq(&first.records, &second.records));
    world.remove_upgrade(key);
    assert!(AreaTemplate::read(&world, key.raw_u64(), 3).is_none());
}

#[test]
fn citizen_choice_defers_the_draw_and_preserves_the_missing_class_fallback() {
    let mut world = crate::World::new();
    let expected = ee_base::random::URandom::new(17);
    world.restore_gameplay_seed(expected.seed);
    let mut class = crate::world::UnitClass::new();
    class.fields.mUnitType = UNIT_TYPE_CITIZEN as u32;
    let id = crate::ids::ClassId::new(3);
    world.unit_classes_mut().insert(id, class);
    let mut unit = crate::world::Unit::new(true);
    unit.unit.mUnitClass = Some(id);
    let handle = world.units_mut().insert(Box::new(unit), true).1;
    let citizen = |unit, slot| {
        let target = crate::units::unit_queries::UnitQueries { unit, class: None }.resolve(&world);
        let class = Query::LookupClass(slot).get(&world, unit) as u64;
        Product::admit_class(target, UnitClassHandle::from_u64(class), 1.).unwrap().citizen
    };
    assert!(!citizen(0, 4));
    assert!(citizen(handle, 3));
    assert!(citizen(handle, 4));
    let query = crate::units::unit_queries::UnitQueries { unit: handle, class: None };
    let ordinary = Product::admit(query.resolve(&world), 0).unwrap();
    assert_eq!(ordinary.scale, 1.);
    assert!(!ordinary.citizen);
    assert_eq!(world.gameplay_seed(), expected.seed);
}

#[test]
fn insurance_credits_live_totals_and_resumes_after_each_notice() {
    let mut world = crate::World::new();
    let key = crate::ids::PlayerId::new(1).unwrap();
    let mut player = Box::new(crate::world::Player::new());
    let handle = world.name_player(&mut player);
    player.saved.mInsuranceRefunds = [99, 10, 0, 0, 0];
    player.saved.mResourceCaps = [1, 1, 10, 10, 10, 10, 10];
    world.set_player(key, player);
    let before = RefundBalances(Some(handle)).resolve(&world, None);
    let player = world.player_mut(key).unwrap();
    player.saved.mInsuranceRefunds[0] = 199;
    player.saved.mResourceCaps[2] = 120;
    before.credit(&mut world, Some(handle));
    assert_eq!(world.player(key).unwrap().saved.mInsuranceRefunds, [309, 10, 0, 0, 0]);
    let mut notice = NextNotice { player: Some(handle), before: before.totals, start: 0 };
    let first = notice.resolve(&world, None).unwrap();
    assert_eq!((first.index, first.shown), (0, 300));
    assert_eq!(first.colour, Some(crate::world::PlayerView::from_player(world.player(key).unwrap()).color()));
    notice.start = 1;
    world.player_mut(key).unwrap().saved.mInsuranceRefunds[1] = 19;
    world.player_mut(key).unwrap().objects.mColor.red = 0.75;
    let second = notice.resolve(&world, None).unwrap();
    assert_eq!((second.index, second.shown), (1, 19));
    assert_eq!(second.colour.unwrap()[0], 0.75);
    notice.start = 2;
    assert_eq!(notice.resolve(&world, None), None);
}

#[test]
fn completion_pays_existing_parts_together_and_reloads_the_link_after_buttons() {
    let mut world = crate::World::new();
    let (first, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    let (second, _) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    let (third, last) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    for (key, next) in [(first, second), (second, third)] {
        let part = &mut world.units_mut().get_mut(key).unwrap().complex;
        part.mIsBuilt = true;
        part.mNextPart = Some(next);
        part.mIsPaidFor = false;
    }
    let fresh = &mut world.units_mut().get_mut(third).unwrap().complex;
    fresh.mIsBuilt = false;
    fresh.mIsPaidFor = false;
    let mut walk = Completion {
        part: UnitHandle::from_u64(unit),
        phase: PartPhase::Inspect,
        update_sight: false,
        load_buttons: true,
    };
    assert_eq!(walk.resume(&mut world), PartAction::Refresh);
    assert_eq!(walk.part, UnitHandle::from_u64(last));
    assert!(world.units().get(first).unwrap().complex.mIsPaidFor);
    assert!(world.units().get(second).unwrap().complex.mIsPaidFor);
    assert!(world.units().get(third).unwrap().complex.mIsBuilt);
    assert!(!world.units().get(third).unwrap().complex.mIsPaidFor);

    let (extra, extra_handle) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    world.units_mut().get_mut(extra).unwrap().complex.mIsBuilt = false;
    world.units_mut().get_mut(third).unwrap().complex.mNextPart = Some(extra);
    assert_eq!(walk.resume(&mut world), PartAction::Refresh);
    assert_eq!(walk.part, UnitHandle::from_u64(extra_handle));
    assert!(world.units().get(third).unwrap().complex.mIsPaidFor);
    assert_eq!(walk.resume(&mut world), PartAction::Done);
    assert!(world.units().get(extra).unwrap().complex.mIsPaidFor);
}

#[test]
fn animation_wrap_uses_the_graphic_after_model_replacement() {
    let request = AnimationChange { part: 2, requested: 8, paused: true };
    let mut fields = ee_data::tables::graphic_object_default();
    fields.mStartFrames[2] = 5;
    fields.mLastFrames[2] = 9;
    assert_eq!(request.next_frame(request.requested, Some(&fields)), 9);
    fields.mLastFrames[2] = 8;
    assert_eq!(request.next_frame(request.requested, Some(&fields)), 5);
    assert!(request.paused);
    assert_eq!(request.next_frame(0, None), 0);
    assert_eq!(request.next_frame(i64::MAX, None), 0);
}

#[test]
fn location_resets_search_before_even_a_rejected_command() {
    use crate::units::step::UnitStep;
    let mut world = crate::World::new();
    let mut actor = Box::new(crate::world::Unit::new(true));
    actor.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
    let (id, unit) = world.units_mut().insert(actor, false);
    let mut step = UnitStep::for_tick(&mut world, unit);
    step.world.units_mut().get_mut(id).unwrap().complex.mTargetSearchTimer = 7;
    let destination = crate::units::location::EeUnitsLocationGoal { location: [8., 5., 0.], ..Default::default() };
    let movement = MovementCommand::Location(destination).request(&mut step);
    assert_eq!(movement, 8000);
    assert!(!accepts_action(ACTION_DYING, movement as u32));
    assert_eq!(step.world.units().get(id).unwrap().complex.mTargetSearchTimer, 0);
}

#[test]
fn displacement_drops_the_path_before_even_a_rejected_idle_change() {
    use crate::units::step::UnitStep;
    let mut world = crate::World::new();
    let mut actor = Box::new(crate::world::Unit::new(true));
    actor.complex.mCollisionResolutionCount = 7.;
    actor.waypoints = Some(Box::default());
    actor.waypoints.as_mut().unwrap().add([4., 1., 0.], [0.; 3]);
    let (id, unit) = world.units_mut().insert(actor, false);
    let mut step = UnitStep::for_tick(&mut world, unit);
    assert_eq!(MovementCommand::Prepare.request(&mut step), 8000);
    assert!(!step.world.units().get(id).unwrap().waypoints.as_ref().unwrap().is_empty());
    let wanted = MovementCommand::Displaced.request(&mut step);
    assert_eq!(wanted, 5000);
    assert!(!accepts_action(ACTION_DYING, wanted as u32));
    let row = world.units().get(id).unwrap();
    assert!(row.waypoints.as_ref().unwrap().is_empty());
    assert_eq!(row.complex.mCollisionResolutionCount, 0.);
}

#[test]
fn invalidated_building_unloads_buttons_only_when_built_or_clearing_a_foundation() {
    let mut w = crate::World::new();
    let slot = crate::ids::ClassId::new(1);
    let mut building = crate::world::UnitClass::new();
    building.fields.mCategory = 2;
    w.unit_classes_mut().insert(slot, building);
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
    unit.unit.mUnitClass = Some(slot);
    unit.complex.mIsBuilt = false;
    unit.complex.mIsFoundation = true;
    let (id, handle) = w.units_mut().insert(unit, true);
    assert!(!UnloadButtons.resolve(&w, UnitHandle::from_u64(handle)));
    w.units_mut().get_mut(id).unwrap().complex.mIsBuilt = true;
    assert!(UnloadButtons.resolve(&w, UnitHandle::from_u64(handle)));
    w.units_mut().get_mut(id).unwrap().complex.mIsBuilt = false;
    w.shared.begin_shutdown();
    assert!(UnloadButtons.resolve(&w, UnitHandle::from_u64(handle)));
    w.units_mut().get_mut(id).unwrap().complex.mIsFoundation = false;
    assert!(!UnloadButtons.resolve(&w, UnitHandle::from_u64(handle)));
}

#[test]
fn dying_waits_for_animation_cleanup_but_an_invalid_heal_only_drops_the_path() {
    use crate::units::step::UnitStep;
    let mut world = crate::World::new();
    let mut actor = Box::new(crate::world::Unit::new(true));
    actor.complex.mIsCommandable = true;
    actor.complex.mCollisionResolutionCount = 2.;
    let (key, handle) = world.units_mut().insert(actor, false);
    let mut step = UnitStep::for_tick(&mut world, handle);
    assert!(ActionAnimation::Heal.begin(&mut step).is_none());
    let actor = step.world.units().get(key).unwrap();
    assert_eq!(actor.complex.mCollisionResolutionCount, 0.);
    assert!(actor.complex.mIsCommandable);
    let after = ActionAnimation::Dying.begin(&mut step).unwrap();
    let actor = step.world.units_mut().get_mut(key).unwrap();
    assert_eq!(actor.complex.mCurrentPhysicsAction, 2);
    assert!(actor.complex.mIsCommandable);
    actor.complex.mCollisionResolutionCount = 8.;
    after.finish(UnitStep::for_tick(&mut world, handle));
    let actor = world.units().get(key).unwrap();
    assert_eq!(actor.complex.mCollisionResolutionCount, 0.);
    assert!(!actor.complex.mIsCommandable);
}

#[test]
fn a_blocker_destructor_can_redirect_the_final_resource_release() {
    use crate::units::step::UnitStep;
    let mut world = crate::World::new();
    let mut add = || world.units_mut().insert(Box::new(crate::world::Unit::new(false)), false);
    let (source, unit) = add();
    let (blocker, handle) = add();
    let (original, _) = add();
    let (replacement, _) = add();
    world.units_mut().add_holder(original);
    world.units_mut().add_holder(replacement);
    let cx = &mut world.units_mut().get_mut(source).unwrap().complex;
    cx.mBlockingUnit = Some(blocker);
    cx.mLastResource = Some(original);
    let mut drain = LinkDrain::default();
    let slots = [LinkSlot::Blocking, LinkSlot::LastResource];
    let last = drain.advance(UnitStep::for_tick(&mut world, unit), &slots).unwrap();
    assert_eq!(last.unit, UnitHandle::from_u64(handle));
    let cx = &mut world.units_mut().get_mut(source).unwrap().complex;
    assert_eq!(cx.mBlockingUnit, Some(blocker));
    cx.mLastResource = Some(replacement);
    assert!(drain.advance(UnitStep::for_tick(&mut world, unit), &slots).is_none());
    let cx = &world.units().get(source).unwrap().complex;
    assert_eq!((cx.mBlockingUnit, cx.mLastResource), (None, None));
    assert_eq!(world.units().holders(original), Some(2));
    assert_eq!(world.units().holders(replacement), Some(1));
}

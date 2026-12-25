use super::*;
use crate::ids::{AreaEffectId, ClassId};
use crate::ids::{GoalId, PlayerHandle, UnitHandle};
use crate::unit_ids::EEUnitActionID;
use crate::unit_ids::EEUnitGoalKind;
use crate::units::cu_records::{ClassField, LinkedUnit, Query, Trace};
use std::collections::BTreeMap;

/// A recording host: each statement asked (op, a, b, c), its answer from `answers` keyed by (op, a, b) (0 else);
/// `sequences` answer each ask of (op, a, b) in turn; `floats` fill f for an op.
#[derive(Default)]
struct Mock {
    placement: Option<[[f32; 4]; 4]>,
    record: EeUnitsComplexUnitFields,
    source: EeUnitsComplexUnitFields,
    reset_reads: Vec<(usize, bool)>,
    copies: Vec<(usize, CopyStep)>,
    upgrades: BTreeMap<u64, UpgradeLimits>,
    edits: Vec<(usize, LifeUpdate)>,

    log: Vec<(Trace, u64, i64, i64, [f32; 4])>,
    answers: BTreeMap<(Trace, u64, i64), i64>,
    sequences: BTreeMap<(Trace, u64, i64), Vec<i64>>,
    floats: BTreeMap<Trace, [f32; 4]>,
}

impl Mock {
    fn answer(mut self, op: Trace, a: u64, b: i64, value: i64) -> Self {
        self.answers.insert((op, a, b), value);
        self
    }
    fn sequence(mut self, op: Trace, a: u64, b: i64, values: &[i64]) -> Self {
        self.sequences.insert((op, a, b), values.to_vec());
        self
    }
    fn ops(&self) -> Vec<Trace> {
        self.log.iter().map(|e| e.0).collect()
    }
    fn count(&self, op: Trace) -> usize {
        self.log.iter().filter(|e| e.0 == op).count()
    }
    fn asked(&self, op: Trace, a: u64, b: i64) -> bool {
        self.log.iter().any(|e| e.0 == op && e.1 == a && e.2 == b)
    }
    fn at(&self, op: Trace) -> usize {
        self.log.iter().position(|e| e.0 == op).unwrap()
    }
}

impl CuHost for Mock {
    fn pm_set_location(&mut self, unit: Option<UnitHandle>, m: &[[f32; 4]; 4], sim_world: &mut crate::World) -> bool {
        self.placement = Some(*m);
        self.record(Trace::TPmSetLocation, unit, 0, 0, 0, &mut [0.0; 4], sim_world);
        true
    }
    fn begin_copy(
        &mut self,
        unit: Option<UnitHandle>,
        source: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> Option<Option<UnitHandle>> {
        assert_eq!(source, Some(UnitHandle::fixture(8)));
        self.copy_step([unit, Some(UnitHandle::fixture(7))], CopyStep::ProjectileStart, sim_world);
        Some(Some(UnitHandle::fixture(7)))
    }

    fn copy_step(&mut self, handles: [Option<UnitHandle>; 2], step: CopyStep, sim_world: &mut crate::World) {
        assert_eq!(handles, [1, 7].map(UnitHandle::from_raw));
        if step == CopyStep::WaypointsAndBuildQueue {
            self.record(
                Trace::CopyWaypoints,
                handles[0],
                UnitHandle::opt_u64(handles[1]),
                0,
                0,
                &mut [0.0; 4],
                sim_world,
            );
        }
        self.copies.push((self.log.len(), step));
        let limits =
            step.limits(|h| self.upgrades.get(&crate::ids::StatsHandle::opt_u64(h)).copied().unwrap_or_default());
        step.apply(&mut self.record, &self.source, limits);
    }

    fn reset_defaults(&mut self, unit: Option<UnitHandle>, has_stats: bool) -> EeUnitsComplexResetIn {
        assert_eq!(unit, Some(UnitHandle::fixture(1)));
        self.reset_reads.push((self.log.len(), has_stats));
        EeUnitsComplexResetIn { reload_time: if has_stats { 1500 } else { 0 }, garrison_count: 4, ..Default::default() }
    }

    fn update_life(&mut self, unit: Option<UnitHandle>, change: LifeUpdate) {
        assert_eq!(unit, Some(UnitHandle::fixture(1)));
        self.edits.push((self.log.len(), change.clone()));
        change.apply(&mut self.record);
    }

    fn graphic_components(&mut self, graphic: &crate::units::cu_body::AnimationModel) -> GraphicComponents {
        assert_eq!(graphic.handle, Some(crate::ids::GraphicObjectHandle::fixture(30)));
        GraphicComponents {
            turrets: 3,
            orbitals: vec![EeUnitsOrbital { speed: 8.0, ..Default::default() }],
            wheels: vec![EeUnitsWheel { radius: 4.0, ..Default::default() }],
        }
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
        assert_eq!(unit, op.subject(Some(UnitHandle::fixture(1))));
        let unit = UnitHandle::opt_u64(unit);
        self.log.push((op, a, b, c, *f));
        if let Some(v) = self.floats.get(&op) {
            *f = *v;
        }
        if let Some(values) = self.sequences.get_mut(&(op, a, b)) {
            if !values.is_empty() {
                return values.remove(0);
            }
        }
        *self.answers.get(&(op, a, b)).unwrap_or(&0)
    }
}

#[test]
fn copy_from_clones_the_goals_and_ends_with_the_base_copy() {
    let sim_world = &mut crate::World::new();
    let other = 7;
    let mut h = Mock::default()
        .answer(Trace::Read(Query::SameTileSize(None)), other, 0, 1)
        .sequence(Trace::UnitGoalQueueCount, other, 0, &[1, 1])
        .answer(Trace::UnitGoalQueueCount, 1, 0, 1)
        .sequence(Trace::UnitGoalCount, other, 0, &[1, 1])
        .answer(Trace::UnitGoalAt, other, 0, 40)
        .answer(Trace::GoalKindOf, 40, 0, EEUnitGoalKind::kGoalUnloadTransport as i64)
        .answer(Trace::Read(Query::SamePlayer(None)), other, 0, 1)
        .answer(Trace::GoalClone, 40, 0, 41)
        .answer(Trace::Linked(LinkedUnit::Container), 0, 0, 90);
    let mut transferred = None;
    assert!(copy_from(
        &mut h,
        Some(UnitHandle::fixture(1)),
        Some(UnitHandle::fixture(8)),
        |h, src, _| {
            assert_eq!(src, UnitHandle::from_u64(other));
            transferred = Some(h.log.len());
        },
        sim_world
    ));
    let transfer = transferred.expect("transfer called after movement");
    assert_eq!(h.count(Trace::CopyLocation), 1);
    assert_eq!(h.copies[1], (h.at(Trace::CopyLocation) + 1, CopyStep::State { same_size: true }));
    assert!(h.asked(Trace::SetUnloadTransport, 40, 0));
    assert!(h.asked(Trace::QueuePushGoal, 41, 0));
    assert!(h.asked(Trace::GoalSetQueueOwner, 41, 0));
    assert!(h.asked(Trace::ReplaceCargoWithThis, 90, other as i64));
    assert_eq!(
        h.copies[3],
        (
            h.at(Trace::UpdateCamouflageCommand),
            CopyStep::Scaled { src_upgrade: None, dst_upgrade: None, copy_cloakable: false }
        )
    );
    assert_eq!(h.copies[4], (transfer, CopyStep::Movement));
    assert_eq!(h.copies[5], (h.at(Trace::CopyWaypoints) + 1, CopyStep::WaypointsAndBuildQueue));
    assert_eq!(h.copies[6], (h.at(Trace::Linked(LinkedUnit::HomeBase)), CopyStep::Production));
    assert_eq!(transfer, h.at(Trace::TakeOverLoad));
    assert!(transfer < h.at(Trace::GoalClone));
    assert_eq!(h.log.last().map(|e| (e.0, e.1)), Some((Trace::UnitCopyFrom, 8)));
    assert_eq!(h.copies[1].0, h.at(Trace::RestoreBehavior));
    assert_eq!(h.copies[2].0, h.at(Trace::RestoreBehavior) + 1);
}

#[test]
fn replacement_scales_using_each_upgrade_and_retains_movement_and_home_links() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default().answer(Trace::UnitUpgrade, 1, 0, 40).answer(Trace::UnitUpgrade, 7, 0, 41);
    h.upgrades.insert(40, UpgradeLimits { hit_points: 300, power: 80, flight_time: 30, reload_time: 100 });
    h.upgrades.insert(41, UpgradeLimits { hit_points: 100, power: 40, flight_time: 90, reload_time: 200 });
    h.source.last_hit_points = 25;
    h.source.power = 10;
    h.source.flight_time = 60;
    h.source.reload_timer = 50;
    h.source.home_base = Some(crate::ids::UnitId::from_parts(7, 1));
    h.source.u0dc.x = 123.5;
    h.source.is_disabled = true;
    assert!(copy_from(&mut h, Some(UnitHandle::fixture(1)), Some(UnitHandle::fixture(8)), |_, _, _| {}, sim_world));
    let dst = &h.record;
    assert_eq!((dst.last_hit_points, dst.power, dst.flight_time, dst.reload_timer), (75, 20, 20, 25));
    assert_eq!(dst.home_base, h.source.home_base);
    assert_eq!(dst.u0dc.x, 123.5);
    assert!(dst.is_disabled);
}

#[test]
fn copy_self_assigns_both_effect_lists_on_the_source_unit() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default();
    assert!(copy_from(&mut h, Some(UnitHandle::fixture(1)), Some(UnitHandle::fixture(8)), |_, _, _| {}, sim_world));
    assert_eq!(h.copies[1].1, CopyStep::State { same_size: false });
    let ops: Vec<_> = h
        .log
        .iter()
        .filter(|op| matches!(op.0, Trace::ClearGenerated | Trace::ClearAffecting))
        .map(|op| (op.0, op.1))
        .collect();
    assert_eq!(ops, [(Trace::ClearGenerated, 7), (Trace::ClearAffecting, 7)]);
}

#[test]
fn a_humans_copy_drops_harass_and_cautious_but_keeps_other_behaviors() {
    let class = Some(BehaviorId::new(7));
    for current in [Some(BEHAVIOR_HARASS), Some(BEHAVIOR_CAUTIOUS)] {
        assert_eq!(inherited_behavior(current, true, class, |_| true), class);
        assert_eq!(inherited_behavior(current, false, class, |_| true), current);
    }
    assert_eq!(inherited_behavior(class, true, None, |_| true), class);
    assert_eq!(inherited_behavior(None, false, class, |id| *id == BEHAVIOR_DEFAULT), Some(BEHAVIOR_DEFAULT));
    assert_eq!(inherited_behavior(class, false, class, |_| false), None);
    assert_eq!(reset_behavior(false, None, |_| true), Some(BEHAVIOR_DEFAULT));
    assert_eq!(reset_behavior(true, None, |_| true), None);
    assert_eq!(reset_behavior(true, class, |_| true), class);
}

#[test]
fn reset_draws_the_heading_and_clears_every_field() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default().answer(Trace::Read(Query::HasClass), 0, 0, 1).answer(Trace::HasPlayer, 0, 0, 1).answer(
        Trace::Random,
        0,
        0,
        bits(0.5),
    );
    reset(&mut h, Some(UnitHandle::fixture(1)), 4, true, sim_world);
    assert_eq!(h.count(Trace::Random), 1);
    assert_eq!(
        h.edits,
        [
            (0, LifeUpdate::ResetCollections),
            (h.at(Trace::ClearAffecting) + 1, LifeUpdate::ResetMapState),
            (
                h.at(Trace::ResetLinks),
                LifeUpdate::ResetRecord(EeUnitsComplexResetIn {
                    heading: TWO_PI * 0.5,
                    reload_time: 1500,
                    garrison_count: 4,
                    paid_for: true,
                    ..Default::default()
                })
            ),
            (h.at(Trace::SetModelFrame) + 1, LifeUpdate::ResetAppearance { queues: 4 }),
            (h.at(Trace::SetClearHeld) + 1, LifeUpdate::ResetAfterRelease),
        ]
    );
    assert_eq!(h.reset_reads, [(h.at(Trace::Random) + 1, true)]);
    assert_eq!(h.reset_reads[0].0, h.at(Trace::IsLandBuilding));
    assert!(h.at(Trace::SetClearHeld) > h.at(Trace::SetModelFrame));
    // no random heading: no draw, no class: the default behaviour
    assert!(h.asked(Trace::ResetLinks, 0, 1));
    assert_eq!(h.at(Trace::ResetLinks) + 1, h.at(Trace::ClearModel));
    let mut h = Mock::default();
    reset(&mut h, Some(UnitHandle::fixture(1)), 1, false, sim_world);
    assert_eq!(h.count(Trace::Random), 0);
    assert!(h.reset_reads.is_empty());
    assert!(h.asked(Trace::ResetLinks, 0, 0));
}

#[test]
fn resetting_waypoints_and_queues_detaches_goals_before_destruction() {
    let mut u = crate::world::Unit::new(true);
    crate::world::unit::Units::new().name(&mut u);
    let path = u.waypoints.insert(Box::default());
    path.add([1.0; 3], [0.0; 3]);
    for id in 1..=2 {
        let goal = GoalId::tagged(id);
        u.push_owned_goal_queue(Box::new(crate::units::goals::EeUnitsGoalQueue {
            goals: vec![goal],
            ..Default::default()
        }));
    }
    let QueueCleanup::Removed(queues) = LifeUpdate::ResetCollections.apply_to_unit(&mut u) else { panic!() };
    assert_eq!(queues[0].goals, [GoalId::tagged(1)]);
    assert_eq!(queues[1].goals, [GoalId::tagged(2)]);
    assert!(u.waypoints.as_ref().unwrap().is_empty());
    assert_eq!(u.goal_queue_count(), 0);
    assert!(matches!(LifeUpdate::ResetAppearance { queues: 3 }.apply_to_unit(&mut u), QueueCleanup::Done));
    assert_eq!(u.goal_queue_count(), 3);
    let QueueCleanup::Excess(queue, remaining) = (LifeUpdate::ResetAppearance { queues: 1 }).apply_to_unit(&mut u)
    else {
        panic!()
    };
    assert_eq!((remaining, u.goal_queue_count()), (1, 2));
    assert_eq!(queue.unit, u.key());
    assert!(matches!(QueueCleanup::pop(&mut u, remaining), QueueCleanup::Excess(_, 0)));
    assert_eq!(u.goal_queue_count(), 1);
}

#[test]
fn reset_without_a_player_reads_only_class_defaults() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default().answer(Trace::Read(Query::HasClass), 0, 0, 1);
    reset(&mut h, Some(UnitHandle::fixture(1)), 1, false, sim_world);
    assert_eq!(h.reset_reads, [(h.at(Trace::HasPlayer) + 1, false)]);
    assert_eq!((h.record.garrison_count, h.record.reload_timer), (4, 0));
}

#[test]
fn init_offsets_a_large_units_placement() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default()
        .answer(Trace::Read(Query::Class(ClassField::TileSize)), 0, 0, 3)
        .answer(Trace::Read(Query::SelectedClass(None, ClassField::TileSize)), 50, 0, 3)
        .answer(Trace::UpgradeAreaTemplate, 60, 2, 12)
        .answer(Trace::CreateAreaEffect, 0, 12, 70);
    let mut placement = [[0.0; 4]; 4];
    placement[0][3] = 10.5;
    placement[1][3] = -7.25;
    placement[2][3] = 5.0;
    init(
        &mut h,
        Some(UnitHandle::fixture(1)),
        Some(UnitClassHandle::fixture(50)),
        placement,
        Some(PlayerHandle::fixture(60)),
        4,
        sim_world,
    );
    assert!(h.at(Trace::UnitInit) < h.at(Trace::TPmSetLocation));
    let set = h.placement.unwrap();
    assert_eq!((set[0][3], set[1][3], set[2][3]), (11.5, -6.25, 5.0));
    assert_eq!((placement[0][3], placement[1][3]), (10.5, -7.25));
    assert!(h.asked(Trace::InitializeClass, 50, 0));
    assert!(h.at(Trace::TPmSetLocation) < h.at(Trace::InitializeClass));
    assert!(h.at(Trace::InitializeClass) < h.at(Trace::UpgradeAreaTemplate));
    assert!(h.asked(Trace::AddGeneratedEffect, 70, 0));
    assert!(h.asked(Trace::EffectDereference, 70, 0));
    let (reset_at, _) = h.edits.iter().find(|(_, edit)| matches!(edit, LifeUpdate::ResetRecord(_))).unwrap();
    assert!(h.at(Trace::UnitInit) < *reset_at);
    assert!(*reset_at < h.at(Trace::InitializeCollision));
}

#[test]
fn final_release_prepares_parts_before_the_model_and_clears_holders_after_the_node() {
    use crate::units::cu_records::Release;
    use crate::units::step::UnitStep;
    let mut world = crate::World::new();
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    unit.rts.is_valid = false;
    unit.rts.unit_id = u32::MAX;
    unit.complex.turret_angles.push(0.3);
    let (id, handle) = world.units_mut().insert(unit, false);
    let released = UnitStep::new(&mut world, handle, false).release(|_, _| ());
    let Some(Release::Complex(pending)) = released else { panic!("expected a final release") };
    assert_eq!(world.units().holders(id), Some(1));
    assert!(world.units().get(id).unwrap().complex.turret_angles.is_empty());
    assert!(pending
        .finish_free_node(
            &mut UnitStep::new(&mut world, handle, false),
            crate::units::cu_small::ModelPlacement::cleared(),
            true
        )
        .unwrap());
    assert!(world.units().get(id).unwrap().rts.is_node_freed);
    assert_eq!(world.units().holders(id), Some(0));
}

#[test]
fn free_node_drops_parts_before_clearing_the_model() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default();
    h.record.num_orbitals = 2;
    h.record.num_wheels = 1;
    h.record.orbitals = vec![EeUnitsOrbital::default(); 2];
    h.record.wheels.push(EeUnitsWheel::default());
    h.record.turret_angles.push(0.3);
    free_node(&mut h, Some(UnitHandle::fixture(1)), sim_world);
    assert_eq!(h.edits, [(0, LifeUpdate::FreeParts)]);
    assert_eq!(h.ops(), [Trace::ClearModel, Trace::UnitFreeNode]);
    assert!(h.record.turret_angles.is_empty() && h.record.orbitals.is_empty() && h.record.wheels.is_empty());
    assert_eq!((h.record.num_orbitals, h.record.num_wheels), (0, 0));
}

#[test]
fn swap_graphic_keeps_the_animation_progress() {
    let sim_world = &mut crate::World::new();
    let (old, new) = (20, 30);
    let mut h = Mock::default()
        .answer(Trace::GraphicStartFrame, old, 1, 10)
        .answer(Trace::GraphicFrameCount, old, 1, 10)
        .answer(Trace::GraphicStartFrame, new, 1, 100)
        .answer(Trace::GraphicFrameCount, new, 1, 20)
        .answer(Trace::GraphicLastFrame, new, 1, 119)
        .answer(Trace::FloatToLong, 0, bits(10.0), 10)
        .answer(Trace::GraphicNumParts, old, 0, 1);
    h.record.turret_angles = vec![0.25, 0.75];
    h.record.num_orbitals = 1;
    h.record.orbitals.push(EeUnitsOrbital { angle: 1.5, ..Default::default() });

    swap_graphic(
        &mut h,
        AnimationProgress { unit: Some(UnitHandle::fixture(1)), state: 1, frame: 15 },
        GraphicObjectHandle::from_raw(old as usize),
        GraphicObjectHandle::from_raw(new as usize),
        sim_world,
    );
    assert!(h.asked(Trace::SetAnimationFrame, 0, 110));
    assert!(h.asked(Trace::SetNextFrame, 0, 111));
    assert_eq!(h.record.turret_angles, [0.25, 0.0, 0.0]);
    assert_eq!((h.record.num_orbitals, h.record.num_wheels), (1, 1));
    assert_eq!((h.record.orbitals[0].angle, h.record.orbitals[0].speed), (1.5, 8.0));
    assert_eq!(h.record.wheels[0].radius, 4.0);
}

#[test]
fn clear_goals_stops_at_a_suiting_goal() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default()
        .answer(Trace::GoalQueueCount, 0, 0, 1)
        .sequence(Trace::QueueGoalCount, 0, 0, &[2, 1])
        .answer(Trace::QueueFrontGoal, 0, 0, 44)
        .answer(Trace::GoalSuits, 44, 0, 1);
    clear_goals(&mut h, Some(UnitHandle::fixture(1)), 0, sim_world);
    assert_eq!(h.count(Trace::QueueAbandonFront), 1);
    assert_eq!(h.count(Trace::SetClearActiveGoal), 1);
    assert!(h.asked(Trace::GoalStart, 44, 0));
    assert_eq!(h.count(Trace::RefreshGoals), 2);
    // a queue past the count: only the resource cleared
    let mut h = Mock::default();
    clear_goals(&mut h, Some(UnitHandle::fixture(1)), 3, sim_world);
    assert_eq!(h.ops(), [Trace::ClearGatheredResource, Trace::GoalQueueCount]);
}

#[test]
fn step_aside_sends_an_idle_unit_to_a_free_ring_tile() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default()
        .answer(Trace::Read(Query::HasCommand), 0, 0, 1)
        .answer(Trace::CommandType, 0, 0, EEUnitActionID::kActionIdle as i64)
        .answer(Trace::ReadFloat(FloatField::MaxVelocity), 0, 0, bits(2.0))
        .answer(Trace::Read(Query::Friend(None)), 9, 0, 1)
        .answer(Trace::Read(Query::SelectedClass(None, ClassField::TileSize)), 50, 0, 1)
        .answer(Trace::NewLocationGoal, 0, 0, 77);
    // the tiles are tried from the back (the mock's shuffle leaves them): x 12 taken, (11, 12) free
    h.answers.insert((Trace::CanStandOn, 0, 12), 0);
    h.answers.insert((Trace::CanStandOn, 0, 11), 1);
    assert!(step_aside(
        &mut h,
        Some(UnitHandle::fixture(1)),
        Some(PlayerHandle::fixture(9)),
        Some(UnitClassHandle::fixture(50)),
        10,
        10,
        false,
        sim_world
    ));
    // the ring of a 1-tile footprint: 5 x 5 less the inner 3 x 3 = 16 tiles, shuffled
    assert!(h.log.iter().any(|e| e.0 == Trace::ScratchTilesShuffle && e.2 == 16));
    let goal = h.log.iter().find(|e| e.0 == Trace::NewLocationGoal).unwrap();
    assert_eq!((goal.4[0], goal.4[1]), (11.5, 12.5));
    assert!(h.asked(Trace::SetGoal, 77, 0));
    assert!(h.asked(Trace::StartAction, 0, EEUnitActionID::kActionPrepareToMove as i64));
    // an enemy's footprint does not move it
    let mut h = Mock::default()
        .answer(Trace::Read(Query::HasCommand), 0, 0, 1)
        .answer(Trace::CommandType, 0, 0, EEUnitActionID::kActionIdle as i64)
        .answer(Trace::ReadFloat(FloatField::MaxVelocity), 0, 0, bits(2.0));
    assert!(!step_aside(
        &mut h,
        Some(UnitHandle::fixture(1)),
        Some(PlayerHandle::fixture(9)),
        Some(UnitClassHandle::fixture(50)),
        10,
        10,
        false,
        sim_world
    ));
    assert_eq!(h.count(Trace::ScratchTilesShuffle), 0);
}

#[test]
fn waiting_worker_only_changes_action_when_the_gather_callback_succeeds() {
    let sim_world = &mut crate::World::new();
    for (goal, found) in [(0, false), (77, false), (77, true)] {
        let mut h = Mock::default()
            .answer(Trace::Read(Query::HasCommand), 0, 0, 1)
            .answer(Trace::CommandType, 0, 0, EEUnitActionID::kActionWaitForOpenPosition as i64)
            .answer(Trace::ReadFloat(FloatField::MaxVelocity), 0, 0, bits(2.0))
            .answer(Trace::GatherGoal, 0, 0, goal)
            .answer(Trace::FindGatherSpot, goal as u64, 0, i64::from(found));
        assert!(!step_aside(
            &mut h,
            Some(UnitHandle::fixture(1)),
            Some(PlayerHandle::fixture(9)),
            Some(UnitClassHandle::fixture(50)),
            10,
            10,
            true,
            sim_world
        ));
        assert_eq!(h.count(Trace::FindGatherSpot), usize::from(goal != 0));
        assert_eq!(h.asked(Trace::StartAction, 0, EEUnitActionID::kActionMoveToWaitingArea as i64), found);
        assert_eq!(h.count(Trace::ActionChanged), usize::from(found));
        assert_eq!(h.count(Trace::ScratchTilesShuffle), 0);
    }
}

#[test]
fn waiting_worker_does_not_dispatch_a_recycled_goal() {
    let mut world = crate::World::new();
    let kind = crate::unit_ids::EEUnitGoalKind::kGoalGather;
    let gather = world.goals_mut().alloc(kind, false, 0);
    let mut worker = Box::new(crate::world::Unit::new(true));
    worker.complex.goal_state = Some(gather);
    let (_, unit) = world.units_mut().insert(worker, true);
    let actor = crate::units::unit_queries::UnitQueries { unit, class: None };
    assert!(actor.resolve(&world).gather(&world).is_some());
    world.goals_mut().remove(gather);
    world.goals_mut().alloc(kind, false, 1);
    assert!(actor.resolve(&world).gather(&world).is_none());
}

#[test]
fn is_next_to_tile_searches_the_ring_then_the_corners() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default().answer(Trace::Read(Query::TileX), 0, 0, 5).answer(Trace::Read(Query::TileY), 0, 0, 5);
    // (the rings are the view's: the mock's are empty)
    assert!(!is_next_to_tile(&mut h, Some(UnitHandle::fixture(1)), 4, 4, sim_world));
    assert_eq!(h.count(Trace::ScratchSquareRing), 1);
    assert_eq!(h.count(Trace::ScratchRingCorners), 1);
    let mut h = Mock::default().answer(Trace::Read(Query::TileX), 0, 0, 5).answer(Trace::Read(Query::TileY), 0, 0, 5);
    assert!(is_next_to_tile(&mut h, Some(UnitHandle::fixture(1)), 5, 5, sim_world));
    assert_eq!(h.count(Trace::ScratchSquareRing), 0);
}

#[test]
fn inactive_cloaks_skip_the_palette_and_repeat_ticks_skip_writes() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default();
    assert_eq!(
        fanaticism_pulse(&mut h, Some(UnitHandle::fixture(1)), || panic!("inactive cloak read the palette"), sim_world),
        None
    );
    assert_eq!(h.log.len(), 1);
    let mut h = Mock::default()
        .answer(Trace::Read(Query::HasCloakTime), 0, 0, 1)
        .answer(Trace::GameTime, 0, 0, 99)
        .answer(Trace::Read(Query::CloakTime), 0, 0, 98);
    assert_eq!(
        fanaticism_pulse(&mut h, Some(UnitHandle::fixture(1)), || panic!("expired cloak read the palette"), sim_world),
        None
    );
    assert_eq!(h.count(Trace::SetTinted), 1);
    assert_eq!(h.count(Trace::SetClearCloakedTime), 1);
    let mut h = h.answer(Trace::Read(Query::CloakTime), 0, 0, 99);
    assert_eq!(
        fanaticism_pulse(
            &mut h,
            Some(UnitHandle::fixture(1)),
            || FanaticismColors { time: 99, ..FanaticismColors::START },
            sim_world
        ),
        None
    );
    assert_eq!(h.count(Trace::SetColor), 1);
}

#[test]
fn world_pulse_skips_expired_and_repeat_samples_and_rechecks_the_generation() {
    use crate::units::step::UnitStep;
    let mut world = crate::World::new();
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.complex.is_tinted = true;
    let (key, handle) = world.units_mut().insert(unit, true);
    assert!(PulseSample::begin(UnitStep::new(&mut world, handle, false), 1).is_none());
    world.units_mut().get_mut(key).unwrap().complex.cloaked = 1250;
    let sample = PulseSample::begin(UnitStep::new(&mut world, handle, false), 1000).unwrap();
    assert!(std::sync::Arc::ptr_eq(&sample.effects, &world.shared.graphic_effects));
    let params = [1., 0., 0., 0., 0., 0.];
    sample.finish(UnitStep::new(&mut world, handle, false), 500, params);
    let palette = world.fanaticism_colors;
    assert_eq!(palette.color, [0.5, 0., 0.]);
    assert_eq!(palette.time, 1000);
    world.units_mut().get_mut(key).unwrap().complex.color.red = 0.;
    assert!(PulseSample::begin(UnitStep::new(&mut world, handle, false), 1000).is_none());
    assert_eq!(world.units().get(key).unwrap().complex.color.red, 0.5);
    let pending = PulseSample::begin(UnitStep::new(&mut world, handle, false), 1250).unwrap();
    assert!(PulseSample::begin(UnitStep::new(&mut world, handle, false), 1251).is_none());
    let c = &world.units().get(key).unwrap().complex;
    assert!(!c.is_tinted);
    assert_eq!(c.cloaked, 0);
    world.units_mut().remove(key);
    let (_, other) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    pending.finish(UnitStep::new(&mut world, other, false), 500, params);
    assert_eq!(world.fanaticism_colors, palette);
}

#[test]
fn the_fanaticism_colour_pulses_once_a_tick() {
    let sim_world = &mut crate::World::new();
    let mut world = crate::World::new();
    let c = &mut world.fanaticism_colors;
    let mut h = Mock::default()
        .answer(Trace::Read(Query::HasCloakTime), 0, 0, 1)
        .answer(Trace::GameTime, 0, 0, 1000)
        .answer(Trace::Read(Query::CloakTime), 0, 0, 1250)
        .answer(Trace::FanaticismPeriod, 0, 0, 500)
        .answer(Trace::FanaticismParam, 0, 1, bits(1.0));
    update_fanaticism_color(&mut h, Some(UnitHandle::fixture(1)), c, sim_world);
    // phase 250 of 500: half way
    assert_eq!(c.color, [0.5, 0.0, 0.0]);
    assert_eq!(c.time, 1000);
    let set = h.log.iter().find(|e| e.0 == Trace::SetColor).unwrap();
    assert_eq!(set.4[0], 0.5);
    // the same tick again: no new reading, the colour set again
    update_fanaticism_color(&mut h, Some(UnitHandle::fixture(1)), c, sim_world);
    assert_eq!(h.count(Trace::FanaticismPeriod), 1);
    assert_eq!(h.count(Trace::SetColor), 2);
    // run out: the tint cleared
    let mut h = Mock::default()
        .answer(Trace::Read(Query::HasCloakTime), 0, 0, 1)
        .answer(Trace::GameTime, 0, 0, 2000)
        .answer(Trace::Read(Query::CloakTime), 0, 0, 1250);
    update_fanaticism_color(&mut h, Some(UnitHandle::fixture(1)), c, sim_world);
    assert_eq!(h.count(Trace::SetTinted), 1);
    assert_eq!(h.count(Trace::SetColor), 0);
}

#[test]
fn the_checksum_sums_the_selected_parts_as_longs() {
    let read = |q| match q {
        Query::HitPoints => 10,
        Query::TileY => 3,
        Query::TileX => 4,
        Query::ComplexLocation(0) => bits(-1.),
        Query::HasActiveGroup => 1,
        _ => 0,
    };
    let physics = (-1f32).to_bits().wrapping_add(1);
    assert_eq!(record_checksums(3, read), [17, physics]);
    assert_eq!(record_checksums(2, read), [0, physics]);
    assert_eq!(record_checksums(1, read), [17, 0]);
    assert_eq!(record_checksums(0x28, |_| panic!("diagnostic flags read a record")), [0, 0]);
}

#[test]
fn borrowed_goal_checksums_match_live_actions_for_every_order_kind() {
    use crate::units::{
        goal_calls::empty_goal,
        goal_obj::{invoke_in, GoalRecord},
        rust_goal::{GoalAction, Held},
    };
    use crate::world::{game_hooks::TestOwner, GoalKind};
    let mut world = crate::World::new();
    world.goals_mut().enable_fixture_orders();
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.rts.unit_id = 0x8123_4567;
    let (_, handle) = world.units_mut().insert(unit, true);
    let mut cases = Vec::new();
    for kind in [
        EEUnitGoalKind::kGoalLocation,
        EEUnitGoalKind::kGoalAttackUnit,
        EEUnitGoalKind::kGoalAttackGround,
        EEUnitGoalKind::kGoalBuildRepair,
        EEUnitGoalKind::kGoalGather,
        EEUnitGoalKind::kGoalLoadTransport,
        EEUnitGoalKind::kGoalUnloadTransport,
        EEUnitGoalKind::kGoalPatrol,
        EEUnitGoalKind::kGoalExplore,
        EEUnitGoalKind::kGoalCastCalamity,
        EEUnitGoalKind::kGoalLoadGarrison,
        EEUnitGoalKind::kGoalHealUnit,
    ] {
        let goal = world.goals_mut().alloc(kind, false, 0);
        let mut state = empty_goal(&mut world, kind);
        match &mut state {
            GoalKind::Location(movement) => movement.location = [1., -3., 2.],
            GoalKind::AttackUnit(attack) => {
                attack.target = Some(handle);
                attack.tile = [-17, 5];
            }
            GoalKind::AttackGround(ground) => ground.target = [u32::MAX, 1, 4],
            GoalKind::Heal(heal) => {
                heal.target = Some(handle);
                heal.elapsed = 93;
            }
            GoalKind::Calamity(cast) => cast.source = Held::Object(handle),
            _ => {}
        }
        world.goals_mut().set_kind_state(goal, state);
        cases.push((kind as u32, Some(goal)));
    }
    let stale = world.goals_mut().alloc(EEUnitGoalKind::kGoalLocation, false, 0);
    world.goals_mut().remove(stale);
    cases.push((0, Some(stale)));
    cases.push((0, None));
    let owner = TestOwner(std::sync::Mutex::new(world));
    for (kind, goal) in cases {
        let expected = (&owner as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
            invoke_in(&owner, goal, GoalAction::Checksum, crate::units::rust_goal::GoalArgs::None, sim_world)
        });
        let world = owner.0.lock().unwrap();
        assert_eq!(GoalRecord::in_world(&world, goal).checksum(), expected, "kind {kind}");
    }
}

#[test]
fn nested_graphic_swaps_keep_their_pending_parts() {
    let outer = LifeUpdate::Wheels(vec![EeUnitsWheel { radius: 4.0, ..Default::default() }]);
    let mut unit = EeUnitsComplexUnitFields::default();
    LifeUpdate::Wheels(vec![EeUnitsWheel { angle: 0.75, ..Default::default() }]).apply(&mut unit);
    outer.apply(&mut unit);
    assert_eq!(unit.num_wheels, 1);
    assert_eq!((unit.wheels[0].angle, unit.wheels[0].radius), (0.75, 4.0));
}

#[test]
fn copy_angles_keeps_destination_media_and_unshared_angles() {
    let src = EeUnitsComplexUnitFields {
        turret_angles: vec![1.0, 2.0],
        num_orbitals: 1,
        orbitals: vec![EeUnitsOrbital { angle: 3.0, ..Default::default() }],
        num_wheels: 1,
        wheels: vec![EeUnitsWheel { angle: 4.0, ..Default::default() }],
        ..Default::default()
    };
    let mut dst = EeUnitsComplexUnitFields {
        turret_angles: vec![5.0, 6.0],
        num_orbitals: 2,
        orbitals: vec![EeUnitsOrbital { angle: 7.0, speed: 8.0, ..Default::default() }; 2],
        num_wheels: 1,
        wheels: vec![EeUnitsWheel { radius: 9.0, ..Default::default() }],
        ..Default::default()
    };
    copy_part_angles(&mut dst, &src, 1);
    assert_eq!(dst.turret_angles, [1.0, 6.0]);
    assert_eq!((dst.orbitals[0].angle, dst.orbitals[0].speed), (3.0, 8.0));
    assert_eq!(dst.orbitals[1].angle, 7.0);
    assert_eq!((dst.wheels[0].angle, dst.wheels[0].radius), (4.0, 9.0));
}

#[test]
fn a_different_tile_size_retains_orientation_but_copies_contact_and_variables() {
    let mut src =
        EeUnitsComplexUnitFields { initial_contact_heading: 1.5, unit_variables: vec![4, 5], ..Default::default() };
    src.initial_contact_location.y = 7.0;
    src.angular_velocity.yaw = 8.0;
    src.orientation.pitch = 9.0;
    let mut dst = EeUnitsComplexUnitFields::default();
    copy_state(&mut dst, &src, false);
    assert_eq!(dst.initial_contact_location.y, 7.0);
    assert_eq!(dst.initial_contact_heading, 1.5);
    assert_eq!(dst.unit_variables, [4, 5]);
    assert_eq!(dst.angular_velocity.yaw, 0.0);
    assert_eq!(dst.orientation.pitch, 0.0);
    copy_state(&mut dst, &src, true);
    src.unit_variables.clear();
    assert_eq!(dst.unit_variables, [4, 5]);
    assert_eq!(dst.angular_velocity.yaw, 8.0);
    assert_eq!(dst.orientation.pitch, 9.0);
}

#[test]
fn reset_keeps_the_holder_and_fire_effect_until_release() {
    let id = Some(crate::ids::UnitId::from_parts(4, 1));
    let mut cx = EeUnitsComplexUnitFields {
        unit_variables: vec![7, 8, 9, 10],
        cargo: vec![id],
        held_units: vec![id],
        holder: id,
        mine: id,
        owner: id,
        ..Default::default()
    };
    cx.fire_effect.value = 44;
    cx.angular_velocity.yaw = 2.0;
    cx.orientation.pitch = 4.0;
    reset_collections(&mut cx);
    assert!(cx.cargo.is_empty());
    assert_eq!(cx.unit_variables.len(), 4);
    reset_map_state(&mut cx);
    assert_eq!(cx.unit_variables, [0; 3]);
    assert_eq!((cx.u0dc.x, cx.u0dc.y), (-10000.0, -10000.0));
    assert_eq!(cx.owner, id);
    reset_links(&mut cx);
    assert_eq!(cx.owner, None);
    assert_eq!((cx.collision_tile.x, cx.collision_tile.y), (-10000, -10000));
    assert_eq!(cx.conversion_effect.value, u32::MAX);
    assert_eq!(cx.heal_effect.value, u32::MAX);
    assert_eq!(cx.mine, id);
    reset_appearance(&mut cx);
    assert_eq!(cx.mine, None);
    assert_eq!(cx.orientation, Default::default());
    assert_eq!(cx.angular_velocity, Default::default());
    assert_eq!((cx.color.red, cx.color.green, cx.color.blue), (1.0, 1.0, 1.0));
    assert_eq!(cx.held_units, [id]);
    assert_eq!(cx.holder, id);
    assert_eq!(cx.fire_effect.value, 44);
    reset_after_release(&mut cx);
    assert_eq!(cx.holder, None);
    assert_eq!(cx.fire_effect.value, 0);
}

#[test]
fn scaled_copy_resolves_both_upgrades_before_editing_the_destination() {
    let mut world = crate::World::new();
    let mut stats = crate::world::UnitClassUpgrade::new(None);
    stats.fields.max_hit_points = 100;
    let from = world.register_upgrade(stats);
    let mut stats = crate::world::UnitClassUpgrade::new(None);
    stats.fields.max_hit_points = 300;
    let to = world.register_upgrade(stats);
    let mut u = Box::new(crate::world::Unit::new(true));
    u.complex.last_hit_points = 25;
    let (src_id, src) = world.units_mut().insert(u, false);
    let (dst_id, dst) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    CopyStep::Scaled { src_upgrade: Some(from), dst_upgrade: Some(to), copy_cloakable: false }
        .apply_in(&mut world, [Some(dst), Some(src)]);
    assert_eq!(world.units().get(dst_id).unwrap().complex.last_hit_points, 75);
    assert_eq!(world.units().get(src_id).unwrap().complex.last_hit_points, 25);
}

#[test]
fn copy_queues_preserves_absent_paths_and_clones_existing_ones() {
    use crate::world::Unit;
    let mut world = crate::World::new();
    let (source, src) = world.units_mut().insert(Box::new(Unit::new(true)), false);
    let (target, dst) = world.units_mut().insert(Box::new(Unit::new(true)), false);
    let u = world.units_mut().get_mut(target).unwrap();
    u.waypoints.insert(Box::default()).add([1.; 3], [0.; 3]);
    u.complex.build_queue.push(Default::default());
    CopyStep::WaypointsAndBuildQueue.apply_in(&mut world, [Some(dst), Some(src)]);
    let u = world.units().get(target).unwrap();
    assert!(u.complex.build_queue.is_empty());
    assert_eq!(u.waypoints.as_ref().unwrap().locations(), [[1.; 3]]);
    let u = world.units_mut().get_mut(source).unwrap();
    u.waypoints.insert(Box::default()).add([2.; 3], [0.; 3]);
    u.complex.build_queue.push(Default::default());
    CopyStep::WaypointsAndBuildQueue.apply_in(&mut world, [Some(dst), Some(src)]);
    let u = world.units_mut().get_mut(source).unwrap();
    u.waypoints.as_mut().unwrap().clear();
    u.complex.build_queue.clear();
    let u = world.units().get(target).unwrap();
    assert_eq!(u.complex.build_queue.len(), 1);
    assert_eq!(u.waypoints.as_ref().unwrap().locations(), [[2.; 3]]);
}

#[test]
fn movement_copy_samples_owners_before_reentrant_passenger_transfers() {
    use crate::units::step::UnitStep;
    use crate::world::{player::Player, Unit};
    let mut w = crate::World::new();
    let p = crate::ids::PlayerId::new(1).unwrap();
    w.set_player(p, Box::new(Player::new()));
    let mut source = Box::new(Unit::new(true));
    source.complex.last_map_position.x = 4.5;
    let (key, src) = w.units_mut().insert(source, true);
    let (id, dst) = w.units_mut().insert(Box::new(Unit::new(true)), true);
    let same = UnitStep::new(&mut w, dst, false).copy_movement(Some(src));
    assert_eq!(same, PassengerTransfer::default());
    assert_eq!(w.units().get(id).unwrap().complex.last_map_position.x, 4.5);
    w.units_mut().get_mut(id).unwrap().rts.player = Some(p);
    let owners = UnitStep::new(&mut w, dst, false).copy_movement(Some(src));
    assert_eq!(owners, PassengerTransfer { player: w.player_key(p), conversion: true });
    w.units_mut().get_mut(key).unwrap().rts.player = Some(p);
    assert!(owners.conversion);
    assert!(!UnitStep::new(&mut w, dst, false).copy_movement(Some(src)).conversion);
    w.units_mut().get_mut(id).unwrap().rts.player = None;
    assert!(UnitStep::new(&mut w, dst, false).copy_movement(None).conversion);
}

#[test]
fn copy_dispatch_uses_live_kinds_before_animation() {
    use crate::units::{kinds::ObjectKind, step::UnitStep};
    use crate::world::Unit;
    let mut w = crate::World::new();
    let mut source = Box::new(Unit::new(true));
    source.complex.projectile_start.x = 9.0;
    source.unit.resource_amount = 125;
    source.rts.object_kind = ObjectKind::ComplexUnit;
    let (src_id, src) = w.units_mut().insert(source, true);
    let (id, dst) = w.units_mut().insert(Box::new(Unit::new(true)), true);
    w.units_mut().get_mut(id).unwrap().rts.object_kind = crate::units::kinds::ObjectKind::RtsUnit;
    assert_eq!(UnitStep::new(&mut w, dst, false).begin_copy(Some(src)), None);
    assert_eq!(w.units().get(id).unwrap().unit.resource_amount, 125);
    w.units_mut().get_mut(id).unwrap().rts.object_kind = ObjectKind::ComplexUnit;
    assert_eq!(UnitStep::new(&mut w, dst, false).begin_copy(Some(dst)), Some(Some(dst)));
    assert_eq!(UnitStep::new(&mut w, dst, false).begin_copy(Some(src)), Some(Some(src)));
    w.units_mut().get_mut(src_id).unwrap().rts.object_kind = crate::units::kinds::ObjectKind::RtsUnit;
    w.units_mut().get_mut(src_id).unwrap().complex.projectile_start.x = 12.0;
    assert_eq!(UnitStep::new(&mut w, dst, false).begin_copy(Some(src)), Some(None));
    assert_eq!(w.units().get(id).unwrap().complex.projectile_start.x, 9.0);
}

#[test]
fn reset_keeps_the_old_model_until_release_and_finishes_only_on_the_same_generation() {
    use crate::units::{cu_small::ModelPlacement, step::UnitStep};
    let mut world = crate::World::new();
    let mut unit = Box::new(crate::world::Unit::new(true));
    let old = crate::geom::catalog::ModelId::from_raw(9);
    unit.physical_model.model = old;
    unit.physical_model.frame = 4;
    unit.physical_model.scale = 0.5;
    unit.physical_model.location.m[1][3] = -55.;
    let (key, handle) = world.units_mut().insert(unit, true);
    let reset =
        PendingModelRelease::begin(UnitStep::new(&mut world, handle, false), Default::default(), false).unwrap();
    assert_eq!(world.units().get(key).unwrap().physical_model.model, old);
    assert!(matches!(reset.finish(&mut world, ModelPlacement::cleared(), 2), QueueCleanup::Done));
    let u = world.units().get(key).unwrap();
    assert!(u.physical_model.model.is_none());
    assert_eq!(u.physical_model.frame, 0);
    assert_eq!(u.physical_model.scale, 1.);
    assert_eq!(u.physical_model.location.m, ee_base::math::types::GeTransformation::default().m);
    assert_eq!(u.goal_queue_count(), 2);
    world.units_mut().remove(key);
    let (other, _) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    world.units_mut().get_mut(other).unwrap().physical_model.model = old;
    assert!(matches!(reset.finish(&mut world, ModelPlacement::cleared(), 2), QueueCleanup::Done));
    let next = world.units().get(other).unwrap();
    assert_eq!(next.physical_model.model, old);
    assert_eq!(next.goal_queue_count(), 0);
}

#[test]
fn copy_reads_each_owners_class_upgrade_and_resolves_links_again_after_media() {
    let mut world = crate::World::new();
    let key = crate::ids::ClassId::new(3);
    let mut class = crate::world::UnitClass::new();
    class.fields.unit_type = ClassId::new(2);
    world.unit_classes_mut().insert(key, class);
    let mut insert = |slot: u8, upgrade: usize| {
        let mut owner = Box::new(crate::world::Player::new());
        owner.objects.upgrades = vec![None, None, crate::ids::StatsHandle::from_raw(upgrade)];
        let player = crate::ids::PlayerId::new(slot).unwrap();
        world.set_player(player, owner);
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.unit.unit_class = Some(key);
        unit.rts.player = Some(player);
        unit.complex.current_research = Some(TechnologyId::new(i32::from(slot)));
        unit.physical_model.location.m[0][3] = f32::from(slot);
        world.units_mut().insert(unit, true)
    };
    let (a, dst) = insert(1, 43);
    let (b, src) = insert(2, 89);
    world.units_mut().get_mut(b).unwrap().complex.container = Some(a);
    let pair = [dst, src];
    {
        let mut records = CopyPair {
            destination: super::super::step::UnitStep::new(&mut world, pair[0], false),
            source: Some(pair[1]),
        };
        assert_eq!(records.upgrades(), [43, 89].map(crate::ids::StatsHandle::from_raw));
        assert_eq!(records.parts(Some(src)), 0);
        assert_ne!(records.read(Query::SameTileSize(Some(src))), 0);
        records.transform();
        records.copy(CopyStep::State { same_size: true });
        records.restore_behavior();
        records.copy(CopyStep::WaypointsAndBuildQueue);
        assert_eq!(records.source(Query::Research), 2);
    }
    assert_eq!(world.units().get(a).unwrap().physical_model.location.m[0][3], 2.);
    world.units_mut().get_mut(b).unwrap().complex.container = Some(b);
    let mut records =
        CopyPair { destination: super::super::step::UnitStep::new(&mut world, pair[0], false), source: Some(pair[1]) };
    records.copy(CopyStep::Container);
    assert_eq!(records.read(LinkedUnit::Container), Some(src));
    records.destination.world.units_mut().remove(b);
    assert_eq!(records.read(LinkedUnit::Container), None);
    assert_eq!(records.upgrades(), [43, 0].map(crate::ids::StatsHandle::from_raw));
}

#[test]
fn free_parts_releases_model_before_verification_and_skips_a_reused_slot() {
    use crate::units::{cu_small::ModelPlacement, eu_more, step::UnitStep};
    let mut world = crate::World::new();
    let mut unit = Box::new(crate::world::Unit::new(true));
    let old = crate::geom::catalog::ModelId::from_raw(9);
    unit.physical_model.model = old;
    unit.complex.turret_angles.push(0.2);
    unit.rts.is_valid = true;
    let (key, handle) = world.units_mut().insert(unit, true);
    let pending = PendingModelRelease::free_parts(UnitStep::new(&mut world, handle, false));
    let u = world.units().get(key).unwrap();
    assert!(u.complex.turret_angles.is_empty());
    assert_eq!(u.physical_model.model, old);
    assert_eq!(
        pending.finish_free_node(&mut UnitStep::new(&mut world, handle, false), ModelPlacement::cleared(), false),
        Err(key)
    );
    let u = world.units().get(key).unwrap();
    assert!(u.physical_model.model.is_none());
    assert!(!u.rts.is_node_freed);
    eu_more::release_node(&mut world, handle, Some(key)).unwrap();
    assert!(world.units().get(key).unwrap().rts.is_node_freed);

    let stale = PendingModelRelease::free_parts(UnitStep::new(&mut world, handle, false));
    world.units_mut().remove(key);
    let (other, next) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    world.units_mut().get_mut(other).unwrap().physical_model.model = old;
    assert!(!stale
        .finish_free_node(&mut UnitStep::new(&mut world, next, false), ModelPlacement::cleared(), true)
        .unwrap());
    let u = world.units().get(other).unwrap();
    assert_eq!(u.physical_model.model, old);
    assert!(!u.rts.is_node_freed);
}

#[test]
fn garrison_transfer_runs_before_a_missing_first_queue() {
    use crate::units::step::UnitStep;
    let mut world = crate::World::new();
    let class = crate::ids::ClassId::new(3);
    let mut fields = crate::world::UnitClass::new();
    fields.fields.garrison_capacity = 4;
    world.unit_classes_mut().insert(class, fields);
    let mut receiver = Box::new(crate::world::Unit::new(true));
    receiver.unit.unit_class = Some(class);
    let (id, handle) = world.units_mut().insert(receiver, true);
    let mut donor = Box::new(crate::world::Unit::new(true));
    donor.complex.garrison_count = 2;
    let (source, other) = world.units_mut().insert(donor, true);
    let mut pair = CopyPair { destination: UnitStep::for_tick(&mut world, handle), source: Some(other) };
    pair.take_over_load();
    assert!(!pair.shared_queue(0));
    assert_eq!(world.units().get(id).unwrap().complex.garrison_count, 2);
    assert_eq!(world.units().get(source).unwrap().complex.garrison_count, 0);
}

#[test]
fn copied_goals_recheck_queue_bounds_after_callbacks_and_retain_each_live_link() {
    use crate::units::{goals, step::UnitStep};
    let mut w = crate::World::new();
    let goal = w.goals_mut().alloc(EEUnitGoalKind::kGoalUnloadTransport, false, 0);
    let (owner, dst) = w.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    let (other, src) = w.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    for id in [owner, other] {
        goals::grow_unit_goal_queues(w.units_mut().get_mut(id).unwrap(), 1);
    }
    let source = w.units_mut().get_mut(other).unwrap();
    source.owned_goal_queue_mut(0).unwrap().goals = vec![Some(goal), None];
    source.complex.home_base = Some(other);
    source.complex.container = Some(other);
    let holders = w.units().holders(other).unwrap();
    {
        let mut records = CopyPair { destination: UnitStep::new(&mut w, dst, false), source: Some(src) };
        assert!(records.shared_queue(0));
        assert_eq!(records.goal(0, 0).map(|(id, call)| (id, call.is_some())), Some((Some(goal), true)));
        assert!(matches!(records.goal(0, 1), Some((None, None))));
        assert!(records.goal(0, 2).is_none());
        records.copy(CopyStep::Production);
        assert_eq!(records.retain(LinkedUnit::HomeBase), Some(src));
        records.copy(CopyStep::Container);
        assert_eq!(records.retain(LinkedUnit::Container), Some(src));
    }
    assert_eq!(w.units().holders(other), Some(holders + 2));
    let _ = w.units_mut().get_mut(other).unwrap().pop_owned_goal_queue();
    let records = CopyPair { destination: UnitStep::new(&mut w, dst, false), source: Some(src) };
    assert!(!records.shared_queue(0));
    assert!(records.goal(0, 0).is_none());
}

#[test]
fn reset_defers_held_units_until_the_last_queue_destructor() {
    let mut w = crate::World::new();
    let mut u = Box::new(crate::world::Unit::new(true));
    w.units_mut().name(&mut u);
    crate::units::goals::grow_unit_goal_queues(&mut u, 1);
    let (owner, _) = w.units_mut().insert(u, true);
    let (held, _) = w.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    let u = w.units_mut().get_mut(owner).unwrap();
    u.complex.held_units = vec![Some(held)];
    let first = QueueCleanup::pop(u, 1).after_reset(&mut w, owner);
    let QueueCleanup::Excess(queue, 0) = first else { panic!("expected one queue") };
    drop(queue);
    let next = QueueCleanup::Done.after_reset(&mut w, owner);
    let QueueCleanup::Held(pending) = next else { panic!("expected the first held link") };
    assert_eq!(pending.owner, owner);
}

#[test]
fn random_heading_is_drawn_once_even_without_a_class() {
    let mut world = crate::World::new();
    let mut actor = Box::new(crate::world::Unit::new(true));
    actor.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    let handle = world.units_mut().insert(actor, true).1;
    let mut expected = ee_base::random::URandom::new(23);
    world.restore_gameplay_seed(expected.seed);
    let pending = UnitReset::Init(1).advance(&mut world, Some(handle), ResetStage::Effects { released: None });
    assert!(matches!(pending, Some(ResetBoundary::Model(_))));
    let heading = world.units().get_by_handle(handle).unwrap().complex.f220;
    assert_eq!(heading.to_bits(), (expected.generate() * TWO_PI).to_bits());
    assert_eq!(world.gameplay_seed(), expected.seed);
}

#[test]
fn effect_checksum_wraps_across_both_lists() {
    use crate::{
        tech::area_effect::{EeAreaEffectCount, EeAreaEffectFields},
        world::heads::AreaEffectHead,
    };
    let mut world = crate::World::new();
    let mut effect = |player| {
        world.area_effects.effects.insert(AreaEffectHead {
            template: None,
            count: EeAreaEffectCount { reference_count: 1 },
            fields: EeAreaEffectFields { player, ..Default::default() },
        })
    };
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    unit.complex.affecting_area_effects.items = vec![effect(i32::MAX)];
    unit.complex.area_effects.items = vec![effect(1)];
    assert_eq!(diagnostic_checksum(&world, &unit, 8), i32::MIN as u32);
    assert_eq!(diagnostic_checksum(&world, &unit, 0x20), 0);
}

#[test]
fn placement_finishes_before_media_and_later_slots_follow_the_live_upgrade() {
    use crate::units::step::UnitStep;
    let mut world = crate::World::new();
    let key = crate::ids::ClassId::new(3);
    let mut class = crate::world::UnitClass::new();
    class.fields.unit_type = ClassId::new(2);
    class.fields.tile_size = 3;
    class.fields.domains = Domains::SEA;
    class.fields.water_kind = 2;
    class.fields.is_collidable = true;
    class.fields.max_velocity = 1.;
    class.fields.scale = 2.;
    world.unit_classes_mut().insert(key, class);
    let mut first = crate::world::UnitClassUpgrade::new(None);
    first.fields.area_effect_templates = [0, 4, 5, 6].map(AreaEffectId::new);
    let mut owner = Box::new(crate::world::Player::new());
    owner.objects.upgrades = vec![None, None, Some(world.register_upgrade(first))];
    let player = crate::ids::PlayerId::new(1).unwrap();
    world.set_player(player, owner);
    let mut record = Box::new(crate::world::Unit::new(true));
    record.unit.unit_class = Some(key);
    record.complex.num_area_effects = 11;
    let (id, unit) = world.units_mut().insert(record, true);
    let mut placement = [[0.; 4]; 4];
    placement[0][3] = 2.25;
    placement[1][3] = 6.75;
    let setup = InitialPlacement { class: None, placement, player: world.player_key(player) };
    let mut slots = 0..4;
    assert_eq!(setup.next(UnitStep::new(&mut world, unit, false), &mut slots).unwrap().index, 4);
    let u = world.units_mut().get_mut(id).unwrap();
    assert_eq!(u.rts.tile_xy, Some([2, 6]));
    assert_eq!(u.complex.water_state, 3);
    assert_eq!(u.complex.is_collidable, 1);
    assert!(u.complex.can_be_hidden);
    let m = &u.physical_model.location.m;
    assert_eq!((m[0][3], m[1][3]), (3.25, 7.75));
    assert_eq!(u.physical_model.scale, 2.);
    u.physical_model.scale = 3.;
    let mut second = crate::world::UnitClassUpgrade::new(None);
    second.fields.area_effect_templates = [1, 2, 0, 9].map(AreaEffectId::new);
    let replacement = world.register_upgrade(second);
    world.player_mut(player).unwrap().objects.upgrades[2] = Some(replacement);
    assert_eq!(setup.next(UnitStep::new(&mut world, unit, false), &mut slots).unwrap().index, 9);
    let u = world.units().get(id).unwrap();
    assert_eq!(u.physical_model.scale, 3.);
    assert_eq!(u.complex.num_area_effects, 11);
}

#[test]
fn copy_keeps_the_previous_frame_but_reads_the_animation_after_replacement() {
    use crate::units::{cu_small::ModelPlacement, kinds::ObjectKind, step::UnitStep};
    let mut world = crate::World::new();
    let mut add = || {
        let mut u = Box::new(crate::world::Unit::new(true));
        u.rts.object_kind = ObjectKind::ComplexUnit;
        world.units_mut().insert(u, true)
    };
    let (id, dst) = add();
    let (other, src) = add();
    let source = world.units_mut().get_mut(other).unwrap();
    source.physical_model.frame = 13;
    source.complex.animation = 5;
    let (source, frame) =
        CopyPair { destination: UnitStep::for_tick(&mut world, dst), source: Some(src) }.begin_frame().unwrap();
    let changed = world.units_mut().get_mut(other).unwrap();
    changed.physical_model.frame = 17;
    changed.complex.animation = 7;
    let mut pair = CopyPair { destination: UnitStep::for_tick(&mut world, dst), source };
    assert_eq!(pair.install_frame(frame, id, ModelPlacement::cleared()), 7);
    assert_eq!(pair.camouflage(), None);
    // A replacement unit must not receive a stale model or frame.
    pair.install_frame(42, other, ModelPlacement::cleared());
    assert_eq!(world.units().get(id).unwrap().physical_model.frame, 13);
}

#[test]
fn reset_yields_to_effect_destructors_and_samples_the_live_class_after_the_draw() {
    use super::super::{cu_small::ModelPlacement, step::UnitStep};
    use crate::ids::ClassId;
    use UnitEffectList::{Affecting, Generated};
    let mut world = crate::World::new();
    let class = ClassId::new(1);
    world.unit_classes_mut().insert(class, crate::world::UnitClass::new());
    let generated = world.area_effects.fixture_healing(1);
    let incoming = world.area_effects.fixture_healing(2);
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.unit.unit_class = Some(class);
    unit.complex.area_effects.items.push(generated);
    unit.complex.unit_variables = vec![19];
    world.units_mut().name(&mut unit);
    super::super::goals::grow_unit_goal_queues(&mut unit, 1);
    let (key, handle) = world.units_mut().insert(unit, true);
    let advance =
        |stage: ResetStage, w: &mut crate::World| stage.advance(UnitStep::for_tick(w, handle), 1, true).unwrap();
    let ResetBoundary::Cleanup(id, QueueCleanup::Removed(queues)) =
        advance(ResetStage::Start { identity: None }, &mut world)
    else {
        panic!("detach queues first")
    };
    assert_eq!(id, key);
    assert_eq!(queues.len(), 1);
    drop(queues);
    let ResetBoundary::Release(Generated, links) = advance(ResetStage::Effects { released: None }, &mut world) else {
        panic!("generated effects")
    };
    assert_eq!(links.items, [generated]);
    let unit = world.units_mut().get_mut(key).unwrap();
    assert_eq!(unit.complex.area_effects.items, [generated]);
    unit.complex.affecting_area_effects.items.push(incoming);
    let ResetBoundary::Release(Affecting, links) =
        advance(ResetStage::Effects { released: Some(Generated) }, &mut world)
    else {
        panic!("new affecting effect")
    };
    assert_eq!(links.items, [incoming]);
    let unit = world.units().get(key).unwrap();
    assert!(unit.complex.area_effects.items.is_empty());
    assert_eq!(unit.complex.unit_variables, [19]);
    world.observe_draws(|_, world| world.ignore_draws());
    let ResetBoundary::Draw { has_class, has_stats, wait } =
        advance(ResetStage::Effects { released: Some(Affecting) }, &mut world)
    else {
        panic!("random heading")
    };
    let unit = world.units().get(key).unwrap();
    assert!(unit.complex.affecting_area_effects.items.is_empty());
    assert_eq!(unit.complex.unit_variables, [0; 3]);
    assert!(has_class && !has_stats);
    let owner = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(world));
    let heading =
        (&owner as &dyn crate::world::game_hooks::GameWorld).update(|world| wait.finish(&owner, world)).unwrap()
            * TWO_PI;
    let mut world = owner.0.into_inner().unwrap();
    world.class_mut(class).unwrap().fields.initial_garrison_count = 9;
    let ResetBoundary::Model(reset) = advance(ResetStage::Record { has_class, has_stats, heading }, &mut world) else {
        panic!("model cleanup")
    };
    let unit = world.units_mut().get_mut(key).unwrap();
    assert_eq!(unit.complex.f220, heading);
    assert_eq!(unit.complex.garrison_count, 9);
    super::super::goals::grow_unit_goal_queues(unit, 2);
    let ResetBoundary::Cleanup(id, QueueCleanup::Excess(_, count)) =
        advance(ResetStage::Appearance(reset, ModelPlacement::cleared()), &mut world)
    else {
        panic!("shrink extra queue")
    };
    assert_eq!((id, count), (key, 0));
    assert!(matches!(
        advance(ResetStage::Tail { key, count }, &mut world),
        ResetBoundary::Cleanup(_, QueueCleanup::Done)
    ));
    assert_eq!(world.units().get(id).unwrap().goal_queue_count(), 1);
}

#[test]
fn empty_reset_reaches_model_cleanup_in_one_borrow_without_drawing() {
    let mut world = crate::World::new();
    let (_, handle) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    let before = world.gameplay_seed();
    let stage = ResetStage::Start { identity: None };
    let result = stage.advance(super::super::step::UnitStep::for_tick(&mut world, handle), 1, false);
    assert!(matches!(result, Some(ResetBoundary::Model(_))));
    assert_eq!(world.gameplay_seed(), before);
    assert_eq!(world.units().get_by_handle(handle).unwrap().complex.f220, TWO_PI);
}

#[test]
fn fresh_and_pooled_construction_finish_holder_reset_after_model_release() {
    use super::super::{cu_small::ModelPlacement, eu_more::publish_complex};
    for mut operation in [UnitReset::Construct, UnitReset::Create] {
        let pool = matches!(operation, UnitReset::Create);
        let mut world = crate::World::new();
        let seed = world.gameplay_seed();
        let unit = publish_complex(&mut world);
        let key = world.units().id_of_handle(unit).unwrap();
        let Some(ResetBoundary::Model(reset)) =
            operation.advance(&mut world, Some(unit), ResetStage::Start { identity: None })
        else {
            panic!("new allocation must reach the first model boundary");
        };
        // Simulate holder and record changes while the model is being released.
        world.units_mut().set_holders(key, 1);
        world.units_mut().get_mut(key).unwrap().unit.hit_points = 15;
        let next = operation.advance(&mut world, Some(unit), ResetStage::Appearance(reset, ModelPlacement::cleared()));
        assert_eq!(world.units().holders(key), Some(0));
        if pool {
            let Some(ResetBoundary::Cleanup(_, QueueCleanup::Removed(queues))) = next else {
                panic!("pool reset must release the constructor's queue");
            };
            assert_eq!(queues.len(), 1);
            assert!(queues[0].is_empty());
            assert_eq!(world.units().get(key).unwrap().unit.hit_points, 0);
            let Some(ResetBoundary::Model(second)) =
                operation.advance(&mut world, Some(unit), ResetStage::Effects { released: None })
            else {
                panic!("pool reset still releases the model a second time");
            };
            assert!(operation
                .advance(&mut world, Some(unit), ResetStage::Appearance(second, ModelPlacement::cleared()))
                .is_none());
        } else {
            assert!(next.is_none());
            assert_eq!(world.units().get(key).unwrap().unit.hit_points, 15);
        }
        assert_eq!(world.units().get(key).unwrap().goal_queue_count(), 1);
        assert_eq!(world.gameplay_seed(), seed);
    }
}

#[test]
fn only_clear_resets_the_base_after_held_unit_cleanup() {
    for mut operation in [UnitReset::Init(2), UnitReset::Clear] {
        let mut world = crate::World::new();
        let (key, handle) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
        let unit = world.units_mut().get_mut(key).unwrap();
        unit.rts.is_valid = true;
        unit.unit.hit_points = 42;
        assert!(operation.advance(&mut world, Some(handle), ResetStage::Complete).is_none());
        let unit = world.units().get(key).unwrap();
        let clear = matches!(operation, UnitReset::Clear);
        assert_eq!(unit.rts.is_valid, !clear);
        assert_eq!(unit.unit.hit_points, if clear { 0 } else { 42 });
    }
}

#[test]
fn clearing_uses_the_live_kind_once_before_queue_callbacks() {
    use crate::units::kinds::ObjectKind;
    for kind in [ObjectKind::Unit, ObjectKind::ComplexUnit] {
        let mut world = crate::World::new();
        let mut record = Box::new(crate::world::Unit::new(true));
        record.rts.object_kind = kind;
        record.rts.is_valid = true;
        record.unit.hit_points = 45;
        record.push_owned_goal_queue(Box::default());
        let (id, unit) = world.units_mut().insert(record, false);
        let mut clear = UnitReset::Clear;
        let first = clear.advance(&mut world, Some(unit), ResetStage::Start { identity: None });
        if kind == ObjectKind::ComplexUnit {
            assert!(matches!(first,Some(ResetBoundary::Cleanup(_,QueueCleanup::Removed(queues))) if queues.len()==1));
            let record = world.units_mut().get_mut(id).unwrap();
            assert!(record.rts.is_valid);
            assert_eq!(record.unit.hit_points, 45);
            record.rts.object_kind = ObjectKind::Unit;
            let Some(ResetBoundary::Model(model)) =
                clear.advance(&mut world, Some(unit), ResetStage::Effects { released: None })
            else {
                panic!("complex clear must resume after the queue callback");
            };
            assert!(clear
                .advance(
                    &mut world,
                    Some(unit),
                    ResetStage::Appearance(model, super::super::cu_small::ModelPlacement::cleared())
                )
                .is_none());
        } else {
            assert!(first.is_none());
        }
        let record = world.units().get(id).unwrap();
        assert!(!record.rts.is_valid);
        assert_eq!(record.unit.hit_points, 0);
        assert_eq!(record.goal_queue_count(), 1);
    }
}

#[test]
fn native_class_flags_restore_collision_and_preserve_saved_motion() {
    let mut class = crate::world::UnitClass::new();
    class.fields.category = EEUnitCategory::kUnitCategoryLandCitizen;
    class.fields.max_velocity = 2.;
    class.fields.is_collidable = true;
    let mut unit = EeUnitsComplexUnitFields {
        collision_radius: 0.7,
        collision_resolution_count: 3.,
        velocity: 1.5,
        ..Default::default()
    };
    CollisionFlags::read(&class.fields).apply(&mut unit);
    assert_eq!(unit.is_collidable, 1);
    assert!(unit.can_be_hidden && citizen_category(class.fields.category));
    assert!(citizen_category(EEUnitCategory::kUnitCategoryNavalCitizen));
    assert_eq!((unit.collision_radius, unit.collision_resolution_count, unit.velocity), (0.7, 3., 1.5));
    class.fields.is_projectile = true;
    CollisionFlags::read(&class.fields).apply(&mut unit);
    assert_eq!(unit.is_collidable, 0);
    assert!(!unit.can_be_hidden);
}

#[test]
fn missing_pulse_palette_skips_only_the_color_update() {
    use crate::units::step::UnitStep;
    let mut world = crate::World::new();
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.complex.is_tinted = true;
    unit.complex.cloaked = 100;
    unit.complex.color.red = 0.75;
    let (key, handle) = world.units_mut().insert(unit, true);
    let start = world.fanaticism_colors;
    let sample = PulseSample::begin(UnitStep::for_tick(&mut world, handle), 20).unwrap();
    sample.tint().apply(UnitStep::for_tick(&mut world, handle));
    assert_eq!(world.fanaticism_colors, start);
    let cx = &world.units().get(key).unwrap().complex;
    assert_eq!(cx.color.red, 0.75);
    assert_eq!(cx.cloaked, 100);
    assert!(cx.is_tinted);
    assert!(FanaticismColors::sample(20, 80, -1, [0.; 6]).is_none());
    assert!(PulseSample::begin(UnitStep::for_tick(&mut world, handle), 101).is_none());
    let cx = &world.units().get(key).unwrap().complex;
    assert_eq!(cx.cloaked, 0);
    assert!(!cx.is_tinted);
}

#[test]
fn copied_cargo_resumes_after_release_without_retaining_the_links_twice() {
    use crate::units::step::UnitStep;
    let mut world = crate::World::new();
    let mut spawn = || {
        let mut record = Box::new(crate::world::Unit::new(true));
        record.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
        world.units_mut().insert(record, true)
    };
    let (carrier, _) = spawn();
    let (old, source) = spawn();
    let (new, dst) = spawn();
    world.units_mut().get_mut(carrier).unwrap().complex.cargo.push(Some(old));
    let previous = world.units_mut().get_mut(old).unwrap();
    previous.complex.container = Some(carrier);
    previous.complex.home_base = Some(carrier);
    previous.unit.resource_amount = 10;
    world.units_mut().set_holders(old, 1);
    world.units_mut().set_holders(carrier, 3);
    let (pending, release) = CopyPair { destination: UnitStep::for_tick(&mut world, dst), source: Some(source) }
        .finish_copy(Some(source), None)
        .expect("last passenger release");
    assert_eq!(release.unit, Some(source));
    assert_eq!(world.units().holders(carrier), Some(5));
    assert_eq!(world.units().get(carrier).unwrap().complex.cargo, [Some(old)]);
    assert_eq!(world.units().get(new).unwrap().unit.resource_amount, 0);
    world.units_mut().get_mut(old).unwrap().unit.resource_amount = 20;
    assert!(CopyPair { destination: UnitStep::for_tick(&mut world, dst), source: Some(source) }
        .finish_copy(Some(source), Some(pending))
        .is_none());
    assert_eq!(world.units().holders(carrier), Some(4));
    assert_eq!(world.units().get(carrier).unwrap().complex.cargo, [Some(new)]);
    assert_eq!(world.units().get(new).unwrap().unit.resource_amount, 20);
}

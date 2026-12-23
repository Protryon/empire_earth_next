//! Scenario effects that act on a unit by its runtime ID.

use super::effect_types::AttributeChange;
use super::unit_change::{ChangePhase, FollowUp, UnitIdentity, UnitMutation};
use crate::ids::UnitHandle;
/// Stance changes that need no gameplay callback. The selected part must be
/// alive, while the changes themselves belong to its complex root.
#[derive(Clone, Copy)]
pub enum Stance {
    Lock(bool),
    Behavior(usize),
}

pub(super) enum ComplexEdit {
    Deletable(bool),
    Commandable(bool),
    Flight(i32),
    Stance(Stance),
}

impl UnitMutation for ComplexEdit {
    type Output = ();
    fn apply(self, world: &mut crate::World, part: Option<UnitHandle>) {
        let Some(unit) = world.units().get_by_handle(part) else { return };
        if matches!(self, Self::Stance(_)) && unit.unit.mHitPoints <= 0 {
            return;
        }
        let Some(id) = unit.unit.mComplexUnit else { return };
        let Some(current) = world.units().get(id) else { return };
        match self {
            Self::Stance(Stance::Lock(locked)) => set_part_locks(world.units_mut(), id, locked),
            Self::Stance(Stance::Behavior(index)) => {
                if !crate::world::unit_fields::behavior_matches(world, current.complex.mBehavior, index) {
                    let behavior = crate::world::unit_fields::behavior_id_from_index(world, index);
                    world.units_mut().get_mut(id).expect("resolved unit").complex.mBehavior = behavior;
                }
            }
            Self::Deletable(value) => {
                world.units_mut().get_mut(id).expect("resolved unit").complex.mIsDeletable = value
            }
            Self::Commandable(value) => {
                world.units_mut().get_mut(id).expect("resolved unit").complex.mIsCommandable = value
            }
            Self::Flight(value) => {
                if current.complex.mFlightTime != value {
                    world.units_mut().get_mut(id).expect("resolved unit").complex.mFlightTime = value;
                }
            }
        }
    }
}

/// The selected part supplies the player. The complex root receives the AI edit.
pub(super) struct DetachTask;

impl UnitMutation for DetachTask {
    type Output = Option<UnitHandle>;
    fn apply(self, world: &mut crate::World, part: Option<UnitHandle>) -> Option<UnitHandle> {
        let unit = world.units().get_by_handle(part)?;
        let owner = unit.rts.mPlayer.and_then(|id| world.player_key(id));
        let complex = unit.unit.mComplexUnit.and_then(|id| world.units().key_of(id));
        crate::units::player_kind::detach_in(world, owner, complex);
        complex
    }
}

pub(super) struct TaskPermissions {
    pub(super) installed: bool,
}

impl UnitMutation for TaskPermissions {
    type Output = ();
    fn apply(self, world: &mut crate::World, part: Option<UnitHandle>) {
        let Some(unit) = world.units().get_by_handle(part) else { return };
        let Some(root) = unit.unit.mComplexUnit else { return };
        // Installed tasks read class records directly even without a published view.
        let deletable = (self.installed || crate::world::WorldView::header_of(world).is_some())
            && crate::world::UnitView::from_world_handle(world, part)
                .and_then(|u| u.class_in(world))
                .is_some_and(|c| c.unit_class().fields.mIsDeletable);
        if let Some(unit) = world.units_mut().get_mut(root) {
            unit.complex.mIsCommandable = true;
            unit.complex.mIsDeletable = deletable;
        }
    }
}

#[test]
fn task_permissions_resolve_the_root_again_after_enabling() {
    use crate::world::Unit;
    let mut world = crate::World::new();
    let (old, handle) = world.units_mut().insert_unit(Box::new(Unit::new(true)), false);
    let (new, _) = world.units_mut().insert(Box::new(Unit::new(true)), false);
    let (part, source) = world.units_mut().insert_unit(Box::new(Unit::new(false)), false);
    world.units_mut().get_mut(part).unwrap().unit.mComplexUnit = Some(old);
    world.units_mut().get_mut(old).unwrap().complex.mIsCommandable = false;
    assert_eq!(DetachTask.apply(&mut world, Some(source)), Some(handle));
    assert!(world.units().get(old).unwrap().complex.mIsDetachedFromAI);
    world.units_mut().get_mut(part).unwrap().unit.mComplexUnit = Some(new);
    world.units_mut().get_mut(new).unwrap().complex.mIsDeletable = true;
    TaskPermissions { installed: false }.apply(&mut world, Some(source));
    assert!(!world.units().get(old).unwrap().complex.mIsCommandable);
    let updated = &world.units().get(new).unwrap().complex;
    assert!(updated.mIsCommandable);
    assert!(!updated.mIsDeletable);
    world.units_mut().remove(new);
    assert_eq!(DetachTask.apply(&mut world, Some(source)), None);
    TaskPermissions { installed: false }.apply(&mut world, Some(source));
}

pub(super) fn can_face(target: super::effect::EffectUnit) -> bool {
    target.alive_complex()
        && (!target.has_goal || i64::from(target.command) == super::effect::EE_SCENARIO_K_ACTION_IDLE)
        && target.turns()
}

/// Retain the original loop bound across effects. Resolve the list again
/// after each callback so changes to the remaining IDs are visible.
#[derive(Default)]
pub(super) struct MemberScan {
    next: usize,
    limit: Option<usize>,
}

impl MemberScan {
    pub(super) fn finished(&self) -> bool {
        self.limit == Some(self.next)
    }

    pub(super) fn remaining<'a>(&'a mut self, ids: &'a [u32]) -> impl Iterator<Item = u32> + 'a {
        let limit = *self.limit.get_or_insert(ids.len());
        std::iter::from_fn(move || {
            if self.next >= limit {
                return None;
            }
            let id = ids[self.next];
            self.next += 1;
            Some(id)
        })
    }
}

#[test]
fn member_scan_resumes_with_the_live_ids_and_original_count() {
    let mut scan = MemberScan::default();
    assert_eq!(scan.remaining(&[2, 4, 6]).find(|&id| id == 4), Some(4));
    assert!(!scan.finished());
    assert_eq!(scan.remaining(&[9, 8, 7, 6]).collect::<Vec<_>>(), [7]);
    assert!(scan.finished());
    let mut unit = super::effect::EffectUnit {
        hit_points: 1,
        complex_handle: UnitHandle::from_u64(3),
        turns: true,
        has_goal: true,
        command: 0,
        ..Default::default()
    };
    assert!(!can_face(unit));
    unit.command = super::effect::EE_SCENARIO_K_ACTION_IDLE as u32;
    assert!(can_face(unit));
    unit.hit_points = 0;
    assert!(!can_face(unit));
}

pub enum RenameTarget {
    Members(u32),
    Class { slot: i32, class: u32 },
}

#[derive(Debug, Eq, PartialEq)]
pub enum RenameResult {
    Complete,
    EmptySelection,
}

pub trait UnitEffects {
    fn clear_goals(&mut self, id: u32, queue: u32, sim_world: &mut crate::World);
    fn clear_queue(&mut self, id: u32, queue: u32, sim_world: &mut crate::World);
    fn unit_action(&mut self, id: u32, action: i32, sim_world: &mut crate::World);
    fn change_members(&mut self, object: u32, effect: MemberEffect, sim_world: &mut crate::World);
    fn apply_unit_goal(&mut self, id: u32, sim_world: &mut crate::World);
    fn convert_unit(&mut self, id: u32, player: i32, sim_world: &mut crate::World);
    fn face_members(&mut self, object: u32, yaw: f32, immediate: bool, sim_world: &mut crate::World);
    fn rename(&mut self, target: RenameTarget, sim_world: &mut crate::World) -> RenameResult;
    fn refresh_panel(&mut self, sim_world: &mut crate::World);
    fn explore(&mut self, id: u32, sim_world: &mut crate::World);
    fn set_member_stance(&mut self, object: u32, stance: Stance, sim_world: &mut crate::World);
    fn patrol_town(&mut self, id: u32, sim_world: &mut crate::World);
    fn change_unit_attribute(
        &mut self,
        targets: AttributeTargets,
        change: AttributeChange,
        sim_world: &mut crate::World,
    );
}

#[cfg(test)]
use super::effect_trace::Trace;
#[cfg(test)]
impl<T: super::host::Host> UnitEffects for T {
    fn clear_goals(&mut self, id: u32, queue: u32, _sim_world: &mut crate::World) {
        self.record(Trace::ClearGoals, &[i64::from(id), i64::from(queue)]);
    }
    fn clear_queue(&mut self, id: u32, queue: u32, _sim_world: &mut crate::World) {
        self.record(Trace::ClearQueue, &[i64::from(id), i64::from(queue)]);
    }
    fn unit_action(&mut self, id: u32, action: i32, _sim_world: &mut crate::World) {
        self.record(Trace::Action, &[i64::from(id), i64::from(action)]);
    }
    fn change_members(&mut self, object: u32, effect: MemberEffect, sim_world: &mut crate::World) {
        use super::effect::{alive_complex, count, unit, unit_at};
        let freeze = matches!(effect, MemberEffect::Freeze);
        for i in 0..count(self, object, sim_world) {
            let id = unit_at(self, object, i, sim_world);
            if let MemberEffect::Kill(kill) = effect {
                if self.effect_unit(id as u32, sim_world).is_some_and(|u| u.hit_points > 0) {
                    self.record(Trace::Kill, &[id, i64::from(kill)]);
                }
                continue;
            }
            if !alive_complex(self, id, sim_world) {
                continue;
            }
            if freeze {
                self.clear_goals(id as u32, 0, sim_world);
                if let Some(action) = freeze_action(unit(self, id, sim_world)) {
                    self.unit_action(id as u32, action, sim_world);
                }
            }
            let deletable = !freeze && unit(self, id, sim_world).deletable;
            self.record(Trace::SetDeletable, &[id, i64::from(deletable)]);
            self.record(Trace::SetDisabled, &[id, i64::from(freeze)]);
            self.record(Trace::SetCommandable, &[id, i64::from(!freeze)]);
        }
    }
    fn apply_unit_goal(&mut self, id: u32, _sim_world: &mut crate::World) {
        self.record(Trace::UnitSetGoal, &[i64::from(id)]);
    }
    fn convert_unit(&mut self, id: u32, player: i32, _sim_world: &mut crate::World) {
        self.record(Trace::Convert, &[i64::from(id), i64::from(player)]);
    }
    fn face_members(&mut self, object: u32, yaw: f32, immediate: bool, sim_world: &mut crate::World) {
        use super::effect::{count, unit_at};
        for i in 0..count(self, object, sim_world) {
            let id = unit_at(self, object, i, sim_world);
            if self.effect_unit(id as u32, sim_world).is_some_and(can_face) {
                let args = [id, i64::from(yaw.to_bits())];
                if self.record(Trace::FaceTest, &args) != 0 {
                    self.record(if immediate { Trace::FaceSet } else { Trace::FaceGoal }, &args);
                }
            }
        }
    }
    fn rename(&mut self, target: RenameTarget, sim_world: &mut crate::World) -> RenameResult {
        match target {
            RenameTarget::Members(object) => {
                let count = super::effect::count(self, object, sim_world);
                if count == 0 {
                    return RenameResult::EmptySelection;
                }
                for i in 0..count {
                    let id = super::effect::unit_at(self, object, i, sim_world);
                    if self.effect_unit(id as u32, sim_world).is_some_and(|u| u.hit_points > 0) {
                        self.record(Trace::RenameUnit, &[id]);
                    }
                }
            }
            RenameTarget::Class { slot, class } => {
                self.record(Trace::RenameClass, &[i64::from(slot), i64::from(class)]);
            }
        }
        RenameResult::Complete
    }
    fn refresh_panel(&mut self, _sim_world: &mut crate::World) {
        self.record(Trace::RefreshPanel, &[]);
    }
    fn explore(&mut self, id: u32, _sim_world: &mut crate::World) {
        self.record(Trace::StanceExplore, &[i64::from(id)]);
    }
    fn set_member_stance(&mut self, object: u32, stance: Stance, sim_world: &mut crate::World) {
        for i in 0..super::effect::count(self, object, sim_world) {
            let id = super::effect::unit_at(self, object, i, sim_world);
            if !self.effect_unit(id as u32, sim_world).is_some_and(|u| u.alive_complex()) {
                continue;
            }
            match stance {
                Stance::Lock(locked) => self.record(Trace::Lock, &[id, i64::from(locked)]),
                Stance::Behavior(index) => self.record(Trace::Behavior, &[id, index as i64]),
            };
        }
    }
    fn patrol_town(&mut self, id: u32, _sim_world: &mut crate::World) {
        self.record(Trace::StanceTownPatrol, &[i64::from(id)]);
    }
    fn change_unit_attribute(
        &mut self,
        targets: AttributeTargets,
        change: AttributeChange,
        sim_world: &mut crate::World,
    ) {
        use super::effect::{count, unit_at};
        let AttributeChange { attribute, percent, amount, mode } = change;
        let record = |host: &mut Self, id: Option<u32>| {
            host.record(
                Trace::ChangeUnit,
                &[
                    id.map_or(-1, i64::from),
                    i64::from(attribute),
                    i64::from(percent),
                    i64::from(amount),
                    i64::from(mode),
                ],
            );
        };
        match targets {
            AttributeTargets::Single(id) => record(self, id),
            AttributeTargets::Members { object, selected } => {
                for i in 0..count(self, object, sim_world) {
                    let id = unit_at(self, object, i, sim_world);
                    if self.effect_unit(id as u32, sim_world).is_some_and(|u| !selected || u.hit_points > 0 || u.tree) {
                        record(self, u32::try_from(id).ok());
                    }
                }
            }
        }
    }
}

#[test]
fn stance_checks_the_selected_part_and_edits_its_live_root() {
    use crate::world::Unit;
    let mut world = crate::World::new();
    let (root, _) = world.units_mut().insert(Box::new(Unit::new(true)), false);
    let (part, h) = world.units_mut().insert_unit(Box::new(Unit::new(false)), false);
    let data = &mut world.units_mut().get_mut(part).unwrap().unit;
    data.mComplexUnit = Some(root);
    data.mHitPoints = 0;
    ComplexEdit::Stance(Stance::Lock(true)).apply(&mut world, Some(h));
    assert!(!world.units().get(root).unwrap().complex.mIsLocked);
    world.units_mut().get_mut(part).unwrap().unit.mHitPoints = 1;
    ComplexEdit::Stance(Stance::Lock(true)).apply(&mut world, Some(h));
    ComplexEdit::Deletable(true).apply(&mut world, Some(h));
    ComplexEdit::Commandable(true).apply(&mut world, Some(h));
    ComplexEdit::Flight(15).apply(&mut world, Some(h));
    let fields = &world.units().get(root).unwrap().complex;
    assert!(fields.mIsLocked && fields.mIsDeletable && fields.mIsCommandable);
    assert_eq!(fields.mFlightTime, 15);
    world.units_mut().remove(root);
    ComplexEdit::Stance(Stance::Behavior(1)).apply(&mut world, Some(h));
}

/// A gate lock affects its root, second part and fourth part. These part
/// names follow GetSecondPart/GetFourthPart, counting back from the last
/// linked part. No game callbacks occur while walking the links.
fn set_part_locks(units: &mut crate::world::unit::Units, gate: crate::ids::UnitId, locked: bool) {
    let mut last = gate;
    while let Some(next) = units.get(last).and_then(|u| u.complex.mNextPart).filter(|&id| units.get(id).is_some()) {
        last = next;
    }
    let previous = |id| units.get(id).and_then(|u| u.complex.mPreviousPart);
    let fourth = previous(last).and_then(previous);
    let second = fourth.and_then(previous);
    for id in [Some(gate), second, fourth].into_iter().flatten() {
        if let Some(u) = units.get_mut(id) {
            if u.complex.mIsLocked != locked {
                u.complex.mIsLocked = locked;
            }
        }
    }
}

#[cfg(test)]
#[test]
fn gate_lock_resolves_parts_from_the_end_and_ignores_a_stale_tail() {
    use crate::world::unit::{Unit, Units};
    let mut units = Units::new();
    let ids: [_; 6] = std::array::from_fn(|_| units.insert(Box::new(Unit::new(true)), false).0);
    for pair in ids.windows(2) {
        units.get_mut(pair[0]).unwrap().complex.mNextPart = Some(pair[1]);
        units.get_mut(pair[1]).unwrap().complex.mPreviousPart = Some(pair[0]);
    }
    units.remove(ids[5]).unwrap();
    let replacement = units.insert(Box::new(Unit::new(true)), false).0;
    set_part_locks(&mut units, ids[0], true);
    let live = [ids[0], ids[1], ids[2], ids[3], ids[4], replacement];
    assert_eq!(live.map(|id| units.get(id).unwrap().complex.mIsLocked), [true, true, true, false, false, false]);
    set_part_locks(&mut units, ids[0], false);
    assert!(live.into_iter().all(|id| !units.get(id).unwrap().complex.mIsLocked));
}

#[cfg(not(test))]
mod live {
    use super::{AttributeChange, AttributeTargets, MemberAction, MemberEffect, Stance, UnitEffects};
    use crate::ids::UnitHandle;
    use crate::scenario::{host::EeScenarioHost, world_views::ScenarioUnit::PlayerBucket};
    use crate::units::{cu_body::game::Game, cu_misc, unit_queries::SavedComplex};

    use super::{RenameResult, RenameTarget};
    use crate::scenario::group_orders::{assemble_group, GroupOrders, GroupTask, Members};
    struct FaceGround([f32; 3]);

    impl super::UnitMutation for FaceGround {
        type Output = ();
        fn apply(self, world: &mut crate::World, part: Option<UnitHandle>) {
            crate::units::cu_more::place_on_ground(world, crate::units::step::StepUnit::ComplexOf(part), self.0);
        }
    }

    /// Clearing the previous goal can replace the root. Allocate from the
    /// surviving unit's current pose without another lookup between the two.
    struct TurnGoal(f32);

    impl super::UnitMutation for TurnGoal {
        type Output = Option<crate::ids::GoalId>;
        fn apply(self, world: &mut crate::World, part: Option<UnitHandle>) -> Self::Output {
            use crate::units::{goal_obj::GoalSeed, location::EeUnitsLocationGoal};
            let root = world.units().get_by_handle(part)?.unit.mComplexUnit?;
            let loc = world.units().get(root)?.physical_model.location;
            GoalSeed::Location(EeUnitsLocationGoal {
                location: [loc.m[0][3], loc.m[1][3], loc.m[2][3]],
                forced_move: true,
                should_face: true,
                yaw: self.0,
                ..Default::default()
            })
            .insert_in(world, true)
        }
    }

    fn stance_group(host: &mut EeScenarioHost<'_>, id: u32, sim_world: &mut crate::World) {
        let state = host.ctx.run_state_mut().expect("effect run");
        let _ = assemble_group(host.scene, state, Members::Stance(id), |_, _| Some(()), sim_world);
        host.group_keep_mobile(sim_world);
    }

    impl UnitEffects for EeScenarioHost<'_> {
        fn clear_goals(&mut self, id: u32, queue: u32, sim_world: &mut crate::World) {
            crate::units::cu_life::clear_actor_goals(
                &mut Game::for_owner(self.scene.owner()),
                crate::units::step::StepUnit::SavedComplex(id),
                queue as usize,
                sim_world,
            );
        }
        fn clear_queue(&mut self, id: u32, queue: u32, sim_world: &mut crate::World) {
            cu_misc::clear_goal_queue(
                &mut Game::for_owner(self.scene.owner()),
                SavedComplex(id),
                queue.into(),
                sim_world,
            );
        }
        fn unit_action(&mut self, id: u32, action: i32, sim_world: &mut crate::World) {
            crate::units::cu_body::start_saved_action(self.scene.owner(), id, action, sim_world);
        }
        fn change_members(&mut self, object: u32, effect: MemberEffect, sim_world: &mut crate::World) {
            effect.walk(
                self.scene,
                object,
                |action, sim_world| match action {
                    MemberAction::Clear(id) => self.clear_goals(id, 0, sim_world),
                    MemberAction::Start(id, action) => self.unit_action(id, action, sim_world),
                    MemberAction::Airport(_, change) => {
                        cu_misc::finish_disabled(&mut Game::for_owner(self.scene.owner()), change, 0, sim_world)
                    }
                    MemberAction::Kill(handle, kill) => {
                        crate::units::unit_calls::game::kill_for(
                            self.scene.owner(),
                            Some(handle),
                            kill,
                            false,
                            false,
                            sim_world,
                        );
                    }
                },
                sim_world,
            );
        }
        fn apply_unit_goal(&mut self, id: u32, sim_world: &mut crate::World) {
            crate::units::goals::unit_set_goal_in(
                self.scene.owner(),
                SavedComplex(id),
                crate::units::goals::QueueEntry {
                    goal: self.ctx.run_state_mut().expect("effect run").mUnitGoal,
                    index: 0,
                },
                false,
                sim_world,
            );
        }
        fn convert_unit(&mut self, id: u32, player: i32, sim_world: &mut crate::World) {
            if self.ctx.run_mut().is_some() {
                crate::units::uu_body::game::convert(
                    self.scene.owner(),
                    self.scene.records(|records| records.saved(id).handle, sim_world),
                    player.into(),
                    false,
                    sim_world,
                );
            }
        }
        fn face_members(&mut self, object: u32, yaw: f32, immediate: bool, sim_world: &mut crate::World) {
            enum Phase {
                Scan,
                Ground(u32, FaceGround),
                Turn(u32),
            }
            enum Action {
                Next,
                Face(u32, Option<UnitHandle>, Option<ee_base::math::types::GeTransformation>),
                Apply(u32, Option<crate::ids::GoalId>),
            }
            let mut scan = super::MemberScan::default();
            let mut phase = Phase::Scan;
            loop {
                let action = self.scene.edit(
                    |mut edit| {
                        match phase {
                            Phase::Scan => {}
                            Phase::Ground(id, ground) => {
                                edit.unit(PlayerBucket(id), ground);
                                // Terrain capture may have queued an observer.
                                // Resume at the next member even if outputs persist.
                                if edit.has_outputs() {
                                    return Some(Action::Next);
                                }
                            }
                            Phase::Turn(id) => {
                                return Some(Action::Apply(id, edit.unit(PlayerBucket(id), TurnGoal(yaw))))
                            }
                        }
                        if scan.finished() {
                            return None;
                        }
                        let records = edit.snapshot();
                        let obj = records.current_lists().object(object as usize).expect("live object");
                        scan.remaining(&obj.mUnits.items).find_map(|id| {
                            let unit = records.saved(id);
                            if !super::can_face(unit.effect()?) {
                                return None;
                            }
                            let transform = unit.transform();
                            super::needs_turn(transform, yaw)
                                .then(|| Action::Face(id, unit.complex_handle(), transform))
                        })
                    },
                    sim_world,
                );
                phase = match action {
                    None => break,
                    Some(Action::Next) => Phase::Scan,
                    Some(Action::Apply(id, goal)) => {
                        if let Some(goal) = goal {
                            self.ctx.run_state_mut().expect("effect run").mUnitGoal = Some(goal);
                        }
                        self.apply_unit_goal(id, sim_world);
                        self.unit_action(id, crate::units::group::EE_ACTION_PREPARE_TO_MOVE, sim_world);
                        if scan.finished() {
                            break;
                        }
                        Phase::Scan
                    }
                    Some(Action::Face(id, complex, transform)) if immediate => {
                        let state = self.ctx.run_state_mut().expect("effect run");
                        if let Some(transform) = transform {
                            state.mFace = transform;
                        }
                        state.mFace.set_orientation(ee_base::math::transform::RotationOrder::Ypr, yaw, 0., 0.);
                        crate::units::u12a_small::game::set_transformation_of(
                            self.scene.owner(),
                            complex,
                            &state.mFace.m,
                            true,
                            sim_world,
                        );
                        let m = &state.mFace.m;
                        Phase::Ground(id, FaceGround([m[0][3], m[1][3], m[2][3]]))
                    }
                    Some(Action::Face(id, complex, _)) => {
                        // Clearing goals can replace the unit. Resolve its location afterwards.
                        crate::units::cu_life::clear_goals(
                            &mut Game::for_owner(self.scene.owner()),
                            complex,
                            0,
                            sim_world,
                        );
                        Phase::Turn(id)
                    }
                }
            }
        }
        fn rename(&mut self, target: RenameTarget, sim_world: &mut crate::World) -> RenameResult {
            let Some(effect) = self.ctx.run_mut().map(|run| run.effect) else {
                return RenameResult::Complete;
            };
            self.scene.edit(|edit| edit.rename(effect, target), sim_world)
        }
        fn refresh_panel(&mut self, sim_world: &mut crate::World) {
            crate::world::outputs::MediaRequest::refresh_group().submit(self.scene.owner(), sim_world);
        }
        fn explore(&mut self, id: u32, sim_world: &mut crate::World) {
            stance_group(self, id, sim_world);
            self.plan_group(GroupTask::Explore, sim_world);
        }
        fn set_member_stance(&mut self, object: u32, stance: Stance, sim_world: &mut crate::World) {
            if (self.scene.header.is_none() && self.scene.offline.is_none())
                || (matches!(stance, Stance::Behavior(_)) && self.ctx.run_mut().is_none())
            {
                return;
            }
            self.scene.edit(|edit| edit.set_member_stance(object, stance), sim_world);
        }
        fn patrol_town(&mut self, id: u32, sim_world: &mut crate::World) {
            let state = self.ctx.run_state_mut().expect("effect run");
            let Some((patrol, target)) = assemble_group(
                self.scene,
                state,
                Members::Stance(id),
                |records, _| records.saved(id).town_patrol().and_then(|(route, target)| Some((route, target?))),
                sim_world,
            ) else {
                return;
            };
            self.group_keep_mobile(sim_world);
            let state = self.ctx.run_state_mut().expect("effect run");
            state.mGroupGoal = Some(crate::units::goal_calls::patrol_in(
                self.scene.owner(),
                true,
                Some(patrol),
                Some(target),
                sim_world,
            ));
            self.plan_group(GroupTask::Patrol, sim_world);
        }
        fn change_unit_attribute(
            &mut self,
            targets: AttributeTargets,
            change: AttributeChange,
            sim_world: &mut crate::World,
        ) {
            if self.scene.offline.is_none() && self.scene.header.is_none() {
                return;
            }
            crate::scenario::entry::apply_attributes(self.scene, targets, change, sim_world);
        }
    }
}

#[derive(Clone, Copy)]
pub enum AttributeTargets {
    Single(Option<u32>),
    Members { object: u32, selected: bool },
}

pub(super) struct AttributeWalk {
    targets: AttributeTargets,
    change: AttributeChange,
    scan: MemberScan,
}

impl AttributeWalk {
    pub(super) fn new(targets: AttributeTargets, change: AttributeChange) -> Self {
        Self { targets, change, scan: MemberScan::default() }
    }

    pub(super) fn finished(&self) -> bool {
        self.scan.finished()
    }

    /// Single-target effects record even a missing unit. Objects skip missing
    /// members and recheck the list after each callback or capture.
    pub(super) fn advance(
        &mut self,
        world: &mut crate::World,
        manager: Option<crate::ids::ScenarioManagerId>,
        recording: bool,
    ) -> Option<(UnitIdentity, Option<FollowUp>)> {
        use super::unit_views::SavedUnit;
        while !self.finished() {
            let target = match self.targets {
                AttributeTargets::Single(id) => {
                    self.scan.limit = Some(0);
                    id.map_or(UnitIdentity::MISSING, |id| SavedUnit::resolve(world, id).identity())
                }
                AttributeTargets::Members { object, selected } => {
                    let lists = super::store::ScenarioLists::new(world.scenario(), manager);
                    let members = lists.object(object as usize).expect("live object");
                    self.scan.remaining(&members.mUnits.items).find_map(|id| {
                        let unit = SavedUnit::resolve(world, id);
                        let target = unit.effect()?;
                        (!selected || target.hit_points > 0 || target.tree).then(|| unit.identity())
                    })?
                }
            };
            let next = ChangePhase::Start(self.change).apply(world, target.handle);
            if recording || next.is_some() || world.has_outputs() {
                return Some((target, next));
            }
        }
        None
    }
}

fn freeze_action(target: super::effect::EffectUnit) -> Option<i32> {
    use super::effect::*;
    let category = i64::from(target.category);
    if flies(category) && i64::from(target.command) != EE_SCENARIO_K_ACTION_IDLE {
        Some(EE_SCENARIO_K_ACTION_CIRCLE as i32)
    } else if category == EE_SCENARIO_K_CATEGORY_GATE {
        Some(EE_SCENARIO_K_ACTION_CLOSING as i32)
    } else {
        (!target.wall).then_some(EE_SCENARIO_K_ACTION_IDLE as i32)
    }
}

#[derive(Clone, Copy)]
pub enum MemberEffect {
    Freeze,
    Unfreeze,
    Kill(bool),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum MemberAction {
    Clear(u32),
    Start(u32, i32),
    Airport(u32, (Option<UnitHandle>, i64)),
    Kill(UnitHandle, bool),
}

impl MemberEffect {
    fn walk(
        self,
        scene: super::world_views::ScenarioContext<'_>,
        object: u32,
        mut run: impl FnMut(MemberAction, &mut crate::World),
        sim_world: &mut crate::World,
    ) {
        let mut scan = MemberScan::default();
        let mut previous = None;
        while let Some(action) = scene.edit(|edit| edit.advance_members(self, object, &mut scan, previous), sim_world) {
            run(action, sim_world);
            previous = Some(action);
        }
    }

    /// Finish the callback's pending edits before reading the next live ID.
    /// Freeze always re-resolves the part. A kill instead follows the held
    /// handle, even if another unit now has the same runtime ID.
    pub(super) fn advance(
        self,
        world: &mut crate::World,
        manager: Option<crate::ids::ScenarioManagerId>,
        object: u32,
        scan: &mut MemberScan,
        previous: Option<MemberAction>,
    ) -> Option<MemberAction> {
        use super::unit_views::SavedUnit;
        match previous {
            Some(MemberAction::Clear(id) | MemberAction::Start(id, _)) => {
                let part = SavedUnit::resolve(world, id);
                if matches!(previous, Some(MemberAction::Clear(_))) {
                    if let Some(action) = freeze_action(part.effect().unwrap_or_default()) {
                        return Some(MemberAction::Start(id, action));
                    }
                }
                let handle = part.handle;
                ComplexEdit::Deletable(false).apply(world, handle);
                if let Some(key) = world.units().get_by_handle(handle).and_then(|u| u.unit.mComplexUnit) {
                    if let Some(change) = crate::units::step::UnitStep::retained(world, key)
                        .disable(0)
                        .filter(|&(_, traffic)| traffic != 0)
                    {
                        return Some(MemberAction::Airport(id, change));
                    }
                }
                ComplexEdit::Commandable(false).apply(world, handle);
            }
            Some(MemberAction::Airport(id, _)) => {
                let part = SavedUnit::resolve(world, id).handle;
                ComplexEdit::Commandable(false).apply(world, part);
            }
            Some(MemberAction::Kill(handle, _)) => {
                use crate::units::player_units::{queue_kill_in, Roster};
                if world.units().get_by_handle(handle).is_some_and(|u| u.rts.mTileNode.is_none()) {
                    queue_kill_in(world, Roster::OwnerOf(Some(handle)), handle, false);
                }
            }
            None => {}
        }
        while !scan.finished() {
            let (id, handle, deletable) = {
                let lists = super::store::ScenarioLists::new(world.scenario(), manager);
                let members = lists.object(object as usize).expect("live object");
                let mut remaining = scan.remaining(&members.mUnits.items);
                if let Self::Kill(kill) = self {
                    return remaining.find_map(|id| {
                        SavedUnit::resolve(world, id).living_handle().map(|handle| MemberAction::Kill(handle, kill))
                    });
                }
                remaining.find_map(|id| {
                    let unit = SavedUnit::resolve(world, id);
                    let target = unit.effect()?;
                    target.alive_complex().then_some((id, unit.handle, target.deletable))
                })?
            };
            if matches!(self, Self::Freeze) {
                return Some(MemberAction::Clear(id));
            }
            ComplexEdit::Deletable(deletable).apply(world, handle);
            if let Some(key) = world.units().get_by_handle(handle).and_then(|u| u.unit.mComplexUnit) {
                crate::units::step::UnitStep::retained(world, key).enable(0);
            }
            ComplexEdit::Commandable(true).apply(world, handle);
        }
        None
    }
}

fn needs_turn(transform: Option<ee_base::math::types::GeTransformation>, yaw: f32) -> bool {
    use ee_base::math::um::um_arctan2;
    let heading = transform.map_or_else(|| um_arctan2(0., 0.), |t| um_arctan2(t.m[1][0], t.m[0][0]));
    const ONE_DEGREE: f32 = 0.017_453_292;
    (yaw - heading).abs() >= ONE_DEGREE
}

#[test]
fn facing_compares_the_heading_within_one_degree() {
    use ee_base::math::{types::GeTransformation, um::um_arctan2};
    let mut t = GeTransformation::IDENTITY;
    t.m[1][0] = 2.;
    let heading = um_arctan2(2., 1.);
    assert!(!needs_turn(Some(t), heading + 0.01));
    assert!(needs_turn(Some(t), heading + 0.1));
    assert!(!needs_turn(None, um_arctan2(0., 0.)));
}

#[cfg(test)]
fn check_attribute_members(
    scene: super::world_views::ScenarioContext<'_>,
    _owner: &super::world_views::TestOwner,
    id: crate::ids::UnitId,
    saved: u32,
    sim_world: &mut crate::World,
) {
    sim_world.units_mut().get_mut(id).unwrap().complex.mUnitVariables = vec![4];
    let targets = AttributeTargets::Members { object: 0, selected: true };
    let change = AttributeChange { attribute: 17, amount: 2, mode: 0, percent: false };
    let variable = |w: &crate::World| w.units().get(id).unwrap().complex.mUnitVariables[0];
    let mut walk = AttributeWalk::new(targets, change);
    assert_eq!(scene.edit(|edit| edit.apply_attributes(&mut walk, false), sim_world), None);
    assert_eq!(variable(sim_world), 8);
    let mut walk = AttributeWalk::new(targets, change);
    let (unit, next) = scene.edit(|edit| edit.apply_attributes(&mut walk, true), sim_world).unwrap();
    assert_eq!(unit.id, saved as i32);
    assert_eq!(next, None);
    assert_eq!(variable(sim_world), 10);
    sim_world.units_mut().get_mut(id).unwrap().unit.mHitPoints = 0;
    assert!(scene.edit(|edit| edit.apply_attributes(&mut walk, true), sim_world).is_none());
    assert_eq!(variable(sim_world), 10);
    sim_world.units_mut().get_mut(id).unwrap().unit.mHitPoints = 1;
    let mut missing = AttributeWalk::new(AttributeTargets::Single(None), change);
    assert_eq!(
        scene.edit(|edit| edit.apply_attributes(&mut missing, true), sim_world),
        Some((UnitIdentity::MISSING, None))
    );
    assert!(missing.finished());
}

#[test]
fn member_callbacks_recheck_live_ids_for_freeze_and_the_held_unit_for_kill() {
    let arena = super::world_views::TestOwner::new();
    let scene = arena.scene();

    use super::lists::ScenarioElementKind::Objects;
    use crate::units::player_lists::{EeUnitsPlayerLists, PlayerList};
    use crate::world::view_tests::FakeWorld;
    let mut header = FakeWorld::default();
    let slot = crate::ids::PlayerId::new(1).unwrap();
    let saved = 0x0100_0007;
    let (id, held, object) = arena.update(|world| {
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.rts.mPlayer = Some(slot);
        unit.rts.mUnitID = saved;
        unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        unit.rts.mTileNode = crate::ids::TileNodeHandle::from_u64(1);
        let class = crate::ids::ClassId::new(1);
        let mut airport = crate::world::UnitClass::new();
        airport.fields.mAirTrafficType = 1;
        world.unit_classes_mut().insert(class, airport);
        unit.unit.mUnitClass = Some(class);
        unit.unit.mHitPoints = 1;
        let (id, held) = world.units_mut().insert(unit, false);
        world.units_mut().get_mut(id).unwrap().unit.mComplexUnit = Some(id);
        let mut owner = Box::new(crate::world::Player::new());
        owner.lists = Some(Box::<EeUnitsPlayerLists>::default());
        owner.buckets[7].first = crate::ids::UnitHandle::from_u64(held);
        owner.buckets[7].count = 1;
        header.rts.mNumPlayers = 2;
        header.rts.mPlayers[1] = world.name_player(&mut owner).raw();
        world.set_player(slot, owner);
        let store = world.scenario_mut();
        let manager = store.new_manager();
        let object = store.new_element(Objects);
        store.manager_mut(manager).unwrap().lists.list_mut(Objects).push(object);
        store.element_mut(object).unwrap().as_object_mut().unwrap().mUnits.items.extend([0, saved, saved]);
        header.fields.mScenarioManager = manager.to_raw() as usize;
        header.publish_in(world);
        (id, held, object)
    });
    arena.update(|sim_world| check_attribute_members(scene, &arena, id, saved, sim_world));
    let mut actions = Vec::new();
    arena.update(|sim_world| {
        MemberEffect::Freeze.walk(
            scene,
            0,
            |action, _sim_world| {
                actions.push(action);
                if let MemberAction::Airport(_, _) = action {
                    {
                        let world = &mut *_sim_world;
                        let complex = &mut world.units_mut().get_mut(id).unwrap().complex;
                        assert!(!complex.mIsDeletable);
                        complex.mIsCommandable = true;
                        // Replace the next ID and append another beyond the original loop bound.
                        let ids = &mut world
                            .scenario_mut()
                            .element_mut(object)
                            .unwrap()
                            .as_object_mut()
                            .unwrap()
                            .mUnits
                            .items;
                        ids[2] = 0;
                        ids.push(saved);
                    }
                }
            },
            sim_world,
        )
    });
    assert_eq!(
        actions,
        [
            MemberAction::Clear(saved),
            MemberAction::Start(saved, 5000),
            MemberAction::Airport(saved, (UnitHandle::from_u64(held), 1))
        ]
    );
    assert!(!arena.inspect(|world| world.units().get(id).unwrap().complex.mIsCommandable));
    assert!(arena.inspect(|world| world.units().get(id).unwrap().complex.mIsDisabled));
    arena.update(|sim_world| {
        MemberEffect::Unfreeze.walk(scene, 0, |_, _sim_world| panic!("enabling an airport is a local edit"), sim_world)
    });
    assert!(!arena.inspect(|world| world.units().get(id).unwrap().complex.mIsDisabled));
    assert!(arena.inspect(|world| world.units().get(id).unwrap().complex.mIsCommandable));

    arena.update(|world| {
        world.scenario_mut().element_mut(object).unwrap().as_object_mut().unwrap().mUnits.items = vec![saved; 3];
    });
    let mut calls = 0;
    arena.update(|sim_world| {
        MemberEffect::Kill(true).walk(
            scene,
            0,
            |action, _sim_world| {
                assert_eq!(action, MemberAction::Kill(UnitHandle::from_u64(held).unwrap(), true));
                calls += 1;
                {
                    let world = &mut *_sim_world;
                    if calls == 2 {
                        let unit = world.units_mut().get_mut(id).unwrap();
                        assert!(!unit.rts.mIsQueuedForDelete);
                        unit.rts.mTileNode = None;
                    } else if calls == 3 {
                        assert!(world.units_mut().remove(id).unwrap().unit.rts.mIsQueuedForDelete);
                    }
                }
            },
            sim_world,
        )
    });
    assert_eq!(calls, 3);
    arena.update(|world| {
        assert_eq!(world.player(slot).unwrap().lists.as_deref().unwrap()[PlayerList::Killed], [held]);
        world.take_player(slot);
    });
}

#[test]
fn names_graphics_and_casts_resolve_only_current_members() {
    let sim_world = &mut crate::World::new();
    use super::calamity_effects::{CalamityIndex, CastScan, CastStep, MemberTarget};
    use super::lists::ScenarioElementKind::{Effects, Objects};
    use super::world_views::{ScenarioContext, TestOwner};
    use crate::world::view_tests::FakeWorld;
    let mut header = FakeWorld::default();
    let owner = TestOwner::new();
    let saved = 0x0100_0007;
    let (effect, object, id, upgrade) = owner.update(|world| {
        let class = crate::ids::ClassId::new(0);
        let mut kind = crate::world::UnitClass::new();
        kind.fields.mUnitType = 0;
        kind.fields.mIsScenarioSelectable = true;
        world.unit_classes_mut().insert(class, kind);
        let upgrade = world.register_upgrade(crate::world::UnitClassUpgrade::new(Some(class)));
        let mut unit = Box::new(crate::world::Unit::new(false));
        unit.rts.mUnitID = saved;
        unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_UNIT;
        unit.unit.mStats = crate::ids::StatsHandle::from_u64(upgrade);
        unit.unit.mHitPoints = 0;
        let (id, handle) = world.units_mut().insert(unit, false);
        let mut player = Box::new(crate::world::Player::new());
        player.objects.upgrades.push(upgrade);
        player.buckets[7].first = crate::ids::UnitHandle::from_u64(handle);
        player.buckets[7].count = 1;
        header.rts.mNumPlayers = 2;
        header.rts.mPlayers[1] = world.name_player(&mut player).raw();
        world.set_player(crate::ids::PlayerId::new(1).unwrap(), player);

        let store = world.scenario_mut();
        let manager = store.new_manager();
        let effect = store.new_element(Effects);
        store.element_mut(effect).unwrap().as_effect_mut().unwrap().mNewName.assign_str("Scout");
        let object = store.new_element(Objects);
        store.manager_mut(manager).unwrap().lists.list_mut(Objects).push(object);
        store.element_mut(object).unwrap().as_object_mut().unwrap().mUnits.items.extend([0, saved, saved]);
        header.fields.mScenarioManager = manager.to_raw() as usize;
        header.publish_in(world);
        (effect, object, id, upgrade)
    });
    let scene = ScenarioContext { header: owner.inspect(|world| world.published()), ..owner.scene() };
    owner.update(|sim_world| {
        scene.records(
            |records| {
                use super::media_effects::FlareTarget;
                assert_eq!(FlareTarget::Tile(3, 7).resolve(&records), Some((3, 7)));
                assert_eq!(FlareTarget::Object(0).resolve(&records), None);
            },
            sim_world,
        )
    });
    let rename = |_sim_world: &mut crate::World, target| {
        owner.update(|sim_world| scene.edit(|edit| edit.rename(effect, target), sim_world))
    };
    let name = || owner.inspect(|w| w.upgrade(upgrade).unwrap().name().bytes_vec());
    assert_eq!(rename(sim_world, RenameTarget::Members(0)), RenameResult::Complete);
    assert!(name().is_empty());
    owner.update(|w| w.units_mut().get_mut(id).unwrap().unit.mHitPoints = 12);
    assert_eq!(rename(sim_world, RenameTarget::Members(0)), RenameResult::Complete);
    assert_eq!(name(), b"Scout");
    owner.update(|sim_world| {
        scene.records(
            |records| {
                use super::objeval::MemberCheck;
                let checked = records.object_selection(object, Some(MemberCheck { index: 1, include_dead: false }));
                assert_eq!(checked.count, 3);
                let member = checked.candidate.expect("living saved unit");
                assert!(member.passed);
                assert_eq!(member.id as u32, saved);
            },
            sim_world,
        )
    });
    owner.inspect(|world| {
        let obj = world.scenario().element(object).unwrap().as_object().unwrap();
        assert_eq!(
            super::world_views::matching_parent_units(
                world,
                scene.view(world),
                &obj.mFields,
                &obj.mUnits.items,
                &[0],
                world
            ),
            [saved, saved]
        );
        assert!(super::world_views::matching_parent_units(
            world,
            scene.view(world),
            &obj.mFields,
            &obj.mUnits.items,
            &[1],
            world
        )
        .is_empty());
    });
    use super::effect::{GraphicKind, GraphicPlacement, GraphicTarget};
    let mut index = 0;
    let placement = GraphicPlacement::Object { object: 0, kind: GraphicKind::Marching };
    let mut next = |_sim_world: &mut crate::World| {
        owner.update(|sim_world| scene.records(|records| placement.next(&records, &mut index), sim_world))
    };
    let Some(GraphicTarget::Between([first, second])) = next(sim_world) else { panic!("expected adjacent units") };
    assert_eq!(first, second);
    let mut single = 0;
    let pair = GraphicPlacement::Object { object: 0, kind: GraphicKind::Pair };
    let Some(GraphicTarget::Unit(target)) =
        owner.update(|sim_world| scene.records(|records| pair.next(&records, &mut single), sim_world))
    else {
        panic!("plain unit cannot start a pair")
    };
    assert_eq!(target, first);
    let mut tile = 0;
    let Some(GraphicTarget::Point(point)) = owner
        .update(|sim_world| scene.records(|records| GraphicPlacement::Tile(0, 0).next(&records, &mut tile), sim_world))
    else {
        panic!("missing tile fallback")
    };
    assert_eq!((point.x, point.y, point.z), (0.5, 0.5, 0.));

    let state = super::run_state::EeScenarioRunState::default();
    let mut scan = CastScan::Object { object: 0, index: 0, mode: MemberTarget::Unit };
    let mut cast = || owner.update(|world| scan.step(world, &state, CalamityIndex(1), None));
    assert!(matches!(cast(), Some(CastStep::Skip)));
    assert!(matches!(cast(), Some(CastStep::Skip)));
    let root = owner.update(|world| {
        let (root, _) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
        world.units_mut().get_mut(id).unwrap().unit.mComplexUnit = Some(root);
        root
    });
    owner.update(|world| {
        use crate::units::unit_queries::{SavedComplex, UnitAddress};
        let part = world.units().handle_of(id).unwrap();
        world.unit_ids.register(saved, part as usize);
        let unit = SavedComplex(saved).handle(world);
        assert_eq!(unit, UnitHandle::from_u64(world.units().handle_of(root).unwrap()));
        assert_ne!(unit, UnitHandle::from_u64(part));
    });
    let (group, root_handle) = owner.update(|world| {
        use crate::units::group_obj;
        let group = group_obj::new_active_group(world, None);
        let part = world.units().key_of(id).unwrap();
        world.groups_mut().get_raw_mut(group.to_raw()).unwrap().units =
            vec![part, crate::ids::UnitHandle::fixture(999), part];
        (group, world.units().handle_of(root).unwrap())
    });
    owner.update(|sim_world| {
        scene.records(
            |records| {
                let mut members = vec![42];
                records.garrison_members(Some(group), &mut members);
                assert_eq!(members, [root_handle, 0, root_handle]);
                records.garrison_members(None, &mut members);
                assert!(members.is_empty());
            },
            sim_world,
        )
    });
    owner.update(|sim_world| scene.edit(|edit| edit.set_member_stance(0, Stance::Lock(true)), sim_world));
    assert!(owner.inspect(|w| w.units().get(root).unwrap().complex.mIsLocked));
    let graphic = owner.update(|w| {
        drop(w.take_outputs());
        w.shared.graphic_effects.fixture(
            ee_data::tables::EeDataGraphicEffectFields { mKind: 0x10, mDetailLevel: 2, ..Default::default() },
            0,
        )
    });
    let graphic = crate::world::graphic_effects::GraphicEffectId::from_handle(graphic).unwrap();
    assert_eq!(GraphicKind::from_id(0x10), GraphicKind::AreaIcon);
    let mut icons = 0;
    let placement = GraphicPlacement::Object { object: 0, kind: GraphicKind::AreaIcon };
    assert!(matches!(
        owner.update(|sim_world| scene.edit(|edit| edit.place_graphic(placement, graphic, &mut icons), sim_world)),
        Some(GraphicTarget::IconQueued)
    ));
    let outputs = owner.update(crate::World::take_outputs).unwrap();
    assert!(matches!(outputs.as_slice(), [crate::world::outputs::Output::AreaIcon(icon)]
        if icon.source == id && icon.unit == first.raw_u64() && icon.graphic_effect == graphic && icon.reserved.is_none()));
    owner.update(|w| {
        let store = w.scenario_mut();
        store.element_mut(object).unwrap().as_object_mut().unwrap().mUnits.items.clear();
        store.element_mut(effect).unwrap().as_effect_mut().unwrap().mNewName.assign_str("Scout class");
    });
    assert!(owner
        .update(|sim_world| scene.edit(|edit| edit.place_graphic(placement, graphic, &mut icons), sim_world))
        .is_none());
    assert!(cast().is_none());
    assert!(next(sim_world,).is_none());
    assert_eq!(rename(sim_world, RenameTarget::Members(0)), RenameResult::EmptySelection);
    rename(sim_world, RenameTarget::Class { slot: 1, class: 0 });
    assert_eq!(name(), b"Scout class");

    use super::create::{Creation, Step};
    owner.update(|world| {
        world.scenario_mut().element_mut(object).unwrap().as_object_mut().unwrap().mFields.mIsSelectOnMap = false;
    });
    let (target, step) =
        owner.update(|sim_world| scene.records(|records| Creation::new(effect).advance(&records), sim_world)).unwrap();
    assert_eq!(target, object);
    match step {
        Step::Create { index, fields } => {
            assert_eq!(index, 0);
            assert!(!fields.mIsSelectOnMap);
        }
        Step::Copy(copy) => panic!("unexpected copy {copy:?}"),
    }
}

//! TEST ONLY: the combat records of a unit's state (the units' lane, round 5; were EECombatGoals.cpp's
//! `EECombatCaptureShot`, `EECombatCaptureXAction`, `EECombatCaptureHostRead`, `EECombatCaptureXRead`): each call's
//! words, read through the world views, then folded (capture_fold.rs: CBSO, CBXA, CBQR, CBXR). The C++ callers
//! call these entry points through ee/EECombatGoals.h's inline members of the same names.

use crate::combat::cg_query::{ActionRecord, ShotRecord};
use crate::combat::goal_dispatch::{GOAL_ATTACK_GROUND, GOAL_ATTACK_UNIT};
use crate::ids::UnitHandle;

/// What a shot's and an action's record read of a unit (`EEComplexUnit`'s members).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct UnitFacts {
    pub id: u32,
    pub command: u32,
    pub animation: u32,
    pub physics_action: u32,
    pub hit_points: u32,
    /// the goal's kind (None: no goal) and, for an attack goal, its target's id (0 none); for an attack-ground goal,
    /// its point's bits
    pub goal: Option<u8>,
    pub attack_target: u32,
    pub ground: [u32; 3],
    pub location: [f32; 3],
    pub rotting: u32,
    pub flight_time: u32,
    pub cloaked: u32,
    pub opacity: f32,
    pub velocity: f32,
    pub population: u32,
    pub tile_x: u32,
    pub reload_timer: u32,
    pub weapon_tag_point: u32,
    pub ammunition: u32,
    pub special_attack: bool,
    pub firing_high: bool,
    pub experience: u32,
    pub resource_amount: u32,
    pub last_attacker: u32,
    pub target_search_timer: u32,
}

/// CBSO's 22 words (`EECombatCaptureShot(func, unit, before)`).
pub fn shot_words(func: ShotRecord, u: &UnitFacts, before: u32) -> [u32; 22] {
    let mut r = [0u32; 22];
    r[0] = func as u32;
    r[1] = u.id;
    r[2] = before;
    r[3] = u.command;
    r[4] = u.animation;
    r[5] = u.physics_action;
    r[6] = u.hit_points;
    r[7] = u.goal.map_or(0xffff_ffff, u32::from);
    match u.goal {
        Some(GOAL_ATTACK_UNIT) => r[8] = u.attack_target,
        Some(GOAL_ATTACK_GROUND) => r[9..12].copy_from_slice(&u.ground),
        _ => {}
    }
    r[12] = u.location[0].to_bits();
    r[13] = u.location[1].to_bits();
    r[14] = u.location[2].to_bits();
    r[15] = u.rotting;
    r[16] = u.flight_time;
    r[17] = u.cloaked;
    r[18] = u.opacity.to_bits();
    r[19] = u.velocity.to_bits();
    r[20] = u.population;
    r[21] = u.tile_x;
    r
}

/// CBXA's 20 words (`EECombatCaptureXAction(func, unit, target, before)`; `target` the target's facts, if any).
pub fn action_words(func: ActionRecord, u: &UnitFacts, target: Option<&UnitFacts>, before: u32) -> [u32; 20] {
    [
        func as u32,
        u.id,
        target.map_or(0, |t| t.id),
        before,
        u.command,
        u.animation,
        u.hit_points,
        u.reload_timer,
        u.weapon_tag_point,
        u.ammunition,
        u.flight_time,
        u32::from(u.special_attack),
        u32::from(u.firing_high),
        u.experience,
        u.goal.map_or(0xffff_ffff, u32::from),
        // EECombatShotTarget: the attack goal's target
        if u.goal == Some(GOAL_ATTACK_UNIT) { u.attack_target } else { 0 },
        target.map_or(0, |t| t.hit_points),
        target.map_or(0, |t| t.resource_amount),
        u.last_attacker,
        u.target_search_timer,
    ]
}

/// Resolve the impact, current goal and owner in one post-query snapshot.
/// The goal state (not the active goal used by CBSO) determines the target.
fn impact_words(w: &crate::World, unit: Option<crate::ids::UnitId>, found: Option<UnitHandle>) -> [u32; 7] {
    let source = unit.and_then(|id| w.units().get(id));
    let target = source
        .and_then(|u| u.complex.mGoalState)
        .and_then(|id| w.goals().get(id))
        .filter(|g| g.kind == GOAL_ATTACK_UNIT)
        .and_then(|g| match &g.state {
            crate::world::GoalKind::AttackUnit(attack) => w.units().get_by_handle(attack.target),
            _ => None,
        });
    let firing = source
        .and_then(|u| u.complex.mOwner)
        .and_then(|id| w.units().get(id))
        .map_or(u32::MAX, |owner| u32::from(owner.complex.mIsFiringHigh));
    [
        crate::combat::cg_query::HostRead::ImpactUnit as u32,
        source.map_or(0, |u| u.rts.mUnitID),
        target.map_or(0, |u| u.rts.mUnitID),
        u32::from(found.is_some()),
        w.units().get_by_handle(found).map_or(0, |u| u.rts.mUnitID),
        firing,
        0,
    ]
}

fn gate_words(world: &crate::World, pair: [Option<UnitHandle>; 2], result: bool) -> [u32; 7] {
    let [source, other] = pair.map(|handle| world.units().get_by_handle(handle).map_or(0, |u| u.rts.mUnitID));
    [super::cg_query::HostRead::GateClosed as u32, source, other, u32::from(result), 0, 0, 0]
}

pub(super) fn capture_gate(world: &crate::World, pair: [Option<UnitHandle>; 2], result: bool) {
    let recording = &world.shared.recording;
    if recording.active() {
        recording.fold_combat(super::capture_fold::Batch::HostReads, &bytes(&gate_words(world, pair, result)));
    }
}

fn enemy_words(source: &crate::world::Unit, result: bool) -> [u32; 7] {
    [
        super::cg_query::HostRead::EnemyInRange as u32,
        source.rts.mUnitID,
        0,
        u32::from(result),
        source.complex.mTargetSearchTimer as u32,
        0,
        0,
    ]
}

#[cfg(not(test))]
pub(super) fn capture_enemy(world: &crate::World, source: &crate::world::Unit, result: bool) {
    let recording = &world.shared.recording;
    if recording.active() {
        recording.fold_combat(super::capture_fold::Batch::HostReads, &bytes(&enemy_words(source, result)));
    }
}

pub(super) enum IgnoreChange {
    Remember,
    Check { ignored: bool, check_location: bool },
}

/// CBXR records the list after renewal, expiry or removal. Hash in place so
/// recording never requires a second arena borrow or a cloned list.
fn ignored_words(world: &crate::World, [unit, target]: [Option<UnitHandle>; 2], change: IgnoreChange) -> [u32; 7] {
    use super::cg_query::ExtraRead;
    let source = world.units().get_by_handle(unit);
    let entries = source.map_or(&[][..], |u| u.complex.mIgnoredTargets.as_slice());
    let mut hash = 0x811c_9dc5u32;
    for e in entries {
        let fields = [e.mTileX as u32, e.mTileY as u32, e.mFromX as u32, e.mFromY as u32, e.mUnitID, e.mTime];
        for b in fields.iter().flat_map(|f| f.to_le_bytes()) {
            hash = (hash ^ u32::from(b)).wrapping_mul(0x0100_0193);
        }
    }
    let (func, result, location) = match change {
        IgnoreChange::Check { ignored, check_location } => {
            (ExtraRead::IsIgnored, u32::from(ignored), u32::from(check_location))
        }
        IgnoreChange::Remember => (ExtraRead::Ignore, 0, 0),
    };
    [
        func as u32,
        source.map_or(0, |u| u.rts.mUnitID),
        world.units().get_by_handle(target).map_or(0, |u| u.rts.mUnitID),
        result,
        location,
        entries.len() as u32,
        hash,
    ]
}

pub(super) fn capture_ignored(world: &crate::World, pair: [Option<UnitHandle>; 2], change: IgnoreChange) {
    let recording = &world.shared.recording;
    if recording.active() {
        recording.fold_combat(super::capture_fold::Batch::ExtraReads, &bytes(&ignored_words(world, pair, change)));
    }
}

fn bytes(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|w| w.to_le_bytes()).collect()
}

pub(super) mod facts {
    use super::*;
    use crate::world::UnitView;

    /// A unit's id through the units arena (0 for no unit), resolved against `w`.
    pub(super) fn id_in(w: &crate::World, unit: Option<UnitHandle>) -> u32 {
        w.units().get_by_handle(unit).map_or(0, |u| u.rts.mUnitID)
    }

    pub(crate) fn facts_in(w: &crate::World, u: &UnitView<'_>) -> UnitFacts {
        let mut f = UnitFacts {
            id: u.id(),
            hit_points: u.hit_points() as u32,
            resource_amount: u.resource_amount() as u32,
            tile_x: u.tile_xy().0 as u32,
            ..Default::default()
        };
        if !u.is_complex() {
            return f;
        }
        let c = u.complex_fields();
        f.command = u.command_type();
        f.animation = c.mAnimation;
        f.physics_action = c.mCurrentPhysicsAction;
        let goal_id = c.mActiveGoal;
        f.goal = goal_id.and_then(|gid| w.goals().get(gid).map(|x| x.kind));
        match f.goal {
            Some(GOAL_ATTACK_UNIT) => {
                let target = match goal_id.and_then(|gid| w.goals().get(gid).map(|x| &x.state)) {
                    Some(crate::world::GoalKind::AttackUnit(a)) => a.target,
                    _ => None,
                };
                f.attack_target = id_in(w, target);
            }
            Some(GOAL_ATTACK_GROUND) => {
                f.ground = match goal_id.and_then(|gid| w.goals().get(gid).map(|x| &x.state)) {
                    Some(crate::world::GoalKind::AttackGround(g)) => g.target,
                    _ => [0; 3],
                };
            }
            _ => {}
        }
        f.location = u.location_in(w);
        f.rotting = c.mRottingAwayTime as u32;
        f.flight_time = c.mFlightTime as u32;
        f.cloaked = c.mCloaked;
        f.opacity = c.mOpacity;
        f.velocity = c.mVelocity;
        f.population = u.player_id().and_then(|pid| w.player(pid)).map_or(0, |p| p.saved.mPopulationCount as u32);
        f.reload_timer = c.mReloadTimer as u32;
        f.weapon_tag_point = c.mWeaponTagPoint;
        f.ammunition = c.mAmmunition;
        f.special_attack = c.mIsSpecialAttack;
        f.firing_high = c.mIsFiringHigh;
        f.experience = u32::from(c.mExperience);
        f.last_attacker = c.mLastAttacker.and_then(|id| w.units().get(id)).map_or(0, |v| v.rts.mUnitID);
        f.target_search_timer = c.mTargetSearchTimer as u32;
        f
    }
}

#[cfg(not(test))]
#[allow(clippy::unnecessary_cast)] // c_ulong and c_long are 64 bits off Windows
pub(crate) mod game {
    use super::facts::{facts_in, id_in};
    use super::*;
    use crate::combat::capture_fold::Batch;
    use crate::combat::cg_query::CapturedRead;
    use crate::world::UnitView;

    pub(crate) fn capture_impact(world: &crate::World, unit: Option<crate::ids::UnitId>, found: Option<UnitHandle>) {
        world.shared.recording.fold_combat(Batch::HostReads, &bytes(&impact_words(world, unit, found)));
    }

    #[derive(Clone, Copy)]
    pub(crate) struct ShotCapture {
        pub func: ShotRecord,
        pub unit: Option<UnitHandle>,
        pub before: u32,
    }

    impl ShotCapture {
        /// A water-plane callback can replace the unit. Ordinary flight
        /// updates and retiring missiles already sampled the final edit.
        pub(crate) fn commit(
            self,
            owner: &dyn crate::world::game_hooks::GameWorld,
            recording: &crate::app::capture::Recording,
            sample: Option<UnitFacts>,
            sim_world: &crate::World,
        ) {
            let facts = sample.or_else(|| {
                crate::units::rec::with_world_unit_in(
                    owner,
                    self.unit,
                    |world, id, _| {
                        let view = UnitView::from_world_id(world, id).expect("resolved shot");
                        facts_in(world, &view)
                    },
                    sim_world,
                )
            });
            if let Some(u) = facts {
                recording.fold_combat(Batch::Shots, &bytes(&shot_words(self.func, &u, self.before)));
            }
        }
    }

    /// Copy both records in one borrow. Commit after any related CBAD record.
    pub(crate) struct ActionSample {
        recording: std::sync::Arc<crate::app::capture::Recording>,
        unit: UnitFacts,
        target: Option<UnitFacts>,
    }

    impl ActionSample {
        pub(crate) fn read(w: &crate::World, unit: Option<UnitHandle>, target: Option<UnitHandle>) -> Option<Self> {
            if !w.shared.recording.active() {
                return None;
            }
            Some(Self::from_source(w, UnitView::from_world_handle(w, unit)?, target))
        }

        fn from_source(w: &crate::World, unit: UnitView<'_>, target: Option<UnitHandle>) -> Self {
            Self {
                recording: w.shared.recording.clone(),
                unit: facts_in(w, &unit),
                target: UnitView::from_world_handle(w, target).map(|v| facts_in(w, &v)),
            }
        }

        pub(crate) fn commit(self, func: ActionRecord, before: u32) {
            self.recording.fold_combat(
                Batch::ExtraActions,
                &bytes(&action_words(func, &self.unit, self.target.as_ref(), before)),
            );
        }
    }

    #[derive(Clone, Copy)]
    pub(crate) struct ReadCapture {
        pub read: CapturedRead,
        pub target: Option<UnitHandle>,
        pub result: i32,
        pub extra: [u32; 3],
    }

    pub(crate) fn capture_read_with(
        world_owner: &dyn crate::world::game_hooks::GameWorld,
        unit: Option<UnitHandle>,
        prepare: impl FnOnce(Option<&crate::world::Unit>) -> ReadCapture,
        sim_world: &crate::World,
    ) {
        let query = crate::units::unit_queries::UnitQueries { unit, class: None };
        if let Some(sample) = query.inspect_target_for(
            world_owner,
            |source| {
                let view = source.unit();
                let id = view.map_or(0, |v| v.rts.mUnitID);
                ReadSample::read(source.world, id, || prepare(view))
            },
            sim_world,
        ) {
            sample.commit();
        }
    }

    pub(crate) struct ReadSample {
        recording: std::sync::Arc<crate::app::capture::Recording>,
        cap: ReadCapture,
        ids: [u32; 2],
    }

    impl ReadSample {
        pub(crate) fn read(w: &crate::World, id: u32, prepare: impl FnOnce() -> ReadCapture) -> Option<Self> {
            if !w.shared.recording.active() {
                return None;
            }
            let cap = prepare();
            Some(Self { recording: w.shared.recording.clone(), cap, ids: [id, id_in(w, cap.target)] })
        }

        pub(crate) fn finish(mut self, result: bool, tolerance: bool) {
            self.cap.extra[2] = u32::from(tolerance);
            self.cap.result = i32::from(result);
            self.commit();
        }

        pub(crate) fn commit(self) {
            let Self { recording, cap, ids: [unit, target] } = self;
            let [a, b, c] = cap.extra;
            let words = |func: u32| [func, unit, target, cap.result as u32, a, b, c];
            match cap.read {
                CapturedRead::Host(func) => recording.fold_combat(Batch::HostReads, &bytes(&words(func as u32))),
                CapturedRead::Extra(func) => recording.fold_combat(Batch::ExtraReads, &bytes(&words(func as u32)[..6])),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enemy_capture_keeps_raw_post_search_timer_bits() {
        let mut source = crate::world::Unit::new(true);
        source.rts.mUnitID = 42;
        source.complex.mTargetSearchTimer = 250;
        assert_eq!(enemy_words(&source, true), [4, 42, 0, 1, 250, 0, 0]);
        source.complex.mTargetSearchTimer = -1;
        assert_eq!(enemy_words(&source, false), [4, 42, 0, 0, u32::MAX, 0, 0]);
    }

    #[test]
    fn gate_capture_uses_unit_ids_and_zeroes_a_retired_target() {
        let mut world = crate::World::new();
        let [(_, unit), (target, other)] = [42, 77].map(|id| {
            let mut unit = Box::new(crate::world::Unit::new(true));
            unit.rts.mUnitID = id;
            world.units_mut().insert(unit, false)
        });
        assert_eq!(
            gate_words(&world, [UnitHandle::from_u64(unit), UnitHandle::from_u64(other)], true),
            [3, 42, 77, 1, 0, 0, 0]
        );
        world.units_mut().remove(target);
        assert_eq!(
            gate_words(&world, [UnitHandle::from_u64(unit), UnitHandle::from_u64(other)], false),
            [3, 42, 0, 0, 0, 0, 0]
        );
    }

    #[test]
    fn ignored_records_hash_the_post_edit_list_and_resolve_both_ids() {
        use crate::combat::world::{ignore_target, is_target_ignored};
        let mut world = crate::World::new();
        let pair = [1007, 1100].map(|id| {
            let mut unit = Box::new(crate::world::Unit::new(true));
            unit.rts.mUnitID = id;
            unit.rts.mTileX = 1;
            unit.rts.mTileY = 2;
            world.units_mut().insert(unit, false).1
        });
        let [unit, target] = pair;
        ignore_target(&mut world, UnitHandle::from_u64(unit), UnitHandle::from_u64(target));
        let mut hash = 0x811c_9dc5u32;
        for f in [1u32, 2, 1, 2, 1100, 30000] {
            for byte in f.to_le_bytes() {
                hash = (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193);
            }
        }
        assert_eq!(
            ignored_words(&world, pair.map(UnitHandle::from_u64), IgnoreChange::Remember),
            [2, 1007, 1100, 0, 0, 1, hash]
        );
        assert!(is_target_ignored(&mut world, UnitHandle::from_u64(unit), UnitHandle::from_u64(target), false));
        world.units_mut().get_by_handle_mut(target).unwrap().rts.mTileX = 7;
        let result = is_target_ignored(&mut world, UnitHandle::from_u64(unit), UnitHandle::from_u64(target), true);
        assert!(!result);
        assert_eq!(
            ignored_words(
                &world,
                pair.map(UnitHandle::from_u64),
                IgnoreChange::Check { ignored: result, check_location: true }
            ),
            [1, 1007, 1100, 0, 1, 0, 0x811c_9dc5]
        );
    }

    #[test]
    fn impact_records_the_goal_target_separately_from_the_unit_hit() {
        use crate::world::{GoalKind, Unit};
        let mut w = crate::World::new();
        let mut add = |id| {
            let mut u = Box::new(Unit::new(true));
            u.rts.mUnitID = id;
            w.units_mut().insert(u, false)
        };
        let (source, _) = add(11);
        let (owner, _) = add(12);
        let (_, target) = add(13);
        let (_, found) = add(14);
        assert_eq!(impact_words(&w, Some(source), None), [1, 11, 0, 0, 0, u32::MAX, 0]);
        let goal = w.goals_mut().alloc(GOAL_ATTACK_UNIT, false, 0);
        w.goals_mut().get_mut(goal).unwrap().state =
            GoalKind::AttackUnit(crate::combat::goal_attack::EeCombatAttackGoal {
                target: UnitHandle::from_u64(target),
                ..Default::default()
            });
        w.units_mut().get_mut(owner).unwrap().complex.mIsFiringHigh = true;
        let u = w.units_mut().get_mut(source).unwrap();
        u.complex.mOwner = Some(owner);
        u.complex.mGoalState = Some(goal);
        assert_eq!(impact_words(&w, Some(source), UnitHandle::from_u64(found)), [1, 11, 13, 1, 14, 1, 0]);
    }

    #[test]
    fn a_shot_record_puts_the_goal_target_where_its_kind_says() {
        let mut u = UnitFacts {
            id: 7,
            goal: Some(GOAL_ATTACK_UNIT),
            attack_target: 9,
            ground: [1, 2, 3],
            ..Default::default()
        };
        u.location = [1.0, 2.0, 3.0];
        let r = shot_words(ShotRecord::TorpedoUpdate, &u, 4);
        assert_eq!(&r[..3], &[5, 7, 4]);
        assert_eq!(r[7], 2);
        assert_eq!(&r[8..12], &[9, 0, 0, 0]);
        assert_eq!(r[12], 1.0f32.to_bits());
        u.goal = Some(GOAL_ATTACK_GROUND);
        assert_eq!(&shot_words(ShotRecord::TorpedoUpdate, &u, 4)[8..12], &[0, 1, 2, 3]);
        u.goal = None;
        let r = shot_words(ShotRecord::TorpedoUpdate, &u, 4);
        assert_eq!(r[7], 0xffff_ffff);
        assert_eq!(&r[8..12], &[0, 0, 0, 0]);
    }

    #[test]
    fn an_action_record_reads_its_target() {
        let u = UnitFacts {
            id: 1,
            goal: Some(GOAL_ATTACK_UNIT),
            attack_target: 3,
            special_attack: true,
            ..Default::default()
        };
        let t = UnitFacts { id: 3, hit_points: 40, resource_amount: 2, ..Default::default() };
        let r = action_words(ActionRecord::Attacked, &u, Some(&t), 8);
        assert_eq!(&r[..4], &[2, 1, 3, 8]);
        assert_eq!(r[11], 1);
        assert_eq!(&r[14..18], &[2, 3, 40, 2]);
        let r = action_words(ActionRecord::Attacked, &UnitFacts::default(), None, 0);
        assert_eq!(r[2], 0);
        assert_eq!(r[14], 0xffff_ffff);
        assert_eq!(r[15], 0);
    }

    #[test]
    fn words_are_little_endian_bytes() {
        assert_eq!(bytes(&[1, 0x0102_0304]), vec![1, 0, 0, 0, 4, 3, 2, 1]);
    }
}

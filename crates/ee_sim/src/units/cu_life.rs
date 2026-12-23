//! `EEComplexUnit`'s life-cycle bodies over its C++ members (the units' lane, round 7; were EEComplexUnit.cpp):
//! `CopyFrom`, `ResetEEComplexUnit`, `Init`, `FreeNode`, `SwapGraphic`, `ClearGoals`, `StepAside`, `IsNextToTile`,
//! `UpdateFanaticismColor`, `GetChecksum`. The host operations keep the original callback order.
//! Consecutive record writes share a borrow between callbacks. The choices, loops and arithmetic
//! are here.

// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use crate::ids::{BehaviorId, GoalId, PlayerHandle, UnitClassHandle, UnitHandle};
use crate::units::cu_body::*;
#[cfg(test)]
use crate::units::cu_records::Field;
use crate::units::cu_records::{Change, ClassField, FloatField, LinkedUnit, Query};
use crate::units::unit_bulk::{EeUnitsComplexCopyIn, EeUnitsComplexResetIn};
use crate::world::unit_fields::{EeUnitsComplexUnitFields, EeUnitsOrbital, EeUnitsWheel};

// ResetEEComplexUnit's consecutive field writes, separated by host callbacks.

// FreeNode's

// ClearGoals'

// SwapGraphic's (`a` the old graphic, `b` the new one's handle where noted)

// StepAside's

// IsNextToTile's

// UpdateFanaticismColor's

// GetChecksum's

// Init's

/// The four maxima used to scale the replacement unit.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct UpgradeLimits {
    pub hit_points: i32,
    pub power: i32,
    pub flight_time: i32,
    pub reload_time: i32,
}

/// Each step copies consecutive fields between two callbacks. A callback
/// may replace either unit, so the host resolves both handles afresh.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CopyStep {
    ProjectileStart,
    State { same_size: bool },
    Height,
    Angles { turrets: usize },
    Scaled { src_upgrade: u64, dst_upgrade: u64, copy_cloakable: bool },
    Movement,
    WaypointsAndBuildQueue,
    Production,
    Container,
}

impl CopyStep {
    pub(super) fn apply_in(self, world: &mut crate::World, handles: [Option<UnitHandle>; 2]) {
        let limits = self.limits(|handle| {
            world
                .upgrade(handle)
                .map(|u| UpgradeLimits {
                    hit_points: u.fields.mMaxHitPoints,
                    power: u.fields.mPower,
                    flight_time: u.fields.mFlightTime,
                    reload_time: u.fields.mReloadTime,
                })
                .unwrap_or_default()
        });
        if let Some((dst, src)) = world.units_mut().get2_by_handle_mut(handles) {
            // A missing source path leaves the destination path intact. The
            // build queue is replaced unconditionally, even for an empty source.
            if self == Self::WaypointsAndBuildQueue {
                if let Some(path) = &src.waypoints {
                    dst.waypoints = Some(path.clone());
                }
            }
            self.apply(&mut dst.complex, &src.complex, limits);
        }
    }

    fn limits(self, get: impl Fn(u64) -> UpgradeLimits) -> [UpgradeLimits; 2] {
        match self {
            Self::Scaled { src_upgrade, dst_upgrade, .. } => [get(src_upgrade), get(dst_upgrade)],
            _ => Default::default(),
        }
    }

    fn apply(
        self,
        dst: &mut EeUnitsComplexUnitFields,
        src: &EeUnitsComplexUnitFields,
        [source, target]: [UpgradeLimits; 2],
    ) {
        match self {
            Self::ProjectileStart => dst.mProjectileStart = src.mProjectileStart,
            Self::State { same_size } => copy_state(dst, src, same_size),
            Self::Height => dst.mHeight = src.mHeight,
            Self::Angles { turrets } => copy_part_angles(dst, src, turrets),
            Self::Scaled { copy_cloakable, .. } => crate::units::unit_bulk::copy_first(
                dst,
                src,
                &EeUnitsComplexCopyIn {
                    other_max_hit_points: source.hit_points,
                    max_hit_points: target.hit_points,
                    other_power: source.power,
                    power: target.power,
                    other_flight_time: source.flight_time,
                    flight_time: target.flight_time,
                    other_reload_time: source.reload_time,
                    reload_time: target.reload_time,
                    copy_cloakable,
                },
            ),
            Self::Movement => {
                dst.mLastMapPosition = src.mLastMapPosition;
                dst.mU0DC = src.mU0DC;
                dst.mCommand = src.mCommand;
                crate::units::unit_bulk::copy_second(dst, src);
            }
            Self::WaypointsAndBuildQueue => dst.mBuildQueue.clone_from(&src.mBuildQueue),
            Self::Production => {
                crate::units::unit_bulk::copy_third(dst, src);
                dst.mHomeBase = src.mHomeBase;
            }
            Self::Container => dst.mContainer = src.mContainer,
        }
    }
}

fn copy_state(dst: &mut EeUnitsComplexUnitFields, src: &EeUnitsComplexUnitFields, same_size: bool) {
    if same_size {
        dst.mAngularVelocity = src.mAngularVelocity;
        dst.mOrientation = src.mOrientation;
    }
    dst.mInitialContactLocation = src.mInitialContactLocation;
    dst.mInitialContactHeading = src.mInitialContactHeading;
    dst.mUnitVariables.clone_from(&src.mUnitVariables);
    dst.mBehavior = src.mBehavior;
}

/// Plain writes in the gaps between calls that can re-enter the unit host.
/// Each phase gets one borrow of the record and leaves later phases untouched.
pub(crate) fn reset_collections(cx: &mut EeUnitsComplexUnitFields) {
    cx.mBuildQueue.clear();
    cx.mCitizenBuildQueue.clear();
    cx.mBoundedPathTiles.clear();
    cx.mCargo.clear();
}

pub(crate) fn reset_map_state(cx: &mut EeUnitsComplexUnitFields) {
    cx.mUnitVariables.clear();
    cx.mUnitVariables.resize(3, 0);
    cx.mLastMapPosition = Default::default();
    cx.mU0DC.x = -10000.0;
    cx.mU0DC.y = -10000.0;
}

pub(crate) fn reset_links(cx: &mut EeUnitsComplexUnitFields) {
    cx.mLauncherClass = None;
    cx.mOwner = None;
    cx.mActiveGroup = None;
    cx.mPreviousPart = None;
    cx.mNextPart = None;
    cx.mHomeBase = None;
    cx.mContainer = None;
    cx.mSound = None;
    cx.mCollisionTile.mX = -10000;
    cx.mCollisionTile.mY = -10000;
    cx.mProjectileStart = Default::default();
    cx.mActiveGoal = None;
    cx.mGoalState = None;
    cx.mConversionEffect.mValue = u32::MAX;
    cx.mHealEffect.mValue = u32::MAX;
    cx.mBlockingUnit = None;
    cx.mPatrolGroup = None;
    cx.mTurretAngles.clear();
    cx.mOrbitals.clear();
    cx.mWheels.clear();
    cx.mGatheredResource = None;
    cx.mLastResource = None;
    cx.mCommand = None;
    cx.mLastAttacker = None;
}

pub(crate) fn reset_appearance(cx: &mut EeUnitsComplexUnitFields) {
    cx.mAngularVelocity = Default::default();
    cx.mOrientation = cx.mAngularVelocity;
    cx.mColor = ee_base::math::types::GeColor { red: 1.0, green: 1.0, blue: 1.0 };
    cx.mMine = None;
}

pub(crate) fn reset_after_release(cx: &mut EeUnitsComplexUnitFields) {
    cx.mHerd = None;
    cx.mHolder = None;
    cx.mFireEffect.mValue = 0;
}

/// `kGoalUnloadTransport`
const GOAL_UNLOAD_TRANSPORT: u8 = 8;
const BEHAVIOR_HARASS: BehaviorId = BehaviorId::new(3);
const BEHAVIOR_CAUTIOUS: BehaviorId = BehaviorId::new(4);
const BEHAVIOR_DEFAULT: BehaviorId = BehaviorId::new(5);
/// `kActionIdle`, `kActionWaitForOpenPosition`, `kActionGatherResource`, `kActionMoveToWaitingArea`,
/// `kActionPrepareToMove`
const ACTION_IDLE: i64 = 5000;
const ACTION_WAIT_FOR_OPEN_POSITION: i64 = 4026;
const ACTION_GATHER_RESOURCE: i64 = 4004;
const ACTION_MOVE_TO_WAITING_AREA: i64 = 4023;
#[cfg(test)]
const ACTION_PREPARE_TO_MOVE: i64 = 8000;
/// `kUnitFamilyAnimal`
const FAMILY_ANIMAL: i64 = 0x11;
/// `kUnitCategoryLandCitizen`, `kUnitCategoryNavalCitizen`
const CATEGORY_LAND_CITIZEN: i64 = 6;
const CATEGORY_NAVAL_CITIZEN: i64 = 0x16;
/// a full turn (the reset's heading)
const TWO_PI: f32 = 6.283_185_5;

struct S<'h, H: CuHost + ?Sized> {
    h: &'h mut H,
    unit: Option<UnitHandle>,
}

#[cfg(test)]
fn bits(v: f32) -> i64 {
    i64::from(v.to_bits())
}

/// The receiving player and whether the source and destination have
/// different owners at the moment movement was copied.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PassengerTransfer {
    pub player: Option<PlayerHandle>,
    pub conversion: bool,
}

impl super::step::UnitStep<'_> {
    /// Check the live object kinds and copy the first field before the animation
    /// callbacks. A simple source still reaches the base copy via its RTS handle.
    pub(super) fn begin_copy(&mut self, source: Option<UnitHandle>) -> Option<Option<UnitHandle>> {
        use crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        let dst = self.world.units().get(self.key?)?;
        if dst.rts.mObjectKind.mValue != EE_OBJECT_COMPLEX_UNIT {
            super::eu_more::copy_from(self.world, UnitHandle::opt_u64(self.handle), UnitHandle::opt_u64(source));
            return None;
        }
        if !super::rec::unit_in(self.world, source)
            .is_some_and(|src| src.rts.mObjectKind.mValue == EE_OBJECT_COMPLEX_UNIT)
        {
            return Some(None);
        }
        if source != self.handle {
            CopyStep::ProjectileStart.apply_in(self.world, [self.handle, source]);
        }
        Some(source)
    }

    pub(super) fn copy_movement(&mut self, other: Option<UnitHandle>) -> PassengerTransfer {
        if self.handle != other && other.is_some() && self.key.is_some() {
            CopyStep::Movement.apply_in(self.world, [self.handle, other]);
        }
        let units = self.world.units();
        let dst = self.key.and_then(|id| units.get(id)).map(|u| u.rts.mPlayer);
        let src = units.get_by_handle(other).map(|u| u.rts.mPlayer);
        // A missing record is distinct from an existing unit without a player.
        PassengerTransfer {
            player: PlayerHandle::from_u64(super::rec::player_handle_in(self.world, dst.flatten())),
            conversion: dst != src,
        }
    }
}

/// A copy can replace links and reenter the simulation through media,
/// owner, effect or reference callbacks. Each local part works against
/// the source and destination resolved in the same borrowed world.
struct CopyPair<'a> {
    destination: super::step::UnitStep<'a>,
    source: Option<UnitHandle>,
}

impl CopyPair<'_> {
    fn begin_frame(&mut self) -> Option<(Option<UnitHandle>, u32)> {
        let other = self.destination.begin_copy(self.source)?;
        let frame = super::rec::unit_in(self.destination.world, other).map_or(0, |u| u.physical_model.frame);
        Some((other, frame))
    }

    fn install_frame(
        &mut self,
        frame: u32,
        generation: crate::ids::UnitId,
        placement: super::cu_small::ModelPlacement,
    ) -> i64 {
        super::cu_small::ModelChange::Frame(frame).install(&mut self.destination, generation, placement);
        // Model replacement may have changed the source animation.
        super::rec::unit_in(self.destination.world, self.source).map_or(0, |u| i64::from(u.complex.mAnimation as i32))
    }

    fn camouflage(&self) -> u64 {
        use super::cu_records::RecordQuery;
        CamouflageSet.resolve(self.destination.world, self.destination.handle)
    }

    fn read<Q: super::cu_records::RecordQuery>(&self, query: Q) -> Q::Value {
        query.resolve(self.destination.world, self.destination.handle)
    }
    fn source<Q: super::cu_records::RecordQuery>(&self, query: Q) -> Q::Value {
        query.resolve(self.destination.world, self.source)
    }
    fn transform(&mut self) {
        crate::units::uc_body::UnitEdit::CopyTransform(UnitHandle::opt_u64(self.source))
            .apply_in(self.destination.world, self.destination.handle);
    }
    fn restore_behavior(&mut self) {
        self.destination.change(Change::RestoreBehavior);
    }
    fn copy(&mut self, step: CopyStep) {
        let dst = &mut self.destination;
        if dst.key.is_some() && dst.handle != self.source && self.source.is_some() {
            step.apply_in(dst.world, [dst.handle, self.source]);
        }
    }
    fn parts(&self, unit: Option<UnitHandle>) -> usize {
        let world = &*self.destination.world;
        let model = AnimationModel::read(world, unit);
        world.shared.graphics.turret_count(model.handle)
    }
    fn upgrades(&self) -> [u64; 2] {
        [self.destination.handle, self.source].map(|handle| {
            super::player_upgrades::class_upgrade_in(self.destination.world, UnitHandle::opt_u64(handle), None)
                .unwrap_or(0)
        })
    }

    fn take_over_load(&mut self) {
        super::cu_cargo::take_over_load(&mut self.destination, self.source);
    }
    /// Check both ends each time, since clearing or cloning a goal may resize the queues.
    fn shared_queue(&self, queue: usize) -> bool {
        let dst = &self.destination;
        let units = dst.world.units();
        units.get_by_handle(self.source).is_some_and(|u| queue < u.goal_queue_count())
            && dst.key.and_then(|id| units.get(id)).is_some_and(|u| queue < u.goal_queue_count())
    }

    fn goal(&self, queue: usize, index: usize) -> Option<(Option<GoalId>, Option<super::goal_obj::GoalCall>)> {
        let world = &*self.destination.world;
        let goal = world.units().get_by_handle(self.source)?.owned_goal_queue(queue)?.goal(index)?;
        let unload = world
            .goals()
            .get(goal)
            .filter(|r| r.kind == GOAL_UNLOAD_TRANSPORT && self.read(Query::SamePlayer(self.source)) != 0)
            .map(|r| {
                super::goal_obj::GoalCall::from_record(goal, super::rust_goal::GoalAction::UnloadSetTransport, Some(r))
            });
        Some((goal, unload))
    }

    /// Copy the links once. A last release can replace the source or the
    /// destination before the final goal refresh and base-unit copy.
    fn finish_copy(
        &mut self,
        rts: Option<UnitHandle>,
        pending: Option<super::cu_cargo::PassengerReplacement>,
    ) -> Option<(super::cu_cargo::PassengerReplacement, super::cu_records::FinalRelease)> {
        let passenger = pending.or_else(|| {
            self.copy(CopyStep::Production);
            self.retain(LinkedUnit::HomeBase);
            self.copy(CopyStep::Container);
            let carrier = self.retain(LinkedUnit::Container);
            (carrier.is_some()).then(|| {
                let transfer =
                    super::cu_cargo::CargoTransfer::Replace { old: self.source, new: self.destination.handle };
                super::cu_cargo::PassengerReplacement::new(carrier, transfer)
            })
        });
        let step = &mut self.destination;
        if let Some(release) = passenger.and_then(|p| p.advance(step.world)) {
            return Some(release);
        }
        super::goals::refresh_both_in(step.world, UnitHandle::opt_u64(step.handle));
        super::eu_more::copy_from(step.world, UnitHandle::opt_u64(step.handle), UnitHandle::opt_u64(rts));
        None
    }

    /// The base is retained before copying the container, even when they
    /// point to the same unit. Never dereference a recycled arena slot.
    fn retain(&mut self, link: LinkedUnit) -> Option<UnitHandle> {
        let handle = self.read(link);
        let units = self.destination.world.units_mut();
        if let Some(id) = units.id_of_handle(handle) {
            units.add_holder(id);
        }
        handle
    }
}

/// A replacement has to release World for media, transfer and goal callbacks.
/// On resume only the identities and queue cursors survive, never unit records.
#[cfg(not(test))]
enum CopyPhase {
    Frame,
    Install { frame: u32, id: crate::ids::UnitId, model: super::cu_small::ModelPlacement },
    State,
    Angles,
    Scaled,
    Movement,
    Garrison,
    Queue(usize),
    Goal { queue: usize, index: usize },
    Links(Option<super::cu_cargo::PassengerReplacement>),
}

#[cfg(not(test))]
enum CopyCall {
    Replace { source: Option<UnitHandle>, frame: u32, model: super::host_fwd::ModelTarget },
    Animation(i64),
    Owner(Option<UnitHandle>),
    Voice,
    Camouflage(crate::app::minimap::live::UnitDot),
    Passengers(PassengerTransfer),
    Clear(usize),
    Clone { queue: usize, index: usize, goal: Option<GoalId>, unload: Option<super::goal_obj::GoalCall> },
    Research(i64),
    Release(super::cu_cargo::PassengerReplacement, super::cu_records::FinalRelease),
    Done(bool),
}

#[cfg(not(test))]
impl CopyPhase {
    fn advance(
        mut self,
        world: &mut crate::World,
        [unit, other]: [Option<UnitHandle>; 2],
        rts: Option<UnitHandle>,
    ) -> CopyCall {
        use super::{cu_records::RecordQuery, host_fwd::ModelSource, step::UnitStep};
        let mut pair = CopyPair { destination: UnitStep::for_tick(world, unit), source: other };
        loop {
            match self {
                Self::Frame => {
                    let Some((source, frame)) = pair.begin_frame() else { return CopyCall::Done(false) };
                    let Some(model) = ModelSource::Animation.resolve(pair.destination.world, unit) else {
                        return CopyCall::Done(false);
                    };
                    return CopyCall::Replace { source, frame, model };
                }
                Self::Install { frame, id, model } => return CopyCall::Animation(pair.install_frame(frame, id, model)),
                Self::State => {
                    let same_size = pair.read(Query::SameTileSize(other)) != 0;
                    if same_size {
                        pair.transform();
                    }
                    pair.copy(CopyStep::State { same_size });
                    pair.restore_behavior();
                    pair.copy(CopyStep::Height);
                    let owner = pair.source(LinkedUnit::Owner);
                    if owner.is_some() || pair.destination.world.has_outputs() {
                        return CopyCall::Owner(owner);
                    }
                    self = Self::Angles;
                }
                Self::Angles => {
                    if pair.read(Query::SameType(other)) != 0 {
                        let source = pair.parts(other);
                        let turrets = if source > 0 { source.min(pair.parts(unit)) } else { 0 };
                        pair.copy(CopyStep::Angles { turrets });
                    }
                    pair.destination.stop_sound(false);
                    return CopyCall::Voice;
                }
                Self::Scaled => {
                    let [stats, other_stats] = pair.upgrades();
                    let camouflage = pair.camouflage();
                    let copy_cloakable = camouflage != 0
                        && pair.source(Query::SetHasType(camouflage)) != 0
                        && pair.read(Query::SetHasType(camouflage)) != 0;
                    pair.copy(CopyStep::Scaled { src_upgrade: other_stats, dst_upgrade: stats, copy_cloakable });
                    if let Some(dot) = pair.destination.adjust_camouflage(super::cu_misc::CamouflageCommand::Current) {
                        return CopyCall::Camouflage(dot);
                    }
                    return CopyCall::Passengers(pair.destination.copy_movement(other));
                }
                Self::Movement => {
                    pair.destination.clear_camouflage();
                    return CopyCall::Passengers(pair.destination.copy_movement(other));
                }
                Self::Garrison => {
                    pair.take_over_load();
                    self = Self::Queue(0);
                }
                Self::Queue(queue) => {
                    if pair.shared_queue(queue) {
                        return CopyCall::Clear(queue);
                    }
                    pair.copy(CopyStep::WaypointsAndBuildQueue);
                    return CopyCall::Research(pair.source(Query::Research));
                }
                Self::Goal { queue, index } => {
                    if let Some((goal, unload)) = pair.goal(queue, index) {
                        return CopyCall::Clone { queue, index, goal, unload };
                    }
                    self = Self::Queue(queue + 1);
                }
                Self::Links(pending) => {
                    return match pair.finish_copy(rts, pending) {
                        Some((next, last)) => CopyCall::Release(next, last),
                        None => CopyCall::Done(true),
                    };
                }
            }
        }
    }
}

#[cfg(not(test))]
pub fn copy_from<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    rts: Option<UnitHandle>,
    transfer_passengers: impl FnOnce(&mut H, Option<UnitHandle>, PassengerTransfer, &mut crate::World),
    sim_world: &mut crate::World,
) -> bool {
    let mut transfer = Some(transfer_passengers);
    let mut other = rts;
    let mut phase = CopyPhase::Frame;
    loop {
        let call = phase.advance(sim_world, [unit, other], rts);
        phase = match call {
            CopyCall::Replace { source, frame, model } => {
                other = source;
                let (id, model) = model.replace();
                CopyPhase::Install { frame, id, model }
            }
            CopyCall::Animation(part) => {
                set_animation(h, unit, part, -1, false, sim_world);
                CopyPhase::State
            }
            CopyCall::Owner(owner) => {
                if owner.is_some() {
                    h.set_owner(unit, owner, sim_world);
                }
                CopyPhase::Angles
            }
            CopyCall::Voice => {
                h.copy_sound(unit, other, sim_world);
                CopyPhase::Scaled
            }
            CopyCall::Camouflage(dot) => {
                dot.apply(crate::app::minimap::live::Movement::Show, sim_world);
                CopyPhase::Movement
            }
            CopyCall::Passengers(owners) => {
                transfer.take().expect("single passenger transfer")(h, other, owners, sim_world);
                CopyPhase::Garrison
            }
            CopyCall::Clear(queue) => {
                h.goal_queue_clear(unit, queue, sim_world);
                CopyPhase::Goal { queue, index: 0 }
            }
            CopyCall::Clone { queue, index, goal, unload } => {
                if let Some(call) = unload {
                    call.invoke_in(h.world_owner(), crate::units::rust_goal::GoalArgs::Unit(unit), sim_world);
                }
                let goal = h.goal_clone(unit, goal, sim_world);
                h.append_goal_copy(unit, crate::units::goals::QueueEntry { goal, index: queue }, sim_world);
                CopyPhase::Goal { queue, index: index + 1 }
            }
            CopyCall::Research(research) => {
                h.play_effect(unit, research, sim_world);
                super::cu_world::UnitEffects::copy_source(other).run(h.world_owner(), sim_world);
                CopyPhase::Links(None)
            }
            CopyCall::Release(next, last) => {
                last.finish(h.world_owner(), sim_world);
                CopyPhase::Links(Some(next))
            }
            CopyCall::Done(result) => return result,
        };
    }
}

/// Preserve the individual statements in the test recorder.
#[cfg(test)]
struct RecordedPair<'a, H: ?Sized> {
    host: &'a mut H,
    pair: [Option<UnitHandle>; 2],
}
#[cfg(test)]
impl<H: CuHost + ?Sized> RecordedPair<'_, H> {
    fn read<Q: super::cu_records::RecordQuery>(&mut self, query: Q, sim_world: &mut crate::World) -> Q::Value {
        self.host.read_record(self.pair[0], query, sim_world)
    }
    fn source<Q: super::cu_records::RecordQuery>(&mut self, query: Q, sim_world: &mut crate::World) -> Q::Value {
        self.host.read_peer(self.pair[0], self.pair[1], query, sim_world)
    }
    fn transform(&mut self, sim_world: &mut crate::World) {
        self.host.edit_unit(
            self.pair[0],
            crate::units::uc_body::UnitEdit::CopyTransform(UnitHandle::opt_u64(self.pair[1])),
            sim_world,
        );
    }
    fn restore_behavior(&mut self, sim_world: &mut crate::World) {
        self.host.write_record(self.pair[0], Change::RestoreBehavior, sim_world);
    }
    fn copy(&mut self, step: CopyStep, sim_world: &mut crate::World) {
        self.host.copy_step(self.pair, step, sim_world);
    }
    fn take_over_load(&mut self, sim_world: &mut crate::World) {
        self.host.take_over_load(self.pair[0], self.pair[1], sim_world);
    }
    fn shared_queue(&mut self, queue: usize, sim_world: &mut crate::World) -> bool {
        let [unit, source] = self.pair;
        queue < self.host.unit_goal_queue_count(unit, source, sim_world)
            && queue < self.host.unit_goal_queue_count(unit, unit, sim_world)
    }

    fn goal(&mut self, queue: usize, index: usize, sim_world: &mut crate::World) -> Option<(Option<GoalId>, bool)> {
        let [unit, source] = self.pair;
        if index >= self.host.unit_goal_count(source, queue, sim_world) {
            return None;
        }
        let goal = self.host.unit_goal_at(source, (queue, index), sim_world);
        let unload = self.host.goal_kind_of(unit, goal, sim_world) == GOAL_UNLOAD_TRANSPORT
            && self.read(Query::SamePlayer(source), sim_world) != 0;
        Some((goal, unload))
    }

    fn retain(&mut self, link: LinkedUnit, sim_world: &mut crate::World) -> Option<UnitHandle> {
        let handle = self.read(link, sim_world);
        if handle.is_some() {
            self.host.reference_other(self.pair[0], handle, sim_world);
        }
        handle
    }

    fn parts(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) -> usize {
        self.host.unit_model_parts(self.pair[0], unit, sim_world)
    }
    fn camouflage(&mut self, sim_world: &mut crate::World) -> u64 {
        self.host.read_record(self.pair[0], CamouflageSet, sim_world)
    }
    fn upgrades(&mut self, sim_world: &mut crate::World) -> [u64; 2] {
        self.pair.map(|target| self.host.unit_upgrade(self.pair[0], target, sim_world))
    }
}
#[cfg(test)]
fn copy_records<H: CuHost + ?Sized, R>(
    host: &mut H,
    pair: [Option<UnitHandle>; 2],
    edit: impl FnOnce(&mut RecordedPair<'_, H>) -> R,
) -> R {
    edit(&mut RecordedPair { host, pair })
}

#[cfg(test)]
/// `CopyFrom(other)`: a replaced unit's state into this one (position, timers, the record's scaled copies, goals,
/// cargo, links). A base-only destination is copied in the first edit and returns false.
pub fn copy_from<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    rts: Option<UnitHandle>,
    transfer_passengers: impl FnOnce(&mut H, Option<UnitHandle>, PassengerTransfer),
    sim_world: &mut crate::World,
) -> bool {
    let other = {
        let Some(other) = h.begin_copy(unit, rts, sim_world) else { return false };
        h.copy_animation_frame(unit, other, sim_world);
        h.copy_animation(unit, other, sim_world);
        other
    };
    let s = &mut S { h, unit };
    let pair = [unit, other];
    let owner = copy_records(s.h, pair, |records| {
        let same_size = records.read(Query::SameTileSize(other), sim_world) != 0;
        if same_size {
            records.transform(sim_world);
        }
        records.copy(CopyStep::State { same_size }, sim_world);
        records.restore_behavior(sim_world);
        records.copy(CopyStep::Height, sim_world);
        records.source(LinkedUnit::Owner, sim_world)
    });
    if owner.is_some() {
        s.h.set_owner(s.unit, owner, sim_world);
    }
    copy_records(s.h, pair, |records| {
        if records.read(Query::SameType(other), sim_world) != 0 {
            let source = records.parts(other, sim_world);
            let turrets = if source > 0 { source.min(records.parts(unit, sim_world)) } else { 0 };
            records.copy(CopyStep::Angles { turrets }, sim_world);
        }
        // Stop before taking the source voice snapshot. The stop callback
        // may change either unit, including the source in a self-copy.
        if records.read(Query::Sound, sim_world) != 0 {
            records.host.stop_sound(unit, false, sim_world);
        }
    });
    s.h.copy_sound(s.unit, other, sim_world);
    // the record's copies and the fractions scaled to this unit's maxima (unit_bulk.rs copy_first)
    let movement = copy_records(s.h, pair, |records| {
        let [stats, other_stats] = records.upgrades(sim_world);
        let camouflage = records.camouflage(sim_world);
        let copy_cloakable = camouflage != 0
            && records.source(Query::SetHasType(camouflage), sim_world) != 0
            && records.read(Query::SetHasType(camouflage), sim_world) != 0;
        records.copy(CopyStep::Scaled { src_upgrade: other_stats, dst_upgrade: stats, copy_cloakable }, sim_world);
        {
            records.host.update_camouflage_command(unit, sim_world);
            records.copy(CopyStep::Movement, sim_world);
            PassengerTransfer::default()
        }
    });
    let owners = movement;
    transfer_passengers(s.h, other, owners);
    let mut i = 0;
    while copy_records(s.h, pair, |records| {
        // Passenger transfers may alter both units. Move any excess garrison
        // once after those callbacks, even when neither unit has queues.
        if i == 0 {
            records.take_over_load(sim_world);
        }
        records.shared_queue(i, sim_world)
    }) {
        s.h.goal_queue_clear(s.unit, i, sim_world);
        let mut j = 0;
        while let Some((mut goal, unload)) = copy_records(s.h, pair, |records| records.goal(i, j, sim_world)) {
            if unload {
                s.h.set_unload_transport(s.unit, goal, sim_world);
            }
            goal = s.h.goal_clone(s.unit, goal, sim_world);
            s.h.append_goal_copy(s.unit, crate::units::goals::QueueEntry { goal, index: i }, sim_world);
            j += 1;
        }
        i += 1;
    }
    let research = copy_records(s.h, pair, |records| {
        records.copy(CopyStep::WaypointsAndBuildQueue, sim_world);
        records.source(Query::Research, sim_world)
    });
    s.h.play_effect(s.unit, research, sim_world);
    // the original assigns each of the other unit's containers to itself, which clears them
    {
        s.h.clear_effects(other, crate::tech::area_effect::UnitEffectList::Generated, sim_world);
        s.h.clear_effects(other, crate::tech::area_effect::UnitEffectList::Affecting, sim_world);
    }
    {
        let container = copy_records(s.h, pair, |records| {
            records.copy(CopyStep::Production, sim_world);
            records.retain(LinkedUnit::HomeBase, sim_world);
            records.copy(CopyStep::Container, sim_world);
            records.retain(LinkedUnit::Container, sim_world)
        });
        if container.is_some() {
            s.h.replace_cargo_with_this(s.unit, (container, other), sim_world);
        }
        s.h.refresh_goals(s.unit, sim_world);
        s.h.unit_copy_from(s.unit, rts, sim_world);
    }
    true
}

/// Human replacements drop harass and cautious. A missing table row
/// counts as no behaviour, even when a saved identifier is still present.
pub(super) fn inherited_behavior(
    current: Option<BehaviorId>,
    human: bool,
    class: Option<BehaviorId>,
    available: impl Fn(&BehaviorId) -> bool,
) -> Option<BehaviorId> {
    current
        .filter(|id| !human || !matches!(*id, BEHAVIOR_HARASS | BEHAVIOR_CAUTIOUS))
        .filter(&available)
        .or_else(|| class.filter(&available))
        .or_else(|| Some(BEHAVIOR_DEFAULT).filter(available))
}

/// Reset falls back to the table default only for a classless unit.
pub(super) fn reset_behavior(
    has_class: bool,
    class: Option<BehaviorId>,
    available: impl Fn(&BehaviorId) -> bool,
) -> Option<BehaviorId> {
    (if has_class { class } else { Some(BEHAVIOR_DEFAULT) }).filter(available)
}

/// Snapshot the previous model after resetting the record or freeing its parts.
/// Model release runs outside both unit borrows and may retire the unit.
#[cfg_attr(test, derive(Debug, PartialEq))]
pub(super) struct PendingModelRelease {
    #[cfg(not(test))]
    models: crate::geom::model_library::ModelReader,
    pub(super) key: crate::ids::UnitId,
    previous: Option<crate::geom::model_handle::ModelHandle>,
}

impl PendingModelRelease {
    pub(super) fn free_parts(step: super::step::UnitStep<'_>) -> Self {
        let key = step.key.expect("live unit");
        let unit = step.world.units_mut().get_mut(key).expect("live unit");
        LifeUpdate::FreeParts.apply(&mut unit.complex);
        Self {
            key,
            previous: unit.physical_model.model,
            #[cfg(not(test))]
            models: step.world.shared.models.clone(),
        }
    }

    pub(super) fn finish_free_node(
        self,
        step: &mut super::step::UnitStep<'_>,
        cleared: super::cu_small::ModelPlacement,
        last: bool,
    ) -> Result<bool, crate::ids::UnitId> {
        if step.key != Some(self.key) {
            return Ok(false);
        }
        cleared.install(step.world.units_mut().get_mut(self.key).expect("live unit"));
        super::eu_more::release_node(step.world, UnitHandle::opt_u64(step.handle), None)?;
        if last {
            step.world.units_mut().set_holders(self.key, 0);
        }
        Ok(true)
    }

    #[cfg(not(test))]
    pub(super) fn clear_model(&self) -> super::cu_small::ModelPlacement {
        super::cu_small::ModelPlacement::replace(&self.models, self.previous, None)
    }

    fn begin(mut step: super::step::UnitStep<'_>, input: EeUnitsComplexResetIn, has_class: bool) -> Option<Self> {
        let key = step.key?;
        let unit = step.world.units_mut().get_mut(key)?;
        LifeUpdate::ResetRecord(input).apply(&mut unit.complex);
        step.change(Change::ResetLinks { has_class });
        Some(Self {
            key,
            previous: step.world.units().get(key)?.physical_model.model,
            #[cfg(not(test))]
            models: step.world.shared.models.clone(),
        })
    }

    fn finish(
        &self,
        world: &mut crate::World,
        cleared: super::cu_small::ModelPlacement,
        queues: usize,
    ) -> QueueCleanup {
        let Some(unit) = world.units_mut().get_mut(self.key) else { return QueueCleanup::Done };
        cleared.install(unit);
        let model = &mut unit.physical_model;
        model.scale = 1.;
        model.location.m = ee_base::math::types::GeTransformation::default().m;
        model.frame = 0;
        LifeUpdate::ResetAppearance { queues }.apply_to_unit(unit)
    }
}

use crate::tech::{area_effect::UnitEffectList, area_records::AreaLinks};

/// Resume only after a destructor, recorded random draw, or model release.
/// The heading decision precedes the draw. Class and upgrade contents must
/// be read afterwards because a recording callback may replace them.
enum ResetStage {
    Complete,
    Start { identity: Option<(Option<UnitClassHandle>, Option<PlayerHandle>)> },
    Effects { released: Option<UnitEffectList> },
    Record { has_class: bool, has_stats: bool, heading: f32 },
    Appearance(PendingModelRelease, super::cu_small::ModelPlacement),
    Tail { key: crate::ids::UnitId, count: usize },
}

enum ResetBoundary {
    Cleanup(crate::ids::UnitId, QueueCleanup),
    Release(UnitEffectList, AreaLinks),
    Draw { has_class: bool, has_stats: bool, wait: crate::world::game_hooks::PendingDraw },
    Model(PendingModelRelease),
}

impl ResetStage {
    fn advance(mut self, step: super::step::UnitStep<'_>, queues: usize, random: bool) -> Option<ResetBoundary> {
        use super::cu_records::RecordQuery;
        use UnitEffectList::{Affecting, Generated};
        let unit = step.handle;
        loop {
            self = match self {
                Self::Complete => return None,
                Self::Start { identity } => {
                    if let Some((class, player)) = identity {
                        super::eu_more::init_complex(
                            step.world,
                            UnitHandle::opt_u64(unit),
                            class,
                            PlayerHandle::opt_u64(player),
                        );
                    }
                    let id = step.key?;
                    let cleanup = LifeUpdate::ResetCollections.apply_to_unit(step.world.units_mut().get_mut(id)?);
                    if matches!(&cleanup, QueueCleanup::Removed(detached) if !detached.is_empty()) {
                        return Some(ResetBoundary::Cleanup(id, cleanup));
                    }
                    Self::Effects { released: None }
                }
                Self::Effects { released } => {
                    // Only erase the list after all of its destructors have
                    // seen it. Read the next list from the live unit.
                    if let Some(list) = released {
                        super::uc_body::UnitEdit::ClearReleasedEffects(list).apply_in(step.world, unit);
                    }
                    let start = match released {
                        None => 0,
                        Some(Generated) => 1,
                        Some(Affecting) => 2,
                    };
                    for &list in &[Generated, Affecting][start..] {
                        if let Some(links) = AreaLinks::clear_unit(step.world, UnitHandle::opt_u64(unit), list) {
                            return Some(ResetBoundary::Release(list, links));
                        }
                    }
                    LifeUpdate::ResetMapState.apply(&mut step.world.units_mut().get_mut(step.key?)?.complex);
                    let (has_class, has_stats) = ResetHeading.resolve(step.world, unit);
                    let heading = if random {
                        match step.world.try_gameplay_draw() {
                            Ok(draw) => draw * TWO_PI,
                            Err(wait) => return Some(ResetBoundary::Draw { has_class, has_stats, wait }),
                        }
                    } else {
                        TWO_PI
                    };
                    Self::Record { has_class, has_stats, heading }
                }
                Self::Record { has_class, has_stats, heading } => {
                    let mut input = EeUnitsComplexResetIn { heading, ..Default::default() };
                    if has_class {
                        let (record, class) = super::rec::unit_and_class_in(step.world, unit)?;
                        if has_stats {
                            if let Some(stats) =
                                step.world.upgrade(crate::ids::StatsHandle::opt_u64(record.unit.mStats))
                            {
                                input.reload_time = stats.fields.mReloadTime;
                                input.power_regeneration = stats.fields.mPowerRegeneration;
                            }
                        }
                        input.garrison_count = class.map_or(0, |c| c.fields.mInitialGarrisonCount);
                        input.cloakable = class.is_some_and(|c| c.fields.mIsCloakable);
                        input.paid_for =
                            !class.is_some_and(|c| super::cls_dispatch::is_land_building(c.fields.mCategory as usize));
                    }
                    return PendingModelRelease::begin(step, input, has_class).map(ResetBoundary::Model);
                }
                Self::Appearance(reset, cleared) => {
                    let next = reset.finish(step.world, cleared, queues);
                    return Some(ResetBoundary::Cleanup(reset.key, next.after_reset(step.world, reset.key)));
                }
                Self::Tail { key, count } => {
                    let u = step.world.units_mut().get_mut(key)?;
                    let next = if count == 0 { QueueCleanup::Done } else { QueueCleanup::pop(u, count) };
                    return Some(ResetBoundary::Cleanup(key, next.after_reset(step.world, key)));
                }
            };
        }
    }
}

/// Construction and clearing each have one final base edit. Pool creation
/// also resets the freshly constructed unit a second time before returning it.
pub(super) enum UnitReset {
    Construct,
    Create,
    Reuse,
    Clear,
    Init(usize),
}

impl UnitReset {
    fn advance(
        &mut self,
        world: &mut crate::World,
        unit: Option<UnitHandle>,
        stage: ResetStage,
    ) -> Option<ResetBoundary> {
        use super::step::UnitStep;
        // Resolve the virtual Clear once, immediately before its first
        // edit. A destructor may change the kind during a later callback.
        if matches!(self, Self::Clear) && matches!(stage, ResetStage::Start { .. }) {
            let record = super::rec::unit_mut_in(world, unit).expect("live unit");
            if record.rts.mObjectKind.mValue != super::kinds::EE_OBJECT_COMPLEX_UNIT {
                super::eu_more::clear(record);
                return None;
            }
        }
        let (queues, random) = match self {
            Self::Init(queues) => (*queues, true),
            _ => (1, false),
        };
        match stage.advance(UnitStep::for_tick(world, unit), queues, random) {
            None | Some(ResetBoundary::Cleanup(_, QueueCleanup::Done)) => {}
            pending => return pending,
        }
        match self {
            Self::Construct | Self::Create => {
                let key = world.units().id_of_handle(unit)?;
                world.units_mut().set_holders(key, 0);
                if matches!(self, Self::Create) {
                    *self = Self::Reuse;
                    super::eu_more::reset_base(world.units_mut().get_mut(key)?);
                    return self.advance(world, unit, ResetStage::Start { identity: None });
                }
            }
            Self::Clear => super::eu_more::clear(super::rec::unit_mut_in(world, unit).expect("live unit")),
            Self::Init(_) | Self::Reuse => {}
        }
        None
    }

    #[cfg(not(test))]
    pub(super) fn allocate(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        sim_world: &mut crate::World,
    ) -> Option<UnitHandle> {
        self.run(owner, None, None, sim_world)
    }

    #[cfg(not(test))]
    pub(super) fn clear(
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) {
        Self::Clear.run(owner, Some(unit), None, sim_world);
    }

    #[cfg(not(test))]
    fn run(
        mut self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        mut handle: Option<Option<UnitHandle>>,
        identity: Option<(Option<UnitClassHandle>, Option<PlayerHandle>)>,
        sim_world: &mut crate::World,
    ) -> Option<UnitHandle> {
        use super::{eu_more::UnitRecords, goals::ScopedGoals};
        let mut stage = ResetStage::Start { identity };
        let mut records = super::eu_more::Game::for_owner(owner);
        loop {
            let (unit, pending) = records.records(
                |world| {
                    let unit =
                        *handle.get_or_insert_with(|| UnitHandle::from_u64(super::eu_more::publish_complex(world)));
                    (unit, self.advance(world, unit, stage))
                },
                sim_world,
            );
            let Some(boundary) = pending else { return unit };
            stage = match boundary {
                ResetBoundary::Cleanup(key, cleanup) => match cleanup {
                    QueueCleanup::Done => return unit,
                    QueueCleanup::Removed(queues) => {
                        for mut queue in queues {
                            queue.clear_owned(&mut ScopedGoals(owner), sim_world);
                        }
                        ResetStage::Effects { released: None }
                    }
                    QueueCleanup::Excess(mut queue, count) => {
                        queue.clear_owned(&mut ScopedGoals(owner), sim_world);
                        ResetStage::Tail { key, count }
                    }
                    QueueCleanup::Held(held) => {
                        held.finish_reset(owner, sim_world);
                        if matches!(self, Self::Init(_) | Self::Reuse) {
                            return unit;
                        }
                        ResetStage::Complete
                    }
                },
                ResetBoundary::Release(list, links) => {
                    links.release(owner, sim_world);
                    ResetStage::Effects { released: Some(list) }
                }
                ResetBoundary::Draw { has_class, has_stats, wait } => {
                    let draw = wait.finish(owner, sim_world)?;
                    ResetStage::Record { has_class, has_stats, heading: draw * TWO_PI }
                }
                ResetBoundary::Model(reset) => {
                    let cleared = reset.clear_model();
                    ResetStage::Appearance(reset, cleared)
                }
            };
        }
    }
}

#[derive(Clone, Copy)]
struct ResetHeading;

impl super::cu_records::RecordQuery for ResetHeading {
    type Value = (bool, bool);

    fn resolve(self, world: &crate::World, unit: Option<UnitHandle>) -> Self::Value {
        let record = super::rec::unit_in(world, unit);
        let has_class = record.is_some_and(|u| u.unit.mUnitClass.is_some());
        let has_stats = has_class && super::rec::player_handle_in(world, record.and_then(|u| u.rts.mPlayer)) != 0;
        (has_class, has_stats)
    }

    #[cfg(test)]
    fn recorded(
        self,
        peer: Option<u64>,
        mut read: impl FnMut(super::cu_records::Trace, u64, i64) -> i64,
    ) -> Self::Value {
        use super::cu_records::Trace;
        let has_class = Query::HasClass.recorded(peer, &mut read) != 0;
        let has_stats = has_class && read(Trace::HasPlayer, 0, 0) != 0;
        (has_class, has_stats)
    }
}

/// `ResetEEComplexUnit(goal_queues, random_heading)`: every mobile-unit field to its default (the record's through
/// unit_bulk.rs, the heading drawn when asked), `goal_queues` empty goal queues.
#[cfg(test)]
pub fn reset<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    goal_queues: i64,
    random_heading: bool,
    sim_world: &mut crate::World,
) {
    let s = &mut S { h, unit };
    s.h.update_life(unit, LifeUpdate::ResetCollections);
    s.h.clear_effects(unit, crate::tech::area_effect::UnitEffectList::Generated, sim_world);
    s.h.clear_effects(unit, crate::tech::area_effect::UnitEffectList::Affecting, sim_world);
    s.h.update_life(unit, LifeUpdate::ResetMapState);
    // the record's members, from the class and stats as the original read them (the heading's draw first)
    let (has_class, has_stats) = s.h.read_record(unit, ResetHeading, sim_world);
    let heading = if random_heading {
        f32::from_bits(s.h.record(super::cu_records::Trace::Random, unit, 0, 0, 0, &mut [0.; 4], sim_world) as u32)
            * TWO_PI
    } else {
        TWO_PI
    };
    let mut input = if has_class { s.h.reset_defaults(unit, has_stats) } else { EeUnitsComplexResetIn::default() };
    input.heading = heading;
    input.paid_for = has_class && !s.h.is_land_building(s.unit, sim_world);
    {
        s.h.update_life(unit, LifeUpdate::ResetRecord(input));
        s.h.write_record(unit, Change::ResetLinks { has_class }, sim_world);
        s.h.clear_model(s.unit, sim_world);
        s.h.edit_unit(unit, crate::units::uc_body::UnitEdit::ModelScale(1.0), sim_world);
        s.h.edit_unit(
            unit,
            crate::units::uc_body::UnitEdit::Transform(ee_base::math::types::GeTransformation::default().m),
            sim_world,
        );
        s.h.edit_unit(unit, crate::units::uc_body::UnitEdit::ModelFrame(0), sim_world);
        s.h.update_life(unit, LifeUpdate::ResetAppearance { queues: goal_queues as usize });
        crate::units::cu_world::release_held_units(s.h, unit, sim_world);
        s.h.update_life(unit, LifeUpdate::ResetAfterRelease);
    }
}

/// `Init(class, placement, player, goal_queues)`: a new unit from its class (collision, hiding, tile, scale, area
/// effects); `placement` the caller's transformation.
pub fn init<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    class: Option<UnitClassHandle>,
    placement: [[f32; 4]; 4],
    player: Option<PlayerHandle>,
    goal_queues: i64,
    sim_world: &mut crate::World,
) {
    #[cfg(test)]
    {
        h.unit_init(unit, (class, PlayerHandle::opt_u64(player) as i64), sim_world);
        reset(h, unit, goal_queues, true, sim_world);
    }
    #[cfg(not(test))]
    UnitReset::Init(goal_queues as usize).run(h.world_owner(), Some(unit), Some((class, player)), sim_world);
    #[cfg(not(test))]
    super::cu_world::UnitEffects::place(unit, InitialPlacement { class, placement, player })
        .run(h.world_owner(), sim_world);
    #[cfg(test)]
    {
        let s = &mut S { h, unit };
        let mut t = placement;
        let (x, y) = (t[0][3], t[1][3]);
        s.h.initialize_collision(unit, class, sim_world);
        let tx = s.h.floor_coordinate(s.unit, x, sim_world);
        let ty = s.h.floor_coordinate(s.unit, y, sim_world);
        s.h.move_to_tile(s.unit, (tx, ty), sim_world);
        s.h.update_water_state_off(s.unit, sim_world);
        if s.h.read_record(s.unit, Query::Class(ClassField::TileSize), sim_world) > 1 {
            let offset = s.h.read_record(s.unit, Query::SelectedClass(class, ClassField::TileSize), sim_world) as f32
                * 0.5
                - 0.5;
            t[0][3] += offset;
            t[1][3] += offset;
        }
        s.h.pm_set_location(unit, &t, sim_world);
        s.h.write_record(unit, Change::InitializeClass(class), sim_world);
        for i in 0..4 {
            if let Some(template) = s.h.upgrade_area_template(unit, player, i, sim_world) {
                s.h.install_area_effect(unit, template, sim_world);
            }
        }
    }
}

/// The initial placement has no callbacks until the first template's media.
/// Later slots must see the then-current class and player upgrade.
pub(super) struct InitialPlacement {
    class: Option<UnitClassHandle>,
    placement: [[f32; 4]; 4],
    player: Option<PlayerHandle>,
}

impl InitialPlacement {
    pub(super) fn next(
        &self,
        mut step: super::step::UnitStep<'_>,
        slots: &mut std::ops::Range<usize>,
    ) -> Option<AreaTemplate> {
        if slots.start == 0 {
            initialize_collision(&mut step, self.class);
            let mut matrix = self.placement;
            let tile =
                (i64::from(ee_base::math::um::floor(matrix[0][3])), i64::from(ee_base::math::um::floor(matrix[1][3])));
            super::eu_body::begin_move(step.world, step.handle, tile, false);
            step.update_water_state(false);
            if Query::Class(ClassField::TileSize).get(step.world, step.handle) > 1 {
                let offset = Query::SelectedClass(self.class, ClassField::TileSize).get(step.world, step.handle) as f32
                    * 0.5
                    - 0.5;
                matrix[0][3] += offset;
                matrix[1][3] += offset;
            }
            super::uc_body::UnitEdit::Transform(matrix).apply_in(step.world, step.handle);
            step.change(Change::InitializeClass(self.class));
        }
        let (_, class) = super::rec::unit_and_class_in(step.world, step.handle)?;
        let ty = class?.fields.mUnitType as i32 as usize;
        let upgrade = *step.world.player_by_handle(self.player)?.objects.upgrades.get(ty)?;
        slots.find_map(|slot| AreaTemplate::read(step.world, upgrade, slot))
    }
}

/// Derived during class initialization and absent from the save stream.
/// Keep the live placement timing separate from the later citizen flag.
#[derive(Clone, Copy)]
pub(super) struct CollisionFlags {
    collidable: bool,
    hideable: bool,
}

impl CollisionFlags {
    pub(super) fn read(k: &crate::world::unit_class_fields::EeUnitsUnitClassFields) -> Self {
        use crate::unit_ids::{EEUnitFamily, EEUnitMovementFlag, EEUnitTypeID};

        let air = k.mDomains & EEUnitMovementFlag::kMovementAir as u8 != 0;
        let collidable = k.mIsCollidable
            && (!air || crate::units::cls_dispatch::flies_over(k.mCategory as usize, k.mDomains))
            && !k.mIsProjectile
            && k.mUnitType != EEUnitTypeID::kUnitTypeWaypoint as u32;
        let hideable = (!air && !k.mIsObstacle && !k.mIsProjectile && k.mMaxVelocity > 0.0)
            || k.mFamily == EEUnitFamily::kUnitFamilyAABuilding as u32;
        Self { collidable, hideable }
    }

    pub(super) fn apply(self, unit: &mut EeUnitsComplexUnitFields) {
        unit.mIsCollidable = i32::from(self.collidable);
        unit.mCanBeHidden = self.hideable;
    }
}

pub(super) fn citizen_category(category: u32) -> bool {
    matches!(i64::from(category), CATEGORY_LAND_CITIZEN | CATEGORY_NAVAL_CITIZEN)
}

fn initialize_collision(step: &mut super::step::UnitStep<'_>, class: Option<UnitClassHandle>) {
    let Some(id) = step.key else { return };
    let class = if class.is_none() {
        step.world.units().get(id).and_then(|u| step.world.class(u.unit.mUnitClass?))
    } else {
        step.world.unit_classes().by_handle(class)
    };
    let Some(k) = class.map(|c| &c.fields) else { return };
    let flags = CollisionFlags::read(k);
    if let Some(unit) = step.world.units_mut().get_mut(id) {
        flags.apply(&mut unit.complex);
    }
}

/// `FreeNode()`: the turret angles, orbitals, wheels and model freed, then the base unit's data.
#[cfg(test)]
pub fn free_node<H: CuHost + ?Sized>(h: &mut H, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
    h.update_life(unit, LifeUpdate::FreeParts);
    h.clear_model(unit, sim_world);
    h.unit_free_node(unit, sim_world);
}

/// Copied while the event walk still holds the matching class and upgrade.
/// Each later swap starts from the next live unit's own animation.
#[cfg_attr(test, derive(Debug, PartialEq))]
pub struct AnimationProgress {
    pub(crate) unit: Option<UnitHandle>,
    pub(crate) state: u32,
    pub(crate) frame: u32,
    #[cfg(not(test))]
    pub(crate) graphics: std::sync::Arc<crate::geom::graphic_store::GraphicLibrary>,
    #[cfg(not(test))]
    target: Option<super::host_fwd::ModelTarget>,
}

impl AnimationProgress {
    pub(crate) fn read(world: &crate::World, unit: Option<UnitHandle>, class: Option<UnitClassHandle>) -> Option<Self> {
        let record = world.units().get_by_handle(unit);
        let current = record.and_then(|u| world.class(u.unit.mUnitClass?)).map(|c| c.as_handle());
        (current == class).then(|| Self {
            unit,
            state: record.map_or(0, |u| u.complex.mAnimation),
            frame: record.map_or(0, |u| u.physical_model.frame),
            #[cfg(not(test))]
            graphics: world.shared.graphics.clone(),
            #[cfg(not(test))]
            target: {
                use super::cu_records::RecordQuery;
                super::host_fwd::ModelSource::Animation.resolve(world, unit)
            },
        })
    }

    fn model(&self, handle: u64) -> AnimationModel {
        AnimationModel {
            handle,
            #[cfg(not(test))]
            graphics: self.graphics.clone(),
        }
    }
}

#[cfg(not(test))]
pub(crate) struct GraphicSwap {
    replacement: Option<((crate::ids::UnitId, super::cu_small::ModelPlacement), u32)>,
    frame: i32,
    changes: [LifeUpdate; 3],
}

#[cfg(not(test))]
impl GraphicSwap {
    pub(crate) fn install(self, world: &mut crate::World, unit: Option<UnitHandle>) {
        let mut step = super::step::UnitStep::for_tick(world, unit);
        if let Some(((id, placement), current)) = self.replacement {
            super::cu_small::ModelChange::Frame(current).install(&mut step, id, placement);
        }
        if let Some(u) = step.key.and_then(|id| step.world.units_mut().get_mut(id)) {
            u.complex.mNextFrame = self.frame;
            for change in self.changes {
                change.apply(&mut u.complex);
            }
        }
    }
}

#[cfg(test)]
type GraphicSwap = ();

/// `SwapGraphic(old, new)`: the unit on another graphic, keeping its animation progress and turret, orbital and
/// wheel angles.
#[allow(clippy::manual_clamp)] // the original's tests, in its order
pub(crate) fn swap_graphic<H: CuHost + ?Sized>(
    h: &mut H,
    progress: AnimationProgress,
    old: Option<UnitHandle>,
    new: Option<UnitHandle>,
    sim_world: &mut crate::World,
) -> GraphicSwap {
    let unit = progress.unit;
    let s = &mut S { h, unit };
    let (state, frame) = (i64::from(progress.state), progress.frame);
    let (old, new) = (progress.model(UnitHandle::opt_u64(old)), progress.model(UnitHandle::opt_u64(new)));
    let old_start = s.h.graphic_start_frame(&old, state, sim_world);
    // (float)(unsigned long)(frame - start) / (float)count
    let mut fraction = frame.wrapping_sub(old_start) as f32 / s.h.graphic_frame_count(&old, state, sim_world) as f32;
    if fraction < 0.0 {
        fraction = 0.0;
    } else if fraction > 1.0 {
        fraction = 1.0;
    }
    let count = s.h.graphic_frame_count(&new, state, sim_world) as f32;
    let start = s.h.graphic_start_frame(&new, state, sim_world);
    let mut frame = (s.h.float_to_long(s.unit, count * fraction, sim_world) as u32).wrapping_add(start);
    let last = s.h.graphic_last_frame(&new, state, sim_world);
    if frame > last {
        frame = last;
    }
    #[cfg(test)]
    s.h.set_animation_frame(s.unit, i64::from(frame), sim_world);
    // The roster walk sampled the live model and frame together. Media
    // cleanup must finish before we re-read the replacement graphic.
    #[cfg(not(test))]
    let replacement = progress.target.map(|target| (target.replace(), frame));
    frame = frame.wrapping_add(1);
    if frame > s.h.graphic_last_frame(&new, state, sim_world) {
        frame = s.h.graphic_start_frame(&new, state, sim_world);
    }
    #[cfg(test)]
    s.h.edit_unit(s.unit, crate::units::uc_body::UnitEdit::NextFrame(frame as i32), sim_world);
    // Read the complete replacement before borrowing the unit to apply its old angles.
    let GraphicComponents { turrets: count, orbitals, wheels } = s.h.graphic_components(&new);
    let old_count = if count == 0 { 0 } else { s.h.graphic_num_parts(s.unit, &old, sim_world) };
    let changes =
        [LifeUpdate::Turrets { count, old_count }, LifeUpdate::Orbitals(orbitals), LifeUpdate::Wheels(wheels)];
    #[cfg(test)]
    for change in changes {
        s.h.update_life(unit, change);
    }
    #[cfg(not(test))]
    GraphicSwap { replacement, frame: frame as i32, changes }
}

/// `ClearGoals(index)`: the queue's goals abandoned from the front until one that suits the unit starts.
#[cfg(not(test))]
pub fn clear_goals<H: CuHost + ?Sized>(h: &mut H, unit: Option<UnitHandle>, index: i64, sim_world: &mut crate::World) {
    clear_actor_goals(h, super::step::StepUnit::Handle(unit), index as u32 as usize, sim_world);
}

#[cfg(not(test))]
pub(crate) fn clear_actor_goals<H: CuHost + ?Sized>(
    h: &mut H,
    source: super::step::StepUnit,
    index: usize,
    sim_world: &mut crate::World,
) {
    super::cu_misc::cancel_goals(h.world_owner(), source, index, false, sim_world);
}

#[cfg(test)]
pub fn clear_goals<H: CuHost + ?Sized>(h: &mut H, unit: Option<UnitHandle>, index: i64, sim_world: &mut crate::World) {
    let s = &mut S { h, unit };
    s.h.clear_gathered_resource(s.unit, sim_world);
    // `mGoalQueues.size() <= (unsigned long)inIndex`
    let index = index as u32 as usize;
    if s.h.goal_queue_count(s.unit, sim_world) <= index {
        return;
    }
    loop {
        if s.h.queue_goal_count(s.unit, index, sim_world) == 0 {
            break;
        }
        s.h.queue_abandon_front(s.unit, index, sim_world);
        s.h.queue_pop_front_goal(s.unit, index, sim_world);
        if index == 0 {
            s.h.write_record(s.unit, Change::Field(Field::ClearActiveGoal), sim_world);
        }
        s.h.refresh_goals(s.unit, sim_world);
        if s.h.queue_goal_count(s.unit, index, sim_world) == 0 {
            continue;
        }
        let goal = s.h.queue_front_goal(s.unit, index, sim_world);
        if s.h.goal_suits(s.unit, goal, sim_world) {
            s.h.goal_start(s.unit, goal, sim_world);
            break;
        }
    }
    s.h.refresh_goals(s.unit, sim_world);
}

enum Aside<G> {
    Gather(G),
    Move { size: i64, gathering: bool },
}

/// Resolve the worker's eligibility and the current goal in the same generation.
/// The gather callback and the shuffle both run after this read ends.
trait AsideRecords {
    type Gather;
    fn query<Q: super::cu_records::RecordQuery>(&mut self, query: Q, sim_world: &crate::World) -> Q::Value;
    fn gather(&mut self, _world: &crate::World) -> Option<Self::Gather>;

    fn plan(
        &mut self,
        player: Option<PlayerHandle>,
        class: Option<UnitClassHandle>,
        force: bool,
        sim_world: &crate::World,
    ) -> Option<Aside<Self::Gather>> {
        let command = i64::from(self.query(CurrentCommand::ForMovement, sim_world));
        let unarmed = self.query(Query::Class(ClassField::Family), sim_world) == FAMILY_ANIMAL
            && self.query(FloatField::Attack, sim_world) == 0.0;
        if !(matches!(command, ACTION_IDLE | ACTION_WAIT_FOR_OPEN_POSITION | ACTION_GATHER_RESOURCE)
            && self.query(FloatField::MaxVelocity, sim_world) > 0.0
            && player.is_some()
            && (self.query(Query::Friend(player), sim_world) != 0 || unarmed || force))
        {
            return None;
        }
        if command == ACTION_WAIT_FOR_OPEN_POSITION {
            return self.gather(sim_world).map(Aside::Gather);
        }
        Some(Aside::Move {
            size: self.query(Query::SelectedClass(class, ClassField::TileSize), sim_world),
            gathering: command == ACTION_GATHER_RESOURCE,
        })
    }
}

impl AsideRecords for super::unit_queries::Target<'_> {
    type Gather = super::goal_obj::GoalCall;
    fn query<Q: super::cu_records::RecordQuery>(&mut self, query: Q, _sim_world: &crate::World) -> Q::Value {
        query.resolve(self.world, self.handle)
    }
    fn gather(&mut self, _world: &crate::World) -> Option<Self::Gather> {
        let goal = self.current_goal();
        goal.is_kind(crate::unit_ids::EEUnitGoalKind::kGoalGather).then(|| {
            super::goal_obj::GoalCall::from_record(goal.id, super::rust_goal::GoalAction::GatherFindSpot, goal.record)
        })
    }
}

#[cfg(test)]
impl<H: CuHost + ?Sized> AsideRecords for S<'_, H> {
    type Gather = GoalId;
    fn query<Q: super::cu_records::RecordQuery>(&mut self, query: Q, sim_world: &crate::World) -> Q::Value {
        self.h.read_record(self.unit, query, sim_world)
    }
    fn gather(&mut self, sim_world: &crate::World) -> Option<Self::Gather> {
        self.h.gather_goal(self.unit, sim_world)
    }
}

#[cfg(not(test))]
struct AsideTiles<'a> {
    unit: Option<UnitHandle>,
    tiles: &'a [[i32; 2]],
}

#[cfg(not(test))]
impl super::goal_obj::GoalMutation for AsideTiles<'_> {
    type Pending = Option<GoalId>;

    fn prepare_in(self, world: &mut crate::World) -> Option<GoalId> {
        use super::uu::PlacementReader;
        let mut reader = super::uu_cases::View(world);
        let map = reader.map_handle();
        let &[x, y] = self.tiles.iter().rev().find(|&&at| {
            let tile = reader.tile_handle(map, at);
            super::uu_ffi::stand_check(&mut reader, at, UnitHandle::opt_u64(self.unit), tile, world)
        })?;
        super::goal_obj::GoalSeed::Location(super::location::EeUnitsLocationGoal {
            location: [x as f32 + 0.5, y as f32 + 0.5, 0.],
            forced_move: true,
            group_movement: false,
            ..Default::default()
        })
        .insert_in(world, false)
    }
}

/// `StepAside(player, class, x, y, force)`: an idle or gathering unit sent to a random free tile around a
/// footprint being placed (a waiting gatherer looks for another spot); true if it was sent away.
#[allow(clippy::too_many_arguments)]
pub fn step_aside<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    player: Option<PlayerHandle>,
    class: Option<UnitClassHandle>,
    x: i64,
    y: i64,
    force: bool,
    sim_world: &mut crate::World,
) -> bool {
    #[cfg(not(test))]
    let (plan, shuffle) = super::unit_queries::UnitQueries { unit, class: None }.inspect_target_for(
        h.world_owner(),
        |mut target| {
            let plan = target.plan(player, class, force, sim_world);
            let shuffle = matches!(plan, Some(Aside::Move { .. })).then(|| target.world.gameplay_shuffle());
            (plan, shuffle)
        },
        sim_world,
    );
    #[cfg(test)]
    let plan = S { h, unit }.plan(player, class, force, sim_world);
    let (size, gathering) = match plan {
        None => return false,
        Some(Aside::Gather(goal)) => {
            #[cfg(not(test))]
            let found = goal.invoke_in(h.world_owner(), crate::units::rust_goal::GoalArgs::Unit(unit), sim_world) != 0;
            #[cfg(test)]
            let found = h.find_gather_spot(unit, Some(goal), sim_world);
            if found {
                h.start_action(unit, ACTION_MOVE_TO_WAITING_AREA, sim_world);
                h.action_changed(unit, sim_world);
            }
            return false;
        }
        Some(Aside::Move { size, gathering }) => (size, gathering),
    };
    let (min_x, max_x) = (x - size - 1, x + size + 1);
    let (min_y, max_y) = (y - size - 1, y + size + 1);
    // the original's local tile vector (units round 14: the body's, was a C++ scratch static)
    let mut tiles: Vec<[i32; 2]> = Vec::new();
    for tx in min_x..=max_x {
        if tx != min_x && tx != max_x {
            tiles.push([tx as i32, min_y as i32]);
            tiles.push([tx as i32, max_y as i32]);
        } else {
            for ty in min_y..=max_y {
                tiles.push([tx as i32, ty as i32]);
            }
        }
    }
    #[cfg(not(test))]
    let goal = {
        use super::goal_obj::GoalMutation;
        if !shuffle.expect("move candidates").apply(h.world_owner(), &mut tiles, sim_world) {
            return false;
        }
        let Some(goal) = (AsideTiles { unit, tiles: &tiles }).commit_for(h.world_owner(), sim_world) else {
            return false;
        };
        goal
    };
    #[cfg(test)]
    let goal = {
        h.shuffle_tiles(unit, &mut tiles, sim_world);
        let Some([fx, fy]) =
            tiles.into_iter().rev().find(|&[x, y]| h.can_stand_on(unit, (x.into(), y.into()), sim_world))
        else {
            return false;
        };
        h.new_location_goal([fx as f32 + 0.5, fy as f32 + 0.5], sim_world)
    };
    h.set_goal(unit, Some(goal), (gathering, 0), sim_world);
    #[cfg(not(test))]
    super::cu_body::prepare_to_move_in(h.world_owner(), unit, sim_world);
    #[cfg(test)]
    {
        h.start_action(unit, ACTION_PREPARE_TO_MOVE, sim_world);
        h.action_changed(unit, sim_world);
    }
    true
}

/// Keep the original side-before-corner capture order.
pub(super) fn next_to_tile(world: &crate::World, [x, y]: [i32; 2], size: i32, tile: [i64; 2]) -> bool {
    if [x, y].map(i64::from) == tile {
        return true;
    }
    let matches = |p: &[i32; 2]| p.map(i64::from) == tile;
    super::uu_direct::square_ring(world, x, y, size, size, true).iter().any(matches)
        || super::uu_direct::corners_in(world, 0, [x, y], [size, size], true).iter().any(matches)
}

/// `IsNextToTile(x, y)`: the unit's tile, or one of the side or corner tiles around its footprint.
#[cfg(test)]
pub fn is_next_to_tile<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    x: i64,
    y: i64,
    sim_world: &mut crate::World,
) -> bool {
    let s = &mut S { h, unit };
    let tx = s.h.read_record(s.unit, Query::TileX, sim_world);
    let ty = s.h.read_record(s.unit, Query::TileY, sim_world);
    if tx == x && ty == y {
        return true;
    }
    // the original's local point vector (units round 14: the body's, was a C++ scratch static)
    let mut points: Vec<crate::units::uu_tiles::Tile> = Vec::new();
    for corners in [false, true] {
        s.h.scratch_ring(unit, corners, &mut points, sim_world);
        if points.iter().any(|p| x == i64::from(p[0]) && y == i64::from(p[1])) {
            return true;
        }
    }
    false
}

/// `UpdateFanaticismColor`'s function statics: the effect's two colours, the colour, the time last computed
/// (the original's file static `sU563238`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FanaticismColors {
    pub cloaked: [f32; 3],
    pub base: [f32; 3],
    pub color: [f32; 3],
    pub time: u32,
}

impl FanaticismColors {
    /// the originals' first values
    pub const START: Self = Self { cloaked: [0.9, 0.0, 0.0], base: [0.6, 0.5, 0.5], color: [0.5, 0.5, 0.5], time: 0 };
}

/// `UpdateFanaticismColor()`: a fanatic unit's colour pulses between the effect's two colours; it ends when the
/// time runs out.
#[cfg(test)]
pub fn update_fanaticism_color<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    c: &mut FanaticismColors,
    sim_world: &mut crate::World,
) {
    if let Some(colors) = fanaticism_pulse(h, unit, || *c, sim_world) {
        *c = colors;
    }
}

/// Inactive and expired cloaks never need the shared palette. Take a copy only
/// after those checks, and only replace it when this tick computed a new color.
/// None of the host calls may run while the palette's World is borrowed.
#[cfg(test)]
fn fanaticism_pulse<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    load: impl FnOnce() -> FanaticismColors,
    sim_world: &mut crate::World,
) -> Option<FanaticismColors> {
    let s = &mut S { h, unit };
    if s.h.read_record(s.unit, Query::HasCloakTime, sim_world) == 0 {
        return None;
    }
    let now = s.h.game_time(s.unit, sim_world);
    if now > s.h.read_record(s.unit, Query::CloakTime, sim_world) as u32 {
        s.h.write_record(s.unit, Change::Field(Field::Tinted(false)), sim_world);
        s.h.write_record(s.unit, Change::Field(Field::ClearCloakedTime), sim_world);
        return None;
    }
    let mut c = load();
    let changed = now != c.time;
    if changed {
        let period = s.h.fanaticism_period(sim_world);
        let mut p = [0.0f32; 6];
        for (k, v) in p.iter_mut().enumerate() {
            *v = s.h.fanaticism_param(k as i64 + 1, sim_world);
        }
        let left = (s.h.read_record(s.unit, Query::CloakTime, sim_world) as u32)
            .wrapping_sub(s.h.game_time(s.unit, sim_world));
        c = FanaticismColors::sample(now, left, period, p)?;
    }
    s.h.edit_unit(unit, crate::units::uc_body::UnitEdit::Color(c.tint()), sim_world);
    changed.then_some(c)
}

/// Scenario capture requests exactly GetChecksum(3). The base unit adds
/// zero, and only a live complex kind contributes its tile and physics
/// fields. Goal and area callbacks are outside this flag set.
pub fn tile_physics_checksum(world: &crate::World, unit: Option<UnitHandle>) -> u32 {
    let Some(source) = super::rec::unit_in(world, unit) else { return 0 };
    if source.rts.mObjectKind.mValue != super::kinds::EE_OBJECT_COMPLEX_UNIT {
        return 0;
    }
    let [tile, physics] = tile_physics_parts(world, unit);
    tile.wrapping_add(physics)
}

/// Keep both sums for the detailed complex-unit dump.
pub fn tile_physics_parts(world: &crate::World, unit: Option<UnitHandle>) -> [u32; 2] {
    record_checksums(3, |query| query.get(world, unit))
}

/// The first two checksum flags only inspect record fields. Keep their
/// wrapping sums separate so the store can check both in a single walk.
pub(super) fn record_checksums(flags: u32, mut read: impl FnMut(Query) -> i64) -> [u32; 2] {
    let mut parts = [0u32; 2];
    if flags & 1 != 0 {
        for q in [Query::HitPoints, Query::TileY, Query::TileX] {
            parts[0] = parts[0].wrapping_add(read(q) as u32);
        }
    }
    if flags & 2 != 0 {
        for q in [
            Query::TimesUpdated,
            Query::ComplexLocation(0),
            Query::HasActiveGroup,
            Query::ComplexCommand,
            Query::ComplexLocation(1),
            Query::ComplexLocation(2),
            Query::Height,
        ] {
            parts[1] = parts[1].wrapping_add(read(q) as u32);
        }
    }
    parts
}

/// The store has already supplied tile and physics sums. Base units add
/// zero. Visit each complex unit's queues in slot order, then its effects.
pub(super) fn diagnostic_checksum(world: &crate::World, source: &crate::world::Unit, flags: u32) -> u32 {
    if source.rts.mObjectKind.mValue != super::kinds::EE_OBJECT_COMPLEX_UNIT {
        return 0;
    }
    let mut sum = 0u32;
    if flags & 0x20 != 0 {
        for index in 0..source.goal_queue_count() {
            let Some(queue) = source.owned_goal_queue(index) else { continue };
            for &goal in &queue.goals {
                sum = sum.wrapping_add(super::goal_obj::GoalRecord::in_world(world, goal).checksum() as u32);
            }
        }
    }
    if flags & 8 != 0 {
        let fields = &source.complex;
        for &handle in fields.mAffectingAreaEffects.items().iter().chain(fields.mAreaEffects.items()) {
            sum = sum.wrapping_add(crate::tech::area_records::AreaEffects::checksum_in(world, handle) as u32);
        }
    }
    sum
}

impl FanaticismColors {
    fn sample(now: u32, left: u32, period: i32, p: [f32; 6]) -> Option<Self> {
        // Headless sessions can lack this visual effect. Leave the unit's
        // color and the last valid palette untouched until a row is loaded.
        if period <= 0 {
            return None;
        }
        let period = period as u32;
        let cloaked = [p[0], p[1], p[2]];
        let base = [p[3], p[4], p[5]];
        let mut phase = left % (period * 2);
        if phase > period {
            phase = period * 2 - phase;
        }
        let fraction = phase as f32 / period as f32;
        let rest = 1.0 - fraction;
        let color = std::array::from_fn(|k| base[k] * rest + cloaked[k] * fraction);
        Some(Self { cloaked, base, color, time: now })
    }

    fn tint(self) -> ee_base::math::types::GeColor {
        let [red, green, blue] = self.color;
        ee_base::math::types::GeColor { red, green, blue }
    }
}

/// Only the first active pulse of a tick needs a sample from the effect catalog.
/// Do not hold the world while reading the catalog's table lock.
pub(super) struct PulseSample {
    effects: std::sync::Arc<crate::world::graphic_effects::GraphicEffects>,
    key: crate::ids::UnitId,
    now: u32,
    left: u32,
}

pub(super) struct PulseTint {
    sample: PulseSample,
    period: i32,
    params: [f32; 6],
}

impl PulseTint {
    pub(super) fn apply(self, step: crate::units::step::UnitStep<'_>) {
        self.sample.finish(step, self.period, self.params);
    }
}

impl PulseSample {
    pub(super) fn live(step: crate::units::step::UnitStep<'_>) -> Option<Self> {
        let now = step.world.game_time_ms();
        Self::begin(step, now)
    }

    /// Read the graphic catalog only after releasing the simulation records.
    pub(super) fn tint(self) -> PulseTint {
        let effect = self
            .effects
            .fields(crate::game_ids::EEGraphicEffectID::kGraphicEffectFanaticismEffect as u32)
            .unwrap_or_default();
        let params = [effect.mParam1, effect.mParam2, effect.mParam3, effect.mParam4, effect.mParam5, effect.mParam6];
        PulseTint { sample: self, period: effect.mIntParam1, params }
    }

    fn begin(step: crate::units::step::UnitStep<'_>, now: u32) -> Option<Self> {
        let key = step.key?;
        let unit = step.world.units().get(key)?;
        let end = unit.complex.mCloaked;
        if end == 0 {
            return None;
        }
        if now > end {
            let c = &mut step.world.units_mut().get_mut(key)?.complex;
            c.mIsTinted = false;
            c.mCloaked = 0;
            return None;
        }
        let colors = step.world.fanaticism_colors;
        if colors.time == now {
            crate::units::uc_body::UnitEdit::Color(colors.tint()).apply_in(step.world, step.handle);
            return None;
        }
        Some(Self { key, now, left: end.wrapping_sub(now), effects: step.world.shared.graphic_effects.clone() })
    }

    fn finish(self, step: crate::units::step::UnitStep<'_>, period: i32, params: [f32; 6]) {
        if Some(self.key) != step.key {
            return;
        }
        let Some(colors) = FanaticismColors::sample(self.now, self.left, period, params) else { return };
        crate::units::uc_body::UnitEdit::Color(colors.tint()).apply_in(step.world, step.handle);
        step.world.fanaticism_colors = colors;
    }
}

/// Class properties and model scale are installed in one edit after placement.
#[derive(Default)]
pub(super) struct InitialProperties {
    scale: f32,
    cargo_room: i32,
    collision_radius: f32,
    category: u32,
    deletable: bool,
}

impl InitialProperties {
    pub(super) fn read(class: &crate::world::UnitClass) -> Self {
        Self {
            scale: class.fields.mScale,
            cargo_room: class.fields.mTransportCapacity,
            collision_radius: class.fields.mInnerCollisionSphere,
            category: class.fields.mCategory,
            deletable: class.fields.mIsDeletable,
        }
    }
    pub(super) fn install(self, unit: &mut crate::world::Unit) {
        unit.physical_model.scale = self.scale;
        let cx = &mut unit.complex;
        cx.mCargoRoom = self.cargo_room;
        cx.mCollisionRadius = self.collision_radius;
        cx.mIsCitizen = citizen_category(self.category);
        cx.mIsDeletable = self.deletable;
    }
}

/// Media records copied under one graphic lock, detached before any unit edits.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GraphicComponents {
    pub turrets: usize,
    pub orbitals: Vec<EeUnitsOrbital>,
    pub wheels: Vec<EeUnitsWheel>,
}

/// One uninterrupted local edit. No media or host callback is needed while
/// applying a change to the borrowed unit.
#[derive(Clone, Debug, PartialEq)]
pub enum LifeUpdate {
    ResetCollections,
    ResetMapState,
    ResetRecord(EeUnitsComplexResetIn),
    ResetAppearance { queues: usize },
    ResetAfterRelease,
    FreeParts,
    LoadParts(GraphicComponents),
    Turrets { count: usize, old_count: usize },
    Orbitals(Vec<EeUnitsOrbital>),
    Wheels(Vec<EeUnitsWheel>),
}

/// Detached goal queues are destroyed only after the arena borrow ends.
/// An initial clear detaches the full list, while shrinking removes one tail
/// queue at a time so its destructor can observe the remaining queues.
#[allow(clippy::vec_box)]
pub(super) enum QueueCleanup {
    Done,
    Removed(Vec<Box<crate::units::goals::EeUnitsGoalQueue>>),
    Excess(Box<crate::units::goals::EeUnitsGoalQueue>, usize),
    Held(super::cu_world::HeldRelease),
}

impl QueueCleanup {
    /// Resolve the first held reference in the same borrow that sees the
    /// queues complete. Empty lists can finish the reset immediately.
    fn after_reset(self, world: &mut crate::World, id: crate::ids::UnitId) -> Self {
        match self {
            Self::Done => {
                super::cu_world::HeldRelease::next(world, id, usize::MAX, true).map_or(Self::Done, Self::Held)
            }
            pending => pending,
        }
    }

    pub(super) fn pop(unit: &mut crate::world::Unit, count: usize) -> Self {
        unit.pop_owned_goal_queue().map_or(Self::Done, |queue| Self::Excess(queue, count - 1))
    }
}

impl LifeUpdate {
    pub(super) fn apply_to_unit(self, unit: &mut crate::world::Unit) -> QueueCleanup {
        let queues = match &self {
            Self::ResetCollections => {
                reset_collections(&mut unit.complex);
                if let Some(path) = &mut unit.waypoints {
                    path.clear();
                }
                return QueueCleanup::Removed(unit.drain_owned_goal_queues());
            }
            Self::ResetAppearance { queues } => Some(*queues),
            _ => None,
        };
        self.apply(&mut unit.complex);
        if let Some(len) = queues {
            let current = unit.goal_queue_count();
            if len < current {
                return QueueCleanup::pop(unit, current - len);
            }
            crate::units::goals::grow_unit_goal_queues(unit, len);
        }
        QueueCleanup::Done
    }

    pub fn apply(self, cx: &mut EeUnitsComplexUnitFields) {
        match self {
            Self::ResetCollections => reset_collections(cx),
            Self::ResetMapState => reset_map_state(cx),
            Self::ResetRecord(input) => crate::units::unit_bulk::ee_units_complex_reset(cx, &input),
            Self::ResetAppearance { .. } => reset_appearance(cx),
            Self::ResetAfterRelease => reset_after_release(cx),
            Self::LoadParts(mut parts) => {
                cx.mTurretAngles = vec![0.; parts.turrets];
                cx.mNumOrbitals = parts.orbitals.len() as u32;
                cx.mOrbitals = parts.orbitals;
                for wheel in &mut parts.wheels {
                    wheel.angle = 0.;
                }
                cx.mNumWheels = parts.wheels.len() as u32;
                cx.mWheels = parts.wheels;
            }
            Self::FreeParts => {
                cx.mTurretAngles.clear();
                cx.mOrbitals.clear();
                cx.mNumOrbitals = 0;
                cx.mWheels.clear();
                cx.mNumWheels = 0;
            }
            Self::Turrets { count, old_count } => {
                cx.mTurretAngles.truncate(old_count);
                cx.mTurretAngles.resize(count, 0.0);
            }
            Self::Orbitals(mut parts) => {
                for (part, old) in parts.iter_mut().zip(&cx.mOrbitals).take(cx.mNumOrbitals as usize) {
                    part.angle = old.angle;
                }
                cx.mNumOrbitals = parts.len() as u32;
                cx.mOrbitals = parts;
            }
            Self::Wheels(mut parts) => {
                for (part, old) in parts.iter_mut().zip(&cx.mWheels).take(cx.mNumWheels as usize) {
                    part.angle = old.angle;
                }
                cx.mNumWheels = parts.len() as u32;
                cx.mWheels = parts;
            }
        }
    }
}

/// Copy only angles shared by the two models. Keep the destination model's
/// radii, speeds and any additional parts.
fn copy_part_angles(dst: &mut EeUnitsComplexUnitFields, src: &EeUnitsComplexUnitFields, turrets: usize) {
    let n = turrets.min(src.mTurretAngles.len()).min(dst.mTurretAngles.len());
    dst.mTurretAngles[..n].copy_from_slice(&src.mTurretAngles[..n]);
    let n = dst.mNumOrbitals.min(src.mNumOrbitals) as usize;
    for (part, old) in dst.mOrbitals.iter_mut().zip(&src.mOrbitals).take(n) {
        part.angle = old.angle;
    }
    let n = dst.mNumWheels.min(src.mNumWheels) as usize;
    for (part, old) in dst.mWheels.iter_mut().zip(&src.mWheels).take(n) {
        part.angle = old.angle;
    }
}

#[cfg(not(test))]
pub(crate) mod game {
    use super::*;
    use crate::units::cu_body::game::Game;

    /// `EEComplexUnit::StepAside(player, class, x, y, force)` on `unit`.
    pub fn ee_units_cu_step_aside(
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: Option<UnitHandle>,
        actors: (Option<PlayerHandle>, Option<UnitClassHandle>),
        tile: (i64, i64),
        force: bool,
        sim_world: &mut crate::World,
    ) -> bool {
        step_aside(&mut Game::for_owner(owner), unit, actors.0, actors.1, tile.0, tile.1, force, sim_world)
    }
}

#[cfg(test)]
#[path = "cu_life_tests.rs"]
mod tests;

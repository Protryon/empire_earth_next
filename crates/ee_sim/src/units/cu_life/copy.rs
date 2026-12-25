//! A unit that takes over the state of another.

use super::*;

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
    State {
        same_size: bool,
    },
    Height,
    Angles {
        turrets: usize,
    },
    Scaled {
        src_upgrade: Option<crate::ids::StatsHandle>,
        dst_upgrade: Option<crate::ids::StatsHandle>,
        copy_cloakable: bool,
    },
    Movement,
    WaypointsAndBuildQueue,
    Production,
    Container,
}

impl CopyStep {
    pub(in crate::units) fn apply_in(self, world: &mut crate::World, handles: [Option<UnitHandle>; 2]) {
        let limits = self.limits(|handle| {
            world
                .upgrade(handle)
                .map(|u| UpgradeLimits {
                    hit_points: u.fields.max_hit_points,
                    power: u.fields.power,
                    flight_time: u.fields.flight_time,
                    reload_time: u.fields.reload_time,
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

    pub(super) fn limits(self, get: impl Fn(Option<crate::ids::StatsHandle>) -> UpgradeLimits) -> [UpgradeLimits; 2] {
        match self {
            Self::Scaled { src_upgrade, dst_upgrade, .. } => [get(src_upgrade), get(dst_upgrade)],
            _ => Default::default(),
        }
    }

    pub(super) fn apply(
        self,
        dst: &mut EeUnitsComplexUnitFields,
        src: &EeUnitsComplexUnitFields,
        [source, target]: [UpgradeLimits; 2],
    ) {
        match self {
            Self::ProjectileStart => dst.projectile_start = src.projectile_start,
            Self::State { same_size } => copy_state(dst, src, same_size),
            Self::Height => dst.height = src.height,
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
                dst.last_map_position = src.last_map_position;
                dst.u0dc = src.u0dc;
                dst.command = src.command;
                crate::units::unit_bulk::copy_second(dst, src);
            }
            Self::WaypointsAndBuildQueue => dst.build_queue.clone_from(&src.build_queue),
            Self::Production => {
                crate::units::unit_bulk::copy_third(dst, src);
                dst.home_base = src.home_base;
            }
            Self::Container => dst.container = src.container,
        }
    }
}

/// The receiving player and whether the source and destination have
/// different owners at the moment movement was copied.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PassengerTransfer {
    pub player: Option<PlayerHandle>,
    pub conversion: bool,
}

impl super::super::step::UnitStep<'_> {
    /// Check the live object kinds and copy the first field before the animation
    /// callbacks. A simple source still reaches the base copy via its RTS handle.
    pub(in crate::units) fn begin_copy(&mut self, source: Option<UnitHandle>) -> Option<Option<UnitHandle>> {
        let dst = self.world.units().get(self.key?)?;
        if !dst.rts.object_kind.is_complex() {
            super::super::eu_more::copy_from(self.world, self.handle?, source);
            return None;
        }
        if !super::super::rec::unit_in(self.world, source).is_some_and(|src| src.rts.object_kind.is_complex()) {
            return Some(None);
        }
        if source != self.handle {
            CopyStep::ProjectileStart.apply_in(self.world, [self.handle, source]);
        }
        Some(source)
    }

    pub(in crate::units) fn copy_movement(&mut self, other: Option<UnitHandle>) -> PassengerTransfer {
        if self.handle != other && other.is_some() && self.key.is_some() {
            CopyStep::Movement.apply_in(self.world, [self.handle, other]);
        }
        let units = self.world.units();
        let dst = self.key.and_then(|id| units.get(id)).map(|u| u.rts.player);
        let src = units.get_by_handle(other).map(|u| u.rts.player);
        // A missing record is distinct from an existing unit without a player.
        PassengerTransfer {
            player: super::super::rec::player_key_in(self.world, dst.flatten()),
            conversion: dst != src,
        }
    }
}

/// A copy can replace links and reenter the simulation through media,
/// owner, effect or reference callbacks. Each local part works against
/// the source and destination resolved in the same borrowed world.
pub(super) struct CopyPair<'a> {
    pub(super) destination: super::super::step::UnitStep<'a>,
    pub(super) source: Option<UnitHandle>,
}

impl CopyPair<'_> {
    pub(super) fn begin_frame(&mut self) -> Option<(Option<UnitHandle>, u32)> {
        let other = self.destination.begin_copy(self.source)?;
        let frame = super::super::rec::unit_in(self.destination.world, other).map_or(0, |u| u.physical_model.frame);
        Some((other, frame))
    }

    pub(super) fn install_frame(
        &mut self,
        frame: u32,
        generation: crate::ids::UnitId,
        placement: super::super::cu_small::ModelPlacement,
    ) -> i64 {
        super::super::cu_small::ModelChange::Frame(frame).install(&mut self.destination, generation, placement);
        // Model replacement may have changed the source animation.
        super::super::rec::unit_in(self.destination.world, self.source)
            .map_or(0, |u| i64::from(u.complex.animation as i32))
    }

    pub(super) fn camouflage(&self) -> Option<crate::ids::UnitSetHandle> {
        use super::super::cu_records::RecordQuery;
        CamouflageSet.resolve(self.destination.world, self.destination.handle)
    }

    pub(super) fn read<Q: super::super::cu_records::RecordQuery>(&self, query: Q) -> Q::Value {
        query.resolve(self.destination.world, self.destination.handle)
    }
    pub(super) fn source<Q: super::super::cu_records::RecordQuery>(&self, query: Q) -> Q::Value {
        query.resolve(self.destination.world, self.source)
    }
    pub(super) fn transform(&mut self) {
        crate::units::uc_body::UnitEdit::CopyTransform(self.source)
            .apply_in(self.destination.world, self.destination.handle);
    }
    pub(super) fn restore_behavior(&mut self) {
        self.destination.change(Change::RestoreBehavior);
    }
    pub(super) fn copy(&mut self, step: CopyStep) {
        let dst = &mut self.destination;
        if dst.key.is_some() && dst.handle != self.source && self.source.is_some() {
            step.apply_in(dst.world, [dst.handle, self.source]);
        }
    }
    pub(super) fn parts(&self, unit: Option<UnitHandle>) -> usize {
        let world = &*self.destination.world;
        let model = AnimationModel::read(world, unit);
        world.graphics().turret_count(model.handle)
    }
    pub(super) fn upgrades(&self) -> [Option<crate::ids::StatsHandle>; 2] {
        [self.destination.handle, self.source]
            .map(|unit| super::super::player_upgrades::class_upgrade_in(self.destination.world, unit?, None)?)
    }

    pub(super) fn take_over_load(&mut self) {
        super::super::cu_cargo::take_over_load(&mut self.destination, self.source);
    }
    /// Check both ends each time, since clearing or cloning a goal may resize the queues.
    pub(super) fn shared_queue(&self, queue: usize) -> bool {
        let dst = &self.destination;
        let units = dst.world.units();
        units.get_by_handle(self.source).is_some_and(|u| queue < u.goal_queue_count())
            && dst.key.and_then(|id| units.get(id)).is_some_and(|u| queue < u.goal_queue_count())
    }

    pub(super) fn goal(
        &self,
        queue: usize,
        index: usize,
    ) -> Option<(Option<GoalId>, Option<super::super::goal_obj::GoalCall>)> {
        let world = &*self.destination.world;
        let goal = world.units().get_by_handle(self.source)?.owned_goal_queue(queue)?.goal(index)?;
        let unload = world
            .goals()
            .get(goal)
            .filter(|r| {
                r.kind == EEUnitGoalKind::kGoalUnloadTransport && self.read(Query::SamePlayer(self.source)) != 0
            })
            .map(|r| {
                super::super::goal_obj::GoalCall::from_record(
                    goal,
                    super::super::rust_goal::GoalAction::UnloadSetTransport,
                    Some(r),
                )
            });
        Some((goal, unload))
    }

    /// Copy the links once. A last release can replace the source or the
    /// destination before the final goal refresh and base-unit copy.
    pub(super) fn finish_copy(
        &mut self,
        rts: Option<UnitHandle>,
        pending: Option<super::super::cu_cargo::PassengerReplacement>,
    ) -> Option<(super::super::cu_cargo::PassengerReplacement, super::super::cu_records::FinalRelease)> {
        let passenger = pending.or_else(|| {
            self.copy(CopyStep::Production);
            self.retain(LinkedUnit::HomeBase);
            self.copy(CopyStep::Container);
            let carrier = self.retain(LinkedUnit::Container);
            (carrier.is_some()).then(|| {
                let transfer =
                    super::super::cu_cargo::CargoTransfer::Replace { old: self.source, new: self.destination.handle };
                super::super::cu_cargo::PassengerReplacement::new(carrier, transfer)
            })
        });
        let step = &mut self.destination;
        if let Some(release) = passenger.and_then(|p| p.advance(step.world)) {
            return Some(release);
        }
        super::super::goals::refresh_both_in(step.world, step.handle);
        super::super::eu_more::copy_from(step.world, step.handle?, rts);
        None
    }

    /// The base is retained before copying the container, even when they
    /// point to the same unit. Never dereference a recycled arena slot.
    pub(super) fn retain(&mut self, link: LinkedUnit) -> Option<UnitHandle> {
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
    Install { frame: u32, id: crate::ids::UnitId, model: super::super::cu_small::ModelPlacement },
    State,
    Angles,
    Scaled,
    Movement,
    Garrison,
    Queue(usize),
    Goal { queue: usize, index: usize },
    Links(Option<super::super::cu_cargo::PassengerReplacement>),
}

#[cfg(not(test))]
enum CopyCall {
    Replace { source: Option<UnitHandle>, frame: u32, model: super::super::host_fwd::ModelTarget },
    Animation(i64),
    Owner(Option<UnitHandle>),
    Voice,
    Camouflage(crate::app::minimap::live::UnitDot),
    Passengers(PassengerTransfer),
    Clear(usize),
    Clone { queue: usize, index: usize, goal: Option<GoalId>, unload: Option<super::super::goal_obj::GoalCall> },
    Research(Option<TechnologyId>),
    Release(super::super::cu_cargo::PassengerReplacement, super::super::cu_records::FinalRelease),
    Done(bool),
}

#[cfg(not(test))]
impl CopyPhase {
    pub(super) fn advance(
        mut self,
        world: &mut crate::World,
        [unit, other]: [Option<UnitHandle>; 2],
        rts: Option<UnitHandle>,
    ) -> CopyCall {
        use super::super::{cu_records::RecordQuery, host_fwd::ModelSource, step::UnitStep};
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
                    let copy_cloakable = camouflage.is_some()
                        && pair.source(Query::SetHasType(camouflage)) != 0
                        && pair.read(Query::SetHasType(camouflage)) != 0;
                    pair.copy(CopyStep::Scaled { src_upgrade: other_stats, dst_upgrade: stats, copy_cloakable });
                    if let Some(dot) =
                        pair.destination.adjust_camouflage(super::super::cu_misc::CamouflageCommand::Current)
                    {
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
                    return CopyCall::Research(TechnologyId::from_record(pair.source(Query::Research) as i32));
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
        let call = h.world_owner().update_in(sim_world, |world| phase.advance(world, [unit, other], rts));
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
                super::super::cu_world::UnitEffects::copy_source(other).run(h.world_owner(), sim_world);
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
    pub(super) fn read<Q: super::super::cu_records::RecordQuery>(
        &mut self,
        query: Q,
        sim_world: &mut crate::World,
    ) -> Q::Value {
        self.host.read_record(self.pair[0], query, sim_world)
    }
    pub(super) fn source<Q: super::super::cu_records::RecordQuery>(
        &mut self,
        query: Q,
        sim_world: &mut crate::World,
    ) -> Q::Value {
        self.host.read_peer(self.pair[0], self.pair[1], query, sim_world)
    }
    pub(super) fn transform(&mut self, sim_world: &mut crate::World) {
        self.host.edit_unit(self.pair[0], crate::units::uc_body::UnitEdit::CopyTransform(self.pair[1]), sim_world);
    }
    pub(super) fn restore_behavior(&mut self, sim_world: &mut crate::World) {
        self.host.write_record(self.pair[0], Change::RestoreBehavior, sim_world);
    }
    pub(super) fn copy(&mut self, step: CopyStep, sim_world: &mut crate::World) {
        self.host.copy_step(self.pair, step, sim_world);
    }
    pub(super) fn take_over_load(&mut self, sim_world: &mut crate::World) {
        self.host.take_over_load(self.pair[0], self.pair[1], sim_world);
    }
    pub(super) fn shared_queue(&mut self, queue: usize, sim_world: &mut crate::World) -> bool {
        let [unit, source] = self.pair;
        queue < self.host.unit_goal_queue_count(unit, source, sim_world)
            && queue < self.host.unit_goal_queue_count(unit, unit, sim_world)
    }

    pub(super) fn goal(
        &mut self,
        queue: usize,
        index: usize,
        sim_world: &mut crate::World,
    ) -> Option<(Option<GoalId>, bool)> {
        let [unit, source] = self.pair;
        if index >= self.host.unit_goal_count(source, queue, sim_world) {
            return None;
        }
        let goal = self.host.unit_goal_at(source, (queue, index), sim_world);
        let unload = self.host.goal_kind_of(unit, goal, sim_world) == Some(EEUnitGoalKind::kGoalUnloadTransport)
            && self.read(Query::SamePlayer(source), sim_world) != 0;
        Some((goal, unload))
    }

    pub(super) fn retain(&mut self, link: LinkedUnit, sim_world: &mut crate::World) -> Option<UnitHandle> {
        let handle = self.read(link, sim_world);
        if handle.is_some() {
            self.host.reference_other(self.pair[0], handle, sim_world);
        }
        handle
    }

    pub(super) fn parts(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) -> usize {
        self.host.unit_model_parts(self.pair[0], unit, sim_world)
    }
    pub(super) fn camouflage(&mut self, sim_world: &mut crate::World) -> Option<crate::ids::UnitSetHandle> {
        self.host.read_record(self.pair[0], CamouflageSet, sim_world)
    }
    pub(super) fn upgrades(&mut self, sim_world: &mut crate::World) -> [Option<crate::ids::StatsHandle>; 2] {
        self.pair
            .map(|target| crate::ids::StatsHandle::from_u64(self.host.unit_upgrade(self.pair[0], target, sim_world)))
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
        if records.read(Query::HasSound, sim_world) != 0 {
            records.host.stop_sound(unit, false, sim_world);
        }
    });
    s.h.copy_sound(s.unit, other, sim_world);
    // the record's copies and the fractions scaled to this unit's maxima (unit_bulk.rs copy_first)
    let movement = copy_records(s.h, pair, |records| {
        let [stats, other_stats] = records.upgrades(sim_world);
        let camouflage = records.camouflage(sim_world);
        let copy_cloakable = camouflage.is_some()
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
        TechnologyId::from_record(records.source(Query::Research, sim_world) as i32)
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
pub(in crate::units) fn inherited_behavior(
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

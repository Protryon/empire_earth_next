//! What a cast asks for, and whether the game admits it.

use super::*;

/// Sounds can be released by the game. Releasing a unit can
/// run its final class action, so read the next link only after it returns.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Destruction {
    #[default]
    Sounds,
    Target,
    Caster,
    Finish,
    Done,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Release {
    StopSounds,
    Unit(UnitHandle),
    ReleaseSounds,
}

impl Release {
    pub(super) fn present(self, owner: &dyn GameWorld, handle: CastHandle, sim_world: &mut crate::World) {
        match self {
            Self::Unit(_) => unreachable!("unit holders are released in the borrowed edit"),
            Self::StopSounds => OrderMedia::StopSounds { handle }.emit(owner, sim_world),
            Self::ReleaseSounds => OrderMedia::ReleaseSounds { handle }.emit(owner, sim_world),
        }
    }
}

impl Destruction {
    pub fn advance(&mut self, links: &mut EeCalamityLinks) -> Option<Release> {
        loop {
            match *self {
                Self::Sounds => {
                    *self = Self::Target;
                    return Some(Release::StopSounds);
                }
                Self::Target => {
                    *self = Self::Caster;
                    links.class = None;
                    if let Some(unit) = links.target_unit {
                        return Some(Release::Unit(unit));
                    }
                }
                Self::Caster => {
                    *self = Self::Finish;
                    links.target_unit = None;
                    if let Some(unit) = links.caster_unit {
                        return Some(Release::Unit(unit));
                    }
                }
                Self::Finish => {
                    *self = Self::Done;
                    links.caster_unit = None;
                    return Some(Release::ReleaseSounds);
                }
                Self::Done => return None,
            }
        }
    }
}

/// Database and unit IDs as received from a goal or scenario command.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CastTarget {
    Global,
    Location(i32, i32),
    Unit(u32),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CastOrder {
    pub class: CalamityId,
    pub caster: u32,
    pub player: u32,
    pub target: CastTarget,
}

/// Unit generations are resolved by the consumer in the emitting world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Destination {
    Global,
    Location(Ge3DPoint),
    Unit(crate::ids::UnitId),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ResolvedCast {
    pub caster: Option<crate::ids::UnitId>,
    pub player: u32,
    pub target: Destination,
}

/// Target checks and admission must resolve the same player bucket. An
/// installed map alone can also be a staged load, before header publication.
pub(crate) fn cast_unit(world: &crate::World, id: u32) -> Option<UnitHandle> {
    if crate::units::rec::standalone_orders(world) {
        crate::units::uu_cases::scenario_unit_in(world, id)
    } else {
        crate::units::uu_cases::world_unit_in(world, id)
    }
}

impl CastOrder {
    pub(super) fn resolve(self, world: &crate::World, class: ClassSnapshot) -> Option<ResolvedCast> {
        class.handle?;
        let target = match (self.target, class.kind.map(cc::target_kind)) {
            (CastTarget::Global, Some(cc::TargetKind::Global)) => Destination::Global,
            (CastTarget::Location(x, y), Some(cc::TargetKind::Location)) => {
                let z = world.map()?.tile(x as u32 as i64, y as u32 as i64)?.height();
                Destination::Location(Ge3DPoint::new(x as f32 + 0.5, y as f32 + 0.5, z))
            }
            (CastTarget::Unit(id), Some(cc::TargetKind::Unit)) => {
                let unit = cast_unit(world, id);
                Destination::Unit(world.units().id_of_handle(unit)?)
            }
            _ => return None,
        };
        let caster = world.units().id_of_handle(cast_unit(world, self.caster));
        // Scenario and projectile casts can omit the caster, except for global casts.
        if caster.is_none() && (self.caster != u32::MAX || matches!(target, Destination::Global)) {
            return None;
        }
        Some(ResolvedCast { caster, player: self.player, target })
    }

    /// The result describes creation, even when the subsequent Start fails.
    /// Rejected orders still produce CALC unless the database is unloaded.
    pub fn issue(self, world: &mut crate::World) -> CastAdmission {
        let Some(classes) = world.calamity_classes.0.clone() else {
            return CastAdmission { accepted: false, pending: None };
        };
        let cast =
            classes.get(usize::from(self.class.raw())).copied().flatten().and_then(|class| self.resolve(world, class));
        let start = CalamityStart { order: self, classes, cast };
        let db = world.shared.environment.calamities.clone();
        // Special orders have no startup assets, helpers or effects. Their
        // first gameplay action occurs on Update. The observer only writes
        // CALT/CALS/CALK/CALC, after the caller finishes paying for the cast.
        if let Some((row, _, _)) = start.request(&world.calamity_classes) {
            let class = start.classes[usize::from(row.raw())].unwrap();
            if matches!(class.kind, Some(Calamity::kCalamitySpecialAttack | Calamity::kCalamitySpecialLocation)) {
                debug_assert!(class.assets().next().is_none());
                let prepared = start.begin(world).expect("resolved special order").bind_target(world);
                let active = prepared.activate_quiet(&mut world.active_casts, start.order.player);
                if db.recording.active() {
                    world.observe_calamity(CastObservation { start, active: Some(active) });
                }
            } else {
                assert!(class.is_simulation_order(), "unsupported calamity class {:?}", class.kind);
                return CastAdmission { accepted: true, pending: Some(start) };
            }
        } else if db.recording.active() {
            world.observe_calamity(CastObservation { start, active: None });
        }
        CastAdmission { accepted: cast.is_some(), pending: None }
    }
}

/// Finish immediately after the issuing borrow ends. Payment, effects
/// and visibility changes can all need the world again.
#[must_use]
#[derive(Debug, PartialEq)]
pub struct CastAdmission {
    pub(super) accepted: bool,
    pub(super) pending: Option<CalamityStart>,
}

impl CastAdmission {
    pub fn accepted(&self) -> bool {
        self.accepted
    }

    pub fn finish(self, owner: &dyn GameWorld, sim_world: &mut crate::World) -> bool {
        let Some(start) = self.pending else { return self.accepted };
        owner.flush_before_transaction(sim_world);
        let Some((shared, bound)) = CastBinding::New(&start).acquire(owner, sim_world) else { return false };
        let db = &shared.environment.calamities;
        let BoundCast::Prepared(mut prepared) = bound else {
            start.finish(sim_world);
            return true;
        };
        let class = prepared.class;
        let handle = prepared.handle;
        // Sight callbacks run during binding. Preserve the capture decision
        // made before invoking them, as for the other launch callbacks.
        let capture = match &prepared.launch {
            Some(CastLaunch::Sight(_, capture)) => *capture,
            _ => db.recording.active(),
        };
        if prepared.launch.is_none() {
            sim_world.active_casts.head_mut(handle).fields.player_number = start.order.player;
            if capture {
                OrderObservation::Begin { handle }.emit(owner, sim_world);
            }
        }
        let snapshot = sim_world.active_casts.head(handle).links;
        let links = &snapshot;
        let started = match (class.kind, prepared.launch.take()) {
            (_, Some(CastLaunch::Quake(from))) => {
                let mut step = DisasterStep::read(owner, class, handle, sim_world.active_casts.head(handle), capture);
                let started = super::super::calamity_quake::start(&mut step, from, sim_world);
                step.write(sim_world.active_casts.head_mut(handle));
                started
            }
            (Some(kind), None) if DISASTERS.contains(&kind) => {
                let mut step = DisasterStep::read(owner, class, handle, sim_world.active_casts.head(handle), capture);
                let started = match kind {
                    Calamity::kCalamityEarthquake => super::super::calamity_quake::start(&mut step, None, sim_world),
                    Calamity::kCalamityHurricane => super::super::calamity_hurricane::start(&mut step, sim_world),
                    Calamity::kCalamityMeteorStorm => super::super::calamity_disaster::start_meteor(&mut step),
                    _ => unreachable!("disaster launch prepared during binding"),
                };
                step.write(sim_world.active_casts.head_mut(handle));
                started
            }
            (_, Some(CastLaunch::Volcano(height))) => {
                OrderMedia::StartSound { handle }.emit(owner, sim_world);
                sim_world.active_casts.head_mut(handle).fields.height = height;
                true
            }
            (_, Some(CastLaunch::Infection(launch))) => {
                let mut step = UnitSpell::read(owner, *class, handle, sim_world.active_casts.head(handle), capture);
                let started = super::super::calamity_disease::finish_start(&mut step, launch, sim_world);
                step.write(sim_world.active_casts.head_mut(handle));
                started
            }
            (_, Some(CastLaunch::Teleport(launch))) => {
                if let Some(launch) = launch {
                    launch.finish(owner, sim_world);
                    OrderMedia::StartSound { handle }.emit(owner, sim_world);
                    true
                } else {
                    false
                }
            }
            (_, Some(CastLaunch::Warp(launch))) => {
                let mut step = UnitSpell::read(owner, *class, handle, sim_world.active_casts.head(handle), capture);
                let started = super::super::calamity_warp::start(&mut step, launch, sim_world);
                step.write(sim_world.active_casts.head_mut(handle));
                started
            }
            (Some(Calamity::kCalamityDropObject), None) => {
                let at = links.launch_drop(owner, class.effects[0], capture, sim_world);
                if class.sounds[0].is_some() {
                    OrderMedia::StartAt { handle, at }.emit(owner, sim_world);
                }
                true
            }
            (_, Some(CastLaunch::Cloak(cloak))) => {
                let caster = links.caster_unit;
                if let Some((at, area)) = cloak.and_then(|cloak| cloak.install(owner, sim_world)) {
                    // The sound and any capitol casts must see the installed position.
                    sim_world.active_casts.head_mut(handle).links.target_location = at;
                    OrderMedia::StartSound { handle }.emit(owner, sim_world);
                    let activation =
                        CastBinding::Cloak { caster, area, class, wave: super::super::cloak_group::Propagation::Start };
                    let Some((_, BoundCast::Cloaked)) = activation.acquire(owner, sim_world) else {
                        unreachable!("cloak activation")
                    };
                    true
                } else {
                    false
                }
            }
            (_, Some(CastLaunch::Bomb(launch))) => {
                if let Some(launch) = launch {
                    OrderMedia::StartAt { handle, at: launch.at }.emit(owner, sim_world);
                    true
                } else {
                    false
                }
            }
            (_, Some(CastLaunch::Morale(effect))) => {
                sim_world.active_casts.head_mut(handle).links.effect_handle.value = effect;
                if class.sounds[0].is_some() {
                    OrderMedia::StartSound { handle }.emit(owner, sim_world);
                }
                true
            }
            (_, Some(CastLaunch::Sight(None, _))) => true,
            (_, Some(CastLaunch::Conscript(order))) => {
                let result = order.execute(owner, sim_world);
                debug_assert_eq!(result, 1);
                true
            }
            _ => unreachable!("pending calamity class"),
        };
        if capture {
            OrderObservation::Started { handle, started }.emit(owner, sim_world);
        }
        db.record_start(prepared.class, &sim_world.active_casts.head(handle).fields, started);
        if !started {
            // Start can fail after admission and payment. There
            // is no active slot and no Stop, but the cast still owns links.
            db.release(owner, ReleaseScope::Pending { handle }, sim_world);
            start.finish(sim_world);
            return true;
        }
        let Some((_, BoundCast::Active(handle, slot))) = CastBinding::Started(prepared).acquire(owner, sim_world)
        else {
            unreachable!("successful start always registers its cast");
        };
        if capture {
            OrderObservation::Saved { handle, slot }.emit(owner, sim_world);
        }
        start.finish(sim_world);
        true
    }
}

//! The steps of a movement, by class of unit.

use super::*;

// ---- the C++ entry points

impl EeUnitsPmTick {
    /// Read the game clock alongside the unit and collision period. The layout
    /// and clock are shared records, independent of the unit arena.
    pub(in crate::units) fn from_world(world: &crate::World) -> Self {
        let mut out = EeUnitsPmTick::default();
        if let Some(p) = world.unit_clock() {
            out.tick_seconds = p.tick_seconds;
            out.ticks_per_second = p.ticks_per_game_second;
            out.tick_time = p.tick_time;
            out.game_time = p.game_time;
        }
        out.detection_flags = world.collision_settings.flags();
        out.collision_period = world.collision_period;
        out.trample_min = super::super::pm_flight::trample_min(world);
        out.height_epsilon = 0.01; // kHeightEpsilon
        out
    }
}

/// Launches store the initial contact before any combat or tile callbacks.
/// The other models use the simulation clock from this same unit step.
pub(in crate::units) enum StepStart {
    Query(super::super::pm_flight::FlightQuery),
    ProjectileMotion(crate::combat::flight::EeCombatFlightIn),
    Flight(super::super::pm_flight::FlightRecord),
    Movement(EeUnitsPmTick),
    #[cfg(not(test))]
    Aircraft(EeUnitsPmTick, AircraftStart),
    #[cfg(not(test))]
    Contacts(EeUnitsPmTick, AfterMotion),
    #[cfg(not(test))]
    Push(EeUnitsPmTick, PushMotion),
    #[cfg(not(test))]
    Finish(EeUnitsPmTick, Option<GeTransformation>),
    #[cfg(not(test))]
    Pushed,
    Collapse(super::super::pm_ground::Collapse),
}

impl StepStart {
    pub(in crate::units) fn prepare(mut step: super::super::step::UnitStep<'_>, kind: Kind, action: u32) -> Self {
        use super::super::pm_flight::{FlightQuery, FlightRecord, FlightResume};
        match (kind, action) {
            (Kind::Projectile, 0) => {
                let input = step.launch_arc();
                if step.capture {
                    Self::Query(FlightQuery::Arc(input))
                } else {
                    Self::Flight(FlightResume::Launch(crate::combat::arc(&input)).finish(step))
                }
            }
            (Kind::Missile, 0) => {
                if step.begin_flight() > 0 {
                    Self::Flight(FlightRecord::missile(step, None))
                } else {
                    Self::Query(FlightQuery::Drop)
                }
            }
            (Kind::Projectile, 2) => Self::ProjectileMotion(step.projectile_motion()),
            (Kind::Building, 2) => Self::Collapse(super::super::pm_ground::Collapse::begin(step)),
            _ => Self::Movement(EeUnitsPmTick::from_world(step.world)),
        }
    }

    #[cfg(not(test))]
    pub(super) fn run(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: UnitRef,
        origin: StepOrigin,
        recording: Option<&std::sync::Arc<crate::app::capture::Recording>>,
        sim_world: &mut crate::World,
    ) -> Option<PhysicsStep> {
        let mut host = super::super::pm_host::Game { owner, recording, unit, aircraft: None, ending: None };
        let obj = unit.handle?;
        let kind = origin.kind;
        match self {
            // Neither flight model has an AfterStep operation.
            Self::Query(query) => {
                return Some(PhysicsStep::Flight { resume: query.resolve(&mut host, obj, sim_world), origin })
            }
            Self::Collapse(part) => return Some(PhysicsStep::Collapse { origin, part: part.draw(owner, sim_world) }),
            Self::ProjectileMotion(input) => {
                super::super::pm_flight::projectile_step2(&mut host, obj, input, sim_world)
            }
            Self::Flight(record) => record.publish(&mut host, obj, sim_world),
            Self::Movement(t) if origin.aircraft().is_some() => {
                let unit = host.view(obj);
                let mut flight = AircraftStart::default();
                if origin.aircraft().is_some_and(|a| a.follow) {
                    flight = super::super::pm_air::follow_route(&mut Ctx { h: &mut host, t }, unit, sim_world);
                }
                return Some(PhysicsStep::Carrier { origin, tick: t, flight });
            }
            Self::Aircraft(t, flight) => {
                host.aircraft = Some(flight);
                let unit = host.view(obj);
                step_action(
                    &mut Ctx { h: &mut host, t },
                    kind,
                    unit,
                    origin.work.unwrap_or(ModelWork::Advance),
                    sim_world,
                );
            }
            Self::Movement(t) => {
                let unit = host.view(obj);
                let mut context = Ctx { h: &mut host, t };
                match origin.work {
                    Some(input) => step_action(&mut context, kind, unit, input, sim_world),
                    None => step0(&mut context, kind, unit, sim_world),
                }
                if let Some(end) = host.ending {
                    return Some(PhysicsStep::Finish { origin, tick: t, end });
                }
                if origin.work.is_some_and(|w| w.checks_contacts(kind)) {
                    return Some(PhysicsStep::After { origin, tick: t, roll: true });
                }
            }
            Self::Finish(t, pose) => {
                if let Some(pose) = pose {
                    host.set_transformation(obj, &pose, sim_world);
                }
                if origin.work.is_some_and(|w| w.checks_contacts(kind)) {
                    return Some(PhysicsStep::After { origin, tick: t, roll: true });
                }
            }
            Self::Pushed => {}
            Self::Contacts(t, outcome) => {
                let unit = host.view(obj);
                match outcome.apply(&mut Ctx { h: &mut host, t }, kind, unit, sim_world) {
                    CollisionResume::Recheck => return Some(PhysicsStep::After { origin, tick: t, roll: false }),
                    CollisionResume::Push(limit) => return Some(PhysicsStep::Push { origin, tick: t, limit }),
                    CollisionResume::Done => {}
                }
            }
            Self::Push(t, push) => {
                let unit = host.view(obj);
                move_unit(&mut Ctx { h: &mut host, t }, kind, unit, push, sim_world);
                return Some(PhysicsStep::Pushed(origin));
            }
        }
        None
    }
}

impl ModelWork {
    /// Complete a stop before folding the post-step state, in the same
    /// generation that selected the model and action.
    pub(in crate::units) fn finish_in(self, step: &mut super::super::step::UnitStep<'_>) -> bool {
        match self {
            Self::Done => true,
            Self::Stop => {
                if let Some(unit) = step.key.and_then(|id| step.world.units_mut().get_mut(id)) {
                    stop_motion(&mut unit.complex);
                }
                true
            }
            _ => false,
        }
    }
}

/// PMST belongs to the unit generation that began the step, even when
/// movement or a roll note changes the live unit before collision handling.
#[cfg(not(test))]
#[derive(Clone, Copy)]
pub(super) struct StepOrigin {
    key: Option<crate::ids::UnitId>,
    kind: Kind,
    work: Option<ModelWork>,
    action: u32,
}

#[cfg(not(test))]
type StepResult = Option<std::ops::ControlFlow<super::super::pm_note::PmStepOut, (StepStart, StepOrigin)>>;

#[cfg(not(test))]
struct CarrierStep {
    follow: bool,
    animal: bool,
}

#[cfg(not(test))]
impl StepOrigin {
    fn aircraft(self) -> Option<CarrierStep> {
        if !matches!(self.kind, Kind::Airplane | Kind::AirAnimal) {
            return None;
        }
        let work = self.work.unwrap_or(ModelWork::Advance);
        let follow = match work {
            ModelWork::Advance | ModelWork::Brake => true,
            ModelWork::Turn | ModelWork::Fall => false,
            _ => return None,
        };
        Some(CarrierStep { follow, animal: self.kind == Kind::AirAnimal && work == ModelWork::Advance })
    }

    pub(super) fn finish(self, step: super::super::step::UnitStep<'_>, noting: bool) -> StepResult {
        if !noting || step.key != self.key {
            return None;
        }
        step.note_physics(self.kind as u32, self.action).map(std::ops::ControlFlow::Break)
    }

    pub(super) fn contacts(
        self,
        mut step: super::super::step::UnitStep<'_>,
        tick: EeUnitsPmTick,
        roll: bool,
        noting: bool,
    ) -> StepResult {
        let outcome = step.contacts(roll.then_some(tick.tick_seconds), noting);
        if outcome == AfterMotion::Done && !step.world.has_outputs() {
            return self.finish(step, noting);
        }
        Some(std::ops::ControlFlow::Continue((StepStart::Contacts(tick, outcome), self)))
    }
}

#[cfg(not(test))]
pub(super) enum PhysicsStep {
    First(Kind),
    Class(Kind, StepInputs),
    Collapse { origin: StepOrigin, part: Option<super::super::pm_ground::FallenPart> },
    Flight { origin: StepOrigin, resume: super::super::pm_flight::FlightResume },
    After { origin: StepOrigin, tick: EeUnitsPmTick, roll: bool },
    Push { origin: StepOrigin, tick: EeUnitsPmTick, limit: PushLimit },
    Carrier { origin: StepOrigin, tick: EeUnitsPmTick, flight: AircraftStart },
    Finish { origin: StepOrigin, tick: EeUnitsPmTick, end: MovementEnd },
    Pushed(StepOrigin),
    Record(StepOrigin),
}

#[cfg(not(test))]
impl PhysicsStep {
    pub(super) fn advance(
        self,
        world: &mut crate::World,
        unit: UnitRef,
        recording: &mut Option<std::sync::Arc<crate::app::capture::Recording>>,
    ) -> StepResult {
        use std::ops::ControlFlow;
        let mut step = super::super::step::UnitStep::for_tick(world, unit);
        let (kind, input) = match self {
            Self::First(kind) => (kind, None),
            Self::Class(kind, input) => (kind, Some(input)),
            Self::Collapse { origin, part } => {
                if let Some(next) = part?.commit(step.world) {
                    return Some(ControlFlow::Continue((StepStart::Collapse(next), origin)));
                }
                return origin.finish(step, recording.is_some());
            }
            Self::Flight { resume, origin } => {
                let start = StepStart::Flight(resume.finish(step));
                return Some(ControlFlow::Continue((start, origin)));
            }
            Self::After { origin, tick, roll } => {
                return origin.contacts(step, tick, roll, recording.is_some());
            }
            Self::Push { origin, tick, limit } => {
                let push = step.push_motion(limit, &tick);
                return Some(ControlFlow::Continue((StepStart::Push(tick, push), origin)));
            }
            Self::Carrier { origin, tick, mut flight } => {
                flight.pose = step.carrier_pose(origin.aircraft().expect("aircraft continuation").animal);
                return Some(ControlFlow::Continue((StepStart::Aircraft(tick, flight), origin)));
            }
            Self::Finish { origin, tick, end } => {
                let pose = end.advance(step.world, step.handle?);
                if pose.is_none()
                    && !step.world.has_outputs()
                    && origin.work.is_some_and(|work| work.checks_contacts(origin.kind))
                {
                    return origin.contacts(step, tick, true, recording.is_some());
                }
                return Some(ControlFlow::Continue((StepStart::Finish(tick, pose), origin)));
            }
            Self::Pushed(origin) => {
                if let Some(row) = step.key.and_then(|key| step.world.units_mut().get_mut(key)) {
                    clear_push(&mut row.complex);
                }
                if step.world.has_outputs() {
                    return Some(ControlFlow::Continue((StepStart::Pushed, origin)));
                }
                return origin.finish(step, recording.is_some());
            }
            Self::Record(origin) => return origin.finish(step, recording.is_some()),
        };
        *recording = step.capture.then(|| step.world.shared.recording.clone());
        let work = input.map(|i| i.work(kind));
        let action = input.map_or(0, |i| i.action);
        let origin = StepOrigin { key: step.key, kind, work, action };
        if work.is_some_and(|w| w.finish_in(&mut step)) {
            return origin.finish(step, recording.is_some());
        }
        // Stationary units can reach the collision pass directly.
        // Leave any pending effects free to change the contact list first.
        if work == Some(ModelWork::Contacts) && !step.world.has_outputs() {
            if !ModelWork::Contacts.checks_contacts(kind) {
                return origin.finish(step, recording.is_some());
            }
            let tick = EeUnitsPmTick::from_world(step.world);
            return origin.contacts(step, tick, true, recording.is_some());
        }
        // With no dock callbacks, scale and sample the aircraft in this edit.
        if let Some(air) = origin.aircraft().filter(|_| !step.world.has_outputs()) {
            let route = if air.follow {
                AirRoute::read(
                    super::super::unit_queries::UnitQueries { unit: step.unit(), class: None }.resolve(step.world),
                )
            } else {
                AirRoute::default()
            };
            if !route.may_dock() {
                let tick = EeUnitsPmTick::from_world(step.world);
                let mut flight = AircraftStart::from_route(&route);
                flight.pose = step.carrier_pose(air.animal);
                return Some(ControlFlow::Continue((StepStart::Aircraft(tick, flight), origin)));
            }
        }
        let start = StepStart::prepare(step, kind, action);
        Some(ControlFlow::Continue((start, origin)))
    }

    /// Share launch preparation with the missile sweep. Full steps record
    /// only the unit generation that began the operation. Quiet steps never
    /// leave the arena before sampling PMST, active steps return after callbacks.
    pub(super) fn run(
        mut self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: UnitRef,
        sim_world: &mut crate::World,
    ) {
        use std::ops::ControlFlow;
        let mut recording = None;
        loop {
            let next = owner.update_in(sim_world, |world| self.advance(world, unit, &mut recording));
            match next {
                None => return,
                Some(ControlFlow::Break(note)) => {
                    super::super::pm_note::publish(note, recording.expect("captured step"));
                    return;
                }
                Some(ControlFlow::Continue((start, origin))) => {
                    if let Some(resume) = start.run(owner, unit, origin, recording.as_ref(), sim_world) {
                        self = resume;
                        continue;
                    }
                    if origin.work.is_none() || recording.is_none() {
                        return;
                    }
                    self = Self::Record(origin);
                }
            }
        }
    }
}

/// The kind's `Step0(unit)` alone (EE-SIM's missile sweep).
#[cfg(not(test))]
pub fn missile_step0(
    owner: &dyn crate::world::game_hooks::GameWorld,
    kind: Kind,
    unit: crate::ids::UnitId,
    sim_world: &mut crate::World,
) {
    if let Some(unit) = sim_world.units().key_of(unit) {
        PhysicsStep::First(kind).run(owner, unit.into(), sim_world);
    }
}

/// The twelve physics models in the original's `gPhysicsModels[12]` order. A model is its kind: `EEPhysicsModel` had
/// no other member.
pub(super) const MODELS: [Kind; 12] = [
    Kind::Land,
    Kind::Airplane,
    Kind::Helicopter,
    Kind::Hovercraft,
    Kind::Naval,
    Kind::SubmergedNaval,
    Kind::Projectile,
    Kind::Missile,
    Kind::Building,
    Kind::SeaAnimal,
    Kind::AirAnimal,
    Kind::Spaceship,
];

/// `class->mPhysicsModel->Step(unit)`: the step of the class's model (its kind, the singleton's member).
#[cfg(not(test))]
pub(crate) fn step_of_class_in(
    owner: &dyn crate::world::game_hooks::GameWorld,
    class: Option<UnitClassHandle>,
    unit: impl Into<UnitRef>,
    sim_world: &mut crate::World,
) {
    let unit = unit.into();
    // Most units stand still and touch nothing. They end here, before the full step sets itself up.
    let step = StepInputs::for_class(sim_world, class, unit)
        .filter(|(kind, input)| input.work(*kind) != ModelWork::Done || sim_world.shared.recording.active());
    match step {
        Some((kind, input)) => PhysicsStep::Class(kind, input).run(owner, unit, sim_world),
        None => owner.flush_outputs_in(sim_world),
    }
}

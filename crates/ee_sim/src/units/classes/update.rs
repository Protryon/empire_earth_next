//! The class update sequences preserve the order of physics, animation, combat,
//! resource and class-specific work. Each read copies the current record so that
//! reentrant operations can change the next decision. Missing records fall back
//! to live unit queries. Timer arithmetic uses the original 32-bit widths.

use crate::game_ids::ResourceType;
use crate::ids::{ClassId, FamilyId, UnitHandle};
use crate::unit_ids::EEUnitActionID;
use crate::unit_ids::EEUnitGoalKind;
use crate::units::cu_life::{PulseSample, PulseTint};
use crate::world::unit_fields::TurnOrder;
use ee_base::math::um::indefinite::lrintf;
use ee_data::known;

/// The class behavior selected before any callbacks run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum UpdateSequence {
    Land,
    Naval,
    LandCitizen,
    NavalCitizen,
    BasicPriest,
    Spaceship,
    SubmergedNaval,
    Helicopter,
    Transport,
    LandTransport,
    HelicopterTransport,
    Fortress,
    Landable,
    AirAnimal,
    Building,
    Gate,
    MiningBuilding,
    NavalBuilding,
    SpaceBuilding,
    Ambient,
}

// the original's constants (ee/EEUnitAction.h, ee/EEUnitGoal.h, ee/EEUnitClassIDs.h, ee/EEUCGate.cpp, EEPlayer.h)
/// `kGateOpen`, `kGateClosed`, `kGateStep`
const GATE_OPEN: f32 = 1.0;
const GATE_CLOSED: f32 = 0.0;
const GATE_STEP: f32 = 0.2;

/// Preserve the distinction between an absent mine and a stale mine link
/// (present, but naming no unit).
#[derive(Default)]
pub(super) struct MiningTick {
    pub time: i32,
    pub elapsed: i32,
    pub mine: Option<Option<UnitHandle>>,
}

/// Reads and edits available during one World borrow. No callback can run here.
pub(super) trait TickData {
    /// The completion record can precede another edit.
    fn done(&mut self);
    fn regenerate_power(&mut self);
    fn calamity_camouflage(&self) -> bool;
    type Heal;
    fn prepare_heal(&mut self) -> Self::Heal;
    fn production_pending(&mut self) -> bool;
    fn animal_on_map(&self) -> bool;
    fn physics_model(&self) -> bool;
    fn medic(&self) -> bool;
    fn regenerates(&self) -> bool;
    fn herd(&self) -> bool;
    fn owner(&self) -> u32;
    fn on_map(&self) -> bool;
    fn command(&self) -> EEUnitActionID;
    fn goal_kind(&self) -> Option<EEUnitGoalKind>;
    fn unit_type(&self) -> ClassId;
    fn hit_points(&self) -> i32;
    fn family(&self) -> FamilyId;
    fn built(&self) -> bool;
    fn flight_time(&self) -> i32;
    fn conversion_start(&self) -> u32;
    fn cinematic(&self) -> bool;
    fn tick_ms(&self) -> i32;
    fn physics_order(&self) -> TurnOrder;
    fn physics_action(&self) -> u32;
    fn position_z(&self) -> f32;
    fn class_unarmed(&self) -> bool;
    fn is_priest(&self) -> bool;
    fn stats_power(&self) -> i32;
    fn game_time(&self) -> u32;
    fn graze_time(&self) -> u32;
    fn gather_time_2(&self) -> i32;
    fn grazing_rate(&self) -> (i32, f32);
    fn mining_tick(&self) -> MiningTick;
    fn mine_resource_type(&self) -> ResourceType;
    fn harvest(&mut self, resource: ResourceType);
    fn record_farm_food(&mut self);
    fn gate_opening(&self) -> Option<f32>;
    fn combat_timers(&mut self);
    fn fanaticism_color(&mut self) -> Option<PulseSample>;
    fn apply_palette(&mut self, tint: PulseTint);
    fn clear_conversion_start(&mut self);
    fn set_work_timer(&mut self, time: i32);
    fn set_graze_time(&mut self, time: u32);
    fn set_flight_time(&mut self, time: i32);
    fn set_physics_order(&mut self, order: TurnOrder);
    fn set_parts_rotting(&mut self, time: i32);
    fn last_hit_points(&mut self);
    fn rotting(&mut self) -> i32;
    fn heal_search_timer(&mut self);
    fn resources_rotting(&mut self);
    fn set_open_fraction(&mut self, fraction: f32);
    fn opacity_chain(&mut self, opacity: f32);
}

/// Operations which can reenter the simulation run between borrowed phases.
pub(super) trait UpdateSteps {
    type Heal;
    /// The completion record of a callback.
    fn done(&mut self, sim_world: &crate::World);
    fn goal_queues(&mut self, sim_world: &mut crate::World);
    fn hide_conversion_effects(&mut self, sim_world: &mut crate::World);
    fn release_conversion_effect(&mut self, sim_world: &mut crate::World);
    fn start_production(&mut self, sim_world: &mut crate::World);
    fn goal_work(&mut self, heal: Self::Heal, sim_world: &mut crate::World);
    fn refresh_sound(&mut self, sim_world: &mut crate::World);
    fn turrets(&mut self, sim_world: &mut crate::World);
    fn physics_step(&mut self, sim_world: &mut crate::World);
    fn wheels(&mut self, sim_world: &mut crate::World);
    fn orbitals(&mut self, sim_world: &mut crate::World);
    fn effects(&mut self, sim_world: &mut crate::World);
    fn update_citizen(&mut self, sim_world: &mut crate::World);
    fn update_conversion(&mut self, sim_world: &crate::World);
    fn camouflage_timer(&mut self, sim_world: &mut crate::World);
    fn animate(&mut self, sim_world: &mut crate::World) -> u32;
    fn fire_on_attack_frame(&mut self, steps: u32, frame: u32, sim_world: &mut crate::World);
    fn regenerate(&mut self, sim_world: &mut crate::World);
    fn animal(&mut self, sim_world: &mut crate::World);
    fn update_building(&mut self, sim_world: &mut crate::World);
    fn resource_unit(&mut self, sim_world: &mut crate::World);
    fn next_flight_state(&mut self, sim_world: &crate::World) -> TurnOrder;
    fn update_armed(&mut self, sim_world: &mut crate::World);
    fn deplete_mine(&mut self, mine: Option<UnitHandle>, sim_world: &mut crate::World);
}
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub(super) enum GatePart {
    Gate,
    Carrier,
    Linked,
}
pub(super) fn open_gate(value: f32, mut set: impl FnMut(GatePart, f32)) {
    for part in [GatePart::Gate, GatePart::Carrier, GatePart::Linked] {
        set(part, value);
    }
}

struct Tick<'a, T: TickData> {
    host: &'a mut T,
}

impl<T: TickData> Tick<'_, T> {
    fn herd_or_nature(&self) -> bool {
        self.host.herd() || self.host.owner() == 0
    }

    fn active_flight_time(&self) -> Option<i32> {
        (self.host.command() != EEUnitActionID::kActionIdle).then(|| self.host.flight_time())
    }

    fn building_type_and_standing(&self) -> (ClassId, bool) {
        let kind = self.host.unit_type();
        let standing =
            (self.host.family() == known::family::WALLS || kind == known::unit::B_HOUSE) && self.host.hit_points() > 0;
        (kind, standing)
    }

    fn attack_frame(&mut self, face: bool) -> bool {
        match self.host.command() {
            EEUnitActionID::kActionAttackEnemyUnit
            | EEUnitActionID::kActionAttackLocation
            | EEUnitActionID::kActionWaitForReload => true,
            EEUnitActionID::kActionFaceLocation => face,
            EEUnitActionID::kActionUnitRotting => {
                self.host.rotting();
                false
            }
            _ => false,
        }
    }

    /// the class has a physics model and the unit is on the map
    fn can_step(&mut self) -> bool {
        self.host.physics_model() && self.host.on_map()
    }
}

/// The flight time's count down by the tick (`theTime - tick_time_ms`, at least 0), as 32-bit `long`s.
fn flight_left(time: i32, tick_ms: i32) -> i32 {
    let left = time.wrapping_sub(tick_ms);
    if left < 0 {
        0
    } else {
        left
    }
}

/// Resume only with a fresh unit view. Animation results and flight times
/// deliberately survive callbacks, while records, commands and goals do not.
pub(super) enum Read {
    Begin,
    Step,
    FlightOrder { state: TurnOrder, next: TurnOrder, time: i32, left: i32 },
    Timers,
    Attack(u32),
    AfterPalette(u32, PulseTint),
    Production,
    Medic(u32),
    Regeneration(u32),
    PriestCommand(u32),
    ClearConversion,
    Building,
    Capitol,
    Farm,
    Mine,
    CreditMine,
}

/// Work to perform after releasing the arena, or a completed unit update.
pub(super) enum Action<H> {
    Done,
    Animal,
    Fish,
    Flight(Option<(TurnOrder, i32, i32)>),
    FlightReady,
    Move(bool),
    Animate,
    SamplePalette(u32, PulseSample),
    Attack { steps: u32, fire: bool },
    Production(bool),
    Heal { steps: u32, goal: Option<H> },
    Regenerate { steps: u32, enabled: bool },
    Convert,
    ClearEffects,
    Standing { camouflage: bool },
    Unarmed { step: bool, capitol: bool },
    Capitol,
    Armed,
    Deplete(Option<UnitHandle>),
}

impl<T: TickData> Tick<'_, T> {
    fn flight(&mut self, landable: bool) -> Option<(TurnOrder, i32, i32)> {
        let time = self.active_flight_time()?;
        let left = flight_left(time, self.host.tick_ms());
        if !self.host.cinematic() && (!landable || self.host.owner() != 0) {
            self.host.set_flight_time(left);
        }
        match self.host.command() {
            EEUnitActionID::kActionCircle
            | EEUnitActionID::kActionWaitForLandingClearance
            | EEUnitActionID::kActionCircleAirtrafficController => None,
            _ => Some((self.host.physics_order(), time, left)),
        }
    }

    fn building(&mut self) -> Action<T::Heal> {
        let (unit_type, standing) = self.building_type_and_standing();
        if standing {
            Action::Standing { camouflage: self.host.calamity_camouflage() }
        } else if (self.host.class_unarmed() && !self.host.is_priest()) || unit_type == known::unit::CP_MISSILE_BASE {
            Action::Unarmed {
                step: self.host.physics_action() == 2 && self.can_step(),
                capitol: unit_type == known::unit::B_CAPITOL,
            }
        } else {
            Action::Armed
        }
    }

    fn mine(&mut self) -> Action<T::Heal> {
        if self.host.command() != EEUnitActionID::kActionGatherResource {
            return Action::Done;
        }
        let MiningTick { time, elapsed, mine } = self.host.mining_tick();
        if time > 0 {
            let elapsed = if elapsed == 0 { 1 } else { elapsed };
            self.host.set_work_timer(time.wrapping_sub(elapsed).max(0));
        }
        if time == 0 {
            return mine.map_or(Action::Done, Action::Deplete);
        }
        Action::Done
    }

    fn gate(&mut self) {
        let command = self.host.command();
        if let Some(mut open) = self
            .host
            .gate_opening()
            .filter(|_| matches!(command, EEUnitActionID::kActionOpening | EEUnitActionID::kActionClosing))
        {
            if command == EEUnitActionID::kActionOpening {
                open += GATE_STEP;
                if GATE_OPEN < open {
                    open = GATE_OPEN;
                }
            } else {
                open -= GATE_STEP;
                if GATE_CLOSED > open {
                    open = GATE_CLOSED;
                }
            }
            self.host.set_open_fraction(open);
        }
    }

    fn farm(&mut self) {
        if self.host.unit_type() != known::unit::B_ROBOTIC_FARM
            || self.host.game_time() < self.host.graze_time()
            || !self.host.built()
        {
            return;
        }
        self.host.harvest(ResourceType::FOOD);
        self.host.record_farm_food();
        let time = self.host.game_time();
        let (delay, scale) = self.host.grazing_rate();
        let graze = time.wrapping_add_signed(lrintf(scale * delay as f32));
        self.host.set_graze_time(graze);
    }

    fn start(&mut self, kind: UpdateSequence) -> Action<T::Heal> {
        use UpdateSequence::*;
        match kind {
            Ambient => {
                if self.host.command() == EEUnitActionID::kActionUnitRotting {
                    let time = self.host.rotting();
                    self.host.set_parts_rotting(time);
                }
                Action::Done
            }
            Gate => {
                self.gate();
                self.building()
            }
            Building | MiningBuilding => self.building(),
            Landable | AirAnimal => Action::Flight(self.flight(kind == Landable)),
            Land if self.herd_or_nature() || self.host.animal_on_map() => Action::Animal,
            Naval if self.host.unit_type() == known::unit::RES_FISH => Action::Fish,
            Fortress if self.host.unit_type() == known::unit::B_TELEPORTER => {
                self.host.regenerate_power();
                self.movement(kind)
            }
            _ => self.movement(kind),
        }
    }

    fn movement(&mut self, kind: UpdateSequence) -> Action<T::Heal> {
        use UpdateSequence::*;
        if !matches!(kind, Landable | AirAnimal | NavalBuilding | SpaceBuilding) {
            self.host.last_hit_points();
        }
        Action::Move(self.can_step())
    }

    fn attack(&mut self, kind: UpdateSequence, steps: u32) -> Action<T::Heal> {
        use UpdateSequence::*;
        match kind {
            Landable => match self.host.command() {
                EEUnitActionID::kActionAttackEnemyUnit
                | EEUnitActionID::kActionAttackLocation
                | EEUnitActionID::kActionWaitForReload => return Action::Attack { steps, fire: true },
                EEUnitActionID::kActionUnitRotting => {
                    self.host.rotting();
                }
                EEUnitActionID::kActionFadingOutInSpace => {
                    let z = self.host.position_z();
                    if z < 0.0 {
                        self.host.opacity_chain(1.0f32 - z * -0.16666667f32);
                    }
                }
                _ => {}
            },
            AirAnimal => {
                match self.host.command() {
                    EEUnitActionID::kActionResourcesRotting => self.host.resources_rotting(),
                    EEUnitActionID::kActionUnitRotting => {
                        self.host.rotting();
                    }
                    _ => {}
                }
                return Action::Done;
            }
            Transport | LandTransport | HelicopterTransport | Fortress | NavalCitizen => {
                if self.host.command() == EEUnitActionID::kActionUnitRotting {
                    self.host.rotting();
                }
            }
            _ => {
                let fire = self.attack_frame(kind == Land);
                if kind == LandCitizen && !fire {
                    return Action::Production(self.host.production_pending());
                }
                return Action::Attack { steps, fire };
            }
        }
        Action::Attack { steps, fire: false }
    }
}

impl Read {
    pub(super) fn prepare<T: TickData>(self, kind: UpdateSequence, host: &mut T) -> Action<T::Heal> {
        let t = &mut Tick { host };
        match self {
            Self::Begin => t.start(kind),
            Self::Step => t.movement(kind),
            Self::FlightOrder { state, next, time, left } => {
                if state == TurnOrder::Ahead
                    || next == TurnOrder::Ahead
                    || ((kind != UpdateSequence::Landable || t.host.command() != EEUnitActionID::kActionFaceEnemyUnit)
                        && (time / 1000 > left / 1000 || left / 1000 == 0))
                {
                    t.host.set_physics_order(next);
                }
                Action::FlightReady
            }
            Self::Timers => {
                t.host.combat_timers();
                Action::Animate
            }
            Self::Attack(steps) => {
                if matches!(kind, UpdateSequence::Land | UpdateSequence::Spaceship) {
                    t.host.regenerate_power();
                }
                // Cached or expired tints finish inside the attack borrow.
                // Only the first active pulse needs the catalog lock.
                if kind == UpdateSequence::Land {
                    if let Some(sample) = t.host.fanaticism_color() {
                        return Action::SamplePalette(steps, sample);
                    }
                }
                t.attack(kind, steps)
            }
            Self::AfterPalette(steps, tint) => {
                t.host.apply_palette(tint);
                t.attack(kind, steps)
            }
            Self::Production => Action::Production(t.host.production_pending()),
            Self::Medic(steps) => {
                let goal = if t.host.medic() {
                    t.host.heal_search_timer();
                    (t.host.goal_kind() == Some(EEUnitGoalKind::kGoalHealUnit)).then(|| t.host.prepare_heal())
                } else {
                    None
                };
                Action::Heal { steps, goal }
            }
            Self::Regeneration(steps) => Action::Regenerate { steps, enabled: t.host.regenerates() },
            Self::PriestCommand(steps) => {
                t.host.regenerate_power();
                match t.host.command() {
                    EEUnitActionID::kActionAttackEnemyUnit
                    | EEUnitActionID::kActionAttackLocation
                    | EEUnitActionID::kActionWaitForReload => return Action::Attack { steps, fire: true },
                    EEUnitActionID::kActionConvertEnemyUnit => return Action::Convert,
                    EEUnitActionID::kActionResourcesRotting => return Action::Done,
                    EEUnitActionID::kActionUnitRotting => {
                        t.host.rotting();
                    }
                    _ => {}
                }
                t.clear_conversion()
            }
            Self::ClearConversion => t.clear_conversion(),
            Self::Building => t.building(),
            Self::Capitol => {
                if t.host.stats_power() > 0 {
                    t.host.done();
                    t.host.regenerate_power();
                }
                Action::Capitol
            }
            Self::Farm => {
                t.farm();
                if kind == UpdateSequence::MiningBuilding {
                    t.mine()
                } else {
                    Action::Done
                }
            }
            Self::Mine => t.mine(),
            Self::CreditMine => {
                let resource = t.host.mine_resource_type();
                t.host.harvest(resource);
                let gather = t.host.gather_time_2();
                t.host.set_work_timer(gather);
                Action::Done
            }
        }
    }
}

impl<T: TickData> Tick<'_, T> {
    fn clear_conversion(&mut self) -> Action<T::Heal> {
        if self.host.conversion_start() != 0 {
            self.host.clear_conversion_start();
        }
        Action::ClearEffects
    }
}
impl UpdateSequence {
    fn moved(self, step: bool, host: &mut impl UpdateSteps, sim_world: &mut crate::World) -> Read {
        use UpdateSequence::*;
        if step {
            host.physics_step(sim_world);
            if matches!(self, Land | Naval | BasicPriest | Spaceship) {
                host.turrets(sim_world);
            }
            if self == BasicPriest {
                host.orbitals(sim_world);
            }
        }
        match self {
            SpaceBuilding | NavalBuilding => {
                host.refresh_sound(sim_world);
                return if self == SpaceBuilding { Read::Regeneration(0) } else { Read::Building };
            }
            AirAnimal => {
                host.animate(sim_world);
                host.refresh_sound(sim_world);
                return Read::Attack(0);
            }
            Land => host.wheels(sim_world),
            Naval | Spaceship | Helicopter | Landable => host.orbitals(sim_world),
            _ => {}
        }
        if !matches!(self, Helicopter | Spaceship) {
            host.effects(sim_world);
        }
        if matches!(self, Transport | LandTransport | HelicopterTransport | Fortress | NavalCitizen) {
            self.animate(host, sim_world)
        } else {
            Read::Timers
        }
    }

    fn animate(self, host: &mut impl UpdateSteps, sim_world: &mut crate::World) -> Read {
        host.camouflage_timer(sim_world);
        let steps = host.animate(sim_world);
        host.refresh_sound(sim_world);
        if self == Self::BasicPriest {
            Read::Medic(steps)
        } else {
            Read::Attack(steps)
        }
    }
}

impl<H> Action<H> {
    pub(super) fn run(
        self,
        kind: UpdateSequence,
        frame: u32,
        host: &mut impl UpdateSteps<Heal = H>,
        sim_world: &mut crate::World,
    ) -> Option<Read> {
        use UpdateSequence::*;
        match self {
            Self::Done => {}
            Self::Animal => host.animal(sim_world),
            Self::Fish => host.resource_unit(sim_world),
            Self::Flight(flight) => {
                if let Some((state, time, left)) = flight {
                    let next = host.next_flight_state(sim_world);
                    if state != next {
                        return Some(Read::FlightOrder { state, next, time, left });
                    }
                }
                if kind == Landable {
                    host.goal_queues(sim_world);
                }
                return Some(Read::Step);
            }
            Self::FlightReady => {
                if kind == Landable {
                    host.goal_queues(sim_world);
                }
                return Some(Read::Step);
            }
            Self::Move(step) => return Some(kind.moved(step, host, sim_world)),
            Self::Animate => return Some(kind.animate(host, sim_world)),
            Self::SamplePalette(steps, sample) => return Some(Read::AfterPalette(steps, sample.tint())),
            Self::Attack { steps, fire } => {
                if fire {
                    host.fire_on_attack_frame(steps, frame, sim_world);
                }
                match kind {
                    Land => return Some(Read::Medic(steps)),
                    LandCitizen => return Some(Read::Production),
                    NavalCitizen => host.update_citizen(sim_world),
                    BasicPriest => return Some(Read::ClearConversion),
                    Spaceship | Helicopter | Transport | LandTransport | HelicopterTransport | Fortress => {
                        return Some(Read::Regeneration(steps))
                    }
                    _ => host.done(sim_world),
                }
            }
            Self::Production(pending) => {
                if pending {
                    host.start_production(sim_world);
                }
                host.update_citizen(sim_world);
            }
            Self::Heal { steps, goal } => {
                if let Some(goal) = goal {
                    host.goal_work(goal, sim_world);
                }
                return Some(Read::Regeneration(steps));
            }
            Self::Regenerate { steps, enabled } => {
                if enabled {
                    host.regenerate(sim_world);
                }
                match kind {
                    BasicPriest => {
                        host.done(sim_world);
                        return Some(Read::PriestCommand(steps));
                    }
                    SpaceBuilding => return Some(Read::Building),
                    LandTransport => host.wheels(sim_world),
                    HelicopterTransport => host.orbitals(sim_world),
                    Transport | Fortress => {}
                    _ => host.done(sim_world),
                }
            }
            Self::Convert => host.update_conversion(sim_world),
            Self::ClearEffects => {
                host.release_conversion_effect(sim_world);
                host.hide_conversion_effects(sim_world);
            }
            Self::Standing { camouflage } => {
                if camouflage {
                    host.camouflage_timer(sim_world);
                }
                if kind == MiningBuilding {
                    return Some(Read::Mine);
                }
            }
            Self::Unarmed { step, capitol } => {
                if step {
                    host.physics_step(sim_world);
                }
                if capitol {
                    return Some(Read::Capitol);
                }
                host.update_building(sim_world);
                return Some(Read::Farm);
            }
            Self::Capitol => {
                host.update_building(sim_world);
                return Some(Read::Farm);
            }
            Self::Armed => {
                host.update_armed(sim_world);
                return Some(Read::Farm);
            }
            Self::Deplete(mine) => {
                host.deplete_mine(mine, sim_world);
                return Some(Read::CreditMine);
            }
        }
        None
    }
}

#[cfg(test)]
#[path = "update_tests.rs"]
mod tests;

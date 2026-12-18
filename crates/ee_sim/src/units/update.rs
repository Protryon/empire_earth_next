//! The class update sequences preserve the order of physics, animation, combat,
//! resource and class-specific work. Each read copies the current record so that
//! reentrant operations can change the next decision. Missing records fall back
//! to live unit queries. Timer arithmetic uses the original 32-bit widths.

use crate::units::cu_life::{PulseSample, PulseTint};
use crate::units::physics::lrintf;

use crate::units::store::EeUnitRecord;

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
const ACTION_CIRCLE: u32 = 1008;
const ACTION_WAIT_FOR_LANDING_CLEARANCE: u32 = 1009;
const ACTION_CIRCLE_AIRTRAFFIC_CONTROLLER: u32 = 1022;
const ACTION_ATTACK_ENEMY_UNIT: u32 = 2001;
const ACTION_ATTACK_LOCATION: u32 = 2002;
const ACTION_CONVERT_ENEMY_UNIT: u32 = 2004;
const ACTION_FACE_ENEMY_UNIT: u32 = 2012;
const ACTION_WAIT_FOR_RELOAD: u32 = 2021;
const ACTION_FACE_LOCATION: u32 = 2027;
const ACTION_GATHER_RESOURCE: u32 = 4004;
const ACTION_IDLE: u32 = 5000;
const ACTION_RESOURCES_ROTTING: u32 = 6001;
const ACTION_UNIT_ROTTING: u32 = 6002;
const ACTION_FADING_OUT_IN_SPACE: u32 = 6009;
const ACTION_OPENING: u32 = 15002;
const ACTION_CLOSING: u32 = 15003;
/// `kGoalHealUnit` (ee/EEUnitGoal.h; the twelfth round's 13 was wrong: a land medic never worked its heal goal)
const GOAL_HEAL_UNIT: i32 = 15;
const UNIT_TYPE_HOUSE: u32 = 0x25;
const UNIT_TYPE_CAPITOL: u32 = 0x29;
const UNIT_TYPE_RES_FISH: u32 = 0x13b;
const UNIT_TYPE_CP_MISSILE_BASE: u32 = 0x2ed;
const UNIT_TYPE_TELEPORTER: u32 = 0x313;
const UNIT_TYPE_ROBOTIC_FARM: u32 = 0x33a;
const FAMILY_WALLS: u32 = 0x2c;
const RESOURCE_FOOD: i32 = 2;
/// the flight state 5 (`mCurrentPhysicsOrder`), which the flight state machine enters and leaves at once
const FLIGHT_STATE_5: u32 = 5;
/// `kGateOpen`, `kGateClosed`, `kGateStep`
const GATE_OPEN: f32 = 1.0;
const GATE_CLOSED: f32 = 0.0;
const GATE_STEP: f32 = 0.2;
/// `mTileX` of a unit off the map
const OFF_MAP: i32 = -10000;

/// Preserve the distinction between an absent mine and a stale mine link
/// (present, but resolved to the zero handle).
#[derive(Default)]
pub(super) struct MiningTick {
    pub time: i32,
    pub elapsed: i32,
    pub mine: Option<u64>,
}

/// The completion record can precede another edit or follow a callback.
pub(super) trait Completion {
    fn done(&mut self);
}

/// Reads and edits available during one World borrow. No callback can run here.
pub(super) trait TickData: Completion {
    fn regenerate_power(&mut self);
    fn calamity_camouflage(&self) -> bool;
    type Heal;
    fn prepare_heal(&mut self) -> Self::Heal;
    fn production_pending(&mut self) -> bool;
    #[cfg(not(test))]
    fn record(&self) -> Option<EeUnitRecord>;
    fn recorded_stats(&self, handle: u64) -> Option<crate::units::stats::EeUnitStatsRecord>;
    fn animal_on_map(&self) -> bool;
    fn physics_model(&self) -> bool;
    fn medic(&self) -> bool;
    fn regenerates(&self) -> bool;
    fn herd(&self) -> bool;
    fn owner(&self) -> u32;
    fn tile_x(&self) -> i32;
    fn command(&self) -> u32;
    fn goal_kind(&self) -> i32;
    fn unit_type(&self) -> u32;
    fn hit_points(&self) -> i32;
    fn family(&self) -> u32;
    fn built(&self) -> bool;
    fn flight_time(&self) -> i32;
    fn conversion_start(&self) -> u32;
    fn cinematic(&self) -> bool;
    fn tick_ms(&self) -> i32;
    fn physics_order(&self) -> u32;
    fn physics_action(&self) -> u32;
    fn position_z(&self) -> f32;
    fn class_unarmed(&self) -> bool;
    fn is_priest(&self) -> bool;
    fn stats_power(&self) -> i32;
    fn game_time(&self) -> u32;
    fn graze_time(&self) -> u32;
    fn gather_time_2(&self) -> i32;
    fn grazing_rate(&self, recorded: Option<i32>) -> (i32, f32);
    fn mining_tick(&self) -> MiningTick;
    fn mine_resource_type(&self) -> i32;
    fn harvest(&mut self, resource: i32);
    fn record_farm_food(&mut self);
    fn gate_opening(&self) -> Option<f32>;
    fn combat_timers(&mut self);
    fn fanaticism_color(&mut self) -> Option<PulseSample>;
    fn apply_palette(&mut self, tint: PulseTint);
    fn clear_conversion_start(&mut self);
    fn set_work_timer(&mut self, time: i32);
    fn set_graze_time(&mut self, time: u32);
    fn set_flight_time(&mut self, time: i32);
    fn set_physics_order(&mut self, order: u32);
    fn set_parts_rotting(&mut self, time: i32);
    fn last_hit_points(&mut self);
    fn rotting(&mut self) -> i32;
    fn heal_search_timer(&mut self);
    fn resources_rotting(&mut self);
    fn set_open_fraction(&mut self, fraction: f32);
    fn opacity_chain(&mut self, opacity: f32);
}

/// Operations which can reenter the simulation run between borrowed phases.
pub(super) trait UpdateSteps: Completion {
    type Heal;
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
    fn update_conversion(&mut self);
    fn camouflage_timer(&mut self, sim_world: &mut crate::World);
    fn animate(&mut self, sim_world: &mut crate::World) -> u32;
    fn fire_on_attack_frame(&mut self, steps: u32, frame: u32, sim_world: &mut crate::World);
    fn regenerate(&mut self, sim_world: &mut crate::World);
    fn animal(&mut self, sim_world: &mut crate::World);
    fn update_building(&mut self, sim_world: &mut crate::World);
    fn resource_unit(&mut self, sim_world: &mut crate::World);
    fn next_flight_state(&mut self, sim_world: &crate::World) -> u32;
    fn update_armed(&mut self, sim_world: &mut crate::World);
    fn deplete_mine(&mut self, mine: u64, sim_world: &mut crate::World);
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
    #[cfg(test)]
    record: &'a mut dyn FnMut() -> Option<EeUnitRecord>,
}

impl<T: TickData> Tick<'_, T> {
    fn record(&mut self) -> Option<EeUnitRecord> {
        #[cfg(test)]
        {
            (self.record)()
        }
        #[cfg(not(test))]
        self.host.record()
    }
    fn regenerates(&mut self) -> bool {
        self.record()
            .and_then(|r| self.host.recorded_stats(r.stats))
            .map_or_else(|| self.host.regenerates(), |s| s.regeneration > 0)
    }
    fn owner(&mut self) -> u32 {
        self.record().map_or_else(|| self.host.owner(), |r| r.owner)
    }
    fn tile_x(&mut self) -> i32 {
        self.record().map_or_else(|| self.host.tile_x(), |r| r.tile_x as i32)
    }
    fn command(&mut self) -> u32 {
        self.record().map_or_else(|| self.host.command(), |r| r.command as u32)
    }
    fn goal_kind(&mut self) -> i32 {
        self.record().map_or_else(|| self.host.goal_kind(), |r| r.goal_kind)
    }
    fn unit_type(&mut self) -> u32 {
        self.record().map_or_else(|| self.host.unit_type(), |r| r.unit_type as u32)
    }
    fn hit_points(&mut self) -> i32 {
        self.record().map_or_else(|| self.host.hit_points(), |r| r.hit_points as i32)
    }
    fn family(&mut self) -> u32 {
        self.record().map_or_else(|| self.host.family(), |r| r.family as u32)
    }
    fn built(&mut self) -> bool {
        self.record().map_or_else(|| self.host.built(), |r| r.built != 0)
    }
    fn flight_time(&mut self) -> i32 {
        self.record().map_or_else(|| self.host.flight_time(), |r| r.flight_time as i32)
    }
    fn stats_power(&mut self) -> i32 {
        self.record()
            .and_then(|r| self.host.recorded_stats(r.stats))
            .map_or_else(|| self.host.stats_power(), |s| s.power as i32)
    }
    fn gather_time_2(&mut self) -> i32 {
        self.record()
            .and_then(|r| self.host.recorded_stats(r.stats))
            .map_or_else(|| self.host.gather_time_2(), |s| s.gather_times[2] as i32)
    }
    fn grazing_rate(&mut self) -> (i32, f32) {
        let recorded = self.record().and_then(|r| self.host.recorded_stats(r.stats)).map(|s| s.gather_times[6] as i32);
        self.host.grazing_rate(recorded)
    }

    // Only combine adjacent reads from a live record.
    fn herd_or_nature(&mut self) -> bool {
        match self.record() {
            Some(r) => r.herd != 0 || r.owner == 0,
            None => self.host.herd() || self.owner() == 0,
        }
    }

    fn active_flight_time(&mut self) -> Option<i32> {
        match self.record() {
            Some(r) => (r.command as u32 != ACTION_IDLE).then_some(r.flight_time as i32),
            None => (self.host.command() != ACTION_IDLE).then(|| self.flight_time()),
        }
    }

    fn building_type_and_standing(&mut self) -> (u32, bool) {
        match self.record() {
            Some(r) => (
                r.unit_type as u32,
                (r.family as u32 == FAMILY_WALLS || r.unit_type as u32 == UNIT_TYPE_HOUSE) && r.hit_points > 0,
            ),
            None => {
                let kind = self.host.unit_type();
                let standing = (self.family() == FAMILY_WALLS || kind == UNIT_TYPE_HOUSE) && self.hit_points() > 0;
                (kind, standing)
            }
        }
    }

    fn attack_frame(&mut self, face: bool) -> bool {
        match self.command() {
            ACTION_ATTACK_ENEMY_UNIT | ACTION_ATTACK_LOCATION | ACTION_WAIT_FOR_RELOAD => true,
            ACTION_FACE_LOCATION => face,
            ACTION_UNIT_ROTTING => {
                self.host.rotting();
                false
            }
            _ => false,
        }
    }

    /// the class has a physics model and the unit is on the map
    fn can_step(&mut self) -> bool {
        self.host.physics_model() && self.tile_x() != OFF_MAP
    }
}

/// The flight time's count down by the tick (`theTime - mTickTimeMs`, at least 0), as 32-bit `long`s.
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
    FlightOrder { state: u32, next: u32, time: i32, left: i32 },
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
    Flight(Option<(u32, i32, i32)>),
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
    Deplete(u64),
}

impl<T: TickData> Tick<'_, T> {
    fn flight(&mut self, landable: bool) -> Option<(u32, i32, i32)> {
        let time = self.active_flight_time()?;
        let left = flight_left(time, self.host.tick_ms());
        if !self.host.cinematic() && (!landable || self.owner() != 0) {
            self.host.set_flight_time(left);
        }
        match self.command() {
            ACTION_CIRCLE | ACTION_WAIT_FOR_LANDING_CLEARANCE | ACTION_CIRCLE_AIRTRAFFIC_CONTROLLER => None,
            _ => Some((self.host.physics_order(), time, left)),
        }
    }

    fn building(&mut self) -> Action<T::Heal> {
        let (unit_type, standing) = self.building_type_and_standing();
        if standing {
            Action::Standing { camouflage: self.host.calamity_camouflage() }
        } else if (self.host.class_unarmed() && !self.host.is_priest()) || unit_type == UNIT_TYPE_CP_MISSILE_BASE {
            Action::Unarmed {
                step: self.host.physics_action() == 2 && self.can_step(),
                capitol: unit_type == UNIT_TYPE_CAPITOL,
            }
        } else {
            Action::Armed
        }
    }

    fn mine(&mut self) -> Action<T::Heal> {
        if self.command() != ACTION_GATHER_RESOURCE {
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
        let command = self.command();
        if let Some(mut open) = self.host.gate_opening().filter(|_| matches!(command, ACTION_OPENING | ACTION_CLOSING))
        {
            if command == ACTION_OPENING {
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
        if self.unit_type() != UNIT_TYPE_ROBOTIC_FARM || self.host.game_time() < self.host.graze_time() || !self.built()
        {
            return;
        }
        self.host.harvest(RESOURCE_FOOD);
        self.host.record_farm_food();
        let time = self.host.game_time();
        let (delay, scale) = self.grazing_rate();
        let graze = time.wrapping_add_signed(lrintf(scale * delay as f32));
        self.host.set_graze_time(graze);
    }

    fn start(&mut self, kind: UpdateSequence) -> Action<T::Heal> {
        use UpdateSequence::*;
        match kind {
            Ambient => {
                if self.command() == ACTION_UNIT_ROTTING {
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
            Naval if self.unit_type() == UNIT_TYPE_RES_FISH => Action::Fish,
            Fortress if self.unit_type() == UNIT_TYPE_TELEPORTER => {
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
            Landable => match self.command() {
                ACTION_ATTACK_ENEMY_UNIT | ACTION_ATTACK_LOCATION | ACTION_WAIT_FOR_RELOAD => {
                    return Action::Attack { steps, fire: true }
                }
                ACTION_UNIT_ROTTING => {
                    self.host.rotting();
                }
                ACTION_FADING_OUT_IN_SPACE => {
                    let z = self.host.position_z();
                    if z < 0.0 {
                        self.host.opacity_chain(1.0f32 - z * -0.16666667f32);
                    }
                }
                _ => {}
            },
            AirAnimal => {
                match self.command() {
                    ACTION_RESOURCES_ROTTING => self.host.resources_rotting(),
                    ACTION_UNIT_ROTTING => {
                        self.host.rotting();
                    }
                    _ => {}
                }
                return Action::Done;
            }
            Transport | LandTransport | HelicopterTransport | Fortress | NavalCitizen => {
                if self.command() == ACTION_UNIT_ROTTING {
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
    pub(super) fn prepare<T: TickData>(
        self,
        kind: UpdateSequence,
        host: &mut T,
        #[cfg(test)] record: &mut dyn FnMut() -> Option<EeUnitRecord>,
    ) -> Action<T::Heal> {
        let mut tick = Tick {
            host,
            #[cfg(test)]
            record,
        };
        let t = &mut tick;
        match self {
            Self::Begin => t.start(kind),
            Self::Step => t.movement(kind),
            Self::FlightOrder { state, next, time, left } => {
                if state == FLIGHT_STATE_5
                    || next == FLIGHT_STATE_5
                    || ((kind != UpdateSequence::Landable || t.command() != ACTION_FACE_ENEMY_UNIT)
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
                    (t.goal_kind() == GOAL_HEAL_UNIT).then(|| t.host.prepare_heal())
                } else {
                    None
                };
                Action::Heal { steps, goal }
            }
            Self::Regeneration(steps) => Action::Regenerate { steps, enabled: t.regenerates() },
            Self::PriestCommand(steps) => {
                t.host.regenerate_power();
                match t.command() {
                    ACTION_ATTACK_ENEMY_UNIT | ACTION_ATTACK_LOCATION | ACTION_WAIT_FOR_RELOAD => {
                        return Action::Attack { steps, fire: true }
                    }
                    ACTION_CONVERT_ENEMY_UNIT => return Action::Convert,
                    ACTION_RESOURCES_ROTTING => return Action::Done,
                    ACTION_UNIT_ROTTING => {
                        t.host.rotting();
                    }
                    _ => {}
                }
                t.clear_conversion()
            }
            Self::ClearConversion => t.clear_conversion(),
            Self::Building => t.building(),
            Self::Capitol => {
                if t.stats_power() > 0 {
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
                let gather = t.gather_time_2();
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
                    _ => host.done(),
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
                        host.done();
                        return Some(Read::PriestCommand(steps));
                    }
                    SpaceBuilding => return Some(Read::Building),
                    LandTransport => host.wheels(sim_world),
                    HelicopterTransport => host.orbitals(sim_world),
                    Transport | Fortress => {}
                    _ => host.done(),
                }
            }
            Self::Convert => host.update_conversion(),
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
mod tests {
    use super::*;

    /// A host with explicit input fields. Its operations append to the trace (the animation answers 77, the
    /// rotting 1234, the next flight state `next_state`).
    #[derive(Default)]
    struct Mock {
        phases: usize,
        palette: Option<PulseSample>,
        animal_on_map: bool,
        physics_model: bool,
        medic: bool,
        regenerates: bool,
        herd: bool,
        owner: u32,
        tile_x: i32,
        command: u32,
        goal_kind: i32,
        unit_type: u32,
        hit_points: i32,
        family: u32,
        built: bool,
        flight_time: i32,
        conversion_start: u32,
        cinematic: bool,
        tick_ms: i32,
        physics_order: u32,
        physics_action: u32,
        position_z: f32,
        calamity_camouflage: bool,
        class_unarmed: bool,
        is_priest: bool,
        stats_power: i32,
        game_time: u32,
        graze_time: u32,
        gather_time_2: i32,
        gather_time_6: i32,
        work_time_factor: f32,
        work_timer: i32,
        mine: bool,
        mine_resource_type: i32,
        after_depletion: Option<(u32, i32)>,
        after_credit: Option<i32>,
        credited_owner: Option<u32>,
        first_part: bool,
        has_next_part: bool,
        open_fraction: f32,

        log: Vec<(i32, i64, i64)>,
        /// a command the animation switches to (the record's, read after it)
        after_animate: Option<u32>,
        queued: bool,
        started: bool,
        next_state: u32,
    }

    const TRACE_LAST_HIT_POINTS: i32 = 20;
    const TRACE_PHYSICS_STEP: i32 = 21;
    const TRACE_TURRETS: i32 = 22;
    const TRACE_RELOAD_TIMER: i32 = 26;
    const TRACE_TARGET_SEARCH_TIMER: i32 = 27;
    const TRACE_REFRESH_SOUND: i32 = 30;
    const TRACE_REGENERATE_POWER: i32 = 31;
    const TRACE_ROTTING: i32 = 34;
    const TRACE_GOAL_WORK: i32 = 36;
    const TRACE_DONE: i32 = 38;
    const TRACE_CONTINUE_PRODUCTION: i32 = 41;
    const TRACE_CLEAR_CONVERSION_START: i32 = 44;
    const TRACE_RELEASE_CONVERSION_EFFECT: i32 = 45;
    const TRACE_HIDE_CONVERSION_EFFECTS: i32 = 46;
    const TRACE_SET_FLIGHT_TIME: i32 = 48;
    const TRACE_SET_PHYSICS_ORDER: i32 = 50;
    const TRACE_GOAL_QUEUES: i32 = 51;
    const TRACE_OPACITY_CHAIN: i32 = 52;
    const TRACE_SAVED_GROUPS_RESET: i32 = 56;
    const TRACE_SET_GRAZE_TIME: i32 = 57;
    const TRACE_SET_WORK_TIMER: i32 = 59;
    const TRACE_SET_PARTS_ROTTING: i32 = 61;
    const TRACE_WHEELS: i32 = 23;
    const TRACE_ORBITALS: i32 = 24;
    const TRACE_EFFECTS: i32 = 25;
    const TRACE_HEAL_SEARCH_TIMER: i32 = 35;
    const TRACE_RESOURCES_ROTTING: i32 = 47;
    const TRACE_UPDATE_CITIZEN: i32 = 42;
    const TRACE_UPDATE_CONVERSION: i32 = 43;
    const TRACE_CAMOUFLAGE_TIMER: i32 = 28;
    const TRACE_ANIMATE: i32 = 29;
    const TRACE_FANATICISM_COLOR: i32 = 32;
    const TRACE_FIRE_ON_ATTACK_FRAME: i32 = 33;
    const TRACE_REGENERATE: i32 = 37;
    const TRACE_ANIMAL: i32 = 39;
    const TRACE_UPDATE_BUILDING: i32 = 53;
    const TRACE_RESOURCE_UNIT: i32 = 40;
    const TRACE_NEXT_FLIGHT_STATE: i32 = 49;
    const TRACE_UPDATE_ARMED: i32 = 54;
    const TRACE_DEPLETE_MINE: i32 = 60;
    const TRACE_ADD_RESOURCE: i32 = 55;
    const TRACE_SET_OPEN_FRACTION: i32 = 58;
    impl Completion for Mock {
        fn done(&mut self) {
            self.log.push((TRACE_DONE, 0, 0));
        }
    }
    impl TickData for Mock {
        fn regenerate_power(&mut self) {
            self.log.push((TRACE_REGENERATE_POWER, 0, 0));
        }
        fn fanaticism_color(&mut self) -> Option<PulseSample> {
            self.log.push((TRACE_FANATICISM_COLOR, 0, 0));
            self.palette.take()
        }
        fn apply_palette(&mut self, _: PulseTint) {
            self.command = ACTION_ATTACK_LOCATION;
        }
        fn calamity_camouflage(&self) -> bool {
            self.calamity_camouflage
        }
        type Heal = ();
        fn prepare_heal(&mut self) {}
        fn production_pending(&mut self) -> bool {
            self.log.push((TRACE_CONTINUE_PRODUCTION, 0, 0));
            self.queued
        }
        fn recorded_stats(&self, _handle: u64) -> Option<crate::units::stats::EeUnitStatsRecord> {
            None
        }
        fn animal_on_map(&self) -> bool {
            self.animal_on_map
        }
        fn physics_model(&self) -> bool {
            self.physics_model
        }
        fn medic(&self) -> bool {
            self.medic
        }
        fn regenerates(&self) -> bool {
            self.regenerates
        }
        fn herd(&self) -> bool {
            self.herd
        }
        fn owner(&self) -> u32 {
            self.owner
        }
        fn tile_x(&self) -> i32 {
            self.tile_x
        }
        fn command(&self) -> u32 {
            self.command
        }
        fn goal_kind(&self) -> i32 {
            self.goal_kind
        }
        fn unit_type(&self) -> u32 {
            self.unit_type
        }
        fn hit_points(&self) -> i32 {
            self.hit_points
        }
        fn family(&self) -> u32 {
            self.family
        }
        fn built(&self) -> bool {
            self.built
        }
        fn flight_time(&self) -> i32 {
            self.flight_time
        }
        fn conversion_start(&self) -> u32 {
            self.conversion_start
        }
        fn cinematic(&self) -> bool {
            self.cinematic
        }
        fn tick_ms(&self) -> i32 {
            self.tick_ms
        }
        fn physics_order(&self) -> u32 {
            self.physics_order
        }
        fn physics_action(&self) -> u32 {
            self.physics_action
        }
        fn position_z(&self) -> f32 {
            self.position_z
        }
        fn class_unarmed(&self) -> bool {
            self.class_unarmed
        }
        fn is_priest(&self) -> bool {
            self.is_priest
        }
        fn stats_power(&self) -> i32 {
            self.stats_power
        }
        fn game_time(&self) -> u32 {
            self.game_time
        }
        fn graze_time(&self) -> u32 {
            self.graze_time
        }
        fn gather_time_2(&self) -> i32 {
            self.gather_time_2
        }
        fn grazing_rate(&self, recorded: Option<i32>) -> (i32, f32) {
            (recorded.unwrap_or(self.gather_time_6), self.work_time_factor)
        }
        fn mining_tick(&self) -> MiningTick {
            MiningTick { time: self.work_timer, elapsed: self.tick_ms, mine: self.mine.then_some(101) }
        }
        fn harvest(&mut self, resource: i32) {
            self.credited_owner = Some(self.owner);
            self.log.push((TRACE_ADD_RESOURCE, i64::from(resource), 1));
            if let Some(delay) = self.after_credit {
                self.gather_time_2 = delay;
            }
        }
        fn record_farm_food(&mut self) {
            self.log.push((TRACE_SAVED_GROUPS_RESET, 0, 0));
        }
        fn mine_resource_type(&self) -> i32 {
            self.mine_resource_type
        }
        fn gate_opening(&self) -> Option<f32> {
            (self.first_part && self.has_next_part).then_some(self.open_fraction)
        }
        fn combat_timers(&mut self) {
            self.log.push((TRACE_RELOAD_TIMER, 0, 0));
            self.log.push((TRACE_TARGET_SEARCH_TIMER, 0, 0));
        }
        fn clear_conversion_start(&mut self) {
            self.log.push((TRACE_CLEAR_CONVERSION_START, 0, 0));
        }
        fn set_work_timer(&mut self, time: i32) {
            self.log.push((TRACE_SET_WORK_TIMER, i64::from(time), 0));
        }
        fn set_graze_time(&mut self, time: u32) {
            self.log.push((TRACE_SET_GRAZE_TIME, i64::from(time), 0));
        }
        fn set_flight_time(&mut self, time: i32) {
            self.log.push((TRACE_SET_FLIGHT_TIME, i64::from(time), 0));
        }
        fn set_physics_order(&mut self, order: u32) {
            self.log.push((TRACE_SET_PHYSICS_ORDER, i64::from(order), 0));
        }
        fn set_parts_rotting(&mut self, time: i32) {
            self.log.push((TRACE_SET_PARTS_ROTTING, i64::from(time), 0));
        }
        fn last_hit_points(&mut self) {
            self.log.push((TRACE_LAST_HIT_POINTS, 0, 0));
        }
        fn rotting(&mut self) -> i32 {
            self.log.push((TRACE_ROTTING, 0, 0));
            1234
        }
        fn heal_search_timer(&mut self) {
            self.log.push((TRACE_HEAL_SEARCH_TIMER, 0, 0));
        }
        fn resources_rotting(&mut self) {
            self.log.push((TRACE_RESOURCES_ROTTING, 0, 0));
        }
        fn set_open_fraction(&mut self, fraction: f32) {
            self.log.push((TRACE_SET_OPEN_FRACTION, i64::from(fraction.to_bits()), 0));
        }
        fn opacity_chain(&mut self, opacity: f32) {
            self.log.push((TRACE_OPACITY_CHAIN, i64::from(opacity.to_bits()), 0));
        }
    }
    impl UpdateSteps for Mock {
        type Heal = ();
        fn goal_queues(&mut self, _sim_world: &mut crate::World) {
            self.log.push((TRACE_GOAL_QUEUES, 0, 0));
        }
        fn hide_conversion_effects(&mut self, _sim_world: &mut crate::World) {
            self.log.push((TRACE_HIDE_CONVERSION_EFFECTS, 0, 0));
        }
        fn release_conversion_effect(&mut self, _sim_world: &mut crate::World) {
            self.log.push((TRACE_RELEASE_CONVERSION_EFFECT, 0, 0));
        }
        fn start_production(&mut self, _sim_world: &mut crate::World) {
            self.started = true;
        }
        fn goal_work(&mut self, (): (), _sim_world: &mut crate::World) {
            self.log.push((TRACE_GOAL_WORK, 0, 0));
        }
        fn refresh_sound(&mut self, _sim_world: &mut crate::World) {
            self.log.push((TRACE_REFRESH_SOUND, 0, 0));
        }
        fn turrets(&mut self, _sim_world: &mut crate::World) {
            self.log.push((TRACE_TURRETS, 0, 0));
        }
        fn physics_step(&mut self, _sim_world: &mut crate::World) {
            self.log.push((TRACE_PHYSICS_STEP, 0, 0));
        }
        fn wheels(&mut self, _sim_world: &mut crate::World) {
            self.log.push((TRACE_WHEELS, 0, 0));
        }
        fn orbitals(&mut self, _sim_world: &mut crate::World) {
            self.log.push((TRACE_ORBITALS, 0, 0));
        }
        fn effects(&mut self, _sim_world: &mut crate::World) {
            self.log.push((TRACE_EFFECTS, 0, 0));
        }
        fn update_citizen(&mut self, _sim_world: &mut crate::World) {
            self.log.push((TRACE_UPDATE_CITIZEN, 0, 0));
        }
        fn update_conversion(&mut self) {
            self.log.push((TRACE_UPDATE_CONVERSION, 0, 0));
        }
        fn camouflage_timer(&mut self, _sim_world: &mut crate::World) {
            self.log.push((TRACE_CAMOUFLAGE_TIMER, 0, 0));
        }
        fn animate(&mut self, _sim_world: &mut crate::World) -> u32 {
            self.log.push((TRACE_ANIMATE, 0, 0));
            if let Some(c) = self.after_animate {
                self.command = c;
            }
            77
        }
        fn fire_on_attack_frame(&mut self, steps: u32, frame: u32, _sim_world: &mut crate::World) {
            self.queued = true;
            self.log.push((TRACE_FIRE_ON_ATTACK_FRAME, i64::from(steps as i32), i64::from(frame)));
        }
        fn regenerate(&mut self, _sim_world: &mut crate::World) {
            self.log.push((TRACE_REGENERATE, 0, 0));
        }
        fn animal(&mut self, _sim_world: &mut crate::World) {
            self.log.push((TRACE_ANIMAL, 0, 0));
        }
        fn update_building(&mut self, _sim_world: &mut crate::World) {
            self.log.push((TRACE_UPDATE_BUILDING, 0, 0));
        }
        fn resource_unit(&mut self, _sim_world: &mut crate::World) {
            self.log.push((TRACE_RESOURCE_UNIT, 0, 0));
        }
        fn next_flight_state(&mut self, _sim_world: &crate::World) -> u32 {
            self.log.push((TRACE_NEXT_FLIGHT_STATE, 0, 0));
            self.next_state
        }
        fn update_armed(&mut self, _sim_world: &mut crate::World) {
            self.log.push((TRACE_UPDATE_ARMED, 0, 0));
        }
        fn deplete_mine(&mut self, mine: u64, _sim_world: &mut crate::World) {
            assert_eq!(mine, 101);
            self.log.push((TRACE_DEPLETE_MINE, 0, 0));
            if let Some((owner, resource)) = self.after_depletion {
                self.owner = owner;
                self.mine_resource_type = resource;
            }
        }
    }
    #[test]
    fn open_fraction_sets_the_unit_and_its_links() {
        let mut touched = Vec::new();
        open_gate(0.2, |part, value| touched.push((part, value)));
        assert_eq!(touched, [(GatePart::Gate, 0.2), (GatePart::Carrier, 0.2), (GatePart::Linked, 0.2)]);
    }

    fn ops(m: &Mock) -> Vec<i32> {
        m.log.iter().map(|l| l.0).collect()
    }

    impl UpdateSequence {
        fn run(
            self,
            frame: u32,
            host: &mut Mock,
            record: &mut dyn FnMut() -> Option<EeUnitRecord>,
            sim_world: &mut crate::World,
        ) {
            let mut read = Some(Read::Begin);
            while let Some(phase) = read {
                host.phases += 1;
                read = phase.prepare(self, host, record).run(self, frame, host, sim_world);
            }
        }
    }

    fn run(kind: UpdateSequence, m: &mut Mock, sim_world: &mut crate::World) {
        kind.run(9, m, &mut || None, sim_world);
    }

    fn soldier() -> Mock {
        Mock { owner: 2, physics_model: true, ..Default::default() }
    }

    #[test]
    fn only_a_fresh_palette_suspends_the_attack_and_preserves_the_animation_steps() {
        let sim_world = &mut crate::World::new();
        let mut cached = soldier();
        run(UpdateSequence::Land, &mut cached, sim_world);
        let mut world = crate::World::new();
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.complex.mCloaked = 10;
        let (_, handle) = world.units_mut().insert(unit, true);
        world.fanaticism_colors.time = u32::MAX;
        let mut fresh = soldier();
        fresh.palette = PulseSample::live(crate::units::step::UnitStep::for_tick(&mut world, handle));
        run(UpdateSequence::Land, &mut fresh, sim_world);
        assert_eq!(fresh.phases, cached.phases + 1);
        assert_eq!(ops(&fresh).iter().filter(|&&op| op == TRACE_REGENERATE_POWER).count(), 1);
        assert_eq!(ops(&fresh).iter().filter(|&&op| op == TRACE_FANATICISM_COLOR).count(), 1);
        assert!(fresh.log.contains(&(TRACE_FIRE_ON_ATTACK_FRAME, 77, 9)));
    }

    #[test]
    fn attacks_use_the_unsigned_frame_from_before_animation() {
        let sim_world = &mut crate::World::new();
        let mut m = soldier();
        m.after_animate = Some(ACTION_ATTACK_LOCATION);
        UpdateSequence::Land.run(u32::MAX, &mut m, &mut || None, sim_world);
        assert!(m.log.contains(&(TRACE_FIRE_ON_ATTACK_FRAME, 77, i64::from(u32::MAX))));
    }

    #[test]
    fn a_land_unit_runs_its_leaves_in_order() {
        let sim_world = &mut crate::World::new();
        let mut m = soldier();
        run(UpdateSequence::Land, &mut m, sim_world);
        assert_eq!(
            ops(&m),
            vec![
                TRACE_LAST_HIT_POINTS,
                TRACE_PHYSICS_STEP,
                TRACE_TURRETS,
                TRACE_WHEELS,
                TRACE_EFFECTS,
                TRACE_RELOAD_TIMER,
                TRACE_TARGET_SEARCH_TIMER,
                TRACE_CAMOUFLAGE_TIMER,
                TRACE_ANIMATE,
                TRACE_REFRESH_SOUND,
                TRACE_REGENERATE_POWER,
                TRACE_FANATICISM_COLOR,
                TRACE_DONE,
            ]
        );
    }

    #[test]
    fn the_command_after_the_animation_picks_the_attack_frame() {
        let sim_world = &mut crate::World::new();
        let mut m = soldier();
        m.after_animate = Some(ACTION_FACE_LOCATION);
        run(UpdateSequence::Land, &mut m, sim_world);
        assert!(m.log.contains(&(TRACE_FIRE_ON_ATTACK_FRAME, 77, 9)));
        // the naval class does not fire on facing
        let mut m = soldier();
        m.after_animate = Some(ACTION_FACE_LOCATION);
        run(UpdateSequence::Naval, &mut m, sim_world);
        assert!(!ops(&m).contains(&TRACE_FIRE_ON_ATTACK_FRAME));
        let mut m = soldier();
        m.after_animate = Some(ACTION_UNIT_ROTTING);
        run(UpdateSequence::Naval, &mut m, sim_world);
        assert_eq!(ops(&m)[ops(&m).len() - 2], TRACE_ROTTING);
    }

    #[test]
    fn animals_medics_and_the_off_map() {
        let sim_world = &mut crate::World::new();
        // a herd member, nature's unit, a map animal: the animal update only
        for (herd, owner, animal) in [(true, 2, false), (false, 0, false), (false, 2, true)] {
            let mut m = soldier();
            m.herd = herd;
            m.owner = owner;
            m.animal_on_map = animal;
            run(UpdateSequence::Land, &mut m, sim_world);
            assert_eq!(ops(&m), vec![TRACE_ANIMAL]);
        }
        // off the map: no step; a medic healing: the search and the work; regeneration
        let mut m = soldier();
        m.tile_x = OFF_MAP;
        m.medic = true;
        m.goal_kind = 15; // kGoalHealUnit
        m.regenerates = true;
        run(UpdateSequence::Land, &mut m, sim_world);
        let o = ops(&m);
        assert!(!o.contains(&TRACE_PHYSICS_STEP));
        assert_eq!(
            o[o.len() - 4..].to_vec(),
            vec![TRACE_HEAL_SEARCH_TIMER, TRACE_GOAL_WORK, TRACE_REGENERATE, TRACE_DONE]
        );
        // a fish
        let mut m = soldier();
        m.unit_type = UNIT_TYPE_RES_FISH;
        run(UpdateSequence::Naval, &mut m, sim_world);
        assert_eq!(ops(&m), vec![TRACE_RESOURCE_UNIT]);
    }

    #[test]
    fn the_record_answers_the_store_fields() {
        let sim_world = &mut crate::World::new();
        let mut m = soldier();
        // the record says: in a herd
        let rec = EeUnitRecord { herd: 1, owner: 2, ..Default::default() };
        UpdateSequence::Land.run(9, &mut m, &mut || Some(rec), sim_world);
        assert_eq!(ops(&m), vec![TRACE_ANIMAL]);
        // a wall's family and hit points from the record
        let mut m = soldier();
        let rec = EeUnitRecord { family: i64::from(FAMILY_WALLS), hit_points: 5, ..Default::default() };
        UpdateSequence::Building.run(9, &mut m, &mut || Some(rec), sim_world);
        assert!(m.log.is_empty());
    }

    #[test]
    fn citizen_resamples_production_only_after_a_firing_callback() {
        let sim_world = &mut crate::World::new();
        let mut idle = soldier();
        idle.command = ACTION_UNIT_ROTTING;
        run(UpdateSequence::LandCitizen, &mut idle, sim_world);
        assert!(!idle.started);
        let mut firing = soldier();
        firing.command = ACTION_ATTACK_LOCATION;
        run(UpdateSequence::LandCitizen, &mut firing, sim_world);
        assert!(firing.started);
        assert_eq!(firing.phases, idle.phases + 1);
    }

    #[test]
    fn citizens_and_transports() {
        let sim_world = &mut crate::World::new();
        let mut m = soldier();
        m.after_animate = Some(ACTION_ATTACK_LOCATION);
        run(UpdateSequence::LandCitizen, &mut m, sim_world);
        assert_eq!(
            ops(&m),
            vec![
                TRACE_LAST_HIT_POINTS,
                TRACE_PHYSICS_STEP,
                TRACE_EFFECTS,
                TRACE_RELOAD_TIMER,
                TRACE_TARGET_SEARCH_TIMER,
                TRACE_CAMOUFLAGE_TIMER,
                TRACE_ANIMATE,
                TRACE_REFRESH_SOUND,
                TRACE_FIRE_ON_ATTACK_FRAME,
                TRACE_CONTINUE_PRODUCTION,
                TRACE_UPDATE_CITIZEN,
            ]
        );
        // a naval citizen never fires; it rots
        let mut m = soldier();
        m.command = ACTION_ATTACK_ENEMY_UNIT;
        run(UpdateSequence::NavalCitizen, &mut m, sim_world);
        assert!(!ops(&m).contains(&TRACE_FIRE_ON_ATTACK_FRAME));
        assert_eq!(*ops(&m).last().unwrap(), TRACE_UPDATE_CITIZEN);
        // the transports: the land one's wheels, the helicopter's orbitals, the fortress's teleporter power and no
        // wheels
        let mut m = soldier();
        m.regenerates = true;
        run(UpdateSequence::LandTransport, &mut m, sim_world);
        let o = ops(&m);
        assert_eq!(o[o.len() - 2..].to_vec(), vec![TRACE_REGENERATE, TRACE_WHEELS]);
        let mut m = soldier();
        run(UpdateSequence::HelicopterTransport, &mut m, sim_world);
        assert_eq!(*ops(&m).last().unwrap(), TRACE_ORBITALS);
        let mut m = soldier();
        m.unit_type = UNIT_TYPE_TELEPORTER;
        run(UpdateSequence::Fortress, &mut m, sim_world);
        let o = ops(&m);
        assert_eq!(o[0], TRACE_REGENERATE_POWER);
        assert!(!o.contains(&TRACE_WHEELS));
    }

    #[test]
    fn teleporter_power_and_health_sample_share_the_fortress_opening() {
        let mut host = soldier();
        host.unit_type = UNIT_TYPE_TELEPORTER;
        let movement = Read::Begin.prepare(UpdateSequence::Fortress, &mut host, &mut || None);
        assert_eq!(ops(&host), [TRACE_REGENERATE_POWER, TRACE_LAST_HIT_POINTS]);
        assert!(matches!(movement, Action::Move(true)));
    }

    #[test]
    fn a_priest_converts_or_clears_its_conversion() {
        let sim_world = &mut crate::World::new();
        let mut m = soldier();
        m.command = ACTION_CONVERT_ENEMY_UNIT;
        run(UpdateSequence::BasicPriest, &mut m, sim_world);
        let o = ops(&m);
        assert_eq!(o[1..4].to_vec(), vec![TRACE_PHYSICS_STEP, TRACE_TURRETS, TRACE_ORBITALS]);
        assert_eq!(o[o.len() - 3..].to_vec(), vec![TRACE_DONE, TRACE_REGENERATE_POWER, TRACE_UPDATE_CONVERSION]);
        // the resources rotting: nothing after the power
        let mut m = soldier();
        m.command = ACTION_RESOURCES_ROTTING;
        run(UpdateSequence::BasicPriest, &mut m, sim_world);
        assert_eq!(*ops(&m).last().unwrap(), TRACE_REGENERATE_POWER);
        // otherwise: the start time cleared only when set, then the effects
        let mut m = soldier();
        m.conversion_start = 5;
        run(UpdateSequence::BasicPriest, &mut m, sim_world);
        let o = ops(&m);
        assert_eq!(
            o[o.len() - 3..].to_vec(),
            vec![TRACE_CLEAR_CONVERSION_START, TRACE_RELEASE_CONVERSION_EFFECT, TRACE_HIDE_CONVERSION_EFFECTS]
        );
        let mut m = soldier();
        run(UpdateSequence::BasicPriest, &mut m, sim_world);
        assert!(!ops(&m).contains(&TRACE_CLEAR_CONVERSION_START));
    }

    #[test]
    fn a_priest_resolves_conversion_cleanup_only_after_firing() {
        let sim_world = &mut crate::World::new();
        let mut host = soldier();
        host.command = ACTION_ATTACK_LOCATION;
        let kind = UpdateSequence::BasicPriest;
        let fire = Read::PriestCommand(77).prepare(kind, &mut host, &mut || None);
        assert_eq!(ops(&host), [TRACE_REGENERATE_POWER]);
        host.log.clear();
        let next = fire.run(kind, 9, &mut host, sim_world).unwrap();
        assert_eq!(ops(&host), [TRACE_FIRE_ON_ATTACK_FRAME]);
        // The callback may have installed a conversion while the arena was free.
        host.conversion_start = 3;
        let cleanup = next.prepare(kind, &mut host, &mut || None);
        assert_eq!(ops(&host), [TRACE_FIRE_ON_ATTACK_FRAME, TRACE_CLEAR_CONVERSION_START]);
        assert!(cleanup.run(kind, 9, &mut host, sim_world).is_none());
        assert_eq!(&ops(&host)[2..], &[TRACE_RELEASE_CONVERSION_EFFECT, TRACE_HIDE_CONVERSION_EFFECTS]);
    }

    #[test]
    fn the_flight_time_and_state() {
        let sim_world = &mut crate::World::new();
        assert_eq!(flight_left(500, 30), 470);
        assert_eq!(flight_left(10, 30), 0);
        assert_eq!(flight_left(i32::MIN, 1), i32::MAX);
        // a flying plane: the time written, the state changed when a second was crossed
        let flying = |time: i32, state: u32, next: u32| {
            let mut m = soldier();
            m.command = 1001;
            m.flight_time = time;
            m.tick_ms = 100;
            m.physics_order = state;
            m.next_state = next;
            m
        };
        let mut m = flying(2050, 1, 2);
        run(UpdateSequence::Landable, &mut m, sim_world);
        assert_eq!(m.log[0], (TRACE_SET_FLIGHT_TIME, 1950, 0));
        assert!(m.log.contains(&(TRACE_SET_PHYSICS_ORDER, 2, 0)));
        // the same second: no change
        let mut m = flying(2550, 1, 2);
        run(UpdateSequence::Landable, &mut m, sim_world);
        assert!(!ops(&m).contains(&TRACE_SET_PHYSICS_ORDER));
        // the last second: a change
        let mut m = flying(550, 1, 2);
        run(UpdateSequence::Landable, &mut m, sim_world);
        assert!(m.log.contains(&(TRACE_SET_PHYSICS_ORDER, 2, 0)));
        // state 5 to another state at once, and to state 5 at once
        let mut m = flying(2550, 5, 3);
        run(UpdateSequence::Landable, &mut m, sim_world);
        assert!(m.log.contains(&(TRACE_SET_PHYSICS_ORDER, 3, 0)));
        let mut m = flying(2550, 3, 5);
        run(UpdateSequence::Landable, &mut m, sim_world);
        assert!(m.log.contains(&(TRACE_SET_PHYSICS_ORDER, 5, 0)));
        // facing an enemy holds the landable's state, not the air animal's
        let mut m = flying(2050, 1, 2);
        m.command = ACTION_FACE_ENEMY_UNIT;
        run(UpdateSequence::Landable, &mut m, sim_world);
        assert!(!ops(&m).contains(&TRACE_SET_PHYSICS_ORDER));
        let mut m = flying(2050, 1, 2);
        m.command = ACTION_FACE_ENEMY_UNIT;
        run(UpdateSequence::AirAnimal, &mut m, sim_world);
        assert!(ops(&m).contains(&TRACE_SET_PHYSICS_ORDER));
        // circling: no state asked; nature's landable keeps its time, the air animal does not; idle: nothing
        let mut m = flying(2050, 1, 2);
        m.command = ACTION_CIRCLE;
        run(UpdateSequence::Landable, &mut m, sim_world);
        assert!(!ops(&m).contains(&TRACE_NEXT_FLIGHT_STATE));
        let mut m = flying(2050, 1, 2);
        m.owner = 0;
        run(UpdateSequence::Landable, &mut m, sim_world);
        assert!(!ops(&m).contains(&TRACE_SET_FLIGHT_TIME));
        let mut m = flying(2050, 1, 2);
        m.owner = 0;
        run(UpdateSequence::AirAnimal, &mut m, sim_world);
        assert!(ops(&m).contains(&TRACE_SET_FLIGHT_TIME));
        let mut m = flying(2050, 1, 2);
        m.cinematic = true;
        m.command = ACTION_IDLE;
        run(UpdateSequence::Landable, &mut m, sim_world);
        assert_eq!(ops(&m)[0], TRACE_GOAL_QUEUES);
    }

    #[test]
    fn fading_out_in_space() {
        let sim_world = &mut crate::World::new();
        let mut fade = |z: f32| {
            let mut m = soldier();
            m.command = ACTION_FADING_OUT_IN_SPACE;
            m.position_z = z;
            run(UpdateSequence::Landable, &mut m, sim_world);
            let opacity = m.log.iter().find(|l| l.0 == TRACE_OPACITY_CHAIN).map(|l| f32::from_bits(l.1 as u32));
            (opacity, m.phases)
        };
        let (opacity, phases) = fade(-3.0);
        assert_eq!(fade(1.0), (None, phases));
        assert_eq!(fade(0.0), (None, phases));
        assert_eq!(opacity, Some(1.0f32 - -3.0f32 * -0.16666667f32));
        assert_eq!(opacity.unwrap().to_bits(), 0.5f32.to_bits());
    }

    fn building_mock() -> Mock {
        Mock { owner: 2, hit_points: 100, ..Default::default() }
    }

    #[test]
    fn adjacent_fields_share_one_refresh_until_a_host_operation() {
        let mut host = Mock::default();
        let mut reads = 0;
        let mut record = || {
            reads += 1;
            Some(EeUnitRecord {
                owner: 0,
                command: i64::from(ACTION_ATTACK_LOCATION),
                flight_time: 42,
                family: i64::from(FAMILY_WALLS),
                hit_points: 5,
                ..Default::default()
            })
        };
        let mut u = Tick { host: &mut host, record: &mut record };
        assert!(u.herd_or_nature());
        assert_eq!(u.active_flight_time(), Some(42));
        assert!(u.building_type_and_standing().1);
        assert_eq!(reads, 3);

        // On a missing first record the host supplies the command. The second
        // field must use a newly available record, not the host's old time.
        let mut answers = [None, Some(EeUnitRecord { flight_time: 17, ..Default::default() })].into_iter();
        host.command = ACTION_ATTACK_LOCATION;
        let mut record = || answers.next().unwrap();
        let mut u = Tick { host: &mut host, record: &mut record };
        assert_eq!(u.active_flight_time(), Some(17));
    }

    #[test]
    fn buildings() {
        let sim_world = &mut crate::World::new();
        // a standing wall: the camouflage under the calamity only
        let mut m = building_mock();
        m.family = FAMILY_WALLS;
        run(UpdateSequence::Building, &mut m, sim_world);
        assert!(m.log.is_empty());
        m.calamity_camouflage = true;
        run(UpdateSequence::Building, &mut m, sim_world);
        assert_eq!(ops(&m), vec![TRACE_CAMOUFLAGE_TIMER]);
        // a dead house updates as a building; an armed one as armed; a priest building as armed
        let mut m = building_mock();
        m.unit_type = UNIT_TYPE_HOUSE;
        m.hit_points = 0;
        run(UpdateSequence::Building, &mut m, sim_world);
        assert_eq!(ops(&m), vec![TRACE_UPDATE_ARMED]);
        let mut m = building_mock();
        m.class_unarmed = true;
        m.is_priest = true;
        run(UpdateSequence::Building, &mut m, sim_world);
        assert_eq!(ops(&m), vec![TRACE_UPDATE_ARMED]);
        // an unarmed capitol with power, stepping
        let mut m = building_mock();
        m.class_unarmed = true;
        m.unit_type = UNIT_TYPE_CAPITOL;
        m.stats_power = 3;
        m.physics_action = 2;
        m.physics_model = true;
        run(UpdateSequence::Building, &mut m, sim_world);
        assert_eq!(ops(&m), vec![TRACE_PHYSICS_STEP, TRACE_DONE, TRACE_REGENERATE_POWER, TRACE_UPDATE_BUILDING]);
        // the missile base is unarmed by its type
        let mut m = building_mock();
        m.unit_type = UNIT_TYPE_CP_MISSILE_BASE;
        run(UpdateSequence::Building, &mut m, sim_world);
        assert_eq!(ops(&m), vec![TRACE_UPDATE_BUILDING]);
    }

    #[test]
    fn the_robotic_farm_harvests() {
        let sim_world = &mut crate::World::new();
        let mut farm = |game: u32, graze: u32, built: bool| {
            let mut m = building_mock();
            m.unit_type = UNIT_TYPE_ROBOTIC_FARM;
            m.class_unarmed = true;
            m.game_time = game;
            m.graze_time = graze;
            m.built = built;
            m.gather_time_6 = 3001;
            m.work_time_factor = 0.5f32;
            run(UpdateSequence::Building, &mut m, sim_world);
            m
        };
        let m = farm(10_000, 10_000, true);
        // 0.5 * 3001 = 1500.5: to even, 1500
        assert_eq!(
            m.log[1..].to_vec(),
            vec![
                (TRACE_ADD_RESOURCE, i64::from(RESOURCE_FOOD), 1),
                (TRACE_SAVED_GROUPS_RESET, 0, 0),
                (TRACE_SET_GRAZE_TIME, 11_500, 0)
            ]
        );
        let early = farm(9_999, 10_000, true);
        assert_eq!(m.phases, early.phases);
        assert_eq!(early.log.len(), 1);
        assert_eq!(farm(10_000, 10_000, false).log.len(), 1);
        // the times compare unsigned
        assert_eq!(farm(u32::MAX, 10_000, true).log.last(), Some(&(TRACE_SET_GRAZE_TIME, 1499, 0)));
        assert_eq!(farm(0, u32::MAX, true).log.len(), 1);
    }

    #[test]
    fn the_gate_opens_and_closes() {
        let sim_world = &mut crate::World::new();
        let mut gate_at = |command: u32, open: f32, first: bool, next: bool| {
            let mut m = building_mock();
            m.command = command;
            m.open_fraction = open;
            m.first_part = first;
            m.has_next_part = next;
            m.family = FAMILY_WALLS;
            run(UpdateSequence::Gate, &mut m, sim_world);
            m.log.iter().find(|l| l.0 == TRACE_SET_OPEN_FRACTION).map(|l| f32::from_bits(l.1 as u32))
        };
        assert_eq!(gate_at(ACTION_OPENING, 0.4, true, true), Some(0.4f32 + 0.2f32));
        assert_eq!(gate_at(ACTION_OPENING, 0.9, true, true), Some(1.0));
        assert_eq!(gate_at(ACTION_CLOSING, 0.1, true, true), Some(0.0));
        assert_eq!(gate_at(ACTION_CLOSING, 0.5, true, true), Some(0.5f32 - 0.2f32));
        assert_eq!(gate_at(ACTION_CLOSING, 0.5, false, true), None);
        assert_eq!(gate_at(ACTION_CLOSING, 0.5, true, false), None);
        assert_eq!(gate_at(ACTION_IDLE, 0.5, true, true), None);
    }

    #[test]
    fn harvesting_refreshes_the_recipient_and_delay_after_each_callback() {
        let sim_world = &mut crate::World::new();
        let mut m = Mock {
            command: ACTION_GATHER_RESOURCE,
            mine: true,
            after_depletion: Some((7, 4)),
            after_credit: Some(73),
            ..building_mock()
        };
        run(UpdateSequence::MiningBuilding, &mut m, sim_world);
        assert_eq!(m.credited_owner, Some(7));
        assert_eq!(m.log[1..], [(TRACE_DEPLETE_MINE, 0, 0), (TRACE_ADD_RESOURCE, 4, 1), (TRACE_SET_WORK_TIMER, 73, 0)]);
    }

    #[test]
    fn ambient_countdown_and_part_updates_share_one_borrow() {
        let sim_world = &mut crate::World::new();
        let mut m = Mock { command: ACTION_UNIT_ROTTING, ..Default::default() };
        run(UpdateSequence::Ambient, &mut m, sim_world);
        assert_eq!(m.phases, 1);
        assert_eq!(m.log, vec![(TRACE_ROTTING, 0, 0), (TRACE_SET_PARTS_ROTTING, 1234, 0)]);
    }

    #[test]
    fn the_mine_works() {
        let sim_world = &mut crate::World::new();
        let mut mine = |timer: i32, tick: i32, has_mine: bool| {
            let mut m = building_mock();
            m.command = ACTION_GATHER_RESOURCE;
            m.work_timer = timer;
            m.tick_ms = tick;
            m.mine = has_mine;
            m.mine_resource_type = 5;
            m.gather_time_2 = 4000;
            run(UpdateSequence::MiningBuilding, &mut m, sim_world);
            m.log[1..].to_vec()
        };
        assert_eq!(mine(500, 100, true), vec![(TRACE_SET_WORK_TIMER, 400, 0)]);
        assert_eq!(mine(50, 100, true), vec![(TRACE_SET_WORK_TIMER, 0, 0)]);
        assert_eq!(mine(5, 0, true), vec![(TRACE_SET_WORK_TIMER, 4, 0)]);
        assert_eq!(
            mine(0, 100, true),
            vec![(TRACE_DEPLETE_MINE, 0, 0), (TRACE_ADD_RESOURCE, 5, 1), (TRACE_SET_WORK_TIMER, 4000, 0)]
        );
        assert_eq!(mine(0, 100, false), vec![]);
        // a negative timer stays
        assert_eq!(mine(-5, 100, true), vec![]);
    }

    #[test]
    fn floating_buildings_and_ambients() {
        let sim_world = &mut crate::World::new();
        let mut m = building_mock();
        m.physics_model = true;
        m.regenerates = true;
        run(UpdateSequence::SpaceBuilding, &mut m, sim_world);
        assert_eq!(ops(&m), vec![TRACE_PHYSICS_STEP, TRACE_REFRESH_SOUND, TRACE_REGENERATE, TRACE_UPDATE_ARMED]);
        let mut m = building_mock();
        m.regenerates = true;
        run(UpdateSequence::NavalBuilding, &mut m, sim_world);
        assert_eq!(ops(&m), vec![TRACE_REFRESH_SOUND, TRACE_UPDATE_ARMED]);
        let mut m = building_mock();
        run(UpdateSequence::Ambient, &mut m, sim_world);
        assert!(m.log.is_empty());
        m.command = ACTION_UNIT_ROTTING;
        run(UpdateSequence::Ambient, &mut m, sim_world);
        assert_eq!(m.log, vec![(TRACE_ROTTING, 0, 0), (TRACE_SET_PARTS_ROTTING, 1234, 0)]);
    }

    #[test]
    fn spaceships_submarines_and_helicopters() {
        let sim_world = &mut crate::World::new();
        let mut m = soldier();
        m.regenerates = true;
        run(UpdateSequence::Spaceship, &mut m, sim_world);
        let o = ops(&m);
        assert_eq!(o[1..4].to_vec(), vec![TRACE_PHYSICS_STEP, TRACE_TURRETS, TRACE_ORBITALS]);
        assert!(!o.contains(&TRACE_EFFECTS));
        assert_eq!(o[o.len() - 3..].to_vec(), vec![TRACE_REGENERATE_POWER, TRACE_REGENERATE, TRACE_DONE]);
        let mut m = soldier();
        run(UpdateSequence::SubmergedNaval, &mut m, sim_world);
        let o = ops(&m);
        assert_eq!(o[1..3].to_vec(), vec![TRACE_PHYSICS_STEP, TRACE_EFFECTS]);
        let mut m = soldier();
        m.command = ACTION_WAIT_FOR_RELOAD;
        run(UpdateSequence::Helicopter, &mut m, sim_world);
        let o = ops(&m);
        assert_eq!(o[1..3].to_vec(), vec![TRACE_PHYSICS_STEP, TRACE_ORBITALS]);
        assert!(m.log.contains(&(TRACE_FIRE_ON_ATTACK_FRAME, 77, 9)));
    }
}

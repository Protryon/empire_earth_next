//! The class update sequences preserve the order of physics, animation, combat,
//! resource and class-specific work. Each read copies the current record so that
//! reentrant operations can change the next decision. Missing records fall back
//! to live unit queries. Timer arithmetic uses the original 32-bit widths.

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

/// Reads and edits available during one World borrow. No callback can run here.
pub(super) trait TickData {
    type Heal;
    fn prepare_heal(&mut self) -> Self::Heal;
    fn production_pending(&mut self) -> bool;
    #[cfg(not(test))]
    fn record(&self) -> Option<EeUnitRecord>;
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
pub(super) trait UpdateSteps {
    type Heal;
    type Data<'w>: TickData<Heal = Self::Heal>;
    fn phase<R>(&mut self, run: impl FnOnce(&mut Self::Data<'_>) -> R) -> R;
    fn calamity_camouflage(&self) -> bool;
    fn goal_queues(&mut self);
    fn hide_conversion_effects(&mut self);
    fn release_conversion_effect(&mut self);
    fn start_production(&mut self);
    fn done(&mut self);
    fn goal_work(&mut self, heal: Self::Heal);
    fn regenerate_power(&mut self);
    fn refresh_sound(&mut self);
    fn turrets(&mut self);
    fn physics_step(&mut self);
    fn wheels(&mut self);
    fn orbitals(&mut self);
    fn effects(&mut self);
    fn update_citizen(&mut self);
    fn update_conversion(&mut self);
    fn camouflage_timer(&mut self);
    fn animate(&mut self) -> u32;
    fn fanaticism_color(&mut self);
    fn fire_on_attack_frame(&mut self, steps: u32, frame: u32);
    fn regenerate(&mut self);
    fn animal(&mut self);
    fn update_building(&mut self);
    fn resource_unit(&mut self);
    fn next_flight_state(&mut self) -> u32;
    fn update_armed(&mut self);
    fn deplete_mine(&mut self, mine: u64);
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

struct UpdateReads<'a, H: UpdateSteps> {
    host: &'a mut H,
    #[cfg(test)]
    record: &'a mut dyn FnMut() -> Option<EeUnitRecord>,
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
            .and_then(|r| crate::units::stats::stats_of(r.stats))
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
            .and_then(|r| crate::units::stats::stats_of(r.stats))
            .map_or_else(|| self.host.stats_power(), |s| s.power as i32)
    }
    fn gather_time_2(&mut self) -> i32 {
        self.record()
            .and_then(|r| crate::units::stats::stats_of(r.stats))
            .map_or_else(|| self.host.gather_time_2(), |s| s.gather_times[2] as i32)
    }
    fn grazing_rate(&mut self) -> (i32, f32) {
        let recorded =
            self.record().and_then(|r| crate::units::stats::stats_of(r.stats)).map(|s| s.gather_times[6] as i32);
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

impl<H: UpdateSteps> UpdateReads<'_, H> {
    fn phase<R>(&mut self, run: impl FnOnce(&mut Tick<'_, H::Data<'_>>) -> R) -> R {
        self.host.phase(|host| {
            run(&mut Tick {
                host,
                #[cfg(test)]
                record: self.record,
            })
        })
    }

    fn begin_step(&mut self) -> bool {
        self.phase(|tick| {
            tick.host.last_hit_points();
            tick.can_step()
        })
    }

    fn step(&mut self, turrets: bool) {
        if self.begin_step() {
            self.host.physics_step();
            if turrets {
                self.host.turrets();
            }
        }
    }

    fn flight_step(&mut self) {
        if self.phase(|t| t.can_step()) {
            self.host.physics_step();
        }
    }
    /// the reload, target search and camouflage timers
    fn timers(&mut self) {
        self.phase(|t| t.host.combat_timers());
        self.host.camouflage_timer();
    }
    /// the animation (its result) and the sound
    fn animate(&mut self) -> u32 {
        let steps = self.host.animate();
        self.host.refresh_sound();
        steps
    }
    /// the command's attack frame (`face`: the face-location command fires too) or rotting countdown
    fn attack_or_rot(&mut self, steps: u32, frame: u32, face: bool) {
        let fire = self.phase(|t| t.attack_frame(face));
        if fire {
            self.host.fire_on_attack_frame(steps, frame);
        }
    }
    fn rot(&mut self) {
        self.phase(|t| {
            if t.command() == ACTION_UNIT_ROTTING {
                t.host.rotting();
            }
        });
    }
    fn regenerate(&mut self) {
        if self.phase(|t| t.regenerates()) {
            self.host.regenerate();
        }
    }
    fn medic(&mut self) {
        let work = self.phase(|t| {
            if !t.host.medic() {
                return None;
            }
            t.host.heal_search_timer();
            (t.goal_kind() == GOAL_HEAL_UNIT).then(|| t.host.prepare_heal())
        });
        if let Some(heal) = work {
            self.host.goal_work(heal);
        }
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

/// `EEUCLandable::UpdateFlightState` (`landable`: the landable's, whose facing an enemy holds the state; the air
/// animal's inline copy has no such test): the next flight state over the circling commands, state 5 and the second
/// the flight time crossed.
fn flight_state(u: &mut UpdateReads<'_, impl UpdateSteps>, landable: bool) {
    let flight = u.phase(|t| {
        let time = t.active_flight_time()?;
        let left = flight_left(time, t.host.tick_ms());
        if !t.host.cinematic() && (!landable || t.owner() != 0) {
            t.host.set_flight_time(left);
        }
        match t.command() {
            ACTION_CIRCLE | ACTION_WAIT_FOR_LANDING_CLEARANCE | ACTION_CIRCLE_AIRTRAFFIC_CONTROLLER => None,
            _ => Some((t.host.physics_order(), time, left)),
        }
    });
    let Some((state, time, left)) = flight else { return };
    let next = u.host.next_flight_state();
    if state == next {
        return;
    }
    u.phase(|t| {
        if state == FLIGHT_STATE_5
            || next == FLIGHT_STATE_5
            || ((!landable || t.command() != ACTION_FACE_ENEMY_UNIT) && (time / 1000 > left / 1000 || left / 1000 == 0))
        {
            t.host.set_physics_order(next);
        }
    });
}

/// `EEUCLand::Update`: a herd member, nature's unit (player 0) or a map animal updates as an animal; else the
/// physics step and turrets, the wheels, effects, the timers, the animation, sound, power, the fanaticism colour, the
/// attack frame or the rotting, a medic's heal search and work, the regeneration, and the class's last call.
fn land(u: &mut UpdateReads<'_, impl UpdateSteps>, frame: u32) {
    if u.phase(|t| t.herd_or_nature() || t.host.animal_on_map()) {
        u.host.animal();
        return;
    }
    u.step(true);
    u.host.wheels();
    u.host.effects();
    u.timers();
    let steps = u.animate();
    u.host.regenerate_power();
    u.host.fanaticism_color();
    u.attack_or_rot(steps, frame, true);
    u.medic();
    u.regenerate();
    u.host.done();
}

/// `EEUCNaval::Update`: a fish updates as a resource; else the step and turrets, the orbitals, effects, the timers,
/// the animation, sound, the attack frame or the rotting, and the class's last call.
fn naval(u: &mut UpdateReads<'_, impl UpdateSteps>, frame: u32) {
    if u.phase(|t| t.unit_type()) == UNIT_TYPE_RES_FISH {
        u.host.resource_unit();
        return;
    }
    u.step(true);
    u.host.orbitals();
    u.host.effects();
    u.timers();
    let steps = u.animate();
    u.attack_or_rot(steps, frame, false);
    u.host.done();
}

/// `EEUCLandCitizen::Update` (0x616c48): the step, effects, the timers, the animation, sound, the attack frame or the
/// rotting, the production and the citizen's update.
fn land_citizen(u: &mut UpdateReads<'_, impl UpdateSteps>, frame: u32) {
    u.step(false);
    u.host.effects();
    u.timers();
    let steps = u.animate();
    // Firing may change the build queue. Only that path needs a fresh
    // borrow before checking whether to start the next order.
    let pending = u.phase(|t| (!t.attack_frame(false)).then(|| t.host.production_pending()));
    let pending = pending.unwrap_or_else(|| {
        u.host.fire_on_attack_frame(steps, frame);
        u.phase(|t| t.host.production_pending())
    });
    if pending {
        u.host.start_production();
    }
    u.host.update_citizen();
}

/// `EEUCNavalCitizen::Update` (0x618767): the step, effects, the camouflage, the animation, sound, the rotting and
/// the citizen's update.
fn naval_citizen(u: &mut UpdateReads<'_, impl UpdateSteps>) {
    u.step(false);
    u.host.effects();
    u.host.camouflage_timer();
    u.animate();
    u.rot();
    u.host.update_citizen();
}

/// `EEUCBasicPriest::Update` (0x60df05): the step with the turrets and orbitals, effects, the timers, the animation,
/// sound, a medic's heal, the regeneration, power; then the attack frame, the conversion (which ends the update), the
/// resources' rotting (likewise) or the unit's; else the conversion's start time, effect and effects cleared.
fn basic_priest(u: &mut UpdateReads<'_, impl UpdateSteps>, frame: u32) {
    if u.begin_step() {
        u.host.physics_step();
        u.host.turrets();
        u.host.orbitals();
    }
    u.host.effects();
    u.timers();
    let steps = u.animate();
    u.medic();
    u.regenerate();
    u.host.done();
    u.host.regenerate_power();
    match u.phase(|t| t.command()) {
        ACTION_ATTACK_ENEMY_UNIT | ACTION_ATTACK_LOCATION | ACTION_WAIT_FOR_RELOAD => {
            u.host.fire_on_attack_frame(steps, frame);
        }
        ACTION_CONVERT_ENEMY_UNIT => {
            u.host.update_conversion();
            return;
        }
        ACTION_RESOURCES_ROTTING => return,
        ACTION_UNIT_ROTTING => {
            u.phase(|t| {
                t.host.rotting();
            });
        }
        _ => {}
    }
    u.phase(|t| {
        if t.host.conversion_start() != 0 {
            t.host.clear_conversion_start();
        }
    });
    u.host.release_conversion_effect();
    u.host.hide_conversion_effects();
}

/// `EEUCSpaceship::Update` (0x61a5dd): the step and turrets, the orbitals, the timers, the animation, sound, power,
/// the attack frame or the rotting, the regeneration and the class's last call.
fn spaceship(u: &mut UpdateReads<'_, impl UpdateSteps>, frame: u32) {
    u.step(true);
    u.host.orbitals();
    u.timers();
    let steps = u.animate();
    u.host.regenerate_power();
    u.attack_or_rot(steps, frame, false);
    u.regenerate();
    u.host.done();
}

/// `EEUCSubmergedNaval::Update` (0x61b085): the step, effects, the timers, the animation, sound, the attack frame or
/// the rotting and the class's last call.
fn submerged_naval(u: &mut UpdateReads<'_, impl UpdateSteps>, frame: u32) {
    u.step(false);
    u.host.effects();
    u.timers();
    let steps = u.animate();
    u.attack_or_rot(steps, frame, false);
    u.host.done();
}

/// `EEUCHelicopter::Update` (0x612deb): the step, the orbitals, the timers, the animation, sound, the attack frame or
/// the rotting, the regeneration and the class's last call.
fn helicopter(u: &mut UpdateReads<'_, impl UpdateSteps>, frame: u32) {
    u.step(false);
    u.host.orbitals();
    u.timers();
    let steps = u.animate();
    u.attack_or_rot(steps, frame, false);
    u.regenerate();
    u.host.done();
}

/// `EEUCTransport::Update` (0x61c92c): the step, effects, the camouflage, the animation, sound, the rotting and the
/// regeneration.
fn transport(u: &mut UpdateReads<'_, impl UpdateSteps>) {
    u.step(false);
    u.host.effects();
    u.host.camouflage_timer();
    u.animate();
    u.rot();
    u.regenerate();
}

/// `EEUCLandable::Update` (0x616a11): the flight time down by the tick (not in a cinematic or for nature's units) and
/// the flight state, unless idle; the goal queues; the step, the orbitals, effects, the timers, the animation, sound;
/// the attack frame, the rotting or the fade out below the ground in space; the class's last call.
fn landable(u: &mut UpdateReads<'_, impl UpdateSteps>, frame: u32) {
    flight_state(u, true);
    u.host.goal_queues();
    u.flight_step();
    u.host.orbitals();
    u.host.effects();
    u.timers();
    let steps = u.animate();
    let fire = u.phase(|t| {
        match t.command() {
            ACTION_ATTACK_ENEMY_UNIT | ACTION_ATTACK_LOCATION | ACTION_WAIT_FOR_RELOAD => return true,
            ACTION_UNIT_ROTTING => {
                t.host.rotting();
            }
            ACTION_FADING_OUT_IN_SPACE => {
                let z = t.host.position_z();
                if z < 0.0 {
                    t.host.opacity_chain(1.0f32 - z * -0.16666667f32);
                }
            }
            _ => {}
        }
        false
    });
    if fire {
        u.host.fire_on_attack_frame(steps, frame);
    }
    u.host.done();
}

/// `EEUCAirAnimal::Update` (0x60aff5): the flight time down by the tick (not in a cinematic) and the flight state,
/// unless idle; the step, the animation, sound; the resources' or the unit's rotting.
fn air_animal(u: &mut UpdateReads<'_, impl UpdateSteps>) {
    flight_state(u, false);
    u.flight_step();
    u.animate();
    u.phase(|t| match t.command() {
        ACTION_RESOURCES_ROTTING => t.host.resources_rotting(),
        ACTION_UNIT_ROTTING => {
            t.host.rotting();
        }
        _ => {}
    });
}

/// `EEUCBuilding::Update` (0x60fd9d): a standing wall or house only runs its camouflage under the calamity 0x17; an
/// unarmed building (or the missile base) steps while its physics action is 2, a capitol with power regenerates it,
/// then the building's update; an armed one the armed update. A built robotic farm then harvests one food when its
/// graze time has come, and the next in its gather time scaled by the work time factor.
fn building(u: &mut UpdateReads<'_, impl UpdateSteps>) {
    enum BuildingAction {
        Standing,
        Unarmed { step: bool, capitol: bool },
        Armed,
    }
    let action = u.phase(|t| {
        let (unit_type, standing) = t.building_type_and_standing();
        if standing {
            BuildingAction::Standing
        } else if (t.host.class_unarmed() && !t.host.is_priest()) || unit_type == UNIT_TYPE_CP_MISSILE_BASE {
            BuildingAction::Unarmed {
                step: t.host.physics_action() == 2 && t.can_step(),
                capitol: unit_type == UNIT_TYPE_CAPITOL,
            }
        } else {
            BuildingAction::Armed
        }
    });
    match action {
        BuildingAction::Standing => {
            if u.host.calamity_camouflage() {
                u.host.camouflage_timer();
            }
            return;
        }
        BuildingAction::Unarmed { step, capitol } => {
            if step {
                u.host.physics_step();
            }
            if capitol && u.phase(|t| t.stats_power() > 0) {
                u.host.done();
                u.host.regenerate_power();
            }
            u.host.update_building();
        }
        BuildingAction::Armed => u.host.update_armed(),
    }
    u.phase(|t| {
        if t.unit_type() != UNIT_TYPE_ROBOTIC_FARM || t.host.game_time() < t.host.graze_time() || !t.built() {
            return;
        }
        t.host.harvest(RESOURCE_FOOD);
        t.host.record_farm_food();
        let time = t.host.game_time();
        let (delay, scale) = t.grazing_rate();
        let graze = time.wrapping_add_signed(lrintf(scale * delay as f32));
        t.host.set_graze_time(graze);
    });
}

/// `EEUCGate::Update` (0x611dc9): a gate's first part with a next one opens or closes a step (clamped), on itself and
/// its last linked carrier and part; then the building's update.
fn gate(u: &mut UpdateReads<'_, impl UpdateSteps>) {
    u.phase(|t| {
        let command = t.command();
        if let Some(mut open) = t.host.gate_opening().filter(|_| matches!(command, ACTION_OPENING | ACTION_CLOSING)) {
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
            t.host.set_open_fraction(open);
        }
    });
    building(u);
}

/// `EEUCMiningBuilding::Update` (0x6172a5): the building's update; then, while gathering, the work timer down by the
/// tick (at least 1 ms, at least 0), and when it was 0 with a mine, one resource out of the mine into the player's and
/// the timer again.
fn mining_building(u: &mut UpdateReads<'_, impl UpdateSteps>) {
    building(u);
    let mine = u.phase(|t| {
        if t.command() != ACTION_GATHER_RESOURCE {
            return None;
        }
        let MiningTick { time, elapsed, mine } = t.host.mining_tick();
        if time > 0 {
            let elapsed = if elapsed == 0 { 1 } else { elapsed };
            t.host.set_work_timer(time.wrapping_sub(elapsed).max(0));
        }
        if time == 0 {
            mine
        } else {
            None
        }
    });
    let Some(mine) = mine else { return };
    u.host.deplete_mine(mine);
    // Depletion can replace or remove the mine. Resolve its resource again.
    u.phase(|t| {
        let resource = t.host.mine_resource_type();
        t.host.harvest(resource);
        let gather = t.gather_time_2();
        t.host.set_work_timer(gather);
    });
}

/// `EEUCNavalBuilding::Update` (0x61845a) and `EEUCSpaceBuilding::Update` (0x61a1cb, `space`: with the
/// regeneration): the step, sound, then the building's update.
fn floating_building(u: &mut UpdateReads<'_, impl UpdateSteps>, space: bool) {
    u.flight_step();
    u.host.refresh_sound();
    if space {
        u.regenerate();
    }
    building(u);
}

/// `EEUCAmbient::Update` (0x60bc8e): a rotting ambient unit counts down and hands the time to its next parts.
fn ambient(u: &mut UpdateReads<'_, impl UpdateSteps>) {
    u.phase(|t| {
        if t.command() != ACTION_UNIT_ROTTING {
            return;
        }
        let time = t.host.rotting();
        t.host.set_parts_rotting(time);
    });
}

impl UpdateSequence {
    pub(super) fn run(
        self,
        frame: u32,
        host: &mut impl UpdateSteps,
        #[cfg(test)] record: &mut dyn FnMut() -> Option<EeUnitRecord>,
    ) {
        let mut reads = UpdateReads {
            host,
            #[cfg(test)]
            record,
        };
        let u = &mut reads;
        match self {
            UpdateSequence::Land => land(u, frame),
            UpdateSequence::Naval => naval(u, frame),
            UpdateSequence::LandCitizen => land_citizen(u, frame),
            UpdateSequence::NavalCitizen => naval_citizen(u),
            UpdateSequence::BasicPriest => basic_priest(u, frame),
            UpdateSequence::Spaceship => spaceship(u, frame),
            UpdateSequence::SubmergedNaval => submerged_naval(u, frame),
            UpdateSequence::Helicopter => helicopter(u, frame),
            UpdateSequence::Transport => transport(u),
            UpdateSequence::LandTransport => {
                transport(u);
                u.host.wheels();
            }
            UpdateSequence::HelicopterTransport => {
                transport(u);
                u.host.orbitals();
            }
            UpdateSequence::Fortress => {
                // a fortress is a land transport, but its update is the transport's (no wheels)
                if u.phase(|t| t.unit_type()) == UNIT_TYPE_TELEPORTER {
                    u.host.regenerate_power();
                }
                transport(u);
            }
            UpdateSequence::Landable => landable(u, frame),
            UpdateSequence::AirAnimal => air_animal(u),
            UpdateSequence::Building => building(u),
            UpdateSequence::Gate => gate(u),
            UpdateSequence::MiningBuilding => mining_building(u),
            UpdateSequence::NavalBuilding => floating_building(u, false),
            UpdateSequence::SpaceBuilding => floating_building(u, true),
            UpdateSequence::Ambient => ambient(u),
        }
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
    impl TickData for Mock {
        type Heal = ();
        fn prepare_heal(&mut self) {}
        fn production_pending(&mut self) -> bool {
            self.log.push((TRACE_CONTINUE_PRODUCTION, 0, 0));
            self.queued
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
        type Data<'w> = Self;
        fn phase<R>(&mut self, run: impl FnOnce(&mut Self::Data<'_>) -> R) -> R {
            self.phases += 1;
            run(self)
        }
        fn calamity_camouflage(&self) -> bool {
            self.calamity_camouflage
        }
        fn goal_queues(&mut self) {
            self.log.push((TRACE_GOAL_QUEUES, 0, 0));
        }
        fn hide_conversion_effects(&mut self) {
            self.log.push((TRACE_HIDE_CONVERSION_EFFECTS, 0, 0));
        }
        fn release_conversion_effect(&mut self) {
            self.log.push((TRACE_RELEASE_CONVERSION_EFFECT, 0, 0));
        }
        fn start_production(&mut self) {
            self.started = true;
        }
        fn done(&mut self) {
            self.log.push((TRACE_DONE, 0, 0));
        }
        fn goal_work(&mut self, (): ()) {
            self.log.push((TRACE_GOAL_WORK, 0, 0));
        }
        fn regenerate_power(&mut self) {
            self.log.push((TRACE_REGENERATE_POWER, 0, 0));
        }
        fn refresh_sound(&mut self) {
            self.log.push((TRACE_REFRESH_SOUND, 0, 0));
        }
        fn turrets(&mut self) {
            self.log.push((TRACE_TURRETS, 0, 0));
        }
        fn physics_step(&mut self) {
            self.log.push((TRACE_PHYSICS_STEP, 0, 0));
        }
        fn wheels(&mut self) {
            self.log.push((TRACE_WHEELS, 0, 0));
        }
        fn orbitals(&mut self) {
            self.log.push((TRACE_ORBITALS, 0, 0));
        }
        fn effects(&mut self) {
            self.log.push((TRACE_EFFECTS, 0, 0));
        }
        fn update_citizen(&mut self) {
            self.log.push((TRACE_UPDATE_CITIZEN, 0, 0));
        }
        fn update_conversion(&mut self) {
            self.log.push((TRACE_UPDATE_CONVERSION, 0, 0));
        }
        fn camouflage_timer(&mut self) {
            self.log.push((TRACE_CAMOUFLAGE_TIMER, 0, 0));
        }
        fn animate(&mut self) -> u32 {
            self.log.push((TRACE_ANIMATE, 0, 0));
            if let Some(c) = self.after_animate {
                self.command = c;
            }
            77
        }
        fn fanaticism_color(&mut self) {
            self.log.push((TRACE_FANATICISM_COLOR, 0, 0));
        }
        fn fire_on_attack_frame(&mut self, steps: u32, frame: u32) {
            self.queued = true;
            self.log.push((TRACE_FIRE_ON_ATTACK_FRAME, i64::from(steps as i32), i64::from(frame)));
        }
        fn regenerate(&mut self) {
            self.log.push((TRACE_REGENERATE, 0, 0));
        }
        fn animal(&mut self) {
            self.log.push((TRACE_ANIMAL, 0, 0));
        }
        fn update_building(&mut self) {
            self.log.push((TRACE_UPDATE_BUILDING, 0, 0));
        }
        fn resource_unit(&mut self) {
            self.log.push((TRACE_RESOURCE_UNIT, 0, 0));
        }
        fn next_flight_state(&mut self) -> u32 {
            self.log.push((TRACE_NEXT_FLIGHT_STATE, 0, 0));
            self.next_state
        }
        fn update_armed(&mut self) {
            self.log.push((TRACE_UPDATE_ARMED, 0, 0));
        }
        fn deplete_mine(&mut self, mine: u64) {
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

    fn run(kind: UpdateSequence, m: &mut Mock) {
        kind.run(9, m, &mut || None);
    }

    fn soldier() -> Mock {
        Mock { owner: 2, physics_model: true, ..Default::default() }
    }

    #[test]
    fn attacks_use_the_unsigned_frame_from_before_animation() {
        let mut m = soldier();
        m.after_animate = Some(ACTION_ATTACK_LOCATION);
        UpdateSequence::Land.run(u32::MAX, &mut m, &mut || None);
        assert!(m.log.contains(&(TRACE_FIRE_ON_ATTACK_FRAME, 77, i64::from(u32::MAX))));
    }

    #[test]
    fn a_land_unit_runs_its_leaves_in_order() {
        let mut m = soldier();
        run(UpdateSequence::Land, &mut m);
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
        let mut m = soldier();
        m.after_animate = Some(ACTION_FACE_LOCATION);
        run(UpdateSequence::Land, &mut m);
        assert!(m.log.contains(&(TRACE_FIRE_ON_ATTACK_FRAME, 77, 9)));
        // the naval class does not fire on facing
        let mut m = soldier();
        m.after_animate = Some(ACTION_FACE_LOCATION);
        run(UpdateSequence::Naval, &mut m);
        assert!(!ops(&m).contains(&TRACE_FIRE_ON_ATTACK_FRAME));
        let mut m = soldier();
        m.after_animate = Some(ACTION_UNIT_ROTTING);
        run(UpdateSequence::Naval, &mut m);
        assert_eq!(ops(&m)[ops(&m).len() - 2], TRACE_ROTTING);
    }

    #[test]
    fn animals_medics_and_the_off_map() {
        // a herd member, nature's unit, a map animal: the animal update only
        for (herd, owner, animal) in [(true, 2, false), (false, 0, false), (false, 2, true)] {
            let mut m = soldier();
            m.herd = herd;
            m.owner = owner;
            m.animal_on_map = animal;
            run(UpdateSequence::Land, &mut m);
            assert_eq!(ops(&m), vec![TRACE_ANIMAL]);
        }
        // off the map: no step; a medic healing: the search and the work; regeneration
        let mut m = soldier();
        m.tile_x = OFF_MAP;
        m.medic = true;
        m.goal_kind = 15; // kGoalHealUnit
        m.regenerates = true;
        run(UpdateSequence::Land, &mut m);
        let o = ops(&m);
        assert!(!o.contains(&TRACE_PHYSICS_STEP));
        assert_eq!(
            o[o.len() - 4..].to_vec(),
            vec![TRACE_HEAL_SEARCH_TIMER, TRACE_GOAL_WORK, TRACE_REGENERATE, TRACE_DONE]
        );
        // a fish
        let mut m = soldier();
        m.unit_type = UNIT_TYPE_RES_FISH;
        run(UpdateSequence::Naval, &mut m);
        assert_eq!(ops(&m), vec![TRACE_RESOURCE_UNIT]);
    }

    #[test]
    fn the_record_answers_the_store_fields() {
        let mut m = soldier();
        // the record says: in a herd
        let rec = EeUnitRecord { herd: 1, owner: 2, ..Default::default() };
        UpdateSequence::Land.run(9, &mut m, &mut || Some(rec));
        assert_eq!(ops(&m), vec![TRACE_ANIMAL]);
        // a wall's family and hit points from the record
        let mut m = soldier();
        let rec = EeUnitRecord { family: i64::from(FAMILY_WALLS), hit_points: 5, ..Default::default() };
        UpdateSequence::Building.run(9, &mut m, &mut || Some(rec));
        assert!(m.log.is_empty());
    }

    #[test]
    fn citizen_resamples_production_only_after_a_firing_callback() {
        let mut idle = soldier();
        idle.command = ACTION_UNIT_ROTTING;
        run(UpdateSequence::LandCitizen, &mut idle);
        assert!(!idle.started);
        let mut firing = soldier();
        firing.command = ACTION_ATTACK_LOCATION;
        run(UpdateSequence::LandCitizen, &mut firing);
        assert!(firing.started);
        assert_eq!(firing.phases, idle.phases + 1);
    }

    #[test]
    fn citizens_and_transports() {
        let mut m = soldier();
        m.after_animate = Some(ACTION_ATTACK_LOCATION);
        run(UpdateSequence::LandCitizen, &mut m);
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
        run(UpdateSequence::NavalCitizen, &mut m);
        assert!(!ops(&m).contains(&TRACE_FIRE_ON_ATTACK_FRAME));
        assert_eq!(*ops(&m).last().unwrap(), TRACE_UPDATE_CITIZEN);
        // the transports: the land one's wheels, the helicopter's orbitals, the fortress's teleporter power and no
        // wheels
        let mut m = soldier();
        m.regenerates = true;
        run(UpdateSequence::LandTransport, &mut m);
        let o = ops(&m);
        assert_eq!(o[o.len() - 2..].to_vec(), vec![TRACE_REGENERATE, TRACE_WHEELS]);
        let mut m = soldier();
        run(UpdateSequence::HelicopterTransport, &mut m);
        assert_eq!(*ops(&m).last().unwrap(), TRACE_ORBITALS);
        let mut m = soldier();
        m.unit_type = UNIT_TYPE_TELEPORTER;
        run(UpdateSequence::Fortress, &mut m);
        let o = ops(&m);
        assert_eq!(o[0], TRACE_REGENERATE_POWER);
        assert!(!o.contains(&TRACE_WHEELS));
    }

    #[test]
    fn a_priest_converts_or_clears_its_conversion() {
        let mut m = soldier();
        m.command = ACTION_CONVERT_ENEMY_UNIT;
        run(UpdateSequence::BasicPriest, &mut m);
        let o = ops(&m);
        assert_eq!(o[1..4].to_vec(), vec![TRACE_PHYSICS_STEP, TRACE_TURRETS, TRACE_ORBITALS]);
        assert_eq!(o[o.len() - 3..].to_vec(), vec![TRACE_DONE, TRACE_REGENERATE_POWER, TRACE_UPDATE_CONVERSION]);
        // the resources rotting: nothing after the power
        let mut m = soldier();
        m.command = ACTION_RESOURCES_ROTTING;
        run(UpdateSequence::BasicPriest, &mut m);
        assert_eq!(*ops(&m).last().unwrap(), TRACE_REGENERATE_POWER);
        // otherwise: the start time cleared only when set, then the effects
        let mut m = soldier();
        m.conversion_start = 5;
        run(UpdateSequence::BasicPriest, &mut m);
        let o = ops(&m);
        assert_eq!(
            o[o.len() - 3..].to_vec(),
            vec![TRACE_CLEAR_CONVERSION_START, TRACE_RELEASE_CONVERSION_EFFECT, TRACE_HIDE_CONVERSION_EFFECTS]
        );
        let mut m = soldier();
        run(UpdateSequence::BasicPriest, &mut m);
        assert!(!ops(&m).contains(&TRACE_CLEAR_CONVERSION_START));
    }

    #[test]
    fn the_flight_time_and_state() {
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
        run(UpdateSequence::Landable, &mut m);
        assert_eq!(m.log[0], (TRACE_SET_FLIGHT_TIME, 1950, 0));
        assert!(m.log.contains(&(TRACE_SET_PHYSICS_ORDER, 2, 0)));
        // the same second: no change
        let mut m = flying(2550, 1, 2);
        run(UpdateSequence::Landable, &mut m);
        assert!(!ops(&m).contains(&TRACE_SET_PHYSICS_ORDER));
        // the last second: a change
        let mut m = flying(550, 1, 2);
        run(UpdateSequence::Landable, &mut m);
        assert!(m.log.contains(&(TRACE_SET_PHYSICS_ORDER, 2, 0)));
        // state 5 to another state at once, and to state 5 at once
        let mut m = flying(2550, 5, 3);
        run(UpdateSequence::Landable, &mut m);
        assert!(m.log.contains(&(TRACE_SET_PHYSICS_ORDER, 3, 0)));
        let mut m = flying(2550, 3, 5);
        run(UpdateSequence::Landable, &mut m);
        assert!(m.log.contains(&(TRACE_SET_PHYSICS_ORDER, 5, 0)));
        // facing an enemy holds the landable's state, not the air animal's
        let mut m = flying(2050, 1, 2);
        m.command = ACTION_FACE_ENEMY_UNIT;
        run(UpdateSequence::Landable, &mut m);
        assert!(!ops(&m).contains(&TRACE_SET_PHYSICS_ORDER));
        let mut m = flying(2050, 1, 2);
        m.command = ACTION_FACE_ENEMY_UNIT;
        run(UpdateSequence::AirAnimal, &mut m);
        assert!(ops(&m).contains(&TRACE_SET_PHYSICS_ORDER));
        // circling: no state asked; nature's landable keeps its time, the air animal does not; idle: nothing
        let mut m = flying(2050, 1, 2);
        m.command = ACTION_CIRCLE;
        run(UpdateSequence::Landable, &mut m);
        assert!(!ops(&m).contains(&TRACE_NEXT_FLIGHT_STATE));
        let mut m = flying(2050, 1, 2);
        m.owner = 0;
        run(UpdateSequence::Landable, &mut m);
        assert!(!ops(&m).contains(&TRACE_SET_FLIGHT_TIME));
        let mut m = flying(2050, 1, 2);
        m.owner = 0;
        run(UpdateSequence::AirAnimal, &mut m);
        assert!(ops(&m).contains(&TRACE_SET_FLIGHT_TIME));
        let mut m = flying(2050, 1, 2);
        m.cinematic = true;
        m.command = ACTION_IDLE;
        run(UpdateSequence::Landable, &mut m);
        assert_eq!(ops(&m)[0], TRACE_GOAL_QUEUES);
    }

    #[test]
    fn fading_out_in_space() {
        let fade = |z: f32| {
            let mut m = soldier();
            m.command = ACTION_FADING_OUT_IN_SPACE;
            m.position_z = z;
            run(UpdateSequence::Landable, &mut m);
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
        // a standing wall: the camouflage under the calamity only
        let mut m = building_mock();
        m.family = FAMILY_WALLS;
        run(UpdateSequence::Building, &mut m);
        assert!(m.log.is_empty());
        m.calamity_camouflage = true;
        run(UpdateSequence::Building, &mut m);
        assert_eq!(ops(&m), vec![TRACE_CAMOUFLAGE_TIMER]);
        // a dead house updates as a building; an armed one as armed; a priest building as armed
        let mut m = building_mock();
        m.unit_type = UNIT_TYPE_HOUSE;
        m.hit_points = 0;
        run(UpdateSequence::Building, &mut m);
        assert_eq!(ops(&m), vec![TRACE_UPDATE_ARMED]);
        let mut m = building_mock();
        m.class_unarmed = true;
        m.is_priest = true;
        run(UpdateSequence::Building, &mut m);
        assert_eq!(ops(&m), vec![TRACE_UPDATE_ARMED]);
        // an unarmed capitol with power, stepping
        let mut m = building_mock();
        m.class_unarmed = true;
        m.unit_type = UNIT_TYPE_CAPITOL;
        m.stats_power = 3;
        m.physics_action = 2;
        m.physics_model = true;
        run(UpdateSequence::Building, &mut m);
        assert_eq!(ops(&m), vec![TRACE_PHYSICS_STEP, TRACE_DONE, TRACE_REGENERATE_POWER, TRACE_UPDATE_BUILDING]);
        // the missile base is unarmed by its type
        let mut m = building_mock();
        m.unit_type = UNIT_TYPE_CP_MISSILE_BASE;
        run(UpdateSequence::Building, &mut m);
        assert_eq!(ops(&m), vec![TRACE_UPDATE_BUILDING]);
    }

    #[test]
    fn the_robotic_farm_harvests() {
        let farm = |game: u32, graze: u32, built: bool| {
            let mut m = building_mock();
            m.unit_type = UNIT_TYPE_ROBOTIC_FARM;
            m.class_unarmed = true;
            m.game_time = game;
            m.graze_time = graze;
            m.built = built;
            m.gather_time_6 = 3001;
            m.work_time_factor = 0.5f32;
            run(UpdateSequence::Building, &mut m);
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
        let gate_at = |command: u32, open: f32, first: bool, next: bool| {
            let mut m = building_mock();
            m.command = command;
            m.open_fraction = open;
            m.first_part = first;
            m.has_next_part = next;
            m.family = FAMILY_WALLS;
            run(UpdateSequence::Gate, &mut m);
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
        let mut m = Mock {
            command: ACTION_GATHER_RESOURCE,
            mine: true,
            after_depletion: Some((7, 4)),
            after_credit: Some(73),
            ..building_mock()
        };
        run(UpdateSequence::MiningBuilding, &mut m);
        assert_eq!(m.credited_owner, Some(7));
        assert_eq!(m.log[1..], [(TRACE_DEPLETE_MINE, 0, 0), (TRACE_ADD_RESOURCE, 4, 1), (TRACE_SET_WORK_TIMER, 73, 0)]);
    }

    #[test]
    fn ambient_countdown_and_part_updates_share_one_borrow() {
        let mut m = Mock { command: ACTION_UNIT_ROTTING, ..Default::default() };
        run(UpdateSequence::Ambient, &mut m);
        assert_eq!(m.phases, 1);
        assert_eq!(m.log, vec![(TRACE_ROTTING, 0, 0), (TRACE_SET_PARTS_ROTTING, 1234, 0)]);
    }

    #[test]
    fn the_mine_works() {
        let mine = |timer: i32, tick: i32, has_mine: bool| {
            let mut m = building_mock();
            m.command = ACTION_GATHER_RESOURCE;
            m.work_timer = timer;
            m.tick_ms = tick;
            m.mine = has_mine;
            m.mine_resource_type = 5;
            m.gather_time_2 = 4000;
            run(UpdateSequence::MiningBuilding, &mut m);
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
        let mut m = building_mock();
        m.physics_model = true;
        m.regenerates = true;
        run(UpdateSequence::SpaceBuilding, &mut m);
        assert_eq!(ops(&m), vec![TRACE_PHYSICS_STEP, TRACE_REFRESH_SOUND, TRACE_REGENERATE, TRACE_UPDATE_ARMED]);
        let mut m = building_mock();
        m.regenerates = true;
        run(UpdateSequence::NavalBuilding, &mut m);
        assert_eq!(ops(&m), vec![TRACE_REFRESH_SOUND, TRACE_UPDATE_ARMED]);
        let mut m = building_mock();
        run(UpdateSequence::Ambient, &mut m);
        assert!(m.log.is_empty());
        m.command = ACTION_UNIT_ROTTING;
        run(UpdateSequence::Ambient, &mut m);
        assert_eq!(m.log, vec![(TRACE_ROTTING, 0, 0), (TRACE_SET_PARTS_ROTTING, 1234, 0)]);
    }

    #[test]
    fn spaceships_submarines_and_helicopters() {
        let mut m = soldier();
        m.regenerates = true;
        run(UpdateSequence::Spaceship, &mut m);
        let o = ops(&m);
        assert_eq!(o[1..4].to_vec(), vec![TRACE_PHYSICS_STEP, TRACE_TURRETS, TRACE_ORBITALS]);
        assert!(!o.contains(&TRACE_EFFECTS));
        assert_eq!(o[o.len() - 3..].to_vec(), vec![TRACE_REGENERATE_POWER, TRACE_REGENERATE, TRACE_DONE]);
        let mut m = soldier();
        run(UpdateSequence::SubmergedNaval, &mut m);
        let o = ops(&m);
        assert_eq!(o[1..3].to_vec(), vec![TRACE_PHYSICS_STEP, TRACE_EFFECTS]);
        let mut m = soldier();
        m.command = ACTION_WAIT_FOR_RELOAD;
        run(UpdateSequence::Helicopter, &mut m);
        let o = ops(&m);
        assert_eq!(o[1..3].to_vec(), vec![TRACE_PHYSICS_STEP, TRACE_ORBITALS]);
        assert!(m.log.contains(&(TRACE_FIRE_ON_ATTACK_FRAME, 77, 9)));
    }
}

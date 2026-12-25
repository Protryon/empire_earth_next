use super::*;
use crate::units::notes::UpdateNote;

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
    on_map: bool,
    command: EEUnitActionID,
    goal_kind: Option<EEUnitGoalKind>,
    unit_type: ClassId,
    hit_points: i32,
    family: FamilyId,
    built: bool,
    flight_time: i32,
    conversion_start: u32,
    cinematic: bool,
    tick_ms: i32,
    physics_order: TurnOrder,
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
    mine_resource_type: ResourceType,
    after_depletion: Option<(u32, ResourceType)>,
    after_credit: Option<i32>,
    credited_owner: Option<u32>,
    first_part: bool,
    has_next_part: bool,
    open_fraction: f32,

    log: Vec<(UpdateNote, i64, i64)>,
    /// a command the animation switches to (the record's, read after it)
    after_animate: Option<EEUnitActionID>,
    queued: bool,
    started: bool,
    next_state: TurnOrder,
}

impl TickData for Mock {
    fn done(&mut self) {
        self.log.push((UpdateNote::Done, 0, 0));
    }
    fn regenerate_power(&mut self) {
        self.log.push((UpdateNote::RegeneratePower, 0, 0));
    }
    fn fanaticism_color(&mut self) -> Option<PulseSample> {
        self.log.push((UpdateNote::FanaticismColor, 0, 0));
        self.palette.take()
    }
    fn apply_palette(&mut self, _: PulseTint) {
        self.command = EEUnitActionID::kActionAttackLocation;
    }
    fn calamity_camouflage(&self) -> bool {
        self.calamity_camouflage
    }
    type Heal = ();
    fn prepare_heal(&mut self) {}
    fn production_pending(&mut self) -> bool {
        self.log.push((UpdateNote::ContinueProduction, 0, 0));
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
    fn on_map(&self) -> bool {
        self.on_map
    }
    fn command(&self) -> EEUnitActionID {
        self.command
    }
    fn goal_kind(&self) -> Option<EEUnitGoalKind> {
        self.goal_kind
    }
    fn unit_type(&self) -> ClassId {
        self.unit_type
    }
    fn hit_points(&self) -> i32 {
        self.hit_points
    }
    fn family(&self) -> FamilyId {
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
    fn physics_order(&self) -> TurnOrder {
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
    fn grazing_rate(&self) -> (i32, f32) {
        (self.gather_time_6, self.work_time_factor)
    }
    fn mining_tick(&self) -> MiningTick {
        MiningTick {
            time: self.work_timer,
            elapsed: self.tick_ms,
            mine: self.mine.then_some(Some(UnitHandle::fixture(101))),
        }
    }
    fn harvest(&mut self, resource: ResourceType) {
        self.credited_owner = Some(self.owner);
        self.log.push((UpdateNote::AddResource, i64::from(resource.raw()), 1));
        if let Some(delay) = self.after_credit {
            self.gather_time_2 = delay;
        }
    }
    fn record_farm_food(&mut self) {
        self.log.push((UpdateNote::SavedGroupsReset, 0, 0));
    }
    fn mine_resource_type(&self) -> ResourceType {
        self.mine_resource_type
    }
    fn gate_opening(&self) -> Option<f32> {
        (self.first_part && self.has_next_part).then_some(self.open_fraction)
    }
    fn combat_timers(&mut self) {
        self.log.push((UpdateNote::ReloadTimer, 0, 0));
        self.log.push((UpdateNote::TargetSearchTimer, 0, 0));
    }
    fn clear_conversion_start(&mut self) {
        self.log.push((UpdateNote::ClearConversionStart, 0, 0));
    }
    fn set_work_timer(&mut self, time: i32) {
        self.log.push((UpdateNote::SetWorkTimer, i64::from(time), 0));
    }
    fn set_graze_time(&mut self, time: u32) {
        self.log.push((UpdateNote::SetGrazeTime, i64::from(time), 0));
    }
    fn set_flight_time(&mut self, time: i32) {
        self.log.push((UpdateNote::SetFlightTime, i64::from(time), 0));
    }
    fn set_physics_order(&mut self, order: TurnOrder) {
        self.log.push((UpdateNote::SetPhysicsOrder, i64::from(order.raw()), 0));
    }
    fn set_parts_rotting(&mut self, time: i32) {
        self.log.push((UpdateNote::SetPartsRotting, i64::from(time), 0));
    }
    fn last_hit_points(&mut self) {
        self.log.push((UpdateNote::LastHitPoints, 0, 0));
    }
    fn rotting(&mut self) -> i32 {
        self.log.push((UpdateNote::Rotting, 0, 0));
        1234
    }
    fn heal_search_timer(&mut self) {
        self.log.push((UpdateNote::HealSearchTimer, 0, 0));
    }
    fn resources_rotting(&mut self) {
        self.log.push((UpdateNote::ResourcesRotting, 0, 0));
    }
    fn set_open_fraction(&mut self, fraction: f32) {
        self.log.push((UpdateNote::SetOpenFraction, i64::from(fraction.to_bits()), 0));
    }
    fn opacity_chain(&mut self, opacity: f32) {
        self.log.push((UpdateNote::OpacityChain, i64::from(opacity.to_bits()), 0));
    }
}
impl UpdateSteps for Mock {
    fn done(&mut self, _: &crate::World) {
        self.log.push((UpdateNote::Done, 0, 0));
    }
    type Heal = ();
    fn goal_queues(&mut self, _sim_world: &mut crate::World) {
        self.log.push((UpdateNote::GoalQueues, 0, 0));
    }
    fn hide_conversion_effects(&mut self, _sim_world: &mut crate::World) {
        self.log.push((UpdateNote::HideConversionEffects, 0, 0));
    }
    fn release_conversion_effect(&mut self, _sim_world: &mut crate::World) {
        self.log.push((UpdateNote::ReleaseConversionEffect, 0, 0));
    }
    fn start_production(&mut self, _sim_world: &mut crate::World) {
        self.started = true;
    }
    fn goal_work(&mut self, (): (), _sim_world: &mut crate::World) {
        self.log.push((UpdateNote::GoalWork, 0, 0));
    }
    fn refresh_sound(&mut self, _sim_world: &mut crate::World) {
        self.log.push((UpdateNote::RefreshSound, 0, 0));
    }
    fn turrets(&mut self, _sim_world: &mut crate::World) {
        self.log.push((UpdateNote::Turrets, 0, 0));
    }
    fn physics_step(&mut self, _sim_world: &mut crate::World) {
        self.log.push((UpdateNote::PhysicsStep, 0, 0));
    }
    fn wheels(&mut self, _sim_world: &mut crate::World) {
        self.log.push((UpdateNote::Wheels, 0, 0));
    }
    fn orbitals(&mut self, _sim_world: &mut crate::World) {
        self.log.push((UpdateNote::Orbitals, 0, 0));
    }
    fn effects(&mut self, _sim_world: &mut crate::World) {
        self.log.push((UpdateNote::Effects, 0, 0));
    }
    fn update_citizen(&mut self, _sim_world: &mut crate::World) {
        self.log.push((UpdateNote::UpdateCitizen, 0, 0));
    }
    fn update_conversion(&mut self, _: &crate::World) {
        self.log.push((UpdateNote::UpdateConversion, 0, 0));
    }
    fn camouflage_timer(&mut self, _sim_world: &mut crate::World) {
        self.log.push((UpdateNote::CamouflageTimer, 0, 0));
    }
    fn animate(&mut self, _sim_world: &mut crate::World) -> u32 {
        self.log.push((UpdateNote::Animate, 0, 0));
        if let Some(c) = self.after_animate {
            self.command = c;
        }
        77
    }
    fn fire_on_attack_frame(&mut self, steps: u32, frame: u32, _sim_world: &mut crate::World) {
        self.queued = true;
        self.log.push((UpdateNote::FireOnAttackFrame, i64::from(steps as i32), i64::from(frame)));
    }
    fn regenerate(&mut self, _sim_world: &mut crate::World) {
        self.log.push((UpdateNote::Regenerate, 0, 0));
    }
    fn animal(&mut self, _sim_world: &mut crate::World) {
        self.log.push((UpdateNote::Animal, 0, 0));
    }
    fn update_building(&mut self, _sim_world: &mut crate::World) {
        self.log.push((UpdateNote::UpdateBuilding, 0, 0));
    }
    fn resource_unit(&mut self, _sim_world: &mut crate::World) {
        self.log.push((UpdateNote::ResourceUnit, 0, 0));
    }
    fn next_flight_state(&mut self, _sim_world: &crate::World) -> TurnOrder {
        self.log.push((UpdateNote::NextFlightState, 0, 0));
        self.next_state
    }
    fn update_armed(&mut self, _sim_world: &mut crate::World) {
        self.log.push((UpdateNote::UpdateArmed, 0, 0));
    }
    fn deplete_mine(&mut self, mine: Option<UnitHandle>, _sim_world: &mut crate::World) {
        assert_eq!(mine, Some(UnitHandle::fixture(101)));
        self.log.push((UpdateNote::DepleteMine, 0, 0));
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

fn ops(m: &Mock) -> Vec<UpdateNote> {
    m.log.iter().map(|l| l.0).collect()
}

impl UpdateSequence {
    fn run(self, frame: u32, host: &mut Mock, sim_world: &mut crate::World) {
        let mut read = Some(Read::Begin);
        while let Some(phase) = read {
            host.phases += 1;
            read = phase.prepare(self, host).run(self, frame, host, sim_world);
        }
    }
}

fn run(kind: UpdateSequence, m: &mut Mock, sim_world: &mut crate::World) {
    kind.run(9, m, sim_world);
}

fn soldier() -> Mock {
    Mock { owner: 2, physics_model: true, on_map: true, ..Default::default() }
}

#[test]
fn only_a_fresh_palette_suspends_the_attack_and_preserves_the_animation_steps() {
    let sim_world = &mut crate::World::new();
    let mut cached = soldier();
    run(UpdateSequence::Land, &mut cached, sim_world);
    let mut world = crate::World::new();
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.complex.cloaked = 10;
    let (_, handle) = world.units_mut().insert(unit, true);
    world.fanaticism_colors.time = u32::MAX;
    let mut fresh = soldier();
    fresh.palette = PulseSample::live(crate::units::step::UnitStep::for_tick(&mut world, handle));
    run(UpdateSequence::Land, &mut fresh, sim_world);
    assert_eq!(fresh.phases, cached.phases + 1);
    assert_eq!(ops(&fresh).iter().filter(|&&op| op == UpdateNote::RegeneratePower).count(), 1);
    assert_eq!(ops(&fresh).iter().filter(|&&op| op == UpdateNote::FanaticismColor).count(), 1);
    assert!(fresh.log.contains(&(UpdateNote::FireOnAttackFrame, 77, 9)));
}

#[test]
fn attacks_use_the_unsigned_frame_from_before_animation() {
    let sim_world = &mut crate::World::new();
    let mut m = soldier();
    m.after_animate = Some(EEUnitActionID::kActionAttackLocation);
    UpdateSequence::Land.run(u32::MAX, &mut m, sim_world);
    assert!(m.log.contains(&(UpdateNote::FireOnAttackFrame, 77, i64::from(u32::MAX))));
}

#[test]
fn a_land_unit_runs_its_leaves_in_order() {
    let sim_world = &mut crate::World::new();
    let mut m = soldier();
    run(UpdateSequence::Land, &mut m, sim_world);
    assert_eq!(
        ops(&m),
        vec![
            UpdateNote::LastHitPoints,
            UpdateNote::PhysicsStep,
            UpdateNote::Turrets,
            UpdateNote::Wheels,
            UpdateNote::Effects,
            UpdateNote::ReloadTimer,
            UpdateNote::TargetSearchTimer,
            UpdateNote::CamouflageTimer,
            UpdateNote::Animate,
            UpdateNote::RefreshSound,
            UpdateNote::RegeneratePower,
            UpdateNote::FanaticismColor,
            UpdateNote::Done,
        ]
    );
}

#[test]
fn the_command_after_the_animation_picks_the_attack_frame() {
    let sim_world = &mut crate::World::new();
    let mut m = soldier();
    m.after_animate = Some(EEUnitActionID::kActionFaceLocation);
    run(UpdateSequence::Land, &mut m, sim_world);
    assert!(m.log.contains(&(UpdateNote::FireOnAttackFrame, 77, 9)));
    // the naval class does not fire on facing
    let mut m = soldier();
    m.after_animate = Some(EEUnitActionID::kActionFaceLocation);
    run(UpdateSequence::Naval, &mut m, sim_world);
    assert!(!ops(&m).contains(&UpdateNote::FireOnAttackFrame));
    let mut m = soldier();
    m.after_animate = Some(EEUnitActionID::kActionUnitRotting);
    run(UpdateSequence::Naval, &mut m, sim_world);
    assert_eq!(ops(&m)[ops(&m).len() - 2], UpdateNote::Rotting);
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
        assert_eq!(ops(&m), vec![UpdateNote::Animal]);
    }
    // off the map: no step; a medic healing: the search and the work; regeneration
    let mut m = soldier();
    m.on_map = false;
    m.medic = true;
    m.goal_kind = Some(EEUnitGoalKind::kGoalHealUnit);
    m.regenerates = true;
    run(UpdateSequence::Land, &mut m, sim_world);
    let o = ops(&m);
    assert!(!o.contains(&UpdateNote::PhysicsStep));
    assert_eq!(
        o[o.len() - 4..].to_vec(),
        vec![UpdateNote::HealSearchTimer, UpdateNote::GoalWork, UpdateNote::Regenerate, UpdateNote::Done]
    );
    // a fish
    let mut m = soldier();
    m.unit_type = known::unit::RES_FISH;
    run(UpdateSequence::Naval, &mut m, sim_world);
    assert_eq!(ops(&m), vec![UpdateNote::ResourceUnit]);
}

#[test]
fn citizen_resamples_production_only_after_a_firing_callback() {
    let sim_world = &mut crate::World::new();
    let mut idle = soldier();
    idle.command = EEUnitActionID::kActionUnitRotting;
    run(UpdateSequence::LandCitizen, &mut idle, sim_world);
    assert!(!idle.started);
    let mut firing = soldier();
    firing.command = EEUnitActionID::kActionAttackLocation;
    run(UpdateSequence::LandCitizen, &mut firing, sim_world);
    assert!(firing.started);
    assert_eq!(firing.phases, idle.phases + 1);
}

#[test]
fn citizens_and_transports() {
    let sim_world = &mut crate::World::new();
    let mut m = soldier();
    m.after_animate = Some(EEUnitActionID::kActionAttackLocation);
    run(UpdateSequence::LandCitizen, &mut m, sim_world);
    assert_eq!(
        ops(&m),
        vec![
            UpdateNote::LastHitPoints,
            UpdateNote::PhysicsStep,
            UpdateNote::Effects,
            UpdateNote::ReloadTimer,
            UpdateNote::TargetSearchTimer,
            UpdateNote::CamouflageTimer,
            UpdateNote::Animate,
            UpdateNote::RefreshSound,
            UpdateNote::FireOnAttackFrame,
            UpdateNote::ContinueProduction,
            UpdateNote::UpdateCitizen,
        ]
    );
    // a naval citizen never fires; it rots
    let mut m = soldier();
    m.command = EEUnitActionID::kActionAttackEnemyUnit;
    run(UpdateSequence::NavalCitizen, &mut m, sim_world);
    assert!(!ops(&m).contains(&UpdateNote::FireOnAttackFrame));
    assert_eq!(*ops(&m).last().unwrap(), UpdateNote::UpdateCitizen);
    // the transports: the land one's wheels, the helicopter's orbitals, the fortress's teleporter power and no
    // wheels
    let mut m = soldier();
    m.regenerates = true;
    run(UpdateSequence::LandTransport, &mut m, sim_world);
    let o = ops(&m);
    assert_eq!(o[o.len() - 2..].to_vec(), vec![UpdateNote::Regenerate, UpdateNote::Wheels]);
    let mut m = soldier();
    run(UpdateSequence::HelicopterTransport, &mut m, sim_world);
    assert_eq!(*ops(&m).last().unwrap(), UpdateNote::Orbitals);
    let mut m = soldier();
    m.unit_type = known::unit::B_TELEPORTER;
    run(UpdateSequence::Fortress, &mut m, sim_world);
    let o = ops(&m);
    assert_eq!(o[0], UpdateNote::RegeneratePower);
    assert!(!o.contains(&UpdateNote::Wheels));
}

#[test]
fn teleporter_power_and_health_sample_share_the_fortress_opening() {
    let mut host = soldier();
    host.unit_type = known::unit::B_TELEPORTER;
    let movement = Read::Begin.prepare(UpdateSequence::Fortress, &mut host);
    assert_eq!(ops(&host), [UpdateNote::RegeneratePower, UpdateNote::LastHitPoints]);
    assert!(matches!(movement, Action::Move(true)));
}

#[test]
fn a_priest_converts_or_clears_its_conversion() {
    let sim_world = &mut crate::World::new();
    let mut m = soldier();
    m.command = EEUnitActionID::kActionConvertEnemyUnit;
    run(UpdateSequence::BasicPriest, &mut m, sim_world);
    let o = ops(&m);
    assert_eq!(o[1..4].to_vec(), vec![UpdateNote::PhysicsStep, UpdateNote::Turrets, UpdateNote::Orbitals]);
    assert_eq!(
        o[o.len() - 3..].to_vec(),
        vec![UpdateNote::Done, UpdateNote::RegeneratePower, UpdateNote::UpdateConversion]
    );
    // the resources rotting: nothing after the power
    let mut m = soldier();
    m.command = EEUnitActionID::kActionResourcesRotting;
    run(UpdateSequence::BasicPriest, &mut m, sim_world);
    assert_eq!(*ops(&m).last().unwrap(), UpdateNote::RegeneratePower);
    // otherwise: the start time cleared only when set, then the effects
    let mut m = soldier();
    m.conversion_start = 5;
    run(UpdateSequence::BasicPriest, &mut m, sim_world);
    let o = ops(&m);
    assert_eq!(
        o[o.len() - 3..].to_vec(),
        vec![UpdateNote::ClearConversionStart, UpdateNote::ReleaseConversionEffect, UpdateNote::HideConversionEffects]
    );
    let mut m = soldier();
    run(UpdateSequence::BasicPriest, &mut m, sim_world);
    assert!(!ops(&m).contains(&UpdateNote::ClearConversionStart));
}

#[test]
fn a_priest_resolves_conversion_cleanup_only_after_firing() {
    let sim_world = &mut crate::World::new();
    let mut host = soldier();
    host.command = EEUnitActionID::kActionAttackLocation;
    let kind = UpdateSequence::BasicPriest;
    let fire = Read::PriestCommand(77).prepare(kind, &mut host);
    assert_eq!(ops(&host), [UpdateNote::RegeneratePower]);
    host.log.clear();
    let next = fire.run(kind, 9, &mut host, sim_world).unwrap();
    assert_eq!(ops(&host), [UpdateNote::FireOnAttackFrame]);
    // The callback may have installed a conversion while the arena was free.
    host.conversion_start = 3;
    let cleanup = next.prepare(kind, &mut host);
    assert_eq!(ops(&host), [UpdateNote::FireOnAttackFrame, UpdateNote::ClearConversionStart]);
    assert!(cleanup.run(kind, 9, &mut host, sim_world).is_none());
    assert_eq!(&ops(&host)[2..], &[UpdateNote::ReleaseConversionEffect, UpdateNote::HideConversionEffects]);
}

#[test]
fn the_flight_time_and_state() {
    let sim_world = &mut crate::World::new();
    assert_eq!(flight_left(500, 30), 470);
    assert_eq!(flight_left(10, 30), 0);
    assert_eq!(flight_left(i32::MIN, 1), i32::MAX);
    // a flying plane: the time written, the state changed when a second was crossed
    let flying = |time: i32, state: TurnOrder, next: TurnOrder| {
        let mut m = soldier();
        m.command = EEUnitActionID::kActionClimb;
        m.flight_time = time;
        m.tick_ms = 100;
        m.physics_order = state;
        m.next_state = next;
        m
    };
    let mut m = flying(2050, TurnOrder::Right, TurnOrder::Left);
    run(UpdateSequence::Landable, &mut m, sim_world);
    assert_eq!(m.log[0], (UpdateNote::SetFlightTime, 1950, 0));
    assert!(m.log.contains(&(UpdateNote::SetPhysicsOrder, 0, 0)));
    // the same second: no change
    let mut m = flying(2550, TurnOrder::Right, TurnOrder::Left);
    run(UpdateSequence::Landable, &mut m, sim_world);
    assert!(!ops(&m).contains(&UpdateNote::SetPhysicsOrder));
    // the last second: a change
    let mut m = flying(550, TurnOrder::Right, TurnOrder::Left);
    run(UpdateSequence::Landable, &mut m, sim_world);
    assert!(m.log.contains(&(UpdateNote::SetPhysicsOrder, 0, 0)));
    // from straight ahead to a circle at once, and back at once
    let mut m = flying(2550, TurnOrder::Ahead, TurnOrder::Left);
    run(UpdateSequence::Landable, &mut m, sim_world);
    assert!(m.log.contains(&(UpdateNote::SetPhysicsOrder, 0, 0)));
    let mut m = flying(2550, TurnOrder::Left, TurnOrder::Ahead);
    run(UpdateSequence::Landable, &mut m, sim_world);
    assert!(m.log.contains(&(UpdateNote::SetPhysicsOrder, 5, 0)));
    // facing an enemy holds the landable's state, not the air animal's
    let mut m = flying(2050, TurnOrder::Right, TurnOrder::Left);
    m.command = EEUnitActionID::kActionFaceEnemyUnit;
    run(UpdateSequence::Landable, &mut m, sim_world);
    assert!(!ops(&m).contains(&UpdateNote::SetPhysicsOrder));
    let mut m = flying(2050, TurnOrder::Right, TurnOrder::Left);
    m.command = EEUnitActionID::kActionFaceEnemyUnit;
    run(UpdateSequence::AirAnimal, &mut m, sim_world);
    assert!(ops(&m).contains(&UpdateNote::SetPhysicsOrder));
    // circling: no state asked; nature's landable keeps its time, the air animal does not; idle: nothing
    let mut m = flying(2050, TurnOrder::Right, TurnOrder::Left);
    m.command = EEUnitActionID::kActionCircle;
    run(UpdateSequence::Landable, &mut m, sim_world);
    assert!(!ops(&m).contains(&UpdateNote::NextFlightState));
    let mut m = flying(2050, TurnOrder::Right, TurnOrder::Left);
    m.owner = 0;
    run(UpdateSequence::Landable, &mut m, sim_world);
    assert!(!ops(&m).contains(&UpdateNote::SetFlightTime));
    let mut m = flying(2050, TurnOrder::Right, TurnOrder::Left);
    m.owner = 0;
    run(UpdateSequence::AirAnimal, &mut m, sim_world);
    assert!(ops(&m).contains(&UpdateNote::SetFlightTime));
    let mut m = flying(2050, TurnOrder::Right, TurnOrder::Left);
    m.cinematic = true;
    m.command = EEUnitActionID::kActionIdle;
    run(UpdateSequence::Landable, &mut m, sim_world);
    assert_eq!(ops(&m)[0], UpdateNote::GoalQueues);
}

#[test]
fn fading_out_in_space() {
    let sim_world = &mut crate::World::new();
    let mut fade = |z: f32| {
        let mut m = soldier();
        m.command = EEUnitActionID::kActionFadingOutInSpace;
        m.position_z = z;
        run(UpdateSequence::Landable, &mut m, sim_world);
        let opacity = m.log.iter().find(|l| l.0 == UpdateNote::OpacityChain).map(|l| f32::from_bits(l.1 as u32));
        (opacity, m.phases)
    };
    let (opacity, phases) = fade(-3.0);
    assert_eq!(fade(1.0), (None, phases));
    assert_eq!(fade(0.0), (None, phases));
    assert_eq!(opacity, Some(1.0f32 - -3.0f32 * -0.16666667f32));
    assert_eq!(opacity.unwrap().to_bits(), 0.5f32.to_bits());
}

fn building_mock() -> Mock {
    Mock { owner: 2, hit_points: 100, on_map: true, ..Default::default() }
}

#[test]
fn buildings() {
    let sim_world = &mut crate::World::new();
    // a standing wall: the camouflage under the calamity only
    let mut m = building_mock();
    m.family = known::family::WALLS;
    run(UpdateSequence::Building, &mut m, sim_world);
    assert!(m.log.is_empty());
    m.calamity_camouflage = true;
    run(UpdateSequence::Building, &mut m, sim_world);
    assert_eq!(ops(&m), vec![UpdateNote::CamouflageTimer]);
    // a dead house updates as a building; an armed one as armed; a priest building as armed
    let mut m = building_mock();
    m.unit_type = known::unit::B_HOUSE;
    m.hit_points = 0;
    run(UpdateSequence::Building, &mut m, sim_world);
    assert_eq!(ops(&m), vec![UpdateNote::UpdateArmed]);
    let mut m = building_mock();
    m.class_unarmed = true;
    m.is_priest = true;
    run(UpdateSequence::Building, &mut m, sim_world);
    assert_eq!(ops(&m), vec![UpdateNote::UpdateArmed]);
    // an unarmed capitol with power, stepping
    let mut m = building_mock();
    m.class_unarmed = true;
    m.unit_type = known::unit::B_CAPITOL;
    m.stats_power = 3;
    m.physics_action = 2;
    m.physics_model = true;
    run(UpdateSequence::Building, &mut m, sim_world);
    assert_eq!(
        ops(&m),
        vec![UpdateNote::PhysicsStep, UpdateNote::Done, UpdateNote::RegeneratePower, UpdateNote::UpdateBuilding]
    );
    // the missile base is unarmed by its type
    let mut m = building_mock();
    m.unit_type = known::unit::CP_MISSILE_BASE;
    run(UpdateSequence::Building, &mut m, sim_world);
    assert_eq!(ops(&m), vec![UpdateNote::UpdateBuilding]);
}

#[test]
fn the_robotic_farm_harvests() {
    let sim_world = &mut crate::World::new();
    let mut farm = |game: u32, graze: u32, built: bool| {
        let mut m = building_mock();
        m.unit_type = known::unit::B_ROBOTIC_FARM;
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
            (UpdateNote::AddResource, i64::from(ResourceType::FOOD.raw()), 1),
            (UpdateNote::SavedGroupsReset, 0, 0),
            (UpdateNote::SetGrazeTime, 11_500, 0)
        ]
    );
    let early = farm(9_999, 10_000, true);
    assert_eq!(m.phases, early.phases);
    assert_eq!(early.log.len(), 1);
    assert_eq!(farm(10_000, 10_000, false).log.len(), 1);
    // the times compare unsigned
    assert_eq!(farm(u32::MAX, 10_000, true).log.last(), Some(&(UpdateNote::SetGrazeTime, 1499, 0)));
    assert_eq!(farm(0, u32::MAX, true).log.len(), 1);
}

#[test]
fn the_gate_opens_and_closes() {
    let sim_world = &mut crate::World::new();
    let mut gate_at = |command: EEUnitActionID, open: f32, first: bool, next: bool| {
        let mut m = building_mock();
        m.command = command;
        m.open_fraction = open;
        m.first_part = first;
        m.has_next_part = next;
        m.family = known::family::WALLS;
        run(UpdateSequence::Gate, &mut m, sim_world);
        m.log.iter().find(|l| l.0 == UpdateNote::SetOpenFraction).map(|l| f32::from_bits(l.1 as u32))
    };
    assert_eq!(gate_at(EEUnitActionID::kActionOpening, 0.4, true, true), Some(0.4f32 + 0.2f32));
    assert_eq!(gate_at(EEUnitActionID::kActionOpening, 0.9, true, true), Some(1.0));
    assert_eq!(gate_at(EEUnitActionID::kActionClosing, 0.1, true, true), Some(0.0));
    assert_eq!(gate_at(EEUnitActionID::kActionClosing, 0.5, true, true), Some(0.5f32 - 0.2f32));
    assert_eq!(gate_at(EEUnitActionID::kActionClosing, 0.5, false, true), None);
    assert_eq!(gate_at(EEUnitActionID::kActionClosing, 0.5, true, false), None);
    assert_eq!(gate_at(EEUnitActionID::kActionIdle, 0.5, true, true), None);
}

#[test]
fn harvesting_refreshes_the_recipient_and_delay_after_each_callback() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock {
        command: EEUnitActionID::kActionGatherResource,
        mine: true,
        after_depletion: Some((7, ResourceType::STONE)),
        after_credit: Some(73),
        ..building_mock()
    };
    run(UpdateSequence::MiningBuilding, &mut m, sim_world);
    assert_eq!(m.credited_owner, Some(7));
    assert_eq!(
        m.log[1..],
        [(UpdateNote::DepleteMine, 0, 0), (UpdateNote::AddResource, 4, 1), (UpdateNote::SetWorkTimer, 73, 0)]
    );
}

#[test]
fn ambient_countdown_and_part_updates_share_one_borrow() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock { command: EEUnitActionID::kActionUnitRotting, ..Default::default() };
    run(UpdateSequence::Ambient, &mut m, sim_world);
    assert_eq!(m.phases, 1);
    assert_eq!(m.log, vec![(UpdateNote::Rotting, 0, 0), (UpdateNote::SetPartsRotting, 1234, 0)]);
}

#[test]
fn the_mine_works() {
    let sim_world = &mut crate::World::new();
    let mut mine = |timer: i32, tick: i32, has_mine: bool| {
        let mut m = building_mock();
        m.command = EEUnitActionID::kActionGatherResource;
        m.work_timer = timer;
        m.tick_ms = tick;
        m.mine = has_mine;
        m.mine_resource_type = ResourceType::GOLD;
        m.gather_time_2 = 4000;
        run(UpdateSequence::MiningBuilding, &mut m, sim_world);
        m.log[1..].to_vec()
    };
    assert_eq!(mine(500, 100, true), vec![(UpdateNote::SetWorkTimer, 400, 0)]);
    assert_eq!(mine(50, 100, true), vec![(UpdateNote::SetWorkTimer, 0, 0)]);
    assert_eq!(mine(5, 0, true), vec![(UpdateNote::SetWorkTimer, 4, 0)]);
    assert_eq!(
        mine(0, 100, true),
        vec![(UpdateNote::DepleteMine, 0, 0), (UpdateNote::AddResource, 5, 1), (UpdateNote::SetWorkTimer, 4000, 0)]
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
    assert_eq!(
        ops(&m),
        vec![UpdateNote::PhysicsStep, UpdateNote::RefreshSound, UpdateNote::Regenerate, UpdateNote::UpdateArmed]
    );
    let mut m = building_mock();
    m.regenerates = true;
    run(UpdateSequence::NavalBuilding, &mut m, sim_world);
    assert_eq!(ops(&m), vec![UpdateNote::RefreshSound, UpdateNote::UpdateArmed]);
    let mut m = building_mock();
    run(UpdateSequence::Ambient, &mut m, sim_world);
    assert!(m.log.is_empty());
    m.command = EEUnitActionID::kActionUnitRotting;
    run(UpdateSequence::Ambient, &mut m, sim_world);
    assert_eq!(m.log, vec![(UpdateNote::Rotting, 0, 0), (UpdateNote::SetPartsRotting, 1234, 0)]);
}

#[test]
fn spaceships_submarines_and_helicopters() {
    let sim_world = &mut crate::World::new();
    let mut m = soldier();
    m.regenerates = true;
    run(UpdateSequence::Spaceship, &mut m, sim_world);
    let o = ops(&m);
    assert_eq!(o[1..4].to_vec(), vec![UpdateNote::PhysicsStep, UpdateNote::Turrets, UpdateNote::Orbitals]);
    assert!(!o.contains(&UpdateNote::Effects));
    assert_eq!(o[o.len() - 3..].to_vec(), vec![UpdateNote::RegeneratePower, UpdateNote::Regenerate, UpdateNote::Done]);
    let mut m = soldier();
    run(UpdateSequence::SubmergedNaval, &mut m, sim_world);
    let o = ops(&m);
    assert_eq!(o[1..3].to_vec(), vec![UpdateNote::PhysicsStep, UpdateNote::Effects]);
    let mut m = soldier();
    m.command = EEUnitActionID::kActionWaitForReload;
    run(UpdateSequence::Helicopter, &mut m, sim_world);
    let o = ops(&m);
    assert_eq!(o[1..3].to_vec(), vec![UpdateNote::PhysicsStep, UpdateNote::Orbitals]);
    assert!(m.log.contains(&(UpdateNote::FireOnAttackFrame, 77, 9)));
}

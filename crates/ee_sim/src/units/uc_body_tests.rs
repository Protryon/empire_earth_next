use super::*;
use crate::combat::captured::FormulaTrace;
use crate::game_ids::ResourceType;
use crate::ids::{GoalId, UnitClassHandle, UnitHandle};
use crate::unit_ids::EEUnitActionID;
use crate::world::graphic_effects::GraphicEffectId;
use std::collections::BTreeMap;

/// A unit that no table holds.
const fn u(number: usize) -> Option<UnitHandle> {
    Some(UnitHandle::fixture(number))
}

fn class(number: usize) -> Option<UnitClassHandle> {
    Some(UnitClassHandle::fixture(number))
}

type MaybeClass = Option<UnitClassHandle>;

/// Records the unit changes and ordered callbacks for one update.
#[derive(Default)]
struct Mock {
    attack_frame_reads: Vec<(Option<UnitHandle>, usize)>,
    animation_models: Vec<(Option<UnitHandle>, u32)>,

    healing_reads: Vec<Option<UnitHandle>>,
    next_parts: BTreeMap<Option<UnitHandle>, Option<UnitHandle>>,
    pub assigned: Vec<(Option<UnitHandle>, GoalId)>,
    pub owners: Vec<(Option<UnitHandle>, Option<UnitHandle>)>,
    pub attacks: Vec<[f32; 3]>,
    playing: Option<u32>,
    audio_samples: usize,
    audio_view_checks: usize,
    audible: bool,
    queries: Vec<(Option<UnitClassHandle>, Option<UnitHandle>, u64)>,
    adjusted: Vec<(Option<UnitHandle>, [f32; 3])>,
    command_after_audio: Option<EEUnitActionID>,

    disabled: bool,
    makes: Option<Option<UnitClassHandle>>,
    researched: Vec<Option<UnitHandle>>,
    continued: Vec<Option<UnitHandle>>,
    produced: Vec<(Option<UnitClassHandle>, Option<UnitHandle>, Option<UnitClassHandle>)>,
    spawned: Vec<(MaybeClass, Option<UnitHandle>, [i32; 2], i32)>,
    goal: Option<GoalId>,
    path_dropped: bool,
    in_range: bool,
    graphic: Option<(crate::world::graphic_effects::GraphicEffectId, u32)>,
    created: EffectCreated,
    old_handle: EffectHandle,
    heal_changes: Vec<(Option<UnitHandle>, EffectHandle)>,
    requests: Vec<EffectRequest<'static>>,
    emitted: Vec<EffectRequest<'static>>,

    pub frame: u32,
    pub rot_time: i32,
    pub ticks: Vec<TickCall>,
    pub foundation_reads: Vec<Option<UnitHandle>>,
    pub life: std::collections::VecDeque<bool>,
    pub life_reads: Vec<Option<UnitHandle>>,
    pub production: i32,
    pub instant: bool,
    pub number: u32,
    pub animations: Vec<(Option<UnitHandle>, u32)>,

    command: EEUnitActionID,
    stopped_effects: Vec<Option<UnitHandle>>,
    clock: crate::units::rec::Tick,
    started: Vec<(Option<UnitHandle>, EEUnitActionID)>,
    changed: Vec<Option<UnitHandle>>,
    coords: [i32; 2],
    physics: bool,
    edits: Vec<(Option<UnitHandle>, UnitEdit)>,
}

impl Mock {
    pub fn with_life(mut self, living: &[bool]) -> Self {
        self.life = living.iter().copied().collect();
        self
    }
    pub fn with_production(mut self, time: i32) -> Self {
        self.production = time;
        self
    }
    pub fn with_number(mut self, number: u32) -> Self {
        self.number = number;
        self
    }
    pub fn with_instant_build(mut self) -> Self {
        self.instant = true;
        self
    }

    fn with_command(mut self, command: EEUnitActionID) -> Self {
        self.command = command;
        self
    }
    pub fn with_ms(mut self, ms: i32) -> Self {
        self.clock.ms = ms;
        self
    }
    fn with_count(mut self, count: u32) -> Self {
        self.clock.number = count;
        self
    }
    fn with_coords(mut self, x: i32, y: i32) -> Self {
        self.coords = [x, y];
        self
    }
}

impl BuildingHost for Mock {
    fn complete_research(&mut self, unit: Option<UnitHandle>) -> Option<Option<UnitClassHandle>> {
        self.researched.push(unit);
        self.makes
    }
    fn finish_production(
        &mut self,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        made: Option<UnitClassHandle>,
        _sim_world: &mut crate::World,
    ) -> bool {
        self.produced.push((class, unit, made));
        false
    }
}

impl crate::units::uc_body::TickHost for Mock {
    fn step_physics(
        &mut self,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        _sim_world: &mut crate::World,
    ) {
        self.ticks.push(TickCall::Physics(class, unit));
    }
    fn advance_camouflage(
        &mut self,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        _sim_world: &mut crate::World,
    ) {
        self.ticks.push(TickCall::Camouflage(class, unit));
    }
    fn advance_effects(
        &mut self,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        _sim_world: &mut crate::World,
    ) {
        self.ticks.push(TickCall::Effects(class, unit));
    }
}

impl crate::units::uc_body::TileSpawn for Mock {
    fn spawn_on_tile(
        &mut self,
        class: Option<UnitClassHandle>,
        creator: Option<UnitHandle>,
        tile: [i32; 2],
        player: crate::ids::PlayerId,
        _sim_world: &mut crate::World,
    ) -> Option<UnitHandle> {
        self.spawned.push((class, creator, tile, player.raw().into()));
        Some(UnitHandle::fixture(8))
    }
}
impl Mock {
    fn heal_target(&self, goal: Option<GoalId>) -> Option<UnitHandle> {
        assert_eq!(goal, Some(GoalId::fixture(7)));
        if self.animations.is_empty() {
            u(9)
        } else {
            u(10)
        }
    }
}
impl crate::units::uc_body::UnitActionHost for Mock {
    fn start_heal_effect(&mut self, unit: Option<UnitHandle>, goal: Option<GoalId>) {
        let Some(graphic) = self.graphic else { return };
        let created = if let Some(request) = heal_request(unit, graphic, || self.heal_target(goal)) {
            self.requests.push(request);
            self.created
        } else {
            EffectCreated::default()
        };
        if let Some(effect) = replacement_heal_effect(created, self.old_handle) {
            self.heal_changes.push((unit, effect));
        }
    }
    fn sound_parameters(&mut self, UnitSound { class, unit, sound }: UnitSound, _sim_world: &crate::World) -> [f32; 3] {
        self.queries.push((class, unit, sound.raw_u64()));
        [0.5, 0., 0.]
    }
    fn can_reach_patient(&self, unit: Option<UnitHandle>, goal: Option<GoalId>) -> bool {
        let target = self.heal_target(goal);
        assert!(self.path_dropped);
        assert_eq!((unit, target), (u(1), u(9)));
        self.in_range
    }
}

impl UcHost for Mock {
    fn idle_draw(&mut self) -> f32 {
        ee_base::random::LcgRandom::default().generate()
    }
    fn animation_clock(
        &mut self,
        _: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        input: &mut crate::units::animate::EeUnitsAnimateIn,
        sim_world: &crate::World,
    ) {
        input.tick_ms = self.tick_ms() as u32;
        input.time = 0;
        input.frame = self.animation_frame(unit, sim_world);
    }
    fn regeneration_input(
        &mut self,
        unit: Option<UnitHandle>,
        garrison: bool,
        _sim_world: &crate::World,
    ) -> Option<(crate::combat::EeCombatRegenerateIn, FormulaTrace)> {
        assert!(garrison);
        self.healing_reads.push(unit);
        None
    }
    fn next_part(&mut self, u: Option<UnitHandle>) -> Option<UnitHandle> {
        self.next_parts.get(&u).copied().flatten()
    }
    fn muzzle_flash(&mut self, unit: Option<UnitHandle>, _sim_world: &crate::World) -> Option<GraphicEffectId> {
        assert_eq!(unit, Some(UnitHandle::fixture(9)));
        GraphicEffectId::from_handle(3)
    }
    fn set_projectile_owner(&mut self, shot: Option<UnitHandle>, owner: Option<UnitHandle>) {
        self.owners.push((shot, owner));
    }
    fn assign_unit_goal(&mut self, unit: Option<UnitHandle>, goal: GoalId, _sim_world: &mut crate::World) {
        self.assigned.push((unit, goal));
    }
    fn ground_attack(&mut self, location: [f32; 3]) -> GoalId {
        self.attacks.push(location);
        GoalId::fixture(77)
    }

    fn unit_audio(&self, _: Option<UnitHandle>) -> crate::units::audio::UnitAudio {
        Default::default()
    }
    fn playing_sample(&mut self, _: &crate::units::audio::UnitAudio) -> u32 {
        self.audio_samples += 1;
        self.playing.unwrap()
    }
    fn sound_in_view(&mut self, _: Option<UnitHandle>) -> bool {
        self.audio_view_checks += 1;
        self.audible
    }
    fn model_sounds(&self, _: Option<UnitHandle>, _: Option<usize>) -> [Option<crate::ids::SoundObjectHandle>; 2] {
        [70, 80].map(crate::ids::SoundObjectHandle::from_raw)
    }
    fn sample_id(&self, _: &crate::units::audio::Sounds, sound: crate::ids::SoundObjectHandle) -> u32 {
        if sound.raw() == 80 {
            9
        } else {
            7
        }
    }
    fn adjust_sound(&mut self, source: UnitSound, sim_world: &crate::World) {
        let params = self.sound_parameters(source, sim_world);
        self.adjusted.push((source.unit, params));
        if let Some(command) = self.command_after_audio.take() {
            self.command = command;
        }
    }

    fn building_disabled(&mut self, unit: Option<UnitHandle>, _sim_world: &crate::World) -> bool {
        assert_eq!(unit, Some(UnitHandle::fixture(1)));
        self.disabled
    }
    fn continue_production(&mut self, unit: Option<UnitHandle>) {
        self.continued.push(unit);
    }
    fn is_land_building(&mut self, _: Option<UnitClassHandle>, _sim_world: &crate::World) -> bool {
        false
    }
    fn unit_player_id(&mut self, unit: Option<UnitHandle>, _sim_world: &crate::World) -> crate::ids::PlayerId {
        assert_eq!(unit, Some(UnitHandle::fixture(1)));
        crate::ids::PlayerId::new(3).unwrap()
    }

    fn complex_handle(&mut self, unit: Option<UnitHandle>, _sim_world: &crate::World) -> Option<UnitHandle> {
        assert_eq!(unit, Some(UnitHandle::fixture(8)));
        Some(UnitHandle::fixture(9))
    }
    fn current_goal(&mut self, unit: Option<UnitHandle>, _sim_world: &crate::World) -> Option<GoalId> {
        assert_eq!(unit, Some(UnitHandle::fixture(1)));
        assert!(!self.path_dropped);
        self.goal
    }
    fn goal_type(&mut self, goal: Option<GoalId>, _sim_world: &crate::World) -> Option<EEUnitGoalKind> {
        assert_eq!(goal, Some(GoalId::fixture(7)));
        Some(crate::unit_ids::EEUnitGoalKind::kGoalHealUnit)
    }
    fn drop_unit_path(&mut self, unit: Option<UnitHandle>) {
        assert_eq!(unit, Some(UnitHandle::fixture(1)));
        self.path_dropped = true;
    }

    fn emit_effect_at(&mut self, request: EffectRequest<'static>, _sim_world: &mut crate::World) {
        self.emitted.push(request);
    }
    fn cinematic(&self) -> bool {
        false
    }
    fn attack_animation(&mut self, unit: Option<UnitHandle>) -> crate::units::animate::EeUnitsAnimateIn {
        self.attack_frame_reads.push((unit, self.animation_models.len()));
        let mut frames = crate::units::animate::EeUnitsAnimateIn { state: 3, ..Default::default() };
        self.animation_model(unit, &mut frames);
        frames
    }
    fn animation_model(&mut self, unit: Option<UnitHandle>, model: &mut crate::units::animate::EeUnitsAnimateIn) {
        self.animation_models.push((unit, model.state));
    }
    fn animation_progress(&mut self, _: Option<UnitHandle>) -> (u32, bool, u32) {
        (0, false, self.frame)
    }
    fn animation_frame(&mut self, _: Option<UnitHandle>, _sim_world: &crate::World) -> u32 {
        self.frame
    }
    fn foundation(&mut self, unit: Option<UnitHandle>, _sim_world: &crate::World) -> bool {
        self.foundation_reads.push(unit);
        false
    }

    fn advance_orbitals(&mut self, unit: Option<UnitHandle>, _sim_world: &mut crate::World) {
        self.ticks.push(TickCall::Orbitals(unit));
    }

    fn advance_rot(&mut self, unit: Option<UnitHandle>) -> i32 {
        self.ticks.push(TickCall::Rot(unit));
        self.rot_time
    }
    fn decay_resources(&mut self, unit: Option<UnitHandle>) {
        self.ticks.push(TickCall::Resources(unit));
    }
    fn advance_combat_timers(&mut self, unit: Option<UnitHandle>, _sim_world: &mut crate::World) {
        self.ticks.push(TickCall::CombatTimers(unit));
    }
    fn living(&mut self, unit: Option<UnitHandle>, _sim_world: &crate::World) -> bool {
        self.life_reads.push(unit);
        self.life.pop_front().unwrap_or(false)
    }
    fn sound_schedule(&self, unit: Option<UnitHandle>) -> Option<crate::units::uc_body::SoundSchedule> {
        self.playing.map(|_| SoundSchedule { tick: self.clock.number, id: self.number, audio: self.unit_audio(unit) })
    }
    fn instant_build(&self, _unit: Option<UnitHandle>, _sim_world: &crate::World) -> bool {
        self.instant
    }
    fn production_time(&self, _unit: Option<UnitHandle>, _sim_world: &crate::World) -> i32 {
        self.production
    }
    fn play_animation(&mut self, unit: Option<UnitHandle>, animation: u32, _sim_world: &mut crate::World) {
        self.animations.push((unit, animation));
    }

    fn unit_command(&mut self, _: Option<UnitHandle>, _sim_world: &crate::World) -> EEUnitActionID {
        self.command
    }
    fn stop_unit_effect(&mut self, unit: Option<UnitHandle>, _sim_world: &mut crate::World) {
        self.stopped_effects.push(unit)
    }
    fn tick_ms(&mut self) -> i32 {
        self.clock.ms
    }
    fn start_unit_action(&mut self, u: Option<UnitHandle>, a: EEUnitActionID, _sim_world: &mut crate::World) {
        self.started.push((u, a))
    }
    fn unit_action_changed(&mut self, u: Option<UnitHandle>, _sim_world: &mut crate::World) {
        self.changed.push(u)
    }

    fn physical_position(&mut self, unit: Option<UnitHandle>, _sim_world: &crate::World) -> [f32; 3] {
        assert_eq!(unit, Some(UnitHandle::fixture(1)));
        [1., 2., -1.]
    }
    fn on_map(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> bool {
        self.tile_coords(unit, sim_world)[0] != -10000
    }
    fn tile_coords(&mut self, _unit: Option<UnitHandle>, _sim_world: &crate::World) -> [i32; 2] {
        self.coords
    }
    fn class_profile(
        &mut self,
        _: Option<UnitClassHandle>,
        _sim_world: &crate::World,
    ) -> crate::units::uc_create::ClassProfile {
        crate::units::uc_create::ClassProfile { physics: self.physics, ..Default::default() }
    }
    fn edit_unit(
        &mut self,
        unit: impl Into<crate::units::rec::UnitRef>,
        edit: UnitEdit,
        _sim_world: &mut crate::World,
    ) {
        let unit = unit.into().handle;
        self.edits.push((unit, edit));
    }
}

#[test]
fn heal_step_drops_path_even_when_patient_has_moved_out_of_range() {
    use crate::units::step::UnitStep;
    use crate::world::{GoalKind, Unit};
    let mut world = crate::World::new();
    let (target, handle) = world.units_mut().insert(Box::new(Unit::new(true)), false);
    let goal = world.goals_mut().alloc(crate::unit_ids::EEUnitGoalKind::kGoalHealUnit, true, 9);
    world.goals_mut().set_kind_state(
        goal,
        GoalKind::Heal(crate::combat::goal_heal::EeCombatHealGoal { target: Some(handle), ..Default::default() }),
    );
    let mut healer = Box::new(Unit::new(true));
    healer.complex.goal_state = Some(goal);
    let (id, unit) = world.units_mut().insert(healer, false);
    assert_eq!(UnitStep::new(&mut world, unit, false).begin_heal(), Some(goal));
    world.units_mut().get_mut(target).unwrap().physical_model.location.m[0][3] = 10.;
    world.units_mut().get_mut(id).unwrap().complex.collision_resolution_count = 3.;
    assert_eq!(UnitStep::new(&mut world, unit, false).begin_heal(), None);
    assert_eq!(world.units().get(id).unwrap().complex.collision_resolution_count, 0.);
}

#[test]
fn heal_needs_a_goal_in_range() {
    let sim_world = &mut crate::World::new();
    for goal in [None, Some(GoalId::fixture(7))] {
        let mut h = Mock { goal, ..Default::default() };
        heal(&mut h, Some(UnitClassHandle::fixture(100)), Some(UnitHandle::fixture(1)), sim_world);
        assert!(h.path_dropped);
        assert!(h.animations.is_empty() && h.requests.is_empty() && h.emitted.is_empty());
    }
}

#[test]
fn heal_draws_its_effect_by_kind_and_keeps_the_handle() {
    let sim_world = &mut crate::World::new();
    let base = |kind| Mock {
        goal: Some(GoalId::fixture(7)),
        in_range: true,
        graphic: crate::world::graphic_effects::GraphicEffectId::from_handle(30).map(|graphic| (graphic, kind)),
        created: EffectCreated { result: 0, handle: EffectHandle(55) },
        ..Default::default()
    };
    let mut h = base(0x21);
    heal(&mut h, Some(UnitClassHandle::fixture(100)), Some(UnitHandle::fixture(1)), sim_world);
    assert_eq!(
        h.requests,
        [EffectRequest {
            graphic_effect: GraphicEffectId::from_handle(30),
            place: EffectPlace::BetweenUnits { from: Some(UnitHandle::fixture(1)), to: Some(UnitHandle::fixture(10)) }
        }]
    );
    assert!(h.emitted.is_empty());
    assert_eq!(h.heal_changes, [(u(1), EffectHandle(55))]);
    assert_eq!(h.animations, [(u(1), 3)]);
    let mut h = base(0x2c);
    h.old_handle = EffectHandle(55);
    heal(&mut h, Some(UnitClassHandle::fixture(100)), Some(UnitHandle::fixture(1)), sim_world);
    assert_eq!(
        h.requests,
        [EffectRequest {
            graphic_effect: GraphicEffectId::from_handle(30),
            place: EffectPlace::Unit {
                unit: Some(UnitHandle::fixture(10)),
                keeps_unit: false,
                tag_point: 0,
                goal_index: 0
            }
        }]
    );
    assert!(h.heal_changes.is_empty(), "the same handle is not stored again");
    let mut h = base(0x14);
    h.created.result = 1;
    heal(&mut h, Some(UnitClassHandle::fixture(100)), Some(UnitHandle::fixture(1)), sim_world);
    assert_eq!(h.requests.len(), 1);
    assert!(h.heal_changes.is_empty(), "a failed creation keeps the old handle");
    let mut h = base(0x11);
    h.old_handle = EffectHandle(99);
    heal(&mut h, Some(UnitClassHandle::fixture(100)), Some(UnitHandle::fixture(1)), sim_world);
    assert!(h.requests.is_empty());
    assert_eq!(h.heal_changes, [(u(1), EffectHandle(0))]);
}

#[test]
fn building_production_counts_down_and_produces() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default().with_production(30).with_life(&[true]).with_ms(50);
    h.makes = Some(Some(UnitClassHandle::fixture(40)));
    update_building(&mut h, Some(UnitClassHandle::fixture(100)), Some(UnitHandle::fixture(1)), sim_world);
    assert_eq!(h.produced, [(class(100), u(1), class(40))]);
    assert!(h.edits.contains(&(u(1), UnitEdit::ProductionTime(5000))), "a failed production waits 5 s");
    // the garrison's healing (uc_anim.rs) reads the healing points first: none here
    assert_eq!(h.healing_reads, [u(1)]);
    // a technology is researched at once; a disabled living building does nothing
    let mut h = Mock::default().with_production(30).with_life(&[true]).with_instant_build();
    update_building(&mut h, Some(UnitClassHandle::fixture(100)), Some(UnitHandle::fixture(1)), sim_world);
    assert_eq!(h.researched, [u(1)]);
    assert_eq!(h.stopped_effects, [u(1)]);
    assert_eq!(h.continued, [u(1)]);
    assert!(h.edits.contains(&(u(1), UnitEdit::ProductionTime(0))));
    let mut h = Mock::default().with_life(&[true]);
    h.disabled = true;
    update_building(&mut h, Some(UnitClassHandle::fixture(100)), Some(UnitHandle::fixture(1)), sim_world);
    assert!(h.continued.is_empty());
    assert!(h.ticks.is_empty());
    assert!(h.edits.is_empty() && h.healing_reads.is_empty());
    assert_eq!(h.life_reads, [u(1)]);
}

#[test]
fn a_rotting_building_rots_its_parts() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default().with_command(EEUnitActionID::kActionUnitRotting);
    h.rot_time = 900;
    h.next_parts.extend([(u(1), u(2)), (u(2), u(3))]);
    update_building(&mut h, Some(UnitClassHandle::fixture(100)), Some(UnitHandle::fixture(1)), sim_world);
    assert_eq!(h.edits, [(u(2), UnitEdit::RottingTime(900)), (u(3), UnitEdit::RottingTime(900))]);
}

#[test]
fn an_animal_fires_on_its_attack_frames() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default().with_command(EEUnitActionID::kActionWaitForReload).with_coords(-10000, 0);
    h.frame = 12;
    h.physics = true;
    update_animal(&mut h, Some(UnitClassHandle::fixture(100)), Some(UnitHandle::fixture(1)), sim_world);
    // The animation clock sees its model before the attack set is chosen and read.
    assert_eq!(h.attack_frame_reads, [(u(1), 1)]);
    assert_eq!(h.animation_models, [(u(1), 0), (u(1), 3)]);
    assert_eq!(
        h.ticks,
        [
            TickCall::Effects(Some(UnitClassHandle::fixture(100)), Some(UnitHandle::fixture(1))),
            TickCall::CombatTimers(Some(UnitHandle::fixture(1)))
        ],
        "off-map animal skips physics"
    );
}

#[test]
fn sound_visibility_keeps_the_scheduled_frame_without_a_live_unit() {
    let mut world = crate::World::new();
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.physical_model.frame = 13;
    let (id, _) = world.units_mut().insert(unit, false);
    let view = SoundView::read(&world, &world.units().get(id).unwrap().physical_model);
    world.units_mut().remove(id);
    assert_eq!(view.frame, 13);
    let session = std::sync::Arc::downgrade(&world.shared);
    drop(world);
    assert!(session.upgrade().is_none());
    assert!(!view.visible(&Default::default()));
}

#[test]
fn voice_adjustment_precedes_the_command_and_decay_read() {
    let sim_world = &mut crate::World::new();
    let mut h =
        Mock { playing: Some(9), command_after_audio: Some(EEUnitActionID::kActionUnitRotting), ..Default::default() }
            .with_count(21)
            .with_number(42);
    assert_eq!(
        h.finish_tick(
            UnitHandle::fixture(1).into(),
            Some(Some(UnitClassHandle::fixture(100))),
            Some(CommandTick::Body),
            sim_world
        ),
        EEUnitActionID::kActionUnitRotting
    );
    assert_eq!(h.adjusted.len(), 1);
    assert_eq!(h.ticks, [TickCall::Rot(Some(UnitHandle::fixture(1)))]);
}

#[test]
fn silent_or_removed_units_need_no_audio_callback() {
    let mut world = crate::World::new();
    let (id, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    assert!(!refresh_voice(&mut world, unit.into(), None));
    world.units_mut().remove(id);
    assert!(!refresh_voice(&mut world, unit.into(), None));
}

#[test]
fn the_sound_is_refreshed_on_its_ticks() {
    let sim_world = &mut crate::World::new();
    let base = || Mock { playing: Some(9), ..Default::default() }.with_count(21).with_number(42);
    let mut h = base();
    refresh_sound(&mut h, Some(UnitClassHandle::fixture(100)), UnitHandle::fixture(1), sim_world);
    assert_eq!(h.audio_view_checks, 0, "42 and 21 agree mod 21");
    assert_eq!(h.queries, [(class(100), u(1), 80)]);
    assert_eq!(h.adjusted, [(u(1), [0.5, 0., 0.])]);
    let mut h = base().with_count(22);
    refresh_sound(&mut h, Some(UnitClassHandle::fixture(100)), UnitHandle::fixture(1), sim_world);
    assert_eq!((h.audio_view_checks, h.audio_samples), (0, 0), "not this unit's tick");
    let mut h = base().with_count(24);
    refresh_sound(&mut h, Some(UnitClassHandle::fixture(100)), UnitHandle::fixture(1), sim_world);
    assert_eq!((h.audio_view_checks, h.audio_samples), (1, 0), "offscreen");
    h.audible = true;
    h.playing = Some(7);
    refresh_sound(&mut h, Some(UnitClassHandle::fixture(100)), UnitHandle::fixture(1), sim_world);
    assert_eq!(h.queries, [(class(100), u(1), 70)]);
    h.playing = None;
    refresh_sound(&mut h, Some(UnitClassHandle::fixture(100)), UnitHandle::fixture(1), sim_world);
    assert_eq!(h.audio_view_checks, 2, "inactive voices skip the camera test");
}

#[test]
fn the_death_unit_is_launched_from_the_ground() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default().with_coords(5, 6);
    let spawn = DeathSpawn {
        class: UnitClassHandle::fixture(40),
        owner: Some(h.unit_player_id(Some(UnitHandle::fixture(1)), sim_world)),
        position: h.physical_position(Some(UnitHandle::fixture(1)), sim_world),
        tile: h.tile_coords(Some(UnitHandle::fixture(1)), sim_world),
    };
    create_death_unit(&mut h, spawn, Some(UnitHandle::fixture(1)), sim_world);
    assert_eq!(h.spawned, [(class(40), None, [5, 6], 3)]);
    assert_eq!(h.assigned, [(u(9), GoalId::fixture(77))]);
    assert_eq!(h.owners, [(u(9), u(1))]);
    assert_eq!(h.started, [(u(9), EEUnitActionID::kActionAdvance)]);
    assert_eq!(h.changed, [u(9)]);
    assert_eq!(h.attacks, [[1., 2., 0.3]], "a point under the ground is raised");
    assert!(h.requests.is_empty(), "muzzle flashes do not require an effect handle");
    assert_eq!(h.emitted.len(), 1);
    assert_eq!(h.emitted[0].graphic_effect, GraphicEffectId::from_handle(3));
    let EffectPlace::Placed { at } = &h.emitted[0].place else { panic!() };
    assert_eq!([at.x, at.y, at.z], h.attacks[0]);
    assert!(h.edits.contains(&(u(9), UnitEdit::ProjectileStart([1., 2., 0.3]))));
}

#[test]
fn edits_resolve_the_live_class_and_stats_each_time() {
    use crate::ids::{BehaviorId, ClassId};
    use crate::world::{Unit, UnitClass, UnitClassUpgrade};
    let mut world = crate::World::new();
    let class = ClassId::new(1);
    let mut base = UnitClass::new();
    base.fields.ammunition = 8;
    base.fields.heal_delay = 2.5;
    base.links.behavior = Some(BehaviorId::new(3));
    let class_handle = world.unit_classes_mut().insert(class, base);
    let mut stats = UnitClassUpgrade::new(Some(class));
    stats.fields.max_hit_points = 50;
    let stats = world.register_upgrade(stats);
    let mut unit = Box::new(Unit::new(true));
    unit.unit.stats = Some(stats);
    unit.unit.unit_class = Some(class);
    let (id, handle) = world.units_mut().insert(unit, false);
    for change in [
        UnitEdit::HealDelayFrom(Some(class_handle)),
        UnitEdit::RememberMaxHitPoints,
        UnitEdit::LoadoutFrom(Some(class_handle)),
    ] {
        change.apply_in(&mut world, handle).unwrap();
    }
    let fields = &world.units().get(id).unwrap().complex;
    assert_eq!((fields.heal_search_timer, fields.last_hit_points, fields.ammunition), (2.5, 50, 8));
    assert_eq!(fields.behavior, Some(BehaviorId::new(3)));
    world.unit_classes_mut().get_mut(class).unwrap().links.behavior = None;
    UnitEdit::RestoreBehavior.apply_in(&mut world, handle).unwrap();
    assert!(world.units().get(id).unwrap().complex.behavior.is_none());
    world.remove_upgrade(stats).unwrap();
    assert_eq!(UnitEdit::RememberMaxHitPoints.apply_in(&mut world, handle), None);
    world.units_mut().remove(id).unwrap();
    assert_eq!(UnitEdit::RememberHitPoints.apply_in(&mut world, handle), None);
}

#[test]
fn a_gate_edit_sets_both_fields_and_height_preserves_negative_zero() {
    let mut world = crate::World::new();
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.complex.height = -0.0;
    let (id, handle) = world.units_mut().insert(unit, false);
    world.units_mut().get_mut(id).unwrap().unit.complex_unit = Some(id);
    crate::units::ucb_gate::WallFacing::Highlight(3)
        .apply(crate::units::step::UnitStep::new(&mut world, handle, false))
        .unwrap();
    UnitEdit::Height(0.0).apply_in(&mut world, handle).unwrap();
    let fields = &world.units().get(id).unwrap().complex;
    assert!(fields.is_tinted);
    assert_eq!(fields.gate_direction, 3);
    assert_eq!(fields.height.to_bits(), (-0.0f32).to_bits());
    UnitEdit::FlightHeight(0.0).apply_in(&mut world, handle).unwrap();
    assert_eq!(world.units().get(id).unwrap().complex.height.to_bits(), 0f32.to_bits());
}

#[test]
fn class_edits_use_the_supplied_world_and_leave_unassigned_amounts_alone() {
    let sim_world = &mut crate::World::new();
    let mut world = crate::World::new();
    let class = crate::ids::ClassId::new(1);
    let mut base = crate::world::UnitClass::new();
    base.fields.resource_amount = 47;
    base.fields.cruise_altitude = 4.0;
    base.fields.missile_delay_time = 123;
    let source = world.unit_classes_mut().insert(class, base);
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.unit.resource_amount = 18;
    unit.complex.launcher_class = Some(class);
    let (id, handle) = world.units_mut().insert(unit, false);
    UnitEdit::ResourceFrom(Some(source)).apply_in(&mut world, handle).unwrap();
    assert_eq!(world.units().get(id).unwrap().unit.resource_amount, 18);
    world.unit_classes_mut().get_mut(class).unwrap().fields.resource_type = ResourceType::FOOD;
    for edit in [UnitEdit::ResourceFrom(Some(source)), UnitEdit::RaiseToCruise(Some(source)), UnitEdit::LaunchTimers] {
        edit.apply_in(&mut world, handle).unwrap();
    }
    EditTarget::Direct(Some(handle)).edit(&mut world, UnitEdit::LaunchYaw(-0.0), sim_world).unwrap();
    let u = world.units().get(id).unwrap();
    assert_eq!(u.complex.launch_yaw.to_bits(), (-0.0_f32).to_bits());
    assert_eq!((u.unit.resource_type, u.unit.resource_amount), (ResourceType::FOOD, 47));
    assert_eq!((u.complex.height, u.complex.flight_time, u.complex.cloaked), (4.0, 123, 300_000));
    world.units_mut().get_mut(id).unwrap().complex.height = 7.0;
    UnitEdit::RaiseToCruise(Some(source)).apply_in(&mut world, handle).unwrap();
    assert_eq!(world.units().get(id).unwrap().complex.height, 7.0);
}

#[test]
fn frame_and_contact_edits_keep_equal_signed_zeros() {
    let mut world = crate::World::new();
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.complex.animation_fraction = -0.0;
    unit.complex.initial_contact_location.x = -0.0;
    unit.complex.initial_contact_heading = 1.25;
    let (id, handle) = world.units_mut().insert(unit, false);
    UnitEdit::AnimationFrame { next: 4, fraction: 0.0 }.apply_in(&mut world, handle).unwrap();
    UnitEdit::StartContact.apply_in(&mut world, handle).unwrap();
    let c = &world.units().get(id).unwrap().complex;
    assert_eq!(c.next_frame, 4);
    assert_eq!(c.animation_fraction.to_bits(), (-0.0f32).to_bits());
    assert_eq!(c.initial_contact_location.x.to_bits(), (-0.0f32).to_bits());
    assert_eq!(c.initial_contact_heading, 0.0);
    world.units_mut().get_mut(id).unwrap().physical_model.location.m[1][3] = 3.75;
    UnitEdit::StartContact.apply_in(&mut world, handle).unwrap();
    assert_eq!(world.units().get(id).unwrap().complex.initial_contact_location.y, 3.75);
}

#[test]
fn tick_snapshot_filters_only_living_disabled_or_stationary_foundations() {
    let mut u = crate::world::Unit::new(true);
    u.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    u.rts.tile_xy = None;
    u.unit.hit_points = 10;
    u.physical_model.frame = 4;
    u.complex.is_foundation = true;
    u.complex.current_physics_action = 0;
    let standing = UnitTick::read(&u);
    u.complex.current_physics_action = 2;
    u.physical_model.frame = 5;
    assert!(standing.skip_armed());
    assert_eq!(standing.frame, 4);
    assert!(!standing.on_map);
    assert!(!UnitTick::read(&u).skip_armed());
    u.complex.is_disabled = true;
    assert!(UnitTick::read(&u).skip_armed());
    u.unit.hit_points = 0;
    assert!(!UnitTick::read(&u).skip_armed());
}

#[test]
fn animal_and_priest_tick_retains_frame_and_health_before_physics() {
    let mut u = crate::world::Unit::new(true);
    u.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    u.rts.tile_xy.get_or_insert_default()[0] = 9;
    u.physical_model.frame = 6;
    u.unit.hit_points = 80;
    u.complex.last_hit_points = 90;
    let start = UnitTick::read_and_remember(&mut u);
    u.physical_model.frame = 7;
    u.unit.hit_points = 75;
    u.rts.tile_xy = None;
    assert_eq!(start.frame, 6);
    assert!(start.on_map);
    assert_eq!(u.complex.last_hit_points, 80);
    assert!(!UnitTick::read_and_remember(&mut u).on_map);
    assert_eq!(u.complex.last_hit_points, 75);
}

#[test]
fn remembered_physics_uses_the_dispatch_class_and_requires_a_live_tile() {
    use crate::units::step::UnitStep;
    let mut w = crate::World::new();
    let mut class = crate::world::UnitClass::new();
    class.links.physics_model = Some(crate::units::pm::Kind::Airplane);
    let active = w.unit_classes_mut().insert(crate::ids::ClassId::new(1), class);
    let passive = crate::ids::ClassId::new(2);
    w.unit_classes_mut().insert(passive, crate::world::UnitClass::new());
    let mut u = Box::new(crate::world::Unit::new(true));
    u.unit.unit_class = Some(passive);
    u.rts.tile_xy.get_or_insert_default()[0] = 0;
    u.physical_model.frame = 6;
    u.unit.hit_points = 80;
    let (id, handle) = w.units_mut().insert(u, true);
    assert_eq!(UnitStep::new(&mut w, handle, false).start_tick(Some(active), TickStart::Armed), Some((6, true)));
    let u = w.units_mut().get_mut(id).unwrap();
    assert_ne!(u.complex.last_hit_points, 80);
    u.complex.is_disabled = true;
    assert_eq!(UnitStep::new(&mut w, handle, false).start_tick(Some(active), TickStart::Armed), None);
    assert_eq!(
        UnitStep::new(&mut w, handle, false).start_tick(Some(active), TickStart::RememberHealth),
        Some((6, true))
    );
    let u = w.units_mut().get_mut(id).unwrap();
    assert_eq!(u.complex.last_hit_points, 80);
    u.rts.tile_xy = None;
    u.unit.hit_points = 70;
    assert_eq!(
        UnitStep::new(&mut w, handle, false).start_tick(Some(active), TickStart::RememberHealth),
        Some((6, false))
    );
    assert_eq!(w.units().get(id).unwrap().complex.last_hit_points, 70);
    w.units_mut().remove(id);
    assert_eq!(
        UnitStep::new(&mut w, handle, false).start_tick(Some(active), TickStart::RememberHealth),
        Some((0, true))
    );
    assert_eq!(UnitStep::new(&mut w, handle, false).start_tick(Some(active), TickStart::Armed), Some((0, true)));
}

#[test]
fn production_samples_the_owners_instant_build_before_callbacks() {
    let mut w = crate::World::new();
    let pid = crate::ids::PlayerId::new(2).unwrap();
    let mut player = Box::new(crate::world::Player::new());
    player.fields.instant_build = true;
    w.set_player(pid, player);
    let mut u = crate::world::Unit::new(true);
    u.unit.hit_points = 5;
    u.complex.production_time = 23;
    u.rts.player = Some(pid);
    let (key, unit) = w.units_mut().insert(Box::new(u), true);
    let ProductionTick::Expired(plan) = ProductionTick::begin(&mut w, Some(unit)) else { panic!("instant order") };
    assert_eq!(plan.player, w.player_key(pid));
    assert_eq!(w.units().get(key).unwrap().complex.production_time, 23);
    w.player_mut(pid).unwrap().fields.instant_build = false;
    assert!(matches!(ProductionTick::begin(&mut w, Some(unit)), ProductionTick::Running));
    assert_eq!(w.units().get(key).unwrap().complex.production_time, 22);
    w.units_mut().get_mut(key).unwrap().complex.is_disabled = true;
    assert!(matches!(ProductionTick::begin(&mut w, Some(unit)), ProductionTick::Disabled));
    w.units_mut().get_mut(key).unwrap().unit.hit_points = 0;
    assert!(matches!(ProductionTick::begin(&mut w, Some(unit)), ProductionTick::Running));
    assert_eq!(w.units().get(key).unwrap().complex.production_time, 22);
}

#[test]
fn editor_edits_resolve_the_parent_and_part_in_the_supplied_session() {
    let sim_world = &mut crate::World::new();
    let editor_id = 0xe500_0023;
    let session = |effect| {
        let mut world = crate::World::new();
        let mut linked = Box::new(crate::world::Unit::new(true));
        linked.complex.fire_effect.value = effect;
        let (part, _) = world.units_mut().insert(linked, false);
        let mut parent = Box::new(crate::world::Unit::new(false));
        parent.unit.complex_unit = Some(part);
        let (_, handle) = world.units_mut().insert(parent, false);
        world.unit_ids.register(editor_id, Some(handle));
        (world, part)
    };
    let (old, old_part) = session(7);
    let (mut live, live_part) = session(11);
    EditTarget::EditorUnit(editor_id).edit(&mut live, UnitEdit::FireEffect(21), sim_world).unwrap();
    assert_eq!(live.units().get(live_part).unwrap().complex.fire_effect.value, 21);
    assert_eq!(old.units().get(old_part).unwrap().complex.fire_effect.value, 7);
}

#[test]
fn goal_edits_keep_optional_slots_and_replace_the_load() {
    let sim_world = &mut crate::World::new();
    let mut world = crate::World::new();
    let (id, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    let record = world.units_mut().get_mut(id).unwrap();
    record.unit.resource_amount = 7;
    for edit in [
        UnitEdit::Formation { slot: Some(12), rank: 3 },
        UnitEdit::Formation { slot: None, rank: -1 },
        UnitEdit::EmptyLoad(ResourceType::new(91)),
        UnitEdit::SpecialAttack(true),
    ] {
        EditTarget::Direct(Some(unit)).edit(&mut world, edit, sim_world).unwrap();
    }
    let record = world.units().get(id).unwrap();
    assert_eq!((record.complex.formation_slot, record.complex.formation_rank), (12, -1));
    assert_eq!((record.unit.resource_type, record.unit.resource_amount), (ResourceType::new(91), 0));
    assert!(record.complex.is_special_attack);
}

#[test]
fn refueling_keeps_flight_stats_independent_of_the_dispatch_class() {
    use crate::ids::ClassId;
    use crate::world::{Unit, UnitClass, UnitClassUpgrade};
    let mut world = crate::World::new();
    let mut airframe = UnitClass::new();
    airframe.fields.ammunition = 12;
    let class = world.unit_classes_mut().insert(ClassId::new(4), airframe);
    let mut upgrade = UnitClassUpgrade::new(Some(ClassId::new(2)));
    upgrade.fields.flight_time = 80;
    let stats = world.register_upgrade(upgrade);
    let mut unit = Box::new(Unit::new(true));
    unit.complex.flight_time = 7;
    let (id, handle) = world.units_mut().insert(unit, false);
    UnitEdit::Refuel(Some(class)).apply_in(&mut world, handle).unwrap();
    let unit = world.units_mut().get_mut(id).unwrap();
    assert_eq!((unit.complex.flight_time, unit.complex.ammunition), (7, 12));
    unit.unit.stats = Some(stats);
    unit.complex.ammunition = 3;
    world.unit_classes_mut().by_handle_mut(class).unwrap().fields.is_paratrooper_bomber = true;
    UnitEdit::Refuel(Some(class)).apply_in(&mut world, handle).unwrap();
    let unit = world.units().get(id).unwrap();
    assert_eq!((unit.complex.flight_time, unit.complex.ammunition), (80, 3));
    world.upgrade_mut(stats).unwrap().fields.flight_time = -1;
    UnitEdit::Refuel(None).apply_in(&mut world, handle).unwrap();
    let unit = world.units().get(id).unwrap();
    assert_eq!((unit.complex.flight_time, unit.complex.ammunition), (-1, 3));
}

#[test]
fn class_actions_read_links_and_edits_in_the_supplied_world() {
    let sim_world = &mut crate::World::new();
    use crate::world::game_hooks::{GameWorld, TestOwner};

    struct Actions(TestOwner);
    impl UcHost for Actions {
        fn action_owner(&self) -> &dyn GameWorld {
            &self.0
        }

        fn edit_unit(
            &mut self,
            unit: impl Into<crate::units::rec::UnitRef>,
            edit: UnitEdit,
            _sim_world: &mut crate::World,
        ) {
            let unit = unit.into().handle;
            self.action_owner().update(|world| edit.apply_in(world, unit)).unwrap();
        }
    }

    let mut host = Actions(TestOwner::default());
    let other = Actions(TestOwner::default());
    let (unit, part) = host.action_owner().update(|world| {
        let class = crate::ids::ClassId::new(1);
        let mut wall = crate::world::UnitClass::new();
        wall.fields.is_wall = true;
        wall.fields.can_fly = true;
        world.unit_classes_mut().insert(class, wall);
        let (id, part) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
        let mut u = Box::new(crate::world::Unit::new(true));
        u.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
        u.unit.unit_class = Some(class);
        u.complex.next_part = Some(id);
        (world.units_mut().insert(u, false).1, part)
    });

    host.edit_unit(unit, UnitEdit::Height(2.5), sim_world);

    use crate::units::{cu_body::ActionAnimation, step::UnitStep};
    host.action_owner().update(|w| {
        assert!(ActionAnimation::Dying.begin(&mut UnitStep::for_tick(w, unit)).is_none());
        let wall = w.units().get_by_handle(unit).unwrap();
        assert_eq!(wall.complex.current_physics_action, 2);
        assert!(!wall.complex.is_commandable);
        copy_rot_time(w, Some(unit), 17);
    });
    let linked_time =
        || host.action_owner().inspect(|w| w.units().get_by_handle(part).unwrap().complex.rotting_away_time);
    assert_eq!(linked_time(), 17);

    other.action_owner().update(|w| {
        assert!(ActionAnimation::Dying.begin(&mut UnitStep::for_tick(w, unit)).is_some());
        copy_rot_time(w, Some(unit), 33);
    });
    assert_eq!(linked_time(), 17);
    let centre = crate::units::uc_create::TileCentre(Some(unit));
    assert_eq!(host.action_owner().inspect(|w| centre.point(w)[2]), 2.5);
    assert_eq!(other.action_owner().inspect(|w| centre.point(w)[2]), 0.);
    host.action_owner().update(|w| {
        w.goals_mut().enable_fixture_orders();
        let u = w.units_mut().get_by_handle_mut(unit).unwrap();
        u.complex.current_physics_action = 2;
        u.rts.tile_xy = Some([9, 4]);
        u.complex.height = 8.;
    });
    let crate::units::uc_create::CentreMove::Assign(goal) =
        host.action_owner().update(|world| UnitStep::for_tick(world, unit).centre_move())
    else {
        panic!("expected a fresh movement goal");
    };
    host.action_owner().inspect(|w| {
        assert_eq!(w.units().get_by_handle(unit).unwrap().complex.current_physics_action, 0);
        let move_to = crate::units::location::movement_in(w, goal);
        assert_eq!(move_to.location, [9.5, 4.5, 8.]);
        assert!(move_to.forced_move);
    });
}

#[test]
fn linked_rot_time_and_class_loadout_use_live_records() {
    let mut world = crate::World::new();
    let mut class = crate::world::UnitClass::new();
    class.fields.ammunition = 7;
    let class = world.unit_classes_mut().insert(crate::ids::ClassId::new(1), class);
    let mut add = || world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    let (head, unit) = add();
    let (middle, _) = add();
    let (tail, _) = add();
    world.units_mut().get_mut(head).unwrap().complex.next_part = Some(middle);
    world.units_mut().get_mut(middle).unwrap().complex.next_part = Some(tail);
    copy_rot_time(&mut world, Some(unit), 313);
    for id in [middle, tail] {
        assert_eq!(world.units().get(id).unwrap().complex.rotting_away_time, 313);
    }
    crate::units::step::UnitStep::new(&mut world, unit, false).initialize_loadout(Some(class));
    assert_eq!(world.units().get(head).unwrap().complex.ammunition, 7);
}

#[test]
fn health_restoration_reads_the_units_current_upgrade() {
    let mut world = crate::World::new();
    let mut class = crate::world::UnitClass::new();
    class.fields.heal_delay = 4.5;
    class.fields.ammunition = 17;
    let class = world.unit_classes_mut().insert(crate::ids::ClassId::new(1), class);
    let mut record = Box::new(crate::world::Unit::new(true));
    record.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    record.unit.hit_points = 3;
    let (id, unit) = world.units_mut().insert(record, false);
    assert!(crate::units::step::UnitStep::for_tick(&mut world, unit).initialize_health(Some(class)).is_none());
    assert_eq!(world.units().get(id).unwrap().unit.hit_points, 3);
    let mut stats = crate::world::unit_class_upgrade::UnitClassUpgrade::new(None);
    stats.fields.max_hit_points = 71;
    let stats = Some(world.register_upgrade(stats));
    world.units_mut().get_mut(id).unwrap().unit.stats = stats;
    assert!(crate::units::step::UnitStep::for_tick(&mut world, unit).initialize_health(Some(class)).is_none());
    let row = world.units().get(id).unwrap();
    assert_eq!(row.unit.hit_points, 71);
    assert_eq!(row.complex.heal_search_timer, 4.5);
    assert_ne!(row.complex.ammunition, 17);
    world.unit_classes_mut().by_handle_mut(class).unwrap().fields.ammunition = 31;
    crate::units::step::UnitStep::for_tick(&mut world, unit).initialize_loadout(Some(class));
    assert_eq!(world.units().get(id).unwrap().complex.ammunition, 31);
}

#[test]
fn creation_uses_the_current_producers_gameplay_id() {
    let mut world = crate::World::new();
    let mut unit = Box::new(crate::world::Unit::new(true));
    let slot = crate::ids::PlayerId::new(2).unwrap();
    unit.rts.player = Some(slot);
    let (_, handle) = world.units_mut().insert(unit, true);
    assert_eq!(spawn_owner_in(&world, Some(handle)), None);
    let mut player = Box::new(crate::world::Player::new());
    player.rts.player_id = crate::ids::PlayerId::new(7).unwrap();
    world.set_player(slot, player);
    assert_eq!(spawn_owner_in(&world, Some(handle)), crate::ids::PlayerId::new(7));
}

#[test]
fn placement_reads_height_from_the_installed_map_before_publication() {
    let mut world = crate::World::new();
    assert!(placement_tile(&world, [1, 1]).is_none());
    let mut map = Box::new(crate::world::Map::new(1.0));
    map.rts.size = 2;
    map.reserve_tiles(1);
    map.reset_grid(4);
    let (id, _) = map.take_next_tile(-2.5).unwrap();
    map.set_grid_slot(1, 1, Some(id));
    world.install_map(map);
    assert_eq!(placement_tile(&world, [1, 1]).unwrap().1.height(), -2.5);
    assert_eq!(launch_tile_in(&world, [1, 1], [0.; 3]), [1, 1]);
    assert!(placement_tile(&world, [0, 0]).is_none());
}

#[test]
fn trail_uses_the_class_after_delivery_to_reset_its_delay() {
    use crate::world::graphic_effects::EffectRow;
    let mut world = crate::World::new();
    let row = EffectRow {
        fields: ee_data::tables::EeDataGraphicEffectFields { time1: 75, ..Default::default() },
        object: None,
        linked: [0; 3],
    };
    world.shared.graphic_effects.replace(vec![Some(row)]);
    let effect = world.shared.graphic_effects.id(0);
    let handle = world.unit_classes_mut().insert(crate::ids::ClassId::new(1), crate::world::UnitClass::new());
    let (id, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    assert!(emit_trail_if_due(&mut world, Some(handle), Some(unit)));
    assert_eq!(world.take_outputs().unwrap().len(), 1);
    world.unit_classes_mut().by_handle_mut(handle).unwrap().links.trail_effect = effect;
    UnitEdit::ResetTrailFrom(Some(handle)).apply_in(&mut world, unit).unwrap();
    assert_eq!(world.units().get(id).unwrap().complex.trail_effect_timer, 75);
    assert!(!emit_trail_if_due(&mut world, Some(handle), Some(unit)));
    assert!(world.take_outputs().is_none());
}

#[test]
fn absent_heal_graphic_keeps_the_handle_but_an_unsupported_kind_clears_it() {
    use crate::units::step::UnitStep;
    use crate::world::graphic_effects::EffectRow;
    let mut world = crate::World::new();
    let class = crate::ids::ClassId::new(1);
    let handle = world.unit_classes_mut().insert(class, crate::world::UnitClass::new());
    let mut healer = Box::new(crate::world::Unit::new(true));
    healer.unit.unit_class = Some(class);
    healer.complex.heal_effect.value = 42;
    let (key, unit) = world.units_mut().insert(healer, false);
    UnitStep::for_tick(&mut world, unit).install_heal_effect(GoalId::fixture(1));
    assert_eq!(world.units().get(key).unwrap().complex.heal_effect.value, 42);
    world.shared.graphic_effects.replace(vec![Some(EffectRow {
        fields: ee_data::tables::EeDataGraphicEffectFields { kind: 0x11, ..Default::default() },
        object: None,
        linked: [0; 3],
    })]);
    let effect = world.shared.graphic_effects.id(0);
    world.unit_classes_mut().by_handle_mut(handle).unwrap().links.heal_effect = effect;
    UnitStep::for_tick(&mut world, unit).install_heal_effect(GoalId::fixture(1));
    assert_eq!(world.units().get(key).unwrap().complex.heal_effect.value, 0);
}

#[test]
fn standalone_production_pauses_only_for_the_active_cinematic_manager() {
    use crate::units::game_over::OfflineVictory;
    let mut world = crate::World::new();
    let mut building = Box::new(crate::world::Unit::new(true));
    building.unit.hit_points = 100;
    building.complex.is_disabled = false;
    building.complex.production_time = 2000;
    let (id, handle) = world.units_mut().insert(building, false);
    let tick = |world: &mut crate::World| {
        assert!(matches!(ProductionTick::begin(world, Some(handle)), ProductionTick::Running));
        world.units().get(id).unwrap().complex.production_time
    };

    // A staged live clock cannot advance the building at its saved rate.
    world.set_physics_rate(8, 1.);
    assert_eq!(tick(&mut world), 1999);
    world.set_standalone_rate(2, 1.);
    assert_eq!(tick(&mut world), 1499);
    let manager = world.scenario_mut().new_manager();
    let victory = OfflineVictory { manager, enabled: false, cinematic: true, scenario: true, local: None, wonders: 0 };
    world.bind_offline_round(Some(victory));
    world.set_standalone_rate(2, 0.5);
    assert_eq!(tick(&mut world), 1499);
    world.bind_offline_round(None);
    assert_eq!(tick(&mut world), 1249);
    world.bind_offline_round(Some(victory));
    world.scenario_mut().remove_manager(manager);
    let replacement = world.scenario_mut().new_manager();
    assert_ne!(replacement, manager);
    assert_eq!(tick(&mut world), 999);
}

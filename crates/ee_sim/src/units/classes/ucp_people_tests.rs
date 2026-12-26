use super::*;
use crate::ids::TechnologyId;
use crate::ids::{GoalId, StatsHandle, UnitClassHandle, UnitHandle};
use crate::unit_ids::EEUnitActionID;
use crate::units::uc_mock::Mock;

#[derive(Default)]
struct Citizen {
    base: Mock,
    goals: Vec<crate::unit_ids::EEUnitGoalKind>,
    research: Option<TechnologyId>,
    due: Option<(TechnologyId, bool)>,
    due_reads: usize,
    completed: Vec<TechnologyId>,
    placed: Vec<u32>,
    sounds: Vec<(u64, [f32; 3])>,
    records: Option<Box<crate::World>>,
    worked: Option<GoalId>,
}

impl UcHost for Citizen {
    fn living(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> bool {
        self.base.living(unit, sim_world)
    }
    fn instant_build(&self, unit: Option<UnitHandle>, sim_world: &crate::World) -> bool {
        self.base.instant_build(unit, sim_world)
    }
    fn production_time(&self, unit: Option<UnitHandle>, sim_world: &crate::World) -> i32 {
        self.base.production_time(unit, sim_world)
    }

    fn stop_unit_effect(&mut self, u: Option<UnitHandle>, sim_world: &mut crate::World) {
        self.base.stop_unit_effect(u, sim_world)
    }
    fn unit_command(&mut self, u: Option<UnitHandle>, sim_world: &crate::World) -> EEUnitActionID {
        self.base.unit_command(u, sim_world)
    }
    fn tick_ms(&mut self) -> i32 {
        self.base.tick_ms()
    }
    fn start_unit_action(&mut self, u: Option<UnitHandle>, a: EEUnitActionID, sim_world: &mut crate::World) {
        self.base.start_unit_action(u, a, sim_world)
    }
    fn unit_action_changed(&mut self, u: Option<UnitHandle>, sim_world: &mut crate::World) {
        self.base.unit_action_changed(u, sim_world)
    }
    fn class_action_changed(
        &mut self,
        c: Option<UnitClassHandle>,
        u: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) {
        self.base.class_action_changed(c, u, sim_world)
    }

    fn world_position(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> [f32; 3] {
        self.base.world_position(unit, sim_world)
    }
    fn current_goal(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> Option<GoalId> {
        self.base.current_goal(unit, sim_world)
    }
    fn edit_unit(&mut self, unit: impl Into<crate::units::rec::UnitRef>, edit: UnitEdit, sim_world: &mut crate::World) {
        let unit = unit.into().handle;
        self.base.edit_unit(unit, edit, sim_world)
    }
}

impl CitizenHost for Citizen {
    fn research(&mut self, _: Option<UnitHandle>, tech: TechnologyId) {
        self.completed.push(tech);
    }
    fn removal_media(
        &mut self,
        unit: Option<UnitHandle>,
        sim_world: &crate::World,
    ) -> Option<([f32; 3], RemovalMedia)> {
        if self.living(unit, sim_world) {
            return None;
        }
        Some((
            self.world_position(unit, sim_world),
            RemovalMedia {
                media: ee_data::generated::rules_gen::EpochMedia {
                    removal_effects: vec![8, 9],
                    removal_pitch_offset: -3.,
                    removal_thunder_every: 2,
                    ..Default::default()
                },
                sound: Some(crate::units::audio::Cue::mock(5)),
                effects: Default::default(),
            },
        ))
    }
    fn thunder_sound(
        &mut self,
        _: Option<UnitHandle>,
        every: u32,
        _sim_world: &crate::World,
    ) -> Option<crate::units::audio::Cue> {
        thunder_due(self.base.number, every).then(|| crate::units::audio::Cue::mock(6))
    }
    fn place_effect(&mut self, _: &GraphicEffects, id: u32, _: [f32; 3], _sim_world: &mut crate::World) {
        self.placed.push(id);
    }
    fn sound_at(&self, _: [f32; 3], _sim_world: &crate::World) -> [f32; 3] {
        [0.5, 0., 1.]
    }
    fn play_sound(&mut self, sound: crate::units::audio::Cue, params: [f32; 3], _sim_world: &mut crate::World) {
        self.sounds.push((sound.handle.raw_u64(), params));
    }
    fn citizen_stage(
        &mut self,
        unit: crate::units::rec::UnitRef,
        stage: CitizenStage,
        sim_world: &mut crate::World,
    ) -> CitizenAction {
        if let Some(world) = &mut self.records {
            return stage.advance(world, unit);
        }
        let unit = unit.handle;
        let technology = match stage {
            CitizenStage::ExplicitEffect(technology) => technology,
            CitizenStage::Start => {
                if self.research.is_none()
                    || !research_due(
                        self.base.production_time(unit, sim_world),
                        self.base.clock.ms,
                        self.instant_build(unit, sim_world),
                    )
                {
                    return CitizenAction::Done;
                }
                self.edit_unit(unit, UnitEdit::ProductionTime(0), sim_world);
                self.due_reads += 1;
                match self.due {
                    Some((technology, true)) => technology,
                    Some((technology, false)) => return CitizenAction::Research(technology),
                    None => return CitizenAction::Done,
                }
            }
            _ => unreachable!(),
        };
        let stop = self.living(unit, sim_world).then(|| {
            let stop = self.goals.iter().rev().any(|&kind| idle_for_goal(Some(kind)));
            self.edit_unit(unit, UnitEdit::ClearResourceAmount, sim_world);
            stop
        });
        CitizenAction::Effect { technology, stop }
    }
    fn work(&mut self, goal: GoalId, unit: Option<UnitHandle>, _sim_world: &mut crate::World) {
        assert_eq!(self.worked.replace(goal), None);
        let world = self.records.as_mut().unwrap();
        let worker = world.units_mut().get_by_handle_mut(unit).unwrap();
        assert_eq!(worker.complex.work_timer, 0);
        worker.complex.work_timer = 300;
        worker.complex.cloaked = 250;
    }
}

#[test]
fn a_researched_effect_idles_a_unit_with_other_goals_and_spares_a_survivor() {
    let sim_world = &mut crate::World::new();
    let mut h = Citizen {
        base: Mock::default().with_life(&[true, true]),
        goals: vec![crate::unit_ids::EEUnitGoalKind::kGoalBuildRepair, crate::unit_ids::EEUnitGoalKind::kGoalLocation],
        ..Default::default()
    };
    update_citizen(
        &mut h,
        UnitHandle::fixture(2).into(),
        CitizenStage::ExplicitEffect(TechnologyId::new(77)),
        sim_world,
    );
    assert_eq!(h.base.start_actions, [(2, EEUnitActionID::kActionIdle)]);
    assert_eq!(h.completed, [77].map(TechnologyId::new));
    assert_eq!(h.base.stopped_effects, [2]);
    assert_eq!(h.base.life_reads, [2, 2]);
    assert!(h.placed.is_empty() && h.sounds.is_empty());
}

#[test]
fn a_unit_removed_by_its_research_gets_the_epoch_media() {
    let sim_world = &mut crate::World::new();
    let mut h = Citizen {
        base: Mock::default().with_life(&[true, false]).with_number(4),
        goals: vec![
            crate::unit_ids::EEUnitGoalKind::kGoalAttackUnit,
            crate::unit_ids::EEUnitGoalKind::kGoalLoadTransport,
            crate::unit_ids::EEUnitGoalKind::kGoalExplore,
        ],
        ..Default::default()
    };
    update_citizen(
        &mut h,
        UnitHandle::fixture(2).into(),
        CitizenStage::ExplicitEffect(TechnologyId::new(77)),
        sim_world,
    );
    assert!(h.base.start_actions.is_empty());
    assert_eq!(h.placed, [8, 9]);
    assert_eq!(h.sounds, [(5, [0.5, 0., -1.]), (6, [0.5, 0., 1.])]);
}

#[test]
fn work_timer_skips_disabled_work_and_preserves_signed_overshoot() {
    for (timer, tick, stored, due) in [
        (-1, 10, None, None),
        (0, 10, None, Some(0)),
        (1, 0, Some(0), Some(0)),
        (10, 2, Some(8), None),
        (10, 12, Some(0), Some(-2)),
    ] {
        let mut update = None;
        assert_eq!(advance_work_timer(timer, tick, |next| update = Some(next)), due);
        assert_eq!(update, stored);
    }
}

#[test]
fn work_callbacks_restart_the_timer_before_color_and_research() {
    let sim_world = &mut crate::World::new();
    use crate::world::graphic_effects::EffectRow;
    for (command, tick, expected) in [
        (EEUnitActionID::kActionRepairBuilding, 400, 1),
        (EEUnitActionID::kActionGatherResource, 100, 250),
        (EEUnitActionID::kActionIdle, 400, 0),
    ] {
        let mut world = Box::new(crate::World::new());
        let goal = world.goals_mut().alloc(crate::unit_ids::EEUnitGoalKind::kGoalGather, true, 0);
        let mut worker = Box::new(crate::world::Unit::new(true));
        worker.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
        worker.complex.command = Some(crate::units::script::fixture_command(&mut world, command));
        worker.complex.work_timer = 50;
        worker.complex.goal_state = Some(goal);
        worker.complex.current_research = Some(TechnologyId::new(400));
        worker.complex.production_time = 10;
        let (id, unit) = world.units_mut().insert(worker, true);
        world.units_mut().get_mut(id).unwrap().unit.complex_unit = Some(id);
        world.install_legacy_physics(crate::units::physics_save::EeUnitsPhysicsSaved {
            tick_time_ms: tick,
            game_time: 0,
            ..world.saved_physics()
        });
        world.publish_clock();
        world.fanaticism_colors.time = u32::MAX;
        let index = crate::game_ids::EEGraphicEffectID::kGraphicEffectFanaticismEffect as usize;
        let mut rows: Vec<Option<EffectRow>> = (0..=index).map(|_| None).collect();
        rows[index] = Some(EffectRow {
            fields: ee_data::tables::EeDataGraphicEffectFields { int_param1: 500, param1: 1., ..Default::default() },
            object: None,
            linked: [0; 3],
        });
        world.shared.graphic_effects.replace(rows);
        let mut h = Citizen { records: Some(world), ..Default::default() };
        update_citizen(&mut h, unit.into(), CitizenStage::Start, sim_world);
        let world = h.records.as_ref().unwrap();
        let fields = &world.units().get(id).unwrap().complex;
        assert_eq!(fields.work_timer, expected);
        assert_eq!(fields.production_time, 0);
        assert_eq!(h.worked, (command != EEUnitActionID::kActionIdle).then_some(goal));
        if command == EEUnitActionID::kActionIdle {
            assert_eq!(world.fanaticism_colors.time, u32::MAX);
        } else {
            assert_eq!(world.fanaticism_colors.time, 0);
            assert_eq!(fields.color.red, 0.5);
        }
    }
}

#[test]
fn a_due_research_finishes_and_a_bundeswehr_tech_plays_its_effect() {
    let sim_world = &mut crate::World::new();
    let mut h = Citizen {
        research: Some(TechnologyId::new(400)),
        due: Some((TechnologyId::new(400), true)),
        ..Default::default()
    };
    update_citizen(&mut h, UnitHandle::fixture(2).into(), CitizenStage::Start, sim_world);
    assert!(h.completed.is_empty());
    assert!(!h.base.life_reads.is_empty());
    let mut h = Citizen {
        base: Mock::default().with_life(&[true]),
        research: Some(TechnologyId::new(400)),
        due: Some((TechnologyId::new(400), true)),
        ..Default::default()
    };
    update_citizen(&mut h, UnitHandle::fixture(2).into(), CitizenStage::Start, sim_world);
    assert_eq!(h.completed, [400].map(TechnologyId::new));
    let mut h = Citizen {
        base: Mock::default().with_production(5000).with_ms(100),
        research: Some(TechnologyId::new(400)),
        due: Some((TechnologyId::new(400), false)),
        ..Default::default()
    };
    update_citizen(&mut h, UnitHandle::fixture(2).into(), CitizenStage::Start, sim_world);
    assert_eq!(h.due_reads, 0);
    h.base = h.base.with_instant_build();
    update_citizen(&mut h, UnitHandle::fixture(2).into(), CitizenStage::Start, sim_world);
    assert_eq!(h.completed, [400].map(TechnologyId::new));
}

#[derive(Default)]
struct Priest {
    base: Mock,
    enemy: bool,
    indicator: u32,
    late: bool,
    area: bool,
    conversion_checks: Vec<u64>,
    events: Vec<Event>,
}
#[derive(Debug, PartialEq)]
enum Event {
    Release,
    Clear,
    Warn(u64),
    Timer,
    Effect(u64, u32),
    Converted(u64),
    Spend(i32),
    Play(u64),
}
use Event::*;
impl UcHost for Priest {
    fn cinematic(&self) -> bool {
        self.base.cinematic()
    }

    fn tick_ms(&mut self) -> i32 {
        self.base.tick_ms()
    }
    fn start_unit_action(&mut self, u: Option<UnitHandle>, a: EEUnitActionID, sim_world: &mut crate::World) {
        self.base.start_unit_action(u, a, sim_world)
    }
    fn unit_action_changed(&mut self, u: Option<UnitHandle>, sim_world: &mut crate::World) {
        self.base.unit_action_changed(u, sim_world)
    }
    fn class_action_changed(
        &mut self,
        c: Option<UnitClassHandle>,
        u: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) {
        self.base.class_action_changed(c, u, sim_world)
    }

    fn world_position(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> [f32; 3] {
        self.base.world_position(unit, sim_world)
    }
    fn physical_position(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> [f32; 3] {
        self.base.physical_position(unit, sim_world)
    }
    fn current_goal(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> Option<GoalId> {
        self.base.current_goal(unit, sim_world)
    }
    fn complex_handle(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> Option<UnitHandle> {
        self.base.complex_handle(unit, sim_world)
    }
    fn edit_unit(&mut self, unit: impl Into<crate::units::rec::UnitRef>, edit: UnitEdit, sim_world: &mut crate::World) {
        let unit = unit.into().handle;
        match edit {
            UnitEdit::ConversionEffect(id) => self.indicator = id,
            UnitEdit::SpendFaith(cost) => self.events.push(Spend(cost)),
            _ => {}
        }
        self.base.edit_unit(unit, edit, sim_world);
    }
    fn capture_formula(&mut self, trace: FormulaTrace, r: crate::combat::captured::UnitCapture<'_>) {
        self.base.capture_formula(trace, r);
    }
}
impl ConversionHost for Priest {
    fn begin_conversion(
        &mut self,
        _class: Option<UnitClassHandle>,
        _unit: Option<UnitHandle>,
        _sim_world: &mut crate::World,
    ) -> Option<ConversionStart> {
        if !self.enemy {
            return Some(ConversionStart::Stop);
        }
        let warn = self.indicator == u32::MAX;
        if warn {
            let effect = crate::game_ids::EEGraphicEffectID::kGraphicEffectPriestConversionIndiator as u32;
            self.events.push(Effect(7, effect));
            self.indicator = effect + 1;
        }
        Some(ConversionStart::Work { target: Some(UnitHandle::fixture(7)), warn, tower: None })
    }
    fn release(&mut self, _: Option<UnitHandle>, _sim_world: &mut crate::World) {
        self.events.push(Release);
    }
    fn clear_goals(&mut self, _: Option<UnitHandle>, _sim_world: &mut crate::World) {
        self.events.push(Clear);
    }
    fn conversion_step(
        &mut self,
        _: Option<UnitHandle>,
        _: Option<UnitClassHandle>,
        target: Option<UnitHandle>,
        warn: bool,
        _sim_world: &mut crate::World,
    ) -> Option<ConversionAttempt> {
        if warn {
            self.events.push(Warn(UnitHandle::opt_u64(target)));
        }
        if self.cinematic() || !self.late {
            return None;
        }
        self.events.push(Timer);
        Some(
            ConversionStep {
                input: EeCombatConversionIn {
                    work_timer: 60,
                    tick_seconds: self.base.clock.seconds,
                    ..Default::default()
                },
                trace: Default::default(),
            }
            .resolve(|_| panic!("conversion is not due"))
            .unwrap(),
        )
    }
    fn finish_conversion(
        &mut self,
        priest: UnitQueries,
        target: Option<Option<UnitHandle>>,
        sim_world: &mut crate::World,
    ) -> Option<Option<crate::ids::PlayerHandle>> {
        target?;
        self.release(priest.unit, sim_world);
        Some(Some(crate::ids::PlayerHandle::fixture(3)))
    }
    fn play_full(&mut self, sound: crate::units::audio::Cue, _sim_world: &mut crate::World) {
        self.events.push(Play(sound.handle.raw_u64()))
    }
    fn play_tower(&mut self, _: [f32; 3], _: &crate::units::audio::Sounds, _sim_world: &mut crate::World) {
        unreachable!()
    }
    fn conversion_input(
        &mut self,
        priest: Option<UnitHandle>,
        query: ConversionQuery<'_>,
        sim_world: &mut crate::World,
    ) -> ConversionProgress {
        assert_eq!(priest, Some(UnitHandle::fixture(2)));
        let (other, target) = match query {
            ConversionQuery::Direct(target) => (target, target),
            ConversionQuery::Area(area) => {
                assert_eq!(area.converted, Some(UnitHandle::fixture(50)));
                if area.stats.replace(Some(StatsHandle::fixture(60))).is_none() && self.area {
                    area.near = [11, 12].map(UnitHandle::fixture).to_vec();
                }
                loop {
                    let Some(other) = area.near.pop() else {
                        self.edit_unit(priest, UnitEdit::SpendFaith(5), sim_world);
                        assert_eq!(
                            (area.stats, area.old_player),
                            (Some(Some(StatsHandle::fixture(60))), Some(crate::ids::PlayerHandle::fixture(3)))
                        );
                        return ConversionProgress::Break(Some(crate::units::audio::Cue::mock(70)));
                    };
                    let other = Some(other);
                    let complex = self.base.complex_handle(other, sim_world);
                    if complex.is_some() {
                        break (other, complex);
                    }
                }
            }
        };
        self.conversion_checks.push(UnitHandle::opt_u64(target));
        ConversionProgress::Continue(ConversionCheck {
            units: [ee_data::mod_events::ScriptValue::Nil; 2],
            other,
            input: EeCombatCanConvertIn { target_hit_points: UnitHandle::opt_u64(target) as i32, ..Default::default() },
            trace: Default::default(),
        })
    }
}
fn convert(h: &mut Priest, target: Option<UnitHandle>, _: &mut crate::World) -> Option<UnitHandle> {
    h.events.push(Converted(UnitHandle::opt_u64(target)));
    Some(UnitHandle::fixture(50))
}

#[test]
fn conversion_uses_the_enemy_gameplay_id_and_rejects_a_retired_attack_goal() {
    use crate::ids::PlayerId;
    use crate::world::{GoalKind, Player, Unit, World};
    let mut world = World::new();
    let mine = PlayerId::new(1).unwrap();
    let theirs = PlayerId::new(2).unwrap();
    let mut player = Box::new(Player::new());
    player.saved.enemies.fill(0);
    player.saved.enemies[5] = 1;
    world.set_player(mine, player);
    let mut enemy = Box::new(Player::new());
    enemy.rts.player_id = crate::ids::PlayerId::new(5).unwrap();
    world.set_player(theirs, enemy);
    let mut other = Box::new(Unit::new(true));
    other.rts.player = Some(theirs);
    let (_, target) = world.units_mut().insert(other, true);
    let goal = world.goals_mut().alloc(crate::unit_ids::EEUnitGoalKind::kGoalAttackUnit, true, 0);
    world.goals_mut().get_mut(goal).unwrap().state =
        GoalKind::AttackUnit(crate::combat::goal_attack::EeCombatAttackGoal {
            target: Some(target),
            ..Default::default()
        });
    let mut priest = Box::new(Unit::new(true));
    priest.rts.player = Some(mine);
    priest.complex.goal_state = Some(goal);
    priest.complex.conversion_effect.value = 77;
    let (_, unit) = world.units_mut().insert(priest, true);
    let query = crate::units::unit_queries::UnitQueries { unit, class: None };
    let read = |world: &World| {
        ConversionEffects::enemy_target(query.resolve(world)).map(|(t, fx)| {
            assert!(Arc::ptr_eq(&fx.effects, &world.shared.graphic_effects));
            (t, fx.indicator)
        })
    };
    assert_eq!(read(&world), Some((Some(target), 77)));
    world.player_mut(mine).unwrap().saved.enemies[5] = 0;
    assert_eq!(read(&world), None);
    world.player_mut(mine).unwrap().saved.enemies[5] = 1;
    world.goals_mut().remove(goal);
    assert_eq!(read(&world), None);
}

#[test]
fn a_priest_stops_converting_an_ally() {
    let sim_world = &mut crate::World::new();
    let mut h = Priest::default();
    update_conversion(&mut h, Some(UnitClassHandle::fixture(1)), Some(UnitHandle::fixture(2)), convert, sim_world);
    assert_eq!(h.events, [Release, Clear]);
    assert_eq!(h.base.start_actions, [(2, EEUnitActionID::kActionIdle)]);
}

#[test]
fn a_priest_warns_the_owner_then_waits_out_the_minimum_time() {
    let sim_world = &mut crate::World::new();
    let mut h = Priest { enemy: true, indicator: u32::MAX, ..Default::default() };
    update_conversion(&mut h, Some(UnitClassHandle::fixture(1)), Some(UnitHandle::fixture(2)), convert, sim_world);
    let effect = crate::game_ids::EEGraphicEffectID::kGraphicEffectPriestConversionIndiator as u32;
    assert_eq!(h.events, [Effect(7, effect), Warn(7)]);
    assert_eq!(h.indicator, effect + 1);
}
#[test]
fn conversion_uses_the_dispatch_class_and_the_owning_world_clock_across_wrap() {
    use crate::ids::ClassId;
    use crate::units::unit_queries::UnitQueries;
    use crate::world::{Unit, UnitClass, World};

    let mut world = World::new();
    let mut dispatch = UnitClass::new();
    dispatch.fields.min_conversion_time = 5;
    let class = world.unit_classes_mut().insert(ClassId::new(1), dispatch);
    let mut priest = Box::new(Unit::new(true));
    priest.complex.work_timer = 731;
    priest.complex.conversion_start_time = u32::MAX - 2;
    let (id, unit) = world.units_mut().insert(priest, false);
    let query = UnitQueries { unit, class: Some(class) };
    world.install_legacy_physics(crate::units::physics_save::EeUnitsPhysicsSaved {
        game_time: 1,
        tick_seconds: 0.25,
        ..world.saved_physics()
    });
    world.publish_clock();
    assert!(ConversionStep::prepare(query.resolve(&world), None).is_none());
    world.install_legacy_physics(crate::units::physics_save::EeUnitsPhysicsSaved {
        game_time: 2,
        ..world.saved_physics()
    });
    let step = ConversionStep::prepare(query.resolve(&world), None).unwrap();
    assert_eq!(step.input.work_timer, 731);
    assert_eq!(step.input.tick_seconds, 0.25);
    assert_eq!(step.input.adaptation, 0);
    let _removed = world.units_mut().remove(id).unwrap();
    assert!(ConversionStep::prepare(query.resolve(&world), None).is_none());
}

#[test]
fn conversion_draws_once_when_due_and_accepts_the_exact_threshold() {
    let attempt = |sample| {
        ConversionStep {
            input: EeCombatConversionIn {
                work_timer: 750,
                tick_seconds: 0.25,
                factor: 1.,
                rate: 0.5,
                ..Default::default()
            },
            trace: Default::default(),
        }
        .resolve(|chance| Some(sample <= chance))
        .unwrap()
    };
    let hit = attempt(0.5);
    assert!(hit.success);
    assert_eq!(hit.timer, 0);
    let miss = attempt(0.51);
    assert!(!miss.success);
    assert_eq!(miss.timer, 0);
}

#[test]
fn a_conversion_not_due_advances_the_work_timer() {
    let sim_world = &mut crate::World::new();
    let mut h = Priest { enemy: true, late: true, base: Mock::default().with_seconds(0.125), ..Default::default() };
    update_conversion(&mut h, Some(UnitClassHandle::fixture(1)), Some(UnitHandle::fixture(2)), convert, sim_world);
    assert!(h.base.edited(Some(UnitHandle::fixture(2)), UnitEdit::WorkTimer(185)));
    assert_eq!(h.events, [Timer]);
}
#[test]
fn a_conversion_converts_and_spends_the_faith() {
    let sim_world = &mut crate::World::new();
    let mut h = Priest::default();
    convert_target(
        &mut h,
        Some(UnitClassHandle::fixture(1)),
        Some(UnitHandle::fixture(2)),
        Some(UnitHandle::fixture(7)),
        convert,
        sim_world,
    );
    assert_eq!(h.events, [Release, Converted(7), Spend(5), Play(70)]);
}
#[test]
fn area_conversion_walks_the_seen_units_backwards() {
    let sim_world = &mut crate::World::new();
    let mut h =
        Priest { area: true, base: Mock::default().with_complex(Some(UnitHandle::fixture(13))), ..Default::default() };
    convert_target(
        &mut h,
        Some(UnitClassHandle::fixture(1)),
        Some(UnitHandle::fixture(2)),
        Some(UnitHandle::fixture(7)),
        convert,
        sim_world,
    );
    assert_eq!(h.base.conversion_records.len(), 2);
    assert_eq!(h.base.complex_reads, [12, 11]);
    assert_eq!(h.conversion_checks, [13, 13]);
}
#[test]
fn area_conversion_skips_missing_complexes_before_formula_capture() {
    let sim_world = &mut crate::World::new();
    let mut h = Priest { area: true, base: Mock::default().with_complex(None), ..Default::default() };
    convert_target(
        &mut h,
        Some(UnitClassHandle::fixture(1)),
        Some(UnitHandle::fixture(2)),
        Some(UnitHandle::fixture(7)),
        convert,
        sim_world,
    );
    assert_eq!(h.base.complex_reads, [12, 11]);
    assert!(h.conversion_checks.is_empty());
    assert!(h.base.conversion_records.is_empty());
    assert_eq!(h.events, [Release, Converted(7), Spend(5), Play(70)]);
}
#[test]
fn can_convert_records_its_decision() {
    let sim_world = &mut crate::World::new();
    let mut h = Priest::default();
    let (result, _) = can_convert(&mut h, Some(UnitHandle::fixture(2)), Some(UnitHandle::fixture(7)), sim_world);
    assert!(!result);
    let [(input, output)] = h.base.conversion_records.as_slice() else { panic!("expected a single CBCN record") };
    assert_eq!(input.target_hit_points, 7);
    assert_eq!(*output, decide_can_convert(input));
}

#[test]
fn missing_ammo_skips_the_damage_table() {
    assert_eq!(conversion_damage(-1, |_| panic!("invalid column")), 0.);
    assert_eq!(
        conversion_damage(0, |ammo| {
            assert_eq!(ammo, 0);
            1.25
        }),
        1.25
    );
}

fn temple_world() -> (crate::World, Option<UnitClassHandle>, UnitHandle) {
    let mut world = crate::World::new();
    let mut u = Box::new(crate::world::Unit::new(true));
    u.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    u.complex.conversion_effect.value = u32::MAX;
    let (id, unit) = world.units_mut().insert(u, true);
    world.units_mut().get_mut(id).unwrap().unit.complex_unit = Some(id);
    let mut temple = crate::world::UnitClass::new();
    temple.fields.category = EEUnitCategory::kUnitCategoryBuildingPriest;
    let class = world.unit_classes_mut().insert(crate::ids::ClassId::new(1), temple);
    (world, Some(class), unit)
}

#[test]
fn temple_queues_swirl_then_smoke_and_clears_their_handles() {
    let sim_world = &mut crate::World::new();
    use crate::world::{effects::EffectHandle, graphic_effects::EffectRow, outputs::Output};
    let (mut world, class, unit) = temple_world();
    let indicator = crate::game_ids::EEGraphicEffectID::kGraphicEffectPriestConversionIndiator as u32;
    let mut rows: Vec<Option<EffectRow>> = (0..=indicator.max(0xda)).map(|_| None).collect();
    for index in [indicator, 0xd9, 0xda] {
        rows[index as usize] = Some(EffectRow {
            fields: ee_data::tables::EeDataGraphicEffectFields { kind: 4, ..Default::default() },
            object: None,
            linked: [0; 3],
        });
    }
    world.shared.graphic_effects.replace(rows);
    let fx = ConversionEffects::read(&world, world.units().get_by_handle(unit));
    let mut setup = TowerSetup::new(Some(unit), fx);
    let priest = UnitQueries { unit: Some(unit), class };
    // Keep the outputs queued, as a standalone caller would.
    assert!(setup.advance(&mut world, priest).is_continue());
    assert_eq!(world.units().get_by_handle(unit).unwrap().complex.conversion_effect.value, u32::MAX);
    assert!(setup.advance(&mut world, priest).is_continue());
    assert_eq!(world.units().get_by_handle(unit).unwrap().complex.cloaked, 0);
    assert!(setup.advance(&mut world, priest).is_continue());
    assert_eq!(world.units().get_by_handle(unit).unwrap().complex.grow_time, 0);
    assert!(matches!(setup.advance(&mut world, priest), std::ops::ControlFlow::Break(Some(_))));
    let fields = &world.units().get_by_handle(unit).unwrap().complex;
    let (swirl, smoke) = (fields.cloaked, fields.grow_time);
    assert_ne!(swirl, 0);
    assert_ne!(smoke, 0);
    assert_ne!(swirl, smoke);
    assert_eq!(world.take_outputs().unwrap().len(), 3);
    finish_conversion(&mut world, UnitQueries { unit: Some(unit), class: None }, None, sim_world);
    assert!(!world.has_outputs());
    finish_conversion(&mut world, UnitQueries { unit: Some(unit), class }, None, sim_world);
    assert_eq!(
        world.take_outputs().unwrap(),
        [Output::DestroyEffect(EffectHandle(swirl)), Output::DestroyEffect(EffectHandle(smoke))]
    );
    let fields = &world.units().get_by_handle(unit).unwrap().complex;
    assert_eq!((fields.cloaked, fields.grow_time), (0, 0));
}

#[test]
fn temple_handles_preserve_the_signed_swirl_sentinel() {
    let sim_world = &mut crate::World::new();
    use crate::world::{effects::EffectHandle, outputs::Output};
    let (mut world, class, unit) = temple_world();
    UnitEdit::Cloaked(u32::MAX).apply_in(&mut world, unit);
    UnitEdit::GrowTime(u32::MAX).apply_in(&mut world, unit);
    finish_conversion(&mut world, UnitQueries { unit: Some(unit), class }, None, sim_world);
    assert_eq!(world.take_outputs().unwrap(), [Output::DestroyEffect(EffectHandle(u32::MAX))]);
    let fields = &world.units().get_by_handle(unit).unwrap().complex;
    assert_eq!((fields.cloaked, fields.grow_time), (u32::MAX, 0));
}

#[test]
fn the_timers_step_and_note_while_capturing() {
    let mut w = crate::World::new();
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.rts.unit_id = 42;
    unit.complex.reload_timer = 250;
    unit.complex.target_search_timer = 0;
    unit.complex.rotting_away_time = 250;
    unit.complex.heal_search_timer = 1.5;
    unit.unit.resource_amount = 3;
    let (id, handle) = w.units_mut().insert(unit, false);
    let mut expected = crate::units::notes::Notes::default();
    TimerStep::Combat(100).apply_in(&mut w, Some(handle), true).unwrap();
    expected.step(1, 42, &[250, 100, 1, 150]);
    expected.step(2, 42, &[0, 100, 0, 0]);
    assert_eq!(TimerStep::Rotting(100).apply_in(&mut w, Some(handle), true), Some(150));
    expected.step(5, 42, &[250, 100, 150]);
    w.units_mut().get_mut(id).unwrap().complex.rotting_away_time = 3950;
    TimerStep::ResourcesRotting(100).apply_in(&mut w, Some(handle), true).unwrap();
    expected.step(6, 42, &[3950, 3, 100, 50, 2]);
    TimerStep::HealSearch(500.0).apply_in(&mut w, Some(handle), true).unwrap();
    expected.step(3, 42, &[1.5f32.to_bits(), 500.0f32.to_bits(), 1, 1.0f32.to_bits()]);
    assert_eq!(w.unit_notes().commit(2), expected.commit(2));
    let unit = w.units().get(id).unwrap();
    assert_eq!(unit.complex.reload_timer, 150);
    assert_eq!(unit.complex.target_search_timer, 0);
    assert_eq!(unit.complex.rotting_away_time, 50);
    assert_eq!(unit.unit.resource_amount, 2);
    assert_eq!(unit.complex.heal_search_timer, 1.0);
}

#[test]
fn combat_timers_count_down_and_capture_in_order() {
    let mut w = crate::World::new();
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.rts.unit_id = 21;
    unit.complex.reload_timer = 25;
    unit.complex.target_search_timer = 180;
    let (id, handle) = w.units_mut().insert(unit, false);
    TimerStep::Combat(0).apply_in(&mut w, Some(handle), false).unwrap();
    assert_eq!(w.unit_notes().commit(7), crate::units::notes::Notes::default().commit(7));
    assert_eq!(TimerStep::Combat(50).apply_in(&mut w, None, true), None);
    TimerStep::Combat(50).apply_in(&mut w, Some(handle), true).unwrap();
    let unit = w.units().get(id).unwrap();
    assert_eq!((unit.complex.reload_timer, unit.complex.target_search_timer), (0, 130));
    let mut expected = crate::units::notes::Notes::default();
    expected.step(1, 21, &[25, 50, 1, 0]);
    expected.step(2, 21, &[180, 50, 1, 130]);
    assert_eq!(w.unit_notes().commit(7), expected.commit(7));
}

#[test]
fn queued_goal_kinds_follow_the_first_queue_without_mutating_it() {
    let mut world = crate::World::new();
    let mut unit = crate::world::Unit::new(true);
    assert_eq!(queued_kind(&world, &unit, 0), None);
    let a = crate::units::goal_obj::goal_new_in(&mut world, EEUnitGoalKind::kGoalLocation, false, 0);
    let b = crate::units::goal_obj::goal_new_in(&mut world, EEUnitGoalKind::kGoalBuildRepair, false, 0);
    unit.push_owned_goal_queue(Box::new(crate::units::goals::EeUnitsGoalQueue {
        goals: vec![Some(a), None, Some(b)],
        ..Default::default()
    }));
    assert_eq!(queued_kind(&world, &unit, 2), Some(EEUnitGoalKind::kGoalBuildRepair));
    assert_eq!(queued_kind(&world, &unit, 1), None);
    assert_eq!(queued_kind(&world, &unit, 0), Some(EEUnitGoalKind::kGoalLocation));
    assert_eq!(queued_kind(&world, &unit, 3), None);
    use crate::units::step::UnitStep;
    unit.unit.hit_points = 0;
    unit.unit.resource_amount = 9;
    let (id, handle) = world.units_mut().insert(Box::new(unit), true);
    assert_eq!(UnitStep::new(&mut world, handle, false).prepare_research(), None);
    assert_eq!(world.units().get(id).unwrap().unit.resource_amount, 9);
    world.units_mut().get_mut(id).unwrap().unit.hit_points = 5;
    assert_eq!(UnitStep::new(&mut world, handle, false).prepare_research(), Some(true));
    let unit = world.units().get(id).unwrap();
    assert_eq!(unit.unit.resource_amount, 0);
    assert_eq!(unit.owned_goal_queue(0).unwrap().goals, [Some(a), None, Some(b)]);
}

#[test]
fn spending_faith_keeps_the_low_word_of_signed_subtraction() {
    let mut world = crate::World::new();
    let (id, handle) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    for (power, cost) in [(20, 5), (0, 1), (i32::MIN, 1), (i32::MAX, -1)] {
        UnitEdit::Power(power).apply_in(&mut world, handle).unwrap();
        world.units_mut().get_mut(id).unwrap().complex.conversion_start_time = 99;
        spend_conversion_faith(&mut world, Some(handle), cost);
        assert_eq!(world.units().get(id).unwrap().complex.conversion_start_time, 0);
        assert_eq!(world.units().get(id).unwrap().complex.power, (i64::from(power) - i64::from(cost)) as i32);
    }
}

#[test]
fn due_citizen_clears_the_timer_even_if_its_node_is_missing() {
    let mut world = crate::World::new();
    let (key, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    let c = &mut world.units_mut().get_mut(key).unwrap().complex;
    c.current_research = Some(TechnologyId::new(400));
    c.production_time = 2;
    assert_eq!(take_due_research(&mut world, unit.into()), None);
    assert_eq!(world.units().get(key).unwrap().complex.production_time, 2);
    world.units_mut().get_mut(key).unwrap().complex.production_time = 1;
    assert_eq!(take_due_research(&mut world, unit.into()), None);
    assert_eq!(world.units().get(key).unwrap().complex.production_time, 0);
}

#[test]
fn conversion_claim_rechecks_disable_reason_before_queuing_indicator_release() {
    use crate::world::{effects::EffectHandle, outputs::Output};
    let (mut world, _, priest) = temple_world();
    UnitEdit::ConversionEffect(19).apply_in(&mut world, priest);
    let slot = crate::ids::PlayerId::new(1).unwrap();
    world.set_player(slot, Box::new(crate::world::Player::new()));
    let (id, target) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    let victim = world.units_mut().get_mut(id).unwrap();
    victim.rts.player = Some(slot);
    victim.rts.tile_node = Some(crate::ids::UnitId::from_parts(1, u32::MAX));
    victim.unit.complex_unit = Some(id);
    victim.complex.is_disabled = true;
    victim.complex.disabled_reason = Some(crate::ids::CalamityId::new(1));
    assert_eq!(claim_target(&mut world, Some(priest), Some(target)), None);
    assert!(!world.has_outputs());
    world.units_mut().get_mut(id).unwrap().complex.disabled_reason = Some(ee_data::known::calamity::LOGIC_BOMB);
    let owner = world.player_key(slot);
    assert_eq!(claim_target(&mut world, Some(priest), Some(target)), Some((owner, true)));
    assert_eq!(world.take_outputs().unwrap(), [Output::DestroyEffect(EffectHandle(19))]);
    assert_eq!(world.units().get_by_handle(priest).unwrap().complex.conversion_effect.value, 19);
}

#[test]
fn conversion_area_resolves_parts_and_sight_again_after_each_callback() {
    let (mut world, _, priest) = temple_world();
    let owner = crate::ids::PlayerId::new(1).unwrap();
    world.set_player(owner, Box::new(crate::world::Player::new()));
    world.player_mut(owner).unwrap().rts.sees_all = true;
    let id = world.units().id_of_handle(priest).unwrap();
    world.units_mut().get_mut(id).unwrap().rts.player = Some(owner);
    let (other, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    let record = world.units_mut().get_mut(other).unwrap();
    record.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    record.unit.complex_unit = Some(other);
    let query = crate::units::unit_queries::UnitQueries { unit: priest, class: None };
    let mut area = ConversionArea {
        converted: Some(unit),
        old_player: None,
        stats: Some(Some(StatsHandle::fixture(5))),
        near: vec![unit, unit, unit, UnitHandle::fixture(usize::MAX)],
    };
    let next = |area: &mut ConversionArea, world: &crate::World| {
        let player = query.resolve(world).view().and_then(|u| u.player_in(world));
        area.next_visible(world, player.as_ref())
    };
    assert_eq!(next(&mut area, &world), Some((Some(unit), Some(unit))));
    world.units_mut().get_mut(other).unwrap().unit.complex_unit = Some(id);
    assert_eq!(next(&mut area, &world), Some((Some(unit), Some(priest))));
    world.player_mut(owner).unwrap().rts.sees_all = false;
    assert_eq!(next(&mut area, &world), None);
    assert!(area.near.is_empty());
    assert_eq!(area.stats, Some(Some(StatsHandle::fixture(5))));
}

#[test]
fn tower_cleanup_rereads_smoke_after_the_swirl_destroy_callback() {
    let sim_world = &mut crate::World::new();
    use crate::world::{effects::EffectHandle, outputs::Output};
    struct Sink {
        world: crate::World,
        unit: UnitHandle,
        seen: Vec<(u32, u32, u32)>,
    }
    impl crate::units::eu_more::UnitRecords for Sink {
        fn records<R>(&mut self, change: impl FnOnce(&mut crate::World) -> R, _sim_world: &mut crate::World) -> R {
            let result = change(&mut self.world);
            if let Some(outputs) = self.world.take_outputs() {
                let [Output::DestroyEffect(EffectHandle(handle))] = outputs.as_slice() else {
                    panic!("expected one destruction")
                };
                let fields = &self.world.units().get_by_handle(self.unit).unwrap().complex;
                assert_eq!(fields.conversion_effect.value, if *handle == 19 { 19 } else { u32::MAX });
                self.seen.push((*handle, fields.cloaked, fields.grow_time));
                if *handle == 7 {
                    UnitEdit::GrowTime(11).apply_in(&mut self.world, self.unit);
                }
            }
            result
        }
    }
    let (mut world, class, unit) = temple_world();
    UnitEdit::Cloaked(7).apply_in(&mut world, unit);
    UnitEdit::GrowTime(8).apply_in(&mut world, unit);
    UnitEdit::ConversionEffect(19).apply_in(&mut world, unit);
    let (_, target) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    let mut sink = Sink { world, unit, seen: Vec::new() };
    assert_eq!(
        finish_conversion(&mut sink, UnitQueries { unit: Some(unit), class }, Some(Some(target)), sim_world),
        Some(None)
    );
    assert_eq!(sink.seen, [(19, 7, 8), (7, 7, 8), (11, 0, 11)]);
    let fields = &sink.world.units().get_by_handle(unit).unwrap().complex;
    assert_eq!((fields.cloaked, fields.grow_time), (0, 0));
}

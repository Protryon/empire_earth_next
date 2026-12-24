use super::*;
use crate::ids::GoalId;
use crate::world::graphic_effects::GraphicEffectId;
use ee_data::known;

#[derive(Debug, PartialEq)]
enum Event {
    Splash(GraphicEffectId, [f32; 3]),
    Place([f32; 3], bool),
    DeathEffect,
    Sound,
    PhysicsAction(u32),
    Animation(i32),
    DropPath,
    Rot(i32),
    Unload(i32, i32),
    KillCargo,
    Fire,
    Untint,
    Sight(bool),
    ClearHealth,
    Random,
    Chance,
    Cast,
    Start(EEUnitActionID),
    ActionChanged,
    Remains,
    Ground([f32; 3], bool),
    Retarget(Option<GoalId>, Option<UnitHandle>),
    BaseAction,
    Population(i32),
    Hide,
    Step,
    Orbitals,
    Effects,
    SoundRefresh,
    RotTick,
    Opacity(f32),
    FlightTime(i32),
    Cloak(i32),
    WaterPlane,
}
use Event::*;

#[derive(Default)]
pub(super) struct Shot<'a> {
    _owner: std::marker::PhantomData<&'a ()>,
    state: Flight,
    impact: Impact,
    death_sound: bool,
    rotting_time: i32,
    cargo: u32,
    sight: f32,
    target: AttackTarget,
    attack_location: ([f32; 3], bool),
    charge: i32,
    remains: bool,
    in_set: bool,
    draw: f32,
    chance: f32,
    tick: i32,
    position_z: f32,
    off_map: bool,
    physics: bool,
    after_fire: Option<Flight>,
    goal_after_draw: Option<EEUnitGoalKind>,
    after_step: Option<Flight>,
    events: Vec<Event>,
}

impl Shot<'_> {
    fn new(command: EEUnitActionID) -> Self {
        Self { state: Flight { command: Some(command), ..Default::default() }, ..Default::default() }
    }
    pub(super) fn flight(&self, _sim_world: &mut crate::World) -> Flight {
        self.state
    }
    fn run(&mut self, execute: impl FnOnce(&mut Self, ShotStart, &mut crate::World) -> ShotEnd) {
        let start = ShotStart { flight: self.state, impact: self.impact, target: self.target };
        let end = execute(self, start, &mut crate::World::new());
        self.finish(end);
    }
    fn tick_shot(&mut self, timer: FlightTimer, sim_world: &mut crate::World) {
        let on_map = !self.off_map;
        let end = advance(self, on_map, timer, sim_world);
        self.finish(end);
    }
    fn finish(&mut self, end: ShotEnd) {
        match end {
            ShotEnd::Action => {}
            ShotEnd::Retire => self.retire_missile(),
            ShotEnd::Motion(timer) => {
                if let Some(transform) = self.finish_motion(timer) {
                    self.water_plane(transform);
                }
            }
        }
    }
    pub(super) fn begin_impact(&mut self, effect: Option<ImpactEffect>) {
        match effect {
            Some(ImpactEffect::Splash { graphic, at }) => self.events.push(Splash(graphic, at)),
            Some(ImpactEffect::Death { graphic, at, project }) => {
                assert_eq!(Some(graphic), self.impact.death);
                self.events.push(Place(at, project));
                self.events.push(DeathEffect);
            }
            None => {}
        }
        if self.death_sound {
            self.events.push(Sound);
        }
        self.events.push(PhysicsAction(2));
    }
    pub(super) fn animate(&mut self, animation: ShotAnimation, _sim_world: &mut crate::World) -> Flight {
        if let ShotAnimation::Impact(effect) = animation {
            self.begin_impact(effect);
        }
        self.events.push(Animation(animation.index()));
        match animation {
            ShotAnimation::Impact(_) => self.events.push(DropPath),
            ShotAnimation::Rotting => self.events.push(Rot(self.rotting_time)),
        }
        self.state
    }
    pub(super) fn unload(&mut self, x: i32, y: i32, _sim_world: &mut crate::World) {
        self.events.push(Unload(x, y));
    }
    pub(super) fn kill_cargo(&mut self, _sim_world: &mut crate::World) {
        if self.cargo != 0 {
            self.events.push(KillCargo);
        }
    }
    pub(super) fn fire(&mut self, _sim_world: &mut crate::World) {
        self.events.push(Fire);
        if let Some(next) = self.after_fire.take() {
            self.state = next;
        }
    }
    pub(super) fn settle_projectile(&mut self, _sim_world: &mut crate::World) -> Option<EEUnitGoalKind> {
        if self.state.untints_target() {
            self.events.push(Untint);
        }
        if self.sight > 0. {
            self.events.push(Sight(false));
        }
        self.state.health = 0;
        self.events.push(ClearHealth);
        if self.sight > 0. {
            self.events.push(Sight(true));
        }
        if self.in_set && self.state.unit_type == known::unit::FLAMING_ARROW {
            self.events.push(Random);
            if let Some(goal) = self.goal_after_draw {
                self.state.goal = Some(goal);
            }
            self.events.push(Chance);
            if IgnitionRoll::from_draw(self.draw).succeeds(self.chance) {
                self.events.push(Cast);
            }
        }
        self.state.goal
    }
    pub(super) fn start_action(&mut self, action: EEUnitActionID, _sim_world: &mut crate::World) {
        self.events.push(Start(action));
    }
    pub(super) fn action_changed(&mut self, _sim_world: &mut crate::World) {
        self.events.push(ActionChanged);
    }
    pub(super) fn announce_hit(&mut self, _sim_world: &mut crate::World) {}
    pub(super) fn create_remains(&mut self, _sim_world: &mut crate::World) {
        if self.remains {
            self.events.push(Remains);
        }
    }

    pub(super) fn attack_ground(&mut self, at: [f32; 3], _sim_world: &mut crate::World) {
        self.events.push(Ground(at, false));
    }
    pub(super) fn retarget(&mut self, goal: Option<GoalId>, target: Option<UnitHandle>, _sim_world: &mut crate::World) {
        self.events.push(Retarget(goal, target));
    }
    pub(super) fn base_action(&mut self, _sim_world: &mut crate::World) {
        self.events.push(BaseAction);
    }
    pub(super) fn switch_to_ground(&mut self, goal: Option<GoalId>, _sim_world: &mut crate::World) {
        assert_eq!(goal, self.target.goal);
        self.events.push(Ground(self.attack_location.0, self.attack_location.1));
    }
    pub(super) fn retire_missile(&mut self) {
        if self.charge > 0 {
            self.events.push(Population(self.charge));
        }
        self.events.push(Hide);
    }
    pub(super) fn step_physics(&mut self, _sim_world: &mut crate::World) {
        if self.physics {
            self.events.push(Step);
            if let Some(next) = self.after_step.take() {
                self.state = next;
            }
        }
    }
    pub(super) fn orbitals(&mut self, _sim_world: &mut crate::World) {
        self.events.push(Orbitals);
    }
    pub(super) fn effects(&mut self, _sim_world: &mut crate::World) {
        self.events.push(Effects);
    }
    pub(super) fn refresh_sound(&mut self, _sim_world: &mut crate::World) {
        self.events.push(SoundRefresh);
    }
    pub(super) fn finish_motion(&mut self, timer: FlightTimer) -> Option<[[f32; 4]; 4]> {
        if self.state.command == Some(crate::unit_ids::EEUnitActionID::kActionUnitRotting) {
            self.events.push(RotTick);
        }
        if let Some(value) = timer.fade(self.state.command, || self.position_z) {
            self.events.push(Opacity(value));
        }
        let (time, cloak) = timer.changes(self.state, self.tick.max(1));
        if let Some(value) = time {
            self.events.push(FlightTime(value));
        }
        if let Some(value) = cloak {
            self.events.push(Cloak(value));
        }
        (matches!(timer, FlightTimer::Torpedo) && self.state.location[2] > 0.).then_some([[0.; 4]; 4])
    }
    pub(super) fn water_plane(&mut self, _transform: [[f32; 4]; 4]) {
        self.events.push(WaterPlane);
    }
}

#[test]
fn a_projectile_hit_on_land() {
    let mut m = Shot::new(crate::unit_ids::EEUnitActionID::kActionHitTarget);
    m.state.location = [3.5, 4.5, 0.5];
    m.state.goal = Some(EEUnitGoalKind::kGoalAttackUnit);
    m.impact = Impact {
        tile_height: 1.,
        death: GraphicEffectId::from_handle(8),
        position: m.state.location,
        ..Default::default()
    };
    m.death_sound = true;
    m.sight = 2.;
    m.remains = true;
    m.run(projectile_action);
    assert_eq!(
        m.events,
        [
            Place([3.5, 4.5, 0.5], true),
            DeathEffect,
            Sound,
            PhysicsAction(2),
            Animation(4),
            DropPath,
            Fire,
            Sight(false),
            ClearHealth,
            Sight(true),
            Start(crate::unit_ids::EEUnitActionID::kActionDead),
            ActionChanged,
            Remains
        ]
    );
}

#[test]
fn an_empty_parachute_finishes_unloading_without_kills() {
    let mut shot = Shot::new(crate::unit_ids::EEUnitActionID::kActionHitTarget);
    shot.state.unit_type = known::unit::PARACHUTE_BOMB;
    shot.run(projectile_action);
    assert!(shot.events.contains(&Unload(0, 0)));
    assert!(!shot.events.contains(&KillCargo));
}

#[test]
fn a_splash_uses_the_waterline_but_cargo_uses_the_original_tile() {
    let mut m = Shot::new(crate::unit_ids::EEUnitActionID::kActionHitTarget);
    m.state.location = [7.75, 2.25, -0.5];
    m.state.goal = Some(EEUnitGoalKind::kGoalAttackGround);
    m.state.unit_type = known::unit::PARACHUTE_BOMB;
    m.impact = Impact {
        tile_height: -1.,
        splash: GraphicEffectId::from_handle(10),
        death: GraphicEffectId::from_handle(11),
        position: m.state.location,
    };
    m.cargo = 2;
    m.run(projectile_action);
    assert_eq!(
        m.events,
        [
            Splash(GraphicEffectId::from_handle(10).unwrap(), [7.75, 2.25, 0.]),
            PhysicsAction(2),
            Animation(4),
            DropPath,
            Unload(7, 2),
            KillCargo,
            ClearHealth,
            Start(crate::unit_ids::EEUnitActionID::kActionDying),
            ActionChanged
        ]
    );
}

#[test]
fn firing_can_replace_the_goal_before_untint_and_death() {
    let mut m = Shot::new(crate::unit_ids::EEUnitActionID::kActionHitTarget);
    m.state.goal = Some(EEUnitGoalKind::kGoalAttackGround);
    m.state.unit_type = known::unit::BOMB_FOR_SAS_EXPLOSIVE_EXPERT;
    m.after_fire = Some(Flight { goal: Some(EEUnitGoalKind::kGoalAttackUnit), ..m.state });
    m.run(projectile_action);
    assert_eq!(
        m.events[3..],
        [Fire, Untint, ClearHealth, Start(crate::unit_ids::EEUnitActionID::kActionDead), ActionChanged]
    );
}

#[test]
fn the_goal_after_the_ignition_draw_controls_the_death_action() {
    let mut m = Shot::new(crate::unit_ids::EEUnitActionID::kActionHitTarget);
    m.state.goal = Some(EEUnitGoalKind::kGoalAttackUnit);
    m.state.unit_type = known::unit::FLAMING_ARROW;
    m.in_set = true;
    m.goal_after_draw = Some(EEUnitGoalKind::kGoalAttackGround);
    m.run(projectile_action);
    assert!(m.events.ends_with(&[
        Random,
        Chance,
        Cast,
        Start(crate::unit_ids::EEUnitActionID::kActionDying),
        ActionChanged
    ]));
}

#[test]
fn flaming_arrows_draw_once_only_for_eligible_targets_before_reading_the_chance() {
    for (eligible, roll, cast) in [(true, 0.25, true), (true, 0.2501, false), (false, 0., false)] {
        let mut m = Shot::new(crate::unit_ids::EEUnitActionID::kActionHitTarget);
        m.state.unit_type = known::unit::FLAMING_ARROW;
        m.in_set = eligible;
        m.draw = roll;
        m.chance = 25.;
        m.run(projectile_action);
        assert_eq!(m.events.contains(&Cast), cast);
        assert_eq!(m.events.iter().filter(|e| **e == Random).count(), usize::from(eligible));
        if eligible {
            assert_eq!(m.events[5..7], [Random, Chance]);
        } else {
            assert!(!m.events.contains(&Chance));
        }
    }
}

#[test]
fn a_dead_target_leaves_its_tile_but_a_live_target_redirects_to_its_container() {
    for (missile, health, want) in [
        (false, 0, vec![Ground([4., 7., 2.5], false)]),
        (false, 5, vec![Retarget(Some(GoalId::fixture(61)), Some(UnitHandle::fixture(97)))]),
        (true, 0, vec![Start(EEUnitActionID::kActionDying), ActionChanged]),
        (true, 5, vec![Retarget(Some(GoalId::fixture(61)), Some(UnitHandle::fixture(97)))]),
    ] {
        let mut m = Shot::new(crate::unit_ids::EEUnitActionID::kActionSelectNewTarget);
        m.target = AttackTarget {
            goal: Some(GoalId::fixture(61)),
            health,
            tile: [4., 7., 2.5],
            container: Some(UnitHandle::fixture(97)),
        };
        if missile {
            m.run(missile_action)
        } else {
            m.run(projectile_action)
        }
        assert_eq!(m.events, want);
    }
}

#[test]
fn the_other_actions() {
    let mut m = Shot::new(crate::unit_ids::EEUnitActionID::kActionUnitRotting);
    m.rotting_time = 4000;
    m.run(projectile_action);
    assert_eq!(m.events, [Animation(5), Rot(4000)]);
    let mut m = Shot::new(crate::unit_ids::EEUnitActionID::kActionAdvance);
    m.run(missile_action);
    assert_eq!(m.events, [BaseAction]);
    let mut m = Shot::new(crate::unit_ids::EEUnitActionID::kActionSwitchToAttackGround);
    m.attack_location = ([1., 2., 3.], true);
    m.run(missile_action);
    assert_eq!(
        m.events,
        [Ground([1., 2., 3.], true), Start(crate::unit_ids::EEUnitActionID::kActionAdvance), ActionChanged]
    );
}

#[test]
fn missile_hit_releases_population_after_action_change_and_before_hiding() {
    for (goal, ty, hp, cost, expected) in [
        (
            EEUnitGoalKind::kGoalAttackUnit,
            ClassId::new(0),
            1,
            3,
            vec![Fire, Start(crate::unit_ids::EEUnitActionID::kActionDead), ActionChanged, Population(3), Hide],
        ),
        (
            EEUnitGoalKind::kGoalAttackGround,
            known::unit::CP_ICBM,
            0,
            0,
            vec![Start(crate::unit_ids::EEUnitActionID::kActionDead), ActionChanged, Hide],
        ),
        (EEUnitGoalKind::kGoalAttackGround, ClassId::new(0), 1, 0, vec![Fire]),
    ] {
        let mut m = Shot::new(crate::unit_ids::EEUnitActionID::kActionHitTarget);
        m.state.goal = Some(goal);
        m.state.unit_type = ty;
        m.state.health = hp;
        m.charge = cost;
        m.run(missile_action);
        assert_eq!(m.events[3..], expected);
    }
}

#[test]
fn a_physics_step_can_change_the_order_and_flight_timer() {
    let sim_world = &mut crate::World::new();
    let mut m = Shot::new(crate::unit_ids::EEUnitActionID::kActionAdvance);
    m.physics = true;
    m.tick = 50;
    m.after_step = Some(Flight {
        command: Some(crate::unit_ids::EEUnitActionID::kActionUnitRotting),
        flight_time: 100,
        ..Default::default()
    });
    m.tick_shot(FlightTimer::Projectile, sim_world);
    assert_eq!(m.events, [Step, Orbitals, Effects, SoundRefresh, RotTick, FlightTime(150)]);
    let mut m = Shot::new(crate::unit_ids::EEUnitActionID::kActionFadingOutInSpace);
    m.physics = true;
    m.off_map = true;
    m.position_z = -3.;
    m.tick_shot(FlightTimer::Projectile, sim_world);
    assert_eq!(m.events, [Orbitals, Effects, SoundRefresh, Opacity(1.0 - -3.0 * -0.16666667), FlightTime(1)]);
}

#[test]
fn flight_timers_preserve_signed_cloak_checks_and_wrapping_projectile_time() {
    let inactive = Flight { flight_time: 0, cloak: u32::MAX as i32, ..Default::default() };
    assert_eq!(FlightTimer::Missile.changes(inactive, 5), (None, None));
    let falling = Flight { flight_time: -2, cloak: 1, ..Default::default() };
    assert_eq!(FlightTimer::Missile.changes(falling, 5), (Some(0), Some(0)));
    let rising = Flight { flight_time: i32::MAX, cloak: 5, ..Default::default() };
    assert_eq!(FlightTimer::Projectile.changes(rising, 1), (Some(i32::MIN), None));
}

#[test]
fn the_missile_and_torpedo_ticks() {
    let sim_world = &mut crate::World::new();
    let mut m = Shot::default();
    m.state.flight_time = 20;
    m.state.cloak = 1000;
    m.state.location[2] = 0.25;
    m.tick = 40;
    m.tick_shot(FlightTimer::Torpedo, sim_world);
    assert_eq!(m.events, [Effects, SoundRefresh, FlightTime(0), Cloak(960), WaterPlane]);
    let mut m = Shot::default();
    m.state.cloak = i32::MIN;
    m.tick_shot(FlightTimer::Missile, sim_world);
    assert_eq!(m.events, [Effects, SoundRefresh]);
}
#[test]
fn the_heal_goal_works_each_second() {
    let i = EeCombatHealWorkIn {
        command: crate::unit_ids::EEUnitActionID::kActionHealUnit,
        has_target: 1,
        target_hp: 50,
        same_player: 1,
        elapsed: 980,
        tick_ms: 25,
        healing: 8,
        max_hp: 55,
        ..Default::default()
    };
    assert_eq!(heal_work(&i), EeCombatHealWorkOut { work: 1, elapsed: 5, heal: 1, hit_points: 55 });
    assert_eq!(
        heal_work(&EeCombatHealWorkIn { elapsed: 10, ..i }),
        EeCombatHealWorkOut { work: 1, elapsed: 35, heal: 0, hit_points: 0 }
    );
    for no in [
        EeCombatHealWorkIn { command: crate::unit_ids::EEUnitActionID::kActionInvalid, ..i },
        EeCombatHealWorkIn { has_target: 0, ..i },
        EeCombatHealWorkIn { cinematic: 1, ..i },
        EeCombatHealWorkIn { target_hp: 0, ..i },
        EeCombatHealWorkIn { same_player: 0, target_enemy_of: 1, ..i },
    ] {
        assert_eq!(heal_work(&no), EeCombatHealWorkOut::default());
    }
    // another player's unit that is not at war with the healer's is healed
    assert_eq!(heal_work(&EeCombatHealWorkIn { same_player: 0, ..i }).heal, 1);
}

#[test]
fn the_shots_plain_reads_come_from_the_unit_store() {
    let mut world = crate::World::new();
    world.combat_records.put_unit(crate::combat::store::EeCombatStoredUnit {
        object: Some(UnitHandle::fixture(0x700)),
        command: crate::unit_ids::EEUnitActionID::kActionUnitRotting,
        location: [1.0f32.to_bits(), 2.0f32.to_bits(), (-0.5f32).to_bits()],
        goal_kind: None,
        unit_type: Some(ClassId::new(0x2d5)),
        hit_points: 12,
        tile: None,
        rotting_away_time: 300,
        flight_time: 77,
        cloak_timer: 0x8000_0005,
        ..Default::default()
    });
    let record = Flight::read(&world, Some(UnitHandle::fixture(0x700)));
    assert_eq!(record.command, Some(EEUnitActionID::kActionUnitRotting));
    assert_eq!(record.location, [1., 2., -0.5]);
    assert_eq!((record.goal, record.unit_type, record.health), (None, ClassId::new(0x2d5), 12));
    assert_eq!((record.flight_time, record.cloak), (77, i32::MIN + 5));
    assert_eq!(Flight::read(&world, Some(UnitHandle::fixture(0x701))).command, None);
}

#[test]
fn shot_entries_freeze_only_the_initial_state_before_physics() {
    let mut world = crate::World::new();
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    unit.rts.tile_xy = None;
    unit.unit.hit_points = 91;
    let (id, handle) = world.units_mut().insert(unit, false);
    let query = crate::units::unit_queries::UnitQueries { unit: handle, class: None };
    let action = ShotAction::read(&query.resolve(&world), true);
    let tick = ShotTick::read(&world, world.units().get(id).unwrap());
    let unit = world.units_mut().get_mut(id).unwrap();
    unit.rts.tile_xy.get_or_insert_default()[0] = 32;
    unit.unit.hit_points = 0;
    assert_eq!((action.start.flight.health, action.before), (91, EEUnitActionID::kActionInvalid));
    assert_eq!((tick.on_map, tick.before), (false, EEUnitActionID::kActionInvalid));
    let live = ShotAction::read(&query.resolve(&world), false);
    let live_tick = ShotTick::read(&world, world.units().get(id).unwrap());
    assert_eq!((live_tick.on_map, live.start.flight.health), (true, 0));
}

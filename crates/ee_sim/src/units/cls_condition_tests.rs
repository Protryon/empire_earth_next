//! cls_condition.rs's tests over a mock world: units with their records, the host's operations as a table of
//! answers, and a log of the operations asked (the statements' order).

use super::*;
use crate::game_ids::TerrainType;
use crate::ids::FamilyId;
use crate::ids::{ClassId, GoalId, UnitClassHandle, UnitHandle};
use crate::unit_ids::EEUnitGoalKind;
use crate::unit_ids::{EEUnitCategory, EEUnitTriggerID};
use crate::units::unit_fields::{EeUnitsComplexUnitFields, EeUnitsRtsUnitFields, EeUnitsUnitFields};
use ee_data::known;
use std::collections::BTreeMap;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Trace {
    Goal,
    GoalInfo,
    GoalCondition,
    GoalElapsed,
    GoalTarget,
    Behavior,
    MoveFreely,
    LocationQueued,
    LastAttacker,
    ConditionTarget,
    CanReach,
    InReach,
    CanBeAttacked,
    DamageFactor,
    DropLocation,
    LineOfSight,
    HitDistance,
    Distance3D,
    ResponseRange,
    DistanceTo,
    EnemyInRange,
    Owner,
    OffMap,
    Cargo,
    FrameCount,
    MaxVelocity,
    Obstacle,
    WaypointStep,
    Herd,
    AttackNearby,
    InitialContact,
    Waypoints,
    Position,
    GroundZ,
    Tile,
    BuildQueue,
    CanConvert,
    ConversionCost,
    AttackGoal,
    Crusader,
    SunkTopZ,
    Member,
    GateNear,
    Launch,
    QueuedGoal,
    MineDepleted,
    SecondaryTarget,
}
struct MockUnit {
    _rts: Box<EeUnitsRtsUnitFields>,
    unit: Box<EeUnitsUnitFields>,
    cx: Box<EeUnitsComplexUnitFields>,
    class: Box<EeUnitsUnitClassFields>,
    class_obj: UnitClassHandle,
    location: [f32; 3],
    land_building: bool,
    stats_attack: f32,
}

#[derive(Default)]
struct Mock {
    reads: usize,
    reload_on_callback: Option<i32>,
    power_on_callback: Option<i32>,
    units: BTreeMap<u64, MockUnit>,
    classes: BTreeMap<UnitClassHandle, Box<EeUnitsUnitClassFields>>,
    /// (op, a, b, c) -> answer; (op, a, b, c) -> f (the float out)
    answers: BTreeMap<(Trace, u64, u64, i64), i64>,
    floats: BTreeMap<(Trace, u64, u64, i64), f32>,
    points: BTreeMap<(Trace, u64), [f32; 3]>,
    landing: Option<Landing>,
    goals: BTreeMap<GoalId, Goal>,
    behavior: ee_data::tables::EeDataUnitBehaviorFields,
    owner: Owner,
    herd: Option<ee_data::tables::EeDataAnimalFields>,
    attack: Option<AttackGoal>,
    log: Vec<(Trace, i64)>,
}

/// The first category whose kinds include `kind` and none of `not`.
fn category(kind: ClassKinds, not: ClassKinds) -> EEUnitCategory {
    (0..256)
        .filter_map(EEUnitCategory::from_id)
        .find(|&c| class_kinds_of(c).is(kind) && !class_kinds_of(c).is(not))
        .unwrap()
}

impl Mock {
    fn answer(&mut self, op: Trace, a: u64, b: u64, c: i64) -> i64 {
        self.log.push((op, c));
        self.answers.get(&(op, a, b, c)).copied().unwrap_or_default()
    }

    fn class(&mut self, obj: u64, category: EEUnitCategory, unit_type: ClassId) -> UnitClassHandle {
        let c = EeUnitsUnitClassFields { category, unit_type: unit_type as _, ..Default::default() };
        let class = UnitClassHandle::from_u64(obj).unwrap();
        self.classes.insert(class, Box::new(c));
        class
    }
    fn unit(&mut self, obj: u64, class: UnitClassHandle) -> u64 {
        let c = **self.classes.get(&class).unwrap();
        self.units.insert(
            obj,
            MockUnit {
                _rts: Box::default(),
                unit: Box::new(EeUnitsUnitFields { hit_points: 10, ..Default::default() }),
                cx: Box::default(),
                class: Box::new(c),
                class_obj: class,
                location: [0.0; 3],
                land_building: false,
                stats_attack: 0.0,
            },
        );
        obj
    }
    fn set(&mut self, op: Trace, a: u64, b: u64, c: i64, v: i64) {
        self.answers.insert((op, a, b, c), v);
    }
    fn setf(&mut self, op: Trace, a: u64, b: u64, c: i64, v: f32) {
        self.floats.insert((op, a, b, c), v);
    }
    fn asked(&self, op: Trace) -> bool {
        self.log.iter().any(|&(o, _)| o == op)
    }
}

impl TriggerRecords for Mock {
    fn gate_near(&mut self, source: &Condition, passers: bool, _sim_world: &crate::World) -> bool {
        let key = (
            Trace::GateNear,
            UnitHandle::opt_u64(source.unit),
            UnitClassHandle::opt_u64(source.class),
            i64::from(passers),
        );
        self.log.push((key.0, key.3));
        self.answers.get(&key).copied().unwrap_or_default() != 0
    }
    fn landing(&mut self, source: &Condition, _animal: bool, _sim_world: &crate::World) -> Option<Landing> {
        assert_eq!((source.class, source.unit), (Some(CLASS), UnitHandle::from_u64(UNIT)));
        self.landing
    }
    fn class_facts(&mut self, class: Option<UnitClassHandle>) -> ClassFacts {
        ClassFacts::from(&**self.classes.get(&class.unwrap()).unwrap())
    }
    fn altitude(&mut self, unit: Option<UnitHandle>) -> f32 {
        self.units[&UnitHandle::opt_u64(unit)].location[2]
    }
    fn unit_snap(&mut self, obj: Option<UnitHandle>) -> CondUnit {
        let u = self.units.get(&UnitHandle::opt_u64(obj)).unwrap();
        CondUnit::read(&u.cx, &u.unit, Some(&u.class))
    }
    fn goal_info(&mut self, unit: Option<UnitHandle>, state: bool) -> Option<Goal> {
        let obj = GoalId::tagged(self.answer(Trace::Goal, UnitHandle::opt_u64(unit), 0, i64::from(state)) as u64)?;
        self.log.push((Trace::GoalInfo, 0));
        Some(self.goals.get(&obj).copied().unwrap_or_else(|| Goal::from_record(obj, None)))
    }
    fn state(&mut self, unit: Option<UnitHandle>, focus: Focus) -> TriggerState {
        let int = |step, c| self.answers.get(&(step, UnitHandle::opt_u64(unit), 0, c)).copied().unwrap_or_default();
        let float =
            |step, target| self.floats.get(&(step, UnitHandle::opt_u64(unit), target, 0)).copied().unwrap_or_default();
        let point = |step| self.points.get(&(step, UnitHandle::opt_u64(unit))).copied().unwrap_or_default();
        let mut state = TriggerState {
            state_goal: GoalId::tagged(int(Trace::Goal, 1) as u64),
            power: self.units.get(&UnitHandle::opt_u64(unit)).map_or(0, |u| u.cx.power),
            last_attacker: UnitHandle::from_u64(int(Trace::LastAttacker, 0) as u64),
            cargo: int(Trace::Cargo, 0) as usize,
            ..Default::default()
        };
        match focus {
            Focus::CurrentGoal | Focus::ActiveGoal | Focus::GoalClock(_) => {
                unreachable!("mock supplies goal answers directly")
            }
            Focus::DeathAnimation => {
                state.animation_finished = self.units[&UnitHandle::opt_u64(unit)].cx.is_animation_paused || {
                    self.log.push((Trace::FrameCount, 0));
                    int(Trace::FrameCount, 0) as u32 == 1
                };
            }
            Focus::Motion => {
                self.log.push((Trace::MaxVelocity, 0));
                state.max_velocity = float(Trace::MaxVelocity, 0);
            }
            Focus::Herd => {
                self.log.push((Trace::Herd, 0));
                state.herd = self.herd.map(|animal| {
                    HerdTrigger::new(animal, self.classes[&self.units[&UnitHandle::opt_u64(unit)].class_obj].attack > 0)
                });
            }
            Focus::Unit => self.log.push((Trace::Goal, 1)),
            Focus::Terrain => {
                self.log.push((Trace::MineDepleted, 0));
                state.mine_depleted = int(Trace::MineDepleted, 0) != 0;
                state.position = self
                    .points
                    .get(&(Trace::Position, UnitHandle::opt_u64(unit)))
                    .copied()
                    .unwrap_or(self.units[&UnitHandle::opt_u64(unit)].location);
                state.tile = (TerrainType::new(int(Trace::Tile, 0) as i32), float(Trace::Tile, 0));
            }
            Focus::Contact => {
                state.line_of_sight = float(Trace::LineOfSight, 0);
                state.initial_contact = point(Trace::InitialContact);
            }
            Focus::Attack => {
                state.crusader = int(Trace::Crusader, 0) != 0;
                if self.goal_info(unit, true).is_some_and(|goal| goal.kind == Some(EEUnitGoalKind::kGoalAttackUnit)) {
                    self.log.push((Trace::AttackGoal, 0));
                    state.attack = Some(self.attack.unwrap_or_default());
                }
            }
            Focus::Response(target) => {
                let target = target.unwrap_or(state.last_attacker);
                if target.is_some() {
                    self.log.push((Trace::ResponseRange, 0));
                    state.response_range = float(Trace::ResponseRange, 0);
                    state.distance_squared = float(Trace::DistanceTo, UnitHandle::opt_u64(target));
                }
            }
            Focus::Owner => {
                self.log.push((Trace::Owner, 0));
                state.owner = self.owner;
            }
            Focus::Map(MapCheck::BelowGround) => {
                self.log.push((Trace::GroundZ, 0));
                let pos = self
                    .points
                    .get(&(Trace::Position, UnitHandle::opt_u64(unit)))
                    .copied()
                    .unwrap_or(self.units[&UnitHandle::opt_u64(unit)].location);
                state.map_match = pos[2] < float(Trace::GroundZ, 0);
            }
            Focus::Map(test) => {
                self.log.push((Trace::OffMap, test as i64));
                state.map_match = int(Trace::OffMap, test as i64) != 0;
            }
            Focus::BuildQueue => {
                state.build_queued = self.answer(Trace::BuildQueue, UnitHandle::opt_u64(unit), 0, 0) != 0;
            }

            Focus::Orders => {
                state.location_queued = int(Trace::LocationQueued, 0) != 0;
                state.fighter_goal = int(Trace::QueuedGoal, 1) != 0;
                state.secondary_target = int(Trace::SecondaryTarget, 0) != 0;
            }
        }
        state
    }
    fn goal_elapsed(&mut self, unit: Option<UnitHandle>, goal: GoalId, ms: u32) -> bool {
        let key = (Trace::GoalElapsed, UnitHandle::opt_u64(unit), GoalId::tag(goal), i64::from(ms));
        self.log.push((key.0, key.3));
        self.answers.get(&key).copied().unwrap_or_default() != 0
    }
    fn path_ready(&mut self, unit: Option<UnitHandle>, require_done: bool) -> bool {
        if require_done && !self.units[&UnitHandle::opt_u64(unit)].cx.is_path_done {
            return false;
        }
        let key = (Trace::Waypoints, UnitHandle::opt_u64(unit), 0, 0);
        self.log.push((key.0, key.3));
        self.answers.get(&key).copied().unwrap_or_default() != 0
    }

    /// Citizens ask only for a match. The base path needs goal flags as well.
    fn active(&mut self, unit: Option<UnitHandle>, _event: EEUnitTriggerID, flags: bool) -> Option<ActiveGoal> {
        let goal = if flags {
            self.goal_info(unit, false)
        } else {
            GoalId::tagged(self.answer(Trace::Goal, UnitHandle::opt_u64(unit), 0, 0) as u64)
                .map(|active| Goal::from_record(active, None))
        };
        Some(ActiveGoal { goal: goal?, trigger: GoalTrigger::Mock })
    }
    fn combatant(&mut self, unit: Option<UnitHandle>) -> Combatant {
        let u = &self.units[&UnitHandle::opt_u64(unit)];
        Combatant {
            class: Some(u.class_obj),
            family: u.class.family,
            ammo: u.class.ammo_type as i32,
            building: u.land_building,
            armed: u.stats_attack != 0.,
            alive: u.unit.hit_points as i32 > 0,
        }
    }
    fn goal_target(&mut self, unit: Option<UnitHandle>, goal: GoalId) -> Option<UnitHandle> {
        let key = (Trace::GoalTarget, UnitHandle::opt_u64(unit), GoalId::tag(goal), 0);
        self.log.push((key.0, key.3));
        UnitHandle::from_u64(self.answers.get(&key).copied().unwrap_or_default() as u64)
    }
    fn can_damage(&mut self, target: &Combatant, ammo: i32) -> bool {
        let (class, family) = (target.class, target.family);
        let key = (Trace::CanBeAttacked, 0, UnitClassHandle::opt_u64(class), 0);
        self.log.push((key.0, key.3));
        if self.answers.get(&key).copied().unwrap_or_default() == 0 {
            return false;
        }
        let key = (Trace::DamageFactor, family.raw() as u64, ammo as u64, 0);
        self.log.push((key.0, key.3));
        self.floats.get(&key).copied().unwrap_or_default() != 0.0
    }
    fn move_freely(&mut self, unit: Option<UnitHandle>) -> bool {
        let key = (Trace::MoveFreely, UnitHandle::opt_u64(unit), 0, 0);
        self.log.push((key.0, key.3));
        self.answers.get(&key).copied().unwrap_or_default() != 0
    }
    fn permits(&mut self, unit: Option<UnitHandle>, rule: OrderRule) -> bool {
        self.log.push((Trace::Behavior, 0));
        rule.allows(self.behavior, || self.state(unit, Focus::Orders).location_queued)
    }
}
impl Asked {
    /// A base trigger left open, of a unit with no goal.
    pub(in crate::units) fn open(class: Option<UnitClassHandle>, event: EEUnitTriggerID) -> Self {
        let x = Condition { class, cls: ClassFacts::default(), unit: None, event };
        Self { x, check: Check::Base, pending: None }
    }
}

impl std::fmt::Debug for Asked {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "trigger {:?} of class {:?}", self.x.event, self.x.class)
    }
}

/// The same trigger of the same class.
impl PartialEq for Asked {
    fn eq(&self, other: &Self) -> bool {
        (self.x.class, self.x.event) == (other.x.class, other.x.event)
    }
}

impl Eq for Asked {}

/// A trigger's whole answer: what the records say, then what the host has to decide.
fn condition(
    m: &mut Mock,
    class: Option<UnitClassHandle>,
    unit: Option<UnitHandle>,
    event: EEUnitTriggerID,
    sim_world: &mut crate::World,
) -> Answer {
    let asked = m.assess(
        |r| {
            let x = Condition { class, cls: r.class_facts(class), unit, event };
            let check = specialized(r, &x, sim_world);
            Asked::read(r, x, check)
        },
        sim_world,
    );
    match asked {
        std::ops::ControlFlow::Break(answer) => Answer::Value(answer),
        std::ops::ControlFlow::Continue(asked) => asked.finish(m, sim_world),
    }
}

impl CondHost for Mock {
    type TriggerRecords<'w> = Mock;
    fn assess<R>(&mut self, decision: impl FnOnce(&mut Self::TriggerRecords<'_>) -> R, _sim_world: &crate::World) -> R {
        self.reads += 1;
        decision(self)
    }
    fn invoke_goal(
        &mut self,
        unit: Option<UnitHandle>,
        event: EEUnitTriggerID,
        active: ActiveGoal,
        _sim_world: &mut crate::World,
    ) -> bool {
        if let Some(power) = self.power_on_callback.take() {
            self.units.get_mut(&UnitHandle::opt_u64(unit)).unwrap().cx.power = power;
        }
        if let Some(timer) = self.reload_on_callback.take() {
            self.units.get_mut(&UnitHandle::opt_u64(unit)).unwrap().cx.reload_timer = timer;
        }
        self.answer(Trace::GoalCondition, UnitHandle::opt_u64(unit), GoalId::tag(active.goal.obj), event as i64) != 0
    }
    fn waypoint_step(&mut self, unit: Option<UnitHandle>, check: WaypointCheck, _sim_world: &mut crate::World) -> bool {
        let key = (Trace::WaypointStep, UnitHandle::opt_u64(unit), 0, check as i64);
        self.log.push((key.0, key.3));
        self.answers.get(&key).copied().unwrap_or_default() != 0
    }
    fn in_reach(
        &mut self,
        unit: Option<UnitHandle>,
        target: Option<UnitHandle>,
        _sim_world: &mut crate::World,
    ) -> bool {
        let key = (Trace::InReach, UnitHandle::opt_u64(unit), UnitHandle::opt_u64(target), 0);
        self.log.push((key.0, key.3));
        self.answers.get(&key).copied().unwrap_or_default() != 0
    }
    fn can_reach(
        &mut self,
        unit: Option<UnitHandle>,
        target: Option<UnitHandle>,
        _sim_world: &mut crate::World,
    ) -> bool {
        let key = (Trace::CanReach, UnitHandle::opt_u64(unit), UnitHandle::opt_u64(target), 0);
        self.log.push((key.0, key.3));
        self.answers.get(&key).copied().unwrap_or_default() != 0
    }
    fn condition_target(&mut self, unit: Option<UnitHandle>, _sim_world: &mut crate::World) -> Option<UnitHandle> {
        let key = (Trace::ConditionTarget, UnitHandle::opt_u64(unit), 0, 0);
        self.log.push((key.0, key.3));
        UnitHandle::from_u64(self.answers.get(&key).copied().unwrap_or_default() as u64)
    }
    fn distance_3d(&mut self, unit: Option<UnitHandle>, _point: [f32; 3], _sim_world: &crate::World) -> f32 {
        let key = (Trace::Distance3D, UnitHandle::opt_u64(unit), 0, 0);
        self.log.push((key.0, key.3));
        self.floats.get(&key).copied().unwrap_or_default()
    }
    fn conversion_cost(&mut self, unit: Option<UnitHandle>, _sim_world: &crate::World) -> i32 {
        let key = (Trace::ConversionCost, UnitHandle::opt_u64(unit), 0, 0);
        self.log.push((key.0, key.3));
        self.answers.get(&key).copied().unwrap_or_default() as i32
    }
    fn hit_distance(
        &mut self,
        unit: Option<UnitHandle>,
        target: Option<UnitHandle>,
        _sim_world: &mut crate::World,
    ) -> f32 {
        let key = (Trace::HitDistance, UnitHandle::opt_u64(unit), UnitHandle::opt_u64(target), 0);
        self.log.push((key.0, key.3));
        self.floats.get(&key).copied().unwrap_or_default()
    }
    fn enemy_in_range(&mut self, unit: Option<UnitHandle>, _sim_world: &crate::World) -> bool {
        let key = (Trace::EnemyInRange, UnitHandle::opt_u64(unit), 0, 0);
        self.log.push((key.0, key.3));
        self.answers.get(&key).copied().unwrap_or_default() != 0
    }
    fn can_convert(
        &mut self,
        unit: Option<UnitHandle>,
        target: Option<UnitHandle>,
        _sim_world: &mut crate::World,
    ) -> bool {
        let key = (Trace::CanConvert, UnitHandle::opt_u64(unit), UnitHandle::opt_u64(target), 0);
        self.log.push((key.0, key.3));
        self.answers.get(&key).copied().unwrap_or_default() != 0
    }
    fn sunk_top_z(&mut self, unit: Option<UnitHandle>, _sim_world: &crate::World) -> f32 {
        let key = (Trace::SunkTopZ, UnitHandle::opt_u64(unit), 0, 0);
        self.log.push((key.0, key.3));
        self.floats.get(&key).copied().unwrap_or_default()
    }
    fn drop_location(
        &mut self,
        unit: Option<UnitHandle>,
        _sim_world: &mut crate::World,
    ) -> (Option<UnitHandle>, [f32; 3]) {
        let key = (Trace::DropLocation, UnitHandle::opt_u64(unit), 0, 0);
        self.log.push((key.0, key.3));
        (
            UnitHandle::from_u64(self.answers.get(&key).copied().unwrap_or_default() as u64),
            self.points.get(&(key.0, key.1)).copied().unwrap_or_default(),
        )
    }
    fn obstacle(&mut self, unit: Option<UnitHandle>, _sim_world: &mut crate::World) -> bool {
        let key = (Trace::Obstacle, UnitHandle::opt_u64(unit), 0, 0);
        self.log.push((key.0, key.3));
        self.answers.get(&key).copied().unwrap_or_default() != 0
    }
    fn attack_nearby(
        &mut self,
        unit: Option<UnitHandle>,
        class: Option<UnitClassHandle>,
        request: NearbyRequest,
        _sim_world: &mut crate::World,
    ) -> bool {
        if request.check_targeting && !self.permits(unit, OrderRule::Target) {
            return false;
        }
        let goal = request.goal;
        let key =
            (Trace::AttackNearby, UnitHandle::opt_u64(unit), UnitClassHandle::opt_u64(class), GoalId::tag(goal) as i64);
        self.log.push((key.0, key.3));
        self.answers.get(&key).copied().unwrap_or_default() != 0
    }
    fn start_next_build(&mut self, unit: Option<UnitHandle>, _sim_world: &mut crate::World) -> bool {
        self.answer(Trace::BuildQueue, UnitHandle::opt_u64(unit), 0, 1) != 0
    }
    fn member(
        &mut self,
        unit: Option<UnitHandle>,
        class: Option<UnitClassHandle>,
        member: Member,
        _sim_world: &mut crate::World,
    ) -> bool {
        let key = (Trace::Member, UnitHandle::opt_u64(unit), UnitClassHandle::opt_u64(class), member as i64);
        self.log.push((key.0, key.3));
        self.answers.get(&key).copied().unwrap_or_default() != 0
    }
    fn launch(&mut self, unit: Option<UnitHandle>, clearance: bool, _sim_world: &mut crate::World) -> bool {
        let key = (Trace::Launch, UnitHandle::opt_u64(unit), 0, i64::from(clearance));
        self.log.push((key.0, key.3));
        self.answers.get(&key).copied().unwrap_or_default() != 0
    }
    fn bomb_on_target(
        &mut self,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        _sim_world: &mut crate::World,
    ) -> bool {
        assert_eq!((class, unit), (Some(CLASS), UnitHandle::from_u64(UNIT)));
        assert_eq!(self.landing, Some(Landing::CheckBomb));
        true
    }
    fn away_from_goal(
        &mut self,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        _sim_world: &crate::World,
    ) -> bool {
        assert_eq!((class, unit), (Some(CLASS), UnitHandle::from_u64(UNIT)));
        assert_eq!(self.landing, Some(Landing::CheckCarrier));
        false
    }
}

const CLASS: UnitClassHandle = UnitClassHandle::fixture(0x1000);
const UNIT: u64 = 0x100;
const ACTIVE_OBJ: u64 = 0x5000;
const ACTIVE_GOAL: GoalId = GoalId::fixture(ACTIVE_OBJ as u32);
const STATE_OBJ: u64 = 0x6000;
const STATE_GOAL: GoalId = GoalId::fixture(STATE_OBJ as u32);

fn with(category: EEUnitCategory) -> Mock {
    let mut m = Mock::default();
    m.class(CLASS.raw_u64(), category, ClassId::new(1));
    m.unit(UNIT, CLASS);
    m
}

fn answer(m: &mut Mock, event: EEUnitTriggerID, sim_world: &mut crate::World) -> i32 {
    match condition(m, Some(CLASS), UnitHandle::from_u64(UNIT), event, sim_world) {
        Answer::Value(v) => v,
        Answer::Combat(k) => panic!("a shot's answer {k:?}"),
    }
}

#[test]
fn idle_triggers_share_the_goal_read_and_recheck_only_after_callbacks() {
    let sim_world = &mut crate::World::new();
    let mut m = with(category(ClassKinds::LAND, ClassKinds::NONE));
    m.units.get_mut(&UNIT).unwrap().cx.reload_timer = 4;
    assert_eq!(base(&mut m, Some(CLASS), UnitHandle::from_u64(UNIT), EEUnitTriggerID::kTriggerReloaded, sim_world), 0);
    assert_eq!(m.reads, 1);

    m.reads = 0;
    m.set(Trace::Goal, UNIT, 0, 0, ACTIVE_OBJ as i64);
    m.reload_on_callback = Some(0);
    assert_eq!(base(&mut m, Some(CLASS), UnitHandle::from_u64(UNIT), EEUnitTriggerID::kTriggerReloaded, sim_world), 1);
    assert_eq!(m.reads, 2);

    m.reads = 0;
    assert_eq!(
        base(&mut m, Some(CLASS), UnitHandle::from_u64(UNIT), EEUnitTriggerID::kTriggerUnitHasGoal, sim_world),
        1
    );
    assert_eq!(m.reads, 2);
}

#[test]
fn active_goal_replay_checks_the_current_goal_only_after_a_match() {
    let sim_world = &mut crate::World::new();
    let mut m = with(category(ClassKinds::LAND_CITIZEN, ClassKinds::NONE));
    m.set(Trace::Goal, UNIT, 0, 0, ACTIVE_OBJ as i64);
    m.set(Trace::Goal, UNIT, 0, 1, STATE_OBJ as i64);
    assert_eq!(
        base(&mut m, Some(CLASS), UnitHandle::from_u64(UNIT), EEUnitTriggerID::kTriggerResourceInRange, sim_world),
        0
    );
    assert_eq!(m.log, [(Trace::Goal, 0), (Trace::GoalInfo, 0), (Trace::GoalCondition, 4009)]);
    m.log.clear();
    m.set(Trace::GoalCondition, UNIT, ACTIVE_OBJ, 4009, 1);
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerResourceInRange, sim_world), 2);
    assert_eq!(m.log, [(Trace::Goal, 0), (Trace::GoalCondition, 4009), (Trace::Goal, 1)]);
}

#[test]
fn the_active_goal_answers_first_and_two_when_it_is_not_the_current_goal() {
    let sim_world = &mut crate::World::new();
    let mut m = with(category(ClassKinds::LAND, ClassKinds::NONE));
    m.set(Trace::Goal, UNIT, 0, 0, ACTIVE_OBJ as i64);
    m.set(Trace::Goal, UNIT, 0, 1, STATE_OBJ as i64);
    m.set(Trace::GoalCondition, UNIT, ACTIVE_OBJ, EEUnitTriggerID::kTriggerAlwaysTrue as i64, 1);
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerAlwaysTrue, sim_world), 2);
    m.set(Trace::Goal, UNIT, 0, 1, ACTIVE_OBJ as i64);
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerAlwaysTrue, sim_world), 1);
    // the goal says no: the unit's own answer (a goal: no goal-less trigger)
    m.set(Trace::GoalCondition, UNIT, ACTIVE_OBJ, EEUnitTriggerID::kTriggerUnitHasGoal as i64, 0);
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerUnitHasGoal, sim_world), 1);
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerGoalIsNotCalamity, sim_world), 1);
}

#[test]
fn herd_triggers_require_membership_and_a_capable_parent() {
    let sim_world = &mut crate::World::new();
    let mut m = with(category(ClassKinds::LAND, ClassKinds::NONE));
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerHasGroupFlee, sim_world), 0);
    m.herd = Some(ee_data::tables::EeDataAnimalFields {
        has_group_flee: true,
        has_parental_vengeance: true,
        ..Default::default()
    });
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerHasGroupFlee, sim_world), 1);
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerHasGroupAttack, sim_world), 0);
    m.classes.get_mut(&CLASS).unwrap().attack = 0;
    m.herd.as_mut().unwrap().has_group_attack = true;
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerHasGroupAttack, sim_world), 1);
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerHasParentalVengance, sim_world), 0);
    m.classes.get_mut(&CLASS).unwrap().attack = 1;
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerHasParentalVengance, sim_world), 1);
}

#[test]
fn the_goal_triggers_read_its_kind_and_flags() {
    let sim_world = &mut crate::World::new();
    let mut m = with(category(ClassKinds::LAND, ClassKinds::NONE));
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerUnitHasGoal, sim_world), 0);
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerGoalIsNotAttack, sim_world), 1);
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerGoalIsNotPlayerInitiated, sim_world), 1);
    m.set(Trace::Goal, UNIT, 0, 0, ACTIVE_OBJ as i64);
    m.goals.insert(
        ACTIVE_GOAL,
        Goal { obj: ACTIVE_GOAL, kind: Some(EEUnitGoalKind::kGoalAttackGround), b1c: true, forced: false },
    );
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerGoalIsAttackLocation, sim_world), 1);
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerGoalIsNotAttack, sim_world), 0);
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerGoalIsPlayerInitiated, sim_world), 1);
    m.set(Trace::GoalElapsed, UNIT, ACTIVE_OBJ, 1500, 1);
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerOneAndAHalfSecondsElapsed, sim_world), 1);
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerTwoSecondsElapsed, sim_world), 0);
    // a forced move does not attack-move; a land unit can
    m.goals.insert(
        ACTIVE_GOAL,
        Goal { obj: ACTIVE_GOAL, kind: Some(EEUnitGoalKind::kGoalLocation), b1c: false, forced: false },
    );
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerAttackMoveEnabled, sim_world), 1);
    m.goals.insert(
        ACTIVE_GOAL,
        Goal { obj: ACTIVE_GOAL, kind: Some(EEUnitGoalKind::kGoalLocation), b1c: false, forced: true },
    );
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerAttackMoveEnabled, sim_world), 0);
}

#[test]
fn the_records_answer_in_place() {
    let sim_world = &mut crate::World::new();
    let mut m = with(category(ClassKinds::LAND, ClassKinds::NONE));
    {
        let u = m.units.get_mut(&UNIT).unwrap();
        u.cx.reload_timer = 0;
        u.cx.last_hit_points = 12;
        u.cx.growth = 0.5;
        u.cx.initial_contact_heading = NO_HEADING;
        u.class.uses_ammunition = true;
    }
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerReloaded, sim_world), 1);
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerTakingLightDamage, sim_world), 1);
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerIsBaby, sim_world), 1);
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerIsAdult, sim_world), 0);
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerHasValidInitialContactLocation, sim_world), 0);
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerAmmoExhausted, sim_world), 1);
    m.units.get_mut(&UNIT).unwrap().cx.ammunition = 3;
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerAmmoExhausted, sim_world), 0);
    // the heal delay is the class's the body ran on
    m.classes.get_mut(&CLASS).unwrap().heal_delay = 2.0;
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerHealSearchTimeElapsed, sim_world), 1);
    // an unknown trigger is false
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerInvalid, sim_world), 0);
}

#[test]
fn attacker_uses_the_live_family_ammunition_and_flare_flag() {
    let mut world = crate::World::new();
    let source = crate::ids::ClassId::new(1);
    let target = crate::ids::ClassId::new(2);
    let mut shooter = crate::world::UnitClass::new();
    shooter.fields.ammo_type = 4;
    world.unit_classes_mut().insert(source, shooter);
    let mut victim = crate::world::UnitClass::new();
    victim.fields.family = FamilyId::new(1);
    world.unit_classes_mut().insert(target, victim);
    let mut rows = [[0; crate::combat::DAMAGE_COLUMNS]; 2];
    rows[1][4] = 100;
    world.unit_classes_mut().damage = crate::combat::damage_table::DamageTables::build(&rows, 1., 1., 1.);
    let mut add = |id| {
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
        unit.unit.unit_class = Some(id);
        world.units_mut().insert(unit, true)
    };
    let (_, u) = add(source);
    let (key, enemy) = add(target);
    assert!(can_damage_attacker(&mut Records::new(&world), Some(u), Some(enemy)));
    world.unit_classes_mut().get_mut(target).unwrap().fields.is_flare = true;
    assert!(!can_damage_attacker(&mut Records::new(&world), Some(u), Some(enemy)));
    world.unit_classes_mut().get_mut(target).unwrap().fields.is_flare = false;
    world.unit_classes_mut().get_mut(source).unwrap().fields.ammo_type = 3;
    assert!(!can_damage_attacker(&mut Records::new(&world), Some(u), Some(enemy)));
    world.unit_classes_mut().get_mut(source).unwrap().fields.ammo_type = 4;
    world.units_mut().remove(key);
    assert!(!can_damage_attacker(&mut Records::new(&world), Some(u), Some(enemy)));
}

#[test]
fn retaliation_needs_a_hurtable_reachable_attacker_in_range() {
    let sim_world = &mut crate::World::new();
    let mut m = with(category(ClassKinds::LAND, ClassKinds::NONE));
    let enemy_class = m.class(0x2000, category(ClassKinds::LAND, ClassKinds::NONE), ClassId::new(2));
    let attacker = m.unit(0x200, enemy_class);
    m.units.get_mut(&attacker).unwrap().class.family = FamilyId::new(1);
    m.units.get_mut(&UNIT).unwrap().class.ammo_type = 4;
    m.set(Trace::LastAttacker, UNIT, 0, 0, attacker as i64);
    m.set(Trace::ConditionTarget, UNIT, 0, 0, attacker as i64);
    m.behavior.can_target_enemies = true;
    m.set(Trace::CanBeAttacked, 0, enemy_class.raw_u64(), 0, 1);
    m.setf(Trace::DamageFactor, 1, 4, 0, 0.5);
    m.setf(Trace::ResponseRange, UNIT, 0, 0, 100.0);
    m.setf(Trace::DistanceTo, UNIT, attacker, 0, 50.0);
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerShouldIRetaliate, sim_world), 0, "not reachable");
    m.set(Trace::CanReach, UNIT, attacker, 0, 1);
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerShouldIRetaliate, sim_world), 1);
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerCanDamageAttacker, sim_world), 1);
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerIsAttackerInRetaliationRange, sim_world), 1);
    // its ammunition does not hurt the attacker's family
    m.setf(Trace::DamageFactor, 1, 4, 0, 0.0);
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerShouldIRetaliate, sim_world), 0);
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerCanDamageAttacker, sim_world), 0);
    // a player-initiated goal keeps its course
    m.setf(Trace::DamageFactor, 1, 4, 0, 0.5);
    m.set(Trace::Goal, UNIT, 0, 0, ACTIVE_OBJ as i64);
    m.goals.insert(
        ACTIVE_GOAL,
        Goal { obj: ACTIVE_GOAL, kind: Some(EEUnitGoalKind::kGoalLocation), b1c: true, forced: false },
    );
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerShouldIRetaliate, sim_world), 0);
}

#[test]
fn idle_attacker_checks_use_the_initial_snapshot_until_a_callback() {
    let sim_world = &mut crate::World::new();
    let mut m = with(category(ClassKinds::LAND, ClassKinds::NONE));
    for event in [
        EEUnitTriggerID::kTriggerShouldIRetaliate,
        EEUnitTriggerID::kTriggerShouldIRun,
        EEUnitTriggerID::kTriggerAttackerIsReachable,
        EEUnitTriggerID::kTriggerAttackerInWeaponRange,
    ] {
        m.reads = 0;
        assert_eq!(answer(&mut m, event, sim_world), 0);
        assert_eq!(m.reads, 1);
    }
    m.set(Trace::LastAttacker, UNIT, 0, 0, 0x777);
    m.set(Trace::InReach, UNIT, 0x777, 0, 1);
    m.units.get_mut(&UNIT).unwrap().cx.is_built = true;
    m.reads = 0;
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerAttackerInWeaponRange, sim_world), 1);
    assert_eq!(m.reads, 2, "built status is sampled after reach");
}

#[test]
fn a_defenseless_building_target_leaves_the_unit_idle() {
    let sim_world = &mut crate::World::new();
    let mut m = with(category(ClassKinds::LAND, ClassKinds::NONE));
    assert_eq!(
        answer(&mut m, EEUnitTriggerID::kTriggerUnitIdleOrAttackingDefenselessBuilding, sim_world),
        1,
        "no goal"
    );
    let bclass = m.class(0x3000, category(ClassKinds::BUILDING, ClassKinds::NONE), ClassId::new(3));
    let target = m.unit(0x300, bclass);
    m.set(Trace::Goal, UNIT, 0, 0, ACTIVE_OBJ as i64);
    m.goals.insert(
        ACTIVE_GOAL,
        Goal { obj: ACTIVE_GOAL, kind: Some(EEUnitGoalKind::kGoalAttackUnit), b1c: false, forced: false },
    );
    m.set(Trace::GoalTarget, UNIT, ACTIVE_OBJ, 0, target as i64);
    // a unit target: only while another hits it out of reach
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerUnitIdleOrAttackingDefenselessBuilding, sim_world), 0);
    m.set(Trace::LastAttacker, UNIT, 0, 0, 0x777);
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerUnitIdleOrAttackingDefenselessBuilding, sim_world), 1);
    m.units.get_mut(&target).unwrap().land_building = true;
    assert_eq!(
        answer(&mut m, EEUnitTriggerID::kTriggerUnitIdleOrAttackingDefenselessBuilding, sim_world),
        1,
        "an unarmed building"
    );
    m.units.get_mut(&target).unwrap().stats_attack = 5.0;
    m.set(Trace::CanBeAttacked, 0, CLASS.raw_u64(), 0, 1);
    m.setf(Trace::DamageFactor, 0, 0, 0, 1.0);
    assert_eq!(
        answer(&mut m, EEUnitTriggerID::kTriggerUnitIdleOrAttackingDefenselessBuilding, sim_world),
        0,
        "an armed one"
    );
}

#[test]
fn a_guard_closes_on_the_unit_that_hit_it() {
    let sim_world = &mut crate::World::new();
    let mut m = with(category(ClassKinds::LAND, ClassKinds::NONE));
    let attacker = m.unit(0x200, CLASS);
    m.behavior.can_target_enemies = true;
    m.behavior.returns_to_initial_contact_location = true;
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerCanIMoveFreely, sim_world), 0);
    assert_eq!(m.reads, 1, "the idle guard reads orders and behavior together");
    m.reads = 0;
    m.set(Trace::Goal, UNIT, 0, 0, ACTIVE_OBJ as i64);
    m.goals.insert(
        ACTIVE_GOAL,
        Goal { obj: ACTIVE_GOAL, kind: Some(EEUnitGoalKind::kGoalAttackUnit), b1c: false, forced: false },
    );
    m.set(Trace::GoalTarget, UNIT, ACTIVE_OBJ, 0, attacker as i64);
    m.set(Trace::LastAttacker, UNIT, 0, 0, attacker as i64);
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerCanIMoveFreely, sim_world), 1);
    assert_eq!(m.reads, 2, "one active goal read and one live guard check after its callback");
    m.units.get_mut(&attacker).unwrap().unit.hit_points = 0;
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerCanIMoveFreely, sim_world), 0, "a dead attacker");
}

#[test]
fn the_shots_answer_through_combat_and_the_landing_kinds_fall_back() {
    let sim_world = &mut crate::World::new();
    for (kind, combat) in [
        (ClassKinds::TORPEDO, CombatKind::Torpedo),
        (ClassKinds::MISSILE, CombatKind::Missile),
        (ClassKinds::PROJECTILE, CombatKind::Projectile),
    ] {
        let not = ClassKinds::TORPEDO | ClassKinds::MISSILE;
        let mut m = with(category(kind, if kind == ClassKinds::PROJECTILE { not } else { ClassKinds::NONE }));
        assert_eq!(
            condition(&mut m, Some(CLASS), UnitHandle::from_u64(UNIT), EEUnitTriggerID::kTriggerAlwaysTrue, sim_world),
            Answer::Combat(combat)
        );
    }
    let mut m = with(category(ClassKinds::LANDABLE, ClassKinds::NONE));
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerAlwaysTrue, sim_world), 1, "the common answer");
    assert_eq!(m.reads, 1, "class and idle base answer share a read");
    m.reads = 0;
    m.landing = Some(Landing::Answer(false));
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerAlwaysTrue, sim_world), 0, "the landing answer");
    m.landing = Some(Landing::CheckBomb);
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerUnitInWeaponRange, sim_world), 1);
    m.landing = Some(Landing::CheckCarrier);
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerAlwaysTrue, sim_world), 0);
    assert_eq!(m.reads, 3, "landing decisions share the class lookup");
}

#[test]
fn sunk_box_uses_world_times_model_then_scale_then_position() {
    // Noncommuting transforms catch a reversed composition. Neither translation
    // should influence the final position, even when the model has a scale.
    let mut location = GeTransformation::IDENTITY;
    location.m[0] = [0.0, -1.0, 0.0, 11.0];
    location.m[1] = [1.0, 0.0, 0.0, 17.0];
    let mut internal = GeTransformation::IDENTITY;
    internal.m[0] = [2.0, 0.0, 0.0, 5.0];
    internal.m[2] = [0.0, 0.0, 3.0, 9.0];
    let first = sunk_transform([4.0, -7.0, -2.0], location, internal, 0.5);
    let second = sunk_transform([0.0; 3], GeTransformation::IDENTITY, GeTransformation::IDENTITY, 1.0);
    assert_eq!(second, GeTransformation::IDENTITY);
    assert_eq!(first.m[0], [0.0, -0.5, 0.0, 4.0]);
    assert_eq!(first.m[1], [1.0, 0.0, 0.0, -7.0]);
    assert_eq!(first.m[2], [0.0, 0.0, 1.5, -2.0]);
}

#[test]
fn dying_is_done_by_kind() {
    let sim_world = &mut crate::World::new();
    // a fortress below -2; a building below -2 or a space building at once
    let mut m = with(category(ClassKinds::FORTRESS, ClassKinds::NONE));
    m.units.get_mut(&UNIT).unwrap().location[2] = -1.0;
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerDyingAnimationFinished, sim_world), 0);
    m.units.get_mut(&UNIT).unwrap().location[2] = -2.5;
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerDyingAnimationFinished, sim_world), 1);
    let plain = ClassKinds::GATE | ClassKinds::MINING_BUILDING | ClassKinds::FORTRESS;
    let mut m = with(category(
        ClassKinds::BUILDING,
        plain | ClassKinds::NAVAL_BUILDING | ClassKinds::SPACE_BUILDING | ClassKinds::BUILDING_PRIEST,
    ));
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerDyingAnimationFinished, sim_world), 0);
    m.units.get_mut(&UNIT).unwrap().class.unit_type = known::unit::B_SPACE_DOCK;
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerDyingAnimationFinished, sim_world), 1);
    // a ship once sunk; a spaceship at once; a helicopter below its tile
    let mut m = with(category(ClassKinds::NAVAL, ClassKinds::NAVAL_TRANSPORT));
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerDyingAnimationFinished, sim_world), 0);
    m.setf(Trace::SunkTopZ, UNIT, 0, 0, 0.5);
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerDyingAnimationFinished, sim_world), 0);
    assert!(m.asked(Trace::SunkTopZ));
    m.setf(Trace::SunkTopZ, UNIT, 0, 0, -0.5);
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerDyingAnimationFinished, sim_world), 1);
    let mut m = with(category(ClassKinds::SPACESHIP, ClassKinds::PLANET_SPACESHIP));
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerDyingAnimationFinished, sim_world), 1);
    let mut m = with(category(ClassKinds::HELICOPTER, ClassKinds::HELICOPTER_PRIEST));
    m.setf(Trace::Tile, UNIT, 0, 0, 3.0);
    m.units.get_mut(&UNIT).unwrap().location[2] = 3.0;
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerDyingAnimationFinished, sim_world), 0);
    m.units.get_mut(&UNIT).unwrap().location[2] = 2.0;
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerDyingAnimationFinished, sim_world), 1);
    m.set(Trace::Waypoints, UNIT, 0, 0, 2);
    assert_eq!(
        answer(&mut m, EEUnitTriggerID::kTriggerMovePreparationComplete, sim_world),
        1,
        "waypoints, no path flag asked"
    );
}

#[test]
fn the_citizen_starts_its_next_build_and_its_goal_answers_its_triggers() {
    let sim_world = &mut crate::World::new();
    let mut m = with(category(ClassKinds::LAND_CITIZEN, ClassKinds::NONE));
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerBuildQueueEmpty, sim_world), 1);
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerBuildingInBuildQueue, sim_world), 0);
    assert!(!m.log.contains(&(Trace::BuildQueue, 1)), "an empty queue pops nothing");
    m.set(Trace::BuildQueue, UNIT, 0, 0, 2);
    m.set(Trace::BuildQueue, UNIT, 0, 1, 1);
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerBuildingInBuildQueue, sim_world), 1);
    // a gather trigger: the active goal's answer, 2 when it is not the current goal; none: false
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerResourceInRange, sim_world), 0);
    m.set(Trace::Goal, UNIT, 0, 0, ACTIVE_OBJ as i64);
    m.set(Trace::GoalCondition, UNIT, ACTIVE_OBJ, 4009, 1);
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerResourceInRange, sim_world), 2);
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerSmartTaskNotAssigned, sim_world), 0, "no current goal");
    m.goals.insert(
        ACTIVE_GOAL,
        Goal { obj: ACTIVE_GOAL, kind: Some(EEUnitGoalKind::kGoalBuildRepair), b1c: false, forced: false },
    );
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerGoalIsRepairSite, sim_world), 1);
}

#[test]
fn the_priests_conversion_triggers() {
    let sim_world = &mut crate::World::new();
    let mut m = with(category(ClassKinds::LAND_PRIEST, ClassKinds::NONE));
    let attacker = 0x200;
    m.units.get_mut(&UNIT).unwrap().cx.power = 50;
    m.set(Trace::ConversionCost, UNIT, 0, 0, 60);
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerHasEnoughManaForConversion, sim_world), 0, "no attacker");
    m.set(Trace::LastAttacker, UNIT, 0, 0, attacker);
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerHasEnoughManaForConversion, sim_world), 0);
    m.units.get_mut(&UNIT).unwrap().cx.power = 60;
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerHasEnoughManaForConversion, sim_world), 1);
    m.set(Trace::CanConvert, UNIT, attacker as u64, 0, 1);
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerAttackerIsLegalConversionTarget, sim_world), 1);
    // no current goal: not a conversion
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerGoalIsNotConversion, sim_world), 1);
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerGoalIsConversion, sim_world), 0);
    m.set(Trace::Goal, UNIT, 0, 1, STATE_OBJ as i64);
    m.goals.insert(
        STATE_GOAL,
        Goal { obj: STATE_GOAL, kind: Some(EEUnitGoalKind::kGoalAttackUnit), b1c: false, forced: false },
    );
    m.attack = Some(AttackGoal { valid: true, ..Default::default() });
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerGoalIsConversion, sim_world), 1);
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerGoalIsNotConversion, sim_world), 0);
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerConvertGoalStillValid, sim_world), 1);
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerEnemyUnitConverted, sim_world), 0);
    // a crusader's attack that is not a conversion
    m.set(Trace::Crusader, UNIT, 0, 0, 1);
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerGoalIsConversion, sim_world), 0);
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerGoalIsNotConversion, sim_world), 1);
}

#[test]
fn the_temple_asks_the_building_then_the_priest() {
    let sim_world = &mut crate::World::new();
    let mut m = with(category(ClassKinds::BUILDING_PRIEST, ClassKinds::NONE));
    m.set(Trace::LastAttacker, UNIT, 0, 0, 0x200);
    m.set(Trace::CanConvert, UNIT, 0x200, 0, 1);
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerAttackerIsLegalConversionTarget, sim_world), 1);
    // the building's answer came first: its common answer asked the (absent) active goal
    assert_eq!(m.log[0].0, Trace::Goal);
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerLaunchedAirplane, sim_world), 1);
}

#[test]
fn temple_conversion_sees_mana_changed_by_the_building_goal() {
    let sim_world = &mut crate::World::new();
    let mut m = with(category(ClassKinds::BUILDING_PRIEST, ClassKinds::NONE));
    m.set(Trace::Goal, UNIT, 0, 0, ACTIVE_OBJ as i64);
    m.set(Trace::LastAttacker, UNIT, 0, 0, 0x200);
    m.set(Trace::ConversionCost, UNIT, 0, 0, 60);
    m.power_on_callback = Some(60);
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerHasEnoughManaForConversion, sim_world), 1);
    m.power_on_callback = Some(59);
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerHasEnoughManaForConversion, sim_world), 0);
}

#[test]
fn the_gate_and_the_mine() {
    let sim_world = &mut crate::World::new();
    let mut m = with(category(ClassKinds::GATE, ClassKinds::NONE));
    m.units.get_mut(&UNIT).unwrap().cx.open_fraction = 1.0;
    m.units.get_mut(&UNIT).unwrap().cx.is_locked = true;
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerIsOpen, sim_world), 1);
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerIsClosed, sim_world), 0);
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerLocked, sim_world), 1);
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerNotLocked, sim_world), 0);
    assert_eq!(m.reads, 4, "each gate check reads its class and state together");
    m.set(Trace::GateNear, UNIT, CLASS.raw_u64(), 1, 1);
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerUnitInOpeningRange, sim_world), 1);
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerSpecialUnitNotInOpeningRange, sim_world), 1);
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerUnitNotInOpeningRange, sim_world), 0);
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerSpecialUnitInOpeningRange, sim_world), 0);
    assert_eq!(m.reads, 8, "each proximity check uses the same trigger assessment");
    assert!(!m.asked(Trace::Member));
    let mut m = with(category(ClassKinds::MINING_BUILDING, ClassKinds::NONE));
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerResourceDepleted, sim_world), 0);
    m.set(Trace::MineDepleted, UNIT, 0, 0, 1);
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerResourceDepleted, sim_world), 1);
    assert!(m.asked(Trace::MineDepleted));
}

#[test]
fn the_waypoint_and_location_statements_are_the_hosts() {
    let sim_world = &mut crate::World::new();
    let mut m = with(category(ClassKinds::LAND, ClassKinds::NONE));
    m.set(Trace::WaypointStep, UNIT, 0, 2, 1);
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerArrivedAtMoveWaypoint, sim_world), 1);
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerNoMoreWaypoints, sim_world), 0);
    m.set(Trace::OffMap, UNIT, 0, 1, 1);
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerLocationInSpace, sim_world), 1);
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerLocationOffMap, sim_world), 0);
    // the bottom of space: the position at or below -6
    m.points.insert((Trace::Position, UNIT), [1.0, 1.0, -6.0]);
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerReachedBottomOfSpace, sim_world), 1);
    m.set(Trace::Tile, UNIT, 0, 0, i64::from(TerrainType::SPACE.raw()));
    assert_eq!(answer(&mut m, EEUnitTriggerID::kTriggerUnitHitSpace, sim_world), 1);
}

#[test]
fn goal_snapshot_requires_a_live_location_for_the_forced_flag() {
    let mut world = crate::World::new();
    let id = world.goals_mut().alloc(EEUnitGoalKind::kGoalLocation, true, 0);
    let raw = id;
    let location = crate::units::location::EeUnitsLocationGoal { forced_move: true, ..Default::default() };
    world.goals_mut().set_kind_state(raw, crate::world::GoalKind::Location(location));
    let g = Goal::from_world(&world, raw);
    assert_eq!((g.obj, g.kind, g.b1c, g.forced), (raw, Some(EEUnitGoalKind::kGoalLocation), true, true));
    world.goals_mut().get_mut(id).unwrap().kind = EEUnitGoalKind::kGoalAttackUnit;
    assert!(!Goal::from_world(&world, raw).forced);
    world.goals_mut().remove(id);
    let g = Goal::from_world(&world, raw);
    assert_eq!((g.obj, g.kind, g.b1c, g.forced), (raw, None, false, false));
}

#[test]
fn post_evaluation_reads_follow_current_orders_but_time_the_original_generation() {
    use crate::units::goals::EeUnitsGoalQueue;
    let mut world = crate::World::new();
    let active = world.goals_mut().alloc(EEUnitGoalKind::kGoalLocation, false, 1);
    world.goals_mut().get_mut(active).unwrap().start_time = 17;
    let current = world.goals_mut().alloc(EEUnitGoalKind::kGoalLocation, false, 22);
    let waypoint = crate::units::location::EeUnitsLocationGoal { auto_waypoint: true, ..Default::default() };
    world.goals_mut().set_kind_state(current, crate::world::GoalKind::Location(waypoint));
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.complex.goal_state = Some(current);
    unit.complex.active_goal = Some(active);
    unit.push_owned_goal_queue(Box::new(EeUnitsGoalQueue {
        goals: vec![Some(current), Some(active)],
        ..Default::default()
    }));
    let (id, handle) = world.units_mut().insert(unit, false);
    let automatic = |world: &crate::World| crate::units::waypoints::auto_waypoint_queued(world, Some(handle));
    let elapsed = |world: &crate::World| {
        TriggerState::read(world, world.units().get_by_handle(handle), Focus::GoalClock(active)).elapsed
    };
    assert!(automatic(&world));
    assert_eq!(elapsed(&world), 0u32.wrapping_sub(17));
    assert_eq!(TriggerState::read(&world, None, Focus::GoalClock(active)).elapsed, 0u32.wrapping_sub(17));
    world.units_mut().get_mut(id).unwrap().owned_goal_queue_mut(0).unwrap().goals.pop();
    assert!(!automatic(&world));
    world.goals_mut().remove(active);
    let replacement = world.goals_mut().alloc(EEUnitGoalKind::kGoalLocation, false, 3);
    world.goals_mut().get_mut(replacement).unwrap().start_time = 35;
    assert_eq!(elapsed(&world), 0);
}

#[test]
fn order_snapshot_reads_both_queues_on_simple_units_and_drops_stale_links() {
    use crate::units::goals::EeUnitsGoalQueue;
    let mut world = crate::World::new();
    let goal = world.goals_mut().alloc(EEUnitGoalKind::kGoalLocation, false, 0);
    let mut unit = Box::new(crate::world::Unit::new(false));
    for goals in [vec![None, Some(goal)], vec![Some(goal)]] {
        unit.push_owned_goal_queue(Box::new(EeUnitsGoalQueue { goals, ..Default::default() }));
    }
    let (id, handle) = world.units_mut().insert(unit, false);
    let state = TriggerState::read(&world, world.units().get_by_handle(handle), Focus::Orders);
    assert!(state.location_queued && state.fighter_goal);
    world.goals_mut().remove(goal);
    let state = TriggerState::read(&world, world.units().get_by_handle(handle), Focus::Orders);
    assert!(!state.location_queued);
    // The fighter only checks for a non-null front entry.
    assert!(state.fighter_goal);
    world.units_mut().remove(id);
    assert!(!TriggerState::read(&world, world.units().get_by_handle(handle), Focus::Orders).fighter_goal);
}

#[test]
fn behavior_answers_are_independent() {
    let sim_world = &mut crate::World::new();
    let mut m = with(category(ClassKinds::LAND, ClassKinds::NONE));
    for mask in 0..16 {
        m.behavior.can_target_enemies = mask & 1 != 0;
        m.behavior.can_flee = mask & 2 != 0;
        m.behavior.can_pursue_past_initial_contact_los = mask & 4 != 0;
        m.behavior.returns_to_initial_contact_location = mask & 8 != 0;
        for (bit, event) in [
            (1, EEUnitTriggerID::kTriggerCanITargetEnemies),
            (2, EEUnitTriggerID::kTriggerCanFlee),
            (4, EEUnitTriggerID::kTriggerCanIPursuePastInitialContactLOS),
            (8, EEUnitTriggerID::kTriggerReturnsToInitialContactLocation),
        ] {
            assert_eq!(answer(&mut m, event, sim_world), i32::from(mask & bit != 0));
        }
    }
}
#[test]
fn the_attack_goal_flags() {
    let mut world = crate::World::new();
    let pid = crate::ids::PlayerId::new(1).unwrap();
    let other = crate::ids::PlayerId::new(2).unwrap();
    let mut player = Box::new(crate::world::Player::new());
    player.rts.player_id = crate::ids::PlayerId::new(1).unwrap();
    player.saved.enemies[2] = 1;
    world.set_player(pid, player);
    let mut enemy = Box::new(crate::world::Player::new());
    enemy.rts.player_id = crate::ids::PlayerId::new(2).unwrap();
    world.set_player(other, enemy);
    let mut t = Box::new(crate::world::Unit::new(true));
    t.rts.player = Some(other);
    t.rts.tile_node = Some(crate::ids::UnitId::from_parts(1, u32::MAX));
    t.complex.is_disabled = true;
    let (tid, target) = world.units_mut().insert(t, true);
    world.units_mut().get_mut(tid).unwrap().unit.complex_unit = Some(tid);
    let mut s = Box::new(crate::world::Unit::new(true));
    s.rts.player = Some(pid);
    s.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    let (uid, unit) = world.units_mut().insert(s, true);
    let info =
        |world: &crate::World| TriggerState::read(world, world.units().get_by_handle(unit), Focus::Attack).attack;
    assert_eq!(info(&world), None);
    let goal = world.goals_mut().alloc(EEUnitGoalKind::kGoalAttackUnit, true, 0);
    world.units_mut().get_mut(uid).unwrap().complex.goal_state = Some(goal);
    assert_eq!(info(&world), Some(AttackGoal::default()));
    world.goals_mut().get_mut(goal).unwrap().state =
        crate::world::GoalKind::AttackUnit(crate::combat::goal_attack::EeCombatAttackGoal {
            target: Some(target),
            convert: 1,
            ..Default::default()
        });
    assert_eq!(info(&world), Some(AttackGoal { valid: false, conversion: true, friendly: false }));
    world.units_mut().get_mut(tid).unwrap().complex.disabled_reason = Some(ee_data::known::calamity::MIND_CONTROL);
    world.player_mut(pid).unwrap().saved.enemies[2] = 0;
    assert_eq!(info(&world), Some(AttackGoal { valid: true, conversion: true, friendly: true }));
    world.goals_mut().remove(goal);
    assert_eq!(info(&world), None)
}

#[test]
fn evaluation_captures_the_active_goal_and_initial_attacker_before_callbacks() {
    let mut world = crate::World::new();
    let mut source = Box::new(crate::world::Unit::new(true));
    source.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    let (key, handle) = world.units_mut().insert(source, true);
    let (foe, attacker) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    world.units_mut().get_mut(key).unwrap().complex.last_attacker = Some(foe);
    world.units_mut().get_mut(key).unwrap().complex.power = -17;
    assert!(ActiveGoal::read(&world, world.units().get_by_handle(handle), EEUnitTriggerID::kTriggerInvalid).is_none());
    let idle = TriggerState::read(&world, world.units().get_by_handle(handle), Focus::Unit);
    assert_eq!(idle.last_attacker, Some(attacker));
    assert_eq!(idle.power, -17);
    let active = world.goals_mut().alloc(EEUnitGoalKind::kGoalAttackUnit, true, 0);
    world.units_mut().get_mut(key).unwrap().complex.active_goal = Some(active);
    let ready =
        ActiveGoal::read(&world, world.units().get_by_handle(handle), EEUnitTriggerID::kTriggerInvalid).unwrap();
    assert_eq!(ready.goal.kind, Some(EEUnitGoalKind::kGoalAttackUnit));
    assert!(TriggerState::read(&world, world.units().get_by_handle(handle), Focus::CurrentGoal).goal.is_none());
    let info = TriggerState::read(&world, world.units().get_by_handle(handle), Focus::ActiveGoal);
    assert_eq!(info.goal.unwrap().obj, active);
    world.units_mut().remove(foe);
    assert_eq!(TriggerState::read(&world, world.units().get_by_handle(handle), Focus::Unit).last_attacker, None);
}

#[test]
fn trigger_uses_the_borrowed_record_for_contact_terrain_and_distance() {
    let mut world = crate::World::new();
    let mut source = Box::new(crate::world::Unit::new(true));
    source.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    let owner = crate::ids::PlayerId::new(1).unwrap();
    let mut cp = Box::new(crate::world::Player::new_computer());
    cp.objects.computer_player = Some(crate::ids::PlayerHandle::fixture(1));
    cp.computer_mut().unwrap().fields.max_attack_response_range = 26.;
    world.set_player(owner, cp);
    source.rts.player = Some(owner);
    source.physical_model.location.m[0][3] = 3.;
    source.physical_model.location.m[1][3] = -4.;
    source.physical_model.location.m[2][3] = 0.25;
    source.complex.sight = 2.75;
    source.complex.initial_contact_location.x = 7.;
    let mut target = Box::new(crate::world::Unit::new(true));
    target.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    let (id, handle) = world.units_mut().insert(target, false);
    let state = TriggerState::read(&world, Some(&source), Focus::Contact);
    assert_eq!(state.initial_contact[0], 7.);
    assert_eq!(state.line_of_sight, 2.75);
    assert_eq!(TriggerState::read(&world, Some(&source), Focus::Terrain).position, [3., -4., 0.25]);
    source.complex.last_attacker = Some(id);
    let response = TriggerState::read(&world, Some(&source), Focus::Response(None));
    assert_eq!((response.distance_squared, response.response_range), (25., 26.));
    assert!(TriggerState::read(&world, Some(&source), Focus::Owner).owner.computer);
    assert_eq!(MapCheck::tile([2.6, 5.2, 0.]), [2, 5]);
    assert!(TriggerState::read(&world, Some(&source), Focus::Map(MapCheck::OffMap)).map_match);
    assert!(!TriggerState::read(&world, Some(&source), Focus::BuildQueue).build_queued);
    source.complex.citizen_build_queue.push(Some(id));
    assert!(TriggerState::read(&world, Some(&source), Focus::BuildQueue).build_queued);
    assert_eq!(TriggerState::read(&world, Some(&source), Focus::Response(Some(Some(handle)))).distance_squared, 25.);
    world.units_mut().remove(id);
    assert_eq!(TriggerState::read(&world, Some(&source), Focus::Response(Some(Some(handle)))).distance_squared, 0.);
}

#[test]
fn installed_scripts_observe_map_bounds_ground_and_space_before_a_live_header_takes_over() {
    use crate::world::{game_hooks::GameSession, view_tests::FakeWorld, Map, Unit, WorldView};
    let mut world = crate::World::new();
    let mut map = Box::new(Map::new(1.));
    map.rts.size = 12;
    map.terrain.create_flat_mesh(6, 6);
    map.reserve_tiles(1);
    map.reset_grid(144);
    let (slot, _) = map.take_next_tile(0.).unwrap();
    map.set_grid_slot(6, 6, Some(slot));
    map.tile_mut(6, 6).unwrap().set_terrain_type(TerrainType::SPACE);
    world.install_map(map);
    let mut unit = Box::new(Unit::new(true));
    unit.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    unit.physical_model.location.m[0][3] = 6.5;
    unit.physical_model.location.m[1][3] = 6.5;
    unit.physical_model.location.m[2][3] = -1.;
    let (id, _) = world.units_mut().insert(unit, false);
    let check = |w: &crate::World, kind| TriggerState::read(w, w.units().get(id), Focus::Map(kind)).map_match;
    assert!(check(&world, MapCheck::OffMap));
    assert!(!check(&world, MapCheck::Space));
    world.set_standalone_rate(2, 1.);
    assert!(!check(&world, MapCheck::OffMap));
    assert!(check(&world, MapCheck::Space));
    assert!(check(&world, MapCheck::BelowGround));
    world.units_mut().get_mut(id).unwrap().physical_model.location.m[2][3] = 0.;
    assert!(!check(&world, MapCheck::BelowGround));
    world.units_mut().get_mut(id).unwrap().physical_model.location.m[0][3] = -2.;
    assert!(check(&world, MapCheck::OffMap));
    assert!(!check(&world, MapCheck::Space));
    world.units_mut().get_mut(id).unwrap().physical_model.location.m[0][3] = 6.5;
    let header = FakeWorld::default();
    GameSession::publish(&mut world, WorldView::fixture(&header).fixture_records());
    assert!(check(&world, MapCheck::OffMap));
    assert!(!check(&world, MapCheck::Space));
}

#[test]
fn paused_death_animation_needs_no_graphic() {
    let world = crate::World::new();
    let mut unit = crate::world::Unit::new(true);
    assert!(!TriggerState::read(&world, Some(&unit), Focus::DeathAnimation).animation_finished);
    unit.complex.is_animation_paused = true;
    assert!(TriggerState::read(&world, Some(&unit), Focus::DeathAnimation).animation_finished);
}

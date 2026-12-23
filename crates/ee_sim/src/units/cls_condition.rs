//! The unit classes' trigger answers (R5b.4, the thirty-fourth round): `EEUnitClass::EvaluateCondition`'s dispatch by
//! the class's kind and every kind's body (the citizens', priests', buildings', gate's, mine's, ships', helicopters',
//! spaceships' and the fortress's), and the common answer every kind falls back on (`BaseEvaluateCondition`,
//! EEUnitAI.cpp 0x62e47a), over the unit records and [`CondHost`].
//!
//! Each answer is 0 (false), 1 (true) or 2 (true from an active goal that is not the unit's current goal). The
//! shots' kinds (torpedo, missile, projectile) answer through ee_combat's goals ([`Answer::Combat`]); the landing
//! kinds through cls_air.rs.
//!
//! The reads with no record (the goals, the behaviour, the herd, the attackers, the reach and damage tests, the
//! path manager's statements) are the host's operations, each the original's expression or statement; the unit's
//! and its class's plain members are read from their records in place at the moment the original read them, so a
//! statement that changes the unit (an obstacle's wait, a path refresh) is seen by the reads after it. Pinned by
//! USST kind 2 (every trigger's answer, golden from the C++ bodies).
//!
//! The original bodies: the common one 0x62e47a; the citizen's 0x60d10e, the priest's 0x60dd2d, the building's
//! 0x60fb85, the temple's 0x6100c1, the fortress's 0x610357, the gate's 0x611c35, the priest helicopter's 0x613344,
//! the helicopter transport's 0x6137f8, the mine's 0x61726d, the ship's 0x617eb2, the dock's 0x6183f8, the fishing
//! boat's 0x618664, the priest ship's 0x618942, the spaceship's 0x61a59e and 0x61ab3b, the submarine's 0x61b010.

// the original's statements as written (a flag set in a match arm, its float constants' bits)
// `c_long` is 32 bits on Windows and 64 on LP64 (the casts are needed there)
#![allow(clippy::float_cmp, clippy::unnecessary_cast)]

use crate::ids::{GoalId, UnitClassHandle, UnitHandle};
use crate::units::cls_air::Landing;
use crate::units::kinds::*;
use crate::units::unit_class_fields::EeUnitsUnitClassFields;
use ee_base::math::types::{Ge3DPoint, GeTransformation};

/// What `EvaluateCondition` answers for a class.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    /// the answer (0, 1 or 2)
    Value(i32),
    /// a shot's: ee_combat's goal condition answers (`CombatGoal::Torpedo`, the missile's member, the projectile's)
    Combat(CombatKind),
}

/// The shot kinds whose triggers ee_combat answers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CombatKind {
    Torpedo,
    Missile,
    Projectile,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WaypointCheck {
    Empty,
    Next,
    Arrived,
    Last,
    Advance,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Member {
    SelectRelease,
    EruptVolcano,
    HasSunk,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MapCheck {
    OffMap,
    Space,
    Stray,
    BelowGround,
}

impl MapCheck {
    fn tile([x, y, _]: [f32; 3]) -> [u32; 2] {
        use ee_base::math::um::floor_unsigned;
        [floor_unsigned(x), floor_unsigned(y)]
    }

    fn matches(self, world: &crate::World, source: Option<&crate::world::Unit>) -> bool {
        use super::rec::MapSource;
        use ee_base::math::types::Ge3DPoint;
        let position = |u: &crate::world::Unit| {
            let m = &u.physical_model.location.m;
            [m[0][3], m[1][3], m[2][3]]
        };
        match self {
            Self::OffMap => {
                let [x, y] = Self::tile(source.map(position).unwrap_or_default());
                MapSource::Order.select(world).is_none_or(|map| !map.terrain.is_valid_tile(x, y))
            }
            Self::Space => {
                super::cu_records::Query::InSpace.get(world, source.map_or(0, crate::world::Unit::as_handle)) != 0
            }
            Self::Stray => source.is_some_and(|u| {
                let point = Ge3DPoint::new(u.rts.mTileX as f32 + 0.5, u.rts.mTileY as f32 + 0.5, u.complex.mHeight);
                let distance = world
                    .data
                    .entry(ee_data::world_constants::EEWorldConstant::kWorldTileStrayDistance as u32)
                    .mFloatValue;
                u.physical_model.location.distance_to_point(point) > distance
            }),
            Self::BelowGround => {
                let [x, y, z] = source
                    .filter(|u| u.rts.mObjectKind.mValue == crate::units::kinds::EE_OBJECT_COMPLEX_UNIT)
                    .map(position)
                    .unwrap_or_default();
                let map = MapSource::Order.select(world).expect("terrain map");
                z < crate::terrain::ground::ground_point(&map.terrain, &Ge3DPoint::new(x, y, z)).z
            }
        }
    }
}

/// Trigger facts copied without retaining the unit's owned lists or class.
#[derive(Clone, Copy)]
pub struct CondUnit {
    unit_type: u32,
    built: bool,
    open: f32,
    locked: bool,
    empty_ammo: bool,
    reloaded: bool,
    heading: f32,
    damaged: bool,
    rotted: bool,
    exhausted: bool,
    growth: f32,
    can_heal: bool,
}
impl CondUnit {
    pub(super) fn read(
        cx: &crate::units::unit_fields::EeUnitsComplexUnitFields,
        unit: &crate::units::unit_fields::EeUnitsUnitFields,
        class: Option<&EeUnitsUnitClassFields>,
    ) -> Self {
        Self {
            unit_type: class.map_or(0, |c| c.mUnitType),
            built: cx.mIsBuilt,
            open: cx.mOpenFraction,
            locked: cx.mIsLocked,
            empty_ammo: cx.mAmmunition == 0 && class.is_some_and(|c| c.mUsesAmmunition),
            reloaded: cx.mReloadTimer == 0,
            heading: cx.mInitialContactHeading,
            damaged: cx.mLastHitPoints as i32 > unit.mHitPoints as i32,
            rotted: cx.mRottingAwayTime == 0,
            exhausted: unit.mResourceAmount == 0,
            growth: cx.mGrowth,
            can_heal: cx.mHealSearchTimer == 0.,
        }
    }
}

/// Active goals can answer a trigger directly. Otherwise the base trigger
/// uses the flags captured before the goal ran.
enum GoalAnswer {
    Matched(i32),
    /// No goal, or one that declined. The predicate is known if no callback ran since the read.
    Declined(Option<Goal>, Option<BasePredicate>),
}

/// What the active goal says to a trigger: an answer from the records alone, or the call that finds one.
pub(super) enum GoalTrigger {
    Answered(bool),
    Call(crate::units::goal_obj::GoalCall),
    #[cfg(test)]
    Mock,
}

/// The active goal as it was before its answer, which can replace it.
pub struct ActiveGoal {
    pub(super) goal: Goal,
    pub(super) trigger: GoalTrigger,
}

impl ActiveGoal {
    pub(super) fn read(world: &crate::World, source: Option<&crate::world::Unit>, event: u32) -> Option<Self> {
        let unit = source.filter(|u| u.rts.mObjectKind.mValue == EE_OBJECT_COMPLEX_UNIT)?;
        let id = unit.complex.mActiveGoal?;
        let link = crate::units::goal_obj::GoalLink::read(world, Some(id));
        Some(Self { goal: Goal::from_record(id, link.record), trigger: link.evaluate(unit, event) })
    }
}

/// The class fields the triggers use.
#[derive(Clone, Copy, Default)]
pub struct ClassFacts {
    kinds: u64,
    unit_type: u32,
    heal_delay: f32,
    min_range: f32,
}

impl From<&EeUnitsUnitClassFields> for ClassFacts {
    fn from(cls: &EeUnitsUnitClassFields) -> Self {
        Self { kinds: class_kinds(cls), unit_type: cls.mUnitType, heal_delay: cls.mHealDelay, min_range: cls.mMinRange }
    }
}

/// Which linked records the trigger needs in addition to the unit's own state.
/// Queue traversal and target lookups are deliberately opt-in.
#[derive(Clone, Copy)]
pub enum Focus {
    CurrentGoal,
    ActiveGoal,
    Herd,
    Unit,
    Terrain,
    Orders,
    GoalClock(GoalId),
    Motion,
    DeathAnimation,
    Attack,
    Contact,
    /// Without an explicit target, sample the current attacker in this read.
    Response(Option<Option<UnitHandle>>),
    Owner,
    Map(MapCheck),
    BuildQueue,
}

#[derive(Default)]
pub struct TriggerState {
    pub(super) goal: Option<Goal>,
    pub herd: Option<HerdTrigger>,
    pub state_goal: Option<GoalId>,
    pub power: i32,
    pub last_attacker: Option<UnitHandle>,
    pub cargo: usize,
    pub position: [f32; 3],
    pub line_of_sight: f32,
    pub initial_contact: [f32; 3],
    pub owner: Owner,
    pub response_range: f32,
    pub map_match: bool,
    pub build_queued: bool,
    pub distance_squared: f32,
    pub tile: (i32, f32),
    pub crusader: bool,
    pub attack: Option<AttackGoal>,
    pub mine_depleted: bool,
    pub location_queued: bool,
    pub elapsed: u32,
    pub max_velocity: f32,
    pub animation_finished: bool,
    pub fighter_goal: bool,
    pub secondary_target: bool,
}

pub struct HerdTrigger {
    group_attack: bool,
    group_flee: bool,
    vengeance: bool,
}

impl HerdTrigger {
    fn new(animal: ee_data::tables::EeDataAnimalFields, can_attack: bool) -> Self {
        Self {
            group_attack: animal.mHasGroupAttack,
            group_flee: animal.mHasGroupFlee,
            vengeance: animal.mHasParentalVengeance && can_attack,
        }
    }
}

/// A secondary target only counts for a live attack goal with a surviving target.
fn has_secondary_target(world: &crate::World, u: &crate::world::Unit) -> bool {
    let Some(goal) = u.complex.mGoalState.and_then(|id| world.goals().get(id)) else { return false };
    if goal.kind != crate::combat::goal_dispatch::GOAL_ATTACK_UNIT {
        return false;
    }
    let crate::world::GoalKind::AttackUnit(attack) = &goal.state else { return false };
    world.units().get_by_handle(attack.target).is_some_and(|u| u.unit.mHitPoints > 0)
}

/// Resolve both the goal and its target against the same unit generation.
fn attack_goal(world: &crate::World, unit: Option<UnitHandle>, id: GoalId) -> Option<AttackGoal> {
    use crate::units::{cu_records::Query, rec};
    let goal = world.goals().get(id)?;
    if goal.kind != crate::combat::goal_dispatch::GOAL_ATTACK_UNIT {
        return None;
    }
    let crate::world::GoalKind::AttackUnit(attack) = &goal.state else {
        return Some(AttackGoal::default());
    };
    let target = UnitHandle::opt_u64(attack.target);
    let on_map = rec::unit_in(world, target).is_some_and(|u| u.rts.mTileNode.is_some());
    Some(AttackGoal {
        valid: target != 0
            && (!on_map
                || Query::ComplexDisabled.get(world, target) == 0
                || Query::ComplexProtected.get(world, target) != 0),
        friendly: target != 0
            && (Query::SamePlayer(UnitHandle::from_u64(target)).get(world, unit) != 0
                || Query::Stance(UnitHandle::from_u64(target)).get(world, unit) == 0),
        conversion: attack.convert != 0,
    })
}

impl TriggerState {
    /// Capture related values before a trigger can call back into the game.
    pub(crate) fn read(world: &crate::World, source: Option<&crate::world::Unit>, focus: Focus) -> Self {
        // Evaluating an active goal may replace it or change its start time.
        // Read the original generation against the current simulation clock.
        if let Focus::GoalClock(goal) = focus {
            let start = crate::units::goal_obj::goal_start_time_in(world, goal);
            let now = world.game_time_ms();
            return TriggerState { elapsed: now.wrapping_sub(start), ..Default::default() };
        }
        match focus {
            Focus::Owner => {
                return Self { owner: super::uai_cond::OwnerState::read(world, source).flags, ..Default::default() }
            }
            Focus::Map(test) => return Self { map_match: test.matches(world, source), ..Default::default() },
            Focus::BuildQueue => {
                return Self {
                    build_queued: source.is_some_and(|u| !u.complex.mCitizenBuildQueue.is_empty()),
                    ..Default::default()
                }
            }
            _ => {}
        }
        let Some(u) = source else { return Self::default() };
        // A herd and the member's attack capability must describe the
        // same generation. Resolve the animal flags in that same read.
        if matches!(focus, Focus::Herd) {
            let herd = {
                let handle = crate::ids::HerdHandle::opt_raw(u.complex.mHerd) as u64;
                (handle != 0).then(|| {
                    let animal = world.areas().herd_fields(handle).map_or(0, |herd| herd.mAnimal);
                    let can_attack =
                        u.unit.mUnitClass.and_then(|id| world.class(id)).is_some_and(|class| class.fields.mAttack > 0);
                    HerdTrigger::new(world.data.animal_fields(animal).unwrap_or_default(), can_attack)
                })
            };
            return TriggerState { herd, ..Default::default() };
        }
        if matches!(focus, Focus::DeathAnimation) {
            let animation_finished = u.complex.mIsAnimationPaused || {
                let class = u.unit.mUnitClass.and_then(|id| world.class(id));
                let handle = super::uu_body::linked_graphic(world, u, class).raw() as u64;
                world.graphics().fields(handle).is_some_and(|g| g.mFrameCounts[u.complex.mAnimation as usize] == 1)
            };
            return Self { animation_finished, ..Default::default() };
        }
        if matches!(focus, Focus::Motion) {
            let max_velocity = crate::units::pm_flight::rates_in(world, u).linear.max;
            return TriggerState { max_velocity, ..Default::default() };
        }
        // Orders are also available for simple units.
        if matches!(focus, Focus::Orders) {
            return TriggerState {
                location_queued: location_queued(world, u),
                fighter_goal: u
                    .owned_goal_queue(1)
                    .and_then(|queue| queue.goals.first())
                    .is_some_and(|&id| id.is_some()),
                secondary_target: has_secondary_target(world, u),
                ..Default::default()
            };
        }
        if u.rts.mObjectKind.mValue != crate::units::kinds::EE_OBJECT_COMPLEX_UNIT {
            return TriggerState::default();
        }
        let cx = &u.complex;
        let mut state = TriggerState {
            state_goal: cx.mGoalState,
            power: cx.mPower,
            last_attacker: cx.mLastAttacker.and_then(|id| world.units().key_of(id)),
            cargo: cx.mCargo.len(),
            ..Default::default()
        };
        match focus {
            Focus::CurrentGoal | Focus::ActiveGoal => {
                let id = match focus {
                    Focus::CurrentGoal => cx.mGoalState,
                    _ => cx.mActiveGoal,
                };
                state.goal = id.map(|id| Goal::from_world(world, id));
            }
            Focus::Terrain => {
                let m = &u.physical_model.location.m;
                state.position = [m[0][3], m[1][3], m[2][3]];
                if let Some(tile) = u.rts.mTile.and_then(|pos| world.map()?.tile_at_pos(pos)) {
                    state.tile = (tile.terrain_type(), tile.height());
                }
                state.mine_depleted = cx
                    .mMine
                    .and_then(|id| world.units().get(id))
                    .is_none_or(|m| !m.rts.mIsValid || m.unit.mResourceAmount <= 0);
            }
            Focus::Contact => {
                let base =
                    u.unit.mStats.and_then(|id| world.upgrade(id.raw_u64())).map_or(0., |s| s.fields.mLineOfSight);
                state.line_of_sight = base + cx.mSight;
                let p = cx.mInitialContactLocation;
                state.initial_contact = [p.x, p.y, p.z];
            }
            Focus::Attack => {
                state.attack = cx.mGoalState.and_then(|id| attack_goal(world, u.key(), id));
                state.crusader = u
                    .unit
                    .mUnitClass
                    .and_then(|id| world.class(id))
                    .is_some_and(|class| matches!(class.fields.mUnitType, 0x2e6..=0x2e9));
            }
            Focus::Response(target) => {
                let target = target.unwrap_or(state.last_attacker);
                if target.is_none() {
                    return state;
                }
                let owner = super::uai_cond::OwnerState::read(world, Some(u));
                state.response_range = owner.response(|| world.data.cp_behavior(48).mFloatValue);
                if let Some(other) = world.units().get_by_handle(target) {
                    state.distance_squared = crate::units::unit_geom::distance_squared_y_first(
                        crate::units::unit_geom::physical_xy(Some(u)),
                        crate::units::unit_geom::physical_xy(Some(other)),
                    );
                }
            }
            Focus::Unit
            | Focus::Owner
            | Focus::Map(_)
            | Focus::BuildQueue
            | Focus::Motion
            | Focus::DeathAnimation
            | Focus::Orders
            | Focus::GoalClock(_)
            | Focus::Herd => {}
        }
        state
    }
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Owner {
    pub computer: bool,
    pub human: bool,
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct AttackGoal {
    pub valid: bool,
    pub conversion: bool,
    pub friendly: bool,
}

fn location_queued(world: &crate::World, u: &crate::world::Unit) -> bool {
    u.owned_goal_queue(0).is_some_and(|queue| {
        queue.goals.iter().any(|&id| id.is_some_and(|id| Goal::from_world(world, id).is_unforced_location()))
    })
}

/// A queued attack move substitutes for targeting/pursuit permission and
/// suppresses fleeing or returning to contact. Keep the queue scan lazy.
#[derive(Clone, Copy)]
pub enum OrderRule {
    Target,
    Flee,
    Pursue,
    Return,
    Guard,
}
impl OrderRule {
    fn allows(self, b: ee_data::tables::EeDataUnitBehaviorFields, queued: impl FnOnce() -> bool) -> bool {
        match self {
            Self::Target => b.mCanTargetEnemies || queued(),
            Self::Flee => b.mCanFlee && !queued(),
            Self::Pursue => b.mCanPursuePastInitialContactLOS || queued(),
            Self::Return => b.mReturnsToInitialContactLocation && !queued(),
            Self::Guard => b.mReturnsToInitialContactLocation && b.mCanTargetEnemies,
        }
    }
    pub(super) fn read(self, world: &crate::World, unit: Option<&crate::world::Unit>) -> bool {
        let behavior = crate::world::unit_fields::behavior_fields(world, unit.and_then(|u| u.complex.mBehavior))
            .unwrap_or_default();
        self.allows(behavior, || unit.is_some_and(|u| location_queued(world, u)))
    }
}

#[derive(Clone, Copy)]
pub struct NearbyRequest {
    pub goal: Option<GoalId>,
    pub check_targeting: bool,
}

/// Only the fields used by a damage or retaliation decision.
#[derive(Default)]
pub struct Combatant {
    class: Option<UnitClassHandle>,
    family: u32,
    ammo: i32,
    building: bool,
    armed: bool,
    alive: bool,
}

/// Records borrowed for the portion of a trigger that cannot invoke a
/// goal, range or path callback.
pub trait TriggerRecords {
    fn gate_near(&mut self, source: &Condition, passers: bool, sim_world: &crate::World) -> bool;
    fn landing(&mut self, x: &Condition, animal: bool, sim_world: &crate::World) -> Option<Landing>;
    fn class_facts(&mut self, class: Option<UnitClassHandle>) -> ClassFacts;
    fn altitude(&mut self, unit: Option<UnitHandle>) -> f32;
    fn unit_snap(&mut self, obj: Option<UnitHandle>) -> CondUnit;
    fn goal_info(&mut self, unit: Option<UnitHandle>, state: bool) -> Option<Goal>;
    fn active(&mut self, unit: Option<UnitHandle>, event: u32, flags: bool) -> Option<ActiveGoal>;
    fn goal_elapsed(&mut self, unit: Option<UnitHandle>, goal: GoalId, ms: u32) -> bool;
    fn path_ready(&mut self, unit: Option<UnitHandle>, require_done: bool) -> bool;
    fn state(&mut self, unit: Option<UnitHandle>, focus: Focus) -> TriggerState;
    fn move_freely(&mut self, unit: Option<UnitHandle>) -> bool;
    fn permits(&mut self, unit: Option<UnitHandle>, rule: OrderRule) -> bool;
    fn goal_target(&mut self, unit: Option<UnitHandle>, goal: GoalId) -> Option<UnitHandle>;
    fn combatant(&mut self, unit: Option<UnitHandle>) -> Combatant;
    fn can_damage(&mut self, target: &Combatant, ammo: i32) -> bool;
}

/// The world during one read phase, with the last unit looked up: nearly every query is about the same one.
pub struct Records<'w> {
    world: &'w crate::World,
    last: (Option<UnitHandle>, Option<&'w crate::world::Unit>),
}

impl<'w> Records<'w> {
    pub(super) fn new(world: &'w crate::World) -> Self {
        Self { world, last: (None, None) }
    }

    fn unit(&mut self, handle: Option<UnitHandle>) -> Option<&'w crate::world::Unit> {
        if self.last.0 != handle {
            self.last = (handle, super::rec::unit_in(self.world, handle));
        }
        self.last.1
    }
}

impl TriggerRecords for Records<'_> {
    fn gate_near(&mut self, source: &Condition, passers: bool, sim_world: &crate::World) -> bool {
        #[cfg(not(test))]
        {
            super::ucn_noted::gate_near_in(
                &mut super::uu_cases::View(self.world),
                source.class,
                UnitHandle::opt_u64(source.unit),
                passers,
                sim_world,
            )
        }
        #[cfg(test)]
        {
            let _ = (source, passers);
            unreachable!("gate trigger tests supply their own proximity query")
        }
    }
    fn landing(&mut self, x: &Condition, animal: bool, sim_world: &crate::World) -> Option<Landing> {
        let source = super::unit_queries::UnitQueries { unit: x.unit, class: x.class };
        super::cls_air::landing_condition(source.resolve(self.world), x.event, animal, sim_world)
    }
    fn class_facts(&mut self, class: Option<UnitClassHandle>) -> ClassFacts {
        let world = self.world;
        // It is nearly always the class of the unit already at hand.
        let own = self.last.1.and_then(|u| world.class(u.unit.mUnitClass?)).filter(|c| Some(c.as_handle()) == class);
        // A missing class has the fields' defaults, and category 0 has kinds.
        own.or_else(|| super::rec::ClassRef::Handle(class).resolve(world))
            .map_or_else(|| ClassFacts::from(&EeUnitsUnitClassFields::default()), |c| ClassFacts::from(&c.fields))
    }
    fn altitude(&mut self, unit: Option<UnitHandle>) -> f32 {
        crate::world::UnitView::from_world_handle(self.world, unit)
            .map_or(0., |source| source.transform_in(self.world)[2][3])
    }
    fn unit_snap(&mut self, obj: Option<UnitHandle>) -> CondUnit {
        if let Some(u) = self.unit(obj) {
            let class = u.unit.mUnitClass.and_then(|id| self.world.class(id));
            CondUnit::read(&u.complex, &u.unit, class.map(|c| &c.fields))
        } else {
            CondUnit::read(&Default::default(), &Default::default(), None)
        }
    }
    fn goal_info(&mut self, unit: Option<UnitHandle>, state: bool) -> Option<Goal> {
        self.state(unit, if state { Focus::CurrentGoal } else { Focus::ActiveGoal }).goal
    }
    fn active(&mut self, unit: Option<UnitHandle>, event: u32, _flags: bool) -> Option<ActiveGoal> {
        ActiveGoal::read(self.world, self.unit(unit), event)
    }
    fn goal_elapsed(&mut self, unit: Option<UnitHandle>, goal: GoalId, ms: u32) -> bool {
        self.state(unit, Focus::GoalClock(goal)).elapsed >= ms
    }
    fn path_ready(&mut self, unit: Option<UnitHandle>, require_done: bool) -> bool {
        self.unit(unit).is_some_and(|u| {
            (!require_done || u.complex.mIsPathDone) && u.waypoints.as_ref().is_some_and(|p| !p.is_empty())
        })
    }

    fn state(&mut self, unit: Option<UnitHandle>, focus: Focus) -> TriggerState {
        TriggerState::read(self.world, self.unit(unit), focus)
    }
    fn move_freely(&mut self, unit: Option<UnitHandle>) -> bool {
        self.unit(unit).is_some_and(|u| crate::combat::reads::moves_freely_in(self.world, u))
    }
    fn permits(&mut self, unit: Option<UnitHandle>, rule: OrderRule) -> bool {
        rule.read(self.world, self.unit(unit))
    }
    fn goal_target(&mut self, _unit: Option<UnitHandle>, goal: GoalId) -> Option<UnitHandle> {
        super::goal_obj::GoalRecord::in_world(self.world, goal).attack().target
    }
    fn combatant(&mut self, unit: Option<UnitHandle>) -> Combatant {
        let world = self.world;
        let Some(source) = crate::world::UnitView::from_world_handle(world, unit) else { return Combatant::default() };
        let class = source.class_in(world);
        let armed = source
            .complex_unit_in(world)
            .and_then(|u| world.upgrade(crate::ids::StatsHandle::opt_u64(u.unit_fields().mStats)))
            .is_some_and(|stats| stats.fields.mAttack != 0.);
        Combatant {
            class: class.as_ref().map(|c| c.handle()),
            family: class.as_ref().map_or(0, |c| c.unit_class().fields.mFamily),
            ammo: class.as_ref().map_or(0, |c| c.unit_class().fields.mAmmoType),
            building: class.as_ref().is_some_and(|c| super::uu::class_flags(c).0 != 0),
            armed,
            alive: source.unit_fields().mHitPoints as i32 > 0,
        }
    }
    fn can_damage(&mut self, target: &Combatant, ammo: i32) -> bool {
        super::rec::ClassRef::Handle(target.class).resolve(self.world).is_some_and(|c| {
            !c.fields.mIsFlare && self.world.unit_classes().damage_factor(target.family as i32, ammo) != 0.
        })
    }
}

/// The world the trigger answers ask.
pub trait CondHost {
    type TriggerRecords<'w>: TriggerRecords;
    fn assess<R>(&mut self, decision: impl FnOnce(&mut Self::TriggerRecords<'_>) -> R, sim_world: &crate::World) -> R;

    /// Evaluate outside the records borrow. A successful callback can replace
    /// the current goal. A failed one leaves the original flags in effect.
    fn invoke_goal(
        &mut self,
        unit: Option<UnitHandle>,
        event: u32,
        active: ActiveGoal,
        sim_world: &mut crate::World,
    ) -> bool;
    fn waypoint_step(&mut self, unit: Option<UnitHandle>, check: WaypointCheck, sim_world: &mut crate::World) -> bool;
    fn in_reach(&mut self, unit: Option<UnitHandle>, target: Option<UnitHandle>, sim_world: &mut crate::World) -> bool;
    fn can_reach(&mut self, unit: Option<UnitHandle>, target: Option<UnitHandle>, sim_world: &mut crate::World)
        -> bool;
    fn condition_target(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) -> Option<UnitHandle>;
    fn distance_3d(&mut self, unit: Option<UnitHandle>, point: [f32; 3], sim_world: &crate::World) -> f32;
    fn conversion_cost(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> i32;
    fn hit_distance(
        &mut self,
        unit: Option<UnitHandle>,
        target: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> f32;
    fn enemy_in_range(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> bool;
    fn can_convert(
        &mut self,
        unit: Option<UnitHandle>,
        target: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> bool;
    fn sunk_top_z(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> f32;
    fn drop_location(
        &mut self,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> (Option<UnitHandle>, [f32; 3]);
    fn obstacle(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) -> bool;
    fn attack_nearby(
        &mut self,
        unit: Option<UnitHandle>,
        class: Option<UnitClassHandle>,
        request: NearbyRequest,
        sim_world: &mut crate::World,
    ) -> bool;
    fn start_next_build(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) -> bool;
    fn member(
        &mut self,
        unit: Option<UnitHandle>,
        class: Option<UnitClassHandle>,
        member: Member,
        sim_world: &mut crate::World,
    ) -> bool;
    fn launch(&mut self, unit: Option<UnitHandle>, clearance: bool, sim_world: &mut crate::World) -> bool;
    fn bomb_on_target(
        &mut self,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> bool;
    fn away_from_goal(
        &mut self,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        sim_world: &crate::World,
    ) -> bool;
}

// the triggers
const TRIGGER_CAN_I_TARGET_ENEMIES: u32 = 2047;
const TRIGGER_AM_I_UNDER_ATTACK: u32 = 2037;
const TRIGGER_ATTACK_MOVE_ENABLED: u32 = 2029;
const TRIGGER_AMMO_EXHAUSTED: u32 = 2058;
const TRIGGER_RELOADED: u32 = 2044;
const TRIGGER_ATTACKER_IS_NOT_BUILDING: u32 = 2043;
const TRIGGER_ATTACKER_IS_REACHABLE: u32 = 2040;
const TRIGGER_CAN_DAMAGE_ATTACKER: u32 = 2041;
const TRIGGER_CAN_FLEE: u32 = 2045;
const TRIGGER_CAN_I_MOVE_FREELY: u32 = 2050;
const TRIGGER_CAN_I_PURSUE_PAST_INITIAL_CONTACT_LOS: u32 = 2051;
const TRIGGER_ENEMY_INSIDE_INITIAL_CONTACT_LOS: u32 = 2048;
const TRIGGER_ENEMY_WITHIN_MINIMUM_RANGE: u32 = 2035;
const TRIGGER_HAS_VALID_INITIAL_CONTACT_LOCATION: u32 = 2052;
const TRIGGER_IS_ATTACKER_IN_RETALIATION_RANGE: u32 = 2039;
const TRIGGER_RETURNS_TO_INITIAL_CONTACT_LOCATION: u32 = 2049;
const TRIGGER_UNIT_IDLE_OR_ATTACKING_DEFENSELESS_BUILDING: u32 = 2057;
const TRIGGER_ATTACKER_IN_WEAPON_RANGE: u32 = 2060;
const TRIGGER_GOAL_IS_LOCATION: u32 = 5009;
const TRIGGER_SAFE_LOCATION_FOUND: u32 = 11001;
const TRIGGER_TAKING_LIGHT_DAMAGE: u32 = 5000;
const TRIGGER_GOAL_IS_UNIT: u32 = 5010;
const TRIGGER_ENEMY_UNIT_IN_LOS: u32 = 5015;
const TRIGGER_OWNER_IS_COMPUTER: u32 = 5014;
const TRIGGER_OWNER_IS_HUMAN: u32 = 5013;
const TRIGGER_GOAL_IS_PLAYER_INITIATED: u32 = 5016;
const TRIGGER_ONE_SECOND_ELAPSED: u32 = 5024;
const TRIGGER_GOAL_IS_ATTACK_LOCATION: u32 = 5023;
const TRIGGER_UNIT_HAS_GOAL: u32 = 5022;
const TRIGGER_GOAL_IS_CALAMITY: u32 = 5020;
const TRIGGER_GOAL_IS_EXPLORE: u32 = 5017;
const TRIGGER_TWO_SECONDS_ELAPSED: u32 = 5025;
const TRIGGER_LOCATION_OFF_MAP: u32 = 5027;
const TRIGGER_LOCATION_IN_SPACE: u32 = 5031;
const TRIGGER_GOAL_IS_NOT_CALAMITY: u32 = 5030;
const TRIGGER_LOCATION_WAY_OFF_MAP: u32 = 5028;
const TRIGGER_ONE_AND_A_HALF_SECONDS_ELAPSED: u32 = 5029;
const TRIGGER_THREE_SECONDS_ELAPSED: u32 = 5026;
const TRIGGER_CARGO_IS_EMPTY: u32 = 5032;
const TRIGGER_UNIT_HIT_SPACE: u32 = 5033;
const TRIGGER_REACHED_BOTTOM_OF_SPACE: u32 = 5034;
const TRIGGER_DYING_ANIMATION_FINISHED: u32 = 6000;
const TRIGGER_CAN_I_MOVE: u32 = 8012;
const TRIGGER_MOVE_PREPARATION_COMPLETE: u32 = 8000;
const TRIGGER_UNIT_ROTTED_AWAY: u32 = 6002;
const TRIGGER_RESOURCE_DEPLETED: u32 = 4008;
const TRIGGER_RESOURCES_ROTTED_AWAY: u32 = 6001;
const TRIGGER_OBSTACLE_DETECTED: u32 = 9000;
const TRIGGER_SHOULD_MOVE_TO_NEXT_AUTO_WAYPOINT: u32 = 9016;
const TRIGGER_GOAL_IS_PATROL: u32 = 9013;
const TRIGGER_NO_MORE_WAYPOINTS: u32 = 9006;
const TRIGGER_NEXT_WAYPOINT_RETRIEVED: u32 = 9005;
const TRIGGER_NEXT_PATROL_POINT_RETRIEVED: u32 = 8010;
const TRIGGER_ARRIVED_AT_MOVE_WAYPOINT: u32 = 9004;
const TRIGGER_ONE_WAYPOINT_REMAINING: u32 = 9017;
const TRIGGER_IS_ADULT: u32 = 19005;
const TRIGGER_IS_BABY: u32 = 19004;
const TRIGGER_HEAL_SEARCH_TIME_ELAPSED: u32 = 18000;
const TRIGGER_GOAL_IS_NOT_ATTACK: u32 = 12014;
const TRIGGER_HAS_GROUP_ATTACK: u32 = 19006;
const TRIGGER_CAN_I_SEE_ENEMY: u32 = 20002;
const TRIGGER_ENEMY_UNIT_SPOTTED: u32 = 5004;
const TRIGGER_SHOULD_I_RETALIATE: u32 = 20001;
const TRIGGER_SHOULD_I_RUN: u32 = 20000;
const TRIGGER_GOAL_IS_NOT_PLAYER_INITIATED: u32 = 5021;
const TRIGGER_HAS_PARENTAL_VENGANCE: u32 = 19008;
const TRIGGER_HAS_GROUP_FLEE: u32 = 19007;
const TRIGGER_ALWAYS_TRUE: u32 = 5018;
// the citizens'
const TRIGGER_BUILDING_IN_BUILD_QUEUE: u32 = 4024;
const TRIGGER_BUILD_QUEUE_EMPTY: u32 = 4032;
const TRIGGER_SMART_TASK_NOT_ASSIGNED: u32 = 4033;
const TRIGGER_GOAL_IS_REPAIR_SITE: u32 = 5011;
/// Whether a citizen's trigger is one its active goal answers.
fn asks_citizen_goal(event: u32) -> bool {
    matches!(
        event,
        2001 // BuildingDestroyed
        | 4001 // BuildingRepaired
        | 4003 // ResourceCapacityFilled
        | 4005 // ResourceCapacityEmpty
        | 4006 // NewResourceFound
        | 4008 // ResourceDepleted
        | 4009 // ResourceInRange
        | 4010 // StorageInRange
        | 4011 // StorageFound
        | 4014 // RepairSiteInRange
        | 4020 // StorageDestroyed
        | 4021 // BuildSiteClear
        | 4022 // BuildSiteVisible
        | 4023 // BuildSiteValid
        | 4026 // ResourceAccessible
        | 4027 // WaitingAreaInRange
        | 4028 // ResourceTargetIsTree
        | 4029 // OpenPositionAvailable
        | 4031 // GoalIsBuild
        | 5007 // GoalIsResource
        | 5008 // GoalIsStorage
        | 5019 // GoalIsWaitingArea
    )
}
// the priests'
const TRIGGER_ATTACKER_IS_LEGAL_CONVERSION_TARGET: u32 = 15009;
const TRIGGER_HAS_ENOUGH_MANA_FOR_CONVERSION: u32 = 15008;
const TRIGGER_CONVERT_GOAL_STILL_VALID: u32 = 15006;
const TRIGGER_GOAL_IS_NOT_CONVERSION: u32 = 15005;
const TRIGGER_GOAL_IS_CONVERSION: u32 = 15004;
const TRIGGER_ENEMY_UNIT_CONVERTED: u32 = 15001;
// the buildings'
const TRIGGER_AIRPLANE_AVAILABLE_TO_LAUNCH: u32 = 13000;
const TRIGGER_CHOOSE_RANDOM_VOLCANO_TARGET: u32 = 2030;
const TRIGGER_SECONDARY_TARGET_FOUND: u32 = 1004;
const TRIGGER_CALAMITY_TARGET_STILL_VALID: u32 = 15007;
const TRIGGER_NO_LAUNCH_REQUESTS: u32 = 13003;
const TRIGGER_TAKEOFF_CLEARANCE_GRANTED: u32 = 13001;
const TRIGGER_LAUNCHED_AIRPLANE: u32 = 13002;
const TRIGGER_FIGHTER_HAS_GOAL: u32 = 16000;
// the gate's
const TRIGGER_IS_OPEN: u32 = 17000;
const TRIGGER_IS_CLOSED: u32 = 17001;
const TRIGGER_LOCKED: u32 = 17004;
const TRIGGER_NOT_LOCKED: u32 = 17005;
const TRIGGER_SPECIAL_UNIT_IN_OPENING_RANGE: u32 = 17006;
const TRIGGER_SPECIAL_UNIT_NOT_IN_OPENING_RANGE: u32 = 17007;
const TRIGGER_UNIT_IN_OPENING_RANGE: u32 = 17002;
const TRIGGER_UNIT_NOT_IN_OPENING_RANGE: u32 = 17003;

const GOAL_LOCATION: u32 = 1;
const GOAL_ATTACK_UNIT: u32 = 2;
const GOAL_ATTACK_GROUND: u32 = 3;
const GOAL_BUILD_REPAIR: u32 = 4;
const GOAL_PATROL: u32 = 9;
const GOAL_EXPLORE: u32 = 10;
const GOAL_CAST_CALAMITY: u32 = 11;
const FAMILY_BUILDING: u32 = 3;
const TERRAIN_SPACE: i32 = 12;
const UNIT_TYPE_CAPITOL: u32 = ee_data::known::unit::B_CAPITOL as u32;
const UNIT_TYPE_SPACE_TURRET: u32 = ee_data::known::unit::B_SPACE_TURRET as u32;
const UNIT_TYPE_ORBITAL_SPACE_STATION: u32 = ee_data::known::unit::W_ORBITAL_SPACE_STATION as u32;
const UNIT_TYPE_SPACE_DOCK: u32 = ee_data::known::unit::B_SPACE_DOCK as u32;
/// the "no heading" marker of `mInitialContactHeading` (EEUnitAI.cpp `kUnitAINoHeading`)
const NO_HEADING: f32 = -10000.0;
/// `kUnitAIDiveDepth`: the bottom of space
const DIVE_DEPTH: f32 = -6.0;
/// `kBuildingSunk`: below it a building is gone; the fortress's the same
const BUILDING_SUNK: f32 = -2.0;
/// `kGateOpen`, `kGateClosed`: the gate's open fraction
const GATE_OPEN: f32 = 1.0;
const GATE_CLOSED: f32 = 0.0;

/// A goal's kind and flags.
#[derive(Clone, Copy, Debug)]
pub struct Goal {
    pub(super) obj: GoalId,
    kind: u32,
    b1c: bool,
    forced: bool,
}

impl Goal {
    pub(crate) fn is_unforced_location(self) -> bool {
        self.kind == GOAL_LOCATION && !self.forced
    }

    pub(crate) fn from_world(world: &crate::World, obj: GoalId) -> Self {
        Self::from_record(obj, world.goals().get(obj))
    }

    pub(super) fn from_record(obj: GoalId, record: Option<&crate::world::Goal>) -> Self {
        let Some(goal) = record else {
            return Self { obj, kind: 0, b1c: false, forced: false };
        };
        let kind = u32::from(goal.kind);
        let forced =
            kind == GOAL_LOCATION && matches!(&goal.state, crate::world::GoalKind::Location(l) if l.forced_move);
        Self { obj, kind, b1c: goal.b1c, forced }
    }
}

/// The unit, its class (the `this` the body ran on) and the event.
pub struct Condition {
    pub class: Option<UnitClassHandle>,
    pub cls: ClassFacts,
    pub unit: Option<UnitHandle>,
    pub event: u32,
}

/// The class's kinds (its category's entry).
pub fn class_kinds(cls: &EeUnitsUnitClassFields) -> u64 {
    EE_UNIT_CLASS_KINDS[(cls.mCategory & 0xff) as usize]
}

/// `EEUnitClass::CanAttackMove()` by the kinds.
pub fn can_attack_move(kinds: u64) -> bool {
    if kinds & EE_CLASS_KIND_AIR_ANIMAL != 0 {
        return false;
    }
    kinds
        & (EE_CLASS_KIND_HELICOPTER_TRANSPORT
            | EE_CLASS_KIND_BASIC_PRIEST
            | EE_CLASS_KIND_HELICOPTER
            | EE_CLASS_KIND_LAND
            | EE_CLASS_KIND_LANDABLE
            | EE_CLASS_KIND_NAVAL
            | EE_CLASS_KIND_SPACESHIP
            | EE_CLASS_KIND_SUBMERGED_NAVAL)
        != 0
}

/// One unit's triggers, answered from the records of a single read of the world.
pub(super) struct TriggerReader<'w> {
    records: Records<'w>,
    unit: Option<UnitHandle>,
    class: Option<UnitClassHandle>,
    cls: ClassFacts,
}

impl<'w> TriggerReader<'w> {
    pub(super) fn new(world: &'w crate::World, unit: Option<UnitHandle>, class: Option<UnitClassHandle>) -> Self {
        let mut records = Records::new(world);
        records.unit(unit);
        let cls = records.class_facts(class);
        Self { records, unit, class, cls }
    }

    /// The trigger's answer, or what the records said to it when the world's operations have to decide.
    pub(super) fn ask(&mut self, event: u32) -> std::ops::ControlFlow<i32, Asked> {
        let x = Condition { class: self.class, cls: self.cls, unit: self.unit, event };
        let world = self.records.world;
        let check = specialized(&mut self.records, &x, world);
        Asked::read(&mut self.records, x, check)
    }
}

/// A trigger that the records alone do not answer. Finish it before anything else changes the world.
pub(super) struct Asked {
    x: Condition,
    check: Check,
    pending: Option<PendingGoal>,
}

impl Asked {
    fn read(r: &mut impl TriggerRecords, x: Condition, check: Check) -> std::ops::ControlFlow<i32, Self> {
        use std::ops::ControlFlow::{Break, Continue};
        // Only classes that delegate to a goal may touch it. A citizen's
        // work trigger asks for a match without reading the common flags.
        let pending = match check {
            Check::Base | Check::TempleConversion => Some(prepare_goal(r, &x, true)),
            Check::CitizenGoal => Some(prepare_goal(r, &x, false)),
            _ => None,
        };
        match known(&check, &pending) {
            Some(answer) => Break(answer),
            None => Continue(Self { x, check, pending }),
        }
    }

    pub(super) fn condition(&self) -> &Condition {
        &self.x
    }

    pub(super) fn finish<H: CondHost + ?Sized>(self, h: &mut H, sim_world: &mut crate::World) -> Answer {
        self.check.finish(h, &self.x, self.pending, sim_world)
    }
}

/// Run the base condition even when a specialized class overrides this trigger.
pub fn base<H: CondHost + ?Sized>(
    h: &mut H,
    class: Option<UnitClassHandle>,
    unit: Option<UnitHandle>,
    event: u32,
    sim_world: &mut crate::World,
) -> i32 {
    use std::ops::ControlFlow::{Break, Continue};
    let asked = h.assess(
        |r| {
            let x = Condition { class, cls: r.class_facts(class), unit, event };
            Asked::read(r, x, Check::Base)
        },
        sim_world,
    );
    let asked = match asked {
        Break(answer) => return answer,
        Continue(asked) => asked,
    };
    let Answer::Value(answer) = asked.finish(h, sim_world) else { unreachable!("base never dispatches combat") };
    answer
}

/// The answer that needs nothing more from the world.
fn known(check: &Check, pending: &Option<PendingGoal>) -> Option<i32> {
    use std::ops::ControlFlow::Break;
    match (check, pending) {
        (Check::Known(flag), _) => Some(i32::from(*flag)),
        (Check::Base | Check::CitizenGoal, Some(Break(GoalAnswer::Matched(answer)))) => Some(*answer),
        (Check::CitizenGoal, Some(Break(GoalAnswer::Declined(..)))) => Some(0),
        (Check::Base, Some(Break(GoalAnswer::Declined(_, Some(BasePredicate::Known(flag)))))) => Some(i32::from(*flag)),
        _ => None,
    }
}

type PendingGoal = std::ops::ControlFlow<GoalAnswer, ActiveGoal>;

fn prepare_goal(r: &mut impl TriggerRecords, x: &Condition, base: bool) -> PendingGoal {
    use std::ops::ControlFlow::{Break, Continue};
    let goal = match r.active(x.unit, x.event, base) {
        None => None,
        Some(ActiveGoal { goal, trigger: GoalTrigger::Answered(true) }) => {
            return Break(GoalAnswer::matched(goal, r.state(x.unit, Focus::Unit).state_goal));
        }
        Some(ActiveGoal { goal, trigger: GoalTrigger::Answered(false) }) => Some(goal),
        Some(active) => return Continue(active),
    };
    let predicate = if base { read_base(r, x, goal) } else { BasePredicate::Known(false) };
    Break(GoalAnswer::Declined(goal, Some(predicate)))
}

impl GoalAnswer {
    /// 2 is true from a goal that is not the unit's current one.
    fn matched(goal: Goal, current: Option<GoalId>) -> Self {
        Self::Matched(if Some(goal.obj) != current { 2 } else { 1 })
    }
}

fn finish_goal<H: CondHost + ?Sized>(
    h: &mut H,
    x: &Condition,
    pending: PendingGoal,
    sim_world: &mut crate::World,
) -> GoalAnswer {
    use std::ops::ControlFlow::{Break, Continue};
    match pending {
        Break(answer) => answer,
        Continue(active) => {
            let goal = active.goal;
            if h.invoke_goal(x.unit, x.event, active, sim_world) {
                // Only sample the current goal after the callback returned.
                GoalAnswer::matched(goal, h.assess(|r| r.state(x.unit, Focus::Unit).state_goal, sim_world))
            } else {
                GoalAnswer::Declined(Some(goal), None)
            }
        }
    }
}

/// Pure predicates finish alongside the class lookup. Only owned arguments
/// leave the records borrow for operations that may call back into the world.
enum Check {
    Known(bool),
    Combat(CombatKind),
    Base,
    BombOnTarget,
    AwayFromGoal,
    Sunk,
    StartBuild,
    CitizenGoal,
    Convert(Option<UnitHandle>),
    Mana(i32),
    TempleConversion,
    Member(Member),
    Launch { clearance: bool },
}

impl Check {
    fn finish<H: CondHost + ?Sized>(
        self,
        h: &mut H,
        x: &Condition,
        pending: Option<PendingGoal>,
        sim_world: &mut crate::World,
    ) -> Answer {
        let goal = |h: &mut H| finish_goal(h, x, pending.expect("prepared goal branch"), sim_world);
        let u = x.unit;
        let flag = match self {
            Self::Known(flag) => flag,
            Self::Combat(kind) => return Answer::Combat(kind),
            Self::Base => {
                let result = goal(h);
                return Answer::Value(base_of(h, x, result, sim_world));
            }
            Self::BombOnTarget => h.bomb_on_target(x.class, u, sim_world),
            Self::AwayFromGoal => h.away_from_goal(x.class, u, sim_world),
            Self::Sunk => sunk(h, u, sim_world),
            Self::StartBuild => h.start_next_build(u, sim_world),
            Self::CitizenGoal => {
                return Answer::Value(match goal(h) {
                    GoalAnswer::Matched(v) => v,
                    _ => 0,
                })
            }
            Self::Convert(attacker) => h.can_convert(u, attacker, sim_world),
            Self::Mana(power) => power >= h.conversion_cost(u, sim_world),
            Self::TempleConversion => {
                // Building inherits the base response to these triggers. Its
                // active goal must run before reading the priest's state.
                let result = goal(h);
                base_of(h, x, result, sim_world);
                return h.assess(|r| priest(r, x), sim_world).finish(h, x, None, sim_world);
            }
            Self::Member(which) => h.member(u, x.class, which, sim_world),
            Self::Launch { clearance } => h.launch(u, clearance, sim_world),
        };
        Answer::Value(i32::from(flag))
    }
}

fn landing(r: &mut impl TriggerRecords, x: &Condition, animal: bool, sim_world: &crate::World) -> Check {
    match r.landing(x, animal, sim_world) {
        Some(Landing::Answer(flag)) => Check::Known(flag),
        Some(Landing::CheckBomb) => Check::BombOnTarget,
        Some(Landing::CheckCarrier) => Check::AwayFromGoal,
        None => Check::Base,
    }
}

/// `EEUnitClass::EvaluateCondition`: the kinds tested deepest first, as the vtables resolved an override.
fn specialized<T: TriggerRecords>(r: &mut T, x: &Condition, sim_world: &crate::World) -> Check {
    let k = x.cls.kinds;
    if k & EE_CLASS_KIND_AIR_ANIMAL != 0 {
        landing(r, x, true, sim_world)
    } else if k & EE_CLASS_KIND_FORTRESS != 0 {
        fortress(r, x)
    } else if k & EE_CLASS_KIND_BUILDING_PRIEST != 0 {
        building_priest(r, x)
    } else if k & EE_CLASS_KIND_GATE != 0 {
        gate(r, x, sim_world)
    } else if k & EE_CLASS_KIND_HELICOPTER_PRIEST != 0 {
        helicopter(r, x, true)
    } else if k & (EE_CLASS_KIND_HELICOPTER_TRANSPORT | EE_CLASS_KIND_HELICOPTER) != 0 {
        helicopter(r, x, false)
    } else if k & EE_CLASS_KIND_MINING_BUILDING != 0 {
        mining_building(r, x)
    } else if k & (EE_CLASS_KIND_NAVAL_BUILDING | EE_CLASS_KIND_SPACE_BUILDING) != 0 {
        naval_building(r, x)
    } else if k & EE_CLASS_KIND_NAVAL_CITIZEN != 0 {
        ship(r, x, citizen)
    } else if k & EE_CLASS_KIND_NAVAL_PRIEST != 0 {
        ship(r, x, priest)
    } else if k & (EE_CLASS_KIND_NAVAL_TRANSPORT | EE_CLASS_KIND_NAVAL) != 0 {
        ship(r, x, |_, _| Check::Base)
    } else if k & EE_CLASS_KIND_SPACE_TRANSPORT != 0 {
        spaceship(r, x)
    } else if k & EE_CLASS_KIND_TORPEDO != 0 {
        Check::Combat(CombatKind::Torpedo)
    } else if k & EE_CLASS_KIND_BASIC_CITIZEN != 0 {
        citizen(r, x)
    } else if k & EE_CLASS_KIND_BASIC_PRIEST != 0 {
        priest(r, x)
    } else if k & EE_CLASS_KIND_BUILDING != 0 {
        building(r, x)
    } else if k & EE_CLASS_KIND_LANDABLE != 0 {
        landing(r, x, false, sim_world)
    } else if k & EE_CLASS_KIND_MISSILE != 0 {
        Check::Combat(CombatKind::Missile)
    } else if k & EE_CLASS_KIND_PROJECTILE != 0 {
        Check::Combat(CombatKind::Projectile)
    } else if k & EE_CLASS_KIND_SPACESHIP != 0 {
        spaceship(r, x)
    } else if k & EE_CLASS_KIND_SUBMERGED_NAVAL != 0 {
        submerged_naval(r, x)
    } else {
        Check::Base
    }
}

/// `FortressEvaluateCondition`: sunk below -2 when dying.
fn fortress(r: &mut impl TriggerRecords, x: &Condition) -> Check {
    if x.event != TRIGGER_DYING_ANIMATION_FINISHED {
        return Check::Base;
    }
    Check::Known(r.altitude(x.unit) < BUILDING_SUNK)
}

/// `HelicopterPriestEvaluateCondition` (`priest`) and the helicopters' and helicopter transports': dying done below
/// its tile's height, the move prepared with waypoints; the others the priest's or the common answer.
fn helicopter(r: &mut impl TriggerRecords, x: &Condition, is_priest: bool) -> Check {
    match x.event {
        TRIGGER_DYING_ANIMATION_FINISHED => {
            let terrain = r.state(x.unit, Focus::Terrain);
            Check::Known(terrain.position[2] < terrain.tile.1)
        }
        TRIGGER_MOVE_PREPARATION_COMPLETE => Check::Known(r.path_ready(x.unit, false)),
        _ if is_priest => priest(r, x),
        _ => Check::Base,
    }
}

/// `SpaceshipEvaluateCondition` and the space transport's (`SpaceshipVirtualA0`): dying done at once, the move
/// prepared with waypoints.
fn spaceship(r: &mut impl TriggerRecords, x: &Condition) -> Check {
    match x.event {
        TRIGGER_DYING_ANIMATION_FINISHED => Check::Known(true),
        TRIGGER_MOVE_PREPARATION_COMPLETE => Check::Known(r.path_ready(x.unit, false)),
        _ => Check::Base,
    }
}

/// The ships' (naval, naval transport, naval citizen and priest): dying done once sunk below the water; the others
/// `other`'s.
fn ship<T: TriggerRecords>(r: &mut T, x: &Condition, other: fn(&mut T, &Condition) -> Check) -> Check {
    if x.event != TRIGGER_DYING_ANIMATION_FINISHED {
        return other(r, x);
    }
    Check::Sunk
}

/// Apply the model's internal transform in world orientation, then scale. The
/// original ship test replaces the entire translation with GetPosition *last*.
pub(crate) fn sunk_transform(
    position: [f32; 3],
    location: GeTransformation,
    internal: GeTransformation,
    scale: f32,
) -> GeTransformation {
    let mut transform = location.compose(&internal);
    transform.scale(scale, scale, scale);
    for (row, value) in transform.m.iter_mut().zip(position) {
        row[3] = value;
    }
    transform
}

/// The ship and naval building are sunk only when their whole box lies below water.
pub(crate) fn sunk<H: CondHost + ?Sized>(h: &mut H, unit: Option<UnitHandle>, sim_world: &crate::World) -> bool {
    h.sunk_top_z(unit, sim_world) < 0.0
}

/// `SubmergedNavalEvaluateCondition`: dying done below the ground.
fn submerged_naval(r: &mut impl TriggerRecords, x: &Condition) -> Check {
    if x.event != TRIGGER_DYING_ANIMATION_FINISHED {
        return Check::Base;
    }
    Check::Known(r.state(x.unit, Focus::Map(MapCheck::BelowGround)).map_match)
}

/// `BasicCitizenEvaluateCondition`.
fn citizen(r: &mut impl TriggerRecords, x: &Condition) -> Check {
    let flag = match x.event {
        TRIGGER_BUILDING_IN_BUILD_QUEUE => {
            if r.state(x.unit, Focus::BuildQueue).build_queued {
                return Check::StartBuild;
            }
            false
        }
        TRIGGER_BUILD_QUEUE_EMPTY => !r.state(x.unit, Focus::BuildQueue).build_queued,
        // true while the citizen still has a goal (EEUnitClassPeople.cpp's note on the original's sense)
        TRIGGER_SMART_TASK_NOT_ASSIGNED => r.goal_info(x.unit, true).is_some(),
        TRIGGER_GOAL_IS_REPAIR_SITE => r.goal_info(x.unit, false).is_some_and(|g| g.kind == GOAL_BUILD_REPAIR),
        e if asks_citizen_goal(e) => return Check::CitizenGoal,
        _ => return Check::Base,
    };
    Check::Known(flag)
}

/// `BasicPriestEvaluateCondition`: the conversion triggers.
fn priest(r: &mut impl TriggerRecords, x: &Condition) -> Check {
    let u = x.unit;
    let flag = match x.event {
        TRIGGER_ATTACKER_IS_LEGAL_CONVERSION_TARGET => {
            let attacker = r.state(u, Focus::Unit).last_attacker;
            if attacker.is_some() {
                return Check::Convert(attacker);
            }
            false
        }
        TRIGGER_HAS_ENOUGH_MANA_FOR_CONVERSION => {
            let state = r.state(u, Focus::Unit);
            if state.last_attacker.is_some() {
                return Check::Mana(state.power);
            }
            false
        }
        TRIGGER_CONVERT_GOAL_STILL_VALID
        | TRIGGER_GOAL_IS_NOT_CONVERSION
        | TRIGGER_GOAL_IS_CONVERSION
        | TRIGGER_ENEMY_UNIT_CONVERTED => {
            let state = r.state(u, Focus::Attack);
            match x.event {
                TRIGGER_CONVERT_GOAL_STILL_VALID => state.attack.is_some_and(|g| g.valid),
                TRIGGER_GOAL_IS_NOT_CONVERSION => state.attack.is_none_or(|g| state.crusader && !g.conversion),
                TRIGGER_GOAL_IS_CONVERSION => state.attack.is_some_and(|g| !state.crusader || g.conversion),
                _ => state.attack.is_some_and(|g| g.friendly),
            }
        }
        _ => return Check::Base,
    };
    Check::Known(flag)
}

/// `BuildingEvaluateCondition`.
fn building(r: &mut impl TriggerRecords, x: &Condition) -> Check {
    let u = x.unit;
    let flag = match x.event {
        TRIGGER_DYING_ANIMATION_FINISHED => {
            matches!(
                r.unit_snap(u).unit_type,
                UNIT_TYPE_SPACE_TURRET | UNIT_TYPE_ORBITAL_SPACE_STATION | UNIT_TYPE_SPACE_DOCK
            ) || r.altitude(u) < BUILDING_SUNK
        }
        TRIGGER_ENEMY_UNIT_SPOTTED => {
            if r.unit_snap(u).built {
                return Check::Base;
            }
            false
        }
        TRIGGER_AIRPLANE_AVAILABLE_TO_LAUNCH => return Check::Member(Member::SelectRelease),
        TRIGGER_CHOOSE_RANDOM_VOLCANO_TARGET => return Check::Member(Member::EruptVolcano),
        TRIGGER_SECONDARY_TARGET_FOUND => r.state(u, Focus::Orders).secondary_target,
        TRIGGER_CALAMITY_TARGET_STILL_VALID => x.cls.unit_type == UNIT_TYPE_CAPITOL,
        TRIGGER_NO_LAUNCH_REQUESTS => return Check::Launch { clearance: false },
        TRIGGER_TAKEOFF_CLEARANCE_GRANTED => return Check::Launch { clearance: true },
        TRIGGER_LAUNCHED_AIRPLANE => true,
        _ => return Check::Base,
    };
    Check::Known(flag)
}

/// `BuildingPriestEvaluateCondition`: the building's answer, the conversion triggers the priest's (both asked).
fn building_priest(r: &mut impl TriggerRecords, x: &Condition) -> Check {
    match x.event {
        TRIGGER_ENEMY_UNIT_CONVERTED
        | TRIGGER_GOAL_IS_CONVERSION
        | TRIGGER_CONVERT_GOAL_STILL_VALID
        | TRIGGER_HAS_ENOUGH_MANA_FOR_CONVERSION
        | TRIGGER_ATTACKER_IS_LEGAL_CONVERSION_TARGET => Check::TempleConversion,
        _ => building(r, x),
    }
}

/// `GateEvaluateCondition`.
fn gate(r: &mut impl TriggerRecords, x: &Condition, sim_world: &crate::World) -> Check {
    let flag = match x.event {
        TRIGGER_IS_OPEN | TRIGGER_IS_CLOSED | TRIGGER_LOCKED | TRIGGER_NOT_LOCKED => {
            let gate = r.unit_snap(x.unit);
            match x.event {
                TRIGGER_IS_OPEN => gate.open == GATE_OPEN,
                TRIGGER_IS_CLOSED => gate.open == GATE_CLOSED,
                TRIGGER_LOCKED => gate.locked,
                _ => !gate.locked,
            }
        }
        TRIGGER_SPECIAL_UNIT_IN_OPENING_RANGE => r.gate_near(x, false, sim_world),
        TRIGGER_SPECIAL_UNIT_NOT_IN_OPENING_RANGE => !r.gate_near(x, false, sim_world),
        TRIGGER_UNIT_IN_OPENING_RANGE => r.gate_near(x, true, sim_world),
        TRIGGER_UNIT_NOT_IN_OPENING_RANGE => !r.gate_near(x, true, sim_world),
        _ => return building(r, x),
    };
    Check::Known(flag)
}

/// `MiningBuildingEvaluateCondition`: the resource depleted when its mine is gone or empty.
fn mining_building(r: &mut impl TriggerRecords, x: &Condition) -> Check {
    if x.event != TRIGGER_RESOURCE_DEPLETED {
        return building(r, x);
    }
    Check::Known(r.state(x.unit, Focus::Terrain).mine_depleted)
}

/// `NavalBuildingEvaluateCondition` (the space buildings' too).
fn naval_building(r: &mut impl TriggerRecords, x: &Condition) -> Check {
    let flag = match x.event {
        TRIGGER_FIGHTER_HAS_GOAL => r.state(x.unit, Focus::Orders).fighter_goal,
        TRIGGER_AIRPLANE_AVAILABLE_TO_LAUNCH => return Check::Member(Member::SelectRelease),
        TRIGGER_DYING_ANIMATION_FINISHED => return Check::Member(Member::HasSunk),
        _ => return building(r, x),
    };
    Check::Known(flag)
}

/// Resolve every record needed before the next callback. After a goal
/// declines the trigger, repeat this phase against the new live records.
enum BasePredicate {
    Known(bool),
    /// The world's operation of this trigger.
    Ask,
    CheckTarget,
    CanReach(Option<UnitHandle>),
    InWeaponRange(Option<UnitHandle>),
    OutOfReach(Option<UnitHandle>),
    Retaliate,
    Flee,
}

impl BasePredicate {
    fn finish<H: CondHost + ?Sized>(
        self,
        h: &mut H,
        x: &Condition,
        g: Option<Goal>,
        sim_world: &mut crate::World,
    ) -> bool {
        let u = x.unit;
        match self {
            Self::Known(answer) => answer,
            Self::Ask => ask(h, x, g, sim_world),
            Self::CheckTarget => h.condition_target(u, sim_world).is_some(),
            Self::CanReach(attacker) => h.can_reach(u, attacker, sim_world),
            Self::InWeaponRange(attacker) => {
                h.in_reach(u, attacker, sim_world) && h.assess(|r| r.unit_snap(u).built, sim_world)
            }
            Self::OutOfReach(target) => !h.in_reach(u, target, sim_world),
            Self::Retaliate => should_retaliate(h, u, g, sim_world),
            Self::Flee => h.condition_target(u, sim_world).is_some() && g.is_none_or(|goal| !goal.b1c),
        }
    }
}

fn read_base<T: TriggerRecords>(r: &mut T, x: &Condition, g: Option<Goal>) -> BasePredicate {
    let Condition { unit: u, event, ref cls, .. } = *x;
    let last_attacker = |r: &mut T| r.state(u, Focus::Unit).last_attacker;
    let elapsed = |r: &mut T, ms: u32| g.is_some_and(|g| r.goal_elapsed(u, g.obj, ms));
    let is_goal = |kind: u32| g.is_some_and(|g| g.kind == kind);
    let attacks = is_goal(GOAL_ATTACK_UNIT) || is_goal(GOAL_ATTACK_GROUND);
    let player_initiated = g.is_some_and(|g| g.b1c);
    BasePredicate::Known(match event {
        TRIGGER_ENEMY_UNIT_IN_LOS
        | TRIGGER_OBSTACLE_DETECTED
        | TRIGGER_NO_MORE_WAYPOINTS
        | TRIGGER_NEXT_WAYPOINT_RETRIEVED
        | TRIGGER_ARRIVED_AT_MOVE_WAYPOINT
        | TRIGGER_ONE_WAYPOINT_REMAINING
        | TRIGGER_CAN_I_SEE_ENEMY
        | TRIGGER_ENEMY_UNIT_SPOTTED => return BasePredicate::Ask,
        TRIGGER_ENEMY_INSIDE_INITIAL_CONTACT_LOS | TRIGGER_ENEMY_WITHIN_MINIMUM_RANGE if attacks => {
            return BasePredicate::Ask
        }
        TRIGGER_SHOULD_MOVE_TO_NEXT_AUTO_WAYPOINT if g.is_some() => return BasePredicate::Ask,
        // Goal flags belong to the original generation, even if the callback replaced it.
        TRIGGER_ATTACK_MOVE_ENABLED => {
            g.is_some_and(|g| g.kind == GOAL_LOCATION && !g.forced) && can_attack_move(cls.kinds)
        }
        TRIGGER_GOAL_IS_LOCATION | TRIGGER_SAFE_LOCATION_FOUND => is_goal(GOAL_LOCATION),
        TRIGGER_GOAL_IS_UNIT => is_goal(GOAL_ATTACK_UNIT),
        TRIGGER_GOAL_IS_PLAYER_INITIATED => player_initiated,
        TRIGGER_GOAL_IS_ATTACK_LOCATION => is_goal(GOAL_ATTACK_GROUND),
        TRIGGER_UNIT_HAS_GOAL => g.is_some(),
        TRIGGER_GOAL_IS_CALAMITY => is_goal(GOAL_CAST_CALAMITY),
        TRIGGER_GOAL_IS_EXPLORE => is_goal(GOAL_EXPLORE),
        TRIGGER_GOAL_IS_NOT_CALAMITY => !is_goal(GOAL_CAST_CALAMITY),
        TRIGGER_GOAL_IS_PATROL => is_goal(GOAL_PATROL),
        TRIGGER_GOAL_IS_NOT_ATTACK => !attacks,
        TRIGGER_GOAL_IS_NOT_PLAYER_INITIATED => !player_initiated,
        TRIGGER_ALWAYS_TRUE => true,
        TRIGGER_AM_I_UNDER_ATTACK
        | TRIGGER_ATTACKER_IS_REACHABLE
        | TRIGGER_ATTACKER_IN_WEAPON_RANGE
        | TRIGGER_SHOULD_I_RETALIATE => {
            let attacker = last_attacker(r);
            if attacker.is_some() {
                return match event {
                    TRIGGER_AM_I_UNDER_ATTACK => BasePredicate::CheckTarget,
                    TRIGGER_ATTACKER_IS_REACHABLE => BasePredicate::CanReach(attacker),
                    TRIGGER_ATTACKER_IN_WEAPON_RANGE => BasePredicate::InWeaponRange(attacker),
                    _ => BasePredicate::Retaliate,
                };
            }
            false
        }
        TRIGGER_SHOULD_I_RUN => {
            if r.permits(u, OrderRule::Flee) && last_attacker(r).is_some() {
                return BasePredicate::Flee;
            }
            false
        }
        TRIGGER_UNIT_IDLE_OR_ATTACKING_DEFENSELESS_BUILDING => return idle_or_defenseless(r, u, g),
        TRIGGER_CAN_I_MOVE_FREELY => {
            if r.move_freely(u) || r.state(u, Focus::Orders).location_queued {
                true
            } else if r.permits(u, OrderRule::Guard) && g.is_some_and(|goal| goal.kind == GOAL_ATTACK_UNIT) {
                // A guard closes on a live attacker only while that unit
                // remains the target of the goal we evaluated.
                let attacker = last_attacker(r);
                attacker.is_some()
                    && g.is_some_and(|goal| r.goal_target(u, goal.obj) == attacker)
                    && r.combatant(attacker).alive
            } else {
                false
            }
        }
        TRIGGER_CAN_I_TARGET_ENEMIES => r.permits(u, OrderRule::Target),
        TRIGGER_AMMO_EXHAUSTED => r.unit_snap(u).empty_ammo,
        TRIGGER_RELOADED => r.unit_snap(u).reloaded,
        TRIGGER_ATTACKER_IS_NOT_BUILDING => {
            let attacker = last_attacker(r);
            attacker.is_some() && r.combatant(attacker).family != FAMILY_BUILDING
        }
        TRIGGER_CAN_DAMAGE_ATTACKER => {
            let attacker = last_attacker(r);
            attacker.is_some() && can_damage_attacker(r, u, attacker)
        }
        TRIGGER_CAN_FLEE => r.permits(u, OrderRule::Flee),
        TRIGGER_CAN_I_PURSUE_PAST_INITIAL_CONTACT_LOS => r.permits(u, OrderRule::Pursue),
        TRIGGER_HAS_VALID_INITIAL_CONTACT_LOCATION => r.unit_snap(u).heading != NO_HEADING,
        TRIGGER_IS_ATTACKER_IN_RETALIATION_RANGE => {
            let state = r.state(u, Focus::Response(None));
            state.last_attacker.is_some() && state.distance_squared < state.response_range
        }
        TRIGGER_RETURNS_TO_INITIAL_CONTACT_LOCATION => r.permits(u, OrderRule::Return),
        TRIGGER_TAKING_LIGHT_DAMAGE => r.unit_snap(u).damaged,
        TRIGGER_OWNER_IS_COMPUTER => r.state(u, Focus::Owner).owner.computer,
        TRIGGER_OWNER_IS_HUMAN => r.state(u, Focus::Owner).owner.human,
        TRIGGER_ONE_SECOND_ELAPSED => elapsed(r, 1000),
        TRIGGER_TWO_SECONDS_ELAPSED => elapsed(r, 2000),
        TRIGGER_LOCATION_OFF_MAP => r.state(u, Focus::Map(MapCheck::OffMap)).map_match,
        TRIGGER_LOCATION_IN_SPACE => r.state(u, Focus::Map(MapCheck::Space)).map_match,
        TRIGGER_LOCATION_WAY_OFF_MAP => r.state(u, Focus::Map(MapCheck::Stray)).map_match,
        TRIGGER_ONE_AND_A_HALF_SECONDS_ELAPSED => elapsed(r, 1500),
        TRIGGER_THREE_SECONDS_ELAPSED => elapsed(r, 3000),
        TRIGGER_CARGO_IS_EMPTY => r.state(u, Focus::Unit).cargo == 0,
        TRIGGER_UNIT_HIT_SPACE => {
            let state = r.state(u, Focus::Terrain);
            state.tile.0 == TERRAIN_SPACE && state.position[2] <= 0.0
        }
        TRIGGER_REACHED_BOTTOM_OF_SPACE => {
            let point = r.state(u, Focus::Terrain).position;
            point[2] <= DIVE_DEPTH
        }
        TRIGGER_DYING_ANIMATION_FINISHED => r.state(u, Focus::DeathAnimation).animation_finished,
        TRIGGER_CAN_I_MOVE => r.state(u, Focus::Motion).max_velocity > 0.1,
        TRIGGER_MOVE_PREPARATION_COMPLETE => r.path_ready(u, true),
        TRIGGER_UNIT_ROTTED_AWAY => r.unit_snap(u).rotted,
        TRIGGER_RESOURCE_DEPLETED | TRIGGER_RESOURCES_ROTTED_AWAY => r.unit_snap(u).exhausted,
        TRIGGER_NEXT_PATROL_POINT_RETRIEVED => r.path_ready(u, false),
        TRIGGER_IS_ADULT => r.unit_snap(u).growth >= 1.0,
        TRIGGER_IS_BABY => r.unit_snap(u).growth < 1.0,
        TRIGGER_HEAL_SEARCH_TIME_ELAPSED => cls.heal_delay != 0.0 && r.unit_snap(u).can_heal,
        TRIGGER_HAS_GROUP_ATTACK | TRIGGER_HAS_GROUP_FLEE | TRIGGER_HAS_PARENTAL_VENGANCE => {
            r.state(u, Focus::Herd).herd.is_some_and(|herd| match event {
                TRIGGER_HAS_GROUP_ATTACK => herd.group_attack,
                TRIGGER_HAS_GROUP_FLEE => herd.group_flee,
                _ => herd.vengeance,
            })
        }
        _ => false,
    })
}

/// Answer using flags from the evaluated goal, even if the callback replaced it.
fn base_of<H: CondHost + ?Sized>(h: &mut H, x: &Condition, result: GoalAnswer, sim_world: &mut crate::World) -> i32 {
    let (g, predicate) = match result {
        GoalAnswer::Matched(answer) => return answer,
        GoalAnswer::Declined(goal, predicate) => (goal, predicate),
    };
    let predicate = predicate.unwrap_or_else(|| h.assess(|r| read_base(r, x, g), sim_world));
    i32::from(predicate.finish(h, x, g, sim_world))
}

/// The base triggers that a search or a change of the world answers ([`BasePredicate::Ask`]).
fn ask<H: CondHost + ?Sized>(h: &mut H, x: &Condition, g: Option<Goal>, sim_world: &mut crate::World) -> bool {
    let Condition { unit: u, class, ref cls, event } = *x;
    match event {
        TRIGGER_ENEMY_INSIDE_INITIAL_CONTACT_LOS => {
            let (_, drop) = h.drop_location(u, sim_world);
            let location = Ge3DPoint { x: drop[0], y: drop[1], z: 0.0 };
            let state = h.assess(|r| r.state(u, Focus::Contact), sim_world);
            let range = state.line_of_sight;
            let [x, y, z] = state.initial_contact;
            let contact = Ge3DPoint { x, y, z };
            contact.distance_to_squared(location) <= range * range
        }
        TRIGGER_ENEMY_WITHIN_MINIMUM_RANGE => {
            let (target, drop) = h.drop_location(u, sim_world);
            let range = cls.min_range;
            let distance = if g.is_some_and(|g| g.kind == GOAL_ATTACK_UNIT) {
                h.hit_distance(u, target, sim_world)
            } else {
                h.distance_3d(u, drop, sim_world)
            };
            distance < range * range
        }
        TRIGGER_ENEMY_UNIT_IN_LOS => h.enemy_in_range(u, sim_world),
        TRIGGER_OBSTACLE_DETECTED => h.obstacle(u, sim_world),
        TRIGGER_SHOULD_MOVE_TO_NEXT_AUTO_WAYPOINT => h.waypoint_step(u, WaypointCheck::Advance, sim_world),
        TRIGGER_NO_MORE_WAYPOINTS => h.waypoint_step(u, WaypointCheck::Empty, sim_world),
        TRIGGER_NEXT_WAYPOINT_RETRIEVED => h.waypoint_step(u, WaypointCheck::Next, sim_world),
        TRIGGER_ARRIVED_AT_MOVE_WAYPOINT => h.waypoint_step(u, WaypointCheck::Arrived, sim_world),
        TRIGGER_ONE_WAYPOINT_REMAINING => h.waypoint_step(u, WaypointCheck::Last, sim_world),
        TRIGGER_CAN_I_SEE_ENEMY | TRIGGER_ENEMY_UNIT_SPOTTED => h.attack_nearby(
            u,
            class,
            NearbyRequest { goal: g.map(|g| g.obj), check_targeting: event == TRIGGER_CAN_I_SEE_ENEMY },
            sim_world,
        ),
        _ => unreachable!("read_base answers trigger {event} or names its predicate"),
    }
}

fn can_damage_attacker(r: &mut impl TriggerRecords, unit: Option<UnitHandle>, attacker: Option<UnitHandle>) -> bool {
    let victim = r.combatant(attacker);
    let ammo = r.combatant(unit).ammo;
    r.can_damage(&victim, ammo)
}

fn defenseless(r: &mut impl TriggerRecords, unit: Option<UnitHandle>, building: &Combatant) -> bool {
    if !building.armed {
        return true;
    }
    let own = r.combatant(unit);
    !r.can_damage(&own, building.ammo)
}

/// A unit may switch away from an unarmed building, or from an unreachable
/// unit when another attacker hits it. Reach is tested after releasing the read.
fn idle_or_defenseless(r: &mut impl TriggerRecords, u: Option<UnitHandle>, g: Option<Goal>) -> BasePredicate {
    let Some(g) = g else { return BasePredicate::Known(true) };
    if g.kind != GOAL_ATTACK_UNIT {
        return BasePredicate::Known(false);
    }
    let target = r.goal_target(u, g.obj);
    let t = r.combatant(target);
    if t.building {
        return BasePredicate::Known(defenseless(r, u, &t));
    }
    let attacker = r.state(u, Focus::Unit).last_attacker;
    if attacker.is_some() && attacker != target {
        BasePredicate::OutOfReach(target)
    } else {
        BasePredicate::Known(false)
    }
}

/// The target callback can change unit orders. Read the live permission,
/// attack goal, weapon compatibility and range only after it returns.
fn should_retaliate<H: CondHost + ?Sized>(
    h: &mut H,
    u: Option<UnitHandle>,
    g: Option<Goal>,
    sim_world: &mut crate::World,
) -> bool {
    let attacker = h.condition_target(u, sim_world);
    attacker.is_some()
        && h.assess(
            |r| {
                if !r.permits(u, OrderRule::Target) || g.is_some_and(|g| g.b1c) || !can_damage_attacker(r, u, attacker)
                {
                    return false;
                }
                if let Some(g) = g {
                    if g.kind != GOAL_ATTACK_UNIT {
                        return false;
                    }
                    let target = r.goal_target(u, g.obj);
                    let building = r.combatant(target);
                    if !building.building || !defenseless(r, u, &building) {
                        return false;
                    }
                }
                let state = r.state(u, Focus::Response(Some(attacker)));
                state.distance_squared < state.response_range
            },
            sim_world,
        )
        && h.can_reach(u, attacker, sim_world)
}

#[cfg(test)]
#[path = "cls_condition_tests.rs"]
mod tests;

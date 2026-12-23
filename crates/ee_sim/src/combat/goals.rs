//! Combat triggers and steps with stable CBTC and CBGS capture tags.
use crate::unit_ids::{EEUnitActionID as Command, EEUnitFamily, EEUnitGoalKind, EEUnitTriggerID as Trigger};

#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CombatGoal {
    AttackUnit = 0,
    AttackGround = 1,
    Heal = 2,
    Projectile = 3,
    Missile = 4,
    Torpedo = 5,
}
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Read {
    LineOfSight = 1,
    InRangeToHit = 2,
    InReach = 3,
    Seen = 4,
    FacesArch = 5,
    Faces = 6,
    FacesMoving = 7,
    DistanceSquared = 8,
    Bordering = 9,
    LineBlocked = 10,
    GateClosed = 11,
    StillReachable = 12,
    EnemyInRange = 13,
    Base = 14,
    CanReachTile = 15,
    FacesPoint = 16,
    HealInRange = 17,
    Repairable = 18,
    ImpactUnit = 19,
    Targetable = 20,
    GroundImpact = 21,
    WaterImpact = 22,
}
/// What the unit does on a trigger test's answer, as the test's record numbers it.
#[repr(i32)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TriggerAction {
    #[default]
    None = 0,
    /// `inUnit->SetGoal(new EEUGAttackUnit(inUnit, <the impact unit>, false, false), 0, 0)`.
    AttackImpactUnit = 1,
}

/// One lazy read and its answer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeCombatRead {
    /// Capture tag
    pub code: i32,
    /// 0/1, the `long` result, or an f32's bits
    pub value: u32,
}

/// A trigger test's reads (the capture's CBTC layout). The store fills everything above `reads`; the test logs its
/// lazy reads.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeCombatConditionIn {
    /// Capture tag
    pub kind: i32,
    pub event: u32,
    pub unit_id: u32,
    /// the target's id (0 without one)
    pub target_id: u32,
    /// the unit's goal's `mKind` (-1 without one)
    pub goal_kind: i32,
    /// the unit's player `IsHuman`
    pub human: i32,
    /// the unit's `mStats->mRange`
    pub range: f32,
    pub reload_timer: i32,
    /// `mStats->mReloadTime`
    pub reload_time: i32,
    /// `mStats->mCanFireOverWalls`
    pub fire_over_walls: i32,
    /// `mHerd != NULL`
    pub herd: i32,
    /// the unit's class `IsCrusader`
    pub crusader: i32,
    /// the attack goal's `mIsConvert`
    pub convert: i32,
    /// the class's `mIsParatrooperBomber`
    pub paratrooper_bomber: i32,
    /// the unit's `mCloaked` (a missile's lifetime flag)
    pub cloaked: u32,
    /// `mFlightTime` and `mStats->mFlightTime`
    pub flight_time: i32,
    pub flight_time_max: i32,
    /// the class's `GetHealThreshold()`
    pub heal_threshold: f32,
    /// the target: the attack goal's, the heal goal's, or (shots) the attack-unit goal's
    pub has_target: i32,
    pub target_hp: i32,
    pub target_tile: [i32; 2],
    /// the attack goal's last known target tile
    pub goal_tile: [i32; 2],
    /// the target's complex unit is there, its velocity, cloak and container
    pub target_complex: i32,
    pub target_velocity: f32,
    pub target_cloakable: i32,
    /// `GetIsCloaked()`
    pub target_cloaked: i32,
    /// the target class's `mCloakRadius`
    pub target_cloak_radius: i32,
    pub target_container: i32,
    /// the target's player is the unit's
    pub target_same_player: i32,
    /// the unit's player is at war with the target's (`mEnemies[target player] != 0`)
    pub target_enemy: i32,
    /// the target's player is at war with the unit's
    pub target_enemy_of: i32,
    /// the target class's `mFamily`, `mCategory`, `IsLandBuilding()`
    pub target_family: u32,
    pub target_category: u32,
    pub target_land_building: i32,
    /// the target's `mStats->mAttack`, `mStats->mMaxHitPoints`
    pub target_attack: f32,
    pub target_max_hp: i32,
    /// the lazy reads made (may exceed the log's 4)
    pub reads: i32,
    pub log: [EeCombatRead; 4],
}

/// A trigger test's outcome.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeCombatConditionOut {
    /// the test's value (`bool` 0/1; the shots' `long`)
    pub result: i32,
    pub action: TriggerAction,
}

#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    PhysicsAction = 1,
    Faces = 2,
    Animation = 3,
    SetAnimation = 4,
    DropPath = 5,
    RetargetGate = 6,
    AttackFrameSet = 7,
    SoundFrame = 8,
    Frame = 9,
    FireShot = 10,
    ReloadTimer = 11,
    SearchTimer = 12,
    PathAttempts = 13,
    FiringHigh = 14,
}
/// One operation of a step, its argument and (a read) its answer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeCombatStepOp {
    /// Capture tag
    pub op: i32,
    pub arg: i32,
    pub value: i32,
}

/// A goal step's reads and its plan (the capture's CBGS layout). The store fills everything above `count`; the step
/// logs its operations.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeCombatStepIn {
    /// CombatGoal capture tag
    pub kind: i32,
    /// the unit's command's `mType` (0 without one)
    pub command: u32,
    pub unit_id: u32,
    /// the target's id (0 without one; attack ground: 0)
    pub target_id: u32,
    /// `mStats->mReloadTime`, `mStats->mCanFireOverWalls`
    pub reload_time: i32,
    pub fire_over_walls: i32,
    /// the operations issued (may exceed the log's 12)
    pub count: i32,
    pub log: [EeCombatStepOp; 12],
}

// ---- the trigger tests

/// The tile of a unit that is not on the map.
const OFF_MAP: i32 = -10000;
/// The animations of a turn and of a shot over walls.
pub(super) const TURNING_ANIMATION: i32 = 0xd;
pub(super) const HIGH_FIRING_ANIMATION: i32 = 8;

#[derive(Clone, Copy)]
pub(super) enum FacingCheck {
    Target,
    Arch,
    Moving,
    Point,
}
impl FacingCheck {
    fn tag(self) -> Read {
        match self {
            Self::Target => Read::Faces,
            Self::Arch => Read::FacesArch,
            Self::Moving => Read::FacesMoving,
            Self::Point => Read::FacesPoint,
        }
    }
}

#[derive(Clone, Copy)]
pub(super) enum ReachTest {
    Range,
    Weapon,
    Path,
}
impl ReachTest {
    fn tag(self) -> Read {
        match self {
            Self::Range => Read::InRangeToHit,
            Self::Weapon => Read::InReach,
            Self::Path => Read::StillReachable,
        }
    }
}

/// Only queries which can share the goal record's borrow.
pub(super) trait LocalConditions {
    type Surface;
    fn surface(&mut self, water: bool) -> Self::Surface;
    type Aim;
    type Reach;
    fn reach(&mut self, test: ReachTest) -> Self::Reach;
    fn aim(&mut self, check: FacingCheck) -> Self::Aim;
    fn line_of_sight(&mut self) -> f32;
    fn seen(&mut self) -> bool;
    fn distance_squared(&mut self) -> f32;
    fn gate_closed(&mut self) -> bool;
    fn heal_in_range(&mut self) -> bool;
    fn bordering(&mut self) -> bool;
    fn enemy_in_range(&mut self) -> bool;
    fn repairable(&mut self) -> bool;
}
pub(super) trait Triggers {
    type Aim;
    fn faces(&mut self, check: FacingCheck, aim: Self::Aim) -> bool;
    type Reach;
    fn resolve_reach(&mut self, pending: Self::Reach, sim_world: &mut crate::World) -> bool;
    fn line_blocked(&mut self, sim_world: &crate::World) -> bool;
    fn base(&mut self, sim_world: &mut crate::World) -> i32;
    fn can_reach_tile(&mut self, sim_world: &mut crate::World) -> bool;
    type Surface;
    fn finish_impact(&mut self, surface: Self::Surface, sim_world: &mut crate::World) -> bool;
}
/// The record and the host: every lazy read goes through here, logged in order.
struct Reads<'a, H> {
    rec: &'a mut EeCombatConditionIn,
    host: &'a mut H,
}

impl<H> Reads<'_, H> {
    fn record(&mut self, tag: Read, value: u32) {
        let code = tag as i32;
        if let Ok(at) = usize::try_from(self.rec.reads) {
            if let Some(slot) = self.rec.log.get_mut(at) {
                *slot = EeCombatRead { code, value };
            }
        }
        self.rec.reads = self.rec.reads.wrapping_add(1);
    }
    fn flag(&mut self, tag: Read, test: impl FnOnce(&mut H) -> bool) -> bool {
        let answer = test(self.host);
        self.record(tag, u32::from(answer));
        answer
    }
    fn float(&mut self, tag: Read, measure: impl FnOnce(&mut H) -> f32) -> f32 {
        let value = measure(self.host);
        self.record(tag, value.to_bits());
        value
    }
    fn base(&mut self, sim_world: &mut crate::World) -> i32
    where
        H: Triggers,
    {
        let result = self.host.base(sim_world);
        self.record(Read::Base, result as u32);
        result
    }
}

pub(super) enum Condition<A, R, S> {
    Surface { water: bool, sample: S },
    Reach(ReachTest, R),
    Done(bool),
    Facing(FacingCheck, A),
    Deferred,
}

/// Resolve local decisions while the records are borrowed. Carry the
/// selected impact, reach or aim into the callback phase.
pub(super) fn prepare<H: LocalConditions>(
    kind: CombatGoal,
    rec: &mut EeCombatConditionIn,
    host: &mut H,
) -> Condition<H::Aim, H::Reach, H::Surface> {
    let i = *rec;
    let Some(trigger) = Trigger::from_id(i.event) else { return Condition::Deferred };
    let mut r = Reads { rec, host };
    let result = match (kind, trigger) {
        (CombatGoal::Projectile | CombatGoal::Missile | CombatGoal::Torpedo, Trigger::kTriggerProjectileHitGround) => {
            return Condition::Surface { water: false, sample: r.host.surface(false) }
        }
        (CombatGoal::Projectile | CombatGoal::Missile, Trigger::kTriggerProjectileHitWater) => {
            return Condition::Surface { water: true, sample: r.host.surface(true) }
        }
        (CombatGoal::AttackUnit, Trigger::kTriggerUnitInWeaponRange) => {
            let test = if i.convert != 0 && i.crusader != 0 { ReachTest::Range } else { ReachTest::Weapon };
            return Condition::Reach(test, r.host.reach(test));
        }
        (CombatGoal::AttackUnit, Trigger::kTriggerEnemyUnitReachable) => {
            return Condition::Reach(ReachTest::Path, r.host.reach(ReachTest::Path))
        }
        (CombatGoal::AttackUnit, Trigger::kTriggerEnemyUnitNoLongerVisible) => {
            (i.human != 0 || i.range > r.float(Read::LineOfSight, H::line_of_sight)) && !r.flag(Read::Seen, H::seen)
        }
        (CombatGoal::AttackUnit, Trigger::kTriggerEnemyUnitLeftLOS) => {
            let minimum = r.float(Read::LineOfSight, H::line_of_sight);
            if i.range > minimum {
                !r.flag(Read::Seen, H::seen)
            } else {
                r.float(Read::DistanceSquared, H::distance_squared) > minimum * minimum
            }
        }
        (CombatGoal::AttackUnit, Trigger::kTriggerUnitOnTileBorderingTarget) => r.flag(Read::Bordering, H::bordering),
        (CombatGoal::AttackUnit, Trigger::kTriggerEnemyUnitInLOS) => r.flag(Read::EnemyInRange, H::enemy_in_range),
        (CombatGoal::AttackUnit, Trigger::kTriggerTargetIsSpecialEnemy) => r.flag(Read::GateClosed, H::gate_closed),
        (CombatGoal::Heal, Trigger::kTriggerHealeeNoLongerVisible) => !(i.human == 0 || r.flag(Read::Seen, H::seen)),
        (CombatGoal::Heal, Trigger::kTriggerHealeeInHealingRange) => r.flag(Read::HealInRange, H::heal_in_range),
        (CombatGoal::Heal, Trigger::kTriggerTargetNeedsHealing) => {
            // the original divides the hit points as floats (a `long` over a `long` promoted to float)
            r.flag(Read::Repairable, H::repairable)
                && i.target_hp as f32 / i.target_max_hp as f32 <= i.heal_threshold
                && (i.target_same_player != 0 || i.target_enemy_of == 0)
        }

        (CombatGoal::AttackUnit, Trigger::kTriggerEnemyUnitMoving) => {
            if i.target_complex != 0 && i.target_velocity > 0. {
                return Condition::Facing(FacingCheck::Moving, r.host.aim(FacingCheck::Moving));
            }
            false
        }
        (CombatGoal::AttackUnit, Trigger::kTriggerFacingEnemyUnit)
        | (CombatGoal::Heal, Trigger::kTriggerFacingHealee) => {
            return Condition::Facing(FacingCheck::Target, r.host.aim(FacingCheck::Target))
        }
        (CombatGoal::AttackUnit, Trigger::kTriggerEnemyUnitInsideFiringArch) => {
            return Condition::Facing(FacingCheck::Arch, r.host.aim(FacingCheck::Arch))
        }
        (CombatGoal::AttackGround, Trigger::kTriggerLocationInsideFiringArch) => {
            return Condition::Facing(FacingCheck::Point, r.host.aim(FacingCheck::Point))
        }
        _ => return Condition::Deferred,
    };
    Condition::Done(result)
}

pub(super) fn condition<H: Triggers>(
    kind: CombatGoal,
    rec: &mut EeCombatConditionIn,
    host: &mut H,
    pending: Condition<H::Aim, H::Reach, H::Surface>,
    sim_world: &mut crate::World,
) -> EeCombatConditionOut {
    let mut r = Reads { rec, host };
    match pending {
        Condition::Reach(test, pending) => {
            return goal_out(r.flag(test.tag(), |h| h.resolve_reach(pending, sim_world)))
        }
        Condition::Done(answer) => return goal_out(answer),
        Condition::Facing(check, aim) => {
            let answer = r.flag(check.tag(), |h| h.faces(check, aim));
            return goal_out(if matches!(check, FacingCheck::Moving) { !answer } else { answer });
        }
        Condition::Surface { water, sample } => {
            let tag = if water { Read::WaterImpact } else { Read::GroundImpact };
            return goal_out(r.flag(tag, |h| h.finish_impact(sample, sim_world)));
        }
        Condition::Deferred => {}
    }
    match kind {
        CombatGoal::AttackUnit => goal_out(attack_unit(&mut r, sim_world)),
        CombatGoal::AttackGround => goal_out(attack_ground(&mut r, sim_world)),
        CombatGoal::Heal => goal_out(heal(&mut r, sim_world)),
        CombatGoal::Projectile => shot(&mut r, false, sim_world),
        CombatGoal::Missile => shot(&mut r, true, sim_world),
        CombatGoal::Torpedo => torpedo(&mut r, sim_world),
    }
}

fn goal_out(result: bool) -> EeCombatConditionOut {
    EeCombatConditionOut { result: i32::from(result), action: TriggerAction::None }
}

/// `EEUnitGoal::EvaluateCondition`.
fn goal_base(trigger: Trigger) -> bool {
    trigger == Trigger::kTriggerUnitFacingNotRequired
}

/// The answer of an attack goal to a trigger it leaves to the base goal. `None`: [`condition`] answers.
pub(crate) fn known_answer(goal_kind: u8, event: u32) -> Option<bool> {
    let trigger = Trigger::from_id(event);
    let own = match EEUnitGoalKind::from_id(goal_kind.into()) {
        Some(EEUnitGoalKind::kGoalAttackUnit) => matches!(
            trigger,
            Some(
                Trigger::kTriggerUnitInWeaponRange
                    | Trigger::kTriggerEnemyUnitReachable
                    | Trigger::kTriggerEnemyUnitNoLongerVisible
                    | Trigger::kTriggerEnemyUnitLeftLOS
                    | Trigger::kTriggerUnitOnTileBorderingTarget
                    | Trigger::kTriggerEnemyUnitInLOS
                    | Trigger::kTriggerTargetIsSpecialEnemy
                    | Trigger::kTriggerEnemyUnitMoving
                    | Trigger::kTriggerFacingEnemyUnit
                    | Trigger::kTriggerEnemyUnitInsideFiringArch
                    | Trigger::kTriggerEnemyUnitDestroyed
                    | Trigger::kTriggerEnemyUnitUndetectable
                    | Trigger::kTriggerUnitNotOnMap
                    | Trigger::kTriggerReadyToFireAgain
                    | Trigger::kTriggerAttackerIsRangedUnit
                    | Trigger::kTriggerTargetIsNotDefensiveBuilding
                    | Trigger::kTriggerBlockedByWall
                    | Trigger::kTriggerEnemyIsBuilding
                    | Trigger::kTriggerCeaseFire
                    | Trigger::kTriggerEnemyUnitMoved
                    | Trigger::kTriggerEnemyUnitHasNotMovedOneTile
            )
        ),
        Some(EEUnitGoalKind::kGoalAttackGround) => matches!(
            trigger,
            Some(
                Trigger::kTriggerLocationInsideFiringArch
                    | Trigger::kTriggerLocationInWeaponRange
                    | Trigger::kTriggerAttackerIsRangedUnit
                    | Trigger::kTriggerReadyToFireAgain
                    | Trigger::kTriggerFlyOffMapAfterAttack
            )
        ),
        _ => return None,
    };
    (!own).then(|| trigger.is_some_and(goal_base))
}

/// `EEUGAttackUnit::EvaluateCondition`.
fn attack_unit<H: Triggers>(r: &mut Reads<'_, H>, sim_world: &mut crate::World) -> bool {
    let i = *r.rec;
    let Some(trigger) = Trigger::from_id(i.event) else { return false };
    match trigger {
        // a living target falls through to the hidden test (the original's switch)
        Trigger::kTriggerEnemyUnitDestroyed => i.target_hp <= 0 || i.target_tile[0] == OFF_MAP || undetectable(&i),
        Trigger::kTriggerEnemyUnitUndetectable => undetectable(&i),
        Trigger::kTriggerUnitNotOnMap => i.target_tile[0] == OFF_MAP,
        Trigger::kTriggerReadyToFireAgain => i.reload_timer >= i.reload_time,
        Trigger::kTriggerAttackerIsRangedUnit => i.range > 1.0,
        Trigger::kTriggerTargetIsNotDefensiveBuilding => {
            i.has_target != 0 && i.target_land_building != 0 && i.target_attack == 0.0
        }
        Trigger::kTriggerBlockedByWall => {
            i.fire_over_walls == 0 && r.flag(Read::LineBlocked, |h| h.line_blocked(sim_world))
        }
        Trigger::kTriggerEnemyIsBuilding => i.target_family == EEUnitFamily::kUnitFamilyBuilding as u32,
        Trigger::kTriggerCeaseFire => !(i.target_same_player == 0 && i.target_enemy != 0) && i.herd == 0,
        Trigger::kTriggerEnemyUnitMoved => i.target_tile != i.goal_tile,
        Trigger::kTriggerEnemyUnitHasNotMovedOneTile => i.target_tile == i.goal_tile,
        _ => goal_base(trigger),
    }
}

/// A cloaked enemy the unit cannot see through (the attack goal's hidden test).
fn undetectable(i: &EeCombatConditionIn) -> bool {
    i.has_target != 0
        && i.target_cloakable != 0
        && i.target_cloaked != 0
        && i.target_same_player == 0
        && i.target_enemy != 0
        && i.target_cloak_radius == 0
}

/// `EEUGAttackGround::EvaluateCondition`.
fn attack_ground<H: Triggers>(r: &mut Reads<'_, H>, sim_world: &mut crate::World) -> bool {
    let i = *r.rec;
    let Some(trigger) = Trigger::from_id(i.event) else { return false };
    match trigger {
        Trigger::kTriggerLocationInWeaponRange => r.flag(Read::CanReachTile, |h| h.can_reach_tile(sim_world)),
        Trigger::kTriggerAttackerIsRangedUnit => i.range > 1.0,
        Trigger::kTriggerReadyToFireAgain => i.reload_timer == 0,
        Trigger::kTriggerFlyOffMapAfterAttack => i.paratrooper_bomber != 0,
        _ => goal_base(trigger),
    }
}

/// `EEUGHealUnit::EvaluateCondition`.
fn heal<H: Triggers>(r: &mut Reads<'_, H>, sim_world: &mut crate::World) -> bool {
    let i = *r.rec;
    match Trigger::from_id(i.event) {
        Some(Trigger::kTriggerHealeeDestroyed) => i.target_hp <= 0,
        Some(Trigger::kTriggerGoalIsHeal) => true,
        _ => r.base(sim_world) != 0,
    }
}

/// This condition may mutate the launcher and replace the projectile's
/// current goal. A torpedo delegates it to its nested missile condition.
pub(super) enum ImpactTest {
    Projectile,
    Missile,
}

impl ImpactTest {
    pub(super) fn select(kind: CombatGoal, event: u32) -> Option<Self> {
        match (kind, Trigger::from_id(event)) {
            (CombatGoal::Projectile, Some(Trigger::kTriggerProjectileHitUnit)) => Some(Self::Projectile),
            (CombatGoal::Missile, Some(Trigger::kTriggerProjectileHitUnit)) => Some(Self::Missile),
            _ => None,
        }
    }

    pub(super) fn resolve(
        self,
        rec: &mut EeCombatConditionIn,
        found: bool,
        targetable: impl FnOnce() -> bool,
    ) -> EeCombatConditionOut {
        let missile = matches!(self, Self::Missile);
        let mut r = Reads { rec, host: &mut () };
        r.record(Read::ImpactUnit, u32::from(found));
        if !found {
            return goal_out(missile && r.rec.cloaked == 0);
        }
        let attack = missile || r.flag(Read::Targetable, |_| targetable());
        EeCombatConditionOut {
            result: 1,
            action: if attack { TriggerAction::AttackImpactUnit } else { TriggerAction::None },
        }
    }
}

/// `EEUCProjectile::EvaluateCondition` (`missile` false) and `EEUCMissile::EvaluateCondition`.
fn shot<H: Triggers>(r: &mut Reads<'_, H>, missile: bool, sim_world: &mut crate::World) -> EeCombatConditionOut {
    let i = *r.rec;
    let flag = match Trigger::from_id(i.event) {
        Some(
            Trigger::kTriggerDyingAnimationFinished
            | Trigger::kTriggerResourcesRottedAway
            | Trigger::kTriggerUnitRottedAway,
        ) => i.goal_kind == EEUnitGoalKind::kGoalAttackUnit as i32 || r.base(sim_world) != 0,
        Some(Trigger::kTriggerFlightTimeAlarm) if !missile => i.flight_time >= i.flight_time_max,
        Some(Trigger::kTriggerUnitTargetNoLongerValid) => {
            i.goal_kind == EEUnitGoalKind::kGoalAttackUnit as i32
                && (i.target_hp < 1 || (i.target_complex != 0 && i.target_container != 0))
        }
        Some(Trigger::kTriggerNewTargetSelected) => true,
        Some(Trigger::kTriggerUnitHitSpace) if missile => false,
        // the base class's test, its `long` returned as it is
        _ => return EeCombatConditionOut { result: r.base(sim_world), action: TriggerAction::None },
    };
    goal_out(flag)
}

/// `EEUCTorpedo::EvaluateCondition` (the other triggers: `EEUCMissile`'s test, a host read).
fn torpedo<H: Triggers>(r: &mut Reads<'_, H>, sim_world: &mut crate::World) -> EeCombatConditionOut {
    let result = match Trigger::from_id(r.rec.event) {
        Some(Trigger::kTriggerProjectileHitWater) => 0,
        _ => r.base(sim_world),
    };
    EeCombatConditionOut { result, action: TriggerAction::None }
}

// ---- the steps

#[derive(Clone, Copy)]
pub(super) enum ShotSource {
    Unit,
    Ground { over_walls: bool },
}
/// No callback separates a path release from its accompanying timer
/// and goal changes. A turn can run an animation before reaching this phase.
#[derive(Clone, Copy)]
pub(super) enum PathEnd {
    Turn,
    FaceGround,
    Attack,
}

impl PathEnd {
    pub(super) fn apply(self, mut step: crate::units::step::UnitStep<'_>, goal: Option<crate::ids::GoalId>) {
        if let Some(unit) = step.key.and_then(|id| step.world.units_mut().get_mut(id)) {
            match self {
                Self::Turn => {}
                Self::FaceGround => unit.complex.mCurrentPhysicsAction = 1,
                Self::Attack => unit.complex.mTargetSearchTimer = 0,
            }
        }
        step.drop_path();
        if matches!(self, Self::Attack) {
            crate::units::goal_calls::set_path_attempts_in(step.world, goal, 0);
        }
    }
}

pub(super) trait Actions {
    /// Resolve the sampled aim after the stop. Return the current animation only when turning is needed.
    fn turn_animation(&mut self) -> Option<i32>;
    fn set_animation(&mut self, arg: i32, sim_world: &mut crate::World);
    fn drop_path(&mut self, end: PathEnd);
    fn retarget_gate(&mut self, sim_world: &mut crate::World);
    fn shot_frames(&mut self, source: ShotSource) -> (i32, i32);
    fn fire_or_reload(&mut self, sound: i32, reload: i32, sim_world: &mut crate::World) -> i32;
}
struct Plan<'a, H: Actions> {
    rec: &'a mut EeCombatStepIn,
    host: &'a mut H,
}
impl<H: Actions> Plan<'_, H> {
    fn log(&mut self, tag: Step, arg: i32, value: i32) {
        let op = tag as i32;
        if let Ok(at) = usize::try_from(self.rec.count) {
            if let Some(slot) = self.rec.log.get_mut(at) {
                *slot = EeCombatStepOp { op, arg, value };
            }
        }
        self.rec.count = self.rec.count.wrapping_add(1);
    }
    fn drop_path(&mut self, end: PathEnd) {
        self.host.drop_path(end);
        match end {
            PathEnd::Turn => {}
            PathEnd::FaceGround => self.log(Step::PhysicsAction, 1, 0),
            PathEnd::Attack => self.log(Step::SearchTimer, 0, 0),
        }
        self.log(Step::DropPath, 0, 0);
        if matches!(end, PathEnd::Attack) {
            self.log(Step::PathAttempts, 0, 0);
        }
    }
    fn set_animation(&mut self, set: i32, sim_world: &mut crate::World) {
        self.host.set_animation(set, sim_world);
        self.log(Step::SetAnimation, set, 0);
    }
    fn face(&mut self, sim_world: &mut crate::World) {
        let turn = self.host.turn_animation();
        self.log(Step::PhysicsAction, 1, 0);
        self.log(Step::Faces, 0, turn.is_none().into());
        if let Some(animation) = turn {
            self.log(Step::Animation, 0, animation);
            if animation != TURNING_ANIMATION {
                self.set_animation(TURNING_ANIMATION, sim_world);
            }
        }
        self.drop_path(PathEnd::Turn);
    }
    fn fire(&mut self, source: ShotSource, sim_world: &mut crate::World) {
        let (set, sound) = self.host.shot_frames(source);
        self.log(Step::PhysicsAction, 1, 0);
        match source {
            ShotSource::Unit => self.log(Step::AttackFrameSet, 0, set),
            ShotSource::Ground { over_walls: true } => {
                self.log(Step::FiringHigh, 0, (set == HIGH_FIRING_ANIMATION).into())
            }
            ShotSource::Ground { over_walls: false } => {}
        }
        self.log(Step::SoundFrame, set, sound);
        self.set_animation(set, sim_world);
        let frame = self.host.fire_or_reload(sound, self.rec.reload_time, sim_world);
        self.log(Step::Frame, 0, frame);
        if sound == frame {
            self.log(Step::FireShot, 0, 0);
        } else {
            self.log(Step::ReloadTimer, self.rec.reload_time, 0);
        }
        self.drop_path(PathEnd::Attack);
    }
}
#[derive(Clone, Copy)]
pub(super) enum StepAction {
    None,
    Retarget,
    Face,
    FaceGround,
    Fire(ShotSource),
}

impl StepAction {
    pub(super) fn select(kind: CombatGoal, record: &EeCombatStepIn) -> Self {
        match (kind, Command::from_id(record.command)) {
            (CombatGoal::AttackUnit, Some(Command::kActionChangeTargetForSpecialEnemy)) => Self::Retarget,
            (CombatGoal::AttackUnit, Some(Command::kActionFaceEnemyUnit))
            | (CombatGoal::Heal, Some(Command::kActionTurnToFaceHealee)) => Self::Face,
            (CombatGoal::AttackUnit, Some(Command::kActionAttackEnemyUnit)) => Self::Fire(ShotSource::Unit),
            (CombatGoal::AttackGround, Some(Command::kActionFaceLocation)) => Self::FaceGround,
            (CombatGoal::AttackGround, Some(Command::kActionAttackEnemyUnit | Command::kActionAttackLocation)) => {
                Self::Fire(ShotSource::Ground { over_walls: record.fire_over_walls != 0 })
            }
            _ => Self::None,
        }
    }

    /// The command and the animation at the instant physics stops must
    /// refer to the same unit. No animation or model callback runs here.
    pub(super) fn stop(self, step: &mut crate::units::step::UnitStep<'_>) -> i32 {
        if !matches!(self, Self::Face | Self::Fire(_)) {
            return 0;
        }
        step.key.and_then(|id| step.world.units_mut().get_mut(id)).map_or(0, |u| {
            u.complex.mCurrentPhysicsAction = 1;
            u.complex.mAnimation as i32
        })
    }
}

pub(super) fn step(
    action: StepAction,
    rec: &mut EeCombatStepIn,
    host: &mut impl Actions,
    sim_world: &mut crate::World,
) {
    let mut p = Plan { rec, host };
    match action {
        StepAction::Retarget => {
            p.host.retarget_gate(sim_world);
            p.log(Step::RetargetGate, 0, 0);
        }
        StepAction::Face => p.face(sim_world),
        StepAction::Fire(source) => p.fire(source, sim_world),
        StepAction::FaceGround => p.drop_path(PathEnd::FaceGround),
        StepAction::None => {}
    }
}

#[cfg(test)]
#[path = "goals_tests.rs"]
mod logic_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_encoded_lengths_match_the_captures() {
        // every field 4 bytes, no padding (ee/EECombatFormulas.h's capture writes the bytes)
        assert_eq!(<EeCombatRead as crate::combat::capture::Plain>::WIRE_SIZE, 8);
        assert_eq!(<EeCombatConditionIn as crate::combat::capture::Plain>::WIRE_SIZE, 39 * 4 + 4 * 8);
        assert_eq!(<EeCombatConditionOut as crate::combat::capture::Plain>::WIRE_SIZE, 8);
        assert_eq!(<EeCombatStepOp as crate::combat::capture::Plain>::WIRE_SIZE, 12);
        assert_eq!(<EeCombatStepIn as crate::combat::capture::Plain>::WIRE_SIZE, 7 * 4 + 12 * 12);
    }
}

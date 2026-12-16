//! The trigger host's compound answers over their C++ statements (the units' lane, round 8; were EEUnitAI.cpp
//! `ee_units_cls_cond_host`'s multi-statement cases and `EEUnitClass::AttackNearby`): the behaviour flags, the drop
//! location, the response range, the owner, the off-map tests, the obstacle wait, the herd, `AttackNearby`, the ground
//! height, the build queue, the attack goal's flags, the class members and the launch. The host processes
//! the queries in the original order.
//!
//! Determinism: the obstacle wait's `UMFloatToLong` is `lrintf` over the original's `float` products; the random
//! draw is the host's one `GetRandom(0.75f, 1.25f)`.

use crate::units::cls_condition::{MapCheck, Member, Owner};
use ee_base::math::um::{floor, floor_unsigned, lrintf};

impl super::step::UnitStep<'_> {
    /// NoticeForeignUnit is one ownership check followed by the observer's combat-state change.
    /// Re-resolve both unit owners after the search and leave existing combat states alone.
    pub(super) fn notice_foreign(self, target: u64) {
        let player_for = |handle| {
            super::rec::player_handle_in(
                self.world,
                super::rec::unit_in(self.world, handle).and_then(|u| u.rts.mPlayer),
            )
        };
        let observer = player_for(self.handle);
        let other = player_for(target);
        if self.world.player_by_handle(other).is_some_and(|p| p.raw_id() != 0) {
            super::player::with_player_mut_in(self.world, super::player::PlayerLookup::SlotOf(observer), |player| {
                if player.saved.mCombatState == 0 {
                    player.saved.mCombatState = 1;
                }
            });
        }
    }
}

const UNIT_AI_WAIT_SCALE: i32 = 4000;

/// `kUnitAINoHeading`
const NO_HEADING: f32 = -10000.0;
/// `kUnitAIShortWaitFactor`, `kUnitAILongWaitFactor`
const SHORT_WAIT: f32 = 0.5;
const LONG_WAIT: f32 = 1.5;
const GOAL_LOCATION: u8 = 1;
const GOAL_ATTACK_UNIT: u8 = 2;
const GOAL_BUILD_REPAIR: u8 = 4;
const GOAL_PATROL: u8 = 9;
const GOAL_EXPLORE: u8 = 10;
const CATEGORY_LAND_CITIZEN: u32 = 6;
const CATEGORY_NAVAL_CITIZEN: u32 = 0x16;
const CATEGORY_BUILDING_PRIEST: u32 = 0x1e;
const ACTION_MOVE_TO_REPAIR_SITE: i32 = 8017;

/// Keep the goal identity across the random draw. Its observer may change the
/// unit, its class or the goal, so read motion and goal kind afterwards.
struct ObstacleWait {
    goal: Option<crate::ids::GoalId>,
    stream: std::sync::Arc<ee_base::random::RandomStream>,
}
impl ObstacleWait {
    fn read(world: &crate::World, unit: u64) -> Option<Self> {
        let record = super::rec::unit_in(world, unit);
        if record.is_some_and(|u| u.complex.mBlockingUnit.is_some()) {
            return None;
        }
        Some(Self { goal: record.and_then(|u| u.complex.mActiveGoal), stream: world.shared.random.clone() })
    }

    fn finish(self, owner: &dyn crate::world::game_hooks::GameWorld, unit: u64) -> bool {
        let random = self.stream.generate() * (1.25 - 0.75) + 0.75;
        super::step::UnitStep::for_owner(owner, unit, |step| step.finish_obstacle_wait(self.goal, random))
    }
}

#[cfg(not(test))]
#[derive(Clone, Copy)]
struct ReadWait;
#[cfg(not(test))]
impl super::cu_records::RecordQuery for ReadWait {
    type Value = Option<ObstacleWait>;
    fn resolve(self, world: &crate::World, unit: u64) -> Self::Value {
        ObstacleWait::read(world, unit)
    }
}

/// Current motion sampled after the wait draw, before any collision count reset.
#[derive(Default, Clone, Copy)]
pub struct Motion {
    pub melee: bool,
    pub category: u32,
    pub velocity: f32,
    pub collisions: f32,
}

/// The player flags and response range belong to the same owner. A computer
/// handle without a loaded brain has range zero, not the default AI range.
#[derive(Default, Clone, Copy)]
pub struct OwnerState {
    pub flags: Owner,
    pub range: f32,
}

impl OwnerState {
    pub(super) fn read(world: &crate::World, unit: u64) -> Self {
        let Some(id) = crate::units::rec::unit_in(world, unit).and_then(|u| u.rts.mPlayer) else {
            return Self::default();
        };
        let Some(player) = world.player_by_handle(world.player_handle(id)) else { return Self::default() };
        let flags = Owner {
            computer: !player.objects.mComputerPlayer.is_null(),
            human: !player.objects.mHumanPlayer.is_null(),
        };
        Self { flags, range: player.computer().map_or(0., |c| c.fields.mMaxAttackResponseRange) }
    }
}

#[cfg(not(test))]
#[derive(Clone, Copy)]
pub(super) struct ReadOwner {
    pub response: bool,
}
#[cfg(not(test))]
impl crate::units::cu_records::RecordQuery for ReadOwner {
    type Value = OwnerState;
    fn resolve(self, world: &crate::World, unit: u64) -> OwnerState {
        let mut owner = OwnerState::read(world, unit);
        if self.response && !owner.flags.computer {
            owner.range = world.data.cp_behavior(48).mFloatValue;
        }
        owner
    }
}

/// This decision precedes the target search, which may change the unit or its
/// class. The search timer is reset separately, after the callbacks.
#[derive(Debug, PartialEq)]
pub struct NearbySearch {
    kind: u8,
    contact: Option<[f32; 3]>,
}

trait SearchInput {
    fn kind(&mut self) -> u8;
    fn forced_move(&mut self) -> bool;
    fn timer(&mut self) -> i32;
    fn heading(&mut self) -> f32;
    fn returns_to_contact(&mut self) -> bool;
    fn suppress_contact(&mut self) -> bool;
    fn location(&mut self) -> [f32; 3];

    fn plan(&mut self) -> Option<NearbySearch> {
        let kind = self.kind();
        let attack_move = kind == GOAL_LOCATION && !self.forced_move();
        if self.timer() > 0 && !attack_move {
            return None;
        }
        let contact = (self.heading() != NO_HEADING && self.returns_to_contact() && !self.suppress_contact())
            .then(|| self.location());
        Some(NearbySearch { kind, contact })
    }
}

struct LiveSearch<'a> {
    world: &'a crate::World,
    unit: Option<&'a crate::world::Unit>,
    goal: Option<&'a crate::world::goal::Goal>,
}

impl SearchInput for LiveSearch<'_> {
    fn kind(&mut self) -> u8 {
        self.goal.map_or(0, |g| g.kind)
    }
    fn forced_move(&mut self) -> bool {
        matches!(self.goal.map(|g| &g.state), Some(crate::world::goal::GoalKind::Location(l)) if l.forced_move)
    }
    fn timer(&mut self) -> i32 {
        self.unit.map_or(0, |u| u.complex.mTargetSearchTimer)
    }
    fn heading(&mut self) -> f32 {
        self.unit.map_or(0., |u| u.complex.mInitialContactHeading)
    }
    fn returns_to_contact(&mut self) -> bool {
        crate::world::unit_fields::behavior_fields(self.world, self.unit.and_then(|u| u.complex.mBehavior))
            .is_some_and(|b| b.mReturnsToInitialContactLocation)
    }
    fn suppress_contact(&mut self) -> bool {
        self.goal.is_some_and(|g| g.b1c)
    }
    fn location(&mut self) -> [f32; 3] {
        let p = self.unit.map(|u| u.complex.mInitialContactLocation).unwrap_or_default();
        [p.x, p.y, p.z]
    }
}

impl super::cls_condition::NearbyRequest {
    /// Resolve behavior, queue and search state for one arena generation.
    /// Spotted enemies skip the targeting check even when no behavior exists.
    pub(super) fn plan(self, world: &crate::World, unit: Option<&crate::world::Unit>) -> Option<NearbySearch> {
        if self.check_targeting && !super::cls_condition::OrderRule::Target.read(world, unit) {
            return None;
        }
        LiveSearch { world, unit, goal: world.goals().get_raw(self.goal) }.plan()
    }
}

/// Re-read both actors after the search, before conversion can call back.
pub enum TargetDecision {
    Ignore,
    Attack,
    Convert(u64),
}

trait TargetInput {
    /// Current goal kind and forced flag after the target search.
    fn current_goal(&mut self, unit: u64) -> Option<(u8, bool)>;
    fn is_land_building(&mut self, target: u64) -> bool;
    fn attack_of(&mut self, target: u64) -> f32;
    fn category(&mut self, unit: u64) -> u32;
    fn as_complex(&mut self, target: u64) -> u64;

    fn decide(&mut self, unit: u64, target: u64) -> TargetDecision {
        if self.current_goal(unit) == Some((GOAL_ATTACK_UNIT, false))
            && self.is_land_building(target)
            && self.attack_of(target) == 0.0
        {
            return TargetDecision::Ignore;
        }
        if self.category(unit) == CATEGORY_BUILDING_PRIEST {
            let other = self.as_complex(target);
            if other != 0 {
                return TargetDecision::Convert(other);
            }
        }
        TargetDecision::Attack
    }
}

#[cfg(not(test))]
impl TargetInput for &crate::World {
    fn current_goal(&mut self, unit: u64) -> Option<(u8, bool)> {
        let id = crate::units::rec::unit_in(self, unit)?.complex.mGoalState?;
        let goal = self.goals().get_raw(id.to_raw())?;
        Some((goal.kind, goal.b1c))
    }
    fn is_land_building(&mut self, target: u64) -> bool {
        crate::units::rec::unit_and_class_in(self, target)
            .and_then(|(_, c)| c)
            .is_some_and(|c| crate::units::cls_dispatch::is_land_building(c.fields.mCategory as usize))
    }
    fn attack_of(&mut self, target: u64) -> f32 {
        use crate::units::cu_records::RecordQuery;
        crate::units::cu_records::FloatField::Attack.resolve(self, target)
    }
    fn category(&mut self, unit: u64) -> u32 {
        crate::units::rec::unit_and_class_in(self, unit).and_then(|(_, c)| c).map_or(0, |c| c.fields.mCategory)
    }
    fn as_complex(&mut self, target: u64) -> u64 {
        if crate::units::cu_fwd_view::is_complex_in(self, target) {
            target
        } else {
            0
        }
    }
}

#[cfg(not(test))]
#[derive(Clone, Copy)]
pub(super) struct NearbyTarget(pub u64);
#[cfg(not(test))]
impl crate::units::cu_records::RecordQuery for NearbyTarget {
    type Value = TargetDecision;
    fn resolve(self, mut world: &crate::World, unit: u64) -> TargetDecision {
        world.decide(unit, self.0)
    }
}

/// Simulation queries and commands used by unit AI conditions, in decision order.
pub trait UaiHost {
    /// Conversion result and shield status, if checked, for this target only.
    fn conversion(&mut self, priest: u64, target: u64) -> (bool, Option<bool>);
    fn find_target_near(&mut self, unit: u64, x: i32, y: i32, radius: f32) -> u64;
    fn find_nearby_target(&mut self, unit: u64) -> u64;
    fn target_decision(&mut self, unit: u64, target: u64) -> TargetDecision;
    fn new_attack(&mut self, unit: u64, target: u64) -> u64;
    fn set_goal(&mut self, unit: u64, goal: u64, keep: bool);
    fn notice_foreign(&mut self, unit: u64, target: u64);
    fn restart_search(&mut self, unit: u64);
    fn find_drop(&mut self, unit: u64, point: &mut [f32; 3]) -> u64;
    fn owner_state(&mut self, unit: u64, response: bool) -> OwnerState;
    fn valid_tile(&mut self, x: u32, y: u32) -> bool;
    fn in_space(&mut self, unit: u64) -> bool;
    fn stray(&mut self, unit: u64) -> bool;

    fn ground_point(&mut self, point: [f32; 3]) -> f32;
    fn has_queued_build(&mut self, unit: u64) -> bool;
    fn pop_build_target(&mut self, unit: u64) -> u64;
    fn new_build_repair(&mut self, unit: u64, site: u64) -> u64;
    fn start_action(&mut self, unit: u64, action: i32);
    fn select_to_release(&mut self, unit: u64, class: u64) -> bool;
    fn erupt_volcano(&mut self, unit: u64, class: u64) -> bool;
    fn has_sunk(&mut self, unit: u64, class: u64) -> bool;
    fn enemies_near(&mut self, unit: u64, class: u64) -> bool;
    fn passer_near(&mut self, unit: u64, class: u64) -> bool;
    /// unit `a`'s location (`mPhysicalModel.GetLocation()`'s x, y, z)
    fn uai_location(&mut self, unit: u64) -> [f32; 3];
}

/// `EEUnitClass::AttackNearby(unit, goal)`: when the search timer ran out or the unit attack-moves, a target near
/// the initial contact or seen, an attack goal on it (ahead of a move, patrol or explore goal); the search timer
/// restarted. Returns whether it gave the goal.
pub(super) fn attack_nearby<H: UaiHost + ?Sized>(
    h: &mut H,
    unit: u64,
    goal: u64,
    search: Option<NearbySearch>,
) -> bool {
    let mut result = false;
    if let Some(NearbySearch { kind, contact }) = search {
        let target = if let Some([x, y, _]) = contact {
            h.find_target_near(unit, floor(x), floor(y), 1.0)
        } else {
            h.find_nearby_target(unit)
        };
        if target != 0 {
            let attack = match h.target_decision(unit, target) {
                TargetDecision::Ignore => false,
                TargetDecision::Attack => true,
                TargetDecision::Convert(other) => {
                    let (allowed, shielded) = h.conversion(unit, other);
                    allowed && shielded != Some(true)
                }
            };
            if attack {
                let new_goal = h.new_attack(unit, target);
                let keep = goal != 0 && matches!(kind, GOAL_LOCATION | GOAL_PATROL | GOAL_EXPLORE);
                h.set_goal(unit, new_goal, keep);
                result = true;
                h.notice_foreign(unit, target);
            }
        }
        h.restart_search(unit);
    }
    result
}

/// Blocked, or the collision count past a random wait (shorter for a melee attacker,
/// longer for a citizen going to build); the count cleared when it is.
#[cfg(not(test))]
pub(super) fn obstacle(owner: &dyn crate::world::game_hooks::GameWorld, unit: u64) -> bool {
    use super::cu_records::RecordQuery;
    ReadWait.live_in(owner, unit).is_none_or(|wait| wait.finish(owner, unit))
}

impl super::step::UnitStep<'_> {
    fn finish_obstacle_wait(self, goal: Option<crate::ids::GoalId>, random: f32) -> bool {
        let Some(key) = self.key else { return false };
        let Some(u) = self.world.units().get(key) else { return false };
        let cls = u.unit.mUnitClass.and_then(|id| self.world.class(id));
        let motion = Motion {
            melee: cls.is_some_and(|c| c.fields.mIsMelee),
            category: cls.map_or(0, |c| c.fields.mCategory),
            velocity: u.complex.mVelocity,
            collisions: u.complex.mCollisionResolutionCount,
        };
        let kind = goal.and_then(|g| self.world.goals().get(g)).map_or(0, |g| g.kind);
        if !motion.wait_expired(kind, random) {
            return false;
        }
        self.world.units_mut().get_mut(key).unwrap().complex.mCollisionResolutionCount = 0.;
        true
    }
}

impl Motion {
    pub(super) fn wait_expired(self, kind: u8, random: f32) -> bool {
        let scale = UNIT_AI_WAIT_SCALE;
        let mut wait = lrintf(random * scale as f32) as u32;
        if self.melee && self.velocity > 0.0 && kind == GOAL_ATTACK_UNIT {
            wait = lrintf(wait as f32 * SHORT_WAIT) as u32;
        } else if matches!(self.category, CATEGORY_LAND_CITIZEN | CATEGORY_NAVAL_CITIZEN)
            && self.velocity > 0.0
            && kind == GOAL_BUILD_REPAIR
        {
            wait = lrintf(wait as f32 * LONG_WAIT) as u32;
        }

        // The original only waits while the counter is <= the threshold.
        self.collisions.partial_cmp(&(wait as f32)).is_none_or(|order| order.is_gt())
    }
}

/// Resolve the queue, exiting passenger and traffic controller from the same
/// airport. Removing a stale plane can release holders and must run afterwards.
#[derive(Debug, PartialEq)]
enum Departure {
    Ready(bool),
    Remove { controller: crate::ids::AtcId, plane: u64 },
}

impl super::step::UnitStep<'_> {
    fn departure(self, clearance: bool) -> Departure {
        use super::{atc, cu_records::passenger, eu_more::record::UnitEdit, player_units::UnitQuery, rec};
        let world = self.world;
        let unit = self.handle;
        let Some((airport, class)) = rec::unit_and_class_in(world, unit) else {
            return Departure::Ready(!clearance);
        };
        let exiting = airport.complex.mExitingUnitID;
        if !clearance {
            let queued = class
                .and_then(|c| atc::controller(world, airport, i64::from(c.fields.mAirTrafficType)))
                .is_some_and(|id| world.atcs().get(id).expect("live AtcId").queue_length(unit) != 0);
            return Departure::Ready(!queued || exiting == -1);
        }
        if exiting == -1 {
            return Departure::Ready(false);
        }
        let id = exiting as u32;
        let cargo = passenger(world.units(), airport, i64::from(id)).map_or(0, |(_, h)| h);
        if cargo != 0 {
            return Departure::Ready(rec::unit_in(world, cargo).is_some_and(|u| u.complex.mIsClearanceGranted));
        }
        UnitEdit::ExitingUnit(-1).apply_in(world, unit);
        let target = UnitQuery::WorldId(id).resolve(world).unwrap_or_default();
        let plane = rec::complex_handle_in(world, target);
        if plane != 0 {
            if let Some((airport, Some(class))) = rec::unit_and_class_in(world, unit) {
                if let Some(controller) = atc::controller(world, airport, i64::from(class.fields.mAirTrafficType)) {
                    return Departure::Remove { controller, plane };
                }
            }
        }
        Departure::Ready(false)
    }
}

#[cfg(not(test))]
pub(super) fn launch(h: &mut super::cls_host::ClsGame<'_>, unit: u64, clearance: bool) -> bool {
    use super::cu_fwd_view::p;
    match super::step::UnitStep::for_owner(h.owner, unit, |step| step.departure(clearance)) {
        Departure::Ready(ready) => ready,
        Departure::Remove { controller, plane } => {
            super::atc::host_remove_plane(h.owner, controller, p(unit), p(plane));
            false
        }
    }
}

pub(super) fn drop_location<H: UaiHost + ?Sized>(h: &mut H, unit: u64) -> (u64, [f32; 3]) {
    let mut point = [0.0; 3];
    let target = h.find_drop(unit, &mut point);
    (target, point)
}

pub(super) fn response_range<H: UaiHost + ?Sized>(h: &mut H, unit: u64) -> f32 {
    h.owner_state(unit, true).range
}

pub(super) fn owner<H: UaiHost + ?Sized>(h: &mut H, unit: u64) -> Owner {
    h.owner_state(unit, false).flags
}

pub(super) fn map_test<H: UaiHost + ?Sized>(h: &mut H, unit: u64, test: MapCheck) -> bool {
    match test {
        MapCheck::Stray => h.stray(unit),
        MapCheck::Space => h.in_space(unit),
        MapCheck::OffMap => {
            let [x, y, _] = h.uai_location(unit);
            !h.valid_tile(floor_unsigned(x), floor_unsigned(y))
        }
    }
}

pub(super) fn start_next_build<H: UaiHost + ?Sized>(h: &mut H, unit: u64) -> bool {
    let site = h.pop_build_target(unit);
    if site == 0 {
        return false;
    }
    let goal = h.new_build_repair(unit, site);
    h.set_goal(unit, goal, false);
    h.start_action(unit, ACTION_MOVE_TO_REPAIR_SITE);
    true
}

pub(super) fn member<H: UaiHost + ?Sized>(h: &mut H, unit: u64, class: u64, member: Member) -> bool {
    match member {
        Member::SelectRelease => h.select_to_release(unit, class),
        Member::EruptVolcano => h.erupt_volcano(unit, class),
        Member::HasSunk => h.has_sunk(unit, class),
        Member::EnemiesNear => h.enemies_near(unit, class),
        Member::PasserNear => h.passer_near(unit, class),
    }
}

#[cfg(test)]
#[path = "uai_cond_tests.rs"]
mod tests;

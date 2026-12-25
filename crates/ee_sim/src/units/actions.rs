//! Unit action changes. The handlers preserve random draws and effect ordering. A callback
//! can restart this handler or change a linked unit, so no record borrow spans a call.

use crate::ids::ClassId;
use crate::unit_ids::EEUnitActionID;
use crate::unit_ids::EEUnitGoalKind;
use crate::unit_ids::{Domains, EEUnitCategory};
use crate::world::unit_fields::TurnOrder;
use ee_data::known;

#[cfg(not(test))]
type ActionHost<'a> = crate::units::unit_queries::ActionQueries<'a>;
#[cfg(test)]
type ActionHost<'a> = &'a mut tests::Mock;

/// The class behavior selected before any callbacks run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ActionSequence {
    Base,
    Land,
    Naval,
    SubmergedNaval,
    Spaceship,
    BasicPriest,
    Citizen,
    Building,
    BuildingPriest,
    Gate,
    MiningBuilding,
    Helicopter,
    HelicopterTransport,
    HelicopterPriest,
    AirAnimal,
    Landable,
    Airplane,
    PlanetSpaceship,
}

mod compound;
mod effects;
mod flight;
mod stores;
/// Stable capture tags for the action trace format.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub(crate) enum ActionNote {
    ReleaseHealEffect = 200,
    HerdAttackBack = 201,
    HerdUnitHit = 202,
    ContactCheckRange = 203,
    ContactFollow = 204,
    Attacked = 205,
    FleeAttacker = 206,
    SetPhysicsAction = 207,
    SetAnimation = 208,
    ReturnToContact = 209,
    SetTargetSearchTimer = 210,
    FleeAfterCalamity = 211,
    SetNextTriggerTime = 212,
    PauseAnimation = 213,
    RandomAnimationTime = 214,
    DropPath = 215,
    UpdateWaterState = 216,
    UnitGoalDone = 217,
    ClearGoals = 218,
    ClearHeading = 219,
    CancelPaths = 220,
    SetRotting = 221,
    NextPartAction = 222,
    UnitDied = 223,
    GoalStep = 224,
    Deselect = 225,
    CloakChain = 226,
    OpaqueChain = 227,
    Kill = 228,
    KillUnitAndParts = 229,
    StartIdle = 230,
    PathToGoal = 231,
    MoveToTileCentre = 232,
    Flee = 233,
    NextWaypoint = 234,
    FindSafeLocation = 235,
    ClearArrived = 236,
    FaceYaw = 237,
    FindPath = 238,
    Heal = 239,
    FindHealee = 240,
    SetHealGoal = 241,
    ResetHealSearch = 242,
    GoalStartTime = 243,
    CallParatroopPlane = 244,
    PlaceTrackDecal = 245,
    DeathEffect = 246,
    DeathSound = 247,
    Stop = 248,
    ReleaseConversionEffect = 249,
    HideConversionEffects = 250,
    SetConversionStart = 251,
    SetWorkTimer = 252,
    FindStorageGoal = 253,
    SetResourceAmount = 254,
    SetProductionTime = 255,
    ClearShiftQueued = 256,
    RetargetNearestBuilding = 257,
    SetExitingUnit = 258,
    QueueTakeoff = 259,
    ReleaseUnit = 260,
    GateSound = 261,
    GatePartsAction = 262,
    SetPhysicsOrder = 263,
    ClearF220 = 264,
    HeightHere = 265,
    HeightAtNextWaypoint = 266,
    UnitNextWaypoint = 267,
    ReturnToAirport = 268,
    SetFlightTimeStats = 269,
    SetAmmunition = 270,
    DeathRoll = 271,
    HelicopterPath = 272,
    AirAnimalPath = 273,
    LandablePath = 274,
    CircleSide = 275,
    HoldingPattern = 276,
    FlyOffMap = 277,
    ApproachCarrier = 278,
    BoardCarrier = 279,
    TakeOffFromCarrier = 280,
    FlyCheckPath = 281,
    FindNearestAirport = 282,
    SetHomeBaseFound = 283,
    StartAction = 284,
    ClassActionChanged = 285,
    ApproachLanding = 286,
    SecondaryTarget = 287,
    Takeoff = 288,
    QueueLanding = 289,
    SetCommandable = 290,
    BomberGroundGoal = 291,
    MakeCommandable = 292,
    InitialAttackHeight = 293,
    ContactHere = 294,
}

// the original's constants (ee/EEUnitAction.h, ee/EEUnitGoal.h, ee/EEUnitClassIDs.h)

struct ActionReads<'a> {
    host: ActionHost<'a>,
    #[cfg(not(test))]
    owner: &'a dyn crate::world::game_hooks::GameWorld,
    #[cfg(not(test))]
    session: &'a crate::world::game_hooks::SharedWorld,
    #[cfg(not(test))]
    capture: bool,
}

impl ActionReads<'_> {
    fn random(&mut self, sim_world: &mut crate::World) -> Option<f32> {
        #[cfg(not(test))]
        {
            self.owner.draw_after_delivery(self.session, sim_world)
        }
        #[cfg(test)]
        {
            Some(self.host.random())
        }
    }

    fn queue_previous_goal(&mut self, sim_world: &crate::World) -> bool {
        matches!(
            self.goal(sim_world),
            Some(EEUnitGoalKind::kGoalPatrol | EEUnitGoalKind::kGoalLocation | EEUnitGoalKind::kGoalExplore)
        )
    }
}

/// A callback may have changed the unit, so nothing read here is kept across one.
struct ActionInput<'w> {
    host: super::unit_queries::Target<'w>,
}

impl<'w> ActionInput<'w> {
    fn live(&self) -> Option<(crate::world::UnitView<'w>, crate::world::ClassView<'w>)> {
        let unit = self.host.view().filter(|u| u.is_complex())?;
        let class = unit.class_in(self.host.world)?;
        Some((unit, class))
    }
    fn command(&self) -> EEUnitActionID {
        self.live().map_or(EEUnitActionID::kActionInvalid, |(u, _)| u.command_type())
    }
    fn category(&self) -> Option<EEUnitCategory> {
        self.live().map(|(_, c)| c.category())
    }
    fn domains(&self) -> Domains {
        self.live().map_or(Domains::NONE, |(_, c)| c.domains())
    }
    fn resource_amount(&self) -> i32 {
        self.live().map_or(0, |(u, _)| u.unit_fields().resource_amount)
    }
    fn carrying(&self) -> bool {
        self.category() == Some(EEUnitCategory::kUnitCategoryLandCitizen)
            && self.resource_amount() > 0
            && self.live().is_none_or(|(_, c)| c.unit_class().fields.resource_amount == 0)
    }
    fn keep_orders(&self) -> bool {
        if !matches!(
            self.category(),
            Some(EEUnitCategory::kUnitCategoryLandCitizen | EEUnitCategory::kUnitCategoryNavalCitizen)
        ) {
            return false;
        }
        let loaded = self.live().is_some_and(|(u, _)| u.complex_fields().container.is_some());
        loaded && self.host.unit().and_then(|u| u.owned_goal_queue(0)).is_some_and(|q| q.len() > 1)
    }
    fn stats(&self) -> Option<&'w crate::world::stats_fields::EeUnitsUnitClassUpgradeFields> {
        let (unit, _) = self.live()?;
        Some(&unit.stats()?.upgrade().fields)
    }
    fn read_fire_over_walls(&self) -> bool {
        self.stats().is_some_and(|s| s.can_fire_over_walls)
    }
    fn mining_timer(&self) -> Option<i32> {
        (self.command() == EEUnitActionID::kActionGatherResource).then(|| self.stats().map_or(0, |s| s.gather_times[2]))
    }
    fn read_goal(&self) -> Option<EEUnitGoalKind> {
        self.live()?.0.goal_in(self.host.world)?.0
    }
    /// Only a unit that is still there can lack a goal: one that is gone counts as one that has some goal.
    fn read_without_goal(&self) -> bool {
        self.live().is_some_and(|(u, _)| u.goal_id().is_none())
    }
    fn herd(&self) -> bool {
        self.live().is_some_and(|(u, _)| u.complex_fields().herd.is_some())
    }
    fn read_unit_type(&self) -> ClassId {
        self.live().map(|(_, c)| c.unit_type()).unwrap_or_default()
    }
}

#[cfg(not(test))]
impl ActionReads<'_> {
    fn current<R>(&self, read: impl FnOnce(&ActionInput<'_>) -> R, sim_world: &crate::World) -> R {
        self.host.inspect_target(|actor| read(&ActionInput { host: actor }), sim_world)
    }
    fn command(&self, sim_world: &crate::World) -> EEUnitActionID {
        self.current(|input| input.command(), sim_world)
    }
    fn goal(&self, sim_world: &crate::World) -> Option<EEUnitGoalKind> {
        self.current(|input| input.read_goal(), sim_world)
    }
    fn without_goal(&self, sim_world: &crate::World) -> bool {
        self.current(|input| input.read_without_goal(), sim_world)
    }
    fn resource_amount(&self, sim_world: &crate::World) -> i32 {
        self.current(|input| input.resource_amount(), sim_world)
    }
    fn herd(&self, sim_world: &crate::World) -> bool {
        self.current(|input| input.herd(), sim_world)
    }
    fn unit_type(&self, sim_world: &crate::World) -> ClassId {
        self.current(|input| input.read_unit_type(), sim_world)
    }
    fn fire_over_walls(&self, sim_world: &crate::World) -> bool {
        self.current(|input| input.read_fire_over_walls(), sim_world)
    }
    fn keep_orders(&self, sim_world: &crate::World) -> bool {
        self.current(|input| input.keep_orders(), sim_world)
    }
    fn mining_timer(&self, sim_world: &crate::World) -> Option<i32> {
        self.current(|input| input.mining_timer(), sim_world)
    }
}

#[cfg(test)]
impl ActionReads<'_> {
    fn current<R>(&mut self, read: impl FnOnce(&mut Self) -> R, _sim_world: &mut crate::World) -> R {
        read(self)
    }
    fn domains(&mut self) -> Domains {
        self.host.domains()
    }
    fn category(&mut self) -> Option<EEUnitCategory> {
        self.host.category()
    }
    fn resource_amount(&mut self, _sim_world: &mut crate::World) -> i32 {
        self.host.resource_amount()
    }
    fn container(&mut self) -> bool {
        self.host.container()
    }
    fn herd(&mut self, _sim_world: &mut crate::World) -> bool {
        self.host.herd()
    }
    fn unit_type(&mut self, _sim_world: &mut crate::World) -> ClassId {
        self.read_unit_type()
    }
    fn read_unit_type(&mut self) -> ClassId {
        self.host.unit_type()
    }
    fn keep_orders(&mut self, _sim_world: &mut crate::World) -> bool {
        matches!(
            self.category(),
            Some(EEUnitCategory::kUnitCategoryLandCitizen | EEUnitCategory::kUnitCategoryNavalCitizen)
        ) && self.container()
            && self.host.queued_goals()
    }
    fn fire_over_walls(&mut self, _sim_world: &mut crate::World) -> bool {
        self.read_fire_over_walls()
    }
    fn read_fire_over_walls(&mut self) -> bool {
        self.host.fire_over_walls()
    }
    fn mining_timer(&mut self, sim_world: &mut crate::World) -> Option<i32> {
        (self.command(sim_world) == EEUnitActionID::kActionGatherResource).then(|| self.host.gather_time_2())
    }
    fn command(&mut self, _sim_world: &mut crate::World) -> EEUnitActionID {
        self.host.command()
    }
    fn goal(&mut self, _sim_world: &crate::World) -> Option<EEUnitGoalKind> {
        self.host.goal_kind()
    }
    fn without_goal(&mut self, _sim_world: &crate::World) -> bool {
        self.read_without_goal()
    }
    fn read_without_goal(&mut self) -> bool {
        self.host.goal_kind().is_none()
    }
    /// a land citizen carrying resources of a class that carries none
    fn carrying(&mut self) -> bool {
        self.category() == Some(EEUnitCategory::kUnitCategoryLandCitizen)
            && self.host.resource_amount() > 0
            && self.host.class_resource_amount() == 0
    }
}

/// `EEUnitClass::ActionChanged`: the heal effect released, then the command's handling; the goal's start time
/// restarted unless the command is not handled (or the world is being cleared, or there is no goal).
fn base(u: &mut ActionReads<'_>, sim_world: &mut crate::World) {
    u.release_heal_effect(sim_world);
    match u.command(sim_world) {
        EEUnitActionID::kActionAnimalParentalVengance => {
            u.herd_attack_back(sim_world);
        }
        EEUnitActionID::kActionAnimalRetaliation => {
            if u.herd(sim_world) {
                u.herd_unit_hit(sim_world);
            }
        }
        EEUnitActionID::kActionCheckRange => {
            if u.host.no_heading(sim_world) {
                u.contact_check_range(sim_world);
            }
        }
        EEUnitActionID::kActionRetaliateAgainstAttacker => {
            u.attacked(sim_world);
        }
        EEUnitActionID::kActionRunFromAttacker => {
            u.flee_attacker(sim_world);
        }
        EEUnitActionID::kActionShouldIFollowEnemyUnit => {
            if u.host.no_heading(sim_world) {
                u.contact_follow(sim_world);
            }
        }
        EEUnitActionID::kActionWaitForReload => {
            if let Some(animation) = u.current(
                |input| {
                    (!input.domains().has(Domains::AIR)
                        && input.category() != Some(EEUnitCategory::kUnitCategoryPlanetSpaceship)
                        && input.host.outside_attack_animation())
                    .then(|| input.host.animation())
                },
                sim_world,
            ) {
                u.set_physics_action(3, sim_world);
                if animation != 0 {
                    u.animation(0, true, sim_world);
                }
            }
        }
        EEUnitActionID::kActionReturnToInitialContactLocation => {
            let queue = u.queue_previous_goal(sim_world);
            u.return_to_contact(queue, sim_world);
            u.set_target_search_timer(0, sim_world);
        }
        EEUnitActionID::kActionPostCalamityFlee => {
            u.flee_after_calamity(sim_world);
        }
        EEUnitActionID::kActionIdle => idle(u, sim_world),
        EEUnitActionID::kActionResourcesRotting => {
            u.set_physics_action(6, sim_world);
            if !u.host.is_wall(sim_world) {
                u.animation(5, false, sim_world);
            }
            u.set_rotting(0, sim_world);
            u.clear_goals(sim_world);
            u.next_part_action(EEUnitActionID::kActionResourcesRotting, sim_world);
        }
        EEUnitActionID::kActionDying => {
            u.unit_died(sim_world);
        }
        EEUnitActionID::kActionReacquireGoal => {
            if u.goal(sim_world) == Some(EEUnitGoalKind::kGoalLoadTransport) {
                u.goal_step(sim_world);
            }
        }
        EEUnitActionID::kActionUnitRotting => {
            u.deselect(sim_world);
            let time = u.host.rotting_time(sim_world);
            u.set_rotting(time, sim_world);
            u.next_part_action(EEUnitActionID::kActionUnitRotting, sim_world);
        }
        EEUnitActionID::kActionFadingOutInSpace => u.begin_space_fade(sim_world),
        EEUnitActionID::kActionKillSilently => {
            u.kill(false, sim_world);
        }
        EEUnitActionID::kActionKill => {
            u.kill(true, sim_world);
        }
        EEUnitActionID::kActionResourcesDepleting => {
            u.set_physics_action(3, sim_world);
        }
        EEUnitActionID::kActionDead => u.mark_dead(sim_world),
        EEUnitActionID::kActionPrepareToMove => {
            if u.host.path_attempts_exceeded(sim_world) {
                u.start_idle(sim_world);
            } else {
                u.path_to_goal(sim_world);
            }
        }
        EEUnitActionID::kActionMoveToValidMapLocation => {
            u.move_to_tile_centre(sim_world);
        }
        EEUnitActionID::kActionGetNextAutoWaypoint => {
            u.clear_goals(sim_world);
        }
        EEUnitActionID::kActionGetNextPatrolPoint => {
            u.clear_heading(sim_world);
            if u.goal(sim_world) == Some(EEUnitGoalKind::kGoalPatrol) {
                u.goal_step(sim_world);
            }
        }
        EEUnitActionID::kActionFleeDanger => {
            u.flee(sim_world);
        }
        EEUnitActionID::kActionGetNextMoveWaypoint => {
            u.next_waypoint(sim_world);
        }
        EEUnitActionID::kActionFindSafeLocation => {
            u.find_safe_location(sim_world);
        }
        EEUnitActionID::kActionAdvance => {
            u.begin_advance(sim_world);
            if u.current(|input| input.carrying() || input.host.swimming(), sim_world) {
                u.animation(2, false, sim_world);
            } else {
                u.animation(0xd, false, sim_world);
            }
        }
        EEUnitActionID::kActionTurnToUnitFacing => {
            if !(u.goal(sim_world) == Some(EEUnitGoalKind::kGoalLocation) && u.face_yaw(sim_world)) {
                u.set_physics_action(5, sim_world);
                let animation = u.current(
                    |input| {
                        if (input.carrying() && input.host.animation() != 2) || input.host.swimming() {
                            Some(2)
                        } else {
                            (input.host.animation() != 0xd).then_some(0xd)
                        }
                    },
                    sim_world,
                );
                if let Some(animation) = animation {
                    u.animation(animation, false, sim_world);
                }
            }
        }
        EEUnitActionID::kActionRepathAroundObstacle => {
            u.find_path(sim_world);
        }
        EEUnitActionID::kActionHealUnit => {
            u.heal(sim_world);
        }
        EEUnitActionID::kActionLookForHealee => {
            // the goal as it was before the search
            let queue = u.queue_previous_goal(sim_world);
            if let Some(healee) = u.find_healee(sim_world) {
                u.set_heal_goal(healee, queue, sim_world);
            }
            u.reset_heal_search(sim_world);
        }
        EEUnitActionID::kActionAttackEnemyUnit
        | EEUnitActionID::kActionAttackLocation
        | EEUnitActionID::kActionFaceEnemyUnit
        | EEUnitActionID::kActionCastCalamity
        | EEUnitActionID::kActionFaceLocation
        | EEUnitActionID::kActionPrepareToCastCalamity
        | EEUnitActionID::kActionCalamityPreCast
        | EEUnitActionID::kActionChangeTargetForSpecialEnemy
        | EEUnitActionID::kActionInsufficientResources
        | EEUnitActionID::kActionChangeTargetForSpecialRepair
        | EEUnitActionID::kActionReacquireEnemyUnit
        | EEUnitActionID::kActionFindUnexploredArea
        | EEUnitActionID::kActionLoadIntoContainer
        | EEUnitActionID::kActionUnloadTransport
        | EEUnitActionID::kActionMoveToRendezvous
        | EEUnitActionID::kActionPickedUpLoadableUnits
        | EEUnitActionID::kActionGetContainerProgress
        | EEUnitActionID::kActionGetNextTransportWaypoint
        | EEUnitActionID::kActionBumpExtraLoadableUnits
        | EEUnitActionID::kActionGarrisonUpgrade
        | EEUnitActionID::kActionWaitForGarrisonCost
        | EEUnitActionID::kActionWaitForPassengers
        | EEUnitActionID::kActionWaitForTransport
        | EEUnitActionID::kActionCannotReachContainer
        | EEUnitActionID::kActionTurnToFaceHealee => {
            if !u.without_goal(sim_world) {
                u.goal_step(sim_world);
            }
        }
        EEUnitActionID::kActionSpecialLocation => {}
        _ => return,
    }
    if u.current(|input| !input.read_without_goal() && !input.host.world_clearing(), sim_world) {
        u.goal_start_time(sim_world);
    }
}

/// The idle command: physics action 3, no next trigger; a swimmer swims, a unit that may fight (no land building or
/// an armed one) not already idling idles in the stance 7 or (by a draw, unless it fires over walls) 8 with a random
/// hold; the path dropped, a ship's or spaceship's water state, the player told, the goals cleared (not a citizen's
/// queue in a container), no heading, the paths cancelled without a goal.
fn idle(u: &mut ActionReads<'_>, sim_world: &mut crate::World) {
    u.begin_idle(sim_world);
    enum Stance {
        Swim,
        Draw,
        Keep,
    }
    let stance = u.current(
        |input| {
            let state = input.host.animation();
            if input.host.swimming() {
                Stance::Swim
            } else if input.host.can_idle_armed() && state != 7 && (input.read_fire_over_walls() || state != 8) {
                Stance::Draw
            } else {
                Stance::Keep
            }
        },
        sim_world,
    );
    let hold = match stance {
        Stance::Swim => {
            u.animation(2, false, sim_world);
            None
        }
        Stance::Draw => {
            let Some(draw) = u.random(sim_world) else { return };
            if draw < 0.5 || u.fire_over_walls(sim_world) {
                u.animation(7, false, sim_world);
            } else {
                u.animation(8, false, sim_world);
            }
            let Some(hold) = u.random_animation_time(sim_world) else { return };
            Some(hold)
        }
        Stance::Keep => None,
    };
    u.finish_idle(hold, sim_world);
    if !u.keep_orders(sim_world) {
        u.clear_goals(sim_world);
    }
    u.clear_heading(sim_world);
    if u.without_goal(sim_world) {
        u.cancel_paths(sim_world);
    }
}

/// `EEUCLand::ActionChanged`: a radio man's special location calls the paratroop plane, a rotting body with a blood
/// stain leaves its decal; then the common handling.
fn land(u: &mut ActionReads<'_>, sim_world: &mut crate::World) {
    match u.command(sim_world) {
        EEUnitActionID::kActionSpecialLocation => {
            if u.unit_type(sim_world) == known::unit::INF10_RADIO_MAN {
                u.set_physics_action(1, sim_world);
                u.animation(0xb, false, sim_world);
                u.call_paratroop_plane(sim_world);
            }
        }
        EEUnitActionID::kActionResourcesRotting => {
            u.place_track_decal(sim_world);
        }
        _ => {}
    }
    base(u, sim_world);
}

/// A ship's death (`EEUCNaval`'s and `EEUCSubmergedNaval`'s): the death effect and sound, physics action 2, stopped,
/// the sinking animation, the path dropped. Any other command: the common handling.
fn ship(u: &mut ActionReads<'_>, sim_world: &mut crate::World) {
    if u.command(sim_world) != EEUnitActionID::kActionDying {
        base(u, sim_world);
        return;
    }
    u.sink(sim_world);
    u.animation(4, false, sim_world);
    u.drop_path(sim_world);
}

/// `EEUCSpaceship::ActionChanged`: idle as any unit, then the flying animation; dying: the sound, then the effect,
/// physics action 2, the flying animation, the path dropped; else the common handling.
fn spaceship(u: &mut ActionReads<'_>, sim_world: &mut crate::World) {
    match u.command(sim_world) {
        EEUnitActionID::kActionIdle => {
            base(u, sim_world);
            u.animation(0xd, false, sim_world);
        }
        EEUnitActionID::kActionDying => {
            u.dying_spaceship(sim_world);
            u.animation(0xd, false, sim_world);
            u.drop_path(sim_world);
        }
        _ => base(u, sim_world),
    }
}

/// `EEUCBasicPriest::ActionChanged`: the conversion's and heal's effects released and hidden; converting: physics
/// action 1, the search timer, the conversion animation, the start time and work timer when not started, the path
/// dropped; waiting to reload: physics action 3; else the common handling.
fn basic_priest(u: &mut ActionReads<'_>, sim_world: &mut crate::World) {
    u.release_conversion_effect(sim_world);
    u.release_heal_effect(sim_world);
    u.hide_conversion_effects(sim_world);
    match u.command(sim_world) {
        EEUnitActionID::kActionConvertEnemyUnit => {
            u.set_physics_action(1, sim_world);
            u.set_target_search_timer(0, sim_world);
            u.animation(9, false, sim_world);
            if let Some(now) = u.host.pending_conversion_time(sim_world) {
                if now != 0 {
                    u.set_conversion_start(now, sim_world);
                }
                u.set_work_timer(0, sim_world);
            }
            u.drop_path(sim_world);
        }
        EEUnitActionID::kActionWaitForReload => {
            u.set_physics_action(3, sim_world);
        }
        _ => base(u, sim_world),
    }
}

/// the helpers of the fourteenth round's overrides
impl ActionReads<'_> {
    /// a random side to circle (`gPhysics->GetRandom() < 0.5f`: order 0, else 1)
    fn random_side(&mut self, sim_world: &mut crate::World) -> bool {
        let Some(draw) = self.random(sim_world) else { return false };
        self.set_physics_order(super::cls_carrier::CircleSide::from_draw(draw).turn(), sim_world);
        true
    }
    /// a goal other than exploring dropped (`ClearGoals(0)`)
    fn drop_unless_exploring(&mut self, sim_world: &mut crate::World) {
        if !self.without_goal(sim_world) && self.goal(sim_world) != Some(EEUnitGoalKind::kGoalExplore) {
            self.clear_goals(sim_world);
        }
    }
}

/// `EEUCBasicCitizen::ActionChanged`: the work actions step the goal and end; the storage searches step it or, with
/// no goal and a load, look for a storage; the smart task steps a human's goal; rotting (with the blood stain's decal)
/// and dying empty the load, idling ends the production and the shift-queued build; then the common handling.
fn citizen(u: &mut ActionReads<'_>, sim_world: &mut crate::World) {
    let command = u.command(sim_world);
    match command {
        EEUnitActionID::kActionRepairBuilding
        | EEUnitActionID::kActionGatherResource
        | EEUnitActionID::kActionAddResourceToStorage
        | EEUnitActionID::kActionFindNewResource
        | EEUnitActionID::kActionWaitForBuildSiteToClear
        | EEUnitActionID::kActionConvertToLocationGoal
        | EEUnitActionID::kActionMoveToWaitingArea
        | EEUnitActionID::kActionNotifyWaitingCitizen
        | EEUnitActionID::kActionCheckForOpenPosition
        | EEUnitActionID::kActionWaitForOpenPosition
        | EEUnitActionID::kActionFindFarm
        | EEUnitActionID::kActionMoveToResource
        | EEUnitActionID::kActionMoveToStorage
        | EEUnitActionID::kActionMoveToRepairSite => {
            if !u.without_goal(sim_world) {
                u.goal_step(sim_world);
            }
            return;
        }
        EEUnitActionID::kActionFindNewStorage | EEUnitActionID::kActionFindStorage => {
            if !u.without_goal(sim_world) {
                u.goal_step(sim_world);
            } else if u.resource_amount(sim_world) > 0 {
                u.find_storage_goal(command == EEUnitActionID::kActionFindNewStorage, sim_world);
            }
            return;
        }
        EEUnitActionID::kActionTaskSmartCitizen => {
            if u.current(|input| !input.read_without_goal() && input.host.is_human(), sim_world) {
                u.goal_step(sim_world);
            }
            return;
        }
        EEUnitActionID::kActionResourcesRotting => {
            u.place_track_decal(sim_world);
            u.set_resource_amount(0, sim_world);
        }
        EEUnitActionID::kActionDying => {
            u.set_resource_amount(0, sim_world);
        }
        EEUnitActionID::kActionIdle => {
            u.set_production_time(0, sim_world);
            if u.host.build_queue_empty(sim_world) {
                u.clear_shift_queued(sim_world);
            }
        }
        _ => {}
    }
    base(u, sim_world);
}

/// `EEUCBuilding::ActionChanged`: the secondary target's retarget, no tracking, dying with the next part, rotting
/// empty, moving only for carriers, the airport's exits; then the common handling.
fn building(u: &mut ActionReads<'_>, sim_world: &mut crate::World) {
    match u.command(sim_world) {
        EEUnitActionID::kActionSearchForSecondaryTarget => {
            u.retarget_nearest_building(sim_world);
            return;
        }
        EEUnitActionID::kActionTrackEnemyUnit => return,
        EEUnitActionID::kActionDying => {
            u.set_resource_amount(0, sim_world);
            u.next_part_action(EEUnitActionID::kActionDying, sim_world);
        }
        EEUnitActionID::kActionResourcesRotting => {
            u.set_resource_amount(0, sim_world);
        }
        EEUnitActionID::kActionPrepareToMove => {
            if !u.current(
                |input| input.host.aircraft_carrier() || input.read_unit_type() == known::unit::SP15_SPACE_CARRIER,
                sim_world,
            ) {
                return;
            }
        }
        EEUnitActionID::kActionAirportOpen => {
            u.set_exiting_unit(-1, sim_world);
            return;
        }
        EEUnitActionID::kActionWaitForTakeoffClearance => {
            u.queue_takeoff(sim_world);
            return;
        }
        EEUnitActionID::kActionLaunchNextAirplane => {
            u.release_unit(sim_world);
            return;
        }
        _ => {}
    }
    base(u, sim_world);
}

/// `EEUCBuildingPriest::ActionChanged`: the building's actions as a building, the rest as a priest (its
/// `PriestVirtual74`, the basic priest's body).
fn building_priest(u: &mut ActionReads<'_>, sim_world: &mut crate::World) {
    match u.command(sim_world) {
        EEUnitActionID::kActionSearchForSecondaryTarget
        | EEUnitActionID::kActionTrackEnemyUnit
        | EEUnitActionID::kActionDying
        | EEUnitActionID::kActionResourcesRotting
        | EEUnitActionID::kActionPrepareToMove
        | EEUnitActionID::kActionAirportOpen
        | EEUnitActionID::kActionWaitForTakeoffClearance
        | EEUnitActionID::kActionLaunchNextAirplane => building(u, sim_world),
        _ => basic_priest(u, sim_world),
    }
}

/// `EEUCGate::ActionChanged`: the next two pieces open, close, open or close moving (with the gate's sound); else as
/// a building.
fn gate(u: &mut ActionReads<'_>, sim_world: &mut crate::World) {
    let action = match u.command(sim_world) {
        EEUnitActionID::kActionOpen => EEUnitActionID::kActionOpen,
        EEUnitActionID::kActionClosed => EEUnitActionID::kActionClosed,
        EEUnitActionID::kActionOpening => {
            u.gate_sound(sim_world);
            EEUnitActionID::kActionOpening
        }
        EEUnitActionID::kActionClosing => {
            u.gate_sound(sim_world);
            EEUnitActionID::kActionClosing
        }
        _ => {
            building(u, sim_world);
            return;
        }
    };
    u.gate_parts_action(action, sim_world);
}

/// `EEUCMiningBuilding::ActionChanged`: gathering starts the work timer at the stats' gather time 2; else as a
/// building.
fn mining_building(u: &mut ActionReads<'_>, sim_world: &mut crate::World) {
    if let Some(time) = u.mining_timer(sim_world) {
        u.set_work_timer(time, sim_world);
    } else {
        building(u, sim_world);
    }
}

/// Discriminants are part of the HelicopterPath trace.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Helicopter {
    Basic = 0,
    Transport = 1,
    Priest = 2,
}

/// Helicopters idle
/// as any unit, dying with the sound and falling, preparing to move a path to the goal, each then flying; the rest
/// the common (the priest's: the priest's) handling.
fn helicopter(u: &mut ActionReads<'_>, variant: Helicopter, sim_world: &mut crate::World) {
    match u.command(sim_world) {
        EEUnitActionID::kActionIdle => base(u, sim_world),
        EEUnitActionID::kActionDying => {
            u.dying_aircraft(sim_world);
            u.animation(0xd, false, sim_world);
            u.drop_path(sim_world);
            return;
        }
        EEUnitActionID::kActionPrepareToMove => {
            u.prepare_helicopter_route(sim_world);
            u.helicopter_path(variant, sim_world);
        }
        _ => {
            if variant == Helicopter::Priest {
                basic_priest(u, sim_world);
            } else {
                base(u, sim_world);
            }
            return;
        }
    }
    u.animation(0xd, false, sim_world);
}

/// `EEUCAirAnimal::ActionChanged`: flying, circling (a goal other than exploring dropped, a random side, the height
/// here), the waypoints, landing, taking off, dying (falling with the roll at the yaw rate), a path to the goal; the
/// rest the common handling. After landing, taking off or a path: flying, the next waypoint's height.
fn air_animal(u: &mut ActionReads<'_>, sim_world: &mut crate::World) {
    match u.command(sim_world) {
        EEUnitActionID::kActionTaxi
        | EEUnitActionID::kActionClimb
        | EEUnitActionID::kActionFly
        | EEUnitActionID::kActionDescend
        | EEUnitActionID::kActionBrake => {
            u.moving(0, sim_world);
            return;
        }
        EEUnitActionID::kActionCircle => {
            u.set_physics_action(0, sim_world);
            u.arrived_cleared(sim_world);
            u.drop_unless_exploring(sim_world);
            if !u.random_side(sim_world) {
                return;
            }
            u.set_height(compound::Height::Here, sim_world);
            return;
        }
        EEUnitActionID::kActionContinueToTaxi
        | EEUnitActionID::kActionContinueToClimb
        | EEUnitActionID::kActionContinueToFly
        | EEUnitActionID::kActionContinueToDescend
        | EEUnitActionID::kActionContinueToBrake
        | EEUnitActionID::kActionContinueToWaitForLandingClearance => {
            u.continue_flying(sim_world);
            return;
        }
        EEUnitActionID::kActionLand | EEUnitActionID::kActionRecalculateLanding => {
            u.reset_flight_motion(sim_world);
        }
        EEUnitActionID::kActionTakeoff => {
            u.set_physics_order(TurnOrder::Ahead, sim_world);
            u.return_to_airport(sim_world);
            u.replenish_flight(sim_world);
        }
        EEUnitActionID::kActionDying => {
            u.dying_aircraft(sim_world);
            u.animation(4, false, sim_world);
            u.drop_path(sim_world);
            u.death_roll(false, sim_world);
            return;
        }
        EEUnitActionID::kActionPrepareToMove => {
            u.prepare_air_route(sim_world);
            u.air_animal_path(sim_world);
        }
        _ => {
            base(u, sim_world);
            return;
        }
    }
    u.animation(0xd, false, sim_world);
    u.set_height(compound::Height::NextWaypoint, sim_world);
}

/// `EEUCLandable::ActionChanged`: a plane's taxiing, takeoffs and landings (runway or carrier), landing requests,
/// emergencies, secondary targets, bombing runs, its initial contact and its death; the rest the common handling.
fn landable(u: &mut ActionReads<'_>, sim_world: &mut crate::World) {
    let command = u.command(sim_world);
    match command {
        EEUnitActionID::kActionBrake => {
            if u.host.carrier_traffic(false, sim_world) {
                u.approach_carrier(false, sim_world);
            }
            u.moving(0, sim_world);
        }
        EEUnitActionID::kActionBoardTransport => {
            u.set_physics_action(6, sim_world);
            if u.host.home_base(sim_world) {
                u.board_carrier(sim_world);
            }
        }
        EEUnitActionID::kActionContinueToTaxi if u.host.carrier_traffic(true, sim_world) => {
            u.take_off_from_carrier(sim_world);
            u.moving(0, sim_world);
        }
        EEUnitActionID::kActionContinueToTaxi
        | EEUnitActionID::kActionContinueToClimb
        | EEUnitActionID::kActionContinueToDescend
        | EEUnitActionID::kActionContinueToBrake
        | EEUnitActionID::kActionContinueToWaitForLandingClearance => u.continue_flying(sim_world),
        EEUnitActionID::kActionTaxi | EEUnitActionID::kActionClimb | EEUnitActionID::kActionDescend => {
            u.moving(0, sim_world)
        }
        EEUnitActionID::kActionFly => u.begin_flight_path(sim_world),
        EEUnitActionID::kActionContinueToFly => u.continue_flight_path(sim_world),
        EEUnitActionID::kActionEmergencyTakeoff => {
            u.set_physics_action(0, sim_world);
            let airport = u.find_nearest_airport(sim_world);
            if u.host.waypoints(sim_world) <= 3 || airport.is_none() {
                u.kill(true, sim_world);
                return;
            }
            u.set_home_base_found(airport, sim_world);
            u.start_action(EEUnitActionID::kActionRequestLanding, sim_world);
            u.class_action_changed(sim_world);
        }
        EEUnitActionID::kActionLand | EEUnitActionID::kActionRecalculateLanding => {
            u.approach_landing(command == EEUnitActionID::kActionLand, sim_world);
            u.reset_flight_motion(sim_world);
            u.animation(0xd, false, sim_world);
            u.set_height(compound::Height::NextWaypoint, sim_world);
        }
        EEUnitActionID::kActionSearchForSecondaryTarget => {
            u.set_physics_action(6, sim_world);
            u.secondary_target(sim_world);
        }
        EEUnitActionID::kActionTakeoff => {
            u.set_physics_order(TurnOrder::Ahead, sim_world);
            u.takeoff(sim_world);
        }
        EEUnitActionID::kActionRequestLanding => {
            let result = if u.host.home_base(sim_world) { u.queue_landing(sim_world) } else { 9 };
            if result != 0 {
                let airport = u.find_nearest_airport(sim_world);
                if airport.is_none() {
                    u.kill(true, sim_world);
                } else {
                    u.set_home_base_found(airport, sim_world);
                    u.start_action(EEUnitActionID::kActionRequestLanding, sim_world);
                    u.class_action_changed(sim_world);
                }
            }
            u.clear_heading(sim_world);
        }
        EEUnitActionID::kActionWaitForLandingClearance => {
            u.set_physics_action(0, sim_world);
            u.arrived_cleared(sim_world);
        }
        EEUnitActionID::kActionAttackEnemyUnit | EEUnitActionID::kActionFaceEnemyUnit => {
            // (the attack falls through to facing)
            if command == EEUnitActionID::kActionAttackEnemyUnit && u.host.bomber(sim_world) {
                u.set_commandable(false, sim_world);
                if !u.without_goal(sim_world) && u.goal(sim_world) != Some(EEUnitGoalKind::kGoalAttackGround) {
                    u.bomber_ground_goal(sim_world);
                }
            }
            u.set_physics_order(TurnOrder::Ahead, sim_world);
            base(u, sim_world);
        }
        EEUnitActionID::kActionRunFromAttacker => {
            if u.host.fleeing_bomber_needs_control(sim_world) {
                u.make_commandable(sim_world);
            }
            base(u, sim_world);
        }
        EEUnitActionID::kActionInitialAttackState => {
            u.initial_attack_height(sim_world);
            base(u, sim_world);
        }
        EEUnitActionID::kActionCheckRange | EEUnitActionID::kActionShouldIFollowEnemyUnit => {
            if u.host.no_heading(sim_world) {
                u.contact_here(command == EEUnitActionID::kActionShouldIFollowEnemyUnit, sim_world);
            }
        }
        EEUnitActionID::kActionPrepareToMove => {
            u.prepare_air_route(sim_world);
            if u.host.no_heading(sim_world) {
                u.contact_here(true, sim_world);
            }
            u.landable_path(sim_world);
            u.animation(0xd, false, sim_world);
            u.set_height(compound::Height::NextWaypoint, sim_world);
        }
        EEUnitActionID::kActionDying => {
            u.dying_aircraft(sim_world);
            u.animation(4, false, sim_world);
            u.drop_path(sim_world);
            u.death_roll(true, sim_world);
        }
        _ => base(u, sim_world),
    }
}

/// `EEUCAirplane::ActionChanged`: circling (its side, the height here, no heading, a goal other than exploring
/// dropped), the holding pattern over its home airport, circling the controller, the paratroopers' plane off the
/// map; the rest the landable's.
fn airplane(u: &mut ActionReads<'_>, sim_world: &mut crate::World) {
    match u.command(sim_world) {
        EEUnitActionID::kActionCircle => {
            u.start_circle(sim_world);
            u.circle_side(sim_world);
            u.set_height(compound::Height::HereAndClearHeading, sim_world);
            u.drop_unless_exploring(sim_world);
        }
        EEUnitActionID::kActionHoldingPattern => {
            u.set_physics_action(0, sim_world);
            u.holding_pattern(false, sim_world);
        }
        EEUnitActionID::kActionCircleAirtrafficController => {
            u.set_physics_action(0, sim_world);
            u.set_physics_order(TurnOrder::Left, sim_world);
            u.arrived_cleared(sim_world);
        }
        EEUnitActionID::kActionSendParatrooperPlaneOffMap => {
            u.fly_off_map(sim_world);
        }
        _ => landable(u, sim_world),
    }
}

/// `EEUCPlanetSpaceship::ActionChanged`: circling (a random side), the holding pattern, circling the controller and
/// dying (the sound, falling, the effect) of a planet spaceship; the rest the landable's.
fn planet_spaceship(u: &mut ActionReads<'_>, sim_world: &mut crate::World) {
    match u.command(sim_world) {
        EEUnitActionID::kActionCircle => {
            u.start_circle(sim_world);
            if !u.random_side(sim_world) {
                return;
            }
            u.set_height(compound::Height::HereAndClearHeading, sim_world);
            u.drop_unless_exploring(sim_world);
        }
        EEUnitActionID::kActionHoldingPattern => {
            u.set_physics_action(3, sim_world);
            u.holding_pattern(true, sim_world);
        }
        EEUnitActionID::kActionCircleAirtrafficController => {
            u.set_physics_action(3, sim_world);
            u.arrived_cleared(sim_world);
        }
        EEUnitActionID::kActionDying => {
            u.dying_aircraft(sim_world);
            u.animation(4, false, sim_world);
            u.drop_path_and_death_effect(sim_world);
        }
        _ => landable(u, sim_world),
    }
}

impl ActionSequence {
    pub(super) fn run<'a>(
        self,
        host: ActionHost<'a>,
        #[cfg(not(test))] owner: &'a dyn crate::world::game_hooks::GameWorld,
        #[cfg(not(test))] session: &'a crate::world::game_hooks::SharedWorld,
        #[cfg(not(test))] capture: bool,
        sim_world: &mut crate::World,
    ) {
        let mut reads = ActionReads {
            host,
            #[cfg(not(test))]
            owner,
            #[cfg(not(test))]
            session,
            #[cfg(not(test))]
            capture,
        };
        let u = &mut reads;
        match self {
            ActionSequence::Base => base(u, sim_world),
            ActionSequence::Land => land(u, sim_world),
            ActionSequence::Naval | ActionSequence::SubmergedNaval => ship(u, sim_world),
            ActionSequence::Spaceship => spaceship(u, sim_world),
            ActionSequence::BasicPriest => basic_priest(u, sim_world),
            ActionSequence::Citizen => citizen(u, sim_world),
            ActionSequence::Building => building(u, sim_world),
            ActionSequence::BuildingPriest => building_priest(u, sim_world),
            ActionSequence::Gate => gate(u, sim_world),
            ActionSequence::MiningBuilding => mining_building(u, sim_world),
            ActionSequence::Helicopter => helicopter(u, Helicopter::Basic, sim_world),
            ActionSequence::HelicopterTransport => helicopter(u, Helicopter::Transport, sim_world),
            ActionSequence::HelicopterPriest => helicopter(u, Helicopter::Priest, sim_world),
            ActionSequence::AirAnimal => air_animal(u, sim_world),
            ActionSequence::Landable => landable(u, sim_world),
            ActionSequence::Airplane => airplane(u, sim_world),
            ActionSequence::PlanetSpaceship => planet_spaceship(u, sim_world),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::UnitHandle;

    #[derive(Default)]
    pub(in crate::units) struct Mock {
        pub(super) face_yaw: bool,
        pub(super) airport: Option<UnitHandle>,
        pub(super) animation: u32,
        pub(super) attack_frame_set: u32,
        pub(super) swimming: bool,
        pub(super) land_building: bool,
        pub(super) class_armed: bool,
        pub(super) fire_over_walls: bool,
        pub(super) random: f32,
        pub(super) random_reads: usize,
        pub(super) is_wall: bool,
        pub(super) rotting_time: i32,
        pub(super) path_attempts_exceeded: bool,
        pub(super) class_resource_amount: i32,
        pub(super) no_heading: bool,
        pub(super) world_clearing: bool,
        pub(super) queued_goals: bool,
        pub(super) queued_goals_reads: usize,
        pub(super) death_effect: bool,
        pub(super) death_sound: bool,
        pub(super) blood_stain: bool,
        pub(super) domains: Domains,
        pub(super) category: EEUnitCategory,
        pub(super) container: bool,
        pub(super) resource_amount: i32,
        pub(super) is_human: bool,
        pub(super) build_queue_empty: bool,
        pub(super) aircraft_carrier: bool,
        pub(super) exiting_unit: i32,
        pub(super) air_traffic_type: i32,
        pub(super) waypoints: usize,
        pub(super) home_base: bool,
        pub(super) clearance_granted: bool,
        pub(super) bomber: bool,
        pub(super) commandable: bool,
        pub(super) command: EEUnitActionID,
        pub(super) goal_kind: Option<EEUnitGoalKind>,
        pub(super) unit_type: ClassId,
        pub(super) herd: bool,
        pub(super) game_time: i32,
        pub(super) gather_time_2: i32,
        pub(super) gather_time_2_reads: usize,
        pub(super) conversion_start: u32,
        pub(super) flight_time: i32,
        pub(super) has_next_part: bool,
        pub(super) healee: Option<Option<UnitHandle>>,
        pub(super) log: Vec<(ActionNote, i64, i64)>,
    }
    impl Mock {
        pub(super) fn outside_attack_animation(&mut self) -> bool {
            self.animation != self.attack_frame_set
        }
        pub(super) fn can_idle_armed(&mut self) -> bool {
            !self.land_building || self.class_armed
        }
        pub(super) fn carrier_traffic(&mut self, require_clearance: bool, _sim_world: &mut crate::World) -> bool {
            matches!(self.air_traffic_type, 2 | 4) && (!require_clearance || self.clearance_granted)
        }
        pub(super) fn fleeing_bomber_needs_control(&mut self, _sim_world: &mut crate::World) -> bool {
            self.bomber && !self.commandable && self.flight_time != 0
        }
        pub(super) fn pending_conversion_time(&mut self, _sim_world: &mut crate::World) -> Option<i32> {
            (self.conversion_start == 0).then_some(self.game_time)
        }
        pub(super) fn animation(&mut self) -> u32 {
            self.animation
        }
        pub(super) fn swimming(&mut self) -> bool {
            self.swimming
        }
        pub(super) fn fire_over_walls(&mut self) -> bool {
            self.fire_over_walls
        }
        pub(super) fn random(&mut self) -> f32 {
            self.random_reads += 1;
            self.random
        }
        pub(super) fn is_wall(&mut self, _sim_world: &mut crate::World) -> bool {
            self.is_wall
        }
        pub(super) fn rotting_time(&mut self, _sim_world: &mut crate::World) -> i32 {
            self.rotting_time
        }
        pub(super) fn path_attempts_exceeded(&mut self, _sim_world: &mut crate::World) -> bool {
            self.path_attempts_exceeded
        }
        pub(super) fn class_resource_amount(&mut self) -> i32 {
            self.class_resource_amount
        }
        pub(super) fn no_heading(&mut self, _sim_world: &mut crate::World) -> bool {
            self.no_heading
        }
        pub(super) fn world_clearing(&mut self) -> bool {
            self.world_clearing
        }
        pub(super) fn queued_goals(&mut self) -> bool {
            self.queued_goals_reads += 1;
            self.queued_goals
        }
        pub(super) fn death_effect(&mut self) -> bool {
            self.death_effect
        }
        pub(super) fn death_sound(&mut self) -> bool {
            self.death_sound
        }
        pub(super) fn blood_stain(&mut self) -> bool {
            self.blood_stain
        }
        pub(super) fn domains(&mut self) -> Domains {
            self.domains
        }
        pub(super) fn category(&mut self) -> Option<EEUnitCategory> {
            Some(self.category)
        }
        pub(super) fn container(&mut self) -> bool {
            self.container
        }
        pub(super) fn resource_amount(&mut self) -> i32 {
            self.resource_amount
        }
        pub(super) fn is_human(&mut self) -> bool {
            self.is_human
        }
        pub(super) fn build_queue_empty(&mut self, _sim_world: &mut crate::World) -> bool {
            self.build_queue_empty
        }
        pub(super) fn aircraft_carrier(&mut self) -> bool {
            self.aircraft_carrier
        }
        pub(super) fn exiting_unit(&mut self) -> i32 {
            self.exiting_unit
        }
        pub(super) fn waypoints(&mut self, _sim_world: &mut crate::World) -> usize {
            self.waypoints
        }
        pub(super) fn home_base(&mut self, _sim_world: &mut crate::World) -> bool {
            self.home_base
        }
        pub(super) fn bomber(&mut self, _sim_world: &mut crate::World) -> bool {
            self.bomber
        }
        pub(super) fn command(&mut self) -> EEUnitActionID {
            self.command
        }
        pub(super) fn goal_kind(&mut self) -> Option<EEUnitGoalKind> {
            self.goal_kind
        }
        pub(super) fn unit_type(&mut self) -> ClassId {
            self.unit_type
        }
        pub(super) fn herd(&mut self) -> bool {
            self.herd
        }
        pub(super) fn gather_time_2(&mut self) -> i32 {
            self.gather_time_2_reads += 1;
            self.gather_time_2
        }
        pub(super) fn has_next_part(&mut self) -> bool {
            self.has_next_part
        }
    }
    fn unit(command: EEUnitActionID) -> Mock {
        Mock { command, goal_kind: None, ..Default::default() }
    }
    #[test]
    fn missing_death_cues_do_not_skip_later_edits() {
        let sim_world = &mut crate::World::new();
        let mut ship = unit(EEUnitActionID::kActionDying);
        ship.death_sound = true;
        assert_eq!(
            run(ActionSequence::Naval, &mut ship, sim_world)[..3],
            [(ActionNote::DeathSound, 0, 0), (ActionNote::SetPhysicsAction, 2, 0), (ActionNote::Stop, 0, 0)]
        );
        let mut craft = unit(EEUnitActionID::kActionDying);
        craft.death_effect = true;
        assert_eq!(
            run(ActionSequence::Spaceship, &mut craft, sim_world)[..2],
            [(ActionNote::DeathEffect, 0, 0), (ActionNote::SetPhysicsAction, 2, 0)]
        );
    }

    fn run(kind: ActionSequence, m: &mut Mock, sim_world: &mut crate::World) -> Vec<(ActionNote, i64, i64)> {
        kind.run(m, sim_world);
        m.log.clone()
    }

    fn ops(log: &[(ActionNote, i64, i64)]) -> Vec<ActionNote> {
        log.iter().map(|l| l.0).collect()
    }

    #[test]
    fn unhandled_commands_skip_the_start_time() {
        let sim_world = &mut crate::World::new();
        let mut m = unit(EEUnitActionID::kActionInvalid);
        m.goal_kind = Some(EEUnitGoalKind::kGoalLocation);
        assert_eq!(ops(&run(ActionSequence::Base, &mut m, sim_world)), vec![ActionNote::ReleaseHealEffect]);
        // a handled one with a goal restarts it, not while the world is cleared
        let mut m = unit(EEUnitActionID::kActionSpecialLocation);
        m.goal_kind = Some(EEUnitGoalKind::kGoalLocation);
        assert_eq!(
            ops(&run(ActionSequence::Base, &mut m, sim_world)),
            vec![ActionNote::ReleaseHealEffect, ActionNote::GoalStartTime]
        );
        m.log.clear();
        m.world_clearing = true;
        assert_eq!(ops(&run(ActionSequence::Base, &mut m, sim_world)), vec![ActionNote::ReleaseHealEffect]);
    }

    #[test]
    fn idle() {
        let sim_world = &mut crate::World::new();
        // a soldier not idling: the draw picks stance 8, then the hold's draw
        let mut m = unit(EEUnitActionID::kActionIdle);
        m.random = 0.75;
        m.domains = Domains::SEA;
        let log = run(ActionSequence::Base, &mut m, sim_world);
        assert_eq!(
            log,
            vec![
                (ActionNote::ReleaseHealEffect, 0, 0),
                (ActionNote::SetPhysicsAction, 3, 0),
                (ActionNote::SetNextTriggerTime, -1, 0),
                (ActionNote::SetAnimation, 8, 0),
                (ActionNote::PauseAnimation, 0, 0),
                (ActionNote::RandomAnimationTime, 0, 0),
                (ActionNote::DropPath, 0, 0),
                (ActionNote::UpdateWaterState, 0, 0),
                (ActionNote::UnitGoalDone, 0, 0),
                (ActionNote::ClearGoals, 0, 0),
                (ActionNote::ClearHeading, 0, 0),
                (ActionNote::CancelPaths, 0, 0),
            ]
        );
        // the draw is made once, after the stance tests
        assert_eq!(m.random_reads, 1);
        // a land unit (kMovementLand 2) has no water state
        let mut m = unit(EEUnitActionID::kActionIdle);
        m.domains = Domains::LAND;
        assert!(!ops(&run(ActionSequence::Base, &mut m, sim_world)).contains(&ActionNote::UpdateWaterState));
        // below 0.5 or firing over walls: stance 7
        let mut m = unit(EEUnitActionID::kActionIdle);
        m.random = 0.25;
        assert!(run(ActionSequence::Base, &mut m, sim_world).contains(&(ActionNote::SetAnimation, 7, 0)));
        // already in stance 7, or 8 without firing over walls, or an unarmed land building: no stance, no draw
        for (animation, land_building) in [(7, false), (8, false), (0, true)] {
            let mut m = unit(EEUnitActionID::kActionIdle);
            m.animation = animation;
            m.land_building = land_building;
            let log = run(ActionSequence::Base, &mut m, sim_world);
            assert!(!ops(&log).contains(&ActionNote::SetAnimation));
            assert_eq!(m.random_reads, 0);
        }
        // a swimmer swims; a citizen with queued goals in a container keeps them; a goal: no paths cancelled
        let mut m = unit(EEUnitActionID::kActionIdle);
        m.swimming = true;
        m.category = EEUnitCategory::kUnitCategoryNavalCitizen;
        m.container = true;
        m.queued_goals = true;
        m.goal_kind = Some(EEUnitGoalKind::kGoalPatrol);
        let log = run(ActionSequence::Base, &mut m, sim_world);
        assert_eq!(m.random_reads, 0);
        assert!(log.contains(&(ActionNote::SetAnimation, 2, 0)));
        assert!(!ops(&log).contains(&ActionNote::ClearGoals));
        assert!(!ops(&log).contains(&ActionNote::CancelPaths));
        assert_eq!(*ops(&log).last().unwrap(), ActionNote::GoalStartTime);
    }

    #[test]
    fn rotting_dying_and_killing() {
        let sim_world = &mut crate::World::new();
        let mut m = unit(EEUnitActionID::kActionResourcesRotting);
        m.has_next_part = true;
        assert_eq!(
            run(ActionSequence::Base, &mut m, sim_world)[1..].to_vec(),
            vec![
                (ActionNote::SetPhysicsAction, 6, 0),
                (ActionNote::SetAnimation, 5, 0),
                (ActionNote::SetRotting, 0, 0),
                (ActionNote::ClearGoals, 0, 0),
                (ActionNote::NextPartAction, EEUnitActionID::kActionResourcesRotting as i64, 0),
            ]
        );
        let mut m = unit(EEUnitActionID::kActionResourcesRotting);
        m.is_wall = true;
        assert!(!ops(&run(ActionSequence::Base, &mut m, sim_world)).contains(&ActionNote::SetAnimation));
        let mut m = unit(EEUnitActionID::kActionUnitRotting);
        m.rotting_time = 30_000;
        assert_eq!(
            run(ActionSequence::Base, &mut m, sim_world)[1..].to_vec(),
            vec![(ActionNote::Deselect, 0, 0), (ActionNote::SetRotting, 30_000, 0)]
        );
        assert_eq!(
            run(ActionSequence::Base, &mut unit(EEUnitActionID::kActionKill), sim_world)[1],
            (ActionNote::Kill, 1, 0)
        );
        assert_eq!(
            run(ActionSequence::Base, &mut unit(EEUnitActionID::kActionKillSilently), sim_world)[1],
            (ActionNote::Kill, 0, 0)
        );
        assert_eq!(
            run(ActionSequence::Base, &mut unit(EEUnitActionID::kActionDead), sim_world),
            vec![
                (ActionNote::ReleaseHealEffect, 0, 0),
                (ActionNote::SetPhysicsAction, 6, 0),
                (ActionNote::KillUnitAndParts, 0, 0)
            ]
        );
        let mut m = unit(EEUnitActionID::kActionPrepareToMove);
        assert_eq!(ops(&run(ActionSequence::Base, &mut m, sim_world))[1], ActionNote::PathToGoal);
        let mut m = unit(EEUnitActionID::kActionPrepareToMove);
        m.path_attempts_exceeded = true;
        assert_eq!(ops(&run(ActionSequence::Base, &mut m, sim_world))[1], ActionNote::StartIdle);
    }

    #[test]
    fn moving_and_turning() {
        let sim_world = &mut crate::World::new();
        // advancing: a citizen carrying resources of an empty class walks loaded
        let mut m = unit(EEUnitActionID::kActionAdvance);
        m.category = EEUnitCategory::kUnitCategoryLandCitizen;
        m.resource_amount = 5;
        assert_eq!(
            run(ActionSequence::Base, &mut m, sim_world)[1..].to_vec(),
            vec![
                (ActionNote::SetPhysicsAction, 0, 0),
                (ActionNote::ClearArrived, 0, 0),
                (ActionNote::SetAnimation, 2, 0)
            ]
        );
        m.log.clear();
        m.class_resource_amount = 10;
        assert!(run(ActionSequence::Base, &mut m, sim_world).contains(&(ActionNote::SetAnimation, 0xd, 0)));
        // turning: the location goal's yaw ends it; a carrier already walking loaded falls to the next tests
        let mut m = unit(EEUnitActionID::kActionTurnToUnitFacing);
        m.goal_kind = Some(EEUnitGoalKind::kGoalLocation);
        m.face_yaw = true;
        assert_eq!(
            ops(&run(ActionSequence::Base, &mut m, sim_world)),
            vec![ActionNote::ReleaseHealEffect, ActionNote::FaceYaw, ActionNote::GoalStartTime]
        );
        let mut m = unit(EEUnitActionID::kActionTurnToUnitFacing);
        m.category = EEUnitCategory::kUnitCategoryLandCitizen;
        m.resource_amount = 5;
        m.animation = 2;
        let log = run(ActionSequence::Base, &mut m, sim_world);
        assert_eq!(log[1], (ActionNote::SetPhysicsAction, 5, 0));
        assert!(log.contains(&(ActionNote::SetAnimation, 0xd, 0)));
        let mut m = unit(EEUnitActionID::kActionTurnToUnitFacing);
        m.animation = 0xd;
        assert!(!ops(&run(ActionSequence::Base, &mut m, sim_world)).contains(&ActionNote::SetAnimation));
        // waiting to reload on the ground, not in the attack set: stop and stand
        let mut m = unit(EEUnitActionID::kActionWaitForReload);
        m.animation = 3;
        m.attack_frame_set = 6;
        assert_eq!(
            run(ActionSequence::Base, &mut m, sim_world)[1..].to_vec(),
            vec![(ActionNote::SetPhysicsAction, 3, 0), (ActionNote::SetAnimation, 0, 1)]
        );
        let mut m = unit(EEUnitActionID::kActionWaitForReload);
        m.domains = Domains::AIR;
        assert_eq!(run(ActionSequence::Base, &mut m, sim_world).len(), 1);
    }

    #[test]
    fn goals_contacts_and_healing() {
        let sim_world = &mut crate::World::new();
        // returning to the contact location behind a patrol
        let mut m = unit(EEUnitActionID::kActionReturnToInitialContactLocation);
        m.goal_kind = Some(EEUnitGoalKind::kGoalPatrol);
        assert_eq!(
            run(ActionSequence::Base, &mut m, sim_world)[1..].to_vec(),
            vec![
                (ActionNote::ReturnToContact, 1, 0),
                (ActionNote::SetTargetSearchTimer, 0, 0),
                (ActionNote::GoalStartTime, 0, 0)
            ]
        );
        // a healer finding a healee: the heal goal in front of an attack goal
        let mut m = unit(EEUnitActionID::kActionLookForHealee);
        m.healee = Some(Some(UnitHandle::fixture(1)));
        assert_eq!(
            ops(&run(ActionSequence::Base, &mut m, sim_world))[1..].to_vec(),
            vec![ActionNote::FindHealee, ActionNote::SetHealGoal, ActionNote::ResetHealSearch]
        );
        let mut m = unit(EEUnitActionID::kActionLookForHealee);
        assert!(!ops(&run(ActionSequence::Base, &mut m, sim_world)).contains(&ActionNote::SetHealGoal));
        // the contact location only without a heading
        let mut m = unit(EEUnitActionID::kActionCheckRange);
        assert_eq!(run(ActionSequence::Base, &mut m, sim_world).len(), 1);
        m.no_heading = true;
        assert_eq!(*ops(&run(ActionSequence::Base, &mut m, sim_world)).last().unwrap(), ActionNote::ContactCheckRange);
        // the goal steps: only with a goal
        let mut m = unit(EEUnitActionID::kActionUnloadTransport);
        assert_eq!(run(ActionSequence::Base, &mut m, sim_world).len(), 1);
        m.log.clear();
        m.goal_kind = Some(EEUnitGoalKind::kGoalLoadTransport);
        assert_eq!(
            ops(&run(ActionSequence::Base, &mut m, sim_world))[1..].to_vec(),
            vec![ActionNote::GoalStep, ActionNote::GoalStartTime]
        );
        // the herd's retaliation needs a herd
        let mut m = unit(EEUnitActionID::kActionAnimalRetaliation);
        assert_eq!(run(ActionSequence::Base, &mut m, sim_world).len(), 1);
        m.log.clear();
        m.herd = true;
        assert_eq!(ops(&run(ActionSequence::Base, &mut m, sim_world))[1], ActionNote::HerdUnitHit);
    }

    #[test]
    fn signed_times_survive_the_action_trace() {
        let sim_world = &mut crate::World::new();
        let mut priest = unit(EEUnitActionID::kActionConvertEnemyUnit);
        priest.game_time = i32::MIN;
        assert!(run(ActionSequence::BasicPriest, &mut priest, sim_world).contains(&(
            ActionNote::SetConversionStart,
            -2_147_483_648,
            0
        )));

        let mut mine = unit(EEUnitActionID::kActionGatherResource);
        mine.gather_time_2 = -1;
        assert_eq!(run(ActionSequence::MiningBuilding, &mut mine, sim_world), [(ActionNote::SetWorkTimer, -1, 0)]);
    }

    #[test]
    fn the_overrides() {
        let sim_world = &mut crate::World::new();
        // a radio man calls the plane, then the common handling
        let mut m = unit(EEUnitActionID::kActionSpecialLocation);
        m.unit_type = known::unit::INF10_RADIO_MAN;
        assert_eq!(
            ops(&run(ActionSequence::Land, &mut m, sim_world)),
            vec![
                ActionNote::SetPhysicsAction,
                ActionNote::SetAnimation,
                ActionNote::CallParatroopPlane,
                ActionNote::ReleaseHealEffect
            ]
        );
        let mut m = unit(EEUnitActionID::kActionResourcesRotting);
        m.blood_stain = true;
        assert_eq!(ops(&run(ActionSequence::Land, &mut m, sim_world))[0], ActionNote::PlaceTrackDecal);
        // a dying ship sinks; a dying spaceship plays its sound before its effect
        let mut m = unit(EEUnitActionID::kActionDying);
        m.death_effect = true;
        m.death_sound = true;
        assert_eq!(
            run(ActionSequence::Naval, &mut m, sim_world),
            vec![
                (ActionNote::DeathEffect, 0, 0),
                (ActionNote::DeathSound, 0, 0),
                (ActionNote::SetPhysicsAction, 2, 0),
                (ActionNote::Stop, 0, 0),
                (ActionNote::SetAnimation, 4, 0),
                (ActionNote::DropPath, 0, 0)
            ]
        );
        m.log.clear();
        assert_eq!(
            ops(&run(ActionSequence::Spaceship, &mut m, sim_world))[..2].to_vec(),
            vec![ActionNote::DeathSound, ActionNote::DeathEffect]
        );
        assert_eq!(
            ops(&run(ActionSequence::SubmergedNaval, &mut unit(EEUnitActionID::kActionKill), sim_world))[0],
            ActionNote::ReleaseHealEffect
        );
        let mut m = unit(EEUnitActionID::kActionIdle);
        m.animation = 7;
        assert_eq!(
            *run(ActionSequence::Spaceship, &mut m, sim_world).last().unwrap(),
            (ActionNote::SetAnimation, 0xd, 0)
        );
        // a priest converting starts its conversion once
        let mut m = unit(EEUnitActionID::kActionConvertEnemyUnit);
        m.game_time = 5000;
        assert_eq!(
            run(ActionSequence::BasicPriest, &mut m, sim_world)[3..].to_vec(),
            vec![
                (ActionNote::SetPhysicsAction, 1, 0),
                (ActionNote::SetTargetSearchTimer, 0, 0),
                (ActionNote::SetAnimation, 9, 0),
                (ActionNote::SetConversionStart, 5000, 0),
                (ActionNote::SetWorkTimer, 0, 0),
                (ActionNote::DropPath, 0, 0)
            ]
        );
        let mut m = unit(EEUnitActionID::kActionConvertEnemyUnit);
        m.conversion_start = 4000;
        assert!(!ops(&run(ActionSequence::BasicPriest, &mut m, sim_world)).contains(&ActionNote::SetWorkTimer));
        let mut m = unit(EEUnitActionID::kActionWaitForReload);
        assert_eq!(run(ActionSequence::BasicPriest, &mut m, sim_world).len(), 4);
    }

    #[test]
    fn actions_read_the_live_unit_and_queue() {
        use crate::units::{goals, unit_queries::UnitQueries};
        let mut w = crate::World::new();
        let cid = crate::ids::ClassId::new(1);
        let mut class = crate::world::UnitClass::new();
        class.fields.unit_type = ClassId::new(77);
        class.fields.category = EEUnitCategory::kUnitCategoryLandCitizen;
        class.fields.domains = Domains::LAND;
        class.fields.resource_amount = 0;
        w.unit_classes_mut().insert(cid, class);
        let mut stats = crate::world::UnitClassUpgrade::new(None);
        stats.fields.gather_times[2] = 123;
        stats.fields.can_fire_over_walls = true;
        let stats = w.register_upgrade(stats);
        let mut citizen = Box::new(crate::world::Unit::new(true));
        citizen.unit.unit_class = Some(cid);
        citizen.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
        w.units_mut().name(&mut citizen);
        citizen.unit.stats = Some(stats);
        citizen.unit.resource_amount = 12;
        citizen.complex.container = Some(crate::ids::UnitId::from_parts(9, 1));
        citizen.complex.herd = Some(crate::ids::HerdHandle::fixture(1));
        citizen.complex.command =
            Some(crate::units::script::fixture_command(&mut w, EEUnitActionID::kActionGatherResource));
        let goal = crate::units::goal_obj::goal_new_in(&mut w, EEUnitGoalKind::kGoalLocation, false, 12);
        citizen.complex.goal_state = Some(goal);
        goals::grow_unit_goal_queues(&mut citizen, 1);
        citizen.owned_goal_queue_mut(0).unwrap().goals.extend([1, 2].map(crate::ids::GoalId::tagged));
        let (key, unit) = w.units_mut().insert(citizen, false);
        let queries = UnitQueries { unit, class: None };
        let actor = ActionInput { host: queries.resolve(&w) };
        assert_eq!(
            (actor.domains(), actor.read_goal(), actor.read_unit_type()),
            (Domains::LAND, Some(EEUnitGoalKind::kGoalLocation), ClassId::new(77))
        );
        assert!(actor.herd() && actor.carrying() && actor.keep_orders());
        assert!(actor.read_fire_over_walls());
        assert_eq!(actor.mining_timer(), Some(123));
        w.units_mut().get_mut(key).unwrap().owned_goal_queue_mut(0).unwrap().goals.pop();
        assert!(!ActionInput { host: queries.resolve(&w) }.keep_orders());
        w.units_mut().get_mut(key).unwrap().unit.stats = None;
        let actor = ActionInput { host: queries.resolve(&w) };
        assert!(!actor.read_fire_over_walls());
        assert_eq!(actor.mining_timer(), Some(0));
    }

    #[test]
    fn the_citizen() {
        let sim_world = &mut crate::World::new();
        // a work action steps the goal and ends (no common handling)
        let mut m = unit(EEUnitActionID::kActionGatherResource);
        m.goal_kind = Some(EEUnitGoalKind::kGoalGather);
        assert_eq!(ops(&run(ActionSequence::Citizen, &mut m, sim_world)), vec![ActionNote::GoalStep]);
        assert!(run(ActionSequence::Citizen, &mut unit(EEUnitActionID::kActionMoveToRepairSite), sim_world).is_empty());
        // the storage search with no goal and a load: the new storage flag
        let mut m = unit(EEUnitActionID::kActionFindNewStorage);
        m.resource_amount = 3;
        assert_eq!(run(ActionSequence::Citizen, &mut m, sim_world), vec![(ActionNote::FindStorageGoal, 1, 0)]);
        let mut m = unit(EEUnitActionID::kActionFindStorage);
        m.resource_amount = 3;
        assert_eq!(run(ActionSequence::Citizen, &mut m, sim_world), vec![(ActionNote::FindStorageGoal, 0, 0)]);
        assert!(run(ActionSequence::Citizen, &mut unit(EEUnitActionID::kActionFindStorage), sim_world).is_empty());
        // the smart task: a human's goal only
        let mut m = unit(EEUnitActionID::kActionTaskSmartCitizen);
        m.goal_kind = Some(EEUnitGoalKind::kGoalBuildRepair);
        assert!(run(ActionSequence::Citizen, &mut m, sim_world).is_empty());
        m.is_human = true;
        assert_eq!(ops(&run(ActionSequence::Citizen, &mut m, sim_world)), vec![ActionNote::GoalStep]);
        // rotting: the decal, the load emptied, then the common handling
        let mut m = unit(EEUnitActionID::kActionResourcesRotting);
        m.blood_stain = true;
        assert_eq!(
            ops(&run(ActionSequence::Citizen, &mut m, sim_world))[..3].to_vec(),
            vec![ActionNote::PlaceTrackDecal, ActionNote::SetResourceAmount, ActionNote::ReleaseHealEffect]
        );
        // idling with an empty build queue
        let mut m = unit(EEUnitActionID::kActionIdle);
        m.build_queue_empty = true;
        assert_eq!(
            ops(&run(ActionSequence::Citizen, &mut m, sim_world))[..3].to_vec(),
            vec![ActionNote::SetProductionTime, ActionNote::ClearShiftQueued, ActionNote::ReleaseHealEffect]
        );
    }

    #[test]
    fn the_buildings() {
        let sim_world = &mut crate::World::new();
        assert_eq!(
            ops(&run(ActionSequence::Building, &mut unit(EEUnitActionID::kActionSearchForSecondaryTarget), sim_world)),
            vec![ActionNote::RetargetNearestBuilding]
        );
        assert!(run(ActionSequence::Building, &mut unit(EEUnitActionID::kActionTrackEnemyUnit), sim_world).is_empty());
        // dying: the load, the next part, then the common handling
        let mut m = unit(EEUnitActionID::kActionDying);
        m.has_next_part = true;
        assert_eq!(
            run(ActionSequence::Building, &mut m, sim_world)[..3].to_vec(),
            vec![
                (ActionNote::SetResourceAmount, 0, 0),
                (ActionNote::NextPartAction, EEUnitActionID::kActionDying as i64, 0),
                (ActionNote::ReleaseHealEffect, 0, 0)
            ]
        );
        // moving: carriers only
        assert!(run(ActionSequence::Building, &mut unit(EEUnitActionID::kActionPrepareToMove), sim_world).is_empty());
        let mut m = unit(EEUnitActionID::kActionPrepareToMove);
        m.unit_type = known::unit::SP15_SPACE_CARRIER;
        assert_eq!(
            ops(&run(ActionSequence::Building, &mut m, sim_world))[..2].to_vec(),
            vec![ActionNote::ReleaseHealEffect, ActionNote::PathToGoal]
        );
        // the airport
        assert_eq!(
            run(ActionSequence::Building, &mut unit(EEUnitActionID::kActionAirportOpen), sim_world),
            vec![(ActionNote::SetExitingUnit, -1, 0)]
        );
        let mut m = unit(EEUnitActionID::kActionWaitForTakeoffClearance);
        m.exiting_unit = -1;
        assert!(run(ActionSequence::Building, &mut m, sim_world).is_empty());
        m.exiting_unit = 7;
        assert_eq!(ops(&run(ActionSequence::Building, &mut m, sim_world)), vec![ActionNote::QueueTakeoff]);
        // the temple: a building's action as a building, the rest as a priest
        assert_eq!(
            ops(&run(ActionSequence::BuildingPriest, &mut unit(EEUnitActionID::kActionLaunchNextAirplane), sim_world)),
            vec![ActionNote::ReleaseUnit]
        );
        assert_eq!(
            ops(&run(ActionSequence::BuildingPriest, &mut unit(EEUnitActionID::kActionWaitForReload), sim_world))[0],
            ActionNote::ReleaseConversionEffect
        );
        // the gate: moving pieces with the sound; other actions as a building
        assert_eq!(
            run(ActionSequence::Gate, &mut unit(EEUnitActionID::kActionOpening), sim_world),
            vec![
                (ActionNote::GateSound, 0, 0),
                (ActionNote::GatePartsAction, EEUnitActionID::kActionOpening as i64, 0)
            ]
        );
        assert_eq!(
            run(ActionSequence::Gate, &mut unit(EEUnitActionID::kActionClosed), sim_world),
            vec![(ActionNote::GatePartsAction, EEUnitActionID::kActionClosed as i64, 0)]
        );
        assert!(run(ActionSequence::Gate, &mut unit(EEUnitActionID::kActionTrackEnemyUnit), sim_world).is_empty());
        // the mine: gathering's work timer
        let mut m = unit(EEUnitActionID::kActionGatherResource);
        m.gather_time_2 = 2500;
        assert_eq!(run(ActionSequence::MiningBuilding, &mut m, sim_world), vec![(ActionNote::SetWorkTimer, 2500, 0)]);
    }

    #[test]
    fn the_helicopters() {
        let sim_world = &mut crate::World::new();
        let mut m = unit(EEUnitActionID::kActionDying);
        m.death_sound = true;
        assert_eq!(
            run(ActionSequence::Helicopter, &mut m, sim_world),
            vec![
                (ActionNote::DeathSound, 0, 0),
                (ActionNote::SetPhysicsAction, 2, 0),
                (ActionNote::SetAnimation, 0xd, 0),
                (ActionNote::DropPath, 0, 0)
            ]
        );
        for (kind, variant) in [
            (ActionSequence::Helicopter, 0),
            (ActionSequence::HelicopterTransport, 1),
            (ActionSequence::HelicopterPriest, 2),
        ] {
            assert_eq!(
                run(kind, &mut unit(EEUnitActionID::kActionPrepareToMove), sim_world),
                vec![
                    (ActionNote::SetPhysicsAction, 6, 0),
                    (ActionNote::DropPath, 0, 0),
                    (ActionNote::HelicopterPath, variant, 0),
                    (ActionNote::SetAnimation, 0xd, 0)
                ]
            );
        }
        // idling: the common handling, then flying; others: the common (the priest's) handling only
        let mut m = unit(EEUnitActionID::kActionIdle);
        m.animation = 7;
        assert_eq!(
            *run(ActionSequence::HelicopterPriest, &mut m, sim_world).last().unwrap(),
            (ActionNote::SetAnimation, 0xd, 0)
        );
        assert_eq!(
            ops(&run(ActionSequence::Helicopter, &mut unit(EEUnitActionID::kActionKill), sim_world))[0],
            ActionNote::ReleaseHealEffect
        );
        assert_eq!(
            ops(&run(ActionSequence::HelicopterPriest, &mut unit(EEUnitActionID::kActionKill), sim_world))[0],
            ActionNote::ReleaseConversionEffect
        );
    }

    #[test]
    fn the_air_animal() {
        let sim_world = &mut crate::World::new();
        // circling: the goal dropped unless exploring, the side by the draw, the height
        let mut m = unit(EEUnitActionID::kActionCircle);
        m.goal_kind = Some(EEUnitGoalKind::kGoalPatrol);
        m.random = 0.75;
        assert_eq!(
            run(ActionSequence::AirAnimal, &mut m, sim_world),
            vec![
                (ActionNote::SetPhysicsAction, 0, 0),
                (ActionNote::ClearArrived, 0, 0),
                (ActionNote::ClearF220, 0, 0),
                (ActionNote::ClearGoals, 0, 0),
                (ActionNote::SetPhysicsOrder, 1, 0),
                (ActionNote::HeightHere, 0, 0)
            ]
        );
        let mut m = unit(EEUnitActionID::kActionCircle);
        m.goal_kind = Some(EEUnitGoalKind::kGoalExplore);
        assert!(!ops(&run(ActionSequence::AirAnimal, &mut m, sim_world)).contains(&ActionNote::ClearGoals));
        // taking off: then flying and the waypoint's height
        assert_eq!(
            ops(&run(ActionSequence::AirAnimal, &mut unit(EEUnitActionID::kActionTakeoff), sim_world)),
            vec![
                ActionNote::SetPhysicsOrder,
                ActionNote::ReturnToAirport,
                ActionNote::SetFlightTimeStats,
                ActionNote::SetAmmunition,
                ActionNote::SetAnimation,
                ActionNote::HeightAtNextWaypoint
            ]
        );
        assert_eq!(
            *run(ActionSequence::AirAnimal, &mut unit(EEUnitActionID::kActionDying), sim_world).last().unwrap(),
            (ActionNote::DeathRoll, 0, 0)
        );
        assert_eq!(
            ops(&run(ActionSequence::AirAnimal, &mut unit(EEUnitActionID::kActionContinueToBrake), sim_world)),
            vec![ActionNote::SetPhysicsOrder, ActionNote::UnitNextWaypoint]
        );
        assert_eq!(
            ops(&run(ActionSequence::AirAnimal, &mut unit(EEUnitActionID::kActionKill), sim_world))[0],
            ActionNote::ReleaseHealEffect
        );
    }

    #[test]
    fn landing_probes_follow_the_flight_order_and_only_advance_on_continuation() {
        let sim_world = &mut crate::World::new();
        assert_eq!(
            ops(&run(ActionSequence::Landable, &mut unit(EEUnitActionID::kActionFly), sim_world)),
            [
                ActionNote::SetPhysicsAction,
                ActionNote::SetPhysicsOrder,
                ActionNote::ClearArrived,
                ActionNote::ClearF220,
                ActionNote::FlyCheckPath
            ]
        );
        assert_eq!(
            ops(&run(ActionSequence::Landable, &mut unit(EEUnitActionID::kActionContinueToFly), sim_world)),
            [ActionNote::SetPhysicsOrder, ActionNote::UnitNextWaypoint, ActionNote::FlyCheckPath]
        );
    }

    #[test]
    fn the_landable() {
        let sim_world = &mut crate::World::new();
        // braking on a carrier approaches it first
        let mut m = unit(EEUnitActionID::kActionBrake);
        m.air_traffic_type = 4;
        assert_eq!(run(ActionSequence::Landable, &mut m, sim_world)[0], (ActionNote::ApproachCarrier, 0, 0));
        // taxiing: a cleared carrier plane takes off, else the next waypoint
        let mut m = unit(EEUnitActionID::kActionContinueToTaxi);
        m.air_traffic_type = 2;
        assert_eq!(
            ops(&run(ActionSequence::Landable, &mut m, sim_world)),
            vec![ActionNote::SetPhysicsOrder, ActionNote::UnitNextWaypoint]
        );
        m.log.clear();
        m.clearance_granted = true;
        assert_eq!(ops(&run(ActionSequence::Landable, &mut m, sim_world))[0], ActionNote::TakeOffFromCarrier);
        // an emergency: killed with few waypoints or no airport, else a landing request handled again
        let mut m = unit(EEUnitActionID::kActionEmergencyTakeoff);
        m.airport = Some(UnitHandle::fixture(1));
        m.waypoints = 3;
        assert_eq!(*run(ActionSequence::Landable, &mut m, sim_world).last().unwrap(), (ActionNote::Kill, 1, 0));
        m.log.clear();
        m.waypoints = 4;
        assert_eq!(
            run(ActionSequence::Landable, &mut m, sim_world)[2..].to_vec(),
            vec![
                (ActionNote::SetHomeBaseFound, 0, 0),
                (ActionNote::StartAction, EEUnitActionID::kActionRequestLanding as i64, 0),
                (ActionNote::ClassActionChanged, 0, 0)
            ]
        );
        // a landing request: no home base is a refusal (9); then the nearest airport or death; no heading after
        let mut m = unit(EEUnitActionID::kActionRequestLanding);
        assert_eq!(
            run(ActionSequence::Landable, &mut m, sim_world),
            vec![(ActionNote::FindNearestAirport, 0, 0), (ActionNote::Kill, 1, 0), (ActionNote::ClearHeading, 0, 0)]
        );
        let mut m = unit(EEUnitActionID::kActionRequestLanding);
        m.home_base = true;
        assert_eq!(
            ops(&run(ActionSequence::Landable, &mut m, sim_world)),
            vec![ActionNote::QueueLanding, ActionNote::ClearHeading]
        );
        // a bomber's attack: not commandable, a ground goal, then facing's order and the common handling
        let mut m = unit(EEUnitActionID::kActionAttackEnemyUnit);
        m.bomber = true;
        m.goal_kind = Some(EEUnitGoalKind::kGoalAttackUnit);
        assert_eq!(
            ops(&run(ActionSequence::Landable, &mut m, sim_world))[..4].to_vec(),
            vec![
                ActionNote::SetCommandable,
                ActionNote::BomberGroundGoal,
                ActionNote::SetPhysicsOrder,
                ActionNote::ReleaseHealEffect
            ]
        );
        let mut m = unit(EEUnitActionID::kActionFaceEnemyUnit);
        m.bomber = true;
        assert_eq!(ops(&run(ActionSequence::Landable, &mut m, sim_world))[0], ActionNote::SetPhysicsOrder);
        // running: a flying bomber becomes commandable
        let mut m = unit(EEUnitActionID::kActionRunFromAttacker);
        m.bomber = true;
        m.flight_time = 100;
        assert_eq!(ops(&run(ActionSequence::Landable, &mut m, sim_world))[0], ActionNote::MakeCommandable);
        // the contact: only without a heading, no common handling
        assert!(run(ActionSequence::Landable, &mut unit(EEUnitActionID::kActionCheckRange), sim_world).is_empty());
        let mut m = unit(EEUnitActionID::kActionShouldIFollowEnemyUnit);
        m.no_heading = true;
        assert_eq!(run(ActionSequence::Landable, &mut m, sim_world), vec![(ActionNote::ContactHere, 1, 0)]);
        // moving: the contact, the path, flying, the height
        let mut m = unit(EEUnitActionID::kActionPrepareToMove);
        m.no_heading = true;
        assert_eq!(
            ops(&run(ActionSequence::Landable, &mut m, sim_world)),
            vec![
                ActionNote::SetPhysicsAction,
                ActionNote::SetPhysicsOrder,
                ActionNote::DropPath,
                ActionNote::ContactHere,
                ActionNote::LandablePath,
                ActionNote::SetAnimation,
                ActionNote::HeightAtNextWaypoint
            ]
        );
        assert_eq!(
            run(ActionSequence::Landable, &mut unit(EEUnitActionID::kActionLand), sim_world)[0],
            (ActionNote::ApproachLanding, 1, 0)
        );
        assert_eq!(
            *run(ActionSequence::Landable, &mut unit(EEUnitActionID::kActionDying), sim_world).last().unwrap(),
            (ActionNote::DeathRoll, 1, 0)
        );
        assert_eq!(
            ops(&run(ActionSequence::Landable, &mut unit(EEUnitActionID::kActionIdle), sim_world))[0],
            ActionNote::ReleaseHealEffect
        );
    }

    #[test]
    fn the_planes() {
        let sim_world = &mut crate::World::new();
        // the airplane circles to its side; the planet spaceship by a draw
        let mut m = unit(EEUnitActionID::kActionCircle);
        m.waypoints = 2;
        assert_eq!(
            ops(&run(ActionSequence::Airplane, &mut m, sim_world)),
            vec![
                ActionNote::SetPhysicsAction,
                ActionNote::ClearArrived,
                ActionNote::ClearF220,
                ActionNote::DropPath,
                ActionNote::CircleSide,
                ActionNote::HeightHere,
                ActionNote::ClearHeading
            ]
        );
        let mut m = unit(EEUnitActionID::kActionCircle);
        m.random = 0.25;
        let actions = run(ActionSequence::PlanetSpaceship, &mut m, sim_world);
        assert!(actions.contains(&(ActionNote::SetPhysicsOrder, 0, 0)));
        assert!(!ops(&actions).contains(&ActionNote::DropPath));
        m.log.clear();
        m.waypoints = 1;
        let actions = ops(&run(ActionSequence::PlanetSpaceship, &mut m, sim_world));
        assert_eq!(
            &actions[..5],
            &[
                ActionNote::SetPhysicsAction,
                ActionNote::ClearArrived,
                ActionNote::ClearF220,
                ActionNote::DropPath,
                ActionNote::SetPhysicsOrder
            ]
        );
        assert_eq!(
            run(ActionSequence::Airplane, &mut unit(EEUnitActionID::kActionHoldingPattern), sim_world),
            vec![(ActionNote::SetPhysicsAction, 0, 0), (ActionNote::HoldingPattern, 0, 0)]
        );
        assert_eq!(
            run(ActionSequence::PlanetSpaceship, &mut unit(EEUnitActionID::kActionHoldingPattern), sim_world),
            vec![(ActionNote::SetPhysicsAction, 3, 0), (ActionNote::HoldingPattern, 1, 0)]
        );
        assert_eq!(
            run(ActionSequence::Airplane, &mut unit(EEUnitActionID::kActionCircleAirtrafficController), sim_world)[..2]
                .to_vec(),
            vec![(ActionNote::SetPhysicsAction, 0, 0), (ActionNote::SetPhysicsOrder, 0, 0)]
        );
        assert_eq!(
            ops(&run(
                ActionSequence::Airplane,
                &mut unit(EEUnitActionID::kActionSendParatrooperPlaneOffMap),
                sim_world
            )),
            vec![ActionNote::FlyOffMap]
        );
        // a dying planet spaceship: the sound first, the effect last; the rest the landable's
        let mut m = unit(EEUnitActionID::kActionDying);
        m.death_sound = true;
        m.death_effect = true;
        let log = ops(&run(ActionSequence::PlanetSpaceship, &mut m, sim_world));
        assert_eq!((log[0], *log.last().unwrap()), (ActionNote::DeathSound, ActionNote::DeathEffect));
        assert_eq!(
            ops(&run(ActionSequence::Airplane, &mut unit(EEUnitActionID::kActionTakeoff), sim_world)),
            vec![ActionNote::SetPhysicsOrder, ActionNote::Takeoff]
        );
    }
}

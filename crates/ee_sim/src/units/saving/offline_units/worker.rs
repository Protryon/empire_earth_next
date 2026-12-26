//! Pose, collision and animation state for mobile units, gates and buildings. The installed class owns the
//! physics model and linked script. Orders and group links are validated
//! separately against the unit roster.
use crate::ids::ClassId;
use crate::unit_ids::Domains;
use crate::unit_ids::EEUnitGoalKind;
use crate::world::unit_fields::TurnOrder;
use crate::{
    ids::ActionHandle,
    unit_ids::{EEUnitActionID, EEUnitCategory},
    units::{hidden::HiddenFlags, pm, script},
    world::{
        unit_fields::{EeUnitsComplexUnitFields as Fields, EeUnitsIgnoredTarget, EeUnitsTilePoint},
        Unit, UnitClass,
    },
    World,
};
use ee_base::{
    fs::{Error, FsFile, FsWrite, MemoryBuffer, Result},
    math::types::{Ge3DPoint, GeOrientation, U2DPointFloat},
};
use ee_data::known;
use ee_data::value_codecs::{orientation_load, orientation_save, point_3d_load, point_3d_save};

// The low two bits store the original variable count. Older workers only
// used the high bit for their ship data.
const SHIP_MOTION: u8 = 0x80;
const BOUNDED_TILES: u8 = 0x40;
const IGNORED_TARGETS: u8 = 0x20;
const TURRETS: u8 = 0x10;
const WEAPON_TAG: u8 = 0x08;
const FIRING_HIGH: u8 = 0x04;

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Worker {
    command: Option<(EEUnitActionID, u64)>,
    rot_time: i32,
    action: u32,
    order: TurnOrder,
    velocity: f32,
    rotation: GeOrientation,
    angular_velocity: GeOrientation,
    position: U2DPointFloat,
    last: Ge3DPoint,
    height: f32,
    push: [f32; 2],
    push_immune: u32,
    collision_radius: f32,
    collision_time: f32,
    collidable: i32,
    contact: Option<Contact>,
    facing: u32,
    formation_rank: i32,
    formation_slot: u32,
    animation: u32,
    animation_time: u32,
    animation_fraction: f32,
    next_frame: i32,
    paused: bool,
    citizen: bool,
    moved: bool,
    // A cleared effect is -1. Zero-initialized actors still run the release
    // path on their next order, so preserve these two states separately.
    heal_cleared: bool,
    conversion_cleared: bool,
    pub(super) path_requests: i32,
    ai_state: i32,
    variables: Vec<i32>,
    ship: Option<ShipMotion>,
    bounded_tiles: Vec<EeUnitsTilePoint>,
    // Ignore records are observations, not holders. IDs may be stale, and
    // looking up an expired entry discards its entire suffix in this order.
    ignored: Vec<EeUnitsIgnoredTarget>,
    // Native model repair resizes the live array without rewriting the file count.
    saved_turrets: i32,
    weapon_tag: u32,
    firing_high: bool,
    angles: Vec<f32>,
}

#[derive(Clone, Debug, PartialEq)]
struct ShipMotion {
    water_state: i32,
    bob_phase: f32,
}

// Path requests latch the initial heading and position. Arrival and sidestep
// checks also read the collision state after the search has completed.
#[derive(Clone, Debug, PartialEq)]
struct Contact {
    location: Ge3DPoint,
    heading: f32,
    tile: EeUnitsTilePoint,
    state: u16,
}

impl Contact {
    fn present(&self) -> bool {
        self.tile != EeUnitsTilePoint::default()
            || self.state != 0
            || [self.location.x, self.location.y, self.location.z, self.heading].into_iter().any(|v| v.to_bits() != 0)
    }

    fn valid(&self) -> bool {
        self.present()
            && [self.location.x, self.location.y, self.location.z, self.heading].into_iter().all(f32::is_finite)
    }
}

// Units created by a scenario have motion fields before starting a
// movement command. A newly allocated path point may also lack a command.
fn unscripted(class: &UnitClass) -> bool {
    class.fields.unit_type == known::unit::PATHPOINT || class.fields.category == EEUnitCategory::kUnitCategoryLand
}

fn has_ship_motion(category: EEUnitCategory) -> bool {
    use EEUnitCategory::*;
    matches!(category, kUnitCategoryNaval | kUnitCategoryNavalCitizen | kUnitCategorySubmergedNaval)
}

fn supports(class: &UnitClass) -> bool {
    // Native patrol points have complex state and a registered idle command
    // even though the database row is ambient and has no physics model.
    if class.fields.unit_type == known::unit::PATHPOINT {
        return class.fields.category == EEUnitCategory::kUnitCategoryAmbient
            && class.fields.is_complex == 0
            && class.links.physics_model.is_none();
    }
    if class.fields.is_complex != 1 {
        return false;
    }
    let physics = class.links.physics_model;
    match class.fields.category {
        EEUnitCategory::kUnitCategoryProjectile | EEUnitCategory::kUnitCategoryBomb => {
            physics == Some(pm::Kind::Projectile)
        }
        EEUnitCategory::kUnitCategoryBuilding | EEUnitCategory::kUnitCategoryGate => {
            physics == Some(pm::Kind::Building)
        }
        EEUnitCategory::kUnitCategorySubmergedNaval => {
            class.fields.domains == Domains::SEA && physics == Some(pm::Kind::SubmergedNaval)
        }
        EEUnitCategory::kUnitCategoryNaval | EEUnitCategory::kUnitCategoryNavalCitizen => {
            class.fields.domains == Domains::SEA && physics == Some(pm::Kind::Naval)
        }
        EEUnitCategory::kUnitCategoryLandCitizen
        | EEUnitCategory::kUnitCategoryLandTransport
        | EEUnitCategory::kUnitCategoryLand
        | EEUnitCategory::kUnitCategoryLandPriest => {
            class.fields.domains.has(Domains::LAND) && physics == Some(pm::Kind::Land)
        }
        _ => super::flight::supports(class),
    }
}

impl Worker {
    pub(super) fn bob_phase(&self) -> Option<f32> {
        self.ship.as_ref().map(|s| s.bob_phase)
    }

    pub(super) fn hidden_flags(&self) -> HiddenFlags {
        if self.moved {
            HiddenFlags::MOVED
        } else {
            HiddenFlags::default()
        }
    }

    pub(super) fn capture(world: &World, u: &Unit) -> std::result::Result<Option<Box<Self>>, &'static str> {
        let Some(class) = u
            .unit
            .unit_class
            .and_then(|id| world.class(id))
            .filter(|c| supports(c) || (u.complex.command.is_none() && unscripted(c)))
        else {
            return Ok(None);
        };
        let cx = &u.complex;
        let command = if let Some(handle) = cx.command {
            let kind = script::registered_command(world, Some(handle)).ok_or("unregistered worker command")?;
            let (owned, hash) = script::command_signature(world, class, kind).ok_or("missing movement script")?;
            if owned != handle {
                return Err("foreign worker command");
            }
            Some((kind, hash))
        } else {
            None
        };
        let contact = Contact {
            location: cx.initial_contact_location,
            heading: cx.initial_contact_heading,
            tile: cx.collision_tile,
            state: cx.collision_state,
        };
        let mut value = Self {
            contact: contact.present().then_some(contact),
            command,
            rot_time: cx.rotting_away_time,
            action: cx.current_physics_action,
            order: cx.current_physics_order,
            velocity: cx.velocity,
            rotation: cx.orientation,
            angular_velocity: cx.angular_velocity,
            position: cx.u0dc,
            last: cx.last_map_position,
            height: cx.height,
            push: [cx.push_velocity_x, cx.push_velocity_y],
            push_immune: cx.push_immune_until,
            collision_radius: cx.collision_radius,
            collision_time: cx.collision_resolution_count,
            collidable: cx.is_collidable,
            facing: cx.facing,
            formation_rank: cx.formation_rank,
            formation_slot: cx.formation_slot,
            animation: cx.animation,
            animation_time: cx.animation_time,
            animation_fraction: cx.animation_fraction,
            next_frame: cx.next_frame,
            paused: cx.is_animation_paused,
            citizen: cx.is_citizen,
            heal_cleared: cx.heal_effect.value == u32::MAX,
            conversion_cleared: cx.conversion_effect.value == u32::MAX,
            moved: u.hidden_flags.get().moved(),
            path_requests: cx.num_path_requests,
            ai_state: cx.ai_state,
            variables: cx.unit_variables.clone(),
            bounded_tiles: cx.bounded_path_tiles.clone(),
            ignored: cx.ignored_targets.clone(),
            saved_turrets: cx.num_turret_angles,
            weapon_tag: cx.weapon_tag_point,
            firing_high: cx.is_firing_high,
            angles: cx.turret_angles.clone(),
            ship: None,
        };
        let ship = has_ship_motion(class.fields.category);
        // An untouched ship already fits the legacy idle row.
        if value == Self::default()
            && (!ship || (cx.water_state == 0 && cx.f220.to_bits() == 0 && cx.exiting_unit_id != -1))
        {
            return Ok(None);
        }
        if ship {
            value.ship = Some(ShipMotion { water_state: cx.water_state, bob_phase: cx.f220 });
        }
        if !value.angles.is_empty() {
            value.check_turrets(world, u.unit.stats)?;
        }
        value.validate().map_err(|_| "invalid worker movement")?;
        Ok(Some(Box::new(value)))
    }

    pub(super) fn accepts_class(&self, unit_type: ClassId, category: EEUnitCategory) -> bool {
        if self.ship.is_some() != has_ship_motion(category) {
            return false;
        }
        if unit_type == known::unit::PATHPOINT {
            return self.ship.is_none()
                && !self.citizen
                && self.command.is_none_or(|(action, _)| {
                    category == EEUnitCategory::kUnitCategoryAmbient && action == EEUnitActionID::kActionIdle
                });
        }
        use EEUnitActionID::*;
        match category {
            EEUnitCategory::kUnitCategoryLandCitizen => self.command.is_none_or(|(kind, _)| {
                // A worker can die or consider pursuit during an attack.
                // Both preserve the citizen bit and the ongoing animation.
                if matches!(
                    kind,
                    kActionDying
                        | kActionShouldIFollowEnemyUnit
                        | kActionShouldIReturnToInitialContactLocation
                        | kActionCheckBuildSiteVisibility
                        | kActionCheckBuildSiteValidity
                        | kActionCheckForOpenPosition
                        | kActionGetContainerProgress
                        | kActionCheckOwner
                        | kActionInsufficientResources
                        | kActionSpecialLocation
                        | kActionUnderAttack
                        | kActionCheckRepairSiteAccessibility
                        | kActionTaskSmartCitizen
                        | kActionReacquireEnemyUnit
                        | kActionRepathAroundObstacle
                ) {
                    return self.citizen;
                }
                ![
                    kActionRetaliateAgainstAttacker,
                    kActionLookForHealee,
                    kActionUnloadTransport,
                    kActionPickedUpLoadableUnits,
                    kActionTrackEnemyUnit,
                    kActionDead,
                    kActionFly,
                    kActionContinueToFly,
                    kActionCircle,
                    kActionClosed,
                    kActionOpen,
                    kActionOpening,
                    kActionClosing,
                ]
                .contains(&kind)
            }),
            // Impact can run a death animation and either countdown before
            // the final action. These steps still use projectile physics.
            EEUnitCategory::kUnitCategoryProjectile | EEUnitCategory::kUnitCategoryBomb => {
                !self.citizen
                    && self.command.is_none_or(|(kind, _)| {
                        [kActionAdvance, kActionDying, kActionResourcesRotting, kActionUnitRotting, kActionDead]
                            .contains(&kind)
                    })
            }
            EEUnitCategory::kUnitCategoryNavalCitizen => self.command.is_none_or(|(kind, _)| {
                if matches!(
                    kind,
                    kActionRepathAroundObstacle
                        | kActionTurnToUnitFacing
                        | kActionDying
                        | kActionUnitRotting
                        | kActionResourcesRotting
                ) {
                    return self.citizen;
                }
                [
                    kActionIdle,
                    kActionAdvance,
                    kActionPrepareToMove,
                    kActionGetNextMoveWaypoint,
                    kActionReacquireGoal,
                    kActionLookForEnemies,
                ]
                .contains(&kind)
                    || Self::gather_action(kind)
            }),
            EEUnitCategory::kUnitCategoryBuilding => {
                !self.citizen
                    && self.command.is_none_or(|(kind, _)| {
                        matches!(
                            kind,
                            kActionIdle
                                | kActionTrackEnemyUnit
                                | kActionReacquireGoal
                                | kActionUnderAttack
                                | kActionAttackEnemyUnit
                                | kActionPickedUpLoadableUnits
                                | kActionResourcesRotting
                                | kActionDying
                                | kActionUnitRotting
                        )
                    })
            }
            EEUnitCategory::kUnitCategorySubmergedNaval => {
                !self.citizen
                    && self
                        .command
                        .is_none_or(|(kind, _)| matches!(kind, kActionIdle | kActionLookForEnemies | kActionAdvance))
            }
            EEUnitCategory::kUnitCategoryLandPriest => {
                !self.citizen && self.command.is_none_or(|(kind, _)| kind == kActionIdle)
            }
            EEUnitCategory::kUnitCategoryGate => {
                !self.citizen
                    && self.command.is_none_or(|(kind, _)| {
                        [kActionIdle, kActionClosed, kActionOpen, kActionOpening, kActionClosing].contains(&kind)
                    })
            }
            EEUnitCategory::kUnitCategoryAirAnimal => {
                !self.citizen
                    && self.command.is_none_or(|(kind, _)| {
                        [kActionIdle, kActionFly, kActionContinueToFly, kActionCircle].contains(&kind)
                    })
            }
            EEUnitCategory::kUnitCategoryLand
            | EEUnitCategory::kUnitCategoryLandTransport
            | EEUnitCategory::kUnitCategoryNaval => {
                !self.citizen
                    && self.command.is_none_or(|(kind, _)| {
                        [kActionIdle, kActionAdvance, kActionPrepareToMove, kActionGetNextMoveWaypoint]
                            .into_iter()
                            .any(|id| id == kind)
                            || (matches!(
                                category,
                                EEUnitCategory::kUnitCategoryLand | EEUnitCategory::kUnitCategoryNaval
                            ) && [
                                kActionGetNextPatrolPoint,
                                kActionFindUnexploredArea,
                                kActionShouldIReturnToInitialContactLocation,
                                kActionReacquireGoal,
                                kActionReacquireEnemyUnit,
                                kActionInitialAttackState,
                                kActionResourcesRotting,
                                kActionResourcesDepleting,
                                kActionUnitRotting,
                                // Death animations precede rotting on land and at sea.
                                kActionDying,
                                kActionCheckRange,
                                kActionAttackEnemyUnit,
                                kActionWaitForReload,
                                kActionFaceEnemyUnit,
                                kActionShouldIFollowEnemyUnit,
                                kActionLookForEnemies,
                                kActionTurnToUnitFacing,
                            ]
                            .contains(&kind))
                            || (category == EEUnitCategory::kUnitCategoryLand
                                && matches!(
                                    kind,
                                    kActionDead
                                        | kActionRetaliateAgainstAttacker
                                        | kActionLookForHealee
                                        | kActionTurnToFaceHealee
                                        | kActionHealUnit
                                        | kActionRepathAroundObstacle
                                ))
                            || (category == EEUnitCategory::kUnitCategoryLandTransport
                                && kind == kActionUnloadTransport)
                    })
            }
            kind if super::flight::domain(kind).is_some() => {
                !self.citizen && self.command.is_none_or(|(action, _)| action == kActionIdle)
            }
            _ => false,
        }
    }

    pub(super) fn checking_container(&self) -> bool {
        matches!(self.command, Some((EEUnitActionID::kActionGetContainerProgress, _)))
    }

    pub(super) fn accepts_goal(&self, category: EEUnitCategory, goal: Option<EEUnitGoalKind>) -> bool {
        use EEUnitActionID::*;
        let Some((kind, _)) = self.command else {
            return true;
        };
        use EEUnitGoalKind::*;
        match kind {
            kActionGetNextPatrolPoint => goal == Some(kGoalPatrol),
            kActionFindUnexploredArea => goal == Some(kGoalExplore),
            kActionUnloadTransport => goal == Some(kGoalUnloadTransport),
            kActionCheckForOpenPosition => goal == Some(kGoalGather),
            // A building can resume its incoming garrison order. Mobile
            // units also reacquire orders without an active goal.
            kActionReacquireGoal if category == EEUnitCategory::kUnitCategoryBuilding => {
                goal == Some(kGoalLoadGarrison)
            }
            kActionRepairBuilding
            | kActionInsufficientResources
            | kActionCheckOwner
            | kActionMoveToRepairSite
            | kActionWaitForBuildSiteToClear
            | kActionCheckRepairSiteAccessibility
            | kActionTaskSmartCitizen => goal == Some(kGoalBuildRepair),
            // The order can change before the worker finishes its previous command.
            kActionCheckBuildSiteVisibility | kActionCheckBuildSiteValidity => {
                matches!(goal, Some(kGoalBuildRepair | kGoalLocation))
            }
            kActionSpecialLocation => goal == Some(kGoalLocation),
            kActionMoveToStorage if goal == Some(kGoalBuildRepair) => self.citizen && self.ship.is_none(),
            kActionGetContainerProgress
            | kActionLoadIntoContainer
            | kActionReacquireLoadContainer
            | kActionWaitForTransport
            | kActionCannotReachContainer => matches!(goal, Some(kGoalLoadTransport | kGoalLoadGarrison)),
            kActionPickedUpLoadableUnits => goal == Some(kGoalLoadGarrison),
            kActionAttackLocation => goal == Some(kGoalAttackGround),
            kActionAttackEnemyUnit
            | kActionFaceEnemyUnit
            | kActionTrackEnemyUnit
            | kActionShouldIFollowEnemyUnit
            | kActionReacquireEnemyUnit => goal == Some(kGoalAttackUnit),
            kActionInitialAttackState | kActionCheckRange | kActionWaitForReload => {
                matches!(goal, Some(kGoalAttackGround | kGoalAttackUnit))
            }
            kActionTurnToFaceHealee | kActionHealUnit => goal == Some(kGoalHealUnit),
            kActionRepathAroundObstacle => goal.is_some(),
            other if Self::gather_action(other) => goal == Some(kGoalGather),
            _ => true,
        }
    }

    fn gather_action(kind: EEUnitActionID) -> bool {
        use EEUnitActionID::*;
        [
            kActionHasResourceGoal,
            kActionCheckPreviousResource,
            kActionGatherResource,
            kActionMoveToResource,
            kActionMoveToStorage,
            kActionAddResourceToStorage,
            kActionFindNewResource,
            kActionFindStorage,
            kActionFindNewStorage,
            kActionWaitForOpenPosition,
            kActionMoveToWaitingArea,
            kActionNotifyWaitingCitizen,
            kActionCheckResourceCapacity,
            kActionCheckStorageAccessibility,
            kActionCheckResourceAccessibility,
        ]
        .into_iter()
        .any(|id| id == kind)
    }
    /// Even the final command needs the correct ship and citizen fields.
    pub(super) fn dead_motion(&self, unit_type: ClassId, category: EEUnitCategory) -> bool {
        unit_type != known::unit::PATHPOINT
            && self.ship.is_some() == has_ship_motion(category)
            && self.citizen
                == matches!(
                    category,
                    EEUnitCategory::kUnitCategoryLandCitizen | EEUnitCategory::kUnitCategoryNavalCitizen
                )
            && self.dead()
    }

    pub(super) fn dead(&self) -> bool {
        matches!(self.command, Some((EEUnitActionID::kActionDead, _)))
    }

    pub(super) fn resources_rotting(&self) -> bool {
        matches!(self.command, Some((EEUnitActionID::kActionResourcesRotting, _)))
    }

    fn rotting(&self) -> bool {
        self.command.is_some_and(|(kind, _)| {
            kind == EEUnitActionID::kActionResourcesRotting || kind == EEUnitActionID::kActionUnitRotting
        })
    }

    fn validate(&self) -> Result<()> {
        use EEUnitActionID::*;
        let actions = [
            kActionCheckBuildSiteVisibility,
            kActionCheckBuildSiteValidity,
            kActionCheckForOpenPosition,
            kActionCheckOwner,
            kActionInsufficientResources,
            kActionSpecialLocation,
            kActionRetaliateAgainstAttacker,
            kActionUnderAttack,
            kActionLookForHealee,
            kActionTaskSmartCitizen,
            kActionPickedUpLoadableUnits,
            kActionReacquireEnemyUnit,
            kActionRepathAroundObstacle,
            kActionReacquireGoal,
            kActionResourcesRotting,
            kActionResourcesDepleting,
            kActionIdle,
            // Land units can run this decision during disengagement.
            // The original contact is in the movement row, independent of a goal.
            kActionShouldIReturnToInitialContactLocation,
            kActionFaceEnemyUnit,
            kActionShouldIFollowEnemyUnit,
            kActionLookForEnemies,
            kActionWaitForReload,
            kActionTrackEnemyUnit,
            kActionTurnToUnitFacing,
            kActionUnitRotting,
            kActionDead,
            kActionDying,
            kActionClosed,
            kActionOpen,
            kActionOpening,
            kActionClosing,
            kActionFly,
            kActionContinueToFly,
            kActionCircle,
            kActionAdvance,
            kActionPrepareToMove,
            kActionGetNextMoveWaypoint,
            kActionGetNextPatrolPoint,
            kActionUnloadTransport,
            kActionFindUnexploredArea,
            kActionAttackLocation,
            kActionAttackEnemyUnit,
            kActionInitialAttackState,
            kActionCheckRange,
            kActionTurnToFaceHealee,
            kActionHealUnit,
            kActionCheckRepairSiteAccessibility,
            kActionRepairBuilding,
            kActionMoveToRepairSite,
            kActionWaitForBuildSiteToClear,
            kActionGetContainerProgress,
            kActionLoadIntoContainer,
            kActionReacquireLoadContainer,
            kActionWaitForTransport,
            kActionCannotReachContainer,
        ];
        if self.command.is_some_and(|(kind, _)| !actions.contains(&kind) && !Self::gather_action(kind))
            || self.contact.as_ref().is_some_and(|c| !c.valid())
            // Resources accumulate up to one four-second interval. Corpses
            // count down from a class-specific lifetime that can be longer.
            || self.rot_time < 0
            || (self.rot_time > 4000 && self.resources_rotting())
            || (self.rot_time != 0 && !self.rotting())
            || self.action > 6
            || self.ship.as_ref().is_some_and(|s| {
                !(0..=3).contains(&s.water_state)
                    || !s.bob_phase.is_finite()
                    || s.bob_phase.abs() > std::f32::consts::TAU
            })
            || self.saved_turrets < 0
            || (self.angles.is_empty() && self.saved_turrets != 0)
            || i32::try_from(self.angles.len()).is_err()
            || self.angles.iter().any(|a| !a.is_finite())
            || self.variables.len() > 3
            || u32::try_from(self.bounded_tiles.len()).is_err()
            || u32::try_from(self.ignored.len()).is_err()
            || ![
                self.velocity,
                self.rotation.yaw,
                self.rotation.pitch,
                self.rotation.roll,
                self.angular_velocity.yaw,
                self.angular_velocity.pitch,
                self.angular_velocity.roll,
                self.position.x,
                self.position.y,
                self.last.x,
                self.last.y,
                self.last.z,
                self.height,
                self.push[0],
                self.push[1],
                self.collision_radius,
                self.collision_time,
                self.animation_fraction,
            ]
            .into_iter()
            .all(f32::is_finite)
        {
            return Err(Error::Failed);
        }
        Ok(())
    }

    pub(super) fn has_turrets(&self) -> bool {
        !self.angles.is_empty()
    }

    pub(super) fn check_turrets(
        &self,
        world: &World,
        stats: Option<crate::ids::StatsHandle>,
    ) -> std::result::Result<(), &'static str> {
        let model = stats.and_then(|s| world.upgrade(s)).ok_or("missing turret stats")?.links.model;
        if world.graphics().turret_count(model) != self.angles.len() {
            return Err("turret mount mismatch");
        }
        Ok(())
    }

    pub(super) fn resolve(
        &self,
        world: &World,
        class: &UnitClass,
    ) -> std::result::Result<Option<ActionHandle>, &'static str> {
        if self.command.is_none() && unscripted(class) {
            return Ok(None);
        }
        if !supports(class) {
            return Err("missing worker physics");
        }
        let Some((kind, hash)) = self.command else { return Ok(None) };
        let (handle, signature) = script::command_signature(world, class, kind).ok_or("missing worker command")?;
        if hash != signature {
            return Err("worker script mismatch");
        }
        Ok(Some(handle))
    }

    pub(super) fn apply(&self, cx: &mut Fields) {
        cx.rotting_away_time = self.rot_time;
        if let Some(ship) = &self.ship {
            cx.water_state = ship.water_state;
            cx.f220 = ship.bob_phase;
        }
        cx.current_physics_action = self.action;
        cx.current_physics_order = self.order;
        cx.velocity = self.velocity;
        cx.orientation = self.rotation;
        cx.angular_velocity = self.angular_velocity;
        cx.u0dc = self.position;
        cx.last_map_position = self.last;
        cx.height = self.height;
        [cx.push_velocity_x, cx.push_velocity_y] = self.push;
        cx.push_immune_until = self.push_immune;
        cx.collision_radius = self.collision_radius;
        cx.collision_resolution_count = self.collision_time;
        cx.is_collidable = self.collidable;
        if let Some(c) = &self.contact {
            cx.initial_contact_location = c.location;
            cx.initial_contact_heading = c.heading;
            cx.collision_tile = c.tile;
            cx.collision_state = c.state;
        }
        cx.facing = self.facing;
        cx.formation_rank = self.formation_rank;
        cx.formation_slot = self.formation_slot;
        cx.animation = self.animation;
        cx.animation_time = self.animation_time;
        cx.animation_fraction = self.animation_fraction;
        cx.next_frame = self.next_frame;
        cx.is_animation_paused = self.paused;
        cx.is_citizen = self.citizen;
        if self.heal_cleared {
            cx.heal_effect.value = u32::MAX;
        }
        if self.conversion_cleared {
            cx.conversion_effect.value = u32::MAX;
        }
        cx.num_path_requests = self.path_requests;
        cx.ai_state = self.ai_state;
        cx.unit_variables.clone_from(&self.variables);
        cx.bounded_path_tiles.clone_from(&self.bounded_tiles);
        cx.ignored_targets.clone_from(&self.ignored);
        cx.num_turret_angles = self.saved_turrets;
        cx.weapon_tag_point = self.weapon_tag;
        cx.is_firing_high = self.firing_high;
        cx.turret_angles.clone_from(&self.angles);
    }

    pub(super) fn write(&self, f: &mut MemoryBuffer) -> Result<()> {
        f.write_u8(
            u8::from(self.command.is_some())
                | (u8::from(self.paused) << 1)
                | (u8::from(self.citizen) << 2)
                | (u8::from(self.moved) << 3)
                | (u8::from(self.contact.is_some()) << 4)
                | (u8::from(self.heal_cleared) << 5)
                | (u8::from(self.conversion_cleared) << 6)
                | (u8::from(self.path_requests != 0) << 7),
        )?;
        if self.path_requests != 0 {
            f.write_i32(self.path_requests)?;
        }
        if let Some((kind, hash)) = self.command {
            f.write_u32(kind as u32)?;
            f.write_u32(hash as u32)?;
            f.write_u32((hash >> 32) as u32)?;
        }
        if let Some(c) = &self.contact {
            point_3d_save(&c.location, f)?;
            f.write_f32(c.heading)?;
            f.write_i32(c.tile.x)?;
            f.write_i32(c.tile.y)?;
            f.write_u16(c.state)?;
        }
        f.write_u32(self.action)?;
        f.write_u32(self.order.raw())?;
        f.write_f32(self.velocity)?;
        orientation_save(&self.rotation, f)?;
        orientation_save(&self.angular_velocity, f)?;
        f.write_f32(self.position.x)?;
        f.write_f32(self.position.y)?;
        point_3d_save(&self.last, f)?;
        f.write_f32(self.height)?;
        for v in self.push {
            f.write_f32(v)?;
        }
        f.write_u32(self.push_immune)?;
        f.write_f32(self.collision_radius)?;
        f.write_f32(self.collision_time)?;
        f.write_i32(self.collidable)?;
        f.write_u32(self.facing)?;
        f.write_i32(self.formation_rank)?;
        f.write_u32(self.formation_slot)?;
        f.write_u32(self.animation)?;
        f.write_u32(self.animation_time)?;
        f.write_f32(self.animation_fraction)?;
        f.write_i32(self.next_frame)?;
        f.write_i32(self.ai_state)?;
        let mut tail = self.variables.len() as u8;
        if self.ship.is_some() {
            tail |= SHIP_MOTION;
        }
        if !self.bounded_tiles.is_empty() {
            tail |= BOUNDED_TILES;
        }
        if !self.ignored.is_empty() {
            tail |= IGNORED_TARGETS;
        }
        if self.has_turrets() {
            tail |= TURRETS;
        }
        if self.weapon_tag != 0 {
            tail |= WEAPON_TAG;
        }
        if self.firing_high {
            tail |= FIRING_HIGH;
        }
        f.write_u8(tail)?;
        for &v in &self.variables {
            f.write_i32(v)?;
        }
        if let Some(ship) = &self.ship {
            f.write_u8(ship.water_state as u8)?;
            f.write_f32(ship.bob_phase)?;
        }
        // Only the resource rot action accumulates the remainder of a
        // four-second interval. Existing movement rows keep their layout.
        if self.rotting() {
            f.write_i32(self.rot_time)?;
        }
        if !self.bounded_tiles.is_empty() {
            f.write_u32(self.bounded_tiles.len() as u32)?;
            for tile in &self.bounded_tiles {
                f.write_i32(tile.x)?;
                f.write_i32(tile.y)?;
            }
        }
        if !self.ignored.is_empty() {
            f.write_u32(self.ignored.len() as u32)?;
            for target in &self.ignored {
                f.write_i32(target.tile_x)?;
                f.write_i32(target.tile_y)?;
                f.write_i32(target.from_x)?;
                f.write_i32(target.from_y)?;
                f.write_u32(target.unit_id)?;
                f.write_u32(target.time)?;
            }
        }
        if self.has_turrets() {
            f.write_i32(self.saved_turrets)?;
            f.write_u32(self.angles.len() as u32)?;
            for &angle in &self.angles {
                f.write_f32(angle)?;
            }
        }
        if self.weapon_tag != 0 {
            f.write_u32(self.weapon_tag)?;
        }
        Ok(())
    }

    pub(super) fn read(f: &mut MemoryBuffer) -> Result<Self> {
        let flags = f.read_u8()?;
        let path_requests = if flags & 128 != 0 {
            let count = f.read_i32()?;
            if count == 0 {
                return Err(Error::Failed);
            }
            count
        } else {
            0
        };
        let command = if flags & 1 != 0 {
            let kind = EEUnitActionID::from_id(f.read_u32()?).ok_or(Error::Failed)?;
            let hash = u64::from(f.read_u32()?) | (u64::from(f.read_u32()?) << 32);
            Some((kind, hash))
        } else {
            None
        };
        let contact = if flags & 16 != 0 {
            Some(Contact {
                location: point_3d_load(f)?,
                heading: f.read_f32()?,
                tile: EeUnitsTilePoint { x: f.read_i32()?, y: f.read_i32()? },
                state: f.read_u16()?,
            })
        } else {
            None
        };
        let mut worker = Self {
            path_requests,
            contact,
            command,
            rot_time: 0,
            action: f.read_u32()?,
            order: TurnOrder::from_raw(f.read_u32()?).ok_or(Error::Failed)?,
            velocity: f.read_f32()?,
            rotation: orientation_load(f)?,
            angular_velocity: orientation_load(f)?,
            position: U2DPointFloat { x: f.read_f32()?, y: f.read_f32()? },
            last: point_3d_load(f)?,
            height: f.read_f32()?,
            push: [f.read_f32()?, f.read_f32()?],
            push_immune: f.read_u32()?,
            collision_radius: f.read_f32()?,
            collision_time: f.read_f32()?,
            collidable: f.read_i32()?,
            facing: f.read_u32()?,
            formation_rank: f.read_i32()?,
            formation_slot: f.read_u32()?,
            animation: f.read_u32()?,
            animation_time: f.read_u32()?,
            animation_fraction: f.read_f32()?,
            next_frame: f.read_i32()?,
            paused: flags & 2 != 0,
            citizen: flags & 4 != 0,
            moved: flags & 8 != 0,
            heal_cleared: flags & 32 != 0,
            conversion_cleared: flags & 64 != 0,
            ai_state: f.read_i32()?,
            variables: Vec::new(),
            bounded_tiles: Vec::new(),
            ignored: Vec::new(),
            saved_turrets: 0,
            weapon_tag: 0,
            firing_high: false,
            angles: Vec::new(),
            ship: None,
        };
        let flags = f.read_u8()?;
        let count = flags & 3;
        worker.firing_high = flags & FIRING_HIGH != 0;
        worker.variables = (0..count).map(|_| f.read_i32()).collect::<Result<_>>()?;
        if flags & SHIP_MOTION != 0 {
            worker.ship = Some(ShipMotion { water_state: i32::from(f.read_u8()?), bob_phase: f.read_f32()? });
        }
        if worker.rotting() {
            worker.rot_time = f.read_i32()?;
        }
        if flags & BOUNDED_TILES != 0 {
            for _ in 0..list_count(f, 8)? {
                worker.bounded_tiles.push(EeUnitsTilePoint { x: f.read_i32()?, y: f.read_i32()? });
            }
        }
        if flags & IGNORED_TARGETS != 0 {
            for _ in 0..list_count(f, 24)? {
                worker.ignored.push(EeUnitsIgnoredTarget {
                    tile_x: f.read_i32()?,
                    tile_y: f.read_i32()?,
                    from_x: f.read_i32()?,
                    from_y: f.read_i32()?,
                    unit_id: f.read_u32()?,
                    time: f.read_u32()?,
                });
            }
        }
        if flags & TURRETS != 0 {
            worker.saved_turrets = f.read_i32()?;
            for _ in 0..list_count(f, 4)? {
                worker.angles.push(f.read_f32()?);
            }
        }
        if flags & WEAPON_TAG != 0 {
            worker.weapon_tag = f.read_u32()?;
            if worker.weapon_tag == 0 {
                return Err(Error::Failed);
            }
        }
        if worker == Self::default() {
            return Err(Error::Failed);
        }
        worker.validate()?;
        Ok(worker)
    }
}

// An empty list has no flag or payload. Reject impossible lengths before allocation.
fn list_count(file: &mut MemoryBuffer, stride: usize) -> Result<usize> {
    let n = file.read_u32()? as usize;
    if n == 0 || n > file.length().saturating_sub(file.position() as usize) / stride {
        return Err(Error::Failed);
    }
    Ok(n)
}

#[test]
fn following_an_enemy_needs_a_live_attack_order() {
    use EEUnitCategory::*;
    use EEUnitGoalKind::*;
    let worker = Worker {
        command: Some((EEUnitActionID::kActionShouldIFollowEnemyUnit, 1)),
        citizen: true,
        ..Default::default()
    };
    assert!(worker.validate().is_ok());
    assert!(worker.accepts_class(known::unit::CITIZEN, kUnitCategoryLandCitizen));
    assert!(!worker.accepts_class(known::unit::CITIZEN, kUnitCategoryBuilding));
    assert!(worker.accepts_goal(kUnitCategoryLandCitizen, Some(kGoalAttackUnit)));
    assert!(!worker.accepts_goal(kUnitCategoryLandCitizen, Some(kGoalAttackGround)));
    assert!(!worker.accepts_goal(kUnitCategoryLandCitizen, Some(kGoalGather)));
    assert!(!worker.accepts_goal(kUnitCategoryLandCitizen, None));

    let land = Worker { citizen: false, ..worker };
    assert!(!land.accepts_class(known::unit::CITIZEN, kUnitCategoryLandCitizen));
    assert!(land.accepts_class(ClassId::new(31), kUnitCategoryLand));
    assert!(!land.accepts_class(ClassId::new(31), kUnitCategoryLandTransport));
    let ship = Worker { ship: Some(ShipMotion { water_state: 1, bob_phase: 0.25 }), ..land };
    assert!(ship.accepts_class(ClassId::new(123), kUnitCategoryNaval));
    assert!(!ship.accepts_class(ClassId::new(123), kUnitCategoryNavalCitizen));
}

#[test]
fn active_patrol_commands_require_the_current_route_and_a_capable_actor() {
    use EEUnitActionID::kActionGetNextPatrolPoint;
    let worker = Worker { command: Some((kActionGetNextPatrolPoint, 1)), ..Default::default() };
    assert!(worker.validate().is_ok());
    assert!(worker.accepts_class(ClassId::new(31), EEUnitCategory::kUnitCategoryLand));
    assert!(!worker.accepts_class(ClassId::new(31), EEUnitCategory::kUnitCategoryLandTransport));
    assert!(!worker.accepts_class(known::unit::PATHPOINT, EEUnitCategory::kUnitCategoryLand));
    assert!(!worker.accepts_goal(EEUnitCategory::kUnitCategoryLand, None));
    assert!(!worker.accepts_goal(EEUnitCategory::kUnitCategoryLand, Some(EEUnitGoalKind::kGoalExplore)));
    assert!(worker.accepts_goal(EEUnitCategory::kUnitCategoryLand, Some(EEUnitGoalKind::kGoalPatrol)));
    assert!(!worker.accepts_class(ClassId::new(123), EEUnitCategory::kUnitCategoryNaval));
    let ship = Worker { ship: Some(ShipMotion { water_state: 1, bob_phase: 0.25 }), ..worker };
    assert!(ship.accepts_class(ClassId::new(123), EEUnitCategory::kUnitCategoryNaval));
    assert!(!ship.accepts_class(ClassId::new(123), EEUnitCategory::kUnitCategoryLand));
    assert!(!ship.accepts_goal(EEUnitCategory::kUnitCategoryNaval, None));
}

#[test]
fn land_death_retains_the_action_before_rotting() {
    use EEUnitCategory::*;
    let mut worker = Worker {
        command: Some((EEUnitActionID::kActionDying, 121)),
        animation_time: 42,
        animation_fraction: 0.5,
        paused: true,
        ..Default::default()
    };
    let mut f = MemoryBuffer::new(256, true, 1);
    worker.write(&mut f).unwrap();
    let mut saved = MemoryBuffer::over(f.contents().into(), 256, true);
    assert_eq!(Worker::read(&mut saved).unwrap(), worker);
    let class = ClassId::new(326);
    assert!(worker.accepts_class(class, kUnitCategoryLand));
    assert!(!worker.accepts_class(class, kUnitCategoryLandTransport));
    assert!(!worker.accepts_class(class, kUnitCategoryLandCitizen));
    let citizen = Worker { citizen: true, ..worker.clone() };
    assert!(citizen.accepts_class(known::unit::FEMALE_CITIZEN, kUnitCategoryLandCitizen));
    assert!(!citizen.accepts_class(known::unit::FEMALE_CITIZEN, kUnitCategoryLand));
    let mut file = MemoryBuffer::new(256, true, 1);
    citizen.write(&mut file).unwrap();
    let mut bytes = MemoryBuffer::over(file.contents().into(), 256, true);
    assert_eq!(Worker::read(&mut bytes).unwrap(), citizen);
    assert!(worker.accepts_class(ClassId::new(378), kUnitCategoryProjectile));
    assert!(!citizen.accepts_class(known::unit::FEMALE_CITIZEN, kUnitCategoryProjectile));
    assert!(!worker.accepts_class(class, kUnitCategoryNaval));
    let ship = Worker { ship: Some(ShipMotion { water_state: 1, bob_phase: 0.25 }), ..worker.clone() };
    assert!(ship.accepts_class(class, kUnitCategoryNaval));
    assert!(!ship.accepts_class(class, kUnitCategoryLand));
    assert!(!ship.accepts_class(class, kUnitCategoryNavalCitizen));
    let fisher = ClassId::new(365);
    assert!(Worker { citizen: true, ..ship.clone() }.accepts_class(fisher, kUnitCategoryNavalCitizen));
    let rot = Worker { command: Some((EEUnitActionID::kActionUnitRotting, 121)), rot_time: 1628, ..ship };
    assert!(!rot.accepts_class(fisher, kUnitCategoryNavalCitizen));
    assert!(Worker { citizen: true, ..rot }.accepts_class(fisher, kUnitCategoryNavalCitizen));
    worker.rot_time = 1;
    assert!(worker.validate().is_err());
}

#[test]
fn optional_worker_lists_follow_ship_data_and_reject_malformed_counts() {
    fn encode(worker: &Worker) -> Vec<u8> {
        let mut f = MemoryBuffer::new(256, true, 1);
        worker.write(&mut f).unwrap();
        f.contents().to_vec()
    }
    let decode = |bytes: &[u8]| Worker::read(&mut MemoryBuffer::over(bytes.into(), 256, true));
    let mut worker = Worker {
        variables: vec![8, -2, 3],
        ship: Some(ShipMotion { water_state: 2, bob_phase: 0.5 }),
        ..Default::default()
    };
    let legacy = encode(&worker);
    let flags = legacy.len() - 5 - 3 * 4 - 1;
    assert_eq!(legacy[flags], 0x83);
    assert_eq!(decode(&legacy).unwrap(), worker);
    worker.bounded_tiles.push(EeUnitsTilePoint { x: -1, y: 9 });
    let mut bytes = encode(&worker);
    assert_eq!(bytes[flags], 0xc3);
    assert_eq!(&bytes[flags + 1..legacy.len()], &legacy[flags + 1..]);
    assert_eq!(decode(&bytes).unwrap(), worker);
    for n in [0u32, 2, u32::MAX] {
        bytes[legacy.len()..legacy.len() + 4].copy_from_slice(&n.to_le_bytes());
        assert!(decode(&bytes).is_err());
    }
    worker.bounded_tiles.clear();
    worker.ignored.push(EeUnitsIgnoredTarget { unit_id: 7, time: 17, ..Default::default() });
    let mut bytes = encode(&worker);
    assert_eq!(bytes[flags], 0xa3);
    assert_eq!(decode(&bytes).unwrap(), worker);
    assert!(decode(&bytes[..bytes.len() - 1]).is_err());
    // No bit is free, so the reader has no unknown flag to refuse. Whoever frees one makes it refuse that one.
    assert_eq!(SHIP_MOTION | BOUNDED_TILES | IGNORED_TARGETS | TURRETS | WEAPON_TAG | FIRING_HIGH | 3, 0xff);
    bytes[flags] |= FIRING_HIGH;
    assert_eq!(decode(&bytes).unwrap(), Worker { firing_high: true, ..worker });
}

#[test]
fn a_submarine_binds_its_own_idle_script_and_water_state() {
    use EEUnitActionID::*;
    use EEUnitCategory::*;
    let mut class = UnitClass::new();
    let boat = ClassId::new(250);
    class.fields.unit_type = boat;
    class.fields.category = kUnitCategorySubmergedNaval;
    class.fields.is_complex = 1;
    class.fields.domains = Domains::SEA;
    class.links.physics_model = Some(pm::Kind::SubmergedNaval);
    assert!(supports(&class));
    let mut world = World::new();
    let mut commands = Box::<script::Script>::default();
    commands.actions.insert(kActionIdle, Box::new(script::Action::new(kActionIdle)));
    class.links.ai_script = Some(commands.install(&mut world, b"submarine"));
    let mut unit = Unit::new(true);
    unit.unit.unit_class = Some(boat);
    unit.complex.command = script::class_action(&world, &class, kActionIdle);
    unit.complex.water_state = 2;
    world.unit_classes_mut().insert(boat, class);
    let record = Worker::capture(&world, &unit).unwrap().unwrap();
    assert!(record.accepts_class(boat, kUnitCategorySubmergedNaval));
    assert!(!record.accepts_class(boat, kUnitCategoryLand));
    assert!(!record.accepts_class(boat, kUnitCategorySeaAnimal));
    let mut file = MemoryBuffer::new(256, true, 1);
    record.write(&mut file).unwrap();
    let mut bytes = MemoryBuffer::over(file.contents().into(), 256, true);
    let mut saved = Worker::read(&mut bytes).unwrap();
    assert_eq!(saved, *record);
    let mut fields = Fields::default();
    saved.apply(&mut fields);
    assert_eq!(fields.water_state, 2);
    assert_eq!(saved.resolve(&world, world.class(boat).unwrap()).unwrap(), unit.complex.command);
    saved.command = Some((kActionGatherResource, 1));
    assert!(!saved.accepts_class(boat, kUnitCategorySubmergedNaval));
    saved.ship = None;
    assert!(!saved.accepts_class(boat, kUnitCategorySubmergedNaval));
}

#[test]
fn transition_commands_need_their_actor_and_current_goal() {
    use EEUnitActionID::*;
    use EEUnitCategory::*;
    use EEUnitGoalKind::*;
    for (action, category, citizen, goal) in [
        (kActionSpecialLocation, kUnitCategoryLandCitizen, true, kGoalLocation),
        (kActionCheckBuildSiteValidity, kUnitCategoryLandCitizen, true, kGoalBuildRepair),
        (kActionCheckForOpenPosition, kUnitCategoryLandCitizen, true, kGoalGather),
        (kActionGetContainerProgress, kUnitCategoryLandCitizen, true, kGoalLoadGarrison),
        (kActionGetContainerProgress, kUnitCategoryLandCitizen, true, kGoalLoadTransport),
        (kActionInsufficientResources, kUnitCategoryLandCitizen, true, kGoalBuildRepair),
        (kActionCheckOwner, kUnitCategoryLandCitizen, true, kGoalBuildRepair),
        (kActionReacquireGoal, kUnitCategoryBuilding, false, kGoalLoadGarrison),
        (kActionCheckBuildSiteVisibility, kUnitCategoryLandCitizen, true, kGoalBuildRepair),
        (kActionCheckBuildSiteVisibility, kUnitCategoryLandCitizen, true, kGoalLocation),
        (kActionCheckRepairSiteAccessibility, kUnitCategoryLandCitizen, true, kGoalBuildRepair),
        (kActionMoveToStorage, kUnitCategoryLandCitizen, true, kGoalBuildRepair),
        (kActionTaskSmartCitizen, kUnitCategoryLandCitizen, true, kGoalBuildRepair),
        (kActionHealUnit, kUnitCategoryLand, false, kGoalHealUnit),
        (kActionTurnToFaceHealee, kUnitCategoryLand, false, kGoalHealUnit),
        (kActionAttackEnemyUnit, kUnitCategoryBuilding, false, kGoalAttackUnit),
        (kActionAttackEnemyUnit, kUnitCategoryLand, false, kGoalAttackUnit),
        (kActionAttackEnemyUnit, kUnitCategoryNaval, false, kGoalAttackUnit),
        (kActionPickedUpLoadableUnits, kUnitCategoryBuilding, false, kGoalLoadGarrison),
        (kActionReacquireEnemyUnit, kUnitCategoryNaval, false, kGoalAttackUnit),
        (kActionReacquireEnemyUnit, kUnitCategoryLand, false, kGoalAttackUnit),
        (kActionReacquireEnemyUnit, kUnitCategoryLandCitizen, true, kGoalAttackUnit),
        (kActionRepathAroundObstacle, kUnitCategoryLand, false, kGoalPatrol),
        (kActionRepathAroundObstacle, kUnitCategoryLandCitizen, true, kGoalBuildRepair),
        (kActionRepathAroundObstacle, kUnitCategoryNavalCitizen, true, kGoalGather),
    ] {
        let id = ClassId::new(24);
        let ship = has_ship_motion(category).then_some(ShipMotion { water_state: 0, bob_phase: 0.5 });
        let worker = Worker { command: Some((action, 1)), citizen, ship, ..Default::default() };
        assert!(worker.validate().is_ok());
        assert!(worker.accepts_class(id, category));
        assert!(!worker.accepts_class(id, kUnitCategoryGate));
        assert!(!worker.accepts_class(id, kUnitCategoryProjectile));
        if category != kUnitCategoryNaval {
            assert!(!worker.accepts_class(id, kUnitCategoryNaval));
        }
        assert!(worker.accepts_goal(category, Some(goal)));
        assert!(!worker.accepts_goal(category, None));
        if action != kActionRepathAroundObstacle {
            assert!(!worker.accepts_goal(category, Some(kGoalExplore)));
        }
        if category == kUnitCategoryLandCitizen {
            let wrong = Worker { citizen: false, ..worker };
            if action == kActionMoveToStorage {
                assert!(!wrong.accepts_goal(category, Some(goal)));
            } else {
                assert!(!wrong.accepts_class(id, category));
            }
        }
    }
}

#[test]
fn ship_turns_and_building_deaths_keep_the_correct_motion_fields() {
    use EEUnitActionID::*;
    use EEUnitCategory::*;
    let id = ClassId::new(24);
    for (kind, category) in [
        (kActionDying, kUnitCategoryBuilding),
        (kActionResourcesRotting, kUnitCategoryBuilding),
        (kActionUnitRotting, kUnitCategoryBuilding),
        (kActionReacquireGoal, kUnitCategoryLand),
    ] {
        let worker = Worker { command: Some((kind, 1)), ..Default::default() };
        assert!(worker.validate().is_ok() && worker.accepts_class(id, category));
        assert!(!Worker { citizen: true, ..worker }.accepts_class(id, category));
    }
    let ship = Some(ShipMotion { water_state: 2, bob_phase: 0.5 });
    let turn = Worker { command: Some((kActionTurnToUnitFacing, 1)), citizen: true, ship, ..Default::default() };
    assert!(turn.validate().is_ok() && turn.accepts_class(id, kUnitCategoryNavalCitizen));
    assert!(!turn.accepts_class(id, kUnitCategoryLandCitizen));
    let carry = Worker { command: Some((kActionMoveToStorage, 1)), ..turn };
    assert!(carry.accepts_goal(kUnitCategoryNavalCitizen, Some(EEUnitGoalKind::kGoalGather)));
    assert!(!carry.accepts_goal(kUnitCategoryNavalCitizen, Some(EEUnitGoalKind::kGoalBuildRepair)));
}

#[test]
fn exploration_and_initial_attacks_rebind_only_to_matching_orders() {
    use EEUnitActionID::*;
    use EEUnitCategory::*;
    use EEUnitGoalKind::*;
    for category in [kUnitCategoryLand, kUnitCategoryNaval] {
        let ship = has_ship_motion(category).then_some(ShipMotion { water_state: 1, bob_phase: 0.25 });
        for (action, goal) in [
            (kActionFindUnexploredArea, kGoalExplore),
            (kActionInitialAttackState, kGoalAttackGround),
            (kActionInitialAttackState, kGoalAttackUnit),
        ] {
            let worker = Worker { ship: ship.clone(), command: Some((action, 17)), ..Default::default() };
            assert!(worker.validate().is_ok());
            assert!(worker.accepts_class(ClassId::new(24), category));
            assert!(!worker.accepts_class(ClassId::new(24), kUnitCategoryBuilding));
            assert!(worker.accepts_goal(category, Some(goal)));
            assert!(!worker.accepts_goal(category, None));
            assert!(!worker.accepts_goal(category, Some(kGoalBuildRepair)));
        }
    }
}

#[test]
fn reactions_keep_the_actor_and_motion_model_through_a_round_trip() {
    use EEUnitActionID::*;
    use EEUnitCategory::*;
    for (action, category, citizen) in [
        (kActionUnderAttack, kUnitCategoryBuilding, false),
        (kActionReacquireGoal, kUnitCategoryBuilding, false),
        (kActionUnderAttack, kUnitCategoryLandCitizen, true),
        (kActionRetaliateAgainstAttacker, kUnitCategoryLand, false),
        (kActionLookForHealee, kUnitCategoryLand, false),
        (kActionShouldIReturnToInitialContactLocation, kUnitCategoryNaval, false),
        (kActionReacquireGoal, kUnitCategoryNaval, false),
        (kActionLookForEnemies, kUnitCategorySubmergedNaval, false),
        (kActionAdvance, kUnitCategorySubmergedNaval, false),
        (kActionResourcesRotting, kUnitCategoryNavalCitizen, true),
    ] {
        let ship = has_ship_motion(category).then_some(ShipMotion { water_state: 2, bob_phase: 0.75 });
        let worker = Worker { ship, citizen, command: Some((action, 55)), ..Default::default() };
        assert!(worker.validate().is_ok());
        let id = ClassId::new(31);
        assert!(worker.accepts_class(id, category));
        assert!(!worker.accepts_class(id, kUnitCategoryGate));
        let mut file = MemoryBuffer::new(256, true, 1);
        worker.write(&mut file).unwrap();
        let mut bytes = MemoryBuffer::over(file.contents().into(), 256, true);
        assert_eq!(Worker::read(&mut bytes).unwrap(), worker);
        let other = Worker { citizen: !citizen, ..worker };
        assert!(!other.accepts_class(id, category));
    }
}

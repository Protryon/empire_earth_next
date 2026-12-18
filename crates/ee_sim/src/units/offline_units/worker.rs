//! Pose, collision and animation state for mobile units, gates and buildings. The installed class owns the
//! physics model and linked script. Orders and group links are validated
//! separately against the unit roster.
use crate::{
    ids::ActionHandle,
    unit_ids::{EEUnitActionID, EEUnitCategory},
    units::{group::EE_MOVEMENT_LAND, hidden::EE_UNITS_HIDDEN_MOVED, pm, script},
    world::{
        unit_fields::{EeUnitsComplexUnitFields as Fields, EeUnitsTilePoint},
        Unit, UnitClass,
    },
    World,
};
use ee_base::{
    fs::{Error, FsFile, FsWrite, MemoryBuffer, Result},
    math::types::{Ge3DPoint, GeOrientation, U2DPointFloat},
};
use ee_data::value_codecs::{orientation_load, orientation_save, point_3d_load, point_3d_save};

const TRANSPORT: u32 = EEUnitCategory::kUnitCategoryLandTransport as u32;
const PROJECTILE: u32 = EEUnitCategory::kUnitCategoryProjectile as u32;
const BUILDING: u32 = EEUnitCategory::kUnitCategoryBuilding as u32;
const GATE: u32 = EEUnitCategory::kUnitCategoryGate as u32;
const AIR_ANIMAL: u32 = EEUnitCategory::kUnitCategoryAirAnimal as u32;
const PRIEST: u32 = EEUnitCategory::kUnitCategoryLandPriest as u32;
const FISHER: u32 = EEUnitCategory::kUnitCategoryNavalCitizen as u32;
const SHIP: u32 = EEUnitCategory::kUnitCategoryNaval as u32;
const LAND: u32 = EEUnitCategory::kUnitCategoryLand as u32;
const CITIZEN: u32 = EEUnitCategory::kUnitCategoryLandCitizen as u32;

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Worker {
    command: Option<(u32, u64)>,
    rot_time: i32,
    action: u32,
    order: u32,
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
// movement command. Path points have no movement script at all.
fn unscripted(class: &UnitClass) -> bool {
    class.fields.mUnitType == crate::units::select::EE_UNIT_TYPE_PATH_POINT as u32 || class.fields.mCategory == LAND
}

fn supports(class: &UnitClass) -> bool {
    if class.fields.mIsComplex != 1 {
        return false;
    }
    let physics = pm::model_kind_of_raw(class.links.mPhysicsModel.raw());
    match class.fields.mCategory {
        PROJECTILE => physics == Some(pm::Kind::Projectile as i32),
        BUILDING | GATE => physics == Some(pm::Kind::Building as i32),
        SHIP | FISHER => {
            class.fields.mDomains == crate::units::group::EE_MOVEMENT_SEA && physics == Some(pm::Kind::Naval as i32)
        }
        CITIZEN | TRANSPORT | LAND | PRIEST => {
            class.fields.mDomains & EE_MOVEMENT_LAND != 0 && physics == Some(pm::Kind::Land as i32)
        }
        _ => super::flight::supports(class),
    }
}

impl Worker {
    pub(super) fn bob_phase(&self) -> Option<f32> {
        self.ship.as_ref().map(|s| s.bob_phase)
    }

    pub(super) fn hidden_flags(&self) -> u8 {
        if self.moved {
            EE_UNITS_HIDDEN_MOVED
        } else {
            0
        }
    }

    pub(super) fn capture(world: &World, u: &Unit) -> std::result::Result<Option<Box<Self>>, &'static str> {
        let Some(class) = u
            .unit
            .mUnitClass
            .and_then(|id| world.class(id))
            .filter(|c| supports(c) || (u.complex.mCommand.is_none() && unscripted(c)))
        else {
            return Ok(None);
        };
        let cx = &u.complex;
        let command = if let Some(handle) = cx.mCommand {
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
            location: cx.mInitialContactLocation,
            heading: cx.mInitialContactHeading,
            tile: cx.mCollisionTile,
            state: cx.mCollisionState,
        };
        let mut value = Self {
            contact: contact.present().then_some(contact),
            command,
            rot_time: cx.mRottingAwayTime,
            action: cx.mCurrentPhysicsAction,
            order: cx.mCurrentPhysicsOrder,
            velocity: cx.mVelocity,
            rotation: cx.mOrientation,
            angular_velocity: cx.mAngularVelocity,
            position: cx.mU0DC,
            last: cx.mLastMapPosition,
            height: cx.mHeight,
            push: [cx.mPushVelocityX, cx.mPushVelocityY],
            push_immune: cx.mPushImmuneUntil,
            collision_radius: cx.mCollisionRadius,
            collision_time: cx.mCollisionResolutionCount,
            collidable: cx.mIsCollidable,
            facing: cx.mFacing,
            formation_rank: cx.mFormationRank,
            formation_slot: cx.mFormationSlot,
            animation: cx.mAnimation,
            animation_time: cx.mAnimationTime,
            animation_fraction: cx.mAnimationFraction,
            next_frame: cx.mNextFrame,
            paused: cx.mIsAnimationPaused,
            citizen: cx.mIsCitizen,
            heal_cleared: cx.mHealEffect.mValue == u32::MAX,
            conversion_cleared: cx.mConversionEffect.mValue == u32::MAX,
            moved: u.hidden_flags.load(std::sync::atomic::Ordering::Relaxed) & EE_UNITS_HIDDEN_MOVED != 0,
            path_requests: cx.mNumPathRequests,
            ai_state: cx.mAIState,
            variables: cx.mUnitVariables.clone(),
            ship: None,
        };
        let ship = matches!(class.fields.mCategory, SHIP | FISHER);
        // An untouched ship already fits the legacy idle row.
        if value == Self::default()
            && (!ship || (cx.mWaterState == 0 && cx.mF220.to_bits() == 0 && cx.mExitingUnitID != -1))
        {
            return Ok(None);
        }
        if ship {
            value.ship = Some(ShipMotion { water_state: cx.mWaterState, bob_phase: cx.mF220 });
        }
        value.validate().map_err(|_| "invalid worker movement")?;
        Ok(Some(Box::new(value)))
    }

    pub(super) fn accepts_class(&self, unit_type: u32, category: u32) -> bool {
        if self.ship.is_some() != matches!(category, SHIP | FISHER) {
            return false;
        }
        if unit_type == crate::units::select::EE_UNIT_TYPE_PATH_POINT as u32 {
            return self.ship.is_none() && !self.citizen && self.command.is_none();
        }
        use EEUnitActionID::*;
        match category {
            CITIZEN => self.command.is_none_or(|(kind, _)| {
                ![kActionUnloadTransport, kActionFly, kActionCircle, kActionClosed].map(|id| id as u32).contains(&kind)
            }),
            PROJECTILE => !self.citizen && self.command.is_none_or(|(kind, _)| kind == kActionAdvance as u32),
            FISHER => self.command.is_none_or(|(kind, _)| {
                [kActionIdle, kActionAdvance, kActionPrepareToMove, kActionGetNextMoveWaypoint]
                    .map(|id| id as u32)
                    .contains(&kind)
                    || Self::gather_action(kind)
            }),
            BUILDING | PRIEST => !self.citizen && self.command.is_none_or(|(kind, _)| kind == kActionIdle as u32),
            GATE => {
                !self.citizen
                    && self.command.is_none_or(|(kind, _)| kind == kActionIdle as u32 || kind == kActionClosed as u32)
            }
            AIR_ANIMAL => {
                !self.citizen
                    && self.command.is_none_or(|(kind, _)| {
                        [kActionIdle, kActionFly, kActionCircle].map(|a| a as u32).contains(&kind)
                    })
            }
            LAND | TRANSPORT | SHIP => {
                !self.citizen
                    && self.command.is_none_or(|(kind, _)| {
                        [kActionIdle, kActionAdvance, kActionPrepareToMove, kActionGetNextMoveWaypoint]
                            .into_iter()
                            .any(|id| id as u32 == kind)
                            || (matches!(category, LAND | SHIP)
                                && [
                                    kActionGetNextPatrolPoint,
                                    kActionResourcesRotting,
                                    kActionResourcesDepleting,
                                    kActionUnitRotting,
                                    kActionWaitForReload,
                                    kActionFaceEnemyUnit,
                                    kActionLookForEnemies,
                                    kActionTurnToUnitFacing,
                                ]
                                .iter()
                                .any(|&action| action as u32 == kind))
                            || (category == TRANSPORT && kind == kActionUnloadTransport as u32)
                    })
            }
            kind if super::flight::domain(kind).is_some() => {
                !self.citizen && self.command.is_none_or(|(action, _)| action == kActionIdle as u32)
            }
            _ => false,
        }
    }

    pub(super) fn accepts_goal(&self, goal: Option<u8>) -> bool {
        use crate::combat::{
            goal_dispatch::{GOAL_ATTACK_GROUND, GOAL_ATTACK_UNIT},
            goal_heal::GOAL_HEAL_UNIT,
        };
        use EEUnitActionID::*;
        let Some((kind, _)) = self.command else {
            return true;
        };
        if kind == kActionGetNextPatrolPoint as u32 {
            return goal == Some(crate::units::rust_goal::GOAL_PATROL);
        }
        if kind == kActionFindUnexploredArea as u32 {
            return goal == Some(crate::units::rust_goal::GOAL_EXPLORE);
        }
        if kind == kActionUnloadTransport as u32 {
            return goal == Some(crate::units::rust_goal::GOAL_UNLOAD_TRANSPORT);
        }
        if [kActionRepairBuilding, kActionMoveToRepairSite, kActionWaitForBuildSiteToClear]
            .map(|a| a as u32)
            .contains(&kind)
        {
            return goal == Some(crate::units::build::GOAL_BUILD_REPAIR);
        }
        if [
            kActionLoadIntoContainer,
            kActionReacquireLoadContainer,
            kActionWaitForTransport,
            kActionCannotReachContainer,
        ]
        .map(|a| a as u32)
        .contains(&kind)
        {
            use crate::units::load::{GOAL_LOAD_GARRISON, GOAL_LOAD_TRANSPORT};
            return matches!(goal, Some(GOAL_LOAD_TRANSPORT | GOAL_LOAD_GARRISON));
        }
        if Self::gather_action(kind) {
            return goal == Some(crate::units::gather::GOAL_GATHER);
        }
        if kind == kActionAttackLocation as u32 {
            return goal == Some(GOAL_ATTACK_GROUND);
        }
        if kind == kActionAttackEnemyUnit as u32 || kind == kActionFaceEnemyUnit as u32 {
            return goal == Some(GOAL_ATTACK_UNIT);
        }
        if [kActionInitialAttackState, kActionCheckRange, kActionWaitForReload].map(|id| id as u32).contains(&kind) {
            matches!(goal, Some(GOAL_ATTACK_GROUND | GOAL_ATTACK_UNIT))
        } else {
            kind != kActionTurnToFaceHealee as u32 || goal == Some(GOAL_HEAL_UNIT)
        }
    }

    fn gather_action(kind: u32) -> bool {
        use EEUnitActionID::*;
        [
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
        .any(|id| id as u32 == kind)
    }
    fn rotting(&self) -> bool {
        self.command.is_some_and(|(kind, _)| {
            kind == EEUnitActionID::kActionResourcesRotting as u32 || kind == EEUnitActionID::kActionUnitRotting as u32
        })
    }

    fn validate(&self) -> Result<()> {
        use EEUnitActionID::*;
        let actions = [
            kActionResourcesRotting,
            kActionResourcesDepleting,
            kActionIdle,
            kActionFaceEnemyUnit,
            kActionLookForEnemies,
            kActionWaitForReload,
            kActionTurnToUnitFacing,
            kActionUnitRotting,
            kActionClosed,
            kActionFly,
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
            kActionRepairBuilding,
            kActionMoveToRepairSite,
            kActionWaitForBuildSiteToClear,
            kActionLoadIntoContainer,
            kActionReacquireLoadContainer,
            kActionWaitForTransport,
            kActionCannotReachContainer,
        ]
        .map(|a| a as u32);
        if self.command.is_some_and(|(kind, _)| !actions.contains(&kind) && !Self::gather_action(kind))
            || self.contact.as_ref().is_some_and(|c| !c.valid())
            // Resources accumulate up to one four-second interval. Corpses
            // count down from a class-specific lifetime that can be longer.
            || self.rot_time < 0
            || (self.rot_time > 4000 && self.command.is_some_and(|(kind, _)| kind == kActionResourcesRotting as u32))
            || (self.rot_time != 0 && !self.rotting())
            || self.action > 6
            || self.ship.as_ref().is_some_and(|s| {
                !(0..=3).contains(&s.water_state)
                    || !s.bob_phase.is_finite()
                    || s.bob_phase.abs() > std::f32::consts::TAU
            })
            || self.variables.len() > 3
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
        cx.mRottingAwayTime = self.rot_time;
        if let Some(ship) = &self.ship {
            cx.mWaterState = ship.water_state;
            cx.mF220 = ship.bob_phase;
        }
        cx.mCurrentPhysicsAction = self.action;
        cx.mCurrentPhysicsOrder = self.order;
        cx.mVelocity = self.velocity;
        cx.mOrientation = self.rotation;
        cx.mAngularVelocity = self.angular_velocity;
        cx.mU0DC = self.position;
        cx.mLastMapPosition = self.last;
        cx.mHeight = self.height;
        [cx.mPushVelocityX, cx.mPushVelocityY] = self.push;
        cx.mPushImmuneUntil = self.push_immune;
        cx.mCollisionRadius = self.collision_radius;
        cx.mCollisionResolutionCount = self.collision_time;
        cx.mIsCollidable = self.collidable;
        if let Some(c) = &self.contact {
            cx.mInitialContactLocation = c.location;
            cx.mInitialContactHeading = c.heading;
            cx.mCollisionTile = c.tile;
            cx.mCollisionState = c.state;
        }
        cx.mFacing = self.facing;
        cx.mFormationRank = self.formation_rank;
        cx.mFormationSlot = self.formation_slot;
        cx.mAnimation = self.animation;
        cx.mAnimationTime = self.animation_time;
        cx.mAnimationFraction = self.animation_fraction;
        cx.mNextFrame = self.next_frame;
        cx.mIsAnimationPaused = self.paused;
        cx.mIsCitizen = self.citizen;
        if self.heal_cleared {
            cx.mHealEffect.mValue = u32::MAX;
        }
        if self.conversion_cleared {
            cx.mConversionEffect.mValue = u32::MAX;
        }
        cx.mNumPathRequests = self.path_requests;
        cx.mAIState = self.ai_state;
        cx.mUnitVariables.clone_from(&self.variables);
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
            f.write_u32(kind)?;
            f.write_u32(hash as u32)?;
            f.write_u32((hash >> 32) as u32)?;
        }
        if let Some(c) = &self.contact {
            point_3d_save(&c.location, f)?;
            f.write_f32(c.heading)?;
            f.write_i32(c.tile.mX)?;
            f.write_i32(c.tile.mY)?;
            f.write_u16(c.state)?;
        }
        f.write_u32(self.action)?;
        f.write_u32(self.order)?;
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
        // Variable counts were limited to 0..=3. Reserve the high bit for
        // a surface ship tail without changing any existing movement row.
        f.write_u8(self.variables.len() as u8 | (u8::from(self.ship.is_some()) << 7))?;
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
            let kind = f.read_u32()?;
            let hash = u64::from(f.read_u32()?) | (u64::from(f.read_u32()?) << 32);
            Some((kind, hash))
        } else {
            None
        };
        let contact = if flags & 16 != 0 {
            Some(Contact {
                location: point_3d_load(f)?,
                heading: f.read_f32()?,
                tile: EeUnitsTilePoint { mX: f.read_i32()?, mY: f.read_i32()? },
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
            order: f.read_u32()?,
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
            ship: None,
        };
        let flags = f.read_u8()?;
        let count = flags & 0x7f;
        if count > 3 {
            return Err(Error::Failed);
        }
        worker.variables = (0..count).map(|_| f.read_i32()).collect::<Result<_>>()?;
        if flags & 0x80 != 0 {
            worker.ship = Some(ShipMotion { water_state: i32::from(f.read_u8()?), bob_phase: f.read_f32()? });
        }
        if worker.rotting() {
            worker.rot_time = f.read_i32()?;
        }
        if worker == Self::default() {
            return Err(Error::Failed);
        }
        worker.validate()?;
        Ok(worker)
    }
}

#[test]
fn active_patrol_commands_require_the_current_route_and_a_capable_actor() {
    use EEUnitActionID::kActionGetNextPatrolPoint;
    let worker = Worker { command: Some((kActionGetNextPatrolPoint as u32, 1)), ..Default::default() };
    assert!(worker.validate().is_ok());
    assert!(worker.accepts_class(31, LAND));
    assert!(!worker.accepts_class(31, TRANSPORT));
    assert!(!worker.accepts_class(crate::units::select::EE_UNIT_TYPE_PATH_POINT as u32, LAND));
    assert!(!worker.accepts_goal(None));
    assert!(!worker.accepts_goal(Some(crate::units::rust_goal::GOAL_EXPLORE)));
    assert!(worker.accepts_goal(Some(crate::units::rust_goal::GOAL_PATROL)));
    assert!(!worker.accepts_class(123, SHIP));
    let ship = Worker { ship: Some(ShipMotion { water_state: 1, bob_phase: 0.25 }), ..worker };
    assert!(ship.accepts_class(123, SHIP));
    assert!(!ship.accepts_class(123, LAND));
    assert!(!ship.accepts_goal(None));
}

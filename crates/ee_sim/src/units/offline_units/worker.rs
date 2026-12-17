//! Independent land movement between waypoint deliveries. The installed
//! class owns the physics model and linked script. Linked goals, group links
//! and pending path operations still fail the complex-field round trip.
use crate::{
    ids::ActionHandle,
    unit_ids::{EEUnitActionID, EEUnitCategory},
    units::{group::EE_MOVEMENT_LAND, hidden::EE_UNITS_HIDDEN_MOVED, pm, script},
    world::{unit_fields::EeUnitsComplexUnitFields as Fields, Unit, UnitClass},
    World,
};
use ee_base::{
    fs::{Error, FsFile, FsWrite, MemoryBuffer, Result},
    math::types::{Ge3DPoint, GeOrientation, U2DPointFloat},
};
use ee_data::value_codecs::{orientation_load, orientation_save, point_3d_load, point_3d_save};

pub(super) const CITIZEN: u32 = EEUnitCategory::kUnitCategoryLandCitizen as u32;

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Worker {
    command: Option<(u32, u64)>,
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
    ai_state: i32,
    variables: Vec<i32>,
}

fn supports(class: &UnitClass) -> bool {
    class.fields.mCategory == CITIZEN
        && class.fields.mIsComplex == 1
        && class.fields.mDomains & EE_MOVEMENT_LAND != 0
        && pm::model_kind_of_raw(class.links.mPhysicsModel.raw()) == Some(pm::Kind::Land as i32)
}

impl Worker {
    pub(super) fn hidden_flags(&self) -> u8 {
        if self.moved {
            EE_UNITS_HIDDEN_MOVED
        } else {
            0
        }
    }

    pub(super) fn capture(world: &World, u: &Unit) -> std::result::Result<Option<Box<Self>>, &'static str> {
        let Some(class) = u.unit.mUnitClass.and_then(|id| world.class(id)).filter(|c| supports(c)) else {
            return Ok(None);
        };
        let cx = &u.complex;
        let command = if let Some(handle) = cx.mCommand {
            let kind = script::registered_command(world, Some(handle)).ok_or("unregistered worker command")?;
            let (owned, hash) = script::movement_command(world, class, kind).ok_or("missing movement script")?;
            if owned != handle {
                return Err("foreign worker command");
            }
            Some((kind, hash))
        } else {
            None
        };
        let value = Self {
            command,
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
            moved: u.hidden_flags.load(std::sync::atomic::Ordering::Relaxed) & EE_UNITS_HIDDEN_MOVED != 0,
            ai_state: cx.mAIState,
            variables: cx.mUnitVariables.clone(),
        };
        if value == Self::default() {
            return Ok(None);
        }
        value.validate().map_err(|_| "invalid worker movement")?;
        Ok(Some(Box::new(value)))
    }

    fn validate(&self) -> Result<()> {
        use EEUnitActionID::*;
        let actions = [kActionIdle, kActionAdvance, kActionPrepareToMove, kActionGetNextMoveWaypoint].map(|a| a as u32);
        if self.command.is_some_and(|(kind, _)| !actions.contains(&kind))
            || self.action > 6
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
        if !supports(class) {
            return Err("missing worker physics");
        }
        let Some((kind, hash)) = self.command else { return Ok(None) };
        let (handle, signature) = script::movement_command(world, class, kind).ok_or("missing worker command")?;
        if hash != signature {
            return Err("worker script mismatch");
        }
        Ok(Some(handle))
    }

    pub(super) fn apply(&self, cx: &mut Fields) {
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
        cx.mFacing = self.facing;
        cx.mFormationRank = self.formation_rank;
        cx.mFormationSlot = self.formation_slot;
        cx.mAnimation = self.animation;
        cx.mAnimationTime = self.animation_time;
        cx.mAnimationFraction = self.animation_fraction;
        cx.mNextFrame = self.next_frame;
        cx.mIsAnimationPaused = self.paused;
        cx.mIsCitizen = self.citizen;
        cx.mAIState = self.ai_state;
        cx.mUnitVariables.clone_from(&self.variables);
    }

    pub(super) fn write(&self, f: &mut MemoryBuffer) -> Result<()> {
        f.write_u8(
            u8::from(self.command.is_some())
                | (u8::from(self.paused) << 1)
                | (u8::from(self.citizen) << 2)
                | (u8::from(self.moved) << 3),
        )?;
        if let Some((kind, hash)) = self.command {
            f.write_u32(kind)?;
            f.write_u32(hash as u32)?;
            f.write_u32((hash >> 32) as u32)?;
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
        f.write_u8(self.variables.len() as u8)?;
        for &v in &self.variables {
            f.write_i32(v)?;
        }
        Ok(())
    }

    pub(super) fn read(f: &mut MemoryBuffer) -> Result<Self> {
        let flags = f.read_u8()?;
        if flags > 15 {
            return Err(Error::Failed);
        }
        let command = if flags & 1 != 0 {
            let kind = f.read_u32()?;
            let hash = u64::from(f.read_u32()?) | (u64::from(f.read_u32()?) << 32);
            Some((kind, hash))
        } else {
            None
        };
        let worker = Self {
            command,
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
            ai_state: f.read_i32()?,
            variables: (0..f.read_u8()?).map(|_| f.read_i32()).collect::<Result<_>>()?,
        };
        if worker == Self::default() {
            return Err(Error::Failed);
        }
        worker.validate()?;
        Ok(worker)
    }
}

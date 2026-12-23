//! Unit-class behavior. Unit and class handles identify live records. Host reads return
//! owned values so the world borrow ends before actions, sounds or effects run.

use crate::combat::captured::FormulaTrace;
use crate::ids::{GoalId, PlayerHandle, UnitClassHandle, UnitHandle};
use crate::units::rec::UnitRef;
use crate::world::effects::{EffectCreated, EffectHandle, EffectPlace, EffectRequest};

/// The effect kinds `Heal` draws between the healer and its target, and those it puts on the target.
const HEAL_BETWEEN_KINDS: [u32; 5] = [0x14, 0x16, 0x21, 0x26, 0x40];
const HEAL_ON_TARGET_KINDS: [u32; 24] = [
    2, 3, 4, 5, 6, 7, 8, 9, 0xa, 0xd, 0xe, 0xf, 0x10, 0x12, 0x1e, 0x23, 0x24, 0x27, 0x28, 0x29, 0x2b, 0x2c, 0x3a, 0x3b,
];
/// `kActionAttackEnemyUnit`, `kActionAttackLocation`, `kActionWaitForReload`, `kActionResourcesRotting`,
/// `kActionUnitRotting`, `kActionAdvance`
const ACTION_ATTACK_ENEMY_UNIT: u32 = 2001;
const ACTION_ATTACK_LOCATION: u32 = 2002;
const ACTION_WAIT_FOR_RELOAD: u32 = 2021;
const ACTION_RESOURCES_ROTTING: u32 = 6001;
const ACTION_UNIT_ROTTING: u32 = 6002;
const ACTION_ADVANCE: u32 = 10003;

/// Immutable inputs used before the first physics or production callback.
/// Later statements must re-read any state those callbacks can change.
#[derive(Clone, Copy, Default)]
pub struct UnitTick {
    pub(super) frame: u32,
    pub(super) on_map: bool,
    alive: bool,
    disabled: bool,
    standing_foundation: bool,
}

/// Armed buildings skip living disabled units and standing foundations.
/// Animal and priest ticks instead record health before entering physics.
#[derive(Clone, Copy)]
pub enum TickStart {
    Armed,
    RememberHealth,
}

#[derive(Clone, Copy)]
pub enum CommandTick {
    Priest { class: Option<UnitClassHandle> },
    Body,
    BodyOrResources,
}

impl super::step::UnitStep<'_> {
    fn start_tick(self, class: Option<UnitClassHandle>, start: TickStart) -> Option<(u32, bool)> {
        let Some(unit) = self.key.and_then(|id| self.world.units_mut().get_mut(id)) else {
            // Missing rows previously read frame zero and tile [0, 0].
            // Only the dispatch class can then rule out physics.
            let missing = UnitTick { on_map: true, ..Default::default() };
            return Some((missing.frame, missing.physics(self.world, class)));
        };
        let tick = match start {
            TickStart::Armed => {
                let tick = UnitTick::read(unit);
                if tick.skip_armed() {
                    return None;
                }
                tick
            }
            TickStart::RememberHealth => UnitTick::read_and_remember(unit),
        };
        Some((tick.frame, tick.physics(self.world, class)))
    }
}

/// A tick either skips the building, leaves it running, or expires an order.
/// Expiry must leave the timer visible to research and creation callbacks.
pub enum ProductionTick<T = Option<Option<UnitClassHandle>>> {
    Disabled,
    Running,
    Expired(T),
}

fn remaining_production(time: i32, tick: i32, instant: bool) -> Option<i32> {
    let left = time.wrapping_sub(if tick == 0 { 1 } else { tick });
    (!instant && left > 0).then_some(left)
}

impl ProductionTick<super::tech_cases::CompletionPlan> {
    fn begin(world: &mut crate::World, unit: Option<UnitHandle>) -> Self {
        let Some(u) = world.units().get_by_handle(unit) else { return Self::Running };
        if u.unit.mHitPoints <= 0 {
            return Self::Running;
        }
        if u.complex.mIsDisabled {
            return Self::Disabled;
        }
        let time = u.complex.mProductionTime;
        if time <= 0 || world.in_cinematic() {
            return Self::Running;
        }
        let tick = world.unit_clock().map_or(0, |p| p.mTickTimeMs);
        let instant = u.rts.mPlayer.and_then(|id| world.player(id)).is_some_and(|p| p.fields.mInstantBuild);
        if let Some(left) = remaining_production(time, tick, instant) {
            UnitEdit::ProductionTime(left).apply_in(world, unit);
            Self::Running
        } else {
            Self::Expired(
                super::tech_cases::Completion::Queued.plan(world, UnitHandle::opt_u64(unit)).unwrap_or_default(),
            )
        }
    }
}

impl UnitTick {
    fn physics(self, world: &crate::World, class: Option<UnitClassHandle>) -> bool {
        self.on_map && world.unit_classes().by_handle(class).is_some_and(|c| c.links.mPhysicsModel.is_some())
    }

    pub(super) fn read(u: &crate::world::Unit) -> Self {
        let cx = &u.complex;
        let complex = crate::units::kinds::EE_UNIT_OBJECT_KINDS[u.rts.mObjectKind.mValue as usize]
            & crate::units::kinds::EE_OBJECT_KIND_COMPLEX_UNIT
            != 0;
        Self {
            frame: u.physical_model.frame,
            on_map: u.rts.mTileX != -10000,
            alive: u.unit.mHitPoints > 0,
            disabled: cx.mIsDisabled,
            standing_foundation: complex && cx.mIsFoundation && cx.mCurrentPhysicsAction != 2,
        }
    }
    pub(super) fn read_and_remember(u: &mut crate::world::Unit) -> Self {
        let start = Self::read(u);
        u.complex.mLastHitPoints = u.unit.mHitPoints;
        start
    }

    /// Animals and priests sample the frame before recording health. The
    /// physics test uses the dispatch class even when it differs from the unit's.
    pub(super) fn remember(
        h: &mut (impl UcHost + ?Sized),
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> (u32, bool) {
        #[cfg(not(test))]
        {
            h.start_tick(class, unit, TickStart::RememberHealth, sim_world).unwrap_or_default()
        }
        #[cfg(test)]
        {
            let frame = h.animation_frame(unit, sim_world);
            h.edit_unit(unit, UnitEdit::RememberHitPoints, sim_world);
            (frame, h.class_profile(class, sim_world).physics && h.tile_coords(unit, sim_world)[0] != -10000)
        }
    }

    pub(super) fn skip_armed(self) -> bool {
        self.alive && (self.disabled || self.standing_foundation)
    }
}

#[cfg(test)]
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum TickCall {
    Physics(Option<UnitClassHandle>, Option<UnitHandle>),
    Orbitals(Option<UnitHandle>),
    Camouflage(Option<UnitClassHandle>, Option<UnitHandle>),
    Effects(Option<UnitClassHandle>, Option<UnitHandle>),
    Rot(Option<UnitHandle>),
    Resources(Option<UnitHandle>),
    CombatTimers(Option<UnitHandle>),
}

/// Inline unit changes. Each edit targets a single unit and finishes before
/// the next host call, which may change the unit, its class or its stats.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum UnitEdit {
    Transform([[f32; 4]; 4]),
    CopyTransform(Option<UnitHandle>),
    Position(f32, f32, Option<f32>),
    KeepMapPosition,
    AdvanceOrbitals,
    AdvanceWheels,
    ModelFrame(u32),
    ModelScale(f32),
    Color(ee_base::math::types::GeColor),
    Collidable(bool),
    Hideable(bool),
    Command(Option<crate::ids::ActionHandle>),
    FireEffect(u32),
    AddGeneratedEffect(crate::ids::AreaEffectHandle),
    ClearReleasedEffects(crate::tech::area_effect::UnitEffectList),
    ProductionTime(i32),
    RottingTime(i32),
    RegenerationTimer(i32),
    PhysicsAction(u32),
    DisableCommands,
    Commandable(bool),
    Refuel(Option<UnitClassHandle>),
    AnimationPaused(bool),
    AnimationTime(u32),
    NextFrame(i32),
    AnimationFrame {
        next: i32,
        fraction: f32,
    },
    ResetTrailFrom(Option<UnitClassHandle>),
    #[cfg(test)]
    TrailTimer(i32),
    RememberHitPoints,
    RememberMaxHitPoints,
    OwnLauncher,
    Launcher(Option<UnitClassHandle>),
    Height(f32),
    /// Aircraft assign height unconditionally, including the sign of zero.
    FlightHeight(f32),
    ExitingUnit(i32),
    Facing(u32),
    Tinted(bool),
    Power(i32),
    SpendFaith(i32),
    HealDelayFrom(Option<UnitClassHandle>),
    LoadoutFrom(Option<UnitClassHandle>),
    RestoreBehavior,
    GatherBehavior,
    ResourceFrom(Option<UnitClassHandle>),
    LandResources(Option<UnitClassHandle>),
    TurnFarmPiece(f32),
    PowerFromClass,
    LaunchTimers,
    Velocity(f32),
    FullSpeed,
    FlightTime(i32),
    WorkTimer(i32),
    ClearResourceAmount,
    ConversionEffect(u32),
    ClearConversionStart,
    Cloaked(u32),
    LaunchYaw(f32),
    GrowTime(u32),
    Contact(ee_base::math::types::Ge3DPoint),
    StartContact,
    ProjectileStart([f32; 3]),
    RaiseToCruise(Option<UnitClassHandle>),
    Opacity(f32),
    Orientation(ee_base::math::types::GeOrientation),
    DeathSpin {
        roll: Option<f32>,
        velocity: ee_base::math::types::GeOrientation,
    },
    Camouflaged(bool),
    SpecialAttack(bool),
    Formation {
        slot: Option<u32>,
        rank: i32,
    },
    EmptyLoad(u32),
    WakeTimer(i32),
    TurretAngle(usize, f32),
}

/// Only a successfully placed cheat unit recharges its linked complex part.
pub(super) fn ready_placed_unit(world: &mut crate::World, unit: Option<UnitHandle>) -> Option<()> {
    let parent = world.units().get_by_handle(unit)?;
    parent.rts.mTileNode?;
    let part = parent.unit.mComplexUnit?;
    let linked = world.units_mut().get_mut(part)?;
    linked.complex.mReloadTimer = 0;
    let stats = crate::ids::StatsHandle::opt_u64(linked.unit.mStats);
    let current = linked.complex.mPower;
    let power = world.upgrade(stats).map_or(0, |s| s.fields.mPower);
    if current != power {
        world.units_mut().get_mut(part)?.complex.mPower = power;
    }
    Some(())
}

pub(super) fn trail_remaining(time: i32, step: i32) -> i32 {
    time.wrapping_sub(step).max(0)
}

/// The class may change during delivery. Queue the effect observed at
/// expiry and leave the reset delay for the next borrow.
fn emit_trail_if_due(world: &mut crate::World, class: Option<UnitClassHandle>, unit: Option<UnitHandle>) -> bool {
    if let Some(id) = world.units().id_of_handle(unit) {
        let time = world.units().get(id).unwrap().complex.mTrailEffectTimer;
        if time > 0 {
            let step = world.simulation_clock().map_or(0, |p| p.mTickTimeMs);
            world.units_mut().get_mut(id).unwrap().complex.mTrailEffectTimer = trail_remaining(time, step);
            return false;
        }
    }
    let Some(class) = world.unit_classes().by_handle(class) else { return false };
    world.emit_effect(EffectRequest {
        graphic_effect: class.links.mTrailEffect.raw() as u64,
        place: EffectPlace::Unit { unit: UnitHandle::opt_u64(unit), keeps_unit: false, tag_point: 0, goal_index: 0 },
    });
    true
}

impl UnitEdit {
    pub(crate) fn apply_in(self, world: &mut crate::World, unit: impl Into<UnitRef>) -> Option<()> {
        let unit = unit.into();
        let id = unit.id_in(world.units())?;
        let tick_seconds = match self {
            Self::AdvanceWheels | Self::AdvanceOrbitals => world.simulation_clock().map_or(0., |p| p.mTickSeconds),
            _ => 0.,
        };
        let u = world.units_mut().get_mut(id)?;
        let c = &mut u.complex;
        match self {
            Self::AdvanceWheels => {
                if c.mNumWheels == 0 {
                    return Some(());
                }
                let stats = u.unit.mStats?;
                let mut input = crate::units::cu_wheel::EeUnitsWheelIn {
                    scale: u.physical_model.scale,
                    mode: c.mCurrentPhysicsAction,
                    speed: c.mVelocity,
                    yaw: c.mAngularVelocity.yaw,
                    tick_seconds,
                    ..Default::default()
                };
                let fields = &world.upgrade(stats.raw_u64())?.fields;
                input.inverse_max_velocity = fields.mInverseMaxVelocity;
                input.inverse_max_angular_velocity = fields.mInverseMaxAngularVelocity;
                input.max_velocity = fields.mMaxVelocity;
                let c = &mut world.units_mut().get_mut(id)?.complex;
                for wheel in c.mWheels.iter_mut().take(c.mNumWheels as usize) {
                    input.angle = wheel.angle;
                    input.radius = wheel.radius;
                    wheel.angle = crate::units::cu_wheel::wheel_angle(&input);
                }
            }
            Self::AdvanceOrbitals => {
                for orb in c.mOrbitals.iter_mut().take(c.mNumOrbitals as usize) {
                    orb.angle = ee_base::math::um::advance_orbital(orb.angle, orb.speed, tick_seconds);
                }
            }
            Self::TurnFarmPiece(yaw) => {
                // The corner animation can replace the wall's complex part.
                let part = u.unit.mComplexUnit?;
                let part = world.units().get(part)?;
                let mut t = part.physical_model.location;
                t.set_orientation(ee_base::math::transform::RotationOrder::Ypr, yaw, 0.0, 0.0);
                let handle = part.as_handle();
                return Self::Transform(t.m).apply_in(world, handle);
            }
            Self::LandResources(class) => {
                // The creating class supplies resources. A started action
                // may have changed the current class that supplies power.
                Self::ResourceFrom(class).apply_in(world, unit);
                let class = world.units().get(id).and_then(|u| world.class(u.unit.mUnitClass?));
                if class.is_some_and(|c| c.fields.mUnitType == super::ucg_ground::UNIT_TYPE_RADIO_MAN) {
                    return Self::PowerFromClass.apply_in(world, unit);
                }
            }
            Self::ResourceFrom(class) => {
                let fields = &world.unit_classes().by_handle(class)?.fields;
                let (kind, amount) = (fields.mResourceType as u32, fields.mResourceAmount);
                let dest = &mut world.units_mut().get_mut(id)?.unit;
                dest.mResourceType = kind;
                if kind != 0 {
                    dest.mResourceAmount = amount;
                }
            }
            Self::PowerFromClass => {
                let class = u.unit.mUnitClass?;
                let power = world.class(class)?.fields.mPower;
                world.units_mut().get_mut(id)?.complex.mPower = power;
            }
            Self::LaunchTimers => {
                let class = c.mLauncherClass?;
                let delay = world.class(class)?.fields.mMissileDelayTime;
                let fields = &mut world.units_mut().get_mut(id)?.complex;
                fields.mFlightTime = delay;
                fields.mCloaked = 300_000;
            }
            Self::Velocity(_) | Self::FullSpeed => {
                let stats = u.unit.mStats?;
                let fields = &world.upgrade(stats.raw_u64())?.fields;
                let speed = if let Self::Velocity(v) = self { v } else { fields.mMaxVelocity };
                let bc = fields.mBC;
                crate::units::cu_inline::set_velocity(&mut world.units_mut().get_mut(id)?.complex, bc, speed);
            }
            Self::FlightTime(t) => c.mFlightTime = t,
            Self::WorkTimer(t) => c.mWorkTimer = t,
            Self::ClearResourceAmount => u.unit.mResourceAmount = 0,
            Self::ConversionEffect(v) => c.mConversionEffect.mValue = v,
            Self::ClearConversionStart => c.mConversionStartTime = 0,
            Self::Cloaked(v) => c.mCloaked = v,
            Self::LaunchYaw(yaw) => c.mLaunchYaw = yaw,
            Self::GrowTime(v) => c.mGrowTime = v,
            Self::Contact(p) => c.mInitialContactLocation = p,
            Self::ProjectileStart([x, y, z]) => {
                let start = &mut c.mProjectileStart;
                if start.x != x || start.y != y || start.z != z {
                    *start = ee_base::math::types::Ge3DPoint { x, y, z };
                }
            }
            Self::StartContact => {
                let m = &u.physical_model.location.m;
                let p = ee_base::math::types::Ge3DPoint::new(m[0][3], m[1][3], m[2][3]);
                if c.mInitialContactLocation != p {
                    c.mInitialContactLocation = p;
                }
                if c.mInitialContactHeading != 0.0 {
                    c.mInitialContactHeading = 0.0;
                }
            }
            Self::RaiseToCruise(class) => {
                let cruise = world.unit_classes().by_handle(class)?.fields.mCruiseAltitude;
                let height = &mut world.units_mut().get_mut(id)?.complex.mHeight;
                if *height < cruise {
                    *height = cruise;
                }
            }
            Self::Opacity(v) => c.mOpacity = v,
            Self::Orientation(v) => c.mOrientation = v,
            Self::DeathSpin { roll, velocity } => {
                if let Some(v) = roll.filter(|&v| c.mF220 != v) {
                    c.mF220 = v;
                }
                c.mAngularVelocity = velocity;
            }
            Self::Camouflaged(v) => c.mCamouflageTimer = (c.mCamouflageTimer & 0x7fff_ffff) | (u32::from(v) << 31),
            Self::SpecialAttack(v) => c.mIsSpecialAttack = v,
            Self::Formation { slot, rank } => {
                if let Some(slot) = slot {
                    c.mFormationSlot = slot;
                }
                c.mFormationRank = rank;
            }
            Self::EmptyLoad(resource) => {
                u.unit.mResourceAmount = 0;
                u.unit.mResourceType = resource;
            }
            Self::WakeTimer(v) if c.mWakeTimer != v => c.mWakeTimer = v,
            Self::WakeTimer(_) => {}
            Self::TurretAngle(i, v) => c.mTurretAngles[i] = v,
            Self::Launcher(class) => {
                let launcher = world.unit_classes().id_of_handle(class);
                world.units_mut().get_mut(id)?.complex.mLauncherClass = launcher;
            }
            Self::RememberMaxHitPoints => {
                let stats = world.units().get(id)?.unit.mStats?;
                let hp = world.upgrade(stats.raw_u64())?.fields.mMaxHitPoints;
                world.units_mut().get_mut(id)?.complex.mLastHitPoints = hp;
            }
            Self::HealDelayFrom(class) => {
                let delay = world.unit_classes_mut().by_handle_mut(class)?.fields.mHealDelay;
                world.units_mut().get_mut(id)?.complex.mHealSearchTimer = delay;
            }
            Self::LoadoutFrom(class) => {
                let base = world.unit_classes_mut().by_handle_mut(class)?;
                let (ammo, behavior) = (base.fields.mAmmunition, base.links.mBehavior);
                let u = &mut world.units_mut().get_mut(id)?.complex;
                u.mAmmunition = ammo as u32;
                u.mBehavior = behavior;
            }
            Self::GatherBehavior => {
                let behavior = crate::world::unit_fields::behavior_id_from_index(world, 5);
                world.units_mut().get_mut(id)?.complex.mBehavior = behavior;
            }
            Self::RestoreBehavior => {
                let class = world.units().get(id)?.unit.mUnitClass?;
                let behavior = world.class(class)?.links.mBehavior;
                world.units_mut().get_mut(id)?.complex.mBehavior = behavior;
            }
            Self::CopyTransform(src) => {
                let matrix = world.units().get_by_handle(src).map_or([[0.; 4]; 4], |s| s.physical_model.location.m);
                world.units_mut().get_mut(id)?.physical_model.location.m = matrix;
            }
            Self::Transform(matrix) => u.physical_model.location.m = matrix,
            Self::Position(x, y, z) => {
                let m = &mut u.physical_model.location.m;
                m[0][3] = x;
                m[1][3] = y;
                if let Some(z) = z {
                    m[2][3] = z;
                }
            }
            Self::KeepMapPosition => {
                let m = &u.physical_model.location.m;
                c.mLastMapPosition = ee_base::math::types::Ge3DPoint { x: m[0][3], y: m[1][3], z: m[2][3] };
            }
            Self::ModelFrame(frame) => u.physical_model.frame = frame,
            Self::ModelScale(scale) => u.physical_model.scale = scale,
            Self::Color(color) if c.mColor != color => c.mColor = color,
            Self::Color(_) => {}
            Self::Collidable(v) => c.mIsCollidable = i32::from(v),
            Self::Hideable(v) => c.mCanBeHidden = v,
            Self::Command(action) => c.mCommand = action,
            Self::AddGeneratedEffect(effect) => c.mAreaEffects.items.push(effect),
            Self::ClearReleasedEffects(kind) => kind.get_mut(c).clear(),
            Self::FireEffect(handle) => c.mFireEffect.mValue = handle,
            Self::ProductionTime(time) => c.mProductionTime = time,
            Self::RottingTime(time) => c.mRottingAwayTime = time,
            Self::RegenerationTimer(time) => c.mRegenerationTimer = time,
            Self::PhysicsAction(action) => c.mCurrentPhysicsAction = action,
            Self::Commandable(allowed) => c.mIsCommandable = allowed,
            Self::Refuel(class) => {
                let stats = u.unit.mStats;
                let flight = stats.and_then(|s| world.upgrade(s.raw_u64())).map(|s| s.fields.mFlightTime);
                let ammo = world
                    .unit_classes()
                    .by_handle(class)
                    .filter(|c| !c.fields.mIsParatrooperBomber)
                    .map(|c| c.fields.mAmmunition as u32);
                let aircraft = &mut world.units_mut().get_mut(id)?.complex;
                if let Some(time) = flight {
                    aircraft.mFlightTime = time;
                }
                if let Some(amount) = ammo {
                    aircraft.mAmmunition = amount;
                }
            }
            Self::DisableCommands => c.mIsCommandable = false,
            Self::AnimationPaused(paused) => c.mIsAnimationPaused = paused,
            Self::AnimationTime(time) => c.mAnimationTime = time,
            Self::NextFrame(frame) => c.mNextFrame = frame,
            Self::AnimationFrame { next, fraction } => {
                if c.mAnimationFraction != fraction {
                    c.mAnimationFraction = fraction;
                }
                c.mNextFrame = next;
            }
            Self::ResetTrailFrom(class) => {
                let effect = world.unit_classes().by_handle(class)?.links.mTrailEffect.raw() as u64;
                let duration = world.shared.graphic_effects.active_fields(effect).unwrap_or_default().mTime1;
                world.units_mut().get_mut(id)?.complex.mTrailEffectTimer = duration as i32;
            }
            #[cfg(test)]
            Self::TrailTimer(time) => c.mTrailEffectTimer = time,
            Self::RememberHitPoints => c.mLastHitPoints = u.unit.mHitPoints,
            Self::OwnLauncher => c.mLauncherClass = u.unit.mUnitClass,
            // Preserve the sign of zero when the previous and new heights compare equal.
            Self::Height(height) if c.mHeight != height => c.mHeight = height,
            Self::Height(_) => {}
            Self::FlightHeight(height) => c.mHeight = height,
            Self::ExitingUnit(id) => c.mExitingUnitID = id,
            Self::Facing(facing) => c.mFacing = facing,
            Self::Tinted(tinted) => c.mIsTinted = tinted,
            Self::SpendFaith(cost) => c.mPower = c.mPower.wrapping_sub(cost),
            Self::Power(power) => c.mPower = power,
        }
        Some(())
    }
}

/// The model being edited. Editor commands identify their parent by its
/// live RTS ID. Resolve the parent and its complex part in the same arena.
pub enum EditTarget {
    Direct(Option<UnitHandle>),
    EditorUnit(u32),
}

impl EditTarget {
    pub fn set_transform_in(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        matrix: [[f32; 4]; 4],
        sim_world: &mut crate::World,
    ) -> Option<()> {
        self.edit(&mut crate::units::eu_more::Game::for_owner(owner), UnitEdit::Transform(matrix), sim_world)
    }
    #[cfg(test)]
    pub fn set_transform(self, matrix: [[f32; 4]; 4], sim_world: &mut crate::World) -> Option<()> {
        self.edit(&mut crate::units::eu_more::Game, UnitEdit::Transform(matrix), sim_world)
    }

    fn resolve(self, world: &crate::World) -> Option<Option<UnitHandle>> {
        let parent = match self {
            Self::Direct(unit) => return Some(unit),
            Self::EditorUnit(id) => crate::units::ffi::resolve_unit_in(world, id)?,
        };
        world.units().key_of(parent.unit.mComplexUnit?).map(Some)
    }

    /// Resolve editor links against the same arena as the model write.
    pub(super) fn edit(
        self,
        records: &mut impl crate::units::eu_more::UnitRecords,
        edit: UnitEdit,
        sim_world: &mut crate::World,
    ) -> Option<()> {
        if matches!(self, Self::Direct(None)) {
            return None;
        }
        records.records(|world| edit.apply_in(world, self.resolve(world)?), sim_world)
    }
}

/// A dying unit's owner launches the spawn at its container, or at itself.
pub struct DeathSpawn {
    pub class: UnitClassHandle,
    pub owner: Option<u32>,
    pub position: [f32; 3],
    pub tile: [i32; 2],
}

/// A positional sound, with the initiating class retained for virtual sound projection.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct UnitSound {
    pub class: Option<UnitClassHandle>,
    pub unit: Option<UnitHandle>,
    pub sound: u64,
}

/// Placement owns its inputs. Terrain edits resolve the published map again
/// after any slope capture or creation callback.
#[derive(Default)]
pub struct PlacementWorld {
    pub(super) map: u64,
    pub player: Option<PlayerHandle>,
    pub land_building: bool,
    pub(super) profile: super::uc_create::ClassProfile,
}

struct PlacementForClass(Option<UnitClassHandle>);

impl super::player::PlayerQuery for PlacementForClass {
    type Output = PlacementWorld;
    fn read(self, world: &crate::World, player: Option<PlayerHandle>) -> PlacementWorld {
        // A pending class can suppress button checks. Construction itself
        // still needs a registered profile, as does the class media lookup.
        let land_building = world
            .unit_classes()
            .by_handle_or_pending(self.0)
            .is_some_and(|c| super::cls_dispatch::is_land_building(c.fields.mCategory as usize));
        let profile = super::uc_create::ClassProfile::in_world(world, self.0).unwrap_or_default();
        let map = super::rec::order_map(world).map_or(0, |map| map.handle());
        PlacementWorld { map, player, land_building, profile }
    }
}

#[test]
fn placement_keeps_the_resolved_player_and_pending_class() {
    use super::player::PlayerQuery;
    let mut world = crate::World::new();
    let pending = world.unit_classes_mut().alloc_pending();
    world.unit_classes_mut().by_handle_mut(pending).unwrap().fields.mCategory = 2;
    let placement = PlacementForClass(Some(pending)).read(&world, Some(PlayerHandle::fixture(71)));
    assert_eq!(placement.player, Some(PlayerHandle::fixture(71)));
    assert!(placement.land_building);
    assert_eq!(placement.map, 0);
    assert_eq!(placement.profile.handle, None);
    let handle = world.unit_classes_mut().insert(crate::ids::ClassId::new(1), crate::world::UnitClass::new());
    world.unit_classes_mut().by_handle_mut(handle).unwrap().fields.mCategory = 2;
    let snapshot = PlacementForClass(Some(handle)).read(&world, Some(PlayerHandle::fixture(71)));
    world.unit_classes_mut().by_handle_mut(handle).unwrap().fields.mCategory = 1;
    assert_eq!(snapshot.profile.category, 2);
    assert_eq!(PlacementForClass(Some(handle)).read(&world, Some(PlayerHandle::fixture(71))).profile.category, 1);
}

/// The passenger count is fixed after the timer capture. The occupants are
/// resolved again after each heal, which can run other gameplay callbacks.
pub struct GarrisonScan {
    pub(super) carrier: Option<UnitHandle>,
    slots: Option<core::ops::Range<u32>>,
}

impl GarrisonScan {
    pub(super) fn new(carrier: Option<UnitHandle>) -> Self {
        Self { carrier, slots: None }
    }

    pub(super) fn remaining(&mut self, count: u32) -> &mut core::ops::Range<u32> {
        self.slots.get_or_insert(0..count)
    }

    pub(super) fn finished(&self) -> bool {
        self.slots.as_ref().is_some_and(|r| r.is_empty())
    }

    pub(super) fn next_in(
        &mut self,
        w: &crate::World,
        unit: Option<UnitHandle>,
    ) -> Option<(Option<UnitHandle>, crate::combat::EeCombatHealIn)> {
        let u = crate::units::rec::unit_in(w, unit)?;
        let healer_stats = w.upgrade(crate::ids::StatsHandle::opt_u64(u.unit.mStats))?;
        self.remaining(u.complex.mCargo.len() as u32).find_map(|index| {
            let target = w.units().get((*u.complex.mCargo.get(index as usize)?)?)?;
            let target_stats = w.upgrade(crate::ids::StatsHandle::opt_u64(target.unit.mStats))?;
            Some((
                target.key(),
                crate::combat::EeCombatHealIn {
                    hit_points: target.unit.mHitPoints,
                    healing: healer_stats.fields.mHealingPoints,
                    max_hit_points: target_stats.fields.mMaxHitPoints,
                },
            ))
        })
    }
}

/// A published map has to match the installed one. Before publication,
/// use the active map, as the original tile lookup did.
pub(super) fn placement_tile(
    world: &crate::World,
    [x, y]: [i32; 2],
) -> Option<(&crate::world::Map, &crate::world::Tile)> {
    use super::rec::MapSource;
    let handle = MapSource::Published.select(world).map_or(0, |m| m.as_handle());
    let map = MapSource::Active(handle).select(world)?;
    Some((map, map.tile(x.into(), y.into())?))
}

/// Check the computed launch tile before consulting the order terrain.
/// A valid tile from the installed map works even before publication.
pub(super) fn launch_tile_in(world: &crate::World, tile: [i32; 2], point: [f32; 3]) -> [i32; 2] {
    if placement_tile(world, tile).is_some() {
        return tile;
    }
    let map = super::rec::MapSource::Order.select(world).expect("terrain map");
    let (_, x, y) = crate::terrain::ground::closest_tile_in(map, point);
    [x, y]
}

/// Snapshot the physical frame only on ticks requiring a visibility test.
struct SoundView {
    models: std::sync::Arc<crate::geom::catalog::ModelCatalog>,
    location: ee_base::math::types::GeTransformation,
    scale: f32,
    model: Option<crate::geom::catalog::ModelId>,
    frame: u32,
    built: Option<crate::world::unit::ModelVolumes>,
}

impl SoundView {
    fn read(world: &crate::World, model: &crate::world::UnitPhysicalModel) -> Self {
        Self {
            models: world.graphics().models().clone(),
            location: model.location,
            scale: model.scale,
            model: model.model,
            frame: model.frame,
            built: model.built_volumes(),
        }
    }

    fn visible(&self, (viewport, ortho): &(crate::geom::viewport::GeViewport, bool)) -> bool {
        use crate::geom::visibility::{frame_visible, volumes_visible};
        match &self.built {
            Some(volumes) => volumes_visible(&self.location, self.scale, volumes, viewport, *ortho),
            None => self
                .model
                .and_then(|id| self.models.info(id))
                .is_some_and(|info| frame_visible(&self.location, self.scale, info, self.frame, viewport, *ortho)),
        }
    }
}

/// Off-screen voices only need the slower update. Do not query the camera
/// on a full refresh tick or when this unit has no work.
fn refresh_due(id: u32, tick: u32, visible: impl FnOnce() -> bool) -> bool {
    refresh_phase(id, tick) && (id % 21 == tick % 21 || visible())
}

/// The ticks on which a visible unit's voice is refreshed.
fn refresh_phase(id: u32, tick: u32) -> bool {
    id % 3 == tick % 3
}

fn scheduled_sound(world: &crate::World, unit: UnitRef) -> Option<u64> {
    let u = unit.get_in(world.units())?;
    let current = u.complex.mSound.filter(|_| !world.shared.sounds.unheard())?;
    let tick = world.simulation_clock().map_or(0, |p| p.mNumTicksDone);
    if !refresh_phase(u.rts.mUnitID, tick) {
        return None;
    }
    let audio = super::audio::UnitAudio::of_sound(world, Some(current));
    let sample = audio.sample()?;
    if !refresh_due(u.rts.mUnitID, tick, || SoundView::read(world, &u.physical_model).visible(&world.camera.game)) {
        return None;
    }
    let class = u.unit.mUnitClass.and_then(|id| world.class(id));
    let graphic = super::uu_body::linked_graphic(world, u, class);
    let sounds = world
        .graphics()
        .part(graphic.raw() as u64, u.complex.mAnimation as usize, crate::geom::graphic::Tags::Count)
        .sounds;
    sounds.into_iter().find(|&s| s != 0 && audio.catalog.sample_id(s as usize).unwrap_or(u32::MAX) == sample)
}

fn refresh_voice(world: &mut crate::World, unit: UnitRef, class: Option<UnitClassHandle>) -> bool {
    let Some(sound) = scheduled_sound(world, unit) else { return false };
    let params = super::uck_dispatch::SpatialSound::read(
        world,
        unit.handle,
        crate::units::unit_queries::DispatchClass::Given(class),
    )
    .parameters(world, sound);
    super::step::UnitStep::for_tick(world, unit).adjust_sound(params);
    true
}

#[cfg(test)]
pub struct SoundSchedule {
    pub tick: u32,
    pub id: u32,
    pub audio: crate::units::audio::UnitAudio,
}

/// Data and operations consumed by unit-class behavior.
pub trait UcHost {
    #[cfg(not(test))]
    fn map_records<R>(&mut self, read: impl FnOnce(&crate::World) -> R, sim_world: &crate::World) -> R;
    #[cfg(test)]
    fn map_records<R>(&mut self, _read: impl FnOnce(&crate::World) -> R, _sim_world: &crate::World) -> R {
        panic!("unexpected map query")
    }
    #[cfg(not(test))]
    fn action_owner(&self) -> &dyn crate::world::game_hooks::GameWorld;
    #[cfg(test)]
    fn action_owner(&self) -> &dyn crate::world::game_hooks::GameWorld {
        panic!("unexpected live action in mock host")
    }
    #[cfg(not(test))]
    fn session_owner(&self) -> Option<&dyn crate::world::game_hooks::GameWorld> {
        Some(self.action_owner())
    }
    #[cfg(test)]
    fn session_owner(&self) -> Option<&dyn crate::world::game_hooks::GameWorld> {
        None
    }
    #[cfg(test)]
    fn idle_draw(&mut self) -> f32 {
        panic!("unexpected idle draw")
    }
    #[cfg(test)]
    fn animation_clock(
        &mut self,
        _class: Option<UnitClassHandle>,
        _unit: Option<UnitHandle>,
        _input: &mut crate::units::animate::EeUnitsAnimateIn,
        _sim_world: &crate::World,
    ) {
        panic!("unexpected animation clock")
    }
    fn fires_over_walls(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> bool {
        self.session_owner().is_some_and(|owner| {
            super::unit_queries::UnitQueries { unit, class: None }.inspect_target_for(
                owner,
                |target| target.stats().is_some_and(|stats| stats.mCanFireOverWalls),
                sim_world,
            )
        })
    }
    #[cfg(test)]
    fn animation_progress(&mut self, unit: Option<UnitHandle>) -> (u32, bool, u32) {
        panic!("unexpected animation state lookup for {unit:?}")
    }
    /// The pause, the model's frame and the time that the animation clock decided on.
    #[cfg(not(test))]
    fn apply_clock(
        &mut self,
        unit: UnitRef,
        clock: &crate::units::animate::EeUnitsAnimateOut,
        sim_world: &mut crate::World,
    ) {
        let Some(id) = unit.id_in(sim_world.units()) else { return };
        if clock.set_frame {
            crate::units::cu_small::place_animation_frame(sim_world, id, clock.frame);
        }
        let Some(unit) = sim_world.units_mut().get_mut(id) else { return };
        if clock.set_paused {
            unit.complex.mIsAnimationPaused = clock.paused;
        }
        if clock.set_time {
            unit.complex.mAnimationTime = clock.time;
        }
    }
    #[cfg(test)]
    fn apply_clock(
        &mut self,
        unit: UnitRef,
        clock: &crate::units::animate::EeUnitsAnimateOut,
        sim_world: &mut crate::World,
    ) {
        if clock.set_paused {
            self.edit_unit(unit, UnitEdit::AnimationPaused(clock.paused), sim_world);
        }
        if clock.set_frame {
            self.edit_unit(unit.handle, UnitEdit::ModelFrame(clock.frame), sim_world);
        }
        if clock.set_time {
            self.edit_unit(unit, UnitEdit::AnimationTime(clock.time), sim_world);
        }
    }
    #[cfg(not(test))]
    fn start_tick(
        &mut self,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        start: TickStart,
        sim_world: &mut crate::World,
    ) -> Option<(u32, bool)>;

    #[cfg(test)]
    fn animation_frame(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> u32 {
        self.session_owner()
            .and_then(|owner| crate::units::rec::with_unit_in(owner, unit, |u| u.physical_model.frame, sim_world))
            .unwrap_or_default()
    }
    #[cfg(test)]
    fn foundation(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> bool {
        use crate::units::kinds::{EE_OBJECT_KIND_COMPLEX_UNIT, EE_UNIT_OBJECT_KINDS};
        self.session_owner()
            .and_then(|owner| {
                crate::units::rec::with_unit_in(
                    owner,
                    unit,
                    |u| {
                        let complex =
                            EE_UNIT_OBJECT_KINDS[u.rts.mObjectKind.mValue as usize] & EE_OBJECT_KIND_COMPLEX_UNIT != 0;
                        complex && u.complex.mIsFoundation
                    },
                    sim_world,
                )
            })
            .unwrap_or(false)
    }

    #[cfg(not(test))]
    fn advance_orbitals(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World);
    #[cfg(test)]
    fn advance_orbitals(&mut self, unit: Option<UnitHandle>, _sim_world: &mut crate::World) {
        panic!("unexpected advance_orbitals for {unit:?}")
    }

    /// A standalone sound refresh stops before command work. Animal and
    /// armed ticks can continue directly unless they emit a voice adjustment.
    #[cfg(not(test))]
    fn finish_tick(
        &mut self,
        unit: UnitRef,
        sound_class: Option<Option<UnitClassHandle>>,
        command: Option<CommandTick>,
        sim_world: &mut crate::World,
    ) -> u32;
    #[cfg(test)]
    fn finish_tick(
        &mut self,
        unit: UnitRef,
        sound_class: Option<Option<UnitClassHandle>>,
        command: Option<CommandTick>,
        sim_world: &crate::World,
    ) -> u32 {
        let unit = unit.handle;
        if let Some(class) = sound_class {
            if let Some(SoundSchedule { tick, id, audio }) = self.sound_schedule(UnitHandle::from_u64(unit)) {
                if refresh_due(id, tick, || self.sound_in_view(UnitHandle::from_u64(unit))) {
                    let sample = self.playing_sample(&audio);
                    let sounds = self.model_sounds(UnitHandle::from_u64(unit), None);
                    if let Some(sound) =
                        sounds.into_iter().find(|&s| s != 0 && self.sample_id(&audio.catalog, s) == sample)
                    {
                        self.adjust_sound(UnitSound { class, unit: UnitHandle::from_u64(unit), sound }, sim_world);
                    }
                }
            }
        }
        let Some(policy) = command else { return 0 };
        if let CommandTick::Priest { class } = policy {
            self.regenerate_power(class, UnitHandle::from_u64(unit));
        }
        let command = self.unit_command(UnitHandle::from_u64(unit), sim_world);
        match command {
            ACTION_UNIT_ROTTING => {
                self.advance_rot(UnitHandle::from_u64(unit));
            }
            ACTION_RESOURCES_ROTTING if matches!(policy, CommandTick::BodyOrResources) => {
                self.decay_resources(UnitHandle::from_u64(unit))
            }
            _ => {}
        }
        command
    }

    #[cfg(test)]
    fn regenerate_power(&mut self, class: Option<UnitClassHandle>, unit: Option<UnitHandle>) {
        panic!("unexpected priest power for class {class:?}, unit {unit:?}")
    }
    #[cfg(test)]
    fn advance_rot(&mut self, unit: Option<UnitHandle>) -> i32 {
        panic!("unexpected advance_rot for {unit:?}")
    }
    #[cfg(test)]
    fn decay_resources(&mut self, unit: Option<UnitHandle>) {
        panic!("unexpected decay_resources for {unit:?}")
    }
    #[cfg(not(test))]
    fn advance_combat_timers(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World);
    #[cfg(test)]
    fn advance_combat_timers(&mut self, unit: Option<UnitHandle>, _sim_world: &mut crate::World) {
        panic!("unexpected advance_combat_timers for {unit:?}")
    }
    #[cfg(test)]
    fn projectile_class(
        &mut self,
        class: Option<UnitClassHandle>,
        sim_world: &mut crate::World,
    ) -> Option<UnitClassHandle> {
        self.class_profile(class, sim_world).projectile
    }
    #[cfg(test)]
    fn turn_mounts(
        &mut self,
        unit: Option<UnitHandle>,
        input: super::turret::EeUnitsTurretsIn,
        _sim_world: &mut crate::World,
    ) {
        panic!("unexpected turret motion for {unit:?}: {input:?}");
    }
    #[cfg(test)]
    fn attack_animation(&mut self, unit: Option<UnitHandle>) -> crate::units::animate::EeUnitsAnimateIn {
        panic!("unexpected attack model lookup for {unit:?}")
    }

    #[cfg(test)]
    fn begin_dying_animation(&mut self, unit: Option<UnitHandle>, _sim_world: &mut crate::World) -> bool {
        panic!("unexpected dying animation for {unit:?}")
    }
    fn launch_projectile(
        &mut self,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        location: [f32; 3],
        sim_world: &mut crate::World,
    ) {
        #[cfg(not(test))]
        crate::units::uck_dispatch::game::launch_projectile(
            self.action_owner(),
            class,
            UnitHandle::opt_u64(unit),
            location,
            sim_world,
        );
        #[cfg(test)]
        panic!("unexpected launch {class:?} {unit:?} {location:?}");
    }
    #[cfg(test)]
    fn centre_move(&mut self, unit: Option<UnitHandle>, _sim_world: &mut crate::World) -> super::uc_create::CentreMove {
        panic!("unexpected centre movement for {unit:?}")
    }
    #[cfg(test)]
    fn initialize_health(
        &mut self,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        _sim_world: &mut crate::World,
    ) {
        panic!("unexpected health restoration for {class:?} {unit:?}");
    }
    #[cfg(test)]
    fn initialize_loadout(
        &mut self,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        _sim_world: &mut crate::World,
    ) {
        panic!("unexpected loadout for {class:?} {unit:?}");
    }
    #[cfg(test)]
    fn launch_site(
        &mut self,
        unit: Option<UnitHandle>,
        _tile: [i32; 2],
        _point: [f32; 3],
        _flaming: bool,
    ) -> ([i32; 2], super::uc_create::SpecialShot) {
        panic!("unexpected launch site check for {unit:?}")
    }
    #[cfg(test)]
    fn tick_ms(&mut self) -> i32 {
        0
    }

    /// Return the timer edit to apply after emission has completed.
    #[cfg(not(test))]
    fn trail_reset(
        &mut self,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> Option<UnitEdit>;
    #[cfg(test)]
    fn trail_reset(
        &mut self,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> Option<UnitEdit> {
        if self.advance_trail(unit, sim_world) {
            return None;
        }
        self.emit_trail(class, unit).map(UnitEdit::TrailTimer)
    }
    #[cfg(test)]
    fn advance_trail(&mut self, unit: Option<UnitHandle>, _sim_world: &mut crate::World) -> bool {
        panic!("unexpected trail tick for {unit:?}")
    }
    #[cfg(test)]
    fn emit_trail(&mut self, class: Option<UnitClassHandle>, unit: Option<UnitHandle>) -> Option<i32> {
        panic!("unexpected trail for {class:?}, {unit:?}")
    }
    fn ripple_step(
        &mut self,
        class: Option<UnitClassHandle>,
        unit: UnitRef,
        projectile: bool,
        sim_world: &crate::World,
    ) -> Option<crate::units::uc_anim::RippleStep> {
        #[cfg(not(test))]
        {
            crate::units::uc_anim::RippleStep::read(self.action_owner(), class, unit, projectile, sim_world)
        }
        #[cfg(test)]
        panic!("unexpected ripple timing for {class:?}, {} (projectile={projectile})", unit.handle)
    }
    #[cfg(test)]
    fn emit_ripple(&mut self, graphic_effect: u64, at: &ee_base::math::types::GeTransformation) {
        panic!("unexpected ripple for {graphic_effect} at {:?}", at.m);
    }
    #[cfg(test)]
    fn unit_velocity(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> f32 {
        crate::units::rec::with_unit_in(self.action_owner(), unit, |u| u.complex.mVelocity, sim_world)
            .unwrap_or_default()
    }
    #[cfg(test)]
    fn ground_attack(&mut self, location: [f32; 3]) -> GoalId {
        panic!("unexpected ground attack at {location:?}")
    }
    fn assign_unit_goal(&mut self, unit: Option<UnitHandle>, goal: GoalId, sim_world: &mut crate::World) {
        #[cfg(not(test))]
        crate::units::goals::unit_set_goal_in(
            self.action_owner(),
            unit,
            crate::units::goals::QueueEntry { index: 0, goal: Some(goal) },
            false,
            sim_world,
        );
        #[cfg(test)]
        panic!("unexpected goal {goal} on {unit:?}", goal = GoalId::tag(goal));
    }
    #[cfg(test)]
    fn set_projectile_owner(&mut self, shot: Option<UnitHandle>, owner: Option<UnitHandle>) {
        panic!("unexpected projectile {shot:?} owned by {owner:?}");
    }
    fn muzzle_flash(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> Option<u64> {
        crate::units::rec::with_unit_and_class_in(
            self.action_owner(),
            unit,
            |_, _, class| {
                let flash = class?.links.mMuzzleFlashEffect.raw() as u64;
                (flash != 0).then_some(flash)
            },
            sim_world,
        )
        .flatten()
    }
    #[cfg(test)]
    fn assign_projectile_goal(
        &mut self,
        shot: Option<UnitHandle>,
        target: Option<UnitHandle>,
        point: [f32; 3],
        sim_world: &mut crate::World,
    ) {
        crate::units::goals::CombatOrder::Launch { target, point }.assign(self.action_owner(), shot, sim_world);
    }
    #[cfg(test)]
    fn death_sound(&mut self, unit: Option<UnitHandle>) -> crate::units::audio::Cue {
        panic!("unexpected death sound for {unit:?}")
    }
    fn play_death_sound(
        &mut self,
        sound: crate::units::audio::Cue,
        parameters: [f32; 3],
        sim_world: &mut crate::World,
    ) {
        sound.play(self.action_owner(), crate::units::audio::Playback::Spatial(parameters), sim_world);
    }
    #[cfg(test)]
    fn building_disabled(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> bool {
        crate::units::rec::with_unit_in(self.action_owner(), unit, |u| u.complex.mIsDisabled, sim_world)
            .unwrap_or(false)
    }
    #[cfg(test)]
    fn continue_production(&mut self, unit: Option<UnitHandle>) {
        panic!("unexpected production queue {unit:?}")
    }
    fn is_land_building(&mut self, class: Option<UnitClassHandle>, sim_world: &crate::World) -> bool {
        crate::units::cls_dispatch::class_is_land_building(class, sim_world)
    }

    #[cfg(test)]
    fn project_ground(&mut self, map: u64, point: [f32; 3]) -> [f32; 3] {
        panic!("unexpected map projection {map} {point:?}")
    }

    /// The forced move used to redirect produced and released units.
    fn new_location(&mut self, [x, y, z]: [f32; 3], sim_world: &mut crate::World) -> GoalId {
        crate::units::goal_calls::goal_new_location_in(
            self.action_owner(),
            false,
            crate::units::location::EeUnitsLocationGoal {
                location: [x, y, z],
                forced_move: true,
                ..Default::default()
            },
            sim_world,
        )
    }

    /// Complex units use their model position, simple units the centre of the tile at its height.
    #[cfg(not(test))]
    fn world_position(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> [f32; 3];
    #[cfg(test)]
    fn world_position(&mut self, unit: Option<UnitHandle>, _sim_world: &crate::World) -> [f32; 3] {
        panic!("unexpected position query on {unit:?}")
    }
    /// The physical model's translation, without a tile-centre fallback.
    #[cfg(test)]
    fn physical_position(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> [f32; 3] {
        let mut m = [[0.; 4]; 4];
        self.read_transform(unit, &mut m, sim_world);
        [m[0][3], m[1][3], m[2][3]]
    }

    fn tile_is_free(&mut self, xy: [i32; 2], sim_world: &crate::World) -> bool {
        self.map_records(|world| super::uc_rest::tile_free_in_world(world, xy), sim_world)
    }
    #[cfg(test)]
    fn unit_tile(&mut self, unit: Option<UnitHandle>) -> u64 {
        panic!("unexpected unit_tile query for {unit:?}")
    }
    fn tile_coords(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> [i32; 2] {
        crate::units::rec::with_unit_in(self.action_owner(), unit, |u| [u.rts.mTileX, u.rts.mTileY], sim_world)
            .unwrap_or_default()
    }
    /// Resolve the table row and its construction inputs in one read, before any creation callback.
    #[cfg(not(test))]
    fn class_by_type(
        &mut self,
        unit_type: u32,
        sim_world: &crate::World,
    ) -> (Option<UnitClassHandle>, crate::units::uc_create::ClassProfile);
    #[cfg(test)]
    fn class_by_type(
        &mut self,
        unit_type: u32,
        _sim_world: &mut crate::World,
    ) -> (Option<UnitClassHandle>, crate::units::uc_create::ClassProfile) {
        let profile = super::rec::ClassRef::at(unit_type as usize)
            .and_then(super::uc_create::ClassProfile::read)
            .unwrap_or_default();
        (profile.handle, profile)
    }
    #[cfg(test)]
    fn class_of_unit(&mut self, unit: Option<UnitHandle>) -> Option<UnitClassHandle> {
        panic!("unexpected class lookup for {unit:?}")
    }
    #[cfg(test)]
    fn passenger_count(&self, unit: Option<UnitHandle>, sim_world: &crate::World) -> u32 {
        crate::units::rec::with_unit_in(self.action_owner(), unit, |u| u.complex.mCargo.len() as u32, sim_world)
            .unwrap_or_default()
    }
    #[cfg(test)]
    fn unit_ground_height(&mut self, unit: Option<UnitHandle>) -> f32 {
        panic!("unexpected ground height query for {unit:?}")
    }
    #[cfg(test)]
    fn tile_at(&mut self, xy: [i32; 2]) -> u64 {
        panic!("unexpected tile query at {xy:?}")
    }

    /// Set the complex unit's transformation, updating tile membership.
    fn apply_transform(&mut self, unit: Option<UnitHandle>, m: &[[f32; 4]; 4], sim_world: &mut crate::World) {
        #[cfg(not(test))]
        crate::units::u12a_small::set_transformation(
            &mut crate::units::cu_body::game::Game::for_owner(self.action_owner()),
            UnitHandle::opt_u64(unit),
            m,
            true,
            sim_world,
        );
        #[cfg(test)]
        panic!("unexpected transformation of unit {unit:?}: {m:?}");
    }
    fn read_transform(&mut self, unit: Option<UnitHandle>, out: &mut [[f32; 4]; 4], sim_world: &crate::World) {
        if let Some(matrix) =
            crate::units::rec::with_unit_in(self.action_owner(), unit, |u| u.physical_model.location.m, sim_world)
        {
            *out = matrix;
        }
    }
    #[cfg(not(test))]
    fn queued_goal_at(
        &mut self,
        unit: Option<UnitHandle>,
        slot: (usize, usize),
        sim_world: &mut crate::World,
    ) -> Option<Option<GoalId>>;
    #[cfg(test)]
    fn queued_goal_at(
        &mut self,
        _: Option<UnitHandle>,
        _: (usize, usize),
        _sim_world: &mut crate::World,
    ) -> Option<Option<GoalId>> {
        unreachable!("unexpected queued goal read")
    }
    fn first_queued_goal(
        &mut self,
        unit: Option<UnitHandle>,
        queue: usize,
        sim_world: &mut crate::World,
    ) -> Option<GoalId> {
        self.queued_goal_at(unit, (queue, 0), sim_world).flatten()
    }
    fn read_goal_location(&mut self, goal: Option<GoalId>, point: &mut [f32; 3], sim_world: &mut crate::World) {
        crate::units::goal_calls::goal_point_in(
            self.action_owner(),
            crate::units::rust_goal::GoalAction::Location,
            goal,
            None,
            point,
            true,
            sim_world,
        );
    }

    /// Point placement projects onto the supplied mesh first. Naval
    /// placement starts from the caller's position and applies only the class rule.
    fn ground_location(
        &mut self,
        class: Option<UnitClassHandle>,
        map: Option<u64>,
        at: &mut [f32; 3],
        sim_world: &crate::World,
    ) {
        #[cfg(not(test))]
        self.map_records(
            |world| {
                if let Some(map) = map {
                    *at = crate::terrain::ground::project_in(world, map, *at);
                }
                crate::units::uck_dispatch::game::ground_location(world, class, at);
            },
            sim_world,
        );
        #[cfg(test)]
        panic!("unexpected ground projection on {class:?} map {map:?}: {at:?}");
    }
    fn new_location_2d(&mut self, [x, y]: [f32; 2], sim_world: &mut crate::World) -> GoalId {
        self.new_location([x, y, 0.0], sim_world)
    }
    #[cfg(test)]
    fn next_part(&mut self, unit: Option<UnitHandle>) -> Option<UnitHandle> {
        panic!("unexpected next_part query for {unit:?}")
    }
    #[cfg(test)]
    fn previous_part(&mut self, unit: Option<UnitHandle>) -> Option<UnitHandle> {
        panic!("unexpected previous_part query for {unit:?}")
    }
    #[cfg(test)]
    fn unit_command(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> u32 {
        self.map_records(
            |world| crate::world::UnitView::from_world_handle(world, unit).map_or(0, |u| u.command_type()),
            sim_world,
        )
    }
    fn unit_player_id(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> u32 {
        self.map_records(|world| spawn_owner_in(world, unit), sim_world).unwrap_or_default()
    }
    fn stop_unit_effect(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        #[cfg(not(test))]
        crate::units::cu_misc::play_effect(
            &mut crate::units::cu_body::game::Game::for_owner(self.action_owner()),
            unit,
            100000,
            sim_world,
        );
        #[cfg(test)]
        panic!("unexpected effect stop on unit {unit:?}");
    }
    fn start_unit_action(&mut self, unit: Option<UnitHandle>, action: u32, sim_world: &mut crate::World) {
        #[cfg(not(test))]
        crate::units::cu_body::start_action(
            &mut crate::units::cu_body::game::Game::for_owner(self.action_owner()),
            unit,
            i64::from(action as i32),
            sim_world,
        );
        #[cfg(test)]
        panic!("unexpected action {action} for unit {unit:?}");
    }
    /// Initiating class is explicit at creation, even when the unit record differs.
    fn class_action_changed(
        &mut self,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) {
        #[cfg(not(test))]
        crate::units::uck_kinds::game::action_changed_in(
            self.action_owner(),
            class,
            UnitHandle::opt_u64(unit),
            sim_world,
        );
        #[cfg(test)]
        panic!("unexpected action change for class {class:?} unit {unit:?}");
    }
    fn unit_action_changed(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        #[cfg(not(test))]
        crate::units::uck_kinds::game::current_action(self.action_owner(), UnitHandle::opt_u64(unit), true, sim_world);
        #[cfg(test)]
        {
            let class = self.class_of_unit(unit);
            if class.is_some() {
                self.class_action_changed(class, unit, sim_world);
            }
        }
    }
    #[cfg(test)]
    fn unit_type_id(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> u32 {
        crate::units::rec::with_unit_class_in(self.action_owner(), unit, |_, c| c.fields.mUnitType, sim_world)
            .unwrap_or_default()
    }
    #[cfg(test)]
    fn paratrooper_bomber(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> bool {
        crate::units::rec::with_unit_class_in(
            self.action_owner(),
            unit,
            |_, c| c.fields.mIsParatrooperBomber,
            sim_world,
        )
        .unwrap_or_default()
    }
    fn goal_suits(&mut self, goal: Option<GoalId>, unit: Option<UnitHandle>, sim_world: &mut crate::World) -> bool {
        crate::units::goal_obj::invoke_in(
            self.action_owner(),
            goal,
            crate::units::rust_goal::GoalAction::Suits,
            crate::units::rust_goal::GoalArgs::Unit(unit),
            sim_world,
        ) != 0
    }
    fn clone_goal(&mut self, goal: Option<GoalId>, sim_world: &mut crate::World) -> Option<GoalId> {
        crate::units::goal_obj::clone_unit_order_in(self.action_owner(), goal, sim_world)
    }
    fn queue_goal(&mut self, unit: Option<UnitHandle>, goal: Option<GoalId>, sim_world: &mut crate::World) {
        #[cfg(test)]
        panic!("unexpected queue of goal {goal} for unit {unit:?}", goal = GoalId::tag(goal));
        #[cfg(not(test))]
        crate::units::goals::unit_queue_goal_in(
            self.action_owner(),
            unit,
            crate::units::goals::QueueEntry { index: 0, goal },
            sim_world,
        );
    }
    fn clear_goal_queue(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        #[cfg(not(test))]
        crate::units::cu_misc::clear_goal_queue(
            &mut crate::units::cu_body::game::Game::for_owner(self.action_owner()),
            unit,
            0,
            sim_world,
        );
        #[cfg(test)]
        panic!("unexpected goal clear for unit {unit:?}");
    }
    fn complex_handle(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> Option<UnitHandle> {
        self.map_records(|world| crate::units::rec::complex_of(world, unit), sim_world)
    }
    fn current_goal(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> Option<GoalId> {
        crate::units::rec::with_unit_in(self.action_owner(), unit, |u| u.complex.mGoalState, sim_world)
            .unwrap_or_default()
    }
    #[cfg(test)]
    fn goal_type(&mut self, goal: Option<GoalId>, sim_world: &crate::World) -> u8 {
        crate::units::goal_obj::goal_base(goal, sim_world).map_or(0, |base| base.kind)
    }

    #[cfg(test)]
    fn cinematic(&self) -> bool {
        crate::scenario::world_views::in_cinematic()
    }
    #[cfg(test)]
    fn living(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> bool {
        crate::units::rec::with_unit_in(self.action_owner(), unit, |u| u.unit.mHitPoints > 0, sim_world)
            .unwrap_or(false)
    }

    #[cfg(test)]
    fn sound_schedule(&self, unit: Option<UnitHandle>) -> Option<SoundSchedule> {
        panic!("unexpected sound refresh on {unit:?}")
    }

    #[cfg(test)]
    fn production_time(&self, unit: Option<UnitHandle>, sim_world: &crate::World) -> i32 {
        crate::units::rec::with_unit_in(self.action_owner(), unit, |u| u.complex.mProductionTime, sim_world)
            .unwrap_or_default()
    }

    #[cfg(test)]
    fn instant_build(&self, unit: Option<UnitHandle>, sim_world: &crate::World) -> bool {
        super::unit_queries::UnitQueries { unit, class: None }.inspect_target_for(
            self.action_owner(),
            |target| target.owner().is_some_and(|p| p.fields.mInstantBuild),
            sim_world,
        )
    }

    fn play_animation(&mut self, unit: Option<UnitHandle>, animation: u32, sim_world: &mut crate::World) {
        #[cfg(not(test))]
        crate::units::cu_body::set_animation(
            &mut crate::units::cu_body::game::Game::for_owner(self.action_owner()),
            unit,
            i64::from(animation as i32),
            -1,
            false,
            sim_world,
        );
        #[cfg(test)]
        panic!("unexpected animation {animation} for unit {unit:?}");
    }

    #[cfg(test)]
    fn model_sounds(&self, unit: Option<UnitHandle>, state: Option<usize>) -> [u64; 2] {
        panic!("unexpected model sounds on {unit:?}: {state:?}");
    }
    #[cfg(not(test))]
    fn finish_animation(
        &mut self,
        unit: UnitRef,
        input: &super::animate::EeUnitsAnimateIn,
        output: &super::animate::EeUnitsAnimateOut,
        sim_world: &mut crate::World,
    ) -> Option<(u64, crate::units::audio::UnitAudio)>;
    #[cfg(test)]
    fn finish_animation(
        &mut self,
        unit: UnitRef,
        input: &super::animate::EeUnitsAnimateIn,
        output: &super::animate::EeUnitsAnimateOut,
        sim_world: &mut crate::World,
    ) -> Option<(u64, crate::units::audio::UnitAudio)> {
        let sound = match output.sound {
            1 | 2 => self.model_sounds(UnitHandle::from_u64(unit.handle), Some(input.state as usize))
                [output.sound as usize - 1],
            _ => 0,
        };
        if !input.paused {
            self.edit_unit(
                unit,
                UnitEdit::AnimationFrame { next: output.next_frame as i32, fraction: output.fraction },
                sim_world,
            );
        }
        (sound != 0).then(|| (sound, self.unit_audio(UnitHandle::from_u64(unit.handle))))
    }
    #[cfg(test)]
    fn unit_audio(&self, unit: Option<UnitHandle>) -> crate::units::audio::UnitAudio {
        panic!("unexpected playback source for {unit:?}")
    }
    fn sample_id(&self, catalog: &crate::units::audio::Sounds, sound: u64) -> u32 {
        catalog.sample_id(sound as usize).unwrap_or(u32::MAX)
    }
    fn playing_sample(&mut self, audio: &crate::units::audio::UnitAudio) -> u32 {
        audio.sample().unwrap_or(u32::MAX)
    }
    #[cfg(test)]
    fn adjust_sound(&mut self, source: UnitSound, _sim_world: &crate::World) {
        panic!("unexpected sound adjustment on {:?}", source.unit)
    }
    #[cfg(test)]
    fn sound_in_view(&mut self, unit: Option<UnitHandle>) -> bool {
        panic!("unexpected visibility check on {unit:?}")
    }
    #[cfg(test)]
    fn drop_unit_path(&mut self, unit: Option<UnitHandle>) {
        panic!("unexpected path drop on unit {unit:?}");
    }

    fn emit_effect_at(&mut self, request: EffectRequest<'static>, sim_world: &mut crate::World) {
        crate::world::outputs::MediaRequest::effect(request).submit(self.action_owner(), sim_world);
    }
    fn set_unit_hit_points(&mut self, unit: Option<UnitHandle>, hit_points: i32, sim_world: &mut crate::World) {
        #[cfg(not(test))]
        crate::units::eu_body::game::set_hit_points_in(
            self.action_owner(),
            UnitHandle::opt_u64(unit),
            i64::from(hit_points),
            sim_world,
        );
        #[cfg(test)]
        panic!("unexpected hit point update on {unit:?}: {hit_points}");
    }

    #[cfg(not(test))]
    fn heal(&mut self, unit: Option<UnitHandle>, kind: super::uc_anim::Healing, sim_world: &mut crate::World);
    #[cfg(test)]
    fn finish_regeneration(
        &mut self,
        unit: Option<UnitHandle>,
        timer: i32,
        healed: bool,
        sim_world: &mut crate::World,
    ) {
        assert!(!healed, "unexpected panel check on {unit:?}");
        self.edit_unit(unit, UnitEdit::RegenerationTimer(timer), sim_world);
    }

    #[cfg(test)]
    fn regeneration_input(
        &mut self,
        unit: Option<UnitHandle>,
        garrison: bool,
        _sim_world: &crate::World,
    ) -> Option<(crate::combat::EeCombatRegenerateIn, FormulaTrace)> {
        panic!("unexpected regeneration of {unit:?}, garrison={garrison}")
    }

    /// Skip empty slots together, returning one capture before any hit-point update.
    #[cfg(test)]
    fn healing_input(
        &mut self,
        scan: &mut GarrisonScan,
        _sim_world: &crate::World,
    ) -> Option<(Option<UnitHandle>, crate::combat::EeCombatHealIn)> {
        self.session_owner().and_then(|owner| owner.inspect(|world| scan.next_in(world, scan.carrier)))
    }

    #[cfg(test)]
    fn animation_model(&mut self, _unit: Option<UnitHandle>, _input: &mut crate::units::animate::EeUnitsAnimateIn) {
        panic!("unexpected model lookup")
    }
    fn attach_effect(&mut self, unit: Option<UnitHandle>, effect: u64, keep: bool, sim_world: &mut crate::World) {
        #[cfg(not(test))]
        crate::units::host_fwd::emit_unit_effect(
            self.action_owner(),
            UnitHandle::opt_u64(unit),
            effect,
            keep,
            sim_world,
        );
        #[cfg(test)]
        panic!("unexpected attachment {effect} on {unit:?} (keep={keep})");
    }

    #[cfg(not(test))]
    fn class_profile(
        &mut self,
        class: Option<UnitClassHandle>,
        sim_world: &crate::World,
    ) -> crate::units::uc_create::ClassProfile;
    #[cfg(test)]
    fn class_profile(
        &mut self,
        class: Option<UnitClassHandle>,
        _sim_world: &crate::World,
    ) -> crate::units::uc_create::ClassProfile {
        crate::units::uc_create::ClassProfile::read(class).unwrap_or_default()
    }

    fn terrain_tilt(
        &mut self,
        map: u64,
        location: &ee_base::math::types::GeTransformation,
        axis: crate::terrain::ground::SlopeAxis,
        sim_world: &crate::World,
    ) -> f32 {
        let (result, recording) = self.map_records(
            |world| {
                crate::terrain::ground::sample_tilt(world, crate::units::rec::MapSource::Installed(map), location, axis)
            },
            sim_world,
        );
        crate::terrain::ground::record_tilt(recording, result, location, axis)
    }

    fn edit_unit(&mut self, unit: impl Into<UnitRef>, edit: UnitEdit, sim_world: &mut crate::World);

    #[cfg(test)]
    fn snapshot_units(&mut self, _tile: u64) -> Vec<u64> {
        Vec::new()
    }

    /// Record a formula while inputs and outputs are borrowed from the caller.
    fn capture_formula(&mut self, trace: FormulaTrace, record: crate::combat::captured::UnitCapture<'_>) {
        record.commit(trace);
    }
}

/// Visibility and sound queries run against the same session as the unit action.
pub trait UnitActionHost: UcHost {
    #[cfg(test)]
    fn ripple_source(
        &mut self,
        unit: Option<UnitHandle>,
        _sim_world: &crate::World,
    ) -> Option<super::uc_anim::RippleSource> {
        panic!("unexpected ripple points for {unit:?}")
    }
    #[cfg(test)]
    fn ripple_sample(
        &mut self,
        _class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        _model: &ee_base::math::types::GeTransformation,
        _tag: crate::geom::graphic::Tag,
    ) -> Option<(ee_base::math::types::Ge3DPoint, f32, u64)> {
        panic!("unexpected ripple sample for {unit:?}")
    }
    #[cfg(test)]
    fn start_heal_effect(&mut self, unit: Option<UnitHandle>, goal: Option<GoalId>) {
        panic!("unexpected heal effect for {unit:?} on goal {goal}", goal = GoalId::tag(goal))
    }
    #[cfg(test)]
    fn transfer_passengers(&mut self, from: Option<UnitHandle>, to: Option<UnitHandle>) {
        panic!("unexpected transfer_passengers {from:?} {to:?}")
    }

    #[cfg(test)]
    fn set_land_planet(&mut self, unit: Option<UnitHandle>) {
        panic!("unexpected planet assignment for unit {unit:?}");
    }

    #[cfg(test)]
    fn attack_unit_target(&mut self, goal: Option<GoalId>) -> Option<UnitHandle> {
        panic!("unexpected attack target query for {goal}", goal = GoalId::tag(goal))
    }
    #[cfg(not(test))]
    fn update_horse_breath(
        &mut self,
        source: (Option<UnitClassHandle>, Option<UnitHandle>),
        state: u32,
        sim_world: &mut crate::World,
    );
    #[cfg(test)]
    fn update_horse_breath(
        &mut self,
        (class, unit): (Option<UnitClassHandle>, Option<UnitHandle>),
        state: u32,
        sim_world: &mut crate::World,
    ) {
        if self.class_profile(class, sim_world).horse {
            panic!("unexpected horse breath {unit:?} {state}")
        }
    }
    fn seen_by_current(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> bool {
        #[cfg(not(test))]
        {
            crate::combat::cg_query::seen_by_current(self.action_owner(), unit, sim_world)
        }
        #[cfg(test)]
        panic!("unexpected visibility query on unit {unit:?}");
    }
    fn sound_parameters(&mut self, UnitSound { class, unit, sound }: UnitSound, sim_world: &crate::World) -> [f32; 3] {
        #[cfg(not(test))]
        {
            use super::cu_records::RecordQuery;
            super::uck_dispatch::SoundClass(crate::units::unit_queries::DispatchClass::Given(class), sound).live_in(
                self.action_owner(),
                unit,
                sim_world,
            )
        }
        #[cfg(test)]
        panic!("unexpected sound parameters for {class:?} {unit:?} {sound}");
    }
    #[cfg(test)]
    fn can_reach_patient(&self, unit: Option<UnitHandle>, goal: Option<GoalId>) -> bool {
        panic!("unexpected range query on {unit:?} for goal {goal}", goal = GoalId::tag(goal));
    }
}

#[cfg(not(test))]
impl UnitActionHost for game::SessionGame<'_> {
    fn update_horse_breath(
        &mut self,
        (class, unit): (Option<UnitClassHandle>, Option<UnitHandle>),
        state: u32,
        sim_world: &mut crate::World,
    ) {
        use super::eu_more::UnitRecords;
        use super::uc_anim::BreathWeather;
        let Some((effects, cold)) = self.records.records(
            |world| {
                if !world.unit_classes().by_handle(class)?.fields.mIsHorse {
                    return None;
                }
                let model = super::host_fwd::UnitModel::linked(world, world.units().get_by_handle(unit));
                model
                    .graphics
                    .part(
                        model.handle,
                        state as u8 as usize,
                        crate::geom::graphic::Tags::Kind(super::uc_anim::TAGS_HORSE_BREATH),
                    )
                    .tag_count?;
                let time = crate::world::WorldView::from_world(world).map_or(0.0, |w| w.fields().get().mTimeOfDay);
                let weather = super::step::UnitStep::for_tick(world, unit).breath_weather(time);
                let cold = match weather {
                    BreathWeather::Cold => true,
                    BreathWeather::CheckStorm(tile) => world.storms.in_snow(tile),
                    BreathWeather::MissingUnit => false,
                };
                Some((world.shared.graphic_effects.clone(), cold))
            },
            sim_world,
        ) else {
            return;
        };
        if cold && self.seen_by_current(unit, sim_world) {
            let graphic_effect =
                effects.get(crate::game_ids::EEGraphicEffectID::kGraphicEffectHorseBreathUnits as u32) as u64;
            self.emit_effect_at(
                EffectRequest {
                    graphic_effect,
                    place: EffectPlace::BetweenUnits { from: UnitHandle::opt_u64(unit), to: UnitHandle::opt_u64(unit) },
                },
                sim_world,
            );
        }
    }
}

/// `Heal(unit)`: the healer's path dropped; in range of its heal goal's target, the heal animation and the class's
/// heal effect (between the two or on the target, by the effect's kind), kept as the unit's heal effect.
pub fn heal<H: UnitActionHost + ?Sized>(
    h: &mut H,
    _class: Option<UnitClassHandle>,
    unit: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    #[cfg(not(test))]
    super::cu_body::ActionAnimation::Heal.play(h.action_owner(), unit, sim_world);
    #[cfg(test)]
    {
        let goal = h.current_goal(unit, sim_world);
        let healing =
            goal.is_some() && h.goal_type(goal, sim_world) == crate::unit_ids::EEUnitGoalKind::kGoalHealUnit as u8;
        h.drop_unit_path(unit);
        if !healing || !h.can_reach_patient(unit, goal) {
            return;
        }
        h.play_animation(unit, 3, sim_world);
        h.start_heal_effect(unit, goal);
    }
}

fn replacement_heal_effect(created: EffectCreated, old: EffectHandle) -> Option<EffectHandle> {
    (created.result == 0 && created.handle != old).then_some(created.handle)
}

fn heal_request(
    unit: Option<UnitHandle>,
    (graphic_effect, kind): (u64, u32),
    target: impl FnOnce() -> Option<UnitHandle>,
) -> Option<EffectRequest<'static>> {
    let place = if HEAL_BETWEEN_KINDS.contains(&kind) {
        EffectPlace::BetweenUnits { from: UnitHandle::opt_u64(unit), to: UnitHandle::opt_u64(target()) }
    } else if HEAL_ON_TARGET_KINDS.contains(&kind) {
        EffectPlace::Unit { unit: UnitHandle::opt_u64(target()), keeps_unit: false, tag_point: 0, goal_index: 0 }
    } else {
        return None;
    };
    Some(EffectRequest { graphic_effect, place })
}

impl super::step::UnitStep<'_> {
    /// Effect reservation only queues output. Compare and install the result
    /// against the same healer generation after the animation callback.
    pub(super) fn install_heal_effect(self, goal: GoalId) {
        let Some(key) = self.key else { return };
        let Some(class) =
            self.world.units().get(key).and_then(|healer| healer.unit.mUnitClass).and_then(|id| self.world.class(id))
        else {
            return;
        };
        let graphic = class.links.mHealEffect.raw() as u64;
        if graphic == 0 {
            return;
        }
        let fields = self.world.shared.graphic_effects.active_fields(graphic).unwrap_or_default();
        let request =
            heal_request(self.handle, (graphic, fields.mKind as u32), || match self.world.goals().kind_state(goal) {
                Some(crate::world::GoalKind::Heal(h)) => h.target,
                _ => None,
            });
        let created = request.map_or_else(EffectCreated::default, |req| self.world.create_effect(req));
        let Some(healer) = self.world.units_mut().get_mut(key) else { return };
        let handle = &mut healer.complex.mHealEffect.mValue;
        if let Some(replacement) = replacement_heal_effect(created, EffectHandle(*handle)) {
            *handle = replacement.0;
        }
    }

    pub(super) fn begin_heal(&mut self) -> Option<GoalId> {
        let goal =
            super::unit_queries::UnitQueries { unit: self.handle, class: None }.resolve(self.world).current_goal();
        let healing = goal.is_kind(crate::unit_ids::EEUnitGoalKind::kGoalHealUnit);
        let handle = goal.id.filter(|_| healing);
        self.drop_path();
        let handle = handle?;
        let patient = super::goal_obj::GoalRecord::in_world(self.world, handle).heal().target;
        crate::combat::reads::heal_in_range(self.world, self.handle, patient).then_some(handle)
    }

    /// Heal delay and health precede the loadout. A selected unit may
    /// need its panel refreshed before the next class lookup.
    pub(super) fn initialize_health(
        &mut self,
        class: Option<UnitClassHandle>,
    ) -> Option<crate::world::ui_posts::IconRefresh> {
        UnitEdit::HealDelayFrom(class).apply_in(self.world, self.handle);
        let maximum = crate::world::UnitView::from_world_handle(self.world, self.handle)?.stats()?.max_hit_points();
        super::eu_body::set_points_in(self.world, UnitHandle::opt_u64(self.handle), maximum)
    }

    pub(super) fn initialize_loadout(&mut self, class: Option<UnitClassHandle>) {
        for edit in [UnitEdit::RememberMaxHitPoints, UnitEdit::Velocity(0.), UnitEdit::LoadoutFrom(class)] {
            edit.apply_in(self.world, self.handle);
        }
    }
}

/// Staged players can have a gameplay ID different from their table slot.
pub(super) fn spawn_owner_in(world: &crate::World, unit: Option<UnitHandle>) -> Option<u32> {
    Some(crate::world::UnitView::from_world_handle(world, unit)?.player_in(world)?.id())
}

/// Allocating and publishing units must target the same session throughout placement.
pub trait TileSpawn: UcHost {
    fn spawn_on_tile(
        &mut self,
        class: Option<UnitClassHandle>,
        creator: Option<UnitHandle>,
        tile: [i32; 2],
        player: i32,
        sim_world: &mut crate::World,
    ) -> Option<UnitHandle>;
}
/// Resolve terrain against the same class and player as the placement.
pub enum PlacementSite<'a> {
    Matrix,
    TileCenter(&'a mut [f32; 3]),
    Building([i32; 2], &'a mut [f32; 3]),
    Mine([i32; 2], &'a mut f32),
}

pub trait PlacementHost: TileSpawn + UnitActionHost {
    fn spawn_at(
        &mut self,
        class: Option<UnitClassHandle>,
        creator: Option<UnitHandle>,
        m: [[f32; 4]; 4],
        player: i32,
        sim_world: &mut crate::World,
    ) -> Option<UnitHandle>;
    #[cfg(test)]
    fn place_death_class(&mut self, class: Option<UnitClassHandle>, unit: Option<UnitHandle>);
    #[cfg(not(test))]
    fn placement_owner(&self) -> &dyn crate::world::game_hooks::GameWorld;
    fn created(
        &mut self,
        class: Option<UnitClassHandle>,
        event: crate::units::uc_create::CreationEvent,
        sim_world: &mut crate::World,
    );
    fn allocate_unit(
        &mut self,
        class: Option<UnitClassHandle>,
        player: Option<PlayerHandle>,
        placement: crate::units::uc_create::Placement,
        sim_world: &mut crate::World,
    ) -> Option<UnitHandle>;
    fn placement_world(
        &mut self,
        class: Option<UnitClassHandle>,
        slot: usize,
        site: PlacementSite<'_>,
        sim_world: &mut crate::World,
    ) -> PlacementWorld;
    fn level_ground(
        &mut self,
        class: Option<UnitClassHandle>,
        map: u64,
        xy: [i32; 2],
        height: &mut f32,
        sim_world: &mut crate::World,
    );
    /// Return the dispatch class from before movement can trigger callbacks.
    fn move_unit_to(
        &mut self,
        unit: Option<UnitHandle>,
        xy: [i32; 2],
        sim_world: &mut crate::World,
    ) -> Option<UnitClassHandle>;
    /// Apply the transformation and let the movement code repair an off-map position.
    fn update_unit_tile(&mut self, unit: Option<UnitHandle>, matrix: &[[f32; 4]; 4], sim_world: &mut crate::World);
}
/// Class updates borrow the same session for physics, effects and camouflage.
pub trait TickHost: UnitActionHost {
    #[cfg(not(test))]
    fn fire_shot(&mut self, class: Option<UnitClassHandle>, unit: Option<UnitHandle>, sim_world: &mut crate::World);
    #[cfg(test)]
    fn fire_shot(&mut self, class: Option<UnitClassHandle>, unit: Option<UnitHandle>, _sim_world: &mut crate::World) {
        panic!("unexpected shot for class {class:?} unit {unit:?}")
    }
    fn step_physics(&mut self, class: Option<UnitClassHandle>, unit: Option<UnitHandle>, sim_world: &mut crate::World);
    fn advance_camouflage(
        &mut self,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    );
    fn advance_effects(
        &mut self,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    );
}

/// The timer and its linked parts share a tick. No animation or queue
/// callback can interleave with propagation of this single time value.
fn copy_rot_time(world: &mut crate::World, unit: Option<UnitHandle>, time: i32) {
    let mut next = world.units().get_by_handle(unit).and_then(|u| u.complex.mNextPart);
    while let Some(id) = next {
        let Some(part) = world.units_mut().get_mut(id) else { break };
        part.complex.mRottingAwayTime = time;
        next = part.complex.mNextPart;
    }
}

/// Only building updates finish queued production.
pub trait BuildingHost: TickHost {
    #[cfg(not(test))]
    fn finish_building_tick(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World);
    #[cfg(test)]
    fn finish_building_tick(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        if self.unit_command(unit, sim_world) == ACTION_UNIT_ROTTING {
            let time = self.advance_rot(unit);
            let mut linked = self.next_part(unit);
            while linked.is_some() {
                self.edit_unit(linked, UnitEdit::RottingTime(time), sim_world);
                linked = self.next_part(linked);
            }
        }
        self.continue_production(unit);
    }

    #[cfg(test)]
    fn complete_research(&mut self, unit: Option<UnitHandle>) -> Option<Option<UnitClassHandle>>;
    #[cfg(not(test))]
    fn production_tick(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) -> ProductionTick;
    #[cfg(test)]
    fn production_tick(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) -> ProductionTick {
        if self.building_disabled(unit, sim_world) && self.living(unit, sim_world) {
            return ProductionTick::Disabled;
        }
        let time = self.production_time(unit, sim_world);
        if time > 0 && self.living(unit, sim_world) && !self.cinematic() {
            if let Some(left) = remaining_production(time, self.tick_ms(), self.instant_build(unit, sim_world)) {
                self.edit_unit(unit, UnitEdit::ProductionTime(left), sim_world);
            } else {
                return ProductionTick::Expired(self.complete_research(unit));
            }
        }
        ProductionTick::Running
    }
    fn finish_production(
        &mut self,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        made: Option<UnitClassHandle>,
        sim_world: &mut crate::World,
    ) -> bool;
}

/// `UpdateBuilding(unit)` (EEUCBuilding::Update): production counted down (a finished unit produced, a finished
/// technology researched), the orbitals, camouflage, effects, the rotting parts, the production queue and the
/// garrison's healing.
pub fn update_building<H: BuildingHost + ?Sized>(
    h: &mut H,
    class: Option<UnitClassHandle>,
    unit: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    match h.production_tick(unit, sim_world) {
        ProductionTick::Disabled => return,
        ProductionTick::Running => {}
        ProductionTick::Expired(Some(made)) => {
            let retry = !h.is_land_building(made, sim_world) && !h.finish_production(class, unit, made, sim_world);
            h.edit_unit(unit, UnitEdit::ProductionTime(if retry { 5000 } else { 0 }), sim_world);
        }
        ProductionTick::Expired(None) => {
            #[cfg(not(test))]
            super::tech_cases::ResearchChange::FinishProduction { technology: None }.run(
                h.action_owner(),
                UnitHandle::opt_u64(unit),
                sim_world,
            );
            #[cfg(test)]
            {
                h.stop_unit_effect(unit, sim_world);
                h.edit_unit(unit, UnitEdit::ProductionTime(0), sim_world);
            }
        }
    }
    h.advance_orbitals(unit, sim_world);
    h.advance_camouflage(class, unit, sim_world);
    h.advance_effects(class, unit, sim_world);
    h.finish_building_tick(unit, sim_world);
    crate::units::uc_anim::heal_garrison(h, class, unit, sim_world);
}

/// `UpdateAnimal(unit)`: physics, effects, timers and animation; fires on attack frames and lets its carcass rot.
pub fn update_animal<H: TickHost + ?Sized>(
    h: &mut H,
    class: Option<UnitClassHandle>,
    unit: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    let (frame, physics) = UnitTick::remember(h, class, unit, sim_world);
    if physics {
        h.step_physics(class, unit, sim_world);
    }
    h.advance_effects(class, unit, sim_world);
    h.advance_combat_timers(unit, sim_world);
    let result = crate::units::uc_anim::animate(h, class, unit, sim_world);
    if matches!(
        h.finish_tick(unit.into(), Some(class), Some(CommandTick::BodyOrResources), sim_world),
        ACTION_ATTACK_ENEMY_UNIT | ACTION_ATTACK_LOCATION | ACTION_WAIT_FOR_RELOAD
    ) {
        crate::units::uc_anim::fire_on_attack_frame(h, class, unit, result, frame, sim_world);
    }
}

/// `RefreshSound(unit)`: the volume, pan and pitch of the unit's animation sound every third tick (off-screen every
/// 21st), when the sound playing is its animation's.
pub fn refresh_sound<H: UnitActionHost + ?Sized>(
    h: &mut H,
    class: Option<UnitClassHandle>,
    unit: impl Into<UnitRef>,
    sim_world: &mut crate::World,
) {
    h.finish_tick(unit.into(), Some(class), None, sim_world);
}

/// `CreateDeathUnit(unit)`: the class's death unit spawned on the unit's (or its container's) tile, launched at
/// that point (a ground attack from there, owned by the dying unit), with the muzzle flash.
#[allow(clippy::neg_cmp_op_on_partial_ord)] // the original's `!(z > 0)`: a NaN height is raised too
pub fn create_death_unit<H: TileSpawn + ?Sized>(
    h: &mut H,
    plan: DeathSpawn,
    unit: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    let DeathSpawn { class: spawn, owner, position: mut point, tile } = plan;
    if !(point[2] > 0.0) {
        point[2] = 0.3;
    }
    let shot = owner.and_then(|id| h.spawn_on_tile(Some(spawn), None, tile, id as i32, sim_world));
    #[cfg(not(test))]
    let created = super::uc_create::Projectile::Death.arm(h.action_owner(), unit, shot, point, sim_world);
    #[cfg(test)]
    let created = {
        let created = if owner.is_some() { h.complex_handle(shot, sim_world) } else { None };
        let goal = h.ground_attack(point);
        h.edit_unit(created, UnitEdit::Velocity(0.), sim_world);
        h.edit_unit(created, UnitEdit::OwnLauncher, sim_world);
        h.set_projectile_owner(created, unit);
        h.edit_unit(created, UnitEdit::ProjectileStart(point), sim_world);
        h.assign_unit_goal(created, goal, sim_world);
        created
    };
    h.start_unit_action(created, ACTION_ADVANCE, sim_world);
    h.unit_action_changed(created, sim_world);
    if let Some(flash) = h.muzzle_flash(created, sim_world) {
        let [x, y, z] = point;
        let at = ee_base::math::types::Ge3DPoint { x, y, z };
        h.emit_effect_at(EffectRequest { graphic_effect: flash, place: EffectPlace::Placed { at } }, sim_world);
    }
}

#[cfg(not(test))]
pub(crate) mod game {
    use super::*;

    use crate::units::eu_more::UnitRecords;
    pub(crate) struct SessionGame<'a> {
        pub(crate) records: crate::units::eu_more::OwnedGame<'a>,
    }

    pub(crate) use SessionGame as Game;

    impl<'a> SessionGame<'a> {
        /// Only goals with dynamic locations need a callback. Re-resolve
        /// the model and current angles on return, keeping the goal's point.
        pub(crate) fn update_turrets(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
            crate::units::cls_status_host::turn_turrets(self.records.owner, UnitHandle::opt_u64(unit), sim_world);
        }

        pub(crate) fn for_owner(owner: &'a dyn crate::world::game_hooks::GameWorld) -> Self {
            Self { records: crate::units::eu_more::Game::for_owner(owner) }
        }
    }

    impl TileSpawn for SessionGame<'_> {
        fn spawn_on_tile(
            &mut self,
            class: Option<UnitClassHandle>,
            creator: Option<UnitHandle>,
            tile: [i32; 2],
            player: i32,
            sim_world: &mut crate::World,
        ) -> Option<UnitHandle> {
            UnitHandle::from_u64(crate::units::uck_dispatch::game::create_unit(
                self.records.owner,
                class,
                UnitHandle::opt_u64(creator),
                tile,
                player,
                false,
                sim_world,
            ) as u64)
        }
    }
    impl PlacementHost for SessionGame<'_> {
        fn spawn_at(
            &mut self,
            class: Option<UnitClassHandle>,
            creator: Option<UnitHandle>,
            m: [[f32; 4]; 4],
            player: i32,
            sim_world: &mut crate::World,
        ) -> Option<UnitHandle> {
            UnitHandle::from_u64(crate::units::uck_dispatch::game::create_unit_at(
                self.records.owner,
                class,
                UnitHandle::opt_u64(creator),
                Some(m),
                i64::from(player),
                0,
                sim_world,
            ) as u64)
        }
        fn placement_owner(&self) -> &dyn crate::world::game_hooks::GameWorld {
            self.records.owner
        }
        fn created(
            &mut self,
            class: Option<UnitClassHandle>,
            event: crate::units::uc_create::CreationEvent,
            sim_world: &mut crate::World,
        ) {
            event.apply(self, class, sim_world);
        }
        fn allocate_unit(
            &mut self,
            class: Option<UnitClassHandle>,
            player: Option<PlayerHandle>,
            placement: crate::units::uc_create::Placement,
            sim_world: &mut crate::World,
        ) -> Option<UnitHandle> {
            use crate::units::uc_create::Placement;
            match placement {
                Placement::Tile { tile, initialize } => {
                    let (unit, refresh) = self.records.records(
                        |world| {
                            let unit =
                                crate::units::eu_more::create_simple(world, class, tile, PlayerHandle::opt_u64(player));
                            let refresh = if initialize {
                                crate::units::uck_dispatch::game::initialize_simple(world, class, unit)
                            } else {
                                None
                            };
                            (unit, refresh)
                        },
                        sim_world,
                    );
                    if let Some((panel, resource)) = refresh {
                        panel.deliver(sim_world);
                        if resource {
                            self.edit_unit(unit, UnitEdit::ResourceFrom(class), sim_world);
                        }
                    }
                    UnitHandle::from_u64(unit)
                }
                Placement::Complex { matrix, queues } => {
                    UnitHandle::from_u64(crate::units::u12a_small::game::cu_create_init(
                        self.placement_owner(),
                        class,
                        &matrix,
                        PlayerHandle::opt_u64(player),
                        queues,
                        sim_world,
                    ))
                }
            }
        }
        fn placement_world(
            &mut self,
            class: Option<UnitClassHandle>,
            slot: usize,
            site: PlacementSite<'_>,
            sim_world: &mut crate::World,
        ) -> PlacementWorld {
            use crate::units::player::PlayerQuery;
            self.records.records(
                |world| {
                    let player = crate::units::rec::order_player(world, slot).map(|p| p.key());
                    let placement = PlacementForClass(class).read(world, player);
                    if !placement.land_building && placement.profile.handle.is_some() && !world.shared.camera.free() {
                        if let Some(player) = player {
                            let unit_type = placement.profile.unit_type as i32;
                            crate::units::player_rest::media_check(world, player, unit_type, true);
                        }
                    }
                    match site {
                        PlacementSite::TileCenter(center) if placement.profile.needs_transform() => {
                            *center = crate::terrain::ground::project_in(world, placement.map, *center);
                        }
                        PlacementSite::Building(tile, point) => {
                            *point =
                                crate::units::ucb_release::building_site(placement.profile.unit_type, tile, |center| {
                                    placement_tile(world, tile)?;
                                    Some(crate::terrain::ground::project_in(world, placement.map, center))
                                });
                        }
                        PlacementSite::Mine(tile, height) => {
                            *height = placement_tile(world, tile).map_or(0., |(_, tile)| tile.height());
                        }
                        PlacementSite::Matrix | PlacementSite::TileCenter(_) => {}
                    }
                    placement
                },
                sim_world,
            )
        }
        fn level_ground(
            &mut self,
            class: Option<UnitClassHandle>,
            map: u64,
            xy: [i32; 2],
            height: &mut f32,
            sim_world: &mut crate::World,
        ) {
            self.records.records(
                |world| {
                    crate::units::cls_level::level_ground(
                        world,
                        class,
                        map,
                        xy[0] as u32 as u64,
                        xy[1] as u32 as u64,
                        height,
                    );
                },
                sim_world,
            );
        }
        fn move_unit_to(
            &mut self,
            unit: Option<UnitHandle>,
            xy: [i32; 2],
            sim_world: &mut crate::World,
        ) -> Option<UnitClassHandle> {
            let to = (i64::from(xy[0]), i64::from(xy[1]));
            let (class, origin) = self.records.records(
                |world| {
                    let class = crate::units::rec::unit_class_handle_in(world, unit);
                    (class, crate::units::eu_body::begin_move(world, unit, to, true))
                },
                sim_world,
            );
            if let Some(origin) = origin {
                crate::units::eu_body::game::finish_move(
                    self.placement_owner(),
                    UnitHandle::opt_u64(unit),
                    origin,
                    to,
                    sim_world,
                );
            }
            class
        }
        fn update_unit_tile(&mut self, unit: Option<UnitHandle>, matrix: &[[f32; 4]; 4], sim_world: &mut crate::World) {
            crate::units::uu_body::game::update_tile(self.placement_owner(), unit, matrix, sim_world);
        }
    }
    impl TickHost for SessionGame<'_> {
        fn fire_shot(
            &mut self,
            class: Option<UnitClassHandle>,
            unit: Option<UnitHandle>,
            sim_world: &mut crate::World,
        ) {
            crate::units::ucn_noted::fire_shot(
                self.records.owner,
                crate::units::unit_queries::UnitQueries { class, unit },
                sim_world,
            );
        }
        fn step_physics(
            &mut self,
            class: Option<UnitClassHandle>,
            unit: Option<UnitHandle>,
            sim_world: &mut crate::World,
        ) {
            crate::units::pm::step_of_class_in(self.records.owner, class, unit, sim_world);
        }
        fn advance_camouflage(
            &mut self,
            class: Option<UnitClassHandle>,
            unit: Option<UnitHandle>,
            sim_world: &mut crate::World,
        ) {
            crate::units::cls_status_host::ee_units_st_camouflage_in(
                self.records.owner,
                class,
                UnitHandle::opt_u64(unit),
                sim_world,
            );
        }
        fn advance_effects(
            &mut self,
            class: Option<UnitClassHandle>,
            unit: Option<UnitHandle>,
            sim_world: &mut crate::World,
        ) {
            crate::units::uck_kinds::game::update_effects(self.records.owner, class, unit, sim_world);
        }
    }

    impl BuildingHost for SessionGame<'_> {
        fn finish_building_tick(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
            let resume = self.records.records(
                |world| {
                    if crate::world::UnitView::from_world_handle(world, unit)
                        .is_some_and(|v| v.command_type() == ACTION_UNIT_ROTTING)
                    {
                        let time = crate::units::ucp_people::game::rotting_time(world, unit);
                        copy_rot_time(world, unit, time);
                    }
                    world
                        .units()
                        .get_by_handle(unit)
                        .is_some_and(|u| u.complex.mProductionTime == 0 && !u.complex.mBuildQueue.is_empty())
                },
                sim_world,
            );
            if resume {
                crate::units::cu_body::start_production(
                    &mut crate::units::cu_body::game::Game::for_owner(self.records.owner),
                    unit,
                    sim_world,
                );
            }
        }

        fn production_tick(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) -> ProductionTick {
            match self.records.records(|world| ProductionTick::begin(world, unit), sim_world) {
                ProductionTick::Disabled => ProductionTick::Disabled,
                ProductionTick::Running => ProductionTick::Running,
                ProductionTick::Expired(plan) => {
                    ProductionTick::Expired(plan.finish(self.records.owner, sim_world).product)
                }
            }
        }
        fn finish_production(
            &mut self,
            class: Option<UnitClassHandle>,
            unit: Option<UnitHandle>,
            made: Option<UnitClassHandle>,
            sim_world: &mut crate::World,
        ) -> bool {
            crate::units::uc_produce::produce_unit(self, class, unit, made, true, sim_world)
        }
    }

    impl UcHost for SessionGame<'_> {
        fn map_records<T>(&mut self, read: impl FnOnce(&crate::World) -> T, sim_world: &crate::World) -> T {
            read(sim_world)
        }
        fn class_by_type(
            &mut self,
            unit_type: u32,
            sim_world: &crate::World,
        ) -> (Option<UnitClassHandle>, crate::units::uc_create::ClassProfile) {
            let profile = self
                .map_records(
                    |w| {
                        crate::units::uc_create::ClassProfile::in_world(
                            w,
                            crate::units::rec::ClassRef::at(unit_type as usize)?,
                        )
                    },
                    sim_world,
                )
                .unwrap_or_default();
            (profile.handle, profile)
        }
        fn class_profile(
            &mut self,
            class: Option<UnitClassHandle>,
            sim_world: &crate::World,
        ) -> crate::units::uc_create::ClassProfile {
            self.map_records(|w| crate::units::uc_create::ClassProfile::in_world(w, class), sim_world)
                .unwrap_or_default()
        }

        fn advance_orbitals(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
            crate::units::uc_rest::update_orbitals(self, unit, sim_world)
        }
        fn finish_tick(
            &mut self,
            unit: UnitRef,
            mut sound_class: Option<Option<UnitClassHandle>>,
            command: Option<CommandTick>,
            sim_world: &mut crate::World,
        ) -> u32 {
            use crate::units::ucp_people::game::{resources_rotting, rotting_time};
            loop {
                let result = self.records.records(
                    |world| {
                        // Release before reading the command. The audio observer
                        // may replace the goal or remove the unit.
                        if sound_class.take().is_some_and(|class| refresh_voice(world, unit, class))
                            && command.is_some()
                        {
                            return None;
                        }
                        let Some(policy) = command else { return Some(0) };
                        if let CommandTick::Priest { class } = policy {
                            crate::units::step::UnitStep::for_tick(world, unit).regenerate_power(class);
                        }
                        let command = unit
                            .id_in(world.units())
                            .and_then(|id| crate::world::UnitView::from_world_id(world, id))
                            .map_or(0, |u| u.command_type());
                        match command {
                            ACTION_UNIT_ROTTING => {
                                rotting_time(world, unit);
                            }
                            ACTION_RESOURCES_ROTTING if matches!(policy, CommandTick::BodyOrResources) => {
                                resources_rotting(world, unit)
                            }
                            _ => {}
                        }
                        Some(command)
                    },
                    sim_world,
                );
                if let Some(command) = result {
                    return command;
                }
            }
        }
        fn advance_combat_timers(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
            self.records.records(|world| crate::units::ucp_people::game::combat_timers(world, unit), sim_world)
        }
        fn heal(
            &mut self,
            unit: Option<UnitHandle>,
            kind: crate::units::uc_anim::Healing,
            sim_world: &mut crate::World,
        ) {
            use crate::units::uc_anim::{HealingPass, HealingPause};
            let mut pass = HealingPass::new(kind);
            while let Some(pause) = self.records.records(|world| pass.advance(world, unit), sim_world) {
                match pause {
                    HealingPause::Work(call) => {
                        call.invoke_in(self.records.owner, crate::units::rust_goal::GoalArgs::Unit(unit), sim_world);
                    }
                    HealingPause::Record(formula) => pass.calculate(unit, formula),
                    HealingPause::Refresh(panel) => panel.deliver(sim_world),
                }
            }
        }
        fn finish_animation(
            &mut self,
            unit: UnitRef,
            input: &crate::units::animate::EeUnitsAnimateIn,
            output: &crate::units::animate::EeUnitsAnimateOut,
            sim_world: &mut crate::World,
        ) -> Option<(u64, crate::units::audio::UnitAudio)> {
            if input.paused && !matches!(output.sound, 1 | 2) {
                return None;
            }
            self.records.records(
                |world| {
                    let sound = if matches!(output.sound, 1 | 2) {
                        let model = crate::units::host_fwd::UnitModel::linked(world, unit.get_in(world.units()));
                        model
                            .graphics
                            .part(model.handle, input.state as usize, crate::geom::graphic::Tags::Count)
                            .sounds[output.sound as usize - 1]
                    } else {
                        0
                    };
                    if !input.paused {
                        UnitEdit::AnimationFrame { next: output.next_frame as i32, fraction: output.fraction }
                            .apply_in(world, unit);
                    }
                    (sound != 0).then(|| (sound, crate::units::audio::UnitAudio::read(world, unit)))
                },
                sim_world,
            )
        }
        fn queued_goal_at(
            &mut self,
            unit: Option<UnitHandle>,
            (queue, index): (usize, usize),
            sim_world: &mut crate::World,
        ) -> Option<Option<GoalId>> {
            self.records.records(
                |world| crate::units::goals::with_queue_in(world, unit, queue, |q| q.goal(index)).flatten(),
                sim_world,
            )
        }
        fn action_owner(&self) -> &dyn crate::world::game_hooks::GameWorld {
            self.records.owner
        }

        fn world_position(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> [f32; 3] {
            crate::units::unit_geom::position_of_in(sim_world, unit)
        }
        fn trail_reset(
            &mut self,
            class: Option<UnitClassHandle>,
            unit: Option<UnitHandle>,
            sim_world: &mut crate::World,
        ) -> Option<UnitEdit> {
            self.records
                .records(|world| emit_trail_if_due(world, class, unit), sim_world)
                .then_some(UnitEdit::ResetTrailFrom(class))
        }

        fn edit_unit(&mut self, unit: impl Into<UnitRef>, edit: UnitEdit, sim_world: &mut crate::World) {
            self.records.records(|world| edit.apply_in(world, unit), sim_world);
        }

        fn start_tick(
            &mut self,
            class: Option<UnitClassHandle>,
            unit: Option<UnitHandle>,
            start: TickStart,
            sim_world: &mut crate::World,
        ) -> Option<(u32, bool)> {
            self.records.records(
                |world| crate::units::step::UnitStep::for_tick(world, unit).start_tick(class, start),
                sim_world,
            )
        }
    }
}

#[cfg(test)]
#[path = "uc_body_tests.rs"]
mod tests;

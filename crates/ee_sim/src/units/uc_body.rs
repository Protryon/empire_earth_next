//! Unit-class behavior. Unit and class handles identify live records. Host reads return
//! owned values so the world borrow ends before actions, sounds or effects run.

use crate::combat::captured::FormulaTrace;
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
#[derive(Clone, Copy)]
pub struct UnitTick {
    pub(super) frame: u32,
    pub(super) on_map: bool,
    alive: bool,
    disabled: bool,
    standing_foundation: bool,
}

impl super::step::UnitStep<'_> {
    fn remember_frame(self, class: u64) -> Option<(u32, bool)> {
        let tick = UnitTick::read_and_remember(self.world.units_mut().get_mut(self.key?)?);
        Some((tick.frame, tick.physics(self.world, class)))
    }
}

/// Inputs resolved before production can run callbacks and replace the unit.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum ProductionTick {
    Disabled,
    Idle,
    Advance { time: i32, tick: i32, instant: bool },
}

impl ProductionTick {
    fn read(world: &crate::World, u: &crate::world::Unit) -> Self {
        if u.unit.mHitPoints <= 0 {
            return Self::Idle;
        }
        if u.complex.mIsDisabled {
            return Self::Disabled;
        }
        let time = u.complex.mProductionTime;
        let view = crate::world::WorldView::from_world(world);
        if time <= 0 || view.as_ref().is_some_and(|w| w.in_cinematic()) {
            return Self::Idle;
        }
        let tick = view.map_or(0, |w| w.tick_ms() as i32);
        let instant = u.rts.mPlayer.and_then(|id| world.player(id)).is_some_and(|p| p.fields.mInstantBuild);
        Self::Advance { time, tick, instant }
    }
}

impl UnitTick {
    fn physics(self, world: &crate::World, class: u64) -> bool {
        self.on_map && world.unit_classes().by_handle(class).is_some_and(|c| !c.links.mPhysicsModel.is_null())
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
    pub(super) fn remember(h: &mut (impl UcHost + ?Sized), class: u64, unit: u64) -> (u32, bool) {
        if let Some(start) = h.remember_tick(class, unit) {
            return start;
        }
        let frame = h.animation_frame(unit);
        h.edit_unit(unit, UnitEdit::RememberHitPoints);
        (frame, h.class_profile(class).physics && h.tile_coords(unit)[0] != -10000)
    }

    pub(super) fn skip_armed(self) -> bool {
        self.alive && (self.disabled || self.standing_foundation)
    }
}

#[cfg(test)]
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum TickCall {
    Physics(u64, u64),
    Orbitals(u64),
    Camouflage(u64, u64),
    Effects(u64, u64),
    Rot(u64),
    Resources(u64),
    CombatTimers(u64),
}

/// Inline unit changes. Each edit targets a single unit and finishes before
/// the next host call, which may change the unit, its class or its stats.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum UnitEdit {
    Transform([[f32; 4]; 4]),
    CopyTransform(u64),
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
    Refuel(u64),
    AnimationPaused(bool),
    AnimationTime(u32),
    NextFrame(i32),
    AnimationFrame {
        next: i32,
        fraction: f32,
    },
    TrailTimer(i32),
    RememberHitPoints,
    RememberMaxHitPoints,
    OwnLauncher,
    Launcher(u64),
    Height(f32),
    /// Aircraft assign height unconditionally, including the sign of zero.
    FlightHeight(f32),
    ExitingUnit(i32),
    Facing(u32),
    Tinted(bool),
    Power(i32),
    SpendFaith(i32),
    HealDelayFrom(u64),
    LoadoutFrom(u64),
    RestoreBehavior,
    GatherBehavior,
    ResourceFrom(u64),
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
    StartContact([f32; 3]),
    ProjectileStart([f32; 3]),
    RaiseToCruise(u64),
    Opacity(f32),
    Orientation(ee_base::math::types::GeOrientation),
    AngularVelocity(ee_base::math::types::GeOrientation),
    Roll(f32),
    HealEffect(u32),
    Camouflaged(bool),
    SpecialAttack(bool),
    Formation {
        slot: Option<u32>,
        rank: i32,
    },
    EmptyLoad(u32),
    BuilderDelta(i32),
    SearchTimer(i32),
    WakeTimer(i32),
    TurretAngle(usize, f32),
}

/// Only a successfully placed cheat unit recharges its linked complex part.
pub(super) fn ready_placed_unit(world: &mut crate::World, unit: u64) -> Option<()> {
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

impl UnitEdit {
    pub(crate) fn apply_in(self, world: &mut crate::World, handle: u64) -> Option<()> {
        let id = world.units().id_of_handle(handle)?;
        let tick_seconds = match self {
            Self::AdvanceWheels | Self::AdvanceOrbitals => world.shared.clock.snapshot().map_or(0., |p| p.mTickSeconds),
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
            Self::StartContact([x, y, z]) => {
                let p = ee_base::math::types::Ge3DPoint { x, y, z };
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
            Self::AngularVelocity(v) => c.mAngularVelocity = v,
            Self::Roll(v) => {
                if c.mF220 != v {
                    c.mF220 = v;
                }
            }
            Self::HealEffect(v) => c.mHealEffect.mValue = v,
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
            Self::BuilderDelta(delta) => c.mNumBuilders = c.mNumBuilders.wrapping_add(delta),
            Self::SearchTimer(timer) => c.mTargetSearchTimer = timer,
            Self::WakeTimer(v) => c.mWakeTimer = v,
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
        if matches!(self, Self::Transform(_) | Self::CopyTransform(_) | Self::Position(..)) {
            let target = world.units().get(id)?;
            if target.rts.mInUnitStore {
                let m = &target.physical_model.location.m;
                let saved = target.rts.mUnitID;
                let bits = [m[0][3], m[1][3], m[2][3]].map(f32::to_bits);
                world.unit_store.set_location(saved, handle, bits);
            }
        }
        Some(())
    }
}

/// The model being edited. Editor commands identify their parent by its
/// live RTS ID. Resolve the parent and its complex part in the same arena.
pub enum EditTarget {
    Direct(u64),
    EditorUnit(u32),
}

impl EditTarget {
    /// Update the model and mirror its translation to the owning store entry.
    pub fn set_transform_in(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        matrix: [[f32; 4]; 4],
    ) -> Option<()> {
        self.edit(&mut crate::units::eu_more::Game::for_owner(owner), UnitEdit::Transform(matrix))
    }
    #[cfg(test)]
    pub fn set_transform(self, matrix: [[f32; 4]; 4]) -> Option<()> {
        self.edit(&mut crate::units::eu_more::Game, UnitEdit::Transform(matrix))
    }

    fn resolve(self, world: &crate::World) -> Option<u64> {
        let parent = match self {
            Self::Direct(unit) => return Some(unit),
            Self::EditorUnit(id) => crate::units::ffi::resolve_unit_in(world, id)?,
        };
        world.units().handle_of(parent.unit.mComplexUnit?)
    }

    /// Resolve editor links against the same arena as the model write.
    pub(super) fn edit(self, records: &mut impl crate::units::eu_more::UnitRecords, edit: UnitEdit) -> Option<()> {
        if matches!(self, Self::Direct(0)) {
            return None;
        }
        records.records(|world| edit.apply_in(world, self.resolve(world)?))
    }
}

/// A dying unit's owner launches the spawn at its container, or at itself.
pub struct DeathSpawn {
    pub class: u64,
    pub owner: Option<u32>,
    pub position: [f32; 3],
    pub tile: [i32; 2],
}

/// A positional sound, with the initiating class retained for virtual sound projection.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct UnitSound {
    pub class: u64,
    pub unit: u64,
    pub sound: u64,
}

/// Placement owns its inputs. Terrain edits resolve the published map again
/// after any slope capture or creation callback.
#[derive(Default)]
pub struct PlacementWorld {
    pub(super) map: u64,
    pub player: u64,
    pub land_building: bool,
    pub(super) profile: super::uc_create::ClassProfile,
}

struct PlacementForClass(u64);

impl super::player::PlayerQuery for PlacementForClass {
    type Output = PlacementWorld;
    fn read(self, world: &crate::World, player: u64) -> PlacementWorld {
        // A pending class can suppress button checks. Construction itself
        // still needs a registered profile, as does the class media lookup.
        let land_building = world
            .unit_classes()
            .by_handle_or_pending(self.0)
            .is_some_and(|c| super::cls_dispatch::is_land_building(c.fields.mCategory as usize));
        let profile = super::uc_create::ClassProfile::in_world(world, self.0).unwrap_or_default();
        let map = crate::world::WorldView::from_world(world).and_then(|w| w.map()).map_or(0, |map| map.handle());
        PlacementWorld { map, player, land_building, profile }
    }
}

#[test]
fn placement_keeps_the_resolved_player_and_pending_class() {
    use super::player::PlayerQuery;
    let mut world = crate::World::new();
    let pending = world.unit_classes_mut().alloc_pending();
    world.unit_classes_mut().by_handle_mut(pending).unwrap().fields.mCategory = 2;
    let placement = PlacementForClass(pending).read(&world, 71);
    assert_eq!(placement.player, 71);
    assert!(placement.land_building);
    assert_eq!(placement.map, 0);
    assert_eq!(placement.profile.handle, 0);
    let handle = world.unit_classes_mut().insert(crate::ids::ClassId::new(1), crate::world::UnitClass::new());
    world.unit_classes_mut().by_handle_mut(handle).unwrap().fields.mCategory = 2;
    let snapshot = PlacementForClass(handle).read(&world, 71);
    world.unit_classes_mut().by_handle_mut(handle).unwrap().fields.mCategory = 1;
    assert_eq!(snapshot.profile.category, 2);
    assert_eq!(PlacementForClass(handle).read(&world, 71).profile.category, 1);
}

/// The passenger count is fixed after the timer capture. The occupants are
/// resolved again after each heal, which can run other gameplay callbacks.
pub struct GarrisonScan {
    pub(super) carrier: u64,
    slots: Option<core::ops::Range<u32>>,
}

impl GarrisonScan {
    pub(super) fn new(carrier: u64) -> Self {
        Self { carrier, slots: None }
    }

    pub(super) fn remaining(&mut self, count: u32) -> &mut core::ops::Range<u32> {
        self.slots.get_or_insert(0..count)
    }

    pub(super) fn finished(&self) -> bool {
        self.slots.as_ref().is_some_and(|r| r.is_empty())
    }

    pub(super) fn next_in(&mut self, w: &crate::World, unit: u64) -> Option<(u64, crate::combat::EeCombatHealIn)> {
        let u = crate::units::rec::unit_in(w, unit)?;
        let healer_stats = w.upgrade(crate::ids::StatsHandle::opt_u64(u.unit.mStats))?;
        self.remaining(u.complex.mCargo.len() as u32).find_map(|index| {
            let target = w.units().get((*u.complex.mCargo.get(index as usize)?)?)?;
            let target_stats = w.upgrade(crate::ids::StatsHandle::opt_u64(target.unit.mStats))?;
            Some((
                target.as_handle(),
                crate::combat::EeCombatHealIn {
                    hit_points: target.unit.mHitPoints,
                    healing: healer_stats.fields.mHealingPoints,
                    max_hit_points: target_stats.fields.mMaxHitPoints,
                },
            ))
        })
    }
}

/// Data and operations consumed by unit-class behavior.
pub trait UcHost {
    #[cfg(not(test))]
    fn map_records<R>(&mut self, read: impl FnOnce(&crate::World) -> R) -> R;
    #[cfg(test)]
    fn map_records<R>(&mut self, _read: impl FnOnce(&crate::World) -> R) -> R {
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
    fn animation_input(
        &mut self,
        class: u64,
        unit: u64,
    ) -> (Option<crate::units::animate::EeUnitsAnimateIn>, std::sync::Arc<ee_base::random::RandomStream>) {
        crate::units::uc_anim::AnimationSnapshot::for_tick(
            self.session_owner().expect("animation requires the tick session"),
            class,
            unit,
        )
    }
    fn animation_clock(&mut self, class: u64, unit: u64, input: &mut crate::units::animate::EeUnitsAnimateIn) {
        crate::units::uc_anim::AnimationSnapshot::sample(
            self.session_owner().expect("animation requires the tick session"),
            class,
            unit,
        )
        .apply_clock(input);
    }
    fn fires_over_walls(&mut self, unit: u64) -> bool {
        self.session_owner().is_some_and(|owner| {
            super::unit_queries::UnitQueries { unit, class: 0 }
                .inspect_target_for(owner, |target| target.stats().is_some_and(|stats| stats.mCanFireOverWalls))
        })
    }
    #[cfg(not(test))]
    fn cold_enough_for_breath(&mut self, unit: u64, environment: &crate::world::environment::Environment) -> bool;
    /// The animation state, pause flag and frame must come from one model tick.
    fn animation_progress(&mut self, unit: u64) -> (u32, bool, u32) {
        super::unit_queries::UnitQueries { unit, class: 0 }.inspect_target_for(self.action_owner(), |target| {
            target
                .unit()
                .map(|u| (u.complex.mAnimation, u.complex.mIsAnimationPaused, u.physical_model.frame))
                .unwrap_or_default()
        })
    }
    fn set_model_frame(&mut self, unit: u64, frame: u32) {
        #[cfg(not(test))]
        crate::units::cu_small::set_animation_frame(
            &mut crate::units::cu_body::game::Game::for_owner(self.action_owner()),
            unit,
            i64::from(frame),
        );
        #[cfg(test)]
        self.edit_unit(unit, UnitEdit::ModelFrame(frame));
    }
    /// Arena-backed hosts return the initial fields under a single borrow.
    fn armed_tick(&mut self, _class: u64, _unit: u64) -> Option<(UnitTick, bool)> {
        None
    }
    /// Save health and return the frame and physics eligibility in one turn.
    fn remember_tick(&mut self, _class: u64, _unit: u64) -> Option<(u32, bool)> {
        None
    }

    fn animation_frame(&mut self, unit: u64) -> u32 {
        self.session_owner()
            .and_then(|owner| crate::units::rec::with_unit_in(owner, unit, |u| u.physical_model.frame))
            .unwrap_or_default()
    }
    fn foundation(&mut self, unit: u64) -> bool {
        use crate::units::kinds::{EE_OBJECT_KIND_COMPLEX_UNIT, EE_UNIT_OBJECT_KINDS};
        self.session_owner()
            .and_then(|owner| {
                crate::units::rec::with_unit_in(owner, unit, |u| {
                    let complex =
                        EE_UNIT_OBJECT_KINDS[u.rts.mObjectKind.mValue as usize] & EE_OBJECT_KIND_COMPLEX_UNIT != 0;
                    complex && u.complex.mIsFoundation
                })
            })
            .unwrap_or(false)
    }

    #[cfg(not(test))]
    fn advance_orbitals(&mut self, unit: u64);
    #[cfg(test)]
    fn advance_orbitals(&mut self, unit: u64) {
        panic!("unexpected advance_orbitals for {unit}")
    }

    #[cfg(not(test))]
    fn advance_rot(&mut self, unit: u64) -> i32;
    #[cfg(test)]
    fn advance_rot(&mut self, unit: u64) -> i32 {
        panic!("unexpected advance_rot for {unit}")
    }
    #[cfg(not(test))]
    fn decay_resources(&mut self, unit: u64);
    #[cfg(test)]
    fn decay_resources(&mut self, unit: u64) {
        panic!("unexpected decay_resources for {unit}")
    }
    #[cfg(not(test))]
    fn advance_combat_timers(&mut self, unit: u64);
    #[cfg(test)]
    fn advance_combat_timers(&mut self, unit: u64) {
        panic!("unexpected advance_combat_timers for {unit}")
    }
    fn projectile_class(&mut self, class: u64) -> u64 {
        self.class_profile(class).projectile
    }
    #[cfg(not(test))]
    fn shot(&mut self, class: u64, unit: u64) -> super::uc_create::Shot;
    #[cfg(test)]
    fn shot(&mut self, class: u64, unit: u64) -> super::uc_create::Shot {
        panic!("unexpected shot {class} {unit}")
    }
    fn turn_mounts(&mut self, unit: u64, input: super::turret::EeUnitsTurretsIn) {
        #[cfg(not(test))]
        {
            let mut input = input;
            let model =
                super::unit_queries::UnitQueries { unit, class: 0 }.inspect_target_for(self.action_owner(), |target| {
                    let u = target.unit()?;
                    input.alive = u.unit.mHitPoints > 0;
                    if !input.aim && !input.alive {
                        return None;
                    }
                    if let Some(stats) = target.stats() {
                        input.scale = stats.mScale;
                        input.turn_rate = stats.mTurretMaxAngularVelocity;
                    }
                    input.tick_seconds = target.world.shared.clock.snapshot().map_or(0., |p| p.mTickSeconds);
                    input.location = u.physical_model.location.m;
                    Some(super::host_fwd::UnitModel::linked(target.world, Some(u)))
                });
            let Some(model) = model else { return };
            // Geometry locks are outside World. Re-read the angles only after
            // resolving the parts and apply the resulting turns together.
            let graphics = &model.assets.graphics;
            let mut parts: Vec<_> = (0..graphics.turret_count(model.handle))
                .map(|index| {
                    let mut part = super::turret::EeUnitsTurretPart::default();
                    if let Some(geometry) = graphics.turret(model.handle, index) {
                        part.position = geometry.position;
                        part.transform = geometry.transform;
                    }
                    part
                })
                .collect();
            if !parts.is_empty() {
                super::step::UnitStep::for_owner(self.action_owner(), unit, |step| {
                    step.turn_mounts(&input, &mut parts)
                });
            }
        }
        #[cfg(test)]
        {
            panic!("unexpected turret motion for {unit}: {input:?}");
        }
    }
    fn advancing_attack_frame(&mut self, unit: u64, index: u32, advanced: bool) -> Option<u32> {
        let (state, paused, frame) = self.animation_progress(unit);
        (state == index && advanced && !paused).then_some(frame)
    }
    fn attack_animation(&mut self, unit: u64) -> crate::units::animate::EeUnitsAnimateIn {
        let mut frames = crate::units::animate::EeUnitsAnimateIn::default();
        crate::units::uc_anim::animation_model(
            self.session_owner().expect("animation requires the tick session"),
            unit,
            crate::units::uc_anim::FrameSet::Attack,
            &mut frames,
        );
        frames
    }

    /// The wall check follows the physics edit, before the animation callback.
    fn begin_dying_animation(&mut self, unit: u64) -> bool {
        super::step::UnitStep::for_owner(self.action_owner(), unit, |step| {
            UnitEdit::PhysicsAction(2).apply_in(step.world, step.handle);
            !super::rec::unit_and_class_in(step.world, step.handle)
                .and_then(|(_, c)| c)
                .is_some_and(|c| c.fields.mIsWall)
        })
    }
    fn launch_projectile(&mut self, class: u64, unit: u64, location: [f32; 3]) {
        #[cfg(not(test))]
        crate::units::uck_dispatch::game::launch_projectile(self.action_owner(), class, unit, location);
        #[cfg(test)]
        panic!("unexpected launch {class} {unit} {location:?}");
    }
    /// Resolve the current tile and height after the path release.
    fn tile_centre(&mut self, unit: u64) -> [f32; 3] {
        super::unit_queries::UnitQueries { unit, class: 0 }.inspect_target_for(self.action_owner(), |target| {
            let Some(u) = target.unit() else { return [0.5, 0.5, 0.] };
            let z = if u.unit.mUnitClass.and_then(|id| target.world.class(id)).is_some_and(|c| c.fields.mCanFly) {
                u.complex.mHeight
            } else {
                super::rec::TileSource::Unit(unit).in_world(target.world).map_or(0., |t| t.height())
            };
            [u.rts.mTileX as f32 + 0.5, u.rts.mTileY as f32 + 0.5, z]
        })
    }
    fn initialize_health(&mut self, class: u64, unit: u64) {
        #[cfg(not(test))]
        if let Some(panel) = super::step::UnitStep::for_owner(self.action_owner(), unit, |step| {
            UnitEdit::HealDelayFrom(class).apply_in(step.world, step.handle);
            restore_health_in(step.world, step.handle)
        }) {
            super::host_fwd::post_424(&panel);
        }
        #[cfg(test)]
        panic!("unexpected health restoration for {class} {unit}");
    }
    /// Re-read the unit after selection notification. A failed stat lookup
    /// on the velocity edit must not prevent loading the class defaults.
    fn initialize_loadout(&mut self, class: u64, unit: u64) {
        super::step::UnitStep::for_owner(self.action_owner(), unit, |step| step.initialize_loadout(class))
    }
    fn closest_launch_tile(&mut self, point: [f32; 3]) -> [i32; 2] {
        #[cfg(not(test))]
        {
            let (_, x, y) = self.map_records(|world| {
                crate::terrain::ground::closest_tile_in(
                    crate::units::rec::MapSource::Published.select(world).expect("terrain map"),
                    point,
                )
            });
            [x, y]
        }
        #[cfg(test)]
        {
            panic!("unexpected closest_launch_tile {point:?}")
        }
    }
    #[cfg(not(test))]
    fn special_shot(&mut self, unit: u64, flaming: bool) -> super::uc_create::SpecialShot;
    #[cfg(test)]
    fn special_shot(&mut self, unit: u64, flaming: bool) -> super::uc_create::SpecialShot {
        panic!("unexpected special shot check {unit} {flaming}")
    }
    fn can_attack_target(&mut self, unit: u64, target: u64) -> bool {
        #[cfg(not(test))]
        {
            self.map_records(|world| {
                crate::units::ag_host::attack_class(world, unit, crate::units::rec::unit_class_handle_in(world, target))
            })
        }
        #[cfg(test)]
        {
            panic!("unexpected can_attack_target {unit:?} {target:?}")
        }
    }
    fn stray_distance(&mut self) -> f32 {
        #[cfg(not(test))]
        {
            self.map_records(crate::units::host_fwd::tile_stray_distance)
        }
        #[cfg(test)]
        {
            panic!("unexpected stray_distance ")
        }
    }

    #[cfg(test)]
    fn tick_ms(&mut self) -> i32 {
        0
    }

    /// Returns true while a previous trail is still counting down.
    #[cfg(not(test))]
    fn advance_trail(&mut self, unit: u64) -> bool;
    #[cfg(test)]
    fn advance_trail(&mut self, unit: u64) -> bool {
        panic!("unexpected trail tick for {unit}")
    }
    fn wake_timer(&mut self, unit: u64) -> i32 {
        crate::units::rec::with_unit_in(self.action_owner(), unit, |u| u.complex.mWakeTimer).unwrap_or_default()
    }
    fn physical_scale(&mut self, unit: u64) -> f32 {
        #[cfg(not(test))]
        {
            crate::units::rec::with_unit_in(self.action_owner(), unit, |u| u.physical_model.scale).unwrap_or(1.0)
        }
        #[cfg(test)]
        panic!("unexpected model scale for {unit}")
    }
    /// Emit first, then consult the class again for the reset delay.
    fn emit_trail(&mut self, class: u64, unit: u64) -> Option<i32> {
        #[cfg(not(test))]
        {
            let trail = crate::units::uc_view::ClassEffect::trail(self.action_owner(), class)?;
            crate::units::host_fwd::emit_unit_effect(self.action_owner(), unit, trail.handle, false);
            Some(crate::units::uc_view::ClassEffect::trail(self.action_owner(), class)?.fields().mTime1 as i32)
        }
        #[cfg(test)]
        panic!("unexpected trail for {class}, {unit}")
    }
    fn ripple_step(&mut self, class: u64, unit: u64) -> Option<crate::units::uc_anim::RippleStep> {
        #[cfg(not(test))]
        {
            crate::units::uc_anim::RippleStep::read(self.action_owner(), class, unit)
        }
        #[cfg(test)]
        panic!("unexpected ripple timing for {class}, {unit}")
    }
    #[cfg(not(test))]
    fn ripple_points(&mut self, unit: u64) -> usize;
    #[cfg(test)]
    fn ripple_points(&mut self, unit: u64) -> usize {
        panic!("unexpected ripple points for {unit}")
    }
    #[cfg(not(test))]
    fn ripple_offset(&mut self, unit: u64, index: usize) -> ee_base::math::types::Ge3DPoint;
    #[cfg(test)]
    fn ripple_offset(&mut self, unit: u64, index: usize) -> ee_base::math::types::Ge3DPoint {
        panic!("unexpected ripple point {index} for {unit}")
    }
    fn emit_ripple(&mut self, class: u64, at: &ee_base::math::types::GeTransformation) {
        #[cfg(not(test))]
        {
            if let Some(ripple) = crate::units::uc_view::ClassEffect::ripple(self.action_owner(), class) {
                self.action_owner().emit_effect(EffectRequest {
                    graphic_effect: ripple.handle,
                    place: EffectPlace::Transformation(*at),
                });
            }
        }
        #[cfg(test)]
        panic!("unexpected ripple for {class} at {:?}", at.m);
    }
    fn unit_velocity(&mut self, unit: u64) -> f32 {
        crate::units::rec::with_unit_in(self.action_owner(), unit, |u| u.complex.mVelocity).unwrap_or_default()
    }
    fn ground_attack(&mut self, location: [f32; 3]) -> u64 {
        crate::units::goal_calls::attack_ground_in(self.action_owner(), false, location)
    }
    fn assign_unit_goal(&mut self, unit: u64, goal: u64) {
        #[cfg(not(test))]
        crate::units::goals::unit_set_goal_in(
            self.action_owner(),
            unit,
            crate::units::goals::QueueEntry { index: 0, goal },
            false,
        );
        #[cfg(test)]
        panic!("unexpected goal {goal} on {unit}");
    }
    fn set_projectile_owner(&mut self, shot: u64, owner: u64) {
        #[cfg(not(test))]
        crate::units::u12a_small::set_owner(
            &mut crate::units::cu_body::game::Game::for_owner(self.action_owner()),
            shot,
            owner,
        );
        #[cfg(test)]
        panic!("unexpected projectile {shot} owned by {owner}");
    }
    fn muzzle_flash(&mut self, unit: u64) -> Option<u64> {
        crate::units::rec::with_unit_and_class_in(self.action_owner(), unit, |_, _, class| {
            let flash = class?.links.mMuzzleFlashEffect.raw() as u64;
            (flash != 0).then_some(flash)
        })
        .flatten()
    }
    fn new_attack_goal(&mut self, unit: u64, target: u64) -> u64 {
        crate::units::goal_calls::attack_in(self.action_owner(), false, unit, target, false)
    }
    fn remains_site(&mut self, class: u64, unit: u64) -> Option<crate::units::uc_create::RemainsSite> {
        (crate::units::unit_queries::UnitQueries { class, unit })
            .inspect_target_for(self.action_owner(), |target| target.dispatch()?.remains())
    }

    fn death_sound(&mut self, unit: u64) -> crate::units::audio::Cue {
        #[cfg(not(test))]
        {
            use crate::units::cu_records::RecordQuery;
            crate::units::audio::UnitCue::Death.live_in(self.action_owner(), unit)
        }
        #[cfg(test)]
        panic!("unexpected death sound for {unit}")
    }
    fn play_death_sound(&mut self, sound: crate::units::audio::Cue, parameters: [f32; 3]) {
        sound.play(self.action_owner(), crate::units::audio::Playback::Spatial(parameters));
    }
    #[cfg(test)]
    fn building_disabled(&mut self, unit: u64) -> bool {
        crate::units::rec::with_unit_in(self.action_owner(), unit, |u| u.complex.mIsDisabled).unwrap_or(false)
    }
    #[cfg(test)]
    fn continue_production(&mut self, unit: u64) {
        panic!("unexpected production queue {unit}")
    }
    fn is_land_building(&mut self, class: u64) -> bool {
        crate::units::cls_dispatch::class_is_land_building(class)
    }

    fn project_ground(&mut self, map: u64, point: [f32; 3]) -> [f32; 3] {
        #[cfg(test)]
        panic!("unexpected map projection {map} {point:?}");
        #[cfg(not(test))]
        self.map_records(|world| crate::terrain::ground::project_in(world, map, point))
    }

    /// The forced move used to redirect produced and released units.
    fn new_location(&mut self, [x, y, z]: [f32; 3]) -> u64 {
        crate::units::goal_calls::goal_new_location_in(
            self.action_owner(),
            false,
            crate::units::location::EeUnitsLocationGoal {
                location: [x, y, z],
                forced_move: true,
                ..Default::default()
            },
        )
    }

    /// Complex units use their model position, simple units the centre of the tile at its height.
    #[cfg(not(test))]
    fn world_position(&mut self, unit: u64) -> [f32; 3];
    #[cfg(test)]
    fn world_position(&mut self, unit: u64) -> [f32; 3] {
        panic!("unexpected position query on {unit}")
    }
    /// The physical model's translation, without a tile-centre fallback.
    fn physical_position(&mut self, unit: u64) -> [f32; 3] {
        let mut m = [[0.; 4]; 4];
        self.read_transform(unit, &mut m);
        [m[0][3], m[1][3], m[2][3]]
    }

    fn ground_type(&mut self, tile: u64) -> i32 {
        self.map_records(|w| super::rec::TileSource::Handle(tile).in_world(w).map_or(0, |t| t.terrain_type()))
    }
    fn on_map_edge(&mut self, [x, y]: [i32; 2]) -> bool {
        #[cfg(not(test))]
        {
            self.map_records(|world| {
                world.map().is_some_and(|map| crate::terrain::ground::is_edge_tile(&map.rts, x, y))
            })
        }
        #[cfg(test)]
        panic!("unexpected edge read at {x},{y}")
    }
    #[cfg(test)]
    fn unit_tile(&mut self, unit: u64) -> u64 {
        panic!("unexpected unit_tile query for {unit}")
    }
    fn tile_coords(&mut self, unit: u64) -> [i32; 2] {
        crate::units::rec::with_unit_in(self.action_owner(), unit, |u| [u.rts.mTileX, u.rts.mTileY]).unwrap_or_default()
    }
    /// Resolve the table row and its construction inputs in one read, before any creation callback.
    #[cfg(not(test))]
    fn class_by_type(&mut self, unit_type: u32) -> (u64, crate::units::uc_create::ClassProfile);
    #[cfg(test)]
    fn class_by_type(&mut self, unit_type: u32) -> (u64, crate::units::uc_create::ClassProfile) {
        let profile = super::rec::ClassRef::at(unit_type as usize)
            .and_then(super::uc_create::ClassProfile::read)
            .unwrap_or_default();
        (profile.handle, profile)
    }
    #[cfg(test)]
    fn class_of_unit(&mut self, unit: u64) -> u64 {
        panic!("unexpected class lookup for {unit}")
    }
    fn passenger_count(&self, unit: u64) -> u32 {
        crate::units::rec::with_unit_in(self.action_owner(), unit, |u| u.complex.mCargo.len() as u32)
            .unwrap_or_default()
    }
    fn ground_height(&mut self, tile: u64) -> f32 {
        self.map_records(|w| super::rec::TileSource::Handle(tile).in_world(w).map_or(0.0, |t| t.height()))
    }
    fn unit_ground_height(&mut self, unit: u64) -> f32 {
        self.map_records(|w| super::rec::TileSource::Unit(unit).in_world(w).map_or(0.0, |t| t.height()))
    }
    fn tile_at(&mut self, xy: [i32; 2]) -> u64 {
        #[cfg(not(test))]
        {
            self.map_records(|world| {
                use crate::units::rec::MapSource;
                let handle = MapSource::Published.select(world).map_or(0, |m| m.as_handle());
                MapSource::Active(handle)
                    .select(world)
                    .and_then(|m| m.tile(xy[0].into(), xy[1].into()))
                    .map_or(0, |t| t.as_handle())
            })
        }
        #[cfg(test)]
        panic!("unexpected tile read at {xy:?}");
    }

    /// Set the complex unit's transformation, updating tile membership.
    fn apply_transform(&mut self, unit: u64, m: &[[f32; 4]; 4]) {
        #[cfg(not(test))]
        crate::units::u12a_small::set_transformation(
            &mut crate::units::cu_body::game::Game::for_owner(self.action_owner()),
            unit,
            m,
            true,
        );
        #[cfg(test)]
        panic!("unexpected transformation of unit {unit}: {m:?}");
    }
    fn read_transform(&mut self, unit: u64, out: &mut [[f32; 4]; 4]) {
        if let Some(matrix) =
            crate::units::rec::with_unit_in(self.action_owner(), unit, |u| u.physical_model.location.m)
        {
            *out = matrix;
        }
    }
    #[cfg(not(test))]
    fn queued_goal_at(&mut self, unit: u64, slot: (usize, usize)) -> Option<u64>;
    #[cfg(test)]
    fn queued_goal_at(&mut self, _: u64, _: (usize, usize)) -> Option<u64> {
        unreachable!("unexpected queued goal read")
    }
    fn first_queued_goal(&mut self, unit: u64, queue: usize) -> u64 {
        self.queued_goal_at(unit, (queue, 0)).unwrap_or(0)
    }
    fn read_goal_location(&mut self, goal: u64, point: &mut [f32; 3]) {
        crate::units::goal_calls::goal_point_in(
            self.action_owner(),
            crate::units::rust_goal::GoalAction::Location,
            goal,
            0,
            point,
            true,
        );
    }

    fn ground_location(&mut self, class: u64, at: &mut [f32; 3]) {
        #[cfg(not(test))]
        self.map_records(|world| crate::units::uck_dispatch::game::ground_location(world, class, at));
        #[cfg(test)]
        panic!("unexpected ground projection on {class}: {at:?}");
    }
    fn new_location_2d(&mut self, [x, y]: [f32; 2]) -> u64 {
        self.new_location([x, y, 0.0])
    }
    #[cfg(test)]
    fn next_part(&mut self, unit: u64) -> u64 {
        panic!("unexpected next_part query for {unit}")
    }
    #[cfg(test)]
    fn previous_part(&mut self, unit: u64) -> u64 {
        panic!("unexpected previous_part query for {unit}")
    }
    fn unit_command(&mut self, unit: u64) -> u32 {
        self.action_owner()
            .inspect(|world| crate::world::UnitView::from_world_handle(world, unit).map_or(0, |u| u.command_type()))
    }
    /// Resolve the staged player too. Its gameplay ID can differ from the table slot.
    fn spawn_owner(&mut self, unit: u64) -> Option<u32> {
        self.action_owner()
            .inspect(|world| Some(crate::world::UnitView::from_world_handle(world, unit)?.player()?.id()))
    }
    fn unit_player_id(&mut self, unit: u64) -> u32 {
        self.spawn_owner(unit).unwrap_or_default()
    }
    fn stop_unit_effect(&mut self, unit: u64) {
        #[cfg(not(test))]
        crate::units::cu_misc::play_effect(
            &mut crate::units::cu_body::game::Game::for_owner(self.action_owner()),
            unit,
            100000,
        );
        #[cfg(test)]
        panic!("unexpected effect stop on unit {unit}");
    }
    fn start_unit_action(&mut self, unit: u64, action: u32) {
        #[cfg(not(test))]
        crate::units::cu_body::start_action(
            &mut crate::units::cu_body::game::Game::for_owner(self.action_owner()),
            unit,
            i64::from(action as i32),
        );
        #[cfg(test)]
        panic!("unexpected action {action} for unit {unit}");
    }
    /// Initiating class is explicit at creation, even when the unit record differs.
    fn class_action_changed(&mut self, class: u64, unit: u64) {
        #[cfg(not(test))]
        crate::units::uck_kinds::game::action_changed_in(self.action_owner(), class, unit);
        #[cfg(test)]
        panic!("unexpected action change for class {class} unit {unit}");
    }
    fn unit_action_changed(&mut self, unit: u64) {
        #[cfg(not(test))]
        crate::units::uck_kinds::game::current_action(self.action_owner(), unit, true);
        #[cfg(test)]
        {
            let class = self.class_of_unit(unit);
            if class != 0 {
                self.class_action_changed(class, unit);
            }
        }
    }
    fn human_owner(&mut self, unit: u64) -> bool {
        super::unit_queries::UnitQueries { unit, class: 0 }.inspect_target_for(self.action_owner(), |target| {
            target.owner().is_some_and(crate::world::Player::is_human)
        })
    }
    fn unit_type_id(&mut self, unit: u64) -> u32 {
        crate::units::rec::with_unit_class_in(self.action_owner(), unit, |_, c| c.fields.mUnitType).unwrap_or_default()
    }
    fn paratrooper_bomber(&mut self, unit: u64) -> bool {
        crate::units::rec::with_unit_class_in(self.action_owner(), unit, |_, c| c.fields.mIsParatrooperBomber)
            .unwrap_or_default()
    }
    fn cargo_room(&mut self, unit: u64) -> i32 {
        crate::units::rec::with_unit_in(self.action_owner(), unit, |u| u.complex.mCargoRoom).unwrap_or_default()
    }
    fn goal_suits(&mut self, goal: u64, unit: u64) -> bool {
        crate::units::goal_obj::invoke_in(
            self.action_owner(),
            goal,
            crate::units::rust_goal::GoalAction::Suits,
            (unit, 0),
        ) != 0
    }
    fn clone_goal(&mut self, goal: u64) -> u64 {
        crate::units::goal_obj::clone_unit_order_in(self.action_owner(), goal)
    }
    fn queue_goal(&mut self, unit: u64, goal: u64) {
        #[cfg(test)]
        panic!("unexpected queue of goal {goal} for unit {unit}");
        #[cfg(not(test))]
        crate::units::goals::unit_queue_goal_in(
            self.action_owner(),
            unit,
            crate::units::goals::QueueEntry { index: 0, goal },
        );
    }
    fn clear_goal_queue(&mut self, unit: u64) {
        #[cfg(not(test))]
        crate::units::cu_misc::clear_goal_queue(
            &mut crate::units::cu_body::game::Game::for_owner(self.action_owner()),
            unit,
            0,
        );
        #[cfg(test)]
        panic!("unexpected goal clear for unit {unit}");
    }
    fn complex_handle(&mut self, unit: u64) -> u64 {
        self.action_owner().inspect(|world| crate::units::rec::complex_handle_in(world, unit))
    }
    fn current_goal(&mut self, unit: u64) -> u64 {
        crate::units::rec::with_unit_in(self.action_owner(), unit, |u| {
            u.complex.mGoalState.map_or(0, crate::ids::GoalId::to_raw)
        })
        .unwrap_or_default()
    }
    #[cfg(not(test))]
    fn goal_type(&mut self, goal: u64) -> u8;
    #[cfg(test)]
    fn goal_type(&mut self, goal: u64) -> u8 {
        crate::units::goal_obj::goal_base(goal).map_or(0, |base| base.kind)
    }

    #[cfg(test)]
    fn cinematic(&self) -> bool {
        crate::scenario::world_views::in_cinematic()
    }
    fn has_tile_node(&self, unit: u64) -> bool {
        crate::units::rec::with_unit_in(self.action_owner(), unit, |u| u.rts.mTileNode.is_some()).unwrap_or(false)
    }
    fn living(&mut self, unit: u64) -> bool {
        crate::units::rec::with_unit_in(self.action_owner(), unit, |u| u.unit.mHitPoints > 0).unwrap_or(false)
    }

    fn sound_schedule(&self, unit: u64) -> Option<(u32, u32, crate::units::audio::UnitAudio)> {
        let (audio, clock, id) =
            super::unit_queries::UnitQueries { unit, class: 0 }.inspect_target_for(self.action_owner(), |target| {
                let u = target.unit()?;
                let shared = &target.world.shared;
                u.complex.mSound?;
                let audio = crate::units::audio::UnitAudio::read(target.world, unit);
                Some((audio, shared.clock.clone(), u.rts.mUnitID))
            })?;
        audio.sample()?;
        Some((clock.snapshot().map_or(0, |p| p.mNumTicksDone), id, audio))
    }

    #[cfg(test)]
    fn production_time(&self, unit: u64) -> i32 {
        crate::units::rec::with_unit_in(self.action_owner(), unit, |u| u.complex.mProductionTime).unwrap_or_default()
    }

    #[cfg(test)]
    fn instant_build(&self, unit: u64) -> bool {
        super::unit_queries::UnitQueries { unit, class: 0 }
            .inspect_target_for(self.action_owner(), |target| target.owner().is_some_and(|p| p.fields.mInstantBuild))
    }

    fn play_animation(&mut self, unit: u64, animation: u32) {
        #[cfg(not(test))]
        crate::units::cu_body::set_animation(
            &mut crate::units::cu_body::game::Game::for_owner(self.action_owner()),
            unit,
            i64::from(animation as i32),
            -1,
            false,
        );
        #[cfg(test)]
        panic!("unexpected animation {animation} for unit {unit}");
    }

    fn model_sounds(&self, unit: u64, state: Option<usize>) -> [u64; 2] {
        #[cfg(not(test))]
        {
            let model = crate::units::host_fwd::unit_model_state(
                self.session_owner().expect("unit model requires the tick session"),
                unit,
            );
            model
                .assets
                .graphics
                .part(model.handle, state.unwrap_or(model.animation), crate::geom::graphic::Tags::Count)
                .sounds
        }
        #[cfg(test)]
        panic!("unexpected model sounds on {unit}: {state:?}");
    }
    fn unit_audio(&self, unit: u64) -> crate::units::audio::UnitAudio {
        #[cfg(not(test))]
        {
            use crate::units::cu_records::RecordQuery;
            crate::units::audio::PlaybackSource.live_in(self.action_owner(), unit)
        }
        #[cfg(test)]
        panic!("unexpected playback source for {unit}")
    }
    fn sample_id(&self, catalog: &crate::units::audio::Sounds, sound: u64) -> u32 {
        catalog.sample_id(sound as usize).unwrap_or(u32::MAX)
    }
    fn playing_sample(&mut self, audio: &crate::units::audio::UnitAudio) -> u32 {
        audio.sample().unwrap_or(u32::MAX)
    }
    fn adjust_sound(&mut self, unit: u64, params: [f32; 3]) {
        if let Some(id) = self.unit_audio(unit).current {
            super::audio::voice(self.action_owner(), id, super::audio::VoiceAction::Parameters(params));
        }
    }
    fn stop_unit_sound(&mut self, unit: u64, audio: &crate::units::audio::UnitAudio) {
        if let Some(id) = audio.current {
            super::audio::voice(self.action_owner(), id, super::audio::VoiceAction::Stop { unless_looping: true });
        }
        #[cfg(not(test))]
        crate::units::cu_small::release_sound(
            &mut crate::units::cu_body::game::Game::for_owner(self.action_owner()),
            unit,
        );
        #[cfg(test)]
        panic!("unexpected sound stop on {unit}");
    }
    fn play_animation_sound(&mut self, unit: u64, sound: u64, params: [f32; 3], catalog: &crate::units::audio::Sounds) {
        #[cfg(not(test))]
        {
            // SetSound retains its own reference before we release the temporary one.
            let id = catalog.referenced(self.action_owner(), sound as usize, params);
            crate::units::cu_small::set_sound(
                &mut crate::units::cu_body::game::Game::for_owner(self.action_owner()),
                unit,
                crate::ids::SoundInstanceHandle::opt_u64(id),
            );
            if let Some(id) = id {
                super::audio::release(self.action_owner(), id);
            }
        }
        #[cfg(test)]
        {
            let _ = catalog;
            panic!("unexpected playback on {unit}: {sound} {params:?}");
        }
    }
    fn sound_in_view(&mut self, unit: u64) -> bool {
        // Query after the tick filters. Do not hold the unit arena while taking camera or model locks.
        use crate::geom::visibility::{frame_visible, volumes_visible};
        let (location, scale, model, frame, built, shared) =
            crate::units::rec::with_unit_and_class_in(self.action_owner(), unit, |world, u, _| {
                let m = &u.physical_model;
                (m.location, m.scale, m.model, m.frame, m.built_volumes, world.shared.clone())
            })
            .expect("live sound unit");
        let (viewport, ortho) = shared.camera.projection();
        match built {
            Some(volumes) => volumes_visible(&location, scale, &volumes, &viewport, ortho),
            None => model
                .and_then(|id| shared.models.info(id))
                .is_some_and(|info| frame_visible(&location, scale, &info, frame, &viewport, ortho)),
        }
    }
    fn drop_unit_path(&mut self, unit: u64) {
        #[cfg(not(test))]
        crate::units::waypoints::drop_path(self.action_owner(), unit);
        #[cfg(test)]
        panic!("unexpected path drop on unit {unit}");
    }

    fn healing_graphic(&self, unit: u64) -> Option<(u64, u32)> {
        let (graphic, effects) =
            crate::units::rec::with_unit_and_class_in(self.action_owner(), unit, |world, _, class| {
                let graphic = class?.links.mHealEffect.raw() as u64;
                (graphic != 0).then(|| (graphic, world.shared.graphic_effects.clone()))
            })??;
        let fields = effects.active_fields(graphic).unwrap_or_default();
        Some((graphic, fields.mKind as u32))
    }
    fn create_effect_at(&mut self, request: EffectRequest<'static>) -> EffectCreated {
        self.action_owner().create_effect(request)
    }
    fn emit_effect_at(&mut self, request: EffectRequest<'static>) {
        self.action_owner().emit_effect(request);
    }
    fn active_heal_effect(&self, unit: u64) -> EffectHandle {
        crate::units::rec::with_unit_in(self.action_owner(), unit, |u| EffectHandle(u.complex.mHealEffect.mValue))
            .unwrap_or_default()
    }
    fn set_unit_hit_points(&mut self, unit: u64, hit_points: i32) {
        #[cfg(not(test))]
        crate::units::eu_body::game::set_hit_points_in(self.action_owner(), unit, i64::from(hit_points));
        #[cfg(test)]
        panic!("unexpected hit point update on {unit}: {hit_points}");
    }

    /// Hit point changes can affect the active group, so resolve it after the setter.
    fn refresh_active_group(&mut self, unit: u64) {
        #[cfg(not(test))]
        {
            if let Some(owner) = crate::units::player_units::UnitQuery::Unit(unit)
                .selected_panel_owner(self.session_owner().expect("healing requires the tick session"))
            {
                owner.ui.reset_panel();
            }
        }
        #[cfg(test)]
        panic!("unexpected panel check on {unit}");
    }

    #[cfg(not(test))]
    fn regeneration_input(
        &mut self,
        unit: u64,
        garrison: bool,
    ) -> Option<(crate::combat::EeCombatRegenerateIn, FormulaTrace)>;
    #[cfg(test)]
    fn regeneration_input(
        &mut self,
        unit: u64,
        garrison: bool,
    ) -> Option<(crate::combat::EeCombatRegenerateIn, FormulaTrace)> {
        panic!("unexpected regeneration of {unit}, garrison={garrison}")
    }

    /// Skip empty slots together, returning one capture before any hit-point update.
    #[cfg(not(test))]
    fn healing_input(&mut self, scan: &mut GarrisonScan) -> Option<(u64, crate::combat::EeCombatHealIn)>;
    #[cfg(test)]
    fn healing_input(&mut self, scan: &mut GarrisonScan) -> Option<(u64, crate::combat::EeCombatHealIn)> {
        self.session_owner().and_then(|owner| owner.inspect(|world| scan.next_in(world, scan.carrier)))
    }

    /// Read one animation state from the current graphic, including both sound cues.
    fn animation_model(&mut self, unit: u64, input: &mut crate::units::animate::EeUnitsAnimateIn) {
        crate::units::uc_anim::animation_model(
            self.session_owner().expect("animation requires the tick session"),
            unit,
            crate::units::uc_anim::FrameSet::Current,
            input,
        );
    }
    fn attach_effect(&mut self, unit: u64, effect: u64, keep: bool) {
        #[cfg(not(test))]
        crate::units::host_fwd::emit_unit_effect(self.action_owner(), unit, effect, keep);
        #[cfg(test)]
        panic!("unexpected attachment {effect} on {unit} (keep={keep})");
    }

    #[cfg(not(test))]
    fn class_profile(&mut self, class: u64) -> crate::units::uc_create::ClassProfile;
    #[cfg(test)]
    fn class_profile(&mut self, class: u64) -> crate::units::uc_create::ClassProfile {
        crate::units::uc_create::ClassProfile::read(class).unwrap_or_default()
    }

    fn terrain_tilt(
        &mut self,
        map: u64,
        location: &ee_base::math::types::GeTransformation,
        axis: crate::terrain::ground::SlopeAxis,
    ) -> f32 {
        let (result, recording) = self.map_records(|world| {
            crate::terrain::ground::sample_tilt(world, crate::units::rec::MapSource::Installed(map), location, axis)
        });
        crate::terrain::ground::record_tilt(recording, result, location, axis)
    }

    fn edit_unit(&mut self, unit: u64, edit: UnitEdit);

    /// Owned unit list for building and gate queries.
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
    fn transfer_passengers(&mut self, from: u64, to: u64) {
        #[cfg(not(test))]
        {
            crate::units::uu_body::game::transfer_passengers(self.action_owner(), to, from);
        }
        #[cfg(test)]
        {
            panic!("unexpected transfer_passengers {from:?} {to:?}")
        }
    }

    fn set_land_planet(&mut self, unit: u64) {
        #[cfg(not(test))]
        {
            crate::units::uu_cloak::game::set_land_planet(self.action_owner(), unit);
        }
        #[cfg(test)]
        panic!("unexpected planet assignment for unit {unit}");
    }

    fn attack_unit_target(&mut self, goal: u64) -> u64 {
        #[cfg(not(test))]
        if self.goal_type(goal) == crate::unit_ids::EEUnitGoalKind::kGoalAttackUnit as u8 {
            crate::combat::goal_attack::attack_of_for(self.action_owner(), goal).target
        } else {
            0
        }
        #[cfg(test)]
        panic!("unexpected attack target query for {goal}")
    }
    fn heal_target(&self, goal: u64) -> u64 {
        #[cfg(not(test))]
        return crate::combat::goal_heal::heal_target_for(self.action_owner(), goal);
        #[cfg(test)]
        panic!("unexpected heal target query for {goal}")
    }

    fn update_horse_breath(&mut self, unit: u64, state: u32) {
        #[cfg(not(test))]
        {
            let model = crate::units::host_fwd::unit_model_state(self.action_owner(), unit);
            if model
                .assets
                .graphics
                .part(
                    model.handle,
                    state as u8 as usize,
                    crate::geom::graphic::Tags::Kind(crate::units::uc_anim::TAGS_HORSE_BREATH),
                )
                .tag_count
                .is_none()
                || !self.cold_enough_for_breath(unit, &model.assets.environment)
                || !self.seen_by_current(unit)
            {
                return;
            }
            let graphic_effect = model
                .assets
                .graphic_effects
                .get(crate::game_ids::EEGraphicEffectID::kGraphicEffectHorseBreathUnits as u32)
                as u64;
            self.emit_effect_at(EffectRequest {
                graphic_effect,
                place: EffectPlace::BetweenUnits { from: unit, to: unit },
            });
        }
        #[cfg(test)]
        panic!("unexpected horse breath {unit} {state}")
    }
    fn seen_by_current(&mut self, unit: u64) -> bool {
        #[cfg(not(test))]
        {
            crate::combat::cg_query::seen_by_current(self.action_owner(), unit)
        }
        #[cfg(test)]
        panic!("unexpected visibility query on unit {unit}");
    }
    fn sound_parameters(&mut self, UnitSound { class, unit, sound }: UnitSound) -> [f32; 3] {
        #[cfg(not(test))]
        {
            let mut params = [0.; 3];
            let [volume, pan, pitch] = &mut params;
            crate::units::uck_dispatch::game::sound_params(
                self.action_owner(),
                [class, unit, sound],
                &mut crate::units::uc_rest::SoundOuts { volume, pan, pitch },
            );
            params
        }
        #[cfg(test)]
        panic!("unexpected sound parameters for {class} {unit} {sound}");
    }
    fn can_reach_patient(&self, unit: u64, target: u64) -> bool {
        #[cfg(not(test))]
        {
            crate::combat::cg_query::heal_in_range_for(self.action_owner(), unit, target)
        }
        #[cfg(test)]
        panic!("unexpected range query on {unit} for {target}");
    }
}

#[cfg(not(test))]
impl UnitActionHost for game::SessionGame<'_> {}

/// `Heal(unit)`: the healer's path dropped; in range of its heal goal's target, the heal animation and the class's
/// heal effect (between the two or on the target, by the effect's kind), kept as the unit's heal effect.
pub fn heal<H: UnitActionHost + ?Sized>(h: &mut H, _class: u64, unit: u64) {
    let goal = h.current_goal(unit);
    let healing = goal != 0 && h.goal_type(goal) == crate::unit_ids::EEUnitGoalKind::kGoalHealUnit as u8;
    h.drop_unit_path(unit);
    if !healing || !h.can_reach_patient(unit, h.heal_target(goal)) {
        return;
    }
    h.play_animation(unit, 3);
    let Some((graphic_effect, kind)) = h.healing_graphic(unit) else { return };
    // Starting the animation can re-enter the simulation. Resolve the target again.
    let place = if HEAL_BETWEEN_KINDS.contains(&kind) {
        Some(EffectPlace::BetweenUnits { from: unit, to: h.heal_target(goal) })
    } else if HEAL_ON_TARGET_KINDS.contains(&kind) {
        Some(EffectPlace::Unit { unit: h.heal_target(goal), keeps_unit: false, tag_point: 0, goal_index: 0 })
    } else {
        None
    };
    let handle = if let Some(place) = place {
        let created = h.create_effect_at(EffectRequest { graphic_effect, place });
        if created.result != 0 {
            return;
        }
        created.handle
    } else {
        EffectHandle::NONE
    };
    if h.active_heal_effect(unit) != handle {
        h.edit_unit(unit, UnitEdit::HealEffect(handle.0));
    }
}

impl super::step::UnitStep<'_> {
    fn initialize_loadout(self, class: u64) {
        for edit in [UnitEdit::RememberMaxHitPoints, UnitEdit::Velocity(0.), UnitEdit::LoadoutFrom(class)] {
            edit.apply_in(self.world, self.handle);
        }
    }
}

/// Resolve maximum health and the resulting activation and selection in
/// one edit. The caller notifies the selected panel after this borrow.
fn restore_health_in(
    world: &mut crate::World,
    unit: u64,
) -> Option<std::sync::Arc<crate::world::game_hooks::SharedWorld>> {
    let maximum = crate::world::UnitView::from_world_handle(world, unit)?.stats()?.max_hit_points();
    super::eu_body::set_points_in(world, unit, maximum)
}

/// Allocating and publishing units must target the same session throughout placement.
pub trait TileSpawn: UcHost {
    fn spawn_on_tile(&mut self, class: u64, creator: Option<u64>, tile: [i32; 2], player: i32) -> u64;
}
pub trait PlacementHost: TileSpawn + UnitActionHost {
    fn spawn_at(&mut self, class: u64, creator: Option<u64>, m: [[f32; 4]; 4], player: i32) -> u64;
    fn place_death_class(&mut self, class: u64, unit: u64);
    #[cfg(not(test))]
    fn placement_owner(&self) -> &dyn crate::world::game_hooks::GameWorld;
    fn created(&mut self, class: u64, event: crate::units::uc_create::CreationEvent);
    fn allocate_unit(&mut self, class: u64, player: u64, placement: crate::units::uc_create::Placement) -> u64;
    fn placement_world(&mut self, class: u64, slot: usize) -> PlacementWorld;
    fn level_ground(&mut self, class: u64, map: u64, xy: [i32; 2], height: &mut f32);
    /// Return the dispatch class from before movement can trigger callbacks.
    fn move_unit_to(&mut self, unit: u64, xy: [i32; 2]) -> u64;
    /// Apply the transformation and let the movement code repair an off-map position.
    fn update_unit_tile(&mut self, unit: u64, matrix: &[[f32; 4]; 4]);
}
/// Class updates borrow the same session for physics, effects and camouflage.
pub trait TickHost: UnitActionHost {
    #[cfg(not(test))]
    fn fire_shot(&mut self, class: u64, unit: u64);
    #[cfg(test)]
    fn fire_shot(&mut self, class: u64, unit: u64) {
        panic!("unexpected shot for class {class} unit {unit}")
    }
    fn step_physics(&mut self, class: u64, unit: u64);
    fn advance_camouflage(&mut self, class: u64, unit: u64);
    fn advance_effects(&mut self, class: u64, unit: u64);
}

/// The timer and its linked parts share a tick. No animation or queue
/// callback can interleave with propagation of this single time value.
fn copy_rot_time(world: &mut crate::World, unit: u64, time: i32) {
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
    fn finish_building_tick(&mut self, unit: u64);
    #[cfg(test)]
    fn finish_building_tick(&mut self, unit: u64) {
        if self.unit_command(unit) == ACTION_UNIT_ROTTING {
            let time = self.advance_rot(unit);
            let mut linked = self.next_part(unit);
            while linked != 0 {
                self.edit_unit(linked, UnitEdit::RottingTime(time));
                linked = self.next_part(linked);
            }
        }
        self.continue_production(unit);
    }

    fn complete_research(&mut self, unit: u64) -> Option<u64>;
    #[cfg(not(test))]
    fn production_tick(&mut self, unit: u64) -> ProductionTick;
    #[cfg(test)]
    fn production_tick(&mut self, unit: u64) -> ProductionTick {
        if self.building_disabled(unit) && self.living(unit) {
            return ProductionTick::Disabled;
        }
        let time = self.production_time(unit);
        if time > 0 && self.living(unit) && !self.cinematic() {
            ProductionTick::Advance { time, tick: self.tick_ms(), instant: self.instant_build(unit) }
        } else {
            ProductionTick::Idle
        }
    }
    fn finish_production(&mut self, class: u64, unit: u64, made: u64) -> bool;
}

/// `UpdateBuilding(unit)` (EEUCBuilding::Update): production counted down (a finished unit produced, a finished
/// technology researched), the orbitals, camouflage, effects, the rotting parts, the production queue and the
/// garrison's healing.
pub fn update_building<H: BuildingHost + ?Sized>(h: &mut H, class: u64, unit: u64) {
    let production = h.production_tick(unit);
    if production == ProductionTick::Disabled {
        return;
    }
    if let ProductionTick::Advance { time, tick, instant } = production {
        let step = if tick == 0 { 1 } else { tick };
        let mut left = time.wrapping_sub(step);
        if instant && left >= 0 {
            left = -1;
        }
        if left <= 0 {
            left = 0;
            if let Some(made) = h.complete_research(unit) {
                if !h.is_land_building(made) && !h.finish_production(class, unit, made) {
                    left = 5000;
                }
            } else {
                h.stop_unit_effect(unit);
            }
        }
        h.edit_unit(unit, UnitEdit::ProductionTime(left));
    }
    h.advance_orbitals(unit);
    h.advance_camouflage(class, unit);
    h.advance_effects(class, unit);
    h.finish_building_tick(unit);
    crate::units::uc_anim::heal_garrison(h, class, unit);
}

/// `UpdateAnimal(unit)`: physics, effects, timers and animation; fires on attack frames and lets its carcass rot.
pub fn update_animal<H: TickHost + ?Sized>(h: &mut H, class: u64, unit: u64) {
    let (frame, physics) = UnitTick::remember(h, class, unit);
    if physics {
        h.step_physics(class, unit);
    }
    h.advance_effects(class, unit);
    h.advance_combat_timers(unit);
    let result = crate::units::uc_anim::animate(h, class, unit);
    refresh_sound(h, class, unit);
    match h.unit_command(unit) {
        ACTION_ATTACK_ENEMY_UNIT | ACTION_ATTACK_LOCATION | ACTION_WAIT_FOR_RELOAD => {
            crate::units::uc_anim::fire_on_attack_frame(h, class, unit, result, frame);
        }
        ACTION_RESOURCES_ROTTING => {
            h.decay_resources(unit);
        }
        ACTION_UNIT_ROTTING => {
            h.advance_rot(unit);
        }
        _ => {}
    }
}

/// `RefreshSound(unit)`: the volume, pan and pitch of the unit's animation sound every third tick (off-screen every
/// 21st), when the sound playing is its animation's.
pub fn refresh_sound<H: UnitActionHost + ?Sized>(h: &mut H, class: u64, unit: u64) {
    let Some((tick, id, audio)) = h.sound_schedule(unit) else {
        return;
    };
    if id % 3 != tick % 3 || (id % 21 != tick % 21 && !h.sound_in_view(unit)) {
        return;
    }
    let sample = h.playing_sample(&audio);
    if let Some(sound) =
        h.model_sounds(unit, None).into_iter().find(|&s| s != 0 && h.sample_id(&audio.catalog, s) == sample)
    {
        let params = h.sound_parameters(UnitSound { class, unit, sound });
        h.adjust_sound(unit, params);
    }
}

/// `CreateDeathUnit(unit)`: the class's death unit spawned on the unit's (or its container's) tile, launched at
/// that point (a ground attack from there, owned by the dying unit), with the muzzle flash.
#[allow(clippy::neg_cmp_op_on_partial_ord)] // the original's `!(z > 0)`: a NaN height is raised too
pub fn create_death_unit<H: TileSpawn + ?Sized>(h: &mut H, plan: DeathSpawn, unit: u64) {
    let DeathSpawn { class: spawn, owner, position: mut point, tile } = plan;
    if !(point[2] > 0.0) {
        point[2] = 0.3;
    }
    let created = if let Some(id) = owner {
        let new_unit = h.spawn_on_tile(spawn, None, tile, id as i32);
        h.complex_handle(new_unit)
    } else {
        0
    };
    let goal = h.ground_attack(point);
    h.edit_unit(created, UnitEdit::Velocity(0.));
    h.edit_unit(created, UnitEdit::OwnLauncher);
    h.set_projectile_owner(created, unit);
    h.edit_unit(created, UnitEdit::ProjectileStart(point));
    h.assign_unit_goal(created, goal);
    h.start_unit_action(created, ACTION_ADVANCE);
    h.unit_action_changed(created);
    if let Some(flash) = h.muzzle_flash(created) {
        let [x, y, z] = point;
        let at = ee_base::math::types::Ge3DPoint { x, y, z };
        h.emit_effect_at(EffectRequest { graphic_effect: flash, place: EffectPlace::Placed { at } });
    }
}

#[cfg(not(test))]
pub(crate) mod game {
    use super::*;

    use crate::units::eu_more::UnitRecords;
    pub(crate) struct SessionGame<'a> {
        pub(crate) records: crate::units::eu_more::OwnedGame<'a>,
        pub(crate) capture: crate::combat::cg_query::CaptureScope,
        pub(crate) tags: Vec<crate::geom::graphic::Tag>,
    }

    pub(crate) use SessionGame as Game;

    impl<'a> SessionGame<'a> {
        /// Resolve model and class from the same unit, then release World before
        /// taking the graphics lock or advancing a turret.
        pub(crate) fn update_turrets(&mut self, unit: u64) {
            let (model, class) = self.records.owner.inspect(|world| {
                let entry = world.units().get_by_handle(unit);
                let model = crate::units::host_fwd::UnitModel::linked(world, entry);
                let class =
                    entry.and_then(|u| world.class(u.unit.mUnitClass?)).map_or(0, crate::world::UnitClass::as_handle);
                (model, class)
            });
            if model.assets.graphics.turret_count(model.handle) != 0 {
                crate::units::uc_anim::turn_turrets(self, class, unit);
            }
        }

        pub(crate) fn for_owner(owner: &'a dyn crate::world::game_hooks::GameWorld) -> Self {
            Self {
                records: crate::units::eu_more::Game::for_owner(owner),
                capture: Default::default(),
                tags: Vec::new(),
            }
        }
    }

    impl TileSpawn for SessionGame<'_> {
        fn spawn_on_tile(&mut self, class: u64, creator: Option<u64>, tile: [i32; 2], player: i32) -> u64 {
            crate::units::uck_dispatch::game::create_unit(
                self.records.owner,
                class,
                creator.unwrap_or_default(),
                tile,
                player,
                false,
            ) as u64
        }
    }
    impl PlacementHost for SessionGame<'_> {
        fn spawn_at(&mut self, class: u64, creator: Option<u64>, m: [[f32; 4]; 4], player: i32) -> u64 {
            crate::units::uck_dispatch::game::create_unit_at(
                self.records.owner,
                class,
                creator.unwrap_or_default(),
                Some(m),
                i64::from(player),
                0,
            ) as u64
        }
        fn place_death_class(&mut self, class: u64, unit: u64) {
            if let Some((death, owner, tile)) = (crate::units::unit_queries::UnitQueries { class, unit })
                .inspect_target_for(self.records.owner, |target| target.dispatch()?.immediate())
            {
                crate::units::uck_dispatch::game::create_unit(self.records.owner, death, 0, tile, owner, false);
            }
        }
        fn placement_owner(&self) -> &dyn crate::world::game_hooks::GameWorld {
            self.records.owner
        }
        fn created(&mut self, class: u64, event: crate::units::uc_create::CreationEvent) {
            event.apply(self, class);
        }
        fn allocate_unit(&mut self, class: u64, player: u64, placement: crate::units::uc_create::Placement) -> u64 {
            use crate::units::uc_create::Placement;
            match placement {
                Placement::Tile(tile) => {
                    crate::units::eu_more::game::create_unit(self.placement_owner(), class, tile, player)
                }
                Placement::Complex { matrix, queues } => crate::units::u12a_small::game::cu_create_init(
                    self.placement_owner(),
                    class,
                    &matrix,
                    player,
                    queues,
                ),
            }
        }
        fn placement_world(&mut self, class: u64, slot: usize) -> PlacementWorld {
            use crate::units::player::PlayerQuery;
            self.records.records(|world| {
                let placement =
                    PlacementForClass(class).query_in(world, crate::units::player_units::Roster::Slot(slot));
                if !placement.land_building && placement.profile.handle != 0 && !world.shared.camera.free() {
                    crate::units::player_rest::media_check(
                        world,
                        placement.player,
                        placement.profile.unit_type as i32,
                        true,
                    );
                }
                placement
            })
        }
        fn level_ground(&mut self, class: u64, map: u64, xy: [i32; 2], height: &mut f32) {
            self.records.records(|world| {
                let mesh = if map == 0 {
                    crate::units::rec::MapSource::Published.select(world).map_or(0, |m| m.as_handle())
                } else {
                    map
                };
                crate::units::cls_level::level_ground(
                    world,
                    class,
                    mesh,
                    xy[0] as u32 as u64,
                    xy[1] as u32 as u64,
                    height,
                );
            });
        }
        fn move_unit_to(&mut self, unit: u64, xy: [i32; 2]) -> u64 {
            let to = (i64::from(xy[0]), i64::from(xy[1]));
            let (class, origin) = self.records.records(|world| {
                let class = crate::units::rec::unit_class_handle_in(world, unit);
                (class, crate::units::eu_body::begin_move(world, unit, to, true))
            });
            if let Some(origin) = origin {
                crate::units::eu_body::game::finish_move(self.placement_owner(), unit, origin, to);
            }
            class
        }
        fn update_unit_tile(&mut self, unit: u64, matrix: &[[f32; 4]; 4]) {
            crate::units::uu_body::game::update_tile(self.placement_owner(), unit, matrix);
        }
    }
    impl TickHost for SessionGame<'_> {
        fn fire_shot(&mut self, class: u64, unit: u64) {
            crate::units::ucn_noted::ee_units_ucn_fire_shot(self.records.owner, class, unit);
        }
        fn step_physics(&mut self, class: u64, unit: u64) {
            crate::units::pm::step_of_class_in(self.records.owner, class, unit);
        }
        fn advance_camouflage(&mut self, class: u64, unit: u64) {
            crate::units::cls_status_host::ee_units_st_camouflage_in(self.records.owner, class, unit);
        }
        fn advance_effects(&mut self, class: u64, unit: u64) {
            crate::units::uck_kinds::game::update_effects(self.records.owner, class, unit);
        }
    }

    impl BuildingHost for SessionGame<'_> {
        fn finish_building_tick(&mut self, unit: u64) {
            let resume = self.records.records(|world| {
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
            });
            if resume {
                crate::units::cu_body::start_production(
                    &mut crate::units::cu_body::game::Game::for_owner(self.records.owner),
                    unit,
                );
            }
        }

        fn complete_research(&mut self, unit: u64) -> Option<u64> {
            crate::units::tech_cases::complete_research_in(self.records.owner, unit)
        }
        fn production_tick(&mut self, unit: u64) -> ProductionTick {
            crate::units::rec::with_world_unit_in(self.records.owner, unit, |world, _, u| {
                ProductionTick::read(world, u)
            })
            .unwrap_or(ProductionTick::Idle)
        }
        fn finish_production(&mut self, class: u64, unit: u64, made: u64) -> bool {
            crate::units::uc_produce::produce_unit(self, class, unit, made, true)
        }
    }

    impl UcHost for SessionGame<'_> {
        fn map_records<T>(&mut self, read: impl FnOnce(&crate::World) -> T) -> T {
            self.records.owner.inspect(read)
        }
        fn class_by_type(&mut self, unit_type: u32) -> (u64, crate::units::uc_create::ClassProfile) {
            let profile = self
                .map_records(|w| {
                    crate::units::uc_create::ClassProfile::in_world(
                        w,
                        crate::units::rec::ClassRef::at(unit_type as usize)?,
                    )
                })
                .unwrap_or_default();
            (profile.handle, profile)
        }
        fn class_profile(&mut self, class: u64) -> crate::units::uc_create::ClassProfile {
            self.map_records(|w| crate::units::uc_create::ClassProfile::in_world(w, class)).unwrap_or_default()
        }

        fn advance_orbitals(&mut self, unit: u64) {
            crate::units::uc_rest::update_orbitals(self, unit)
        }
        fn advance_rot(&mut self, unit: u64) -> i32 {
            self.records.records(|world| crate::units::ucp_people::game::rotting_time(world, unit))
        }
        fn decay_resources(&mut self, unit: u64) {
            self.records.records(|world| crate::units::ucp_people::game::resources_rotting(world, unit))
        }
        fn advance_combat_timers(&mut self, unit: u64) {
            self.records.records(|world| crate::units::ucp_people::game::combat_timers(world, unit))
        }
        fn shot(&mut self, class: u64, unit: u64) -> crate::units::uc_create::Shot {
            self.records.records(|world| crate::units::step::UnitStep::for_tick(world, unit).shot(class))
        }
        fn special_shot(&mut self, unit: u64, flaming: bool) -> crate::units::uc_create::SpecialShot {
            self.records.records(|world| crate::units::step::UnitStep::for_tick(world, unit).special_shot(flaming))
        }
        fn regeneration_input(
            &mut self,
            unit: u64,
            garrison: bool,
        ) -> Option<(crate::combat::EeCombatRegenerateIn, FormulaTrace)> {
            self.records.records(|world| {
                let step = crate::units::step::UnitStep::for_tick(world, unit);
                let world = crate::world::WorldView::from_world(step.world);
                if world.as_ref().is_some_and(|v| v.in_cinematic()) {
                    return None;
                }
                let tick_ms = world.map(|v| v.tick_ms() as i32);
                let trace = FormulaTrace::for_session(&step.world.shared);
                let interval = step.world.data.rules.combat.regeneration_interval;
                let mut input = step.regeneration(garrison, tick_ms)?;
                input.interval = interval;
                Some((input, trace))
            })
        }
        fn healing_input(&mut self, scan: &mut GarrisonScan) -> Option<(u64, crate::combat::EeCombatHealIn)> {
            self.records.records(|world| scan.next_in(world, scan.carrier))
        }
        fn cold_enough_for_breath(&mut self, unit: u64, environment: &crate::world::environment::Environment) -> bool {
            use crate::units::uc_anim::BreathWeather;
            let weather = self.records.records(|world| {
                let step = crate::units::step::UnitStep::for_tick(world, unit);
                let time = crate::world::WorldView::from_world(step.world).map_or(0.0, |w| w.fields().get().mTimeOfDay);
                step.breath_weather(time)
            });
            match weather {
                BreathWeather::Cold => true,
                BreathWeather::CheckStorm(tile) => environment.in_snow(tile),
                BreathWeather::MissingUnit => false,
            }
        }
        fn goal_type(&mut self, goal: u64) -> u8 {
            self.records.records(|world| crate::units::goal_obj::goal_kind_at_in(world, goal as usize))
        }
        fn queued_goal_at(&mut self, unit: u64, (queue, index): (usize, usize)) -> Option<u64> {
            self.records
                .records(|world| crate::units::goals::with_queue_in(world, unit, queue, |q| q.goal(index)).flatten())
        }
        fn action_owner(&self) -> &dyn crate::world::game_hooks::GameWorld {
            self.records.owner
        }

        fn world_position(&mut self, unit: u64) -> [f32; 3] {
            self.records.records(|world| crate::units::unit_geom::position_of_in(world, unit))
        }
        fn advance_trail(&mut self, unit: u64) -> bool {
            self.records.records(|world| {
                let Some(id) = world.units().id_of_handle(unit) else { return false };
                let time = world.units().get(id).unwrap().complex.mTrailEffectTimer;
                if time <= 0 {
                    return false;
                }
                let step = world.shared.clock.snapshot().map_or(0, |p| p.mTickTimeMs);
                world.units_mut().get_mut(id).unwrap().complex.mTrailEffectTimer = trail_remaining(time, step);
                true
            })
        }

        fn edit_unit(&mut self, unit: u64, edit: UnitEdit) {
            EditTarget::Direct(unit).edit(&mut self.records, edit);
        }

        fn ripple_points(&mut self, unit: u64) -> usize {
            let model = crate::units::host_fwd::unit_model_state(
                self.session_owner().expect("unit model requires the tick session"),
                unit,
            );
            let part = model.assets.graphics.part(
                model.handle,
                model.animation as u8 as usize,
                crate::geom::graphic::Tags::Kind(0x22),
            );
            self.tags = part.points;
            part.tag_count.map_or(0, |_| self.tags.len())
        }
        fn ripple_offset(&mut self, unit: u64, index: usize) -> ee_base::math::types::Ge3DPoint {
            self.tag_chain_at(unit, index).map(|point| point.offset()).unwrap_or_default()
        }
        fn armed_tick(&mut self, class: u64, unit: u64) -> Option<(UnitTick, bool)> {
            self.records.records(|world| {
                let t = UnitTick::read(world.units().get_by_handle(unit)?);
                Some((t, t.physics(world, class)))
            })
        }
        fn remember_tick(&mut self, class: u64, unit: u64) -> Option<(u32, bool)> {
            self.records.records(|world| crate::units::step::UnitStep::for_tick(world, unit).remember_frame(class))
        }

        fn snapshot_units(&mut self, tile: u64) -> Vec<u64> {
            self.map_records(|world| {
                crate::units::host_fwd::active_tile_in(world, tile).map(crate::world::Tile::unit_snapshot)
            })
            .unwrap_or_default()
        }
    }
}

#[cfg(test)]
#[path = "uc_body_tests.rs"]
mod tests;

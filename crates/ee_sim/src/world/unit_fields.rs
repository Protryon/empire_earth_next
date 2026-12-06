//! The unit classes' plain members as Rust records the C++ classes derive from (R5b.4, the twenty-sixth round):
//! `class RTSUnit : public UReferenceCounter, public EeUnitsRtsUnitFields` (ee/RTSUnit.h), `class EEUnit : public
//! RTSUnit, public EeUnitsUnitFields` and `class EEComplexUnit : public EEUnit, public EeUnitsComplexUnitFields`
//! (ee/EEUnit.h), as `EEPlayer` derives from [`crate::world::player_fields::EeUnitsPlayerSaved`]. The fields keep their C++
//! names, types (`c_long`/`c_ulong` are the C++ `long`/`unsigned long` on every data model) and order, so no reader
//! changed; `RTSUnit` stays the first base at offset 0 of every unit object.
//!
//! The unit store (ee_sim::units::store) and the views (view.rs) read these records directly: a store record holds the addresses of its object's
//! records ([`crate::units::store::EeUnitRecord`]'s `rts_fields`, `unit_fields`, `complex_fields`) and every read of the
//! store refreshes the mirrored values from them ([`crate::units::store::refresh`]), where the C++ used to report each
//! write through a holder.
//!
//! The records' `bool`s are read by the store as bytes (a byte other than 0 or 1, as a hand-edited save can leave
//! through `FSFile::Read(bool&)`, is a valid C++ `bool` read but not a valid Rust one).

#![allow(non_snake_case)]

use ee_base::math::types::{Ge3DPoint, GeColor, GeOrientation, U2DPointFloat};

use crate::units::obj_fields::EeCxxPlayer;

/// `RTSUnit`'s plain members (ee/RTSUnit.h; RTSUnit.cpp's `Reset` sets them). Units round 15: the links, tile, owner,
/// object kind and store flag joined the record (before them the C++ members of `RTSUnit`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EeUnitsRtsUnitFields {
    /// +0x08 the unit's link in the world's tile chain (0: not a valid target; the unit calamities' Virtual4C)
    pub mTileNode: *mut EeCxxRtsUnitLink,
    /// +0x0c the owner's next unit (`EEPlayer::mFirstUnit`), +0x10 the previous one
    pub mNext: *mut EeCxxRtsUnit,
    pub mPrevious: *mut EeCxxRtsUnit,
    /// +0x14 its tile (0: not selectable by the hot keys)
    pub mTile: *mut EeCxxRtsTile,
    /// +0x18 its owner
    pub mPlayer: *mut EeCxxPlayer,
    /// the unit's tile (-10000: off the map)
    pub mTileX: i32,
    pub mTileY: i32,
    /// the unit's id (0xffffffff: none; the owner in its top byte)
    pub mUnitID: u32,
    /// saved
    pub mIsQueuedForDelete: bool,
    /// saved as false; Load clears it
    pub mIsEditorSelected: bool,
    /// true after the constructor
    pub mIsNodeFreed: bool,
    /// named by the asserts "this->mIsValid == true"
    pub mIsValid: bool,
    /// New (port): RTSUnit 0, EEUnit 1, EEComplexUnit 2 (ee/EEUnitKind.h; ee_sim::units::kinds' `EE_OBJECT_*`)
    pub mObjectKind: EeUnitsObjectKind,
    /// New (port): its record is in the unit store (ee/EEUnitStore.h)
    pub mInUnitStore: bool,
}

/// A unit object's class as data: each constructor sets its class's value first thing and each destructor its own on entry.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeUnitsObjectKind {
    pub mValue: u8,
}

impl Default for EeUnitsRtsUnitFields {
    fn default() -> Self {
        Self {
            mTileNode: std::ptr::null_mut(),
            mNext: std::ptr::null_mut(),
            mPrevious: std::ptr::null_mut(),
            mTile: std::ptr::null_mut(),
            mPlayer: std::ptr::null_mut(),
            mTileX: 0,
            mTileY: 0,
            mUnitID: 0,
            mIsQueuedForDelete: false,
            mIsEditorSelected: false,
            mIsNodeFreed: false,
            mIsValid: false,
            mObjectKind: EeUnitsObjectKind { mValue: 0 },
            mInUnitStore: false,
        }
    }
}

// SAFETY: the pointers are the C++ object's members, read and written only on the thread that owns the object
unsafe impl Send for EeUnitsRtsUnitFields {}

/// `EEUnit`'s plain members (ee/EEUnit.h), then its class, complex unit and stats pointers (units round 10).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EeUnitsUnitFields {
    /// saved
    pub mResourceType: u32,
    /// > 0: alive (a load holds the saved fraction's float bits here until `FinishLoad`)
    pub mHitPoints: i32,
    /// what a resource has left (saved)
    pub mResourceAmount: i32,
    /// 0x10: `MoveTo` moved it; 0x20 and the low 2 bits: `UpdateHidden`
    pub mHiddenFlags: u8,
    /// +0x2c (the unit store reads it: EEUnitStore.h)
    pub mUnitClass: *mut EeCxxUnitClass,
    /// +0x30: the complex unit this unit belongs to (the calamities read its hit points, transformation and goals
    /// through it); the unit store reads it
    pub mComplexUnit: *mut EeCxxComplexUnit,
    /// +0x34 (provisional name)
    pub mStats: *mut EeCxxUnitClassUpgrade,
}

/// `EEComplexUnit`'s plain members (ee/EEUnit.h), pointer members, collision tile, effect handles, points, orientations,
/// color, patrol group, and owned arrays.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EeUnitsComplexUnitFields {
    pub mHeight: f32,
    pub mInitialContactHeading: f32,
    pub mOpacity: f32,
    pub mF21C: f32,
    pub mF220: f32,
    pub mLaunchYaw: f32,
    pub mOpenFraction: f32,
    pub mHealSearchTimer: f32,
    pub mPushVelocityX: f32,
    pub mPushVelocityY: f32,
    pub mVelocity: f32,
    pub mAnimationFraction: f32,
    pub mGrowth: f32,
    pub mCollisionRadius: f32,
    pub mCollisionResolutionCount: f32,
    pub mF24C: f32,
    pub mSight: f32,
    pub mCalamityFlags: u32,
    /// unsigned: AIStep compares it with the game time unsigned
    pub mNextTriggerTime: u32,
    pub mCurrentResearch: i32,
    pub mAnimation: u32,
    pub mCurrentPhysicsAction: u32,
    pub mCurrentPhysicsOrder: u32,
    pub mFacing: u32,
    pub mGateDirection: u32,
    pub mNumBuilders: i32,
    pub mCrewHitPoints: i32,
    pub mProductionTime: i32,
    pub mTrailEffectTimer: i32,
    /// a load holds the saved fraction's float bits here until `FinishLoad`
    pub mGarrisonCount: i32,
    pub mGarrisonPopulation: i32,
    /// a load holds the saved fraction's float bits here until `FinishLoad`
    pub mFlightTime: i32,
    pub mRegenerationTimer: i32,
    pub mExitingUnitID: i32,
    pub mFormationSlot: u32,
    /// a load holds the saved fraction's float bits here until `FinishLoad`
    pub mLastHitPoints: i32,
    pub mReloadTimer: i32,
    pub mCargoRoom: i32,
    pub mRottingAwayTime: i32,
    pub mTargetSearchTimer: i32,
    pub mNumAreaEffects: u32,
    pub mWakeTimer: i32,
    pub mWorkTimer: i32,
    pub mPositiveMorale: i32,
    pub mNegativeMorale: i32,
    pub mPowerRegenTimer: i32,
    /// a load holds the saved fraction's float bits here until `FinishLoad`
    pub mPower: i32,
    pub mNumPathRequests: i32,
    pub mIsCollidable: i32,
    pub mFormationRank: i32,
    pub mWaterState: i32,
    pub mAmmunition: u32,
    pub mWeaponTagPoint: u32,
    pub mNumOrbitals: u32,
    pub mNumWheels: u32,
    pub mNumTurretAngles: i32,
    pub mU2FC: u32,
    pub mAnimationTime: u32,
    pub mConversionStartTime: u32,
    pub mTimesUpdated: u32,
    pub mNextFrame: i32,
    pub mGrazeTime: u32,
    pub mGrowTime: u32,
    pub mNumAttackers: u32,
    /// the cloak's timer (the cloaking calamity sets it)
    pub mCloaked: u32,
    /// a game time (compared unsigned)
    pub mPushImmuneUntil: u32,
    pub mCamouflageTimer: u32,
    pub mU32C: u32,
    pub mAIState: i32,
    pub mL334: i32,
    pub mL338: i32,
    pub mCollisionState: u16,
    pub mExperience: u16,
    pub mIsDeletable: bool,
    pub mIsCommandable: bool,
    pub mIsClearanceGranted: bool,
    pub mIsAnimationPaused: bool,
    pub mIsPaidFor: bool,
    pub mIsCloakable: bool,
    pub mIsCloaked: bool,
    pub mIsDisabled: bool,
    pub mIsLocked: bool,
    pub mIsTinted: bool,
    pub mIsPathDone: bool,
    pub mHasArrived: bool,
    pub mIsBuilt: bool,
    pub mIsDetachedFromAI: bool,
    pub mIsFiringHigh: bool,
    pub mB34F: bool,
    pub mIsRegrowing: bool,
    pub mIsFoundation: bool,
    pub mCanBeHidden: bool,
    pub mIsCitizen: bool,
    pub mIsPacked: bool,
    pub mIsSpecialAttack: bool,
    /// untouched by the constructor and Load/Save
    pub mU356: u16,
    pub mDisabledReason: u32,
    pub mPlanetID: u16,
    pub mU35E: u16,
    pub mRoll: f32,
    /// port: a human shift-queued a build or repair (EEMBuildUnit, EEMRepairUnit)
    pub mHasShiftQueuedBuild: bool,
    /// +0x1b8 (+0x1b8..+0x20c: zeroed by 0x1fac37; mAreaEffectTemplate0 copies of the model's orbitals:
    /// Virtual64/Virtual30)
    pub mOrbitals: *mut *mut EeCxxOrbital,
    /// +0x1bc (mAreaEffectTemplate1 copies of the model's wheels: Virtual64/Virtual30)
    pub mWheels: *mut *mut EeCxxWheel,
    /// +0x1c0 provisional name (drop object: the dropped class)
    pub mLauncherClass: *mut EeCxxUnitClass,
    /// +0x1c8 provisional name (0x5e407 and the teleport calamity call into it; the unit store reads it)
    pub mActiveGroup: *mut EeCxxActiveGroup,
    /// +0x1cc: the unit carrying this one (non-zero: not selectable by the aircraft hot key; the fire and plague
    /// functors walk the chain to the outermost carrier)
    pub mPreviousPart: *mut EeCxxComplexUnit,
    /// +0x1d0 the next unit of a linked group (EEDoppelgangerManager 0x20278c walks it)
    pub mNextPart: *mut EeCxxComplexUnit,
    /// +0x1d4
    pub mHomeBase: *mut EeCxxComplexUnit,
    /// +0x1d8 provisional name (aircraft in an airport: its position is the holder's; the unit store reads it)
    pub mContainer: *mut EeCxxComplexUnit,
    /// +0x1dc (released by Virtual04)
    pub mLastAttacker: *mut EeCxxComplexUnit,
    /// +0x1e0 provisional name (SetOwner; referenced)
    pub mOwner: *mut EeCxxComplexUnit,
    /// +0x1e4 (Virtual04: mRegeneration->ReleaseHeld(this))
    pub mHolder: *mut EeCxxComplexUnit,
    /// +0x1e8 the unit's current script action (ee/EEUnitAction.h; the unit store reads it)
    pub mCommand: *mut EeCxxUnitAction,
    /// +0x1ec: a goal (EECPASGUHero::CheckCondition tests its mKind == 0xb; EECPASGUProphet::CanStillCast casts it
    /// to EEUnitGoal)
    pub mActiveGoal: *mut EeCxxUnitGoal,
    /// +0x1f0: the unit's goal (EEMAddPatrolPoint casts it to EEUGPatrol; mKind 0xb: not to be cloaked); the unit
    /// store reads it
    pub mGoalState: *mut EeCxxUnitGoal,
    /// +0x1f4
    pub mLastResource: *mut EeCxxRtsUnit,
    /// +0x1f8 (SetGatheredResource: referenced, its +0x2b tested)
    pub mGatheredResource: *mut EeCxxUnit,
    /// +0x1fc (a unit: the mining building tests its +0x2b/+0x40; provisional name)
    pub mMine: *mut EeCxxUnit,
    /// +0x200 the unit's herd (EEHerd AddUnit 0xa1b45 sets it, RemoveUnit 0xa3749 clears it; the unit store reads
    /// it)
    pub mHerd: *mut EeCxxHerd,
    /// +0x204 (ResizeTurretAngles: delete[], new float[n] zeroed)
    pub mTurretAngles: *mut f32,
    /// +0x208 the unit's behaviour (EEUnitAI 0x22d9b5 reads its mB09; EEUIFMGMainGroup compares it with
    /// EEUnitBehavior::sTable[i])
    pub mBehavior: *mut EeCxxUnitBehavior,
    /// +0x20c
    pub mBlockingUnit: *mut EeCxxRtsUnit,
    /// +0x25c
    pub mSound: *mut EeCxxSoundInstance,
    /// the tile of the last collision (-10000: none; units round 12, with the handles below)
    pub mCollisionTile: EeUnitsTilePoint,
    /// saved; -1: none (`ReleaseConversionEffect`)
    pub mConversionEffect: EeUnitsEffectHandle,
    /// saved; -1: none (`ReleaseHealEffect`)
    pub mHealEffect: EeUnitsEffectHandle,
    /// the fire functor's effect on the unit (saved; 0: none)
    pub mFireEffect: EeUnitsEffectHandle,
    // ---- units round 17: the math members, declared in the records header with their C++ classes
    /// +0x0dc (Set2DPosition; the teleport floors it; saved; -10000: none)
    pub mU0DC: U2DPointFloat,
    /// +0x10c provisional name (SetPosition; saved)
    pub mProjectileStart: Ge3DPoint,
    /// +0x118 (three fldz; not saved)
    pub mInitialContactLocation: Ge3DPoint,
    /// +0x124 (saved)
    pub mLastMapPosition: Ge3DPoint,
    /// +0x17c (saved)
    pub mAngularVelocity: GeOrientation,
    /// +0x188 (saved)
    pub mOrientation: GeOrientation,
    /// +0x1ac (1, 1, 1; saved)
    pub mColor: GeColor,
    /// +0x1c4 (referenced; ee/EEPPatrolGroup.h names the type `EEPPatrolGroup`)
    pub mPatrolGroup: *mut crate::units::patrol_group::EeUnitsPatrolGroup,
    // ---- units round 18: the containers, Rust-owned arrays (were `std::vector`s and `std::deque`s; unit_arrays.rs
    // grows, erases and frees them; the constructor zeroes them, the destructor frees them)
    /// +0x06c the cargo
    pub mCargo: EeUnitsComplexUnitArray,
    /// +0x048 the production queue
    pub mBuildQueue: EeUnitsProductionArray,
    /// +0x0b4
    pub mHeldUnits: EeUnitsComplexUnitArray,
    /// +0x0cc the script's unit variables (3 when made)
    pub mUnitVariables: EeUnitsLongArray,
    /// +0x194 the tiles the path is bounded to
    pub mBoundedPathTiles: EeUnitsTileArray,
    /// +0x058 the citizen's build targets (was a `std::deque<EEUnit*>`: pushed at either end, popped at the front)
    pub mCitizenBuildQueue: EeUnitsUnitArray,
    /// +0x0a0 the attackers the unit ignores (`IgnoreTarget`; was a `std::deque`: the newest first)
    pub mIgnoredTargets: EeUnitsIgnoredArray,
    // ---- player/tech round 8: the area-effect lists (were `EEUnitAreaEffectList` members at +0x0e4, +0x0f8)
    /// the unit's own area effects (ee_game area_effect_store.rs owns the array; freed by `~EEComplexUnit`)
    pub mAreaEffects: crate::tech::area_effect::EeAreaEffectList,
    /// the effects acting on the unit (likewise)
    pub mAffectingAreaEffects: crate::tech::area_effect::EeAreaEffectList,
}

/// A tile as two C++ `long`s (`EEComplexUnit::mCollisionTile`; the layout of a `U2DPoint<long>`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeUnitsTilePoint {
    pub mX: i32,
    pub mY: i32,
}

/// An effect's handle (units round 12: the C++ `EEEffectHandle`, rust/cbindgen.toml's rename; ee/EEEffect.h has its
/// comparisons and the "no effect" constant). A struct, not an integer: the original compares and copies it through
/// memory.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeUnitsEffectHandle {
    pub mValue: u32,
}

/// `EEComplexUnit::mBuildQueue`'s element (units round 11: the C++ `EEProductionEntry`, rust/cbindgen.toml's rename): a
/// queued research or production order, its technology and its player flag (0x1f5f97 pushes the pair). The layout's
/// build entry stride and offsets are derived from it (layout.rs).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeUnitsProductionEntry {
    pub mTechnology: i32,
    pub mFlag: i32,
}

/// `EEComplexUnit::mIgnoredTargets`' element (units round 11: the C++ `EEComplexUnitAttacker`, rust/cbindgen.toml's
/// rename): an attacker the unit ignores until a game time. All zero when made (`push_front(EEComplexUnitAttacker())`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeUnitsIgnoredTarget {
    /// the attacked unit's tile
    pub mTileX: i32,
    pub mTileY: i32,
    /// the attacker's tile
    pub mFromX: i32,
    pub mFromY: i32,
    pub mUnitID: u32,
    /// the game time the entry runs out (the tick's time plus 30000)
    pub mTime: u32,
}

/// A Rust-owned array of `EEComplexUnit*` (units round 18: `mCargo`, `mHeldUnits`; were `std::vector`s): `mCount`
/// elements at `mData` (NULL while nothing was allocated), room for `mCapacity` (world unit_arrays.rs).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EeUnitsComplexUnitArray {
    pub mData: *mut *mut EeCxxComplexUnit,
    pub mCount: usize,
    pub mCapacity: usize,
}

/// A Rust-owned array of `EEProductionEntry` (units round 18: `mBuildQueue`; was a `std::vector`), as
/// [`EeUnitsComplexUnitArray`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EeUnitsProductionArray {
    pub mData: *mut EeUnitsProductionEntry,
    pub mCount: usize,
    pub mCapacity: usize,
}

/// A Rust-owned array of `long`s (units round 18: `mUnitVariables`; was a `std::vector`), as
/// [`EeUnitsComplexUnitArray`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EeUnitsLongArray {
    pub mData: *mut i32,
    pub mCount: usize,
    pub mCapacity: usize,
}

/// A Rust-owned array of tiles (units round 18: `mBoundedPathTiles`; was a `std::vector<U2DPoint<long> >`), as
/// [`EeUnitsComplexUnitArray`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EeUnitsTileArray {
    pub mData: *mut EeUnitsTilePoint,
    pub mCount: usize,
    pub mCapacity: usize,
}

/// A Rust-owned array of `EEUnit*` (units round 18: `mCitizenBuildQueue`; was a `std::deque`), as
/// [`EeUnitsComplexUnitArray`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EeUnitsUnitArray {
    pub mData: *mut *mut EeCxxUnit,
    pub mCount: usize,
    pub mCapacity: usize,
}

/// A Rust-owned array of `EEComplexUnitAttacker` (units round 18: `mIgnoredTargets`; was a `std::deque`), as
/// [`EeUnitsComplexUnitArray`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EeUnitsIgnoredArray {
    pub mData: *mut EeUnitsIgnoredTarget,
    pub mCount: usize,
    pub mCapacity: usize,
}

macro_rules! default_raw_array {
    ($($t:ty),+ $(,)?) => {
        $(
            impl Default for $t {
                fn default() -> Self {
                    Self { mData: std::ptr::null_mut(), mCount: 0, mCapacity: 0 }
                }
            }
        )+
    };
}

default_raw_array!(
    EeUnitsComplexUnitArray,
    EeUnitsProductionArray,
    EeUnitsLongArray,
    EeUnitsTileArray,
    EeUnitsUnitArray,
    EeUnitsIgnoredArray,
);

/// A `bool` member's byte, read without making a Rust `bool` of it (any non-zero byte is true, as C++ tests it).
///
/// # Safety
/// `field` must point to a readable byte.
pub(crate) unsafe fn bool_byte(field: *const bool) -> u8 {
    u8::from(std::ptr::read_volatile(field.cast::<u8>()) != 0)
}

impl Default for EeUnitsUnitFields {
    fn default() -> Self {
        Self {
            mResourceType: 0,
            mHitPoints: 0,
            mResourceAmount: 0,
            mHiddenFlags: 0,
            mUnitClass: std::ptr::null_mut(),
            mComplexUnit: std::ptr::null_mut(),
            mStats: std::ptr::null_mut(),
        }
    }
}

// SAFETY: the pointers are the C++ object's members, read and written only on the thread that owns the object
unsafe impl Send for EeUnitsUnitFields {}

impl Default for EeUnitsComplexUnitFields {
    fn default() -> Self {
        Self {
            mHeight: 0.0,
            mInitialContactHeading: 0.0,
            mOpacity: 0.0,
            mF21C: 0.0,
            mF220: 0.0,
            mLaunchYaw: 0.0,
            mOpenFraction: 0.0,
            mHealSearchTimer: 0.0,
            mPushVelocityX: 0.0,
            mPushVelocityY: 0.0,
            mVelocity: 0.0,
            mAnimationFraction: 0.0,
            mGrowth: 0.0,
            mCollisionRadius: 0.0,
            mCollisionResolutionCount: 0.0,
            mF24C: 0.0,
            mSight: 0.0,
            mCalamityFlags: 0,
            mNextTriggerTime: 0,
            mCurrentResearch: 0,
            mAnimation: 0,
            mCurrentPhysicsAction: 0,
            mCurrentPhysicsOrder: 0,
            mFacing: 0,
            mGateDirection: 0,
            mNumBuilders: 0,
            mCrewHitPoints: 0,
            mProductionTime: 0,
            mTrailEffectTimer: 0,
            mGarrisonCount: 0,
            mGarrisonPopulation: 0,
            mFlightTime: 0,
            mRegenerationTimer: 0,
            mExitingUnitID: 0,
            mFormationSlot: 0,
            mLastHitPoints: 0,
            mReloadTimer: 0,
            mCargoRoom: 0,
            mRottingAwayTime: 0,
            mTargetSearchTimer: 0,
            mNumAreaEffects: 0,
            mWakeTimer: 0,
            mWorkTimer: 0,
            mPositiveMorale: 0,
            mNegativeMorale: 0,
            mPowerRegenTimer: 0,
            mPower: 0,
            mNumPathRequests: 0,
            mIsCollidable: 0,
            mFormationRank: 0,
            mWaterState: 0,
            mAmmunition: 0,
            mWeaponTagPoint: 0,
            mNumOrbitals: 0,
            mNumWheels: 0,
            mNumTurretAngles: 0,
            mU2FC: 0,
            mAnimationTime: 0,
            mConversionStartTime: 0,
            mTimesUpdated: 0,
            mNextFrame: 0,
            mGrazeTime: 0,
            mGrowTime: 0,
            mNumAttackers: 0,
            mCloaked: 0,
            mPushImmuneUntil: 0,
            mCamouflageTimer: 0,
            mU32C: 0,
            mAIState: 0,
            mL334: 0,
            mL338: 0,
            mCollisionState: 0,
            mExperience: 0,
            mIsDeletable: false,
            mIsCommandable: false,
            mIsClearanceGranted: false,
            mIsAnimationPaused: false,
            mIsPaidFor: false,
            mIsCloakable: false,
            mIsCloaked: false,
            mIsDisabled: false,
            mIsLocked: false,
            mIsTinted: false,
            mIsPathDone: false,
            mHasArrived: false,
            mIsBuilt: false,
            mIsDetachedFromAI: false,
            mIsFiringHigh: false,
            mB34F: false,
            mIsRegrowing: false,
            mIsFoundation: false,
            mCanBeHidden: false,
            mIsCitizen: false,
            mIsPacked: false,
            mIsSpecialAttack: false,
            mU356: 0,
            mDisabledReason: 0,
            mPlanetID: 0,
            mU35E: 0,
            mRoll: 0.0,
            mHasShiftQueuedBuild: false,
            mOrbitals: std::ptr::null_mut(),
            mWheels: std::ptr::null_mut(),
            mLauncherClass: std::ptr::null_mut(),
            mActiveGroup: std::ptr::null_mut(),
            mPreviousPart: std::ptr::null_mut(),
            mNextPart: std::ptr::null_mut(),
            mHomeBase: std::ptr::null_mut(),
            mContainer: std::ptr::null_mut(),
            mLastAttacker: std::ptr::null_mut(),
            mOwner: std::ptr::null_mut(),
            mHolder: std::ptr::null_mut(),
            mCommand: std::ptr::null_mut(),
            mActiveGoal: std::ptr::null_mut(),
            mGoalState: std::ptr::null_mut(),
            mLastResource: std::ptr::null_mut(),
            mGatheredResource: std::ptr::null_mut(),
            mMine: std::ptr::null_mut(),
            mHerd: std::ptr::null_mut(),
            mTurretAngles: std::ptr::null_mut(),
            mBehavior: std::ptr::null_mut(),
            mBlockingUnit: std::ptr::null_mut(),
            mSound: std::ptr::null_mut(),
            mCollisionTile: EeUnitsTilePoint::default(),
            mConversionEffect: EeUnitsEffectHandle::default(),
            mHealEffect: EeUnitsEffectHandle::default(),
            mFireEffect: EeUnitsEffectHandle::default(),
            mU0DC: U2DPointFloat::default(),
            mProjectileStart: Ge3DPoint::default(),
            mInitialContactLocation: Ge3DPoint::default(),
            mLastMapPosition: Ge3DPoint::default(),
            mAngularVelocity: GeOrientation::default(),
            mOrientation: GeOrientation::default(),
            mColor: GeColor::default(),
            mPatrolGroup: std::ptr::null_mut(),
            mCargo: EeUnitsComplexUnitArray::default(),
            mBuildQueue: EeUnitsProductionArray::default(),
            mHeldUnits: EeUnitsComplexUnitArray::default(),
            mUnitVariables: EeUnitsLongArray::default(),
            mBoundedPathTiles: EeUnitsTileArray::default(),
            mCitizenBuildQueue: EeUnitsUnitArray::default(),
            mIgnoredTargets: EeUnitsIgnoredArray::default(),
            mAreaEffects: crate::tech::area_effect::EeAreaEffectList::default(),
            mAffectingAreaEffects: crate::tech::area_effect::EeAreaEffectList::default(),
        }
    }
}

// SAFETY: the pointers are the C++ object's members, read and written only on the thread that owns the object
unsafe impl Send for EeUnitsComplexUnitFields {}

/// The C++ classes the records' pointer members point to: opaque to Rust, written `class X` in the generated
/// header (rust/cbindgen.toml's renames; they are excluded, so no `struct X;` is emitted: MSVC's mangling follows
/// the tag of a class's last declaration).
pub struct EeCxxUnitClass {
    _opaque: [u8; 0],
}
pub struct EeCxxComplexUnit {
    _opaque: [u8; 0],
}
pub struct EeCxxUnitClassUpgrade {
    _opaque: [u8; 0],
}
pub struct EeCxxOrbital {
    _opaque: [u8; 0],
}
pub struct EeCxxWheel {
    _opaque: [u8; 0],
}
pub struct EeCxxActiveGroup {
    _opaque: [u8; 0],
}
pub struct EeCxxUnitAction {
    _opaque: [u8; 0],
}
pub struct EeCxxUnitGoal {
    _opaque: [u8; 0],
}
pub struct EeCxxRtsUnit {
    _opaque: [u8; 0],
}
pub struct EeCxxRtsUnitLink {
    _opaque: [u8; 0],
}
pub struct EeCxxRtsTile {
    _opaque: [u8; 0],
}
/// A tile's unit list node (`struct EETUnitList`, ee/EEMap.h's `RTSTileUnitNode`; C++ only).
pub struct EeCxxTileUnitNode {
    _opaque: [u8; 0],
}
pub struct EeCxxUnit {
    _opaque: [u8; 0],
}
pub struct EeCxxHerd {
    _opaque: [u8; 0],
}
pub struct EeCxxUnitBehavior {
    _opaque: [u8; 0],
}
pub struct EeCxxSoundInstance {
    _opaque: [u8; 0],
}
/// the player record's (ee_sim units player_objects.rs)
pub struct EeCxxGroup {
    _opaque: [u8; 0],
}
pub struct EeCxxSelectedGroup {
    _opaque: [u8; 0],
}
pub struct EeCxxComputerPlayer {
    _opaque: [u8; 0],
}
pub struct EeCxxUnitSet {
    _opaque: [u8; 0],
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bool_member_reads_as_a_byte() {
        let mut bytes = [0u8, 1, 2, 0xff];
        let p = bytes.as_mut_ptr().cast::<bool>();
        // SAFETY: four readable bytes
        let read: Vec<u8> = (0..4).map(|i| unsafe { bool_byte(p.add(i)) }).collect();
        assert_eq!(read, [0, 1, 1, 1]);
    }

    #[test]
    fn the_pointer_members_default_to_null() {
        let (u, c) = (EeUnitsUnitFields::default(), EeUnitsComplexUnitFields::default());
        assert!(u.mUnitClass.is_null() && u.mStats.is_null() && c.mOwner.is_null() && c.mSound.is_null());
    }
}

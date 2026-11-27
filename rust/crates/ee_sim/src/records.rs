//! The game core's data records (the data records pass, census/PLAN.md): the plain members of the game's C++
//! classes as `#[repr(C)]` records the classes derive from, emitted by cbindgen into `rust/sim/records.h` (a header
//! of records only: no functions, so a class header includes it without depending on the FFI). C++ keeps reading
//! the members by name; Rust reads them typed, through the record's address (the world layout's `rts_world_fields`
//! and `world_fields` offsets for the world).
//!
//! - [`EeRtsWorldFields`]: `RTSWorld`'s plain members (its first base, after the vtable pointer);
//! - [`EeWorldFields`]: `EEWorld`'s plain members (its second base, after `RTSWorld`); the game options, the voting,
//!   the camera control and the `GE` math members stay C++ members of the class;
//! - [`EeGameStateFields`]: `EEGameState`'s plain members (its second base, after `TSLockable`); the options, the map
//!   centre, the checksum and the file spec stay C++ members.

#![allow(non_snake_case)]

use core::ffi::{c_long, c_ulong};

/// `class EEPlayer` (a world's player; C++ only).
#[repr(C)]
pub struct EeCxxWorldPlayer {
    _opaque: [u8; 0],
}
/// `class EEMap` (the world's map; C++ only).
#[repr(C)]
pub struct EeCxxMap {
    _opaque: [u8; 0],
}
/// `class TSReadWriteLock` (the world's lock).
#[repr(C)]
pub struct EeCxxReadWriteLock {
    _opaque: [u8; 0],
}
/// `class TSCriticalSection` (the ghost units' lock).
#[repr(C)]
pub struct EeCxxCriticalSection {
    _opaque: [u8; 0],
}
/// `class EEEffectManager`.
#[repr(C)]
pub struct EeCxxEffectManager {
    _opaque: [u8; 0],
}
/// `class EEInfluenceTable`.
#[repr(C)]
pub struct EeCxxInfluenceTable {
    _opaque: [u8; 0],
}
/// `class EEScenarioManager`.
#[repr(C)]
pub struct EeCxxScenarioManager {
    _opaque: [u8; 0],
}
/// `class EEEnvironmentManager`.
#[repr(C)]
pub struct EeCxxEnvironmentManager {
    _opaque: [u8; 0],
}
/// `class FSPersistent` (the calamity helper).
#[repr(C)]
pub struct EeCxxPersistent {
    _opaque: [u8; 0],
}

/// `RTSWorld`'s plain members, their C++ names and types (ee/RTSWorld.h; was +0x74..+0xd8 of the original).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct EeRtsWorldFields {
    /// the players by index (`mNumPlayers` used; the rest 0)
    pub mPlayers: [*mut EeCxxWorldPlayer; 17],
    /// made by the constructor (`CreateReadWriteLock`)
    pub mLock: *mut EeCxxReadWriteLock,
    /// deleted through its vtable by the destructor
    pub mMap: *mut EeCxxMap,
    /// 1.0 (EEPWorldHelper's "TheGameSpeed")
    pub mGameSpeed: f32,
    pub mCameraYaw: f32,
    pub mCameraPitch: f32,
    pub mNumPlayers: c_ulong,
    /// 800 (EEPWorldHelper's "ThePopulationLimit")
    pub mPopulationLimit: c_long,
    /// the limit split among the active players (`UpdatePlayerPopulationLimit`)
    pub mPlayerPopulationLimit: c_long,
}

/// `EEWorld`'s plain members, their C++ names and types, in the class's order (ee/EEWorld.h; the original's
/// +0xb18..+0xba5 but the voting).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct EeWorldFields {
    /// `CreateCriticalSection` in the constructor
    pub mGhostUnitsLock: *mut EeCxxCriticalSection,
    /// what ee/EEEffectManager.h calls gEffectManager
    pub mEffectManager: *mut EeCxxEffectManager,
    pub mInfluenceTable: *mut EeCxxInfluenceTable,
    /// "The Scenario Manager"
    pub mScenarioManager: *mut EeCxxScenarioManager,
    pub mEnvironmentManager: *mut EeCxxEnvironmentManager,
    /// deleted through slot +0x10; its +0xc is the contagion manager
    pub mCalamityHelper: *mut EeCxxPersistent,
    /// all 1
    pub mUB30: [c_long; 10],
    /// 2
    pub mUB58: c_long,
    /// "HerdIDCounter"
    pub mHerdIDCounter: u16,
    /// "TownIDCounter"
    pub mTownIDCounter: c_long,
    pub mSavedGameSpeed: f32,
    /// "TheTimeOfDay"
    pub mTimeOfDay: f32,
    pub mWindYaw: f32,
    /// 15
    pub mCollisionDetectionFlags: c_long,
    pub mUB80: c_long,
    /// the local player's index
    pub mCurrentPlayer: c_long,
    /// "TheNumberOfWondersToWin" (1)
    pub mNumberOfWondersToWin: c_ulong,
    /// 3
    pub mMaxPlayers: c_long,
    pub mStartTime: c_long,
    pub mLagStatus: u16,
    /// "TheVictoryEnabled"
    pub mVictoryEnabled: bool,
    pub mGameScreenActive: bool,
    pub mLoadingSavedGame: bool,
    pub mClearing: bool,
    /// "TheCheatCodesAllowed"
    pub mCheatsEnabled: bool,
    /// "TheUnitImprovementsAllowed" (true)
    pub mUnitImprovementsAllowed: bool,
    pub mShowCollisionSpheres: bool,
    /// true
    pub mBB9D: bool,
    pub mExecutingLocalSelection: bool,
    /// "TheTeamsLocked"
    pub mTeamsLocked: bool,
    /// the wheel/hot-key zoom skip the camera-mode reset
    pub mInCinematic: bool,
    pub mMediaLoaded: bool,
    pub mUserPaused: bool,
    pub mLoadingPlayerMedia: bool,
    /// "UsingCarbon"
    pub mUsingCarbon: bool,
}

/// `class EEPCalamityHelper` (the game state's saved calamities).
#[repr(C)]
pub struct EeCxxCalamityHelper {
    _opaque: [u8; 0],
}

/// `EEGameState`'s plain members, their C++ names and types, in the class's order (ee/EEGameState.h; the
/// original's +0x4c0..+0x503): the made game's objects and the numbers `Init`, `Create` and the loader set.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct EeGameStateFields {
    /// `Create`: new EEMap
    pub mMap: *mut EeCxxMap,
    pub mScenarioManager: *mut EeCxxScenarioManager,
    pub mEnvironmentManager: *mut EeCxxEnvironmentManager,
    pub mEffectManager: *mut EeCxxEffectManager,
    pub mCalamityHelper: *mut EeCxxCalamityHelper,
    /// `Init`: 1.0
    pub mZoom: f32,
    /// `Init`: 0.35
    pub mTimeOfDay: f32,
    /// `Init`: 1.0
    pub mGameSpeed: f32,
    pub mLocalPlayer: c_long,
    pub mRandomSeed: c_long,
    pub mMajorVersion: c_long,
    pub mMinorVersion: c_ulong,
    /// `Init`: 3; `Create`: 0
    pub mNumPlayersMade: c_long,
    pub mTownIDCounter: c_long,
    pub mHerdIDCounter: i16,
    /// EEPWorldHelper::Restore copies its signed char byte for byte
    pub mC4FA: i8,
    pub mB4FB: bool,
    pub mIsLoadedGame: bool,
    pub mInScenarioEditor: bool,
    /// `Init`: true
    pub mTeamsLocked: bool,
    /// `Init`: true
    pub mUnitImprovementsAllowed: bool,
    pub mUsingCarbon: bool,
    pub mB501: bool,
    pub mRevealMap: bool,
}

impl Default for EeGameStateFields {
    /// All zero (no objects made).
    fn default() -> Self {
        // SAFETY: integers, floats, bools and raw pointers only: all zero bits are valid
        unsafe { core::mem::zeroed() }
    }
}

impl Default for EeRtsWorldFields {
    /// All zero (no players, no map, no lock).
    fn default() -> Self {
        // SAFETY: integers, floats and raw pointers only: all zero bits are valid
        unsafe { core::mem::zeroed() }
    }
}

impl Default for EeWorldFields {
    /// All zero (no managers, every flag false).
    fn default() -> Self {
        // SAFETY: integers, floats, bools and raw pointers only: all zero bits are valid
        unsafe { core::mem::zeroed() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_records_are_plain_c_layouts() {
        // the pointers first, then the 32-bit members (as the C++ compiles them on Windows: `long` is 32-bit)
        assert_eq!(std::mem::offset_of!(EeRtsWorldFields, mLock), 17 * std::mem::size_of::<usize>());
        assert_eq!(std::mem::offset_of!(EeWorldFields, mUB30), 6 * std::mem::size_of::<usize>());
        let l = std::mem::size_of::<c_long>();
        assert_eq!(std::mem::offset_of!(EeWorldFields, mUB58), 6 * std::mem::size_of::<usize>() + 10 * l);
    }
}

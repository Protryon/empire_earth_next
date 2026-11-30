//! `EEPlayer`'s pointer members (and, round 6, its two colours) as a Rust record ([`EeUnitsPlayerObjects`], the data records pilot, player/tech
//! round 5): the fourth record base of `class EEPlayer` (ee/EEPlayer.h), after [`EeUnitsRtsPlayerFields`],
//! [`EeUnitsPlayerSaved`] and [`EeUnitsPlayerFields`] (world player_fields.rs). The members keep their C++ names,
//! types (cbindgen writes the opaque `EeCxx*` as `class X`) and order; C++ reads and writes them as before.
//!
//! [`EePlayerHead`] is the start of every `EEPlayer` (the vtable pointer, then the four record bases): Rust reads a
//! player's records through it instead of registered offsets. `EEWorldLayout.cpp` checks at start-up that the
//! compiler put the bases where the head says (`ee_world_record_bases_check`, world heads.rs).

#![allow(non_snake_case)]

use super::atc::EeUnitsAtc;
use super::group_obj::EeUnitsPlayerGroups;
use super::player_lists::EeUnitsPlayerLists;
use crate::tech::nodes::EeCxxTechTree;
use crate::units::obj_fields::EeCxxPlayer;
use crate::world::unit_fields::{
    EeCxxComputerPlayer, EeCxxGroup, EeCxxRtsUnit, EeCxxSelectedGroup, EeCxxUnit,
    EeCxxUnitClassUpgrade, EeCxxUnitSet,
};
use ee_base::math::types::GeColor;
use ee_base::ustring::{EeUStringObj, EeUWideStringObj};

/// The saved (hot-key) groups: one per digit key and the extra ones (`mGroups`)
pub const EE_UNITS_PLAYER_HOT_KEY_GROUPS: usize = 20;
/// The air traffic controls, one per airport kind (`mAirTraffic`, indexed by a class's `mAirTrafficType - 1`)
pub const EE_UNITS_PLAYER_AIR_TRAFFIC: usize = 4;

/// `EEPlayer`'s plain pointer members (their C++ names, types and order).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EeUnitsPlayerObjects {
    /// its units, linked through `RTSUnit::mNext` (`RTSPlayer::RemoveKilledUnits` fixes both ends)
    pub mFirstUnit: *mut EeCxxUnit,
    pub mLastUnit: *mut EeCxxUnit,
    /// the private lists (player_lists.rs; made by the constructors, freed by the destructor)
    pub mLists: *mut EeUnitsPlayerLists,
    /// the running, pending and finished groups (group_obj.rs; made by the constructors, freed by the destructor)
    pub mGroupLists: *mut EeUnitsPlayerGroups,
    /// the saved (hot-key) groups, indexed by a byte
    pub mGroups: [*mut EeCxxGroup; EE_UNITS_PLAYER_HOT_KEY_GROUPS],
    /// non-null for a computer player (its `EEComputerPlayer`), for a human player (itself; player/tech round 9:
    /// EEHumanPlayer is folded into EEPlayer)
    pub mComputerPlayer: *mut EeCxxComputerPlayer,
    pub mHumanPlayer: *mut EeCxxPlayer,
    /// the selection the messages act on, the selected group
    pub mActiveGroup: *mut EeCxxSelectedGroup,
    pub mSelectedGroup: *mut EeCxxSelectedGroup,
    /// the unit types its healing heals (`ComputeLoadDistance`)
    pub mHealedUnitSet: *mut EeCxxUnitSet,
    /// the air traffic controls (atc.rs)
    pub mAirTraffic: [*mut EeUnitsAtc; EE_UNITS_PLAYER_AIR_TRAFFIC],
    /// its tech tree
    pub mTechnologies: *mut EeCxxTechTree,
    /// the unit the interface views, and the selected one (referenced)
    pub mViewedUnit: *mut EeCxxRtsUnit,
    pub mSelectedViewedUnit: *mut EeCxxRtsUnit,
    /// the player's colour (saved; `SetColor`), and its shade (0.6 of it): `GEColor`s, (1, 1, 1) as constructed
    pub mColor: GeColor,
    pub mShadeColor: GeColor,
    /// one stats object per unit class (`mUnitClassUpgrades[i]`, `EEUnitClassUpgrade*`; was a `std::vector`): a
    /// Rust-owned array of `mUnitClassUpgradeCount` (player_upgrades.rs: resized by `Reset`, freed by the destroy)
    pub mUnitClassUpgrades: *mut *mut EeCxxUnitClassUpgrade,
    pub mUnitClassUpgradeCount: usize,
}

/// `GEColor()`: (1, 1, 1)
const WHITE: GeColor = GeColor { red: 1.0, green: 1.0, blue: 1.0 };

impl Default for EeUnitsPlayerObjects {
    /// every pointer null, the colours white (the constructors' state before `Reset`)
    fn default() -> Self {
        use std::ptr::null_mut as null;
        EeUnitsPlayerObjects {
            mFirstUnit: null(),
            mLastUnit: null(),
            mLists: null(),
            mGroupLists: null(),
            mGroups: [std::ptr::null_mut(); EE_UNITS_PLAYER_HOT_KEY_GROUPS],
            mComputerPlayer: null(),
            mHumanPlayer: null(),
            mActiveGroup: null(),
            mSelectedGroup: null(),
            mHealedUnitSet: null(),
            mAirTraffic: [std::ptr::null_mut(); EE_UNITS_PLAYER_AIR_TRAFFIC],
            mTechnologies: null(),
            mViewedUnit: null(),
            mSelectedViewedUnit: null(),
            mColor: WHITE,
            mShadeColor: WHITE,
            mUnitClassUpgrades: std::ptr::null_mut(),
            mUnitClassUpgradeCount: 0,
        }
    }
}

/// `EEPlayer`'s two strings (player/tech round 7; were C++ members after the unit hash and the statistics): the fifth
/// record base of `class EEPlayer`. records.h declares them as the C++ classes (`UWideString mName`, `UString
/// mCivilizationFile`: handles over Rust-owned records, xtask split.rs `CPP_VALUES`), whose constructors and
/// destructors run as the class's base does; Rust reads them as the handles.
#[repr(C)]
#[derive(Debug)]
pub struct EeUnitsPlayerNames {
    /// the player's name (saved; the chat log compares senders with it)
    pub mName: EeUWideStringObj,
    /// the civilization file it plays (saved)
    pub mCivilizationFile: EeUStringObj,
    /// a human player's own name ("" as made; was EEHumanPlayer's member: the network's player name)
    pub mHumanName: EeUWideStringObj,
}

impl Default for EeUnitsPlayerNames {
    /// null handles (no text: the test fakes' state; the C++ constructors make the records)
    fn default() -> Self {
        EeUnitsPlayerNames {
            mName: EeUWideStringObj { rec: std::ptr::null_mut() },
            mCivilizationFile: EeUStringObj { rec: std::ptr::null_mut() },
            mHumanName: EeUWideStringObj { rec: std::ptr::null_mut() },
        }
    }
}

/// `RTSUnitBucket`: the first unit of the bucket's chain and its count (ee_game rts units.rs; player/tech round 8:
/// here, for [`EePlayerHead`]).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct EeRtsUnitBucket {
    pub first: usize,
    pub count: std::ffi::c_ulong,
}

/// `EEPlayer::mUnitBuckets`: the units whose id & 0x7f is the bucket's index (a head's member type: one name).
pub type EePlayerUnitBuckets = [EeRtsUnitBucket; EE_UNITS_PLAYER_UNIT_BUCKETS];

/// The number of `EEPlayer::mUnitBuckets`.
pub const EE_UNITS_PLAYER_UNIT_BUCKETS: usize = 128;

/// Player `p`'s unit buckets (`mUnitBuckets`, its head's member: ee_game rts units.rs).
pub fn buckets_of(p: usize) -> *mut EeRtsUnitBucket {
    p.wrapping_add(std::mem::offset_of!(EePlayerHead, buckets)) as *mut EeRtsUnitBucket
}

/// Player `p`'s civilization (`&mCivilization`, an `EECivilization*`: its record is the class).
pub fn civilization_of(p: u64) -> *mut crate::units::player_civ::EeGameCivFields {
    (p as usize).wrapping_add(std::mem::offset_of!(EePlayerHead, civilization)) as *mut _
}

/// Player `p`'s statistics (`&mSavedGroups`, an `EEPlayerStatistics*`: its record is the class).
pub fn statistics_of(p: u64) -> *mut crate::units::player_stats::EeUnitsPlayerStatistics {
    (p as usize).wrapping_add(std::mem::offset_of!(EePlayerHead, statistics)) as *mut _
}

/// Player `p`'s strings in place.
pub fn names_of(p: u64) -> *mut EeUnitsPlayerNames {
    (p as usize).wrapping_add(std::mem::offset_of!(EePlayerHead, names)) as *mut EeUnitsPlayerNames
}

/// The start of an `EEPlayer`: its vtable pointer, then the five record bases (world heads.rs `PlayerHead`, which
/// `EEWorldLayoutRegister` checks at start-up).
pub use crate::world::heads::PlayerHead as EePlayerHead;

/// Player `p`'s head (`p` an `EEPlayer*` address, a [`crate::world::PlayerView`]'s handle).
pub fn head_of(p: u64) -> *mut EePlayerHead {
    p as usize as *mut EePlayerHead
}

/// Player `p`'s pointer members in place.
pub fn objects_of(p: u64) -> *mut EeUnitsPlayerObjects {
    (p as usize).wrapping_add(std::mem::offset_of!(EePlayerHead, objects)) as *mut EeUnitsPlayerObjects
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_head_holds_the_bases_in_order_after_the_kind() {
        let w = size_of::<usize>();
        assert_eq!(std::mem::offset_of!(EePlayerHead, rts), w);
        assert!(std::mem::offset_of!(EePlayerHead, saved) >= w + size_of::<EeUnitsRtsPlayerFields>());
        assert_eq!(std::mem::offset_of!(EeUnitsPlayerObjects, mColor), 36 * w);
    }

    use crate::world::player_fields::EeUnitsRtsPlayerFields;
    use std::mem::size_of;
}

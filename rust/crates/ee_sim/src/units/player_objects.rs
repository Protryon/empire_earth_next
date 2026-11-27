//! `EEPlayer`'s pointer members as a Rust record ([`EeUnitsPlayerObjects`], the data records pilot, player/tech
//! round 5): the fourth record base of `class EEPlayer` (ee/EEPlayer.h), after [`EeUnitsRtsPlayerFields`],
//! [`EeUnitsPlayerSaved`] and [`EeUnitsPlayerFields`] (world player_fields.rs). The members keep their C++ names,
//! types (cbindgen writes the opaque `EeCxx*` as `class X`) and order; C++ reads and writes them as before.
//!
//! [`EePlayerHead`] is the start of every `EEPlayer` (the vtable pointer, then the four record bases): Rust reads a
//! player's records through it instead of registered offsets. `EEWorldLayout.cpp` checks at start-up that the
//! compiler put the bases where the head says ([`ee_units_player_head_check`]).

#![allow(non_snake_case)]

use super::atc::EeUnitsAtc;
use super::group_obj::EeUnitsPlayerGroups;
use super::player_lists::EeUnitsPlayerLists;
use crate::tech::nodes::EeCxxTechTree;
use crate::world::player_fields::{EeUnitsPlayerFields, EeUnitsPlayerSaved, EeUnitsRtsPlayerFields};
use crate::world::unit_fields::{
    EeCxxComputerPlayer, EeCxxGroup, EeCxxHumanPlayer, EeCxxRtsUnit, EeCxxSelectedGroup, EeCxxUnit, EeCxxUnitSet,
};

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
    /// non-null for a computer player (its `EEComputerPlayer`), for a human player (its `EEHumanPlayer`)
    pub mComputerPlayer: *mut EeCxxComputerPlayer,
    pub mHumanPlayer: *mut EeCxxHumanPlayer,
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
}

impl Default for EeUnitsPlayerObjects {
    /// every pointer null (the constructors' state before `Reset`)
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
        }
    }
}

/// The start of an `EEPlayer` (`class EEPlayer : public EeUnitsRtsPlayerFields, public EeUnitsPlayerSaved, public
/// EeUnitsPlayerFields, public EeUnitsPlayerObjects`, virtual): its vtable pointer, then the record bases in
/// declaration order. Neither ABI reuses a plain C struct base's tail padding, so the bases sit as these members do.
/// cbindgen:ignore
#[repr(C)]
#[derive(Default)]
pub struct EePlayerHead {
    pub vtable: usize,
    pub rts: EeUnitsRtsPlayerFields,
    pub saved: EeUnitsPlayerSaved,
    pub fields: EeUnitsPlayerFields,
    pub objects: EeUnitsPlayerObjects,
}

/// Player `p`'s head (`p` an `EEPlayer*` address, a [`crate::world::PlayerView`]'s handle).
pub fn head_of(p: u64) -> *mut EePlayerHead {
    p as usize as *mut EePlayerHead
}

/// Player `p`'s pointer members in place.
pub fn objects_of(p: u64) -> *mut EeUnitsPlayerObjects {
    (p as usize).wrapping_add(std::mem::offset_of!(EePlayerHead, objects)) as *mut EeUnitsPlayerObjects
}

/// Whether the compiler put `EEPlayer`'s four record bases where [`EePlayerHead`] has them (`EEWorldLayout.cpp`
/// passes each `BaseOffset<EEPlayer, Record>()` and the records' sizes; it stops the game when false).
#[no_mangle]
pub extern "C" fn ee_units_player_head_check(rts: u64, saved: u64, fields: u64, objects: u64, sizes: u64) -> bool {
    use std::mem::{offset_of, size_of};
    let want = [
        offset_of!(EePlayerHead, rts),
        offset_of!(EePlayerHead, saved),
        offset_of!(EePlayerHead, fields),
        offset_of!(EePlayerHead, objects),
    ];
    let total = size_of::<EeUnitsRtsPlayerFields>()
        + size_of::<EeUnitsPlayerSaved>()
        + size_of::<EeUnitsPlayerFields>()
        + size_of::<EeUnitsPlayerObjects>();
    [rts, saved, fields, objects].iter().zip(want).all(|(&got, want)| got == want as u64) && sizes == total as u64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_head_holds_the_bases_in_order_after_the_vtable_pointer() {
        let w = size_of::<usize>();
        assert_eq!(std::mem::offset_of!(EePlayerHead, rts), w);
        assert!(std::mem::offset_of!(EePlayerHead, saved) >= w + size_of::<EeUnitsRtsPlayerFields>());
        assert_eq!(size_of::<EeUnitsPlayerObjects>(), 36 * w);
        assert!(!ee_units_player_head_check(0, 0, 0, 0, 0));
    }

    use std::mem::size_of;
}

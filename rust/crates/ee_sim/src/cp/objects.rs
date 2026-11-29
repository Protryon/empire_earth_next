//! `EEComputerPlayer`'s own plain members after its tuning record as a Rust record ([`EeCpObjects`], player/tech
//! round 6): the class's third base (`class EEComputerPlayer : public EEPlayer, public EeCpFields, public
//! EeCpObjects`, ee/EEComputerPlayer.h), right after [`EeCpFields`]. The members keep their C++ names, types
//! (cbindgen writes the opaque `EeCxx*` as `struct X`) and order; C++ reads and writes them as before.
//!
//! Rust reaches the record at [`EeCpFields`]'s registered offset plus its size: neither ABI reuses a plain C struct
//! base's tail padding, and `EEWorldLayout.cpp` checks at start-up that the compiler put the base there.

#![allow(non_snake_case)]

use std::ffi::{c_char, c_void};

use super::fields::EeCpFields;

/// `struct EECPPlacement` (ee/EECPPlacement.h: a view of [`super::placement::EeCpPlacementObj`])
pub struct EeCxxCpPlacement {
    _opaque: [u8; 0],
}
/// `struct EECPNextState` (ee/EECPNext.h: the next engine's state, Rust's `NextState`)
pub struct EeCxxCpNextState {
    _opaque: [u8; 0],
}

/// `EEComputerPlayer`'s own plain members (their C++ names, types and order).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EeCpObjects {
    /// the placement searches (with the town centre tile; made by `Init`, deleted by the destructor)
    pub mPlacement: *mut EeCxxCpPlacement,
    /// the engine (`EECPEngineKind`: always kEECPEngineNext, 1, since the C++ classic's decisions were deleted;
    /// EEGameState::Create sets the AI from the lobby, EEPPlayerHelper saves it)
    pub mEngine: u8,
    pub _gapF57: [c_char; 1],
    /// the next engine's state (ee/EECPNext.h; null until made)
    pub mNextState: *mut EeCxxCpNextState,
    /// the per-unit Lua interface's state (ee_ai units_state.rs; null until used)
    pub mUnitsState: *mut c_void,
}

impl Default for EeCpObjects {
    /// the constructors' values: null pointers, the next engine
    fn default() -> Self {
        EeCpObjects {
            mPlacement: std::ptr::null_mut(),
            mEngine: 1,
            _gapF57: [0],
            mNextState: std::ptr::null_mut(),
            mUnitsState: std::ptr::null_mut(),
        }
    }
}

// the record starts where `EeCpFields` ends (no padding between the bases)
const _: () = assert!(size_of::<EeCpFields>().is_multiple_of(align_of::<EeCpObjects>()));

/// Computer player `cp`'s pointer members in place (`cp` an `EEComputerPlayer*`, which is its `EEPlayer*`).
pub fn objects_of(cp: u64) -> *mut EeCpObjects {
    (super::fields::fields_of(cp) as usize).wrapping_add(size_of::<EeCpFields>()) as *mut EeCpObjects
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_members_sit_as_the_cpp_declares_them() {
        let w = size_of::<usize>();
        assert_eq!(std::mem::offset_of!(EeCpObjects, mEngine), w);
        assert_eq!(std::mem::offset_of!(EeCpObjects, mNextState), 2 * w);
        assert_eq!(size_of::<EeCpObjects>(), 4 * w);
        assert_eq!(EeCpObjects::default().mEngine, 1);
    }
}

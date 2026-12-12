//! Dispatch the form callbacks that still operate on a registered control.

#[cfg(test)]
use std::sync::OnceLock;

use crate::controlobj::{EeUiControlCall as C, EeUiControlSlot as S};
#[cfg(test)]
use crate::controlobj::{EeUiControlFields, EeUiControlKind as K};
use crate::direct::{self, Cpp};

/// A game kind's override of a slot (exactly that kind's: its base kinds are asked after it): `(kind, the control's
/// record, slot, a, b, the four floats)` -> its result, `None` when the kind does not override the slot.
#[cfg(test)]
pub type ControlSlotFn = fn(K, *mut EeUiControlFields, S, isize, isize, *mut f32) -> Option<isize>;

#[cfg(test)]
static GAME: OnceLock<ControlSlotFn> = OnceLock::new();

/// Registers the game's kinds' overrides (ee_game's `ee_rust_init`).
#[cfg(test)]
pub fn register(f: ControlSlotFn) {
    let _ = GAME.set(f);
}

/// No floats (a slot that takes none).
pub const NO_F: [f32; 4] = [0.0; 4];

/// The slot on the C++ control `c` (0 for an unknown control): a Rust caller's virtual call; `f` the point's x and y
/// for the mouse move and the location.
pub fn slot_of(c: Cpp, slot: S, _a: isize, _b: isize, f: &[f32; 4]) -> isize {
    let mut values = *f;
    #[cfg(test)]
    if direct::with_fields(c, |record| record.mControlKind) == Some(K::RustControl) {
        if let Some(result) =
            GAME.get().and_then(|g| g(K::RustControl, direct::fields(c), slot, _a, _b, values.as_mut_ptr()))
        {
            return result;
        }
    }
    let call = match slot {
        S::GetTabable => return (!direct::fields(c).is_null()) as isize,
        S::MouseLButtonDoublePressed => C::MouseDoublePressed,
        S::SetLocation => C::SetLocation,
        S::CopyData => C::CopyData,
        #[cfg(test)]
        S::GetHelpString => return direct::control_call(c, C::HelpString, _a, 0),
        _ => return 0,
    };
    direct::control_call_f(c, call, 0, 0, &mut values)
}

/// `control->GetHelpString(out)`, the virtual call (`out` a live `UWideString`): the control's own kind answers
/// first (the command buttons' costs, the upgrades' names), `UIControl`'s string table text last.
#[cfg(test)]
pub fn help_string(c: Cpp, out: isize) -> bool {
    slot_of(c, S::GetHelpString, out, 0, &NO_F) != 0
}

/// [`slot_of`] with no arguments, as the C++ member's `long`.
pub fn slot_long(c: Cpp, slot: S) -> isize {
    slot_of(c, slot, 0, 0, &NO_F) as i32 as isize
}

/// [`slot_of`] with a point (the mouse move, the location), as the C++ member's `long`.
pub fn slot_point(c: Cpp, slot: S, x: f32, y: f32) -> isize {
    slot_of(c, slot, 0, 0, &[x, y, 0.0, 0.0]) as i32 as isize
}

// ---- the toolkit's own callers (lle_cpp.rs; once UIControl.cpp's one-statement shims)
#[cfg_attr(test, allow(dead_code))]
pub(crate) mod cpp {
    use super::*;

    fn c(control: usize) -> Cpp {
        control as Cpp
    }
    /// `CTL(control)->MouseLButtonDoublePressed()`.
    pub(crate) fn mouse_left_double(control: usize) -> i32 {
        slot_long(c(control), S::MouseLButtonDoublePressed) as i32
    }
    /// `CTL(control)->MouseLButtonUp()`.
    pub(crate) fn mouse_left_up(control: usize) -> i32 {
        slot_long(c(control), S::MouseLButtonUp) as i32
    }
    /// `CTL(control)->MouseLButtonDown()`.
    pub(crate) fn mouse_left_down(control: usize) -> i32 {
        slot_long(c(control), S::MouseLButtonDown) as i32
    }
    /// `CTL(control)->MouseRButtonUp()`.
    pub(crate) fn mouse_right_up(control: usize) -> i32 {
        slot_long(c(control), S::MouseRButtonUp) as i32
    }
    /// `CTL(control)->MouseRButtonDown()`.
    pub(crate) fn mouse_right_down(control: usize) -> i32 {
        slot_long(c(control), S::MouseRButtonDown) as i32
    }
    /// `CTL(control)->MouseMove(*(GE2DPoint*)location)`.
    pub(crate) fn mouse_move(control: usize, location: usize) -> i32 {
        let p = location as *const f32;
        // SAFETY: the caller's live point (two floats)
        let (x, y) = unsafe { (*p, *p.add(1)) };
        slot_point(c(control), S::MouseMove, x, y) as i32
    }
    /// `CTL(control)->UpdateTranslatedKey(key, repeat)`.
    pub(crate) fn translated_key(control: usize, key: usize, repeat: i32) -> i32 {
        slot_of(c(control), S::UpdateTranslatedKey, key as isize, repeat as i16 as isize, &NO_F) as i32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The game's overrides in this test: a Rust control answers its help string by
    /// writing a marker into the out text (the cost tooltip), every other slot falls to its base.
    fn game(k: K, _: *mut EeUiControlFields, slot: S, a: isize, _: isize, _: *mut f32) -> Option<isize> {
        if k == K::RustControl && slot == S::GetHelpString {
            // SAFETY: the test's out word
            unsafe { *(a as *mut isize) = 0x16 };
            return Some(1);
        }
        None
    }

    /// Issue #16: the form's help (`FormHelpGet`) asked `UIControl`'s base body, not the control's virtual
    /// `GetHelpString`, so the command buttons' tooltips (a citizen's "Food: 50") were empty.
    #[test]
    fn help_string_reaches_the_kinds_override() {
        register(game);
        // SAFETY: an all-zero record is a plain control with no string table text
        let rec: *mut EeUiControlFields = Box::into_raw(Box::new(unsafe { core::mem::zeroed::<EeUiControlFields>() }));
        let cpp = 0x16_0000 as *const core::ffi::c_void;
        direct::put_control(cpp, rec);
        // SAFETY: the live record
        unsafe { (*rec).mControlKind = K::RustControl };
        let mut out: isize = 0;
        assert!(help_string(cpp as Cpp, &mut out as *mut isize as isize));
        assert_eq!(out, 0x16);
        // the base body alone (no string table id) has none: what the tooltip showed before the fix
        out = 0;
        assert_eq!(direct::control_call(cpp as Cpp, C::HelpString, &mut out as *mut isize as isize, 0), 0);
        assert_eq!(out, 0);
        // a plain control with no string table text has no help
        // SAFETY: the live record
        unsafe { (*rec).mControlKind = K::Plain };
        assert!(!help_string(cpp as Cpp, &mut out as *mut isize as isize));
        assert_eq!(out, 0);
        direct::forget_control(cpp);
        // SAFETY: made above, no longer registered
        drop(unsafe { Box::from_raw(rec) });
    }
}

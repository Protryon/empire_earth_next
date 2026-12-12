//! Construct the toolkit shell with one owned request. The close message takes only its chosen answer.

use crate::screens::dialog::request::Request;
use crate::screens::shells_dialog::EE_SCREENS_SKOP_DIALOG_SHOW;
use core::ffi::c_void;

pub(crate) fn show(manager: *mut c_void, kind: u32, request: Request, flag: bool) {
    // SAFETY: the game's manager is live while it displays a box.
    let dialog = unsafe { crate::screens::ui_make::make_dialog(manager, request) };
    // All Display calls centre the message (alignment 1).
    crate::screens::shells_ffi::op_of(dialog, EE_SCREENS_SKOP_DIALOG_SHOW, i64::from(kind), 1 | i64::from(flag) << 32);
}

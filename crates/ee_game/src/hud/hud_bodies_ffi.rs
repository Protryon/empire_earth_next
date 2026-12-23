//! `extern "C"` for the HUD classes' bodies (`hud_bodies.rs`, UI lane round 12): each C++ member's one forward. The
//! objects cross as addresses (`EEUIFMainGame*`, `EEUIBUpgrade*`).
#![allow(clippy::missing_safety_doc)]

use crate::hud::hud_bodies as b;
use crate::ui_host::game_cpp::Ffi;
use crate::ui_runtime::world_form::FormKey;

pub fn ee_screens_mfb_create_group(form: Option<FormKey>, index: u32) {
    b::main_create_group(&mut Ffi, form, index)
}

pub fn ee_screens_mfb_destroy(form: Option<FormKey>) {
    b::main_destroy(&mut Ffi, form);
    crate::input::hud_shortcuts::live::Shortcuts::for_owner(form).release();
}

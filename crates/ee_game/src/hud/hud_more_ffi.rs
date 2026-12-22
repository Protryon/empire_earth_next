//! Main form persistence callbacks.

use crate::hud::hud_more as b;
use crate::ui_host::game_cpp::Ffi;

pub fn ee_screens_mff_load(
    info: &mut bool,
    button: &mut bool,
    major: u32,
    minor: u32,
    file: ee_base::fs::FileHandle,
) -> i64 {
    b::main_load(&mut Ffi, info, button, major, minor, file)
}

pub fn ee_screens_mff_save(info: bool, button: bool, file: ee_base::fs::FileHandle) -> i64 {
    b::main_save(&mut Ffi, info, button, file)
}

//! The UI thread's input and device calls answered in Rust (LLE/UI round 12): `EEUserInterface.cpp`'s one-statement
//! shims over the mouse buttons the toolkit looked up (`UIManager::GetLMouseButton()`), the keyboard's keys
//! (`gISKeyboard->GetEntity`), the system keyboard and mouse (`gISKeyboard`, `gISMouse`: ee_base input), the game's
//! mouse (`gMouse`: its Rust record), the world's lock, the rasterizer and the UI manager. Each is the shim's
//! statement; the logic over [`Cpp`](crate::screens::game_cpp::Cpp) is unchanged.

// (`c_ulong` is `u32` on Windows and `u64` on LP64: the casts between it and the calls' numbers stay)
#![allow(clippy::unnecessary_cast)]

use ee_base::input::bindings::UiKey;
use ee_base::input::ffi::{
    ee_input_entity_just_pressed, ee_input_entity_value, ee_input_keyboard_modifiers, ee_input_keyboard_suspend,
    keyboard_key, EeInputEntity,
};
use ee_base::input::hotkey::{HotKeyEvent, ScanCode};
use ee_base::input::system::{
    ee_input_keyboard_refresh_now, ee_input_keyboard_resume_now, ee_input_mouse_resume_window,
    ee_input_mouse_suspend_window, system_keyboard, system_mouse,
};
use ee_ui::direct;
use ee_ui::managerobj::EeUiManagerCall as M;

use crate::gamecpp::globals::{get, have};
use crate::gamecpp::msg_direct;

/// `kKeyControl`, `kKeyShift` (the either-side keys' scan codes).
const KEY_CONTROL: u32 = 0xe0;
const KEY_SHIFT: u32 = 0xe1;

/// The system keyboard entity, or null before initialization and for an unbound scan code.
pub(crate) fn key(code: u32) -> *const EeInputEntity {
    keyboard_key(ScanCode(code)).map_or(core::ptr::null(), core::ptr::from_ref)
}

// ---- the mouse buttons and the keys

pub(crate) fn mouse_left_just_pressed() -> bool {
    UiKey::LeftMouse.test(HotKeyEvent::JustPressed)
}
pub(crate) fn mouse_left_down() -> bool {
    UiKey::LeftMouse.value() != 0
}
/// `UIManager::GetLMouseButton()->JustDoublePressed()`.
pub(crate) fn mouse_left_just_double_pressed() -> bool {
    UiKey::LeftMouse.test(HotKeyEvent::DoublePressed)
}
pub(crate) fn mouse_left_just_unpressed() -> bool {
    UiKey::LeftMouse.test(HotKeyEvent::JustUnpressed)
}
pub(crate) fn mouse_right_just_pressed() -> bool {
    UiKey::RightMouse.test(HotKeyEvent::JustPressed)
}
pub(crate) fn mouse_right_down() -> bool {
    UiKey::RightMouse.value() != 0
}
pub(crate) fn mouse_right_just_unpressed() -> bool {
    UiKey::RightMouse.test(HotKeyEvent::JustUnpressed)
}
pub(crate) fn key_shift_value() -> i32 {
    ee_input_entity_value(key(KEY_SHIFT)) as i32
}
pub(crate) fn uh_control_value() -> i32 {
    ee_input_entity_value(key(KEY_CONTROL)) as i32
}
pub(crate) fn key_exists(code: u32) -> bool {
    !key(code as u32).is_null()
}
pub(crate) fn key_value(code: u32) -> bool {
    ee_input_entity_value(key(code as u32)) != 0
}
pub(crate) fn key_just_pressed(code: u32) -> bool {
    ee_input_entity_just_pressed(key(code as u32))
}
/// `gISKeyboard->GetModifierState()`.
pub(crate) fn mm_modifiers() -> u32 {
    ee_input_keyboard_modifiers(system_keyboard()) as u32
}

// ---- the devices

pub(crate) fn ui_has_keyboard() -> bool {
    !system_keyboard().is_null()
}
pub(crate) fn ui_has_mouse() -> bool {
    !system_mouse().is_null()
}
pub(crate) fn ui_has_window_and_mouse() -> bool {
    have!(gGameWindow) && have!(gMouse)
}
pub(crate) fn keyboard_refresh() {
    ee_input_keyboard_refresh_now(system_keyboard())
}
pub(crate) fn keyboard_resume() {
    ee_input_keyboard_resume_now(system_keyboard())
}
pub(crate) fn keyboard_suspend() {
    ee_input_keyboard_suspend(system_keyboard())
}
pub(crate) fn mouse_refresh() {
    msg_direct::system_mouse_refresh()
}
pub(crate) fn mouse_resume() {
    ee_input_mouse_resume_window(system_mouse())
}
pub(crate) fn mouse_suspend() {
    ee_input_mouse_suspend_window(system_mouse())
}

// ---- the game's mouse

pub(crate) fn mouse_x() -> f32 {
    msg_direct::mouse_position().x
}
pub(crate) fn mouse_y() -> f32 {
    msg_direct::mouse_position().y
}
pub(crate) fn mouse_update() {
    msg_direct::mouse_update()
}
pub(crate) fn mf_mouse_position(x: f32, y: f32) {
    msg_direct::mouse_set_position(ee_base::math::types::Ge2DPoint { x, y })
}

// ---- the UI manager, the world's lock, the rasterizer

fn ui_manager() -> direct::Cpp {
    get!(gUIManager) as direct::Cpp
}
/// `gUIManager->UpdateUI(gMouse->mPosition)`.
pub(crate) fn manager_update_ui() {
    let p = msg_direct::mouse_position();
    direct::manager_call_f(ui_manager(), M::UpdateUi, 0, 0, 0, &mut [p.x, p.y, 0.0, 0.0]);
}
pub(crate) fn manager_relayout_all() {
    direct::manager_call(ui_manager(), M::RelayoutAllForms, 0, 0, 0);
}
/// `gUIManager->ChangeRasterizer(gRasterizer)`.
pub(crate) fn manager_change_rasterizer() {
    direct::manager_call(ui_manager(), M::ChangeRasterizer, get!(gRasterizer) as isize, 0, 0);
}
pub(crate) fn world_write_lock() {
    crate::sim_driver::sim_host::world_lock(crate::sim_driver::host::EE_SIM_DRIVER_WRITE_LOCK)
}
pub(crate) fn world_write_unlock() {
    crate::sim_driver::sim_host::world_lock(crate::sim_driver::host::EE_SIM_DRIVER_WRITE_UNLOCK)
}
pub(crate) fn world_read_lock() {
    crate::sim_driver::sim_host::world_lock(crate::sim_driver::host::EE_SIM_DRIVER_READ_LOCK)
}
pub(crate) fn world_read_unlock() {
    crate::sim_driver::sim_host::world_lock(crate::sim_driver::host::EE_SIM_DRIVER_READ_UNLOCK)
}
pub(crate) fn rasterizer_screen_count() -> u32 {
    crate::gamecpp::rast::rast().screen_count() as u32
}
pub(crate) fn rasterizer_deactivate() -> i32 {
    crate::gamecpp::rast::rast().deactivate()
}

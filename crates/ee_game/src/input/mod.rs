//! Keyboard and pointer input for the world view and scenario editor.
//! Shortcut state belongs to the active HUD or editor. Database bindings
//! are copied into those forms and fire against the active simulation edit.

pub mod hot_keys;
#[cfg(not(test))]
pub(crate) mod hot_keys_ffi;
pub(crate) mod hotkeyobj;
pub(crate) mod hud_shortcuts;
#[cfg(not(test))]
pub(crate) mod input_direct;
pub mod mouse_modes;
pub(crate) mod shortcut_table;

pub mod camera;
#[cfg(not(test))]
pub(crate) mod camera_ffi;
pub mod command_units;
pub(crate) mod command_units_calls;
pub(crate) mod command_units_ops;
#[cfg(not(test))]
pub(crate) mod cu_direct;
pub mod cursor;
pub(crate) mod cursor_calls;
#[cfg(not(test))]
pub(crate) mod cursor_ffi;
#[cfg(not(test))]
pub(crate) mod placement_ffi;
#[cfg(test)]
pub mod select_units;
#[cfg(test)]
pub(crate) mod select_units_ops;

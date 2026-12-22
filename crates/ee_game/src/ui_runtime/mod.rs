//! Window events, UI thread lifecycle and navigation between the HUD and editor.

pub mod cpp_events;
pub mod factories;
#[cfg(test)]
mod frame;
pub(crate) mod game_event;
#[cfg(not(test))]
pub(crate) mod startup_files;
pub mod ui_game;
pub(crate) mod ui_game_calls;
#[cfg(not(test))]
pub(crate) mod ui_game_ffi;
pub(crate) mod ui_helpers;
pub mod ui_ids;
#[cfg(not(test))]
pub(crate) mod ui_make;
pub mod ui_manager;
pub(crate) mod ui_manager_calls;
#[cfg(not(test))]
pub(crate) mod ui_manager_ffi;
pub(crate) mod ui_message_calls;
pub mod ui_objects;
#[cfg(not(test))]
pub(crate) mod ui_objects_ffi;
pub(crate) mod ui_posts;
pub mod ui_thread;
#[cfg(not(test))]
pub(crate) mod ui_thread_ffi;
pub(crate) mod uit_direct;
#[cfg(not(test))]
pub(crate) mod uit_globals;
#[cfg(not(test))]
pub(crate) mod uit_lobby;
#[cfg(not(test))]
pub(crate) mod uit_pick;
#[cfg(not(test))]
pub(crate) mod uit_sound;
#[cfg(not(test))]
pub(crate) mod uit_world;
pub mod window_events;
pub(crate) mod window_events_calls;
pub(crate) mod world_form;
pub(crate) mod world_stack;

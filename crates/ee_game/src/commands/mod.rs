//! Commands queued by game input, menus, networking, and the simulation driver.
//! The queue owns pending commands and editor history. The runtime binds their
//! execution to the current session when the UI thread drains them.

pub mod game_actions;
#[cfg(test)]
mod game_actions_cpp_consts_tests;
#[cfg(not(test))]
pub(crate) mod game_actions_ffi;
#[cfg(test)]
mod game_actions_golden;
pub mod game_actions_host;
#[cfg(test)]
mod game_actions_tests;
pub mod queue;
#[cfg(not(test))]
pub(crate) mod runtime;

#[cfg(not(test))]
pub(crate) mod ae_direct;
pub(crate) mod area_effect_capture;
#[cfg(not(test))]
pub(crate) mod area_effect_ffi;
#[cfg(test)]
mod area_effect_store;

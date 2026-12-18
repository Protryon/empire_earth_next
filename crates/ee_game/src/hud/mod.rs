//! HUD state, unit presentation, panel behavior and command availability. Iced owns widget rendering.

pub mod attributes;
pub mod command_panel;
mod command_panel_ffi;
pub(crate) mod hud_bodies;
#[cfg(not(test))]
pub(crate) mod hud_bodies_ffi;
#[cfg(test)]
mod hud_cpp_consts_tests;
pub mod hud_ctl;
pub(crate) mod hud_direct;
pub mod hud_fields;
pub(crate) mod hud_more;
#[cfg(not(test))]
pub(crate) mod hud_more_ffi;
pub(crate) mod hud_sends;
pub(crate) mod hud_views;
pub mod icon_bar;
#[cfg(not(test))]
mod icon_bar_ffi;
pub(crate) mod icon_bar_ops;
pub mod main_form;
pub(crate) mod main_form_calls;
#[cfg(not(test))]
pub(crate) mod main_form_ffi;
pub mod main_form_fields;
pub mod main_game;
#[cfg(not(test))]
pub(crate) mod main_game_ffi;
pub mod main_group;
pub(crate) mod main_group_calls;
#[cfg(not(test))]
pub(crate) mod main_group_ffi;
pub mod mini_map;
pub(crate) mod mini_map_calls;
#[cfg(not(test))]
pub(crate) mod mm_direct;
pub mod panel_groups;
#[cfg(not(test))]
pub(crate) mod panel_groups_ffi;
pub mod portrait;
#[cfg(not(test))]
pub(crate) mod portrait_ffi;
pub mod status_box;
pub(crate) mod status_box_calls;
#[cfg(not(test))]
pub(crate) mod status_box_ffi;
pub mod status_button;
pub(crate) mod status_button_calls;
#[cfg(not(test))]
mod status_button_ffi;
pub mod unit_hack;
pub(crate) mod unit_hack_calls;
pub mod upgrade;
pub(crate) mod upgrade_calls;
#[cfg(not(test))]
mod upgrade_ffi;
#[cfg(test)]
pub(crate) mod upgrade_ops;

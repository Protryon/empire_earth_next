//! The iced screens (docs/progress/iced-migration-plan.md): which form iced shows, its events and its frame.
//!
//! All screens are drawn by iced. The remaining world forms route input and own simulation state.
//! - The UI thread ([`pump_begin`], [`offer`], from `gamecpp::window_pump`): sets the active form, reads the screen's
//!   texts when it opens, takes the mouse buttons and the wheel while a screen is up (the pointer's moves still go
//!   to the game: the pointer is the game's), and runs the screen events the screen sent, under the UI's lock as
//!   the toolkit runs its own events.
//! - The graphics thread ([`draw_frame`], from `rts::graphics::render`): owns the screens and their iced runtime (the
//!   renderer is not `Send`), loads each screen's pictures and fonts once, and draws the active screen into the frame
//!   (`System::draw_overlay`) at the game's pointer.
//! - The fixture ([`fixture_lines`], [`fixture_click`]): the active screen's probed widgets in `ui-state.txt` and a
//!   click on one of them.
//!
//! The threads meet in [`Mailbox`](mailbox::Mailbox), one lock held only around its own reads and writes (never across a screen event
//! or a frame).

pub mod campaign;
pub mod campaign_editor;
pub mod campaign_scenario;
pub mod chat_input;
pub mod chat_log;
pub mod civ_builder;
pub mod civ_choice;
#[cfg(not(target_os = "emscripten"))]
mod crossplay;
pub mod custom_campaign;
pub mod debug_sound;
pub mod diplomacy;
mod drop_list;
mod editor_multiline;
pub mod editor_subscreens;
pub mod editor_triggers;
pub mod file_picker;
mod fixture_hooks;
pub mod game_tools;
#[cfg(test)]
mod golden;
pub mod hud;
pub(crate) mod hud_model;
pub(crate) mod hud_mods;
pub mod lan_lobby;
mod lobby_screens;
pub mod main_menu;
pub(crate) mod minimap_flare;
pub mod mod_form;
mod mod_form_widgets;
pub mod modal_dialog;
mod models;
mod navigation;
pub mod pause_menu;
pub mod post_game;
mod pump;
pub mod random_map;
mod routing;
pub mod save_game;
pub mod scenario_editor;
pub mod scenario_intro;
mod screen_ids;
pub mod settings;
pub mod single_player;
pub mod splash;
pub mod theme;
pub mod toolkit_text;
pub mod ui_db;
#[cfg(not(test))]
pub(crate) mod worker;
#[cfg(not(test))]
#[cfg(not(target_os = "emscripten"))]
pub use lobby_screens::drive_lobby;
pub use lobby_screens::lobby_covered;

pub use fixture_hooks::*;
pub(crate) use models::*;
pub(crate) use navigation::*;
pub use pump::await_pump;
#[cfg(not(test))]
#[cfg(not(target_os = "emscripten"))]
pub use pump::pump_begin;
#[cfg(test)]
use pump::{areas_over_hud, editor_screen, visible_layers};
#[cfg(not(test))]
pub(crate) use routing::cursor_on_map;
#[cfg(not(test))]
#[cfg(not(target_os = "emscripten"))]
use routing::deliver_key;
pub use routing::offer;
pub(crate) use routing::offer_mouse;
#[cfg(test)]
use routing::{hot_key_action, key_route, map_cursor, takes_mouse, update_focus_on_mouse, KeyRoute};
pub use screen_ids::*;

/// The fixture's `lobbynet` line (the Internet lobby service's state).
#[cfg(not(test))]
#[cfg(not(target_os = "emscripten"))]
pub fn lobbynet_line() -> String {
    lobby_screens::protocol_live::lobbynet_line()
}

/// The fixture's `lannet` line (the LAN lobby service's state; empty while the LAN page is not live).
#[cfg(not(test))]
#[cfg(not(target_os = "emscripten"))]
pub fn lannet_line() -> String {
    lobby_screens::lan_protocol_live::lannet_line()
}

/// The fixture's names of the lobby's view and of its dialog on top (its `lobbyview` line).
pub fn lobby_view_names() -> (&'static str, &'static str) {
    #[cfg(not(any(test, target_os = "emscripten")))]
    return (lobby_screens::subview_name(), lobby_screens::dialog_name());
    #[cfg(any(test, target_os = "emscripten"))]
    ("none", "none")
}

/// The lobby is left for the main menu: a launch still being made is given up.
#[cfg(not(any(test, target_os = "emscripten")))]
#[cfg(not(target_os = "emscripten"))]
pub fn lobby_left() {
    lobby_screens::lobby_launch::give_up();
}

/// Back in the lobby after a game: a lobby game (Internet or LAN) is left on its lobby service.
#[cfg(not(any(test, target_os = "emscripten")))]
#[cfg(not(target_os = "emscripten"))]
pub fn lobby_game_returned() {
    lobby_screens::lobby_launch::returned();
}

/// This player is in a game's room in the lobby, which stays while the game is played.
pub(crate) fn in_lobby_game() -> bool {
    #[cfg(not(any(test, target_os = "emscripten")))]
    return lobby_screens::in_room();
    #[cfg(any(test, target_os = "emscripten"))]
    false
}

/// The program ends: the game's room, if this player is in one, is left without a question (a host's leaving ends it).
pub(crate) fn leave_lobby_game() {
    #[cfg(not(any(test, target_os = "emscripten")))]
    lobby_screens::leave_room();
}

/// Looks at the lobby service's answers: whether this player is still in the room.
pub(crate) fn lobby_game_goes_on() -> bool {
    #[cfg(not(any(test, target_os = "emscripten")))]
    return lobby_screens::poll_room();
    #[cfg(any(test, target_os = "emscripten"))]
    false
}

/// The Internet lobby service behind its screens (once, at the network start-up).
#[cfg(not(target_arch = "wasm32"))]
pub fn start_lobby_service(handle: &ee_net::runtime::NetHandle, build: &crate::gamecpp::entry::BuildIdentity) {
    #[cfg(not(test))]
    lobby_screens::protocol_live::start_service(handle, build);
    #[cfg(test)]
    let _ = (handle, build);
}
pub mod lobby_dialogs;
pub mod lobby_internet;
pub mod lobby_staging;

mod actions;
#[cfg(not(target_os = "emscripten"))]
mod bridge;
mod mailbox;
#[cfg(test)]
mod mod_tests;
pub(crate) mod nav;
#[cfg(not(target_os = "emscripten"))]
mod runtime;

#[cfg(not(target_os = "emscripten"))]
pub use runtime::{draw_frame, FrameLeftovers, Screens};
#[cfg(target_os = "emscripten")]
pub type FrameLeftovers = std::convert::Infallible;

#[cfg(test)]
use std::collections::BTreeSet;

use crate::lobby::lobby_form::LobbyEvent;
use crate::menu::menu_event::MenuEvent;
use crate::ui_runtime::{
    world_form::{FormKey, Slot},
    world_stack,
};
use iced_core::{Event, Point, Rectangle};
use mailbox::mailbox;

/// A line to the debugger (`!`: past the debug filters).
pub(crate) fn debug_out(text: &str) {
    ee_base::error::debug_out_str(&format!("!{text}"));
}

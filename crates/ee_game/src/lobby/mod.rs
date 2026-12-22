//! Single-player random map setup and multiplayer staging. The random map
//! view sends [setup] commands, [setup_model] mirrors accepted selections
//! and [options] computes the effects on game settings.
//!
//! The multiplayer lobby around its iced screens (`iced_ui::lobby_screens`, `iced_ui::lan_lobby`, `lobby_internet`,
//! `lobby_staging`, `lobby_dialogs`): its shell (opened from the main menu, shown in the game's window, driven by the
//! game's pump), its saved settings, its texts, and the network session a launched lobby game is made of. The
//! Internet page is the lobby service's, the LAN page the pocket lobby's (docs/progress/lan-on-lobby-protocol-plan.md).

pub mod filters;
pub mod game_files;
pub mod help;
pub mod launch;
pub mod options;
pub mod plaintext;
pub mod prefs;
pub mod setup;
pub mod setup_model;
pub mod shell;
pub mod strings;
pub mod types;

/// The game's entry points into the lobby (the user interface's and the graphics thread's shims call them).
pub mod entry {
    #[cfg(not(test))]
    pub use super::shell::shutdown as lobby_shutdown;
    pub use super::shell::{is_open as lobby_open, is_shown as lobby_shown, lobby_lock, lobby_unlock, set_quit_flag};

    /// `EEStartExternalLobby()`: asks the user interface thread to open the lobby.
    #[cfg(not(test))]
    pub fn start_external_lobby() {
        crate::commands::runtime::post_lobby(crate::commands::queue::LobbyTransition::Open);
    }
}

pub(crate) mod lobby_calls;
pub mod lobby_form;
#[cfg(not(test))]
pub(crate) mod lobby_form_ffi;
#[cfg(test)]
mod ping;
pub mod players;

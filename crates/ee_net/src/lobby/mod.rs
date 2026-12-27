//! Desktop and browser lobby state, actions and notices for the shared Iced views.
//!
//! The UI sends each [`LobbyAction`] to [`LobbyService::act`], calls [`LobbyService::poll`] once per frame,
//! reads the [`LobbyState`] through [`LobbyService::state`] and drains [`LobbyService::take_notices`]
//! for refusals, removal from a game or the end of a session. See [`LobbyNotice`] for the full list.
//!
//! The native service runs `ee_lobby_client` on the game's Tokio runtime. The browser supplies HTTP requests
//! and an event stream to the same state model. See `docs/progress/lobby-protocol-plan.md` (P2).
//!
//! For a scenario or saved game, the host uploads the file with [`LobbyAction::ShareFile`] and then names it
//! in the settings. Other players need the matching file before they can ready up. The native service checks
//! [`LobbyState::file_needed`], reports progress in [`LobbyState::download`], verifies the hash and makes the
//! bytes available through [`LobbyState::game_file`]. It plans slot patches from [`seats::FileSeats`] and
//! the room returned by the settings change. If another player joins during the update, the service reads
//! the room again and retries the seating plan.
//!
//! On desktop, `settings` reads [`ee_lobby_api::LobbySettings`] from `config.yaml`. An empty server selects
//! LAN only. `RememberStore` keeps the refresh token in the player's profile for the next sign-in.
//!
//! The LAN host runs a `lobby::pocket` server in the game process. Other players find it via UDP discovery
//! or a direct connection and sign in by joining. See `lobby::lan` for configuration and
//! `docs/progress/lan-on-lobby-protocol-plan.md` (L3 and L4) for the protocol.

mod action;
#[cfg(any(test, target_arch = "wasm32"))]
pub mod browser;
#[cfg(target_arch = "wasm32")]
pub use browser::LobbyService;
#[cfg(not(target_arch = "wasm32"))]
pub mod discovery;
#[cfg(not(target_arch = "wasm32"))]
pub mod lan;
#[cfg(not(target_arch = "wasm32"))]
pub mod pocket;
#[cfg(not(target_arch = "wasm32"))]
mod remember;
pub mod seats;
#[cfg(not(target_arch = "wasm32"))]
mod service;
#[cfg(not(target_arch = "wasm32"))]
pub mod settings;
mod state;
#[cfg(target_arch = "wasm32")]
pub use ee_lobby_api::lan::LanMember;

pub use action::{ActionKind, FileData, LobbyAction, LobbyNotice, LobbyProblem, Secret};
#[cfg(not(target_arch = "wasm32"))]
pub use lan::{LanHost, LanJoinRequest, LanMember, LanSetup};
#[cfg(not(target_arch = "wasm32"))]
pub use remember::RememberStore;
#[cfg(not(target_arch = "wasm32"))]
pub use service::LobbyService;
pub use state::{ChatEntry, ChatPlace, Connection, CurrentRoom, Download, LobbyState, CHAT_LIMIT};

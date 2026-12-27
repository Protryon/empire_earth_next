//! The game's side of the Internet lobby (docs/progress/lobby-protocol-plan.md P2): `ee_lobby_client` on the game's
//! tokio runtime, behind a typed model the UI thread polls.
//!
//! - [`settings`]: the `lobby:` block of `config.yaml` into [`ee_lobby_api::LobbySettings`] (empty server: LAN only).
//! - [`LobbyService`]: owns the client and the event stream. The UI calls [`LobbyService::act`] with a
//!   [`LobbyAction`], [`LobbyService::poll`] once per frame, reads [`LobbyService::state`] (a plain
//!   [`LobbyState`]) and drains [`LobbyService::take_notices`] ([`LobbyNotice`]: refusals with their problem codes,
//!   removal from a game, the end of the session).
//! - Files: the host shares a scenario or saved game ([`LobbyAction::ShareFile`]: uploaded, then named in the
//!   settings); every other player's service fetches the file the game names by itself ([`LobbyState::file_needed`],
//!   checked against its hash, its progress in [`LobbyState::download`]), which the server counts as the player
//!   having the files (a player is ready only with them); the game reads the bytes with [`LobbyState::game_file`]. A
//!   share carries the file's seats ([`seats::FileSeats`]); the service plans the slot patches from the room the
//!   settings change returns (a saved game's players keep their seats in `ee_lobby_rooms`' reserved seats) and plans
//!   again from a fresh read when one is refused (someone joined meanwhile).
//! - [`RememberStore`]: "remember me" keeps only the refresh token, in the player's profile folder; the service
//!   resumes with it at start-up.
//! - [`discovery`]: LAN games over UDP for the pocket lobby (docs/progress/lan-on-lobby-protocol-plan.md L3).
//! - [`lan`]: the service's LAN mode ([`LobbyService::lan`]): a LAN host's pocket lobby as the server, the LAN join
//!   as the sign-in (L4), and the `lan:` block of `config.yaml`.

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

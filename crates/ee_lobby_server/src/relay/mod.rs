//! The relay: `GET /v1/games/{gameId}/relay`, a WebSocket carrying the lockstep streams between a game's host and
//! its peers (`ee_lobby_api::relay` frames).

use axum::Router;
use ee_lobby_api::Id;

use crate::state::AppState;

/// Relay tickets and the live connections of every launched game.
#[derive(Clone, Default)]
pub struct RelayHub {}

/// A relay ticket's holder: which game, which account, which peer number (0 is the host).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TicketGrant {
    pub game: Id,
    pub account: Id,
    pub peer: u16,
}

impl RelayHub {
    /// A one-use ticket for `grant` (the launch hands one to each player). Placeholder until the relay lands.
    pub fn issue_ticket(&self, grant: TicketGrant) -> String {
        let _ = grant;
        crate::ids::new_secret()
    }

    /// Ends a game's relay (the game was dissolved or finished).
    pub fn close_game(&self, game: &Id) {
        let _ = game;
    }
}

pub fn routes() -> Router<AppState> {
    Router::new()
}

//! The game list, staging and files: `/v1/games...` (but the relay), `/v1/files/{sha256}`.
//!
//! Games live in memory ([`GameStore`]); their model and rules are `ee_lobby_rooms`', shared with the LAN host's
//! pocket lobby. Files are stored on disk by their SHA-256 with a metadata row in PostgreSQL ([`files`]). Every change
//! to a game pushes `staging` to its members and `game_listed` to everyone.

mod files;
mod handlers;

/// The games' model and rules (`ee_lobby_rooms`).
pub mod store {
    pub use ee_lobby_rooms::*;
}

use axum::extract::FromRequestParts;
use axum::http::request::Parts;
use axum::Router;
use ee_lobby_api::event::RemovalReason;
use ee_lobby_api::{Id, ProblemCode};
use ee_lobby_rooms::{GamePlace, Games, Outbox, RoomError, SharedGames};
use serde::de::DeserializeOwned;

use crate::error::ApiError;
use crate::state::AppState;

/// Listed games and their staging rooms (in memory). The lock is never held across an `.await`.
#[derive(Clone, Default)]
pub struct GameStore {
    inner: SharedGames,
}

impl GameStore {
    /// Runs `change` under the lock and publishes the events it collected before releasing it, so each game's
    /// revisions reach every stream in order; then applies the presence changes ([`presence_changed`]).
    pub fn update<R>(&self, state: &AppState, change: impl FnOnce(&mut Games, &mut Outbox) -> R) -> R {
        let (result, places) = self.inner.update(change, |audience, event| {
            state.events.publish(audience, event);
        });
        for change in places {
            presence_changed(state, &change.account, &change.name, change.place);
        }
        result
    }

    /// Reads the games.
    pub fn read<R>(&self, read: impl FnOnce(&Games) -> R) -> R {
        self.inner.read(read)
    }

    /// The game `account` is in, if any (presence: in staging or in game).
    pub fn game_of(&self, account: &Id) -> Option<Id> {
        self.read(|games| games.game_of(account).cloned())
    }
}

impl From<RoomError> for ApiError {
    fn from(error: RoomError) -> Self {
        match error {
            RoomError::Refused(problem) => Self::Problem(problem),
            RoomError::Internal(message) => Self::Internal(message),
        }
    }
}

/// Takes `account` out of its game, as if it had left (for a session that ends: sign-out, a ban). A host's game is
/// dissolved.
pub async fn remove_account(state: &AppState, account: &Id) {
    let dissolved = state.games.update(state, |games, out| games.leave(account, RemovalReason::HostLeft, out));
    if let Some(game) = dissolved {
        game_ended(state, &game).await;
    }
}

/// The single call site for presence: `account` is now at `place` (`None`: in no game).
fn presence_changed(state: &AppState, account: &Id, name: &str, place: Option<GamePlace>) {
    crate::social::social(state).set_game(account, name, place);
}

/// What follows a game's end outside the store: its relay closes, its files are released.
async fn game_ended(state: &AppState, game: &Id) {
    state.relay.close_game(game);
    if let Err(error) = files::release_game(state, game).await {
        tracing::warn!(%game, ?error, "releasing a game's files");
    }
}

/// The game routes (JSON bodies, under the server's body limit).
pub fn routes() -> Router<AppState> {
    handlers::routes()
}

/// The file routes, with their own body limit (`max_file_bytes`): merged outside the JSON body limit.
pub fn file_routes() -> Router<AppState> {
    files::routes()
}

/// Query parameters: a malformed query is `invalid` (422).
pub struct Params<T>(pub T);

impl<S: Send + Sync, T: DeserializeOwned> FromRequestParts<S> for Params<T> {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        match axum::extract::Query::<T>::from_request_parts(parts, state).await {
            Ok(axum::extract::Query(value)) => Ok(Self(value)),
            Err(rejection) => Err(ApiError::with_detail(ProblemCode::Invalid, rejection.body_text())),
        }
    }
}

/// A game id from a path: one that cannot be an id names no game.
fn game_id(text: &str) -> Result<Id, ApiError> {
    text.parse().map_err(|_| ProblemCode::NotFound.into())
}

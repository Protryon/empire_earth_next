//! Rooms, chat, whispers, presence, friends, ignore, reports and the event stream: `/v1/rooms...`,
//! `/v1/users...`, `/v1/friends...`, `/v1/ignored/...`, `/v1/reports`, `GET /v1/events`.
//!
//! Rooms and presence are in memory ([`store`]); friends, ignore lists and reports are in PostgreSQL
//! (`migrations/0003_social.sql`). Chat is never stored: a line is an event to its audience and nothing more.
//!
//! - Presence: a user is present while an event stream is open, and for [`SocialConfig::presence_grace`] after
//!   the last one closes (a reconnect within it changes nothing); then they leave their room and go offline. The
//!   spec's `Presence` has no `offline`, so an absent user is shown as `away` ([`store::offline`]).
//! - Ignore: whoever ignores the sender receives none of their lines. A whisper to someone who ignores the sender
//!   is accepted (202) and dropped, so the sender cannot tell.

mod chat;
mod rooms;
mod store;
mod stream;
mod users;

use std::time::Duration;

use axum::routing::{get, post, put};
use axum::Router;
use ee_lobby_api::{Id, ProblemCode};

use crate::error::{ApiError, ApiResult};
use crate::state::AppState;

pub use store::{offline, social, GamePlace, Social, SocialStore};

/// The settings of rooms, chat and presence.
#[derive(Debug, Clone)]
pub struct SocialConfig {
    /// The official rooms, made at start-up and never removed.
    pub default_rooms: Vec<String>,
    /// How long a user stays present after their last event stream closed.
    pub presence_grace: Duration,
    /// The chat lines (room lines and whispers together) an account may send at once.
    pub chat_burst: u32,
    /// Then one more line per this interval.
    pub chat_interval: Duration,
    /// The event stream's keep-alive comment interval.
    pub keep_alive: Duration,
    /// The most users `GET /v1/users` returns.
    pub user_search_limit: u32,
}

impl Default for SocialConfig {
    fn default() -> Self {
        Self {
            default_rooms: vec!["General".to_owned()],
            presence_grace: Duration::from_secs(10),
            chat_burst: 5,
            chat_interval: Duration::from_secs(1),
            keep_alive: Duration::from_secs(15),
            user_search_limit: 50,
        }
    }
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/v1/rooms", get(rooms::list).post(rooms::create))
        .route("/v1/rooms/{room_id}/members", get(rooms::members).post(rooms::join))
        .route("/v1/rooms/{room_id}/members/me", axum::routing::delete(rooms::leave))
        .route("/v1/rooms/{room_id}/messages", post(chat::room_message))
        .route("/v1/users/{user_id}/messages", post(chat::whisper))
        .route("/v1/users", get(users::find))
        .route("/v1/friends", get(users::friends))
        .route("/v1/friends/{user_id}", put(users::add_friend).delete(users::remove_friend))
        .route("/v1/ignored/{user_id}", put(users::ignore).delete(users::unignore))
        .route("/v1/reports", post(users::report))
        .route("/v1/events", get(stream::events))
}

/// An id from the path: one that cannot be an id names nothing (`not_found`).
fn path_id(text: &str) -> ApiResult<Id> {
    text.parse().map_err(|_| ApiError::from(ProblemCode::NotFound))
}

/// The name of an account, or `not_found`.
async fn account_name(state: &AppState, account: &Id) -> ApiResult<String> {
    let name: Option<String> = sqlx::query_scalar("SELECT name FROM accounts WHERE id = $1")
        .bind(account.as_str())
        .fetch_optional(&state.db)
        .await?;
    name.ok_or_else(|| ProblemCode::NotFound.into())
}

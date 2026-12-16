//! Rooms, chat, whispers, presence, friends, ignore, reports and the event stream: `/v1/rooms...`,
//! `/v1/users...`, `/v1/friends...`, `/v1/ignored/...`, `/v1/reports`, `GET /v1/events`.

use axum::Router;

use crate::state::AppState;

/// Rooms, their members and everyone's presence (in memory).
#[derive(Clone, Default)]
pub struct SocialStore {}

pub fn routes() -> Router<AppState> {
    Router::new()
}

//! The game list, staging and files: `/v1/games...` (but the relay), `/v1/files/{sha256}`.

use axum::Router;

use crate::state::AppState;

/// Listed games and their staging rooms (in memory).
#[derive(Clone, Default)]
pub struct GameStore {}

pub fn routes() -> Router<AppState> {
    Router::new()
}

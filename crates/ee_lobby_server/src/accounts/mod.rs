//! Accounts, sessions and server info: `POST /v1/accounts`, `GET`/`PATCH /v1/accounts/me`,
//! `POST`/`DELETE /v1/session`, `GET /v1/info`.

use axum::Router;

use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
}

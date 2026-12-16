//! The lobby service (docs/progress/lobby-protocol-plan.md, "The server"): accounts, the lobby, the game list,
//! staging, files and the relay over one HTTPS origin, on axum and PostgreSQL, speaking the `ee_lobby_api` types.
//!
//! The core (this file, [`auth`], [`error`], [`events`], [`state`], [`config`], [`ids`], [`mail`]) is shared; each area owns
//! its module and its routes: [`accounts`] (accounts, sessions, server info), [`social`] (rooms, chat, presence,
//! friends, the event stream), [`games`] (the game list, staging, files) and [`relay`] (the game traffic).

pub mod accounts;
pub mod auth;
pub mod config;
pub mod error;
pub mod events;
pub mod games;
pub mod ids;
pub mod mail;
pub mod relay;
pub mod social;
pub mod state;

use axum::routing::get;
use axum::Router;
use tower_http::limit::RequestBodyLimitLayer;
use tower_http::trace::TraceLayer;

pub use config::ServerConfig;
pub use error::{ApiError, ApiResult};
pub use state::AppState;

/// The schema migrations (`migrations/`), applied at start-up.
pub static MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!();

/// The whole service as one router.
pub fn app(state: AppState) -> Router {
    let body_limit = state.config.max_body_bytes;
    Router::new()
        .route("/healthz", get(|| async { "ok" }))
        .merge(accounts::routes())
        .merge(social::routes())
        .merge(games::routes())
        .merge(relay::routes())
        .fallback(|| async { ApiError::from(ee_lobby_api::ProblemCode::NotFound) })
        .layer(RequestBodyLimitLayer::new(body_limit))
        // Uploaded files have their own, larger limit (`max_file_bytes`), outside the JSON body limit.
        .merge(games::file_routes())
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

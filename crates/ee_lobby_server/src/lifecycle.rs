//! The server's life around the routes: logging, what runs at start-up and beside the service (the maintenance
//! task, the admin listener), and what follows a session's end.

use ee_lobby_api::event::{SessionEndReason, SessionEndedEvent};
use ee_lobby_api::{Event, Id};
use tracing_subscriber::EnvFilter;

use crate::events::Audience;
use crate::metrics::MetricsExposure;
use crate::state::AppState;

/// Cloudflare's request body limit on its free plan: uploads behind it must stay below.
pub const CLOUDFLARE_BODY_LIMIT: u64 = 100 * 1024 * 1024;

/// Starts logging to stderr: `RUST_LOG` filters (default `info`); `json` writes one JSON object per line
/// (`EE_LOBBY_LOG_FORMAT=json`).
pub fn init_logging(json: bool) {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    let builder = tracing_subscriber::fmt().with_writer(std::io::stderr).with_env_filter(filter);
    if json {
        builder.json().flatten_event(true).init();
    } else {
        builder.init();
    }
}

/// Start-up after the migrations, before serving: releases the previous run's file references, starts the
/// maintenance task and, when configured, the admin listener (`/metrics`, `/healthz`, `/readyz`).
pub async fn start(state: &AppState) -> Result<(), Box<dyn std::error::Error>> {
    let config = &state.config;
    if config.trusted_proxies.includes_cloudflare() && config.max_file_bytes >= CLOUDFLARE_BODY_LIMIT {
        tracing::warn!(max = config.max_file_bytes, "EE_LOBBY_MAX_FILE_BYTES is over Cloudflare's 100 MB body limit");
    }
    let released = crate::maintenance::release_previous_run(state).await.map_err(|error| format!("{error:?}"))?;
    if released > 0 {
        tracing::info!(released, "released the previous run's file references");
    }
    crate::maintenance::spawn(state.clone());
    if let MetricsExposure::Listen(address) = config.metrics {
        let listener = tokio::net::TcpListener::bind(address).await?;
        tracing::info!(address = %listener.local_addr()?, "admin listener (metrics)");
        let router = crate::metrics::admin_routes(state.clone());
        tokio::spawn(async move {
            if let Err(error) = axum::serve(listener, router).await {
                tracing::error!(%error, "admin listener failed");
            }
        });
    }
    Ok(())
}

/// A session ended (sign-out): see [`end_session`].
pub async fn on_session_ended(state: &AppState, account: &Id) {
    end_session(state, account, None).await;
}

/// A session ended for `reason` (`None`: signed out): the account leaves its game (a host's game is dissolved),
/// its room and the presence list, and its open event streams get `session_ended` and close.
pub async fn end_session(state: &AppState, account: &Id, reason: Option<SessionEndReason>) {
    crate::games::remove_account(state, account).await;
    crate::social::social(state).end_session(account);
    state.events.publish(Audience::account(account), Event::SessionEnded(SessionEndedEvent { reason }));
}

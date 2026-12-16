//! `ee-lobby-server`: the lobby service as one binary. Settings from `EE_LOBBY_*` (see [`ServerConfig::from_env`]).

use std::sync::Arc;

use ee_lobby_server::mail::SmtpMailer;
use ee_lobby_server::{app, AppState, ServerConfig, MIGRATOR};
use sqlx::postgres::PgPoolOptions;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_env_filter(EnvFilter::from_default_env().add_directive("info".parse()?))
        .init();
    let config = ServerConfig::from_env()?;
    let db = PgPoolOptions::new().max_connections(16).connect(&config.database_url).await?;
    MIGRATOR.run(&db).await?;

    let mut state = AppState::new(config, db);
    if let Some(settings) = state.config.mail.clone() {
        tracing::info!(from = %settings.from, "mail on: email verification and password reset");
        state = state.with_mailer(Arc::new(SmtpMailer::new(&settings)?));
    } else {
        tracing::info!("mail off (no EE_LOBBY_SMTP_URL): emails stay unverified; an admin resets passwords");
    }
    let listener = tokio::net::TcpListener::bind(state.config.listen).await?;
    tracing::info!(address = %listener.local_addr()?, "listening");
    axum::serve(listener, app(state))
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await?;
    Ok(())
}

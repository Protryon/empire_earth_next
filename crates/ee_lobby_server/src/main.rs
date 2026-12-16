//! `ee-lobby-server`: the lobby service as one binary. Settings from `EE_LOBBY_*` (see [`ServerConfig::from_env`]).

use ee_lobby_server::{app, AppState, ServerConfig, MIGRATOR};
use sqlx::postgres::PgPoolOptions;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt().with_env_filter(EnvFilter::from_default_env().add_directive("info".parse()?)).init();
    let config = ServerConfig::from_env()?;
    let db = PgPoolOptions::new().max_connections(16).connect(&config.database_url).await?;
    MIGRATOR.run(&db).await?;
    let listener = tokio::net::TcpListener::bind(config.listen).await?;
    tracing::info!(address = %listener.local_addr()?, "listening");
    axum::serve(listener, app(AppState::new(config, db)))
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await?;
    Ok(())
}

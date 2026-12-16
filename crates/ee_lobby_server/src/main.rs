//! `ee-lobby-server`: the lobby service as one binary. Settings from `EE_LOBBY_*` (see [`ServerConfig::from_env`]).
//!
//! With no arguments (or `serve`) it serves; `admin <command> <name>` runs an admin command on the database and
//! exits ([`ee_lobby_server::accounts::admin`]).

use std::sync::Arc;

use ee_lobby_server::accounts::admin::{self, AdminError, Command};
use ee_lobby_server::mail::SmtpMailer;
use ee_lobby_server::{app, AppState, ServerConfig, MIGRATOR};
use sqlx::postgres::PgPoolOptions;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> std::process::ExitCode {
    match run().await {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("ee-lobby-server: {error}");
            std::process::ExitCode::FAILURE
        }
    }
}

async fn run() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_env_filter(EnvFilter::from_default_env().add_directive("info".parse()?))
        .init();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let admin_command = match args.split_first() {
        None => None,
        Some((first, [])) if first == "serve" => None,
        Some((first, rest)) if first == "admin" => Some(Command::parse(rest)?),
        Some(_) => return Err(AdminError::Usage(admin::USAGE.to_owned()).into()),
    };
    let config = ServerConfig::from_env()?;
    let db = PgPoolOptions::new().max_connections(16).connect(&config.database_url).await?;
    MIGRATOR.run(&db).await?;

    if let Some(command) = admin_command {
        let state = AppState::new(config, db);
        let report = admin::run(&state, command, std::io::stdin().lock()).await?;
        println!("{report}");
        return Ok(());
    }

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

//! Retention and sweeps (the owner's decisions, 2026-12-16): a background task deletes expired access and refresh
//! tokens, reports older than [`MaintenanceConfig::report_retention`] and files unused for
//! [`MaintenanceConfig::file_retention`], and prunes the rate limiter's idle buckets.
//!
//! A file is in use while a game uploaded it for (`file_games`) or a live game names it; each use stamps
//! `files.last_used_at`. Games live in memory, so at start-up the `file_games` rows of the previous run's games are
//! released ([`release_previous_run`]) and their files start their retention then.

use std::time::Duration;

use tokio::task::JoinHandle;

use crate::error::ApiResult;
use crate::state::AppState;

/// The maintenance task's timings and the retention periods.
#[derive(Debug, Clone)]
pub struct MaintenanceConfig {
    /// `EE_LOBBY_SWEEP_INTERVAL_SECS`: how often the database is swept.
    pub sweep_interval: Duration,
    /// How often the rate limiter's refilled buckets are forgotten.
    pub prune_interval: Duration,
    /// `EE_LOBBY_REPORT_RETENTION_DAYS`: how long a report is kept.
    pub report_retention: Duration,
    /// `EE_LOBBY_FILE_RETENTION_DAYS`: how long a file is kept after its last use.
    pub file_retention: Duration,
}

const DAY: Duration = Duration::from_secs(24 * 60 * 60);

impl Default for MaintenanceConfig {
    fn default() -> Self {
        Self {
            sweep_interval: Duration::from_secs(60 * 60),
            prune_interval: Duration::from_secs(60),
            report_retention: 90 * DAY,
            file_retention: 30 * DAY,
        }
    }
}

impl MaintenanceConfig {
    /// `days` as a duration (the environment's unit).
    pub fn days(days: u64) -> Duration {
        DAY * u32::try_from(days).unwrap_or(u32::MAX)
    }
}

/// What a sweep deleted.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SweepReport {
    pub access_tokens: u64,
    pub refresh_tokens: u64,
    pub reports: u64,
    pub files: u64,
}

/// An interval as PostgreSQL reads it (whole seconds).
fn seconds(duration: Duration) -> f64 {
    duration.as_secs() as f64
}

/// One sweep: expired tokens, old reports, unused files.
pub async fn sweep(state: &AppState) -> ApiResult<SweepReport> {
    let access_tokens =
        sqlx::query("DELETE FROM access_tokens WHERE expires_at <= now()").execute(&state.db).await?.rows_affected();
    let refresh_tokens =
        sqlx::query("DELETE FROM refresh_tokens WHERE expires_at <= now()").execute(&state.db).await?.rows_affected();
    let reports = sqlx::query("DELETE FROM reports WHERE created_at <= now() - make_interval(secs => $1)")
        .bind(seconds(state.config.maintenance.report_retention))
        .execute(&state.db)
        .await?
        .rows_affected();
    let files = sweep_files(state).await?;
    Ok(SweepReport { access_tokens, refresh_tokens, reports, files })
}

/// Deletes every file no game uploaded for, no live game names, and unused for the retention period, from the
/// database and the disk. Returns how many went.
pub async fn sweep_files(state: &AppState) -> ApiResult<u64> {
    let named = state.games.read(crate::games::store::Games::named_files);
    let removed: Vec<String> = sqlx::query_scalar(
        "DELETE FROM files f WHERE NOT EXISTS (SELECT 1 FROM file_games g WHERE g.sha256 = f.sha256) \
         AND NOT (f.sha256 = ANY($1)) AND f.last_used_at <= now() - make_interval(secs => $2) RETURNING f.sha256",
    )
    .bind(&named)
    .bind(seconds(state.config.maintenance.file_retention))
    .fetch_all(&state.db)
    .await?;
    for hash in &removed {
        match tokio::fs::remove_file(state.config.files_dir.join(hash)).await {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => tracing::warn!(%hash, %error, "removing an unused file"),
        }
    }
    Ok(removed.len() as u64)
}

/// Marks files as used now (their retention starts again).
pub async fn touch_files(state: &AppState, hashes: &[String]) -> ApiResult<()> {
    if !hashes.is_empty() {
        sqlx::query("UPDATE files SET last_used_at = now() WHERE sha256 = ANY($1)")
            .bind(hashes)
            .execute(&state.db)
            .await?;
    }
    Ok(())
}

/// Start-up: the games of a previous run are gone (games live in memory), so the files they uploaded are released
/// and start their retention now. Returns how many references went. Call it before serving.
pub async fn release_previous_run(state: &AppState) -> ApiResult<u64> {
    let released: Vec<String> =
        sqlx::query_scalar("DELETE FROM file_games RETURNING sha256").fetch_all(&state.db).await?;
    let mut hashes = released.clone();
    hashes.sort();
    hashes.dedup();
    touch_files(state, &hashes).await?;
    Ok(released.len() as u64)
}

/// Runs the maintenance task until the runtime stops: a sweep now and every `sweep_interval`, a prune of the rate
/// limiter every `prune_interval`. A failed sweep is logged and retried at the next interval.
pub fn spawn(state: AppState) -> JoinHandle<()> {
    tokio::spawn(async move {
        let config = state.config.maintenance.clone();
        let mut sweeps = tokio::time::interval(config.sweep_interval);
        let mut prunes = tokio::time::interval(config.prune_interval);
        sweeps.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        prunes.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            tokio::select! {
                _ = sweeps.tick() => match sweep(&state).await {
                    Ok(report) if report != SweepReport::default() => tracing::info!(?report, "swept"),
                    Ok(_) => {}
                    Err(error) => tracing::warn!(?error, "sweep failed"),
                },
                _ = prunes.tick() => state.limits.prune(),
            }
        }
    })
}

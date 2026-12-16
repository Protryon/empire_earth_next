//! Files (scenarios, saved games), content-addressed by SHA-256: hasFile (`HEAD`), uploadFile (`PUT`, the game's
//! host), downloadFile (`GET`, with ranges).
//!
//! A file is stored on disk as `<files_dir>/<sha256>` (written to a temporary file, checked, then renamed) with a
//! row in `files`; `file_games` records the games it was uploaded for. A file lives as long as a game uploaded it
//! for or a live game names it, then for the retention period ([`release_game`], [`crate::maintenance`]); each use
//! (an upload, a download, a game's end) stamps `files.last_used_at`. Downloading the file a player's game names
//! marks that player's slot `hasFiles`.

use std::path::PathBuf;

use axum::body::Body;
use axum::extract::{Path, Request, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;
use ee_lobby_api::{Id, ProblemCode, Sha256};
use futures_util::StreamExt;
use serde::Deserialize;
use sha2::Digest;
use tokio::io::AsyncWriteExt;
use tower::ServiceExt;
use tower_http::services::ServeFile;

use super::store::Phase;
use super::Params;
use crate::auth::Caller;
use crate::error::{ApiError, ApiResult};
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new().route("/v1/files/{sha256}", get(download_file).head(has_file).put(upload_file))
}

/// The hash in a path; anything else is `invalid`.
fn hash(text: &str) -> ApiResult<Sha256> {
    Ok(text.parse()?)
}

fn file_path(state: &AppState, hash: &Sha256) -> PathBuf {
    state.config.files_dir.join(hash.as_str())
}

/// A stored file's size, if the server has it.
async fn stored_size(state: &AppState, hash: &Sha256) -> ApiResult<Option<i64>> {
    Ok(sqlx::query_scalar("SELECT size FROM files WHERE sha256 = $1")
        .bind(hash.as_str())
        .fetch_optional(&state.db)
        .await?)
}

/// Whether the server has the file.
pub async fn is_stored(state: &AppState, hash: &Sha256) -> ApiResult<bool> {
    Ok(stored_size(state, hash).await?.is_some())
}

/// `HEAD /v1/files/{sha256}`: 200 with the size when stored, 404 otherwise.
async fn has_file(State(state): State<AppState>, _caller: Caller, Path(text): Path<String>) -> ApiResult<Response> {
    let size = stored_size(&state, &hash(&text)?).await?.ok_or(ProblemCode::NotFound)?;
    Ok((StatusCode::OK, [(header::CONTENT_LENGTH, size.to_string())]).into_response())
}

/// `PUT /v1/files/{sha256}?gameId=`: the query.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct UploadQuery {
    game_id: Id,
}

/// A temporary file, removed unless kept.
struct TempFile {
    path: PathBuf,
    keep: bool,
}

impl Drop for TempFile {
    fn drop(&mut self) {
        if !self.keep {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

fn io_error(error: std::io::Error) -> ApiError {
    ApiError::Internal(format!("files: {error}"))
}

/// `PUT /v1/files/{sha256}?gameId=`: the game's host uploads its scenario or saved game. The body must hash to the
/// path's SHA-256 (`invalid`) and fit `max_file_bytes` (`too_large`). A file the server has already is not read again.
async fn upload_file(
    State(state): State<AppState>,
    caller: Caller,
    Path(text): Path<String>,
    Params(UploadQuery { game_id }): Params<UploadQuery>,
    headers: HeaderMap,
    body: Body,
) -> ApiResult<StatusCode> {
    let hash = hash(&text)?;
    state.games.read(|games| {
        let game = games.games.get(&game_id).ok_or(ProblemCode::NotFound)?;
        if game.is_host(&caller.account) {
            Ok(())
        } else {
            Err(ApiError::from(ProblemCode::Forbidden))
        }
    })?;
    let limit = state.config.max_file_bytes;
    let declared = headers.get(header::CONTENT_LENGTH).and_then(|value| value.to_str().ok()?.parse::<u64>().ok());
    if declared.is_some_and(|length| length > limit) {
        return Err(ProblemCode::TooLarge.into());
    }

    if !is_stored(&state, &hash).await? {
        let size = receive(&state, &hash, body).await?;
        let size = i64::try_from(size).map_err(|error| ApiError::Internal(error.to_string()))?;
        sqlx::query("INSERT INTO files (sha256, size, uploaded_by) VALUES ($1, $2, $3) ON CONFLICT DO NOTHING")
            .bind(hash.as_str())
            .bind(size)
            .bind(caller.account.as_str())
            .execute(&state.db)
            .await?;
    } else {
        crate::maintenance::touch_files(&state, &[hash.as_str().to_owned()]).await?;
    }
    sqlx::query("INSERT INTO file_games (sha256, game_id) VALUES ($1, $2) ON CONFLICT DO NOTHING")
        .bind(hash.as_str())
        .bind(game_id.as_str())
        .execute(&state.db)
        .await?;
    Ok(StatusCode::CREATED)
}

/// Streams `body` to a temporary file, hashing and counting it, and renames it to its address when it hashes to
/// `hash`. Returns its size.
async fn receive(state: &AppState, hash: &Sha256, body: Body) -> ApiResult<u64> {
    let dir = &state.config.files_dir;
    tokio::fs::create_dir_all(dir).await.map_err(io_error)?;
    let mut temp = TempFile { path: dir.join(format!(".upload-{}", crate::ids::new_id())), keep: false };
    let mut file = tokio::fs::File::create(&temp.path).await.map_err(io_error)?;
    let mut hasher = sha2::Sha256::new();
    let mut size = 0u64;
    let mut stream = body.into_data_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|error| ApiError::with_detail(ProblemCode::Invalid, error.to_string()))?;
        size += chunk.len() as u64;
        if size > state.config.max_file_bytes {
            return Err(ProblemCode::TooLarge.into());
        }
        hasher.update(&chunk);
        file.write_all(&chunk).await.map_err(io_error)?;
    }
    file.sync_all().await.map_err(io_error)?;
    drop(file);
    let actual = Sha256::from_digest(hasher.finalize().into());
    if actual != *hash {
        return Err(ApiError::with_detail(ProblemCode::Invalid, format!("the body's SHA-256 is {actual}")));
    }
    tokio::fs::rename(&temp.path, file_path(state, hash)).await.map_err(io_error)?;
    temp.keep = true;
    Ok(size)
}

/// `GET /v1/files/{sha256}`: the file, with `Range` support. A player whose game names this file now has it.
async fn download_file(
    State(state): State<AppState>,
    caller: Caller,
    Path(text): Path<String>,
    request: Request,
) -> ApiResult<Response> {
    let hash = hash(&text)?;
    if !is_stored(&state, &hash).await? {
        return Err(ProblemCode::NotFound.into());
    }
    let response = ServeFile::new(file_path(&state, &hash))
        .oneshot(request)
        .await
        .map_err(|error| ApiError::Internal(format!("files: {error}")))?;
    if response.status().is_success() {
        crate::maintenance::touch_files(&state, &[hash.as_str().to_owned()]).await?;
        mark_has_files(&state, &caller.account, &hash);
    }
    Ok(response.map(Body::new))
}

/// Marks `account`'s slot as having the file, if its game (in staging) names `hash`.
fn mark_has_files(state: &AppState, account: &Id, hash: &Sha256) {
    state.games.update(state, |games, out| {
        let Some(game_id) = games.member_of.get(account).cloned() else { return };
        let Some(game) = games.games.get_mut(&game_id) else { return };
        if game.phase != Phase::Staging || game.file() != Some(hash) {
            return;
        }
        let Some(index) = game.slot_of(account) else { return };
        if !game.slots[index].has_files {
            game.slots[index].has_files = true;
            games.changed(&game_id, out);
        }
    });
}

/// A game ended: forgets which files it uploaded (their last use is now) and deletes the files whose retention is
/// over ([`crate::maintenance::sweep_files`]; with a zero retention, every file no game uses any more).
pub async fn release_game(state: &AppState, game: &Id) -> ApiResult<()> {
    let released: Vec<String> = sqlx::query_scalar("DELETE FROM file_games WHERE game_id = $1 RETURNING sha256")
        .bind(game.as_str())
        .fetch_all(&state.db)
        .await?;
    crate::maintenance::touch_files(state, &released).await?;
    crate::maintenance::sweep_files(state).await?;
    Ok(())
}

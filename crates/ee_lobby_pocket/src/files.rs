//! The game's files (the saved game), content-addressed by SHA-256 and kept in memory: hasFile (`HEAD`),
//! uploadFile (`PUT`, the host), downloadFile (`GET`, whole files). Downloading the file the game names marks the
//! player's slot `hasFiles`.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::body::Body as RawBody;
use axum::extract::{Path, Request, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;
use bytes::{Bytes, BytesMut};
use ee_lobby_api::{Id, ProblemCode, Sha256};
use futures_util::{stream, StreamExt};
use serde::Deserialize;
use sha2::Digest;

use crate::auth::Caller;
use crate::error::{ApiError, ApiResult, Params};
use crate::state::Pocket;

/// The longest a refused upload is still read.
const READ_REFUSED: Duration = Duration::from_secs(10);

/// The routes; an upload may have `max_file_bytes`.
pub(crate) fn routes(max_file_bytes: u64) -> Router<Pocket> {
    Router::new()
        .route("/v1/files/{sha256}", get(download_file).head(has_file).put(upload_file))
        .layer(middleware::from_fn(move |request, next| read_to_end(max_file_bytes, request, next)))
}

/// Reads what a refusal left of the body, up to the size of a file, before the answer goes out. A connection closed on
/// a sender that is still writing is aborted, and the sender then never sees the reason.
async fn read_to_end(mut unread: u64, request: Request, next: Next) -> Response {
    let (parts, body) = request.into_parts();
    let body = Arc::new(Mutex::new(body.into_data_stream()));
    let shared = body.clone();
    let chunks = stream::poll_fn(move |cx| shared.lock().expect("body poisoned").poll_next_unpin(cx));
    let response = next.run(Request::from_parts(parts, RawBody::from_stream(chunks))).await;
    let mut rest = stream::poll_fn(move |cx| body.lock().expect("body poisoned").poll_next_unpin(cx));
    let read = async {
        while let Some(Ok(chunk)) = rest.next().await {
            let Some(left) = unread.checked_sub(chunk.len() as u64) else { break };
            unread = left;
        }
    };
    let _ = tokio::time::timeout(READ_REFUSED, read).await;
    response
}

fn hash(text: &str) -> ApiResult<Sha256> {
    Ok(text.parse()?)
}

fn stored(pocket: &Pocket, hash: &Sha256) -> Option<Bytes> {
    pocket.files.lock().expect("files poisoned").get(hash).cloned()
}

/// Whether the file is stored.
pub(crate) fn is_stored(pocket: &Pocket, hash: &Sha256) -> bool {
    pocket.files.lock().expect("files poisoned").contains_key(hash)
}

/// `HEAD /v1/files/{sha256}`: 200 with the size when stored, 404 otherwise.
async fn has_file(State(pocket): State<Pocket>, _caller: Caller, Path(text): Path<String>) -> ApiResult<Response> {
    let data = stored(&pocket, &hash(&text)?).ok_or(ProblemCode::NotFound)?;
    Ok((StatusCode::OK, [(header::CONTENT_LENGTH, data.len().to_string())]).into_response())
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct UploadQuery {
    game_id: Id,
}

/// `PUT /v1/files/{sha256}?gameId=`: the host stores its saved game. The body must hash to the path's SHA-256
/// (`invalid`) and fit `max_file_bytes` (`too_large`). When `max_files` are kept, the ones the game no longer names
/// go first.
async fn upload_file(
    State(pocket): State<Pocket>,
    caller: Caller,
    Path(text): Path<String>,
    Params(UploadQuery { game_id }): Params<UploadQuery>,
    headers: HeaderMap,
    body: RawBody,
) -> ApiResult<StatusCode> {
    let hash = hash(&text)?;
    pocket.games.read(|games| games.check_upload(&game_id, &caller.member.id))?;
    let limit = pocket.config.limits.max_file_bytes;
    let declared = headers.get(header::CONTENT_LENGTH).and_then(|value| value.to_str().ok()?.parse::<u64>().ok());
    if declared.is_some_and(|length| length > limit) {
        return Err(ProblemCode::TooLarge.into());
    }
    if is_stored(&pocket, &hash) {
        return Ok(StatusCode::CREATED);
    }
    let mut data = BytesMut::new();
    let mut hasher = sha2::Sha256::new();
    let mut stream = body.into_data_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|error| ApiError::with_detail(ProblemCode::Invalid, error.to_string()))?;
        if data.len() as u64 + chunk.len() as u64 > limit {
            return Err(ProblemCode::TooLarge.into());
        }
        hasher.update(&chunk);
        data.extend_from_slice(&chunk);
    }
    let actual = Sha256::from_digest(hasher.finalize().into());
    if actual != hash {
        return Err(ApiError::with_detail(ProblemCode::Invalid, format!("the body's SHA-256 is {actual}")));
    }
    let named = pocket.games.read(|games| games.named_files());
    let mut files = pocket.files.lock().expect("files poisoned");
    if files.len() >= pocket.config.limits.max_files {
        files.retain(|stored, _| named.iter().any(|name| name == stored.as_str()));
    }
    if files.len() >= pocket.config.limits.max_files {
        return Err(ApiError::with_detail(ProblemCode::TooLarge, "the lobby keeps no more files"));
    }
    files.insert(hash, data.freeze());
    Ok(StatusCode::CREATED)
}

/// `GET /v1/files/{sha256}`: the file. A player whose game names this file now has it.
async fn download_file(State(pocket): State<Pocket>, caller: Caller, Path(text): Path<String>) -> ApiResult<Response> {
    let hash = hash(&text)?;
    let data = stored(&pocket, &hash).ok_or(ProblemCode::NotFound)?;
    let member = caller.member.id.clone();
    pocket.update(|games, out| games.mark_has_files(&member, &hash, out));
    Ok(([(header::CONTENT_TYPE, "application/octet-stream")], data).into_response())
}

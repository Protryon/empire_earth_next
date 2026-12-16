//! `/v1/rooms`: list, create, members, join, leave.

use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::Json;
use ee_lobby_api::{CreateRoom, JoinRoom, ProblemCode, Room, UserSummary};

use super::{path_id, social};
use crate::auth::Caller;
use crate::error::{ApiError, ApiResult, Valid};
use crate::state::AppState;

/// `GET /v1/rooms`.
pub async fn list(State(state): State<AppState>, _caller: Caller) -> Json<Vec<Room>> {
    Json(social(&state).rooms())
}

/// `POST /v1/rooms`: the creator joins it (201).
pub async fn create(
    State(state): State<AppState>,
    caller: Caller,
    Valid(body): Valid<CreateRoom>,
) -> ApiResult<(StatusCode, Json<Room>)> {
    let room = social(&state).create_room(&caller.account, &caller.name, &body.name, body.password.as_deref())?;
    Ok((StatusCode::CREATED, Json(room)))
}

/// `GET /v1/rooms/{roomId}/members`.
pub async fn members(
    State(state): State<AppState>,
    _caller: Caller,
    Path(room): Path<String>,
) -> ApiResult<Json<Vec<UserSummary>>> {
    Ok(Json(social(&state).members(&path_id(&room)?)?))
}

/// `POST /v1/rooms/{roomId}/members`: the body is optional (`JoinRoom`, `null` or nothing).
pub async fn join(
    State(state): State<AppState>,
    caller: Caller,
    Path(room): Path<String>,
    body: Bytes,
) -> ApiResult<StatusCode> {
    let room = path_id(&room)?;
    let body: Option<JoinRoom> = if body.iter().all(u8::is_ascii_whitespace) {
        None
    } else {
        serde_json::from_slice(&body).map_err(|error| ApiError::with_detail(ProblemCode::Invalid, error.to_string()))?
    };
    let password = body.and_then(|body| body.password);
    social(&state).join_room(&caller.account, &caller.name, &room, password.as_deref())?;
    Ok(StatusCode::NO_CONTENT)
}

/// `DELETE /v1/rooms/{roomId}/members/me`: leaving a room one is not in (or that is gone) is done already.
pub async fn leave(State(state): State<AppState>, caller: Caller, Path(room): Path<String>) -> StatusCode {
    if let Ok(room) = room.parse() {
        social(&state).leave_room(&caller.account, &room);
    }
    StatusCode::NO_CONTENT
}

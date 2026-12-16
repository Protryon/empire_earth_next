//! Users: the name search, friends, the ignore list and reports (PostgreSQL), with presence from the store.

use axum::extract::rejection::QueryRejection;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::Json;
use ee_lobby_api::lobby::{ReportReason, UserQuery};
use ee_lobby_api::{Id, ProblemCode, Report, UserSummary, Validate};

use super::{account_name, path_id, social};
use crate::auth::Caller;
use crate::error::{ApiError, ApiResult, Valid};
use crate::state::AppState;

/// `(id, name)` rows as summaries with each user's presence now.
fn summaries(state: &AppState, rows: Vec<(String, String)>) -> Vec<UserSummary> {
    let social = social(state);
    rows.into_iter().filter_map(|(id, name)| id.parse::<Id>().ok().map(|id| social.summary(&id, &name))).collect()
}

/// `GET /v1/users?name=`: users whose name contains the text, in any case; names starting with it first.
pub async fn find(
    State(state): State<AppState>,
    _caller: Caller,
    query: Result<Query<UserQuery>, QueryRejection>,
) -> ApiResult<Json<Vec<UserSummary>>> {
    let Query(query) = query.map_err(|rejection| ApiError::with_detail(ProblemCode::Invalid, rejection.body_text()))?;
    query.validate()?;
    let rows: Vec<(String, String)> = sqlx::query_as(
        "SELECT id, name FROM accounts WHERE strpos(lower(name), lower($1)) > 0 \
         ORDER BY strpos(lower(name), lower($1)) <> 1, lower(name), id LIMIT $2",
    )
    .bind(&query.name)
    .bind(i64::from(state.config.social.user_search_limit))
    .fetch_all(&state.db)
    .await?;
    Ok(Json(summaries(&state, rows)))
}

/// `GET /v1/friends`: the caller's friends with their presence, by name.
pub async fn friends(State(state): State<AppState>, caller: Caller) -> ApiResult<Json<Vec<UserSummary>>> {
    let rows: Vec<(String, String)> = sqlx::query_as(
        "SELECT a.id, a.name FROM friends f JOIN accounts a ON a.id = f.friend_id \
         WHERE f.account_id = $1 ORDER BY lower(a.name), a.id",
    )
    .bind(caller.account.as_str())
    .fetch_all(&state.db)
    .await?;
    Ok(Json(summaries(&state, rows)))
}

/// The other account a friend, ignore or report request names: `not_found` if unknown, `invalid` if oneself.
async fn other_account(state: &AppState, caller: &Caller, user: &str) -> ApiResult<Id> {
    let user = path_id(user)?;
    if user == caller.account {
        return Err(ApiError::with_detail(ProblemCode::Invalid, "the caller's own account"));
    }
    account_name(state, &user).await?;
    Ok(user)
}

/// `PUT /v1/friends/{userId}` (adding a friend twice is fine).
pub async fn add_friend(
    State(state): State<AppState>,
    caller: Caller,
    Path(user): Path<String>,
) -> ApiResult<StatusCode> {
    let user = other_account(&state, &caller, &user).await?;
    sqlx::query("INSERT INTO friends (account_id, friend_id) VALUES ($1, $2) ON CONFLICT DO NOTHING")
        .bind(caller.account.as_str())
        .bind(user.as_str())
        .execute(&state.db)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// `DELETE /v1/friends/{userId}` (removing someone who is not a friend is done already).
pub async fn remove_friend(
    State(state): State<AppState>,
    caller: Caller,
    Path(user): Path<String>,
) -> ApiResult<StatusCode> {
    sqlx::query("DELETE FROM friends WHERE account_id = $1 AND friend_id = $2")
        .bind(caller.account.as_str())
        .bind(&user)
        .execute(&state.db)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// `PUT /v1/ignored/{userId}`: no chat from them any more.
pub async fn ignore(State(state): State<AppState>, caller: Caller, Path(user): Path<String>) -> ApiResult<StatusCode> {
    let user = other_account(&state, &caller, &user).await?;
    sqlx::query("INSERT INTO ignored (account_id, ignored_id) VALUES ($1, $2) ON CONFLICT DO NOTHING")
        .bind(caller.account.as_str())
        .bind(user.as_str())
        .execute(&state.db)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// `DELETE /v1/ignored/{userId}`.
pub async fn unignore(
    State(state): State<AppState>,
    caller: Caller,
    Path(user): Path<String>,
) -> ApiResult<StatusCode> {
    sqlx::query("DELETE FROM ignored WHERE account_id = $1 AND ignored_id = $2")
        .bind(caller.account.as_str())
        .bind(&user)
        .execute(&state.db)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

fn reason_text(reason: ReportReason) -> &'static str {
    match reason {
        ReportReason::Abuse => "abuse",
        ReportReason::Cheating => "cheating",
        ReportReason::Spam => "spam",
        ReportReason::Name => "name",
        ReportReason::Other => "other",
    }
}

/// `POST /v1/reports`: recorded for the moderators (202).
pub async fn report(
    State(state): State<AppState>,
    caller: Caller,
    Valid(body): Valid<Report>,
) -> ApiResult<StatusCode> {
    let user = other_account(&state, &caller, body.user_id.as_str()).await?;
    sqlx::query("INSERT INTO reports (reporter_id, reported_id, reason, detail) VALUES ($1, $2, $3, $4)")
        .bind(caller.account.as_str())
        .bind(user.as_str())
        .bind(reason_text(body.reason))
        .bind(body.detail.as_deref())
        .execute(&state.db)
        .await?;
    Ok(StatusCode::ACCEPTED)
}

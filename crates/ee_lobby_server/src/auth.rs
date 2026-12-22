//! Access tokens and the [`Caller`] extractor: who is asking.
//!
//! An access token is an opaque bearer secret; the database keeps its SHA-256 and expiry (`access_tokens`). Refresh
//! tokens, passwords and the session endpoints are [`crate::accounts`]'s.

use axum::extract::FromRequestParts;
use axum::http::header::AUTHORIZATION;
use axum::http::request::Parts;
use ee_lobby_api::{Id, ProblemCode};
use time::OffsetDateTime;

use crate::error::{ApiError, ApiResult};
use crate::ids::{new_secret, secret_hash};
use crate::state::AppState;

/// The signed-in account a request comes from (a valid `Authorization: Bearer` access token).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Caller {
    pub account: Id,
    pub name: String,
}

/// A new access token for `account`, valid for the configured lifetime. Returns the secret (shown once).
pub async fn issue_access_token(state: &AppState, account: &Id) -> ApiResult<String> {
    let secret = new_secret();
    let expires = OffsetDateTime::now_utc() + state.config.access_token_ttl;
    sqlx::query("INSERT INTO access_tokens (token_hash, account_id, expires_at) VALUES ($1, $2, $3)")
        .bind(secret_hash(&secret))
        .bind(account.as_str())
        .bind(expires)
        .execute(&state.db)
        .await?;
    Ok(secret)
}

/// Ends every access token of `account` (sign-out, a ban).
pub async fn revoke_access_tokens(state: &AppState, account: &Id) -> ApiResult<()> {
    sqlx::query("DELETE FROM access_tokens WHERE account_id = $1").bind(account.as_str()).execute(&state.db).await?;
    Ok(())
}

/// The account behind an access token, if the token is known and current.
pub async fn verify_access_token(state: &AppState, secret: &str) -> ApiResult<Option<Caller>> {
    let row: Option<(String, String)> = sqlx::query_as(
        "SELECT a.id, a.name FROM access_tokens t JOIN accounts a ON a.id = t.account_id \
         WHERE t.token_hash = $1 AND t.expires_at > now()",
    )
    .bind(secret_hash(secret))
    .fetch_optional(&state.db)
    .await?;
    Ok(row.map(|(id, name)| Caller { account: id.parse().expect("stored ids are valid"), name }))
}

/// The bearer secret of a request, if it has one.
pub fn bearer(parts: &Parts) -> Option<&str> {
    let value = parts.headers.get(AUTHORIZATION)?.to_str().ok()?;
    let (scheme, token) = value.split_once(' ')?;
    scheme.eq_ignore_ascii_case("bearer").then_some(token.trim()).filter(|token| !token.is_empty())
}

impl FromRequestParts<AppState> for Caller {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, Self::Rejection> {
        let secret = bearer(parts).ok_or(ProblemCode::Unauthorized)?;
        verify_access_token(state, secret).await?.ok_or_else(|| ProblemCode::Unauthorized.into())
    }
}

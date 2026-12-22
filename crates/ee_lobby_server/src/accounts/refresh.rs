//! Refresh tokens: opaque secrets kept as SHA-256 (`refresh_tokens`), rotating, in families.
//!
//! A sign-in starts a family; each refresh revokes the token it used and issues the next one in the same family. A
//! revoked token presented again means two holders (a stolen token): the whole family is revoked, so neither can
//! refresh any more.

use ee_lobby_api::Id;
use time::OffsetDateTime;

use crate::error::{ApiError, ApiResult};
use crate::ids::{new_id, new_secret, secret_hash};
use crate::state::AppState;

/// A new refresh token for `account` in `family` (a new family when `None`). Returns the secret (shown once).
pub async fn issue(state: &AppState, account: &Id, family: Option<&str>) -> ApiResult<String> {
    let secret = new_secret();
    let family = family.map_or_else(|| new_id().as_str().to_owned(), str::to_owned);
    let expires = OffsetDateTime::now_utc() + state.config.refresh_token_ttl;
    // Expired tokens of the account are of no more use, not even to spot a replay.
    sqlx::query("DELETE FROM refresh_tokens WHERE account_id = $1 AND expires_at <= now()")
        .bind(account.as_str())
        .execute(&state.db)
        .await?;
    sqlx::query("INSERT INTO refresh_tokens (token_hash, account_id, family_id, expires_at) VALUES ($1, $2, $3, $4)")
        .bind(secret_hash(&secret))
        .bind(account.as_str())
        .bind(family)
        .bind(expires)
        .execute(&state.db)
        .await?;
    Ok(secret)
}

/// Spends a refresh token: revokes it and returns its account and family, or `None` when it is unknown, expired or
/// already spent (a replay, which revokes the whole family).
pub async fn spend(state: &AppState, secret: &str) -> ApiResult<Option<(Id, String)>> {
    let hash = secret_hash(secret);
    // One statement, so two refreshes racing with the same token cannot both win.
    let spent: Option<(String, String)> = sqlx::query_as(
        "UPDATE refresh_tokens SET revoked_at = now() \
         WHERE token_hash = $1 AND revoked_at IS NULL AND expires_at > now() \
         RETURNING account_id, family_id",
    )
    .bind(&hash)
    .fetch_optional(&state.db)
    .await?;
    if let Some((account, family)) = spent {
        let account = account.parse().map_err(|_| ApiError::Internal(format!("stored account id {account:?}")))?;
        return Ok(Some((account, family)));
    }
    let replayed: Option<(String,)> = sqlx::query_as(
        "SELECT family_id FROM refresh_tokens WHERE token_hash = $1 AND revoked_at IS NOT NULL AND expires_at > now()",
    )
    .bind(&hash)
    .fetch_optional(&state.db)
    .await?;
    if let Some((family,)) = replayed {
        tracing::warn!(%family, "a spent refresh token was presented again; its family is revoked");
        sqlx::query("UPDATE refresh_tokens SET revoked_at = now() WHERE family_id = $1 AND revoked_at IS NULL")
            .bind(&family)
            .execute(&state.db)
            .await?;
    }
    Ok(None)
}

/// Ends every refresh token of `account` (sign-out, a password change).
pub async fn revoke_all(state: &AppState, account: &Id) -> ApiResult<()> {
    sqlx::query("DELETE FROM refresh_tokens WHERE account_id = $1").bind(account.as_str()).execute(&state.db).await?;
    Ok(())
}

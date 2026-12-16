//! Mailed tokens (`mail_tokens`): one-use secrets for email verification and password reset, kept as SHA-256,
//! living [`crate::config::ServerConfig::mail_token_ttl`]. An account has at most one current token per purpose:
//! issuing another voids the earlier one.

use ee_lobby_api::Id;
use time::OffsetDateTime;

use crate::error::{ApiError, ApiResult};
use crate::ids::{new_secret, secret_hash};
use crate::state::AppState;

/// What a token is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    VerifyEmail,
    ResetPassword,
}

impl Purpose {
    fn as_str(self) -> &'static str {
        match self {
            Self::VerifyEmail => "verify_email",
            Self::ResetPassword => "reset_password",
        }
    }
}

/// A current token: its account and the address it was mailed to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TokenHolder {
    pub account: Id,
    pub email: String,
}

/// A new token for `account`'s `purpose`, mailed to `email`; voids the account's earlier one. Returns the secret.
pub async fn issue(state: &AppState, account: &Id, purpose: Purpose, email: &str) -> ApiResult<String> {
    let secret = new_secret();
    let expires = OffsetDateTime::now_utc() + state.config.mail_token_ttl;
    sqlx::query("DELETE FROM mail_tokens WHERE account_id = $1 AND (purpose = $2 OR expires_at <= now())")
        .bind(account.as_str())
        .bind(purpose.as_str())
        .execute(&state.db)
        .await?;
    sqlx::query(
        "INSERT INTO mail_tokens (token_hash, account_id, purpose, email, expires_at) VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(secret_hash(&secret))
    .bind(account.as_str())
    .bind(purpose.as_str())
    .bind(email)
    .bind(expires)
    .execute(&state.db)
    .await?;
    Ok(secret)
}

/// The holder of a current `purpose` token, without spending it.
pub async fn peek(state: &AppState, secret: &str, purpose: Purpose) -> ApiResult<Option<TokenHolder>> {
    let row: Option<(String, String)> = sqlx::query_as(
        "SELECT account_id, email FROM mail_tokens WHERE token_hash = $1 AND purpose = $2 AND expires_at > now()",
    )
    .bind(secret_hash(secret))
    .bind(purpose.as_str())
    .fetch_optional(&state.db)
    .await?;
    row.map(holder).transpose()
}

/// Spends a current `purpose` token (one statement: two requests racing with it cannot both win).
pub async fn spend(state: &AppState, secret: &str, purpose: Purpose) -> ApiResult<Option<TokenHolder>> {
    let row: Option<(String, String)> = sqlx::query_as(
        "DELETE FROM mail_tokens WHERE token_hash = $1 AND purpose = $2 AND expires_at > now() \
         RETURNING account_id, email",
    )
    .bind(secret_hash(secret))
    .bind(purpose.as_str())
    .fetch_optional(&state.db)
    .await?;
    row.map(holder).transpose()
}

/// Voids every token of `account` (its email changed).
pub async fn revoke_all(state: &AppState, account: &Id) -> ApiResult<()> {
    sqlx::query("DELETE FROM mail_tokens WHERE account_id = $1").bind(account.as_str()).execute(&state.db).await?;
    Ok(())
}

fn holder((account, email): (String, String)) -> ApiResult<TokenHolder> {
    let account = account.parse().map_err(|_| ApiError::Internal(format!("stored account id {account:?}")))?;
    Ok(TokenHolder { account, email })
}

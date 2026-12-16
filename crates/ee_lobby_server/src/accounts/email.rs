//! The mailed tokens' endpoints: `POST /v1/email-verifications`, `POST /v1/accounts/me/verification-mail`,
//! `POST /v1/password-resets`, `POST /v1/password-resets/confirmations`.
//!
//! All of them need mail ([`crate::mail`]); without it they answer `mail_unavailable`. Mail goes out in the
//! background, at most once per address per [`crate::config::ServerConfig::mail_interval`]. A reset request answers
//! 202 whether or not an account has the address, and takes the same time either way.

use std::sync::Arc;

use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::post;
use axum::Router;
use ee_lobby_api::{Account, ProblemCode, RequestPasswordReset, ResetPassword, VerifyEmail};

use super::tokens::{self, Purpose};
use crate::auth::Caller;
use crate::error::{ApiResult, Body, Valid};
use crate::mail::{Mail, Mailer};
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/v1/email-verifications", post(verify_email))
        .route("/v1/accounts/me/verification-mail", post(send_verification_mail))
        .route("/v1/password-resets", post(request_password_reset))
        .route("/v1/password-resets/confirmations", post(reset_password))
}

/// The mailer, or `mail_unavailable`.
fn mailer(state: &AppState) -> ApiResult<Arc<dyn Mailer>> {
    state.mailer.clone().ok_or_else(|| ProblemCode::MailUnavailable.into())
}

/// Mails `account` a new verification token for its current email (nothing without a mailer, or when the address
/// had a mail within the interval).
pub async fn send_verification(state: &AppState, account: &Account) -> ApiResult<()> {
    let Some(mailer) = state.mailer.clone() else { return Ok(()) };
    if !state.mail_limits.allow(&account.email) {
        return Ok(());
    }
    let token = tokens::issue(state, &account.id, Purpose::VerifyEmail, &account.email).await?;
    let server = &state.config.name;
    let body = format!(
        "Hello {name},\n\nenter this code in the game to confirm your email address on {server}:\n\n{token}\n\n\
         The code works once, for {hours} hours. If you did not make this account, ignore this mail.\n",
        name = account.name,
        hours = state.config.mail_token_ttl.as_secs() / 3600,
    );
    let mail = Mail { to: account.email.clone(), subject: format!("{server}: confirm your email"), body };
    deliver(mailer, mail, "verification");
    Ok(())
}

/// Sends `mail` in the background; a failure is logged without the address or the body.
fn deliver(mailer: Arc<dyn Mailer>, mail: Mail, kind: &'static str) {
    tokio::spawn(async move {
        if let Err(error) = mailer.send(mail).await {
            tracing::warn!(%error, kind, "mail not sent");
        }
    });
}

/// `POST /v1/email-verifications`: the account the token was mailed for is verified, if its email is still the
/// address the token went to.
async fn verify_email(State(state): State<AppState>, Body(request): Body<VerifyEmail>) -> ApiResult<StatusCode> {
    mailer(&state)?;
    let holder = tokens::spend(&state, &request.token, Purpose::VerifyEmail).await?.ok_or(ProblemCode::BadToken)?;
    let verified = sqlx::query("UPDATE accounts SET email_verified = true WHERE id = $1 AND lower(email) = lower($2)")
        .bind(holder.account.as_str())
        .bind(&holder.email)
        .execute(&state.db)
        .await?;
    if verified.rows_affected() == 0 {
        return Err(ProblemCode::BadToken.into());
    }
    tracing::info!(account = %holder.account, "email verified");
    Ok(StatusCode::NO_CONTENT)
}

/// `POST /v1/accounts/me/verification-mail`: another verification mail (none when the email is verified).
async fn send_verification_mail(State(state): State<AppState>, caller: Caller) -> ApiResult<StatusCode> {
    mailer(&state)?;
    let account = super::load_account(&state, &caller.account).await?.ok_or(ProblemCode::Unauthorized)?;
    if !account.email_verified {
        send_verification(&state, &account).await?;
    }
    Ok(StatusCode::ACCEPTED)
}

/// `POST /v1/password-resets`: 202 at once; the lookup and the mail happen in the background.
async fn request_password_reset(
    State(state): State<AppState>,
    Valid(request): Valid<RequestPasswordReset>,
) -> ApiResult<StatusCode> {
    let mailer = mailer(&state)?;
    if state.mail_limits.allow(&request.email) {
        tokio::spawn(async move {
            if let Err(error) = mail_reset(&state, mailer, &request.email).await {
                tracing::warn!(?error, "password reset not mailed");
            }
        });
    }
    Ok(StatusCode::ACCEPTED)
}

async fn mail_reset(state: &AppState, mailer: Arc<dyn Mailer>, email: &str) -> ApiResult<()> {
    let row: Option<(String, String, String)> =
        sqlx::query_as("SELECT id, name, email FROM accounts WHERE lower(email) = lower($1)")
            .bind(email)
            .fetch_optional(&state.db)
            .await?;
    let Some((id, name, email)) = row else { return Ok(()) };
    let id = super::parse_id(id)?;
    let token = tokens::issue(state, &id, Purpose::ResetPassword, &email).await?;
    let server = &state.config.name;
    let body = format!(
        "Hello {name},\n\nenter this code in the game to choose a new password for your account on {server}:\n\n\
         {token}\n\nThe code works once, for {hours} hours, and signs you out everywhere. If you did not ask for it, \
         ignore this mail: your password stays as it is.\n",
        hours = state.config.mail_token_ttl.as_secs() / 3600,
    );
    tracing::info!(account = %id, "password reset mailed");
    deliver(mailer, Mail { to: email, subject: format!("{server}: reset your password"), body }, "password reset");
    Ok(())
}

/// `POST /v1/password-resets/confirmations`: the new password; every session of the account ends. The token proves
/// the address, so the email counts as verified if it is still the one the token went to.
async fn reset_password(State(state): State<AppState>, Valid(request): Valid<ResetPassword>) -> ApiResult<StatusCode> {
    mailer(&state)?;
    // The strength check comes first, so a refused password leaves the token usable.
    let holder = tokens::peek(&state, &request.token, Purpose::ResetPassword).await?.ok_or(ProblemCode::BadToken)?;
    let account = super::load_account(&state, &holder.account).await?.ok_or(ProblemCode::BadToken)?;
    super::check_strength(&account.name, &request.new_password)?;
    let holder = tokens::spend(&state, &request.token, Purpose::ResetPassword).await?.ok_or(ProblemCode::BadToken)?;
    super::set_password(&state, &holder.account, request.new_password).await?;
    sqlx::query("UPDATE accounts SET email_verified = true WHERE id = $1 AND lower(email) = lower($2)")
        .bind(holder.account.as_str())
        .bind(&holder.email)
        .execute(&state.db)
        .await?;
    super::end_sessions(&state, &holder.account).await?;
    tracing::info!(account = %holder.account, "password reset");
    Ok(StatusCode::NO_CONTENT)
}

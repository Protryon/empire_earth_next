//! Accounts, sessions and server info: `POST /v1/accounts`, `GET`/`PATCH`/`DELETE /v1/accounts/me`,
//! `POST`/`DELETE /v1/session`, `GET /v1/info`, and the mailed tokens ([`email`]).
//!
//! Passwords are argon2id ([`password`]); a session is an access token ([`crate::auth`]) and a rotating refresh
//! token ([`refresh`]). Every account has an email, unique without regard to case. Neither a password nor a token is
//! ever logged. [`admin`] is the server's command line.

pub mod admin;
pub mod email;
pub mod password;
pub mod refresh;
pub mod tokens;
pub mod version;

use axum::extract::State;
use axum::http::header::AUTHORIZATION;
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{get, post};
use axum::{Json, Router};
use ee_lobby_api::{
    Account, CreateAccount, DeleteAccount, Id, PasswordGrant, ProblemCode, RefreshGrant, ServerInfo, Session, SignIn,
    UpdateAccount,
};
use time::OffsetDateTime;

use crate::auth::{issue_access_token, revoke_access_tokens, Caller};
use crate::error::{ApiError, ApiResult, Body, Valid};
use crate::ids::{new_id, secret_hash};
use crate::state::AppState;

/// The API version `GET /v1/info` reports.
pub const API_VERSION: &str = "1";

/// The columns [`account_from_row`] reads.
const ACCOUNT_COLUMNS: &str = "id, name, email, email_verified, created_at";

type AccountRow = (String, String, String, bool, OffsetDateTime);

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/v1/info", get(info))
        .route("/v1/accounts", post(create_account))
        .route("/v1/accounts/me", get(get_me).patch(update_me).delete(delete_me))
        .route("/v1/session", post(sign_in).delete(sign_out))
        .merge(email::routes())
}

/// `GET /v1/info`.
async fn info(State(state): State<AppState>) -> Json<ServerInfo> {
    let config = &state.config;
    Json(ServerInfo {
        name: config.name.clone(),
        api_version: API_VERSION.to_owned(),
        min_client_version: config.min_client_version.clone(),
        motd: config.motd.clone(),
        news: config.news.clone(),
        terms_of_use: config.terms.as_ref().map(|terms| terms.text.clone()),
        terms_version: config.terms.as_ref().map(|terms| terms.version),
        password_reset_by_email: state.mailer.is_some(),
        guest_login: false,
        lan: None,
    })
}

/// `POST /v1/accounts`: a new account, signed in (201 with a [`Session`]); a verification mail goes out.
async fn create_account(
    State(state): State<AppState>,
    Valid(request): Valid<CreateAccount>,
) -> ApiResult<(StatusCode, Json<Session>)> {
    let terms_version = state.config.terms.as_ref().map(|terms| terms.version);
    if terms_version.is_some_and(|version| version != request.accept_terms_version) {
        return Err(ProblemCode::TermsNotAccepted.into());
    }
    check_strength(&request.name, &request.password)?;
    let id = new_id();
    let hash = password::hash(request.password).await?;
    let inserted: Result<(OffsetDateTime,), sqlx::Error> = sqlx::query_as(
        "INSERT INTO accounts (id, name, email, password_hash, terms_version, terms_accepted_at) \
         VALUES ($1, $2, $3, $4, $5, CASE WHEN $5 IS NULL THEN NULL ELSE now() END) RETURNING created_at",
    )
    .bind(id.as_str())
    .bind(&request.name)
    .bind(&request.email)
    .bind(hash)
    .bind(terms_version.map(i64::from))
    .fetch_one(&state.db)
    .await;
    let created = inserted.map_err(taken)?.0;
    tracing::info!(account = %id, name = %request.name, "account created");
    let account = Account { id, name: request.name, email: request.email, email_verified: false, created };
    email::send_verification(&state, &account).await?;
    Ok((StatusCode::CREATED, Json(new_session(&state, account, None).await?)))
}

/// `GET /v1/accounts/me`.
async fn get_me(State(state): State<AppState>, caller: Caller) -> ApiResult<Json<Account>> {
    let account = load_account(&state, &caller.account).await?.ok_or(ProblemCode::Unauthorized)?;
    Ok(Json(account))
}

/// `PATCH /v1/accounts/me`: a new password and/or a new email; either needs the current password.
///
/// A new password ends every other session: all refresh tokens and every access token but this request's. A new
/// email is unverified (a verification mail goes out) and voids the mailed tokens sent to the old one.
async fn update_me(
    State(state): State<AppState>,
    caller: Caller,
    headers: HeaderMap,
    Valid(request): Valid<UpdateAccount>,
) -> ApiResult<Json<Account>> {
    if request.new_password.is_some() || request.email.is_some() {
        let Some(current) = request.current_password else {
            return Err(ApiError::with_detail(
                ProblemCode::Invalid,
                "currentPassword is required to change the password or the email",
            ));
        };
        check_password(&state, &caller.account, current).await?;
    }
    if let Some(new_password) = request.new_password {
        check_strength(&caller.name, &new_password)?;
        set_password(&state, &caller.account, new_password).await?;
        refresh::revoke_all(&state, &caller.account).await?;
        let this_token = request_bearer(&headers).map(secret_hash).unwrap_or_default();
        sqlx::query("DELETE FROM access_tokens WHERE account_id = $1 AND token_hash <> $2")
            .bind(caller.account.as_str())
            .bind(this_token)
            .execute(&state.db)
            .await?;
        tracing::info!(account = %caller.account, "password changed");
    }
    if let Some(email) = request.email {
        // The same address in other case keeps its verification.
        let (changed,): (bool,) = sqlx::query_as(
            "UPDATE accounts a SET email = $2, email_verified = a.email_verified AND lower(a.email) = lower($2) \
             FROM accounts old WHERE a.id = $1 AND old.id = a.id RETURNING lower(old.email) <> lower($2)",
        )
        .bind(caller.account.as_str())
        .bind(&email)
        .fetch_one(&state.db)
        .await
        .map_err(taken)?;
        if changed {
            tokens::revoke_all(&state, &caller.account).await?;
            tracing::info!(account = %caller.account, "email changed");
            let account = load_account(&state, &caller.account).await?.ok_or(ProblemCode::Unauthorized)?;
            email::send_verification(&state, &account).await?;
        }
    }
    get_me(State(state), caller).await
}

/// `DELETE /v1/accounts/me`: deletes the account (the current password is required) with its sessions, tokens,
/// friends, ignore lists and reports.
async fn delete_me(
    State(state): State<AppState>,
    caller: Caller,
    Body(request): Body<DeleteAccount>,
) -> ApiResult<StatusCode> {
    check_password(&state, &caller.account, request.password).await?;
    delete_account(&state, &caller.account).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Deletes `account` (its games, rooms and streams end first); its tokens, friends, ignore lists and reports go with it (`ON DELETE CASCADE`).
pub async fn delete_account(state: &AppState, account: &Id) -> ApiResult<()> {
    crate::lifecycle::on_session_ended(state, account).await;
    sqlx::query("DELETE FROM accounts WHERE id = $1").bind(account.as_str()).execute(&state.db).await?;
    tracing::info!(%account, "account deleted");
    Ok(())
}

/// `POST /v1/session`: sign in with a password, or refresh.
async fn sign_in(State(state): State<AppState>, Body(request): Body<SignIn>) -> ApiResult<Json<Session>> {
    if version::is_older(request.client_version(), &state.config.min_client_version) {
        return Err(ApiError::with_detail(
            ProblemCode::ClientTooOld,
            format!("this server needs version {} or newer", state.config.min_client_version),
        ));
    }
    let session = match request {
        SignIn::Password(grant) => password_grant(&state, grant).await?,
        SignIn::Refresh(grant) => refresh_grant(&state, grant).await?,
    };
    Ok(Json(session))
}

async fn password_grant(state: &AppState, grant: PasswordGrant) -> ApiResult<Session> {
    let row: Option<(String, String, String, bool, OffsetDateTime, String)> =
        sqlx::query_as(&format!("SELECT {ACCOUNT_COLUMNS}, password_hash FROM accounts WHERE lower(name) = lower($1)"))
            .bind(&grant.name)
            .fetch_optional(&state.db)
            .await?;
    // An unknown name is checked against a dummy hash, so it takes about as long as a wrong password.
    let stored = row.as_ref().map(|row| row.5.clone());
    if !password::verify(grant.password, stored).await? {
        return Err(ProblemCode::BadCredentials.into());
    }
    let (id, name, email, verified, created, _) = row.ok_or(ProblemCode::BadCredentials)?;
    let account = account_from_row((id, name, email, verified, created))?;
    new_session(state, account, None).await
}

async fn refresh_grant(state: &AppState, grant: RefreshGrant) -> ApiResult<Session> {
    let (id, family) = refresh::spend(state, &grant.refresh_token).await?.ok_or(ProblemCode::BadCredentials)?;
    let account = load_account(state, &id).await?.ok_or(ProblemCode::BadCredentials)?;
    new_session(state, account, Some(&family)).await
}

/// `DELETE /v1/session`: ends every access and refresh token of the caller.
async fn sign_out(State(state): State<AppState>, caller: Caller) -> ApiResult<StatusCode> {
    end_sessions(&state, &caller.account).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Ends every session of `account`: all its refresh and access tokens, then its place in games, rooms and presence
/// and its open event streams ([`crate::lifecycle::on_session_ended`]).
pub async fn end_sessions(state: &AppState, account: &Id) -> ApiResult<()> {
    refresh::revoke_all(state, account).await?;
    revoke_access_tokens(state, account).await?;
    crate::lifecycle::on_session_ended(state, account).await;
    Ok(())
}

/// A new access token and a refresh token (in `family`, or a new family) for `account`.
async fn new_session(state: &AppState, account: Account, family: Option<&str>) -> ApiResult<Session> {
    let access_token = issue_access_token(state, &account.id).await?;
    let refresh_token = refresh::issue(state, &account.id, family).await?;
    let expires_in = u32::try_from(state.config.access_token_ttl.as_secs()).unwrap_or(u32::MAX);
    Ok(Session { access_token, expires_in, refresh_token, account })
}

/// The account `id`, if it exists.
pub async fn load_account(state: &AppState, id: &Id) -> ApiResult<Option<Account>> {
    let row: Option<AccountRow> = sqlx::query_as(&format!("SELECT {ACCOUNT_COLUMNS} FROM accounts WHERE id = $1"))
        .bind(id.as_str())
        .fetch_optional(&state.db)
        .await?;
    row.map(account_from_row).transpose()
}

/// The account named `name` (without regard to case), if it exists.
pub async fn find_by_name(state: &AppState, name: &str) -> ApiResult<Option<Account>> {
    let row: Option<AccountRow> =
        sqlx::query_as(&format!("SELECT {ACCOUNT_COLUMNS} FROM accounts WHERE lower(name) = lower($1)"))
            .bind(name)
            .fetch_optional(&state.db)
            .await?;
    row.map(account_from_row).transpose()
}

fn account_from_row((id, name, email, email_verified, created): AccountRow) -> ApiResult<Account> {
    Ok(Account { id: parse_id(id)?, name, email, email_verified, created })
}

/// `wrong_password` unless `password` is `account`'s.
async fn check_password(state: &AppState, account: &Id, password: String) -> ApiResult<()> {
    let stored: Option<(String,)> = sqlx::query_as("SELECT password_hash FROM accounts WHERE id = $1")
        .bind(account.as_str())
        .fetch_optional(&state.db)
        .await?;
    let (stored,) = stored.ok_or(ProblemCode::Unauthorized)?;
    if password::verify(password, Some(stored)).await? {
        Ok(())
    } else {
        Err(ProblemCode::WrongPassword.into())
    }
}

/// Stores `password` (hashed) as `account`'s; the caller ends whichever sessions it must.
pub async fn set_password(state: &AppState, account: &Id, password: String) -> ApiResult<()> {
    let hash = password::hash(password).await?;
    sqlx::query("UPDATE accounts SET password_hash = $2 WHERE id = $1")
        .bind(account.as_str())
        .bind(hash)
        .execute(&state.db)
        .await?;
    Ok(())
}

/// `weak_password` for a password that is the account's name (the length limits are the request's validation).
pub fn check_strength(name: &str, password: &str) -> ApiResult<()> {
    if password.trim().eq_ignore_ascii_case(name.trim()) {
        return Err(ApiError::with_detail(ProblemCode::WeakPassword, "the password must not be the name"));
    }
    Ok(())
}

/// A unique violation on `accounts` as `name_taken` or `email_taken`; any other error as it is.
fn taken(error: sqlx::Error) -> ApiError {
    match &error {
        sqlx::Error::Database(database) if database.is_unique_violation() => {
            if database.constraint() == Some("accounts_email_key") {
                ProblemCode::EmailTaken.into()
            } else {
                ProblemCode::NameTaken.into()
            }
        }
        _ => error.into(),
    }
}

fn parse_id(id: String) -> ApiResult<Id> {
    id.parse().map_err(|_| ApiError::Internal(format!("stored account id {id:?}")))
}

/// The request's bearer secret (the [`Caller`] extractor has checked it).
fn request_bearer(headers: &HeaderMap) -> Option<&str> {
    let (scheme, token) = headers.get(AUTHORIZATION)?.to_str().ok()?.split_once(' ')?;
    scheme.eq_ignore_ascii_case("bearer").then_some(token.trim())
}

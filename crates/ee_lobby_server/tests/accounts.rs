//! Accounts, sessions and server info: every operation and every refusal, account deletion and the admin
//! commands. (The mailed tokens are `tests/email.rs`.)

mod common;

use std::time::Duration;

use common::TestServer;
use ee_lobby_api::{Account, NewsItem, Problem, ProblemCode, ServerInfo, Session};
use ee_lobby_server::accounts::admin::{self, AdminError, Command};
use ee_lobby_server::config::Terms;
use ee_lobby_server::{ids, ServerConfig};
use reqwest::{Method, Response};
use serde_json::{json, Value};
use time::macros::datetime;

const VERSION: &str = "0.1.0";
const PASSWORD: &str = "correct horse";

/// Asserts that `response` is the refusal `code` (status, media type, body).
async fn refused(response: Response, code: ProblemCode) -> Problem {
    assert_eq!(response.status().as_u16(), code.status(), "{code:?}");
    assert_eq!(response.headers()["content-type"], "application/problem+json");
    let problem: Problem = response.json().await.unwrap();
    assert_eq!(problem.code, code);
    problem
}

async fn post(server: &TestServer, path: &str, body: Value) -> Response {
    server.http.post(server.url(path)).json(&body).send().await.unwrap()
}

/// A new address (each account needs its own).
fn email() -> String {
    format!("{}@example.org", ids::new_id().as_str())
}

async fn create(server: &TestServer, name: &str, password: &str) -> Response {
    let body = json!({"name": name, "password": password, "email": email(), "acceptTermsVersion": 1});
    post(server, "/v1/accounts", body).await
}

async fn sign_in(server: &TestServer, name: &str, password: &str) -> Response {
    let body = json!({"grant": "password", "name": name, "password": password, "clientVersion": VERSION});
    post(server, "/v1/session", body).await
}

async fn refresh(server: &TestServer, token: &str) -> Response {
    post(server, "/v1/session", json!({"grant": "refresh", "refreshToken": token, "clientVersion": VERSION})).await
}

fn with_token(server: &TestServer, method: Method, path: &str, token: &str) -> reqwest::RequestBuilder {
    server.http.request(method, server.url(path)).bearer_auth(token)
}

async fn me(server: &TestServer, token: &str) -> Response {
    with_token(server, Method::GET, "/v1/accounts/me", token).send().await.unwrap()
}

async fn patch_me(server: &TestServer, token: &str, body: Value) -> Response {
    with_token(server, Method::PATCH, "/v1/accounts/me", token).json(&body).send().await.unwrap()
}

/// A new account `name` with [`PASSWORD`], signed in.
async fn account(server: &TestServer, name: &str) -> Session {
    let response = create(server, name, PASSWORD).await;
    assert_eq!(response.status(), 201);
    response.json().await.unwrap()
}

#[tokio::test]
async fn info_reports_the_configuration() {
    let Some(server) = TestServer::start().await else { return };
    let info: Value = server.http.get(server.url("/v1/info")).send().await.unwrap().json().await.unwrap();
    assert_eq!(
        info,
        json!({"name": "Empire Earth lobby", "apiVersion": "1", "minClientVersion": "0.1.0",
               "passwordResetByEmail": false})
    );

    let news =
        NewsItem { title: "Up".into(), body: "The server is up.".into(), published: datetime!(2026-12-09 10:00 UTC) };
    let config = ServerConfig {
        name: "Test lobby".into(),
        min_client_version: "0.3.1".into(),
        motd: Some("Hello".into()),
        news: vec![news.clone()],
        terms: Some(Terms { text: "Be nice.".into(), version: 3 }),
        ..ServerConfig::default()
    };
    let Some(server) = TestServer::start_with(config).await else { return };
    let info: ServerInfo = server.http.get(server.url("/v1/info")).send().await.unwrap().json().await.unwrap();
    assert_eq!(
        info,
        ServerInfo {
            name: "Test lobby".into(),
            api_version: "1".into(),
            min_client_version: "0.3.1".into(),
            motd: Some("Hello".into()),
            news: vec![news],
            terms_of_use: Some("Be nice.".into()),
            terms_version: Some(3),
            password_reset_by_email: false,
            guest_login: false,
            lan: None,
        }
    );
}

#[tokio::test]
async fn create_account_signs_in() {
    let Some(server) = TestServer::start().await else { return };
    let body = json!({"name": "Max", "password": PASSWORD, "email": "max@example.org", "acceptTermsVersion": 1});
    let response = post(&server, "/v1/accounts", body).await;
    assert_eq!(response.status(), 201);
    let session: Session = response.json().await.unwrap();
    let created = &session.account;
    assert_eq!(
        (created.name.as_str(), created.email.as_str(), created.email_verified),
        ("Max", "max@example.org", false)
    );
    assert_eq!(session.expires_in, 15 * 60);
    assert!(!session.refresh_token.is_empty() && session.refresh_token != session.access_token);

    let account: Account = me(&server, &session.access_token).await.json().await.unwrap();
    assert_eq!(account, session.account);

    // The password is stored as argon2id, never as given.
    let (hash,): (String,) = sqlx::query_as("SELECT password_hash FROM accounts WHERE id = $1")
        .bind(account.id.as_str())
        .fetch_one(&server.state.db)
        .await
        .unwrap();
    assert!(hash.starts_with("$argon2id$") && !hash.contains(PASSWORD));
}

#[tokio::test]
async fn create_account_refusals() {
    let Some(server) = TestServer::start().await else { return };
    account(&server, "Max").await;
    // Names are unique without regard to case.
    refused(create(&server, "max", PASSWORD).await, ProblemCode::NameTaken).await;
    refused(create(&server, "MAX", "another password").await, ProblemCode::NameTaken).await;
    // The request's constraints.
    let problem = refused(create(&server, "x", PASSWORD).await, ProblemCode::Invalid).await;
    assert!(problem.detail.unwrap().contains("name"));
    refused(create(&server, "Bad/Name", PASSWORD).await, ProblemCode::Invalid).await;
    refused(create(&server, "Short", "short").await, ProblemCode::Invalid).await;
    let bad_email = json!({"name": "Mail", "password": PASSWORD, "email": "nobody", "acceptTermsVersion": 1});
    refused(post(&server, "/v1/accounts", bad_email).await, ProblemCode::Invalid).await;
    refused(post(&server, "/v1/accounts", json!({"name": "Shape"})).await, ProblemCode::Invalid).await;
    let no_email = json!({"name": "Mail", "password": PASSWORD, "acceptTermsVersion": 1});
    refused(post(&server, "/v1/accounts", no_email).await, ProblemCode::Invalid).await;
    // A password that is the name.
    refused(create(&server, "Longername", "longerNAME").await, ProblemCode::WeakPassword).await;
}

#[tokio::test]
async fn emails_are_unique_without_regard_to_case() {
    let Some(server) = TestServer::start().await else { return };
    let body = json!({"name": "Max", "password": PASSWORD, "email": "max@example.org", "acceptTermsVersion": 1});
    assert_eq!(post(&server, "/v1/accounts", body).await.status(), 201);
    let body = json!({"name": "Moritz", "password": PASSWORD, "email": "MAX@Example.org", "acceptTermsVersion": 1});
    refused(post(&server, "/v1/accounts", body).await, ProblemCode::EmailTaken).await;
    // A taken name is still name_taken.
    let body = json!({"name": "max", "password": PASSWORD, "email": "other@example.org", "acceptTermsVersion": 1});
    refused(post(&server, "/v1/accounts", body).await, ProblemCode::NameTaken).await;
    // Nor can an email change take it.
    let other = account(&server, "Moritz").await;
    let change = json!({"currentPassword": PASSWORD, "email": "Max@example.ORG"});
    refused(patch_me(&server, &other.access_token, change).await, ProblemCode::EmailTaken).await;
}

#[tokio::test]
async fn terms_must_be_accepted_when_configured() {
    let config = ServerConfig { terms: Some(Terms { text: "Be nice.".into(), version: 2 }), ..ServerConfig::default() };
    let Some(server) = TestServer::start_with(config).await else { return };
    refused(create(&server, "Max", PASSWORD).await, ProblemCode::TermsNotAccepted).await;
    let body = json!({"name": "Max", "password": PASSWORD, "email": email(), "acceptTermsVersion": 2});
    let response = post(&server, "/v1/accounts", body).await;
    assert_eq!(response.status(), 201);
    let session: Session = response.json().await.unwrap();
    let (version, accepted): (Option<i32>, Option<time::OffsetDateTime>) =
        sqlx::query_as("SELECT terms_version, terms_accepted_at FROM accounts WHERE id = $1")
            .bind(session.account.id.as_str())
            .fetch_one(&server.state.db)
            .await
            .unwrap();
    assert_eq!(version, Some(2));
    assert!(accepted.is_some());
}

#[tokio::test]
async fn password_sign_in() {
    let Some(server) = TestServer::start().await else { return };
    let created = account(&server, "Max").await;
    // The name is matched without regard to case.
    let response = sign_in(&server, "mAx", PASSWORD).await;
    assert_eq!(response.status(), 200);
    let session: Session = response.json().await.unwrap();
    assert_eq!(session.account, created.account);
    assert_ne!(session.access_token, created.access_token);
    assert_eq!(me(&server, &session.access_token).await.status(), 200);

    refused(sign_in(&server, "Max", "wrong horse").await, ProblemCode::BadCredentials).await;
    refused(sign_in(&server, "Nobody", PASSWORD).await, ProblemCode::BadCredentials).await;
    let missing = json!({"grant": "password", "name": "Max", "clientVersion": VERSION});
    refused(post(&server, "/v1/session", missing).await, ProblemCode::Invalid).await;
    refused(
        post(&server, "/v1/session", json!({"grant": "guest", "clientVersion": VERSION})).await,
        ProblemCode::Invalid,
    )
    .await;
}

#[tokio::test]
async fn old_clients_are_refused() {
    let config = ServerConfig { min_client_version: "0.10.0".into(), ..ServerConfig::default() };
    let Some(server) = TestServer::start_with(config).await else { return };
    let created = account(&server, "Max").await;
    for version in ["0.9.9", "0.2", "", "garbage"] {
        let body = json!({"grant": "password", "name": "Max", "password": PASSWORD, "clientVersion": version});
        refused(post(&server, "/v1/session", body).await, ProblemCode::ClientTooOld).await;
        let body = json!({"grant": "refresh", "refreshToken": created.refresh_token, "clientVersion": version});
        refused(post(&server, "/v1/session", body).await, ProblemCode::ClientTooOld).await;
    }
    // A dev build of the minimum is new enough.
    let body = json!({"grant": "password", "name": "Max", "password": PASSWORD, "clientVersion": "0.10.0-dev"});
    assert_eq!(post(&server, "/v1/session", body).await.status(), 200);
    // 0.10 is newer than 0.9 (numbers, not text), and the refusal spent no refresh token.
    let body = json!({"grant": "refresh", "refreshToken": created.refresh_token, "clientVersion": "0.10.1"});
    assert_eq!(post(&server, "/v1/session", body).await.status(), 200);
}

#[tokio::test]
async fn refresh_tokens_rotate() {
    let Some(server) = TestServer::start().await else { return };
    let created = account(&server, "Max").await;
    let response = refresh(&server, &created.refresh_token).await;
    assert_eq!(response.status(), 200);
    let second: Session = response.json().await.unwrap();
    assert_eq!(second.account, created.account);
    assert_ne!(second.refresh_token, created.refresh_token);
    assert_eq!(me(&server, &second.access_token).await.status(), 200);
    let third: Session = refresh(&server, &second.refresh_token).await.json().await.unwrap();

    refused(refresh(&server, "nonsense").await, ProblemCode::BadCredentials).await;

    // Presenting a spent token again ends the whole family: the newest token of it stops working too.
    refused(refresh(&server, &created.refresh_token).await, ProblemCode::BadCredentials).await;
    refused(refresh(&server, &third.refresh_token).await, ProblemCode::BadCredentials).await;

    // Another sign-in is another family, untouched.
    let other: Session = sign_in(&server, "Max", PASSWORD).await.json().await.unwrap();
    let response = refresh(&server, &other.refresh_token).await;
    assert_eq!(response.status(), 200);
    // Only hashes are stored.
    let stored: Vec<(Vec<u8>,)> =
        sqlx::query_as("SELECT token_hash FROM refresh_tokens").fetch_all(&server.state.db).await.unwrap();
    assert!(stored.iter().all(|(hash,)| hash.len() == 32 && hash.as_slice() != other.refresh_token.as_bytes()));
}

#[tokio::test]
async fn refresh_tokens_expire() {
    let config = ServerConfig { refresh_token_ttl: Duration::from_secs(1), ..ServerConfig::default() };
    let Some(server) = TestServer::start_with(config).await else { return };
    let created = account(&server, "Max").await;
    tokio::time::sleep(Duration::from_millis(1100)).await;
    refused(refresh(&server, &created.refresh_token).await, ProblemCode::BadCredentials).await;
}

#[tokio::test]
async fn sign_out_ends_every_token() {
    let Some(server) = TestServer::start().await else { return };
    let first = account(&server, "Max").await;
    let second: Session = sign_in(&server, "Max", PASSWORD).await.json().await.unwrap();
    let response = with_token(&server, Method::DELETE, "/v1/session", &first.access_token).send().await.unwrap();
    assert_eq!(response.status(), 204);
    for session in [&first, &second] {
        refused(me(&server, &session.access_token).await, ProblemCode::Unauthorized).await;
        refused(refresh(&server, &session.refresh_token).await, ProblemCode::BadCredentials).await;
    }
    // Signing out needs a session.
    let response = server.http.delete(server.url("/v1/session")).send().await.unwrap();
    refused(response, ProblemCode::Unauthorized).await;
    // Signing in again works.
    assert_eq!(sign_in(&server, "Max", PASSWORD).await.status(), 200);
}

#[tokio::test]
async fn me_needs_a_session() {
    let Some(server) = TestServer::start().await else { return };
    refused(server.http.get(server.url("/v1/accounts/me")).send().await.unwrap(), ProblemCode::Unauthorized).await;
    refused(me(&server, "nonsense").await, ProblemCode::Unauthorized).await;
    refused(patch_me(&server, "nonsense", json!({"email": null})).await, ProblemCode::Unauthorized).await;
}

#[tokio::test]
async fn update_email() {
    let Some(server) = TestServer::start().await else { return };
    let session = account(&server, "Max").await;
    let token = &session.access_token;
    // The current password is needed for the email too.
    let problem =
        refused(patch_me(&server, token, json!({"email": "max@example.org"})).await, ProblemCode::Invalid).await;
    assert!(problem.detail.unwrap().contains("currentPassword"));
    let wrong = json!({"currentPassword": "wrong horse", "email": "max@example.org"});
    refused(patch_me(&server, token, wrong).await, ProblemCode::WrongPassword).await;

    let change = json!({"currentPassword": PASSWORD, "email": "max@example.org"});
    let account: Account = patch_me(&server, token, change).await.json().await.unwrap();
    assert_eq!((account.email.as_str(), account.email_verified), ("max@example.org", false));
    // A missing field keeps it, and so does null: an email cannot be removed.
    for keep in [json!({}), json!({"email": null})] {
        let response = patch_me(&server, token, keep).await;
        assert_eq!(response.status(), 200);
        let account: Account = response.json().await.unwrap();
        assert_eq!(account.email, "max@example.org");
    }
    let bad = json!({"currentPassword": PASSWORD, "email": "nobody"});
    refused(patch_me(&server, token, bad).await, ProblemCode::Invalid).await;
    // Session tokens are untouched by an email change.
    assert_eq!(refresh(&server, &session.refresh_token).await.status(), 200);
}

#[tokio::test]
async fn update_password() {
    let Some(server) = TestServer::start().await else { return };
    let session = account(&server, "Maxwellian").await;
    let other: Session = sign_in(&server, "Maxwellian", PASSWORD).await.json().await.unwrap();
    let token = &session.access_token;
    let new = "battery staple";

    let problem = refused(patch_me(&server, token, json!({"newPassword": new})).await, ProblemCode::Invalid).await;
    assert!(problem.detail.unwrap().contains("currentPassword"));
    let wrong = json!({"currentPassword": "wrong horse", "newPassword": new});
    refused(patch_me(&server, token, wrong).await, ProblemCode::WrongPassword).await;
    let short = json!({"currentPassword": PASSWORD, "newPassword": "short"});
    refused(patch_me(&server, token, short).await, ProblemCode::Invalid).await;
    let weak = json!({"currentPassword": PASSWORD, "newPassword": "MAXWELLIAN"});
    refused(patch_me(&server, token, weak).await, ProblemCode::WeakPassword).await;
    // Nothing changed so far.
    assert_eq!(sign_in(&server, "Maxwellian", PASSWORD).await.status(), 200);

    let change = json!({"currentPassword": PASSWORD, "newPassword": new, "email": "max@example.org"});
    let response = patch_me(&server, token, change).await;
    assert_eq!(response.status(), 200);
    let account: Account = response.json().await.unwrap();
    assert_eq!(account.email, "max@example.org");

    refused(sign_in(&server, "Maxwellian", PASSWORD).await, ProblemCode::BadCredentials).await;
    assert_eq!(sign_in(&server, "Maxwellian", new).await.status(), 200);
    // This request's session goes on; every other session and every refresh token end.
    assert_eq!(me(&server, token).await.status(), 200);
    refused(me(&server, &other.access_token).await, ProblemCode::Unauthorized).await;
    refused(refresh(&server, &session.refresh_token).await, ProblemCode::BadCredentials).await;
    refused(refresh(&server, &other.refresh_token).await, ProblemCode::BadCredentials).await;
}

/// `DELETE /v1/accounts/me` with `password`.
async fn delete_me(server: &TestServer, token: &str, password: &str) -> Response {
    with_token(server, Method::DELETE, "/v1/accounts/me", token)
        .json(&json!({"password": password}))
        .send()
        .await
        .unwrap()
}

async fn count(server: &TestServer, sql: &str, account: &str) -> i64 {
    let (count,): (i64,) = sqlx::query_as(sql).bind(account).fetch_one(&server.state.db).await.unwrap();
    count
}

/// Rows of `account` left anywhere: tokens, friends, ignore lists, reports.
async fn traces(server: &TestServer, account: &str) -> i64 {
    let mut total = 0;
    for sql in [
        "SELECT count(*) FROM accounts WHERE id = $1",
        "SELECT count(*) FROM access_tokens WHERE account_id = $1",
        "SELECT count(*) FROM refresh_tokens WHERE account_id = $1",
        "SELECT count(*) FROM mail_tokens WHERE account_id = $1",
        "SELECT count(*) FROM friends WHERE account_id = $1 OR friend_id = $1",
        "SELECT count(*) FROM ignored WHERE account_id = $1 OR ignored_id = $1",
        "SELECT count(*) FROM reports WHERE reporter_id = $1 OR reported_id = $1",
    ] {
        total += count(server, sql, account).await;
    }
    total
}

/// Friends, ignore lists and reports between `a` and `b` both ways.
async fn befriend(server: &TestServer, a: &str, b: &str) {
    for (x, y) in [(a, b), (b, a)] {
        for sql in [
            "INSERT INTO friends (account_id, friend_id) VALUES ($1, $2)",
            "INSERT INTO ignored (account_id, ignored_id) VALUES ($1, $2)",
            "INSERT INTO reports (reporter_id, reported_id, reason) VALUES ($1, $2, 'other')",
        ] {
            sqlx::query(sql).bind(x).bind(y).execute(&server.state.db).await.unwrap();
        }
    }
}

#[tokio::test]
async fn delete_account() {
    let Some(server) = TestServer::start().await else { return };
    let session = account(&server, "Max").await;
    let other: Session = sign_in(&server, "Max", PASSWORD).await.json().await.unwrap();
    let friend = server.user("Moritz").await;
    let id = session.account.id.as_str();
    befriend(&server, id, friend.id.as_str()).await;

    refused(delete_me(&server, &session.access_token, "wrong horse").await, ProblemCode::WrongPassword).await;
    let no_body = with_token(&server, Method::DELETE, "/v1/accounts/me", &session.access_token).send().await.unwrap();
    refused(no_body, ProblemCode::Invalid).await;
    refused(delete_me(&server, "nonsense", PASSWORD).await, ProblemCode::Unauthorized).await;
    assert_eq!(me(&server, &session.access_token).await.status(), 200);

    assert_eq!(delete_me(&server, &session.access_token, PASSWORD).await.status(), 204);
    // Every session ends, and nothing of the account is left; the other account keeps its own rows.
    for session in [&session, &other] {
        refused(me(&server, &session.access_token).await, ProblemCode::Unauthorized).await;
        refused(refresh(&server, &session.refresh_token).await, ProblemCode::BadCredentials).await;
    }
    refused(sign_in(&server, "Max", PASSWORD).await, ProblemCode::BadCredentials).await;
    assert_eq!(traces(&server, id).await, 0);
    assert_eq!(count(&server, "SELECT count(*) FROM accounts WHERE id = $1", friend.id.as_str()).await, 1);
    // The name and the email are free again.
    let body = json!({"name": "max", "password": PASSWORD, "email": session.account.email, "acceptTermsVersion": 1});
    assert_eq!(post(&server, "/v1/accounts", body).await.status(), 201);
}

#[tokio::test]
async fn admin_reset_password() {
    let Some(server) = TestServer::start().await else { return };
    let session = account(&server, "Maxwellian").await;
    let new = "battery staple";
    let state = &server.state;

    assert!(matches!(admin::reset_password(state, "Nobody", new.into()).await, Err(AdminError::NoSuchAccount(_))));
    assert!(matches!(admin::reset_password(state, "Maxwellian", "short".into()).await, Err(AdminError::Refused(_))));
    assert!(matches!(
        admin::reset_password(state, "Maxwellian", "MAXWELLIAN".into()).await,
        Err(AdminError::Refused(_))
    ));
    assert_eq!(me(&server, &session.access_token).await.status(), 200);

    // The name without regard to case; the password from stdin's first line.
    let command = Command::parse(&["reset-password".into(), "maxwellian".into()]).unwrap();
    let report = admin::run(state, command, format!("{new}\n").as_bytes()).await.unwrap();
    assert!(report.contains("maxwellian") && !report.contains(new), "{report}");
    refused(me(&server, &session.access_token).await, ProblemCode::Unauthorized).await;
    refused(refresh(&server, &session.refresh_token).await, ProblemCode::BadCredentials).await;
    refused(sign_in(&server, "Maxwellian", PASSWORD).await, ProblemCode::BadCredentials).await;
    assert_eq!(sign_in(&server, "Maxwellian", new).await.status(), 200);
}

#[tokio::test]
async fn admin_delete_account_and_verify_email() {
    let Some(server) = TestServer::start().await else { return };
    let max = account(&server, "Max").await;
    let moritz = account(&server, "Moritz").await;
    let state = &server.state;

    let verified = admin::verify_email(state, "max").await.unwrap();
    assert!(verified.email_verified);
    let account: Account = me(&server, &max.access_token).await.json().await.unwrap();
    assert!(account.email_verified);
    assert!(matches!(admin::verify_email(state, "Nobody").await, Err(AdminError::NoSuchAccount(_))));

    let command = Command::parse(&["delete-account".into(), "Moritz".into()]).unwrap();
    admin::run(state, command, &b""[..]).await.unwrap();
    refused(me(&server, &moritz.access_token).await, ProblemCode::Unauthorized).await;
    assert_eq!(traces(&server, moritz.account.id.as_str()).await, 0);
    assert!(matches!(admin::delete_account(state, "Moritz").await, Err(AdminError::NoSuchAccount(_))));
    assert_eq!(me(&server, &max.access_token).await.status(), 200);
}

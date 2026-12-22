//! Email verification and password reset with the in-memory mailer, and their refusals on a server without mail.

mod common;

use std::sync::Arc;
use std::time::Duration;

use common::TestServer;
use ee_lobby_api::{Account, Problem, ProblemCode, ServerInfo, Session};
use ee_lobby_server::mail::{Mail, MemoryMailer};
use ee_lobby_server::ServerConfig;
use reqwest::{Method, Response};
use serde_json::{json, Value};

const VERSION: &str = "0.1.0";
const PASSWORD: &str = "correct horse";
const NEW_PASSWORD: &str = "battery staple";

/// A server with the in-memory mailer and `config` (mail at most every 100 ms per address).
async fn mailing(config: ServerConfig) -> Option<(TestServer, Arc<MemoryMailer>)> {
    let mailer = Arc::new(MemoryMailer::default());
    let config = ServerConfig { mail_interval: Duration::from_millis(100), ..config };
    let sender = Arc::clone(&mailer);
    let server = TestServer::start_with_state(config, move |state| state.with_mailer(sender)).await?;
    Some((server, mailer))
}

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

fn with_token(server: &TestServer, method: Method, path: &str, token: &str) -> reqwest::RequestBuilder {
    server.http.request(method, server.url(path)).bearer_auth(token)
}

async fn create(server: &TestServer, name: &str, email: &str) -> Session {
    let body = json!({"name": name, "password": PASSWORD, "email": email, "acceptTermsVersion": 1});
    let response = post(server, "/v1/accounts", body).await;
    assert_eq!(response.status(), 201);
    response.json().await.unwrap()
}

async fn me(server: &TestServer, token: &str) -> Response {
    with_token(server, Method::GET, "/v1/accounts/me", token).send().await.unwrap()
}

async fn account(server: &TestServer, token: &str) -> Account {
    me(server, token).await.json().await.unwrap()
}

async fn sign_in(server: &TestServer, name: &str, password: &str) -> Response {
    let body = json!({"grant": "password", "name": name, "password": password, "clientVersion": VERSION});
    post(server, "/v1/session", body).await
}

async fn verify(server: &TestServer, token: &str) -> Response {
    post(server, "/v1/email-verifications", json!({"token": token})).await
}

async fn request_reset(server: &TestServer, email: &str) -> Response {
    post(server, "/v1/password-resets", json!({"email": email})).await
}

async fn reset(server: &TestServer, token: &str, password: &str) -> Response {
    post(server, "/v1/password-resets/confirmations", json!({"token": token, "newPassword": password})).await
}

/// The token in a mail: the line that is a whole secret (43 characters of base64url).
fn token(mail: &Mail) -> String {
    let secret =
        |line: &&str| line.len() == 43 && line.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
    mail.body.lines().find(secret).unwrap_or_else(|| panic!("no token in {:?}", mail.body)).to_owned()
}

/// The `count`th mail (1-based), once it is sent.
async fn mail(mailer: &MemoryMailer, count: usize) -> Mail {
    let sent = mailer.wait_for(count).await;
    assert!(sent.len() >= count, "{} mails, expected {count}", sent.len());
    sent[count - 1].clone()
}

/// Lets background mail go out, then checks that there are still `count` mails.
async fn no_more_mail(mailer: &MemoryMailer, count: usize) {
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(mailer.sent().len(), count);
}

#[tokio::test]
async fn info_tells_that_mail_is_on() {
    let Some((server, _)) = mailing(ServerConfig::default()).await else { return };
    let info: ServerInfo = server.http.get(server.url("/v1/info")).send().await.unwrap().json().await.unwrap();
    assert!(info.password_reset_by_email);
}

#[tokio::test]
async fn new_accounts_verify_their_email() {
    let Some((server, mailer)) = mailing(ServerConfig::default()).await else { return };
    let session = create(&server, "Max", "Max@Example.org").await;
    assert!(!session.account.email_verified);
    let sent = mail(&mailer, 1).await;
    assert_eq!(sent.to, "Max@Example.org");
    assert!(sent.subject.contains("confirm") && sent.body.contains("Max"), "{sent:?}");
    let secret = token(&sent);

    refused(verify(&server, "nonsense").await, ProblemCode::BadToken).await;
    refused(post(&server, "/v1/email-verifications", json!({})).await, ProblemCode::Invalid).await;
    assert!(!account(&server, &session.access_token).await.email_verified);
    // No session is needed: the token says whose address it is.
    assert_eq!(verify(&server, &secret).await.status(), 204);
    assert!(account(&server, &session.access_token).await.email_verified);
    // One use.
    refused(verify(&server, &secret).await, ProblemCode::BadToken).await;
    // The spent token is gone; a verified account gets no more verification mail.
    let stored: Vec<(Vec<u8>,)> =
        sqlx::query_as("SELECT token_hash FROM mail_tokens").fetch_all(&server.state.db).await.unwrap();
    assert!(stored.is_empty());
    let response =
        with_token(&server, Method::POST, "/v1/accounts/me/verification-mail", &session.access_token).send().await;
    assert_eq!(response.unwrap().status(), 202);
    no_more_mail(&mailer, 1).await;
}

#[tokio::test]
async fn a_new_email_needs_verifying_again() {
    let Some((server, mailer)) = mailing(ServerConfig::default()).await else { return };
    let session = create(&server, "Max", "max@example.org").await;
    let token = &session.access_token;
    assert_eq!(verify(&server, &self::token(&mail(&mailer, 1).await)).await.status(), 204);

    // The same address in other case keeps the verification and mails nothing.
    let same = json!({"currentPassword": PASSWORD, "email": "MAX@example.org"});
    let response = with_token(&server, Method::PATCH, "/v1/accounts/me", token).json(&same).send().await.unwrap();
    let account: Account = response.json().await.unwrap();
    assert_eq!((account.email.as_str(), account.email_verified), ("MAX@example.org", true));
    no_more_mail(&mailer, 1).await;

    let change = json!({"currentPassword": PASSWORD, "email": "moritz@example.org"});
    let response = with_token(&server, Method::PATCH, "/v1/accounts/me", token).json(&change).send().await.unwrap();
    let account: Account = response.json().await.unwrap();
    assert_eq!((account.email.as_str(), account.email_verified), ("moritz@example.org", false));
    let first = mail(&mailer, 2).await;
    assert_eq!(first.to, "moritz@example.org");

    // Another mail voids the first token.
    tokio::time::sleep(Duration::from_millis(150)).await;
    let response = with_token(&server, Method::POST, "/v1/accounts/me/verification-mail", token).send().await.unwrap();
    assert_eq!(response.status(), 202);
    let second = mail(&mailer, 3).await;
    refused(verify(&server, &self::token(&first)).await, ProblemCode::BadToken).await;

    // A token for an address the account no longer has is void too.
    let back = json!({"currentPassword": PASSWORD, "email": "max@example.org"});
    with_token(&server, Method::PATCH, "/v1/accounts/me", token).json(&back).send().await.unwrap();
    refused(verify(&server, &self::token(&second)).await, ProblemCode::BadToken).await;
    let third = mail(&mailer, 4).await;
    assert_eq!(third.to, "max@example.org");
    assert_eq!(verify(&server, &self::token(&third)).await.status(), 204);
    assert!(self::account(&server, token).await.email_verified);
}

#[tokio::test]
async fn verification_mail_is_rate_limited() {
    let config = ServerConfig::default();
    let mailer = Arc::new(MemoryMailer::default());
    let sender = Arc::clone(&mailer);
    let Some(server) = TestServer::start_with_state(config, move |state| state.with_mailer(sender)).await else {
        return;
    };
    let session = create(&server, "Max", "max@example.org").await;
    mail(&mailer, 1).await;
    // Within the minute: accepted, not sent.
    let response =
        with_token(&server, Method::POST, "/v1/accounts/me/verification-mail", &session.access_token).send().await;
    assert_eq!(response.unwrap().status(), 202);
    no_more_mail(&mailer, 1).await;
    refused(
        server.http.post(server.url("/v1/accounts/me/verification-mail")).send().await.unwrap(),
        ProblemCode::Unauthorized,
    )
    .await;
}

#[tokio::test]
async fn password_reset() {
    let Some((server, mailer)) = mailing(ServerConfig::default()).await else { return };
    let session = create(&server, "Maxwellian", "max@example.org").await;
    let other: Session = sign_in(&server, "Maxwellian", PASSWORD).await.json().await.unwrap();
    mail(&mailer, 1).await; // the verification

    // An unknown address is accepted the same way, and nothing is sent.
    assert_eq!(request_reset(&server, "nobody@example.org").await.status(), 202);
    no_more_mail(&mailer, 1).await;
    refused(request_reset(&server, "nobody").await, ProblemCode::Invalid).await;

    // The address without regard to case.
    assert_eq!(request_reset(&server, "MAX@example.org").await.status(), 202);
    let sent = mail(&mailer, 2).await;
    assert_eq!(sent.to, "max@example.org");
    assert!(sent.subject.contains("password"), "{sent:?}");
    let secret = token(&sent);

    refused(reset(&server, "nonsense", NEW_PASSWORD).await, ProblemCode::BadToken).await;
    refused(reset(&server, &secret, "short").await, ProblemCode::Invalid).await;
    // A weak password leaves the token usable.
    refused(reset(&server, &secret, "MAXWELLIAN").await, ProblemCode::WeakPassword).await;
    assert_eq!(me(&server, &session.access_token).await.status(), 200);

    assert_eq!(reset(&server, &secret, NEW_PASSWORD).await.status(), 204);
    refused(reset(&server, &secret, "another password").await, ProblemCode::BadToken).await;
    // Every session ends; the new password signs in; the mail proved the address.
    for session in [&session, &other] {
        refused(me(&server, &session.access_token).await, ProblemCode::Unauthorized).await;
        let body = json!({"grant": "refresh", "refreshToken": session.refresh_token, "clientVersion": VERSION});
        refused(post(&server, "/v1/session", body).await, ProblemCode::BadCredentials).await;
    }
    refused(sign_in(&server, "Maxwellian", PASSWORD).await, ProblemCode::BadCredentials).await;
    let session: Session = sign_in(&server, "Maxwellian", NEW_PASSWORD).await.json().await.unwrap();
    assert!(session.account.email_verified);
}

#[tokio::test]
async fn password_reset_is_rate_limited_per_address() {
    let config = ServerConfig { mail_interval: Duration::from_secs(60), ..ServerConfig::default() };
    let mailer = Arc::new(MemoryMailer::default());
    let sender = Arc::clone(&mailer);
    let Some(server) = TestServer::start_with_state(config, move |state| state.with_mailer(sender)).await else {
        return;
    };
    server.user("Max").await; // no verification mail: made in the database
    let address = format!("{}@example.org", server.user("Moritz").await.id.as_str());
    for _ in 0..3 {
        assert_eq!(request_reset(&server, &address).await.status(), 202);
    }
    mail(&mailer, 1).await;
    no_more_mail(&mailer, 1).await;
}

#[tokio::test]
async fn mailed_tokens_expire() {
    let config = ServerConfig { mail_token_ttl: Duration::from_secs(1), ..ServerConfig::default() };
    let Some((server, mailer)) = mailing(config).await else { return };
    create(&server, "Max", "max@example.org").await;
    let verification = token(&mail(&mailer, 1).await);
    tokio::time::sleep(Duration::from_millis(150)).await;
    assert_eq!(request_reset(&server, "max@example.org").await.status(), 202);
    let reset_token = token(&mail(&mailer, 2).await);
    tokio::time::sleep(Duration::from_millis(1100)).await;
    refused(verify(&server, &verification).await, ProblemCode::BadToken).await;
    refused(reset(&server, &reset_token, NEW_PASSWORD).await, ProblemCode::BadToken).await;
}

#[tokio::test]
async fn without_mail_the_mail_endpoints_refuse() {
    let Some(server) = TestServer::start().await else { return };
    let info: ServerInfo = server.http.get(server.url("/v1/info")).send().await.unwrap().json().await.unwrap();
    assert!(!info.password_reset_by_email);
    // Accounts still need an email; it stays unverified.
    let session = create(&server, "Max", "max@example.org").await;
    assert!(!session.account.email_verified);

    refused(verify(&server, "anything").await, ProblemCode::MailUnavailable).await;
    refused(request_reset(&server, "max@example.org").await, ProblemCode::MailUnavailable).await;
    refused(reset(&server, "anything", NEW_PASSWORD).await, ProblemCode::MailUnavailable).await;
    let response =
        with_token(&server, Method::POST, "/v1/accounts/me/verification-mail", &session.access_token).send().await;
    refused(response.unwrap(), ProblemCode::MailUnavailable).await;
    let (tokens,): (i64,) =
        sqlx::query_as("SELECT count(*) FROM mail_tokens").fetch_one(&server.state.db).await.unwrap();
    assert_eq!(tokens, 0);
    // A changed email stays unverified, with no token made.
    let change = json!({"currentPassword": PASSWORD, "email": "moritz@example.org"});
    let response =
        with_token(&server, Method::PATCH, "/v1/accounts/me", &session.access_token).json(&change).send().await;
    let account: Account = response.unwrap().json().await.unwrap();
    assert!(!account.email_verified);
}

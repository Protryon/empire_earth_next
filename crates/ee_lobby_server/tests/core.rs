//! The core: health, unknown routes, the bearer check.

mod common;

use common::TestServer;
use ee_lobby_api::{Problem, ProblemCode};

#[tokio::test]
async fn health_and_not_found() {
    let Some(server) = TestServer::start().await else { return };
    let health = server.http.get(server.url("/healthz")).send().await.unwrap();
    assert_eq!(health.status(), 200);

    let missing = server.http.get(server.url("/v1/nothing")).send().await.unwrap();
    assert_eq!(missing.status(), 404);
    assert_eq!(missing.headers()["content-type"], "application/problem+json");
    let problem: Problem = missing.json().await.unwrap();
    assert_eq!(problem.code, ProblemCode::NotFound);
}

#[tokio::test]
async fn bearer_tokens_are_checked() {
    let Some(server) = TestServer::start().await else { return };
    let alice = server.user("alice").await;
    let state = &server.state;
    let caller = ee_lobby_server::auth::verify_access_token(state, &alice.token).await.unwrap().unwrap();
    assert_eq!((caller.account, caller.name.as_str()), (alice.id.clone(), "alice"));
    assert!(ee_lobby_server::auth::verify_access_token(state, "nonsense").await.unwrap().is_none());
    ee_lobby_server::auth::revoke_access_tokens(state, &alice.id).await.unwrap();
    assert!(ee_lobby_server::auth::verify_access_token(state, &alice.token).await.unwrap().is_none());
}

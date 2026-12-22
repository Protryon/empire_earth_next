//! Files: upload (checked against the hash, the size limit and the game's host), `HEAD`, `GET` with ranges, the
//! players' `hasFiles`, the launch's file check, and the release with the game.

mod common;

use common::{TestServer, TestUser};
use ee_lobby_api::{Id, Problem, ProblemCode, Sha256, Staging};
use ee_lobby_server::{ids, ServerConfig};
use reqwest::Method;
use serde_json::{json, Value};
use sha2::Digest;

/// A server whose files go to a directory of its own and are deleted as soon as no game uses them (no retention).
async fn start(max_file_bytes: u64) -> Option<TestServer> {
    let files_dir = std::env::temp_dir().join(format!("ee-lobby-files-{}", ids::new_id()));
    let mut config = ServerConfig { files_dir, max_file_bytes, ..ServerConfig::default() };
    config.maintenance.file_retention = std::time::Duration::ZERO;
    TestServer::start_with(config).await
}

fn sha256(bytes: &[u8]) -> Sha256 {
    Sha256::from_digest(sha2::Sha256::digest(bytes).into())
}

fn identity() -> Value {
    json!({"build": "59bdf152c", "data": "d4t4"})
}

async fn host(server: &TestServer, user: &TestUser, settings: Value) -> Id {
    let body = json!({"name": "Scenario", "maxPlayers": 2, "identity": identity(), "settings": settings});
    let response = server.as_user(user, Method::POST, "/v1/games").json(&body).send().await.unwrap();
    assert_eq!(response.status(), 201);
    response.json::<Staging>().await.unwrap().game.id
}

async fn upload(server: &TestServer, user: &TestUser, hash: &str, game: &Id, body: Vec<u8>) -> reqwest::Response {
    server.as_user(user, Method::PUT, &format!("/v1/files/{hash}?gameId={game}")).body(body).send().await.unwrap()
}

async fn refusal(response: reqwest::Response) -> ProblemCode {
    let status = response.status().as_u16();
    let problem: Problem = response.json().await.unwrap();
    assert_eq!(status, problem.code.status(), "{problem:?}");
    problem.code
}

#[tokio::test]
async fn uploads_are_checked_and_served() {
    let Some(server) = start(1024 * 1024).await else { return };
    let alice = server.user("alice").await;
    let bob = server.user("bob").await;
    let game = host(&server, &alice, json!({})).await;
    // Larger than the JSON body limit: files have their own.
    let content: Vec<u8> = (0..200_000u32).map(|i| (i % 251) as u8).collect();
    let hash = sha256(&content);

    let head = |user| server.as_user(user, Method::HEAD, &format!("/v1/files/{hash}")).send();
    assert_eq!(head(&bob).await.unwrap().status(), 404);
    let response = upload(&server, &alice, hash.as_str(), &game, b"something else".to_vec()).await;
    assert_eq!(refusal(response).await, ProblemCode::Invalid);
    let response = upload(&server, &alice, "not-a-hash", &game, content.clone()).await;
    assert_eq!(refusal(response).await, ProblemCode::Invalid);
    let response = upload(&server, &bob, hash.as_str(), &game, content.clone()).await;
    assert_eq!(refusal(response).await, ProblemCode::Forbidden);
    let unknown: Id = "game_unknown".parse().unwrap();
    let response = upload(&server, &alice, hash.as_str(), &unknown, content.clone()).await;
    assert_eq!(refusal(response).await, ProblemCode::NotFound);
    let response = server.http.put(server.url(&format!("/v1/files/{hash}?gameId={game}"))).send().await.unwrap();
    assert_eq!(refusal(response).await, ProblemCode::Unauthorized);
    assert_eq!(head(&bob).await.unwrap().status(), 404, "nothing was stored");

    assert_eq!(upload(&server, &alice, hash.as_str(), &game, content.clone()).await.status(), 201);
    assert_eq!(upload(&server, &alice, hash.as_str(), &game, content.clone()).await.status(), 201, "again: a no-op");
    let response = head(&bob).await.unwrap();
    assert_eq!(response.status(), 200);
    assert_eq!(response.headers()["content-length"], content.len().to_string());

    let response = server.as_user(&bob, Method::GET, &format!("/v1/files/{hash}")).send().await.unwrap();
    assert_eq!(response.status(), 200);
    assert_eq!(response.bytes().await.unwrap(), content);
    let response = server
        .as_user(&bob, Method::GET, &format!("/v1/files/{hash}"))
        .header("range", "bytes=100-199")
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 206);
    assert_eq!(response.bytes().await.unwrap(), content[100..200]);
    let missing = sha256(b"never uploaded");
    let response = server.as_user(&bob, Method::GET, &format!("/v1/files/{missing}")).send().await.unwrap();
    assert_eq!(refusal(response).await, ProblemCode::NotFound);
}

#[tokio::test]
async fn files_have_a_size_limit() {
    let Some(server) = start(16).await else { return };
    let alice = server.user("alice").await;
    let game = host(&server, &alice, json!({})).await;
    let content = b"seventeen bytes!!".to_vec();
    let response = upload(&server, &alice, sha256(&content).as_str(), &game, content).await;
    assert_eq!(refusal(response).await, ProblemCode::TooLarge);
    let content = b"sixteen bytes!!!".to_vec();
    assert_eq!(upload(&server, &alice, sha256(&content).as_str(), &game, content).await.status(), 201);
}

#[tokio::test]
async fn the_launch_needs_the_file_everywhere_and_it_goes_with_the_game() {
    let Some(server) = start(1024).await else { return };
    let alice = server.user("alice").await;
    let bob = server.user("bob").await;
    let content = b"a scenario".to_vec();
    let hash = sha256(&content);
    let game = host(&server, &alice, json!({"mode": "scenario", "file": hash, "fileName": "map.scn"})).await;
    let response = server
        .as_user(&bob, Method::POST, &format!("/v1/games/{game}/players"))
        .json(&json!({"identity": identity()}))
        .send()
        .await
        .unwrap();
    let staging: Staging = response.json().await.unwrap();
    assert!(staging.slots[0].has_files, "the host has its own file");
    assert!(!staging.slots[1].has_files);
    let ready = || server.as_user(&bob, Method::PUT, &format!("/v1/games/{game}/ready")).json(&json!({"ready": true}));
    assert_eq!(refusal(ready().send().await.unwrap()).await, ProblemCode::FilesMissing, "ready needs the file");

    let launch = || server.as_user(&alice, Method::POST, &format!("/v1/games/{game}/launch")).send();
    assert_eq!(refusal(launch().await.unwrap()).await, ProblemCode::NotReady, "bob is not ready");
    // bob watches instead: an observer needs no ready, only the file
    let response = server.as_user(&bob, Method::DELETE, &format!("/v1/games/{game}/players/me")).send().await.unwrap();
    assert_eq!(response.status(), 204);
    let response = server
        .as_user(&bob, Method::POST, &format!("/v1/games/{game}/players"))
        .json(&json!({"identity": identity(), "observer": true}))
        .send()
        .await
        .unwrap();
    let staging: Staging = response.json().await.unwrap();
    let bob_slot = staging.slots.iter().position(|slot| slot.user.as_ref().is_some_and(|u| u.id == bob.id)).unwrap();
    assert_eq!(refusal(launch().await.unwrap()).await, ProblemCode::FilesMissing, "not on the server");
    assert_eq!(upload(&server, &alice, hash.as_str(), &game, content.clone()).await.status(), 201);
    assert_eq!(refusal(launch().await.unwrap()).await, ProblemCode::FilesMissing, "bob lacks it");

    let mut bob_events = server.state.events.subscribe(&bob.id, None).live;
    let response = server.as_user(&bob, Method::GET, &format!("/v1/files/{hash}")).send().await.unwrap();
    assert_eq!(response.bytes().await.unwrap(), content);
    let mut has_files = false;
    while let Ok(envelope) = bob_events.try_recv() {
        if let ee_lobby_api::Event::Staging(event) = &envelope.event {
            has_files = event.staging.slots[bob_slot].has_files;
        }
    }
    assert!(has_files, "the download marks bob's slot");
    assert_eq!(ready().send().await.unwrap().status(), 204, "ready with the file");
    assert_eq!(launch().await.unwrap().status(), 202);

    // The game ends: its file goes, from the database and the disk.
    let path = server.state.config.files_dir.join(hash.as_str());
    assert!(path.exists());
    let response = server.as_user(&alice, Method::DELETE, &format!("/v1/games/{game}")).send().await.unwrap();
    assert_eq!(response.status(), 204);
    let head = server.as_user(&alice, Method::HEAD, &format!("/v1/files/{hash}")).send().await.unwrap();
    assert_eq!(head.status(), 404);
    assert!(!path.exists());
}

#[tokio::test]
async fn a_file_another_game_names_is_kept() {
    let Some(server) = start(1024).await else { return };
    let alice = server.user("alice").await;
    let bob = server.user("bob").await;
    let content = b"a saved game".to_vec();
    let hash = sha256(&content);
    let first = host(&server, &alice, json!({"mode": "saved_game", "file": hash})).await;
    assert_eq!(upload(&server, &alice, hash.as_str(), &first, content).await.status(), 201);
    host(&server, &bob, json!({"mode": "saved_game", "file": hash})).await;
    let response = server.as_user(&alice, Method::DELETE, &format!("/v1/games/{first}")).send().await.unwrap();
    assert_eq!(response.status(), 204);
    let head = server.as_user(&bob, Method::HEAD, &format!("/v1/files/{hash}")).send().await.unwrap();
    assert_eq!(head.status(), 200, "bob's game still names it");
}

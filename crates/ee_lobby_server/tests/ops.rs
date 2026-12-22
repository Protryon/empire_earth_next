//! Hardening and operations: the client address behind a trusted proxy, the rate limits, the retention sweeps, the
//! end of a session, `/readyz`, `/metrics` and the event stream's proxy headers.

mod common;

use std::time::Duration;

use common::TestServer;
use ee_lobby_api::{Id, Presence, Problem, ProblemCode, Staging};
use ee_lobby_server::limits::Rate;
use ee_lobby_server::metrics::MetricsExposure;
use ee_lobby_server::{ids, lifecycle, maintenance, social, ServerConfig};
use reqwest::Method;
use serde_json::json;

async fn refusal(response: reqwest::Response) -> ProblemCode {
    let status = response.status().as_u16();
    let problem: Problem = response.json().await.unwrap();
    assert_eq!(status, problem.code.status(), "{problem:?}");
    problem.code
}

/// A sign-in attempt from `forwarded` (as `CF-Connecting-IP`); the body is malformed, so only the limit is tested.
async fn sign_in_from(server: &TestServer, forwarded: &str) -> reqwest::Response {
    server
        .http
        .post(server.url("/v1/session"))
        .header("cf-connecting-ip", forwarded)
        .json(&json!({}))
        .send()
        .await
        .unwrap()
}

#[tokio::test]
async fn sign_in_is_limited_per_client_address_behind_a_trusted_proxy() {
    let mut config = ServerConfig { trusted_proxies: "127.0.0.1".parse().unwrap(), ..ServerConfig::default() };
    config.rate_limits.sign_in = Rate::new(2, 300);
    let Some(server) = TestServer::start_with(config).await else { return };
    for _ in 0..2 {
        assert_eq!(sign_in_from(&server, "198.51.100.1").await.status(), 422);
    }
    let limited = sign_in_from(&server, "198.51.100.1").await;
    assert_eq!(limited.headers()["retry-after"], "150");
    assert_eq!(refusal(limited).await, ProblemCode::RateLimited);
    assert_eq!(sign_in_from(&server, "198.51.100.2").await.status(), 422, "another client, its own bucket");
}

#[tokio::test]
async fn forwarding_headers_are_ignored_without_a_trusted_proxy() {
    let mut config = ServerConfig::default();
    config.rate_limits.sign_in = Rate::new(2, 300);
    let Some(server) = TestServer::start_with(config).await else { return };
    assert_eq!(sign_in_from(&server, "198.51.100.1").await.status(), 422);
    assert_eq!(sign_in_from(&server, "198.51.100.2").await.status(), 422);
    let limited = sign_in_from(&server, "198.51.100.3").await;
    assert_eq!(refusal(limited).await, ProblemCode::RateLimited, "every request is the loopback peer's");
}

#[tokio::test]
async fn room_creation_is_limited_per_account_and_the_global_ceiling_per_address() {
    let mut config = ServerConfig::default();
    config.rate_limits.rooms = Rate::new(1, 60);
    config.rate_limits.global = Rate::new(6, 60);
    let Some(server) = TestServer::start_with(config).await else { return };
    let alice = server.user("alice").await;
    let bob = server.user("bob").await;
    let create = |user, name: &str| server.as_user(user, Method::POST, "/v1/rooms").json(&json!({"name": name})).send();
    assert_eq!(create(&alice, "One").await.unwrap().status(), 201);
    assert_eq!(refusal(create(&alice, "Two").await.unwrap()).await, ProblemCode::RateLimited);
    assert_eq!(create(&bob, "Three").await.unwrap().status(), 201, "bob has his own bucket");
    // Three requests so far; three more fill the address's ceiling, the seventh is refused. Health is exempt.
    for _ in 0..3 {
        assert_eq!(server.as_user(&bob, Method::GET, "/v1/rooms").send().await.unwrap().status(), 200);
    }
    assert_eq!(
        refusal(server.as_user(&bob, Method::GET, "/v1/rooms").send().await.unwrap()).await,
        ProblemCode::RateLimited
    );
    assert_eq!(server.http.get(server.url("/healthz")).send().await.unwrap().status(), 200);
}

#[tokio::test]
async fn limits_can_be_turned_off() {
    let mut config = ServerConfig::default();
    config.rate_limits.enabled = false;
    config.rate_limits.sign_in = Rate::new(1, 300);
    let Some(server) = TestServer::start_with(config).await else { return };
    for _ in 0..3 {
        assert_eq!(sign_in_from(&server, "198.51.100.1").await.status(), 422);
    }
}

#[tokio::test]
async fn an_oversized_upload_is_refused_before_it_is_read() {
    let Some(server) = TestServer::start_with(ServerConfig { max_file_bytes: 8, ..ServerConfig::default() }).await
    else {
        return;
    };
    // No token: the declared length is refused before the account is even checked.
    let response = server.http.put(server.url("/v1/files/abc?gameId=x")).body(vec![0u8; 9]).send().await.unwrap();
    assert_eq!(refusal(response).await, ProblemCode::TooLarge);
}

#[tokio::test]
async fn sweeps_delete_expired_tokens_old_reports_and_unused_files() {
    let files_dir = std::env::temp_dir().join(format!("ee-lobby-sweep-{}", ids::new_id()));
    let Some(server) =
        TestServer::start_with(ServerConfig { files_dir: files_dir.clone(), ..ServerConfig::default() }).await
    else {
        return;
    };
    let db = &server.state.db;
    let alice = server.user("alice").await;
    let bob = server.user("bob").await;
    let expired = "now() - interval '1 minute'";
    for sql in [
        format!("INSERT INTO access_tokens (token_hash, account_id, expires_at) VALUES ('x', $1, {expired})"),
        format!(
            "INSERT INTO refresh_tokens (token_hash, account_id, family_id, expires_at) \
             VALUES ('y', $1, 'f', {expired})"
        ),
    ] {
        sqlx::query(&sql).bind(alice.id.as_str()).execute(db).await.unwrap();
    }
    sqlx::query(
        "INSERT INTO reports (reporter_id, reported_id, reason, created_at) \
         VALUES ($1, $2, 'old', now() - interval '91 days'), ($1, $2, 'new', now())",
    )
    .bind(alice.id.as_str())
    .bind(bob.id.as_str())
    .execute(db)
    .await
    .unwrap();
    // Files: unused for 31 days (goes), unused for a day (kept), old but still used by a game (kept).
    std::fs::create_dir_all(&files_dir).unwrap();
    for (hash, age) in [("a".repeat(64), 31), ("b".repeat(64), 1), ("c".repeat(64), 40)] {
        std::fs::write(files_dir.join(&hash), b"x").unwrap();
        sqlx::query("INSERT INTO files (sha256, size, last_used_at) VALUES ($1, 1, now() - make_interval(days => $2))")
            .bind(&hash)
            .bind(age)
            .execute(db)
            .await
            .unwrap();
    }
    sqlx::query("INSERT INTO file_games (sha256, game_id) VALUES ($1, 'game_live')")
        .bind("c".repeat(64))
        .execute(db)
        .await
        .unwrap();

    let report = maintenance::sweep(&server.state).await.unwrap();
    assert_eq!((report.access_tokens, report.refresh_tokens, report.reports, report.files), (1, 1, 1, 1));
    assert!(ee_lobby_server::auth::verify_access_token(&server.state, &alice.token).await.unwrap().is_some());
    let reasons: Vec<String> = sqlx::query_scalar("SELECT reason FROM reports").fetch_all(db).await.unwrap();
    assert_eq!(reasons, ["new"]);
    let mut files: Vec<String> = sqlx::query_scalar("SELECT sha256 FROM files").fetch_all(db).await.unwrap();
    files.sort();
    assert_eq!(files, ["b".repeat(64), "c".repeat(64)]);
    assert!(!files_dir.join("a".repeat(64)).exists() && files_dir.join("b".repeat(64)).exists());

    // A restart: the previous run's games are gone, so their references go and the retention starts now.
    assert_eq!(maintenance::release_previous_run(&server.state).await.unwrap(), 1);
    let fresh: bool =
        sqlx::query_scalar("SELECT last_used_at > now() - interval '1 minute' FROM files WHERE sha256 = $1")
            .bind("c".repeat(64))
            .fetch_one(db)
            .await
            .unwrap();
    assert!(fresh, "released files start their retention");
    assert_eq!(maintenance::sweep(&server.state).await.unwrap().files, 0);
    let _ = std::fs::remove_dir_all(files_dir);
}

#[tokio::test]
async fn a_released_file_is_kept_for_the_retention_period() {
    let files_dir = std::env::temp_dir().join(format!("ee-lobby-keep-{}", ids::new_id()));
    let Some(server) =
        TestServer::start_with(ServerConfig { files_dir: files_dir.clone(), ..ServerConfig::default() }).await
    else {
        return;
    };
    let alice = server.user("alice").await;
    let content = b"a scenario".to_vec();
    let hash = <sha2::Sha256 as sha2::Digest>::digest(&content);
    let hash = ee_lobby_api::Sha256::from_digest(hash.into());
    let body = json!({"name": "G", "maxPlayers": 2, "identity": {"build": "b", "data": "d"},
                      "settings": {"mode": "scenario", "file": hash}});
    let staging: Staging =
        server.as_user(&alice, Method::POST, "/v1/games").json(&body).send().await.unwrap().json().await.unwrap();
    let game = staging.game.id;
    let upload = server.as_user(&alice, Method::PUT, &format!("/v1/files/{hash}?gameId={game}")).body(content);
    assert_eq!(upload.send().await.unwrap().status(), 201);
    let dissolve = server.as_user(&alice, Method::DELETE, &format!("/v1/games/{game}")).send().await.unwrap();
    assert_eq!(dissolve.status(), 204);
    let head = server.as_user(&alice, Method::HEAD, &format!("/v1/files/{hash}")).send().await.unwrap();
    assert_eq!(head.status(), 200, "kept for 30 days after its last use");
    assert!(files_dir.join(hash.as_str()).exists());
    let _ = std::fs::remove_dir_all(files_dir);
}

#[tokio::test]
async fn a_session_end_leaves_the_game_the_room_and_presence() {
    let Some(server) = TestServer::start().await else { return };
    let alice = server.user("alice").await;
    let room = server.as_user(&alice, Method::POST, "/v1/rooms").json(&json!({"name": "Den"})).send().await.unwrap();
    let room: ee_lobby_api::Room = room.json().await.unwrap();
    let body = json!({"name": "G", "maxPlayers": 2, "identity": {"build": "b", "data": "d"}, "settings": {}});
    let hosted = server.as_user(&alice, Method::POST, "/v1/games").json(&body).send().await.unwrap();
    assert_eq!(hosted.status(), 201);
    let social = social::social(&server.state);
    assert_eq!(social.summary(&alice.id, "alice").presence, Presence::InStaging);
    let mut events = server.state.events.subscribe(&alice.id, None).live;

    lifecycle::on_session_ended(&server.state, &alice.id).await;

    assert_eq!(server.state.games.game_of(&alice.id), None);
    assert!(server.state.games.read(|games| games.games.is_empty()), "a host's game is dissolved");
    assert!(!social.is_present(&alice.id));
    assert_eq!(social.members(&room.id), Err(ProblemCode::NotFound), "her room emptied and went");
    let mut ended = false;
    while let Ok(envelope) = events.try_recv() {
        ended |= matches!(envelope.event, ee_lobby_api::Event::SessionEnded(_));
    }
    assert!(ended, "her streams are told to close");
}

#[tokio::test]
async fn readiness_metrics_and_stream_headers() {
    let Some(server) =
        TestServer::start_with(ServerConfig { metrics: MetricsExposure::Main, ..ServerConfig::default() }).await
    else {
        return;
    };
    assert_eq!(server.http.get(server.url("/readyz")).send().await.unwrap().status(), 200);
    let alice = server.user("alice").await;
    let stream = server.as_user(&alice, Method::GET, "/v1/events").send().await.unwrap();
    assert_eq!(stream.headers()["cache-control"], "no-cache");
    assert_eq!(stream.headers()["x-accel-buffering"], "no");
    let game: Id = "game_missing".parse().unwrap();
    let missing = server.as_user(&alice, Method::GET, &format!("/v1/games/{game}")).send().await.unwrap();
    assert_eq!(missing.status(), 404);
    // The stream counts once its body is being read; wait for the gauge.
    for _ in 0..50 {
        if server.state.metrics.event_streams() == 1 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }

    let text = server.http.get(server.url("/metrics")).send().await.unwrap().text().await.unwrap();
    assert!(text.contains("ee_lobby_http_requests_total{method=\"GET\",route=\"/readyz\",status=\"200\"} 1"), "{text}");
    assert!(text.contains("route=\"/v1/games/{game_id}\",status=\"404\"} 1"), "templates, not ids: {text}");
    assert!(text.contains("ee_lobby_event_streams 1"), "{text}");
    assert!(text.contains("ee_lobby_relay_connections 0"), "{text}");
    assert!(text.contains("ee_lobby_games{status=\"open\"} 0"), "{text}");
    drop(stream);

    let Some(plain) = TestServer::start().await else { return };
    assert_eq!(plain.http.get(plain.url("/metrics")).send().await.unwrap().status(), 404, "off by default");
}

#[test]
fn keep_alives_stay_under_the_proxy_idle_timeout() {
    // Cloudflare drops a connection idle for 100 s.
    let config = ServerConfig::default();
    let limit = Duration::from_secs(100);
    assert!(config.social.keep_alive <= Duration::from_secs(30) && config.social.keep_alive < limit);
    let relay = ee_lobby_server::relay::RelaySettings::default();
    assert!(relay.keep_alive < relay.idle_timeout && relay.idle_timeout < limit);
    assert!(config.max_file_bytes < lifecycle::CLOUDFLARE_BODY_LIMIT);
}

//! The client's mechanics against small mock servers (axum on loopback): problems, sessions and the
//! refresh-and-retry, the event stream's reconnect, files, the UI handle.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::body::{Body, Bytes};
use axum::extract::{Path, Query, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, patch, post, put};
use axum::{Json, Router};
use ee_lobby_api::event::AnnouncementEvent;
use ee_lobby_api::game::GameListQuery;
use ee_lobby_api::{Event, GameStatus, Id, LobbyConfig, Problem, ProblemCode, SlotPatch};
use ee_lobby_client::client::{sha256_of, ClientError, EventItem, LobbyClient, LobbyHandle};
use serde_json::{json, Value};

const VERSION: &str = "1.2.3-test";

/// Serves `router` on a loopback port; returns a client of it.
async fn serve(router: Router) -> LobbyClient {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    let config =
        LobbyConfig { server: format!("http://{address}"), allow_insecure_loopback: true, ..Default::default() };
    LobbyClient::new(&config.settings().unwrap(), VERSION).unwrap()
}

fn problem(code: ProblemCode) -> Response {
    let status = StatusCode::from_u16(code.status()).unwrap();
    (status, [(header::CONTENT_TYPE, "application/problem+json")], Json(Problem::new(code).with_detail("mock")))
        .into_response()
}

fn session(access: &str, refresh: &str) -> Value {
    json!({"accessToken": access, "expiresIn": 900, "refreshToken": refresh,
           "account": {"id": "user_0001", "name": "Max", "email": "max@example.org", "emailVerified": false,
                       "created": "2026-12-09T10:00:00Z"}})
}

fn bearer(headers: &HeaderMap) -> String {
    headers.get(header::AUTHORIZATION).and_then(|v| v.to_str().ok()).unwrap_or("").to_owned()
}

fn id(text: &str) -> Id {
    text.parse().unwrap()
}

/// Counts and remembers what the mock session endpoint saw.
#[derive(Default)]
struct Sessions {
    refreshes: AtomicUsize,
    bodies: Mutex<Vec<Value>>,
    user_agents: Mutex<Vec<String>>,
    /// Refuse refreshes (the refresh token was revoked).
    refuse_refresh: std::sync::atomic::AtomicBool,
}

/// `/v1/session`: password `pw` gives access `a1`/refresh `r1`; refresh `rN` gives `a(N+1)`/`r(N+1)`.
fn session_routes(sessions: Arc<Sessions>) -> Router {
    Router::new()
        .route(
            "/v1/session",
            post(|State(s): State<Arc<Sessions>>, headers: HeaderMap, Json(body): Json<Value>| async move {
                s.bodies.lock().unwrap().push(body.clone());
                let agent = headers.get(header::USER_AGENT).and_then(|v| v.to_str().ok()).unwrap_or("");
                s.user_agents.lock().unwrap().push(agent.to_owned());
                match body["grant"].as_str() {
                    Some("password") if body["password"] == "pw" => Json(session("a1", "r1")).into_response(),
                    Some("refresh") if !s.refuse_refresh.load(Ordering::SeqCst) => {
                        let n: usize = body["refreshToken"].as_str().unwrap()[1..].parse().unwrap();
                        s.refreshes.fetch_add(1, Ordering::SeqCst);
                        // slow enough that calls refused together overlap
                        tokio::time::sleep(Duration::from_millis(50)).await;
                        Json(session(&format!("a{}", n + 1), &format!("r{}", n + 1))).into_response()
                    }
                    _ => problem(ProblemCode::BadCredentials),
                }
            })
            .delete(|| async { StatusCode::NO_CONTENT }),
        )
        .with_state(sessions)
}

#[tokio::test]
async fn problems_statuses_and_bodies_are_told_apart() {
    let router = Router::new().route("/v1/info", get(|| async { problem(ProblemCode::ClientTooOld) }));
    let client = serve(router).await;

    let error = client.server_info().await.unwrap_err();
    assert_eq!(error.code(), Some(ProblemCode::ClientTooOld));
    let ClientError::Problem(problem) = error else { panic!() };
    assert_eq!((problem.status, problem.detail.as_deref()), (426, Some("mock")));

    assert!(matches!(client.me().await, Err(ClientError::NotSignedIn)), "no call without a session");
}

#[tokio::test]
async fn unexpected_statuses_and_bodies() {
    let sessions = Arc::new(Sessions::default());
    let router = Router::new()
        .route("/v1/accounts/me", get(|| async { (StatusCode::BAD_GATEWAY, "upstream down") }))
        .route("/v1/rooms", get(|| async { Json(json!({"not": "a list"})) }))
        .merge(session_routes(sessions));
    let client = serve(router).await;
    client.sign_in("Max", "pw").await.unwrap();
    assert!(matches!(client.me().await, Err(ClientError::Status(502))));
    assert!(matches!(client.rooms().await, Err(ClientError::Body(_))));
}

#[tokio::test]
async fn invalid_requests_are_not_sent() {
    let client = serve(Router::new()).await;
    // checked before the session: nothing reaches the (empty) server
    let error = client.find_users("").await.unwrap_err();
    assert!(matches!(error, ClientError::Invalid(_)), "{error:?}");
    let error = client.update_slot(&id("game_0001"), 16, &SlotPatch::default()).await.unwrap_err();
    assert!(matches!(error, ClientError::Invalid(_)), "{error:?}");
}

#[tokio::test]
async fn sign_in_keeps_the_session_and_never_shows_secrets() {
    let sessions = Arc::new(Sessions::default());
    let client = serve(session_routes(sessions.clone())).await;
    assert_eq!(client.sign_in("Max", "wrong").await.unwrap_err().code(), Some(ProblemCode::BadCredentials));
    assert!(!client.is_signed_in());

    let account = client.sign_in("Max", "pw").await.unwrap();
    assert_eq!(account.name, "Max");
    assert_eq!(client.refresh_token().as_deref(), Some("r1"));
    let body = sessions.bodies.lock().unwrap()[1].clone();
    assert_eq!(body, json!({"grant": "password", "name": "Max", "password": "pw", "clientVersion": VERSION}));
    assert_eq!(sessions.user_agents.lock().unwrap()[1], format!("EmpireEarthAoC/{VERSION}"));

    let debug = format!("{client:?}");
    assert!(!debug.contains("a1") && !debug.contains("r1") && debug.contains("***"), "{debug}");

    client.sign_out().await.unwrap();
    assert!(!client.is_signed_in() && client.refresh_token().is_none());
}

#[tokio::test]
async fn an_unauthorized_call_refreshes_once_and_retries() {
    let sessions = Arc::new(Sessions::default());
    let calls = Arc::new(AtomicUsize::new(0));
    let rooms = {
        let calls = calls.clone();
        get(move |headers: HeaderMap| {
            let calls = calls.clone();
            async move {
                calls.fetch_add(1, Ordering::SeqCst);
                // only the refreshed token is current
                if bearer(&headers) == "Bearer a2" {
                    Json(json!([])).into_response()
                } else {
                    problem(ProblemCode::Unauthorized)
                }
            }
        })
    };
    let router = Router::new()
        .route("/v1/rooms", rooms)
        .route("/v1/accounts/me", get(|| async { problem(ProblemCode::Forbidden) }))
        .merge(session_routes(sessions.clone()));
    let client = serve(router).await;
    client.sign_in("Max", "pw").await.unwrap();

    // two calls refused together refresh once
    let (a, b) = tokio::join!(client.rooms(), client.rooms());
    assert!(a.unwrap().is_empty() && b.unwrap().is_empty());
    assert_eq!(sessions.refreshes.load(Ordering::SeqCst), 1);
    assert_eq!(client.refresh_token().as_deref(), Some("r2"), "the rotated token is kept");
    assert_eq!(calls.load(Ordering::SeqCst), 4);

    // other refusals are not retried
    assert_eq!(client.me().await.unwrap_err().code(), Some(ProblemCode::Forbidden));
    assert_eq!(sessions.refreshes.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn a_refused_refresh_ends_the_session() {
    let sessions = Arc::new(Sessions::default());
    let router = Router::new()
        .route("/v1/rooms", get(|| async { problem(ProblemCode::Unauthorized) }))
        .merge(session_routes(sessions.clone()));
    let client = serve(router).await;
    client.sign_in("Max", "pw").await.unwrap();
    sessions.refuse_refresh.store(true, Ordering::SeqCst);
    assert_eq!(client.rooms().await.unwrap_err().code(), Some(ProblemCode::BadCredentials));
    assert!(!client.is_signed_in() && client.refresh_token().is_none());
    assert!(matches!(client.rooms().await, Err(ClientError::NotSignedIn)));
}

#[tokio::test]
async fn resume_signs_in_with_a_stored_refresh_token() {
    let sessions = Arc::new(Sessions::default());
    let client = serve(session_routes(sessions.clone())).await;
    client.resume("r7").await.unwrap();
    assert_eq!(client.refresh_token().as_deref(), Some("r8"));
    assert_eq!(sessions.bodies.lock().unwrap()[0]["clientVersion"], VERSION);
}

/// What the mock event stream saw.
#[derive(Default)]
struct Stream {
    connections: AtomicUsize,
    last_event_ids: Mutex<Vec<Option<String>>>,
}

fn sse(body: String) -> Response {
    ([(header::CONTENT_TYPE, "text/event-stream")], Body::from(body)).into_response()
}

fn announcement(id: u64, text: &str) -> String {
    let event = Event::Announcement(AnnouncementEvent { text: text.to_owned() });
    format!("id: {id}\r\nevent: announcement\r\ndata: {}\r\n\r\n", serde_json::to_string(&event).unwrap())
}

#[tokio::test]
async fn the_event_stream_reconnects_with_last_event_id() {
    let stream = Arc::new(Stream::default());
    let events = get(|State(s): State<Arc<Stream>>, headers: HeaderMap| async move {
        let n = s.connections.fetch_add(1, Ordering::SeqCst);
        let last = headers.get("last-event-id").map(|v| v.to_str().unwrap().to_owned());
        s.last_event_ids.lock().unwrap().push(last);
        match n {
            // two events, a comment, then the connection drops (a short retry keeps the test fast)
            0 => sse(format!("retry: 10\n: keep-alive\n\n{}{}", announcement(1, "one"), announcement(2, "two"))),
            // the server's backlog no longer reaches back: reset, then live events, then the session ends
            1 => sse(format!(
                "event: reset\ndata: {{}}\n\n{}id: 4\nevent: session_ended\ndata: {}\n\n",
                announcement(3, "three"),
                json!({"type": "session_ended", "reason": "signed_in_elsewhere"})
            )),
            _ => panic!("no reconnect after session_ended"),
        }
    });
    let sessions = Arc::new(Sessions::default());
    let router = Router::new().route("/v1/events", events).with_state(stream.clone()).merge(session_routes(sessions));
    let client = serve(router).await;
    client.sign_in("Max", "pw").await.unwrap();

    let mut events = client.events();
    let mut items = Vec::new();
    while let Some(item) = tokio::time::timeout(Duration::from_secs(10), events.next()).await.unwrap() {
        items.push(item);
    }
    let summary: Vec<String> = items
        .iter()
        .map(|item| match item {
            EventItem::Event { seq, event } => format!("{seq} {}", event.name()),
            EventItem::Opened => "opened".to_owned(),
            EventItem::Reconnected => "reconnected".to_owned(),
            EventItem::ResyncNeeded => "resync".to_owned(),
            EventItem::Disconnected(_) => "disconnected".to_owned(),
            EventItem::Ended(error) => format!("ended {}", error.is_some()),
        })
        .collect();
    assert_eq!(
        summary,
        [
            "opened",
            "1 announcement",
            "2 announcement",
            "disconnected",
            "reconnected",
            "resync",
            "3 announcement",
            "4 session_ended",
            "ended false"
        ]
    );
    assert_eq!(*stream.last_event_ids.lock().unwrap(), [None, Some("2".to_owned())]);
    assert_eq!(stream.connections.load(Ordering::SeqCst), 2);
}

#[tokio::test]
async fn the_event_stream_ends_without_a_session() {
    let client = serve(Router::new()).await;
    let mut events = client.events();
    assert!(matches!(events.next().await, Some(EventItem::Ended(Some(ClientError::NotSignedIn)))));
    assert!(events.next().await.is_none());
}

/// What the mock file store holds.
#[derive(Default)]
struct Files {
    stored: Mutex<Vec<(String, String, Vec<u8>)>>,
}

#[tokio::test]
async fn files_are_addressed_by_their_hash() {
    let files = Arc::new(Files::default());
    let routes = Router::new()
        .route(
            "/v1/files/{sha}",
            put(
                |State(f): State<Arc<Files>>,
                 Path(sha): Path<String>,
                 Query(query): Query<std::collections::HashMap<String, String>>,
                 headers: HeaderMap,
                 body: Bytes| async move {
                    assert_eq!(headers[header::CONTENT_TYPE], "application/octet-stream");
                    f.stored.lock().unwrap().push((sha, query["gameId"].clone(), body.to_vec()));
                    StatusCode::CREATED
                },
            )
            .get(|State(f): State<Arc<Files>>, Path(sha): Path<String>| async move {
                let stored = f.stored.lock().unwrap();
                match stored.iter().find(|(s, ..)| *s == sha) {
                    Some((_, _, data)) => data.clone().into_response(),
                    // a corrupt answer for any other hash
                    None if sha.starts_with("00") => b"corrupt".to_vec().into_response(),
                    None => problem(ProblemCode::NotFound),
                }
            })
            .head(|State(f): State<Arc<Files>>, Path(sha): Path<String>| async move {
                let found = f.stored.lock().unwrap().iter().any(|(s, ..)| *s == sha);
                if found {
                    StatusCode::OK
                } else {
                    StatusCode::NOT_FOUND
                }
            }),
        )
        .with_state(files.clone());
    let client = serve(routes.merge(session_routes(Arc::new(Sessions::default())))).await;
    client.sign_in("Max", "pw").await.unwrap();

    let data = b"a scenario".to_vec();
    let expected = sha256_of(&data);
    assert!(!client.has_file(&expected).await.unwrap());
    let sha = client.upload_file(&id("game_0001"), data.clone()).await.unwrap();
    assert_eq!(sha, expected);
    assert_eq!(files.stored.lock().unwrap()[0].0, sha.as_str());
    assert_eq!(files.stored.lock().unwrap()[0].1, "game_0001");
    assert!(client.has_file(&sha).await.unwrap());
    assert_eq!(client.download_file(&sha).await.unwrap(), data);
    let seen = std::sync::Mutex::new(Vec::new());
    let fetched = client.download_file_with_progress(&sha, |got, total| seen.lock().unwrap().push((got, total)));
    assert_eq!(fetched.await.unwrap(), data);
    let seen = seen.into_inner().unwrap();
    let size = data.len() as u64;
    assert_eq!(seen.first(), Some(&(0, Some(size))), "the start, with the length");
    assert_eq!(seen.last(), Some(&(size, Some(size))), "every byte");

    let other: ee_lobby_api::Sha256 = format!("00{}", &expected.as_str()[2..]).parse().unwrap();
    assert!(matches!(client.download_file(&other).await, Err(ClientError::Body(_))));
}

#[tokio::test]
async fn queries_and_merge_patches_go_out_as_the_spec_says() {
    let seen = Arc::new(Mutex::new(Vec::<String>::new()));
    let staging = json!({"game": {"id": "game_0001", "name": "G", "host": {"id": "user_0001", "name": "Max",
                         "presence": "in_staging"}, "players": 1, "maxPlayers": 2, "status": "open",
                         "passwordProtected": false}, "slots": [], "settings": {"file": null, "fileName": null},
                         "revision": 2});
    let routes = Router::new()
        .route(
            "/v1/games",
            get(|State(seen): State<Arc<Mutex<Vec<String>>>>, uri: axum::http::Uri| async move {
                seen.lock().unwrap().push(uri.query().unwrap_or("").to_owned());
                Json(json!([]))
            }),
        )
        .route(
            "/v1/games/{game}/slots/{slot}",
            patch(
                move |State(seen): State<Arc<Mutex<Vec<String>>>>,
                      Path((game, slot)): Path<(String, u8)>,
                      headers: HeaderMap,
                      body: String| async move {
                    let media = headers[header::CONTENT_TYPE].to_str().unwrap().to_owned();
                    seen.lock().unwrap().push(format!("{game} {slot} {media} {body}"));
                    Json(staging)
                },
            ),
        )
        .with_state(seen.clone());
    let client = serve(routes.merge(session_routes(Arc::new(Sessions::default())))).await;
    client.sign_in("Max", "pw").await.unwrap();

    client.games(&GameListQuery::default()).await.unwrap();
    let query = GameListQuery { status: Some(GameStatus::Open), room_id: Some(id("room_0001")), q: Some("a b".into()) };
    client.games(&query).await.unwrap();
    let patch = SlotPatch { team: Some(2), ..Default::default() };
    let staging = client.update_slot(&id("game_0001"), 3, &patch).await.unwrap();
    assert_eq!(staging.revision, 2);
    assert_eq!(
        *seen.lock().unwrap(),
        ["", "status=open&roomId=room_0001&q=a+b", r#"game_0001 3 application/merge-patch+json {"team":2}"#]
    );
}

#[test]
fn the_handle_serves_a_polling_caller() {
    let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(1).enable_all().build().unwrap();
    let router = Router::new().route(
        "/v1/info",
        get(|| async { Json(json!({"name": "Mock", "apiVersion": "1", "minClientVersion": "0.0.0"})) }),
    );
    let client = runtime.block_on(serve(router));
    let handle = LobbyHandle::new(client, runtime.handle().clone());

    let mut pending = handle.run(|client| async move { client.server_info().await });
    let info = loop {
        if let Some(result) = pending.poll() {
            break result.unwrap();
        }
        std::thread::sleep(Duration::from_millis(5));
    };
    assert_eq!(info.name, "Mock");
    assert!(pending.is_done() && pending.poll().is_none());

    // the event stream, polled the same way: no session, so it ends at once
    let mut events = handle.events();
    let item = loop {
        if let Some(item) = events.try_next() {
            break item;
        }
        std::thread::sleep(Duration::from_millis(5));
    };
    assert!(matches!(item, EventItem::Ended(Some(ClientError::NotSignedIn))));
}

#[test]
fn settings_default_to_play_and_an_explicitly_empty_server_is_lan_only() {
    let default = LobbyConfig::default().settings().unwrap();
    assert_eq!(default.server.as_ref().unwrap().as_str(), ee_lobby_api::config::DEFAULT_SERVER);
    assert!(LobbyClient::new(&default, VERSION).is_ok());
    let settings = LobbyConfig { server: String::new(), ..Default::default() }.settings().unwrap();
    assert!(matches!(LobbyClient::new(&settings, VERSION), Err(ClientError::NotConfigured)));
    let missing_ca = LobbyConfig {
        server: "https://lobby.example.org".into(),
        ca_file: "/nonexistent/ca.pem".into(),
        ..Default::default()
    };
    assert!(matches!(LobbyClient::new(&missing_ca.settings().unwrap(), VERSION), Err(ClientError::Config(_))));
}

#[tokio::test]
async fn a_lan_join_holds_a_session_without_an_account() {
    let router = Router::new()
        .route(
            "/v1/lan/join",
            post(|Json(body): Json<Value>| async move {
                if body["password"] != "pw" {
                    return problem(ProblemCode::WrongPassword);
                }
                Json(json!({"accessToken": "lan-token", "id": "member_01", "name": body["name"],
                            "gameId": "game_0001"}))
                .into_response()
            }),
        )
        // answers not_found to the LAN session's bearer, unauthorized to anything else
        .route(
            "/v1/games/{game}",
            get(|headers: HeaderMap| async move {
                problem(if bearer(&headers) == "Bearer lan-token" {
                    ProblemCode::NotFound
                } else {
                    ProblemCode::Unauthorized
                })
            }),
        );
    let client = serve(router).await;
    assert!(matches!(client.lan_join(" Max", None).await, Err(ClientError::Invalid(_))), "checked before sending");
    assert_eq!(client.lan_join("Max", Some("no")).await.unwrap_err().code(), Some(ProblemCode::WrongPassword));
    assert!(!client.is_signed_in() && client.lan_member().is_none());

    let session = client.lan_join("Max", Some("pw")).await.unwrap();
    assert_eq!((session.id.as_str(), session.game_id.as_str()), ("member_01", "game_0001"));
    assert!(client.is_signed_in() && client.account().is_none() && client.refresh_token().is_none());
    let member = client.lan_member().unwrap();
    assert_eq!((member.name.as_str(), member.game_id.as_str()), ("Max", "game_0001"));
    let error = client.staging(&id("game_0001")).await.unwrap_err();
    assert_eq!(error.code(), Some(ProblemCode::NotFound), "the session token goes out as the bearer");
    assert!(!format!("{client:?}").contains("lan-token"));
}

#[test]
fn a_lan_client_speaks_plain_http_to_any_address() {
    let client = LobbyClient::for_lan("http://192.168.1.20:8888/".parse().unwrap(), VERSION).unwrap();
    assert_eq!(client.server().as_str(), "http://192.168.1.20:8888/");
}

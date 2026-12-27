//! The game list, staging and the launch: every operation and refusal, with the events each change pushes.

mod common;

use std::sync::Arc;

use common::{TestServer, TestUser};
use ee_lobby_api::event::RemovalReason;
use ee_lobby_api::{Event, GameStatus, GameSummary, Id, Problem, ProblemCode, SlotKind, Staging};
use ee_lobby_server::events::Envelope;
use reqwest::Method;
use serde_json::{json, Value};
use tokio::sync::broadcast;

/// The events one account receives, read in-process.
struct Inbox {
    account: Id,
    live: broadcast::Receiver<Arc<Envelope>>,
}

impl Inbox {
    fn new(server: &TestServer, user: &TestUser) -> Self {
        Self { account: user.id.clone(), live: server.state.events.subscribe(&user.id, None).live }
    }

    /// Everything addressed to the account since the last call (events are published before a response).
    fn drain(&mut self) -> Vec<Event> {
        let mut events = Vec::new();
        while let Ok(envelope) = self.live.try_recv() {
            if envelope.audience.includes(&self.account) {
                events.push(envelope.event.clone());
            }
        }
        events
    }

    fn stagings(&mut self) -> Vec<Staging> {
        self.drain()
            .into_iter()
            .filter_map(|event| match event {
                Event::Staging(event) => Some(event.staging),
                _ => None,
            })
            .collect()
    }
}

fn identity() -> Value {
    json!({"build": "59bdf152c", "data": "d4t4"})
}

fn create(name: &str, max_players: u8) -> Value {
    json!({"name": name, "maxPlayers": max_players, "identity": identity(), "settings": {"mode": "random_map"}})
}

async fn send(
    server: &TestServer,
    user: &TestUser,
    method: Method,
    path: &str,
    body: Option<Value>,
) -> reqwest::Response {
    let mut request = server.as_user(user, method, path);
    if let Some(body) = body {
        request = request.json(&body);
    }
    request.send().await.unwrap()
}

/// A JSON merge patch (`application/merge-patch+json`).
async fn merge_patch(server: &TestServer, user: &TestUser, path: String, body: Value) -> reqwest::Response {
    server
        .as_user(user, Method::PATCH, &path)
        .header("content-type", "application/merge-patch+json")
        .body(body.to_string())
        .send()
        .await
        .unwrap()
}

/// A refusal's code, checking the status that goes with it.
async fn refusal(response: reqwest::Response) -> ProblemCode {
    let status = response.status().as_u16();
    let problem: Problem = response.json().await.unwrap();
    assert_eq!(status, problem.code.status(), "{problem:?}");
    problem.code
}

async fn host(server: &TestServer, user: &TestUser, body: Value) -> Staging {
    let response = send(server, user, Method::POST, "/v1/games", Some(body)).await;
    assert_eq!(response.status(), 201);
    response.json().await.unwrap()
}

async fn join(server: &TestServer, user: &TestUser, game: &Id) -> Staging {
    let response =
        send(server, user, Method::POST, &format!("/v1/games/{game}/players"), Some(json!({"identity": identity()})))
            .await;
    assert_eq!(response.status(), 200);
    response.json().await.unwrap()
}

async fn list(server: &TestServer, user: &TestUser, query: &str) -> Vec<GameSummary> {
    let response = send(server, user, Method::GET, &format!("/v1/games{query}"), None).await;
    assert_eq!(response.status(), 200);
    response.json().await.unwrap()
}

#[tokio::test]
async fn hosting_listing_and_reading_staging() {
    let Some(server) = TestServer::start().await else { return };
    let alice = server.user("alice").await;
    let bob = server.user("bob").await;
    let mut bob_inbox = Inbox::new(&server, &bob);

    let response = server.http.get(server.url("/v1/games")).send().await.unwrap();
    assert_eq!(refusal(response).await, ProblemCode::Unauthorized);
    let response = send(&server, &alice, Method::POST, "/v1/games", Some(create("Game", 9))).await;
    assert_eq!(refusal(response).await, ProblemCode::Invalid);

    let mut body = create("Alice's Game", 4);
    body["password"] = json!("secret");
    body["roomId"] = json!("room_0001");
    let staging = host(&server, &alice, body).await;
    let game = staging.game.id.clone();
    assert_eq!(staging.slots.len(), 4);
    assert_eq!(staging.slots[0].kind, SlotKind::Human);
    assert_eq!(staging.slots[0].user.as_ref().unwrap().id, alice.id);
    assert!(staging.slots[1..].iter().all(|slot| slot.kind == SlotKind::Open));
    assert!(staging.game.password_protected);
    assert_eq!((staging.game.players, staging.game.status), (1, GameStatus::Open));
    let events = bob_inbox.drain();
    assert!(
        events.iter().any(|event| matches!(event, Event::GameListed(listed) if listed.game.id == game)),
        "{events:?}"
    );

    host(&server, &bob, create("Bob's Battle", 2)).await;
    let all = list(&server, &bob, "").await;
    assert_eq!(all.iter().map(|game| game.name.as_str()).collect::<Vec<_>>(), ["Alice's Game", "Bob's Battle"]);
    assert_eq!(list(&server, &bob, "?q=BATTLE").await.len(), 1);
    assert_eq!(list(&server, &bob, "?roomId=room_0001").await[0].id, game);
    assert_eq!(list(&server, &bob, "?status=full").await.len(), 0);
    assert_eq!(list(&server, &bob, "?status=open").await.len(), 2);
    let response = send(&server, &bob, Method::GET, "/v1/games?status=nonsense", None).await;
    assert_eq!(refusal(response).await, ProblemCode::Invalid);

    let response = send(&server, &alice, Method::GET, &format!("/v1/games/{game}"), None).await;
    assert_eq!(response.json::<Staging>().await.unwrap(), staging);
    let response = send(&server, &bob, Method::GET, &format!("/v1/games/{game}"), None).await;
    assert_eq!(refusal(response).await, ProblemCode::Forbidden);
    let response = send(&server, &bob, Method::GET, "/v1/games/game_unknown", None).await;
    assert_eq!(refusal(response).await, ProblemCode::NotFound);
}

#[tokio::test]
async fn joining_is_checked() {
    let Some(server) = TestServer::start().await else { return };
    let alice = server.user("alice").await;
    let bob = server.user("bob").await;
    let carol = server.user("carol").await;
    let mut body = create("Locked", 2);
    body["password"] = json!("secret");
    let game = host(&server, &alice, body).await.game.id;
    let path = format!("/v1/games/{game}/players");

    let attempt = |user, body| send(&server, user, Method::POST, &path, Some(body));
    let response = attempt(&bob, json!({"identity": identity()})).await;
    assert_eq!(refusal(response).await, ProblemCode::WrongPassword);
    let response = attempt(&bob, json!({"password": "nope", "identity": identity()})).await;
    assert_eq!(refusal(response).await, ProblemCode::WrongPassword);
    let response = attempt(&bob, json!({"password": "secret", "identity": {"build": "other", "data": "d4t4"}})).await;
    assert_eq!(refusal(response).await, ProblemCode::IdentityMismatch);
    let response = attempt(&bob, json!({"password": "secret", "identity": identity()})).await;
    assert_eq!(response.status(), 200);
    let staging: Staging = response.json().await.unwrap();
    assert_eq!(staging.slots[1].user.as_ref().unwrap().id, bob.id);
    assert_eq!((staging.game.players, staging.game.status), (2, GameStatus::Full));
    // Joining again changes nothing.
    let again: Staging =
        attempt(&bob, json!({"password": "secret", "identity": identity()})).await.json().await.unwrap();
    assert_eq!(again.revision, staging.revision);

    let response = attempt(&carol, json!({"password": "secret", "identity": identity()})).await;
    assert_eq!(refusal(response).await, ProblemCode::GameFull);
    let response = attempt(&carol, json!({"password": "secret", "identity": identity(), "observer": true})).await;
    let staging: Staging = response.json().await.unwrap();
    let observer = staging.slots.iter().find(|slot| slot.kind == SlotKind::Observer).unwrap();
    assert_eq!((observer.index, &observer.user.as_ref().unwrap().id), (2, &carol.id));

    let response =
        send(&server, &bob, Method::POST, "/v1/games/game_unknown/players", Some(json!({"identity": identity()})))
            .await;
    assert_eq!(refusal(response).await, ProblemCode::NotFound);
}

#[tokio::test]
async fn leaving_and_the_host_leaving() {
    let Some(server) = TestServer::start().await else { return };
    let alice = server.user("alice").await;
    let bob = server.user("bob").await;
    let carol = server.user("carol").await;
    let mut alice_inbox = Inbox::new(&server, &alice);
    let mut bob_inbox = Inbox::new(&server, &bob);
    let mut carol_inbox = Inbox::new(&server, &carol);
    let created = host(&server, &alice, create("Game", 4)).await;
    let game = created.game.id.clone();
    let joined = join(&server, &bob, &game).await;
    assert!(joined.revision > created.revision);
    let stagings = alice_inbox.stagings();
    assert_eq!(stagings.last().unwrap(), &joined, "the host sees the join");
    assert_eq!(bob_inbox.stagings().last().unwrap(), &joined);
    assert!(carol_inbox.stagings().is_empty(), "staging goes to the members only");

    let response = send(&server, &bob, Method::DELETE, &format!("/v1/games/{game}/players/me"), None).await;
    assert_eq!(response.status(), 204);
    let left = alice_inbox.stagings().pop().unwrap();
    assert_eq!(left.slots[1].kind, SlotKind::Open);
    assert!(bob_inbox.stagings().is_empty());
    // Valid leave requests are idempotent, including after a game disappears.
    let response = send(&server, &bob, Method::DELETE, &format!("/v1/games/{game}/players/me"), None).await;
    assert_eq!(response.status(), 204);
    let response = send(&server, &bob, Method::DELETE, "/v1/games/game_unknown/players/me", None).await;
    assert_eq!(response.status(), 204);
    let response = send(&server, &bob, Method::DELETE, "/v1/games/bad/players/me", None).await;
    assert_eq!(refusal(response).await, ProblemCode::NotFound);

    join(&server, &bob, &game).await;
    bob_inbox.drain();
    let response = send(&server, &alice, Method::DELETE, &format!("/v1/games/{game}/players/me"), None).await;
    assert_eq!(response.status(), 204);
    let events = bob_inbox.drain();
    assert!(events.contains(&Event::RemovedFromGame(ee_lobby_api::event::RemovedFromGameEvent {
        game_id: game.clone(),
        reason: RemovalReason::HostLeft,
    })));
    assert!(carol_inbox.drain().iter().any(|event| matches!(event, Event::GameUnlisted(e) if e.game_id == game)));
    assert!(list(&server, &carol, "").await.is_empty());
    assert_eq!(server.state.games.game_of(&bob.id), None);

    // A delayed leave for Alice's game must preserve Bob's new game.
    let next = host(&server, &bob, create("Next", 2)).await.game.id;
    let response = send(&server, &bob, Method::DELETE, &format!("/v1/games/{game}/players/me"), None).await;
    assert_eq!(response.status(), 204);
    assert_eq!(server.state.games.game_of(&bob.id), Some(next));
}

#[tokio::test]
async fn one_game_per_account() {
    let Some(server) = TestServer::start().await else { return };
    let alice = server.user("alice").await;
    let bob = server.user("bob").await;
    let mut bob_inbox = Inbox::new(&server, &bob);
    let first = host(&server, &alice, create("First", 2)).await.game.id;
    join(&server, &bob, &first).await;
    let second = host(&server, &alice, create("Second", 2)).await.game.id;
    let events = bob_inbox.drain();
    assert!(events.iter().any(|e| matches!(e, Event::RemovedFromGame(r) if r.reason == RemovalReason::HostLeft)));
    let listed: Vec<Id> = list(&server, &bob, "").await.into_iter().map(|game| game.id).collect();
    assert_eq!(listed, std::slice::from_ref(&second));

    // Bob hosts, then joins Alice's game: his own game is dissolved.
    let third = host(&server, &bob, create("Third", 2)).await.game.id;
    assert_eq!(server.state.games.game_of(&bob.id), Some(third));
    join(&server, &bob, &second).await;
    assert_eq!(server.state.games.game_of(&bob.id), Some(second));
    assert_eq!(list(&server, &bob, "").await.len(), 1);
}

#[tokio::test]
async fn kicking_bans_from_the_game() {
    let Some(server) = TestServer::start().await else { return };
    let alice = server.user("alice").await;
    let bob = server.user("bob").await;
    let carol = server.user("carol").await;
    let mut bob_inbox = Inbox::new(&server, &bob);
    let game = host(&server, &alice, create("Game", 4)).await.game.id;
    join(&server, &bob, &game).await;
    join(&server, &carol, &game).await;

    let kick = |user, target: &TestUser, query: &str| {
        let path = format!("/v1/games/{game}/players/{}{query}", target.id);
        let server = &server;
        async move { send(server, user, Method::DELETE, &path, None).await }
    };
    assert_eq!(refusal(kick(&carol, &bob, "").await).await, ProblemCode::Forbidden);
    assert_eq!(refusal(kick(&alice, &alice, "").await).await, ProblemCode::Invalid);
    let stranger = server.user("dave").await;
    assert_eq!(refusal(kick(&alice, &stranger, "").await).await, ProblemCode::NotFound);

    bob_inbox.drain();
    assert_eq!(kick(&alice, &bob, "?ban=true").await.status(), 204);
    assert_eq!(
        bob_inbox.drain()[..1],
        [Event::RemovedFromGame(ee_lobby_api::event::RemovedFromGameEvent {
            game_id: game.clone(),
            reason: RemovalReason::Banned
        })]
    );
    assert_eq!(kick(&alice, &carol, "").await.status(), 204);
    for user in [&bob, &carol] {
        let response = send(
            &server,
            user,
            Method::POST,
            &format!("/v1/games/{game}/players"),
            Some(json!({"identity": identity()})),
        )
        .await;
        assert_eq!(refusal(response).await, ProblemCode::Banned);
    }
    let staging: Staging =
        send(&server, &alice, Method::GET, &format!("/v1/games/{game}"), None).await.json().await.unwrap();
    assert_eq!(staging.game.players, 1);
}

#[tokio::test]
async fn settings_are_the_hosts_and_clear_ready() {
    let Some(server) = TestServer::start().await else { return };
    let alice = server.user("alice").await;
    let bob = server.user("bob").await;
    let mut bob_inbox = Inbox::new(&server, &bob);
    let game = host(&server, &alice, create("Game", 4)).await.game.id;
    join(&server, &bob, &game).await;
    let ready =
        send(&server, &bob, Method::PUT, &format!("/v1/games/{game}/ready"), Some(json!({"ready": true}))).await;
    assert_eq!(ready.status(), 204);
    assert!(bob_inbox.stagings().pop().unwrap().slots[1].ready);

    let path = format!("/v1/games/{game}/settings");
    let patch = |user, body: Value| merge_patch(&server, user, path.clone(), body);
    assert_eq!(refusal(patch(&bob, json!({"mapType": 3})).await).await, ProblemCode::Forbidden);
    assert_eq!(refusal(patch(&alice, json!({"mode": "nonsense"})).await).await, ProblemCode::Invalid);
    assert_eq!(refusal(patch(&alice, json!([1])).await).await, ProblemCode::Invalid);

    let response = patch(&alice, json!({"mapType": 3, "flags": {"revealMap": true}})).await;
    assert_eq!(response.status(), 200);
    let staging: Staging = response.json().await.unwrap();
    assert_eq!(staging.settings.map_type, Some(3));
    assert_eq!(staging.settings.mode, Some(ee_lobby_api::GameMode::RandomMap), "unpatched fields stay");
    assert!(!staging.slots[1].ready, "a settings change clears ready");
    assert_eq!(bob_inbox.stagings().pop().unwrap(), staging);
    let staging: Staging = patch(&alice, json!({"mapType": null})).await.json().await.unwrap();
    assert_eq!((staging.settings.map_type, staging.settings.flags.len()), (None, 1));
    let response = send(&server, &alice, Method::PATCH, "/v1/games/game_unknown/settings", Some(json!({}))).await;
    assert_eq!(refusal(response).await, ProblemCode::NotFound);
}

#[tokio::test]
async fn slots_follow_the_rules() {
    let Some(server) = TestServer::start().await else { return };
    let alice = server.user("alice").await;
    let bob = server.user("bob").await;
    let carol = server.user("carol").await;
    let game = host(&server, &alice, create("Game", 3)).await.game.id;
    join(&server, &bob, &game).await;
    let patch =
        |user, slot: u8, body: Value| merge_patch(&server, user, format!("/v1/games/{game}/slots/{slot}"), body);

    // A player: their own team and colour only.
    let staging: Staging = patch(&bob, 1, json!({"team": 2, "color": 5})).await.json().await.unwrap();
    assert_eq!((staging.slots[1].team, staging.slots[1].color), (2, Some(5)));
    assert_eq!(refusal(patch(&bob, 1, json!({"civilization": "Rome"})).await).await, ProblemCode::Forbidden);
    assert_eq!(refusal(patch(&bob, 0, json!({"team": 1})).await).await, ProblemCode::Forbidden);
    assert_eq!(refusal(patch(&bob, 2, json!({"kind": "closed"})).await).await, ProblemCode::Forbidden);
    assert_eq!(refusal(patch(&carol, 2, json!({"kind": "closed"})).await).await, ProblemCode::Forbidden);

    // The host: any slot, but people come and go by joining and kicking.
    let staging: Staging = patch(&alice, 1, json!({"civilization": "Rome"})).await.json().await.unwrap();
    assert_eq!(staging.slots[1].civilization.as_deref(), Some("Rome"));
    assert_eq!(refusal(patch(&alice, 1, json!({"kind": "open"})).await).await, ProblemCode::Invalid);
    assert_eq!(refusal(patch(&alice, 2, json!({"kind": "human"})).await).await, ProblemCode::Invalid);
    assert_eq!(refusal(patch(&alice, 2, json!({"team": 1})).await).await, ProblemCode::Invalid);
    assert_eq!(refusal(patch(&alice, 2, json!({"computerDifficulty": 1})).await).await, ProblemCode::Invalid);
    assert_eq!(refusal(patch(&alice, 3, json!({"kind": "closed"})).await).await, ProblemCode::Invalid);
    assert_eq!(refusal(patch(&alice, 16, json!({"kind": "closed"})).await).await, ProblemCode::Invalid);

    let staging: Staging =
        patch(&alice, 2, json!({"kind": "computer", "computerDifficulty": 3, "team": 1})).await.json().await.unwrap();
    let computer = &staging.slots[2];
    assert_eq!((computer.kind, computer.computer_difficulty, computer.team), (SlotKind::Computer, Some(3), 1));
    assert!(computer.ready && computer.has_files);
    assert_eq!(staging.game.status, GameStatus::Full);
    let staging: Staging = patch(&alice, 2, json!({"kind": "closed"})).await.json().await.unwrap();
    assert_eq!((staging.slots[2].kind, staging.slots[2].team), (SlotKind::Closed, 0));
    assert_eq!(staging.game.status, GameStatus::Full);
    let response = send(
        &server,
        &carol,
        Method::POST,
        &format!("/v1/games/{game}/players"),
        Some(json!({"identity": identity()})),
    )
    .await;
    assert_eq!(refusal(response).await, ProblemCode::GameFull);
    let staging: Staging = patch(&alice, 2, json!({"kind": "open"})).await.json().await.unwrap();
    assert_eq!(staging.game.status, GameStatus::Open);
}

#[tokio::test]
async fn game_chat_reaches_the_members_or_the_team() {
    let Some(server) = TestServer::start().await else { return };
    let alice = server.user("alice").await;
    let bob = server.user("bob").await;
    let carol = server.user("carol").await;
    let dave = server.user("dave").await;
    let game = host(&server, &alice, create("Game", 4)).await.game.id;
    join(&server, &bob, &game).await;
    join(&server, &carol, &game).await;
    for (user, slot) in [(&alice, 0), (&bob, 1)] {
        let response = server
            .as_user(user, Method::PATCH, &format!("/v1/games/{game}/slots/{slot}"))
            .json(&json!({"team": 1}))
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), 200);
    }
    let mut inboxes: Vec<Inbox> = [&alice, &bob, &carol, &dave].map(|user| Inbox::new(&server, user)).into();
    let path = format!("/v1/games/{game}/messages");
    let chats = |inbox: &mut Inbox| {
        inbox
            .drain()
            .into_iter()
            .filter_map(|event| match event {
                Event::Chat(chat) => Some((chat.game_id, chat.line.text, chat.line.scope, chat.line.from.id)),
                _ => None,
            })
            .collect::<Vec<_>>()
    };

    let response = send(&server, &carol, Method::POST, &path, Some(json!({"text": "hello all"}))).await;
    assert_eq!(response.status(), 202);
    for (index, inbox) in inboxes.iter_mut().enumerate() {
        let expected = if index < 3 {
            vec![(Some(game.clone()), "hello all".to_owned(), ee_lobby_api::ChatScope::Game, carol.id.clone())]
        } else {
            vec![]
        };
        assert_eq!(chats(inbox), expected, "inbox {index}");
    }
    send(&server, &alice, Method::POST, &path, Some(json!({"text": "team plan", "teamOnly": true}))).await;
    let received: Vec<usize> = inboxes.iter_mut().map(|inbox| chats(inbox).len()).collect();
    assert_eq!(received, [1, 1, 0, 0]);

    let response = send(&server, &dave, Method::POST, &path, Some(json!({"text": "let me in"}))).await;
    assert_eq!(refusal(response).await, ProblemCode::Forbidden);
    let response = send(&server, &alice, Method::POST, &path, Some(json!({"text": ""}))).await;
    assert_eq!(refusal(response).await, ProblemCode::Invalid);
}

#[tokio::test]
async fn launching_hands_out_relay_tickets() {
    let Some(server) = TestServer::start().await else { return };
    let alice = server.user("alice").await;
    let bob = server.user("bob").await;
    let carol = server.user("carol").await;
    let game = host(&server, &alice, create("Game", 2)).await.game.id;
    join(&server, &bob, &game).await;
    let response = send(
        &server,
        &carol,
        Method::POST,
        &format!("/v1/games/{game}/players"),
        Some(json!({"identity": identity(), "observer": true})),
    )
    .await;
    assert_eq!(response.status(), 200);
    let mut inboxes: Vec<Inbox> = [&alice, &bob, &carol].map(|user| Inbox::new(&server, user)).into();
    let launch_path = format!("/v1/games/{game}/launch");

    let response = send(&server, &bob, Method::POST, &launch_path, None).await;
    assert_eq!(refusal(response).await, ProblemCode::Forbidden);
    let response = send(&server, &alice, Method::POST, &launch_path, None).await;
    assert_eq!(refusal(response).await, ProblemCode::NotReady);
    let response =
        send(&server, &carol, Method::PUT, &format!("/v1/games/{game}/ready"), Some(json!({"ready": true}))).await;
    assert_eq!(response.status(), 204);
    let response = send(&server, &alice, Method::POST, &launch_path, None).await;
    assert_eq!(refusal(response).await, ProblemCode::NotReady, "an observer's ready is not the players'");
    send(&server, &bob, Method::PUT, &format!("/v1/games/{game}/ready"), Some(json!({"ready": true}))).await;
    let response = send(&server, &alice, Method::POST, &launch_path, None).await;
    assert_eq!(response.status(), 202);

    for (peer, inbox) in inboxes.iter_mut().enumerate() {
        let events = inbox.drain();
        let launch = events
            .iter()
            .find_map(|event| match event {
                Event::Launch(launch) => Some(launch.launch.clone()),
                _ => None,
            })
            .unwrap_or_else(|| panic!("no launch for peer {peer}: {events:?}"));
        assert_eq!((launch.game_id.clone(), usize::from(launch.peer)), (game.clone(), peer));
        let (relay, ticket) = launch.relay().expect("the server launches through its relay");
        assert_eq!(relay.as_str(), format!("ws://127.0.0.1:8080/v1/games/{game}/relay"));
        assert!(!ticket.is_empty());
        let staging = events.iter().rev().find_map(|event| match event {
            Event::Staging(staging) => Some(staging.staging.clone()),
            _ => None,
        });
        assert_eq!(staging.unwrap().game.status, GameStatus::InProgress);
    }
    assert_eq!(list(&server, &carol, "?status=in_progress").await.len(), 1);

    let dave = server.user("dave").await;
    let response =
        send(&server, &dave, Method::POST, &format!("/v1/games/{game}/players"), Some(json!({"identity": identity()})))
            .await;
    assert_eq!(refusal(response).await, ProblemCode::GameStarted);
    let response =
        send(&server, &bob, Method::PUT, &format!("/v1/games/{game}/ready"), Some(json!({"ready": false}))).await;
    assert_eq!(refusal(response).await, ProblemCode::GameStarted);
    let response = send(&server, &alice, Method::POST, &launch_path, None).await;
    assert_eq!(refusal(response).await, ProblemCode::GameStarted);
    let response =
        send(&server, &dave, Method::PUT, &format!("/v1/games/{game}/ready"), Some(json!({"ready": true}))).await;
    assert_eq!(refusal(response).await, ProblemCode::Forbidden);
}

#[tokio::test]
async fn the_host_dissolves() {
    let Some(server) = TestServer::start().await else { return };
    let alice = server.user("alice").await;
    let bob = server.user("bob").await;
    let carol = server.user("carol").await;
    let game = host(&server, &alice, create("Game", 4)).await.game.id;
    join(&server, &bob, &game).await;
    let mut bob_inbox = Inbox::new(&server, &bob);
    let mut carol_inbox = Inbox::new(&server, &carol);

    let path = format!("/v1/games/{game}");
    assert_eq!(refusal(send(&server, &bob, Method::DELETE, &path, None).await).await, ProblemCode::Forbidden);
    assert_eq!(send(&server, &alice, Method::DELETE, &path, None).await.status(), 204);
    let events = bob_inbox.drain();
    assert!(events.iter().any(|e| matches!(e, Event::RemovedFromGame(r) if r.reason == RemovalReason::Dissolved)));
    assert!(events.iter().any(|e| matches!(e, Event::GameUnlisted(u) if u.game_id == game)));
    // Presence changes (the members leaving the game) go to everyone too; count the rest.
    let carol_saw = carol_inbox.drain().into_iter().filter(|e| !matches!(e, Event::Presence(_))).count();
    assert_eq!(carol_saw, 1, "everyone sees the game go, only members the removal");
    assert_eq!(refusal(send(&server, &alice, Method::GET, &path, None).await).await, ProblemCode::NotFound);
    assert_eq!(refusal(send(&server, &alice, Method::DELETE, &path, None).await).await, ProblemCode::NotFound);
    assert_eq!(server.state.games.game_of(&alice.id), None);
}

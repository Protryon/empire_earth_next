//! Rooms, chat, whispers, presence, friends, ignore, reports and the event stream, over HTTP, with the events
//! read from real SSE streams.

mod common;

use std::pin::Pin;
use std::time::Duration;

use common::{TestServer, TestUser};
use ee_lobby_api::event::{AnnouncementEvent, SessionEndedEvent};
use ee_lobby_api::lobby::{ChatScope, Presence};
use ee_lobby_api::{Event, Problem, ProblemCode, Room, UserSummary};
use ee_lobby_server::events::Audience;
use ee_lobby_server::ServerConfig;
use futures_util::{Stream, StreamExt};
use reqwest::Method;
use serde_json::json;

/// One SSE message.
#[derive(Debug)]
struct Message {
    id: Option<String>,
    event: String,
    data: String,
}

/// A reader of one event stream: a tiny SSE parser over the response body.
struct Events {
    body: Pin<Box<dyn Stream<Item = reqwest::Result<axum::body::Bytes>> + Send>>,
    buffer: String,
}

impl Events {
    async fn open(server: &TestServer, user: &TestUser, last_event_id: Option<u64>) -> Self {
        let mut request = server.as_user(user, Method::GET, "/v1/events");
        if let Some(id) = last_event_id {
            request = request.header("Last-Event-ID", id.to_string());
        }
        let response = request.send().await.unwrap();
        assert_eq!(response.status(), 200);
        assert_eq!(response.headers()["content-type"], "text/event-stream");
        Self { body: Box::pin(response.bytes_stream()), buffer: String::new() }
    }

    /// The next message (comments skipped), or `None` when the stream ends; panics after 5 s.
    async fn next(&mut self) -> Option<Message> {
        tokio::time::timeout(Duration::from_secs(5), self.read()).await.expect("an event within 5 s")
    }

    async fn read(&mut self) -> Option<Message> {
        loop {
            if let Some(end) = self.buffer.find("\n\n") {
                let block: String = self.buffer.drain(..end + 2).collect();
                let mut message = Message { id: None, event: "message".to_owned(), data: String::new() };
                let mut fields = false;
                for line in block.lines() {
                    let (field, value) = line.split_once(':').unwrap_or((line, ""));
                    let value = value.strip_prefix(' ').unwrap_or(value).to_owned();
                    match field {
                        "" => continue, // a comment (keep-alive)
                        "id" => message.id = Some(value),
                        "event" => message.event = value,
                        "data" => message.data.push_str(&value),
                        _ => {}
                    }
                    fields = true;
                }
                if fields {
                    return Some(message);
                }
                continue;
            }
            let chunk = self.body.next().await?.ok()?;
            self.buffer.push_str(std::str::from_utf8(&chunk).unwrap());
        }
    }

    /// The next event, parsed, with its sequence number.
    async fn event(&mut self) -> (u64, Event) {
        let message = self.next().await.expect("the stream is open");
        let event: Event = serde_json::from_str(&message.data).unwrap();
        assert_eq!(event.name(), message.event);
        (message.id.expect("an id").parse().unwrap(), event)
    }

    /// The next chat line's text and event, skipping other events.
    async fn chat(&mut self) -> ee_lobby_api::event::ChatEvent {
        loop {
            if let (_, Event::Chat(chat)) = self.event().await {
                return chat;
            }
        }
    }

    /// The next presence change of `user`, skipping other events.
    async fn presence_of(&mut self, user: &TestUser) -> UserSummary {
        loop {
            if let (_, Event::Presence(presence)) = self.event().await {
                if presence.user.id == user.id {
                    return presence.user;
                }
            }
        }
    }
}

async fn problem(response: reqwest::Response, status: u16, code: ProblemCode) {
    assert_eq!(response.status(), status);
    let problem: Problem = response.json().await.unwrap();
    assert_eq!(problem.code, code);
}

async fn rooms(server: &TestServer, user: &TestUser) -> Vec<Room> {
    server.as_user(user, Method::GET, "/v1/rooms").send().await.unwrap().json().await.unwrap()
}

async fn general(server: &TestServer, user: &TestUser) -> Room {
    rooms(server, user).await.into_iter().find(|room| room.name == "General").unwrap()
}

async fn join(server: &TestServer, user: &TestUser, room: &Room) -> reqwest::Response {
    server.as_user(user, Method::POST, &format!("/v1/rooms/{}/members", room.id)).send().await.unwrap()
}

async fn say(server: &TestServer, user: &TestUser, room: &Room, text: &str) -> reqwest::Response {
    let path = format!("/v1/rooms/{}/messages", room.id);
    server.as_user(user, Method::POST, &path).json(&json!({"text": text})).send().await.unwrap()
}

async fn whisper(server: &TestServer, user: &TestUser, to: &str, text: &str) -> reqwest::Response {
    let path = format!("/v1/users/{to}/messages");
    server.as_user(user, Method::POST, &path).json(&json!({"text": text})).send().await.unwrap()
}

async fn put(server: &TestServer, user: &TestUser, path: &str) -> u16 {
    server.as_user(user, Method::PUT, path).send().await.unwrap().status().as_u16()
}

#[tokio::test]
async fn every_operation_needs_a_session() {
    let Some(server) = TestServer::start().await else { return };
    for (method, path) in [
        (Method::GET, "/v1/rooms"),
        (Method::GET, "/v1/events"),
        (Method::GET, "/v1/friends"),
        (Method::GET, "/v1/users?name=a"),
        (Method::PUT, "/v1/ignored/someone1"),
    ] {
        let response = server.http.request(method, server.url(path)).send().await.unwrap();
        problem(response, 401, ProblemCode::Unauthorized).await;
    }
}

#[tokio::test]
async fn rooms_are_created_joined_and_removed_when_empty() {
    let Some(server) = TestServer::start().await else { return };
    let alice = server.user("alice").await;
    let bob = server.user("bob").await;
    let mut events = Events::open(&server, &alice, None).await;
    assert_eq!(events.presence_of(&alice).await.presence, Presence::Online);

    let listed = rooms(&server, &alice).await;
    assert_eq!(listed.len(), 1);
    assert!(listed[0].official && !listed[0].password_protected && listed[0].name == "General");

    let created = server
        .as_user(&alice, Method::POST, "/v1/rooms")
        .json(&json!({"name": "Den", "password": "secret"}))
        .send()
        .await
        .unwrap();
    assert_eq!(created.status(), 201);
    let den: Room = created.json().await.unwrap();
    assert_eq!((den.members, den.password_protected, den.official), (1, true, false));
    let (_, Event::RoomUpdated(updated)) = events.event().await else { panic!("room_updated") };
    assert_eq!(updated.room, den);
    assert_eq!(events.presence_of(&alice).await.room_id.as_ref(), Some(&den.id));

    let taken = server.as_user(&bob, Method::POST, "/v1/rooms").json(&json!({"name": "DEN"})).send().await.unwrap();
    problem(taken, 409, ProblemCode::NameTaken).await;
    let empty = server.as_user(&bob, Method::POST, "/v1/rooms").json(&json!({"name": ""})).send().await.unwrap();
    problem(empty, 422, ProblemCode::Invalid).await;

    problem(join(&server, &bob, &den).await, 403, ProblemCode::WrongPassword).await;
    let path = format!("/v1/rooms/{}/members", den.id);
    let wrong = server.as_user(&bob, Method::POST, &path).json(&json!({"password": "guess"})).send().await.unwrap();
    problem(wrong, 403, ProblemCode::WrongPassword).await;
    let bad = server.as_user(&bob, Method::POST, &path).body("{").send().await.unwrap();
    problem(bad, 422, ProblemCode::Invalid).await;
    let right = server.as_user(&bob, Method::POST, &path).json(&json!({"password": "secret"})).send().await.unwrap();
    assert_eq!(right.status(), 204);

    let members: Vec<UserSummary> =
        server.as_user(&alice, Method::GET, &path).send().await.unwrap().json().await.unwrap();
    assert_eq!(members.iter().map(|user| user.name.as_str()).collect::<Vec<_>>(), ["alice", "bob"]);
    assert!(members.iter().all(|user| user.presence == Presence::InRoom && user.room_id.as_ref() == Some(&den.id)));

    let missing = server.as_user(&bob, Method::POST, "/v1/rooms/nosuchroom/members").send().await.unwrap();
    problem(missing, 404, ProblemCode::NotFound).await;
    let bad_id = server.as_user(&bob, Method::GET, "/v1/rooms/x/members").send().await.unwrap();
    problem(bad_id, 404, ProblemCode::NotFound).await;

    // Joining another room leaves this one; the last one out removes it.
    assert_eq!(join(&server, &bob, &general(&server, &bob).await).await.status(), 204);
    let leave = server.as_user(&alice, Method::DELETE, &format!("{path}/me")).send().await.unwrap();
    assert_eq!(leave.status(), 204);
    let removed = loop {
        if let (_, Event::RoomRemoved(removed)) = events.event().await {
            break removed;
        }
    };
    assert_eq!(removed.room_id, den.id);
    assert_eq!(rooms(&server, &alice).await.len(), 1);
    // Leaving again (or a room that is gone) is fine.
    let again = server.as_user(&alice, Method::DELETE, &format!("{path}/me")).send().await.unwrap();
    assert_eq!(again.status(), 204);
}

#[tokio::test]
async fn room_chat_reaches_members_but_not_those_who_ignore_the_sender() {
    let mut config = ServerConfig::default();
    config.social.chat_burst = 3;
    config.social.chat_interval = Duration::from_secs(60);
    let Some(server) = TestServer::start_with(config).await else { return };
    let alice = server.user("alice").await;
    let bob = server.user("bob").await;
    let carol = server.user("carol").await;
    let dave = server.user("dave").await;
    let mut alice_events = Events::open(&server, &alice, None).await;
    let mut bob_events = Events::open(&server, &bob, None).await;
    let mut carol_events = Events::open(&server, &carol, None).await;
    let room = general(&server, &alice).await;
    for user in [&alice, &bob, &carol] {
        assert_eq!(join(&server, user, &room).await.status(), 204);
    }
    assert_eq!(put(&server, &carol, &format!("/v1/ignored/{}", alice.id)).await, 204);

    assert_eq!(say(&server, &alice, &room, "hello").await.status(), 202);
    for events in [&mut alice_events, &mut bob_events] {
        let chat = events.chat().await;
        assert_eq!((chat.room_id.as_ref(), chat.line.text.as_str()), (Some(&room.id), "hello"));
        assert_eq!((chat.line.scope, chat.line.from.id.clone()), (ChatScope::Room, alice.id.clone()));
        assert_eq!(chat.line.from.presence, Presence::InRoom);
    }
    assert_eq!(say(&server, &bob, &room, "hi").await.status(), 202);
    assert_eq!(carol_events.chat().await.line.text, "hi", "carol ignores alice: her first line is bob's");

    problem(say(&server, &dave, &room, "let me in").await, 403, ProblemCode::Forbidden).await;
    problem(say(&server, &alice, &room, "").await, 422, ProblemCode::Invalid).await;
    problem(say(&server, &alice, &room, &"x".repeat(257)).await, 422, ProblemCode::Invalid).await;
    let unknown = ee_lobby_api::Room { id: "nosuchroom".parse().unwrap(), ..room.clone() };
    problem(say(&server, &alice, &unknown, "?").await, 404, ProblemCode::NotFound).await;

    // Alice's burst is 3: two lines more, then refused.
    assert_eq!(say(&server, &alice, &room, "2").await.status(), 202);
    assert_eq!(say(&server, &alice, &room, "3").await.status(), 202);
    problem(say(&server, &alice, &room, "4").await, 429, ProblemCode::RateLimited).await;
    // Another account's bucket is its own.
    assert_eq!(say(&server, &bob, &room, "still here").await.status(), 202);
}

#[tokio::test]
async fn whispers_go_to_their_target_unless_ignored() {
    let Some(server) = TestServer::start().await else { return };
    let alice = server.user("alice").await;
    let bob = server.user("bob").await;
    let carol = server.user("carol").await;
    let offline = server.user("dora").await;
    let mut bob_events = Events::open(&server, &bob, None).await;

    assert_eq!(whisper(&server, &alice, bob.id.as_str(), "psst").await.status(), 202);
    let chat = bob_events.chat().await;
    assert_eq!((chat.room_id, chat.game_id), (None, None));
    assert_eq!(
        (chat.line.scope, chat.line.text.as_str(), chat.line.from.name.as_str()),
        (ChatScope::Whisper, "psst", "alice")
    );

    problem(whisper(&server, &alice, alice.id.as_str(), "me").await, 403, ProblemCode::Forbidden).await;
    problem(whisper(&server, &alice, "nosuchuser", "?").await, 404, ProblemCode::NotFound).await;
    problem(whisper(&server, &alice, offline.id.as_str(), "?").await, 404, ProblemCode::NotFound).await;
    problem(whisper(&server, &alice, bob.id.as_str(), "").await, 422, ProblemCode::Invalid).await;

    // Ignored: accepted, never delivered.
    assert_eq!(put(&server, &bob, &format!("/v1/ignored/{}", alice.id)).await, 204);
    assert_eq!(put(&server, &bob, &format!("/v1/ignored/{}", alice.id)).await, 204);
    assert_eq!(whisper(&server, &alice, bob.id.as_str(), "hidden").await.status(), 202);
    assert_eq!(whisper(&server, &carol, bob.id.as_str(), "from carol").await.status(), 202);
    assert_eq!(bob_events.chat().await.line.text, "from carol");

    let unignore = server.as_user(&bob, Method::DELETE, &format!("/v1/ignored/{}", alice.id)).send().await.unwrap();
    assert_eq!(unignore.status(), 204);
    assert_eq!(whisper(&server, &alice, bob.id.as_str(), "back").await.status(), 202);
    assert_eq!(bob_events.chat().await.line.text, "back");

    // Ignoring oneself or nobody.
    problem(
        server.as_user(&bob, Method::PUT, &format!("/v1/ignored/{}", bob.id)).send().await.unwrap(),
        422,
        ProblemCode::Invalid,
    )
    .await;
    problem(
        server.as_user(&bob, Method::PUT, "/v1/ignored/nosuchuser").send().await.unwrap(),
        404,
        ProblemCode::NotFound,
    )
    .await;
}

#[tokio::test]
async fn friends_are_listed_with_their_presence() {
    let Some(server) = TestServer::start().await else { return };
    let alice = server.user("alice").await;
    let bob = server.user("bob").await;
    let zed = server.user("Zed").await;
    let friends = |user: &TestUser| {
        let request = server.as_user(user, Method::GET, "/v1/friends");
        async move { request.send().await.unwrap().json::<Vec<UserSummary>>().await.unwrap() }
    };
    assert!(friends(&alice).await.is_empty());

    assert_eq!(put(&server, &alice, &format!("/v1/friends/{}", zed.id)).await, 204);
    assert_eq!(put(&server, &alice, &format!("/v1/friends/{}", bob.id)).await, 204);
    assert_eq!(put(&server, &alice, &format!("/v1/friends/{}", bob.id)).await, 204);
    assert_eq!(put(&server, &alice, "/v1/friends/nosuchuser").await, 404);
    assert_eq!(put(&server, &alice, &format!("/v1/friends/{}", alice.id)).await, 422);

    let listed = friends(&alice).await;
    assert_eq!(listed.iter().map(|user| user.name.as_str()).collect::<Vec<_>>(), ["bob", "Zed"]);
    assert!(listed.iter().all(|user| user.presence == Presence::Away), "absent users are away");
    assert!(friends(&bob).await.is_empty(), "friendship is one-way");

    let _bob_events = Events::open(&server, &bob, None).await;
    assert_eq!(friends(&alice).await[0].presence, Presence::Online);

    let removed = server.as_user(&alice, Method::DELETE, &format!("/v1/friends/{}", bob.id)).send().await.unwrap();
    assert_eq!(removed.status(), 204);
    let again = server.as_user(&alice, Method::DELETE, &format!("/v1/friends/{}", bob.id)).send().await.unwrap();
    assert_eq!(again.status(), 204);
    assert_eq!(friends(&alice).await.iter().map(|user| user.name.as_str()).collect::<Vec<_>>(), ["Zed"]);
}

#[tokio::test]
async fn users_are_found_by_any_part_of_their_name() {
    let Some(server) = TestServer::start().await else { return };
    let me = server.user("searcher").await;
    for name in ["Malice", "alicia", "Alice", "bob"] {
        server.user(name).await;
    }
    let find = |query: &str| server.as_user(&me, Method::GET, &format!("/v1/users?name={query}")).send();
    let found: Vec<UserSummary> = find("ALI").await.unwrap().json().await.unwrap();
    assert_eq!(found.iter().map(|user| user.name.as_str()).collect::<Vec<_>>(), ["Alice", "alicia", "Malice"]);
    let none: Vec<UserSummary> = find("zzz").await.unwrap().json().await.unwrap();
    assert!(none.is_empty());
    let percent: Vec<UserSummary> = find("%25").await.unwrap().json().await.unwrap();
    assert!(percent.is_empty(), "the text is literal, not a pattern");
    problem(find("").await.unwrap(), 422, ProblemCode::Invalid).await;
    problem(find(&"x".repeat(33)).await.unwrap(), 422, ProblemCode::Invalid).await;
    let missing = server.as_user(&me, Method::GET, "/v1/users").send().await.unwrap();
    problem(missing, 422, ProblemCode::Invalid).await;
}

#[tokio::test]
async fn reports_are_recorded() {
    let Some(server) = TestServer::start().await else { return };
    let alice = server.user("alice").await;
    let bob = server.user("bob").await;
    let report = |body: serde_json::Value| server.as_user(&alice, Method::POST, "/v1/reports").json(&body).send();

    let accepted = report(json!({"userId": bob.id, "reason": "spam", "detail": "buy gold"})).await.unwrap();
    assert_eq!(accepted.status(), 202);
    assert_eq!(report(json!({"userId": bob.id, "reason": "name"})).await.unwrap().status(), 202);
    let stored: Vec<(String, String, Option<String>)> =
        sqlx::query_as("SELECT reported_id, reason, detail FROM reports WHERE reporter_id = $1 ORDER BY id")
            .bind(alice.id.as_str())
            .fetch_all(&server.state.db)
            .await
            .unwrap();
    assert_eq!(
        stored,
        [
            (bob.id.to_string(), "spam".to_owned(), Some("buy gold".to_owned())),
            (bob.id.to_string(), "name".to_owned(), None)
        ]
    );

    problem(report(json!({"userId": "nosuchuser", "reason": "spam"})).await.unwrap(), 404, ProblemCode::NotFound).await;
    problem(report(json!({"userId": alice.id, "reason": "spam"})).await.unwrap(), 422, ProblemCode::Invalid).await;
    problem(report(json!({"userId": bob.id, "reason": "rude"})).await.unwrap(), 422, ProblemCode::Invalid).await;
    let long = json!({"userId": bob.id, "reason": "other", "detail": "x".repeat(513)});
    problem(report(long).await.unwrap(), 422, ProblemCode::Invalid).await;
}

#[tokio::test]
async fn a_stream_resumes_from_last_event_id_or_resets() {
    let Some(server) = TestServer::start().await else { return };
    let alice = server.user("alice").await;
    let bob = server.user("bob").await;
    let hub = &server.state.events;
    let announce = |text: &str| Event::Announcement(AnnouncementEvent { text: text.to_owned() });

    let mut events = Events::open(&server, &alice, None).await;
    let (seen, _) = events.event().await; // alice's own presence
    drop(events);
    hub.publish(Audience::Everyone, announce("one"));
    hub.publish(Audience::account(&bob.id), announce("for bob"));
    hub.publish(Audience::account(&alice.id), announce("two"));

    let mut resumed = Events::open(&server, &alice, Some(seen)).await;
    let mut texts = Vec::new();
    while texts.len() < 2 {
        if let (_, Event::Announcement(announcement)) = resumed.event().await {
            texts.push(announcement.text);
        }
    }
    assert_eq!(texts, ["one", "two"]);
    drop(resumed);

    // A resume point older than the backlog: a reset, then the live events.
    for _ in 0..ee_lobby_server::events::BACKLOG {
        hub.publish(Audience::account(&bob.id), announce("noise"));
    }
    let mut stale = Events::open(&server, &alice, Some(seen)).await;
    let reset = stale.next().await.unwrap();
    assert_eq!((reset.event.as_str(), reset.id, reset.data.as_str()), ("reset", None, "{}"));
    hub.publish(Audience::account(&alice.id), announce("live"));
    loop {
        if let (_, Event::Announcement(announcement)) = stale.event().await {
            assert_eq!(announcement.text, "live");
            break;
        }
    }

    // A session_ended ends the stream after it.
    hub.publish(Audience::account(&alice.id), Event::SessionEnded(SessionEndedEvent { reason: None }));
    loop {
        match stale.next().await {
            Some(message) if message.event == "session_ended" => break,
            Some(_) => continue,
            None => panic!("the session_ended event"),
        }
    }
    assert!(stale.next().await.is_none(), "the stream ends after session_ended");
}

#[tokio::test]
async fn a_closed_stream_goes_offline_after_the_grace_and_leaves_its_room() {
    let mut config = ServerConfig::default();
    config.social.presence_grace = Duration::from_millis(300);
    let Some(server) = TestServer::start_with(config).await else { return };
    let alice = server.user("alice").await;
    let bob = server.user("bob").await;
    let mut watcher = Events::open(&server, &alice, None).await;
    let room = general(&server, &alice).await;

    let bob_events = Events::open(&server, &bob, None).await;
    assert_eq!(watcher.presence_of(&bob).await.presence, Presence::Online);
    assert_eq!(join(&server, &bob, &room).await.status(), 204);
    assert_eq!(watcher.presence_of(&bob).await.presence, Presence::InRoom);

    // A reconnect within the grace is seamless.
    drop(bob_events);
    let bob_events = Events::open(&server, &bob, None).await;
    tokio::time::sleep(Duration::from_millis(500)).await;
    let path = format!("/v1/rooms/{}/members", room.id);
    let members: Vec<UserSummary> =
        server.as_user(&alice, Method::GET, &path).send().await.unwrap().json().await.unwrap();
    assert_eq!(members.len(), 1);

    drop(bob_events);
    let gone = watcher.presence_of(&bob).await;
    assert_eq!((gone.presence, gone.room_id), (Presence::Away, None));
    let members: Vec<UserSummary> =
        server.as_user(&alice, Method::GET, &path).send().await.unwrap().json().await.unwrap();
    assert!(members.is_empty());
    assert_eq!(general(&server, &alice).await.members, 0);
}

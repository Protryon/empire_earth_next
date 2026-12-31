//! The pocket lobby end to end with `ee_lobby_client`, on 127.0.0.1 and a free port: joining by name, the refusals
//! (a taken name, a wrong password, a kicked name), staging changes on both event streams, a direct launch, the saved
//! game's file, the host's shutdown, liveness, and the event stream's resume.

use std::time::Duration;

use ee_lobby_api::event::{RemovalReason, SessionEndReason};
use ee_lobby_api::{Event, GameChatText, GameSettings, Identity, JoinGame, ProblemCode, SlotPatch};
use ee_lobby_client::client::{ClientError, EventItem, EventStream, LobbyClient};
use ee_net::lobby::pocket::{PocketConfig, PocketLimits, PocketLobby};
use tokio::runtime::Handle;

const VERSION: &str = "0.1.0-test";

fn identity() -> Identity {
    Identity { build: "test-build".into(), data: "test-data".into(), mods: None }
}

fn config() -> PocketConfig {
    PocketConfig {
        bind: "127.0.0.1:0".parse().unwrap(),
        game_name: "Max's LAN game".into(),
        host_name: "Max".into(),
        max_players: 4,
        identity: identity(),
        game_ports: (40334, 40335),
        ..PocketConfig::default()
    }
}

/// A pocket lobby, and the host's client on its session.
fn start(config: PocketConfig) -> (PocketLobby, LobbyClient) {
    let lobby = PocketLobby::start(config, &Handle::current()).expect("the pocket lobby starts");
    let host = LobbyClient::for_lan(lobby.url(), VERSION).unwrap();
    host.use_lan_session(&lobby.host_session());
    (lobby, host)
}

fn client(lobby: &PocketLobby) -> LobbyClient {
    LobbyClient::for_lan(lobby.url(), VERSION).unwrap()
}

fn join(password: Option<&str>) -> JoinGame {
    JoinGame { password: password.map(str::to_owned), identity: identity(), observer: false }
}

/// A joiner by `name`, in the game.
async fn joined(lobby: &PocketLobby, name: &str) -> LobbyClient {
    let joiner = client(lobby);
    let session = joiner.lan_join(name, None).await.unwrap();
    joiner.join_game(&session.game_id, &join(None)).await.unwrap();
    joiner
}

/// The next event matching `wanted` (other items skipped), within 10 s.
async fn next_event<T>(events: &mut EventStream, mut wanted: impl FnMut(&Event) -> Option<T>) -> T {
    tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            match events.next().await.expect("the stream ended") {
                EventItem::Event { event, .. } => {
                    if let Some(found) = wanted(&event) {
                        return found;
                    }
                }
                EventItem::Ended(error) => panic!("the stream ended: {error:?}"),
                _ => {}
            }
        }
    })
    .await
    .expect("no such event within 10 s")
}

/// `client`'s event stream once it is live (a member of `game` sees its own chat line on it).
async fn live(client: &LobbyClient, game: &ee_lobby_api::Id) -> EventStream {
    let mut events = client.events();
    for _ in 0..50 {
        client.send_game_message(game, &GameChatText { text: "ping".into(), team_only: false }).await.unwrap();
        let seen = tokio::time::timeout(Duration::from_millis(200), async {
            loop {
                match events.next().await {
                    Some(EventItem::Event { event: Event::Chat(_), .. }) => return,
                    Some(_) => {}
                    None => std::future::pending::<()>().await,
                }
            }
        })
        .await;
        if seen.is_ok() {
            return events;
        }
    }
    panic!("the event stream did not open");
}

/// The stream's end (after `session_ended`), within 10 s.
async fn stream_end(events: &mut EventStream) -> Option<ClientError> {
    tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            match events.next().await {
                Some(EventItem::Ended(error)) => return error,
                Some(_) => {}
                None => return None,
            }
        }
    })
    .await
    .expect("the stream did not end within 10 s")
}

/// Waits until `check` holds (polled), within 10 s.
async fn eventually(mut check: impl FnMut() -> bool) {
    tokio::time::timeout(Duration::from_secs(10), async {
        while !check() {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .expect("not within 10 s")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn players_join_by_name_and_staging_reaches_both() {
    let (lobby, host) = start(config());
    let game = lobby.game_id().clone();
    let mut changes = lobby.changes();
    let info = host.server_info().await.unwrap();
    let lan = info.lan.expect("a pocket lobby says it is one");
    assert_eq!((lan.game_id, lan.host.as_str(), lan.password_protected), (game.clone(), "Max", false));
    let mut host_events = live(&host, &game).await;

    let bob = client(&lobby);
    let session = bob.lan_join("Bob", None).await.unwrap();
    assert_eq!((session.name.as_str(), &session.game_id), ("Bob", &game));
    assert_eq!(bob.lan_member().unwrap().id, session.id);
    let staging = bob.join_game(&game, &join(None)).await.unwrap();
    let mut bob_events = live(&bob, &game).await;
    assert_eq!(staging.game.players, 2);
    assert_eq!(staging.slots[1].user.as_ref().map(|user| user.name.as_str()), Some("Bob"));
    next_event(&mut host_events, |event| match event {
        Event::Staging(update) if update.staging.game.players == 2 => Some(()),
        _ => None,
    })
    .await;
    assert_eq!(lobby.summary().unwrap().players, 2);
    assert!(changes.has_changed().unwrap(), "the summary changed");
    changes.mark_unchanged();

    // a player changes their own team; the host changes the settings; both see both
    bob.update_slot(&game, 1, &SlotPatch { team: Some(2), ..SlotPatch::default() }).await.unwrap();
    next_event(&mut host_events, |event| match event {
        Event::Staging(update) if update.staging.slots[1].team == 2 => Some(()),
        _ => None,
    })
    .await;
    let settings = GameSettings { map_type: Some(7), ..GameSettings::default() };
    host.update_settings(&game, &settings).await.unwrap();
    next_event(&mut bob_events, |event| match event {
        Event::Staging(update) if update.staging.settings.map_type == Some(7) => Some(()),
        _ => None,
    })
    .await;
    assert_eq!(lobby.staging().unwrap().settings.map_type, Some(7));

    // staging chat reaches both
    bob.send_game_message(&game, &GameChatText { text: "hi Max".into(), team_only: false }).await.unwrap();
    for events in [&mut host_events, &mut bob_events] {
        let line = next_event(events, |event| match event {
            Event::Chat(chat) if chat.game_id.as_ref() == Some(&game) => Some(chat.line.clone()),
            _ => None,
        })
        .await;
        assert_eq!((line.from.name.as_str(), line.text.as_str()), ("Bob", "hi Max"));
    }
    assert_eq!(host.games(&Default::default()).await.unwrap().len(), 1);

    // leaving ends the session
    bob.leave_game(&game).await.unwrap();
    assert_eq!(stream_end(&mut bob_events).await.map(|error| error.to_string()), None);
    assert_eq!(bob.staging(&game).await.unwrap_err().code(), Some(ProblemCode::Unauthorized));
    next_event(&mut host_events, |event| match event {
        Event::Staging(update) if update.staging.game.players == 1 => Some(()),
        _ => None,
    })
    .await;
    // the name is free again
    joined(&lobby, "Bob").await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn names_passwords_and_what_is_not_served() {
    let (lobby, host) = start(PocketConfig { password: Some("pw".into()), ..config() });
    let game = lobby.game_id().clone();
    assert!(host.server_info().await.unwrap().lan.unwrap().password_protected);

    let anyone = client(&lobby);
    assert_eq!(anyone.lan_join("Bob", None).await.unwrap_err().code(), Some(ProblemCode::WrongPassword));
    assert_eq!(anyone.lan_join("Bob", Some("nope")).await.unwrap_err().code(), Some(ProblemCode::WrongPassword));
    assert!(matches!(anyone.lan_join("", Some("pw")).await, Err(ClientError::Invalid(_))));
    assert!(!anyone.is_signed_in());

    let bob = client(&lobby);
    bob.lan_join("Bob", Some("pw")).await.unwrap();
    // the game checks the password again
    assert_eq!(bob.join_game(&game, &join(None)).await.unwrap_err().code(), Some(ProblemCode::WrongPassword));
    bob.join_game(&game, &join(Some("pw"))).await.unwrap();
    for taken in ["bob", "BOB", "max"] {
        let error = client(&lobby).lan_join(taken, Some("pw")).await.unwrap_err();
        assert_eq!(error.code(), Some(ProblemCode::NameTaken), "{taken}");
    }

    // no accounts, rooms, users or relay; no second game
    assert_eq!(bob.rooms().await.unwrap_err().code(), Some(ProblemCode::NotFound));
    assert_eq!(bob.friends().await.unwrap_err().code(), Some(ProblemCode::NotFound));
    assert_eq!(bob.me().await.unwrap_err().code(), Some(ProblemCode::NotFound));
    let create = ee_lobby_api::CreateGame {
        name: "Another".into(),
        password: None,
        max_players: 2,
        skill: None,
        room_id: None,
        identity: identity(),
        settings: GameSettings::default(),
    };
    assert_eq!(bob.host_game(&create).await.unwrap_err().code(), Some(ProblemCode::NotFound));
    assert!(matches!(anyone.staging(&game).await, Err(ClientError::NotSignedIn)));
    let raw = reqwest::get(lobby.url().join("v1/games").unwrap()).await.unwrap();
    assert_eq!(raw.status(), 401);
    let health = reqwest::get(lobby.url().join("healthz").unwrap()).await.unwrap();
    assert_eq!(health.text().await.unwrap(), "ok");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn sixteen_people_join_ready_and_launch_on_lan() {
    let max_players = PocketConfig::default().max_players;
    assert_eq!(max_players, 16);
    let (lobby, host) = start(PocketConfig { max_players, ..config() });
    let game = lobby.game_id().clone();
    let mut players = vec![host];
    for peer in 1..16 {
        players.push(joined(&lobby, &format!("Player{peer}")).await);
    }
    assert_eq!(client(&lobby).lan_join("Overflow", None).await.unwrap_err().code(), Some(ProblemCode::GameFull));
    let staging = players[15].staging(&game).await.unwrap();
    assert_eq!((staging.game.players, staging.game.max_players), (16, 16));
    assert!(staging.slots.iter().all(|slot| slot.kind == ee_lobby_api::SlotKind::Human));
    let mut streams = Vec::new();
    for player in &players {
        streams.push(live(player, &game).await);
    }
    for player in &players[1..15] {
        player.set_ready(&game, true).await.unwrap();
    }
    assert_eq!(players[0].launch_game(&game).await.unwrap_err().code(), Some(ProblemCode::NotReady));
    players[15].set_ready(&game, true).await.unwrap();
    players[0].launch_game(&game).await.unwrap();
    for (peer, events) in streams.iter_mut().enumerate() {
        let launch = next_event(events, |event| match event {
            Event::Launch(launch) => Some(launch.launch.clone()),
            _ => None,
        })
        .await;
        assert_eq!(launch.game_id, game);
        assert_eq!(usize::from(launch.peer), peer);
        assert_eq!(launch.direct().unwrap().game_port, 40334);
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn ready_and_launch_give_every_player_the_hosts_address() {
    let (lobby, host) = start(config());
    let game = lobby.game_id().clone();
    let mut host_events = live(&host, &game).await;
    let bob = joined(&lobby, "Bob").await;
    let mut bob_events = live(&bob, &game).await;

    assert_eq!(host.launch_game(&game).await.unwrap_err().code(), Some(ProblemCode::NotReady));
    assert_eq!(bob.launch_game(&game).await.unwrap_err().code(), Some(ProblemCode::Forbidden));
    bob.set_ready(&game, true).await.unwrap();
    next_event(&mut host_events, |event| match event {
        Event::Staging(update) if update.staging.slots[1].ready => Some(()),
        _ => None,
    })
    .await;
    host.launch_game(&game).await.unwrap();
    for (events, peer) in [(&mut host_events, 0), (&mut bob_events, 1)] {
        let launch = next_event(events, |event| match event {
            Event::Launch(launch) => Some(launch.launch.clone()),
            _ => None,
        })
        .await;
        assert_eq!((launch.game_id.clone(), launch.peer), (game.clone(), peer));
        assert!(launch.relay().is_none(), "a LAN launch is direct");
        let direct = launch.direct().unwrap();
        assert_eq!(
            (direct.host.to_string().as_str(), direct.game_port, direct.transfer_port),
            ("127.0.0.1", 40334, 40335)
        );
    }
    // launched: no more joins
    assert_eq!(client(&lobby).lan_join("Carl", None).await.unwrap_err().code(), Some(ProblemCode::GameStarted));
    assert_eq!(lobby.summary().unwrap().status, ee_lobby_api::GameStatus::InProgress);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_hosts_saved_game_goes_up_and_a_joiner_fetches_it() {
    let limits = PocketLimits { max_file_bytes: 200_000, ..PocketLimits::default() };
    let (lobby, host) = start(PocketConfig { limits, ..config() });
    let game = lobby.game_id().clone();
    let bob = joined(&lobby, "Bob").await;

    let data: Vec<u8> = (0..150_000u32).map(|i| (i % 251) as u8).collect();
    assert_eq!(bob.upload_file(&game, data.clone()).await.unwrap_err().code(), Some(ProblemCode::Forbidden));
    assert_eq!(host.upload_file(&game, vec![1u8; 200_001]).await.unwrap_err().code(), Some(ProblemCode::TooLarge));
    let sha = host.upload_file(&game, data.clone()).await.unwrap();
    let settings =
        GameSettings { file: Some(sha.clone()), file_name: Some("save.sav".into()), ..GameSettings::default() };
    let staging = host.update_settings(&game, &settings).await.unwrap();
    assert!(!staging.slots[1].has_files, "a new file must be fetched");

    assert!(bob.has_file(&sha).await.unwrap());
    assert_eq!(bob.download_file(&sha).await.unwrap(), data);
    let staging = bob.staging(&game).await.unwrap();
    assert!(staging.slots[1].has_files, "fetching the file the game names marks the slot");
    let missing = ee_lobby_client::client::sha256_of(b"nothing");
    assert!(!bob.has_file(&missing).await.unwrap());
}

/// The refusal is ready before the body is through: closing the connection then would abort it under the sender.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_refused_upload_gets_its_reason_while_it_is_still_being_sent() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let (lobby, _host) = start(config());
    let address = (lobby.url().host_str().unwrap().to_owned(), lobby.url().port().unwrap());
    let mut sender = tokio::net::TcpStream::connect(address).await.unwrap();
    let (half, sha) = (vec![7u8; 100_000], "0".repeat(64));
    let head = format!(
        "PUT /v1/files/{sha}?gameId=lan HTTP/1.1
Host: lobby
Content-Length: {}
Connection: close

",
        2 * half.len()
    );
    sender.write_all(head.as_bytes()).await.unwrap();
    sender.write_all(&half).await.unwrap();
    tokio::time::sleep(Duration::from_millis(300)).await;
    sender.write_all(&half).await.expect("the lobby still reads");
    let mut answer = Vec::new();
    sender.read_to_end(&mut answer).await.expect("the connection ends normally");
    assert!(answer.starts_with(b"HTTP/1.1 401 "), "{}", String::from_utf8_lossy(&answer));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_kicked_name_cannot_come_back() {
    let (lobby, host) = start(config());
    let game = lobby.game_id().clone();
    let bob = joined(&lobby, "Bob").await;
    let mut bob_events = live(&bob, &game).await;

    let bob_id = bob.lan_member().unwrap().id;
    host.kick_player(&game, &bob_id, false).await.unwrap();
    let reason = next_event(&mut bob_events, |event| match event {
        Event::RemovedFromGame(removed) => Some(removed.reason),
        _ => None,
    })
    .await;
    assert_eq!(reason, RemovalReason::Kicked);
    assert!(stream_end(&mut bob_events).await.is_none());
    assert_eq!(client(&lobby).lan_join("bob", None).await.unwrap_err().code(), Some(ProblemCode::Banned));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_hosts_shutdown_dissolves_the_game() {
    let (mut lobby, _host) = start(config());
    let bob = joined(&lobby, "Bob").await;
    let game = lobby.game_id().clone();
    let mut bob_events = live(&bob, &game).await;
    let mut changes = lobby.changes();
    changes.mark_unchanged();

    lobby.shutdown();
    let reason = next_event(&mut bob_events, |event| match event {
        Event::RemovedFromGame(removed) => Some(removed.reason),
        _ => None,
    })
    .await;
    assert_eq!(reason, RemovalReason::Dissolved);
    let ended = next_event(&mut bob_events, |event| match event {
        Event::SessionEnded(ended) => Some(ended.reason),
        _ => None,
    })
    .await;
    assert_eq!(ended, Some(SessionEndReason::ServerShutdown));
    assert!(stream_end(&mut bob_events).await.is_none());
    assert!(lobby.summary().is_none());
    assert!(changes.has_changed().unwrap());
    // it stops listening
    let health = lobby.url().join("healthz").unwrap();
    tokio::time::timeout(Duration::from_secs(10), async {
        while reqwest::get(health.clone()).await.is_ok() {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .expect("still serving 10 s after the shutdown");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_host_dissolving_ends_every_session() {
    let (lobby, host) = start(config());
    let game = lobby.game_id().clone();
    let bob = joined(&lobby, "Bob").await;
    let mut bob_events = live(&bob, &game).await;
    host.dissolve_game(&game).await.unwrap();
    let reason = next_event(&mut bob_events, |event| match event {
        Event::RemovedFromGame(removed) => Some(removed.reason),
        _ => None,
    })
    .await;
    assert_eq!(reason, RemovalReason::Dissolved);
    assert!(stream_end(&mut bob_events).await.is_none());
    assert!(lobby.summary().is_none());
    assert_eq!(client(&lobby).lan_join("Carl", None).await.unwrap_err().code(), Some(ProblemCode::NotFound));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_joiner_without_an_event_stream_is_taken_out() {
    let limits = PocketLimits { stream_grace: Duration::from_millis(200), ..PocketLimits::default() };
    let (lobby, host) = start(PocketConfig { limits, ..config() });
    let game = lobby.game_id().clone();
    let bob = joined(&lobby, "Bob").await;
    // a joiner with a stream stays
    let carl = joined(&lobby, "Carl").await;
    let _carl_events = live(&carl, &game).await;
    eventually(|| lobby.summary().is_some_and(|game| game.players == 2)).await;
    assert_eq!(bob.staging(&game).await.unwrap_err().code(), Some(ProblemCode::Unauthorized));
    let staging = host.staging(&game).await.unwrap();
    assert!(staging.slots.iter().any(|slot| slot.user.as_ref().is_some_and(|user| user.name == "Carl")));
    tokio::time::sleep(Duration::from_millis(400)).await;
    assert_eq!(lobby.summary().unwrap().players, 2, "the host and Carl stay");
}

/// Reads the raw SSE text of `GET /v1/events` until `until` is in it.
async fn read_stream(response: &mut reqwest::Response, until: &str) -> String {
    let mut text = String::new();
    tokio::time::timeout(Duration::from_secs(10), async {
        while !text.contains(until) {
            let chunk = response.chunk().await.unwrap().expect("the stream ended");
            text.push_str(&String::from_utf8_lossy(&chunk));
        }
    })
    .await
    .unwrap_or_else(|_| panic!("no {until:?} in {text:?}"));
    text
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_event_stream_resumes_and_resets() {
    let limits = PocketLimits { backlog: 8, ..PocketLimits::default() };
    let (lobby, host) = start(PocketConfig { limits, ..config() });
    let game = lobby.game_id().clone();
    let token = lobby.host_session().access_token;
    let events = lobby.url().join("v1/events").unwrap();
    let http = reqwest::Client::new();
    let open = |last: Option<&str>| {
        let mut request = http.get(events.clone()).bearer_auth(&token);
        if let Some(last) = last {
            request = request.header("Last-Event-ID", last);
        }
        request.send()
    };

    // the first line, seen live: its id
    let mut first = open(None).await.unwrap();
    assert!(first.headers()["content-type"].to_str().unwrap().starts_with("text/event-stream"));
    host.send_game_message(&game, &GameChatText { text: "one".into(), team_only: false }).await.unwrap();
    let text = read_stream(&mut first, "one").await;
    let id = text.lines().find_map(|line| line.strip_prefix("id:")).unwrap().trim().to_owned();
    drop(first);

    // missed while away: replayed after the id
    host.send_game_message(&game, &GameChatText { text: "two".into(), team_only: false }).await.unwrap();
    let mut resumed = open(Some(&id)).await.unwrap();
    let text = read_stream(&mut resumed, "two").await;
    assert!(!text.contains("\"one\"") && !text.contains("event: reset"), "{text}");
    drop(resumed);

    // too far behind the backlog: reset first
    for n in 0..10 {
        host.send_game_message(&game, &GameChatText { text: format!("line {n}"), team_only: false }).await.unwrap();
    }
    let mut stale = open(Some(&id)).await.unwrap();
    let text = read_stream(&mut stale, "event: reset").await;
    assert!(text.trim_start().starts_with("event: reset"), "{text}");
}

//! `ee_net::lobby::LobbyService` against the real lobby service, in process on loopback with a fresh PostgreSQL
//! database per test (`EE_LOBBY_TEST_DATABASE_URL`, see `tools/lobby_test_db.sh`; skipped without it). The tests
//! drive the services as the UI thread does: actions, then `poll` until the state shows the result.

use std::str::FromStr;
use std::time::{Duration, Instant};

use ee_lobby_api::{
    CreateAccount, CreateGame, CreateRoom, GameMode, GameSettings, Identity, JoinGame, LobbyConfig, ProblemCode,
};
use ee_lobby_server::{app, ids, AppState, ServerConfig, MIGRATOR};
use ee_net::lobby::{
    settings, ActionKind, ChatEntry, ChatPlace, Connection, FileData, LobbyAction, LobbyNotice, LobbyProblem,
    LobbyService, RememberStore,
};
use ee_net::runtime::NetRuntime;
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use sqlx::{ConnectOptions, Executor};

const VERSION: &str = "0.1.0";

/// The server on a new database and loopback port; its base URL, or `None` (skipped) without a test database.
async fn start_server() -> Option<String> {
    let Ok(admin_url) = std::env::var("EE_LOBBY_TEST_DATABASE_URL") else {
        assert!(std::env::var("EE_LOBBY_REQUIRE_DB").as_deref() != Ok("1"), "EE_LOBBY_TEST_DATABASE_URL is not set");
        eprintln!("skipped: EE_LOBBY_TEST_DATABASE_URL is not set (tools/lobby_test_db.sh start)");
        return None;
    };
    let admin = PgConnectOptions::from_str(&admin_url).expect("EE_LOBBY_TEST_DATABASE_URL").disable_statement_logging();
    let name = format!("ee_lobby_n_{}", ids::new_id().as_str().to_ascii_lowercase());
    let mut connection = admin.connect().await.expect("connect to the test database server");
    connection.execute(format!("CREATE DATABASE {name}").as_str()).await.expect("create the test database");
    let db = PgPoolOptions::new().max_connections(8).connect_with(admin.database(&name)).await.expect("connect");
    MIGRATOR.run(&db).await.expect("migrations");

    let files_dir = std::env::temp_dir().join(&name);
    let config = ServerConfig { database_url: name, files_dir, ..ServerConfig::default() };
    let state = AppState::new(config, db);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let base = format!("http://{}", listener.local_addr().expect("address"));
    let router = app(state);
    tokio::spawn(async move { axum::serve(listener, router).await.expect("serve") });
    Some(base)
}

/// A runtime (the game's) with a server on it.
fn setup() -> Option<(NetRuntime, String)> {
    let runtime = NetRuntime::new().expect("runtime");
    let base = runtime.handle().block_on(start_server())?;
    Some((runtime, base))
}

fn service(runtime: &NetRuntime, base: &str, remember: RememberStore) -> LobbyService {
    let config = LobbyConfig { server: base.to_owned(), allow_insecure_loopback: true, ..Default::default() };
    LobbyService::new(&config.settings().unwrap(), VERSION, &runtime.net_handle(), remember)
}

/// Polls `services` as the UI does until `done` holds (10 s at most); a refusal on the way fails the test unless
/// `done` accepts it.
fn wait(services: &mut [&mut LobbyService], what: &str, mut done: impl FnMut(&mut [&mut LobbyService]) -> bool) {
    let start = Instant::now();
    loop {
        for service in services.iter_mut() {
            service.poll();
        }
        if done(services) {
            return;
        }
        assert!(start.elapsed() < Duration::from_secs(10), "no {what} within 10 s: {services:?}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn sign_up(service: &mut LobbyService, name: &str, remember: bool) {
    wait(&mut [&mut *service], "server info", |s| s[0].state().server.is_some());
    let terms = service.state().server.as_ref().unwrap().terms_version.unwrap_or(0);
    let request = CreateAccount {
        name: name.to_owned(),
        password: format!("{name}-secret-pw"),
        email: format!("{}@example.org", name.to_ascii_lowercase()),
        accept_terms_version: terms,
    };
    service.act(LobbyAction::CreateAccount { request, remember });
    wait(&mut [&mut *service], "sign-up", |s| s[0].state().connection.account().is_some());
    assert_eq!(service.state().connection.account().unwrap().name, name);
    assert!(service.take_notices().is_empty());
}

fn identity() -> Identity {
    Identity { build: "test-build".into(), data: "test-data".into(), mods: None }
}

#[test]
fn without_a_server_the_service_is_disabled() {
    let runtime = NetRuntime::new().expect("runtime");
    let mut service = LobbyService::new(&settings::lan_only(), VERSION, &runtime.net_handle(), RememberStore::none());
    assert_eq!(service.state().connection, Connection::Disabled);
    service.act(LobbyAction::Refresh);
    assert!(!service.poll());
    assert_eq!(
        service.take_notices(),
        [LobbyNotice::Refused { action: ActionKind::Refresh, problem: LobbyProblem::NotConfigured }]
    );
}

#[test]
fn sign_up_remember_resume_and_sign_out() {
    let Some((runtime, base)) = setup() else { return };
    let directory = std::env::temp_dir().join(format!("ee_lobby_service_{}", ids::new_id().as_str()));
    let store = RememberStore::in_profile(&directory);
    let mut first = service(&runtime, &base, store.clone());
    sign_up(&mut first, "Alice", true);
    let path = store.path().unwrap().to_owned();
    let written = std::fs::read_to_string(&path).expect("the refresh token is remembered");
    assert!(!written.contains("Alice-secret-pw"), "never the password");
    drop(first);

    // the next start resumes with the remembered token (which rotates)
    let mut second = service(&runtime, &base, store.clone());
    assert_eq!(second.state().connection, Connection::SigningIn);
    wait(&mut [&mut second], "resume", |s| s[0].state().connection.account().is_some());
    assert_eq!(second.state().connection.account().unwrap().name, "Alice");
    wait(&mut [&mut second], "rotated token stored", |_| std::fs::read_to_string(&path).unwrap() != written);

    // signing out forgets it; a wrong password is refused with its code
    second.act(LobbyAction::SignOut);
    assert_eq!(second.state().connection, Connection::SignedOut);
    assert!(!path.exists());
    second.act(LobbyAction::SignIn { name: "Alice".into(), password: "wrong-password".into(), remember: false });
    wait(&mut [&mut second], "refusal", |s| s[0].state().connection == Connection::SignedOut);
    let notices = second.take_notices();
    assert!(
        matches!(&notices[..], [LobbyNotice::Refused { action: ActionKind::SignIn, problem }]
            if problem.code() == Some(ProblemCode::BadCredentials)),
        "{notices:?}"
    );
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn room_chat_between_two_services() {
    let Some((runtime, base)) = setup() else { return };
    let mut alice = service(&runtime, &base, RememberStore::none());
    let mut bob = service(&runtime, &base, RememberStore::none());
    sign_up(&mut alice, "Alice", false);
    sign_up(&mut bob, "Bob", false);

    alice.act(LobbyAction::CreateRoom(CreateRoom { name: "Testers".into(), password: None }));
    wait(&mut [&mut alice], "room", |s| s[0].state().room.is_some());
    let room = alice.state().room_id().unwrap().clone();
    // Bob sees the room appear (room_updated) and enters it
    wait(&mut [&mut bob], "room listed", |s| s[0].state().rooms.iter().any(|listed| listed.id == room));
    bob.act(LobbyAction::JoinRoom { room: room.clone(), password: None });
    wait(&mut [&mut alice, &mut bob], "both in the room", |s| {
        s[1].state().room_id() == Some(&room) && s[0].state().room.as_ref().unwrap().members.len() == 2
    });

    alice.act(LobbyAction::Chat("hello Bob".into()));
    wait(&mut [&mut alice, &mut bob], "the line", |s| {
        s[1].state().chat.iter().any(|entry| {
            matches!(entry, ChatEntry::Line { place: ChatPlace::Room(id), line }
                if *id == room && line.text == "hello Bob" && line.from.name == "Alice")
        })
    });

    // chat without a room is refused locally
    bob.act(LobbyAction::LeaveRoom);
    wait(&mut [&mut bob], "left", |s| s[0].state().room.is_none());
    bob.act(LobbyAction::Chat("anyone?".into()));
    assert!(matches!(
        &bob.take_notices()[..],
        [LobbyNotice::Refused { action: ActionKind::Chat, problem: LobbyProblem::NotInRoom }]
    ));
}

#[test]
fn host_join_ready_and_launch() {
    let Some((runtime, base)) = setup() else { return };
    let mut alice = service(&runtime, &base, RememberStore::none());
    let mut bob = service(&runtime, &base, RememberStore::none());
    sign_up(&mut alice, "Alice", false);
    sign_up(&mut bob, "Bob", false);

    alice.act(LobbyAction::Host(CreateGame {
        name: "Alice's game".into(),
        password: Some("letmein".into()),
        max_players: 2,
        skill: None,
        room_id: None,
        identity: identity(),
        settings: GameSettings::default(),
    }));
    wait(&mut [&mut alice], "staging", |s| s[0].state().staging.is_some());
    let game = alice.state().game_id().unwrap().clone();
    wait(&mut [&mut bob], "game listed", |s| s[0].state().games.iter().any(|listed| listed.id == game));

    // a wrong password is a notice with its code; the right one enters the staging room
    let join = |password: &str| LobbyAction::Join {
        game: game.clone(),
        request: JoinGame { password: Some(password.into()), identity: identity(), observer: false },
    };
    bob.act(join("wrong"));
    let mut notices = Vec::new();
    wait(&mut [&mut bob], "refusal", |s| {
        notices.extend(s[0].take_notices());
        !notices.is_empty()
    });
    assert!(
        matches!(&notices[..], [LobbyNotice::Refused { action: ActionKind::Join, problem }]
            if problem.code() == Some(ProblemCode::WrongPassword)),
        "{notices:?}"
    );
    bob.act(join("letmein"));
    wait(&mut [&mut alice, &mut bob], "both staged", |s| {
        s.iter().all(|service| service.state().staging.as_ref().is_some_and(|staging| staging.game.players == 2))
    });

    alice.act(LobbyAction::SetReady(true));
    bob.act(LobbyAction::SetReady(true));
    wait(&mut [&mut alice, &mut bob], "both ready", |s| {
        s.iter().all(|service| {
            service
                .state()
                .staging
                .as_ref()
                .is_some_and(|staging| staging.slots.iter().filter(|slot| slot.ready).count() == 2)
        })
    });

    alice.act(LobbyAction::Launch);
    wait(&mut [&mut alice, &mut bob], "launch", |s| s.iter().all(|service| service.state().launch.is_some()));
    let (alice_launch, bob_launch) = (alice.take_launch().unwrap(), bob.take_launch().unwrap());
    assert!(alice_launch.is_host() && !bob_launch.is_host());
    assert_eq!((&alice_launch.game_id, &bob_launch.game_id), (&game, &game));
    assert!(alice.state().launch.is_none(), "taken once");
    assert!(alice.take_notices().is_empty() && bob.take_notices().is_empty());
}

#[test]
fn a_shared_file_is_fetched_by_the_joiner_before_the_launch() {
    let Some((runtime, base)) = setup() else { return };
    let mut alice = service(&runtime, &base, RememberStore::none());
    let mut bob = service(&runtime, &base, RememberStore::none());
    sign_up(&mut alice, "Alice", false);
    sign_up(&mut bob, "Bob", false);
    alice.act(LobbyAction::Host(CreateGame {
        name: "Scenario night".into(),
        password: None,
        max_players: 2,
        skill: None,
        room_id: None,
        identity: identity(),
        settings: GameSettings::default(),
    }));
    wait(&mut [&mut alice], "staging", |s| s[0].state().staging.is_some());
    let game = alice.state().game_id().unwrap().clone();
    bob.act(LobbyAction::Join {
        game: game.clone(),
        request: JoinGame { password: None, identity: identity(), observer: false },
    });
    wait(&mut [&mut alice, &mut bob], "both staged", |s| {
        s.iter().all(|service| service.state().staging.as_ref().is_some_and(|staging| staging.game.players == 2))
    });

    let bytes: Vec<u8> = (0..70_000u32).map(|i| (i * 7 % 251) as u8).collect();
    alice.act(LobbyAction::ShareFile {
        mode: GameMode::Scenario,
        name: "Island.scn".into(),
        data: FileData::new(bytes.clone()),
        seats: Vec::new(),
    });
    // the host holds what it shared; the joiner fetches the file the game names, and the server counts it
    let mut fetching = false;
    wait(&mut [&mut alice, &mut bob], "the file at both ends", |s| {
        fetching |= s[1].state().download.is_some();
        s.iter().all(|service| service.state().game_file().is_some_and(|(_, data)| data.bytes() == bytes))
            && s[0].state().staging.as_ref().is_some_and(|staging| staging.slots.iter().all(|slot| slot.has_files))
    });
    assert!(fetching, "the joiner's fetch shows while it runs");
    assert_eq!(bob.state().download, None, "and goes once the file is held");
    let (name, _) = bob.state().game_file().unwrap();
    assert_eq!(name, "Island.scn");
    let settings = &alice.state().staging.as_ref().unwrap().settings;
    assert_eq!(settings.mode, Some(GameMode::Scenario));
    assert!(bob.state().file_needed().is_none());

    bob.act(LobbyAction::SetReady(true));
    wait(&mut [&mut alice, &mut bob], "bob ready", |s| {
        s[0].state().staging.as_ref().is_some_and(|staging| staging.slots.iter().filter(|slot| slot.ready).count() >= 1)
    });
    alice.act(LobbyAction::Launch);
    wait(&mut [&mut alice, &mut bob], "launch", |s| s.iter().all(|service| service.state().launch.is_some()));
    assert!(alice.take_notices().is_empty() && bob.take_notices().is_empty());
}

//! The client against the real lobby service, in process on loopback with a fresh PostgreSQL database per test
//! (`EE_LOBBY_TEST_DATABASE_URL`, see `tools/lobby_test_db.sh`): sign-up, sign-in, rooms, chat, a game hosted,
//! joined, readied and launched; account deletion and the refusals of a server without mail.

use std::str::FromStr;
use std::time::Duration;

use ee_lobby_api::game::GameListQuery;
use ee_lobby_api::{
    CreateAccount, CreateGame, CreateRoom, Event, GameChatText, GameSettings, Identity, JoinGame, LobbyConfig,
    ProblemCode,
};
use ee_lobby_client::client::{EventItem, EventStream, LobbyClient};
use ee_lobby_server::{app, ids, AppState, ServerConfig, MIGRATOR};
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use sqlx::{ConnectOptions, Executor};

const VERSION: &str = "0.1.0";

/// The server on a new database and loopback port; returns its base URL, or `None` (skipped) without a test
/// database.
async fn start_server() -> Option<String> {
    let Ok(admin_url) = std::env::var("EE_LOBBY_TEST_DATABASE_URL") else {
        assert!(std::env::var("EE_LOBBY_REQUIRE_DB").as_deref() != Ok("1"), "EE_LOBBY_TEST_DATABASE_URL is not set");
        eprintln!("skipped: EE_LOBBY_TEST_DATABASE_URL is not set (tools/lobby_test_db.sh start)");
        return None;
    };
    let admin = PgConnectOptions::from_str(&admin_url).expect("EE_LOBBY_TEST_DATABASE_URL").disable_statement_logging();
    let name = format!("ee_lobby_c_{}", ids::new_id().as_str().to_ascii_lowercase());
    let mut connection = admin.connect().await.expect("connect to the test database server");
    connection.execute(format!("CREATE DATABASE {name}").as_str()).await.expect("create the test database");
    let db = PgPoolOptions::new().max_connections(8).connect_with(admin.database(&name)).await.expect("connect");
    MIGRATOR.run(&db).await.expect("migrations");

    // Uploads go to a per-test folder, not the working directory.
    let files_dir = std::env::temp_dir().join(&name);
    let config = ServerConfig { database_url: name, files_dir, ..ServerConfig::default() };
    let state = AppState::new(config, db);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let base = format!("http://{}", listener.local_addr().expect("address"));
    let router = app(state);
    tokio::spawn(async move { axum::serve(listener, router).await.expect("serve") });
    Some(base)
}

fn client(base: &str) -> LobbyClient {
    let config = LobbyConfig { server: base.to_owned(), allow_insecure_loopback: true, ..Default::default() };
    LobbyClient::new(&config.settings().unwrap(), VERSION).unwrap()
}

async fn sign_up(client: &LobbyClient, name: &str) {
    let terms = client.server_info().await.unwrap().terms_version.unwrap_or(0);
    let request = CreateAccount {
        name: name.to_owned(),
        password: format!("{name}-secret-pw"),
        email: format!("{name}@example.org"),
        accept_terms_version: terms,
    };
    client.create_account(&request).await.unwrap();
}

/// The next event matching `wanted` (other items skipped) within `wait`, or `None`.
async fn next_event_within<T>(
    events: &mut EventStream,
    wait: Duration,
    mut wanted: impl FnMut(&Event) -> Option<T>,
) -> Option<T> {
    tokio::time::timeout(wait, async {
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
    .ok()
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

fn identity() -> Identity {
    Identity { build: "test-build".into(), data: "test-data".into(), mods: None }
}

#[tokio::test]
async fn accounts_sessions_and_refresh() {
    let Some(base) = start_server().await else { return };
    let alice = client(&base);
    sign_up(&alice, "Alice").await;
    assert_eq!(alice.me().await.unwrap().name, "Alice");

    // sign out, then in with the password; then resume from the stored refresh token on a new client
    alice.sign_out().await.unwrap();
    assert!(!alice.is_signed_in());
    alice.sign_in("Alice", "Alice-secret-pw").await.unwrap();
    let stored = alice.refresh_token().unwrap();
    let again = client(&base);
    again.resume(&stored).await.unwrap();
    assert_ne!(again.refresh_token().unwrap(), stored, "the refresh token rotates");
    assert_eq!(again.me().await.unwrap().name, "Alice");
    again.refresh().await.unwrap();
    assert_eq!(again.me().await.unwrap().name, "Alice");

    // the old refresh token no longer works
    let stale = client(&base);
    assert!(stale.resume(&stored).await.unwrap_err().code().is_some());
}

#[tokio::test]
async fn rooms_chat_and_a_game_from_hosting_to_launch() {
    let Some(base) = start_server().await else { return };
    let (alice, bob) = (client(&base), client(&base));
    sign_up(&alice, "Alice").await;
    sign_up(&bob, "Bob").await;
    let mut alice_events = alice.events();
    let mut bob_events = bob.events();

    // a room, both in it, a line of chat
    let room = alice.create_room(&CreateRoom { name: "Testers".into(), password: None }).await.unwrap();
    assert!(bob.rooms().await.unwrap().iter().any(|listed| listed.id == room.id));
    bob.join_room(&room.id, None).await.unwrap();
    let members = alice.room_members(&room.id).await.unwrap();
    assert_eq!(members.len(), 2, "{members:?}");
    // The streams open in the background and a first connection replays nothing, so the line is said again until
    // both streams have it (then both are open for the steps after).
    let room_line = |event: &Event| match event {
        Event::Chat(chat) if chat.room_id.as_ref() == Some(&room.id) => Some(chat.line.clone()),
        _ => None,
    };
    let (mut to_bob, mut to_alice) = (None, None);
    for _ in 0..50 {
        alice.send_room_message(&room.id, "hello Bob").await.unwrap();
        if to_bob.is_none() {
            to_bob = next_event_within(&mut bob_events, Duration::from_millis(200), room_line).await;
        }
        // the sender receives its own line too
        if to_alice.is_none() {
            to_alice = next_event_within(&mut alice_events, Duration::from_millis(200), room_line).await;
        }
        if to_bob.is_some() && to_alice.is_some() {
            break;
        }
    }
    let line = to_bob.expect("Bob's stream never had the line");
    assert!(to_alice.is_some(), "Alice's stream never had her own line");
    assert_eq!((line.from.name.as_str(), line.text.as_str()), ("Alice", "hello Bob"));

    // Alice hosts; Bob finds the game and joins it
    let create = CreateGame {
        name: "Alice's game".into(),
        password: Some("letmein".into()),
        max_players: 2,
        skill: None,
        room_id: Some(room.id.clone()),
        identity: identity(),
        settings: GameSettings::default(),
    };
    let staging = alice.host_game(&create).await.unwrap();
    let game = staging.game.id.clone();
    let listed = bob.games(&GameListQuery { room_id: Some(room.id.clone()), ..Default::default() }).await.unwrap();
    assert!(listed.iter().any(|summary| summary.id == game && summary.password_protected));
    let join = JoinGame { password: Some("letmein".into()), identity: identity(), observer: false };
    let staging = bob.join_game(&game, &join).await.unwrap();
    assert_eq!(staging.game.players, 2);

    // staging chat, then both ready and the host launches
    bob.send_game_message(&game, &GameChatText { text: "ready when you are".into(), team_only: false }).await.unwrap();
    next_event(&mut alice_events, |event| match event {
        Event::Chat(chat) if chat.game_id.as_ref() == Some(&game) => Some(()),
        _ => None,
    })
    .await;
    alice.set_ready(&game, true).await.unwrap();
    bob.set_ready(&game, true).await.unwrap();
    next_event(&mut alice_events, |event| match event {
        Event::Staging(update) if update.staging.slots.iter().filter(|slot| slot.ready).count() == 2 => Some(()),
        _ => None,
    })
    .await;
    alice.launch_game(&game).await.unwrap();
    let alice_launch = next_event(&mut alice_events, |event| match event {
        Event::Launch(launch) => Some(launch.launch.clone()),
        _ => None,
    })
    .await;
    let bob_launch = next_event(&mut bob_events, |event| match event {
        Event::Launch(launch) => Some(launch.launch.clone()),
        _ => None,
    })
    .await;
    assert!(alice_launch.is_host() && !bob_launch.is_host());
    assert_eq!((alice_launch.game_id, bob_launch.game_id), (game.clone(), game));
}

#[tokio::test]
async fn a_file_goes_up_and_comes_down() {
    let Some(base) = start_server().await else { return };
    let (alice, bob) = (client(&base), client(&base));
    sign_up(&alice, "Alice").await;
    sign_up(&bob, "Bob").await;
    let create = CreateGame {
        name: "Scenario".into(),
        password: None,
        max_players: 2,
        skill: None,
        room_id: None,
        identity: identity(),
        settings: GameSettings::default(),
    };
    let game = alice.host_game(&create).await.unwrap().game.id;
    let data = vec![7u8; 100_000];
    let sha = alice.upload_file(&game, data.clone()).await.unwrap();
    assert!(bob.has_file(&sha).await.unwrap());
    assert_eq!(bob.download_file(&sha).await.unwrap(), data);
}

#[tokio::test]
async fn a_server_without_mail_refuses_resets_and_accounts_can_be_deleted() {
    let Some(base) = start_server().await else { return };
    let alice = client(&base);
    sign_up(&alice, "Alice").await;
    assert!(!alice.server_info().await.unwrap().password_reset_by_email);
    let refused = alice.request_password_reset("Alice@example.org").await.unwrap_err();
    assert_eq!(refused.code(), Some(ProblemCode::MailUnavailable));
    assert_eq!(alice.send_verification_mail().await.unwrap_err().code(), Some(ProblemCode::MailUnavailable));

    // a wrong password keeps the account; the right one deletes it and ends the session
    assert_eq!(alice.delete_account("not-the-password").await.unwrap_err().code(), Some(ProblemCode::WrongPassword));
    alice.delete_account("Alice-secret-pw").await.unwrap();
    assert!(!alice.is_signed_in());
    let again = client(&base);
    assert_eq!(again.sign_in("Alice", "Alice-secret-pw").await.unwrap_err().code(), Some(ProblemCode::BadCredentials));
}

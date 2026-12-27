//! Two bots against the real lobby service, in process on loopback with a fresh PostgreSQL database
//! (`EE_LOBBY_TEST_DATABASE_URL`, see `tools/lobby_test_db.sh`; skipped without it): the Internet game gate's bot
//! stages, from sign-up to the relay's echo.

use std::str::FromStr;
use std::sync::Mutex;
use std::time::Duration;

use super::args::{GameRole, Options};
use super::player::run;
use ee_lobby_server::{app, ids, AppState, ServerConfig, MIGRATOR};
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use sqlx::{ConnectOptions, Executor};

/// The server on a new database and loopback port; returns its base URL, or `None` (skipped) without a test
/// database.
async fn start_server() -> Option<String> {
    let Ok(admin_url) = std::env::var("EE_LOBBY_TEST_DATABASE_URL") else {
        assert!(std::env::var("EE_LOBBY_REQUIRE_DB").as_deref() != Ok("1"), "EE_LOBBY_TEST_DATABASE_URL is not set");
        eprintln!("skipped: EE_LOBBY_TEST_DATABASE_URL is not set (tools/lobby_test_db.sh start)");
        return None;
    };
    let admin = PgConnectOptions::from_str(&admin_url).expect("EE_LOBBY_TEST_DATABASE_URL").disable_statement_logging();
    let name = format!("ee_lobby_bot_{}", ids::new_id().as_str().to_ascii_lowercase());
    let mut connection = admin.connect().await.expect("connect to the test database server");
    connection.execute(format!("CREATE DATABASE {name}").as_str()).await.expect("create the test database");
    let db = PgPoolOptions::new().max_connections(8).connect_with(admin.database(&name)).await.expect("connect");
    MIGRATOR.run(&db).await.expect("migrations");

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let base = format!("http://{}/", listener.local_addr().expect("address"));
    let config = ServerConfig {
        database_url: name,
        public_url: base.parse().expect("the base URL"),
        files_dir: std::env::temp_dir().join("ee_lobby_bot_files"),
        ..ServerConfig::default()
    };
    let router = app(AppState::new(config, db));
    tokio::spawn(async move { axum::serve(listener, router).await.expect("serve") });
    Some(base)
}

fn bot(base: &str, name: &str, role: GameRole) -> Options {
    let mut options = Options::new(base, name);
    options.insecure_loopback = true;
    options.sign_up = true;
    options.room = Some("Bots".into());
    options.create_room = matches!(role, GameRole::Host(_));
    options.room_members = 2;
    options.say = vec![format!("hello from {name}")];
    options.expect_chat = 1;
    options.launch = matches!(role, GameRole::Host(_));
    options.game = Some(role);
    options.ready = true;
    options.relay = true;
    options.relay_bytes = 100_000;
    options.timeout = Duration::from_secs(15);
    options
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn two_bots_meet_play_and_exchange_bytes() {
    let Some(base) = start_server().await else { return };
    let host = bot(&base, "HostBot", GameRole::Host("Bot game".into()));
    let joiner = bot(&base, "JoinBot", GameRole::Join("Bot game".into()));
    let (host_lines, joiner_lines) = (Mutex::new(Vec::new()), Mutex::new(Vec::new()));
    let host_report = |line: &str| host_lines.lock().unwrap().push(line.to_owned());
    let joiner_report = |line: &str| joiner_lines.lock().unwrap().push(line.to_owned());
    let (host_result, joiner_result) = tokio::join!(run(&host, &host_report), async {
        tokio::time::sleep(Duration::from_millis(300)).await;
        run(&joiner, &joiner_report).await
    });
    let (host_lines, joiner_lines) = (host_lines.into_inner().unwrap(), joiner_lines.into_inner().unwrap());
    assert!(host_result.is_ok() && joiner_result.is_ok(), "{host_lines:#?}\n{joiner_lines:#?}");

    let steps = |lines: &[String]| -> Vec<String> {
        lines.iter().map(|line| line.split(' ').take(3).collect::<Vec<_>>().join(" ")).collect()
    };
    let expected = |names: &[&str]| -> Vec<String> { names.iter().map(|name| format!("BOT {name} ok")).collect() };
    assert_eq!(
        steps(&host_lines),
        expected(&[
            "info", "signup", "room", "members", "say", "chat", "host", "players", "ready", "launch", "launched",
            "relay", "done"
        ])
    );
    assert_eq!(
        steps(&joiner_lines),
        expected(&["info", "signup", "room", "members", "say", "chat", "join", "ready", "launched", "relay", "done"])
    );
    assert!(host_lines.iter().any(|line| line.starts_with("BOT relay ok peer=0 bytes=200000 ")), "{host_lines:?}");
    assert!(joiner_lines.contains(&"BOT chat ok from=\"HostBot\" text=hello from HostBot".to_owned()));
}

#[tokio::test]
async fn a_wrong_password_fails_the_sign_in_step() {
    let Some(base) = start_server().await else { return };
    let mut options = Options::new(&base, "Someone");
    options.insecure_loopback = true;
    options.sign_up = true;
    let ignore = |_: &str| {};
    run(&options, &ignore).await.unwrap();
    options.sign_up = false;
    options.password = "not-the-password".into();
    let lines = Mutex::new(Vec::new());
    let report = |line: &str| lines.lock().unwrap().push(line.to_owned());
    let failure = run(&options, &report).await.unwrap_err();
    assert_eq!(failure.step, "signin");
    assert!(lines.into_inner().unwrap().last().unwrap().starts_with("BOT signin fail "));
}

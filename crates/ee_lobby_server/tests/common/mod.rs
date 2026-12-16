//! The in-process test server: a fresh PostgreSQL database per test, the whole app on a loopback port, and a
//! reqwest client.
//!
//! `EE_LOBBY_TEST_DATABASE_URL` names a PostgreSQL server whose user may create databases
//! (`tools/lobby_test_db.sh start` runs one in Docker and prints the line to export). Without it the database tests
//! are skipped with a note, unless `EE_LOBBY_REQUIRE_DB=1`, which makes them fail instead (CI).

#![allow(dead_code)]

use std::str::FromStr;

use ee_lobby_api::Id;
use ee_lobby_server::{app, auth, ids, AppState, ServerConfig, MIGRATOR};
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use sqlx::{ConnectOptions, Executor};

pub struct TestServer {
    pub base: String,
    pub http: reqwest::Client,
    pub state: AppState,
}

/// A signed-in account made directly in the database (no password route needed).
#[derive(Debug, Clone)]
pub struct TestUser {
    pub id: Id,
    pub name: String,
    pub token: String,
}

impl TestServer {
    /// A server on a new database, or `None` (skipped) when no test database is configured.
    pub async fn start() -> Option<Self> {
        Self::start_with(ServerConfig::default()).await
    }

    pub async fn start_with(config: ServerConfig) -> Option<Self> {
        Self::start_with_state(config, |state| state).await
    }

    /// A server whose state `setup` finishes (e.g. [`AppState::with_mailer`]).
    pub async fn start_with_state(mut config: ServerConfig, setup: impl FnOnce(AppState) -> AppState) -> Option<Self> {
        let Ok(admin_url) = std::env::var("EE_LOBBY_TEST_DATABASE_URL") else {
            assert!(
                std::env::var("EE_LOBBY_REQUIRE_DB").as_deref() != Ok("1"),
                "EE_LOBBY_REQUIRE_DB=1 but EE_LOBBY_TEST_DATABASE_URL is not set"
            );
            eprintln!("skipped: EE_LOBBY_TEST_DATABASE_URL is not set (tools/lobby_test_db.sh start)");
            return None;
        };
        let admin =
            PgConnectOptions::from_str(&admin_url).expect("EE_LOBBY_TEST_DATABASE_URL").disable_statement_logging();
        let name = format!("ee_lobby_t_{}", ids::new_id().as_str().to_ascii_lowercase());
        let mut connection = admin.connect().await.expect("connect to the test database server");
        connection.execute(format!("CREATE DATABASE {name}").as_str()).await.expect("create the test database");
        let db = PgPoolOptions::new().max_connections(8).connect_with(admin.database(&name)).await.expect("connect");
        MIGRATOR.run(&db).await.expect("migrations");

        config.database_url = name;
        let state = setup(AppState::new(config, db));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let base = format!("http://{}", listener.local_addr().expect("address"));
        let router = app(state.clone());
        let service = router.into_make_service_with_connect_info::<std::net::SocketAddr>();
        tokio::spawn(async move { axum::serve(listener, service).await.expect("serve") });
        Some(Self { base, http: reqwest::Client::new(), state })
    }

    /// `path` on this server (`/v1/rooms`).
    pub fn url(&self, path: &str) -> String {
        format!("{}{path}", self.base)
    }

    /// A new account named `name` with a current access token.
    pub async fn user(&self, name: &str) -> TestUser {
        let id = ids::new_id();
        sqlx::query("INSERT INTO accounts (id, name, email, password_hash) VALUES ($1, $2, $3, 'test')")
            .bind(id.as_str())
            .bind(name)
            .bind(format!("{}@example.org", id.as_str()))
            .execute(&self.state.db)
            .await
            .expect("insert account");
        let token = auth::issue_access_token(&self.state, &id).await.expect("token");
        TestUser { id, name: name.to_owned(), token }
    }

    /// A request builder with `user`'s bearer token.
    pub fn as_user(&self, user: &TestUser, method: reqwest::Method, path: &str) -> reqwest::RequestBuilder {
        self.http.request(method, self.url(path)).bearer_auth(&user.token)
    }
}

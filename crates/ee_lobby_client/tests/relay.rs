//! The relay connection against the in-process server: a host and two clients, long writes, refusals, and the ways
//! a connection ends.
//!
//! The relay keeps no durable state, so these tests run without a database (the pool is never connected).

use std::time::Duration;

use ee_lobby_api::game::{Launch, LaunchRoute};
use ee_lobby_api::{Id, ProblemCode};
use ee_lobby_client::relay::{
    CloseReason, RelayConnection, RelayError, RelayEvent, RelayEvents, RelayOptions, StreamChannel, HOST_PEER,
    MAX_PAYLOAD,
};
use ee_lobby_server::relay::{RelayHub, RelaySettings, TicketGrant};
use ee_lobby_server::{app, ids, AppState, ServerConfig};
use url::Url;

struct Relay {
    base: String,
    hub: RelayHub,
}

impl Relay {
    async fn start(settings: RelaySettings) -> Self {
        let db = sqlx::postgres::PgPoolOptions::new()
            .connect_lazy("postgres://unused@127.0.0.1:1/unused")
            .expect("a lazy pool");
        let mut state = AppState::new(ServerConfig::default(), db);
        state.relay = RelayHub::with_settings(settings);
        let hub = state.relay.clone();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let base = format!("ws://{}", listener.local_addr().expect("address"));
        tokio::spawn(async move { axum::serve(listener, app(state)).await.expect("serve") });
        Self { base, hub }
    }

    /// A launch as the games lane hands it out.
    fn launch(&self, game: &Id, peer: u16) -> Launch {
        let ticket = self.hub.issue_ticket(TicketGrant { game: game.clone(), account: ids::new_id(), peer });
        let relay = Url::parse(&format!("{}/v1/games/{game}/relay", self.base)).unwrap();
        Launch { game_id: game.clone(), peer, route: LaunchRoute::Relay { ticket, relay } }
    }

    async fn open(&self, game: &Id, peer: u16, options: RelayOptions) -> RelayConnection {
        RelayConnection::open(&self.launch(game, peer), options).await.expect("relay opens")
    }
}

async fn next(connection: &mut RelayConnection) -> RelayEvent {
    tokio::time::timeout(Duration::from_secs(5), connection.recv()).await.expect("an event in time").expect("open")
}

/// `len` bytes of `peer`'s `channel` stream, however they were framed.
async fn read_stream(events: &mut RelayEvents, channel: StreamChannel, peer: u16, len: usize) -> Vec<u8> {
    let mut bytes = Vec::new();
    while bytes.len() < len {
        match tokio::time::timeout(Duration::from_secs(5), events.recv()).await.expect("data in time") {
            Some(RelayEvent::Data { channel: c, peer: p, bytes: chunk }) => {
                assert_eq!((c, p), (channel, peer));
                bytes.extend_from_slice(&chunk);
            }
            other => panic!("unexpected {other:?}"),
        }
    }
    bytes
}

#[tokio::test]
async fn a_host_and_two_clients() {
    let relay = Relay::start(RelaySettings::default()).await;
    let game = ids::new_id();
    let mut host = relay.open(&game, HOST_PEER, RelayOptions::default()).await;
    assert!(host.is_host());
    let mut one = relay.open(&game, 1, RelayOptions::default()).await;
    let mut two = relay.open(&game, 2, RelayOptions::default()).await;
    assert_eq!(next(&mut host).await, RelayEvent::PeerJoined(1));
    assert_eq!(next(&mut host).await, RelayEvent::PeerJoined(2));
    assert_eq!(next(&mut one).await, RelayEvent::PeerJoined(HOST_PEER));
    assert_eq!(next(&mut two).await, RelayEvent::PeerJoined(HOST_PEER));

    one.send(StreamChannel::Game, HOST_PEER, b"hello from one").await.unwrap();
    assert_eq!(
        next(&mut host).await,
        RelayEvent::Data { channel: StreamChannel::Game, peer: 1, bytes: b"hello from one".to_vec() }
    );
    host.send(StreamChannel::Transfer, 2, b"to two").await.unwrap();
    assert_eq!(
        next(&mut two).await,
        RelayEvent::Data { channel: StreamChannel::Transfer, peer: HOST_PEER, bytes: b"to two".to_vec() }
    );

    // A write longer than a frame arrives whole, in order.
    let long: Vec<u8> = (0..2 * MAX_PAYLOAD + 1000).map(|i| (i % 251) as u8).collect();
    let (_two_sender, mut two_events) = two.split();
    host.send(StreamChannel::Game, 2, &long).await.unwrap();
    assert_eq!(read_stream(&mut two_events, StreamChannel::Game, HOST_PEER, long.len()).await, long);

    // A client reaches only the host; the host can disconnect a client.
    assert!(matches!(one.send(StreamChannel::Game, 2, b"x").await, Err(RelayError::NotThisPeer(2))));
    host.sender().disconnect(1).await.unwrap();
    assert_eq!(next(&mut host).await, RelayEvent::PeerLeft(1));
    assert!(matches!(next(&mut one).await, RelayEvent::Closed(CloseReason::Server { code: Some(1001), .. })));
    assert!(one.recv().await.is_none());
}

#[tokio::test]
async fn refusals() {
    let relay = Relay::start(RelaySettings::default()).await;
    let game = ids::new_id();
    let launch = relay.launch(&game, 1);
    let _open = RelayConnection::open(&launch, RelayOptions::default()).await.expect("the ticket opens");
    match RelayConnection::open(&launch, RelayOptions::default()).await {
        Err(RelayError::Refused { status: 401, problem: Some(problem) }) => {
            assert_eq!(problem.code, ProblemCode::Unauthorized)
        }
        other => panic!("a used ticket opened: {other:?}"),
    }
    let closed = relay.launch(&game, 2);
    relay.hub.close_game(&game);
    assert!(matches!(
        RelayConnection::open(&closed, RelayOptions::default()).await,
        Err(RelayError::Refused { status: 410, .. })
    ));
}

#[tokio::test]
async fn the_host_leaving_and_the_game_closing() {
    let relay = Relay::start(RelaySettings::default()).await;
    let game = ids::new_id();
    let host = relay.open(&game, HOST_PEER, RelayOptions::default()).await;
    let mut one = relay.open(&game, 1, RelayOptions::default()).await;
    assert_eq!(next(&mut one).await, RelayEvent::PeerJoined(HOST_PEER));
    host.close().await;
    assert_eq!(next(&mut one).await, RelayEvent::PeerLeft(HOST_PEER));
    relay.hub.close_game(&game);
    assert!(matches!(next(&mut one).await, RelayEvent::Closed(CloseReason::Server { code: Some(1001), .. })));
}

#[tokio::test]
async fn keep_alive_and_idle() {
    // The server drops what is silent for 300 ms and sends its own keepAlive only every minute.
    let relay = Relay::start(RelaySettings {
        keep_alive: Duration::from_secs(60),
        idle_timeout: Duration::from_millis(300),
        ..RelaySettings::default()
    })
    .await;
    let game = ids::new_id();
    let quick = RelayOptions { keep_alive: Duration::from_millis(100), ..RelayOptions::default() };
    let mut host = relay.open(&game, HOST_PEER, quick.clone()).await;
    // This client's keep-alives keep it on the relay; the server's are too rare for its own patience.
    let impatient = RelayOptions { idle_timeout: Duration::from_millis(800), ..quick };
    let mut one = relay.open(&game, 1, impatient).await;
    assert_eq!(next(&mut host).await, RelayEvent::PeerJoined(1));
    assert_eq!(next(&mut one).await, RelayEvent::PeerJoined(HOST_PEER));
    assert_eq!(next(&mut one).await, RelayEvent::Closed(CloseReason::Idle));
    assert_eq!(next(&mut host).await, RelayEvent::PeerLeft(1));
    assert_eq!(relay.hub.connection_count(&game), 1);
}

#[tokio::test]
async fn a_direct_launch_has_no_relay() {
    let launch: Launch = serde_json::from_value(serde_json::json!({"gameId": "gameAAAA", "peer": 1,
        "direct": {"host": "192.168.1.20", "gamePort": 33334, "transferPort": 33335}}))
    .unwrap();
    assert!(matches!(RelayConnection::open(&launch, RelayOptions::default()).await, Err(RelayError::Direct)));
}

#[tokio::test]
async fn plain_ws_needs_loopback() {
    let url = Url::parse("ws://198.51.100.7/v1/games/gameAAAA/relay").unwrap();
    assert!(matches!(RelayConnection::connect(&url, "t", 1, RelayOptions::default()).await, Err(RelayError::Url(_))));
}

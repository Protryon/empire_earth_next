//! The relay over real WebSockets: tickets, routing between a host and two clients, and the ways a connection ends.
//!
//! The relay keeps no durable state, so these tests run without a database (the pool is never connected).

use std::time::Duration;

use ee_lobby_api::relay::{Channel, Control, Frame, HEADER_LEN, MAX_PAYLOAD};
use ee_lobby_api::{Id, Problem, ProblemCode};
use ee_lobby_server::relay::{RelayHub, RelaySettings, TicketGrant};
use ee_lobby_server::{app, ids, AppState, ServerConfig};
use futures_util::{SinkExt, StreamExt};
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::{self, Message};
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream};

type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;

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
        let base = format!("127.0.0.1:{}", listener.local_addr().expect("address").port());
        tokio::spawn(async move { axum::serve(listener, app(state)).await.expect("serve") });
        Self { base, hub }
    }

    fn ticket(&self, game: &Id, peer: u16) -> String {
        self.hub.issue_ticket(TicketGrant { game: game.clone(), account: ids::new_id(), peer })
    }

    fn url(&self, game: &Id, ticket: &str) -> String {
        format!("ws://{}/v1/games/{game}/relay?ticket={ticket}", self.base)
    }

    async fn connect(&self, game: &Id, peer: u16) -> Socket {
        let ticket = self.ticket(game, peer);
        let (socket, _) = tokio_tungstenite::connect_async(self.url(game, &ticket)).await.expect("relay opens");
        socket
    }

    /// The refusal of `ticket`: its status and problem.
    async fn refused(&self, game: &Id, ticket: &str) -> (u16, Problem) {
        match tokio_tungstenite::connect_async(self.url(game, ticket)).await {
            Err(tungstenite::Error::Http(response)) => {
                let body = response.body().as_deref().expect("a problem body");
                (response.status().as_u16(), serde_json::from_slice(body).expect("a problem"))
            }
            Ok(_) => panic!("the relay opened"),
            Err(error) => panic!("unexpected error {error}"),
        }
    }
}

fn quick() -> RelaySettings {
    RelaySettings { keep_alive: Duration::from_secs(60), idle_timeout: Duration::from_secs(60), ..Default::default() }
}

async fn send(socket: &mut Socket, frame: Frame) {
    socket.send(Message::Binary(frame.encode().unwrap().into())).await.expect("send");
}

/// The next frame, skipping keepAlive.
async fn next(socket: &mut Socket) -> Frame {
    loop {
        let message = tokio::time::timeout(Duration::from_secs(5), socket.next())
            .await
            .expect("a frame in time")
            .expect("open")
            .expect("a message");
        if let Message::Binary(bytes) = message {
            let frame = Frame::decode(&bytes).expect("a frame");
            if frame.channel != Channel::Control || frame.control_message() != Ok(Control::KeepAlive) {
                return frame;
            }
        }
    }
}

/// Reads until the server closes the connection; the close code, if it sent one.
async fn closed(socket: &mut Socket) -> Option<u16> {
    loop {
        match tokio::time::timeout(Duration::from_secs(5), socket.next()).await.expect("closed in time") {
            Some(Ok(Message::Close(frame))) => return frame.map(|frame| u16::from(frame.code)),
            Some(Ok(_)) => continue,
            Some(Err(_)) | None => return None,
        }
    }
}

#[tokio::test]
async fn routes_between_host_and_clients() {
    let relay = Relay::start(quick()).await;
    let game = ids::new_id();
    let mut host = relay.connect(&game, 0).await;
    let mut one = relay.connect(&game, 1).await;
    assert_eq!(next(&mut host).await, Frame::control(1, Control::PeerJoined));
    assert_eq!(next(&mut one).await, Frame::control(0, Control::PeerJoined));
    let mut two = relay.connect(&game, 2).await;
    assert_eq!(next(&mut host).await, Frame::control(2, Control::PeerJoined));
    assert_eq!(next(&mut two).await, Frame::control(0, Control::PeerJoined));
    assert_eq!(relay.hub.connection_count(&game), 3);

    // A client's peer field is rewritten to its own number, whatever it wrote.
    send(&mut one, Frame::new(Channel::Game, 2, b"from one".to_vec())).await;
    assert_eq!(next(&mut host).await, Frame::new(Channel::Game, 1, b"from one".to_vec()));
    send(&mut two, Frame::new(Channel::Transfer, 2, b"from two".to_vec())).await;
    assert_eq!(next(&mut host).await, Frame::new(Channel::Transfer, 2, b"from two".to_vec()));

    // The host addresses each client; the other does not see it.
    send(&mut host, Frame::new(Channel::Game, 2, b"to two".to_vec())).await;
    send(&mut host, Frame::new(Channel::Game, 1, b"to one".to_vec())).await;
    assert_eq!(next(&mut one).await, Frame::new(Channel::Game, 1, b"to one".to_vec()));
    assert_eq!(next(&mut two).await, Frame::new(Channel::Game, 2, b"to two".to_vec()));

    // A full-size payload passes.
    let big = vec![0x5A; MAX_PAYLOAD];
    send(&mut host, Frame::new(Channel::Transfer, 1, big.clone())).await;
    assert_eq!(next(&mut one).await.payload, big);

    // A client leaving is reported to the host.
    one.close(None).await.expect("close");
    assert_eq!(next(&mut host).await, Frame::control(1, Control::PeerLeft));
}

#[tokio::test]
async fn bad_tickets_are_refused_before_upgrading() {
    let relay = Relay::start(RelaySettings { ticket_ttl: Duration::from_millis(300), ..quick() }).await;
    let game = ids::new_id();

    let (status, problem) = relay.refused(&game, "not-a-ticket").await;
    assert_eq!((status, problem.code), (401, ProblemCode::Unauthorized));

    // A ticket for another game neither opens this one nor is used up.
    let ticket = relay.ticket(&game, 1);
    let (status, _) = relay.refused(&ids::new_id(), &ticket).await;
    assert_eq!(status, 401);

    // A plain GET (no upgrade) does not use it up either.
    let plain = reqwest::get(format!("http://{}/v1/games/{game}/relay?ticket={ticket}", relay.base)).await.unwrap();
    assert!(plain.status().is_client_error());

    let (_socket, _) = tokio_tungstenite::connect_async(relay.url(&game, &ticket)).await.expect("the ticket opens");
    let (status, _) = relay.refused(&game, &ticket).await;
    assert_eq!(status, 401, "a ticket is used once");

    let late = relay.ticket(&game, 2);
    tokio::time::sleep(Duration::from_millis(400)).await;
    let (status, problem) = relay.refused(&game, &late).await;
    assert_eq!((status, problem.status), (410, 410));

    let closed = relay.ticket(&game, 3);
    relay.hub.close_game(&game);
    let (status, _) = relay.refused(&game, &closed).await;
    assert_eq!(status, 410);
}

#[tokio::test]
async fn the_host_leaving_is_reported_to_every_client() {
    let relay = Relay::start(quick()).await;
    let game = ids::new_id();
    let mut one = relay.connect(&game, 1).await;
    let mut two = relay.connect(&game, 2).await;
    // The host connects last: everyone is introduced then.
    let mut host = relay.connect(&game, 0).await;
    let mut joined = [next(&mut host).await.peer, next(&mut host).await.peer];
    joined.sort_unstable();
    assert_eq!(joined, [1, 2]);
    assert_eq!(next(&mut one).await, Frame::control(0, Control::PeerJoined));
    assert_eq!(next(&mut two).await, Frame::control(0, Control::PeerJoined));

    drop(host);
    assert_eq!(next(&mut one).await, Frame::control(0, Control::PeerLeft));
    assert_eq!(next(&mut two).await, Frame::control(0, Control::PeerLeft));
}

#[tokio::test]
async fn close_game_closes_every_connection() {
    let relay = Relay::start(quick()).await;
    let game = ids::new_id();
    let mut host = relay.connect(&game, 0).await;
    let mut one = relay.connect(&game, 1).await;
    next(&mut host).await;
    next(&mut one).await;
    relay.hub.close_game(&game);
    assert_eq!(closed(&mut host).await, Some(1001));
    assert_eq!(closed(&mut one).await, Some(1001));
    assert_eq!(relay.hub.connection_count(&game), 0);
}

#[tokio::test]
async fn bad_frames_close_their_connection() {
    let relay = Relay::start(quick()).await;
    let game = ids::new_id();
    let mut host = relay.connect(&game, 0).await;

    // Truncated.
    let mut one = relay.connect(&game, 1).await;
    assert_eq!(next(&mut host).await, Frame::control(1, Control::PeerJoined));
    one.send(Message::Binary(vec![0, 1].into())).await.unwrap();
    assert_eq!(closed(&mut one).await, Some(1008));
    assert_eq!(next(&mut host).await, Frame::control(1, Control::PeerLeft));

    // A control message a client may not send.
    let mut two = relay.connect(&game, 2).await;
    assert_eq!(next(&mut host).await, Frame::control(2, Control::PeerJoined));
    send(&mut two, Frame::control(0, Control::PeerLeft)).await;
    assert_eq!(closed(&mut two).await, Some(1008));
    assert_eq!(next(&mut host).await, Frame::control(2, Control::PeerLeft));

    // Over the payload limit: the WebSocket refuses the message.
    let mut three = relay.connect(&game, 3).await;
    assert_eq!(next(&mut host).await, Frame::control(3, Control::PeerJoined));
    let mut oversize = vec![0, 0, 3];
    oversize.resize(HEADER_LEN + MAX_PAYLOAD + 1, 0);
    let _ = three.send(Message::Binary(oversize.into())).await;
    assert_ne!(closed(&mut three).await, Some(1000));
    assert_eq!(next(&mut host).await, Frame::control(3, Control::PeerLeft));

    // Text.
    let mut four = relay.connect(&game, 4).await;
    assert_eq!(next(&mut host).await, Frame::control(4, Control::PeerJoined));
    four.send(Message::Text("hello".into())).await.unwrap();
    assert_eq!(closed(&mut four).await, Some(1003));
    assert_eq!(next(&mut host).await, Frame::control(4, Control::PeerLeft));
}

#[tokio::test]
async fn keep_alive_and_idle_timeout() {
    let settings = RelaySettings {
        keep_alive: Duration::from_millis(100),
        idle_timeout: Duration::from_millis(500),
        ..RelaySettings::default()
    };
    let relay = Relay::start(settings).await;
    let game = ids::new_id();
    let mut host = relay.connect(&game, 0).await;

    // The server's keepAlive, about the receiver itself.
    let message = tokio::time::timeout(Duration::from_secs(2), host.next()).await.unwrap().unwrap().unwrap();
    assert_eq!(Frame::decode(&message.into_data()).unwrap(), Frame::control(0, Control::KeepAlive));

    // A client that keeps sending keepAlive stays; the host, silent, is dropped.
    let mut one = relay.connect(&game, 1).await;
    let alive = tokio::spawn(async move {
        for _ in 0..10 {
            send(&mut one, Frame::control(1, Control::KeepAlive)).await;
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        one
    });
    assert_eq!(closed(&mut host).await, Some(1001));
    let mut one = alive.await.unwrap();
    assert_eq!(relay.hub.connection_count(&game), 1);
    assert_eq!(next(&mut one).await, Frame::control(0, Control::PeerJoined));
    assert_eq!(next(&mut one).await, Frame::control(0, Control::PeerLeft));
}

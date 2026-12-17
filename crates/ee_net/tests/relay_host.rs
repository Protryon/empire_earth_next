//! `ee_net::net::relay_host::RelayHost` under the real TCP plug-in (`ee_net_tcp::plugin::Tcp`), through an
//! in-process lobby server's relay: a host and two clients exchange game datagrams and transfer stream bytes both
//! ways, in order; a client leaves mid-way, the others go on; then the host leaves.
//!
//! The relay keeps no durable state, so no database is needed (the server's pool is never connected).

#![forbid(unsafe_code)]

use std::sync::Arc;
use std::time::{Duration, Instant};

use ee_lobby_api::game::{Launch, LaunchRoute};
use ee_lobby_api::Id;
use ee_lobby_client::relay::{RelayOptions, HOST_PEER};
use ee_lobby_server::relay::{RelayHub, TicketGrant};
use ee_lobby_server::{app, ids, AppState, ServerConfig};
use ee_net::net::native::handles::{event_clear, event_free, event_new, event_wait};
use ee_net::net::relay_host::{virtual_address, RelayHost};
use ee_net::runtime::NetRuntime;
use ee_net_tcp::host::{Host, SockAddr, SOCK_STREAM};
use ee_net_tcp::plugin::{Connection, Server, Tcp, OK, UNAVAILABLE, WOULD_BLOCK};
use url::Url;

const WAIT: Duration = Duration::from_secs(5);

struct Relay {
    base: String,
    hub: RelayHub,
}

impl Relay {
    fn start(rt: &NetRuntime) -> Self {
        rt.handle().block_on(async {
            let db = sqlx::postgres::PgPoolOptions::new()
                .connect_lazy("postgres://unused@127.0.0.1:1/unused")
                .expect("a lazy pool");
            let state = AppState::new(ServerConfig::default(), db);
            let hub = state.relay.clone();
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.expect("bind");
            let base = format!("ws://{}", listener.local_addr().expect("address"));
            tokio::spawn(async move { axum::serve(listener, app(state)).await.expect("serve") });
            Self { base, hub }
        })
    }

    fn launch(&self, game: &Id, peer: u16) -> Launch {
        let ticket = self.hub.issue_ticket(TicketGrant { game: game.clone(), account: ids::new_id(), peer });
        let relay = Url::parse(&format!("{}/v1/games/{game}/relay", self.base)).unwrap();
        Launch { game_id: game.clone(), peer, route: LaunchRoute::Relay { ticket, relay } }
    }

    fn plugin(&self, rt: &NetRuntime, game: &Id, peer: u16) -> Arc<Tcp<RelayHost>> {
        let host = RelayHost::open(&rt.net_handle(), &self.launch(game, peer), RelayOptions::default())
            .expect("the relay opens");
        assert_eq!(host.peer(), peer);
        let tcp = Arc::new(Tcp::new(host));
        assert_eq!(tcp.activate(), OK);
        tcp
    }
}

/// Retries `attempt` (a plug-in call) while it would block, waiting on `event` in between.
fn until_ready(event: usize, what: &str, mut attempt: impl FnMut() -> i32) -> i32 {
    let deadline = Instant::now() + WAIT;
    loop {
        let result = attempt();
        if result != WOULD_BLOCK {
            return result;
        }
        let left = deadline.saturating_duration_since(Instant::now());
        assert!(!left.is_zero(), "timed out waiting for {what}");
        event_wait(event, left.as_millis().max(1) as u32);
        event_clear(event);
    }
}

/// One game datagram at the host: (client index, bytes).
fn host_receive(tcp: &Tcp<RelayHost>, server: &mut Server, event: usize) -> (u32, Vec<u8>) {
    let mut buffer = [0u8; 0x200];
    let (mut received, mut index) = (0u32, u32::MAX);
    let deadline = Instant::now() + WAIT;
    loop {
        let result = until_ready(event, "a datagram at the host", || {
            tcp.receive_from(server, &mut buffer, &mut received, &mut index)
        });
        assert_eq!(result, OK);
        // A packet from an unknown sender that is no connect request reads as OK with nothing.
        if received != 0 {
            return (index, buffer[..received as usize].to_vec());
        }
        assert!(Instant::now() < deadline, "only empty reads at the host");
    }
}

/// One game datagram at a client.
fn client_receive(tcp: &Tcp<RelayHost>, connection: &Connection, event: usize) -> Vec<u8> {
    let mut buffer = [0u8; 0x200];
    let mut received = 0u32;
    let result = until_ready(event, "a datagram at a client", || tcp.receive(connection, &mut buffer, &mut received));
    assert_eq!(result, OK);
    buffer[..received as usize].to_vec()
}

/// `len` bytes of a transfer stream, read as the client's transfer thread does.
fn xfer_receive(tcp: &Tcp<RelayHost>, event: usize, len: usize) -> Vec<u8> {
    let mut bytes = Vec::new();
    let mut buffer = [0u8; 0x1000];
    while bytes.len() < len {
        let mut received = 0u32;
        assert_eq!(until_ready(event, "transfer bytes", || tcp.xfer_receive(&mut buffer, &mut received)), OK);
        bytes.extend_from_slice(&buffer[..received as usize]);
    }
    bytes
}

/// `len` bytes of a stream connection.
fn stream_receive(tcp: &Tcp<RelayHost>, connection: &Connection, event: usize, len: usize) -> Vec<u8> {
    let mut bytes = Vec::new();
    let mut buffer = [0u8; 0x1000];
    while bytes.len() < len {
        let mut received = 0u32;
        let result = until_ready(event, "stream bytes", || tcp.receive(connection, &mut buffer, &mut received));
        assert_eq!(result, OK);
        bytes.extend_from_slice(&buffer[..received as usize]);
    }
    bytes
}

fn pattern(len: usize, seed: u8) -> Vec<u8> {
    (0..len).map(|i| (i as u8).wrapping_mul(31).wrapping_add(seed)).collect()
}

#[test]
fn a_host_and_two_clients_play_over_the_relay() {
    let rt = NetRuntime::new().expect("NetRuntime::new");
    let relay = Relay::start(&rt);
    let game = ids::new_id();
    let [data_ev, listen_ev, accept_ev, host_xfer_ev] = [(); 4].map(|()| event_new(true));
    let client_evs = [[(); 2].map(|()| event_new(true)), [(); 2].map(|()| event_new(true))];

    // The host publishes as the game does: the datagram game port and the transfer listener (flags = 2), with
    // the duplicate check on (no broadcast on the relay: it finds nothing).
    let host = relay.plugin(&rt, &game, HOST_PEER);
    let mut published = None;
    let r = host.publish(
        b"EEService",
        b"TestHost",
        false,
        true,
        data_ev,
        listen_ev,
        accept_ev,
        &mut published,
        false,
        false,
        0,
    );
    assert_eq!(r, OK);
    let mut server = published.expect("a published server");
    assert_eq!(host.get_local_address(0), b"10.88.0.1");

    // Two clients connect their datagram game sockets to whatever address the lobby showed.
    let clients = [relay.plugin(&rt, &game, 1), relay.plugin(&rt, &game, 2)];
    let connections: Vec<Box<Connection>> = clients
        .iter()
        .zip(&client_evs)
        .map(|(tcp, evs)| {
            let mut connection = None;
            assert_eq!(tcp.connect(b"203.0.113.7", b"", b"", 2, evs[0], 0, &mut connection), OK);
            let connection = connection.expect("a connection");
            assert_eq!(connection.address, SockAddr::new(33334u16.to_be(), virtual_address(HOST_PEER)));
            connection
        })
        .collect();

    // Each registers with its connect request (byte 1 = 0x22): slot i is client i + 1.
    for (i, (tcp, connection)) in clients.iter().zip(&connections).enumerate() {
        let mut hello = vec![0, 0x22, i as u8, 1, 2, 3];
        assert_eq!(tcp.send(connection, &mut hello), OK);
        let (index, bytes) = host_receive(&host, &mut server, data_ev);
        assert_eq!((index, bytes.len()), (i as u32, 6));
        assert_eq!(bytes[1..3], [0x22, i as u8]);
    }
    assert_eq!(host.get_client_address(&server, 1), (OK, b"10.88.0.3".to_vec()));

    // Game datagrams both ways, in order, each to its own client.
    for round in 0..20u8 {
        for (slot, (tcp, connection)) in clients.iter().zip(&connections).enumerate() {
            let mut up = vec![0, 0x40, slot as u8, round];
            assert_eq!(tcp.send(connection, &mut up), OK);
            let mut down = vec![0, 0x41, slot as u8, round];
            assert_eq!(host.send_to(&server, slot as u32, &mut down), OK);
        }
    }
    let mut next_round = [0u8; 2];
    for _ in 0..40 {
        let (index, bytes) = host_receive(&host, &mut server, data_ev);
        assert_eq!(bytes[1..3], [0x40, index as u8]);
        assert_eq!(bytes[3], next_round[index as usize], "client {index}'s datagrams in order");
        next_round[index as usize] += 1;
    }
    for (slot, (tcp, connection)) in clients.iter().zip(&connections).enumerate() {
        for round in 0..20u8 {
            let bytes = client_receive(tcp, connection, client_evs[slot][0]);
            assert_eq!(bytes[1..], [0x41, slot as u8, round]);
        }
        let mut buffer = [0u8; 16];
        let mut received = 0;
        assert_eq!(tcp.receive(connection, &mut buffer, &mut received), WOULD_BLOCK);
    }

    // The transfer streams: each client connects, the host accepts it into the client's slot.
    let mut xfers = Vec::new();
    for (slot, (tcp, connection)) in clients.iter().zip(&connections).enumerate() {
        let mut xfer = None;
        assert_eq!(tcp.connect_for_xfer(Some(connection), 1, client_evs[slot][1], &mut xfer), OK);
        xfers.push(xfer.expect("a transfer connection"));
        let mut accepted = None;
        let r = until_ready(accept_ev, "a transfer connect", || host.accept_for_xfer(&mut server, &mut accepted));
        assert_eq!(r, OK);
        let accepted = accepted.expect("an accepted transfer");
        assert!(host.is_alive(&accepted));
        assert!(server.connections[slot].is_some());
    }
    // Readiness on the accepted streams goes to an event of the host's own.
    let accepted: Vec<Connection> = server.connections.iter().map(|c| c.expect("accepted")).collect();
    for connection in &accepted {
        assert!(host.host.select_event(connection.socket, host_xfer_ev, ee_net_tcp::host::EVENT_READ));
    }

    // Host to clients: more than a relay frame, interleaved; each client gets its own bytes, whole and in order.
    let to_one = pattern(150_000, 1);
    let to_two = pattern(70_001, 2);
    for (chunk_one, chunk_two) in to_one.chunks(30_000).zip(to_two.chunks(14_001)) {
        assert_eq!(host.xfer_send_to(&server, 0, chunk_one), OK);
        assert_eq!(host.xfer_send_to(&server, 1, chunk_two), OK);
    }
    assert_eq!(xfer_receive(&clients[0], client_evs[0][1], to_one.len()), to_one);
    assert_eq!(xfer_receive(&clients[1], client_evs[1][1], to_two.len()), to_two);

    // Clients to the host on their transfer streams.
    for (slot, (tcp, xfer)) in clients.iter().zip(&xfers).enumerate() {
        let mut bytes = pattern(5_000, 10 + slot as u8);
        let expected = bytes.clone();
        assert_eq!(tcp.send(xfer, &mut bytes), OK);
        assert_eq!(stream_receive(&host, &accepted[slot], host_xfer_ev, expected.len()), expected);
    }

    // Client 2 leaves mid-game: its transfer stream ends at the host; client 1 plays on.
    let [one, two] = clients;
    drop(two);
    let mut buffer = [0u8; 64];
    let mut received = 0;
    let r = until_ready(host_xfer_ev, "the end of client 2's stream", || {
        host.receive(&accepted[1], &mut buffer, &mut received)
    });
    assert_eq!(r, UNAVAILABLE);
    assert!(!host.is_alive(&accepted[1]));
    assert!(host.is_alive(&accepted[0]));
    // Datagrams to a client that left go nowhere, as with UDP.
    assert_eq!(host.send_to(&server, 1, &mut [0, 0x41, 9, 9]), OK);

    let mut up = vec![0, 0x40, 0, 99];
    assert_eq!(one.send(&connections[0], &mut up), OK);
    let (index, bytes) = host_receive(&host, &mut server, data_ev);
    assert_eq!((index, &bytes[1..]), (0, &[0x40, 0, 99][..]));
    let mut down = vec![0, 0x41, 0, 99];
    assert_eq!(host.send_to(&server, 0, &mut down), OK);
    assert_eq!(client_receive(&one, &connections[0], client_evs[0][0])[1..], [0x41, 0, 99]);
    assert_eq!(host.xfer_send_to(&server, 0, b"after the leave"), OK);
    assert_eq!(xfer_receive(&one, client_evs[0][1], 15), b"after the leave");

    // The host leaves: client 1's transfer stream ends.
    let mut server_slot = Some(server);
    assert_eq!(host.close_server(&mut server_slot), OK);
    drop(host);
    let r =
        until_ready(client_evs[0][1], "the end of the host's stream", || one.xfer_receive(&mut buffer, &mut received));
    assert_eq!(r, UNAVAILABLE);

    for event in [data_ev, listen_ev, accept_ev, host_xfer_ev].into_iter().chain(client_evs.into_iter().flatten()) {
        event_free(event);
    }
}

#[test]
fn a_client_transfer_connect_waits_for_the_host() {
    let rt = NetRuntime::new().expect("NetRuntime::new");
    let relay = Relay::start(&rt);
    let game = ids::new_id();
    let client =
        RelayHost::open(&rt.net_handle(), &relay.launch(&game, 1), RelayOptions::default()).expect("the relay opens");
    // Datagrams sent before the host is there wait for it.
    let game_socket = client.open(ee_net_tcp::host::SOCK_DGRAM);
    assert!(client.bind(game_socket, &SockAddr::new(0, 0)));
    let host_game = SockAddr::new(33334u16.to_be(), virtual_address(HOST_PEER));
    assert_eq!(client.send_to(game_socket, b"early", &host_game), 5);

    let launch = relay.launch(&game, HOST_PEER);
    let handle = rt.net_handle();
    let opener = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(300));
        RelayHost::open(&handle, &launch, RelayOptions::default()).expect("the host's relay opens")
    });
    let stream = client.open(SOCK_STREAM);
    let started = Instant::now();
    assert!(client.connect(stream, &SockAddr::new(33335u16.to_be(), virtual_address(HOST_PEER))));
    assert!(started.elapsed() >= Duration::from_millis(250), "the connect waited for the host");
    let host = opener.join().expect("the opener");

    // The host's session is not made yet: the open and the bytes after it wait for its listener.
    assert_eq!(client.send(stream, b"early bytes"), 11);
    std::thread::sleep(Duration::from_millis(100));
    let listener = host.open(SOCK_STREAM);
    assert!(host.bind(listener, &SockAddr::new(33335u16.to_be(), 0)));
    assert!(host.listen(listener, 4));
    let accepted = host.accept(listener, None);
    assert!(accepted > 0, "the held open is accepted");
    let mut buffer = [0u8; 16];
    let deadline = Instant::now() + WAIT;
    let n = loop {
        let n = host.recv(accepted, &mut buffer);
        if n > 0 {
            break n;
        }
        assert!(Instant::now() < deadline, "no transfer bytes at the host");
        std::thread::sleep(Duration::from_millis(10));
    };
    assert_eq!(&buffer[..n as usize], b"early bytes");

    // The early datagram waited for the host's game socket too.
    let host_socket = host.open(ee_net_tcp::host::SOCK_DGRAM);
    assert!(host.bind(host_socket, &SockAddr::new(33334u16.to_be(), 0)));
    assert!(host.select_event(host_socket, 0, ee_net_tcp::host::EVENT_READ));
    let mut from = SockAddr::default();
    let deadline = Instant::now() + WAIT;
    let n = loop {
        let n = host.recv_from(host_socket, &mut buffer, &mut from);
        if n > 0 {
            break n;
        }
        assert!(Instant::now() < deadline, "no datagram at the host");
        std::thread::sleep(Duration::from_millis(10));
    };
    assert_eq!(&buffer[..n as usize], b"early");
    assert_eq!(from, SockAddr::new(33334u16.to_be(), virtual_address(1)));
}

#[test]
fn a_holding_host_admits_its_clients_only_when_asked() {
    let rt = NetRuntime::new().expect("NetRuntime::new");
    let relay = Relay::start(&rt);
    let game = ids::new_id();
    let host =
        RelayHost::open(&rt.net_handle(), &relay.launch(&game, HOST_PEER), RelayOptions::default()).expect("host");
    host.hold_peers();
    let client = RelayHost::open(&rt.net_handle(), &relay.launch(&game, 1), RelayOptions::default()).expect("client");
    let host_socket = host.open(ee_net_tcp::host::SOCK_DGRAM);
    assert!(host.bind(host_socket, &SockAddr::new(33334u16.to_be(), 0)));
    // an event: the socket does not block (the game's server reads it so)
    let event = event_new(true);
    assert!(host.select_event(host_socket, event, ee_net_tcp::host::EVENT_READ));

    let game_socket = client.open(ee_net_tcp::host::SOCK_DGRAM);
    assert!(client.bind(game_socket, &SockAddr::new(0, 0)));
    let host_game = SockAddr::new(33334u16.to_be(), virtual_address(HOST_PEER));
    assert_eq!(client.send_to(game_socket, b"request", &host_game), 7);

    // made, but holding: the request waits (the game's own connection request goes first)
    let mut buffer = [0u8; 16];
    let mut from = SockAddr::default();
    let until = Instant::now() + Duration::from_millis(300);
    while Instant::now() < until {
        assert!(host.recv_from(host_socket, &mut buffer, &mut from) <= 0, "a held frame was read");
        std::thread::sleep(Duration::from_millis(10));
    }
    host.admit_peers();
    let deadline = Instant::now() + WAIT;
    let n = loop {
        let n = host.recv_from(host_socket, &mut buffer, &mut from);
        if n > 0 {
            break n;
        }
        assert!(Instant::now() < deadline, "no datagram at the host after the admission");
        std::thread::sleep(Duration::from_millis(10));
    };
    assert_eq!(&buffer[..n as usize], b"request");
    assert_eq!(from, SockAddr::new(33334u16.to_be(), virtual_address(1)));
    event_free(event);
}

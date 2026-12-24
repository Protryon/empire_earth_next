//! `ee_net::net::relay_host::RelayHost` under the real TCP plug-in (`ee_net_tcp::plugin::Tcp`), through an
//! in-process lobby server's relay: a host and two clients exchange game datagrams both ways, in order;
//! a client leaves mid-way, the other goes on.
//!
//! The relay keeps no durable state, so no database is needed (the server's pool is never connected).

#![forbid(unsafe_code)]

use std::net::{Ipv4Addr, SocketAddrV4};
use std::sync::Arc;
use std::time::{Duration, Instant};

use ee_lobby_api::game::{Launch, LaunchRoute};
use ee_lobby_api::Id;
use ee_lobby_client::relay::{RelayOptions, HOST_PEER};
use ee_lobby_server::relay::{RelayHub, TicketGrant};
use ee_lobby_server::{app, ids, AppState, ServerConfig};
use ee_net_tcp::host::Event;

fn event_new(manual: bool) -> Event {
    Event::new(ee_base::ts::Event::new(manual))
}
use ee_net::net::protocol;
use ee_net::net::relay_host::{self, virtual_address, RelayHost};
use ee_net::runtime::NetRuntime;
use ee_net_tcp::host::{Host, ANY};
use ee_net_tcp::plugin::{Connection, ProtocolError, Publication, Server, Status, Tcp};
use url::Url;

const OK: Status = Ok(());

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
fn until_ready<T>(
    event: &Event,
    what: &str,
    mut attempt: impl FnMut() -> Result<T, ProtocolError>,
) -> Result<T, ProtocolError> {
    let deadline = Instant::now() + WAIT;
    loop {
        let result = attempt();
        if !matches!(result, Err(ProtocolError::WouldBlock)) {
            return result;
        }
        let left = deadline.saturating_duration_since(Instant::now());
        assert!(!left.is_zero(), "timed out waiting for {what}");
        event.wait_timeout(left.as_millis().max(1) as u32);
        event.reset();
    }
}

/// One game datagram at the host: (client index, bytes).
fn host_receive(tcp: &Tcp<RelayHost>, server: &Server, event: &Event) -> (u32, Vec<u8>) {
    let mut buffer = [0u8; 0x200];
    let deadline = Instant::now() + WAIT;
    loop {
        let result = until_ready(event, "a datagram at the host", || tcp.receive_from(server, &mut buffer));
        let (received, index) = result.expect("a datagram");
        // A packet from an unknown sender that is no connect request reads as OK with nothing.
        if received != 0 {
            return (index, buffer[..received].to_vec());
        }
        assert!(Instant::now() < deadline, "only empty reads at the host");
    }
}

/// One game datagram at a client.
fn client_receive(tcp: &Tcp<RelayHost>, connection: &Connection, event: &Event) -> Vec<u8> {
    let mut buffer = [0u8; 0x200];
    let result = until_ready(event, "a datagram at a client", || tcp.receive(connection, &mut buffer));
    buffer[..result.expect("a datagram")].to_vec()
}

#[test]
fn a_host_and_two_clients_play_over_the_relay() {
    let rt = NetRuntime::new().expect("NetRuntime::new");
    let relay = Relay::start(&rt);
    let game = ids::new_id();
    let data_ev = event_new(true);
    let client_evs = [(); 2].map(|()| event_new(true));

    // The host publishes as the game does, with the duplicate check on (no broadcast on the relay: it finds nothing).
    let host = relay.plugin(&rt, &game, HOST_PEER);
    let server = host
        .publish(&Publication {
            name: b"EEService",
            address: b"TestHost",
            data_event: &data_ev,
            allow_duplicates: false,
            announce: false,
            adapter: 0,
        })
        .expect("a published server");
    assert_eq!(host.get_local_address(0), b"10.88.0.1");

    // Two clients connect their datagram game sockets to whatever address the lobby showed.
    let clients = [relay.plugin(&rt, &game, 1), relay.plugin(&rt, &game, 2)];
    let connections: Vec<Connection> = clients
        .iter()
        .zip(&client_evs)
        .map(|(tcp, event)| {
            let connection = tcp.connect(b"203.0.113.7", b"", b"", event, 0).expect("a connection");
            assert_eq!(connection.address, SocketAddrV4::new(virtual_address(HOST_PEER), 33334));
            connection
        })
        .collect();

    // Each registers with its connect request (byte 1 = 0x22): slot i is client i + 1.
    for (i, (tcp, connection)) in clients.iter().zip(&connections).enumerate() {
        let mut hello = vec![0, 0x22, i as u8, 1, 2, 3];
        assert_eq!(tcp.send(connection, &mut hello), OK);
        let (index, bytes) = host_receive(&host, &server, &data_ev);
        assert_eq!((index, bytes.len()), (i as u32, 6));
        assert_eq!(bytes[1..3], [0x22, i as u8]);
    }
    assert_eq!(host.get_client_address(&server, 1), Ok(b"10.88.0.3".to_vec()));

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
        let (index, bytes) = host_receive(&host, &server, &data_ev);
        assert_eq!(bytes[1..3], [0x40, index as u8]);
        assert_eq!(bytes[3], next_round[index as usize], "client {index}'s datagrams in order");
        next_round[index as usize] += 1;
    }
    for (slot, (tcp, connection)) in clients.iter().zip(&connections).enumerate() {
        for round in 0..20u8 {
            let bytes = client_receive(tcp, connection, &client_evs[slot]);
            assert_eq!(bytes[1..], [0x41, slot as u8, round]);
        }
        let mut buffer = [0u8; 16];
        assert_eq!(tcp.receive(connection, &mut buffer), Err(ProtocolError::WouldBlock));
    }

    // Client 2 leaves mid-game; client 1 plays on.
    let [one, two] = clients;
    drop(two);
    // Datagrams to a client that left go nowhere, as with UDP.
    assert_eq!(host.send_to(&server, 1, &mut [0, 0x41, 9, 9]), OK);

    let mut up = vec![0, 0x40, 0, 99];
    assert_eq!(one.send(&connections[0], &mut up), OK);
    let (index, bytes) = host_receive(&host, &server, &data_ev);
    assert_eq!((index, &bytes[1..]), (0, &[0x40, 0, 99][..]));
    let mut down = vec![0, 0x41, 0, 99];
    assert_eq!(host.send_to(&server, 0, &mut down), OK);
    assert_eq!(client_receive(&one, &connections[0], &client_evs[0])[1..], [0x41, 0, 99]);
    assert_eq!(host.close_server(&server), OK);
}

#[test]
fn a_datagram_sent_early_waits_for_the_host_and_its_game() {
    let rt = NetRuntime::new().expect("NetRuntime::new");
    let relay = Relay::start(&rt);
    let game = ids::new_id();
    let client =
        RelayHost::open(&rt.net_handle(), &relay.launch(&game, 1), RelayOptions::default()).expect("the relay opens");
    // Datagrams sent before the host is there wait for it.
    let game_socket = client.open().expect("a socket");
    assert_eq!(client.bind(game_socket, ANY), Ok(()));
    let host_game = SocketAddrV4::new(virtual_address(HOST_PEER), 33334);
    assert_eq!(client.send_to(game_socket, b"early", host_game), Ok(5));

    let launch = relay.launch(&game, HOST_PEER);
    let handle = rt.net_handle();
    let opener = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(300));
        RelayHost::open(&handle, &launch, RelayOptions::default()).expect("the host's relay opens")
    });
    let host = opener.join().expect("the opener");

    // The host's session is not made yet: the datagram waits for its game socket.
    std::thread::sleep(Duration::from_millis(100));
    let mut buffer = [0u8; 16];
    let host_socket = host.open().expect("a socket");
    assert_eq!(host.bind(host_socket, SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, 33334)), Ok(()));
    assert_eq!(host.select_event(host_socket, &event_new(true)), Ok(()));
    let deadline = Instant::now() + WAIT;
    let (n, from) = loop {
        if let Ok(read @ (1.., _)) = host.recv_from(host_socket, &mut buffer) {
            break read;
        }
        assert!(Instant::now() < deadline, "no datagram at the host");
        std::thread::sleep(Duration::from_millis(10));
    };
    assert_eq!(&buffer[..n], b"early");
    assert_eq!(from, SocketAddrV4::new(virtual_address(1), 33334));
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
    let host_socket = host.open().expect("a socket");
    assert_eq!(host.bind(host_socket, SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, 33334)), Ok(()));
    // an event: the socket does not block (the game's server reads it so)
    let event = event_new(true);
    assert_eq!(host.select_event(host_socket, &event), Ok(()));

    let game_socket = client.open().expect("a socket");
    assert_eq!(client.bind(game_socket, ANY), Ok(()));
    let host_game = SocketAddrV4::new(virtual_address(HOST_PEER), 33334);
    assert_eq!(client.send_to(game_socket, b"request", host_game), Ok(7));

    // made, but holding: the request waits (the game's own connection request goes first)
    let mut buffer = [0u8; 16];
    let until = Instant::now() + Duration::from_millis(300);
    while Instant::now() < until {
        assert!(!matches!(host.recv_from(host_socket, &mut buffer), Ok((1.., _))), "a held frame was read");
        std::thread::sleep(Duration::from_millis(10));
    }
    host.admit_peers();
    let deadline = Instant::now() + WAIT;
    let (n, from) = loop {
        if let Ok(read @ (1.., _)) = host.recv_from(host_socket, &mut buffer) {
            break read;
        }
        assert!(Instant::now() < deadline, "no datagram at the host after the admission");
        std::thread::sleep(Duration::from_millis(10));
    };
    assert_eq!(&buffer[..n], b"request");
    assert_eq!(from, SocketAddrV4::new(virtual_address(1), 33334));
}

#[test]
fn an_open_relay_serves_a_session_only_once_it_is_installed() {
    let rt = NetRuntime::new().expect("NetRuntime::new");
    let relay = Relay::start(&rt);
    protocol::initialize(rt.net_handle()).expect("the protocol starts");
    let protocol = protocol::current().expect("the protocol");
    let open = || {
        relay_host::open(protocol.runtime(), &relay.launch(&ids::new_id(), HOST_PEER), RelayOptions::default())
            .expect("the relay opens")
    };
    let lan = protocol.begin_session();
    // the launch was given up while its relay opened: the next game plays over the LAN's sockets
    drop(open());
    assert!(Arc::ptr_eq(&lan, &protocol.begin_session()));
    open().install(&protocol);
    let over_relay = protocol.begin_session();
    assert!(!Arc::ptr_eq(&lan, &over_relay));
    assert_eq!(over_relay.get_local_address(0), b"10.88.0.1");
    drop((over_relay, protocol));
    protocol::shutdown();
}

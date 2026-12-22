//! The plug-in over a scripted fake network: every entry point, its result codes and its error paths.

use std::collections::VecDeque;
use std::net::{Ipv4Addr, SocketAddrV4};
use std::sync::{Arc, Mutex};

use crate::cipher::Cipher;
use crate::host::*;
use crate::plugin::*;

const OK: Status = Ok(());
const TAKEN: Status = Err(ProtocolError::Taken);
/// What a call told to fail answers when the test names no error.
const FAILED: Status = Err(ProtocolError::Socket(SocketError::ConnectionReset));
const BAD_INDEX: Status = Err(ProtocolError::BadIndex);
const WOULD_BLOCK: Status = Err(ProtocolError::WouldBlock);
const UNAVAILABLE: Status = Err(ProtocolError::Unavailable);
const INDEX_RANGE: Status = Err(ProtocolError::IndexRange);
const BAD_XFER: Status = Err(ProtocolError::BadTransfer);

#[derive(Default)]
struct State {
    next_socket: isize,
    open_fails: u32,
    closed: Vec<Sock>,
    close_fails: Vec<Sock>,
    bind_ok: Option<bool>,
    listen_ok: Option<bool>,
    connect_ok: Option<bool>,
    non_blocking_ok: Option<bool>,
    broadcast_ok: Option<bool>,
    startup_ok: Option<bool>,
    cleanup_ok: Option<bool>,
    last_error: Option<SocketError>,
    accepts: VecDeque<(Sock, SocketAddrV4)>,
    recvs: VecDeque<i32>,
    recv_from: VecDeque<(i32, Vec<u8>, SocketAddrV4)>,
    peek_result: i32,
    send_limit: Option<i32>,
    send_to_result: Option<i32>,
    sent: Vec<Vec<u8>>,
    sent_to: Vec<(Vec<u8>, SocketAddrV4)>,
    connects: Vec<SocketAddrV4>,
    binds: Vec<SocketAddrV4>,
    events: Vec<(Sock, u32)>,
    resolve: Vec<u32>,
    reverse_ok: bool,
    parse: Option<u32>,
    host_name_ok: Option<bool>,
    adapters: Vec<Adapter>,
    time: u32,
    sleeps: u32,
    get_name_port: u16,
    port_offset: i32,
}

/// A socket call that failed with `error`.
fn native(error: SocketError) -> Status {
    Err(ProtocolError::Socket(error))
}

impl State {
    /// The error of a call told to fail.
    fn error(&self) -> SocketError {
        self.last_error.unwrap_or(SocketError::ConnectionReset)
    }
    /// A call that succeeds unless `ok` says not.
    fn answer(&self, ok: impl Fn(&Self) -> Option<bool>) -> SocketResult {
        if ok(self).unwrap_or(true) {
            Ok(())
        } else {
            Err(self.error())
        }
    }
    /// A scripted count: a negative one is a failure.
    fn scripted(&self, count: i32) -> Result<usize, SocketError> {
        usize::try_from(count).map_err(|_| self.error())
    }
}

#[derive(Default)]
struct Mock(Mutex<State>);

impl Host for Mock {
    fn startup(&self) -> SocketResult {
        self.0.lock().unwrap().answer(|s| s.startup_ok)
    }
    fn cleanup(&self) -> SocketResult {
        self.0.lock().unwrap().answer(|s| s.cleanup_ok)
    }
    fn open(&self, _kind: SocketKind) -> SocketResult<Sock> {
        let mut s = self.0.lock().unwrap();
        if s.open_fails > 0 {
            s.open_fails -= 1;
            return Err(s.error());
        }
        s.next_socket += 1;
        Ok(s.next_socket)
    }
    fn close(&self, socket: Sock) -> SocketResult {
        let mut s = self.0.lock().unwrap();
        s.closed.push(socket);
        if s.close_fails.contains(&socket) {
            return Err(s.error());
        }
        Ok(())
    }
    fn bind(&self, _socket: Sock, address: SocketAddrV4) -> SocketResult {
        let mut s = self.0.lock().unwrap();
        s.binds.push(address);
        s.answer(|s| s.bind_ok)
    }
    fn listen(&self, _socket: Sock, backlog: i32) -> SocketResult {
        assert_eq!(backlog, MAX_BACKLOG);
        self.0.lock().unwrap().answer(|s| s.listen_ok)
    }
    fn accept(&self, _socket: Sock) -> SocketResult<(Sock, SocketAddrV4)> {
        let mut s = self.0.lock().unwrap();
        s.accepts.pop_front().ok_or(s.last_error.unwrap_or(SocketError::WouldBlock))
    }
    fn connect(&self, _socket: Sock, address: SocketAddrV4) -> SocketResult {
        let mut s = self.0.lock().unwrap();
        s.connects.push(address);
        s.answer(|s| s.connect_ok)
    }
    fn local_address(&self, _socket: Sock) -> SocketResult<SocketAddrV4> {
        let mut s = self.0.lock().unwrap();
        s.get_name_port += 1;
        Ok(SocketAddrV4::new(Ipv4Addr::LOCALHOST, s.get_name_port))
    }
    fn set_non_blocking(&self, _socket: Sock, _non_blocking: bool) -> SocketResult {
        self.0.lock().unwrap().answer(|s| s.non_blocking_ok)
    }
    fn set_broadcast(&self, _socket: Sock, _broadcast: bool) -> SocketResult {
        self.0.lock().unwrap().answer(|s| s.broadcast_ok)
    }
    fn send(&self, _socket: Sock, data: &[u8]) -> SocketResult<usize> {
        let mut s = self.0.lock().unwrap();
        let limit = s.send_limit.unwrap_or(data.len() as i32);
        let n = s.scripted(limit)?.min(data.len());
        s.sent.push(data[..n].to_vec());
        Ok(n)
    }
    fn recv(&self, _socket: Sock, data: &mut [u8]) -> SocketResult<usize> {
        let mut s = self.0.lock().unwrap();
        let result = s.recvs.pop_front().unwrap_or(-1);
        let n = s.scripted(result)?;
        data[..n].fill(0xab);
        Ok(n)
    }
    fn peek(&self, _socket: Sock, _data: &mut [u8]) -> SocketResult<usize> {
        let s = self.0.lock().unwrap();
        s.scripted(s.peek_result)
    }
    fn send_to(&self, _socket: Sock, data: &[u8], to: SocketAddrV4) -> SocketResult<usize> {
        let mut s = self.0.lock().unwrap();
        s.sent_to.push((data.to_vec(), to));
        s.scripted(s.send_to_result.unwrap_or(data.len() as i32))
    }
    fn recv_from(&self, _socket: Sock, data: &mut [u8]) -> SocketResult<(usize, SocketAddrV4)> {
        let mut s = self.0.lock().unwrap();
        match s.recv_from.pop_front() {
            Some((result, bytes, address)) => {
                data[..bytes.len()].copy_from_slice(&bytes);
                Ok((s.scripted(result)?, address))
            }
            None => {
                s.last_error = Some(SocketError::WouldBlock);
                Err(SocketError::WouldBlock)
            }
        }
    }
    fn select_event(&self, socket: Sock, _event: &Event, mask: u32) -> SocketResult {
        self.0.lock().unwrap().events.push((socket, mask));
        Ok(())
    }
    fn host_name(&self) -> Option<Vec<u8>> {
        self.0.lock().unwrap().host_name_ok.unwrap_or(true).then(|| b"host".to_vec())
    }
    fn resolve_ipv4(&self, _name: &[u8]) -> Vec<Ipv4Addr> {
        self.0.lock().unwrap().resolve.iter().copied().map(ip).collect()
    }
    fn reverse_lookup(&self, _address: Ipv4Addr) -> Option<Vec<u8>> {
        self.0.lock().unwrap().reverse_ok.then(|| b"name".to_vec())
    }
    fn parse_ipv4(&self, _text: &[u8]) -> Option<Ipv4Addr> {
        self.0.lock().unwrap().parse.map(ip)
    }
    fn adapters(&self, max: u32) -> Vec<Adapter> {
        let s = self.0.lock().unwrap();
        s.adapters.iter().take(max as usize).cloned().collect()
    }
    fn sleep_ms(&self, _milliseconds: u32) {
        self.0.lock().unwrap().sleeps += 1;
    }
    fn time_ms(&self) -> u32 {
        let mut s = self.0.lock().unwrap();
        s.time += 10;
        s.time
    }
    fn port_offset(&self) -> i32 {
        self.0.lock().unwrap().port_offset
    }
}

fn ip(address: u32) -> Ipv4Addr {
    Ipv4Addr::from(address)
}

fn sa(port: u16, address: u32) -> SocketAddrV4 {
    SocketAddrV4::new(ip(address), port)
}

fn fresh() -> Arc<Tcp<Mock>> {
    Arc::new(Tcp::new(Mock::default()))
}

fn activated() -> Arc<Tcp<Mock>> {
    let tcp = fresh();
    assert_eq!(tcp.activate(), OK);
    tcp
}

fn stream_connection(socket: Sock) -> Connection {
    Connection { socket, address: ANY, kind: SocketKind::Stream }
}

fn datagram_connection(socket: Sock, address: SocketAddrV4) -> Connection {
    Connection { socket, address, kind: SocketKind::Datagram }
}

fn empty_server() -> Server {
    Server::new(b"game", b"addr", false, true)
}

/// The socket of a client's transfer connection.
fn transfer(server: &Server, index: u32) -> Option<Sock> {
    server.client(index).and_then(|client| client.transfer).map(|c| c.socket)
}

/// A server with one client, its transfer connection on `socket`.
fn server_with_transfer(tcp: &Tcp<Mock>, socket: Sock) -> Server {
    let server = empty_server();
    server.add_client(sa(1000, 0x0a0b0c0d)).unwrap();
    *tcp.listen_socket().lock() = Some(3);
    tcp.host.0.lock().unwrap().accepts.push_back((socket, sa(5, 0x0a0b0c0d)));
    tcp.accept_for_xfer(&server).unwrap();
    server
}

/// A game to publish, its events ones no one waits for.
fn publish(
    tcp: &Tcp<Mock>,
    (name, address): (&[u8], &[u8]),
    (listening, xfer): (bool, bool),
    allow_duplicates: bool,
    announce: bool,
) -> Result<Server, ProtocolError> {
    let event = null_event();
    tcp.publish(&Publication {
        name,
        address,
        listening,
        xfer,
        data_event: &event,
        listen_event: &event,
        accept_event: &event,
        allow_duplicates,
        announce,
        adapter: 0,
    })
}

fn pack_datagram(tcp: &Tcp<Mock>, key: u8, plain: &[u8]) -> Vec<u8> {
    let mut packet = plain.to_vec();
    packet[0] = key;
    let mut body = packet[1..].to_vec();
    tcp_cipher_apply(tcp, &mut body, key);
    packet[1..].copy_from_slice(&body);
    packet
}

fn tcp_cipher_apply(_tcp: &Tcp<Mock>, data: &mut [u8], key: u8) {
    // a fresh cipher with the same fixed-seed key buffer as the plug-in's
    let mut cipher = Cipher::new();
    cipher.fill_key_buffer();
    cipher.apply(data, key);
}

/// An event no one waits for.
fn null_event() -> Event {
    Arc::new(ee_base::ts::Event::new(true))
}

// ---- activate / deactivate

#[test]
fn activate_starts_up_and_fills_the_cipher() {
    let tcp = fresh();
    assert_eq!(tcp.activate(), OK);
    assert!(tcp.is_valid());
    assert!(tcp.key_buffer_filled());
    assert_eq!(tcp.host.0.lock().unwrap().closed, vec![1], "the probe socket is closed");
}

#[test]
fn activate_fails_when_startup_or_the_probe_fails() {
    let tcp = fresh();
    tcp.host.0.lock().unwrap().startup_ok = Some(false);
    tcp.host.0.lock().unwrap().last_error = Some(SocketError::Unsupported);
    assert_eq!(tcp.activate(), native(SocketError::Unsupported));
    assert!(!tcp.is_valid());

    let tcp = fresh();
    tcp.host.0.lock().unwrap().open_fails = 1;
    assert_eq!(tcp.activate(), UNAVAILABLE);
    assert!(!tcp.is_valid());
}

#[test]
fn deactivate_clears_the_cipher() {
    let tcp = activated();
    assert_eq!(tcp.deactivate(), OK);
    assert!(!tcp.is_valid());
    assert!(!tcp.key_buffer_filled());
}

#[test]
fn deactivate_failure_is_recorded() {
    let tcp = activated();
    tcp.host.0.lock().unwrap().cleanup_ok = Some(false);
    tcp.host.0.lock().unwrap().last_error = Some(SocketError::AccessDenied);
    assert_eq!(tcp.deactivate(), native(SocketError::AccessDenied));
    assert!(tcp.is_valid());
}

// ---- connect

#[test]
fn connect_datagram_by_dns() {
    let tcp = activated();
    tcp.host.0.lock().unwrap().resolve = vec![0x0a00_0001];
    let c = tcp.connect(b"srv", b"h", b"a", SocketKind::Datagram, &null_event(), 0).unwrap();
    assert_eq!(c.kind, SocketKind::Datagram);
    assert_eq!(*c.address.ip(), ip(0x0a00_0001));
    assert_eq!(c.address.port(), 33334);
    let s = tcp.host.0.lock().unwrap();
    assert_eq!(s.events, vec![(c.socket, EVENT_READ)]);
    assert_eq!(s.binds, vec![ANY]);
    assert!(s.connects.is_empty());
}

#[test]
fn connect_stream_failure_closes_the_socket() {
    let tcp = activated();
    {
        let mut s = tcp.host.0.lock().unwrap();
        s.resolve = vec![1];
        s.connect_ok = Some(false);
        s.last_error = Some(SocketError::ConnectionRefused);
    }
    assert_eq!(
        tcp.connect(b"srv", b"h", b"a", SocketKind::Stream, &null_event(), 0).map(drop),
        native(SocketError::ConnectionRefused)
    );
}

#[test]
fn connect_falls_back_to_a_dotted_address_and_reverse_lookup() {
    let tcp = activated();
    {
        let mut s = tcp.host.0.lock().unwrap();
        s.parse = Some(0x0200_0002);
        s.reverse_ok = true;
    }
    let c = tcp.connect(b"1.2.3.4", b"h", b"a", SocketKind::Datagram, &null_event(), 0).unwrap();
    assert_eq!(*c.address.ip(), ip(0x0200_0002));
}

#[test]
fn connect_unknown_name_is_unavailable_and_closes_the_socket() {
    let tcp = activated();
    tcp.host.0.lock().unwrap().parse = None;
    let before = tcp.host.0.lock().unwrap().closed.len();
    assert_eq!(tcp.connect(b"nowhere", b"h", b"a", SocketKind::Datagram, &null_event(), 0).map(drop), UNAVAILABLE);
    assert_eq!(tcp.host.0.lock().unwrap().closed.len(), before + 1);
}

#[test]
fn connect_uses_a_detected_game_when_the_list_is_not_empty() {
    let tcp = activated();
    tcp.set_detected(vec![DetectedGame {
        name: b"n".to_vec(),
        host: b"h".to_vec(),
        address: b"a".to_vec(),
        datagram_address: sa(1, 0x07),
        stream_address: sa(2, 0x08),
    }]);
    let c = tcp.connect(b"n", b"h", b"a", SocketKind::Datagram, &null_event(), 0).unwrap();
    assert_eq!(*c.address.ip(), ip(0x07));
    assert_eq!(c.address.port(), 33334, "the port is overwritten with the game's");
    let c = tcp.connect(b"n", b"h", b"a", SocketKind::Stream, &null_event(), 0).unwrap();
    assert_eq!(*c.address.ip(), ip(0x08));
    assert_eq!(tcp.connect(b"x", b"h", b"a", SocketKind::Datagram, &null_event(), 0).map(drop), BAD_INDEX);
}

#[test]
fn connect_bind_failure_closes() {
    let tcp = activated();
    {
        let mut s = tcp.host.0.lock().unwrap();
        s.resolve = vec![1];
        s.bind_ok = Some(false);
        s.last_error = Some(SocketError::AddressInUse);
    }
    assert_eq!(
        tcp.connect(b"srv", b"h", b"a", SocketKind::Datagram, &null_event(), 0).map(drop),
        native(SocketError::AddressInUse)
    );
}

// ---- send/receive and the cipher

#[test]
fn a_datagram_round_trips_through_the_cipher() {
    let tcp = activated();
    let peer = sa(33334, 0x0100_007f);
    let c = datagram_connection(5, peer);
    let mut packet = vec![0u8; 50];
    packet[1..].copy_from_slice(&[7u8; 49]);
    let plain = packet.clone();
    assert_eq!(tcp.send(&c, &mut packet), OK);
    let sent = tcp.host.0.lock().unwrap().sent_to[0].clone();
    assert_eq!(sent.1, peer);
    assert_ne!(sent.0[1..], plain[1..], "the body is enciphered");
    assert_ne!(sent.0[0], 0, "the key byte is 1..=255");

    // the deliver side: decipher through receive
    tcp.host.0.lock().unwrap().recv_from.push_back((sent.0.len() as i32, sent.0.clone(), peer));
    let mut buffer = vec![0u8; 100];
    assert_eq!(tcp.receive(&c, &mut buffer), Ok(50));
    assert_eq!(buffer[1..50], plain[1..]);
}

#[test]
fn receive_skips_other_senders_and_drops_discovery_packets() {
    let tcp = activated();
    let peer = sa(1, 2);
    let other = sa(9, 9);
    let c = datagram_connection(5, peer);
    let discovery = pack_datagram(&tcp, 3, &{
        let mut p = vec![0u8; 0x88];
        p[1] = 0x16;
        p
    });
    let wrong = pack_datagram(&tcp, 3, &[0u8; 40]);
    let good = pack_datagram(&tcp, 4, &[0u8; 30]);
    {
        let mut s = tcp.host.0.lock().unwrap();
        s.recv_from.push_back((0x88, discovery, peer));
        s.recv_from.push_back((40, wrong, other));
        s.recv_from.push_back((30, good, peer));
    }
    let mut buffer = vec![0u8; 200];
    assert_eq!(tcp.receive(&c, &mut buffer), Ok(30));
}

#[test]
fn receive_datagram_would_block_and_errors() {
    let tcp = activated();
    let c = datagram_connection(5, ANY);
    let mut buffer = vec![0u8; 8];
    // the queue is empty: would block
    assert_eq!(tcp.receive(&c, &mut buffer), Err(ProtocolError::WouldBlock));
    {
        let mut s = tcp.host.0.lock().unwrap();
        s.recv_from.push_back((-1, vec![], ANY));
        s.last_error = Some(SocketError::ConnectionReset);
    }
    assert_eq!(tcp.receive(&c, &mut buffer), Err(ProtocolError::Socket(SocketError::ConnectionReset)));
    tcp.host.0.lock().unwrap().recv_from.push_back((0, vec![], ANY));
    assert_eq!(tcp.receive(&c, &mut buffer), Err(ProtocolError::Unavailable));
}

#[test]
fn stream_receive_codes() {
    let tcp = activated();
    let c = stream_connection(5);
    let mut buffer = vec![0u8; 8];
    tcp.host.0.lock().unwrap().recvs.push_back(4);
    assert_eq!(tcp.receive(&c, &mut buffer), Ok(4));
    tcp.host.0.lock().unwrap().recvs.push_back(0);
    assert_eq!(tcp.receive(&c, &mut buffer), Err(ProtocolError::Unavailable));
    {
        let mut s = tcp.host.0.lock().unwrap();
        s.recvs.push_back(-1);
        s.last_error = Some(SocketError::WouldBlock);
    }
    assert_eq!(tcp.receive(&c, &mut buffer), Err(ProtocolError::WouldBlock));
    {
        let mut s = tcp.host.0.lock().unwrap();
        s.recvs.push_back(-1);
        s.last_error = Some(SocketError::NotConnected);
    }
    assert_eq!(tcp.receive(&c, &mut buffer), Err(ProtocolError::Socket(SocketError::NotConnected)));
}

#[test]
fn stream_send_writes_everything_and_reports_errors() {
    let tcp = activated();
    let c = stream_connection(5);
    tcp.host.0.lock().unwrap().send_limit = Some(3);
    let mut data = [1u8; 7];
    assert_eq!(tcp.send(&c, &mut data), OK);
    assert_eq!(tcp.host.0.lock().unwrap().sent.iter().map(Vec::len).sum::<usize>(), 7);
    tcp.host.0.lock().unwrap().send_limit = Some(-1);
    tcp.host.0.lock().unwrap().last_error = Some(SocketError::AccessDenied);
    assert_eq!(tcp.send(&c, &mut [1u8; 3]), native(SocketError::AccessDenied));
}

#[test]
fn datagram_send_short_and_failed() {
    let tcp = activated();
    let c = datagram_connection(5, ANY);
    tcp.host.0.lock().unwrap().send_to_result = Some(2);
    assert_eq!(tcp.send(&c, &mut [0u8; 8]), UNAVAILABLE);
    tcp.host.0.lock().unwrap().send_to_result = Some(-1);
    assert_eq!(tcp.send(&c, &mut [0u8; 8]), native(SocketError::ConnectionReset));
}

// ---- accept and xfer connections

#[test]
fn accept_codes() {
    let tcp = activated();
    let mut server = empty_server();
    assert_eq!(tcp.accept(&server).map(drop), UNAVAILABLE, "not listening");
    server.stream = Some(1);
    tcp.host.0.lock().unwrap().last_error = Some(SocketError::WouldBlock);
    assert_eq!(tcp.accept(&server).map(drop), WOULD_BLOCK);
    tcp.host.0.lock().unwrap().last_error = Some(SocketError::NotASocket);
    assert_eq!(tcp.accept(&server).map(drop), native(SocketError::NotASocket));
    tcp.host.0.lock().unwrap().accepts.push_back((42, ANY));
    let c = tcp.accept(&server).unwrap();
    assert_eq!((c.socket, c.kind), (42, SocketKind::Stream));
}

#[test]
fn accept_for_xfer_after_a_reset_binds_the_client_slot_again() {
    let tcp = activated();
    *tcp.listen_socket().lock() = Some(3);
    let server = empty_server();
    server.add_client(sa(1000, 0x0a0b0c0d)).unwrap();
    server.add_client(sa(1001, 0x0a0b0c0e)).unwrap();
    for (client, address) in [(0, 0x0a0b0c0d), (1, 0x0a0b0c0e)] {
        tcp.host.0.lock().unwrap().accepts.push_back((7, sa(5, address)));
        assert_eq!(tcp.accept_for_xfer(&server).map(drop), OK);
        assert_eq!(transfer(&server, client), Some(7));
    }
    server.reset_xfer();
    assert_eq!((transfer(&server, 0), transfer(&server, 1)), (None, None));

    tcp.host.0.lock().unwrap().accepts.push_back((10, sa(6, 0x0a0b0c0e)));
    assert_eq!(tcp.accept_for_xfer(&server).map(drop), OK);
    assert_eq!((transfer(&server, 0), transfer(&server, 1)), (None, Some(10)));
    tcp.host.0.lock().unwrap().accepts.push_back((9, sa(5, 0x0a0b0c0d)));
    assert_eq!(tcp.accept_for_xfer(&server).map(drop), OK);
    assert_eq!((transfer(&server, 0), transfer(&server, 1)), (Some(9), Some(10)));
}

#[test]
fn accept_for_xfer_matches_the_client_and_binds_its_slot() {
    let tcp = activated();
    *tcp.listen_socket().lock() = Some(3);
    let server = empty_server();
    server.add_client(sa(1000, 0x0a0b0c0d)).unwrap();

    // an unknown sender: closed, 13
    tcp.host.0.lock().unwrap().accepts.push_back((8, sa(1, 0x99)));
    assert_eq!(tcp.accept_for_xfer(&server).map(drop), BAD_XFER);
    assert!(tcp.host.0.lock().unwrap().closed.contains(&8));
    assert_eq!(transfer(&server, 0), None);

    // a known client (the port is not compared)
    tcp.host.0.lock().unwrap().accepts.push_back((9, sa(5, 0x0a0b0c0d)));
    assert_eq!(tcp.accept_for_xfer(&server).unwrap().socket, 9);
    assert_eq!(transfer(&server, 0), Some(9));

    tcp.host.0.lock().unwrap().last_error = Some(SocketError::WouldBlock);
    assert_eq!(tcp.accept_for_xfer(&server).map(drop), WOULD_BLOCK);
}

#[test]
fn connect_for_xfer_keeps_only_a_socket_that_connected() {
    let tcp = activated();
    let host = datagram_connection(1, sa(5, 0x7f00_0001));
    let c = tcp.connect_for_xfer(&host, &null_event()).unwrap();
    assert_eq!(c.kind, SocketKind::Stream);
    assert_eq!(*c.address.ip(), ip(0x7f00_0001));
    assert_eq!(c.address.port(), 33335);
    let s = tcp.host.0.lock().unwrap();
    assert_eq!(s.connects[0].port(), 33335);
    assert_eq!(s.events[0], (c.socket, EVENT_READ));
    drop(s);

    tcp.host.0.lock().unwrap().connect_ok = Some(false);
    tcp.host.0.lock().unwrap().last_error = Some(SocketError::Unsupported);
    assert_eq!(tcp.connect_for_xfer(&host, &null_event()).map(drop), native(SocketError::Unsupported));
    let s = tcp.host.0.lock().unwrap();
    assert_eq!(s.closed, [1, 3], "the start's probe and the socket that did not connect");
}

// ---- publish

#[test]
fn publish_creates_its_sockets_and_the_shared_listen_socket() {
    let tcp = activated();
    let result = publish(&tcp, (b"name", b"address"), (true, true), true, true);
    let server = result.unwrap();
    assert!(server.stream.is_some() && server.datagram.is_some());
    assert_eq!(server.name, b"name");
    assert_eq!(server.address, b"address");
    assert!(server.allows_new_connections(), "the datagram socket allows new connections");
    let listener = tcp.listen_socket().lock().expect("the transfer listener");
    let s = tcp.host.0.lock().unwrap();
    // the game port goes to the first socket, the bound port to the second
    assert_eq!(s.binds[0].port(), 33334);
    assert_eq!(s.binds[1].port(), 1, "the port local_address reported");
    assert_eq!(s.binds[2].port(), 33335);
    // the listen socket has both events
    assert!(s.events.contains(&(listener, EVENT_READ)));
    assert!(s.events.contains(&(listener, EVENT_ACCEPT)));
}

#[test]
fn publish_with_any_port_binds_port_0_and_an_offset_moves_both_ports() {
    for (offset, game, xfer) in [(ANY_PORT, 0, 0), (2000, 35334, 35335)] {
        let tcp = activated();
        tcp.host.0.lock().unwrap().port_offset = offset;
        let result = publish(&tcp, (b"name", b"address"), (false, true), true, true);
        assert_eq!(result.map(drop), OK);
        let s = tcp.host.0.lock().unwrap();
        // the datagram socket on the game port, the shared listen socket on the transfer port
        assert_eq!(s.binds[0].port(), game, "offset {offset}");
        assert_eq!(s.binds[1].port(), xfer, "offset {offset}");
    }
}

#[test]
fn publish_refuses_a_game_already_announced_at_that_address() {
    let tcp = activated();
    let ann = {
        let mut p = vec![0u8; 0x88];
        p[1] = 0x16;
        p[0x43..0x43 + 4].copy_from_slice(b"addr");
        pack_datagram(&tcp, 9, &p)
    };
    tcp.host.0.lock().unwrap().recv_from.push_back((0x88, ann, sa(33334, 0x11)));
    let result = publish(&tcp, (b"name", b"addr"), (true, false), false, true);
    assert_eq!(result.map(drop), TAKEN);
}

#[test]
fn publish_allowing_duplicates_skips_the_search() {
    let tcp = activated();
    assert_eq!(publish(&tcp, (b"name", b"addr"), (true, false), true, false).map(drop), OK);
    assert!(tcp.host.0.lock().unwrap().sent_to.is_empty());
}

#[test]
fn publish_socket_failure_cleans_up() {
    let tcp = activated();
    tcp.host.0.lock().unwrap().non_blocking_ok = Some(false);
    tcp.host.0.lock().unwrap().last_error = Some(SocketError::AddressInUse);
    let closed = tcp.host.0.lock().unwrap().closed.len();
    assert_eq!(publish(&tcp, (b"n", b"a"), (true, false), true, false).map(drop), native(SocketError::AddressInUse));
    // (the restart's probe, then the socket)
    assert_eq!(tcp.host.0.lock().unwrap().closed.len(), closed + 2);
}

#[test]
fn publish_fails_without_its_transfer_listener() {
    let tcp = activated();
    tcp.host.0.lock().unwrap().listen_ok = Some(false);
    assert_eq!(publish(&tcp, (b"n", b"a"), (false, true), true, false).map(drop), FAILED);
    let state = tcp.host.0.lock().unwrap();
    // (1 and 2 are the probes of the start and of the restart)
    assert_eq!(state.closed, [1, 2, 4, 3], "the listener and the datagram socket: neither keeps its port");
    drop(state);
    assert_eq!(*tcp.listen_socket().lock(), None);
}

// ---- server datagrams

#[test]
fn receive_from_registers_a_joining_client() {
    let tcp = activated();
    let mut server = empty_server();
    server.datagram = Some(3);
    let from = sa(4444, 0x0102_0304);
    let packet = {
        let mut p = vec![0u8; 20];
        p[1] = 0x22;
        p
    };
    let ciphered = pack_datagram(&tcp, 5, &packet);
    tcp.host.0.lock().unwrap().recv_from.push_back((20, ciphered.clone(), from));
    let mut buffer = vec![0u8; 50];
    assert_eq!(tcp.receive_from(&server, &mut buffer), Ok((20, 0)));
    assert_eq!(server.client(0).map(|c| (c.address, c.transfer.is_none())), Some((from, true)));
    assert_eq!(server.client_count(), 1);

    // the known client's next packet is routed to it
    tcp.host.0.lock().unwrap().recv_from.push_back((20, ciphered, from));
    assert_eq!(tcp.receive_from(&server, &mut buffer), Ok((20, 0)));
    assert_eq!(server.client_count(), 1);
}

#[test]
fn receive_from_refused_join_zeroes_its_outputs() {
    let tcp = activated();
    let mut server = empty_server();
    server.datagram = Some(3);
    server.allow_new_connections(false);
    let packet = {
        let mut p = vec![0u8; 20];
        p[1] = 0x37;
        p
    };
    let from = sa(1, 2);
    tcp.host.0.lock().unwrap().recv_from.push_back((20, pack_datagram(&tcp, 2, &packet), from));
    let mut buffer = vec![0u8; 50];
    assert_eq!(tcp.receive_from(&server, &mut buffer), Ok((0, 0)));
    assert_eq!(server.client_count(), 0);
}

/// Join packets from ever new addresses (one host can send them all) must not number a client 0xfe: that slot is the
/// server's own, and the engine would take the client's messages for the server's.
#[test]
fn receive_from_never_numbers_a_client_as_the_server() {
    let tcp = activated();
    let mut server = empty_server();
    server.datagram = Some(3);
    let mut join = vec![0u8; 20];
    join[1] = 0x22;
    let packet = pack_datagram(&tcp, 5, &join);
    let mut buffer = vec![0u8; 50];
    let mut receive = |from: SocketAddrV4| {
        tcp.host.0.lock().unwrap().recv_from.push_back((20, packet.clone(), from));
        tcp.receive_from(&server, &mut buffer).unwrap()
    };
    for client in 0..0xfe {
        assert_eq!(receive(sa(1000 + client as u16, 1)), (20, client));
    }
    // refused as a join is while new connections are not allowed
    assert_eq!(receive(sa(5000, 1)), (0, 0));
    assert_eq!(receive(sa(5001, 1)), (0, 0));
    // the clients it has still play
    assert_eq!(receive(sa(1253, 1)), (20, 0xfd));
    assert_eq!(server.client_count(), MAX_CLIENTS);
}

#[test]
fn receive_from_answers_a_query_with_an_announcement() {
    let tcp = activated();
    let mut server = empty_server();
    server.datagram = Some(3);
    let mut query = vec![0u8; 0x43];
    query[1] = 0x15;
    query[2..6].copy_from_slice(b"game");
    let from = sa(2222, 0x0505_0505);
    tcp.host.0.lock().unwrap().recv_from.push_back((0x43, pack_datagram(&tcp, 6, &query), from));
    let mut buffer = vec![0u8; 200];
    assert_eq!(tcp.receive_from(&server, &mut buffer), Err(ProtocolError::WouldBlock));
    let (packet, to) = tcp.host.0.lock().unwrap().sent_to[0].clone();
    assert_eq!(packet.len(), 0x88);
    assert_eq!(to.ip(), from.ip());
    assert_eq!(to.port(), 33334);
    let key = packet[0];
    let mut body = packet[1..].to_vec();
    tcp_cipher_apply(&tcp, &mut body, key);
    assert_eq!(body[0], 0x16);
    assert_eq!(&body[1..5], b"game");
    assert_eq!(&body[0x42..0x46], b"addr");
}

#[test]
fn receive_from_query_of_another_name_or_flags_is_not_answered() {
    let tcp = activated();
    let mut server = empty_server();
    server.datagram = Some(3);
    server.announce = false;
    let mut query = vec![0u8; 0x43];
    query[1] = 0x15;
    query[2..6].copy_from_slice(b"game");
    let from = sa(1, 2);
    tcp.host.0.lock().unwrap().recv_from.push_back((0x43, pack_datagram(&tcp, 6, &query), from));
    let mut buffer = vec![0u8; 200];
    assert_eq!(tcp.receive_from(&server, &mut buffer), Err(ProtocolError::WouldBlock));
    assert!(tcp.host.0.lock().unwrap().sent_to.is_empty());
}

#[test]
fn receive_from_unknown_sender_without_a_join_is_ignored() {
    let tcp = activated();
    let mut server = empty_server();
    server.datagram = Some(3);
    let from = sa(1, 2);
    tcp.host.0.lock().unwrap().recv_from.push_back((3, pack_datagram(&tcp, 1, &[0u8, 0x22, 9]), from));
    let mut buffer = vec![0u8; 50];
    // too short for a join packet
    assert_eq!(tcp.receive_from(&server, &mut buffer), Err(ProtocolError::WouldBlock));
    assert_eq!(server.client_count(), 0);
}

#[test]
fn receive_from_codes() {
    let tcp = activated();
    let mut server = empty_server();
    let mut buffer = vec![0u8; 8];
    assert_eq!(tcp.receive_from(&server, &mut buffer), Err(ProtocolError::Unavailable));
    server.datagram = Some(3);
    tcp.host.0.lock().unwrap().recv_from.push_back((0, vec![], ANY));
    assert_eq!(tcp.receive_from(&server, &mut buffer), Err(ProtocolError::Unavailable));
    assert_eq!(tcp.receive_from(&server, &mut buffer), Err(ProtocolError::WouldBlock));
}

#[test]
fn send_to_codes() {
    let tcp = activated();
    let mut server = empty_server();
    assert_eq!(tcp.send_to(&server, 0, &mut [0u8; 4]), UNAVAILABLE);
    server.datagram = Some(3);
    assert_eq!(tcp.send_to(&server, 0, &mut [0u8; 4]), INDEX_RANGE);
    server.add_client(sa(5, 6)).unwrap();
    assert_eq!(tcp.send_to(&server, 0, &mut [0u8; 4]), OK);
    tcp.host.0.lock().unwrap().send_to_result = Some(1);
    assert_eq!(tcp.send_to(&server, 0, &mut [0u8; 4]), UNAVAILABLE);
    tcp.host.0.lock().unwrap().send_to_result = Some(-1);
    assert_eq!(tcp.send_to(&server, 0, &mut [0u8; 4]), native(SocketError::ConnectionReset));
}

#[test]
fn xfer_send_to_retries_on_would_block() {
    let tcp = activated();
    let server = server_with_transfer(&tcp, 11);
    assert_eq!(tcp.xfer_send_to(&server, 5, b"x"), INDEX_RANGE);
    let data = vec![1u8; 9];
    tcp.host.0.lock().unwrap().send_limit = Some(4);
    assert_eq!(tcp.xfer_send_to(&server, 0, &data), OK);
    assert_eq!(tcp.host.0.lock().unwrap().sent.iter().map(Vec::len).sum::<usize>(), 9);
    server.reset_xfer();
    assert_eq!(tcp.xfer_send_to(&server, 0, &data), INDEX_RANGE, "no transfer connection");
}

#[test]
fn a_waiting_transfer_does_not_hold_up_an_accept() {
    let tcp = activated();
    let server = Arc::new(server_with_transfer(&tcp, 11));
    server.add_client(sa(1001, 0x0a0b_0c0e)).unwrap();
    {
        // The first client reads nothing: every send would block.
        let mut s = tcp.host.0.lock().unwrap();
        (s.send_limit, s.last_error) = (Some(-1), Some(SocketError::WouldBlock));
        s.accepts.push_back((12, sa(5, 0x0a0b_0c0e)));
    }
    let sending = std::thread::spawn({
        let (tcp, server) = (Arc::clone(&tcp), Arc::clone(&server));
        move || tcp.xfer_send_to(&server, 0, b"abc")
    });
    while tcp.host.0.lock().unwrap().sleeps == 0 {
        std::thread::yield_now();
    }
    let (accepted, answer) = std::sync::mpsc::channel();
    std::thread::spawn({
        let (tcp, server) = (Arc::clone(&tcp), Arc::clone(&server));
        move || accepted.send(tcp.accept_for_xfer(&server).map(|connection| connection.socket))
    });
    let answer = answer.recv_timeout(std::time::Duration::from_secs(10));
    tcp.host.0.lock().unwrap().send_limit = None;
    assert_eq!(sending.join().unwrap(), OK);
    assert_eq!(answer, Ok(Ok(12)), "the accept waited for the send");
}

#[test]
fn xfer_send_to_fails_on_an_error() {
    let tcp = activated();
    let server = server_with_transfer(&tcp, 11);
    {
        let mut s = tcp.host.0.lock().unwrap();
        s.send_limit = Some(-1);
        s.last_error = Some(SocketError::InvalidArgument);
    }
    assert_eq!(tcp.xfer_send_to(&server, 0, b"abc"), native(SocketError::InvalidArgument));
}

#[test]
fn reset_and_close_server_free_its_connections_once() {
    let tcp = activated();
    let mut server = server_with_transfer(&tcp, 23);
    (server.stream, server.datagram) = (Some(21), Some(22));
    server.reset_xfer();
    assert!(server.client_count() == 1 && transfer(&server, 0).is_none());
    assert_eq!(tcp.close_server(&server), OK);
    let s = tcp.host.0.lock().unwrap();
    assert!(s.closed.contains(&21) && s.closed.contains(&22) && !s.closed.contains(&23));
}

#[test]
fn close_server_closes_the_rest_when_a_close_fails() {
    let tcp = activated();
    *tcp.listen_socket().lock() = Some(23);
    let mut server = empty_server();
    (server.stream, server.datagram) = (Some(21), Some(22));
    {
        let mut s = tcp.host.0.lock().unwrap();
        s.close_fails.push(21);
        s.last_error = Some(SocketError::Interrupted);
    }
    assert_eq!(tcp.close_server(&server), native(SocketError::Interrupted));
    let s = tcp.host.0.lock().unwrap();
    assert_eq!(s.closed[s.closed.len() - 3..], [21, 22, 23], "and the listener");
}

#[test]
fn close_connection_closes_the_listener_too() {
    let tcp = activated();
    assert_eq!(tcp.close_connection(stream_connection(31)), OK, "a client has no listener");
    *tcp.listen_socket().lock() = Some(23);
    assert_eq!(tcp.close_connection(stream_connection(31)), OK);
    {
        let mut s = tcp.host.0.lock().unwrap();
        assert_eq!(s.closed[s.closed.len() - 2..], [31, 23]);
        s.close_fails.push(31);
        s.last_error = Some(SocketError::NetworkDown);
    }
    *tcp.listen_socket().lock() = Some(23);
    assert_eq!(tcp.close_connection(stream_connection(31)), native(SocketError::NetworkDown));
    let s = tcp.host.0.lock().unwrap();
    assert_eq!(s.closed[s.closed.len() - 2..], [31, 23], "the listener closes anyway");
}

// ---- search

#[test]
fn query_games_collects_the_announcements() {
    let tcp = activated();
    let announcement = |ip: u32, host: &[u8]| {
        let mut p = vec![0u8; 0x88];
        p[1] = 0x16;
        p[2..2 + host.len()].copy_from_slice(host);
        p[0x43..0x47].copy_from_slice(b"addr");
        (0x88, pack_datagram(&tcp, 2, &p), sa(33334, ip))
    };
    {
        let mut s = tcp.host.0.lock().unwrap();
        s.recv_from.push_back(announcement(0x11, b"h1"));
        s.recv_from.push_back(announcement(0x11, b"dup"));
        s.recv_from.push_back(announcement(0x22, b"h2"));
    }
    assert_eq!(tcp.query_games(b"name"), OK);
    assert_eq!(tcp.detected_game_count(), 2);
    let g = tcp.detected_game(0).unwrap();
    assert_eq!(g.name, b"0.0.0.17");
    assert_eq!(g.host, b"h1");
    assert_eq!(g.address, b"addr");
    assert_eq!(*g.datagram_address.ip(), ip(0x11));
    assert!(tcp.detected_game(5).is_none());
    // the query packet went out enciphered with its name
    let (packet, to) = tcp.host.0.lock().unwrap().sent_to[0].clone();
    assert_eq!(packet.len(), 0x43);
    assert_eq!(*to.ip(), Ipv4Addr::BROADCAST);
    let mut body = packet[1..].to_vec();
    tcp_cipher_apply(&tcp, &mut body, packet[0]);
    assert_eq!(body[0], 0x15);
    assert_eq!(&body[1..5], b"name");
    assert!(tcp.host.0.lock().unwrap().sleeps > 10);
}

#[test]
fn query_games_with_an_empty_name_does_nothing() {
    let tcp = activated();
    assert_eq!(tcp.query_games(b""), OK);
    assert!(tcp.host.0.lock().unwrap().sent_to.is_empty());
}

#[test]
fn query_games_failures_record_and_clean_up() {
    let tcp = activated();
    tcp.host.0.lock().unwrap().open_fails = 1;
    assert_eq!(tcp.query_games(b"name"), FAILED);

    let tcp = activated();
    tcp.host.0.lock().unwrap().broadcast_ok = Some(false);
    assert_eq!(tcp.query_games(b"name"), FAILED);
    assert!(tcp.host.0.lock().unwrap().closed.len() >= 2, "the send socket is closed too");

    let tcp = activated();
    tcp.host.0.lock().unwrap().send_to_result = Some(-1);
    assert_eq!(tcp.query_games(b"name"), native(SocketError::ConnectionReset));
}

#[test]
fn search_thread_starts_and_stops() {
    let tcp = activated();
    assert_eq!(tcp.search_for_game(b"", true), OK, "an empty name is a no-op");
    assert_eq!(tcp.search_for_game(b"name", true), OK);
    // starting twice keeps the one thread
    assert_eq!(tcp.search_for_game(b"name", true), OK);
    std::thread::sleep(std::time::Duration::from_millis(5));
    assert_eq!(tcp.search_for_game(b"name", false), OK);
    assert_eq!(tcp.detected_game_count(), 0);
}

// ---- misc

#[test]
fn is_alive_cases() {
    let tcp = activated();
    assert!(tcp.is_alive(&datagram_connection(1, ANY)), "datagrams are always alive");
    let c = stream_connection(1);
    tcp.host.0.lock().unwrap().peek_result = 1;
    assert!(tcp.is_alive(&c));
    tcp.host.0.lock().unwrap().peek_result = 0;
    assert!(!tcp.is_alive(&c));
    {
        let mut s = tcp.host.0.lock().unwrap();
        s.peek_result = -1;
        s.last_error = Some(SocketError::WouldBlock);
    }
    assert!(tcp.is_alive(&c));
    tcp.host.0.lock().unwrap().last_error = Some(SocketError::NotASocket);
    assert!(!tcp.is_alive(&c));
}

#[test]
fn client_address_and_detected_games_bounds() {
    let tcp = activated();
    let server = empty_server();
    server.add_client(sa(1, 0x77)).unwrap();
    assert_eq!(tcp.get_client_address(&server, 0), Ok(b"0.0.0.119".to_vec()));
    assert_eq!(tcp.get_client_address(&server, 1), Err(ProtocolError::BadIndex));
}

#[test]
fn reset_client_clears_only_that_port() {
    let server = empty_server();
    server.add_client(sa(1, 1)).unwrap();
    server.add_client(sa(2, 2)).unwrap();
    server.reset_client_connection(1);
    assert_eq!(server.client(0).unwrap().address.port(), 1);
    assert_eq!(server.client(1).unwrap().address.port(), 0);
    server.reset_client_connection(5); // out of range: nothing
}

fn adapter(name: &[u8], address: u32) -> Adapter {
    Adapter { description: name.to_vec(), address: ip(address), netmask: Ipv4Addr::UNSPECIFIED }
}

#[test]
fn local_address_prefers_the_adapter_list_and_falls_back_to_a_udp_probe() {
    let tcp = activated();
    {
        let mut s = tcp.host.0.lock().unwrap();
        s.adapters = vec![adapter(b"first", 0x0a), adapter(b"second", 0x0b)];
        s.resolve = vec![0x0c, 0x0b];
    }
    // adapter 2 is the second address of the host's list
    assert_eq!(tcp.get_local_address(2), b"0.0.0.11".to_vec());
    // adapter 0: the first host address
    assert_eq!(tcp.get_local_address(0), b"0.0.0.12".to_vec());
    assert_eq!(tcp.enumerate_network_adapters(), vec![b"first".to_vec(), b"second".to_vec()]);
    // no host addresses: the UDP probe (local_address)
    tcp.host.0.lock().unwrap().resolve = Vec::new();
    assert_eq!(tcp.get_local_address(0), b"127.0.0.1".to_vec());
}

#[test]
fn enumerating_adapters_stops_at_ten() {
    let tcp = activated();
    tcp.host.0.lock().unwrap().adapters = (0..15).map(|i| adapter(format!("a{i}").as_bytes(), i + 1)).collect();
    assert_eq!(tcp.enumerate_network_adapters().len(), 10);
}

#[test]
fn send_single_uses_the_local_host_index_and_codes() {
    let tcp = activated();
    tcp.host.0.lock().unwrap().resolve = vec![0x21, 0x22];
    tcp.set_adapter_index(1);
    assert_eq!(tcp.send_single(b"remote", 1234, b"payload"), OK);
    let (data, to) = tcp.host.0.lock().unwrap().sent_to[0].clone();
    assert_eq!(data, b"payload");
    assert_eq!(to, sa(1234, 0x22));

    // an index past the remote list's end: address 0
    tcp.set_adapter_index(9);
    assert_eq!(tcp.send_single(b"remote", 1, b"x"), OK);
    assert_eq!(tcp.host.0.lock().unwrap().sent_to[1].1, sa(1, 0));

    // short send, error, no socket, unresolved, bind failure
    tcp.set_adapter_index(0);
    tcp.host.0.lock().unwrap().send_to_result = Some(1);
    assert_eq!(tcp.send_single(b"remote", 1, b"xxxx"), UNAVAILABLE);
    tcp.host.0.lock().unwrap().send_to_result = Some(-1);
    assert_eq!(tcp.send_single(b"remote", 1, b"xxxx"), native(SocketError::ConnectionReset));
    tcp.host.0.lock().unwrap().open_fails = 1;
    assert_eq!(tcp.send_single(b"remote", 1, b"xxxx"), OK, "as the C++: an open failure is OK");
    tcp.host.0.lock().unwrap().resolve = Vec::new();
    tcp.host.0.lock().unwrap().parse = None;
    assert_eq!(tcp.send_single(b"remote", 1, b"xxxx"), UNAVAILABLE);
    let tcp2 = activated();
    {
        let mut s = tcp2.host.0.lock().unwrap();
        s.resolve = vec![1];
        s.bind_ok = Some(false);
    }
    assert_eq!(tcp2.send_single(b"remote", 1, b"xxxx"), FAILED);
}

#[test]
fn adapter_index_of_connect_comes_from_the_adapter_list() {
    let tcp = activated();
    {
        let mut s = tcp.host.0.lock().unwrap();
        s.adapters = vec![adapter(b"a", 0x0a)];
        s.resolve = vec![0x0b, 0x0a];
    }
    let c = tcp.connect(b"x", b"h", b"a", SocketKind::Datagram, &null_event(), 1).unwrap();
    assert_eq!(c.kind, SocketKind::Datagram);
    // the adapter index was 1 (the host's second address)
    tcp.host.0.lock().unwrap().resolve = vec![0x31, 0x32];
    assert_eq!(tcp.send_single(b"remote", 1, b"p"), OK);
    assert_eq!(tcp.host.0.lock().unwrap().sent_to.last().unwrap().1.ip(), &ip(0x32));
}

#[test]
fn xfer_receive_codes() {
    let tcp = activated();
    let mut buffer = vec![0u8; 8];
    assert_eq!(tcp.xfer_receive(&mut buffer), Err(ProtocolError::Unavailable), "no transfer connection yet");
    tcp.connect_for_xfer(&datagram_connection(1, sa(5, 0x7f00_0001)), &null_event()).unwrap();
    tcp.host.0.lock().unwrap().recvs.push_back(3);
    assert_eq!(tcp.xfer_receive(&mut buffer), Ok(3));
    tcp.host.0.lock().unwrap().recvs.push_back(0);
    assert_eq!(tcp.xfer_receive(&mut buffer), Err(ProtocolError::Unavailable));
    {
        let mut s = tcp.host.0.lock().unwrap();
        s.recvs.push_back(-1);
        s.last_error = Some(SocketError::WouldBlock);
    }
    assert_eq!(tcp.xfer_receive(&mut buffer), Err(ProtocolError::WouldBlock));
    {
        let mut s = tcp.host.0.lock().unwrap();
        s.recvs.push_back(-1);
        s.last_error = Some(SocketError::TimedOut);
    }
    assert_eq!(tcp.xfer_receive(&mut buffer), Err(ProtocolError::Socket(SocketError::TimedOut)));
}

/// The numbers the engine passes on, logs and records.
#[test]
fn the_results_keep_the_engine_numbers() {
    let codes = [OK, TAKEN, BAD_INDEX, WOULD_BLOCK, UNAVAILABLE, INDEX_RANGE, BAD_XFER].map(status_code);
    assert_eq!(codes, [0, 1, 3, 7, 9, 10, 13]);
}

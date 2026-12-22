//! Loopback integration tests for `ee_net::net::tokio_host::TokioHost` (docs/progress/c2-tokio-plan.md C2.2).
//!
//! Covers:
//! - TCP listen / accept / connect / send / recv / peek / close with `ee_net::net::native` event signalling
//! - UDP datagram send_to / recv_from with async readability event re-arming
//! - UDP LAN query (`collect_datagrams`) with a real-time `tokio::time` window (no busy poll)
//! - Full `ee_net_tcp::plugin::Tcp<TokioHost>` publish + UDP game channel + TCP xfer channel loopback

#![forbid(unsafe_code)]

use std::net::{Ipv4Addr, SocketAddrV4};
use std::sync::Arc;
use std::time::{Duration, Instant};

use ee_net::net::native::{self, Event};
use ee_net::net::qhost::Wait;
use ee_net::net::tokio_host::TokioHost;
use ee_net::runtime::{NetRuntime, WORKER_THREADS};
use ee_net_tcp::host::{Host, SocketError, SocketKind, EVENT_ACCEPT, EVENT_READ, MAX_BACKLOG};
use ee_net_tcp::plugin::{ProtocolError, Publication, Status, Tcp};

const OK: Status = Ok(());

fn loopback_addr(port: u16) -> SocketAddrV4 {
    SocketAddrV4::new(Ipv4Addr::LOCALHOST, port)
}

// Readiness is advisory. A nonblocking peek or recv can still report SocketError::WouldBlock,
// which rearms the watcher. Require a fresh event for each retry within the original timeout.
fn wait_for_tcp_read(event: &Event, reason: &str, mut read: impl FnMut() -> Result<usize, SocketError>) -> usize {
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        assert!(!remaining.is_zero(), "timed out waiting for {reason}");
        assert_eq!(
            native::event_wait(event, remaining.as_millis().max(1) as u32),
            Wait::Set,
            "read_ev should fire on {reason}"
        );
        native::event_clear(event);
        match read() {
            Ok(n) => return n,
            Err(error) => assert_eq!(error, SocketError::WouldBlock, "unexpected socket error on {reason}"),
        }
    }
}

#[test]
fn tcp_listen_accept_connect_send_recv_close_with_events() {
    let rt = NetRuntime::new().expect("NetRuntime::new");
    let host = TokioHost::new(rt.net_handle());
    assert_eq!(host.startup(), Ok(()));

    let accept_ev = native::event_new();
    let read_ev = native::event_new();

    // 1. Bind & listen on 127.0.0.1:0
    let listener = host.open(SocketKind::Stream).expect("a socket");
    assert_eq!(host.set_non_blocking(listener, true), Ok(()));
    assert_eq!(host.bind(listener, loopback_addr(0)), Ok(()));

    let bound = host.local_address(listener).expect("bound");
    assert_ne!(bound.port(), 0);
    assert_eq!(host.listen(listener, MAX_BACKLOG), Ok(()));
    assert_eq!(host.select_event(listener, &accept_ev, EVENT_ACCEPT), Ok(()));

    // No connection yet -> SocketError::WouldBlock
    assert_eq!(host.accept(listener), Err(SocketError::WouldBlock));

    // 2. Client connects -> accept_ev fires from tokio accept loop
    let client = host.open(SocketKind::Stream).expect("a socket");
    assert_eq!(host.connect(client, bound), Ok(()));

    assert_eq!(native::event_wait(&accept_ev, 2_000), Wait::Set, "accept_ev should fire on incoming TCP connection");
    native::event_clear(&accept_ev);

    let (server_conn, peer) = host.accept(listener).expect("a pending connection");
    assert_eq!(*peer.ip(), Ipv4Addr::LOCALHOST);
    assert_ne!(peer.port(), 0);

    // 3. Register readability event on accepted connection
    assert_eq!(host.select_event(server_conn, &read_ev, EVENT_READ), Ok(()));
    let mut buf = [0u8; 64];
    assert_eq!(host.recv(server_conn, &mut buf), Err(SocketError::WouldBlock));

    // Peek on open idle stream -> SocketError::WouldBlock (is_alive == true)
    let mut peek_byte = [0u8; 1];
    assert_eq!(host.peek(server_conn, &mut peek_byte), Err(SocketError::WouldBlock));

    // 4. Client -> Server send/recv with event notification and peek
    let msg = b"hello tokio lockstep";
    assert_eq!(host.send(client, msg), Ok(msg.len()));
    let peeked = wait_for_tcp_read(&read_ev, "incoming TCP data", || host.peek(server_conn, &mut peek_byte));
    assert_eq!(peeked, 1);
    assert_eq!(peek_byte[0], b'h');

    let n = host.recv(server_conn, &mut buf).expect("the message");
    assert_eq!(&buf[..n], msg);

    // 5. Server -> Client reply
    let reply = b"ack from server";
    assert_eq!(host.send(server_conn, reply), Ok(reply.len()));
    let n = host.recv(client, &mut buf).expect("the reply");
    assert_eq!(&buf[..n], reply);

    // 6. Client closes -> server observes EOF (0)
    assert_eq!(host.close(client), Ok(()));
    let eof = wait_for_tcp_read(&read_ev, "peer EOF", || host.recv(server_conn, &mut buf));
    assert_eq!(eof, 0);

    assert_eq!(host.close(server_conn), Ok(()));
    assert_eq!(host.close(listener), Ok(()));
    assert_eq!(host.cleanup(), Ok(()));

    drop(read_ev);
    drop(accept_ev);
}

#[test]
fn udp_datagram_exchange_and_readiness_event_rearm() {
    let rt = NetRuntime::new().expect("NetRuntime::new");
    let host = TokioHost::new(rt.net_handle());

    let rx_ev = native::event_new();

    let rx = host.open(SocketKind::Datagram).expect("a socket");
    let tx = host.open(SocketKind::Datagram).expect("a socket");
    assert_eq!(host.bind(rx, loopback_addr(0)), Ok(()));
    assert_eq!(host.bind(tx, loopback_addr(0)), Ok(()));

    let rx_addr = host.local_address(rx).expect("bound");
    let tx_addr = host.local_address(tx).expect("bound");

    assert_eq!(host.select_event(rx, &rx_ev, EVENT_READ), Ok(()));

    // Empty initially -> SocketError::WouldBlock
    let mut buf = [0u8; 64];
    assert_eq!(host.recv_from(rx, &mut buf), Err(SocketError::WouldBlock));

    // Send a burst of 3 datagrams, drain all 3 until SocketError::WouldBlock
    for i in 0..3u8 {
        let payload = [b'p', b'k', b't', b'0' + i];
        assert_eq!(host.send_to(tx, &payload, rx_addr), Ok(payload.len()));
    }

    let mut got = Vec::new();
    let deadline = Instant::now() + Duration::from_secs(2);
    while got.len() < 3 && Instant::now() < deadline {
        assert_eq!(native::event_wait(&rx_ev, 2_000), Wait::Set);
        native::event_clear(&rx_ev);
        loop {
            match host.recv_from(rx, &mut buf) {
                Ok((n, from)) => {
                    assert_eq!(from, tx_addr);
                    got.push(buf[..n].to_vec());
                }
                Err(error) => {
                    assert_eq!(error, SocketError::WouldBlock);
                    break;
                }
            }
        }
    }
    assert_eq!(got, vec![b"pkt0".to_vec(), b"pkt1".to_vec(), b"pkt2".to_vec()]);

    // Send a 4th datagram AFTER draining to prove the tokio readability watcher re-armed cleanly.
    assert_eq!(host.send_to(tx, b"after-drain", rx_addr), Ok(11));
    let mut after_drain = None;
    let deadline = Instant::now() + Duration::from_secs(2);
    while after_drain.is_none() && Instant::now() < deadline {
        assert_eq!(
            native::event_wait(&rx_ev, 2_000),
            Wait::Set,
            "rx_ev must re-arm after SocketError::WouldBlock drain"
        );
        native::event_clear(&rx_ev);
        match host.recv_from(rx, &mut buf) {
            Ok((n, _)) => after_drain = Some(buf[..n].to_vec()),
            Err(error) => assert_eq!(error, SocketError::WouldBlock),
        }
    }
    assert_eq!(after_drain.as_deref(), Some(b"after-drain".as_slice()));

    assert_eq!(host.close(tx), Ok(()));
    assert_eq!(host.close(rx), Ok(()));
    drop(rx_ev);
}

#[test]
fn udp_lan_query_collect_datagrams_real_time_window() {
    let rt = NetRuntime::new().expect("NetRuntime::new");
    let handle = rt.net_handle();
    let host = TokioHost::new(handle.clone());

    let rx = host.open(SocketKind::Datagram).expect("a socket");
    assert_eq!(host.bind(rx, loopback_addr(0)), Ok(()));

    let rx_addr = host.local_address(rx).expect("bound");
    let rx_port = rx_addr.port();

    // The responder's two datagrams are sent (and waited for) before the window opens: sent during the 120 ms window
    // from a tokio task, a loaded machine could schedule the task too late for them to land in it (the test failed
    // about one run in five that way). The window still has to wait its whole length and hand over both.
    let responder = handle.spawn(async move {
        let sock = tokio::net::UdpSocket::bind("127.0.0.1:0").await.expect("bind responder");
        let target = format!("127.0.0.1:{rx_port}");
        sock.send_to(b"announce-1", &target).await.expect("send 1");
        sock.send_to(b"announce-2", &target).await.expect("send 2");
    });
    handle.block_on(responder).expect("responder task");

    let start = Instant::now();
    let mut collected = Vec::new();
    host.collect_datagrams(rx, 120, &mut |pkt, from| {
        assert_eq!(*from.ip(), Ipv4Addr::LOCALHOST);
        collected.push(pkt.to_vec());
    });
    let elapsed = start.elapsed();

    assert_eq!(collected, vec![b"announce-1".to_vec(), b"announce-2".to_vec()]);
    assert!(
        elapsed >= Duration::from_millis(100) && elapsed < Duration::from_millis(1_500),
        "collect_datagrams(120 ms) real-time window took {elapsed:?}"
    );
    assert_eq!(host.close(rx), Ok(()));
}

#[test]
fn tcp_plugin_lockstep_and_xfer_loopback() {
    let rt = NetRuntime::new().expect("NetRuntime::new");
    let data_ev = native::event_new();
    let listen_ev = native::event_new();
    let accept_ev = native::event_new();
    let client_ev = native::event_new();
    let xfer_ev = native::event_new();

    // 1. Publish server (xfer=true -> UDP game port + TCP xfer listen port, allow_duplicates=true skips LAN broadcast)
    // Both peers need the same offset for the adjacent UDP/TCP ports. The old fixed pair 50434/50435
    // is in Windows' ephemeral range. Spread attempts below that range and let publish bind the pair
    // directly so another process cannot claim it between a probe and the real bind.
    // AccessDenied: Windows can reserve an entire port range.
    let mut attempt = 0;
    let (server_tcp, server, port_offset) = loop {
        let offset = 1 + ((std::process::id() % 14000 + attempt * 509) % 14000) as i32;
        let tcp = Arc::new(Tcp::new(TokioHost::with_port_offset(rt.net_handle(), offset)));
        assert_eq!(tcp.activate(), OK);
        let published = tcp.publish(&Publication {
            name: b"EEService",
            address: b"TestHost",
            listening: false,
            xfer: true,
            data_event: &data_ev,
            listen_event: &listen_ev,
            accept_event: &accept_ev,
            allow_duplicates: true,
            announce: false,
            adapter: 0,
        });
        if matches!(published, Err(ProtocolError::Socket(SocketError::AddressInUse | SocketError::AccessDenied)))
            && attempt < 15
        {
            assert_eq!(tcp.deactivate(), OK);
            attempt += 1;
            continue;
        }
        let server = published.unwrap_or_else(|error| panic!("publish failed at port offset {offset}: {error}"));
        break (tcp, server, offset);
    };
    let client_tcp = Arc::new(Tcp::new(TokioHost::with_port_offset(rt.net_handle(), port_offset)));
    assert_eq!(client_tcp.activate(), OK);

    // 2. Client connects over UDP game channel (kind = 2) to 127.0.0.1
    let client_conn =
        client_tcp.connect(b"127.0.0.1", b"", b"", SocketKind::Datagram, &client_ev, 0).expect("client connection");

    // 3. Client sends initial handshake packet (byte[1] == 0x22 registers the client slot on the server)
    let mut hello = vec![0u8, 0x22, 0x01, 0x02, 0x03, 0x04];
    assert_eq!(client_tcp.send(&client_conn, &mut hello), OK);

    assert_eq!(native::event_wait(&data_ev, 2_000), Wait::Set, "server data_ev should fire on client UDP packet");
    native::event_clear(&data_ev);

    let mut recv_buf = [0u8; 0x200];
    assert_eq!(server_tcp.receive_from(&server, &mut recv_buf), Ok((6, 0)));
    assert_eq!(&recv_buf[1..6], &[0x22, 0x01, 0x02, 0x03, 0x04]);

    // 4. Server replies to client slot 0 over UDP
    let mut tick_pkt = vec![0u8, 0x77, 0xAA, 0xBB, 0xCC];
    assert_eq!(server_tcp.send_to(&server, 0, &mut tick_pkt), OK);

    assert_eq!(native::event_wait(&client_ev, 2_000), Wait::Set, "client_ev should fire on server UDP reply");
    native::event_clear(&client_ev);
    assert_eq!(client_tcp.receive(&client_conn, &mut recv_buf), Ok(5));
    assert_eq!(&recv_buf[1..5], &[0x77, 0xAA, 0xBB, 0xCC]);

    // No more packets
    assert_eq!(client_tcp.receive(&client_conn, &mut recv_buf), Err(ProtocolError::WouldBlock));

    // 5. Client opens TCP xfer connection; server accepts and sends xfer payload
    let xfer_conn = client_tcp.connect_for_xfer(&client_conn, &xfer_ev).expect("xfer connection");

    assert_eq!(
        native::event_wait(&accept_ev, 2_000),
        Wait::Set,
        "server accept_ev should fire on client xfer TCP connect"
    );
    native::event_clear(&accept_ev);
    server_tcp.accept_for_xfer(&server).expect("accepted xfer connection");

    let xfer_payload = b"scenario-transfer-chunk";
    assert_eq!(server_tcp.xfer_send_to(&server, 0, xfer_payload), OK);
    assert_eq!(native::event_wait(&xfer_ev, 2_000), Wait::Set, "client xfer_ev should fire on TCP xfer data");
    native::event_clear(&xfer_ev);
    let received = client_tcp.xfer_receive(&mut recv_buf).expect("xfer bytes");
    assert_eq!(&recv_buf[..received], xfer_payload);

    // 6. Clean teardown
    let _ = client_tcp.close_connection(xfer_conn);
    let _ = client_tcp.close_connection(client_conn);
    assert_eq!(server_tcp.close_server(&server), OK);
    assert_eq!(client_tcp.deactivate(), OK);
    assert_eq!(server_tcp.deactivate(), OK);

    drop(xfer_ev);
    drop(client_ev);
    drop(accept_ev);
    drop(listen_ev);
    drop(data_ev);
}

/// A restart replaces the local server: the old one's ports are closed and the new one binds them at once. `close` left
/// the listener to an aborted task, so the bind could come first and fail. The runtime's workers are held here, as a busy
/// machine may hold them: the ports must be free without any help from them.
#[test]
fn a_closed_port_is_free_at_once() {
    let rt = NetRuntime::new().expect("NetRuntime::new");
    let host = TokioHost::new(rt.net_handle());
    let event = native::event_new();
    let open = |kind, port| {
        let socket = host.open(kind).expect("a socket");
        assert_eq!(host.set_non_blocking(socket, true), Ok(()));
        assert_eq!(host.bind(socket, loopback_addr(port)), Ok(()), "port {port}");
        if kind == SocketKind::Stream {
            assert_eq!(host.listen(socket, MAX_BACKLOG), Ok(()), "port {port}");
        }
        assert_eq!(host.select_event(socket, &event, EVENT_READ), Ok(()));
        socket
    };
    for kind in [SocketKind::Stream, SocketKind::Datagram] {
        let old = open(kind, 0);
        let port = host.local_address(old).expect("bound").port();
        std::thread::sleep(Duration::from_millis(50)); // its task waits on the socket by now
        let (release, held) = std::sync::mpsc::channel::<()>();
        let held = Arc::new(std::sync::Mutex::new(held));
        let running = Arc::new(std::sync::atomic::AtomicU32::new(0));
        for _ in 0..WORKER_THREADS {
            let (held, running) = (Arc::clone(&held), Arc::clone(&running));
            rt.net_handle().spawn(async move {
                running.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                let _ = held.lock().unwrap().recv_timeout(Duration::from_secs(5));
            });
        }
        while running.load(std::sync::atomic::Ordering::SeqCst) < WORKER_THREADS as u32 {
            std::thread::yield_now();
        }
        assert_eq!(host.close(old), Ok(()));
        let probe = std::net::SocketAddr::from(loopback_addr(port));
        let free = match kind {
            SocketKind::Stream => std::net::TcpListener::bind(probe).map(drop),
            SocketKind::Datagram => std::net::UdpSocket::bind(probe).map(drop),
        };
        drop(release);
        free.unwrap_or_else(|e| panic!("port {port} is still taken after close: {e}"));
        let new = open(kind, port);
        assert_eq!(host.close(new), Ok(()));
    }
}

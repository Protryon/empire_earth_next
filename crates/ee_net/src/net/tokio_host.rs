//! Tokio-based `ee_net_tcp::host::Host` implementation (docs/progress/c2-tokio-plan.md C2.2).
//!
//! Replaces `tcp_host.rs`'s `PlatSocketSelectEvent` + POSIX poll-thread + Winsock re-arm machinery with
//! `tokio::net::UdpSocket` tasks running on the game's single [`crate::runtime::NetHandle`], signalling the engine's events (`ee_base::ts::Event`) directly.

use std::collections::HashMap;
use std::future::poll_fn;
use std::io;
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4};
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::{Arc, Mutex};
use std::task::Poll;
use std::time::Duration;

use ee_base::net_info;
use ee_net_tcp::host::{Adapter, Event, Host, Sock, SocketError, SocketResult, ANY};
use tokio::net::UdpSocket;
use tokio::sync::Notify;
use tokio::task::JoinHandle;

use crate::runtime::NetHandle;

fn socket_error(err: &io::Error) -> SocketError {
    match err.kind() {
        io::ErrorKind::WouldBlock => SocketError::WouldBlock,
        io::ErrorKind::Interrupted => SocketError::Interrupted,
        io::ErrorKind::PermissionDenied => SocketError::AccessDenied,
        io::ErrorKind::InvalidInput => SocketError::InvalidArgument,
        io::ErrorKind::Unsupported => SocketError::Unsupported,
        io::ErrorKind::AddrInUse => SocketError::AddressInUse,
        io::ErrorKind::AddrNotAvailable => SocketError::AddressNotAvailable,
        io::ErrorKind::ConnectionAborted => SocketError::ConnectionAborted,
        io::ErrorKind::ConnectionReset | io::ErrorKind::BrokenPipe => SocketError::ConnectionReset,
        io::ErrorKind::NotConnected => SocketError::NotConnected,
        io::ErrorKind::TimedOut => SocketError::TimedOut,
        io::ErrorKind::ConnectionRefused => SocketError::ConnectionRefused,
        _ => SocketError::InvalidArgument,
    }
}

/// An IPv4 address; every socket here has one.
fn ipv4(address: SocketAddr) -> SocketResult<SocketAddrV4> {
    match address {
        SocketAddr::V4(address) => Ok(address),
        SocketAddr::V6(_) => Err(SocketError::InvalidArgument),
    }
}

/// An I/O call's result, its error a [`SocketError`].
fn io_result<T>(result: io::Result<T>) -> SocketResult<T> {
    result.map_err(|e| socket_error(&e))
}

type BoundUdp = (Arc<UdpSocket>, bool, Option<Arc<Notify>>);

/// A socket's readiness and the tokio task that waits for it. Dropping this drops the socket at once, on the caller's
/// thread. An aborted task keeps what it owns until a worker gets to it, and the next session binds the same port before
/// that.
struct Watcher {
    socket: Arc<Mutex<Option<Arc<UdpSocket>>>>,
    task: JoinHandle<()>,
}

impl Watcher {
    /// Sets `event` whenever `socket` has a datagram; after each time it waits for `rearm`.
    fn spawn(handle: &NetHandle, socket: Arc<UdpSocket>, event: Event, rearm: Arc<Notify>) -> Self {
        let socket = Arc::new(Mutex::new(Some(socket)));
        let watched = Arc::clone(&socket);
        let task = handle.spawn(async move {
            loop {
                let ready = poll_fn(|cx| match watched.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
                    Some(socket) => socket.poll_recv_ready(cx),
                    // the socket was closed
                    None => Poll::Ready(Err(io::ErrorKind::NotConnected.into())),
                });
                if ready.await.is_err() {
                    return;
                }
                event.set();
                rearm.notified().await;
            }
        });
        Self { socket, task }
    }
}

impl Drop for Watcher {
    fn drop(&mut self) {
        let socket = self.socket.lock().unwrap_or_else(|e| e.into_inner()).take();
        drop(socket);
        self.task.abort();
    }
}

struct UdpEntry {
    socket: Arc<UdpSocket>,
    non_blocking: bool,
    watcher: Option<Watcher>,
    rearm: Option<Arc<Notify>>,
}

enum SocketEntry {
    UdpUnbound { non_blocking: bool, broadcast: bool },
    UdpBound(UdpEntry),
}

/// Async `ee_net_tcp::host::Host` backed by `tokio::net` tasks on a [`NetHandle`].
pub struct TokioHost {
    handle: NetHandle,
    next_sock: AtomicIsize,
    sockets: Mutex<HashMap<Sock, SocketEntry>>,
    port_offset_override: Option<i32>,
}

impl TokioHost {
    /// Creates a new `TokioHost` running all socket tasks on `handle`.
    pub fn new(handle: NetHandle) -> Self {
        Self { handle, next_sock: AtomicIsize::new(1), sockets: Mutex::new(HashMap::new()), port_offset_override: None }
    }

    /// Creates a `TokioHost` with a fixed port offset (for isolated loopback tests without touching global state).
    pub fn with_port_offset(handle: NetHandle, port_offset: i32) -> Self {
        Self {
            handle,
            next_sock: AtomicIsize::new(1),
            sockets: Mutex::new(HashMap::new()),
            port_offset_override: Some(port_offset),
        }
    }

    /// A datagram socket bound to `address`.
    fn new_udp(&self, address: SocketAddr, broadcast: bool) -> SocketResult<UdpSocket> {
        let udp = io_result(self.handle.block_on(UdpSocket::bind(address)))?;
        io_result(ee_base::plat_sys::udp::ignore_port_unreachable(&udp))?;
        if broadcast {
            io_result(udp.set_broadcast(true))?;
        }
        Ok(udp)
    }

    /// Ensures a UDP socket is bound (auto-binding `UdpUnbound` to `0.0.0.0:0` as POSIX/Winsock do on `send_to`/`connect`).
    fn ensure_udp_bound(&self, socket: Sock) -> Result<BoundUdp, SocketError> {
        let (non_blocking, broadcast) = {
            let table = self.sockets.lock().unwrap_or_else(|e| e.into_inner());
            match table.get(&socket) {
                Some(SocketEntry::UdpBound(u)) => {
                    return Ok((Arc::clone(&u.socket), u.non_blocking, u.rearm.clone()));
                }
                Some(SocketEntry::UdpUnbound { non_blocking, broadcast }) => (*non_blocking, *broadcast),
                None => return Err(SocketError::NotASocket),
            }
        };

        let bind_addr = SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, 0));
        let arc = Arc::new(self.new_udp(bind_addr, broadcast)?);

        let mut table = self.sockets.lock().unwrap_or_else(|e| e.into_inner());
        match table.get_mut(&socket) {
            Some(entry @ SocketEntry::UdpUnbound { .. }) => {
                *entry = SocketEntry::UdpBound(UdpEntry {
                    socket: Arc::clone(&arc),
                    non_blocking,
                    watcher: None,
                    rearm: None,
                });
                Ok((arc, non_blocking, None))
            }
            Some(SocketEntry::UdpBound(u)) => Ok((Arc::clone(&u.socket), u.non_blocking, u.rearm.clone())),
            None => Err(SocketError::NotASocket),
        }
    }

    fn get_udp(&self, socket: Sock) -> Option<Arc<UdpSocket>> {
        let table = self.sockets.lock().unwrap_or_else(|e| e.into_inner());
        match table.get(&socket) {
            Some(SocketEntry::UdpBound(u)) => Some(Arc::clone(&u.socket)),
            _ => None,
        }
    }
}

impl Host for TokioHost {
    fn startup(&self) -> SocketResult {
        Ok(())
    }

    fn cleanup(&self) -> SocketResult {
        Ok(())
    }

    fn open(&self) -> SocketResult<Sock> {
        let id = self.next_sock.fetch_add(1, Ordering::Relaxed);
        let entry = SocketEntry::UdpUnbound { non_blocking: false, broadcast: false };
        self.sockets.lock().unwrap_or_else(|e| e.into_inner()).insert(id, entry);
        Ok(id)
    }

    fn close(&self, socket: Sock) -> SocketResult {
        let removed = {
            let mut table = self.sockets.lock().unwrap_or_else(|e| e.into_inner());
            table.remove(&socket)
        };
        removed.map(drop).ok_or(SocketError::NotASocket)
    }

    fn bind(&self, socket: Sock, v4: SocketAddrV4) -> SocketResult {
        let target = SocketAddr::V4(v4);

        let (non_blocking, broadcast) = {
            let mut table = self.sockets.lock().unwrap_or_else(|e| e.into_inner());
            match table.get_mut(&socket) {
                Some(SocketEntry::UdpUnbound { non_blocking, broadcast }) => (*non_blocking, *broadcast),
                Some(_) => return Err(SocketError::InvalidArgument),
                None => return Err(SocketError::NotASocket),
            }
        };

        let udp = self.new_udp(target, broadcast)?;

        let mut table = self.sockets.lock().unwrap_or_else(|e| e.into_inner());
        match table.get_mut(&socket) {
            Some(entry @ SocketEntry::UdpUnbound { .. }) => {
                *entry =
                    SocketEntry::UdpBound(UdpEntry { socket: Arc::new(udp), non_blocking, watcher: None, rearm: None });
                Ok(())
            }
            Some(_) => Err(SocketError::InvalidArgument),
            None => Err(SocketError::NotASocket),
        }
    }

    fn connect(&self, socket: Sock, address: SocketAddrV4) -> SocketResult {
        let (udp, _, _) = self.ensure_udp_bound(socket)?;
        io_result(self.handle.block_on(udp.connect(SocketAddr::V4(address))))
    }

    fn local_address(&self, socket: Sock) -> SocketResult<SocketAddrV4> {
        let local = {
            let table = self.sockets.lock().unwrap_or_else(|e| e.into_inner());
            match table.get(&socket) {
                Some(SocketEntry::UdpBound(u)) => u.socket.local_addr(),
                Some(_) => return Err(SocketError::InvalidArgument),
                None => return Err(SocketError::NotASocket),
            }
        };
        io_result(local).and_then(ipv4)
    }

    fn set_non_blocking(&self, socket: Sock, non_blocking: bool) -> SocketResult {
        let mut table = self.sockets.lock().unwrap_or_else(|e| e.into_inner());
        match table.get_mut(&socket) {
            Some(SocketEntry::UdpUnbound { non_blocking: nb, .. }) => *nb = non_blocking,
            Some(SocketEntry::UdpBound(u)) => u.non_blocking = non_blocking,
            None => return Err(SocketError::NotASocket),
        }
        Ok(())
    }

    fn set_broadcast(&self, socket: Sock, broadcast: bool) -> SocketResult {
        let udp = {
            let mut table = self.sockets.lock().unwrap_or_else(|e| e.into_inner());
            match table.get_mut(&socket) {
                Some(SocketEntry::UdpUnbound { broadcast: b, .. }) => {
                    *b = broadcast;
                    return Ok(());
                }
                Some(SocketEntry::UdpBound(u)) => Arc::clone(&u.socket),
                None => return Err(SocketError::NotASocket),
            }
        };
        io_result(udp.set_broadcast(broadcast))
    }

    fn send_to(&self, socket: Sock, data: &[u8], to: SocketAddrV4) -> SocketResult<usize> {
        let (udp, _, _) = self.ensure_udp_bound(socket)?;
        let target = SocketAddr::V4(to);
        let res = self.handle.block_on(udp.send_to(data, target));
        io_result(res)
    }

    fn recv_from(&self, socket: Sock, data: &mut [u8]) -> SocketResult<(usize, SocketAddrV4)> {
        let (udp, non_blocking, rearm) = {
            let table = self.sockets.lock().unwrap_or_else(|e| e.into_inner());
            match table.get(&socket) {
                Some(SocketEntry::UdpBound(u)) => (Arc::clone(&u.socket), u.non_blocking, u.rearm.clone()),
                Some(_) => return Err(SocketError::InvalidArgument),
                None => return Err(SocketError::NotASocket),
            }
        };

        let res = if non_blocking { udp.try_recv_from(data) } else { self.handle.block_on(udp.recv_from(data)) };
        if let Some(r) = rearm {
            r.notify_one();
        }
        // (a socket made with `UdpSocket::bind` on an IPv4 address only hears IPv4 senders)
        io_result(res).map(|(n, from)| match from {
            SocketAddr::V4(from) => (n, from),
            SocketAddr::V6(_) => (n, ANY),
        })
    }

    fn select_event(&self, socket: Sock, event: &Event) -> SocketResult {
        let mut table = self.sockets.lock().unwrap_or_else(|e| e.into_inner());
        match table.get_mut(&socket) {
            Some(SocketEntry::UdpBound(u)) => {
                let rearm = Arc::new(Notify::new());
                let watcher =
                    Watcher::spawn(&self.handle, Arc::clone(&u.socket), Arc::clone(event), Arc::clone(&rearm));
                u.non_blocking = true;
                u.rearm = Some(rearm);
                u.watcher = Some(watcher);
                Ok(())
            }
            Some(SocketEntry::UdpUnbound { .. }) => Err(SocketError::InvalidArgument),
            None => Err(SocketError::NotASocket),
        }
    }

    fn collect_datagrams(&self, socket: Sock, window_ms: u32, on_datagram: &mut dyn FnMut(&mut [u8], SocketAddrV4)) {
        let Some(udp) = self.get_udp(socket) else {
            return;
        };
        self.handle.block_on(async {
            let deadline = tokio::time::Instant::now() + Duration::from_millis(u64::from(window_ms));
            let mut buffer = [0u8; 0x200];
            loop {
                match tokio::time::timeout_at(deadline, udp.recv_from(&mut buffer)).await {
                    Ok(Ok((count, SocketAddr::V4(peer)))) if count > 0 => {
                        on_datagram(&mut buffer[..count], peer);
                    }
                    Ok(Ok(_)) => continue,
                    // (no ConnectionReset from an ICMP port-unreachable: the socket was made with
                    // `ee_base::plat_sys::udp::ignore_port_unreachable`)
                    Ok(Err(_)) | Err(_) => break,
                }
            }
        });
    }

    fn host_name(&self) -> Option<Vec<u8>> {
        Some(net_info::host_name())
    }

    fn resolve_ipv4(&self, name: &[u8]) -> Vec<Ipv4Addr> {
        net_info::resolve_ipv4(name).into_iter().map(|address| Ipv4Addr::from(address.to_ne_bytes())).collect()
    }

    fn reverse_lookup(&self, address: Ipv4Addr) -> Option<Vec<u8>> {
        net_info::reverse_lookup(u32::from_ne_bytes(address.octets()))
    }

    fn parse_ipv4(&self, text: &[u8]) -> Option<Ipv4Addr> {
        ee_net_tcp::host::parse_ipv4(text)
    }

    fn adapters(&self, max: u32) -> Vec<Adapter> {
        let Ok(list) = net_info::adapters_ipv4() else {
            return Vec::new();
        };
        list.into_iter()
            .take(max as usize)
            .map(|(description, address, netmask)| Adapter { description: description.into_bytes(), address, netmask })
            .collect()
    }

    fn sleep_ms(&self, milliseconds: u32) {
        crate::net::native::sleep_real(milliseconds);
    }

    fn time_ms(&self) -> u32 {
        crate::net::native::real_time()
    }

    fn port_offset(&self) -> i32 {
        self.port_offset_override.unwrap_or_else(|| ee_base::plat_core::sim::SIM_PORT_OFFSET.get())
    }
}

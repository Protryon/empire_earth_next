//! Tokio-based `ee_net_tcp::host::Host` implementation (docs/progress/c2-tokio-plan.md C2.2).
//!
//! Replaces `tcp_host.rs`'s `PlatSocketSelectEvent` + POSIX poll-thread + Winsock re-arm machinery with
//! `tokio::net::{TcpListener, TcpSocket, TcpStream, UdpSocket}` tasks running on the game's single
//! [`crate::runtime::NetHandle`], signalling the engine's events (`ee_base::ts::Event`) directly.

use std::cell::Cell;
use std::collections::{HashMap, VecDeque};
use std::future::{poll_fn, Future};
use std::io;
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4};
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};
use std::time::Duration;

use ee_base::net_info;
use ee_net_tcp::host::{
    Adapter, Event, Host, Sock, SocketError, ANY, MAX_BACKLOG, SOCK_DGRAM, SOCK_INVALID, SOCK_STREAM,
};
use tokio::net::{TcpListener, TcpSocket, TcpStream, UdpSocket};
use tokio::sync::Notify;
use tokio::task::JoinHandle;

use crate::runtime::NetHandle;

thread_local! {
    static LAST_ERROR: Cell<Option<SocketError>> = const { Cell::new(None) };
}

fn set_last_error(err: SocketError) {
    LAST_ERROR.with(|c| c.set(Some(err)));
}

fn get_last_error() -> Option<SocketError> {
    LAST_ERROR.with(Cell::get)
}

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

/// A failed I/O call: `error`, also the last error.
fn fail_with<T>(error: SocketError) -> Result<T, SocketError> {
    set_last_error(error);
    Err(error)
}

/// An I/O call's result, its error a [`SocketError`] (also the last error).
fn io_result<T>(result: io::Result<T>) -> Result<T, SocketError> {
    result.or_else(|e| fail_with(socket_error(&e)))
}

fn fail_io(err: &io::Error) -> bool {
    set_last_error(socket_error(err));
    false
}

/// The event a listening socket signals (none until one is selected).
type EventSlot = Arc<Mutex<Option<Event>>>;

fn signal_slot(slot: &EventSlot) {
    if let Some(event) = slot.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        event.set();
    }
}

type AcceptedQueue = Arc<Mutex<VecDeque<(Arc<TcpStream>, SocketAddrV4)>>>;
type BoundUdp = (Arc<UdpSocket>, bool, Option<Arc<Notify>>);

/// A socket and the tokio task that waits on it. Dropping this drops the socket at once, on the caller's thread. An
/// aborted task keeps what it owns until a worker gets to it, and the next session binds the same port before that.
struct Watcher<T> {
    socket: Arc<Mutex<Option<T>>>,
    task: JoinHandle<()>,
}

impl<T: Send + 'static> Watcher<T> {
    fn spawn<F: Future<Output = ()> + Send + 'static>(
        handle: &NetHandle,
        socket: T,
        run: impl FnOnce(WatchedSocket<T>) -> F,
    ) -> Self {
        let socket = Arc::new(Mutex::new(Some(socket)));
        let task = handle.spawn(run(WatchedSocket(Arc::clone(&socket))));
        Self { socket, task }
    }
}

impl<T> Drop for Watcher<T> {
    fn drop(&mut self) {
        let socket = self.socket.lock().unwrap_or_else(|e| e.into_inner()).take();
        drop(socket);
        self.task.abort();
    }
}

/// The task's side of a [`Watcher`].
struct WatchedSocket<T>(Arc<Mutex<Option<T>>>);

impl<T> WatchedSocket<T> {
    /// Waits for `poll` on the socket; `None` once the socket is closed.
    async fn wait<R>(&self, mut poll: impl FnMut(&T, &mut Context<'_>) -> Poll<R>) -> Option<R> {
        poll_fn(|cx| match self.0.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
            Some(socket) => poll(socket, cx).map(Some),
            None => Poll::Ready(None),
        })
        .await
    }
}

struct ListenerEntry {
    local_addr: SocketAddrV4,
    non_blocking: bool,
    event: EventSlot,
    incoming: AcceptedQueue,
    notify: Arc<Notify>,
    closed: Arc<AtomicBool>,
    accept_task: Watcher<TcpListener>,
}

struct StreamEntry {
    stream: Arc<TcpStream>,
    non_blocking: bool,
    watcher: Option<Watcher<Arc<TcpStream>>>,
    rearm: Option<Arc<Notify>>,
}

struct UdpEntry {
    socket: Arc<UdpSocket>,
    non_blocking: bool,
    watcher: Option<Watcher<Arc<UdpSocket>>>,
    rearm: Option<Arc<Notify>>,
}

enum SocketEntry {
    StreamUnbound { socket: Option<TcpSocket>, non_blocking: bool },
    StreamListening(ListenerEntry),
    StreamConnected(StreamEntry),
    UdpUnbound { non_blocking: bool, broadcast: bool },
    UdpBound(UdpEntry),
}

impl SocketEntry {
    /// Closes the socket (its [`Watcher`]'s too) and wakes a caller blocked in `accept`.
    fn close(self) {
        if let SocketEntry::StreamListening(ListenerEntry { closed, notify, accept_task, .. }) = self {
            closed.store(true, Ordering::SeqCst);
            drop(accept_task);
            notify.notify_waiters();
        }
    }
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

    fn alloc_sock(&self, entry: SocketEntry) -> Sock {
        let id = self.next_sock.fetch_add(1, Ordering::Relaxed);
        let mut table = self.sockets.lock().unwrap_or_else(|e| e.into_inner());
        table.insert(id, entry);
        id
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
                Some(_) => return Err(SocketError::InvalidArgument),
                None => return Err(SocketError::NotASocket),
            }
        };

        let bind_addr = SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, 0));
        let udp = self.handle.block_on(UdpSocket::bind(bind_addr)).map_err(|e| socket_error(&e))?;
        ee_base::plat_sys::udp::ignore_port_unreachable(&udp).map_err(|e| socket_error(&e))?;
        if broadcast {
            udp.set_broadcast(true).map_err(|e| socket_error(&e))?;
        }
        let arc = Arc::new(udp);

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
            Some(_) => Err(SocketError::InvalidArgument),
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

impl Drop for TokioHost {
    fn drop(&mut self) {
        let mut table = self.sockets.lock().unwrap_or_else(|e| e.into_inner());
        for (_, entry) in table.drain() {
            entry.close();
        }
    }
}

impl Host for TokioHost {
    fn startup(&self) -> bool {
        true
    }

    fn cleanup(&self) -> bool {
        true
    }

    fn last_error(&self) -> Option<SocketError> {
        get_last_error()
    }

    fn open(&self, kind: i32) -> Sock {
        let entry = match kind {
            SOCK_STREAM => SocketEntry::StreamUnbound { socket: None, non_blocking: false },
            SOCK_DGRAM => SocketEntry::UdpUnbound { non_blocking: false, broadcast: false },
            _ => {
                set_last_error(SocketError::InvalidArgument);
                return SOCK_INVALID;
            }
        };
        self.alloc_sock(entry)
    }

    fn close(&self, socket: Sock) -> bool {
        let removed = {
            let mut table = self.sockets.lock().unwrap_or_else(|e| e.into_inner());
            table.remove(&socket)
        };
        match removed {
            Some(entry) => {
                entry.close();
                true
            }
            None => {
                set_last_error(SocketError::NotASocket);
                false
            }
        }
    }

    fn bind(&self, socket: Sock, v4: SocketAddrV4) -> bool {
        let target = SocketAddr::V4(v4);

        let kind = {
            let mut table = self.sockets.lock().unwrap_or_else(|e| e.into_inner());
            match table.get_mut(&socket) {
                Some(SocketEntry::StreamUnbound { socket: slot, .. }) => {
                    let tcp_sock = match slot.take() {
                        Some(s) => s,
                        None => match TcpSocket::new_v4() {
                            Ok(s) => s,
                            Err(e) => return fail_io(&e),
                        },
                    };
                    let _ = tcp_sock.set_reuseaddr(true);
                    if let Err(e) = tcp_sock.bind(target) {
                        return fail_io(&e);
                    }
                    *slot = Some(tcp_sock);
                    return true;
                }
                Some(SocketEntry::StreamConnected(_)) => {
                    // `Tcp::connect(..., kind=1)` calls `bind(0.0.0.0:0)` after `connect()`; the connected stream
                    // already has an ephemeral local address.
                    if v4.ip().is_unspecified() && v4.port() == 0 {
                        return true;
                    }
                    set_last_error(SocketError::InvalidArgument);
                    return false;
                }
                Some(SocketEntry::UdpUnbound { non_blocking, broadcast }) => Some((*non_blocking, *broadcast)),
                Some(_) => {
                    set_last_error(SocketError::InvalidArgument);
                    return false;
                }
                None => {
                    set_last_error(SocketError::NotASocket);
                    return false;
                }
            }
        };

        let Some((non_blocking, broadcast)) = kind else {
            return false;
        };

        let udp = match self.handle.block_on(UdpSocket::bind(target)) {
            Ok(u) => u,
            Err(e) => return fail_io(&e),
        };
        if let Err(e) = ee_base::plat_sys::udp::ignore_port_unreachable(&udp) {
            return fail_io(&e);
        }
        if broadcast {
            if let Err(e) = udp.set_broadcast(true) {
                return fail_io(&e);
            }
        }

        let mut table = self.sockets.lock().unwrap_or_else(|e| e.into_inner());
        match table.get_mut(&socket) {
            Some(entry @ SocketEntry::UdpUnbound { .. }) => {
                *entry =
                    SocketEntry::UdpBound(UdpEntry { socket: Arc::new(udp), non_blocking, watcher: None, rearm: None });
                true
            }
            Some(_) => {
                set_last_error(SocketError::InvalidArgument);
                false
            }
            None => {
                set_last_error(SocketError::NotASocket);
                false
            }
        }
    }

    fn listen(&self, socket: Sock, backlog: i32) -> bool {
        let backlog = if backlog <= 0 || backlog == MAX_BACKLOG { 1024 } else { backlog as u32 };
        let (tcp_sock, non_blocking) = {
            let mut table = self.sockets.lock().unwrap_or_else(|e| e.into_inner());
            match table.get_mut(&socket) {
                Some(SocketEntry::StreamUnbound { socket: slot, non_blocking }) => {
                    let Some(s) = slot.take() else {
                        set_last_error(SocketError::InvalidArgument);
                        return false;
                    };
                    (s, *non_blocking)
                }
                Some(_) => {
                    set_last_error(SocketError::InvalidArgument);
                    return false;
                }
                None => {
                    set_last_error(SocketError::NotASocket);
                    return false;
                }
            }
        };

        let listener = {
            let _guard = self.handle.inner().enter();
            match tcp_sock.listen(backlog) {
                Ok(l) => l,
                Err(e) => return fail_io(&e),
            }
        };
        let local_addr = match listener.local_addr() {
            Ok(SocketAddr::V4(v4)) => v4,
            Ok(_) => {
                set_last_error(SocketError::InvalidArgument);
                return false;
            }
            Err(e) => return fail_io(&e),
        };

        let event: EventSlot = Arc::new(Mutex::new(None));
        let incoming = Arc::new(Mutex::new(VecDeque::new()));
        let notify = Arc::new(Notify::new());
        let closed = Arc::new(AtomicBool::new(false));

        let ev_task = Arc::clone(&event);
        let inc_task = Arc::clone(&incoming);
        let not_task = Arc::clone(&notify);

        let accept_task = Watcher::spawn(&self.handle, listener, |listener| async move {
            while let Some(accepted) = listener.wait(TcpListener::poll_accept).await {
                match accepted {
                    Ok((stream, SocketAddr::V4(peer))) => {
                        {
                            let mut q = inc_task.lock().unwrap_or_else(|e| e.into_inner());
                            q.push_back((Arc::new(stream), peer));
                        }
                        not_task.notify_one();
                        signal_slot(&ev_task);
                    }
                    Ok(_) => continue,
                    Err(_) => {
                        // Back off briefly on transient accept errors (e.g. EMFILE).
                        tokio::time::sleep(Duration::from_millis(5)).await;
                    }
                }
            }
        });

        let mut table = self.sockets.lock().unwrap_or_else(|e| e.into_inner());
        match table.get_mut(&socket) {
            Some(entry @ SocketEntry::StreamUnbound { .. }) => {
                *entry = SocketEntry::StreamListening(ListenerEntry {
                    local_addr,
                    non_blocking,
                    event,
                    incoming,
                    notify,
                    closed,
                    accept_task,
                });
                true
            }
            _ => {
                closed.store(true, Ordering::SeqCst);
                drop(accept_task);
                set_last_error(SocketError::NotASocket);
                false
            }
        }
    }

    fn accept(&self, socket: Sock) -> Result<(Sock, SocketAddrV4), SocketError> {
        let (non_blocking, event, incoming, notify, closed) = {
            let table = self.sockets.lock().unwrap_or_else(|e| e.into_inner());
            match table.get(&socket) {
                Some(SocketEntry::StreamListening(l)) => (
                    l.non_blocking,
                    Arc::clone(&l.event),
                    Arc::clone(&l.incoming),
                    Arc::clone(&l.notify),
                    Arc::clone(&l.closed),
                ),
                Some(_) => return fail_with(SocketError::InvalidArgument),
                None => return fail_with(SocketError::NotASocket),
            }
        };

        let accepted = loop {
            let popped = {
                let mut q = incoming.lock().unwrap_or_else(|e| e.into_inner());
                let item = q.pop_front();
                let more = !q.is_empty();
                (item, more)
            };
            if let (Some(conn), more) = popped {
                if more {
                    signal_slot(&event);
                }
                break conn;
            }
            if closed.load(Ordering::SeqCst) {
                return fail_with(SocketError::NotASocket);
            }
            if non_blocking {
                return fail_with(SocketError::WouldBlock);
            }
            self.handle.block_on(notify.notified());
        };

        let (stream, peer) = accepted;
        let entry = SocketEntry::StreamConnected(StreamEntry { stream, non_blocking, watcher: None, rearm: None });
        Ok((self.alloc_sock(entry), peer))
    }

    fn connect(&self, socket: Sock, address: SocketAddrV4) -> bool {
        let target = SocketAddr::V4(address);

        enum ConnectKind {
            Stream { socket: Option<TcpSocket>, non_blocking: bool },
            Udp,
        }

        let kind = {
            let mut table = self.sockets.lock().unwrap_or_else(|e| e.into_inner());
            match table.get_mut(&socket) {
                Some(SocketEntry::StreamUnbound { socket: slot, non_blocking }) => {
                    ConnectKind::Stream { socket: slot.take(), non_blocking: *non_blocking }
                }
                Some(SocketEntry::UdpUnbound { .. } | SocketEntry::UdpBound(_)) => ConnectKind::Udp,
                Some(_) => {
                    set_last_error(SocketError::InvalidArgument);
                    return false;
                }
                None => {
                    set_last_error(SocketError::NotASocket);
                    return false;
                }
            }
        };

        match kind {
            ConnectKind::Stream { socket: bound, non_blocking } => {
                let stream = match self.handle.block_on(async {
                    match bound {
                        Some(s) => s.connect(target).await,
                        None => TcpStream::connect(target).await,
                    }
                }) {
                    Ok(s) => s,
                    Err(e) => return fail_io(&e),
                };
                let mut table = self.sockets.lock().unwrap_or_else(|e| e.into_inner());
                match table.get_mut(&socket) {
                    Some(entry @ SocketEntry::StreamUnbound { .. }) => {
                        *entry = SocketEntry::StreamConnected(StreamEntry {
                            stream: Arc::new(stream),
                            non_blocking,
                            watcher: None,
                            rearm: None,
                        });
                        true
                    }
                    _ => {
                        set_last_error(SocketError::NotASocket);
                        false
                    }
                }
            }
            ConnectKind::Udp => {
                let (udp, _, _) = match self.ensure_udp_bound(socket) {
                    Ok(v) => v,
                    Err(code) => {
                        set_last_error(code);
                        return false;
                    }
                };
                match self.handle.block_on(udp.connect(target)) {
                    Ok(()) => true,
                    Err(e) => fail_io(&e),
                }
            }
        }
    }

    fn local_address(&self, socket: Sock) -> Option<SocketAddrV4> {
        let local = {
            let table = self.sockets.lock().unwrap_or_else(|e| e.into_inner());
            match table.get(&socket) {
                Some(SocketEntry::StreamUnbound { socket: Some(s), .. }) => s.local_addr(),
                Some(SocketEntry::StreamListening(l)) => Ok(SocketAddr::V4(l.local_addr)),
                Some(SocketEntry::StreamConnected(c)) => c.stream.local_addr(),
                Some(SocketEntry::UdpBound(u)) => u.socket.local_addr(),
                Some(_) => {
                    set_last_error(SocketError::InvalidArgument);
                    return None;
                }
                None => {
                    set_last_error(SocketError::NotASocket);
                    return None;
                }
            }
        };
        match local {
            Ok(SocketAddr::V4(v4)) => Some(v4),
            Ok(_) => {
                set_last_error(SocketError::InvalidArgument);
                None
            }
            Err(e) => {
                fail_io(&e);
                None
            }
        }
    }

    fn set_non_blocking(&self, socket: Sock, non_blocking: bool) -> bool {
        let mut table = self.sockets.lock().unwrap_or_else(|e| e.into_inner());
        match table.get_mut(&socket) {
            Some(SocketEntry::StreamUnbound { non_blocking: nb, .. }) => *nb = non_blocking,
            Some(SocketEntry::StreamListening(l)) => l.non_blocking = non_blocking,
            Some(SocketEntry::StreamConnected(c)) => c.non_blocking = non_blocking,
            Some(SocketEntry::UdpUnbound { non_blocking: nb, .. }) => *nb = non_blocking,
            Some(SocketEntry::UdpBound(u)) => u.non_blocking = non_blocking,
            None => {
                set_last_error(SocketError::NotASocket);
                return false;
            }
        }
        true
    }

    fn set_broadcast(&self, socket: Sock, broadcast: bool) -> bool {
        let udp = {
            let mut table = self.sockets.lock().unwrap_or_else(|e| e.into_inner());
            match table.get_mut(&socket) {
                Some(SocketEntry::UdpUnbound { broadcast: b, .. }) => {
                    *b = broadcast;
                    return true;
                }
                Some(SocketEntry::UdpBound(u)) => Arc::clone(&u.socket),
                Some(_) => {
                    set_last_error(SocketError::InvalidArgument);
                    return false;
                }
                None => {
                    set_last_error(SocketError::NotASocket);
                    return false;
                }
            }
        };
        match udp.set_broadcast(broadcast) {
            Ok(()) => true,
            Err(e) => fail_io(&e),
        }
    }

    fn send(&self, socket: Sock, data: &[u8]) -> Result<usize, SocketError> {
        enum Target {
            Stream(Arc<TcpStream>, bool),
            Udp(Arc<UdpSocket>),
        }
        let target = {
            let table = self.sockets.lock().unwrap_or_else(|e| e.into_inner());
            match table.get(&socket) {
                Some(SocketEntry::StreamConnected(c)) => Target::Stream(Arc::clone(&c.stream), c.non_blocking),
                Some(SocketEntry::UdpBound(u)) => Target::Udp(Arc::clone(&u.socket)),
                Some(_) => return fail_with(SocketError::NotConnected),
                None => return fail_with(SocketError::NotASocket),
            }
        };

        let res = match target {
            Target::Stream(stream, true) => stream.try_write(data),
            Target::Stream(stream, false) => self.handle.block_on(async {
                loop {
                    stream.writable().await?;
                    match stream.try_write(data) {
                        Err(e) if e.kind() == io::ErrorKind::WouldBlock => continue,
                        other => return other,
                    }
                }
            }),
            Target::Udp(udp) => self.handle.block_on(udp.send(data)),
        };

        io_result(res)
    }

    fn recv(&self, socket: Sock, data: &mut [u8]) -> Result<usize, SocketError> {
        enum Target {
            Stream(Arc<TcpStream>, bool, Option<Arc<Notify>>),
            Udp(Arc<UdpSocket>, bool, Option<Arc<Notify>>),
        }
        let target = {
            let table = self.sockets.lock().unwrap_or_else(|e| e.into_inner());
            match table.get(&socket) {
                Some(SocketEntry::StreamConnected(c)) => {
                    Target::Stream(Arc::clone(&c.stream), c.non_blocking, c.rearm.clone())
                }
                Some(SocketEntry::UdpBound(u)) => Target::Udp(Arc::clone(&u.socket), u.non_blocking, u.rearm.clone()),
                Some(_) => return fail_with(SocketError::NotConnected),
                None => return fail_with(SocketError::NotASocket),
            }
        };

        let (res, rearm) = match target {
            Target::Stream(stream, true, rearm) => (stream.try_read(data), rearm),
            Target::Stream(stream, false, rearm) => (
                self.handle.block_on(async {
                    loop {
                        stream.readable().await?;
                        match stream.try_read(data) {
                            Err(e) if e.kind() == io::ErrorKind::WouldBlock => continue,
                            other => return other,
                        }
                    }
                }),
                rearm,
            ),
            Target::Udp(udp, true, rearm) => (udp.try_recv(data), rearm),
            Target::Udp(udp, false, rearm) => (self.handle.block_on(udp.recv(data)), rearm),
        };

        if let Some(r) = rearm {
            r.notify_one();
        }
        io_result(res)
    }

    fn peek(&self, socket: Sock, data: &mut [u8]) -> Result<usize, SocketError> {
        let (stream, rearm) = {
            let table = self.sockets.lock().unwrap_or_else(|e| e.into_inner());
            match table.get(&socket) {
                Some(SocketEntry::StreamConnected(c)) => (Arc::clone(&c.stream), c.rearm.clone()),
                Some(_) => return fail_with(SocketError::NotConnected),
                None => return fail_with(SocketError::NotASocket),
            }
        };

        let res = self.handle.block_on(async {
            tokio::select! {
                biased;
                r = stream.peek(data) => Some(r),
                _ = std::future::ready(()) => None,
            }
        });

        if let Some(r) = rearm {
            r.notify_one();
        }
        match res {
            Some(res) => io_result(res),
            None => fail_with(SocketError::WouldBlock),
        }
    }

    fn send_to(&self, socket: Sock, data: &[u8], to: SocketAddrV4) -> Result<usize, SocketError> {
        let (udp, _, _) = match self.ensure_udp_bound(socket) {
            Ok(v) => v,
            Err(code) => return fail_with(code),
        };
        let target = SocketAddr::V4(to);
        let res = self.handle.block_on(udp.send_to(data, target));
        io_result(res)
    }

    fn recv_from(&self, socket: Sock, data: &mut [u8]) -> Result<(usize, SocketAddrV4), SocketError> {
        let (udp, non_blocking, rearm) = {
            let table = self.sockets.lock().unwrap_or_else(|e| e.into_inner());
            match table.get(&socket) {
                Some(SocketEntry::UdpBound(u)) => (Arc::clone(&u.socket), u.non_blocking, u.rearm.clone()),
                Some(_) => return fail_with(SocketError::InvalidArgument),
                None => return fail_with(SocketError::NotASocket),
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

    fn select_event(&self, socket: Sock, event: &Event, mask: u32) -> bool {
        let mut table = self.sockets.lock().unwrap_or_else(|e| e.into_inner());
        match table.get_mut(&socket) {
            Some(SocketEntry::StreamListening(l)) => {
                let mut slot = l.event.lock().unwrap_or_else(|e| e.into_inner());
                if mask == 0 {
                    *slot = None;
                    return true;
                }
                // WSAEventSelect makes the socket non-blocking.
                l.non_blocking = true;
                *slot = Some(Arc::clone(event));
                let has_pending = !l.incoming.lock().unwrap_or_else(|e| e.into_inner()).is_empty();
                if has_pending {
                    event.set();
                }
                true
            }
            Some(SocketEntry::StreamConnected(c)) => {
                c.watcher = None;
                c.rearm = None;
                if mask == 0 {
                    return true;
                }
                let event = Arc::clone(event);
                c.non_blocking = true;
                let rearm = Arc::new(Notify::new());
                let rearm_task = Arc::clone(&rearm);
                let task = Watcher::spawn(&self.handle, Arc::clone(&c.stream), |stream| async move {
                    while let Some(Ok(())) = stream.wait(|stream, cx| stream.poll_read_ready(cx)).await {
                        event.set();
                        rearm_task.notified().await;
                    }
                });
                c.rearm = Some(rearm);
                c.watcher = Some(task);
                true
            }
            Some(SocketEntry::UdpBound(u)) => {
                u.watcher = None;
                u.rearm = None;
                if mask == 0 {
                    return true;
                }
                let event = Arc::clone(event);
                u.non_blocking = true;
                let rearm = Arc::new(Notify::new());
                let rearm_task = Arc::clone(&rearm);
                let task = Watcher::spawn(&self.handle, Arc::clone(&u.socket), |udp| async move {
                    while let Some(Ok(())) = udp.wait(|udp, cx| udp.poll_recv_ready(cx)).await {
                        event.set();
                        rearm_task.notified().await;
                    }
                });
                u.rearm = Some(rearm);
                u.watcher = Some(task);
                true
            }
            Some(_) => {
                set_last_error(SocketError::InvalidArgument);
                false
            }
            None => {
                set_last_error(SocketError::NotASocket);
                false
            }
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
        let found: Vec<Ipv4Addr> =
            net_info::resolve_ipv4(name).into_iter().map(|address| Ipv4Addr::from(address.to_ne_bytes())).collect();
        if found.is_empty() {
            set_last_error(SocketError::HostNotFound);
        }
        found
    }

    fn reverse_lookup(&self, address: Ipv4Addr) -> Option<Vec<u8>> {
        let found = net_info::reverse_lookup(u32::from_ne_bytes(address.octets()));
        if found.is_none() {
            set_last_error(SocketError::HostNotFound);
        }
        found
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

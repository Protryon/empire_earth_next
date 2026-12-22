//! The game's one network protocol, TCP/IP (`NEProtocol`): the plug-in (`ee_net_tcp`) over the socket layer of the
//! current network session. The game starts it once ([`initialize`]); a session's server or client asks for the
//! session's plug-in ([`Protocol::begin_session`]) and keeps it, with the connections and the server it opened, for
//! as long as it lives.

use std::fmt;
use std::sync::Arc;

use ee_net_tcp::host::Host;
use ee_net_tcp::plugin::Tcp;
use parking_lot::Mutex;

use crate::net::tokio_host::TokioHost;
use crate::runtime::NetHandle;

/// The plug-in over a socket layer chosen at run time.
pub type Plugin = Tcp<Box<dyn Host>>;

/// Makes the socket layer of an ordinary (LAN) session.
type LanSockets = dyn Fn() -> Box<dyn Host> + Send + Sync;

/// The protocol, from the network engine's start to its shutdown.
pub struct Protocol {
    runtime: NetHandle,
    lan: Box<LanSockets>,
    /// Held only to read or replace it, never across a call of a plug-in.
    session: Mutex<Session>,
}

struct Session {
    plugin: Arc<Plugin>,
    /// The plug-in runs over a host [`Protocol::select_next_host`] chose.
    chosen: bool,
    /// The host chosen for the next session.
    next: Option<Box<dyn Host>>,
}

/// The TCP/IP plug-in did not start: this machine has no usable sockets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unusable;

impl fmt::Display for Unusable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the TCP/IP sockets could not be started")
    }
}

impl std::error::Error for Unusable {}

/// A plug-in over `sockets`, activated. One that fails to activate says so through `is_valid`.
fn activated(sockets: Box<dyn Host>) -> Arc<Plugin> {
    let plugin = Arc::new(Tcp::new(sockets));
    let _ = plugin.activate();
    plugin
}

/// Deactivates a plug-in that is still active.
fn deactivate(plugin: &Plugin) {
    if plugin.is_valid() {
        let _ = plugin.deactivate();
    }
}

impl Protocol {
    /// The protocol over the LAN's sockets on `runtime`.
    fn start(runtime: NetHandle) -> Result<Self, Unusable> {
        let sockets = runtime.clone();
        Self::over(runtime, Box::new(move || Box::new(TokioHost::new(sockets.clone()))))
    }

    fn over(runtime: NetHandle, lan: Box<LanSockets>) -> Result<Self, Unusable> {
        let plugin = activated(lan());
        if !plugin.is_valid() {
            return Err(Unusable);
        }
        Ok(Self { runtime, lan, session: Mutex::new(Session { plugin, chosen: false, next: None }) })
    }

    /// The runtime the game's networking runs on.
    pub fn runtime(&self) -> &NetHandle {
        &self.runtime
    }

    /// The current session's plug-in.
    pub fn plugin(&self) -> Arc<Plugin> {
        self.session.lock().plugin.clone()
    }

    /// Chooses the socket layer of the next network session: the plug-in the next [`Self::begin_session`] answers
    /// runs over `host` instead of the LAN's sockets. Once only; the session after is a LAN one again. The lobby's
    /// Internet games pass a [`RelayHost`](crate::net::relay_host::RelayHost) here
    /// ([`crate::net::relay_host::install`]) when the launch arrives, before the game creates its lockstep server or
    /// client.
    pub fn select_next_host(&self, host: Box<dyn Host>) {
        let unused = self.session.lock().next.replace(host);
        drop(unused);
    }

    /// The plug-in of a session about to be made: a new one over the host chosen since the last, or over the LAN's
    /// sockets after a session with a chosen one. LAN sessions in a row keep theirs.
    pub fn begin_session(&self) -> Arc<Plugin> {
        let (old, next) = {
            let mut session = self.session.lock();
            let next = session.next.take();
            if next.is_none() && !session.chosen {
                return session.plugin.clone();
            }
            (session.plugin.clone(), next)
        };
        let chosen = next.is_some();
        deactivate(&old);
        let plugin = activated(next.unwrap_or_else(|| (self.lan)()));
        let mut session = self.session.lock();
        session.plugin = plugin.clone();
        session.chosen = chosen;
        plugin
    }

    /// Ends the use of a host [`Self::select_next_host`] chose, once its session is over (the game's network objects
    /// deleted): the plug-in goes back to the LAN's sockets, and the chosen host is dropped with its last user (a
    /// relay closes). A host chosen but not yet used is dropped too. Nothing else happens on LAN sessions.
    pub fn end_chosen_host(&self) {
        let (unused, was_chosen) = {
            let mut session = self.session.lock();
            (session.next.take(), std::mem::take(&mut session.chosen))
        };
        drop(unused);
        if was_chosen {
            let plugin = activated((self.lan)());
            let old = std::mem::replace(&mut self.session.lock().plugin, plugin);
            deactivate(&old);
        }
    }

    /// Ends the protocol: its plug-in deactivated.
    fn stop(&self) {
        deactivate(&self.plugin());
    }
}

/// The game's protocol, between [`initialize`] and [`shutdown`]. The one process-wide value of the network engine:
/// the engine's shutdown list, the lobby's launch and the LLM calls reach it without a session.
static PROTOCOL: Mutex<Option<Arc<Protocol>>> = Mutex::new(None);

/// `NEInitialize`: the protocol started on `runtime`, its shutdown on the engine's shutdown list.
pub fn initialize(runtime: NetHandle) -> Result<(), Unusable> {
    let protocol = Protocol::start(runtime)?;
    ee_base::util::system::register_shutdown(|_forced| shutdown());
    *PROTOCOL.lock() = Some(Arc::new(protocol));
    Ok(())
}

/// The game's protocol; `None` before [`initialize`] and after [`shutdown`].
pub fn current() -> Option<Arc<Protocol>> {
    PROTOCOL.lock().clone()
}

/// `NEShutdown`.
pub fn shutdown() {
    let ended = PROTOCOL.lock().take();
    if let Some(protocol) = ended {
        protocol.stop();
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::runtime::NetRuntime;
    use ee_net_tcp::host::{Adapter, Event, Sock, SocketError, SocketKind, SocketResult};
    use std::net::{Ipv4Addr, SocketAddrV4};

    type Log = Arc<Mutex<Vec<String>>>;

    /// A socket layer that logs its start, its end and its drop.
    struct Fake {
        name: String,
        starts: bool,
        log: Log,
    }

    impl Fake {
        fn say(&self, what: &str) {
            self.log.lock().push(format!("{} {what}", self.name));
        }
    }

    impl Drop for Fake {
        fn drop(&mut self) {
            self.say("dropped");
        }
    }

    impl Host for Fake {
        fn startup(&self) -> SocketResult {
            self.say("startup");
            if self.starts {
                Ok(())
            } else {
                Err(SocketError::NetworkDown)
            }
        }
        fn cleanup(&self) -> SocketResult {
            self.say("cleanup");
            Ok(())
        }
        fn open(&self, _: SocketKind) -> SocketResult<Sock> {
            Ok(1)
        }
        fn close(&self, _: Sock) -> SocketResult {
            Ok(())
        }
        fn bind(&self, _: Sock, _: SocketAddrV4) -> SocketResult {
            Err(SocketError::NotASocket)
        }
        fn listen(&self, _: Sock, _: i32) -> SocketResult {
            Err(SocketError::NotASocket)
        }
        fn accept(&self, _: Sock) -> SocketResult<(Sock, SocketAddrV4)> {
            Err(SocketError::WouldBlock)
        }
        fn connect(&self, _: Sock, _: SocketAddrV4) -> SocketResult {
            Err(SocketError::NotASocket)
        }
        fn local_address(&self, _: Sock) -> SocketResult<SocketAddrV4> {
            Err(SocketError::NotASocket)
        }
        fn set_non_blocking(&self, _: Sock, _: bool) -> SocketResult {
            Err(SocketError::NotASocket)
        }
        fn set_broadcast(&self, _: Sock, _: bool) -> SocketResult {
            Err(SocketError::NotASocket)
        }
        fn send(&self, _: Sock, _: &[u8]) -> SocketResult<usize> {
            Err(SocketError::NotConnected)
        }
        fn recv(&self, _: Sock, _: &mut [u8]) -> SocketResult<usize> {
            Err(SocketError::NotConnected)
        }
        fn peek(&self, _: Sock, _: &mut [u8]) -> SocketResult<usize> {
            Err(SocketError::NotConnected)
        }
        fn send_to(&self, _: Sock, _: &[u8], _: SocketAddrV4) -> SocketResult<usize> {
            Err(SocketError::NotConnected)
        }
        fn recv_from(&self, _: Sock, _: &mut [u8]) -> SocketResult<(usize, SocketAddrV4)> {
            Err(SocketError::WouldBlock)
        }
        fn select_event(&self, _: Sock, _: &Event, _: u32) -> SocketResult {
            Err(SocketError::NotASocket)
        }
        fn host_name(&self) -> Option<Vec<u8>> {
            None
        }
        fn resolve_ipv4(&self, _: &[u8]) -> Vec<Ipv4Addr> {
            Vec::new()
        }
        fn reverse_lookup(&self, _: Ipv4Addr) -> Option<Vec<u8>> {
            None
        }
        fn parse_ipv4(&self, _: &[u8]) -> Option<Ipv4Addr> {
            None
        }
        fn adapters(&self, _: u32) -> Vec<Adapter> {
            Vec::new()
        }
        fn sleep_ms(&self, _: u32) {}
        fn time_ms(&self) -> u32 {
            0
        }
        fn port_offset(&self) -> i32 {
            0
        }
    }

    /// A plug-in never activated, over sockets that do nothing: for a host whose test makes no network call.
    pub(crate) fn unused_plugin() -> Arc<Plugin> {
        Arc::new(Tcp::new(fake("unused", false, &Log::default())))
    }

    fn fake(name: &str, starts: bool, log: &Log) -> Box<dyn Host> {
        Box::new(Fake { name: name.into(), starts, log: log.clone() })
    }

    /// A protocol whose LAN sockets are numbered in the order they are made.
    fn protocol(runtime: &NetRuntime, starts: bool) -> (Result<Protocol, Unusable>, Log) {
        let log = Log::default();
        let sockets = log.clone();
        let made = std::sync::atomic::AtomicU32::new(0);
        let lan = move || {
            let number = made.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
            fake(&format!("lan{number}"), starts, &sockets)
        };
        (Protocol::over(runtime.net_handle(), Box::new(lan)), log)
    }

    fn take(log: &Log) -> Vec<String> {
        std::mem::take(&mut *log.lock())
    }

    #[test]
    fn it_starts_and_stops_its_plug_in_once() {
        let runtime = NetRuntime::new().unwrap();
        let (protocol, log) = protocol(&runtime, true);
        let protocol = protocol.unwrap();
        assert!(protocol.plugin().is_valid());
        assert_eq!(take(&log), ["lan1 startup"]);
        protocol.stop();
        assert!(!protocol.plugin().is_valid());
        protocol.stop();
        assert_eq!(take(&log), ["lan1 cleanup"]);
    }

    #[test]
    fn unusable_sockets_are_no_protocol() {
        let runtime = NetRuntime::new().unwrap();
        let (protocol, log) = protocol(&runtime, false);
        assert_eq!(protocol.err(), Some(Unusable));
        assert_eq!(take(&log), ["lan1 startup", "lan1 dropped"], "never started, so never cleaned up");
    }

    #[test]
    fn lan_sessions_in_a_row_keep_their_plug_in() {
        let runtime = NetRuntime::new().unwrap();
        let (protocol, log) = protocol(&runtime, true);
        let protocol = protocol.unwrap();
        let first = protocol.plugin();
        assert!(Arc::ptr_eq(&first, &protocol.begin_session()));
        protocol.end_chosen_host();
        assert!(Arc::ptr_eq(&first, &protocol.begin_session()));
        assert_eq!(take(&log), ["lan1 startup"]);
    }

    #[test]
    fn a_chosen_host_serves_one_session() {
        let runtime = NetRuntime::new().unwrap();
        let (protocol, log) = protocol(&runtime, true);
        let protocol = protocol.unwrap();
        protocol.select_next_host(fake("relay", true, &log));
        assert_eq!(take(&log), ["lan1 startup"], "not used before a session begins");
        let relay = protocol.begin_session();
        assert!(Arc::ptr_eq(&relay, &protocol.plugin()));
        assert_eq!(take(&log), ["lan1 cleanup", "relay startup", "lan1 dropped"]);
        drop(relay);
        let lan = protocol.begin_session();
        assert!(lan.is_valid());
        assert_eq!(take(&log), ["relay cleanup", "lan2 startup", "relay dropped"]);
    }

    #[test]
    fn ending_a_chosen_host_closes_it_with_its_last_user() {
        let runtime = NetRuntime::new().unwrap();
        let (protocol, log) = protocol(&runtime, true);
        let protocol = protocol.unwrap();
        protocol.select_next_host(fake("relay", true, &log));
        let held = protocol.begin_session();
        take(&log);
        protocol.end_chosen_host();
        assert_eq!(take(&log), ["lan2 startup", "relay cleanup"]);
        assert!(!held.is_valid());
        drop(held);
        assert_eq!(take(&log), ["relay dropped"]);
        assert!(Arc::ptr_eq(&protocol.plugin(), &protocol.begin_session()), "a LAN session again");
        assert!(take(&log).is_empty());
    }

    #[test]
    fn a_host_chosen_but_not_used_is_dropped() {
        let runtime = NetRuntime::new().unwrap();
        let (protocol, log) = protocol(&runtime, true);
        let protocol = protocol.unwrap();
        take(&log);
        protocol.select_next_host(fake("first", true, &log));
        protocol.select_next_host(fake("second", true, &log));
        assert_eq!(take(&log), ["first dropped"]);
        protocol.end_chosen_host();
        assert_eq!(take(&log), ["second dropped"]);
    }
}

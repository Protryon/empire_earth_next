//! Host name, DNS resolution, and local network adapter enumeration.
//!
//! Replaces the host/address helpers formerly in `plat_sys/socket*.rs` without any legacy `PlatSocket` or
//! Winsock error-numbering machinery.

use std::io;
use std::net::{Ipv4Addr, SocketAddr, ToSocketAddrs};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

/// `(name, address, netmask)` of each adapter.
pub type Adapters = Vec<(String, Ipv4Addr, Ipv4Addr)>;

/// This machine's host name (`gethostname`).
pub fn host_name() -> Vec<u8> {
    gethostname::gethostname().to_string_lossy().into_owned().into_bytes()
}

/// A host name's unique IPv4 addresses, in the resolver's order; empty when it resolves to none
/// (as a name with a NUL in it does).
pub fn resolve_ipv4(name: &[u8]) -> Vec<Ipv4Addr> {
    // An empty name is no host (Windows' getaddrinfo would return local addresses for it).
    let found = std::str::from_utf8(name)
        .ok()
        .filter(|host| !host.is_empty())
        .and_then(|host| (host, 0u16).to_socket_addrs().ok());
    let mut addresses = Vec::new();
    for address in found.into_iter().flatten() {
        let SocketAddr::V4(v4) = address else { continue };
        if !addresses.contains(v4.ip()) {
            addresses.push(*v4.ip());
        }
    }
    addresses
}

/// Enumerates up, non-loopback IPv4 network adapters as `(description, address, netmask)`.
#[cfg(windows)]
pub fn adapters_ipv4() -> io::Result<Vec<(String, Ipv4Addr, Ipv4Addr)>> {
    let mut list = Vec::new();
    for interface in netdev::get_interfaces() {
        if interface.is_loopback() || !interface.is_up() {
            continue;
        }
        if let Some(net) = interface.ipv4.first() {
            let description = interface.description.clone().unwrap_or_else(|| interface.name.clone());
            list.push((description, net.addr(), net.netmask()));
        }
    }
    Ok(list)
}

/// Enumerates up, non-loopback IPv4 network adapters as `(interface_name, address, netmask)`.
#[cfg(unix)]
pub fn adapters_ipv4() -> io::Result<Vec<(String, Ipv4Addr, Ipv4Addr)>> {
    Ok(if_addrs::get_if_addrs()?
        .into_iter()
        .filter(|i| !i.is_loopback() && i.is_oper_up())
        .filter_map(|i| match i.addr {
            if_addrs::IfAddr::V4(v4) => Some((i.name, v4.ip, v4.netmask)),
            if_addrs::IfAddr::V6(_) => None,
        })
        .collect())
}

/// How long [`recent_adapters_ipv4`] gives the list it has before the system is asked again.
const ADAPTERS_FRESH: Duration = Duration::from_secs(5);

/// The adapters last read.
struct AdapterCache {
    list: Adapters,
    /// when they were read (`None`: never)
    read: Option<Instant>,
    /// a thread is reading them again
    reading: bool,
}

impl AdapterCache {
    /// The list, read here only the first time, and whether the caller must have it read again.
    fn get(&mut self, now: Instant, read: impl FnOnce() -> Adapters) -> (Adapters, bool) {
        let Some(last) = self.read else {
            self.list = read();
            self.read = Some(now);
            return (self.list.clone(), false);
        };
        let again = !self.reading && now.saturating_duration_since(last) >= ADAPTERS_FRESH;
        self.reading |= again;
        (self.list.clone(), again)
    }

    /// The list read again (`None`: that failed, and the last one stays).
    fn renew(&mut self, now: Instant, list: Option<Adapters>) {
        if let Some(list) = list {
            self.list = list;
        }
        self.read = Some(now);
        self.reading = false;
    }
}

static ADAPTERS: Mutex<AdapterCache> = Mutex::new(AdapterCache { list: Vec::new(), read: None, reading: false });

/// [`adapters_ipv4`] for callers that ask all the time, such as the LAN lobby's screens: asking the system each time kept
/// a core half busy. Only the first call waits for the system; when the list is old, a thread reads it again.
pub fn recent_adapters_ipv4() -> Adapters {
    let cache = || ADAPTERS.lock().unwrap_or_else(PoisonError::into_inner);
    let (list, again) = cache().get(Instant::now(), || adapters_ipv4().unwrap_or_default());
    if again {
        let read = move || {
            let list = adapters_ipv4().ok();
            cache().renew(Instant::now(), list);
        };
        if std::thread::Builder::new().name("ee-net-adapters".into()).spawn(read).is_err() {
            cache().renew(Instant::now(), None);
        }
    }
    list
}

/// Up to `max` up, non-loopback IPv4 adapters as `(description_bytes, network_order_addr, network_order_mask)`.
pub fn adapters(max: u32) -> Vec<(Vec<u8>, u32, u32)> {
    let Ok(list) = adapters_ipv4() else {
        return Vec::new();
    };
    list.into_iter()
        .take(max as usize)
        .map(|(description, address, netmask)| {
            (description.into_bytes(), u32::from_ne_bytes(address.octets()), u32::from_ne_bytes(netmask.octets()))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn host_name_and_resolve_loopback() {
        assert!(!host_name().is_empty());
        assert_eq!(resolve_ipv4(b"127.0.0.1"), [Ipv4Addr::LOCALHOST]);
        assert!(resolve_ipv4(b"").is_empty());
        assert!(resolve_ipv4(b"no-such-host.invalid").is_empty());
        assert!(resolve_ipv4(b"127.0.0.1\0").is_empty());
    }

    #[test]
    fn the_adapters_are_read_once_and_then_renewed_in_the_background() {
        let adapter =
            |last| vec![("en0".to_owned(), Ipv4Addr::new(192, 168, 1, last), Ipv4Addr::new(255, 255, 255, 0))];
        let asked_again = || -> Adapters { panic!("the system was asked in the caller's thread") };
        let mut cache = AdapterCache { list: Vec::new(), read: None, reading: false };
        let start = Instant::now();
        assert_eq!(cache.get(start, || adapter(1)), (adapter(1), false));
        assert_eq!(cache.get(start + ADAPTERS_FRESH / 2, asked_again), (adapter(1), false));
        // old: one caller has it read again, and all get the last list until then
        let old = start + ADAPTERS_FRESH;
        assert_eq!(cache.get(old, asked_again), (adapter(1), true));
        assert_eq!(cache.get(old, asked_again), (adapter(1), false));
        cache.renew(old, Some(adapter(2)));
        assert_eq!(cache.get(old, asked_again), (adapter(2), false));
        // a failed read keeps the list, and the next one is due as usual
        let older = old + ADAPTERS_FRESH;
        assert!(cache.get(older, asked_again).1);
        cache.renew(older, None);
        assert_eq!(cache.get(older, asked_again), (adapter(2), false));
        assert!(cache.get(older + ADAPTERS_FRESH, asked_again).1);
    }

    #[test]
    fn a_computer_without_adapters_is_not_asked_every_time() {
        let mut cache = AdapterCache { list: Vec::new(), read: None, reading: false };
        let start = Instant::now();
        assert_eq!(cache.get(start, Vec::new), (Vec::new(), false));
        assert_eq!(cache.get(start, || panic!("asked again")), (Vec::new(), false));
    }
}

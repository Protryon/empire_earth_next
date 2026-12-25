//! Host name, DNS resolution, and local network adapter enumeration.
//!
//! Replaces the host/address helpers formerly in `plat_sys/socket*.rs` without any legacy `PlatSocket` or
//! Winsock error-numbering machinery.

use std::io;
use std::net::{Ipv4Addr, SocketAddr, ToSocketAddrs};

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
}

//! Host name, IPv4 parsing/formatting, DNS resolution, reverse lookup, and local network adapter enumeration.
//!
//! Replaces the host/address helpers formerly in `plat_sys/socket*.rs` without any legacy `PlatSocket` or
//! Winsock error-numbering machinery.

use std::ffi::CStr;
use std::io;
use std::net::{Ipv4Addr, SocketAddr, ToSocketAddrs};

/// The value `inet_addr` gave for a text that is no address (`INADDR_NONE`), for callers that keep that sentinel.
pub const INADDR_NONE: u32 = 0xFFFF_FFFF;

/// This machine's host name (`gethostname`).
pub fn host_name() -> Vec<u8> {
    gethostname::gethostname().to_string_lossy().into_owned().into_bytes()
}

/// A host name's unique IPv4 addresses in network byte order, in the resolver's order (the text up to a NUL); empty
/// when it resolves to none.
pub fn resolve_ipv4(name: &[u8]) -> Vec<u32> {
    let end = name.iter().position(|&b| b == 0).unwrap_or(name.len());
    // An empty name is no host (Windows' getaddrinfo would return local addresses for it).
    let found = std::str::from_utf8(&name[..end])
        .ok()
        .filter(|host| !host.is_empty())
        .and_then(|host| (host, 0u16).to_socket_addrs().ok());
    let mut addresses = Vec::new();
    for address in found.into_iter().flatten() {
        let SocketAddr::V4(v4) = address else { continue };
        let address = u32::from_ne_bytes(v4.ip().octets());
        if !addresses.contains(&address) {
            addresses.push(address);
        }
    }
    addresses
}

/// The name of a network-order IPv4 address (`getnameinfo` with `NI_NAMEREQD`); None when it has none.
pub fn reverse_lookup(address: u32) -> Option<Vec<u8>> {
    let mut host = [0u8; 1025]; // NI_MAXHOST
    if !name_of_ipv4(address, &mut host) {
        return None;
    }
    Some(CStr::from_bytes_until_nul(&host).map_or(&[][..], CStr::to_bytes).to_vec())
}

#[cfg(unix)]
fn name_of_ipv4(address: u32, host: &mut [u8]) -> bool {
    // SAFETY: `sockaddr_in` is plain data (zero is valid) and lives through the call with its own size;
    // `getnameinfo` writes at most `host.len()` bytes; no service is asked for (null, 0)
    unsafe {
        let mut native: libc::sockaddr_in = std::mem::zeroed();
        #[cfg(target_vendor = "apple")]
        {
            native.sin_len = std::mem::size_of::<libc::sockaddr_in>() as u8;
        }
        native.sin_family = libc::AF_INET as libc::sa_family_t;
        native.sin_port = 0;
        native.sin_addr.s_addr = address;
        libc::getnameinfo(
            (&raw const native).cast(),
            std::mem::size_of::<libc::sockaddr_in>() as libc::socklen_t,
            host.as_mut_ptr().cast(),
            host.len() as _,
            std::ptr::null_mut(),
            0,
            libc::NI_NAMEREQD,
        ) == 0
    }
}

#[cfg(windows)]
fn name_of_ipv4(address: u32, host: &mut [u8]) -> bool {
    use windows_sys::Win32::Networking::WinSock::{getnameinfo, AF_INET, IN_ADDR, IN_ADDR_0, NI_NAMEREQD, SOCKADDR_IN};
    let native = SOCKADDR_IN {
        sin_family: AF_INET,
        sin_port: 0,
        sin_addr: IN_ADDR { S_un: IN_ADDR_0 { S_addr: address } },
        sin_zero: [0; 8],
    };
    let at: *const SOCKADDR_IN = &native;
    // SAFETY: the address lives through the call with its own size; `getnameinfo` writes at most `host.len()` bytes;
    // no service is asked for (null, 0). Without Winsock started it only fails
    unsafe {
        getnameinfo(
            at.cast(),
            std::mem::size_of::<SOCKADDR_IN>() as i32,
            host.as_mut_ptr(),
            host.len() as u32,
            std::ptr::null_mut(),
            0,
            NI_NAMEREQD as i32,
        ) == 0
    }
}

/// A dotted IPv4 address ("a.b.c.d", surrounding ASCII whitespace allowed, the text up to a NUL) in network byte
/// order; None when the text is not one.
pub fn parse_ipv4(text: &[u8]) -> Option<u32> {
    let end = text.iter().position(|&b| b == 0).unwrap_or(text.len());
    std::str::from_utf8(&text[..end])
        .ok()
        .and_then(|t| t.trim_matches(|c: char| c.is_ascii_whitespace()).parse::<Ipv4Addr>().ok())
        .map(|a| u32::from_ne_bytes(a.octets()))
}

/// Formats a network-order IPv4 address as `"a.b.c.d"`.
pub fn format_ipv4(address: u32) -> Vec<u8> {
    Ipv4Addr::from(address.to_ne_bytes()).to_string().into_bytes()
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
    fn parse_and_format_ipv4() {
        let lo = 0x7F00_0001u32.to_be();
        assert_eq!(parse_ipv4(b"127.0.0.1"), Some(lo));
        assert_eq!(parse_ipv4(b"  127.0.0.1\t"), Some(lo));
        assert_eq!(parse_ipv4(b"127.0.0.1\0junk"), Some(lo));
        assert_eq!(format_ipv4(lo), b"127.0.0.1");
        for bad in [&b""[..], b"127.1", b"256.0.0.1", b"not-an-ip"] {
            assert_eq!(parse_ipv4(bad), None);
        }
    }

    #[test]
    fn host_name_and_resolve_loopback() {
        assert!(!host_name().is_empty());
        assert_eq!(resolve_ipv4(b"127.0.0.1"), [0x7F00_0001u32.to_be()]);
        assert!(resolve_ipv4(b"").is_empty());
        assert!(resolve_ipv4(b"no-such-host.invalid").is_empty());
    }

    #[test]
    fn reverse_lookup_has_no_nul() {
        // On some minimal containers 127.0.0.1 may or may not have a reverse entry.
        if let Some(name) = reverse_lookup(0x7F00_0001u32.to_be()) {
            assert!(!name.contains(&0));
        }
    }
}

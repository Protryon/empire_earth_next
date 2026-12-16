//! The client's address: the socket peer, or, behind a trusted reverse proxy, the address the proxy reports.
//!
//! Without `EE_LOBBY_TRUSTED_PROXY` the peer address is the client's and forwarding headers are ignored (anyone can
//! send them). With it, a request whose peer is one of the trusted networks is taken from `CF-Connecting-IP` when
//! present, else from the last hop of `X-Forwarded-For` that is not itself a trusted proxy.

use std::convert::Infallible;
use std::fmt;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::str::FromStr;

use axum::extract::{ConnectInfo, FromRequestParts};
use axum::http::request::Parts;
use axum::http::{Extensions, HeaderMap};

use crate::state::AppState;

/// Cloudflare's published edge ranges (<https://www.cloudflare.com/ips-v4> and <https://www.cloudflare.com/ips-v6>,
/// also `GET https://api.cloudflare.com/client/v4/ips`), as of 2026-12. They change rarely; to refresh, replace this
/// list with those two files' lines. `EE_LOBBY_TRUSTED_PROXY=cloudflare` trusts them.
pub const CLOUDFLARE_RANGES: &[&str] = &[
    "173.245.48.0/20",
    "103.21.244.0/22",
    "103.22.200.0/22",
    "103.31.4.0/22",
    "141.101.64.0/18",
    "108.162.192.0/18",
    "190.93.240.0/20",
    "188.114.96.0/20",
    "197.234.240.0/22",
    "198.41.128.0/17",
    "162.158.0.0/15",
    "104.16.0.0/13",
    "104.24.0.0/14",
    "172.64.0.0/13",
    "131.0.72.0/22",
    "2400:cb00::/32",
    "2606:4700::/32",
    "2803:f800::/32",
    "2405:b500::/32",
    "2405:8100::/32",
    "2a06:98c0::/29",
    "2c0f:f248::/32",
];

/// An IP network (`10.0.0.0/8`, `2606:4700::/32`; a bare address is one host).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IpNet {
    addr: IpAddr,
    prefix: u8,
}

impl IpNet {
    pub fn contains(&self, ip: IpAddr) -> bool {
        match (self.addr, ip.to_canonical()) {
            (IpAddr::V4(net), IpAddr::V4(ip)) => {
                masked(u32::from(net).into(), 32, self.prefix) == masked(u32::from(ip).into(), 32, self.prefix)
            }
            (IpAddr::V6(net), IpAddr::V6(ip)) => {
                masked(net.into(), 128, self.prefix) == masked(ip.into(), 128, self.prefix)
            }
            _ => false,
        }
    }
}

/// `bits` (a `width`-bit address) with all but the first `prefix` bits cleared.
fn masked(bits: u128, width: u8, prefix: u8) -> u128 {
    if prefix == 0 {
        0
    } else {
        bits >> (width - prefix)
    }
}

impl FromStr for IpNet {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let (addr, prefix) = text.split_once('/').map_or((text, None), |(addr, prefix)| (addr, Some(prefix)));
        let addr: IpAddr = addr.trim().parse().map_err(|error| format!("{text:?}: {error}"))?;
        let addr = addr.to_canonical();
        let width = if addr.is_ipv4() { 32 } else { 128 };
        let prefix = match prefix {
            Some(prefix) => prefix.trim().parse::<u8>().map_err(|error| format!("{text:?}: {error}"))?,
            None => width,
        };
        if prefix > width {
            return Err(format!("{text:?}: the prefix is longer than the address"));
        }
        Ok(Self { addr, prefix })
    }
}

impl fmt::Display for IpNet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.addr, self.prefix)
    }
}

/// The reverse proxies whose forwarding headers are believed (none by default).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TrustedProxies {
    nets: Vec<IpNet>,
}

impl TrustedProxies {
    /// No proxy is trusted: the peer address is the client's.
    pub fn none() -> Self {
        Self::default()
    }

    /// Cloudflare's edge ([`CLOUDFLARE_RANGES`]).
    pub fn cloudflare() -> Self {
        Self { nets: CLOUDFLARE_RANGES.iter().map(|range| range.parse().expect("a valid embedded range")).collect() }
    }

    pub fn is_empty(&self) -> bool {
        self.nets.is_empty()
    }

    pub fn includes_cloudflare(&self) -> bool {
        Self::cloudflare().nets.iter().all(|net| self.nets.contains(net))
    }

    pub fn contains(&self, ip: IpAddr) -> bool {
        self.nets.iter().any(|net| net.contains(ip))
    }

    /// The client's address for a request from `peer` with `headers`.
    pub fn client_ip(&self, peer: IpAddr, headers: &HeaderMap) -> IpAddr {
        let peer = peer.to_canonical();
        if !self.contains(peer) {
            return peer;
        }
        let header_ip = |name: &str| headers.get(name)?.to_str().ok()?.trim().parse::<IpAddr>().ok();
        if let Some(ip) = header_ip("cf-connecting-ip") {
            return ip.to_canonical();
        }
        // Every X-Forwarded-For header, in order, as one list: the right end is the hop nearest to us.
        let hops: Vec<IpAddr> = headers
            .get_all("x-forwarded-for")
            .iter()
            .filter_map(|value| value.to_str().ok())
            .flat_map(|value| value.split(','))
            .filter_map(|hop| hop.trim().parse::<IpAddr>().ok())
            .map(|ip| ip.to_canonical())
            .collect();
        hops.iter().rev().copied().find(|ip| !self.contains(*ip)).or_else(|| hops.first().copied()).unwrap_or(peer)
    }
}

impl FromStr for TrustedProxies {
    type Err = String;

    /// A comma-separated list of networks; `cloudflare` stands for Cloudflare's ranges.
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let mut nets = Vec::new();
        for item in text.split(',').map(str::trim).filter(|item| !item.is_empty()) {
            if item.eq_ignore_ascii_case("cloudflare") {
                nets.extend(Self::cloudflare().nets);
            } else {
                nets.push(item.parse()?);
            }
        }
        Ok(Self { nets })
    }
}

/// The client's address (see the module). A request without a peer address (an in-process call) is `0.0.0.0`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ClientAddr(pub IpAddr);

impl ClientAddr {
    /// The address of a request, from its extensions (the peer, `ConnectInfo`) and headers.
    pub fn of(extensions: &Extensions, headers: &HeaderMap, proxies: &TrustedProxies) -> Self {
        if let Some(known) = extensions.get::<Self>() {
            return *known;
        }
        let peer = extensions
            .get::<ConnectInfo<SocketAddr>>()
            .map_or(IpAddr::V4(Ipv4Addr::UNSPECIFIED), |ConnectInfo(addr)| addr.ip());
        Self(proxies.client_ip(peer, headers))
    }
}

impl fmt::Display for ClientAddr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl FromRequestParts<AppState> for ClientAddr {
    type Rejection = Infallible;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, Self::Rejection> {
        Ok(Self::of(&parts.extensions, &parts.headers, &state.config.trusted_proxies))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ip(text: &str) -> IpAddr {
        text.parse().unwrap()
    }

    fn headers(pairs: &[(&'static str, &str)]) -> HeaderMap {
        let mut headers = HeaderMap::new();
        for (name, value) in pairs {
            headers.append(*name, value.parse().unwrap());
        }
        headers
    }

    #[test]
    fn networks_match_by_prefix() {
        let net: IpNet = "10.1.0.0/16".parse().unwrap();
        assert!(net.contains(ip("10.1.200.3")) && !net.contains(ip("10.2.0.1")));
        assert!(net.contains(ip("::ffff:10.1.0.9")), "an IPv4-mapped peer is its IPv4 address");
        let host: IpNet = "2606:4700::1".parse().unwrap();
        assert!(host.contains(ip("2606:4700::1")) && !host.contains(ip("2606:4700::2")));
        assert!("0.0.0.0/0".parse::<IpNet>().unwrap().contains(ip("8.8.8.8")));
        assert!("10.0.0.0/33".parse::<IpNet>().is_err());
        assert!("nonsense".parse::<TrustedProxies>().is_err());
    }

    #[test]
    fn cloudflare_ranges_parse() {
        let proxies: TrustedProxies = "cloudflare, 127.0.0.1".parse().unwrap();
        assert!(proxies.includes_cloudflare());
        assert!(proxies.contains(ip("104.16.1.1")) && proxies.contains(ip("2a06:98c7::1")));
        assert!(proxies.contains(ip("127.0.0.1")) && !proxies.contains(ip("127.0.0.2")));
    }

    #[test]
    fn headers_count_only_from_a_trusted_peer() {
        let forwarded = headers(&[("cf-connecting-ip", "198.51.100.7"), ("x-forwarded-for", "203.0.113.1")]);
        assert_eq!(TrustedProxies::none().client_ip(ip("192.0.2.1"), &forwarded), ip("192.0.2.1"));
        let proxies: TrustedProxies = "192.0.2.0/24".parse().unwrap();
        assert_eq!(proxies.client_ip(ip("203.0.113.9"), &forwarded), ip("203.0.113.9"), "an untrusted peer");
        assert_eq!(proxies.client_ip(ip("192.0.2.1"), &forwarded), ip("198.51.100.7"), "CF-Connecting-IP first");
    }

    #[test]
    fn forwarded_for_takes_the_last_untrusted_hop() {
        let proxies: TrustedProxies = "192.0.2.0/24".parse().unwrap();
        // The client forged the first entry; the trusted proxy appended the address it saw, then another proxy.
        let forwarded = headers(&[("x-forwarded-for", "1.2.3.4, 198.51.100.7"), ("x-forwarded-for", "192.0.2.50")]);
        assert_eq!(proxies.client_ip(ip("192.0.2.1"), &forwarded), ip("198.51.100.7"));
        let all_trusted = headers(&[("x-forwarded-for", "192.0.2.8, 192.0.2.9")]);
        assert_eq!(proxies.client_ip(ip("192.0.2.1"), &all_trusted), ip("192.0.2.8"));
        assert_eq!(proxies.client_ip(ip("192.0.2.1"), &HeaderMap::new()), ip("192.0.2.1"), "no header: the peer");
    }
}

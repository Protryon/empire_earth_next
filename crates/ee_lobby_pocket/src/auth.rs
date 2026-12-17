//! Who is asking: the [`Caller`] behind a LAN session token, and the connection's addresses ([`Peer`]).

use std::net::{IpAddr, SocketAddr};

use axum::extract::connect_info::Connected;
use axum::extract::{ConnectInfo, FromRequestParts};
use axum::http::header::AUTHORIZATION;
use axum::http::request::Parts;
use axum::serve::IncomingStream;
use ee_lobby_api::ProblemCode;
use ee_lobby_rooms::Member;
use tokio::net::TcpListener;

use crate::error::ApiError;
use crate::state::Pocket;

/// A connection's two ends: the player's address and the host's address as the player reached it (the launch's
/// `direct.host`).
#[derive(Debug, Clone, Copy)]
pub(crate) struct Peer {
    pub local: Option<SocketAddr>,
}

impl Connected<IncomingStream<'_, TcpListener>> for Peer {
    fn connect_info(stream: IncomingStream<'_, TcpListener>) -> Self {
        Self { local: stream.io().local_addr().ok() }
    }
}

/// The host's address as the request's connection reached it (loopback when unknown).
pub(crate) fn reached_ip(parts: &Parts) -> IpAddr {
    let local = parts.extensions.get::<ConnectInfo<Peer>>().and_then(|ConnectInfo(peer)| peer.local);
    local.map_or(IpAddr::V4(std::net::Ipv4Addr::LOCALHOST), |address| canonical(address.ip()))
}

/// An IPv4 address mapped into IPv6 (a dual-stack listener) as the IPv4 address.
fn canonical(ip: IpAddr) -> IpAddr {
    match ip {
        IpAddr::V6(v6) => v6.to_ipv4_mapped().map_or(ip, IpAddr::V4),
        ip => ip,
    }
}

/// The bearer secret of a request, if it has one.
fn bearer(parts: &Parts) -> Option<&str> {
    let value = parts.headers.get(AUTHORIZATION)?.to_str().ok()?;
    let (scheme, token) = value.split_once(' ')?;
    scheme.eq_ignore_ascii_case("bearer").then_some(token.trim()).filter(|token| !token.is_empty())
}

/// The member a request comes from (a valid `Authorization: Bearer` LAN session token), and the host's address as
/// its connection reached it.
pub(crate) struct Caller {
    pub member: Member,
    pub reached: IpAddr,
}

impl FromRequestParts<Pocket> for Caller {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, pocket: &Pocket) -> Result<Self, Self::Rejection> {
        let token = bearer(parts).ok_or(ProblemCode::Unauthorized)?;
        let member = pocket.member_of_token(token).ok_or(ProblemCode::Unauthorized)?;
        Ok(Self { member, reached: reached_ip(parts) })
    }
}

/// The host's address as an anonymous request's connection reached it.
pub(crate) struct Reached(pub IpAddr);

impl<S: Send + Sync> FromRequestParts<S> for Reached {
    type Rejection = std::convert::Infallible;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        Ok(Self(reached_ip(parts)))
    }
}

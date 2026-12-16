//! Opening the relay's WebSocket: the URL check (`ws://` only to loopback), TCP, rustls, the upgrade and its
//! refusal.

use std::sync::Arc;

use ee_lobby_api::relay::{HEADER_LEN, MAX_PAYLOAD};
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::TcpStream;
use tokio_rustls::rustls::pki_types::ServerName;
use tokio_rustls::rustls::{ClientConfig, RootCertStore};
use tokio_rustls::TlsConnector;
use tokio_tungstenite::tungstenite::protocol::WebSocketConfig;
use tokio_tungstenite::tungstenite::Error as WsError;
use tokio_tungstenite::WebSocketStream;
use url::{Host, Url};

use super::{RelayError, RelayOptions};

/// A byte stream the WebSocket runs on: plain TCP (loopback) or TLS.
pub(super) trait Io: AsyncRead + AsyncWrite + Unpin + Send {}

impl<T: AsyncRead + AsyncWrite + Unpin + Send> Io for T {}

pub(super) type Socket = WebSocketStream<Box<dyn Io>>;

/// Connects to `relay` with `ticket` and upgrades.
pub(super) async fn open(relay: &Url, ticket: &str, options: &RelayOptions) -> Result<Socket, RelayError> {
    let mut url = relay.clone();
    let secure = match url.scheme() {
        "wss" | "https" => true,
        "ws" | "http" => false,
        other => return Err(RelayError::Url(format!("scheme {other:?} is not ws or wss"))),
    };
    let host = url.host().ok_or_else(|| RelayError::Url("no host".to_owned()))?.to_owned();
    if !secure && !is_loopback(&host) {
        return Err(RelayError::Url(format!("ws:// to {host}, which is not loopback; use wss://")));
    }
    let port = url.port_or_known_default().unwrap_or(if secure { 443 } else { 80 });
    // A WebSocket URL is ws/wss whatever the launch wrote (an https:// relay URL is fine).
    url.set_scheme(if secure { "wss" } else { "ws" }).map_err(|()| RelayError::Url("bad scheme".to_owned()))?;
    url.query_pairs_mut().append_pair("ticket", ticket);

    let tcp = match &host {
        Host::Domain(name) => TcpStream::connect((name.as_str(), port)).await,
        Host::Ipv4(ip) => TcpStream::connect((*ip, port)).await,
        Host::Ipv6(ip) => TcpStream::connect((*ip, port)).await,
    }
    .map_err(RelayError::Io)?;
    let _ = tcp.set_nodelay(true);
    let stream: Box<dyn Io> = if secure {
        let config = match &options.tls {
            Some(config) => Arc::clone(config),
            None => default_tls()?,
        };
        let name = match &host {
            Host::Domain(name) => ServerName::try_from(name.clone()),
            Host::Ipv4(ip) => Ok(ServerName::from(std::net::IpAddr::V4(*ip))),
            Host::Ipv6(ip) => Ok(ServerName::from(std::net::IpAddr::V6(*ip))),
        }
        .map_err(|error| RelayError::Tls(error.to_string()))?;
        let tls =
            TlsConnector::from(config).connect(name, tcp).await.map_err(|error| RelayError::Tls(error.to_string()))?;
        Box::new(tls)
    } else {
        Box::new(tcp)
    };

    let limit = Some(HEADER_LEN + MAX_PAYLOAD);
    let config = WebSocketConfig::default().max_message_size(limit).max_frame_size(limit);
    match tokio_tungstenite::client_async_with_config(url.as_str(), stream, Some(config)).await {
        Ok((socket, _)) => Ok(socket),
        Err(WsError::Http(response)) => {
            let problem = response.body().as_deref().and_then(|body| serde_json::from_slice(body).ok());
            Err(RelayError::Refused { status: response.status().as_u16(), problem })
        }
        Err(error) => Err(RelayError::WebSocket(error.to_string())),
    }
}

fn is_loopback(host: &Host<String>) -> bool {
    match host {
        Host::Domain(name) => name.eq_ignore_ascii_case("localhost"),
        Host::Ipv4(ip) => ip.is_loopback(),
        Host::Ipv6(ip) => ip.is_loopback() || ip.to_ipv4_mapped().is_some_and(|ip| ip.is_loopback()),
    }
}

/// rustls on ring, the webpki roots, TLS 1.2 and 1.3.
// rustls deprecates its ring provider for lacking post-quantum key exchange; the workspace uses ring, never aws-lc-rs
// (as reqwest does here).
#[allow(deprecated)]
fn default_tls() -> Result<Arc<ClientConfig>, RelayError> {
    let roots = RootCertStore { roots: webpki_roots::TLS_SERVER_ROOTS.to_vec() };
    let config = ClientConfig::builder_with_provider(Arc::new(tokio_rustls::rustls::crypto::ring::default_provider()))
        .with_safe_default_protocol_versions()
        .map_err(|error| RelayError::Tls(error.to_string()))?
        .with_root_certificates(roots)
        .with_no_client_auth();
    Ok(Arc::new(config))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_loopback_may_be_plain() {
        for (host, loopback) in [
            ("http://127.0.0.1/", true),
            ("http://127.8.0.1/", true),
            ("http://[::1]/", true),
            ("http://[::ffff:127.0.0.1]/", true),
            ("http://localhost/", true),
            ("http://LOCALHOST/", true),
            ("http://10.0.0.1/", false),
            ("http://[::2]/", false),
            ("http://localhost.example.org/", false),
        ] {
            let url = Url::parse(host).unwrap();
            assert_eq!(is_loopback(&url.host().unwrap().to_owned()), loopback, "{host}");
        }
    }

    #[tokio::test]
    async fn plain_ws_elsewhere_is_refused() {
        let url = Url::parse("ws://192.0.2.1/v1/games/gameAAAA/relay").unwrap();
        assert!(matches!(open(&url, "t", &RelayOptions::default()).await, Err(RelayError::Url(_))));
        let url = Url::parse("ftp://127.0.0.1/").unwrap();
        assert!(matches!(open(&url, "t", &RelayOptions::default()).await, Err(RelayError::Url(_))));
    }

    #[test]
    fn the_default_tls_builds() {
        assert!(default_tls().is_ok());
    }
}

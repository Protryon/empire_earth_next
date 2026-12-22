//! Metrics in the Prometheus text format (`GET /metrics`), written by hand: request counts by route and status,
//! open event streams, relay connections, games by status and the rate limiter's buckets.
//!
//! Off by default (`EE_LOBBY_METRICS`): `main` serves `/metrics` on the service's own listener, an address serves
//! it (with `/healthz` and `/readyz`) on a separate admin listener ([`admin_routes`]), which should not be public.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::net::SocketAddr;
use std::str::FromStr;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use axum::extract::{MatchedPath, Request, State};
use axum::http::header;
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;

use crate::state::AppState;

/// Where `/metrics` is served.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MetricsExposure {
    /// Not served (the default).
    #[default]
    Off,
    /// On the service's listener (behind a public proxy, block `/metrics` there).
    Main,
    /// On a separate admin listener.
    Listen(SocketAddr),
}

impl FromStr for MetricsExposure {
    type Err = String;

    /// `off`, `main` or an address (`127.0.0.1:9090`).
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        match text.trim() {
            "" | "off" => Ok(Self::Off),
            "main" => Ok(Self::Main),
            address => address.parse().map(Self::Listen).map_err(|error| format!("{text:?}: {error}")),
        }
    }
}

/// The counters (one per server, in [`AppState`]). Cheap to clone.
#[derive(Clone, Default)]
pub struct Metrics {
    inner: Arc<Inner>,
}

#[derive(Default)]
struct Inner {
    /// (method, route template, status) -> count.
    requests: Mutex<BTreeMap<(String, String, u16), u64>>,
    event_streams: AtomicU64,
}

/// Counts an open event stream while it lives.
pub struct StreamGauge(Metrics);

impl Drop for StreamGauge {
    fn drop(&mut self) {
        self.0.inner.event_streams.fetch_sub(1, Ordering::Relaxed);
    }
}

impl Metrics {
    /// An event stream opened; it counts until the gauge is dropped.
    pub fn stream_opened(&self) -> StreamGauge {
        self.inner.event_streams.fetch_add(1, Ordering::Relaxed);
        StreamGauge(self.clone())
    }

    pub fn event_streams(&self) -> u64 {
        self.inner.event_streams.load(Ordering::Relaxed)
    }

    fn record(&self, method: &str, route: &str, status: u16) {
        let mut requests = self.inner.requests.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        *requests.entry((method.to_owned(), route.to_owned(), status)).or_default() += 1;
    }
}

/// The middleware that counts every request by its route template (`unmatched` for none, so ids never become
/// labels) and status.
pub async fn track(State(state): State<AppState>, request: Request, next: Next) -> Response {
    let method = request.method().as_str().to_owned();
    let route = request.extensions().get::<MatchedPath>().map_or("unmatched", MatchedPath::as_str).to_owned();
    let response = next.run(request).await;
    state.metrics.record(&method, &route, response.status().as_u16());
    response
}

/// A label value, escaped.
fn label(value: &str) -> String {
    value.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n")
}

/// The exposition text.
pub fn render(state: &AppState) -> String {
    let mut out = String::new();
    out.push_str("# HELP ee_lobby_http_requests_total HTTP requests by route and status.\n");
    out.push_str("# TYPE ee_lobby_http_requests_total counter\n");
    let requests = state.metrics.inner.requests.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).clone();
    for ((method, route, status), count) in requests {
        let (method, route) = (label(&method), label(&route));
        let _ = writeln!(
            out,
            "ee_lobby_http_requests_total{{method=\"{method}\",route=\"{route}\",status=\"{status}\"}} {count}"
        );
    }
    let gauge = |out: &mut String, name: &str, help: &str, value: u64| {
        let _ = write!(out, "# HELP {name} {help}\n# TYPE {name} gauge\n{name} {value}\n");
    };
    gauge(&mut out, "ee_lobby_event_streams", "Open event streams.", state.metrics.event_streams());
    gauge(
        &mut out,
        "ee_lobby_relay_connections",
        "Attached relay connections.",
        state.relay.total_connections() as u64,
    );
    gauge(&mut out, "ee_lobby_rate_limit_buckets", "Rate limit buckets kept.", state.limits.bucket_count() as u64);

    out.push_str("# HELP ee_lobby_games Listed games by status.\n# TYPE ee_lobby_games gauge\n");
    let mut games: BTreeMap<String, u64> =
        ["open", "full", "in_progress"].into_iter().map(|status| (status.to_owned(), 0)).collect();
    state.games.read(|store| {
        for game in store.games.values() {
            let status = serde_json::to_value(game.status()).ok().and_then(|v| v.as_str().map(str::to_owned));
            *games.entry(status.unwrap_or_else(|| "unknown".to_owned())).or_default() += 1;
        }
    });
    for (status, count) in games {
        let _ = writeln!(out, "ee_lobby_games{{status=\"{}\"}} {count}", label(&status));
    }
    out
}

/// `GET /metrics`.
pub async fn metrics(State(state): State<AppState>) -> Response {
    ([(header::CONTENT_TYPE, "text/plain; version=0.0.4; charset=utf-8")], render(&state)).into_response()
}

/// `GET /readyz`: 200 when the database answers, 503 otherwise.
pub async fn ready(State(state): State<AppState>) -> Response {
    match sqlx::query("SELECT 1").execute(&state.db).await {
        Ok(_) => "ready".into_response(),
        Err(error) => {
            tracing::warn!(%error, "not ready: the database");
            (axum::http::StatusCode::SERVICE_UNAVAILABLE, "database unavailable").into_response()
        }
    }
}

/// The admin listener's routes: `/metrics`, `/healthz`, `/readyz`.
pub fn admin_routes(state: AppState) -> Router {
    Router::new()
        .route("/metrics", get(metrics))
        .route("/healthz", get(|| async { "ok" }))
        .route("/readyz", get(ready))
        .with_state(state)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exposure_parses() {
        assert_eq!("off".parse(), Ok(MetricsExposure::Off));
        assert_eq!("main".parse(), Ok(MetricsExposure::Main));
        assert_eq!("127.0.0.1:9090".parse(), Ok(MetricsExposure::Listen(SocketAddr::from(([127, 0, 0, 1], 9090)))));
        assert!("elsewhere".parse::<MetricsExposure>().is_err());
    }

    #[test]
    fn labels_are_escaped() {
        assert_eq!(label("a\"b\\c\n"), "a\\\"b\\\\c\\n");
    }
}

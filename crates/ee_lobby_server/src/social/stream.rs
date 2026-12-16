//! `GET /v1/events`: the caller's event stream, as server-sent events over the [`crate::events::EventHub`].
//!
//! Each message has `id` (the event's sequence number), `event` ([`Event::name`]) and `data` (the event as JSON).
//! With `Last-Event-ID` the stream first replays what the caller missed. When the resume point is older than the
//! hub's backlog, the stream starts instead with a `reset` message (no `id`, `data` `{}`): events were lost and the
//! client must reload its state (rooms, members, friends) before trusting the live events that follow.
//!
//! A stream that falls too far behind the live channel (lagged) is ended; the client reconnects with its last id
//! and resumes from the backlog. A `session_ended` event addressed to the caller ends the stream after it is sent.

use std::collections::VecDeque;
use std::convert::Infallible;
use std::sync::Arc;

use axum::extract::State;
use axum::http::header::{self, HeaderName};
use axum::http::HeaderMap;
use axum::response::sse::{Event as SseEvent, KeepAlive, Sse};
use ee_lobby_api::{Event, Id};
use futures_util::stream::{self, Stream};
use tokio::sync::broadcast::{self, error::RecvError};

use super::social;
use crate::auth::Caller;
use crate::events::Envelope;
use crate::metrics::StreamGauge;
use crate::state::AppState;

/// The SSE `event` of the message that tells a resuming client its state is stale.
pub const RESET_EVENT: &str = "reset";

/// Marks the account's stream as open while it lives (presence, the stream gauge).
struct StreamGuard {
    state: AppState,
    account: Id,
    _gauge: StreamGauge,
}

impl StreamGuard {
    fn open(state: AppState, caller: &Caller) -> Self {
        social(&state).stream_opened(&caller.account, &caller.name);
        let gauge = state.metrics.stream_opened();
        Self { state, account: caller.account.clone(), _gauge: gauge }
    }
}

impl Drop for StreamGuard {
    fn drop(&mut self) {
        social(&self.state).stream_closed(&self.account);
    }
}

/// What the stream still has to send.
struct Feed {
    account: Id,
    reset: bool,
    missed: VecDeque<Arc<Envelope>>,
    live: broadcast::Receiver<Arc<Envelope>>,
    /// A `session_ended` went out: the stream ends.
    ended: bool,
    _guard: StreamGuard,
}

fn message(envelope: &Envelope) -> SseEvent {
    let data = serde_json::to_string(&envelope.event).unwrap_or_else(|_| "{}".to_owned());
    SseEvent::default().id(envelope.seq.to_string()).event(envelope.event.name()).data(data)
}

impl Feed {
    /// The next message, or `None` when the stream ends.
    async fn next(&mut self) -> Option<SseEvent> {
        if self.ended {
            return None;
        }
        if std::mem::take(&mut self.reset) {
            return Some(SseEvent::default().event(RESET_EVENT).data("{}"));
        }
        let envelope = match self.missed.pop_front() {
            Some(envelope) => envelope,
            None => loop {
                match self.live.recv().await {
                    Ok(envelope) if envelope.audience.includes(&self.account) => break envelope,
                    Ok(_) => continue,
                    // Lagged: end, and the client resumes from the backlog. Closed: the hub is gone.
                    Err(RecvError::Lagged(_) | RecvError::Closed) => return None,
                }
            },
        };
        self.ended = matches!(envelope.event, Event::SessionEnded(_));
        Some(message(&envelope))
    }
}

/// The headers that keep proxies from caching or buffering the stream (Cloudflare, nginx's `X-Accel-Buffering`).
pub const UNBUFFERED: [(HeaderName, &str); 2] =
    [(header::CACHE_CONTROL, "no-cache"), (HeaderName::from_static("x-accel-buffering"), "no")];

/// `GET /v1/events`.
pub async fn events(
    State(state): State<AppState>,
    caller: Caller,
    headers: HeaderMap,
) -> ([(HeaderName, &'static str); 2], Sse<impl Stream<Item = Result<SseEvent, Infallible>>>) {
    let last_seen = headers
        .get("last-event-id")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.trim().parse::<u64>().ok());
    let subscription = state.events.subscribe(&caller.account, last_seen);
    let keep_alive = state.config.social.keep_alive;
    let feed = Feed {
        account: caller.account.clone(),
        reset: !subscription.complete,
        missed: if subscription.complete { subscription.missed.into() } else { VecDeque::new() },
        live: subscription.live,
        ended: false,
        _guard: StreamGuard::open(state, &caller),
    };
    let stream = stream::unfold(feed, |mut feed| async move {
        let message = feed.next().await?;
        Some((Ok(message), feed))
    });
    (UNBUFFERED, Sse::new(stream).keep_alive(KeepAlive::new().interval(keep_alive)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::events::Audience;
    use crate::ServerConfig;
    use ee_lobby_api::event::AnnouncementEvent;

    #[tokio::test]
    async fn a_lagging_stream_ends_so_the_client_resumes() {
        let db = sqlx::PgPool::connect_lazy("postgres://unused@127.0.0.1/unused").unwrap();
        let state = AppState::new(ServerConfig::default(), db);
        let caller = Caller { account: "aliceAAAA".parse().unwrap(), name: "alice".to_owned() };
        let subscription = state.events.subscribe(&caller.account, None);
        let mut feed = Feed {
            account: caller.account.clone(),
            reset: false,
            missed: VecDeque::new(),
            live: subscription.live,
            ended: false,
            _guard: StreamGuard::open(state.clone(), &caller),
        };
        for _ in 0..crate::events::BACKLOG {
            state.events.publish(Audience::Everyone, Event::Announcement(AnnouncementEvent { text: "x".into() }));
        }
        assert!(feed.next().await.is_none());
    }
}

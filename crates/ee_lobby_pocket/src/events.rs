//! The event hub and `GET /v1/events`, as the lobby server has them: every published [`Event`] gets a sequence
//! number (the SSE `id`) and an [`Audience`]; a stream receives what is addressed to its member. A backlog lets a
//! reconnecting stream resume from `Last-Event-ID`; when the resume point is older than the backlog the stream starts
//! with `event: reset` (`data: {}`, no `id`) and the client reloads. A stream that lags behind the live channel is
//! ended (the client resumes); one that delivered `session_ended` ends after it.

use std::collections::VecDeque;
use std::convert::Infallible;
use std::sync::{Arc, Mutex};

use axum::extract::State;
use axum::http::header::{self, HeaderName};
use axum::http::HeaderMap;
use axum::response::sse::{Event as SseEvent, KeepAlive, Sse};
use ee_lobby_api::{Event, Id};
use ee_lobby_rooms::Audience;
use futures_util::stream::{self, Stream};
use tokio::sync::broadcast::{self, error::RecvError};
use tokio::sync::watch;

use crate::auth::Caller;
use crate::state::Pocket;

/// The SSE `event` of the message that tells a resuming client its state is stale.
pub const RESET_EVENT: &str = "reset";
/// The events a live stream may fall behind by before it lags (and must resume).
const CHANNEL: usize = 256;

/// A published event.
#[derive(Debug)]
pub(crate) struct Envelope {
    pub seq: u64,
    pub audience: Audience,
    pub event: Event,
}

/// The hub (cheap to clone).
#[derive(Clone)]
pub(crate) struct EventHub {
    inner: Arc<Inner>,
}

struct Inner {
    sender: broadcast::Sender<Arc<Envelope>>,
    state: Mutex<HubState>,
    backlog: usize,
}

struct HubState {
    next_seq: u64,
    backlog: VecDeque<Arc<Envelope>>,
}

/// A stream's subscription: the backlog it missed, then the live events.
pub(crate) struct Subscription {
    pub missed: Vec<Arc<Envelope>>,
    /// `false` when the resume point is older than the backlog.
    pub complete: bool,
    pub live: broadcast::Receiver<Arc<Envelope>>,
}

impl EventHub {
    pub fn new(backlog: usize) -> Self {
        let (sender, _) = broadcast::channel(CHANNEL);
        Self {
            inner: Arc::new(Inner {
                sender,
                state: Mutex::new(HubState { next_seq: 1, backlog: VecDeque::with_capacity(backlog) }),
                backlog,
            }),
        }
    }

    /// Publishes `event` to `audience`.
    pub fn publish(&self, audience: Audience, event: Event) {
        let mut state = self.inner.state.lock().expect("event hub poisoned");
        let envelope = Arc::new(Envelope { seq: state.next_seq, audience, event });
        state.next_seq += 1;
        if state.backlog.len() >= self.inner.backlog {
            state.backlog.pop_front();
        }
        state.backlog.push_back(envelope.clone());
        // Sent under the lock, so the backlog and the live channel agree on order. No receivers is fine.
        let _ = self.inner.sender.send(envelope);
    }

    /// Subscribes `member`'s stream, resuming after `last_seen` when given.
    pub fn subscribe(&self, member: &Id, last_seen: Option<u64>) -> Subscription {
        let state = self.inner.state.lock().expect("event hub poisoned");
        let live = self.inner.sender.subscribe();
        let Some(last_seen) = last_seen else {
            return Subscription { missed: Vec::new(), complete: true, live };
        };
        let oldest_kept = state.backlog.front().map_or(state.next_seq, |envelope| envelope.seq);
        let complete = last_seen + 1 >= oldest_kept;
        let missed = state
            .backlog
            .iter()
            .filter(|envelope| envelope.seq > last_seen && envelope.audience.includes(member))
            .cloned()
            .collect();
        Subscription { missed, complete, live }
    }
}

/// Counts the member's stream as open while it lives (liveness).
struct StreamGuard {
    pocket: Pocket,
    member: Id,
}

impl Drop for StreamGuard {
    fn drop(&mut self) {
        self.pocket.stream_closed(&self.member);
    }
}

/// What the stream still has to send.
struct Feed {
    member: Id,
    reset: bool,
    missed: VecDeque<Arc<Envelope>>,
    live: broadcast::Receiver<Arc<Envelope>>,
    stopped: watch::Receiver<bool>,
    ended: bool,
    _guard: StreamGuard,
}

fn message(envelope: &Envelope) -> SseEvent {
    let data = serde_json::to_string(&envelope.event).unwrap_or_else(|_| "{}".to_owned());
    SseEvent::default().id(envelope.seq.to_string()).event(envelope.event.name()).data(data)
}

impl Feed {
    /// The next live event for this member; `None` when the stream must end.
    async fn live(&mut self) -> Option<Arc<Envelope>> {
        loop {
            let received = tokio::select! {
                received = self.live.recv() => received,
                // The lobby stopped: deliver what is already queued, then end.
                _ = self.stopped.wait_for(|stopped| *stopped) => match self.live.try_recv() {
                    Ok(envelope) => Ok(envelope),
                    Err(_) => return None,
                },
            };
            match received {
                Ok(envelope) if envelope.audience.includes(&self.member) => return Some(envelope),
                Ok(_) => {}
                Err(RecvError::Lagged(_) | RecvError::Closed) => return None,
            }
        }
    }

    async fn next(&mut self) -> Option<SseEvent> {
        if self.ended {
            return None;
        }
        if std::mem::take(&mut self.reset) {
            return Some(SseEvent::default().event(RESET_EVENT).data("{}"));
        }
        let envelope = match self.missed.pop_front() {
            Some(envelope) => envelope,
            None => self.live().await?,
        };
        self.ended = matches!(envelope.event, Event::SessionEnded(_));
        Some(message(&envelope))
    }
}

/// The headers that keep proxies from caching or buffering the stream.
const UNBUFFERED: [(HeaderName, &str); 2] =
    [(header::CACHE_CONTROL, "no-cache"), (HeaderName::from_static("x-accel-buffering"), "no")];

/// `GET /v1/events`.
pub(crate) async fn events(
    State(pocket): State<Pocket>,
    caller: Caller,
    headers: HeaderMap,
) -> ([(HeaderName, &'static str); 2], Sse<impl Stream<Item = Result<SseEvent, Infallible>>>) {
    let last_seen = headers
        .get("last-event-id")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.trim().parse::<u64>().ok());
    let member = caller.member.id.clone();
    let subscription = pocket.events.subscribe(&member, last_seen);
    pocket.stream_opened(&member, caller.reached);
    let keep_alive = pocket.config.limits.keep_alive;
    let feed = Feed {
        member: member.clone(),
        reset: !subscription.complete,
        missed: if subscription.complete { subscription.missed.into() } else { VecDeque::new() },
        live: subscription.live,
        stopped: pocket.stopped(),
        ended: false,
        _guard: StreamGuard { pocket, member },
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
    use ee_lobby_api::event::AnnouncementEvent;

    fn announcement() -> Event {
        Event::Announcement(AnnouncementEvent { text: "x".into() })
    }

    #[test]
    fn resumes_are_filtered_and_an_old_one_is_incomplete() {
        let hub = EventHub::new(4);
        let alice: Id = "lan_aliceAAAA".parse().unwrap();
        let bob: Id = "lan_bobBBBBBB".parse().unwrap();
        hub.publish(Audience::Everyone, announcement());
        hub.publish(Audience::account(&bob), announcement());
        hub.publish(Audience::account(&alice), announcement());
        let resumed = hub.subscribe(&alice, Some(1));
        assert!(resumed.complete);
        assert_eq!(resumed.missed.iter().map(|e| e.seq).collect::<Vec<_>>(), [3]);
        for _ in 0..4 {
            hub.publish(Audience::Everyone, announcement());
        }
        assert!(!hub.subscribe(&alice, Some(1)).complete);
        assert!(hub.subscribe(&alice, Some(3)).complete);
    }
}

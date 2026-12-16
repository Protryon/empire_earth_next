//! The event hub: every pushed [`Event`] gets a sequence number and an [`Audience`]; each event stream
//! (`GET /v1/events`, [`crate::social`]) subscribes for its account and receives what is addressed to it. A short
//! backlog lets a reconnecting stream resume from `Last-Event-ID`.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use ee_lobby_api::{Event, Id};
use tokio::sync::broadcast;

/// Who an event is for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Audience {
    /// Every signed-in stream.
    Everyone,
    /// The streams of these accounts.
    Accounts(Vec<Id>),
}

impl Audience {
    /// One account.
    pub fn account(id: &Id) -> Self {
        Self::Accounts(vec![id.clone()])
    }

    pub fn includes(&self, account: &Id) -> bool {
        match self {
            Self::Everyone => true,
            Self::Accounts(accounts) => accounts.contains(account),
        }
    }
}

/// A published event: its sequence number (the SSE `id`), its audience and the event.
#[derive(Debug)]
pub struct Envelope {
    pub seq: u64,
    pub audience: Audience,
    pub event: Event,
}

/// The events kept for resuming streams.
pub const BACKLOG: usize = 4096;
/// The events a live subscriber may fall behind by before it lags (and must resume).
const CHANNEL: usize = 1024;

/// The hub (cheap to clone; one per server).
#[derive(Clone)]
pub struct EventHub {
    inner: Arc<Inner>,
}

struct Inner {
    sender: broadcast::Sender<Arc<Envelope>>,
    state: Mutex<HubState>,
}

struct HubState {
    next_seq: u64,
    backlog: VecDeque<Arc<Envelope>>,
}

/// A stream's subscription: the backlog it missed, then the live events.
pub struct Subscription {
    /// Events after the resume point still in the backlog, for this account, oldest first.
    pub missed: Vec<Arc<Envelope>>,
    /// `false` when the resume point is older than the backlog (some events are lost: the client must reload).
    pub complete: bool,
    /// The live events (every audience: filter with [`Audience::includes`]).
    pub live: broadcast::Receiver<Arc<Envelope>>,
}

impl Default for EventHub {
    fn default() -> Self {
        let (sender, _) = broadcast::channel(CHANNEL);
        Self {
            inner: Arc::new(Inner {
                sender,
                state: Mutex::new(HubState { next_seq: 1, backlog: VecDeque::with_capacity(BACKLOG) }),
            }),
        }
    }
}

impl EventHub {
    /// Publishes `event` to `audience`; returns its sequence number.
    pub fn publish(&self, audience: Audience, event: Event) -> u64 {
        let mut state = self.inner.state.lock().expect("event hub poisoned");
        let seq = state.next_seq;
        state.next_seq += 1;
        let envelope = Arc::new(Envelope { seq, audience, event });
        if state.backlog.len() == BACKLOG {
            state.backlog.pop_front();
        }
        state.backlog.push_back(envelope.clone());
        // Sent under the lock, so the backlog and the live channel agree on order. No receivers is fine.
        let _ = self.inner.sender.send(envelope);
        seq
    }

    /// Subscribes `account`'s stream, resuming after `last_seen` (the `Last-Event-ID`) when given.
    pub fn subscribe(&self, account: &Id, last_seen: Option<u64>) -> Subscription {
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
            .filter(|envelope| envelope.seq > last_seen && envelope.audience.includes(account))
            .cloned()
            .collect();
        Subscription { missed, complete, live }
    }

    /// The sequence number the next event will get.
    pub fn next_seq(&self) -> u64 {
        self.inner.state.lock().expect("event hub poisoned").next_seq
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ee_lobby_api::event::AnnouncementEvent;

    fn announcement(text: &str) -> Event {
        Event::Announcement(AnnouncementEvent { text: text.to_owned() })
    }

    fn id(text: &str) -> Id {
        text.parse().unwrap()
    }

    #[tokio::test]
    async fn live_and_resumed_events_are_filtered_by_audience() {
        let hub = EventHub::default();
        let alice = id("aliceAAAA");
        let bob = id("bobBBBBBB");
        let mut live = hub.subscribe(&alice, None).live;
        let first = hub.publish(Audience::Everyone, announcement("all"));
        hub.publish(Audience::account(&bob), announcement("bob"));
        let third = hub.publish(Audience::account(&alice), announcement("alice"));
        assert_eq!(live.recv().await.unwrap().seq, first);

        let resumed = hub.subscribe(&alice, Some(first));
        assert!(resumed.complete);
        assert_eq!(resumed.missed.iter().map(|e| e.seq).collect::<Vec<_>>(), [third]);
    }

    #[test]
    fn a_resume_point_older_than_the_backlog_is_incomplete() {
        let hub = EventHub::default();
        let alice = id("aliceAAAA");
        for _ in 0..BACKLOG + 2 {
            hub.publish(Audience::Everyone, announcement("x"));
        }
        assert!(!hub.subscribe(&alice, Some(1)).complete);
        assert!(hub.subscribe(&alice, Some(2)).complete);
    }
}

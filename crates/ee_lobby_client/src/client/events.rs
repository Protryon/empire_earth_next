//! The event stream (`GET /v1/events`): a task that keeps the stream open, reconnecting with backoff and
//! `Last-Event-ID`, and hands its items to an [`EventStream`].
//!
//! Resuming: the server replays what the client missed since its last event id from a short backlog. When the
//! resume point is older than the backlog, the stream begins with one SSE message whose `event` is [`RESYNC_EVENT`]
//! (`event: reset`, `data: {}`, no `id`; not an [`Event`]), and the client yields [`EventItem::ResyncNeeded`]: some
//! events are lost and the caller must reload its state (rooms, game list, staging); live events follow. The client
//! also yields it by itself after a reconnect when it had no event id to resume from. A stream that lags behind is
//! simply closed by the server; the client resumes it. After a `session_ended` event the stream is over.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use ee_lobby_api::Event;
use tokio::sync::mpsc;
use tokio::task::JoinHandle;

use super::sse::{Message, Parser};
use super::{ClientError, LobbyClient};

/// The SSE `event` with which the server says a resume was incomplete (see the module documentation).
pub const RESYNC_EVENT: &str = "reset";

/// The server sends a keep-alive comment every 15 s; this long without a byte means the connection is dead.
const IDLE_TIMEOUT: Duration = Duration::from_secs(45);
/// The first reconnection delay (unless the server set one with `retry`), doubled after each failure.
const RECONNECT_MIN: Duration = Duration::from_secs(1);
/// The longest reconnection delay.
const RECONNECT_MAX: Duration = Duration::from_secs(30);
/// Items buffered for a slow reader before the stream waits for it.
const BUFFER: usize = 256;

/// What the event stream yields.
// Events are nearly every item, so boxing them would save no memory.
#[allow(clippy::large_enum_variant)]
#[derive(Debug)]
pub enum EventItem {
    /// A pushed event and its sequence number (the SSE `id`; resumes start after it).
    Event { seq: u64, event: Event },
    /// The stream is open for the first time. What happened before is in no event: a state loaded earlier may have
    /// missed changes, and is loaded again.
    Opened,
    /// The stream is open again after a drop (not sent for the first connection). Missed events follow, replayed,
    /// unless [`EventItem::ResyncNeeded`] comes instead.
    Reconnected,
    /// Events were lost (the resume point was too old, or there was none): reload the lobby state.
    ResyncNeeded,
    /// The connection dropped; the stream reconnects by itself. The text says why (for a status line or a log).
    Disconnected(String),
    /// The stream is over and yields nothing more: `None` after the server ended the session (a
    /// `session_ended` event came first), or the refusal (not signed in, the session refused even after a
    /// refresh).
    Ended(Option<ClientError>),
}

/// The open event stream. Reconnects until the session ends; dropping it closes the stream.
#[derive(Debug)]
pub struct EventStream {
    items: mpsc::Receiver<EventItem>,
    task: JoinHandle<()>,
}

impl EventStream {
    pub(super) fn spawn(client: LobbyClient) -> Self {
        let (sender, items) = mpsc::channel(BUFFER);
        let task = tokio::spawn(run(client, sender));
        Self { items, task }
    }

    /// The next item; `None` once the stream is over (after [`EventItem::Ended`]).
    pub async fn next(&mut self) -> Option<EventItem> {
        self.items.recv().await
    }

    /// The next item if one is waiting (for a caller that polls, like the UI thread); never blocks.
    pub fn try_next(&mut self) -> Option<EventItem> {
        self.items.try_recv().ok()
    }
}

impl Drop for EventStream {
    fn drop(&mut self) {
        self.task.abort();
    }
}

/// How one connection ended.
enum Outcome {
    /// Dropped: reconnect.
    Dropped(String),
    /// The session ended or the reader is gone: stop.
    Stop,
}

/// The stream's task: connect, read, reconnect.
async fn run(client: LobbyClient, items: mpsc::Sender<EventItem>) {
    let mut last_id: Option<String> = None;
    let mut retry: Option<Duration> = None;
    let mut failures = 0u32;
    let mut connected_before = false;
    loop {
        match client.open_events(last_id.as_deref()).await {
            Ok(response) => {
                failures = 0;
                let opened = if connected_before { EventItem::Reconnected } else { EventItem::Opened };
                if items.send(opened).await.is_err() {
                    return;
                }
                let lost = connected_before && last_id.is_none();
                if lost && items.send(EventItem::ResyncNeeded).await.is_err() {
                    return;
                }
                connected_before = true;
                match read(response, &items, &mut last_id, &mut retry).await {
                    Outcome::Stop => return,
                    Outcome::Dropped(why) => {
                        if items.send(EventItem::Disconnected(why)).await.is_err() {
                            return;
                        }
                    }
                }
            }
            Err(error) if is_final(&error) => {
                let _ = items.send(EventItem::Ended(Some(error))).await;
                return;
            }
            Err(error) => {
                failures = failures.saturating_add(1);
                if failures == 1 && items.send(EventItem::Disconnected(error.to_string())).await.is_err() {
                    return;
                }
            }
        }
        let delay = backoff(retry.unwrap_or(RECONNECT_MIN), failures);
        tokio::select! {
            () = tokio::time::sleep(delay) => {}
            () = items.closed() => return,
        }
    }
}

/// Whether a failure to open the stream ends it (no session, or the server refuses it) rather than being retried
/// (the network, the server's own failures, rate limits).
fn is_final(error: &ClientError) -> bool {
    match error {
        ClientError::NotSignedIn | ClientError::NotConfigured | ClientError::Config(_) => true,
        ClientError::Problem(problem) => problem.status < 500 && problem.status != 429,
        ClientError::Status(status) => (400..500).contains(status) && *status != 429,
        _ => false,
    }
}

/// The delay before reconnection attempt `failures` (0: right after a drop): `base` doubled per failure, at most
/// [`RECONNECT_MAX`], with up to a quarter more at random so clients dropped together do not return together.
fn backoff(base: Duration, failures: u32) -> Duration {
    let delay = base.saturating_mul(1 << failures.min(6)).min(RECONNECT_MAX);
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |now| now.subsec_nanos());
    delay + delay / 4 * (nanos % 1000) / 1000
}

/// Reads one connection until it drops or the session ends.
async fn read(
    mut response: reqwest::Response,
    items: &mpsc::Sender<EventItem>,
    last_id: &mut Option<String>,
    retry: &mut Option<Duration>,
) -> Outcome {
    let mut parser = Parser::new();
    loop {
        let chunk = match tokio::time::timeout(IDLE_TIMEOUT, response.chunk()).await {
            Err(_) => return Outcome::Dropped("no keep-alive from the server".to_owned()),
            Ok(Err(error)) => return Outcome::Dropped(ClientError::Transport(error).to_string()),
            Ok(Ok(None)) => return Outcome::Dropped("the server closed the stream".to_owned()),
            Ok(Ok(Some(chunk))) => chunk,
        };
        let messages = match parser.feed(&chunk) {
            Ok(messages) => messages,
            Err(_) => return Outcome::Dropped("an overlong line or message in the event stream".to_owned()),
        };
        if let Some(delay) = parser.retry() {
            *retry = Some(delay);
        }
        for message in messages {
            let session_over = message.event == "session_ended";
            if let Some(item) = item(&message) {
                if items.send(item).await.is_err() {
                    return Outcome::Stop;
                }
            }
            if session_over {
                // the stream ends after it (even when the client could not read it)
                let _ = items.send(EventItem::Ended(None)).await;
                return Outcome::Stop;
            }
        }
        // every message up to here was handed on, so a resume from here skips none; an id set by a message
        // without data (which dispatches nothing) counts too
        if let Some(id) = parser.last_id() {
            if last_id.as_deref() != Some(id) {
                *last_id = Some(id.to_owned());
            }
        }
    }
}

/// The item a message stands for; `None` for one the client does not know (a newer server's event type).
fn item(message: &Message) -> Option<EventItem> {
    if message.event == RESYNC_EVENT {
        return Some(EventItem::ResyncNeeded);
    }
    let event: Event = serde_json::from_str(&message.data).ok()?;
    let seq = message.id.as_deref().and_then(|id| id.parse().ok()).unwrap_or(0);
    Some(EventItem::Event { seq, event })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backoff_doubles_up_to_the_cap() {
        let base = Duration::from_secs(1);
        for (failures, low) in [(0, 1), (1, 2), (2, 4), (3, 8), (4, 16), (5, 30), (40, 30)] {
            let delay = backoff(base, failures);
            let low = Duration::from_secs(low);
            assert!(delay >= low && delay <= low + low / 4, "{failures}: {delay:?}");
        }
    }

    #[test]
    fn items_from_messages() {
        let message = |event: &str, data: &str, id: Option<&str>| Message {
            event: event.to_owned(),
            data: data.to_owned(),
            id: id.map(Into::into),
        };
        assert!(matches!(item(&message("reset", "{}", None)), Some(EventItem::ResyncNeeded)));
        let announcement = item(&message("announcement", r#"{"type":"announcement","text":"hi"}"#, Some("12")));
        assert!(matches!(announcement, Some(EventItem::Event { seq: 12, event: Event::Announcement(_) })));
        assert!(item(&message("future_thing", r#"{"type":"future_thing"}"#, Some("13"))).is_none());
    }

    #[test]
    fn which_failures_end_the_stream() {
        use ee_lobby_api::{Problem, ProblemCode};
        assert!(is_final(&ClientError::NotSignedIn));
        assert!(is_final(&ClientError::Problem(Problem::new(ProblemCode::Unauthorized))));
        assert!(!is_final(&ClientError::Problem(Problem::new(ProblemCode::RateLimited))));
        assert!(!is_final(&ClientError::Status(503)));
        assert!(is_final(&ClientError::Status(404)));
    }
}

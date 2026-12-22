//! The relay's WebSocket: the ticket is checked before upgrading, then one task per connection pumps messages between
//! the socket and its [`RelayLink`], sends keepAlive and drops the connection when the other side goes quiet.

use std::time::Duration;

use axum::extract::ws::rejection::WebSocketUpgradeRejection;
use axum::extract::ws::{close_code, CloseFrame, Message, Utf8Bytes, WebSocket, WebSocketUpgrade};
use axum::extract::{Path, Query, State};
use axum::response::{IntoResponse, Response};
use ee_lobby_api::relay::{Control, Frame, HEADER_LEN, MAX_PAYLOAD};
use ee_lobby_api::{Id, Problem, ProblemCode};
use futures_util::{SinkExt, StreamExt};
use serde::Deserialize;
use tokio::time::{interval_at, sleep, timeout, Instant, MissedTickBehavior};

use super::{RelayHub, RelayLink, TicketRefusal};
use crate::error::ApiError;
use crate::state::AppState;

#[derive(Deserialize)]
pub(super) struct RelayQuery {
    ticket: Option<String>,
}

/// `GET /v1/games/{gameId}/relay?ticket=`: an unknown, used or misdirected ticket is refused 401, an expired one or
/// one whose game was closed 410, both before upgrading.
pub(super) async fn open_relay(
    State(state): State<AppState>,
    Path(game): Path<String>,
    Query(query): Query<RelayQuery>,
    upgrade: Result<WebSocketUpgrade, WebSocketUpgradeRejection>,
) -> Response {
    let hub = state.relay;
    let (Ok(game), Some(ticket)) = (game.parse::<Id>(), query.ticket) else {
        return refusal(TicketRefusal::Unknown).into_response();
    };
    // A request that is not an upgrade must not use the ticket up.
    let upgrade = match upgrade {
        Ok(upgrade) => upgrade,
        Err(rejection) => {
            return match hub.check_ticket(&game, &ticket) {
                Ok(_) => rejection.into_response(),
                Err(refused) => refusal(refused).into_response(),
            };
        }
    };
    let grant = match hub.redeem_ticket(&game, &ticket) {
        Ok(grant) => grant,
        Err(refused) => return refusal(refused).into_response(),
    };
    upgrade.max_message_size(HEADER_LEN + MAX_PAYLOAD).max_frame_size(HEADER_LEN + MAX_PAYLOAD).on_upgrade(
        move |socket| {
            let link = hub.attach(grant);
            serve(socket, link, hub)
        },
    )
}

fn refusal(refused: TicketRefusal) -> ApiError {
    match refused {
        TicketRefusal::Unknown => ApiError::with_detail(ProblemCode::Unauthorized, "unknown or used relay ticket"),
        TicketRefusal::Gone => {
            let problem = Problem::new(ProblemCode::NotFound).with_detail("the relay ticket expired or its game ended");
            ApiError::Problem(Problem { status: 410, title: "Gone".to_owned(), ..problem })
        }
    }
}

/// Pumps one connection until either side ends it.
async fn serve(socket: WebSocket, mut link: RelayLink, hub: RelayHub) {
    let settings = hub.settings().clone();
    let peer = link.grant().peer;
    let (mut sink, mut stream) = socket.split();
    let mut keep_alive = interval_at(Instant::now() + settings.keep_alive, settings.keep_alive);
    keep_alive.set_missed_tick_behavior(MissedTickBehavior::Delay);
    let keep_alive_frame = Frame::control(peer, Control::KeepAlive).encode().unwrap_or_default();
    let idle = sleep(settings.idle_timeout);
    tokio::pin!(idle);

    let close = loop {
        let outgoing = tokio::select! {
            message = link.recv() => match message {
                Some(message) => Message::Binary(message),
                None => break Some((close_code::AWAY, "closed by the relay")),
            },
            incoming = stream.next() => {
                idle.as_mut().reset(Instant::now() + settings.idle_timeout);
                match incoming {
                    Some(Ok(Message::Binary(message))) => match link.deliver(&message) {
                        Ok(()) => continue,
                        Err(violation) => {
                            tracing::info!(peer, %violation, "relay connection closed");
                            break Some((close_code::POLICY, "bad relay frame"));
                        }
                    },
                    Some(Ok(Message::Ping(_) | Message::Pong(_))) => continue,
                    Some(Ok(Message::Text(_))) => break Some((close_code::UNSUPPORTED, "binary frames only")),
                    Some(Ok(Message::Close(_))) | None => break None,
                    Some(Err(error)) => {
                        tracing::debug!(peer, %error, "relay connection failed");
                        break None;
                    }
                }
            }
            _ = keep_alive.tick() => Message::Binary(keep_alive_frame.clone().into()),
            () = &mut idle => break Some((close_code::AWAY, "idle")),
        };
        if !matches!(timeout(settings.idle_timeout, sink.send(outgoing)).await, Ok(Ok(()))) {
            break None;
        }
    };
    // Detach first, so the others hear peerLeft without waiting for the close handshake.
    drop(link);
    if let Some((code, reason)) = close {
        let frame = CloseFrame { code, reason: Utf8Bytes::from_static(reason) };
        let _ = timeout(Duration::from_secs(1), sink.send(Message::Close(Some(frame)))).await;
    }
}

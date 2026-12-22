//! The connection's task: owns the WebSocket, writes what the senders queue, turns frames into events, sends
//! keepAlive and gives up on a server gone quiet.

use std::time::Duration;

use ee_lobby_api::relay::{Channel, Control, Frame, HOST_PEER};
use futures_util::{SinkExt, StreamExt};
use tokio::sync::mpsc;
use tokio::time::{interval_at, sleep, timeout, Instant, MissedTickBehavior};
use tokio_tungstenite::tungstenite::protocol::frame::coding::CloseCode;
use tokio_tungstenite::tungstenite::protocol::CloseFrame;
use tokio_tungstenite::tungstenite::Message;

use super::connect::Socket;
use super::{CloseReason, RelayEvent, RelayOptions, StreamChannel};

/// What a sender asks of the task.
#[derive(Debug)]
pub(super) enum Command {
    /// An encoded frame.
    Send(Vec<u8>),
    Close,
}

/// Runs the connection of `peer` until it closes; the last event is [`RelayEvent::Closed`].
pub(super) async fn run(
    socket: Socket,
    peer: u16,
    options: RelayOptions,
    mut commands: mpsc::Receiver<Command>,
    events: mpsc::Sender<RelayEvent>,
) {
    let is_host = peer == HOST_PEER;
    let (mut sink, mut stream) = socket.split();
    let mut keep_alive = interval_at(Instant::now() + options.keep_alive, options.keep_alive);
    keep_alive.set_missed_tick_behavior(MissedTickBehavior::Delay);
    let keep_alive_frame = Frame::control(peer, Control::KeepAlive).encode().unwrap_or_default();
    let idle = sleep(options.idle_timeout);
    tokio::pin!(idle);

    let (reason, close) = loop {
        let outgoing = tokio::select! {
            command = commands.recv() => match command {
                Some(Command::Send(frame)) => Message::Binary(frame.into()),
                Some(Command::Close) | None => break (CloseReason::Local, Some(CloseCode::Normal)),
            },
            incoming = stream.next() => {
                idle.as_mut().reset(Instant::now() + options.idle_timeout);
                let event = match incoming {
                    Some(Ok(Message::Binary(message))) => match event_of(&message, is_host) {
                        Ok(Some(event)) => event,
                        Ok(None) => continue,
                        Err(error) => break (CloseReason::Error(error), Some(CloseCode::Policy)),
                    },
                    Some(Ok(Message::Ping(_) | Message::Pong(_) | Message::Frame(_))) => continue,
                    Some(Ok(Message::Text(_))) => {
                        break (CloseReason::Error("a text message".to_owned()), Some(CloseCode::Unsupported));
                    }
                    Some(Ok(Message::Close(frame))) => {
                        let (code, reason) = frame.map_or((None, String::new()), |frame| {
                            (Some(u16::from(frame.code)), frame.reason.as_str().to_owned())
                        });
                        break (CloseReason::Server { code, reason }, None);
                    }
                    Some(Err(error)) => break (CloseReason::Error(error.to_string()), None),
                    None => break (CloseReason::Error("the connection ended".to_owned()), None),
                };
                // Waiting here is the backpressure: an unread connection stops reading, and the server drops it.
                let _ = events.send(event).await;
                continue;
            }
            _ = keep_alive.tick() => Message::Binary(keep_alive_frame.clone().into()),
            () = &mut idle => break (CloseReason::Idle, Some(CloseCode::Away)),
        };
        match timeout(options.idle_timeout, sink.send(outgoing)).await {
            Ok(Ok(())) => {}
            Ok(Err(error)) => break (CloseReason::Error(error.to_string()), None),
            Err(_) => break (CloseReason::Error("sending timed out".to_owned()), None),
        }
    };
    if let Some(code) = close {
        let frame = CloseFrame { code, reason: "".into() };
        let _ = timeout(Duration::from_secs(1), sink.send(Message::Close(Some(frame)))).await;
    }
    let _ = events.send(RelayEvent::Closed(reason)).await;
}

/// The event a received frame makes, if any (keepAlive makes none).
fn event_of(message: &[u8], is_host: bool) -> Result<Option<RelayEvent>, String> {
    let frame = Frame::decode(message).map_err(|error| error.to_string())?;
    let channel = match frame.channel {
        Channel::Game => StreamChannel::Game,
        Channel::Transfer => StreamChannel::Transfer,
        Channel::Control => {
            return match frame.control_message().map_err(|error| error.to_string())? {
                Control::KeepAlive => Ok(None),
                Control::PeerJoined => Ok(Some(RelayEvent::PeerJoined(frame.peer))),
                Control::PeerLeft => Ok(Some(RelayEvent::PeerLeft(frame.peer))),
            };
        }
    };
    // A client's frames all come from the host, whatever number they carry (its own).
    let peer = if is_host { frame.peer } else { HOST_PEER };
    Ok(Some(RelayEvent::Data { channel, peer, bytes: frame.payload }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_become_events() {
        let data = Frame::new(Channel::Transfer, 3, b"x".to_vec()).encode().unwrap();
        assert_eq!(
            event_of(&data, true),
            Ok(Some(RelayEvent::Data { channel: StreamChannel::Transfer, peer: 3, bytes: b"x".to_vec() }))
        );
        assert_eq!(
            event_of(&data, false),
            Ok(Some(RelayEvent::Data { channel: StreamChannel::Transfer, peer: HOST_PEER, bytes: b"x".to_vec() }))
        );
        let keep_alive = Frame::control(3, Control::KeepAlive).encode().unwrap();
        assert_eq!(event_of(&keep_alive, true), Ok(None));
        let left = Frame::control(0, Control::PeerLeft).encode().unwrap();
        assert_eq!(event_of(&left, false), Ok(Some(RelayEvent::PeerLeft(0))));
        assert!(event_of(&[7, 0, 0], true).is_err());
    }
}

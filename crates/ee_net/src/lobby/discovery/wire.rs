//! The discovery datagram: [`MAGIC`], a [`VERSION`] byte, a kind byte, then the kind's body.
//!
//! | kind | body |
//! |---|---|
//! | 1 Announce | [`Announce`] as JSON (camelCase, the lobby API's own serde forms) |
//! | 2 Removed | the pocket lobby's TCP port, 2 bytes big-endian |
//! | 3 Query | empty |
//!
//! A whole datagram is at most [`MAX_DATAGRAM`] bytes: one unfragmented UDP payload on any LAN. JSON rather than
//! postcard: `GameSummary` skips its empty optional fields, which only a self-describing format can read back.

use std::fmt;

use ee_lobby_api::game::GameMode;
use ee_lobby_api::GameSummary;
use serde::{Deserialize, Serialize};

/// The first four bytes of every discovery datagram ("EE LAN discovery").
pub const MAGIC: [u8; 4] = *b"EELD";
/// The wire version. A datagram of another version is skipped, never answered.
pub const VERSION: u8 = 1;
/// The largest datagram sent or accepted.
pub const MAX_DATAGRAM: usize = 1200;
/// Magic, version and kind.
pub const HEADER_LEN: usize = MAGIC.len() + 2;

const KIND_ANNOUNCE: u8 = 1;
const KIND_REMOVED: u8 = 2;
const KIND_QUERY: u8 = 3;

/// The three EE options the LAN browser shows beside a game (the original's game type, map type and start epoch).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserOptions {
    /// The game type: random map, scenario or saved game.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<GameMode>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub map_type: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_epoch: Option<u16>,
}

/// A hosted game as the LAN sees it: the lobby API's game-list entry, the browser's options and where its pocket
/// lobby listens (the TCP port; the address is the datagram's sender).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Announce {
    pub game: GameSummary,
    #[serde(default)]
    pub options: BrowserOptions,
    pub lobby_port: u16,
}

impl Announce {
    /// The slots still open.
    pub fn open_slots(&self) -> u8 {
        self.game.max_players.saturating_sub(self.game.players)
    }
}

/// One discovery datagram.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    /// A host's game: sent on start, on change, on every query and every 30 s.
    Announce(Box<Announce>),
    /// The game on this sender's `lobby_port` is gone.
    Removed { lobby_port: u16 },
    /// A browser asks every host to announce.
    Query,
}

/// Why a datagram was not encoded or not read. The browser and the advertiser skip such datagrams.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WireError {
    /// Larger than [`MAX_DATAGRAM`] (its size).
    TooLarge(usize),
    /// Shorter than the header, or than its kind's body.
    Short,
    /// Not a discovery datagram.
    Magic,
    /// Another version of the protocol.
    Version(u8),
    /// An unknown kind.
    Kind(u8),
    /// A body its kind cannot read.
    Body(String),
}

impl fmt::Display for WireError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooLarge(n) => write!(f, "a discovery datagram of {n} bytes (at most {MAX_DATAGRAM})"),
            Self::Short => f.write_str("a truncated discovery datagram"),
            Self::Magic => f.write_str("not a discovery datagram"),
            Self::Version(v) => write!(f, "discovery version {v} (this game speaks {VERSION})"),
            Self::Kind(k) => write!(f, "unknown discovery kind {k}"),
            Self::Body(e) => write!(f, "unreadable discovery body: {e}"),
        }
    }
}

impl std::error::Error for WireError {}

impl Message {
    /// The datagram's bytes; [`WireError::TooLarge`] when they would not fit in one.
    pub fn encode(&self) -> Result<Vec<u8>, WireError> {
        let mut out = Vec::with_capacity(256);
        out.extend_from_slice(&MAGIC);
        out.push(VERSION);
        match self {
            Self::Announce(announce) => {
                out.push(KIND_ANNOUNCE);
                serde_json::to_writer(&mut out, announce).map_err(|e| WireError::Body(e.to_string()))?;
            }
            Self::Removed { lobby_port } => {
                out.push(KIND_REMOVED);
                out.extend_from_slice(&lobby_port.to_be_bytes());
            }
            Self::Query => out.push(KIND_QUERY),
        }
        if out.len() > MAX_DATAGRAM {
            return Err(WireError::TooLarge(out.len()));
        }
        Ok(out)
    }

    /// Reads a datagram. Never panics: anything malformed is an error.
    pub fn decode(bytes: &[u8]) -> Result<Self, WireError> {
        if bytes.len() > MAX_DATAGRAM {
            return Err(WireError::TooLarge(bytes.len()));
        }
        if bytes.len() < HEADER_LEN {
            return Err(WireError::Short);
        }
        if bytes[..MAGIC.len()] != MAGIC {
            return Err(WireError::Magic);
        }
        let version = bytes[MAGIC.len()];
        if version != VERSION {
            return Err(WireError::Version(version));
        }
        let body = &bytes[HEADER_LEN..];
        match bytes[MAGIC.len() + 1] {
            KIND_ANNOUNCE => {
                let announce: Announce = serde_json::from_slice(body).map_err(|e| WireError::Body(e.to_string()))?;
                if announce.lobby_port == 0 {
                    return Err(WireError::Body("lobby port 0".into()));
                }
                Ok(Self::Announce(Box::new(announce)))
            }
            KIND_REMOVED => {
                let port: [u8; 2] = body.try_into().map_err(|_| WireError::Short)?;
                Ok(Self::Removed { lobby_port: u16::from_be_bytes(port) })
            }
            KIND_QUERY if body.is_empty() => Ok(Self::Query),
            KIND_QUERY => Err(WireError::Body("a query has no body".into())),
            kind => Err(WireError::Kind(kind)),
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use ee_lobby_api::{GameStatus, Id, Presence, UserSummary};

    use super::*;

    pub(crate) fn announce(id: &str, name: &str, lobby_port: u16) -> Announce {
        Announce {
            game: GameSummary {
                id: Id::try_from(id.to_owned()).expect("id"),
                name: name.to_owned(),
                host: UserSummary {
                    id: Id::try_from(format!("host-{id}")).expect("host id"),
                    name: "Host".to_owned(),
                    presence: Presence::InStaging,
                    room_id: None,
                    game_id: None,
                },
                players: 1,
                max_players: 4,
                status: GameStatus::Open,
                password_protected: true,
                skill: None,
                room_id: None,
                relay_rtt_ms: None,
                identity: None,
            },
            options: BrowserOptions { mode: Some(GameMode::RandomMap), map_type: Some(3), start_epoch: Some(2) },
            lobby_port,
        }
    }

    #[test]
    fn round_trips() {
        let a = announce("game0001", "Friday night", 8888);
        assert_eq!(a.open_slots(), 3);
        for m in [Message::Announce(Box::new(a)), Message::Removed { lobby_port: 8890 }, Message::Query] {
            let bytes = m.encode().expect("encode");
            assert!(bytes.len() <= MAX_DATAGRAM);
            assert_eq!(&bytes[..4], b"EELD");
            assert_eq!(bytes[4], VERSION);
            assert_eq!(Message::decode(&bytes), Ok(m));
        }
        assert_eq!(Message::Query.encode().unwrap(), b"EELD\x01\x03");
        assert_eq!(Message::Removed { lobby_port: 0x22b8 }.encode().unwrap(), b"EELD\x01\x02\x22\xb8");
    }

    #[test]
    fn options_are_optional() {
        let mut a = announce("game0001", "g", 8888);
        a.options = BrowserOptions::default();
        let bytes = Message::Announce(Box::new(a.clone())).encode().unwrap();
        assert!(!String::from_utf8_lossy(&bytes).contains("mapType"));
        assert_eq!(Message::decode(&bytes), Ok(Message::Announce(Box::new(a))));
        // a body without the options at all
        let mut v = serde_json::to_value(announce("game0001", "g", 8888)).unwrap();
        v.as_object_mut().unwrap().remove("options");
        let mut bytes = b"EELD\x01\x01".to_vec();
        bytes.extend(serde_json::to_vec(&v).unwrap());
        let Ok(Message::Announce(a)) = Message::decode(&bytes) else { panic!("decode") };
        assert_eq!(a.options, BrowserOptions::default());
    }

    #[test]
    fn oversized_is_refused_both_ways() {
        let mut a = announce("game0001", "g", 8888);
        a.game.name = "x".repeat(MAX_DATAGRAM);
        assert!(matches!(Message::Announce(Box::new(a)).encode(), Err(WireError::TooLarge(n)) if n > MAX_DATAGRAM));
        let mut bytes = b"EELD\x01\x03".to_vec();
        bytes.resize(MAX_DATAGRAM + 1, b' ');
        assert_eq!(Message::decode(&bytes), Err(WireError::TooLarge(MAX_DATAGRAM + 1)));
    }

    #[test]
    fn malformed_is_an_error_never_a_panic() {
        assert_eq!(Message::decode(b""), Err(WireError::Short));
        assert_eq!(Message::decode(b"EELD\x01"), Err(WireError::Short));
        assert_eq!(Message::decode(b"XXXX\x01\x03"), Err(WireError::Magic));
        assert_eq!(Message::decode(b"EELD\x02\x03"), Err(WireError::Version(2)));
        assert_eq!(Message::decode(b"EELD\x00\x01{}"), Err(WireError::Version(0)));
        assert_eq!(Message::decode(b"EELD\x01\x09"), Err(WireError::Kind(9)));
        assert_eq!(Message::decode(b"EELD\x01\x02\x22"), Err(WireError::Short));
        assert_eq!(Message::decode(b"EELD\x01\x02\x22\xb8\x00"), Err(WireError::Short));
        assert!(matches!(Message::decode(b"EELD\x01\x03x"), Err(WireError::Body(_))));
        assert!(matches!(Message::decode(b"EELD\x01\x01"), Err(WireError::Body(_))));
        assert!(matches!(Message::decode(b"EELD\x01\x01{\"game\":"), Err(WireError::Body(_))));
        assert!(matches!(Message::decode(b"EELD\x01\x01\xff\xfe"), Err(WireError::Body(_))));
        // a bad id inside a well-formed body
        let good = Message::Announce(Box::new(announce("game0001", "g", 8888))).encode().unwrap();
        let bad = String::from_utf8(good.clone()).unwrap().replace("game0001", "bad id!");
        assert!(matches!(Message::decode(bad.as_bytes()), Err(WireError::Body(_))));
        let zero = String::from_utf8(good.clone()).unwrap().replace("\"lobbyPort\":8888", "\"lobbyPort\":0");
        assert!(matches!(Message::decode(zero.as_bytes()), Err(WireError::Body(_))));
        // every prefix and a byte flip at every position: an error or a message, never a panic
        for n in 0..good.len() {
            let _ = Message::decode(&good[..n]);
            let mut flipped = good.clone();
            flipped[n] ^= 0xa5;
            let _ = Message::decode(&flipped);
        }
    }
}

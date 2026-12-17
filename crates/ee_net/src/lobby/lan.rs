//! The LAN mode of [`super::LobbyService`] (docs/progress/lan-on-lobby-protocol-plan.md L4): the server is a LAN
//! host's pocket lobby (`ee_lobby_pocket`) and the sign-in is the LAN join (a name and the game's password), so a
//! LAN session has no account ([`super::Connection::InLan`]).
//!
//! - Hosting ([`super::LobbyAction::HostLan`], [`LanHost`]) starts a pocket lobby in-process on the service's
//!   runtime ([`LanSetup::lobby_bind`]: 8888 plus the harness offset), signs the host's own client in with its
//!   `host_session`, and announces the game on discovery ([`super::discovery::Advertiser`]) until it ends.
//! - Joining ([`super::LobbyAction::JoinLan`], [`LanJoinRequest`]) reaches a found game's lobby
//!   ([`found_lobby_url`]) or a typed Direct Connect address ([`lobby_url`]: `host[:port]`, 8888 by default):
//!   `LobbyClient::for_lan`, `lan_join`, then `join_game`.
//! - Leaving, a kick, the host's dissolve or the stream's end close the LAN session (the host's pocket lobby shuts
//!   down) and the service waits for the next game ([`super::Connection::SignedOut`]).
//!
//! The `lan:` block of `config.yaml` ([`LanProtocol`], the saved Direct Connect list [`DirectEntry`]) is read here
//! too.

use std::fmt;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};

use ee_base::plat_core::config;
use ee_lobby_api::{GameSettings, GameSummary, Identity, Staging};
pub use ee_lobby_pocket::PocketLimits;

use super::action::Secret;
use super::discovery::{lan_port, Announce, BrowserOptions, DiscoveryConfig, POCKET_LOBBY_PORT};

pub use ee_lobby_client::client::LanMember;
/// A pocket lobby's address ([`found_lobby_url`], [`lobby_url`]).
pub use url::Url;

/// The game's datagram and transfer ports, without the harness offset (a direct launch names them).
pub const GAME_PORTS: (u16, u16) = ee_lobby_pocket::GAME_PORTS;

/// Where the LAN mode's sockets go.
#[derive(Debug, Clone)]
pub struct LanSetup {
    /// The hosted pocket lobby's address (`0.0.0.0:8888` plus the harness offset; port 0 in tests).
    pub lobby_bind: SocketAddr,
    /// Discovery's announcement while hosting; `None`: the game is not announced (Direct Connect only).
    pub discovery: Option<DiscoveryConfig>,
    /// The host's game ports a direct launch names.
    pub game_ports: (u16, u16),
    pub limits: PocketLimits,
}

impl LanSetup {
    /// The game's: the LAN ports with the harness slot's offset, announced by broadcast.
    pub fn game() -> Self {
        Self {
            lobby_bind: SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), lan_port(POCKET_LOBBY_PORT)),
            discovery: Some(DiscoveryConfig::lan()),
            game_ports: (lan_port(GAME_PORTS.0), lan_port(GAME_PORTS.1)),
            limits: PocketLimits::default(),
        }
    }
}

/// A LAN game to host.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LanHost {
    /// The game's name (1 to 32 characters).
    pub game_name: String,
    /// The game's password; `None` or empty: open to all.
    pub password: Option<Secret>,
    /// The host's LAN name.
    pub name: String,
    /// 2 to 8.
    pub max_players: u8,
    pub identity: Identity,
    /// The first settings.
    pub settings: GameSettings,
}

/// A LAN game to join: its pocket lobby, this player's LAN name, the game's password.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LanJoinRequest {
    /// The pocket lobby ([`found_lobby_url`], [`lobby_url`]).
    pub lobby: Url,
    pub name: String,
    pub password: Option<Secret>,
    pub identity: Identity,
}

/// Why a typed Direct Connect address is refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BadAddress(pub String);

impl fmt::Display for BadAddress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?} is not a host or host:port", self.0)
    }
}

impl std::error::Error for BadAddress {}

/// The pocket lobby at `lobby` (a found game's [`super::discovery::FoundGame::lobby`]).
pub fn found_lobby_url(lobby: SocketAddr) -> Url {
    Url::parse(&format!("http://{lobby}/")).expect("a socket address is a URL's host and port")
}

/// The pocket lobby at a typed Direct Connect address: `host`, `host:port`, an IPv6 address alone or as
/// `[address]:port`; the port defaults to the pocket lobby's ([`POCKET_LOBBY_PORT`] plus the harness offset).
pub fn lobby_url(address: &str) -> Result<Url, BadAddress> {
    let bad = || BadAddress(address.to_owned());
    let text = address.trim();
    if text.is_empty() || text.chars().any(|c| c.is_whitespace() || c.is_control() || "/?#@\\".contains(c)) {
        return Err(bad());
    }
    let default_port = lan_port(POCKET_LOBBY_PORT);
    let (host, port) = if let Ok(socket) = text.parse::<SocketAddr>() {
        (socket.ip().to_string(), socket.port())
    } else if let Ok(ip) = text.parse::<IpAddr>() {
        (ip.to_string(), default_port)
    } else if let Some((host, port)) = text.rsplit_once(':') {
        let port = port.parse::<u16>().map_err(|_| bad())?;
        (host.to_owned(), port)
    } else {
        (text.to_owned(), default_port)
    };
    if port == 0 || host.is_empty() {
        return Err(bad());
    }
    let host = match host.parse::<IpAddr>() {
        Ok(IpAddr::V6(ip)) => format!("[{ip}]"),
        _ => host,
    };
    let url = Url::parse(&format!("http://{host}:{port}/")).map_err(|_| bad())?;
    if url.host().is_none() || url.path() != "/" {
        return Err(bad());
    }
    Ok(url)
}

/// What discovery announces for a hosted game: its summary, the browser's options from its settings, the lobby's
/// port.
pub fn announce(game: GameSummary, staging: Option<&Staging>, lobby_port: u16) -> Announce {
    let options = staging
        .map(|staging| BrowserOptions {
            mode: staging.settings.mode,
            map_type: staging.settings.map_type,
            start_epoch: staging.settings.start_epoch,
        })
        .unwrap_or_default();
    Announce { game, options, lobby_port }
}

// ---- the `lan:` block of `config.yaml`

/// The block's name in `config.yaml`.
pub const BLOCK: &str = "lan";
/// Which LAN stack the game uses ([`LanProtocol`]).
pub const PROTOCOL: &str = "protocol";
/// The saved Direct Connect list ([`DirectEntry`]).
pub const DIRECT: &str = "direct";

/// Which LAN stack the game's LAN and Direct Connect screens use (`lan.protocol`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum LanProtocol {
    /// The ported WON LAN lobby (until L6 deletes it).
    Won,
    /// The lobby protocol: the pocket lobby, discovery and the lobby service (the default since L5).
    #[default]
    Lobby,
}

impl LanProtocol {
    /// `won` or `lobby` (empty: the default).
    pub fn parse(text: &str) -> Result<Self, String> {
        match text.trim() {
            "" => Ok(Self::default()),
            "won" | "WON" => Ok(Self::Won),
            "lobby" => Ok(Self::Lobby),
            other => Err(format!("{BLOCK}.{PROTOCOL} must be won or lobby, not {other:?}")),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Won => "won",
            Self::Lobby => "lobby",
        }
    }
}

/// A key's text in `config.yaml` (up to a NUL).
fn stored(key: &str) -> Option<String> {
    config::get_string(BLOCK.as_bytes(), key.as_bytes(), usize::MAX).map(|value| {
        let end = value.iter().position(|&b| b == 0).unwrap_or(value.len());
        String::from_utf8_lossy(&value[..end]).into_owned()
    })
}

/// `lan.protocol` from `config.yaml` (written with its default when missing; a bad value is said on stderr and
/// gives the default).
pub fn read_protocol() -> LanProtocol {
    let Some(text) = stored(PROTOCOL) else {
        config::set_string(BLOCK.as_bytes(), PROTOCOL.as_bytes(), LanProtocol::default().as_str().as_bytes());
        return LanProtocol::default();
    };
    LanProtocol::parse(&text).unwrap_or_else(|error| {
        eprintln!("config.yaml: {error}: the LAN lobby on the lobby protocol is used");
        LanProtocol::default()
    })
}

/// A saved Direct Connect game: the name the player gave it and its address (`host[:port]`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirectEntry {
    pub name: String,
    pub address: String,
}

impl DirectEntry {
    /// An entry as it can be saved: the address without spaces or `;`, the name without `;` and outer spaces (an
    /// empty name is the address). `None` for an empty address.
    pub fn new(name: &str, address: &str) -> Option<Self> {
        let address: String = address.chars().filter(|c| !c.is_whitespace() && *c != ';').collect();
        if address.is_empty() {
            return None;
        }
        let name: String = name.chars().filter(|&c| c != ';' && !c.is_control()).collect();
        let name = name.trim();
        let name = if name.is_empty() { address.clone() } else { name.to_owned() };
        Some(Self { name, address })
    }
}

/// The saved list's text: `address name; address name; ...` (the address first, as it has no spaces).
pub fn format_direct(entries: &[DirectEntry]) -> String {
    entries.iter().map(|entry| format!("{} {}", entry.address, entry.name)).collect::<Vec<_>>().join("; ")
}

/// The saved list from its text ([`format_direct`]); empty entries are skipped.
pub fn parse_direct(text: &str) -> Vec<DirectEntry> {
    text.split(';')
        .filter_map(|entry| {
            let entry = entry.trim();
            let (address, name) = entry.split_once(' ').unwrap_or((entry, ""));
            DirectEntry::new(name, address)
        })
        .collect()
}

/// The saved Direct Connect list (`lan.direct`).
pub fn read_direct() -> Vec<DirectEntry> {
    stored(DIRECT).map(|text| parse_direct(&text)).unwrap_or_default()
}

/// Saves the Direct Connect list (`lan.direct`).
pub fn save_direct(entries: &[DirectEntry]) {
    config::set_string(BLOCK.as_bytes(), DIRECT.as_bytes(), format_direct(entries).as_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typed_addresses() {
        let url = |text: &str| lobby_url(text).map(|url| url.to_string());
        let port = lan_port(POCKET_LOBBY_PORT);
        assert_eq!(url("192.168.1.20"), Ok(format!("http://192.168.1.20:{port}/")));
        assert_eq!(url(" 192.168.1.20:9000 "), Ok("http://192.168.1.20:9000/".to_owned()));
        assert_eq!(url("gamebox.lan"), Ok(format!("http://gamebox.lan:{port}/")));
        assert_eq!(url("gamebox.lan:8890"), Ok("http://gamebox.lan:8890/".to_owned()));
        assert_eq!(url("::1"), Ok(format!("http://[::1]:{port}/")));
        assert_eq!(url("[fe80::1]:8888"), Ok("http://[fe80::1]:8888/".to_owned()));
        for bad in ["", "  ", "host:", "host:0", "host:99999", "a b", "http://x/", "x/y", "user@host", ":8888"] {
            assert!(lobby_url(bad).is_err(), "{bad:?}");
        }
        let found = found_lobby_url("10.0.0.5:8888".parse().unwrap());
        assert_eq!(found.as_str(), "http://10.0.0.5:8888/");
    }

    #[test]
    fn the_protocol_switch() {
        assert_eq!(LanProtocol::parse(""), Ok(LanProtocol::Lobby));
        assert_eq!(LanProtocol::parse("won"), Ok(LanProtocol::Won));
        assert_eq!(LanProtocol::parse(" lobby "), Ok(LanProtocol::Lobby));
        assert!(LanProtocol::parse("pocket").unwrap_err().starts_with("lan.protocol"));
        assert_eq!(LanProtocol::default().as_str(), "lobby");
    }

    #[test]
    fn the_saved_direct_list_round_trips() {
        let entries = vec![
            DirectEntry::new("Bob's box", "192.168.1.20").unwrap(),
            DirectEntry::new("", "gamebox.lan:8890").unwrap(),
            DirectEntry::new("semi;colon", " 10.0.0.1 ").unwrap(),
        ];
        assert_eq!(entries[1].name, "gamebox.lan:8890", "an empty name is the address");
        assert_eq!(entries[2], DirectEntry { name: "semicolon".into(), address: "10.0.0.1".into() });
        let text = format_direct(&entries);
        assert_eq!(text, "192.168.1.20 Bob's box; gamebox.lan:8890 gamebox.lan:8890; 10.0.0.1 semicolon");
        assert_eq!(parse_direct(&text), entries);
        assert!(parse_direct("").is_empty());
        assert!(parse_direct(" ; ;").is_empty());
        assert!(DirectEntry::new("x", "  ").is_none());
    }

    #[test]
    fn the_announcement_takes_the_browser_options_from_the_settings() {
        let game: GameSummary = serde_json::from_value(serde_json::json!({
            "id": "game0001", "name": "Friday", "host": {"id": "user0001", "name": "Max", "presence": "in_staging"},
            "players": 1, "maxPlayers": 4, "status": "open", "passwordProtected": false}))
        .unwrap();
        let staging: Staging = serde_json::from_value(serde_json::json!({
            "game": game, "slots": [], "revision": 3,
            "settings": {"mode": "random_map", "mapType": 4, "startEpoch": 2, "mapSize": 1}}))
        .unwrap();
        let announce = announce(game.clone(), Some(&staging), 8890);
        assert_eq!(announce.lobby_port, 8890);
        assert_eq!(announce.options.map_type, Some(4));
        assert_eq!(announce.options.start_epoch, Some(2));
        assert!(announce.options.mode.is_some());
        assert_eq!(super::announce(game, None, 8888).options, BrowserOptions::default());
    }
}

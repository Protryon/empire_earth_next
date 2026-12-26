//! The `lobby:` block of `config.yaml` (docs/progress/lobby-protocol-plan.md "Configuration"), read through the
//! game's settings store (`ee_base::plat_core::config`) and checked by [`LobbyConfig::settings`]:
//!
//! ```yaml
//! lobby:
//!   server: https://play.eenext.workers.dev/ # an explicit empty string keeps LAN only
//!   allow_insecure_loopback: false  # http:// only to 127.0.0.1/::1 (tests, local servers)
//!   ca_file: ""                     # an extra CA (PEM) for a self-hosted server with a private CA
//! ```
//!
//! A bad value never stops the game: [`read`] says why on stderr and turns Internet play off.

use std::fmt;

use ee_base::plat_core::config;
use ee_lobby_api::{config::DEFAULT_SERVER, ConfigError, LobbyConfig, LobbySettings};

/// The block's name in `config.yaml`.
pub const BLOCK: &str = "lobby";
/// The service's URL.
pub const SERVER: &str = "server";
/// Allow `http://` to a loopback address.
pub const ALLOW_INSECURE_LOOPBACK: &str = "allow_insecure_loopback";
/// An extra CA certificate.
pub const CA_FILE: &str = "ca_file";

/// Why the `lobby` block is not used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SettingsError {
    /// A key that must be `true` or `false` is something else.
    NotABoolean { key: &'static str, value: String },
    /// The values read but are refused (the server URL's checks).
    Config(ConfigError),
}

impl fmt::Display for SettingsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotABoolean { key, value } => write!(f, "{BLOCK}.{key} must be true or false, not {value:?}"),
            Self::Config(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for SettingsError {}

/// A YAML 1.2 core boolean; empty: `false` (the key's default).
fn boolean(key: &'static str, value: &str) -> Result<bool, SettingsError> {
    match value.trim() {
        "" | "false" | "False" | "FALSE" => Ok(false),
        "true" | "True" | "TRUE" => Ok(true),
        other => Err(SettingsError::NotABoolean { key, value: other.to_owned() }),
    }
}

/// The block from `get` (a key's text, `None` when missing; missing keys take their defaults).
pub fn config_from(mut get: impl FnMut(&str) -> Option<String>) -> Result<LobbyConfig, SettingsError> {
    let allow = get(ALLOW_INSECURE_LOOPBACK).unwrap_or_default();
    Ok(LobbyConfig {
        server: get(SERVER).unwrap_or_else(|| DEFAULT_SERVER.to_owned()),
        allow_insecure_loopback: boolean(ALLOW_INSECURE_LOOPBACK, &allow)?,
        ca_file: get(CA_FILE).unwrap_or_default(),
    })
}

/// The checked settings from `get` (see [`config_from`]).
pub fn settings_from(get: impl FnMut(&str) -> Option<String>) -> Result<LobbySettings, SettingsError> {
    config_from(get)?.settings().map_err(SettingsError::Config)
}

/// LAN only: no server.
pub fn lan_only() -> LobbySettings {
    LobbySettings { server: None, ca_file: None }
}

/// A key's text in `config.yaml` (up to a NUL, as the game's other readers stop).
fn stored(key: &str) -> Option<String> {
    config::get_string(BLOCK.as_bytes(), key.as_bytes(), usize::MAX).map(|value| {
        let end = value.iter().position(|&b| b == 0).unwrap_or(value.len());
        String::from_utf8_lossy(&value[..end]).into_owned()
    })
}

/// The game's lobby settings from `config.yaml`. Missing keys are written with their defaults (as the game writes
/// every missing setting, so the file shows them); a refused block is reported on stderr and gives LAN only.
pub fn read() -> LobbySettings {
    if stored(SERVER).is_none() {
        config::set_string(BLOCK.as_bytes(), SERVER.as_bytes(), DEFAULT_SERVER.as_bytes());
    }
    if stored(ALLOW_INSECURE_LOOPBACK).is_none() {
        config::set_bool(BLOCK.as_bytes(), ALLOW_INSECURE_LOOPBACK.as_bytes(), false);
    }
    if stored(CA_FILE).is_none() {
        config::set_string(BLOCK.as_bytes(), CA_FILE.as_bytes(), b"");
    }
    match settings_from(stored) {
        Ok(settings) => settings,
        Err(error) => {
            eprintln!("config.yaml: {error}: Internet play is off");
            lan_only()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn from(pairs: &[(&str, &str)]) -> Result<LobbySettings, SettingsError> {
        settings_from(|key| pairs.iter().find(|(k, _)| *k == key).map(|(_, v)| (*v).to_owned()))
    }

    #[test]
    fn new_install_uses_the_cloudflare_lobby() {
        assert_eq!(from(&[]).unwrap().server.unwrap().as_str(), "https://play.eenext.workers.dev/");
        assert_eq!(from(&[(CA_FILE, "")]), LobbyConfig::default().settings().map_err(SettingsError::Config));
    }

    #[test]
    fn explicit_empty_server_preserves_lan_only() {
        assert_eq!(from(&[(SERVER, " ")]), Ok(lan_only()));
        assert_eq!(from(&[(SERVER, ""), (ALLOW_INSECURE_LOOPBACK, "false"), (CA_FILE, "")]), Ok(lan_only()));
    }

    #[test]
    fn a_server_and_a_ca() {
        let settings = from(&[(SERVER, "https://lobby.example.org"), (CA_FILE, "ca.pem")]).unwrap();
        assert_eq!(settings.server.unwrap().as_str(), "https://lobby.example.org/");
        assert_eq!(settings.ca_file.unwrap().to_str(), Some("ca.pem"));
    }

    #[test]
    fn loopback_needs_the_switch() {
        let local = "http://127.0.0.1:8080";
        assert!(from(&[(SERVER, local), (ALLOW_INSECURE_LOOPBACK, "true")]).unwrap().server.is_some());
        assert_eq!(from(&[(SERVER, local)]), Err(SettingsError::Config(ConfigError::InsecureNotAllowed)));
    }

    #[test]
    fn bad_values_are_errors_that_name_the_key() {
        let error = from(&[(ALLOW_INSECURE_LOOPBACK, "yes")]).unwrap_err();
        assert!(error.to_string().starts_with("lobby.allow_insecure_loopback"), "{error}");
        let error = from(&[(SERVER, "ftp://lobby.example.org")]).unwrap_err();
        assert!(error.to_string().starts_with("lobby.server"), "{error}");
    }
}

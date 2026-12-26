//! The LAN pocket lobby (docs/progress/lan-on-lobby-protocol-plan.md): a LAN host's in-process lobby serves its one
//! game with this API's game, staging, file and event routes, and no accounts. A player joins by name
//! (`POST /v1/lan/join`, [`LanJoin`]) and gets a session token valid only for that game ([`LanSession`]). The pocket
//! lobby says what it is in `GET /v1/info` ([`crate::ServerInfo::lan`]).

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::validate::{check_length, check_optional_max, limits, Validate, ValidationError, Violation};
use crate::Id;

/// What a LAN pocket lobby says about itself (`ServerInfo.lan`): its game, its host, whether a password is needed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct LanServer {
    /// The one game this lobby serves.
    pub game_id: Id,
    /// The host's LAN name.
    pub host: String,
    /// Whether joining needs the game's password.
    pub password_protected: bool,
}

/// `POST /v1/lan/join`: a LAN name and the game's password, if it has one.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct LanJoin {
    /// The player's LAN name: unique in the game (compared case-insensitively), no control characters, no spaces
    /// at either end.
    #[schema(min_length = 1, max_length = 16)]
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false, max_length = 32, write_only)]
    pub password: Option<String>,
}

impl Validate for LanJoin {
    fn validate(&self) -> Result<(), ValidationError> {
        check_lan_name("name", &self.name)?;
        check_optional_max("password", self.password.as_deref(), limits::ROOM_PASSWORD_MAX)
    }
}

/// A LAN name: 1 to [`limits::LAN_NAME_MAX`] characters, no control characters, no white space at either end.
pub fn check_lan_name(field: &'static str, value: &str) -> Result<(), ValidationError> {
    check_length(field, value, 1, limits::LAN_NAME_MAX)?;
    if value.trim() != value || value.chars().any(char::is_control) {
        return Err(ValidationError { field, violation: Violation::Format("LAN name") });
    }
    Ok(())
}

/// Who a LAN session stands for ([`LanSession`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LanMember {
    pub id: Id,
    pub name: String,
    pub game_id: Id,
}

/// The session a LAN join opens: the bearer token for this game's lobby, and the member it stands for. It has no
/// refresh token and lasts until the player leaves the game or the lobby ends.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct LanSession {
    pub access_token: String,
    /// The player's id in this game.
    pub id: Id,
    /// The player's LAN name.
    pub name: String,
    /// The game to join next (`POST /v1/games/{gameId}/players`).
    pub game_id: Id,
}

impl std::fmt::Debug for LanJoin {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LanJoin")
            .field("name", &self.name)
            .field("password", &self.password.as_ref().map(|_| "***"))
            .finish()
    }
}

impl std::fmt::Debug for LanSession {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LanSession")
            .field("access_token", &"***")
            .field("id", &self.id)
            .field("name", &self.name)
            .field("game_id", &self.game_id)
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn joins_validate_names() {
        let join: LanJoin = serde_json::from_value(json!({"name": "Max"})).unwrap();
        assert!(join.password.is_none() && join.validate().is_ok());
        for bad in ["", " Max", "Max ", "M\u{7}x", "a-name-far-too-long"] {
            let join = LanJoin { name: bad.to_owned(), password: None };
            assert!(join.validate().is_err(), "{bad:?}");
        }
        assert!(LanJoin { name: "Ädäm Ö".to_owned(), password: Some("x".repeat(33)) }.validate().is_err());
        assert!(!format!("{:?}", LanJoin { name: "Max".into(), password: Some("secret".into()) }).contains("secret"));
    }

    #[test]
    fn sessions_round_trip_and_hide_the_token() {
        let json = json!({"accessToken": "tok-secret", "id": "member_01", "name": "Max", "gameId": "game_0001"});
        let session: LanSession = serde_json::from_value(json.clone()).unwrap();
        assert_eq!(serde_json::to_value(&session).unwrap(), json);
        assert!(!format!("{session:?}").contains("tok-secret"));
    }
}

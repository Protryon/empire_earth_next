//! The staging room's texts from the lobby's resource files, and the chat texts made from their markup.

use super::*;

/// The lobby's texts the screen shows, from its resource files (`crate::lobby::strings`, the old GUI's ids:
/// `resource.name`). The numbered lists are the ones the game's option values index (`GameOptionsCtrl`: "keep these
/// numbered options in this order because they are looked up by id").
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Texts {
    /// `GameOptionsCtrl.GameType1..`: Random Map, Saved Game, Scenario (option 0's values)
    pub game_types: Vec<String>,
    /// `GameOptionsCtrl.MapSize1..`
    pub map_sizes: Vec<String>,
    /// `GameOptionsCtrl.Epoch1..`
    pub epochs: Vec<String>,
    /// `GameOptionsCtrl.Resources1..`
    pub resources: Vec<String>,
    /// `GameOptionsCtrl.GameVariant1..`
    pub variants: Vec<String>,
    /// `GameOptionsCtrl.Difficulty1..`
    pub difficulties: Vec<String>,
    /// `GameOptionsCtrl.GameSpeed1..`
    pub speeds: Vec<String>,
    /// `GameOptionsCtrl.GameType`, `.MapType`, `.MapSize`, `.StartingEpoch`, `.EndingEpoch`, `.Resources`,
    /// `.GameVariant`, `.DifficultyLevel`, `.GameSpeed`, `.GameUnitLimit`
    pub game_type: String,
    pub map_type: String,
    pub map_size: String,
    pub starting_epoch: String,
    pub ending_epoch: String,
    pub resources_label: String,
    pub game_variant: String,
    pub difficulty: String,
    pub game_speed: String,
    pub unit_limit: String,
    /// `GameOptionsCtrl.NumberOfWonders`, `.WondersOff`
    pub wonders_label: String,
    pub wonders_off: String,
    /// `GameOptionsCtrl.RevealMap`, `.LockTeams`, `.LockSpeed`, `.UseCustomCivs`, `.VictoryAllowed`
    pub reveal_map: String,
    pub lock_teams: String,
    pub lock_speed: String,
    pub custom_civs: String,
    pub victory_allowed: String,
    /// port: Lock Difficulty's label, the game's string (the original's lobby resources have none; the host sets it)
    pub lock_difficulty: String,
    /// `LobbyGlobal.Lan`, `.DirectConnect`, `.Game`, `.Options`, `.Help`, `RootScreen.Logout`
    pub lan_tab: String,
    pub lobby_tab: String,
    pub direct_connect_tab: String,
    pub game_tab: String,
    pub options_tab: String,
    pub help_tab: String,
    pub logout: String,
    /// `GameStagingCtrl.Game`, `.GameOptions`, `.LobbyChat`, `.TeamChat`
    pub game_prefix: String,
    pub game_options: String,
    pub lobby_chat: String,
    pub team_chat: String,
    /// `ChatCtrl.NormalChat` ("<l1>: <c1><s1>"): a line in a chat room (the team's room too: its lines need no
    /// "(Team)", which `.TeamChat` puts on a team line shown in another room)
    pub normal_chat_line: String,
    pub emote: String,
    /// `GameStagingCtrl.Ready`, `.NotReady`, `.StartGame`, `.LeaveGame`, `.DissolveGame`
    pub ready: String,
    pub not_ready: String,
    pub start_game: String,
    pub leave_game: String,
    pub dissolve_game: String,
    /// `PlayerOptionsCtrl.PlayersHeading`, `.TeamHeading`, `.CitizensHeading`
    pub players_heading: String,
    pub team_heading: String,
    pub citizens_heading: String,
    /// `PlayerOptionsCtrl.SlotOpen`, `.SlotComputer`, `.SlotClosed`, `.Observe`
    pub slot_open: String,
    pub slot_computer: String,
    pub slot_closed: String,
    pub observe: String,
    /// `PlayerOptionsCtrl.TransferPercent` ("<s1>%")
    pub transfer_percent: String,
    /// `GameUserListCtrl.Kick`, `.Ban`
    pub kick: String,
    pub ban: String,
    /// `ChatCtrl.PlayerKicked`, `.PlayerBanned` (with the chat's markup: `<l1>` the player, `<cN>` colours)
    pub player_kicked: String,
    pub player_banned: String,
    /// `ChatCtrl.Send`
    pub send: String,
    pub ask_to_join: String,
    pub ask_to_join_expl: String,
    pub whisper_commands: String,
    pub reply_commands: String,
    pub clear_commands: String,
    pub you_whisper: String,
    pub whispers_to_you: String,
    pub accept: String,
    pub reject: String,
    /// `ChatCtrl.EnteringRoom` (`"<c9>Entering <c8><s1>"`)
    pub entering_room: String,
    /// `EELobbyGame.EveryoneOnSameTeam`
    pub everyone_on_same_team: String,
    /// `LobbyGlobal.Cancel`
    pub cancel: String,
}

impl Texts {
    /// The texts from a lookup by resource and name (`None`: no such text; it shows its id).
    pub fn read(lookup: impl Fn(&str, &str) -> Option<String>) -> Texts {
        let get = |r: &str, n: &str| lookup(r, n).unwrap_or_else(|| format!("{r}.{n}"));
        let options_lookup =
            |prefix: &str| (1..).map_while(|n| lookup("GameOptionsCtrl", &format!("{prefix}{n}"))).collect();
        Texts {
            game_types: options_lookup("GameType"),
            map_sizes: options_lookup("MapSize"),
            epochs: options_lookup("Epoch"),
            resources: options_lookup("Resources"),
            variants: options_lookup("GameVariant"),
            difficulties: options_lookup("Difficulty"),
            speeds: options_lookup("GameSpeed"),
            game_type: get("GameOptionsCtrl", "GameType"),
            map_type: get("GameOptionsCtrl", "MapType"),
            map_size: get("GameOptionsCtrl", "MapSize"),
            starting_epoch: get("GameOptionsCtrl", "StartingEpoch"),
            ending_epoch: get("GameOptionsCtrl", "EndingEpoch"),
            resources_label: get("GameOptionsCtrl", "Resources"),
            game_variant: get("GameOptionsCtrl", "GameVariant"),
            difficulty: get("GameOptionsCtrl", "DifficultyLevel"),
            game_speed: get("GameOptionsCtrl", "GameSpeed"),
            unit_limit: get("GameOptionsCtrl", "GameUnitLimit"),
            wonders_label: get("GameOptionsCtrl", "NumberOfWonders"),
            wonders_off: get("GameOptionsCtrl", "WondersOff"),
            reveal_map: get("GameOptionsCtrl", "RevealMap"),
            lock_teams: get("GameOptionsCtrl", "LockTeams"),
            lock_speed: get("GameOptionsCtrl", "LockSpeed"),
            custom_civs: get("GameOptionsCtrl", "UseCustomCivs"),
            victory_allowed: get("GameOptionsCtrl", "VictoryAllowed"),
            lock_difficulty: String::new(),
            lobby_tab: get("LobbyGlobal", "Lobby"),
            lan_tab: get("LobbyGlobal", "Lan"),
            direct_connect_tab: get("LobbyGlobal", "DirectConnect"),
            game_tab: get("LobbyGlobal", "Game"),
            options_tab: get("LobbyGlobal", "Options"),
            help_tab: get("LobbyGlobal", "Help"),
            logout: get("RootScreen", "Logout"),
            game_prefix: get("LobbyGlobal", "Game"),
            game_options: get("GameStagingCtrl", "GameOptions"),
            lobby_chat: get("GameStagingCtrl", "LobbyChat"),
            team_chat: get("GameStagingCtrl", "TeamChat"),
            normal_chat_line: get("ChatCtrl", "NormalChat"),
            emote: get("ChatCtrl", "Emote"),
            ready: get("GameStagingCtrl", "Ready"),
            not_ready: get("GameStagingCtrl", "NotReady"),
            start_game: get("GameStagingCtrl", "StartGame"),
            leave_game: get("GameStagingCtrl", "LeaveGame"),
            dissolve_game: get("GameStagingCtrl", "DissolveGame"),
            players_heading: get("PlayerOptionsCtrl", "PlayersHeading"),
            team_heading: get("PlayerOptionsCtrl", "TeamHeading"),
            citizens_heading: get("PlayerOptionsCtrl", "CitizensHeading"),
            slot_open: get("PlayerOptionsCtrl", "SlotOpen"),
            slot_computer: get("PlayerOptionsCtrl", "SlotComputer"),
            slot_closed: get("PlayerOptionsCtrl", "SlotClosed"),
            observe: get("PlayerOptionsCtrl", "Observe"),
            transfer_percent: get("PlayerOptionsCtrl", "TransferPercent"),
            kick: get("GameUserListCtrl", "Kick"),
            ban: get("GameUserListCtrl", "Ban"),
            player_kicked: get("ChatCtrl", "PlayerKicked"),
            player_banned: get("ChatCtrl", "PlayerBanned"),
            send: get("ChatCtrl", "Send"),
            ask_to_join: get("ChatCtrl", "SomeoneAsksToJoin"),
            ask_to_join_expl: get("ChatCtrl", "SomeoneAsksToJoinExpl"),
            whisper_commands: get("ChatCommandLogic", "Whisper"),
            reply_commands: get("ChatCommandLogic", "Reply"),
            clear_commands: get("ChatCommandLogic", "Clear"),
            you_whisper: get("ChatCtrl", "YouWhisper"),
            whispers_to_you: get("ChatCtrl", "SomeoneWhispersToYou"),
            accept: get("ChatCtrl", "Accept"),
            reject: get("ChatCtrl", "Reject"),
            entering_room: get("ChatCtrl", "EnteringRoom"),
            everyone_on_same_team: get("EELobbyGame", "EveryoneOnSameTeam"),
            cancel: get("LobbyGlobal", "Cancel"),
        }
    }

    /// The Wonders combo entries (`WondersOff`, `"1"`..=`"6"`).
    pub fn wonders_options(&self) -> Vec<String> {
        let mut opts = Vec::with_capacity(WONDERS_COUNT);
        opts.push(self.wonders_off.clone());
        for n in 1..WONDERS_COUNT {
            opts.push(n.to_string());
        }
        opts
    }

    /// A percentage in the lobby's words (`TransferPercent`).
    pub fn percent(&self, pct: u8) -> String {
        crate::lobby::strings::fill(&self.transfer_percent, &[&pct.to_string()])
    }

    /// An observer's occupant as the slot list names it.
    pub(super) fn observer_label(&self, kind: &ObserverKind) -> String {
        match kind {
            ObserverKind::Open => self.observe.clone(),
            ObserverKind::Closed => self.slot_closed.clone(),
            ObserverKind::Human { name, .. } => name.clone(),
        }
    }
}

/// A chat line of the lobby's (`ChatCtrl`'s markup) as plain text: `<l1>` is `name`, the colour and font marks
/// (`<cN>`, `<fN>`) go.
pub fn chat_text(markup: &str, name: &str) -> String {
    chat_text_with(markup, name, None)
}

/// [`chat_text`] with the said text for `<s1>` (`ChatCtrl.NormalChat`, `.TeamChat`).
pub fn chat_text_with(markup: &str, name: &str, said: Option<&str>) -> String {
    let mut out = String::with_capacity(markup.len() + name.len());
    let mut rest = markup;
    while let Some(start) = rest.find('<') {
        out.push_str(&rest[..start]);
        let tail = &rest[start..];
        // a mark: `<`, its kind (an ASCII letter), digits, `>`
        let kind = tail.as_bytes().get(1).copied();
        let digits = tail.get(2..).map_or(0, |d| d.bytes().take_while(u8::is_ascii_digit).count());
        let closed = digits > 0 && tail.as_bytes().get(2 + digits) == Some(&b'>');
        match kind {
            Some(b'c' | b'f') if closed => rest = &tail[3 + digits..],
            Some(b'l') if closed && digits == 1 && tail.as_bytes()[2] == b'1' => {
                out.push_str(name);
                rest = &tail[3 + digits..];
            }
            Some(b's') if closed && digits == 1 && tail.as_bytes()[2] == b'1' && said.is_some() => {
                out.push_str(said.unwrap_or_default());
                rest = &tail[3 + digits..];
            }
            _ => {
                out.push('<');
                rest = &tail[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

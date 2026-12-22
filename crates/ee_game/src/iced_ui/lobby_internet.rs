//! The Internet / Online Multiplayer Lobby & Account screens (Phase 2.4b) in iced:
//! - **Multiplayer Root / Mode Shell (`LobbyRootScreen`)**: mode navigation tabs (Internet, LAN, Direct Connect),
//!   Options, Back to Main Menu, MOTD / Server News panel, and connection status indicator.
//! - **Account / Login & Create Account View (`LobbyLoginView`)**: username, masked password, Remember Password
//!   toggle, Login button, Create Account sub-view with email/password/TOU validation and scrollable Terms of Use
//!   (`TOUDialog`) with Accept/Decline.
//! - **Internet Lobby Browser & Chat Rooms (`InternetLobbyView`)**: Room List sidebar with Create Room modal
//!   (validated via [`check_name_and_password`]), Game List table with Open/All filtering and Join/Host/Refresh,
//!   Player List sidebar with Friend/Muted/Ignored/Mod badges + Whisper/Add Friend/Ignore, and Multi-channel Chat
//!   (Room, Whispers, System/MOTD) with `/w` whisper parsing.
//!
//! The lobby service's controller (`lobby_screens::protocol`) fills the snapshot and takes the actions. Pure-Rust, 0-`unsafe`
//! state machine over [`LobbyInternetHost`], wired in `iced_ui/mod.rs`.

mod backdrop;
pub mod friends;
mod rooms;
mod splitter;
pub use splitter::Split;
pub mod users;

use super::lobby_screens::chat::{parse_chat_commands, with_history, ChatInput, Recall};
pub use super::lobby_screens::chat::{parse_chat_input, whisper_commands, ParsedChat};
use crate::lobby::types::{InternetFriend, InternetFriendAction};
use crate::lobby::types::{InternetTab, WhisperTarget};
use ee_iced::{Element, ProbeWrap, UiRenderer};
use iced_core::{alignment, Border, Color, Font, Length, Size};
use iced_widget::{button, column, container, image, row, scrollable, text, text_input, Space, Stack};

use super::lobby_screens::fonts::{LobbyFontId, LobbyFonts};
use super::lobby_screens::server_details::{self as info, Choice, Server};
use super::lobby_screens::server_list::{self, Column};
use super::lobby_screens::skin::{
    self, place_design, place_in_tab_bg, EtchedSeparator, LobbyButton, LobbyCheck, LobbySkinAssets, LobbySpriteButton,
    NineSlicePanel, SunkenFrame3D,
};
use super::theme::{self, DESIGN};
use super::toolkit_text::FontCache;

/// Form ID associated with the Internet lobby & account screens.
pub const FORM_LOBBY_INTERNET: u32 = 31;

/// Maximum number of room rows probed in the Room List sidebar.
pub const MAX_PROBED_ROOMS: usize = 12;
/// Maximum number of game rows probed in the Game List table.
pub const MAX_PROBED_GAMES: usize = 16;
/// Maximum number of player rows probed in the Player List sidebar.
pub const MAX_PROBED_PLAYERS: usize = 16;

/// The lobby's texts the screens show, from its resource files (`crate::lobby::strings`, the old GUI's ids:
/// `resource.name`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Texts {
    pub friend_labels: friends::Labels,
    pub user_labels: users::Labels,
    /// `LobbyGlobal.Lobby`, `.Game`, `.Lan`, `.DirectConnect`: the mode tabs
    pub lobby: String,
    pub game: String,
    pub lan: String,
    pub direct_connect: String,
    /// `LobbyGlobal.Options`, `.Back`
    pub options: String,
    pub back: String,
    /// `LoginStatusCtrl.Status`
    pub status: String,
    /// `RoomLabelCtrl.LabelDisconnected`, `RoutingLogic.ConnectTitle`, `LobbyContainer.InitComplete`: the
    /// connection's states (signed in shows the user's name)
    pub disconnected: String,
    pub connecting: String,
    pub connected: String,
    /// `LobbyGlobal.Login`, `.UsernamePrompt`, `.Password`
    pub login: String,
    pub username: String,
    pub password: String,
    /// `LoginCtrl.RememberPassword`, `.CreateNewUser`
    pub remember_password: String,
    pub create_new_user: String,
    /// `LoginStatusCtrl.OtherMultiplayer`
    pub other_multiplayer: String,
    /// `InitFailedCtrl.Title`, `.Retry`, `LobbyContainer.DNSLookupFailed`, `.InitFailed`
    pub init_failed_title: String,
    pub init_failed_desc: String,
    pub init_failed_status: String,
    pub retry: String,
    pub ignore_warning: String,
    /// `GettingStartedCtrl.DescText`
    pub getting_started_desc: String,
    /// `MOTDCtrl.Title`, `LobbyGlobal.News`
    pub announcements: String,
    pub news: String,
    /// `CreateAccountCtrl.Title`, `.ReEnterPassword`, `.Email`, `.Birthdate`, `.Month`, `.Day`, `.Year`,
    /// `.Newsletter`, `.Create`
    pub create_title: String,
    pub reenter_password: String,
    pub email: String,
    pub birthdate: String,
    pub birthdate_desc: String,
    pub birth_month: String,
    pub birth_day: String,
    pub birth_year: String,
    pub newsletter: String,
    pub create: String,
    /// `CreateAccountCtrl.UsernameDesc`, `.PasswordDesc`, `.ConfirmPasswordDesc`, `.EmailDesc`: the fields' rules
    pub username_desc: String,
    pub password_desc: String,
    pub confirm_password_desc: String,
    pub email_desc: String,
    /// `TOUDialog.Title`, `.AgreeText`, `.CheckText`, `.Accept`, `.Reject`
    pub tou_title: String,
    pub tou_agree: String,
    pub tou_check: String,
    pub accept: String,
    pub reject: String,
    /// `CreditsDialog.Close`
    pub close: String,
    /// `RootScreen.Logout`
    pub logout: String,
    /// `LobbyOptions.DefaultName`: the name of a user without one
    pub default_name: String,
    /// `RoomDialog.Title`, `MainInternetTab.ChangeRoom`, `LobbyGlobal.CreateRoom`, `CreateRoomDialog.Title`,
    /// `.RoomName`
    pub rooms_title: String,
    pub change_room: String,
    pub join_room: String,
    pub create_room: String,
    pub create_room_title: String,
    pub room_name: String,
    /// `LobbyGlobal.PasswordProtect`
    pub password_protect: String,
    /// `ServerListCtrl.ListSummary` ("Games: <s1> (<s2>)"), `.NoFilter`, `.OpenFilter`
    pub list_summary: String,
    pub server_labels: server_list::Labels,
    pub game_info: info::Labels,
    pub no_filter: String,
    pub open_filter: String,
    /// `ServerListCtrl.IconName`, `.GameName`, `.StartingEpoch`, `.MapType`, `.Players`, `.SkillName`,
    /// `GameBrowserCtrl.StatusTitle`, `ServerListCtrl.Ping`
    pub icon_name: String,
    pub game_name: String,
    pub starting_epoch: String,
    pub map_type: String,
    pub players: String,
    pub skill: String,
    pub status_title: String,
    pub ping: String,
    /// `LobbyGlobal.Novice`, `.Intermediate`, `.Advanced`, `.Expert`: skill levels 1 to 4 (0 is any: no text)
    pub skill_levels: [String; 4],
    /// `CreateGameDialog.Open`, `LobbyGameStatus.GameInProgress`, `.GameFull`
    pub status_open: String,
    pub status_in_progress: String,
    pub status_full: String,
    /// `ServerListCtrl.JoinGame`, `.HostGame`, `LobbyGlobal.Refresh`, `ServerListCtrl.RefreshList`
    pub join_game: String,
    pub host_game: String,
    pub refresh: String,
    pub refresh_list: String,
    /// `UserListTabCtrl.Users`, `.Friends`
    pub users: String,
    pub friends: String,
    /// `UserListCtrl.Whisper`, `.Ignore`, `.Unignore`, `ClientOptionsCtrl.AddToFriends`
    pub whisper: String,
    pub ignore: String,
    pub unignore: String,
    pub add_friend: String,
    /// `ChatCommandLogic.Moderator`: a moderator's mark
    pub moderator: String,
    /// `ChatCommandLogic.Whisper`: the whisper commands ("w, whisper, t, tell")
    pub whisper_commands: String,
    pub reply_commands: String,
    pub clear_commands: String,
    /// `GameStagingCtrl.LobbyChat`, `ChatCtrl.Send`
    pub lobby_chat: String,
    pub send: String,
    /// `ChatCtrl.NormalChat`, `.YouWhisper`, `.SomeoneWhispersToYou`: chat lines (`<l1>` the sender, `<l2>` the
    /// receiver, `<s1>` the text; colour and font marks are dropped)
    pub normal_chat: String,
    pub emote: String,
    pub you_whisper: String,
    pub whispers_to_you: String,
    /// `AdminActionDialog.Mute`: a muted player's mark
    pub mute: String,
    /// `LobbyGlobal.Cancel`
    pub cancel: String,
    /// `RoutingLogic.RequireName`, `LobbyGameStatus.InvalidPassword`, `WONStatus.InvalidUserName`
    pub require_name: String,
    pub invalid_password: String,
    pub invalid_user_name: String,
}

impl Texts {
    /// The texts from a lookup by resource and name (`None`: no such text; it shows its id).
    pub fn read(lookup: impl Fn(&str, &str) -> Option<String>) -> Texts {
        let get = |r: &str, n: &str| lookup(r, n).unwrap_or_else(|| format!("{r}.{n}"));
        Texts {
            friend_labels: friends::Labels::read(get),
            user_labels: users::Labels::read(get),
            lobby: get("LobbyGlobal", "Lobby"),
            game: get("LobbyGlobal", "Game"),
            lan: get("LobbyGlobal", "Lan"),
            direct_connect: get("LobbyGlobal", "DirectConnect"),
            options: get("LobbyGlobal", "Options"),
            back: get("LobbyGlobal", "Back"),
            status: get("LoginStatusCtrl", "Status"),
            disconnected: get("RoomLabelCtrl", "LabelDisconnected"),
            connecting: get("RoutingLogic", "ConnectTitle"),
            connected: get("LobbyContainer", "InitComplete"),
            login: get("LobbyGlobal", "Login"),
            username: get("LobbyGlobal", "UsernamePrompt"),
            password: get("LobbyGlobal", "Password"),
            remember_password: get("LoginCtrl", "RememberPassword"),
            create_new_user: get("LoginCtrl", "CreateNewUser"),
            other_multiplayer: get("LoginStatusCtrl", "OtherMultiplayer"),
            init_failed_title: get("InitFailedCtrl", "Title"),
            init_failed_desc: get("LobbyContainer", "DNSLookupFailed"),
            init_failed_status: get("LobbyContainer", "InitFailed"),
            retry: get("InitFailedCtrl", "Retry"),
            ignore_warning: get("InitFailedCtrl", "Ignore"),
            getting_started_desc: get("GettingStartedCtrl", "DescText"),
            announcements: get("MOTDCtrl", "Title"),
            news: get("LobbyGlobal", "News"),
            create_title: get("CreateAccountCtrl", "Title"),
            reenter_password: get("CreateAccountCtrl", "ReEnterPassword"),
            email: get("CreateAccountCtrl", "Email"),
            birthdate: get("CreateAccountCtrl", "Birthdate"),
            birthdate_desc: get("CreateAccountCtrl", "BirthdateDesc"),
            birth_month: get("CreateAccountCtrl", "Month"),
            birth_day: get("CreateAccountCtrl", "Day"),
            birth_year: get("CreateAccountCtrl", "Year"),
            newsletter: get("CreateAccountCtrl", "Newsletter"),
            create: get("CreateAccountCtrl", "Create"),
            username_desc: get("CreateAccountCtrl", "UsernameDesc"),
            password_desc: get("CreateAccountCtrl", "PasswordDesc"),
            confirm_password_desc: get("CreateAccountCtrl", "ConfirmPasswordDesc"),
            email_desc: get("CreateAccountCtrl", "EmailDesc"),
            tou_title: get("TOUDialog", "Title"),
            tou_agree: get("TOUDialog", "AgreeText"),
            tou_check: get("TOUDialog", "CheckText"),
            accept: get("TOUDialog", "Accept"),
            reject: get("TOUDialog", "Reject"),
            close: get("CreditsDialog", "Close"),
            logout: get("RootScreen", "Logout"),
            default_name: get("LobbyOptions", "DefaultName"),
            rooms_title: get("RoomDialog", "Title"),
            change_room: get("MainInternetTab", "ChangeRoom"),
            join_room: get("RoomCtrl", "JoinRoom"),
            create_room: get("LobbyGlobal", "CreateRoom"),
            create_room_title: get("CreateRoomDialog", "Title"),
            room_name: get("CreateRoomDialog", "RoomName"),
            password_protect: get("LobbyGlobal", "PasswordProtect"),
            server_labels: server_list::Labels::read(get),
            game_info: info::Labels::read(get),
            list_summary: get("ServerListCtrl", "ListSummary"),
            no_filter: get("ServerListCtrl", "NoFilter"),
            open_filter: get("ServerListCtrl", "OpenFilter"),
            icon_name: get("ServerListCtrl", "IconName"),
            game_name: get("ServerListCtrl", "GameName"),
            starting_epoch: get("GameOptionsCtrl", "StartingEpoch"),
            map_type: get("GameOptionsCtrl", "MapType"),
            players: get("ServerListCtrl", "Players"),
            skill: get("ServerListCtrl", "SkillName"),
            status_title: get("GameBrowserCtrl", "StatusTitle"),
            ping: get("ServerListCtrl", "Ping"),
            skill_levels: [
                get("LobbyGlobal", "Novice"),
                get("LobbyGlobal", "Intermediate"),
                get("LobbyGlobal", "Advanced"),
                get("LobbyGlobal", "Expert"),
            ],
            status_open: get("CreateGameDialog", "Open"),
            status_in_progress: get("LobbyGameStatus", "GameInProgress"),
            status_full: get("LobbyGameStatus", "GameFull"),
            join_game: get("ServerListCtrl", "JoinGame"),
            host_game: get("ServerListCtrl", "HostGame"),
            refresh: get("LobbyGlobal", "Refresh"),
            refresh_list: get("ServerListCtrl", "RefreshList"),
            users: get("UserListTabCtrl", "Users"),
            friends: get("UserListTabCtrl", "Friends"),
            whisper: get("UserListCtrl", "Whisper"),
            ignore: get("UserListCtrl", "Ignore"),
            unignore: get("UserListCtrl", "Unignore"),
            add_friend: get("ClientOptionsCtrl", "AddToFriends"),
            moderator: get("ChatCommandLogic", "Moderator"),
            whisper_commands: get("ChatCommandLogic", "Whisper"),
            reply_commands: get("ChatCommandLogic", "Reply"),
            clear_commands: get("ChatCommandLogic", "Clear"),
            lobby_chat: get("GameStagingCtrl", "LobbyChat"),
            send: get("ChatCtrl", "Send"),
            normal_chat: get("ChatCtrl", "NormalChat"),
            emote: get("ChatCtrl", "Emote"),
            you_whisper: get("ChatCtrl", "YouWhisper"),
            whispers_to_you: get("ChatCtrl", "SomeoneWhispersToYou"),
            mute: get("AdminActionDialog", "Mute"),
            cancel: get("LobbyGlobal", "Cancel"),
            require_name: get("RoutingLogic", "RequireName"),
            invalid_password: get("LobbyGameStatus", "InvalidPassword"),
            invalid_user_name: get("WONStatus", "InvalidUserName"),
        }
    }

    /// A mode tab's name.
    pub fn tab(&self, tab: RootTab) -> &str {
        match tab {
            RootTab::Internet => &self.lobby,
            RootTab::Lan => &self.lan,
            RootTab::DirectConnect => &self.direct_connect,
        }
    }

    /// The connection's state (signed in: the user's name, `username`).
    pub fn connection(&self, status: ConnectionStatus, username: &str) -> String {
        match status {
            ConnectionStatus::Disconnected => self.disconnected.clone(),
            ConnectionStatus::Connecting => self.connecting.clone(),
            ConnectionStatus::Connected => self.connected.clone(),
            ConnectionStatus::Authenticated => format!("{} {}", self.username, self.user_name(username)),
        }
    }

    /// `name`, or the name of a user without one.
    pub fn user_name<'a>(&'a self, name: &'a str) -> &'a str {
        if name.is_empty() {
            &self.default_name
        } else {
            name
        }
    }

    /// A game's state.
    pub fn game_status(&self, status: GameStatus) -> &str {
        match status {
            GameStatus::Open => &self.status_open,
            GameStatus::InProgress => &self.status_in_progress,
            GameStatus::Full => &self.status_full,
        }
    }

    /// Skill level from 0 to 4. Level 0 accepts any skill and has no text.
    pub fn skill_level(&self, level: u8) -> &str {
        match level {
            1..=4 => &self.skill_levels[level as usize - 1],
            _ => "",
        }
    }

    /// A chat filter's name (`None`: every line).
    pub fn channel(&self, channel: Option<ChatChannel>) -> &str {
        match channel {
            None => &self.lobby_chat,
            Some(ChatChannel::Room | ChatChannel::Emote) => &self.lobby,
            Some(ChatChannel::Whisper) => &self.whisper,
            Some(ChatChannel::System | ChatChannel::Motd) => &self.status_title,
        }
    }

    /// A form's error.
    pub fn error(&self, error: FormError) -> &str {
        match error {
            FormError::NameRequired => &self.require_name,
            FormError::PasswordRequired => &self.invalid_password,
            FormError::UsernameLength => &self.username_desc,
            FormError::UsernameCharacters => &self.invalid_user_name,
            FormError::PasswordLength => &self.password_desc,
            FormError::PasswordMismatch => &self.confirm_password_desc,
            FormError::Email => &self.email_desc,
            FormError::Birthdate => &self.birthdate_desc,
        }
    }

    /// A chat line: its template filled (`<l1>` the sender, `<l2>` the receiver, `<s1>` the text), the template's
    /// colour, font and link marks dropped.
    pub fn chat_line(&self, entry: &LobbyChatEntry) -> String {
        let template = match (entry.channel, &entry.recipient) {
            (ChatChannel::System | ChatChannel::Motd, _) => return entry.text.clone(),
            (ChatChannel::Whisper, Some(_)) => &self.you_whisper,
            (ChatChannel::Whisper, None) => &self.whispers_to_you,
            (ChatChannel::Room, _) => &self.normal_chat,
            (ChatChannel::Emote, _) => &self.emote,
        };
        fill_marks(template, &entry.sender, entry.recipient.as_deref().unwrap_or(""), &entry.text)
    }
}

/// A lobby chat template filled: `<l1>`/`<l2>` (names), `<s1>` (the text); `<cN>` and `<fN>` (colours, fonts) and
/// the `<<` escape (a literal `<`) handled.
fn fill_marks(template: &str, l1: &str, l2: &str, s1: &str) -> String {
    fill_marks_with_room(template, l1, l2, "", s1)
}

fn fill_marks_with_room(template: &str, l1: &str, l2: &str, l3: &str, s1: &str) -> String {
    crate::lobby::strings::chat_line(template, [l1, l2, l3], [s1, ""])
}

/// Why a form cannot be sent (its text: [`Texts::error`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormError {
    /// a room without a name
    NameRequired,
    /// a password-protected room without a password
    PasswordRequired,
    UsernameLength,
    UsernameCharacters,
    PasswordLength,
    PasswordMismatch,
    Email,
    Birthdate,
}

const ROOM_ROW_KEYS: [&str; MAX_PROBED_ROOMS] = [
    "lobby_room_0",
    "lobby_room_1",
    "lobby_room_2",
    "lobby_room_3",
    "lobby_room_4",
    "lobby_room_5",
    "lobby_room_6",
    "lobby_room_7",
    "lobby_room_8",
    "lobby_room_9",
    "lobby_room_10",
    "lobby_room_11",
];

const GAME_ROW_KEYS: [&str; MAX_PROBED_GAMES] = [
    "lobby_game_0",
    "lobby_game_1",
    "lobby_game_2",
    "lobby_game_3",
    "lobby_game_4",
    "lobby_game_5",
    "lobby_game_6",
    "lobby_game_7",
    "lobby_game_8",
    "lobby_game_9",
    "lobby_game_10",
    "lobby_game_11",
    "lobby_game_12",
    "lobby_game_13",
    "lobby_game_14",
    "lobby_game_15",
];

const PLAYER_ROW_KEYS: [&str; MAX_PROBED_PLAYERS] = [
    "lobby_player_0",
    "lobby_player_1",
    "lobby_player_2",
    "lobby_player_3",
    "lobby_player_4",
    "lobby_player_5",
    "lobby_player_6",
    "lobby_player_7",
    "lobby_player_8",
    "lobby_player_9",
    "lobby_player_10",
    "lobby_player_11",
    "lobby_player_12",
    "lobby_player_13",
    "lobby_player_14",
    "lobby_player_15",
];

/// Palette constants matching Empire Earth's lobby visual language.
const TITLE_GOLD: Color = Color::from_rgb8(236, 201, 8);
const SUBHEADER_COLOR: Color = Color::from_rgb8(218, 202, 160);
const MUTED_TEXT: Color = Color::from_rgb8(170, 175, 182);
const ERROR_RED: Color = Color::from_rgb8(240, 100, 100);
const SYSTEM_CHAT_COLOR: Color = Color::from_rgb8(240, 205, 90);
const WHISPER_COLOR: Color = Color::from_rgb8(175, 130, 245);
const MOTD_COLOR: Color = Color::from_rgb8(110, 215, 240);
const TIMESTAMP_COLOR: Color = Color::from_rgb8(135, 145, 158);
const STATUS_OPEN_COLOR: Color = Color::from_rgb8(110, 225, 130);
const STATUS_PROGRESS_COLOR: Color = Color::from_rgb8(235, 175, 70);
const STATUS_FULL_COLOR: Color = Color::from_rgb8(220, 95, 95);
const BADGE_MOD_COLOR: Color = Color::from_rgb8(245, 195, 65);
const BADGE_FRIEND_COLOR: Color = Color::from_rgb8(110, 225, 130);
const ROW_SELECTED_BG: Color = skin::HILIGHT_BG;
const ROW_HOVER_BG: Color = Color::from_rgba(0.19, 0.42, 0.77, 0.45);
const ROW_ALT_BG: Color = Color::from_rgba(0.05, 0.07, 0.10, 0.45);
const INPUT_BG: Color = Color::BLACK;
const MODAL_BACKDROP: Color = Color::from_rgba(0.0, 0.0, 0.0, 0.65);
const LOGIN_PANEL_BG: Color = Color::from_rgba(13.0 / 255.0, 13.0 / 255.0, 13.0 / 255.0, 0.5);
const LOGIN_TITLE_COLOR: Color = Color::from_rgb8(0xFF, 0xFF, 0x55);
const MOTD_LINE_COLOR: Color = Color::from_rgb8(0xB0, 0xB0, 0xB0);

/// Top-level multiplayer mode tabs in [`LobbyRootScreen`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RootTab {
    #[default]
    Internet,
    Lan,
    DirectConnect,
}

/// Connection status indicator shown in the header.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ConnectionStatus {
    #[default]
    Disconnected,
    Connecting,
    Connected,
    Authenticated,
}

impl ConnectionStatus {
    pub const fn color(self) -> Color {
        match self {
            ConnectionStatus::Disconnected => STATUS_FULL_COLOR,
            ConnectionStatus::Connecting => STATUS_PROGRESS_COLOR,
            ConnectionStatus::Connected | ConnectionStatus::Authenticated => STATUS_OPEN_COLOR,
        }
    }
}

/// Active sub-view within the Internet shell.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LobbySubView {
    Root,
    #[default]
    Login,
    CreateAccount,
    TermsOfUse,
    InternetLobby,
}

/// Active modal over [`LobbySubView::InternetLobby`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum LobbyModal {
    #[default]
    None,
    ChooseRoom,
    CreateRoom,
}

/// Filter applied to the Internet Lobby game list.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GameFilter {
    #[default]
    All,
    OpenOnly,
}

/// Joinability status of a game in the Internet Lobby.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GameStatus {
    #[default]
    Open,
    InProgress,
    Full,
}

impl GameStatus {
    pub const fn color(self) -> Color {
        match self {
            GameStatus::Open => STATUS_OPEN_COLOR,
            GameStatus::InProgress => STATUS_PROGRESS_COLOR,
            GameStatus::Full => STATUS_FULL_COLOR,
        }
    }
}

/// Channel tag for multi-channel lobby chat.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ChatChannel {
    #[default]
    Room,
    Emote,
    Whisper,
    System,
    Motd,
}

impl ChatChannel {
    pub const fn color(self) -> Color {
        match self {
            ChatChannel::Room | ChatChannel::Emote => Color::WHITE,
            ChatChannel::Whisper => WHISPER_COLOR,
            ChatChannel::System => SYSTEM_CHAT_COLOR,
            ChatChannel::Motd => MOTD_COLOR,
        }
    }
}

/// One chat room in the Room List sidebar.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LobbyRoomRow {
    pub id: crate::lobby::types::RoomId,
    pub name: String,
    pub user_count: u16,
    pub max_users: u16,
    pub has_password: bool,
}

/// One hosted game in the Internet Lobby game list table.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LobbyGameRow {
    pub details: info::Details,
    pub starting_epoch: String,
    pub map_type: String,
    pub id: u32,
    pub name: String,
    pub host: String,
    pub players: u8,
    pub max_players: u8,
    pub skill_level: u8,
    pub status: GameStatus,
    pub ping_ms: Option<u16>,
    pub join_allowed: bool,
    pub has_password: bool,
}

impl LobbyGameRow {
    fn ping_label(&self, labels: &info::Labels) -> String {
        if self.details.pinging {
            return labels.pinging.clone();
        }
        self.ping_ms.map(|ms| ms.to_string()).unwrap_or_default()
    }

    fn players_label(&self) -> String {
        if self.max_players == 0 {
            self.players.to_string()
        } else {
            format!("{}/{}", self.players, self.max_players)
        }
    }

    pub fn is_joinable(&self) -> bool {
        self.join_allowed
            && self.status == GameStatus::Open
            && (self.max_players == 0 || self.players < self.max_players)
    }
}

/// One player in the Internet Lobby Player List sidebar.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LobbyPlayerRow {
    pub options: crate::lobby::types::PlayerOptions,
    pub id: u16,
    pub name: String,
    pub is_friend: bool,
    pub is_muted: bool,
    pub is_ignored: bool,
    pub is_moderator: bool,
    pub is_local: bool,
}

impl LobbyPlayerRow {
    fn whisper_target(&self) -> WhisperTarget {
        WhisperTarget {
            id: crate::lobby::types::ClientId(self.id),
            user_id: self.options.user_id,
            name: self.name.clone(),
        }
    }

    /// The player's marks in `texts`' words (moderator, friend, muted, ignored), each in brackets.
    pub fn badges(&self, texts: &Texts) -> String {
        [
            (self.is_moderator, &texts.moderator),
            (self.is_friend, &texts.friends),
            (self.is_muted, &texts.mute),
            (self.is_ignored, &texts.ignore),
        ]
        .into_iter()
        .filter(|(on, _)| *on)
        .map(|(_, mark)| format!("[{mark}]"))
        .collect::<Vec<_>>()
        .join(" ")
    }
}

/// One line in the multi-channel lobby chat log.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LobbyChatEntry {
    pub timestamp: String,
    pub sender: String,
    pub recipient: Option<String>,
    pub text: String,
    pub channel: ChatChannel,
}

/// Form state for Account Login.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LoginForm {
    pub username: String,
    pub password: String,
    pub remember_password: bool,
    pub error: Option<FormError>,
}

impl LoginForm {
    /// The form for a session: the remembered user's name.
    fn for_session(snapshot: &LobbyInternetSnapshot) -> Self {
        Self { username: snapshot.username.clone(), ..Default::default() }
    }
}

/// Form state for Account Creation (`CreateAccountCtrl.cfg`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CreateAccountForm {
    pub username: String,
    pub password: String,
    pub confirm_password: String,
    pub email: String,
    pub birth_month: String,
    pub birth_day: String,
    pub birth_year: String,
    pub newsletter: bool,
    pub tou_accepted: bool,
    pub error: Option<FormError>,
    /// the rules the form is checked by (the snapshot's)
    pub rules: AccountRules,
}

/// Which service's account rules the create account form checks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AccountRules {
    /// WON's: 2 to 24 of `A-Z a-z 0-9 _ -`, a password of 4 to 32, a birth date and the newsletter.
    #[default]
    Won,
    /// The lobby service's (`ee_lobby_api::validate`): 3 to 16 of `A-Z a-z 0-9 _ . - space`, a password of 8 to
    /// 128, an email (required); no birth date, no newsletter.
    Lobby,
}

/// Form state for Create Room modal.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CreateRoomForm {
    pub name: String,
    pub password_protected: bool,
    pub password: String,
    pub error: Option<FormError>,
}

/// Creating a room requires a non-empty room name, and a non-empty password when password protection is enabled.
pub fn check_name_and_password(name: &str, password_required: bool, password: &str) -> Result<(), FormError> {
    if name.trim().is_empty() {
        return Err(FormError::NameRequired);
    }
    if password_required && password.trim().is_empty() {
        return Err(FormError::PasswordRequired);
    }
    Ok(())
}

/// The shortest user name and password (`CreateAccountCtrl.UsernameDesc`, `.PasswordDesc`).
const MIN_USERNAME: usize = 2;
const MIN_PASSWORD: usize = 4;

/// Validates Login credentials.
pub fn validate_login(username: &str, password: &str) -> Result<(), FormError> {
    let user = username.trim();
    if user.chars().count() < MIN_USERNAME {
        return Err(FormError::UsernameLength);
    }
    if user.chars().any(char::is_whitespace) {
        return Err(FormError::UsernameCharacters);
    }
    if password.chars().count() < MIN_PASSWORD {
        return Err(FormError::PasswordLength);
    }
    Ok(())
}

impl CreateAccountForm {
    fn username_error(&self) -> Option<FormError> {
        let user = self.username.trim();
        if self.rules == AccountRules::Lobby {
            use ee_lobby_api::validate::{check_account_name, Violation};
            return match check_account_name("name", user) {
                Ok(()) => None,
                Err(e) if matches!(e.violation, Violation::Pattern(_)) => Some(FormError::UsernameCharacters),
                Err(_) => Some(FormError::UsernameLength),
            };
        }
        if user.chars().count() < MIN_USERNAME || user.len() > 24 {
            Some(FormError::UsernameLength)
        } else if !user.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
            Some(FormError::UsernameCharacters)
        } else {
            None
        }
    }

    fn valid_password_length(&self) -> bool {
        if self.rules == AccountRules::Lobby {
            return ee_lobby_api::validate::check_password("password", &self.password).is_ok();
        }
        self.password.chars().count() >= MIN_PASSWORD && self.password.len() <= 32
    }

    fn valid_email(&self) -> bool {
        if self.rules == AccountRules::Lobby {
            return ee_lobby_api::validate::check_email("email", self.email.trim()).is_ok();
        }
        self.email.trim().split_once('@').is_some_and(|(local, domain)| {
            !local.is_empty() && domain.contains('.') && !domain.starts_with('.') && !domain.ends_with('.')
        })
    }

    fn valid_birth_date(&self) -> bool {
        if self.rules == AccountRules::Lobby {
            return true;
        }
        crate::lobby::types::is_valid_birth_date(
            self.birth_month.parse().unwrap_or_default(),
            self.birth_day.parse().unwrap_or_default(),
            self.birth_year.parse().unwrap_or_default(),
        )
    }

    fn displayed_error(&self) -> Option<FormError> {
        // An incomplete date has MM/DD/YYYY prompts. Once all three parts have
        // been entered, explain a disabled Create button without requiring a submit.
        let date_entered = !self.birth_month.is_empty() && !self.birth_day.is_empty() && self.birth_year.len() == 4;
        self.error.or_else(|| (date_entered && !self.valid_birth_date()).then_some(FormError::Birthdate))
    }
}

/// Validate the editable fields. AccountLogic asks for terms after submission and resumes on acceptance.
pub fn validate_create_account(form: &CreateAccountForm) -> Result<(), FormError> {
    if let Some(err) = form.username_error() {
        return Err(err);
    }
    if !form.valid_password_length() {
        return Err(FormError::PasswordLength);
    }
    if form.password != form.confirm_password {
        return Err(FormError::PasswordMismatch);
    }
    if !form.valid_email() {
        return Err(FormError::Email);
    }
    if !form.valid_birth_date() {
        return Err(FormError::Birthdate);
    }
    Ok(())
}

/// Host abstraction for reading Internet state without live sockets or `unsafe`.
pub trait LobbyInternetHost {
    fn staging_tab(&mut self) -> Option<InternetTab> {
        None
    }
    /// The lobby's texts (UI thread).
    fn texts(&mut self) -> Texts;
    fn connection_status(&mut self) -> ConnectionStatus;
    fn init_warning(&mut self) -> Option<crate::lobby::types::InitWarning> {
        None
    }
    fn motd(&mut self) -> String;
    fn server_news(&mut self) -> String;
    fn username(&mut self) -> String;
    fn is_logged_in(&mut self) -> bool;
    fn tou_text(&mut self) -> String;
    fn rooms(&mut self) -> Vec<LobbyRoomRow>;
    fn current_room(&mut self) -> Option<crate::lobby::types::RoomId> {
        None
    }
    fn pending_pings(&mut self) -> usize {
        0
    }
    fn games(&mut self) -> Vec<LobbyGameRow>;
    fn players(&mut self) -> Vec<LobbyPlayerRow>;
    fn friends(&mut self) -> Vec<InternetFriend> {
        Vec::new()
    }
    fn chat_log(&mut self) -> Vec<LobbyChatEntry>;
    fn reply_target(&mut self) -> Option<WhisperTarget> {
        None
    }
    /// Optional authoritative sub-view from the live lobby (None in standalone tests).
    fn routing_prompt(&mut self) -> Option<(u64, crate::lobby::types::InternetPrompt)> {
        None
    }

    fn active_sub_view(&mut self) -> Option<LobbySubView> {
        None
    }
}

/// Immutable snapshot of Internet lobby & account state read on the UI thread.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LobbyInternetSnapshot {
    pub texts: Texts,
    pub active_tab: RootTab,
    pub staging_tab: Option<InternetTab>,
    pub sub_view: LobbySubView,
    pub host_sub_view: Option<LobbySubView>,
    pub routing_prompt: Option<(u64, crate::lobby::types::InternetPrompt)>,
    pub connection_status: ConnectionStatus,
    pub init_warning: Option<crate::lobby::types::InitWarning>,
    pub motd: String,
    pub server_news: String,
    pub username: String,
    pub is_logged_in: bool,
    pub tou_text: String,
    /// the create account form's rules
    pub account_rules: AccountRules,
    pub rooms: Vec<LobbyRoomRow>,
    pub current_room: Option<crate::lobby::types::RoomId>,
    pub selected_room: Option<usize>,
    pub pending_pings: usize,
    pub games: Vec<LobbyGameRow>,
    pub selected_game: Option<usize>,
    pub game_filter: GameFilter,
    pub server_list: server_list::Filters,
    pub players: Vec<LobbyPlayerRow>,
    pub friends: Vec<InternetFriend>,
    pub selected_player: Option<usize>,
    pub chat: Vec<LobbyChatEntry>,
    pub reply_target: Option<WhisperTarget>,
    pub chat_filter: Option<ChatChannel>,
}

/// Alias matching the sibling `iced_ui` module convention.
pub type Snapshot = LobbyInternetSnapshot;

impl Default for LobbyInternetSnapshot {
    fn default() -> Self {
        LobbyInternetSnapshot {
            texts: Texts::default(),
            staging_tab: None,
            active_tab: RootTab::Internet,
            sub_view: LobbySubView::Login,
            host_sub_view: None,
            routing_prompt: None,
            connection_status: ConnectionStatus::Disconnected,
            init_warning: None,
            motd: String::new(),
            server_news: String::new(),
            username: String::new(),
            is_logged_in: false,
            tou_text: String::new(),
            account_rules: AccountRules::Won,
            rooms: Vec::new(),
            current_room: None,
            selected_room: None,
            games: Vec::new(),
            pending_pings: 0,
            selected_game: None,
            game_filter: GameFilter::All,
            server_list: Default::default(),
            players: Vec::new(),
            friends: Vec::new(),
            selected_player: None,
            chat: Vec::new(),
            reply_target: None,
            chat_filter: None,
        }
    }
}

impl LobbyInternetSnapshot {
    fn named_peer(&self, name: &str) -> Option<WhisperTarget> {
        let mut peers = self.players.iter().filter(|p| p.name.eq_ignore_ascii_case(name));
        let peer = peers.next()?;
        (!peer.is_local && peers.next().is_none()).then(|| peer.whisper_target())
    }

    /// Builds a [`LobbyInternetSnapshot`] by querying `host`.
    pub fn read(host: &mut impl LobbyInternetHost) -> Self {
        let is_logged_in = host.is_logged_in();
        let rooms = host.rooms();
        let games = host.games();
        let players = host.players();
        let current_room = if is_logged_in { host.current_room() } else { None };
        let selected_room = current_room.and_then(|id| rooms.iter().position(|r| r.id == id));
        let selected_game = (!games.is_empty()).then_some(0);
        let selected_player = (!players.is_empty()).then_some(0);
        let host_sub_view = host.active_sub_view();
        LobbyInternetSnapshot {
            texts: host.texts(),
            staging_tab: host.staging_tab(),
            active_tab: RootTab::Internet,
            sub_view: host_sub_view.unwrap_or(if is_logged_in {
                LobbySubView::InternetLobby
            } else {
                LobbySubView::Login
            }),
            host_sub_view,
            routing_prompt: host.routing_prompt(),
            connection_status: host.connection_status(),
            init_warning: host.init_warning(),
            motd: host.motd(),
            server_news: host.server_news(),
            username: host.username(),
            is_logged_in,
            tou_text: host.tou_text(),
            account_rules: AccountRules::Won,
            rooms,
            current_room,
            selected_room,
            games,
            pending_pings: host.pending_pings(),
            selected_game,
            game_filter: GameFilter::All,
            server_list: Default::default(),
            players,
            friends: if is_logged_in { host.friends() } else { Vec::new() },
            selected_player,
            chat: host.chat_log(),
            reply_target: host.reply_target(),
            chat_filter: None,
        }
    }

    /// Returns `(original_index, &LobbyGameRow)` matching the active [`GameFilter`].
    pub fn filtered_games(&self) -> Vec<(usize, &LobbyGameRow)> {
        self.server_list
            .visible(&self.games, &self.texts.server_labels)
            .into_iter()
            .filter(|(_, g)| self.game_allowed(g))
            .collect()
    }

    fn game_visible(&self, g: &LobbyGameRow) -> bool {
        self.game_allowed(g) && self.server_list.matches(g, &self.texts.server_labels)
    }

    fn game_allowed(&self, g: &LobbyGameRow) -> bool {
        self.game_filter == GameFilter::All || g.is_joinable()
    }

    /// Returns chat lines matching the active channel filter (`None` = all channels).
    pub fn filtered_chat(&self) -> Vec<&LobbyChatEntry> {
        self.chat
            .iter()
            .filter(|c| match self.chat_filter {
                None => true,
                Some(ChatChannel::Room) => matches!(c.channel, ChatChannel::Room | ChatChannel::Emote),
                Some(ch) => c.channel == ch,
            })
            .collect()
    }
}

/// MaxSplitterButton targets in MainInternetTab.cfg.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LobbyPane {
    Games,
    Chat,
}

/// Messages produced by Internet widgets.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Message {
    // Root navigation shell
    SelectRootTab(RootTab),
    OpenRootOverview,
    OpenOptions,
    BackToMainMenu,
    EnterInternetMode,
    // Login view
    LoginUsernameChanged(String),
    LoginPasswordChanged(String),
    ToggleRememberPassword,
    SubmitLogin,
    OpenCreateAccount,
    RetryInit,
    IgnoreInit(crate::lobby::types::InitWarning),
    // Create Account & TOU
    CreateUsernameChanged(String),
    CreatePasswordChanged(String),
    CreateConfirmPasswordChanged(String),
    CreateEmailChanged(String),
    CreateBirthMonthChanged(String),
    CreateBirthDayChanged(String),
    CreateBirthYearChanged(String),
    ToggleNewsletter,
    ToggleTouAgreeCheck,
    AcceptTou,
    DeclineTou,
    SubmitCreateAccount,
    CancelCreateAccount,
    // Internet Lobby: rooms
    TogglePane(LobbyPane),
    ResizePanes(Split),
    ChangeRoom,
    RefreshRooms,
    PickRoom(crate::lobby::types::RoomId, String),
    JoinPickedRoom,
    SelectRoom(crate::lobby::types::RoomId, String),
    OpenCreateRoomModal,
    CreateRoomNameChanged(String),
    ToggleCreateRoomPassword,
    CreateRoomPasswordChanged(String),
    ConfirmCreateRoom,
    CancelLobbyModal,
    // Internet Lobby: games
    SetGameFilter(GameFilter),
    SelectGame(usize),
    ServerList(server_list::Edit),
    GameInfo(info::Event),
    JoinSelectedGame,
    HostGame,
    ReturnToGame,
    RefreshGames,
    StopRefresh,
    // Internet Lobby: players & moderation
    Friends(friends::Edit),
    Users(users::Edit),
    SelectPlayer(users::Target),
    PrepareWhisperSelected,
    AddSelectedFriend,
    ToggleIgnoreSelected,
    // Internet Lobby: chat
    SetChatFilter(Option<ChatChannel>),
    ChatInputChanged(String),
    RecallChat(Recall),
    SendChat,
    Logout,
}

/// Actions dispatched from the graphics thread back to the UI thread.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LobbyInternetAction {
    Inspect(info::Target, info::Request),
    Preset(server_list::PresetChange),
    SelectRootTab(RootTab),
    OpenOptions,
    OpenCreateAccount,
    BackToMainMenu,
    RetryInit,
    IgnoreInit(crate::lobby::types::InitWarning),
    Login { username: String, password: String, remember_password: bool },
    CreateAccount { username: String, password: String, email: String, month: u8, day: u8, year: u16, newsletter: bool },
    AcceptTou,
    DeclineTou,
    RefreshRooms,
    PreviewServer { id: crate::lobby::types::RoomId, name: String },
    JoinRoom { room_id: crate::lobby::types::RoomId, room_name: String },
    CreateRoom { name: String, password: Option<String> },
    JoinGame { game_id: u32, game_name: String },
    HostGame,
    ReturnToGame,
    RefreshGames,
    StopRefresh,
    SendRoomChat(String),
    ClearChat,
    ChatCommand(String),
    SendWhisper { target: WhisperTarget, text: String },
    Reply { target: WhisperTarget, text: String },
    Friend(InternetFriendAction),
    PlayerMenu { target: users::Target, command: crate::lobby::types::PlayerCommand },
    AddFriend(users::Target),
    ToggleIgnore { target: users::Target, ignored: bool },
    Logout,
}

/// Alias matching the sibling `iced_ui` module convention.
pub type Action = LobbyInternetAction;

/// Graphics assets for the Internet screens.
#[derive(Clone)]
pub struct Assets {
    pub(super) skin: LobbySkinAssets,
    /// The lobby's fonts (the installed translation's `_LobbyResource.cfg` fonts, `lobby_screens::fonts`).
    fonts: LobbyFonts,
}

impl Assets {
    #[cfg(test)]
    pub(crate) fn synthetic() -> Assets {
        Assets { skin: LobbySkinAssets::synthetic(), fonts: LobbyFonts::for_language("en") }
    }

    pub fn load() -> Result<Assets, String> {
        Ok(Assets { skin: LobbySkinAssets::load()?, fonts: LobbyFonts::installed() })
    }
}

/// Interactive state of the Internet Root, Login, and Lobby screens on the graphics thread.
pub struct LobbyRootScreen {
    game_menu: info::Menu,
    assets: Assets,
    snapshot: LobbyInternetSnapshot,
    login_form: LoginForm,
    create_account_form: CreateAccountForm,
    create_room_form: CreateRoomForm,
    friends: friends::Panel,
    split: Split,
    user_menu: Option<users::Target>,
    lobby_modal: LobbyModal,
    chat_input: ChatInput,
    tou_return_view: LobbySubView,
    /// the toolkit fonts the lobby's texts are laid out and drawn with (`lobby_screens::fonts::lobby_text`)
    fonts: FontCache,
}

/// View helper for rendering the Account / Login & Create Account screens.
pub struct LobbyLoginView<'a> {
    screen: &'a LobbyRootScreen,
}

/// View helper for rendering the Internet Lobby Browser & Chat Rooms screen.
pub struct InternetLobbyView<'a> {
    screen: &'a LobbyRootScreen,
}

impl LobbyRootScreen {
    /// The scale the frame is drawn at (the mono text is drawn where it is 1, see `lobby_screens::fonts::lobby_text`).
    pub fn set_render_scale(&mut self, scale: f32) {
        self.fonts.set_render_scale(scale);
    }

    /// A lobby text in `font` (its glyphs placed from the element's top-left, `lobby_screens::fonts::lobby_text`), or iced's
    /// text without the faces.
    fn lobby_text<'a, R: UiRenderer + 'static>(
        &self,
        content: &str,
        font: LobbyFontId,
        sy: f32,
        color: Color,
    ) -> Element<'a, Message, R> {
        let lobby = self.assets.fonts.get(font);
        match super::lobby_screens::fonts::lobby_text(&self.fonts, lobby, sy, content, color) {
            Some(t) => t.into(),
            None => self.iced_text(content, lobby, sy, color),
        }
    }

    /// A lobby label in `font`, the element its text's size (`lobby_screens::fonts::lobby_sized_label`: a container places it
    /// as the lobby's `Label` places its text), or iced's text without the faces.
    fn label<'a, R: UiRenderer + 'static>(
        &self,
        content: &str,
        font: LobbyFontId,
        sy: f32,
        color: Color,
    ) -> Element<'a, Message, R> {
        let lobby = self.assets.fonts.get(font);
        match super::lobby_screens::fonts::lobby_sized_label(&self.fonts, lobby, sy, content, color) {
            Some(t) => t.into(),
            None => self.iced_text(content, lobby, sy, color),
        }
    }

    /// A wrapping lobby label (`Label` with `Wrap: true`) `width` pixels wide in `font`
    /// (`lobby_screens::fonts::lobby_paragraph`), each line centred when `centred`; or iced's text without the faces.
    #[allow(clippy::too_many_arguments)]
    fn paragraph<'a, R: UiRenderer + 'static>(
        &self,
        content: &str,
        font: LobbyFontId,
        sy: f32,
        color: Color,
        width: f32,
        centred: bool,
    ) -> Element<'a, Message, R> {
        let lobby = self.assets.fonts.get(font);
        match super::lobby_screens::fonts::lobby_paragraph(&self.fonts, lobby, sy, content, color, width, centred) {
            Some(t) => t.into(),
            None => {
                let align = if centred { alignment::Horizontal::Center } else { alignment::Horizontal::Left };
                text(content.to_owned())
                    .size(lobby.px(sy) as f32)
                    .font(Self::iced_font(lobby))
                    .color(color)
                    .width(width)
                    .align_x(align)
                    .into()
            }
        }
    }

    /// iced's font for a lobby font (no built-in faces: the tests' fallback).
    fn iced_font(lobby: super::lobby_screens::fonts::LobbyFont) -> iced_core::Font {
        theme::sans(if lobby.bold { iced_core::font::Weight::Bold } else { iced_core::font::Weight::Normal })
    }

    fn iced_text<'a, R: UiRenderer + 'static>(
        &self,
        content: &str,
        lobby: super::lobby_screens::fonts::LobbyFont,
        sy: f32,
        color: Color,
    ) -> Element<'a, Message, R> {
        text(content.to_owned()).size(lobby.px(sy) as f32).font(Self::iced_font(lobby)).color(color).into()
    }

    /// The lobby's option button (`OptionButton`) labelled `label` in its MediumFont (`lobby_screens::fonts::lobby_label`).
    fn option_button(&self, label: impl Into<String>, sx: f32, sy: f32) -> LobbyButton<Message> {
        let medium = self.assets.fonts.get(LobbyFontId::Medium);
        LobbyButton::new(self.assets.skin.option_button.clone(), label, medium.px(sy) as f32, sx, sy).lobby_font(
            &self.fonts,
            medium,
            sy,
            f32::INFINITY,
        )
    }

    /// The lobby's pictures to upload before the first frame ([`LobbySkinAssets::preload_images`]).
    pub fn preload_images(&self) -> Vec<iced_core::image::Handle> {
        self.assets.skin.preload_images()
    }

    pub fn new(assets: Assets, snapshot: LobbyInternetSnapshot) -> Self {
        let rules = snapshot.account_rules;
        let login_form = LoginForm::for_session(&snapshot);
        let mut screen = LobbyRootScreen {
            game_menu: Default::default(),
            fonts: FontCache::default(),
            assets,
            snapshot,
            login_form,
            create_account_form: CreateAccountForm { rules, ..Default::default() },
            create_room_form: CreateRoomForm::default(),
            friends: friends::Panel::default(),
            split: Split::default(),
            user_menu: None,
            lobby_modal: LobbyModal::None,
            chat_input: ChatInput::default(),
            tou_return_view: LobbySubView::Login,
        };
        screen.open_staging_tab();
        screen.apply_routing_prompt();
        screen
    }

    /// Replaces the snapshot on (re)open.
    pub fn set_snapshot(&mut self, snapshot: LobbyInternetSnapshot) {
        self.split = Split::default();
        self.create_room_form = CreateRoomForm::default();
        self.friends = friends::Panel::default();
        self.user_menu = None;
        self.login_form = LoginForm::for_session(&snapshot);
        self.game_menu.close();
        self.snapshot = snapshot;
        self.lobby_modal = LobbyModal::None;
        self.open_staging_tab();
        self.apply_routing_prompt();
        self.chat_input = ChatInput::default();
    }

    /// Live refresh from the UI thread: preserves open modals, chat draft, and local selections where still valid.
    pub fn refresh_snapshot(&mut self, mut snapshot: LobbyInternetSnapshot) {
        self.create_account_form.rules = snapshot.account_rules;
        if let Some(sv) = snapshot.host_sub_view {
            snapshot.sub_view = sv;
        } else {
            snapshot.sub_view = self.snapshot.sub_view;
        }
        if snapshot.sub_view != self.snapshot.sub_view && snapshot.sub_view == LobbySubView::TermsOfUse {
            self.tou_return_view = self.snapshot.sub_view;
            self.create_account_form.tou_accepted = false;
        }
        let same_session =
            snapshot.is_logged_in && self.snapshot.is_logged_in && self.snapshot.username == snapshot.username;
        if !same_session || self.snapshot.current_room != snapshot.current_room {
            self.chat_input = ChatInput::default();
        }
        if !same_session {
            self.split = Split::default();
            self.lobby_modal = LobbyModal::None;
            self.create_room_form = CreateRoomForm::default();
            self.friends = friends::Panel::default();
            self.user_menu = None;
        }
        if same_session {
            snapshot.server_list = std::mem::take(&mut self.snapshot.server_list);
        }
        self.game_menu.retain(|target| {
            same_session
                && snapshot.games.iter().any(|g| {
                    Server::Internet(g.id) == target.server && g.name == target.name && snapshot.game_visible(g)
                })
        });
        snapshot.active_tab = self.snapshot.active_tab;
        snapshot.game_filter = self.snapshot.game_filter;
        snapshot.chat_filter = self.snapshot.chat_filter;
        if !same_session || self.snapshot.current_room != snapshot.current_room {
            snapshot.selected_room = snapshot.current_room_index();
        } else if !self.snapshot.rooms.is_empty() {
            snapshot.selected_room = self
                .snapshot
                .selected_room
                .and_then(|i| self.snapshot.rooms.get(i))
                .and_then(|old| snapshot.rooms.iter().position(|row| row.id == old.id && row.name == old.name));
        }
        if same_session && !self.snapshot.games.is_empty() {
            snapshot.selected_game =
                self.snapshot.selected_game.and_then(|i| self.snapshot.games.get(i)).and_then(|old| {
                    snapshot
                        .games
                        .iter()
                        .position(|row| row.id == old.id && row.name == old.name && snapshot.game_visible(row))
                });
        }
        if same_session && !self.snapshot.players.is_empty() {
            snapshot.selected_player =
                self.snapshot.selected_player.and_then(|i| self.snapshot.players.get(i)).and_then(|old| {
                    snapshot.players.iter().position(|row| {
                        row.id == old.id
                            && row.name == old.name
                            && row.options.user_id == old.options.user_id
                            && row.is_local == old.is_local
                    })
                });
        }
        let changed = self.snapshot.routing_prompt != snapshot.routing_prompt;
        self.friends.refresh(&snapshot.friends);
        if self.user_menu.as_ref().is_some_and(|target| {
            snapshot.sub_view != LobbySubView::InternetLobby || !snapshot.players.iter().any(|p| target.matches(p))
        }) {
            self.user_menu = None;
        }
        self.snapshot = snapshot;
        if changed {
            self.apply_routing_prompt();
        }
    }

    /// Only the initial page is selected by staging. Refreshes preserve subsequent clicks. The lobby is the one
    /// Internet tab left.
    fn open_staging_tab(&mut self) {
        if self.snapshot.staging_tab == Some(InternetTab::Lobby) {
            self.update(Message::SelectRootTab(RootTab::Internet));
        }
    }

    fn can_select_tab(&self) -> bool {
        self.snapshot.is_logged_in
            && self.snapshot.sub_view == LobbySubView::InternetLobby
            && self.lobby_modal == LobbyModal::None
    }

    fn apply_routing_prompt(&mut self) {
        use crate::lobby::types::InternetPrompt;
        let Some((_, prompt)) = &self.snapshot.routing_prompt else {
            return;
        };
        match prompt {
            InternetPrompt::ChooseRoom => self.open_room_picker(),
            InternetPrompt::CreateRoom => {
                self.create_room_form = CreateRoomForm::default();
                self.lobby_modal = LobbyModal::CreateRoom;
            }
        }
    }

    pub fn sub_view(&self) -> LobbySubView {
        self.snapshot.sub_view
    }

    pub fn active_tab(&self) -> RootTab {
        self.snapshot.active_tab
    }

    pub fn snapshot(&self) -> &LobbyInternetSnapshot {
        &self.snapshot
    }

    pub fn login_form(&self) -> &LoginForm {
        &self.login_form
    }

    pub fn create_account_form(&self) -> &CreateAccountForm {
        &self.create_account_form
    }

    pub fn create_room_form(&self) -> &CreateRoomForm {
        &self.create_room_form
    }

    pub fn lobby_modal(&self) -> &LobbyModal {
        &self.lobby_modal
    }

    pub fn chat_input(&self) -> &str {
        &self.chat_input.value
    }

    pub fn login_view(&self) -> LobbyLoginView<'_> {
        LobbyLoginView { screen: self }
    }

    pub fn lobby_view(&self) -> InternetLobbyView<'_> {
        InternetLobbyView { screen: self }
    }

    /// Processes a widget [`Message`], mutating local UI state and returning any [`LobbyInternetAction`]s.
    pub fn update(&mut self, msg: Message) -> Vec<LobbyInternetAction> {
        if !matches!(msg, Message::GameInfo(_)) {
            self.game_menu.close();
        }
        match msg {
            Message::ReturnToGame => (self.snapshot.staging_tab.is_some() && self.can_select_tab())
                .then_some(LobbyInternetAction::ReturnToGame)
                .into_iter()
                .collect(),
            Message::JoinSelectedGame | Message::HostGame if self.snapshot.staging_tab.is_some() => Vec::new(),
            Message::SelectRootTab(tab) => {
                self.snapshot.active_tab = tab;
                if tab == RootTab::Internet {
                    self.snapshot.sub_view =
                        if self.snapshot.is_logged_in { LobbySubView::InternetLobby } else { LobbySubView::Login };
                } else {
                    self.snapshot.sub_view = LobbySubView::Root;
                }
                vec![LobbyInternetAction::SelectRootTab(tab)]
            }
            Message::OpenRootOverview => {
                self.snapshot.sub_view = LobbySubView::Login;
                vec![LobbyInternetAction::SelectRootTab(RootTab::Internet)]
            }
            Message::OpenOptions => vec![LobbyInternetAction::OpenOptions],
            Message::BackToMainMenu => vec![LobbyInternetAction::BackToMainMenu],
            Message::EnterInternetMode => {
                self.snapshot.active_tab = RootTab::Internet;
                self.snapshot.sub_view =
                    if self.snapshot.is_logged_in { LobbySubView::InternetLobby } else { LobbySubView::Login };
                Vec::new()
            }
            Message::LoginUsernameChanged(v) => {
                self.login_form.username = v.chars().take(24).collect();
                self.login_form.error = None;
                Vec::new()
            }
            Message::LoginPasswordChanged(v) => {
                self.login_form.password = v.chars().take(32).collect();
                self.login_form.error = None;
                Vec::new()
            }
            Message::ToggleRememberPassword => {
                self.login_form.remember_password = !self.login_form.remember_password;
                Vec::new()
            }
            Message::SubmitLogin if self.snapshot.connection_status != ConnectionStatus::Connected => Vec::new(),
            Message::SubmitLogin => match validate_login(&self.login_form.username, &self.login_form.password) {
                Ok(()) => {
                    let username = self.login_form.username.trim().to_owned();
                    let password = self.login_form.password.clone();
                    let remember_password = self.login_form.remember_password;
                    self.login_form.error = None;
                    // Only a successful response from AccountLogic changes the active screen.
                    vec![LobbyInternetAction::Login { username, password, remember_password }]
                }
                Err(err) => {
                    self.login_form.error = Some(err);
                    Vec::new()
                }
            },
            Message::OpenCreateAccount => {
                self.create_account_form.error = None;
                self.snapshot.sub_view = LobbySubView::CreateAccount;
                vec![LobbyInternetAction::OpenCreateAccount]
            }
            Message::IgnoreInit(warning) => {
                if self.snapshot.sub_view != LobbySubView::Login
                    || self.snapshot.connection_status != ConnectionStatus::Disconnected
                    || self.snapshot.init_warning != Some(warning)
                {
                    return Vec::new();
                }
                self.snapshot.init_warning = None;
                self.snapshot.connection_status = ConnectionStatus::Connecting;
                vec![LobbyInternetAction::IgnoreInit(warning)]
            }
            Message::RetryInit => {
                self.snapshot.init_warning = None;
                self.snapshot.connection_status = ConnectionStatus::Connecting;
                vec![LobbyInternetAction::RetryInit]
            }
            Message::CreateUsernameChanged(v) => {
                self.create_account_form.username = v.chars().take(24).collect();
                self.create_account_form.error = None;
                Vec::new()
            }
            Message::CreatePasswordChanged(v) => {
                self.create_account_form.password = v.chars().take(32).collect();
                self.create_account_form.error = None;
                Vec::new()
            }
            Message::CreateConfirmPasswordChanged(v) => {
                self.create_account_form.confirm_password = v.chars().take(32).collect();
                self.create_account_form.error = None;
                Vec::new()
            }
            Message::CreateEmailChanged(v) => {
                self.create_account_form.email = v.chars().take(64).collect();
                self.create_account_form.error = None;
                Vec::new()
            }
            Message::CreateBirthMonthChanged(v) => {
                self.create_account_form.error = None;
                self.create_account_form.birth_month = v.chars().filter(char::is_ascii_digit).take(2).collect();
                Vec::new()
            }
            Message::CreateBirthDayChanged(v) => {
                self.create_account_form.error = None;
                self.create_account_form.birth_day = v.chars().filter(char::is_ascii_digit).take(2).collect();
                Vec::new()
            }
            Message::CreateBirthYearChanged(v) => {
                self.create_account_form.error = None;
                self.create_account_form.birth_year = v.chars().filter(char::is_ascii_digit).take(4).collect();
                Vec::new()
            }
            Message::ToggleNewsletter => {
                self.create_account_form.newsletter = !self.create_account_form.newsletter;
                Vec::new()
            }
            Message::ToggleTouAgreeCheck => {
                if self.snapshot.sub_view == LobbySubView::TermsOfUse {
                    self.create_account_form.tou_accepted = !self.create_account_form.tou_accepted;
                }
                Vec::new()
            }
            Message::AcceptTou | Message::DeclineTou if self.snapshot.sub_view != LobbySubView::TermsOfUse => vec![],
            Message::AcceptTou if !self.create_account_form.tou_accepted => vec![],
            Message::AcceptTou => {
                self.create_account_form.tou_accepted = true;
                self.create_account_form.error = None;
                self.snapshot.sub_view = self.tou_return_view;
                vec![LobbyInternetAction::AcceptTou]
            }
            Message::DeclineTou => {
                self.create_account_form.tou_accepted = false;
                self.snapshot.sub_view = self.tou_return_view;
                vec![LobbyInternetAction::DeclineTou]
            }
            Message::SubmitCreateAccount if self.snapshot.sub_view != LobbySubView::CreateAccount => vec![],
            Message::SubmitCreateAccount => match validate_create_account(&self.create_account_form) {
                Ok(()) => {
                    let username = self.create_account_form.username.trim().to_owned();
                    let password = self.create_account_form.password.clone();
                    let email = self.create_account_form.email.trim().to_owned();
                    self.create_account_form.error = None;
                    // Only a successful response from AccountLogic changes the active screen.
                    let form = &self.create_account_form;
                    vec![LobbyInternetAction::CreateAccount {
                        username,
                        password,
                        email,
                        month: form.birth_month.parse().unwrap_or_default(),
                        day: form.birth_day.parse().unwrap_or_default(),
                        year: form.birth_year.parse().unwrap_or_default(),
                        newsletter: form.newsletter,
                    }]
                }
                Err(err) => {
                    self.create_account_form.error = Some(err);
                    Vec::new()
                }
            },
            Message::CancelCreateAccount => {
                self.create_account_form.error = None;
                self.snapshot.sub_view = LobbySubView::Login;
                vec![LobbyInternetAction::SelectRootTab(RootTab::Internet)]
            }
            Message::ResizePanes(split) => {
                self.split = split;
                Vec::new()
            }
            Message::TogglePane(pane) => {
                self.split.maximized = (self.split.maximized != Some(pane)).then_some(pane);
                Vec::new()
            }
            Message::ChangeRoom | Message::RefreshRooms | Message::PickRoom(..) | Message::JoinPickedRoom => {
                self.edit_rooms(msg)
            }
            Message::SelectRoom(id, name) => {
                if self.lobby_modal != LobbyModal::None || !self.snapshot.is_logged_in {
                    return Vec::new();
                }
                self.snapshot.selected_room = self.snapshot.rooms.iter().position(|r| r.id == id && r.name == name);
                self.join_selected_room()
            }
            Message::OpenCreateRoomModal => {
                self.create_room_form = CreateRoomForm::default();
                self.lobby_modal = LobbyModal::CreateRoom;
                Vec::new()
            }
            Message::CreateRoomNameChanged(v) => {
                self.create_room_form.name = v.chars().take(32).collect();
                self.create_room_form.error = None;
                Vec::new()
            }
            Message::ToggleCreateRoomPassword => {
                self.create_room_form.password_protected = !self.create_room_form.password_protected;
                if !self.create_room_form.password_protected {
                    self.create_room_form.password.clear();
                }
                self.create_room_form.error = None;
                Vec::new()
            }
            Message::CreateRoomPasswordChanged(v) => {
                if self.lobby_modal != LobbyModal::CreateRoom || !self.create_room_form.password_protected {
                    return Vec::new();
                }
                self.create_room_form.password = v.chars().take(24).collect();
                self.create_room_form.error = None;
                Vec::new()
            }
            Message::ConfirmCreateRoom => {
                if self.lobby_modal != LobbyModal::CreateRoom {
                    return Vec::new();
                }
                match check_name_and_password(
                    &self.create_room_form.name,
                    self.create_room_form.password_protected,
                    &self.create_room_form.password,
                ) {
                    Ok(()) => {
                        let name = self.create_room_form.name.trim().to_owned();
                        let password =
                            self.create_room_form.password_protected.then(|| self.create_room_form.password.clone());
                        // Wait for the server's group list before displaying or selecting a new room.
                        self.lobby_modal = LobbyModal::None;
                        self.create_room_form = CreateRoomForm::default();
                        vec![LobbyInternetAction::CreateRoom { name, password }]
                    }
                    Err(err) => {
                        self.create_room_form.error = Some(err);
                        Vec::new()
                    }
                }
            }
            Message::CancelLobbyModal => {
                self.create_room_form = CreateRoomForm::default();
                if self.lobby_modal == LobbyModal::ChooseRoom {
                    self.snapshot.selected_room = self.snapshot.current_room_index();
                }
                self.lobby_modal = LobbyModal::None;
                Vec::new()
            }
            Message::SetGameFilter(filter) => {
                self.snapshot.game_filter = filter;
                // Keep selection valid within filtered list.
                let visible = self.snapshot.filtered_games();
                if let Some(sel) = self.snapshot.selected_game {
                    if !visible.iter().any(|(i, _)| *i == sel) {
                        self.snapshot.selected_game = visible.first().map(|(i, _)| *i);
                    }
                } else {
                    self.snapshot.selected_game = visible.first().map(|(i, _)| *i);
                }
                Vec::new()
            }
            Message::GameInfo(event) => {
                if !self.snapshot.is_logged_in
                    || self.snapshot.sub_view != LobbySubView::InternetLobby
                    || self.lobby_modal != LobbyModal::None
                {
                    return vec![];
                }
                let Some((i, game)) = self.snapshot.games.iter().enumerate().find(|(_, g)| {
                    Server::Internet(g.id) == event.0.server && g.name == event.0.name && self.snapshot.game_visible(g)
                }) else {
                    return vec![];
                };
                if !self.game_menu.accept(
                    &event,
                    &game.details,
                    self.snapshot.staging_tab.is_none() && game.is_joinable(),
                ) {
                    return vec![];
                }
                match event.1 {
                    Choice::Join | Choice::Activate => {
                        self.snapshot.selected_game = Some(i);
                        self.update(Message::JoinSelectedGame)
                    }
                    Choice::Request(request) => vec![LobbyInternetAction::Inspect(event.0, request)],
                    _ => vec![],
                }
            }
            Message::ServerList(edit) => {
                let preset = self.snapshot.server_list.edit(edit);
                if let Some(i) = self.snapshot.selected_game {
                    if !self.snapshot.games.get(i).is_some_and(|g| self.snapshot.game_visible(g)) {
                        self.snapshot.selected_game = None;
                    }
                }
                preset.map(LobbyInternetAction::Preset).into_iter().collect()
            }
            Message::SelectGame(idx) => {
                if self.snapshot.games.get(idx).is_some_and(|g| self.snapshot.game_visible(g)) {
                    self.snapshot.selected_game = Some(idx);
                }
                Vec::new()
            }
            Message::JoinSelectedGame => {
                let Some(idx) = self.snapshot.selected_game else { return Vec::new() };
                let Some(game) = self.snapshot.games.get(idx) else { return Vec::new() };
                if !game.is_joinable() || !self.snapshot.game_visible(game) {
                    return Vec::new();
                }
                vec![LobbyInternetAction::JoinGame { game_id: game.id, game_name: game.name.clone() }]
            }
            Message::HostGame => vec![LobbyInternetAction::HostGame],
            Message::StopRefresh => vec![LobbyInternetAction::StopRefresh],
            Message::RefreshGames => vec![LobbyInternetAction::RefreshGames],
            Message::Users(edit) => self.edit_users(edit),
            Message::Friends(edit) => {
                if self.snapshot.sub_view != LobbySubView::InternetLobby
                    || !self.snapshot.is_logged_in
                    || self.lobby_modal != LobbyModal::None
                {
                    return Vec::new();
                }
                self.user_menu = None;
                self.friends.update(edit, &self.snapshot.friends).map(LobbyInternetAction::Friend).into_iter().collect()
            }
            Message::SelectPlayer(target) => {
                self.snapshot.selected_player = self.snapshot.players.iter().position(|p| target.matches(p));
                Vec::new()
            }
            Message::PrepareWhisperSelected => {
                if let Some(p) = self.selected_player() {
                    if !p.is_local {
                        let peer = p.whisper_target();
                        self.chat_input.prepare_whisper(&self.snapshot.texts.whisper_commands, peer);
                    }
                }
                Vec::new()
            }
            Message::AddSelectedFriend => {
                let Some(idx) = self.snapshot.selected_player else { return Vec::new() };
                let Some(p) = self.snapshot.players.get_mut(idx) else { return Vec::new() };
                if p.is_local {
                    return Vec::new();
                }
                p.is_friend = true;
                vec![LobbyInternetAction::AddFriend(users::Target::from(&*p))]
            }
            Message::ToggleIgnoreSelected => {
                let Some(idx) = self.snapshot.selected_player else { return Vec::new() };
                let Some(p) = self.snapshot.players.get_mut(idx) else { return Vec::new() };
                if p.is_local {
                    return Vec::new();
                }
                p.is_ignored = !p.is_ignored;
                vec![LobbyInternetAction::ToggleIgnore { target: users::Target::from(&*p), ignored: p.is_ignored }]
            }
            Message::SetChatFilter(filter) => {
                self.snapshot.chat_filter = filter;
                Vec::new()
            }
            Message::RecallChat(direction) => {
                self.chat_input.recall(direction);
                Vec::new()
            }
            Message::ChatInputChanged(v) => {
                let t = &self.snapshot.texts;
                self.chat_input.edit_message(
                    v,
                    &t.whisper_commands,
                    &t.reply_commands,
                    self.snapshot.reply_target.as_ref(),
                    |name| self.snapshot.named_peer(name),
                );
                Vec::new()
            }
            Message::SendChat => {
                let texts = &self.snapshot.texts;
                let Some(parsed) = parse_chat_commands(
                    &self.chat_input.value,
                    &texts.whisper_commands,
                    &texts.reply_commands,
                    &texts.clear_commands,
                ) else {
                    return Vec::new();
                };
                if matches!(parsed, ParsedChat::Room(_) | ParsedChat::Clear) {
                    self.chat_input.submit();
                }
                let sender = self.snapshot.texts.user_name(&self.snapshot.username).to_owned();
                match parsed {
                    ParsedChat::Clear => {
                        self.snapshot.chat.clear();
                        vec![LobbyInternetAction::ClearChat]
                    }
                    ParsedChat::Reply(text) => {
                        let Some(target) =
                            self.chat_input.reply(&texts.whisper_commands, self.snapshot.reply_target.as_ref(), &text)
                        else {
                            return Vec::new();
                        };
                        self.snapshot.chat.push(LobbyChatEntry {
                            timestamp: String::new(),
                            sender,
                            recipient: Some(target.name.clone()),
                            text: text.clone(),
                            channel: ChatChannel::Whisper,
                        });
                        vec![LobbyInternetAction::Reply { target, text }]
                    }
                    ParsedChat::Room(text) if text.starts_with('/') => vec![Action::ChatCommand(text)],
                    ParsedChat::Room(text) => {
                        self.snapshot.chat.push(LobbyChatEntry {
                            timestamp: String::new(),
                            sender,
                            recipient: None,
                            text: text.clone(),
                            channel: ChatChannel::Room,
                        });
                        vec![LobbyInternetAction::SendRoomChat(text)]
                    }
                    ParsedChat::Whisper { target, text } => {
                        let Some(target) = self.snapshot.named_peer(&target) else { return Vec::new() };
                        if !self.chat_input.submit_whisper(&target) {
                            return Vec::new();
                        }
                        self.snapshot.chat.push(LobbyChatEntry {
                            timestamp: String::new(),
                            sender,
                            recipient: Some(target.name.clone()),
                            text: text.clone(),
                            channel: ChatChannel::Whisper,
                        });
                        vec![LobbyInternetAction::SendWhisper { target, text }]
                    }
                }
            }
            Message::Logout => {
                self.chat_input = ChatInput::default();
                self.split = Split::default();
                self.friends = friends::Panel::default();
                self.user_menu = None;
                self.snapshot.is_logged_in = false;
                self.snapshot.connection_status = ConnectionStatus::Connected;
                self.snapshot.sub_view = LobbySubView::Login;
                self.lobby_modal = LobbyModal::None;
                vec![LobbyInternetAction::Logout]
            }
        }
    }

    fn selected_player(&self) -> Option<&LobbyPlayerRow> {
        self.snapshot.selected_player.and_then(|i| self.snapshot.players.get(i))
    }

    /// Builds the iced view tree for the active Internet sub-view at logical `size`.
    pub fn view<R: UiRenderer + 'static>(&self, size: Size) -> Element<'_, Message, R> {
        let (sx, sy) = (size.width / DESIGN.width, size.height / DESIGN.height);
        let skin = &self.assets.skin;

        if matches!(
            self.snapshot.sub_view,
            LobbySubView::Login | LobbySubView::CreateAccount | LobbySubView::TermsOfUse
        ) {
            let mut layers: Vec<Element<'_, Message, R>> = vec![iced_widget::image(skin.main_bg.clone())
                .width(Length::Fill)
                .height(Length::Fill)
                .content_fit(iced_core::ContentFit::Fill)
                .into()];
            match self.snapshot.sub_view {
                LobbySubView::Login => self.login_view().push_login_layers(&mut layers, size, sx, sy, true),
                LobbySubView::CreateAccount => self.login_view().push_create_account_layers(&mut layers, size, sx, sy),
                LobbySubView::TermsOfUse => self.login_view().push_tou_layers(&mut layers, size, sx, sy),
                LobbySubView::Root | LobbySubView::InternetLobby => {}
            }
            return Stack::with_children(layers).width(Length::Fill).height(Length::Fill).into();
        }

        let t = &self.snapshot.texts;
        let mut content_layers: Vec<Element<'_, Message, R>> = Vec::new();
        if self.snapshot.sub_view == LobbySubView::InternetLobby {
            self.lobby_view().push_lobby_layers(&mut content_layers, size, sx, sy);
            return skin::lobby_internet_chrome_tabs(
                skin,
                size,
                &[&t.lobby, &t.game],
                &[Some("lobby_tab_internet"), Some("lobby_tab_game")],
                &[
                    Some(Message::SelectRootTab(RootTab::Internet)),
                    self.snapshot.staging_tab.map(|_| Message::ReturnToGame),
                ],
                0,
                self.snapshot.staging_tab.is_none().then_some(1),
                t.logout.as_str(),
                "lobby_logout",
                Some(Message::Logout),
                content_layers,
            );
        }
        let (active_tab, logout_label, logout_key, logout_msg) = match self.snapshot.sub_view {
            LobbySubView::Root => {
                self.push_root_overview(&mut content_layers, size, sx, sy);
                let tab_idx = match self.snapshot.active_tab {
                    RootTab::Internet => 0,
                    RootTab::Lan => 1,
                    RootTab::DirectConnect => 2,
                };
                (tab_idx, t.back.as_str(), "lobby_bottom_back", Some(Message::BackToMainMenu))
            }
            LobbySubView::InternetLobby
            | LobbySubView::Login
            | LobbySubView::CreateAccount
            | LobbySubView::TermsOfUse => (0, t.back.as_str(), "lobby_bottom_back", Some(Message::BackToMainMenu)),
        };

        skin::lobby_root_chrome_tabs(
            skin,
            size,
            &[&t.lobby, &t.lan, &t.direct_connect, &t.options],
            &[Some("lobby_tab_internet"), Some("lobby_tab_lan"), Some("lobby_tab_direct"), Some("lobby_nav_options")],
            &[
                Some(Message::SelectRootTab(RootTab::Internet)),
                Some(Message::SelectRootTab(RootTab::Lan)),
                Some(Message::SelectRootTab(RootTab::DirectConnect)),
                Some(Message::OpenOptions),
            ],
            active_tab,
            true,
            logout_label,
            logout_key,
            logout_msg,
            content_layers,
        )
    }

    fn push_root_overview<'a, R: UiRenderer + 'static>(
        &'a self,
        layers: &mut Vec<Element<'a, Message, R>>,
        size: Size,
        sx: f32,
        sy: f32,
    ) {
        let skin = &self.assets.skin;
        let tab_bg = skin.layout.root.tab_bg;
        let ly = &skin.layout.internet;
        let t = &self.snapshot.texts;

        // Left translucent lobby panel: active mode heading, connection status, Login action
        layers.push(place_in_tab_bg(
            ly.root_left_panel,
            tab_bg,
            size,
            SunkenFrame3D { thickness: 1.0, fill: Some(LOGIN_PANEL_BG) },
        ));
        let left_body = column![
            self.label(t.tab(self.snapshot.active_tab), LobbyFontId::Title, sy, LOGIN_TITLE_COLOR),
            Space::new().height(14.0 * sy),
            self.label(
                &format!("{}: {}", t.status, t.connection(self.snapshot.connection_status, &self.snapshot.username)),
                LobbyFontId::Bold,
                sy,
                self.snapshot.connection_status.color()
            ),
            Space::new().height(Length::Fill),
        ]
        .padding([12.0 * sy, 14.0 * sx])
        .width(Length::Fill)
        .height(Length::Fill);
        layers.push(place_in_tab_bg(ly.root_left_panel, tab_bg, size, left_body));

        let enter_btn: Element<'a, Message, R> =
            self.option_button(t.login.as_str(), sx, sy).translucent(true).on_press(Message::EnterInternetMode).into();
        layers.push(place_in_tab_bg(
            ly.root_enter_btn,
            tab_bg,
            size,
            ProbeWrap::new("lobby_root_enter_internet", t.login.clone(), enter_btn),
        ));

        // Right translucent lobby panel: MOTDCtrl-style Announcements & News
        layers.push(place_in_tab_bg(
            ly.root_right_panel,
            tab_bg,
            size,
            SunkenFrame3D { thickness: 1.0, fill: Some(LOGIN_PANEL_BG) },
        ));
        layers.push(place_in_tab_bg(
            ly.root_right_divider,
            tab_bg,
            size,
            container(Space::new())
                .width(Length::Fill)
                .height(Length::Fill)
                .style(|_| container::Style { background: Some(MOTD_LINE_COLOR.into()), ..Default::default() }),
        ));
        let news_body = column![
            self.label(&t.announcements, LobbyFontId::Title, sy, LOGIN_TITLE_COLOR),
            Space::new().height(12.0 * sy),
            self.label(&self.snapshot.motd, LobbyFontId::Bold, sy, MOTD_COLOR),
            Space::new().height(14.0 * sy),
            self.label(&t.news, LobbyFontId::Title, sy, SUBHEADER_COLOR),
            Space::new().height(6.0 * sy),
            scrollable(self.paragraph(
                &self.snapshot.server_news,
                LobbyFontId::Default,
                sy,
                Color::WHITE,
                (ly.root_right_panel[2] - ly.root_right_panel[0] - 24.0) * sx,
                false,
            ))
            .width(Length::Fill)
            .height(Length::Fill),
        ]
        .padding([8.0 * sy, 12.0 * sx])
        .width(Length::Fill)
        .height(Length::Fill);
        layers.push(place_in_tab_bg(ly.root_right_panel, tab_bg, size, news_body));
    }
}

impl<'a> LobbyLoginView<'a> {
    fn push_login_layers<R: UiRenderer + 'static>(
        &self,
        layers: &mut Vec<Element<'a, Message, R>>,
        size: Size,
        sx: f32,
        sy: f32,
        probed: bool,
    ) {
        let s = self.screen;
        let skin = &s.assets.skin;
        let ly = &skin.layout.login;
        let t = &s.snapshot.texts;

        self.push_login_top_left_and_options(layers, size, sx, sy, probed);

        let title = &t.announcements;
        layers.push(place_design(ly.right_panel, size, SunkenFrame3D { thickness: 1.0, fill: Some(LOGIN_PANEL_BG) }));
        layers.push(place_design(
            [ly.right_panel[0] + 5.0, ly.right_panel[1] + 5.0, ly.right_panel[2] - 5.0, ly.right_divider[1]],
            size,
            self.screen.label(title, LobbyFontId::Title, sy, LOGIN_TITLE_COLOR),
        ));
        layers.push(place_design(
            ly.right_divider,
            size,
            container(Space::new())
                .width(Length::Fill)
                .height(Length::Fill)
                .style(|_| container::Style { background: Some(MOTD_LINE_COLOR.into()), ..Default::default() }),
        ));
        if !s.snapshot.motd.is_empty() || !s.snapshot.server_news.is_empty() {
            let motd_col = column![
                self.screen.label(&s.snapshot.motd, LobbyFontId::Bold, sy, MOTD_COLOR),
                Space::new().height(8.0 * sy),
                scrollable(self.screen.paragraph(
                    &s.snapshot.server_news,
                    LobbyFontId::Default,
                    sy,
                    Color::WHITE,
                    (ly.right_panel[2] - ly.right_panel[0] - 20.0) * sx,
                    false,
                ))
                .width(Length::Fill)
                .height(Length::Fill),
            ]
            .padding([6.0 * sy, 8.0 * sx])
            .width(Length::Fill)
            .height(Length::Fill);
            layers.push(place_design(
                [ly.right_panel[0] + 2.0, ly.right_divider[3] + 4.0, ly.right_panel[2] - 2.0, ly.right_panel[3] - 2.0],
                size,
                motd_col,
            ));
        }

        self.push_login_status_bar(layers, size, sx, sy, probed);
    }

    fn push_login_top_left_and_options<R: UiRenderer + 'static>(
        &self,
        layers: &mut Vec<Element<'a, Message, R>>,
        size: Size,
        sx: f32,
        sy: f32,
        probed: bool,
    ) {
        let maybe_probe =
            |key: &'static str, label: String, inner: Element<'a, Message, R>| -> Element<'a, Message, R> {
                if probed {
                    ProbeWrap::new(key, label, inner).into()
                } else {
                    inner
                }
            };
        let s = self.screen;
        let skin = &s.assets.skin;
        let ly = &skin.layout.login;
        let t = &s.snapshot.texts;
        let font_norm = theme::sans(iced_core::font::Weight::Normal);
        // the lobby's DefaultFont (`lobby_screens::fonts`)
        let body_px = self.screen.assets.fonts.get(LobbyFontId::Default).px(sy) as f32;
        let init_failed = s.snapshot.connection_status == ConnectionStatus::Disconnected;

        // 1. Top-left panel: `InitFailedCtrl` when init failed, else `LoginCtrl`
        layers.push(place_design(ly.top_left, size, SunkenFrame3D { thickness: 1.0, fill: Some(LOGIN_PANEL_BG) }));
        if init_failed {
            layers.push(place_design(
                [ly.top_left[0] + 5.0, ly.top_left[1] + 5.0, ly.top_left[2] - 5.0, ly.top_left[1] + 24.0],
                size,
                self.screen.label(&t.init_failed_title, LobbyFontId::Title, sy, LOGIN_TITLE_COLOR),
            ));
            // InitFailedCtrl's DescLabel: wrapped, each line centred, 10 in and 30 narrower than the panel, centred
            // on the panel's height (VertCenterLayout)
            let desc_width = ly.top_left[2] - ly.top_left[0] - 30.0;
            let desc = container(self.screen.paragraph(
                &t.init_failed_desc,
                LobbyFontId::Default,
                sy,
                Color::WHITE,
                desc_width * sx,
                true,
            ))
            .width(Length::Fill)
            .height(Length::Fill)
            .align_y(alignment::Vertical::Center);
            layers.push(place_design(
                [ly.top_left[0] + 10.0, ly.top_left[1], ly.top_left[0] + 10.0 + desc_width, ly.top_left[3]],
                size,
                desc,
            ));
            let retry_btn: Element<'a, Message, R> = self
                .screen
                .option_button(t.retry.as_str(), sx, sy)
                .translucent(true)
                .on_press(Message::RetryInit)
                .into();
            let [left, top, right, bottom] = ly.init_retry_btn;
            let mut retry = ly.init_retry_btn;
            if let Some(warning) = s.snapshot.init_warning {
                // Keep the original centered Retry for mandatory failures.
                let offset = (right - left + 10.0) / 2.0;
                retry = [left - offset, top, right - offset, bottom];
                let ignore = self
                    .screen
                    .option_button(&t.ignore_warning, sx, sy)
                    .translucent(true)
                    .on_press(Message::IgnoreInit(warning));
                layers.push(place_design(
                    [left + offset, top, right + offset, bottom],
                    size,
                    maybe_probe("lobby_login_ignore", t.ignore_warning.clone(), ignore.into()),
                ));
            }
            layers.push(place_design(retry, size, maybe_probe("lobby_login_retry", t.retry.clone(), retry_btn)));
        } else {
            let user_input = text_input("", &s.login_form.username)
                .on_input(Message::LoginUsernameChanged)
                .on_submit(Message::SubmitLogin)
                .size(body_px)
                .font(font_norm)
                .padding([3.0 * sy, 6.0 * sx])
                .style(transparent_input_style);
            let user_probed: Element<'a, Message, R> =
                maybe_probe("lobby_login_username", s.login_form.username.clone(), user_input.into());

            let pass_input = text_input("", &s.login_form.password)
                .secure(true)
                .on_input(Message::LoginPasswordChanged)
                .on_submit(Message::SubmitLogin)
                .size(body_px)
                .font(font_norm)
                .padding([3.0 * sy, 6.0 * sx])
                .style(transparent_input_style);
            let pass_probed: Element<'a, Message, R> =
                maybe_probe("lobby_login_password", "*".repeat(s.login_form.password.len()), pass_input.into());

            let remember_toggle: Element<'a, Message, R> = maybe_probe(
                "lobby_login_remember",
                t.remember_password.clone(),
                LobbyCheck::new(
                    skin.checkbox.clone(),
                    s.login_form.remember_password,
                    t.remember_password.as_str(),
                    body_px,
                    sx,
                    sy,
                )
                .lobby_font(&s.fonts, s.assets.fonts.get(LobbyFontId::Default), sy)
                .on_press_maybe(Some(Message::ToggleRememberPassword))
                .into(),
            );

            let create_btn: Element<'a, Message, R> = maybe_probe(
                "lobby_login_create",
                t.create_new_user.clone(),
                self.screen
                    .option_button(t.create_new_user.as_str(), sx, sy)
                    .translucent(true)
                    .on_press(Message::OpenCreateAccount)
                    .into(),
            );
            let can_login = s.snapshot.connection_status == ConnectionStatus::Connected
                && !s.login_form.username.trim().is_empty()
                && !s.login_form.password.is_empty();
            let login_btn: Element<'a, Message, R> = maybe_probe(
                "lobby_login_submit",
                t.login.clone(),
                self.screen
                    .option_button(t.login.as_str(), sx, sy)
                    .translucent(true)
                    .disabled(!can_login)
                    .on_press(Message::SubmitLogin)
                    .into(),
            );

            // Exact `LoginCtrl.cfg` layout inside `ly.top_left` (`[157, 194, 502, 379]`)
            layers.push(place_design(
                [ly.top_left[0] + 5.0, ly.top_left[1] + 5.0, ly.top_left[2] - 5.0, ly.top_left[1] + 24.0],
                size,
                self.screen.label(&t.login, LobbyFontId::Title, sy, LOGIN_TITLE_COLOR),
            ));
            layers.push(place_design(
                [167.0, 226.0, 248.0, 249.0],
                size,
                container(self.screen.label(&t.username, LobbyFontId::Default, sy, Color::WHITE))
                    .height(Length::Fill)
                    .align_y(alignment::Vertical::Center),
            ));
            layers.push(place_design(
                [250.0, 226.0, 463.0, 249.0],
                size,
                SunkenFrame3D { thickness: 2.0, fill: Some(Color::BLACK) },
            ));
            layers.push(place_design([252.0, 228.0, 461.0, 247.0], size, user_probed));
            layers.push(place_design(
                [167.0, 259.0, 248.0, 281.0],
                size,
                container(self.screen.label(&t.password, LobbyFontId::Default, sy, Color::WHITE))
                    .height(Length::Fill)
                    .align_y(alignment::Vertical::Center),
            ));
            layers.push(place_design(
                [250.0, 259.0, 482.0, 282.0],
                size,
                SunkenFrame3D { thickness: 2.0, fill: Some(Color::BLACK) },
            ));
            layers.push(place_design([252.0, 261.0, 480.0, 280.0], size, pass_probed));
            layers.push(place_design([250.0, 290.0, 482.0, 310.0], size, remember_toggle));
            if let Some(err) = s.login_form.error {
                layers.push(place_design(
                    [167.0, 312.0, 492.0, 328.0],
                    size,
                    self.screen.label(t.error(err), LobbyFontId::Bold, sy, ERROR_RED),
                ));
            }
            layers.push(place_design([180.0, 332.0, 324.0, 361.0], size, create_btn));
            layers.push(place_design([334.0, 332.0, 478.0, 361.0], size, login_btn));
        }

        // 2. Bottom-left panel: `GettingStartedCtrl` ("Options")
        layers.push(place_design(ly.bottom_left, size, SunkenFrame3D { thickness: 1.0, fill: Some(LOGIN_PANEL_BG) }));
        layers.push(place_design(
            [ly.bottom_left[0] + 5.0, ly.bottom_left[1] + 5.0, ly.bottom_left[2] - 5.0, ly.bottom_left[1] + 24.0],
            size,
            self.screen.label(&t.options, LobbyFontId::Title, sy, LOGIN_TITLE_COLOR),
        ));
        layers.push(place_design(
            [
                ly.bottom_left[0] + 20.0,
                ly.bottom_left[1] + 30.0,
                ly.bottom_left[2] - 20.0,
                ly.btn_lost_password[1] - 4.0,
            ],
            size,
            self.screen.paragraph(
                &t.getting_started_desc,
                LobbyFontId::Default,
                sy,
                Color::WHITE,
                // DescLabel is 40 narrower than the panel (GettingStartedCtrl.cfg); the lobby breaks its lines a little
                // short of that (measured at 1024 x 768: "...play on the" / "LAN or connect directly..."; at 305 the
                // word wrap kept "LAN" on the first line, at 290 it moved "the" to the second)
                (ly.bottom_left[2] - ly.bottom_left[0] - 48.0) * sx,
                false,
            ),
        ));

        // the announcements again (from the new account's form: the way back to the login)
        let motd_btn: Element<'a, Message, R> = self
            .screen
            .option_button(t.announcements.as_str(), sx, sy)
            .translucent(true)
            .on_press(Message::OpenRootOverview)
            .into();
        layers.push(place_design(
            ly.btn_announcements,
            size,
            maybe_probe("lobby_login_overview", t.announcements.clone(), motd_btn),
        ));
    }

    fn push_login_status_bar<R: UiRenderer + 'static>(
        &self,
        layers: &mut Vec<Element<'a, Message, R>>,
        size: Size,
        sx: f32,
        sy: f32,
        probed: bool,
    ) {
        let s = self.screen;
        let skin = &s.assets.skin;
        let ly = &skin.layout.login;
        let t = &s.snapshot.texts;
        let init_failed = s.snapshot.connection_status == ConnectionStatus::Disconnected;

        // 4. Bottom status bar: `LoginStatusCtrl` ("Status", status message, "Other Multiplayer", "Back")
        layers.push(place_design(ly.status_bar, size, SunkenFrame3D { thickness: 1.0, fill: Some(LOGIN_PANEL_BG) }));
        let status_text = if init_failed {
            t.init_failed_status.clone()
        } else {
            t.connection(s.snapshot.connection_status, &s.snapshot.username)
        };
        let status_row = row![
            self.screen.label(&t.status, LobbyFontId::Title, sy, LOGIN_TITLE_COLOR),
            Space::new().width(10.0 * sx),
            self.screen.label(&status_text, LobbyFontId::Default, sy, Color::WHITE),
        ]
        .align_y(alignment::Vertical::Center)
        .padding([0.0, 5.0 * sx]);
        layers.push(place_design(
            [ly.status_bar[0], ly.status_bar[1], ly.btn_other_multiplayer[0] - 8.0, ly.status_bar[3]],
            size,
            container(status_row).width(Length::Fill).height(Length::Fill).align_y(alignment::Vertical::Center),
        ));

        let lan_btn: Element<'a, Message, R> = self
            .screen
            .option_button(t.other_multiplayer.as_str(), sx, sy)
            .translucent(true)
            .on_press(Message::SelectRootTab(RootTab::Lan))
            .into();
        let lan_el: Element<'a, Message, R> =
            if probed { ProbeWrap::new("lobby_tab_lan", t.other_multiplayer.clone(), lan_btn).into() } else { lan_btn };
        layers.push(place_design(ly.btn_other_multiplayer, size, lan_el));

        let back_btn: Element<'a, Message, R> = self
            .screen
            .option_button(t.back.as_str(), sx, sy)
            .translucent(true)
            .on_press(Message::BackToMainMenu)
            .into();
        let back_el: Element<'a, Message, R> =
            if probed { ProbeWrap::new("lobby_bottom_back", t.back.clone(), back_btn).into() } else { back_btn };
        layers.push(place_design(ly.btn_back, size, back_el));
    }

    fn push_create_account_layers<R: UiRenderer + 'static>(
        &self,
        layers: &mut Vec<Element<'a, Message, R>>,
        size: Size,
        sx: f32,
        sy: f32,
    ) {
        let s = self.screen;
        let skin = &s.assets.skin;
        let ly = &skin.layout.login;
        let f = &s.create_account_form;
        let t = &s.snapshot.texts;
        let font_norm = theme::sans(iced_core::font::Weight::Normal);
        // the lobby's DefaultFont (`lobby_screens::fonts`)
        let body_px = self.screen.assets.fonts.get(LobbyFontId::Default).px(sy) as f32;

        // Authentic `LoginScreen.cfg`: left panels (`LoginCtrl` + `GettingStartedCtrl`) and bottom `LoginStatusCtrl`
        // stay visible while `RightPanel` swaps `MOTDCtrl` for `CreateAccountCtrl`.
        self.push_login_top_left_and_options(layers, size, sx, sy, true);

        // Right panel: `CreateAccountCtrl` (`SunkenFrame3D` with translucent dark fill)
        layers.push(place_design(ly.right_panel, size, SunkenFrame3D { thickness: 1.0, fill: Some(LOGIN_PANEL_BG) }));

        let mk_input =
            |val: &str, secure: bool, key: &'static str, on_input: fn(String) -> Message| -> Element<'a, Message, R> {
                let mut ti = text_input("", val)
                    .on_input(on_input)
                    .size(body_px)
                    .font(font_norm)
                    .padding([2.0 * sy, 5.0 * sx])
                    .style(transparent_input_style);
                if secure {
                    ti = ti.secure(true);
                }
                let probe_val = if secure { "*".repeat(val.len()) } else { val.to_owned() };
                Stack::with_children(vec![
                    Element::from(SunkenFrame3D { thickness: 2.0, fill: Some(Color::BLACK) }),
                    container(ProbeWrap::new(key, probe_val, ti))
                        .padding([2.0 * sy, 2.0 * sx])
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .into(),
                ])
                .width(Length::Fill)
                .height(Length::Fill)
                .into()
            };

        let newsletter_check: Element<'a, Message, R> = ProbeWrap::new(
            "lobby_create_newsletter",
            t.newsletter.clone(),
            LobbyCheck::new(skin.checkbox.clone(), f.newsletter, t.newsletter.as_str(), body_px, sx, sy)
                .lobby_font(&self.screen.fonts, self.screen.assets.fonts.get(LobbyFontId::Default), sy)
                .on_press_maybe(Some(Message::ToggleNewsletter)),
        )
        .into();

        let can_create = validate_create_account(f).is_ok();
        let submit_btn: Element<'a, Message, R> = ProbeWrap::new(
            "lobby_create_submit",
            t.create.clone(),
            self.screen
                .option_button(t.create.as_str(), sx, sy)
                .translucent(true)
                .disabled(!can_create)
                .on_press(Message::SubmitCreateAccount),
        )
        .into();

        // Exact `CreateAccountCtrl.cfg` layout inside `ly.right_panel` (`[522, 194, 867, 584]`)
        layers.push(place_design(
            [527.0, 199.0, 862.0, 218.0],
            size,
            self.screen.lobby_text(&t.create_title, LobbyFontId::Title, sy, LOGIN_TITLE_COLOR),
        ));
        // the labels in DefaultFont (mono at 1:1), centred on their 22-pixel rows; the descriptions from their tops
        let lbl = |s: &'a str| -> Element<'a, Message, R> {
            container(self.screen.lobby_text(s, LobbyFontId::Default, sy, Color::WHITE))
                .padding(iced_core::Padding { top: (3.0 * sy).round(), ..iced_core::Padding::ZERO })
                .into()
        };
        let desc = |s: &'a str| -> Element<'a, Message, R> {
            self.screen.lobby_text(s, LobbyFontId::Default, sy, Color::WHITE)
        };

        // Row 1: Username
        layers.push(place_design([537.0, 226.0, 665.0, 248.0], size, lbl(t.username.as_str())));
        layers.push(place_design(
            [671.0, 226.0, 847.0, 248.0],
            size,
            mk_input(&f.username, false, "lobby_create_user", Message::CreateUsernameChanged),
        ));
        if let Some(error) = f.username_error() {
            layers.push(place_design([537.0, 252.0, 847.0, 270.0], size, desc(t.error(error))));
        }

        // Row 2: Password
        layers.push(place_design([537.0, 278.0, 665.0, 300.0], size, lbl(t.password.as_str())));
        layers.push(place_design(
            [671.0, 278.0, 847.0, 300.0],
            size,
            mk_input(&f.password, true, "lobby_create_pass", Message::CreatePasswordChanged),
        ));
        if !f.valid_password_length() {
            layers.push(place_design([537.0, 304.0, 847.0, 322.0], size, desc(t.password_desc.as_str())));
        }

        // Row 3: Confirm Password
        layers.push(place_design([537.0, 330.0, 665.0, 352.0], size, lbl(t.reenter_password.as_str())));
        layers.push(place_design(
            [671.0, 330.0, 847.0, 352.0],
            size,
            mk_input(&f.confirm_password, true, "lobby_create_confirm", Message::CreateConfirmPasswordChanged),
        ));
        if f.password != f.confirm_password {
            layers.push(place_design([537.0, 356.0, 847.0, 374.0], size, desc(t.confirm_password_desc.as_str())));
        }

        // Row 4: Email
        layers.push(place_design([537.0, 382.0, 665.0, 404.0], size, lbl(t.email.as_str())));
        layers.push(place_design(
            [671.0, 382.0, 847.0, 404.0],
            size,
            mk_input(&f.email, false, "lobby_create_email", Message::CreateEmailChanged),
        ));
        if !f.valid_email() {
            layers.push(place_design([537.0, 408.0, 847.0, 426.0], size, desc(t.email_desc.as_str())));
        }

        // Row 5: Birthdate (MM / DD / YYYY); the lobby service asks for none
        let lobby_rules = f.rules == AccountRules::Won;
        if lobby_rules {
            layers.push(place_design([537.0, 434.0, 665.0, 456.0], size, lbl(t.birthdate.as_str())));
            layers.push(place_design(
                [671.0, 434.0, 704.0, 456.0],
                size,
                mk_input(&f.birth_month, false, "lobby_create_month", Message::CreateBirthMonthChanged),
            ));
            layers.push(place_design([707.0, 434.0, 715.0, 456.0], size, lbl("/")));
            layers.push(place_design(
                [718.0, 434.0, 750.0, 456.0],
                size,
                mk_input(&f.birth_day, false, "lobby_create_day", Message::CreateBirthDayChanged),
            ));
            layers.push(place_design([753.0, 434.0, 761.0, 456.0], size, lbl("/")));
            layers.push(place_design(
                [764.0, 434.0, 811.0, 456.0],
                size,
                mk_input(&f.birth_year, false, "lobby_create_year", Message::CreateBirthYearChanged),
            ));
            layers.push(place_design(
                [672.0, 458.0, 704.0, 474.0],
                size,
                container(self.screen.label(&t.birth_month, LobbyFontId::Default, sy, Color::WHITE))
                    .center_x(Length::Fill),
            ));
            layers.push(place_design(
                [718.0, 458.0, 750.0, 474.0],
                size,
                container(self.screen.label(&t.birth_day, LobbyFontId::Default, sy, Color::WHITE))
                    .center_x(Length::Fill),
            ));
            layers.push(place_design(
                [764.0, 458.0, 811.0, 474.0],
                size,
                container(self.screen.label(&t.birth_year, LobbyFontId::Default, sy, Color::WHITE))
                    .center_x(Length::Fill),
            ));
        }

        // Newsletter checkbox (WON's only) & centered Create button
        if lobby_rules {
            layers.push(place_design([537.0, 481.0, 855.0, 515.0], size, newsletter_check));
        }
        if let Some(err) = f.displayed_error() {
            layers.push(place_design(
                [537.0, 520.0, 855.0, 534.0],
                size,
                self.screen.label(t.error(err), LobbyFontId::Bold, sy, ERROR_RED),
            ));
        }
        layers.push(place_design([644.0, 535.0, 744.0, 563.0], size, submit_btn));
        self.push_login_status_bar(layers, size, sx, sy, true);
    }

    fn push_tou_layers<R: UiRenderer + 'static>(
        &self,
        layers: &mut Vec<Element<'a, Message, R>>,
        size: Size,
        sx: f32,
        sy: f32,
    ) {
        let s = self.screen;
        let skin = &s.assets.skin;
        let dlg_rect = skin.layout.internet.tou_dialog;
        let t = &s.snapshot.texts;
        // the lobby's DefaultFont (`lobby_screens::fonts`)
        let body_px = self.screen.assets.fonts.get(LobbyFontId::Default).px(sy) as f32;

        // Authentic `TOUDialog.cfg` + `GenericDialog.cfg` (`Dialog2.png` 9-slice frame) over live `LoginScreen`
        self.push_login_layers(layers, size, sx, sy, false);
        layers.push(place_design(dlg_rect, size, NineSlicePanel::new(skin.dialog_back.clone(), sx, sy)));

        let close_btn: Element<'a, Message, R> = ProbeWrap::new(
            "lobby_tou_close",
            t.close.clone(),
            LobbySpriteButton::new(skin.close_button.clone(), Some(Message::DeclineTou)),
        )
        .into();

        let terms = s.snapshot.tou_text.clone();
        let tou_box: Element<'a, Message, R> = Stack::with_children(vec![
            Element::from(SunkenFrame3D { thickness: 2.0, fill: Some(Color::BLACK) }),
            container(
                scrollable(self.screen.paragraph(&terms, LobbyFontId::Default, sy, Color::WHITE, 330.0 * sx, false))
                    .width(Length::Fill)
                    .height(Length::Fill),
            )
            .padding([6.0 * sy, 8.0 * sx])
            .width(Length::Fill)
            .height(Length::Fill)
            .into(),
        ])
        .width(Length::Fill)
        .height(Length::Fill)
        .into();

        let agree_check: Element<'a, Message, R> = ProbeWrap::new(
            "lobby_tou_agree_check",
            t.tou_check.clone(),
            LobbyCheck::new(
                skin.checkbox.clone(),
                s.create_account_form.tou_accepted,
                t.tou_check.as_str(),
                body_px,
                sx,
                sy,
            )
            .lobby_font(&self.screen.fonts, self.screen.assets.fonts.get(LobbyFontId::Default), sy)
            .on_press_maybe(Some(Message::ToggleTouAgreeCheck)),
        )
        .into();

        let accept_btn: Element<'a, Message, R> = ProbeWrap::new(
            "lobby_tou_accept",
            t.accept.clone(),
            self.screen
                .option_button(t.accept.as_str(), sx, sy)
                .translucent(true)
                .disabled(!s.create_account_form.tou_accepted)
                .on_press(Message::AcceptTou),
        )
        .into();
        let decline_btn: Element<'a, Message, R> = ProbeWrap::new(
            "lobby_tou_decline",
            t.reject.clone(),
            self.screen.option_button(t.reject.as_str(), sx, sy).translucent(true).on_press(Message::DeclineTou),
        )
        .into();

        layers.push(place_design(
            [332.0, 159.0, 670.0, 178.0],
            size,
            self.screen.label(&t.tou_title, LobbyFontId::Title, sy, Color::WHITE),
        ));
        layers.push(place_design([672.0, 159.0, 690.0, 177.0], size, close_btn));
        layers.push(place_design([332.0, 180.0, 692.0, 182.0], size, EtchedSeparator));
        layers.push(place_design(
            [337.0, 194.0, 687.0, 212.0],
            size,
            self.screen.label(&t.tou_agree, LobbyFontId::Default, sy, Color::WHITE),
        ));
        layers.push(place_design([337.0, 217.0, 687.0, 517.0], size, tou_box));
        layers.push(place_design([337.0, 530.0, 687.0, 550.0], size, agree_check));
        layers.push(place_design([432.0, 565.0, 507.0, 594.0], size, accept_btn));
        layers.push(place_design([517.0, 565.0, 592.0, 594.0], size, decline_btn));
    }
}

impl<'a> InternetLobbyView<'a> {
    fn push_lobby_layers<R: UiRenderer + 'static>(
        &self,
        layers: &mut Vec<Element<'a, Message, R>>,
        size: Size,
        sx: f32,
        sy: f32,
    ) {
        let s = self.screen;
        let skin = &s.assets.skin;
        let tab_bg = skin.layout.root.tab_bg;
        let ly = &skin.layout.internet;
        let font_norm = theme::sans(iced_core::font::Weight::Normal);

        let show_rooms_sidebar = !s.snapshot.rooms.is_empty();
        if !show_rooms_sidebar {
            self.push_main_internet_tab_layers(layers, size, sx, sy);
            return;
        }
        // 1. Top-left: Room List sidebar (`SunkenFrame3D` translucent lobby panel)
        layers.push(place_in_tab_bg(
            ly.rooms_panel,
            tab_bg,
            size,
            SunkenFrame3D { thickness: 2.0, fill: Some(skin::TRANSLUCENT_BG) },
        ));
        let rooms_content = self.view_room_list(sx, sy);
        layers.push(place_in_tab_bg(
            ly.rooms_panel,
            tab_bg,
            size,
            container(rooms_content).padding([6.0 * sy, 8.0 * sx]).width(Length::Fill).height(Length::Fill),
        ));

        // 2. Top: ServerListCtrl Game List
        layers.push(place_in_tab_bg(
            ly.games_panel,
            tab_bg,
            size,
            SunkenFrame3D { thickness: 1.0, fill: Some(skin::TRANSLUCENT_BG) },
        ));
        let games_content = self.view_game_list(sx, sy);
        layers.push(place_in_tab_bg(
            ly.games_panel,
            tab_bg,
            size,
            container(games_content).padding([4.0 * sy, 6.0 * sx]).width(Length::Fill).height(Length::Fill),
        ));

        // 3. Middle horizontal splitter bar
        layers.push(place_in_tab_bg(ly.splitter_bar, tab_bg, size, SunkenFrame3D { thickness: 1.0, fill: None }));
        let active_room = s.current_room_label();
        let change = self.screen.label(&s.snapshot.texts.change_room, LobbyFontId::Bold, sy, Color::WHITE);
        let splitter_row = row![
            ProbeWrap::new(
                "lobby_change_room",
                s.snapshot.texts.change_room.clone(),
                iced_widget::mouse_area(change).on_press(Message::ChangeRoom)
            ),
            Space::new().width(8.0 * sx),
            self.screen.label(active_room, LobbyFontId::Default, sy, Color::WHITE),
            Space::new().width(Length::Fill),
        ]
        .align_y(alignment::Vertical::Center)
        .padding([0.0, 8.0 * sx]);
        layers.push(place_in_tab_bg(
            ly.splitter_bar,
            tab_bg,
            size,
            container(splitter_row).width(Length::Fill).height(Length::Fill).align_y(alignment::Vertical::Center),
        ));

        // 4. Bottom-left: ChatCtrl
        layers.push(place_in_tab_bg(
            ly.chat_panel,
            tab_bg,
            size,
            SunkenFrame3D { thickness: 1.0, fill: Some(skin::TRANSLUCENT_BG) },
        ));
        let chat_content = self.view_chat_panel(sx, sy, font_norm);
        layers.push(place_in_tab_bg(
            ly.chat_panel,
            tab_bg,
            size,
            container(chat_content).padding([4.0 * sy, 6.0 * sx]).width(Length::Fill).height(Length::Fill),
        ));

        // 5. Bottom-right: UserListTabCtrl
        layers.push(place_in_tab_bg(
            ly.users_panel,
            tab_bg,
            size,
            SunkenFrame3D { thickness: 1.0, fill: Some(skin::TRANSLUCENT_BG) },
        ));
        let players_content = self.view_player_list(sx, sy);
        layers.push(place_in_tab_bg(
            ly.users_panel,
            tab_bg,
            size,
            container(players_content).padding([4.0 * sy, 6.0 * sx]).width(Length::Fill).height(Length::Fill),
        ));

        // 6. Optional Lobby Modal overlay (`GenericDialog.cfg` / `Dialog2.png`)
        self.push_active_lobby_modal(layers, size, sx, sy);
    }

    fn push_active_lobby_modal<R: UiRenderer + 'static>(
        &self,
        layers: &mut Vec<Element<'a, Message, R>>,
        size: Size,
        sx: f32,
        sy: f32,
    ) {
        if self.screen.lobby_modal != LobbyModal::None {
            layers.push(Element::new(backdrop::Backdrop));
        }
        match &self.screen.lobby_modal {
            LobbyModal::None => {}
            LobbyModal::ChooseRoom => self.push_room_picker(layers, size, sx, sy),
            LobbyModal::CreateRoom => self.push_create_room_modal(layers, size, sx, sy),
        }
    }

    /// Authentic `MainInternetTab.cfg` layout at `1024x768`: full-width `ServerListCtrl` on top,
    /// horizontal `UpDownSplit` bar with `Change Room` + room label + splitter arrows, `ChatCtrl` on
    /// bottom-left, and tabbed `UserListTabCtrl` (`Users` / `Friends` + `Whisper` / `Ignore`) on bottom-right.
    fn push_main_internet_tab_layers<R: UiRenderer + 'static>(
        &self,
        layers: &mut Vec<Element<'a, Message, R>>,
        size: Size,
        sx: f32,
        sy: f32,
    ) {
        let s = self.screen;
        let tab_bg = s.assets.skin.layout.root.tab_bg;
        let t = &s.snapshot.texts;
        let dy = s.split.dy();
        if s.split.maximized != Some(LobbyPane::Chat) {
            self.push_main_games(layers, size, sx, sy, dy);
        }
        // 2. Horizontal splitter bar (`y = 384..405`) with `Change Room` button + room label + up/down arrows
        layers.push(place_in_tab_bg(
            [9.0, 384.0 + dy, 1015.0, 405.0 + dy],
            tab_bg,
            size,
            SunkenFrame3D { thickness: 2.0, fill: None },
        ));
        let change_room_btn: Element<'a, Message, R> = self
            .screen
            .option_button(t.change_room.as_str(), sx, sy)
            .translucent(true)
            .single_line(true)
            .on_press(Message::ChangeRoom)
            .into();
        layers.push(place_in_tab_bg(
            [14.0, 388.0 + dy, 138.0, 403.0 + dy],
            tab_bg,
            size,
            ProbeWrap::new("lobby_change_room", t.change_room.clone(), change_room_btn),
        ));
        layers.push(place_in_tab_bg(
            [144.0, 387.0 + dy, 975.0, 403.0 + dy],
            tab_bg,
            size,
            // the room label (RoomLabelCtrl.cfg: BoldFont)
            s.lobby_text(s.current_room_label(), LobbyFontId::Bold, sy, Color::WHITE),
        ));
        let arrow_box = |key: &'static str, glyph: &'static str, pane: LobbyPane| -> Element<'a, Message, R> {
            let selected = s.split.maximized == Some(pane);
            let arrow = container(self.screen.label(glyph, LobbyFontId::Bold, sy, Color::from_rgb8(200, 200, 200)))
                .width(Length::Fill)
                .height(Length::Fill)
                .align_x(alignment::Horizontal::Center)
                .align_y(alignment::Vertical::Center)
                .style(move |_| container::Style {
                    background: Some(Color::from_rgba(0.0, 0.0, 0.0, 0.75).into()),
                    border: Border {
                        color: if selected { Color::WHITE } else { Color::from_rgb8(113, 111, 100) },
                        width: 1.0,
                        radius: 0.0.into(),
                    },
                    ..Default::default()
                });
            ProbeWrap::new(key, glyph.to_owned(), iced_widget::mouse_area(arrow).on_press(Message::TogglePane(pane)))
                .into()
        };
        layers.push(place_in_tab_bg(
            [979.0, 387.0 + dy, 996.0, 403.0 + dy],
            tab_bg,
            size,
            arrow_box("lobby_split_up", "^", LobbyPane::Chat),
        ));
        layers.push(place_in_tab_bg(
            [996.0, 387.0 + dy, 1013.0, 403.0 + dy],
            tab_bg,
            size,
            arrow_box("lobby_split_down", "v", LobbyPane::Games),
        ));

        if s.split.maximized != Some(LobbyPane::Games) {
            self.push_main_chat(layers, size, sx, sy, dy);
        }
        layers.push(place_in_tab_bg(tab_bg, tab_bg, size, Element::new(s.split)));
        self.push_active_lobby_modal(layers, size, sx, sy);
    }

    fn push_main_games<R: UiRenderer + 'static>(
        &self,
        layers: &mut Vec<Element<'a, Message, R>>,
        size: Size,
        sx: f32,
        sy: f32,
        dy: f32,
    ) {
        let s = self.screen;
        let skin = &s.assets.skin;
        let tab_bg = skin.layout.root.tab_bg;
        let lan = &skin.layout.lan;
        let t = &s.snapshot.texts;

        // 1. Top `ServerListCtrl`: 2px sunken translucent frame + 7-column header + game rows
        layers.push(place_in_tab_bg(
            [9.0, 104.0, 1015.0, 330.0 + dy],
            tab_bg,
            size,
            SunkenFrame3D { thickness: 2.0, fill: Some(skin::TRANSLUCENT_BG) },
        ));
        layers.push(place_in_tab_bg([11.0, 106.0, 1013.0, 156.0], tab_bg, size, self.view_main_server_header(sx, sy)));
        // the Skill header's own 1-pixel rule down its left side, through the filter row (`ServerListCtrl.cfg`)
        let skill_x = 11.0 + lan.col_icon_w;
        layers.push(place_in_tab_bg(
            [skill_x, 106.0, skill_x + 1.0, 156.0],
            tab_bg,
            size,
            container(Space::new().width(Length::Fill).height(Length::Fill))
                .width(Length::Fill)
                .height(Length::Fill)
                .style(|_| container::Style { background: Some(Color::WHITE.into()), ..Default::default() }),
        ));

        let visible = s.snapshot.filtered_games();
        let mut rows_col = column![].spacing(2.0 * sy).width(Length::Fill);
        for (vis_idx, (orig_idx, game)) in visible.iter().enumerate() {
            let selected = s.snapshot.selected_game == Some(*orig_idx);
            let info = info::Row {
                target: info::Target { server: Server::Internet(game.id), name: game.name.clone() },
                joinable: s.snapshot.staging_tab.is_none() && game.is_joinable(),
                details: &game.details,
                map: &game.map_type,
                labels: &t.game_info,
                menu: &s.game_menu,
                skin,
                scale: [sx, sy],
                message: Message::GameInfo,
            };
            let name_lbl = if game.has_password { format!("* {}", game.name) } else { game.name.clone() };
            // Match the LAN browser's narrow Skill column with the lobby's own 16px icons.
            let skill: Element<'a, Message, R> = match game.skill_level {
                n @ 1..=4 => image(skin.skill_icons[usize::from(n) - 1].clone())
                    .width(16.0 * sx)
                    .height(16.0 * sy)
                    .content_fit(iced_core::ContentFit::Contain)
                    .into(),
                _ => Space::new().into(),
            };
            let r = row![
                info.toggle(
                    container(
                        image(if game.details.show {
                            skin.game_open_icon.clone()
                        } else {
                            skin.game_closed_icon.clone()
                        })
                        .width(16. * sx)
                        .height(16. * sy)
                        .content_fit(iced_core::ContentFit::Contain)
                    )
                    .width(Length::Fixed(lan.col_icon_w * sx))
                    .align_x(alignment::Horizontal::Center)
                    .into(),
                    vis_idx == 0
                ),
                container(skill).align_x(alignment::Horizontal::Center).width(Length::Fixed(lan.col_skill_w * sx)),
                container(self.screen.label(
                    &name_lbl,
                    if selected { LobbyFontId::Bold } else { LobbyFontId::Default },
                    sy,
                    Color::WHITE
                ))
                .width(Length::Fill)
                .clip(true),
                container(self.screen.label(&game.starting_epoch, LobbyFontId::Default, sy, Color::WHITE))
                    .width(Length::Fixed(150.0 * sx))
                    .clip(true),
                container(self.screen.label(&game.map_type, LobbyFontId::Default, sy, Color::WHITE))
                    .width(Length::Fixed(150.0 * sx))
                    .clip(true),
                container(self.screen.label(&game.players_label(), LobbyFontId::Default, sy, Color::WHITE))
                    .width(Length::Fixed(lan.col_players_w * sx))
                    .clip(true),
                container(self.screen.label(&game.ping_label(&t.game_info), LobbyFontId::Default, sy, MUTED_TEXT))
                    .width(Length::Fixed(lan.col_ping_w * sx))
                    .clip(true),
            ]
            .align_y(alignment::Vertical::Center)
            .padding([3.0 * sy, 4.0 * sx]);
            let btn: Element<'a, Message, R> = info
                .button(r, Message::SelectGame(*orig_idx), selected)
                .style(row_button_style(selected, vis_idx % 2 == 1))
                .into();
            let item: Element<'a, Message, R> = if let Some(&key) = GAME_ROW_KEYS.get(vis_idx) {
                ProbeWrap::new(key, game.name.clone(), btn).into()
            } else {
                btn
            };
            rows_col = rows_col.push(info.wrap(vis_idx == 0, item));
        }
        layers.push(place_in_tab_bg(
            [11.0, 156.0, 1013.0, 328.0 + dy],
            tab_bg,
            size,
            scrollable(rows_col).width(Length::Fill).height(Length::Fill),
        ));

        // Bottom-left `Games: 0 (0)` summary + Join Game / Host Game / Refresh List buttons
        let pending = s.snapshot.pending_pings;
        let (refresh, summary) = t.server_labels.status(
            pending,
            &t.refresh_list,
            &t.list_summary,
            visible.len(),
            &s.snapshot.games.len().to_string(),
        );
        // the summary label's text (DefaultFont) 2 below the label's top, as on the LAN screen
        layers.push(place_in_tab_bg(
            [14.0, 360.0 + dy, 180.0, 378.0 + dy],
            tab_bg,
            size,
            container(s.lobby_text(&summary, LobbyFontId::Default, sy, Color::WHITE))
                .padding(iced_core::Padding { top: (2.0 * sy).round(), ..iced_core::Padding::ZERO }),
        ));

        let can_join = s.snapshot.staging_tab.is_none()
            && s.snapshot.selected_game.and_then(|i| s.snapshot.games.get(i)).is_some_and(LobbyGameRow::is_joinable);
        let join_btn: Element<'a, Message, R> = ProbeWrap::new(
            "lobby_game_join",
            t.join_game.clone(),
            self.screen
                .option_button(t.join_game.as_str(), sx, sy)
                .translucent(true)
                .disabled(!can_join)
                .on_press_maybe(can_join.then_some(Message::JoinSelectedGame)),
        )
        .into();
        let host_btn: Element<'a, Message, R> = ProbeWrap::new(
            "lobby_game_host",
            t.host_game.clone(),
            self.screen
                .option_button(t.host_game.as_str(), sx, sy)
                .translucent(true)
                .disabled(s.snapshot.staging_tab.is_some())
                .on_press_maybe(s.snapshot.staging_tab.is_none().then_some(Message::HostGame)),
        )
        .into();
        let refresh_btn: Element<'a, Message, R> = ProbeWrap::new(
            "lobby_game_refresh",
            refresh,
            self.screen.option_button(refresh, sx, sy).translucent(true).on_press(if pending == 0 {
                Message::RefreshGames
            } else {
                Message::StopRefresh
            }),
        )
        .into();
        layers.push(place_in_tab_bg([545.0, 335.0 + dy, 685.0, 375.0 + dy], tab_bg, size, join_btn));
        layers.push(place_in_tab_bg([705.0, 335.0 + dy, 845.0, 375.0 + dy], tab_bg, size, host_btn));
        layers.push(place_in_tab_bg([865.0, 335.0 + dy, 1005.0, 375.0 + dy], tab_bg, size, refresh_btn));
    }

    /// Both lobby layouts put the timestamp next to a wrapped message. Account for the fixed
    /// borders of the root tab, panel padding and scrollbar before measuring the text.
    fn chat_lines<R: UiRenderer + 'static>(
        &self,
        sx: f32,
        sy: f32,
        panel_width: f32,
        padding: f32,
    ) -> Element<'a, Message, R> {
        let s = self.screen;
        let tab = s.assets.skin.layout.root.tab_bg;
        let tab_width = tab[2] - tab[0];
        let scale = (tab_width + (sx - 1.0) * DESIGN.width) / tab_width;
        let available = panel_width * scale - padding * sx - 12.0;
        let font = s.assets.fonts.get(LobbyFontId::Default);
        let metrics = s.fonts.get(super::toolkit_text::Face::Sans, font.px(sy), font.bold);
        let mut lines = column![].spacing(2.0 * sy).width(Length::Fill);
        for entry in s.snapshot.filtered_chat() {
            let stamp = if entry.timestamp.is_empty() { String::new() } else { format!("[{}] ", entry.timestamp) };
            let stamp_width = metrics
                .as_ref()
                .map_or_else(|| stamp.chars().count() as f32 * font.px(sy) as f32, |f| f.measure(&stamp) as f32);
            let width = (available - stamp_width).max(1.);
            let message = s.snapshot.texts.chat_line(entry);
            lines = lines.push(row![
                s.label(&stamp, LobbyFontId::Default, sy, TIMESTAMP_COLOR),
                s.paragraph(&message, LobbyFontId::Default, sy, entry.channel.color(), width, false),
            ]);
        }
        lines.into()
    }

    fn push_main_chat<R: UiRenderer + 'static>(
        &self,
        layers: &mut Vec<Element<'a, Message, R>>,
        size: Size,
        sx: f32,
        sy: f32,
        dy: f32,
    ) {
        let s = self.screen;
        let dx = f32::from(s.split.x);
        let skin = &s.assets.skin;
        let tab_bg = skin.layout.root.tab_bg;
        let t = &s.snapshot.texts;
        let font_norm = theme::sans(iced_core::font::Weight::Normal);

        // 3. Bottom-left `ChatCtrl`: 2px sunken translucent log + bottom input bar & `Send` button
        layers.push(place_in_tab_bg(
            [9.0, 410.0 + dy, 758.0 + dx, 657.0],
            tab_bg,
            size,
            SunkenFrame3D { thickness: 2.0, fill: Some(skin::TRANSLUCENT_BG) },
        ));
        let lines = self.chat_lines::<R>(sx, sy, 745.0 + dx, 12.0);
        layers.push(place_in_tab_bg(
            [11.0, 412.0 + dy, 756.0 + dx, 655.0],
            tab_bg,
            size,
            container(scrollable(lines).anchor_bottom().width(Length::Fill).height(Length::Fill))
                .padding([4.0 * sy, 6.0 * sx])
                .width(Length::Fill)
                .height(Length::Fill),
        ));
        layers.push(place_in_tab_bg(
            [9.0, 662.0, 758.0 + dx, 687.0],
            tab_bg,
            size,
            SunkenFrame3D { thickness: 2.0, fill: Some(skin::TRANSLUCENT_BG) },
        ));
        let chat_edit = text_input("", &s.chat_input.value)
            .on_input(Message::ChatInputChanged)
            .on_submit(Message::SendChat)
            .size((11.5 * sy).max(9.0))
            .font(font_norm)
            .padding([2.0 * sy, 6.0 * sx])
            .style(|_, _| text_input::Style {
                background: iced_core::Background::Color(Color::TRANSPARENT),
                border: Border::default(),
                icon: Color::WHITE,
                placeholder: MUTED_TEXT,
                value: Color::WHITE,
                selection: Color::from_rgb8(49, 106, 197),
            });
        layers.push(place_in_tab_bg(
            [11.0, 664.0, 695.0 + dx, 685.0],
            tab_bg,
            size,
            ProbeWrap::new(
                "lobby_chat_input",
                s.chat_input.value.clone(),
                with_history(chat_edit, Message::RecallChat),
            ),
        ));
        let send_btn: Element<'a, Message, R> = ProbeWrap::new(
            "lobby_chat_send",
            t.send.clone(),
            self.screen
                .option_button(t.send.as_str(), sx, sy)
                .translucent(true)
                .single_line(true)
                .disabled(s.chat_input.value.trim().is_empty())
                .on_press(Message::SendChat),
        )
        .into();
        layers.push(place_in_tab_bg([696.0 + dx, 664.0, 756.0 + dx, 685.0], tab_bg, size, send_btn));

        // 4. Bottom-right `UserListTabCtrl`: `Users` / `Friends` tabs + `tab_border` + user list + `Whisper` / `Ignore`
        //    (measured at 1024 x 768: the tabs 29 tall, the border and the list under them)
        let selected = s.friends.open;
        for active in [false, true] {
            if active {
                layers.push(place_in_tab_bg(
                    [768.0 + dx, 438.0 + dy, 1015.0, 687.0],
                    tab_bg,
                    size,
                    NineSlicePanel::new(skin.tab_border.clone(), sx, sy),
                ));
            }
            let friends = active == selected;
            let (left, right) = if friends { (848.0, 929.0) } else { (768.0, 847.0) };
            layers.push(place_in_tab_bg(
                [left + dx, if active { 410.0 + dy } else { 412.0 + dy }, right + dx, 439.0 + dy],
                tab_bg,
                size,
                self.friend_tab(friends, sx, sy),
            ));
        }

        if let Some(panel) = self.side_panel(sx, sy) {
            layers.push(place_in_tab_bg([773.0 + dx, 443.0 + dy, 1009.0, 681.0], tab_bg, size, panel));
            return;
        }
        layers.push(place_in_tab_bg(
            [773.0 + dx, 443.0 + dy, 1009.0, 648.0],
            tab_bg,
            size,
            SunkenFrame3D { thickness: 2.0, fill: Some(skin::TRANSLUCENT_BG) },
        ));
        let mut p_col = column![].spacing(2.0 * sy).width(Length::Fill);
        for (idx, p) in s.snapshot.players.iter().enumerate() {
            let selected = s.snapshot.selected_player == Some(idx);
            let p_row = row![container(self.screen.label(
                &p.name,
                if selected || p.is_local { LobbyFontId::Bold } else { LobbyFontId::Default },
                sy,
                Color::WHITE
            ))]
            .padding([3.0 * sy, 5.0 * sx]);
            let btn: Element<'a, Message, R> = button(p_row)
                .on_press(Message::SelectPlayer(p.into()))
                .width(Length::Fill)
                .padding(0)
                .style(row_button_style(selected, idx % 2 == 1))
                .into();
            p_col = p_col.push(self.player_target(p, btn));
        }
        layers.push(place_in_tab_bg(
            [775.0 + dx, 445.0 + dy, 1007.0, 646.0],
            tab_bg,
            size,
            scrollable(p_col).width(Length::Fill).height(Length::Fill),
        ));

        let has_remote_target = s.selected_player().is_some_and(|p| !p.is_local);
        let ignore_label = if s.selected_player().is_some_and(|p| p.is_ignored) { &t.unignore } else { &t.ignore };
        let whisper_btn: Element<'a, Message, R> = ProbeWrap::new(
            "lobby_player_whisper",
            t.whisper.clone(),
            self.screen
                .option_button(t.whisper.as_str(), sx, sy)
                .translucent(true)
                .disabled(!has_remote_target)
                .on_press_maybe(has_remote_target.then_some(Message::PrepareWhisperSelected)),
        )
        .into();
        let ignore_btn: Element<'a, Message, R> = ProbeWrap::new(
            "lobby_player_ignore",
            ignore_label.clone(),
            self.screen
                .option_button(ignore_label.as_str(), sx, sy)
                .translucent(true)
                .disabled(!has_remote_target)
                .on_press_maybe(has_remote_target.then_some(Message::ToggleIgnoreSelected)),
        )
        .into();
        layers.push(place_in_tab_bg([803.0 + dx * 0.5, 653.0, 885.0 + dx * 0.5, 681.0], tab_bg, size, whisper_btn));
        layers.push(place_in_tab_bg([890.0 + dx * 0.5, 653.0, 978.0 + dx * 0.5, 681.0], tab_bg, size, ignore_btn));
    }

    fn view_main_server_header<R: UiRenderer + 'static>(&self, sx: f32, sy: f32) -> Element<'a, Message, R> {
        let s = self.screen;
        let t = &s.snapshot.texts;
        let skin = &s.assets.skin;
        let lan = &skin.layout.lan;
        let header = server_list::Header {
            filters: &s.snapshot.server_list,
            labels: &t.server_labels,
            skin,
            scale: [sx, sy],
            message: Message::ServerList,
        };
        let col_cell = |col: Column, label: &str, w: Length| -> Element<'a, Message, R> {
            let title = header.filters.title(col, label);
            let hdr_bg = NineSlicePanel::new(skin.header_button.frames[0].clone(), 1.0, 1.0);
            // the header button's text (DefaultFont) 12 in and 6 down, as on the LAN screen's list
            let hdr_lbl = container(s.lobby_text(&title, LobbyFontId::Default, sy, Color::WHITE))
                .width(Length::Fill)
                .height(Length::Fill)
                .clip(true)
                .padding(iced_core::Padding {
                    left: (12.0 * sx).round(),
                    top: (6.0 * sy).round(),
                    ..iced_core::Padding::ZERO
                });
            let top_btn = container(Stack::new().push(hdr_bg).push(hdr_lbl))
                .width(Length::Fill)
                .height(Length::Fixed(27.0 * sy))
                .style(|_| container::Style { background: Some(skin::TRANSLUCENT_BG.into()), ..Default::default() });
            header.cell(col, label, w, top_btn.into())
        };

        let cols = row![
            col_cell(Column::Icon, &t.icon_name, Length::Fixed(lan.col_icon_w * sx)),
            col_cell(Column::Skill, &t.skill, Length::Fixed(lan.col_skill_w * sx)),
            col_cell(Column::Name, &t.game_name, Length::Fill),
            col_cell(Column::Epoch, &t.starting_epoch, Length::Fixed(150.0 * sx)),
            col_cell(Column::MapType, &t.map_type, Length::Fixed(150.0 * sx)),
            col_cell(Column::Players, &t.players, Length::Fixed(lan.col_players_w * sx)),
            col_cell(Column::Ping, &t.ping, Length::Fixed(lan.col_ping_w * sx)),
            Space::new().width(Length::Fixed(4.0 * sx)),
        ]
        .width(Length::Fill)
        .height(Length::Fill);

        container(cols)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(|_| container::Style {
                border: Border { color: Color::WHITE, width: 1.0, radius: 0.0.into() },
                ..Default::default()
            })
            .into()
    }

    fn view_room_list<R: UiRenderer + 'static>(&self, sx: f32, sy: f32) -> Element<'a, Message, R> {
        let s = self.screen;
        let mut col = column![].spacing(2.0 * sy).width(Length::Fill);
        for (idx, room) in s.snapshot.rooms.iter().enumerate() {
            let selected = s.snapshot.selected_room == Some(idx);
            let label = if room.has_password { format!("* {}", room.name) } else { room.name.clone() };
            let r_row = row![
                container(self.screen.label(
                    &label,
                    if selected { LobbyFontId::Bold } else { LobbyFontId::Default },
                    sy,
                    Color::WHITE
                ))
                .width(Length::Fill),
                self.screen.label(&format!("{}", room.user_count), LobbyFontId::Default, sy, SUBHEADER_COLOR),
            ]
            .padding([3.0 * sy, 5.0 * sx])
            .align_y(alignment::Vertical::Center);

            let btn: Element<'a, Message, R> = button(r_row)
                .on_press(Message::SelectRoom(room.id, room.name.clone()))
                .width(Length::Fill)
                .padding(0)
                .style(row_button_style(selected, idx % 2 == 1))
                .into();
            let item: Element<'a, Message, R> = if let Some(&key) = ROOM_ROW_KEYS.get(idx) {
                ProbeWrap::new(key, room.name.clone(), btn).into()
            } else {
                btn
            };
            col = col.push(item);
        }

        let create_btn: Element<'a, Message, R> = ProbeWrap::new(
            "lobby_room_create",
            s.snapshot.texts.create_room.clone(),
            self.screen
                .option_button(s.snapshot.texts.create_room.as_str(), sx, sy)
                .translucent(true)
                .on_press(Message::OpenCreateRoomModal),
        )
        .into();

        column![
            self.screen.label(&s.snapshot.texts.rooms_title, LobbyFontId::Bold, sy, LOGIN_TITLE_COLOR),
            Space::new().height(4.0 * sy),
            scrollable(col).width(Length::Fill).height(Length::Fill),
            Space::new().height(4.0 * sy),
            container(create_btn).width(Length::Fill).height(Length::Fixed(26.0 * sy)),
        ]
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }

    fn view_game_list<R: UiRenderer + 'static>(&self, sx: f32, sy: f32) -> Element<'a, Message, R> {
        let s = self.screen;
        let skin = &s.assets.skin;
        let t = &s.snapshot.texts;
        let visible = s.snapshot.filtered_games();
        let hdr_px = (11.0 * sy).round().clamp(8.5, 14.0);

        let filter_btn = |f: GameFilter, key: &'static str, label: &'a str| -> Element<'a, Message, R> {
            let active = s.snapshot.game_filter == f;
            ProbeWrap::new(
                key,
                label,
                self.screen
                    .option_button(label, sx, sy)
                    .translucent(true)
                    .active(active)
                    .on_press(Message::SetGameFilter(f)),
            )
            .into()
        };

        let filter_name = match s.snapshot.game_filter {
            GameFilter::All => &t.no_filter,
            GameFilter::OpenOnly => &t.open_filter,
        };
        let filter_inner =
            filter_name.strip_prefix('(').and_then(|inner| inner.strip_suffix(')')).unwrap_or(filter_name);
        let pending = s.snapshot.pending_pings;
        let (refresh, summary) =
            t.server_labels.status(pending, &t.refresh, &t.list_summary, visible.len(), filter_inner);
        let title_bar = row![
            self.screen.label(&summary, LobbyFontId::Bold, sy, LOGIN_TITLE_COLOR),
            Space::new().width(Length::Fill),
            container(filter_btn(GameFilter::All, "lobby_filter_all", &t.no_filter))
                .width(Length::Fixed(84.0 * sx))
                .height(Length::Fixed(22.0 * sy)),
            Space::new().width(6.0 * sx),
            container(filter_btn(GameFilter::OpenOnly, "lobby_filter_open", &t.open_filter))
                .width(Length::Fixed(68.0 * sx))
                .height(Length::Fixed(22.0 * sy)),
        ]
        .align_y(alignment::Vertical::Center);

        let hdr_cell = |col: Column, label: &'a str, portion: u16| -> Element<'a, Message, R> {
            let title = s.snapshot.server_list.title(col, label);
            container(
                LobbyButton::new(skin.header_button.clone(), title, hdr_px, sx, sy)
                    .on_press(Message::ServerList(server_list::Edit::Sort(col))),
            )
            .width(Length::FillPortion(portion))
            .height(Length::Fixed(22.0 * sy))
            .into()
        };
        let header = row![
            hdr_cell(Column::Name, t.game_name.as_str(), 4),
            hdr_cell(Column::Players, t.players.as_str(), 2),
            hdr_cell(Column::Skill, t.skill.as_str(), 2),
            hdr_cell(Column::Status, t.status_title.as_str(), 3),
            hdr_cell(Column::Ping, t.ping.as_str(), 1),
        ]
        .width(Length::Fill);

        // Status is a complete localized sentence. Give it a quarter of the row,
        // reserving the two horizontal insets and space for the scrollbar.
        let panel = skin.layout.internet.games_panel;
        let status_width = (panel[2] - panel[0] - 40.0) * sx / 4.0;
        let mut rows_col = column![].spacing(2.0 * sy).width(Length::Fill);
        for (vis_idx, (orig_idx, game)) in visible.into_iter().enumerate() {
            let selected = s.snapshot.selected_game == Some(orig_idx);
            let info = info::Row {
                target: info::Target { server: Server::Internet(game.id), name: game.name.clone() },
                joinable: s.snapshot.staging_tab.is_none() && game.is_joinable(),
                details: &game.details,
                map: &game.map_type,
                labels: &t.game_info,
                menu: &s.game_menu,
                skin,
                scale: [sx, sy],
                message: Message::GameInfo,
            };
            let name_lbl = if game.has_password { format!("* {}", game.name) } else { game.name.clone() };
            let r = row![
                container(self.screen.label(
                    &name_lbl,
                    if selected { LobbyFontId::Bold } else { LobbyFontId::Default },
                    sy,
                    Color::WHITE
                ))
                .width(Length::FillPortion(4))
                .clip(true),
                container(self.screen.label(&game.players_label(), LobbyFontId::Default, sy, Color::WHITE))
                    .width(Length::FillPortion(2))
                    .clip(true),
                container(self.screen.label(t.skill_level(game.skill_level), LobbyFontId::Default, sy, MUTED_TEXT))
                    .width(Length::FillPortion(2))
                    .clip(true),
                container(self.screen.paragraph(
                    t.game_status(game.status),
                    LobbyFontId::Bold,
                    sy,
                    game.status.color(),
                    status_width,
                    false
                ))
                .width(Length::FillPortion(3))
                .clip(true),
                container(self.screen.label(&game.ping_label(&t.game_info), LobbyFontId::Default, sy, MUTED_TEXT))
                    .width(Length::FillPortion(1))
                    .clip(true),
            ]
            .align_y(alignment::Vertical::Center)
            .padding([3.0 * sy, 6.0 * sx]);

            let btn: Element<'a, Message, R> = info
                .button(r, Message::SelectGame(orig_idx), selected)
                .style(row_button_style(selected, vis_idx % 2 == 1))
                .into();
            let item: Element<'a, Message, R> = if let Some(&key) = GAME_ROW_KEYS.get(vis_idx) {
                ProbeWrap::new(key, game.name.clone(), btn).into()
            } else {
                btn
            };
            rows_col = rows_col.push(info.wrap(vis_idx == 0, item));
        }

        let can_join = s.snapshot.staging_tab.is_none()
            && s.snapshot.selected_game.and_then(|i| s.snapshot.games.get(i)).is_some_and(LobbyGameRow::is_joinable);
        let join_btn: Element<'a, Message, R> = ProbeWrap::new(
            "lobby_game_join",
            t.join_game.clone(),
            self.screen
                .option_button(t.join_game.as_str(), sx, sy)
                .translucent(true)
                .disabled(!can_join)
                .on_press_maybe(can_join.then_some(Message::JoinSelectedGame)),
        )
        .into();
        let host_btn: Element<'a, Message, R> = ProbeWrap::new(
            "lobby_game_host",
            t.host_game.clone(),
            self.screen
                .option_button(t.host_game.as_str(), sx, sy)
                .translucent(true)
                .disabled(s.snapshot.staging_tab.is_some())
                .on_press_maybe(s.snapshot.staging_tab.is_none().then_some(Message::HostGame)),
        )
        .into();
        let refresh_btn: Element<'a, Message, R> = ProbeWrap::new(
            "lobby_game_refresh",
            refresh,
            self.screen.option_button(refresh, sx, sy).translucent(true).on_press(if pending == 0 {
                Message::RefreshGames
            } else {
                Message::StopRefresh
            }),
        )
        .into();

        column![
            title_bar,
            Space::new().height(4.0 * sy),
            header,
            Space::new().height(2.0 * sy),
            scrollable(rows_col).width(Length::Fill).height(Length::Fill),
            Space::new().height(4.0 * sy),
            row![
                Space::new().width(Length::Fill),
                container(join_btn).width(Length::Fixed(128.0 * sx)).height(Length::Fixed(28.0 * sy)),
                Space::new().width(10.0 * sx),
                container(host_btn).width(Length::Fixed(128.0 * sx)).height(Length::Fixed(28.0 * sy)),
                Space::new().width(10.0 * sx),
                container(refresh_btn).width(Length::Fixed(128.0 * sx)).height(Length::Fixed(28.0 * sy)),
            ],
        ]
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }

    fn view_player_list<R: UiRenderer + 'static>(&self, sx: f32, sy: f32) -> Element<'a, Message, R> {
        let s = self.screen;
        let tabs = row![self.friend_tab(false, sx, sy), self.friend_tab(true, sx, sy)]
            .height(Length::Fixed(24.0 * sy))
            .width(Length::Fill);
        if let Some(panel) = self.side_panel(sx, sy) {
            return column![tabs, panel].spacing(4.0 * sy).height(Length::Fill).into();
        }
        let mut col = column![].spacing(2.0 * sy).width(Length::Fill);
        for (idx, p) in s.snapshot.players.iter().enumerate() {
            let selected = s.snapshot.selected_player == Some(idx);
            let badges = p.badges(&s.snapshot.texts);
            let name_color = if p.is_moderator {
                BADGE_MOD_COLOR
            } else if p.is_friend {
                BADGE_FRIEND_COLOR
            } else if p.is_ignored || p.is_muted {
                MUTED_TEXT
            } else {
                Color::WHITE
            };
            let label = if badges.is_empty() { p.name.clone() } else { format!("{} {badges}", p.name) };
            let p_row = row![container(self.screen.label(
                &label,
                if selected || p.is_local { LobbyFontId::Bold } else { LobbyFontId::Default },
                sy,
                name_color
            ))]
            .padding([3.0 * sy, 5.0 * sx]);

            let btn: Element<'a, Message, R> = button(p_row)
                .on_press(Message::SelectPlayer(p.into()))
                .width(Length::Fill)
                .padding(0)
                .style(row_button_style(selected, idx % 2 == 1))
                .into();
            let btn = self.player_target(p, btn);
            let item: Element<'a, Message, R> = if let Some(&key) = PLAYER_ROW_KEYS.get(idx) {
                ProbeWrap::new(key, p.name.clone(), btn).into()
            } else {
                btn
            };
            col = col.push(item);
        }

        let has_remote_target = s.selected_player().is_some_and(|p| !p.is_local);
        let t = &s.snapshot.texts;
        let ignore_label = if s.selected_player().is_some_and(|p| p.is_ignored) { &t.unignore } else { &t.ignore };
        let opt_btn = |key: &'static str, label: &'a str, msg: Option<Message>| -> Element<'a, Message, R> {
            ProbeWrap::new(
                key,
                label,
                self.screen.option_button(label, sx, sy).translucent(true).disabled(msg.is_none()).on_press_maybe(msg),
            )
            .into()
        };

        let whisper_btn = opt_btn(
            "lobby_player_whisper",
            t.whisper.as_str(),
            has_remote_target.then_some(Message::PrepareWhisperSelected),
        );
        let friend_btn = opt_btn(
            "lobby_player_friend",
            t.add_friend.as_str(),
            has_remote_target.then_some(Message::AddSelectedFriend),
        );
        let ignore_btn = opt_btn(
            "lobby_player_ignore",
            ignore_label.as_str(),
            has_remote_target.then_some(Message::ToggleIgnoreSelected),
        );

        let action_rows = column![
            row![
                container(whisper_btn).width(Length::Fill).height(Length::Fixed(22.0 * sy)),
                Space::new().width(4.0 * sx),
                container(friend_btn).width(Length::Fill).height(Length::Fixed(22.0 * sy)),
            ],
            Space::new().height(3.0 * sy),
            row![
                container(ignore_btn).width(Length::Fill).height(Length::Fixed(22.0 * sy)),
                Space::new().width(4.0 * sx),
                Space::new().width(Length::Fill),
            ],
        ];

        column![
            tabs,
            Space::new().height(4.0 * sy),
            scrollable(col).width(Length::Fill).height(Length::Fill),
            Space::new().height(4.0 * sy),
            action_rows,
        ]
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }

    fn view_chat_panel<R: UiRenderer + 'static>(&self, sx: f32, sy: f32, font_norm: Font) -> Element<'a, Message, R> {
        let s = self.screen;
        let t = &s.snapshot.texts;
        let chan_btn = |ch: Option<ChatChannel>, key: &'static str| -> Element<'a, Message, R> {
            let active = s.snapshot.chat_filter == ch;
            let label = t.channel(ch);
            ProbeWrap::new(
                key,
                label,
                self.screen
                    .option_button(label, sx, sy)
                    .translucent(true)
                    .active(active)
                    .on_press(Message::SetChatFilter(ch)),
            )
            .into()
        };

        let header = row![
            container(chan_btn(None, "lobby_chat_all"))
                .width(Length::Fixed(96.0 * sx))
                .height(Length::Fixed(22.0 * sy)),
            Space::new().width(4.0 * sx),
            container(chan_btn(Some(ChatChannel::Room), "lobby_chat_room"))
                .width(Length::Fixed(62.0 * sx))
                .height(Length::Fixed(22.0 * sy)),
            Space::new().width(4.0 * sx),
            container(chan_btn(Some(ChatChannel::Whisper), "lobby_chat_whisper"))
                .width(Length::Fixed(78.0 * sx))
                .height(Length::Fixed(22.0 * sy)),
            Space::new().width(4.0 * sx),
            container(chan_btn(Some(ChatChannel::System), "lobby_chat_system"))
                .width(Length::Fixed(68.0 * sx))
                .height(Length::Fixed(22.0 * sy)),
        ]
        .align_y(alignment::Vertical::Center);

        let panel = s.assets.skin.layout.internet.chat_panel;
        let lines = self.chat_lines::<R>(sx, sy, panel[2] - panel[0], 24.0);

        let log_box: Element<'a, Message, R> = Stack::with_children(vec![
            Element::from(SunkenFrame3D { thickness: 1.0, fill: None }),
            container(scrollable(lines).anchor_bottom().width(Length::Fill).height(Length::Fill))
                .padding([4.0 * sy, 6.0 * sx])
                .width(Length::Fill)
                .height(Length::Fill)
                .into(),
        ])
        .width(Length::Fill)
        .height(Length::Fill)
        .into();

        let chat_edit = text_input("", &s.chat_input.value)
            .on_input(Message::ChatInputChanged)
            .on_submit(Message::SendChat)
            .size((11.5 * sy).max(9.0))
            .font(font_norm)
            .padding([4.0 * sy, 6.0 * sx])
            .style(input_style);
        let chat_edit_probed: Element<'a, Message, R> = ProbeWrap::new(
            "lobby_chat_input",
            s.chat_input.value.clone(),
            with_history(chat_edit, Message::RecallChat),
        )
        .into();
        let send_btn: Element<'a, Message, R> = ProbeWrap::new(
            "lobby_chat_send",
            t.send.clone(),
            self.screen.option_button(t.send.as_str(), sx, sy).translucent(true).on_press(Message::SendChat),
        )
        .into();

        column![
            header,
            Space::new().height(4.0 * sy),
            log_box,
            Space::new().height(4.0 * sy),
            row![
                container(chat_edit_probed).width(Length::Fill).height(Length::Fixed(24.0 * sy)),
                Space::new().width(6.0 * sx),
                container(send_btn).width(Length::Fixed(76.0 * sx)).height(Length::Fixed(24.0 * sy)),
            ]
            .align_y(alignment::Vertical::Center),
        ]
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }

    fn push_create_room_modal<R: UiRenderer + 'static>(
        &self,
        layers: &mut Vec<Element<'a, Message, R>>,
        size: Size,
        sx: f32,
        sy: f32,
    ) {
        let s = self.screen;
        let skin = &s.assets.skin;
        let modal_rect = skin.layout.internet.lobby_modal;
        let f = &s.create_room_form;
        let t = &s.snapshot.texts;
        let font_norm = theme::sans(iced_core::font::Weight::Normal);

        layers.push(place_design(modal_rect, size, NineSlicePanel::new(skin.dialog_back.clone(), sx, sy)));

        let close_x: Element<'a, Message, R> =
            LobbySpriteButton::new(skin.close_button.clone(), Some(Message::CancelLobbyModal)).into();

        let name_in = text_input("", &f.name)
            .on_input(Message::CreateRoomNameChanged)
            .on_submit(Message::ConfirmCreateRoom)
            .size((12.0 * sy).max(9.0))
            .font(font_norm)
            .padding([4.0 * sy, 6.0 * sx])
            .style(input_style);
        let name_probed: Element<'a, Message, R> =
            ProbeWrap::new("lobby_create_room_name", f.name.clone(), name_in).into();

        let pw_toggle: Element<'a, Message, R> = ProbeWrap::new(
            "lobby_create_room_pw_toggle",
            t.password_protect.clone(),
            LobbyCheck::new(
                skin.checkbox.clone(),
                f.password_protected,
                t.password_protect.as_str(),
                (12.0 * sy).max(9.0),
                sx,
                sy,
            )
            .lobby_font(&s.fonts, s.assets.fonts.get(LobbyFontId::Default), sy)
            .on_press_maybe(Some(Message::ToggleCreateRoomPassword)),
        )
        .into();

        let pw_in = text_input("", &f.password)
            .secure(true)
            .on_input_maybe(f.password_protected.then_some(Message::CreateRoomPasswordChanged))
            .on_submit_maybe(f.password_protected.then_some(Message::ConfirmCreateRoom))
            .size((12.0 * sy).max(9.0))
            .font(font_norm)
            .padding([4.0 * sy, 6.0 * sx])
            .style(input_style);
        let pw_probed: Element<'a, Message, R> =
            ProbeWrap::new("lobby_create_room_pw", "*".repeat(f.password.len()), pw_in).into();

        let error_line: Element<'a, Message, R> = match f.error {
            Some(e) => self.screen.label(t.error(e), LobbyFontId::Bold, sy, ERROR_RED),
            None => Space::new().height(14.0 * sy).into(),
        };

        let confirm_btn: Element<'a, Message, R> = ProbeWrap::new(
            "lobby_create_room_confirm",
            t.create.clone(),
            self.screen.option_button(t.create.as_str(), sx, sy).translucent(true).on_press(Message::ConfirmCreateRoom),
        )
        .into();
        let cancel_btn: Element<'a, Message, R> = ProbeWrap::new(
            "lobby_create_room_cancel",
            t.cancel.clone(),
            self.screen.option_button(t.cancel.as_str(), sx, sy).translucent(true).on_press(Message::CancelLobbyModal),
        )
        .into();

        let body = column![
            row![
                container(self.screen.label(&t.create_room_title, LobbyFontId::Bold, sy, LOGIN_TITLE_COLOR))
                    .width(Length::Fill),
                container(close_x).width(Length::Fixed(20.0 * sx)).height(Length::Fixed(20.0 * sy)),
            ]
            .align_y(alignment::Vertical::Center),
            Space::new().height(4.0 * sy),
            container(Element::from(EtchedSeparator)).width(Length::Fill).height(Length::Fixed(2.0)),
            Space::new().height(12.0 * sy),
            self.screen.label(&t.room_name, LobbyFontId::Bold, sy, Color::WHITE),
            Space::new().height(4.0 * sy),
            container(name_probed).width(Length::Fill).height(Length::Fixed(26.0 * sy)),
            Space::new().height(10.0 * sy),
            container(pw_toggle).height(Length::Fixed(22.0 * sy)),
            Space::new().height(6.0 * sy),
            container(pw_probed).width(Length::Fill).height(Length::Fixed(26.0 * sy)),
            Space::new().height(8.0 * sy),
            error_line,
            Space::new().height(Length::Fill),
            row![
                Space::new().width(Length::Fill),
                container(confirm_btn).width(Length::Fixed(124.0 * sx)).height(Length::Fixed(30.0 * sy)),
                Space::new().width(14.0 * sx),
                container(cancel_btn).width(Length::Fixed(124.0 * sx)).height(Length::Fixed(30.0 * sy)),
                Space::new().width(Length::Fill),
            ],
        ]
        .padding([16.0 * sy, 28.0 * sx])
        .width(Length::Fill)
        .height(Length::Fill);

        layers.push(place_design(modal_rect, size, body));
    }
}

fn row_button_style(selected: bool, alt: bool) -> impl Fn(&iced_core::Theme, button::Status) -> button::Style {
    move |_, status| {
        let bg = if selected {
            ROW_SELECTED_BG
        } else if matches!(status, button::Status::Hovered | button::Status::Pressed) {
            ROW_HOVER_BG
        } else if alt {
            ROW_ALT_BG
        } else {
            Color::TRANSPARENT
        };
        button::Style {
            background: Some(bg.into()),
            text_color: Color::WHITE,
            border: Border {
                color: if selected { TITLE_GOLD } else { Color::TRANSPARENT },
                width: if selected { 1.0 } else { 0.0 },
                radius: 0.0.into(),
            },
            ..Default::default()
        }
    }
}

fn input_style(_theme: &iced_core::Theme, status: text_input::Status) -> text_input::Style {
    let border_color = match status {
        text_input::Status::Focused { .. } => TITLE_GOLD,
        text_input::Status::Hovered => Color::WHITE,
        _ => theme::CONTROL_BORDER_COLOR,
    };
    text_input::Style {
        background: INPUT_BG.into(),
        border: Border { color: border_color, width: 1.0, radius: 0.0.into() },
        icon: Color::WHITE,
        placeholder: MUTED_TEXT,
        value: Color::WHITE,
        selection: ROW_SELECTED_BG,
    }
}

fn transparent_input_style(_theme: &iced_core::Theme, _status: text_input::Status) -> text_input::Style {
    text_input::Style {
        background: Color::TRANSPARENT.into(),
        border: Border::default(),
        icon: Color::WHITE,
        placeholder: MUTED_TEXT,
        value: Color::WHITE,
        selection: ROW_SELECTED_BG,
    }
}

#[cfg(test)]
#[path = "lobby_internet_tests.rs"]
mod tests;

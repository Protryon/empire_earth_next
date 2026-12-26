//! The lobby's texts, by the ids of its resource files, and the messages made from them.

use super::*;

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
    pub play_as_guest: String,
    pub build_differs: String,
    pub data_differ: String,
    pub mods_differ: String,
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
            play_as_guest: get("Service", "GuestLogin"),
            build_differs: get("Service", "BuildDiffers"),
            data_differ: get("Service", "DataDiffer"),
            mods_differ: get("Service", "ModsDiffer"),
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
    pub(super) fn mismatch_label(&self, reason: crate::identity::Mismatch) -> &str {
        use crate::identity::Mismatch;
        match reason {
            Mismatch::Build => &self.build_differs,
            Mismatch::Data => &self.data_differ,
            Mismatch::Mods => &self.mods_differ,
        }
    }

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
pub(super) fn fill_marks(template: &str, l1: &str, l2: &str, s1: &str) -> String {
    fill_marks_with_room(template, l1, l2, "", s1)
}

pub(super) fn fill_marks_with_room(template: &str, l1: &str, l2: &str, l3: &str, s1: &str) -> String {
    crate::lobby::strings::chat_line(template, [l1, l2, l3], [s1, ""])
}

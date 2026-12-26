//! What the screens show: the lobby's state as the UI thread read it, with its rows.

use super::*;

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
    pub mismatch: Option<crate::identity::Mismatch>,
    pub has_password: bool,
}

impl LobbyGameRow {
    pub(super) fn ping_label(&self, labels: &info::Labels) -> String {
        if self.details.pinging {
            return labels.pinging.clone();
        }
        self.ping_ms.map(|ms| ms.to_string()).unwrap_or_default()
    }

    pub(super) fn players_label(&self) -> String {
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
    pub(super) fn whisper_target(&self) -> WhisperTarget {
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

/// Immutable snapshot of Internet lobby & account state read on the UI thread.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LobbyInternetSnapshot {
    pub texts: Texts,
    pub active_tab: RootTab,
    pub in_staging: bool,
    pub sub_view: LobbySubView,
    pub host_sub_view: Option<LobbySubView>,
    pub routing_prompt: Option<(u64, crate::lobby::types::InternetPrompt)>,
    pub connection_status: ConnectionStatus,
    pub init_warning: Option<crate::lobby::types::InitWarning>,
    pub motd: String,
    pub server_news: String,
    pub username: String,
    pub is_logged_in: bool,
    pub guest_login: bool,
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
            in_staging: false,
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
            guest_login: false,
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
    pub(super) fn named_peer(&self, name: &str) -> Option<WhisperTarget> {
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
            in_staging: host.in_staging(),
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
            guest_login: false,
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

    pub(super) fn game_visible(&self, g: &LobbyGameRow) -> bool {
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

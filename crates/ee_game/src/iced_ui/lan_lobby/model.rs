//! What the LAN page shows: its texts, the games found, and the player's own choices.

use super::*;

/// The lobby's texts the screen shows, from its resource files (`crate::lobby::strings`, the old GUI's ids:
/// `resource.name`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Texts {
    /// `LobbyGlobal.Lan`, `.DirectConnect`, `.Game`, `.Options`, `.Help`, `RootScreen.Logout`
    pub title: String,
    pub direct_connect: String,
    pub game_tab: String,
    pub options_tab: String,
    pub help_tab: String,
    pub logout: String,
    /// `LobbyGlobal.Name`
    pub name: String,
    /// `ServerListCtrl.ListSummary` ("Games: <s1> (<s2>)")
    pub list_summary: String,
    pub server_labels: server_list::Labels,
    pub game_info: info::Labels,
    /// `ServerListCtrl.IconName`, `.SkillName`, `.GameName`, `.GameAddress`, `.Players`, `.Ping`,
    /// `GameOptionsCtrl.StartingEpoch`, `.MapType`
    pub icon_name: String,
    pub skill_name: String,
    pub game_name: String,
    pub game_address: String,
    pub starting_epoch: String,
    pub map_type: String,
    pub players: String,
    pub ping: String,
    /// `LobbyGlobal.Add`, `.Remove`
    pub add: String,
    pub remove: String,
    /// `GameBrowserCtrl.StatusTitle`
    pub status: String,
    /// `CreateGameDialog.Open`, `LobbyGameStatus.GameFull`, `.GameInProgress`
    pub status_open: String,
    pub status_full: String,
    pub status_in_progress: String,
    /// `LobbyGlobal.PasswordProtect`
    pub password_protect: String,
    /// `LobbyGlobal.Refresh`, `ServerListCtrl.RefreshList`, `.JoinGame`, `.HostGame`, `LobbyGlobal.Back`
    pub refresh: String,
    pub refresh_list: String,
    pub join_game: String,
    pub host_game: String,
    pub back: String,
    /// `CreateGameDialog.Title`, `.GameName`, `.SkillLevel`, `.OpenToPublic`, `.CreateGame`
    pub create_title: String,
    pub create_game_name: String,
    pub skill_level: String,
    pub open_to_public: String,
    pub create_game: String,
    /// `LobbyGlobal.Password`, `.OK`, `.Cancel`
    pub password: String,
    pub ok: String,
    pub cancel: String,
    /// `PasswordDialog.Title`
    pub password_title: String,
    /// `LobbyOptions.*`
    pub common_options_title: String,
    pub show_banners: String,
    pub lobby_sound_effects: String,
    pub chat_sound_effects: String,
    pub staging_sound_effects: String,
    pub lobby_music: String,
    pub show_games_in_progress: String,
    pub show_confirmations: String,
    pub connection_speed_label: String,
    pub connection_speeds: Vec<String>,
    pub username_label: String,
    pub network_options_title: String,
    pub public_address_label: String,
    pub local_address_label: String,
    pub lan_broadcast_port_label: String,
    pub change_label: String,
    pub reset_filters: String,
    pub restore_defaults: String,
    pub browser: browser::Labels,
}

impl Texts {
    /// The texts from a lookup by resource and name (`None`: no such text; it shows its id).
    pub fn read(lookup: impl Fn(&str, &str) -> Option<String>) -> Texts {
        let get = |r: &str, n: &str| lookup(r, n).unwrap_or_else(|| format!("{r}.{n}"));
        let connection_speeds = (1..=6).map_while(|n| lookup("LobbyOptions", &format!("Speed{n}"))).collect();
        Texts {
            title: get("LobbyGlobal", "Lan"),
            direct_connect: get("LobbyGlobal", "DirectConnect"),
            game_tab: get("LobbyGlobal", "Game"),
            options_tab: get("LobbyGlobal", "Options"),
            help_tab: get("LobbyGlobal", "Help"),
            logout: get("RootScreen", "Logout"),
            name: get("LobbyGlobal", "Name"),
            server_labels: server_list::Labels::read(get),
            game_info: info::Labels::read(get),
            list_summary: get("ServerListCtrl", "ListSummary"),
            icon_name: get("ServerListCtrl", "IconName"),
            skill_name: get("ServerListCtrl", "SkillName"),
            game_name: get("ServerListCtrl", "GameName"),
            game_address: get("ServerListCtrl", "GameAddress"),
            starting_epoch: get("GameOptionsCtrl", "StartingEpoch"),
            map_type: get("GameOptionsCtrl", "MapType"),
            players: get("ServerListCtrl", "Players"),
            ping: get("ServerListCtrl", "Ping"),
            add: get("LobbyGlobal", "Add"),
            remove: get("LobbyGlobal", "Remove"),
            status: get("GameBrowserCtrl", "StatusTitle"),
            status_open: get("CreateGameDialog", "Open"),
            status_full: get("LobbyGameStatus", "GameFull"),
            status_in_progress: get("LobbyGameStatus", "GameInProgress"),
            password_protect: get("LobbyGlobal", "PasswordProtect"),
            refresh: get("LobbyGlobal", "Refresh"),
            refresh_list: get("ServerListCtrl", "RefreshList"),
            join_game: get("ServerListCtrl", "JoinGame"),
            host_game: get("ServerListCtrl", "HostGame"),
            back: get("LobbyGlobal", "Back"),
            create_title: get("CreateGameDialog", "Title"),
            create_game_name: get("CreateGameDialog", "GameName"),
            skill_level: get("CreateGameDialog", "SkillLevel"),
            open_to_public: get("CreateGameDialog", "OpenToPublic"),
            create_game: get("CreateGameDialog", "CreateGame"),
            password: get("LobbyGlobal", "Password"),
            ok: get("LobbyGlobal", "OK"),
            cancel: get("LobbyGlobal", "Cancel"),
            password_title: get("PasswordDialog", "Title"),
            common_options_title: get("LobbyOptions", "CommonOptionsTitle"),
            show_banners: get("LobbyOptions", "ShowBanners"),
            lobby_sound_effects: get("LobbyOptions", "LobbySoundEffects"),
            chat_sound_effects: get("LobbyOptions", "ChatSoundEffects"),
            staging_sound_effects: get("LobbyOptions", "StagingSoundEffects"),
            lobby_music: get("LobbyOptions", "LobbyMusic"),
            show_games_in_progress: get("LobbyOptions", "ShowGamesInProgress"),
            show_confirmations: get("LobbyOptions", "ShowConfirmations"),
            connection_speed_label: get("LobbyOptions", "ConnectionSpeed"),
            connection_speeds,
            username_label: get("LobbyOptions", "UsernamePrompt"),
            network_options_title: get("LobbyOptions", "NetworkOptionsTitle"),
            public_address_label: get("LobbyOptions", "PublicAddress"),
            local_address_label: get("LobbyOptions", "LocalAddress"),
            lan_broadcast_port_label: get("LobbyOptions", "LANBroadcastPort"),
            change_label: get("LobbyOptions", "Change"),
            reset_filters: get("LobbyOptions", "ResetFilters"),
            restore_defaults: get("LobbyOptions", "RestoreDefaults"),
            browser: browser::Labels::read(get),
        }
    }
}

/// The screen's view.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ViewMode {
    #[default]
    Browser,
    CreateModal,
    PasswordPrompt,
}

/// A listed game's status.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GameStatus {
    #[default]
    Open,
    InProgress,
    Full,
}

impl GameStatus {
    pub fn label(self, t: &Texts) -> &str {
        match self {
            GameStatus::Open => &t.status_open,
            GameStatus::InProgress => &t.status_in_progress,
            GameStatus::Full => &t.status_full,
        }
    }

    pub const fn color(self) -> Color {
        match self {
            GameStatus::Open => STATUS_OPEN_COLOR,
            GameStatus::InProgress => STATUS_PROGRESS_COLOR,
            GameStatus::Full => STATUS_FULL_COLOR,
        }
    }
}

/// One game LAN discovery or Direct Connect found.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LanGameRow {
    pub key: GameKey,
    pub name: String,
    pub address: String,
    pub players: u16,
    pub max_players: u16,
    pub ping: Option<u16>,
    pub has_password: bool,
    pub in_progress: bool,
    /// the lobby lets this player join it
    pub joinable: bool,
    /// the skill level (0 open .. 4 expert: the Skill column's icon)
    pub skill: u8,
    /// the row's details are open (the Icon column's open / closed arrow)
    pub details: info::Details,
    /// the Starting Epoch column's text (the game's starting epoch, in the lobby's words)
    pub starting_epoch: String,
    /// the Map Type column's text (the random map's type, or the game type's name)
    pub map_type: String,
}

impl LanGameRow {
    pub(super) fn server(&self, tab: LanTab) -> Server {
        if tab == LanTab::DirectConnect {
            Server::Direct(self.key)
        } else {
            Server::Lan(self.key)
        }
    }
    pub(super) fn target(&self, tab: LanTab) -> info::Target {
        info::Target { server: self.server(tab), name: self.name.clone() }
    }

    pub fn status(&self) -> GameStatus {
        if self.in_progress {
            GameStatus::InProgress
        } else if !self.joinable {
            GameStatus::Full
        } else {
            GameStatus::Open
        }
    }
}

/// What the screen reads from the lobby (UI thread).
pub trait LanLobbyHost {
    fn in_staging(&mut self) -> bool {
        false
    }
    fn texts(&mut self) -> Texts;
    fn active_tab(&mut self) -> LanTab {
        LanTab::Lan
    }
    fn player_name(&mut self) -> String;
    fn pending_pings(&mut self) -> usize {
        0
    }
    fn games(&mut self) -> Vec<LanGameRow>;
    fn direct_games(&mut self) -> Vec<LanGameRow> {
        Vec::new()
    }
    fn lobby_options(&mut self) -> LobbyOptionsState {
        LobbyOptionsState::default()
    }
    fn help_state(&mut self) -> HelpBrowserState {
        HelpBrowserState::default()
    }
}

/// The lobby's state as the screen shows it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Snapshot {
    pub mode: ViewMode,
    pub active_tab: LanTab,
    pub in_staging: bool,
    pub texts: Texts,
    pub player_name: String,
    pub pending_pings: usize,
    pub games: Vec<LanGameRow>,
    pub direct_games: Vec<LanGameRow>,
    pub selected_game: Option<GameKey>,
    pub server_lists: [server_list::Filters; 2],
    pub options: LobbyOptionsState,
    pub help: HelpBrowserState,
}

impl Snapshot {
    pub fn read(host: &mut impl LanLobbyHost) -> Snapshot {
        Snapshot {
            mode: ViewMode::Browser,
            active_tab: host.active_tab(),
            in_staging: host.in_staging(),
            texts: host.texts(),
            player_name: host.player_name(),
            // The first snapshot has no selection. Later ones keep a clicked row in `refresh_snapshot`.
            selected_game: None,
            server_lists: Default::default(),
            games: host.games(),
            pending_pings: host.pending_pings(),
            direct_games: host.direct_games(),
            options: host.lobby_options(),
            help: host.help_state(),
        }
    }

    /// The active tab's game list (Direct Connect list on `DirectConnect`, else LAN list).
    pub fn active_games(&self) -> &[LanGameRow] {
        if self.active_tab == LanTab::DirectConnect {
            &self.direct_games
        } else {
            &self.games
        }
    }

    pub(super) fn filters(&self) -> &server_list::Filters {
        &self.server_lists[usize::from(self.active_tab == LanTab::DirectConnect)]
    }

    pub(super) fn visible_games(&self) -> Vec<(usize, &LanGameRow)> {
        self.filters().visible(self.active_games(), &self.texts.server_labels)
    }

    pub(super) fn visible_key(&self, key: GameKey) -> Option<&LanGameRow> {
        self.active_games().iter().find(|g| g.key == key && self.filters().matches(*g, &self.texts.server_labels))
    }

    /// The selected game's row.
    pub fn selected(&self) -> Option<&LanGameRow> {
        let key = self.selected_game?;
        self.visible_key(key)
    }
}

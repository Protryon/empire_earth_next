//! The LAN browser, Direct Connect, Options, Help, and the host and password forms.
//! The game room is owned by `lobby_staging`. The browser reads its snapshot through
//! `lobby_screens/lan.rs` and sends actions to the lobby on the UI thread.

mod dialogs;
mod lists;
mod model;
mod options;

use crate::lobby::types::{
    GameKey, HelpAction, HelpBrowserState, LanTab, LobbyOptionFlag, LobbyOptionsState, PlayerCapacity,
};
use ee_iced::{Element, ProbeWrap, UiRenderer};
use iced_core::{alignment, Border, Color, Font, Length, Size};
use iced_widget::{button, container, image, row, scrollable, text, text_input, Space};

use super::lobby_screens::browser;
use super::lobby_screens::fonts::{self as lobby_fonts, LobbyFontId, LobbyFonts};
use super::lobby_screens::server_details::{self as info, Choice, Server};
use super::lobby_screens::server_list::{self, Column};
use super::lobby_screens::skin::{
    self, place_design, place_in_tab_bg, EtchedFrame3D, EtchedSeparator, LobbyButton, LobbyCheck, LobbyCombo,
    LobbySkinAssets, LobbySpriteButton, NineSlicePanel, SunkenFrame3D,
};
use super::theme::{self, DESIGN};
use super::toolkit_text::{Face, FontCache};

pub use model::{GameStatus, LanGameRow, LanLobbyHost, Snapshot, Texts, ViewMode};

/// Game rows with a probe key.
pub const MAX_PROBED_GAMES: usize = 16;
/// The longest LAN name (the lobby's name dialog's).
pub const MAX_NAME: usize = 24;
/// The longest game name and password the create form takes.
pub const MAX_GAME_NAME: usize = 32;
pub const MAX_PASSWORD: usize = 24;

const GAME_ROW_KEYS: [&str; MAX_PROBED_GAMES] = [
    "lan_game_row_0",
    "lan_game_row_1",
    "lan_game_row_2",
    "lan_game_row_3",
    "lan_game_row_4",
    "lan_game_row_5",
    "lan_game_row_6",
    "lan_game_row_7",
    "lan_game_row_8",
    "lan_game_row_9",
    "lan_game_row_10",
    "lan_game_row_11",
    "lan_game_row_12",
    "lan_game_row_13",
    "lan_game_row_14",
    "lan_game_row_15",
];
const STATUS_OPEN_COLOR: Color = Color::from_rgb8(110, 225, 130);
const STATUS_PROGRESS_COLOR: Color = Color::from_rgb8(235, 175, 70);
const STATUS_FULL_COLOR: Color = Color::from_rgb8(220, 95, 95);
/// The lobby's game list selects in its SelectionColor: black (the rows' translucent backing turns black).
const ROW_SELECTED_BG: Color = Color::BLACK;
const INPUT_BG: Color = Color::from_rgba(0.0, 0.0, 0.0, 0.55);

/// The widgets' messages.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Message {
    SelectTab(LanTab),
    PlayerNameChanged(String),
    SelectGame(GameKey),
    AddDirectConnect,
    RemoveDirectConnect,
    RefreshGames,
    StopRefresh,
    ServerList(server_list::Edit),
    GameInfo(info::Event),
    JoinSelectedGame,
    OpenCreateModal,
    Back,
    JoinPasswordChanged(String),
    ConfirmJoin,
    CancelJoin,
    CreateGameNameChanged(String),
    SetCapacity(PlayerCapacity),
    CreatePasswordChanged(String),
    ConfirmCreateGame,
    CancelCreateGame,
    ToggleOptionFlag(LobbyOptionFlag),
    CycleConnectionSpeed,
    SetConnectionSpeed(usize),
    CycleLanUsername,
    SetLanUsername(usize),
    AddLanUsername,
    RemoveLanUsername,
    ChangeLanBroadcastPort,
    ResetFilters,
    RestoreDefaults,
    HelpBack,
    HelpForward,
    HelpStop,
    HelpRefresh,
    HelpHome,
    HelpFindChanged(String),
    HelpToggleCaseSensitive,
    HelpFindNext,
    HelpFindPrev,
}

/// The lobby's actions the screen asks for (run on the UI thread, `lobby_screens/lan.rs`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    Inspect(info::Target, info::Request),
    Preset(server_list::PresetChange),
    SelectTab(LanTab),
    AddDirectConnect,
    RemoveDirectConnect(GameKey),
    SetPlayerName(String),
    RefreshGames,
    StopRefresh,
    JoinGame { target: info::Target, password: String },
    HostGame { name: String, password: String, max_players: u8 },
    SetOptionFlag { flag: LobbyOptionFlag, value: bool },
    SetConnectionSpeed(usize),
    AddLanUsername,
    RemoveLanUsername,
    ChangeLanBroadcastPort,
    ResetFilters,
    RestoreDefaults,
    HelpAction(HelpAction),
    ExitLobby,
}

/// The screen's pictures.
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

    #[cfg(not(target_os = "unknown"))]
    pub fn load() -> Result<Assets, String> {
        Ok(Self::from_skin(LobbySkinAssets::load()?))
    }

    pub fn from_skin(skin: LobbySkinAssets) -> Assets {
        Assets { skin, fonts: LobbyFonts::installed() }
    }
}

/// The create form's fields.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CreateGameForm {
    pub game_name: String,
    pub password: String,
    pub capacity: PlayerCapacity,
}

/// The LAN lobby screen (graphics thread).
pub struct LanLobbyScreen {
    game_menu: info::Menu,
    assets: Assets,
    /// the toolkit fonts the lobby's texts are laid out and drawn with
    fonts: FontCache,
    snapshot: Snapshot,
    create_form: CreateGameForm,
    join_password: String,
    help_find_query: String,
    help_case_sensitive: bool,
}

impl LanLobbyScreen {
    /// The lobby's pictures to upload before the first frame ([`LobbySkinAssets::preload_images`]).
    pub fn preload_images(&self) -> Vec<iced_core::image::Handle> {
        self.assets.skin.preload_images()
    }

    /// The scale the frame is drawn at (the mono text is drawn where it is 1, see `lobby_screens::fonts::lobby_text`).
    pub fn set_render_scale(&mut self, scale: f32) {
        self.fonts.set_render_scale(scale);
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

    pub fn new(assets: Assets, snapshot: Snapshot) -> Self {
        let create_form = CreateGameForm { game_name: snapshot.player_name.clone(), ..Default::default() };
        LanLobbyScreen {
            assets,
            game_menu: Default::default(),
            fonts: FontCache::default(),
            snapshot,
            create_form,
            join_password: String::new(),
            help_find_query: String::new(),
            help_case_sensitive: false,
        }
    }

    /// A new snapshot on (re)open.
    pub fn set_snapshot(&mut self, snapshot: Snapshot) {
        self.join_password.clear();
        self.game_menu.close();
        self.snapshot = snapshot;
    }

    /// A changed snapshot: the open form and the selection stay while the lobby is still on its browser, and the
    /// name field keeps what is typed.
    pub fn refresh_snapshot(&mut self, mut snapshot: Snapshot) {
        let local_modal = matches!(self.snapshot.mode, ViewMode::CreateModal | ViewMode::PasswordPrompt);
        if local_modal && snapshot.mode == ViewMode::Browser {
            snapshot.mode = self.snapshot.mode;
        }
        snapshot.server_lists = std::mem::take(&mut self.snapshot.server_lists);
        if let Some(old) = self.snapshot.selected() {
            snapshot.selected_game = snapshot
                .visible_key(old.key)
                .filter(|row| {
                    row.server(snapshot.active_tab) == old.server(self.snapshot.active_tab) && row.name == old.name
                })
                .map(|row| row.key);
        }
        if snapshot.mode == ViewMode::PasswordPrompt
            && !snapshot.selected().is_some_and(|game| game.joinable && game.has_password)
        {
            self.join_password.clear();
            snapshot.mode = ViewMode::Browser;
        }
        // the name field is this screen's while it is open (the lobby keeps no empty name, so a field being
        // retyped would come back with its last letter)
        self.game_menu.retain(|target| {
            snapshot
                .active_games()
                .iter()
                .any(|g| g.server(snapshot.active_tab) == target.server && g.name == target.name)
        });
        snapshot.player_name = std::mem::take(&mut self.snapshot.player_name);
        self.snapshot = snapshot;
    }

    pub fn mode(&self) -> ViewMode {
        self.snapshot.mode
    }

    pub fn snapshot(&self) -> &Snapshot {
        &self.snapshot
    }

    pub fn create_form(&self) -> &CreateGameForm {
        &self.create_form
    }

    pub fn join_password(&self) -> &str {
        &self.join_password
    }

    /// One widget message: the screen's own state changes, and the lobby's actions it asks for.
    pub fn update(&mut self, msg: Message) -> Vec<Action> {
        if !matches!(msg, Message::GameInfo(_)) {
            self.game_menu.close();
        }
        match msg {
            Message::OpenCreateModal
            | Message::ConfirmCreateGame
            | Message::JoinSelectedGame
            | Message::ConfirmJoin
            | Message::PlayerNameChanged(_)
                if self.snapshot.in_staging =>
            {
                Vec::new()
            }
            Message::SelectTab(tab) => {
                if tab == LanTab::Game {
                    return self.snapshot.in_staging.then_some(Action::SelectTab(tab)).into_iter().collect();
                }
                if self.snapshot.active_tab != tab {
                    self.snapshot.selected_game = None;
                    self.snapshot.active_tab = tab;
                }
                vec![Action::SelectTab(tab)]
            }
            Message::PlayerNameChanged(name) => {
                let name: String = name.chars().take(MAX_NAME).collect();
                self.snapshot.player_name = name.clone();
                vec![Action::SetPlayerName(name)]
            }
            Message::GameInfo(event) => {
                if self.snapshot.mode != ViewMode::Browser
                    || !matches!(self.snapshot.active_tab, LanTab::Lan | LanTab::DirectConnect)
                {
                    return vec![];
                }
                let Some(game) = self.snapshot.active_games().iter().find(|g| {
                    g.server(self.snapshot.active_tab) == event.0.server
                        && g.name == event.0.name
                        && self.snapshot.visible_key(g.key).is_some()
                }) else {
                    return vec![];
                };
                if !self.game_menu.accept(&event, &game.details, !self.snapshot.in_staging && game.joinable) {
                    return vec![];
                }
                match event.1 {
                    Choice::Join | Choice::Activate => {
                        self.snapshot.selected_game = Some(game.key);
                        self.update(Message::JoinSelectedGame)
                    }
                    Choice::Remove => vec![Action::RemoveDirectConnect(game.key)],
                    Choice::Request(request) => vec![Action::Inspect(event.0, request)],
                    _ => vec![],
                }
            }
            Message::ServerList(edit) => {
                let tab = usize::from(self.snapshot.active_tab == LanTab::DirectConnect);
                let preset = self.snapshot.server_lists[tab].edit(edit);
                if self.snapshot.selected().is_none() {
                    self.snapshot.selected_game = None;
                }
                preset.map(Action::Preset).into_iter().collect()
            }
            Message::SelectGame(key) => {
                if self.snapshot.visible_key(key).is_some() {
                    self.snapshot.selected_game = Some(key);
                }
                Vec::new()
            }
            Message::AddDirectConnect => vec![Action::AddDirectConnect],
            Message::RemoveDirectConnect => {
                if self.snapshot.active_tab != LanTab::DirectConnect {
                    return Vec::new();
                }
                let Some(game) = self.snapshot.selected() else { return Vec::new() };
                vec![Action::RemoveDirectConnect(game.key)]
            }
            Message::StopRefresh => vec![Action::StopRefresh],
            Message::RefreshGames => vec![Action::RefreshGames],
            Message::JoinSelectedGame => {
                let Some(game) = self.snapshot.selected().filter(|g| g.joinable) else { return Vec::new() };
                if game.has_password {
                    self.join_password.clear();
                    self.snapshot.mode = ViewMode::PasswordPrompt;
                    return Vec::new();
                }
                vec![Action::JoinGame { target: game.target(self.snapshot.active_tab), password: String::new() }]
            }
            Message::JoinPasswordChanged(p) => {
                self.join_password = p.chars().take(MAX_PASSWORD).collect();
                Vec::new()
            }
            Message::ConfirmJoin => {
                if self.snapshot.mode != ViewMode::PasswordPrompt {
                    return vec![];
                }
                self.snapshot.mode = ViewMode::Browser;
                let password = std::mem::take(&mut self.join_password);
                let Some(game) = self.snapshot.selected().filter(|g| g.joinable && g.has_password) else {
                    return vec![];
                };
                vec![Action::JoinGame { target: game.target(self.snapshot.active_tab), password }]
            }
            Message::CancelJoin => {
                self.join_password.clear();
                self.snapshot.mode = ViewMode::Browser;
                Vec::new()
            }
            Message::OpenCreateModal => {
                if self.create_form.game_name.trim().is_empty() {
                    self.create_form.game_name = self.snapshot.player_name.clone();
                }
                self.snapshot.mode = ViewMode::CreateModal;
                Vec::new()
            }
            Message::Back => vec![Action::ExitLobby],
            Message::CreateGameNameChanged(name) => {
                self.create_form.game_name = name.chars().take(MAX_GAME_NAME).collect();
                Vec::new()
            }
            Message::CreatePasswordChanged(p) => {
                self.create_form.password = p.chars().take(MAX_PASSWORD).collect();
                Vec::new()
            }
            Message::SetCapacity(capacity) => {
                self.create_form.capacity = capacity;
                Vec::new()
            }
            Message::ConfirmCreateGame => {
                let name = self.create_form.game_name.trim().to_owned();
                if name.is_empty() {
                    return Vec::new();
                }
                self.snapshot.mode = ViewMode::Browser;
                vec![Action::HostGame {
                    name,
                    password: std::mem::take(&mut self.create_form.password),
                    max_players: self.create_form.capacity.players(),
                }]
            }
            Message::CancelCreateGame => {
                self.snapshot.mode = ViewMode::Browser;
                Vec::new()
            }
            Message::ToggleOptionFlag(flag) => {
                let slot = match flag {
                    LobbyOptionFlag::ShowBanners => &mut self.snapshot.options.show_banners,
                    LobbyOptionFlag::LobbySoundEffects => &mut self.snapshot.options.lobby_sound_effects,
                    LobbyOptionFlag::ChatSoundEffects => &mut self.snapshot.options.chat_sound_effects,
                    LobbyOptionFlag::StagingSoundEffects => &mut self.snapshot.options.staging_sound_effects,
                    LobbyOptionFlag::LobbyMusic => &mut self.snapshot.options.lobby_music,
                    LobbyOptionFlag::ShowGamesInProgress => &mut self.snapshot.options.show_games_in_progress,
                    LobbyOptionFlag::ShowConfirmations => &mut self.snapshot.options.show_confirmations,
                };
                *slot = !*slot;
                vec![Action::SetOptionFlag { flag, value: *slot }]
            }
            Message::CycleConnectionSpeed => {
                let count = self.snapshot.texts.connection_speeds.len().max(1);
                let next = (self.snapshot.options.connection_speed_index + 1) % count;
                self.update(Message::SetConnectionSpeed(next))
            }
            Message::SetConnectionSpeed(idx) => {
                if idx >= self.snapshot.texts.connection_speeds.len() {
                    return Vec::new();
                }
                self.snapshot.options.connection_speed_index = idx;
                vec![Action::SetConnectionSpeed(idx)]
            }
            Message::CycleLanUsername => {
                let names = &self.snapshot.options.usernames;
                if names.len() <= 1 {
                    return Vec::new();
                }
                let cur = names.iter().position(|n| n == &self.snapshot.options.selected_username).unwrap_or(0);
                self.update(Message::SetLanUsername((cur + 1) % names.len()))
            }
            Message::SetLanUsername(idx) => {
                let Some(next) = self.snapshot.options.usernames.get(idx).cloned() else { return Vec::new() };
                self.snapshot.options.selected_username = next.clone();
                self.snapshot.player_name = next.clone();
                vec![Action::SetPlayerName(next)]
            }
            Message::AddLanUsername => vec![Action::AddLanUsername],
            Message::RemoveLanUsername => vec![Action::RemoveLanUsername],
            Message::ChangeLanBroadcastPort => vec![Action::ChangeLanBroadcastPort],
            Message::ResetFilters => {
                self.snapshot.server_lists = Default::default();
                vec![Action::ResetFilters]
            }
            Message::RestoreDefaults => {
                self.snapshot.server_lists = Default::default();
                vec![Action::RestoreDefaults]
            }
            Message::HelpBack => vec![Action::HelpAction(HelpAction::Back)],
            Message::HelpForward => vec![Action::HelpAction(HelpAction::Forward)],
            Message::HelpStop => vec![Action::HelpAction(HelpAction::Stop)],
            Message::HelpRefresh => vec![Action::HelpAction(HelpAction::Refresh)],
            Message::HelpHome => vec![Action::HelpAction(HelpAction::Home)],
            Message::HelpFindChanged(q) => {
                self.help_find_query = q.chars().take(80).collect();
                Vec::new()
            }
            Message::HelpToggleCaseSensitive => {
                self.help_case_sensitive = !self.help_case_sensitive;
                Vec::new()
            }
            Message::HelpFindNext => vec![Action::HelpAction(HelpAction::FindNext {
                query: self.help_find_query.clone(),
                case_sensitive: self.help_case_sensitive,
            })],
            Message::HelpFindPrev => vec![Action::HelpAction(HelpAction::FindPrev {
                query: self.help_find_query.clone(),
                case_sensitive: self.help_case_sensitive,
            })],
        }
    }

    /// The view at `size`.
    pub fn view<R: UiRenderer + 'static>(&self, size: Size) -> Element<'_, Message, R> {
        let (sx, sy) = (size.width / DESIGN.width, size.height / DESIGN.height);
        // Portrait stretches the rows vertically. Keep type and icons
        // proportional to their columns on narrow touch screens.
        #[cfg(target_os = "unknown")]
        let sy = sy.min(sx * 1.1);
        let t = &self.snapshot.texts;
        let mut layers: Vec<Element<'_, Message, R>> = Vec::new();
        match self.snapshot.mode {
            ViewMode::Browser => match self.snapshot.active_tab {
                LanTab::Options => self.push_options_layers(&mut layers, size, sx, sy),
                LanTab::Help => self.push_help_layers(&mut layers, size, sx, sy),
                _ => self.push_browser_layers(&mut layers, size),
            },
            ViewMode::CreateModal => {
                self.push_browser_layers(&mut layers, size);
                self.push_create_modal_layers(&mut layers, size, sx, sy);
            }
            ViewMode::PasswordPrompt => {
                self.push_browser_layers(&mut layers, size);
                self.push_password_layers(&mut layers, size, sx, sy);
            }
        }
        skin::lobby_root_chrome_tabs(
            &self.assets.skin,
            size,
            &[&t.title, &t.direct_connect, &t.game_tab, &t.options_tab, &t.help_tab],
            &[
                Some("lan_tab_lan"),
                Some("lan_tab_direct"),
                Some("lan_tab_game"),
                Some("lan_tab_options"),
                Some("lan_tab_help"),
            ],
            &[
                Some(Message::SelectTab(LanTab::Lan)),
                Some(Message::SelectTab(LanTab::DirectConnect)),
                self.snapshot.in_staging.then_some(Message::SelectTab(LanTab::Game)),
                Some(Message::SelectTab(LanTab::Options)),
                Some(Message::SelectTab(LanTab::Help)),
            ],
            self.snapshot.active_tab.index(),
            self.snapshot.in_staging,
            &t.logout,
            "lan_back",
            Some(Message::Back),
            layers,
        )
    }

    fn push_browser_layers<'a, R: UiRenderer + 'static>(
        &'a self,
        layers: &mut Vec<Element<'a, Message, R>>,
        size: Size,
    ) {
        let t = &self.snapshot.texts;
        let skin = &self.assets.skin;
        let lan = &skin.layout.lan;
        // The tab bar and banner keep their native pixel sizes at every resolution.
        // Fit both rows of interactive headers inside the area between them.
        let tab_bg = skin.layout.root.tab_bg;
        let sx = 1.0 + (size.width.round() - DESIGN.width) / (tab_bg[2] - tab_bg[0]);
        let sy = 1.0 + (size.height.round() - DESIGN.height) / (tab_bg[3] - tab_bg[1]);
        #[cfg(target_os = "unknown")]
        let sy = sy.min(sx * 1.1);
        let is_direct = self.snapshot.active_tab == LanTab::DirectConnect;

        // Translucent 50% black backing + 2px sunken 3D frame over `bkg_fleet.jpg` (`ServerListCtrl.cfg`: `+Translucent`)
        layers.push(place_in_tab_bg(
            lan.list_frame,
            tab_bg,
            size,
            SunkenFrame3D { thickness: 2.0, fill: Some(skin::TRANSLUCENT_BG) },
        ));

        // Column header bar + filter combo row (`ServerListCtrl.cfg`)
        layers.push(place_in_tab_bg(lan.list_header, tab_bg, size, self.view_list_header(sx, sy, is_direct)));
        // the Skill header's own 1-pixel rule down its left side, through the filter row (`ServerListCtrl.cfg`
        // `Container Skill`: `RectangleComponent Rect { OutlineColor: (STD,Text); Width: 1 }`, SameLeft SameHeight)
        let skill_x = lan.list_header[0] + lan.col_icon_w;
        layers.push(place_in_tab_bg(
            [skill_x, lan.list_header[1], skill_x + 1.0, lan.list_header[3]],
            tab_bg,
            size,
            container(Space::new().width(Length::Fill).height(Length::Fill))
                .width(Length::Fill)
                .height(Length::Fill)
                .style(|_| container::Style { background: Some(Color::WHITE.into()), ..Default::default() }),
        ));

        // Game list area directly over `bkg_fleet.jpg`
        layers.push(place_in_tab_bg(lan.list_body, tab_bg, size, self.view_games_list(sx, sy, is_direct)));

        // Bottom-left summary (`Games: 0 (0)`)
        let pending = self.snapshot.pending_pings;
        let (refresh, summary) = t.server_labels.status(
            pending,
            &t.refresh_list,
            &t.list_summary,
            self.snapshot.visible_games().len(),
            &self.snapshot.active_games().len().to_string(),
        );
        layers.push(place_in_tab_bg(
            lan.list_summary,
            tab_bg,
            size,
            // the summary label's text (DefaultFont) 2 below the label's top, as the lobby draws it
            container(self.lobby_cell(&summary, LobbyFontId::Default, Color::WHITE, 0.0, sy))
                .padding(iced_core::Padding { top: (2.0 * sy).round(), ..iced_core::Padding::ZERO }),
        ));

        if is_direct {
            // Direct Connect `Add` and `Remove` buttons (`DirectConnectCtrl.cfg`)
            let add_btn: Element<'_, Message, R> =
                self.option_button(t.add.clone(), sx, sy).translucent(true).on_press(Message::AddDirectConnect).into();
            layers.push(place_in_tab_bg(
                lan.btn_add,
                tab_bg,
                size,
                ProbeWrap::new("lan_dc_add", t.add.clone(), add_btn),
            ));

            let has_sel = self.snapshot.selected().is_some();
            let remove_btn: Element<'_, Message, R> = self
                .option_button(t.remove.clone(), sx, sy)
                .translucent(true)
                .disabled(!has_sel)
                .on_press_maybe(has_sel.then_some(Message::RemoveDirectConnect))
                .into();
            layers.push(place_in_tab_bg(
                lan.btn_remove,
                tab_bg,
                size,
                ProbeWrap::new("lan_dc_remove", t.remove.clone(), remove_btn),
            ));
        } else {
            // Subtle inline LAN player name field (keeps `lan_player_name` probe & live input working)
            let name_input = text_input("", &self.snapshot.player_name)
                .on_input_maybe((!self.snapshot.in_staging).then_some(Message::PlayerNameChanged))
                .size((11.0 * sy).max(8.0))
                .font(normal())
                .padding([2.0 * sy, 5.0 * sx])
                .style(subtle_input_style);
            layers.push(place_in_tab_bg(
                lan.player_name,
                tab_bg,
                size,
                ProbeWrap::new("lan_player_name", self.snapshot.player_name.clone(), name_input),
            ));
        }

        // Bottom-right three `OptionButtons.png` buttons: Join Game, Host Game, Refresh List
        let joinable = !self.snapshot.in_staging && self.snapshot.selected().is_some_and(|g| g.joinable);
        let join_btn: Element<'_, Message, R> = self
            .option_button(t.join_game.clone(), sx, sy)
            .translucent(true)
            .disabled(!joinable)
            .on_press_maybe(joinable.then_some(Message::JoinSelectedGame))
            .into();
        layers.push(place_in_tab_bg(
            lan.btn_join,
            tab_bg,
            size,
            ProbeWrap::new("lan_join", t.join_game.clone(), join_btn),
        ));

        let host_btn: Element<'_, Message, R> = self
            .option_button(t.host_game.clone(), sx, sy)
            .translucent(true)
            .disabled(self.snapshot.in_staging)
            .on_press_maybe((!self.snapshot.in_staging).then_some(Message::OpenCreateModal))
            .into();
        layers.push(place_in_tab_bg(
            lan.btn_host,
            tab_bg,
            size,
            ProbeWrap::new("lan_host", t.host_game.clone(), host_btn),
        ));

        let refresh_btn: Element<'_, Message, R> = self
            .option_button(refresh.to_owned(), sx, sy)
            .translucent(true)
            .on_press(if pending == 0 { Message::RefreshGames } else { Message::StopRefresh })
            .into();
        layers.push(place_in_tab_bg(
            lan.btn_refresh,
            tab_bg,
            size,
            ProbeWrap::new("lan_refresh", refresh.to_owned(), refresh_btn),
        ));
    }
}

fn bold() -> Font {
    theme::sans(iced_core::font::Weight::Bold)
}

fn normal() -> Font {
    theme::sans(iced_core::font::Weight::Normal)
}

fn input_style(_theme: &iced_core::Theme, status: text_input::Status) -> text_input::Style {
    let border = match status {
        text_input::Status::Focused { .. } => skin::TEXT_ACTIVE,
        _ => Color::WHITE,
    };
    text_input::Style {
        background: INPUT_BG.into(),
        border: Border { color: border, width: 1.0, radius: 0.0.into() },
        icon: Color::WHITE,
        placeholder: skin::TEXT_DISABLED,
        value: Color::WHITE,
        selection: ROW_SELECTED_BG,
    }
}

/// The create form's name field: [`subtle_input_style`] with its text always shown. A text input's status comes from
/// the window's redraw requests, which the game's overlay sends only while an input method composes, so the field
/// is drawn unfocused (its status `Disabled`) as it is typed into and the subtle style's text would not be seen.
fn name_input_style(theme: &iced_core::Theme, status: text_input::Status) -> text_input::Style {
    text_input::Style { value: Color::WHITE, ..subtle_input_style(theme, status) }
}

fn subtle_input_style(_theme: &iced_core::Theme, status: text_input::Status) -> text_input::Style {
    let focused = cfg!(target_os = "unknown") || matches!(status, text_input::Status::Focused { .. });
    text_input::Style {
        background: Color::from_rgba(0.0, 0.0, 0.0, if focused { 0.55 } else { 0.0 }).into(),
        border: Border {
            color: if focused { skin::TEXT_ACTIVE } else { Color::TRANSPARENT },
            width: if focused { 1.0 } else { 0.0 },
            radius: 0.0.into(),
        },
        icon: Color::WHITE,
        placeholder: Color::TRANSPARENT,
        value: if focused { Color::WHITE } else { Color::from_rgba(1.0, 1.0, 1.0, 0.0) },
        selection: ROW_SELECTED_BG,
    }
}

#[cfg(test)]
#[path = "lan_lobby_tests.rs"]
mod tests;

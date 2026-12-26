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
mod forms;
pub mod friends;
mod login;
mod main_tab;
mod panels;
mod rooms;
mod snapshot;
mod splitter;
mod style;
mod text_widgets;
mod texts;
mod update;
pub use splitter::Split;

pub use forms::{
    check_name_and_password, validate_create_account, validate_login, AccountRules, CreateAccountForm, CreateRoomForm,
    FormError, LoginForm,
};
pub use snapshot::{
    ChatChannel, ConnectionStatus, GameFilter, GameStatus, LobbyChatEntry, LobbyGameRow, LobbyInternetSnapshot,
    LobbyModal, LobbyPlayerRow, LobbyRoomRow, LobbySubView, RootTab, Snapshot,
};
use style::{
    input_style, row_button_style, transparent_input_style, BADGE_FRIEND_COLOR, BADGE_MOD_COLOR, ERROR_RED, INPUT_BG,
    LOGIN_PANEL_BG, LOGIN_TITLE_COLOR, MODAL_BACKDROP, MOTD_COLOR, MOTD_LINE_COLOR, MUTED_TEXT, STATUS_FULL_COLOR,
    STATUS_OPEN_COLOR, STATUS_PROGRESS_COLOR, SUBHEADER_COLOR, SYSTEM_CHAT_COLOR, TIMESTAMP_COLOR, WHISPER_COLOR,
};
pub use texts::Texts;
use texts::{fill_marks, fill_marks_with_room};
pub mod users;

use super::lobby_screens::chat::{parse_chat_commands, with_history, ChatInput, Recall};
pub use super::lobby_screens::chat::{parse_chat_input, whisper_commands, ParsedChat};
use crate::lobby::types::WhisperTarget;
use crate::lobby::types::{InternetFriend, InternetFriendAction};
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

/// Maximum number of room rows probed in the Room List sidebar.
pub const MAX_PROBED_ROOMS: usize = 12;
/// Maximum number of game rows probed in the Game List table.
pub const MAX_PROBED_GAMES: usize = 16;
/// Maximum number of player rows probed in the Player List sidebar.
pub const MAX_PROBED_PLAYERS: usize = 16;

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

/// Host abstraction for reading Internet state without live sockets or `unsafe`.
pub trait LobbyInternetHost {
    /// This player is in a game: its room is the Game tab.
    fn in_staging(&mut self) -> bool {
        false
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
    SubmitGuest,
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
    Guest { name: String },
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

    #[cfg(not(target_os = "unknown"))]
    pub fn load() -> Result<Assets, String> {
        Ok(Self::from_skin(LobbySkinAssets::load()?))
    }

    pub fn from_skin(skin: LobbySkinAssets) -> Self {
        Assets { skin, fonts: LobbyFonts::installed() }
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
                    self.snapshot.in_staging.then_some(Message::ReturnToGame),
                ],
                0,
                (!self.snapshot.in_staging).then_some(1),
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

#[cfg(test)]
#[path = "lobby_internet_tests.rs"]
mod tests;

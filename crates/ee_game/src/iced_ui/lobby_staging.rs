//! The EE multiplayer game room (staging) in iced (Phase 2.4d, `docs/progress/iced-migration-plan.md`):
//! - **The eight player slots (+ observers when the lobby has them)**: the host sets an empty slot open, to a
//!   computer player or closed (`PlayerOptionsCtrl.UserNameCombo*`), and each player's team and colour (the lobby's
//!   palette, unique per slot); ready marks; the host's kick and ban.
//! - **The game's options** (the host edits them, the others read them): the game type and its file, the map type
//!   (the game's random map generators), map size, starting and ending epoch, resources, game variant, difficulty,
//!   game speed, the unit limit, and the rule flags (reveal map, lock teams, lock speed, custom civilizations).
//! - **The game file's transfer** (a scenario or a saved game): each player's percentage.
//! - **The game room's chat, Ready (the others), Start Game and Leave / Dissolve Game.**
//!
//! Every text is the lobby's, by the old GUI's ids (`crate::lobby::strings`: [`Texts`]); the lists the
//! game's option values index are `GameOptionsCtrl`'s, the map types and colours come from the game. A pure-Rust
//! state machine over [`LobbyStagingHost`] with zero `unsafe`, wired in `iced_ui/mod.rs`.

mod game_options;
mod player_options;
mod room;
mod snapshot;
mod texts;
mod update;

use super::lobby_screens::chat::{parse_chat_commands, with_history, ChatInput, ParsedChat, Recall};
use crate::computer_menu;
use crate::lobby::types::{GameWhisper, JoinRequest, LanTab, StagingBrowser, WhisperTarget};
use ee_iced::{Element, ProbeWrap, UiRenderer};
use iced_core::{alignment, Border, Color, Font, Length, Size};
use iced_widget::{button, column, container, scrollable, text, text_input, Space};

use super::lobby_screens::fonts::{self as lobby_fonts, LobbyFontId, LobbyFonts};
use super::lobby_screens::skin::{
    self, place_design, LobbyButton, LobbyCheck, LobbyCombo, LobbySkinAssets, NineSlicePanel, SunkenFrame3D,
};
use super::theme::{self, DESIGN};
use super::toolkit_text::FontCache;

pub use room::{
    ChatEntry, FileTransferState, GameMode, GameSettings, LaunchBlockReason, ObserverKind, ObserverSlot, PlayerSlot,
    PlayerTransfer, SlotKind, TeamChoice, TransferStatus,
};
pub use snapshot::Snapshot;
pub use texts::{chat_text, chat_text_with, Texts};

/// Number of playable slots in Empire Earth multiplayer (`EELobbyGame::mSlots[8]`).
pub const MAX_PLAYER_SLOTS: usize = 8;
/// Number of dedicated observer slots shown below the player matrix (when the lobby reports any).
pub const MAX_OBSERVER_SLOTS: usize = 2;
/// The network lobby uses the stock game-wide unit limits.
pub const UNIT_LIMIT_STEP: u32 = 50;
pub const UNIT_LIMIT_COUNT: usize = (ee_data::player::MAX_UNIT_LIMIT / UNIT_LIMIT_STEP) as usize;
/// Number of Wonders choices (`WondersOff`, `"1"`..=`"6"`).
pub const WONDERS_COUNT: usize = 7;

/// Unit limit option labels in ascending order.
pub fn unit_limit_options() -> Vec<String> {
    (1..=UNIT_LIMIT_COUNT).map(|i| (i as u32 * UNIT_LIMIT_STEP).to_string()).collect()
}

/// Index into [`unit_limit_options`] for a raw unit limit (`0` or out of range clamps to `0..UNIT_LIMIT_COUNT`).
pub fn unit_limit_index(limit: u32) -> usize {
    (limit / UNIT_LIMIT_STEP).saturating_sub(1).min((UNIT_LIMIT_COUNT - 1) as u32) as usize
}

/// Raw unit limit for an index into [`unit_limit_options`].
pub fn unit_limit_from_index(idx: usize) -> u32 {
    ((idx.min(UNIT_LIMIT_COUNT - 1) + 1) as u32) * UNIT_LIMIT_STEP
}

const USER_KEYS: [&str; MAX_PLAYER_SLOTS + MAX_OBSERVER_SLOTS] = [
    "ws_user_0",
    "ws_user_1",
    "ws_user_2",
    "ws_user_3",
    "ws_user_4",
    "ws_user_5",
    "ws_user_6",
    "ws_user_7",
    "ws_user_8",
    "ws_user_9",
];
const SLOT_KIND_KEYS: [&str; MAX_PLAYER_SLOTS] = [
    "ws_slot_kind_0",
    "ws_slot_kind_1",
    "ws_slot_kind_2",
    "ws_slot_kind_3",
    "ws_slot_kind_4",
    "ws_slot_kind_5",
    "ws_slot_kind_6",
    "ws_slot_kind_7",
];

const SLOT_TEAM_KEYS: [&str; MAX_PLAYER_SLOTS] = [
    "ws_slot_team_0",
    "ws_slot_team_1",
    "ws_slot_team_2",
    "ws_slot_team_3",
    "ws_slot_team_4",
    "ws_slot_team_5",
    "ws_slot_team_6",
    "ws_slot_team_7",
];

const SLOT_COLOR_KEYS: [&str; MAX_PLAYER_SLOTS] = [
    "ws_slot_color_0",
    "ws_slot_color_1",
    "ws_slot_color_2",
    "ws_slot_color_3",
    "ws_slot_color_4",
    "ws_slot_color_5",
    "ws_slot_color_6",
    "ws_slot_color_7",
];

const SLOT_OBSERVE_KEYS: [&str; MAX_PLAYER_SLOTS] = [
    "ws_slot_observe_0",
    "ws_slot_observe_1",
    "ws_slot_observe_2",
    "ws_slot_observe_3",
    "ws_slot_observe_4",
    "ws_slot_observe_5",
    "ws_slot_observe_6",
    "ws_slot_observe_7",
];

const SLOT_KICK_KEYS: [&str; MAX_PLAYER_SLOTS] = [
    "ws_slot_kick_0",
    "ws_slot_kick_1",
    "ws_slot_kick_2",
    "ws_slot_kick_3",
    "ws_slot_kick_4",
    "ws_slot_kick_5",
    "ws_slot_kick_6",
    "ws_slot_kick_7",
];

const SLOT_BAN_KEYS: [&str; MAX_PLAYER_SLOTS] = [
    "ws_slot_ban_0",
    "ws_slot_ban_1",
    "ws_slot_ban_2",
    "ws_slot_ban_3",
    "ws_slot_ban_4",
    "ws_slot_ban_5",
    "ws_slot_ban_6",
    "ws_slot_ban_7",
];

const SLOT_CITIZENS_KEYS: [&str; MAX_PLAYER_SLOTS] = [
    "ws_slot_citizens_0",
    "ws_slot_citizens_1",
    "ws_slot_citizens_2",
    "ws_slot_citizens_3",
    "ws_slot_citizens_4",
    "ws_slot_citizens_5",
    "ws_slot_citizens_6",
    "ws_slot_citizens_7",
];

const OBS_KIND_KEYS: [&str; MAX_OBSERVER_SLOTS] = ["ws_obs_kind_0", "ws_obs_kind_1"];
const OBS_KICK_KEYS: [&str; MAX_OBSERVER_SLOTS] = ["ws_obs_kick_0", "ws_obs_kick_1"];
const OBS_BAN_KEYS: [&str; MAX_OBSERVER_SLOTS] = ["ws_obs_ban_0", "ws_obs_ban_1"];
const OBS_READY_KEYS: [&str; MAX_OBSERVER_SLOTS] = ["ws_obs_ready_0", "ws_obs_ready_1"];

/// Bottom tab of the staging room (`GameStagingCtrl.cfg`'s `BottomTabCtrl`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StagingTab {
    #[default]
    GameOptions,
    TeamChat,
}

impl StagingTab {
    pub const fn from_index(idx: u8) -> Self {
        match idx {
            1 => StagingTab::TeamChat,
            _ => StagingTab::GameOptions,
        }
    }

    pub const fn index(self) -> u8 {
        match self {
            StagingTab::GameOptions => 0,
            StagingTab::TeamChat => 1,
        }
    }
}

/// Design-space (`1024x768`) rectangles for the staging room's `Team Chat` tab and inactive/active tab states.
const BOTTOM_TAB_0_INACTIVE: [f32; 4] = [16.0, 361.0, 141.0, 387.0];
const BOTTOM_TAB_1_ACTIVE: [f32; 4] = [139.0, 359.0, 238.0, 388.0];
const TEAM_CHAT_LOG: [f32; 4] = [19.0, 392.0, 1005.0, 647.0];
const TEAM_CHAT_INPUT_BOX: [f32; 4] = [19.0, 652.0, 1005.0, 677.0];
const TEAM_CHAT_INPUT: [f32; 4] = [21.0, 654.0, 941.0, 675.0];
const TEAM_CHAT_SEND: [f32; 4] = [942.0, 654.0, 1003.0, 676.0];
const ENTERING_CHAT_COLOR: Color = Color::from_rgb8(0x99, 0x99, 0x99);

/// Palette constants matching the lobby's staging room (`_LobbySkin.cfg`).
const MUTED_TEXT: Color = skin::TEXT_DISABLED;
const SYSTEM_CHAT_COLOR: Color = Color::from_rgb8(0xAA, 0xAA, 0xFF);
const STATUS_GOOD_COLOR: Color = Color::from_rgb8(110, 225, 130);
const STATUS_WARN_COLOR: Color = Color::from_rgb8(235, 180, 65);
const STATUS_BAD_COLOR: Color = Color::from_rgb8(230, 95, 95);
const ROW_SELECTED_BG: Color = skin::HILIGHT_BG;

/// port: a computer slot's AI and difficulty, and an AI the host's slot menu offers (the shared computer menu).
pub use crate::computer_menu::{ComputerAi, ComputerChoice};

/// Host abstraction for reading staging room state without live sockets.
pub trait LobbyStagingHost {
    fn chat_peers(&mut self) -> Vec<WhisperTarget> {
        Vec::new()
    }
    fn join_requests(&mut self) -> Vec<JoinRequest> {
        Vec::new()
    }
    fn internet(&mut self) -> bool {
        false
    }
    /// The lobby's texts (the installed language's).
    fn texts(&mut self) -> Texts;
    /// The random map types' names (the game's generators, as the old GUI's map type combo lists them): the map
    /// type option is an index into them.
    fn map_types(&mut self) -> Vec<String>;
    /// The lobby's player colours (red, green, blue): a slot's colour is an index into them.
    fn colors(&mut self) -> Vec<[u8; 3]>;
    fn local_player_id(&mut self) -> u16;
    fn local_player_name(&mut self) -> String;
    fn is_host(&mut self) -> bool;
    fn slots(&mut self) -> Vec<PlayerSlot>;
    /// port: the AIs the host's slot menu offers (none: the lobby's one plain Computer).
    fn computer_ais(&mut self) -> Vec<ComputerAi> {
        Vec::new()
    }
    /// The observers (none: the lobby has no observer slots, and the room shows none).
    fn observers(&mut self) -> Vec<ObserverSlot>;
    fn settings(&mut self) -> GameSettings;
    fn file_transfer(&mut self) -> Option<FileTransferState>;
    fn chat_log(&mut self) -> Vec<ChatEntry>;
    fn status_banner(&mut self) -> String;
    /// Active bottom tab (`Game Options` vs `Team Chat`) from the live staging `BottomTabCtrl`.
    fn active_tab(&mut self) -> StagingTab {
        StagingTab::GameOptions
    }
}

/// Messages produced by staging room widgets and timers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Message {
    // Player & observer slot controls
    CycleSlotKind(usize),
    SetSlotKind(usize, SlotKind),
    CycleSlotTeam(usize),
    SetSlotTeam(usize, TeamChoice),
    CycleSlotColor(usize),
    SetSlotColor(usize, u8),
    CycleSlotCitizens(usize),
    SetSlotCitizens(usize, u8),
    ToggleObserve(usize),
    SelectUser(WhisperTarget),
    KickSelected(WhisperTarget),
    KickPlayer(u16),
    BanPlayer(u16),
    CycleObserverKind(usize),
    SetObserverKind(usize, ObserverKind),
    // Game settings (Host-only)
    GameModeSelected(usize),
    MapTypeSelected(usize),
    MapSizeSelected(usize),
    StartEpochSelected(usize),
    EndEpochSelected(usize),
    ResourcesSelected(usize),
    VariantSelected(usize),
    DifficultySelected(usize),
    GameSpeedSelected(usize),
    UnitLimitSelected(usize),
    WondersSelected(usize),
    ToggleRevealMap,
    ToggleLockTeams,
    ToggleLockSpeed,
    ToggleLockDifficulty,
    ToggleCustomCivs,
    ToggleVictory,
    // File transfer progress update
    UpdateTransferProgress {
        player_id: u16,
        percent: u8,
        status: TransferStatus,
    },
    // Chat & bottom tabs
    ChatInputChanged(String),
    RecallChat(Recall),
    SendChat,
    TeamChatInputChanged(String),
    RecallTeamChat(Recall),
    SendTeamChat,
    SelectTab(StagingTab),
    Browse(StagingBrowser),
    AnswerJoin {
        key: u64,
        accept: bool,
    },
    // Ready & launch
    ToggleReady,
    LaunchGame,
    LeaveGame,
    /// The page's Logout: out of the game and the lobby.
    Logout,
}

/// Actions dispatched from the graphics thread back to the UI thread.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    SetSlotKind {
        slot: usize,
        kind: SlotKind,
    },
    SetSlotTeam {
        slot: usize,
        team: TeamChoice,
    },
    SetSlotColor {
        slot: usize,
        color_idx: u8,
    },
    SetSlotCitizens {
        slot: usize,
        citizens: u8,
    },
    SetObserving {
        slot: usize,
        observing: bool,
    },
    KickPlayer {
        player_id: u16,
        ban: bool,
    },
    SetObserverKind {
        slot: usize,
        kind: ObserverKind,
    },
    SetGameMode(GameMode),
    SetMapType(usize),
    SetMapSize(usize),
    SetEpochRange {
        start: usize,
        end: usize,
    },
    SetResources(usize),
    SetVariant(usize),
    SetDifficulty(usize),
    SetGameSpeed(usize),
    SetUnitLimit(u32),
    SetWonders(usize),
    SetFlag {
        name: &'static str,
        value: bool,
    },
    SendChat(String),
    SendTeamChat(String),
    ClearChat {
        team: bool,
    },
    ChatCommand {
        line: String,
        team: bool,
    },
    SendWhisper {
        target: WhisperTarget,
        text: String,
    },
    SelectTab(StagingTab),
    Browse(StagingBrowser),
    AnswerJoin {
        key: u64,
        accept: bool,
    },
    SetReady(bool),
    LaunchGame,
    LeaveGame,
    /// The page's Logout: out of the game and the lobby.
    Logout,
}

/// Graphics assets for the Multiplayer Staging Room screen.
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

/// Interactive state of the Multiplayer Staging Room screen on the graphics thread.
pub struct LobbyStagingScreen {
    assets: Assets,
    snapshot: Snapshot,
    chat_input: ChatInput,
    team_chat_input: ChatInput,
    selected_user: Option<WhisperTarget>,
    fonts: FontCache,
}

impl LobbyStagingScreen {
    /// The lobby's pictures to upload before the first frame ([`LobbySkinAssets::preload_images`]).
    pub fn preload_images(&self) -> Vec<iced_core::image::Handle> {
        self.assets.skin.preload_images()
    }

    /// The scale the screen is drawn at (the frame's physical pixels per logical one): its text's drop shadow
    /// depends on it.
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
        LobbyStagingScreen {
            assets,
            snapshot,
            chat_input: ChatInput::default(),
            team_chat_input: ChatInput::default(),
            selected_user: None,
            fonts: FontCache::default(),
        }
    }

    /// Replaces the snapshot on (re)open.
    pub fn set_snapshot(&mut self, snapshot: Snapshot) {
        self.snapshot = snapshot;
        self.chat_input = ChatInput::default();
        self.team_chat_input = ChatInput::default();
        self.selected_user = None;
    }

    /// Live refresh from the UI thread: preserves local chat drafts.
    pub fn refresh_snapshot(&mut self, snapshot: Snapshot) {
        // Routing IDs can be recycled after a disconnect. Keep a selection only for the same person.
        if self.snapshot.settings.game_name != snapshot.settings.game_name
            || self.snapshot.is_host != snapshot.is_host
            || self.selected_user.as_ref().is_some_and(|target| !snapshot.roster().any(|peer| peer == *target))
        {
            self.selected_user = None;
        }
        self.snapshot = snapshot;
    }

    fn kick_target(&self) -> Option<&WhisperTarget> {
        self.selected_user
            .as_ref()
            .filter(|target| self.snapshot.is_host && target.id.0 != self.snapshot.local_player_id)
    }

    pub fn snapshot(&self) -> &Snapshot {
        &self.snapshot
    }

    pub fn chat_input(&self) -> &str {
        &self.chat_input.value
    }

    pub fn team_chat_input(&self) -> &str {
        &self.team_chat_input.value
    }

    /// Helper to render a single-line lobby label using the toolkit's font metrics (`toolkit_text`) when available.
    fn heading_label<'a, R: UiRenderer + 'static>(
        &self,
        content: &str,
        font: LobbyFontId,
        scale: f32,
        color: Color,
    ) -> Element<'a, Message, R> {
        let lobby = self.assets.fonts.get(font);
        let (px, bold) = (lobby.px(scale), lobby.bold);
        if let Some(text) = lobby_fonts::lobby_text(&self.fonts, lobby, scale, content, color) {
            text.into()
        } else {
            let weight = if bold { iced_core::font::Weight::Bold } else { iced_core::font::Weight::Normal };
            text(content.to_owned()).size(px as f32).font(theme::sans(weight)).color(color).into()
        }
    }

    // A scrollable gives its children unbounded height. Measure each wrapped row instead of using
    // the fill-height labels that work in the fixed panels.
    fn chat_label<'a, R: UiRenderer + 'static>(
        &self,
        content: &str,
        sy: f32,
        color: Color,
        width: f32,
    ) -> Element<'a, Message, R> {
        let lobby = self.assets.fonts.get(LobbyFontId::Default);
        match lobby_fonts::lobby_paragraph(&self.fonts, lobby, sy, content, color, width, false) {
            Some(t) => t.into(),
            None => text(content.to_owned())
                .size(lobby.px(sy) as f32)
                .font(theme::sans(iced_core::font::Weight::Normal))
                .color(color)
                .width(width)
                .into(),
        }
    }

    /// Builds the iced view tree for the staging room at logical `size`.
    pub fn view<R: UiRenderer + 'static>(&self, size: Size) -> Element<'_, Message, R> {
        let (sx, sy) = (size.width / DESIGN.width, size.height / DESIGN.height);
        // Portrait stretches the rows vertically. Keep type and icons
        // proportional to their columns on narrow touch screens.
        #[cfg(target_os = "unknown")]
        let sy = sy.min(sx * 1.1);
        let font_bold = theme::sans(iced_core::font::Weight::Bold);
        let font_norm = theme::sans(iced_core::font::Weight::Normal);
        let t = &self.snapshot.texts;
        let skin = &self.assets.skin;
        // the lobby's fonts at the surface's scale (the lobby's surface is 1024 x 768): the text `DefaultFont`, the
        // push and option buttons and the option tabs `MediumFont` (`_LobbySkin.cfg`)
        let fonts = &self.assets.fonts;
        let lbl_px = fonts.get(LobbyFontId::Default).px(sy) as f32;
        let btn_px = fonts.get(LobbyFontId::Medium).px(sy) as f32;
        let tab_px = btn_px;

        let mut layers: Vec<Element<'_, Message, R>> = Vec::new();

        let mut st = skin.layout.staging.clone();
        // Root tabs keep their native pixel height. On a shorter viewport leave the game title below
        // them and shorten the two scroll areas, keeping their bottom edges aligned with their inputs.
        if sy > 0.0 && sy < 1.0 {
            let offset = st.game_label[1] / sy - st.game_label[1];
            st.game_label[1] += offset;
            st.game_label[3] += offset;
            st.chat_log[1] += offset;
            st.user_list[1] += offset;
            // The banner also keeps its native pixel height.
            let footer = DESIGN.height - skin.layout.root.tab_bg[3];
            st.bottom_frame[3] -= footer / sy - footer;
        }

        // 1. GameLabel (`Game: <name>`, bold via toolkit_text metrics)
        let game_title = format!("{}: {}", t.game_prefix, self.snapshot.settings.game_name);
        layers.push(place_design(
            st.game_label,
            size,
            self.heading_label::<R>(&game_title, LobbyFontId::Bold, sy, Color::WHITE),
        ));

        // 2. Top-left GameChat (`GameStagingCtrl.cfg`)
        let mut lines = column![].spacing(1.0 * sy).width(Length::Fill);
        let width = ((st.chat_log[2] - st.chat_log[0] - 12.) * sx - 12.).max(1.);
        for entry in self.snapshot.chat.iter().filter(|e| !e.is_team) {
            let (line_str, color) = entry.display(t);
            let line = self.chat_label::<R>(&line_str, sy, color, width);
            lines = lines.push(line);
        }
        // Pending join decisions stay next to the latest message in a long transcript.
        if self.snapshot.internet && self.snapshot.is_host {
            for request in &self.snapshot.join_requests {
                let template = if request.comment.is_empty() { &t.ask_to_join } else { &t.ask_to_join_expl };
                let line = crate::lobby::strings::chat_line(
                    template,
                    [&request.player, &t.accept, &t.reject],
                    [&request.comment, ""],
                );
                let answer = |label: &str, accept: bool| {
                    let button = self
                        .option_button(label, sx, sy)
                        .translucent(true)
                        .on_press(Message::AnswerJoin { key: request.key, accept });
                    container(button).width(110. * sx).height(24. * sy)
                };
                lines = lines
                    .push(text(line).size(lbl_px).color(SYSTEM_CHAT_COLOR))
                    .push(iced_widget::row![answer(&t.accept, true), answer(&t.reject, false)].spacing(4. * sx));
            }
        }
        layers.push(place_design(
            st.chat_log,
            size,
            SunkenFrame3D { thickness: 2.0, fill: Some(skin::TRANSLUCENT_BG) },
        ));
        layers.push(place_design(
            [st.chat_log[0] + 2.0, st.chat_log[1] + 2.0, st.chat_log[2] - 2.0, st.chat_log[3] - 2.0],
            size,
            container(scrollable(lines).anchor_bottom().width(Length::Fill).height(Length::Fill))
                .padding([2.0 * sy, 4.0 * sx])
                .width(Length::Fill)
                .height(Length::Fill),
        ));

        layers.push(place_design(
            [st.chat_input_box[0] + 2.0, st.chat_input_box[1] + 2.0, st.chat_send[0], st.chat_input_box[3] - 2.0],
            size,
            container(Space::new().width(Length::Fill).height(Length::Fill))
                .width(Length::Fill)
                .height(Length::Fill)
                .style(translucent_box_style),
        ));
        layers.push(place_design(st.chat_input_box, size, SunkenFrame3D { thickness: 2.0, fill: None }));
        let chat_edit = text_input("", &self.chat_input.value)
            .on_input(Message::ChatInputChanged)
            .on_submit(Message::SendChat)
            .size(lbl_px)
            .font(font_norm)
            .padding([2.0 * sy, 4.0 * sx])
            .style(transparent_input_style);
        layers.push(place_design(
            st.chat_input,
            size,
            ProbeWrap::new(
                "ws_chat_input",
                self.chat_input.value.clone(),
                with_history(chat_edit, Message::RecallChat),
            ),
        ));

        let send_btn: Element<'_, Message, R> = self
            .option_button(t.send.clone(), sx, sy)
            .translucent(true)
            .single_line(true)
            .on_press(Message::SendChat)
            .into();
        layers.push(place_design(st.chat_send, size, ProbeWrap::new("ws_chat_send", t.send.clone(), send_btn)));

        // 3. Middle splitter buttons: Start Game / Ready stacked over Dissolve / Leave Game
        let (primary_key, primary_label, primary_msg, primary_disabled) = if self.snapshot.is_host {
            let ok = self.snapshot.can_launch();
            ("ws_launch", t.start_game.clone(), ok.then_some(Message::LaunchGame), !ok)
        } else {
            let label = if self.snapshot.local_is_ready() { t.not_ready.clone() } else { t.ready.clone() };
            let ok = self.snapshot.local_can_ready();
            ("ws_ready", label, ok.then_some(Message::ToggleReady), !ok)
        };
        let primary_btn: Element<'_, Message, R> = self
            .option_button(primary_label.clone(), sx, sy)
            .translucent(true)
            .single_line(true)
            .disabled(primary_disabled)
            .on_press_maybe(primary_msg)
            .into();
        layers.push(place_design(st.start_btn, size, ProbeWrap::new(primary_key, primary_label, primary_btn)));

        let leave_label = if self.snapshot.is_host { t.dissolve_game.clone() } else { t.leave_game.clone() };
        let leave_btn: Element<'_, Message, R> = self
            .option_button(leave_label.clone(), sx, sy)
            .translucent(true)
            .single_line(true)
            .on_press(Message::LeaveGame)
            .into();
        layers.push(place_design(st.leave_btn, size, ProbeWrap::new("ws_leave", leave_label, leave_btn)));

        // 4. Top-right GameUserList (`GameUserListCtrl.cfg`) + Kick button
        let mut users = column![].spacing(1.0 * sy).width(Length::Fill);
        let width = ((st.user_list[2] - st.user_list[0] - 56.) * sx - 12.).max(1.);
        for (key, peer) in USER_KEYS.into_iter().zip(self.snapshot.roster()) {
            let selected = self.selected_user.as_ref() == Some(&peer);
            let label = self.chat_label::<R>(&peer.name, sy, Color::WHITE, width);
            let row = button(label)
                .padding(0)
                .width(Length::Fill)
                .style(move |_, status| button::Style {
                    background: if selected {
                        Some(skin::HILIGHT_BG.into())
                    } else if matches!(status, button::Status::Hovered | button::Status::Pressed) {
                        Some(Color { a: 0.45, ..skin::HILIGHT_BG }.into())
                    } else {
                        None
                    },
                    text_color: Color::WHITE,
                    ..Default::default()
                })
                .on_press(Message::SelectUser(peer.clone()));
            users = users.push(ProbeWrap::new(key, peer.name, row));
        }
        layers.push(place_design(
            st.user_list,
            size,
            SunkenFrame3D { thickness: 2.0, fill: Some(skin::TRANSLUCENT_BG) },
        ));
        layers.push(place_design(
            [st.user_list[0] + 2.0, st.user_list[1] + 2.0, st.user_list[2] - 2.0, st.user_list[3] - 2.0],
            size,
            container(scrollable(users).width(Length::Fill).height(Length::Fill))
                .padding(iced_core::Padding { top: 2.0 * sy, right: 6.0 * sx, bottom: 2.0 * sy, left: 46.0 * sx })
                .width(Length::Fill)
                .height(Length::Fill),
        ));
        let kick = self
            .option_button(t.kick.clone(), sx, sy)
            .translucent(true)
            .single_line(true)
            .disabled(self.kick_target().is_none())
            .on_press_maybe(self.kick_target().cloned().map(Message::KickSelected));
        layers.push(place_design(st.kick_btn, size, ProbeWrap::new("ws_user_kick", t.kick.clone(), kick)));

        // 5. BottomTabCtrl: Game Options / Team Chat tabs + translucent TabBorder frame
        let team_active = self.snapshot.active_tab == StagingTab::TeamChat;
        let tab0_rect = if team_active { BOTTOM_TAB_0_INACTIVE } else { st.bottom_tab_0 };
        let tab1_rect = if team_active { BOTTOM_TAB_1_ACTIVE } else { st.bottom_tab_1 };
        let tab0_btn: Element<'_, Message, R> =
            LobbyButton::<Message>::new(skin.option_button.clone(), t.game_options.clone(), tab_px, sx, sy)
                .translucent(true)
                .single_line(true)
                .on_press(Message::SelectTab(StagingTab::GameOptions))
                .into();
        let tab1_btn: Element<'_, Message, R> =
            LobbyButton::<Message>::new(skin.option_button.clone(), t.team_chat.clone(), tab_px, sx, sy)
                .translucent(true)
                .single_line(true)
                .on_press(Message::SelectTab(StagingTab::TeamChat))
                .into();
        let tab0_elem =
            place_design(tab0_rect, size, ProbeWrap::new("ws_tab_game_options", t.game_options.clone(), tab0_btn));
        let tab1_elem =
            place_design(tab1_rect, size, ProbeWrap::new("ws_tab_team_chat", t.team_chat.clone(), tab1_btn));

        // Inactive tab renders behind the tab frame; active tab renders in front (raised).
        let (inactive_tab, active_tab) = if team_active { (tab0_elem, tab1_elem) } else { (tab1_elem, tab0_elem) };
        layers.push(inactive_tab);
        layers.push(place_design(st.bottom_frame, size, NineSlicePanel::new(skin.tab_border.clone(), sx, sy)));
        layers.push(place_design(
            st.bottom_frame,
            size,
            container(Space::new().width(Length::Fill).height(Length::Fill))
                .width(Length::Fill)
                .height(Length::Fill)
                .style(translucent_box_style),
        ));
        layers.push(active_tab);
        if team_active {
            self.push_team_chat_layers(&mut layers, size, sx, sy, st.bottom_frame[3], font_norm);
        } else {
            // 6. Bottom-left GameOptionsCtrl (exact 3-column layout matching `GameOptionsCtrl.cfg`)
            self.push_game_options_layers(&mut layers, size, sx, sy, font_bold);
            // 7. Bottom-right PlayerOptionsCtrl (exact 8-row layout matching `PlayerOptionsCtrl.cfg`)
            self.push_player_options_layers(&mut layers, size, sx, sy, st.bottom_frame[3], font_norm);
        }

        if self.snapshot.internet {
            return skin::lobby_internet_chrome_tabs(
                skin,
                size,
                // the Internet page's tabs
                &[&t.lobby_tab, &t.game_tab],
                &[Some("ws_lobby"), None],
                &[Some(Message::Browse(StagingBrowser::Internet)), None],
                1,
                None,
                &t.logout,
                "ws_logout",
                Some(Message::Logout),
                layers,
            );
        }
        let browse = |tab| Some(Message::Browse(StagingBrowser::Lan(tab)));
        skin::lobby_root_chrome_tabs(
            skin,
            size,
            &[&t.lan_tab, &t.direct_connect_tab, &t.game_tab, &t.options_tab, &t.help_tab],
            &[Some("ws_lan"), Some("ws_direct"), None, Some("ws_options"), Some("ws_help")],
            &[browse(LanTab::Lan), browse(LanTab::DirectConnect), None, browse(LanTab::Options), browse(LanTab::Help)],
            2,
            true,
            &t.logout,
            "ws_logout",
            Some(Message::Logout),
            layers,
        )
    }

    fn push_team_chat_layers<'a, R: UiRenderer + 'static>(
        &'a self,
        layers: &mut Vec<Element<'a, Message, R>>,
        size: Size,
        sx: f32,
        sy: f32,
        bottom: f32,
        font_norm: Font,
    ) {
        let t = &self.snapshot.texts;
        let dy = bottom - self.assets.skin.layout.staging.bottom_frame[3];
        let shift = |[l, t, r, b]: [f32; 4]| [l, t + dy, r, b + dy];
        let mut log = TEAM_CHAT_LOG;
        log[3] += dy;
        // the team chat's text `DefaultFont`, its Send button `MediumFont` (the lobby's fonts, `lobby_screens::fonts`)
        let lbl_px = self.assets.fonts.get(LobbyFontId::Default).px(sy) as f32;

        let mut lines = column![].spacing(1.0 * sy).width(Length::Fill);
        let width = ((TEAM_CHAT_LOG[2] - TEAM_CHAT_LOG[0] - 12.) * sx - 12.).max(1.);
        if !self.snapshot.settings.game_name.is_empty() && !t.entering_room.is_empty() {
            let filled = crate::lobby::strings::fill(&t.entering_room, &[&self.snapshot.settings.game_name]);
            let entering = chat_text(&filled, "");
            lines = lines.push(self.chat_label::<R>(&entering, sy, ENTERING_CHAT_COLOR, width));
        }
        for entry in self.snapshot.chat.iter().filter(|e| e.is_team) {
            let (line_str, color) = entry.display(t);
            lines = lines.push(self.chat_label::<R>(&line_str, sy, color, width));
        }
        layers.push(place_design(log, size, SunkenFrame3D { thickness: 2.0, fill: None }));
        layers.push(place_design(
            [TEAM_CHAT_LOG[0] + 2.0, TEAM_CHAT_LOG[1] + 2.0, TEAM_CHAT_LOG[2] - 2.0, log[3] - 2.0],
            size,
            container(scrollable(lines).anchor_bottom().width(Length::Fill).height(Length::Fill))
                .padding([2.0 * sy, 4.0 * sx])
                .width(Length::Fill)
                .height(Length::Fill),
        ));

        layers.push(place_design(shift(TEAM_CHAT_INPUT_BOX), size, SunkenFrame3D { thickness: 2.0, fill: None }));
        let team_edit = text_input("", &self.team_chat_input.value)
            .on_input(Message::TeamChatInputChanged)
            .on_submit(Message::SendTeamChat)
            .size(lbl_px)
            .font(font_norm)
            .padding([2.0 * sy, 4.0 * sx])
            .style(transparent_input_style);
        layers.push(place_design(
            shift(TEAM_CHAT_INPUT),
            size,
            ProbeWrap::new(
                "ws_team_chat_input",
                self.team_chat_input.value.clone(),
                with_history(team_edit, Message::RecallTeamChat),
            ),
        ));

        let send_btn: Element<'a, Message, R> = self
            .option_button(t.send.clone(), sx, sy)
            .translucent(true)
            .single_line(true)
            .on_press(Message::SendTeamChat)
            .into();
        layers.push(place_design(
            shift(TEAM_CHAT_SEND),
            size,
            ProbeWrap::new("ws_team_chat_send", t.send.clone(), send_btn),
        ));
    }
}

fn translucent_box_style(_theme: &iced_core::Theme) -> container::Style {
    container::Style { background: Some(skin::TRANSLUCENT_BG.into()), ..Default::default() }
}

fn transparent_input_style(_theme: &iced_core::Theme, _status: text_input::Status) -> text_input::Style {
    text_input::Style {
        background: Color::TRANSPARENT.into(),
        border: Border::default(),
        icon: Color::WHITE,
        placeholder: skin::TEXT_DISABLED,
        value: Color::WHITE,
        selection: ROW_SELECTED_BG,
    }
}

#[cfg(test)]
#[path = "lobby_staging_tests.rs"]
mod tests;

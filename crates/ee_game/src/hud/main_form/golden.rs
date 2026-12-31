//! The main game form's recorded traces (`golden_main_form*.txt`, `golden_mouse_modes.txt`): the original's calls by
//! number. The numbers live only here. A test host that implements [`Trace`] gets the form's and the mouse modes' traits,
//! each method answered from its recorded call.

use crate::commands::game_actions::CastFeedback;
use crate::commands::game_actions_host::PointedTile;
use crate::hud::main_form::{
    ChatHost, ClockMode, ControlGroup, FormAction, FormHost, HeldUnit, HotKeyMode, MainPanel, Picked, Retired,
    StatusHost,
};
use crate::hud::main_form::{FormHotKey, CHAT_LINES, EE_SCREENS_MF_ERROR_LINES};
use crate::hud::resource::Resource;
use crate::iced_ui::hud::{Background, Control};
use crate::input::camera::CameraEvent;
use crate::input::mouse_modes::*;
use crate::rts::mouse::PointerShape;
use crate::ui_runtime::cpp_events::ScreenEvent;
use ee_audio::sound::managerobj::SampleId;
use ee_base::lle_enums::KeyCode;
use ee_sim::game_ids::EESoundID;
use ee_sim::ids::{CalamityId, ClassId, PlayerHandle, PlayerId, TechnologyId};
use ee_sim::ids::{FamilyId, SavedUnitId};
use ee_sim::tech::calamity_class::TargetKind;
use ee_sim::World;

/// The recorded calls. 130 and 141 are retired and never asked, nor is [`GHOST_LOCK`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub(crate) enum Op {
    ErrorLock = 1,
    HasPlayer = 2,
    GroupHasFirst = 3,
    HasViewed = 4,
    SetUnitSelected = 5,
    Field = 6,
    SetField = 7,
    LogLine = 8,
    ViewRect = 9,
    IsCurrent = 10,
    AddDirty = 11,
    Poll = 12,
    Group = 13,
    MouseCaptured = 14,
    Scroll = 15,
    Pick = 16,
    PickedTile = 17,
    MouseTile = 18,
    Release = 19,
    FindGateWall = 20,
    PreviewGate = 21,
    ClearGhosts = 23,
    WallStart = 24,
    PreviewWall = 25,
    PreviewPlacement = 26,
    BaseCopyData = 27,
    Resource = 28,
    LabelInt = 29,
    LabelSetLong = 30,
    Population = 31,
    PopulationLimit = 32,
    TextSet = 33,
    TextGet = 34,
    LabelDiffers = 35,
    LabelSetText = 36,
    VictoryEnabled = 37,
    NumTeams = 38,
    Countdown = 39,
    SetMode = 40,
    Mode = 41,
    LabelPlayerColor = 42,
    TextWonder = 43,
    InCinematic = 44,
    TextTime = 45,
    TextString = 46,
    Fps = 47,
    HasComms = 48,
    CommsPaused = 49,
    HasTeams = 50,
    SetMuted = 51,
    Muted = 52,
    GameResult = 53,
    PauseText = 54,
    SetDirty = 55,
    LagStatus = 56,
    LagColor = 57,
    HasInstructions = 58,
    LogEntries = 59,
    UpdateCursor = 60,
    ChatDisplay = 61,
    ChatCopy = 62,
    ChatLength = 63,
    ChatRest = 64,
    InfoHasText = 65,
    InfoSetText = 66,
    InfoHasPortrait = 67,
    InfoHasButton = 68,
    InfoPortrait = 69,
    InfoSound = 70,
    PlayTime = 71,
    InfoDuration = 72,
    InfoScroll = 73,
    InfoRect = 74,
    ChatTop = 75,
    HideMessages = 76,
    CreateErrorLock = 77,
    CreateGroup = 78,
    NewUnitHack = 79,
    NewPoll = 80,
    WindowSize = 81,
    NewScroll = 82,
    NewAction = 83,
    EntityGroup = 84,
    MouseTest = 85,
    KeyboardTest = 86,
    WheelZoom = 87,
    GrabScroll = 88,
    AddHotKey = 89,
    HotKeyGroup = 90,
    ForceUiUpdate = 91,
    UpdateJit = 92,
    BuildTerminate = 93,
    AllDirty = 94,
    Node = 95,
    NodeClass = 96,
    Unit = 97,
    CanProduce = 98,
    PlaySound = 99,
    Ghost = 100,
    ChatLogError = 101,
    GateBegin = 102,
    WallBegin = 103,
    SelectedCount = 104,
    Caster = 105,
    NodeCalamity = 106,
    CalamityClass = 107,
    CalamitySet = 108,
    CalamityCast = 109,
    RefreshMainForm = 110,
    MouseFreeze = 111,
    MouseReset = 112,
    ScrollEdges = 113,
    Base = 114,
    UserPaused = 115,
    IsServer = 116,
    Unpause = 117,
    GraphicsUi = 118,
    Latency = 119,
    MasterVolume = 120,
    MousePosition = 121,
    LogAppend = 122,
    CancelEvent = 123,
    Blinking = 124,
    FillHack = 125,
    MainGroup = 126,
    HasTechs = 127,
    TextEpochTitle = 128,
    StatusText = 129,
    PostGraphics = 131,
    MainEntityGroup = 132,
    MainBackground = 133,
    Background = 134,
    MediaOld = 135,
    FormVisible = 136,
    PlayerMediaId = 137,
    UsingCarbon = 138,
    Media = 139,
    MediaLoad = 140,
    RedrawAll = 142,
    InfoStop = 143,
    PostShowDialog = 144,
    InfoPause = 145,
    ChatShadow = 146,
    SavedGroupRefresh = 147,
    IconBarUpdate = 148,
    DrawBackground = 149,
    MainUiState = 150,
    UnitSelected = 151,
    MdCaptured = 152,
    MdPointer = 153,
    MdUiState = 154,
    MdButtons = 155,
    MdShift = 156,
    MdView = 157,
    MdPoint = 158,
    MdTileSeen = 159,
    MdPick = 160,
    MdUnit = 161,
    MdDamage = 162,
    MdFirst = 163,
    MdFirstField = 164,
    MdCanConvert = 165,
    MdSend = 166,
    MdOrderAt = 167,
    MdEvent = 168,
    MdCalamityEffect = 169,
    MdPreview = 170,
    MdGhost = 171,
    MdBuild = 172,
    MdCalamityCheck = 173,
    MdInGameView = 174,
    MdEntityEnabled = 175,
    MdSetEntityGroup = 176,
    MdCamera = 177,
    MdHack = 178,
    MdStart = 179,
    MdBuildWall = 180,
    MdGateClear = 181,
    MdGatePreview = 182,
    MdPlacement = 183,
    MdMouseAt = 184,
    MdKey = 185,
    MdCinematic = 186,
}

/// The recorded call that entered and left the original's `mGhostUnitsLock`, which is gone.
pub(crate) const GHOST_LOCK: i64 = 22;

/// The form's fields ([`Op::Field`], [`Op::SetField`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub(crate) enum Field {
    StringsChanged = 1,
    Elapsed = 2,
    RefreshGroup = 3,
    UiState = 4,
    GateDirection = 5,
    WallState = 6,
    ClockMode = 7,
    CursorLocked = 8,
    InfoBlinking = 9,
    ButtonBlinking = 10,
    TooltipShadow = 11,
    EntityGroup = 12,
    CurrentGroup = 13,
    MediaId = 14,
    EntityGroupSet = 15,
    B5f0 = 16,
    HotKeyMode = 17,
    BuildTech = 18,
}

/// The in and out values of one recorded call.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Io {
    pub f: [f32; 4],
    pub n: [i64; 2],
}

impl Io {
    fn at([x, y]: [f32; 2]) -> Self {
        Self { f: [x, y, 0.0, 0.0], ..Default::default() }
    }
    fn n(n: [i64; 2]) -> Self {
        Self { n, ..Default::default() }
    }
    fn f(f: [f32; 4]) -> Self {
        Self { f, ..Default::default() }
    }
}

/// A test host answering the recorded calls.
pub(crate) trait Trace {
    fn op(&mut self, op: Op, a: i64, b: i64, io: &mut Io) -> i64;
    fn text_set(&mut self, text: &[u8]);
    fn text_get(&mut self) -> Vec<u8>;
    fn wall_tiles(&mut self, tiles: &[[i32; 2]]);
    /// The mouse location of the mouse mode under test: the recording gave it to the calls that read it themselves.
    fn mouse_location(&self) -> [f32; 2] {
        [0.0; 2]
    }

    /// The orders given with Shift held, which the original kept to itself: nothing recorded them.
    fn orders(&mut self) -> &mut ShiftOrders {
        unreachable!("only the mouse modes give orders")
    }

    fn a(&mut self, op: Op, a: i64) -> i64 {
        self.op(op, a, 0, &mut Io::default())
    }
    fn ab(&mut self, op: Op, a: i64, b: i64) -> i64 {
        self.op(op, a, b, &mut Io::default())
    }
    fn t(&mut self, op: Op) -> bool {
        self.a(op, 0) != 0
    }
    fn io(&mut self, op: Op, a: i64, b: i64, mut io: Io) -> Io {
        self.op(op, a, b, &mut io);
        io
    }
    fn field(&mut self, field: Field) -> i64 {
        self.a(Op::Field, field as i64)
    }
    fn set_field(&mut self, field: Field, value: i64) {
        self.ab(Op::SetField, field as i64, value);
    }
    fn size(&mut self, window: i64) -> [u32; 2] {
        self.io(Op::WindowSize, window, 0, Io::default()).n.map(|v| v as u32)
    }
    fn dirty(&mut self, rectangle: [f32; 4]) {
        self.io(Op::AddDirty, 0, 0, Io::f(rectangle));
    }
}

/// A chat line's control.
fn chat_control(line: usize) -> i64 {
    Control::ChatLine(line as u32).number().into()
}

impl<T: Trace> ChatHost for T {
    fn line_used(&mut self, line: usize) -> bool {
        self.a(Op::Mode, chat_control(line)) != 0
    }
    fn copy_next_line(&mut self, line: usize) {
        self.a(Op::ChatCopy, chat_control(line));
    }
    fn show_on_line(&mut self, line: usize) -> usize {
        self.a(Op::ChatDisplay, chat_control(line)) as usize
    }
    fn message_length(&mut self) -> usize {
        self.a(Op::ChatLength, 0) as usize
    }
    fn drop_shown(&mut self, shown: usize) {
        self.a(Op::ChatRest, shown as i64);
    }
}

impl<T: Trace> StatusHost for T {
    fn lag_icon_count(&self) -> u8 {
        // The recorded form only had one row of eight lag icons.
        8
    }

    fn wonder_countdowns(&mut self, _: &mut World) -> Vec<(PlayerHandle, u32)> {
        // The recording queried each team separately, including those without a winner.
        let teams = self.a(Op::NumTeams, 0) as u32;
        (0..teams)
            .filter_map(|team| {
                let mut io = Io::default();
                let winner = self.op(Op::Countdown, team.into(), 0, &mut io);
                Some((PlayerHandle::from_raw(winner as u64)?, io.n[0] as u32))
            })
            .collect()
    }
}

impl<T: Trace> FormHost for T {
    fn retired(&mut self, call: Retired) {
        match call {
            Retired::ModeTables => {
                for (state, mode) in STATES {
                    self.ab(Op::MouseTest, state, mode as i64);
                }
                for (state, mode) in STATES {
                    let keys = match mode {
                        MouseMode::Camera => 1,
                        MouseMode::Cinematic => 2,
                        _ => 0,
                    };
                    self.ab(Op::KeyboardTest, state, keys);
                }
            }
            Retired::CopyDataStart => {
                let view = self.io(Op::ViewRect, 0, 0, Io::default()).f;
                self.a(Op::ErrorLock, 1);
                let selected = self.t(Op::HasPlayer) && (self.t(Op::GroupHasFirst) || self.t(Op::HasViewed));
                self.a(Op::SetUnitSelected, selected.into());
                if self.field(Field::StringsChanged) != 0 {
                    for line in 0..EE_SCREENS_MF_ERROR_LINES {
                        self.a(Op::LogLine, line);
                    }
                    self.set_field(Field::StringsChanged, 0);
                }
                self.a(Op::ErrorLock, 0);
                if !self.t(Op::IsCurrent) {
                    self.dirty([view[0], view[1], view[2] - 1.0, view[3] - 1.0]);
                }
            }
            Retired::NoBackgroundMedia => self.set_field(Field::MediaId, -1),
            Retired::BackgroundMedia { only_if_visible } => {
                // the epoch's picture, or the one of a game that uses carbon
                const CARBON: i64 = 0x377;
                let old = self.t(Op::MediaOld);
                let player = self.t(Op::HasPlayer) && self.t(Op::HasTechs);
                if player && (!only_if_visible || self.t(Op::FormVisible)) {
                    let mut media = self.a(Op::PlayerMediaId, 0) as i32;
                    self.set_field(Field::MediaId, media.into());
                    if self.t(Op::UsingCarbon) {
                        media = CARBON as i32;
                        self.set_field(Field::MediaId, CARBON);
                    }
                    if self.a(Op::Media, media.into()) != 0 {
                        self.a(Op::MediaLoad, 1);
                        if old {
                            self.a(Op::MediaLoad, 0);
                        }
                    }
                    if self.t(Op::IsCurrent) {
                        self.retired(Retired::SetAllControlsDirty);
                        self.retired(Retired::DamageWindow);
                    }
                } else {
                    if old {
                        self.a(Op::MediaLoad, 0);
                    }
                    self.set_field(Field::MediaId, -1);
                }
            }
            Retired::CreateErrorLock => {
                self.a(Op::CreateErrorLock, 0);
            }
            Retired::ClearEntityGroupSet => self.set_field(Field::EntityGroupSet, 0),
            Retired::ClearLogChanged => self.set_field(Field::StringsChanged, 0),
            Retired::AppendLogLine => {
                self.a(Op::LogAppend, 0);
            }
            Retired::DamageBottomPanel => {
                let view = self.io(Op::ViewRect, 0, 0, Io::default()).f;
                let [width, height] = self.size(1);
                self.dirty([0.0, view[3], width as f32, height as f32]);
            }
            Retired::SetAllControlsDirty => {
                self.a(Op::AllDirty, 0);
            }
            Retired::RedrawAll => {
                self.a(Op::RedrawAll, 0);
            }
            Retired::DamageWindow => {
                let [width, height] = self.size(1);
                self.dirty([0.0, 0.0, width as f32, height as f32]);
            }
            Retired::SetDirty(control) => {
                self.a(Op::SetDirty, control.number().into());
            }
            Retired::WheelZoom => {
                self.a(Op::WheelZoom, number(ScreenEvent::Camera(CameraEvent::Wheel)).into());
            }
            Retired::GrabScroll => {
                self.a(Op::GrabScroll, 0);
            }
            Retired::CancelEvent => {
                self.a(Op::CancelEvent, 0);
            }
        }
    }
    fn set_text(&mut self, text: &[u8]) {
        self.text_set(text);
    }
    fn text(&mut self) -> Vec<u8> {
        self.text_get()
    }
    fn hold_string(&mut self, id: u32) {
        self.a(Op::TextString, id.into());
    }
    fn hold_game_time(&mut self) {
        self.a(Op::TextTime, 0);
    }
    fn hold_wonder_countdown(&mut self, winner: PlayerHandle, seconds: u32, _: &mut World) {
        self.ab(Op::TextWonder, winner.raw() as i64, seconds.into());
    }
    fn hold_epoch_title(&mut self, _: &mut World) {
        self.a(Op::TextEpochTitle, 0);
    }
    fn label_number(&mut self, label: Control) -> i32 {
        self.a(Op::LabelInt, label.number().into()) as i32
    }
    fn set_label_number(&mut self, label: Control, value: i32) {
        self.ab(Op::LabelSetLong, label.number().into(), value.into());
    }
    fn label_differs(&mut self, label: Control) -> bool {
        self.a(Op::LabelDiffers, label.number().into()) != 0
    }
    fn show_text(&mut self, label: Control) {
        self.a(Op::LabelSetText, label.number().into());
    }
    fn show_title(&mut self) {
        self.a(Op::StatusText, 0);
    }
    fn color_label(&mut self, label: Control, player: PlayerHandle, _: &mut World) {
        self.ab(Op::LabelPlayerColor, label.number().into(), player.raw() as i64);
    }
    fn color_lag_icon(&mut self, icon: Control, player: PlayerId, _: &mut World) {
        self.ab(Op::LagColor, icon.number().into(), player.index() as i64);
    }
    fn set_shown(&mut self, control: Control, shown: bool) {
        self.ab(Op::SetMode, control.number().into(), shown.into());
    }
    fn has_player(&mut self, _: &mut World) -> bool {
        self.t(Op::HasPlayer)
    }
    fn resource(&mut self, resource: Resource, _: &mut World) -> i32 {
        self.a(Op::Resource, resource.index() as i64) as i32
    }
    fn population(&mut self, _: &mut World) -> i32 {
        self.a(Op::Population, 0) as i32
    }
    fn population_limit(&mut self, _: &mut World) -> i32 {
        self.a(Op::PopulationLimit, 0) as i32
    }
    fn game_result(&mut self, _: &mut World) -> i32 {
        self.a(Op::GameResult, 0) as i32
    }
    fn has_technologies(&mut self, _: &mut World) -> bool {
        self.t(Op::HasTechs)
    }
    fn selected_count(&mut self, _: &mut World) -> u32 {
        self.a(Op::SelectedCount, 0) as u32
    }
    fn elapsed(&mut self) -> u32 {
        self.field(Field::Elapsed) as u32
    }
    fn set_elapsed(&mut self, ticks: u32) {
        self.set_field(Field::Elapsed, ticks.into())
    }
    fn refresh_group_wanted(&mut self) -> bool {
        self.field(Field::RefreshGroup) != 0
    }
    fn set_refresh_group_wanted(&mut self, wanted: bool) {
        self.set_field(Field::RefreshGroup, wanted.into())
    }
    fn refresh_main_form(&mut self) {
        self.a(Op::RefreshMainForm, 0);
    }
    fn ui_state(&mut self) -> MouseMode {
        state_mode(self.field(Field::UiState))
    }
    fn set_ui_state_field(&mut self, mode: MouseMode) {
        self.set_field(Field::UiState, mode_state(mode))
    }
    fn clock_mode(&mut self) -> ClockMode {
        ClockMode::from_number(self.field(Field::ClockMode))
    }
    fn set_clock_mode(&mut self, mode: ClockMode) {
        self.set_field(Field::ClockMode, mode as i64)
    }
    fn cursor_locked(&mut self) -> bool {
        self.field(Field::CursorLocked) != 0
    }
    fn set_cursor_locked(&mut self, locked: bool) {
        self.set_field(Field::CursorLocked, locked.into())
    }
    fn info_blinking(&mut self) -> bool {
        self.field(Field::InfoBlinking) != 0
    }
    fn set_info_blinking(&mut self, blinking: bool) {
        self.set_field(Field::InfoBlinking, blinking.into())
    }
    fn button_blinking(&mut self) -> bool {
        self.field(Field::ButtonBlinking) != 0
    }
    fn set_button_blinking(&mut self, blinking: bool) {
        self.set_field(Field::ButtonBlinking, blinking.into())
    }
    fn set_tooltip_shadow(&mut self, shadow: bool) {
        self.set_field(Field::TooltipShadow, shadow.into())
    }
    fn entity_group(&mut self) -> Option<ControlGroup> {
        (self.field(Field::EntityGroupSet) != 0)
            .then(|| ControlGroup::from_number(self.field(Field::EntityGroup)).unwrap())
    }
    fn set_entity_group_field(&mut self, group: ControlGroup) {
        self.set_field(Field::EntityGroupSet, 1);
        self.set_field(Field::EntityGroup, group as i64);
    }
    fn clear_entity_group(&mut self) {
        self.set_field(Field::EntityGroup, 0)
    }
    fn set_main_panel(&mut self, panel: MainPanel) {
        self.set_field(Field::CurrentGroup, panel as i64)
    }
    fn set_b5f0(&mut self, value: bool) {
        self.set_field(Field::B5f0, value.into())
    }
    fn hot_key_mode(&mut self) -> HotKeyMode {
        HotKeyMode::from_number(self.field(Field::HotKeyMode)).unwrap()
    }
    fn set_hot_key_mode_field(&mut self, mode: HotKeyMode) {
        self.set_field(Field::HotKeyMode, mode as i64)
    }
    fn set_build_technology(&mut self, technology: TechnologyId) {
        self.set_field(Field::BuildTech, technology.raw().into())
    }
    fn poll(&mut self) -> u32 {
        self.a(Op::Poll, 0) as u32
    }
    fn base_copy_data(&mut self) -> i64 {
        self.a(Op::BaseCopyData, 0)
    }
    fn mouse_captured(&mut self) -> bool {
        self.t(Op::MouseCaptured)
    }
    fn scroll_at_edges(&mut self, _: &mut World) {
        self.a(Op::Scroll, 0);
    }
    fn update_cursor(&mut self, _: &mut World) {
        self.a(Op::UpdateCursor, 0);
    }
    fn force_ui_update(&mut self) {
        self.a(Op::ForceUiUpdate, 0);
    }
    fn update_jit(&mut self) {
        self.a(Op::UpdateJit, 0);
    }
    fn reset_group(&mut self, _: &mut World) {
        self.a(Op::Group, 0);
    }
    fn refresh_group(&mut self, _: &mut World) {
        self.a(Op::Group, 1);
    }
    fn group_wants_refresh(&mut self, _: &mut World) -> bool {
        self.a(Op::Group, 2) != 0
    }
    fn select_group(&mut self, _: &mut World) {
        self.a(Op::Group, 3);
    }
    fn open_main_group(&mut self, _: &mut World) {
        self.a(Op::MainGroup, 0);
    }
    fn clear_main_group_kind(&mut self) {
        self.a(Op::MainGroup, 1);
    }
    fn pick_under_mouse(&mut self, _: &mut World) -> Picked {
        match self.a(Op::Pick, 0) {
            0 => Picked::Nothing,
            2 => Picked::Wall,
            _ => Picked::Unit,
        }
    }
    fn picked_tile(&mut self, _: &mut World) -> [i32; 2] {
        self.io(Op::PickedTile, 0, 0, Io::default()).n.map(|v| v as i32)
    }
    fn release_picked(&mut self, _: &mut World) {
        self.a(Op::Release, 0);
    }
    fn mouse_tile(&mut self, _: &mut World) -> [i32; 2] {
        self.io(Op::MouseTile, 0, 0, Io::default()).n.map(|v| v as i32)
    }
    fn gate_direction(&mut self) -> i64 {
        self.field(Field::GateDirection)
    }
    fn set_gate_direction(&mut self, direction: i64) {
        self.set_field(Field::GateDirection, direction)
    }
    fn find_gate_wall(&mut self, tile: [i32; 2], direction: i64, _: &mut World) -> Option<i64> {
        let mut io = Io::n([direction, 0]);
        (self.op(Op::FindGateWall, tile[0].into(), tile[1].into(), &mut io) != 0).then_some(io.n[0])
    }
    fn preview_gate_at_mouse(&mut self, direction: i64, _: &mut World) -> i64 {
        self.io(Op::PreviewGate, 0, 0, Io::n([direction, 0])).n[0]
    }
    fn clear_ghosts(&mut self, _: &mut World) {
        self.a(Op::ClearGhosts, 0);
    }
    fn wall_state(&mut self) -> i64 {
        self.field(Field::WallState)
    }
    fn wall_start(&mut self) -> [f32; 2] {
        let f = self.io(Op::WallStart, 0, 0, Io::default()).f;
        [f[0], f[1]]
    }
    fn preview_wall(&mut self, tiles: &[[i32; 2]], _: &mut World) {
        self.wall_tiles(tiles)
    }
    fn preview_placement(&mut self, _: &mut World) {
        self.a(Op::PreviewPlacement, 0);
    }
    fn victory_enabled(&mut self, _: &mut World) -> bool {
        self.t(Op::VictoryEnabled)
    }
    fn in_cinematic(&mut self, _: &mut World) -> bool {
        self.t(Op::InCinematic)
    }
    fn frames_per_second(&mut self) -> f32 {
        self.io(Op::Fps, 0, 0, Io::default()).f[0]
    }
    fn has_communications(&mut self) -> bool {
        self.t(Op::HasComms)
    }
    fn game_paused(&mut self) -> bool {
        self.t(Op::CommsPaused)
    }
    fn user_paused(&mut self, _: &mut World) -> bool {
        self.t(Op::UserPaused)
    }
    fn is_server(&mut self) -> bool {
        self.t(Op::IsServer)
    }
    fn unpause(&mut self) {
        self.a(Op::Unpause, 0);
    }
    fn has_teams(&mut self, _: &mut World) -> bool {
        self.t(Op::HasTeams)
    }
    fn lag_status(&mut self, _: &mut World) -> u16 {
        self.a(Op::LagStatus, 0) as u16
    }
    fn has_instructions(&mut self, _: &mut World) -> bool {
        self.t(Op::HasInstructions)
    }
    fn log_entries(&mut self) -> u32 {
        self.a(Op::LogEntries, 0) as u32
    }
    fn show_result(&mut self, victory: bool, _: &mut World) {
        self.a(Op::PauseText, victory.into());
    }
    fn set_muted(&mut self, muted: bool) {
        self.a(Op::SetMuted, muted.into());
    }
    fn muted(&mut self) -> bool {
        self.t(Op::Muted)
    }
    fn set_sound_latency(&mut self, milliseconds: u32) {
        self.a(Op::Latency, milliseconds.into());
    }
    fn apply_master_volume(&mut self) {
        self.a(Op::MasterVolume, 0);
    }
    fn play_sound(&mut self, sound: EESoundID) {
        self.a(Op::PlaySound, sound as i64);
    }
    fn play_time(&mut self, sample: SampleId) -> Option<i32> {
        Some(self.a(Op::PlayTime, sample.raw().into()) as i32)
    }
    fn has_message_text(&mut self) -> bool {
        self.t(Op::InfoHasText)
    }
    fn show_message_text(&mut self) {
        self.a(Op::InfoSetText, 0);
    }
    fn has_message_portrait(&mut self) -> bool {
        self.t(Op::InfoHasPortrait)
    }
    fn message_has_button(&mut self, _: &mut World) -> bool {
        self.t(Op::InfoHasButton)
    }
    fn show_message_portrait(&mut self, _: &mut World) {
        self.a(Op::InfoPortrait, 0);
    }
    fn load_message_sound(&mut self) -> Option<SampleId> {
        let [sample, length] = self.io(Op::InfoSound, 0, 0, Io::default()).n.map(|v| v as u32);
        SampleId::from_raw(sample).filter(|_| length != u32::MAX)
    }
    fn message_duration(&mut self) -> u32 {
        self.a(Op::InfoDuration, 0) as u32
    }
    fn scroll_message(&mut self, time: u32, delay: u32) {
        self.ab(Op::InfoScroll, time.into(), delay.into());
    }
    fn message_bottom_and_top(&mut self) -> [f32; 2] {
        let f = self.io(Op::InfoRect, 0, 0, Io::default()).f;
        [f[0], f[1]]
    }
    fn message_shown(&mut self) -> bool {
        self.a(Op::Mode, Control::DialogMessage.number().into()) != 0
    }
    fn stop_message(&mut self) {
        self.a(Op::InfoStop, 0);
    }
    fn pause_message(&mut self, paused: bool) {
        self.a(Op::InfoPause, paused.into());
    }
    fn move_chat(&mut self, top: i64, _: &mut World) {
        self.a(Op::ChatTop, top);
    }
    fn set_chat_offset(&mut self, offset: i64) {
        for line in 0..CHAT_LINES {
            self.ab(Op::ChatShadow, chat_control(line), offset);
        }
    }
    fn hide_messages(&mut self, _: &mut World) {
        self.a(Op::HideMessages, 0);
    }
    fn post_show_dialog(&mut self) {
        self.a(Op::PostShowDialog, 0);
    }
    fn create_group(&mut self, index: i64) {
        self.a(Op::CreateGroup, index);
    }
    fn create_unit_hack(&mut self, _: &mut World) {
        self.a(Op::NewUnitHack, 0);
    }
    fn fill_unit_hack(&mut self) {
        self.a(Op::FillHack, 0);
    }
    fn start_poll(&mut self, milliseconds: u32) {
        self.a(Op::NewPoll, milliseconds.into());
    }
    fn game_size(&mut self) -> [u32; 2] {
        self.size(0)
    }
    fn window_size(&mut self) -> [u32; 2] {
        self.size(1)
    }
    fn create_scroll(&mut self, edges: [f32; 4]) {
        self.io(Op::NewScroll, 0, 0, Io::f(edges));
    }
    fn set_scroll_edges(&mut self, edges: [f32; 4]) {
        self.io(Op::ScrollEdges, 0, 0, Io::f(edges));
    }
    fn create_action(&mut self, action: FormAction) {
        self.a(Op::NewAction, action as i64);
    }
    fn add_hot_key(&mut self, key: &FormHotKey) {
        let words = |k: [u32; 2]| (u64::from(k[0]) | u64::from(k[1]) << 32) as i64;
        let [m1, m2] = key.modifiers.map(|modifier| modifier.unwrap_or(KeyCode::NoKey) as i64);
        let [pressed, held, released, double] = key.events.map(|event| event.map_or(u32::MAX, number));
        let keys = key.key as i64 | m1 << 16 | m2 << 32 | (KeyCode::NoKey as i64) << 48;
        let events = Io::n([words([pressed, held]), words([released, double])]);
        self.io(Op::AddHotKey, keys, i64::from(key.always) << 32, events);
    }
    fn enable_hot_keys(&mut self, group: usize, enabled: bool) {
        self.ab(Op::HotKeyGroup, group as i64, enabled.into());
    }
    fn enable_entity_group(&mut self, group: ControlGroup, enabled: bool) {
        self.ab(Op::EntityGroup, group as i64, enabled.into());
    }
    fn enable_main_entity_group(&mut self, group: ControlGroup, enabled: bool) {
        self.ab(Op::MainEntityGroup, group as i64, enabled.into());
    }
    fn show_background(&mut self, background: Background, shown: bool) {
        self.ab(Op::Background, background.number().into(), shown.into());
    }
    fn show_main_background(&mut self, background: Background, shown: bool) {
        self.ab(Op::MainBackground, background.number().into(), shown.into());
    }
    fn refresh_saved_group(&mut self, group: u32, _: &mut World) {
        self.a(Op::SavedGroupRefresh, Control::SavedGroup(group).number().into());
    }
    fn update_icon_bar(&mut self, _: &mut World) {
        self.a(Op::IconBarUpdate, 0);
    }
    fn hold_node(&mut self, technology: TechnologyId, _: &mut World) -> bool {
        self.a(Op::Node, technology.raw().into()) != 0
    }
    fn node_has_class(&mut self, _: &mut World) -> bool {
        self.t(Op::NodeClass)
    }
    fn node_calamity(&mut self, _: &mut World) -> Option<CalamityId> {
        CalamityId::from_record(self.a(Op::NodeCalamity, 0) as i32)
    }
    fn hold_unit(&mut self, unit: i64, _: &mut World) -> HeldUnit {
        match self.a(Op::Unit, unit) {
            0 => HeldUnit::Missing,
            2 => HeldUnit::Complex,
            _ => HeldUnit::Simple,
        }
    }
    fn can_produce(&mut self, technology: TechnologyId, _: &mut World) -> bool {
        self.a(Op::CanProduce, technology.raw().into()) != 0
    }
    fn log_held_text(&mut self) {
        self.a(Op::ChatLogError, 0);
    }
    fn ghost_of_node(&mut self, _: &mut World) {
        self.a(Op::Ghost, 0);
    }
    fn ghost_of_calamity(&mut self, _: &mut World) {
        self.a(Op::Ghost, 1);
    }
    fn begin_gate(&mut self, technology: TechnologyId, _: &mut World) {
        self.a(Op::GateBegin, technology.raw().into());
    }
    fn begin_wall(&mut self, technology: TechnologyId, _: &mut World) {
        self.a(Op::WallBegin, technology.raw().into());
    }
    fn end_gate(&mut self, _: &mut World) {
        self.a(Op::BuildTerminate, 1);
    }
    fn end_wall(&mut self, _: &mut World) {
        self.a(Op::BuildTerminate, 0);
    }
    fn hold_caster(&mut self, _: &mut World) -> bool {
        self.t(Op::Caster)
    }
    fn hold_calamity(&mut self, calamity: CalamityId, _: &mut World) -> bool {
        self.a(Op::CalamityClass, calamity.raw().into()) != 0
    }
    fn set_calamity(&mut self, technology: TechnologyId, _: &mut World) -> Option<TargetKind> {
        match self.a(Op::CalamitySet, technology.raw().into()) {
            1 => Some(TargetKind::Global),
            2 => Some(TargetKind::Location),
            3 => Some(TargetKind::Unit),
            _ => None,
        }
    }
    fn cast_calamity(&mut self, _: &mut World) {
        self.a(Op::CalamityCast, 0);
    }
    fn base_activate(&mut self) {
        self.a(Op::Base, 0);
    }
    fn base_deactivate(&mut self) {
        self.a(Op::Base, 1);
    }
    fn base_open(&mut self) {
        self.a(Op::Base, 2);
    }
    fn base_close(&mut self) {
        self.a(Op::Base, 3);
    }
    fn freeze_mouse(&mut self, frozen: bool) {
        self.a(Op::MouseFreeze, frozen.into());
    }
    fn reset_mouse(&mut self, bounds: [f32; 4]) {
        self.io(Op::MouseReset, 0, 0, Io::f(bounds));
    }
    fn place_mouse(&mut self, at: [f32; 2]) {
        self.io(Op::MousePosition, 0, 0, Io::at(at));
    }
    fn post_ui_render_object(&mut self) {
        self.a(Op::GraphicsUi, 0);
    }
    fn fade_in(&mut self) {
        self.a(Op::PostGraphics, 0);
    }
    fn blink_civ_builder_button(&mut self, blinking: bool, _: &mut World) {
        self.ab(Op::Blinking, 0, blinking.into());
    }
    fn blink_briefing(&mut self, blinking: bool) {
        self.ab(Op::Blinking, 1, blinking.into());
    }
}

impl<T: Trace> MouseHost for T {
    fn mode_captured(&mut self) -> bool {
        self.t(Op::MdCaptured)
    }
    fn mouse_and_mode(&mut self) -> ([f32; 2], MouseMode) {
        let mut io = Io::default();
        let mode = self.op(Op::MdMouseAt, 0, 0, &mut io);
        ([io.f[0], io.f[1]], mouse_mode(mode))
    }
    fn buttons(&mut self) -> MouseButtons {
        let bits = self.a(Op::MdButtons, 0);
        let button = |b: i64| ButtonState { pressed: b & 1 != 0, held: b & 2 != 0, released: b & 4 != 0 };
        MouseButtons { left: button(bits), right: button(bits >> 3) }
    }
    fn shift(&mut self) -> i32 {
        self.a(Op::MdShift, 0) as i32
    }
    fn shift_orders(&mut self) -> ShiftOrders {
        *self.orders()
    }
    fn edit_shift_orders(&mut self, edit: impl FnOnce(&mut ShiftOrders)) {
        edit(self.orders());
    }
    fn key(&mut self, key: KeyCode) -> Option<KeyState> {
        crate::input::mouse_modes::recorded_key(self.a(Op::MdKey, key as i64))
    }
    fn set_pointer(&mut self, pointer: PointerShape) {
        self.a(Op::MdPointer, pointer as i64);
    }
    fn update_controls(&mut self, _: &mut World) -> i64 {
        self.a(Op::Base, 5)
    }
    fn update_shortcuts(&mut self, _: &mut World) -> i64 {
        self.a(Op::Base, 6)
    }
    fn in_view(&mut self, at: [f32; 2]) -> bool {
        self.op(Op::MdView, 0, 0, &mut Io::at(at)) != 0
    }
    fn in_screen_view(&mut self, at: [f32; 2]) -> bool {
        self.op(Op::MdView, 1, 0, &mut Io::at(at)) != 0
    }
    fn in_game_view(&mut self, at: [f32; 2]) -> bool {
        self.op(Op::MdInGameView, 0, 0, &mut Io::at(at)) != 0
    }
    fn point(&mut self, at: [f32; 2], _: &mut World) -> (bool, [f32; 3]) {
        let mut io = Io::at(at);
        let found = self.op(Op::MdPoint, 0, 0, &mut io) != 0;
        (found, [io.f[0], io.f[1], io.f[2]])
    }
    fn point_tile(&mut self, at: [f32; 2], _: &mut World) -> PointedTile {
        let mut io = Io::at(at);
        let hit = self.op(Op::MdPoint, 1, 0, &mut io) != 0;
        PointedTile { hit, tile: None, at: io.n.map(|v| v as i32) }
    }
    fn tile_seen(&mut self, _: &mut World) -> bool {
        self.t(Op::MdTileSeen)
    }
    fn pick(&mut self, at: [f32; 2], _: &mut World) -> bool {
        self.op(Op::MdPick, 0, 0, &mut Io::at(at)) != 0
    }
    fn picked_id(&mut self, _: &mut World) -> Option<SavedUnitId> {
        SavedUnitId::from_record(self.a(Op::MdUnit, 0) as i32)
    }
    fn picked_hostile_seen(&mut self, _: &mut World) -> bool {
        self.a(Op::MdUnit, 1) != 0
    }
    fn picked_family(&mut self, _: &mut World) -> FamilyId {
        FamilyId::new(self.a(Op::MdUnit, 2) as i32)
    }
    fn picked_can_be_attacked(&mut self, _: &mut World) -> bool {
        self.a(Op::MdUnit, 3) != 0
    }
    fn picked_is_wall(&mut self, _: &mut World) -> bool {
        self.a(Op::MdUnit, 4) != 0
    }
    fn picked_position(&mut self, _: &mut World) -> [i32; 2] {
        [self.a(Op::MdUnit, 5), self.a(Op::MdUnit, 6)].map(|v| v as i32)
    }
    fn picked_has_complex(&mut self, _: &mut World) -> bool {
        self.a(Op::MdUnit, 7) != 0
    }
    fn picked_built(&mut self, _: &mut World) -> bool {
        self.a(Op::MdUnit, 8) != 0
    }
    fn picked_garrisons(&mut self, _: &mut World) -> bool {
        self.a(Op::MdUnit, 9) != 0
    }
    fn picked_has_room(&mut self, _: &mut World) -> bool {
        self.a(Op::MdUnit, 10) != 0
    }
    fn picked_in_wonder_set(&mut self, _: &mut World) -> bool {
        self.a(Op::MdUnit, 11) != 0
    }
    fn picked_same_player(&mut self, _: &mut World) -> bool {
        self.a(Op::MdUnit, 12) != 0
    }
    fn damage_factor(&mut self, family: FamilyId, column: i64, _: &mut World) -> f32 {
        self.io(Op::MdDamage, family.raw().into(), column, Io::default()).f[0]
    }
    fn hold_first(&mut self, _: &mut World) -> FirstSelected {
        let bits = self.a(Op::MdFirst, 0);
        FirstSelected { found: bits & 1 != 0, present: bits & 2 != 0 }
    }
    fn hold_first_of_group(&mut self, _: &mut World) -> bool {
        self.a(Op::MdFirst, 1) != 0
    }
    fn first_alive(&mut self, _: &mut World) -> bool {
        self.a(Op::MdFirstField, 0) != 0
    }
    fn first_has_complex(&mut self, _: &mut World) -> bool {
        self.a(Op::MdFirstField, 1) != 0
    }
    fn first_in_range(&mut self, point: [f32; 3], _: &mut World) -> bool {
        let [x, y, z] = point;
        self.op(Op::MdFirstField, 2, 0, &mut Io::f([x, y, z, 0.0])) != 0
    }
    fn first_can_rally(&mut self, _: &mut World) -> bool {
        self.a(Op::MdFirstField, 3) != 0
    }
    fn first_is_caster(&mut self, _: &mut World) -> bool {
        self.a(Op::MdFirstField, 4) != 0
    }
    fn can_convert(&mut self, unit: u32, in_range: bool, _: &mut World) -> ConversionCheck {
        let bits = self.ab(Op::MdCanConvert, unit.into(), in_range.into());
        ConversionCheck { converts: bits & 1 != 0, in_range: bits & 2 != 0 }
    }
    fn send_airport(&mut self, command: AirportCommand, at: [f32; 2], target: Option<SavedUnitId>, queued: bool) {
        let io = Io { n: [SavedUnitId::to_record(target).into(), queued.into()], ..Io::at(at) };
        self.io(Op::MdSend, 0, command as i64, io);
    }
    fn send_attack_ground(&mut self, at: [f32; 2]) {
        self.io(Op::MdSend, 1, 0, Io::at(at));
    }
    fn send_load_garrison(&mut self, _: &mut World) {
        self.a(Op::MdSend, 2);
    }
    fn send_unload(&mut self, tile: [i32; 2], _: &mut World) {
        self.io(Op::MdSend, 3, 0, Io::n(tile.map(i64::from)));
    }
    fn send_heal(&mut self, _: &mut World) {
        self.a(Op::MdSend, 4);
    }
    fn send_convert(&mut self, queued: bool, _: &mut World) {
        self.ab(Op::MdSend, 5, queued.into());
    }
    fn send_rally(&mut self, at: [f32; 2], target: Option<SavedUnitId>, queued: bool, _: &mut World) {
        let io = Io { n: [SavedUnitId::to_record(target).into(), queued.into()], ..Io::at(at) };
        self.io(Op::MdSend, 6, 0, io);
    }
    fn send_flare(&mut self, tile: [i32; 2]) {
        self.io(Op::MdSend, 7, 0, Io::n(tile.map(i64::from)));
    }
    fn show_order(&mut self, at: [f32; 2], target: OrderTarget, _: &mut World) {
        self.io(Op::MdOrderAt, target as i64, 0, Io::at(at));
    }
    fn add_event(&mut self, tile: [i32; 2], message: u32, _: &mut World) {
        self.io(Op::MdEvent, message.into(), 0, Io::n(tile.map(i64::from)));
    }
    fn preview_ghosts(&mut self, _: &mut World) {
        self.a(Op::MdPreview, 0);
    }
    fn ghost_count(&mut self, _: &mut World) -> u32 {
        self.ab(Op::MdGhost, -1, 0) as u32
    }
    fn ghost_can_place(&mut self, ghost: u32, _: &mut World) -> bool {
        self.ab(Op::MdGhost, ghost.into(), 0) != 0
    }
    fn ghost_is_farm(&mut self, ghost: u32, _: &mut World) -> bool {
        ee_data::unit_roles::Role::Farm.is_given(ClassId::new(self.ab(Op::MdGhost, ghost.into(), 1) as u16), None)
    }
    fn ghost_tile(&mut self, ghost: u32, _: &mut World) -> [i32; 2] {
        [self.ab(Op::MdGhost, ghost.into(), 2), self.ab(Op::MdGhost, ghost.into(), 3)].map(|v| v as i32)
    }
    fn build(&mut self, queued: bool, at: [f32; 2], _: &mut World) {
        self.io(Op::MdBuild, queued.into(), 0, Io::at(at));
    }
    fn check_calamity(&mut self, at: [f32; 2], _: &mut World) -> CastFeedback {
        CastFeedback::from_record(self.op(Op::MdCalamityCheck, 0, 0, &mut Io::at(at)) as i32)
    }
    fn show_calamity_effect(&mut self, point: [f32; 3], _: &mut World) {
        let [x, y, z] = point;
        self.io(Op::MdCalamityEffect, 0, 0, Io::f([x, y, z, 0.0]));
    }
    fn switch_ui_state(&mut self, mode: MouseMode, _: &mut World) {
        self.ab(Op::MdUiState, mode_state(mode), 0);
    }
    fn cancel_placement(&mut self, _: &mut World) {
        self.ab(Op::MdUiState, 0, 1);
    }
    fn entity_group_enabled(&mut self, group: ControlGroup) -> bool {
        self.a(Op::MdEntityEnabled, group as i64) != 0
    }
    fn select_entity_group(&mut self, group: ControlGroup, _: &mut World) {
        self.a(Op::MdSetEntityGroup, group as i64);
    }
    fn clear_camera_targets(&mut self, _: &mut World) {
        self.a(Op::MdCamera, 0);
    }
    fn stop_following(&mut self, _: &mut World) {
        self.a(Op::MdCamera, 1);
    }
    fn update_unit_hack(&mut self, at: [f32; 2], _: &mut World) {
        self.io(Op::MdHack, 2, 0, Io::at(at));
    }
    fn point_unit_hack(&mut self, at: [f32; 2]) {
        self.io(Op::MdHack, 0, 0, Io::at(at));
    }
    fn place_unit_hack(&mut self, at: [f32; 2], _: &mut World) {
        self.io(Op::MdHack, 1, 0, Io::at(at));
    }
    fn start_selection(&mut self, _: &mut World) {
        let at = Io::at(self.mouse_location());
        self.io(Op::MdStart, 0, 0, at);
    }
    fn start_command(&mut self, _: &mut World) {
        let at = Io::at(self.mouse_location());
        self.io(Op::MdStart, 1, 0, at);
    }
    fn update_wall(&mut self, _: &mut World) {
        self.a(Op::MdPlacement, 0);
    }
    fn update_gate(&mut self, _: &mut World) {
        self.a(Op::MdPlacement, 1);
    }
    fn build_wall(&mut self, _: &mut World) {
        self.a(Op::MdBuildWall, 0);
    }
    fn build_gate(&mut self, at: [f32; 2], direction: i64, _: &mut World) {
        self.io(Op::MdBuildWall, 1, direction, Io::at(at));
    }
    fn clear_gate_ghosts(&mut self, _: &mut World) {
        self.a(Op::MdGateClear, 0);
    }
    fn preview_gate(&mut self, at: [f32; 2], direction: i64, _: &mut World) -> i64 {
        self.io(Op::MdGatePreview, 0, 0, Io { n: [direction, 0], ..Io::at(at) }).n[0]
    }
    fn end_cinematic(&mut self) {
        self.a(Op::MdCinematic, 0);
    }
    fn cinematic_ending(&mut self, _: &mut World) -> bool {
        self.a(Op::MdCinematic, 1) != 0
    }
    fn pause_cinematic(&mut self) {
        self.a(Op::MdCinematic, 2);
    }
    fn take_screenshot(&mut self) {
        self.a(Op::MdCinematic, 3);
    }
}

/// The recorded number of a mouse mode ([`MouseMode`]'s order is the original table's). The recording also asks for 22,
/// one past the table, which did nothing: `Cinematic` stands for it, and the replay checks that it makes no call.
pub(crate) fn mouse_mode(number: i64) -> MouseMode {
    use MouseMode::*;
    [
        Normal,
        BomberRally,
        FighterRally,
        AtomicBomberRally,
        Build,
        Rally,
        Unload,
        Garrison,
        Calamity,
        Wall,
        Gate,
        TimedAtomicBomberRally,
        TimedBomberRally,
        TimedFighterRally,
        TimedRally,
        Camera,
        Heal,
        Cinematic,
        Flare,
        AttackGround,
        ParatrooperRally,
        Convert,
        Cinematic,
    ][number as usize]
}

/// The original's number of each mode (`ui_state`), in the order its constructor filled the tables.
const STATES: [(i64, MouseMode); 22] = [
    (0, MouseMode::Normal),
    (9, MouseMode::BomberRally),
    (8, MouseMode::FighterRally),
    (10, MouseMode::AtomicBomberRally),
    (1, MouseMode::Build),
    (2, MouseMode::Rally),
    (3, MouseMode::Unload),
    (7, MouseMode::Garrison),
    (5, MouseMode::Calamity),
    (6, MouseMode::Wall),
    (11, MouseMode::Gate),
    (12, MouseMode::TimedAtomicBomberRally),
    (13, MouseMode::TimedBomberRally),
    (14, MouseMode::TimedFighterRally),
    (15, MouseMode::TimedRally),
    (4, MouseMode::Camera),
    (16, MouseMode::Heal),
    (17, MouseMode::Cinematic),
    (18, MouseMode::Flare),
    (19, MouseMode::AttackGround),
    (20, MouseMode::ParatrooperRally),
    (21, MouseMode::Convert),
];

/// The mode the recorded `state` stands for.
pub(crate) fn state_mode(state: i64) -> MouseMode {
    STATES.iter().find(|(number, _)| *number == state).unwrap_or_else(|| panic!("no state {state}")).1
}

/// The recorded number of `mode`.
pub(crate) fn mode_state(mode: MouseMode) -> i64 {
    STATES.iter().find(|(_, m)| *m == mode).unwrap().0
}

/// The number the recorded form knew a hot key's event by.
fn number(event: ScreenEvent) -> u32 {
    match event {
        ScreenEvent::Game(event) => event.number(),
        ScreenEvent::Shortcut(shortcut) => shortcut.number(),
        ScreenEvent::Camera(event) => match event {
            CameraEvent::Freeze(true) => 0x0b40,
            CameraEvent::Freeze(false) => 0x0b41,
            CameraEvent::Rotate => 0x0b43,
            CameraEvent::Scroll(direction) => 0x0b44 + direction as u32,
            CameraEvent::Zoom { out } => 0x0b48 + u32::from(out),
            CameraEvent::Wheel => 0x0b4a,
            CameraEvent::Revolve | CameraEvent::Grab(_) => panic!("no hot key of {event:?}"),
        },
        other => panic!("no hot key of {other:?}"),
    }
}

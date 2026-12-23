//! The Scenario Editor's full-view pages in iced:
//!
//! - **Players** (`editor/editor_players.rs`, `EESEPlayerScreen`): resources and epochs, names and civilizations, AI
//!   flags, the tech tree page and the game options with the diplomacy grid.
//! - **Instructions** (`editor/editor_instructions.rs`, `EESEInstructions`): Map/Movie/Sound media files,
//!   Instructions/Hints/History texts, Localization file, Import/Export, and `///` text lookup.
//!
//! The editor's other pages are [`super::scenario_editor`] and [`super::editor_triggers`].
//!
//! Pure safe Rust, generic over [`ee_iced::UiRenderer`] for both `iced_wgpu` and `iced_tiny_skia`,
//! dispatching strictly through `editor::scenario_editor_ffi` and safe toolkit control triggers (never `with_world_mut`).

use ee_base::string_ids;
use std::collections::BTreeMap;

use ee_iced::{BevelRect, Element, ProbeWrap, UiRenderer};
use iced_core::{alignment, Background, Border, Color, ContentFit, Length, Rectangle, Size};
use iced_widget::{button, column, container, image, mouse_area, row, text, text_input, Space, Stack};

use super::scenario_editor::{self, EditorChromeAssets, ToolbarAction, ToolbarCommand};
use super::theme;
use super::toolkit_text::{Align, ControlFont, FontCache, TextLayout, ToggleBox};
use crate::editor::editor_groups::EditorPage;
use crate::editor::editor_instructions::{MediaFile, TextField};
use crate::editor::editor_players::{
    epochs::EpochField,
    options::{GameOptions, PlayerSlider},
    tech::{Lists, Side},
    DiplomacyGrid, PairStance, PlayerCheck, PlayerFlag, PlayerIdentity, PlayerPage, PlayerPair, PlayerResource, Rule,
    SliderField, TechArrow, TechFilter, CAPPED_RESOURCES, EE_SCREENS_SEPL_AI_COUNT,
};
use crate::editor::scenario_editor::ScenarioEvent;
use crate::gamecpp::startup::{FONT_ARIAL18, FONT_U531930, FONT_U531934, FONT_U531938};
use help::HelpPopup;

mod instructions;

/// A drop-down list of the two pages. Row 0 of a player's boxes is the All Players row.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Combo {
    MaxPlayers,
    Epoch(EpochField),
    Civilization {
        row: usize,
    },
    Engine {
        row: usize,
    },
    Media(MediaFile),
    /// The tech page's player.
    Player,
}

/// A box to type in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Cell {
    Resource(PlayerResource),
    Name { row: usize },
    Text(TextField),
}

/// A check box of the player pages.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Check {
    Rule(Rule),
    Player(PlayerCheck),
}

impl Check {
    fn ai(row: usize, flag: usize) -> Self {
        Self::Player(PlayerCheck { row, flag: PlayerFlag::Ai(flag) })
    }

    fn cpu_only(row: usize) -> Self {
        Self::Player(PlayerCheck { row, flag: PlayerFlag::CpuOnly })
    }

    fn shared_los(row: usize) -> Self {
        Self::Player(PlayerCheck { row, flag: PlayerFlag::SharedLos })
    }
}

/// The Instructions tab's text boxes, from the top. Enter in one runs its `///` text lookup.
pub const TEXT_BOXES: [TextField; 3] = [TextField::Instructions, TextField::Hints, TextField::History];

/// The tech page's lists, filter and order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TechPage {
    pub lists: Lists,
    pub filter: TechFilter,
    pub display_epochs: bool,
}

/// Whether the editor's page is a full-view sub-screen (`editor_form.rs`: only Players and Instructions have
/// `full_view: true`).
pub const fn is_subscreen_tab(page: EditorPage) -> bool {
    matches!(page, EditorPage::Players | EditorPage::Instructions)
}

/// A page of [`EditorSubscreensScreen`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Subscreen {
    Players(PlayerPage),
    Instructions,
}

impl Subscreen {
    /// The editor page the sub-screen shows on.
    pub const fn form_page(self) -> EditorPage {
        match self {
            Subscreen::Players(_) => EditorPage::Players,
            Subscreen::Instructions => EditorPage::Instructions,
        }
    }
}

/// The player pages' buttons as the live tests know them.
const fn page_key(page: PlayerPage) -> &'static str {
    match page {
        PlayerPage::Resources => "esub_players_general",
        PlayerPage::Players => "esub_players_diplomacy",
        PlayerPage::Ai => "esub_players_ai",
        PlayerPage::Tech => "esub_tab_tech",
        PlayerPage::Options => "esub_players_options",
    }
}

/// What [`Snapshot::read`] reads of the editor.
pub trait EditorSubscreensHost {
    fn string(&mut self, id: u32) -> String;
    fn active_page(&mut self) -> EditorPage;
    fn players_page(&mut self) -> PlayerPage {
        PlayerPage::default()
    }
    /// The colour of player `row`, from 1. `None` while the scenario has no such player.
    fn player_color(&mut self, _row: usize) -> Option<[u8; 3]> {
        None
    }
    /// The lines of a drop-down list. `None` for a list its row hides.
    fn combo(&mut self, _combo: Combo) -> Option<ComboSnapshot> {
        None
    }
    fn cell(&mut self, _cell: Cell) -> String {
        String::new()
    }
    /// Whether a player's box is checked. `None` for a box its row hides.
    fn player_check(&mut self, _check: PlayerCheck) -> Option<bool> {
        None
    }
    /// The citizens' percentage of a player row.
    fn citizens(&mut self, row: usize) -> PlayerSlider {
        PlayerSlider::citizens(row)
    }
    fn game_options(&mut self) -> GameOptions {
        GameOptions::default()
    }
    fn diplomacy_grid(&mut self) -> Option<(DiplomacyGrid, usize)> {
        None
    }
    fn tech_page(&mut self) -> TechPage {
        TechPage::default()
    }
    /// The lines of a technology list that depend on its selected one.
    fn tech_marks(&mut self, _side: Side, _sim_world: &ee_sim::World) -> Vec<usize> {
        Vec::new()
    }
    /// The editor form's help label as the toolkit shows it (none while hidden).
    fn help_popup(&mut self) -> Option<HelpPopup> {
        None
    }
}

/// A shown player row of the pages.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayerRowSnapshot {
    /// The player, from 1.
    pub row: usize,
    pub title: String,
    pub color_rgb: [u8; 3],
}

/// A shown button of the options page's diplomacy grid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DiplomacyCell {
    pub pair: PlayerPair,
    pub allies: bool,
    /// A click or a scenario load makes the pair visible.
    pub drawn: bool,
}

/// A toolkit combo box's lines and selected line (its list's), read for the drop-down the iced combo opens.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ComboSnapshot {
    pub lines: Vec<String>,
    pub selected: Option<usize>,
}

impl ComboSnapshot {
    /// The line the closed box shows: the first while none is selected.
    pub fn text(&self) -> &str {
        self.lines.get(self.selected.unwrap_or(0)).map_or("", String::as_str)
    }
}

/// Live data for the Players > Options & Diplomacy page.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GameOptionsPageSnapshot {
    pub diplomacy_title: String,
    pub options_title: String,
    pub player_count: usize,
    pub player_names: Vec<String>,
    pub unit_limit_label: String,
    pub unit_limit_text: String,
    pub per_player_label: String,
    pub per_player_text: String,
    pub wonders_label: String,
    pub wonders_text: String,
    pub check_labels: [String; Rule::ALL.len()],
    /// The diplomacy grid's shown buttons.
    pub diplomacy_cells: Vec<DiplomacyCell>,
}

/// The captions of the Instructions tab.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InstructionLabels {
    pub map: String,
    pub movie: String,
    pub sound: String,
    /// Over the boxes of [`TEXT_BOXES`].
    pub texts: [String; TEXT_BOXES.len()],
    pub localization: String,
    pub import: String,
    pub export: String,
}

/// Immutable snapshot of Scenario Editor sub-dialog state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Snapshot {
    pub page: Subscreen,
    pub players_tab_labels: [String; 5],
    pub max_players_label: String,
    pub all_players_label: String,
    pub set_all_players_label: String,
    pub resources_label: String,
    pub resource_col_labels: [String; 5],
    pub start_epoch_label: String,
    pub end_epoch_label: String,
    pub page2_player_label: String,
    pub page2_civ_label: String,
    pub page2_los_labels: [String; 4],
    pub ai_headers: [String; 9],
    pub player_rows: Vec<PlayerRowSnapshot>,
    /// The shown drop-down lists of the player pages or the Instructions tab.
    pub combos: BTreeMap<Combo, ComboSnapshot>,
    pub cells: BTreeMap<Cell, String>,
    /// The shown check boxes.
    pub checks: BTreeMap<Check, bool>,
    pub sliders: BTreeMap<SliderField, PlayerSlider>,
    pub game_options_page: GameOptionsPageSnapshot,
    pub instruction_labels: InstructionLabels,
    // Tech (`editor/editor_players.rs:691-733`: Player label 0x145, 4 type buttons, 2 lists, 4 arrows, 1 checkbox)
    pub tech_player_label: String,
    pub tech_unit_types_label: String,
    pub tech_enable_label: String,
    pub tech_disable_label: String,
    pub tech_type_labels: [String; 4],
    pub tech: TechPage,
    pub tech_marks: [Vec<usize>; 2],
    pub tech_display_epochs_label: String,
    /// The editor form's help label, while it shows.
    pub help_popup: Option<HelpPopup>,
}

fn tr(host: &mut impl EditorSubscreensHost, id: u32) -> String {
    let s = host.string(id);
    if s.is_empty() {
        #[cfg(test)]
        panic!("missing string table entry for IDS {id}");
        #[cfg(not(test))]
        format!("<missing:{id}>")
    } else {
        s
    }
}

impl Snapshot {
    /// Reads the live Scenario Editor sub-dialogs state from `host`. Empty live lists stay empty (no demo/placeholder data).
    pub fn read(host: &mut impl EditorSubscreensHost, sim_world: &ee_sim::World) -> Self {
        let page = match host.active_page() {
            EditorPage::Instructions => Subscreen::Instructions,
            _ => Subscreen::Players(host.players_page()),
        };
        let players_tab_labels = PlayerPage::ALL.map(|page| tr(host, page.string()));
        let mut heading = |id: u32, fallback: &str| {
            let text = host.string(id);
            if text.is_empty() {
                fallback.to_string()
            } else {
                text
            }
        };
        let page2_player_label = heading(string_ids::IDS_SE_PLAYER, "Player");
        let page2_civ_label = heading(string_ids::IDS_SE_CIVILIZATION, "Civilization");
        let page2_los_labels =
            core::array::from_fn(|k| heading(string_ids::IDS_CPU + k as u32, ["CPU", "Only", "Shared", "LOS"][k]));
        const AI_FALLBACKS: [&str; 9] = [
            "Active",
            "Cheat",
            "Attack",
            "Defend",
            "Build/Repair",
            "Explore",
            "Ignore",
            "Gather",
            "Citizen Percentage",
        ];
        let ai_headers = core::array::from_fn(|k| heading(string_ids::IDS_SE_ACTIVE + k as u32, AI_FALLBACKS[k]));

        let player_rows: Vec<_> = (1..=16)
            .filter_map(|row| {
                let color_rgb = host.player_color(row)?;
                Some(PlayerRowSnapshot { row, title: PlayerIdentity::title(row, |id| tr(host, id)), color_rgb })
            })
            .collect();

        let mut combos = Vec::new();
        let mut cells = Vec::new();
        let mut checks = BTreeMap::new();
        let mut sliders = BTreeMap::new();
        let options = host.game_options();
        match page {
            Subscreen::Players(_) => {
                combos.extend([Combo::MaxPlayers, Combo::Player]);
                for row in std::iter::once(0).chain(player_rows.iter().map(|r| r.row)) {
                    combos.extend([true, false].map(|start| Combo::Epoch(EpochField { row, start })));
                    combos.push(Combo::Civilization { row });
                    cells.extend((0..CAPPED_RESOURCES).map(|column| Cell::Resource(PlayerResource { row, column })));
                    if row != 0 {
                        combos.push(Combo::Engine { row });
                        cells.push(Cell::Name { row });
                    }
                    let flags = [PlayerFlag::CpuOnly, PlayerFlag::SharedLos]
                        .into_iter()
                        .chain((0..EE_SCREENS_SEPL_AI_COUNT).map(PlayerFlag::Ai));
                    checks.extend(flags.filter_map(|flag| {
                        let check = PlayerCheck { row, flag };
                        Some((Check::Player(check), host.player_check(check)?))
                    }));
                    sliders.insert(SliderField::Citizens { row }, host.citizens(row));
                }
                checks.extend(Rule::ALL.into_iter().map(|rule| (Check::Rule(rule), options.checks[rule as usize])));
                sliders.insert(SliderField::UnitLimit, options.population);
                sliders.insert(SliderField::Wonders, options.wonders);
            }
            Subscreen::Instructions => {
                combos.extend(MediaFile::ALL.map(Combo::Media));
                cells.extend(TEXT_BOXES.map(Cell::Text));
                cells.push(Cell::Text(TextField::Localization));
            }
        }
        let combos = combos.into_iter().filter_map(|combo| Some((combo, host.combo(combo)?))).collect();
        let cells = cells.into_iter().map(|cell| (cell, host.cell(cell))).collect();

        let grid = host.diplomacy_grid();
        let player_count = grid.as_ref().map_or(player_rows.len().max(2), |&(_, count)| count);
        let player_names = (0..player_count.saturating_sub(1).min(15))
            .map(|i| {
                let name = grid.as_ref().map(|(g, _)| g.names[i].clone()).unwrap_or_default();
                if name.is_empty() && i == 0 {
                    tr(host, string_ids::IDS_SE_HUMAN)
                } else {
                    name
                }
            })
            .collect();
        let diplomacy_cells = grid
            .iter()
            .flat_map(|(grid, count)| {
                PlayerPair::all().filter(|pair| pair.col() as usize <= *count).map(|pair| {
                    let PairStance { allies, drawn } = grid.stance(pair);
                    DiplomacyCell { pair, allies, drawn }
                })
            })
            .collect();
        const RULE_LABELS: [(u32, &str); Rule::ALL.len()] = [
            (string_ids::IDS_GAME_VICTORY_ALLOWED, "Victory Allowed"),
            (string_ids::IDS_TEAMS_LOCKED, "Teams Locked"),
            (string_ids::IDS_GAME_CHEAT_CODES, "Cheat Codes"),
            (string_ids::IDS_UNIT_IMPROVEMENTS, "Unit Improvements"),
            (string_ids::IDS_USE_CARBON_RESOURCE, "Use Carbon Resource"),
        ];
        let mut heading = |id: u32, fallback: &str| {
            let text = host.string(id);
            if text.is_empty() {
                fallback.to_string()
            } else {
                text
            }
        };
        let game_options_page = GameOptionsPageSnapshot {
            diplomacy_title: heading(string_ids::IDS_MUTUAL_DIPLOMACY_SETTINGS, "Mutual Diplomacy Settings"),
            options_title: heading(string_ids::IDS_GAME_OPTIONS, "Game Options"),
            player_count,
            player_names,
            unit_limit_label: heading(string_ids::IDS_GAME_GAME_UNIT_LIMIT, "Game Unit Limit"),
            unit_limit_text: options.population.value.to_string(),
            per_player_label: heading(string_ids::IDS_PER_PLAYER, "Per Player"),
            per_player_text: options.per_player(player_count.max(1) as u32).to_string(),
            wonders_label: heading(string_ids::IDS_WONDERS_FOR_VICTORY, "Wonders For Victory"),
            wonders_text: options.wonders.value.to_string(),
            check_labels: RULE_LABELS.map(|(id, fallback)| heading(id, fallback)),
            diplomacy_cells,
        };
        let history_label = heading(20555, "History");

        Self {
            page,
            players_tab_labels,
            max_players_label: tr(host, string_ids::IDS_MAX_PLAYERS),
            all_players_label: tr(host, string_ids::IDS_ALL_PLAYERS),
            set_all_players_label: tr(host, string_ids::IDS_SET_ALL_PLAYERS),
            resources_label: tr(host, string_ids::IDS_LOBBY_RESOURCES),
            resource_col_labels: core::array::from_fn(|i| tr(host, string_ids::IDS_RESOURCE_NAME_FIRST + i as u32)),
            start_epoch_label: tr(host, string_ids::IDS_START_EPOCH),
            end_epoch_label: tr(host, string_ids::IDS_END_EPOCH),
            page2_player_label,
            page2_civ_label,
            page2_los_labels,
            ai_headers,
            player_rows,
            combos,
            cells,
            checks,
            sliders,
            game_options_page,
            instruction_labels: InstructionLabels {
                map: tr(host, string_ids::IDS_SCEN_INST),
                movie: tr(host, string_ids::IDS_MOVIE),
                sound: tr(host, string_ids::IDS_INST_SOUND_OVER),
                texts: [
                    tr(host, string_ids::IDS_SCENARIO_INSTRUCTIONS),
                    tr(host, string_ids::IDS_SE_HINTS),
                    history_label,
                ],
                localization: tr(host, string_ids::IDS_LOCALIZATION_TEXT_FILE_NAME),
                import: tr(host, string_ids::IDS_IMPORT),
                export: tr(host, string_ids::IDS_EXPORT),
            },
            tech_player_label: tr(host, string_ids::IDS_SE_PLAYER),
            tech_unit_types_label: tr(host, string_ids::IDS_UNIT_TYPES),
            tech_enable_label: tr(host, string_ids::IDS_ENABLE_TECHNOLOGIES),
            tech_disable_label: tr(host, string_ids::IDS_DISABLE_TECHNOLOGIES),
            tech_type_labels: TechFilter::ALL.map(|filter| tr(host, filter.string())),
            tech: host.tech_page(),
            tech_marks: if page == Subscreen::Players(PlayerPage::Tech) {
                Side::ALL.map(|side| host.tech_marks(side, sim_world))
            } else {
                Default::default()
            },
            tech_display_epochs_label: tr(host, string_ids::IDS_DISPLAY_EPOCHS),
            help_popup: host.help_popup(),
        }
    }
}

/// The drop-down's border (the list's 2 px sunken bevel), line pitch and selection colour, measured at 1024 x 768.
const LIST_BORDER: f32 = 2.0;
const LIST_LINE_PITCH: f32 = 17.0;
const LIST_SELECTION: Color = Color::from_rgb(0.0, 0.0, 1.0);
/// Players lists allow 400 pixels, with a separate 16-line limit for the max players box.
const LIST_MAX_HEIGHT: f32 = 400.0;
const LIST_MAX_HEIGHT_MAX_PLAYERS: f32 = 16.0 * LIST_LINE_PITCH;
/// The Instructions tab's file combo boxes' width.
const INSTR_COMBO_WIDTH: f32 = 151.0;
/// The form's height the toolkit lays the list out in (`OpenListBox`'s window height).
const FORM_HEIGHT: f32 = 768.0;

/// `UIComboBox::OpenListBox`'s list for a combo box at `y` (its 19-pixel text box from there) with `lines` lines
/// and the limit `max` -> its top and height (drawn pixels): below the text box when it fits or there is more room
/// below, else above; never taller than the room on that side.
pub fn dropdown_rect(y: f32, lines: usize, max: f32) -> (f32, f32) {
    let wanted = (lines as f32 * LIST_LINE_PITCH + 2.0 * LIST_BORDER + 1.0).min(max);
    let tb_bottom = y + 18.0;
    let below = FORM_HEIGHT - tb_bottom - 1.0;
    let above = y - 1.0;
    if wanted > below && below < above {
        let h = wanted.min(above);
        (y - 1.0 - h, h + 1.0)
    } else {
        (tb_bottom + 1.0, wanted.min(below) + 1.0)
    }
}

/// GPU/CPU visual assets for [`EditorSubscreensScreen`].
#[derive(Clone, Debug)]
pub struct Assets {
    pub full_bg: iced_core::image::Handle,
    pub chrome: EditorChromeAssets,
}

impl Assets {
    /// Loads the tiled `scenfull` backdrop (`scenfull_1_1..3_4.png`) and shared editor chrome.
    pub fn load() -> Result<Self, String> {
        Ok(Self { full_bg: theme::tiled_background("scenfull", 4, 3)?, chrome: EditorChromeAssets::load()? })
    }
}

/// Actions dispatched from [`EditorSubscreensScreen::update`] to the UI thread (pure safe Rust, never `with_world_mut`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    SelectPlayerPage(PlayerPage),
    SetAllPlayers,
    SelectTechFilter(TechFilter),
    SetDisplayEpochs(bool),
    ToggleDiplomacy(PlayerPair),
    MoveTechnology(TechArrow),
    /// Dispatch a scenario editor screen event through `editor::scenario_editor_ffi::dispatch`.
    ScenarioEvent(ScenarioEvent),
    Toolbar(ToolbarCommand),
    ImportText,
    ExportText,
    ToggleCheck(Check),
    SelectTechnology(Side, usize),
    /// A line picked in an open drop-down list, as a click on it does: the start epoch keeps the end epoch at or
    /// after it, and the max players box sets the player count.
    CommitComboLine(Combo, usize),
    /// The text of a box (a Players cell: the tab stores its edits when it is left).
    SetEditText(Cell, String),
    /// Drag the slider's thumb to the design point.
    SliderDragTo {
        slider: SliderField,
        x: i32,
        y: i32,
    },
    /// Page toward the design point where the track click ended.
    SliderReleaseAt {
        slider: SliderField,
        x: i32,
        y: i32,
    },
    /// The colour button of player `row` clicked: the next colour, or the previous (`back`: a right click).
    CycleColor {
        row: usize,
        back: bool,
    },
    /// Resolve an explicit `///` lookup against the editor draft.
    ResolveInstruction(TextField),
    /// A list's scroll bar or wheel input on the toolkit's bar.
    ListScroll(Side, scroll::ListScrollCall),
    /// The toolkit form's mouse location set to the design point (`UIForm::UpdateMouseLocation`).
    PointerAt {
        x: i32,
        y: i32,
    },
}

/// Messages produced by [`EditorSubscreensScreen`] widgets.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Message {
    SelectPlayersPage(PlayerPage),
    // Instructions
    ImportText,
    ExportText,
    // Tech (`editor/editor_players.rs:691-733`)
    SelectTechType(TechFilter),
    SelectTechnology(Side, usize),
    MoveTechnology(TechArrow),
    HoldTechnology(TechArrow),
    ReleaseTechnology(TechArrow),
    ToggleDisplayEpochs,
    OpenCivBuilder,
    // Combo boxes and edit cells (Players, Instructions): open or close a drop-down, a click outside the open one
    // (it only closes it, as the toolkit's list takes that click), a line picked, a cell's new text
    ToggleCombo(Combo),
    CloseCombo,
    SelectComboLine(Combo, usize),
    EditCell(Cell, String),
    ToggleCheck(Check),
    SliderDrag {
        slider: SliderField,
        x: i32,
        y: i32,
    },
    SliderRelease {
        slider: SliderField,
        x: i32,
        y: i32,
    },
    SetAllPlayers,
    CycleColor {
        row: usize,
        back: bool,
    },
    ToggleDiplomacy(PlayerPair),
    /// Enter in a text box or the localization file name.
    SubmitText(TextField),
    InstructionScroll(TextField, scroll::ListScrollCall),
    RevealInstruction {
        field: TextField,
        row: usize,
    },
    /// A list's scroll bar or wheel input.
    ListScroll(Side, scroll::ListScrollCall),
    /// The pointer moved to the design point (`x`, `y`): the toolkit form's mouse location, for its controls'
    /// mouse-over and its help label (`UIForm::UpdateMouseLocation`).
    PointerMoved {
        x: i32,
        y: i32,
    },
    // Switch directly to a scenario editor form tab (0..=6)
    SwitchFormTab(EditorPage),
    /// A toolbar button (the editor form's own: the same call as on the other tabs).
    Toolbar(ToolbarAction),
}

/// The iced Scenario Editor Sub-Dialogs screen.
pub struct EditorSubscreensScreen {
    assets: Assets,
    snapshot: Snapshot,
    fonts: FontCache,
    instruction_windows: [Option<instructions::Window>; 3],
    /// The drop-down list that is open.
    open_combo: Option<Combo>,
    /// Single-line transfer repeats after 500ms, then every 200ms while the pointer stays down.
    held_arrow: Option<(TechArrow, Option<u64>)>,
}

/// The most characters a box takes and whether it takes digits only (`make_row`: a resource cell 6, numbers only; a
/// name 50; the Instructions tab's texts any length, its file name 0x100).
pub fn cell_limits(cell: Cell) -> (usize, bool) {
    match cell {
        Cell::Resource(_) => (6, true),
        Cell::Name { .. } => (50, false),
        Cell::Text(TextField::Localization) => (0x100, false),
        Cell::Text(_) => (usize::MAX, false),
    }
}

/// A typed text as the toolkit's single-line edit box keeps it (`UIEditBox::AddChar`): a numbers-only box drops
/// other characters, and the box takes at most `max` characters.
pub fn edit_filter(text: &str, max: usize, numeric: bool) -> String {
    text.chars().filter(|c| !numeric || c.is_ascii_digit()).take(max).collect()
}

fn selected_player(snapshot: &Snapshot) -> Option<usize> {
    snapshot.combos.get(&Combo::Player)?.selected
}

impl EditorSubscreensScreen {
    /// The scale the screen is drawn at (the frame's physical pixels per logical one): its text's drop shadow
    /// depends on it.
    pub fn set_render_scale(&mut self, scale: f32) {
        self.fonts.set_render_scale(scale);
    }

    pub fn new(assets: Assets, snapshot: Snapshot) -> Self {
        let mut screen = Self {
            assets,
            snapshot,
            instruction_windows: [None, None, None],
            fonts: FontCache::default(),
            open_combo: None,
            held_arrow: None,
        };
        screen.instruction_windows = std::array::from_fn(|i| screen.instruction_window(i, 0));
        screen
    }

    /// The combo box whose drop-down is open, if any.
    pub fn open_combo(&self) -> Option<Combo> {
        self.open_combo
    }

    fn combo(&self, combo: Combo) -> &str {
        self.snapshot.combos.get(&combo).map_or("", ComboSnapshot::text)
    }

    fn cell(&self, cell: Cell) -> &str {
        self.snapshot.cells.get(&cell).map_or("", String::as_str)
    }

    fn checked(&self, check: Check) -> bool {
        self.snapshot.checks.get(&check).copied().unwrap_or_default()
    }

    fn slider(&self, field: SliderField) -> PlayerSlider {
        self.snapshot.sliders.get(&field).copied().unwrap_or_default()
    }

    pub fn snapshot(&self) -> &Snapshot {
        &self.snapshot
    }

    pub fn set_snapshot(&mut self, snapshot: Snapshot) {
        if snapshot.page != Subscreen::Players(PlayerPage::Tech)
            || selected_player(&snapshot) != selected_player(&self.snapshot)
            || snapshot.tech.filter != self.snapshot.tech.filter
        {
            self.held_arrow = None;
        }
        let previous = std::mem::replace(&mut self.snapshot, snapshot);
        // Preserve each scroll position across the host's regular refreshes. Imports and lookups start at line one.
        for (i, field) in TEXT_BOXES.into_iter().enumerate() {
            let cell = Cell::Text(field);
            if previous.cells.get(&cell) != self.snapshot.cells.get(&cell) {
                self.instruction_windows[i] = self.instruction_window(i, 0);
            }
        }
    }

    pub(crate) fn cancel_tech_repeat(&mut self) {
        self.held_arrow = None;
    }

    pub(crate) fn repeat_tech_move(&mut self, now: u64) -> Option<Message> {
        let (arrow, next) = self.held_arrow.as_mut()?;
        let deadline = next.get_or_insert_with(|| now.saturating_add(500));
        if now < *deadline {
            return None;
        }
        *deadline = now.saturating_add(200);
        Some(Message::MoveTechnology(*arrow))
    }

    /// Processes a widget message, updating local state and returning zero or more UI-thread [`Action`]s.
    pub fn update(&mut self, message: Message) -> Vec<Action> {
        // a drop-down closes on any other message (the toolkit's list closes when the click leaves it)
        if !matches!(message, Message::ToggleCombo(_) | Message::EditCell(..) | Message::PointerMoved { .. }) {
            self.open_combo = None;
        }
        match message {
            Message::SelectPlayersPage(page) => {
                self.snapshot.page = Subscreen::Players(page);
                vec![Action::SelectPlayerPage(page)]
            }
            Message::ImportText => vec![Action::ImportText],
            Message::ExportText => vec![Action::ExportText],
            Message::SelectTechType(filter) => {
                self.snapshot.tech.filter = filter;
                vec![Action::SelectTechFilter(filter)]
            }
            Message::SelectTechnology(side, line) => {
                self.snapshot.tech.lists[side as usize].selected = Some(line);
                vec![Action::SelectTechnology(side, line)]
            }
            Message::MoveTechnology(arrow) => vec![Action::MoveTechnology(arrow)],
            Message::HoldTechnology(arrow) => {
                if arrow.single() {
                    self.held_arrow = Some((arrow, None));
                    vec![Action::MoveTechnology(arrow)]
                } else {
                    Vec::new()
                }
            }
            Message::ReleaseTechnology(arrow) => {
                if self.held_arrow.is_some_and(|(held, _)| held == arrow) {
                    self.cancel_tech_repeat();
                }
                Vec::new()
            }
            Message::ToggleDisplayEpochs => {
                let shown = &mut self.snapshot.tech.display_epochs;
                *shown = !*shown;
                vec![Action::SetDisplayEpochs(*shown)]
            }
            Message::OpenCivBuilder => vec![Action::ScenarioEvent(ScenarioEvent::OpenCivBuilder)],
            Message::ToggleCombo(combo) => {
                self.open_combo = if self.open_combo == Some(combo) { None } else { Some(combo) };
                Vec::new()
            }
            Message::CloseCombo => Vec::new(),
            Message::SelectComboLine(combo, line) => match self.snapshot.combos.get_mut(&combo) {
                Some(shown) if line < shown.lines.len() => {
                    shown.selected = Some(line);
                    vec![Action::CommitComboLine(combo, line)]
                }
                _ => Vec::new(),
            },
            Message::RevealInstruction { field, row } => {
                self.reveal_instruction(field, row);
                Vec::new()
            }
            Message::InstructionScroll(field, call) => {
                self.scroll_instruction(field, call);
                Vec::new()
            }
            Message::EditCell(cell, text) => {
                let (max, numeric) = cell_limits(cell);
                let text = edit_filter(&text, max, numeric);
                let field = TEXT_BOXES.iter().position(|&field| cell == Cell::Text(field)).map(|i| {
                    let old = self.cell(cell);
                    let top = if text.starts_with(old) || old.starts_with(&text) {
                        // Follow typing and backspacing at the end of the document.
                        i32::MAX as u32
                    } else {
                        self.instruction_windows[i].as_ref().map_or(0, |w| w.scroll.top as u32)
                    };
                    (i, top)
                });
                self.snapshot.cells.insert(cell, text.clone());
                if let Some((i, top)) = field {
                    self.instruction_windows[i] = self.instruction_window(i, top);
                }
                vec![Action::SetEditText(cell, text)]
            }
            Message::ToggleCheck(check) => match self.snapshot.checks.get_mut(&check) {
                Some(checked) => {
                    *checked = !*checked;
                    vec![Action::ToggleCheck(check)]
                }
                None => Vec::new(),
            },
            Message::SliderDrag { slider, x, y } => vec![Action::SliderDragTo { slider, x, y }],
            Message::SliderRelease { slider, x, y } => vec![Action::SliderReleaseAt { slider, x, y }],
            Message::SetAllPlayers => vec![Action::SetAllPlayers],
            Message::ListScroll(side, call) => vec![Action::ListScroll(side, call)],
            Message::PointerMoved { x, y } => vec![Action::PointerAt { x, y }],
            Message::CycleColor { row, back } => vec![Action::CycleColor { row, back }],
            Message::ToggleDiplomacy(pair) => {
                let cells = &mut self.snapshot.game_options_page.diplomacy_cells;
                match cells.iter_mut().find(|c| c.pair == pair) {
                    Some(cell) => {
                        cell.allies = !cell.allies;
                        cell.drawn = true;
                        vec![Action::ToggleDiplomacy(pair)]
                    }
                    None => Vec::new(),
                }
            }
            Message::SubmitText(TextField::Localization) => Vec::new(),
            Message::SubmitText(field) => vec![Action::ResolveInstruction(field)],
            Message::SwitchFormTab(page) => vec![Action::Toolbar(ToolbarCommand::Tab(page))],
            Message::Toolbar(act) => match scenario_editor::toolbar_call(act) {
                scenario_editor::ToolbarCall::Event(ev) => vec![Action::ScenarioEvent(ev)],
                scenario_editor::ToolbarCall::Command(command) => vec![Action::Toolbar(command)],
            },
        }
    }

    /// Full-view editor tabs (`Players`, `Instructions`) cover the entire window.
    pub fn hit_rects(&self, size: Size) -> Vec<Rectangle> {
        vec![Rectangle { x: 0.0, y: 0.0, width: size.width, height: size.height }]
    }

    /// Builds the iced element tree for the active full-view Scenario Editor sub-screen (`scenfull` parchment backdrop).
    pub fn view<R: UiRenderer + 'static>(&self, size: Size) -> Element<'_, Message, R> {
        let sy = size.height / theme::DESIGN.height;
        // the toolkit keeps the tabs' controls at their 1024-pixel places on a wide window; Scenfull stretches
        let sx = scenario_editor::editor_x_scale(size.width / theme::DESIGN.width, sy);
        let mut layers: Vec<Element<'_, Message, R>> = Vec::with_capacity(32);

        // 1. Full-screen tiled parchment backdrop (`scenfull_1_1..3_4.png`)
        layers.push(
            image::Image::new(self.assets.full_bg.clone())
                .width(Length::Fill)
                .height(Length::Fill)
                .content_fit(ContentFit::Fill)
                .into(),
        );

        // 2. Active sub-screen body
        match self.snapshot.page {
            Subscreen::Players(PlayerPage::Tech) => self.push_tech_full_view::<R>(&mut layers, sx, sy),
            Subscreen::Players(page) => self.push_players_full_view::<R>(&mut layers, page, sx, sy),
            Subscreen::Instructions => self.push_instructions_full_view::<R>(&mut layers, sx, sy),
        }

        // 3. Bottom-left 7 tab icons + Civ Builder + bottom-right 6 toolbar icons (`se buttons.png`, no minimap)
        layers.extend(scenario_editor::view_editor_icon_strip::<Message, R>(
            &self.assets.chrome,
            sx,
            sy,
            self.snapshot.page.form_page(),
            Message::SwitchFormTab,
            Message::OpenCivBuilder,
            Message::Toolbar,
        ));

        // 4. An open combo box's drop-down over everything; a click anywhere else only closes it
        if let Some(combo) = self.open_combo {
            if let Some(list) = self.combo_dropdown::<R>(combo, sx, sy) {
                layers.push(dropdown_click_catcher(Message::CloseCombo));
                layers.push(list);
            }
        }

        // 5. The form's help label over everything (the toolkit's tool tip)
        if let Some(help) = &self.snapshot.help_popup {
            layers.push(help.view::<Message, R>(&self.fonts, (sx, sy)));
        }

        let stack = Stack::with_children(layers).width(Length::Fixed(size.width)).height(Length::Fixed(size.height));
        pointer_layer(stack.into(), (sx, sy), |x, y| Message::PointerMoved { x, y })
    }

    /// The toolkit rectangle (x, y, width; 20 high) of a drop-down list's box on the shown page, at 1024 x 768.
    pub fn combo_rect(&self, combo: Combo) -> Option<[f32; 3]> {
        let row_y = |row: usize| {
            if row == 0 {
                return Some(74.0);
            }
            let shown = self.snapshot.player_rows.iter().position(|r| r.row == row)?;
            Some(130.0 + shown as f32 * 26.0)
        };
        let (page, combo) = match (self.snapshot.page, combo) {
            (Subscreen::Instructions, Combo::Media(file)) => {
                return Some([[20.0, 437.0, 854.0][file as usize], 22.0, INSTR_COMBO_WIDTH])
            }
            // the editor's player box moved onto the tech page
            (Subscreen::Players(PlayerPage::Tech), Combo::Player) => return Some([5.0, 74.0, 140.0]),
            (Subscreen::Players(page), combo) => (page, combo),
            _ => return None,
        };
        let (x, y) = match (page, combo) {
            (PlayerPage::Tech | PlayerPage::Options, _) => return None,
            (_, Combo::MaxPlayers) => return Some([5.0, 47.0, 125.0]),
            (PlayerPage::Resources, Combo::Epoch(EpochField { row, start })) => {
                (if start { 440.0 } else { 620.0 }, row_y(row)?)
            }
            (PlayerPage::Players, Combo::Civilization { row }) => (325.0, row_y(row)?),
            (PlayerPage::Players, Combo::Engine { row }) if self.snapshot.combos.contains_key(&combo) => {
                (605.0, row_y(row)?)
            }
            _ => return None,
        };
        Some([x, y, 175.0])
    }

    /// The toolkit's drop-down of `combo` (UIComboBox's list, a UILBString), measured at 1024 x 768 on
    /// the Players tab: from the combo box's left, right under its 19-pixel text box, as wide as the control (a
    /// pixel wider than the closed box), a 2 px sunken bevel around a black list, a line every 17 px from 2 px in
    /// with its text 3 px in, the selected line pure blue from its top for 16 px and as wide as the list's inside
    /// less a pixel, gold text in the screen font. As `UIComboBox::OpenListBox` it opens above the box when it does
    /// not fit below and there is more room above, never taller than the room or the list's limit; a list longer
    /// than that shows its first lines. Probed as `combo_popup` with the selected line.
    fn combo_dropdown<'a, R: UiRenderer + 'static>(
        &'a self,
        combo: Combo,
        sx: f32,
        sy: f32,
    ) -> Option<Element<'a, Message, R>> {
        let at = self.combo_rect(combo)?;
        let shown = self.snapshot.combos.get(&combo)?;
        let max = if combo == Combo::MaxPlayers { LIST_MAX_HEIGHT_MAX_PLAYERS } else { LIST_MAX_HEIGHT };
        let pick = move |line| Message::SelectComboLine(combo, line);
        Some(toolkit_dropdown(&self.fonts, shown, at, max, (sx, sy), pick))
    }

    fn push_players_full_view<'a, R: UiRenderer + 'static>(
        &'a self,
        layers: &mut Vec<Element<'a, Message, R>>,
        page: PlayerPage,
        sx: f32,
        sy: f32,
    ) {
        let place = |x: f32, y: f32, w: f32, h: f32, el: Element<'a, Message, R>| -> Element<'a, Message, R> {
            place_rect(Rectangle { x: x * sx, y: y * sy, width: w * sx, height: h * sy }, el)
        };
        let font = theme::sans(iced_core::font::Weight::Normal);
        let text_sz = (11.5 * sy).clamp(9.0, 16.0);
        // the combo box's own arrow (`uicontrols` 100..120 x 20..40, as the toolkit's box draws it)
        let arrow = &self.assets.chrome.controls.combo.arrow;
        let gold = Color::from_rgb8(255, 248, 32);
        let dark_bg = Color::from_rgba(0.0, 0.0, 0.0, 0.40);
        let text_layout = TextLayout {
            fonts: &self.fonts,
            window_height: sy * theme::DESIGN.height,
            designed_height: theme::DESIGN.height,
        };
        // `editor_sefmx.rs`: the Players tab's `gSeplScreenFont = gU531938` (the game's Arial 14)
        let large_font = ControlFont::global(FONT_U531938);

        let dark_hdr = |caption: &'a str, w: f32, h: f32| -> Element<'a, Message, R> {
            let rect = Rectangle { x: 0.0, y: 0.0, width: w * sx, height: h * sy };
            let inner: Element<'a, Message, R> =
                if let Some(placed) = text_layout.label(caption, rect, large_font, 0.0, Align::Center, false, gold) {
                    placed.width(Length::Fill).height(Length::Fill).into()
                } else {
                    text(caption).font(font).size(text_sz).color(gold).into()
                };
            container(inner)
                .width(Length::Fill)
                .height(Length::Fill)
                .align_x(alignment::Horizontal::Center)
                .align_y(alignment::Vertical::Center)
                .style(move |_| container::Style {
                    background: Some(Background::Color(dark_bg)),
                    border: Border::default(),
                    ..container::Style::default()
                })
                .into()
        };

        let dark_label = |caption: &'a str, w: f32, h: f32| -> Element<'a, Message, R> {
            let rect = Rectangle { x: 0.0, y: 0.0, width: w * sx, height: h * sy };
            let inner: Element<'a, Message, R> =
                if let Some(placed) = text_layout.label(caption, rect, large_font, 0.0, Align::Left, false, gold) {
                    placed.width(Length::Fill).height(Length::Fill).into()
                } else {
                    container(text(caption).font(font).size(text_sz).color(gold))
                        .padding([0.0, 2.0 * sx])
                        .align_y(alignment::Vertical::Center)
                        .into()
                };
            container(inner)
                .width(Length::Fill)
                .height(Length::Fill)
                .style(move |_| container::Style {
                    background: Some(Background::Color(dark_bg)),
                    border: Border::default(),
                    ..container::Style::default()
                })
                .into()
        };

        let dark_cell = |cell: Cell, w: f32, h: f32| -> Element<'a, Message, R> {
            let value = self.cell(cell);
            let rect = Rectangle { x: 0.0, y: 0.0, width: (w * sx - 4.0).max(1.0), height: (h * sy - 4.0).max(1.0) };
            let inner_text: Element<'a, Message, R> =
                if let Some(placed) = text_layout.label(value, rect, large_font, 0.0, Align::Left, false, gold) {
                    placed.width(Length::Fill).height(Length::Fill).into()
                } else {
                    container(text(value).font(font).size(text_sz).color(gold))
                        .padding([0.0, 2.0 * sx])
                        .align_y(alignment::Vertical::Center)
                        .into()
                };
            let inner = container(inner_text)
                .width(Length::Fill)
                .height(Length::Fill)
                .style(move |_| container::Style {
                    background: Some(Background::Color(dark_bg)),
                    border: Border::default(),
                    ..container::Style::default()
                })
                .into();
            edit_cell(theme::bevel_frame(inner, 2.0, true), cell, value, text_sz)
        };

        let dark_combo = |key: &'static str, combo: Combo, w: f32| -> Element<'a, Message, R> {
            let value = self.combo(combo);
            let box_w = (w * sx - 19.0 * sx - 4.0).max(1.0);
            let box_h = (19.0 * sy - 4.0).max(1.0);
            let rect = Rectangle { x: 0.0, y: 0.0, width: box_w, height: box_h };
            let inner_text: Element<'a, Message, R> =
                if let Some(placed) = text_layout.label(value, rect, large_font, 0.0, Align::Left, false, gold) {
                    placed.width(Length::Fill).height(Length::Fill).into()
                } else {
                    container(text(value).font(font).size(text_sz).color(gold))
                        .padding([0.0, 2.0 * sx])
                        .align_y(alignment::Vertical::Center)
                        .into()
                };
            let shown = closed_combo(inner_text, dark_bg, arrow, (sx, sy));
            combo_button(key, combo, value, shown)
        };

        let bevel_btn = |key: &'static str,
                         caption: &'a str,
                         w: f32,
                         h: f32,
                         sunken: bool,
                         on_press: Option<Message>|
         -> Element<'a, Message, R> {
            let inner_rect =
                Rectangle { x: 0.0, y: 0.0, width: (w * sx - 6.0).max(1.0), height: (h * sy - 6.0).max(1.0) };
            let label_el: Element<'a, Message, R> =
                if let Some(placed) = text_layout.button(caption, inner_rect, large_font, 0.0, Color::WHITE) {
                    placed.width(Length::Fill).height(Length::Fill).into()
                } else {
                    container(text(caption).font(font).size(text_sz).color(Color::WHITE))
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .align_x(alignment::Horizontal::Center)
                        .align_y(alignment::Vertical::Center)
                        .into()
                };
            let mut b = button(label_el).padding(0).width(Length::Fill).height(Length::Fill).style(|_, status| {
                let bg = match status {
                    button::Status::Pressed => Color::from_rgba(0.12, 0.12, 0.12, 0.95),
                    _ => Color::BLACK,
                };
                button::Style {
                    background: Some(Background::Color(bg)),
                    text_color: Color::WHITE,
                    border: Border::default(),
                    ..button::Style::default()
                }
            });
            if let Some(msg) = on_press {
                b = b.on_press(msg);
            }
            theme::bevel_frame(ProbeWrap::new(key, caption.to_string(), b).into(), 3.0, sunken)
        };

        // Top 5 sub-tab buttons (`editor_players.rs:678-688`: x = 0, 151, 302, 453, 604; w = 150, h = 25, 3px bevel)
        for (i, tab) in PlayerPage::ALL.into_iter().enumerate() {
            layers.push(place(
                i as f32 * 150.0,
                0.0,
                150.0,
                25.0,
                bevel_btn(
                    page_key(tab),
                    self.snapshot.players_tab_labels[i].as_str(),
                    150.0,
                    25.0,
                    tab == page,
                    Some(Message::SelectPlayersPage(tab)),
                ),
            ));
        }

        // the editor's global fonts (`editor_players.rs` `EE_SCREENS_SEPL_FONT_*`): `gU531930`, `gU531934`,
        // `gFontArial18`
        let small_font = ControlFont::global(FONT_U531930);
        let med_font = ControlFont::global(FONT_U531934);
        let title_font = ControlFont::global(FONT_ARIAL18);
        let dark_bg_50 = Color::from_rgba(0.0, 0.0, 0.0, 0.50);

        let horiz_slider = |field: SliderField| -> Element<'a, Message, R> {
            let track = container(Space::new().width(Length::Fill).height(Length::Fill))
                .width(Length::Fill)
                .height(Length::Fill)
                .style(move |_| container::Style {
                    background: Some(Background::Color(dark_bg)),
                    border: Border::default(),
                    ..container::Style::default()
                });
            let track_bevel = theme::bevel_frame(track.into(), 2.0, true);
            let model = self.slider(field);
            let [left, _, right, _] = model.thumb();
            let thumb_x = (left - model.rect[0]) as f32 * sx;
            let input = slider::EditorSliderInput::new(
                "esub_slider",
                model.value.to_string(),
                (left as f32, right as f32),
                (sx, sy),
                move |p| Message::SliderDrag { slider: field, x: p.x as i32, y: p.y as i32 },
                move |p| Message::SliderRelease { slider: field, x: p.x as i32, y: p.y as i32 },
            );
            Stack::with_children(vec![
                track_bevel,
                theme::place(
                    image::Image::new(self.assets.chrome.scroll_thumb.clone())
                        .width(Length::Fixed(20.0 * sx))
                        .height(Length::Fixed(20.0 * sy))
                        .content_fit(ContentFit::Fill),
                    thumb_x,
                    0.0,
                    Length::Fixed(20.0 * sx),
                    Length::Fixed(20.0 * sy),
                ),
                input.into(),
            ])
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
        };

        let checkbox_icon = |checked: bool| -> Element<'a, Message, R> {
            let icon = if checked {
                &self.assets.chrome.controls.checkbox.checked
            } else {
                &self.assets.chrome.controls.checkbox.unchecked
            };
            image::Image::new(icon.clone())
                .width(Length::Fill)
                .height(Length::Fill)
                .content_fit(ContentFit::Fill)
                .into()
        };
        // a toolkit check box: a click toggles it (`UICheckBox::ButtonUp`)
        let check = |key: &'static str, check: Check, shown: Element<'a, Message, R>| {
            clickable(key, if self.checked(check) { "1" } else { "0" }, shown, Message::ToggleCheck(check))
        };
        let check_icon = |key: &'static str, box_: Check| check(key, box_, checkbox_icon(self.checked(box_)));

        // a citizens slider's value
        let percent = |value: i32| -> Element<'a, Message, R> {
            let rect = Rectangle { x: 0.0, y: 0.0, width: 50.0 * sx, height: 20.0 * sy };
            let value = value.to_string();
            let inner: Element<'a, Message, R> =
                if let Some(placed) = text_layout.label(&value, rect, large_font, 0.0, Align::Left, false, gold) {
                    placed.width(Length::Fill).height(Length::Fill).into()
                } else {
                    text(value).font(font).size(text_sz).color(gold).into()
                };
            container(inner)
                .width(Length::Fill)
                .height(Length::Fill)
                .style(move |_| container::Style {
                    background: Some(Background::Color(dark_bg_50)),
                    border: Border::default(),
                    ..container::Style::default()
                })
                .into()
        };

        if page == PlayerPage::Options {
            // Game Options & Mutual Diplomacy Settings (`editor_players.rs:735-846`)
            let opt = &self.snapshot.game_options_page;
            let title_hdr = |caption: &'a str, w: f32| -> Element<'a, Message, R> {
                let rect = Rectangle { x: 0.0, y: 0.0, width: w * sx, height: 25.0 * sy };
                let inner: Element<'a, Message, R> = if let Some(placed) =
                    text_layout.label(caption, rect, title_font, 0.0, Align::Center, false, gold)
                {
                    placed.width(Length::Fill).height(Length::Fill).into()
                } else {
                    text(caption).font(font).size((15.0 * sy).clamp(11.0, 20.0)).color(gold).into()
                };
                container(inner)
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .align_x(alignment::Horizontal::Center)
                    .align_y(alignment::Vertical::Center)
                    .style(move |_| container::Style {
                        background: Some(Background::Color(dark_bg)),
                        border: Border::default(),
                        ..container::Style::default()
                    })
                    .into()
            };
            layers.push(place(
                7.0,
                50.0,
                555.0,
                25.0,
                ProbeWrap::new(
                    "esub_players_options_body",
                    opt.diplomacy_title.as_str(),
                    title_hdr(opt.diplomacy_title.as_str(), 555.0),
                )
                .into(),
            ));
            layers.push(place(600.0, 50.0, 175.0, 25.0, title_hdr(opt.options_title.as_str(), 175.0)));

            // Diplomacy grid headers: columns 2..=player_count, rows 1..player_count (23 x 23 and the names 125 x 23
            // as the toolkit draws them: its rectangles hold their last pixel)
            let count = opt.player_count.clamp(2, 16);
            for c in 0..(count - 1) {
                let x = (c + 1) as f32 * 25.0 + 274.0;
                let num_s = format!("{}", c + 2);
                let rect = Rectangle { x: 0.0, y: 0.0, width: 23.0 * sx, height: 23.0 * sy };
                let inner: Element<'a, Message, R> = if let Some(placed) =
                    text_layout.label(num_s.as_str(), rect, large_font, 0.0, Align::Center, false, gold)
                {
                    placed.width(Length::Fill).height(Length::Fill).into()
                } else {
                    text(num_s).font(font).size(text_sz).color(gold).into()
                };
                layers.push(place(
                    x,
                    100.0,
                    23.0,
                    23.0,
                    container(inner)
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .align_x(alignment::Horizontal::Center)
                        .align_y(alignment::Vertical::Center)
                        .style(move |_| container::Style {
                            background: Some(Background::Color(dark_bg)),
                            border: Border::default(),
                            ..container::Style::default()
                        })
                        .into(),
                ));
            }
            for i in 0..(count - 1) {
                let y = i as f32 * 25.0 + 125.0;
                let num_s = format!("{}", i + 1);
                let rect = Rectangle { x: 0.0, y: 0.0, width: 23.0 * sx, height: 23.0 * sy };
                let inner: Element<'a, Message, R> = if let Some(placed) =
                    text_layout.label(num_s.as_str(), rect, large_font, 0.0, Align::Center, false, gold)
                {
                    placed.width(Length::Fill).height(Length::Fill).into()
                } else {
                    text(num_s).font(font).size(text_sz).color(gold).into()
                };
                layers.push(place(
                    249.0,
                    y,
                    23.0,
                    23.0,
                    container(inner)
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .align_x(alignment::Horizontal::Center)
                        .align_y(alignment::Vertical::Center)
                        .style(move |_| container::Style {
                            background: Some(Background::Color(dark_bg)),
                            border: Border::default(),
                            ..container::Style::default()
                        })
                        .into(),
                ));
                let pname = opt.player_names.get(i).map(String::as_str).unwrap_or("");
                layers.push(place(7.0, y, 125.0, 23.0, dark_label(pname, 125.0, 23.0)));
            }

            // the grid's buttons (`EESEUIBDiplomacy`): the allies or enemies sprite, a click toggles the pair
            for cell in &opt.diplomacy_cells {
                let [x, y] = cell.pair.origin();
                let picture: Element<'a, Message, R> = if cell.drawn {
                    let (normal, _) = &self.assets.chrome.diplomacy[usize::from(!cell.allies)];
                    image::Image::new(normal.clone())
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .content_fit(ContentFit::Fill)
                        .into()
                } else {
                    Space::new().width(Length::Fill).height(Length::Fill).into()
                };
                let label = if cell.allies { "allies" } else { "enemies" };
                let el = clickable("esub_players_diplomacy_cell", label, picture, Message::ToggleDiplomacy(cell.pair));
                layers.push(place(x as f32, y as f32, 23.0, 23.0, el));
            }

            // Right column: Game Options (`editor_players.rs:790-845`: `gU531934` = Tahoma 12)
            let med_label = |caption: &'a str, w: f32, h: f32| -> Element<'a, Message, R> {
                let rect = Rectangle { x: 0.0, y: 0.0, width: w * sx, height: h * sy };
                let inner: Element<'a, Message, R> =
                    if let Some(placed) = text_layout.label(caption, rect, med_font, 0.0, Align::Left, false, gold) {
                        placed.width(Length::Fill).height(Length::Fill).into()
                    } else {
                        text(caption).font(font).size(text_sz).color(gold).into()
                    };
                container(inner)
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .style(move |_| container::Style {
                        background: Some(Background::Color(dark_bg)),
                        border: Border::default(),
                        ..container::Style::default()
                    })
                    .into()
            };
            layers.push(place(600.0, 100.0, 175.0, 14.0, med_label(opt.unit_limit_label.as_str(), 175.0, 14.0)));
            let unit_limit = horiz_slider(SliderField::UnitLimit);
            layers.push(place(600.0, 114.0, 125.0, 20.0, unit_limit));
            layers.push(place(725.0, 114.0, 50.0, 14.0, med_label(opt.unit_limit_text.as_str(), 50.0, 14.0)));
            layers.push(place(600.0, 134.0, 125.0, 14.0, med_label(opt.per_player_label.as_str(), 125.0, 14.0)));
            layers.push(place(725.0, 134.0, 50.0, 14.0, med_label(opt.per_player_text.as_str(), 50.0, 14.0)));
            layers.push(place(600.0, 152.0, 175.0, 14.0, med_label(opt.wonders_label.as_str(), 175.0, 14.0)));
            let wonders = horiz_slider(SliderField::Wonders);
            layers.push(place(600.0, 166.0, 125.0, 20.0, wonders));
            layers.push(place(725.0, 166.0, 50.0, 14.0, med_label(opt.wonders_text.as_str(), 50.0, 14.0)));

            // 5 option checkboxes (`0x166..0x169, 0x17c`: x=600, each 5 below the one before: y=190 + k*24, w=175,
            // h=20; the labels above are the font's 14 high, each at the one before's bottom + 1, as `make_game_page`)
            for (k, rule) in Rule::ALL.into_iter().enumerate() {
                let y = 190.0 + k as f32 * 24.0;
                let caption = opt.check_labels[k].as_str();
                let rect = Rectangle { x: 0.0, y: 0.0, width: 175.0 * sx, height: 20.0 * sy };
                let bg_row = container(
                    row![
                        container(checkbox_icon(self.checked(Check::Rule(rule))))
                            .width(Length::Fixed(20.0 * sx))
                            .height(Length::Fixed(20.0 * sy)),
                        Space::new().width(Length::Fill).height(Length::Fill),
                    ]
                    .width(Length::Fill)
                    .height(Length::Fill),
                )
                .width(Length::Fill)
                .height(Length::Fill)
                .style(move |_| container::Style {
                    background: Some(Background::Color(dark_bg)),
                    border: Border::default(),
                    ..container::Style::default()
                });
                let el: Element<'a, Message, R> = if let Some(placed) =
                    text_layout.toggle(caption, rect, med_font, 0.0, ToggleBox::column(sx), gold)
                {
                    Stack::with_children(vec![bg_row.into(), placed.width(Length::Fill).height(Length::Fill).into()])
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .into()
                } else {
                    bg_row.into()
                };
                let el = check("esub_players_option_check", Check::Rule(rule), el);
                layers.push(place(600.0, y, 175.0, 20.0, el));
            }
            return;
        }

        // Left column shared by Page 1, Page 2, and AI Settings (`editor_players.rs:634, 662-671`)
        layers.push(place(5.0, 25.0, 125.0, 16.0, dark_hdr(self.snapshot.max_players_label.as_str(), 125.0, 16.0)));
        layers.push(place(5.0, 47.0, 124.0, 19.0, dark_combo("esub_players_max_combo", Combo::MaxPlayers, 124.0)));
        layers.push(place(5.0, 74.0, 100.0, 16.0, dark_hdr(self.snapshot.all_players_label.as_str(), 100.0, 16.0)));
        layers.push(place(
            5.0,
            91.0,
            100.0,
            25.0,
            bevel_btn(
                "esub_players_set_all",
                self.snapshot.set_all_players_label.as_str(),
                100.0,
                25.0,
                false,
                Some(Message::SetAllPlayers),
            ),
        ));

        match page {
            PlayerPage::Resources => {
                // Resources header & 5 columns (`editor_players.rs:633, 637`: x=145, w=290; cols x=145+c*55, w=55, y=50)
                layers.push(place(
                    145.0,
                    25.0,
                    290.0,
                    16.0,
                    dark_hdr(self.snapshot.resources_label.as_str(), 290.0, 16.0),
                ));
                for c in 0..5 {
                    layers.push(place(
                        145.0 + c as f32 * 55.0,
                        50.0,
                        55.0,
                        16.0,
                        dark_hdr(self.snapshot.resource_col_labels[c].as_str(), 55.0, 16.0),
                    ));
                    layers.push(place(
                        145.0 + c as f32 * 55.0,
                        74.0,
                        55.0,
                        24.0,
                        dark_cell(Cell::Resource(PlayerResource { row: 0, column: c }), 55.0, 24.0),
                    ));
                }

                // Start Epoch / End Epoch headers & All Players combos
                layers.push(place(
                    440.0,
                    50.0,
                    175.0,
                    16.0,
                    dark_hdr(self.snapshot.start_epoch_label.as_str(), 175.0, 16.0),
                ));
                layers.push(place(
                    620.0,
                    50.0,
                    175.0,
                    16.0,
                    dark_hdr(self.snapshot.end_epoch_label.as_str(), 175.0, 16.0),
                ));
                layers.push(place(
                    440.0,
                    74.0,
                    174.0,
                    19.0,
                    dark_combo("esub_players_start_epoch", Combo::Epoch(EpochField { row: 0, start: true }), 174.0),
                ));
                layers.push(place(
                    620.0,
                    74.0,
                    174.0,
                    19.0,
                    dark_combo("esub_players_end_epoch", Combo::Epoch(EpochField { row: 0, start: false }), 174.0),
                ));
            }
            PlayerPage::Players => {
                // Page 2 headers (`editor_players.rs:643-648`): Player, Civilization, CPU/Only, Shared/LOS
                layers.push(place(
                    145.0,
                    50.0,
                    175.0,
                    16.0,
                    ProbeWrap::new(
                        "esub_players_page2_body",
                        self.snapshot.page2_player_label.as_str(),
                        dark_hdr(self.snapshot.page2_player_label.as_str(), 175.0, 16.0),
                    )
                    .into(),
                ));
                layers.push(place(
                    325.0,
                    50.0,
                    175.0,
                    16.0,
                    dark_hdr(self.snapshot.page2_civ_label.as_str(), 175.0, 16.0),
                ));
                for (k, (x, y)) in [(505.0, 25.0), (505.0, 50.0), (560.0, 25.0), (560.0, 50.0)].into_iter().enumerate()
                {
                    layers.push(place(
                        x,
                        y,
                        48.0,
                        16.0,
                        dark_hdr(self.snapshot.page2_los_labels[k].as_str(), 48.0, 16.0),
                    ));
                }
                // Row 0 (`All Players`) civilization combo
                layers.push(place(
                    325.0,
                    74.0,
                    174.0,
                    19.0,
                    dark_combo("esub_players_civ", Combo::Civilization { row: 0 }, 174.0),
                ));
            }
            PlayerPage::Ai => {
                // AI Settings headers (`editor_players.rs:650-661`)
                for k in 0..9 {
                    let (x, y, w) = if k == 8 {
                        (570.0, 50.0, 175.0)
                    } else {
                        (158.0 + 50.0 * k as f32, if k % 2 == 0 { 50.0 } else { 25.0 }, 75.0)
                    };
                    let hdr_el: Element<'a, Message, R> = if k == 4 {
                        // Build/Repair uses `gU531930` (Tahoma 10)
                        let rect = Rectangle { x: 0.0, y: 0.0, width: w * sx, height: 16.0 * sy };
                        let inner: Element<'a, Message, R> = if let Some(placed) = text_layout.label(
                            self.snapshot.ai_headers[k].as_str(),
                            rect,
                            small_font,
                            0.0,
                            Align::Center,
                            false,
                            gold,
                        ) {
                            placed.width(Length::Fill).height(Length::Fill).into()
                        } else {
                            text(self.snapshot.ai_headers[k].as_str()).font(font).size(text_sz).color(gold).into()
                        };
                        container(inner)
                            .width(Length::Fill)
                            .height(Length::Fill)
                            .align_x(alignment::Horizontal::Center)
                            .align_y(alignment::Vertical::Center)
                            .style(move |_| container::Style {
                                background: Some(Background::Color(dark_bg)),
                                border: Border::default(),
                                ..container::Style::default()
                            })
                            .into()
                    } else {
                        dark_hdr(self.snapshot.ai_headers[k].as_str(), w, 16.0)
                    };
                    let wrapped = if k == 0 {
                        ProbeWrap::new("esub_players_ai_body", self.snapshot.ai_headers[0].as_str(), hdr_el).into()
                    } else {
                        hdr_el
                    };
                    layers.push(place(x, y, w, 16.0, wrapped));
                }
                // Row 0 (`All Players`): 8 checkboxes + slider + value label
                for k in 0..8 {
                    let el = check_icon("esub_players_ai_check", Check::ai(0, k));
                    layers.push(place(182.0 + 50.0 * k as f32, 74.0, 20.0, 20.0, el));
                }
                let citizens = SliderField::Citizens { row: 0 };
                layers.push(place(570.0, 74.0, 116.0, 20.0, horiz_slider(citizens)));
                layers.push(place(691.0, 74.0, 50.0, 20.0, percent(self.slider(citizens).value)));
            }
            PlayerPage::Tech | PlayerPage::Options => unreachable!(),
        }

        // Live visible player rows (`editor_players.rs:675, 859, 895`, `y = 130 + r * 26`)
        for (r, row_data) in self.snapshot.player_rows.iter().enumerate() {
            let y = 130.0 + r as f32 * 26.0;
            let row = row_data.row;
            layers.push(place(5.0, y, 100.0, 24.0, dark_label(row_data.title.as_str(), 100.0, 24.0)));
            let [cr, cg, cb] = row_data.color_rgb;
            let swatch = Color::from_rgb8(cr, cg, cb);
            let swatch_inner = container(Space::new().width(Length::Fill).height(Length::Fill))
                .width(Length::Fill)
                .height(Length::Fill)
                .style(move |_| container::Style {
                    background: Some(Background::Color(swatch)),
                    border: Border::default(),
                    ..container::Style::default()
                })
                .into();
            // `EEUIBColor`: a left click the next colour, a right click the previous (on the release)
            let swatch = mouse_area(ProbeWrap::new(
                "esub_players_color",
                row_data.title.clone(),
                theme::bevel_frame(swatch_inner, 3.0, false),
            ))
            .on_release(Message::CycleColor { row, back: false })
            .on_right_release(Message::CycleColor { row, back: true });
            layers.push(place(110.0, y, 25.0, 25.0, swatch.into()));

            match page {
                PlayerPage::Resources => {
                    for column in 0..CAPPED_RESOURCES {
                        let cell = dark_cell(Cell::Resource(PlayerResource { row, column }), 55.0, 24.0);
                        layers.push(place(145.0 + column as f32 * 55.0, y, 55.0, 24.0, cell));
                    }
                    let start = Combo::Epoch(EpochField { row, start: true });
                    layers.push(place(440.0, y, 174.0, 19.0, dark_combo("esub_players_start_epoch", start, 174.0)));
                    let end = Combo::Epoch(EpochField { row, start: false });
                    layers.push(place(620.0, y, 174.0, 19.0, dark_combo("esub_players_end_epoch", end, 174.0)));
                }
                PlayerPage::Players => {
                    layers.push(place(145.0, y, 175.0, 20.0, dark_cell(Cell::Name { row }, 175.0, 20.0)));
                    let civ = dark_combo("esub_players_civ", Combo::Civilization { row }, 174.0);
                    layers.push(place(325.0, y, 174.0, 19.0, civ));
                    for (x, key, box_) in [
                        (519.0, "esub_players_cpu_only", Check::cpu_only(row)),
                        (574.0, "esub_players_shared_los", Check::shared_los(row)),
                    ] {
                        if self.snapshot.checks.contains_key(&box_) {
                            layers.push(place(x, y, 20.0, 20.0, check_icon(key, box_)));
                        }
                    }
                    let engine = Combo::Engine { row };
                    if self.snapshot.combos.contains_key(&engine) {
                        let engine = dark_combo("esub_players_engine", engine, 174.0);
                        layers.push(place(605.0, y, 174.0, 19.0, engine));
                    }
                }
                PlayerPage::Ai => {
                    if self.snapshot.checks.contains_key(&Check::ai(row, 0)) {
                        for k in 0..EE_SCREENS_SEPL_AI_COUNT {
                            let el = check_icon("esub_players_ai_check", Check::ai(row, k));
                            layers.push(place(182.0 + 50.0 * k as f32, y, 20.0, 20.0, el));
                        }
                        let citizens = SliderField::Citizens { row };
                        layers.push(place(570.0, y, 116.0, 20.0, horiz_slider(citizens)));
                        layers.push(place(691.0, y, 50.0, 20.0, percent(self.slider(citizens).value)));
                    }
                }
                PlayerPage::Tech | PlayerPage::Options => unreachable!(),
            }
        }
    }

    /// Renders the Instructions full-view tab (`editor/editor_instructions.rs:146-210`).
    fn push_instructions_full_view<'a, R: UiRenderer + 'static>(
        &'a self,
        layers: &mut Vec<Element<'a, Message, R>>,
        sx: f32,
        sy: f32,
    ) {
        let place = |x: f32, y: f32, w: f32, h: f32, el: Element<'a, Message, R>| -> Element<'a, Message, R> {
            place_rect(Rectangle { x: x * sx, y: y * sy, width: w * sx, height: h * sy }, el)
        };
        let font = theme::sans(iced_core::font::Weight::Normal);
        let text_sz = (11.5 * sy).clamp(9.0, 16.0);
        let arrow = &self.assets.chrome.controls.combo.arrow;
        let gold = Color::from_rgb8(255, 248, 32);
        let dark_bg = Color::from_rgba(0.0, 0.0, 0.0, 0.40);
        let text_layout = TextLayout {
            fonts: &self.fonts,
            window_height: sy * theme::DESIGN.height,
            designed_height: theme::DESIGN.height,
        };
        let large_font = ControlFont::global(FONT_U531938);

        let dark_hdr = |caption: &'a str, w: f32, h: f32| -> Element<'a, Message, R> {
            let rect = Rectangle { x: 0.0, y: 0.0, width: w * sx, height: h * sy };
            let inner: Element<'a, Message, R> =
                if let Some(placed) = text_layout.label(caption, rect, large_font, 0.0, Align::Center, false, gold) {
                    placed.width(Length::Fill).height(Length::Fill).into()
                } else {
                    text(caption).font(font).size(text_sz).color(gold).into()
                };
            container(inner)
                .width(Length::Fill)
                .height(Length::Fill)
                .align_x(alignment::Horizontal::Center)
                .align_y(alignment::Vertical::Center)
                .style(move |_| container::Style {
                    background: Some(Background::Color(dark_bg)),
                    border: Border::default(),
                    ..container::Style::default()
                })
                .into()
        };

        let dark_combo = |key: &'static str, combo: Combo, w: f32| -> Element<'a, Message, R> {
            let value = self.combo(combo);
            let box_w = (w * sx - 19.0 * sx - 4.0).max(1.0);
            let box_h = (19.0 * sy - 4.0).max(1.0);
            let rect = Rectangle { x: 0.0, y: 0.0, width: box_w, height: box_h };
            let inner_text: Element<'a, Message, R> =
                if let Some(placed) = text_layout.label(value, rect, large_font, 0.0, Align::Left, false, gold) {
                    placed.width(Length::Fill).height(Length::Fill).into()
                } else {
                    text(value).font(font).size(text_sz).color(gold).into()
                };
            let shown = closed_combo(inner_text, dark_bg, arrow, (sx, sy));
            combo_button(key, combo, value, shown)
        };

        // an edit box: its text laid out as the toolkit's (a text box's lines wrapped, the file name's one line)
        // under the input that takes the typing; Enter runs the box's own Enter
        let dark_box = |field: TextField,
                        value: &'a str,
                        visible: &'a str,
                        w: f32,
                        h: f32,
                        lines: bool|
         -> Element<'a, Message, R> {
            let inner_w = (w * sx - 4.0).max(1.0);
            let inner_h = (h * sy - 4.0).max(1.0);
            let inner_text: Element<'a, Message, R> = if visible.is_empty() {
                Space::new().width(Length::Fill).height(Length::Fill).into()
            } else {
                let rect = Rectangle { x: 0.0, y: 0.0, width: inner_w, height: inner_h };
                let placed = if lines {
                    text_layout.multi_line(visible, rect, large_font, 0.0, gold)
                } else {
                    text_layout.label(visible, rect, large_font, 0.0, Align::Left, false, gold)
                };
                if let Some(placed) = placed {
                    placed.width(Length::Fill).height(Length::Fill).into()
                } else {
                    text(visible).font(font).size(text_sz).color(gold).into()
                }
            };
            let inner = container(inner_text)
                .width(Length::Fill)
                .height(Length::Fill)
                .style(move |_| container::Style {
                    background: Some(Background::Color(dark_bg)),
                    border: Border::default(),
                    ..container::Style::default()
                })
                .into();
            let shown = theme::bevel_frame(inner, 2.0, true);
            if let Some(i) = TEXT_BOXES.iter().position(|&shown| shown == field) {
                self.instruction_input(i, value, shown)
            } else {
                edit_box(shown, field, value, text_sz, h * sy)
            }
        };

        let instr_btn = |key: &'static str, caption: &'a str, msg: Message| -> Element<'a, Message, R> {
            let rect =
                Rectangle { x: 0.0, y: 0.0, width: (150.0 * sx - 4.0).max(1.0), height: (20.0 * sy - 4.0).max(1.0) };
            let inner: Element<'a, Message, R> =
                if let Some(placed) = text_layout.button(caption, rect, large_font, 0.0, gold) {
                    placed.width(Length::Fill).height(Length::Fill).into()
                } else {
                    container(text(caption).font(font).size(text_sz).color(gold))
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .align_x(alignment::Horizontal::Center)
                        .align_y(alignment::Vertical::Center)
                        .into()
                };
            let b = button(inner)
                .padding(0)
                .width(Length::Fill)
                .height(Length::Fill)
                .style(move |_, _| button::Style {
                    background: Some(Background::Color(dark_bg)),
                    text_color: gold,
                    border: Border::default(),
                    ..button::Style::default()
                })
                .on_press(msg);
            theme::bevel_frame(ProbeWrap::new(key, caption.to_string(), b).into(), 2.0, false)
        };

        let labels = &self.snapshot.instruction_labels;
        // 3 file labels & file combos (`editor_instructions.rs:147-149, 165-183`)
        layers.push(place(20.0, 2.0, 150.0, 16.0, dark_hdr(&labels.map, 150.0, 16.0)));
        layers.push(place(437.0, 2.0, 150.0, 16.0, dark_hdr(&labels.movie, 150.0, 16.0)));
        layers.push(place(854.0, 2.0, 150.0, 16.0, dark_hdr(&labels.sound, 150.0, 16.0)));
        layers.push(place(
            20.0,
            22.0,
            150.0,
            19.0,
            dark_combo("esub_instr_map_files", Combo::Media(MediaFile::Map), 150.0),
        ));
        layers.push(place(
            437.0,
            22.0,
            150.0,
            19.0,
            dark_combo("esub_instr_movie_files", Combo::Media(MediaFile::Movie), 150.0),
        ));
        layers.push(place(
            854.0,
            22.0,
            150.0,
            19.0,
            dark_combo("esub_instr_sound_files", Combo::Media(MediaFile::Sound), 150.0),
        ));

        // Scenario Instructions, Hints, History (`editor_instructions.rs:150-164`; edit boxes reserve 19px on right for scrollbar -> 965px)
        layers.push(place(20.0, 62.0, 984.0, 16.0, dark_hdr(&labels.texts[0], 984.0, 16.0)));
        layers.push(place(20.0, 202.0, 984.0, 16.0, dark_hdr(&labels.texts[1], 984.0, 16.0)));
        layers.push(place(20.0, 342.0, 984.0, 16.0, dark_hdr(&labels.texts[2], 984.0, 16.0)));
        let keys = ["esub_instr_text", "esub_instr_hints", "esub_instr_history"];
        for (i, text_field) in TEXT_BOXES.into_iter().enumerate() {
            let value = self.cell(Cell::Text(text_field));
            let window = self.instruction_windows[i].as_ref();
            let visible = window.map_or(value, |w| w.text.as_str());
            let field = dark_box(text_field, value, visible, 965.0, 120.0, true);
            let field = ProbeWrap::new(keys[i], value, field).into();
            let scrolled = move |call| Message::InstructionScroll(text_field, call);
            let field = scroll::with_wheel(field, scrolled);
            if let Some(window) = window {
                let art = scroll::BarArt {
                    up: &self.assets.chrome.scroll_up_normal,
                    thumb: &self.assets.chrome.scroll_thumb,
                    down: &self.assets.chrome.scroll_down,
                };
                let r = window.bar;
                let (w, h) = (r.width() + 1.0, r.height() + 1.0);
                let bar = scroll::view_bar(art, Some(&window.scroll), (w * sx, h * sy), r.top, (sx, sy), scrolled);
                layers.push(place(r.left, r.top, w, h, bar));
            } else {
                // Keep the input at the same widget-tree index when a bar appears or disappears.
                layers.push(Space::new().into());
            }
            layers.push(place(20.0, instructions::TOPS[i], 965.0, 120.0, field));
        }

        // Import & Export buttons (`editor_instructions.rs:185-200`)
        layers.push(place(
            20.0,
            494.0,
            150.0,
            20.0,
            instr_btn("esub_instr_import", labels.import.as_str(), Message::ImportText),
        ));
        layers.push(place(
            20.0,
            516.0,
            150.0,
            20.0,
            instr_btn("esub_instr_export", labels.export.as_str(), Message::ExportText),
        ));

        // Localization Text File Name label & edit box (`editor_instructions.rs:201-208`)
        layers.push(place(200.0, 494.0, 400.0, 20.0, dark_hdr(&labels.localization, 400.0, 20.0)));
        let file_name = self.cell(Cell::Text(TextField::Localization));
        let shown = dark_box(TextField::Localization, file_name, file_name, 400.0, 20.0, false);
        let file_name = ProbeWrap::new("esub_instr_localization", file_name, shown).into();
        layers.push(place(200.0, 516.0, 400.0, 20.0, file_name));
    }

    /// Renders the Tech view at the toolkit's exact absolute positions and styling (`editor/editor_players.rs:691-733`):
    /// - `page_label` headers (`0x145` Player, `0x146` Unit Types, `0x147` Enable, `0x148` Disable) using the
    ///   screen's `gSeplScreenFont` (`gU531938` = Tahoma 14) in yellow on `YELLOW_BG` (`0.40`)
    /// - 4 unit-type radio buttons (`0x14a..=0x14d`) at `x=5, y=220..`, `140x24` (+2px gap)
    /// - `Display Epochs` checkbox (`0x15e`) at `(5, 370, 150x20)` in `EE_SCREENS_SEPL_FONT_538`
    /// - 2 tech lists (`0x154`, `0x155`) at `(245, 74, 250x450)` and `(545, 74, 250x450)` with sunken 2px bevel
    /// - 4 beveled select/arrow buttons (`0x156..=0x159`) at `x=500, y=[240, 271, 302, 333]`, `40x25`
    fn push_tech_full_view<'a, R: UiRenderer + 'static>(
        &'a self,
        layers: &mut Vec<Element<'a, Message, R>>,
        sx: f32,
        sy: f32,
    ) {
        let place = |x: f32, y: f32, w: f32, h: f32, el: Element<'a, Message, R>| -> Element<'a, Message, R> {
            place_rect(Rectangle { x: x * sx, y: y * sy, width: w * sx, height: h * sy }, el)
        };
        let font = theme::sans(iced_core::font::Weight::Normal);
        let text_sz = (11.5 * sy).clamp(9.0, 16.0);
        let gold = Color::from_rgb8(255, 248, 32);
        let dark_bg = Color::from_rgba(0.0, 0.0, 0.0, 0.40);
        let sel_blue = Color::from_rgb8(0, 0, 255);
        let text_layout = TextLayout {
            fonts: &self.fonts,
            window_height: sy * theme::DESIGN.height,
            designed_height: theme::DESIGN.height,
        };
        // `editor_players.rs:691-733` + `editor_sefmx.rs`: the Tech page's `gSeplScreenFont = gU531938` (Arial 14)
        let large_font = ControlFont::global(FONT_U531938);

        let make_hdr = |label: &'a str, w: f32, h: f32, centered: bool| -> Element<'a, Message, R> {
            let rect = Rectangle { x: 0.0, y: 0.0, width: w * sx, height: h * sy };
            let align = if centered { Align::Center } else { Align::Left };
            let inner: Element<'a, Message, R> =
                if let Some(placed) = text_layout.label(label, rect, large_font, 0.0, align, false, gold) {
                    placed.width(Length::Fill).height(Length::Fill).into()
                } else {
                    container(text(label).font(font).size(text_sz).color(gold))
                        .padding([0.0, 2.0 * sx])
                        .align_y(alignment::Vertical::Center)
                        .into()
                };
            let mut c = container(inner).width(Length::Fill).height(Length::Fill).style(move |_| container::Style {
                background: Some(Background::Color(dark_bg)),
                border: Border::default(),
                ..container::Style::default()
            });
            if centered {
                c = c.align_x(alignment::Horizontal::Center);
            }
            c.into()
        };

        // Top 5 Players sub-tab buttons (`editor_players.rs:678-688`, tab 3 "Tech Tree" sunken)
        for (i, tab) in PlayerPage::ALL.into_iter().enumerate() {
            let caption = self.snapshot.players_tab_labels[i].as_str();
            let inner_rect =
                Rectangle { x: 0.0, y: 0.0, width: (150.0 * sx - 6.0).max(1.0), height: (25.0 * sy - 6.0).max(1.0) };
            let label_el: Element<'a, Message, R> =
                if let Some(placed) = text_layout.button(caption, inner_rect, large_font, 0.0, Color::WHITE) {
                    placed.width(Length::Fill).height(Length::Fill).into()
                } else {
                    container(text(caption).font(font).size(text_sz).color(Color::WHITE))
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .align_x(alignment::Horizontal::Center)
                        .align_y(alignment::Vertical::Center)
                        .into()
                };
            let b = button(label_el)
                .padding(0)
                .width(Length::Fill)
                .height(Length::Fill)
                .style(|_, status| {
                    let bg = match status {
                        button::Status::Pressed => Color::from_rgba(0.12, 0.12, 0.12, 0.95),
                        _ => Color::BLACK,
                    };
                    button::Style {
                        background: Some(Background::Color(bg)),
                        text_color: Color::WHITE,
                        border: Border::default(),
                        ..button::Style::default()
                    }
                })
                .on_press(Message::SelectPlayersPage(tab));
            layers.push(place(
                i as f32 * 150.0,
                0.0,
                150.0,
                25.0,
                theme::bevel_frame(
                    ProbeWrap::new(page_key(tab), caption.to_string(), b).into(),
                    3.0,
                    tab == PlayerPage::Tech,
                ),
            ));
        }

        // Player label (`0x145`, x=5, y=50, w=140) & Player combo (`0x149`, x=5, y=74, 140x19)
        layers.push(place(
            5.0,
            50.0,
            140.0,
            16.0,
            ProbeWrap::new(
                "esub_tech_player_label",
                self.snapshot.tech_player_label.as_str(),
                make_hdr(self.snapshot.tech_player_label.as_str(), 140.0, 16.0, false),
            )
            .into(),
        ));
        let active_player_name = self.combo(Combo::Player);
        let p_rect = Rectangle {
            x: 0.0,
            y: 0.0,
            width: (140.0 * sx - 20.0 * sx - 4.0).max(1.0),
            height: (19.0 * sy - 4.0).max(1.0),
        };
        let p_lbl: Element<'a, Message, R> = if let Some(placed) =
            text_layout.label(active_player_name, p_rect, large_font, 0.0, Align::Left, false, gold)
        {
            placed.width(Length::Fill).height(Length::Fill).into()
        } else {
            text(active_player_name).font(font).size(text_sz).color(gold).into()
        };
        let arrow = &self.assets.chrome.controls.combo.arrow;
        let p_combo = closed_combo(p_lbl, dark_bg, arrow, (sx, sy));
        let p_combo = combo_button("esub_tech_player_combo", Combo::Player, active_player_name, p_combo);
        layers.push(place(5.0, 74.0, 140.0, 19.0, p_combo));
        layers.push(place(
            5.0,
            200.0,
            140.0,
            16.0,
            make_hdr(self.snapshot.tech_unit_types_label.as_str(), 140.0, 16.0, false),
        ));

        // Four technology filters at x=5, y=220 + i*25.
        let type_keys = ["esub_tech_type_0", "esub_tech_type_1", "esub_tech_type_2", "esub_tech_type_3"];
        let radio_label_rect = Rectangle { x: 0.0, y: 0.0, width: (120.0 * sx).max(1.0), height: 24.0 * sy };
        for (i, (key, filter)) in type_keys.into_iter().zip(TechFilter::ALL).enumerate() {
            let y = 220.0 + i as f32 * 25.0;
            let active = self.snapshot.tech.filter == filter;
            let radio_icon = if active {
                &self.assets.chrome.controls.radio.checked
            } else {
                &self.assets.chrome.controls.radio.unchecked
            };
            let caption = self.snapshot.tech_type_labels[i].as_str();
            let lbl_el: Element<'a, Message, R> = if let Some(placed) =
                text_layout.label(caption, radio_label_rect, large_font, 0.0, Align::Left, false, gold)
            {
                placed.width(Length::Fill).height(Length::Fill).into()
            } else {
                text(caption).font(font).size(text_sz).color(gold).into()
            };
            let radio_row = row![
                container(
                    image::Image::new(radio_icon.clone())
                        .width(Length::Fixed(20.0 * sx))
                        .height(Length::Fixed(20.0 * sy))
                        .content_fit(ContentFit::Fill),
                )
                .padding(iced_core::Padding { top: 1.0 * sy, right: 0.0, bottom: 0.0, left: 0.0 })
                .height(Length::Fill)
                .align_y(alignment::Vertical::Top),
                container(lbl_el).width(Length::Fill).height(Length::Fill).align_y(alignment::Vertical::Center).style(
                    move |_| container::Style {
                        background: Some(Background::Color(dark_bg)),
                        border: Border::default(),
                        ..container::Style::default()
                    },
                ),
            ]
            .spacing(0.0)
            .align_y(alignment::Vertical::Center);
            let radio_btn = button(radio_row)
                .padding(0)
                .width(Length::Fill)
                .height(Length::Fill)
                .style(|_, _| button::Style {
                    background: None,
                    text_color: Color::from_rgb8(255, 248, 32),
                    border: Border::default(),
                    ..button::Style::default()
                })
                .on_press(Message::SelectTechType(filter));
            layers.push(place(5.0, y, 140.0, 24.0, ProbeWrap::new(key, caption, radio_btn).into()));
        }

        // Display Epochs checkbox (`0x15e`, x=5, y=370, w=150; `EE_SCREENS_SEPL_FONT_538` + `YELLOW_BG`)
        let chk_icon = if self.snapshot.tech.display_epochs {
            &self.assets.chrome.controls.checkbox.checked
        } else {
            &self.assets.chrome.controls.checkbox.unchecked
        };
        let chk_rect = Rectangle { x: 0.0, y: 0.0, width: (130.0 * sx).max(1.0), height: 20.0 * sy };
        let chk_lbl: Element<'a, Message, R> = if let Some(placed) = text_layout.label(
            self.snapshot.tech_display_epochs_label.as_str(),
            chk_rect,
            large_font,
            0.0,
            Align::Left,
            false,
            gold,
        ) {
            placed.width(Length::Fill).height(Length::Fill).into()
        } else {
            text(self.snapshot.tech_display_epochs_label.as_str()).font(font).size(text_sz).color(gold).into()
        };
        let chk_row = row![
            image::Image::new(chk_icon.clone())
                .width(Length::Fixed(20.0 * sx))
                .height(Length::Fixed(20.0 * sy))
                .content_fit(ContentFit::Fill),
            chk_lbl,
        ]
        .spacing(0.0)
        .align_y(alignment::Vertical::Center);
        let chk_btn = button(chk_row)
            .width(Length::Fill)
            .height(Length::Fill)
            .padding(0)
            .style(move |_, _| button::Style {
                background: Some(Background::Color(dark_bg)),
                text_color: gold,
                border: Border::default(),
                ..button::Style::default()
            })
            .on_press(Message::ToggleDisplayEpochs);
        layers.push(place(
            5.0,
            370.0,
            150.0,
            20.0,
            ProbeWrap::new("esub_tech_display_epochs", self.snapshot.tech_display_epochs_label.as_str(), chk_btn)
                .into(),
        ));

        // Enable / Disable Technologies headers (`0x147` at x=245, `0x148` at x=545; y=50, 250x16)
        layers.push(place(
            245.0,
            50.0,
            250.0,
            16.0,
            make_hdr(self.snapshot.tech_enable_label.as_str(), 250.0, 16.0, true),
        ));
        layers.push(place(
            545.0,
            50.0,
            250.0,
            16.0,
            make_hdr(self.snapshot.tech_disable_label.as_str(), 250.0, 16.0, true),
        ));

        let row_h = (17.0 * sy).max(12.0);
        let tech_list_font = self.fonts.get(super::toolkit_text::Face::Sans, 14, false);
        let tech_list_box = |side: Side, title: &'a str, probe_key: &'static str| -> Element<'a, Message, R> {
            let mut rows = column![].spacing(0.0).width(Length::Fill);
            // the toolkit list's window (its display line on): the scroll bar's
            let list = &self.snapshot.tech.lists[side as usize];
            let scroll = tech_scroll::window(list, side);
            let window = scroll.window(list.labels.len());
            for (idx, item) in list.labels.iter().enumerate().skip(window.start).take(window.len()) {
                let is_sel = list.selected == Some(idx);
                let marked = self.snapshot.tech_marks[side as usize].contains(&(idx - window.start));
                let item_lbl: Element<'a, Message, R> = if let Some(ref tf) = tech_list_font {
                    let mut glyphs = Vec::new();
                    let top = ((row_h - tf.line_height() as f32) * 0.5).floor().max(0.0);
                    let baseline = top + tf.ascent() as f32;
                    tf.place(item.as_str(), 0.0, baseline, &mut glyphs);
                    tf.text(glyphs, gold).width(Length::Fill).height(Length::Fixed(row_h)).into()
                } else {
                    container(text(item.as_str()).font(font).size(text_sz).color(gold))
                        .width(Length::Fill)
                        .height(Length::Fixed(row_h))
                        .align_y(alignment::Vertical::Center)
                        .padding([0.0, 2.0 * sx])
                        .into()
                };
                let row_btn = button(item_lbl)
                    .width(Length::Fill)
                    .padding(0)
                    .on_press(Message::SelectTechnology(side, idx))
                    .style(move |_, status| {
                        let bg = if marked {
                            Color::from_rgb(0.38, 0.0, 0.0)
                        } else if is_sel {
                            sel_blue
                        } else if matches!(status, button::Status::Hovered) {
                            Color::from_rgba(0.0, 0.0, 0.75, 0.45)
                        } else {
                            Color::TRANSPARENT
                        };
                        button::Style {
                            background: Some(Background::Color(bg)),
                            text_color: gold,
                            border: Border::default(),
                            ..button::Style::default()
                        }
                    });
                rows = rows.push(row_btn);
            }
            let inner =
                container(rows.height(Length::Fill)).width(Length::Fill).height(Length::Fill).style(move |_| {
                    container::Style {
                        background: Some(Background::Color(dark_bg)),
                        border: Border::default(),
                        ..container::Style::default()
                    }
                });
            let list_bevel = theme::bevel_frame(inner.into(), 3.0, true);
            let sb_track = theme::bevel_frame(Space::new().width(Length::Fill).height(Length::Fill).into(), 3.0, true);
            let art = scroll::BarArt {
                up: &self.assets.chrome.scroll_up_normal,
                thumb: &self.assets.chrome.scroll_thumb,
                down: &self.assets.chrome.scroll_down,
            };
            let scrolled = move |call| Message::ListScroll(side, call);
            let bar = scroll::view_bar(art, Some(&scroll), (20.0, 443.0 * sy), 77.0, (sx, sy), scrolled);
            let sb = Stack::with_children(vec![
                column![
                    Space::new().width(Length::Fixed(21.0)).height(Length::Fixed(20.0 * sy)),
                    container(sb_track).width(Length::Fixed(21.0)).height(Length::Fill),
                    Space::new().width(Length::Fixed(21.0)).height(Length::Fixed(20.0 * sy)),
                ]
                .into(),
                bar,
            ])
            .width(Length::Fixed(21.0))
            .height(Length::Fill);
            let list_box = Stack::with_children(vec![
                list_bevel,
                theme::place(sb, 250.0 * sx - 21.0, 3.0, Length::Fixed(21.0), Length::Fixed(443.0 * sy)),
            ])
            .width(Length::Fill)
            .height(Length::Fill);
            ProbeWrap::new(probe_key, title.to_string(), scroll::with_wheel(list_box.into(), scrolled)).into()
        };

        // 2 tech lists (`0x154` at x=245, `0x155` at x=545; y=74, 250x450)
        layers.push(place(
            245.0,
            74.0,
            250.0,
            450.0,
            tech_list_box(Side::Enabled, self.snapshot.tech_enable_label.as_str(), "esub_tech_enabled_list"),
        ));
        layers.push(place(
            545.0,
            74.0,
            250.0,
            450.0,
            tech_list_box(Side::Disabled, self.snapshot.tech_disable_label.as_str(), "esub_tech_disabled_list"),
        ));

        // Single transfers repeat while held, all-item transfers fire on release.
        let arrow_keys = ["esub_tech_arrow_0", "esub_tech_arrow_1", "esub_tech_arrow_2", "esub_tech_arrow_3"];
        let arrow_inner_rect =
            Rectangle { x: 0.0, y: 0.0, width: (40.0 * sx - 6.0).max(1.0), height: (25.0 * sy - 6.0).max(1.0) };
        for (k, (key, y)) in arrow_keys.into_iter().zip([240.0, 271.0, 302.0, 333.0]).enumerate() {
            let arrow = TechArrow::ALL[k];
            let caption = arrow.caption();
            let pressed = self.held_arrow.is_some_and(|(held, _)| held == arrow);
            let label_el: Element<'a, Message, R> =
                if let Some(placed) = text_layout.button(caption, arrow_inner_rect, large_font, 0.0, Color::WHITE) {
                    placed.width(Length::Fill).height(Length::Fill).into()
                } else {
                    container(text(caption).font(font).size(text_sz).color(Color::WHITE))
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .align_x(alignment::Horizontal::Center)
                        .align_y(alignment::Vertical::Center)
                        .into()
                };
            let btn = button(label_el).padding(0).width(Length::Fill).height(Length::Fill).style(move |_, status| {
                let bg = match status {
                    _ if pressed => Color::from_rgba(0.12, 0.12, 0.12, 0.95),
                    button::Status::Pressed => Color::from_rgba(0.12, 0.12, 0.12, 0.95),
                    _ => Color::BLACK,
                };
                button::Style {
                    background: Some(Background::Color(bg)),
                    text_color: Color::WHITE,
                    border: Border::default(),
                    ..button::Style::default()
                }
            });
            let btn: Element<'a, Message, R> = if arrow.single() {
                mouse_area(btn)
                    .on_press(Message::HoldTechnology(arrow))
                    .on_release(Message::ReleaseTechnology(arrow))
                    .on_exit(Message::ReleaseTechnology(arrow))
                    .interaction(iced_core::mouse::Interaction::Pointer)
                    .into()
            } else {
                btn.on_press(Message::MoveTechnology(arrow)).into()
            };
            layers.push(place(
                500.0,
                y,
                40.0,
                25.0,
                ProbeWrap::new(key, caption.to_string(), theme::bevel_frame(btn, 3.0, false)).into(),
            ));
        }
    }
}

/// The toolkit's drop-down of a combo box at `at` (x, y, width at 1024 x 768; its lines and selection `combo`, its
/// list's limit `max`), at the editor's scale: from the combo box's left, right under its 19-pixel text box, as wide
/// as the control (a pixel wider than the closed box), a 2 px sunken bevel around a black list, a line every 17 px
/// from 2 px in with its text 3 px in, the selected line pure blue from its top for 16 px and as wide as the list's
/// inside less a pixel, gold text in the screen font (`gU531938`). As `UIComboBox::OpenListBox` it opens above the
/// box when it does not fit below and there is more room above, never taller than the room or the limit; a list
/// longer than that shows its first lines. Probed as `combo_popup` with the selected line; a line's click is
/// `on_select(line)`.
pub fn toolkit_dropdown<'a, M: Clone + 'a, R: UiRenderer + 'static>(
    fonts: &FontCache,
    combo: &ComboSnapshot,
    at: [f32; 3],
    max: f32,
    (sx, sy): (f32, f32),
    on_select: impl Fn(usize) -> M,
) -> Element<'a, M, R> {
    let [cx, cy, cw] = at;
    let (top, height) = dropdown_rect(cy, combo.lines.len(), max);
    let shown = ((height - 2.0 * LIST_BORDER - 2.0) / LIST_LINE_PITCH).floor().max(0.0) as usize;
    let gold = Color::from_rgb8(255, 248, 32);
    let text_layout =
        TextLayout { fonts, window_height: sy * theme::DESIGN.height, designed_height: theme::DESIGN.height };
    let font = text_layout.font(ControlFont::global(FONT_U531938), Rectangle::default(), 0.0);
    let mut layers: Vec<Element<'a, M, R>> = vec![BevelRect::new(Color::BLACK, LIST_BORDER * sy, false).into()];
    for (i, line) in combo.lines.iter().enumerate().take(shown) {
        let line_top = LIST_BORDER + i as f32 * LIST_LINE_PITCH;
        let mut item = Stack::new();
        if combo.selected == Some(i) {
            item = item.push(
                container(Space::new())
                    .width(Length::Fixed((cw - 2.0 * LIST_BORDER - 1.0) * sx))
                    .height(Length::Fixed((LIST_LINE_PITCH - 1.0) * sy))
                    .style(|_| container::Style { background: Some(LIST_SELECTION.into()), ..Default::default() }),
            );
        }
        if let Some(f) = &font {
            // `UILBString::DrawTextA`: the line at the list's inset (its border and a pixel); the item starts at the
            // border, and the placed text stands a pixel right of and below its origin (measured: the glyphs' first
            // column at x 623 and the line's top at y 152 for the list at 620, 149)
            let glyphs = super::toolkit_text::list_row(f, line, -1.0, 0);
            item = item.push(f.text(glyphs, gold).width(Length::Fill).height(Length::Fill));
        }
        let item = button(item.width(Length::Fill).height(Length::Fill))
            .on_press(on_select(i))
            .padding(0)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(|_, _| button::Style { background: None, ..button::Style::default() });
        layers.push(theme::place(
            item,
            LIST_BORDER * sx,
            line_top * sy,
            Length::Fixed((cw - 2.0 * LIST_BORDER - 1.0) * sx),
            Length::Fixed(LIST_LINE_PITCH * sy),
        ));
    }
    let list = Stack::with_children(layers).width(Length::Fixed(cw * sx)).height(Length::Fixed(height * sy));
    let selected = combo.selected.and_then(|i| combo.lines.get(i)).cloned().unwrap_or_default();
    let list = ProbeWrap::new("combo_popup", selected, list);
    theme::place(list, cx * sx, top * sy, Length::Fixed(cw * sx), Length::Fixed(height * sy))
}

/// A click anywhere outside an open drop-down: it only closes it (the toolkit's list takes that click).
pub fn dropdown_click_catcher<'a, M: Clone + 'a, R: UiRenderer + 'a>(close: M) -> Element<'a, M, R> {
    button(Space::new().width(Length::Fill).height(Length::Fill))
        .padding(0)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(|_, _| button::Style { background: None, ..button::Style::default() })
        .on_press(close)
        .into()
}

/// `content` with the pointer's moves reported in design pixels (the toolkit form's mouse location: its controls'
/// mouse-over and its help label follow the pointer as on the toolkit's screen).
pub(super) fn pointer_layer<'a, M: Clone + 'a, R: UiRenderer + 'static>(
    content: Element<'a, M, R>,
    scale: (f32, f32),
    moved: impl Fn(i32, i32) -> M + 'a,
) -> Element<'a, M, R> {
    mouse_area(content)
        .on_move(move |p| {
            let d = slider::design_point(p, scale);
            moved(d.x as i32, d.y as i32)
        })
        .into()
}

/// `shown` made a click target (a toolkit control the click goes to), probed as `key` with `label`.
fn clickable<'a, R: UiRenderer + 'a>(
    key: &'static str,
    label: &str,
    shown: Element<'a, Message, R>,
    message: Message,
) -> Element<'a, Message, R> {
    let b = button(shown)
        .padding(0)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(|_, _| button::Style { background: None, border: Border::default(), ..button::Style::default() })
        .on_press(message);
    ProbeWrap::new(key, label.to_string(), b).into()
}

fn place_rect<'a, M: 'a, R: UiRenderer + 'a>(
    rect: Rectangle,
    content: impl Into<Element<'a, M, R>>,
) -> Element<'a, M, R> {
    theme::place(content, rect.x, rect.y, Length::Fixed(rect.width), Length::Fixed(rect.height))
}

/// A closed combo box as the toolkit draws it: its text box (the box's background under the toolkit's 2-pixel sunken
/// border, cut at the corners as it draws it: [`border::ToolkitBorder`]) with the line `text` in it, then its
/// 19-pixel arrow button.
pub(super) fn closed_combo<'a, M: 'a, R: UiRenderer + 'static>(
    text: Element<'a, M, R>,
    background: Color,
    arrow: &iced_core::image::Handle,
    (sx, sy): (f32, f32),
) -> Element<'a, M, R> {
    let text_box = Stack::with_children(vec![
        border::ToolkitBorder::new(background, 2, true, (sx, sy)).into(),
        container(text).padding(2.0).width(Length::Fill).height(Length::Fill).into(),
    ])
    .width(Length::Fill)
    .height(Length::Fill);
    row![
        text_box,
        image::Image::new(arrow.clone())
            .width(Length::Fixed(19.0 * sx))
            .height(Length::Fixed(19.0 * sy))
            .content_fit(ContentFit::Fill),
    ]
    .spacing(0.0)
    .align_y(alignment::Vertical::Center)
    .into()
}

/// A closed combo box `shown` made a button: a click opens its drop-down (`UIComboBox::MouseLButtonDown`). Probed as
/// `key` with its shown line.
fn combo_button<'a, R: UiRenderer + 'a>(
    key: &'static str,
    combo: Combo,
    value: &'a str,
    shown: Element<'a, Message, R>,
) -> Element<'a, Message, R> {
    let b = button(shown)
        .padding(0)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(|_, _| button::Style { background: None, border: Border::default(), ..button::Style::default() })
        .on_press(Message::ToggleCombo(combo));
    ProbeWrap::new(key, value.to_string(), b).into()
}

/// An edit cell: the box `shown` (its text laid out the toolkit's way) under a text input that takes the typing. The
/// input draws nothing of its own, so the cell looks as the toolkit's edit box does; each change goes to the
/// toolkit's box ([`Message::EditCell`]).
fn edit_cell<'a, R: UiRenderer + 'a>(
    shown: Element<'a, Message, R>,
    cell: Cell,
    value: &'a str,
    size: f32,
) -> Element<'a, Message, R> {
    let input = text_input("", value)
        .on_input(move |text| Message::EditCell(cell, text))
        .size(size)
        .padding(0)
        .width(Length::Fill)
        .style(|_, _| text_input::Style {
            background: Color::TRANSPARENT.into(),
            border: Border::default(),
            icon: Color::TRANSPARENT,
            placeholder: Color::TRANSPARENT,
            value: Color::TRANSPARENT,
            selection: Color::TRANSPARENT,
        });
    let input = container(input).width(Length::Fill).height(Length::Fill).center_y(Length::Fill);
    Stack::with_children(vec![shown, input.into()]).width(Length::Fill).height(Length::Fill).into()
}

/// The editor's sliders' input layer (a file of its own: `editor_widgets/slider.rs`).
#[path = "editor_widgets/slider.rs"]
pub mod slider;

/// The toolkit's control border, drawn as the toolkit draws it (`editor_widgets/border.rs`).
#[path = "editor_widgets/border.rs"]
pub mod border;

/// The editor lists' scroll bars (`editor_widgets/scroll.rs`).
#[path = "editor_widgets/scroll.rs"]
pub mod scroll;
pub(crate) mod tech_scroll;

/// The editor form's help label (`editor_widgets/help.rs`).
#[path = "editor_widgets/help.rs"]
pub mod help;

/// An edit box: the box `shown` (its text laid out the toolkit's way) under a text input as high as the box
/// (`height`, logical pixels) that takes the typing. The input draws nothing of its own; each change goes to the
/// toolkit's box ([`Message::EditCell`]) and Enter to its Enter ([`Message::SubmitText`]).
fn edit_box<'a, R: UiRenderer + 'a>(
    shown: Element<'a, Message, R>,
    field: TextField,
    value: &'a str,
    size: f32,
    height: f32,
) -> Element<'a, Message, R> {
    let edit = move |text| Message::EditCell(Cell::Text(field), text);
    typing_layer(shown, value, size, height, edit, Some(Message::SubmitText(field)))
}

/// A toolkit edit box drawn by `shown` with a text input over it that takes the typing: transparent (no background,
/// text, caret or selection of its own: the box shows the toolkit's text), as high as the box (`height`, logical
/// pixels) so a click anywhere in it focuses it; each change is `on_input(text)`, Enter `on_submit`.
pub fn typing_layer<'a, M: Clone + 'a, R: UiRenderer + 'a>(
    shown: Element<'a, M, R>,
    value: &str,
    size: f32,
    height: f32,
    on_input: impl Fn(String) -> M + 'a,
    on_submit: Option<M>,
) -> Element<'a, M, R> {
    let pad = ((height - size * 1.3) * 0.5).max(0.0);
    let mut input = text_input("", value)
        .on_input(on_input)
        .size(size)
        .padding(iced_core::Padding { top: pad, bottom: pad, left: 0.0, right: 0.0 })
        .width(Length::Fill)
        .style(|_, _| text_input::Style {
            background: Color::TRANSPARENT.into(),
            border: Border::default(),
            icon: Color::TRANSPARENT,
            placeholder: Color::TRANSPARENT,
            value: Color::TRANSPARENT,
            selection: Color::TRANSPARENT,
        });
    if let Some(m) = on_submit {
        input = input.on_submit(m);
    }
    let input = container(input).width(Length::Fill).height(Length::Fill).center_y(Length::Fill);
    Stack::with_children(vec![shown, input.into()]).width(Length::Fill).height(Length::Fill).into()
}

#[cfg(test)]
#[path = "editor_subscreens_tests.rs"]
mod tests;

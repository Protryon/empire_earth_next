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

mod instructions_page;
mod kinds;
mod players;
mod snapshot;
mod tech_page;
mod widgets;

use ee_base::string_ids;
use std::collections::BTreeMap;

use ee_iced::{BevelRect, Element, ProbeWrap, UiRenderer};
use iced_core::{alignment, Background, Border, Color, ContentFit, Length, Rectangle, Size};
use iced_widget::{button, container, image, mouse_area, row, text, text_input, Space, Stack};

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

use kinds::page_key;
pub use kinds::{is_subscreen_tab, Cell, Check, Combo, Subscreen, TechPage, TEXT_BOXES};
pub use snapshot::{
    ComboSnapshot, DiplomacyCell, GameOptionsPageSnapshot, InstructionLabels, PlayerRowSnapshot, Snapshot,
};
use widgets::{clickable, combo_button, edit_box, edit_cell, place_rect};
pub(super) use widgets::{closed_combo, pointer_layer};
pub use widgets::{dropdown_click_catcher, toolkit_dropdown, typing_layer};

mod instructions;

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

#[cfg(test)]
#[path = "editor_subscreens_tests.rs"]
mod tests;

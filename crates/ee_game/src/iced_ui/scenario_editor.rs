//! The Scenario Editor main shell (`EEUIFScenarioEditor`, `editor_form.rs` / `scenario_editor.rs`) in iced:
//!
//! - Top tab bar (`Map`, `Terrain`, `Elevation`, `Players`, `Units`, `Triggers`, `Areas`, `Instructions`, `Groups`,
//!   `Tech`) and toolbar (home camera, quick load and save, `Load`, `Save`, `Test`, `Menu`, `Hide UI`).
//! - Docked left tool sidebar powered by [`ee_iced`] editor widgets (`PaletteList`, `PropertyGrid`, `TreeView`)
//!   for Terrain painting, Elevation sculpting, Unit/Object placement, Triggers/Areas hierarchy, and Map/Player/Instruction
//!   properties.
//! - Bottom status/help strip and bottom-right minimap frame.
//! - **Transparent 3D center-viewport pass-through**: [`ScenarioEditorScreen::hit_rects`] reports only the logical
//!   rectangles occupied by visible editor chrome so `iced_ui::offer()` forwards all center-viewport mouse clicks, drags,
//!   and wheel events straight through to the 3D terrain/object canvas.
//!
//! The shell reads snapshots from [`ScenarioEditorHost`] and submits actions through the editor bridge.

mod chrome;
mod kinds;
pub(crate) mod map;
mod mods;
mod snapshot;
mod tabs;
pub(crate) mod terrain_scroll;
mod update;

use crate::editor::editor_events::QuickFile;
use crate::editor::editor_form::MINIMAP_SIZE;
use crate::editor::editor_groups::EditorPage;
use ee_base::string_ids;
use ee_iced::{
    toggle_tree_node, EditorWidgetSkin, Element, FlatButton, FlatButtonSkin, HudMinimap, PaletteItem, ProbeWrap,
    PropertyChange, PropertyGrid, PropertyRow, PropertyValue, Rgba, TreeNode, TreeView, UiRenderer,
};
use iced_core::{alignment, Background, Border, Color, ContentFit, Length, Point, Rectangle, Size};
use iced_widget::{button, column, container, image, row, text, Space, Stack};

use super::editor_subscreens::scroll::{self as list_scroll, BarArt, ListScroll, ListScrollCall};
use super::editor_subscreens::{self, help::HelpPopup, slider::EditorSliderInput, ComboSnapshot};
use super::hud::{is_point_in_rects, MinimapSnapshot};
use super::theme::{self, DESIGN};
use super::toolkit_text::{Align, ControlFont, FontCache, TextLayout, ToggleBox};
use crate::editor::editor_form::{EDITOR_TABS, TOOLBAR_BUTTONS};
use crate::editor::editor_map::{MapChoice, MapEdit, MapMode, MapRow};
use crate::editor::editor_mods::{ControlChange, ModPanel};
use crate::editor::editor_unit::{UnitFilter, UnitFilters, UnitPalette};
use crate::editor::scenario_editor::ScenarioEvent;
use crate::gamecpp::startup::{FONT_U531930, FONT_U531934};

use chrome::{combo_button_el, place_rect, press_el, scrolled};
pub use chrome::{
    editor_x_scale, view_editor_icon_strip, view_editor_minimap, view_panel_tiles, EditorChromeAssets,
    EditorMinimapInput,
};
pub use kinds::{
    toolbar_call, EditorCombo, EditorList, EditorTab, TerrainList, ToolbarAction, ToolbarCall, ToolbarCommand,
};
pub use snapshot::Snapshot;

/// The scenario editor's form id (`ui_make.rs`: `EEUIFScenarioEditor` is constructed with `u32::MAX`).
pub const FORM_SCENARIO_EDITOR: u32 = u32::MAX;

/// Whether the editor's game view covers its panels (Hide UI), from the Hide UI check box: a sub-screen's `Enter`
/// shows the box checked (the panels shown) and its `Leave` hides the box (`editor_trigx.rs` `sets_view`, the box made
/// hidden and checked in `editor_sefmx.rs`); unchecking it hides the panels. A hidden box hides nothing, whatever its
/// check. Both editor screens (this one and `editor_triggers`) read it here, from the same two control states.
pub(crate) fn ui_hidden(box_visible: bool, box_checked: bool) -> bool {
    box_visible && !box_checked
}
use crate::editor::editor_brush::BrushRow;
use map::MapControl;

/// The map tab's combo boxes' list limit (`editor_map.rs` `combo`: 0x180 pixels).
const MAP_LIST_MAX_HEIGHT: f32 = 384.0;
/// The units tab's player combo box (x, y, width at 1024 x 768) and the unit tab's radios.
const PLAYER_COMBO_AT: [f32; 3] = [0.0, 72.0, 140.0];

// Fractional layout rectangles (1024 x 768 design, matching `editor_form.rs`: PANEL = [0, 606, 1023, 767],
// MINI_MAP_SIZE = 169.84 at bottom-right; Hide UI checkbox at (849, 718, 20x20);
// leaving y = 0..606 completely transparent for the 3D world).
pub const RECT_BOTTOM_PANEL: [f32; 4] = [0.0, 606.0 / 768.0, 1.0, 1.0];
pub const RECT_UNIT_LEFT_PANEL: [f32; 4] = [0.0, 0.0, 224.0 / 1024.0, 606.0 / 768.0];
pub const RECT_MINIMAP: [f32; 4] = [(1024.0 - MINIMAP_SIZE) / 1024.0, (768.0 - MINIMAP_SIZE) / 768.0, 1.0, 1.0];
pub const RECT_HIDE_UI_CHECKBOX: [f32; 4] = [849.0 / 1024.0, 718.0 / 768.0, 869.0 / 1024.0, 738.0 / 768.0];

/// Number of brush size presets (`editor_brush.rs`, ids 2..=6).
pub const BRUSH_SIZE_COUNT: usize = BrushRow::PRESETS as usize;

use crate::editor::editor_elevation::ElevationRow;
pub use crate::editor::editor_elevation::{ElevationState, ElevationTool};

impl ElevationTool {
    pub const fn probe_key(self) -> &'static str {
        match self {
            ElevationTool::Hills => "se_elev_hills",
            ElevationTool::Cliffs => "se_elev_cliffs",
            ElevationTool::CliffPaths => "se_elev_cliff_paths",
        }
    }
}

pub use crate::editor::editor_terrain::TerrainPaintMode;

/// Read-only host interface for populating a Scenario Editor [`Snapshot`] without touching `with_world_mut`.
pub trait ScenarioEditorHost {
    fn string(&mut self, id: u32) -> String;
    /// What the editor last loaded or saved.
    fn load_text(&mut self) -> String {
        String::new()
    }
    /// The help of the control under the pointer.
    fn help_text(&mut self) -> String {
        String::new()
    }
    fn list_lines(&mut self, _list: EditorList) -> Vec<String> {
        Vec::new()
    }
    fn list_selection(&mut self, _list: EditorList) -> Option<usize> {
        None
    }
    /// The players of the units tab's box.
    fn players(&mut self) -> ComboSnapshot {
        ComboSnapshot::default()
    }
    /// Whether the Hide UI box shows, and whether it is checked: the panels show.
    fn hide_ui_box(&mut self) -> (bool, bool) {
        (false, false)
    }
    fn map_mode(&mut self) -> MapMode {
        MapMode::default()
    }
    fn terrain_mode(&mut self) -> TerrainPaintMode {
        TerrainPaintMode::default()
    }
    fn elevation(&mut self) -> ElevationState {
        ElevationState::default()
    }
    fn unit_status(&mut self) -> std::sync::Arc<crate::editor::editor_unit::status::UnitStatus> {
        Default::default()
    }
    fn cargo(&mut self) -> crate::editor::editor_unit::classes::Cargo {
        Default::default()
    }
    fn unit_filters(&mut self) -> UnitFilters {
        UnitFilters::default()
    }
    fn unit_palette(&mut self) -> UnitPalette {
        UnitPalette::default()
    }
    fn active_page(&mut self) -> EditorPage;
    /// Brush radius in tiles.
    fn brush_size(&mut self) -> usize {
        0
    }
    /// Sorted terrain names and categories (`dbterrain` + `dbterraintype`).
    fn terrain_entries(&mut self) -> Vec<(String, String)> {
        self.list_lines(EditorList::Terrain(TerrainList::Types)).into_iter().map(|name| (name, String::new())).collect()
    }
    fn terrain_thumbnails(&mut self) -> std::sync::Arc<[Option<iced_core::image::Handle>]> {
        Default::default()
    }
    fn terrain_preview(&mut self) -> Option<iced_core::image::Handle> {
        None
    }
    /// Terrain colour ramps (`dbterraincolor`).
    fn terrain_color_ramps(&mut self) -> Vec<Vec<[f32; 3]>> {
        Vec::new()
    }
    fn minimap(&mut self, _rect_w: f32, _rect_h: f32) -> MinimapSnapshot {
        MinimapSnapshot::default()
    }
    /// The mods' rows and controls, with what they show.
    fn mods(&mut self) -> std::sync::Arc<ModPanel> {
        Default::default()
    }
    fn trigger_entries(&mut self) -> crate::editor::editor_tscreen::TriggerEntries {
        Default::default()
    }
    /// The active map mode's controls with their rectangles, texts and lines.
    fn map_controls(&mut self) -> Vec<MapControl> {
        Vec::new()
    }
    /// The editor form's help label as the toolkit shows it (none while hidden).
    fn help_popup(&mut self) -> Option<HelpPopup> {
        None
    }
    /// The units tab's rotation button's step (`mRotation`, 0..7).
    fn unit_rotation(&mut self) -> u32 {
        0
    }
    /// A list's window and its scroll bar's thumb.
    fn list_scroll(&mut self, _list: EditorList) -> Option<ListScroll> {
        None
    }
}

/// GPU/CPU visual assets for [`ScenarioEditorScreen`].
#[derive(Clone, Debug)]
pub struct Assets {
    pub chrome: EditorChromeAssets,
}

impl Assets {
    /// Loads `scenpart.png`, `se buttons.png`, and `uicontrols.png`.
    pub fn load() -> Result<Self, String> {
        Ok(Self { chrome: EditorChromeAssets::load()? })
    }
}

/// Actions dispatched from [`ScenarioEditorScreen::update`] to the UI thread (pure safe Rust, never `with_world_mut`).
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    Minimap(EditorMinimapInput),
    /// Dispatch a scenario editor screen event through `editor::scenario_editor_ffi::dispatch`.
    ScenarioEvent(ScenarioEvent),
    ShowTriggerTab(crate::editor::editor_tsubs::TriggerSubScreen),
    SelectElevationTool(ElevationTool),
    SelectUnitPalette(UnitPalette),
    SelectUnitFilter(UnitFilter),
    /// Select a zero-based entry on the current trigger page.
    ChooseEntry(u32),
    Toolbar(ToolbarCommand),
    SelectMapMode(MapMode),
    /// Make a new map as the map tab says.
    CreateMap,
    SelectTerrainMode(TerrainPaintMode),
    SelectBrushSize(usize),
    /// Pick a line of a list.
    SelectListLine(EditorList, u32),
    /// Select the active editing player (fires `ScenarioEvent::NewPlayer`).
    SelectPlayer(usize),
    /// Select an editing player or a map option.
    CommitComboLine(EditorCombo, usize),
    /// Update a map number box.
    SetEditText(MapEdit, String),
    /// Drag the elevation slider to a design row.
    SliderDragTo {
        tool: ElevationTool,
        y: i32,
    },
    /// Release the elevation slider's track at a design row.
    SliderReleaseAt {
        tool: ElevationTool,
        y: i32,
    },
    /// The rotation button stepped as a left (1) or right (-1) click does.
    RotateStep(i32),
    ListScroll(EditorList, ListScrollCall),
    RemoveCargo,
    /// What the player did to a mod's control, by its place among the mods'.
    ModControl {
        at: usize,
        change: ControlChange,
    },
    /// The toolkit form's mouse location set to the design point (`UIForm::UpdateMouseLocation`).
    PointerAt {
        x: i32,
        y: i32,
    },
}

/// Messages produced by the Scenario Editor widgets.
#[derive(Clone, Debug, PartialEq)]
pub enum Message {
    Minimap(EditorMinimapInput),
    SelectTab(EditorTab),
    Toolbar(ToolbarAction),
    ToggleHideUi,
    CyclePlayer(isize),
    SelectBrushSize(usize),
    SelectTerrainMode(TerrainPaintMode),
    SelectTerrain(u32),
    TerrainCategory(Option<String>),
    TerrainFilter(String),
    SelectElevationTool(ElevationTool),
    SelectUnitPalette(UnitPalette),
    SelectUnitFilter(UnitFilter),
    SelectUnit(u32),
    SelectCargo(usize),
    UnitCategory(Option<String>),
    UnitFilter(String),
    TreeSelect(u32),
    TreeToggle(u32),
    TriggerAction(ScenarioEvent),
    PropertyChanged(PropertyChange),
    HoverHelp(Option<String>),
    SelectMapMode(MapMode),
    CreateMap,
    // Combo boxes (the map tab's, the units tab's player box): open or close a drop-down, a click outside the open
    // one (it only closes it), a line picked
    ToggleCombo(EditorCombo),
    CloseCombo,
    SelectComboLine(EditorCombo, usize),
    /// An edit box's new text (the map tab's seed and depth boxes).
    EditText(MapEdit, String),
    SliderDrag {
        tool: ElevationTool,
        y: i32,
    },
    SliderRelease {
        tool: ElevationTool,
        y: i32,
    },
    /// A terrain colour line clicked.
    SelectTerrainColor(usize),
    /// The rotation button clicked: one step forward (a left click) or back (`back`: a right click).
    Rotate {
        back: bool,
    },
    /// A list's scroll bar or wheel input.
    ListScroll(EditorList, ListScrollCall),
    RemoveCargo,
    ModControl {
        at: usize,
        change: ControlChange,
    },
    /// The pointer moved to the design point (`x`, `y`): the toolkit form's mouse location, for its controls'
    /// mouse-over and its help label (`UIForm::UpdateMouseLocation`).
    PointerMoved {
        x: i32,
        y: i32,
    },
}

/// Converts a fractional `[left, top, right, bottom]` rectangle into logical pixels at `size`.
pub fn scale_rect(r: [f32; 4], size: Size) -> Rectangle {
    Rectangle {
        x: r[0] * size.width,
        y: r[1] * size.height,
        width: (r[2] - r[0]).max(0.0) * size.width,
        height: (r[3] - r[1]).max(0.0) * size.height,
    }
}

/// A fractional rectangle of the editor's 1024 x 768 form placed as the toolkit places the editor's controls: y by the
/// window's height, x by [`editor_x_scale`] (the controls keep their 1024-pixel places on a wide window: the mini
/// map, the hide-UI box and the units tab's left panel stay where they are at 1024 x 768).
pub fn editor_rect(r: [f32; 4], size: Size) -> Rectangle {
    let sy = size.height / DESIGN.height;
    let sx = editor_x_scale(size.width / DESIGN.width, sy);
    Rectangle {
        x: r[0] * DESIGN.width * sx,
        y: r[1] * size.height,
        width: (r[2] - r[0]).max(0.0) * DESIGN.width * sx,
        height: (r[3] - r[1]).max(0.0) * size.height,
    }
}

/// Returns `true` if `point` lies inside any Scenario Editor UI chrome rectangle (and NOT in the transparent 3D
/// center viewport).
pub fn is_point_over_editor_ui(point: Point, rects: &[Rectangle]) -> bool {
    is_point_in_rects(point, rects)
}

/// The iced Scenario Editor main shell screen.
pub struct ScenarioEditorScreen {
    assets: Assets,
    snapshot: Snapshot,
    fonts: FontCache,
    gpu_minimap: Option<(u64, MinimapSnapshot)>,
    terrain_category: Option<String>,
    terrain_filter: String,
    unit_category: Option<String>,
    unit_filter: String,
    hovered_help: Option<String>,
    /// The combo box whose drop-down is open (its toolkit control id).
    open_combo: Option<EditorCombo>,
}

impl ScenarioEditorScreen {
    /// The scale the screen is drawn at (the frame's physical pixels per logical one): its text's drop shadow
    /// depends on it.
    pub fn set_render_scale(&mut self, scale: f32) {
        self.fonts.set_render_scale(scale);
    }

    pub fn new(assets: Assets, snapshot: Snapshot) -> Self {
        Self {
            assets,
            snapshot,
            fonts: FontCache::default(),
            gpu_minimap: None,
            terrain_category: None,
            terrain_filter: String::new(),
            unit_category: None,
            unit_filter: String::new(),
            hovered_help: None,
            open_combo: None,
        }
    }

    pub fn gpu_minimap_revision(&self) -> u64 {
        self.gpu_minimap.as_ref().map(|(rev, _)| *rev).unwrap_or(0)
    }

    pub fn set_gpu_minimap(&mut self, revision: u64, snapshot: MinimapSnapshot) {
        self.gpu_minimap = Some((revision, snapshot));
    }

    pub fn clear_gpu_minimap(&mut self) {
        self.gpu_minimap = None;
    }

    pub fn active_minimap(&self) -> &MinimapSnapshot {
        self.gpu_minimap.as_ref().map(|(_, m)| m).unwrap_or(&self.snapshot.minimap)
    }

    pub fn snapshot(&self) -> &Snapshot {
        &self.snapshot
    }

    pub fn set_snapshot(&mut self, snapshot: Snapshot) {
        self.snapshot = snapshot;
    }

    /// Refreshes live fields from the UI thread without clobbering local filter state.
    pub fn refresh_snapshot(&mut self, snapshot: Snapshot) {
        self.snapshot.active_tab = snapshot.active_tab;
        self.snapshot.ui_hidden = snapshot.ui_hidden;
        self.snapshot.hide_ui_visible = snapshot.hide_ui_visible;
        self.snapshot.active_player = snapshot.active_player;
        self.snapshot.players = snapshot.players;
        self.snapshot.brush_size = snapshot.brush_size;
        self.snapshot.brush_size_header = snapshot.brush_size_header;
        self.snapshot.brush_size_labels = snapshot.brush_size_labels;
        self.snapshot.map_mode = snapshot.map_mode;
        self.snapshot.map_mode_labels = snapshot.map_mode_labels;
        self.snapshot.map_width_label = snapshot.map_width_label;
        self.snapshot.map_height_label = snapshot.map_height_label;
        self.snapshot.map_default_terrain_label = snapshot.map_default_terrain_label;
        self.snapshot.map_elevation_file_label = snapshot.map_elevation_file_label;
        self.snapshot.map_create_label = snapshot.map_create_label;
        self.snapshot.map_controls = snapshot.map_controls;
        self.snapshot.terrain_mode = snapshot.terrain_mode;
        self.snapshot.terrain_mode_labels = snapshot.terrain_mode_labels;
        self.snapshot.terrain_type_header = snapshot.terrain_type_header;
        self.snapshot.terrain_color_header = snapshot.terrain_color_header;
        self.snapshot.terrain_palette = snapshot.terrain_palette;
        self.snapshot.selected_terrain = snapshot.selected_terrain;
        self.snapshot.terrain_thumbnails = snapshot.terrain_thumbnails;
        self.snapshot.terrain_preview = snapshot.terrain_preview;
        self.snapshot.terrain_color_ramps = snapshot.terrain_color_ramps;
        self.snapshot.selected_terrain_color = snapshot.selected_terrain_color;
        self.snapshot.elevation_tool = snapshot.elevation_tool;
        self.snapshot.elevation_tool_labels = snapshot.elevation_tool_labels;
        self.snapshot.elevation_title = snapshot.elevation_title;
        self.snapshot.strength_title = snapshot.strength_title;
        self.snapshot.strength_value_text = snapshot.strength_value_text;
        self.snapshot.elevation_slider_value = snapshot.elevation_slider_value;
        self.snapshot.elevation_slider_thumb = snapshot.elevation_slider_thumb;
        self.snapshot.unit_world_label = snapshot.unit_world_label;
        self.snapshot.unit_players_label = snapshot.unit_players_label;
        self.snapshot.unit_filters = snapshot.unit_filters;
        self.snapshot.unit_status = snapshot.unit_status;
        self.snapshot.armor_title = snapshot.armor_title;
        self.snapshot.cargo = snapshot.cargo;
        self.snapshot.cargo_title = snapshot.cargo_title;
        self.snapshot.cargo_remove = snapshot.cargo_remove;
        self.snapshot.unit_sort_label = snapshot.unit_sort_label;
        self.snapshot.unit_sort_labels = snapshot.unit_sort_labels;
        self.snapshot.unit_type_mode = snapshot.unit_type_mode;
        self.snapshot.unit_rotation = snapshot.unit_rotation;
        self.snapshot.list_scroll = snapshot.list_scroll;
        self.snapshot.unit_palette = snapshot.unit_palette;
        self.snapshot.selected_unit = snapshot.selected_unit;
        self.snapshot.trigger_tree = snapshot.trigger_tree;
        self.snapshot.selected_tree_node = snapshot.selected_tree_node;
        self.snapshot.status_text = snapshot.status_text;
        self.snapshot.help_popup = snapshot.help_popup;
        self.snapshot.help_text = snapshot.help_text;
        self.snapshot.minimap.refresh(snapshot.minimap);
        self.snapshot.mods = snapshot.mods;
    }

    /// Logical rectangles occupied by visible Scenario Editor panels, used by `iced_ui::offer` so the center 3D
    /// terrain canvas (`y = 0..606`) passes mouse clicks, drags, and wheel scrolls straight through to the editor world.
    pub fn hit_rects(&self, size: Size) -> Vec<Rectangle> {
        if self.snapshot.ui_hidden {
            vec![editor_rect(RECT_HIDE_UI_CHECKBOX, size)]
        } else if self.open_combo.is_some() {
            // the lines hang over the 3D view, and a click beside them only closes them
            vec![Rectangle::with_size(size)]
        } else if matches!(self.snapshot.active_tab, EditorTab::Units | EditorTab::Groups) {
            vec![
                editor_rect(RECT_UNIT_LEFT_PANEL, size),
                scale_rect(RECT_BOTTOM_PANEL, size),
                editor_rect(RECT_MINIMAP, size),
            ]
            .into_iter()
            .chain(self.mod_rects(size))
            .collect()
        } else {
            let own = [scale_rect(RECT_BOTTOM_PANEL, size), editor_rect(RECT_MINIMAP, size)];
            own.into_iter().chain(self.mod_rects(size)).collect()
        }
    }

    /// The combo box whose drop-down is open, if any.
    pub fn open_combo(&self) -> Option<EditorCombo> {
        self.open_combo
    }

    /// The lines and place (x, y, width at 1024 x 768) of a combo box's drop-down on the shown tab.
    fn combo_of(&self, combo: EditorCombo) -> Option<(ComboSnapshot, [f32; 3], f32)> {
        let s = &self.snapshot;
        let choice = match combo {
            EditorCombo::Player => {
                if !matches!(s.active_tab, EditorTab::Units | EditorTab::Groups) || s.unit_filters.world {
                    return None;
                }
                let combo = ComboSnapshot { lines: s.players.clone(), selected: Some(s.active_player) };
                return Some((combo, PLAYER_COMBO_AT, 400.0));
            }
            EditorCombo::Mod(at) => return self.mod_combo_of(at),
            EditorCombo::Map(choice) => choice,
        };
        let c = s.map_controls.iter().find(|c| c.row == MapRow::Choice(choice))?;
        let combo = ComboSnapshot { lines: c.lines.clone(), selected: c.selected };
        Some((combo, [c.rect[0], c.rect[1], c.rect[2] - c.rect[0]], MAP_LIST_MAX_HEIGHT))
    }

    /// Builds the iced view at `size`, matching the original `EEUIFScenarioEditor` bottom parchment panel (`y = 606..768`)
    /// so the upper 3D viewport (`y = 0..606`) stays 100% transparent.
    pub fn view<R: UiRenderer + 'static>(&self, size: Size) -> Element<'_, Message, R> {
        let sy = size.height / DESIGN.height;
        // the toolkit keeps the editor's controls at their 1024-pixel places on a wide window
        let sx = editor_x_scale(size.width / DESIGN.width, sy);

        let hide_rect = editor_rect(RECT_HIDE_UI_CHECKBOX, size);
        let hide_ui_icon = if self.snapshot.ui_hidden {
            &self.assets.chrome.controls.checkbox.unchecked
        } else {
            &self.assets.chrome.controls.checkbox.checked
        };
        let hide_ui_chk = button(
            image::Image::new(hide_ui_icon.clone())
                .width(Length::Fill)
                .height(Length::Fill)
                .content_fit(ContentFit::Fill),
        )
        .padding(0)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(|_, _| button::Style { background: None, border: Border::default(), ..button::Style::default() })
        .on_press(Message::ToggleHideUi);
        let hide_ui_layer =
            place_rect(hide_rect, ProbeWrap::new("se_chk_hide_ui", self.snapshot.hide_ui_label.as_str(), hide_ui_chk));

        if self.snapshot.ui_hidden {
            return hide_ui_layer;
        }

        let mut layers: Vec<Element<'_, Message, R>> = Vec::with_capacity(32);

        // 1. Bottom parchment panel (`scenpart.png` tiles at y = 606..768, to the window's right edge)
        layers.push(view_panel_tiles::<Message, R>(&self.assets.chrome, size, 606.0, 162.0));

        self.push_mod_band::<R>(&mut layers, size);

        // 2. Tab-specific controls inside the bottom panel (x = 0..850, y = 614..732)
        self.push_tab_controls::<R>(&mut layers, sx, sy);

        // 3. Bottom-left 7 tab icons + Civ Builder + bottom-right 6 toolbar icons (`se buttons.png`)
        layers.extend(view_editor_icon_strip::<Message, R>(
            &self.assets.chrome,
            sx,
            sy,
            self.snapshot.active_tab.form_page(),
            |page| Message::SelectTab(EditorTab::from_form_page(page)),
            Message::SelectTab(EditorTab::Tech),
            Message::Toolbar,
        ));

        // 4. Bottom-right minimap (`854.16..1024, 598.16..768`) + Hide-UI corner checkbox (only when visible)
        layers.push(view_editor_minimap::<Message, R>(
            size,
            self.active_minimap(),
            self.snapshot.minimap.flare.clone(),
            Message::Minimap,
        ));
        if self.snapshot.hide_ui_visible {
            layers.push(hide_ui_layer);
        }

        self.push_mod_controls::<R>(&mut layers, (sx, sy));

        // 5. An open combo box's drop-down over everything; a click anywhere else only closes it
        if let Some((open, (combo, at, max))) = self.open_combo.and_then(|c| self.combo_of(c).map(|o| (c, o))) {
            layers.push(editor_subscreens::dropdown_click_catcher(Message::CloseCombo));
            layers.push(editor_subscreens::toolkit_dropdown(&self.fonts, &combo, at, max, (sx, sy), move |line| {
                Message::SelectComboLine(open, line)
            }));
        }

        // 6. The form's help label over everything (the toolkit's tool tip)
        if let Some(help) = &self.snapshot.help_popup {
            layers.push(help.view::<Message, R>(&self.fonts, (sx, sy)));
        }

        let stack = Stack::with_children(layers).width(Length::Fill).height(Length::Fill);
        editor_subscreens::pointer_layer(stack.into(), (sx, sy), |x, y| Message::PointerMoved { x, y })
    }
}

#[cfg(test)]
#[path = "scenario_editor_tests.rs"]
mod tests;

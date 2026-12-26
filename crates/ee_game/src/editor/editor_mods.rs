//! The rows and controls that mods give the scenario editor (`ee.ui.editor_row`, `ee.ui.editor_control`): their
//! places above the bottom panel or beside the editor's own controls, and what they show. The rules of the places are
//! OpenEE64's; `iced_ui::scenario_editor` draws them. Without mods there is nothing here.

use std::sync::Arc;

use ee_base::lle_enums::KeyCode;
use ee_mods::editor::{
    ControlKind, ControlName, ControlValue, EditorKey, EditorParts, EditorRequest, EditorTab, Place, Side,
};
use ee_mods::ui::screens::Word;
use parking_lot::Mutex;

use super::editor_elevation::{ElevationRow, ElevationState, ElevationTool};
use super::editor_form::{EditorModel, ToolbarAction, CIV_LEFT, MINIMAP_RECT, TOOLBAR_BUTTONS};
use super::editor_groups::EditorPage;
use super::editor_map::{MapChoice, MapDraft, MapEdit, MapLevel, MapMode, MapRow};
use super::editor_terrain::{TerrainPaintMode, TerrainRow, TerrainSelection};
use super::editor_unit::{UnitFilter, UnitFilters, UnitPalette, UnitSort};

/// The bottom panel's top: the rows stack upwards from it.
pub(crate) const PANEL_TOP: f32 = 606.0;
/// A row or a control without a height of its own: a line of the tabs' text, as high as their lists' closed boxes.
const LINE: f32 = 19.0;
/// The space that a row leaves at its ends.
const LEFT_END: f32 = 5.0;
const RIGHT_END: f32 = 4.0;
/// The form's right edge.
const RIGHT: f32 = 1023.0;
/// The units tab's pane keeps the left side to itself.
const UNITS_LEFT: f32 = 225.0;

/// Left, top, width and height in the editor's design pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub left: f32,
    pub top: f32,
    pub width: f32,
    pub height: f32,
}

impl Area {
    const fn new(left: f32, top: f32, width: f32, height: f32) -> Area {
        Area { left, top, width, height }
    }

    /// From the inclusive left, top, right and bottom of a control's.
    fn of_bounds([left, top, right, bottom]: [f32; 4]) -> Area {
        Area::new(left, top, right - left + 1.0, bottom - top + 1.0)
    }
}

/// A control of a mod's as the editor shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct ModControl {
    pub kind: ControlKind,
    pub page: EditorPage,
    pub area: Area,
    /// Its text; an edit box's is what the player typed.
    pub text: String,
    pub lines: Vec<String>,
    pub checked: bool,
    pub selected: usize,
}

/// What the player did to a mod's control.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ControlChange {
    /// A button pressed, or a check box turned over.
    Pressed,
    Typed(String),
    Picked(usize),
}

/// The mods' controls and rows, with what they show: part of the editor's model.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ModPanel {
    pub parts: Arc<EditorParts>,
    /// Each control of `parts`, by its place there; None for one that has no place in the editor.
    pub controls: Vec<Option<ModControl>>,
    /// How far the rows of each tab reach above the bottom panel.
    heights: [f32; 4],
}

pub(crate) fn page_of(tab: EditorTab) -> EditorPage {
    match tab {
        EditorTab::Map => EditorPage::Map,
        EditorTab::Elevation => EditorPage::Elevation,
        EditorTab::Terrain => EditorPage::Terrain,
        EditorTab::Units => EditorPage::Units,
    }
}

/// A row while its controls take their places.
struct Row {
    of: usize,
    name: Option<String>,
    tab: EditorTab,
    /// Its bottom, above the panel's top.
    bottom: f32,
    height: f32,
    gap: f32,
    /// Where the next control starts at the earliest.
    next: Option<f32>,
    /// The row that takes what this one has no room for.
    continued: Option<usize>,
}

#[derive(Default)]
struct Rows {
    rows: Vec<Row>,
    heights: [f32; 4],
}

impl Rows {
    fn add(&mut self, of: usize, name: Option<String>, tab: EditorTab, height: f32, gap: f32) -> usize {
        let reached = &mut self.heights[tab as usize];
        let bottom = *reached + gap;
        *reached = bottom + height;
        self.rows.push(Row { of, name, tab, bottom, height, gap, next: None, continued: None });
        self.rows.len() - 1
    }

    /// The next place in the row for a control of the width; None for one that is wider than a row.
    fn place(&mut self, row: usize, width: f32, height: Option<f32>, gap: f32) -> Option<Area> {
        let tab = self.rows[row].tab;
        let (left, right) = (band_left(tab) + LEFT_END, RIGHT - RIGHT_END);
        if width > right - left {
            return None;
        }
        let mut at = row;
        // (a control goes after the last one placed, never back into a row before it)
        while let Some(next) = self.rows[at].continued {
            at = next;
        }
        let mut from = self.rows[at].next.map_or(left, |next| next + gap);
        if from + width > right {
            let Row { of, height, gap, .. } = self.rows[at];
            let new = self.add(of, None, tab, height, gap);
            self.rows[at].continued = Some(new);
            (at, from) = (new, left);
        }
        let row = &mut self.rows[at];
        row.next = Some(from + width);
        Some(Area::new(from, PANEL_TOP - row.bottom - row.height, width, height.unwrap_or(row.height)))
    }
}

/// Where the band of a tab's rows starts.
pub(crate) fn band_left(tab: EditorTab) -> f32 {
    if tab == EditorTab::Units {
        UNITS_LEFT
    } else {
        0.0
    }
}

/// Takes a picture of the screen everywhere, and the editor does not see it.
const PICTURE_KEY: KeyCode = KeyCode::F9;

impl ModPanel {
    /// Gives every row and control its place, in the mods' order: a mod's rows, then its controls. `text` is a
    /// string key's text -> the panel, and what has no place, for the mods' log.
    pub(crate) fn new(parts: Arc<EditorParts>, text: impl Fn(&str) -> String) -> (ModPanel, Vec<(usize, String)>) {
        let (mut rows, mut left_out) = (Rows::default(), Vec::new());
        let mut controls: Vec<Option<ModControl>> = vec![None; parts.controls.len()];
        // the last control outside each side of another
        let mut beside: Vec<(ControlName, Side, Area)> = Vec::new();
        let mut order: Vec<usize> =
            parts.rows.iter().map(|r| r.of).chain(parts.controls.iter().map(|c| c.of)).collect();
        order.sort();
        order.dedup();
        for of in order {
            for row in parts.rows.iter().filter(|row| row.of == of) {
                rows.add(of, Some(row.name.clone()), row.tab, row.height.unwrap_or(LINE), row.gap);
            }
            for (at, control) in parts.controls.iter().enumerate().filter(|(_, control)| control.of == of) {
                let area = match &control.place {
                    Place::Row(name) => {
                        let is_it = |r: &Row| r.of == of && r.tab == control.tab && r.name.as_ref() == Some(name);
                        rows.rows.iter().position(is_it).map_or_else(
                            || Err(format!("there is no row \"{name}\" on its tab")),
                            |row| {
                                rows.place(row, control.width, control.height, control.gap)
                                    .ok_or_else(|| "it is wider than a row".to_string())
                            },
                        )
                    }
                    Place::Beside { control: name, side, along } => {
                        let last = beside.iter().rposition(|(other, there, _)| other == name && there == side);
                        let first = || area_of(&parts, &controls, name);
                        let reference = last.map(|last| beside[last].2).or_else(first);
                        let reference = reference.ok_or_else(|| "the control beside it is not there".to_string());
                        reference.map(|reference| {
                            let size = (control.width, control.height.unwrap_or(LINE));
                            // (moved along the side once: the next ones follow the first)
                            let along = if last.is_some() { 0.0 } else { *along };
                            let area = outside(reference, *side, size, control.gap, along);
                            beside.push((name.clone(), *side, area));
                            area
                        })
                    }
                };
                match area {
                    Ok(area) => {
                        let shown = |key: &String| if key.is_empty() { String::new() } else { text(key) };
                        controls[at] = Some(ModControl {
                            kind: control.kind,
                            page: page_of(control.tab),
                            area,
                            text: shown(&control.text),
                            lines: control.items.iter().map(shown).collect(),
                            checked: false,
                            selected: 0,
                        });
                    }
                    Err(why) => {
                        left_out.push((of, format!("the scenario editor leaves out \"{}\": {why}", control.name)));
                    }
                }
            }
        }
        for key in parts.keys.iter().filter(|key| key.key == PICTURE_KEY) {
            left_out
                .push((key.of, format!("the scenario editor leaves out the key {}: F9 takes a picture", key.words)));
        }
        (ModPanel { parts, controls, heights: rows.heights }, left_out)
    }

    /// The mods' keys that the editor hears, with their places in the list.
    pub(crate) fn heard_keys(&self) -> impl DoubleEndedIterator<Item = (usize, &EditorKey)> {
        self.parts.keys.iter().enumerate().filter(|(_, key)| key.key != PICTURE_KEY)
    }

    /// The mods' controls on the page, with their places in the list.
    pub(crate) fn on_page(&self, page: EditorPage) -> impl Iterator<Item = (usize, &ModControl)> {
        let controls = self.controls.iter().enumerate();
        controls.filter_map(|(at, control)| Some((at, control.as_ref()?))).filter(move |(_, c)| c.page == page)
    }

    /// The band of the page's rows above the bottom panel.
    pub(crate) fn band(&self, page: EditorPage) -> Option<Area> {
        let tab = EditorTab::ALL.into_iter().find(|tab| page_of(*tab) == page)?;
        let height = self.heights[tab as usize];
        let left = band_left(tab);
        (height > 0.0).then(|| Area::new(left, PANEL_TOP - height, RIGHT + 1.0 - left, height))
    }

    /// Takes what the player did -> its events for the handlers; None when the control is not there or cannot do it.
    pub(crate) fn change(&mut self, at: usize, change: ControlChange) -> Option<&'static [Word]> {
        let control = self.controls.get_mut(at)?.as_mut()?;
        Some(match (control.kind, change) {
            (ControlKind::CheckBox, ControlChange::Pressed) => {
                control.checked = !control.checked;
                if control.checked {
                    &[Word::Click, Word::Checked]
                } else {
                    &[Word::Click, Word::Unchecked]
                }
            }
            (ControlKind::Button, ControlChange::Pressed) => &[Word::Click],
            (ControlKind::EditBox, ControlChange::Typed(text)) => {
                let is_new = control.text != text;
                control.text = text;
                if is_new {
                    &[Word::Changed]
                } else {
                    &[]
                }
            }
            (ControlKind::ComboBox, ControlChange::Picked(line)) if line < control.lines.len() => {
                control.selected = line;
                &[Word::Selected]
            }
            _ => return None,
        })
    }

    /// What a mod's control shows: None for one that shows no value.
    pub(crate) fn value(&self, of: usize, name: &str) -> Option<ControlValue> {
        let at = self.parts.controls.iter().position(|c| c.of == of && c.name == name)?;
        let control = self.controls[at].as_ref()?;
        match control.kind {
            ControlKind::CheckBox => Some(ControlValue::YesNo(control.checked)),
            ControlKind::EditBox => Some(ControlValue::Text(control.text.clone())),
            ControlKind::ComboBox => {
                (!control.lines.is_empty()).then_some(ControlValue::Whole(control.selected as i64))
            }
            ControlKind::Button | ControlKind::Label => None,
        }
    }
}

/// A place of the size outside a side of the area, moved along that side.
fn outside(from: Area, side: Side, (width, height): (f32, f32), gap: f32, along: f32) -> Area {
    let (left, top) = match side {
        Side::Left => (from.left - gap - width, from.top + along),
        Side::Right => (from.left + from.width + gap, from.top + along),
        Side::Top => (from.left + along, from.top - gap - height),
        Side::Bottom => (from.left + along, from.top + from.height + gap),
    };
    Area::new(left, top, width, height)
}

fn area_of(parts: &EditorParts, controls: &[Option<ModControl>], name: &ControlName) -> Option<Area> {
    match name {
        ControlName::Own(role) => role_area(role),
        ControlName::Mods { of, name } => {
            let at = parts.controls.iter().position(|c| c.of == *of && c.name == *name)?;
            controls[at].as_ref().map(|control| control.area)
        }
    }
}

/// The map tab's control of the role.
pub(crate) fn map_control(role: &str) -> Option<MapRow> {
    Some(match role.strip_prefix("map.")? {
        "create_map_button" => MapRow::Create,
        "blank_map" => MapRow::Mode(MapMode::Blank),
        "random_map" => MapRow::Mode(MapMode::Random),
        "seeded_map" => MapRow::Mode(MapMode::Seeded),
        "width" => MapRow::Choice(MapChoice::Width),
        "width_label" => MapRow::ChoiceLabel(MapChoice::Width),
        "height" => MapRow::Choice(MapChoice::Height),
        "height_label" => MapRow::ChoiceLabel(MapChoice::Height),
        "default_terrain" => MapRow::Choice(MapChoice::Terrain),
        "default_terrain_label" => MapRow::ChoiceLabel(MapChoice::Terrain),
        "map_size" => MapRow::Choice(MapChoice::Size),
        "map_size_label" => MapRow::ChoiceLabel(MapChoice::Size),
        "map_style" => MapRow::Choice(MapChoice::Style),
        "map_style_label" => MapRow::ChoiceLabel(MapChoice::Style),
        "seed" => MapRow::Edit(MapEdit::Seed),
        "seed_label" => MapRow::DrawnSeed,
        "elevation_file" => MapRow::Choice(MapChoice::ElevationFile),
        "elevation_file_label" => MapRow::ChoiceLabel(MapChoice::ElevationFile),
        "land_height" => MapRow::Edit(MapEdit::Level(MapLevel::LandHeight)),
        "land_height_label" => MapRow::LevelLabel(MapLevel::LandHeight),
        "water_cutoff" => MapRow::Edit(MapEdit::Level(MapLevel::WaterCutoff)),
        "water_cutoff_label" => MapRow::LevelLabel(MapLevel::WaterCutoff),
        "land_cutoff" => MapRow::Edit(MapEdit::Level(MapLevel::LandCutoff)),
        "land_cutoff_label" => MapRow::LevelLabel(MapLevel::LandCutoff),
        "water_depth" => MapRow::Edit(MapEdit::Level(MapLevel::WaterDepth)),
        "water_depth_label" => MapRow::LevelLabel(MapLevel::WaterDepth),
        _ => return None,
    })
}

pub(crate) fn elevation_control(role: &str) -> Option<ElevationRow> {
    Some(match role.strip_prefix("elevation.")? {
        "raise_button" => ElevationRow::Radio(ElevationTool::Hills),
        "lower_button" => ElevationRow::Radio(ElevationTool::Cliffs),
        "level_button" => ElevationRow::Radio(ElevationTool::CliffPaths),
        "elevation_title" => ElevationRow::Terrain,
        "strength_title" => ElevationRow::Elevation,
        "strength_label" => ElevationRow::Value,
        "elevation_slider" => ElevationRow::Slider(ElevationTool::Hills),
        "strength_slider" => ElevationRow::Slider(ElevationTool::Cliffs),
        _ => return None,
    })
}

pub(crate) fn terrain_control(role: &str) -> Option<TerrainRow> {
    Some(match role.strip_prefix("terrain.")? {
        "terrain_button" => TerrainRow::Radio(TerrainPaintMode::Terrain),
        "mountains_button" => TerrainRow::Radio(TerrainPaintMode::Bulldozer),
        "type_list" => TerrainRow::Types,
        "type_label" => TerrainRow::TypeLabel,
        "color_list" => TerrainRow::Colours,
        "color_label" => TerrainRow::ColourLabel,
        "bitmap" => TerrainRow::Preview,
        _ => return None,
    })
}

fn unit_filter(role: &str) -> Option<UnitFilter> {
    Some(match role.strip_prefix("units.")? {
        "world_button" => UnitFilter::World,
        "players_button" => UnitFilter::Players,
        "alpha_sort_button" => UnitFilter::Sort(UnitSort::Alpha),
        "epoch_sort_button" => UnitFilter::Sort(UnitSort::Epoch),
        "family_sort_button" => UnitFilter::Sort(UnitSort::Family),
        _ => return None,
    })
}

fn unit_palette(role: &str) -> Option<UnitPalette> {
    Some(match role.strip_prefix("units.")? {
        "land_button" => UnitPalette::Land,
        "air_button" => UnitPalette::Air,
        "naval_button" => UnitPalette::Naval,
        "structures_button" => UnitPalette::Structures,
        "heroes_button" => UnitPalette::Heroes,
        "resources_button" => UnitPalette::Resources,
        _ => return None,
    })
}

/// Where the editor draws a control of its own. None for one that this editor does not have: it draws no undo and
/// redo buttons, and no title above the unit list.
pub(crate) fn role_area(role: &str) -> Option<Area> {
    if let Some(row) = map_control(role) {
        return Some(Area::of_bounds(row.bounds()));
    }
    if let Some(row) = elevation_control(role) {
        let [left, top, width, height] = row.bounds();
        return Some(Area::new(left, top, width, height));
    }
    if let Some(row) = terrain_control(role) {
        return Some(Area::of_bounds(row.bounds()));
    }
    if let Some(palette) = unit_palette(role) {
        let at = UnitPalette::ALL.into_iter().position(|p| p == palette)?;
        return Some(Area::new(at as f32 * 35.0, 0.0, 37.0, 25.0));
    }
    let icon = |left: u32| Some(Area::new(left as f32, 735.0, 32.0, 32.0));
    let tab = |page: EditorPage| icon(page as u32 * 44);
    let tool = |action: ToolbarAction| {
        let button = TOOLBAR_BUTTONS.iter().find(|button| button.action == action)?;
        let [x, y] = button.origin();
        Some(Area::new(x as f32, y as f32, 32.0, 32.0))
    };
    match role {
        "editor.mini_map" => {
            let [left, top, right, bottom] = MINIMAP_RECT;
            Some(Area::new(left, top, right - left, bottom - top))
        }
        "editor.player_list" => Some(Area::new(0.0, 72.0, 140.0, 19.0)),
        "editor.load_button" => tool(ToolbarAction::Load),
        "editor.save_button" => tool(ToolbarAction::Save),
        "editor.quick_load_button" => tool(ToolbarAction::QuickLoad),
        "editor.quick_save_button" => tool(ToolbarAction::QuickSave),
        "editor.test_button" => tool(ToolbarAction::Test),
        "editor.exit_button" => tool(ToolbarAction::MenuExit),
        "editor.civ_builder_button" => icon(CIV_LEFT),
        "editor.map_tab" => tab(EditorPage::Map),
        "editor.elevation_tab" => tab(EditorPage::Elevation),
        "editor.terrain_tab" => tab(EditorPage::Terrain),
        "editor.units_tab" => tab(EditorPage::Units),
        "editor.triggers_tab" => tab(EditorPage::Triggers),
        "editor.players_tab" => tab(EditorPage::Players),
        "editor.instructions_tab" => tab(EditorPage::Instructions),
        "units.world_button" => Some(Area::new(0.0, 30.0, 140.0, 20.0)),
        "units.players_button" => Some(Area::new(0.0, 51.0, 140.0, 20.0)),
        "units.sort_label" => Some(Area::new(145.0, 30.0, 67.0, 16.0)),
        "units.alpha_sort_button" => Some(Area::new(145.0, 47.0, 67.0, 20.0)),
        "units.epoch_sort_button" => Some(Area::new(145.0, 68.0, 67.0, 20.0)),
        "units.family_sort_button" => Some(Area::new(145.0, 89.0, 67.0, 20.0)),
        "units.unit_list" => Some(Area::new(0.0, 125.0, 212.0, 481.0)),
        "units.cargo_list" => Some(Area::new(260.0, 633.0, 225.0, 99.0)),
        "units.remove_cargo_button" => Some(Area::new(486.0, 707.0, 100.0, 25.0)),
        "units.rotation" => Some(Area::new(500.0, 633.0, 50.0, 50.0)),
        _ => None,
    }
}

/// What the editor and its mods' controls show: all that a handler can ask for, and cheap to copy.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct EditorValues {
    map: Arc<MapDraft>,
    map_mode: MapMode,
    elevation: ElevationState,
    terrain: TerrainSelection,
    unit_filters: UnitFilters,
    unit_palette: UnitPalette,
    player: usize,
    unit_line: Option<usize>,
    cargo_line: Option<usize>,
    mods: Arc<ModPanel>,
}

impl EditorValues {
    pub(crate) fn of(model: &EditorModel) -> EditorValues {
        EditorValues {
            map: model.map.clone(),
            map_mode: model.map_mode,
            elevation: model.elevation,
            terrain: model.terrain,
            unit_filters: model.unit_filters,
            unit_palette: model.unit_palette,
            player: model.player_selector.index(),
            unit_line: model.unit_classes.selected,
            cargo_line: model.cargo.selected,
            mods: model.mods.clone(),
        }
    }

    pub(crate) fn value(&self, control: &ControlName) -> Option<ControlValue> {
        match control {
            ControlName::Own(role) => self.own_value(role),
            ControlName::Mods { of, name } => self.mods.value(*of, name),
        }
    }

    /// What a control of the editor's own shows: None for one that shows no value.
    fn own_value(&self, role: &str) -> Option<ControlValue> {
        let line = |line: Option<usize>| line.map(|line| ControlValue::Whole(line as i64));
        let mut none = |_| String::new();
        if let Some(row) = map_control(role) {
            return match row {
                MapRow::Mode(mode) => Some(ControlValue::YesNo(mode == self.map_mode)),
                MapRow::Choice(_) => line(row.value(&self.map, &mut none).2),
                MapRow::Edit(_) => Some(ControlValue::Text(row.value(&self.map, &mut none).0)),
                _ => None,
            };
        }
        if let Some(row) = elevation_control(role) {
            return match row {
                ElevationRow::Radio(tool) => Some(ControlValue::YesNo(self.elevation.tool == tool)),
                ElevationRow::Slider(tool) => Some(ControlValue::Whole(self.elevation.position(tool).into())),
                _ => None,
            };
        }
        if let Some(row) = terrain_control(role) {
            return match row {
                TerrainRow::Radio(mode) => Some(ControlValue::YesNo(self.terrain.mode == mode)),
                TerrainRow::Types => line(self.terrain.kind.map(|kind| kind as usize)),
                TerrainRow::Colours => line(self.terrain.colour.map(|colour| colour as usize)),
                _ => None,
            };
        }
        if let Some(filter) = unit_filter(role) {
            return Some(ControlValue::YesNo(filter.checked(self.unit_filters)));
        }
        if let Some(palette) = unit_palette(role) {
            return Some(ControlValue::YesNo(self.unit_palette == palette));
        }
        match role {
            "editor.player_list" => line(Some(self.player)),
            "units.unit_list" => line(self.unit_line),
            "units.cargo_list" => line(self.cargo_line),
            _ => None,
        }
    }
}

/// What the handlers asked of one editor, and the mod that holds its new map back. The editor has it, and hands it to the
/// other threads with its view, since handlers run there too. The lock is held only for one entry, and nothing is
/// called under it.
#[derive(Clone, Debug, Default)]
pub(crate) struct Requests(Arc<Mutex<Waiting>>);

#[derive(Debug, Default)]
struct Waiting {
    asked: Vec<EditorRequest>,
    held_by: Option<usize>,
}

/// The same editor's.
impl PartialEq for Requests {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Requests {
    /// Whether the editor will do it: only the mod that holds the new map back may have it made.
    pub(crate) fn add(&self, request: EditorRequest) -> bool {
        let mut waiting = self.0.lock();
        if let EditorRequest::CreateMap { of } = request {
            if waiting.held_by != Some(of) {
                return false;
            }
            waiting.held_by = None;
        }
        waiting.asked.push(request);
        true
    }

    pub(crate) fn take(&self) -> Vec<EditorRequest> {
        std::mem::take(&mut self.0.lock().asked)
    }

    pub(crate) fn hold_map(&self, by: Option<usize>) {
        self.0.lock().held_by = by;
    }
}

#[cfg(test)]
#[path = "editor_mods_tests.rs"]
mod tests;

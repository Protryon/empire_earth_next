//! Editor state shared by the live form, the presentation layer and the scripted editor.
//! Control handles stay on the form.

use super::*;

/// Brush state shared across terrain, elevation, trigger areas and the graphics pass.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct EditorBrush {
    pub size: u32,
    pub shown: bool,
    pub centered: bool,
    /// Left, top, right, bottom in map coordinates.
    pub rect: [f32; 4],
}

impl EditorBrush {
    pub(crate) fn highlight(&mut self, x: f32, y: f32, centered: bool) {
        self.rect = crate::editor::editor_brush::highlight(x, y, self.size, centered);
        self.centered = centered;
    }
}

/// Control callbacks may retain the editor state while the form releases its controls.
/// This contains only model data. The model never owns the controls or their handles. Give the edit back before
/// calling anything that can come back to the editor.
#[derive(Clone, Debug, Default)]
pub(crate) struct SharedEditorModel(std::rc::Rc<RefCell<EditorModel>>);

impl SharedEditorModel {
    pub(crate) fn edit(&self) -> RefMut<'_, EditorModel> {
        self.0.borrow_mut()
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct EditorModel {
    pub brush: EditorBrush,
    pub game_options: crate::editor::editor_players::options::GameOptions,
    pub diplomacy: crate::editor::editor_players::DiplomacyGrid,
    pub display_epochs: bool,
    pub tech_lists: crate::editor::editor_players::tech::Lists,
    pub tech_filter: crate::editor::editor_players::TechFilter,
    pub player_page: crate::editor::editor_players::PlayerPage,
    pub player_identities: [crate::editor::editor_players::PlayerIdentity; 17],
    pub player_civs: [crate::editor::editor_players::civs::Civilization; 17],
    pub player_engines: [crate::editor::editor_players::engine::EngineChoice; 17],
    pub epoch_titles: std::sync::Arc<[u32]>,
    pub player_epochs: [crate::editor::editor_players::epochs::EpochRange; 17],
    pub player_resources: [crate::editor::editor_players::RowResources; 17],
    pub player_checks: [crate::editor::editor_players::RowChecks; 17],
    pub player_selector: crate::editor::editor_players::PlayerSelector,
    pub player_updates: crate::editor::editor_players::PlayerUpdates,
    pub player_counts: crate::editor::editor_players::PlayerCounts,
    pub player_headings: crate::editor::editor_players::PlayerHeadings,
    pub unit_start: Option<u32>,
    pub unit_state: crate::editor::editor_unit::UnitState,
    pub unit_status: std::sync::Arc<crate::editor::editor_unit::status::UnitStatus>,
    pub cargo: crate::editor::editor_unit::classes::Cargo,
    pub unit_classes: crate::editor::editor_unit::classes::UnitClasses,
    pub unit_filters: crate::editor::editor_unit::UnitFilters,
    pub unit_palette: crate::editor::editor_unit::UnitPalette,
    pub unit_rotation: crate::editor::editor_unit::UnitRotation,
    /// First logical form index of the iced brush rows, when they replace toolkit controls.
    pub brush_start: Option<u32>,
    pub elevation_start: Option<u32>,
    pub elevation: crate::editor::editor_elevation::ElevationState,
    pub terrain_start: Option<u32>,
    pub terrain_centered: bool,
    pub terrain_active: bool,
    pub terrain_preview: Option<crate::editor::editor_terrain::Preview>,
    pub terrain: crate::editor::editor_terrain::TerrainSelection,
    pub map_start: Option<u32>,
    pub instructions: std::sync::Arc<crate::editor::editor_instructions::Instructions>,
    pub map: std::sync::Arc<crate::editor::editor_map::MapDraft>,
    pub map_elevation: Option<crate::editor::editor_map::MapElevation>,
    pub map_mode: crate::editor::editor_map::MapMode,
    /// The last fifteen logical rows belong to the tab strip, toolbar and Hide UI toggle.
    pub toolbar_start: Option<u32>,
    pub viewport: EditorViewport,
    pub minimap_visible: bool,
    pub status: EditorStatus,
    pub help: EditorHelp,
    pub current_tab: EditorPage,
    pub entity_group: u32,
    pub cargo_units: isize,
    pub entity_group_enabled: bool,
    pub b2b1: bool,
    pub b2b2: bool,
    pub switching: bool,
    pub suspended: bool,
    pub ui_hidden: bool,
    pub was_ui_hidden: bool,
    pub exit_after_save: bool,
    pub saved_view: [f32; 4],
    /// Selected trigger sub-screen (trigger, condition, effect, object or area) after the tab has been built.
    pub trigger_screen: Option<crate::editor::editor_tsubs::TriggerSubScreen>,
    pub trigger_screen_enabled: bool,
    pub trigger_rows: crate::editor::editor_trigger::TriggerRows,
    pub trigger_statement: Option<crate::editor::editor_trigger::TriggerStatement>,
    pub trigger_options: crate::editor::editor_trigger::TriggerOptions,
    pub trigger_draft: crate::editor::editor_tscreen::TriggerDraft,
    pub trigger_entries: crate::editor::editor_tscreen::TriggerEntries,
    pub trigger_toolbar: crate::editor::editor_tscreen::TriggerToolbar,
    pub object_fields: crate::editor::editor_object::ObjectFields,
    pub trigger_types: crate::editor::editor_subscreens::TriggerTypes,
    pub unit_command: crate::input::command_units::gesture::Gesture,
    pub unit_selection: crate::editor::editor_object::selection::Selection,
    pub object_selection: crate::editor::editor_object::selection::Selection,
    pub object_mode: crate::editor::editor_object::ObjectMode,
    pub trigger_area: crate::editor::editor_area::TriggerArea,
    pub panel: [f32; 4],
    /// The mods' rows and controls.
    pub mods: std::sync::Arc<crate::editor::editor_mods::ModPanel>,
}

/// A completed load hides the status while retaining the last text for label queries.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct EditorStatus {
    pub text: String,
    pub visible: bool,
}

impl EditorStatus {
    pub(crate) fn set(&mut self, bytes: &[u8]) {
        self.visible = !bytes.is_empty();
        if self.visible {
            self.text = String::from_utf8_lossy(bytes).into_owned();
        }
    }
}

/// Hide UI changes the viewport asynchronously. Keep the requested state separate from
/// the applied state so a second click before delivery reverses the first request.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct EditorViewport {
    pub hide_requested: bool,
    width: Option<f32>,
}

impl EditorViewport {
    pub(crate) fn enter_triggers(&mut self, width: f32) {
        self.width = Some(width);
        self.hide_requested = false;
    }

    pub(crate) fn request(&mut self, hide: bool) -> Option<[f32; 4]> {
        if self.hide_requested == hide {
            return None;
        }
        self.hide_requested = hide;
        // Scripts can activate Hide UI before the trigger tab first supplies its views.
        Some(self.width.map_or([0.0; 4], |width| [0.0, 0.0, width, if hide { 606.0 } else { 447.0 }]))
    }
}

impl EditorModel {
    pub(crate) fn instructions_mut(&mut self) -> &mut crate::editor::editor_instructions::Instructions {
        std::sync::Arc::make_mut(&mut self.instructions)
    }

    pub(crate) fn map_mut(&mut self) -> &mut crate::editor::editor_map::MapDraft {
        std::sync::Arc::make_mut(&mut self.map)
    }

    /// Numbered editor groups exposed by the scenario editor replay. The toolbar
    /// remains available across tabs. Only one player page and one trigger
    /// detail page can be enabled at a time.
    pub(crate) fn group_enabled(&self, group: u32) -> bool {
        use crate::editor::editor_players::PlayerPage;
        match group {
            0 => true,
            4 | 5 | 8 => {
                let page = match self.player_page {
                    PlayerPage::Tech => 5,
                    PlayerPage::Options => 8,
                    _ => 4,
                };
                self.entity_group_enabled && self.entity_group == 4 && page == group
            }
            9..=13 => self.trigger_screen_enabled && self.trigger_screen.is_some_and(|page| page.group() == group),
            14 => self.entity_group_enabled && self.entity_group == group && !self.ui_hidden,
            _ => group < EDITOR_GROUP_COUNT && self.entity_group_enabled && self.entity_group == group,
        }
    }

    pub(super) fn enable_group(&mut self, flag: u32) {
        self.entity_group_enabled = true;
        self.entity_group = flag;
    }
}

/// Tooltips keep their fitted size while hidden. Only the next hover starts a new timer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct EditorHelp {
    pub pointer: [i32; 2],
    pub(super) resource: Option<i64>,
    pub(super) effect_control: Option<u32>,
    pub text: String,
    pub lines: Vec<String>,
    pub rect: [i32; 4],
    pub visible: bool,
    due: Option<u64>,
}

impl Default for EditorHelp {
    fn default() -> Self {
        Self {
            pointer: [0; 2],
            resource: None,
            effect_control: None,
            text: String::new(),
            lines: Vec::new(),
            rect: [0, 0, ee_base::plat_ui::label_fit::TEXT_LABEL_MARGIN as i32, 0],
            visible: false,
            due: None,
        }
    }
}

impl EditorHelp {
    pub(crate) fn hover(&mut self, bytes: &[u8], delay_ms: u32, now: u64) {
        if bytes.is_empty() {
            self.visible = false;
            self.due = None;
            return;
        }
        if delay_ms != 0 || self.due.is_none() {
            self.due = Some(now.saturating_add(delay_ms.into()));
            self.visible = false;
        }
        let text = String::from_utf8_lossy(bytes);
        if self.text != text {
            self.text = text.into_owned();
            self.lines.clear();
            self.visible = false;
        }
    }

    pub(crate) fn ready(&self, now: u64) -> bool {
        self.due.is_some_and(|due| now >= due)
    }
}

#[test]
fn tooltip_refresh_retains_deadline_and_a_new_control_restarts_it() {
    let mut help = EditorHelp::default();
    help.hover(b"Change", 600, 100);
    help.hover(b"Changed", 0, 350);
    assert!(!help.ready(699));
    assert!(help.ready(700));
    help.visible = true;
    help.hover(b"Changed", 600, 710);
    assert!(!help.visible);
    assert!(!help.ready(1309));
    assert!(help.ready(1310));
    help.hover(b"", 0, 1320);
    assert!(!help.ready(u64::MAX));
    assert_eq!(help.text, "Changed");
}

impl EditorModel {
    pub(crate) fn player_slider(
        &mut self,
        field: crate::editor::editor_players::SliderField,
    ) -> &mut crate::editor::editor_players::options::PlayerSlider {
        use crate::editor::editor_players::SliderField;
        match field {
            SliderField::UnitLimit => &mut self.game_options.population,
            SliderField::Wonders => &mut self.game_options.wonders,
            SliderField::Citizens { row } => &mut self.player_checks[row].citizens,
        }
    }
}

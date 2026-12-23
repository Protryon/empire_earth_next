//! Live model and action adapters for the scenario editor shell, sub-screens, and triggers editor.

#[cfg(not(test))]
use super::super::{editor_subscreens, hud};
use super::super::{editor_triggers, scenario_editor};
#[cfg(not(test))]
use super::hud::live_minimap;
#[cfg(not(test))]
use crate::editor::editor_groups::EditorPage;
#[cfg(not(test))]
use crate::ui_runtime::world_form::FormKey;

use scenario_editor::ToolbarCommand;

#[cfg(not(test))]
fn dispatch_toolbar(command: ToolbarCommand, sim_world: &mut ee_sim::World) {
    use crate::editor::editor_form_ffi::{editor_snapshot, quick_file, select_page, show_panels};
    match command {
        ToolbarCommand::Tab(page) => select_page(page, sim_world),
        ToolbarCommand::TogglePanels => show_panels(editor_snapshot().viewport.hide_requested),
        ToolbarCommand::QuickFile(command) => quick_file(command, sim_world),
    }
}

/// Registry key for the active editor model, resolved while the world lock is held.
#[cfg(not(test))]
fn editor_key() -> Option<FormKey> {
    crate::ui_runtime::ui_objects::editor_form()
}

#[cfg(not(test))]
fn editor_size() -> (f32, f32) {
    crate::editor::editor_form_ffi::editor_bounds().map(|r| (r.width(), r.height())).unwrap_or((1024.0, 768.0))
}

/// Fit once when a hover matures. The popup stays at that position until the hover changes.
#[cfg(not(test))]
fn read_help_popup() -> Option<editor_subscreens::help::HelpPopup> {
    use crate::editor::editor_form_ffi;
    use crate::iced_ui::toolkit_text::{ControlFont, ToolkitFont};
    use ee_base::plat_ui::label_fit::{fit_block, help_popup_location, location_rects};
    use ee_base::plat_ui::rect::{UiPoint, UiRect};

    let now = ee_base::plat_core::time::milliseconds64();
    let form = editor_key();
    let mut active = None;
    editor_form_ffi::update_model(form, |state| {
        if state.help.ready(now) {
            active = Some(state.help.clone());
        }
    });
    let mut help = active?;
    if !help.visible {
        let font = ControlFont::global(crate::gamecpp::startup::FONT_U531934);
        let font = ToolkitFont::new(font.face, font.px, font.bold)?;
        let (_, text_rect) = location_rects(UiRect::new(0.0, 0.0, 399.0, 399.0), 0, false);
        let lines = font.wrap(&help.text, text_rect.width());
        let width = lines.iter().map(|line| font.measure(line)).max()?;
        let height = font.line_height() * lines.len() as i32;
        let label = fit_block(UiPoint::default(), width as f32, height as f32);
        let [x, y] = help.pointer;
        let at = help_popup_location(UiPoint { x: x as f32, y: y as f32 }, label, editor_form_ffi::editor_bounds()?);
        let (x, y) = (at.x as i32, at.y as i32);
        editor_form_ffi::update_model(form, |state| {
            if state.help == help {
                help.rect = [x, y, x + label.width() as i32, y + label.height() as i32];
                help.lines = lines;
                help.visible = true;
                state.help = help.clone();
            }
        });
    }
    help.visible.then(|| editor_subscreens::help::HelpPopup::new(help.rect, help.text))?
}

/// A model transition starts the timer once per target, even when neighbouring controls share help text.
#[cfg(not(test))]
fn pointer_at(x: i32, y: i32) {
    use crate::editor::editor_form_ffi;
    let mut changed = None;
    editor_form_ffi::update_model(editor_key(), |state| changed = state.move_pointer(x, y));
    if let Some(target) = changed {
        let text = target.and_then(crate::hud::hud_direct::resource_string).unwrap_or_default();
        editor_form_ffi::record_help(text, 600);
    }
}

#[cfg(not(test))]
struct LiveScenarioEditorHost(Option<FormKey>);

#[cfg(not(test))]
impl scenario_editor::ScenarioEditorHost for LiveScenarioEditorHost {
    fn string(&mut self, id: u32) -> String {
        crate::hud::hud_direct::resource_string(id as i64)
            .map(|b| String::from_utf8_lossy(b).into_owned())
            .unwrap_or_default()
    }

    fn label_text(&mut self, control: u32) -> String {
        if let Some(row) = crate::editor::editor_elevation::ElevationRow::from_id(control) {
            return row.text(crate::editor::editor_form_ffi::editor_snapshot().elevation, |id| self.string(id));
        }
        match control {
            crate::editor::editor_form::HELP_ID => crate::editor::editor_form_ffi::editor_snapshot().help.text,
            crate::editor::editor_form::STATUS_ID => crate::editor::editor_form_ffi::editor_snapshot().status.text,
            _ => String::new(),
        }
    }

    fn list_lines(&mut self, control: u32) -> Vec<String> {
        if control == scenario_editor::CTL_UNIT_LIST {
            return crate::editor::editor_form_ffi::unit_classes(self.0).labels.to_vec();
        }
        if control == scenario_editor::CTL_PLAYER_COMBO {
            return crate::editor::editor_form_ffi::player_selector(self.0).labels(|id| self.string(id));
        }
        Vec::new()
    }

    fn list_selection(&mut self, control: u32) -> Option<usize> {
        if control == scenario_editor::CTL_UNIT_LIST {
            return crate::editor::editor_form_ffi::unit_classes(self.0).selected;
        }
        use scenario_editor::{CTL_TERRAIN_COLOR_LIST, CTL_TERRAIN_TYPE_LIST};
        match control {
            CTL_TERRAIN_TYPE_LIST => {
                crate::editor::editor_form_ffi::editor_snapshot().terrain.kind.map(|row| row as usize)
            }
            CTL_TERRAIN_COLOR_LIST => {
                crate::editor::editor_form_ffi::editor_snapshot().terrain.colour.map(|row| row as usize)
            }
            scenario_editor::CTL_PLAYER_COMBO => crate::editor::editor_form_ffi::player_selector(self.0).selected,
            _ => None,
        }
    }

    fn is_checked(&mut self, control: u32) -> bool {
        if control == scenario_editor::CTL_HIDE_UI_CHECKBOX {
            return !crate::editor::editor_form_ffi::editor_snapshot().viewport.hide_requested;
        }
        if let Some(mode) = crate::editor::editor_map::MapMode::from_radio(control) {
            return crate::editor::editor_form_ffi::editor_snapshot().map_mode == mode;
        }
        if let Some(mode) = scenario_editor::TerrainPaintMode::from_radio(control) {
            return crate::editor::editor_form_ffi::editor_snapshot().terrain.mode == mode;
        }
        if let Some(tool) = scenario_editor::ElevationTool::from_radio(control) {
            return crate::editor::editor_form_ffi::editor_snapshot().elevation.tool == tool;
        }
        false
    }

    fn map_mode(&mut self) -> crate::editor::editor_map::MapMode {
        crate::editor::editor_form_ffi::editor_snapshot().map_mode
    }

    fn is_visible(&mut self, control: u32) -> bool {
        if control == scenario_editor::CTL_HIDE_UI_CHECKBOX {
            return crate::editor::editor_form_ffi::editor_snapshot().current_tab == EditorPage::Triggers;
        }
        false
    }

    fn slider_value(&mut self, control: u32) -> Option<i32> {
        let elevation = crate::editor::editor_form_ffi::editor_snapshot().elevation;
        (elevation.tool.slider() == control).then(|| elevation.value())
    }

    fn unit_status(&mut self) -> std::sync::Arc<crate::editor::editor_unit::status::UnitStatus> {
        crate::editor::editor_form_ffi::unit_status(self.0)
    }
    fn cargo(&mut self) -> crate::editor::editor_unit::classes::Cargo {
        crate::editor::editor_form_ffi::cargo(self.0)
    }
    fn unit_filters(&mut self) -> crate::editor::editor_unit::UnitFilters {
        crate::editor::editor_form_ffi::unit_filters(self.0)
    }
    fn unit_palette(&mut self) -> crate::editor::editor_unit::UnitPalette {
        crate::editor::editor_form_ffi::unit_palette(self.0)
    }

    fn active_page(&mut self) -> EditorPage {
        crate::editor::editor_form_ffi::editor_snapshot().current_tab
    }

    fn brush_size(&mut self) -> usize {
        crate::editor::editor_form_ffi::editor_snapshot().brush.size as usize
    }

    fn terrain_entries(&mut self) -> Vec<(String, String)> {
        crate::editor::editor_terrain_ffi::active_tab().map(|tab| tab.entries.clone()).unwrap_or_default()
    }

    fn terrain_thumbnails(&mut self) -> std::sync::Arc<[Option<iced_core::image::Handle>]> {
        crate::editor::editor_terrain_ffi::active_tab().map(|tab| tab.previews.clone()).unwrap_or_default()
    }
    fn terrain_preview(&mut self) -> Option<iced_core::image::Handle> {
        crate::editor::editor_form_ffi::editor_snapshot().terrain_preview.map(|preview| preview.image)
    }
    fn terrain_color_ramps(&mut self) -> Vec<Vec<[f32; 3]>> {
        crate::editor::editor_terrain_ffi::active_tab().map(|tab| tab.ramps.clone()).unwrap_or_default()
    }

    fn minimap(&mut self, rect_w: f32, rect_h: f32) -> hud::MinimapSnapshot {
        live_minimap(editor_size(), rect_w, rect_h)
    }

    fn mods(&mut self) -> std::sync::Arc<crate::editor::editor_mods::ModPanel> {
        crate::editor::editor_form_ffi::mod_panel(self.0)
    }

    fn trigger_entries(&mut self) -> crate::editor::editor_tscreen::TriggerEntries {
        crate::editor::editor_form_ffi::editor_snapshot().trigger_entries
    }

    fn map_controls(&mut self) -> Vec<editor_triggers::DetailControl> {
        let model = crate::editor::editor_form_ffi::editor_snapshot();
        scenario_editor::map::controls(&model.map, model.map_mode, |id| self.string(id))
    }

    fn slider_thumb(&mut self, control: u32) -> Option<[i32; 4]> {
        let elevation = crate::editor::editor_form_ffi::editor_snapshot().elevation;
        (elevation.tool.slider() == control).then(|| elevation.thumb())
    }

    fn help_popup(&mut self) -> Option<editor_subscreens::help::HelpPopup> {
        read_help_popup()
    }

    fn list_scroll(&mut self, control: u32) -> Option<editor_subscreens::scroll::ListScroll> {
        if control == scenario_editor::CTL_UNIT_LIST {
            let classes = crate::editor::editor_form_ffi::unit_classes(self.0);
            return Some(editor_subscreens::scroll::ListTrack::CLASSES.window(classes.top, classes.ids.len()));
        }
        if matches!(control, scenario_editor::CTL_TERRAIN_TYPE_LIST | scenario_editor::CTL_TERRAIN_COLOR_LIST) {
            let tab = crate::editor::editor_terrain_ffi::active_tab()?;
            let total =
                if control == scenario_editor::CTL_TERRAIN_TYPE_LIST { tab.entries.len() } else { tab.ramps.len() };
            let selection = crate::editor::editor_form_ffi::editor_snapshot().terrain;
            return Some(scenario_editor::terrain_scroll::window(&selection, control, total));
        }
        None
    }

    fn unit_rotation(&mut self) -> u32 {
        crate::editor::editor_form_ffi::unit_rotation(self.0).index()
    }
}

#[cfg(not(test))]
pub(crate) fn read_scenario_editor_snapshot() -> scenario_editor::Snapshot {
    scenario_editor::Snapshot::read(&mut LiveScenarioEditorHost(editor_key()))
}

#[cfg(not(test))]
fn dispatch_editor_minimap(input: scenario_editor::EditorMinimapInput, sim_world: &ee_sim::World) {
    use crate::editor::editor_form::MINIMAP_BORDER;
    use crate::hud::mini_map_calls::{hud_target, HudTarget};
    let Some(manager) = crate::ui_runtime::ui_objects::manager() else { return };
    let Some(map) = manager.owner.minimap.latest() else { return };
    match hud_target(
        &mut crate::ui_host::game_cpp::Ffi,
        Some(&map.pixel_to_map),
        &manager.owner.minimap.layout().bounds,
        input.event,
        input.size_fraction,
        MINIMAP_BORDER,
        sim_world,
    ) {
        Some(HudTarget::Queued(action)) => crate::commands::runtime::post_minimap(action),
        Some(HudTarget::Flare { x, y }) => {
            crate::ui_host::ui14a_direct::mm_send_flare(x, y);
            crate::rts::mouse::set_pointer(crate::rts::mouse::PointerShape::Normal);
        }
        None => {}
    }
}

#[cfg(not(test))]
pub(crate) fn dispatch_scenario_editor_action(action: scenario_editor::Action, sim_world: &mut ee_sim::World) {
    let form = editor_key();
    match action {
        scenario_editor::Action::Minimap(input) => dispatch_editor_minimap(input, sim_world),
        scenario_editor::Action::SelectUnitFilter(filter) => {
            crate::editor::editor_form_ffi::select_unit_filter(form, filter, sim_world);
        }
        scenario_editor::Action::SelectUnitPalette(palette) => {
            crate::editor::editor_form_ffi::select_unit_palette(form, palette, sim_world);
        }
        scenario_editor::Action::SelectElevationTool(tool) => {
            crate::editor::editor_form_ffi::update_model(form, |m| m.elevation.select(tool));
        }
        scenario_editor::Action::ShowTriggerTab(page) => {
            crate::editor::editor_tabsx::show_trigger_tab(form, page.tab_control_id(), sim_world);
        }
        scenario_editor::Action::ScenarioEvent(event) => {
            crate::editor::scenario_editor_ffi::dispatch(form, event, sim_world);
        }
        scenario_editor::Action::ChooseEntry(row) => {
            crate::editor::editor_tabsx::choose_trigger_entry(form, row, sim_world)
        }
        scenario_editor::Action::Toolbar(command) => dispatch_toolbar(command, sim_world),
        scenario_editor::Action::TriggerControl(control) => {
            if let Some(mode) = crate::editor::editor_map::MapMode::from_radio(control) {
                crate::editor::editor_form_ffi::select_map_mode(form, mode);
                return;
            }
            if control == scenario_editor::CTL_MAP_CREATE {
                crate::editor::editor_map_ffi::create_from_model(sim_world);
                return;
            }
            if let Some(mode) = scenario_editor::TerrainPaintMode::from_radio(control) {
                crate::editor::editor_form_ffi::update_model(form, |model| model.terrain.mode = mode);
                return;
            }
            use crate::editor::editor_brush::BrushRow;
            if let Some(BrushRow::Preset(size)) = BrushRow::from_id(control) {
                crate::editor::editor_form_ffi::update_model(form, |model| model.brush.size = size);
            }
        }
        scenario_editor::Action::ModControl { at, change } => {
            crate::mods::editor::control_changed(form, at, change, sim_world);
        }
        scenario_editor::Action::RemoveCargo => crate::ui_host::ui15a_direct::remove_cargo(form, sim_world),
        scenario_editor::Action::SelectListLine { control, line } => {
            if control == scenario_editor::CTL_CARGO_LIST {
                return crate::editor::editor_form_ffi::update_model(form, |state| state.cargo.select(line as usize));
            }
            if control == scenario_editor::CTL_UNIT_LIST {
                return crate::editor::editor_form_ffi::select_unit_class(form, line as usize, sim_world);
            }
            if matches!(control, scenario_editor::CTL_TERRAIN_TYPE_LIST | scenario_editor::CTL_TERRAIN_COLOR_LIST) {
                crate::editor::editor_terrain_ffi::pick_terrain(
                    line,
                    control == scenario_editor::CTL_TERRAIN_COLOR_LIST,
                    sim_world,
                );
            }
        }
        scenario_editor::Action::CommitComboLine { control, line } => {
            if control == scenario_editor::CTL_PLAYER_COMBO {
                return crate::editor::editor_form_ffi::choose_player(line, sim_world);
            }
            if scenario_editor::MAP_TAB_CONTROLS.contains(&(control, editor_triggers::DetailControlKind::Combo)) {
                crate::editor::editor_form_ffi::update_model(form, |m| m.map_mut().pick(control, line));
            }
        }
        scenario_editor::Action::SetEditText { control, text } => {
            crate::editor::editor_form_ffi::update_model(form, |m| m.map_mut().edit(control, text));
        }
        scenario_editor::Action::SliderDragTo { control, y, .. } => {
            crate::editor::editor_form_ffi::update_model(form, |m| m.elevation.drag(control, y));
        }
        scenario_editor::Action::ListScroll(call) => {
            if call.control() == scenario_editor::CTL_CARGO_LIST {
                return crate::editor::editor_form_ffi::update_model(form, |state| {
                    let cargo = &mut state.cargo;
                    cargo.top = editor_subscreens::scroll::ListTrack::CARGO.scroll(cargo.top, cargo.ids.len(), &call);
                });
            }
            if call.control() == scenario_editor::CTL_UNIT_LIST {
                return crate::editor::editor_form_ffi::update_model(form, |model| {
                    let list = &mut model.unit_classes;
                    list.top = editor_subscreens::scroll::ListTrack::CLASSES.scroll(list.top, list.ids.len(), &call);
                });
            }
            if let Some(tab) = crate::editor::editor_terrain_ffi::active_tab() {
                let counts = [tab.entries.len(), tab.ramps.len()];
                crate::editor::editor_form_ffi::update_model(form, |model| {
                    scenario_editor::terrain_scroll::scroll(&mut model.terrain, &call, counts);
                });
            }
        }
        scenario_editor::Action::PointerAt { x, y } => pointer_at(x, y),
        scenario_editor::Action::RotateStep(step) => {
            let input = crate::editor::editor_unit::RotationInput::Step(step);
            if let Some(form) = form {
                crate::editor::editor_unit_ffi::rotate(form, input, sim_world);
            }
        }
        scenario_editor::Action::SliderReleaseAt { control, y, .. } => {
            crate::editor::editor_form_ffi::update_model(form, |m| m.elevation.page(control, y));
        }
        scenario_editor::Action::SelectPlayer(idx) => {
            // This action is followed by the editor's new-player event.
            crate::editor::editor_form_ffi::update_model(form, |state| {
                state.player_selector.select(idx);
            });
        }
    }
}

#[cfg(not(test))]
impl editor_subscreens::EditorSubscreensHost for LiveScenarioEditorHost {
    fn string(&mut self, id: u32) -> String {
        <Self as scenario_editor::ScenarioEditorHost>::string(self, id)
    }

    fn label_text(&mut self, control: u32) -> String {
        if (editor_subscreens::CTL_INSTR_MAP_LABEL..=editor_subscreens::CTL_INSTR_LOCALIZATION).contains(&control)
            || control == editor_subscreens::CTL_INSTR_HISTORY
        {
            let draft = crate::editor::editor_form_ffi::instructions(self.0);
            return draft.field(control).map(|s| String::from_utf8_lossy(s).into_owned()).unwrap_or_default();
        }
        if let Some(id) = control.checked_sub(1).filter(|&id| crate::editor::editor_players::citizens_row(id).is_some())
        {
            return crate::editor::editor_form_ffi::player_slider(self.0, id)
                .map(|s| s.value.to_string())
                .unwrap_or_default();
        }
        if let Some(player) = crate::editor::editor_players::PlayerIdentity::name_row(control) {
            return crate::editor::editor_form_ffi::player_identity(self.0, player).text().into_owned();
        }
        if let Some(field) = crate::editor::editor_players::PlayerResource::by_id(control) {
            return crate::editor::editor_form_ffi::player_resource(self.0, field).1;
        }
        if let Some(row) = crate::editor::editor_map::MapRow::from_id(control) {
            let draft = crate::editor::editor_form_ffi::editor_snapshot().map;
            return row.value(&draft, &mut |id| self.string(id)).0;
        }
        <Self as scenario_editor::ScenarioEditorHost>::label_text(self, control)
    }

    fn list_lines(&mut self, control: u32) -> Vec<String> {
        if let Some(i) = crate::editor::editor_instructions::media_index(control) {
            let none = self.string(20009);
            return crate::editor::editor_form_ffi::instructions(self.0).files[i].lines(none);
        }
        if control == editor_subscreens::CTL_PLAYERS_MAX_COMBO {
            let players = <Self as scenario_editor::ScenarioEditorHost>::string(
                self,
                crate::editor::editor_players::EE_SCREENS_SEPL_IDS_SE_PLAYERS,
            );
            return crate::editor::editor_form_ffi::player_counts(self.0).labels(&players);
        }
        if let Some(side) = crate::editor::editor_players::tech::Side::from_id(control) {
            return crate::editor::editor_form_ffi::technologies(self.0)
                .map(|(lists, ..)| lists[side as usize].labels.to_vec())
                .unwrap_or_default();
        }
        if let Some(row) = crate::editor::editor_players::civs::Civilization::row(control) {
            return crate::editor::editor_form_ffi::player_civ(self.0, row).labels();
        }
        if let Some(row) = crate::editor::editor_players::engine::EngineChoice::row(control) {
            return crate::editor::editor_form_ffi::player_engine(self.0, row).labels(
                crate::cp_engine::engine_menu(),
                |id| <Self as scenario_editor::ScenarioEditorHost>::string(self, id),
                crate::cp_engine::choice_name,
            );
        }
        if let Some(field) = crate::editor::editor_players::epochs::EpochField::by_id(control) {
            return crate::editor::editor_form_ffi::epoch_lines(self.0, field, |id| {
                <Self as scenario_editor::ScenarioEditorHost>::string(self, id)
            });
        }
        if crate::editor::editor_map::MapRow::from_id(control).is_some() {
            let draft = crate::editor::editor_form_ffi::editor_snapshot().map;
            return draft.choices(control, &mut |id| self.string(id)).0;
        }
        <Self as scenario_editor::ScenarioEditorHost>::list_lines(self, control)
    }

    fn list_selection(&mut self, control: u32) -> Option<usize> {
        if let Some(i) = crate::editor::editor_instructions::media_index(control) {
            return Some(crate::editor::editor_form_ffi::instructions(self.0).files[i].selection());
        }
        if control == editor_subscreens::CTL_PLAYERS_MAX_COMBO {
            return crate::editor::editor_form_ffi::player_counts(self.0).selection();
        }
        if let Some(side) = crate::editor::editor_players::tech::Side::from_id(control) {
            return crate::editor::editor_form_ffi::technologies(self.0)?.0[side as usize].selected;
        }
        if let Some(row) = crate::editor::editor_players::civs::Civilization::row(control) {
            return Some(crate::editor::editor_form_ffi::player_civ(self.0, row).index());
        }
        if let Some(row) = crate::editor::editor_players::engine::EngineChoice::row(control) {
            return Some(
                crate::editor::editor_form_ffi::player_engine(self.0, row).index(crate::cp_engine::engine_menu()),
            );
        }
        if let Some(field) = crate::editor::editor_players::epochs::EpochField::by_id(control) {
            let row = crate::editor::editor_form_ffi::player_epochs(self.0, field.row);
            return Some(field.index(row) as usize);
        }
        if crate::editor::editor_map::MapRow::from_id(control).is_some() {
            let draft = crate::editor::editor_form_ffi::editor_snapshot().map;
            return draft.choices(control, &mut |id| self.string(id)).1;
        }
        <Self as scenario_editor::ScenarioEditorHost>::list_selection(self, control)
    }

    fn is_checked(&mut self, control: u32) -> bool {
        if let Some(check) = crate::editor::editor_players::PlayerCheck::by_id(control) {
            return crate::editor::editor_form_ffi::player_check(self.0, check).1;
        }
        false
    }

    fn map_mode(&mut self) -> editor_subscreens::MapMode {
        <Self as scenario_editor::ScenarioEditorHost>::map_mode(self)
    }

    fn is_visible(&mut self, control: u32) -> bool {
        if let Some(check) = crate::editor::editor_players::PlayerCheck::by_id(control) {
            return crate::editor::editor_form_ffi::player_check(self.0, check).0;
        }
        if let Some(player) = crate::editor::editor_players::PlayerIdentity::name_row(control) {
            return crate::editor::editor_form_ffi::player_identity(self.0, player).name_shown;
        }
        if let Some(field) = crate::editor::editor_players::PlayerResource::by_id(control) {
            return crate::editor::editor_form_ffi::player_resource(self.0, field).0;
        }
        if let Some(row) = crate::editor::editor_players::civs::Civilization::row(control) {
            return crate::editor::editor_form_ffi::player_civ(self.0, row).shown;
        }
        if let Some(row) = crate::editor::editor_players::engine::EngineChoice::row(control) {
            return crate::editor::editor_form_ffi::player_engine(self.0, row).shown;
        }
        if let Some(field) = crate::editor::editor_players::epochs::EpochField::by_id(control) {
            return crate::editor::editor_form_ffi::player_epochs(self.0, field.row).shown;
        }
        if let Some(row) = crate::editor::editor_players::PlayerIdentity::color_row(control) {
            return crate::editor::editor_form_ffi::player_identity(self.0, row).title_shown;
        }
        false
    }

    fn slider_value(&mut self, control: u32) -> Option<i32> {
        crate::editor::editor_form_ffi::player_slider(self.0, control).map(|s| s.value)
    }

    fn slider_thumb(&mut self, control: u32) -> Option<[i32; 4]> {
        crate::editor::editor_form_ffi::player_slider(self.0, control).map(|s| s.thumb())
    }

    fn help_popup(&mut self) -> Option<editor_subscreens::help::HelpPopup> {
        read_help_popup()
    }

    fn tech_marks(&mut self, control: u32, sim_world: &ee_sim::World) -> Vec<usize> {
        use crate::editor::editor_players::tech::{live, Side};
        let Some(side) = Side::from_id(control) else { return Vec::new() };
        let Some((lists, player, ..)) = crate::editor::editor_form_ffi::technologies(self.0) else {
            return Vec::new();
        };
        live::marks(&lists[side as usize], side, player, sim_world)
    }
    fn list_scroll(&mut self, control: u32) -> Option<editor_subscreens::scroll::ListScroll> {
        let side = crate::editor::editor_players::tech::Side::from_id(control)?;
        let lists = crate::editor::editor_form_ffi::technologies(self.0)?.0;
        Some(editor_subscreens::tech_scroll::window(&lists[side as usize], side))
    }

    fn display_epochs(&mut self) -> bool {
        crate::editor::editor_form_ffi::display_epochs(self.0)
    }

    fn tech_filter(&mut self) -> crate::editor::editor_players::TechFilter {
        crate::editor::editor_form_ffi::tech_filter(self.0)
    }
    fn players_page(&mut self) -> usize {
        crate::editor::editor_form_ffi::player_page(self.0) as usize
    }

    fn active_page(&mut self) -> EditorPage {
        <Self as scenario_editor::ScenarioEditorHost>::active_page(self)
    }

    fn game_options(&mut self) -> Option<crate::editor::editor_players::options::GameOptions> {
        crate::editor::editor_form_ffi::game_options(self.0)
    }

    fn diplomacy_grid(&mut self) -> Option<(crate::editor::editor_players::DiplomacyGrid, usize)> {
        crate::editor::editor_form_ffi::diplomacy_grid(self.0)
    }

    fn player_color_rgb(&mut self, player_idx: usize) -> [u8; 3] {
        let rgb = crate::editor::editor_form_ffi::player_identity(self.0, player_idx + 1).rgb();
        [
            (rgb[0].clamp(0.0, 1.0) * 255.0).round() as u8,
            (rgb[1].clamp(0.0, 1.0) * 255.0).round() as u8,
            (rgb[2].clamp(0.0, 1.0) * 255.0).round() as u8,
        ]
    }

    fn trigger_draft(&mut self) -> crate::editor::editor_tscreen::TriggerDraft {
        crate::editor::editor_form_ffi::editor_snapshot().trigger_draft
    }
    fn trigger_entries(&mut self) -> crate::editor::editor_tscreen::TriggerEntries {
        crate::editor::editor_form_ffi::editor_snapshot().trigger_entries
    }
    fn area_state(&mut self) -> crate::editor::editor_area::TriggerArea {
        crate::editor::editor_form_ffi::editor_snapshot().trigger_area
    }
}

#[cfg(not(test))]
pub(crate) fn read_editor_subscreens_snapshot(sim_world: &ee_sim::World) -> editor_subscreens::Snapshot {
    editor_subscreens::Snapshot::read(&mut LiveScenarioEditorHost(editor_key()), sim_world)
}

#[cfg(not(test))]
pub(crate) fn dispatch_editor_subscreens_action(action: editor_subscreens::Action, sim_world: &mut ee_sim::World) {
    let form = editor_key();
    match action {
        editor_subscreens::Action::MoveTechnology(arrow) => {
            crate::ui_host::ui15a_direct::move_technology(form, arrow, sim_world);
        }
        editor_subscreens::Action::SetDisplayEpochs(shown) => {
            crate::editor::editor_form_ffi::set_display_epochs(form, shown, sim_world);
        }
        editor_subscreens::Action::SelectTechFilter(filter) => {
            crate::editor::editor_form_ffi::select_tech_filter(form, filter, sim_world);
        }
        editor_subscreens::Action::SetAllPlayers => crate::ui_host::ui15a_direct::copy_first_player_to_all(sim_world),
        editor_subscreens::Action::SelectPlayerPage(page) => {
            crate::ui_host::ui15a_direct::select_player_page(page, sim_world);
        }
        editor_subscreens::Action::ChooseEntry(row) => {
            crate::editor::editor_tabsx::choose_trigger_entry(form, row, sim_world);
        }
        editor_subscreens::Action::SetAreaMode(mode) => {
            crate::editor::editor_tabsx::select_area_mode(form, mode);
        }
        editor_subscreens::Action::ShowTriggerTab(page) => {
            crate::editor::editor_tabsx::show_trigger_tab(form, page.tab_control_id(), sim_world);
        }
        editor_subscreens::Action::ScenarioEvent(event) => {
            crate::editor::scenario_editor_ffi::dispatch(form, event, sim_world);
        }
        editor_subscreens::Action::Toolbar(command) => dispatch_toolbar(command, sim_world),
        editor_subscreens::Action::TriggerControl(control) if editor_subscreens::CTL_OPT_CHECKS.contains(&control) => {
            crate::editor::editor_form_ffi::update_model(form, |model| {
                if let Some(check) = model.game_options.check(control) {
                    *check = !*check;
                }
            });
        }
        editor_subscreens::Action::TriggerControl(editor_subscreens::CTL_INSTR_IMPORT) => {
            crate::editor::editor_instructions_ffi::import_localization(form, sim_world);
        }
        editor_subscreens::Action::TriggerControl(editor_subscreens::CTL_INSTR_EXPORT) => {
            crate::editor::editor_instructions_ffi::export_localization(form, sim_world);
        }
        editor_subscreens::Action::TriggerControl(control) => {
            if let Some(check) = crate::editor::editor_players::PlayerCheck::by_id(control) {
                crate::editor::editor_form_ffi::update_model(form, |m| {
                    let value = check.value(&mut m.player_checks);
                    *value = !*value;
                });
            } else {
                dispatch_scenario_editor_action(scenario_editor::Action::TriggerControl(control), sim_world);
            }
        }
        editor_subscreens::Action::SelectListLine { control, line } => {
            if control == scenario_editor::CTL_UNIT_LIST {
                return crate::editor::editor_form_ffi::select_unit_class(form, line, sim_world);
            }
            if let Some(side) = crate::editor::editor_players::tech::Side::from_id(control) {
                crate::editor::editor_form_ffi::update_model(form, |state| {
                    state.tech_lists[side as usize].select(line)
                });
            }
        }
        editor_subscreens::Action::SelectPlayer(idx) => {
            // This action is followed by the editor's new-player event.
            crate::editor::editor_form_ffi::update_model(form, |state| {
                state.player_selector.select(idx);
            });
        }
        editor_subscreens::Action::CommitComboLine { control, line } => {
            if let Some(row) = crate::editor::editor_players::civs::Civilization::row(control) {
                return crate::editor::editor_form_ffi::update_model(form, |m| m.player_civs[row].select(line as u32));
            }
            if let Some(row) = crate::editor::editor_players::engine::EngineChoice::row(control) {
                return crate::editor::editor_form_ffi::update_model(form, |m| {
                    m.player_engines[row].select_line(line, crate::cp_engine::engine_menu())
                });
            }
            if let Some(i) = crate::editor::editor_instructions::media_index(control) {
                return crate::editor::editor_form_ffi::update_model(form, |m| {
                    m.instructions_mut().files[i].pick(line)
                });
            }
            if let Some(field) = crate::editor::editor_players::epochs::EpochField::by_id(control) {
                return crate::editor::editor_form_ffi::update_model(form, |m| {
                    field.select(&mut m.player_epochs, line as u32)
                });
            }
            if control == editor_subscreens::CTL_PLAYERS_MAX_COMBO {
                return crate::ui_host::ui15a_direct::choose_player_count(line, sim_world);
            }
            dispatch_scenario_editor_action(scenario_editor::Action::CommitComboLine { control, line }, sim_world);
        }
        editor_subscreens::Action::SetEditText { control, text } => {
            if let Some(player) = crate::editor::editor_players::PlayerIdentity::name_row(control) {
                crate::editor::editor_form_ffi::update_model(form, |m| {
                    m.player_identities[player].edit(text.as_bytes())
                });
                return;
            }
            if let Some(field) = crate::editor::editor_players::PlayerResource::by_id(control) {
                crate::editor::editor_form_ffi::update_model(form, |m| field.edit(&mut m.player_resources, &text));
                return;
            }
            crate::editor::editor_form_ffi::update_model(form, |m| {
                m.instructions_mut().edit(control, text.into_bytes())
            });
        }
        editor_subscreens::Action::SliderDragTo { control, x, .. } => {
            crate::editor::editor_form_ffi::update_model(form, |model| {
                if let Some(slider) = model.player_slider(control) {
                    slider.drag(x);
                }
            });
        }
        editor_subscreens::Action::SliderReleaseAt { control, x, y } => {
            crate::editor::editor_form_ffi::update_model(form, |model| {
                if let Some(slider) = model.player_slider(control) {
                    slider.page(x, y);
                }
            });
        }
        editor_subscreens::Action::CycleColor { control, back } => {
            if let Some(row) = crate::editor::editor_players::PlayerIdentity::color_row(control) {
                crate::editor::editor_form_ffi::update_model(form, |state| {
                    state.player_identities[row].cycle_color(back)
                });
            }
        }
        editor_subscreens::Action::ListScroll(call) => crate::editor::editor_form_ffi::update_model(form, |state| {
            editor_subscreens::tech_scroll::scroll(&mut state.tech_lists, call)
        }),
        editor_subscreens::Action::PointerAt { x, y } => pointer_at(x, y),
        editor_subscreens::Action::ToggleDiplomacy(control) => {
            crate::editor::editor_form_ffi::toggle_diplomacy(form, control);
        }
        editor_subscreens::Action::ResolveInstruction(control) => {
            crate::editor::editor_instructions_ffi::submit(form, control);
        }
    }
}

#[cfg(not(test))]
struct LiveEditorTriggersHost(crate::editor::editor_form::EditorModel);

#[cfg(not(test))]
impl editor_triggers::EditorTriggersHost for LiveEditorTriggersHost {
    fn string(&mut self, id: u32) -> String {
        crate::hud::hud_direct::resource_string(id as i64)
            .map(|b| String::from_utf8_lossy(b).into_owned())
            .unwrap_or_default()
    }

    fn load_status(&mut self) -> String {
        self.0.status.text.clone()
    }

    fn trigger_draft(&mut self) -> crate::editor::editor_tscreen::TriggerDraft {
        self.0.trigger_draft.clone()
    }
    fn trigger_rows(&mut self) -> crate::editor::editor_trigger::TriggerRows {
        self.0.trigger_rows.clone()
    }
    fn trigger_statement(&mut self) -> Option<crate::editor::editor_trigger::TriggerStatement> {
        self.0.trigger_statement
    }
    fn trigger_types(&mut self) -> crate::editor::editor_subscreens::TriggerTypes {
        self.0.trigger_types
    }
    fn object_fields(&mut self) -> crate::editor::editor_object::ObjectFields {
        self.0.object_fields.clone()
    }
    fn object_mode(&mut self) -> Option<crate::editor::editor_object::ObjectMode> {
        Some(self.0.object_mode)
    }
    fn trigger_options(&mut self) -> crate::editor::editor_trigger::TriggerOptions {
        self.0.trigger_options.clone()
    }
    fn trigger_entries(&mut self) -> crate::editor::editor_tscreen::TriggerEntries {
        self.0.trigger_entries.clone()
    }
    fn area_state(&mut self) -> crate::editor::editor_area::TriggerArea {
        self.0.trigger_area
    }

    fn toolbar(&mut self) -> crate::editor::editor_tscreen::TriggerToolbar {
        self.0.trigger_toolbar
    }

    fn ui_hidden(&mut self) -> bool {
        self.0.ui_hidden
    }

    fn help_popup(&mut self) -> Option<editor_subscreens::help::HelpPopup> {
        read_help_popup()
    }

    fn active_sub_index(&mut self) -> Option<usize> {
        self.0.trigger_screen
    }

    fn minimap(&mut self, rect_w: f32, rect_h: f32) -> hud::MinimapSnapshot {
        live_minimap(editor_size(), rect_w, rect_h)
    }
}

#[cfg(not(test))]
pub(crate) fn read_editor_triggers_snapshot() -> editor_triggers::Snapshot {
    editor_triggers::Snapshot::read(&mut LiveEditorTriggersHost(crate::editor::editor_form_ffi::editor_snapshot()))
}

#[cfg(not(test))]
pub(crate) fn dispatch_editor_triggers_action(action: editor_triggers::Action, sim_world: &mut ee_sim::World) {
    let form = editor_key();
    match action {
        editor_triggers::Action::Minimap(input) => dispatch_editor_minimap(input, sim_world),
        editor_triggers::Action::EditClause(edit) => crate::editor::editor_form_ffi::edit_clause(edit, sim_world),
        editor_triggers::Action::JumpToEntry(kind, selection) => {
            crate::editor::editor_trigger_ffi::jump_to_entry(kind, selection, sim_world)
        }
        editor_triggers::Action::Statement(action) => {
            crate::editor::editor_tabsx::statement_action(form, action, sim_world)
        }
        editor_triggers::Action::SetTriggerFlag(flag, value) => {
            crate::editor::editor_form_ffi::change_trigger_options(|options| *options.flag(flag) = value);
        }
        editor_triggers::Action::SetTriggerDuration(text) => {
            crate::editor::editor_form_ffi::change_trigger_options(|options| options.duration = text.into());
        }
        editor_triggers::Action::ShowTab(page) => {
            crate::editor::editor_tabsx::show_trigger_tab(form, page.tab_control_id(), sim_world);
        }
        editor_triggers::Action::ChooseEntry(row) => {
            crate::editor::editor_tabsx::choose_trigger_entry(form, row, sim_world);
        }
        editor_triggers::Action::SetConditionChoice(index, line) => {
            crate::editor::editor_form_ffi::update_model(form, |m| {
                if let Some(choice) = m.trigger_draft.choices.get_mut(index) {
                    choice.select(line);
                }
            })
        }
        editor_triggers::Action::SetEffectChoice(index, line) => {
            crate::editor::editor_tabsx::select_effect_choice(form, (index, line), sim_world)
        }
        editor_triggers::Action::SetEffectPlayer(role, line) => {
            crate::editor::editor_tabsx::select_effect_player(form, role, line, sim_world)
        }
        editor_triggers::Action::SetConditionPlayer(index, line) => {
            crate::editor::editor_tabsx::select_condition_player(form, index, line, sim_world)
        }
        editor_triggers::Action::SetConditionTrigger(line) => {
            crate::editor::editor_tabsx::select_condition_trigger(form, line, sim_world)
        }
        editor_triggers::Action::SetConditionCheck(index, checked) => {
            crate::editor::editor_tabsx::set_condition_check(form, index, checked)
        }
        editor_triggers::Action::CompareConditionPlayer(compare) => {
            crate::editor::editor_tabsx::compare_condition_player(form, compare)
        }
        editor_triggers::Action::SetEffectCheck(index, value) => {
            crate::editor::editor_form_ffi::update_model(form, |m| {
                if let Some(field) = m.trigger_draft.effect_checks.get_mut(index) {
                    field.checked = value;
                }
            });
        }
        editor_triggers::Action::SetEffectText(field, text) => {
            crate::editor::editor_form_ffi::update_model(form, |m| {
                m.trigger_draft.effect_text[field as usize].text = text.as_bytes().into()
            });
        }
        editor_triggers::Action::SetEffectAmount(text) => {
            crate::editor::editor_form_ffi::update_model(form, |m| m.trigger_draft.effect_amount.text = text.into());
        }
        editor_triggers::Action::SetConditionNumber(index, text) => {
            crate::editor::editor_form_ffi::update_model(form, |m| m.trigger_draft.set_number(index, &text));
        }
        editor_triggers::Action::SetConditionChat(text) => {
            crate::editor::editor_form_ffi::update_model(form, |m| m.trigger_draft.set_chat(text.as_bytes()));
        }
        editor_triggers::Action::SetObjectNumber(field, text) => {
            crate::editor::editor_form_ffi::update_model(form, |m| field.edit(&mut m.object_fields, &text))
        }
        editor_triggers::Action::CycleObjectFilter(filter) => {
            crate::editor::editor_tabsx::cycle_object_filter(form, filter)
        }
        editor_triggers::Action::SetObjectReference(reference, line) => {
            crate::editor::editor_tabsx::select_object_reference(form, reference, line, sim_world)
        }
        editor_triggers::Action::SetObjectPlayer(role, line) => {
            crate::editor::editor_tabsx::select_object_player(form, role, line, sim_world)
        }
        editor_triggers::Action::SetObjectChoice(choice, line) => {
            crate::editor::editor_form_ffi::update_model(form, |m| choice.select(&mut m.object_fields, line))
        }
        editor_triggers::Action::SetObjectFlag(flag, value) => {
            crate::editor::editor_form_ffi::update_model(form, |m| flag.set(&mut m.object_fields, value))
        }
        editor_triggers::Action::CommitObjectCounts => {
            crate::editor::editor_tabsx::commit_object_counts(form, sim_world)
        }
        editor_triggers::Action::SelectTriggerType(choice) => {
            crate::editor::editor_tabsx::select_trigger_type(form, choice, sim_world)
        }
        editor_triggers::Action::SelectObjectUnit(line) => {
            crate::editor::scenario_editor_ffi::select_object_unit(form, line, sim_world);
        }
        editor_triggers::Action::SetObjectMode(mode) => {
            crate::editor::scenario_editor_ffi::select_object_mode(form, mode, sim_world);
        }
        editor_triggers::Action::SetAreaMode(mode) => {
            crate::editor::editor_tabsx::select_area_mode(form, mode);
        }
        editor_triggers::Action::ScenarioEvent(event) => {
            crate::editor::scenario_editor_ffi::dispatch(form, event, sim_world);
        }
        editor_triggers::Action::ChooseEffectRadio(index) => {
            crate::editor::editor_tabsx::choose_effect_radio(form, index, sim_world);
        }
        editor_triggers::Action::SetObjectCategory(category, line) => {
            crate::editor::editor_tabsx::select_object_category(form, category, line, sim_world)
        }
        editor_triggers::Action::SetEffectTarget(index, line) => {
            crate::editor::editor_tabsx::select_effect_target(form, (index, line), sim_world)
        }
        editor_triggers::Action::Toolbar(command) => dispatch_toolbar(command, sim_world),
        editor_triggers::Action::PointerAt { x, y } => pointer_at(x, y),
        editor_triggers::Action::MoveMilitaryObject { side, line } => {
            crate::editor::editor_form_ffi::update_model(form, |model| {
                model.trigger_draft.military.move_line(side, line)
            });
        }
        editor_triggers::Action::SliderDragTo { control: editor_triggers::CTL_CONDITION_HOUR_SLIDER, x, .. } => {
            crate::editor::editor_tabsx::update_condition_hour(form, |hour| hour.drag(x))
        }
        editor_triggers::Action::SliderReleaseAt { control: editor_triggers::CTL_CONDITION_HOUR_SLIDER, x, y } => {
            crate::editor::editor_tabsx::update_condition_hour(form, |hour| hour.page(x, y))
        }
        editor_triggers::Action::SliderDragTo { control, x, .. } => {
            if let Some(index) = control.checked_sub(crate::editor::editor_tscreen::sliders::FIRST) {
                crate::editor::editor_form_ffi::update_effect_slider(form, index as usize, |s| s.drag(x));
            }
        }
        editor_triggers::Action::SliderReleaseAt { control, x, y } => {
            if let Some(index) = control.checked_sub(crate::editor::editor_tscreen::sliders::FIRST) {
                crate::editor::editor_form_ffi::update_effect_slider(form, index as usize, |s| s.page(x, y));
            }
        }
        editor_triggers::Action::SetTriggerName(text) => {
            crate::editor::editor_form_ffi::set_trigger_text(false, text.as_bytes());
            crate::editor::scenario_editor_ffi::dispatch(
                form,
                crate::editor::scenario_editor::EE_SCREENS_SE_SELECT_NAME,
                sim_world,
            );
        }
        editor_triggers::Action::SetTriggerDescription(text) => {
            crate::editor::editor_form_ffi::set_trigger_text(true, text.as_bytes());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::editor_events::QuickFile;
    use crate::editor::editor_form::{EditorForm, GroupCall, TabHost};
    use crate::editor::editor_groups::EditorPage;

    struct DummyTabHost;
    impl TabHost for DummyTabHost {
        fn group_call(&mut self, _: crate::editor::editor_groups::TabKey, _: GroupCall, _: &mut ee_sim::World) {}
        fn set_full_view(&mut self, _: bool) {}
        fn redraw(&mut self) {}
        fn set_game_view(&mut self, _: [f32; 4]) {}
    }

    struct DummyUiHost;
    impl scenario_editor::ScenarioEditorHost for DummyUiHost {
        fn string(&mut self, id: u32) -> String {
            format!("s{id}")
        }
        fn label_text(&mut self, _control: u32) -> String {
            String::new()
        }
        fn list_lines(&mut self, _control: u32) -> Vec<String> {
            Vec::new()
        }
        fn active_page(&mut self) -> EditorPage {
            EditorPage::Triggers
        }
    }
    impl editor_triggers::EditorTriggersHost for DummyUiHost {
        fn string(&mut self, id: u32) -> String {
            format!("s{id}")
        }
        fn load_status(&mut self) -> String {
            String::new()
        }
        fn ui_hidden(&mut self) -> bool {
            false
        }
    }

    #[test]
    fn both_panels_issue_the_same_toolbar_commands() {
        let mut ui_host = DummyUiHost;
        let blank = ee_iced::Rgba { width: 1, height: 1, pixels: vec![0, 0, 0, 255], scale: 1 };
        let chrome = scenario_editor::EditorChromeAssets::from_textures(&blank, &blank, &blank);
        let mut se = scenario_editor::ScenarioEditorScreen::new(
            scenario_editor::Assets { chrome: chrome.clone() },
            scenario_editor::Snapshot::read(&mut ui_host),
        );
        let se_actions = se.update(scenario_editor::Message::ToggleHideUi);
        assert_eq!(se_actions, vec![scenario_editor::Action::Toolbar(ToolbarCommand::TogglePanels)]);

        let mut et = editor_triggers::EditorTriggersScreen::new(
            editor_triggers::Assets { chrome },
            editor_triggers::Snapshot::read(&mut ui_host),
        );
        let et_actions = et.update(editor_triggers::Message::ToggleHideUi);
        assert_eq!(et_actions, vec![editor_triggers::Action::Toolbar(ToolbarCommand::TogglePanels)]);

        use scenario_editor::ToolbarAction;
        for (button, operation) in
            [(ToolbarAction::QuickLoad, QuickFile::Load), (ToolbarAction::QuickSave, QuickFile::Save)]
        {
            let command = ToolbarCommand::QuickFile(operation);
            assert_eq!(
                se.update(scenario_editor::Message::Toolbar(button)),
                vec![scenario_editor::Action::Toolbar(command)]
            );
            assert_eq!(
                et.update(editor_triggers::Message::Toolbar(button)),
                vec![editor_triggers::Action::Toolbar(command)]
            );
        }
        assert_eq!(
            et.update(editor_triggers::Message::SwitchFormTab(EditorPage::Triggers)),
            vec![editor_triggers::Action::Toolbar(ToolbarCommand::Tab(EditorPage::Triggers))]
        );
    }

    #[test]
    fn two_rapid_panel_toggles_preserve_both_pending_views() {
        let world = &mut ee_sim::World::new();
        let form = EditorForm::alone();
        let mut viewport = form.snapshot().viewport;
        viewport.enter_triggers(1024.);
        let first = viewport.request(true).unwrap();
        let second = viewport.request(false).unwrap();
        assert_eq!(first, [0., 0., 1024., 606.]);
        assert_eq!(second, [0., 0., 1024., 447.]);
        assert!(!form.snapshot().ui_hidden);
        form.set_game_view(&mut DummyTabHost, first, true, world);
        assert!(form.snapshot().ui_hidden);
        form.set_game_view(&mut DummyTabHost, second, false, world);
        assert!(!form.snapshot().ui_hidden);
    }
}

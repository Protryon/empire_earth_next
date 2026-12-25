//! Live model and action adapters for the scenario editor shell, sub-screens, and triggers editor.

#[cfg(not(test))]
use super::super::{editor_subscreens, hud};
use super::super::{editor_triggers, scenario_editor};
#[cfg(not(test))]
use super::hud::live_minimap;
#[cfg(not(test))]
use crate::editor::editor_form_ffi::{self as form, editor_snapshot};
#[cfg(not(test))]
use crate::editor::editor_groups::EditorPage;
#[cfg(not(test))]
use crate::editor::editor_players::{
    options::{GameOptions, PlayerSlider},
    tech::Side,
    PlayerCheck, PlayerPage, SliderField,
};
#[cfg(not(test))]
use crate::ui_runtime::world_form::FormKey;
#[cfg(not(test))]
use ee_base::string_ids;

#[cfg(not(test))]
use editor_subscreens::{scroll::ListTrack, Cell, Check, Combo, ComboSnapshot, TechPage};
use scenario_editor::ToolbarCommand;
#[cfg(not(test))]
use scenario_editor::{EditorCombo, EditorList, TerrainList};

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
        let font = ControlFont::global(crate::gamecpp::startup::FONT_ARIAL12);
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

/// How many rows a list of the open terrain tab has.
#[cfg(not(test))]
fn terrain_rows(list: TerrainList) -> Option<usize> {
    let tab = crate::editor::editor_terrain_ffi::active_tab()?;
    Some(match list {
        TerrainList::Types => tab.entries.len(),
        TerrainList::Colours => tab.ramps.len(),
    })
}

#[cfg(not(test))]
impl scenario_editor::ScenarioEditorHost for LiveScenarioEditorHost {
    fn string(&mut self, id: u32) -> String {
        crate::hud::hud_direct::resource_string(id as i64)
            .map(|b| String::from_utf8_lossy(b).into_owned())
            .unwrap_or_default()
    }

    fn load_text(&mut self) -> String {
        editor_snapshot().status.text
    }

    fn help_text(&mut self) -> String {
        editor_snapshot().help.text
    }

    fn list_lines(&mut self, list: EditorList) -> Vec<String> {
        match list {
            EditorList::Units => form::unit_classes(self.0).labels.to_vec(),
            // the snapshot has these with their pictures: `cargo`, `terrain_entries`, `terrain_color_ramps`
            EditorList::Cargo | EditorList::Terrain(_) => Vec::new(),
        }
    }

    fn list_selection(&mut self, list: EditorList) -> Option<usize> {
        match list {
            EditorList::Units => form::unit_classes(self.0).selected,
            EditorList::Cargo => None,
            EditorList::Terrain(TerrainList::Types) => editor_snapshot().terrain.kind.map(|row| row as usize),
            EditorList::Terrain(TerrainList::Colours) => editor_snapshot().terrain.colour.map(|row| row as usize),
        }
    }

    fn players(&mut self) -> ComboSnapshot {
        let players = form::player_selector(self.0);
        ComboSnapshot { selected: players.selected, lines: players.labels(|id| self.string(id)) }
    }

    fn hide_ui_box(&mut self) -> (bool, bool) {
        let editor = editor_snapshot();
        (editor.current_tab == EditorPage::Triggers, !editor.viewport.hide_requested)
    }

    fn map_mode(&mut self) -> crate::editor::editor_map::MapMode {
        editor_snapshot().map_mode
    }

    fn terrain_mode(&mut self) -> scenario_editor::TerrainPaintMode {
        editor_snapshot().terrain.mode
    }

    fn elevation(&mut self) -> scenario_editor::ElevationState {
        editor_snapshot().elevation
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
        editor_snapshot().current_tab
    }

    fn brush_size(&mut self) -> usize {
        editor_snapshot().brush.size as usize
    }

    fn terrain_entries(&mut self) -> Vec<(String, String)> {
        crate::editor::editor_terrain_ffi::active_tab().map(|tab| tab.entries.clone()).unwrap_or_default()
    }

    fn terrain_thumbnails(&mut self) -> std::sync::Arc<[Option<iced_core::image::Handle>]> {
        crate::editor::editor_terrain_ffi::active_tab().map(|tab| tab.previews.clone()).unwrap_or_default()
    }
    fn terrain_preview(&mut self) -> Option<iced_core::image::Handle> {
        editor_snapshot().terrain_preview.map(|preview| preview.image)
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
        editor_snapshot().trigger_entries
    }

    fn map_controls(&mut self) -> Vec<scenario_editor::map::MapControl> {
        let model = editor_snapshot();
        scenario_editor::map::controls(&model.map, model.map_mode, |id| self.string(id))
    }

    fn help_popup(&mut self) -> Option<editor_subscreens::help::HelpPopup> {
        read_help_popup()
    }

    fn list_scroll(&mut self, list: EditorList) -> Option<editor_subscreens::scroll::ListScroll> {
        match list {
            EditorList::Units => {
                let classes = form::unit_classes(self.0);
                Some(ListTrack::CLASSES.window(classes.top, classes.ids.len()))
            }
            EditorList::Cargo => None,
            EditorList::Terrain(list) => {
                let selection = editor_snapshot().terrain;
                Some(scenario_editor::terrain_scroll::window(&selection, list, terrain_rows(list)?))
            }
        }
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
            crate::ui_host::hud_controls::mm_send_flare(x, y);
            manager.owner.mouse.set_pointer(crate::rts::mouse::PointerShape::Normal);
        }
        None => {}
    }
}

#[cfg(not(test))]
pub(crate) fn dispatch_scenario_editor_action(action: scenario_editor::Action, sim_world: &mut ee_sim::World) {
    let editor = editor_key();
    match action {
        scenario_editor::Action::Minimap(input) => dispatch_editor_minimap(input, sim_world),
        scenario_editor::Action::SelectUnitFilter(filter) => {
            form::select_unit_filter(editor, filter, sim_world);
        }
        scenario_editor::Action::SelectUnitPalette(palette) => {
            form::select_unit_palette(editor, palette, sim_world);
        }
        scenario_editor::Action::SelectElevationTool(tool) => {
            form::update_model(editor, |m| m.elevation.select(tool));
        }
        scenario_editor::Action::ShowTriggerTab(page) => {
            crate::editor::editor_tabsx::show_trigger_tab(editor, page, sim_world);
        }
        scenario_editor::Action::ScenarioEvent(event) => {
            crate::editor::scenario_editor_ffi::dispatch(editor, event, sim_world);
        }
        scenario_editor::Action::ChooseEntry(row) => {
            crate::editor::editor_tabsx::choose_trigger_entry(editor, row, sim_world)
        }
        scenario_editor::Action::Toolbar(command) => dispatch_toolbar(command, sim_world),
        scenario_editor::Action::SelectMapMode(mode) => form::select_map_mode(editor, mode),
        scenario_editor::Action::CreateMap => crate::editor::editor_map_ffi::create_from_model(sim_world),
        scenario_editor::Action::SelectTerrainMode(mode) => form::update_model(editor, |m| m.terrain.mode = mode),
        scenario_editor::Action::SelectBrushSize(size) => form::update_model(editor, |m| m.brush.size = size as u32),
        scenario_editor::Action::RemoveCargo => crate::ui_host::screen_actions::remove_cargo(editor, sim_world),
        scenario_editor::Action::SelectListLine(list, line) => match list {
            EditorList::Cargo => form::update_model(editor, |m| m.cargo.select(line as usize)),
            EditorList::Units => form::select_unit_class(editor, line as usize, sim_world),
            EditorList::Terrain(list) => {
                crate::editor::editor_terrain_ffi::pick_terrain(line, list == TerrainList::Colours, sim_world);
            }
        },
        scenario_editor::Action::CommitComboLine(combo, line) => match combo {
            EditorCombo::Player => form::choose_player(line, sim_world),
            EditorCombo::Map(choice) => form::update_model(editor, |m| m.map_mut().pick(choice, line)),
            // (a line of a mod's goes to it as a `ModControl`)
            EditorCombo::Mod(_) => {}
        },
        scenario_editor::Action::SetEditText(edit, text) => {
            form::update_model(editor, |m| m.map_mut().edit(edit, text));
        }
        scenario_editor::Action::ModControl { at, change } => {
            crate::mods::editor::control_changed(editor, at, change, sim_world);
        }
        scenario_editor::Action::SliderDragTo { tool, y } => {
            form::update_model(editor, |m| m.elevation.drag(tool, y));
        }
        scenario_editor::Action::ListScroll(list, call) => match list {
            EditorList::Cargo => form::update_model(editor, |m| {
                m.cargo.top = ListTrack::CARGO.scroll(m.cargo.top, m.cargo.ids.len(), &call);
            }),
            EditorList::Units => form::update_model(editor, |m| {
                let list = &mut m.unit_classes;
                list.top = ListTrack::CLASSES.scroll(list.top, list.ids.len(), &call);
            }),
            EditorList::Terrain(list) => {
                if let Some(rows) = terrain_rows(list) {
                    form::update_model(editor, |m| {
                        scenario_editor::terrain_scroll::scroll(&mut m.terrain, list, &call, rows);
                    });
                }
            }
        },
        scenario_editor::Action::PointerAt { x, y } => pointer_at(x, y),
        scenario_editor::Action::RotateStep(step) => {
            let input = crate::editor::editor_unit::RotationInput::Step(step);
            if let Some(form) = editor {
                crate::editor::editor_unit_ffi::rotate(form, input, sim_world);
            }
        }
        scenario_editor::Action::SliderReleaseAt { tool, y } => {
            form::update_model(editor, |m| m.elevation.page(tool, y));
        }
        scenario_editor::Action::SelectPlayer(idx) => {
            // This action is followed by the editor's new-player event.
            form::update_model(editor, |state| {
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

    fn active_page(&mut self) -> EditorPage {
        <Self as scenario_editor::ScenarioEditorHost>::active_page(self)
    }

    fn players_page(&mut self) -> PlayerPage {
        form::player_page(self.0)
    }

    fn player_color(&mut self, row: usize) -> Option<[u8; 3]> {
        let player = form::player_identity(self.0, row);
        player.title_shown.then(|| player.rgb().map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8))
    }

    fn combo(&mut self, combo: Combo) -> Option<ComboSnapshot> {
        let editor = self.0;
        let mut string = |id| <Self as scenario_editor::ScenarioEditorHost>::string(self, id);
        let (lines, selected) = match combo {
            Combo::MaxPlayers => {
                let counts = form::player_counts(editor);
                (counts.labels(&string(string_ids::IDS_SE_PLAYERS)), counts.selection())
            }
            Combo::Player => return Some(<Self as scenario_editor::ScenarioEditorHost>::players(self)),
            Combo::Epoch(field) => {
                let selected = field.index(form::player_epochs(editor, field.row)) as usize;
                (form::epoch_lines(editor, field, string), Some(selected))
            }
            Combo::Civilization { row } => {
                let civ = form::player_civ(editor, row);
                (civ.labels(), Some(civ.index()))
            }
            Combo::Engine { row } => {
                let engine = form::player_engine(editor, row);
                if !engine.shown {
                    return None;
                }
                let menu = crate::cp_engine::engine_menu();
                (engine.labels(menu, string, crate::cp_engine::choice_name), Some(engine.index(menu)))
            }
            Combo::Media(file) => {
                let none = string(string_ids::IDS_SE_MAP_NONE);
                let files = &form::instructions(editor).files[file as usize];
                (files.lines(none), Some(files.selection()))
            }
        };
        Some(ComboSnapshot { lines, selected })
    }

    fn cell(&mut self, cell: Cell) -> String {
        match cell {
            Cell::Resource(field) => form::player_resource(self.0, field).1,
            Cell::Name { row } => form::player_identity(self.0, row).text().into_owned(),
            Cell::Text(field) => String::from_utf8_lossy(form::instructions(self.0).field(field)).into_owned(),
        }
    }

    fn player_check(&mut self, check: PlayerCheck) -> Option<bool> {
        let (shown, checked) = form::player_check(self.0, check);
        // the All Players row has no computer to hide its boxes for
        (shown || check.row == 0).then_some(checked)
    }

    fn citizens(&mut self, row: usize) -> PlayerSlider {
        form::player_slider(self.0, SliderField::Citizens { row }).unwrap_or_default()
    }

    fn game_options(&mut self) -> GameOptions {
        form::game_options(self.0).unwrap_or_default()
    }

    fn diplomacy_grid(&mut self) -> Option<(crate::editor::editor_players::DiplomacyGrid, usize)> {
        form::diplomacy_grid(self.0)
    }

    fn tech_page(&mut self) -> TechPage {
        form::technologies(self.0)
            .map(|(lists, _, filter, display_epochs)| TechPage { lists, filter, display_epochs })
            .unwrap_or_default()
    }

    fn tech_marks(&mut self, side: Side, sim_world: &ee_sim::World) -> Vec<usize> {
        form::technologies(self.0)
            .map(|(lists, player, ..)| {
                crate::editor::editor_players::tech::live::marks(&lists[side as usize], side, player, sim_world)
            })
            .unwrap_or_default()
    }

    fn help_popup(&mut self) -> Option<editor_subscreens::help::HelpPopup> {
        read_help_popup()
    }
}

#[cfg(not(test))]
pub(crate) fn read_editor_subscreens_snapshot(sim_world: &ee_sim::World) -> editor_subscreens::Snapshot {
    editor_subscreens::Snapshot::read(&mut LiveScenarioEditorHost(editor_key()), sim_world)
}

#[cfg(not(test))]
pub(crate) fn dispatch_editor_subscreens_action(action: editor_subscreens::Action, sim_world: &mut ee_sim::World) {
    use editor_subscreens::Action;
    let editor = editor_key();
    match action {
        Action::MoveTechnology(arrow) => crate::ui_host::screen_actions::move_technology(editor, arrow, sim_world),
        Action::SetDisplayEpochs(shown) => form::set_display_epochs(editor, shown, sim_world),
        Action::SelectTechFilter(filter) => form::select_tech_filter(editor, filter, sim_world),
        Action::SelectTechnology(side, line) => {
            form::update_model(editor, |m| m.tech_lists[side as usize].select(line));
        }
        Action::SetAllPlayers => crate::ui_host::screen_actions::copy_first_player_to_all(sim_world),
        Action::SelectPlayerPage(page) => crate::ui_host::screen_actions::select_player_page(page, sim_world),
        Action::ScenarioEvent(event) => {
            crate::editor::scenario_editor_ffi::dispatch(editor, event, sim_world);
        }
        Action::Toolbar(command) => dispatch_toolbar(command, sim_world),
        Action::ToggleCheck(check) => form::update_model(editor, |m| {
            let value = match check {
                Check::Rule(rule) => m.game_options.check(rule),
                Check::Player(check) => check.value(&mut m.player_checks),
            };
            *value = !*value;
        }),
        Action::ImportText => crate::editor::editor_instructions_ffi::import_localization(editor, sim_world),
        Action::ExportText => crate::editor::editor_instructions_ffi::export_localization(editor, sim_world),
        Action::CommitComboLine(combo, line) => match combo {
            Combo::MaxPlayers => crate::ui_host::screen_actions::choose_player_count(line, sim_world),
            Combo::Player => form::choose_player(line, sim_world),
            Combo::Epoch(field) => form::update_model(editor, |m| field.select(&mut m.player_epochs, line as u32)),
            Combo::Civilization { row } => form::update_model(editor, |m| m.player_civs[row].select(line as u32)),
            Combo::Engine { row } => form::update_model(editor, |m| {
                m.player_engines[row].select_line(line, crate::cp_engine::engine_menu());
            }),
            Combo::Media(file) => form::update_model(editor, |m| m.instructions_mut().files[file as usize].pick(line)),
        },
        Action::SetEditText(cell, text) => form::update_model(editor, |m| match cell {
            Cell::Resource(field) => field.edit(&mut m.player_resources, &text),
            Cell::Name { row } => m.player_identities[row].edit(text.as_bytes()),
            Cell::Text(field) => m.instructions_mut().edit(field, text.into_bytes()),
        }),
        Action::SliderDragTo { slider, x, .. } => form::update_model(editor, |m| m.player_slider(slider).drag(x)),
        Action::SliderReleaseAt { slider, x, y } => {
            form::update_model(editor, |m| m.player_slider(slider).page(x, y));
        }
        Action::CycleColor { row, back } => {
            form::update_model(editor, |m| m.player_identities[row].cycle_color(back));
        }
        Action::ListScroll(side, call) => form::update_model(editor, |m| {
            editor_subscreens::tech_scroll::scroll(&mut m.tech_lists, side, &call);
        }),
        Action::PointerAt { x, y } => pointer_at(x, y),
        Action::ToggleDiplomacy(pair) => form::toggle_diplomacy(editor, pair),
        Action::ResolveInstruction(field) => crate::editor::editor_instructions_ffi::submit(editor, field),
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

    fn active_sub(&mut self) -> Option<crate::editor::editor_tsubs::TriggerSubScreen> {
        self.0.trigger_screen
    }

    fn minimap(&mut self, rect_w: f32, rect_h: f32) -> hud::MinimapSnapshot {
        live_minimap(editor_size(), rect_w, rect_h)
    }
}

#[cfg(not(test))]
pub(crate) fn read_editor_triggers_snapshot() -> editor_triggers::Snapshot {
    editor_triggers::Snapshot::read(&mut LiveEditorTriggersHost(editor_snapshot()))
}

#[cfg(not(test))]
pub(crate) fn dispatch_editor_triggers_action(action: editor_triggers::Action, sim_world: &mut ee_sim::World) {
    use editor_triggers::TriggerSlider;
    let form = editor_key();
    match action {
        editor_triggers::Action::Minimap(input) => dispatch_editor_minimap(input, sim_world),
        editor_triggers::Action::EditClause(edit) => crate::editor::editor_form_ffi::edit_clause(edit, sim_world),
        editor_triggers::Action::JumpToEntry(page, selection) => {
            crate::editor::editor_trigger_ffi::jump_to_entry(page, selection, sim_world)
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
            crate::editor::editor_tabsx::show_trigger_tab(form, page, sim_world);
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
        editor_triggers::Action::SliderDragTo { slider: TriggerSlider::Hour, x, .. } => {
            crate::editor::editor_tabsx::update_condition_hour(form, |hour| hour.drag(x))
        }
        editor_triggers::Action::SliderReleaseAt { slider: TriggerSlider::Hour, x, y } => {
            crate::editor::editor_tabsx::update_condition_hour(form, |hour| hour.page(x, y))
        }
        editor_triggers::Action::SliderDragTo { slider: TriggerSlider::Effect(index), x, .. } => {
            crate::editor::editor_form_ffi::update_effect_slider(form, index, |s| s.drag(x));
        }
        editor_triggers::Action::SliderReleaseAt { slider: TriggerSlider::Effect(index), x, y } => {
            crate::editor::editor_form_ffi::update_effect_slider(form, index, |s| s.page(x, y));
        }
        editor_triggers::Action::SetTriggerName(text) => {
            crate::editor::editor_form_ffi::set_trigger_text(false, text.as_bytes());
            crate::editor::scenario_editor_ffi::dispatch(
                form,
                crate::editor::scenario_editor::ScenarioEvent::SelectName,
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
        fn set_game_view(&mut self, _: [f32; 4]) {}
    }

    struct DummyUiHost;
    impl scenario_editor::ScenarioEditorHost for DummyUiHost {
        fn string(&mut self, id: u32) -> String {
            format!("s{id}")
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

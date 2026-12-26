//! Scripted scenario editor operations. Read editor and tab state through the same
//! live models as the UI.

use crate::commands::game_actions::ActionKind;
use crate::editor::editor_records::RecordText;
use crate::gamecpp as gc;
use crate::gamecpp::game_actions_cpp_host::GameAction;
use crate::lle::nemsg::NetMessage;
use ee_base::fs::spec::{FileSpec, TempSpec};
use ee_sim::ids::ScenarioElementId;
use ee_sim::scenario::lists::LiveLists;
use ee_sim::scenario::store::ScenarioManager;

/// The condition form reserves this index for the model-owned hour slider.
pub(crate) const CONDITION_HOUR_INDEX: u32 = 173;

pub(super) use live::*;

/// Access to the running UI. The unit-test driver only parses script commands.
#[cfg_attr(test, allow(unused_variables))]
mod live {
    use crate::editor::editor_groups::{EditorPage, TabKey};
    #[cfg(not(test))]
    use crate::editor::editor_groups_ffi as groups;
    macro_rules! fwd {
        ($body:expr) => {{
            #[cfg(not(test))]
            {
                $body
            }
            #[cfg(test)]
            {
                unreachable!("editor commands need a running UI")
            }
        }};
    }

    #[cfg(not(test))]
    fn triggers() -> Option<std::rc::Rc<crate::editor::editor_tscreen_ffi::TriggerPages>> {
        groups::trigger_tab(tab(EditorPage::Triggers)?)
    }

    pub(crate) fn sub_selection(page: crate::editor::editor_tsubs::TriggerSubScreen) -> (i32, bool) {
        fwd!({
            let (entry, valid) = triggers().map(|tab| tab.sub(page)).unwrap_or_default();
            (entry as i32, valid)
        })
    }

    pub(crate) fn trigger_call(command: crate::editor::editor_tscreen::TriggerCommand, world: &mut ee_sim::World) {
        crate::editor::editor_calls::send_trigger(tab(EditorPage::Triggers), command, world)
    }

    pub(crate) fn statement_action(action: crate::editor::editor_trigger::StatementAction, world: &mut ee_sim::World) {
        fwd!(if let Some(tab) = triggers() {
            tab.statement_action(action, world);
        })
    }

    pub(crate) fn set_area_mode(mode: crate::editor::editor_area::AreaMode) {
        fwd!(if let Some(tab) = triggers() {
            tab.set_area_mode(mode);
        })
    }

    pub(crate) fn refresh_trigger_page(page: crate::editor::editor_tsubs::TriggerSubScreen, world: &mut ee_sim::World) {
        fwd!(if let Some(tab) = triggers() {
            tab.page_event(page, crate::editor::editor_tsubs::PageEvent::Refresh, world);
        })
    }

    pub(crate) fn unit_tab() -> Option<std::rc::Rc<crate::editor::editor_unit::UnitTab>> {
        fwd!(tab(EditorPage::Units).and_then(groups::unit_tab))
    }

    pub(crate) fn unit_angle(tab: &crate::editor::editor_unit::UnitTab) -> f32 {
        fwd!(crate::editor::editor_form_ffi::unit_rotation(Some(tab.form)).yaw())
    }

    pub fn terrain_paint() -> crate::editor::editor_terrain::PaintAction {
        fwd!(crate::editor::editor_terrain_ffi::active_tab()
            .map_or(crate::editor::editor_terrain::PaintAction::None, |t| t.begin_paint()))
    }

    pub(crate) fn terrain_tab() -> Option<std::rc::Rc<crate::editor::editor_terrain::TerrainTab>> {
        fwd!(crate::editor::editor_terrain_ffi::active_tab())
    }
    pub(crate) fn pick_terrain(row: u32, colour: bool, sim_world: &mut ee_sim::World) {
        fwd!(crate::editor::editor_terrain_ffi::pick_terrain(row, colour, sim_world))
    }
    pub(crate) fn terrain_mode(mode: crate::editor::editor_terrain::TerrainPaintMode) {
        fwd!(crate::editor::editor_form_ffi::update_model(super::editor(), |m| m.terrain.mode = mode))
    }
    pub(crate) fn edit_map(edit: crate::editor::editor_map::MapEdit, value: String) {
        fwd!(crate::editor::editor_form_ffi::update_model(super::editor(), |m| m.map_mut().edit(edit, value)))
    }
    pub(crate) fn pick_map(choice: crate::editor::editor_map::MapChoice, row: usize) {
        fwd!(crate::editor::editor_form_ffi::update_model(super::editor(), |m| m.map_mut().pick(choice, row)))
    }
    pub(crate) fn select_map_mode(mode: crate::editor::editor_map::MapMode) {
        fwd!(crate::editor::editor_form_ffi::select_map_mode(super::editor(), mode))
    }
    pub(crate) fn select_elevation_file(name: &str) -> bool {
        fwd!(crate::editor::editor_map_ffi::select_elevation_file(name))
    }
    pub(crate) fn create_map(sim_world: &mut ee_sim::World) {
        fwd!(crate::editor::editor_map_ffi::create_from_model(sim_world))
    }
    pub(crate) fn select_elevation_tool(tool: crate::editor::editor_elevation::ElevationTool) {
        fwd!(crate::editor::editor_form_ffi::update_model(super::editor(), |m| m.elevation.select(tool)))
    }
    pub(crate) fn set_elevation(tool: crate::editor::editor_elevation::ElevationTool, value: i32) {
        fwd!(crate::editor::editor_form_ffi::update_model(super::editor(), |m| m.elevation.set_position(tool, value)))
    }
    pub(crate) fn select_object_mode(mode: crate::editor::editor_object::ObjectMode, sim_world: &mut ee_sim::World) {
        fwd!(crate::editor::scenario_editor_ffi::select_object_mode(super::editor(), mode, sim_world))
    }
    pub(crate) fn select_tech_filter(filter: crate::editor::editor_players::TechFilter, sim_world: &mut ee_sim::World) {
        fwd!(crate::editor::editor_form_ffi::select_tech_filter(super::editor(), filter, sim_world))
    }
    pub(crate) fn copy_first_player_to_all(sim_world: &mut ee_sim::World) {
        fwd!(crate::ui_host::screen_actions::copy_first_player_to_all(sim_world))
    }
    pub(crate) fn move_technology(arrow: crate::editor::editor_players::TechArrow, sim_world: &mut ee_sim::World) {
        fwd!(crate::ui_host::screen_actions::move_technology(super::editor(), arrow, sim_world))
    }
    pub(crate) fn pick_civ(row: usize, index: u32) {
        fwd!(crate::editor::editor_form_ffi::update_model(super::editor(), |m| m.player_civs[row].select(index)))
    }
    pub(crate) fn pick_engine(row: usize, index: u32) {
        fwd!(crate::editor::editor_form_ffi::update_model(super::editor(), |m| m.player_engines[row]
            .select(ee_sim::ai::seat::ComputerEngine::from_number(index))))
    }
    pub(crate) fn pick_epoch(field: crate::editor::editor_players::epochs::EpochField, index: u32) {
        fwd!(crate::editor::editor_form_ffi::update_model(super::editor(), |m| field
            .select(&mut m.player_epochs, index)))
    }

    pub(crate) fn choose_player(line: usize, sim_world: &mut ee_sim::World) {
        fwd!(crate::editor::editor_form_ffi::choose_player(line, sim_world))
    }

    pub(crate) fn toggle_diplomacy(pair: crate::editor::editor_players::PlayerPair) {
        fwd!(crate::editor::editor_form_ffi::toggle_diplomacy(super::editor(), pair))
    }

    pub(crate) fn choose_player_count(line: usize, sim_world: &mut ee_sim::World) {
        fwd!(crate::ui_host::screen_actions::choose_player_count(line, sim_world))
    }
    pub(crate) fn select_player_page(page: crate::editor::editor_players::PlayerPage, sim_world: &mut ee_sim::World) {
        fwd!(crate::ui_host::screen_actions::select_player_page(page, sim_world))
    }
    pub(crate) fn select_unit_filter(filter: crate::editor::editor_unit::UnitFilter, sim_world: &mut ee_sim::World) {
        fwd!(crate::editor::editor_form_ffi::select_unit_filter(super::editor(), filter, sim_world))
    }
    // The script can check a palette radio and fire its refresh event in separate steps.
    pub(crate) fn check_palette(palette: crate::editor::editor_unit::UnitPalette) {
        fwd!(crate::editor::editor_form_ffi::update_model(super::editor(), |m| m.unit_palette = palette))
    }
    pub(crate) fn fire_palette(sim_world: &mut ee_sim::World) {
        fwd!(crate::editor::editor_form_ffi::select_unit_palette(
            super::editor(),
            editor_snapshot().unit_palette,
            sim_world
        ))
    }

    pub(crate) fn select_brush(size: u32) {
        fwd!(crate::editor::editor_form_ffi::update_brush(|brush| brush.size = size))
    }
    pub(crate) fn brush_highlight(at: [f32; 2], centered: bool) {
        fwd!(crate::editor::editor_form_ffi::update_brush(|brush| brush.highlight(at[0], at[1], centered)))
    }
    pub(crate) fn editor_snapshot() -> crate::editor::editor_form::EditorModel {
        fwd!(crate::editor::editor_form_ffi::editor_snapshot())
    }

    pub(crate) fn tab(page: EditorPage) -> Option<TabKey> {
        fwd!(crate::editor::editor_form_ffi::shown_tab(page))
    }

    pub fn view_rect() -> [f32; 4] {
        fwd!(super::rect(crate::ui_host::obj_direct::view_rect()))
    }

    pub fn selected_units(sim_world: &ee_sim::World) -> impl Iterator<Item = Option<ee_sim::ids::UnitHandle>> + '_ {
        #[cfg(not(test))]
        {
            use crate::ui_host::screen_actions::{sh_editor_selected, sh_editor_selected_count};
            (0..sh_editor_selected_count(sim_world)).map(move |i| sh_editor_selected(i, sim_world))
        }
        #[cfg(test)]
        std::iter::empty()
    }

    pub fn scroll_edges() -> [f32; 4] {
        fwd!(crate::ui_host::screen_actions::editor_scroll_edges())
    }

    pub fn sync_load_thread() {
        fwd!(crate::sim_driver::sed_run::drain_load_thread())
    }

    pub(crate) fn form_call(command: crate::editor::editor_form::FormCommand, sim_world: &mut ee_sim::World) {
        fwd!(crate::editor::editor_form_ffi::run_form_command(command, sim_world))
    }
    pub(crate) fn save_triggers(sim_world: &mut ee_sim::World) -> bool {
        fwd!(crate::editor::editor_form_ffi::save_triggers(sim_world))
    }
}

// ------------------------------------------------------------------------------------------------ the world

/// The map has a tile at (x, y).
pub fn has_tile(x: i32, y: i32, sim_world: &ee_sim::World) -> bool {
    gc::map::map_tile(gc::map::map_in(sim_world), x.into(), y.into(), sim_world).is_some()
}

/// The window's pointer put at (x, y).
pub fn set_mouse(owner: &crate::sim_world::WorldCell, x: f32, y: f32) {
    owner.mouse.with(|m| m.restore_position(ee_base::math::types::Ge2DPoint { x, y }));
}

/// The name that a scenario saved under `text` gets, or that of its trigger text file.
pub fn save_text_name(text: &str, keep_extension: bool) -> Vec<u8> {
    let bytes = ee_base::ustring::until_nul(text.as_bytes());
    gc::persist_text::save_text_name(bytes, text.len() as u32, keep_extension)
}

/// The file of the editor's own quick save.
pub fn editor_save_name() -> Vec<u8> {
    gc::persist_text::quick_save_name(gc::global_objects::SCENARIO_EXTENSION)
}

/// The C++'s `Num`: an unsigned long printed as a long.
pub fn num(v: u32) -> String {
    (v as i32).to_string()
}

fn rect(r: ee_base::math::types::GeRectangle) -> [f32; 4] {
    [r.left, r.top, r.right, r.bottom]
}

// ------------------------------------------------------------------------------------------------ the editor

/// The editor form (`gUIManager->GetScenarioEditorForm()`).
pub(crate) fn editor() -> Option<crate::ui_runtime::world_form::FormKey> {
    gc::editor_form()
}

pub(crate) fn tech_filter(word: &str) -> Option<crate::editor::editor_players::TechFilter> {
    use crate::editor::editor_players::TechFilter;
    use ee_render::cformat::strtoul_0;
    match word.strip_prefix('%') {
        Some(n) => editor_snapshot().player_headings.tech_filter_at(strtoul_0(n)),
        None => TechFilter::from_id(strtoul_0(word)),
    }
}

pub(crate) fn tech_side(word: &str) -> Option<crate::editor::editor_players::tech::Side> {
    use ee_render::cformat::strtoul_0;
    match word.strip_prefix('%') {
        Some(n) => editor_snapshot().player_headings.tech_side_at(strtoul_0(n)),
        None => crate::editor::editor_players::tech::Side::from_id(strtoul_0(word)),
    }
}

pub(crate) fn game_option(word: &str) -> Option<u32> {
    use ee_render::cformat::strtoul_0;
    match word.strip_prefix('%') {
        Some(n) => editor_snapshot().game_options.control_at(strtoul_0(n)),
        None => {
            let id = strtoul_0(word);
            (0x15f..=0x17c).contains(&id).then_some(id).filter(|&id| editor_snapshot().game_options.has_control(id))
        }
    }
}

pub(crate) fn diplomacy_pair(word: &str) -> Option<crate::editor::editor_players::PlayerPair> {
    use ee_render::cformat::strtoul_0;
    match word.strip_prefix('%') {
        Some(n) => editor_snapshot().diplomacy.pair_at(strtoul_0(n)),
        None => crate::editor::editor_players::PlayerPair::by_id(strtoul_0(word)),
    }
}

pub(crate) fn display_epochs(word: &str) -> bool {
    use ee_render::cformat::strtoul_0;
    match word.strip_prefix('%') {
        Some(n) => editor_snapshot().player_headings.is_display_epochs(strtoul_0(n)),
        None => strtoul_0(word) == 0x15e,
    }
}

/// The row of the editor's form that a script's word names: by its place (`%1`) or its id.
pub(crate) fn first_row(word: &str) -> Option<crate::editor::editor_form::FirstRow> {
    use crate::editor::editor_form::FirstRow;
    use ee_render::cformat::strtoul_0;
    match word.strip_prefix('%') {
        Some(n) => FirstRow::at(strtoul_0(n)),
        None => {
            let id = strtoul_0(word);
            FirstRow::ALL.into_iter().find(|row| row.id() == id)
        }
    }
}

pub(crate) fn player_row_id(word: &str) -> Option<u32> {
    use ee_render::cformat::strtoul_0;
    match word.strip_prefix('%') {
        Some(n) => editor_snapshot().player_headings.player_row_id(strtoul_0(n)),
        None => Some(strtoul_0(word)),
    }
}

pub(crate) fn player_check(word: &str) -> Option<crate::editor::editor_players::PlayerCheck> {
    crate::editor::editor_players::PlayerCheck::by_id(player_row_id(word)?)
}

pub(crate) fn max_players(word: &str) -> bool {
    use ee_render::cformat::strtoul_0;
    match word.strip_prefix('%') {
        Some(n) => editor_snapshot().player_headings.is_max_players(strtoul_0(n)),
        None => strtoul_0(word) == 0x15c,
    }
}

pub(crate) fn set_all_players(word: &str) -> bool {
    use ee_render::cformat::strtoul_0;
    match word.strip_prefix('%') {
        Some(n) => editor_snapshot().player_headings.is_set_all(strtoul_0(n)),
        None => strtoul_0(word) == 0x144,
    }
}

pub(crate) fn tech_arrow(word: &str) -> Option<crate::editor::editor_players::TechArrow> {
    use crate::editor::editor_players::TechArrow;
    use ee_render::cformat::strtoul_0;
    match word.strip_prefix('%') {
        Some(n) => editor_snapshot().player_headings.tech_arrow_at(strtoul_0(n)),
        None => TechArrow::from_id(strtoul_0(word)),
    }
}

pub(crate) fn player_page(word: &str) -> Option<crate::editor::editor_players::PlayerPage> {
    use crate::editor::editor_players::PlayerPage;
    use ee_render::cformat::strtoul_0;
    match word.strip_prefix('%') {
        Some(n) => editor_snapshot().player_headings.tab_at(strtoul_0(n)),
        None => PlayerPage::from_id(strtoul_0(word)),
    }
}

pub(crate) fn toolbar_row(word: &str) -> Option<crate::editor::editor_form::ToolbarRow> {
    use crate::editor::editor_form::ToolbarRow;
    use ee_render::cformat::strtoul_0;
    let first = editor_snapshot().toolbar_start?;
    match word.strip_prefix('%') {
        Some(n) => ToolbarRow::at(first, strtoul_0(n)),
        None => {
            let id = strtoul_0(word);
            (0..ToolbarRow::COUNT).filter_map(|i| ToolbarRow::at(0, i)).find(|row| row.id() == id)
        }
    }
}

pub(crate) fn unit_list_control(word: &str) -> Option<u32> {
    use ee_render::cformat::strtoul_0;
    if let Some(slot) = word.strip_prefix('%') {
        let first = editor_snapshot().unit_start?;
        return match strtoul_0(slot).checked_sub(first)? {
            0 => Some(0x3f3),
            10 => Some(0x3f1),
            14 => Some(0x3f2),
            15 => Some(0x3f4),
            _ => None,
        };
    }
    let id = strtoul_0(word);
    (0x3f1..=0x3f4).contains(&id).then_some(id)
}

pub(crate) fn unit_filter(word: &str) -> Option<crate::editor::editor_unit::UnitFilter> {
    use crate::editor::editor_unit::UnitFilter;
    use ee_render::cformat::strtoul_0;
    let first = editor_snapshot().unit_start?;
    match word.strip_prefix('%') {
        Some(n) => UnitFilter::at(first, strtoul_0(n)),
        None => UnitFilter::from_id(strtoul_0(word)),
    }
}

pub(crate) fn unit_palette(word: &str) -> Option<crate::editor::editor_unit::UnitPalette> {
    use crate::editor::editor_unit::UnitPalette;
    use ee_render::cformat::strtoul_0;
    let first = editor_snapshot().unit_start?;
    match word.strip_prefix('%') {
        Some(n) => UnitPalette::at(first, strtoul_0(n)),
        None => UnitPalette::from_id(strtoul_0(word)),
    }
}

pub(crate) fn terrain_row(word: &str) -> Option<crate::editor::editor_terrain::TerrainRow> {
    use crate::editor::editor_terrain::TerrainRow;
    use ee_render::cformat::strtoul_0;
    let first = editor_snapshot().terrain_start?;
    match word.strip_prefix('%') {
        Some(n) => TerrainRow::at(first, strtoul_0(n)),
        None => TerrainRow::from_id(strtoul_0(word)),
    }
}
pub(crate) fn map_row(word: &str) -> Option<crate::editor::editor_map::MapRow> {
    use crate::editor::editor_map::MapRow;
    use ee_render::cformat::strtoul_0;
    let first = editor_snapshot().map_start?;
    match word.strip_prefix('%') {
        Some(n) => MapRow::at(first, strtoul_0(n)),
        None => MapRow::from_id(strtoul_0(word)),
    }
}

pub(crate) fn elevation_row(word: &str) -> Option<crate::editor::editor_elevation::ElevationRow> {
    use crate::editor::editor_elevation::ElevationRow;
    use ee_render::cformat::strtoul_0;
    let first = editor_snapshot().elevation_start?;
    match word.strip_prefix('%') {
        Some(n) => ElevationRow::at(first, strtoul_0(n)),
        None => ElevationRow::from_id(strtoul_0(word)),
    }
}

/// Resolve script references to the logical brush rows without a toolkit handle.
pub(crate) fn brush_row(word: &str) -> Option<crate::editor::editor_brush::BrushRow> {
    use crate::editor::editor_brush::BrushRow;
    use ee_render::cformat::strtoul_0;
    let first = editor_snapshot().brush_start?;
    match word.strip_prefix('%') {
        Some(n) => BrushRow::at(first, strtoul_0(n)),
        None => BrushRow::from_id(strtoul_0(word)),
    }
}

// ------------------------------------------------------------------------------------------------ the actions

/// Post a click of the editor or its trigger tab that has selected what `message` says.
pub(crate) fn post_click(kind: ActionKind, message: NetMessage) {
    gc::post_action(GameAction::new_with(kind, |click| click.message = Some(message)));
}

/// `new EEMRecord(kind, {id})` (or without a value).
pub fn record(kind: ee_sim::message_ids::GameMessageKind, id: Option<u32>) -> NetMessage {
    use crate::gamecpp::mrecord::{new_record, EeGamecppMrValue as V};
    match id {
        Some(id) => new_record(kind, &[V::integer(id as i64)]),
        None => new_record(kind, &[]),
    }
}

// ------------------------------------------------------------------------------------------------ the scenario

/// The scenario manager of the world.
pub fn manager(sim_world: &ee_sim::World) -> Option<&ScenarioManager> {
    sim_world.scenario().manager(sim_world.world_record.scenario_manager?)
}

/// A single editor command can change the list, its generated entries and
/// every trigger referring to them. Keep the store borrowed through remapping.
#[track_caller]
pub fn edit_lists<R>(edit: impl FnOnce(&mut LiveLists<'_>) -> R, sim_world: &mut ee_sim::World) -> R {
    let manager = sim_world.world_record.scenario_manager.expect("live manager id");
    edit(&mut LiveLists::in_world(sim_world, manager))
}

/// A text that an element holds; empty when it has none.
pub(crate) fn text(
    owner: &'static crate::sim_world::WorldCell,
    text: RecordText,
    element: ScenarioElementId,
    sim_world: &ee_sim::World,
) -> String {
    String::from_utf8_lossy(&text.read(owner, element, sim_world).unwrap_or_default()).into_owned()
}

/// One of the scenario's media texts: hints 0, aftermath 1, history 2, instructions 3.
pub fn media_section(section: usize, sim_world: &ee_sim::World) -> Vec<u8> {
    manager(sim_world).map(|manager| manager.media_strings.section_ref(section).bytes_vec()).unwrap_or_default()
}

/// The scenario manager's name list `which` (GetNames).
pub fn sm_names(
    store: &mut ee_sim::scenario::store::ScenarioStore,
    manager: ee_sim::ids::ScenarioManagerId,
    which: ee_sim::scenario::lists::NameList,
) -> Vec<String> {
    #[cfg(test)]
    {
        let _ = (store, manager, which);
        Vec::new()
    }
    #[cfg(not(test))]
    {
        ee_sim::scenario::lists::names_in(store, manager, which)
            .iter()
            .map(|n| String::from_utf8_lossy(n).into_owned())
            .collect()
    }
}

// ------------------------------------------------------------------------------------------------ the files

/// data\Scenarios\`name`.
pub fn scenario_spec(name: &str) -> TempSpec {
    TempSpec::startup_file(b"data\\Scenarios\\", name.as_bytes())
}

/// The trigger text file `index` (data\Scenarios\smtext<index>.lcl).
pub fn text_spec(index: i64) -> TempSpec {
    scenario_spec(&format!("smtext{index}.lcl"))
}

/// The scenario manager's trigger texts exported to (`ExportTriggerText`) or imported from
/// (`ImportTriggerText`) an FOpen'ed spec: the export's or import's result.
pub fn transfer_text(
    owner: &'static crate::sim_world::WorldCell,
    file: &mut FileSpec,
    action: ee_sim::scenario::text_file::Action,
    sim_world: &mut ee_sim::World,
) -> i64 {
    // The editor replay records the original transfer status.
    gc::scenario_text::transfer_text(
        owner,
        sim_world.published(),
        Some(sim_world.world_record.scenario_manager.expect("live text manager")),
        file,
        action,
        sim_world,
    )
    .map_or(9, |()| 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layouts() {
        let r = ee_base::math::types::GeRectangle { bottom: 4.0, left: 1.0, right: 3.0, top: 2.0 };
        assert_eq!(rect(r), [1.0, 2.0, 3.0, 4.0]);
        assert_eq!(num(u32::MAX), "-1");
    }

    #[test]
    fn editor_save_names_keep_the_scenario_extension_and_c_string_boundary() {
        assert_eq!(editor_save_name(), b"EEQuickSave.scn");
        assert_eq!(save_text_name("a.scn", false), b"a.txt");
        assert_eq!(save_text_name("ab\0long", false), b"abtxt");
        assert_eq!(save_text_name("ab\0long", true), b"ab");
    }

    #[test]
    fn a_world_without_a_scenario_or_a_map_answers_without_a_panic() {
        let sim_world = &ee_sim::World::new();
        assert!(manager(sim_world).is_none());
        assert_eq!(media_section(0, sim_world), b"");
        assert!(!has_tile(0, 0, sim_world));
    }
}

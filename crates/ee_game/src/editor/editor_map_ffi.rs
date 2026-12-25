//! Map tab initialization, elevation file discovery and submission to the world.
use super::editor_map::{MapAction, MapChoice, MapHost, MapRow, MapTab};
use crate::editor::editor_groups::EditorPage;
use crate::ui_runtime::world_form::FormKey;
use std::rc::Rc;

struct Host<'a>(&'a mut ee_sim::World);

impl MapHost for Host<'_> {
    fn create(&mut self, action: MapAction) {
        use super::editor_whole::SewKind;
        let kind = match action {
            MapAction::Blank { width, height, terrain } => {
                SewKind::BlankMap { width: width as u32, height: height as u32, terrain }
            }
            MapAction::Random { size, style } => SewKind::RandomMap { size: size as u32, style: style as u32 },
        };
        crate::gamecpp::editor_actions_host::sea_new(kind, self.0);
    }

    fn draw_seed(&mut self) -> i32 {
        let ui = crate::ui_runtime::ui_objects::ui().expect("gUserInterface");
        ui.set_seed(super::editor_tabsx::map_seed(ee_base::time::current_time()) as u32);
        ui.seed() as i32
    }

    fn set_seed(&mut self, seed: i32) {
        crate::ui_runtime::ui_objects::ui().expect("gUserInterface").set_seed(seed as u32);
    }
}

/// Reserve stable script indices for the map panel without allocating toolkit controls.
pub(super) fn mount_map(form: FormKey, index: &mut u32) -> Rc<MapTab> {
    let model = crate::editor::editor_form_ffi::building_model(form);
    model.edit().map_start = Some(*index);
    *index += MapRow::COUNT;
    let rows = (0..crate::gamecpp::db_media::terrains_len() as usize).filter_map(|index| {
        let slot = crate::gamecpp::db_media::terrain_slot(index)?;
        let t = crate::gamecpp::records::terrain_record(slot);
        Some((t.id, t.name_id as u32, t.is_in_editor))
    });
    let tab = MapTab::from_tables(model.clone(), rows);
    let catalog = crate::ui_runtime::ui_objects::map_generators();
    let styles = (0..catalog.count()).map(|i| catalog.text(i, true).to_string_lossy().into_owned()).collect();
    let sizes =
        crate::gamecpp::database::data().rules.game_options.map_sizes.iter().map(|s| s.name_id as u32).collect();
    {
        let mut model = model.edit();
        let draft = model.map_mut();
        draft.styles = styles;
        draft.sizes = sizes;
    }
    refresh_files(&tab);
    Rc::new(tab)
}

pub(super) fn refresh_files(tab: &MapTab) {
    use crate::ui_runtime::startup_files::{directory, file_names};
    let names = file_names(&directory(b"data\\Scenarios\\Elevation Maps\\"));
    tab.model.edit().map_mut().refresh_files(names);
}

fn shown_tab() -> Option<Rc<MapTab>> {
    crate::editor::editor_groups_ffi::map_tab(crate::editor::editor_form_ffi::shown_tab(EditorPage::Map)?)
}

pub(crate) fn select_elevation_file(name: &str) -> bool {
    let Some(tab) = shown_tab() else { return false };
    refresh_files(&tab);
    let mut model = tab.model.edit();
    let Some(index) = model.map.files.iter().position(|f| f.eq_ignore_ascii_case(name.as_bytes())) else {
        return false;
    };
    model.map_mut().pick(MapChoice::ElevationFile, index + 1);
    true
}

/// The scripted editor's `blank` command bypasses the button after setting the file and levels.
pub(crate) fn capture_blank_map_inputs() {
    if let Some(tab) = shown_tab() {
        let mut model = tab.model.edit();
        model.map_elevation = model.map.elevation();
    }
}

pub(crate) fn create_from_model(sim_world: &mut ee_sim::World) {
    create_after(None, sim_world);
}

/// Makes the map unless a mod holds it back. `after` is the mod that held it and lets it go: only the ones after it
/// are asked again.
pub(crate) fn create_after(after: Option<usize>, sim_world: &mut ee_sim::World) {
    let Some(tab) = shown_tab() else { return };
    let (mode, size) = {
        let model = tab.model.edit();
        (model.map_mode, model.map.size_line())
    };
    let Some(requests) = crate::editor::editor_open::requests() else { return };
    if crate::mods::editor::creates_map(&requests, sim_world, mode, size, after) {
        tab.create_from_model(&mut Host(sim_world));
    }
}

/// The map action receives the inputs captured at submission, even when run after another edit.
pub(crate) fn elevation_input() -> Option<crate::editor::editor_map::MapElevation> {
    crate::editor::editor_form_ffi::editor_snapshot().map_elevation
}

//! Terrain palette discovery and the editor's game canvas.
#![allow(clippy::unnecessary_cast)] // c_long is 32 bits on Windows, 64 on LP64

use crate::editor::editor_groups::EditorPage;
use crate::ui_runtime::world_form::FormKey;
use std::sync::Arc;

use super::editor_elevation_ffi::CanvasHost;
use super::editor_selt::LoadJob;
use super::editor_terrain::{TerrainChange, TerrainHost, TerrainTab};

impl TerrainHost for CanvasHost {
    fn post(&mut self, change: TerrainChange, world: &mut ee_sim::World) {
        let job = match change {
            TerrainChange::Load(id) => LoadJob::LoadTerrain(id as u32),
            TerrainChange::Unload(id) => LoadJob::UnloadTerrain(id as u32),
        };
        super::editor_selt_direct::post_editor(job, world);
    }
}

/// Load the terrain palette.
pub(super) fn mount_terrain(form: FormKey, index: &mut u32, sim_world: &ee_sim::World) -> Arc<TerrainTab> {
    let model = super::editor_form_ffi::building_model(form);
    let mut t = TerrainTab::from_tables(crate::editor::editor_setnx::load(), form, model);
    t.mount(index);
    t.load_previews(|table| {
        let name =
            crate::gamecpp::db_media::terrain_preview_name(crate::editor::editor_setnx::table(table), sim_world)?;
        crate::iced_ui::theme::texture(&name).ok()
    });
    t.load_palette(terrain_entry, colour_ramp);

    Arc::new(t)
}

fn terrain_entry(table: usize) -> (String, String) {
    let resource = |id: i32| {
        ee_base::util::strings::resource_string_for_get(id as u16)
            .map(|b| String::from_utf8_lossy(&b).trim_end_matches('\0').to_owned())
    };
    let terrain = crate::gamecpp::records::terrain_record(crate::editor::editor_setnx::table(table));
    let Some(name) = resource(terrain.mNameID) else { return Default::default() };
    let index = terrain.mTerrainType as usize;
    let category =
        crate::gamecpp::database::data().terrain_type(index).and_then(|t| resource(t.mNameID)).unwrap_or_default();
    (name, category)
}

fn colour_ramp(index: usize) -> Vec<[f32; 3]> {
    let Some(ty) = crate::gamecpp::database::data().terrain_type(index) else { return Vec::new() };
    (ty.mFirstColor..=ty.mLastColor).map(|i| crate::gamecpp::db_media::terrain_color_at(i as u32)).collect()
}

pub(crate) fn active_tab() -> Option<Arc<TerrainTab>> {
    let tab = crate::editor::editor_form_ffi::shown_tab(EditorPage::Terrain)?;
    crate::editor::editor_groups_ffi::terrain_tab(tab)
}

/// Select a row without synthesizing a toolkit list event.
pub(crate) fn pick_terrain(row: u32, colour: bool, sim_world: &mut ee_sim::World) {
    if let Some(tab) = active_tab() {
        if colour {
            tab.pick_colour(row);
        } else {
            tab.pick_type(&mut CanvasHost, row, sim_world);
        }
    }
}

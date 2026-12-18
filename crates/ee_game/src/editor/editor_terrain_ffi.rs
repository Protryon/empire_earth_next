//! Terrain palette discovery and the editor's game canvas.
#![allow(clippy::unnecessary_cast)] // c_long is 32 bits on Windows, 64 on LP64

use core::ffi::c_void;

use crate::editor::editor_players::SeplHost;
use crate::editor::editor_terrain::{
    TerrainTab, EE_SCREENS_SETN_ENTER, EE_SCREENS_SETN_LEAVE, EE_SCREENS_SETN_MOUSE_MOVE, EE_SCREENS_SETN_UPDATE,
};

struct Host;

impl SeplHost for Host {
    fn op(&mut self, op: u32, p: [usize; 3], i: &mut [i32; 4], f: &mut [f32; 4], sim_world: &mut ee_sim::World) -> i32 {
        use crate::editor::editor_tabsx::{seel, seelx};
        match op {
            crate::editor::editor_terrain::EE_SCREENS_SETN_OP_POST => {
                crate::editor::editor_selt_direct::post_editor(i[0] as u32, i[1] as isize as usize, 0, sim_world);
                0
            }
            900.. => seel(&mut seelx, op, p, i, f, sim_world),
            _ => {
                crate::editor::editor_world::host(crate::sim_world::WorldScope::outputs(sim_world), op, i, f, |i, f| {
                    crate::editor::editor_direct::sepl(None, op, p, i, f, sim_world)
                })
            }
        }
    }
}

use std::sync::Arc;

/// Load the terrain palette.
pub fn ee_screens_setn_new(form: *mut c_void, index: &mut u32, sim_world: &ee_sim::World) -> Arc<TerrainTab> {
    let model = crate::editor::editor_form_ffi::building_model(form as usize);
    let mut t = TerrainTab::from_tables(crate::editor::editor_setnx::load(), form as usize, model);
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
    let category = ee_data::tables::terrain_type(index).and_then(|t| resource(t.mNameID)).unwrap_or_default();
    (name, category)
}

fn colour_ramp(index: usize) -> Vec<[f32; 3]> {
    let Some(ty) = ee_data::tables::terrain_type(index) else { return Vec::new() };
    (ty.mFirstColor..=ty.mLastColor).map(|i| crate::gamecpp::db_media::terrain_color_at(i as u32)).collect()
}

/// The lifecycle and mouse callbacks of the game canvas.
pub fn ee_screens_setn_call(tab: &TerrainTab, what: u32, x: f32, y: f32, sim_world: &mut ee_sim::World) {
    match what {
        EE_SCREENS_SETN_UPDATE => {
            tab.update(&mut Host, sim_world);
            tab.canvas.tick(sim_world);
        }
        EE_SCREENS_SETN_MOUSE_MOVE => {
            tab.mouse_move(&mut Host, [x, y], sim_world);
            tab.canvas.input([x, y], Some(tab), sim_world);
        }
        EE_SCREENS_SETN_ENTER => tab.enter(&mut Host, sim_world),
        EE_SCREENS_SETN_LEAVE => {
            tab.canvas.cancel();
            tab.leave(&mut Host, sim_world);
        }
        _ => {}
    }
}

/// The gate's reads (`EE_SCREENS_SETN_GET_*`, `k` an index).
pub fn ee_screens_setn_get(tab: &TerrainTab, what: u32, k: u32) -> i32 {
    tab.get(what, k)
}

pub(crate) fn active_tab() -> Option<Arc<TerrainTab>> {
    let group = crate::editor::editor_form_ffi::editor_handle(crate::editor::editor_form::EE_SCREENS_SEFM_GROUP + 2);
    crate::editor::editor_groups_ffi::terrain_tab(group)
}

/// Select a row without synthesizing a toolkit list event.
pub(crate) fn pick_terrain(row: u32, colour: bool, sim_world: &mut ee_sim::World) {
    if let Some(tab) = active_tab() {
        if colour {
            tab.pick_colour(row);
        } else {
            tab.pick_type(&mut Host, row, sim_world);
        }
    }
}

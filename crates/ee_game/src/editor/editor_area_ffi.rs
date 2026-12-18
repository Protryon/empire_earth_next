//! Scenario editor area lifecycle and host callbacks. Iced owns the controls.

use crate::editor::editor_form::SharedEditorModel;

use crate::editor::editor_area::AreaScreen;
use crate::editor::editor_players::SeplHost;

struct Host(&'static crate::sim_world::WorldCell);

impl SeplHost for Host {
    fn op(&mut self, op: u32, p: [usize; 3], i: &mut [i32; 4], f: &mut [f32; 4], sim_world: &mut ee_sim::World) -> i32 {
        crate::editor::editor_trigx_ffi::sear(self.0, op, i, f, sim_world).unwrap_or_else(|| {
            crate::editor::editor_hosts::searx(
                crate::gamecpp::records::world_rts(&self.0.shared()).mMap as usize,
                op,
                p,
                i,
                f,
                sim_world,
            )
        })
    }
}

pub(super) struct AreaPage(AreaScreen, &'static crate::sim_world::WorldCell);
impl AreaPage {
    pub(crate) fn new(owner: &'static crate::sim_world::WorldCell, index: &mut u32, model: SharedEditorModel) -> Self {
        // Reserve the label, combo and button indices.
        *index += 3;
        Self(AreaScreen::new(model), owner)
    }
    pub(super) fn call(&self, what: u32, sel: i32, a: i32, sim_world: &mut ee_sim::World) {
        self.0.call(&mut Host(self.1), what, sel, a, sim_world);
    }
    pub(super) fn mouse_move(&self, x: f32, y: f32, sim_world: &mut ee_sim::World) {
        self.0.mouse_move(&mut Host(self.1), x, y, sim_world);
    }
}

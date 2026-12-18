//! `extern "C"` for the scenario editor's elevation tab whole in Rust (`editor_elevation.rs`): the object
//! `EEUIFSEElevation` holds, made, called and freed by it. The shared control ops (below 100) are
//! `ee_screenscpp_sepl` (`Scenario Editor/EESERBUnitTypes.cpp`), the tab's own `editor_tabsx::seel` (over
//! `ee_screenscpp_seelx`, `Scenario Editor/EEUIFSEElevation.cpp`).

use core::ffi::c_void;

use crate::editor::editor_elevation::{ElevationTab, EE_SCREENS_SEEL_MOUSE_MOVE, EE_SCREENS_SEEL_UPDATE};
use crate::editor::editor_players::SeplHost;

struct Host;

impl SeplHost for Host {
    fn op(&mut self, op: u32, p: [usize; 3], i: &mut [i32; 4], f: &mut [f32; 4], sim_world: &mut ee_sim::World) -> i32 {
        if op >= 900 {
            use crate::editor::editor_tabsx::{seel, seelx};
            return seel(&mut seelx, op, p, i, f, sim_world);
        }
        crate::editor::editor_world::host(crate::sim_world::WorldScope::outputs(sim_world), op, i, f, |i, f| {
            crate::editor::editor_direct::sepl(None, op, p, i, f, sim_world)
        })
    }
}

use std::sync::Arc;

pub fn ee_screens_seel_new(form: *mut c_void, index: &mut u32) -> Arc<ElevationTab> {
    Arc::new(ElevationTab::mount(form as usize, &crate::editor::editor_form_ffi::building_model(form as usize), index))
}

/// `Update` (`EE_SCREENS_SEEL_UPDATE`) or `MouseMove` at (`x`, `y`).
pub fn ee_screens_seel_call(tab: &ElevationTab, what: u32, x: f32, y: f32, sim_world: &mut ee_sim::World) {
    match what {
        EE_SCREENS_SEEL_UPDATE => {
            tab.update(&mut Host, sim_world);
            tab.canvas.tick(sim_world);
        }
        EE_SCREENS_SEEL_MOUSE_MOVE => {
            tab.mouse_move(&mut Host, [x, y], sim_world);
            tab.canvas.input([x, y], None, sim_world);
        }
        _ => {}
    }
}

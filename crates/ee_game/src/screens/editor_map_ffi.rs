//! `extern "C"` for the scenario editor's map tab whole in Rust (`editor_map.rs`): the object `EEUIFSEMap` holds,
//! made, called and freed by it, and the kind radio buttons' `Check`. The shared control ops (below 100) are
//! `ee_screenscpp_sepl` (`Scenario Editor/EESERBUnitTypes.cpp`), the tab's own `ee_screenscpp_semp`
//! (`Scenario Editor/EEUIFSEMap.cpp`).

use core::ffi::c_void;

use crate::screens::editor_map::{
    kind_check, MapMode, MapTab, EE_SCREENS_SEMP_CREATE_MAP, EE_SCREENS_SEMP_ENTER, EE_SCREENS_SEMP_SHOW_ELEVATION,
};
use crate::screens::editor_players::SeplHost;

struct Host;

impl SeplHost for Host {
    fn op(&mut self, op: u32, p: [usize; 3], i: &mut [i32; 4], f: &mut [f32; 4]) -> i32 {
        let p = p.map(|x| x as *mut c_void);
        unsafe {
            if op >= 500 {
                crate::screens::editor_direct::semp(op, p.as_ptr(), i.as_mut_ptr(), f.as_mut_ptr())
            } else {
                crate::screens::editor_world::host(op, i, f, |i, f| {
                    crate::screens::editor_direct::sepl(op, p.as_ptr(), i, f)
                })
            }
        }
    }
}

use std::sync::Arc;

/// `EEUIFSEMap`'s constructor: every control made on `form` from the control index `*index` (advanced); `shell` is
/// the C++ `EEUIFSEMap` (the create button's and the elevation file event's). Freed by `ee_screens_semp_free`.
pub fn ee_screens_semp_new(shell: *mut c_void, form: *mut c_void, index: &mut u32) -> Arc<MapTab> {
    let model = crate::screens::editor_form_ffi::building_model(form as usize);
    let tab = if super::editor_form_ffi::model_panels() {
        MapTab::from_tables(&mut Host, model.clone())
    } else {
        MapTab::new(&mut Host, shell as usize, form as usize, index, model.clone())
    };
    let styles = crate::gamecpp::with_world_read_lock(|| {
        use ee_sim::rmap::object::{ee_rmap_generator_count, generator_text};
        (0..ee_rmap_generator_count()).map(|i| generator_text(i, true).to_string_lossy().into_owned()).collect()
    });
    let sizes = ee_data::ffi::game_rules().game_options.map_sizes.iter().map(|s| s.name_id as u32).collect();
    {
        let mut model = model.lock();
        let draft = model.map_mut();
        draft.styles = styles;
        draft.sizes = sizes;
    }
    refresh_files(&tab);
    Arc::new(tab)
}

/// The destructor: every control deleted (the original's order), the object freed.
pub fn ee_screens_semp_free(tab: &MapTab) {
    tab.destroy(&mut Host);
}

/// One of the tab's members (`EE_SCREENS_SEMP_ENTER` ...) with its argument `a`.
pub fn ee_screens_semp_call(tab: &MapTab, what: u32, a: i32) {
    let h = &mut Host;
    match what {
        EE_SCREENS_SEMP_ENTER => {
            refresh_files(tab);
            tab.enter(h);
        }
        EE_SCREENS_SEMP_CREATE_MAP => {
            if tab.model.lock().map_mode == MapMode::Blank {
                capture_elevation(tab);
            } else {
                tab.model.lock().map_elevation = None;
            }
            tab.create_map(h);
        }
        EE_SCREENS_SEMP_SHOW_ELEVATION => tab.show_elevation(h, a != 0),
        _ => {}
    }
}

/// A kind radio button's `Check` after the radio button's own (`id`: 0x6e blank, 0x6f random, 0x6d seeded) or its
/// `HideControls` (`id` 0), over the controls of `form` by id.
pub fn ee_screens_semp_kind(form: *mut c_void, id: u32) {
    if let Some(mode) = MapMode::from_radio(id) {
        crate::screens::editor_form_ffi::select_map_mode(form as usize, mode);
    }
    kind_check(&mut Host, form as usize, id);
}

fn refresh_files(tab: &MapTab) {
    use crate::screens::startup_files::{directory, file_names};
    let names = file_names(&directory(b"data\\Scenarios\\Elevation Maps\\"));
    tab.model.lock().map_mut().refresh_files(names);
}

fn capture_elevation(tab: &MapTab) {
    let elevation = tab.elevation_input(&mut Host, |row| {
        crate::screens::editor_direct::combo_line(tab.elevation_file as _, row as isize)
    });
    tab.model.lock().map_elevation = elevation;
}

/// The scripted editor's `blank` command bypasses the button after setting the file and levels.
pub(crate) fn capture_blank_map_inputs() {
    let group = crate::screens::editor_form_ffi::editor_handle(crate::screens::editor_form::EE_SCREENS_SEFM_GROUP);
    if let Some(tab) = crate::screens::editor_groups_ffi::map_tab(group) {
        capture_elevation(&tab);
    }
}

pub(crate) fn create_from_model() {
    let group = crate::screens::editor_form_ffi::editor_handle(crate::screens::editor_form::EE_SCREENS_SEFM_GROUP);
    if let Some(tab) = crate::screens::editor_groups_ffi::map_tab(group) {
        tab.create_from_model(&mut Host);
    }
}

/// The map action receives the inputs captured at submission, even when run after another edit.
pub(crate) fn elevation_input() -> Option<crate::screens::editor_map::MapElevation> {
    crate::screens::editor_form_ffi::editor_snapshot().map_elevation
}

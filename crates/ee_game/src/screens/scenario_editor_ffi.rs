//! The scenario editor's events' host over the C++ calls (`scenario_editor.rs`; `ee_screenscpp_se`,
//! `Scenario Editor/EESEEvents.cpp`).

use crate::screens::menus_ffi::Form;
use crate::screens::scenario_editor::SeHost;

struct Editor<'a>(&'a mut Form);

impl SeHost for Editor<'_> {
    fn show_effect_line(&mut self, visible: bool) {
        use crate::screens::editor_tscreen::EffectText;
        crate::screens::editor_form_ffi::update_model(self.0 .0 as usize, |m| {
            m.trigger_draft.effect_text[EffectText::Line as usize].visible = visible;
        });
    }

    fn select_elevation_tool(&mut self) {
        let id = self.call(crate::screens::scenario_editor::EE_SCREENS_SE_OP_ENTITY_ID, 0, 0);
        if let Some(tool) = crate::screens::editor_elevation::ElevationTool::from_radio(id) {
            crate::screens::editor_form_ffi::update_model(self.0 .0 as usize, |m| m.elevation.select(tool));
        }
    }

    // (the toolkit's ops answered in Rust: editor_direct.rs)
    fn call(&mut self, op: u32, a: u32, b: u32) -> u32 {
        if let Some(r) = crate::screens::editor_direct::se(self.0 .0, self.0 .1, op, a, b) {
            return r;
        }
        use crate::screens::editor_tabsx as tabsx;
        let form = self.0 .0 as usize;
        if let Some(r) = tabsx::se(&mut crate::screens::editor_sefmx::cpp, &mut tabsx::sex, form, op, a, b) {
            return r;
        }
        // (once EESEEvents.cpp's ee_screenscpp_se)
        use crate::screens::scenario_editor::{EE_SCREENS_SE_OP_IN_EDITOR, EE_SCREENS_SE_OP_OPEN_CIV_BUILDER};
        match op {
            EE_SCREENS_SE_OP_IN_EDITOR => crate::screens::ui_objects::in_scenario_editor() as u32,
            EE_SCREENS_SE_OP_OPEN_CIV_BUILDER => crate::screens::editor_sefmx::cpp(
                crate::screens::editor_sefmx::EE_SCREENS_SEFMX_OPEN_CIV_BUILDER,
                [0, form, 0],
                &mut [0; 4],
                &mut [0.0; 4],
            ) as u32,
            _ => 0,
        }
    }
}

/// One of the editor's events and its result; `None` for another form's.
pub(crate) fn dispatch(host: &mut Form, event: u32) -> Option<i32> {
    crate::screens::scenario_editor::dispatch(&mut Editor(host), event)
}

/// Repeated clicks on the same row still center the camera.
pub(crate) fn select_object_unit(form: usize, line: u32) {
    let mut valid = false;
    crate::screens::editor_form_ffi::update_model(form, |m| {
        if (line as usize) < m.object_fields.unit_labels.len() {
            m.object_fields.unit_line = Some(line as usize);
            valid = true;
        }
    });
    if valid {
        let mut host = Form(form as _, std::ptr::null_mut());
        crate::screens::scenario_editor::center_object_unit(&mut Editor(&mut host), line);
    }
}

/// Mode changes can come from an entry load, the editor or a replay.
pub(crate) fn select_object_mode(form: usize, mode: crate::screens::editor_object::ObjectMode) {
    let mut host = Form(form as _, std::ptr::null_mut());
    let on_map = mode == crate::screens::editor_object::ObjectMode::Map;
    if (Editor(&mut host).call(crate::screens::scenario_editor::EE_SCREENS_SE_OP_OBJECT_IS_MAP, 0, 0) != 0) == on_map {
        return;
    }
    crate::screens::scenario_editor::set_object_mode(&mut Editor(&mut host), on_map);
}

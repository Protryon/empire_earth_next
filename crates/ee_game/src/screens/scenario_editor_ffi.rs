//! Dispatch editor commands to the live form without a control entity.
use crate::screens::scenario_editor::SeHost;

struct Editor(usize);

impl SeHost for Editor {
    fn call(&mut self, op: u32, a: u32, _b: u32, sim_world: &mut ee_sim::World) -> u32 {
        use crate::screens::editor_tabsx as tabsx;
        let form = self.0;
        if let Some(r) = tabsx::se(
            &mut crate::screens::editor_sefmx::cpp,
            &mut |op, p, i, f, sim_world| tabsx::sex(op, p, i, f, sim_world),
            form,
            op,
            a,
            sim_world,
        ) {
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
                sim_world,
            ) as u32,
            _ => 0,
        }
    }
}

/// One of the editor's events and its result; `None` for another form's.
pub(crate) fn dispatch(form: usize, event: u32, sim_world: &mut ee_sim::World) -> Option<i32> {
    crate::screens::scenario_editor::dispatch(&mut Editor(form), event, sim_world)
}

/// Repeated clicks on the same row still center the camera.
pub(crate) fn select_object_unit(form: usize, line: u32, sim_world: &mut ee_sim::World) {
    let mut valid = false;
    crate::screens::editor_form_ffi::update_model(form, |m| {
        if (line as usize) < m.object_fields.unit_labels.len() {
            m.object_fields.unit_line = Some(line as usize);
            valid = true;
        }
    });
    if valid {
        crate::screens::scenario_editor::center_object_unit(&mut Editor(form), line, sim_world);
    }
}

/// Mode changes can come from an entry load, the editor or a replay.
pub(crate) fn select_object_mode(
    form: usize,
    mode: crate::screens::editor_object::ObjectMode,
    sim_world: &mut ee_sim::World,
) {
    let on_map = mode == crate::screens::editor_object::ObjectMode::Map;
    if (Editor(form).call(crate::screens::scenario_editor::EE_SCREENS_SE_OP_OBJECT_IS_MAP, 0, 0, sim_world) != 0)
        == on_map
    {
        return;
    }
    crate::screens::scenario_editor::set_object_mode(&mut Editor(form), on_map, sim_world);
}

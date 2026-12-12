use ee_ui::direct::{self, Cpp};

/// Trigger group operations.
pub(crate) fn setsx(op: u32, p: [usize; 3], i: &[i32; 4], _f: &[f32; 4]) -> Option<i32> {
    use crate::screens::editor_trigx::*;
    let t = p[0] as Cpp;
    match op {
        EE_SCREENS_SETSX_GROUP_ENABLE => {
            let by_id = ee_ui::formobj::EeUiFormCall::EntityGroupById;
            let g = direct::form_call(t, by_id, i[0] as u32 as isize, 0);
            direct::group_call(g as Cpp, ee_ui::groupobj::EeUiEntityGroupCall::Enable, 0);
        }
        _ => return None,
    }
    Some(0)
}

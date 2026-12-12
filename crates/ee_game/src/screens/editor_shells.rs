//! Shared control construction for the remaining editor widgets.
#![allow(clippy::unnecessary_cast)] // c_long and c_ulong are 32 bits on Windows, 64 on LP64

use core::ffi::c_void;

use ee_ui::control_make::{EeUiTableKind as K, EeUiTableMake as Make};
use ee_ui::direct::{self, Cpp};
use ee_ui::rect::UiRect;

/// The arguments every control takes (`GERectangle(left, top, right, bottom)`), the rest zero.
pub(crate) fn args(id: u32, form: usize, index: u32, border: u32, r: [f32; 4]) -> Make {
    let rect = UiRect::new(r[0], r[1], r[2], r[3]);
    Make::of(K::TextLabel, id as u32, form as *mut c_void, index as u32, border, rect)
}

/// `GERectangle(GE2DPoint(x, y), w, h)`: the right and bottom edges inside.
pub(crate) fn sized(x: f32, y: f32, w: f32, h: f32) -> [f32; 4] {
    [x, y, x + (w - 1.0), y + (h - 1.0)]
}

fn shell(kind: u32, a: &[i64], m: &Make) -> usize {
    // SAFETY: the paint control copies its arguments during construction.
    unsafe { crate::screens::ui_make::make_shell(m, kind, a) as usize }
}

/// `EESEOut`: the made control into i0 (low 32 bits) and i1 (high).
fn out(i: &mut [i32; 4], c: usize) -> i32 {
    i[0] = c as u64 as u32 as i32;
    i[1] = (c as u64 >> 32) as u32 as i32;
    0
}

/// The form's statements answered in Rust (were `ee_screenscpp_sefmx` cases): the controls it makes on the form p1
/// (out in i0 and i1).
pub(crate) fn sefmx(op: u32, p: [usize; 3], i: &mut [i32; 4], _f: &mut [f32; 4]) -> Option<i32> {
    use crate::screens::editor_ids::*;
    use crate::screens::editor_sefmx::*;
    use crate::screens::editor_tabsx::EE_SCREENS_SEELX_NEW_PAINT;
    use crate::screens::shells_paint::EE_SCREENS_SK_PAINT_ELEVATION;
    let form = p[1];
    let seelx = |k: u32| EE_SCREENS_SEFMX_SEELX + k;
    let c = match op {
        _ if op == seelx(EE_SCREENS_SEELX_NEW_PAINT) => {
            let a = [p[2] as i64];
            let w = crate::screens::editor_form::editor_width();
            let r = sized(0.0, 0.0, w, 606.0);
            let m = args(EE_SCREENS_SE_ELEVATION_PAINT as u32, form, i[0] as u32, 0, r);
            shell(EE_SCREENS_SK_PAINT_ELEVATION, &a, &m)
        }
        _ => return None,
    };
    Some(out(i, c))
}

/// The terrain tab's statements answered in Rust (were `ee_screenscpp_setnx` cases): its paint area on the form p1,
/// out in the slot p0.
pub(crate) fn setnx(op: u32, p: [usize; 3], i: &[i32; 4], f: &[f32; 4]) -> Option<i32> {
    use crate::screens::editor_setnx::EE_SCREENS_SETNX_PAINT_NEW;
    use crate::screens::shells_paint::EE_SCREENS_SK_TERRAIN_PAINT;
    if op != EE_SCREENS_SETNX_PAINT_NEW {
        return None;
    }
    // SAFETY: TerrainTab::add_canvas passes the scroll and tab handles together.
    let a = unsafe { *(p[2] as *const [usize; 2]) }.map(|v| v as i64);
    let m = args(205, p[1], i[0] as u32, 0, *f);
    let c = shell(EE_SCREENS_SK_TERRAIN_PAINT, &a, &m);
    // SAFETY: p0 the statement's out slot
    unsafe { *(p[0] as *mut usize) = c };
    Some(0)
}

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

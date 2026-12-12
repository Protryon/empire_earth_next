//! Shared scenario data and localized text for the editor’s condition and effect pages.

// (the casts of the C `unsigned long`s are no-ops on Windows and conversions on LP64)
#![allow(clippy::unnecessary_cast)]
#![cfg_attr(test, allow(dead_code))]

#[cfg(not(test))]
use core::ffi::c_void;

use ee_ui::direct::{self, Cpp};
use ee_ui::obj::EeUiOp;

use crate::screens::editor_effects::*;
use crate::screens::hud_direct::{label_set_text, resource_string};

/// `SeetWrite`: the text into the buffer `out` (capacity `cap`, not terminated) -> its whole length.
///
/// # Safety
/// `out` holds `cap` bytes (or `cap` is not positive).
unsafe fn write(out: usize, cap: i32, text: &[u8]) -> i32 {
    let n = text.len().min(cap.max(0) as usize);
    if n > 0 {
        // SAFETY: the contract
        unsafe { core::ptr::copy_nonoverlapping(text.as_ptr(), out as *mut u8, n) };
    }
    text.len() as i32
}

/// The language string `id` (`gResource->GetString` into an empty string: empty when there is none).
fn string(id: i32) -> Vec<u8> {
    resource_string(id as u32 as i64).unwrap_or_default().to_vec()
}

/// Read scenario data and localized strings shared by both trigger screens.
///
/// # Safety
/// For string requests p2 points to a writable buffer of the indicated length.
pub unsafe fn seet(condition: bool, op: u32, p: [usize; 3], i: &mut [i32; 4], _f: &mut [f32; 4]) -> Option<i32> {
    Some(match op {
        // class i2's name string (`gUnitClassTable[i2]`'s record)
        EE_SCREENS_SEET_OP_UNIT_NAME => {
            let c = crate::gamecpp::records::uc_at(i[2] as usize);
            // SAFETY: a listed class's record
            unsafe { (*crate::gamecpp::records::uc_fields(c)).mNameStringID as i32 }
        }
        // the effect's objects (the effect screen's only: its record's list)
        EE_SCREENS_SEET_OP_OBJECT_COUNT if !condition => ee_sim::ids::ScenarioElementId::from_raw(p[1] as u64)
            .and_then(|id| ee_sim::scenario::store::with_effect(id, |e| e.mObjects.items.len() as i32))
            .unwrap_or(0),
        EE_SCREENS_SEET_OP_OBJECT if !condition => ee_sim::ids::ScenarioElementId::from_raw(p[1] as u64)
            .and_then(|id| ee_sim::scenario::store::with_effect(id, |e| e.mObjects.items[i[2] as usize] as i32))
            .unwrap_or(0),
        EE_SCREENS_SEET_OP_STRING => {
            // SAFETY: p2 holds i1 bytes
            unsafe { write(p[2], i[1], &string(i[2])) }
        }
        _ => return None,
    })
}

// ---------------------------------------------------------------------------------------- the editor's events

/// The editor events' host ops on the toolkit answered in Rust (`ee_screenscpp_se`, `Scenario Editor/EESEEvents.cpp`):
/// `form` is the editor's form, `entity` the event's control. `None`: the C++ host's.
pub fn se(form: Cpp, entity: Cpp, op: u32, a: u32, b: u32) -> Option<u32> {
    use crate::screens::scenario_editor::*;
    let by_id =
        |id: u32| direct::form_call(form, ee_ui::formobj::EeUiFormCall::ControlById, id as u32 as isize, 0) as Cpp;
    Some(match op {
        EE_SCREENS_SE_OP_ENTITY_ID => direct::with_fields(entity, |r| r.mId).unwrap_or(0) as u32,
        EE_SCREENS_SE_OP_SHOW => {
            let c = by_id(a);
            if !c.is_null() {
                direct::control_virtual(c, EeUiOp::SetDisplayMode, b as u32 as isize, 0, &mut [0.0; 4]);
            }
            0
        }
        _ => return None,
    })
}

// ---------------------------------------------------------------------------------------- the shared maker's host

/// Construct a resource string, a number or both in display order.
pub fn sepl_text(kind: u32, string_id: u32, number: i32) -> Vec<u8> {
    use crate::screens::editor_players::*;
    let s = || string(string_id as i32);
    match kind {
        EE_SCREENS_SEPL_TEXT_STRING => s(),
        EE_SCREENS_SEPL_TEXT_NUMBER => number.to_string().into_bytes(),
        EE_SCREENS_SEPL_TEXT_STRING_NUMBER => [s(), b" ".to_vec(), number.to_string().into_bytes()].concat(),
        _ => Vec::new(),
    }
}

/// The shared maker's host ops on the toolkit answered in Rust (`ee_screenscpp_sepl`,
/// `Scenario Editor/EESERBUnitTypes.cpp`): p0 the control, p1 a second handle, i and f as the host's. `None`: the
/// C++ host's.
///
/// # Safety
/// `p` are the host's arguments for `op` (live controls, the buffers the op names).
pub unsafe fn sepl_direct(op: u32, p: [usize; 3], i: &mut [i32; 4], f: &mut [f32; 4]) -> Option<i32> {
    use crate::screens::editor_players::*;
    let c = p[0] as Cpp;
    Some(match op {
        EE_SCREENS_SEPL_OP_RECT => {
            *f = direct::with_fields(c, |r| {
                [r.mRectangle.left, r.mRectangle.top, r.mRectangle.right, r.mRectangle.bottom]
            })
            .unwrap_or([0.0; 4]);
            0
        }
        EE_SCREENS_SEPL_OP_SET_DISPLAY => {
            direct::control_virtual(c, EeUiOp::SetDisplayMode, i[0] as u32 as isize, 0, &mut [0.0; 4]);
            0
        }
        EE_SCREENS_SEPL_OP_DISPLAY => direct::with_fields(c, |r| r.mDisplayMode).unwrap_or(0) as i32,
        EE_SCREENS_SEPL_OP_MAX_PLAYERS => crate::gamecpp::records::g_fields().mMaxPlayers as i32,
        EE_SCREENS_SEPL_OP_LIST_CLEAR => {
            direct::list_op(c, EeUiOp::ListDeleteAll, 0, 0, 0);
            0
        }
        EE_SCREENS_SEPL_OP_LABEL_TEXT => {
            label_set_text(c, &sepl_text(i[0] as u32, i[1] as u32, i[2] as i32));
            0
        }
        _ => return None,
    })
}

/// The shared maker's host: an op answered in Rust ([`sepl_direct`]), else the C++'s `ee_screenscpp_sepl`.
///
/// # Safety
/// As `ee_screenscpp_sepl`: `p` points at the three handles of the op.
#[cfg(not(test))]
pub(crate) unsafe fn sepl(op: u32, p: *const *mut c_void, i: &mut [i32; 4], f: &mut [f32; 4]) -> i32 {
    // SAFETY: the contract (three handles)
    let q = unsafe { [*p as usize, *p.add(1) as usize, *p.add(2) as usize] };
    // SAFETY: the contract
    if let Some(r) = unsafe { sepl_direct(op, q, i, f) } {
        return r;
    }
    // the statement sequences composed in Rust (editor_sepl.rs) over the C++'s single statements
    let mut x = |op: u32, p: [usize; 3], i: &mut [i32; 4], f: &mut [f32; 4]| -> i32 {
        let mut cpp = |op: u32, p: [usize; 3], i: &mut [i32; 4], f: &mut [f32; 4]| -> i32 {
            if let Some(r) =
                crate::screens::editor_seplx::record(op, i, f).or_else(|| crate::screens::editor_seplx::counted(op, p))
            {
                return r;
            }
            if let Some(r) = crate::screens::editor_seplx::lists(op, p, i) {
                return r;
            }
            if let Some(r) = crate::screens::editor_shells::sepx(op, p, i, f) {
                return r;
            }
            if let Some(r) = crate::screens::editor_tech::sepx(op, i, f) {
                return r;
            }
            crate::screens::editor_more_direct::sepx(op, p, i).unwrap_or(0)
        };
        if crate::screens::editor_seplx::needs_prestep(op) {
            // SAFETY: the maker's statements take its live record in p0
            let c = unsafe { *(p[0] as *const crate::screens::editor_players::EeScreensSeplCtl) };
            crate::screens::editor_seplx::prestep(&mut cpp, &c);
        }
        cpp(op, p, i, f)
    };
    if let Some(r) = crate::screens::editor_sepl::compose(&mut x, op, q, i, f) {
        return r;
    }
    if let Some(r) = crate::screens::editor_tech::sepl(op, i) {
        return r;
    }
    // (the C++ host, `ee_screenscpp_sepl`, is gone since UI round 14: an op nothing answers is 0, as its default was)
    crate::screens::editor_more_direct::sepl(op, q, i).unwrap_or(0)
}

// ---------------------------------------------------------------------------------------- the object screen's host

/// Read the object editor's localized strings.
///
/// # Safety
/// `p` are the host's arguments for `op` (live controls, the buffers the op names).
pub unsafe fn seob(op: u32, p: [usize; 3], i: &mut [i32; 4]) -> Option<i32> {
    use crate::screens::editor_object::*;
    Some(match op {
        EE_SCREENS_SEOB_OP_TEXT if i[0] == EE_SCREENS_SEOB_TEXT_STRING => {
            let text = string(i[1]);
            // SAFETY: p0 holds i2 bytes
            unsafe { write(p[0], i[2], &text) }
        }
        _ => return None,
    })
}

// ------------------------------------------------------------------------- the trigger tab's and trigger screen's

/// The trigger tab's host ops on its list and groups answered in Rust (`ee_screenscpp_sets`,
/// `Scenario Editor/EESETriggerScreen.cpp`; p0 the list or a control), and the trigger screen's event slot
/// (`ee_screenscpp_setr`, `EESETSTrigger.cpp`). `None`: the C++ host's.
pub fn sets(op: u32, p: [usize; 3], i: &[i32; 4]) -> Option<i32> {
    use crate::screens::editor_tscreen::*;
    let c = p[0] as Cpp;
    Some(match op {
        EE_SCREENS_SETS_OP_DEBUG_IDS => ee_sim::ids::ScenarioManagerId::from_raw(
            crate::gamecpp::records::g_fields().mScenarioManager as usize as u64,
        )
        .and_then(|mid| ee_sim::scenario::store::with_manager(mid, |mgr| mgr.fields.mShowDebugIDs as i32))
        .unwrap_or(0),
        EE_SCREENS_SETS_OP_GROUP => {
            form_group_enable(c, i[0], i[1] != 0);
            0
        }
        _ => return None,
    })
}

fn form_group_enable(form: Cpp, group: i32, on: bool) {
    let g = direct::form_call(form, ee_ui::formobj::EeUiFormCall::EntityGroup, group as u32 as isize, 0);
    let call =
        if on { ee_ui::groupobj::EeUiEntityGroupCall::Enable } else { ee_ui::groupobj::EeUiEntityGroupCall::Disable };
    direct::group_call(g as Cpp, call, 0);
}

// ---------------------------------------------------------------------------------------------- the map tab's host

// ------------------------------------------------------------------------------------------ the editor form's host

/// The editor form's host ops on the toolkit answered in Rust (`ee_screenscpp_sefm`,
/// `Scenario Editor/EEUIFScenarioEditor.cpp`; p0 a control, p1 the form or a text). `None`: the C++ host's.
///
/// # Safety
/// `p` are the host's arguments for `op` (the live form and controls, a live `UWideString` the op names).
pub unsafe fn sefm(op: u32, p: [usize; 3], i: &[i32; 4]) -> Option<i32> {
    use crate::screens::editor_form::*;
    use ee_ui::formobj::EeUiFormCall;
    let form = p[1] as Cpp;
    Some(match op {
        EE_SCREENS_SEFM_OP_GROUP_ENABLE => {
            let g = direct::form_call(form, EeUiFormCall::EntityGroup, i[0] as u32 as isize, 0);
            let call = if i[1] != 0 {
                ee_ui::groupobj::EeUiEntityGroupCall::Enable
            } else {
                ee_ui::groupobj::EeUiEntityGroupCall::Disable
            };
            direct::group_call(g as Cpp, call, 0);
            0
        }
        EE_SCREENS_SEFM_OP_CAPTURED => {
            let call = if i[0] != 0 { EeUiFormCall::KeyboardCaptured } else { EeUiFormCall::MouseCaptured };
            (direct::form_call(form, call, 0, 0) != 0) as i32
        }
        _ => return None,
    })
}

#[cfg(test)]
#[path = "editor_direct_tests.rs"]
mod tests;

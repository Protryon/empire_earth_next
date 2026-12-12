//! `extern "C"` for the scenario editor's object screen whole in Rust (`editor_object.rs`): the object
//! `EESETSObject` holds, made, called and freed by it. The shared control ops (below 100) are
//! `ee_screenscpp_sepl` (`Scenario Editor/EESERBUnitTypes.cpp`), the screen's own `ee_screenscpp_seob`
//! (`Scenario Editor/EESETSObject.cpp`).

use core::ffi::c_void;

use crate::screens::editor_object::Object;
use crate::screens::editor_object::*;
use crate::screens::editor_players::SeplHost;

struct Host;

impl ObjectHost for Host {
    fn unit_sets(&mut self) -> Vec<(u32, Vec<u8>)> {
        use ee_sim::app::unit_sets;
        (0..unit_sets::ee_unit_sets_count())
            .filter(|&id| unit_sets::set_shown(id))
            .map(|id| {
                let mut name = unit_sets::set_name(id).unwrap_or_default();
                if name.last() == Some(&0) {
                    name.pop();
                }
                (id as u32, name)
            })
            .collect()
    }

    fn class_name(&mut self, id: u32) -> Vec<u8> {
        let name = if id == 0 {
            EE_SCREENS_SEOB_IDS_ANY_CLASS
        } else {
            let token = crate::gamecpp::records::world_read();
            ee_sim::world::ClassView::by_index(&token, id as usize)
                .map_or(0, |c| c.unit_class().fields.mNameStringID as u32)
        };
        crate::screens::hud_direct::resource_string(name as i64).unwrap_or_default().to_vec()
    }

    fn scenario_names(&mut self, kind: u32) -> Vec<String> {
        let manager = crate::screens::editor_trigx_ffi::scenario_manager();
        let mut names = Vec::new();
        ee_sim::scenario::entry::ee_scenario_en_list_names(manager, kind, &mut names);
        names.into_iter().map(|name| String::from_utf8_lossy(&name).into_owned()).collect()
    }
}

impl SeplHost for Host {
    fn op(&mut self, op: u32, p: [usize; 3], i: &mut [i32; 4], f: &mut [f32; 4]) -> i32 {
        let p = p.map(|x| x as *mut c_void);
        unsafe {
            if op >= 100 {
                if let Some(r) = crate::screens::editor_direct::seob(op, p.map(|x| x as usize), i) {
                    return r;
                }
                if let Some(r) = crate::screens::editor_trigx_ffi::seob(op, p.map(|x| x as usize), i, f) {
                    return r;
                }
                crate::screens::editor_hosts::seobx(op, p.map(|x| x as usize), i, f)
            } else {
                crate::screens::editor_world::host(op, i, f, |i, f| {
                    crate::screens::editor_direct::sepl(op, p.as_ptr(), i, f)
                })
            }
        }
    }
}

/// The object screen (opaque to C++).
pub struct EeScreensSeObject(Object);

/// `EESETSObject`'s constructor: every control made on `form` from the control index `*index` (advanced).
/// Freed by `ee_screens_seob_free`.
///
/// # Safety
/// `index` points at the form's next control index.
pub unsafe fn ee_screens_seob_new(form: *mut c_void, index: *mut u32) -> *mut EeScreensSeObject {
    let mut next = unsafe { *index };
    let o = Object::new(
        &mut Host,
        form as usize,
        &mut next,
        crate::screens::editor_form_ffi::building_model(form as usize),
        crate::screens::editor_hosts::font_height(crate::screens::editor_shells::sepl_font(
            crate::screens::editor_players::EE_SCREENS_SEPL_FONT_SCREEN,
        ) as _) as f32,
    );
    unsafe { *index = next };
    Box::into_raw(Box::new(EeScreensSeObject(o)))
}

/// The destructor: every control deleted (the original's order), the object freed.
///
/// # Safety
/// `screen` comes from `ee_screens_seob_new` (or is NULL) and is not used again.
pub unsafe fn ee_screens_seob_free(screen: *mut EeScreensSeObject) {
    if screen.is_null() {
        return;
    }
    let b = unsafe { Box::from_raw(screen) };
    b.0.destroy(&mut Host);
}

/// One of the screen's members (`EE_SCREENS_SEOB_REFRESH` ...) with its arguments; `GetIsSelectOnMap`'s answer.
///
/// # Safety
/// `screen` comes from `ee_screens_seob_new` (or is NULL).
pub unsafe fn ee_screens_seob_call(screen: *const EeScreensSeObject, what: u32, a: u32, b: u32) -> u32 {
    if screen.is_null() {
        return 0;
    }
    // shared: a host call can come back into the screen (a mode radio's event refreshes it)
    let o = unsafe { &(*screen).0 };
    let h = &mut Host;
    match what {
        EE_SCREENS_SEOB_REFRESH => o.refresh(h),
        EE_SCREENS_SEOB_SHOW => o.show(h),
        EE_SCREENS_SEOB_HIDE => o.hide(h),
        EE_SCREENS_SEOB_CLEAR_UNIT_LIST => o.clear_unit_list(h),
        EE_SCREENS_SEOB_DEACTIVATE => o.deactivate(h),
        EE_SCREENS_SEOB_LIST_OP => o.list_op(h, a as i32, b),
        EE_SCREENS_SEOB_ACTIVATE => o.activate(h),
        EE_SCREENS_SEOB_STORE => o.store(h, a),
        EE_SCREENS_SEOB_LOAD => {
            o.load(h, a, |mode| crate::screens::scenario_editor_ffi::select_object_mode(o.form, mode))
        }
        EE_SCREENS_SEOB_UPDATE_SELECTION => o.update_selection(h, a),
        EE_SCREENS_SEOB_IS_SELECT_ON_MAP => return o.is_select_on_map() as u32,
        EE_SCREENS_SEOB_SET_SELECT_ON_MAP => {
            o.set_mode(if a != 0 { ObjectMode::Map } else { ObjectMode::Specification })
        }
        EE_SCREENS_SEOB_CLEAR_UNIT_IDS => o.unit_ids.borrow_mut().clear(),
        _ => {}
    }
    0
}

/// `MouseMove` at (x, y).
///
/// # Safety
/// `screen` comes from `ee_screens_seob_new` (or is NULL).
pub unsafe fn ee_screens_seob_mouse_move(screen: *const EeScreensSeObject, x: f32, y: f32) {
    if !screen.is_null() {
        unsafe { &(*screen).0 }.mouse_move(&mut Host, x, y);
    }
}

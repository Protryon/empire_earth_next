//! Scenario editor groups retain shared tabs. A group token identifies the
//! active tab, and dispatch clones it before calling reentrant host code.

use core::ffi::c_void;
use std::sync::{Arc, Mutex};

use crate::screens::editor_elevation::*;
use crate::screens::editor_elevation_ffi::*;
use crate::screens::editor_form::*;
use crate::screens::editor_groups::*;
use crate::screens::editor_instructions_ffi;
use crate::screens::editor_map::*;
use crate::screens::editor_map_ffi::*;
use crate::screens::editor_terrain::*;
use crate::screens::editor_terrain_ffi::*;
use crate::screens::editor_tscreen_ffi::*;
use crate::screens::editor_unit::UnitTab;
use crate::screens::editor_unit_ffi::*;
use crate::screens::{editor_players::Players, editor_players_ffi};

/// A tab group (opaque handle type; its integer value is 1-based `tab + 1` into [`GROUPS`]).
pub struct EeScreensSeGroup;

#[derive(Clone)]
enum TabObj {
    None,
    Map(Arc<MapTab>),
    Instructions(super::editor_form::SharedEditorModel),
    Elevation(Arc<ElevationTab>),
    Terrain(Arc<TerrainTab>),
    Units(Arc<UnitTab>),
    Players(Arc<Players>),
    Triggers(Arc<TriggerPages>),
}

struct GroupState {
    tab: u32,
    obj: Mutex<TabObj>,
    parts: usize,
}

const TAB_COUNT: usize = 7;

static GROUPS: Mutex<[Option<Arc<GroupState>>; TAB_COUNT]> = Mutex::new([const { None }; TAB_COUNT]);

fn group_slot(g: usize) -> Option<usize> {
    let idx = g.checked_sub(1)?;
    (idx < TAB_COUNT).then_some(idx)
}

fn get_group(g: usize) -> Option<Arc<GroupState>> {
    let idx = group_slot(g)?;
    GROUPS.lock().unwrap_or_else(|e| e.into_inner())[idx].clone()
}

/// Returns the active [`MapTab`] for group or tab token `g`, if present.
pub fn map_tab(g: usize) -> Option<Arc<MapTab>> {
    let group = get_group(g)?;
    let guard = group.obj.lock().unwrap_or_else(|e| e.into_inner());
    match &*guard {
        TabObj::Map(t) => Some(t.clone()),
        _ => None,
    }
}

/// Elevation actions re-anchor the current stroke after the map height changes.
pub(crate) fn store_mouse_tile() {
    let Some(group) = get_group(TAB_ELEVATION as usize + 1) else { return };
    let obj = group.obj.lock().unwrap_or_else(|e| e.into_inner()).clone();
    if let TabObj::Elevation(t) = obj {
        t.canvas.store_mouse_tile();
    }
}

/// Returns the active [`TerrainTab`] for group or tab token `g`, if present.
pub fn terrain_tab(g: usize) -> Option<Arc<TerrainTab>> {
    let group = get_group(g)?;
    let guard = group.obj.lock().unwrap_or_else(|e| e.into_inner());
    match &*guard {
        TabObj::Terrain(t) => Some(t.clone()),
        _ => None,
    }
}

/// Clone the tab before dispatch. Build and cancellation callbacks can reenter
/// the registry, and the form may already be gone when a queued update arrives.
pub(crate) fn unit_tab(g: usize) -> Option<Arc<UnitTab>> {
    let group = get_group(g)?;
    let guard = group.obj.lock().unwrap_or_else(|e| e.into_inner());
    match &*guard {
        TabObj::Units(t) => Some(t.clone()),
        _ => None,
    }
}

/// Return a shared tab without retaining the registry lock across a callback.
pub(crate) fn players_tab(g: usize) -> Option<Arc<Players>> {
    let group = get_group(g)?;
    let guard = group.obj.lock().unwrap_or_else(|e| e.into_inner());
    match &*guard {
        TabObj::Players(t) => Some(t.clone()),
        _ => None,
    }
}

/// Keep all detail pages alive during trigger dispatch and release the
/// group registry before entering any of the five page callbacks.
pub(crate) fn trigger_tab(g: usize) -> Option<Arc<TriggerPages>> {
    let group = get_group(g)?;
    let guard = group.obj.lock().unwrap_or_else(|e| e.into_inner());
    match &*guard {
        TabObj::Triggers(t) => Some(t.clone()),
        _ => None,
    }
}

/// `CreateTabGroup`: the tab `tab`'s group, its controls made on `form` from the control index `*index` (advanced);
/// `parts` the unit tab's C++ shell.
///
/// # Safety
/// `index` points at the form's next control index; the pointers are the form's.
pub unsafe fn ee_screens_segr_new(
    tab: u32,
    form: *mut c_void,

    parts: *mut c_void,
    index: *mut u32,
) -> *mut EeScreensSeGroup {
    let idx = tab as usize;
    if idx >= TAB_COUNT {
        return core::ptr::null_mut();
    }
    let id = idx + 1;
    let group = Arc::new(GroupState { tab, obj: Mutex::new(TabObj::None), parts: parts as usize });
    GROUPS.lock().unwrap_or_else(|e| e.into_inner())[idx] = Some(group.clone());

    let obj = unsafe {
        match tab {
            TAB_MAP => TabObj::Map(ee_screens_semp_new(form, &mut *index)),
            TAB_ELEVATION => TabObj::Elevation(ee_screens_seel_new(form, &mut *index)),
            TAB_TERRAIN => TabObj::Terrain(ee_screens_setn_new(form, &mut *index)),
            TAB_UNITS => TabObj::Units(ee_screens_seun_new(parts as usize, form as usize, &mut *index)),
            TAB_TRIGGERS => TabObj::Triggers(Arc::new(TriggerPages::new(form, &mut *index))),
            TAB_PLAYERS => TabObj::Players(editor_players_ffi::create(form as usize, &mut *index)),
            TAB_INSTRUCTIONS => TabObj::Instructions(editor_instructions_ffi::create(form as usize, &mut *index)),
            _ => TabObj::None,
        }
    };
    *group.obj.lock().unwrap_or_else(|e| e.into_inner()) = obj;
    id as *mut EeScreensSeGroup
}

/// The destructor: the tab freed (its controls deleted), the group freed -> the unit tab's C++ parts, for the C++ to
/// delete (NULL for the other tabs).
pub fn ee_screens_segr_free(g: *mut EeScreensSeGroup) -> *mut c_void {
    let Some(idx) = group_slot(g as usize) else {
        return core::ptr::null_mut();
    };
    let Some(group) = GROUPS.lock().unwrap_or_else(|e| e.into_inner())[idx].take() else {
        return core::ptr::null_mut();
    };
    let obj = core::mem::replace(&mut *group.obj.lock().unwrap_or_else(|e| e.into_inner()), TabObj::None);
    match (group.tab, obj) {
        (TAB_ELEVATION, TabObj::Elevation(t)) => t.canvas.cancel(),
        (TAB_TERRAIN, TabObj::Terrain(t)) => t.canvas.cancel(),
        (TAB_UNITS, TabObj::Units(t)) => ee_screens_seun_free(&t),
        _ => {}
    }
    group.parts as *mut c_void
}

/// Return the one-based group token for an initialized tab, or null while building.
pub fn ee_screens_segr_tab(g: *const EeScreensSeGroup) -> *mut c_void {
    let Some(group) = get_group(g as usize) else {
        return core::ptr::null_mut();
    };
    let guard = group.obj.lock().unwrap_or_else(|e| e.into_inner());
    match &*guard {
        TabObj::None => core::ptr::null_mut(),
        _ => (group.tab as usize + 1) as *mut c_void,
    }
}

/// The unit tab's C++ parts (its shell, `EESEUnit`; NULL for the other tabs).
pub fn ee_screens_segr_parts(g: *const EeScreensSeGroup) -> *mut c_void {
    get_group(g as usize).map_or(core::ptr::null_mut(), |g| g.parts as *mut c_void)
}

/// The group's slot `slot` (`EE_SCREENS_SEFM_GROUP_*`: `Draw`'s `p` the dirty `GERectangle`, `MouseMove` at `x`,
/// `y`): the tab's member when its class overrode the slot, else nothing (the base's empty slot).
pub fn ee_screens_segr_call(g: *const EeScreensSeGroup, slot: i32, x: f32, y: f32, _p: *mut c_void) {
    let Some(group) = get_group(g as usize) else { return };
    if !overrides(group.tab, slot) {
        return;
    }
    let obj = group.obj.lock().unwrap_or_else(|e| e.into_inner()).clone();
    match (group.tab, obj) {
        (TAB_MAP, TabObj::Map(t)) => refresh_files(&t),
        (TAB_ELEVATION, TabObj::Elevation(t)) if slot == EE_SCREENS_SEFM_GROUP_LEAVE => t.canvas.cancel(),
        (TAB_ELEVATION, TabObj::Elevation(t)) => {
            let what =
                if slot == EE_SCREENS_SEFM_GROUP_UPDATE { EE_SCREENS_SEEL_UPDATE } else { EE_SCREENS_SEEL_MOUSE_MOVE };
            ee_screens_seel_call(&t, what, x, y);
        }
        (TAB_TERRAIN, TabObj::Terrain(t)) => {
            let what = match slot {
                EE_SCREENS_SEFM_GROUP_UPDATE => EE_SCREENS_SETN_UPDATE,
                EE_SCREENS_SEFM_GROUP_LEAVE => EE_SCREENS_SETN_LEAVE,
                EE_SCREENS_SEFM_GROUP_ENTER => EE_SCREENS_SETN_ENTER,
                _ => EE_SCREENS_SETN_MOUSE_MOVE,
            };
            ee_screens_setn_call(&t, what, x, y);
        }
        (TAB_UNITS, TabObj::Units(t)) => {
            let event = match slot {
                EE_SCREENS_SEFM_GROUP_UPDATE => UnitEvent::Update,
                EE_SCREENS_SEFM_GROUP_LEAVE => UnitEvent::Leave,
                EE_SCREENS_SEFM_GROUP_ENTER => UnitEvent::Enter,
                EE_SCREENS_SEFM_GROUP_MOUSE_MOVE => UnitEvent::MouseMove([x, y]),
                _ => UnitEvent::UpdateKeys,
            };
            dispatch_unit(&t, event);
        }
        (TAB_TRIGGERS, TabObj::Triggers(tab)) => {
            let what = match slot {
                EE_SCREENS_SEFM_GROUP_UPDATE => EE_SCREENS_SETS_UPDATE,
                EE_SCREENS_SEFM_GROUP_LEAVE => EE_SCREENS_SETS_LEAVE,
                EE_SCREENS_SEFM_GROUP_DISABLE => EE_SCREENS_SETS_DISABLE,
                EE_SCREENS_SEFM_GROUP_LOAD => EE_SCREENS_SETS_SHOW_SELECTION,
                EE_SCREENS_SEFM_GROUP_ENTER => EE_SCREENS_SETS_ENTER,
                EE_SCREENS_SEFM_GROUP_STORE => EE_SCREENS_SETS_STORE_ENTRY,
                EE_SCREENS_SEFM_GROUP_ENABLE => EE_SCREENS_SETS_ENABLE,
                EE_SCREENS_SEFM_GROUP_MOUSE_MOVE => EE_SCREENS_SETS_MOUSE_MOVE,
                _ => EE_SCREENS_SETS_UPDATE_KEYS,
            };
            tab.call(what, 0, x, y);
        }
        (TAB_PLAYERS, TabObj::Players(tab)) => {
            let h = &mut editor_players_ffi::Host;
            match slot {
                EE_SCREENS_SEFM_GROUP_LEAVE => tab.leave(h),
                EE_SCREENS_SEFM_GROUP_LOAD => tab.load(h),
                EE_SCREENS_SEFM_GROUP_ENTER => tab.enter(h),
                _ => tab.store(h),
            }
        }
        (TAB_INSTRUCTIONS, TabObj::Instructions(model)) => editor_instructions_ffi::call(&model, slot),
        _ => {}
    }
}

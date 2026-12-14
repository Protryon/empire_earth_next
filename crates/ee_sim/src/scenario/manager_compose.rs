//! The scenario manager's members and stream operations that were C++ statement sequences
//! (Scenario Manager/EEScenarioManager.cpp; the scenario editor lane's round 4): the destructor, `AddV134Effect`,
//! `SetTimedEffectHasRun`, `MoveCameraToStart`, `ObjectChanged`, the round's capture, and the save's element loads
//! (`EESMLoadElement` and the dropped "object 0" conditions) and dialog message vector (`EESMLoadVector` /
//! `EESMSaveVector`). Composed here of single C++ statements, in the C++'s order: the round host's
//! typed operations and the stream interface.

// c_long/c_ulong are 32 bits on Windows
#![allow(clippy::unnecessary_cast)]

use std::ffi::c_void;

use crate::scenario::round::camera_step;
use crate::scenario::stream::*;
pub trait ManagerOps: crate::scenario::cinematic::Media {
    fn delete_list(&mut self, kind: u32);
    fn effect_index(&mut self, effect: crate::ids::ScenarioElementId) -> Option<u32>;
    fn line_start(&mut self) -> [f32; 2];
    fn camera_zoom(&mut self) -> f32;
    fn side_scroll_speed(&mut self) -> f32;
    fn camera_set_start(&mut self, at: [f32; 2]);
}
// ---- the stream's statements (`slot` an element list, `value` as each says)
/// A new element of list `slot`: its handle into `*value` (a `void*`).
pub const EE_SCENARIO_IO_ELEMENT_NEW: u32 = 22;
/// The element `value` of list `slot`: its `Load` (the result), `push_back` onto the list, `delete`.
pub const EE_SCENARIO_IO_ELEMENT_READ: u32 = 23;
pub const EE_SCENARIO_IO_ELEMENT_KEEP: u32 = 24;
pub const EE_SCENARIO_IO_ELEMENT_FREE: u32 = 25;
/// `GetIsLoadingScenario()` (1/0).
pub const EE_SCENARIO_IO_LOADING_SCENARIO: u32 = 26;
/// The condition `value` names object 0 (`mType == kSMConditionObject && mObjectIndex == 0`; 1/0).
pub const EE_SCENARIO_IO_CONDITION_OBJECT_ZERO: u32 = 27;
/// The manager's `mMessages.size()` into `*value` (an `unsigned long`), `resize(*value)`, message `index`'s `Load`
/// and `Save` (the result).
pub const EE_SCENARIO_IO_MESSAGES_COUNT: u32 = 28;
pub const EE_SCENARIO_IO_MESSAGES_RESIZE: u32 = 29;
pub const EE_SCENARIO_IO_MESSAGE_LOAD: u32 = 30;
pub const EE_SCENARIO_IO_MESSAGE_SAVE: u32 = 31;

/// One stream statement: `io(op, slot, index, value)`.
pub type Io<'a> = dyn FnMut(u32, u32, u32, crate::scenario::stream::StreamArg<'_>) -> i32 + 'a;

/// A new element of list `kind` read by its `Load` and kept as the original kept it: a condition naming object 0
/// is dropped, a pending effect kept only while a saved game (not a scenario) loads; freed when not kept. The
/// result is the element's `Load`'s.
pub fn element_load(io: &mut Io, kind: u32) -> i32 {
    use crate::scenario::stream::StreamArg;
    let mut element: *mut c_void = std::ptr::null_mut();
    io(EE_SCENARIO_IO_ELEMENT_NEW, kind, 0, StreamArg::PtrRef(&mut element));
    let r = io(EE_SCENARIO_IO_ELEMENT_READ, kind, 0, StreamArg::Ptr(element));
    let mut keep = r == 0;
    if keep && kind == EE_SCENARIO_ELEMENT_CONDITIONS {
        keep = io(EE_SCENARIO_IO_CONDITION_OBJECT_ZERO, kind, 0, StreamArg::Ptr(element)) == 0;
    }
    if keep && kind == EE_SCENARIO_ELEMENT_PENDING {
        keep = io(EE_SCENARIO_IO_LOADING_SCENARIO, kind, 0, StreamArg::None) == 0;
    }
    let op = if keep { EE_SCENARIO_IO_ELEMENT_KEEP } else { EE_SCENARIO_IO_ELEMENT_FREE };
    io(op, kind, 0, StreamArg::Ptr(element));
    r
}

/// The dialog messages' vector (`EESMLoadVector` / `EESMSaveVector`): the count, then each message's `Load` (the
/// vector resized to the count read) or `Save` while the result is 0; the first error.
pub fn messages(io: &mut Io, save: bool) -> i32 {
    use crate::scenario::stream::StreamArg;
    let mut count: u32 = 0;
    let mut r;
    if save {
        io(EE_SCENARIO_IO_MESSAGES_COUNT, 0, 0, StreamArg::U32Ref(&mut count));
        r = io(EE_SCENARIO_IO_WRITE_ULONG, 0, 0, StreamArg::U32(count));
    } else {
        r = io(EE_SCENARIO_IO_READ_ULONG, 0, 0, StreamArg::U32Ref(&mut count));
        io(EE_SCENARIO_IO_MESSAGES_RESIZE, 0, 0, StreamArg::U32(count));
    }
    let op = if save { EE_SCENARIO_IO_MESSAGE_SAVE } else { EE_SCENARIO_IO_MESSAGE_LOAD };
    let mut i: u32 = 0;
    while i < count && r == 0 {
        r = io(op, 0, i, StreamArg::None);
        i += 1;
    }
    r
}

/// `EEScenarioManager::~EEScenarioManager`: the media unloaded, the element lists deleted, the timed queue freed.
pub fn destroy<H: ManagerOps>(h: &mut H) {
    use crate::scenario::lists::*;
    crate::scenario::cinematic::unload_media(h, false);
    for kind in EE_SCENARIO_LIST_TRIGGERS..=EE_SCENARIO_LIST_AREAS {
        h.delete_list(kind);
    }
    h.queue(|q| q.entries.clear());
    h.delete_list(EE_SCENARIO_LIST_PENDING);
}
pub fn set_timed_has_run<H: ManagerOps>(h: &mut H, effect: Option<crate::ids::ScenarioElementId>, flag: bool) {
    let index = effect.and_then(|id| h.effect_index(id));
    h.queue(|q| q.set_has_run(index, flag));
}
/// `MoveCameraToStart`: the camera one step from the line's start towards the scenario's start (`mStartX`,
/// `mStartY`), the step `(mZoom + 0.5) * gSideScrollSpeed`.
pub fn move_camera_to_start<H: ManagerOps>(h: &mut H) {
    let mut at = h.line_start();
    let zoom = h.camera_zoom();
    let speed = h.side_scroll_speed();
    if !h.fields(|f| camera_step(f, &mut at, (zoom + 0.5) * speed)) {
        return;
    }
    h.camera_set_start(at);
}

/// `EEScenarioManager::ObjectChanged`: the object's parent set (`parent`) or its conditions renamed.
pub fn object_changed(
    host: &crate::scenario::lists::EeScenarioListHost<'_>,
    object: *mut c_void,
    parent: bool,
    value: i32,
) {
    if parent {
        crate::scenario::lists::host_set_parent(host, object, value);
    } else {
        crate::scenario::lists::host_rename_object_conditions(host, object);
    }
}

#[cfg(test)]
#[path = "manager_compose_tests.rs"]
mod tests;

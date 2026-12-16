//! Scenario manager teardown, timed effects, camera control and round capture.
//! The save format and record filtering live in `stream`.
// c_long/c_ulong are 32 bits on Windows
#![allow(clippy::unnecessary_cast)]

use crate::scenario::round::camera_step;
pub trait ManagerOps: crate::scenario::round::ManagerState {
    fn line_start(&mut self) -> [f32; 2];
    fn camera_zoom(&mut self) -> f32;
    fn side_scroll_speed(&mut self) -> f32;
    fn camera_set_start(&mut self, at: [f32; 2]);
}
/// Media callbacks have returned. Delete the editable lists, timed queue
/// and pending entries in order, then release this manager generation.
pub(super) fn destroy(store: &mut super::store::ScenarioStore, manager: crate::ids::ScenarioManagerId) {
    use super::lists::ScenarioElementKind;
    for kind in ScenarioElementKind::EDITABLE {
        store.delete_list(manager, kind);
    }
    store.manager_mut(manager).expect("live manager").timed.entries.clear();
    store.delete_list(manager, ScenarioElementKind::Pending);
    store.remove_manager(manager);
}

pub fn set_timed_has_run<H: ManagerOps>(h: &mut H, effect: Option<crate::ids::ScenarioElementId>, flag: bool) {
    h.edit_manager(|m| {
        let effects = m.lists.list(super::lists::ScenarioElementKind::Effects);
        let index = effect.and_then(|id| effects.iter().position(|e| *e == id)).map(|i| i as u32);
        m.timed.set_has_run(index, flag)
    });
}
/// `MoveCameraToStart`: the camera one step from the line's start towards the scenario's start (`mStartX`,
/// `mStartY`), the step `(mZoom + 0.5) * gSideScrollSpeed`.
pub fn move_camera_to_start<H: ManagerOps>(h: &mut H) {
    let mut at = h.line_start();
    let zoom = h.camera_zoom();
    let speed = h.side_scroll_speed();
    if !h.edit_manager(|m| camera_step(&mut m.fields, &mut at, (zoom + 0.5) * speed)) {
        return;
    }
    h.camera_set_start(at);
}

#[cfg(test)]
#[path = "manager_compose_tests.rs"]
mod tests;

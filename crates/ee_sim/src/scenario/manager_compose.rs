//! Scenario manager teardown, timed effects, camera control and round capture.
//! The save format and record filtering live in `stream`.
// c_long/c_ulong are 32 bits on Windows
#![allow(clippy::unnecessary_cast)]

use super::{manager::EeScenarioUnitClassMedia, store::ScenarioStore};
use crate::ids::{ScenarioElementId, ScenarioManagerId};
use crate::scenario::round::camera_step;

pub trait ManagerOps: crate::scenario::round::ManagerState {
    fn line_start(&mut self) -> [f32; 2];
    fn camera_zoom(&mut self) -> f32;
    fn side_scroll_speed(&mut self) -> f32;
    fn camera_set_start(&mut self, at: [f32; 2]);
}
/// Freeze the original length, reading each entry after the previous game
/// callback. Retiring a manager also deletes its lists in this last borrow.
pub struct MediaRelease {
    manager: ScenarioManagerId,
    slots: Option<std::ops::Range<usize>>,
    retire: bool,
}

impl MediaRelease {
    pub fn retire(manager: ScenarioManagerId) -> Self {
        Self { manager, slots: None, retire: true }
    }
    pub fn prepare(manager: ScenarioManagerId) -> Self {
        Self { manager, slots: None, retire: false }
    }
    pub fn resume(&mut self, store: &mut ScenarioStore) -> Option<EeScenarioUnitClassMedia> {
        let media = &mut store.manager_mut(self.manager)?.data.mUnitClassMedia.items;
        let slots = self.slots.get_or_insert_with(|| 0..media.len());
        if let Some(entry) = slots.find_map(|i| media.get(i).copied()) {
            return Some(entry);
        }
        if self.retire {
            destroy(store, self.manager);
        } else {
            media.clear();
        }
        None
    }
}

/// Pending and timed effects detach only the current effect's numbers.
/// Strings, references and capture records still resolve the original ID.
pub struct ScheduledEffect {
    pub(super) id: ScenarioElementId,
    pub(super) fields: super::fields::EeScenarioEffectFields,
}

impl ScheduledEffect {
    pub(super) fn read(store: &ScenarioStore, id: ScenarioElementId) -> Self {
        let effect = store.element(id).and_then(|e| e.as_effect()).expect("live effect");
        Self { id, fields: effect.mFields }
    }
}

/// Replaying a loaded game arms the trigger timer once. Pending effects
/// may replace later entries, but appends wait until the next replay.
pub struct PendingReplay {
    manager: ScenarioManagerId,
    slots: Option<std::ops::Range<usize>>,
}
impl PendingReplay {
    pub fn new(manager: ScenarioManagerId) -> Self {
        Self { manager, slots: None }
    }

    pub fn resume(&mut self, store: &mut ScenarioStore) -> Option<ScheduledEffect> {
        use super::lists::ScenarioElementKind::Pending;
        let m = store.manager_mut(self.manager).expect("live manager");
        let slots = self.slots.get_or_insert_with(|| {
            m.fields.mTriggerTimer = super::round::TRIGGER_INTERVAL;
            0..m.lists.list(Pending).len()
        });
        if let Some(id) = slots.find_map(|i| m.lists.list(Pending).get(i).copied()) {
            return Some(ScheduledEffect::read(store, id));
        }
        m.fields.mB234 = false;
        None
    }
}

/// Media callbacks have returned. Delete the editable lists, timed queue
/// and pending entries in order, then release this manager generation.
fn destroy(store: &mut ScenarioStore, manager: ScenarioManagerId) {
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

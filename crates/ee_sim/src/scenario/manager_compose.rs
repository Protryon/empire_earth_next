//! Scenario manager teardown, timed effects, camera control and round capture.
//! The save format and record filtering live in `stream`.
// c_long/c_ulong are 32 bits on Windows
#![allow(clippy::unnecessary_cast)]

use super::{manager::EeScenarioUnitClassMedia, store::ScenarioStore};
use crate::ids::{ScenarioElementId, ScenarioManagerId};
use crate::scenario::round::camera_step;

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
        let slots = self.slots.get_or_insert(0..media.len());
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

/// Detach only the active effect. A media action carries its own inputs
/// instead of allocating a second payload alongside all gameplay fields.
#[derive(Debug, PartialEq)]
pub struct ScheduledEffect {
    pub(super) id: ScenarioElementId,
    pub(super) action: super::effect::Action,
}

impl ScheduledEffect {
    pub(super) fn read(store: &ScenarioStore, id: ScenarioElementId) -> Self {
        let effect = store.element(id).and_then(|e| e.as_effect()).expect("live effect");
        let action = super::effect::Action::read(&effect.mFields, effect.mFileName.bytes(), effect.mMessage.bytes());
        Self { id, action }
    }
}

/// Replaying a loaded game arms the trigger timer once. Pending effects
/// may replace later entries, but appends wait until the next replay.
pub(super) struct PendingReplay {
    manager: ScenarioManagerId,
    slots: Option<std::ops::Range<usize>>,
}
impl PendingReplay {
    pub fn new(manager: ScenarioManagerId) -> Self {
        Self { manager, slots: None }
    }

    pub fn resume(&mut self, store: &mut ScenarioStore) -> Option<ScheduledEffect> {
        let id = self.next_id(store)?;
        Some(ScheduledEffect::read(store, id))
    }

    pub(super) fn next_id(&mut self, store: &mut ScenarioStore) -> Option<ScenarioElementId> {
        use super::lists::ScenarioElementKind::Pending;
        let m = store.manager_mut(self.manager)?;
        let slots = self.slots.get_or_insert_with(|| {
            m.fields.mTriggerTimer = super::round::TRIGGER_INTERVAL;
            0..m.lists.list(Pending).len()
        });
        if let Some(id) = slots.find_map(|i| m.lists.list(Pending).get(i).copied()) {
            return Some(id);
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

/// A pending dialogue re-arms the first matching timed entry, using its
/// current index even after earlier effects have reordered the list.
pub(super) fn set_timed_has_run(
    manager: &mut super::store::ScenarioManager,
    effect: Option<ScenarioElementId>,
    flag: bool,
) {
    let effects = manager.lists.list(super::lists::ScenarioElementKind::Effects);
    let index = effect.and_then(|id| effects.iter().position(|e| *e == id)).map(|i| i as u32);
    manager.timed.set_has_run(index, flag);
}

/// `MoveCameraToStart`: the camera one step from the line's start towards the scenario's start (`mStartX`,
/// `mStartY`), the step `(mZoom + 0.5) * gSideScrollSpeed`.
pub fn move_camera_to_start(
    fields: &mut super::manager::EeScenarioManagerFields,
    mut at: [f32; 2],
    zoom: f32,
    speed: f32,
) -> Option<[f32; 2]> {
    camera_step(fields, &mut at, (zoom + 0.5) * speed).then_some(at)
}

#[cfg(test)]
#[path = "manager_compose_tests.rs"]
mod tests;

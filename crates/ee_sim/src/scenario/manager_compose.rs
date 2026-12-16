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

/// Detach the numbers and the one text consumed before the first callback.
/// Dialogue speakers, sound files after evaluation and captures stay live.
#[derive(Debug, PartialEq)]
pub struct ScheduledEffect {
    pub(super) id: ScenarioElementId,
    pub(super) fields: Box<super::fields::EeScenarioEffectFields>,
    pub(super) media_text: Option<crate::wide_text::WideText>,
}

impl ScheduledEffect {
    pub(super) fn read(store: &ScenarioStore, id: ScenarioElementId) -> Self {
        let effect = store.element(id).and_then(|e| e.as_effect()).expect("live effect");
        let fields = effect.mFields;
        use super::media_effects::MediaAction;
        let text = match MediaAction::read(&fields) {
            Some(MediaAction::PlaySound) => Some(&effect.mFileName),
            Some(MediaAction::Dialogue | MediaAction::Chat) => Some(&effect.mMessage),
            Some(MediaAction::ChangeText) | None => None,
        };
        let media_text = text.filter(|s| !s.bytes().is_empty()).cloned();
        Self { id, fields: Box::new(fields), media_text }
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

pub fn set_timed_has_run<H: super::round::ManagerState>(
    h: &mut H,
    effect: Option<crate::ids::ScenarioElementId>,
    flag: bool,
) {
    h.edit_manager(|m| {
        let effects = m.lists.list(super::lists::ScenarioElementKind::Effects);
        let index = effect.and_then(|id| effects.iter().position(|e| *e == id)).map(|i| i as u32);
        m.timed.set_has_run(index, flag)
    });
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

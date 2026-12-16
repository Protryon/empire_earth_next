//! The manager's cinematics and dialog round trips (the scenario editor lane's round 3, from EEScenarioManager.cpp):
//! `EndCinematic`, `StartCinematic`, `ExitCinematic`, the round's shown message, hidden messages and human test, the
//! dropped messages, `ApplyPendingEffects`, `Prepare`'s and the destructor's media unload, `ReplaceUnit`; over the
//! game calls run in the original order, outside manager borrows.
use crate::scenario::ftol;
use crate::scenario::round::{ManagerState, TRIGGER_INTERVAL};
pub trait Cinematic: ManagerState {
    fn in_cinematic(&mut self) -> bool;
    fn set_in_cinematic(&mut self, enabled: bool);
    fn latency(&mut self, ms: u32);
    fn delay_timers(&mut self, shift: i32);
    fn post_hide(&mut self);
    fn num_players(&mut self) -> u32;
    fn delay_wonders(&mut self, index: u32, elapsed: i32);
    fn letterbox_out(&mut self);
    fn restore_camera(&mut self);
    fn restore_game_speed(&mut self);
    fn form_ui_state(&mut self, state: u32);
    fn form_cursor_lock(&mut self, lock: bool);
    fn mouse_pointer(&mut self, cursor: i32);
    fn mouse_center(&mut self);
    fn fade_in(&mut self);
    fn stop_sounds(&mut self);
    fn save_game_speed(&mut self);
    fn close_main_form(&mut self);
    fn save_camera(&mut self);
    fn unselect(&mut self, index: u32);
    fn copy_selection(&mut self, index: u32);
    fn letterbox_in(&mut self);
    fn execute_pending(&mut self, effect: crate::ids::ScenarioElementId);
    fn post_dialog(&mut self, message: &super::elements::EESMDialogMessage);
    fn message_scroll(&mut self, index: usize) -> Option<i32>;
    fn move_dialog(&mut self, index: usize, facing: bool);
}
pub trait Media: ManagerState {
    fn media_unload(&mut self, entry: super::manager::EeScenarioUnitClassMedia);
}
const CINEMATIC_DELAY: i32 = 3000;

/// `EESMDropMessages`: the dialog messages of a cinematic (`cinematic`) or the others dropped, the last first.
pub(super) fn drop_messages(messages: &mut super::elements::EeScenarioMessages, cinematic: bool) {
    for i in (0..messages.items.len()).rev() {
        if messages.items[i].mFields.mIsCinematic == cinematic {
            messages.erase(i);
        }
    }
}

/// The queue and all affected triggers belong to one manager generation.
/// Latency has been set, and the UI does not run until this edit finishes.
pub(super) fn delay_timers(store: &mut super::store::ScenarioStore, mid: crate::ids::ScenarioManagerId, shift: i32) {
    let manager = store.manager_mut(mid).expect("live manager");
    manager.timed.end_cinematic(shift);
    let triggers = manager.lists.list(super::lists::ScenarioElementKind::Triggers).clone();
    for id in triggers {
        let Some(trigger) = store.element_mut(id).and_then(|e| e.as_trigger_mut()) else { continue };
        let f = &mut trigger.mFields;
        if !f.mIsInCinematic && f.mConditionDuration > 0 {
            f.mConditionStartTime = f.mConditionStartTime.wrapping_add(shift as u32);
        }
    }
}

/// `EEScenarioManager::EndCinematic`: the other timed effects and trigger timers delayed by the cinematic's length
/// and 3 s, its unrun effects and dialog messages dropped, the wonder timers delayed and the camera StartCinematic
/// saved restored.
pub fn end_cinematic<H: Cinematic>(h: &mut H) {
    let (elapsed, ending) =
        h.edit_manager(|m| (m.fields.mTime - m.fields.mCinematicStartTime, m.fields.mIsEndingCinematic));
    if !h.in_cinematic() || ending {
        return;
    }
    h.latency(100);
    let shift = ftol(elapsed).wrapping_add(CINEMATIC_DELAY);
    h.delay_timers(shift);
    h.post_hide();
    h.edit_manager(|m| drop_messages(&mut m.messages, true));
    let players = h.num_players();
    for i in 0..players {
        h.delay_wonders(i, ftol(elapsed));
    }
    h.edit_manager(|m| m.fields.mCinematicStartTime = 0.0);
    h.letterbox_out();
    h.edit_manager(|m| m.fields.mIsEndingCinematic = true);
    h.restore_camera();
}
/// `EEScenarioManager::ExitCinematic`: once the end's letterbox is gone, the game speed, the main game form and the
/// mouse back, faded in, the one-shot sounds stopped.
pub fn exit_cinematic<H: Cinematic>(h: &mut H) {
    h.set_in_cinematic(false);
    h.restore_game_speed();
    h.form_ui_state(0);
    h.form_cursor_lock(false);
    h.mouse_pointer(0);
    h.mouse_center();
    h.fade_in();
    h.stop_sounds();
}

/// `EEScenarioManager::StartCinematic`: the game speed and camera saved, the main game form closed, the cursor
/// locked, every player's units unselected, the non-cinematic dialog messages dropped, the screen letterboxed.
pub fn start_cinematic<H: Cinematic>(h: &mut H) {
    if h.in_cinematic() {
        return;
    }
    h.latency(300);
    h.edit_manager(|m| m.fields.mCinematicStartTime = m.fields.mTime);
    h.set_in_cinematic(true);
    h.save_game_speed();
    h.close_main_form();
    h.stop_sounds();
    h.save_camera();
    h.form_ui_state(0x11);
    h.form_cursor_lock(true);
    h.mouse_pointer(6);
    let players = h.num_players();
    for i in 1..players {
        h.unselect(i);
        h.copy_selection(i);
    }
    h.post_hide();
    h.edit_manager(|m| drop_messages(&mut m.messages, false));
    h.letterbox_in();
}

/// `EEScenarioManager::ApplyPendingEffects`: every pending effect of a loaded game run again, the triggers evaluated
/// on the next tick, new pending effects recorded from now on.
pub fn apply_pending<H: Cinematic>(h: &mut H) {
    use super::lists::ScenarioElementKind::Pending;
    // Freeze the bound with the timer edit. An executed effect can replace
    // subsequent slots, so only detach the next live ID before dispatch.
    let (count, first) = h.edit_manager(|m| {
        m.fields.mTriggerTimer = TRIGGER_INTERVAL;
        let list = m.lists.list(Pending);
        (list.len(), list.first().copied())
    });
    if let Some(first) = first {
        h.execute_pending(first);
        for index in 1..count {
            if let Some(effect) = h.edit_manager(|m| m.lists.list(Pending).get(index).copied()) {
                h.execute_pending(effect);
            }
        }
    }
    h.edit_manager(|m| m.fields.mB234 = false);
}

/// Prepare also clears the list. Destruction only unloads its resources.
pub fn unload_media<H: Media>(h: &mut H, prepare: bool) {
    let (count, first) = h.edit_manager(|m| {
        let entries = &m.data.mUnitClassMedia.items;
        (entries.len(), entries.first().copied())
    });
    if let Some(first) = first {
        h.media_unload(first);
        for i in 1..count {
            let entry = h.edit_manager(|m| m.data.mUnitClassMedia.items[i]);
            h.media_unload(entry);
        }
    }
    if prepare {
        h.edit_manager(|m| m.data.mUnitClassMedia.items.clear());
    }
}

pub(super) fn show_message<H: Cinematic>(h: &mut H, index: usize, voiced: bool) {
    if voiced {
        h.stop_sounds()
    }
    // Stopping an existing voice can change the queue. The UI gets a copy
    // of the message now at this position, never a borrowed queue entry.
    let copy = h.edit_manager(|m| m.messages.items[index].clone_of());
    h.post_dialog(&copy);
    if let Some(speed) = h.message_scroll(index).filter(|s| *s >= 0) {
        h.move_dialog(index, speed == 0)
    }
    h.edit_manager(|m| super::round::finish_dialog(m, index));
}
pub fn hide_messages<H: Cinematic>(h: &mut H) {
    h.post_hide();
    h.stop_sounds();
}
/// Resolve only published slots, validating handles in the same player arena throughout the scan.
pub(super) fn human_playing(world: &crate::World, view: crate::world::WorldView<'_>) -> bool {
    (0..view.num_players() as u32).any(|index| {
        view.player(index as usize)
            .and_then(|slot| world.player_by_handle(slot.handle()))
            .is_some_and(|player| player.is_human() && !player.rts.mObserverMode)
    })
}
#[cfg(test)]
#[path = "cinematic_tests.rs"]
mod tests;

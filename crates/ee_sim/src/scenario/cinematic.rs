//! Cinematic transitions and dialog presentation. Every game call runs outside manager borrows.
use super::store::ScenarioManager;
use crate::ids::{ScenarioElementId, ScenarioManagerId};
use crate::scenario::ftol;

/// Only the transition methods in this module can access the borrowed world.
pub struct Transition<'a, 'view> {
    world: &'a mut crate::World,
    manager: ScenarioManagerId,
    view: Option<crate::world::WorldView<'view>>,
}

impl<'a, 'view> Transition<'a, 'view> {
    pub(super) fn new(
        world: &'a mut crate::World,
        manager: ScenarioManagerId,
        view: Option<crate::world::WorldView<'view>>,
    ) -> Self {
        Self { world, manager, view }
    }

    fn manager(&mut self) -> &mut ScenarioManager {
        self.world.scenario_mut().manager_mut(self.manager).expect("live cinematic manager")
    }

    fn prepare_end(&mut self, request: EndRequest) -> Option<(f32, bool)> {
        if let EndRequest::AfterDialogue(effect) = request {
            // The display belongs to the published manager. The timed entry
            // belongs to the manager selected by the calling round.
            let idle = super::entry::current_manager_in(self.world)
                .and_then(|id| self.world.scenario().manager(id))
                .is_some_and(dialogue_idle);
            if !idle {
                super::manager_compose::set_timed_has_run(self.manager(), effect, false);
                return None;
            }
        }
        let f = &self.manager().fields;
        Some((f.mTime - f.mCinematicStartTime, f.mIsEndingCinematic))
    }

    fn finish_messages(&mut self, elapsed: i32) {
        drop_messages(&mut self.manager().messages, true);
        if let Some(view) = self.view {
            for i in 0..view.num_players() as usize {
                if let Some(player) = view.player(i) {
                    crate::units::player_rest::WonderChange::Delay(elapsed).update(self.world, player.handle());
                }
            }
        }
        self.manager().fields.mCinematicStartTime = 0.;
    }
}

fn dialogue_idle(manager: &ScenarioManager) -> bool {
    manager.fields.mShowingDialog.is_none() && manager.messages.items.is_empty()
}

/// A queued message blocks the same way as a visible one. Rearm the
/// effect in its own manager, leaving this round's scan cursor alone.
pub(super) fn end_offline_after_dialogue(
    world: &mut crate::World,
    manager: ScenarioManagerId,
    effect: ScenarioElementId,
    cinematic: bool,
) {
    let current = world.scenario_mut().manager_mut(manager).expect("checked manager");
    if !dialogue_idle(current) {
        super::manager_compose::set_timed_has_run(current, Some(effect), false);
    } else if cinematic {
        end_offline(world, manager);
    }
}

enum EndRequest {
    Immediate,
    AfterDialogue(Option<ScenarioElementId>),
}

pub trait Cinematic {
    fn transition<R>(&mut self, step: impl FnOnce(&mut Transition<'_, '_>) -> R) -> R;
    fn in_cinematic(&mut self) -> bool;
    fn set_in_cinematic(&mut self, enabled: bool);
    fn latency(&mut self, ms: u32);
    fn post_hide(&mut self);
    fn num_players(&mut self) -> u32;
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
}
/// Original duration shared by the trigger shift and the two visual transitions.
/// The gameplay exit itself is consumed at the end of the requesting update.
pub const LETTERBOX_MS: i32 = 3000;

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
    end(h, EndRequest::Immediate);
}

pub(super) fn end_after_dialogue<H: Cinematic>(h: &mut H, effect: Option<ScenarioElementId>) {
    end(h, EndRequest::AfterDialogue(effect));
}

fn end<H: Cinematic>(h: &mut H, request: EndRequest) {
    let Some((elapsed, ending)) = h.transition(|state| state.prepare_end(request)) else { return };
    if !h.in_cinematic() || ending {
        return;
    }
    h.latency(100);
    let shift = ftol(elapsed).wrapping_add(LETTERBOX_MS);
    h.transition(|state| delay_timers(state.world.scenario_mut(), state.manager, shift));
    h.post_hide();
    h.transition(|state| state.finish_messages(ftol(elapsed)));
    h.letterbox_out();
    h.transition(|state| state.manager().fields.mIsEndingCinematic = true);
    h.restore_camera();
}
/// A scripted departure can end a standalone cinematic. Delay the same
/// timers and wonders as the live transition, then let the round exit.
pub(super) fn end_offline(world: &mut crate::World, manager: ScenarioManagerId) {
    let mut state = Transition::new(world, manager, None);
    let Some((elapsed, false)) = state.prepare_end(EndRequest::Immediate) else { return };
    let elapsed = ftol(elapsed);
    delay_timers(state.world.scenario_mut(), manager, elapsed.wrapping_add(LETTERBOX_MS));
    state.finish_messages(elapsed);
    let players: Vec<_> = state.world.players().map(|(_, p)| p.as_handle()).collect();
    for handle in players {
        crate::units::player_rest::WonderChange::Delay(elapsed).update(state.world, handle);
    }
    state.manager().fields.mIsEndingCinematic = true;
}

/// `EEScenarioManager::ExitCinematic`: after processing the request, the game speed, the main game form and the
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
    h.transition(|state| {
        let f = &mut state.manager().fields;
        f.mCinematicStartTime = f.mTime;
    });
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
    h.transition(|state| drop_messages(&mut state.manager().messages, false));
    h.letterbox_in();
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

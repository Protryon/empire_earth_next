//! Cinematic transitions and dialog presentation. Every game call runs outside manager borrows.
use super::store::ScenarioManager;
use crate::ids::{ScenarioElementId, ScenarioManagerId};
use crate::scenario::ftol;
use crate::world::{outputs::CinematicCue, view::Header};

/// Only the transition methods in this module can access the borrowed world.
pub struct Transition<'a> {
    world: &'a mut crate::World,
    manager: ScenarioManagerId,
    header: Option<Header>,
}

impl<'a> Transition<'a> {
    pub(super) fn new(world: &'a mut crate::World, manager: ScenarioManagerId, header: Option<Header>) -> Self {
        Self { world, manager, header }
    }

    fn view(&self) -> Option<crate::world::WorldView<'_>> {
        self.header.map(|header| header.of(self.world))
    }

    fn manager(&mut self) -> &mut ScenarioManager {
        self.world.scenario_mut().manager_mut(self.manager).expect("live cinematic manager")
    }

    /// A published slot can refer to a staged player. Require that its
    /// allocation still belongs to this world before following group links.
    pub(super) fn selection(&self, index: usize) -> Option<[Option<crate::ids::GroupId>; 2]> {
        let player = match self.view() {
            Some(view) => self.world.player_by_handle(view.player_key(index)?)?,
            None => self.world.player(crate::ids::PlayerId::from_index(index)?)?,
        };
        Some([player.objects.selected_group, player.objects.active_group])
    }

    /// A last reference can run gameplay. Keep the original pair across
    /// those callbacks but read the active membership only after release.
    pub(super) fn copy_selection(
        &mut self,
        index: usize,
        pending: &mut Option<crate::units::group_obj::SelectionCopy>,
    ) -> Option<crate::units::FinalRelease> {
        let mut copy = match pending.take() {
            Some(copy) => copy,
            None => {
                let [selected, active] = self.selection(index)?;
                crate::units::group_obj::SelectionCopy::prepare(self.world, selected?, active?)
            }
        };
        let last = copy.advance(self.world)?;
        *pending = Some(copy);
        Some(last)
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
        Some((f.time - f.cinematic_start_time, f.is_ending_cinematic))
    }

    /// Uncaptured timed effects can rearm or request the first cue in the
    /// selecting edit. Wait for that cue before shifting any timers.
    pub(super) fn timed_end(mut self, effect: ScenarioElementId) -> Option<i32> {
        let (elapsed, ending) = self.prepare_end(EndRequest::AfterDialogue(Some(effect)))?;
        if !self.view()?.in_cinematic() || ending {
            return None;
        }
        let elapsed = ftol(elapsed);
        self.world.cinematic_cue(CinematicCue::AudioLatency(100));
        Some(elapsed)
    }

    fn delay_and_hide(&mut self, elapsed: i32) {
        delay_timers(self.world.scenario_mut(), self.manager, elapsed.wrapping_add(LETTERBOX_MS));
        self.hide_messages();
    }

    /// The screen lets go of its message, and tells so. Where no screen is asked, the message ends here.
    fn hide_messages(&mut self) {
        self.world.cinematic_cue(CinematicCue::HideMessages);
        if self.world.scenario().shares_messages() {
            self.manager().end_message();
        }
    }

    fn letterbox(&mut self, enabled: bool) {
        self.world.cinematic_cue(CinematicCue::Letterbox { enabled, duration_ms: LETTERBOX_MS as u32 });
    }

    fn finish_messages(&mut self, elapsed: i32) {
        drop_messages(&mut self.manager().messages, true);
        // A live publication can be a subset of the installed arena.
        // Standalone sessions have no publication and use all occupied slots.
        use crate::ids::PlayerId;
        let slots = self.view().map_or(PlayerId::MAX_SLOTS, |view| view.num_players() as usize);
        for slot in 0..slots {
            let handle = match self.view() {
                Some(view) => view.player_key(slot),
                None => PlayerId::from_index(slot).and_then(|id| self.world.player(id)).map(|player| player.handle()),
            };
            if let Some(handle) = handle {
                crate::units::player_rest::WonderChange::Delay(elapsed).update(self.world, handle);
            }
        }
        self.manager().fields.cinematic_start_time = 0.;
        self.letterbox(false);
    }
}

fn dialogue_idle(manager: &ScenarioManager) -> bool {
    manager.fields.showing_dialog.is_none() && manager.messages.items.is_empty()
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
    fn transition<R>(&mut self, step: impl FnOnce(&mut Transition<'_>) -> R, sim_world: &mut crate::World) -> R;
    fn in_cinematic(&mut self, sim_world: &crate::World) -> bool;
    fn set_in_cinematic(&mut self, enabled: bool, sim_world: &mut crate::World);
    fn num_players(&mut self, sim_world: &crate::World) -> u32;
    fn restore_camera(&mut self, sim_world: &mut crate::World);
    fn restore_game_speed(&mut self, sim_world: &mut crate::World);
    fn save_game_speed(&mut self, sim_world: &mut crate::World);
    fn save_camera(&mut self, sim_world: &mut crate::World);
    fn unselect(&mut self, index: u32, sim_world: &mut crate::World);
    fn copy_selection(&mut self, index: u32, sim_world: &mut crate::World);
}
/// Original duration shared by the trigger shift and the two visual transitions.
/// The gameplay exit itself is consumed at the end of the requesting update.
pub const LETTERBOX_MS: i32 = 3000;

/// `EESMDropMessages`: the dialog messages of a cinematic (`cinematic`) or the others dropped, the last first.
pub(super) fn drop_messages(messages: &mut super::elements::EeScenarioMessages, cinematic: bool) {
    for i in (0..messages.items.len()).rev() {
        if messages.items[i].fields.is_cinematic == cinematic {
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
        let f = &mut trigger.fields;
        if !f.is_in_cinematic && f.condition_duration > 0 {
            f.condition_start_time = f.condition_start_time.wrapping_add(shift as u32);
        }
    }
}

/// `EEScenarioManager::EndCinematic`: the other timed effects and trigger timers delayed by the cinematic's length
/// and 3 s, its unrun effects and dialog messages dropped, the wonder timers delayed and the camera StartCinematic
/// saved restored.
pub fn end_cinematic<H: Cinematic>(h: &mut H, sim_world: &mut crate::World) {
    end(h, EndRequest::Immediate, sim_world);
}

pub(super) fn end_after_dialogue<H: Cinematic>(
    h: &mut H,
    effect: Option<ScenarioElementId>,
    sim_world: &mut crate::World,
) {
    end(h, EndRequest::AfterDialogue(effect), sim_world);
}

fn end<H: Cinematic>(h: &mut H, request: EndRequest, sim_world: &mut crate::World) {
    let Some((elapsed, ending)) = h.transition(|state| state.prepare_end(request), sim_world) else { return };
    if !h.in_cinematic(sim_world) || ending {
        return;
    }
    let elapsed = ftol(elapsed);
    h.transition(|state| state.world.cinematic_cue(CinematicCue::AudioLatency(100)), sim_world);
    finish_end(h, elapsed, sim_world);
}

pub(super) fn finish_end<H: Cinematic>(h: &mut H, elapsed: i32, sim_world: &mut crate::World) {
    h.transition(|state| state.delay_and_hide(elapsed), sim_world);
    h.transition(|state| state.finish_messages(elapsed), sim_world);
    h.transition(|state| state.manager().fields.is_ending_cinematic = true, sim_world);
    h.restore_camera(sim_world);
}
/// A scripted departure can end a standalone cinematic. Delay the same
/// timers and wonders as the live transition, then let the round exit.
pub(super) fn end_offline(world: &mut crate::World, manager: ScenarioManagerId) {
    let mut state = Transition::new(world, manager, None);
    let Some((elapsed, false)) = state.prepare_end(EndRequest::Immediate) else { return };
    let elapsed = ftol(elapsed);
    state.world.cinematic_cue(CinematicCue::AudioLatency(100));
    state.delay_and_hide(elapsed);
    state.finish_messages(elapsed);
    state.manager().fields.is_ending_cinematic = true;
    #[cfg(not(test))]
    if state.manager().speed_before_cinematic.is_some() {
        use crate::world::outputs::{MediaRequest, ScenarioCamera};
        MediaRequest::scenario_camera(ScenarioCamera::Restore(manager)).queue(state.world);
    }
}

/// Starting a cinematic can release the final references to selected
/// units. The round resumes the manager edit only after those releases.
#[cfg(not(test))]
pub(super) fn enter_offline(world: &mut crate::World, id: ScenarioManagerId, previous: f32) {
    use crate::world::outputs::{MediaRequest, ScenarioCamera};
    world.standalone_cinematic = Some(id);
    world.cinematic_cue(CinematicCue::AudioLatency(300));
    let manager = world.scenario_mut().manager_mut(id).expect("checked manager");
    manager.fields.cinematic_start_time = manager.fields.time;
    manager.speed_before_cinematic = Some(previous);
    world.cinematic_cue(CinematicCue::CloseMainForm);
    world.cinematic_cue(CinematicCue::StopOneShots);
    MediaRequest::scenario_camera(ScenarioCamera::Save(id)).queue(world);
    world.cinematic_cue(CinematicCue::EnterControls);
}

#[cfg(not(test))]
pub(super) fn finish_entry(world: &mut crate::World, manager: ScenarioManagerId) {
    let mut state = Transition::new(world, manager, None);
    state.hide_messages();
    drop_messages(&mut state.manager().messages, false);
    state.letterbox(true);
}

#[cfg(not(test))]
pub(super) fn exit_offline(world: &mut crate::World, id: ScenarioManagerId, speed: &mut f32) {
    world.standalone_cinematic = None;
    if let Some(previous) = world.scenario_mut().manager_mut(id).expect("checked manager").speed_before_cinematic.take()
    {
        world.change_cinematic_speed(*speed, previous);
        *speed = previous;
    }
    present_exit(world);
}

/// `EEScenarioManager::ExitCinematic`: after processing the request, the game speed, the main game form and the
/// mouse back, faded in, the one-shot sounds stopped.
pub fn exit_cinematic<H: Cinematic>(h: &mut H, sim_world: &mut crate::World) {
    h.set_in_cinematic(false, sim_world);
    h.restore_game_speed(sim_world);
    h.transition(|state| present_exit(state.world), sim_world);
}

pub(super) fn present_exit(world: &mut crate::World) {
    world.cinematic_cue(CinematicCue::RestoreControls);
    crate::world::outputs::MediaRequest::scenario_fade(true, 0).queue(world);
    world.cinematic_cue(CinematicCue::StopOneShots);
}

/// `EEScenarioManager::StartCinematic`: the game speed and camera saved, the main game form closed, the cursor
/// locked, every player's units unselected, the non-cinematic dialog messages dropped, the screen letterboxed.
pub fn start_cinematic<H: Cinematic>(h: &mut H, sim_world: &mut crate::World) {
    if h.in_cinematic(sim_world) {
        return;
    }
    h.transition(|state| state.world.cinematic_cue(CinematicCue::AudioLatency(300)), sim_world);
    h.transition(
        |state| {
            let f = &mut state.manager().fields;
            f.cinematic_start_time = f.time;
        },
        sim_world,
    );
    h.set_in_cinematic(true, sim_world);
    h.save_game_speed(sim_world);
    h.transition(
        |state| {
            state.world.cinematic_cue(CinematicCue::CloseMainForm);
            state.world.cinematic_cue(CinematicCue::StopOneShots);
        },
        sim_world,
    );
    h.save_camera(sim_world);
    h.transition(|state| state.world.cinematic_cue(CinematicCue::EnterControls), sim_world);
    let players = h.num_players(sim_world);
    for i in 1..players {
        h.unselect(i, sim_world);
        h.copy_selection(i, sim_world);
    }
    h.transition(|state| state.hide_messages(), sim_world);
    h.transition(
        |state| {
            drop_messages(&mut state.manager().messages, false);
            state.letterbox(true);
        },
        sim_world,
    );
}

/// Resolve only published slots, validating handles in the same player arena throughout the scan.
pub(super) fn human_playing(world: &crate::World, view: crate::world::WorldView<'_>) -> bool {
    (0..view.num_players() as u32).any(|index| {
        view.player_key(index as usize)
            .and_then(|handle| world.player_by_handle(handle))
            .is_some_and(|player| player.is_human() && !player.rts.observer_mode)
    })
}
#[cfg(test)]
#[path = "cinematic_tests.rs"]
mod tests;

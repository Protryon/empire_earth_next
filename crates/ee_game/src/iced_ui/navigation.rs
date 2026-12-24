//! The open screens' stack: opened, closed and swapped, their models' controls, lists and music.

use super::*;

/// The world forms' stack changed: their ids, the covered ones too.
#[cfg(not(test))]
pub(crate) fn publish_world_forms(ids: Vec<u32>) {
    mailbox(|m| m.world_forms = ids);
}

/// The open scenario editor's view (`None`: no editor).
pub(crate) fn publish_editor_view(view: Option<crate::editor::editor_open::EditorView>) {
    let old = mailbox(|m| (m.editor != view).then(|| std::mem::replace(&mut m.editor, view)));
    drop(old);
}

/// What the open scenario editor shows over the map. Any thread may ask.
pub(crate) fn editor_view() -> Option<crate::editor::editor_open::EditorView> {
    mailbox(|m| m.editor.clone())
}

/// Whether another thread finds an editor open.
pub(crate) fn is_editor_published() -> bool {
    mailbox(|m| m.editor.is_some())
}

/// The id of the world form on top of the others, whatever screens lie over it. Any thread may ask.
pub(crate) fn top_world_form() -> Option<u32> {
    mailbox(|m| m.world_forms.last().copied())
}

/// Whether world form `id` is on top of the other world forms. A form that is not there equals no form at all.
pub(crate) fn world_form_is_current(id: u32) -> bool {
    match top_world_form() {
        Some(top) => top == id,
        None => world_form_by_id(id).is_none(),
    }
}

/// The HUD or the editor there is now, by its database id.
pub(crate) fn world_form_by_id(id: u32) -> Option<FormKey> {
    match id {
        FORM_MAIN_GAME => crate::ui_runtime::ui_objects::main_game_form(),
        FORM_SCENARIO_EDITOR => crate::ui_runtime::ui_objects::editor_form(),
        _ => None,
    }
}

/// Only gameplay and the separately constructed editor shell still have
/// native forms. Unknown database IDs have no runtime owner.
pub(crate) fn creates_toolkit_form(id: u32) -> bool {
    matches!(id, FORM_MAIN_GAME | FORM_SCENARIO_EDITOR)
}

#[cfg(test)]
pub(crate) fn creates_toolkit_control(form: u32, slot: u32) -> bool {
    form == FORM_MAIN_GAME && !hud_model::owns_control(slot)
}

/// Whether the screen is the game's or the editor's, which have a form.
pub(super) fn has_world_form(screen: ScreenId) -> bool {
    screen.toolkit_form().is_some_and(creates_toolkit_form)
}

/// That form; `None` before it is made.
pub(crate) fn world_form(screen: ScreenId) -> Option<FormKey> {
    screen.toolkit_form().filter(|_| has_world_form(screen)).and_then(world_form_by_id)
}

/// A model-backed screen can be opened before it is on the stack. Only world
/// forms depend on an allocated manager entry.
pub(crate) fn form_available(screen: ScreenId) -> bool {
    screen.is_model_backed() || world_form(screen).is_some()
}

/// Go to `screen`. A swap removes exactly one layer, even when it crosses
/// between an iced overlay and the running game or editor.
pub(crate) fn navigate(screen: ScreenId, swap: bool, sim_world: &mut ee_sim::World) {
    let replace_world = swap && !nav_pop_swapped(sim_world);
    if has_world_form(screen) {
        let form = world_form(screen);
        if replace_world {
            world_stack::swap(form, sim_world);
        } else {
            world_stack::push(form, sim_world);
        }
    } else {
        if replace_world {
            world_stack::pop(sim_world);
        }
        nav_push(screen, sim_world);
    }
}

/// Close the top layer and reactivate the one below.
pub(crate) fn close_top(sim_world: &mut ee_sim::World) {
    if !nav_pop(sim_world) {
        world_stack::pop(sim_world);
    }
}

pub(crate) fn current_form_is(screen: ScreenId) -> bool {
    if let Some(top) = nav_top() {
        return screen == top;
    }
    has_world_form(screen) && screen.toolkit_form().is_some_and(world_form_is_current)
}

/// A model-backed screen goes on the screen stack, over the world's forms -> true; false for the game's and the
/// editor's, which have a form.
pub(crate) fn nav_push(screen: ScreenId, sim_world: &mut ee_sim::World) -> bool {
    if !screen.is_model_backed() {
        return false;
    }
    if screen == ScreenId::ModalDialog {
        return true; // only an owned request can open a dialog
    }
    push_screen(screen, None, sim_world);
    true
}

pub(super) fn push_screen(
    screen: ScreenId,
    modal: Option<Box<crate::menu::dialog::model::Model>>,
    sim_world: &mut ee_sim::World,
) {
    // the toolkit's top form loses the input as it did under a pushed form (`UIManager::Push` deactivated it), when
    // it is the top of all
    if mailbox(|m| m.nav.top(&m.world_forms)).is_none() {
        toolkit_top_call(Slot::Deactivate, sim_world);
    }
    let under = mailbox(|m| {
        if modal.is_some() {
            m.modal_changed = true;
            m.nav.push_entry(screen, &m.world_forms, modal);
        } else {
            m.nav.push(screen, &m.world_forms);
        }
        m.world_forms.clone()
    });
    sync_top_covered();
    debug_out(&format!("iced: {} pushed (screen stack, over forms {under:?})\n", screen.name()));
    // what its form's open event did, as the toolkit's push ran it: at once, on the pusher's lock, before its row's
    // music (`UIManager::Push` opened the form, then activated it)
    #[cfg(not(test))]
    bridge::menus::nav_opened(screen, sim_world);
    if screen == ScreenId::Splash {
        // Graphics resumes before the window pump can run again during a long world load.
        mailbox(mailbox::Mailbox::publish_splash);
        debug_out("iced: stack [Splash] published\n");
    }
    activate_row_music(screen);
}

/// Edit box `control`'s text in the model of the model-backed screen whose logic runs (its host has no form:
/// `menu::menus_ffi::Form`); empty when there is none.
#[cfg(not(test))]
pub(crate) fn nav_edit_text(control: u32) -> Vec<u8> {
    mailbox(|m| m.nav.model_mut().map(|model| model.edit_text(control))).unwrap_or_default()
}

/// Edit box `control`'s text set in that model.
#[cfg(not(test))]
pub(crate) fn nav_set_edit_text(control: u32, text: &[u8]) {
    mailbox(|m| {
        if let Some(model) = m.nav.model_mut() {
            model.set_edit_text(control, text);
        }
    });
}

/// The model-backed top screen of all, if it is form `form`'s.
pub(super) fn nav_top_screen(form: u32) -> Option<ScreenId> {
    nav_top().filter(|s| s.toolkit_form() == Some(form))
}

/// A click of control `control` of form `form` when that is the model-backed top screen of all (the fixture's
/// `click`, EE-SIM's), as the toolkit's trigger fired it: the control's event on the navigation queue, which the
/// UI thread's update runs (with no form). `None` when `form` is not that screen; `Some(false)` when the control has
/// no event.
pub(crate) fn nav_click(form: u32, control: u32, sim_world: &mut ee_sim::World) -> Option<bool> {
    let screen = nav_top_screen(form)?;
    let Some(event) = nav_control_event(screen, control, sim_world) else { return Some(false) };
    queue_nav_event(event);
    Some(true)
}

/// The event of control `control` of the model-backed `screen`: the one its opener hung on the button (its model's),
/// else the one its form's factory made, in the game's state now.
pub(super) fn nav_control_event(screen: ScreenId, control: u32, sim_world: &mut ee_sim::World) -> Option<MenuEvent> {
    let hung = mailbox(|m| m.nav.model_of(screen).and_then(|model| model.trigger(control, nav::Trigger::ButtonUp)));
    hung.or_else(|| nav::control_event(screen, control, game_state(sim_world)))
}

/// A button of the model-backed screen pushed last pressed (its iced press): its event queued as its trigger queued
/// it -> whether it has one.
#[cfg_attr(test, allow(dead_code))]
pub(crate) fn nav_press(control: u32, sim_world: &mut ee_sim::World) -> bool {
    let Some(screen) = mailbox(|m| m.nav.last_screen()) else { return false };
    let Some(event) = nav_control_event(screen, control, sim_world) else { return false };
    queue_nav_event(event);
    true
}

/// What the load and save screens' events depend on in the game now ([`nav::GameState`]).
#[cfg(not(test))]
pub(super) fn game_state(sim_world: &mut ee_sim::World) -> nav::GameState {
    nav::GameState {
        screen_active: crate::ui_host::game_view::screen_active(&mut crate::ui_host::game_cpp::Ffi, sim_world),
        in_editor: crate::ui_runtime::ui_objects::in_scenario_editor(),
    }
}

#[cfg(test)]
pub(super) fn game_state(_sim_world: &mut ee_sim::World) -> nav::GameState {
    nav::GameState::default()
}

/// The model-backed screen pushed last: the one whose logic runs (its open, its controls' events).
#[cfg_attr(test, allow(dead_code))]
pub(crate) fn nav_event_screen() -> Option<ScreenId> {
    mailbox(|m| m.nav.last_screen())
}

/// The requesting screen owns the list. Keep file I/O outside the mailbox lock.
#[cfg(not(test))]
pub(crate) fn delete_question(screen: ScreenId, control: u32) -> Option<nav::DeleteFile> {
    mailbox(|m| m.nav.delete_question(screen, control))
}

#[cfg(not(test))]
pub(crate) fn confirm_delete(target: nav::DeleteFile, remove: impl FnOnce(&[u8]) -> bool) {
    if mailbox(|m| m.nav.delete_row(&target).is_some()) && remove(&target.path()) {
        mailbox(|m| m.nav.file_deleted(target));
    }
}

/// The event a form's opener hangs on it before the push: the lobby and the in-game load screen
/// take one, the other screens' lifecycle is fixed (`nav`).
pub(crate) fn set_open_event(screen: ScreenId, event: Option<LobbyEvent>) {
    match screen {
        #[cfg(not(test))]
        ScreenId::RandomMap => crate::lobby::lobby_form_ffi::set_open_event(event),
        ScreenId::InGameLoad => mailbox(|m| m.nav.set_open_event(screen, event)),
        _ => {}
    }
}

/// The open event set on `screen`, if any.
#[cfg_attr(test, allow(dead_code))]
pub(crate) fn nav_open_event(screen: ScreenId) -> Option<LobbyEvent> {
    mailbox(|m| m.nav.open_event(screen))
}

/// `SwitchToForm` (`open` false) or `OpenForm` of a model-backed `screen`: the request queued
/// for the UI thread's message (true; the caller posts it), else false (a toolkit form, posted with its form).
pub(crate) fn request_screen(screen: ScreenId, open: bool) -> bool {
    if screen == ScreenId::ModalDialog || !screen.is_model_backed() {
        return false;
    }
    let request = if open { nav::ScreenRequest::Open(screen) } else { nav::ScreenRequest::SwitchTo(screen) };
    mailbox(|m| m.screen_requests.push_back(request));
    true
}

/// The UI that gets the box is also the one woken for it.
#[cfg(not(test))]
pub(crate) fn request_modal(model: crate::menu::dialog::model::Model) {
    use crate::ui_runtime::ui_objects::{self, UiSignal};
    let Some(ui) = ui_objects::ui() else { return };
    mailbox(|m| {
        m.screen_requests.push_back(nav::ScreenRequest::Modal(Box::new(model)));
        UiSignal::ScreenRequest.post_to(ui);
    });
}

/// The UI thread processes one queued request. A modal carries its entire model and
/// opens directly. Ordinary form requests continue through the screen push/swap ops.
pub(crate) fn take_screen_request(sim_world: &mut ee_sim::World) -> Option<(ScreenId, bool)> {
    let request = mailbox(|m| m.screen_requests.pop_front())?;
    match request {
        nav::ScreenRequest::Modal(model) => {
            push_screen(ScreenId::ModalDialog, Some(model), sim_world);
            None
        }
        other => Some((other.screen(), matches!(other, nav::ScreenRequest::Open(_)))),
    }
}

/// `f` on the model of the model-backed `screen` (its controls' state), if it is on the stack.
pub(crate) fn with_nav_model<R>(screen: ScreenId, f: impl FnOnce(&mut nav::Model) -> R) -> Option<R> {
    mailbox(|m| m.nav.model_of(screen).map(f))
}

/// List `control` of `screen` when it is the model-backed top screen of all: its lines and its selection, if it has
/// one (EE-SIM's list reads); `None` when it is not.
pub(crate) fn nav_list(screen: ScreenId, control: u32) -> Option<(Vec<Vec<u8>>, Option<u32>)> {
    mailbox(|m| {
        if m.nav.top(&m.world_forms) != Some(screen) {
            return None;
        }
        let model = m.nav.model_of(screen)?;
        Some((model.list_lines(control), model.list_selection_checked(control)))
    })
}

/// List `control` of `screen`, the model-backed top screen of all, changed to line `line` as its keys changed it
/// (`ChangeSelectionIndex(line, true, ..)`: the event hung on its selection change queued when it changed) -> whether
/// `screen` is that screen.
pub(crate) fn nav_list_select(screen: ScreenId, control: u32, line: u32) -> bool {
    let selected = mailbox(|m| {
        if m.nav.top(&m.world_forms) != Some(screen) {
            return None;
        }
        m.nav.model_of(screen).map(|model| model.list_select(control, line, true))
    });
    match selected {
        Some(fired) => {
            if let Some(event) = fired {
                queue_nav_event(event);
            }
            true
        }
        None => false,
    }
}

/// Model-backed screens have no native form or originating control. Queue
/// only the event, including when the UI thread runs without an Iced pump.
pub(crate) fn queue_nav_event(event: impl Into<MenuEvent>) {
    let event = event.into();
    #[cfg(not(test))]
    if crate::ui_runtime::ui_objects::manager().is_none() {
        return;
    }
    mailbox(|m| m.nav_events.push_back(event));
}

/// Release the mailbox before each callback. It can navigate and enqueue
/// more work, which belongs after events already pending in this pass.
pub(crate) fn dispatch_nav_events(mut dispatch: impl FnMut(MenuEvent)) {
    while let Some(event) = mailbox(|m| m.nav_events.pop_front()) {
        dispatch(event);
    }
}

/// The control of the model-backed top screen of all (form `form`) whose event is `event` (the fixture's
/// `clickevent`, EE-SIM's search): `None` when `form` is not that screen or no control has it.
pub(crate) fn nav_event_control(form: u32, event: MenuEvent, sim_world: &mut ee_sim::World) -> Option<u32> {
    let screen = nav_top_screen(form)?;
    // the control its open hung the event on, else the first whose event it is
    let hung = mailbox(|m| m.nav.model_of(screen).and_then(|model| model.control_of_trigger(event)));
    hung.or_else(|| nav::event_control(event, |control| nav_control_event(screen, control, sim_world)))
}

/// The screens' pop (`EE_SCREENS_OP_POP`): the top screen of all closes when it is a model-backed one -> true (the
/// toolkit pops nothing); false when the toolkit's top form is the top. The mods' forms are nothing to who closes a
/// screen: those that lie over it go with it.
pub(crate) fn nav_pop(sim_world: &mut ee_sim::World) -> bool {
    pop_screen(true, sim_world)
}

/// [`nav_pop`] for a swap (a screen's or the UI thread's): the screen below is not activated, as
/// the toolkit's `SwapForm` left the form below alone (the main game form's activation would resume the game the
/// screen's opening paused, between the two screens).
pub(crate) fn nav_pop_swapped(sim_world: &mut ee_sim::World) -> bool {
    pop_screen(false, sim_world)
}

/// `PopTo(form)` (the UI thread's 0x419 with a form) of the toolkit's top form: the model-backed screens over it
/// close, the top first, as the toolkit's forms over it did. (When toolkit forms lie over it, their pops prune the
/// screens over them.)
pub(crate) fn nav_pop_over_toolkit(sim_world: &mut ee_sim::World) {
    nav_pop_mod_forms(sim_world);
    while mailbox(|m| m.nav.top(&m.world_forms)).is_some() && pop_screen(true, sim_world) {}
}

/// The mods' forms close, if they are the top screen of all.
pub(crate) fn nav_pop_mod_forms(sim_world: &mut ee_sim::World) {
    if nav_top() == Some(ScreenId::ModForm) {
        pop_top(true, sim_world);
    }
}

pub(super) fn pop_screen(activate_below: bool, sim_world: &mut ee_sim::World) -> bool {
    if nav_top() == Some(ScreenId::ModForm) {
        pop_top(false, sim_world);
    }
    pop_top(activate_below, sim_world)
}

pub(super) fn pop_top(activate_below: bool, sim_world: &mut ee_sim::World) -> bool {
    match mailbox(|m| {
        let entry = m.nav.pop_entry(&m.world_forms)?;
        m.modal_changed |= entry.modal.is_some();
        Some(entry)
    }) {
        Some(entry) => {
            let screen = entry.screen;
            #[cfg(not(test))]
            if let Some(answer) = entry.modal.and_then(|model| model.finish()) {
                crate::menu::dialog_inputs_ffi::post_answer(answer);
            }
            sync_top_covered();
            debug_out(&format!("iced: {} popped (screen stack)\n", screen.name()));
            // its form's close event (the toolkit's Pop closed the form)
            #[cfg(not(test))]
            if let Some(form) = crate::civilization::civ_builder_model::BuilderForm::of_screen(screen) {
                crate::civilization::civ_builder_ffi::closed(form, sim_world);
            }
            #[cfg(not(test))]
            if screen == ScreenId::PostGame {
                crate::menu::post_game_ffi::closed(sim_world);
                if entry.resume_lobby {
                    crate::lobby::shell::post_return_from_game();
                }
            }
            #[cfg(not(test))]
            if screen == ScreenId::ScenarioIntro {
                // its close event: the briefing's blinking and sound stopped, the backdrop dropped
                crate::menu::scenario_screens_ffi::run_intro_event(
                    crate::menu::scenario_screens::IntroEvent::Close,
                    sim_world,
                );
            }
            // the screen below activated as `UIManager::Pop` activated the form below: a model-backed one's music, or
            // the toolkit's top form (the main game form resumes the game its leaving paused)
            if activate_below {
                match mailbox(|m| m.nav.top(&m.world_forms)) {
                    Some(below) => activate_row_music(below),
                    None => toolkit_top_call(Slot::Activate, sim_world),
                }
            }
            true
        }
        None => false,
    }
}

pub(super) const INTRO_MUSIC: &[u8] = br"sounds\EEIntro.mp3";

/// These forms temporarily suppress their usual track when entered from a game.
pub(crate) fn set_row_music(screen: ScreenId, music: &[u8]) {
    match screen {
        ScreenId::ScenarioPicker => mailbox(|m| m.scenario_music = (music != INTRO_MUSIC).then(|| music.to_vec())),
        ScreenId::CivBuilder => with_civ_builder(|m| m.music = music.to_vec()),
        _ => {}
    }
}

/// A model-backed screen's form row's music (`dbuiforms` `mMusicFile`), as `UIForm::Activate` played it: a track, or
/// "none" to stop the music (the builder's row as the game set it: cleared while the builder opens in game).
pub(crate) fn row_music(screen: ScreenId) -> Vec<u8> {
    match screen {
        ScreenId::MainMenu
        | ScreenId::SinglePlayer
        | ScreenId::GameTools
        | ScreenId::Campaign
        | ScreenId::CustomCampaign
        | ScreenId::CampaignScenario
        | ScreenId::CampaignEditor
        | ScreenId::LoadSave
        | ScreenId::RandomMap => INTRO_MUSIC.to_vec(),
        ScreenId::ScenarioPicker => mailbox(|m| m.scenario_music.clone().unwrap_or_else(|| INTRO_MUSIC.to_vec())),
        // The original unbound form had an empty music name. A prompt must not
        // interrupt the track on the screen underneath.
        ScreenId::ModalDialog | ScreenId::ModForm => Vec::new(),
        ScreenId::PostGame => b"sounds\\Arthurian.mp3".to_vec(),
        ScreenId::CivBuilder => with_civ_builder(|m| m.music.clone()),
        // its events set it while it is open (silent in a game)
        ScreenId::Settings => with_settings(|m| m.music.clone()),
        _ => b"none".to_vec(),
    }
}

/// Opening a screen selects music synchronously. Remember the selection until
/// publication, as an in-game swap may already have restored the default track.
pub(super) fn activate_row_music(screen: ScreenId) {
    play_row_music(screen);
    mailbox(|m| m.activated_music = Some(screen));
}

/// Play the screen's music independently of the toolkit's form stack.
#[cfg(not(test))]
pub(super) fn play_row_music(screen: ScreenId) {
    if ee_audio::sound::managerobj::unheard() {
        return;
    }
    if let Some(sound) = ee_audio::sound::managerobj::current() {
        ee_audio::sound::menu_music::select(sound, &row_music(screen));
    }
}

#[cfg(test)]
pub(super) fn play_row_music(screen: ScreenId) {
    let _ = row_music(screen);
}

/// The virtual member `member` (`EE_SCREENS_SV_*`: the form's kind's override, else `UIForm`'s) on the toolkit's top
/// form, if any.
#[cfg(not(test))]
pub(super) fn toolkit_top_call(member: Slot, sim_world: &mut ee_sim::World) {
    if let Some(state) = world_stack::current() {
        state.dispatch(member, sim_world);
    }
}

#[cfg(test)]
pub(super) fn toolkit_top_call(_: Slot, _sim_world: &mut ee_sim::World) {}

/// The top screen of all when it is a model-backed one.
pub(crate) fn nav_top() -> Option<ScreenId> {
    mailbox(|m| m.nav.top(&m.world_forms))
}

/// Its form id (the fixture's `form` line).
pub(crate) fn nav_top_form() -> Option<u32> {
    nav_top().and_then(ScreenId::toolkit_form)
}

/// Whether the model-backed `screen` is drawn (`IsFormVisible`: up, or under a form that does not cover
/// it).
#[cfg_attr(test, allow(dead_code))]
pub(crate) fn nav_drawn(screen: ScreenId) -> bool {
    mailbox(|m| m.nav.drawn(&m.world_forms).iter().any(|&(drawn, _)| drawn == screen))
}

/// A loading overlay gives way to a new world. With no overlay, replace the current world.
pub(crate) fn swap_toolkit_form(form: Option<FormKey>, sim_world: &mut ee_sim::World) {
    if nav_pop_swapped(sim_world) {
        world_stack::push(form, sim_world);
    } else {
        world_stack::swap(form, sim_world);
    }
}

#[cfg(not(test))]
pub(super) fn sync_top_covered() {
    world_stack::set_top_covered(nav_top().is_some());
}

#[cfg(test)]
pub(super) fn sync_top_covered() {}

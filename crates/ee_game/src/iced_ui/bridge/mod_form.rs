//! The mods' screen on the UI thread: what the scripts opened and closed since the last pass goes on the stack of
//! screens or off it, and what the player did goes to the scripts.

use ee_mods::ui::screens::{Did, Shown};
use ee_mods::ui::{ControlKind, Made};

use super::super::mailbox::mailbox;
use super::super::mod_form::{self, Action};
use super::super::{lobby_covered, nav_pop_mod_forms, nav_push, ScreenId};
use crate::gamecpp::WorldReadGuard;
use crate::mods::presentation;

fn made() -> &'static Made {
    &crate::mods::active().screens
}

/// One pass of the UI thread's: the scripts hear what they wait for, and the forms that are open show.
pub(in crate::iced_ui) fn run(world: &mut ee_sim::World) {
    if made().is_empty() {
        return;
    }
    let (is_up, top, over_a_form, was_up, held, openings) = mailbox(|m| {
        m.nav.prune(&m.world_forms);
        let (is_up, top) = (m.nav.has(ScreenId::ModForm), m.nav.top(&m.world_forms));
        // (scripts know a form by its number)
        let openings = m.nav.openings(&m.world_forms).into_iter();
        let openings: Vec<_> = openings.filter_map(|(screen, at)| Some((screen.toolkit_form()?, at))).collect();
        (is_up, top, !m.world_forms.is_empty(), m.mod_form.is_up, m.mod_form.holds, openings)
    });
    // (the lobby's screens lie over all of these)
    let in_lobby = lobby_covered();
    let in_front = top == Some(ScreenId::ModForm);
    let (width, height) = crate::ui_runtime::world_form::window_size();
    let screens = crate::gamecpp::with_world_read_lock(|| {
        if was_up && !is_up {
            // the screen that they lay over closed
            presentation::close_all(world);
        }
        presentation::follow_game_forms(world, &openings);
        presentation::run_screens(world, (width as f32, height as f32), is_up && (!in_front || in_lobby))
    });
    let Some(screens) = screens else { return };
    let can_open = (top.is_some() || over_a_form) && top != Some(ScreenId::Splash) && !in_lobby;
    let opens = screens.open && !is_up && can_open;
    let closes = !screens.open && in_front;
    let holds = screens.open && screens.pauses && world.world_record.game_screen_active;
    if opens || closes || holds != held {
        let _world = WorldReadGuard::acquire();
        if opens {
            nav_push(ScreenId::ModForm, world);
        } else if closes {
            nav_pop_mod_forms(world);
        }
        // (a game that the player held stays so)
        let by_player = || ee_sim::world::WorldView::from_world(world).is_some_and(|view| view.user_paused());
        if holds != held && (holds || !by_player()) {
            crate::gamecpp::world::pause(holds);
        }
    }
    mailbox(|m| (m.mod_form.is_up, m.mod_form.holds) = (m.nav.has(ScreenId::ModForm), holds));
}

/// The forms for the screen that opens.
pub(super) fn opened() -> Vec<Shown> {
    let (revision, shown) = presentation::shown_forms(None).unwrap_or_default();
    mailbox(|m| (m.mod_form.revision, m.mod_form.shown) = (revision, shown.clone()));
    shown
}

/// The forms for the screen that is up, when they changed.
pub(super) fn poll() {
    let seen = mailbox(|m| m.mod_form.revision);
    if let Some((revision, shown)) = presentation::shown_forms(Some(seen)) {
        mailbox(|m| {
            (m.mod_form.revision, m.mod_form.shown) = (revision, shown.clone());
            m.updated_mod_form = Some(shown);
        });
    }
}

/// The parts of the window that the open forms lie over.
pub(in crate::iced_ui) fn areas() -> Vec<[f32; 4]> {
    let (width, height) = crate::ui_runtime::world_form::window_size();
    mailbox(|m| mod_form::areas(made(), &m.mod_form.shown, width as f32, height as f32))
}

/// What the player did.
pub(super) fn act(action: Action, world: &mut ee_sim::World) {
    match action {
        Action::CloseFront => presentation::close_front(world),
        Action::Did(control, did) => {
            let c = &made().controls[control];
            let presses = matches!(c.kind, ControlKind::Button { .. } | ControlKind::CheckBox | ControlKind::Radio);
            if did == Did::Press && presses && !c.sound.is_empty() {
                super::super::theme::play_ui_sound(&c.sound);
            }
            presentation::did(world, control, did);
        }
    }
}

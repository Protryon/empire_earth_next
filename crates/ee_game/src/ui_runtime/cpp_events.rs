//! The events the game's forms, their hot keys and the session run on the UI thread.

use crate::hud::main_game::MainGameEvent;
use crate::hud::main_group_calls;
use crate::input::camera::CameraEvent;
use crate::input::hot_keys::Shortcut;
use crate::input::hotkeyobj::HotKey;
use crate::menu::menu_event::MenuEvent;
use crate::ui_host::game_cpp::Cpp;
use crate::ui_runtime::game_event::Event;
use crate::ui_runtime::world_form::FormKey;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ScreenEvent {
    Game(MainGameEvent),
    Camera(CameraEvent),
    Shortcut(Shortcut),
    /// The hot key of the command button `button` pressed or released.
    Command {
        button: usize,
        pressed: bool,
    },
    /// The game's timer ran out.
    TimerExpired,
    /// The cinematic ended at its saved end time.
    EndCinematic,
    /// An event of a menu or of the scenario editor.
    Screen(MenuEvent),
}

impl ScreenEvent {
    /// A menu's control may fire an event of the main game form.
    #[cfg(not(test))]
    fn from_menu(event: MenuEvent) -> Self {
        let game = match event {
            MenuEvent::Numbered(number) => MainGameEvent::from_number(number),
            _ => None,
        };
        game.map_or(Self::Screen(event), Self::Game)
    }

    /// Run on the form `form` (`None`: on no form).
    fn run(self, c: &mut impl Cpp, form: Option<FormKey>, sim_world: &mut ee_sim::World) -> i32 {
        match self {
            Self::Command { button, pressed } => main_group_calls::hot_key_event(c, button, pressed, sim_world),
            Self::TimerExpired => return c.ev_timer_expired(sim_world),
            Self::EndCinematic => c.ev_end_cinematic(sim_world),
            #[cfg(not(test))]
            Self::Game(event) => {
                return crate::hud::main_game_ffi::dispatch(&mut crate::menu::menus_ffi::Form(form), event, sim_world);
            }
            #[cfg(not(test))]
            Self::Camera(event) => crate::input::camera_ffi::dispatch(event, sim_world),
            #[cfg(not(test))]
            Self::Shortcut(shortcut) => crate::input::hot_keys_ffi::dispatch(shortcut, sim_world),
            #[cfg(not(test))]
            Self::Screen(event) => return crate::menu::menus_ffi::ee_screens_event(event, form, sim_world),
            #[cfg(test)]
            Self::Game(_) | Self::Camera(_) | Self::Shortcut(_) | Self::Screen(_) => {
                let _ = form;
            }
        }
        0
    }
}

/// Dispatch a model-backed screen event without allocating a native event.
#[cfg(not(test))]
pub(crate) fn dispatch_nav_event(event: MenuEvent, sim_world: &mut ee_sim::World) {
    ScreenEvent::from_menu(event).process(None, None, sim_world);
}

impl Event for ScreenEvent {
    #[cfg(not(test))]
    fn process(&self, form: Option<FormKey>, _trigger: Option<HotKey>, sim_world: &mut ee_sim::World) -> i32 {
        // A shortcut may outlive removal of the form it was bound to.
        if form.is_some() && crate::ui_runtime::world_form::find(form).is_none() {
            return 0;
        }
        self.run(&mut crate::ui_host::game_cpp::Ffi, form, sim_world)
    }

    #[cfg(test)]
    fn process(&self, _: Option<FormKey>, _: Option<HotKey>, _: &mut ee_sim::World) -> i32 {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui_host::game_cpp::Fake;
    use crate::ui_runtime::game_event::UiEvent;

    #[test]
    fn a_posted_screen_event_keeps_its_arguments() {
        let command = ScreenEvent::Command { button: 10, pressed: true };
        let posted = UiEvent::new(command);
        assert_eq!(posted.handler::<ScreenEvent>(), Some(&command));
        assert!(posted.handler::<crate::editor::editor_events::EditorEvent>().is_none());
    }

    #[test]
    fn the_events() {
        let sim_world = &mut ee_sim::World::new();
        let mut f = Fake::default();
        f.answer("ev_timer_expired", &[3]);
        assert_eq!(ScreenEvent::TimerExpired.run(&mut f, FormKey::from_word(9), sim_world), 3);
        assert_eq!(ScreenEvent::EndCinematic.run(&mut f, FormKey::from_word(9), sim_world), 0);
        assert_eq!(f.calls(), "ev_timer_expired()\nev_end_cinematic()");
        // a hot key: pressed (the saved groups' state reset), released; no button: nothing
        let mut f = Fake::default();
        ScreenEvent::Command { button: 7, pressed: true }.run(&mut f, FormKey::from_word(9), sim_world);
        assert_eq!(f.calls(), "mg_saved_groups_reset()");
        let mut f = Fake::default();
        ScreenEvent::Command { button: 0, pressed: true }.run(&mut f, FormKey::from_word(9), sim_world);
        assert_eq!(f.calls(), "");
    }
}

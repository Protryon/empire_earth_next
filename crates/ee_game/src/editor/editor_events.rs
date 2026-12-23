//! The two queued scenario editor commands. A viewport request is an immutable
//! snapshot so rapid toggles cannot overwrite one another before delivery.

use crate::ui_runtime::game_event;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuickFile {
    Load,
    Save,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum EditorEvent {
    Viewport { rectangle: [f32; 4], hidden: bool },
    SaveTriggers,
}

impl EditorEvent {
    /// The shortcut registry owns the initial reference until unbinding.
    pub(crate) fn into_handle(self) -> game_event::EventKey {
        game_event::event_new(4, 0, self)
    }

    /// A successful post retains its own copy in the receiving UI's queue.
    #[cfg(not(test))]
    pub(crate) fn post(self) {
        let handle = self.into_handle();
        crate::ui_runtime::ui_objects::ui_post_event(handle);
        game_event::release(handle);
    }
}

impl game_event::Event for EditorEvent {
    fn process(&self, _: usize, _: Option<crate::input::hotkeyobj::HotKey>, world: &mut ee_sim::World) -> i32 {
        #[cfg(not(test))]
        {
            crate::editor::editor_form_ffi::deliver(*self, world)
        }
        #[cfg(test)]
        {
            let _ = world;
            0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui_runtime::ui_objects::{EeScreensUserInterfaceFields, UiSignal};

    #[test]
    fn queued_viewports_keep_their_own_state_after_the_sender_releases_them() {
        let ui = EeScreensUserInterfaceFields::default();
        let changes = [
            EditorEvent::Viewport { rectangle: [0., 0., 1024., 606.], hidden: true },
            EditorEvent::Viewport { rectangle: [0., 0., 1024., 447.], hidden: false },
        ];
        for change in changes {
            let handle = change.into_handle();
            UiSignal::Event(game_event::lookup(handle).unwrap()).post_to(&ui);
            game_event::release(handle);
        }
        for expected in changes {
            let Some(UiSignal::Event(queued)) = ui.posts.next() else { panic!("a queued viewport") };
            assert_eq!(queued.handler::<EditorEvent>(), Some(&expected));
        }
        assert!(ui.posts.next().is_none());
    }

    #[test]
    fn trigger_save_is_a_distinct_shortcut_event() {
        let handle = EditorEvent::SaveTriggers.into_handle();
        let event = game_event::lookup(handle).unwrap();
        game_event::release(handle);
        assert_eq!(event.diagnostics(), (4, 0));
        assert_eq!(event.handler::<EditorEvent>(), Some(&EditorEvent::SaveTriggers));
    }
}

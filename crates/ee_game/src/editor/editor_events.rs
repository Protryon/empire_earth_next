//! The two queued scenario editor commands. A viewport request is an immutable
//! snapshot so rapid toggles cannot overwrite one another before delivery.

use crate::ui_runtime::game_event::{self, UiEvent};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuickFile {
    Load,
    Save,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum EditorEvent {
    Viewport {
        rectangle: [f32; 4],
        hidden: bool,
    },
    SaveTriggers,
    /// A mod's key, by its place among the mods' keys.
    ModKey(usize),
}

impl EditorEvent {
    #[cfg(not(test))]
    pub(crate) fn post(self) {
        crate::ui_runtime::ui_objects::ui_post_event(UiEvent::new(self));
    }
}

impl game_event::Event for EditorEvent {
    fn process(
        &self,
        _: Option<crate::ui_runtime::world_form::FormKey>,
        _: Option<crate::input::hotkeyobj::HotKey>,
        world: &mut ee_sim::World,
    ) -> i32 {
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
    fn queued_viewports_keep_their_own_state() {
        let ui = EeScreensUserInterfaceFields::default();
        let changes = [
            EditorEvent::Viewport { rectangle: [0., 0., 1024., 606.], hidden: true },
            EditorEvent::Viewport { rectangle: [0., 0., 1024., 447.], hidden: false },
        ];
        for change in changes {
            UiSignal::Event(UiEvent::new(change)).post_to(&ui);
        }
        for expected in changes {
            let Some(UiSignal::Event(queued)) = ui.posts.next() else { panic!("a queued viewport") };
            assert_eq!(queued.handler::<EditorEvent>(), Some(&expected));
        }
        assert!(ui.posts.next().is_none());
    }

    #[test]
    fn trigger_save_is_a_distinct_shortcut_event() {
        let event = UiEvent::new(EditorEvent::SaveTriggers);
        assert_eq!(event.handler::<EditorEvent>(), Some(&EditorEvent::SaveTriggers));
    }
}

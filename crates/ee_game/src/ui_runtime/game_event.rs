//! Events the shortcuts fire and the UI thread's queue delivers.
use core::any::Any;
use std::sync::Arc;

use crate::input::hotkeyobj::HotKey;

/// What an event does.
pub(crate) trait Event: Any + Send + Sync + core::fmt::Debug {
    /// Run on the form `form` (its key's word, 0 for none), fired by `trigger` or posted.
    fn process(&self, form: usize, trigger: Option<HotKey>, sim_world: &mut ee_sim::World) -> i32;
}

/// An event, shared by the shortcuts and the queued posts that hold it.
#[derive(Clone)]
pub struct UiEvent(Arc<dyn Event>);

impl core::fmt::Debug for UiEvent {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        self.0.fmt(f)
    }
}

/// The same event, not an equal one.
impl PartialEq for UiEvent {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}
impl Eq for UiEvent {}

impl UiEvent {
    pub(crate) fn new(event: impl Event) -> Self {
        Self(Arc::new(event))
    }

    pub(crate) fn process(&self, form: usize, trigger: Option<HotKey>, sim_world: &mut ee_sim::World) -> i32 {
        self.0.process(form, trigger, sim_world)
    }
}

/// The events of recorded calls and scripted hosts, which know them by number.
#[cfg(test)]
pub(crate) mod numbered {
    use super::*;

    #[derive(Debug)]
    struct Numbered(usize);

    impl Event for Numbered {
        fn process(&self, _: usize, _: Option<HotKey>, _: &mut ee_sim::World) -> i32 {
            0
        }
    }

    impl UiEvent {
        /// The event `number`, none for 0.
        pub(crate) fn numbered(number: usize) -> Option<Self> {
            (number != 0).then(|| Self::new(Numbered(number)))
        }

        pub(crate) fn number(&self) -> usize {
            self.handler::<Numbered>().expect("a numbered event").0
        }

        pub(crate) fn handler<T: Event>(&self) -> Option<&T> {
            (self.0.as_ref() as &dyn Any).downcast_ref()
        }

        pub(crate) fn holders(&self) -> usize {
            Arc::strong_count(&self.0)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};

    #[derive(Debug)]
    struct Probe(Arc<AtomicBool>);

    impl Drop for Probe {
        fn drop(&mut self) {
            self.0.store(true, Ordering::SeqCst);
        }
    }

    impl Event for Probe {
        fn process(&self, _: usize, _: Option<HotKey>, _: &mut ee_sim::World) -> i32 {
            assert!(!self.0.load(Ordering::SeqCst));
            73
        }
    }

    #[test]
    fn abandoned_ui_releases_queued_events_and_replacement_rejects_old_keys() {
        use crate::ui_runtime::ui_objects::EeScreensUserInterfaceFields;
        let ui = EeScreensUserInterfaceFields::default();
        let replacement = EeScreensUserInterfaceFields::default();
        let dropped = Arc::new(AtomicBool::new(false));
        let event = UiEvent::new(Probe(Arc::clone(&dropped)));
        let a = ui.queue_event(event.clone());
        let b = ui.queue_event(event);
        assert!(!dropped.load(Ordering::SeqCst));
        assert!(replacement.take_event(a).is_none());
        assert_eq!(ui.take_event(a).unwrap().process(0, None, &mut ee_sim::World::new()), 73);
        assert!(ui.take_event(a).is_none());
        assert_ne!(a, b);
        assert!(!dropped.load(Ordering::SeqCst));
        drop(ui);
        assert!(dropped.load(Ordering::SeqCst));
    }
}

/// The shortcuts whose events run on the form they are bound to.
pub(crate) mod shortcuts {
    use super::UiEvent;
    use crate::input::hotkeyobj::{self, EeUiHotKey, HotKey, HotKeyHost};

    #[derive(Debug)]
    struct Bindings;

    impl HotKeyHost for Bindings {
        fn process(&self, key: HotKey, event: &UiEvent, sim_world: &mut ee_sim::World) {
            if let Some(binding) = hotkeyobj::hotkey(key) {
                event.process(binding.form(), Some(key), sim_world);
            }
        }
    }

    pub(crate) fn new() -> HotKey {
        EeUiHotKey::create(&Bindings)
    }

    #[cfg(not(test))]
    pub(crate) fn bind(form: usize, scan: ee_base::input::hotkey::ScanCode) -> HotKey {
        EeUiHotKey::create_bound(&Bindings, form, scan)
    }

    pub(crate) fn copy(form: usize, source: Option<HotKey>) -> HotKey {
        match source.and_then(hotkeyobj::hotkey) {
            Some(src) => EeUiHotKey::create_copy(&Bindings, &src, form),
            None => new(),
        }
    }

    #[cfg(not(test))]
    pub(crate) fn load(file: &mut ee_base::fs::GameFile) {
        hotkeyobj::create_all(file, &Bindings);
    }

    #[test]
    fn copied_shortcut_owns_its_event_and_can_remove_itself_while_firing() {
        let sim_world = &mut ee_sim::World::new();
        use ee_base::input::hotkey::HotKeyEvent;
        use std::sync::Arc;

        #[derive(Debug)]
        struct RemoveSelf(Arc<()>);

        impl super::Event for RemoveSelf {
            fn process(&self, form: usize, trigger: Option<HotKey>, _sim_world: &mut ee_sim::World) -> i32 {
                assert_eq!(form, 0x50);
                EeUiHotKey::destroy(trigger.unwrap());
                assert_eq!(Arc::strong_count(&self.0), 2);
                0
            }
        }

        let probe = Arc::new(());
        let event = UiEvent::new(RemoveSelf(Arc::clone(&probe)));
        let source = new();
        hotkeyobj::hotkey(source).unwrap().set_event(HotKeyEvent::JustPressed, Some(event));
        let bound = copy(0x50, Some(source));
        EeUiHotKey::destroy(source);
        assert_eq!(Arc::strong_count(&probe), 2);
        let event = hotkeyobj::hotkey(bound).unwrap().event(HotKeyEvent::JustPressed).unwrap();
        Bindings.process(bound, &event, sim_world);
        drop(event);
        assert!(hotkeyobj::hotkey(bound).is_none());
        assert_eq!(Arc::strong_count(&probe), 1);
    }
}

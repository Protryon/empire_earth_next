//! Game-owned events for keyboard bindings and queued editor actions.
use core::any::Any;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard};

use ee_data::keys::{IssuedKey, KeyIssuer};

use crate::input::hotkeyobj::HotKey;

ee_data::issued_keys! {
    /// An event, from its creation until its last handle is released.
    pub EventKey = UiEvent;
}

impl EventKey {
    /// The key a numbered slot or operation of the scenario editor holds (0: none).
    pub(crate) fn from_raw(raw: usize) -> Option<Self> {
        core::num::NonZeroUsize::new(raw).map(Self::from_issued)
    }
}

/// The offsets of `kind` and `code` are the ones the retired Windows harness reads.
/// Game code names an event by its key and resolves it before accessing the event.
#[repr(C)]
pub(crate) struct Record {
    reserved: [u8; 0x14],
    kind: u32,
    code: u32,
    handler: Box<dyn Event>,
}

const _: () = assert!(core::mem::offset_of!(Record, kind) == 0x14);
const _: () = assert!(core::mem::offset_of!(Record, code) == 0x18);

pub(crate) trait Event: Any + Send + Sync + core::fmt::Debug {
    /// Run on the form `form` (its key's word, 0 for none), fired by `trigger` or posted.
    fn process(&self, form: usize, trigger: Option<HotKey>, sim_world: &mut ee_sim::World) -> i32;
}

impl Record {
    pub(crate) fn process(&self, form: usize, trigger: Option<HotKey>, sim_world: &mut ee_sim::World) -> i32 {
        self.handler.process(form, trigger, sim_world)
    }

    #[cfg(test)]
    pub(crate) fn handler<T: Event>(&self) -> Option<&T> {
        (self.handler.as_ref() as &dyn Any).downcast_ref()
    }

    #[cfg(test)]
    pub(crate) fn diagnostics(&self) -> (u32, u32) {
        (self.kind, self.code)
    }
}

/// Count the handles stored in editor jobs and shortcut slots separately
/// from in-flight callbacks. An event stops resolving as soon as its last
/// handle is released, even if one of its callbacks is still running.
struct Entry {
    owners: usize,
    record: Arc<Record>,
}

struct Events {
    keys: KeyIssuer<EventKey>,
    live: BTreeMap<EventKey, Entry>,
}

static EVENTS: Mutex<Events> = Mutex::new(Events { keys: KeyIssuer::new(), live: BTreeMap::new() });

fn events() -> MutexGuard<'static, Events> {
    EVENTS.lock().unwrap_or_else(|e| e.into_inner())
}

pub(crate) fn event_new(kind: u32, code: u32, handler: impl Event) -> EventKey {
    let record = Arc::new(Record { reserved: [0; 0x14], kind, code, handler: Box::new(handler) });
    let mut events = events();
    let key = events.keys.issue();
    events.live.insert(key, Entry { owners: 1, record });
    key
}

pub(crate) fn retain(event: EventKey) {
    if let Some(entry) = events().live.get_mut(&event) {
        entry.owners = entry.owners.checked_add(1).expect("event reference count overflow");
    }
}

pub(crate) fn release(event: EventKey) {
    let removed = {
        let mut events = events();
        let Some(entry) = events.live.get_mut(&event) else { return };
        entry.owners -= 1;
        if entry.owners != 0 {
            return;
        }
        events.live.remove(&event)
    };
    // Scenario cleanup may itself post or release an event.
    drop(removed);
}

pub(crate) fn lookup(event: EventKey) -> Option<Arc<Record>> {
    events().live.get(&event).map(|e| Arc::clone(&e.record))
}

pub(crate) fn process(
    event: EventKey,
    form: usize,
    trigger: Option<HotKey>,
    sim_world: &mut ee_sim::World,
) -> i32 {
    // No registry guard survives into a callback, which may destroy the binding.
    lookup(event).map_or(0, |event| event.process(form, trigger, sim_world))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};

    /// Releases its own event, then fires the next one.
    #[derive(Debug)]
    struct Probe {
        dropped: Arc<AtomicBool>,
        own: std::sync::OnceLock<EventKey>,
        next: Option<EventKey>,
    }

    impl Drop for Probe {
        fn drop(&mut self) {
            self.dropped.store(true, Ordering::SeqCst);
        }
    }

    impl Event for Probe {
        fn process(&self, _: usize, _: Option<HotKey>, sim_world: &mut ee_sim::World) -> i32 {
            let own = *self.own.get().unwrap();
            release(own);
            assert!(lookup(own).is_none());
            assert!(!self.dropped.load(Ordering::SeqCst));
            if let Some(next) = self.next {
                assert_eq!(process(next, 0, None, sim_world), 73);
            }
            73
        }
    }

    fn probe(code: u32, dropped: &Arc<AtomicBool>, next: Option<EventKey>) -> EventKey {
        let event = event_new(3, code, Probe { dropped: Arc::clone(dropped), own: Default::default(), next });
        lookup(event).unwrap().handler::<Probe>().unwrap().own.set(event).unwrap();
        event
    }

    #[test]
    fn callback_survives_release_of_the_last_control_reference() {
        let sim_world = &mut ee_sim::World::new();
        let dropped = Arc::new(AtomicBool::new(false));
        let event = probe(42, &dropped, None);
        let fields = lookup(event).unwrap();
        assert_eq!(fields.diagnostics(), (3, 42));
        assert!(fields.handler::<Probe>().is_some());
        drop(fields);
        assert_eq!(process(event, 0, None, sim_world), 73);
        assert!(dropped.load(Ordering::SeqCst));
    }

    #[test]
    fn abandoned_ui_releases_queued_events_and_replacement_rejects_old_keys() {
        use crate::ui_runtime::ui_objects::EeScreensUserInterfaceFields;
        let ui = EeScreensUserInterfaceFields::default();
        let replacement = EeScreensUserInterfaceFields::default();
        let dropped = Arc::new(AtomicBool::new(false));
        let event = probe(1, &dropped, None);
        let a = ui.queue_event(event).unwrap();
        let b = ui.queue_event(event).unwrap();
        release(event);
        assert!(!dropped.load(Ordering::SeqCst));
        assert!(replacement.take_event(a).is_none());
        assert!(ui.take_event(a).is_some());
        assert!(ui.take_event(a).is_none());
        assert_ne!(a, b);
        assert!(!dropped.load(Ordering::SeqCst));
        drop(ui);
        assert!(dropped.load(Ordering::SeqCst));
    }

    #[test]
    fn queued_owner_can_release_itself_and_dispatch_another_event() {
        let sim_world = &mut ee_sim::World::new();
        let first = Arc::new(AtomicBool::new(false));
        let second = Arc::new(AtomicBool::new(false));
        let nested = probe(2, &second, None);
        let event = probe(1, &first, Some(nested));
        retain(event);
        release(event);
        assert_eq!(process(event, 0, None, sim_world), 73);
        assert!(first.load(Ordering::SeqCst));
        assert!(second.load(Ordering::SeqCst));
        assert_eq!(process(event, 0, None, sim_world), 0);
        // a released key is not issued again
        let later = probe(3, &first, None);
        assert_ne!(later, event);
        release(later);
    }
}

/// Bindings retain the events they can fire, independently of the active form.
pub(crate) mod shortcuts {
    use super::EventKey;
    use crate::input::{
        hotkeyobj::{self, EeUiHotKey, HotKey, HotKeyHost},
        shortcut_table::EventCall,
    };

    #[derive(Debug)]
    struct Bindings;

    impl HotKeyHost for Bindings {
        fn event_call(&self, _: HotKey, event: EventKey, call: EventCall) {
            match call {
                EventCall::Reference => super::retain(event),
                EventCall::Dereference => super::release(event),
                EventCall::Initialize | EventCall::Uninitialize => {}
            }
        }

        fn process(&self, key: HotKey, event: EventKey, sim_world: &mut ee_sim::World) {
            if let Some(binding) = hotkeyobj::hotkey(key) {
                super::process(event, binding.form(), Some(key), sim_world);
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
        let event = super::event_new(3, 42, RemoveSelf(Arc::clone(&probe)));
        let source = new();
        hotkeyobj::hotkey(source).unwrap().set_event(HotKeyEvent::JustPressed, Some(event));
        super::release(event);
        let bound = copy(0x50, Some(source));
        EeUiHotKey::destroy(source);
        assert_eq!(Arc::strong_count(&probe), 2);
        Bindings.process(bound, event, sim_world);
        assert!(hotkeyobj::hotkey(bound).is_none());
        assert_eq!(Arc::strong_count(&probe), 1);
    }
}

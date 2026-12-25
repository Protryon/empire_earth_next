//! The game's threads and their synchronization, on `std::thread` and `std::sync` (the Low-Level Engine's Thread
//! System before): events, message threads with their queues, and the window-event pump of the
//! UI thread.

mod sync;
mod thread;

use std::cell::RefCell;
use std::rc::Rc;

pub use sync::{Event, INFINITE};
pub use thread::{set_priority, MessageThread, ThreadPriority};

/// A window-event pump: true when it dispatched an event.
pub type Pump = Rc<dyn Fn() -> bool>;

thread_local! {
    /// The window-event pump, only on the thread that installed it (the game's).
    static PUMP: RefCell<Option<Pump>> = const { RefCell::new(None) };
}

/// Installs (or removes) the window-event pump on the calling thread.
pub fn set_event_pump(pump: Option<Pump>) {
    PUMP.set(pump);
}

/// Whether the calling thread has a window-event pump (the game's UI thread).
pub fn on_pump_thread() -> bool {
    PUMP.with_borrow(|pump| pump.is_some())
}

/// One call of the calling thread's pump -> it dispatched an event (false without a pump). An event may install another
/// pump or come back here, so the pump is not borrowed while it runs.
pub fn pump_event() -> bool {
    let pump = PUMP.with_borrow(Clone::clone);
    pump.is_some_and(|pump| pump())
}

/// Dispatches the window events waiting now (on the pump's thread; nothing elsewhere).
pub fn dispatch_window_events() {
    while pump_event() {}
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    /// Every test has a thread of its own, and so its own pump.
    #[test]
    fn the_pump_thread_is_the_one_that_set_a_pump() {
        assert!(!on_pump_thread(), "no pump set");
        set_event_pump(None);
        assert!(!on_pump_thread(), "a thread without a pump");
        set_event_pump(Some(Rc::new(|| true)));
        assert!(on_pump_thread() && pump_event());
        assert!(!std::thread::spawn(|| on_pump_thread() || pump_event()).join().unwrap(), "another thread");
    }

    #[test]
    fn the_pump_runs_when_nothing_is_posted() {
        let pumped = Rc::new(Cell::new(0));
        let count = Rc::clone(&pumped);
        set_event_pump(Some(Rc::new(move || {
            count.set(count.get() + 1);
            count.get() < 3
        })));
        let me = MessageThread::<()>::new("test");
        assert_eq!(me.receive(), None);
        dispatch_window_events();
        assert_eq!(pumped.get(), 3, "one in the receive, two in the dispatch");
    }

    #[test]
    fn the_pump_can_post_back_to_an_empty_queue() {
        let me = Rc::new(MessageThread::new("test"));
        let target = Rc::clone(&me);
        set_event_pump(Some(Rc::new(move || {
            target.post(String::from("from the window"));
            set_event_pump(None);
            true
        })));
        me.post(String::from("already waiting"));
        assert_eq!(me.receive().as_deref(), Some("already waiting"));
        assert!(on_pump_thread());
        assert_eq!(me.receive(), None);
        assert!(!on_pump_thread());
        assert_eq!(me.receive().as_deref(), Some("from the window"));
        assert_eq!(me.receive(), None);
    }

    #[test]
    fn a_pump_can_replace_itself() {
        set_event_pump(Some(Rc::new(|| {
            set_event_pump(None);
            true
        })));
        dispatch_window_events();
        assert!(!on_pump_thread());
    }
}

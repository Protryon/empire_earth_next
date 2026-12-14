//! Non-owning access to the UI's existing TS queue. A second staging queue would
//! reorder selection changes relative to game posts and the queue-done barrier.
use ee_base::ts::{EeTsThread, PlatHost};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock, Weak};

/// Only the game retains the endpoint for the lifetime of a UI. A post may
/// complete during teardown, but must not enter the replacement UI's queue.
#[derive(Debug, Default)]
pub struct UiRegistration {
    posts: RwLock<Weak<UiPosts>>,
    group: RwLock<Weak<PanelReset>>,
}

/// The current main group owns this flag. An old simulation update can never
/// reset the replacement group, even when both panels belong to the same UI.
#[derive(Debug, Default)]
pub struct PanelReset(AtomicBool);

impl PanelReset {
    pub fn set(&self, value: bool) {
        self.0.store(value, Ordering::Release);
    }

    pub fn pending(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }
}

impl UiRegistration {
    pub fn register_panel(&self, reset: &Arc<PanelReset>) {
        *self.group.write().unwrap_or_else(|e| e.into_inner()) = Arc::downgrade(reset);
    }

    pub fn reset_panel(&self) {
        if let Some(flag) = self.group.read().unwrap_or_else(|e| e.into_inner()).upgrade() {
            flag.set(true);
        }
    }

    pub fn register(&self, posts: &Arc<UiPosts>) {
        *self.posts.write().unwrap_or_else(|e| e.into_inner()) = Arc::downgrade(posts);
    }

    pub fn unregister(&self, posts: &Arc<UiPosts>) {
        let mut current = self.posts.write().unwrap_or_else(|e| e.into_inner());
        if current.ptr_eq(&Arc::downgrade(posts)) {
            *current = Weak::new();
        }
    }

    /// Release the registration lock before acquiring either TS queue lock.
    pub fn current(&self) -> Option<Arc<UiPosts>> {
        self.posts.read().unwrap_or_else(|e| e.into_inner()).upgrade()
    }
}

#[derive(Default)]
pub struct UiPosts {
    thread: Option<Arc<EeTsThread>>,
    icon_pending: AtomicBool,
}

impl UiPosts {
    pub fn new(thread: Option<Arc<EeTsThread>>) -> Self {
        Self { thread, icon_pending: AtomicBool::new(false) }
    }

    fn post(&self, message: u32, arg: usize) {
        if let Some(thread) = &self.thread {
            thread.post(&PlatHost, message, core::ptr::without_provenance_mut(arg), core::ptr::null_mut(), true);
        }
    }

    pub fn saved_group(&self, group: i64) {
        self.post(0x435, group as usize);
    }

    pub fn background_media(&self) {
        self.post(0x403, 0);
    }

    /// The game and all simulation producers compete for one outstanding refresh.
    pub fn icon_bar_once(&self) -> bool {
        if self.icon_pending.swap(true, Ordering::AcqRel) {
            return false;
        }
        self.post(0x424, 0);
        true
    }

    pub fn acknowledge_icon_bar(&self) {
        self.icon_pending.store(false, Ordering::Release);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ee_base::ts::{Scheduler, EE_TS_OK};

    #[test]
    fn reset_follows_the_panel_and_never_keeps_it_alive() {
        let ui = UiRegistration::default();
        let old = Arc::new(PanelReset::default());
        let current = Arc::new(PanelReset::default());
        ui.register_panel(&old);
        ui.reset_panel();
        assert!(old.pending());
        old.set(false);
        ui.register_panel(&current);
        std::thread::scope(|s| s.spawn(|| ui.reset_panel()).join().unwrap());
        assert!(current.pending());
        assert!(!old.pending());
        drop(current);
        assert!(ui.group.read().unwrap().upgrade().is_none());
        ui.reset_panel();
    }

    #[test]
    fn posts_share_game_order_parameter_width_and_acknowledgement() {
        let scheduler = Scheduler::new();
        assert_eq!(scheduler.initialize(&PlatHost), EE_TS_OK);
        let thread = scheduler.current_arc(&PlatHost).unwrap();
        let game = Arc::new(UiPosts::new(Some(thread.clone())));
        let ui = UiRegistration::default();
        ui.register(&game);
        let sim = ui.current().unwrap();
        sim.saved_group(-1);
        thread.post(&PlatHost, 0x427, core::ptr::null_mut(), core::ptr::null_mut(), true);
        sim.background_media();
        assert!(sim.icon_bar_once());
        assert!(!game.icon_bar_once());
        sim.saved_group(7);
        for (id, arg) in [(0x435, usize::MAX), (0x427, 0), (0x403, 0), (0x424, 0), (0x435, 7)] {
            let (result, posted) = thread.receive(&PlatHost, &scheduler);
            assert_eq!(result, EE_TS_OK);
            let posted = posted.unwrap();
            assert_eq!((posted.message, posted.parameter1 as usize), (id, arg));
            assert!(posted.parameter2.is_null());
        }
        game.acknowledge_icon_bar();
        assert!(sim.icon_bar_once());
        assert_eq!(thread.receive(&PlatHost, &scheduler).1.unwrap().message, 0x424);
        scheduler.shutdown(&PlatHost);
    }

    #[test]
    fn replacing_a_ui_does_not_inherit_pending_posts_or_retain_it() {
        let ui = UiRegistration::default();
        let first = Arc::new(UiPosts::default());
        ui.register(&first);
        assert!(ui.current().unwrap().icon_bar_once());
        let second = Arc::new(UiPosts::default());
        ui.register(&second);
        ui.unregister(&first);
        assert!(ui.current().unwrap().icon_bar_once());
        assert!(!second.icon_bar_once());
        drop(second);
        assert!(ui.current().is_none());
        ui.register(&first);
        ui.unregister(&first);
        assert!(ui.current().is_none());
    }
}

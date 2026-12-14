//! Non-owning access to the UI's existing TS queue. A second staging queue would
//! reorder selection changes relative to game posts and the queue-done barrier.
use ee_base::ts::{EeTsThread, PlatHost};
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::{Arc, RwLock, Weak};

/// The game owns each UI endpoint. In-flight reads can finish, but teardown
/// must not detach a replacement registered during a callback.
#[derive(Default)]
pub struct UiRegistration<T = UiPosts>(RwLock<Weak<T>>);

impl<T> std::fmt::Debug for UiRegistration<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("UiRegistration").field(&self.0).finish()
    }
}

impl<T> UiRegistration<T> {
    pub fn register(&self, owner: &Arc<T>) {
        *self.0.write().unwrap_or_else(|e| e.into_inner()) = Arc::downgrade(owner);
    }

    pub fn unregister(&self, owner: &Arc<T>) {
        let mut current = self.0.write().unwrap_or_else(|e| e.into_inner());
        if current.ptr_eq(&Arc::downgrade(owner)) {
            *current = Weak::new();
        }
    }

    /// Release the registration lock before using the endpoint.
    pub fn current(&self) -> Option<Arc<T>> {
        self.0.read().unwrap_or_else(|e| e.into_inner()).upgrade()
    }
}

/// The UI manager and the scenario editor's Units tab have different lifetimes.
/// Read their actual flags even when the arena is already borrowed.
#[derive(Debug, Default)]
pub struct EditorRegistration {
    pub mode: UiRegistration<AtomicBool>,
    pub hover: UiRegistration<AtomicI32>,
}

impl EditorRegistration {
    pub fn in_editor(&self) -> bool {
        self.mode.current().is_some_and(|active| active.load(Ordering::Acquire))
    }
    pub fn unit_under_mouse(&self) -> i32 {
        self.hover.current().map_or(-1, |id| id.load(Ordering::Acquire))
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
    fn editor_reads_live_owners_and_ignores_stale_teardown() {
        let editor = EditorRegistration::default();
        assert!(!editor.in_editor());
        assert_eq!(editor.unit_under_mouse(), -1);
        let mode = Arc::new(AtomicBool::new(false));
        let first = Arc::new(AtomicI32::new(-1));
        editor.mode.register(&mode);
        editor.hover.register(&first);
        mode.store(true, Ordering::Release);
        first.store(73, Ordering::Release);
        assert!(editor.in_editor());
        assert_eq!(editor.unit_under_mouse(), 73);
        let next = Arc::new(AtomicI32::new(0));
        editor.hover.register(&next);
        editor.hover.unregister(&first);
        assert_eq!(editor.unit_under_mouse(), 0);
        editor.hover.unregister(&next);
        assert_eq!(editor.unit_under_mouse(), -1);
        assert!(editor.in_editor());
        drop(mode);
        assert!(!editor.in_editor());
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

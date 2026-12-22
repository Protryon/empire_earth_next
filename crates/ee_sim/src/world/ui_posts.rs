//! Non-owning access to the UI's existing TS queue. A second staging queue would
//! reorder selection changes relative to game posts and the queue-done barrier.
use ee_base::ts::MessageThread;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::{Arc, Mutex, RwLock, Weak};

/// A chat log line (`EEChatLogEntry`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ChatLogEntry {
    pub colour: [f32; 3],
    /// The sender (empty: a game message).
    pub name: Vec<u8>,
    pub text: Vec<u8>,
    /// The line's kind (2: not logged; the caller filters).
    pub kind: u32,
    pub time: u32,
}

/// The chat log's display time (`gWorldTable.GetLongValue(kWorldChatLogDisplayTime)`).
pub fn chat_time(data: &ee_data::tables::SimulationData) -> u32 {
    data.entry(ee_data::world_constants::EEWorldConstant::kWorldChatLogDisplayTime as u32).mLongValue as u32
}

/// Borrow the producer's bytes only until a live queue is available.
pub struct ChatMessage<'a> {
    pub colour: [f32; 3],
    pub name: &'a [u8],
    pub text: &'a [u8],
    pub time: u32,
    pub kind: u32,
}

impl<'a> ChatMessage<'a> {
    pub fn announcement(display_ms: u32, colour: [f32; 3], name: &'a [u8], text: &'a [u8]) -> Self {
        Self { colour, name, text, time: display_ms.wrapping_mul(2), kind: 0 }
    }

    pub fn insurance(colour: [f32; 3], text: &'a [u8]) -> Self {
        Self { colour, name: b"", text, time: 5000, kind: 2 }
    }
}

impl From<ChatMessage<'_>> for ChatLogEntry {
    /// UI messages originally copy C strings, including their first-NUL cutoff.
    fn from(line: ChatMessage<'_>) -> Self {
        let bytes = |v: &[u8]| ee_base::ustring::until_nul(v).to_vec();
        Self { colour: line.colour, name: bytes(line.name), text: bytes(line.text), time: line.time, kind: line.kind }
    }
}

/// The UI queue and chat producers exchange only nonzero keys. Retain the
/// payload until dispatch consumes it, even across a UI replacement.
#[derive(Debug, Default)]
struct PendingChat {
    display_ms: u32,
    last: usize,
    entries: std::collections::BTreeMap<usize, ChatLogEntry>,
}

impl PendingChat {
    fn insert(&mut self, line: ChatLogEntry) -> usize {
        self.last = self.last.checked_add(1).expect("chat entry IDs");
        self.entries.insert(self.last, line);
        self.last
    }
}

/// Only the game retains the endpoint for the lifetime of a UI. A post may
/// complete during teardown, but must not enter the replacement UI's queue.
#[derive(Debug, Default)]
pub struct UiRegistration {
    target: UiTarget,
    pending: Mutex<PendingChat>,
    group: RwLock<Weak<PanelReset>>,
    /// TEST ONLY: the simulation driver answers the scenario dialogs, so none is shown.
    pub dialogs_answered: AtomicBool,
}

/// A delayed post follows the originating UI registration across replacements.
/// It retains neither the current UI nor any simulation records.
#[derive(Debug, Clone, Default)]
pub struct UiTarget(Arc<Endpoint<UiPosts>>);

impl UiTarget {
    pub(crate) fn current(&self) -> Option<Arc<UiPosts>> {
        self.0.current()
    }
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

/// The icon bar post (0x424) may run only after the unit edit releases the world.
/// Resolve the current UI on delivery. Reentry can replace it before the
/// post, and even a disconnected edit must pause at the same point.
#[derive(Debug)]
pub struct IconRefresh(UiTarget);

impl IconRefresh {
    pub(crate) fn deliver(self) {
        if let Some(ui) = self.0.current() {
            ui.icon_bar_once();
        }
    }
}

impl UiRegistration {
    /// Chat can arrive while the game holds a World borrow. Keep the one
    /// display setting alongside the UI queue, including on database unload.
    pub(super) fn set_chat_time(&self, display_ms: u32) {
        self.pending.lock().unwrap().display_ms = display_ms;
    }

    pub fn chat_time(&self) -> u32 {
        self.pending.lock().unwrap().display_ms
    }

    pub(crate) fn target(&self) -> UiTarget {
        self.target.clone()
    }

    pub(crate) fn icon_refresh(&self) -> IconRefresh {
        IconRefresh(self.target.clone())
    }

    pub fn register_panel(&self, reset: &Arc<PanelReset>) {
        *self.group.write().unwrap_or_else(|e| e.into_inner()) = Arc::downgrade(reset);
    }

    pub fn reset_panel(&self) {
        if let Some(flag) = self.group.read().unwrap_or_else(|e| e.into_inner()).upgrade() {
            flag.set(true);
        }
    }

    /// Consume this delivery once. The pending lock is never held while
    /// showing the line, appending it to the saved log or calling the UI.
    pub fn take_chat(&self, key: usize) -> Option<ChatLogEntry> {
        self.pending.lock().unwrap().entries.remove(&key)
    }

    pub fn post_chat(&self, message: ChatMessage<'_>) {
        let Some(ui) = self.current().filter(|ui| ui.thread.is_some()) else { return };
        let line = ChatLogEntry::from(message);
        let key = self.pending.lock().unwrap().insert(line);
        // Release all payload and registration locks before taking the queue lock.
        ui.post(0x418, key);
    }

    pub fn register(&self, posts: &Arc<UiPosts>) {
        self.target.0.register(posts);
    }

    pub fn unregister(&self, posts: &Arc<UiPosts>) {
        self.target.0.unregister(posts);
    }

    /// Release the registration lock before acquiring either TS queue lock.
    pub fn current(&self) -> Option<Arc<UiPosts>> {
        self.target.current()
    }
}
#[derive(Default)]
pub struct Endpoint<T>(RwLock<Weak<T>>);

impl<T> std::fmt::Debug for Endpoint<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("Endpoint").field(&self.0).finish()
    }
}

impl<T> Endpoint<T> {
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
    pub mode: Endpoint<AtomicBool>,
    pub hover: Endpoint<AtomicI32>,
    /// The trigger tab is filling its controls from the open entry, not writing them back into it.
    pub showing_trigger: AtomicBool,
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
    thread: Option<Arc<MessageThread>>,
    icon_pending: AtomicBool,
}

impl UiPosts {
    pub fn new(thread: Option<Arc<MessageThread>>) -> Self {
        Self { thread, icon_pending: AtomicBool::new(false) }
    }

    fn post(&self, message: u32, arg: usize) {
        if let Some(thread) = &self.thread {
            thread.post(message, arg, 0, true);
        }
    }

    /// JIT manufacturing and player changes post group refreshes in queue order.
    pub fn refresh_group(&self) {
        self.post(0x416, 0);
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
    use ee_base::ts::Scheduler;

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
        let thread = scheduler.register_current();
        let game = Arc::new(UiPosts::new(Some(thread.clone())));
        let ui = UiRegistration::default();
        ui.register(&game);
        let sim = ui.current().unwrap();
        sim.saved_group(-1);
        thread.post(0x427, 0, 0, true);
        sim.refresh_group();
        sim.refresh_group();
        sim.background_media();
        assert!(sim.icon_bar_once());
        assert!(!game.icon_bar_once());
        sim.saved_group(7);
        for (id, arg) in [(0x435, usize::MAX), (0x427, 0), (0x416, 0), (0x416, 0), (0x403, 0), (0x424, 0), (0x435, 7)] {
            let posted = thread.receive(&scheduler).unwrap();
            assert_eq!((posted.message, posted.first), (id, arg));
            assert_eq!(posted.second, 0);
        }
        game.acknowledge_icon_bar();
        assert!(sim.icon_bar_once());
        assert_eq!(thread.receive(&scheduler).unwrap().message, 0x424);
        scheduler.shutdown();
    }

    #[test]
    fn announcements_use_the_originating_session_even_after_another_world_is_loaded() {
        let session = |time| {
            let mut world = crate::World::new();
            let mut data = ee_data::tables::SimulationData::default();
            let row = ee_data::world_constants::EEWorldConstant::kWorldChatLogDisplayTime as usize;
            data.world_entries.resize(row + 1, Default::default());
            data.world_entries[row].mLongValue = time;
            world.install_data(Arc::new(data));
            world.shared.clone()
        };
        let old = session(4_000);
        let new = session(9_000);
        assert_eq!(ChatMessage::announcement(old.ui.chat_time(), [1.0; 3], b"A", b"won").time, 8_000);
        assert_eq!(ChatMessage::announcement(new.ui.chat_time(), [1.0; 3], b"B", b"lost").time, 18_000);
    }

    #[test]
    fn chat_settings_follow_table_replacement_and_unload_without_retaining_the_tables() {
        let mut world = crate::World::new();
        let shared = world.shared.clone();
        let mut data = ee_data::tables::SimulationData::default();
        let row = ee_data::world_constants::EEWorldConstant::kWorldChatLogDisplayTime as usize;
        data.world_entries.resize(row + 1, Default::default());
        data.world_entries[row].mLongValue = 900;
        world.install_data(Arc::new(data));
        world.clear();
        assert_eq!(shared.ui.chat_time(), 900);
        let line = ChatMessage::announcement(shared.ui.chat_time(), [1.; 3], b"A", b"notice");
        world.install_data(Default::default());
        assert_eq!(line.time, 1800);
        assert_eq!(shared.ui.chat_time(), 0);
    }

    #[test]
    fn posted_chat_is_owned_until_dispatch_and_not_allocated_without_a_thread() {
        let ui = UiRegistration::default();
        ui.post_chat(ChatMessage::insurance([1.0; 3], b"unregistered"));
        let inactive = Arc::new(UiPosts::default());
        ui.register(&inactive);
        ui.post_chat(ChatMessage::insurance([1.0; 3], b"no thread"));
        assert!(ui.pending.lock().unwrap().entries.is_empty());

        let scheduler = Scheduler::new();
        let thread = scheduler.register_current();
        let game = Arc::new(UiPosts::new(Some(thread.clone())));
        ui.register(&game);
        let colour = [0.1, 0.2, 0.3];
        std::thread::scope(|scope| {
            scope.spawn(|| {
                ui.post_chat(ChatMessage { colour, name: b"Ann\0skip", text: b"adapted\0skip", time: 12000, kind: 0 });
                ui.post_chat(ChatMessage::insurance(colour, b"insurance"));
            });
        });
        // A replacement endpoint must neither discard the old queue's
        // payload nor allow an already consumed key to be replayed.
        let replacement = Arc::new(UiPosts::default());
        ui.register(&replacement);
        assert!(ui.take_chat(0).is_none());
        for expected in [
            ChatLogEntry { colour, name: b"Ann".to_vec(), text: b"adapted".to_vec(), time: 12000, kind: 0 },
            ChatLogEntry { colour, name: Vec::new(), text: b"insurance".to_vec(), time: 5000, kind: 2 },
        ] {
            let post = thread.receive(&scheduler).unwrap();
            assert_eq!(post.message, 0x418);
            assert_eq!(post.second, 0);
            let key = post.first;
            assert_ne!(key, 0);
            assert_eq!(ui.take_chat(key), Some(expected));
            assert!(ui.take_chat(key).is_none());
        }
        assert!(ui.pending.lock().unwrap().entries.is_empty());
        scheduler.shutdown();
    }

    #[test]
    fn pending_posts_follow_replacement_without_keeping_the_session_alive() {
        let world = crate::World::new();
        let session = Arc::downgrade(&world.shared);
        let target = world.shared.ui.target();
        assert!(target.current().is_none());
        let first = Arc::new(UiPosts::default());
        let second = Arc::new(UiPosts::default());
        world.shared.ui.register(&first);
        assert!(Arc::ptr_eq(&target.current().unwrap(), &first));
        world.shared.ui.register(&second);
        world.shared.ui.unregister(&first);
        drop(world);
        assert!(session.upgrade().is_none());
        assert!(Arc::ptr_eq(&target.current().unwrap(), &second));
        drop(second);
        assert!(target.current().is_none());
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

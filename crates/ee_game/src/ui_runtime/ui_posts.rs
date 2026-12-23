//! Non-owning access to the UI's TS queue, for the game's threads and for what the
//! simulation posts (`Output::Ui`).
use crate::menu::chat_log::ChatLog;
use crate::ui_runtime::window_events::WindowState;
use ee_base::ts::MessageThread;
use ee_sim::world::ui_posts::UiPost;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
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
fn chat_time(data: &ee_data::tables::SimulationData) -> u32 {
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
    target: RwLock<Weak<UiPosts>>,
    pending: Mutex<PendingChat>,
    /// The lines shown last, saved with the game.
    pub(crate) chat_log: Mutex<ChatLog>,
    group: RwLock<Weak<PanelReset>>,
    /// The percentage of the running load that was told last.
    load_percent: AtomicU32,
    /// The volumes from before the game window was minimised.
    pub(crate) window: WindowState,
    /// TEST ONLY: the simulation driver answers the scenario dialogs, so none is shown.
    pub dialogs_answered: AtomicBool,
    /// The trigger tab is filling its controls from the open entry, not writing them back into it.
    pub showing_trigger: AtomicBool,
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
    /// `fraction` of a load done: the percentage, cut to a whole number, and whether the other players are told (at a
    /// new step of 20 percent).
    pub(crate) fn load_progress(&self, fraction: f32) -> (u32, bool) {
        let percent = (fraction.clamp(0.0, 1.0) * 100.0) as u32;
        let last = self.load_percent.swap(percent, Ordering::Relaxed);
        (percent, last / 20 < percent / 20)
    }

    /// Chat can arrive while the game holds a World borrow, so the one display
    /// setting stays beside the UI queue. The game sets it with the database.
    pub(crate) fn set_chat_time(&self, data: &ee_data::tables::SimulationData) {
        self.pending.lock().unwrap().display_ms = chat_time(data);
    }

    pub fn chat_time(&self) -> u32 {
        self.pending.lock().unwrap().display_ms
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
        *self.target.write().unwrap_or_else(|e| e.into_inner()) = Arc::downgrade(posts);
    }

    pub fn unregister(&self, posts: &Arc<UiPosts>) {
        let mut current = self.target.write().unwrap_or_else(|e| e.into_inner());
        if current.ptr_eq(&Arc::downgrade(posts)) {
            *current = Weak::new();
        }
    }

    /// Release the registration lock before acquiring either TS queue lock.
    pub fn current(&self) -> Option<Arc<UiPosts>> {
        self.target.read().unwrap_or_else(|e| e.into_inner()).upgrade()
    }

    /// What the simulation asked of the UI, after the edit that asked.
    pub(crate) fn deliver(&self, post: UiPost) {
        if let UiPost::ResetPanel = post {
            return self.reset_panel();
        }
        let Some(ui) = self.current() else { return };
        match post {
            UiPost::IconBar => {
                ui.icon_bar_once();
            }
            UiPost::RefreshGroup => ui.refresh_group(),
            UiPost::SavedGroup(group) => ui.saved_group(group),
            UiPost::BackgroundMedia => ui.background_media(),
            UiPost::ResetPanel => {}
        }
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
        ui.deliver(UiPost::SavedGroup(-1));
        thread.post(0x427, 0, 0, true);
        ui.deliver(UiPost::RefreshGroup);
        ui.deliver(UiPost::RefreshGroup);
        ui.deliver(UiPost::BackgroundMedia);
        ui.deliver(UiPost::IconBar);
        assert!(!game.icon_bar_once());
        ui.deliver(UiPost::SavedGroup(7));
        for (id, arg) in [(0x435, usize::MAX), (0x427, 0), (0x416, 0), (0x416, 0), (0x403, 0), (0x424, 0), (0x435, 7)] {
            let posted = thread.receive(&scheduler).unwrap();
            assert_eq!((posted.message, posted.first), (id, arg));
            assert_eq!(posted.second, 0);
        }
        game.acknowledge_icon_bar();
        ui.deliver(UiPost::IconBar);
        assert_eq!(thread.receive(&scheduler).unwrap().message, 0x424);
        scheduler.shutdown();
    }

    #[test]
    fn an_announcement_shows_for_twice_the_database_s_time() {
        let row = ee_data::world_constants::EEWorldConstant::kWorldChatLogDisplayTime as usize;
        let mut data = ee_data::tables::SimulationData::default();
        data.world_entries.resize(row + 1, Default::default());
        data.world_entries[row].mLongValue = 900;
        let ui = UiRegistration::default();
        ui.set_chat_time(&data);
        assert_eq!(ChatMessage::announcement(ui.chat_time(), [1.; 3], b"A", b"notice").time, 1800);
        ui.set_chat_time(&Default::default());
        assert_eq!(ui.chat_time(), 0);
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

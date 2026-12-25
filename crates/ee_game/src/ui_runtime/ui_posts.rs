//! The UI thread's queue of signals and non-owning access to it, for the game's threads and for what the
//! simulation posts (`Output::Ui`).
use crate::menu::chat_log::ChatLog;
use crate::ui_runtime::ui_objects::UiSignal;
use crate::ui_runtime::window_events::WindowState;
use ee_sim::world::ui_posts::UiPost;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, RwLock, Weak};
use std::time::Duration;

/// What a chat line is. Its number is saved with the log.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ChatKind {
    /// A player's words or a message of the game.
    #[default]
    Said,
    /// A scenario's text or dialogue.
    Scenario,
    /// Shown, but not logged.
    Passing,
    /// Another number in a saved log. It is saved again as it was.
    Other(u32),
}

impl ChatKind {
    pub const fn from_number(number: u32) -> Self {
        match number {
            0 => Self::Said,
            1 => Self::Scenario,
            2 => Self::Passing,
            _ => Self::Other(number),
        }
    }

    pub const fn number(self) -> u32 {
        match self {
            Self::Said => 0,
            Self::Scenario => 1,
            Self::Passing => 2,
            Self::Other(number) => number,
        }
    }
}

/// A chat log line (`EEChatLogEntry`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ChatLogEntry {
    pub colour: [f32; 3],
    /// The sender (empty: a game message).
    pub name: Vec<u8>,
    pub text: Vec<u8>,
    pub kind: ChatKind,
    pub time: u32,
}

/// The chat log's display time (`gWorldTable.GetLongValue(kWorldChatLogDisplayTime)`).
fn chat_time(data: &ee_data::tables::SimulationData) -> u32 {
    data.entry(ee_data::world_constants::EEWorldConstant::kWorldChatLogDisplayTime as u32).long_value as u32
}

/// Borrow the producer's bytes only until a live queue is available.
pub struct ChatMessage<'a> {
    pub colour: [f32; 3],
    pub name: &'a [u8],
    pub text: &'a [u8],
    pub time: u32,
    pub kind: ChatKind,
}

impl<'a> ChatMessage<'a> {
    pub fn announcement(display_ms: u32, colour: [f32; 3], name: &'a [u8], text: &'a [u8]) -> Self {
        Self { colour, name, text, time: display_ms.wrapping_mul(2), kind: ChatKind::Said }
    }

    pub fn insurance(colour: [f32; 3], text: &'a [u8]) -> Self {
        Self { colour, name: b"", text, time: 5000, kind: ChatKind::Passing }
    }
}

impl From<ChatMessage<'_>> for ChatLogEntry {
    /// UI messages originally copy C strings, including their first-NUL cutoff.
    fn from(line: ChatMessage<'_>) -> Self {
        let bytes = |v: &[u8]| ee_base::ustring::until_nul(v).to_vec();
        Self { colour: line.colour, name: bytes(line.name), text: bytes(line.text), time: line.time, kind: line.kind }
    }
}

/// Only the game retains the endpoint for the lifetime of a UI. A post may
/// complete during teardown, but must not enter the replacement UI's queue.
#[derive(Debug, Default)]
pub struct UiRegistration {
    target: RwLock<Weak<UiPosts>>,
    /// How long a chat line shows, in milliseconds.
    chat_ms: AtomicU32,
    /// The lines shown last, saved with the game.
    pub(crate) chat_log: Mutex<ChatLog>,
    group: RwLock<Weak<PanelReset>>,
    /// The percentage of the running load that was told last.
    load_percent: AtomicU32,
    /// The graphics thread has begun a frame since the forms last did their work of a frame.
    frame_begun: AtomicBool,
    /// The current form gets the input though no device has news.
    input_requested: AtomicBool,
    /// The HUD is in its cinematic mode: the world is drawn behind the panels too.
    cinematic: AtomicBool,
    /// The grab scrolls of the main game form and of the scenario editor.
    pub(crate) grabs: crate::input::camera::CameraGrabs,
    /// What blinks on the HUD, saved with the game.
    pub(crate) blinking: Blinking,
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

/// The information text and the civilization builder's button blink until the player answers them.
#[derive(Debug, Default)]
pub(crate) struct Blinking {
    info: AtomicBool,
    button: AtomicBool,
}

impl Blinking {
    /// Whether the information blinks, and whether the button does.
    pub(crate) fn get(&self) -> (bool, bool) {
        (self.info.load(Ordering::Relaxed), self.button.load(Ordering::Relaxed))
    }

    pub(crate) fn set_info(&self, blinking: bool) {
        self.info.store(blinking, Ordering::Relaxed);
    }

    pub(crate) fn set_button(&self, blinking: bool) {
        self.button.store(blinking, Ordering::Relaxed);
    }

    pub(crate) fn set(&self, info: bool, button: bool) {
        self.info.store(info, Ordering::Relaxed);
        self.button.store(button, Ordering::Relaxed);
    }
}

impl UiRegistration {
    pub(crate) fn frame_begins(&self) {
        self.frame_begun.store(true, Ordering::Release);
    }

    /// Whether a frame has begun since the last call.
    pub(crate) fn take_frame(&self) -> bool {
        self.frame_begun.swap(false, Ordering::Acquire)
    }

    pub(crate) fn request_input(&self) {
        self.input_requested.store(true, Ordering::Release);
    }

    pub(crate) fn input_requested(&self) -> bool {
        self.input_requested.load(Ordering::Acquire)
    }

    /// The current form has had the input.
    pub(crate) fn input_done(&self) {
        self.input_requested.store(false, Ordering::Release);
    }

    pub(crate) fn set_cinematic_mode(&self, on: bool) {
        self.cinematic.store(on, Ordering::Relaxed);
    }

    pub(crate) fn in_cinematic_mode(&self) -> bool {
        self.cinematic.load(Ordering::Relaxed)
    }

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
        self.chat_ms.store(chat_time(data), Ordering::Relaxed);
    }

    pub fn chat_time(&self) -> u32 {
        self.chat_ms.load(Ordering::Relaxed)
    }

    pub fn register_panel(&self, reset: &Arc<PanelReset>) {
        *self.group.write().unwrap_or_else(|e| e.into_inner()) = Arc::downgrade(reset);
    }

    pub fn reset_panel(&self) {
        if let Some(flag) = self.group.read().unwrap_or_else(|e| e.into_inner()).upgrade() {
            flag.set(true);
        }
    }

    pub fn post_chat(&self, message: ChatMessage<'_>) {
        if let Some(ui) = self.current() {
            ui.post(UiSignal::Chat(message.into()));
        }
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

    /// The registration is unlocked again before the queue is locked.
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
            UiPost::ResetPanel => {}
        }
    }
}

/// The signals to one UI's thread, in the order they were posted.
pub struct UiPosts {
    /// None once the UI is gone: a later signal drops at once.
    queue: Mutex<Option<VecDeque<UiSignal>>>,
    /// signalled by every post
    arrived: Condvar,
    icon_pending: AtomicBool,
}

impl Default for UiPosts {
    fn default() -> Self {
        Self {
            queue: Mutex::new(Some(VecDeque::new())),
            arrived: Condvar::default(),
            icon_pending: AtomicBool::default(),
        }
    }
}

impl UiPosts {
    fn queue(&self) -> MutexGuard<'_, Option<VecDeque<UiSignal>>> {
        self.queue.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn post(&self, signal: UiSignal) {
        let mut queue = self.queue();
        if let Some(waiting) = queue.as_mut() {
            waiting.push_back(signal);
        } else {
            // the signal drops without the lock: it may own an action, or a save
            drop(queue);
            return;
        }
        drop(queue);
        self.arrived.notify_all();
    }

    /// The UI is gone: what waits for it drops, and whatever is posted later.
    pub(crate) fn close(&self) {
        let waiting = self.queue().take();
        drop(waiting);
    }

    /// Waits until a signal is there for [`next`](Self::next), at most for `limit`.
    pub(crate) fn wait(&self, limit: Duration) {
        let waited = self
            .arrived
            .wait_timeout_while(self.queue(), limit, |queue| queue.as_ref().is_some_and(VecDeque::is_empty));
        drop(waited.unwrap_or_else(PoisonError::into_inner));
    }

    /// The oldest signal, for the UI's thread.
    pub(crate) fn next(&self) -> Option<UiSignal> {
        self.queue().as_mut()?.pop_front()
    }

    /// JIT manufacturing and player changes post group refreshes in queue order.
    pub fn refresh_group(&self) {
        self.post(UiSignal::RefreshGroup);
    }

    pub fn saved_group(&self, group: i64) {
        self.post(UiSignal::SavedGroup(group));
    }

    /// The game and all simulation producers compete for one outstanding refresh.
    pub fn icon_bar_once(&self) -> bool {
        if self.icon_pending.swap(true, Ordering::AcqRel) {
            return false;
        }
        self.post(UiSignal::IconBar);
        true
    }

    pub fn acknowledge_icon_bar(&self) {
        self.icon_pending.store(false, Ordering::Release);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_request_for_input_lasts_until_the_form_had_it() {
        let ui = UiRegistration::default();
        assert!(!ui.input_requested());
        ui.request_input();
        assert!(ui.input_requested() && ui.input_requested());
        ui.input_done();
        assert!(!ui.input_requested());
    }

    #[test]
    fn frames_begun_while_the_ui_was_busy_are_one() {
        let ui = UiRegistration::default();
        assert!(!ui.take_frame());
        ui.frame_begins();
        ui.frame_begins();
        assert!(ui.take_frame());
        assert!(!ui.take_frame());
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
    fn a_wait_ends_with_a_post() {
        let posts = UiPosts::default();
        posts.refresh_group();
        posts.wait(Duration::MAX); // at once: the signal is there
        assert!(posts.next().is_some());
        posts.wait(Duration::from_millis(1));
        assert!(posts.next().is_none());
        std::thread::scope(|scope| {
            let waiter = scope.spawn(|| {
                posts.wait(Duration::MAX);
                posts.next()
            });
            posts.refresh_group();
            assert!(waiter.join().unwrap().is_some());
        });
    }

    #[test]
    fn a_ui_that_is_gone_keeps_no_signal() {
        use crate::editor::editor_actions::{PaintRef, SePaintKind};
        use crate::gamecpp::game_actions_cpp_host::GameAction;
        use crate::menu::dialog::request::{Answer, PendingSave};
        // an action's paint is held by the action, so it shows when the action is gone
        let paint = PaintRef::new(SePaintKind::Bulldozer);
        let answer = || UiSignal::Answer(Answer::Save(PendingSave::Action(GameAction::paint(&paint))));
        let posts = UiPosts::default();
        posts.post(answer());
        assert_eq!(paint.holders(), 2);
        posts.close();
        assert_eq!(paint.holders(), 1);
        posts.post(answer());
        assert_eq!(paint.holders(), 1);
        assert!(posts.next().is_none());
        posts.wait(Duration::MAX); // at once: nothing will come
    }

    #[test]
    fn posts_share_game_order_and_acknowledgement() {
        let game = Arc::new(UiPosts::default());
        let ui = UiRegistration::default();
        ui.register(&game);
        ui.deliver(UiPost::SavedGroup(-1));
        game.post(UiSignal::PauseInformation(false));
        ui.deliver(UiPost::RefreshGroup);
        ui.deliver(UiPost::RefreshGroup);
        ui.deliver(UiPost::IconBar);
        assert!(!game.icon_bar_once());
        ui.deliver(UiPost::SavedGroup(7));
        assert!(matches!(game.next(), Some(UiSignal::SavedGroup(-1))));
        assert!(matches!(game.next(), Some(UiSignal::PauseInformation(false))));
        assert!(matches!(game.next(), Some(UiSignal::RefreshGroup)));
        assert!(matches!(game.next(), Some(UiSignal::RefreshGroup)));
        assert!(matches!(game.next(), Some(UiSignal::IconBar)));
        assert!(matches!(game.next(), Some(UiSignal::SavedGroup(7))));
        assert!(game.next().is_none());
        game.acknowledge_icon_bar();
        ui.deliver(UiPost::IconBar);
        assert!(matches!(game.next(), Some(UiSignal::IconBar)));
    }

    #[test]
    fn an_announcement_shows_for_twice_the_database_s_time() {
        let row = ee_data::world_constants::EEWorldConstant::kWorldChatLogDisplayTime as usize;
        let mut data = ee_data::tables::SimulationData::default();
        data.world_entries.resize(row + 1, Default::default());
        data.world_entries[row].long_value = 900;
        let ui = UiRegistration::default();
        ui.set_chat_time(&data);
        assert_eq!(ChatMessage::announcement(ui.chat_time(), [1.; 3], b"A", b"notice").time, 1800);
        ui.set_chat_time(&Default::default());
        assert_eq!(ui.chat_time(), 0);
    }

    #[test]
    fn a_chat_line_goes_to_the_ui_it_was_posted_to() {
        let ui = UiRegistration::default();
        ui.post_chat(ChatMessage::insurance([1.0; 3], b"unregistered"));
        let game = Arc::new(UiPosts::default());
        ui.register(&game);
        let colour = [0.1, 0.2, 0.3];
        std::thread::scope(|scope| {
            scope.spawn(|| {
                ui.post_chat(ChatMessage {
                    colour,
                    name: b"Ann\0skip",
                    text: b"adapted\0skip",
                    time: 12000,
                    kind: ChatKind::Said,
                });
                ui.post_chat(ChatMessage::insurance(colour, b"insurance"));
            });
        });
        // A replacement neither takes nor discards what waits for the UI before it.
        let replacement = Arc::new(UiPosts::default());
        ui.register(&replacement);
        for expected in [
            ChatLogEntry {
                colour,
                name: b"Ann".to_vec(),
                text: b"adapted".to_vec(),
                time: 12000,
                kind: ChatKind::Said,
            },
            ChatLogEntry { colour, name: Vec::new(), text: b"insurance".to_vec(), time: 5000, kind: ChatKind::Passing },
        ] {
            assert!(matches!(game.next(), Some(UiSignal::Chat(line)) if line == expected));
        }
        assert!(game.next().is_none() && replacement.next().is_none());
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

//! The UI manager and the UI thread. The shared record stays alive while a
//! producer is posting, even if the game unregisters it at the same time.
//! Hosts name the manager by its key.

#![allow(non_snake_case)]

use super::ui_posts::UiPosts;
use super::world_form::FormKey;
use crate::menu::dialog::request::Answer;
use ee_base::ts::{Event, MessageThread};
use ee_data::keys::KeyIssuer;
use ee_sim::scenario::elements::EESMDialogMessage;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicU8, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, RwLock};

ee_data::issued_keys! {
    /// A game UI manager. A later manager never answers to the key of an earlier one.
    pub ManagerKey = UiManager;
}

/// `EEUIManager`'s own members (ee/EEUIManager.h), in the class's order (the original's +0x12c..+0x13d).
#[repr(C)]
pub struct EeScreensUiManagerFields {
    /// Main game form key initialized from database ID 11.
    mMainGameForm: AtomicUsize,
    /// Editor key, cleared when the editor is destroyed.
    mScenarioEditorForm: AtomicUsize,
    pub mU134: u32,
    pub mU138: u32,
    _reserved_editor: u8,
    mB13D: AtomicBool,
    /// Set by StartScenarioEditor, cleared by the main menu. The World has a copy (`World::editor`).
    mInScenarioEditor: AtomicBool,
    pub(crate) owner: &'static crate::sim_world::WorldCell,
    /// Session that owns this manager's editor flag and the HUD opened during construction.
    pub(crate) session: Arc<ee_sim::world::game_hooks::SharedWorld>,
    /// Set from the end of construction to the start of teardown.
    ready: AtomicBool,
    key: ManagerKey,
}

impl EeScreensUiManagerFields {
    pub(crate) fn key(&self) -> ManagerKey {
        self.key
    }

    pub(crate) fn set_ready(&self) {
        self.ready.store(true, Ordering::Release);
    }

    pub(crate) fn set_in_editor(&self, active: bool, sim_world: &mut ee_sim::World) {
        self.mInScenarioEditor.store(active, Ordering::Release);
        sim_world.editor.active = active;
    }

    pub(crate) fn editor_form(&self) -> Option<FormKey> {
        FormKey::from_word(self.mScenarioEditorForm.load(Ordering::Acquire))
    }

    pub(crate) fn set_editor_form(&self, form: Option<FormKey>) {
        self.mScenarioEditorForm.store(FormKey::word(form), Ordering::Release);
    }

    pub(crate) fn reset_b13d(&self) {
        self.mB13D.store(false, Ordering::Release);
    }
}

/// Keep the original two pointer slots, seed, player and four flag bytes.
/// The scheduler owns the platform thread handles. The UI owns its event.
#[repr(C)]
pub struct EeScreensUserInterfaceFields {
    pub(crate) mThread: Option<Arc<MessageThread>>,
    pub(crate) mMessageQueueDone: Option<Box<Event>>,
    mRandomSeed: AtomicU32,
    pub(crate) mLocalPlayer: AtomicI32,
    pub mB05C: bool,
    pub(crate) mIsUpdating: AtomicU8,
    // Retain the original byte offset of mIsQuitting. The actual icon flag now
    // lives with the queue endpoint shared by all producers.
    _reserved_icon: u8,
    pub(crate) mIsQuitting: AtomicBool,
    pub(crate) posts: Arc<UiPosts>,
    // The queue carries a scalar key. Abandoned replies drop with the UI.
    saved_games: Mutex<std::collections::VecDeque<ee_base::fs::spec::TempSpec>>,
    answers: Mutex<std::collections::BTreeMap<usize, Answer>>,
    dialogs: Mutex<std::collections::BTreeMap<usize, QueuedDialog>>,
    events: Mutex<std::collections::BTreeMap<usize, Arc<crate::ui_runtime::game_event::Record>>>,
    /// Script names are immutable for the lifetime of this UI and shared
    /// by its game setup, editor, and multiplayer screens.
    pub(crate) generators: ee_sim::rmap::object::GeneratorCatalog,
    /// Session whose interface was registered at construction. Commands
    /// already queued on this UI must never use a replacement session.
    pub(crate) session: Arc<ee_sim::world::game_hooks::SharedWorld>,
    pub(crate) owner: &'static crate::sim_world::WorldCell,
}

#[cfg(test)]
impl Default for EeScreensUserInterfaceFields {
    fn default() -> Self {
        let mut ui = construct(crate::sim_world::cell(), None, 0, Default::default(), Default::default());
        ui.mIsUpdating = 0.into();
        ui
    }
}

/// A queued message must never alias an entry on a replacement UI.
fn dialog_key() -> usize {
    use std::sync::atomic::AtomicUsize;
    static NEXT: AtomicUsize = AtomicUsize::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

/// The receiving HUD can outlive the simulation that published its dialog.
#[derive(Clone, Debug)]
pub(crate) struct QueuedDialog {
    pub message: Arc<EESMDialogMessage>,
    pub worker: std::sync::Weak<crate::physics::EePhysicsObject>,
}

impl EeScreensUserInterfaceFields {
    /// Own pending file specifications until consumed or this UI is destroyed.
    pub(crate) fn post_saved_game(&self, file: ee_base::fs::spec::TempSpec) {
        self.saved_games.lock().unwrap().push_back(file);
        UiSignal::LoadSavedGame.post_to(self);
    }

    pub(crate) fn take_saved_game(&self) -> Option<ee_base::fs::spec::TempSpec> {
        self.saved_games.lock().unwrap().pop_front()
    }

    fn queue_dialog(
        &self,
        dialog: EESMDialogMessage,
        worker: std::sync::Weak<crate::physics::EePhysicsObject>,
    ) -> usize {
        let key = dialog_key();
        let queued = QueuedDialog { message: Arc::new(dialog), worker };
        let old = self.dialogs.lock().unwrap().insert(key, queued);
        assert!(old.is_none());
        key
    }

    pub(crate) fn dialog(&self, key: usize) -> Option<Arc<EESMDialogMessage>> {
        self.dialogs.lock().unwrap().get(&key).map(|d| d.message.clone())
    }

    pub(crate) fn queued_dialog(&self, key: usize) -> Option<QueuedDialog> {
        self.dialogs.lock().unwrap().get(&key).cloned()
    }

    pub(crate) fn release_dialog(&self, key: usize) {
        self.dialogs.lock().unwrap().remove(&key);
    }

    /// Each post owns an independent reference until dispatch or UI shutdown.
    pub(crate) fn queue_event(&self, event: crate::ui_runtime::game_event::EventKey) -> Option<usize> {
        use std::sync::atomic::AtomicUsize;
        static NEXT: AtomicUsize = AtomicUsize::new(1);
        let event = crate::ui_runtime::game_event::lookup(event)?;
        let key = NEXT.fetch_add(1, Ordering::Relaxed);
        let old = self.events.lock().unwrap_or_else(|e| e.into_inner()).insert(key, event);
        assert!(old.is_none());
        Some(key)
    }

    pub(crate) fn take_event(&self, key: usize) -> Option<Arc<crate::ui_runtime::game_event::Record>> {
        self.events.lock().unwrap_or_else(|e| e.into_inner()).remove(&key)
    }

    pub(crate) fn queue_answer(&self, answer: Answer) -> usize {
        let key = dialog_key();
        let old = self.answers.lock().unwrap().insert(key, answer);
        assert!(old.is_none());
        key
    }

    pub(crate) fn has_answer(&self, key: usize) -> bool {
        self.answers.lock().unwrap().contains_key(&key)
    }

    pub(crate) fn take_answer(&self, key: usize) -> Option<Answer> {
        self.answers.lock().unwrap().remove(&key)
    }

    pub fn seed(&self) -> u32 {
        self.mRandomSeed.load(Ordering::Relaxed)
    }

    pub fn set_seed(&self, seed: u32) {
        self.mRandomSeed.store(seed, Ordering::Relaxed);
    }
}

static MANAGER: ManagerRegistry = ManagerRegistry::new();

/// The live game UI manager, and the keys of all there have been.
struct ManagerRegistry {
    live: UiRegistry<EeScreensUiManagerFields>,
    keys: Mutex<KeyIssuer<ManagerKey>>,
}

/// A producer retaining an owner may finish its operation after unregistration.
/// Neither callbacks nor the event destructor run under the registry lock.
pub(crate) struct UiRegistry<T = EeScreensUserInterfaceFields>(RwLock<Option<Arc<T>>>);

pub(crate) static UI: UiRegistry = UiRegistry(RwLock::new(None));

impl<T> UiRegistry<T> {
    pub(crate) fn register(&self, rec: T) -> Arc<T> {
        let owner = Arc::new(rec);
        let old = self.0.write().unwrap_or_else(|e| e.into_inner()).replace(owner.clone());
        drop(old);
        owner
    }

    pub(crate) fn forget(&self, rec: &T) {
        let old = self.0.write().unwrap_or_else(|e| e.into_inner()).take_if(|owner| std::ptr::eq(owner.as_ref(), rec));
        drop(old);
    }

    fn owner(&self) -> Option<Arc<T>> {
        self.0.read().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub(crate) fn matching(&self, rec: &T) -> Option<Arc<T>> {
        self.owner().filter(|owner| std::ptr::eq(owner.as_ref(), rec))
    }
}

/// The live manager's record (None before the manager is made and after it is destroyed).
pub(crate) fn manager() -> Option<Arc<EeScreensUiManagerFields>> {
    MANAGER.live.owner()
}

pub(crate) fn manager_for(key: ManagerKey) -> Option<Arc<EeScreensUiManagerFields>> {
    MANAGER.keyed(key)
}

/// The manager once its constructor has run, until its teardown starts.
pub(crate) fn ready_manager() -> Option<Arc<EeScreensUiManagerFields>> {
    manager().filter(|m| m.ready.load(Ordering::Acquire))
}

/// Take the ready manager for teardown. A second caller gets nothing.
#[cfg(not(test))]
pub(crate) fn retire_manager() -> Option<Arc<EeScreensUiManagerFields>> {
    manager().filter(|m| m.ready.swap(false, Ordering::AcqRel))
}

/// The render loop holds the frame lock. Release the stack lock before calling
/// into a form, since its copy handler may change the active screen.
pub(crate) fn copy_forms(sim_world: &mut ee_sim::World) {
    crate::frame::take_redraw();
    #[cfg(not(test))]
    for state in crate::ui_runtime::world_stack::visible_forms() {
        if state.registered() {
            state.dispatch(crate::ui_runtime::world_form::Slot::CopyData, sim_world);
        }
    }
}

/// Clone the owner under the registry lock. Never post or invoke callbacks under it.
pub(crate) fn ui() -> Option<Arc<EeScreensUserInterfaceFields>> {
    UI.owner()
}

/// Says in the game's log that `what`, which only the UI thread has, was used on another thread: that thread finds
/// it empty.
pub(crate) fn check_ui_thread(what: &str) {
    if let Some(thread) = ui().and_then(|ui| ui.mThread.clone()).filter(|thread| !thread.is_current()) {
        let current = std::thread::current();
        let line = wrong_thread(what, current.name(), thread.id());
        ee_base::error::debug_out_str(&line);
        eprintln!("{line}");
        debug_assert!(false, "{what} belongs to the UI thread");
    }
}

fn wrong_thread(what: &str, name: Option<&str>, ui: Option<std::thread::ThreadId>) -> String {
    let id = std::thread::current().id();
    format!("ERROR: {what} was used on thread {} ({id:?}), not on the UI thread ({ui:?})", name.unwrap_or("unnamed"))
}

/// Before game objects are initialized and after UI teardown there are
/// no map choices. Holding a catalog does not keep the UI thread alive.
pub(crate) fn map_generators() -> ee_sim::rmap::object::GeneratorCatalog {
    ui().map(|owner| owner.generators.clone()).unwrap_or_default()
}

mod signal;
pub(crate) use signal::UiSignal;

pub(crate) fn ui_set_load_progress(fraction: f32) {
    #[cfg(not(test))]
    if let Some(rec) = ui() {
        crate::ui_runtime::ui_objects_ffi::ee_screens_ui_set_load_progress(&rec, fraction);
    }
    #[cfg(test)]
    let _ = fraction;
}

/// Wait until the interface has handled every signal posted so far, up to `timeout_ms` -> whether it has.
pub(crate) fn wait_for_queue(timeout_ms: u32) -> bool {
    let Some(rec) = ui() else { return false };
    let Some(done) = &rec.mMessageQueueDone else { return false };
    done.reset();
    UiSignal::QueueDone.post_to(&rec);
    done.wait_timeout(timeout_ms)
}

pub(crate) fn ui_set_loading_text(id: i32) {
    UiSignal::LoadingText(id).post();
}

/// The HUD and chat log consume the same immutable copy. Any abandoned
/// messages drop with the queue when this UI shuts down.
#[cfg(not(test))]
pub(crate) fn post_dialog(owner: &crate::sim_world::WorldCell, dialog: EESMDialogMessage) -> Option<usize> {
    let ui = ui().filter(|ui| std::ptr::eq(ui.owner, owner))?;
    ui.mThread.as_ref()?;
    let worker = owner.try_physics().map(|physics| physics.downgrade()).unwrap_or_default();
    let key = ui.queue_dialog(dialog, worker);
    UiSignal::Dialog(key).post_to(&ui);
    Some(key)
}

pub(crate) fn ui_post_event(event: crate::ui_runtime::game_event::EventKey) -> i32 {
    #[cfg(not(test))]
    {
        let Some(ui) = ui().filter(|ui| ui.mThread.is_some()) else { return 0 };
        let Some(key) = ui.queue_event(event) else { return 0 };
        UiSignal::Event(key).post_to(&ui);
        0
    }
    #[cfg(test)]
    {
        let _ = event;
        0
    }
}

pub(crate) fn ui_post_start_loading() {
    #[cfg(not(test))]
    if let Some(rec) = ui() {
        UiSignal::StartLoading { in_editor: in_scenario_editor() }.post_to(&rec);
    }
}

pub(crate) fn ui_resume_graphics() {
    #[cfg(not(test))]
    crate::ui_runtime::ui_objects_ffi::ee_screens_ui_resume_graphics();
}

/// The world form registry owns the forms referenced by these keys.
pub(crate) fn main_game_form() -> Option<FormKey> {
    FormKey::from_word(manager()?.mMainGameForm.load(Ordering::Acquire))
}

pub(crate) fn editor_form() -> Option<FormKey> {
    manager()?.editor_form()
}

/// Legacy host calls encode a missing form as zero.
pub(crate) fn main_game_word() -> usize {
    FormKey::word(main_game_form())
}

pub(crate) fn editor_word() -> usize {
    FormKey::word(editor_form())
}

pub(crate) fn in_scenario_editor() -> bool {
    manager().is_some_and(|m| m.mInScenarioEditor.load(Ordering::Acquire))
}

impl EeScreensUiManagerFields {
    fn new(
        key: ManagerKey,
        owner: &'static crate::sim_world::WorldCell,
        session: Arc<ee_sim::world::game_hooks::SharedWorld>,
    ) -> Self {
        Self {
            key,
            mMainGameForm: Default::default(),
            mScenarioEditorForm: Default::default(),
            mU134: 0,
            mU138: 0,
            _reserved_editor: 0,
            mB13D: Default::default(),
            mInScenarioEditor: Default::default(),
            owner,
            session,
            ready: Default::default(),
        }
    }
}
impl ManagerRegistry {
    const fn new() -> Self {
        Self { live: UiRegistry(RwLock::new(None)), keys: Mutex::new(KeyIssuer::new()) }
    }

    fn keyed(&self, key: ManagerKey) -> Option<Arc<EeScreensUiManagerFields>> {
        self.live.owner().filter(|owner| owner.key == key)
    }

    fn install(
        &self,
        make: impl FnOnce(ManagerKey) -> EeScreensUiManagerFields,
        sim_world: &mut ee_sim::World,
    ) -> Arc<EeScreensUiManagerFields> {
        let key = self.keys.lock().unwrap_or_else(|e| e.into_inner()).issue();
        let owner = Arc::new(make(key));
        sim_world.editor.active = false;
        let old = self.live.0.write().unwrap_or_else(|e| e.into_inner()).replace(owner.clone());
        drop(old);
        owner
    }

    fn detach(&self, rec: &EeScreensUiManagerFields, sim_world: &mut ee_sim::World) {
        if self.live.matching(rec).is_some() {
            sim_world.editor.active = false;
        }
        self.live.forget(rec);
    }
}

#[cfg(not(test))]
pub(super) fn new_manager(
    owner: &'static crate::sim_world::WorldCell,
    session: Arc<ee_sim::world::game_hooks::SharedWorld>,
    sim_world: &mut ee_sim::World,
) -> Arc<EeScreensUiManagerFields> {
    MANAGER.install(|key| EeScreensUiManagerFields::new(key, owner, session), sim_world)
}

/// The game keeps its own reference until form teardown returns. Reentrant
/// callbacks must not unregister a manager installed in the meantime.
#[cfg(not(test))]
pub(super) fn forget_manager(rec: &EeScreensUiManagerFields, sim_world: &mut ee_sim::World) {
    rec.mMainGameForm.store(0, Ordering::Release);
    crate::iced_ui::drop_form_managers();
    MANAGER.detach(rec, sim_world);
}

pub(crate) fn set_forms(rec: &EeScreensUiManagerFields, main_game: Option<FormKey>, sim_world: &mut ee_sim::World) {
    rec.mMainGameForm.store(FormKey::word(main_game), Ordering::Release);
    rec.set_in_editor(false, sim_world);
    rec.set_editor_form(None);
    rec.reset_b13d();
}

/// The thread messages' ids the posts use (the UI thread's, `ui_thread.rs`' switch).
pub const EE_SCREENS_UI_POST_START_LOADING: u32 = 0x407;
pub const EE_SCREENS_UI_POST_START_LOADING_EDITOR: u32 = 0x413;
pub const EE_SCREENS_UI_POST_LOAD_PERCENT: u32 = 0x40a;

/// The constructor's stores (0x276631): the thread, the flags, the seed; the event is the caller's
/// (`TSScheduler::CreateEvent`).
pub(crate) fn construct(
    owner: &'static crate::sim_world::WorldCell,
    thread: Option<Arc<MessageThread>>,
    time: u32,
    generators: ee_sim::rmap::object::GeneratorCatalog,
    session: Arc<ee_sim::world::game_hooks::SharedWorld>,
) -> EeScreensUserInterfaceFields {
    EeScreensUserInterfaceFields {
        owner,
        posts: Arc::new(UiPosts::new(thread.clone())),
        mThread: thread,
        mIsUpdating: 1.into(),
        mRandomSeed: time.into(),
        mMessageQueueDone: None,
        mB05C: false,
        _reserved_icon: 0,
        mLocalPlayer: 0.into(),
        mIsQuitting: false.into(),
        saved_games: Default::default(),
        answers: Default::default(),
        dialogs: Default::default(),
        events: Default::default(),
        generators,
        session,
    }
}

/// `PostStartLoading`'s message: 0x407, 0x413 from the scenario editor.
pub(crate) fn start_loading_message(in_editor: bool) -> u32 {
    if in_editor {
        EE_SCREENS_UI_POST_START_LOADING_EDITOR
    } else {
        EE_SCREENS_UI_POST_START_LOADING
    }
}

/// `SetLoadProgress`'s last percentage (0x565370).
static LAST_LOAD_PERCENT: AtomicU32 = AtomicU32::new(0);

/// `SetLoadProgress(fraction)`: the percentage (the fraction clamped to [0, 1], times 100, truncated) and whether
/// the others are told (a new 20 percent step), the last percentage updated.
pub(crate) fn load_progress(fraction: f32) -> (u32, bool) {
    let percent = (fraction.clamp(0.0, 1.0) * 100.0) as u32;
    let last = LAST_LOAD_PERCENT.swap(percent, Ordering::Relaxed);
    (percent, last / 20 < percent / 20)
}

#[cfg(test)]
pub(crate) fn reset_load_progress() {
    LAST_LOAD_PERCENT.store(0, Ordering::Relaxed);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_keep_the_classes_layouts() {
        let p = core::mem::size_of::<usize>();
        let l = core::mem::size_of::<i32>();
        assert_eq!(core::mem::offset_of!(EeScreensUiManagerFields, mScenarioEditorForm), p);
        assert_eq!(core::mem::offset_of!(EeScreensUiManagerFields, _reserved_editor), 2 * p + 2 * l);
        assert_eq!(core::mem::offset_of!(EeScreensUiManagerFields, mB13D), 2 * p + 2 * l + 1);
        assert_eq!(core::mem::offset_of!(EeScreensUserInterfaceFields, mThread), 0);
        assert_eq!(core::mem::offset_of!(EeScreensUserInterfaceFields, mMessageQueueDone), p);
        assert_eq!(core::mem::offset_of!(EeScreensUserInterfaceFields, mRandomSeed), 2 * p);
        assert_eq!(core::mem::offset_of!(EeScreensUserInterfaceFields, mLocalPlayer), 2 * p + l);
        assert_eq!(core::mem::offset_of!(EeScreensUserInterfaceFields, _reserved_icon), 2 * p + 2 * l + 2);
        assert_eq!(core::mem::offset_of!(EeScreensUserInterfaceFields, mIsQuitting), 2 * p + 2 * l + 3);
    }

    #[test]
    fn a_wrong_thread_is_named_in_the_log() {
        let ui = std::thread::current().id();
        let spawned = std::thread::Builder::new().name("net".into());
        let line = spawned.spawn(move || wrong_thread("the save", std::thread::current().name(), Some(ui)));
        let line = line.unwrap().join().unwrap();
        assert!(line.starts_with("ERROR: the save was used on thread net ("), "{line}");
        assert!(line.contains(&format!("{ui:?}")), "{line}");
    }

    #[test]
    fn construct_sets_the_thread_flags_and_seed() {
        let r = construct(crate::sim_world::cell(), None, 1234, Default::default(), Default::default());
        assert!(r.mThread.is_none());
        assert_eq!(r.seed(), 1234);
        assert_eq!(r.mIsUpdating.load(Ordering::Relaxed), 1);
        assert!(!r.mIsQuitting.load(Ordering::Relaxed) && !r.mB05C && r.posts.icon_bar_once());
        assert_eq!(r.mLocalPlayer.load(Ordering::Relaxed), 0);
        assert!(r.mMessageQueueDone.is_none());
    }

    #[test]
    fn a_running_interface_keeps_the_placement_lock_from_its_session() {
        let registry = UiRegistry(RwLock::new(None));
        let session = Arc::new(ee_sim::world::game_hooks::SharedWorld::default());
        let installed =
            registry.register(construct(crate::sim_world::cell(), None, 42, Default::default(), session.clone()));
        let running = registry.matching(&installed).unwrap();
        let replacement =
            registry.register(construct(crate::sim_world::cell(), None, 43, Default::default(), Default::default()));
        let next = registry.matching(&replacement).unwrap();
        assert!(registry.matching(&installed).is_none());
        assert!(Arc::ptr_eq(&session.ghost_units, &running.session.ghost_units));
        assert!(!Arc::ptr_eq(&session.ghost_units, &next.session.ghost_units));
        registry.forget(&replacement);
    }

    #[test]
    fn a_map_request_retains_the_scripts_without_retaining_a_retired_ui() {
        use ee_sim::rmap::object::Generator;
        let registry = UiRegistry(RwLock::new(None));
        let scripts = vec![Generator::new(b"Continental", b"Continents", b"Default")].into();
        let installed = registry.register(construct(crate::sim_world::cell(), None, 42, scripts, Default::default()));
        let ui = registry.owner().unwrap();
        let snapshot = ui.generators.clone();
        let old = std::sync::Arc::downgrade(&ui);
        drop(ui);
        registry.forget(&installed);
        drop(installed);
        let replacement =
            registry.register(construct(crate::sim_world::cell(), None, 43, Default::default(), Default::default()));
        assert!(old.upgrade().is_none());
        assert_eq!(registry.owner().unwrap().generators.count(), 0);
        assert_eq!(snapshot.script_at(0).unwrap().name, b"Continental\0");
        registry.forget(&replacement);
    }

    #[test]
    fn unregister_keeps_inflight_event_alive_and_ignores_stale_teardown() {
        let registry = UiRegistry(RwLock::new(None));
        let mut first = construct(crate::sim_world::cell(), None, 42, Default::default(), Default::default());
        first.mMessageQueueDone = Some(Box::new(Event::new(true)));
        let sender = registry.register(first);
        let weak = Arc::downgrade(&sender);
        registry.forget(&sender);
        assert!(registry.owner().is_none());
        let next =
            registry.register(construct(crate::sim_world::cell(), None, 43, Default::default(), Default::default()));
        registry.forget(&sender);
        assert!(registry.matching(&sender).is_none());
        assert_eq!(registry.matching(&next).unwrap().seed(), 43);
        std::thread::spawn(move || {
            let event = sender.mMessageQueueDone.as_ref().unwrap();
            event.set();
            assert!(event.wait_timeout(10));
        })
        .join()
        .unwrap();
        assert!(weak.upgrade().is_none());
        registry.forget(&next);
    }

    #[test]
    fn pending_saved_games_belong_to_the_posting_ui() {
        let original = EeScreensUserInterfaceFields::default();
        let replacement = EeScreensUserInterfaceFields::default();
        original.post_saved_game(Default::default());
        assert!(replacement.take_saved_game().is_none());
        assert!(original.take_saved_game().is_some());
        assert!(original.take_saved_game().is_none());
    }

    #[test]
    fn manager_forms_and_registry() {
        let registry = ManagerRegistry::new();
        let world = &mut ee_sim::World::new();
        let new = |key| EeScreensUiManagerFields::new(key, crate::sim_world::cell(), Default::default());
        let m = registry.install(|key| EeScreensUiManagerFields { mU138: 7, ..new(key) }, world);
        assert!(std::ptr::eq(m.owner, crate::sim_world::cell()));
        m.set_in_editor(true, world);
        m.set_editor_form(FormKey::from_word(0x30));
        m.mB13D.store(true, Ordering::Release);
        set_forms(&m, FormKey::from_word(0x20), world);
        assert_eq!(m.mMainGameForm.load(Ordering::Acquire), 0x20);
        assert!(!m.mInScenarioEditor.load(Ordering::Acquire));
        assert!(!m.mB13D.load(Ordering::Acquire));
        assert!(m.editor_form().is_none());
        m.set_in_editor(true, world);
        assert!(world.editor.active);
        let replacement = registry.install(new, world);
        assert!(!world.editor.active);
        replacement.set_in_editor(true, world);
        registry.detach(&m, world);
        assert!(world.editor.active);
        assert!(registry.live.matching(&m).is_none());
        assert!(registry.live.matching(&replacement).is_some());
        assert!(registry.keyed(m.key()).is_none());
        assert!(registry.keyed(replacement.key()).is_some());
        assert_eq!(m.mU138, 7);
    }

    #[test]
    fn posted_scenario_dialog_survives_queue_release_without_crossing_sessions() {
        let first = EeScreensUserInterfaceFields::default();
        let next = EeScreensUserInterfaceFields::default();
        let mut original = EESMDialogMessage::new();
        original.mText.assign_bytes(b"first");
        original.mSound.assign_bytes(b"voice.wav");
        original.mFields.mUnitType = 8;
        original.mFields.mDuration = 4200;
        let worker = Arc::<crate::physics::EePhysicsObject>::default();
        let physics = crate::physics::Physics::from_worker(worker.clone());
        let key = first.queue_dialog(original.clone_of(), physics.downgrade());
        original.mText.assign_bytes(b"changed");
        let replacement = next.queue_dialog(original, std::sync::Weak::new());
        assert_ne!(key, replacement);
        assert!(next.dialog(key).is_none());
        let queued = first.queued_dialog(key).unwrap();
        assert!(Arc::ptr_eq(&queued.worker.upgrade().unwrap(), &worker));
        drop(physics);
        drop(worker);
        assert!(queued.worker.upgrade().is_none());
        let hud = queued.message;
        let log = first.dialog(key).unwrap();
        assert!(Arc::ptr_eq(&hud, &log));
        first.release_dialog(key);
        assert!(first.dialog(key).is_none());
        assert_eq!(hud.mText.bytes(), b"first");
        assert_eq!(hud.mSound.bytes(), b"voice.wav");
        assert_eq!((hud.mFields.mUnitType, hud.mFields.mDuration), (8, 4200));
        assert_eq!(next.dialog(replacement).unwrap().mText.bytes(), b"changed");
        let pending = Arc::downgrade(&next.dialog(replacement).unwrap());
        drop(next);
        assert!(pending.upgrade().is_none());
    }

    #[test]
    fn queued_dialog_replies_belong_to_one_ui_and_are_consumed_once() {
        use crate::gamecpp::game_actions_cpp_host::{with_fields, GameAction};
        use crate::menu::dialog::request::PendingSave;
        let answer = || {
            let a = GameAction::new(crate::commands::game_actions::ActionKind::SaveGame);
            (a.handle(), Answer::Save(PendingSave::Action(a)))
        };
        let first = construct(crate::sim_world::cell(), None, 1, Default::default(), Default::default());
        let second = construct(crate::sim_world::cell(), None, 2, Default::default(), Default::default());
        let (first_handle, first_answer) = answer();
        let (second_handle, second_answer) = answer();
        let id = first.queue_answer(first_answer);
        let other = second.queue_answer(second_answer);
        assert!(first.has_answer(id));
        assert!(second.take_answer(id).is_none());
        let selected = first.take_answer(id).unwrap();
        assert!(first.take_answer(id).is_none());
        drop(first);
        assert!(with_fields(first_handle, |_| ()).is_some());
        drop(selected);
        assert!(with_fields(first_handle, |_| ()).is_none());
        assert!(with_fields(second_handle, |_| ()).is_some());
        assert!(second.has_answer(other));
        drop(second);
        assert!(with_fields(second_handle, |_| ()).is_none());
    }

    #[test]
    fn posts_decisions() {
        assert_eq!(start_loading_message(false), 0x407);
        assert_eq!(start_loading_message(true), 0x413);
        let r = EeScreensUserInterfaceFields::default();
        assert!(r.posts.icon_bar_once());
        assert!(!r.posts.icon_bar_once());
        r.posts.acknowledge_icon_bar();
        assert!(r.posts.icon_bar_once());
    }

    #[test]
    fn concurrent_posts_claim_one_icon_update_until_acknowledged() {
        let ui = EeScreensUserInterfaceFields::default();
        let claims = AtomicU32::new(0);
        std::thread::scope(|scope| {
            for _ in 0..4 {
                scope.spawn(|| {
                    if ui.posts.icon_bar_once() {
                        claims.fetch_add(1, Ordering::Relaxed);
                    }
                });
            }
        });
        assert_eq!(claims.into_inner(), 1);
        ui.posts.acknowledge_icon_bar();
        assert!(ui.posts.icon_bar_once());
    }

    #[test]
    fn load_progress_clamps_and_steps() {
        reset_load_progress();
        assert_eq!(load_progress(-1.0), (0, false));
        assert_eq!(load_progress(0.19), (19, false));
        assert_eq!(load_progress(0.2), (20, true));
        assert_eq!(load_progress(0.39), (39, false));
        assert_eq!(load_progress(2.0), (100, true));
        assert_eq!(load_progress(0.5), (50, false));
        assert_eq!(load_progress(0.61), (61, true));
    }
}

//! The UI manager and the UI thread. A run makes each of them once, so any thread reads them without a lock, and a
//! reference to one stays good after the game has let it go.

use super::game_event::UiEvent;
use super::ui_posts::UiPosts;
use super::world_form::FormKey;
use crate::commands::queue::Actions;
use crate::gamecpp::game_actions_cpp_host::GameAction;
use ee_sim::scenario::elements::EESMDialogMessage;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock};
use std::thread::ThreadId;

/// `EEUIManager`'s own members.
pub struct EeScreensUiManagerFields {
    /// Main game form key initialized from database ID 11.
    main_game_form: AtomicUsize,
    /// Editor key, cleared when the editor is destroyed.
    scenario_editor_form: AtomicUsize,
    b13d: AtomicBool,
    /// Set by StartScenarioEditor, cleared by the main menu. The World has a copy (`World::editor`).
    in_scenario_editor: AtomicBool,
    pub(crate) owner: &'static crate::sim_world::WorldCell,
    /// Session that owns this manager's editor flag and the HUD opened during construction.
    pub(crate) session: Arc<ee_sim::world::game_hooks::SharedWorld>,
    /// Set from the end of construction to the start of teardown.
    ready: AtomicBool,
}

impl EeScreensUiManagerFields {
    pub(crate) fn set_ready(&self) {
        self.ready.store(true, Ordering::Release);
    }

    pub(crate) fn set_in_editor(&self, active: bool, sim_world: &mut ee_sim::World) {
        self.in_scenario_editor.store(active, Ordering::Release);
        sim_world.editor.active = active;
    }

    pub(crate) fn editor_form(&self) -> Option<FormKey> {
        FormKey::from_word(self.scenario_editor_form.load(Ordering::Acquire))
    }

    pub(crate) fn set_editor_form(&self, form: Option<FormKey>) {
        self.scenario_editor_form.store(FormKey::word(form), Ordering::Release);
    }

    pub(crate) fn reset_b13d(&self) {
        self.b13d.store(false, Ordering::Release);
    }
}

/// The user interface of one game session, and what is posted to its thread.
pub struct EeScreensUserInterfaceFields {
    /// The thread that runs it: the one that made it.
    thread: ThreadId,
    random_seed: AtomicU32,
    pub(crate) local_player: AtomicI32,
    is_updating: bool,
    pub(crate) is_quitting: AtomicBool,
    pub(crate) posts: Arc<UiPosts>,
    /// The game actions that wait for the thread. Any thread posts them.
    pub(crate) actions: Actions<GameAction>,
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
        let mut ui = construct(crate::sim_world::cell(), 0, Default::default(), Default::default());
        ui.is_updating = false;
        ui
    }
}

/// The receiving HUD can outlive the simulation that published its dialog.
#[derive(Clone, Debug)]
pub(crate) struct QueuedDialog {
    pub message: Arc<EESMDialogMessage>,
    pub worker: std::sync::Weak<crate::physics::EePhysicsObject>,
}

impl EeScreensUserInterfaceFields {
    /// Whether the thread draws its interface between the signals.
    pub(crate) fn is_updating(&self) -> bool {
        self.is_updating
    }

    pub fn seed(&self) -> u32 {
        self.random_seed.load(Ordering::Relaxed)
    }

    pub fn set_seed(&self, seed: u32) {
        self.random_seed.store(seed, Ordering::Relaxed);
    }
}

/// The interface's manager.
static MANAGER: OnePerRun<EeScreensUiManagerFields> = OnePerRun::new();

/// The running interface, for the threads that post to it.
static UI: OnePerRun<EeScreensUserInterfaceFields> = OnePerRun::new();

/// A value that a run makes once and lets go at its end. Reading it takes no lock. Whoever has it when it is let go
/// may finish with it: only a later reader finds nothing.
struct OnePerRun<T> {
    value: OnceLock<T>,
    gone: AtomicBool,
}

impl<T> OnePerRun<T> {
    const fn new() -> Self {
        Self { value: OnceLock::new(), gone: AtomicBool::new(false) }
    }

    fn register(&self, value: T) -> &T {
        assert!(self.value.set(value).is_ok(), "a run makes its interface once");
        self.value.get().expect("just set")
    }

    /// No later reader finds the value.
    fn let_go(&self) {
        self.gone.store(true, Ordering::Release);
    }

    fn get(&self) -> Option<&T> {
        self.value.get().filter(|_| !self.gone.load(Ordering::Acquire))
    }
}

/// The live manager's record (None before the manager is made and after it is destroyed).
pub(crate) fn manager() -> Option<&'static EeScreensUiManagerFields> {
    MANAGER.get()
}

/// The manager once its constructor has run, until its teardown starts.
pub(crate) fn ready_manager() -> Option<&'static EeScreensUiManagerFields> {
    manager().filter(|m| m.ready.load(Ordering::Acquire))
}

/// Take the ready manager for teardown. A second caller gets nothing.
#[cfg(not(test))]
pub(crate) fn retire_manager() -> Option<&'static EeScreensUiManagerFields> {
    manager().filter(|m| m.ready.swap(false, Ordering::AcqRel))
}

/// `slot` of every visible form, bottom first.
#[cfg(not(test))]
pub(crate) fn call_visible_forms(slot: crate::ui_runtime::world_form::Slot, sim_world: &mut ee_sim::World) {
    for state in crate::ui_runtime::world_stack::visible_forms() {
        if state.registered() {
            state.dispatch(slot, sim_world);
        }
    }
}

/// The running interface (None before it is made and after it is gone).
pub(crate) fn ui() -> Option<&'static EeScreensUserInterfaceFields> {
    UI.get()
}

/// The game's mouse, for the UI's code that has no owner in hand (None without an interface).
pub(crate) fn mouse() -> Option<&'static crate::rts::mouse::GameMouse> {
    ui().map(|ui| &ui.owner.mouse)
}

/// The game's window, for the UI's code that has no owner in hand (None without an interface).
pub(crate) fn window() -> Option<&'static ee_render::window::GameWindow> {
    ui().map(|ui| &ui.owner.window)
}

/// The network protocol of the game that the UI belongs to (`WorldCell::network`).
pub(crate) fn network() -> Option<Arc<ee_net::net::protocol::Protocol>> {
    ui()?.owner.network().cloned()
}

/// Says in the game's log that `what`, which only the UI thread has, was used on another thread: that thread finds
/// it empty.
pub(crate) fn check_ui_thread(what: &str) {
    let current = std::thread::current();
    if let Some(ui) = ui().filter(|ui| ui.thread != current.id()) {
        let line = wrong_thread(what, current.name(), ui.thread);
        ee_base::error::debug_out_str(&line);
        eprintln!("{line}");
        debug_assert!(false, "{what} belongs to the UI thread");
    }
}

fn wrong_thread(what: &str, name: Option<&str>, ui: ThreadId) -> String {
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
        crate::ui_runtime::ui_objects_ffi::show_load_progress(rec, fraction);
    }
    #[cfg(test)]
    let _ = fraction;
}

/// Wait until the interface has handled every signal posted so far, up to `timeout_ms` -> whether it has. Not, when the
/// interface ends first.
pub(crate) fn wait_for_queue(timeout_ms: u32) -> bool {
    let Some(rec) = ui() else { return false };
    let (reached, answer) = std::sync::mpsc::channel();
    UiSignal::QueueDone(reached).post_to(rec);
    answer.recv_timeout(std::time::Duration::from_millis(timeout_ms.into())).is_ok()
}

pub(crate) fn ui_set_loading_text(id: u32) {
    UiSignal::LoadingText(id).post();
}

/// Show a scenario's dialog -> the key its end is told by. A later dialog never has the key of an earlier one.
#[cfg(not(test))]
pub(crate) fn post_dialog(owner: &crate::sim_world::WorldCell, dialog: EESMDialogMessage) -> Option<usize> {
    static NEXT: AtomicUsize = AtomicUsize::new(1);
    let ui = ui().filter(|ui| std::ptr::eq(ui.owner, owner))?;
    let worker = owner.try_physics().map(|physics| physics.downgrade()).unwrap_or_default();
    let key = NEXT.fetch_add(1, Ordering::Relaxed);
    UiSignal::Dialog { key, dialog: QueuedDialog { message: Arc::new(dialog), worker } }.post_to(ui);
    Some(key)
}

/// The queue holds the event itself, so its poster may release it at once.
pub(crate) fn ui_post_event(event: UiEvent) {
    #[cfg(not(test))]
    if let Some(ui) = ui() {
        UiSignal::Event(event).post_to(ui);
    }
    #[cfg(test)]
    let _ = event;
}

pub(crate) fn ui_post_start_loading() {
    #[cfg(not(test))]
    if let Some(ui) = ui() {
        let signal = if in_scenario_editor() { UiSignal::LoadFromEditor } else { UiSignal::StartLoading };
        signal.post_to(ui);
    }
}

/// The world form registry owns the forms referenced by these keys.
pub(crate) fn main_game_form() -> Option<FormKey> {
    FormKey::from_word(manager()?.main_game_form.load(Ordering::Acquire))
}

pub(crate) fn editor_form() -> Option<FormKey> {
    manager()?.editor_form()
}

/// The current form gets the keyboard and the mouse in the next pass, though neither has news. Any thread may ask.
pub(crate) fn request_input_update() {
    if let Some(manager) = manager() {
        manager.owner.ui.request_input();
    }
}

/// Change what blinks on the HUD, while there is one.
pub(crate) fn set_blinking(change: impl FnOnce(&super::ui_posts::Blinking)) {
    if let Some(manager) = manager().filter(|m| m.main_game_form.load(Ordering::Acquire) != 0) {
        change(&manager.owner.ui.blinking);
    }
}

pub(crate) fn in_scenario_editor() -> bool {
    manager().is_some_and(|m| m.in_scenario_editor.load(Ordering::Acquire))
}

impl EeScreensUiManagerFields {
    fn new(owner: &'static crate::sim_world::WorldCell, session: Arc<ee_sim::world::game_hooks::SharedWorld>) -> Self {
        Self {
            main_game_form: Default::default(),
            scenario_editor_form: Default::default(),
            b13d: Default::default(),
            in_scenario_editor: Default::default(),
            owner,
            session,
            ready: Default::default(),
        }
    }
}

#[cfg(not(test))]
pub(super) fn new_manager(
    owner: &'static crate::sim_world::WorldCell,
    session: Arc<ee_sim::world::game_hooks::SharedWorld>,
    sim_world: &mut ee_sim::World,
) -> &'static EeScreensUiManagerFields {
    sim_world.editor.active = false;
    MANAGER.register(EeScreensUiManagerFields::new(owner, session))
}

#[cfg(not(test))]
pub(super) fn forget_manager(rec: &EeScreensUiManagerFields, sim_world: &mut ee_sim::World) {
    rec.main_game_form.store(0, Ordering::Release);
    crate::iced_ui::drop_form_managers();
    sim_world.editor.active = false;
    MANAGER.let_go();
}

/// Makes the interface of this run, which the calling thread runs.
pub(super) fn register_ui(ui: EeScreensUserInterfaceFields) -> &'static EeScreensUserInterfaceFields {
    UI.register(ui)
}

/// The interface is gone, and with it the signals that nobody has handled.
pub(super) fn forget_ui(ui: &EeScreensUserInterfaceFields) {
    UI.let_go();
    ui.posts.close();
}

pub(crate) fn set_forms(rec: &EeScreensUiManagerFields, main_game: Option<FormKey>, sim_world: &mut ee_sim::World) {
    rec.main_game_form.store(FormKey::word(main_game), Ordering::Release);
    rec.set_in_editor(false, sim_world);
    rec.set_editor_form(None);
    rec.reset_b13d();
}

/// The interface of a session, run by the calling thread.
pub(crate) fn construct(
    owner: &'static crate::sim_world::WorldCell,
    time: u32,
    generators: ee_sim::rmap::object::GeneratorCatalog,
    session: Arc<ee_sim::world::game_hooks::SharedWorld>,
) -> EeScreensUserInterfaceFields {
    EeScreensUserInterfaceFields {
        owner,
        thread: std::thread::current().id(),
        posts: Default::default(),
        actions: Default::default(),
        is_updating: true,
        random_seed: time.into(),
        local_player: 0.into(),
        is_quitting: false.into(),
        generators,
        session,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wrong_thread_is_named_in_the_log() {
        let ui = std::thread::current().id();
        let spawned = std::thread::Builder::new().name("net".into());
        let line = spawned.spawn(move || wrong_thread("the save", std::thread::current().name(), ui));
        let line = line.unwrap().join().unwrap();
        assert!(line.starts_with("ERROR: the save was used on thread net ("), "{line}");
        assert!(line.contains(&format!("{ui:?}")), "{line}");
    }

    #[test]
    fn construct_sets_the_thread_flags_and_seed() {
        let r = construct(crate::sim_world::cell(), 1234, Default::default(), Default::default());
        assert_eq!(r.thread, std::thread::current().id());
        assert_eq!(r.seed(), 1234);
        assert!(r.is_updating() && !r.is_quitting.load(Ordering::Relaxed) && r.posts.icon_bar_once());
        assert_eq!(r.local_player.load(Ordering::Relaxed), 0);
    }

    #[test]
    fn a_running_interface_has_the_placement_lock_of_its_session() {
        let session = Arc::new(ee_sim::world::game_hooks::SharedWorld::default());
        let run = OnePerRun::new();
        assert!(run.get().is_none());
        run.register(construct(crate::sim_world::cell(), 42, Default::default(), session.clone()));
        assert!(Arc::ptr_eq(&session.ghost_units, &run.get().unwrap().session.ghost_units));
    }

    #[test]
    #[should_panic(expected = "a run makes its interface once")]
    fn a_second_interface_is_a_bug() {
        let run = OnePerRun::new();
        run.register(1);
        run.let_go();
        run.register(2);
    }

    #[test]
    fn the_scripts_of_a_map_request_outlive_the_interface() {
        use ee_sim::rmap::object::Generator;
        let run = OnePerRun::new();
        let scripts = vec![Generator::new(b"Continental", b"Continents", b"Default")].into();
        run.register(construct(crate::sim_world::cell(), 42, scripts, Default::default()));
        let snapshot = run.get().unwrap().generators.clone();
        run.let_go();
        assert!(run.get().is_none());
        drop(run);
        assert_eq!(snapshot.script_at(0).unwrap().name, b"Continental\0");
    }

    #[test]
    fn whoever_has_the_interface_when_it_goes_may_finish_with_it() {
        let run = OnePerRun::new();
        let sender = run.register(construct(crate::sim_world::cell(), 42, Default::default(), Default::default()));
        run.let_go();
        assert!(run.get().is_none());
        std::thread::scope(|scope| {
            scope.spawn(|| {
                UiSignal::HideMessages.post_to(sender);
                assert!(matches!(sender.posts.next(), Some(UiSignal::HideMessages)));
            });
        });
        assert_eq!(sender.seed(), 42);
    }

    #[test]
    fn the_manager_starts_with_the_game_s_form_and_no_editor() {
        let world = &mut ee_sim::World::new();
        let run = OnePerRun::new();
        let m = run.register(EeScreensUiManagerFields::new(crate::sim_world::cell(), Default::default()));
        assert!(std::ptr::eq(m.owner, crate::sim_world::cell()));
        m.set_in_editor(true, world);
        m.set_editor_form(FormKey::from_word(0x30));
        m.b13d.store(true, Ordering::Release);
        assert!(world.editor.active);
        set_forms(m, FormKey::from_word(0x20), world);
        assert_eq!(m.main_game_form.load(Ordering::Acquire), 0x20);
        assert!(!m.in_scenario_editor.load(Ordering::Acquire) && !world.editor.active);
        assert!(!m.b13d.load(Ordering::Acquire));
        assert!(m.editor_form().is_none());
        run.let_go();
        assert!(run.get().is_none());
    }

    #[test]
    fn a_queued_dialog_belongs_to_one_ui_and_outlives_its_poster_and_its_physics() {
        let first = EeScreensUserInterfaceFields::default();
        let next = EeScreensUserInterfaceFields::default();
        let mut original = EESMDialogMessage::new();
        original.text.assign_bytes(b"first");
        original.sound.assign_bytes(b"voice.wav");
        original.fields.unit_type = ee_sim::ids::ClassId::new(8);
        original.fields.duration = 4200;
        let worker = Arc::<crate::physics::EePhysicsObject>::default();
        let physics = crate::physics::Physics::from_worker(worker.clone());
        let dialog = QueuedDialog { message: Arc::new(original.clone_of()), worker: physics.downgrade() };
        UiSignal::Dialog { key: 1, dialog }.post_to(&first);
        original.text.assign_bytes(b"changed");
        let abandoned = Arc::new(original);
        let pending = Arc::downgrade(&abandoned);
        UiSignal::Dialog { key: 2, dialog: QueuedDialog { message: abandoned, worker: Default::default() } }
            .post_to(&next);
        let Some(UiSignal::Dialog { key: 1, dialog }) = first.posts.next() else { panic!("the first UI's dialog") };
        assert!(first.posts.next().is_none());
        assert!(Arc::ptr_eq(&dialog.worker.upgrade().unwrap(), &worker));
        drop(physics);
        drop(worker);
        assert!(dialog.worker.upgrade().is_none());
        assert_eq!(dialog.message.text.bytes(), b"first");
        assert_eq!(dialog.message.sound.bytes(), b"voice.wav");
        assert_eq!(
            (dialog.message.fields.unit_type, dialog.message.fields.duration),
            (ee_sim::ids::ClassId::new(8), 4200)
        );
        assert_eq!(pending.upgrade().unwrap().text.bytes(), b"changed");
        drop(next);
        assert!(pending.upgrade().is_none());
    }

    #[test]
    fn an_answer_drops_with_the_ui_that_never_ran_it() {
        use crate::editor::editor_actions::{PaintRef, SePaintKind};
        use crate::gamecpp::game_actions_cpp_host::GameAction;
        use crate::menu::dialog::request::{Answer, PendingSave};
        // an action's paint is held by the action, so it shows when the action is gone
        let answer = || {
            let paint = PaintRef::new(SePaintKind::Bulldozer);
            let action = GameAction::paint(&paint);
            (paint, UiSignal::Answer(Answer::Save(PendingSave::Action(action))))
        };
        let first = EeScreensUserInterfaceFields::default();
        let second = EeScreensUserInterfaceFields::default();
        let (in_first, first_answer) = answer();
        let (in_second, second_answer) = answer();
        first_answer.post_to(&first);
        second_answer.post_to(&second);
        let selected = first.posts.next().unwrap();
        assert!(first.posts.next().is_none());
        drop(first);
        assert_eq!(in_first.holders(), 2);
        drop(selected);
        assert_eq!(in_first.holders(), 1);
        assert_eq!(in_second.holders(), 2);
        drop(second);
        assert_eq!(in_second.holders(), 1);
    }

    #[test]
    fn one_icon_update_is_outstanding() {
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
        let ui = crate::ui_runtime::ui_posts::UiRegistration::default();
        assert_eq!(ui.load_progress(-1.0), (0, false));
        assert_eq!(ui.load_progress(0.19), (19, false));
        assert_eq!(ui.load_progress(0.2), (20, true));
        assert_eq!(ui.load_progress(0.39), (39, false));
        assert_eq!(ui.load_progress(2.0), (100, true));
        assert_eq!(ui.load_progress(0.5), (50, false));
        assert_eq!(ui.load_progress(0.61), (61, true));
    }
}

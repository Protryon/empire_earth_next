//! Simulation commands borrow a session's world once at the thread boundary.
//! Nested operations receive that borrow directly. The process gate coordinates
//! frame, UI, preload and physics access independently of the arena mutex.
//! Published records and renderer resources remain usable during callbacks
//! without opening a second arena borrow.

use std::cell::{Cell, RefCell};
use std::panic::Location;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Condvar, Mutex, OnceLock};

use crate::gamecpp::session_objs::FarmTransport;
use ee_sim::world::game_hooks::WorldStore;
use ee_sim::World;
use parking_lot::ReentrantMutex;

/// Whether `EE_UNIT_POOL` asks for heap units (its value starts with `0`): a debugging aid (a pool slot is reused
/// at once, so AddressSanitizer cannot see a unit released one reference too early).
fn pool_off(value: Option<&[u8]>) -> bool {
    value.is_some_and(|v| v.first() == Some(&b'0'))
}

/// EE-SIM uses exit code 3 after committing the last diagnostic record.
pub(crate) fn check_capture(
    recording: &ee_sim::app::capture::Recording,
    result: Result<(), ee_sim::app::capture::Divergence>,
) {
    if result.is_err() {
        if let Err(err) = recording.flush() {
            eprintln!("Could not write simulation capture: {err}");
        }
        crate::game_log::finish();
        std::process::exit(3);
    }
}

/// Start the thread that writes the session's capture. It ends with the recording.
fn write_capture(recording: &ee_sim::app::capture::Recording, file: std::fs::File, full_tags: Vec<u32>) {
    let records = recording.connect().expect("a new session's recording");
    std::thread::Builder::new()
        .name("capture".into())
        .spawn(move || ee_sim::app::capture::Writer::new(std::io::BufWriter::new(file), &full_tags).run(records))
        .expect("capture thread");
}

fn owned_world(graphics: &ee_render::renderer::system::Graphics) -> WorldStore {
    let media = graphics.media();
    let mut world = World::with_render_resources(media.camera.targets.clone());
    if let Some(path) = std::env::var_os("EE_SIM_CAPTURE").filter(|v| !v.is_empty()) {
        world.shared.recording.set_astar_events(
            std::env::var_os("EE_SIM_CAPTURE_ASTAR_EVENTS")
                .is_some_and(|v| v.as_encoded_bytes().first() == Some(&b'1')),
        );
        let full_tags: Vec<_> = ee_sim::combat::capture_fold::TAGS
            .into_iter()
            .filter_map(|tag| {
                let name = std::str::from_utf8(tag).expect("ASCII combat tag");
                std::env::var_os(format!("EE_SIM_CAPTURE_{name}_FULL")).map(|_| u32::from_le_bytes(*tag))
            })
            .collect();
        match std::fs::File::create(&path) {
            Ok(file) => write_capture(&world.shared.recording, file, full_tags),
            Err(error) => eprintln!("Could not open simulation capture {path:?}: {error}"),
        }
    }
    let heap = pool_off(std::env::var_os("EE_UNIT_POOL").as_ref().map(|v| v.as_encoded_bytes()));
    let check = std::env::var_os("EE_CHECK_UNIT_LIST").is_some_and(|v| !v.is_empty() && v != "0");
    if check {
        eprintln!("EE-UNITLIST: checking the unit chains (EE_CHECK_UNIT_LIST)");
    }
    world.units_mut().configure_diagnostics(heap, check);
    WorldStore::new(world)
}

#[derive(Default)]
struct GateState {
    readers: u32,
    writer_active: bool,
    writers_waiting: u32,
}

/// Cross-platform read-write gate matching `ReadWriteLock`'s reader-batch join semantics across Linux,
/// Windows, and macOS: waiting writers block *new* reader batches (`readers == 0`), while allowing
/// readers to join an *already-active* reader batch (`readers > 0`) so Graphics Pass 0
/// (`LOCK_UI -> WorldCell::read_lock`) and `UpdateInterface` (`WorldCell::read_lock -> LOCK_UI`)
/// cannot deadlock behind a queued Physics writer on Windows `SRWLOCK`.
struct RwGate {
    state: Mutex<GateState>,
    cvar: Condvar,
}

impl RwGate {
    fn new() -> Self {
        Self { state: Mutex::new(GateState::default()), cvar: Condvar::new() }
    }

    fn enter_read(&self) {
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        while st.writer_active || (st.writers_waiting > 0 && st.readers == 0) {
            st = self.cvar.wait(st).unwrap_or_else(|e| e.into_inner());
        }
        st.readers += 1;
    }

    /// [`Self::enter_read`] for a thread that gives up when `closing` is set. Whether it entered.
    fn enter_read_until(&self, closing: &AtomicBool) -> bool {
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        while !closing.load(Ordering::Acquire) {
            if !st.writer_active && (st.writers_waiting == 0 || st.readers > 0) {
                st.readers += 1;
                return true;
            }
            st = self.cvar.wait(st).unwrap_or_else(|e| e.into_inner());
        }
        false
    }

    fn try_enter_read(&self) -> bool {
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if st.writer_active || (st.writers_waiting > 0 && st.readers == 0) {
            return false;
        }
        st.readers += 1;
        true
    }

    fn leave_read(&self) {
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        assert!(st.readers > 0, "RwGate::leave_read with zero active readers");
        st.readers -= 1;
        if st.readers == 0 {
            self.cvar.notify_all();
        }
    }

    fn enter_write(&self) {
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        st.writers_waiting += 1;
        while st.writer_active || st.readers > 0 {
            st = self.cvar.wait(st).unwrap_or_else(|e| e.into_inner());
        }
        st.writers_waiting -= 1;
        st.writer_active = true;
    }

    /// [`Self::enter_write`] for a thread that gives up when `closing` is set. Whether it entered.
    fn enter_write_until(&self, closing: &AtomicBool) -> bool {
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        st.writers_waiting += 1;
        while !closing.load(Ordering::Acquire) && (st.writer_active || st.readers > 0) {
            st = self.cvar.wait(st).unwrap_or_else(|e| e.into_inner());
        }
        st.writers_waiting -= 1;
        if closing.load(Ordering::Acquire) {
            // Readers may have waited behind this writer.
            self.cvar.notify_all();
            return false;
        }
        st.writer_active = true;
        true
    }

    /// Let the waiting threads look at their `closing` again.
    fn wake(&self) {
        // A thread between its look and its wait holds the state.
        drop(self.state.lock().unwrap_or_else(|e| e.into_inner()));
        self.cvar.notify_all();
    }

    fn try_enter_write(&self) -> bool {
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if st.writer_active || st.readers > 0 {
            return false;
        }
        st.writer_active = true;
        true
    }

    fn leave_write(&self) {
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        assert!(st.writer_active, "RwGate::leave_write with no active writer");
        st.writer_active = false;
        self.cvar.notify_all();
    }
}

/// Whether the owner of some threads is closing. Such a thread enters the World with [`WorldCell::command_until`] or
/// [`WorldCell::inspect_until`] and gives up once this is set, so the one who closes may wait for it with the World
/// held.
#[derive(Clone, Default)]
pub(crate) struct Closing(std::sync::Arc<AtomicBool>);

impl Closing {
    pub(crate) fn close(&self) {
        self.0.store(true, Ordering::Release);
        GATE.wake();
    }

    pub(crate) fn is_closed(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }
}

/// What the World's lock guards.
struct Locked {
    store: WorldStore,
    /// Farm orders that a delivery has met, with the network route each is bound to. [`WorldCell::locked_edit`] sends
    /// them once its edit is over and the lock is free.
    replants: RefCell<Vec<(FarmTransport, ee_sim::ids::SavedUnitId)>>,
}

impl Locked {
    fn new(store: WorldStore) -> ReentrantMutex<Self> {
        ReentrantMutex::new(Self { store, replants: RefCell::default() })
    }
}

impl std::ops::Deref for Locked {
    type Target = WorldStore;
    fn deref(&self) -> &WorldStore {
        &self.store
    }
}

/// Unified game-side [`World`] container and read-write lock (replacing `gWorld.mLock` + `SimWorldOwner`).
pub struct WorldCell {
    // Only clone or detach while holding this lock. Worker callbacks can re-enter the session.
    physics: Mutex<Option<std::sync::Arc<crate::physics::EePhysicsObject>>>,
    pub(crate) graphics_run: crate::graphics_owner::RunGraphics,
    pub(crate) voices: std::sync::Arc<crate::preload_media::Voices>,
    #[cfg(not(test))]
    pub(crate) llm: crate::ai_host::LlmInbox,
    pub(crate) terrain_views: crate::gamecpp::rast::TerrainViews,
    /// What the graphics thread draws of the simulation. Taken after the World, never before it.
    pub(crate) frame_lists: parking_lot::Mutex<crate::gamecpp::ro_lists::FrameLists>,
    /// The units of the last filled frame, for the pointer. Taken with the World in hand.
    pub(crate) picker: parking_lot::Mutex<crate::gamecpp::picker::UnitPicker>,
    // Map only the current UI queue entry to the session's logical dialog.
    // The physics thread publishes this after the camera callbacks finish.
    dialog: Mutex<Option<(usize, ee_sim::scenario::round::DialogId)>>,
    /// The renderer's camera. The World shares its followed units and modes, and copies its view.
    pub(crate) camera: std::sync::Arc<ee_render::camera::GameCamera>,
    /// Held around a walk or a rebuild of the placement ghosts (`mGhostUnitsLock`), whose
    /// media callbacks run between two borrows of the world.
    pub(crate) ghost_section: std::sync::Arc<ee_base::ts::ReentrantMutex>,
    /// The UI's queue, for the simulation's outputs and the game's threads.
    pub(crate) ui: crate::ui_runtime::ui_posts::UiRegistration,
    /// The media loader's queue. The simulation, the UI and the loader itself use it.
    pub(crate) preload: std::sync::Arc<crate::preload_queue::PreloadQueue>,
    /// What the minimap shows, for graphics and the UI.
    pub(crate) minimap: crate::rts::minimap::Published,
    /// The clock and what else the HUD and the headless driver show.
    pub(crate) status: crate::gamecpp::status::Published,
    /// The slots that hold a player, for the network's threads.
    pub(crate) present: crate::rts::roster::Present,
    // Written once, by the network's start; the UI and network threads read it.
    build: OnceLock<crate::gamecpp::entry::BuildIdentity>,
    pub(crate) farms: crate::gamecpp::session_objs::FarmRoute,
    pub(crate) cheats: crate::gamecpp::cheats::CheatCodes,
    /// Made and stopped with the game objects; the physics worker holds a reference while it runs.
    pub(crate) game_timer: Mutex<Option<std::sync::Arc<ee_base::time::Timer>>>,
    pub(crate) order_capture: crate::gamecpp::calamity_capture::OrderCapture,
    /// For a change of the lobby's options in several steps. The network's session and the loader take it without the
    /// World, the others with it: never ask for the World while holding it.
    pub(crate) lobby_lock: ee_base::ts::ReadWriteLock,
    #[cfg(not(test))]
    alerts: crate::gamecpp::player_hosts::AlertChannels,
    session: OnceLock<ee_sim::world::game_hooks::GameSession>,
    /// Taken after the frame gate, for one access of the World each time. A callback that comes back to the World on the
    /// same thread reaches the store's borrow check instead of waiting for itself.
    #[cfg(not(test))]
    world: ReentrantMutex<Locked>,
    #[cfg(test)]
    world: Option<ReentrantMutex<Locked>>,
    /// Whether the World has a team, for the server, which asks while it holds its send lock. Only [`Self::locked_edit`]
    /// writes it.
    has_teams: AtomicBool,
    #[cfg(not(test))]
    pub(super) shared: std::sync::Arc<ee_sim::world::game_hooks::SharedWorld>,
    #[cfg(test)]
    shared: Option<std::sync::Arc<ee_sim::world::game_hooks::SharedWorld>>,
    enforce_guard: AtomicBool,
}

impl std::fmt::Debug for WorldCell {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Formatting the UI during a callback must never borrow the arena.
        f.debug_struct("WorldCell").field("lock_ready", &LOCK_READY.load(Ordering::Relaxed)).finish_non_exhaustive()
    }
}

impl WorldCell {
    pub(crate) fn install_physics(&self, worker: &std::sync::Arc<crate::physics::EePhysicsObject>) {
        assert!(std::ptr::eq(self, worker.owner));
        assert!(std::sync::Arc::ptr_eq(&self.shared(), &worker.shared));
        let mut slot = self.physics.lock().unwrap();
        assert!(slot.is_none(), "session already has a physics worker");
        *slot = Some(worker.clone());
    }

    pub(crate) fn detach_physics(&self, worker: &std::sync::Arc<crate::physics::EePhysicsObject>) {
        let mut slot = self.physics.lock().unwrap();
        if slot.as_ref().is_some_and(|current| std::sync::Arc::ptr_eq(current, worker)) {
            *slot = None;
        }
    }

    pub(crate) fn try_physics(&self) -> Option<crate::physics::Physics> {
        self.physics.lock().unwrap().clone().map(crate::physics::Physics::from_worker)
    }

    pub(crate) fn physics(&self) -> crate::physics::Physics {
        self.try_physics().expect("live session physics worker")
    }

    /// The version and the checksum other machines are compared with.
    pub(crate) fn build_identity(&self) -> &crate::gamecpp::entry::BuildIdentity {
        self.build.get().unwrap_or(crate::gamecpp::entry::UNSUMMED_IDENTITY)
    }

    pub(crate) fn set_build_identity(&self, build: crate::gamecpp::entry::BuildIdentity) {
        assert!(self.build.set(build).is_ok(), "the network starts once a session");
    }

    pub(crate) fn route_dialog(&self, key: Option<usize>, id: ee_sim::scenario::round::DialogId) {
        *self.dialog.lock().unwrap() = key.map(|key| (key, id));
    }

    pub(crate) fn dialog_for(&self, key: usize) -> Option<ee_sim::scenario::round::DialogId> {
        self.dialog.lock().unwrap().filter(|(current, _)| key == *current).map(|(_, id)| id)
    }

    /// The World has the game's records itself. Only the options stay here.
    #[cfg(not(test))]
    pub(super) fn publication(&self) -> ee_sim::world::view::PublishedWorld {
        use crate::gamecpp::records;
        use ee_sim::world::view::{HeaderReaders, PublishedWorld};
        static READERS: HeaderReaders = HeaderReaders {
            game_options: |owner| records::world_options(records::world_handle(owner)),
            lobby_options: records::lobby_options,
        };
        PublishedWorld::host(&READERS)
    }

    #[cfg(not(test))]
    pub(super) fn publish(&self) -> ee_sim::world::game_hooks::GameSession {
        self.session
            .get_or_init(|| {
                let records = self.publication();
                self.update(Location::caller(), |world| ee_sim::world::game_hooks::GameSession::publish(world, records))
            })
            .clone()
    }

    pub(crate) fn graphics(&self) -> std::sync::Arc<ee_render::renderer::system::Graphics> {
        self.graphics_run.retain()
    }

    pub(super) fn new(graphics: std::sync::Arc<ee_render::renderer::system::Graphics>) -> Self {
        #[cfg(not(test))]
        let world = owned_world(&graphics);
        #[cfg(not(test))]
        let shared = world.shared();
        Self {
            #[cfg(not(test))]
            llm: Default::default(),
            camera: graphics.media().camera.clone(),
            graphics_run: crate::graphics_owner::RunGraphics::new(graphics),
            voices: Default::default(),
            physics: Default::default(),
            dialog: Default::default(),
            ghost_section: Default::default(),
            ui: Default::default(),
            preload: Default::default(),
            farms: Default::default(),
            minimap: Default::default(),
            status: Default::default(),
            present: Default::default(),
            build: OnceLock::new(),
            cheats: Default::default(),
            game_timer: Default::default(),
            order_capture: Default::default(),
            lobby_lock: ee_base::ts::ReadWriteLock::new(),
            #[cfg(not(test))]
            alerts: Default::default(),
            terrain_views: Default::default(),
            frame_lists: Default::default(),
            picker: Default::default(),
            session: OnceLock::new(),
            #[cfg(not(test))]
            shared,
            #[cfg(test)]
            shared: None,
            // A new World has no teams.
            has_teams: AtomicBool::new(false),
            #[cfg(not(test))]
            world: Locked::new(world),
            #[cfg(test)]
            world: None,
            enforce_guard: AtomicBool::new(false),
        }
    }

    #[cfg(test)]
    pub(crate) fn isolated() -> Self {
        let graphics = crate::graphics_owner::start();
        let world = World::with_render_resources(graphics.media().camera.targets.clone());
        let access = WorldStore::new(world);
        let shared = access.shared();
        Self {
            voices: Default::default(),
            physics: Default::default(),
            dialog: Default::default(),
            ghost_section: Default::default(),
            ui: Default::default(),
            preload: Default::default(),
            farms: Default::default(),
            minimap: Default::default(),
            status: Default::default(),
            present: Default::default(),
            build: OnceLock::new(),
            cheats: Default::default(),
            game_timer: Default::default(),
            order_capture: Default::default(),
            lobby_lock: ee_base::ts::ReadWriteLock::new(),
            terrain_views: Default::default(),
            frame_lists: Default::default(),
            picker: Default::default(),
            session: OnceLock::new(),
            camera: graphics.media().camera.clone(),
            graphics_run: crate::graphics_owner::RunGraphics::new(graphics),
            has_teams: AtomicBool::new(false),
            world: Some(Locked::new(access)),
            shared: Some(shared),
            enforce_guard: AtomicBool::new(false),
        }
    }
}

// Process-level synchronization also covers engine startup and teardown.
// Taking a gate must never create or select a simulation session.
static GATE: std::sync::LazyLock<RwGate> = std::sync::LazyLock::new(RwGate::new);
static LOCK_READY: AtomicBool = AtomicBool::new(false);

#[cfg(test)]
static WORLD: OnceLock<WorldCell> = OnceLock::new();

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
struct LockCounts {
    reads: u32,
    writing: bool,
}

thread_local! {
    static IN_RENDER_DRAW_PASS: Cell<bool> = const { Cell::new(false) };
    static COUNTS: Cell<LockCounts> = const { Cell::new(LockCounts { reads: 0, writing: false }) };
    /// The edits this thread runs that were entered through the gate.
    static GATED_EDITS: Cell<u32> = const { Cell::new(0) };
    #[cfg(test)]
    static TEST_READY: Cell<bool> = const { Cell::new(false) };
    #[cfg(test)]
    static TEST_ENFORCE_OVERRIDE: Cell<Option<bool>> = const { Cell::new(None) };
}

#[cfg(test)]
pub(crate) fn cell() -> &'static WorldCell {
    WORLD.get_or_init(|| WorldCell::new(crate::graphics_owner::start()))
}

#[cfg(test)]
pub fn shared() -> std::sync::Arc<ee_sim::world::game_hooks::SharedWorld> {
    cell().shared()
}

impl WorldCell {
    /// Change the player slots of this session's World, and what the network's threads see of them.
    pub(crate) fn edit_roster<R>(
        &self,
        edit: impl FnOnce(&mut crate::rts::roster::Roster<'_>) -> R,
        world: &mut World,
    ) -> R {
        self.present.edit(&mut world.rts_record, edit)
    }

    /// Session identity remains available even during reentrant callbacks.
    #[cfg(not(test))]
    pub(crate) fn shared(&self) -> std::sync::Arc<ee_sim::world::game_hooks::SharedWorld> {
        self.shared.clone()
    }

    #[cfg(test)]
    pub(crate) fn shared(&self) -> std::sync::Arc<ee_sim::world::game_hooks::SharedWorld> {
        match &self.shared {
            Some(shared) => shared.clone(),
            None => ee_sim::world::game_hooks::test_shared(),
        }
    }
}

/// The gate works on this thread of a test, as in the game, until the guard drops.
#[cfg(test)]
pub(crate) fn ready_on_this_thread() -> impl Drop {
    struct Ready;
    impl Drop for Ready {
        fn drop(&mut self) {
            TEST_READY.with(|ready| ready.set(false));
        }
    }
    TEST_READY.with(|ready| ready.set(true));
    Ready
}

/// Marks whether `gWorld`'s lock lifecycle has been initialized (`RTSWorld::RTSWorld`).
pub fn mark_lock_ready(ready: bool) {
    LOCK_READY.store(ready, Ordering::Release);
}

/// Returns whether `gWorld`'s lock lifecycle has been initialized.
pub fn is_lock_ready() -> bool {
    #[cfg(test)]
    if TEST_READY.with(Cell::get) {
        return true;
    }
    LOCK_READY.load(Ordering::Acquire)
}

/// Enables or disables debug-build enforcement that every [`with_world`] / [`with_world_mut`] hook
/// runs on a thread already holding a [`WorldCell`] read or write guard.
pub fn set_enforce_guard(owner: &WorldCell, enforce: bool) {
    owner.enforce_guard.store(enforce, Ordering::Release);
}

fn guard_enforced(owner: &WorldCell) -> bool {
    #[cfg(test)]
    if let Some(override_val) = TEST_ENFORCE_OVERRIDE.with(Cell::get) {
        return override_val;
    }
    owner.enforce_guard.load(Ordering::Acquire)
}

/// Acquires a shared read guard on [`WorldCell`] for the calling thread.
///
/// Re-entrant on threads that already hold a read guard or a write guard (incrementing the
/// per-thread read count without re-entering [`RwGate`], avoiding writer-starvation and
/// read-under-write deadlocks).
pub fn read_lock() {
    let c = COUNTS.with(Cell::get);
    if !c.writing && c.reads == 0 {
        GATE.enter_read();
        COUNTS.with(|slot| slot.set(LockCounts { reads: 1, writing: false }));
    } else {
        COUNTS.with(|slot| slot.set(LockCounts { reads: c.reads + 1, writing: c.writing }));
    }
}

/// Attempts to acquire a shared read guard on [`WorldCell`] without blocking.
///
/// Returns `true` (with one read guard acquired that must be paired with [`read_unlock`]) if no
/// writer is active or waiting on a fresh reader batch; returns `false` without blocking otherwise.
pub fn try_read_lock() -> bool {
    let c = COUNTS.with(Cell::get);
    if !c.writing && c.reads == 0 {
        if !GATE.try_enter_read() {
            return false;
        }
        COUNTS.with(|slot| slot.set(LockCounts { reads: 1, writing: false }));
        true
    } else {
        COUNTS.with(|slot| slot.set(LockCounts { reads: c.reads + 1, writing: c.writing }));
        true
    }
}

impl WorldCell {
    /// Returns whether [`World`] had at least one team after its last edit, so `sv_send_thread` never blocks on
    /// [`WorldCell`] while holding `send_ct_lock`.
    #[cfg(not(test))]
    pub(crate) fn has_teams(&self) -> bool {
        self.has_teams.load(Ordering::Acquire)
    }
    #[cfg(test)]
    pub(crate) fn has_teams(&self) -> bool {
        match &self.world {
            Some(_) => self.has_teams.load(Ordering::Acquire),
            None => self.inspect(Location::caller(), World::has_teams),
        }
    }
}

/// Test-build [`has_teams`] reading the thread-local fallback [`World`].
#[cfg(test)]
pub fn has_teams() -> bool {
    with_world(World::has_teams)
}

/// Releases one shared read guard on [`WorldCell`] for the calling thread.
pub fn read_unlock() {
    let c = COUNTS.with(Cell::get);
    assert!(c.reads > 0, "WorldCell::read_unlock called without matching read_lock");
    if c.writing || c.reads > 1 {
        COUNTS.with(|slot| slot.set(LockCounts { reads: c.reads - 1, writing: c.writing }));
    } else {
        COUNTS.with(|slot| slot.set(LockCounts { reads: 0, writing: false }));
        GATE.leave_read();
    }
}

/// Acquires an exclusive write guard on [`WorldCell`] for the calling thread.
pub fn write_lock() {
    let c = COUNTS.with(Cell::get);
    assert!(!c.writing, "attempted recursive WorldCell::write_lock on same thread");
    assert!(c.reads == 0, "attempted WorldCell::write_lock while holding WorldCell::read_lock on same thread");
    GATE.enter_write();
    COUNTS.with(|slot| slot.set(LockCounts { reads: 0, writing: true }));
}

/// Marks an edit entered with the gate held. The edit keeps the World itself locked, so letting the gate go inside it
/// lets no other thread in: that thread passes the gate, waits for the World, and this one never gets the gate back.
struct GatedEdit(bool);

impl GatedEdit {
    fn enter() -> Self {
        let gated = is_locked_on_current_thread();
        GATED_EDITS.set(GATED_EDITS.get() + u32::from(gated));
        Self(gated)
    }
}

impl Drop for GatedEdit {
    fn drop(&mut self) {
        GATED_EDITS.set(GATED_EDITS.get() - u32::from(self.0));
    }
}

/// Releases the exclusive write guard on [`WorldCell`] for the calling thread. Never inside an edit: code that must
/// let another thread have the World takes a [`ReleasedWorld`].
pub fn write_unlock() {
    assert_eq!(GATED_EDITS.get(), 0, "WorldCell::write_unlock called inside an edit of the World");
    let c = COUNTS.with(Cell::get);
    assert!(c.writing, "WorldCell::write_unlock called without matching write_lock");
    assert!(c.reads == 0, "WorldCell::write_unlock called while nested read_lock is still held");
    COUNTS.with(|slot| slot.set(LockCounts { reads: 0, writing: false }));
    GATE.leave_write();
}

/// Returns `(read_depth, write_depth)` held on [`WorldCell`] by the calling thread.
pub fn held_depths() -> (i32, i32) {
    let c = COUNTS.with(Cell::get);
    (c.reads as i32, i32::from(c.writing))
}

/// Returns whether the calling thread currently holds a read or write guard on [`WorldCell`].
pub fn is_locked_on_current_thread() -> bool {
    let c = COUNTS.with(Cell::get);
    c.writing || c.reads > 0
}

/// Thread-bound access to the published game records. The token and all views
/// borrowed from it expire before the corresponding lock can be released.
pub(crate) struct WorldScope<'w> {
    pub(crate) owner: Option<&'static WorldCell>,
    token: ee_sim::world::WorldRead<'w>,
    _guard: Option<AccessMode>,
}

enum AccessMode {
    Reader,
    Writer,
}

impl Drop for AccessMode {
    fn drop(&mut self) {
        match self {
            Self::Reader => read_unlock(),
            Self::Writer => write_unlock(),
        }
    }
}

impl WorldScope<'static> {
    /// Hold only the synchronization gate. No publication or arena is opened.
    pub(crate) fn write_guard() -> Self {
        let guard = (is_lock_ready() && !is_locked_on_current_thread()).then(|| {
            write_lock();
            AccessMode::Writer
        });
        Self { owner: None, token: ee_sim::world::WorldRead::unpublished(), _guard: guard }
    }
    pub(crate) fn read_guard() -> Self {
        let guard = is_lock_ready().then(|| {
            read_lock();
            AccessMode::Reader
        });
        Self { owner: None, token: ee_sim::world::WorldRead::unpublished(), _guard: guard }
    }
    #[cfg(test)]
    pub(crate) fn read() -> Self {
        Self::read_if(is_lock_ready())
    }

    #[cfg(test)]
    fn read_if(ready: bool) -> Self {
        let guard = ready.then(|| {
            read_lock();
            AccessMode::Reader
        });
        Self::new(guard)
    }

    #[cfg(test)]
    pub(crate) fn write() -> Self {
        Self::write_if(is_lock_ready())
    }

    #[cfg(test)]
    fn write_if(ready: bool) -> Self {
        let guard = ready.then(|| {
            write_lock();
            AccessMode::Writer
        });
        Self::new(guard)
    }

    #[cfg(test)]
    fn new(guard: Option<AccessMode>) -> Self {
        Self::for_owner(Some(cell()), guard)
    }

    pub(crate) fn write_session(owner: &'static WorldCell) -> Self {
        let guard = is_lock_ready().then(|| {
            write_lock();
            AccessMode::Writer
        });
        Self::for_owner(Some(owner), guard)
    }

    /// The gate for a thread whose owner may close while it waits: None then, also for a thread that has the gate.
    fn write_guard_until(closing: &Closing) -> Option<Self> {
        let guard = (is_lock_ready() && !is_locked_on_current_thread()).then(|| {
            let entered = GATE.enter_write_until(&closing.0);
            entered.then(|| {
                COUNTS.with(|slot| slot.set(LockCounts { reads: 0, writing: true }));
                AccessMode::Writer
            })
        });
        Self::unless_closed(closing, guard)
    }

    /// [`Self::write_guard_until`] for a read.
    fn read_guard_until(closing: &Closing) -> Option<Self> {
        let guard = (is_lock_ready() && !is_locked_on_current_thread()).then(|| {
            let entered = GATE.enter_read_until(&closing.0);
            entered.then(|| {
                COUNTS.with(|slot| slot.set(LockCounts { reads: 1, writing: false }));
                AccessMode::Reader
            })
        });
        Self::unless_closed(closing, guard)
    }

    /// `guard`: None when no gate is needed, `Some(None)` when it was refused.
    fn unless_closed(closing: &Closing, guard: Option<Option<AccessMode>>) -> Option<Self> {
        if closing.is_closed() {
            return None;
        }
        let guard = match guard {
            Some(entered) => Some(entered?),
            None => None,
        };
        Some(Self { owner: None, token: ee_sim::world::WorldRead::unpublished(), _guard: guard })
    }

    /// The gate for a thread that must not wait for its holder.
    pub(crate) fn try_write_guard() -> Option<Self> {
        if !is_lock_ready() || is_locked_on_current_thread() || !GATE.try_enter_write() {
            return None;
        }
        COUNTS.with(|slot| slot.set(LockCounts { reads: 0, writing: true }));
        let guard = Some(AccessMode::Writer);
        Some(Self { owner: None, token: ee_sim::world::WorldRead::unpublished(), _guard: guard })
    }

    pub(crate) fn read_session(owner: &'static WorldCell) -> Self {
        let guard = is_lock_ready().then(|| {
            read_lock();
            AccessMode::Reader
        });
        Self::for_owner(Some(owner), guard)
    }

    pub(crate) fn session(owner: &'static WorldCell) -> Self {
        Self::for_owner(Some(owner), None)
    }

    fn for_owner(owner: Option<&'static WorldCell>, guard: Option<AccessMode>) -> Self {
        use ee_sim::world::WorldRead;
        #[cfg(not(test))]
        let (token, owner) = if let Some(owner) = owner {
            // Each read enters through the host, which checks the gate.
            (WorldRead::from_host(owner), Some(owner))
        } else {
            (WorldRead::unpublished(), None)
        };
        #[cfg(test)]
        let (token, owner) = {
            let owner = owner.unwrap_or_else(cell);
            (WorldRead::unpublished_for(owner), Some(owner))
        };
        Self { token, owner, _guard: guard }
    }
}

impl<'w> WorldScope<'w> {
    /// Output callbacks can keep the publication and shared resources across
    /// mutations. Resolve live unit handles through the supplied world.
    pub(crate) fn outputs(world: &World) -> WorldScope<'static> {
        WorldScope { token: ee_sim::world::WorldRead::for_outputs(world), owner: None, _guard: None }
    }
    pub(crate) fn borrowed(world: &'w World, owner: Option<&'static WorldCell>) -> Self {
        Self { token: ee_sim::world::WorldRead::borrowed(world), owner, _guard: None }
    }

    pub(crate) fn apply<R>(&self, body: impl FnOnce(&Self) -> R) -> R {
        body(self)
    }
    pub(crate) fn token(&self) -> &ee_sim::world::WorldRead<'_> {
        &self.token
    }

    pub(crate) fn header(&self) -> Option<ee_sim::world::Header> {
        self.token.header()
    }
    /// The published header of `world`, the World of this scope.
    pub(crate) fn view_in<'a>(&self, world: &'a World) -> Option<ee_sim::world::WorldView<'a>> {
        self.token.view_in(world)
    }
}

/// RAII guard marking Graphics Passes 1–3 (`scene_starting`, `render_scene`, `frame_done`), during
/// which the graphics thread holds no [`World`] lock and must never read [`World`].
pub struct RenderDrawPassGuard {
    prev: bool,
}

impl Drop for RenderDrawPassGuard {
    fn drop(&mut self) {
        let prev = self.prev;
        IN_RENDER_DRAW_PASS.with(|c| c.set(prev));
    }
}

/// Marks the current thread as executing Graphics Passes 1–3 until the returned guard drops.
pub fn enter_render_draw_pass() -> RenderDrawPassGuard {
    let prev = IN_RENDER_DRAW_PASS.with(|c| {
        let old = c.get();
        c.set(true);
        old
    });
    RenderDrawPassGuard { prev }
}

fn in_render_draw_pass() -> bool {
    IN_RENDER_DRAW_PASS.with(Cell::get)
}

/// A World this thread is not holding. Only [`Self::command`] lends the World, and it borrows this value mutably for
/// as long as the edit lasts. Code that waits for a thread that needs the World itself (the physics' last tick, the
/// network's workers, the media loader) takes a `&mut ReleasedWorld`, so calling it from inside an edit does not
/// compile.
pub struct ReleasedWorld<'a>(&'a WorldCell);

impl<'a> ReleasedWorld<'a> {
    pub(crate) fn new(owner: &'a WorldCell) -> Self {
        assert!(!is_locked_on_current_thread(), "this thread still holds the World");
        Self(owner)
    }

    #[track_caller]
    pub(crate) fn command<R>(&mut self, edit: impl FnOnce(&mut World) -> R) -> R {
        self.0.command(edit)
    }
}

impl WorldCell {
    #[cfg_attr(test, allow(dead_code))]
    pub(crate) fn can_pump_events(&self) -> bool {
        !self.store().is_owned_by_current_thread()
    }

    /// A worker command holds the gate only until its world edit is complete.
    #[track_caller]
    pub fn command<R>(&self, edit: impl FnOnce(&mut World) -> R) -> R {
        let _guard = (is_lock_ready() && !is_locked_on_current_thread()).then(WorldScope::write_guard);
        self.update(Location::caller(), edit)
    }

    /// [`Self::command`] for a thread whose owner may close and wait for it with the World held. None, and no edit, once
    /// `closing` is set.
    #[track_caller]
    pub(crate) fn command_until<R>(&self, closing: &Closing, edit: impl FnOnce(&mut World) -> R) -> Option<R> {
        let _gate = WorldScope::write_guard_until(closing)?;
        Some(self.update(Location::caller(), edit))
    }

    /// [`Self::command_until`] for a read.
    #[track_caller]
    pub(crate) fn inspect_until<R>(&self, closing: &Closing, read: impl FnOnce(&World) -> R) -> Option<R> {
        let _gate = WorldScope::read_guard_until(closing)?;
        Some(self.inspect(Location::caller(), read))
    }

    fn check_access(&self, caller: &'static Location<'static>) {
        debug_assert!(
            !in_render_draw_pass(),
            "Graphics Passes 1-3 (unlocked draw) entered World at {caller}; snapshot draw facts in Pass 0 instead"
        );
        debug_assert!(
            !guard_enforced(self) || is_locked_on_current_thread(),
            "entered World hook without holding WorldCell read or write guard at {caller}"
        );
    }

    #[cfg(not(test))]
    pub(crate) fn inspect<R>(&self, caller: &'static Location<'static>, f: impl FnOnce(&World) -> R) -> R {
        self.check_access(caller);
        self.world.lock().read_at(caller, f)
    }

    #[cfg(test)]
    pub(crate) fn inspect<R>(&self, caller: &'static Location<'static>, f: impl FnOnce(&World) -> R) -> R {
        self.check_access(caller);
        match &self.world {
            Some(world) => world.lock().read_at(caller, f),
            None => ee_sim::world::game_hooks::with_world_at(caller, f),
        }
    }

    pub(crate) fn update<R>(&self, caller: &'static Location<'static>, f: impl FnOnce(&mut World) -> R) -> R {
        self.check_access(caller);
        #[cfg(test)]
        if self.world.is_none() {
            return self.update_fixture(caller, f);
        }
        let edit = |world: &mut World| {
            self.camera.refresh(&mut world.camera);
            let result = f(world);
            crate::gamecpp::game_actions_cpp_host::finish_releases(world);
            self.minimap.note(world);
            self.status.note(world);
            self.present.note(world);
            debug_assert!(self.present.follows(&world.rts_record), "the roster changed without its mask at {caller}");
            result
        };
        let (result, batch) = crate::gamecpp::net::before_local_delivery(|| self.locked_edit(caller, edit));
        self.dispatch_free(batch);
        result
    }
}

#[path = "simulation_chat.rs"]
mod chat;

struct PendingOutputs {
    outputs: Vec<ee_sim::world::outputs::Output>,
    transport: Option<FarmTransport>,
}

impl WorldCell {
    fn store(&self) -> &ReentrantMutex<Locked> {
        #[cfg(not(test))]
        return &self.world;
        #[cfg(test)]
        self.world.as_ref().expect("installed world")
    }

    /// The one place that lends the World for an edit. Outputs that are ready get their network route while the lock is
    /// still held, and are for the caller to deliver after it. Farm orders that this edit delivered go to the network
    /// first, with the lock free.
    fn locked_edit<R>(
        &self,
        caller: &'static Location<'static>,
        edit: impl FnOnce(&mut World) -> R,
    ) -> (R, Option<PendingOutputs>) {
        let _edit = GatedEdit::enter();
        let mut store = self.store().lock();
        let (result, outputs) = store.write_at(caller, |world| {
            // an edit that unwound may have left some
            store.replants.borrow_mut().clear();
            let result = edit(world);
            self.has_teams.store(world.has_teams(), Ordering::Release);
            (result, world.take_outputs())
        });
        let transport = outputs.as_deref().and_then(|outputs| self.transport_for(outputs));
        let replants = store.replants.take();
        if !replants.is_empty() {
            drop(store);
            self.assert_free();
            for (transport, unit_id) in replants {
                transport.propose_replant(unit_id);
            }
            store = self.store().lock();
        }
        let ready = outputs.and_then(|outputs| store.ready_outputs(outputs));
        (result, ready.map(|outputs| PendingOutputs { outputs, transport }))
    }

    /// The network's code may wait for another thread, so none of it runs while this thread holds the World's lock.
    fn assert_free(&self) {
        debug_assert!(!self.store().is_owned_by_current_thread(), "the network called with the World locked");
    }

    fn routed(&self, outputs: Vec<ee_sim::world::outputs::Output>) -> PendingOutputs {
        PendingOutputs { transport: self.transport_for(&outputs), outputs }
    }

    /// Deliver what an edit returned.
    fn dispatch_free(&self, batch: Option<PendingOutputs>) {
        let Some(batch) = batch else { return };
        self.assert_free();
        self.dispatch_outputs(batch);
    }

    /// Group owned notifications across a bounded set of physics edits.
    /// Outputs tied to live records or active network routes flush the
    /// pending prefix during the producing edit, before those links expire.
    #[track_caller]
    pub(crate) fn defer_outputs<R>(&self, run: impl FnOnce() -> R) -> R {
        /// Ends the phase on every way out. What still waits then goes with it, and not into a later tick.
        struct Phase<'a>(&'a ReentrantMutex<Locked>);
        impl Drop for Phase<'_> {
            fn drop(&mut self) {
                self.0.lock().end_phase();
            }
        }
        self.check_access(Location::caller());
        #[cfg(test)]
        if self.world.is_none() {
            return run();
        }
        if !self.store().lock().begin_phase() {
            return run();
        }
        let phase = Phase(self.store());
        let result = run();
        loop {
            // Replant is always a barrier and goes through transport_for.
            let waiting = phase.0.lock().waiting_outputs();
            let Some(outputs) = waiting else { return result };
            self.dispatch_free(Some(PendingOutputs { outputs, transport: None }));
        }
    }

    /// Only the thread-local fixture needs a separate dispatch path.
    #[cfg(test)]
    fn update_fixture<R>(&self, caller: &'static Location<'static>, f: impl FnOnce(&mut World) -> R) -> R {
        let mut pending = None;
        let result = ee_sim::world::game_hooks::with_world_mut_at(caller, |world| {
            let result = f(world);
            if let Some(outputs) = world.take_outputs() {
                pending = Some(PendingOutputs { transport: self.transport_for(&outputs), outputs });
            }
            result
        });
        if let Some(batch) = pending {
            self.dispatch_outputs(batch);
        }
        result
    }

    fn transport_for(&self, outputs: &[ee_sim::world::outputs::Output]) -> Option<FarmTransport> {
        use ee_sim::world::outputs::Output;
        if outputs.iter().any(|o| matches!(o, Output::ProposeReplant { .. })) {
            self.farms.capture()
        } else {
            None
        }
    }

    fn dispatch_outputs(&self, batch: PendingOutputs) {
        self.update(Location::caller(), |world| self.dispatch_in(batch, world))
    }

    fn dispatch_in(&self, batch: PendingOutputs, sim_world: &mut ee_sim::World) {
        #[cfg(not(test))]
        use ee_render::gfx::{effect_reads::EffectScope, sim_effects::RenderEffects};
        use ee_sim::world::outputs::Output;
        for output in batch.outputs {
            match output {
                #[cfg(not(test))]
                Output::Llm(request) => self.llm.dispatch(request),
                #[cfg(test)]
                Output::Llm(_) => {}
                #[cfg(not(test))]
                Output::Effect { request, reserved } => {
                    let graphics = self.graphics();
                    let token = EffectScope {
                        graphics: &graphics,
                        world: &ee_sim::world::WorldRead::for_outputs(sim_world),
                        session: self.shared.effect_resources(),
                    };
                    RenderEffects::create(token, &request, reserved, sim_world);
                }
                #[cfg(not(test))]
                Output::AreaIcon(icon) => {
                    let graphics = self.graphics();
                    let token = EffectScope {
                        graphics: &graphics,
                        world: &ee_sim::world::WorldRead::for_outputs(sim_world),
                        session: self.shared.effect_resources(),
                    };
                    RenderEffects::create_icon(token, icon, sim_world);
                }
                Output::Contagion(event) => {
                    use ee_sim::world::outputs::ContagionEvent;
                    let (op, id, value, x, y) = match event {
                        ContagionEvent::Helper(e) => (e.tag, e.unit, e.result, e.x, e.y),
                        ContagionEvent::Damage { id, damage } => (7, id as i32, damage, 0., 0.),
                        ContagionEvent::Infect { id } => (8, id as i32, 0, 0., 0.),
                        ContagionEvent::Cure { id } => (9, id as i32, 0, 0., 0.),
                    };
                    self.order_capture.contagion_event(op, id, value, x, y);
                }
                #[cfg(not(test))]
                Output::FinishFire(handle) => {
                    use ee_render::gfx::effect_state::EE_GFX_EFFECT_KIND_DAMAGED;
                    if let Some(effects) = crate::gamecpp::fx_world::current(sim_world) {
                        match effects.kind(handle.0) {
                            Some(EE_GFX_EFFECT_KIND_DAMAGED) => effects.finish_damaged(handle.0),
                            Some(_) => effects.destroy(handle.0),
                            None => {}
                        }
                    }
                }
                #[cfg(not(test))]
                Output::DestroyEffect(handle) => {
                    if let Some(effects) = crate::gamecpp::fx_world::current(sim_world) {
                        effects.destroy(handle.0);
                    }
                }
                #[cfg(not(test))]
                Output::PlayerAlert(alert) => self.alerts.deliver(alert, &mut sim_world.minimap),
                #[cfg(test)]
                Output::Effect { .. }
                | Output::AreaIcon(_)
                | Output::FinishFire(_)
                | Output::DestroyEffect(_)
                | Output::PlayerAlert(_) => {}
                Output::PlayerDeparture { slot, player } => {
                    crate::gamecpp::world::publish_departure(self, slot, player, sim_world);
                }
                Output::ResultAnnouncement { won, name } => self.announce_result(won, &name),
                Output::Insurance { colour, resource, shown } => self.announce_insurance(colour, resource, shown),
                Output::Adaptation { colour, name, acquired } => self.announce_adaptation(colour, &name, acquired),
                Output::Audio(request) => self.voices.deliver(&self.shared().sounds, request),
                Output::OrderMedia(request) => {
                    crate::gamecpp::calamity_objects::present_order(self, request, sim_world)
                }
                Output::ObserveOrder(observation) => {
                    crate::gamecpp::calamity_capture::observe_order(self, observation, sim_world)
                }
                Output::ObserveCalamity(cast) => crate::gamecpp::calamity_capture::observe_cast(self, cast, sim_world),
                Output::Ui(post) => self.ui.deliver(post),
                Output::Preload(post) => self.preload.post_media(post),
                Output::GraphicMedia(request) => {
                    crate::preload_media::graphic_request(&self.shared().graphics, request.row, request.load);
                }
                Output::SoundMedia { handle, load } => {
                    // A device failure affects playback only. The loader accounts
                    // for the failed reference until the matching release.
                    let _ = crate::preload_media::sound_media(
                        &self.shared().sounds,
                        ee_sim::world::unit_class_fields::SoundObjectHandle::from_raw(handle),
                        load,
                    );
                }
                #[cfg(test)]
                Output::ScenarioFade { .. }
                | Output::ScenarioDialog { .. }
                | Output::ScenarioGraphic(_)
                | Output::ScenarioCamera(_)
                | Output::ScenarioEffectTrace(_)
                | Output::Cinematic(_)
                | Output::ScenarioWeather(_)
                | Output::ScenarioNotice(_) => {}
                #[cfg(not(test))]
                Output::ScenarioWeather(change) => crate::gamecpp::weather::project_weather(change, sim_world),
                #[cfg(not(test))]
                Output::ScenarioNotice(notice) => crate::gamecpp::scenario_world::present_notice(notice, sim_world),
                #[cfg(not(test))]
                Output::Cinematic(cue) => crate::gamecpp::scenario_host::present_cinematic(cue, sim_world),
                #[cfg(not(test))]
                Output::ScenarioEffectTrace(payload) => crate::gamecpp::scenario_host::capture_effect(self, payload),
                #[cfg(not(test))]
                Output::ScenarioDialog { id, message } => {
                    let key = crate::ui_runtime::ui_objects::post_dialog(self, *message);
                    self.route_dialog(key, id);
                }
                #[cfg(not(test))]
                Output::ScenarioGraphic(action) => {
                    crate::gamecpp::scenario_host::present_graphic(&self.shared.environment, action, sim_world)
                }
                #[cfg(not(test))]
                Output::ScenarioCamera(command) => {
                    crate::gamecpp::scenario_host::present_camera(self, command, sim_world)
                }
                #[cfg(not(test))]
                Output::ScenarioFade { visible, duration_ms } => {
                    crate::gamecpp::scenario_host::graphics_post(
                        if visible { 0x506 } else { 0x507 },
                        duration_ms as usize,
                    );
                }
                Output::ScenarioDisplay(text) => crate::gamecpp::server_direct::display_message(&text, false, true),
                Output::ScenarioChatLog { text, duration_ms } => {
                    crate::gamecpp::wstr::add_chat_line(
                        [0.0, 0.0, 0.0],
                        b"",
                        &text,
                        crate::menu::chat_log_ffi::ChatDuration::Fixed(duration_ms),
                        1,
                    );
                }
                Output::ScenarioSoundFile(path) => {
                    crate::gamecpp::startup::load_sound(&path, true);
                }
                Output::ScenarioSound(sound) => {
                    crate::preload_media::play_sound(
                        ee_sim::world::unit_class_fields::SoundObjectHandle::from_raw(sound.get()),
                        1.0,
                        0.0,
                        1.0,
                    );
                }
                Output::ShowEpochName => crate::tech_tree::host::show_epoch_name(),
                Output::TechMedia(ee_sim::tech::node_media::Media::Button { asset, load }) => {
                    asset.apply(load);
                }
                Output::TechMedia(ee_sim::tech::node_media::Media::Sleep) => ee_base::plat_core::time::sleep(1),
                Output::RefreshGroup => {
                    if crate::ui_runtime::ui_objects::main_game_word() != 0 {
                        crate::gamecpp::records::with_main_form(|r| r.mRefreshGroup = true);
                    }
                }
                Output::WonderStarted { player, name_id } => {
                    crate::gamecpp::unit_ai_host::wonder_started_chat(&player, name_id)
                }
                Output::ProposeReplant { unit_id } => {
                    if let Some(sender) = &batch.transport {
                        // Local recording calls filter_player_input synchronously, which enters the World.
                        self.store().lock().replants.borrow_mut().push((sender.clone(), unit_id));
                    }
                }
                Output::MayNotUnpack => {
                    crate::gamecpp::message::msg_chat_text(ee_sim::netmsg::bodies::ChatText::MayNotUnpack, true)
                }
                Output::UpdateJit => crate::gamecpp::msg_direct::ui_update_jit(),
                Output::SwapCamera(pair) => crate::physics::swap_camera(self, pair, sim_world),
                Output::SwapEffects(pair) => crate::physics::swap_effects(self, pair, sim_world),
                Output::GroupMarker(marker) => crate::gamecpp::message::group_marker(self, marker, sim_world),
                Output::ImprovementRejected(bytes) => crate::gamecpp::message::improvement_feedback(&bytes),
            }
        }
        // A concurrent reader may have released the last retired graphic
        // since table replacement even if this batch contained no media I/O.
        #[cfg(not(test))]
        crate::preload_media::release_retired(&self.shared.graphics);
    }
}

impl ee_sim::world::game_hooks::Host for WorldCell {
    fn session(&self) -> &std::sync::Arc<ee_sim::world::game_hooks::SharedWorld> {
        #[cfg(not(test))]
        return &self.shared;
        #[cfg(test)]
        self.shared.as_ref().expect("installed world")
    }
    fn read(&self, caller: &'static Location<'static>, read: &mut dyn FnMut(&World)) {
        self.check_access(caller);
        self.store().lock().read_at(caller, read);
    }
    fn present(&self, outputs: Vec<ee_sim::world::outputs::Output>, world: &mut World) {
        let ready = self.store().lock().ready_outputs(outputs);
        if let Some(outputs) = ready {
            self.dispatch_in(self.routed(outputs), world);
        }
    }
    fn present_waiting(&self, world: &mut World) {
        let waiting = self.store().lock().waiting_outputs();
        if let Some(outputs) = waiting {
            self.dispatch_in(self.routed(outputs), world);
        }
    }
}

impl ee_sim::world::game_hooks::TickHost for WorldCell {
    /// The World alone. [`Self::update`] also refreshes the camera and finishes releases, which would move work between
    /// the stages of a tick.
    fn commit(&self, caller: &'static Location<'static>, edit: &mut dyn FnMut(&mut World)) {
        self.check_access(caller);
        let ((), batch) = self.locked_edit(caller, edit);
        self.dispatch_free(batch);
    }
}

#[cfg(not(test))]
impl ee_sim::world::game_hooks::GameWorld for WorldCell {
    fn access(&self, caller: &'static Location<'static>) -> ee_sim::world::game_hooks::Access<'_> {
        self.check_access(caller);
        ee_sim::world::game_hooks::Access::Connected(self)
    }
}

#[cfg(test)]
impl ee_sim::world::game_hooks::GameWorld for WorldCell {
    fn access(&self, caller: &'static Location<'static>) -> ee_sim::world::game_hooks::Access<'_> {
        self.check_access(caller);
        if self.world.is_none() {
            return ee_sim::world::game_hooks::Access::Fixture;
        }
        ee_sim::world::game_hooks::Access::Connected(self)
    }
    fn read(&self, caller: &'static Location<'static>, f: &mut dyn FnMut(&World)) {
        self.inspect(caller, f);
    }
    fn write(&self, caller: &'static Location<'static>, f: &mut dyn FnMut(&mut World)) {
        self.update(caller, f);
    }
}

/// Runs `f` with shared read access to the game's [`World`].
#[cfg(test)]
#[track_caller]
pub fn with_world<R>(f: impl FnOnce(&World) -> R) -> R {
    cell().inspect(Location::caller(), f)
}

/// Runs `f` with exclusive mutable access to the game's [`World`].
#[cfg(test)]
#[track_caller]
pub fn with_world_mut<R>(f: impl FnOnce(&mut World) -> R) -> R {
    cell().update(Location::caller(), f)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Barrier};

    #[test]
    fn renderer_and_environment_use_their_own_sessions_catalogs() {
        let first = WorldCell::isolated();
        let second = WorldCell::isolated();
        for cell in [&first, &second] {
            let session = cell.shared();
            assert!(Arc::ptr_eq(&cell.camera.targets, &session.camera));
            assert!(std::ptr::eq(session.environment.graphics(), session.graphics.as_ref()));
            assert!(Arc::ptr_eq(session.environment.graphic_effects(), &session.graphic_effects));
            assert!(Arc::ptr_eq(&session.environment.areas, &session.areas));
        }
        assert!(!Arc::ptr_eq(&first.shared().graphics, &second.shared().graphics));
        assert!(!Arc::ptr_eq(&first.shared().camera, &second.shared().camera));
    }

    #[test]
    fn heap_units_require_a_leading_zero() {
        assert!(pool_off(Some(b"0")) && pool_off(Some(b"0x")) && !pool_off(Some(b"1")) && !pool_off(None));
        assert!(!pool_off(Some(b"")));
    }

    #[test]
    fn scoped_access_releases_only_its_own_locks_on_unwind() {
        let _inactive = WorldScope::write_if(false);
        assert_eq!(held_depths(), (0, 0));
        let result = std::panic::catch_unwind(|| {
            let _outer = WorldScope::write_if(true);
            let _reader = WorldScope::read_if(true);
            assert_eq!(held_depths(), (1, 1));
            panic!("leave the scope early");
        });
        assert!(result.is_err());
        assert_eq!(held_depths(), (0, 0));
    }

    struct ScopedEnforce(Option<bool>);
    impl ScopedEnforce {
        fn enable() -> Self {
            let prev = TEST_ENFORCE_OVERRIDE.with(|c| c.replace(Some(true)));
            Self(prev)
        }
    }
    impl Drop for ScopedEnforce {
        fn drop(&mut self) {
            let prev = self.0;
            TEST_ENFORCE_OVERRIDE.with(|c| c.set(prev));
        }
    }

    #[test]
    fn connected_and_standalone_media_keep_identical_upgrade_state() {
        use ee_sim::units::upgrade_media::{game, Request};
        use ee_sim::world::game_hooks::{GameWorld, WorldStore};
        fn exercise(owner: &dyn GameWorld) -> Vec<(i32, i32)> {
            let handle = owner.update(|w| w.register_upgrade(ee_sim::world::UnitClassUpgrade::new(None)));
            let mut results = Vec::new();
            for request in [
                Request::Load(0),
                Request::LoadButtons,
                Request::Load(0),
                Request::Unload,
                Request::UnloadButtons,
                Request::Unload,
            ] {
                owner.update(|world| game::player_media(owner, handle.raw_u64(), 0, request, world));
                results.push(owner.inspect(|w| {
                    let u = w.upgrade(handle).unwrap();
                    (u.fields.mMediaCount, u.fields.mButtonLoadCount)
                }));
            }
            owner.update(|world| game::destroy_upgrade(owner, handle.raw_u64(), world));
            assert!(owner.inspect(|w| w.upgrade(handle).is_none()));
            results
        }
        let cell = WorldCell::isolated();
        let actual = cell.defer_outputs(|| exercise(&cell));
        assert_eq!(actual, [(1, 0), (1, 1), (2, 1), (1, 1), (1, 0), (0, 0)]);
        assert_eq!(exercise(&WorldStore::default()), actual);
    }

    #[test]
    fn unavailable_device_sample_cannot_change_the_simulation_link() {
        let sim_world = &mut ee_sim::World::new();
        use ee_sim::units::{
            audio::SoundRecord,
            upgrade_media::{game, MediaSlot, Request},
        };
        use ee_sim::world::game_hooks::{GameWorld, WorldStore};
        fn exercise(owner: &dyn GameWorld, sim_world: &mut ee_sim::World) {
            let row = std::sync::Arc::new(SoundRecord::new(Default::default()));
            let slot = MediaSlot::AcknowledgeFirst;
            // This row exists in the session, with no corresponding game sample.
            let handle = owner.update(|world| {
                world.shared.sounds.replace(std::iter::once((
                    7,
                    std::sync::Arc::downgrade(&row),
                    b"missing.wav".as_slice(),
                )));
                let mut upgrade = ee_sim::world::UnitClassUpgrade::new(None);
                upgrade.links.set_media_slot(slot, 7);
                world.register_upgrade(upgrade)
            });
            for request in [Request::Load(0x7f), Request::Unload] {
                game::player_media(owner, handle.raw_u64(), 0, request, sim_world);
                assert_eq!(owner.inspect(|world| world.upgrade(handle).unwrap().links.media_slot(slot)), 7);
            }
            game::destroy_upgrade(owner, handle.raw_u64(), sim_world);
        }
        exercise(&WorldCell::isolated(), sim_world);
        exercise(&WorldStore::default(), sim_world);
    }

    #[test]
    fn delayed_detach_cannot_clear_another_worker_or_session() {
        use std::sync::Arc;
        fn worker(owner: &'static WorldCell) -> Arc<crate::physics::EePhysicsObject> {
            Arc::new(crate::physics::EePhysicsObject {
                owner,
                shared: owner.shared(),
                rts: Default::default(),
                members: Default::default(),
            })
        }
        let first = Box::leak(Box::new(WorldCell::isolated()));
        let other = Box::leak(Box::new(WorldCell::isolated()));
        let old = worker(first);
        let independent = worker(other);
        first.install_physics(&old);
        other.install_physics(&independent);
        let retained = first.physics();
        first.detach_physics(&old);
        assert!(first.try_physics().is_none());
        let replacement = worker(first);
        first.install_physics(&replacement);
        first.detach_physics(&old);
        retained.worker().members.mInputMessagesProcessed.set(7);
        assert_eq!(first.physics().worker().members.mInputMessagesProcessed.get(), 0);
        assert_eq!(other.physics().worker().members.mInputMessagesProcessed.get(), 0);
        assert!(std::ptr::eq(first.physics().worker(), replacement.as_ref()));
        assert!(std::ptr::eq(other.physics().worker(), independent.as_ref()));
        first.detach_physics(&replacement);
        other.detach_physics(&independent);
    }

    #[test]
    fn nested_notifications_drain_after_the_outer_operation() {
        let cell = WorldCell::isolated();
        let owner: &dyn ee_sim::world::game_hooks::GameWorld = &cell;
        let result = cell.defer_outputs(|| {
            assert!(!cell.store().lock().begin_phase());
            cell.defer_outputs(|| owner.update(World::note_tick));
            // A network record binds inside the producing edit.
            owner.update(|world| world.request_replant(8));
            owner.inspect(World::tick_count)
        });
        assert_eq!(result, 1);
        assert!(cell.store().lock().begin_phase());
        assert!(owner.update(World::take_outputs).is_none());
    }

    fn elsewhere<R: Send>(run: impl FnOnce() -> R + Send) -> R {
        std::thread::scope(|scope| scope.spawn(run).join().unwrap())
    }

    #[test]
    fn a_phase_belongs_to_its_thread_and_ends_when_it_unwinds() {
        use ee_sim::world::outputs::Output;
        let cell = WorldCell::isolated();
        let notice = |value| vec![Output::ImprovementRejected(vec![value])];
        let left = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            cell.defer_outputs(|| {
                assert!(cell.store().lock().ready_outputs(notice(1)).is_none());
                assert_eq!(elsewhere(|| cell.store().lock().ready_outputs(notice(8))), Some(notice(8)));
                assert_eq!(cell.store().lock().waiting_outputs(), Some(notice(1)));
                assert!(cell.store().lock().ready_outputs(notice(2)).is_none());
                panic!("leave the phase early");
            })
        }));
        assert!(left.is_err());
        assert_eq!(cell.store().lock().waiting_outputs(), None);
        assert_eq!(cell.store().lock().ready_outputs(notice(3)), Some(notice(3)));
    }

    #[test]
    fn other_threads_wait_for_the_world_but_not_for_its_teams_or_session() {
        use ee_sim::world::game_hooks::Host;
        let cell = WorldCell::isolated();
        let other = WorldCell::isolated();
        let caller = Location::caller();
        let form = |world: &mut World| ee_sim::app::teams_ffi::set_team_in(world, 0, &[1, 2]);
        let ((), batch) = cell.locked_edit(caller, |world| {
            form(world);
            assert!(!cell.has_teams());
            elsewhere(|| {
                assert!(cell.store().try_lock().is_none());
                assert!(other.store().try_lock().is_some());
                assert!(!cell.has_teams());
                assert!(!std::ptr::eq(cell.session(), other.session()));
            });
        });
        assert!(batch.is_none());
        assert!(cell.has_teams() && !other.has_teams());
        assert!(elsewhere(|| cell.store().try_lock().is_some()));
    }

    #[test]
    fn event_pump_can_resume_after_an_edit_or_unwind() {
        let cell = WorldCell::isolated();
        let caller = Location::caller();
        assert!(cell.can_pump_events());
        cell.inspect(caller, |_| assert!(!cell.can_pump_events()));
        assert!(cell.can_pump_events());
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            cell.update(caller, |_| {
                assert!(!cell.can_pump_events());
                panic!("abort the command");
            })
        }));
        assert!(result.is_err());
        assert!(cell.can_pump_events());
    }

    #[test]
    fn replants_reach_the_network_in_order_with_the_world_unlocked_and_not_after_an_unwind() {
        use ee_sim::world::{game_hooks::Host, outputs::Output};
        let cell: &'static WorldCell = Box::leak(Box::new(WorldCell::isolated()));
        let sent = std::sync::Arc::new(Mutex::new(Vec::new()));
        let log = sent.clone();
        let route = std::sync::Arc::new(FarmTransport::Probe(std::sync::Arc::new(move |unit| {
            assert!(elsewhere(|| cell.store().try_lock().is_some()));
            log.lock().unwrap().push(unit.raw());
            if unit.raw() == 1 {
                cell.command(|world| world.request_replant(10));
            }
        })));
        cell.farms.publish(&route);
        let caller = Location::caller();
        cell.update(caller, |world| {
            world.request_replant(1);
            world.request_replant(2);
        });
        assert_eq!(*sent.lock().unwrap(), [1, 10, 2]);
        // presented in the middle of an edit, they still wait for its end
        let replant = |id| vec![Output::ProposeReplant { unit_id: ee_sim::ids::SavedUnitId::new(id) }];
        cell.update(caller, |world| {
            cell.present(replant(3), world);
            assert_eq!(sent.lock().unwrap().len(), 3);
        });
        assert_eq!(*sent.lock().unwrap(), [1, 10, 2, 3]);
        let failed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            cell.update(caller, |world| {
                cell.present(replant(4), world);
                panic!("abandon the edit");
            })
        }));
        assert!(failed.is_err());
        cell.update(caller, |_| ());
        assert_eq!(*sent.lock().unwrap(), [1, 10, 2, 3]);
    }

    #[test]
    fn a_disconnected_replant_cannot_escape_into_the_next_update() {
        let cell = WorldCell::isolated();
        let owner: &dyn ee_sim::world::game_hooks::GameWorld = &cell;
        owner.update(|world| world.request_replant(17));
        owner.update(|world| assert!(world.take_outputs().is_none()));
    }

    #[test]
    fn world_persists_wp_d_arenas_and_resets() {
        let _w = WorldScope::write_if(true);
        with_world_mut(World::clear);
        let (goal_id, group_id) = with_world_mut(|w| {
            let gid = w.goals_mut().alloc(6, true, 500);
            let grid = w.groups_mut().alloc(ee_sim::world::Group {
                units: [42, 99].map(|unit| ee_sim::ids::UnitHandle::from_raw(unit).unwrap()).to_vec(),
                ..Default::default()
            });
            (gid, grid)
        });
        with_world(|w| {
            assert_eq!(w.goal_kind(goal_id), Some(6));
            assert_eq!(w.group_len(group_id), Some(2));
        });
        with_world_mut(World::clear);
        with_world(|w| {
            assert!(w.goals().is_empty());
            assert!(w.groups().is_empty());
            assert!(w.patrol_groups().is_empty());
        });
    }

    #[test]
    fn dialog_posts_cannot_cross_replacement_sessions_or_messages() {
        use ee_sim::scenario::round::{Dialog, DialogAction};
        fn post(owner: &WorldCell, key: usize) -> ee_sim::scenario::round::DialogId {
            let id = owner.update(Location::caller(), |world| {
                let mid = world.scenario_mut().new_manager();
                world.scenario_mut().manager_mut(mid).unwrap().messages.resize(1);
                let mut dialog = Dialog::Choose;
                assert!(matches!(dialog.resume(world, mid, false), DialogAction::Post(_)));
                assert!(matches!(dialog.resume(world, mid, false), DialogAction::Finish(0)));
                world.scenario().manager(mid).unwrap().fields.mShowingDialog.unwrap()
            });
            owner.route_dialog(Some(key), id);
            id
        }
        let first = WorldCell::isolated();
        let other = WorldCell::isolated();
        let id = post(&first, 41);
        assert_eq!(id, post(&other, 42));
        assert_eq!(other.dialog_for(41), None);
        assert_eq!(first.dialog_for(41), Some(id));
        let next = post(&first, 43);
        assert_ne!(id, next);
        assert_eq!(first.dialog_for(41), None);
        assert_eq!(first.dialog_for(43), Some(next));
        first.route_dialog(None, next);
        assert_eq!(first.dialog_for(43), None);
    }

    #[test]
    fn world_cell_tracks_recursive_reads_and_reads_under_write() {
        assert_eq!(held_depths(), (0, 0));
        assert!(!is_locked_on_current_thread());
        {
            let _r1 = WorldScope::read_if(true);
            assert_eq!(held_depths(), (1, 0));
            assert!(is_locked_on_current_thread());
            {
                let _r2 = WorldScope::read_if(true);
                assert_eq!(held_depths(), (2, 0));
                let _enforced = ScopedEnforce::enable();
                with_world(|w| {
                    let _ = w.goals().len();
                });
            }
            assert_eq!(held_depths(), (1, 0));
        }
        assert_eq!(held_depths(), (0, 0));

        {
            let _w = WorldScope::write_if(true);
            assert_eq!(held_depths(), (0, 1));
            {
                let _r = WorldScope::read_if(true);
                assert_eq!(held_depths(), (1, 1));
                let _enforced = ScopedEnforce::enable();
                with_world(|w| {
                    let _ = w.goals().len();
                });
                with_world_mut(|w| {
                    let _ = w.goals_mut().len();
                });
            }
            assert_eq!(held_depths(), (0, 1));
        }
        assert_eq!(held_depths(), (0, 0));
    }

    #[test]
    fn physics_callback_borrows_the_outer_writer_even_when_it_unwinds() {
        let outer = WorldScope::write_if(true);
        let _enforced = ScopedEnforce::enable();
        let result = std::panic::catch_unwind(|| {
            WorldScope::session(cell()).apply(|scope| {
                let _ = scope.token();
                assert_eq!(held_depths(), (0, 1));
                panic!("abort the callback");
            })
        });
        assert_eq!(result.unwrap_err().downcast_ref::<&str>().copied(), Some("abort the callback"));
        assert_eq!(held_depths(), (0, 1));
        drop(outer);
        assert_eq!(held_depths(), (0, 0));
    }

    #[test]
    fn physics_timing_does_not_take_the_gate_while_processing_stop() {
        assert_eq!(held_depths(), (0, 0));
        WorldScope::session(cell()).apply(|_| assert_eq!(held_depths(), (0, 0)));
        assert_eq!(held_depths(), (0, 0));
    }

    #[test]
    fn world_cell_allows_concurrent_readers_across_threads() {
        let barrier = Arc::new(Barrier::new(2));
        let b2 = Arc::clone(&barrier);
        let handle = std::thread::spawn(move || {
            let _r = WorldScope::read_if(true);
            b2.wait();
            with_world(|w| w.goals().len())
        });
        let _r = WorldScope::read_if(true);
        barrier.wait();
        let _ = with_world(|w| w.goals().len());
        let _ = handle.join().expect("reader thread panicked");
    }

    #[test]
    fn with_world_mut_under_read_guard_succeeds_during_wave1_transition() {
        let _r = WorldScope::read_if(true);
        let _enforced = ScopedEnforce::enable();
        with_world_mut(|w| {
            let _ = w.goals_mut().len();
        });
    }

    #[test]
    #[should_panic(expected = "attempted WorldCell::write_lock while holding WorldCell::read_lock")]
    fn write_lock_under_read_lock_panics() {
        let _r = WorldScope::read_if(true);
        write_lock();
    }

    #[test]
    #[should_panic(expected = "attempted recursive WorldCell::write_lock")]
    fn recursive_write_lock_panics() {
        let _w = WorldScope::write_if(true);
        write_lock();
    }

    /// The thread let in by it would wait for the World itself, and this one for the gate.
    #[test]
    #[should_panic(expected = "write_unlock called inside an edit")]
    fn an_edit_cannot_let_the_gate_go() {
        let _w = WorldScope::write_if(true);
        WorldCell::isolated().update(Location::caller(), |_| write_unlock());
    }

    #[test]
    fn a_world_rejects_nested_reads_and_writes_and_recovers_after_unwind() {
        use std::panic::{catch_unwind, AssertUnwindSafe};

        let world = owned_world(&crate::graphics_owner::start());
        let outer = Location::caller();
        let inner = Location::caller();
        for write in [false, true] {
            let result = catch_unwind(AssertUnwindSafe(|| {
                world.read_at(outer, |_| {
                    if write {
                        world.write_at(inner, |_| ());
                    } else {
                        world.read_at(inner, |_| ());
                    }
                });
            }));
            let panic = result.unwrap_err().downcast::<String>().unwrap();
            assert!(panic.contains(&format!("inner at {inner}, outer already held at {outer}")));
            world.write_at(outer, World::clear);
        }
    }

    #[test]
    #[should_panic(expected = "nested World access on same thread")]
    fn nested_with_world_panics() {
        let _r = WorldScope::read_if(true);
        with_world(|_| {
            with_world(|_| {});
        });
    }

    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "entered World hook without holding WorldCell read or write guard")]
    fn unguarded_with_world_panics_when_enforced() {
        let _enforced = ScopedEnforce::enable();
        with_world(|_| {});
    }

    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "entered World hook without holding WorldCell read or write guard")]
    fn unguarded_with_world_mut_panics_when_enforced() {
        let _enforced = ScopedEnforce::enable();
        with_world_mut(|_| {});
    }

    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "Graphics Passes 1-3 (unlocked draw) entered World")]
    fn render_draw_pass_entering_world_panics() {
        let _r = WorldScope::read_if(true);
        let _draw = enter_render_draw_pass();
        with_world(|_| {});
    }

    #[test]
    fn a_closing_thread_leaves_the_gate_as_it_found_it() {
        let gate = RwGate::new();
        let closing = AtomicBool::new(false);
        gate.enter_write();
        std::thread::scope(|scope| {
            let writer = scope.spawn(|| gate.enter_write_until(&closing));
            let reader = scope.spawn(|| gate.enter_read_until(&closing));
            while gate.state.lock().unwrap().writers_waiting == 0 {
                std::thread::yield_now();
            }
            closing.store(true, Ordering::Release);
            gate.wake();
            // Both answer while the gate is still held.
            assert!(!writer.join().unwrap());
            assert!(!reader.join().unwrap());
        });
        gate.leave_write();
        closing.store(false, Ordering::Release);
        assert!(gate.enter_read_until(&closing));
        assert!(gate.enter_read_until(&closing));
        gate.leave_read();
        gate.leave_read();
        assert!(gate.enter_write_until(&closing));
        gate.leave_write();
        // With the gate free it still refuses a thread that is closing.
        closing.store(true, Ordering::Release);
        assert!(!gate.enter_write_until(&closing) && !gate.enter_read_until(&closing));
        assert!(gate.try_enter_write());
    }

    #[test]
    fn reader_joins_active_batch_while_writer_waits_without_deadlock() {
        use std::sync::{Arc, Barrier};
        let gate = Arc::new(RwGate::new());
        let r1_held = Arc::new(Barrier::new(2));
        let release_r1 = Arc::new(Barrier::new(2));
        let w_done = Arc::new(AtomicBool::new(false));

        let g1 = Arc::clone(&gate);
        let b1 = Arc::clone(&r1_held);
        let br1 = Arc::clone(&release_r1);
        let t_r1 = std::thread::spawn(move || {
            g1.enter_read();
            b1.wait();
            br1.wait();
            g1.leave_read();
        });
        r1_held.wait();

        let gw = Arc::clone(&gate);
        let wd = Arc::clone(&w_done);
        let t_w = std::thread::spawn(move || {
            gw.enter_write();
            wd.store(true, Ordering::Release);
            gw.leave_write();
        });
        while gate.state.lock().unwrap().writers_waiting == 0 {
            std::thread::yield_now();
        }

        // Second reader joins active reader batch (`readers == 1`) even while writer is queued.
        let gr2 = Arc::clone(&gate);
        let t_r2 = std::thread::spawn(move || {
            gr2.enter_read();
            gr2.leave_read();
        });
        t_r2.join().expect("second reader must join active batch without deadlocking behind waiting writer");
        assert!(!w_done.load(Ordering::Acquire));

        release_r1.wait();
        t_r1.join().unwrap();
        t_w.join().unwrap();
        assert!(w_done.load(Ordering::Acquire));
    }

    #[test]
    fn try_read_lock_returns_false_without_blocking_when_writer_holds_gate() {
        let gate = Arc::new(RwGate::new());
        gate.enter_write();
        assert!(!gate.try_enter_read());
        gate.leave_write();
        assert!(gate.try_enter_read());
        gate.leave_read();
    }

    #[test]
    fn has_teams_tracks_world_team_state() {
        let _w = WorldScope::write_if(true);
        with_world_mut(ee_sim::app::teams_ffi::clear_in);
        assert!(!has_teams());
        with_world_mut(|world| ee_sim::app::teams_ffi::append_in(world, vec![vec![1]]));
        assert!(has_teams());
        with_world_mut(ee_sim::app::teams_ffi::clear_in);
        assert!(!has_teams());
    }

    #[test]
    fn deleting_a_staged_map_releases_only_its_terrain_resources() {
        let sim_world = &mut ee_sim::World::new();
        use crate::gamecpp::map_more::{map_delete, map_new_empty};

        let owner = WorldCell::isolated();
        let other = WorldCell::isolated();
        let active = map_new_empty(&owner, sim_world);
        let staged = map_new_empty(&owner, sim_world);
        owner.terrain_views.write(active as usize).set_space_cliff_textures(&[None]);
        assert_eq!(owner.terrain_views.read(staged as usize).space_cliff_texture_count(), 0);
        assert!(!other.terrain_views.contains(active as usize));
        map_delete(&owner, staged, sim_world);
        assert!(!owner.terrain_views.contains(staged as usize));
        assert_eq!(owner.terrain_views.read(active as usize).space_cliff_texture_count(), 1);
        map_delete(&owner, active, sim_world);
        assert!(!owner.terrain_views.contains(active as usize));
    }

    #[test]
    fn independent_world_cells_isolate_map_lifecycle_and_class_ref_lookups() {
        use crate::gamecpp::map_more::{map_delete, map_new_empty};
        use crate::gamecpp::records::{try_with_class_in, uc_at_in, with_class_at_in};
        use ee_sim::ids::ClassId;
        use ee_sim::units::rec::ClassRef;
        use ee_sim::world::UnitClass;

        let owner_a = WorldCell::isolated();
        let owner_b = WorldCell::isolated();
        // Otherwise both worlds issue the same handles, and a foreign one names a record of its own.
        owner_b.update(Location::caller(), |world| world.skip_handles(9));
        assert!(!Arc::ptr_eq(&owner_a.shared(), &owner_b.shared()));

        // Map installation and deletion stay strictly isolated per WorldCell owner.
        let map_a = owner_a.command(|sim_world| map_new_empty(&owner_a, sim_world));
        let map_b = owner_b.command(|sim_world| map_new_empty(&owner_b, sim_world));
        assert!(map_a != 0 && map_b != 0);
        assert_ne!(map_a, map_b);

        let caller = Location::caller();
        owner_a.inspect(caller, |world| {
            assert!(world.map_by_handle(map_a as u64).is_some());
            assert!(world.map_by_handle(map_b as u64).is_none());
        });
        owner_b.inspect(caller, |world| {
            assert!(world.map_by_handle(map_b as u64).is_some());
            assert!(world.map_by_handle(map_a as u64).is_none());
        });

        owner_a.command(|sim_world| map_delete(&owner_a, map_a, sim_world));
        owner_a.inspect(caller, |world| {
            assert!(world.map().is_none());
            assert!(world.map_by_handle(map_a as u64).is_none());
        });
        owner_b.inspect(caller, |world| {
            assert!(world.map_by_handle(map_b as u64).is_some());
        });
        owner_b.command(|sim_world| map_delete(&owner_b, map_b, sim_world));
        owner_b.inspect(caller, |world| {
            assert!(world.map().is_none());
            assert!(world.map_by_handle(map_b as u64).is_none());
        });

        // Unit-class tables and ClassRef::resolve lookups stay strictly isolated per WorldCell owner.
        let slot = ClassId::new(3);
        let handle_a = owner_a.update(caller, |world| {
            let mut class = UnitClass::new();
            class.fields.mUnitType = 101;
            class.fields.mNameStringID = 7001;
            world.unit_classes_mut().insert(slot, class)
        });
        let handle_b = owner_b.update(caller, |world| {
            let mut class = UnitClass::new();
            class.fields.mUnitType = 202;
            class.fields.mNameStringID = 8002;
            world.unit_classes_mut().insert(slot, class)
        });
        assert_ne!(handle_a, handle_b);

        assert_eq!(owner_a.inspect(caller, |world| uc_at_in(world, 3)), handle_a.raw());
        assert_eq!(owner_b.inspect(caller, |world| uc_at_in(world, 3)), handle_b.raw());
        assert_eq!(owner_a.inspect(caller, |world| with_class_at_in(world, 3, |c| c.unit_type())), Some(101));
        assert_eq!(owner_b.inspect(caller, |world| with_class_at_in(world, 3, |c| c.unit_type())), Some(202));
        assert_eq!(
            owner_a.inspect(caller, |world| try_with_class_in(world, handle_a.raw(), |c| c.fields.mNameStringID)),
            Some(7001)
        );
        assert_eq!(
            owner_a.inspect(caller, |world| try_with_class_in(world, handle_b.raw(), |c| c.fields.mNameStringID)),
            None
        );
        assert_eq!(
            owner_b.inspect(caller, |world| try_with_class_in(world, handle_b.raw(), |c| c.fields.mNameStringID)),
            Some(8002)
        );
        assert_eq!(
            owner_b.inspect(caller, |world| try_with_class_in(world, handle_a.raw(), |c| c.fields.mNameStringID)),
            None
        );

        owner_a.inspect(caller, |world| {
            assert_eq!(ClassRef::at(3).unwrap().resolve(world).unwrap().fields.mUnitType, 101);
            assert!(ClassRef::Handle(Some(handle_b)).resolve(world).is_none());
        });
        owner_b.inspect(caller, |world| {
            assert_eq!(ClassRef::at(3).unwrap().resolve(world).unwrap().fields.mUnitType, 202);
            assert!(ClassRef::Handle(Some(handle_a)).resolve(world).is_none());
        });
    }
}

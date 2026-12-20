//! Session access for the simulation and its host. Every production caller
//! supplies an owner or borrows the arena directly. The thread-local arena
//! is compiled only for isolated tests and dependent test fixtures.

use super::outputs::Output;
use crate::app::capture::Recording;
use crate::tech::area_records::AreaRecords;
use std::cell::{Cell, RefCell, RefMut};
use std::ops::ControlFlow;
use std::panic::Location;
use std::sync::Arc;

/// A queued media release must still observe shutdown if it began after
/// admission. Only the owning session can signal the transition.
#[derive(Debug, Default)]
pub(crate) struct Shutdown(std::sync::atomic::AtomicBool);

impl Shutdown {
    pub(crate) fn started(&self) -> bool {
        self.0.load(std::sync::atomic::Ordering::Acquire)
    }
}

/// The game attaches its option records once. Retire their keys with this
/// session, even when a newer session has already been published.
#[derive(Debug)]
pub(super) struct HostRegistration {
    key: usize,
    retire: fn(usize),
}
impl Drop for HostRegistration {
    fn drop(&mut self) {
        (self.retire)(self.key);
    }
}

/// port: (stored name, AI id) -> the name a computer is shown by.
pub type ComputerLabel = fn(&[u8], &[u8]) -> Option<Vec<u8>>;

/// Independently synchronized records shared with the presentation thread.
/// Each World has its own allocation. Ordered teardown can access these
/// records while the unit arena is already borrowed.
#[derive(Debug)]
pub struct SharedWorld {
    pub rts_record: parking_lot::RwLock<crate::records::EeRtsWorldFields>,
    pub world_record: parking_lot::RwLock<crate::records::EeWorldFields>,
    pub(super) host_world: std::sync::OnceLock<HostRegistration>,
    pub(crate) shutdown: Arc<Shutdown>,
    /// The physics stream also supplies pathing, unit and scenario draws.
    pub random: Arc<ee_base::random::RandomStream>,
    /// Spans game resets while this session remains alive.
    pub recording: Arc<Recording>,
    pub clock: Arc<crate::units::physics_save::SessionClock>,
    pub ui: super::ui_posts::UiRegistration,
    pub preload: Arc<super::preload::PreloadQueue>,
    pub editor: super::ui_posts::EditorRegistration,
    pub log: Arc<super::game_log::GameLog>,
    pub(super) effect_resources: std::sync::OnceLock<Arc<EffectResources>>,
    pub effect_handles: super::effect_store::EffectHandles,
    pub effect_random: Arc<super::effects::EffectRandom>,
    pub graphic_effects: Arc<super::graphic_effects::GraphicEffects>,
    pub graphics: Arc<crate::geom::graphic_store::GraphicLibrary>,
    pub models: crate::geom::model_library::ModelReader,
    pub collision: crate::geom::collision::CollisionStore,
    pub areas: Arc<AreaRecords>,
    pub environment: Arc<super::environment::Environment>,
    pub camera: Arc<super::camera_targets::CameraTargets>,
    pub minimap: Arc<crate::app::minimap_state::MiniMap>,
    /// Recursive section shared by simulation placement, the editor and rendering.
    /// Never wait on it while borrowing the arena.
    pub ghost_units: std::sync::LazyLock<Arc<crate::app::ghosts::GhostPreview>>,
    pub sounds: Arc<crate::units::audio::Sounds>,
    /// port: the game's name for a computer by its stored name and AI id (None: its stored name). Only for texts: the
    /// stored name is in the saves and the checksums.
    pub computer_label: std::sync::OnceLock<ComputerLabel>,
}

/// A manager can outlive the worker while releasing media. Its resources
/// keep the original catalogs and collision registry alive, but only observe
/// the clock and never retain the session or an editable physics record.
#[derive(Debug)]
pub struct EffectResources {
    pub clock: crate::units::physics_save::ClockObservation,
    pub recording: Arc<Recording>,
    pub farm_sway: std::sync::OnceLock<crate::geom::farm::SwayCircle>,
    pub effect_handles: super::effect_store::EffectHandles,
    pub effect_random: Arc<super::effects::EffectRandom>,
    pub graphic_effects: Arc<super::graphic_effects::GraphicEffects>,
    pub graphics: Arc<crate::geom::graphic_store::GraphicLibrary>,
    pub collision: crate::geom::collision::CollisionStore,
    pub environment: Arc<super::environment::Environment>,
    pub camera: Arc<super::camera_targets::CameraTargets>,
}

impl SharedWorld {
    /// port: `player`'s name as texts show it: a computer without a name of its own by its AI.
    pub fn shown_name(&self, player: &super::player::Player) -> Vec<u8> {
        let stored = player.names.mName.bytes_vec();
        #[cfg(not(test))]
        if let Some(label) = self.computer_label.get().filter(|_| player.computer().is_some()) {
            return label(&stored, &crate::ai::next_game::engine_ai_of(player)).unwrap_or(stored);
        }
        stored
    }

    pub fn bind_host(&self, create: fn() -> usize, retire: fn(usize)) -> usize {
        self.host_world.get_or_init(|| HostRegistration { key: create(), retire }).key
    }

    pub(super) fn host_world_id(&self) -> usize {
        self.host_world.get().map_or(0, |host| host.key)
    }

    /// Share one set of handles across effect creation, stepping, rendering
    /// and staged managers. No catalog data or clock state is copied.
    pub fn effect_resources(&self) -> &Arc<EffectResources> {
        self.effect_resources.get_or_init(|| {
            Arc::new(EffectResources {
                clock: crate::units::physics_save::ClockObservation::new(&self.clock),
                recording: self.recording.clone(),
                farm_sway: Default::default(),
                effect_handles: self.effect_handles.clone(),
                effect_random: self.effect_random.clone(),
                graphic_effects: self.graphic_effects.clone(),
                graphics: self.graphics.clone(),
                collision: self.collision.shared(),
                environment: self.environment.clone(),
                camera: self.camera.clone(),
            })
        })
    }

    #[cfg(test)]
    pub(crate) fn with_recording(recording: Arc<Recording>) -> Self {
        Self { recording, ..Default::default() }
    }

    /// The diagnostic holds a weak clock reference and never keeps the session alive.
    pub fn trace_draws(&self, path: std::path::PathBuf, after_ms: i32) {
        let trace = ee_base::random::DrawTrace::new(path, after_ms, self.clock.published_time());
        self.random.set_draw_trace(Some(trace));
    }

    /// Signal the end of this session before running teardown callbacks.
    /// Clearing the current map for another game leaves this flag alone.
    pub fn begin_shutdown(&self) {
        self.shutdown.0.store(true, std::sync::atomic::Ordering::Release);
    }

    pub fn shutting_down(&self) -> bool {
        self.shutdown.started()
    }
}

impl Default for SharedWorld {
    fn default() -> Self {
        // Templates may release their media while the world's unit arena is
        // already in use. Keep only the three catalogs alive with them.
        let environment = Arc::new(super::environment::Environment::default());
        let areas = environment.areas.clone();
        Self {
            rts_record: Default::default(),
            world_record: Default::default(),
            host_world: Default::default(),
            shutdown: Default::default(),
            random: Default::default(),
            recording: environment.calamities.recording.clone(),
            clock: Arc::new(crate::units::physics_save::SessionClock::with_step_observer(
                &environment.calamities.recording.unit_step,
            )),
            effect_resources: Default::default(),
            effect_handles: Default::default(),
            effect_random: Default::default(),
            graphic_effects: areas.graphic_effects.clone(),
            graphics: areas.graphics.clone(),
            sounds: areas.sounds.clone(),
            areas,
            ui: Default::default(),
            preload: Default::default(),
            editor: Default::default(),
            log: Default::default(),
            models: Default::default(),
            collision: Default::default(),
            environment,
            camera: Default::default(),
            minimap: Default::default(),
            ghost_units: Default::default(),
            computer_label: Default::default(),
        }
    }
}

/// One admitted draw that must wait for a callback or earlier outputs.
/// This identity cannot keep the session alive or draw on its own.
#[must_use]
pub(crate) struct PendingDraw(std::sync::Weak<SharedWorld>);

/// A gameplay step either finishes or saves the inputs needed after a draw.
/// Read-only probes leave previously queued outputs for the next edit.
pub(crate) enum DrawStep<T, S> {
    Done(T),
    Read(T),
    Wait(S, PendingDraw),
    Probe(S, PendingDraw),
}

/// A draw whose observer has run. Validate it against the World used for
/// the next decision so replacement cannot occur between check and use.
#[must_use]
struct DeliveredDraw {
    source: PendingDraw,
    value: f32,
}

impl DeliveredDraw {
    fn resume(self, world: &crate::World) -> Option<f32> {
        std::ptr::eq(self.source.0.as_ptr(), world.shared.as_ref()).then_some(self.value)
    }
}

impl PendingDraw {
    /// Use when the next phase already needs a World borrow.
    #[track_caller]
    fn deliver(self, owner: &dyn GameWorld, sim_world: &mut crate::World) -> Option<DeliveredDraw> {
        let session = self.0.upgrade()?;
        let (value, _) = owner.commit_draw(&session, sim_world)?;
        Some(DeliveredDraw { source: self, value })
    }

    /// Stop the continuation if an earlier callback or the draw observer
    /// installed a different world, even if it reused the original unit IDs.
    #[track_caller]
    pub(crate) fn finish(self, owner: &dyn GameWorld, sim_world: &mut crate::World) -> Option<f32> {
        let session = self.0.upgrade()?;
        owner.draw_after_delivery(&session, sim_world)
    }
}

/// Two successive draws with no gameplay decision between them. When
/// the first has an observer, defer both so a reseed affects the second.
#[must_use]
pub(crate) struct GameplayPair([Result<f32, PendingDraw>; 2]);

impl GameplayPair {
    pub(crate) fn begin(world: &mut crate::World) -> Self {
        let first = world.try_gameplay_draw();
        let second = if first.is_ok() { world.try_gameplay_draw() } else { Err(world.defer_gameplay_draw()) };
        Self([first, second])
    }

    pub(crate) fn finish(self, owner: &dyn GameWorld, sim_world: &mut crate::World) -> Option<[f32; 2]> {
        let mut resolve = |draw: Result<f32, PendingDraw>| match draw {
            Ok(value) => Some(value),
            Err(wait) => wait.finish(owner, sim_world),
        };
        let [first, second] = self.0;
        Some([resolve(first)?, resolve(second)?])
    }
}

/// A shuffle uses the session that supplied the candidates. Only local
/// slices are rearranged. The host cannot run code inside a swap.
pub(crate) struct GameplayShuffle(std::sync::Weak<SharedWorld>);

impl GameplayShuffle {
    /// Dinkum's forward shuffle. Commit consecutive quiet draws together,
    /// releasing the borrow for each traced draw before the next swap.
    fn swaps(
        &self,
        owner: &dyn GameWorld,
        count: usize,
        mut swap: impl FnMut(usize, usize),
        sim_world: &mut crate::World,
    ) -> Option<()> {
        let session = self.0.upgrade()?;
        let mut at = 1;
        let index = |draw, at| ee_base::random::RandomStream::integer_from_draw(draw, 0, at as i32) as usize;
        while at < count {
            // An index draw produces no world outputs. In particular, a
            // preceding read-only probe may have left unrelated ones queued.
            (|world: &mut crate::World| {
                if !Arc::ptr_eq(&world.shared, &session) {
                    return (None, false);
                }
                while at < count {
                    let Some(draw) = world.shared.random.try_unobserved_draw() else { break };
                    swap(at, index(draw, at));
                    at += 1;
                }
                (Some(()), false)
            })(sim_world)
            .0?;
            if at < count {
                let draw = owner.draw_after_delivery(&session, sim_world)?;
                swap(at, index(draw, at));
                at += 1;
            }
        }
        Some(())
    }

    #[must_use]
    pub(crate) fn apply<T>(&self, owner: &dyn GameWorld, items: &mut [T], sim_world: &mut crate::World) -> bool {
        self.swaps(owner, items.len(), |a, b| items.swap(a, b), sim_world).is_some()
    }

    /// A rejected mine list consumes the same draws but only needs slot
    /// zero. Each new slot is untouched when it first swaps into zero.
    pub(crate) fn first<T: Copy>(&self, owner: &dyn GameWorld, items: &[T], sim_world: &mut crate::World) -> Option<T> {
        let mut first = 0;
        self.swaps(
            owner,
            items.len(),
            |a, b| {
                if b == 0 {
                    first = a;
                }
            },
            sim_world,
        )?;
        items.get(first).copied()
    }
}

impl crate::World {
    pub(crate) fn prepare_update<R, F: FnOnce(&mut Self) -> R>(
        &mut self,
        prepare: impl FnOnce(&Self) -> ControlFlow<R, F>,
    ) -> R {
        match prepare(self) {
            ControlFlow::Break(result) => result,
            ControlFlow::Continue(edit) => edit(self),
        }
    }

    /// Sample alongside the clock, checksums and other saved World fields.
    pub fn gameplay_seed(&self) -> u32 {
        self.shared.random.seed()
    }

    /// Only an exclusive simulation edit may install a validated save word.
    /// A zero seed is valid and restoring it must leave draw observers intact.
    pub(crate) fn restore_gameplay_seed(&mut self, seed: u32) {
        self.shared.random.set_seed(seed);
    }

    /// Construction, loading and the start message all install the raw
    /// protocol seed, including zero. A stale recipient cannot seed a new game.
    pub fn install_gameplay_seed(&mut self, recipient: &SharedWorld, seed: u32) -> bool {
        if !std::ptr::eq(self.shared.as_ref(), recipient) {
            return false;
        }
        self.restore_gameplay_seed(seed);
        true
    }

    /// The network start message discards its integer result, but still
    /// advances the series exactly once. Deliver the trace before starting
    /// the protocol, outside both the session table and World borrow.
    pub fn advance_start_draw<'a>(&mut self, recipient: &'a SharedWorld) -> Option<ee_base::random::DrawNotice<'a>> {
        self.begin_gameplay_draw(recipient).map(|(_, notice)| notice)
    }

    fn begin_gameplay_draw<'a>(
        &mut self,
        recipient: &'a SharedWorld,
    ) -> Option<(f32, ee_base::random::DrawNotice<'a>)> {
        std::ptr::eq(self.shared.as_ref(), recipient).then(|| recipient.random.begin_draw())
    }

    pub(crate) fn gameplay_shuffle(&self) -> GameplayShuffle {
        GameplayShuffle(Arc::downgrade(&self.shared))
    }

    /// A required callback must precede this draw, even when tracing is off.
    pub(crate) fn defer_gameplay_draw(&self) -> PendingDraw {
        PendingDraw(Arc::downgrade(&self.shared))
    }

    /// Run the quiet path in this edit. Capture session identity only
    /// when a callback separates the decision to draw from the result.
    pub(crate) fn try_gameplay_draw(&mut self) -> Result<f32, PendingDraw> {
        self.draw_before_delivery().ok_or_else(|| self.defer_gameplay_draw())
    }

    /// Draw while the gameplay phase owns World. A pending output can
    /// reenter and consume or reset the stream. In that case, or when a
    /// draw itself has an observer, the driver draws only after release.
    pub(crate) fn draw_before_delivery(&mut self) -> Option<f32> {
        if self.has_outputs() {
            return None;
        }
        self.shared.random.try_unobserved_draw()
    }
}

/// Production owners select a concrete store. They cannot run, skip or
/// repeat the caller's simulation edit.
pub trait GameWorld: Sync {
    /// Fixtures can model host callbacks without opening a second world borrow.
    #[cfg(test)]
    fn observe_phase(&self, _world: &mut crate::World) {}

    #[cfg(not(any(test, feature = "test-world")))]
    fn access(&self, caller: &'static Location<'static>) -> Access<'_>;

    #[cfg(any(test, feature = "test-world"))]
    fn access(&self, _: &'static Location<'static>) -> Access<'_> {
        Access::Fixture
    }
    #[cfg(any(test, feature = "test-world"))]
    fn read(&self, _: &'static Location<'static>, _: &mut dyn FnMut(&crate::World)) {
        unreachable!("fixture does not support reading")
    }
    #[cfg(any(test, feature = "test-world"))]
    fn write(&self, _: &'static Location<'static>, _: &mut dyn FnMut(&mut crate::World)) {
        unreachable!("fixture does not support writing")
    }
}

/// Owns the original store for one Lua-free command. Its access descriptor
/// never exposes the driver or admits another physics tick.
pub struct ScriptCommand(pub(super) Arc<WorldStore>);

impl ScriptCommand {
    pub(crate) fn store(&self) -> &WorldStore {
        &self.0
    }

    pub(crate) fn resources(&self) -> &SharedWorld {
        &self.0.session
    }
}

impl GameWorld for ScriptCommand {
    fn access(&self, _: &'static Location<'static>) -> Access<'_> {
        Access::ScriptCommand(self)
    }
}

pub enum Access<'a> {
    Standalone(&'a WorldStore),
    /// Lua callbacks may outlive a tick, but cannot keep their arena alive.
    StandaloneVm(&'a std::sync::Weak<WorldStore>),
    ScriptCommand(&'a ScriptCommand),
    Connected {
        store: &'a WorldStore,
        sink: &'a dyn OutputSink,
    },
    #[cfg(any(test, feature = "test-world"))]
    Fixture,
}

/// A synchronous change to host-owned records. These writes must be
/// visible to the next scenario instruction in the same simulation edit.
#[derive(Clone, Copy, Debug)]
pub enum ScenarioHeader {
    Cinematic(bool),
    SavedSpeed(f32),
    Speed(f32),
    Daylight(f32),
}

/// Output delivery can reenter gameplay. Bind any network destination
/// before releasing the store, then consume the records without its lock.
pub trait OutputSink {
    /// Apply directly under the host's record locks, without borrowing the arena.
    /// Hosts with no published game header never receive these writes.
    fn scenario_header(&self, _change: ScenarioHeader) {
        panic!("scenario requires a live host header");
    }

    fn deliver(&self, batch: OutputBatch<'_>);
    fn deliver_in(&self, batch: OutputBatch<'_>, _world: &mut crate::World) {
        self.deliver(batch);
    }
}

pub struct OutputBatch<'a> {
    _guard: parking_lot::ReentrantMutexGuard<'a, WorldAccess>,
    records: Vec<super::outputs::Output>,
}

impl crate::tech::calamity_record::OrderMedia {
    pub(crate) fn emit(self, owner: &dyn GameWorld, sim_world: &mut crate::World) {
        owner.deliver_immediate(Output::OrderMedia(self), sim_world);
    }
}

impl crate::tech::calamity_record::OrderObservation {
    pub(crate) fn emit(self, owner: &dyn GameWorld, sim_world: &mut crate::World) {
        owner.deliver_immediate(Output::ObserveOrder(self), sim_world);
    }
}

impl OutputBatch<'_> {
    pub fn records(&self) -> &[super::outputs::Output] {
        &self.records
    }

    pub fn into_records(self) -> Vec<super::outputs::Output> {
        self.records
    }
}

#[cfg(test)]
#[derive(Default)]
pub(crate) struct TestOwner(pub(crate) std::sync::Mutex<crate::World>);

#[cfg(test)]
impl TestOwner {
    #[track_caller]
    pub(crate) fn edit<R>(&self, edit: impl FnOnce(&mut crate::World) -> R) -> R {
        (self as &dyn GameWorld).update(edit)
    }
}

#[cfg(test)]
impl GameWorld for TestOwner {
    fn read(&self, caller: &'static Location<'static>, f: &mut dyn FnMut(&crate::World)) {
        f(&self.0.try_lock().unwrap_or_else(|err| panic!("World read at {caller}: {err}")));
    }
    fn write(&self, caller: &'static Location<'static>, f: &mut dyn FnMut(&mut crate::World)) {
        f(&mut self.0.try_lock().unwrap_or_else(|err| panic!("World write at {caller}: {err}")));
    }
}

// Keep the caller's location and unwind checks when a session owner is
// passed explicitly. Neither operation consults the registered game.
#[cfg(any(test, feature = "test-world"))]
impl dyn GameWorld + '_ {
    #[track_caller]
    pub fn inspect<R>(&self, f: impl FnOnce(&crate::World) -> R) -> R {
        let caller = Location::caller();
        match self.access(caller) {
            Access::Standalone(store) | Access::Connected { store, .. } => store.read_at(caller, f),
            Access::ScriptCommand(command) => command.0.read_at(caller, f),
            Access::StandaloneVm(store) => store.upgrade().expect("closed Lua session").read_at(caller, f),
            #[cfg(any(test, feature = "test-world"))]
            Access::Fixture => {
                let mut f = Some(f);
                let mut out = None;
                self.read(caller, &mut |w| out = Some(f.take().expect("one fixture read")(w)));
                out.expect("missing fixture read")
            }
        }
    }

    #[track_caller]
    pub fn update<R>(&self, f: impl FnOnce(&mut crate::World) -> R) -> R {
        self.edit_phase(|world| (f(world), true))
    }

    /// Prepare from live records and apply the resulting edit without releasing
    /// the world between them. A read-only exit cannot drain pending outputs.
    #[track_caller]
    #[cfg(test)]
    pub(crate) fn prepare_update<R, F: FnOnce(&mut crate::World) -> R>(
        &self,
        prepare: impl FnOnce(&crate::World) -> ControlFlow<R, F>,
    ) -> R {
        self.edit_phase(|world| match prepare(world) {
            ControlFlow::Break(result) => (result, false),
            ControlFlow::Continue(edit) => (edit(world), true),
        })
    }
}

impl dyn GameWorld + '_ {
    /// Observations between edits refer to live compatibility records. Send
    /// under the usual guard after any earlier deferred messages. A standalone
    /// session must never retain the address beyond this delivery point.
    pub(crate) fn deliver_immediate(&self, output: Output, sim_world: &mut crate::World) {
        self.flush_outputs_in(sim_world);
        if let Access::Connected { store, sink } = self.access(Location::caller()) {
            let guard = store.arena.lock();
            let records = guard.ready_outputs(vec![output]).expect("synchronous output delivery");
            sink.deliver_in(OutputBatch { _guard: guard, records }, sim_world);
        }
    }

    /// Cast and upgrade transactions consume live records. Publish earlier
    /// deferred events before resolving their first player or asset.
    pub(crate) fn flush_before_transaction(&self, sim_world: &mut crate::World) {
        if let Access::Connected { store, sink } = self.access(Location::caller()) {
            let guard = store.arena.lock();
            if let Some(records) = guard.pending_for(std::thread::current().id()) {
                sink.deliver_in(OutputBatch { _guard: guard, records }, sim_world);
            }
        }
    }

    /// Only a driver holding the store can admit a tick. A script's
    /// weak link can service commands but cannot recursively start physics.
    #[track_caller]
    pub(crate) fn tick_session(&self) -> Option<&SharedWorld> {
        match self.access(Location::caller()) {
            Access::Standalone(store) | Access::Connected { store, .. } => Some(&store.session),
            Access::StandaloneVm(_) | Access::ScriptCommand(_) => None,
            #[cfg(any(test, feature = "test-world"))]
            Access::Fixture => None,
        }
    }

    /// Retry a deferred draw after earlier outputs have run. They may
    /// have reseeded the series or replaced the entire arena. Advance in
    /// the receiving World, then release it before tracing the result.
    #[track_caller]
    pub(crate) fn draw_after_delivery(&self, recipient: &SharedWorld, sim_world: &mut crate::World) -> Option<f32> {
        let (draw, reentrant) = self.commit_draw(recipient, sim_world)?;
        if reentrant && !std::ptr::eq(sim_world.shared.as_ref(), recipient) {
            return None;
        }
        Some(draw)
    }

    /// A choice of area is followed by a fresh lookup. Its result may be
    /// used for that lookup even if the observer replaced the session.
    #[track_caller]
    pub(crate) fn draw_for_reselection(&self, recipient: &SharedWorld, sim_world: &mut crate::World) -> Option<f32> {
        self.commit_draw(recipient, sim_world).map(|(draw, _)| draw)
    }

    #[track_caller]
    fn commit_draw(&self, recipient: &SharedWorld, sim_world: &mut crate::World) -> Option<(f32, bool)> {
        // This edit emits nothing. Leave any outputs queued by a preceding
        // callback for its next normal dispatch boundary.
        let (draw, notice) = sim_world.begin_gameplay_draw(recipient)?;
        let reentrant = notice.may_reenter();
        notice.deliver_in(sim_world);
        Some((draw, reentrant))
    }

    /// Present queued records before resuming an operation that depends on callbacks.
    #[track_caller]
    pub fn flush_outputs_in(&self, sim_world: &mut crate::World) {
        if sim_world.has_outputs() {
            Self::publish_in(self.access(Location::caller()), sim_world);
        }
    }

    pub(crate) fn publish_in(access: Access<'_>, sim_world: &mut crate::World) {
        if let Access::Connected { store, sink } = access {
            let guard = store.arena.lock();
            if let Some(records) = sim_world.take_outputs().and_then(|batch| guard.ready_outputs(batch)) {
                sink.deliver_in(OutputBatch { _guard: guard, records }, sim_world);
            }
        }
    }

    /// Drive a decision that can pause for random draws. When no earlier
    /// outputs must run, commit the observed draw in the current borrow.
    /// Hold the session only until the notice has been delivered outside
    /// the edit. Validate its identity in the next borrow before resuming.
    #[track_caller]
    pub(crate) fn draw_phase<T: Default, S>(
        &self,
        mut advance: impl FnMut(&mut crate::World, Option<(S, f32)>) -> DrawStep<T, S>,
        sim_world: &mut crate::World,
    ) -> T {
        use std::ops::ControlFlow::{Break, Continue};
        use DrawStep::{Done, Probe, Read, Wait};
        let mut resumed: Option<(S, DeliveredDraw)> = None;
        loop {
            let source = std::cell::OnceCell::new();
            let (result, publish) = (|world: &mut crate::World| {
                let input = match resumed.take() {
                    None => None,
                    Some((state, draw)) => match draw.resume(world) {
                        None => return (Break(T::default()), false),
                        Some(value) => Some((state, value)),
                    },
                };
                let (state, wait, publish) = match advance(world, input) {
                    Done(result) => return (Break(result), true),
                    Read(result) => return (Break(result), false),
                    Wait(state, wait) => (state, wait, true),
                    Probe(state, wait) => (state, wait, false),
                };
                let draw = if publish && world.has_outputs() {
                    // An earlier output can reseed or replace the session.
                    None
                } else {
                    let session = source.get_or_init(|| world.shared.clone());
                    if !std::ptr::eq(wait.0.as_ptr(), session.as_ref()) {
                        return (Break(T::default()), publish);
                    }
                    Some(session.random.begin_draw())
                };
                (Continue((state, wait, draw)), publish)
            })(sim_world);
            if publish {
                self.flush_outputs_in(sim_world);
            }
            let (state, wait, draw) = match result {
                Break(result) => return result,
                Continue(next) => next,
            };
            let delivered = if let Some((value, notice)) = draw {
                notice.deliver_in(sim_world);
                DeliveredDraw { source: wait, value }
            } else {
                let Some(draw) = wait.deliver(self, sim_world) else { return T::default() };
                draw
            };
            resumed = Some((state, delivered));
        }
    }

    #[track_caller]
    #[cfg(any(test, feature = "test-world"))]
    fn edit_phase<R>(&self, f: impl FnOnce(&mut crate::World) -> (R, bool)) -> R {
        let caller = Location::caller();
        match self.access(caller) {
            Access::Standalone(store) => store.write_at(caller, f).0,
            Access::ScriptCommand(command) => command.0.write_at(caller, f).0,
            Access::StandaloneVm(_) => panic!("Lua writes require an active script command"),
            Access::Connected { store, sink } => {
                let (result, batch) = store.commit_phase(caller, f);
                if let Some(batch) = batch {
                    sink.deliver(batch);
                }
                result
            }
            #[cfg(any(test, feature = "test-world"))]
            Access::Fixture => {
                let mut f = Some(f);
                let mut out = None;
                self.write(caller, &mut |w| out = Some(f.take().expect("one fixture write")(w).0));
                out.expect("missing fixture write")
            }
        }
    }
}

pub(crate) use load_queue::WorldFixup;

/// Owners must restore their saved requests before graph searches attach to them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LoadPhase {
    Restore,
    Resolve,
}

#[path = "load_queue.rs"]
mod load_queue;
pub use load_queue::{LoadQueue, RestoreRecord};

/// Only the test fixture has an implicit resource owner. Live clients pass
/// their own session or borrow the specific resource from their World.
#[cfg(any(test, feature = "test-world"))]
pub fn test_shared() -> Arc<SharedWorld> {
    TEST_WORLD.with(WorldAccess::shared)
}

#[cfg(any(test, feature = "test-world"))]
thread_local! {
    static TEST_WORLD: WorldAccess = WorldAccess::new(crate::World::new());
}

/// A complete arena owner for callers without a game installation. The game
/// uses the same store inside its frame gate. Reentry takes the recursive
/// mutex and reaches the nested-borrow check instead of deadlocking.
///
/// Standalone drivers should consume [`crate::World::take_outputs`] between
/// operations. No renderer answers are supplied by this store.
pub struct WorldStore {
    // Session identity is fixed at installation, just as it is for WorldAccess.
    // Reading it must not wait for an arena edit or output delivery.
    session: Arc<SharedWorld>,
    arena: parking_lot::ReentrantMutex<WorldAccess>,
    has_teams: std::sync::atomic::AtomicBool,
}

impl WorldStore {
    /// A platform callback can be invoked synchronously while a command is running.
    /// Leave its queued events for the next pump in that case.
    pub fn borrowed_on_current_thread(&self) -> bool {
        self.arena.is_owned_by_current_thread()
    }

    /// Recover the private candidate once native replay has left all callbacks.
    #[cfg(not(test))]
    pub(crate) fn into_world(self) -> crate::World {
        self.arena.into_inner().world.into_inner()
    }

    pub fn new(world: crate::World) -> Self {
        Self {
            session: world.shared.clone(),
            has_teams: std::sync::atomic::AtomicBool::new(world.has_teams()),
            arena: parking_lot::ReentrantMutex::new(WorldAccess::new(world)),
        }
    }

    /// The server can test the last committed team state while it holds its
    /// send lock, without blocking behind an edit that needs the same lock.
    pub fn has_teams(&self) -> bool {
        self.has_teams.load(std::sync::atomic::Ordering::Acquire)
    }

    pub fn shared(&self) -> Arc<SharedWorld> {
        Arc::clone(&self.session)
    }

    /// Collect owned notifications from connected edits until the host
    /// drains this phase. Nested operations join the current phase. The
    /// guard holds neither the store lock nor a World borrow while running.
    pub fn defer_outputs(&self) -> Option<OutputPhase<'_>> {
        let guard = self.arena.lock();
        let mut phases = guard.phases.borrow_mut();
        let thread = std::thread::current().id();
        if phases.iter().any(|phase| phase.thread == thread) {
            return None;
        }
        phases.push(Deferred { thread, records: Vec::new() });
        Some(OutputPhase { store: self, thread, local: std::marker::PhantomData })
    }

    #[track_caller]
    pub fn inspect<R>(&self, f: impl FnOnce(&crate::World) -> R) -> R {
        self.read_at(Location::caller(), f)
    }

    #[track_caller]
    pub fn update<R>(&self, f: impl FnOnce(&mut crate::World) -> R) -> R {
        self.write_at(Location::caller(), f)
    }

    pub fn read_at<R>(&self, caller: &'static Location<'static>, f: impl FnOnce(&crate::World) -> R) -> R {
        self.arena.lock().read(caller, f)
    }

    /// Queue a synchronous host callback that needs to borrow this store
    /// again. The edit retains the store lock until callbacks finish.
    pub fn after_edit(&self, callback: impl FnOnce() + Send + 'static) {
        let access = self.arena.lock();
        if access.world.try_borrow().is_ok() {
            callback();
        } else {
            access.after_edit.borrow_mut().push(Box::new(callback));
        }
    }

    pub fn write_at<R>(&self, caller: &'static Location<'static>, f: impl FnOnce(&mut crate::World) -> R) -> R {
        self.edit(&self.arena.lock(), caller, f)
    }

    fn edit<R>(
        &self,
        access: &WorldAccess,
        caller: &'static Location<'static>,
        f: impl FnOnce(&mut crate::World) -> R,
    ) -> R {
        access.write(caller, |world| {
            let result = f(world);
            self.has_teams.store(world.has_teams(), std::sync::atomic::Ordering::Release);
            result
        })
    }

    /// Commit a host edit and return any events ready for delivery. The World
    /// borrow ends here. A returned batch keeps only the store lock until
    /// the host binds any live network destination and consumes the batch.
    pub fn commit_at<R>(
        &self,
        caller: &'static Location<'static>,
        f: impl FnOnce(&mut crate::World) -> R,
    ) -> (R, Option<OutputBatch<'_>>) {
        self.commit_phase(caller, |world| (f(world), true))
    }

    fn commit_phase<R>(
        &self,
        caller: &'static Location<'static>,
        f: impl FnOnce(&mut crate::World) -> (R, bool),
    ) -> (R, Option<OutputBatch<'_>>) {
        let guard = self.arena.lock();
        let (result, outputs) = self.edit(&guard, caller, |world| {
            let (result, edited) = f(world);
            (result, if edited { world.take_outputs() } else { None })
        });
        let ready = outputs.and_then(|records| guard.ready_outputs(records));
        (result, ready.map(|records| OutputBatch { _guard: guard, records }))
    }
}

impl Default for WorldStore {
    fn default() -> Self {
        Self::new(crate::World::new())
    }
}

impl GameWorld for std::sync::Weak<WorldStore> {
    fn access(&self, _: &'static Location<'static>) -> Access<'_> {
        Access::StandaloneVm(self)
    }
}

impl GameWorld for WorldStore {
    fn access(&self, _: &'static Location<'static>) -> Access<'_> {
        Access::Standalone(self)
    }
}

struct Deferred {
    thread: std::thread::ThreadId,
    records: Vec<Output>,
}

/// Only the thread that began a phase can consume its records. An aborted
/// phase drops undelivered notifications instead of leaking them to a later tick.
#[must_use]
pub struct OutputPhase<'a> {
    store: &'a WorldStore,
    thread: std::thread::ThreadId,
    local: std::marker::PhantomData<std::rc::Rc<()>>,
}

impl OutputPhase<'_> {
    /// Drain in waves. Notifications generated by delivery join the next
    /// wave after every record that was already pending.
    pub fn take_pending(&self) -> Option<Vec<Output>> {
        self.store.arena.lock().pending_for(self.thread)
    }
}

impl Drop for OutputPhase<'_> {
    fn drop(&mut self) {
        let guard = self.store.arena.lock();
        let mut phases = guard.phases.borrow_mut();
        if let Some(i) = phases.iter().position(|phase| phase.thread == self.thread) {
            phases.swap_remove(i);
        }
    }
}

/// Owns the simulation world and checks each leaf borrow, independently of any
/// other world on the thread. The game synchronizes access between threads.
/// Even a read requires an exclusive borrow because callbacks may mutate the
/// world. A nested call must fail before it can observe the borrowed state.
pub struct WorldAccess {
    recording: Arc<Recording>,
    shared: Arc<SharedWorld>,
    world: RefCell<crate::World>,
    phases: RefCell<Vec<Deferred>>,
    after_edit: RefCell<Vec<Box<dyn FnOnce() + Send>>>,
    caller: Cell<&'static Location<'static>>,
}

impl WorldAccess {
    pub fn new(world: crate::World) -> Self {
        Self {
            recording: Arc::clone(&world.shared.recording),
            shared: Arc::clone(&world.shared),
            world: RefCell::new(world),
            phases: RefCell::default(),
            after_edit: RefCell::default(),
            caller: Cell::new(Location::caller()),
        }
    }

    fn pending_for(&self, thread: std::thread::ThreadId) -> Option<Vec<Output>> {
        let mut phases = self.phases.borrow_mut();
        let phase = phases.iter_mut().find(|p| p.thread == thread)?;
        (!phase.records.is_empty()).then(|| std::mem::take(&mut phase.records))
    }

    fn ready_outputs(&self, mut batch: Vec<Output>) -> Option<Vec<Output>> {
        let mut phases = self.phases.borrow_mut();
        if phases.is_empty() {
            return Some(batch);
        }
        let thread = std::thread::current().id();
        let Some(phase) = phases.iter_mut().find(|p| p.thread == thread) else { return Some(batch) };
        // A live unit or media link, the current replant destination and
        // active capture scopes can all expire at the next operation. Flush
        // the entire prefix at any such record, preserving production order.
        let barrier = !batch.iter().all(Output::can_defer);
        if phase.records.is_empty() {
            if barrier {
                return Some(batch);
            }
            phase.records = batch;
        } else {
            phase.records.append(&mut batch);
        }
        barrier.then(|| std::mem::take(&mut phase.records))
    }

    /// Clone the session handle, leaving the game-state borrow untouched.
    pub fn recording(&self) -> Arc<Recording> {
        Arc::clone(&self.recording)
    }

    pub fn shared(&self) -> Arc<SharedWorld> {
        Arc::clone(&self.shared)
    }

    /// The area tables have their own synchronization. They stay accessible
    /// during final release, which can run inside unit teardown.
    pub fn areas(&self) -> Arc<AreaRecords> {
        Arc::clone(&self.shared.areas)
    }

    /// Read this owner directly, without consulting registered hooks.
    #[track_caller]
    pub fn inspect<R>(&self, f: impl FnOnce(&crate::World) -> R) -> R {
        self.read(Location::caller(), f)
    }

    /// Mutate this owner directly, without consulting registered hooks.
    #[track_caller]
    pub fn update<R>(&self, f: impl FnOnce(&mut crate::World) -> R) -> R {
        self.write(Location::caller(), f)
    }

    fn borrow(&self, caller: &'static Location<'static>) -> RefMut<'_, crate::World> {
        let world = self.world.try_borrow_mut().unwrap_or_else(|_| {
            panic!("nested World access on same thread: inner at {caller}, outer already held at {}", self.caller.get())
        });
        // Only read on contention. The RefMut, including on unwind, determines
        // whether there is an active caller and releases the borrow on drop.
        self.caller.set(caller);
        world
    }

    pub fn read<R>(&self, caller: &'static Location<'static>, f: impl FnOnce(&crate::World) -> R) -> R {
        f(&self.borrow(caller))
    }

    pub fn write<R>(&self, caller: &'static Location<'static>, f: impl FnOnce(&mut crate::World) -> R) -> R {
        // A panicking edit can leave records in World even though delivery
        // never ran. Preserve any records queued by earlier standalone edits.
        struct Edit<'a> {
            world: RefMut<'a, crate::World>,
            before: Option<usize>,
            access: &'a WorldAccess,
        }
        impl Drop for Edit<'_> {
            fn drop(&mut self) {
                if let Some(before) = self.before {
                    self.world.outputs.truncate(before);
                    self.access.after_edit.borrow_mut().clear();
                }
            }
        }
        let world = self.borrow(caller);
        let before = Some(world.outputs.len());
        let mut edit = Edit { world, before, access: self };
        let result = f(&mut edit.world);
        edit.before = None;
        drop(edit);
        let callbacks = self.after_edit.take();
        for callback in callbacks {
            callback();
        }
        result
    }
}

#[cfg(any(test, feature = "test-world"))]
mod fixture {
    use super::*;

    #[track_caller]
    pub fn with_world<R>(f: impl FnOnce(&crate::World) -> R) -> R {
        with_world_at(Location::caller(), f)
    }

    #[track_caller]
    pub fn with_world_mut<R>(f: impl FnOnce(&mut crate::World) -> R) -> R {
        with_world_mut_at(Location::caller(), f)
    }

    pub fn with_world_at<R>(caller: &'static Location<'static>, f: impl FnOnce(&crate::World) -> R) -> R {
        TEST_WORLD.with(|cell| cell.read(caller, f))
    }

    pub fn with_world_mut_at<R>(caller: &'static Location<'static>, f: impl FnOnce(&mut crate::World) -> R) -> R {
        TEST_WORLD.with(|cell| cell.write(caller, f))
    }
}

#[cfg(any(test, feature = "test-world"))]
pub use fixture::{with_world, with_world_at, with_world_mut, with_world_mut_at};

/// The session resources needed by the two phases of game startup.
#[derive(Clone)]
pub struct GameSession {
    pub ai: Arc<crate::ai::Session>,
    pub shared: Arc<SharedWorld>,
}

impl Default for GameSession {
    fn default() -> Self {
        let shared = Arc::new(SharedWorld::default());
        let ai = Arc::new(crate::ai::Session::with_outputs(shared.recording.clone(), shared.log.clone()));
        Self { shared, ai }
    }
}

impl GameSession {
    /// Publish this session's stable RTS records before host initialization.
    /// Release the arena before database compilation or network callbacks.
    pub fn publish(world: &mut crate::World, records: super::view::PublishedWorld) -> Self {
        world.published_rts = Some(records);
        Self { ai: world.ai_session.clone(), shared: world.shared.clone() }
    }
}

#[test]
fn tick_resources_do_not_wait_for_world_edits_or_retain_the_rules() {
    use std::{sync::mpsc, time::Duration};
    let store = WorldStore::default();
    let other = WorldStore::default();
    let data = Arc::new(ee_data::tables::SimulationData::default());
    store.update(|world| world.install_data(data.clone()));
    assert_eq!(Arc::strong_count(&data), 2);
    let owner: &dyn GameWorld = &store;
    std::thread::scope(|scope| {
        let (send, receive) = mpsc::channel();
        let guard = store.arena.lock();
        scope.spawn(move || send.send(owner.tick_session().unwrap()).unwrap());
        let session = receive.recv_timeout(Duration::from_secs(5));
        drop(guard);
        let session = session.expect("session lookup blocked on the world");
        store.update(|world| world.install_data(Default::default()));
        assert_eq!(Arc::strong_count(&data), 1);
        assert!(!std::ptr::eq(session, other.session.as_ref()));
    });
}

#[test]
fn shuffle_resumes_the_same_swap_sequence_after_an_observer_reseeds() {
    let store = Arc::new(WorldStore::default());
    let order = store.inspect(crate::World::gameplay_shuffle);
    let shared = store.shared();

    shared.random.set_trace_in(move |stream, seed, world: &mut crate::World| {
        stream.set_trace(None);
        {
            let world = &mut *world;
            {
                assert_eq!(world.shared.random.seed(), seed);
                world.shared.random.set_seed(72);
            }
        };
    });
    let mut actual = [1, 2, 3, 4, 5, 6, 7, 8];
    let mut expected = actual;
    let stream = ee_base::random::RandomStream::default();
    crate::units::uu_direct::ai_random_shuffle(&mut expected, |lo, hi| {
        let index = stream.generate_int(lo, hi);
        if hi == 1 {
            stream.set_seed(72);
        }
        index
    });
    assert!(store.update(|world| order.apply(store.as_ref(), &mut actual, world)));
    assert_eq!(actual, expected);
    assert_eq!(shared.random.seed(), stream.seed());

    let other = WorldStore::default();
    assert!(!other.update(|world| order.apply(&other, &mut actual, world)));
    assert_eq!(actual, expected);
    assert_eq!(other.shared().random.seed(), 1);
}

#[test]
fn pending_draw_rejects_a_stale_session_before_and_after_delivery() {
    let store = Arc::new(WorldStore::default());
    let other = WorldStore::default();
    let first = store.shared();
    let expected = ee_base::random::RandomStream::default();
    let wait = store.inspect(crate::World::defer_gameplay_draw);
    assert!(other.update(|world| wait.finish(&other, world)).is_none());
    assert_eq!(first.random.seed(), expected.seed());
    assert_eq!(other.shared().random.seed(), expected.seed());

    first.random.set_trace_in(move |stream, _, world: &mut crate::World| {
        stream.set_trace(None);
        {
            let world = &mut *world;
            *world = crate::World::new()
        };
    });
    let wait = store.update(|world| world.try_gameplay_draw().expect_err("observer requires delivery"));
    assert_eq!(first.random.seed(), expected.seed());
    assert!(store.update(|world| wait.finish(store.as_ref(), world)).is_none());
    assert_eq!(store.inspect(|world| world.shared.random.seed()), expected.seed());
    expected.generate();
    assert_eq!(first.random.seed(), expected.seed());
}

#[test]
fn traced_draw_commits_in_the_requesting_edit_and_resumes_after_delivery() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    struct Counted {
        owner: TestOwner,
        edits: AtomicUsize,
    }
    impl GameWorld for Counted {
        fn write(&self, caller: &'static Location<'static>, edit: &mut dyn FnMut(&mut crate::World)) {
            self.edits.fetch_add(1, Ordering::Relaxed);
            self.owner.write(caller, edit);
        }
    }
    let world = crate::World::new();
    let stream = world.shared.random.clone();
    let owner = Arc::new(Counted { owner: TestOwner(std::sync::Mutex::new(world)), edits: AtomicUsize::new(0) });
    let observer = owner.clone();
    stream.set_trace_in(move |stream, _, world: &mut crate::World| {
        stream.set_trace(None);
        assert_eq!(observer.edits.load(Ordering::Relaxed), 1);
        world.restore_gameplay_seed(73);
    });
    let game = owner.as_ref() as &dyn GameWorld;
    let result = game.update(|w| {
        game.draw_phase(
            |world, resumed| match resumed {
                None => DrawStep::Wait((), world.try_gameplay_draw().expect_err("traced draw")),
                Some(((), value)) => DrawStep::Done(Some((value, world.gameplay_seed()))),
            },
            w,
        )
    });
    assert_eq!(result, Some((ee_base::random::RandomStream::default().generate(), 73)));
    assert_eq!(owner.edits.load(Ordering::Relaxed), 1);
}

#[test]
fn delivered_draw_cannot_resume_after_replacement_even_if_the_old_session_survives() {
    let store = WorldStore::default();
    let original = store.shared();
    let wait = store.inspect(crate::World::defer_gameplay_draw);
    let delivered = store.update(|world| wait.deliver(&store, world)).unwrap();
    let seed = original.random.seed();
    store.update(|world| *world = crate::World::new());
    assert_eq!(store.inspect(|world| delivered.resume(world)), None);
    assert_ne!(seed, store.inspect(crate::World::gameplay_seed));
}

#[test]
fn a_pending_draw_neither_retains_the_session_nor_redirects_to_another_owner() {
    let wait = crate::World::new().defer_gameplay_draw();
    assert!(wait.0.upgrade().is_none());
    let other = WorldStore::default();
    assert!(other.update(|world| wait.finish(&other, world)).is_none());
    assert_eq!(other.shared().random.seed(), 1);
}

#[test]
fn commit_publishes_team_presence_before_delivery_and_retains_the_store_lock() {
    let mut world = crate::World::new();
    world.teams = Arc::new(vec![vec![1, 2]]);
    let first = WorldStore::new(world);
    let other = WorldStore::default();
    assert!(first.has_teams());
    assert!(!other.has_teams());
    let (tick, batch) = first.commit_at(Location::caller(), |w| {
        w.teams = Arc::default();
        assert!(first.has_teams());
        w.request_replant(17);
        w.note_tick();
        w.tick_count()
    });
    let batch = batch.unwrap();
    assert_eq!(tick, 1);
    assert_eq!(first.inspect(crate::World::tick_count), tick);
    std::thread::scope(|scope| {
        scope.spawn(|| {
            assert!(first.arena.try_lock().is_none());
            assert!(!first.has_teams());
        });
    });
    assert_eq!(batch.into_records(), [Output::ProposeReplant { unit_id: crate::ids::SavedUnitId::new(17) }]);
    first.update(|w| w.teams = Arc::new(vec![vec![3]]));
    assert!(first.has_teams());
    assert!(!other.has_teams());
}

#[test]
fn world_borrows_are_local_to_the_owner_and_exclusive_between_threads() {
    let first = WorldStore::default();
    let second = WorldStore::default();
    let caller = Location::caller();
    first.write_at(caller, |_| {
        second.read_at(caller, |_| ());
        std::thread::scope(|scope| {
            scope.spawn(|| assert!(first.arena.try_lock().is_none()));
        });
    });
    assert!(first.arena.try_lock().is_some());
}

#[cfg(test)]
mod phase_tests {
    use super::*;
    use std::sync::Mutex;

    #[derive(Default)]
    struct Session {
        store: WorldStore,
        delivered: Mutex<Vec<Vec<Output>>>,
    }

    impl GameWorld for Session {
        fn access(&self, _: &'static Location<'static>) -> Access<'_> {
            Access::Connected { store: &self.store, sink: self }
        }
    }

    impl OutputSink for Session {
        fn deliver(&self, batch: OutputBatch<'_>) {
            self.delivered.lock().unwrap().push(batch.into_records());
        }
    }

    fn notify(owner: &dyn GameWorld, value: u8) {
        owner.update(|world| world.improvement_rejected(vec![value]));
    }

    fn notice(value: u8) -> Output {
        Output::ImprovementRejected(vec![value])
    }

    #[test]
    fn read_only_preparation_leaves_pending_output_for_the_next_committed_edit() {
        let session = Session::default();
        let owner: &dyn GameWorld = &session;
        session.store.update(|world| world.improvement_rejected(vec![1]));
        let apply = |ready: bool| {
            owner.prepare_update(|_| {
                if !ready {
                    return ControlFlow::Break(false);
                }
                ControlFlow::Continue(|world: &mut crate::World| {
                    world.improvement_rejected(vec![2]);
                    true
                })
            })
        };
        assert!(!apply(false));
        assert!(session.delivered.lock().unwrap().is_empty());
        assert!(apply(true));
        assert_eq!(*session.delivered.lock().unwrap(), [vec![notice(1), notice(2)]]);
    }

    #[test]
    fn presentation_alerts_can_wait_for_the_end_of_the_phase() {
        use crate::world::outputs::PlayerAlert;
        let session = Session::default();
        let owner: &dyn GameWorld = &session;
        let phase = session.store.defer_outputs().unwrap();
        let ping = PlayerAlert::Ping { x: 3, y: 7 };
        owner.update(|world| world.player_alert(PlayerAlert::StopPing));
        owner.update(|world| world.player_alert(ping));
        assert!(session.delivered.lock().unwrap().is_empty());
        assert_eq!(
            phase.take_pending(),
            Some(vec![Output::PlayerAlert(PlayerAlert::StopPing), Output::PlayerAlert(ping)])
        );
    }

    #[test]
    fn deferred_notifications_precede_spells_and_capture_records() {
        use crate::tech::calamity_record::OrderObservation;
        let session = Session::default();
        let owner: &dyn GameWorld = &session;
        let phase = session.store.defer_outputs().unwrap();
        notify(owner, 1);
        owner.update(|world| owner.flush_before_transaction(world));
        owner.update(|world| owner.flush_before_transaction(world));
        notify(owner, 2);
        owner.update(|world| OrderObservation::SpecialLocation.emit(owner, world));
        assert_eq!(
            *session.delivered.lock().unwrap(),
            [vec![notice(1)], vec![notice(2), Output::ObserveOrder(OrderObservation::SpecialLocation)]]
        );
        assert!(phase.take_pending().is_none());
    }

    #[test]
    fn replant_flushes_the_prefix_before_a_route_can_change() {
        let session = Session::default();
        let owner: &dyn GameWorld = &session;
        let phase = session.store.defer_outputs().unwrap();
        notify(owner, 1);
        notify(owner, 2);
        assert!(session.delivered.lock().unwrap().is_empty());
        owner.update(|world| world.request_replant(3));
        assert_eq!(
            *session.delivered.lock().unwrap(),
            [vec![notice(1), notice(2), Output::ProposeReplant { unit_id: crate::ids::SavedUnitId::new(3) }]]
        );
        notify(owner, 4);
        assert_eq!(phase.take_pending(), Some(vec![notice(4)]));
        assert_eq!(phase.take_pending(), None);
    }

    #[test]
    fn reentry_appends_after_the_detached_wave_and_phases_are_local() {
        let session = Session::default();
        let other = Session::default();
        let phase = session.store.defer_outputs().unwrap();
        notify(&session, 1);
        notify(&other, 9);
        notify(&session, 2);
        std::thread::scope(|scope| {
            scope.spawn(|| notify(&session, 8));
        });
        let mut seen = Vec::new();
        while let Some(wave) = phase.take_pending() {
            for item in wave {
                if item == notice(1) {
                    assert!(session.store.defer_outputs().is_none());
                    notify(&session, 3);
                }
                seen.push(item);
            }
        }
        assert_eq!(seen, [notice(1), notice(2), notice(3)]);
        assert_eq!(*other.delivered.lock().unwrap(), [vec![notice(9)]]);
        assert_eq!(*session.delivered.lock().unwrap(), [vec![notice(8)]]);
    }

    #[test]
    fn callbacks_reenter_after_the_edit_in_order_and_unwinding_discards_them() {
        let store = std::sync::Arc::new(WorldStore::default());
        let failed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            store.update(|_| {
                store.after_edit(|| panic!("abandoned callback"));
                panic!("abandon edit");
            });
        }));
        assert!(failed.is_err());
        store.update(|world| {
            for unit in [1, 2] {
                let target = store.clone();
                store.after_edit(move || target.update(|world| world.request_replant(unit)));
            }
            assert!(!world.has_outputs());
        });
        let expected = [1, 2].map(|id| Output::ProposeReplant { unit_id: crate::ids::SavedUnitId::new(id) });
        assert_eq!(store.update(|world| world.take_outputs()).unwrap(), expected);
    }

    #[test]
    fn unwind_drops_pending_and_uncommitted_records_and_restores_immediate_delivery() {
        let session = Session::default();
        let owner: &dyn GameWorld = &session;
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _phase = session.store.defer_outputs().unwrap();
            notify(owner, 1);
            owner.update(|world| {
                world.request_replant(2);
                panic!("abandon this edit");
            });
        }));
        assert!(result.is_err());
        notify(owner, 3);
        assert_eq!(*session.delivered.lock().unwrap(), [vec![notice(3)]]);
    }
}

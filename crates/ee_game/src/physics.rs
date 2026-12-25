//! The physics worker owns the timing, input and save queues for one session.
//! Tick, checksum and save code resolve records for one operation at a time.
//! The request queue is unlocked before calling back into the game.
//! Preserve the order of trace writes and random draws during replay.

// the C++'s own casts (`long` and `unsigned long` are 32-bit here, 64-bit on LP64)
#![allow(
    clippy::unnecessary_cast,
    clippy::excessive_precision,
    clippy::collapsible_if,
    clippy::neg_cmp_op_on_partial_ord
)]

mod input;
mod messages;
mod out_of_synch;
mod outcome;
mod saving;
mod ticks;

use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use crate::rts::physics::{Plain, TickBatch};

use ee_sim::ids::NetSlot;
use ee_sim::netmsg::bodies::DaylightCommand;
use ee_sim::netmsg::session::Leaver;
use ee_sim::units::game_over::{VictoryCheck, VictoryEvent};
use ee_sim::units::physics_tick::{CivNotice, CivTimer, PhysicsTick};
use ee_sim::units::tick_driver::{CivilizationInputs, PathStep, TickDriver, TickLog, WeatherManager, WeatherStep};

use ee_base::fs::spec::FileSpec;
#[cfg(test)]
use ee_base::math::transform::RotationOrder;
#[cfg(test)]
use ee_base::math::types::{GeTransformation, GeVector};
use ee_base::time::{current_time, TimeOfDay};
use ee_sim::units::group_obj::PlayerGroups;
use ee_sim::units::physics_save::EeUnitsPhysicsSaved;

use crate::gamecpp as gc;
use crate::lle::nemsg::{self, NetMessage};
use crate::sim_world::WorldScope;
use ee_sim::world::view::{Header, WorldView};

use input::{drain_input, report_statistics, Report};
pub(crate) use messages::{PhysicsTimer, WorkerMessage};
use out_of_synch::out_of_synch_checksum;
use outcome::present_outcome;
pub(crate) use saving::load_multiplayer;
pub use saving::physics_save;
use saving::{auto_save, serve_load_save_requests};
#[cfg(test)]
use saving::{begin_load, network_counters};
pub(crate) use ticks::finish_editor_load;
#[cfg(not(test))]
use ticks::scenario_id;
use ticks::{effect_manager, physics_log, tick};

/// The saves asked for, run between ticks. A worker takes them from when it is ready until it is retired.
#[derive(Default)]
struct SaveRequests {
    taking: bool,
    waiting: VecDeque<NetMessage>,
}

/// `EEPhysics`' own members after its two records (game core round 27: the class is a Rust allocation,
/// [`EePhysicsObject`]; EEPhysics.cpp is gone). The session owns its random stream.
#[derive(Default)]
pub struct EePhysicsMembers {
    /// the user-input messages executed (Init clears it; part of the out-of-synch checksum)
    pub input_messages_processed: Plain<i32>,
    /// GetOutOfSynchChecksum's last result (written, never read)
    pub last_out_of_synch_checksum: Plain<u32>,
    requests: std::sync::Mutex<SaveRequests>,
    /// Wall-time reporting belongs to the worker issuing local input.
    report: std::sync::Mutex<Option<Report>>,
    restart: TimerRestart,
}

/// A start message can arrive while the network thread holds its send
/// locks and waits for the timer. Only the last timestamp matters until
/// a tick or transfer uses it. Offset by one to retain both 0 and MAX.
#[derive(Default)]
struct TimerRestart(AtomicU64);

impl TimerRestart {
    fn submit(&self, now: u32) {
        self.0.store(u64::from(now) + 1, Ordering::Release);
    }

    #[cfg(test)]
    fn pending(&self) -> bool {
        self.0.load(Ordering::Acquire) != 0
    }

    fn discard(&self) {
        self.0.store(0, Ordering::Release);
    }

    fn take(&self) -> Option<i32> {
        self.0.swap(0, Ordering::AcqRel).checked_sub(1).map(|now| now as i32)
    }
}

/// The worker observes the timing published by its own World.
pub struct EePhysicsObject {
    pub rts: crate::rts::physics::EeRtsPhysicsFields,
    pub shared: std::sync::Arc<ee_sim::world::game_hooks::SharedWorld>,
    pub members: EePhysicsMembers,
    pub(crate) owner: &'static crate::sim_world::WorldCell,
}

#[cfg(test)]
impl Default for EePhysicsObject {
    fn default() -> Self {
        Self {
            owner: crate::sim_world::cell(),
            shared: Default::default(),
            rts: Default::default(),
            members: Default::default(),
        }
    }
}

/// A request may run game code that enqueues another request. Keep the
/// queue borrow limited to a single operation, including during teardown.
fn with_requests<R>(p: &EePhysicsObject, f: impl FnOnce(&mut SaveRequests) -> R) -> R {
    f(&mut p.members.requests.lock().unwrap_or_else(|e| e.into_inner()))
}

fn drain_requests<R>(p: &EePhysicsObject, mut run: impl FnMut(&NetMessage) -> R) -> Option<R> {
    let mut last = None;
    while let Some(request) = with_requests(p, |requests| requests.waiting.pop_front()) {
        last = Some(run(&request));
    }
    last
}

impl EePhysicsObject {
    /// Whether this worker is ready and not yet retired.
    fn works(&self) -> bool {
        with_requests(self, |requests| requests.taking)
    }

    /// A save and a tick both serialize the input take with the snapshot.
    /// A load already owns the destination and calls timing_snapshot_in.
    fn timing_snapshot(&self, sim_world: &mut ee_sim::World) -> Result<EeUnitsPhysicsSaved, i32> {
        self.timing_snapshot_in(sim_world)
    }

    /// The clock of this worker's session, all zero once another World has taken its place.
    pub(crate) fn saved(&self, world: &ee_sim::World) -> EeUnitsPhysicsSaved {
        if std::sync::Arc::ptr_eq(&self.shared, &world.shared) {
            world.saved_physics()
        } else {
            Default::default()
        }
    }

    /// The ticks owed, asked by the physics thread between its World edits.
    pub(crate) fn ticks_to_process(&self) -> u32 {
        self.owner.inspect(std::panic::Location::caller(), |world| self.saved(world).ticks_to_process)
    }

    fn timing_snapshot_in(&self, world: &mut ee_sim::World) -> Result<EeUnitsPhysicsSaved, i32> {
        if !std::sync::Arc::ptr_eq(&self.shared, &world.shared) {
            return Err(ee_base::fs::Error::Failed.code());
        }
        Ok(world.physics_snapshot(self.members.restart.take()))
    }

    fn install_loaded_clock(&self, world: &mut ee_sim::World, loaded: EeUnitsPhysicsSaved) -> Result<(), i32> {
        if !std::sync::Arc::ptr_eq(&self.shared, &world.shared) {
            return Err(ee_base::fs::Error::Failed.code());
        }
        // Commit even on a short read. A start during RTS I/O is
        // superseded by this commit. A later start remains pending.
        self.members.restart.discard();
        world.install_legacy_physics(loaded);
        Ok(())
    }

    fn reset_clock(&self, world: &mut ee_sim::World, start: i32, previous: i32) -> bool {
        if !std::sync::Arc::ptr_eq(&self.shared, &world.shared) {
            return false;
        }
        self.members.restart.discard();
        world.reset_physics(start, previous);
        true
    }

    /// The scheduler has signaled completion and the session detached this worker.
    /// Reject future requests and drop the pending ones before retiring the thread.
    pub(crate) fn destroy(self: Arc<Self>, sim_world: &mut ee_sim::World) {
        // A replacement installed on the same cell may share the clock.
        let replacement = self.owner.try_physics().is_some_and(|live| {
            !std::ptr::eq(live.worker(), self.as_ref()) && Arc::ptr_eq(&self.shared, &live.worker().shared)
        });
        if !replacement {
            if Arc::ptr_eq(&self.shared, &sim_world.shared) && Arc::ptr_eq(&self.shared, &self.owner.shared()) {
                ee_sim::World::retire_clock(sim_world);
            } else {
                // A detached physics object must not clear another world's pending load.
                self.shared.clock.retire_detached();
            }
        }
        drop(with_requests(&self, std::mem::take));
        #[cfg(not(test))]
        crate::rts::physics::physics_destruct(&self);
    }
}

/// The scheduler waits for startup to publish the worker before entering the loop.
pub(crate) fn new_physics(
    owner: &'static crate::sim_world::WorldCell,
    sim_world: &mut ee_sim::World,
) -> Arc<EePhysicsObject> {
    let shared = Arc::clone(&sim_world.shared);
    let worker = Arc::new(EePhysicsObject { owner, shared, rts: Default::default(), members: Default::default() });
    #[cfg(not(test))]
    crate::rts::physics::physics_construct(
        &worker,
        crate::rts::physics::PhysicsConfig {
            default_ticks_per_second: 1,
            priority: ee_base::ts::ThreadPriority::TimeCritical,
        },
        sim_world,
    );
    with_requests(&worker, |requests| requests.taking = true);
    Physics::from_worker(Arc::clone(&worker)).init(sim_world);
    worker
}

#[cfg(not(test))]
mod sys {
    pub(super) fn blink_game_options() {
        if crate::civilization::civ_direct::current_form_is_main_game() {
            crate::ui_host::ui_direct::options_button_blink();
        }
    }
    pub use crate::civilization::civ_whole_ffi::civ_builder_set_blinking;
    pub(super) use crate::commands::area_effect_ffi::record_area_tick;
    pub(super) use crate::rts::physics::{physics_load, physics_save, physics_set_speed, physics_timer};
    pub(super) fn check_store(
        owner: &crate::sim_world::WorldCell,
        at: u64,
        tick: Option<u32>,
        sim_world: &mut ee_sim::World,
    ) {
        let publish = {
            let w = &mut *sim_world;
            ee_sim::units::us_check::game::check_store(w, at, tick)
        };
        crate::sim_world::check_capture(&owner.shared.recording, publish());
    }
}

#[cfg(test)]
mod sys {
    pub(super) fn blink_game_options() {
        panic!("no UI in the tests")
    }
    pub fn physics_timer(_: &super::EePhysicsObject, _: super::PhysicsTimer) {
        panic!("no engine in the tests")
    }
    pub fn physics_load(_: &super::EePhysicsObject, _: &mut ee_base::fs::GameFile, _: &mut ee_sim::World) -> i32 {
        panic!("no engine in the tests")
    }
    pub fn physics_save(_: &super::EePhysicsObject, _: &mut ee_base::fs::GameFile, _seed: u32) -> i32 {
        panic!("no engine in the tests")
    }
    pub(super) fn check_store(_: &crate::sim_world::WorldCell, _: u64, _: Option<u32>, _sim_world: &mut ee_sim::World) {
        panic!("no world in the tests")
    }
    pub fn record_area_tick(_: &ee_sim::world::game_hooks::SharedWorld, _: f32, _sim_world: &mut ee_sim::World) {
        panic!("no world in the tests")
    }
    pub fn civ_builder_set_blinking(_: bool, _sim_world: &mut ee_sim::World) -> i32 {
        panic!("no UI in the tests")
    }
}

pub(crate) fn show_dialog(
    owner: &crate::sim_world::WorldCell,
    id: ee_sim::scenario::round::DialogId,
    sim_world: &mut ee_sim::World,
) {
    #[cfg(test)]
    let _ = (owner, id, sim_world);
    #[cfg(not(test))]
    {
        crate::gamecpp::scenario_host::show_dialog(owner, scenario_id(sim_world), id, sim_world);
    }
    #[cfg(test)]
    panic!("no world in the tests");
}
/// The timer may call back before returning its actual frequency. Sample
/// the receiving worker's multiplier afterwards.
#[cfg(not(test))]
fn program_rate(p: &EePhysicsObject, interval: f32, sim_world: &ee_sim::World) -> (u32, f32) {
    let frequency = sys::physics_set_speed(p, interval);
    (frequency, sim_world.rts_record.game_speed)
}

#[cfg(test)]
fn program_rate(_: &EePhysicsObject, _: f32, _: &ee_sim::World) -> (u32, f32) {
    panic!("no engine in the tests")
}

/// Init and the batch driver hold the receiving world's
/// frame guard. Admit a rate even for an idle batch or unchanged interval.
pub(crate) fn set_frame_rate(
    p: &EePhysicsObject,
    _owner: &crate::sim_world::WorldCell,
    receiver: &ee_sim::world::game_hooks::SharedWorld,
    interval: f32,
    sim_world: &mut ee_sim::World,
) {
    let (frequency, speed) = program_rate(p, interval, sim_world);
    sim_world.admit_timer_rate(receiver, frequency, speed);
}

/// `new EEMRecord(kind, {values})` (a Rust record: gamecpp mrecord.rs), its members integers.
fn int_record(kind: ee_sim::message_ids::GameMessageKind, values: &[i64]) -> NetMessage {
    let values: Vec<_> = values.iter().map(|&v| crate::gamecpp::mrecord::EeGamecppMrValue::integer(v)).collect();
    crate::gamecpp::mrecord::new_record(kind, &values)
}

// ---- the world's, its players' and units' plain members, read through the world view (ee_sim world view.rs)

/// The physics thread holds the world for each entry. Only the published
/// layout is stable across callbacks. Resolve player slots anew on each use.
#[derive(Clone, Copy)]
struct PhysicsFrame<'t> {
    owner: &'static crate::sim_world::WorldCell,
    #[cfg_attr(test, allow(dead_code))]
    token: &'t ee_sim::world::WorldRead<'t>,
    header: Header,
}
impl<'t> PhysicsFrame<'t> {
    fn for_scope(scope: &'t WorldScope) -> Self {
        Self {
            owner: scope.owner.expect("physics world owner"),
            token: scope.token(),
            header: scope.header().expect("a published world"),
        }
    }

    /// The World's published header as it is now.
    fn view(self, sim_world: &ee_sim::World) -> WorldView<'_> {
        self.header.of(sim_world)
    }
    fn current_slot(self, sim_world: &ee_sim::World) -> Option<NetSlot> {
        NetSlot::from_wire(self.view(sim_world).in_arena(sim_world).current_player().expect("local player").slot())
    }
    fn current_result(self, sim_world: &ee_sim::World) -> u32 {
        self.view(sim_world).in_arena(sim_world).current_player().expect("local player").player().saved.game_result
    }
}

/// The client's `has_left_game` (gCommunications an `EEClient`).
fn client_has_left() -> bool {
    gc::session_objs::with_current_client(|t| t.has_left_game)
}

/// `gGamePreferences.settings`' plain members.
fn settings() -> crate::app::settings::EeAppSettingsFields {
    gc::global_objects::settings_snapshot()
}

/// `static_cast<NEMRecord*>(m)->Get<T>(index)` of a `size`-byte member, zero-extended (netrecord.rs, the size
/// verified)
fn ne_get(m: &NetMessage, index: u32, size: usize) -> u64 {
    crate::lle::netrecord::integer(m, index, size)
}

/// A C string for the call.
fn cstr(text: &str) -> Vec<u8> {
    let mut bytes = text.as_bytes().to_vec();
    bytes.push(0);
    bytes
}

fn time() -> u32 {
    current_time()
}

fn time_of_day() -> TimeOfDay {
    TimeOfDay::from_local(&ee_base::plat_core::time::local_time())
}

/// A string of the resource file as a chat log line.
fn chat(id: u32) {
    gc::wstr::add_chat_text(&gc::wstr::text(id as i32));
}

/// A sender stays bound to the worker it was created for. Cloning it
/// never looks up a new session or retargets delayed callbacks.
#[derive(Clone)]
pub(crate) struct Physics(Arc<EePhysicsObject>);

impl Physics {
    pub(crate) fn from_worker(worker: Arc<EePhysicsObject>) -> Self {
        Self(worker)
    }

    /// A delayed UI callback may outlive this worker and must not keep it alive.
    pub(crate) fn downgrade(&self) -> std::sync::Weak<EePhysicsObject> {
        Arc::downgrade(&self.0)
    }

    pub(crate) fn worker(&self) -> &EePhysicsObject {
        &self.0
    }
}

impl EePhysicsObject {
    fn post(&self, request: WorkerMessage) {
        if let Some(thread) = self.rts.thread.get() {
            thread.post(request);
        }
    }
}

impl Physics {
    /// `Init`: the clocks, tick counters and game flags reset; the queued server messages and load/save requests dropped.
    pub(crate) fn init(&self, sim_world: &mut ee_sim::World) {
        let p = self.worker();
        let start = time() as i32;
        let previous = time() as i32;
        if !p.works() || !p.reset_clock(sim_world, start, previous) {
            return;
        }

        self.clear_server_messages();
        drop(with_requests(p, |requests| std::mem::take(&mut requests.waiting)));
        p.members.input_messages_processed.set(0);
        set_frame_rate(p, p.owner, &p.shared, p.shared.clock.timer_seconds(), sim_world);
    }

    /// `ClearServerMessages`: every queued server message dropped.
    pub(crate) fn clear_server_messages(&self) {
        crate::rts::physics::server_queue_clear(self.worker());
    }
}

/// `GetTimeString`: the game speed and the elapsed game time ("<speed> hh:mm:ss"; three digits of hours past 99).
#[cfg(not(test))]
pub(crate) fn physics_time_string(p: &EePhysicsObject) -> String {
    let status = p.owner.status.latest();
    format_game_clock(status.physics.game_clock, status.game_speed)
}

fn format_game_clock(time: f32, speed: f32) -> String {
    let hours: u32 = if time >= 3600000.0 { ee_base::math::um::floor_unsigned(time * 2.7777778e-07) as u32 } else { 0 };
    let mut minutes: u32 = 0;
    if time >= 60000.0 {
        minutes = ((time as u32).wrapping_sub(hours.wrapping_mul(3600000))) / 60000;
    }
    let seconds =
        ((time as u32).wrapping_sub(hours.wrapping_mul(3600000)).wrapping_sub(minutes.wrapping_mul(60000))) / 1000;
    if hours < 100 {
        format!("{:03.2} {:02}:{:02}:{:02}", speed, hours as i32, minutes as i32, seconds as i32)
    } else {
        format!("{:03.2} {:03}:{:02}:{:02}", speed, hours as i32, minutes as i32, seconds as i32)
    }
}

#[test]
fn the_worker_reads_its_posts_including_the_full_dialog_key_before_quitting() {
    let worker = EePhysicsObject::default();
    let thread = worker.rts.thread.get_or_init(|| Arc::new(ee_base::ts::MessageThread::new("test")));
    let requests = [
        WorkerMessage::Timer(PhysicsTimer::Stop),
        WorkerMessage::Timer(PhysicsTimer::Start),
        WorkerMessage::Daylight(DaylightCommand::Toggle),
        WorkerMessage::Daylight(DaylightCommand::Snap),
        WorkerMessage::Dialog(usize::MAX),
        WorkerMessage::AutoSave,
        WorkerMessage::Quit,
    ];
    for request in requests {
        worker.post(request);
    }
    for request in requests {
        assert_eq!(thread.receive(), Some(request));
    }
    assert_eq!(thread.receive(), None);
}

impl Physics {
    /// `QueueMessage`: a save request queued. A retired worker takes none.
    pub(crate) fn queue_message(&self, message: NetMessage) {
        with_requests(self.worker(), |requests| {
            if requests.taking {
                requests.waiting.push_back(message);
            }
        });
    }
}

/// Run while the simulation still holds both units, before it replaces
/// references in scenario objects.
pub(crate) fn swap_camera(
    owner: &crate::sim_world::WorldCell,
    pair: ee_sim::world::outputs::UnitSwap,
    sim_world: &mut ee_sim::World,
) {
    let [old, new] = ({
        let world = &*sim_world;
        pair.handles(world)
    })
    .expect("held swap units");
    crate::gamecpp::camera_io::swap_unit(owner, &owner.camera, old, new, sim_world);
}

/// Scenario references have changed, but the swap queue has yet to release its holders.
pub(crate) fn swap_effects(
    owner: &crate::sim_world::WorldCell,
    pair: ee_sim::world::outputs::UnitSwap,
    sim_world: &mut ee_sim::World,
) {
    let [old, new] = ({
        let world = &*sim_world;
        pair.handles(world)
    })
    .expect("held swap units");
    if let Some(m) = effect_manager(owner, sim_world) {
        m.replace_unit(old, new, sim_world);
    }
}

impl Physics {
    /// `RunOwedTicks`: every owed tick, draining the input queue for more whenever none are left. This thread holds the
    /// gate until the last of them is over, so the physics thread stands still meanwhile: a tick of its own in the
    /// middle of one of these would leave a World that no other machine has. Each step takes the World for itself, as
    /// in every tick.
    pub(crate) fn run_owed_ticks(&self, _: &mut crate::sim_world::ReleasedWorld<'_>) {
        let p = self.worker();
        if !p.works() {
            return;
        }
        let scope = WorldScope::write_session(p.owner);
        while Arc::ptr_eq(&p.shared, &p.owner.shared()) {
            let frame = PhysicsFrame::for_scope(&scope);
            if p.ticks_to_process() == 0 {
                frame.owner.update(std::panic::Location::caller(), |sim_world| drain_input(p, frame, sim_world));
                if p.ticks_to_process() == 0 {
                    break;
                }
            }
            tick(p, frame);
            crate::rts::physics::tick_done(p);
        }
    }

    pub(crate) fn end_game(&self, victory: bool, sim_world: &mut ee_sim::World) {
        let p = self.worker();
        if !Arc::ptr_eq(&p.shared, &sim_world.shared) || !p.works() {
            return;
        }
        let mut scope = WorldScope::outputs(sim_world);
        scope.owner = Some(p.owner);
        scope.apply(|scope| {
            let frame = PhysicsFrame::for_scope(scope);
            present_outcome(frame, VictoryCheck::forced(frame.view(sim_world).into(), victory), sim_world);
        })
    }
}

#[test]
fn game_clock_keeps_hours_past_two_digits() {
    assert_eq!(format_game_clock(0.0, 1.0), "1.00 00:00:00");
    assert_eq!(format_game_clock(3_661_000.0, 0.75), "0.75 01:01:01");
    assert_eq!(format_game_clock(360_000_000.0, 1.5), "1.50 100:00:00");
}

#[test]
fn a_worker_can_return_after_the_shutdown_callback() {
    let physics = Arc::<EePhysicsObject>::default();
    let live = Arc::downgrade(&physics);
    let worker = Arc::clone(&physics);
    let record = worker.as_ref();
    let mut world = ee_sim::World::new();
    // The worker signals completion inside the record borrow. Shutdown
    // may retire its own reference before the worker returns from it.
    {
        physics.destroy(&mut world);
        assert!(core::ptr::eq(record, &*worker));
        assert!(live.upgrade().is_some());
    }
    drop(worker);
    assert!(live.upgrade().is_none());
}

#[cfg(test)]
fn test_save_request() -> NetMessage {
    let kind = ee_sim::message_ids::GameMessageKind::LoadOrSaveGame;
    gc::mrecord::new_record(kind, &[])
}

#[test]
fn delayed_save_callback_cannot_reopen_a_retired_queue() {
    let worker = Arc::<EePhysicsObject>::default();
    with_requests(&worker, |requests| requests.taking = true);
    let old = Physics::from_worker(worker.clone());
    let other = Arc::<EePhysicsObject>::default();
    with_requests(&other, |requests| requests.taking = true);
    let current = Physics::from_worker(other);
    let input = test_save_request();
    old.queue_message(input.clone());
    assert_eq!(input.holders(), 2);
    worker.destroy(&mut ee_sim::World::new());
    assert_eq!(input.holders(), 1);
    old.queue_message(input.clone());
    assert_eq!(input.holders(), 1);
    assert!(with_requests(old.worker(), |requests| requests.waiting.is_empty()));
    assert!(with_requests(current.worker(), |requests| requests.waiting.is_empty()));
    current.queue_message(input.clone());
    assert_eq!(drain_requests(current.worker(), |request| request.is_same(&input)), Some(true));
    assert_eq!(input.holders(), 1);
}

#[test]
fn save_batch_includes_reentrant_requests_and_drops_each() {
    let worker = Arc::<EePhysicsObject>::default();
    with_requests(&worker, |requests| requests.taking = true);
    let record = worker.as_ref();
    let physics = Physics::from_worker(worker.clone());
    let requests = [test_save_request(), test_save_request(), test_save_request()];
    let holders = || requests.each_ref().map(NetMessage::holders);
    physics.queue_message(requests[0].clone());
    physics.queue_message(requests[1].clone());
    assert_eq!(holders(), [2, 2, 1]);

    let mut seen = Vec::new();
    let result = drain_requests(record, |request| {
        let which = requests.iter().position(|known| known.is_same(request)).unwrap();
        if which == 0 {
            physics.queue_message(requests[2].clone());
        }
        if which == 1 {
            assert_eq!(holders(), [1, 2, 2]);
        }
        seen.push(which);
        seen.len()
    });
    assert_eq!(seen, [0, 1, 2]);
    assert_eq!(result, Some(3));
    assert_eq!(holders(), [1, 1, 1]);
    assert_eq!(drain_requests(record, |_| ()), None);
}

#[test]
fn physics_is_borrowed_shared_nested_and_from_two_threads() {
    let sim_world = &mut ee_sim::World::new();
    use core::sync::atomic::Ordering;
    // Shareable: every member the UI and the worker change is an atomic or behind a lock.
    fn shareable<T: Sync>() {}
    shareable::<EePhysicsObject>();
    let physics = Arc::<EePhysicsObject>::default();
    let handle = physics.as_ref();
    // A nested borrow is the same shared object and sees the outer one's writes: neither is a `&mut`.
    let other = Physics::from_worker(Arc::clone(&physics));
    handle.rts.ticks_run.set(3);
    let inner = other.worker();
    assert!(std::ptr::eq(handle, inner));
    inner.rts.ticks_run.set(inner.rts.ticks_run.get() + 1);
    assert_eq!(handle.rts.ticks_run.get(), 4);
    drop(other);
    // The UI and the worker at once.
    let input = test_save_request();
    std::thread::scope(|s| {
        for _ in 0..2 {
            s.spawn(|| {
                for _ in 0..500 {
                    handle.rts.ticks_owed.fetch_add(1, Ordering::Relaxed);
                    with_requests(handle, |requests| requests.waiting.push_back(input.clone()));
                }
            });
        }
    });
    assert_eq!(physics.rts.ticks_owed.load(Ordering::Relaxed), 1000);
    assert_eq!(physics.members.requests.lock().unwrap().waiting.len(), 1000);
    physics.destroy(sim_world);
    assert_eq!(input.holders(), 1);
}

#[test]
fn physics_owns_independent_queues_and_a_world_has_the_original_random_seed() {
    let sim_world = &mut ee_sim::World::new();
    let a = Arc::<EePhysicsObject>::default();
    let b = Arc::<EePhysicsObject>::default();
    a.members.requests.lock().unwrap().waiting.push_back(test_save_request());
    assert!(b.members.requests.lock().unwrap().waiting.is_empty());
    let mut expected =
        ee_base::random::LcgRandom { seed: 1, multiplier: 0x343fd, modulus: 0x8000_0000, increment: 0x269ec3 };
    assert_eq!(sim_world.gameplay_seed(), expected.seed);
    assert_eq!(sim_world.draw().to_bits(), expected.generate().to_bits());
    assert_eq!(sim_world.gameplay_seed(), expected.seed);
    assert_eq!(ee_sim::World::new().gameplay_seed(), 1);
    a.rts.ticks_run.set(7);
    assert_ne!(a.rts.ticks_run.get(), b.rts.ticks_run.get());
    a.destroy(sim_world);
    b.destroy(sim_world);
}

/// Split the caller's game clock reading (in milliseconds).
pub(crate) fn minutes_and_seconds(time: u32) -> (u32, u32) {
    (time / 60_000, time / 1000 % 60)
}

#[test]
fn explicit_hud_times_split_at_minute_boundaries() {
    for (time, expected) in [(999, (0, 0)), (59_999, (0, 59)), (60_000, (1, 0)), (u32::MAX, (71582, 47))] {
        assert_eq!(minutes_and_seconds(time), expected);
    }
}

#[cfg(not(test))]
impl Physics {
    pub(crate) fn tick(&self, scope: &WorldScope) {
        tick(self.worker(), PhysicsFrame::for_scope(scope))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn statistics_deadlines_and_last_reports_are_session_local() {
        let a = EePhysicsObject::default();
        let b = EePhysicsObject::default();
        let start = u32::MAX - 5;
        let mut a_report = a.members.report.lock().unwrap();
        let mut b_report = b.members.report.lock().unwrap();
        let first = a_report.insert(Report::new(start, 99));
        assert!((2500..=4999).contains(&first.period));
        let deadline = start.wrapping_add(first.period);
        assert!(!first.due(deadline));
        assert!(first.due(deadline + 1));
        assert!(!first.changed([0, 0]));
        assert!(first.changed([7, 8]));
        assert!(b_report.is_none());
        let second = b_report.insert(Report::new(start, 99));
        assert!(second.due(deadline + 1));
        assert!(second.changed([7, 8]));
        assert!(!first.due(deadline + 2));
        assert!(!first.changed([7, 8]));
        assert!(first.changed([7, 9]));
        assert!(!second.changed([7, 8]));
    }

    /// The UI thread plays the owed ticks before it changes the host, while the physics thread still runs.
    #[test]
    fn the_owed_ticks_wait_for_the_physics_threads_own_tick() {
        use crate::sim_world::{ready_on_this_thread, ReleasedWorld, WorldCell};
        let _ready = ready_on_this_thread();
        let owner: &'static _ = Box::leak(Box::new(WorldCell::isolated()));
        // a session that has ended meanwhile: it has no ticks left to play, but it learns so only under the gate
        let worker = Arc::new(EePhysicsObject { owner, ..Default::default() });
        with_requests(&worker, |requests| requests.taking = true);
        let tick = WorldScope::write_session(owner);
        let (said, heard) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ready = ready_on_this_thread();
            Physics::from_worker(worker).run_owed_ticks(&mut ReleasedWorld::new(owner));
            said.send(()).unwrap();
        });
        let early = heard.recv_timeout(std::time::Duration::from_millis(200));
        assert!(early.is_err(), "the owed ticks ran in the middle of a tick");
        drop(tick);
        heard.recv_timeout(std::time::Duration::from_secs(20)).expect("the owed ticks still wait");
    }

    #[test]
    fn start_input_does_not_wait_for_clock_access_and_is_consumed_once() {
        let store = ee_sim::world::game_hooks::WorldStore::new(ee_sim::World::new());
        let physics = EePhysicsObject { shared: store.shared(), ..Default::default() };
        let other = EePhysicsObject::default();
        let input = &physics.members.restart;
        std::thread::scope(|scope| {
            let (tx, rx) = std::sync::mpsc::channel();
            let ack = store.update(|world| {
                assert_eq!(world.physics_snapshot(Some(17)).tick_start_time, 17);
                scope.spawn(move || {
                    input.submit(0);
                    input.submit(u32::MAX);
                    tx.send(()).unwrap();
                });
                rx.recv_timeout(std::time::Duration::from_secs(5))
            });
            ack.expect("start must not wait for the receiving World");
        });
        assert_eq!(store.inspect(|world| world.saved_physics()).tick_start_time, 17);
        assert_eq!(other.owner.inspect(std::panic::Location::caller(), |world| other.saved(world)).tick_start_time, 0);
        let sample = || store.update(|world| physics.timing_snapshot_in(world)).unwrap();
        let snapshot = sample();
        assert_eq!((snapshot.tick_start_time, snapshot.previous_tick_start_time), (-1, -1));
        assert!(!input.pending());
        store.update(|world| world.admit_live_batch(1));
        assert!(store.update(|world| PhysicsTick::begin(world, 13)).is_some());
        store.update(|world| world.finish_physics_tick(15));
        let after = sample();
        assert_eq!((after.tick_start_time, after.previous_tick_start_time, after.tick_gap_sum), (13, -1, 14));
        input.submit(0);
        assert_eq!(sample().tick_start_time, 0);
    }

    #[test]
    fn a_paused_save_and_partial_load_preserve_restart_order() {
        let mut world = ee_sim::World::new();
        let physics = EePhysicsObject { shared: world.shared.clone(), ..Default::default() };
        let input = &physics.members.restart;
        input.submit(41);
        let save = physics.timing_snapshot_in(&mut world).unwrap();
        assert_eq!((save.tick_start_time, save.previous_tick_start_time, save.ticks_to_process), (41, 41, 0));
        input.submit(73);
        assert!(begin_load(&physics, &mut ee_sim::World::new()).is_err());
        assert!(input.pending());
        let mut loaded = begin_load(&physics, &mut world).unwrap();
        // The transfer fails after writing just the first timestamp.
        loaded.tick_start_time = 100;
        input.submit(84);
        assert!(physics.install_loaded_clock(&mut ee_sim::World::new(), loaded).is_err());
        assert!(input.pending());
        physics.install_loaded_clock(&mut world, loaded).unwrap();
        let after = physics.timing_snapshot_in(&mut world).unwrap();
        assert_eq!((after.tick_start_time, after.previous_tick_start_time), (100, 73));
        input.submit(93);
        assert_eq!(physics.timing_snapshot_in(&mut world).unwrap().tick_start_time, 93);
        input.submit(94);
        let mut other = ee_sim::World::new();
        other.set_loaded_seed(Some(17));
        assert!(!physics.reset_clock(&mut other, 111, 112));
        assert!(input.pending());
        assert_eq!(other.saved_physics(), Default::default());
        other.restore_loaded_seed();
        assert_eq!(other.gameplay_seed(), 17);
        assert!(physics.reset_clock(&mut world, 111, 112));
        let reset = physics.timing_snapshot_in(&mut world).unwrap();
        assert_eq!((reset.tick_start_time, reset.previous_tick_start_time), (111, 112));
    }

    #[test]
    fn a_wrong_session_or_truncated_counter_block_cannot_arm_a_seed() {
        use ee_sim::units::save_prim::{Primitive, SaveIo};
        struct Counters(u32);
        impl SaveIo for Counters {
            fn transfer(&mut self, field: Primitive<'_>) -> ee_base::fs::Result<()> {
                let Primitive::ReadU32(out) = field else { panic!("expected a counter") };
                if self.0 == 0 {
                    return ee_base::fs::Error::check(17);
                }
                *out = self.0;
                self.0 -= 1;
                Ok(())
            }
        }
        let mut destination = ee_sim::World::new();
        let physics = EePhysicsObject { shared: destination.shared.clone(), ..Default::default() };
        destination.set_loaded_seed(Some(77));
        assert!(begin_load(&physics, &mut ee_sim::World::new()).is_err());
        destination.restore_loaded_seed();
        assert_eq!(destination.gameplay_seed(), 77);
        destination.set_loaded_seed(Some(88));
        begin_load(&physics, &mut destination).unwrap();
        for len in 0..8 {
            assert_eq!(network_counters(&mut Counters(len)), Err(17));
        }
        destination.restore_loaded_seed();
        assert_eq!(destination.gameplay_seed(), 77);
        assert_eq!(network_counters(&mut Counters(8)), Ok([8, 7, 6, 5, 4, 3, 2, 1]));
    }

    #[test]
    fn a_loaded_seed_is_pending_until_spent() {
        let mut physics = ee_sim::World::new();
        let mut other = ee_sim::World::new();
        physics.set_loaded_seed(Some(77));
        physics.draw();
        other.restore_loaded_seed();
        assert_eq!(other.gameplay_seed(), 1);
        physics.restore_loaded_seed();
        assert_eq!(physics.gameplay_seed(), 77);
        physics.draw();
        let advanced = physics.gameplay_seed();
        physics.restore_loaded_seed();
        assert_eq!(physics.gameplay_seed(), advanced);
        assert_ne!(advanced, 77);
    }

    #[test]
    fn the_time_string_formats_as_sprintf() {
        assert_eq!(format!("{:03.2}", 1.0f32), "1.00");
        assert_eq!(format!("{:03.2} {:02}:{:02}:{:02}", 1.5f32, 1, 2, 3), "1.50 01:02:03");
        assert_eq!(format!("{:4}", 7), "   7");
        assert_eq!(format!("{:08x}", 0x1234u32), "00001234");
    }

    #[test]
    fn the_wind_points_north_rotated_by_the_yaw() {
        let mut t = GeTransformation::IDENTITY;
        t.set_orientation(RotationOrder::Ypr, 0.0, 0.0, 0.0);
        let wind = t.apply_vector(GeVector::new(0.0, 0.001, 0.0));
        assert_eq!((wind.x, wind.y, wind.z), (0.0, 0.001, 0.0));
    }
}

//! The scheduler retains a session's physics worker until its loop returns.
//! Timers, events, server input and render notification belong to that worker.
//! Save and load borrow the same worker as the loop and preserve field order.
//!
//! The UI can clear the pending ticks during a world update. Atomic counters keep
//! that reset and the simulation thread's tick accounting in one modification order.

use core::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use crate::gamecpp::net::ServerHandle;
use crate::lle::nemsg::NetMessage;
use crate::physics::{EePhysicsObject, Physics, PhysicsTimer, WorkerMessage};
use crate::rts::minimap::WorkingMap;
use crate::sim_world::WorldScope;
use ee_base::fs::{self, FsFile as _, FsWrite, GameFile};
use ee_base::plat_core::time::SystemTimer;
use ee_base::ts::{Event, MessageThread, ThreadPriority};
use std::sync::{Arc, OnceLock};

/// `RTSPhysics`' plain members (`ee/EEPhysics.h`), in the class's order: a base of the class. The UI and the
/// simulation thread share the record, so every member changes in place through a shared reference: the plain
/// values are atomics ([`Plain`]). The events are there from the start, the thread once the constructor has made it.
pub struct EeRtsPhysicsFields {
    /// saved, otherwise unused (= 0)
    pub l28: Plain<u32>,
    /// the timer runs (= false)
    pub timer_running: AtomicBool,
    /// a start of the timer is posted and not read yet
    start_posted: AtomicBool,
    /// The ticks the server gave out, each whole. Held to put one in or take one out.
    server_messages: std::sync::Mutex<ServerMessages>,
    /// the timer's interval in milliseconds (= 1000)
    pub timer_interval: Plain<u32>,
    /// (= 1)
    pub ticks_per_second: Plain<u32>,
    /// the ticks run since the timer started
    pub ticks_run: Plain<u32>,
    /// the ticks the loop still owes
    pub ticks_owed: AtomicU32,
    /// the constructor's ticks per second
    pub default_ticks_per_second: Plain<u32>,
    /// Set when the simulation worker receives Quit.
    pub stop_thread: AtomicBool,
    /// (= true before the thread starts)
    pub slow_playback: Plain<bool>,
    /// Requests from other threads go to the worker of this session.
    pub(crate) thread: OnceLock<Arc<MessageThread<WorkerMessage>>>,
    pub thread_created: Event,
    pub start_thread_main_loop: Event,
    pub thread_done: Event,
    /// Set by the timer, cleared by the wait it ends.
    pub timer_tick: Arc<Event>,
    /// The headless simulation: set while the loop leaves the game alone, between a stop and the next run.
    pub parked: Event,
    /// The running timer, which sets `timer_tick` every `timer_interval`. The physics thread starts and stops it, and so
    /// does whoever changes the speed or loads a game.
    timer: std::sync::Mutex<Option<SystemTimer>>,
}

impl Default for EeRtsPhysicsFields {
    fn default() -> Self {
        Self {
            l28: Default::default(),
            timer_running: Default::default(),
            start_posted: Default::default(),
            server_messages: Default::default(),
            timer_interval: Default::default(),
            ticks_per_second: Default::default(),
            ticks_run: Default::default(),
            ticks_owed: Default::default(),
            default_ticks_per_second: Default::default(),
            stop_thread: Default::default(),
            slow_playback: Default::default(),
            thread: OnceLock::new(),
            thread_created: Event::new(true),
            start_thread_main_loop: Event::new(true),
            thread_done: Event::new(true),
            timer_tick: Arc::new(Event::new(false)),
            parked: Event::new(false),
            timer: Default::default(),
        }
    }
}

/// A plain value of 32 bits or fewer shared by the UI and the simulation thread: read and written whole, as the
/// C++'s plain member was (relaxed; the events and the world lock order everything else).
pub struct Plain<T: PlainBits>(AtomicU32, core::marker::PhantomData<T>);

/// The values a [`Plain`] holds, by their bits.
pub trait PlainBits: Copy {
    fn to_bits(self) -> u32;
    fn from_bits(bits: u32) -> Self;
}

impl PlainBits for u32 {
    fn to_bits(self) -> u32 {
        self
    }
    fn from_bits(bits: u32) -> Self {
        bits
    }
}

impl PlainBits for i32 {
    fn to_bits(self) -> u32 {
        self as u32
    }
    fn from_bits(bits: u32) -> Self {
        bits as i32
    }
}

impl PlainBits for f32 {
    fn to_bits(self) -> u32 {
        f32::to_bits(self)
    }
    fn from_bits(bits: u32) -> Self {
        f32::from_bits(bits)
    }
}

impl PlainBits for bool {
    fn to_bits(self) -> u32 {
        u32::from(self)
    }
    fn from_bits(bits: u32) -> Self {
        bits != 0
    }
}

impl<T: PlainBits> Plain<T> {
    pub fn new(value: T) -> Self {
        Self(AtomicU32::new(value.to_bits()), core::marker::PhantomData)
    }
    pub fn get(&self) -> T {
        T::from_bits(self.0.load(Ordering::Relaxed))
    }
    pub fn set(&self, value: T) {
        self.0.store(value.to_bits(), Ordering::Relaxed);
    }
}

impl<T: PlainBits + Default> Default for Plain<T> {
    fn default() -> Self {
        Self::new(T::default())
    }
}

impl EeRtsPhysicsFields {
    pub(crate) fn clear_ticks_owed(&self) {
        self.ticks_owed.store(0, Ordering::Relaxed);
    }

    fn finish_tick(&self) {
        // The UI may have cleared the debt while the tick ran. A late
        // completion must never turn that zero into u32::MAX.
        let _ = self.ticks_owed.try_update(Ordering::Relaxed, Ordering::Relaxed, |n| n.checked_sub(1));
    }

    /// A running-to-stopped transition acknowledges the worker's timer
    /// shutdown and debt clear. Already stopped is not a queue barrier.
    pub(crate) fn timer_running(&self) -> bool {
        self.timer_running.load(Ordering::Acquire)
    }

    /// Whether the timer runs or a start is on its way. It is for the other threads: whoever starts the timer has
    /// nothing to wait for (he may hold the World, which this thread can need before it reads the start), and whoever
    /// stops it waits until this is false.
    pub(crate) fn timer_on(&self) -> bool {
        // (the start sets the one before it clears the other, so they are read the other way round)
        self.start_posted.load(Ordering::Acquire) || self.timer_running()
    }

    pub(crate) fn announce_start(&self) {
        self.start_posted.store(true, Ordering::Release);
    }

    fn set_timer_running(&self, running: bool) {
        self.timer_running.store(running, Ordering::Release);
    }

    fn lock_timer(&self) -> std::sync::MutexGuard<'_, Option<SystemTimer>> {
        self.timer.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Stops the timer, if it runs. The tick may still be set once, by a period that ended before.
    fn stop_timer(&self, p: &mut impl PhysicsPlat) {
        let timer = self.lock_timer().take();
        p.timer_stop(timer);
    }

    /// Starts the timer at the current interval. A running one keeps its phase and its interval.
    fn start_timer(&self, p: &mut impl PhysicsPlat) -> Result<(), TimerError> {
        let mut timer = self.lock_timer();
        if timer.is_some() {
            return Err(TimerError::Busy);
        }
        let started = p.timer_start(self.timer_interval.get(), &self.timer_tick).map_err(|_| TimerError::NotStarted)?;
        *timer = Some(started);
        Ok(())
    }
}

ee_base::seam! {
    trait PhysicsCpp;
    fn sim_server() -> Option<ServerHandle> = rust::sim_server;
    fn sim_communications_tick(server: ServerHandle) = rust::sim_communications_tick;
    fn cts_processed() -> u32 = rust::cts_processed;
    fn current_ct() -> u32 = rust::current_ct;
}

/// Network services and the save stream used by the scheduler.
#[cfg(not(test))]
pub(crate) mod rust {
    use super::*;

    /// `dynamic_cast<NESynchronousServer*>(gCommunications)`: the server's Rust object (0 for a client or none)
    pub fn sim_server() -> Option<ServerHandle> {
        if crate::gamecpp::net::present() {
            crate::gamecpp::net::global().server
        } else {
            None
        }
    }
    pub fn sim_communications_tick(server: ServerHandle) {
        // (a freed server has no tick to send)
        server.sim_communications_tick().ok();
    }
    pub fn cts_processed() -> u32 {
        crate::gamecpp::net::global().cts_processed()
    }
    pub fn current_ct() -> u32 {
        crate::gamecpp::net::global().current_ct()
    }
}

/// The platform's calls (the Rust Thread System, Time Manager and simulation flags), a trait so that the tests can
/// stand in for them.
trait PhysicsPlat {
    fn event_set(&mut self, event: &Event);
    fn event_clear(&mut self, event: &Event);
    /// True for a signal, false for a timeout.
    fn event_wait(&mut self, event: &Event, timeout: u32) -> bool;
    fn thread_new(
        &mut self,
        worker: Arc<EePhysicsObject>,
        priority: ThreadPriority,
    ) -> std::io::Result<Arc<MessageThread<WorkerMessage>>>;
    fn thread_receive(&mut self, thread: Option<&MessageThread<WorkerMessage>>) -> Option<WorkerMessage>;
    fn timer_stop(&mut self, timer: Option<SystemTimer>);
    fn timer_start(&mut self, interval: u32, event: &Arc<Event>) -> std::io::Result<SystemTimer>;
    fn round_to_nearest(&mut self);
    fn time(&mut self) -> u32;
    fn sleep(&mut self, milliseconds: u32);
    /// Wait until the thread has a message to receive, at most for `milliseconds`.
    fn wait_message(&mut self, thread: Option<&MessageThread<WorkerMessage>>, milliseconds: u32);
    fn sim_mode(&mut self) -> bool;
    fn sim_run(&mut self) -> bool;
    fn sim_after_tick(&mut self, physics: &EePhysicsObject, map: &mut WorkingMap);
    fn verify(&mut self, ok: bool, line: u32, expression: &'static [u8]);
}

#[derive(Debug, PartialEq, Eq)]
enum TimerError {
    Busy,
    NotStarted,
}

impl TimerError {
    /// The legacy file interface interpreted timer status 5 as AlreadyOpen and 3 as NotFound.
    fn load_error(self) -> fs::Error {
        match self {
            Self::Busy => fs::Error::AlreadyOpen,
            Self::NotStarted => fs::Error::NotFound,
        }
    }
}

/// A physics tick and this side's inputs to it.
pub(crate) struct TickBatch {
    pub(crate) tick: NetMessage,
    pub(crate) inputs: Vec<NetMessage>,
}

#[derive(Default)]
struct ServerMessages {
    queue: std::collections::VecDeque<TickBatch>,
    closed: bool,
}

fn messages(worker: &EePhysicsObject) -> std::sync::MutexGuard<'_, ServerMessages> {
    worker.rts.server_messages.lock().unwrap_or_else(|e| e.into_inner())
}

/// Close admission and take the pending batch in one critical section.
fn close_messages(worker: &EePhysicsObject) -> std::collections::VecDeque<TickBatch> {
    let mut pending = messages(worker);
    pending.closed = true;
    std::mem::take(&mut pending.queue)
}

/// Preserve the RTS partial-load boundary. The seed takes effect as soon
/// as its word is read, even if a later field fails to load.
pub(crate) fn install_gameplay_seed(
    _owner: &crate::sim_world::WorldCell,
    recipient: &ee_sim::world::game_hooks::SharedWorld,
    seed: u32,
    sim_world: &mut ee_sim::World,
) -> bool {
    sim_world.install_gameplay_seed(recipient, seed)
}

/// One that comes after shutdown is dropped.
pub(crate) fn server_queue_push(worker: &EePhysicsObject, batch: TickBatch) {
    let mut pending = messages(worker);
    if !pending.closed {
        pending.queue.push_back(batch);
    }
}

/// The messages of the queued ticks: each tick's own and its inputs.
pub(crate) fn server_queue_len(worker: &EePhysicsObject) -> usize {
    messages(worker).queue.iter().map(|batch| 1 + batch.inputs.len()).sum()
}

pub(crate) fn server_queue_pop(worker: &EePhysicsObject) -> Option<TickBatch> {
    messages(worker).queue.pop_front()
}

/// What waits is dropped.
pub(crate) fn server_queue_clear(worker: &EePhysicsObject) {
    let waiting = std::mem::take(&mut messages(worker).queue);
    drop(waiting);
}

/// `RTSPhysics::RTSPhysics`: the thread (waited for until it starts).
fn construct<P: PhysicsPlat>(
    p: &mut P,
    worker: &Arc<EePhysicsObject>,
    default_ticks_per_second: i32,
    priority: ThreadPriority,
    sim_world: &mut ee_sim::World,
) {
    let f = &worker.rts;
    worker.shared.clock.set_timer_seconds(1.0);
    f.default_ticks_per_second.set(default_ticks_per_second as u32);
    f.ticks_per_second.set(1);
    f.timer_interval.set(1000);
    f.ticks_run.set(0);
    f.clear_ticks_owed();
    f.l28.set(0);
    f.set_timer_running(false);
    f.stop_thread.store(false, Ordering::Release);
    install_gameplay_seed(worker.owner, &worker.shared, 1, sim_world);
    f.slow_playback.set(true);
    if ee_base::plat_core::sim::match_worker() {
        // A match worker runs the physics batches synchronously.
        return;
    }
    // The thread waits for start_thread_main_loop before it reads thread.
    let thread = p.thread_new(Arc::clone(worker), priority);
    p.verify(thread.is_ok(), 81, b"TSScheduler::CreateThread(this->mThread, RTSPhysics::Main, (void*)this) == keseOK");
    let Ok(thread) = thread else { return };
    f.thread.get_or_init(|| thread);
    p.event_wait(&f.thread_created, u32::MAX);
}

/// `RTSPhysics::~RTSPhysics`: the timer stopped, the queued server messages dropped.
fn destruct<P: PhysicsPlat>(p: &mut P, worker: &EePhysicsObject) {
    let f = &worker.rts;
    f.stop_timer(p);
    close_messages(worker);
}

/// `RTSPhysics::Load`: the seed, the counters and flags (the saved running flag read and dropped), then the timer
/// reset at the saved interval and restarted only when it already ran; the first read error.
fn load<P: PhysicsPlat>(
    p: &mut P,
    physics: &EePhysicsObject,
    file: &mut GameFile,
    sim_world: &mut ee_sim::World,
) -> fs::Result<()> {
    let f = &physics.rts;
    let read = read_record(physics, file, sim_world);
    f.clear_ticks_owed();
    f.stop_timer(p);
    // A running game needs its timer back even when the record was truncated.
    if f.timer_running() {
        return read.and(f.start_timer(p).map_err(TimerError::load_error));
    }
    read
}

/// The record's fields, each set as soon as it is read, the timer's together. A game that is saved has a timer that runs
/// and a thread that goes on.
fn read_record(physics: &EePhysicsObject, file: &mut GameFile, sim_world: &mut ee_sim::World) -> fs::Result<()> {
    let f = &physics.rts;
    install_gameplay_seed(physics.owner, &physics.shared, file.read_u32()?, sim_world);
    f.l28.set(file.read_u32()?);
    let _running = file.read_bool()?;
    let (seconds, interval, ticks_per_second) = (file.read_f32()?, file.read_u32()?, file.read_u32()?);
    if !(seconds.is_finite() && seconds > 0.0) || ticks_per_second == 0 {
        return Err(fs::Error::Failed);
    }
    physics.shared.clock.set_timer_seconds(seconds);
    f.timer_interval.set(interval);
    f.ticks_per_second.set(ticks_per_second);
    f.ticks_run.set(file.read_u32()?);
    f.default_ticks_per_second.set(file.read_u32()?);
    if file.read_bool()? {
        return Err(fs::Error::Failed);
    }
    f.slow_playback.set(file.read_bool()?);
    Ok(())
}

/// `RTSPhysics::Save`: the seed, the counters and flags; the first write error.
pub fn save(physics: &EePhysicsObject, file: &mut dyn FsWrite, seed: u32) -> fs::Result<()> {
    let f = &physics.rts;
    let (running, stop) = (f.timer_running(), f.stop_thread.load(Ordering::Acquire));
    file.write_u32(seed)?;
    file.write_u32(f.l28.get())?;
    file.write_bool(running)?;
    file.write_f32(physics.shared.clock.timer_seconds())?;
    file.write_u32(f.timer_interval.get())?;
    file.write_u32(f.ticks_per_second.get())?;
    file.write_u32(f.ticks_run.get())?;
    file.write_u32(f.default_ticks_per_second.get())?;
    file.write_bool(stop)?;
    file.write_bool(f.slow_playback.get())
}

/// Program seconds per tick, restarting a running timer on change. The
/// caller owns admission of the resulting frequency to the simulation.
#[must_use]
fn set_speed<P: PhysicsPlat>(p: &mut P, physics: &EePhysicsObject, speed: f32) -> u32 {
    let f = &physics.rts;
    if speed != physics.shared.clock.timer_seconds() {
        physics.shared.clock.set_timer_seconds(speed);
        let interval = ee_base::math::um::floor_unsigned(speed * 1000.0);
        f.timer_interval.set(interval);
        f.ticks_per_second.set(ee_base::math::um::floor_unsigned(1.0 / speed));
        let restart = f.timer_running();
        f.stop_timer(p);
        if restart {
            let _ = f.start_timer(p);
        }
    }
    // Timer callbacks have completed. Deliver even an unchanged interval
    // since the simulation multiplier can have changed independently.
    f.ticks_per_second.get()
}

/// Apply a timer request on the simulation thread.
fn apply_timer<P: PhysicsPlat>(p: &mut P, physics: &EePhysicsObject, timer: PhysicsTimer) {
    let f = &physics.rts;
    match timer {
        PhysicsTimer::Stop => {
            f.stop_timer(p);
            p.event_clear(&f.timer_tick);
            f.ticks_run.set(0);
            f.clear_ticks_owed();
            // The UI may replace the match as soon as it observes false.
            // Do not acquire the frame gate before acknowledging this stop.
            f.set_timer_running(false);
        }
        PhysicsTimer::Start => {
            f.ticks_run.set(0);
            f.clear_ticks_owed();
            p.event_clear(&f.timer_tick);
            let _ = f.start_timer(p);
            f.set_timer_running(true);
            f.start_posted.store(false, Ordering::Release);
        }
    }
}

/// The loop owns the guard. A tick only borrows it and cannot release it
/// before the simulation hook or the render notification.
trait TickDriver: PhysicsCpp {
    fn tick_scope(&self, physics: &EePhysicsObject) -> WorldScope<'static> {
        #[cfg(not(test))]
        {
            WorldScope::write_session(physics.owner)
        }
        #[cfg(test)]
        {
            let _ = physics;
            WorldScope::write()
        }
    }
    fn tick(&mut self, physics: &Physics, scope: &WorldScope);
    fn signal_render_now(&mut self, physics: &EePhysicsObject);
    /// Draw what the simulation changed on the minimap, holding the frame gate.
    fn draw_minimap(&mut self, _: &EePhysicsObject, _: &mut WorkingMap) {}
    /// The same between games, in a pause and in the editor, where other threads change the World. Leave it for the
    /// next pass when one of them has the gate: it may be waiting for this thread to stop.
    fn draw_idle_minimap(&mut self, _: &EePhysicsObject, _: &mut WorkingMap) {}
    fn ticks_to_process(&self, physics: &EePhysicsObject) -> u32 {
        physics.ticks_to_process()
    }
}

#[cfg(not(test))]
impl TickDriver for Ffi {
    fn tick(&mut self, physics: &Physics, scope: &WorldScope) {
        // EE-SIM has no other thread that draws.
        let _tick = (!ee_base::plat_core::sim::SIM_MODE.get()).then(ee_render::media::Ticking::start);
        physics.tick(scope)
    }
    fn signal_render_now(&mut self, physics: &EePhysicsObject) {
        physics.owner.graphics_thread.signal_render_now();
    }
    fn draw_minimap(&mut self, physics: &EePhysicsObject, map: &mut WorkingMap) {
        let owner = physics.owner;
        owner.update(std::panic::Location::caller(), |world| map.draw(&owner.minimap, world));
    }
    fn draw_idle_minimap(&mut self, physics: &EePhysicsObject, map: &mut WorkingMap) {
        if physics.owner.minimap.pending() {
            if let Some(_gate) = WorldScope::try_write_guard() {
                self.draw_minimap(physics, map);
            }
        }
    }
}

fn tick_once<C: TickDriver>(c: &mut C, receiver: &Physics, scope: &WorldScope) {
    c.tick(receiver, scope);
    tick_done(receiver.worker());
}

/// A tick is over, on whichever thread it ran.
pub(crate) fn tick_done(physics: &EePhysicsObject) {
    let count = &physics.rts.ticks_run;
    count.set(count.get().wrapping_add(1));
    physics.owner.after_tick();
}

/// `RTSPhysics::Main`: the simulation thread. Handles its messages and, while the timer runs, ticks the game (at
/// most twice per timer tick, limited by the communication ticks) and wakes the renderer; idles otherwise. In the
/// headless simulation (`SIM_MODE`) it ticks as fast as the server's ticks allow, while `SIM_RUN` is set.
fn main_loop<C: TickDriver, P: PhysicsPlat>(c: &mut C, p: &mut P, receiver: &Physics) {
    let physics = receiver.worker();
    let f = &physics.rts;
    // The minimap belongs to this thread. Everyone else sees what it publishes.
    let mut map = WorkingMap::default();
    let mut last_time: u32 = 0;
    let stop = || f.stop_thread.load(Ordering::Acquire);
    let running = || f.timer_running();
    let owed = || f.ticks_owed.load(Ordering::Relaxed);
    p.event_set(&f.thread_created);
    p.event_wait(&f.start_thread_main_loop, u32::MAX);
    let thread = f.thread.get().map(|thread| &**thread);
    while !stop() {
        let message = p.thread_receive(thread);
        p.round_to_nearest();
        if let Some(message) = message {
            receiver.handle_message(message);
        }
        if running() && !stop() && p.sim_mode() {
            // cleared before the question, so that whoever stops the run and then finds it set can rely on it
            f.parked.reset();
            let server = c.sim_server();
            let run = p.sim_run();
            let Some(server) = server.filter(|_| run) else {
                f.parked.set();
                p.wait_message(thread, 1);
                continue;
            };
            c.sim_communications_tick(server);
            loop {
                let scope = c.tick_scope(physics);
                tick_once(c, receiver, &scope);
                c.draw_minimap(physics, &mut map);
                let more = c.ticks_to_process(physics) > 0 && running() && !stop();
                if !more {
                    p.sim_after_tick(physics, &mut map);
                }
                drop(scope);
                if !more {
                    break;
                }
                if let Some(message) = p.thread_receive(thread) {
                    receiver.handle_message(message);
                }
            }
        } else if running() && !stop() {
            // SystemTimer rounds a zero period up to one millisecond. Count missed periods
            // at that same rate, leaving the value in an older saved record alone.
            let interval = f.timer_interval.get().max(1);
            let ticks = p.time().wrapping_sub(last_time) / interval;
            if ticks > 1 {
                f.ticks_owed.fetch_add(ticks - 1, Ordering::Relaxed);
            }
            loop {
                let signaled = p.event_wait(&f.timer_tick, 3000);
                last_time = p.time();
                if signaled {
                    break;
                }
                f.stop_timer(p);
                let _ = f.start_timer(p);
                ee_base::error::debug_out(
                    b"!RTSPhysics::Main: the timer wasn't ticking. Performed a hard reset on the timer.\n",
                );
            }
            let scope = c.tick_scope(physics);
            f.ticks_owed.fetch_add(1, Ordering::Relaxed);
            let behind = c.cts_processed().wrapping_add(1) < c.current_ct();
            if behind {
                f.ticks_owed.store(100000, Ordering::Relaxed);
            }
            if !behind && c.ticks_to_process(physics) < owed() {
                let to_proc = c.ticks_to_process(physics);
                f.ticks_owed.fetch_min(to_proc.max(1), Ordering::Relaxed);
            }
            if owed() > 0 && running() && !test_halted(physics) {
                tick_once(c, receiver, &scope);
                f.finish_tick();
                if owed() > 0 && running() && !test_halted(physics) {
                    tick_once(c, receiver, &scope);
                    f.finish_tick();
                }
            }
            c.draw_minimap(physics, &mut map);
            c.signal_render_now(physics);
            drop(scope);
        } else {
            receiver.idle();
            // The headless game draws after its ticks only, so that its capture is the same in every run.
            if !p.sim_mode() {
                c.draw_idle_minimap(physics, &mut map);
            }
            c.signal_render_now(physics);
            if p.sim_mode() {
                f.parked.set();
                p.wait_message(thread, 1);
            } else {
                p.sleep(1);
            }
        }
    }
    p.event_set(&f.thread_done);
}

/// TEST ONLY: the reference scenes' halt (fixture `halt`, [`crate::fixture::scene`]): no tick while it holds.
#[cfg(not(test))]
fn test_halted(physics: &EePhysicsObject) -> bool {
    let ticks = physics.owner.inspect(std::panic::Location::caller(), |world| physics.saved(world).num_ticks_done);
    crate::fixture::scene::holds(u64::from(ticks))
}
#[cfg(test)]
fn test_halted(_: &EePhysicsObject) -> bool {
    false
}

fn run_timer(interval: u32, event: &Arc<Event>) -> std::io::Result<SystemTimer> {
    let event = Arc::clone(event);
    SystemTimer::start(std::time::Duration::from_millis(interval.into()), move || event.set())
}

/// The platform calls on the Rust objects themselves.
#[cfg(not(test))]
pub struct Plat;

#[cfg(not(test))]
impl PhysicsPlat for Plat {
    fn event_set(&mut self, event: &Event) {
        event.set();
    }
    fn event_clear(&mut self, event: &Event) {
        event.reset();
    }
    fn event_wait(&mut self, event: &Event, timeout: u32) -> bool {
        event.wait_timeout(timeout)
    }
    fn thread_new(
        &mut self,
        worker: Arc<EePhysicsObject>,
        priority: ThreadPriority,
    ) -> std::io::Result<Arc<MessageThread<WorkerMessage>>> {
        MessageThread::spawn("simulation", 0, move || {
            ee_base::ts::set_priority(priority);
            // Keep the worker until the loop has returned and released its record borrow.
            main_loop(&mut Ffi, &mut Plat, &Physics::from_worker(worker));
        })
    }
    fn thread_receive(&mut self, thread: Option<&MessageThread<WorkerMessage>>) -> Option<WorkerMessage> {
        thread.expect("live physics thread").receive()
    }
    fn timer_stop(&mut self, timer: Option<SystemTimer>) {
        drop(timer); // that stops it
    }
    fn timer_start(&mut self, interval: u32, event: &Arc<Event>) -> std::io::Result<SystemTimer> {
        run_timer(interval, event)
    }
    fn round_to_nearest(&mut self) {
        ee_base::util::fp::round_to_nearest();
    }
    fn time(&mut self) -> u32 {
        ee_base::time::current_time() as u32
    }
    fn sleep(&mut self, milliseconds: u32) {
        ee_base::plat_core::time::sleep(milliseconds);
    }
    fn wait_message(&mut self, thread: Option<&MessageThread<WorkerMessage>>, milliseconds: u32) {
        let limit = std::time::Duration::from_millis(u64::from(milliseconds));
        thread.expect("live physics thread").wait_posted(limit);
    }
    fn sim_mode(&mut self) -> bool {
        ee_base::plat_core::sim::SIM_MODE.get()
    }
    fn sim_run(&mut self) -> bool {
        ee_base::plat_core::sim::SIM_RUN.get()
    }
    fn sim_after_tick(&mut self, physics: &EePhysicsObject, map: &mut WorkingMap) {
        if let Some(driver) = crate::sim_driver::driver::driver().filter(|d| d.observes_ticks()) {
            let owner = physics.owner;
            let shared = &physics.shared;
            owner.update(std::panic::Location::caller(), |sim_world| {
                crate::sim_driver::ffi::sim_driver_after_tick(driver, owner, shared, map, sim_world)
            });
        }
    }
    fn verify(&mut self, ok: bool, line: u32, expression: &'static [u8]) {
        if !ok {
            ee_base::error::verify_bytes(b"C:\\EEX\\RTS Engine\\Physics\\RTSPhysics.cpp", line, expression);
        }
    }
}

#[cfg(not(test))]
use ee_base::seam::Live as Ffi;

/// `RTSPhysics::RTSPhysics` configuration.
#[cfg(not(test))]
pub struct PhysicsConfig {
    pub default_ticks_per_second: i32,
    pub priority: ThreadPriority,
}

/// `RTSPhysics::RTSPhysics`.
#[cfg(not(test))]
pub fn physics_construct(physics: &Arc<EePhysicsObject>, cfg: PhysicsConfig, sim_world: &mut ee_sim::World) {
    construct(&mut Plat, physics, cfg.default_ticks_per_second, cfg.priority, sim_world)
}

/// `RTSPhysics::~RTSPhysics`.
#[cfg(not(test))]
pub fn physics_destruct(physics: &EePhysicsObject) {
    destruct(&mut Plat, physics)
}

/// `RTSPhysics::Load`.
#[cfg(not(test))]
pub fn physics_load(physics: &EePhysicsObject, file: &mut GameFile, sim_world: &mut ee_sim::World) -> fs::Result<()> {
    load(&mut Plat, physics, file, sim_world)
}

/// `RTSPhysics::Save`.
#[cfg(not(test))]
pub fn physics_save(physics: &EePhysicsObject, file: &mut GameFile, seed: u32) -> fs::Result<()> {
    save(physics, file, seed)
}

/// `RTSPhysics::SetSpeed`.
#[cfg(not(test))]
#[must_use]
pub fn physics_set_speed(physics: &EePhysicsObject, speed: f32) -> u32 {
    set_speed(&mut Plat, physics, speed)
}

#[cfg(not(test))]
pub(crate) fn physics_timer(physics: &EePhysicsObject, timer: PhysicsTimer) {
    apply_timer(&mut Plat, physics, timer)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gamecpp::persistent::{FullFile, MemFile};
    use ee_base::seam::Fake;

    /// The platform's calls, logged into the same log as the C++ shims' (`plat:` lines).
    struct FakePlat<'a> {
        log: &'a std::cell::RefCell<Vec<String>>,
        waits: Vec<bool>,
        receives: Vec<Option<WorkerMessage>>,
        times: Vec<u32>,
        sim: bool,
        abort_clear: bool,
        refuse_timer: bool,
    }
    impl<'a> FakePlat<'a> {
        fn new(log: &'a std::cell::RefCell<Vec<String>>) -> Self {
            Self {
                log,
                waits: vec![],
                receives: vec![],
                times: vec![],
                sim: false,
                abort_clear: false,
                refuse_timer: false,
            }
        }

        fn note(&self, s: String) {
            self.log.borrow_mut().push(format!("plat:{s}"));
        }
    }
    impl PhysicsPlat for FakePlat<'_> {
        fn event_set(&mut self, _e: &Event) {
            self.note("event_set".into());
        }
        fn event_clear(&mut self, _e: &Event) {
            self.note("event_clear".into());
            assert!(!self.abort_clear, "injected event reset failure");
        }
        fn event_wait(&mut self, _e: &Event, t: u32) -> bool {
            self.note(format!("event_wait({t})"));
            self.waits.is_empty() || self.waits.remove(0)
        }
        fn thread_new(
            &mut self,
            _worker: Arc<EePhysicsObject>,
            priority: ThreadPriority,
        ) -> std::io::Result<Arc<MessageThread<WorkerMessage>>> {
            self.note(format!("thread_new({priority:?})"));
            Ok(Arc::new(MessageThread::new("simulation")))
        }
        fn thread_receive(&mut self, _t: Option<&MessageThread<WorkerMessage>>) -> Option<WorkerMessage> {
            if self.receives.is_empty() {
                None
            } else {
                self.receives.remove(0)
            }
        }
        fn timer_stop(&mut self, _t: Option<SystemTimer>) {
            self.note("timer_stop".into());
        }
        fn timer_start(&mut self, interval: u32, event: &Arc<Event>) -> std::io::Result<SystemTimer> {
            self.note(format!("timer_start({interval})"));
            if self.refuse_timer {
                return Err(std::io::Error::other("injected timer failure"));
            }
            run_timer(interval, event)
        }
        fn round_to_nearest(&mut self) {}
        fn time(&mut self) -> u32 {
            if self.times.is_empty() {
                0
            } else {
                self.times.remove(0)
            }
        }
        fn sleep(&mut self, ms: u32) {
            self.note(format!("sleep({ms})"));
        }
        fn wait_message(&mut self, _t: Option<&MessageThread<WorkerMessage>>, ms: u32) {
            self.note(format!("wait_message({ms})"));
        }
        fn sim_mode(&mut self) -> bool {
            self.sim
        }
        fn sim_run(&mut self) -> bool {
            true
        }
        fn sim_after_tick(&mut self, _: &EePhysicsObject, _: &mut WorkingMap) {
            self.note("sim_after_tick".into());
        }
        fn verify(&mut self, ok: bool, line: u32, _e: &'static [u8]) {
            assert!(ok, "verify at {line}");
        }
    }

    /// A physics object with the constructor's timing.
    fn record() -> Arc<EePhysicsObject> {
        let object = Arc::<EePhysicsObject>::default();
        object.shared.clock.set_timer_seconds(1.0);
        object.rts.timer_interval.set(1000);
        object.rts.ticks_per_second.set(1);
        object
    }

    fn save_request() -> NetMessage {
        crate::gamecpp::mrecord::new_record(ee_sim::message_ids::GameMessageKind::LoadOrSaveGame, &[])
    }

    #[test]
    fn late_server_input_is_dropped_without_reaching_a_new_queue() {
        let retired = record();
        let live = record();
        let message = save_request();
        let batch = |tick: &NetMessage| TickBatch { tick: tick.clone(), inputs: vec![tick.clone()] };
        server_queue_push(&retired, batch(&message));
        assert_eq!((server_queue_len(&retired), server_queue_len(&live), message.holders()), (2, 0, 3));
        drop(close_messages(&retired));
        assert_eq!(message.holders(), 1);
        server_queue_push(&retired, batch(&message));
        assert_eq!((server_queue_len(&retired), message.holders()), (0, 1));
        server_queue_push(&live, batch(&message));
        assert!(server_queue_pop(&live).is_some_and(|queued| queued.tick.is_same(&message)));
    }

    #[test]
    fn construction_makes_the_thread_and_waits_for_it() {
        let object = record();
        let f = &object.rts;
        let log = std::cell::RefCell::new(Vec::new());
        let mut p = FakePlat::new(&log);
        construct(&mut p, &object, 15, ThreadPriority::Highest, &mut ee_sim::World::new());
        assert_eq!(f.default_ticks_per_second.get(), 15);
        assert!(f.slow_playback.get());
        assert_eq!(f.timer_interval.get(), 1000);
        assert_eq!(log.borrow().join(" "), "plat:thread_new(Highest) plat:event_wait(4294967295)");
        assert!(f.lock_timer().is_none(), "the timer starts with the game");
        let queued = save_request();
        let held = queued.watch();
        server_queue_push(&object, TickBatch { tick: queued, inputs: Vec::new() });
        destruct(&mut p, &object);
        assert!(!held());
    }

    #[test]
    fn load_stops_at_the_first_error_and_resets_the_timer() {
        let mut world = ee_sim::World::new();
        let object = Arc::new(EePhysicsObject { shared: world.shared.clone(), ..Default::default() });
        let f = &object.rts;
        // The seed, L28, the running flag, the speed and four counters; the stop flag is missing.
        let mut file = MemFile::new(64, 1);
        for word in [77_u32, 5] {
            file.file().write_u32(word).unwrap();
        }
        file.file().write_bool(true).unwrap();
        file.file().write_f32(0.5).unwrap();
        for word in [0_u32, 2, 3, 4] {
            file.file().write_u32(word).unwrap();
        }
        file.with_state(|s| s.set_position(0, 0)).unwrap();
        let log = std::cell::RefCell::new(Vec::new());
        let mut p = FakePlat::new(&log);
        f.ticks_owed.store(9, Ordering::Relaxed);
        let r = load(&mut p, &object, file.file(), &mut world);
        assert_eq!(r, Err(fs::Error::EndOfFile));
        assert_eq!(world.gameplay_seed(), 77);
        assert_eq!(f.l28.get(), 5);
        assert_eq!(f.ticks_owed.load(Ordering::Relaxed), 0);
        assert_eq!((f.ticks_per_second.get(), f.ticks_run.get(), f.default_ticks_per_second.get()), (2, 3, 4));
        assert_eq!(log.borrow().join(" "), "plat:timer_stop");
        // an error stops the reads
        let other = record();
        let before = other.rts.l28.get();
        let mut seed_only = MemFile::new(8, 1);
        seed_only.file().write_u32(77).unwrap();
        seed_only.with_state(|s| s.set_position(0, 0)).unwrap();
        let r = load(&mut p, &other, seed_only.file(), &mut ee_sim::World::new());
        assert_eq!(r, Err(fs::Error::EndOfFile));
        assert_eq!(other.rts.l28.get(), before);
    }

    #[test]
    fn a_timer_restart_keeps_the_failed_load_result() {
        let mut world = ee_sim::World::new();
        let worker = EePhysicsObject { shared: world.shared.clone(), ..Default::default() };
        let f = &worker.rts;
        let log = std::cell::RefCell::new(Vec::new());
        let mut p = FakePlat::new(&log);
        f.timer_interval.set(3_600_000);
        apply_timer(&mut p, &worker, PhysicsTimer::Start);
        log.borrow_mut().clear();
        f.ticks_owed.store(9, Ordering::Relaxed);
        let mut file = MemFile::new(8, 1);
        file.file().write_u32(77).unwrap();
        file.with_state(|s| s.set_position(0, 0)).unwrap();
        let result = load(&mut p, &worker, file.file(), &mut world);
        assert_eq!(world.gameplay_seed(), 77);
        assert_eq!(f.ticks_owed.load(Ordering::Relaxed), 0);
        assert!(f.timer_running() && f.lock_timer().is_some());
        assert_eq!(log.borrow().join(" "), "plat:timer_stop plat:timer_start(3600000)");
        assert_eq!(result, Err(fs::Error::EndOfFile));
    }

    #[test]
    fn timer_failure_only_replaces_a_successful_read() {
        let log = std::cell::RefCell::new(Vec::new());
        let mut p = FakePlat { refuse_timer: true, ..FakePlat::new(&log) };
        let mut world = ee_sim::World::new();
        let worker = EePhysicsObject { shared: world.shared.clone(), ..Default::default() };
        worker.rts.set_timer_running(true);
        let mut file = MemFile::new(64, 1);
        save(&record(), file.file(), 77).unwrap();
        file.with_state(|s| s.set_position(0, 0)).unwrap();
        assert_eq!(load(&mut p, &worker, file.file(), &mut world), Err(fs::Error::NotFound));
        assert!(worker.rts.lock_timer().is_none());
        // At EOF the next read and the timer restart both fail.
        assert_eq!(load(&mut p, &worker, file.file(), &mut world), Err(fs::Error::EndOfFile));
        assert_eq!(log.borrow().iter().filter(|s| *s == "plat:timer_start(1000)").count(), 2);
        p.refuse_timer = false;
        worker.rts.start_timer(&mut p).unwrap();
        worker.rts.stop_timer(&mut p);
    }

    #[test]
    fn a_saved_timer_that_stands_still_is_an_error() {
        let log = std::cell::RefCell::new(Vec::new());
        let mut p = FakePlat::new(&log);
        // the seconds of a tick, the ticks of a second, and whether the thread stops
        for (seconds, ticks, stops, loads) in [
            (0.025_f32, 40_u32, false, true),
            (0.0, 40, false, false),
            (-1.0, 40, false, false),
            (f32::NAN, 40, false, false),
            (f32::INFINITY, 40, false, false),
            (0.025, 0, false, false),
            (0.025, 40, true, false),
        ] {
            let mut world = ee_sim::World::new();
            let object = Arc::new(EePhysicsObject { shared: world.shared.clone(), ..Default::default() });
            let before = object.shared.clock.timer_seconds();
            let mut memory = MemFile::new(64, 1);
            let file = memory.file();
            for word in [77, 0] {
                file.write_u32(word).unwrap();
            }
            file.write_bool(false).unwrap();
            file.write_f32(seconds).unwrap();
            for word in [25, ticks, 0, 1] {
                file.write_u32(word).unwrap();
            }
            file.write_bool(stops).unwrap();
            file.write_bool(true).unwrap();
            memory.with_state(|s| s.set_position(0, 0)).unwrap();
            let r = load(&mut p, &object, memory.file(), &mut world);
            assert_eq!(r.is_ok(), loads, "{seconds} {ticks} {stops}");
            assert!(!object.rts.stop_thread.load(Ordering::Acquire));
            let speed = if loads || stops { seconds } else { before };
            assert_eq!(object.shared.clock.timer_seconds(), speed);
        }
    }

    #[test]
    fn save_writes_ten_fields_and_stops_at_an_error() {
        let object = record();
        let f = &object.rts;
        f.l28.set(4);
        let mut file = MemFile::new(64, 1);
        assert_eq!(save(&object, file.file(), 99), Ok(()));
        let bytes = file.contents();
        assert_eq!(bytes.len(), 7 * 4 + 3);
        assert_eq!(bytes[..13], [99, 0, 0, 0, 4, 0, 0, 0, 0, 0, 0, 128, 63]);
        // Room for the seed, L28 and the running flag only.
        let mut short = FullFile { room: 9, written: Vec::new() };
        assert_eq!(save(&object, &mut short, 99), Err(fs::Error::Failed));
        assert_eq!(short.written, bytes[..9]);
    }

    #[test]
    fn set_speed_and_messages() {
        let object = record();
        let f = &object.rts;
        let log = std::cell::RefCell::new(Vec::new());
        let mut p = FakePlat::new(&log);
        assert_eq!(set_speed(&mut p, &object, 0.25), 4);
        assert_eq!((f.timer_interval.get(), f.ticks_per_second.get()), (250, 4));
        assert_eq!(set_speed(&mut p, &object, 0.25), 4);
        // An unchanged interval must return the actual loaded frequency,
        // even if an old save disagrees with the rounded reciprocal.
        f.ticks_per_second.set(7);
        assert_eq!(set_speed(&mut p, &object, 0.25), 7);
        assert_eq!(log.borrow().iter().filter(|l| *l == "plat:timer_stop").count(), 1);
        f.ticks_run.set(5);
        f.ticks_owed.store(2, Ordering::Relaxed);
        apply_timer(&mut p, &object, PhysicsTimer::Stop);
        assert_eq!(f.ticks_owed.load(Ordering::Relaxed), 0);
        assert_eq!((object.shared.clock.timer_seconds(), f.ticks_run.get(), f.timer_running()), (0.25, 0, false));
        assert_eq!(set_speed(&mut p, &object, 0.1), 10);
        assert_eq!(f.ticks_per_second.get(), 10);
        assert!(!f.timer_on());
        f.announce_start();
        assert!(f.timer_on() && !f.timer_running(), "a start on its way");
        apply_timer(&mut p, &object, PhysicsTimer::Start);
        assert!(f.timer_on() && f.timer_running());
        apply_timer(&mut p, &object, PhysicsTimer::Stop);
        assert!(!f.timer_on());
        apply_timer(&mut p, &object, PhysicsTimer::Start);
        log.borrow_mut().clear();
        assert_eq!(set_speed(&mut p, &object, 0.25), 4);
        assert_eq!(log.borrow().join(" "), "plat:timer_stop plat:timer_start(250)");
        Physics::from_worker(object.clone()).handle_message(WorkerMessage::Quit);
        assert!(f.stop_thread.load(Ordering::Acquire));
    }

    #[test]
    fn a_running_timer_is_busy_until_stopped() {
        let object = record();
        let f = &object.rts;
        let log = std::cell::RefCell::new(Vec::new());
        let mut p = FakePlat::new(&log);
        let tick = &f.timer_tick;
        f.timer_interval.set(3_600_000);
        assert_eq!(f.start_timer(&mut p), Ok(()));
        f.timer_interval.set(1);
        assert_eq!(f.start_timer(&mut p), Err(TimerError::Busy));
        assert!(!tick.wait_timeout(30), "the running timer kept its hour");
        f.stop_timer(&mut p);
        assert!(f.lock_timer().is_none());
        f.stop_timer(&mut p); // stopped already is as good
        assert_eq!(f.start_timer(&mut p), Ok(()));
        assert!(tick.wait_timeout(20_000), "the new interval");
    }

    #[test]
    fn the_timer_sets_its_tick_until_the_game_stops_or_the_object_goes() {
        let object = record();
        let f = &object.rts;
        let log = std::cell::RefCell::new(Vec::new());
        let mut p = FakePlat::new(&log);
        let tick = &f.timer_tick;
        f.timer_interval.set(2);
        apply_timer(&mut p, &object, PhysicsTimer::Start);
        for _ in 0..3 {
            assert!(tick.wait_timeout(20_000));
        }
        apply_timer(&mut p, &object, PhysicsTimer::Stop);
        tick.wait_timeout(30); // one may have been in flight
        assert!(!tick.wait_timeout(30), "stopped");
        apply_timer(&mut p, &object, PhysicsTimer::Start);
        assert_eq!(set_speed(&mut p, &object, 1.0 / 256.0), 256);
        assert!(tick.wait_timeout(20_000), "restarted at the new speed");
        destruct(&mut p, &object);
        tick.wait_timeout(30);
        assert!(!tick.wait_timeout(30), "gone");
    }

    #[test]
    fn worker_stops_and_starts_while_the_ui_holds_the_frame_writer() {
        let (tx, rx) = std::sync::mpsc::channel();
        crate::sim_world::write_lock();
        let worker = std::thread::spawn(move || {
            for debt in [0, 2] {
                let object = record();
                let f = &object.rts;
                f.set_timer_running(true);
                f.ticks_owed.store(debt, Ordering::Relaxed);
                f.ticks_run.set(7);
                let log = std::cell::RefCell::new(Vec::new());
                let mut p = FakePlat::new(&log);
                apply_timer(&mut p, &object, PhysicsTimer::Stop);
                assert!(!f.timer_running());
                assert_eq!((f.ticks_run.get(), f.ticks_owed.load(Ordering::Relaxed)), (0, 0));
                assert_eq!(log.borrow().join(" "), "plat:timer_stop plat:event_clear");
                log.borrow_mut().clear();
                apply_timer(&mut p, &object, PhysicsTimer::Start);
                assert!(f.timer_running());
                assert_eq!(log.borrow().join(" "), "plat:event_clear plat:timer_start(1000)");
            }
            tx.send(()).unwrap();
        });
        let ack = rx.recv_timeout(std::time::Duration::from_secs(5));
        crate::sim_world::write_unlock();
        worker.join().unwrap();
        ack.expect("timer acknowledgements must not wait for the UI writer");
    }

    #[test]
    fn stop_does_not_acknowledge_if_event_reset_aborts() {
        let object = record();
        let f = &object.rts;
        f.set_timer_running(true);
        f.ticks_owed.store(2, Ordering::Relaxed);
        let log = std::cell::RefCell::new(Vec::new());
        let mut p = FakePlat { abort_clear: true, ..FakePlat::new(&log) };
        let aborted = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            apply_timer(&mut p, &object, PhysicsTimer::Stop);
        }));
        assert!(aborted.is_err());
        assert_eq!(log.borrow().join(" "), "plat:timer_stop plat:event_clear");
        assert!(f.timer_running());
        assert_eq!(f.ticks_owed.load(Ordering::Relaxed), 2);
    }

    #[test]
    fn random_range_draws_once() {
        let mut stream = ee_base::random::RandomStream::default();
        let mut expected = ee_base::random::LcgRandom::default();
        assert_eq!(stream.generate_int(3, 9), 3, "the initial draw rounds to the minimum");
        assert_eq!(stream.seed(), expected.next_in_series());
    }

    #[test]
    fn completing_a_tick_after_a_ui_reset_leaves_zero_debt() {
        let object = record();
        let f = &object.rts;
        f.ticks_owed.store(2, Ordering::Relaxed);
        f.finish_tick();
        assert_eq!(f.ticks_owed.load(Ordering::Relaxed), 1);
        f.clear_ticks_owed();
        f.finish_tick();
        assert_eq!(f.ticks_owed.load(Ordering::Relaxed), 0);
    }

    #[test]
    fn the_loop_ticks_twice_at_most_and_stops_on_quit() {
        let object = record();
        let f = &object.rts;
        f.set_timer_running(true);
        f.timer_interval.set(10);
        let mut c = Fake::default();
        c.answer("cts_processed", &[3]);
        c.answer("current_ct", &[4]);
        let log = std::cell::RefCell::new(Vec::new());
        // no message; the time 35 after 0 at an interval of 10 is 3 ticks: 2 owed late
        let mut p = FakePlat { waits: vec![true], receives: vec![None], times: vec![35, 40], ..FakePlat::new(&log) };
        let mut pass = PassOnce { inner: c, ticks: 0, renders: 0 };
        main_loop(&mut pass, &mut p, &Physics::from_worker(object.clone()));
        assert_eq!(pass.ticks, 2, "two ticks at most per timer tick");
        assert_eq!(f.ticks_run.get(), 2);
        // 2 owed late + 1, two run: 1 left
        assert_eq!(f.ticks_owed.load(Ordering::Relaxed), 1);
        assert_eq!(pass.renders, 1);
    }

    #[test]
    fn a_timeout_restarts_the_clock_and_waits_for_a_signal_before_ticking() {
        let object = record();
        let f = &object.rts;
        f.set_timer_running(true);
        let mut c = Fake::default();
        c.answer("cts_processed", &[3]);
        c.answer("current_ct", &[4]);
        let log = std::cell::RefCell::new(Vec::new());
        let mut p = FakePlat {
            waits: vec![true, false, true],
            receives: vec![None],
            times: vec![1, 3001, 3002],
            ..FakePlat::new(&log)
        };
        let mut pass = PassOnce { inner: c, ticks: 0, renders: 0 };
        main_loop(&mut pass, &mut p, &Physics::from_worker(object.clone()));
        assert_eq!((pass.ticks, pass.renders), (1, 1));
        assert!(p.waits.is_empty());
        assert!(log
            .borrow()
            .join(" ")
            .contains("plat:event_wait(3000) plat:timer_stop plat:timer_start(1000) plat:event_wait(3000)"));
    }

    #[test]
    fn a_zero_millisecond_interval_uses_the_system_timer_minimum_without_changing_the_record() {
        let object = record();
        let f = &object.rts;
        f.set_timer_running(true);
        f.timer_interval.set(0);
        let mut c = Fake::default();
        c.answer("cts_processed", &[3]);
        c.answer("current_ct", &[4]);
        let log = std::cell::RefCell::new(Vec::new());
        let mut p = FakePlat { waits: vec![], receives: vec![None], times: vec![3, 4], ..FakePlat::new(&log) };
        let mut pass = PassOnce { inner: c, ticks: 0, renders: 0 };
        main_loop(&mut pass, &mut p, &Physics::from_worker(object.clone()));
        assert_eq!((pass.ticks, pass.renders), (2, 1));
        assert_eq!(f.ticks_owed.load(Ordering::Relaxed), 1, "three milliseconds elapsed");
        assert_eq!(f.timer_interval.get(), 0);
    }

    /// As the driver ends a game: no server's run, so the loop reports that it is between two ticks.
    #[test]
    fn the_headless_loop_reports_that_it_leaves_the_game_alone() {
        let object = record();
        let f = &object.rts;
        f.set_timer_running(true);
        std::thread::scope(|scope| {
            let physics = scope.spawn(|| {
                let log = std::cell::RefCell::new(Vec::new());
                let (waits, receives, times) = (Vec::new(), Vec::new(), Vec::new());
                let mut p = FakePlat { waits, receives, times, sim: true, ..FakePlat::new(&log) };
                let mut pass = PassOnce { inner: Fake::default(), ticks: 0, renders: 0 };
                main_loop(&mut pass, &mut p, &Physics::from_worker(object.clone()));
                let waited = log.borrow().contains(&"plat:wait_message(1)".into());
                (pass.ticks, waited)
            });
            assert!(f.parked.wait_timeout(20_000));
            f.stop_thread.store(true, Ordering::Release);
            assert_eq!(physics.join().unwrap(), (0, true));
        });
    }

    /// Stop after the first pass signals the renderer.
    struct PassOnce {
        inner: Fake,
        ticks: usize,
        renders: usize,
    }

    impl TickDriver for PassOnce {
        fn signal_render_now(&mut self, physics: &EePhysicsObject) {
            self.renders += 1;
            physics.rts.stop_thread.store(true, Ordering::Release);
        }
        fn ticks_to_process(&self, _: &EePhysicsObject) -> u32 {
            5
        }
        fn tick(&mut self, _physics: &Physics, _scope: &WorldScope) {
            self.ticks += 1;
        }
    }
    macro_rules! forward {
        ($($name:ident($($a:ident: $t:ty),*) $(-> $r:ty)?;)*) => {
            $(fn $name(&mut self, $($a: $t),*) $(-> $r)? { self.inner.$name($($a),*) })*
        };
    }
    impl PhysicsCpp for PassOnce {
        forward! {
            sim_server() -> Option<ServerHandle>;
            sim_communications_tick(server: ServerHandle);
            cts_processed() -> u32;
            current_ct() -> u32;
        }
    }
}

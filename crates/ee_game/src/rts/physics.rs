//! `RTSPhysics`' bodies (LLE round 8, from `src/RTS Engine/Physics/RTSPhysics.cpp`): the simulation thread's
//! construction and teardown, its main loop, its messages, the saved timing state and the speed.
//!
//! The class is `EEPhysics` (`ee/EEPhysics.h`: the original's pair EEPhysics > RTSPhysics folded into one class with
//! no virtuals, scenario/RTS lane round 3); RTSPhysics' plain timing members are the record [`EeRtsPhysicsFields`],
//! a base of the class, so the bodies here read and write them in place. The thread, the events, the timer and the
//! lock are Rust objects (ee_base ts, time) reached through their slots in the C++ object. What were the virtuals'
//! overrides are EEPhysics' Rust bodies (ee_game physics.rs), called directly, as are the world's lock and the
//! communications (gamecpp net.rs); the rest (the record's place in the class, the random generator,
//! the debug output) is a one-statement shim of `EEPhysics.cpp` ([`PhysicsCpp`]). The server
//! messages' queue is Rust's ([`server_queue_push`]; was the C++ member `std::deque<NEMessage*> mServerMessages`).
//!
//! The UI can clear the pending ticks during a world update. Atomic counters keep
//! that reset and the simulation thread's tick accounting in one modification order.

use core::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use ee_net::net::ffi_server::ServerId;

use ee_base::seam::Out;

use crate::sim_world::WorldScope;
#[cfg(not(test))]
use ee_base::fs::ResultCode as _;
use ee_base::time::Timer;
use ee_base::ts::ReentrantMutex;
use ee_base::ts::{Event, MessageThread};
use std::sync::Arc;

/// `RTSPhysics`' plain members (`ee/EEPhysics.h`), in the class's order: a base of the class. The UI and the
/// simulation thread share the record, so every member changes in place through a shared reference: the plain
/// values are atomics ([`Plain`]), the thread, events, timer and lock are [`Slot`]s.
#[repr(C)]
#[allow(non_snake_case)]
#[derive(Default)]
pub struct EeRtsPhysicsFields {
    /// saved, otherwise unused (= 0)
    pub mL28: Plain<u32>,
    /// the timer runs (= false)
    pub mTimerRunning: AtomicBool,
    /// seconds per tick (= 1)
    pub mSpeed: Plain<f32>,
    /// the timer's interval in milliseconds (= 1000)
    pub mTimerInterval: Plain<u32>,
    /// (= 1)
    pub mTicksPerSecond: Plain<u32>,
    /// the ticks run since the timer started
    pub mTicksRun: Plain<u32>,
    /// the ticks the loop still owes
    pub mTicksOwed: AtomicU32,
    /// the constructor's ticks per second
    pub mDefaultTicksPerSecond: Plain<u32>,
    /// the thread is to end (message 0x401)
    pub mStopThread: AtomicBool,
    /// (= true before the thread starts)
    pub mSlowPlayback: Plain<bool>,
    /// the ctor's graphics' address (the loop sets its `mRenderNow`)
    pub mGraphics: AtomicUsize,
    /// `CreateThread(this->mThread, RTSPhysics::Main, this)` (the game posts 0x502/0x503 through it)
    pub mThread: Slot<MessageThread>,
    pub mThreadCreated: Slot<Event>,
    pub mStartThreadMainLoop: Slot<Event>,
    pub mThreadDone: Slot<Event>,
    pub mTimerTick: Slot<Event>,
    /// the ctor's timer (the game's, shared with the startup that made it)
    pub mTimer: Slot<Timer>,
    pub mServerMessageQueueLock: Slot<ReentrantMutex>,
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

/// A shared object's slot (the thread, an event, the timer, a lock): set by the constructor, cleared by the
/// destructor, read as a clone of its `Arc` so that no borrow of the slot outlives the call.
pub struct Slot<T>(std::sync::Mutex<Option<Arc<T>>>);

impl<T> Default for Slot<T> {
    fn default() -> Self {
        Self(std::sync::Mutex::new(None))
    }
}

impl<T> Slot<T> {
    fn lock(&self) -> std::sync::MutexGuard<'_, Option<Arc<T>>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
    /// The object, if the slot holds one.
    pub fn get(&self) -> Option<Arc<T>> {
        self.lock().clone()
    }
    pub fn set(&self, value: Option<Arc<T>>) {
        *self.lock() = value;
    }
    pub fn take(&self) -> Option<Arc<T>> {
        self.lock().take()
    }
    pub fn is_some(&self) -> bool {
        self.lock().is_some()
    }
}

impl EeRtsPhysicsFields {
    pub(crate) fn clear_ticks_owed(&self) {
        self.mTicksOwed.store(0, Ordering::Relaxed);
    }

    fn finish_tick(&self) {
        // The UI may have cleared the debt while the tick ran. A late
        // completion must never turn that zero into u32::MAX.
        let _ = self.mTicksOwed.try_update(Ordering::Relaxed, Ordering::Relaxed, |n| n.checked_sub(1));
    }

    /// A running-to-stopped transition acknowledges the worker's timer
    /// shutdown and debt clear. Already stopped is not a queue barrier.
    pub(crate) fn timer_running(&self) -> bool {
        self.mTimerRunning.load(Ordering::Acquire)
    }

    fn set_timer_running(&self, running: bool) {
        self.mTimerRunning.store(running, Ordering::Release);
    }
}

ee_base::seam! {
    trait PhysicsCpp;
    fn fields(physics: usize) -> usize = rust::f;
    fn set_graphics(physics: usize, graphics: usize) = rust::set_graphics;
    fn signal_render_now(physics: usize) = rust::signal_render_now;
    fn random_seed(physics: usize) -> u32 = rust::random_seed;
    @sim_world: &mut ee_sim::World; fn set_random_seed(physics: usize, seed: u32) = rust::set_random_seed;
    fn messages_size(physics: usize) -> usize = rust::messages_size;
    fn messages_front(physics: usize) -> usize = rust::messages_front;
    fn messages_pop_front(physics: usize) = rust::messages_pop_front;
    fn message_dereference(message: usize) = rust::message_dereference;
    fn handle_message(physics: usize, message: u32, first: usize, second: usize) = rust::handle_message;
    fn idle(physics: usize) = rust::idle;
    fn ee_physics(physics: usize) -> usize = rust::ee_physics;
    fn ticks_to_process(ee_physics: usize) -> u32 = rust::ticks_to_process;
    fn sim_server() -> Option<ServerId> = rust::sim_server;
    fn sim_communications_tick(server: ServerId) = rust::sim_communications_tick;
    fn after_tick_hook() -> Option<fn(&mut ee_sim::World)> = rust::after_tick_hook;
    fn cts_processed() -> u32 = rust::cts_processed;
    fn current_ct() -> u32 = rust::current_ct;
    fn read_ulong(file: usize, out: Out<u32>) -> i32 = rust::read_ulong;
    fn read_bool(file: usize, out: Out<bool>) -> i32 = rust::read_bool;
    fn read_float(file: usize, out: Out<f32>) -> i32 = rust::read_float;
    fn write_ulong(file: usize, value: u32) -> i32 = rust::write_ulong;
    fn write_bool(file: usize, value: bool) -> i32 = rust::write_bool;
    fn write_float(file: usize, value: f32) -> i32 = rust::write_float;
}

/// The calls [`PhysicsCpp`] answers in Rust: the record's pointer members (through the one C++ call, `fields`, that
/// finds the record in the class), the graphics' render event in its record, the saved file through ee_base's
/// `CppFile` (the `FSFile` overloads the C++ made), EEPhysics' bodies (were its virtuals' overrides; the class is
/// the only physics, so `ee_physics` is the object itself), and the communications.
#[cfg(not(test))]
pub(crate) mod rust {
    use super::*;
    use core::ffi::c_void;
    use ee_base::fs::FileHandle;
    use ee_base::fs::{FsFile, FsWrite};

    /// The record's address: the object is the record.
    pub(super) fn f(physics: usize) -> usize {
        physics
    }
    /// `mRandom.GetSeed()`
    pub fn random_seed(physics: usize) -> u32 {
        crate::gamecpp::records::with_physics(physics, |o| o.shared.random.seed())
    }
    /// `mRandom.SetSeed(seed)`
    pub fn set_random_seed(physics: usize, seed: u32, sim_world: &mut ee_sim::World) {
        crate::gamecpp::records::with_physics(physics, |o| install_gameplay_seed(o.owner, &o.shared, seed, sim_world));
    }
    pub fn messages_size(physics: usize) -> usize {
        super::server_queue_len(physics)
    }
    pub fn messages_front(physics: usize) -> usize {
        super::server_queue_front(physics)
    }
    pub fn messages_pop_front(physics: usize) {
        super::server_queue_pop_front(physics)
    }
    pub fn set_graphics(physics: usize, graphics: usize) {
        crate::gamecpp::records::with_physics(physics, |o| o.rts.mGraphics.store(graphics, Ordering::Relaxed));
    }
    pub fn signal_render_now(physics: usize) {
        crate::rts::graphics::signal_render_now(crate::gamecpp::records::with_physics(physics, |o| {
            o.rts.mGraphics.load(Ordering::Relaxed)
        }));
    }
    pub fn message_dereference(message: usize) {
        crate::lle::nemsg::release(message)
    }
    pub fn handle_message(physics: usize, message: u32, first: usize, second: usize) {
        crate::physics::ee_physics_handle_message(
            physics as *mut c_void,
            message,
            first as *mut c_void,
            second as *mut c_void,
        )
    }
    pub fn idle(physics: usize) {
        crate::physics::ee_physics_idle(physics as *mut c_void)
    }
    pub fn ee_physics(physics: usize) -> usize {
        physics
    }
    pub fn ticks_to_process(physics: usize) -> u32 {
        crate::gamecpp::records::with_physics(physics, |object| object.shared.clock.saved().mTicksToProcess)
    }
    /// `dynamic_cast<NESynchronousServer*>(gCommunications)`: the server's Rust object (0 for a client or none)
    pub fn sim_server() -> Option<ServerId> {
        if crate::gamecpp::net::present() {
            crate::gamecpp::net::global().server
        } else {
            None
        }
    }
    pub fn sim_communications_tick(server: ServerId) {
        // (a freed server has no tick to send)
        server.sim_communications_tick().ok();
    }
    // EE-SIM installs this once when dumping ticks or checking finite values.
    pub(crate) static AFTER_TICK: std::sync::OnceLock<fn(&mut ee_sim::World)> = std::sync::OnceLock::new();

    pub fn after_tick_hook() -> Option<fn(&mut ee_sim::World)> {
        AFTER_TICK.get().copied()
    }
    pub fn cts_processed() -> u32 {
        crate::gamecpp::net::global().get(ee_net::net::ffi_comms::EeNetCommsField::CtsProcessed) as u32
    }
    pub fn current_ct() -> u32 {
        crate::gamecpp::net::global().current_ct() as u32
    }
    fn file(file: usize) -> FileHandle {
        FileHandle::from_raw(file as usize)
    }
    pub fn read_ulong(f: usize, out: Out<u32>) -> i32 {
        file(f).read_u32().store_in(out.0)
    }
    pub fn read_bool(f: usize, out: Out<bool>) -> i32 {
        file(f).read_bool().store_in(out.0) as i32
    }
    pub fn read_float(f: usize, out: Out<f32>) -> i32 {
        file(f).read_f32().store_in(out.0) as i32
    }
    pub fn write_ulong(f: usize, value: u32) -> i32 {
        // `Write(const unsigned long&)` is `Write(uint32_t)`
        file(f).write_u32(value as u32).code() as i32
    }
    pub fn write_bool(f: usize, value: bool) -> i32 {
        file(f).write_bool(value).code() as i32
    }
    pub fn write_float(f: usize, value: f32) -> i32 {
        file(f).write_f32(value).code() as i32
    }
}

/// The platform's calls (the Rust Thread System, Time Manager and simulation flags), a trait so that the tests can
/// stand in for them.
pub trait PhysicsPlat {
    fn event_new(&mut self, slot: &mut Option<Arc<Event>>, manual: bool) -> i32;
    fn event_free(&mut self, event: Option<Arc<Event>>);
    fn event_set(&mut self, event: Option<&Event>);
    fn event_clear(&mut self, event: Option<&Event>);
    fn event_wait(&mut self, event: Option<&Event>, timeout: u32) -> i32;
    fn thread_new(&mut self, slot: &mut Option<Arc<MessageThread>>, parameter: usize) -> i32;
    fn thread_free(&mut self, thread: Option<Arc<MessageThread>>);
    fn thread_set_priority(&mut self, thread: Option<&MessageThread>, priority: ee_base::ts::ThreadPriority) -> i32;
    fn thread_set_name(&mut self, thread: Option<&MessageThread>, name: &[u8]);
    fn thread_receive(
        &mut self,
        thread: Option<&MessageThread>,
        message: &mut u32,
        first: &mut usize,
        second: &mut usize,
    ) -> i32;
    fn timer_stop(&mut self, timer: Option<&Timer>);
    /// 0 when it started, otherwise `TMTimer::Start`'s error code.
    fn timer_start(&mut self, timer: Option<&Timer>) -> i32;
    /// Milliseconds.
    fn timer_set_interval(&mut self, timer: Option<&Timer>, interval: u32);
    fn timer_set_event(&mut self, timer: Option<&Timer>, event: Option<&Arc<Event>>);
    fn fp_precision53(&mut self);
    fn fp_check53(&mut self);
    fn time(&mut self) -> u32;
    fn sleep(&mut self, milliseconds: u32);
    fn sim_mode(&mut self) -> bool;
    fn sim_run(&mut self) -> bool;
    fn sim_after_tick(&mut self, physics: usize);
    fn verify(&mut self, ok: bool, line: u32, expression: &'static [u8]);
}

/// `kErrorOK`, `keseOK`.
const OK: i32 = 0;
/// `TSEvent::Wait`'s timeout.
const WAIT_TIMEOUT: i32 = 0x11;
/// A thread that could not be started.
#[cfg(not(test))]
const THREAD_NOT_CREATED: i32 = 1;
/// `TSThread::Receive` with nothing counted.
#[cfg(not(test))]
const RECEIVE_NOTHING: i32 = 3;
/// `kThreadMessageQuit`.
const MESSAGE_QUIT: u32 = 0x401;
/// `kFPPrecision53`'s `_PC_53`.
#[cfg(not(test))]
const FP_PRECISION_53: u32 = 0x10000;

/// The server messages each physics object queues (was `std::deque<NEMessage*> mServerMessages`, RTSPhysics +0x04;
/// game core round 25), by the object's address; used under the object's server message lock, as the deque was.
static SERVER_MESSAGES: std::sync::Mutex<std::collections::BTreeMap<usize, std::collections::VecDeque<usize>>> =
    std::sync::Mutex::new(std::collections::BTreeMap::new());

fn with_queue<R>(physics: usize, f: impl FnOnce(&mut std::collections::VecDeque<usize>) -> R) -> R {
    let mut all = SERVER_MESSAGES.lock().unwrap_or_else(|e| e.into_inner());
    let q = all.entry(physics).or_default();
    let r = f(q);
    if q.is_empty() {
        all.remove(&physics);
    }
    r
}

/// Preserve the RTS partial-load boundary. The seed takes effect as soon
/// as its word is read, even if a later field fails to load.
pub(crate) fn install_gameplay_seed(
    _owner: &crate::sim_world::WorldCell,
    recipient: &ee_sim::world::game_hooks::SharedWorld,
    seed: u32,
    sim_world: &mut ee_sim::World,
) -> bool {
    let _guard = crate::gamecpp::WorldReadGuard::acquire();
    {
        let world = &mut *sim_world;
        world.install_gameplay_seed(recipient, seed)
    }
}

/// `mRandom.Generate()` (was EEPhysics.cpp's `ee_rtsphyscpp_random`).
#[cfg(test)]
pub(crate) fn random(physics: usize) -> f32 {
    crate::gamecpp::records::with_physics(physics, |o| o.shared.random.generate())
}

pub fn server_queue_push(physics: usize, message: usize) {
    with_queue(physics, |q| q.push_back(message));
}

/// `mServerMessages.size()`.
pub fn server_queue_len(physics: usize) -> usize {
    with_queue(physics, |q| q.len())
}

/// `mServerMessages.front()` (the queue is not empty).
pub fn server_queue_front(physics: usize) -> usize {
    with_queue(physics, |q| *q.front().expect("a queued server message"))
}

/// `mServerMessages.pop_front()`.
pub fn server_queue_pop_front(physics: usize) {
    with_queue(physics, |q| {
        q.pop_front();
    });
}

/// Run `body` with the physics' record (`fields(physics)`: the live object's, or a test's object's).
fn with_fields<C: PhysicsCpp, R>(c: &mut C, physics: usize, body: impl FnOnce(&mut C, &EeRtsPhysicsFields) -> R) -> R {
    let address = c.fields(physics);
    crate::gamecpp::records::with_physics(address, |object| body(c, &object.rts))
}

/// `RTSPhysics::RTSPhysics`: the events, a stopped timer, the thread (waited for until it starts) and the server
/// messages' lock.
pub fn construct<C: PhysicsCpp, P: PhysicsPlat>(
    c: &mut C,
    p: &mut P,
    physics: usize,
    graphics: usize,
    timer: Option<Arc<Timer>>,
    default_ticks_per_second: i32,
    priority: ee_base::ts::ThreadPriority,
    sim_world: &mut ee_sim::World,
) {
    with_fields(c, physics, |c, f| {
        let new_event = |p: &mut P, slot: &Slot<Event>, manual: bool| {
            let mut event = None;
            let r = p.event_new(&mut event, manual);
            slot.set(event);
            r
        };
        let r = new_event(p, &f.mThreadCreated, true);
        p.verify(r == OK, 49, b"TSScheduler::CreateEvent(this->mThreadCreated) == keseOK");
        let r = new_event(p, &f.mThreadDone, true);
        p.verify(r == OK, 50, b"TSScheduler::CreateEvent(this->mThreadDone) == keseOK");
        let r = new_event(p, &f.mStartThreadMainLoop, true);
        p.verify(r == OK, 51, b"TSScheduler::CreateEvent(this->mStartThreadMainLoop) == keseOK");
        let r = new_event(p, &f.mTimerTick, false);
        p.verify(r == OK, 52, b"TSScheduler::CreateEvent(this->mTimerTick,false) == keseOK");
        f.mSpeed.set(1.0);
        f.mDefaultTicksPerSecond.set(default_ticks_per_second as u32);
        f.mTicksPerSecond.set(1);
        f.mTimerInterval.set(1000);
        f.mTicksRun.set(0);
        f.clear_ticks_owed();
        f.mL28.set(0);
        f.set_timer_running(false);
        f.mStopThread.store(false, Ordering::Release);
        c.set_graphics(physics, graphics);
        c.set_random_seed(physics, 1, sim_world);
        f.mTimer.set(timer);
        let t = f.mTimer.get();
        let t = t.as_deref();
        p.timer_stop(t);
        p.timer_set_event(t, f.mTimerTick.get().as_ref());
        p.timer_set_interval(t, f.mTimerInterval.get());
        f.mSlowPlayback.set(true);
        // The thread waits for mStartThreadMainLoop before it reads mThread.
        let mut thread = None;
        let r = p.thread_new(&mut thread, physics);
        f.mThread.set(thread.clone());
        p.verify(r == OK, 81, b"TSScheduler::CreateThread(this->mThread, RTSPhysics::Main, (void*)this) == keseOK");
        let r = p.thread_set_priority(thread.as_deref(), priority);
        p.verify(r == OK, 82, b"this->mThread->SetPriority(inThreadPriority) == keseOK");
        p.event_wait(f.mThreadCreated.get().as_deref(), u32::MAX);
        p.thread_set_name(thread.as_deref(), b"Physics");
        f.mServerMessageQueueLock.set(Some(Arc::new(ReentrantMutex::new())));
        let made = f.mServerMessageQueueLock.is_some();
        p.verify(made, 91, b"TSScheduler::CreateCriticalSection(this->mServerMessageQueueLock) == keseOK");
    })
}

/// `RTSPhysics::~RTSPhysics`: the timer stopped, the events and the thread destroyed, the queued server messages
/// dereferenced under their lock, the lock destroyed.
pub fn destruct<C: PhysicsCpp, P: PhysicsPlat>(c: &mut C, p: &mut P, physics: usize) {
    with_fields(c, physics, |c, f| {
        p.timer_stop(f.mTimer.get().as_deref());
        p.event_free(f.mThreadCreated.take());
        p.event_free(f.mThreadDone.take());
        p.event_free(f.mStartThreadMainLoop.take());
        p.event_free(f.mTimerTick.take());
        p.thread_free(f.mThread.take());
        let lock = f.mServerMessageQueueLock.get().expect("live server queue lock");
        {
            let _guard = lock.lock();
            while c.messages_size(physics) > 0 {
                let m = c.messages_front(physics);
                c.messages_pop_front(physics);
                c.message_dereference(m);
            }
        }
        drop(lock);
        f.mServerMessageQueueLock.set(None);
    })
}

/// `RTSPhysics::Load`: the seed, the counters and flags (the saved running flag read and dropped), then the timer
/// reset at the saved interval and restarted only when it already ran; the first read error.
pub fn load<C: PhysicsCpp, P: PhysicsPlat>(
    c: &mut C,
    p: &mut P,
    physics: usize,
    file: usize,
    sim_world: &mut ee_sim::World,
) -> i32 {
    with_fields(c, physics, |c, f| {
        let mut seed: u32 = 0;
        let mut running = false;
        let mut stop = false;
        let read_ulong = |c: &mut C, field: &Plain<u32>| {
            let mut v = field.get();
            let r = c.read_ulong(file, Out::of(&mut v));
            field.set(v);
            r
        };
        let mut r = c.read_ulong(file, Out::of(&mut seed));
        if r == OK {
            c.set_random_seed(physics, seed, sim_world);
            r = read_ulong(c, &f.mL28);
        }
        if r == OK {
            r = c.read_bool(file, Out::of(&mut running));
        }
        if r == OK {
            let mut v = f.mSpeed.get();
            r = c.read_float(file, Out::of(&mut v));
            f.mSpeed.set(v);
        }
        if r == OK {
            r = read_ulong(c, &f.mTimerInterval);
        }
        if r == OK {
            r = read_ulong(c, &f.mTicksPerSecond);
        }
        if r == OK {
            r = read_ulong(c, &f.mTicksRun);
        }
        if r == OK {
            r = read_ulong(c, &f.mDefaultTicksPerSecond);
        }
        if r == OK {
            r = c.read_bool(file, Out::of(&mut stop));
            if r == OK {
                f.mStopThread.store(stop, Ordering::Release);
                let mut v = f.mSlowPlayback.get();
                r = c.read_bool(file, Out::of(&mut v));
                f.mSlowPlayback.set(v);
            }
        }
        f.clear_ticks_owed();
        let t = f.mTimer.get();
        let t = t.as_deref();
        p.timer_stop(t);
        p.timer_set_interval(t, f.mTimerInterval.get());
        if f.timer_running() {
            r = p.timer_start(t);
        }
        r
    })
}

/// `RTSPhysics::Save`: the seed, the counters and flags; the first write error.
pub fn save<C: PhysicsCpp>(c: &mut C, physics: usize, file: usize) -> i32 {
    let (running, stop, l28, speed, interval, tps, ticks_run, default_tps, slow) = with_fields(c, physics, |_, f| {
        (
            f.timer_running(),
            f.mStopThread.load(Ordering::Acquire),
            f.mL28.get(),
            f.mSpeed.get(),
            f.mTimerInterval.get(),
            f.mTicksPerSecond.get(),
            f.mTicksRun.get(),
            f.mDefaultTicksPerSecond.get(),
            f.mSlowPlayback.get(),
        )
    });
    let seed = c.random_seed(physics);
    let steps: [&dyn Fn(&mut C) -> i32; 9] = [
        &|c: &mut C| c.write_ulong(file, seed),
        &|c: &mut C| c.write_ulong(file, l28),
        &|c: &mut C| c.write_bool(file, running),
        &|c: &mut C| c.write_float(file, speed),
        &|c: &mut C| c.write_ulong(file, interval),
        &|c: &mut C| c.write_ulong(file, tps),
        &|c: &mut C| c.write_ulong(file, ticks_run),
        &|c: &mut C| c.write_ulong(file, default_tps),
        &|c: &mut C| c.write_bool(file, stop),
    ];
    for step in steps {
        let r = step(c);
        if r != OK {
            return r;
        }
    }
    c.write_bool(file, slow)
}

/// Program seconds per tick, restarting a running timer on change. The
/// caller owns admission of the resulting frequency to the simulation.
#[must_use]
pub fn set_speed<C: PhysicsCpp, P: PhysicsPlat>(c: &mut C, p: &mut P, physics: usize, speed: f32) -> u32 {
    with_fields(c, physics, |_, f| {
        if speed != f.mSpeed.get() {
            f.mSpeed.set(speed);
            let interval = ee_base::math::um::floor_unsigned(speed * 1000.0);
            f.mTimerInterval.set(interval);
            f.mTicksPerSecond.set(ee_base::math::um::floor_unsigned(1.0 / speed));
            let restart = f.timer_running();
            let t = f.mTimer.get();
            let t = t.as_deref();
            p.timer_stop(t);
            p.timer_set_interval(t, interval);
            if restart {
                p.timer_start(t);
            }
        }
        // Timer callbacks have completed. Deliver even an unchanged interval
        // since the simulation multiplier can have changed independently.
        f.mTicksPerSecond.get()
    })
}

/// `RTSPhysics::HandleMessage`: quit; stop the timer; start it.
pub fn handle_message<C: PhysicsCpp, P: PhysicsPlat>(c: &mut C, p: &mut P, physics: usize, message: u32) {
    with_fields(c, physics, |_, f| match message {
        MESSAGE_QUIT => f.mStopThread.store(true, Ordering::Release),
        0x402 => {
            p.timer_stop(f.mTimer.get().as_deref());
            p.event_clear(f.mTimerTick.get().as_deref());
            f.mTicksRun.set(0);
            f.clear_ticks_owed();
            // The UI may replace the match as soon as it observes false.
            // Do not acquire the frame gate before acknowledging this stop.
            f.set_timer_running(false);
        }
        0x404 => {
            f.mTicksRun.set(0);
            f.clear_ticks_owed();
            p.event_clear(f.mTimerTick.get().as_deref());
            p.timer_start(f.mTimer.get().as_deref());
            f.set_timer_running(true);
        }
        _ => {}
    })
}

/// The loop owns the guard. A tick only borrows it and cannot release it
/// before the simulation hook or the render notification.
trait TickDriver: PhysicsCpp {
    fn tick_scope(&self, physics: usize) -> WorldScope<'static> {
        #[cfg(not(test))]
        {
            WorldScope::write_session(crate::gamecpp::records::with_physics(physics, |o| o.owner))
        }
        #[cfg(test)]
        {
            let _ = physics;
            WorldScope::write()
        }
    }
    fn tick(&mut self, physics: usize, scope: &WorldScope);
}

#[cfg(not(test))]
impl TickDriver for Ffi {
    fn tick(&mut self, physics: usize, scope: &WorldScope) {
        crate::physics::ee_physics_tick(physics, scope)
    }
}

/// One step of the loop's tick: a tick run and counted (`Tick`, `mTicksRun++`).
fn tick_once<C: TickDriver>(c: &mut C, f: &EeRtsPhysicsFields, physics: usize, scope: &WorldScope) {
    c.tick(physics, scope);
    f.mTicksRun.set(f.mTicksRun.get().wrapping_add(1));
}

/// `RTSPhysics::Main`: the simulation thread. Handles its messages and, while the timer runs, ticks the game (at
/// most twice per timer tick, limited by the communication ticks) and wakes the renderer; idles otherwise. In the
/// headless simulation (`SIM_MODE`) it ticks as fast as the server's ticks allow, while `SIM_RUN` is set.
fn main_loop<C: TickDriver, P: PhysicsPlat>(c: &mut C, p: &mut P, physics: usize) -> u32 {
    with_fields(c, physics, |c, f| {
        let mut last_time: u32 = 0;
        let (mut message, mut first, mut second) = (0u32, 0usize, 0usize);
        let stop = || f.mStopThread.load(Ordering::Acquire);
        let running = || f.timer_running();
        let owed = || f.mTicksOwed.load(Ordering::Relaxed);
        p.event_set(f.mThreadCreated.get().as_deref());
        p.event_wait(f.mStartThreadMainLoop.get().as_deref(), u32::MAX);
        p.fp_precision53();
        let thread = f.mThread.get();
        while !stop() {
            let r = p.thread_receive(thread.as_deref(), &mut message, &mut first, &mut second);
            p.fp_check53();
            if r == OK {
                c.handle_message(physics, message, first, second);
            }
            if running() && !stop() && p.sim_mode() {
                let ee = c.ee_physics(physics);
                let server = c.sim_server();
                let run = p.sim_run();
                let Some(server) = server.filter(|_| run && ee != 0) else {
                    p.sleep(1);
                    continue;
                };
                c.sim_communications_tick(server);
                loop {
                    let scope = c.tick_scope(physics);
                    tick_once(c, f, physics, &scope);
                    if let Some(hook) = c.after_tick_hook() {
                        if let Some(owner) = scope.owner {
                            owner.command(hook);
                        }
                    }
                    let more = c.ticks_to_process(ee) > 0 && running() && !stop();
                    if !more {
                        p.sim_after_tick(ee);
                    }
                    drop(scope);
                    if !more {
                        break;
                    }
                    if p.thread_receive(thread.as_deref(), &mut message, &mut first, &mut second) == OK {
                        c.handle_message(physics, message, first, second);
                    }
                }
            } else if running() && !stop() {
                let interval = f.mTimerInterval.get();
                let ticks = p.time().wrapping_sub(last_time) / interval;
                if ticks > 1 {
                    f.mTicksOwed.fetch_add(ticks - 1, Ordering::Relaxed);
                }
                loop {
                    let r = p.event_wait(f.mTimerTick.get().as_deref(), 3000);
                    last_time = p.time();
                    if r == WAIT_TIMEOUT {
                        let t = f.mTimer.get();
                        let t = t.as_deref();
                        p.timer_stop(t);
                        p.timer_set_interval(t, f.mTimerInterval.get());
                        p.timer_start(t);
                        ee_base::error::debug_out(
                            b"!RTSPhysics::Main: the timer wasn't ticking. Performed a hard reset on the timer.\n",
                        );
                    }
                    if r != WAIT_TIMEOUT {
                        break;
                    }
                }
                let scope = c.tick_scope(physics);
                f.mTicksOwed.fetch_add(1, Ordering::Relaxed);
                let ee = c.ee_physics(physics);
                let behind = c.cts_processed().wrapping_add(1) < c.current_ct();
                if behind {
                    f.mTicksOwed.store(100000, Ordering::Relaxed);
                }
                if !behind && ee != 0 && c.ticks_to_process(ee) < owed() {
                    let to_proc = c.ticks_to_process(ee);
                    f.mTicksOwed.fetch_min(to_proc.max(1), Ordering::Relaxed);
                }
                if owed() > 0 && running() && !test_halted() {
                    tick_once(c, f, physics, &scope);
                    f.finish_tick();
                    if owed() > 0 && running() && !test_halted() {
                        tick_once(c, f, physics, &scope);
                        f.finish_tick();
                    }
                }
                c.signal_render_now(physics);
                drop(scope);
            } else {
                c.idle(physics);
                c.signal_render_now(physics);
                p.sleep(1);
            }
        }
        drop(thread);
        p.event_set(f.mThreadDone.get().as_deref());
        0
    })
}

/// TEST ONLY: the reference scenes' halt (fixture `halt`, [`crate::fixture::scene`]): no tick while it holds.
#[cfg(not(test))]
fn test_halted() -> bool {
    crate::fixture::scene::physics_held()
}
#[cfg(test)]
fn test_halted() -> bool {
    false
}

/// The platform calls on the Rust objects themselves.
#[cfg(not(test))]
pub struct Plat;

#[cfg(not(test))]
impl PhysicsPlat for Plat {
    fn event_new(&mut self, slot: &mut Option<Arc<Event>>, manual: bool) -> i32 {
        *slot = Some(Arc::new(Event::new(manual)));
        OK
    }
    fn event_free(&mut self, event: Option<Arc<Event>>) {
        drop(event);
    }
    fn event_set(&mut self, event: Option<&Event>) {
        event.expect("constructed physics event").set();
    }
    fn event_clear(&mut self, event: Option<&Event>) {
        event.expect("constructed physics event").reset();
    }
    fn event_wait(&mut self, event: Option<&Event>, timeout: u32) -> i32 {
        if event.expect("constructed physics event").wait_timeout(timeout) {
            OK
        } else {
            WAIT_TIMEOUT
        }
    }
    fn thread_new(&mut self, slot: &mut Option<Arc<MessageThread>>, parameter: usize) -> i32 {
        let spawned = ee_base::ts::SCHEDULER.spawn_with(
            0,
            |thread| *slot = Some(Arc::clone(thread)),
            move || {
                ee_rts_physics_main(parameter as *mut core::ffi::c_void);
            },
        );
        if spawned.is_ok() {
            OK
        } else {
            *slot = None;
            THREAD_NOT_CREATED
        }
    }
    fn thread_free(&mut self, thread: Option<Arc<MessageThread>>) {
        if let Some(thread) = thread {
            let _ = ee_base::ts::SCHEDULER.unregister(&thread);
        }
    }
    fn thread_set_priority(&mut self, thread: Option<&MessageThread>, priority: ee_base::ts::ThreadPriority) -> i32 {
        thread.expect("live physics thread").set_priority(priority);
        OK
    }
    fn thread_set_name(&mut self, thread: Option<&MessageThread>, name: &[u8]) {
        thread.expect("live physics thread").set_name(&String::from_utf8_lossy(name));
    }
    fn thread_receive(
        &mut self,
        thread: Option<&MessageThread>,
        message: &mut u32,
        first: &mut usize,
        second: &mut usize,
    ) -> i32 {
        match thread.expect("live physics thread").receive(&ee_base::ts::SCHEDULER) {
            Ok(m) => {
                *message = m.message;
                *first = m.first;
                *second = m.second;
                OK
            }
            Err(_) => RECEIVE_NOTHING,
        }
    }
    fn timer_stop(&mut self, timer: Option<&Timer>) {
        if let Some(timer) = timer {
            let _ = timer.stop(); // stopped already is as good
        }
    }
    fn timer_start(&mut self, timer: Option<&Timer>) -> i32 {
        match timer.map_or(Err(ee_base::time::TimerError::NotRunning), Timer::start) {
            Ok(()) => OK,
            Err(ee_base::time::TimerError::Busy) => 5,
            Err(_) => 3,
        }
    }
    fn timer_set_interval(&mut self, timer: Option<&Timer>, interval: u32) {
        if let Some(timer) = timer {
            let _ = timer.set_interval(std::time::Duration::from_millis(interval.into()));
        }
    }
    fn timer_set_event(&mut self, timer: Option<&Timer>, event: Option<&Arc<Event>>) {
        if let Some(timer) = timer {
            let _ = timer.set_target(event.cloned().map(ee_base::time::TimerTarget::Event));
        }
    }
    fn fp_precision53(&mut self) {
        ee_base::util::fp::set_precision(FP_PRECISION_53);
    }
    fn fp_check53(&mut self) {
        if ee_base::util::fp::precision() != FP_PRECISION_53 {
            ee_base::util::fp::set_precision(FP_PRECISION_53);
        }
        if ee_base::util::fp::rounding() != 0 {
            ee_base::util::fp::set_rounding(0);
        }
    }
    fn time(&mut self) -> u32 {
        ee_base::time::current_time() as u32
    }
    fn sleep(&mut self, milliseconds: u32) {
        ee_base::plat_core::time::sleep(milliseconds);
    }
    fn sim_mode(&mut self) -> bool {
        ee_base::plat_core::sim::SIM_MODE.get() != 0
    }
    fn sim_run(&mut self) -> bool {
        ee_base::plat_core::sim::SIM_RUN.get() != 0
    }
    fn sim_after_tick(&mut self, physics: usize) {
        if let Some(driver) = crate::sim_driver::driver::driver().filter(|d| d.observes_ticks()) {
            let (owner, shared) = crate::gamecpp::records::with_physics(physics, |o| (o.owner, o.shared.clone()));
            owner.update(std::panic::Location::caller(), |sim_world| {
                crate::sim_driver::ffi::ee_sim_driver_after_tick(driver, owner, &shared, sim_world)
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
    pub graphics: usize,
    pub timer: Option<Arc<Timer>>,
    pub default_ticks_per_second: i32,
    pub priority: ee_base::ts::ThreadPriority,
}

/// `RTSPhysics::RTSPhysics`.
#[cfg(not(test))]
pub fn physics_construct(physics: usize, cfg: PhysicsConfig, sim_world: &mut ee_sim::World) {
    construct(
        &mut Ffi,
        &mut Plat,
        physics,
        cfg.graphics,
        cfg.timer,
        cfg.default_ticks_per_second,
        cfg.priority,
        sim_world,
    )
}

/// `RTSPhysics::~RTSPhysics`.
#[cfg(not(test))]
pub fn physics_destruct(physics: usize) {
    destruct(&mut Ffi, &mut Plat, physics)
}

/// `RTSPhysics::Main` (the thread's function).
#[cfg(not(test))]
pub fn ee_rts_physics_main(physics: *mut core::ffi::c_void) -> u32 {
    main_loop(&mut Ffi, &mut Plat, physics as usize)
}

/// `RTSPhysics::Load`.
#[cfg(not(test))]
pub fn physics_load(physics: usize, file: usize, sim_world: &mut ee_sim::World) -> i32 {
    load(&mut Ffi, &mut Plat, physics, file, sim_world)
}

/// `RTSPhysics::Save`.
#[cfg(not(test))]
pub fn physics_save(physics: usize, file: usize) -> i32 {
    save(&mut Ffi, physics, file)
}

/// `RTSPhysics::SetSpeed`.
#[cfg(not(test))]
#[must_use]
pub fn physics_set_speed(physics: usize, speed: f32) -> u32 {
    set_speed(&mut Ffi, &mut Plat, physics, speed)
}

/// `RTSPhysics::HandleMessage` (the base's: EEPhysics calls it for the messages it does not take).
#[cfg(not(test))]
pub fn physics_handle_message(physics: usize, message: u32) {
    handle_message(&mut Ffi, &mut Plat, physics, message)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ee_base::seam::Fake;

    /// The platform's calls, logged into the same log as the C++ shims' (`plat:` lines).
    struct FakePlat<'a> {
        log: &'a std::cell::RefCell<Vec<String>>,
        waits: Vec<i32>,
        receives: Vec<(i32, u32)>,
        times: Vec<u32>,
        sim: bool,
        abort_clear: bool,
    }
    impl FakePlat<'_> {
        fn note(&self, s: String) {
            self.log.borrow_mut().push(format!("plat:{s}"));
        }
    }
    impl PhysicsPlat for FakePlat<'_> {
        fn event_new(&mut self, slot: &mut Option<Arc<Event>>, manual: bool) -> i32 {
            self.note(format!("event_new({manual})"));
            *slot = None;
            0
        }
        fn event_free(&mut self, _e: Option<Arc<Event>>) {
            self.note("event_free".into());
        }
        fn event_set(&mut self, _e: Option<&Event>) {
            self.note("event_set".into());
        }
        fn event_clear(&mut self, _e: Option<&Event>) {
            self.note("event_clear".into());
            assert!(!self.abort_clear, "injected event reset failure");
        }
        fn event_wait(&mut self, _e: Option<&Event>, t: u32) -> i32 {
            self.note(format!("event_wait({t})"));
            if self.waits.is_empty() {
                0
            } else {
                self.waits.remove(0)
            }
        }
        fn thread_new(&mut self, slot: &mut Option<Arc<MessageThread>>, _p: usize) -> i32 {
            self.note("thread_new".into());
            *slot = None;
            0
        }
        fn thread_free(&mut self, _t: Option<Arc<MessageThread>>) {
            self.note("thread_free".into());
        }
        fn thread_set_priority(&mut self, _t: Option<&MessageThread>, p: ee_base::ts::ThreadPriority) -> i32 {
            self.note(format!("priority({p:?})"));
            0
        }
        fn thread_set_name(&mut self, _t: Option<&MessageThread>, name: &[u8]) {
            assert_eq!(name, b"Physics");
            self.note("name".into());
        }
        fn thread_receive(&mut self, _t: Option<&MessageThread>, m: &mut u32, _a: &mut usize, _b: &mut usize) -> i32 {
            let (r, msg) = if self.receives.is_empty() { (1, 0) } else { self.receives.remove(0) };
            *m = msg;
            r
        }
        fn timer_stop(&mut self, _t: Option<&Timer>) {
            self.note("timer_stop".into());
        }
        fn timer_start(&mut self, _t: Option<&Timer>) -> i32 {
            self.note("timer_start".into());
            0
        }
        fn timer_set_interval(&mut self, _t: Option<&Timer>, i: u32) {
            self.note(format!("timer_interval({i})"));
        }
        fn timer_set_event(&mut self, _t: Option<&Timer>, _e: Option<&Arc<Event>>) {
            self.note("timer_event".into());
        }
        fn fp_precision53(&mut self) {}
        fn fp_check53(&mut self) {}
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
        fn sim_mode(&mut self) -> bool {
            self.sim
        }
        fn sim_run(&mut self) -> bool {
            true
        }
        fn sim_after_tick(&mut self, _: usize) {
            self.note("sim_after_tick".into());
        }
        fn verify(&mut self, ok: bool, line: u32, _e: &'static [u8]) {
            assert!(ok, "verify at {line}");
        }
    }

    /// A physics object with the constructor's timing.
    fn record() -> Box<crate::physics::EePhysicsObject> {
        let object = Box::<crate::physics::EePhysicsObject>::default();
        object.rts.mSpeed.set(1.0);
        object.rts.mTimerInterval.set(1000);
        object.rts.mTicksPerSecond.set(1);
        object
    }

    /// A fake whose `fields` is the record.
    fn fake(f: &crate::physics::EePhysicsObject) -> Fake {
        let mut c = Fake::default();
        c.answer("fields", &[core::ptr::from_ref(f).expose_provenance() as i64; 64]);
        c
    }

    #[test]
    fn construction_makes_the_events_timer_thread_and_lock_in_order() {
        let object = record();
        let f = &object.rts;
        let mut c = fake(&object);
        let log = std::cell::RefCell::new(Vec::new());
        let mut p =
            FakePlat { log: &log, waits: vec![], receives: vec![], times: vec![], sim: false, abort_clear: false };
        let timer = Arc::new(Timer::new(std::time::Duration::ZERO, true));
        construct(
            &mut c,
            &mut p,
            7,
            8,
            Some(Arc::clone(&timer)),
            15,
            ee_base::ts::ThreadPriority::Highest,
            &mut ee_sim::World::new(),
        );
        assert!(f.mServerMessageQueueLock.is_some());
        assert_eq!(f.mDefaultTicksPerSecond.get(), 15);
        assert!(f.mSlowPlayback.get());
        assert_eq!(f.mTimerInterval.get(), 1000);
        assert_eq!(
            log.borrow().join(" "),
            "plat:event_new(true) plat:event_new(true) plat:event_new(true) plat:event_new(false) plat:timer_stop \
             plat:timer_event plat:timer_interval(1000) plat:thread_new plat:priority(Highest) \
             plat:event_wait(4294967295) plat:name"
        );
        assert!(c.calls().contains("set_graphics(7, 8)\nset_random_seed(7, 1)"));
        assert!(f.mTimer.get().is_some_and(|t| Arc::ptr_eq(&t, &timer)));
        let lock = Arc::downgrade(&f.mServerMessageQueueLock.get().unwrap());
        c.answer("messages_size", &[1, 0]);
        c.answer("messages_front", &[91]);
        destruct(&mut c, &mut p, 7);
        assert!(lock.upgrade().is_none());
        assert!(!f.mServerMessageQueueLock.is_some());
        assert_eq!(c.count("message_dereference"), 1);
    }

    #[test]
    fn load_stops_at_the_first_error_and_resets_the_timer() {
        let object = record();
        let f = &object.rts;
        let mut c = fake(&object);
        c.out("read_ulong", 77).out("read_ulong", 5);
        c.answer("read_bool", &[0, 4]);
        c.out("read_bool", 1);
        c.out("read_float", 0);
        let log = std::cell::RefCell::new(Vec::new());
        let mut p =
            FakePlat { log: &log, waits: vec![], receives: vec![], times: vec![], sim: false, abort_clear: false };
        f.mTicksOwed.store(9, Ordering::Relaxed);
        let r = load(&mut c, &mut p, 1, 2, &mut ee_sim::World::new());
        assert_eq!(r, 4, "the second bool's error");
        assert!(c.calls().contains("set_random_seed(1, 77)"));
        assert_eq!(f.mL28.get(), 5);
        assert_eq!(f.mTicksOwed.load(Ordering::Relaxed), 0);
        assert_eq!(c.count("read_bool"), 2, "the slow playback flag is not read after an error");
        assert_eq!(log.borrow().join(" "), "plat:timer_stop plat:timer_interval(0)");
        // an error stops the reads
        let other = record();
        let mut c2 = fake(&other);
        c2.answer("read_ulong", &[0, 3]);
        let r = load(&mut c2, &mut p, 1, 2, &mut ee_sim::World::new());
        assert_eq!(r, 3);
        assert_eq!(c2.count("read_bool"), 0);
    }

    #[test]
    fn save_writes_ten_fields_and_stops_at_an_error() {
        let object = record();
        let f = &object.rts;
        f.mL28.set(4);
        let mut c = fake(&object);
        c.answer("random_seed", &[99]);
        assert_eq!(save(&mut c, 1, 2), 0);
        let writes: Vec<_> = c.log.iter().filter(|l| l.starts_with("write")).cloned().collect();
        assert_eq!(writes.len(), 10);
        assert_eq!(writes[0], "write_ulong(2, 99)");
        assert_eq!(writes[1], "write_ulong(2, 4)");
        assert_eq!(writes[3], "write_float(2, 1.0)");
        let mut c2 = fake(&object);
        c2.answer("write_bool", &[6]);
        assert_eq!(save(&mut c2, 1, 2), 6);
        assert_eq!(c2.log.iter().filter(|l| l.starts_with("write")).count(), 3);
    }

    #[test]
    fn set_speed_and_messages() {
        let object = record();
        let f = &object.rts;
        let mut c = fake(&object);
        let log = std::cell::RefCell::new(Vec::new());
        let mut p =
            FakePlat { log: &log, waits: vec![], receives: vec![], times: vec![], sim: false, abort_clear: false };
        assert_eq!(set_speed(&mut c, &mut p, 1, 0.25), 4);
        assert_eq!((f.mTimerInterval.get(), f.mTicksPerSecond.get()), (250, 4));
        assert_eq!(set_speed(&mut c, &mut p, 1, 0.25), 4);
        // An unchanged interval must return the actual loaded frequency,
        // even if an old save disagrees with the rounded reciprocal.
        f.mTicksPerSecond.set(7);
        assert_eq!(set_speed(&mut c, &mut p, 1, 0.25), 7);
        assert_eq!(log.borrow().iter().filter(|l| *l == "plat:timer_stop").count(), 1);
        f.mTicksRun.set(5);
        f.mTicksOwed.store(2, Ordering::Relaxed);
        handle_message(&mut c, &mut p, 1, 0x402);
        assert_eq!(f.mTicksOwed.load(Ordering::Relaxed), 0);
        assert_eq!((f.mSpeed.get(), f.mTicksRun.get(), f.timer_running()), (0.25, 0, false));
        assert_eq!(set_speed(&mut c, &mut p, 1, 0.1), 10);
        assert_eq!(f.mTicksPerSecond.get(), 10);
        handle_message(&mut c, &mut p, 1, 0x404);
        assert!(f.timer_running());
        log.borrow_mut().clear();
        assert_eq!(set_speed(&mut c, &mut p, 1, 0.25), 4);
        assert_eq!(log.borrow().join(" "), "plat:timer_stop plat:timer_interval(250) plat:timer_start");
        handle_message(&mut c, &mut p, 1, 0x401);
        assert!(f.mStopThread.load(Ordering::Acquire));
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
                f.mTicksOwed.store(debt, Ordering::Relaxed);
                f.mTicksRun.set(7);
                let log = std::cell::RefCell::new(Vec::new());
                let mut p = FakePlat {
                    log: &log,
                    waits: vec![],
                    receives: vec![],
                    times: vec![],
                    sim: false,
                    abort_clear: false,
                };
                let mut c = fake(&object);
                handle_message(&mut c, &mut p, 1, 0x402);
                assert!(!f.timer_running());
                assert_eq!((f.mTicksRun.get(), f.mTicksOwed.load(Ordering::Relaxed)), (0, 0));
                assert_eq!(log.borrow().join(" "), "plat:timer_stop plat:event_clear");
                log.borrow_mut().clear();
                handle_message(&mut c, &mut p, 1, 0x404);
                assert!(f.timer_running());
                assert_eq!(log.borrow().join(" "), "plat:event_clear plat:timer_start");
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
        f.mTicksOwed.store(2, Ordering::Relaxed);
        let log = std::cell::RefCell::new(Vec::new());
        let mut p =
            FakePlat { log: &log, waits: vec![], receives: vec![], times: vec![], sim: false, abort_clear: true };
        let mut c = fake(&object);
        let aborted = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            handle_message(&mut c, &mut p, 1, 0x402);
        }));
        assert!(aborted.is_err());
        assert_eq!(log.borrow().join(" "), "plat:timer_stop plat:event_clear");
        assert!(f.timer_running());
        assert_eq!(f.mTicksOwed.load(Ordering::Relaxed), 2);
    }

    #[test]
    fn random_range_draws_once() {
        let stream = ee_base::random::RandomStream::default();
        let mut expected = ee_base::random::LcgRandom::default();
        assert_eq!(stream.generate_int(3, 9), 3, "the initial draw rounds to the minimum");
        assert_eq!(stream.seed(), expected.next_in_series());
    }

    #[test]
    fn completing_a_tick_after_a_ui_reset_leaves_zero_debt() {
        let object = record();
        let f = &object.rts;
        f.mTicksOwed.store(2, Ordering::Relaxed);
        f.finish_tick();
        assert_eq!(f.mTicksOwed.load(Ordering::Relaxed), 1);
        f.clear_ticks_owed();
        f.finish_tick();
        assert_eq!(f.mTicksOwed.load(Ordering::Relaxed), 0);
    }

    #[test]
    fn the_loop_ticks_twice_at_most_and_stops_on_quit() {
        let object = record();
        let f = &object.rts;
        f.set_timer_running(true);
        f.mTimerInterval.set(10);
        let mut c = fake(&object);
        c.answer("ee_physics", &[1, 1]);
        c.answer("ticks_to_process", &[5, 5, 5, 5]);
        c.answer("cts_processed", &[3]);
        c.answer("current_ct", &[4]);
        let log = std::cell::RefCell::new(Vec::new());
        // no message; the time 35 after 0 at an interval of 10 is 3 ticks: 2 owed late
        let mut p = FakePlat {
            log: &log,
            waits: vec![0],
            receives: vec![(1, 0)],
            times: vec![35, 40],
            sim: false,
            abort_clear: false,
        };
        let mut pass = PassOnce { inner: c, ticks: 0 };
        let n = main_loop(&mut pass, &mut p, 1);
        assert_eq!(n, 0);
        assert_eq!(pass.ticks, 2, "two ticks at most per timer tick");
        assert_eq!(f.mTicksRun.get(), 2);
        // 2 owed late + 1, two run: 1 left
        assert_eq!(f.mTicksOwed.load(Ordering::Relaxed), 1);
        assert_eq!(pass.inner.count("signal_render_now"), 1);
    }

    /// Stop after the first pass signals the renderer.
    struct PassOnce {
        inner: Fake,
        ticks: usize,
    }

    impl TickDriver for PassOnce {
        fn tick(&mut self, _physics: usize, _scope: &WorldScope) {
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
            fields(physics: usize) -> usize;
            set_graphics(physics: usize, graphics: usize);
            random_seed(physics: usize) -> u32;
            set_random_seed(physics: usize, seed: u32, sim_world:&mut ee_sim::World);
            messages_size(physics: usize) -> usize;
            messages_front(physics: usize) -> usize;
            messages_pop_front(physics: usize);
            message_dereference(message: usize);
            handle_message(physics: usize, message: u32, first: usize, second: usize);
            idle(physics: usize);
            ee_physics(physics: usize) -> usize;
            ticks_to_process(ee_physics: usize) -> u32;
            sim_server() -> Option<ServerId>;
            sim_communications_tick(server: ServerId);
            after_tick_hook() -> Option<fn(&mut ee_sim::World)>;
            cts_processed() -> u32;
            current_ct() -> u32;
            read_ulong(file: usize, out: Out<u32>) -> i32;
            read_bool(file: usize, out: Out<bool>) -> i32;
            read_float(file: usize, out: Out<f32>) -> i32;
            write_ulong(file: usize, value: u32) -> i32;
            write_bool(file: usize, value: bool) -> i32;
            write_float(file: usize, value: f32) -> i32;
        }
        fn signal_render_now(&mut self, physics: usize) {
            self.inner.signal_render_now(physics);
            with_fields(&mut self.inner, physics, |_, f| f.mStopThread.store(true, Ordering::Release));
        }
    }
}

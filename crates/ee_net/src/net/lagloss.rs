//! `NELagLossSimulator` whole (the original NELagLossSimulator.cpp, LLE 0x1003d84c..0x1003ddda, with its inline
//! members and the `NETimestampedMessage` it queued): simulated packet loss on the client's sends and receipts, and
//! simulated lag on its receipts. A lagged message waits in a list sorted by its release time (a later one after
//! every equal one) until the lag thread ("CommLagLoss") hands it to the receive callback.
//!
//! The original's critical section is a re-entrant lock, held where it held it: around the list's insertion, and in
//! the lag thread across each delivery (the callback runs under it) and the release time's reading. The settings the
//! original read and wrote without a lock are atomics (the switches, percentages and lag range) or slots (the
//! events, the thread); the random series (reseeded with the clock at construction, drawn by `process` and `send`,
//! which run on different threads) is behind its own mutex, never held across a call out.
//!
//! The rolls are the original's f32 expressions: `Generate() * 99 + 1 < percentage`, and a lag of
//! `Generate(min, max)` truncated toward zero (a C cast) added to the clock with 32-bit wrapping.
//! Kept as the original did: messages still lagged when the lag is turned off without a flush, or when the
//! simulator is freed, are never released.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::SeqCst};
use std::sync::{Arc, Mutex};

use ee_base::random::URandom;

use crate::net::handles::NetError;
use crate::net::qhost::*;
use parking_lot::ReentrantMutex;

const LOSS_SCALE: f32 = 99.0;

pub struct LagLoss<H: QHost> {
    pub host: H,
    lock: ReentrantMutex<()>,
    /// (release time, message), sorted by time
    list: Mutex<Vec<(u32, Msg)>>,
    random: Mutex<URandom>,
    thread: ThreadSlot<H::Thread>,
    queue_changed: EventSlot<H::Event>,
    thread_exit: EventSlot<H::Event>,
    thread_started: EventSlot<H::Event>,
    thread_finished: EventSlot<H::Event>,
    receive_loss: AtomicU32,
    send_loss: AtomicU32,
    lag_min: AtomicU32,
    lag_max: AtomicU32,
    lag_enabled: AtomicBool,
    receive_loss_enabled: AtomicBool,
    send_loss_enabled: AtomicBool,
    flush_on_disable: AtomicBool,
}

impl<H: QHost> LagLoss<H> {
    /// The constructor: lag and loss off, the series seeded with the clock (as stored: a 0 stays 0).
    pub fn new(host: H) -> Self {
        let seed = host.time();
        LagLoss {
            host,
            lock: ReentrantMutex::new(()),
            list: Mutex::new(Vec::new()),
            random: Mutex::new(URandom { seed }),
            thread: ThreadSlot::new(),
            queue_changed: EventSlot::new(),
            thread_exit: EventSlot::new(),
            thread_started: EventSlot::new(),
            thread_finished: EventSlot::new(),
            receive_loss: AtomicU32::new(0f32.to_bits()),
            send_loss: AtomicU32::new(0f32.to_bits()),
            lag_min: AtomicU32::new(0),
            lag_max: AtomicU32::new(0),
            lag_enabled: AtomicBool::new(false),
            receive_loss_enabled: AtomicBool::new(false),
            send_loss_enabled: AtomicBool::new(false),
            flush_on_disable: AtomicBool::new(false),
        }
    }

    /// The destructor's work: the lag thread stopped without a flush.
    pub fn release(&self) {
        if self.lag_enabled.load(SeqCst) {
            self.disable_lag(false);
        }
    }

    fn with_list<R>(&self, f: impl FnOnce(&mut Vec<(u32, Msg)>) -> R) -> R {
        f(&mut self.list.lock().unwrap_or_else(|e| e.into_inner()))
    }

    fn roll(&self) -> f32 {
        let r = self.random.lock().unwrap_or_else(|e| e.into_inner()).generate();
        r * LOSS_SCALE + 1.0
    }

    fn new_event(&self, slot: &EventSlot<H::Event>) {
        slot.put(self.host.event_new());
    }

    pub fn disable_receive_loss(&self) {
        self.receive_loss_enabled.store(false, SeqCst);
    }
    pub fn disable_send_loss(&self) {
        self.send_loss_enabled.store(false, SeqCst);
    }
    pub fn enable_receive_loss(&self, percentage: f32) {
        self.receive_loss.store(percentage.to_bits(), SeqCst);
        self.receive_loss_enabled.store(true, SeqCst);
    }
    pub fn enable_send_loss(&self, percentage: f32) {
        self.send_loss.store(percentage.to_bits(), SeqCst);
        self.send_loss_enabled.store(true, SeqCst);
    }
    pub fn lag_range(&self) -> (u32, u32) {
        (self.lag_min.load(SeqCst), self.lag_max.load(SeqCst))
    }
    pub fn receive_loss_percentage(&self) -> f32 {
        f32::from_bits(self.receive_loss.load(SeqCst))
    }
    pub fn send_loss_percentage(&self) -> f32 {
        f32::from_bits(self.send_loss.load(SeqCst))
    }
    pub fn set_lag_range(&self, minimum: u32, maximum: u32) {
        self.lag_min.store(minimum, SeqCst);
        self.lag_max.store(maximum, SeqCst);
    }
    pub fn set_receive_loss_percentage(&self, percentage: f32) {
        self.receive_loss.store(percentage.to_bits(), SeqCst);
    }
    pub fn set_send_loss_percentage(&self, percentage: f32) {
        self.send_loss.store(percentage.to_bits(), SeqCst);
    }

    /// `EnableLag`: the range set, four events made, the lag thread started (waited for) and named.
    pub fn enable_lag(self: &Arc<Self>, minimum: u32, maximum: u32)
    where
        H: Send + Sync + 'static,
    {
        self.set_lag_range(minimum, maximum);
        self.lag_enabled.store(true, SeqCst);
        self.new_event(&self.queue_changed);
        self.new_event(&self.thread_exit);
        self.new_event(&self.thread_started);
        self.new_event(&self.thread_finished);
        let (me, lost) = (Arc::clone(self), Arc::clone(self));
        let lost = move || [&lost.thread_started, &lost.thread_finished].into_iter().for_each(|e| e.set(&lost.host));
        self.thread.put(self.host.thread_new(THREAD_LAG, thread_body(move || me.lag_thread(), lost)));
        self.thread_started.wait(&self.host, WAIT_INFINITE);
        self.thread.with(|t| self.host.thread_name(t, "CommLagLoss"));
    }

    /// `DisableLag`: the lag thread told to exit (delivering what is lagged when `flush`) and waited for; its events
    /// and the thread freed.
    pub fn disable_lag(&self, flush: bool) {
        if !self.lag_enabled.load(SeqCst) {
            return;
        }
        self.flush_on_disable.store(flush, SeqCst);
        self.thread_exit.set(&self.host);
        self.queue_changed.set(&self.host);
        self.thread_finished.wait(&self.host, WAIT_INFINITE);
        self.queue_changed.free(&self.host);
        self.thread_exit.free(&self.host);
        self.thread_finished.free(&self.host);
        self.thread_started.free(&self.host);
        self.lag_enabled.store(false, SeqCst);
        self.thread.free(&self.host);
    }

    /// One lagged message out of the list, referenced for the callback, handed to it and given back (the
    /// timestamped message's destructor), all under the lock.
    fn deliver_front(&self) -> bool {
        let front = self.with_list(|l| if l.is_empty() { None } else { Some(l.remove(0)) });
        let Some((_, m)) = front else { return false };
        // `process` never queues a NULL message (the original's destructor would have dereferenced it)
        if m != 0 {
            self.host.msg_reference(m);
            self.host.deliver(Delivery::Received, m);
            self.host.msg_dereference(m);
        }
        true
    }

    /// The lag thread's body (`LagThreadFunction`): waits for the list's change or its first message's release
    /// time, delivers that message, and on exit delivers the rest when told to flush.
    pub fn lag_thread(&self) {
        let mut timeout = WAIT_INFINITE;
        let mut exiting = false;
        let mut running = true;
        self.thread_started.set(&self.host);
        self.host.fpu_start();
        while running {
            self.host.fpu_check();
            match self.queue_changed.wait(&self.host, timeout) {
                Wait::Set => {
                    self.queue_changed.clear(&self.host);
                    if self.thread_exit.wait(&self.host, 0) == Wait::Set {
                        self.thread_exit.clear(&self.host);
                        exiting = true;
                        running = false;
                    }
                }
                Wait::TimedOut => {
                    let _g = self.lock.lock();
                    self.deliver_front();
                }
                Wait::Failed => running = false,
            }
            let _g = self.lock.lock();
            let due = self.with_list(|l| l.first().map(|&(t, _)| t));
            timeout = match due {
                // a release time already past: no wait
                Some(due) => due.saturating_sub(self.host.time()),
                None => WAIT_INFINITE,
            };
        }
        if exiting && self.flush_on_disable.load(SeqCst) {
            let _g = self.lock.lock();
            while self.deliver_front() {}
        }
        self.thread_finished.set(&self.host);
    }

    /// `Process`: a received message dropped by the receive loss roll (given back), queued with a random lag, or
    /// handed to the receive callback.
    pub fn process(&self, m: Msg) {
        if m == 0 {
            return;
        }
        if self.receive_loss_enabled.load(SeqCst) && self.roll() < self.receive_loss_percentage() {
            self.host.msg_dereference(m);
        } else if self.lag_enabled.load(SeqCst) {
            let (minimum, maximum) = self.lag_range();
            let time = if minimum == maximum {
                self.host.time().wrapping_add(maximum)
            } else {
                let lag = self
                    .random
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .generate_range(minimum as f32, maximum as f32);
                // the original's `(long)theLag`: a truncating cast
                self.host.time().wrapping_add(lag as i32 as u32)
            };
            {
                let _g = self.lock.lock();
                self.with_list(|l| {
                    let at = l.iter().position(|&(t, _)| time < t).unwrap_or(l.len());
                    l.insert(at, (time, m));
                });
            }
            self.queue_changed.set(&self.host);
        } else {
            self.host.deliver(Delivery::Received, m);
        }
    }

    /// `Send`: a message dropped by the send loss roll (given back) or handed to the send callback, whose result
    /// this returns.
    pub fn send(&self, m: Msg) -> Result<(), NetError> {
        if m == 0 {
            return Ok(());
        }
        if self.send_loss_enabled.load(SeqCst) && self.roll() < self.send_loss_percentage() {
            self.host.msg_dereference(m);
            return Ok(());
        }
        self.host.send(m)
    }

    /// The messages still lagged (the tests).
    pub fn lagged(&self) -> Vec<(u32, Msg)> {
        let _g = self.lock.lock();
        self.with_list(|l| l.clone())
    }
}

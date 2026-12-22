//! `NERecordPlayback` whole (the original NERecordPlayback.cpp, LLE 0x1004555d..0x10045c00, with its inline
//! members): the message stream between the communications and the game, passed straight on (the game's only
//! mode), recorded to a file with timestamps, or played back from one by the playback thread ("CommRecPlay") at the
//! recorded pace (45 times slower while slow playback is on).
//!
//! The record file: the start time (4 bytes), then per message `[time 4][size 4][message]` (`export_timestamped`).
//! The network targets were never written ("Functionality not implemented yet"): they fail the original's
//! verification and only switch the mode.
//!
//! The fields the playback thread shares with the caller's thread are atomics or slots, as the original shared them
//! without a lock. Kept as the original did: a live message passed while playing back is dropped without being given back;
//! a message read by the playback thread when it is told to quit is never given back.
//! Changed on paths where the original crashed: a record file that ends early ends the playback with the next read;
//! `PlaybackComplete`, `SetSlowPlayback` and `SetNormalPlayback` without the playback thread's events (a network
//! playback, or no playback) answer false / do nothing.

use std::sync::atomic::{AtomicU32, AtomicU8, Ordering::SeqCst};
use std::sync::{Arc, Mutex, PoisonError};

use ee_base::fs;

use crate::net::qhost::*;

pub const MODE_PASSING: u8 = 1;
pub const MODE_RECORDING: u8 = 2;
pub const MODE_PLAYING: u8 = 3;
pub const TARGET_FILE: u8 = 1;
pub const TARGET_NETWORK: u8 = 2;
const UNIT: u32 = 1;
const SLOW_FACTOR: i32 = 45;

pub struct RecPlay<H: QHost> {
    pub host: H,
    thread: ThreadSlot<H::Thread>,
    quit: EventSlot<H::Event>,
    exiting: EventSlot<H::Event>,
    slow_toggle: EventSlot<H::Event>,
    normal_toggle: EventSlot<H::Event>,
    record_file: Mutex<Option<H::File>>,
    playback_file: Mutex<Option<H::File>>,
    start_time: AtomicU32,
    mode: AtomicU8,
    record_target: AtomicU8,
    playback_target: AtomicU8,
}

impl<H: QHost> RecPlay<H> {
    /// The constructor: passing messages on, both targets the file.
    pub fn new(host: H) -> Self {
        RecPlay {
            host,
            thread: ThreadSlot::new(),
            quit: EventSlot::new(),
            exiting: EventSlot::new(),
            slow_toggle: EventSlot::new(),
            normal_toggle: EventSlot::new(),
            record_file: Mutex::new(None),
            playback_file: Mutex::new(None),
            start_time: AtomicU32::new(0),
            mode: AtomicU8::new(MODE_PASSING),
            record_target: AtomicU8::new(TARGET_FILE),
            playback_target: AtomicU8::new(TARGET_FILE),
        }
    }

    fn verify(&self, ok: bool, line: u32) {
        if !ok {
            self.host.verify(UNIT, line);
        }
    }

    /// The destructor's work: back to passing (the playback stopped, the files closed).
    pub fn release(&self) {
        self.switch_modes(MODE_PASSING);
        if let Some(f) = file(&self.record_file) {
            self.host.file_close(f);
        }
    }

    /// A read of the playback file (none: not open).
    fn read_u32(&self, f: Option<H::File>) -> fs::Result<u32> {
        f.map_or(Err(fs::Error::NotOpen), |f| self.host.file_read_u32(f))
    }

    /// A message's `size` bytes. The size is the file's word, so they are read in pieces. Of a message cut short, the
    /// piece with the cut is the last, zeros after it; the original passed such a message on too.
    fn read_message(&self, file: Option<H::File>, size: usize) -> Vec<u8> {
        const PIECE: usize = 64 << 10;
        let mut message = Vec::new();
        loop {
            let at = message.len();
            message.resize(size.min(at + PIECE), 0);
            let read = file.map_or(Err(fs::Error::NotOpen), |f| self.host.file_read(f, &mut message[at..]));
            if read.is_err() {
                self.host.record_cut_short(185);
            }
            if message.len() == size || read.map_or(true, |read| at + read < message.len()) {
                return message;
            }
        }
    }

    pub fn mode(&self) -> u8 {
        self.mode.load(SeqCst)
    }

    pub fn set_slow_playback(&self) {
        self.slow_toggle.set(&self.host);
    }

    pub fn set_normal_playback(&self) {
        self.normal_toggle.set(&self.host);
    }

    /// `PlaybackComplete`: whether the playback thread has finished.
    pub fn playback_complete(&self) -> bool {
        self.verify(self.mode() == MODE_PLAYING, 86);
        self.exiting.is_some() && self.exiting.wait(&self.host, 0) == Wait::Set
    }

    /// The playback thread's body (`PlaybackThreadFunction`).
    pub fn playback_thread(&self) {
        let mut slow = false;
        let mut record_start = 0u32;
        let mut message_time = 0u32;
        let mut keep_going = true;
        let file = file(&self.playback_file);
        self.host.fpu_start();
        let start = self.host.time();
        match self.playback_target.load(SeqCst) {
            TARGET_FILE => match self.read_u32(file) {
                Ok(time) => record_start = time,
                Err(_) => self.host.record_cut_short(142),
            },
            TARGET_NETWORK => self.host.verify(UNIT, 146),
            _ => self.host.verify(UNIT, 150),
        }
        while keep_going {
            self.host.fpu_check();
            let mut payload: Option<Vec<u8>> = None;
            match self.playback_target.load(SeqCst) {
                TARGET_FILE => {
                    let head = self.read_u32(file).and_then(|time| Ok((time, self.read_u32(file)?)));
                    let Ok((time, size)) = head else {
                        self.exiting.set(&self.host);
                        return;
                    };
                    message_time = time;
                    payload = Some(self.read_message(file, size as usize));
                }
                TARGET_NETWORK => self.host.verify(UNIT, 189),
                _ => self.host.verify(UNIT, 193),
            }
            let m = self.host.msg_from_bytes(payload.as_deref());
            drop(payload);
            // the original's unsigned 32-bit sum taken as a signed delay
            let mut delay =
                message_time.wrapping_sub(record_start).wrapping_add(start).wrapping_sub(self.host.time()) as i32;
            if delay < 0 {
                delay = 0;
            }
            if slow {
                delay = delay.wrapping_mul(SLOW_FACTOR);
            }
            while delay > 0 {
                if self.quit.wait(&self.host, 10) == Wait::Set {
                    keep_going = false;
                    break;
                }
                delay = delay.wrapping_sub(20);
                if self.slow_toggle.wait(&self.host, 10) == Wait::Set && !slow {
                    slow = true;
                    delay = delay.wrapping_mul(SLOW_FACTOR);
                }
                delay = delay.wrapping_sub(10);
                if self.normal_toggle.wait(&self.host, 10) == Wait::Set && slow {
                    slow = false;
                    delay = delay / SLOW_FACTOR + 1;
                }
            }
            if delay <= 0 && m != 0 {
                self.host.deliver(Delivery::Played, m);
            }
        }
        self.exiting.set(&self.host);
    }

    /// `Process`: a message passed to the callback; while recording, first written with the time to the record file
    /// (referenced across the callback, as the timestamped message held it). While playing back it is dropped.
    pub fn process(&self, m: Msg) {
        match self.mode() {
            MODE_PASSING => {
                self.host.deliver(Delivery::Played, m);
            }
            MODE_RECORDING => {
                let time = self.host.time();
                let data = export_timestamped(&self.host, m, time);
                match self.record_target.load(SeqCst) {
                    TARGET_FILE => {
                        if let Some(f) = file(&self.record_file) {
                            let _ = self.host.file_write(f, &data);
                        }
                    }
                    TARGET_NETWORK => self.host.verify(UNIT, 308),
                    _ => self.host.verify(UNIT, 312),
                }
                self.host.msg_reference(m);
                self.host.deliver(Delivery::Played, m);
                self.host.msg_dereference(m);
            }
            _ => {}
        }
    }

    /// `PassMode`
    pub fn pass_mode(&self) {
        self.switch_modes(MODE_PASSING);
    }

    /// `RecordMode(FSFileSpec*)`: the file made anew and opened, the start time its first word; the write's result.
    pub fn record_mode_file(&self, f: H::File) -> fs::Result<()> {
        self.switch_modes(MODE_RECORDING);
        if self.host.file_create(f) == Err(fs::Error::AlreadyExists) {
            let r = self.host.file_delete(f);
            self.verify(r.is_ok(), 368);
            let r = self.host.file_create(f);
            self.verify(r.is_ok(), 369);
        }
        let r = self.host.file_open(f, FileAccess::Write);
        self.verify(r.is_ok(), 371);
        *lock(&self.record_file) = Some(f);
        self.record_target.store(TARGET_FILE, SeqCst);
        let t = self.host.time();
        self.start_time.store(t, SeqCst);
        self.host.file_write_u32(f, t)
    }

    /// `RecordMode(address, port)`: never written; fails the verification, then switches.
    pub fn record_mode_network(&self) {
        self.host.verify(UNIT, 396);
        self.switch_modes(MODE_RECORDING);
        self.record_target.store(TARGET_NETWORK, SeqCst);
        self.start_time.store(self.host.time(), SeqCst);
    }

    /// `PlaybackMode(FSFileSpec*)`: the file opened, four events made and the playback thread started and
    /// named; whether the thread started.
    pub fn playback_mode_file(self: &Arc<Self>, f: H::File) -> bool
    where
        H: Send + Sync + 'static,
    {
        self.switch_modes(MODE_PLAYING);
        let r = self.host.file_open(f, FileAccess::Read);
        self.verify(r.is_ok(), 428);
        *lock(&self.playback_file) = Some(f);
        self.playback_target.store(TARGET_FILE, SeqCst);
        for slot in [&self.quit, &self.exiting, &self.slow_toggle, &self.normal_toggle] {
            slot.put(self.host.event_new());
        }
        let (me, lost) = (Arc::clone(self), Arc::clone(self));
        let body = thread_body(move || me.playback_thread(), move || lost.exiting.set(&lost.host));
        self.thread.put(self.host.thread_new(THREAD_PLAYBACK, body));
        let mut started = false;
        self.thread.with(|t| {
            self.host.thread_name(t, "CommRecPlay");
            started = true;
        });
        started
    }

    /// `PlaybackMode(address, port)`: never written; fails the verification, then switches.
    pub fn playback_mode_network(&self) {
        self.host.verify(UNIT, 463);
        self.switch_modes(MODE_PLAYING);
        self.playback_target.store(TARGET_NETWORK, SeqCst);
    }

    /// `SwitchModes`: the old mode's playback thread stopped (told to quit unless it has finished) and freed with
    /// its events, its file closed.
    fn switch_modes(&self, mode: u8) {
        match self.mode() {
            MODE_PLAYING => {
                if self.thread.is_some() {
                    if !self.playback_complete() {
                        self.quit.set(&self.host);
                        self.exiting.wait(&self.host, WAIT_INFINITE);
                    }
                    self.thread.free(&self.host);
                    for e in [&self.quit, &self.exiting, &self.slow_toggle, &self.normal_toggle] {
                        e.free(&self.host);
                    }
                }
                let f = lock(&self.playback_file).take();
                if let Some(f) = f {
                    self.host.file_close(f);
                }
            }
            MODE_RECORDING => {
                let f = lock(&self.record_file).take();
                if let Some(f) = f {
                    self.host.file_close(f);
                }
            }
            _ => {}
        }
        self.mode.store(mode, SeqCst);
    }
}

fn lock<F>(slot: &Mutex<Option<F>>) -> std::sync::MutexGuard<'_, Option<F>> {
    slot.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The file in a slot (copied out: the lock is never held across a host call).
fn file<F: Copy>(slot: &Mutex<Option<F>>) -> Option<F> {
    *lock(slot)
}

//! The Sound Engine objects' golden (`golden_objects.txt`): what the unmodified C++ units did, printed by a driver
//! (random sequences of the public calls of SESoundManager, its nodes, SESample, SEMixer, SEConductor and SEScore over
//! fakes at the engine's seams). Here the same lines run over the Rust objects: this module defines those seams as safe
//! fakes, executes each line's call the way the C++ forwarders made it, and rebuilds the line. What the port no longer
//! has (the sound pool's own lock, a few of the plug-in's queries) the replay prints itself, marked "gone".
//!
//! `EE_SOUND_OBJECTS_GOLDEN=<file> cargo test -p ee_audio --lib golden_objects -- --nocapture` replays a long run.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::ops::{Deref, DerefMut};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;

use crate::dmusic::loader::Resolve;
use crate::mixer::{ChannelState, MixerPlugin, MixerRefusal, MusicSource, OutputSettings, Sample, SampleState};
use crate::sound::codes::{self, mixer_result, result_code, Code, OK};
use crate::sound::conductor::{embellishment, ConductorFields, ScoreId};
use crate::sound::conductorobj::*;
use crate::sound::manager::FileSpec;
use crate::sound::managerobj::*;
use crate::sound::mixerobj::{self, MixerId};
use crate::sound::mixers::ModuleStep;
use crate::sound::objects::*;
use crate::sound::sys::WaitAny;

// ---- the fakes' state (the driver's globals)
#[derive(Default)]
struct World {
    line: String,
    next_ts: i32,
    wait_script: Vec<i32>,
    last_thread: Option<Arc<dyn Fn() + Send + Sync + 'static>>,
    events: Vec<Option<TsEvent>>,
    threads: Vec<Option<TsThread>>,
    /// The files found, by [`FileSpec`].
    specs: Vec<Vec<u8>>,
    /// The sound pool's lock, while there is one.
    pool: Option<i32>,
    // the plug-in
    samples: BTreeMap<usize, FakeSample>,
    next_sample: usize,
    channels: u32,
    max_channels: u32,
    busy: Vec<i32>,
    fail_next: i32,
    fail_latency: i32,
    play_time: i32,
    volume: f32,
    output_rate: u32,
    window: bool,
    music_source: Option<MusicSource>,
    module_valid: [bool; 4],
    module_index: i32,
    module_count: i32,
    module_next: u32,
    load_fail: bool,
    // dmusic
    next_dm: i32,
    fail_loader: bool,
    fail_performance: bool,
    fail_play: bool,
    // the paths
    paths: Vec<Arc<FindFile>>,
    finds: i32,
}

type FindFile = dyn Fn(&str) -> Option<FileSpec> + Send + Sync;

/// A sample of the fake plug-in, under its label.
#[derive(Clone)]
struct FakeSample {
    file: Vec<u8>,
    /// The frames of its decoded wave, which name the wave (0: none loaded).
    wave: u32,
    length_in_bytes: u32,
    bits: u32,
    state: SampleState,
}

thread_local! {
    static W: RefCell<World> = RefCell::new(World {
        max_channels: 32,
        volume: 1.0,
        paths: (0..2).map(|_| -> Arc<FindFile> { Arc::new(find_file) }).collect(),
        busy: vec![0; 64],
        ..Default::default()
    });
}

fn w<R>(f: impl FnOnce(&mut World) -> R) -> R {
    W.with(|w| f(&mut w.borrow_mut()))
}

fn alloc<T>(tbl: &mut Vec<Option<T>>, val: T) -> usize {
    if let Some(i) = tbl.iter().position(Option::is_none) {
        tbl[i] = Some(val);
        i + 1
    } else {
        tbl.push(Some(val));
        tbl.len()
    }
}

fn t(s: String) {
    w(|w| {
        w.line.push(' ');
        w.line.push_str(&s);
    })
}

fn bits(f: f32) -> String {
    format!("{:08x}", f.to_bits())
}

// ---- the Thread System
struct TsEvent {
    id: i32,
}
struct TsThread {
    id: i32,
}

fn next_ts() -> i32 {
    w(|w| {
        w.next_ts += 1;
        w.next_ts
    })
}

/// The fakes `sound::sys` hands to the objects under `cfg(test)`.
pub(crate) mod fakes {
    pub(crate) use super::{
        event_clear, event_free, event_new, event_set, event_wait, event_wait_any, first_module, general_midi_set,
        load_plugin, module_unload, next_module, pool_used, read_file, read_plat_file, report_failed_check,
        round_to_nearest, sleep, thread_free, thread_spawn, Event, Loader, Lock, Performance, Segment, Thread,
    };
}

/// The fakes' Thread System objects: indexes into the world's tables (1-based).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Event(usize);
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Thread(usize);

/// The lock of a manager or a conductor, tracing its guards' lifetimes.
pub(crate) struct Lock<T> {
    id: i32,
    /// Destroyed in the original: what the owner's teardown still does under it is not traced.
    destroyed: AtomicBool,
    value: parking_lot::Mutex<T>,
}

impl<T> Lock<T> {
    pub(crate) fn new(value: T) -> Self {
        let id = next_ts();
        t(format!("cs+{id}"));
        Self { id, destroyed: AtomicBool::new(false), value: parking_lot::Mutex::new(value) }
    }

    pub(crate) fn lock(&self) -> LockGuard<'_, T> {
        let value = self.value.lock();
        let id = (!self.destroyed.load(Ordering::SeqCst)).then_some(self.id);
        if let Some(id) = id {
            t(format!("E{id}"));
        }
        LockGuard { id, value }
    }

    /// The value for the replay's own look, which the original did without its lock.
    pub(crate) fn untraced(&self) -> parking_lot::MutexGuard<'_, T> {
        self.value.lock()
    }

    pub(crate) fn record_destroy(&self) {
        self.destroyed.store(true, Ordering::SeqCst);
        t(format!("cs-{}/0", self.id));
    }
}

pub(crate) struct LockGuard<'a, T> {
    id: Option<i32>,
    value: parking_lot::MutexGuard<'a, T>,
}

impl<T> Deref for LockGuard<'_, T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.value
    }
}

impl<T> DerefMut for LockGuard<'_, T> {
    fn deref_mut(&mut self) -> &mut T {
        &mut self.value
    }
}

impl<T> Drop for LockGuard<'_, T> {
    fn drop(&mut self) {
        if let Some(id) = self.id {
            t(format!("L{id}"));
        }
    }
}

/// Gone: the pool's own lock. Every manager made one (a previous one leaked), and the cleanup destroyed it.
fn pool_lock_new() {
    let id = next_ts();
    t(format!("cs+{id}"));
    w(|w| w.pool = Some(id));
}
/// A node taken from the pool, or given back.
pub(crate) fn pool_used() {
    if let Some(id) = w(|w| w.pool) {
        t(format!("E{id} L{id}"));
    }
}
fn pool_lock_destroy() {
    if let Some(id) = w(|w| w.pool.take()) {
        t(format!("E{id} L{id} cs-{id}/0"));
    }
}

pub(crate) fn event_new(manual: bool) -> Event {
    let id = next_ts();
    t(format!("ev+{id}{}", if manual { "m" } else { "" }));
    Event(w(|w| alloc(&mut w.events, TsEvent { id })))
}
fn event_id(e: &Event) -> i32 {
    w(|w| w.events[e.0 - 1].as_ref().unwrap().id)
}
pub(crate) fn event_free(e: &Event) {
    if let Some(ev) = w(|w| w.events.get_mut(e.0 - 1).and_then(Option::take)) {
        t(format!("ev-{}", ev.id));
    }
}
pub(crate) fn event_set(e: &Event) {
    t(format!("set{}", event_id(e)));
}
pub(crate) fn event_clear(e: &Event) {
    t(format!("clr{}", event_id(e)));
}
pub(crate) fn event_wait(e: &Event, timeout: u32) -> bool {
    t(format!("wait{}/{timeout}", event_id(e)));
    true
}
pub(crate) fn event_wait_any(events: &[&Event], timeout: u32) -> WaitAny {
    let count = events.len();
    let r = w(|w| if w.wait_script.is_empty() { 0 } else { w.wait_script.remove(0) });
    let id = event_id(events[0]);
    t(format!("any{id}/{count}/{timeout}>{r}"));
    match r {
        -1 => WaitAny::TimedOut,
        r if r < 0 => WaitAny::Failed,
        r => WaitAny::Set(r as usize),
    }
}
pub(crate) fn thread_spawn(name: &str, f: Box<dyn Fn() + Send + 'static>, stack: u32) -> Option<Thread> {
    let id = next_ts();
    t(format!("th+{id}/{stack}/0"));
    t(format!("name{id}={name}")); // the original's next step
    let f = std::sync::Mutex::new(f);
    w(|w| w.last_thread = Some(Arc::new(move || (f.lock().unwrap_or_else(|e| e.into_inner()))())));
    Some(Thread(w(|w| alloc(&mut w.threads, TsThread { id }))))
}
pub(crate) fn thread_free(th: &Thread) {
    if let Some(th) = w(|w| w.threads.get_mut(th.0 - 1).and_then(Option::take)) {
        t(format!("th-{}", th.id));
    }
}

// ---- the platform, the engine's leaves
pub(crate) fn sleep(ms: u32) {
    t(format!("sleep{ms}"));
}
pub(crate) fn read_plat_file(path: &[u8]) -> Option<Vec<u8>> {
    let s = std::str::from_utf8(path.strip_suffix(b"\0").unwrap_or(path)).ok()?;
    #[cfg(not(windows))]
    let s = s.replace('\\', "/");
    let data = std::fs::read(s).ok()?;
    (!data.is_empty()).then_some(data)
}
pub(crate) fn report_failed_check(_expression: &str, line: u32) {
    t(format!("VERIFY {line}"));
}
pub(crate) fn round_to_nearest() {}
fn find_file(name: &str) -> Option<FileSpec> {
    t(format!("find:{name}"));
    w(|w| w.finds += 1);
    if name.starts_with('m') {
        return None;
    }
    w(|w| {
        w.specs.push(name.as_bytes().to_vec());
        Some(FileSpec(w.specs.len()))
    })
}
/// Only the production mixer reads a found file.
pub(crate) fn read_file(_file: &FileSpec) -> Option<Vec<u8>> {
    None
}
fn is_valid() -> bool {
    t("isvalid".into());
    w(|w| w.module_valid[w.module_index as usize])
}
pub(crate) fn module_unload() {
    t("unload".into());
}
pub(crate) fn first_module() -> ModuleStep {
    w(|w| w.module_next = 0);
    next_module()
}
pub(crate) fn next_module() -> ModuleStep {
    let (next, count) = w(|w| (w.module_next, w.module_count));
    t(format!("module{next}/{count}"));
    if next as i32 >= count {
        // the driver's table ends with another code than the engine's own end
        return ModuleStep::Failed;
    }
    w(|w| {
        w.module_index = w.module_next as i32;
        w.module_next += 1;
    });
    ModuleStep::Found
}

// ---- the mixer plug-in
fn fail() -> i32 {
    w(|w| std::mem::take(&mut w.fail_next))
}
fn add_sample(sample: FakeSample) -> Sample {
    w(|w| {
        w.next_sample += 1;
        w.samples.insert(w.next_sample, sample);
        Sample(w.next_sample)
    })
}
/// Changes the sample's state after the call `fail` may refuse.
fn change(s: Sample, f: impl FnOnce(&mut SampleState)) -> Result<(), MixerRefusal> {
    let r = fail();
    w(|w| w.samples.get_mut(&s.0).map(|s| f(&mut s.state)));
    mixer_result(r)
}

/// The plug-in: its state is the world's, and a sample's label is its handle.
struct FakePlugin {
    window: bool,
}

pub(crate) fn load_plugin(_settings: &Arc<OutputSettings>) -> Arc<dyn MixerPlugin> {
    Arc::new(FakePlugin { window: w(|w| w.window) })
}

impl MixerPlugin for FakePlugin {
    fn is_valid(&self) -> bool {
        // gone: the start gave the plug-in the window first
        t(format!("init{}", b(self.window)));
        is_valid()
    }
    fn activate(&self) -> Result<(), MixerRefusal> {
        t("activate".into());
        mixer_result(fail())
    }
    fn deactivate(&self) -> Result<(), MixerRefusal> {
        t("deactivate".into());
        mixer_result(fail())
    }
    fn output_rate(&self) -> Option<u32> {
        t("rate".into());
        w(|w| (w.output_rate != 0).then_some(w.output_rate))
    }
    fn set_music_source(&self, source: Option<MusicSource>) {
        t(format!("musicsrc{}", source.is_some() as i32));
        w(|w| w.music_source = source);
    }
    fn channel_count(&self) -> u32 {
        t("chcount".into());
        w(|w| w.channels)
    }
    fn maximum_channel_count(&self) -> u32 {
        t("maxch".into());
        w(|w| w.max_channels)
    }
    fn create_channels(&self, count: u32) -> Result<(), MixerRefusal> {
        t(format!("create{count}"));
        w(|w| w.channels = count);
        Ok(())
    }
    fn destroy_channels(&self) {
        t("destroy".into());
        w(|w| w.channels = 0);
    }
    fn playback_state(&self, s: Sample) -> ChannelState {
        let channel = channel_or_none(s);
        t(format!("busy{channel}"));
        match w(|w| w.busy.get(channel as usize).copied()) {
            Some(5) => ChannelState::Playing,
            Some(6) => ChannelState::Idle,
            _ => ChannelState::Missing,
        }
    }
    fn play_channel(&self, channel: u32) -> Result<(), MixerRefusal> {
        t(format!("playch{channel}"));
        mixer_result(fail())
    }
    fn stop_channel(&self, channel: u32) {
        t(format!("stopch{channel}"));
    }
    fn stop_sample(&self, s: Sample) {
        // (the original stopped channel -1 for a sample on none)
        self.stop_channel(channel_or_none(s));
    }
    fn stop_all_channels(&self) {
        t("stopall".into());
    }
    fn set_channel_sample(&self, channel: u32, s: Sample) -> Result<(), MixerRefusal> {
        t(format!("setch{channel}:S{}", s.0));
        mixer_result(fail())?;
        w(|w| w.samples.get_mut(&s.0).map(|s| s.state.channel = Some(channel)));
        Ok(())
    }
    fn load_sample(&self, file: &FileSpec) -> Sample {
        let name = w(|w| w.specs[file.0 - 1].clone());
        let state =
            SampleState { pan: 0.0, pitch: 1.0, volume: 1.0, looping: false, channel: None, frames: 0, rate: 0 };
        let s = add_sample(FakeSample { file: Vec::new(), wave: 0, length_in_bytes: 0, bits: 0, state });
        t(format!("loadwave:{}>S{}", String::from_utf8_lossy(&name), s.0));
        if w(|w| w.load_fail) && name[0] == b'b' {
            return s;
        }
        let len = name.len() as u32;
        let state = SampleState {
            frames: len * 500 + if name[1] == b'2' { 0 } else { 17 },
            rate: if name[1] == b'3' { 0 } else { 22050 + len },
            ..state
        };
        let loaded = FakeSample { wave: 0x1000 + s.0 as u32, length_in_bytes: len * 1000, bits: 8, file: name, state };
        w(|w| w.samples.insert(s.0, loaded));
        s
    }
    fn duplicate_sample(&self, s: Sample) -> Option<Sample> {
        let mut copy = w(|w| w.samples.get(&s.0).cloned())?;
        copy.state.channel = None;
        let copy = add_sample(copy);
        t(format!("dup:S{}>S{}", s.0, copy.0));
        Some(copy)
    }
    fn delete_sample(&self, s: Sample) {
        t(format!("delwave:S{}", s.0));
        w(|w| w.samples.remove(&s.0));
    }
    fn sample(&self, s: Sample) -> Option<SampleState> {
        w(|w| w.samples.get(&s.0).map(|s| s.state))
    }
    fn forget_sample_channel(&self, s: Sample) {
        w(|w| w.samples.get_mut(&s.0).map(|s| s.state.channel = None));
    }
    fn set_sample_looping(&self, s: Sample, looping: bool) {
        t(format!("loop:S{}={}", s.0, looping as i32));
        w(|w| w.samples.get_mut(&s.0).map(|s| s.state.looping = looping));
    }
    fn set_sample_volume(&self, s: Sample, v: f32) -> Result<(), MixerRefusal> {
        t(format!("vol:S{}={}", s.0, bits(v)));
        change(s, |s| s.volume = v)
    }
    fn set_sample_pan(&self, s: Sample, v: f32) -> Result<(), MixerRefusal> {
        t(format!("pan:S{}={}", s.0, bits(v)));
        change(s, |s| s.pan = v)
    }
    fn set_sample_pitch(&self, s: Sample, v: f32) -> Result<(), MixerRefusal> {
        t(format!("pitch:S{}={}", s.0, bits(v)));
        change(s, |s| s.pitch = v)
    }
    fn set_sample_offset(&self, s: Sample, offset: u32) {
        t(format!("setoff:S{}={offset}", s.0));
    }
    fn sample_play_time(&self, s: Sample) -> (i32, i32) {
        t(format!("ptime:S{}", s.0));
        let (l, p) = (s.0 as i32, w(|w| w.play_time));
        (1000 + l * 10 + p, l * 7 + p)
    }
    fn volume(&self) -> f32 {
        t("getvol".into());
        w(|w| w.volume)
    }
    fn set_volume(&self, v: f32) -> Result<(), MixerRefusal> {
        t(format!("mastervol={}", bits(v)));
        w(|w| w.volume = v);
        Ok(())
    }
    fn set_latency(&self, ms: u32) -> Result<(), MixerRefusal> {
        t(format!("latency{ms}"));
        mixer_result(w(|w| w.fail_latency))
    }
}

// ---- the music engine
pub(crate) struct Loader {
    id: i32,
}
/// Its clones are the same segment.
#[derive(Clone)]
pub(crate) struct Segment {
    id: i32,
    repeats: Arc<AtomicU32>,
}
/// Its clones are the same performance.
#[derive(Clone)]
pub(crate) struct Performance {
    id: i32,
}
fn next_dm() -> i32 {
    w(|w| {
        w.next_dm += 1;
        w.next_dm
    })
}
fn mark(fail: bool) -> &'static str {
    if fail {
        "!"
    } else {
        ""
    }
}

impl Loader {
    pub(crate) fn new() -> Option<Loader> {
        let f = w(|w| w.fail_loader);
        t(format!("dmloader1{}", mark(f)));
        if f {
            return None;
        }
        let id = next_dm();
        t("resolver".into());
        Some(Loader { id })
    }
    pub(crate) fn segment(&mut self, name: &str, resolve: Resolve) -> Option<Segment> {
        let data = resolve(name);
        let len = data.as_ref().map_or(99, |d| d.len());
        let mut text = data.clone().unwrap_or_else(|| b"-".to_vec());
        for b in &mut text {
            if *b == b' ' || *b == b'\r' || *b == b'\n' {
                *b = b'_';
            }
        }
        t(format!("getseg:{name}={len}:{}", String::from_utf8_lossy(&text)));
        if data.is_none() || text.first() == Some(&b'F') {
            return None;
        }
        Some(Segment { id: next_dm(), repeats: Arc::default() })
    }
    pub(crate) fn release(self) {
        t(format!("dmloader-{}", self.id));
    }
}

impl PartialEq for Segment {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

impl Segment {
    pub(crate) fn repeats(&self) -> u32 {
        t(format!("getrep{}", self.id));
        self.repeats.load(Ordering::SeqCst)
    }
    pub(crate) fn set_repeats(&self, repeats: u32) {
        self.repeats.store(repeats, Ordering::SeqCst);
        t(format!("setrep{}={repeats}", self.id));
    }
    pub(crate) fn release(self) {
        t(format!("seg-{}", self.id));
    }
}

impl Performance {
    pub(crate) fn new(rate: u32) -> Option<Performance> {
        let f = w(|w| w.fail_performance);
        t(format!("dmperf{rate}{}", mark(f)));
        (!f).then(|| Performance { id: next_dm() })
    }
    pub(crate) fn release(self) {
        t(format!("dmperf-{}", self.id));
    }
    pub(crate) fn play_segment(&self, s: Option<&Segment>, timing: i32) -> bool {
        let f = w(|w| w.fail_play);
        t(format!("playseg{}/{timing}{}", s.map_or(0, |s| s.id), mark(f)));
        !f
    }
    pub(crate) fn play_transition(&self, s: &Segment, embellishment: i32, timing: i32) -> bool {
        let f = w(|w| w.fail_play);
        t(format!("trans{}/{embellishment}/{timing}{}", s.id, mark(f)));
        !f
    }
    pub(crate) fn set_volume(&self, v: f32) {
        t(format!("dmvol={}", bits(v)));
    }
    pub(crate) fn set_groove_level(&self, level: u8) {
        t(format!("groove={level}"));
    }
    pub(crate) fn stop(&self, lookahead_ms: u32) {
        t(format!("dmstop{lookahead_ms}"));
    }
    pub(crate) fn set_reverb(&self, enabled: bool, gain: f32, mix: f32, time: f32, hf: f32) {
        t(format!("reverb{}/{}/{}/{}/{}", b(enabled), bits(gain), bits(mix), bits(time), bits(hf)));
    }
    pub(crate) fn render(&self, frames: &mut [f32]) {
        // the options the conductor always asked for: float stereo (DmRender_FLOAT | DmRender_STEREO)
        t(format!("render{}/6", frames.len()));
        frames.fill(0.5);
    }
}

/// The built-in general MIDI set (SEGeneralMIDI.c): four bytes here.
pub(crate) fn general_midi_set() -> &'static [u8] {
    b"RIFF"
}

// ---- the replay
struct Replay {
    music: String,
    /// Each conductor's last reverb number, by its handle's raw value.
    reverbs: BTreeMap<usize, i64>,
    manager: Option<SoundManagerId>,
    nodes: [Option<Node>; 8],
    seed: u64,
}

fn mixer_at(i: i32) -> Option<MixerId> {
    u32::try_from(i).ok().and_then(mixerobj::get)
}

fn conductor_at(i: i32) -> Option<ConductorId> {
    mixer_at(i).and_then(MixerId::conductor)
}

/// The conductor's fields (the constructor's without a conductor).
fn fields(c: Option<ConductorId>) -> ConductorFields {
    c.and_then(ConductorId::fields).unwrap_or_default()
}

/// A conductor call's code, [`ConductorError::Invalid`]'s without a conductor.
fn conductor_status(c: Option<ConductorId>, f: impl FnOnce(ConductorId) -> Result<(), ConductorError>) -> i32 {
    result_code(c.ok_or(ConductorError::Invalid).and_then(f))
}

fn h(s: &str) -> f32 {
    f32::from_bits(u32::from_str_radix(s, 16).unwrap())
}

/// The number after `key` in the expected line (a value the driver drew and printed only in a fake call).
fn drawn(expected: &str, key: &str) -> u32 {
    let i = expected.find(key).unwrap_or_else(|| panic!("{key} not in {expected}")) + key.len();
    expected[i..].split(|c: char| !c.is_ascii_digit()).next().unwrap().parse().unwrap()
}

fn dump_samples() {
    for (l, s) in w(|w| w.samples.clone()) {
        let file = std::str::from_utf8(&s.file).unwrap();
        t(format!(
            "S{l}[{},{:x},{},{},{},{},{},{},{},{},{}]",
            if file.is_empty() { "-" } else { file },
            s.wave,
            bits(s.state.volume),
            bits(s.state.pan),
            bits(s.state.pitch),
            s.state.channel.map_or(-1, |c| c as i32),
            s.length_in_bytes,
            s.state.frames,
            s.bits,
            s.state.rate,
            s.state.looping as i32
        ));
    }
}

/// The replay's sound path `k` (2: none).
fn path(k: i32) -> SoundPath {
    w(|w| w.paths.get(k as usize).cloned())
}

/// How many hold each path (its maker, and the manager on it).
fn path_refs() -> (usize, usize) {
    w(|w| (Arc::strong_count(&w.paths[0]), Arc::strong_count(&w.paths[1])))
}

fn same_path(a: &SoundPath, b: &SoundPath) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => Arc::ptr_eq(a, b),
        (None, None) => true,
        _ => false,
    }
}

fn b(v: bool) -> i32 {
    v as i32
}

/// The channel a sample is on, as the original passed it to the mixer (on none: -1).
fn channel_or_none(s: Sample) -> u32 {
    w(|w| w.samples.get(&s.0).and_then(|s| s.state.channel)).unwrap_or(u32::MAX)
}

/// Whether the node's sound is on the first channel, 0, where the original did not call it playing.
fn on_first_channel(n: Node) -> bool {
    n.fields().and_then(|f| f.sample).is_some_and(|s| channel_or_none(s) == 0)
}

/// The ids as the C++ printed them (none: -1).
fn sample_text(id: Option<SampleId>) -> i32 {
    id.map_or(-1, |id| id.raw() as i32)
}

fn instance_text(id: Option<InstanceId>) -> i32 {
    id.map_or(-1, |id| id.raw() as i32)
}

/// The sample a test names.
fn sample_id(raw: u32) -> SampleId {
    SampleId::from_raw(raw).expect("a sample's id")
}

fn instance_id(raw: u32) -> InstanceId {
    InstanceId::from_raw(raw).expect("an instance's id")
}

/// An operation by id. The original also took the none id (-1): it locked the manager and found nothing (`none`). No id
/// is none now, so for those the driver takes the lock.
fn by_id<I, R>(
    m: Option<SoundManagerId>,
    id: Option<I>,
    none: R,
    f: impl FnOnce(SoundManagerId, I) -> Option<R>,
) -> Option<R> {
    let m = m?;
    match id {
        Some(id) => f(m, id),
        None => m.available_channels().map(|_| none),
    }
}

/// [`by_id`] for a status call, which answers `none` for the none id.
fn status_by_id<I>(
    m: Option<SoundManagerId>,
    id: Option<I>,
    none: Result<(), SoundError>,
    f: impl FnOnce(SoundManagerId, I) -> Result<(), SoundError>,
) -> i32 {
    status(m, |m| by_id(Some(m), id, none, |m, id| Some(f(m, id))).unwrap_or(Err(SoundError::Invalid)))
}

/// A status call's code; a missing manager answers `kErrorFailed`, as the facade did.
fn status(m: Option<SoundManagerId>, f: impl FnOnce(SoundManagerId) -> Result<(), SoundError>) -> i32 {
    result_code(m.ok_or(SoundError::Invalid).and_then(f))
}

impl Replay {
    fn set_node(&mut self, k: usize, n: Option<Node>) {
        if let Some(old) = std::mem::replace(&mut self.nodes[k], n) {
            old.dereference();
        }
    }

    /// Runs one line's call (its head is `head`) and returns the result text; `expected` is the driver's line.
    fn run(&mut self, head: &str, expected: &str) -> String {
        let a: Vec<&str> = head.split(' ').collect();
        let i = |k: usize| -> i64 { a[k].parse().unwrap() };
        let u = |k: usize| -> u32 { a[k].parse::<i64>().unwrap() as u32 };
        let sample = |k: usize| SampleId::from_raw(u(k));
        let instance = |k: usize| InstanceId::from_raw(u(k));
        let m = self.manager;
        // conductor ops: "m<idx> c..."
        if a[0].starts_with('m') && a[0][1..].parse::<i32>().is_ok() && a.len() > 1 && a[1].starts_with('c') {
            let c = conductor_at(a[0][1..].parse().unwrap());
            let a = &a[1..];
            let i = |k: usize| -> i64 { a[k].parse().unwrap() };
            return self.conductor(c, a, i, expected);
        }
        match a[0] {
            "seq" => unreachable!(),
            "init" => {
                w(|w| {
                    w.channels = a[1].parse().unwrap();
                    w.module_count = a[2].parse().unwrap();
                    for (k, ch) in a[3].bytes().enumerate() {
                        w.module_valid[k] = ch == b'1';
                    }
                });
                let seed = self.seed;
                if seed.is_multiple_of(5) {
                    t("shutdown-registered".into());
                }
                w(|w| w.window = seed.is_multiple_of(5) || seed % 2 == 1);
                let r = result_code(mixerobj::initialize_mixers());
                format!("{r} {}", mixerobj::count())
            }
            "use0" => format!("{}", result_code(mixerobj::use_mixer(mixer_at(0)))),
            "cfolder0" => {
                format!("{}", conductor_status(conductor_at(0), |c| c.set_music_folder(self.music.as_bytes())))
            }
            "use" => {
                let mx = mixer_at(i(1) as i32);
                let r = result_code(mixerobj::use_mixer(mx));
                format!("{r} {} {}", b(mixerobj::active() == mx), b(mixerobj::active().is_some()))
            }
            "getmixer" => {
                let (r, v) = mixerobj::get(u(1)).map_or((codes::BEYOND_END, 2), |_| (OK, 1));
                format!("{r} {v} {}", mixerobj::count())
            }
            "mixer" => {
                let mx = mixer_at(i(1) as i32).expect("a mixer");
                // gone: the processor's load, the DirectSound interface, the name and the window's messages
                t("cpu ds getname".into());
                let v = is_valid();
                t("msg5".into());
                let rate = mx.plugin().expect("a live mixer").output_rate().unwrap_or(0);
                format!("{} 0 FakeMixer {} 1 {rate}", bits(0.25), b(v))
            }
            "newmgr" => {
                let mx = mixerobj::active().expect("an active mixer");
                pool_lock_new();
                let mgr = SoundManagerId::create(path(i(3) as i32), mx, u(1), Some(u(2)).filter(|&count| count != 0))
                    .expect("a live mixer");
                self.manager = Some(mgr);
                let (p0, p1) = path_refs();
                let av = mgr.available_channels().unwrap_or(0);
                format!("{av} {p0} {p1}")
            }
            "delmgr" => {
                if let Some(m) = m {
                    m.destroy();
                }
                // its thread ended with it
                drop(w(|w| w.last_thread.take()));
                self.manager = None;
                "-".into()
            }
            "pool" => "-".into(),
            "nodes" => {
                for k in 0..8 {
                    self.set_node(k, None);
                }
                "-".into()
            }
            "shutdown" => {
                mixerobj::delete_all();
                format!("{} {}", mixerobj::count(), b(mixerobj::active().is_some()))
            }
            "cleanup" => {
                pool_cleanup();
                pool_lock_destroy();
                "-".into()
            }
            "samples" => {
                dump_samples();
                format!("{}", w(|w| w.samples.len()))
            }
            "load" => {
                let id = m.and_then(|m| m.load(a[1].as_bytes(), CategoryId(u(2)), u(3)));
                w(|w| w.line = decoded_under_the_lock(&w.line));
                sample_text(id).to_string()
            }
            "play" => {
                let play = |m: SoundManagerId, id| Some(m.play(id, h(a[2]), h(a[3]), h(a[4]), a[5] == "1"));
                format!("{}", instance_text(by_id(m, sample(1), None, play).flatten()))
            }
            "playn" => {
                let k = i(1) as usize;
                let play = |m: SoundManagerId, id| Some(m.play_node(id, h(a[3]), 0.0, 1.0, a[4] == "1"));
                let n = by_id(m, sample(2), None, play).flatten();
                let id = match (m, n) {
                    (Some(m), Some(n)) => {
                        self.set_node(k, Some(n));
                        m.node_instance_id(n);
                        instance_text(m.node_instance_id(n))
                    }
                    _ => -9,
                };
                format!("{} {id}", b(n.is_some()))
            }
            "deref" => {
                self.set_node(i(1) as usize, None);
                "-".into()
            }
            "refcopy" => {
                let (k, j) = (i(1) as usize, i(2) as usize);
                if let Some(n) = self.nodes[k].filter(|_| k != j) {
                    n.reference();
                    self.set_node(j, Some(n));
                }
                "-".into()
            }
            "getref" => {
                let n = m.zip(instance(1)).and_then(|(m, id)| m.get_and_reference(id));
                if let Some(n) = n {
                    self.set_node(i(2) as usize, Some(n));
                }
                format!("{}", b(n.is_some()))
            }
            "stop" => {
                if let (Some(m), Some(id)) = (m, instance(1)) {
                    m.stop(id, a[2] == "1");
                }
                format!("{OK}")
            }
            "stopn" => {
                if let (Some(m), Some(n)) = (m, self.nodes[i(1) as usize]) {
                    m.stop_node(n, a[2] == "1");
                }
                format!("{OK}")
            }
            "get" => {
                let id = instance(1);
                let left = by_id(m, id, PlayTime::Milliseconds(0), SoundManagerId::time_left).map_or(-1, PlayTime::raw);
                let rate = by_id(m, id, 0, SoundManagerId::sample_rate).unwrap_or(0);
                let sid = by_id(m, id, None, |m, id| Some(m.sample_id(id))).flatten();
                let vol = by_id(m, id, 1.0, SoundManagerId::volume).unwrap_or(0.0);
                let pitch = by_id(m, id, 1.0, SoundManagerId::pitch).unwrap_or(0.0);
                let pan = by_id(m, id, 0.0, SoundManagerId::pan).unwrap_or(0.0);
                let playing = by_id(m, id, false, SoundManagerId::is_playing).unwrap_or(false)
                    && !m.zip(id).and_then(|(m, id)| m.find_untraced(id)).is_some_and(on_first_channel);
                // (this one took no lock for the none id)
                let looping = m.zip(id).and_then(|(m, id)| m.is_looping(id)).unwrap_or(false);
                format!(
                    "{} {} {} {} {} {} {rate} {left}",
                    b(looping),
                    b(playing),
                    bits(pan),
                    bits(pitch),
                    bits(vol),
                    sample_text(sid)
                )
            }
            "getn" => {
                let mn = m.zip(self.nodes[i(1) as usize]);
                let sid = mn.and_then(|(m, n)| m.node_sample_id(n));
                let pitch = mn.and_then(|(m, n)| m.node_pitch(n)).unwrap_or(0.0);
                let pan = mn.and_then(|(m, n)| m.node_pan(n)).unwrap_or(0.0);
                let playing = mn.is_some_and(|(m, n)| m.node_is_playing(n).unwrap_or(false) && !on_first_channel(n));
                let looping = mn.and_then(|(m, n)| m.node_is_looping(n)).unwrap_or(false);
                let id = mn.and_then(|(m, n)| m.node_instance_id(n));
                format!(
                    "{} {} {} {} {} {}",
                    instance_text(id),
                    b(looping),
                    b(playing),
                    bits(pan),
                    bits(pitch),
                    sample_text(sid)
                )
            }
            "total" => by_id(m, sample(1), PlayTime::Milliseconds(0), SoundManagerId::total_play_time)
                .map_or(-1, PlayTime::raw)
                .to_string(),
            op if op.starts_with("setn") => {
                let which: u32 = op[4..].parse().unwrap();
                // (the C++ node setters answered OK without a manager or a node)
                let r = match (m, self.nodes[i(1) as usize]) {
                    (Some(m), Some(n)) => result_code(match which {
                        0 => m.node_set_volume(n, h(a[2])),
                        1 => m.node_set_pan(n, h(a[2])),
                        2 => m.node_set_pitch(n, h(a[2])),
                        _ => m.node_set_parameters(n, h(a[2]), h(a[3]), h(a[4])),
                    }),
                    (Some(m), None) if which != 3 => {
                        // the C++ `SetVolume(node)`, `SetPan(node)`, `SetPitch(node)` took the lock before testing
                        // the node (the Rust calls take a node, so the driver takes it)
                        m.available_channels().expect("a live manager");
                        OK
                    }
                    _ => OK,
                };
                format!("{r}")
            }
            op if op.starts_with("set") && op.len() == 4 => {
                let v = h(a[2]);
                let r = status_by_id(m, instance(1), Ok(()), |m, id| match &op[3..] {
                    "0" => m.set_volume(id, v),
                    "1" => m.set_pan(id, v),
                    "2" => m.set_pitch(id, v),
                    _ => m.set_parameters(id, v, h(a[3]), h(a[4])),
                });
                format!("{r}")
            }
            "oneshot" => {
                let r = status_by_id(m, sample(1).zip(instance(2)), Ok(()), |m, (sample, id)| {
                    m.register_one_shot(sample, id);
                    Ok(())
                });
                format!("{r}")
            }
            "stopos" => {
                if let Some(m) = m {
                    m.stop_all_one_shots();
                }
                format!("{OK}")
            }
            "unload" => format!("{}", status_by_id(m, sample(1), Err(SoundError::Failed), SoundManagerId::unload)),
            "maxch" => {
                let av = m.and_then(SoundManagerId::available_channels).unwrap_or(0);
                let r = status(m, |m| m.set_max_channels(u(1)));
                format!("{r} {av}")
            }
            "pct" => format!("{}", m.and_then(|m| m.set_category_percentage(CategoryId(u(1)), h(a[2]))).unwrap_or(0)),
            "prio" => format!("{}", status(m, |m| m.set_category_priority(CategoryId(u(1)), u(2)))),
            "setpath" => {
                let k = i(1) as i32;
                if let Some(m) = m {
                    m.set_path(path(k));
                }
                let same = same_path(&m.and_then(SoundManagerId::path).flatten(), &path(k));
                let (p0, p1) = path_refs();
                format!("{p0} {p1} {}", b(same))
            }
            "master" => {
                let r = status(m, |m| m.set_master_volume(h(a[1])));
                format!("{r} {}", bits(m.and_then(SoundManagerId::master_volume).unwrap_or(0.0)))
            }
            "misc" => {
                // Each live manager owns a lock, including when no channels are available.
                let available = m.and_then(SoundManagerId::available_channels);
                let lock = available.is_some();
                let av = available.unwrap_or(0);
                // gone: the plug-in's timer delay and its mixing ahead
                t("delay".into());
                let max = m.and_then(SoundManagerId::max_channels).unwrap_or(0);
                t("mixahead".into());
                let r = status(m, |m| m.set_latency(drawn(expected, " latency")));
                format!("{r} 4 {max} 7 {av} {}", b(lock))
            }
            "rate" => format!("{}", by_id(m, instance(1), 0, SoundManagerId::sample_rate).unwrap_or(0)),
            "scav" => {
                if let Some(m) = m {
                    m.set_muted(a[1] == "1");
                }
                let script: Vec<i32> = a[2]
                    .bytes()
                    .map(|c| match c {
                        b'0' => 0,
                        b't' => -1,
                        _ => -2,
                    })
                    .collect();
                w(|w| w.wait_script = script);
                let f = w(|w| w.last_thread.clone().unwrap());
                f();
                format!("0 {}", b(m.and_then(SoundManagerId::muted).unwrap_or(false)))
            }
            "busy" => {
                w(|w| {
                    for (k, ch) in a[1].bytes().enumerate() {
                        w.busy[k] = (ch - b'0') as i32;
                    }
                });
                "-".into()
            }
            "ptime" => {
                w(|w| w.play_time = i(1) as i32);
                "-".into()
            }
            "failnext" => {
                w(|w| w.fail_next = i(1) as i32);
                "-".into()
            }
            "dump" => {
                dump_samples();
                let av = m.and_then(SoundManagerId::available_channels).unwrap_or(0);
                format!("{av} {}", w(|w| w.finds))
            }
            "loadfail" => {
                w(|w| w.load_fail = a[1] == "1");
                "-".into()
            }
            "vol" => bits(by_id(m, instance(1), 1.0, SoundManagerId::volume).unwrap_or(0.0)),
            "idn" => {
                let mn = m.zip(self.nodes[i(1) as usize]);
                let sid = mn.and_then(|(m, n)| m.node_sample_id(n));
                let id = mn.and_then(|(m, n)| m.node_instance_id(n));
                format!("{} {}", instance_text(id), sample_text(sid))
            }
            "maxmix" => {
                w(|w| w.max_channels = u(1));
                "-".into()
            }
            "left" => by_id(m, instance(1), PlayTime::Milliseconds(0), SoundManagerId::time_left)
                .map_or(-1, PlayTime::raw)
                .to_string(),
            op => panic!("unknown op {op}"),
        }
    }

    /// The number a conductor's reverb was last set to (1 when made). Only 1 is on; the replay sets 2 as well.
    fn reverb_state(&self, c: Option<ConductorId>) -> i64 {
        let state = c.filter(|c| c.fields().is_some()).and_then(|c| self.reverbs.get(&c.raw()).copied()).unwrap_or(1);
        assert_eq!(fields(c).reverb, state == 1);
        state
    }

    fn conductor(&mut self, c: Option<ConductorId>, a: &[&str], i: impl Fn(usize) -> i64, expected: &str) -> String {
        match a[0] {
            "cload" => match c.ok_or(ConductorError::Invalid).and_then(|c| c.load_score(a[1].as_bytes())) {
                Ok(id) => format!("{OK} {}", id.raw()),
                Err(e) => format!("{} -7", e.code()),
            },
            "cplay" => format!("{}", conductor_status(c, |c| c.play(ScoreId(i(1) as i32)))),
            "cqueue" => format!("{}", conductor_status(c, |c| c.queue(ScoreId(i(1) as i32)))),
            "cstop" => format!("{}", conductor_status(c, ConductorId::stop)),
            "ctrans" => {
                format!(
                    "{}",
                    conductor_status(c, |c| c
                        .transition_to(ScoreId::from_raw(i(1) as i32), embellishment(i(2) as u32)))
                )
            }
            "cunload" => format!("{}", conductor_status(c, |c| c.unload_score(ScoreId(i(1) as i32)))),
            "cstate" => {
                // (the C++ started it again for a state above 1, running or not)
                let r = conductor_status(c, |c| match i(1) {
                    state @ 0..=1 => c.set_running(state == 1),
                    _ => c.run(|t, h, f| t.initialize(h, f)).unwrap_or(Err(ConductorError::Invalid)),
                });
                r.to_string()
            }
            "cint" => format!("{}", conductor_status(c, |c| c.set_intensity(i(1) as u32, a[2] == "1"))),
            "cvol" => format!("{}", conductor_status(c, |c| c.set_volume(h(a[1])))),
            "cfolder" => {
                let k = i(1);
                let folder = match k {
                    0 => String::new(),
                    1 => "x\\".into(),
                    _ => self.music.clone(),
                };
                let r = conductor_status(c, |c| c.set_music_folder(folder.as_bytes()));
                let raw = c.and_then(ConductorId::music_folder).unwrap_or_default();
                let now = String::from_utf8(raw).unwrap();
                let shown = if k == 2 {
                    "@".to_string()
                } else if now.is_empty() {
                    "-".into()
                } else {
                    now
                };
                format!("{r} {shown}")
            }
            "creverb" => {
                let state = self.reverb_state(c);
                let r = conductor_status(c, |c| c.set_reverb(i(1) == 1));
                if let Some(c) = c.filter(|_| r == OK) {
                    self.reverbs.insert(c.raw(), i(1));
                }
                format!("{r} {state}")
            }
            "cstyle" => "0".into(),
            "cgroups" => {
                let r = conductor_status(c, |c| c.set_channel_group_count(i(1) as u32));
                format!("{r} {}", fields(c).channel_group_count)
            }
            "cscore" => {
                let Some((c, score)) = c.and_then(|c| Some((c, c.score(ScoreId(i(1) as i32))?))) else {
                    return "null".into();
                };
                let id = c.run(|t, _, _| t.score_id(&score)).flatten().map_or(-1, ScoreId::raw);
                let rep = score.repeat_count();
                let n = {
                    let k = expected.find("setrep").unwrap();
                    let e = expected[k..].find('=').unwrap() + k + 1;
                    expected[e..].split(' ').next().unwrap().parse::<u32>().unwrap()
                };
                score.set_repeat_count(n);
                let now = score.repeat_count();
                // (the game makes no secondary scores)
                format!("{id} 0 {rep} {now} 0")
            }
            // `GetScoreID(NULL)`: a score is never null here
            "cscoreid0" => {
                c.and_then(|c| c.run(|_, _, _| ()));
                "-1".into()
            }
            "cplaying" => format!("{}", c.and_then(ConductorId::playing).map_or(-1, ScoreId::raw)),
            "cget" => {
                let f = fields(c);
                format!(
                    "{} {} {} {} {}",
                    u8::from(f.running),
                    f.intensity,
                    bits(f.volume),
                    self.reverb_state(c),
                    f.channel_group_count
                )
            }
            "crender" => match w(|w| w.music_source.take()) {
                Some(mut source) => {
                    let mut frames = [0f32; 8];
                    source(&mut frames);
                    w(|w| w.music_source = Some(source));
                    bits(frames[0])
                }
                None => "none".into(),
            },
            "cfail" => {
                w(|w| {
                    w.fail_play = a[1] == "1";
                    w.fail_performance = a[2] == "1";
                    w.fail_loader = a[3] == "1";
                });
                "-".into()
            }
            "crate" => {
                w(|w| w.output_rate = i(1) as u32);
                "-".into()
            }
            op => panic!("unknown conductor op {op}"),
        }
    }
}

/// Check that decoding ran outside the lock. For comparison with the original trace, put the first
/// node allocation back before the decode and join the two critical sections.
fn decoded_under_the_lock(line: &str) -> String {
    let mut calls: Vec<&str> = line.split(' ').collect();
    let Some(find) = calls.iter().position(|call| call.starts_with("find:")) else { return line.into() };
    let Some(lock) = calls[find - 1].strip_prefix('L') else {
        assert!(!line.contains(" loadwave:"), "decoded under the lock: {line}");
        return line.into();
    };
    let freed = calls.remove(find - 1);
    let again = format!("E{lock}");
    if calls[find..].iter().any(|call| call.starts_with("loadwave:")) {
        assert!(calls[find].starts_with("loadwave:"), "{line}");
        assert_eq!(calls.remove(find + 1), again, "{line}");
        if calls[find + 1].starts_with('E') {
            // The old node pool traced a lock and unlock on each allocation.
            assert_eq!(calls[find + 2].strip_prefix('L'), calls[find + 1].strip_prefix('E'));
            calls[find..find + 3].rotate_left(1);
        }
    } else {
        calls.push(freed); // missing file
    }
    calls.join(" ")
}

/// Replays the golden text; panics at the first line that differs. Returns the number of lines.
fn replay(text: &str, music: &str) -> usize {
    let mut r = Replay { music: music.to_string(), manager: None, nodes: [None; 8], seed: 0, reverbs: BTreeMap::new() };
    let mut n = 0;
    for line in text.lines() {
        n += 1;
        if let Some(seed) = line.strip_prefix("seq ") {
            r.seed = seed.parse().unwrap();
            w(|w| {
                w.fail_play = false;
                w.fail_performance = false;
                w.fail_loader = false;
                w.fail_next = 0;
                w.output_rate = 22050;
                w.load_fail = true;
                w.play_time = 0;
                w.busy = vec![0; 64];
            });
            continue;
        }
        let k = line.find(" :").unwrap_or_else(|| panic!("line {n}: {line}"));
        let head = &line[..k];
        w(|w| w.line = format!("{head} :"));
        let result = r.run(head, line);
        let mut got = w(|w| std::mem::take(&mut w.line));
        let _ = write!(got, " = {result}");
        assert_eq!(got, line, "golden line {n} differs");
    }
    n
}

fn music_folder() -> String {
    let d = std::env::temp_dir().join(format!("ee_sound_objects_music_{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    for (f, c) in [("a.sgt", &b"AAA"[..]), ("b.sgt", b"BB"), ("c.sgt", b"C C\r\n"), ("f.sgt", b"Fail")] {
        std::fs::write(d.join(f), c).unwrap();
    }
    let mut s = d.to_str().unwrap().to_string();
    s.push(if cfg!(windows) { '\\' } else { '/' });
    s
}

#[test]
fn golden_objects_replay() {
    let music = music_folder();
    let n = replay(include_str!("golden_objects.txt"), &music);
    println!("golden_objects: {n} lines replayed");
    if let Ok(file) = std::env::var("EE_SOUND_OBJECTS_GOLDEN") {
        // a long run continues the same process state only if it starts fresh: run it alone
        let text = std::fs::read_to_string(file).unwrap();
        let n = replay(&text[include_str!("golden_objects.txt").len()..], &music);
        println!("golden_objects: {n} more lines replayed");
    }
    // The fake mixer registry is process-wide. Exercise playback after the last
    // trace so these additional loads cannot affect the recorded handle sequence.
    menu_music_playback();
    manager_handles();
    let _ = std::fs::remove_dir_all(music.trim_end_matches(['\\', '/']));
}

/// Invalid and destroyed sound manager handles, and the manager's distinct error codes.
fn manager_handles() {
    // a handle no manager ever had: reads None, status calls Invalid (`kErrorFailed`), the rest nothing
    assert_eq!(SoundManagerId::from_raw(0), None);
    let never = SoundManagerId::from_raw(usize::MAX).expect("non-zero");
    assert_eq!(never.available_channels(), None);
    assert_eq!(never.load(b"a.wav", CategoryId(0), 1), None);
    assert_eq!(never.play(sample_id(0), 1.0, 0.0, 1.0, false), None);
    assert_eq!(never.is_looping(instance_id(0)), None);
    assert_eq!(never.master_volume(), None);
    assert_eq!(never.unload(sample_id(0)), Err(SoundError::Invalid));
    assert_eq!(never.set_latency(200), Err(SoundError::Invalid));
    assert_eq!(result_code(never.set_master_volume(1.0)), 9);
    never.stop(instance_id(1), false);
    never.stop_all_one_shots();
    never.register_one_shot(sample_id(0), instance_id(1));
    never.set_muted(true);
    assert_eq!(never.muted(), None);

    let mut r = Replay { music: String::new(), manager: None, nodes: [None; 8], seed: 0, reverbs: BTreeMap::new() };
    w(|w| {
        w.fail_next = 0;
        w.busy.fill(0);
        w.max_channels = 8;
    });
    r.run("init 8 1 1000", "");
    r.run("use0", "");
    r.run("newmgr 2 8 2", "");
    let m = r.manager.expect("a manager");
    assert_eq!(m.available_channels(), Some(8));
    assert_eq!(m.is_looping(instance_id(0)), Some(false));
    // each code a caller can see stays its own variant
    assert_eq!(m.set_category_priority(CategoryId(1), 0), Ok(()));
    assert_eq!(m.set_category_priority(CategoryId(7), 0), Err(SoundError::NoCategory));
    assert_eq!(result_code(m.set_category_priority(CategoryId(7), 0)), -1);
    assert_eq!(m.set_max_channels(0), Err(SoundError::Failed));
    assert_eq!(result_code(m.set_max_channels(0)), 9);
    assert_eq!(m.set_max_channels(8), Ok(()));
    assert_eq!(m.unload(sample_id(42)), Err(SoundError::Failed));
    w(|w| w.fail_latency = 4);
    assert_eq!(m.set_latency(200), Err(SoundError::Mixer(MixerRefusal::Recorded(4))));
    assert_eq!(result_code(m.set_latency(200)), 4);
    w(|w| w.fail_latency = 0);
    assert_eq!(m.set_latency(200), Ok(()));
    // no sound path: nothing loads, nothing plays
    assert_eq!(m.load(b"a.wav", CategoryId(0), 1), None);
    assert_eq!(m.play(sample_id(77), 1.0, 0.0, 1.0, false), None);
    assert_eq!(m.get_and_reference(instance_id(77)), None);
    assert_eq!(m.sample_id(instance_id(77)), None);
    assert_eq!(m.file_duration_ms(b"file.wav"), None);
    m.set_path(Some(Arc::new(find_file)));
    // The fixture decodes 4017 frames at 22058 Hz for an eight-byte filename.
    assert_eq!(m.file_duration_ms(b"file.wav"), Some(182));
    assert_eq!(m.file_duration_ms(b"a3.wav"), None); // zero rate
    assert!(w(|w| w.samples.is_empty()));
    assert_eq!(m.available_channels(), Some(8));
    // Finish another load of the same sound while the first is looking up its file.
    m.set_path(Some(Arc::new(move |name| {
        m.set_path(Some(Arc::new(find_file)));
        assert_eq!(m.load(name.as_bytes(), CategoryId(0), 1), Some(sample_id(0)));
        find_file(name)
    })));
    assert_eq!(m.load(b"race.wav", CategoryId(0), 1), Some(sample_id(0)));
    assert_eq!(w(|w| w.samples.len()), 1);
    m.unload(sample_id(0)).unwrap();
    assert_eq!(w(|w| w.samples.len()), 1);
    m.unload(sample_id(0)).unwrap();
    assert!(w(|w| w.samples.is_empty()));

    // Teardown can also finish while a file is being looked up.
    m.set_path(Some(Arc::new(move |name| {
        m.destroy();
        find_file(name)
    })));
    assert_eq!(m.load(b"late.wav", CategoryId(0), 1), None);
    assert!(w(|w| w.samples.is_empty()));
    r.run("delmgr", "");
    // the destroyed manager's handle names nothing, and a new manager never takes it
    assert_eq!(m.available_channels(), None);
    assert_eq!(m.set_max_channels(8), Err(SoundError::Invalid));
    r.run("newmgr 2 8 2", "");
    let again = r.manager.expect("a manager");
    assert_ne!(again, m);
    assert_eq!(m.available_channels(), None);
    assert_eq!(again.available_channels(), Some(8));
    r.run("delmgr", "");
    r.run("shutdown", "");
    r.run("cleanup", "");
}

fn menu_music_playback() {
    use crate::sound::menu_music;
    let mut r = Replay { music: String::new(), manager: None, nodes: [None; 8], seed: 0, reverbs: BTreeMap::new() };
    w(|w| {
        w.fail_next = 0;
        w.busy.fill(0);
        w.max_channels = 8;
    });
    r.run("init 8 1 1000", "");
    r.run("use0", "");
    r.run("newmgr 2 8 0", "");
    let m = r.manager.expect("a manager");
    w(|w| w.line.clear());
    menu_music::select(m, b"Song.wav");
    menu_music::update(m);
    // the screens go on while the loading thread decodes the track
    assert_eq!(w(|w| (std::mem::take(&mut w.line), w.samples.len())), (String::new(), 0));
    m.load_music();
    menu_music::update(m);
    assert!(w(|w| std::mem::take(&mut w.line)).contains("playch"));
    assert_eq!(w(|w| w.samples.len()), 1);
    let finds = w(|w| w.finds);
    menu_music::select(m, b"song.wav");
    menu_music::select(m, b"");
    menu_music::update(m);
    assert_eq!(w(|w| w.finds), finds);
    menu_music::set_volume(m, 0.0);
    menu_music::update(m);
    assert!(w(|w| std::mem::take(&mut w.line)).contains("stopch"));
    assert!(w(|w| w.samples.is_empty()));
    menu_music::set_volume(m, 0.75);
    m.load_music();
    menu_music::update(m);
    assert!(w(|w| std::mem::take(&mut w.line)).contains("playch"));
    assert_eq!(w(|w| w.samples.len()), 1);
    menu_music::select(m, b"none");
    menu_music::update(m);
    assert!(w(|w| std::mem::take(&mut w.line)).contains("stopch"));
    assert!(w(|w| w.samples.is_empty()));
    // silence wanted before the track is there
    menu_music::select(m, b"Outro.wav");
    menu_music::select(m, b"none");
    m.load_music();
    assert!(w(|w| w.samples.is_empty()));
    menu_music::select(m, b"Outro.wav");
    m.load_music();
    r.run("delmgr", "");
    r.run("shutdown", "");
    r.run("cleanup", "");
    assert!(w(|w| w.samples.is_empty()));
}

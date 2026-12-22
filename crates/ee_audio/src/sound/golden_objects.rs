//! The Sound Engine objects' golden (`golden_objects.txt`): what the unmodified C++ units did, printed by the
//! driver `tests/sound/se_golden.cpp` (random sequences of the public calls of SESoundManager, its nodes, SESample,
//! SEMixer, SEConductor and SEScore over fakes at the engine's seams). Here the same lines run over the Rust objects:
//! this module defines those seams as safe fakes, executes each line's call the way the C++ forwarders make it,
//! and rebuilds the line.
//!
//! `EE_SOUND_OBJECTS_GOLDEN=<file> cargo test -p ee_audio --lib golden_objects -- --nocapture` replays a long run.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::sync::Arc;

use crate::dmusic::loader::Resolve;
use crate::dmusic::seam::{DmError, LoaderId, PerformanceId, SegmentId};
use crate::mixer::mixer::SourceFn;
use crate::sound::conductor::result_code;
use crate::sound::conductor::{ConductorFields, Score, OK};
use crate::sound::conductorobj::*;
use crate::sound::manager::result_code as sound_code;
use crate::sound::manager::{Sample, NONE};
use crate::sound::managerobj::*;
use crate::sound::mixerobj::{self, MixerId, MixerStart, MusicSource, Spim, WindowMessage};
use crate::sound::mixers;
use crate::sound::objects::*;
use crate::sound::sys::WaitAny;

// ---- the fakes' state (the driver's globals)
#[derive(Default)]
struct World {
    line: String,
    next_ts: i32,
    wait_script: Vec<i32>,
    last_thread: Option<Arc<dyn Fn() + Send + Sync + 'static>>,
    precision: u32,
    events: Vec<Option<TsEvent>>,
    threads: Vec<Option<TsThread>>,
    specs: Vec<Option<Vec<u8>>>,
    loaders: Vec<Option<Loader>>,
    segments: Vec<Option<Segment>>,
    perfs: Vec<Option<i32>>,
    // the plug-in
    samples: BTreeMap<usize, i32>,
    next_sample: i32,
    channels: u32,
    max_channels: u32,
    busy: Vec<i32>,
    fail_next: i32,
    play_time: i32,
    volume: f32,
    output_rate: u32,
    music_source: Option<(SourceFn, usize)>,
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
    path_refs: [u32; 2],
    finds: i32,
}

thread_local! {
    static W: RefCell<World> = RefCell::new(World { max_channels: 32, volume: 1.0, path_refs: [1, 1], busy: vec![0; 64], ..Default::default() });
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

/// Re-exported fakes for `sound::sys` under `cfg(test)`.
pub(crate) mod fakes {
    pub(crate) use super::{
        dm_loader_add_resolver, dm_loader_create, dm_loader_get_segment, dm_loader_release, dm_performance_create,
        dm_performance_play_segment, dm_performance_play_transition, dm_performance_release, dm_performance_render_pcm,
        dm_performance_set_groove_level, dm_performance_set_reverb, dm_performance_set_volume, dm_performance_stop,
        dm_segment_get_repeats, dm_segment_release, dm_segment_set_repeats, ee_soundcpp_file_delete,
        ee_soundcpp_find_file, ee_soundcpp_fp_check, ee_soundcpp_fp_precision53, ee_soundcpp_path_dereference,
        ee_soundcpp_path_reference, ee_soundcpp_verify, ee_util_register_shutdown, event_clear, event_free, event_new,
        event_set, event_wait, event_wait_any, first_module, general_midi_set, load_spim, module_is_valid,
        module_unload, next_module, read_plat_file, sleep, thread_free, thread_set_name, thread_spawn, Event, Section,
        Thread,
    };
}

/// ee_util's shutdown list: `mixerobj::initialize` is not part of the golden.
pub(crate) fn ee_util_register_shutdown(_function: fn(bool)) {}
/// The fakes' Thread System objects: indexes into the world's tables (1-based).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Event(usize);
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Thread(usize);

/// Trace lock lifetimes around real acquisitions. The replay records the original
/// destroy call even when another reader still owns a reference to the lock.
pub(crate) struct Section {
    id: i32,
    depth: parking_lot::ReentrantMutex<Cell<i32>>,
}

impl Default for Section {
    fn default() -> Self {
        let id = next_ts();
        t(format!("cs+{id}"));
        Self { id, depth: Default::default() }
    }
}

impl Section {
    pub(crate) fn lock(&self) -> SectionGuard<'_> {
        let depth = self.depth.lock();
        depth.set(depth.get() + 1);
        t(format!("E{}", self.id));
        SectionGuard { id: self.id, depth }
    }

    pub(crate) fn record_destroy(&self) {
        t(format!("cs-{}/{}", self.id, self.depth.lock().get()));
    }
}

pub(crate) struct SectionGuard<'a> {
    id: i32,
    depth: parking_lot::ReentrantMutexGuard<'a, Cell<i32>>,
}

impl Drop for SectionGuard<'_> {
    fn drop(&mut self) {
        self.depth.set(self.depth.get() - 1);
        t(format!("L{}", self.id));
    }
}

#[test]
fn reentrant_audio_callbacks_keep_other_threads_out_until_the_last_guard_drops() {
    let section = Section::default();
    let available_to_worker =
        || std::thread::scope(|scope| scope.spawn(|| section.depth.try_lock().is_some()).join().unwrap());
    {
        let outer = section.lock();
        {
            let nested = section.lock();
            assert_eq!(nested.depth.get(), 2);
        }
        assert_eq!(outer.depth.get(), 1);
        assert!(!available_to_worker());
    }
    assert!(available_to_worker());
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
pub(crate) fn thread_spawn(f: Box<dyn Fn() + Send + 'static>, stack: u32) -> Option<Thread> {
    let id = next_ts();
    t(format!("th+{id}/{stack}/0"));
    let f = std::sync::Mutex::new(f);
    w(|w| w.last_thread = Some(Arc::new(move || (f.lock().unwrap_or_else(|e| e.into_inner()))())));
    Some(Thread(w(|w| alloc(&mut w.threads, TsThread { id }))))
}
pub(crate) fn thread_free(th: &Thread) {
    if let Some(th) = w(|w| w.threads.get_mut(th.0 - 1).and_then(Option::take)) {
        t(format!("th-{}", th.id));
    }
}
pub(crate) fn thread_set_name(th: &Thread, name: &str) {
    let id = w(|w| w.threads[th.0 - 1].as_ref().unwrap().id);
    t(format!("name{id}={name}"));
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
pub(crate) fn ee_soundcpp_verify(_expression: &str, line: u32) {
    t(format!("VERIFY {line}"));
}
pub(crate) fn ee_soundcpp_fp_precision53() {
    t("fpp=10000".into());
    w(|w| w.precision = 0x10000);
}
pub(crate) fn ee_soundcpp_fp_check() {
    if w(|w| w.precision) != 0x10000 {
        ee_soundcpp_fp_precision53();
    }
}
/// A path is `W.path_refs[i]`'s index + 1.
pub(crate) fn ee_soundcpp_path_reference(path: usize) {
    w(|w| w.path_refs[path - 1] += 1);
}
pub(crate) fn ee_soundcpp_path_dereference(path: usize) {
    let zero = w(|w| {
        w.path_refs[path - 1] -= 1;
        w.path_refs[path - 1] == 0
    });
    if zero {
        t("path-deleted".into());
    }
}
pub(crate) fn ee_soundcpp_find_file(_path: usize, name: &str) -> usize {
    let name = name.as_bytes().to_vec();
    t(format!("find:{}", String::from_utf8_lossy(&name)));
    w(|w| w.finds += 1);
    if name.first() == Some(&b'm') {
        return 0;
    }
    w(|w| alloc(&mut w.specs, name))
}
pub(crate) fn ee_soundcpp_file_delete(f: usize) {
    if f != 0 {
        w(|w| {
            if let Some(slot) = w.specs.get_mut(f - 1) {
                *slot = None;
            }
        });
    }
}
fn is_valid() -> bool {
    t("isvalid".into());
    w(|w| w.module_valid[w.module_index as usize])
}
pub(crate) fn module_is_valid(_module: usize) -> bool {
    is_valid()
}
pub(crate) fn module_unload(_module: usize) {
    t("unload".into());
}
fn get_module(start: &mut MixerStart, first: bool) -> i32 {
    let (next, count) = w(|w| {
        if first {
            w.module_next = 0;
        }
        (w.module_next, w.module_count)
    });
    t(format!("module{next}/{count}"));
    if next as i32 >= count {
        return 3;
    }
    w(|w| {
        w.module_index = w.module_next as i32;
        w.module_next += 1;
    });
    start.module = 1;
    0
}
pub(crate) fn first_module(start: &mut MixerStart) -> i32 {
    get_module(start, true)
}
pub(crate) fn next_module(start: &mut MixerStart) -> i32 {
    get_module(start, false)
}

// ---- the mixer plug-in
fn label(s: usize) -> i32 {
    w(|w| w.samples.get(&s).copied().unwrap_or(-1))
}
fn fail() -> i32 {
    w(|w| std::mem::take(&mut w.fail_next))
}
fn new_label(s: usize) -> i32 {
    w(|w| {
        w.next_sample += 1;
        w.samples.insert(s, w.next_sample);
        w.next_sample
    })
}
fn activate_mixer() -> i32 {
    t("activate".into());
    fail()
}
fn deactivate_mixer() -> i32 {
    t("deactivate".into());
    fail()
}
fn create_channels(count: u32, _out: usize) -> i32 {
    t(format!("create{count}"));
    w(|w| w.channels = count);
    0
}
fn destroy_channels() -> i32 {
    t("destroy".into());
    w(|w| w.channels = 0);
    0
}
fn delete_wave_data(s: usize) {
    t(format!("delwave:S{}", label(s)));
    w(|w| w.samples.remove(&s));
}
fn duplicate_sample(s: usize, out: &mut usize) -> i32 {
    let copy = Sample(s).duplicate().map_or(0, |c| c.0);
    Sample(copy).store_data(Sample(s).data());
    let from = label(s);
    let n = new_label(copy);
    t(format!("dup:S{from}>S{n}"));
    *out = copy;
    0
}
fn get_channel_count() -> u32 {
    t("chcount".into());
    w(|w| w.channels)
}
fn get_cpu_usage() -> f32 {
    t("cpu".into());
    0.25
}
fn get_direct_sound_interface() -> usize {
    t("ds".into());
    0
}
fn get_highest_timer_delay() -> u32 {
    t("delay".into());
    7
}
fn get_maximum_channel_count() -> u32 {
    t("maxch".into());
    w(|w| w.max_channels)
}
fn get_sample_playback_time(s: usize, total: &mut i32, remaining: &mut i32) -> i32 {
    let l = label(s);
    let p = w(|w| w.play_time);
    *total = 1000 + l * 10 + p;
    *remaining = l * 7 + p;
    t(format!("ptime:S{l}"));
    0
}
fn get_sample_offset(s: usize) -> u32 {
    t(format!("offset:S{}", label(s)));
    3
}
fn get_volume() -> f32 {
    t("getvol".into());
    w(|w| w.volume)
}
fn initialize_mixer(window: usize) {
    t(format!("init{}", (window != 0) as i32));
}
fn is_channel_busy_playing(channel: u32) -> i32 {
    t(format!("busy{channel}"));
    if channel < 64 {
        w(|w| w.busy[channel as usize])
    } else {
        0
    }
}
fn load_wave_data(spec: &crate::sound::manager::FileSpec, s: usize) -> i32 {
    let name = w(|w| w.specs[spec.0 - 1].as_ref().unwrap().clone());
    let n = new_label(s);
    t(format!("loadwave:{}>S{n}", String::from_utf8_lossy(&name)));
    if w(|w| w.load_fail) && name[0] == b'b' {
        return 9;
    }
    let len = name.len() as u32;
    Sample(s).store_wave(WaveMeta {
        filename: &name,
        // the fake's wave: its frame count names it in the log
        data: Some(crate::mixer::SampleData::tone(0x1000 + n as u32, 1, 8000)),
        length_in_bytes: len * 1000,
        bits: 8,
        length_in_samples: len * 500 + if name[1] == b'2' { 0 } else { 17 },
        rate: if name[1] == b'3' { 0 } else { 22050 + len },
    });
    0
}
fn mix_ahead() -> i32 {
    t("mixahead".into());
    4
}
fn play_channel(channel: u32) -> i32 {
    t(format!("playch{channel}"));
    fail()
}
fn process_message(message: u32, _p1: usize, _p2: usize) -> bool {
    t(format!("msg{message}"));
    true
}
fn set_channel_sample(channel: u32, s: usize) -> i32 {
    t(format!("setch{channel}:S{}", label(s)));
    let r = fail();
    if r == 0 {
        Sample(s).store_mixer_channel(channel);
    }
    r
}
fn set_latency(ms: u32) -> i32 {
    t(format!("latency{ms}"));
    0
}
fn set_sample_looping(s: usize, looping: bool) {
    t(format!("loop:S{}={}", label(s), looping as i32));
    Sample(s).store_looping(looping);
}
fn set_sample_offset(s: usize, offset: u32) -> i32 {
    t(format!("setoff:S{}={offset}", label(s)));
    0
}
fn set_sample_pan(s: usize, v: f32) -> i32 {
    t(format!("pan:S{}={}", label(s), bits(v)));
    let r = fail();
    Sample(s).store_pan(v);
    r
}
fn set_sample_pitch(s: usize, v: f32) -> i32 {
    t(format!("pitch:S{}={}", label(s), bits(v)));
    let r = fail();
    Sample(s).store_pitch(v);
    r
}
fn set_sample_volume(s: usize, v: f32) -> i32 {
    t(format!("vol:S{}={}", label(s), bits(v)));
    let r = fail();
    Sample(s).store_volume(v);
    r
}
fn set_volume(v: f32) -> i32 {
    t(format!("mastervol={}", bits(v)));
    w(|w| w.volume = v);
    0
}
fn stop_all_channels() -> i32 {
    t("stopall".into());
    0
}
fn stop_channel(channel: u32) -> i32 {
    t(format!("stopch{channel}"));
    0
}
fn get_output_rate() -> u32 {
    t("rate".into());
    w(|w| w.output_rate)
}
fn set_music_source(source: MusicSource, context: usize) {
    t(format!("musicsrc{}", source.is_some() as i32));
    w(|w| w.music_source = source.map(|f| (f, context)));
}

pub(crate) fn load_spim(_module: usize) -> Spim {
    Spim {
        activate_mixer: Some(activate_mixer),
        create_channels: Some(create_channels),
        deactivate_mixer: Some(deactivate_mixer),
        delete_wave_data: Some(delete_wave_data),
        destroy_channels: Some(destroy_channels),
        duplicate_sample: Some(duplicate_sample),
        get_channel_count: Some(get_channel_count),
        get_cpu_usage: Some(get_cpu_usage),
        get_direct_sound_interface: Some(get_direct_sound_interface),
        get_highest_timer_delay: Some(get_highest_timer_delay),
        get_maximum_channel_count: Some(get_maximum_channel_count),
        get_sample_playback_time: Some(get_sample_playback_time),
        get_sample_offset: Some(get_sample_offset),
        get_volume: Some(get_volume),
        initialize_mixer: Some(initialize_mixer),
        is_channel_busy_playing: Some(is_channel_busy_playing),
        load_wave_data: Some(load_wave_data),
        play_channel: Some(play_channel),
        process_message: Some(process_message),
        set_channel_sample: Some(set_channel_sample),
        mix_ahead: Some(mix_ahead),
        set_latency: Some(set_latency),
        set_sample_offset: Some(set_sample_offset),
        set_sample_looping: Some(set_sample_looping),
        set_sample_pan: Some(set_sample_pan),
        set_sample_pitch: Some(set_sample_pitch),
        set_sample_volume: Some(set_sample_volume),
        set_volume: Some(set_volume),
        stop_all_channels: Some(stop_all_channels),
        stop_channel: Some(stop_channel),
        get_output_rate: Some(get_output_rate),
        set_music_source: Some(set_music_source),
    }
}

// ---- dmusic
struct Loader {
    id: i32,
    resolve: Option<Resolve>,
}
struct Segment {
    id: i32,
    repeats: u32,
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
pub(crate) fn dm_loader_create(options: i32) -> Result<LoaderId, DmError> {
    let f = w(|w| w.fail_loader);
    t(format!("dmloader{options}{}", mark(f)));
    if f {
        return Err(DmError::InvalidArgument);
    }
    let id = next_dm();
    Ok(LoaderId::of_index(w(|w| alloc(&mut w.loaders, Loader { id, resolve: None })) - 1))
}
pub(crate) fn dm_loader_release(l: Option<LoaderId>) {
    let id = l.map_or(0, |l| w(|w| w.loaders[l.index()].take().unwrap().id));
    t(format!("dmloader-{id}"));
}
pub(crate) fn dm_loader_add_resolver(l: LoaderId, resolve: Resolve) -> Result<(), DmError> {
    t("resolver".into());
    w(|w| w.loaders[l.index()].as_mut().unwrap().resolve = Some(resolve));
    Ok(())
}
pub(crate) fn dm_loader_get_segment(l: LoaderId, name: &str) -> Result<SegmentId, DmError> {
    let mut resolve = w(|w| w.loaders[l.index()].as_mut().unwrap().resolve.take().unwrap());
    let data = resolve(name);
    w(|w| w.loaders[l.index()].as_mut().unwrap().resolve = Some(resolve));
    let len = data.as_ref().map_or(99, |d| d.len());
    let mut text = data.as_ref().map_or_else(|| b"-".to_vec(), |d| d.clone());
    for b in &mut text {
        if *b == b' ' || *b == b'\r' || *b == b'\n' {
            *b = b'_';
        }
    }
    t(format!("getseg:{name}={len}:{}", String::from_utf8_lossy(&text)));
    if data.is_none() || text.first() == Some(&b'F') {
        return Err(DmError::NotFound);
    }
    let id = next_dm();
    Ok(SegmentId::of_index(w(|w| alloc(&mut w.segments, Segment { id, repeats: 0 })) - 1))
}
pub(crate) fn dm_segment_release(s: SegmentId) {
    let id = w(|w| w.segments[s.index()].take().unwrap().id);
    t(format!("seg-{id}"));
}
pub(crate) fn dm_segment_get_repeats(s: SegmentId) -> u32 {
    let (id, rep) = w(|w| {
        let seg = w.segments[s.index()].as_ref().unwrap();
        (seg.id, seg.repeats)
    });
    t(format!("getrep{id}"));
    rep
}
pub(crate) fn dm_segment_set_repeats(s: SegmentId, r: u32) {
    let id = w(|w| {
        let seg = w.segments[s.index()].as_mut().unwrap();
        seg.repeats = r;
        seg.id
    });
    t(format!("setrep{id}={r}"));
}
pub(crate) fn dm_performance_create(rate: u32) -> Result<PerformanceId, DmError> {
    let f = w(|w| w.fail_performance);
    t(format!("dmperf{rate}{}", mark(f)));
    if f {
        return Err(DmError::InvalidArgument);
    }
    let id = next_dm();
    Ok(PerformanceId::of_index(w(|w| alloc(&mut w.perfs, id)) - 1))
}
pub(crate) fn dm_performance_release(p: Option<PerformanceId>) {
    let id = p.map_or(0, |p| w(|w| w.perfs[p.index()].take().unwrap()));
    t(format!("dmperf-{id}"));
}
fn seg_id(s: Option<SegmentId>) -> i32 {
    s.map_or(0, |s| w(|w| w.segments[s.index()].as_ref().unwrap().id))
}
fn played(fail: bool) -> Result<(), DmError> {
    if fail {
        Err(DmError::FileCorrupt)
    } else {
        Ok(())
    }
}
pub(crate) fn dm_performance_play_segment(
    _p: Option<PerformanceId>,
    s: Option<SegmentId>,
    timing: i32,
) -> Result<(), DmError> {
    let f = w(|w| w.fail_play);
    t(format!("playseg{}/{timing}{}", seg_id(s), mark(f)));
    played(f)
}
pub(crate) fn dm_performance_play_transition(
    _p: Option<PerformanceId>,
    s: Option<SegmentId>,
    e: i32,
    timing: i32,
) -> Result<(), DmError> {
    let f = w(|w| w.fail_play);
    t(format!("trans{}/{e}/{timing}{}", seg_id(s), mark(f)));
    played(f)
}
pub(crate) fn dm_performance_set_volume(_p: Option<PerformanceId>, v: f32) {
    t(format!("dmvol={}", bits(v)));
}
pub(crate) fn dm_performance_set_groove_level(_p: Option<PerformanceId>, level: u8) {
    t(format!("groove={level}"));
}
pub(crate) fn dm_performance_stop(_p: Option<PerformanceId>, lookahead_ms: u32) {
    t(format!("dmstop{lookahead_ms}"));
}
pub(crate) fn dm_performance_set_reverb(
    _p: Option<PerformanceId>,
    enabled: bool,
    gain: f32,
    mix: f32,
    time: f32,
    hf: f32,
) {
    t(format!("reverb{}/{}/{}/{}/{}", enabled as i32, bits(gain), bits(mix), bits(time), bits(hf)));
}
/// The built-in general MIDI set (SEGeneralMIDI.c): four bytes here.
pub(crate) fn general_midi_set() -> &'static [u8] {
    b"RIFF"
}
pub(crate) fn dm_performance_render_pcm(_p: PerformanceId, buffer: &mut [f32]) -> Result<(), DmError> {
    // the options the conductor always asked for: float stereo (DmRender_FLOAT | DmRender_STEREO)
    t(format!("render{}/6", buffer.len()));
    buffer.fill(0.5);
    Ok(())
}

// ---- the replay
struct Replay {
    music: String,
    manager: Option<SoundManagerId>,
    nodes: [usize; 8],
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
fn code(c: Option<ConductorId>, f: impl FnOnce(ConductorId) -> Result<(), ConductorError>) -> i32 {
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
    let mut order: Vec<(i32, usize)> = w(|w| w.samples.iter().map(|(&p, &l)| (l, p)).collect());
    order.sort();
    for (l, s) in order {
        let s = Sample(s);
        let raw = s.filename().unwrap_or_default();
        let file = std::str::from_utf8(&raw).unwrap();
        t(format!(
            "S{l}[{},{:x},{},{},{},{},{},{},{},{},{}]",
            if file.is_empty() { "-" } else { file },
            s.data().map_or(0, |d| d.frames),
            bits(s.volume().unwrap_or(0.0)),
            bits(s.pan().unwrap_or(0.0)),
            bits(s.pitch().unwrap_or(0.0)),
            s.mixer_channel().unwrap_or(NONE) as i32,
            s.length_in_bytes().unwrap_or(0),
            s.length_in_samples().unwrap_or(0),
            s.bits().unwrap_or(0),
            s.rate().unwrap_or(0),
            s.is_looping().unwrap_or(false) as i32
        ));
    }
}

fn path(k: i32) -> usize {
    if k == 2 {
        0
    } else {
        k as usize + 1
    }
}

fn b(v: bool) -> i32 {
    v as i32
}

/// An id as the C++ printed it (the none id: -1).
fn id_or_none(id: Option<u32>) -> i32 {
    id.unwrap_or(NONE) as i32
}

/// A status call's code; a missing manager answers `kErrorFailed`, as the facade did.
fn status(m: Option<SoundManagerId>, f: impl FnOnce(SoundManagerId) -> Result<(), SoundError>) -> i32 {
    sound_code(m.ok_or(SoundError::Invalid).and_then(f))
}

impl Replay {
    fn set_node(&mut self, k: usize, n: usize) {
        if self.nodes[k] != 0 {
            node_dereference(self.nodes[k]);
        }
        self.nodes[k] = n;
    }

    /// Runs one line's call (its head is `head`) and returns the result text; `expected` is the driver's line.
    fn run(&mut self, head: &str, expected: &str) -> String {
        let a: Vec<&str> = head.split(' ').collect();
        let i = |k: usize| -> i64 { a[k].parse().unwrap() };
        let u = |k: usize| -> u32 { a[k].parse::<i64>().unwrap() as u32 };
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
                let mut start = MixerStart {
                    directory: 0,
                    window: if seed.is_multiple_of(5) || seed % 2 == 1 { 8 } else { 0 },
                    module: 0,
                };
                let r = mixers::result_code(mixerobj::initialize_mixers(&mut start));
                format!("{r} {}", mixerobj::count())
            }
            "use0" => format!("{}", mixers::result_code(mixerobj::use_mixer(mixer_at(0)))),
            "cfolder0" => {
                format!("{}", code(conductor_at(0), |c| c.set_music_folder(self.music.as_bytes())))
            }
            "use" => {
                let mx = mixer_at(i(1) as i32);
                let r = mixers::result_code(mixerobj::use_mixer(mx));
                format!("{r} {} {}", b(mixerobj::active() == mx), b(mixerobj::active().is_some()))
            }
            "getmixer" => {
                let (r, v) = mixerobj::get(u(1)).map_or((mixers::BEYOND_END, 2), |_| (mixers::OK, 1));
                format!("{r} {v} {}", mixerobj::count())
            }
            "mixer" => {
                let mx = mixer_at(i(1) as i32).expect("a mixer");
                let cpu = mx.cpu_usage().expect("a live mixer");
                let ds = mx.direct_sound().expect("a live mixer");
                t("getname".into());
                let v = is_valid();
                let p = mx.process_message(WindowMessage { id: 5, wparam: 0, lparam: 0 }).expect("a live mixer");
                let rate = mx.output_rate().unwrap_or(0);
                format!("{} {} FakeMixer {} {} {rate}", bits(cpu), b(ds != 0), b(v), b(p))
            }
            "newmgr" => {
                let mx = mixerobj::active();
                let mgr = SoundManagerId::create(path(i(3) as i32), mx, u(1), u(2));
                self.manager = Some(mgr);
                let (p1, p0) = w(|w| (w.path_refs[1], w.path_refs[0]));
                let av = mgr.available_channels().unwrap_or(0);
                format!("{av} {p0} {p1}")
            }
            "delmgr" => {
                if let Some(m) = m {
                    m.destroy();
                }
                self.manager = None;
                "-".into()
            }
            "pool" => "-".into(),
            "nodes" => {
                for k in 0..8 {
                    self.set_node(k, 0);
                }
                "-".into()
            }
            "shutdown" => {
                mixerobj::delete_all();
                format!("{} {}", mixerobj::count(), b(mixerobj::active().is_some()))
            }
            "cleanup" => {
                pool_cleanup();
                pool_cleanup();
                "-".into()
            }
            "samples" => {
                dump_samples();
                format!("{}", w(|w| w.samples.len()))
            }
            "load" => format!("{}", id_or_none(m.and_then(|m| m.load(a[1].as_bytes(), u(2), u(3))))),
            "play" => format!("{}", id_or_none(m.and_then(|m| m.play(u(1), h(a[2]), h(a[3]), h(a[4]), a[5] == "1")))),
            "playn" => {
                let k = i(1) as usize;
                let n = m.and_then(|m| m.play_node(u(2), h(a[3]), 0.0, 1.0, a[4] == "1"));
                let id = match (m, n) {
                    (Some(m), Some(n)) => {
                        self.set_node(k, n.0);
                        m.node_instance_id(n);
                        id_or_none(m.node_instance_id(n))
                    }
                    _ => -9,
                };
                format!("{} {id}", b(n.is_some()))
            }
            "deref" => {
                self.set_node(i(1) as usize, 0);
                "-".into()
            }
            "refcopy" => {
                let (k, j) = (i(1) as usize, i(2) as usize);
                if self.nodes[k] != 0 && k != j {
                    node_reference(self.nodes[k]);
                    let n = self.nodes[k];
                    self.set_node(j, n);
                }
                "-".into()
            }
            "getref" => {
                let n = m.and_then(|m| m.get_and_reference(u(1)));
                if let Some(n) = n {
                    self.set_node(i(2) as usize, n.0);
                }
                format!("{}", b(n.is_some()))
            }
            "stop" => {
                if let Some(m) = m {
                    m.stop(u(1), a[2] == "1");
                }
                format!("{OK}")
            }
            "stopn" => {
                if let (Some(m), Some(n)) = (m, Node::from_raw(self.nodes[i(1) as usize])) {
                    m.stop_node(n, a[2] == "1");
                }
                format!("{OK}")
            }
            "get" => {
                let id = u(1);
                let left = m.and_then(|m| m.time_left(id)).unwrap_or(-1);
                let rate = m.and_then(|m| m.sample_rate(id)).unwrap_or(0);
                let sid = m.and_then(|m| m.sample_id(id));
                let vol = m.and_then(|m| m.volume(id)).unwrap_or(0.0);
                let pitch = m.and_then(|m| m.pitch(id)).unwrap_or(0.0);
                let pan = m.and_then(|m| m.pan(id)).unwrap_or(0.0);
                let playing = m.and_then(|m| m.is_playing(id)).unwrap_or(false);
                let looping = m.and_then(|m| m.is_looping(id)).unwrap_or(false);
                format!(
                    "{} {} {} {} {} {} {rate} {left}",
                    b(looping),
                    b(playing),
                    bits(pan),
                    bits(pitch),
                    bits(vol),
                    id_or_none(sid)
                )
            }
            "getn" => {
                let mn = m.zip(Node::from_raw(self.nodes[i(1) as usize]));
                let sid = mn.and_then(|(m, n)| m.node_sample_id(n));
                let pitch = mn.and_then(|(m, n)| m.node_pitch(n)).unwrap_or(0.0);
                let pan = mn.and_then(|(m, n)| m.node_pan(n)).unwrap_or(0.0);
                let playing = mn.and_then(|(m, n)| m.node_is_playing(n)).unwrap_or(false);
                let looping = mn.and_then(|(m, n)| m.node_is_looping(n)).unwrap_or(false);
                let id = mn.and_then(|(m, n)| m.node_instance_id(n));
                format!(
                    "{} {} {} {} {} {}",
                    id_or_none(id),
                    b(looping),
                    b(playing),
                    bits(pan),
                    bits(pitch),
                    id_or_none(sid)
                )
            }
            "total" => format!("{}", m.and_then(|m| m.total_play_time(u(1))).unwrap_or(-1)),
            op if op.starts_with("setn") => {
                let which: u32 = op[4..].parse().unwrap();
                // (the C++ node setters answered OK without a manager or a node)
                let r = match (m, Node::from_raw(self.nodes[i(1) as usize])) {
                    (Some(m), Some(n)) => sound_code(match which {
                        0 => m.node_set_volume(n, h(a[2])),
                        1 => m.node_set_pan(n, h(a[2])),
                        2 => m.node_set_pitch(n, h(a[2])),
                        _ => m.node_set_parameters(n, h(a[2]), h(a[3]), h(a[4])),
                    }),
                    (Some(m), None) if which != 3 => {
                        // the C++ `SetVolume(node)`, `SetPan(node)`, `SetPitch(node)` took the lock before testing
                        // the node (the Rust calls take a node, so the driver takes it)
                        m.node_locked(|| ()).expect("a live manager");
                        OK
                    }
                    _ => OK,
                };
                format!("{r}")
            }
            op if op.starts_with("set") && op.len() == 4 => {
                let id = u(1);
                let v = h(a[2]);
                let r = status(m, |m| match &op[3..] {
                    "0" => m.set_volume(id, v),
                    "1" => m.set_pan(id, v),
                    "2" => m.set_pitch(id, v),
                    _ => m.set_parameters(id, v, h(a[3]), h(a[4])),
                });
                format!("{r}")
            }
            "oneshot" => {
                let r = status(m, |m| {
                    m.register_one_shot(u(1), u(2));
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
            "unload" => format!("{}", status(m, |m| m.unload(u(1)))),
            "maxch" => {
                let av = m.and_then(SoundManagerId::available_channels).unwrap_or(0);
                let r = status(m, |m| m.set_max_channels(u(1)));
                format!("{r} {av}")
            }
            "pct" => format!("{}", m.and_then(|m| m.set_category_percentage(u(1), h(a[2]))).unwrap_or(0)),
            "prio" => format!("{}", status(m, |m| m.set_category_priority(u(1), u(2)))),
            "setpath" => {
                let k = i(1) as i32;
                if let Some(m) = m {
                    m.set_path(path(k));
                }
                let same = m.and_then(SoundManagerId::path).unwrap_or(0) == path(k);
                let (p0, p1) = w(|w| (w.path_refs[0], w.path_refs[1]));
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
                let delay = m.and_then(SoundManagerId::highest_timer_delay).unwrap_or(0);
                let max = m.and_then(SoundManagerId::max_channels).unwrap_or(0);
                let ahead = status(m, SoundManagerId::mix_ahead);
                let r = status(m, |m| m.set_latency(drawn(expected, " latency")));
                format!("{r} {ahead} {max} {delay} {av} {}", b(lock))
            }
            "rate" => format!("{}", m.and_then(|m| m.sample_rate(u(1))).unwrap_or(0)),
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
            "vol" => bits(m.and_then(|m| m.volume(u(1))).unwrap_or(0.0)),
            "idn" => {
                let mn = m.zip(Node::from_raw(self.nodes[i(1) as usize]));
                let sid = mn.and_then(|(m, n)| m.node_sample_id(n));
                let id = mn.and_then(|(m, n)| m.node_instance_id(n));
                format!("{} {}", id_or_none(id), id_or_none(sid))
            }
            "maxmix" => {
                w(|w| w.max_channels = u(1));
                "-".into()
            }
            "left" => format!("{}", m.and_then(|m| m.time_left(u(1))).unwrap_or(-1)),
            op => panic!("unknown op {op}"),
        }
    }

    fn conductor(&mut self, c: Option<ConductorId>, a: &[&str], i: impl Fn(usize) -> i64, expected: &str) -> String {
        match a[0] {
            "cload" => match c.ok_or(ConductorError::Invalid).and_then(|c| c.load_score(a[1].as_bytes())) {
                Ok(id) => format!("{OK} {id}"),
                Err(e) => format!("{} -7", e.code()),
            },
            "cplay" => format!("{}", code(c, |c| c.play(i(1) as i32))),
            "cqueue" => format!("{}", code(c, |c| c.queue(i(1) as i32))),
            "cstop" => format!("{}", code(c, ConductorId::stop)),
            "ctrans" => format!("{}", code(c, |c| c.transition_to(i(1) as i32, i(2) as u32))),
            "cunload" => format!("{}", code(c, |c| c.unload_score(i(1) as i32))),
            "cstate" => format!("{}", code(c, |c| c.set_state(i(1) as u32))),
            "cint" => format!("{}", code(c, |c| c.set_intensity(i(1) as u32, a[2] == "1"))),
            "cvol" => format!("{}", code(c, |c| c.set_volume(h(a[1])))),
            "cfolder" => {
                let k = i(1);
                let folder = match k {
                    0 => String::new(),
                    1 => "x\\".into(),
                    _ => self.music.clone(),
                };
                let r = code(c, |c| c.set_music_folder(folder.as_bytes()));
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
                let state = fields(c).reverb_state;
                let r = code(c, |c| c.set_reverb(i(1) as u32));
                format!("{r} {state}")
            }
            "cstyle" => "0".into(),
            "cgroups" => {
                let r = code(c, |c| c.set_channel_group_count(i(1) as u32));
                format!("{r} {}", fields(c).channel_group_count)
            }
            "cscore" => {
                let Some((c, score)) = c.and_then(|c| Some((c, c.score(i(1) as i32)?))) else {
                    return "null".into();
                };
                let id = c.score_id(score).unwrap_or(-1);
                let rep = score.repeat_count().unwrap_or(0);
                let n = {
                    let k = expected.find("setrep").unwrap();
                    let e = expected[k..].find('=').unwrap() + k + 1;
                    expected[e..].split(' ').next().unwrap().parse::<u32>().unwrap()
                };
                score.set_repeat_count(n);
                let now = score.repeat_count().unwrap_or(0);
                let secondary = score.is_secondary().unwrap_or(false);
                format!("{id} {} {rep} {now} 0", b(secondary))
            }
            // `GetScoreID(NULL)`: score handles start at 1, so `Score(0)` is never the table's
            "cscoreid0" => format!("{}", c.and_then(|c| c.score_id(Score(0))).unwrap_or(-1)),
            "cplaying" => format!("{}", c.and_then(ConductorId::playing).unwrap_or(-1)),
            "cget" => {
                let f = fields(c);
                format!("{} {} {} {} {}", f.state, f.intensity, bits(f.volume), f.reverb_state, f.channel_group_count)
            }
            "crender" => match w(|w| w.music_source) {
                Some((f, ctx)) => {
                    let mut frames = [0f32; 8];
                    f(ctx, &mut frames);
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

/// Replays the golden text; panics at the first line that differs. Returns the number of lines.
fn replay(text: &str, music: &str) -> usize {
    let mut r = Replay { music: music.to_string(), manager: None, nodes: [0; 8], seed: 0 };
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
    assert_eq!(never.load(b"a.wav", 0, 1), None);
    assert_eq!(never.play(0, 1.0, 0.0, 1.0, false), None);
    assert_eq!(never.is_looping(NONE), None);
    assert_eq!(never.master_volume(), None);
    assert_eq!(never.unload(0), Err(SoundError::Invalid));
    assert_eq!(never.set_latency(200), Err(SoundError::Invalid));
    assert_eq!(sound_code(never.set_master_volume(1.0)), 9);
    never.stop(1, false);
    never.stop_all_one_shots();
    never.register_one_shot(0, 1);
    never.set_muted(true);
    assert_eq!(never.muted(), None);

    let mut r = Replay { music: String::new(), manager: None, nodes: [0; 8], seed: 0 };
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
    assert_eq!(m.is_looping(NONE), Some(false));
    // each code a caller can see stays its own variant
    assert_eq!(m.set_category_priority(1, 0), Ok(()));
    assert_eq!(m.set_category_priority(7, 0), Err(SoundError::NoCategory));
    assert_eq!(sound_code(m.set_category_priority(7, 0)), -1);
    assert_eq!(m.set_max_channels(0), Err(SoundError::Failed));
    assert_eq!(sound_code(m.set_max_channels(0)), 9);
    assert_eq!(m.set_max_channels(8), Ok(()));
    assert_eq!(m.unload(42), Err(SoundError::Failed));
    assert_eq!(m.mix_ahead(), Err(SoundError::Mixer(4)));
    assert_eq!(sound_code(m.mix_ahead()), 4);
    assert_eq!(m.set_latency(200), Ok(()));
    // no sound path: nothing loads, nothing plays
    assert_eq!(m.load(b"a.wav", 0, 1), None);
    assert_eq!(m.play(77, 1.0, 0.0, 1.0, false), None);
    assert_eq!(m.get_and_reference(NONE), None);
    assert_eq!(m.sample_id(77), None);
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
    let mut r = Replay { music: String::new(), manager: None, nodes: [0; 8], seed: 0 };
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
    menu_music::update(m);
    assert!(w(|w| std::mem::take(&mut w.line)).contains("playch"));
    assert_eq!(w(|w| w.samples.len()), 1);
    menu_music::select(m, b"none");
    menu_music::update(m);
    assert!(w(|w| std::mem::take(&mut w.line)).contains("stopch"));
    assert!(w(|w| w.samples.is_empty()));
    menu_music::select(m, b"Outro.wav");
    r.run("delmgr", "");
    r.run("shutdown", "");
    r.run("cleanup", "");
    assert!(w(|w| w.samples.is_empty()));
}

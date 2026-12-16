//! What the Sound Engine's objects reach outside the crate: the Thread System (`ee_base::ts`'s sections, events
//! and threads), the music engine (`crate::dmusic::seam`), the mixer plug-in (`crate::mixer::ffi`), the platform layer, and `ee_base` fs/error/util.
//! Under `cfg(test)`, the Sound Engine objects' golden replay (`golden_objects.rs`) provides fakes.

/// `DmResult_SUCCESS`, `DmLoader_DOWNLOAD`, `DmTiming_MEASURE`, `DmRender_FLOAT | DmRender_STEREO`.
pub(crate) const DM_SUCCESS: i32 = 0;
pub(crate) const DM_LOADER_DOWNLOAD: i32 = 1;
pub(crate) const DM_TIMING_MEASURE: i32 = 4;
pub(crate) const DM_RENDER_FLOAT_STEREO: i32 = 2 | 4;

/// `kTSWaitInfinite`.
pub(crate) const WAIT_INFINITE: u32 = 0xffff_ffff;

#[cfg(not(test))]
pub use ee_base::fs::spec::read_plat_file;

#[cfg(not(test))]
pub use ee_base::plat_core::time::sleep;

#[cfg(not(test))]
#[allow(non_snake_case)]
pub fn PlatGetLastError() -> u32 {
    ee_base::plat_sys::thread::last_error()
}

/// The Thread System's objects as the sound objects hold them: std-backed sections, events and threads.
#[cfg(not(test))]
mod threads {
    use super::WaitAny;
    use ee_base::ts::{self, MessageThread, ReentrantMutex, SCHEDULER};
    use std::sync::Arc;

    /// A `TSCriticalSection`.
    pub(crate) type Section = Arc<ReentrantMutex>;
    /// A `TSEvent`.
    pub(crate) type Event = Arc<ts::Event>;
    /// A `TSThread` (registered with the scheduler).
    pub(crate) type Thread = Arc<MessageThread>;

    pub(crate) fn section_new() -> Section {
        Arc::new(ReentrantMutex::new())
    }
    /// `DestroyCriticalSection`: the section goes with its last holder.
    pub(crate) fn section_free(_section: &Section) {}
    pub(crate) fn locked<R>(section: &Section, f: impl FnOnce() -> R) -> R {
        let _guard = section.lock();
        f()
    }
    pub(crate) fn event_new(manual: bool) -> Event {
        Arc::new(ts::Event::new(manual))
    }
    /// `DestroyEvent`: the event goes with its last holder.
    pub(crate) fn event_free(_event: &Event) {}
    pub(crate) fn event_set(event: &Event) {
        event.set();
    }
    pub(crate) fn event_clear(event: &Event) {
        event.reset();
    }
    /// Whether it was set before `timeout` ms passed.
    pub(crate) fn event_wait(event: &Event, timeout: u32) -> bool {
        event.wait_timeout(timeout)
    }
    pub(crate) fn event_wait_any(events: &[&Event], timeout: u32) -> WaitAny {
        let refs: Vec<&ts::Event> = events.iter().map(|e| &***e).collect();
        ts::Event::wait_any(&refs, timeout).map_or(WaitAny::TimedOut, WaitAny::Set)
    }
    /// A scheduler thread running `f` (`stack` bytes, 0 for the default); None when it could not start.
    pub(crate) fn thread_spawn(f: Box<dyn Fn() + Send + 'static>, stack: u32) -> Option<Thread> {
        SCHEDULER.spawn(stack, f).ok()
    }
    /// `DestroyThread`: unregistered from the scheduler (the thread runs on).
    pub(crate) fn thread_free(thread: &Thread) {
        let _ = SCHEDULER.unregister(Arc::as_ptr(thread));
    }
    pub(crate) fn thread_set_name(thread: &Thread, name: &str) {
        thread.set_name(name);
    }
}
#[cfg(not(test))]
pub(crate) use threads::*;

/// What a wait on several events ended with (`TSEvent::WaitAny`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum WaitAny {
    /// The index of the (first) event that was set.
    Set(usize),
    TimedOut,
    /// Only the golden's scripted waits fail: a std wait cannot.
    #[cfg_attr(not(test), allow(dead_code))]
    Failed,
}

#[cfg(not(test))]
pub(crate) fn ee_util_register_shutdown(function: fn(bool)) {
    ee_base::util::system::register_shutdown(function);
}

#[cfg(not(test))]
pub use crate::dmusic::seam::{
    dm_loader_add_resolver, dm_loader_create, dm_loader_get_segment, dm_loader_release, dm_performance_create,
    dm_performance_play_segment, dm_performance_play_transition, dm_performance_release, dm_performance_render_pcm,
    dm_performance_set_groove_level, dm_performance_set_reverb, dm_performance_set_volume, dm_performance_stop,
    dm_segment_get_repeats, dm_segment_release, dm_segment_set_repeats, general_midi_set,
};

#[cfg(not(test))]
pub fn load_spim(_module: usize) -> crate::sound::mixerobj::Spim {
    crate::mixer::ffi::real_spim()
}

#[cfg(not(test))]
pub fn module_is_valid(_module: usize) -> bool {
    crate::mixer::ffi::plugin_is_valid()
}

#[cfg(not(test))]
pub fn module_unload(_module: usize) {}

#[cfg(not(test))]
pub fn first_module(start: &mut crate::sound::mixerobj::MixerStart) -> i32 {
    start.module = crate::mixer::plugin::MODULE;
    0
}

#[cfg(not(test))]
pub fn next_module(start: &mut crate::sound::mixerobj::MixerStart) -> i32 {
    start.module = 0;
    crate::mixer::plugin::NO_MORE_FILES
}

/// `ESVerify(__FILE__, line, expression)` (Sound Engine.cpp's file name, as the trampoline reported it).
#[cfg(not(test))]
pub fn ee_soundcpp_verify(expression: &str, line: u32) {
    ee_base::error::verify("C:\\EEX\\Low-Level Engine\\Sound Engine\\Sound Engine.cpp", line, expression);
}

/// `UMSetFloatingPointPrecision(kFPPrecision53)`.
#[cfg(not(test))]
pub fn ee_soundcpp_fp_precision53() {
    ee_base::util::fp::set_precision(0x10000);
}

/// The scavenger loop's checks: 53-bit precision and round-to-nearest, set again when they differ.
#[cfg(not(test))]
pub fn ee_soundcpp_fp_check() {
    ee_base::util::fp::check();
}

#[cfg(test)]
pub(crate) use crate::sound::golden_objects::fakes::{
    dm_loader_add_resolver, dm_loader_create, dm_loader_get_segment, dm_loader_release, dm_performance_create,
    dm_performance_play_segment, dm_performance_play_transition, dm_performance_release, dm_performance_render_pcm,
    dm_performance_set_groove_level, dm_performance_set_reverb, dm_performance_set_volume, dm_performance_stop,
    dm_segment_get_repeats, dm_segment_release, dm_segment_set_repeats, ee_soundcpp_file_delete, ee_soundcpp_find_file,
    ee_soundcpp_fp_check, ee_soundcpp_fp_precision53, ee_soundcpp_path_dereference, ee_soundcpp_path_reference,
    ee_soundcpp_verify, ee_util_register_shutdown, event_clear, event_free, event_new, event_set, event_wait,
    event_wait_any, first_module, general_midi_set, load_spim, locked, module_is_valid, module_unload, next_module,
    read_plat_file, section_free, section_new, sleep, thread_free, thread_set_name, thread_spawn, Event,
    PlatGetLastError, Section, Thread,
};

/// Calls `ee_soundcpp_verify` when `ok` is false (`ESVERIFY_AT(expression, line)`).
pub(crate) fn verify(ok: bool, expression: &'static [u8], line: u32) {
    if !ok {
        let s = std::str::from_utf8(expression.strip_suffix(b"\0").unwrap_or(expression)).unwrap_or("");
        ee_soundcpp_verify(s, line);
    }
}

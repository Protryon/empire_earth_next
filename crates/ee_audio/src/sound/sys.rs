//! What the Sound Engine's objects reach outside the crate: the Thread System (`ee_base::ts`, behind integer
//! handles), the music engine (`crate::dmusic::seam`), the mixer plug-in (`crate::mixer::ffi`), the platform layer, and `ee_base` fs/error/util.
//! Under `cfg(test)`, the Sound Engine objects' golden replay (`golden_objects.rs`) provides fakes.

/// `DmResult_SUCCESS`, `DmLoader_DOWNLOAD`, `DmTiming_MEASURE`, `DmRender_FLOAT | DmRender_STEREO`.
pub(crate) const DM_SUCCESS: i32 = 0;
pub(crate) const DM_LOADER_DOWNLOAD: i32 = 1;
pub(crate) const DM_TIMING_MEASURE: i32 = 4;
pub(crate) const DM_RENDER_FLOAT_STEREO: i32 = 2 | 4;

/// `kTSWaitInfinite`, `kTSWaitTimeout`, `kTSWaitFailed` (`PLAT_WAIT_*`).
pub(crate) const WAIT_INFINITE: u32 = 0xffff_ffff;
pub(crate) const WAIT_TIMEOUT: i32 = -1;
pub(crate) const WAIT_FAILED: i32 = -2;

#[cfg(not(test))]
pub use ee_base::fs::spec::read_plat_file;

#[cfg(not(test))]
pub use ee_base::plat_core::time::PlatSleep;

#[cfg(not(test))]
#[allow(non_snake_case)]
pub fn PlatGetLastError() -> u32 {
    ee_base::plat_sys::thread::last_error()
}

#[cfg(not(test))]
mod handles {
    use ee_base::ts::{Event, HandleTable, MessageThread, ReentrantMutex, SCHEDULER};
    use std::sync::Arc;

    static SECTIONS: HandleTable<ReentrantMutex> = HandleTable::new();
    static EVENTS: HandleTable<Event> = HandleTable::new();
    static THREADS: HandleTable<MessageThread> = HandleTable::new();

    pub(crate) fn ts_section_new() -> usize {
        SECTIONS.insert(Arc::new(ReentrantMutex::new()))
    }
    pub(crate) fn ts_section_free(section: usize) {
        SECTIONS.remove(section);
    }
    pub(crate) fn ts_section_enter(section: usize) {
        if let Some(s) = SECTIONS.get(section) {
            s.enter();
        }
    }
    pub(crate) fn ts_section_leave(section: usize) {
        if let Some(s) = SECTIONS.get(section) {
            s.leave();
        }
    }
    pub(crate) fn ts_event_new(out: &mut usize, manual: bool) -> i32 {
        *out = EVENTS.insert(Arc::new(Event::new(manual)));
        0
    }
    pub(crate) fn ts_event_free(event: usize) {
        EVENTS.remove(event);
    }
    pub(crate) fn ts_event_set(event: usize) -> i32 {
        if let Some(e) = EVENTS.get(event) {
            e.set();
        }
        0
    }
    pub(crate) fn ts_event_clear(event: usize) -> i32 {
        if let Some(e) = EVENTS.get(event) {
            e.reset();
        }
        0
    }
    /// 0 when it was set, 0x11 on time-out, -2 for an unknown handle.
    pub(crate) fn ts_event_wait(event: usize, timeout: u32) -> i32 {
        match EVENTS.get(event) {
            Some(e) if e.wait_timeout(timeout) => 0,
            Some(_) => 0x11,
            None => -2,
        }
    }
    /// The index of the event that was set, -1 on time-out, -2 for an unknown handle.
    pub(crate) fn ts_event_wait_any(events: &[usize], timeout: u32) -> i32 {
        let Some(events) = EVENTS.get_all(events) else { return -2 };
        let refs: Vec<&Event> = events.iter().map(|e| &**e).collect();
        Event::wait_any(&refs, timeout).map_or(-1, |i| i as i32)
    }
    pub(crate) fn ts_thread_spawn(
        out: &mut usize,
        f: Box<dyn Fn() + Send + 'static>,
        stack: u32,
        _suspended: bool,
    ) -> i32 {
        match SCHEDULER.spawn(stack, f) {
            Ok(thread) => {
                *out = THREADS.insert(thread);
                0
            }
            Err(_) => {
                *out = 0;
                1
            }
        }
    }
    pub(crate) fn ts_thread_free(thread: usize) -> i32 {
        match THREADS.remove(thread) {
            Some(t) => SCHEDULER.unregister(Arc::as_ptr(&t)).map_or(3, |()| 0),
            None => 0,
        }
    }
    pub(crate) fn ts_thread_set_name(thread: usize, name: &str) {
        if let Some(t) = THREADS.get(thread) {
            t.set_name(name);
        }
    }
}
#[cfg(not(test))]
pub(crate) use handles::*;

#[cfg(not(test))]
pub(crate) fn ee_util_register_shutdown(function: fn(bool)) -> i32 {
    ee_base::util::register_shutdown_fn(function)
}

#[cfg(not(test))]
pub use crate::dmusic::seam::{
    dm_loader_add_resolver, dm_loader_create, dm_loader_get_segment, dm_loader_release, dm_performance_create,
    dm_performance_play_segment, dm_performance_play_transition, dm_performance_release, dm_performance_render_pcm,
    dm_performance_set_groove_level, dm_performance_set_reverb, dm_performance_set_volume, dm_performance_stop,
    dm_segment_get_repeats, dm_segment_release, dm_segment_set_repeats, general_midi_set,
};

#[cfg(not(test))]
pub fn load_spim(_module: usize) -> crate::sound::mixerobj::EeSoundSpim {
    crate::mixer::ffi::real_spim()
}

#[cfg(not(test))]
pub fn module_is_valid(_module: usize) -> bool {
    crate::mixer::ffi::plugin_is_valid()
}

#[cfg(not(test))]
pub fn module_unload(_module: usize) {}

#[cfg(not(test))]
pub fn first_module(start: &mut crate::sound::mixerobj::EeSoundMixerStart) -> i32 {
    start.module = crate::mixer::plugin::MODULE;
    0
}

#[cfg(not(test))]
pub fn next_module(start: &mut crate::sound::mixerobj::EeSoundMixerStart) -> i32 {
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
    ee_base::util::ee_util_fp_set_precision(0x10000);
}

/// The scavenger loop's checks: 53-bit precision and round-to-nearest, set again when they differ.
#[cfg(not(test))]
pub fn ee_soundcpp_fp_check() {
    ee_base::util::ee_util_fp_check();
}

#[cfg(test)]
pub(crate) use crate::sound::golden_objects::fakes::{
    dm_loader_add_resolver, dm_loader_create, dm_loader_get_segment, dm_loader_release, dm_performance_create,
    dm_performance_play_segment, dm_performance_play_transition, dm_performance_release, dm_performance_render_pcm,
    dm_performance_set_groove_level, dm_performance_set_reverb, dm_performance_set_volume, dm_performance_stop,
    dm_segment_get_repeats, dm_segment_release, dm_segment_set_repeats, ee_soundcpp_file_delete, ee_soundcpp_find_file,
    ee_soundcpp_fp_check, ee_soundcpp_fp_precision53, ee_soundcpp_path_dereference, ee_soundcpp_path_reference,
    ee_soundcpp_verify, ee_util_register_shutdown, first_module, general_midi_set, load_spim, module_is_valid,
    module_unload, next_module, read_plat_file, ts_event_clear, ts_event_free, ts_event_new, ts_event_set,
    ts_event_wait, ts_event_wait_any, ts_section_enter, ts_section_free, ts_section_leave, ts_section_new,
    ts_thread_free, ts_thread_set_name, ts_thread_spawn, PlatGetLastError, PlatSleep,
};

/// Calls `ee_soundcpp_verify` when `ok` is false (`ESVERIFY_AT(expression, line)`).
pub(crate) fn verify(ok: bool, expression: &'static [u8], line: u32) {
    if !ok {
        let s = std::str::from_utf8(expression.strip_suffix(b"\0").unwrap_or(expression)).unwrap_or("");
        ee_soundcpp_verify(s, line);
    }
}

/// The section's `Enter` ... `Leave` around `f` (a TSCriticalSection held as the C++ held it).
pub(crate) fn locked<R>(section: usize, f: impl FnOnce() -> R) -> R {
    ts_section_enter(section);
    let r = f();
    ts_section_leave(section);
    r
}

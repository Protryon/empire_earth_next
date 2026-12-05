//! What the Sound Engine's objects reach outside the crate: the Thread System (ee_ts), the music engine
//! (`crate::dmusic::seam`), the mixer plug-in (`crate::mixer::ffi`), the platform layer, and `ee_base` fs/error/util.
//! Under `cfg(test)`, the Sound Engine objects' golden replay (`golden_objects.rs`) provides fakes.

#[cfg(not(test))]
use std::ffi::{c_char, c_long};
use std::ffi::{c_int, c_ulong, c_void};

/// `unsigned long (*)(void*)`: a thread's procedure.
pub type EeSoundThreadFunction = Option<unsafe extern "C" fn(*mut c_void) -> c_ulong>;

/// `DmResult_SUCCESS`, `DmLoader_DOWNLOAD`, `DmTiming_MEASURE`, `DmRender_FLOAT | DmRender_STEREO`.
pub(crate) const DM_SUCCESS: c_int = 0;
pub(crate) const DM_LOADER_DOWNLOAD: c_int = 1;
pub(crate) const DM_TIMING_MEASURE: c_int = 4;
pub(crate) const DM_RENDER_FLOAT_STEREO: c_int = 2 | 4;

/// `kTSWaitInfinite`, `kTSWaitTimeout`, `kTSWaitFailed` (`PLAT_WAIT_*`).
pub(crate) const WAIT_INFINITE: u32 = 0xffff_ffff;
pub(crate) const WAIT_TIMEOUT: i32 = -1;
pub(crate) const WAIT_FAILED: i32 = -2;

#[cfg(not(test))]
pub use ee_base::fs::path_obj::{
    delete_found_file as ee_soundcpp_file_delete, path_dereference as ee_soundcpp_path_dereference,
    path_find_file as ee_soundcpp_find_file, path_reference as ee_soundcpp_path_reference,
};

#[cfg(not(test))]
pub use ee_base::fs::spec::read_plat_file;

#[cfg(not(test))]
pub use ee_base::plat_core::time::PlatSleep;

#[cfg(not(test))]
#[allow(non_snake_case)]
pub fn PlatGetLastError() -> u32 {
    unsafe { ee_base::plat_sys::thread::imp::PlatGetLastError() }
}

#[cfg(not(test))]
pub(crate) fn ee_ts_section_new() -> *mut c_void {
    ee_base::ts::ee_ts_section_new().cast()
}
#[cfg(not(test))]
pub(crate) unsafe fn ee_ts_section_free(section: *mut c_void) {
    unsafe { ee_base::ts::ee_ts_section_free(section.cast()) }
}
#[cfg(not(test))]
pub(crate) unsafe fn ee_ts_section_enter(section: *const c_void) {
    unsafe { ee_base::ts::ee_ts_section_enter(section.cast()) }
}
#[cfg(not(test))]
pub(crate) unsafe fn ee_ts_section_leave(section: *const c_void) {
    unsafe { ee_base::ts::ee_ts_section_leave(section.cast()) }
}
#[cfg(not(test))]
pub(crate) unsafe fn ee_ts_event_new(out: *mut *mut c_void, manual: bool) -> c_long {
    unsafe { ee_base::ts::ee_ts_event_new(out.cast(), manual) }
}
#[cfg(not(test))]
pub(crate) unsafe fn ee_ts_event_free(event: *mut c_void) {
    unsafe { ee_base::ts::ee_ts_event_free(event.cast()) }
}
#[cfg(not(test))]
pub(crate) unsafe fn ee_ts_event_set(event: *const c_void) -> c_long {
    unsafe { ee_base::ts::ee_ts_event_set(event.cast()) }
}
#[cfg(not(test))]
pub(crate) unsafe fn ee_ts_event_clear(event: *const c_void) -> c_long {
    unsafe { ee_base::ts::ee_ts_event_clear(event.cast()) }
}
#[cfg(not(test))]
pub(crate) unsafe fn ee_ts_event_wait(event: *const c_void, timeout: u32) -> c_long {
    unsafe { ee_base::ts::ee_ts_event_wait(event.cast(), timeout) }
}
#[cfg(not(test))]
pub(crate) unsafe fn ee_ts_event_wait_any(events: *const *const c_void, count: u32, timeout: u32) -> i32 {
    unsafe { ee_base::ts::ee_ts_event_wait_any(events.cast(), count, timeout) }
}
#[cfg(not(test))]
pub(crate) unsafe fn ee_ts_thread_new(
    out: *mut *mut c_void,
    function: EeSoundThreadFunction,
    parameter: *mut c_void,
    stack: u32,
    suspended: bool,
) -> c_long {
    unsafe { ee_base::ts::ee_ts_thread_new(out.cast(), function, parameter, stack, suspended) }
}
#[cfg(not(test))]
pub(crate) unsafe fn ee_ts_thread_free(thread: *mut c_void) -> c_long {
    unsafe { ee_base::ts::ee_ts_thread_free(thread.cast()) }
}
#[cfg(not(test))]
pub(crate) unsafe fn ee_ts_thread_set_name(thread: *const c_void, name: *const c_char) {
    unsafe { ee_base::ts::ee_ts_thread_set_name(thread.cast(), name) }
}

#[cfg(not(test))]
pub use ee_base::util::ee_util_register_shutdown;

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
    ee_soundcpp_verify, ee_ts_event_clear, ee_ts_event_free, ee_ts_event_new, ee_ts_event_set, ee_ts_event_wait,
    ee_ts_event_wait_any, ee_ts_section_enter, ee_ts_section_free, ee_ts_section_leave, ee_ts_section_new,
    ee_ts_thread_free, ee_ts_thread_new, ee_ts_thread_set_name, ee_util_register_shutdown, first_module,
    general_midi_set, load_spim, module_is_valid, module_unload, next_module, read_plat_file, PlatGetLastError,
    PlatSleep,
};

/// Calls `ee_soundcpp_verify` when `ok` is false (`ESVERIFY_AT(expression, line)`).
pub(crate) fn verify(ok: bool, expression: &'static [u8], line: u32) {
    if !ok {
        let s = std::str::from_utf8(expression.strip_suffix(b"\0").unwrap_or(expression)).unwrap_or("");
        ee_soundcpp_verify(s, line);
    }
}

/// The section's `Enter` ... `Leave` around `f` (a TSCriticalSection held as the C++ held it).
pub(crate) fn locked<R>(section: *mut c_void, f: impl FnOnce() -> R) -> R {
    unsafe { ee_ts_section_enter(section.cast()) };
    let r = f();
    unsafe { ee_ts_section_leave(section.cast()) };
    r
}

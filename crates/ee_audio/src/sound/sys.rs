//! What the sound engine's objects reach outside the crate: the Thread System (`ee_base::ts`'s events and threads),
//! the music engine (`crate::dmusic::seam`), the mixer (`crate::mixer`), the platform layer, and `ee_base`'s files,
//! errors and utilities. Under `cfg(test)` the objects' golden replay (`golden_objects.rs`) provides fakes that trace.

pub(crate) use crate::dmusic::seam::TIMING_MEASURE as DM_TIMING_MEASURE;

/// `kTSWaitInfinite`.
pub(crate) const WAIT_INFINITE: u32 = 0xffff_ffff;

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

/// The scheduler owns the sound events and threads.
#[cfg(not(test))]
mod threads {
    use super::WaitAny;
    use ee_base::ts::{self, MessageThread, SCHEDULER};
    use std::sync::Arc;

    /// A `TSEvent`.
    pub(crate) type Event = Arc<ts::Event>;
    /// A `TSThread` (registered with the scheduler).
    pub(crate) type Thread = Arc<MessageThread>;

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
        let _ = SCHEDULER.unregister(thread);
    }
    pub(crate) fn thread_set_name(thread: &Thread, name: &str) {
        thread.set_name(name);
    }
}

#[cfg(not(test))]
mod platform {
    use std::sync::Arc;

    use crate::mixer::device::Output;
    use crate::mixer::{MixerPlugin, OutputMixer, OutputSettings};
    use crate::sound::manager::FileSpec;
    use crate::sound::mixers::ModuleStep;

    pub(crate) use crate::dmusic::seam::{general_midi_set, Loader, Performance, ScoreSegment as Segment};
    pub(crate) use ee_base::fs::spec::read_plat_file;
    pub(crate) use ee_base::plat_core::time::sleep;

    /// The lock of a manager or a conductor. The tests' one traces.
    pub(crate) use parking_lot::Mutex as Lock;

    /// The bytes of a file the sound path found.
    pub(crate) fn read_file(file: &FileSpec) -> Option<Vec<u8>> {
        ee_base::fs::spec::read_spec_bytes(file.as_file().as_spec()).map(|(_name, bytes)| bytes)
    }

    pub(crate) fn ee_util_register_shutdown(function: fn(bool)) {
        ee_base::util::system::register_shutdown(function);
    }

    /// The game's one mixer. The headless simulation's mixes on the game's clock, so its sounds end at the same game
    /// time in every run.
    pub(crate) fn load_plugin(settings: &Arc<OutputSettings>) -> Arc<dyn MixerPlugin> {
        let headless = ee_base::plat_core::sim::SIM_MODE.get() != 0;
        let output = if headless { Output::GameClock } else { Output::Device };
        Arc::new(OutputMixer::new(Arc::clone(settings), output, crate::sound::managerobj::unheard()))
    }

    /// The walk over the sound plug-ins: the one built in.
    pub(crate) fn first_module() -> ModuleStep {
        ModuleStep::Found
    }
    pub(crate) fn next_module() -> ModuleStep {
        ModuleStep::End
    }

    /// `ESVerify(__FILE__, line, expression)` (Sound Engine.cpp's file name, as the original reported it).
    pub(crate) fn ee_soundcpp_verify(expression: &str, line: u32) {
        ee_base::error::verify("C:\\EEX\\Low-Level Engine\\Sound Engine\\Sound Engine.cpp", line, expression);
    }

    /// `UMSetFloatingPointPrecision(kFPPrecision53)`.
    pub(crate) fn ee_soundcpp_fp_precision53() {
        ee_base::util::fp::set_precision(0x10000);
    }

    /// The scavenger loop's checks: 53-bit precision and round-to-nearest, set again when they differ.
    pub(crate) fn ee_soundcpp_fp_check() {
        ee_base::util::fp::check();
    }
}

#[cfg(not(test))]
pub(crate) use {platform::*, threads::*};

#[cfg(test)]
pub(crate) use crate::sound::golden_objects::fakes::*;

/// Reports `expression` when `ok` is false (`ESVERIFY_AT(expression, line)`).
pub(crate) fn verify(ok: bool, expression: &str, line: u32) {
    if !ok {
        ee_soundcpp_verify(expression, line);
    }
}

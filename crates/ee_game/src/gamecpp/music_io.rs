//! The music manager's thread and members (`EEMusicManager`): the events, the thread and the wait are `ee_base`'s
//! Thread System, the members a record from `mRandom` on ([`EeGamecppMusicMembers`]), and the decisions live in
//! `ee_audio::sound::music` via a direct [`ee_audio::sound::music::Host`] implementation.
#![allow(clippy::not_unsafe_ptr_arg_deref, clippy::missing_safety_doc)]

use std::ffi::{c_long, c_ulong, c_void};
use std::ptr::{addr_of, addr_of_mut, read_volatile, write_volatile};

use ee_audio::sound::conductor::Score;
use ee_audio::sound::conductorobj;
use ee_audio::sound::music::{self, Host, Song};
use ee_base::random::EeURandom;
use ee_base::ts::{self, EeTsEvent, EeTsThread, EE_TS_OK, EE_TS_WAIT_INFINITE};

use super::P;

/// `EEMusicManager`'s members (ee/EEMusicManager.h, no vtable), in order: the manager's address is the record's.
#[repr(C)]
#[allow(non_snake_case)]
pub struct EeGamecppMusicMembers {
    pub mRandom: EeURandom,
    pub mConductor: *mut c_void,
    pub mThread: *mut EeTsThread,
    /// mThreadCreated, mThreadDone, mExit, mPause, mSetIntensity, mStart, mStop
    pub mEvents: [*mut EeTsEvent; 7],
    pub mMusic: *mut c_void,
    pub mScoreID: c_long,
    pub mState: c_long,
    pub mIntensityDelay: c_ulong,
    pub mIntensity: c_ulong,
    /// volatile (Update re-reads it)
    pub mTimeToNextSong: c_ulong,
    pub mRequestedIntensity: c_ulong,
}

const CREATED: usize = 0;
const DONE: usize = 1;
/// the thread's five wake-ups, in WaitAny's order: exit, pause, intensity, start, stop
const EXIT: usize = 2;
const STOP: usize = 6;
const WAKE_UPS: usize = 5;

/// `kFPPrecision53`.
const PRECISION_53: c_ulong = 0x10000;

fn members(m: *mut c_void) -> *mut EeGamecppMusicMembers {
    m as *mut EeGamecppMusicMembers
}

fn conductor(manager: *mut c_void) -> usize {
    // SAFETY: the manager's members
    unsafe { (*members(manager)).mConductor as usize }
}

fn verify(ok: bool, line: c_ulong, expression: &'static [u8]) {
    if !ok {
        let s = std::str::from_utf8(expression).unwrap_or("");
        ee_base::error::verify("C:\\EEX\\Empire Earth\\Empire Earth\\EEMusicManager.cpp", line as u32, s);
    }
}

/// The asserted expressions of the events' creation, by event (the constructor's lines 124..130).
const EVENT_EXPRESSIONS: [&[u8]; 7] = [
    b"TSScheduler::CreateEvent(this->mThreadCreated, false) == keseOK",
    b"TSScheduler::CreateEvent(this->mThreadDone, false) == keseOK",
    b"TSScheduler::CreateEvent(this->mExit, false) == keseOK",
    b"TSScheduler::CreateEvent(this->mPause, false) == keseOK",
    b"TSScheduler::CreateEvent(this->mSetIntensity, false) == keseOK",
    b"TSScheduler::CreateEvent(this->mStart, false) == keseOK",
    b"TSScheduler::CreateEvent(this->mStop, false) == keseOK",
];

struct MusicHost {
    manager: *mut c_void,
}

impl MusicHost {
    fn m(&self) -> *mut EeGamecppMusicMembers {
        members(self.manager)
    }
    fn cond(&self) -> usize {
        conductor(self.manager)
    }
}

impl Host for MusicHost {
    fn music(&self) -> Option<Song> {
        let p = unsafe { (*self.m()).mMusic as usize };
        (p != 0).then_some(Song(p))
    }
    fn set_music(&mut self, s: Option<Song>) {
        unsafe { (*self.m()).mMusic = s.map_or(std::ptr::null_mut(), |s| s.0 as *mut c_void) };
    }
    fn score_id(&self) -> i32 {
        unsafe { (*self.m()).mScoreID as i32 }
    }
    fn set_score_id(&mut self, id: i32) {
        unsafe { (*self.m()).mScoreID = id as c_long };
    }
    fn state(&self) -> i32 {
        unsafe { (*self.m()).mState as i32 }
    }
    fn set_state(&mut self, s: i32) {
        unsafe { (*self.m()).mState = s as c_long };
    }
    fn intensity_delay(&self) -> u32 {
        unsafe { (*self.m()).mIntensityDelay as u32 }
    }
    fn set_intensity_delay(&mut self, d: u32) {
        unsafe { (*self.m()).mIntensityDelay = d as c_ulong };
    }
    fn intensity(&self) -> u32 {
        unsafe { (*self.m()).mIntensity as u32 }
    }
    fn set_intensity(&mut self, i: u32) {
        unsafe { (*self.m()).mIntensity = i as c_ulong };
    }
    fn time_to_next_song(&self) -> u32 {
        unsafe { read_volatile(addr_of!((*self.m()).mTimeToNextSong)) as u32 }
    }
    fn set_time_to_next_song(&mut self, t: u32) {
        unsafe { write_volatile(addr_of_mut!((*self.m()).mTimeToNextSong), t as c_ulong) };
    }
    fn requested_intensity(&self) -> u32 {
        unsafe { (*self.m()).mRequestedIntensity as u32 }
    }
    fn set_requested_intensity(&mut self, i: u32) {
        unsafe { (*self.m()).mRequestedIntensity = i as c_ulong };
    }
    fn random(&mut self) -> f32 {
        unsafe { ee_base::random::ee_urandom_generate(addr_of_mut!((*self.m()).mRandom)) }
    }
    fn request_stop(&mut self) {
        unsafe { ee_musiccpp_request_stop(self.manager) };
    }
    fn last_error(&mut self) {
        let _ = ee_base::plat_sys::thread::last_error();
    }
    fn current_epoch(&mut self) -> Option<i32> {
        let player = crate::gamecpp::gameops_direct::world_current_player(0, &[], &[]) as usize;
        let tree = if player != 0 { crate::tech_tree::objects::player_tree(player) } else { 0 };
        if tree == 0 {
            return None;
        }
        Some(unsafe { (*crate::tech_tree::objects::tree_fields(tree)).mCurrentEpoch as i32 })
    }
    fn music_volume(&self) -> f32 {
        let settings = super::global_objects::prefs() + super::global_objects::PREFS_SETTINGS;
        unsafe { (*(settings as *const crate::app::settings::EeAppSettingsFields)).mMusicVolume }
    }
    fn sleep(&mut self, ms: u32) {
        ee_base::plat_core::time::PlatSleep(ms);
    }
    fn random_song(&mut self, epoch: i32) -> Option<Song> {
        let p = crate::preload_media::ee_musiccpp_random_song(epoch) as usize;
        (p != 0).then_some(Song(p))
    }
    fn song_load(&mut self, s: Song) {
        unsafe { crate::preload_media::ee_preload_music_load_score(s.0 as *mut c_void) };
    }
    fn song_score_id(&self, s: Song) -> i32 {
        unsafe { (*(s.0 as *const crate::preload_media::EeGameMusicObject)).mScoreID as i32 }
    }
    fn song_unload(&mut self, s: Song) -> i32 {
        unsafe { crate::preload_media::ee_preload_music_unload_score(s.0 as *mut c_void) as i32 }
    }
    fn song_reverb(&self, s: Song) -> [f32; 4] {
        let f = unsafe {
            &*((s.0 as P + ee_sim::world::layout::layout().music_fields as usize)
                as *const ee_data::tables::EeDataMusicFields)
        };
        [f.mReverbGain, f.mReverbHighFreqRTRatio, f.mReverbMix, f.mReverbTime]
    }
    fn volume(&self) -> f32 {
        conductorobj::ee_sound_conductor_fields(self.cond()).volume
    }
    fn set_volume(&mut self, v: f32) {
        conductorobj::ee_sound_conductor_set_volume(self.cond(), v);
    }
    fn stop(&mut self) {
        conductorobj::ee_sound_conductor_stop(self.cond());
    }
    fn score(&mut self, id: i32) -> Option<Score> {
        let s = conductorobj::ee_sound_conductor_score(self.cond(), id);
        (s != 0).then_some(Score(s))
    }
    fn set_repeat_count(&mut self, s: Score, count: u32) {
        ee_audio::sound::objects::ee_sound_score_set_repeat_count(s.0, count);
    }
    fn conductor_set_intensity(&mut self, intensity: u32, immediate: bool) {
        conductorobj::ee_sound_conductor_set_intensity(self.cond(), intensity, immediate);
    }
    fn set_reverb_style(&mut self, reverb: [f32; 4]) {
        conductorobj::ee_sound_conductor_set_reverb_style(self.cond(), reverb[0], reverb[1], reverb[2], reverb[3]);
    }
    fn play(&mut self, id: i32) {
        conductorobj::ee_sound_conductor_play(self.cond(), id);
    }
    fn transition_to(&mut self, id: i32, command: u32, _flags: u32) {
        conductorobj::ee_sound_conductor_transition_to(self.cond(), id, command);
    }
    fn global_set_intensity(&mut self, intensity: u32, immediate: bool) {
        let mixer = unsafe { *core::ptr::addr_of!(super::globals::gConductor) as usize };
        let c = ee_audio::sound::mixerobj::ee_sound_mixer_conductor(mixer);
        conductorobj::ee_sound_conductor_set_intensity(c, intensity, immediate);
    }
}

/// `SetIntensity`'s rule (the caller sets the event after it).
#[cfg(not(test))]
pub(crate) fn request_intensity(manager: *mut c_void, intensity: u32) {
    music::request_intensity(&mut MusicHost { manager }, intensity);
}

/// The constructor: no song, intensity 0, ten minutes to the next song, the generator seeded with the time, the
/// seven events, the music thread started at `priority` and waited for, then the conductor's intensity.
#[no_mangle]
pub unsafe extern "C" fn ee_gamecpp_music_init(manager: *mut c_void, priority: c_long) {
    let m = members(manager);
    // SAFETY: the manager's members; the thread starts after they are set and reads them as the C++'s did
    unsafe {
        (*m).mMusic = std::ptr::null_mut();
        (*m).mScoreID = 0;
        (*m).mIntensityDelay = 0;
        (*m).mIntensity = 0;
        (*m).mRequestedIntensity = 0;
        (*m).mState = 0;
        write_volatile(addr_of_mut!((*m).mTimeToNextSong), 600000);
        (*m).mRandom = EeURandom {
            seed: ee_base::time::ee_time_get(),
            multiplier: 0x343fd,
            modulus: 0x8000_0000,
            increment: 0x269ec3,
        };
        for (k, expression) in EVENT_EXPRESSIONS.iter().enumerate() {
            let r = ts::ee_ts_event_new(addr_of_mut!((*m).mEvents[k]), false);
            verify(r == EE_TS_OK, 124 + k as c_ulong, expression);
        }
        let r = ts::ee_ts_thread_new(addr_of_mut!((*m).mThread), Some(ee_gamecpp_music_main), manager, 0, false);
        verify(
            r == EE_TS_OK,
            133,
            b"TSScheduler::CreateThread(this->mThread, EEMusicManager::MusicManagerMain, (void*)this) == keseOK",
        );
        let r = ts::ee_ts_thread_set_priority((*m).mThread, priority as i32);
        verify(r == EE_TS_OK, 134, b"this->mThread->SetPriority(inThreadPriority) == keseOK");
        ts::ee_ts_event_wait((*m).mEvents[CREATED], EE_TS_WAIT_INFINITE);
        ts::ee_ts_thread_set_name((*m).mThread, c"MusicManager".as_ptr());
        conductorobj::ee_sound_conductor_set_intensity(conductor(manager), (*m).mIntensity as u32, true);
    }
}

/// The destructor: the thread told to exit and waited for, the events and the thread freed.
#[no_mangle]
pub unsafe extern "C" fn ee_gamecpp_music_destroy(manager: *mut c_void) {
    let m = members(manager);
    // SAFETY: the manager's members
    unsafe {
        ts::ee_ts_event_set((*m).mEvents[EXIT]);
        ts::ee_ts_event_wait((*m).mEvents[DONE], EE_TS_WAIT_INFINITE);
        for e in (*m).mEvents {
            ts::ee_ts_event_free(e);
        }
        ts::ee_ts_thread_free((*m).mThread);
    }
}

/// `MusicManagerMain`: the music thread. It waits for exit, pause, intensity, start or stop (or the time to the
/// next song) and hands each wake-up to the Rust step (`ee_audio::sound::music::step`) until it says to exit.
#[no_mangle]
pub unsafe extern "C" fn ee_gamecpp_music_main(manager: *mut c_void) -> c_ulong {
    let m = members(manager);
    let mut last = ee_base::time::ee_time_get();
    // SAFETY: the manager's members (its events live until the destructor has waited for this thread)
    unsafe {
        ts::ee_ts_event_set((*m).mEvents[CREATED]);
        let events: [*const EeTsEvent; WAKE_UPS] = std::array::from_fn(|k| (*m).mEvents[EXIT + k] as *const EeTsEvent);
        ee_base::util::fp::ee_util_fp_set_precision(PRECISION_53);
        loop {
            if ee_base::util::fp::ee_util_fp_precision() != PRECISION_53 {
                ee_base::util::fp::ee_util_fp_set_precision(PRECISION_53);
            }
            if ee_base::util::fp::ee_util_fp_rounding() != 0 {
                ee_base::util::fp::ee_util_fp_set_rounding(0);
            }
            let timeout = read_volatile(addr_of!((*m).mTimeToNextSong));
            let result = ts::ee_ts_event_wait_any(events.as_ptr(), WAKE_UPS as u32, timeout as u32);
            let now = ee_base::time::ee_time_get();
            let elapsed = now.wrapping_sub(last);
            last = now;
            if music::step(&mut MusicHost { manager }, result, elapsed) {
                break;
            }
        }
        ts::ee_ts_event_set((*m).mEvents[DONE]);
    }
    0
}

/// `Start()`: `mStart->Set()`.
#[cfg(not(test))]
pub(crate) fn request_start(manager: *mut c_void) {
    // SAFETY: the live manager's events
    unsafe { ts::ee_ts_event_set((*members(manager)).mEvents[STOP - 1]) };
}

/// `Stop()`: `mStop->Set()`.
pub unsafe fn ee_musiccpp_request_stop(manager: *mut c_void) {
    // SAFETY: the manager's events
    unsafe { ts::ee_ts_event_set((*members(manager)).mEvents[STOP]) };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_members_are_the_classes_order() {
        use std::mem::offset_of;
        let pointer = std::mem::size_of::<*mut c_void>();
        assert_eq!(offset_of!(EeGamecppMusicMembers, mConductor), 16);
        assert_eq!(offset_of!(EeGamecppMusicMembers, mThread), 16 + pointer);
        assert_eq!(offset_of!(EeGamecppMusicMembers, mMusic), 16 + 9 * pointer);
        assert_eq!(offset_of!(EeGamecppMusicMembers, mScoreID), 16 + 10 * pointer);
        assert_eq!(EVENT_EXPRESSIONS[EXIT], b"TSScheduler::CreateEvent(this->mExit, false) == keseOK");
        assert_eq!(EXIT + WAKE_UPS, 7);
    }
}

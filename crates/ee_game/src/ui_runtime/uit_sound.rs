//! The UI thread's sound calls and controls' toolkit members answered in Rust (LLE/UI round 12): `EEUserInterface.cpp`'s one-statement shims over
//! `gSoundManager` (the Rust sound manager itself: `SESoundManager` is a view of it) and the sound objects' sample
//! ids (`EESoundObject::Get(id)->GetSampleID()`). The logic over [`Cpp`](crate::ui_host::game_cpp::Cpp) is unchanged.

use ee_sim::game_ids::EESoundID;

use crate::gamecpp::gameops_direct::sound_object_get;
use ee_audio::sound::managerobj::current as manager;

/// `gSoundManager->Play(EESoundObject::Get(id)->GetSampleID(), 1.0f, 0.0f, 1.0f, false, NULL)`.
pub(crate) fn mf_play_sound(sound: EESoundID) {
    let object = sound_object_get(sound as u32);
    let sample = crate::preload_media::sound_sample_id(object);
    if let (Some(m), Some(sample)) = (manager(), sample) {
        m.play(sample, 1.0, 0.0, 1.0, false);
    }
}

pub(crate) fn pt_sound() {
    mf_play_sound(EESoundID::kSoundButton1)
}
pub(crate) fn ug_stop_one_shots() {
    if let Some(m) = manager() {
        m.stop_all_one_shots();
    }
}
pub(crate) fn master_volume() -> f32 {
    manager().and_then(|m| m.master_volume()).unwrap_or(0.0)
}
pub(crate) fn ui_set_master_volume(volume: f32) {
    if let Some(m) = manager() {
        let _ = m.set_master_volume(volume);
    }
}
/// `gSoundManager->SetMasterVolume(gMasterVolume)` (the preferences' sound volume).
pub(crate) fn mf_master_volume() {
    ui_set_master_volume(crate::gamecpp::records::with_settings(|s| s.mSoundVolume))
}

//! The UI thread's sound calls and controls' toolkit members answered in Rust (LLE/UI round 12): `EEUserInterface.cpp`'s one-statement shims over
//! `gSoundManager` (the Rust sound manager itself: `SESoundManager` is a view of it) and the sound objects' sample
//! ids (`EESoundObject::Get(id)->GetSampleID()`). The logic over [`Cpp`](crate::ui_host::game_cpp::Cpp) is unchanged.

use ee_sim::game_ids::EESoundID;

use crate::gamecpp::gameops_direct::sound_object_get;
use crate::gamecpp::globals::sound_manager as manager;

/// `gSoundManager->Play(EESoundObject::Get(id)->GetSampleID(), 1.0f, 0.0f, 1.0f, false, NULL)`.
fn play_object(id: u32) {
    let object = sound_object_get(0, &[id as i64], &[]) as usize;
    // SAFETY: a live sound object's member (the world layout's offset)
    let sample = crate::preload_media::sound_sample_id(object);
    if let Some(m) = manager() {
        m.play(sample, 1.0, 0.0, 1.0, false);
    }
}

pub(crate) fn mf_play_sound(sound: i64) {
    play_object(sound as u32)
}
/// The improvement button's sound `which` (0 `kSoundButton2`, 1 `kSoundButton1`).
pub(crate) fn up_sound(which: u32) {
    play_object(if which == 0 { EESoundID::kSoundButton2 } else { EESoundID::kSoundButton1 } as u32)
}
pub(crate) fn pt_sound() {
    play_object(EESoundID::kSoundButton1 as u32)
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

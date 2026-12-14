//! Sound, sound-manager, and graphic-effect helpers for the unit hosts (sim round 2).
//!
//! `ee_sim`'s unit hosts answer `EESoundObject`, `SESoundManager`, `SESMInstanceNode`, and `EEGraphicEffect`
//! operations through these exports instead of calling back into C++.

use ee_sim::units::audio::Command;

use ee_audio::sound::managerobj::{
    ee_sound_manager_node_instance_id, ee_sound_manager_node_is_looping, ee_sound_manager_node_sample_id,
    ee_sound_manager_node_set_parameters, ee_sound_manager_play, ee_sound_manager_play_node,
    ee_sound_manager_stop_node,
};
use ee_audio::sound::objects::{ee_sound_node_dereference, ee_sound_node_reference};

use crate::preload_media::{
    effect_load, effect_unload, media_load_inner, play_sound, sound_load_media, sound_obj, sound_unload_media,
};

fn sound_manager() -> usize {
    super::globals::get!(gSoundManager) as usize
}

/// Synchronous audio output. Hold the owner during manager calls, without
/// retaining a table lock. Ignore a command if the catalog was replaced.
pub fn ee_units_snd_play(command: Command<'_>) {
    match command {
        Command::OneShot(handle, [volume, pan, pitch]) => {
            play_sound(handle, volume, pan, pitch);
        }
        Command::Sample { handle, row, sample, params: [volume, pan, pitch], looping, node } => {
            let Some(owner) = sound_obj(handle) else { return };
            if !std::ptr::eq(row, owner.record.as_ref()) {
                return;
            }
            if let Some(out) = node {
                *out = ee_sound_manager_play_node(sound_manager(), sample, volume, pan, pitch, looping);
            } else {
                ee_sound_manager_play(sound_manager(), sample, volume, pan, pitch, looping);
            }
        }
        Command::Retain(n) => {
            ee_sound_node_reference(n);
        }
        Command::Release(n) => {
            ee_sound_node_dereference(n);
        }
        Command::Stop(n) => {
            ee_sound_manager_stop_node(sound_manager(), n, false);
        }
        Command::StopUnlessLooping(n) => {
            let m = sound_manager();
            let looping = ee_sound_manager_node_is_looping(m, n);
            ee_sound_manager_stop_node(m, n, !looping);
        }
        Command::Looping(n, out) => *out = ee_sound_manager_node_is_looping(sound_manager(), n),
        Command::Instance(n, out) => *out = ee_sound_manager_node_instance_id(sound_manager(), n),
        Command::SampleId(n, out) => *out = ee_sound_manager_node_sample_id(sound_manager(), n),
        Command::Parameters(n, [v, p, t]) => {
            ee_sound_manager_node_set_parameters(sound_manager(), n, v, p, t);
        }
    }
}

/// Loading a typed sample can fail. Unloading a graphic effect does not
/// release the owning template's reference.
pub fn ee_units_media_load(request: ee_sim::units::upgrade_media::MediaRequest) -> i32 {
    use ee_sim::units::upgrade_media::MediaRequest;
    match request {
        MediaRequest::Object(handle, load) => media_load_inner(handle as usize, load),
        MediaRequest::Sound(sound, true) => sound_load_media(sound.raw()),
        MediaRequest::Sound(sound, false) => sound_unload_media(sound.raw()),
        MediaRequest::Button(button, load) => super::db_media::button_media(button, load),
        MediaRequest::Effect(handle, load) => {
            if load {
                effect_load(handle as usize, false);
            } else {
                effect_unload(handle as usize);
            }
            0
        }
        MediaRequest::ReleaseEffect(effect) => {
            super::release_counted(effect.raw());
            0
        }
    }
}

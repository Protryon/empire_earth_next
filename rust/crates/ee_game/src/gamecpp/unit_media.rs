//! Sound, sound-manager, and graphic-effect helpers for the unit hosts (sim round 2).
//!
//! `ee_sim`'s unit hosts answer `EESoundObject`, `SESoundManager`, `SESMInstanceNode`, and `EEGraphicEffect`
//! operations through these exports instead of calling back into C++.

use std::ffi::c_void;
use std::os::raw::{c_long, c_ulong};

use ee_audio::sound::managerobj::{
    ee_sound_manager_node_instance_id, ee_sound_manager_node_is_looping, ee_sound_manager_node_sample_id,
    ee_sound_manager_node_set_parameters, ee_sound_manager_play, ee_sound_manager_play_node,
    ee_sound_manager_stop_node, EeSoundManager,
};
use ee_audio::sound::objects::{ee_sound_node_dereference, ee_sound_node_reference, EeSoundNode};

use crate::preload_media::{
    ee_media_load, ee_preload_effect_load, ee_preload_effect_unload, ee_preload_play_sound,
    ee_preload_sound_load_media, ee_preload_sound_unload_media, EeGameSound,
};

fn sound_manager() -> *mut EeSoundManager {
    // SAFETY: global sound manager pointer (null before startup / after teardown)
    unsafe { super::globals::gSoundManager.cast::<EeSoundManager>() }
}

/// `EESoundObject::Get(index)`.
#[no_mangle]
pub extern "C" fn ee_units_snd_get(index: c_ulong) -> *mut c_void {
    // SAFETY: ee_db_sounds table filled by preload_media
    unsafe {
        let tbl = std::ptr::addr_of!(ee_data::db_tables::ee_db_sounds);
        let idx = index as usize;
        if idx < (*tbl).mSize {
            *(*tbl).mData.add(idx)
        } else {
            std::ptr::null_mut()
        }
    }
}

/// `EESoundObject::LoadMedia` (`load`) / `UnloadMedia` (`!load`).
///
/// # Safety
/// `sound` is a live `EESoundObject*`.
#[no_mangle]
pub unsafe extern "C" fn ee_units_snd_media(sound: *mut c_void, load: bool) -> c_long {
    // SAFETY: the caller's contract
    unsafe {
        if load {
            ee_preload_sound_load_media(sound)
        } else {
            ee_preload_sound_unload_media(sound)
        }
    }
}

/// `EESoundObject::Play(vol, pan, pitch)`.
///
/// # Safety
/// `sound` is a live `EESoundObject*`.
#[no_mangle]
pub unsafe extern "C" fn ee_units_snd_play(sound: *mut c_void, vol: f32, pan: f32, pitch: f32) -> c_long {
    // SAFETY: the caller's contract
    unsafe { ee_preload_play_sound(sound, vol, pan, pitch) }
}

/// `EESoundObject::mVolume`.
///
/// # Safety
/// `sound` is a live `EESoundObject*`.
#[no_mangle]
pub unsafe extern "C" fn ee_units_snd_volume(sound: *const c_void) -> f32 {
    // SAFETY: EESoundObject is a view of EeGameSound
    unsafe { (*(sound as *const EeGameSound)).fields.mVolume }
}

/// `gSoundManager->Play(sound->mSampleID, vol, pan, pitch, looping, NULL)`.
/// If `use_sound_vol` is true, `vol` is replaced by `sound->mVolume`.
/// If `use_sound_looping` is true, `looping` is `sound->mLooping`, else `false`.
///
/// # Safety
/// `sound` is a live `EESoundObject*`.
#[no_mangle]
pub unsafe extern "C" fn ee_units_snd_play_sample(
    sound: *const c_void,
    vol: f32,
    pan: f32,
    pitch: f32,
    use_sound_vol: bool,
    use_sound_looping: bool,
) {
    // SAFETY: live sound and sound manager
    unsafe {
        let s = &*(sound as *const EeGameSound);
        let v = if use_sound_vol { s.fields.mVolume } else { vol };
        let l = use_sound_looping && s.fields.mLooping;
        ee_sound_manager_play(sound_manager(), s.members.mSampleID as u32, v, pan, pitch, l);
    }
}

/// `gSoundManager->PlayAndReturnReferencedNode(sound->mSampleID, vol, pan, pitch, sound->mLooping, name)`.
///
/// # Safety
/// `sound` is a live `EESoundObject*`.
#[no_mangle]
pub unsafe extern "C" fn ee_units_snd_play_node(sound: *const c_void, vol: f32, pan: f32, pitch: f32) -> *mut c_void {
    // SAFETY: live sound and sound manager
    unsafe {
        let s = &*(sound as *const EeGameSound);
        ee_sound_manager_play_node(sound_manager(), s.members.mSampleID as u32, vol, pan, pitch, s.fields.mLooping)
            .cast()
    }
}

/// `SESMInstanceNode` / `gSoundManager` node operations:
/// 0=Reference, 1=Dereference, 2=Stop(false), 3=Stop(!GetIsLooping), 4=GetIsLooping,
/// 5=UIsNone32(GetInstanceID), 6=GetSampleID, 7=SetSoundParameters(f0, f1, f2).
///
/// # Safety
/// `node` is a live `SESMInstanceNode*` (or null where the sound manager accepts null).
#[no_mangle]
pub unsafe extern "C" fn ee_units_snd_node_op(node: *mut c_void, op: i32, f0: f32, f1: f32, f2: f32) -> i64 {
    let n = node.cast::<EeSoundNode>();
    let m = sound_manager();
    // SAFETY: the caller's contract
    unsafe {
        match op {
            0 => {
                ee_sound_node_reference(n);
                0
            }
            1 => {
                ee_sound_node_dereference(n);
                0
            }
            2 => {
                ee_sound_manager_stop_node(m, n, false);
                0
            }
            3 => {
                let looping = ee_sound_manager_node_is_looping(m, n);
                ee_sound_manager_stop_node(m, n, !looping);
                0
            }
            4 => i64::from(ee_sound_manager_node_is_looping(m, n)),
            5 => i64::from(ee_sound_manager_node_instance_id(m, n) == u32::MAX),
            6 => {
                let id = ee_sound_manager_node_sample_id(m, n);
                let wide = if id >= 0xffff_fffe { id as i32 as c_long as c_ulong } else { id as c_ulong };
                wide as i64
            }
            7 => {
                ee_sound_manager_node_set_parameters(m, n, f0, f1, f2);
                0
            }
            _ => 0,
        }
    }
}

/// `EEGraphicEffect::Load(false)` (`load`) / `Unload()` (`!load`).
///
/// # Safety
/// `effect` is a live `EEGraphicEffect*`.
#[no_mangle]
pub unsafe extern "C" fn ee_units_fx_media(effect: *mut c_void, load: bool) {
    // SAFETY: the caller's contract
    unsafe {
        if load {
            ee_preload_effect_load(effect, false);
        } else {
            ee_preload_effect_unload(effect);
        }
    }
}

/// `EEMedia::Get(index)` (`ee_db_media`).
#[no_mangle]
pub extern "C" fn ee_units_media_get(index: c_ulong) -> *mut c_void {
    // SAFETY: ee_db_media table filled by preload_media
    unsafe {
        let tbl = std::ptr::addr_of!(ee_data::db_tables::ee_db_media);
        let idx = index as usize;
        if idx < (*tbl).mSize {
            *(*tbl).mData.add(idx)
        } else {
            std::ptr::null_mut()
        }
    }
}

/// `EEModel::LoadMedia()` (`load`) / `UnloadMedia()` (`!load`).
///
/// # Safety
/// `media` is a live `EEModel*` / `EEMedia*`.
#[no_mangle]
pub unsafe extern "C" fn ee_units_media_load(media: *mut c_void, load: bool) -> c_long {
    // SAFETY: the caller's contract
    unsafe { ee_media_load(media, load) }
}

/// `EEButtonObject::Get(index)` (`ee_db_buttons`).
#[no_mangle]
pub extern "C" fn ee_units_btn_get(index: c_long) -> *mut c_void {
    if index < 0 {
        return std::ptr::null_mut();
    }
    // SAFETY: ee_db_buttons table filled by preload_media
    unsafe {
        let tbl = std::ptr::addr_of!(ee_data::db_tables::ee_db_buttons);
        let idx = index as usize;
        if idx < (*tbl).mSize {
            *(*tbl).mData.add(idx)
        } else {
            std::ptr::null_mut()
        }
    }
}

/// `ee_gamecpp_db_button_acquire(EEButtonObject::Get(index))` (`acquire`) / `release` (`!acquire`).
#[no_mangle]
pub extern "C" fn ee_units_btn_acquire(index: c_long, acquire: bool) {
    let btn = ee_units_btn_get(index);
    if acquire {
        super::db_media::ee_gamecpp_db_button_acquire(btn);
    } else {
        super::db_media::ee_gamecpp_db_button_release(btn);
    }
}

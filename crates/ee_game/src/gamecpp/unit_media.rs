//! Graphic and sample media lifetime operations.
use crate::preload_media::{effect_load, effect_unload, media_load_inner, sound_load_media, sound_unload_media};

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

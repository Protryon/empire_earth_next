//! Game data for the screen view, including player state, sound, chat and lobby slots.
//! Progress bar colours are applied to the splash screen model.
// `c_ulong` is `u32` on Windows and `u64` on LP64: the casts between it and the host's `u32` stay
#![allow(clippy::unnecessary_cast)]

use ee_audio::sound::conductorobj::{result_code, ConductorId};
use ee_audio::sound::managerobj::{self, SoundManagerId};

use crate::lobby::lobby_form::EE_SCREENS_LE_SOURCE_LOBBY;
use crate::menu::menus_ffi::Form;
use crate::ui_host::game_view::{
    EeScreensGameView, Sound, ViewHost, EE_SCREENS_VIEW_PLAYER, EE_SCREENS_VIEW_SETTINGS, EE_SCREENS_VIEW_WORLD,
};

impl ViewHost for Form {
    fn free_camera(&mut self) -> bool {
        crate::ui_runtime::ui_objects::manager().is_some_and(|manager| manager.session.camera.free())
    }
    fn view(&mut self, group: u32, arg: u32, sim_world: &ee_sim::World) -> EeScreensGameView {
        // the C++ reads (game_view_calls.rs over EEScreens.cpp's shims)
        let manager = if group == EE_SCREENS_VIEW_WORLD || group == EE_SCREENS_VIEW_SETTINGS {
            crate::ui_runtime::ui_objects::manager()
        } else {
            None
        };
        let mut v = crate::ui_host::game_view_calls::view(
            sim_world,
            &mut crate::ui_host::game_cpp::Ffi,
            group,
            arg,
            manager.as_ref().map(|m| m.owner.camera.as_ref()),
        );
        // Resolve the player and the selected airport from one published roster.
        if group == EE_SCREENS_VIEW_WORLD || group == EE_SCREENS_VIEW_PLAYER {
            let scope = crate::sim_world::WorldScope::borrowed(sim_world, None);
            crate::hud::hud_views::ScreenWorld::new(&scope).fill_game_view(group, arg, &mut v, sim_world);
        }
        v
    }
    fn texts(&mut self, group: u32, arg: u32, sim_world: &ee_sim::World) -> Vec<u8> {
        crate::ui_host::game_view_calls::texts(&mut crate::ui_host::game_cpp::Ffi, group, arg, sim_world)
    }
    fn conductor(&mut self, c: ConductorId, op: Sound, value: u32) -> u32 {
        match op {
            // the engine's codes, as the C++ answered them (a destroyed conductor: `kErrorFailed`)
            Sound::SetVolume => result_code(c.set_volume(f32::from_bits(value))) as u32,
            Sound::Volume => c.fields().unwrap_or_default().volume.to_bits(),
            Sound::SetReverb => result_code(c.set_reverb(value == 1)) as u32,
            Sound::SetState => result_code(c.set_running(value != 0)) as u32,
            Sound::State => u32::from(c.fields().unwrap_or_default().running),
            _ => 0,
        }
    }
    fn sound(&mut self, m: SoundManagerId, op: Sound, value: u32) -> u32 {
        match op {
            // the engine's codes, as the C++ answered them (a destroyed manager: `kErrorFailed`)
            Sound::SetMasterVolume => managerobj::result_code(m.set_master_volume(f32::from_bits(value))) as u32,
            Sound::MasterVolume => m.master_volume().unwrap_or(0.0).to_bits(),
            Sound::MaxChannels => m.max_channels().unwrap_or(0),
            Sound::SetMaxChannels => managerobj::result_code(m.set_max_channels(value)) as u32,
            Sound::Stop => {
                m.stop(value, false);
                0
            }
            Sound::SetLatency => managerobj::result_code(m.set_latency(value)) as u32,
            _ => 0,
        }
    }
    fn chat_log_count(&mut self) -> u32 {
        crate::menu::chat_log_ffi::ee_screens_chat_log_count()
    }
    fn chat_log_text(&mut self, index: u32, which: u32) -> Vec<u8> {
        crate::menu::chat_log_ffi::text(index, which)
    }
    fn form_exists(&mut self, id: u32) -> bool {
        crate::iced_ui::form_available(id)
    }
    fn lobby_slot(&mut self, index: u32, sim_world: &ee_sim::World) -> (u32, bool, u32, Vec<u8>) {
        let p = crate::lobby::lobby_calls::player(
            &mut crate::ui_host::game_cpp::Ffi,
            EE_SCREENS_LE_SOURCE_LOBBY,
            index,
            sim_world,
        );
        (p.r.kind as u32, p.r.is_local, p.r.color as u32, p.name)
    }
    fn set_bar_colour(&mut self, control: u32, colour: [f32; 3]) {
        crate::iced_ui::with_nav_model(crate::iced_ui::FORM_SPLASH, |m| m.set_bar_colour(control, colour));
    }
}

//! The player's C++ hosts in Rust (player/tech round 13: were EEPlayer.cpp's): the event list's world
//! (`ee_plcpp_events_host`: the sight's mesh reference, the mini map's cells and ping, the alert sounds, the chat
//! text). The ee_sim callers keep their symbols; the C++ that is left is reached through the gamecpp ops.

#[cfg(not(test))]
pub use game::*;
#[cfg(not(test))]
pub use hosts::*;

// the tests' stand-ins of the calls world.rs makes
#[cfg(test)]
pub fn share_bonus(_: bool) {}
#[cfg(test)]
pub fn player_update(_: crate::gamecpp::P, _: u32) {}

#[cfg(not(test))]
mod game {
    use crate::gamecpp::P;
    use ee_sim::units::player_events::{EeUnitsPlayerEvent, EeUnitsPlayerEventList};
    use ee_sim::units::player_events::{EE_UNITS_EVENTS_PLAYING, EE_UNITS_EVENTS_STOP_PING, EE_UNITS_EVENTS_TEXT};
    use ee_sim::units::player_events_split::*;

    use ee_audio::sound::managerobj::{ee_sound_manager_node_is_playing, ee_sound_manager_play_node};
    use ee_audio::sound::objects::{ee_sound_node_dereference, ee_sound_node_reference};

    /// The alert sounds (the event's kind - 1): kSoundUnderAttack, kSoundGarrison, kSoundFlare, 0x7d0, 0x7d0.
    const EVENT_SOUNDS: [u32; 5] = [397, 134, 8, 0x7d0, 0x7d0];

    pub(super) fn sound_manager() -> usize {
        crate::gamecpp::globals::get!(gSoundManager) as usize
    }

    /// An `EESoundObject`'s `GetSampleID()`.
    pub(super) fn sample_id(sound: P) -> u32 {
        // SAFETY: a live sound object's member at the world layout's offset
        crate::preload_media::sound_sample_id(sound)
    }

    /// The event list's world, one statement an operation (were EEPlayer.cpp's; the compound ones are
    /// player_events_split.rs').
    pub fn ee_plcpp_events_host(l: &mut EeUnitsPlayerEventList, _player: u64, op: i32, ev: &EeUnitsPlayerEvent) -> i32 {
        let sound_at = |l: &EeUnitsPlayerEventList| l.mSounds[(ev.kind - 1) as usize].raw();
        {
            match op {
                EE_UNITS_EVENTS_PLAYING => {
                    return (!l.mSound.is_null() && ee_sound_manager_node_is_playing(sound_manager(), l.mSound.raw()))
                        as i32
                }
                EE_UNITS_EVENTS_TEXT => {
                    if ev.text != -1 {
                        let text = crate::screens::hud_direct::resource_string(ev.text as i64).unwrap_or(b"");
                        crate::gamecpp::wstr::add_chat_text(text);
                    }
                }
                EE_UNITS_EVENTS_STOP_PING => {
                    crate::rts::minimap::with_map_mut(|map| map.mB12185 = false);
                }
                EE_UNITS_EVENTS_X_CELL_ON => ee_sim::app::minimap::live::count_cell(ev.x, ev.y, true),
                EE_UNITS_EVENTS_X_CELL_OFF => ee_sim::app::minimap::live::count_cell(ev.x, ev.y, false),
                EE_UNITS_EVENTS_X_TILE_ON => crate::gamecpp::rast::terrain_of_mut(crate::gamecpp::map::world_map())
                    .reference_tile(ev.x as _, ev.y as _),
                EE_UNITS_EVENTS_X_TILE_OFF => crate::gamecpp::rast::terrain_of_mut(crate::gamecpp::map::world_map())
                    .dereference_tile(ev.x as _, ev.y as _),
                EE_UNITS_EVENTS_X_PLAY => {
                    l.mPlayed = ee_sim::units::player_events::EventSoundInstHandle::from_raw(
                        ee_sound_manager_play_node(sound_manager(), sample_id(sound_at(l)), 1.0, 0.0, 1.0, false),
                    )
                }
                EE_UNITS_EVENTS_X_CURRENT_RELEASE => ee_sound_node_dereference(l.mSound.raw()),
                EE_UNITS_EVENTS_X_PLAYED_REFERENCE => ee_sound_node_reference(l.mPlayed.raw()),
                EE_UNITS_EVENTS_X_PING_X => {
                    crate::rts::minimap::with_map_mut(|map| map.mU1216C.x = ev.source_x as f32);
                }
                EE_UNITS_EVENTS_X_PING_Y => {
                    crate::rts::minimap::with_map_mut(|map| map.mU1216C.y = ev.source_y as f32);
                }
                EE_UNITS_EVENTS_X_PING_ON => {
                    crate::rts::minimap::with_map_mut(|map| map.mB12185 = true);
                }
                EE_UNITS_EVENTS_X_SOUND_GET => {
                    l.mSounds[(ev.kind - 1) as usize] = ee_sim::world::unit_class_fields::SoundObjectHandle::from_raw(
                        crate::preload_media::sound_get(EVENT_SOUNDS[(ev.kind - 1) as usize] as _),
                    )
                }
                EE_UNITS_EVENTS_X_SOUND_LOAD => {
                    crate::preload_media::sound_load_media(sound_at(l));
                }
                EE_UNITS_EVENTS_X_SOUND_UNLOAD => {
                    crate::preload_media::sound_unload_media(sound_at(l));
                }
                _ => {}
            }
        }
        0
    }
}

/// Player services including messages, civilization files, and share bonuses.
#[cfg(not(test))]
pub(crate) mod hosts {
    use crate::gamecpp::{records, P};
    use ee_sim::units::player::{PlayState, PlayerServices};
    /// `kSoundSlavery`.
    const SOUND_SLAVERY: u32 = 1058;

    // ---- the tick

    /// `EEPlayer::UpdatePlayer` (the physics tick's; `game_time` the physics' game time): the PLST capture (TEST
    /// ONLY), then the Rust body (ee_units player_tick.rs).
    pub fn player_update(p: P, game_time: u32) {
        ee_sim::app::player_capture::capture_player_state(p as u64, game_time);
        ee_sim::units::player_tick::ee_units_player_update(p as u64);
    }

    // ---- the share bonus

    /// EEWorld::ApplyShareBonus (`remove` false) and RemoveShareBonus over every player's records (ee_units
    /// player_units.rs; was EEPlayer.cpp's EEPlayerShareBonus).
    pub fn share_bonus(remove: bool) {
        ee_sim::units::player_units::share_bonus(remove);
    }

    pub struct Services;
    impl PlayerServices for Services {
        fn play_state(&self) -> PlayState {
            let w = records::g_fields();
            PlayState {
                loading: w.mLoadingSavedGame,
                game_screen: w.mGameScreenActive,
                clearing: w.mClearing,
                shutdown: ee_base::util::system::ee_util_shutdown_in_progress(),
                victory: w.mVictoryEnabled,
                interface: crate::gamecpp::globals::get!(gUserInterface) as usize != 0,
            }
        }
        fn refresh_group(&self) {
            crate::screens::ui_objects::UiSignal::RefreshGroup.post();
        }
        fn play_slavery_sound(&self) {
            let sound = crate::preload_media::sound_get(SOUND_SLAVERY);
            ee_audio::sound::managerobj::ee_sound_manager_play(
                super::game::sound_manager(),
                super::game::sample_id(sound),
                1.0,
                0.0,
                1.0,
                false,
            );
        }
        fn redraw_minimap(&self) {
            if crate::rts::minimap::installed() {
                crate::gamecpp::minimap::ee_gamecpp_minimap_redraw();
            }
        }
        fn variant_factor(&self, unit_type: i64) -> f32 {
            crate::gamecpp::app_direct::variant_factor(unit_type)
        }
    }
}

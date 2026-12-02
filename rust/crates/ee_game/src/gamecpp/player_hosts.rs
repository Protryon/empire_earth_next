//! The player's C++ hosts in Rust (player/tech round 13: were EEPlayer.cpp's): the event list's world
//! (`ee_plcpp_events_host`: the sight's mesh reference, the mini map's cells and ping, the alert sounds, the chat
//! text). The ee_sim callers keep their symbols; the C++ that is left is reached through the gamecpp ops.

#[cfg(not(test))]
pub use game::*;

#[cfg(not(test))]
mod game {
    use crate::gamecpp::P;
    use ee_sim::units::player_events::{EeUnitsPlayerEvent, EeUnitsPlayerEventList};
    use ee_sim::units::player_events::{EE_UNITS_EVENTS_PLAYING, EE_UNITS_EVENTS_STOP_PING, EE_UNITS_EVENTS_TEXT};
    use ee_sim::units::player_events_split::*;
    use std::ffi::{c_long, c_void};

    use ee_audio::sound::managerobj::{ee_sound_manager_node_is_playing, ee_sound_manager_play_node, EeSoundManager};
    use ee_audio::sound::objects::{ee_sound_node_dereference, ee_sound_node_reference};

    /// The alert sounds (the event's kind - 1): kSoundUnderAttack, kSoundGarrison, kSoundFlare, 0x7d0, 0x7d0.
    const EVENT_SOUNDS: [std::ffi::c_ulong; 5] = [397, 134, 8, 0x7d0, 0x7d0];

    fn sound_manager() -> *const EeSoundManager {
        crate::gamecpp::globals::get!(gSoundManager) as *const EeSoundManager
    }

    /// An `EESoundObject`'s `GetSampleID()`.
    fn sample_id(sound: P) -> u32 {
        // SAFETY: a live sound object's member at the world layout's offset
        unsafe { *((sound + ee_sim::world::layout::layout().sound_sample_id as usize) as *const std::ffi::c_ulong) as u32 }
    }

    /// `gMiniMap`'s ping point (`mU1216C`) and its flag (`mB12185`).
    fn ping<'a>() -> &'a mut crate::gamecpp::minimap::MiniMapTail {
        crate::gamecpp::minimap::tail(crate::gamecpp::globals::get!(gMiniMap) as P)
    }

    /// The event list's world, one statement an operation (were EEPlayer.cpp's; the compound ones are
    /// player_events_split.rs').
    ///
    /// # Safety
    /// `list` is a live player's event list; `event` a live event where the operation reads one.
    #[no_mangle]
    pub unsafe extern "C" fn ee_plcpp_events_host(
        list: *mut EeUnitsPlayerEventList,
        _player: *mut c_void,
        op: i32,
        event: *const EeUnitsPlayerEvent,
    ) -> i32 {
        // SAFETY: the caller's live list and event
        let l = unsafe { &mut *list };
        let e = || unsafe { &*event };
        let sound_at = |l: &EeUnitsPlayerEventList| l.mSounds[(e().kind - 1) as usize] as P;
        // SAFETY (every call below): the game's live sound manager, mini map, mesh and sound objects
        unsafe {
            match op {
                EE_UNITS_EVENTS_PLAYING => {
                    return (!l.mSound.is_null() && ee_sound_manager_node_is_playing(sound_manager(), l.mSound.cast()))
                        as i32
                }
                EE_UNITS_EVENTS_TEXT => {
                    if e().text != -1 {
                        let text = crate::screens::hud_direct::resource_string(e().text as i64).unwrap_or(b"");
                        crate::gamecpp::wstr::add_chat_text(text);
                    }
                }
                EE_UNITS_EVENTS_STOP_PING => ping().b12185 = false,
                EE_UNITS_EVENTS_X_CELL_ON => crate::gamecpp::minimap::count_cell(e().x, e().y, true),
                EE_UNITS_EVENTS_X_CELL_OFF => crate::gamecpp::minimap::count_cell(e().x, e().y, false),
                EE_UNITS_EVENTS_X_TILE_ON | EE_UNITS_EVENTS_X_TILE_OFF => ee_render::ge::tmobj::ee_ge_tm_tile_edit(
                    crate::gamecpp::rast::world_mesh() as *mut _,
                    e().x as _,
                    e().y as _,
                    (op == EE_UNITS_EVENTS_X_TILE_OFF) as _,
                    0,
                ),
                EE_UNITS_EVENTS_X_PLAY => {
                    l.mPlayed = ee_sound_manager_play_node(sound_manager(), sample_id(sound_at(l)), 1.0, 0.0, 1.0, false)
                        .cast()
                }
                EE_UNITS_EVENTS_X_CURRENT_RELEASE => ee_sound_node_dereference(l.mSound.cast()),
                EE_UNITS_EVENTS_X_PLAYED_REFERENCE => ee_sound_node_reference(l.mPlayed.cast()),
                EE_UNITS_EVENTS_X_PING_X => ping().ping[0] = e().source_x as f32,
                EE_UNITS_EVENTS_X_PING_Y => ping().ping[1] = e().source_y as f32,
                EE_UNITS_EVENTS_X_PING_ON => ping().b12185 = true,
                EE_UNITS_EVENTS_X_SOUND_GET => {
                    l.mSounds[(e().kind - 1) as usize] =
                        crate::preload_media::sound_get(EVENT_SOUNDS[(e().kind - 1) as usize]) as *mut _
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

    /// `EEPPlayerEventList::AddPlayerEvent(tile, from, type, player, text, force new)` (`AddEvent`: from -10000, -10000).
    ///
    /// # Safety
    /// `list` is the live event list of the live player `player`.
    #[no_mangle]
    pub unsafe extern "C" fn ee_gamecpp_player_add_event(
        list: *mut c_void,
        player: *mut c_void,
        x: c_long,
        y: c_long,
        from_x: c_long,
        from_y: c_long,
        kind: c_long,
        text: c_long,
        force_new: bool,
    ) {
        // SAFETY: the caller's live list and player
        unsafe {
            ee_sim::units::player_events::ee_units_events_add(
                list.cast(),
                player,
                ee_plcpp_events_host,
                x,
                y,
                from_x,
                from_y,
                kind,
                text,
                force_new,
            )
        }
    }
}

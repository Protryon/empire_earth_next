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
                EE_UNITS_EVENTS_X_CELL_ON => crate::gamecpp::minimap::count_cell(ev.x, ev.y, true),
                EE_UNITS_EVENTS_X_CELL_OFF => crate::gamecpp::minimap::count_cell(ev.x, ev.y, false),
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
    use crate::gamecpp::{pa, records, P};
    use ee_base::math::types::GeTransformation;
    use ee_sim::units::player::with_player;
    use ee_sim::units::player::{EeUnitsPlayerIo, EE_UNITS_PLAYER_UPDATE_JIT};
    use ee_sim::units::player_split::*;
    use ee_sim::units::player_split_more::*;
    use ee_sim::units::player_units::*;
    use std::ffi::c_void;

    use ee_sim::units::tile_sight_host::ee_units_tile_sight_map;
    /// `kSightExploreUnseen` (ee/EESightCapture.h).
    const SIGHT_EXPLORE_UNSEEN: u32 = 16;
    /// `kSoundSlavery`.
    const SOUND_SLAVERY: u32 = 1058;

    fn ptr(p: P) -> *mut c_void {
        p as *mut c_void
    }

    /// The player's upgrade of class `k` (`mUnitClassUpgrades[k]`).
    fn upgrade(p: P, k: usize) -> P {
        with_player(p as u64, |pl| pl.objects.upgrades.get(k).copied()).flatten().unwrap_or(0) as P
    }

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
        let n = crate::gamecpp::map::num_players() as usize;
        if n == 0 {
            return;
        }
        let e = ee_data::tables::ee_data_world_entry(
            ee_data::world_constants::EEWorldConstant::kWorldWonderPopulationBonus as u32,
        );
        let limit = records::g_rts().mPlayerPopulationLimit;
        crate::sim_world::with_world_mut(|world| {
            ee_sim::units::player_units::apply_share_bonus(world, n, remove, e.mFloatValue, e.mFloatValue2, limit);
        });
    }

    // ---- the player's host (ee_units player.rs: the economy, the units, the compound operations)

    /// The player's host (ee_units_player_set_host's; the economy's and the unit bookkeeping's world).
    pub fn ee_plcpp_host(player: ee_sim::units::player::PlayerHostCtx, op: i32, io: &mut EeUnitsPlayerIo) -> i64 {
        let p = player.0;
        let a = io.i;
        match op {
            EE_UNITS_PLAYER_UPDATE_JIT => {
                crate::screens::ui_objects::UiSignal::RefreshGroup.post();
            }
            EE_UNITS_PLAYER_STATE => {
                let w = records::g_fields();
                return w.mLoadingSavedGame as i64
                    | (w.mGameScreenActive as i64) << 1
                    | (w.mClearing as i64) << 2
                    | (ee_base::util::system::ee_util_shutdown_in_progress() as i64) << 3
                    | (w.mVictoryEnabled as i64) << 4
                    | ((crate::gamecpp::globals::get!(gUserInterface) as usize != 0) as i64) << 5;
            }
            EE_UNITS_PLAYER_FOUNDATION => return i64::from(crate::gamecpp::is_foundation(a[0] as P)),
            EE_UNITS_PLAYER_UPGRADE_HIT_POINTS => {
                let up = upgrade(p, a[0] as usize);
                let kind = records::stats_links(up).mUnitClass.map_or(0, |id| i64::from(id.raw()));
                crate::gamecpp::app_direct::upgrade_hit_points(up, kind, io.f[0], p);
            }
            EE_UNITS_PLAYER_CHANGE_LEVEL => {
                let handle = upgrade(p, a[0] as usize) as u64;
                ee_sim::world::unit_class_upgrade::with_upgrade_and_classes_mut(handle, |u, (c, proj)| {
                    ee_sim::units::improvement::change_level_with_classes(u, c, proj, a[1] as i32, a[2] as i32);
                });
            }
            EE_UNITS_PLAYER_SLAVERY_SOUND => {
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
            EE_UNITS_PLAYER_X_SHARE_REMOVE => share_bonus(true),
            EE_UNITS_PLAYER_X_SHARE_APPLY => share_bonus(false),
            EE_UNITS_PLAYER_X_MINIMAP => return i64::from(crate::rts::minimap::installed()),
            EE_UNITS_PLAYER_X_MINIMAP_REDRAW => crate::gamecpp::minimap::ee_gamecpp_minimap_redraw(),
            EE_UNITS_PLAYER_X_VARIANT_FACTOR => io.f[0] = crate::gamecpp::app_direct::variant_factor(a[0]),
            _ => {}
        }
        0
    }

    /// The graphic effect embeds its media tag.
    pub fn effect_media(index: u32) -> usize {
        let effect = ee_render::gfx::geffect_table::ee_gfx_geffect_get(index) as usize;
        if effect == 0 {
            0
        } else {
            effect + core::mem::offset_of!(crate::preload_media::EeGameGraphicEffect, media_kind)
        }
    }

    /// Preserve the orientation when a unit is moved out of a building footprint.
    pub fn move_unit_to(unit: P, point: [f32; 3]) {
        let mut t = GeTransformation::default();
        crate::gamecpp::gameops_direct::cx_location(unit, &[pa(&mut t as *mut GeTransformation as P)], &[]);
        for (row, value) in t.m.iter_mut().zip(point) {
            row[3] = value;
        }
        let at = pa(&t as *const GeTransformation as P);
        crate::gamecpp::gameops_direct::cx_set_transformation(unit, &[at, 1], &[]);
    }

    // ---- the computer player's and the herds' hosts (ee_sim cp)

    pub fn player_chat_result(title: &[u8], line: &[u8]) {
        let time = crate::gamecpp::wstr::chat_time().wrapping_mul(2);
        crate::gamecpp::wstr::add_chat_line([1.0, 1.0, 1.0], title, line, time, 0);
    }

    pub fn apply_computer_civilization(player: u64, file: &[u8]) {
        crate::screens::civ_whole_ffi::apply_civilization_file(file, player as P);
    }

    pub fn explore_unseen(player: u64) {
        let map = crate::gamecpp::map::world_map();
        crate::sight_capture::ee_app_sight_open_whole(SIGHT_EXPLORE_UNSEEN, ptr(player as P));
        ee_units_tile_sight_map(records::g_world() as u64, map as u64, 1, player);
        crate::sight_capture::ee_app_sight_close();
    }
}

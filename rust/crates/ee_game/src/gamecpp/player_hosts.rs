//! The player's C++ hosts in Rust (player/tech round 13: were EEPlayer.cpp's): the event list's world
//! (`ee_plcpp_events_host`: the sight's mesh reference, the mini map's cells and ping, the alert sounds, the chat
//! text). The ee_sim callers keep their symbols; the C++ that is left is reached through the gamecpp ops.

#[cfg(not(test))]
pub use game::*;
#[cfg(not(test))]
pub use hosts::*;

// the tests' stand-ins of the calls world.rs makes
#[cfg(test)]
pub fn player_save(_: crate::gamecpp::P, _: u32, _: u32, _: crate::gamecpp::P) -> i32 {
    0
}
#[cfg(test)]
pub fn player_load(_: crate::gamecpp::P, _: u32, _: u32, _: crate::gamecpp::P) -> i32 {
    0
}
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
    use std::ffi::{c_long, c_void};

    use ee_audio::sound::managerobj::{ee_sound_manager_node_is_playing, ee_sound_manager_play_node, EeSoundManager};
    use ee_audio::sound::objects::{ee_sound_node_dereference, ee_sound_node_reference};

    /// The alert sounds (the event's kind - 1): kSoundUnderAttack, kSoundGarrison, kSoundFlare, 0x7d0, 0x7d0.
    const EVENT_SOUNDS: [std::ffi::c_ulong; 5] = [397, 134, 8, 0x7d0, 0x7d0];

    pub(super) fn sound_manager() -> *const EeSoundManager {
        crate::gamecpp::globals::get!(gSoundManager) as *const EeSoundManager
    }

    /// An `EESoundObject`'s `GetSampleID()`.
    pub(super) fn sample_id(sound: P) -> u32 {
        // SAFETY: a live sound object's member at the world layout's offset
        unsafe {
            *((sound + ee_sim::world::layout::layout().sound_sample_id as usize) as *const std::ffi::c_ulong) as u32
        }
    }

    /// `gMiniMap`'s ping point (`mU1216C`) and its flag (`mB12185`).
    fn ping<'a>() -> &'a mut crate::rts::minimap::EeRtsMiniMapFields {
        let map = crate::gamecpp::globals::get!(gMiniMap) as *mut crate::rts::minimap::EeRtsMiniMapFields;
        // SAFETY: the live mini map (the events run in a game, which has one)
        unsafe { &mut *map }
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
                EE_UNITS_EVENTS_STOP_PING => ping().mB12185 = false,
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
                    l.mPlayed =
                        ee_sound_manager_play_node(sound_manager(), sample_id(sound_at(l)), 1.0, 0.0, 1.0, false).cast()
                }
                EE_UNITS_EVENTS_X_CURRENT_RELEASE => ee_sound_node_dereference(l.mSound.cast()),
                EE_UNITS_EVENTS_X_PLAYED_REFERENCE => ee_sound_node_reference(l.mPlayed.cast()),
                EE_UNITS_EVENTS_X_PING_X => ping().mU1216C.x = e().source_x as f32,
                EE_UNITS_EVENTS_X_PING_Y => ping().mU1216C.y = e().source_y as f32,
                EE_UNITS_EVENTS_X_PING_ON => ping().mB12185 = true,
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

/// The other hosts (player/tech round 13: were EEPlayer.cpp's): the player's (`ee_plcpp_host`), its bodies'
/// (`ee_units_player_body_host`), the computer player's and the herds' (`ee_cp_player_host`, `ee_cp_animal_host`),
/// the player's load and save with their units, and the share bonus. A C++ callee is one gamecpp op.
#[cfg(not(test))]
mod hosts {
    use crate::gamecpp::{h, hd, hf, pa, records, O, P};
    use ee_base::math::types::GeTransformation;
    use ee_sim::cp::place_game::{EeCpPlaceCtx, EeCpPlaceIo};
    use ee_sim::cp::player_game::{
        EE_CP_PLAYER_BASE_LOAD, EE_CP_PLAYER_BASE_SAVE, EE_CP_PLAYER_CIV_APPLY, EE_CP_PLAYER_DEFER_RESTORE,
        EE_CP_PLAYER_EXPLORE_UNSEEN, EE_CP_PLAYER_SPACE_MAP,
    };
    use ee_sim::units::player::{EeUnitsPlayerIo, EeUnitsPlayerRefs, EE_UNITS_PLAYER_UPDATE_JIT};
    use ee_sim::units::player_body::*;
    use ee_sim::units::player_objects::{names_of, objects_of};
    use ee_sim::units::player_rest::*;
    use ee_sim::units::player_save::*;
    use ee_sim::units::player_save_split::*;
    use ee_sim::units::player_split::*;
    use ee_sim::units::player_split_more::*;
    use ee_sim::units::player_units::*;
    use ee_sim::world::player_fields::{fields_of, rts_of, saved_of};
    use std::ffi::{c_char, c_long, c_ulong, c_void};

    /// cbindgen:ignore
    mod sys {
        use std::ffi::{c_long, c_ulong, c_void};
        extern "C" {
            // EEUnitClass.cpp: the upgrade's C++ (3 Load, 4 Save, 5 new, 6 delete, 7 ChangeLevel), the complex units'
            pub fn ee_units_upgrade_call(op: i32, upgrade: *mut c_void, arg: c_long, value: *mut c_void) -> u64;
            // the Rust exports of ee_sim's private modules
            pub fn ee_units_unit_file(
                load: bool,
                unit: *mut c_void,
                depth: i32,
                major: c_ulong,
                minor: c_ulong,
                file: *mut c_void,
            ) -> c_long;
            pub fn ee_units_uc_create_at(
                class: *mut c_void,
                player: *mut c_void,
                x: f32,
                y: f32,
                tile_x: u32,
                tile_y: u32,
                map: *mut c_void,
                heading: f32,
            ) -> *mut c_void;
            pub fn ee_units_cu_tiny(
                what: i32,
                unit: *mut c_void,
                a: *const c_void,
                b: i64,
                c: i64,
                x: f32,
                y: f32,
                z: f32,
            ) -> i64;
            pub fn ee_units_unit_call(what: i32, unit: *mut c_void, a: i64, b: i64, c: i64, d: i64) -> i64;
            pub fn ee_units_save_primitive(
                file: *mut c_void,
                op: i32,
                io: *mut ee_sim::units::player_save::EeUnitsPlayerSaveIo,
            ) -> i32;
            pub fn ee_units_tile_sight_map(world: u64, map: u64, kind: u32, player: u64);
        }
    }
    use ee_sim::units::cu_body::game::ee_units_cu_host;
    use sys::*;

    /// `ee_units_upgrade_call`'s operations (EEUnitClass.cpp).
    const UPGRADE_LOAD: i32 = 3;
    const UPGRADE_SAVE: i32 = 4;
    const UPGRADE_NEW: i32 = 5;
    const UPGRADE_DELETE: i32 = 6;
    const UPGRADE_CHANGE_LEVEL: i32 = 7;
    /// `kSightExploreUnseen` (ee/EESightCapture.h).
    const SIGHT_EXPLORE_UNSEEN: u32 = 16;
    /// `kSoundSlavery`, `kCivPowerCamouflage`.
    const SOUND_SLAVERY: c_ulong = 1058;
    const CIV_POWER_CAMOUFLAGE: i32 = 0x31;
    use ee_sim::units::cu_world::{EE_UNITS_CU_PAIRS_SIZE, EE_UNITS_CU_PAIR_UNIT};
    use ee_sim::units::u12a_small::EE_UNITS_CU_T_DO_CREATE;
    use ee_sim::units::unit_calls::{EE_UNITS_VC_CLEAR, EE_UNITS_VC_REPAIR_POINTERS};

    fn ptr(p: P) -> *mut c_void {
        p as *mut c_void
    }

    /// The player's upgrade of class `k` (`mUnitClassUpgrades[k]`).
    fn upgrade(p: P, k: usize) -> P {
        // SAFETY: a live player's array of the classes' upgrades
        unsafe { *upgrade_slot(p, k) }
    }

    fn upgrade_slot(p: P, k: usize) -> *mut P {
        // SAFETY: as above
        unsafe { (*objects_of(p as u64)).mUnitClassUpgrades.add(k) as *mut P }
    }

    /// An upgrade's `mImprovement`: its sixteen levels, then `mTotalCost`.
    fn levels(up: P) -> *mut i32 {
        (up + ee_sim::world::layout::layout().upgrade_levels as usize) as *mut i32
    }

    /// An upgrade's Load or Save over `file`.
    fn file_call(op: i32, up: P, major: u32, minor: u32, file: P) -> c_long {
        let mut v: [u64; 3] = [file as u64, major as u64, minor as u64];
        // SAFETY: a live upgrade and an open file
        unsafe { ee_units_upgrade_call(op, ptr(up), 0, v.as_mut_ptr().cast()) as c_long }
    }

    fn mesh() -> *mut ee_render::ge::tmobj::EeGeTerrainMesh {
        crate::gamecpp::rast::world_mesh() as *mut _
    }

    /// `gWorld.mMap->mTerrainMesh.GetIsSpaceMap()`.
    fn space_map() -> bool {
        // SAFETY: the world map's live mesh
        unsafe { ee_render::ge::tmobj::ee_ge_tm_get(mesh(), ee_render::ge::tmobj::EeGeTmVal::SpaceTileCount) > 0 }
    }

    fn player_id(p: P) -> c_ulong {
        // SAFETY: a live player's record
        unsafe { (*rts_of(p as u64)).mPlayerID }
    }

    // ---- the tick

    /// `EEPlayer::UpdatePlayer` (the physics tick's; `game_time` the physics' game time): the PLST capture (TEST
    /// ONLY), then the Rust body (ee_units player_tick.rs).
    pub fn player_update(p: P, game_time: u32) {
        let at = std::mem::offset_of!(ee_sim::world::heads::PlayerHead, events);
        let st = ee_sim::units::player_objects::statistics_of(p as u64);
        // SAFETY: the tick's live player and its members
        unsafe {
            let events = (*((p + at) as *const ee_sim::units::player_events::EeUnitsPlayerEventList)).mList;
            ee_sim::app::player_capture::ee_app_capture_player_state(
                p as u64,
                game_time,
                (*st).mStats,
                (*st).mEndTime,
                events,
            );
            ee_sim::units::player_tick::ee_units_player_update(saved_of(p as u64), fields_of(p as u64));
        }
    }

    // ---- the share bonus

    /// EEWorld::ApplyShareBonus (`remove` false) and RemoveShareBonus over every player's records (ee_units
    /// player_units.rs; was EEPlayer.cpp's EEPlayerShareBonus).
    pub fn share_bonus(remove: bool) {
        let w = records::g_world();
        let n = crate::gamecpp::map::num_players() as usize;
        let refs: Vec<EeUnitsPlayerRefs> = (0..n)
            .map(|i| {
                let pl = records::world_player(w, i);
                (if pl != 0 { ee_sim::units::player::refs_of(pl as u64) } else { None }).unwrap_or(EeUnitsPlayerRefs {
                    player: std::ptr::null_mut(),
                    host: ee_plcpp_host,
                    saved: std::ptr::null_mut(),
                    fields: std::ptr::null_mut(),
                    stats: std::ptr::null(),
                })
            })
            .collect();
        if refs.is_empty() {
            return;
        }
        let e = ee_data::tables::ee_data_world_entry(
            ee_data::world_constants::EEWorldConstant::kWorldWonderPopulationBonus as u32,
        );
        // SAFETY: the live players' records
        unsafe {
            ee_sim::units::player_units::ee_units_player_share_bonus(
                refs.as_ptr(),
                refs.len() as u32,
                remove,
                e.mFloatValue,
                e.mFloatValue2,
                records::g_rts().mPlayerPopulationLimit,
            )
        }
    }

    // ---- the player's host (ee_units player.rs: the economy, the units, the compound operations)

    /// The player's host (ee_units_player_set_host's; the economy's and the unit bookkeeping's world).
    ///
    /// # Safety
    /// `player` is a live player; `io` a live record.
    #[no_mangle]
    pub unsafe extern "C" fn ee_plcpp_host(player: *mut c_void, op: i32, io: *mut EeUnitsPlayerIo) -> i64 {
        // SAFETY: the caller's record
        let io = unsafe { &mut *io };
        let p = player as P;
        let a = io.i;
        match op {
            EE_UNITS_PLAYER_UPDATE_JIT => {
                crate::screens::ui_objects::ui_post(0x416, std::ptr::null_mut(), std::ptr::null_mut());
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
            EE_UNITS_PLAYER_FOUNDATION => return h(O::UnIsFoundation, a[0] as P, &[]),
            EE_UNITS_PLAYER_UPGRADE_HIT_POINTS => {
                let up = upgrade(p, a[0] as usize);
                let class = records::stats_links(up).mUnitClass as P;
                // SAFETY: the upgrade's live class
                let kind = unsafe { (*records::uc_fields(class)).mUnitType } as i64;
                hf(O::UpgradeHitPoints, up, &[kind, pa(p)], &[io.f[0]]);
            }
            EE_UNITS_PLAYER_CHANGE_LEVEL => {
                // SAFETY: the player's live upgrade
                unsafe {
                    ee_units_upgrade_call(
                        UPGRADE_CHANGE_LEVEL,
                        ptr(upgrade(p, a[0] as usize)),
                        a[1] as c_long,
                        a[2] as c_long as isize as *mut c_void,
                    )
                };
            }
            EE_UNITS_PLAYER_SLAVERY_SOUND => {
                let sound = crate::preload_media::sound_get(SOUND_SLAVERY);
                // SAFETY: the game's live sound manager
                unsafe {
                    ee_audio::sound::managerobj::ee_sound_manager_play(
                        super::game::sound_manager(),
                        super::game::sample_id(sound),
                        1.0,
                        0.0,
                        1.0,
                        false,
                    )
                };
            }
            EE_UNITS_PLAYER_X_SHARE_REMOVE => share_bonus(true),
            EE_UNITS_PLAYER_X_SHARE_APPLY => share_bonus(false),
            EE_UNITS_PLAYER_X_MINIMAP => return (crate::gamecpp::globals::get!(gMiniMap) as usize != 0) as i64,
            EE_UNITS_PLAYER_X_MINIMAP_REDRAW => crate::gamecpp::minimap::ee_gamecpp_minimap_redraw(
                crate::gamecpp::globals::get!(gMiniMap) as *mut c_void,
            ),
            // SAFETY (both): a live upgrade's improvement
            EE_UNITS_PLAYER_X_UP_TOTAL => return unsafe { *(levels(a[0] as P).add(16) as *const c_long) } as i64,
            EE_UNITS_PLAYER_X_UP_LEVEL => return unsafe { *levels(a[0] as P).add(a[1] as usize) } as i64,
            EE_UNITS_PLAYER_X_VARIANT_FACTOR => io.f[0] = hd(O::VariantFactor, records::g_world(), &[a[0]], &[]),
            _ => {}
        }
        0
    }

    // ---- the bodies' host (ee_units player_body.rs, player_rest.rs)

    /// cbindgen:ignore
    /// The C++ of EEPlayer's Rust bodies (EE_UNITS_PLAYER_BODY_*): `a` an object or index, `b`, `c` values, `swaps`
    /// UnitsSwapped's vector.
    ///
    /// # Safety
    /// `player` is a live player; the objects are the bodies' live ones.
    #[no_mangle]
    pub unsafe extern "C" fn ee_units_player_body_host(
        op: i32,
        player: *mut c_void,
        a: u64,
        b: i64,
        c: i64,
        swaps: *mut c_void,
    ) -> i64 {
        let p = player as P;
        let ua = a as P;
        // SAFETY (every arm): the caller's contract
        unsafe {
            match op {
                EE_UNITS_PLAYER_BODY_EXECUTE => crate::lle::nemsg::ee_ne_msg_execute(ptr(ua)),
                EE_UNITS_PLAYER_BODY_ATC_REPLACE => {
                    let mut f = [0.0f32; 4];
                    let none = std::ptr::null_mut();
                    let n = ee_units_cu_host(EE_UNITS_CU_PAIRS_SIZE, none, swaps as u64, 0, 0, &mut f);
                    let mut pairs: Vec<*mut c_void> = Vec::new();
                    for k in 0..n {
                        for w in 0..2 {
                            pairs.push(ee_units_cu_host(EE_UNITS_CU_PAIR_UNIT, none, swaps as u64, k, w, &mut f) as P
                                as *mut c_void);
                        }
                    }
                    let atc = (*objects_of(p as u64)).mAirTraffic[b as usize];
                    ee_sim::units::atc::ee_units_atc_replace(atc, pairs.as_ptr(), n as usize);
                }
                EE_UNITS_PLAYER_BODY_UPGRADE_NEW => {
                    let class = records::uc_at(b as usize);
                    *upgrade_slot(p, b as usize) = if class != 0 {
                        ee_units_upgrade_call(UPGRADE_NEW, std::ptr::null_mut(), 0, ptr(class)) as P
                    } else {
                        0
                    };
                }
                EE_UNITS_PLAYER_BODY_UPGRADE_DELETE => {
                    let up = upgrade(p, b as usize);
                    if up != 0 {
                        ee_units_upgrade_call(UPGRADE_DELETE, ptr(up), 0, std::ptr::null_mut());
                    }
                }
                EE_UNITS_PLAYER_BODY_ATC_NEW => return ee_sim::units::atc::ee_units_atc_new_game() as i64,
                EE_UNITS_PLAYER_BODY_EFFECT => return h(O::PlEffectMedia, 0, &[b]),
                EE_UNITS_PLAYER_BODY_MEDIA_LOAD => {
                    crate::preload_media::ee_media_load(ptr(ua), true);
                }
                EE_UNITS_PLAYER_BODY_MEDIA_UNLOAD => {
                    crate::preload_media::ee_media_load(ptr(ua), false);
                }
                EE_UNITS_PLAYER_BODY_NEW_PATROL_GOAL => return h(O::PlNewPatrolGoal, ua, &[b]),
                EE_UNITS_PLAYER_BODY_HOT_KEY_REMOVE => {
                    h(O::PlHotKeyRemove, 0, &[]);
                }
                EE_UNITS_PLAYER_BODY_NOT_SPACE => return !space_map() as i64,
                EE_UNITS_PLAYER_BODY_HOT_KEY_ADD => {
                    h(O::PlHotKeyAdd, 0, &[b]);
                }
                EE_UNITS_PLAYER_BODY_CAMOUFLAGE_SET => {
                    let power = ee_sim::tech::civ::ee_tech_civ_power_record(CIV_POWER_CAMOUFLAGE);
                    return ee_sim::app::unit_sets::ee_unit_sets_get((*power).mUnitSet as c_ulong as usize) as i64;
                }
                EE_UNITS_PLAYER_BODY_TILE_VISIBILITY => {
                    let t = crate::gamecpp::map::map_tile(crate::gamecpp::map::world_map(), b, c);
                    let v = crate::gamecpp::map::tile_visibility(t, player_id(p) as usize);
                    ee_render::ge::tmobj::ee_ge_tm_tile_edit(mesh(), b as c_ulong, c as c_ulong, 2, v);
                }
                EE_UNITS_PLAYER_BODY_TECH_CHECKSUM => {
                    let tree = (*objects_of(p as u64)).mTechnologies as P;
                    let sum =
                        crate::tech_tree::objects::tree_walk(tree, ee_sim::tech::nodes::EeTechTreeOp::Checksum, 0, 0);
                    let name = c"EETechTree".as_ptr();
                    crate::rts::units::ffi::player_calls::checksum_add(ua, name, sum as u32 as c_ulong);
                }
                EE_UNITS_PLAYER_BODY_ANIMAL_OF_TYPE => return ee_data::ffi::ee_data_animal_find(b as c_long) as i64,
                EE_UNITS_PLAYER_BODY_ANIMAL_ID => {
                    return (*(ua as *const ee_data::tables::EeDataAnimalFields)).mAnimalID as i64
                }
                EE_UNITS_PLAYER_BODY_HERDS_PUSH => {
                    h(O::PlHerdsPush, ua, &[b]);
                }
                EE_UNITS_PLAYER_BODY_GOAL_QUEUES => return ee_sim::units::goals::unit_queues(a).len() as i64,
                EE_UNITS_PLAYER_BODY_GOALS0_SIZE => return ee_sim::units::goals::queue_len(a, 0).unwrap_or(0) as i64,
                EE_UNITS_PLAYER_BODY_CHAT_RESULT => {
                    let text = |x: u64| std::ffi::CStr::from_ptr(x as usize as *const c_char).to_bytes().to_vec();
                    let time = crate::gamecpp::wstr::chat_time().wrapping_mul(2);
                    crate::gamecpp::wstr::add_chat_line([1.0, 1.0, 1.0], &text(a), &text(b as u64), time, 0);
                }
                EE_UNITS_PLAYER_BODY_MOVE_TO => {
                    let point = b as usize as *const f32;
                    let mut t = GeTransformation::default();
                    crate::gamecpp::gameops_direct::cx_location(ua, &[pa(&mut t as *mut GeTransformation as P)], &[]);
                    t.m[0][3] = *point;
                    t.m[1][3] = *point.add(1);
                    t.m[2][3] = *point.add(2);
                    let at = pa(&t as *const GeTransformation as P);
                    crate::gamecpp::gameops_direct::cx_set_transformation(ua, &[at, 1], &[]);
                }
                EE_UNITS_PLAYER_BODY_TILE_EMPTY => {
                    let t = crate::gamecpp::map::map_tile(crate::gamecpp::map::world_map(), b, c);
                    let units = ee_sim::world::layout::layout().tile_units as usize;
                    return (t != 0 && *((t + units) as *const P) == 0) as i64;
                }
                EE_UNITS_PLAYER_BODY_MESH_VALID => {
                    return ee_render::ge::tmobj::ee_ge_tm_is_valid(mesh(), b as c_ulong, c as c_ulong, true) as i64
                }
                EE_UNITS_PLAYER_BODY_MESH_Z => {
                    let at = ua as *const f32;
                    return crate::gamecpp::rast::mesh_z(mesh(), *at, *at.add(1)).to_bits() as i64;
                }
                EE_UNITS_PLAYER_BODY_MEMORY_FILE_NEW => return h(O::MemFileNew, 0, &[1000, 1, 1]),
                EE_UNITS_PLAYER_BODY_MEMORY_FILE_DELETE => {
                    h(O::MemFileDelete, ua, &[]);
                }
                EE_UNITS_PLAYER_BODY_SHARE_REMOVE => share_bonus(true),
                EE_UNITS_PLAYER_BODY_MEMORY_FILE_REWIND => {
                    h(O::MemFileRewind, ua, &[]);
                }
                EE_UNITS_PLAYER_BODY_UNLOAD_CLASS_MEDIA => {
                    h(O::PlUnloadClassMedia, p, &[b]);
                }
                EE_UNITS_PLAYER_BODY_CLASS_NAME => return h(O::PlClassName, 0, &[b]),
                EE_UNITS_PLAYER_BODY_DUMP_HEADER => {
                    let name = crate::gamecpp::wstr::bytes(std::ptr::addr_of!((*names_of(p as u64)).mName) as P);
                    let head = format!("Media Information For Player {}, The Players Name is ", player_id(p) as c_long);
                    crate::preload_media::print(ua, &[head.as_bytes(), &name, b"\n\n"].concat());
                }
                EE_UNITS_PLAYER_BODY_DUMP_COUNT => {
                    h(O::PlDumpCount, b as P, &[a as i64]);
                }
                EE_UNITS_PLAYER_BODY_DUMP_TEXT => {
                    crate::preload_media::print(ua, std::ffi::CStr::from_ptr(b as usize as *const c_char).to_bytes());
                }
                _ => {}
            }
        }
        0
    }

    // ---- the computer player's and the herds' hosts (ee_sim cp)

    /// cbindgen:ignore
    /// The computer player's operations whose callee was C++ (ee_sim cp place_game.rs host_cpp): the civilization
    /// file, the base player's load and save, the space map, the deferred restore, the map's ExploreUnseen.
    ///
    /// # Safety
    /// `ctx` is a live context; `io` a live record.
    #[no_mangle]
    pub unsafe extern "C" fn ee_cp_player_host(
        ctx: *const EeCpPlaceCtx,
        op: i32,
        a: u64,
        _b: u64,
        io: *mut EeCpPlaceIo,
    ) -> i64 {
        // SAFETY: the caller's context and record
        let (p, v) = unsafe { ((*ctx).player as P, (*io).v) };
        match op {
            EE_CP_PLAYER_CIV_APPLY => {
                use ee_base::ustring::{ee_ustring_assign, ee_ustring_new_text, EeUStringObj};
                // SAFETY: the file's NUL-terminated name; the player's live name record
                unsafe {
                    let mut name = EeUStringObj { rec: ee_ustring_new_text(a as usize as *const c_char) };
                    let file = std::ffi::CStr::from_ptr(a as usize as *const c_char).to_bytes();
                    let r = crate::screens::civ_whole_ffi::apply_civilization_file(file, p) as i64;
                    ee_ustring_assign((*names_of(p as u64)).mCivilizationFile.rec, name.rec);
                    name.free();
                    return r;
                }
            }
            EE_CP_PLAYER_SPACE_MAP => return space_map() as i64,
            EE_CP_PLAYER_DEFER_RESTORE => return crate::gamecpp::globals::get!(gDeferComputerPlayerRestore) as i64,
            EE_CP_PLAYER_BASE_LOAD => return player_load(p, v[0] as u32, v[1] as u32, a as P) as i64,
            EE_CP_PLAYER_BASE_SAVE => return player_save(p, v[0] as u32, v[1] as u32, a as P) as i64,
            EE_CP_PLAYER_EXPLORE_UNSEEN => {
                let map = crate::gamecpp::map::world_map();
                crate::sight_capture::ee_app_sight_open_whole(SIGHT_EXPLORE_UNSEEN, ptr(p));
                // SAFETY: the world, its map and the live player
                unsafe { ee_units_tile_sight_map(records::g_world() as u64, map as u64, 1, p as u64) };
                crate::sight_capture::ee_app_sight_close();
            }
            _ => {}
        }
        0
    }

    /// cbindgen:ignore
    /// The animal table's reads the herds ask (ee_sim cp herd_world.rs EE_CP_ANIMAL_*).
    #[no_mangle]
    pub extern "C" fn ee_cp_animal_host(op: i32, v: u64) -> u64 {
        use ee_sim::cp::herd_world::*;
        let a = v as P;
        match op {
            EE_CP_ANIMAL_GET => ee_data::db_tables::animals().at(v as c_long as usize) as u64,
            // (EEAnimal derives from its record alone, at offset 0)
            EE_CP_ANIMAL_FIELDS => v,
            // SAFETY: a live animal type (gamecpp db_media.rs's allocation, game core round 27)
            EE_CP_ANIMAL_MEDIA => unsafe {
                (*(a as *const crate::gamecpp::db_media::EeGameAnimal)).members.mMedia as u64
            },
            EE_CP_ANIMAL_CLASS => {
                // SAFETY: a live animal type's record
                let kind = unsafe { (*(a as *const ee_data::tables::EeDataAnimalFields)).mUnitType };
                records::uc_at(kind as usize) as u64
            }
            EE_CP_ANIMAL_FIND => ee_data::ffi::ee_data_animal_find(v as c_long) as u64,
            _ => 0,
        }
    }

    // ---- the player's load and save (ee_units player_save.rs) and its units'

    /// The context of the load's and save's operations and of a unit's (was `EEPlayerSaveContext`).
    #[repr(C)]
    struct SaveCtx {
        player: P,
        file: P,
        major: c_ulong,
        minor: c_ulong,
        unit: P,
        dummy: P,
    }

    /// The file's primitives (`EESaveIsPrimitive`).
    fn is_primitive(op: i32) -> bool {
        (EE_UNITS_PLAYER_SAVE_READ_ULONG..=EE_UNITS_PLAYER_SAVE_WRITE_BOOL).contains(&op)
            || op == EE_UNITS_PLAYER_SAVE_READ_USHORT
            || op == EE_UNITS_PLAYER_SAVE_WRITE_USHORT
    }

    /// `EEPlayer::Load` (the mirror of [`player_save`]): the read status.
    pub fn player_load(p: P, major: u32, minor: u32, file: P) -> i32 {
        let mut c = SaveCtx { player: p, file, major: major as c_ulong, minor: minor as c_ulong, unit: 0, dummy: 0 };
        // SAFETY: a live player and an open file
        unsafe {
            ee_sim::units::player_save::ee_units_player_load(
                (&mut c as *mut SaveCtx).cast(),
                save_op,
                saved_of(p as u64),
                (*fields_of(p as u64)).mQueued,
                major,
                minor,
                ptr(file),
            )
        }
    }

    /// `EEPlayer::Save`: the write status.
    pub fn player_save(p: P, major: u32, minor: u32, file: P) -> i32 {
        let mut c = SaveCtx { player: p, file, major: major as c_ulong, minor: minor as c_ulong, unit: 0, dummy: 0 };
        // SAFETY: a live player and an open file
        unsafe {
            ee_sim::units::player_save::ee_units_player_save(
                (&mut c as *mut SaveCtx).cast(),
                save_op,
                saved_of(p as u64),
                (*fields_of(p as u64)).mQueued,
                major,
                minor,
                ptr(file),
            )
        }
    }

    /// The load's and save's C++ parts: the file's primitives, the upgrades' load and save, the load's stand-in.
    unsafe extern "C" fn save_op(ctx: *mut c_void, op: i32, index: u32, io: *mut EeUnitsPlayerSaveIo) -> i32 {
        // SAFETY: the context made above; the caller's record
        let c = unsafe { &mut *(ctx as *mut SaveCtx) };
        if is_primitive(op) {
            // SAFETY: the open file
            return unsafe { ee_units_save_primitive(ptr(c.file), op, io) };
        }
        let (major, minor) = (c.major as u32, c.minor as u32);
        // SAFETY: the caller's record
        let i = unsafe { (*io).i };
        match op {
            EE_UNITS_PLAYER_SAVE_X_DUMMY_DELETE => {
                if c.dummy != 0 {
                    // SAFETY: the stand-in made below
                    unsafe { ee_units_upgrade_call(UPGRADE_DELETE, ptr(c.dummy), 0, std::ptr::null_mut()) };
                }
                0
            }
            EE_UNITS_PLAYER_SAVE_UPGRADE_SAVE => {
                file_call(UPGRADE_SAVE, upgrade(c.player, index as usize), major, minor, c.file) as i32
            }
            EE_UNITS_PLAYER_SAVE_X_DUMMY_CLEAR => {
                c.dummy = 0;
                0
            }
            EE_UNITS_PLAYER_SAVE_X_DUMMY_NEW => {
                let class = records::uc_at(index as usize);
                // SAFETY: a live class
                c.dummy = unsafe { ee_units_upgrade_call(UPGRADE_NEW, std::ptr::null_mut(), 0, ptr(class)) } as P;
                0
            }
            EE_UNITS_PLAYER_SAVE_X_DUMMY_VERIFY => {
                if c.dummy == 0 {
                    verify(index as i64);
                }
                0
            }
            EE_UNITS_PLAYER_SAVE_X_UPGRADE_LOAD => {
                file_call(UPGRADE_LOAD, upgrade(c.player, i as usize), major, minor, c.file) as i32
            }
            EE_UNITS_PLAYER_SAVE_X_DUMMY_LOAD => file_call(UPGRADE_LOAD, c.dummy, major, minor, c.file) as i32,
            _ => {
                verify(op as i64);
                0
            }
        }
    }

    /// `ESVERIFY_AT(false, value)` (EEPlayer.cpp's).
    fn verify(value: i64) {
        // SAFETY: NUL-terminated strings
        unsafe {
            ee_base::error::ee_error_verify(
                c"C:\\EEX\\Empire Earth\\Player\\EEPlayer.cpp".as_ptr(),
                value as c_ulong,
                c"false".as_ptr(),
            )
        };
    }

    /// LoadUnit's and SaveUnit's parts (ee_units player_save.rs load_unit, save_unit; the base player's load
    /// passes it: player_save_members.rs): the file's primitives, the units' making, load, kill and release.
    ///
    /// # Safety
    /// `ctx` is a load's or save's context; `io` a live record.
    #[no_mangle]
    pub unsafe extern "C" fn EEPlayerUnitOperation(
        ctx: *mut c_void,
        op: i32,
        _index: u32,
        io: *mut EeUnitsPlayerSaveIo,
    ) -> i32 {
        // SAFETY: the caller's context and record
        let (c, io) = unsafe { (&*(ctx as *const SaveCtx), &mut *io) };
        if is_primitive(op) {
            // SAFETY: the open file
            return unsafe { ee_units_save_primitive(ptr(c.file), op, io) };
        }
        let it = io.i as P;
        let kind = |u: P| records::rts(u).mObjectKind.mValue as i32;
        // SAFETY (every arm): the context's live player, unit and file
        unsafe {
            match op {
                EE_UNITS_PLAYER_SAVE_UNIT_SAVE => {
                    ee_units_unit_file(false, ptr(c.unit), kind(c.unit), c.major, c.minor, ptr(c.file)) as i32
                }
                EE_UNITS_PLAYER_SAVE_X_UNIT_CREATE => {
                    let class = records::uc_at(io.i as u64 as usize);
                    let off = (-10000i32 as c_ulong) as f32 + 0.5;
                    let far = -10000i32 as u32;
                    let none = std::ptr::null_mut();
                    io.i = ee_units_uc_create_at(ptr(class), ptr(c.player), off, off, far, far, none, 3.1415927) as i64;
                    0
                }
                EE_UNITS_PLAYER_SAVE_X_UNIT_LOAD => {
                    ee_units_unit_file(true, ptr(it), kind(it), c.major, c.minor, ptr(c.file)) as i32
                }
                EE_UNITS_PLAYER_SAVE_X_UNIT_KILL => {
                    crate::rts::units::ffi::ee_rts_player_kill_unit(ptr(c.player), ptr(it), true);
                    0
                }
                EE_UNITS_PLAYER_SAVE_X_COMPLEX_NEW => {
                    let none = std::ptr::null_mut();
                    io.i = ee_units_cu_tiny(EE_UNITS_CU_T_DO_CREATE, none, std::ptr::null(), 0, 0, 0.0, 0.0, 0.0);
                    0
                }
                EE_UNITS_PLAYER_SAVE_X_UNIT_NEW => {
                    io.i = h(O::PwUnitCreate, 0, &[]);
                    0
                }
                EE_UNITS_PLAYER_SAVE_X_UNIT_REPAIR => {
                    ee_units_unit_call(EE_UNITS_VC_REPAIR_POINTERS, ptr(it), c.major as i64, c.minor as i64, 0, 0);
                    0
                }
                EE_UNITS_PLAYER_SAVE_X_UNIT_CLEAR => {
                    ee_units_unit_call(EE_UNITS_VC_CLEAR, ptr(it), 0, 0, 0, 0);
                    0
                }
                EE_UNITS_PLAYER_SAVE_X_UNIT_RELEASE => {
                    ee_sim::units::unit_calls::shims::dereference(it);
                    0
                }
                EE_UNITS_PLAYER_SAVE_X_SAVED_TYPE => {
                    let class = records::un(c.unit).mUnitClass as P;
                    (*records::uc_fields(class)).mUnitType as i32
                }
                EE_UNITS_PLAYER_SAVE_X_SAVED_COMPLEX => (records::un(c.unit).mComplexUnit as P != 0) as i32,
                _ => 0,
            }
        }
    }

    /// `RTSPlayer::SaveUnit`'s save of one unit (rts units.rs save_units; was EEPlayer.cpp's ee_rtspcpp_save_unit).
    pub fn save_unit(player: usize, unit: usize, major: c_ulong, minor: c_ulong, file: usize) -> c_long {
        let mut c = SaveCtx { player, file, major, minor, unit, dummy: 0 };
        // SAFETY: the live player, its unit and the open file
        unsafe {
            ee_sim::units::player_save::ee_units_player_unit(
                (&mut c as *mut SaveCtx).cast(),
                EEPlayerUnitOperation,
                ptr(player),
                true,
                major as u32,
                minor as u32,
            ) as c_long
        }
    }
}

//! `EEPlayer::Load`'s and `Save`'s member objects (the player/tech lane, round 11: were `EEPlayerSaveOperation`'s
//! cases in EEPlayer.cpp): the statistics (`mSavedGroups`: the name, then the series), the air traffic, the active
//! and hot-key groups, the civilization, the civilization file's name, the event list and a patrol group's load, each
//! a call of its Rust body over the saved game's `FSFile` and its primitives (`EESavePrimitive`). Also the base
//! player's parts (`RTSPlayer::Load`/`Save`, rts_player_save.rs): the colour (the shade from it), the name, the
//! pending units and the units' save.

use std::ffi::c_void;
use std::os::raw::c_ulong;

use crate::units::player_objects::{civilization_of, names_of, statistics_of, EePlayerHead};
use crate::units::player_save::{
    EeUnitsPlayerSaveIo, SaveFile, EE_UNITS_PLAYER_SAVE_ACTIVE_LOAD, EE_UNITS_PLAYER_SAVE_ACTIVE_SAVE,
    EE_UNITS_PLAYER_SAVE_AIR_LOAD, EE_UNITS_PLAYER_SAVE_AIR_SAVE, EE_UNITS_PLAYER_SAVE_CIVFILE_LOAD,
    EE_UNITS_PLAYER_SAVE_CIVFILE_SAVE, EE_UNITS_PLAYER_SAVE_CIV_LOAD, EE_UNITS_PLAYER_SAVE_CIV_SAVE,
    EE_UNITS_PLAYER_SAVE_EVENTS_LOAD, EE_UNITS_PLAYER_SAVE_EVENTS_SAVE, EE_UNITS_PLAYER_SAVE_GROUP_LOAD,
    EE_UNITS_PLAYER_SAVE_GROUP_SAVE, EE_UNITS_PLAYER_SAVE_PATROL_SAVE, EE_UNITS_PLAYER_SAVE_RTS_LOAD,
    EE_UNITS_PLAYER_SAVE_RTS_SAVE, EE_UNITS_PLAYER_SAVE_SAVED_GROUPS_LOAD, EE_UNITS_PLAYER_SAVE_SAVED_GROUPS_SAVE,
};
use crate::units::rts_player_save::{
    ee_units_rts_player_load, ee_units_rts_player_save, EE_UNITS_RTS_PLAYER_SAVE_ADD_PENDING,
    EE_UNITS_RTS_PLAYER_SAVE_COLOR_LOAD, EE_UNITS_RTS_PLAYER_SAVE_COLOR_SAVE, EE_UNITS_RTS_PLAYER_SAVE_LOAD_UNIT,
    EE_UNITS_RTS_PLAYER_SAVE_NAME_LOAD, EE_UNITS_RTS_PLAYER_SAVE_NAME_SAVE, EE_UNITS_RTS_PLAYER_SAVE_SAVE_UNITS,
    EE_UNITS_RTS_PLAYER_SAVE_SHADE,
};
use crate::world::player_fields::objects_of as objects;

/// cbindgen:ignore
mod game_calls {
    use std::ffi::c_void;
    use std::os::raw::{c_long, c_ulong};
    // ee_game's and ee_render's bodies (resolved in the game's library: they are above ee_sim)
    extern "C" {
        #[link_name = "ee_gamecpp_civ_load"]
        pub(super) fn g_civ_load(
            civilization: *mut c_void,
            major: c_ulong,
            minor: c_ulong,
            file: *mut c_void,
        ) -> c_long;
        #[link_name = "ee_gamecpp_civ_save"]
        pub(super) fn g_civ_save(civilization: *mut c_void, file: *mut c_void) -> c_long;
        #[link_name = "ee_ge_color_load"]
        pub(super) fn g_color_load(value: *mut c_void, file: *mut c_void) -> c_long;
        #[link_name = "ee_ge_color_save"]
        pub(super) fn g_color_save(value: *const c_void, file: *mut c_void) -> c_long;
        #[link_name = "ee_rts_eeplayer_add_pending_units"]
        pub(super) fn g_add_pending_units(player: *mut c_void, groups: *mut c_void, keep_id: bool, release: bool);
        #[link_name = "EEPlayerUnitOperation"]
        pub(super) fn g_unit_operation(
            ctx: *mut c_void,
            op: i32,
            index: u32,
            io: *mut crate::units::player_save::EeUnitsPlayerSaveIo,
        ) -> i32;
        #[link_name = "ee_rts_player_save_units"]
        pub(super) fn g_save_units(player: *mut c_void, major: c_ulong, minor: c_ulong, file: *mut c_void) -> c_long;
    }
}
use game_calls::*;

/// `EESaveFilePrimitive`: the file's primitives over the C++ `FSFile` in `file`.
///
/// # Safety
/// `file` is a live `FSFile`; `io` a live record.
pub unsafe extern "C" fn file_primitive(file: *mut c_void, op: i32, _: u32, io: *mut EeUnitsPlayerSaveIo) -> i32 {
    // SAFETY: the caller's contract
    unsafe { crate::units::save_prim::game::ee_units_save_primitive(file, op, io) }
}

/// A unit's id (`GetUnitID()`: the air traffic's save).
unsafe extern "C" fn unit_id(unit: *mut c_void) -> c_ulong {
    crate::units::player_lists::unit_id(unit as u64) as c_ulong
}

/// `EEPlayerStatistics::Load` (`save` false) or `Save` of `s` over `file`: the name, then the series and the end
/// time; the first error.
///
/// # Safety
/// `s` is a live statistics object; `file` an open `FSFile`.
#[no_mangle]
pub unsafe extern "C" fn ee_units_statistics_file(
    s: *mut crate::units::player_stats::EeUnitsPlayerStatistics,
    file: *mut c_void,
    save: bool,
) -> i32 {
    // SAFETY: the caller's contract
    unsafe {
        let r = if save {
            ee_base::ustring::ee_uwstring_save_file((*s).mName.rec, file)
        } else {
            ee_base::ustring::ee_uwstring_load_file((*s).mName.rec, file)
        };
        if r != 0 {
            r as i32
        } else if save {
            crate::units::player_stats::ee_units_stats_save((*s).mStats, file, file_primitive, (*s).mEndTime)
        } else {
            let end = std::ptr::addr_of_mut!((*s).mEndTime);
            crate::units::player_stats::ee_units_stats_load((*s).mStats, file, file_primitive, end)
        }
    }
}

/// The answer of `EEPlayerSaveOperation`'s member operation `op` of player `p` (None: another operation); `ctx` the
/// C++ save's context (`EEPlayerSaveContext`: a unit's load, `EEPlayerUnitOperation`, takes it).
///
/// # Safety
/// `p` is the live player being loaded or saved; `file` its saved game's open file; `ctx` the save's context.
pub unsafe fn answer(
    op: i32,
    p: u64,
    index: u32,
    io: &mut EeUnitsPlayerSaveIo,
    ctx: *mut c_void,
    file: SaveFile,
) -> Option<i32> {
    let (f, major, minor) = (file.file as *mut c_void, file.major, file.minor);
    if p == 0 || f.is_null() {
        return None;
    }
    let save = matches!(
        op,
        EE_UNITS_PLAYER_SAVE_SAVED_GROUPS_SAVE
            | EE_UNITS_PLAYER_SAVE_AIR_SAVE
            | EE_UNITS_PLAYER_SAVE_ACTIVE_SAVE
            | EE_UNITS_PLAYER_SAVE_GROUP_SAVE
            | EE_UNITS_PLAYER_SAVE_CIVFILE_SAVE
            | EE_UNITS_PLAYER_SAVE_EVENTS_SAVE
    );
    // SAFETY (every arm): the caller's contract; the members are the live player's
    unsafe {
        let o = objects(p);
        Some(match op {
            // the statistics' result is not checked (the original's `mSavedGroups.Load(...)` statement)
            EE_UNITS_PLAYER_SAVE_SAVED_GROUPS_LOAD | EE_UNITS_PLAYER_SAVE_SAVED_GROUPS_SAVE => {
                ee_units_statistics_file(statistics_of(p), f, save);
                0
            }
            EE_UNITS_PLAYER_SAVE_AIR_LOAD => {
                crate::units::atc_save::ee_units_atc_load((*o).mAirTraffic[index as usize], f, file_primitive)
            }
            EE_UNITS_PLAYER_SAVE_AIR_SAVE => {
                crate::units::atc_save::ee_units_atc_save((*o).mAirTraffic[index as usize], f, file_primitive, unit_id)
            }
            EE_UNITS_PLAYER_SAVE_ACTIVE_LOAD | EE_UNITS_PLAYER_SAVE_ACTIVE_SAVE => {
                crate::units::group_host::ee_units_group_file((*o).mActiveGroup.cast(), save, f, file_primitive) as i32
            }
            EE_UNITS_PLAYER_SAVE_GROUP_LOAD | EE_UNITS_PLAYER_SAVE_GROUP_SAVE => {
                let g = (*o).mGroups[index as usize].cast();
                crate::units::group_host::ee_units_group_file(g, save, f, file_primitive) as i32
            }
            EE_UNITS_PLAYER_SAVE_CIV_LOAD => {
                g_civ_load(civilization_of(p).cast(), major as c_ulong, minor as c_ulong, f) as i32
            }
            EE_UNITS_PLAYER_SAVE_CIV_SAVE => g_civ_save(civilization_of(p).cast(), f) as i32,
            EE_UNITS_PLAYER_SAVE_CIVFILE_LOAD => {
                ee_base::ustring::ee_ustring_load_file((*names_of(p)).mCivilizationFile.rec, f) as i32
            }
            EE_UNITS_PLAYER_SAVE_CIVFILE_SAVE => {
                ee_base::ustring::ee_ustring_save_file((*names_of(p)).mCivilizationFile.rec, f) as i32
            }
            EE_UNITS_PLAYER_SAVE_EVENTS_LOAD | EE_UNITS_PLAYER_SAVE_EVENTS_SAVE => {
                let events = (p as usize + std::mem::offset_of!(EePlayerHead, events)) as *const _;
                crate::units::player_events::ee_units_events_file(events, f, file_primitive, save)
            }
            crate::units::player_save_split::EE_UNITS_PLAYER_SAVE_X_PATROL_LOAD => {
                crate::units::patrol_group::ee_units_pg_load(io.i as usize as *mut _, major, minor, f)
            }
            EE_UNITS_PLAYER_SAVE_PATROL_SAVE => {
                crate::units::patrol_group::ee_units_pg_save(io.i as usize as *mut _, major, minor, f)
            }
            // the base player's load and save (rts_player_save.rs), a unit's load through the C++
            EE_UNITS_PLAYER_SAVE_RTS_LOAD => {
                let rts = std::ptr::addr_of_mut!((*crate::units::player_objects::head_of(p)).rts);
                ee_units_rts_player_load(ctx, g_unit_operation, rts, major, minor, f);
                0
            }
            EE_UNITS_PLAYER_SAVE_RTS_SAVE => {
                let rts = std::ptr::addr_of_mut!((*crate::units::player_objects::head_of(p)).rts);
                ee_units_rts_player_save(ctx, g_unit_operation, rts, major, minor, f);
                0
            }
            _ => return None,
        })
    }
}

/// The answer of `RTSPlayer::Load`'s or `Save`'s part `op` (rts_player_save.rs) of player `p` over `file` (None: a
/// unit's load, the C++'s).
///
/// # Safety
/// `p` is the live player being loaded or saved; `file` its saved game's open file.
pub unsafe fn rts_answer(op: i32, p: u64, io: &mut EeUnitsPlayerSaveIo, file: SaveFile) -> Option<i32> {
    let (f, pv) = (file.file as *mut c_void, p as usize as *mut c_void);
    // SAFETY (every arm): the caller's contract; the members are the live player's
    unsafe {
        let o = objects(p);
        let color = std::ptr::addr_of_mut!((*o).mColor).cast::<c_void>();
        let name = (*names_of(p)).mName.rec;
        Some(match op {
            EE_UNITS_RTS_PLAYER_SAVE_COLOR_LOAD => g_color_load(color, f) as i32,
            EE_UNITS_RTS_PLAYER_SAVE_COLOR_SAVE => g_color_save(color, f) as i32,
            EE_UNITS_RTS_PLAYER_SAVE_SHADE => {
                let c = (*o).mColor;
                (*o).mShadeColor.red = c.red * 0.6;
                (*o).mShadeColor.green = c.green * 0.6;
                (*o).mShadeColor.blue = c.blue * 0.6;
                0
            }
            EE_UNITS_RTS_PLAYER_SAVE_NAME_LOAD => ee_base::ustring::ee_uwstring_load_file(name, f) as i32,
            EE_UNITS_RTS_PLAYER_SAVE_NAME_SAVE => ee_base::ustring::ee_uwstring_save_file(name, f) as i32,
            EE_UNITS_RTS_PLAYER_SAVE_ADD_PENDING => {
                g_add_pending_units(pv, (*o).mGroupLists.cast(), true, false);
                0
            }
            EE_UNITS_RTS_PLAYER_SAVE_SAVE_UNITS => {
                g_save_units(pv, file.major as c_ulong, file.minor as c_ulong, f) as i32
            }
            EE_UNITS_RTS_PLAYER_SAVE_LOAD_UNIT => return None,
            _ => crate::units::save_prim::game::ee_units_save_primitive(f, op, io),
        })
    }
}

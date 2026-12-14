//! `EEPlayer::Load`'s and `Save`'s member objects (the player/tech lane, round 11: were `EEPlayerSaveOperation`'s
//! cases in EEPlayer.cpp): the statistics (`mSavedGroups`: the name, then the series), the air traffic, the active
//! and hot-key groups, the civilization, the civilization file's name, the event list and a patrol group's load, each
//! a call of its Rust body over the saved game's `FSFile` and its primitives (`EESavePrimitive`). Also the base
//! player's parts (`RTSPlayer::Load`/`Save`, rts_player_save.rs): the colour (the shade from it), the name, the
//! pending units and the units' save.

use std::ffi::c_void;

use crate::units::player_save::{
    EeUnitsPlayerSaveIo, SaveFile, EE_UNITS_PLAYER_SAVE_ACTIVE_LOAD, EE_UNITS_PLAYER_SAVE_ACTIVE_SAVE,
    EE_UNITS_PLAYER_SAVE_AIR_LOAD, EE_UNITS_PLAYER_SAVE_AIR_SAVE, EE_UNITS_PLAYER_SAVE_CIVFILE_LOAD,
    EE_UNITS_PLAYER_SAVE_CIVFILE_SAVE, EE_UNITS_PLAYER_SAVE_CIV_LOAD, EE_UNITS_PLAYER_SAVE_CIV_SAVE,
    EE_UNITS_PLAYER_SAVE_EVENTS_LOAD, EE_UNITS_PLAYER_SAVE_EVENTS_SAVE, EE_UNITS_PLAYER_SAVE_GROUP_LOAD,
    EE_UNITS_PLAYER_SAVE_GROUP_SAVE, EE_UNITS_PLAYER_SAVE_PATROL_SAVE, EE_UNITS_PLAYER_SAVE_RTS_LOAD,
    EE_UNITS_PLAYER_SAVE_RTS_SAVE, EE_UNITS_PLAYER_SAVE_SAVED_GROUPS_LOAD, EE_UNITS_PLAYER_SAVE_SAVED_GROUPS_SAVE,
};
use crate::units::rts_player_save::{ee_units_rts_player_load, ee_units_rts_player_save};
/// `EESaveFilePrimitive`: the file's primitives over the C++ `FSFile` in `file`.
pub fn file_primitive(file: crate::units::player_save::SaveCtx, op: i32, _: u32, io: &mut EeUnitsPlayerSaveIo) -> i32 {
    crate::units::save_prim::game::ee_units_save_primitive(file, op, io)
}

/// A unit's id (`GetUnitID()`: the air traffic's save).
fn unit_id(unit: *mut c_void) -> u32 {
    crate::units::player_lists::unit_id(unit as u64) as u32
}

/// `EEPlayerStatistics::Load` (`save` false) or `Save` of `s` / `stats` over `file`: the name, then the series and
/// the end time; the first error.
pub fn ee_units_statistics_file(
    s: &mut crate::units::player_stats::EeUnitsPlayerStatistics,
    stats: &mut crate::units::player_stats::EeUnitsPlayerStats,
    mut file: crate::units::player_save::SaveCtx,
    save: bool,
) -> i32 {
    let f = file.as_ptr();
    let mut cpp_file = ee_base::fs::CppFile(f);
    let r = if save { s.mName.save(&mut cpp_file) } else { s.mName.load(&mut cpp_file) };
    if r != 0 {
        r
    } else if save {
        crate::units::player_stats::save(stats, s.mEndTime, &mut file)
    } else {
        crate::units::player_stats::load(stats, &mut s.mEndTime, &mut file)
    }
}

/// Resolve player-owned members on the same stream as the outer save.
pub fn answer(op: i32, p: u64, index: u32, io: &mut EeUnitsPlayerSaveIo, file: SaveFile) -> Option<i32> {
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
    if matches!(op, EE_UNITS_PLAYER_SAVE_AIR_LOAD | EE_UNITS_PLAYER_SAVE_AIR_SAVE) {
        let atc_id = crate::units::player::with_player(p, |pl| pl.objects.mAirTraffic[index as usize])??;
        return Some(if op == EE_UNITS_PLAYER_SAVE_AIR_LOAD {
            let mut loaded = crate::units::atc::EeUnitsAtc::default();
            let rc = crate::units::atc_save::load(&mut loaded, &mut crate::units::player_save::SaveCtx(file.file));
            crate::units::atc::AtcRef::new(atc_id).with(|atc| *atc = loaded);
            rc
        } else {
            let snapshot = crate::units::atc::with_atc(atc_id, Clone::clone)?;
            crate::units::atc_save::save(&snapshot, &mut crate::units::player_save::SaveCtx(file.file), &mut unit_id)
        });
    }
    if matches!(op, EE_UNITS_PLAYER_SAVE_RTS_LOAD | EE_UNITS_PLAYER_SAVE_RTS_SAVE) {
        if op == EE_UNITS_PLAYER_SAVE_RTS_LOAD {
            ee_units_rts_player_load(p, file);
        } else {
            ee_units_rts_player_save(p, file);
        }
        return Some(0);
    }
    // the groups' and patrol groups' files: their bodies reach their units and groups through the World, so they run
    // outside the player's borrow (on the group read from it first)
    match op {
        EE_UNITS_PLAYER_SAVE_ACTIVE_LOAD | EE_UNITS_PLAYER_SAVE_ACTIVE_SAVE => {
            let g = crate::units::player::with_player(p, |pl| pl.objects.mActiveGroup.cast())?;
            return Some(crate::units::group_host::ee_units_group_file(g, save, f));
        }
        EE_UNITS_PLAYER_SAVE_GROUP_LOAD | EE_UNITS_PLAYER_SAVE_GROUP_SAVE => {
            let g = crate::units::player::with_player(p, |pl| pl.objects.mGroups[index as usize].cast())?;
            return Some(crate::units::group_host::ee_units_group_file(g, save, f));
        }
        crate::units::player_save_split::EE_UNITS_PLAYER_SAVE_X_PATROL_LOAD => {
            return Some(crate::units::patrol_group::game_load(io.i as u64, major, minor, f as usize as u64));
        }
        EE_UNITS_PLAYER_SAVE_PATROL_SAVE => {
            return Some(crate::units::patrol_group::game_save(io.i as u64, major, minor, f as usize as u64));
        }
        _ => {}
    }
    crate::units::player::with_player_mut(p, |pl| {
        Some(match op {
            // the statistics' result is not checked (the original's `mSavedGroups.Load(...)` statement)
            EE_UNITS_PLAYER_SAVE_SAVED_GROUPS_LOAD | EE_UNITS_PLAYER_SAVE_SAVED_GROUPS_SAVE => {
                ee_units_statistics_file(
                    &mut pl.statistics,
                    &mut pl.stats_store,
                    crate::units::player_save::SaveCtx::from_ptr(f),
                    save,
                );
                0
            }
            EE_UNITS_PLAYER_SAVE_CIV_LOAD => {
                pl.civilization.load(major as u32, minor as u32, &mut ee_base::fs::CppFile(f))
            }
            EE_UNITS_PLAYER_SAVE_CIV_SAVE => pl.civilization.save(&mut ee_base::fs::CppFile(f)),
            EE_UNITS_PLAYER_SAVE_CIVFILE_LOAD => pl.names.mCivilizationFile.load(&mut ee_base::fs::CppFile(f)),
            EE_UNITS_PLAYER_SAVE_CIVFILE_SAVE => pl.names.mCivilizationFile.save(&mut ee_base::fs::CppFile(f)),
            EE_UNITS_PLAYER_SAVE_EVENTS_LOAD | EE_UNITS_PLAYER_SAVE_EVENTS_SAVE => {
                crate::units::player_events::ee_units_events_file(
                    &mut pl.events,
                    &mut crate::units::player_save::SaveCtx::from_ptr(f),
                    save,
                )
            }
            _ => return None,
        })
    })
    .flatten()
}

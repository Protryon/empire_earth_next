//! `EEPlayer::Load`'s and `Save`'s member objects (the player/tech lane, round 11: were `EEPlayerSaveOperation`'s
//! cases in EEPlayer.cpp): the statistics (`mSavedGroups`: the name, then the series), the air traffic, the active
//! and hot-key groups, the civilization, the civilization file's name, the event list and a patrol group's load, each
//! a call of its Rust body over the saved game's `FSFile` and its primitives (`EESavePrimitive`). Also the base
//! player's parts (`RTSPlayer::Load`/`Save`, rts_player_save.rs): the colour (the shade from it), the name, the
//! pending units and the units' save.

use std::ffi::c_void;

use crate::units::player_save::{EeUnitsPlayerSaveIo, SaveFile};
use crate::units::rts_player_save::{ee_units_rts_player_load, ee_units_rts_player_save};

/// cbindgen:ignore
mod game_calls {

    // ee_game's and ee_render's bodies (resolved in the game's library: they are above ee_sim)
}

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

pub(super) enum Section {
    Air(u32),
    Rts,
    Active,
    Group(u32),
    Statistics,
    Civilization,
    CivilizationFile,
    Events,
}

/// Groups and air traffic may resolve other units. Release the player borrow before dispatch.
pub(super) fn transfer(p: u64, file: SaveFile, section: Section, save: bool) -> i32 {
    let (f, major, minor) = (file.file as *mut c_void, file.major, file.minor);
    if p == 0 || f.is_null() {
        return 0;
    }
    use crate::units::player::{with_player, with_player_mut};
    match section {
        Section::Air(index) => {
            let id = with_player(p, |pl| pl.objects.mAirTraffic[index as usize]).flatten().expect("player air traffic");
            if save {
                let snapshot = crate::units::atc::with_atc(id, Clone::clone).expect("live air traffic");
                crate::units::atc_save::save(
                    &snapshot,
                    &mut crate::units::player_save::SaveCtx(file.file),
                    &mut unit_id,
                )
            } else {
                let mut loaded = crate::units::atc::EeUnitsAtc::default();
                let rc = crate::units::atc_save::load(&mut loaded, &mut crate::units::player_save::SaveCtx(file.file));
                crate::units::atc::AtcRef::new(id).with(|atc| *atc = loaded);
                rc
            }
        }
        Section::Rts => {
            if save {
                ee_units_rts_player_save(p, file);
            } else {
                ee_units_rts_player_load(p, file);
            }
            0
        }
        Section::Active | Section::Group(_) => {
            let g = with_player(p, |pl| {
                if let Section::Group(i) = section {
                    pl.objects.mGroups[i as usize].cast()
                } else {
                    pl.objects.mActiveGroup.cast()
                }
            })
            .expect("group owner");
            crate::units::group_host::ee_units_group_file(g, save, f)
        }
        _ => with_player_mut(p, |pl| match section {
            Section::Statistics => {
                ee_units_statistics_file(
                    &mut pl.statistics,
                    &mut pl.stats_store,
                    crate::units::player_save::SaveCtx::from_ptr(f),
                    save,
                );
                0
            }
            Section::Civilization if save => pl.civilization.save(&mut ee_base::fs::CppFile(f)),
            Section::Civilization => pl.civilization.load(major, minor, &mut ee_base::fs::CppFile(f)),
            Section::CivilizationFile if save => pl.names.mCivilizationFile.save(&mut ee_base::fs::CppFile(f)),
            Section::CivilizationFile => pl.names.mCivilizationFile.load(&mut ee_base::fs::CppFile(f)),
            Section::Events => crate::units::player_events::ee_units_events_file(
                &mut pl.events,
                &mut crate::units::player_save::SaveCtx(file.file),
                save,
            ),
            _ => unreachable!(),
        })
        .unwrap_or(0),
    }
}

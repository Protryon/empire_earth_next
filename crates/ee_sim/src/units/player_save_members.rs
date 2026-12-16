//! `EEPlayer::Load`'s and `Save`'s member objects (the player/tech lane, round 11: were `EEPlayerSaveOperation`'s
//! cases in EEPlayer.cpp): the statistics (`mSavedGroups`: the name, then the series), the air traffic, the active
//! and hot-key groups, the civilization, the civilization file's name, the event list and a patrol group's load, each
//! a call of its Rust body over the saved game's `FSFile` and its primitives (`EESavePrimitive`). Also the base
//! player's parts (`RTSPlayer::Load`/`Save`, rts_player_save.rs): the colour (the shade from it), the name, the
//! pending units and the units' save.

use std::ffi::c_void;

use crate::units::player_save::SaveFile;
use crate::units::rts_player_save::{ee_units_rts_player_load, ee_units_rts_player_save};

/// `EEPlayerStatistics::Load` (`save` false) or `Save` of `s` / `stats` over `file`: the name, then the series and
/// the end time; the first error.
pub fn ee_units_statistics_file(
    s: &mut crate::units::player_stats::EeUnitsPlayerStatistics,
    stats: &mut crate::units::player_stats::EeUnitsPlayerStats,
    mut file: crate::units::player_save::SaveCtx,
    save: bool,
) -> i32 {
    let f = file.as_ptr();
    let mut cpp_file = unsafe { ee_base::fs::CppFile::from_raw(f) };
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
    Statistics,
    Civilization,
    CivilizationFile,
    Events,
}

pub(super) enum External {
    Rts,
    Active,
    Group(u32),
}

/// Unit and group transfers may re-enter the simulation.
pub(super) fn transfer_external(
    owner: &dyn crate::world::game_hooks::GameWorld,
    p: u64,
    file: SaveFile,
    section: External,
    save: bool,
) -> i32 {
    let f = super::player_save::SaveCtx(file.file).as_ptr::<c_void>();
    if p == 0 || f.is_null() {
        return 0;
    }
    match section {
        External::Rts => {
            if save {
                ee_units_rts_player_save(owner, p, file);
            } else {
                ee_units_rts_player_load(owner, p, file);
            }
            0
        }
        External::Active | External::Group(_) => {
            let g = owner.inspect(|w| {
                let pl = w.player_by_handle(p).expect("group owner");
                if let External::Group(i) = section {
                    pl.objects.mGroups[i as usize].cast()
                } else {
                    pl.objects.mActiveGroup.cast()
                }
            });
            crate::units::group_host::ee_units_group_file(owner, g, save, f)
        }
    }
}

/// These records use only file primitives and the borrowed World.
pub(super) fn transfer(w: &mut crate::World, p: u64, file: SaveFile, section: Section, save: bool) -> i32 {
    let (f, major, minor) = (super::player_save::SaveCtx(file.file).as_ptr::<c_void>(), file.major, file.minor);
    if p == 0 || f.is_null() {
        return 0;
    }
    match section {
        Section::Air(index) => {
            if save {
                use super::player::PlayerQuery;
                super::atc_save::AirTraffic(index as usize)
                    .read(w, p)
                    .save(&mut crate::units::player_save::SaveCtx(file.file))
            } else {
                let mut loaded = crate::units::atc::EeUnitsAtc::default();
                let rc = crate::units::atc_save::load(&mut loaded, &mut crate::units::player_save::SaveCtx(file.file));
                use super::player::PlayerMutation;
                // Only primitive reads precede this commit. Publish the
                // successfully loaded prefix even on a truncated file.
                let id = w
                    .player_by_handle(p)
                    .and_then(|pl| pl.objects.mAirTraffic[index as usize])
                    .expect("player air traffic");
                super::atc::RestoreControl(id, loaded).apply_in(w);
                rc
            }
        }
        _ => {
            let Some(pl) = w.player_by_handle_mut(p) else { return 0 };
            match section {
                Section::Statistics => {
                    ee_units_statistics_file(
                        &mut pl.statistics,
                        &mut pl.stats_store,
                        crate::units::player_save::SaveCtx::from_ptr(f),
                        save,
                    );
                    0
                }
                Section::Civilization if save => {
                    pl.civilization.save(&mut unsafe { ee_base::fs::CppFile::from_raw(f) })
                }
                Section::Civilization => {
                    pl.civilization.load(major, minor, &mut unsafe { ee_base::fs::CppFile::from_raw(f) })
                }
                Section::CivilizationFile if save => {
                    pl.names.mCivilizationFile.save(&mut unsafe { ee_base::fs::CppFile::from_raw(f) })
                }
                Section::CivilizationFile => {
                    pl.names.mCivilizationFile.load(&mut unsafe { ee_base::fs::CppFile::from_raw(f) })
                }
                Section::Events => crate::units::player_events::ee_units_events_file(
                    &mut pl.events,
                    &mut crate::units::player_save::SaveCtx(file.file),
                    save,
                ),
                _ => unreachable!(),
            }
        }
    }
}

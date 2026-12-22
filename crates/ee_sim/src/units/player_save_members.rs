//! `EEPlayer::Load`'s and `Save`'s member objects (the player/tech lane, round 11: were `EEPlayerSaveOperation`'s
//! cases in EEPlayer.cpp): the statistics (`mSavedGroups`: the name, then the series), the air traffic, the active
//! and hot-key groups, the civilization, the civilization file's name, the event list and a patrol group's load, each
//! a call of its Rust body over the saved game's `FSFile` and its primitives (`EESavePrimitive`). Also the base
//! player's parts (`RTSPlayer::Load`/`Save`, rts_player_save.rs): the colour (the shade from it), the name, the
//! pending units and the units' save.

use crate::ids::PlayerHandle;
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
    let mut handle = file.file();
    let name = if save { s.mName.save(&mut handle) } else { s.mName.load(&mut handle) };
    if let Err(e) = name {
        // the name's error joins the series' status numbers
        e.code()
    } else if save {
        crate::units::player_stats::save(stats, s.mEndTime, &mut file)
    } else {
        crate::units::player_stats::load(stats, &mut s.mEndTime, &mut file)
    }
}

pub(super) enum Section {
    Active,
    Group(u32),
    Air(u32),
    Statistics,
    Civilization,
    CivilizationFile,
    Events,
}

/// RTS unit transfers enter the simulation to load and repair each unit.
pub fn transfer_rts(
    owner: &dyn crate::world::game_hooks::GameWorld,
    p: PlayerHandle,
    file: SaveFile,
    save: bool,
    sim_world: &mut crate::World,
) -> i32 {
    if !file.file.is_null() {
        if save {
            ee_units_rts_player_save(owner, p, file, sim_world);
        } else {
            ee_units_rts_player_load(owner, p, file, sim_world);
        }
    }
    0
}

/// These records use only file primitives and the borrowed World.
pub(super) fn transfer(w: &mut crate::World, p: PlayerHandle, file: SaveFile, section: Section, save: bool) -> i32 {
    let (f, major, minor) = (file.file, file.major, file.minor);
    if f.is_null() {
        return 0;
    }
    match section {
        Section::Active | Section::Group(_) => {
            let pl = w.player_by_handle(p).expect("group owner");
            let group = if let Section::Group(i) = section {
                pl.objects.mGroups[i as usize].expect("saved group")
            } else {
                pl.objects.mActiveGroup.expect("active group")
            };
            let mut file = super::player_save::SaveCtx::of(f);
            if save {
                super::group_obj::save(w, w, group, &mut file)
            } else {
                super::group_obj::load(w, group, &mut file)
            }
        }
        Section::Air(index) => {
            if save {
                use super::player::PlayerQuery;
                super::atc_save::AirTraffic(index as usize)
                    .read(w, Some(p))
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
                        crate::units::player_save::SaveCtx::of(f),
                        save,
                    );
                    0
                }
                Section::Civilization | Section::CivilizationFile => {
                    let result = match section {
                        Section::Civilization if save => pl.civilization.save(&mut { f }),
                        Section::Civilization => pl.civilization.load(major, minor, &mut { f }),
                        Section::CivilizationFile if save => pl.names.mCivilizationFile.save(&mut { f }),
                        _ => pl.names.mCivilizationFile.load(&mut { f }),
                    };
                    // the player archive keeps the file's status as a number
                    result.err().map_or(0, ee_base::fs::Error::code)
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

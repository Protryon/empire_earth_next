//! EEWorld::RecordStatistics (game core round 10): the post-game history's fields, the players as ee_sim app
//! statistics.rs reads them, its scores, top-ups, order and play times, then the records filled. The C++ calls and
//! members are EEWorld.cpp's EECore10OpE3 cases (p: the world); the history and its records are stats_history.rs's.

use std::ffi::{c_long, c_ulong, c_void};

use ee_sim::app::statistics_ffi::{
    ee_app_record_statistics, EeAppStatsHost, EeAppStatsPlayer, EeAppStatsRecord, EeAppStatsWorld,
};

use ee_sim::units::player_stats::{
    EeUnitsStatsRecordTail, EE_UNITS_STATS_EDITOR, EE_UNITS_STATS_LOADING, EE_UNITS_STATS_SHUTDOWN,
};

use super::preferences::get_text;
use super::stats_history::{self, StatsRecord};
use super::{global_objects as gobj, h, pa, ptr, Owned, O, P};

/// The record's name suffix (the C++'s `sprintf(" #%ld")`; none for 0).
pub fn world_stats_suffix(suffix: c_long) -> String {
    if suffix != 0 {
        format!(" #{suffix}")
    } else {
        String::new()
    }
}

// the statistics' C++ calls (statistics.rs's host): the physics random draw, a player's statistics Set and resources
unsafe extern "C" fn random(_: *mut c_void, low: f32, high: f32) -> f32 {
    crate::gamecpp::gameops_direct::phys_random_range_f(0, &[], &[low, high]) as f32
}

unsafe extern "C" fn set(_: *mut c_void, slot: u32, series: c_long, value: c_long) {
    h(O::WsStatsSet, 0, &[slot as i64, series as i64, value as i64]);
}

unsafe extern "C" fn cap(_: *mut c_void, slot: u32, resource: u32) -> c_long {
    // SAFETY: the world's player `slot`'s record
    unsafe { (*super::records::pl_saved(super::records::g_player(slot as usize))).mResourceCaps[resource as usize] }
}

unsafe extern "C" fn set_cap(_: *mut c_void, slot: u32, resource: u32, value: c_long) {
    // SAFETY: as cap
    unsafe {
        (*super::records::pl_saved(super::records::g_player(slot as usize))).mResourceCaps[resource as usize] = value
    };
}

/// `EEPlayerStatistics::Record`'s gate: a shutdown, a saved game loading, the scenario editor outside the game
/// screen.
fn record_flags(w: P) -> u32 {
    if ee_base::util::system::ee_util_shutdown_in_progress() {
        EE_UNITS_STATS_SHUTDOWN
    } else if crate::gamecpp::records::world(w).mLoadingSavedGame {
        EE_UNITS_STATS_LOADING
    } else if (crate::gamecpp::records::ui_manager().mInScenarioEditor as i64) != 0
        && !crate::gamecpp::records::world(w).mGameScreenActive
    {
        EE_UNITS_STATS_EDITOR
    } else {
        0
    }
}

/// The record of the player in the world's slot `slot` (`mPlayers[slot]`), `o` its place's scores and flags.
fn record_of(w: P, o: &EeAppStatsRecord, history_end_time: c_long) -> StatsRecord {
    let pl = crate::gamecpp::records::world_player(w, o.slot as usize);
    let statistics = ee_sim::units::player_objects::statistics_of(pl as u64);
    // SAFETY: the player's saved numbers and colour, copied; its live series
    let (saved, color, series) =
        unsafe { (*crate::gamecpp::records::pl_saved(pl), super::pcolor(pl), (*(*statistics).mStats).clone()) };
    // SAFETY: the player's live statistics (its record at its address)
    let statistics_end_time = unsafe { (*statistics).mEndTime };
    let id = h(O::RoPlayerId, pl, &[]) as c_ulong;
    let options = super::records::world_options_ptr(w);
    let mut name = get_text(crate::gamecpp::player_name(pl), true);
    name.extend_from_slice(world_stats_suffix(o.suffix).as_bytes());
    let mut resources = [0; 7];
    for r in 2..7 {
        resources[r] = saved.mResourceCaps[r] as c_ulong;
    }
    StatsRecord {
        statistics: series,
        statistics_end_time,
        name,
        name_suffix: Vec::new(),
        tail: EeUnitsStatsRecordTail {
            color,
            result: saved.mGameResult as c_long,
            // SAFETY: the options' slot of the player, its plain members
            team: if id > 0 {
                unsafe { (*super::records::opt_player_fields(gobj::opt_slot(options, id as u32 - 1))).mTeam }
            } else {
                0
            },
            end_time: if statistics_end_time != 0 { statistics_end_time } else { history_end_time as c_ulong },
            resources,
            score: o.score as c_ulong,
            economy_score: o.economy_score as c_ulong,
            epoch_score: o.epoch_score as c_ulong,
            military_score: o.military_score as c_ulong,
            tech_score: o.tech_score as c_ulong,
            slot: super::message::prts(pl).mSlot,
            is_local: o.is_local,
            is_human: o.is_human,
        },
    }
}

/// EEWorld::RecordStatistics on `world`.
#[no_mangle]
pub extern "C" fn ee_gamecpp_world_record_statistics(world: P) {
    let w = world;
    let options = super::records::world_options_ptr(w);
    // SAFETY: the options' plain members, copied
    let fields = unsafe { *super::records::opt_fields(options) };
    let campaign = !super::wstr::bytes(options + gobj::OPT_CAMPAIGN_NAME).is_empty() && fields.mCampaignChecksum > 0;
    let scenario = fields.mIsScenarioGame || campaign;
    let end_time = (crate::gamecpp::records::g_physics_saved().mGameTime as i64) as c_long;
    let world = crate::gamecpp::records::world(w);
    let (start_time, victory_enabled, teams_locked) = (world.mStartTime, world.mVictoryEnabled, world.mTeamsLocked);
    let tile_count =
        crate::gamecpp::map::ee_gamecpp_map_tile_count(crate::gamecpp::records::world_rts(w).mMap.cast()) as c_long;
    let campaign_name = if campaign { Some(get_text(options + gobj::OPT_CAMPAIGN_NAME, true)) } else { None };
    stats_history::with(|s| {
        s.tail.start_time = start_time;
        s.tail.tile_count = tile_count;
        s.tail.victory_enabled = victory_enabled;
        s.tail.teams_locked = teams_locked;
        s.tail.is_scenario = scenario;
        s.tail.is_campaign = campaign;
        s.tail.end_time = end_time;
        if let Some(name) = campaign_name {
            s.campaign_name = name;
        }
    });
    let default_name = Owned::new(O::StrNew, O::StrFree);
    h(O::StrComputerName, default_name.0, &[]);
    let count = super::records::world_rts(w).mNumPlayers as usize;
    let mut players: Vec<EeAppStatsPlayer> = (0..count)
        .map(|_| EeAppStatsPlayer {
            id: 0,
            human: false,
            default_name: false,
            observer: false,
            disconnected: false,
            result: 0,
            stats: std::ptr::null_mut(),
        })
        .collect();
    for (i, player) in players.iter_mut().enumerate() {
        h(O::WsPlayer, w, &[i as i64, pa(default_name.0), ptr(player)]);
    }
    let mut stats_world = EeAppStatsWorld {
        current: super::records::world(w).mCurrentPlayer,
        is_scenario: scenario,
        end_time,
        ..Default::default()
    };
    for r in 0..5 {
        // SAFETY: the world's options record
        let level = unsafe { (*super::records::world_options_at(w)).mResources } as usize;
        stats_world.base[r] = super::app_direct::resource_level_amount(level, r) as c_long;
        stats_world.level[r] = stats_world.base[r];
    }
    let host = EeAppStatsHost { ctx: std::ptr::null_mut(), random, set, cap, set_cap };
    let mut order = vec![EeAppStatsRecord::default(); players.len()];
    let mut current: c_long = -1;
    let mut scenario_after = scenario;
    // SAFETY: the players, the host and the order live through the call; the order holds `order.len()` records
    let n = unsafe {
        ee_app_record_statistics(
            &stats_world,
            players.as_ptr(),
            players.len(),
            &host,
            order.as_mut_ptr(),
            order.len(),
            &mut current,
            &mut scenario_after,
        )
    };
    let mut records: Vec<StatsRecord> = order.iter().take(n).map(|o| record_of(w, o, end_time)).collect();
    let (time, flags) = ((crate::gamecpp::records::g_physics_saved().mGameTime as i64) as c_ulong, record_flags(w));
    for (record, o) in records.iter_mut().zip(&order) {
        if o.has_play_time {
            record.statistics.set(0x18, o.play_time as c_ulong, time, flags);
        }
    }
    stats_history::with(|s| {
        s.records = records;
        if current >= 0 {
            s.tail.current_record_index = current;
        }
        s.tail.is_scenario = scenario_after;
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_suffix_is_a_number_after_a_hash_or_nothing() {
        assert_eq!(world_stats_suffix(0), "");
        assert_eq!(world_stats_suffix(2), " #2");
        assert_eq!(world_stats_suffix(-1), " #-1");
    }
}

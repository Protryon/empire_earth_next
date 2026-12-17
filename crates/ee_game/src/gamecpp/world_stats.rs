//! Presentation inputs and storage for post-game history. The session owns
//! score calculation, resource changes and the physics random stream.

use ee_sim::app::statistics::{ArchiveSettings, PlayerScore, ScoreSettings, ScoreSheet};
use ee_sim::units::player::with_player_in;
use ee_sim::units::player_stats::{EE_UNITS_STATS_EDITOR, EE_UNITS_STATS_LOADING, EE_UNITS_STATS_SHUTDOWN};

use super::preferences::get_text;
use super::stats_history::{self, StatsRecord};
use super::{global_objects as gobj, P};

/// A HUD or trigger read before the player has a statistics record yields zero.
pub(crate) fn player_last(owner: &dyn ee_sim::world::game_hooks::GameWorld, player: P, series: usize) -> u32 {
    if player == 0 {
        return 0;
    }
    owner.inspect(|w| with_player_in(w, player as u64, |pl| pl.stats_store.last(series))).unwrap_or_default()
}

/// The record's name suffix (the C++'s `sprintf(" #%ld")`; none for 0).
pub fn world_stats_suffix(suffix: i32) -> String {
    if suffix != 0 {
        format!(" #{suffix}")
    } else {
        String::new()
    }
}

/// `EEPlayerStatistics::Record`'s gate: a shutdown, a saved game loading, the scenario editor outside the game
/// screen.
fn record_flags(w: P) -> u32 {
    if ee_base::util::system::shutdown_in_progress() {
        EE_UNITS_STATS_SHUTDOWN
    } else if crate::gamecpp::records::world(w).mLoadingSavedGame {
        EE_UNITS_STATS_LOADING
    } else if crate::screens::ui_objects::in_scenario_editor() && !crate::gamecpp::records::world(w).mGameScreenActive {
        EE_UNITS_STATS_EDITOR
    } else {
        0
    }
}

fn record_of(mut player: PlayerScore) -> StatsRecord {
    player.name.extend_from_slice(world_stats_suffix(player.suffix.unwrap_or(0)).as_bytes());
    StatsRecord {
        statistics: player.statistics,
        statistics_end_time: player.statistics_end_time,
        name: player.name,
        name_suffix: Vec::new(),
        tail: player.tail,
    }
}

/// Preserve the RTS slot order during world replacement, including any
/// registered players that are waiting to be installed in the arena.
fn roster(w: P, count: usize) -> Vec<u64> {
    (0..count).map(|i| super::records::world_player(w, i) as u64).collect()
}

pub fn ee_gamecpp_world_record_statistics(owner: &dyn ee_sim::world::game_hooks::GameWorld, w: P) {
    let options = super::records::world_options_ptr(w);
    // SAFETY: the options' plain members, copied
    let fields = *super::records::opt_mut(options);
    let campaign = !super::wstr::bytes(options + gobj::OPT_CAMPAIGN_NAME).is_empty() && fields.mCampaignChecksum > 0;
    let scenario = fields.mIsScenarioGame || campaign;
    let world = crate::gamecpp::records::world(w);
    let (start_time, victory_enabled, teams_locked) = (world.mStartTime, world.mVictoryEnabled, world.mTeamsLocked);
    let tile_count = crate::gamecpp::map::map_tile_count(crate::gamecpp::records::world_rts(w).mMap as P) as i32;
    let campaign_name = if campaign { Some(get_text(options + gobj::OPT_CAMPAIGN_NAME, true)) } else { None };
    stats_history::with(|s| {
        s.tail.start_time = start_time;
        s.tail.tile_count = tile_count;
        s.tail.victory_enabled = victory_enabled;
        s.tail.teams_locked = teams_locked;
        s.tail.is_scenario = scenario;
        s.tail.is_campaign = campaign;
        if let Some(name) = campaign_name {
            s.campaign_name = name;
        }
    });
    let default_name = super::OwnedPtr::new(super::str_new(), super::str_free);
    super::wstr::resource(default_name.0, ee_base::string_ids::IDS_COMPUTER as i64);
    let default_text = super::wstr::c_string(default_name.0);
    let count = super::records::world_rts(w).mNumPlayers as usize;
    let settings = ScoreSettings {
        current: super::records::world(w).mCurrentPlayer,
        is_scenario: scenario,
        starting_resources: ee_data::tables::starting_resources(fields.mResources as usize)
            .map_or([0; 5], |row| row.mAmounts),
        default_name: default_text.as_ref().map(|text| text.as_bytes()),
        flags: record_flags(w),
    };
    let players = roster(w, count);
    let sheet = owner.inspect(|arena| ScoreSheet::capture(arena, &players, settings));
    stats_history::with(|s| s.tail.end_time = sheet.end_time());
    let scores = sheet.calculate();
    let players = roster(w, count);
    let archive = ArchiveSettings {
        teams: std::array::from_fn(|i| super::records::opt_player_mut(gobj::opt_slot(options, i as u32)).mTeam),
        flags: record_flags(w),
    };
    let result = owner.update(|arena| scores.publish(arena, &players, archive));
    let records = result.records.into_iter().map(record_of).collect();
    stats_history::with(|s| {
        s.records = records;
        if let Some(current) = result.current_index {
            s.tail.current_record_index = current as i32;
        }
        s.tail.is_scenario = result.is_scenario;
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn absent_players_have_no_statistics() {
        assert_eq!(super::player_last(crate::sim_world::cell(), 0, 5), 0);
    }

    #[test]
    fn the_suffix_is_a_number_after_a_hash_or_nothing() {
        assert_eq!(world_stats_suffix(0), "");
        assert_eq!(world_stats_suffix(2), " #2");
        assert_eq!(world_stats_suffix(-1), " #-1");
    }
}

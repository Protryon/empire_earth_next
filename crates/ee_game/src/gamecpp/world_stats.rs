//! Presentation inputs and storage for post-game history. The session owns
//! score calculation, resource changes and the physics random stream.

use ee_sim::app::statistics::{ArchiveSettings, PlayerScore, ScoreSettings, ScoreSheet};
use ee_sim::units::player::with_player_in;
use ee_sim::units::player_stats::RecordContext;

use super::preferences::get_text;
use super::stats_history::{self, StatsRecord};
use super::{global_objects as gobj, P};

/// Sample related series from the same player record. Missing players
/// and series have initial value zero.
pub(crate) fn player_last<const N: usize>(
    _owner: &dyn ee_sim::world::game_hooks::GameWorld,
    player: P,
    series: [usize; N],
    sim_world: &ee_sim::World,
) -> [u32; N] {
    if player == 0 {
        return [0; N];
    }
    with_player_in(sim_world, player as u64, |pl| series.map(|index| pl.stats_store.last(index))).unwrap_or([0; N])
}

/// The record's name suffix (the C++'s `sprintf(" #%ld")`; none for 0).
pub fn world_stats_suffix(suffix: i32) -> String {
    if suffix != 0 {
        format!(" #{suffix}")
    } else {
        String::new()
    }
}

pub(crate) fn record_context(sim_world: &ee_sim::World) -> RecordContext {
    let world = super::records::world_fields(&sim_world.shared);
    RecordContext {
        shutdown: ee_base::util::system::shutdown_in_progress(),
        loading: world.mLoadingSavedGame,
        editor: crate::ui_runtime::ui_objects::in_scenario_editor(),
        game_screen_active: world.mGameScreenActive,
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
fn roster(_w: P, count: usize, sim_world: &ee_sim::World) -> Vec<u64> {
    (0..count).map(|i| super::records::player_at(&sim_world.shared, i) as u64).collect()
}

pub fn ee_gamecpp_world_record_statistics(
    _owner: &dyn ee_sim::world::game_hooks::GameWorld,
    w: P,
    random: &ee_base::random::RandomStream,
    sim_world: &mut ee_sim::World,
) {
    let options = super::records::world_options_ptr(w);
    // SAFETY: the options' plain members, copied
    let fields = crate::gamecpp::records::options(options);
    let campaign = !super::wstr::bytes(options + gobj::OPT_CAMPAIGN_NAME).is_empty() && fields.mCampaignChecksum > 0;
    let scenario = fields.mIsScenarioGame || campaign;
    let world = crate::gamecpp::records::world_fields(&sim_world.shared);
    let (start_time, victory_enabled, teams_locked) = (world.mStartTime, world.mVictoryEnabled, world.mTeamsLocked);
    let tile_count =
        crate::gamecpp::map::map_tile_count(crate::gamecpp::records::world_rts(&sim_world.shared).mMap as P) as i32;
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
    let count = super::records::world_rts(&sim_world.shared).mNumPlayers as usize;
    let settings = ScoreSettings {
        current: super::records::world_fields(&sim_world.shared).mCurrentPlayer,
        is_scenario: scenario,
        starting_resources: ee_data::tables::starting_resources(fields.mResources as usize)
            .map_or([0; 5], |row| row.mAmounts),
        default_name: default_text.as_ref().map(|text| text.as_bytes()),
        recording: record_context(sim_world),
    };
    let players = roster(w, count, sim_world);
    let sheet = {
        let arena = &*sim_world;
        ScoreSheet::capture(arena, &players, settings, random)
    };
    stats_history::with(|s| s.tail.end_time = sheet.end_time());
    let scores = sheet.calculate();
    let players = roster(w, count, sim_world);
    let archive = ArchiveSettings {
        teams: std::array::from_fn(|i| {
            crate::gamecpp::records::options_player(gobj::opt_slot(options, i as u32)).mTeam
        }),
        recording: record_context(sim_world),
    };
    let result = {
        let arena = &mut *sim_world;
        scores.publish(arena, &players, archive)
    };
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
        let sim_world = &mut ee_sim::World::new();
        assert_eq!(super::player_last(crate::sim_world::cell(), 0, [5], sim_world), [0]);
    }

    #[test]
    fn statistics_reports_keep_series_order_and_zero_for_a_foreign_session() {
        use ee_sim::world::game_hooks::WorldStore;
        let mut world = ee_sim::World::new();
        let mut player = Box::new(ee_sim::world::Player::new());
        player.stats_store.set(0x15, 9, 1, 0);
        player.stats_store.set(0x14, 7, 1, 0);
        let handle = player.as_handle() as usize;
        world.set_player(ee_sim::ids::PlayerId::new(1).unwrap(), player);
        let owner = WorldStore::new(world);
        assert_eq!(
            (&owner as &dyn ee_sim::world::game_hooks::GameWorld).update(|sim_world| super::player_last(
                &owner,
                handle,
                [0x14, 0x15],
                sim_world
            )),
            [7, 9]
        );
        let other = WorldStore::new(ee_sim::World::new());
        assert_eq!(
            (&other as &dyn ee_sim::world::game_hooks::GameWorld).update(|sim_world| super::player_last(
                &other,
                handle,
                [0x14, 0x15],
                sim_world
            )),
            [0, 0]
        );
    }

    #[test]
    fn the_suffix_is_a_number_after_a_hash_or_nothing() {
        assert_eq!(world_stats_suffix(0), "");
        assert_eq!(world_stats_suffix(2), " #2");
        assert_eq!(world_stats_suffix(-1), " #-1");
    }
}

//! Presentation inputs and storage for post-game history. The session owns
//! score calculation, resource changes and the physics random stream.

use ee_sim::app::statistics::{ArchiveSettings, ArchivedPlayer, PlayerScore, ScoreSettings, ScoreSheet, StatsHistory};
use ee_sim::ids::{PlayerHandle, PlayerKey};
use ee_sim::units::player::with_player_in;
use ee_sim::units::player_stats::RecordContext;
use ee_sim::units::player_stats::Statistic;

/// Sample related series from the same player record. Missing players
/// and series have initial value zero.
pub(crate) fn player_last<const N: usize>(
    _owner: &dyn ee_sim::world::game_hooks::GameWorld,
    player: impl PlayerKey,
    series: [Statistic; N],
    sim_world: &ee_sim::World,
) -> [u32; N] {
    with_player_in(sim_world, player.key(), |pl| series.map(|index| pl.stats_store.last(index))).unwrap_or([0; N])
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
    let world = sim_world.world_record;
    RecordContext {
        shutdown: sim_world.shared.shutting_down(),
        loading: world.loading_saved_game,
        editor: crate::ui_runtime::ui_objects::in_scenario_editor(),
        game_screen_active: world.game_screen_active,
    }
}

/// The record's whole name: a computer that the game named goes by "<AI> (<difficulty>) #<n>".
fn record_name(mut name: Vec<u8>, difficulty: Option<Vec<u8>>, suffix: Option<i32>) -> Vec<u8> {
    if let Some(difficulty) = difficulty {
        name.extend([b" (", &difficulty[..], b")"].concat());
    }
    name.extend_from_slice(world_stats_suffix(suffix.unwrap_or(0)).as_bytes());
    name
}

/// `difficulty` names a difficulty by its index.
pub(crate) fn record_of(player: PlayerScore, difficulty: impl Fn(u8) -> Option<Vec<u8>>) -> ArchivedPlayer {
    ArchivedPlayer {
        statistics: player.statistics,
        statistics_end_time: player.statistics_end_time,
        name: record_name(player.name, player.difficulty.and_then(difficulty), player.suffix),
        name_suffix: Vec::new(),
        tail: player.tail,
    }
}

/// Preserve the RTS slot order during world replacement, including any
/// registered players that are waiting to be installed in the arena.
fn roster(count: usize, sim_world: &ee_sim::World) -> Vec<Option<PlayerHandle>> {
    (0..count).map(|i| super::records::player_in(sim_world, i)).collect()
}

/// Publish a complete summary in one replacement. Any open UI reader
/// retains the previous result, including its original series and names.
pub(crate) fn record_statistics(sim_world: &mut ee_sim::World) {
    let options = &sim_world.game_options;
    let fields = options.fields;
    let campaign = options.is_campaign();
    let campaign_name = campaign.then(|| options.campaign_name.bytes_vec());
    let teams = options.players.each_ref().map(|player| player.fields.team);
    let scenario = fields.is_scenario_game || campaign;
    let world = sim_world.world_record;
    let (start_time, victory_enabled, teams_locked) = (world.start_time, world.victory_enabled, world.teams_locked);
    let tile_count =
        crate::gamecpp::map::map_tile_count(sim_world.rts_record.map.expect("installed map"), sim_world) as i32;
    let default_name = super::wstr::text(ee_base::string_ids::IDS_COMPUTER);
    let count = sim_world.rts_record.num_players as usize;
    let settings = ScoreSettings {
        current: sim_world.world_record.current_player,
        is_scenario: scenario,
        starting_resources: super::database::data()
            .starting_resources(fields.resources as usize)
            .map_or([0; 5], |row| row.amounts),
        default_name: Some(&default_name),
        recording: record_context(sim_world),
    };
    let players = roster(count, sim_world);
    let sheet = ScoreSheet::capture(sim_world, &players, settings);
    let end_time = sheet.end_time();
    let scores = sheet.calculate(sim_world);
    let players = roster(count, sim_world);
    let archive = ArchiveSettings { teams, recording: record_context(sim_world) };
    let result = scores.publish(sim_world, &players, archive);
    let data = super::database::data();
    let difficulty = |index: u8| {
        let row = data.rules.game_options.difficulties.get(usize::from(index))?;
        Some(super::wstr::text(row.name_id as u32))
    };
    let records = result.records.into_iter().map(|player| record_of(player, difficulty)).collect();
    let previous = &sim_world.stats_history;
    sim_world.stats_history = std::sync::Arc::new(StatsHistory {
        records,
        campaign_name: campaign_name.unwrap_or_else(|| previous.campaign_name.clone()),
        tail: ee_sim::units::player_stats::EeUnitsStatsHistoryTail {
            start_time,
            end_time,
            current_record_index: result.current_index.map_or(previous.tail.current_record_index, |idx| idx as i32),
            tile_count,
            victory_enabled,
            teams_locked,
            is_scenario: result.is_scenario,
            is_campaign: campaign,
        },
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn absent_players_have_no_statistics() {
        let sim_world = &mut ee_sim::World::new();
        assert_eq!(
            super::player_last(crate::sim_world::cell(), None::<PlayerHandle>, [Statistic::Conversions], sim_world),
            [0]
        );
    }

    #[test]
    fn statistics_reports_keep_series_order_and_zero_for_a_foreign_session() {
        use ee_sim::world::game_hooks::WorldStore;
        let mut world = ee_sim::World::new();
        let mut player = Box::new(ee_sim::world::Player::new());
        player.stats_store.set(Statistic::MouseClicks, 9, 1, ee_sim::units::player_stats::Recording::On);
        player.stats_store.set(Statistic::HotKeys, 7, 1, ee_sim::units::player_stats::Recording::On);
        let handle = world.name_player(&mut player);
        world.set_player(ee_sim::ids::PlayerId::new(1).unwrap(), player);
        let owner = WorldStore::new(world);
        assert_eq!(
            (&owner as &dyn ee_sim::world::game_hooks::GameWorld).update(|sim_world| super::player_last(
                &owner,
                handle,
                [Statistic::HotKeys, Statistic::MouseClicks],
                sim_world
            )),
            [7, 9]
        );
        let other = WorldStore::new(ee_sim::World::new());
        assert_eq!(
            (&other as &dyn ee_sim::world::game_hooks::GameWorld).update(|sim_world| super::player_last(
                &other,
                handle,
                [Statistic::HotKeys, Statistic::MouseClicks],
                sim_world
            )),
            [0, 0]
        );
    }

    #[test]
    fn a_computer_that_the_game_named_has_its_difficulty_before_its_number() {
        let shown = |difficulty: Option<&[u8]>, suffix| {
            record_name(b"Classic".to_vec(), difficulty.map(<[u8]>::to_vec), suffix)
        };
        assert_eq!(shown(Some(b"Hard"), Some(1)), b"Classic (Hard) #1");
        assert_eq!(shown(None, Some(1)), b"Classic #1");
        assert_eq!(shown(None, None), b"Classic");
    }

    #[test]
    fn the_suffix_is_a_number_after_a_hash_or_nothing() {
        assert_eq!(world_stats_suffix(0), "");
        assert_eq!(world_stats_suffix(2), " #2");
        assert_eq!(world_stats_suffix(-1), " #-1");
    }
}

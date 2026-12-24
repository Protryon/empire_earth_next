//! Typed projections of an archived match for the post-game summary.

use super::post_game::{EeScreensPgsHistory, EeScreensPgsRecord, StatsServer, EPOCHS};
use crate::ui_host::game_cpp::{Cpp, EeScreensShimText};
use crate::ui_host::texts_calls::{decrypted, out_text};
use ee_sim::app::statistics::StatsHistory;
use ee_sim::units::player_stats::{EeUnitsStatPoint, STATS_RECORD_CLEAR};

const TERRITORY: usize = 24;
const INCREASES: usize = 15;

/// The stats server's report file in the install directory (0x563108), encrypted.
const REPORT_FILE: &[u8] = b"B7B226CDB7B226CD2C112D1E2C99B50E9C2355F6C48226BEB7B2086D";

/// The stats server of the report file; none without the file or a session.
pub(crate) fn stats_server<C: Cpp + ?Sized>(c: &mut C) -> Option<StatsServer> {
    let file = decrypted(REPORT_FILE);
    let spec = c.spec_new();
    c.spec_set_volume_startup(spec);
    c.tt_spec_installed_directory(spec);
    c.spec_set_file(spec, EeScreensShimText::of(&file));
    if c.tt_spec_fopen_read(spec).is_err() || !c.gv_comms() {
        c.spec_delete(spec);
        return None;
    }
    let address = out_text(|out| c.tt_server_address(spec, out));
    c.spec_close(spec);
    c.spec_delete(spec);
    // `host\0port`
    let split = address.iter().position(|&byte| byte == 0)?;
    Some(StatsServer::new(&address[..split], &address[split + 1..]))
}

/// The summary displays only the first NUL-terminated field.
pub(crate) fn name(bytes: &[u8]) -> Vec<u8> {
    bytes.split(|&b| b == 0).next().unwrap_or_default().to_vec()
}

pub(crate) fn history(archive: &StatsHistory, levels: [u32; 5]) -> EeScreensPgsHistory {
    let tail = archive.tail;
    EeScreensPgsHistory {
        records: archive.records.len() as u32,
        start_time: tail.start_time,
        end_time: tail.end_time,
        current_record: tail.current_record_index,
        tile_count: tail.tile_count,
        victory_enabled: tail.victory_enabled,
        is_scenario: tail.is_scenario,
        is_campaign: tail.is_campaign,
        // The summary leaves its slot zero when no current player exists.
        current_slot: archive.records.get(tail.current_record_index as usize).map_or(0, |r| r.tail.slot),
        levels,
    }
}

pub(crate) fn series(archive: &StatsHistory, record: usize, index: usize) -> &[EeUnitsStatPoint] {
    archive
        .records
        .get(record)
        .and_then(|player| player.statistics.series.get(index))
        .map_or(&[], |series| series.points.as_slice())
}

/// Read every field and both epoch values from the same archived player.
/// Out-of-range records have cleared metadata and no points.
pub(crate) fn record(archive: &StatsHistory, index: usize) -> EeScreensPgsRecord {
    let player = archive.records.get(index);
    let tail = player.map_or(STATS_RECORD_CLEAR, |player| player.tail);
    let stats = player.map(|player| &player.statistics);
    let epochs = series(archive, index, EPOCHS as usize);
    EeScreensPgsRecord {
        colour: tail.color,
        result: tail.result,
        team: tail.team,
        end_time: tail.end_time,
        resources: tail.resources,
        score: tail.score,
        economy_score: tail.economy_score,
        epoch_score: tail.epoch_score,
        military_score: tail.military_score,
        tech_score: tail.tech_score,
        slot: tail.slot,
        human: tail.is_human,
        values: std::array::from_fn(|i| stats.map_or(0, |s| s.max(i))),
        territory: stats.map_or(0, |s| s.last(TERRITORY)),
        increases: stats.map_or(0, |s| s.count_increases(INCREASES)),
        epoch_points: epochs.len() as u32,
        epoch_second: epochs.get(1).map_or(0, |p| p.value),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui_host::game_cpp::Fake;
    use ee_sim::app::statistics::ArchivedPlayer;
    use std::sync::Arc;

    #[test]
    fn the_stats_server_is_missing_without_its_file_or_a_session() {
        let mut f = Fake::default();
        f.answer("spec_new", &[9]).answer("tt_spec_fopen_read", &[1]);
        assert_eq!(stats_server(&mut f), None);
        assert!(f.calls().ends_with("tt_spec_fopen_read(FileHandle(9))\nspec_delete(FileHandle(9))"));
        let mut f = Fake::default();
        f.answer("spec_new", &[9]).answer("gv_comms", &[1]);
        f.text("tt_server_address", b"h\x0080");
        assert_eq!(stats_server(&mut f), Some(StatsServer { host: b"h".to_vec(), port: 80 }));
        assert!(f
            .calls()
            .contains("tt_server_address(FileHandle(9), out)\nspec_close(FileHandle(9))\nspec_delete(FileHandle(9))"));
        assert!(!decrypted(REPORT_FILE).is_empty());
    }

    #[test]
    fn display_names_stop_at_the_first_nul() {
        assert_eq!(name(b"Roman"), b"Roman");
        assert_eq!(name(b"Ann\0unused"), b"Ann");
        assert!(name(b"").is_empty());
    }

    #[test]
    fn invalid_current_player_and_missing_records_have_distinct_defaults() {
        let mut archive = StatsHistory::default();
        archive.records.resize(3, ArchivedPlayer::default());
        archive.records[2].tail.slot = 5;
        archive.tail.current_record_index = 2;
        let levels = [1, 2, 3, 4, 5];
        let h = history(&archive, levels);
        assert_eq!((h.records, h.current_slot, h.levels), (3, 5, levels));
        assert_eq!(archive.current_slot(), 5);
        for index in [-1, 3] {
            archive.tail.current_record_index = index;
            assert_eq!(history(&archive, levels).current_slot, 0);
            assert_eq!(archive.current_slot(), 0xff);
        }
        let missing = record(&archive, 3);
        assert_eq!((missing.colour, missing.slot, missing.epoch_points), ([1.0; 3], 0xff, 0));
        let gaia = record(&archive, 0);
        assert_eq!((gaia.colour, gaia.slot, gaia.epoch_points, gaia.epoch_second), ([1.0; 3], 0xff, 1, 0));
    }

    #[test]
    fn record_reads_all_maxima_and_the_second_epoch_from_the_same_player() {
        let mut archive = StatsHistory::default();
        let mut player = ArchivedPlayer::default();
        player.tail.result = 1;
        player.tail.resources = [7, 6, 5, 4, 3, 2, 1];
        for (index, series) in player.statistics.series.iter_mut().enumerate() {
            series.max = index as u32 + 9;
        }
        let points = |values: &[u32]| {
            values.iter().enumerate().map(|(i, &value)| EeUnitsStatPoint { time: i as u32, value }).collect()
        };
        player.statistics.series[EPOCHS as usize].points = points(&[2, 4, 7]);
        player.statistics.series[TERRITORY].points = points(&[8, 6]);
        player.statistics.series[INCREASES].points = points(&[2, 4, 3, 7]);
        archive.records.push(player);
        let r = record(&archive, 0);
        assert_eq!(r.values, std::array::from_fn(|i| i as u32 + 9));
        assert_eq!((r.result, r.resources, r.epoch_points, r.epoch_second), (1, [7, 6, 5, 4, 3, 2, 1], 3, 4));
        assert_eq!((r.territory, r.increases), (6, 2));
        assert!(series(&archive, 0, usize::MAX).is_empty());
    }

    #[test]
    fn archived_result_survives_teardown_and_is_isolated_across_worlds_and_new_games() {
        let mut first = ee_sim::World::new();
        let second = ee_sim::World::new();
        let archive = Arc::make_mut(&mut first.stats_history);
        archive.records.push(ArchivedPlayer::default());
        archive.campaign_name = b"Greek".to_vec();
        archive.tail.end_time = 9;
        archive.tail.is_campaign = true;
        first.clear();
        let displayed = first.stats_history.clone();
        first.stats_history = Default::default();
        assert_eq!(displayed.records.len(), 1);
        assert_eq!(displayed.campaign_name, b"Greek");
        assert_eq!(displayed.tail.end_time, 9);
        assert_eq!(*first.stats_history, StatsHistory::default());
        assert_eq!(*second.stats_history, StatsHistory::default());
    }
}

use super::*;
use crate::game_ids::ResourceType;

fn p(value: u32, time: u32) -> EeUnitsStatPoint {
    EeUnitsStatPoint { value, time }
}

#[test]
fn a_clear_leaves_one_zero_point_per_series_and_12_to_16_keep_their_history() {
    let s = EeUnitsPlayerStats::default();
    assert_eq!(s.series.len(), 31);
    for (i, x) in s.series.iter().enumerate() {
        assert_eq!(x.points, vec![p(0, 0)]);
        assert_eq!(x.max, 0);
        assert_eq!(x.keep, (12..=16).contains(&i), "series {i}");
    }
}

#[test]
fn set_replaces_the_last_point_unless_the_series_keeps_its_history() {
    let mut s = EeUnitsPlayerStats::default();
    s.set(Statistic::UnitsKilled, 7, 100, Recording::On);
    s.set(Statistic::UnitsKilled, 5, 200, Recording::On);
    assert_eq!(s.series[3].points, vec![p(5, 200)]);
    assert_eq!(s.max(Statistic::UnitsKilled), 7);
    s.set(Statistic::ArmySize, 7, 100, Recording::On);
    s.set(Statistic::ArmySize, 5, 200, Recording::On);
    assert_eq!(s.series[13].points, vec![p(0, 0), p(7, 100), p(5, 200)]);
    assert_eq!(s.last(Statistic::ArmySize), 5);
    assert_eq!(s.count_increases(Statistic::ArmySize), 1);
}

#[test]
fn the_gate_drops_a_point_while_shutting_down_or_loading_and_most_series_in_the_editor() {
    let mut s = EeUnitsPlayerStats::default();
    s.set(Statistic::UnitsKilled, 7, 1, Recording::ShuttingDown);
    s.set(Statistic::UnitsKilled, 7, 1, Recording::Loading);
    s.set(Statistic::UnitsKilled, 7, 1, Recording::Editor);
    assert_eq!(s.last(Statistic::UnitsKilled), 0);
    s.set(Statistic::Research, 7, 1, Recording::Editor);
    s.set(Statistic::Epoch, 8, 1, Recording::Editor);
    assert_eq!((s.last(Statistic::Research), s.last(Statistic::Epoch)), (7, 8));
    assert_eq!(Statistic::from_number(40), None);
}

#[test]
fn raise_and_lower_move_the_last_value_and_lower_never_below_zero() {
    let mut s = EeUnitsPlayerStats::default();
    s.raise(Statistic::TilesExplored, 3, 10, Recording::On);
    s.raise(Statistic::TilesExplored, 2, 20, Recording::On);
    assert_eq!(s.series[0x18].points, vec![p(5, 20)]);
    s.lower(Statistic::TilesExplored, 6, 30, Recording::On);
    assert_eq!(s.last(Statistic::TilesExplored), 5);
    s.lower(Statistic::TilesExplored, 5, 30, Recording::On);
    assert_eq!(s.series[0x18].points, vec![p(0, 30)]);
    assert_eq!(s.max(Statistic::TilesExplored), 5);
    // a negative amount is the C++ unsigned long's wrap
    s.raise(Statistic::BuildingsLost, (-1i64) as u32, 1, Recording::On);
    assert_eq!(s.last(Statistic::BuildingsLost), u32::MAX);
}

#[test]
fn the_last_value_of_a_series_without_points_is_zero() {
    let mut s = EeUnitsPlayerStats::default();
    s.series[4].points.clear();
    assert_eq!(s.last(Statistic::UnitsLost), 0);
    s.raise(Statistic::UnitsLost, 2, 5, Recording::On);
    assert_eq!(s.series[4].points, vec![p(2, 5)]);
}

#[test]
fn the_epoch_compaction_drops_zeros_and_repeats() {
    let mut s = EeUnitsPlayerStats::default();
    let points = [p(0, 0), p(1, 0), p(1, 50), p(2, 60), p(2, 70), p(0, 80), p(3, 90), p(3, 95)];
    s.series[12].points = points.to_vec();
    s.series[12].max = 3;
    s.compact_epochs();
    // kept: 1 at 50 (differs from the next 2), 2 at 70, 3 at 95 (the last, differs from the kept 2); the starting zero
    // point of the new series stays
    assert_eq!(s.series[12].points, vec![p(0, 0), p(1, 50), p(2, 70), p(3, 95)]);
    assert_eq!(s.series[12].max, 3);
    assert!(s.series[12].keep);
}

#[test]
fn the_compaction_replaces_a_second_kept_point_at_time_zero() {
    let mut s = EeUnitsPlayerStats::default();
    s.series[12].points = vec![p(0, 0), p(1, 0), p(2, 0), p(3, 0)];
    s.compact_epochs();
    // 1 at 0 kept (two points: the zero and it), 2 at 0 replaces it, 3 at 0 (the last) replaces that
    assert_eq!(s.series[12].points, vec![p(0, 0), p(3, 0)]);
    // a single point: unchanged
    let mut t = EeUnitsPlayerStats::default();
    t.series[12].points = vec![p(4, 4)];
    t.compact_epochs();
    assert_eq!(t.series[12].points, vec![p(4, 4)]);
}

/// A file of words: writes append, reads take the next or fail at the end (the old value kept).
use crate::units::save_prim::WordFile as File;
#[test]
fn a_save_loads_back_equal_with_the_history_flags_as_they_were() {
    let mut s = EeUnitsPlayerStats::default();
    s.set(Statistic::ArmySize, 4, 10, Recording::On);
    s.set(Statistic::BuildingsRazed, 9, 11, Recording::On);
    let mut f = File::default();
    assert_eq!(save(&s, 1234, &mut f), Ok(()));
    // the end time, 31, then per series max, flag, count, points
    assert_eq!(&f.words[..2], &[1234, 31]);
    assert_eq!(f.words.len(), 2 + 31 * 3 + 2 * 31 + 2);
    let mut t = EeUnitsPlayerStats::default();
    t.series[2].keep = true;
    let mut end = 0;
    assert_eq!(load(&mut t, &mut end, &mut f), Ok(()));
    assert_eq!(end, 1234);
    assert!(t.series[2].keep, "the saved flag is read and dropped");
    t.series[2].keep = false;
    assert_eq!(t, s);
}

#[test]
fn a_load_past_31_series_reads_into_a_scratch_series_and_a_short_file_stops_it() {
    let mut f = File { words: vec![7, 33], at: 0 };
    for i in 0..33 {
        f.words.extend([i, 1, 1, i * 10, i]);
    }
    let mut t = EeUnitsPlayerStats::default();
    let mut end = 0;
    assert_eq!(load(&mut t, &mut end, &mut f), Ok(()));
    assert_eq!(t.series[30].points, vec![p(300, 30)]);
    assert_eq!(f.at, f.words.len());
    // a file ending inside the points: the read error, the points resized with zeros
    let mut g = File { words: vec![1, 1, 5, 0, 3, 8], at: 0 };
    let mut u = EeUnitsPlayerStats::default();
    assert_eq!(load(&mut u, &mut end, &mut g), Err(ee_base::fs::Error::AlreadyOpen));
    assert_eq!(u.series[0].points, vec![p(8, 0), p(0, 0), p(0, 0)]);
    assert_eq!(u.series[0].max, 5);
}

#[test]
fn an_accumulated_series_copies_points_and_numbers() {
    let mut s = EeUnitsPlayerStats::default();
    s.set(Statistic::Citizens, 3, 100, Recording::On);
    s.raise(Statistic::Citizens, 2, 200, Recording::On);
    s.lower(Statistic::Citizens, 1, 300, Recording::On);
    assert_eq!(s.max(Statistic::Citizens), 5);
    assert_eq!(s.last(Statistic::Citizens), 4);
    assert_eq!(s.count_increases(Statistic::Citizens), 2);
    assert_eq!(s.series[14].points.len(), 4);
    assert!(s.series[14].keep);
    assert_eq!(&s.series[14].points[..3], &[p(0, 0), p(3, 100), p(5, 200)]);
    let mut t = s.clone();
    assert_eq!(t, s);
    t.clear();
    assert_eq!(t.series[14].points.len(), 1);
}

#[test]
fn a_cleared_record_is_white_slotless_and_zero() {
    let tail = STATS_RECORD_CLEAR;
    assert_eq!((tail.color, tail.slot, tail.resources), ([1.0; 3], 0xff, [0; 7]));
}

#[test]
fn tribute_separates_sent_and_received_resources_and_wraps() {
    let mut totals = [0; 10];
    for (received, resource, amount) in [(false, 2, 11), (true, 2, 12), (false, 6, 13), (true, 6, -1), (true, 6, 3)] {
        Tribute { resource: ResourceType::new(resource), amount }.credit(&mut totals, received);
    }
    assert_eq!(totals, [11, 0, 0, 0, 13, 12, 0, 0, 0, 2]);
}

#[test]
fn recording_tribute_keeps_resource_totals_even_when_series_updates_are_suppressed() {
    let mut player = crate::world::Player::new();
    let transfer = Tribute { resource: ResourceType::WOOD, amount: 30 };
    SeriesChange::Tribute(transfer, true).record(&mut player, Statistic::TributeReceived, 111, Recording::Loading);
    assert_eq!(player.saved.tributes[6], 30);
    assert_eq!(player.stats_store.last(Statistic::TributeReceived), 0);
    SeriesChange::Tribute(transfer, true).record(&mut player, Statistic::TributeReceived, 142, Recording::On);
    assert_eq!(player.saved.tributes[6], 60);
    assert_eq!(player.stats_store.last(Statistic::TributeReceived), 30);
    SeriesChange::Set(10).record(&mut player, Statistic::TributeSent, 200, Recording::On);
    SeriesChange::Raise(2).record(&mut player, Statistic::TributeSent, 201, Recording::On);
    SeriesChange::Lower(5).record(&mut player, Statistic::TributeSent, 202, Recording::On);
    assert_eq!(player.stats_store.last(Statistic::TributeSent), 7);
}

#[test]
fn saved_group_resets_share_recording_rules_and_support_staged_players() {
    let mut world = crate::World::new();
    let player = world.register_unplaced_player(Box::default());
    let mut state = RecordContext { shutdown: true, loading: true, editor: true, game_screen_active: false };
    assert_eq!(state.recording(), Recording::ShuttingDown);
    state.saved_group_reset(&mut world, Some(player), 1);
    state.shutdown = false;
    assert_eq!(state.recording(), Recording::Loading);
    state.saved_group_reset(&mut world, Some(player), 2);
    state.loading = false;
    assert_eq!(state.recording(), Recording::Editor);
    state.saved_group_reset(&mut world, Some(player), 3);
    state.game_screen_active = true;
    state.saved_group_reset(&mut world, Some(player), 4);
    assert_eq!(world.player_by_handle(player).unwrap().stats_store.series[0x15].points, [p(1, 4)]);
}

#[test]
fn all_statistics_keep_their_numbers_including_zero_and_the_reserved_slots() {
    for (number, stat) in Statistic::ALL.into_iter().enumerate() {
        assert_eq!(stat.index(), number);
        assert_eq!(Statistic::from_number(number as i32), Some(stat));
    }
    assert_eq!(Statistic::from_number(0), Some(Statistic::Variable));
    assert_eq!(Statistic::from_number(30), Some(Statistic::Reserved6));
    for n in [-1, 31, 256, i32::MAX, i32::MIN] {
        assert_eq!(Statistic::from_number(n), None);
    }
}

#[test]
fn resource_tables_keep_stone_before_gold_but_their_statistics_have_gold_first() {
    for (resource, number) in ResourceType::STOCKED.into_iter().zip([7, 8, 10, 9, 11]) {
        let stat = Statistic::for_resource(resource).unwrap();
        assert_eq!(stat.index(), number);
        assert_eq!(stat.resource(), Some(resource));
    }
    for kind in [ResourceType::NONE, ResourceType::ANY, ResourceType::new(-1), ResourceType::new(7)] {
        assert_eq!(Statistic::for_resource(kind), None);
    }
    assert_eq!(Statistic::ALL.into_iter().filter_map(Statistic::resource).count(), 5);
}

#[test]
fn the_file_contains_every_series_in_order_including_variable() {
    let mut original = EeUnitsPlayerStats::default();
    let mut words = vec![800, 31];
    for (n, stat) in Statistic::ALL.into_iter().enumerate() {
        original.set(stat, n as u32 + 900, 700, Recording::On);
        let keep = (12..=16).contains(&n);
        let value = n as i64 + 900;
        words.extend([value, i64::from(keep), if keep { 2 } else { 1 }]);
        if keep {
            words.extend([0, 0]);
        }
        words.extend([value, 700]);
    }
    let mut file = File::default();
    assert_eq!(save(&original, 800, &mut file), Ok(()));
    assert_eq!(file.words, words);
    let mut restored = EeUnitsPlayerStats::default();
    let mut end = 0;
    assert_eq!(load(&mut restored, &mut end, &mut file), Ok(()));
    assert_eq!((restored, end), (original, 800));
    assert_eq!(file.at, words.len());
}

#[test]
fn a_missing_series_in_a_partial_table_has_no_points() {
    let mut stats = EeUnitsPlayerStats::default();
    stats.series.truncate(1);
    stats.set(Statistic::Variable, 54, 1, Recording::On);
    stats.raise(Statistic::Epoch, 3, 1, Recording::On);
    stats.compact_epochs();
    assert_eq!(stats.last(Statistic::Variable), 54);
    assert!(stats.points(Statistic::Epoch).is_empty());
    assert_eq!(stats.max(Statistic::Epoch), 0);
    assert_eq!(stats.count_increases(Statistic::Epoch), 0);
}

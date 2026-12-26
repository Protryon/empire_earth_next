//! `RecordStatistics`' unit tests over a fake world (the C++'s golden is the capture's WSTA, the app profile).

use crate::game_ids::ResourceType;
use crate::units::player_stats::Statistic;
use std::collections::HashMap;

use super::statistics::*;
use crate::units::player_stats::Recording;

#[derive(Default)]
struct Fake {
    /// (slot, series) -> (max, last, increases)
    values: HashMap<(usize, u32), (u32, u32, u32)>,
    points: HashMap<(usize, u32), Vec<(u32, u32)>>,
    caps: HashMap<(usize, usize), i32>,
    draws: Vec<f32>,
    drawn: Vec<(f32, f32)>,
    sets: Vec<(usize, i32, i32)>,
    compacted: Vec<usize>,
}

impl StatsHost for Fake {
    fn random(&mut self, lo: f32, hi: f32) -> f32 {
        self.drawn.push((lo, hi));
        let t = if self.draws.is_empty() { 0.5 } else { self.draws.remove(0) };
        lo + (hi - lo) * t
    }
    fn max(&self, slot: usize, series: Statistic) -> u32 {
        self.values.get(&(slot, series as u32)).map_or(0, |v| v.0)
    }
    fn last(&self, slot: usize, series: Statistic) -> u32 {
        self.values.get(&(slot, series as u32)).map_or(0, |v| v.1)
    }
    fn count_increases(&self, slot: usize, series: Statistic) -> u32 {
        self.values.get(&(slot, series as u32)).map_or(0, |v| v.2)
    }
    fn points(&self, slot: usize, series: Statistic) -> Vec<(u32, u32)> {
        self.points.get(&(slot, series as u32)).cloned().unwrap_or_else(|| vec![(0, 0)])
    }
    fn compact(&mut self, slot: usize) {
        self.compacted.push(slot);
    }
    fn set(&mut self, slot: usize, series: Statistic, value: i32) {
        self.sets.push((slot, series as i32, value));
        let e = self.values.entry((slot, series as u32)).or_default();
        e.0 = e.0.max(value as u32);
        e.1 = value as u32;
    }
    fn cap(&self, slot: usize, r: ResourceType) -> i32 {
        self.caps.get(&(slot, r.index())).copied().unwrap_or_default()
    }
    fn set_cap(&mut self, slot: usize, r: ResourceType, value: i32) {
        self.caps.insert((slot, r.index()), value);
    }
}

fn player(id: u32, human: bool) -> StatsPlayer {
    StatsPlayer { id, human, default_name: !human, ..StatsPlayer::default() }
}

fn world() -> StatsWorld {
    StatsWorld {
        players: vec![player(0, false), player(1, true), player(2, false), player(3, false)],
        current: 1,
        is_scenario: false,
        end_time: 600000,
        base: [200, 200, 100, 100, 0],
        level: [200, 200, 100, 100, 0],
    }
}

#[test]
fn the_scores_order_the_records() {
    let mut f = Fake::default();
    // player 2 researched (series 14: x10), player 3 built more (series 2: x50)
    f.values.insert((2, 14), (30, 30, 0));
    f.values.insert((3, 2), (20, 20, 0));
    f.values.insert((1, 0x18), (500, 500, 0));
    let r = record_statistics(&mut f, &world());
    // nature (player 0) first, then by score, descending
    let order: Vec<usize> = r.records.iter().map(|x| x.slot).collect();
    assert_eq!(order, vec![0, 3, 2, 1]);
    assert_eq!(r.records[0].score, 0x7fffffff);
    assert_eq!(r.records[1].military_score, 1000); // series 2 x 50 (the C++'s "economy" local)
    assert_eq!(r.records[2].tech_score, 300);
    // the computers numbered in the players' order; the human not
    assert_eq!(
        (r.records[0].suffix, r.records[2].suffix, r.records[1].suffix, r.records[3].suffix),
        (Some(1), Some(2), Some(3), None)
    );
    assert_eq!(r.current_index, Some(3));
    assert!(r.records[3].is_local && r.records[3].is_human && !r.records[1].is_local);
    // every player but nature compacted; series 14 and 13 set to their last values, in the records' order
    assert_eq!(f.compacted, vec![1, 2, 3]);
    assert_eq!(f.sets.iter().filter(|s| s.1 == 14 || s.1 == 13).count(), 8);
    // the computers' play times scaled from the human's: 0.75 of 500 (the draws at their middle)
    assert_eq!(r.records[1].play_time, Some(375));
    assert_eq!(r.records[3].play_time, None);
    assert!(!r.is_scenario);
}

#[test]
fn a_computer_is_topped_up_against_the_best_human() {
    let mut f = Fake::default();
    let mut w = world();
    w.players.truncate(3);
    // the human gathered 1000 food (series 7) and holds 300 of it; the computer 100
    f.values.insert((1, 7), (1000, 1000, 0));
    f.caps.insert((1, 2), 300);
    f.values.insert((2, 7), (100, 100, 0));
    // the factor 1.0 (0.5 + 1.0 x 0.5), the spent share 0.045
    f.draws = vec![0.5, 0.5];
    record_statistics(&mut f, &w);
    // value = lrintf(1000 x 1.0) = 1000, target = lrintf((1000 - 300 + 200) x 1.0) = 900; the excess 900 - 200 - 1000
    // is negative; spent = 900 - lrintf(0.045 x 900) = 900 - 40 = 860 (40.5 rounds to even); the cap 200 - 860 + 1000
    assert!(f.sets.contains(&(2, 7, 1000)));
    assert_eq!(f.caps[&(2, 2)], 340);
    // the draws: the factor and the spent share per resource (nature first, then the computer), then a play time each
    assert_eq!(f.drawn[0], (0.5, 1.5));
    assert_eq!(f.drawn[1], (0.03, 0.06));
    assert_eq!(f.drawn.len(), 2 * 5 * 2 + 2);
}

#[test]
fn an_observing_local_player_takes_the_first_other_record() {
    let mut f = Fake::default();
    let mut w = world();
    w.players[1].observer = true; // the local human observes, no result: not recorded
    let r = record_statistics(&mut f, &w);
    assert_eq!(r.records.len(), 3);
    assert_eq!(r.current_index, Some(0));
    assert!(r.records[0].is_local);
    // no human recorded: no top-up draws, the play times from 0
    assert_eq!(r.records.iter().filter_map(|x| x.play_time).collect::<Vec<_>>(), vec![0, 0, 0]);
    w.players[1].disconnected = true; // a disconnected observer is recorded
    let r = record_statistics(&mut Fake::default(), &w);
    assert_eq!(r.records.len(), 4);
}

#[test]
fn a_scenario_with_two_humans_is_none() {
    let mut w = world();
    w.is_scenario = true;
    w.players[2].human = true;
    let mut f = Fake::default();
    f.values.insert((2, 2), (10, 10, 0));
    let r = record_statistics(&mut f, &w);
    assert!(!r.is_scenario);
    w.players[2].human = false;
    assert!(record_statistics(&mut Fake::default(), &w).is_scenario);
}

#[test]
fn the_epochs_score_by_time() {
    let mut f = Fake::default();
    let mut w = world();
    w.players.truncate(2);
    w.end_time = 6000;
    // series 12: the epochs reached, (epoch - 1, game ms)
    f.points.insert((1, 12), vec![(0, 0), (1, 600), (2, 3000)]);
    let r = record_statistics(&mut f, &w);
    let human = r.records.iter().find(|x| x.slot == 1).unwrap();
    // first = 600: (6000 / 1 x 0) + (6000 / 2 x 0) + (6000 / 3 x 2400) x 100
    assert_eq!(human.epoch_score, 480_000_000);
    // a part past the type's range is the conversion's indefinite value
    assert_eq!(trunc_long_f64(4.8e12 * 1e10), i32::MIN);
    assert_eq!(trunc_long_f64(f64::NAN), i32::MIN);
    assert_eq!(trunc_long_f64(-2.5), -2);
}

#[test]
fn owned_scoring_tracks_top_ups_and_respects_recording_gates() {
    let mut w = world();
    w.players.truncate(3);
    let mut arena = crate::World::new();
    arena.restore_gameplay_seed(27);
    let mut scoring =
        Scoring { slots: vec![ScoreData::default(); 3], time: 57, recording: Recording::On, world: &mut arena };
    scoring.set(1, Statistic::Food, 1000);
    scoring.set_cap(1, ResourceType::FOOD, 300);
    scoring.set(2, Statistic::Food, 100);
    scoring.time = 108;
    record_statistics(&mut scoring, &w);
    assert_eq!(scoring.max(2, Statistic::Food), 557);
    assert_eq!(scoring.cap(2, ResourceType::FOOD), 284);
    assert_eq!(scoring.points(2, Statistic::Food).last(), Some(&(108, 557)));
    scoring.recording = Recording::Loading;
    scoring.set(2, Statistic::Food, 2500);
    assert_eq!(scoring.last(2, Statistic::Food), 557);
    assert_eq!(scoring.world.gameplay_seed(), 1_565_832_209);
}

#[test]
fn session_scoring_preserves_draw_order_and_confines_computer_time_to_the_archive() {
    use crate::units::player_kind::EeUnitsPlayerKindTag::{Computer, Human};
    use std::sync::{Arc, Mutex};
    let mut arena = crate::World::new();
    arena.restore_gameplay_seed(27);
    arena.install_legacy_physics(crate::units::physics_save::EeUnitsPhysicsSaved {
        game_time: 10_000,
        ..arena.saved_physics()
    });
    let players = [0, 1, 2].map(|id| {
        let mut player = Box::new(crate::world::Player::new());
        player.rts.player_id = crate::ids::PlayerId::from_index(id as usize).unwrap();
        player.rts.slot = id as u8;
        player.rts.observer_mode = false;
        player.saved.game_result = 0;
        player.kind.kind = if id == 1 { Human } else { Computer };
        if id == 1 {
            player.stats_store.set(Statistic::Food, 1000, 57, Recording::On);
            player.stats_store.set(Statistic::TilesExplored, 1000, 58, Recording::On);
            player.saved.resource_caps[2] = 300;
            player.statistics.end_time = 9_000;
        } else if id == 2 {
            player.names.name = crate::wide_text::WideText::from_bytes(b"Computer");
            player.stats_store.set(Statistic::Food, 100, 57, Recording::On);
        }
        Some(arena.register_unplaced_player(player))
    });
    let settings = ScoreSettings {
        current: 1,
        is_scenario: false,
        starting_resources: [200, 200, 100, 100, 0],
        default_name: Some(b"Computer"),
        recording: Default::default(),
    };
    let sheet = ScoreSheet::capture(&arena, &players, settings);
    assert_eq!(sheet.end_time(), 10_000);
    let draws = Arc::new(Mutex::new(Vec::new()));
    let trace = draws.clone();
    arena.observe_draws(move |seed, world| {
        assert_eq!(world.player_by_handle(players[2]).unwrap().stats_store.last(Statistic::Food), 100);
        trace.lock().unwrap().push(seed);
    });
    let scores = sheet.calculate(&mut arena);
    arena.ignore_draws();
    let mut reference = ee_base::random::URandom::new(27);
    let expected: Vec<_> = (0..22).map(|_| reference.next_in_series()).collect();
    assert_eq!(*draws.lock().unwrap(), expected);
    let history =
        scores.publish(&mut arena, &players, ArchiveSettings { teams: [3; 16], recording: Default::default() });
    let human = &history.records[history.current_index.unwrap()];
    assert_eq!(human.tail.end_time, 9_000);
    assert!(human.tail.is_human && human.tail.is_local);
    let ai = history.records.iter().find(|r| r.tail.slot == 2).unwrap();
    assert_eq!(ai.suffix, Some(1));
    assert_eq!(ai.name, b"Computer");
    assert_eq!(ai.tail.team, 3);
    assert_eq!(ai.tail.end_time, 10_000);
    assert_eq!(ai.statistics.last(Statistic::TilesExplored), 819);
    let live = arena.player_by_handle(players[2]).unwrap();
    assert_eq!(live.stats_store.last(Statistic::TilesExplored), 0);
    assert_eq!(live.stats_store.last(Statistic::Food), 557);
    assert_eq!(live.saved.resource_caps[2], 284);
    assert_eq!(ai.tail.resources[2], 284);
    assert_eq!(arena.gameplay_seed(), reference.seed);
}

#[test]
#[should_panic(expected = "score session changed")]
fn scoring_cannot_publish_to_a_replacement_session() {
    let mut original = crate::World::new();
    let settings = ScoreSettings {
        current: 0,
        is_scenario: false,
        starting_resources: [0; 5],
        default_name: None,
        recording: Default::default(),
    };
    let sheet = ScoreSheet::capture(&original, &[], settings);
    let scores = sheet.calculate(&mut original);
    let mut other = crate::World::new();
    scores.publish(&mut other, &[], ArchiveSettings { teams: [0; 16], recording: Default::default() });
}

#[test]
fn negative_military_score_stays_signed_and_sorts_below_zero() {
    let mut f = Fake::default();
    // Player 1 loses 1 building (-15) and 2 units (-10) -> military_score = -25.
    f.values.insert((1, 1), (1, 1, 0));
    f.values.insert((1, 4), (2, 2, 0));
    let mut w = world();
    w.base = [0; 5];
    w.level = [0; 5];
    w.players.truncate(3); // Gaia (0), human (1), computer (2)
    let r = record_statistics(&mut f, &w);
    let p1 = r.records.iter().find(|x| x.slot == 1).unwrap();
    let p2 = r.records.iter().find(|x| x.slot == 2).unwrap();
    assert_eq!(p1.military_score, -25);
    assert_eq!(p1.score, -25);
    assert_eq!(p2.military_score, 0);
    // Gaia (0) first, then computer (score 0), then human (score -25).
    let order: Vec<usize> = r.records.iter().map(|x| x.slot).collect();
    assert_eq!(order, vec![0, 2, 1]);
}

/// The computer's stored name comes from a game in another language; the mark, not the text, tells who gave it.
#[test]
fn the_history_shows_the_ai_of_a_computer_that_the_game_named() {
    use crate::ai::next_state::LiveNext;
    fn ai_name(id: &[u8]) -> Option<Vec<u8>> {
        (id == b"ageofai").then(|| b"Age of AI".to_vec())
    }
    let mut world = crate::World::new();
    world.shared.ai_name.set(ai_name).unwrap();
    world.lobby_options.fields.difficulty = 1;
    let seats: [(&[u8], bool, &[u8]); 5] = [
        ("Počítač".as_bytes(), true, b"ageofai"),
        (b"Napoleon", false, b"ageofai"),
        (b"Computer", false, b"ageofai"),
        (b"Computer", true, b"unlisted"),
        (b"World", false, b""),
    ];
    let players: Vec<_> = (0u8..)
        .zip(seats)
        .map(|(slot, (name, default_name, ai))| {
            let mut player = Box::new(crate::world::Player::new_computer());
            player.kind.kind = crate::units::player_kind::EeUnitsPlayerKindTag::Computer;
            player.rts.player_id = crate::ids::PlayerId::new(slot).unwrap();
            player.rts.slot = slot;
            player.names.name = crate::wide_text::WideText::from_bytes(name);
            let objects = &mut player.computer_mut().unwrap().objects;
            objects.default_name = default_name;
            objects.own_difficulty = (slot < 3).then_some(2);
            LiveNext::give_ai(&mut player, ai);
            Some(world.register_unplaced_player(player))
        })
        .collect();
    let settings = ScoreSettings {
        current: 0,
        is_scenario: false,
        starting_resources: [0; 5],
        default_name: Some(b"Computer"),
        recording: Default::default(),
    };
    let scores = ScoreSheet::capture(&world, &players, settings).calculate(&mut world);
    let history =
        scores.publish(&mut world, &players, ArchiveSettings { teams: [0; 16], recording: Default::default() });
    let shown = |slot| {
        let record = history.records.iter().find(|r| r.tail.slot == slot).unwrap();
        (record.name.as_slice(), record.difficulty, record.suffix)
    };
    assert_eq!(shown(0), (&b"Age of AI"[..], Some(2), Some(1)));
    assert_eq!(shown(1), (&b"Napoleon"[..], None, None));
    assert_eq!(shown(2), (&b"Computer"[..], None, Some(2)), "a name without the mark stays, even this one");
    assert_eq!(shown(3), (&b"Computer"[..], Some(1), Some(3)), "an AI without a name, at the game's difficulty");
    for (&player, (name, ..)) in players.iter().zip(seats) {
        assert_eq!(world.player_by_handle(player).unwrap().names.name.bytes(), name, "the stored name");
    }
}

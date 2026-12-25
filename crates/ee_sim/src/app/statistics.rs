//! `EEWorld::RecordStatistics` (0x13a845): the post-game statistics. The computer players' gathered totals topped up
//! against the best human's, every player scored, the players sorted by score, the records' order, local and human
//! flags and the computers' play times (scaled from the longest human one). The simulation publishes the
//! adjusted series and caps, leaving localized display names to the game.
//!
//! Integer arithmetic is the C++'s: `long` and `unsigned long` (`c_long`, `c_ulong`) with their wrapping mixes; the
//! floats are the C++'s `float` and `double` steps in order; `UMFloatToLong` is `lrintf`. The random draws
//! (`gPhysics->GetRandom`) are made in the C++'s order and count.

use crate::game_ids::ResourceType;
use crate::ids::PlayerHandle;
use crate::units::player_stats::{
    EeUnitsPlayerStats, EeUnitsStatsHistoryTail, EeUnitsStatsRecordTail, RecordContext, Recording, Statistic,
    STATS_RECORD_CLEAR,
};

/// One player's end-of-game record (`EEStatisticsRecord`; record 0 is gaia's).
#[derive(Clone, Debug, PartialEq)]
pub struct ArchivedPlayer {
    /// `mStatistics`: the player's series copied
    pub statistics: EeUnitsPlayerStats,
    /// `mStatistics.end_time`
    pub statistics_end_time: u32,
    /// `name` (the player's name and the numbered suffix)
    pub name: Vec<u8>,
    /// `mNameSuffix` (never set: cleared only)
    pub name_suffix: Vec<u8>,
    /// `color` .. `is_human`
    pub tail: EeUnitsStatsRecordTail,
}

impl Default for ArchivedPlayer {
    /// `EEStatisticsRecord::Clear`: no names, cleared statistics, white, no slot.
    fn default() -> Self {
        ArchivedPlayer {
            statistics: EeUnitsPlayerStats::default(),
            statistics_end_time: 0,
            name: Vec::new(),
            name_suffix: Vec::new(),
            tail: STATS_RECORD_CLEAR,
        }
    }
}

/// Immutable results retained for the post-game UI after the player arena
/// is cleared. A new match replaces the whole archive in one operation.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StatsHistory {
    pub records: Vec<ArchivedPlayer>,
    /// `campaign_name`
    pub campaign_name: Vec<u8>,
    /// `start_time` .. `mIsCampaign`
    pub tail: EeUnitsStatsHistoryTail,
}

impl StatsHistory {
    /// `GetCurrentRecord().slot` (0xff, a cleared record's, when the index names none).
    pub fn current_slot(&self) -> u8 {
        self.records.get(self.tail.current_record_index as usize).map_or(STATS_RECORD_CLEAR.slot, |r| r.tail.slot)
    }
}

/// Match inputs sampled before taking the statistics snapshot. The localized
/// name affects only the numbering of the displayed computer names.
pub struct ScoreSettings<'a> {
    pub current: i32,
    pub is_scenario: bool,
    pub starting_resources: [i32; 5],
    pub default_name: Option<&'a [u8]>,
    pub recording: RecordContext,
}

/// One snapshot of the published roster, including staged players during reload.
/// No player reference or world borrow survives into the random draws.
pub struct ScoreSheet {
    match_state: StatsWorld,
    slots: Vec<ScoreData>,
    time: u32,
    recording: Recording,
}

pub struct ArchiveSettings {
    pub teams: [u32; 16],
    pub recording: RecordContext,
}

pub struct FinalScores {
    session: std::sync::Arc<crate::world::game_hooks::SharedWorld>,
    slots: Vec<ScoreData>,
    scores: StatsResult,
    end_time: u32,
}

pub struct ScoreHistory {
    pub records: Vec<PlayerScore>,
    pub current_index: Option<usize>,
    pub is_scenario: bool,
}

pub struct PlayerScore {
    pub name: Vec<u8>,
    /// the difficulty of a computer that the game named, shown after its AI (an index into gameoptions.yaml
    /// `difficulties`)
    pub difficulty: Option<u8>,
    pub suffix: Option<i32>,
    pub statistics: EeUnitsPlayerStats,
    pub statistics_end_time: u32,
    pub tail: EeUnitsStatsRecordTail,
}

impl ScoreSheet {
    /// Slots follow the published RTS order, which can differ from the
    /// installed arena slots as an old world is being torn down.
    pub fn capture(world: &crate::World, roster: &[Option<PlayerHandle>], settings: ScoreSettings<'_>) -> Self {
        let time = world.saved_physics().game_time as u32;
        let (players, slots) = roster
            .iter()
            .map(|&handle| {
                let pl = world.player_by_handle(handle).expect("score player");
                let name = &pl.names.name;
                let named_by_game = pl.computer().is_some_and(|cp| cp.objects.default_name);
                let player = StatsPlayer {
                    id: pl.raw_id(),
                    human: pl.kind.kind == crate::units::player_kind::EeUnitsPlayerKindTag::Human,
                    // (a save before 0.305 does not tell who named a computer: its text does)
                    default_name: named_by_game
                        || match settings.default_name {
                            Some(text) => !name.is_null() && name.bytes() == text,
                            None => name.is_null(),
                        },
                    observer: pl.rts.observer_mode,
                    disconnected: pl.saved.disconnected,
                    result: pl.saved.game_result,
                };
                (player, ScoreData { stats: (*pl.stats_store).clone(), caps: pl.saved.resource_caps })
            })
            .unzip();
        Self {
            match_state: StatsWorld {
                players,
                current: settings.current,
                is_scenario: settings.is_scenario,
                end_time: time as i32,
                base: settings.starting_resources,
                level: settings.starting_resources,
            },
            slots,
            time,
            recording: settings.recording.recording(),
        }
    }

    pub fn end_time(&self) -> i32 {
        self.match_state.end_time
    }

    /// Only draws from `world`. Its players keep their statistics until the scores are published.
    pub fn calculate(self, world: &mut crate::World) -> FinalScores {
        let Self { match_state, slots, time, recording } = self;
        let session = world.shared.clone();
        let mut scoring = Scoring { slots, time, recording, world };
        let scores = record_statistics(&mut scoring, &match_state);
        FinalScores { session, slots: scoring.slots, scores, end_time: time }
    }
}

impl FinalScores {
    /// Resolve the roster again after the draws. Publish all slots before
    /// taking the archive copies. Generated play times belong only to those copies.
    pub fn publish(
        self,
        world: &mut crate::World,
        roster: &[Option<PlayerHandle>],
        archive: ArchiveSettings,
    ) -> ScoreHistory {
        assert!(std::sync::Arc::ptr_eq(&self.session, &world.shared), "score session changed");
        assert_eq!(self.slots.len(), roster.len(), "score roster size changed");
        for (&handle, data) in roster.iter().zip(self.slots) {
            let pl = world.player_by_handle_mut(handle).expect("scored player");
            *pl.stats_store = data.stats;
            pl.saved.resource_caps = data.caps;
        }
        let time = world.saved_physics().game_time as u32;
        let records = self
            .scores
            .records
            .into_iter()
            .map(|score| {
                let pl = world.player_by_handle(roster[score.slot]).expect("history player");
                let mut statistics = (*pl.stats_store).clone();
                if let Some(played) = score.play_time {
                    statistics.set(Statistic::TilesExplored, played as u32, time, archive.recording.recording());
                }
                let named_by_game = pl.computer().is_some_and(|cp| cp.objects.default_name);
                let statistics_end_time = pl.statistics.end_time;
                let color = pl.objects.color;
                let mut resources = [0; 7];
                for (out, &cap) in resources[2..].iter_mut().zip(&pl.saved.resource_caps[2..]) {
                    *out = cap as u32;
                }
                PlayerScore {
                    name: world.shared.shown_name(pl),
                    difficulty: named_by_game.then(|| crate::cp::difficulty::shown(world, pl)),
                    suffix: score.suffix,
                    statistics,
                    statistics_end_time,
                    tail: EeUnitsStatsRecordTail {
                        color: [color.red, color.green, color.blue],
                        result: pl.saved.game_result as i32,
                        team: pl.player_id().index().checked_sub(1).map_or(0, |i| archive.teams[i]),
                        end_time: if statistics_end_time == 0 { self.end_time } else { statistics_end_time },
                        resources,
                        score: score.score,
                        economy_score: score.economy_score,
                        epoch_score: score.epoch_score,
                        military_score: score.military_score,
                        tech_score: score.tech_score,
                        slot: pl.rts.slot,
                        is_local: score.is_local,
                        is_human: score.is_human,
                    },
                }
            })
            .collect();
        ScoreHistory { records, current_index: self.scores.current_index, is_scenario: self.scores.is_scenario }
    }
}

/// One player of the world (`players[slot]`).
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct StatsPlayer {
    /// `GetPlayerID()`
    pub id: u32,
    /// `IsHuman()`
    pub human: bool,
    /// a computer that the game named, or whose name is the resource's "Computer" (numbered " #n")
    pub default_name: bool,
    /// `observer_mode`
    pub observer: bool,
    /// `game_result`
    pub result: u32,
    /// `disconnected`
    pub disconnected: bool,
}

/// What the statistics read and write of the players (a slot is the world's player index).
pub(super) trait StatsHost {
    /// `gPhysics->GetRandom(lo, hi)`
    fn random(&mut self, lo: f32, hi: f32) -> f32;
    /// The peak value recorded for this player and series.
    fn max(&self, slot: usize, series: Statistic) -> u32;
    fn last(&self, slot: usize, series: Statistic) -> u32;
    fn count_increases(&self, slot: usize, series: Statistic) -> u32;
    /// `mSavedGroups.GetSeries(series).mPoints`: (time, value)
    fn points(&self, slot: usize, series: Statistic) -> Vec<(u32, u32)>;
    /// `mSavedGroups.CompactEpochHistory()`
    fn compact(&mut self, slot: usize);
    /// `mSavedGroups.Set(series, value)`
    fn set(&mut self, slot: usize, series: Statistic, value: i32);
    /// `resource_caps[r]`
    fn cap(&self, slot: usize, r: ResourceType) -> i32;
    fn set_cap(&mut self, slot: usize, r: ResourceType, value: i32);
}

/// Working data for scoring. Top-ups must be visible to subsequent score
/// calculations. The caller publishes the results when scoring finishes.
#[derive(Clone, Debug, Default)]
pub(super) struct ScoreData {
    pub stats: crate::units::player_stats::EeUnitsPlayerStats,
    pub caps: [i32; 7],
}

/// All series and resource operations use the same owned working data.
/// Random draws occur in simulation order without a live player borrow.
pub(super) struct Scoring<'a> {
    pub slots: Vec<ScoreData>,
    pub time: u32,
    pub recording: Recording,
    pub world: &'a mut crate::World,
}
impl StatsHost for Scoring<'_> {
    fn random(&mut self, lo: f32, hi: f32) -> f32 {
        self.world.draw() * (hi - lo) + lo
    }
    fn max(&self, slot: usize, series: Statistic) -> u32 {
        self.slots[slot].stats.max(series)
    }
    fn last(&self, slot: usize, series: Statistic) -> u32 {
        self.slots[slot].stats.last(series)
    }
    fn count_increases(&self, slot: usize, series: Statistic) -> u32 {
        self.slots[slot].stats.count_increases(series)
    }
    fn points(&self, slot: usize, series: Statistic) -> Vec<(u32, u32)> {
        let s = &self.slots[slot].stats;
        s.points(series).iter().map(|p| (p.time, p.value)).collect()
    }
    fn compact(&mut self, slot: usize) {
        self.slots[slot].stats.compact_epochs();
    }
    fn set(&mut self, slot: usize, series: Statistic, value: i32) {
        self.slots[slot].stats.set(series, value as u32, self.time, self.recording);
    }
    fn cap(&self, slot: usize, r: ResourceType) -> i32 {
        self.slots[slot].caps[r.index()]
    }
    fn set_cap(&mut self, slot: usize, r: ResourceType, value: i32) {
        self.slots[slot].caps[r.index()] = value;
    }
}

/// The world's part of the statistics.
#[derive(Clone, Debug, Default)]
pub(super) struct StatsWorld {
    /// `players[0 .. num_players]`
    pub players: Vec<StatsPlayer>,
    /// `current_player`
    pub current: i32,
    /// `mStatistics.mIsScenario` (already set by the caller)
    pub is_scenario: bool,
    /// `mStatistics.end_time` (the game ms)
    pub end_time: i32,
    /// `EEStartingResources::sTable[mGameOptions.mResources]->mAmounts` (food, wood, stone, gold, iron)
    pub base: [i32; 5],
    /// `EEGetResourceLevel(mGameOptions.mResources)->mAmounts`
    pub level: [i32; 5],
}

/// A record in the history's order.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct StatsRecord {
    /// the player's world slot
    pub slot: usize,
    pub score: i32,
    pub economy_score: i32,
    pub epoch_score: i32,
    pub military_score: i32,
    pub tech_score: i32,
    /// the name's suffix number (" #n"; None: no suffix)
    pub suffix: Option<i32>,
    pub is_local: bool,
    pub is_human: bool,
    /// the record's statistics' series 0x18 (the play time) set to this after its copy (None: kept)
    pub play_time: Option<i32>,
}

/// The statistics' result.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct StatsResult {
    pub records: Vec<StatsRecord>,
    /// `mCurrentRecordIndex` set to this (None: kept)
    pub current_index: Option<usize>,
    /// `mIsScenario` after (a scenario with more than one human is none)
    pub is_scenario: bool,
}

fn float_to_long(v: f32) -> i32 {
    ee_base::math::um::lrintf(v) as i32
}

/// `(long)` of a `double`: `cvttsd2si` (the integer indefinite, `c_long::MIN`, for NaN and out of range: a long
/// game's epoch score overflows it).
pub fn trunc_long_f64(v: f64) -> i32 {
    let min = i32::MIN as f64;
    if v.is_nan() || v < min || v >= -min {
        i32::MIN
    } else {
        v as i32
    }
}

/// A computer's gathered totals topped up against the recorded human with the most of each.
fn top_up(h: &mut impl StatsHost, w: &StatsWorld, players: &[usize], slot: usize) {
    for (at, series) in Statistic::BY_STOCK.into_iter().enumerate() {
        let r = ResourceType::STOCKED[at];
        let base = w.base[at];
        let mut best: Option<usize> = None;
        for &j in players {
            if w.players[j].human && best.is_none_or(|b| h.max(b, series) < h.max(j, series)) {
                best = Some(j);
            }
        }
        // no human among the recorded players: there is no one to top up against
        let Some(best) = best else { continue };
        let best_value = h.max(best, series) as i32;
        let gathered = best_value.wrapping_sub(h.cap(best, r)).wrapping_add(base);
        let factor = h.random(0.5, 1.5);
        let (mut value, target): (u32, u32) = if best_value < 1 {
            let v = h.max(slot, series);
            (v, v)
        } else {
            (float_to_long(best_value as f32 * factor) as u32, float_to_long(gathered as f32 * factor) as u32)
        };
        let excess = target.wrapping_sub(base as u32).wrapping_sub(value) as i32;
        if excess > 0 {
            value = value.wrapping_add(excess as u32);
        }
        let spent_part = float_to_long(h.random(0.03, 0.06) * target as f32);
        let spent = target.wrapping_sub(spent_part as u32) as i32;
        if h.max(slot, series) < value {
            h.set(slot, series, value as i32);
        } else {
            value = h.max(slot, series);
        }
        h.set_cap(slot, r, (base.wrapping_sub(spent) as u32).wrapping_add(value) as i32);
    }
}

/// A player's score parts: (score, the "military" (economy record), "units" (epoch record), "economy" (military
/// record), tech), named as the C++'s locals.
fn score<H: StatsHost>(h: &mut H, w: &StatsWorld, slot: usize) -> (i32, i32, i32, i32, i32) {
    let mut score: u32 = 0;
    let (mut military, mut units, mut economy, mut tech, mut gathered, mut start): (i32, i32, i32, i32, i32, i32) =
        (0, 0, 0, 0, 0, 0);
    if w.players[slot].id == 0 {
        return (i32::MAX, 0, 0, 0, 0);
    }
    h.compact(slot);
    let add = |a: i32, b: u32| (a as u32).wrapping_add(b) as i32;
    for s in Statistic::ALL {
        let value = h.max(slot, s);
        let points = h.points(slot, s);
        if let Some(kind) = s.resource() {
            gathered = add(gathered, value);
            let precious = matches!(kind, ResourceType::GOLD | ResourceType::IRON);
            military = add(military, if precious { value >> 3 } else { value / 10 });
            score = score.wrapping_add(h.cap(slot, kind) as u32);
            start = start.wrapping_add(w.level[kind.stock_index() as usize]);
            continue;
        }
        match s {
            Statistic::BuildingsLost => economy = add(economy, value.wrapping_mul((-15i32) as u32)),
            Statistic::BuildingsRazed => economy = add(economy, value.wrapping_mul(50)),
            Statistic::UnitsKilled | Statistic::Conversions => economy = add(economy, value.wrapping_mul(20)),
            Statistic::UnitsLost => economy = add(economy, value.wrapping_mul((-5i32) as u32)),
            Statistic::Epoch => {
                let first = if points.len() <= 1 { 0 } else { points[1].1 };
                for &(time, value) in &points {
                    let epoch = time.wrapping_add(1);
                    let at = if value < first { first } else { value };
                    let part = (w.end_time as u32) as f64 / epoch as f64 * at.wrapping_sub(first) as f64 * 100.0 + 0.5;
                    units = units.wrapping_add(trunc_long_f64(part));
                }
            }
            Statistic::ArmySize => economy = add(economy, value.wrapping_mul(10)),
            Statistic::Citizens => tech = add(tech, value.wrapping_mul(10)),
            Statistic::Heroes => tech = add(tech, h.count_increases(slot, s).wrapping_mul(100)),
            Statistic::Wonders => tech = add(tech, value.wrapping_mul(500)),
            Statistic::TributeReceived => gathered = add(gathered, value),
            Statistic::Research => tech = add(tech, value.wrapping_mul(2)),
            _ => {}
        }
    }
    let bonus = (gathered as u32).wrapping_sub(score).wrapping_add(start as u32) as i32 / 4;
    let floor = if w.is_scenario { score as i32 } else { 0 };
    let bonus = if bonus <= floor { floor } else { bonus };
    military = military.wrapping_add(bonus);
    let score = tech.wrapping_add(economy).wrapping_add(units).wrapping_add(military);
    (score, military, units, economy, tech)
}

/// `RecordStatistics` after the history's own fields.
pub(super) fn record_statistics(h: &mut impl StatsHost, w: &StatsWorld) -> StatsResult {
    // the recorded players: every player not observing or with a result, and the disconnected observers; the local
    // player observing (without a result) takes the first record that is not its own
    let mut players = Vec::new();
    let mut local_pending = false;
    for (i, p) in w.players.iter().enumerate() {
        if !p.observer || p.result != 0 {
            players.push(i);
        } else {
            if w.current >= 0 && w.current as usize == i {
                local_pending = true;
            }
            if p.disconnected {
                players.push(i);
            }
        }
    }
    let mut computers: i32 = 0;
    // (score key, slot, record) in insertion order; sorted by the key (signed, descending), stable
    let mut scored: Vec<(i32, StatsRecord)> = Vec::new();
    for &slot in &players {
        let p = &w.players[slot];
        let mut suffix = None;
        if !p.human {
            if p.default_name {
                computers += 1;
                suffix = Some(computers);
            }
            top_up(h, w, &players, slot);
        }
        let (score, military, units, economy, tech) = score(h, w, slot);
        scored.push((
            score,
            StatsRecord {
                slot,
                score,
                economy_score: military,
                epoch_score: units,
                military_score: economy,
                tech_score: tech,
                suffix,
                ..StatsRecord::default()
            },
        ));
    }
    scored.sort_by_key(|s| std::cmp::Reverse(s.0)); // (stable: equal scores keep their order)
    let mut result = StatsResult { records: Vec::new(), current_index: None, is_scenario: w.is_scenario };
    let mut humans = 0;
    let mut max_time: u32 = 0;
    for (index, (_, mut record)) in scored.into_iter().enumerate() {
        let slot = record.slot;
        let p = &w.players[slot];
        let citizens = h.last(slot, Statistic::Citizens);
        h.set(slot, Statistic::Citizens, citizens as i32);
        let army = h.last(slot, Statistic::ArmySize);
        h.set(slot, Statistic::ArmySize, army as i32);
        if w.current >= 0 && p.id == w.current as u32 {
            record.is_local = true;
            result.current_index = Some(index);
        } else if local_pending {
            local_pending = false;
            record.is_local = true;
            result.current_index = Some(index);
        }
        if p.human {
            record.is_human = true;
            if index > 0 {
                humans += 1;
            }
            max_time = max_time.max(h.max(slot, Statistic::TilesExplored));
        }
        result.records.push(record);
    }
    for record in result.records.iter_mut() {
        let p = &w.players[record.slot];
        if p.human {
            continue;
        }
        let factor = match p.result {
            1 => h.random(0.75, 0.9),
            2 => h.random(0.6, 0.75),
            _ => h.random(0.6, 0.9),
        };
        record.play_time = Some(crate::units::player::trunc_long(factor * max_time as f32 + 0.5));
    }
    if humans > 1 && result.is_scenario {
        result.is_scenario = false;
    }
    result
}

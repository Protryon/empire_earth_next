//! A player's statistics (`EEPlayerStatistics`, EEPlayerStatistics.cpp 0x56d346..0x56dadc): the 31 series of
//! (value, time) points, each with its largest value and whether it keeps its history, as one Rust object the C++
//! class holds (`stats`; its name and end time stay C++ members). Every body is here: the point pushed by `Set`
//! (the C++ passes its gate and the game time), `Reset`/`Lower` (raise or lower the last value), the readers
//! (`GetValue`, `GetLastValue`, `CountIncreases`, a series' points for `GetSeries`), `Clear`, the copy, the epoch
//! series' compaction and the saved game's Load and Save over the player save's primitives.
//!
//! Kept: `Set` replaces the last point unless the series keeps its history (12..16 after a clear), the maximum
//! compared unsigned, a value pushed as the C++ `long`'s bits; `Lower` only when the last value is at least the
//! amount (unsigned); the load's history flag read and dropped, a count past 31 read into a scratch series (the
//! original wrote past its array), its points resized before they are read (a failed read leaves zero points).
//! Defined where the original read past a vector: the last value of a series with no point (a load of zero points)
//! is 0.
//!
//! Determinism: integer arithmetic wrapping as the C++ `unsigned long`'s, no float, no random draw.

#![allow(clippy::unnecessary_cast)]

use crate::game_ids::ResourceType;
use crate::ids::PlayerHandle;
use crate::units::save_prim::SaveIo;

/// The series of a player's statistics.
pub const EE_UNITS_STATS_SERIES: usize = 31;
/// The series that keep their history after a clear.
const KEPT: [usize; 5] = [12, 13, 14, 15, 16];
/// The series the scenario editor still records (outside the game screen).
const EDITOR: [usize; 6] = [12, 13, 14, 15, 16, 19];

/// Which points a series takes at the moment (`Set`'s gate).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Recording {
    /// Every point.
    #[default]
    On,
    /// None: the session shuts down.
    ShuttingDown,
    /// None: a saved game loads.
    Loading,
    /// Only the scenario editor's series: the editor without the game screen.
    Editor,
}

/// The conditions sampled when a series is written. Loading takes
/// precedence over the editor's exceptions for history and epoch series.
#[derive(Clone, Copy, Default)]
pub struct RecordContext {
    pub shutdown: bool,
    pub loading: bool,
    pub editor: bool,
    pub game_screen_active: bool,
}

impl RecordContext {
    pub(crate) fn recording(self) -> Recording {
        if self.shutdown {
            Recording::ShuttingDown
        } else if self.loading {
            Recording::Loading
        } else if self.editor && !self.game_screen_active {
            Recording::Editor
        } else {
            Recording::On
        }
    }

    /// A saved group reset can address a player awaiting slot installation.
    pub fn saved_group_reset(self, world: &mut crate::World, player: Option<PlayerHandle>, time: u32) {
        if let Some(player) = world.player_by_handle_mut(player) {
            player.stats_store.raise(0x15, 1, time, self.recording());
        }
    }
}

/// One point (`EEStatisticsPoint`: the value, the game time).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeUnitsStatPoint {
    pub value: u32,
    pub time: u32,
}

/// One series (`EEStatisticsSeries`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Series {
    pub points: Vec<EeUnitsStatPoint>,
    /// `max_value`
    pub max: u32,
    /// `mKeepHistory`
    pub keep: bool,
}

impl Default for Series {
    /// `Reset`: one zero point, no maximum, no history.
    fn default() -> Self {
        Series { points: vec![EeUnitsStatPoint::default()], max: 0, keep: false }
    }
}

use crate::wide_text::WideText;

/// End time and name metadata. The series are owned directly by `Player::stats_store`.
#[derive(Debug)]
pub struct EeUnitsPlayerStatistics {
    pub end_time: u32,
    pub name: WideText,
}

impl Default for EeUnitsPlayerStatistics {
    fn default() -> Self {
        EeUnitsPlayerStatistics { end_time: 0, name: WideText::null() }
    }
}

/// The 31 series (the C++ `stats`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EeUnitsPlayerStats {
    pub series: Vec<Series>,
}

impl Default for EeUnitsPlayerStats {
    fn default() -> Self {
        let mut s = EeUnitsPlayerStats { series: Vec::new() };
        s.clear();
        s
    }
}

impl EeUnitsPlayerStats {
    /// `Clear`'s series: each reset, 12..16 keeping their history.
    pub fn clear(&mut self) {
        self.series = vec![Series::default(); EE_UNITS_STATS_SERIES];
        for s in KEPT {
            self.series[s].keep = true;
        }
    }

    /// `Set(index, value)` at game time `time`.
    pub fn set(&mut self, index: usize, value: u32, time: u32, recording: Recording) {
        match recording {
            Recording::On => {}
            Recording::Editor if EDITOR.contains(&index) => {}
            Recording::Editor | Recording::ShuttingDown | Recording::Loading => return,
        }
        let Some(s) = self.series.get_mut(index) else { return };
        if !s.keep {
            s.points.pop();
        }
        if value > s.max {
            s.max = value;
        }
        s.points.push(EeUnitsStatPoint { value, time });
    }

    /// `GetLastValue`: the last point's value, 0 without one.
    pub fn last(&self, index: usize) -> u32 {
        self.series.get(index).and_then(|s| s.points.last()).map_or(0, |p| p.value)
    }

    /// `Reset(series, amount)`: the last value raised by `amount`.
    pub fn raise(&mut self, index: usize, amount: u32, time: u32, recording: Recording) {
        let value = self.last(index).wrapping_add(amount);
        self.set(index, value, time, recording);
    }

    /// `Lower(series, amount)`: the last value lowered by `amount` unless it is smaller.
    pub fn lower(&mut self, index: usize, amount: u32, time: u32, recording: Recording) {
        let value = self.last(index);
        if value >= amount {
            self.set(index, value - amount, time, recording);
        }
    }

    /// `GetValue`: the series' maximum.
    pub fn max(&self, index: usize) -> u32 {
        self.series.get(index).map_or(0, |s| s.max)
    }

    /// `CountIncreases`: the points whose next point is larger.
    pub fn count_increases(&self, index: usize) -> u32 {
        let Some(s) = self.series.get(index) else { return 0 };
        s.points.windows(2).filter(|w| w[0].value < w[1].value).count() as u32
    }

    /// `CompactEpochHistory`: the epoch series (12) without its repeats and zeros; a point is kept when it is not 0
    /// and differs from the next one, the last one when it differs from the kept series' last value; a kept point
    /// at time 0 replaces a kept one at time 0 once there are two.
    pub fn compact_epochs(&mut self) {
        let old = &self.series[12];
        if old.points.len() <= 1 {
            return;
        }
        let mut new = Series { points: vec![EeUnitsStatPoint::default()], max: 0, keep: old.keep };
        let n = old.points.len();
        for j in 0..n {
            let point = old.points[j];
            if j == n - 1 {
                if new.points.last().is_some_and(|p| p.value == point.value) {
                    continue;
                }
            } else {
                let next = old.points[j + 1];
                if point.value == 0 || next.value == point.value {
                    continue;
                }
            }
            if new.points.len() > 1 && new.points.last().is_some_and(|p| p.time == point.time && p.time == 0) {
                new.points.pop();
            }
            new.points.push(point);
            if point.value > new.max {
                new.max = point.value;
            }
        }
        self.series[12] = new;
    }
}

/// `Load` after the name: the end time, the count, each series' maximum, flag (dropped) and points.
pub fn load(stats: &mut EeUnitsPlayerStats, end_time: &mut u32, prim: &mut impl SaveIo) -> i32 {
    let mut result = prim.read_ulong(end_time);
    let mut count: u32 = 0;
    if result == 0 {
        result = prim.read_ulong(&mut count);
    }
    let mut points: u32 = 0;
    let mut scratch = Series::default();
    let mut i: u32 = 0;
    while i < count && result == 0 {
        let s = stats.series.get_mut(i as usize).unwrap_or(&mut scratch);
        result = prim.read_ulong(&mut s.max);
        if result == 0 {
            result = prim.read_bool(&mut false);
        }
        if result == 0 {
            result = prim.read_ulong(&mut points);
        }
        if result == 0 {
            if prim.remaining_bytes().is_some_and(|n| points as usize > n / 8) {
                return 1;
            }
            s.points.resize(points as usize, EeUnitsStatPoint::default());
        }
        let mut p: u32 = 0;
        while p < points && result == 0 {
            let s = stats.series.get_mut(i as usize).unwrap_or(&mut scratch);
            let mut point = s.points.get(p as usize).copied().unwrap_or_default();
            result = prim.read_ulong(&mut point.value);
            if result == 0 {
                result = prim.read_ulong(&mut point.time);
            }
            if let Some(slot) = s.points.get_mut(p as usize) {
                *slot = point;
            }
            p += 1;
        }
        i += 1;
    }
    result
}

/// `Save` after the name: the end time, 31, each series' maximum, flag and points.
pub fn save(stats: &EeUnitsPlayerStats, end_time: u32, prim: &mut impl SaveIo) -> i32 {
    let mut result = prim.write_ulong(end_time);
    if result == 0 {
        result = prim.write_ulong(EE_UNITS_STATS_SERIES as u32);
    }
    for s in &stats.series {
        if result != 0 {
            break;
        }
        result = prim.write_ulong(s.max);
        if result == 0 {
            result = prim.write_bool(s.keep);
        }
        if result == 0 {
            result = prim.write_ulong(s.points.len() as u32);
        }
        for p in &s.points {
            if result != 0 {
                break;
            }
            result = prim.write_ulong(p.value);
            if result == 0 {
                result = prim.write_ulong(p.time);
            }
        }
    }
    result
}

/// One resource transfer, recorded separately for the sender and recipient.
#[derive(Clone, Copy, Debug)]
pub struct Tribute {
    pub resource: ResourceType,
    pub amount: i32,
}

impl Tribute {
    /// The five resources start at food (id 2), followed by the same five received.
    fn credit(self, tributes: &mut [u32; 10], received: bool) {
        let at = (i32::from(received) * 5 + self.resource.stock_index()) as usize;
        tributes[at] = tributes[at].wrapping_add(self.amount as u32);
    }

    /// Receiving a network tribute does not debit the sender. A script
    /// issuing its own tribute pays explicitly before the same ledger entries.
    pub(crate) fn transfer_in(
        self,
        world: &mut crate::World,
        sender: Option<PlayerHandle>,
        recipient: Option<PlayerHandle>,
    ) {
        self.record_in(world, sender, false);
        if let Some(recipient) = recipient {
            super::player_kind::add_resource_in(world, recipient, self.resource, self.amount);
        }
        self.record_in(world, recipient, true);
    }

    /// Update the lifetime total even when gameplay statistics are suppressed.
    pub(crate) fn record_in(self, world: &mut crate::World, player: Option<PlayerHandle>, received: bool) {
        use super::player::PlayerMutation;
        Record { series: series(player, 0x11 + i32::from(received)), change: SeriesChange::Tribute(self, received) }
            .apply_in(world);
    }
}

enum SeriesChange {
    Set(u32),
    Raise(u32),
    Lower(u32),
    Tribute(Tribute, bool),
}

impl SeriesChange {
    fn record(self, pl: &mut crate::world::Player, index: usize, time: u32, recording: Recording) {
        let stats = &mut pl.stats_store;
        match self {
            Self::Set(value) => stats.set(index, value, time, recording),
            Self::Raise(amount) => stats.raise(index, amount, time, recording),
            Self::Lower(amount) => stats.lower(index, amount, time, recording),
            Self::Tribute(transfer, received) => {
                transfer.credit(&mut pl.saved.tributes, received);
                stats.raise(index, transfer.amount as u32, time, recording);
            }
        }
    }
}

pub struct PlayerSeries {
    player: super::player_units::Roster,
    index: usize,
}

pub fn series(player: impl Into<super::player_units::Roster>, index: i32) -> PlayerSeries {
    PlayerSeries { player: player.into(), index: index as usize }
}

impl PlayerSeries {
    pub(crate) fn set_in(self, world: &mut crate::World, value: i32) {
        use super::player::PlayerMutation;
        Record { series: self, change: SeriesChange::Set(value as u32) }.apply_in(world);
    }

    pub(crate) fn raise_in(self, world: &mut crate::World, amount: i32) {
        use super::player::PlayerMutation;
        Record { series: self, change: SeriesChange::Raise(amount as u32) }.apply_in(world);
    }
    pub(super) fn lower_in(self, world: &mut crate::World, amount: i32) {
        use super::player::PlayerMutation;
        Record { series: self, change: SeriesChange::Lower(amount as u32) }.apply_in(world);
    }
}

/// Both report counters belong to the same message and simulation time.
pub fn report(world: &mut crate::World, player: Option<PlayerHandle>, first: i32, second: i32) {
    series(player, 0x14).set_in(world, first);
    series(player, 0x15).set_in(world, second);
}

pub fn record_hotkey(world: &mut crate::World) {
    if let Some(player) =
        crate::world::WorldView::from_world(world).and_then(|view| view.current_player().map(|p| p.key()))
    {
        series(player, 0x14).raise_in(world, 1);
    }
}

struct Record {
    series: PlayerSeries,
    change: SeriesChange,
}

impl super::player::PlayerMutation for Record {
    type Output = ();
    fn apply_in(self, world: &mut crate::World) {
        let Some(player) = self.series.player.resolve_key(world) else { return };
        let editor = world.editor.active;
        let state = crate::world::WorldView::from_world(world);
        let recording = RecordContext {
            shutdown: world.shared.shutting_down(),
            loading: state.as_ref().map_or(world.native_restore, |v| v.loading_saved_game()),
            editor,
            game_screen_active: state.as_ref().is_none_or(|v| v.game_screen_active()),
        }
        .recording();
        let time = world.game_time_ms();
        if let Some(pl) = world.player_by_handle_mut(player) {
            self.change.record(pl, self.series.index, time, recording);
        }
    }
}

// ---- the end-of-game record's and the history's plain members (ee/EEStatisticsRecord.h, ee/EEStatisticsHistory.h)

/// `EEStatisticsRecord`'s members from `color` (+0x318) to `is_human` (+0x362): the C++ static_asserts the offsets.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EeUnitsStatsRecordTail {
    pub color: [f32; 3],
    pub result: i32,
    pub team: u32,
    pub end_time: u32,
    pub resources: [u32; 7],
    pub score: i32,
    pub economy_score: i32,
    pub epoch_score: i32,
    pub military_score: i32,
    pub tech_score: i32,
    pub slot: u8,
    pub is_local: bool,
    pub is_human: bool,
}

/// `EEStatisticsRecord::Clear`'s plain part: white, no result, team, end time, resources or scores, no slot (0xff),
/// neither local nor human.
pub const STATS_RECORD_CLEAR: EeUnitsStatsRecordTail = EeUnitsStatsRecordTail {
    color: [1.0, 1.0, 1.0],
    result: 0,
    team: 0,
    end_time: 0,
    resources: [0; 7],
    score: 0,
    economy_score: 0,
    epoch_score: 0,
    military_score: 0,
    tech_score: 0,
    slot: 0xff,
    is_local: false,
    is_human: false,
};

/// `EEStatisticsHistory`'s members from `start_time` (+0x24) to `mIsCampaign` (+0x37).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeUnitsStatsHistoryTail {
    pub start_time: i32,
    pub current_record_index: i32,
    pub end_time: i32,
    pub tile_count: i32,
    pub teams_locked: bool,
    pub victory_enabled: bool,
    pub is_scenario: bool,
    pub is_campaign: bool,
}

#[cfg(test)]
#[path = "player_stats_tests.rs"]
mod tests;

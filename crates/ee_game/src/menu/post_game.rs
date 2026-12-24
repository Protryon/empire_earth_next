//! The post-game summary's history, match reports, saved page and exit navigation. The iced screen owns its controls
//! and builds graphs from the recorded statistics. The original form events are compiled only for the replay of the
//! original's recording.

use crate::iced_ui::ScreenId;
use ee_base::util::graph::{Graph, GraphPoint, GraphSeries};
use ee_sim::units::player_stats::EeUnitsStatPoint;

#[cfg(test)]
mod legacy;

/// A page of the summary.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Summary,
    TimeLine,
    Military,
    Economy,
    Epoch,
    Society,
    Misc,
}

impl Tab {
    pub const ALL: [Tab; 7] =
        [Tab::Summary, Tab::TimeLine, Tab::Military, Tab::Economy, Tab::Epoch, Tab::Society, Tab::Misc];

    pub const fn index(self) -> usize {
        self as usize
    }

    /// Its number in the preferences, from 1.
    pub const fn page(self) -> u32 {
        self as u32 + 1
    }
}

/// An event of the summary.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PostGameEvent {
    Page(Tab),
    /// A player's check box in the graphs, by row (0 to 15).
    Player {
        row: usize,
        shown: bool,
    },
    Exit,
    Open,
    Close,
    NextGraph,
}

impl PostGameEvent {
    pub(crate) fn from_number(number: u32) -> Option<Self> {
        Some(match number {
            0x1901..=0x1907 => Self::Page(Tab::ALL[(number - 0x1901) as usize]),
            0x1908 => Self::Exit,
            0x1910..=0x191f => Self::Player { row: (number - 0x1910) as usize, shown: true },
            0x1920..=0x192f => Self::Player { row: (number - 0x1920) as usize, shown: false },
            0x1930 => Self::Open,
            0x1931 => Self::Close,
            0x1932 => Self::NextGraph,
            _ => return None,
        })
    }

    /// Its number, for the recorded cases.
    #[cfg(test)]
    pub(crate) fn number(self) -> u32 {
        match self {
            Self::Page(tab) => 0x1900 + tab.page(),
            Self::Exit => 0x1908,
            Self::Player { row, shown: true } => 0x1910 + row as u32,
            Self::Player { row, shown: false } => 0x1920 + row as u32,
            Self::Open => 0x1930,
            Self::Close => 0x1931,
            Self::NextGraph => 0x1932,
        }
    }

    /// The event of a row of `dbuicontrolevents`.
    #[cfg(test)]
    pub(crate) fn of_control(id: u32) -> Option<Self> {
        Some(match id {
            144..=150 => Self::Page(Tab::ALL[(id - 144) as usize]),
            151 => Self::Exit,
            152..=167 => Self::Player { row: (id - 152) as usize, shown: true },
            168..=183 => Self::Player { row: (id - 168) as usize, shown: false },
            184 => Self::NextGraph,
            _ => return None,
        })
    }
}

// ---- the numbers of the shared view's reads (`ui_host::game_view`) and the world trace

#[cfg(test)]
pub const EE_SCREENS_GAME_PGS_PAGE: u32 = 0x2d1;
/// Record `i`'s name; the history's campaign name.
#[cfg(test)]
pub const EE_SCREENS_TEXT_PGS_NAME: u32 = 0x88;
#[cfg(test)]
pub const EE_SCREENS_TEXT_PGS_CAMPAIGN: u32 = 0x89;

#[cfg(test)]
pub(crate) use legacy::numbers::*;

/// Archived match metadata and starting resource levels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeScreensPgsHistory {
    /// The number of records (the first is no player's).
    pub records: u32,
    pub start_time: i32,
    pub end_time: i32,
    pub current_record: i32,
    pub tile_count: i32,
    pub victory_enabled: bool,
    pub is_scenario: bool,
    pub is_campaign: bool,
    /// The current record's slot (`GetCurrentRecord().slot`).
    pub current_slot: u8,
    /// The starting resources' level amounts (`EEGetResourceLevel(gGameResources)->mAmounts[0..5]`).
    pub levels: [u32; 5],
}

impl EeScreensPgsHistory {
    /// Restore the last visible page. Scenario summaries have no Economy tab.
    pub(crate) fn summary_page(&self, saved: u32) -> Tab {
        match Tab::ALL[saved.clamp(1, 7) as usize - 1] {
            Tab::Economy if self.is_scenario => Tab::Summary,
            tab => tab,
        }
    }
}

/// A single player as displayed by the post-game summary.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeScreensPgsRecord {
    pub colour: [f32; 3],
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
    pub human: bool,
    /// `mStatistics.GetValue(j)` for the series 0..30.
    pub values: [u32; 31],
    /// `GetLastValue(0x18)`, `CountIncreases(0x0f)`.
    pub territory: u32,
    pub increases: u32,
    /// Series 12's point count and its second point's value (0 without one).
    pub epoch_points: u32,
    pub epoch_second: u32,
}

/// A player's report to the stats server (`EEPGSPlayerReport`).
#[derive(Clone, Debug, Default, PartialEq)]
struct PlayerReport {
    name: Vec<u8>,
    start_time: i32,
    units_lost: i32,
    units_killed: i32,
    result: i32,
    human: bool,
}

/// The game's report (`EEPGSGameReport`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct GameReport {
    start_time: i32,
    end_time: i32,
    players: u32,
    humans: u32,
}

/// The stats server of the report file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StatsServer {
    pub host: Vec<u8>,
    pub port: u32,
}

impl StatsServer {
    /// `port` as the file has it, a decimal number.
    pub(crate) fn new(host: &[u8], port: &[u8]) -> Self {
        StatsServer { host: host.to_vec(), port: atoi(port) as u32 }
    }
}

/// What the post-game summary reads and does.
pub trait PostGameHost {
    /// The tab open last, from the preferences.
    fn page(&mut self) -> u32;
    fn set_page(&mut self, page: Tab);
    fn save_preferences(&mut self);
    /// The lobby's room entered again, if the game came from one.
    fn rejoin(&mut self);

    /// `None` without the report file or a session.
    fn stats_server(&mut self) -> Option<StatsServer>;
    fn send_report(&mut self, server: &StatsServer, message: &[u8]);

    fn clear_scenario(&mut self);
    /// The history's campaign.
    fn campaign_name(&mut self) -> Vec<u8>;
    /// False when `Campaigns\NAME.ext` does not load.
    fn load_campaign(&mut self, name: &[u8], world: &mut ee_sim::World) -> bool;
    fn set_campaign_name(&mut self, name: &[u8]);
    /// The loaded campaign's first scenario and description; the demo's and the learning campaign's scenarios open.
    fn prepare_campaign(&mut self);
    fn clear_campaign(&mut self);

    fn open_screen(&mut self, screen: ScreenId, world: &mut ee_sim::World);
    fn close_screen(&mut self);

    /// A resource string.
    fn string(&mut self, id: u32) -> Vec<u8>;
    /// The statistics' history.
    fn history(&mut self, sim_world: &ee_sim::World) -> EeScreensPgsHistory;
    /// Record `index`.
    fn record(&mut self, index: u32) -> EeScreensPgsRecord;
    fn player_name(&mut self, index: u32) -> Vec<u8>;
    /// Raw statistics in recording order, before the summary prunes and combines the graphs.
    fn series(&mut self, record: u32, index: u32) -> &[EeUnitsStatPoint];
}

pub(super) const EPOCHS: u32 = 12;
const MILITARY: u32 = 13;
const CITIZENS: u32 = 14;
const POPULATION: u32 = 23;
pub(crate) const TIMELINE_GRAPH_IDS: [u32; 3] = [POPULATION, MILITARY, CITIZENS];

/// One slot per displayed player, including players with no samples.
type PlayerSeries = Vec<Vec<(i32, i32)>>;

/// The iced summary's graph data at open. Record zero is Gaia and has no row.
pub(crate) struct HistoryGraphs {
    pub epochs: PlayerSeries,
    pub timeline: [PlayerSeries; TIMELINE_GRAPH_IDS.len()],
}

fn history_series(host: &mut (impl PostGameHost + ?Sized), record: u32, index: u32) -> GraphSeries {
    let mut series = GraphSeries::default();
    for point in host.series(record, index) {
        series.add_point(GraphPoint { x: point.time as i32, y: point.value as i32 });
    }
    series
}

impl HistoryGraphs {
    pub fn read(host: &mut impl PostGameHost, players: u32) -> Self {
        // Use the same integer arithmetic as BuildGraphs. add_point replaces a duplicate at the tail,
        // then prune keeps the highest remaining value per time. Each series can be pruned just once.
        let mut graph = |index| {
            let mut data = Graph::default();
            for record in 1..=players {
                data.add_series(&history_series(host, record, index));
            }
            data.prune();
            data
        };
        let epochs = graph(EPOCHS);
        let military = graph(MILITARY);
        let citizens = graph(CITIZENS);
        let mut population = Graph::default();
        citizens.combine(&military, &mut population);

        let points = |g: Graph| -> PlayerSeries {
            (0..g.len()).map(|i| g.series(i).points().iter().map(|p| (p.x, p.y)).collect()).collect()
        };
        Self { epochs: points(epochs), timeline: [population, military, citizens].map(points) }
    }
}

/// `sprintf("%.2ld")`: at least two digits.
fn two_digits(value: i32) -> String {
    if value < 0 {
        format!("-{:02}", value.unsigned_abs())
    } else {
        format!("{value:02}")
    }
}
/// `atoi` as the UCRT's: leading blanks, a sign, digits; out of range clamps.
fn atoi(text: &[u8]) -> i32 {
    let mut i = 0;
    while i < text.len() && (text[i] == b' ' || (b'\t'..=b'\r').contains(&text[i])) {
        i += 1;
    }
    let negative = i < text.len() && text[i] == b'-';
    if i < text.len() && (text[i] == b'-' || text[i] == b'+') {
        i += 1;
    }
    let mut value: i64 = 0;
    while i < text.len() && text[i].is_ascii_digit() {
        value = (value * 10 + (text[i] - b'0') as i64).min(1 << 40);
        i += 1;
    }
    let value = if negative { -value } else { value };
    value.clamp(i32::MIN as i64, i32::MAX as i64) as i32
}

/// The game report's message (type 1000: start, end, players, humans; 20 bytes).
fn game_message(report: &GameReport) -> Vec<u8> {
    let mut out = Vec::with_capacity(20);
    out.extend_from_slice(&1000i32.to_le_bytes());
    out.extend_from_slice(&report.start_time.to_le_bytes());
    out.extend_from_slice(&report.end_time.to_le_bytes());
    out.extend_from_slice(&report.players.to_le_bytes());
    out.extend_from_slice(&report.humans.to_le_bytes());
    out
}

/// A player report's message (type 1001: start, lost, killed, result, the human flag, the name and its terminator).
fn player_message(report: &PlayerReport) -> Vec<u8> {
    let mut out = Vec::with_capacity(22 + report.name.len());
    out.extend_from_slice(&1001i32.to_le_bytes());
    out.extend_from_slice(&report.start_time.to_le_bytes());
    out.extend_from_slice(&report.units_lost.to_le_bytes());
    out.extend_from_slice(&report.units_killed.to_le_bytes());
    out.extend_from_slice(&report.result.to_le_bytes());
    out.push(report.human as u8);
    out.extend_from_slice(&report.name);
    out.push(0);
    out
}

impl GameReport {
    /// The server distinguishes computer players with the same name by their ordinal among computers.
    fn add_player(&mut self, record: &EeScreensPgsRecord, mut name: Vec<u8>) -> PlayerReport {
        self.players += 1;
        if record.human {
            self.humans += 1;
        } else {
            name.extend_from_slice(two_digits((self.players - self.humans) as i32).as_bytes());
        }
        PlayerReport {
            name,
            start_time: self.start_time,
            result: record.result,
            human: record.human,
            ..Default::default()
        }
    }
}

/// Only the server slot of a finished game with at least two humans reports the match.
/// Record zero is Gaia. The screen reads its own rows separately.
fn report_match(h: &mut impl PostGameHost, history: &EeScreensPgsHistory) {
    if !history.victory_enabled || history.current_slot != 0xfe || history.records <= 2 {
        return;
    }
    let mut game = GameReport { start_time: history.start_time, end_time: history.end_time, ..Default::default() };
    let mut reports = Vec::new();
    for i in 1..history.records {
        let record = h.record(i);
        if record.result == 0 {
            return;
        }
        let name = h.player_name(i);
        reports.push(game.add_player(&record, name));
    }
    if game.humans < 2 {
        return;
    }
    let Some(server) = h.stats_server() else {
        return;
    };
    for (record, report) in (1..history.records).zip(&mut reports) {
        report.units_killed = history_series(h, record, 3).range().max_y;
        report.units_lost = history_series(h, record, 4).range().max_y;
    }
    send_reports(h, &server, &game, &reports);
}

/// Send a complete match in record order, beginning with the game totals.
fn send_reports<H: PostGameHost + ?Sized>(
    h: &mut H,
    server: &StatsServer,
    game: &GameReport,
    reports: &[PlayerReport],
) {
    h.send_report(server, &game_message(game));
    for report in reports {
        h.send_report(server, &player_message(report));
    }
}

/// `EEUIEPGSEExit`: after a campaign scenario its campaign reloaded and its scenario select screen opened; otherwise
/// (or when it does not load) the form closed.
fn exit<H: PostGameHost + ?Sized>(h: &mut H, sim_world: &mut ee_sim::World) {
    let campaign = h.campaign_name();
    if h.history(sim_world).is_campaign {
        if h.load_campaign(&campaign, sim_world) {
            // the scenario selector shows it
            h.set_campaign_name(&campaign);
            h.prepare_campaign();
            h.open_screen(ScreenId::CampaignScenario, sim_world);
            return;
        }
        h.clear_campaign();
    }
    h.close_screen();
}

/// The screen stack owns the lifetime. Tab selection, player checkboxes and the graph index live in
/// PostGameScreen. Only preferences, reports and exit navigation need the game host.
pub(crate) fn dispatch(h: &mut impl PostGameHost, event: PostGameEvent, sim_world: &mut ee_sim::World) {
    match event {
        PostGameEvent::Open => {
            let history = h.history(sim_world);
            report_match(h, &history);
            let page = history.summary_page(h.page());
            h.set_page(page);
            h.clear_scenario();
        }
        PostGameEvent::Close => {
            h.save_preferences();
            h.rejoin();
        }
        PostGameEvent::Exit => exit(h, sim_world),
        PostGameEvent::Page(tab) => {
            // A fixture can also dispatch a tab by control id, bypassing the visible widgets.
            if tab != Tab::Economy || !h.history(sim_world).is_scenario {
                h.set_page(tab);
            }
        }
        // The screen's own.
        PostGameEvent::Player { .. } | PostGameEvent::NextGraph => {}
    }
}

#[cfg(test)]
mod golden;

#[cfg(test)]
mod tests {
    use super::*;
    use legacy::{format_x, format_y, truncate};

    /// The line graph's axis texts against the real C++ (`build/sc11/lg_driver.cpp` over the unmodified
    /// `EEUIPGSLineGraph.cpp`: 3,000 drawn floats, the conversions' edges, NaN and infinities, the physics' game time;
    /// `golden_pgs_axes.txt`). The driver relinked over the new unit prints the same, and on seeds 2-4 at 30,000.
    #[test]
    fn golden_axes() {
        let text = String::from_utf8(include_bytes!("golden_pgs_axes.txt").to_vec()).unwrap().replace("\r\n", "\n");
        let mut n = 0;
        for line in text.lines() {
            let q: Vec<&str> = line.split('\'').collect();
            let head: Vec<&str> = q[0].split_whitespace().collect();
            let value = f32::from_bits(u32::from_str_radix(head[0], 16).unwrap());
            let time: u32 = head[1].parse().unwrap();
            assert_eq!(String::from_utf8(format_y(value)).unwrap(), q[1], "{line}");
            assert_eq!(String::from_utf8(format_x(value, time)).unwrap(), q[3], "{line}");
            n += 1;
        }
        assert_eq!(n, 3000);
    }

    #[test]
    fn events_and_messages() {
        for (id, number) in [
            (144, 0x1901),
            (150, 0x1907),
            (151, 0x1908),
            (152, 0x1910),
            (167, 0x191f),
            (168, 0x1920),
            (183, 0x192f),
            (184, 0x1932),
        ] {
            assert_eq!(PostGameEvent::of_control(id).map(PostGameEvent::number), Some(number), "{id}");
        }
        assert_eq!(PostGameEvent::of_control(143), None);
        assert_eq!(PostGameEvent::of_control(185), None);
        assert_eq!(two_digits(3), "03");
        assert_eq!(two_digits(-3), "-03");
        assert_eq!(two_digits(123), "123");
        let report = PlayerReport {
            name: b"Ann".to_vec(),
            start_time: 1,
            units_lost: 2,
            units_killed: 3,
            result: 1,
            human: true,
        };
        let m = player_message(&report);
        assert_eq!(m.len(), 22 + 3);
        assert_eq!(&m[..8], &[0xe9, 3, 0, 0, 1, 0, 0, 0]);
        assert_eq!(game_message(&GameReport::default()).len(), 20);
        assert_eq!(atoi(b" 6667x"), 6667);
        assert_eq!(truncate(f32::NAN), i32::MIN);
    }
}

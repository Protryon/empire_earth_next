//! The post-game summary against the original's: `golden_post_game.txt` holds what the original form did at 182 events
//! over drawn matches of up to eight players. Per event it has the match as the original read it, then what it showed
//! (`=`: a player's row of a tab, `?` for a value it did not show) and what it did (`>`: reports sent, the page kept,
//! the campaign).

use super::*;
use crate::iced_ui::ScreenId;
use crate::menu::post_game::{dispatch, StatsServer, UNITS_KILLED, UNITS_LOST};
use crate::ui_host::golden_record::field;
use ee_sim::units::player_stats::EeUnitsStatPoint;
use std::collections::BTreeMap;

const RECORDING: &str = include_str!("golden_post_game.txt");

fn unhex(text: &str) -> Vec<u8> {
    let digits = text.trim_start_matches(['-', '=']);
    (0..digits.len()).step_by(2).map(|i| u8::from_str_radix(&digits[i..i + 2], 16).unwrap()).collect()
}

fn hex(bytes: &[u8]) -> String {
    if bytes.is_empty() {
        return "-".into();
    }
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

// Offsets belong to the recording's C++ structs.
fn decode_history(bytes: &[u8]) -> EeScreensPgsHistory {
    assert_eq!(bytes.len(), 44);
    EeScreensPgsHistory {
        records: field(bytes, 0),
        start_time: field(bytes, 4),
        end_time: field(bytes, 8),
        current_record: field(bytes, 12),
        tile_count: field(bytes, 16),
        victory_enabled: field(bytes, 20),
        is_scenario: field(bytes, 21),
        is_campaign: field(bytes, 22),
        current_slot: field(bytes, 23),
        levels: field(bytes, 24),
    }
}

fn decode_record(bytes: &[u8]) -> EeScreensPgsRecord {
    assert_eq!(bytes.len(), 216);
    EeScreensPgsRecord {
        colour: field(bytes, 0),
        result: field(bytes, 12),
        team: field(bytes, 16),
        end_time: field(bytes, 20),
        resources: field(bytes, 24),
        score: field(bytes, 52),
        economy_score: field(bytes, 56),
        epoch_score: field(bytes, 60),
        military_score: field(bytes, 64),
        tech_score: field(bytes, 68),
        slot: field(bytes, 72),
        human: field(bytes, 73),
        // Bytes 74 and 75 pad the first 32-bit statistic.
        values: field(bytes, 76),
        territory: field(bytes, 200),
        increases: field(bytes, 204),
        epoch_points: field(bytes, 208),
        epoch_second: field(bytes, 212),
    }
}

/// The match of one event, and what the summary did.
#[derive(Default)]
struct Recorded {
    history: EeScreensPgsHistory,
    records: BTreeMap<u32, EeScreensPgsRecord>,
    names: BTreeMap<u32, Vec<u8>>,
    saved_page: u32,
    server: Option<StatsServer>,
    campaign: Vec<u8>,
    campaign_loads: bool,
    /// The point that [`PostGameHost::series`] hands out.
    point: [EeUnitsStatPoint; 1],
    /// The players whose reports were sent.
    reports: u32,
    done: Vec<String>,
}

impl Recorded {
    fn did(&mut self, what: impl Into<String>) {
        self.done.push(what.into());
    }
}

impl PostGameHost for Recorded {
    fn page(&mut self) -> u32 {
        self.saved_page
    }
    fn set_page(&mut self, page: Tab) {
        self.did(format!("page {}", page.page()));
    }
    fn save_preferences(&mut self) {
        self.did("save");
    }
    fn rejoin(&mut self) {
        self.did("rejoin");
    }
    fn stats_server(&mut self) -> Option<StatsServer> {
        self.server.clone()
    }
    /// The form of the recording's driver had no control for the units killed (their `?` in a row), and the original
    /// took a report's number from that control's bar: its reports say 0. Ours say what the match has.
    fn send_report(&mut self, server: &StatsServer, message: &[u8]) {
        let mut message = message.to_vec();
        if message.starts_with(&1001_i32.to_le_bytes()) {
            self.reports += 1;
            let killed = std::mem::take(message[12..].first_chunk_mut::<4>().unwrap());
            assert_eq!(u32::from_le_bytes(killed), self.records[&self.reports].values[UNITS_KILLED as usize]);
        }
        self.did(format!("send {} {} {}", hex(&server.host), server.port, hex(&message)));
    }
    fn clear_scenario(&mut self) {
        self.did("forget-scenario");
    }
    fn campaign_name(&mut self) -> Vec<u8> {
        self.campaign.clone()
    }
    fn load_campaign(&mut self, name: &[u8], _: &mut ee_sim::World) -> bool {
        self.did(format!("load {}", hex(name)));
        self.campaign_loads
    }
    fn set_campaign_name(&mut self, name: &[u8]) {
        self.did(format!("campaign {}", hex(name)));
    }
    fn prepare_campaign(&mut self) {
        self.did("prepare-campaign");
    }
    fn clear_campaign(&mut self) {
        self.did("clear-campaign");
    }
    fn open_screen(&mut self, screen: ScreenId, _: &mut ee_sim::World) {
        assert_eq!(screen, ScreenId::CampaignScenario);
        self.did("open campaign-scenarios");
    }
    fn close_screen(&mut self) {
        self.did("close");
    }
    fn string(&mut self, id: u32) -> Vec<u8> {
        format!("S{id}").into_bytes()
    }
    fn history(&mut self, _: &ee_sim::World) -> EeScreensPgsHistory {
        self.history
    }
    fn record(&mut self, index: u32) -> EeScreensPgsRecord {
        self.records.get(&index).copied().unwrap_or_default()
    }
    fn player_name(&mut self, index: u32) -> Vec<u8> {
        self.names.get(&index).cloned().unwrap_or_default()
    }
    /// The two counts of a report, each a single point as in a game. The recording has no points for the graphs.
    fn series(&mut self, record: u32, index: u32) -> &[EeUnitsStatPoint] {
        if !matches!(index, UNITS_KILLED | UNITS_LOST) {
            return &[];
        }
        let value = self.records.get(&record).map_or(0, |record| record.values[index as usize]);
        self.point = [EeUnitsStatPoint { value, time: 0 }];
        &self.point
    }
}

/// The tabs as the open screen shows them, in the recording's words.
fn shown(texts: &Texts) -> Vec<String> {
    let mut lines = Vec::new();
    for i in 0..texts.players.len() {
        for (name, tab) in [
            ("military", Tab::Military),
            ("economy", Tab::Economy),
            ("society", Tab::Society),
            ("misc", Tab::Misc),
            ("summary", Tab::Summary),
        ] {
            let cells: Vec<String> = texts.stat_rows(tab)[i].iter().map(|cell| cell.text.clone()).collect();
            lines.push(format!("{} {name} {}", i + 1, cells.join(" ")));
        }
    }
    lines
}

/// Whether a row shows what the original's did. Two things are ours: the part of the map seen ends at 100%, and a
/// number too large for the original (`-2147483648`: a match of no length or no map) is what the screen makes of it.
fn same_row(ours: &str, theirs: &str) -> bool {
    let (ours, theirs): (Vec<&str>, Vec<&str>) = (ours.split(' ').collect(), theirs.split(' ').collect());
    ours.len() == theirs.len()
        && ours.iter().zip(&theirs).all(|(ours, theirs)| {
            let seen = theirs.strip_suffix('%').and_then(|part| part.parse::<i64>().ok());
            let capped = seen.is_some_and(|part| part > 100) && *ours == "100%";
            ours == theirs || capped || *theirs == "?" || theirs.starts_with("-2147483648")
        })
}

#[test]
fn the_summary_shows_and_does_what_the_original_did() {
    theme::load_test_fonts();
    let world = &mut ee_sim::World::new();
    let mut screen = PostGameScreen::new(Assets::synthetic(), Texts::default());
    let mut cases: Vec<Vec<&str>> = Vec::new();
    for line in RECORDING.lines().filter(|line| !line.starts_with('#')) {
        if line.starts_with("case ") {
            cases.push(Vec::new());
        }
        cases.last_mut().unwrap().push(line);
    }
    assert_eq!(cases.len(), 182);
    let mut rows = 0;
    let mut differ = Vec::new();
    for case in cases {
        let mut host = Recorded::default();
        let (mut table, mut effects) = (Vec::new(), Vec::new());
        for line in &case[1..] {
            let (kind, rest) = line.split_once(' ').unwrap();
            let word = |n: usize| rest.split(' ').nth(n).unwrap();
            let number = |n: usize| word(n).parse::<u32>().unwrap();
            match kind {
                "history" => host.history = decode_history(&unhex(rest)),
                "record" => {
                    host.records.insert(number(0), decode_record(&unhex(word(1))));
                }
                "name" => {
                    host.names.insert(number(0), unhex(word(1)));
                }
                "campaign" => host.campaign = unhex(rest),
                "campaign-loads" => host.campaign_loads = rest != "0",
                "server" if rest.starts_with('=') => {
                    let text = unhex(rest);
                    let mut parts = text.splitn(2, |&c| c == 0);
                    host.server = Some(StatsServer::new(parts.next().unwrap(), parts.next().unwrap_or_default()));
                }
                "server" => {}
                "saved-page" => host.saved_page = number(0),
                "=" => table.push(rest.to_owned()),
                ">" => effects.push(rest.to_owned()),
                other => panic!("{}: no line kind {other}", case[0]),
            }
        }
        rows += table.len();
        let event: Vec<&str> = case[0].split(' ').skip(2).collect();
        let event = match event[..] {
            ["open"] => PostGameEvent::Open,
            ["close"] => PostGameEvent::Close,
            ["exit"] => screen.update(Message::Exit).unwrap(),
            ["next-graph"] => {
                let event = screen.update(Message::NextGraph).unwrap();
                host.did(format!("graph {}", TIMELINE_GRAPH_IDS[screen.graph_index()]));
                event
            }
            ["page", page] => PostGameEvent::Page(Tab::ALL[page.parse::<usize>().unwrap() - 1]),
            _ => panic!("{}", case[0]),
        };
        if event == PostGameEvent::Open {
            screen.set_texts(Texts::read(&mut host, world));
            for (ours, theirs) in shown(&screen.texts).iter().zip(&table) {
                if !same_row(ours, theirs) {
                    differ.push(format!("{}\n   ours {ours}\n theirs {theirs}", case[0]));
                }
            }
            assert!(table.is_empty() || screen.texts.players.len() * 5 == table.len(), "{}", case[0]);
        }
        // (a scenario's summary has no Economy tab: the original's driver sent its event all the same)
        if event == PostGameEvent::Page(Tab::Economy) && host.history.is_scenario {
            continue;
        }
        dispatch(&mut host, event, world);
        if host.done != effects {
            differ.push(format!("{}\n   ours {:?}\n theirs {effects:?}", case[0], host.done));
        }
    }
    assert!(differ.is_empty(), "{} differ:\n{}", differ.len(), differ.join("\n"));
    assert_eq!(rows, 525);
}

/// The line graph's axis texts (`EEUIPGSLineGraph::FormatXValues`, `FormatYValues`), 2,366 drawn numbers. (Past 2^31 the
/// original's texts were whatever its conversion to an integer left.)
#[test]
fn the_axes_are_labelled_as_the_original_labelled_them() {
    let mut n = 0;
    for line in include_str!("golden_post_game_axes.txt").lines() {
        let [value, count, time] = line.split(' ').collect::<Vec<_>>()[..] else { panic!("{line}") };
        let value = f32::from_bits(u32::from_str_radix(value, 16).unwrap());
        assert_eq!((format_graph_value(value).as_str(), format_graph_time(value).as_str()), (count, time), "{value}");
        n += 1;
    }
    assert_eq!(n, 2366);
}

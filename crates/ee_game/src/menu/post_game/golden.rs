//! The post-game summary against the real C++: a scratch driver (`build/sc10/pgs_driver.cpp`) ran the unmodified
//! `EEUIEPostGameSummaryEvents.cpp` over a fake form 25 (status bars, bitmaps, labels, radio buttons by control
//! index, entity groups, backgrounds), the real line graph, `UGraph` and player statistics of a drawn history (up to
//! nine records), the strings, the preferences, the stats server's file and protocol, the campaign manager and the
//! user interface thread; every out-of-line call printed, and the graphs that changed hashed after each event. The
//! driver relinked over `EEScreens.cpp` and this crate prints the same (771,398 lines for 1,000 cases on seed 1, and
//! seeds 2-4 at 2,000 cases each). The graphs' answers depend on `UGraph`'s pruning and combining, which stay the
//! toolkit's: so this replay's input is that relinked run's host log (`golden_post_game.txt`, 200 cases of seed 1):
//! per event the history and records the host handed over, the texts other than the resource strings, every call's
//! answer, and a hash of every call with its arguments and answer in order. The replay answers from the log and
//! checks the hash: it pins the Rust's sequence of host calls (which the relinked driver proved equal to the
//! original's effects) against regressions.

use std::collections::{BTreeMap, VecDeque};

use super::legacy::{dispatch, LegacyHost, PostGame};
use super::*;
use crate::menu::menus::{
    EE_SCREENS_OP_CLOSE_EVENT, EE_SCREENS_OP_OPEN_EVENT, EE_SCREENS_OP_OPEN_FORM, EE_SCREENS_TEXT_STRING,
};
use crate::menu::scenario_screens::CampaignEvent;
use crate::menu::settings_form::EE_SCREENS_OP_CLOSE_FORM;
use std::sync::Mutex;

const GOLDEN: &[u8] = include_bytes!("../golden_post_game.txt");

fn unhex(text: &str) -> Vec<u8> {
    (0..text.len()).step_by(2).map(|i| u8::from_str_radix(&text[i..i + 2], 16).unwrap()).collect()
}
// Offsets belong to the little-endian C++ recording. The summary structs use
// native Rust layout, so their field offsets can change between builds.
fn decode_history(bytes: &[u8]) -> EeScreensPgsHistory {
    use crate::ui_host::golden_record::field;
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
    use crate::ui_host::golden_record::field;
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

/// The recorded `NEProtocol::GetProtocol(0)`.
const GONE_PROTOCOL: u32 = 0x2f6;

struct Replay {
    hash: u64,
    history: Option<EeScreensPgsHistory>,
    records: BTreeMap<u32, EeScreensPgsRecord>,
    texts: VecDeque<(u32, u32, Option<Vec<u8>>)>,
    answers: VecDeque<u32>,
}

impl Replay {
    fn mix(&mut self, v: u64) {
        self.hash ^= v;
        self.hash = self.hash.wrapping_mul(1099511628211);
    }
}

impl Replay {
    fn text(&mut self, which: u32, arg: u32) -> Option<Vec<u8>> {
        let text = if which == EE_SCREENS_TEXT_STRING {
            Some(format!("S{arg}").into_bytes())
        } else {
            let (w, a, text) = self.texts.pop_front().expect("more texts than the log");
            assert_eq!((w, a), (which, arg));
            text
        };
        let missing = text.is_none();
        let bytes = text.clone().unwrap_or_default();
        for v in [b't' as u64, which as u64, arg as u64, missing as u64, bytes.len() as u64] {
            self.mix(v);
        }
        for &c in &bytes {
            self.mix(c as u64);
        }
        text
    }
}

impl LegacyHost for Replay {
    fn call(&mut self, op: u32, a: u32, b: u32, c: u32, d: u32) -> u32 {
        let r = self.answers.pop_front().expect("more calls than the log");
        for v in [b'c' as u64, op as u64, a as u64, b as u64, c as u64, d as u64, r as u64] {
            self.mix(v);
        }
        r
    }
    fn put_text(&mut self, which: u32, arg: u32, text: &[u8]) -> u32 {
        let r = self.answers.pop_front().expect("more puts than the log");
        for v in [b'p' as u64, which as u64, arg as u64, text.len() as u64, r as u64] {
            self.mix(v);
        }
        for &c in text {
            self.mix(c as u64);
        }
        r
    }
}

impl PostGameHost for Replay {
    fn page(&mut self) -> u32 {
        self.call(EE_SCREENS_GAME_PGS_PAGE, 0, 0, 0, 0)
    }
    fn set_page(&mut self, page: Tab) {
        self.call(EE_SCREENS_GAME_PGS_SET_PAGE, page.page(), 0, 0, 0);
    }
    fn save_preferences(&mut self) {
        self.call(EE_SCREENS_GAME_PGS_SAVE, 0, 0, 0, 0);
    }
    fn rejoin(&mut self) {
        self.call(EE_SCREENS_GAME_PGS_REJOIN, 0, 0, 0, 0);
    }
    fn stats_server(&mut self) -> Option<StatsServer> {
        let server = self.text(EE_SCREENS_TEXT_PGS_SERVER, 0)?;
        let mut parts = server.splitn(2, |&c| c == 0);
        Some(StatsServer::new(parts.next().unwrap(), parts.next().unwrap_or_default()))
    }
    fn send_report(&mut self, server: &StatsServer, message: &[u8]) {
        // The original looked its network protocol up before a report, whose first message is the game's totals. The
        // game has no such call any more.
        if message.starts_with(&1000i32.to_le_bytes()) {
            self.call(GONE_PROTOCOL, 0, 0, 0, 0);
        }
        let text = [&server.host[..], &[0], message].concat();
        self.put_text(EE_SCREENS_TEXT_PGS_SEND, server.port, &text);
    }
    fn clear_scenario(&mut self) {
        self.call(EE_SCREENS_GAME_PGS_SCI_DELETE, 0, 0, 0, 0);
    }
    fn campaign_name(&mut self) -> Vec<u8> {
        self.text(EE_SCREENS_TEXT_PGS_CAMPAIGN, 0).unwrap_or_default()
    }
    fn load_campaign(&mut self, name: &[u8], _: &mut ee_sim::World) -> bool {
        self.put_text(EE_SCREENS_TEXT_PGS_CAMPAIGN_LOAD, 0, name) != 0
    }
    fn set_campaign_name(&mut self, name: &[u8]) {
        self.put_text(EE_SCREENS_TEXT_PGS_CAMPAIGN_NAME, 0, name);
    }
    fn prepare_campaign(&mut self) {
        self.call(EE_SCREENS_GAME_PGS_CAMPAIGN_SETUP, 0, 0, 0, 0);
    }
    fn clear_campaign(&mut self) {
        self.call(EE_SCREENS_GAME_PGS_CAMPAIGN_CLEAR, 0, 0, 0, 0);
    }
    fn open_screen(&mut self, screen: ScreenId, _: &mut ee_sim::World) {
        // The recorded C++ driver had a real form 33: its events were hung first. The screen runs its own now.
        assert_eq!(screen, ScreenId::CampaignScenario);
        let id = screen.number();
        self.call(EE_SCREENS_OP_OPEN_EVENT, id, CampaignEvent::Open.number(), 0, 0);
        self.call(EE_SCREENS_OP_CLOSE_EVENT, id, CampaignEvent::Close.number(), 0, 0);
        self.call(EE_SCREENS_OP_OPEN_FORM, id, 0, 0, 0);
    }
    fn close_screen(&mut self) {
        self.call(EE_SCREENS_OP_CLOSE_FORM, 0, 0, 0, 0);
    }
    fn string(&mut self, id: u32) -> Vec<u8> {
        self.text(EE_SCREENS_TEXT_STRING, id).unwrap()
    }
    fn player_name(&mut self, index: u32) -> Vec<u8> {
        self.text(EE_SCREENS_TEXT_PGS_NAME, index).unwrap_or_default()
    }
    fn history(&mut self, _sim_world: &ee_sim::World) -> EeScreensPgsHistory {
        self.mix(b'h' as u64);
        self.history.expect("a history in the log")
    }
    fn record(&mut self, index: u32) -> EeScreensPgsRecord {
        self.mix(b'r' as u64);
        self.mix(index as u64);
        self.records[&index]
    }
    fn series(&mut self, _: u32, _: u32) -> &[EeUnitsStatPoint] {
        unreachable!("the form replay reads graphs through recorded operations")
    }
}

#[test]
fn golden_post_game() {
    let sim_world = &mut ee_sim::World::new();
    let text = String::from_utf8(GOLDEN.to_vec()).unwrap().replace("\r\n", "\n");
    let mut cases: Vec<Vec<&str>> = Vec::new();
    for line in text.lines() {
        if line.starts_with("case ") {
            cases.push(Vec::new());
        }
        cases.last_mut().unwrap().push(line);
    }
    assert_eq!(cases.len(), 200);
    let state = Mutex::new(PostGame::new());
    let mut events = std::collections::BTreeSet::new();
    let mut calls = 0usize;
    for (n, case) in cases.iter().enumerate() {
        let event = u32::from_str_radix(case[0].split(' ').nth(2).unwrap(), 16).unwrap();
        let kind = if (0x1910..0x1930).contains(&event) { event & !0xf } else { event };
        events.insert(kind);
        let mut r = Replay {
            hash: 1469598103934665603,
            history: None,
            records: BTreeMap::new(),
            texts: VecDeque::new(),
            answers: VecDeque::new(),
        };
        let mut expected = 0u64;
        for line in &case[1..] {
            let (kind, rest) = line.split_once(' ').unwrap_or((line, ""));
            match kind {
                "h" => r.history = Some(decode_history(&unhex(rest))),
                "r" => {
                    let (i, bytes) = rest.split_once(' ').unwrap();
                    r.records.insert(u32::from_str_radix(i, 16).unwrap(), decode_record(&unhex(bytes)));
                }
                "t" => {
                    let t: Vec<&str> = rest.split(' ').collect();
                    let text = t[2].strip_prefix('=').map(unhex);
                    let which = u32::from_str_radix(t[0], 16).unwrap();
                    r.texts.push_back((which, u32::from_str_radix(t[1], 16).unwrap(), text));
                }
                "a" => {
                    r.answers =
                        rest.split(' ').filter(|s| !s.is_empty()).map(|s| u32::from_str_radix(s, 16).unwrap()).collect()
                }
                "x" => expected = u64::from_str_radix(rest, 16).unwrap(),
                other => panic!("case {n}: no line kind {other}"),
            }
        }
        calls += r.answers.len();
        dispatch(&mut r, &state, PostGameEvent::from_number(event).unwrap(), sim_world);
        assert!(r.answers.is_empty(), "case {n}: {} calls fewer than the log", r.answers.len());
        assert!(r.texts.is_empty(), "case {n}: {} texts fewer than the log", r.texts.len());
        assert_eq!(r.hash, expected, "case {n} ({})", case[0]);
    }
    // open, close, exit, next graph, the seven tabs, both check boxes
    assert_eq!(events.len(), 13, "{events:x?}");
    assert!(calls > 100_000);
}

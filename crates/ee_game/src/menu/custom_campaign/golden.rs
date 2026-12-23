//! The custom campaign form against the real C++: a scratch driver (`build/sc5/custom_driver.cpp`) ran the unmodified
//! `EEUIEChooseCustomCampaignEvents.cpp` over fake forms, manager, user interface thread, campaign files, file listing
//! and strings, the real `UWideString` and `PlatMbsLwr`: 2,000 cases of the form's six events (its open, the
//! campaign's selection, OK, Cancel, its close, the no-campaigns callback) with campaign files of every kind (the
//! extension in any case, four characters or fewer, UTF-8 names, a lone lead byte, built-in campaigns, repeats),
//! the list's lines and selection, loads that succeed, fail with or without an error text, the Please wait string
//! missing; the campaign form manager's fields carried from case to case (`golden_custom_campaign.txt`). The replay
//! runs [`dispatch`] over a host that prints what the driver's fakes print for each host call. The driver relinked
//! over `EEScreens.cpp` and this crate prints the same file, and the same on seeds 2-4 at ten times the size.

use std::collections::BTreeSet;

use super::*;
use crate::menu::menu_event::MenuEvent;
use crate::menu::scenario_screens::CampaignEvent;
const GOLDEN: &[u8] = include_bytes!("../golden_custom_campaign.txt");
const BUILT_IN: [&[u8]; 3] = [b"AOCRoman", b"Learning", b"abc"];

#[derive(Default)]
struct Driver {
    out: Vec<Vec<u8>>,
    files: Vec<Vec<u8>>,
    lines: Vec<Vec<u8>>,
    selection: u32,
    salt: usize,
    missing: bool,
    open: bool,
    // the campaign form manager's and its campaign's fields, carried from case to case
    name: Vec<u8>,
    first: Vec<u8>,
    description: Vec<u8>,
}

fn cat(parts: &[&[u8]]) -> Vec<u8> {
    parts.concat()
}

impl Driver {
    fn line(&mut self, text: &str) {
        self.out.push(format!("  {text}").into_bytes());
    }
}

fn event_name(event: MenuEvent) -> &'static str {
    match event {
        MenuEvent::CustomCampaign(Command::SelectionChanged) => "class EEUIECCCESelectCampaign",
        MenuEvent::CustomCampaign(Command::Accept) => "class EEUIECCCEOk",
        MenuEvent::CustomCampaign(Command::Cancel) => "class EEUIECCCECancel",
        MenuEvent::CampaignScenarios(CampaignEvent::Open) => "class EEUIECSSEFormOpen",
        MenuEvent::CampaignScenarios(CampaignEvent::Close) => "class EEUIECSSEFormClose",
        _ => panic!("event {event:?}"),
    }
}

impl CustomCampaignHost for Driver {
    fn reset_list(&mut self) {
        for (control, trigger, event) in
            [(2, 0x3eb, Command::SelectionChanged), (4, 0x3f0, Command::Accept), (3, 0x3f0, Command::Cancel)]
        {
            self.line(&format!("trigger {control} {trigger} {}", event_name(event.into())));
        }
        self.lines.clear();
        self.line("listclear 2");
    }
    fn files(&mut self, _: &mut ee_sim::World) -> Vec<Vec<u8>> {
        self.line("volume 'C:'");
        self.line("directory '\\Game\\data\\Campaigns\\'");
        self.line("adddirectory 1");
        self.line("listfiles '*.ssa'");
        self.line("deletepath");
        let set: BTreeSet<Vec<u8>> = self.files.iter().cloned().collect();
        set.into_iter().collect()
    }
    fn extension(&mut self, _: &mut ee_sim::World) -> Vec<u8> {
        b".ssa".to_vec()
    }
    fn built_in(&mut self, name: &[u8], _: &mut ee_sim::World) -> bool {
        BUILT_IN.contains(&name)
    }
    fn append(&mut self, name: &[u8]) {
        self.lines.push(name.to_vec());
        self.out.push(cat(&[b"  listappend 2 '", name, b"'"]));
    }
    fn select_first(&mut self) {
        self.selection = 0;
        self.line("listselect 2 0 1 0");
    }
    fn selected(&mut self) -> Vec<u8> {
        self.lines.get(self.selection as usize).cloned().unwrap_or_default()
    }
    fn load(&mut self, name: &[u8], _: &mut ee_sim::World) -> Result<Campaign, Vec<u8>> {
        let file = cat(&[b"Campaigns\\", name, b".ssa"]);
        let ok = (utf8::char_len(&file) + self.salt) & 1 != 0;
        self.out.push(cat(&[b"  load '", &file, format!("' 0 -> {}", ok as u8).as_bytes()]));
        if ok {
            Ok(Campaign {
                name: name.to_vec(),
                description: cat(&[b"desc of ", &file]),
                first: format!("civ{}", utf8::char_len(&file)).into_bytes(),
            })
        } else if self.salt & 2 != 0 {
            Err(cat(&[b"error ", &file]))
        } else {
            Err(Vec::new())
        }
    }
    fn publish(&mut self, campaign: Campaign, _: &mut ee_sim::World) {
        self.name = campaign.name;
        self.description = campaign.description;
        self.first = campaign.first;
    }
    fn show_description(&mut self, text: &[u8]) {
        self.line("deletearray 1");
        self.out.push(cat(&[b"  appendtext 1 '", text, b"'"]));
    }
    fn no_campaigns(&mut self, text: &[u8], _: &mut ee_sim::World) {
        self.out.push(cat(&[b"  display '", text, b"' 1 999 1 1"]));
    }
    fn prepare_scenarios(&mut self, _: &mut ee_sim::World) {
        self.open = false;
        self.line(&format!("openevent 33 {}", event_name(CampaignEvent::Open.into())));
        self.line(&format!("closeevent 33 {}", event_name(CampaignEvent::Close.into())));
    }
    fn please_wait(&mut self, text: &[u8], _: &mut ee_sim::World) {
        self.out.push(cat(&[b"  display '", text, b"' 1 999 0 0"]));
    }
    fn open_scenarios(&mut self, _: &mut ee_sim::World) {
        self.line("openform 33");
    }
    fn close_screen(&mut self, _: &mut ee_sim::World) {
        self.line("closeform 999");
    }
    fn string(&mut self, id: u32, _sim_world: &mut ee_sim::World) -> Vec<u8> {
        self.line(&format!("string {id}"));
        format!("S{id}").into_bytes()
    }
    fn string_checked(&mut self, id: u32, sim_world: &mut ee_sim::World) -> Option<Vec<u8>> {
        let s = self.string(id, sim_world);
        (!(self.missing && id == 31842)).then_some(s)
    }
}

/// The quoted texts of a header line, in order.
fn quoted(line: &[u8]) -> Vec<Vec<u8>> {
    line.split(|&b| b == b'\'').skip(1).step_by(2).map(|t| t.to_vec()).collect()
}

const KINDS: [Command; 6] =
    [Command::Open, Command::SelectionChanged, Command::Accept, Command::Cancel, Command::Closed, Command::NoneFound];

#[test]
fn replays_the_cpp_golden() {
    let sim_world = &mut ee_sim::World::new();
    // the driver's text-mode stdout ends its lines CR LF
    let lines: Vec<&[u8]> =
        GOLDEN.split(|&b| b == b'\n').map(|l| l.strip_suffix(b"\r").unwrap_or(l)).filter(|l| !l.is_empty()).collect();
    let starts: Vec<usize> = (0..lines.len()).filter(|&i| lines[i].starts_with(b"case ")).collect();
    assert_eq!(starts.len(), 2000);
    let mut d = Driver::default();
    let mut seen = [0usize; 6];
    for (n, &a) in starts.iter().enumerate() {
        let b = starts.get(n + 1).copied().unwrap_or(lines.len());
        let head = String::from_utf8_lossy(lines[a]).into_owned();
        let t: Vec<&str> = head.split(' ').collect();
        let kind: usize = t[3].parse().unwrap();
        let files: usize = t[5].parse().unwrap();
        let texts = quoted(lines[a]);
        d.files = texts[..files].to_vec();
        let field = |key: &str| t[t.iter().rposition(|&s| s == key).unwrap() + 1];
        if kind != 0 {
            d.lines = texts[files..].to_vec();
        }
        d.selection = field("sel").parse().unwrap();
        d.salt = field("salt").parse().unwrap();
        d.missing = field("missing") == "1";
        d.open = field("open") == "1";
        d.out = vec![lines[a].to_vec()];
        execute(&mut d, KINDS[kind], sim_world);
        let result = cat(&[
            b"  result name '",
            &d.name,
            b"' first '",
            &d.first,
            b"' desc '",
            &d.description,
            format!("' open {}", d.open as u8).as_bytes(),
        ]);
        d.out.push(result);
        let want: Vec<Vec<u8>> = lines[a..b].iter().map(|l| l.to_vec()).collect();
        for (i, (got, want)) in d.out.iter().zip(&want).enumerate() {
            assert_eq!(String::from_utf8_lossy(got), String::from_utf8_lossy(want), "case {n} line {i}");
        }
        assert_eq!(d.out.len(), want.len(), "case {n}");
        seen[kind] += 1;
    }
    assert!(seen.iter().all(|&s| s > 200), "{seen:?}");
}

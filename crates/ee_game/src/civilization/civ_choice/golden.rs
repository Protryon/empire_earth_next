//! The civilization choice form against the real C++: a scratch driver (`build/sc10/pdcs_driver.cpp`) ran the
//! unmodified `EEUIEPDCSEvents.cpp` (and its header's in-class bodies) over fake list boxes (the civilization list's
//! lines, selection and selection flag; the statistics list), the label, the civilization manager (up to four
//! civilizations with their names and files), the loader (its result, name and upgrades), the resource strings, the
//! communications (multiplayer, the local input), the user interface thread (posted events, closing the form) and
//! the manager (messages, Pop): one session of 2,000 cases, each drawing that state (printed) and firing one of the
//! form's six events, then (three times in four) running the events it and earlier cases posted, at times with the
//! state redrawn (`golden_civ_choice.txt`). The replay prints what the driver's fakes print for each host call. The
//! driver relinked over `EEScreens.cpp` and this crate prints the same file, and the same on seeds 2-4 at 20,000
//! cases.

use std::collections::VecDeque;

use super::*;

const GOLDEN: &[u8] = include_bytes!("../golden_civ_choice.txt");

fn s(text: &[u8]) -> String {
    String::from_utf8(text.to_vec()).unwrap()
}

#[derive(Default)]
struct Style {
    sort: bool,
    auto: bool,
    colour: [u32; 3],
}

#[derive(Default)]
struct World {
    out: Vec<String>,
    civs: Vec<(String, String)>,
    lines: Vec<String>,
    sel: u32,
    has: bool,
    selected: bool,
    load: i64,
    upgrades: Vec<u32>,
    multi: bool,
    player: u32,
    kept: Option<(String, Vec<u32>)>,
    posted: VecDeque<u32>,
    civs_style: Style,
    stats_style: Style,
    stats_points: bool,
    stats_only: bool,
}

const SCREEN_NAMES: [(u32, u32); 7] = [
    (EE_SCREENS_PDCS_OPEN, 8961),
    (EE_SCREENS_PDCS_CLOSE, 8962),
    (EE_SCREENS_PDCS_SELECT, 8963),
    (EE_SCREENS_PDCS_OK, 8964),
    (EE_SCREENS_PDCS_CANCEL, 8965),
    (EE_SCREENS_PDCS_CLEAR, 8966),
    (EE_SCREENS_PDCS_LOAD, 8967),
];
fn screen(code: u32) -> String {
    let low = code & 0xffff;
    assert!(SCREEN_NAMES.iter().any(|&(c, n)| c == low && n == low));
    format!("screen {low}")
}

impl World {
    fn read_state(&mut self, line: &str) {
        // state civs 'n'='f' ... lines 'l' ... sel S has H selected X load L upgrades u... multi M player P
        let mut quoted = Vec::new();
        let mut rest = line;
        let lines_at = line.find(" lines").unwrap();
        while let Some(a) = rest.find('\'') {
            let b = rest[a + 1..].find('\'').unwrap() + a + 1;
            let offset = line.len() - rest.len();
            quoted.push((offset + a, rest[a + 1..b].to_string()));
            rest = &rest[b + 1..];
        }
        self.civs.clear();
        self.lines.clear();
        let civ_quotes: Vec<String> = quoted.iter().filter(|q| q.0 < lines_at).map(|q| q.1.clone()).collect();
        for pair in civ_quotes.chunks(2) {
            self.civs.push((pair[0].clone(), pair[1].clone()));
        }
        for q in quoted.iter().filter(|q| q.0 > lines_at) {
            self.lines.push(q.1.clone());
        }
        let tail = &line[line.find(" sel ").unwrap()..];
        let t: Vec<&str> = tail.split_whitespace().collect();
        self.sel = t[1].parse().unwrap();
        self.has = t[3] == "1";
        self.selected = t[5] == "1";
        self.load = t[7].parse().unwrap();
        let up = t.iter().position(|x| *x == "upgrades").unwrap();
        let multi = t.iter().position(|x| *x == "multi").unwrap();
        self.upgrades = t[up + 1..multi].iter().map(|x| x.parse().unwrap()).collect();
        self.multi = t[multi + 1] == "1";
        self.player = t[multi + 3].parse().unwrap();
    }
    fn current_selection(&mut self) -> bool {
        self.out.push(format!("  currentselection 3 -> {} {}", self.selected as u32, self.sel));
        self.selected
    }
    fn upgrades_text(upgrades: &[u32]) -> String {
        upgrades.iter().map(|u| format!(" {u}")).collect()
    }
}

/// The driver's trigger and control numbers (`UITriggers`, the form's table) and keys (`DIK_*`).
fn binding(input: ChoiceInput) -> String {
    match input {
        ChoiceInput::CancelReleased => "trigger 0 1008",
        ChoiceInput::OkReleased => "trigger 1 1008",
        ChoiceInput::Enter => "hotkey 28 32767 32767 32767",
        ChoiceInput::KeypadEnter => "hotkey 156 32767 32767 32767",
        ChoiceInput::CivilizationDoubleClicked => "trigger 3 1004",
        ChoiceInput::CivilizationSelected => "trigger 3 1003",
        ChoiceInput::CivilizationPressed => "trigger 3 1007",
    }
    .into()
}

impl CivChoiceHost for World {
    fn bind(&mut self, input: ChoiceInput, event: u32) {
        // (a hot key's line ends with its other events and its flags)
        let rest = match input {
            ChoiceInput::Enter | ChoiceInput::KeypadEnter => " null null null 0 0",
            _ => "",
        };
        self.out.push(format!("  {} {}{rest}", binding(input), screen(event)));
    }
    fn set_style(&mut self, list: ChoiceList, style: ListStyle) {
        let kept = match list {
            ChoiceList::Civilizations => &mut self.civs_style,
            ChoiceList::Statistics => &mut self.stats_style,
        };
        *kept = Style { sort: style.sorted, auto: false, colour: style.selection.map(f32::to_bits) };
        if style.statistics {
            self.stats_points = false;
            self.stats_only = false;
        }
    }
    fn fill_civilizations(&mut self) {
        self.out.push("  fill 3".into());
    }
    fn focus_civilizations(&mut self) {
        self.out.push("  tabstop 3".into());
    }
    fn has_selection(&mut self) -> bool {
        self.has
    }
    fn selected_index(&mut self) -> Option<u32> {
        self.current_selection().then_some(self.sel)
    }
    fn selected_line(&mut self) -> Option<Vec<u8>> {
        self.current_selection().then(|| self.lines[self.sel as usize].clone().into_bytes())
    }
    fn reset_selection(&mut self) {
        self.out.push("  resetselection 3".into());
    }

    fn clear_statistics(&mut self) {
        self.out.push("  deleteall 4".into());
    }
    fn show_loaded_upgrades(&mut self, _: &ee_sim::World) {
        let (_, upgrades) = self.kept.clone().unwrap();
        self.out.push(format!("  setupgrades 4{}", World::upgrades_text(&upgrades)));
    }
    fn set_label(&mut self, text: &[u8]) {
        self.out.push(format!("  text 5 '{}' 1", s(text)));
    }
    fn show_label(&mut self, shown: bool) {
        self.out.push(format!("  mode 5 {}", shown as u32));
    }

    fn civilization_count(&mut self) -> u32 {
        self.out.push(format!("  getcivilizations {}", self.civs.len()));
        self.civs.len() as u32
    }
    fn civilization_name(&mut self, index: u32) -> Option<Vec<u8>> {
        self.out.push(format!("  string {}", 50000 + index));
        Some(self.civs[index as usize].0.clone().into_bytes())
    }
    fn civilization_file(&mut self, index: u32) -> Option<Vec<u8>> {
        Some(self.civs[index as usize].1.clone().into_bytes())
    }
    fn load(&mut self, file: &[u8], _: &mut ee_sim::World) -> Result<(), u32> {
        self.out.push("  civdir 0".into());
        self.out.push(format!("  loadciv '{}' 'Civilizations\\' -> {}", s(file), self.load));
        self.kept = Some((format!("Civ of {}", s(file)), self.upgrades.clone()));
        if self.load == 0 {
            Ok(())
        } else {
            Err(self.load as u32)
        }
    }
    fn request(&mut self, _: &mut ee_sim::World) {
        let (name, upgrades) = self.kept.clone().unwrap();
        let body = format!(
            "type 126 player {} name '{name}' string 0 upgrades{}",
            self.player,
            World::upgrades_text(&upgrades)
        );
        if self.multi {
            self.out.push(format!("  localinput 254 {body}"));
        } else {
            self.out.push(format!("  execute {body}"));
        }
    }

    fn string(&mut self, id: u32) -> Vec<u8> {
        self.out.push(format!("  string {id}"));
        format!("S{id}").into_bytes()
    }
    fn message(&mut self, text: &[u8], _: &mut ee_sim::World) {
        self.out.push(format!("  message '{}' 1 0 0 1", s(text)));
    }
    fn post(&mut self, event: u32, _: &mut ee_sim::World) {
        self.out.push(format!("  post {} 0", screen(event)));
        self.posted.push_back(event);
    }
    fn pause(&mut self, _: &mut ee_sim::World) {
        self.out.push("  pause".into());
    }
    fn close_screen(&mut self) {
        self.out.push("  closeform 0".into());
    }
    fn pop(&mut self, _: &mut ee_sim::World) {
        self.out.push("  pop".into());
    }
}

#[test]
fn golden_civ_choice() {
    let sim_world = &mut ee_sim::World::new();
    let text = String::from_utf8(GOLDEN.to_vec()).unwrap().replace("\r\n", "\n");
    let mut cases: Vec<Vec<&str>> = Vec::new();
    for line in text.lines() {
        if line.starts_with("case ") {
            cases.push(Vec::new());
        }
        cases.last_mut().unwrap().push(line);
    }
    assert_eq!(cases.len(), 2000);
    let mut state = PostedLoads::default();
    let mut w = World::default();
    let mut posted_runs = 0;
    for (n, case) in cases.iter().enumerate() {
        let event = match case[0].split(' ').nth(2).unwrap() {
            "open" => EE_SCREENS_PDCS_OPEN,
            "close" => EE_SCREENS_PDCS_CLOSE,
            "select" => EE_SCREENS_PDCS_SELECT,
            "ok" => EE_SCREENS_PDCS_OK,
            "cancel" => EE_SCREENS_PDCS_CANCEL,
            "clear" => EE_SCREENS_PDCS_CLEAR,
            other => panic!("no event {other}"),
        };
        w.read_state(case[1]);
        w.out.clear();
        let result = dispatch(&mut w, &mut state, event, sim_world).unwrap();
        w.out.push(format!("  result {result}"));
        // the posted events, run where the driver ran them (a state line before a run redraws the state)
        let mut i = 2 + w.out.len();
        while i < case.len() && !case[i].starts_with("  after") {
            if case[i].starts_with("  state") {
                w.read_state(case[i]);
                w.out.push(case[i].to_string());
                i += 1;
                continue;
            }
            assert_eq!(case[i], "  run posted", "case {n}");
            w.out.push(case[i].to_string());
            let code = w.posted.pop_front().unwrap();
            let posted = dispatch(&mut w, &mut state, code, sim_world).unwrap();
            w.out.push(format!("  posted result {posted}"));
            posted_runs += 1;
            i = 2 + w.out.len();
        }
        let (c, st) = (&w.civs_style, &w.stats_style);
        w.out.push(format!(
            "  after civs sort {} auto {} colour {:08x} {:08x} {:08x} stats sort {} auto {} points {} upgradesonly {} colour {:08x} {:08x} {:08x}",
            c.sort as u32,
            c.auto as u32,
            c.colour[0],
            c.colour[1],
            c.colour[2],
            st.sort as u32,
            st.auto as u32,
            w.stats_points as u32,
            w.stats_only as u32,
            st.colour[0],
            st.colour[1],
            st.colour[2]
        ));
        assert_eq!(w.out, &case[2..], "case {n} ({})", case[0]);
    }
    assert!(posted_runs > 40);
}

//! The campaign scenario select and scenario intro forms against the real C++: a scratch driver
//! (`build/sc6/scenario_driver.cpp`) ran the unmodified `EEUIECampaignSelectScreenEvents.cpp` and
//! `EEUIEScenarioIntroEvents.cpp` (and the intro's factory, form events and empty mouse events as `EEUIManager.cpp`
//! had them) over fake forms, lists, combo box, labels, backgrounds, manager, user interface thread, sound manager,
//! server, campaign, progress, data path, files, headers and strings, the real `UWideString` and the intro form
//! manager's own members: 2,000 cases of the 19 events and a sweep of the factory with campaigns that load or not,
//! built-in ones whose checksum matches or not, archives and maps found or not, scenario lists, completed scenarios
//! (marked lines, progress that loads or not, all open or not), the lists' lines and selections, the difficulty, the
//! intro's flags, media and files (found by the hash of their names), the backdrops; the intro's files, the sound,
//! the campaign's and the options' fields carried from case to case (`golden_scenario_screens.txt`). The replay runs
//! [`dispatch`] over a host that prints what the driver's fakes print for each host call. The driver relinked over
//! `EEScreens.cpp` and this crate prints the same file, and the same on seeds 2-4 at ten times the size.
//!
//! Movies left the game on 2026-11-17 (no movie plays; the intro never opens one). Every `opensave '<name>.bik'
//! 'Movies\' -> 1` line (a movie looked for and not found) was taken out of the golden, and the 202 cases that found
//! a movie, or whose open-file count still held one found before, were re-recorded from this port: what is left of
//! the original's recording is what it does for a scenario without a movie.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use super::*;

const GOLDEN: &[u8] = include_bytes!("../golden_scenario_screens.txt");

#[derive(Default)]
struct Driver {
    /// The screens' own state; an event the driver sends itself reads it too.
    state: Rc<RefCell<ScenarioScreens>>,
    out: Vec<Vec<u8>>,
    salt: u32,
    loads: bool,
    progress: bool,
    campaign: Vec<u8>,
    description: Vec<u8>,
    all_open: bool,
    checksum: u32,
    difficulty: u32,
    flags: IntroFlags,
    media: [Vec<u8>; 6], // briefing, hints, history, map, movie, sound
    scenarios: Vec<Vec<u8>>,
    completed: Vec<Vec<u8>>,
    lists: BTreeMap<u32, (u32, Vec<Vec<u8>>)>,
    labels: BTreeMap<u32, usize>,
    combo: u32,
    backgrounds: BTreeMap<(u32, i32), Vec<u8>>,
    triggers: Vec<IntroEvent>,
    // carried
    live: i32,
    file: Option<Vec<u8>>,
    files: [Option<Vec<u8>>; 3], // the intro manager's map, movie, sound
    spec: Vec<u8>,
    scenario_name: Vec<u8>,
    manager_difficulty: u32,
    difficulty2: u32,
    options: (u32, u32, Vec<u8>, Vec<u8>, Vec<u8>, Vec<u8>),
    last: Vec<u8>,
    next_sound: u32,
}

fn cat(parts: &[&[u8]]) -> Vec<u8> {
    parts.concat()
}

fn hash(salt: u32, text: &[u8]) -> u32 {
    text.iter().fold(salt, |h, &b| h.wrapping_mul(31).wrapping_add(b as u32))
}

fn campaign_name(event: CampaignEvent) -> &'static str {
    match event {
        CampaignEvent::Open => "class EEUIECSSEFormOpen",
        CampaignEvent::Close => "class EEUIECSSEFormClose",
        CampaignEvent::SelectCampaign => "class EEUIECSSESelectCampaign",
        CampaignEvent::SelectScenario => "class EEUIECSSESelectScenario",
        CampaignEvent::Difficulty => "class EEUIECSSESelectDifficultyLevel",
        CampaignEvent::Start => "class EEUIECSSEStartScenario",
        CampaignEvent::Back => "class EEUIECSSEBack",
        CampaignEvent::MessageClosed => panic!("the callback has no event object"),
    }
}

fn intro_name(event: IntroEvent) -> &'static str {
    match event {
        IntroEvent::Open => "class EEUIESIEOpen",
        IntroEvent::Close => "class EEUIESIEClose",
        IntroEvent::Back => "class EEUIESIEBack",
        IntroEvent::Briefing => "class EEUIESIEBriefing",
        IntroEvent::Hints => "class EEUIESIEHints",
        IntroEvent::History => "class EEUIESIEHistory",
        IntroEvent::Map => "class EEUIESIEMap",
        IntroEvent::Movie => "class EEUIESIEMovie",
        IntroEvent::SoundOver => "class EEUIESIESoundOver",
        IntroEvent::Start => "class EEUIESIEStart",
        IntroEvent::Mouse => "class EEUISIEMouse",
    }
}

impl Driver {
    fn line(&mut self, text: &str) {
        self.out.push(format!("  {text}").into_bytes());
    }
    fn bytes(&mut self, parts: &[&[u8]]) {
        self.out.push(cat(&[b"  ", &cat(parts)]));
    }
    /// EEOpenSaveGameFile: found unless the hash says no or the name has no stem
    fn open_save(&mut self, name: &[u8], directory: &[u8]) -> bool {
        let ok = !hash(self.salt, name).is_multiple_of(3) && !name.starts_with(b".");
        self.bytes(&[b"opensave '", name, b"' '", directory, format!("' -> {}", if ok { 0 } else { 1 }).as_bytes()]);
        if ok {
            self.live += 1;
        }
        ok
    }
    fn find_file(&mut self, name: &[u8]) -> bool {
        let ok = !(hash(self.salt, name) >> 4).is_multiple_of(4);
        self.bytes(&[b"findfile '", name, format!("' -> {}", if ok { 0 } else { 1 }).as_bytes()]);
        if ok {
            self.live += 1;
        }
        ok
    }
    /// OpenMap, OpenMovie, OpenSound (k 0, 1, 2): the old file deleted, the media name with its extensions
    fn open_media(&mut self, k: usize) -> bool {
        if self.files[k].take().is_some() {
            self.live -= 1;
        }
        let stem = self.media[3 + k].clone();
        let (extensions, directory): (&[&[u8]], &[u8]) = match k {
            0 => (&[b".jpg", b".png"], b"Scenarios\\"),
            1 => (&[b".bik"], b"Movies\\"),
            _ => (&[b".mp3"], b"Sounds\\"),
        };
        for extension in extensions {
            let name = cat(&[&stem, extension]);
            if self.open_save(&name, directory) {
                self.files[k] = Some(name);
                return true;
            }
        }
        false
    }
    fn map_backdrop(&mut self, form: u32, file: &[u8]) {
        self.line("lockbackground");
        self.bytes(&[b"mapbackground -2 '", file, format!("' {form} 2").as_bytes()]);
        self.backgrounds.insert((form, -2), file.to_vec());
        self.bytes(&[b"backgroundopen '", file, b"'"]);
        self.line("unlockbackground");
    }
    fn remove_map_of(&mut self, form: u32) {
        if self.backgrounds.remove(&(form, -2)).is_some() {
            self.line(&format!("removebackground {form}:-2"));
        }
    }
    fn show(&mut self, control: u32, visible: bool) {
        self.line(&format!("mode {control} {}", visible as u8));
    }
    /// a text label's DeleteArray and AppendText
    fn set_label(&mut self, control: u32, text: &[u8]) {
        self.line(&format!("deletearray {control}"));
        self.bytes(&[format!("appendtext {control} '").as_bytes(), text, b"'"]);
        self.labels.insert(control, 1);
    }
    fn resource(&mut self, id: u32) -> Vec<u8> {
        self.line(&format!("string {id}"));
        format!("S{id}").into_bytes()
    }
    /// the campaign scenario's file (`None`: not found) and whether its header loads
    fn scenario_header(&mut self, name: &[u8]) -> Option<(Vec<u8>, bool)> {
        let file = cat(&[b"Scenarios\\een1ve1s_", name, b".scn"]);
        if !self.find_file(&file) {
            return None;
        }
        let loads = !(hash(self.salt, &file) >> 6).is_multiple_of(3);
        self.bytes(&[b"header '", &file, format!("' -> {}", if loads { 0 } else { 1 }).as_bytes()]);
        Some((file, loads))
    }
}

impl CampaignView for Driver {
    fn string(&mut self, id: u32, _: &mut World) -> Vec<u8> {
        self.resource(id)
    }
    fn difficulty(&mut self, _: &World) -> u32 {
        self.difficulty
    }
    fn all_open(&mut self, _: &World) -> bool {
        self.all_open
    }
    fn scenarios(&mut self, _: &mut World) -> Vec<Vec<u8>> {
        self.scenarios.clone()
    }
    fn completed(&mut self, _: &mut World) -> Vec<Vec<u8>> {
        let campaign = self.campaign.clone();
        self.bytes(&[
            b"progress 'default' '",
            &campaign,
            format!("' {} 0 -> {}", self.checksum, self.progress as u8).as_bytes(),
        ]);
        if self.progress {
            self.completed.clone()
        } else {
            Vec::new()
        }
    }
    fn progress(&mut self, completed: usize, scenarios: usize) -> Vec<u8> {
        self.line("string 31805");
        format!("P{completed} of {scenarios}").into_bytes()
    }
    fn description(&mut self, _: &mut World) -> Vec<u8> {
        self.description.clone()
    }
}

impl CampaignHost for Driver {
    fn show_difficulty(&mut self) {
        self.show(6, true);
        self.show(5, true);
    }
    fn set_trigger(&mut self, control: CampaignControl, trigger: CampaignTrigger, event: CampaignEvent) {
        let control = control.number();
        let trigger = match trigger {
            CampaignTrigger::SelectionChanged => 0x3eb,
            CampaignTrigger::ButtonUp => 0x3f0,
        };
        self.line(&format!("trigger {control} {trigger} {}", campaign_name(event)));
    }
    fn clear_scenarios(&mut self) {
        self.line("listclear 2");
        self.lists.get_mut(&2).unwrap().1.clear();
    }
    fn append_scenario(&mut self, text: &[u8]) {
        self.bytes(&[b"listappend 2 '", text, b"'"]);
        self.lists.get_mut(&2).unwrap().1.push(text.to_vec());
    }
    fn scenario_count(&mut self) -> u32 {
        self.lists[&2].1.len() as u32
    }
    fn scenario_line(&mut self, line: u32) -> Vec<u8> {
        self.lists[&2].1.get(line as usize).cloned().unwrap_or_default()
    }
    fn selected_line(&mut self) -> u32 {
        self.lists[&2].0
    }
    fn select_line(&mut self, line: u32) {
        self.line(&format!("listselect 2 {line} 1 0"));
        self.lists.get_mut(&2).unwrap().0 = line;
    }
    fn selected_campaign(&mut self) -> Vec<u8> {
        let (selection, lines) = &self.lists[&9];
        lines.get(*selection as usize).cloned().unwrap_or_default()
    }
    fn clear_difficulties(&mut self) {
        self.line("comboclear 6");
    }
    fn append_difficulty(&mut self, text: &[u8]) {
        self.bytes(&[b"comboappend 6 '", text, b"'"]);
    }
    fn selected_difficulty(&mut self) -> u32 {
        self.combo
    }
    fn select_difficulty(&mut self, level: u32) {
        self.line(&format!("combosel 6 {level}"));
    }
    fn set_description(&mut self, text: &[u8]) {
        self.set_label(4, text);
    }
    fn show_progress(&mut self, text: Option<&[u8]>) {
        self.show(10, text.is_some());
        if let Some(text) = text {
            self.set_label(10, text);
        }
    }
    fn remove_map(&mut self) {
        self.remove_map_of(33);
    }
    fn show_map(&mut self) {
        let file = b"Scenarios\\een1ve1s_campaign.png".to_vec();
        if self.find_file(&file) {
            self.map_backdrop(33, &file);
            self.live -= 1;
        }
    }
    fn open_intro(&mut self, _: &mut World) {
        self.line("openform 19");
    }
    fn close_screen(&mut self) {
        self.line("closeform 999");
    }
    fn report_and_close(&mut self, text: &[u8]) {
        self.bytes(&[b"display '", text, b"' 1 999 1 1"]);
    }

    fn show_single_player(&mut self, _: &mut World) {
        self.line("showsingle");
    }
    fn campaign_name(&mut self, _: &mut World) -> Vec<u8> {
        self.campaign.clone()
    }
    fn set_campaign_name(&mut self, name: &[u8]) {
        self.campaign = name.to_vec();
    }
    fn set_scenario_name(&mut self, name: &[u8]) {
        self.scenario_name = name.to_vec();
    }
    fn campaign_extension(&mut self, _: &mut World) -> Vec<u8> {
        b".ssa".to_vec()
    }
    fn built_in(&mut self, name: &[u8], _: &mut World) -> Option<u32> {
        match name {
            b"AOCRoman" => Some(1),
            b"Scenario 1" => Some(2),
            _ if name == "Zo\u{eb}".as_bytes() => Some(3),
            b"Last" => Some(4),
            _ => None,
        }
    }
    fn load_campaign(&mut self, name: &[u8], _: &mut World) -> Result<(), Vec<u8>> {
        let file = cat(&[b"Campaigns\\", name, b".ssa"]);
        self.bytes(&[b"load '", &file, format!("' 0 -> {}", self.loads as u8).as_bytes()]);
        if self.loads {
            Ok(())
        } else {
            Err(cat(&[b"error ", &file]))
        }
    }
    fn update_checksum(&mut self, _: &mut World) {
        self.checksum = hash(self.salt, &self.campaign) % 3 + 2;
        self.line(&format!("updatechecksum {}", self.checksum));
    }
    fn checksum(&mut self, _: &World) -> u32 {
        self.checksum
    }
    fn add_archive(&mut self, valid: bool, file: &[u8], _: &mut World) -> bool {
        let found = self.find_file(file);
        let added = found && valid;
        if added {
            self.bytes(&[b"setarchive '", file, b"'"]);
            self.line("addarchive 1");
            self.line("setdatapaths");
        }
        if found {
            self.live -= 1;
        }
        added
    }
    fn set_difficulty(&mut self, level: i32, _: &mut World) {
        let level = level as u32;
        self.manager_difficulty = level;
        self.difficulty = level;
        self.difficulty2 = level;
        self.line("writelock");
        self.options.1 = level;
        self.line("writeunlock");
    }
    fn scenario_loads(&mut self, name: &[u8], _: &mut World) -> bool {
        let Some((_, loads)) = self.scenario_header(name) else { return false };
        self.live -= 1;
        loads
    }
    fn prepare_intro(&mut self, name: &[u8], world: &mut World) -> bool {
        let Some((file, loads)) = self.scenario_header(name) else { return false };
        if !loads {
            self.live -= 1;
            return false;
        }
        self.update_checksum(world);
        if self.file.take().is_some() {
            self.live -= 1;
        }
        self.file = Some(file);
        self.flags.campaign = true;
        true
    }
}

impl IntroView for Driver {
    fn string(&mut self, id: u32, _: &mut World) -> Vec<u8> {
        self.resource(id)
    }
    fn text(&mut self, page: IntroPage, _: &mut World) -> Vec<u8> {
        self.media[match page {
            IntroPage::Briefing => 0,
            IntroPage::Hints => 1,
            IntroPage::History => 2,
        }]
        .clone()
    }
    fn flags(&mut self, _: &World) -> IntroFlags {
        self.flags
    }
    fn open_map(&mut self) -> bool {
        self.open_media(0)
    }
    fn open_sound(&mut self) -> bool {
        self.open_media(2)
    }
}

impl IntroHost for Driver {
    fn show_title(&mut self, text: Option<&[u8]>) {
        if let Some(text) = text {
            self.bytes(&[b"settext 8 '", text, b"' 1"]);
        }
        self.show(8, text.is_some());
    }
    fn show_button(&mut self, control: IntroControl, visible: bool) {
        self.show(control.number(), visible);
    }
    fn enable_buttons(&mut self) {
        self.line("groupenable");
    }
    fn show_background(&mut self, background: IntroBackground, visible: bool) {
        let id = background as u32;
        assert!(self.backgrounds.contains_key(&(19, id as i32)));
        self.line(&format!("visibility 19:{id} {}", visible as u8));
    }
    fn set_tab_stop(&mut self, stop: u32) {
        self.line(&format!("tabstop 19 {stop}"));
    }
    fn set_text(&mut self, text: &[u8]) {
        self.set_label(7, text);
    }
    fn clear_text(&mut self) {
        self.line("deletearray 7");
        self.labels.insert(7, 0);
    }
    fn text_lines(&mut self) -> u32 {
        self.labels[&7] as u32
    }
    fn scroll_to(&mut self, line: u32) {
        self.line(&format!("startline {line}"));
    }
    fn remove_map(&mut self) {
        self.remove_map_of(19);
    }
    fn show_map(&mut self) {
        let map = if self.open_media(0) { self.files[0].clone().unwrap() } else { Vec::new() };
        let file = cat(&[b"Scenarios\\", &map]);
        if self.backgrounds.get(&(19, -2)) != Some(&file) {
            self.remove_map_of(19);
            if self.open_media(0) {
                self.map_backdrop(19, &file);
            }
        }
    }
    fn post_event(&mut self, event: IntroEvent, world: &mut World) {
        self.line(&format!("postevent {} 999", intro_name(event)));
        let state = self.state.clone();
        intro_event(self, &state, event, world);
    }
    fn queue_event(&mut self, event: IntroEvent) {
        self.triggers.push(event);
    }
    fn open_scenario_load(&mut self, _: &mut World) {
        self.line("openform 20");
    }
    fn open_main_game(&mut self) {
        self.line("openform 11");
    }
    fn close_screen(&mut self) {
        self.line("closeform 999");
    }
    fn stop_blinking(&mut self) {
        self.line("blinking 109 0");
        self.line("mode 235 0");
        self.line("blinking 235 0");
    }
    fn sleep(&mut self, milliseconds: u32) {
        self.line(&format!("sleep {milliseconds}"));
    }

    fn stop_sound(&mut self, sound: InstanceId, _: &World) {
        self.line(&format!("soundstop {} 0", sound.raw()));
    }
    fn play_sound(&mut self) -> Option<InstanceId> {
        let sound = if self.open_media(2) { self.files[2].clone().unwrap() } else { Vec::new() };
        let file = cat(&[b"Sounds\\", &sound]);
        self.line("latency 500");
        let id = self.next_sound;
        self.next_sound += 1;
        self.bytes(&[b"loadsound '", &file, format!("' 49 -> {id}").as_bytes()]);
        self.line(&format!("register 7 {id}"));
        InstanceId::from_raw(id)
    }
    fn set_sound_latency(&mut self, milliseconds: u32, _: &World) {
        self.line(&format!("latency {milliseconds}"));
    }
    fn mute(&mut self, _: &World) {
        self.line("mastervolume 0");
    }

    fn set_scroll_to_end(&mut self, enabled: bool) {
        self.flags.scroll_to_end = enabled;
    }
    fn clear_in_game(&mut self) {
        self.flags.in_game = false;
    }
    fn clear_loading(&mut self) {
        self.flags.loading = false;
    }
    fn take_scenario(&mut self) -> bool {
        let Some(name) = self.file.take() else { return false };
        self.live -= 1;
        if self.open_save(&name, b"Scenarios\\") || self.find_file(&name) {
            self.file = Some(name.clone());
            self.spec = name;
            return true;
        }
        false
    }
    fn post_load(&mut self) {
        let spec = self.spec.clone();
        self.bytes(&[b"postload '", &spec, b"'"]);
    }
    fn start_game(&mut self, campaign: bool, _: &mut World) {
        self.line("writelock");
        self.line("setdefaults");
        if campaign {
            self.options.0 = 4;
            self.options.1 = self.manager_difficulty;
            self.options.2 = self.campaign.clone();
            self.options.3 = self.scenario_name.clone();
            self.options.4 = Vec::new();
        } else {
            self.options.0 = 1;
            self.last = self.spec[..self.spec.len() - 4].to_vec();
        }
        self.options.5 = self.spec.clone();
        self.line("writeunlock");
        self.line("server EEName 0");
        self.line("startthreads");
        self.line("localinput 255 startloading 1 0");
    }
}

/// A header line's tokens: words, quoted texts and tagged quoted texts (`s'..'`).
enum Token {
    Word(String),
    Quoted(Vec<u8>),
    Tagged(u8, Vec<u8>),
}

fn tokens(line: &[u8]) -> Vec<Token> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < line.len() {
        if line[i] == b' ' {
            i += 1;
            continue;
        }
        let tagged = i + 1 < line.len() && line[i + 1] == b'\'' && line[i] != b'\'';
        let start = if tagged { i + 1 } else { i };
        if line[start] == b'\'' {
            let end = start + 1 + line[start + 1..].iter().position(|&b| b == b'\'').unwrap();
            let text = line[start + 1..end].to_vec();
            out.push(if tagged { Token::Tagged(line[i], text) } else { Token::Quoted(text) });
            i = end + 1;
        } else {
            let end = line[i..].iter().position(|&b| b == b' ').map_or(line.len(), |p| i + p);
            out.push(Token::Word(String::from_utf8_lossy(&line[i..end]).into_owned()));
            i = end;
        }
    }
    out
}

/// An event of one of the two forms.
#[derive(Clone, Copy)]
enum Kind {
    Campaign(CampaignEvent),
    Intro(IntroEvent),
}

const KINDS: [Kind; 19] = [
    Kind::Campaign(CampaignEvent::Open),
    Kind::Campaign(CampaignEvent::SelectCampaign),
    Kind::Campaign(CampaignEvent::SelectScenario),
    Kind::Campaign(CampaignEvent::Difficulty),
    Kind::Campaign(CampaignEvent::Start),
    Kind::Campaign(CampaignEvent::Back),
    Kind::Campaign(CampaignEvent::Close),
    Kind::Campaign(CampaignEvent::MessageClosed),
    Kind::Intro(IntroEvent::Open),
    Kind::Intro(IntroEvent::Close),
    Kind::Intro(IntroEvent::Back),
    Kind::Intro(IntroEvent::Briefing),
    Kind::Intro(IntroEvent::Hints),
    Kind::Intro(IntroEvent::History),
    Kind::Intro(IntroEvent::Map),
    Kind::Intro(IntroEvent::Movie),
    Kind::Intro(IntroEvent::SoundOver),
    Kind::Intro(IntroEvent::Start),
    Kind::Intro(IntroEvent::Mouse),
];

#[test]
fn replays_the_cpp_golden() {
    let sim_world = &mut ee_sim::World::new();
    let lines: Vec<&[u8]> =
        GOLDEN.split(|&b| b == b'\n').map(|l| l.strip_suffix(b"\r").unwrap_or(l)).filter(|l| !l.is_empty()).collect();
    let starts: Vec<usize> = (0..lines.len()).filter(|&i| lines[i].starts_with(b"case ")).collect();
    assert_eq!(starts.len(), 2000);
    let mut d = Driver { next_sound: 40, ..Default::default() };
    // (the original's zeroed static: a close before any open stopped instance 0)
    d.state.borrow_mut().sound = InstanceId::from_raw(0);
    let mut seen = [0usize; 20];
    for (n, &a) in starts.iter().enumerate() {
        let b = starts.get(n + 1).copied().unwrap_or(lines.len());
        let t = tokens(lines[a]);
        let word = |k: usize| match &t[k] {
            Token::Word(w) => w.clone(),
            _ => panic!("case {n} token {k}"),
        };
        let quoted = |k: usize| match &t[k] {
            Token::Quoted(q) => q.clone(),
            _ => panic!("case {n} token {k}"),
        };
        let num = |k: usize| word(k).parse::<u32>().unwrap();
        let kind = num(3) as usize;
        d.salt = num(5);
        d.loads = num(7) == 1;
        d.progress = num(9) == 1;
        d.campaign = quoted(11);
        d.description = if num(13) == 1 { b"the description".to_vec() } else { Vec::new() };
        d.all_open = num(15) == 1;
        d.checksum = num(17);
        d.difficulty = num(19);
        d.flags = IntroFlags {
            in_game: num(21) == 1,
            loading: num(22) == 1,
            campaign: num(23) == 1,
            scroll_to_end: num(24) == 1,
        };
        let file = quoted(26);
        d.file = (!file.is_empty()).then_some(file);
        for k in 0..6 {
            d.media[k] = quoted(28 + k);
        }
        let mut k = 34;
        d.scenarios.clear();
        d.completed.clear();
        while let Token::Tagged(tag, text) = &t[k] {
            if *tag == b's' {
                d.scenarios.push(text.clone())
            } else {
                d.completed.push(text.clone())
            }
            k += 1;
        }
        d.lists.clear();
        for list in [2u32, 9, 300] {
            assert_eq!(word(k), format!("list{list}"));
            let selection = num(k + 1);
            k += 2;
            let mut texts = Vec::new();
            while let Token::Quoted(q) = &t[k] {
                texts.push(q.clone());
                k += 1;
            }
            d.lists.insert(list, (selection, texts));
        }
        d.labels.clear();
        for label in [4u32, 7, 8, 10] {
            assert_eq!(word(k), format!("label{label}"));
            d.labels.insert(label, num(k + 1) as usize);
            k += 2;
        }
        d.combo = num(k + 1);
        d.live = word(k + 3).parse().unwrap();
        k += 4;
        d.backgrounds.clear();
        while k < t.len() {
            let at = word(k + 1);
            let (form, id) = at.split_once(':').unwrap();
            d.backgrounds.insert((form.parse().unwrap(), id.parse().unwrap()), quoted(k + 2));
            k += 3;
        }
        d.out = vec![lines[a].to_vec()];
        if kind == 19 {
            for id in 0..140u32 {
                if let Some(event) = IntroEvent::of_control(id) {
                    d.line(&format!("factory {id} {}", intro_name(event)));
                }
                match id {
                    7 => d.line(&format!("formfactory 7 {}", intro_name(IntroEvent::Open))),
                    10 => d.line(&format!("formfactory 10 {}", intro_name(IntroEvent::Close))),
                    _ => {}
                }
            }
        } else {
            match KINDS[kind] {
                Kind::Campaign(event) => {
                    if event != CampaignEvent::MessageClosed {
                        d.line(&format!("event {}", campaign_name(event)));
                    }
                    campaign_event(&mut d, event, sim_world);
                }
                Kind::Intro(event) => {
                    d.line(&format!("event {}", intro_name(event)));
                    let state = d.state.clone();
                    intro_event(&mut d, &state, event, sim_world);
                }
            }
        }
        for code in std::mem::take(&mut d.triggers) {
            d.line(&format!("totrigger {} 19", intro_name(code)));
        }
        let intro_file = d.file.clone().unwrap_or_default();
        let result = cat(&[
            b"  result name '",
            &d.campaign,
            b"' scenario '",
            &d.scenario_name,
            format!(
                "' campaign {} difficulty {} {} options {} {} '",
                d.manager_difficulty, d.difficulty, d.difficulty2, d.options.0, d.options.1
            )
            .as_bytes(),
            &d.options.2,
            b"' '",
            &d.options.3,
            b"' '",
            &d.options.4,
            b"' '",
            &d.options.5,
            format!(
                "' intro {} {} {} {} file '",
                d.flags.in_game as u8, d.flags.loading as u8, d.flags.campaign as u8, d.flags.scroll_to_end as u8
            )
            .as_bytes(),
            &intro_file,
            format!("' files {} last '", d.live).as_bytes(),
            &d.last,
            b"'",
        ]);
        d.out.push(result);
        // (a message's line break splits it as the golden's lines)
        let got: Vec<Vec<u8>> = d
            .out
            .iter()
            .flat_map(|l| l.split(|&b| b == b'\n').map(|s| s.to_vec()).collect::<Vec<_>>())
            .filter(|l| !l.is_empty())
            .collect();
        let want: Vec<Vec<u8>> = lines[a..b].iter().map(|l| l.to_vec()).collect();
        for (i, (got, want)) in got.iter().zip(&want).enumerate() {
            assert_eq!(String::from_utf8_lossy(got), String::from_utf8_lossy(want), "case {n} line {i}");
        }
        assert_eq!(got.len(), want.len(), "case {n}");
        seen[kind] += 1;
    }
    assert!(seen.iter().all(|&s| s > 50), "{seen:?}");
}

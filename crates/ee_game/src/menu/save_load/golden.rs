//! The load and save screens against the real C++: a scratch driver (`build/sc6/save_load_driver.cpp`) ran the
//! unmodified `EEUIESaveLoadEvents.cpp`, `EEUIESinglePlayerLoadEvents.cpp` and `EEUIEScenarioLoadEvents.cpp` (and the
//! three control-event factories, the form events and `EEUIESPLECancel` as `EEUIManager.cpp` had them) over fake
//! forms, file lists, manager, user interface thread, server, save objects, files, headers and strings, the real
//! `UWideString`: 2,000 cases of the screens' 18 events and a sweep of the factories with the free camera, the current
//! form, the session, the pause, the turns, the server and its cast, the screen, the editor, the saved main form, the
//! question's answer, the files' outcomes (found, opened, valid, a header), the edit box, the last names and the two
//! lists' lines and selections; the saved flag, the save objects, the time, the intro's file and the lobby carried from
//! case to case (`golden_save_load.txt`). The replay runs [`dispatch`] over a host that prints what the driver's fakes
//! print for each host call. The driver relinked over `EEScreens.cpp` and this crate prints the same file, and the same
//! on seeds 2-4 at ten times the size.

use super::*;
use ee_base::plat_core::utf8;

const GOLDEN: &[u8] = include_bytes!("../golden_save_load.txt");

#[derive(Default, Clone)]
struct List {
    selection: u32,
    has: bool,
    lines: Vec<Vec<u8>>,
}

#[derive(Default)]
struct Driver {
    submitted: bool,
    out: Vec<Vec<u8>>,
    // the case's inputs
    free: bool,
    current: u32,
    multi: bool,
    paused: bool,
    cts: u32,
    server: bool,
    cast: bool,
    active: bool,
    editor: bool,
    main: bool,
    answer: u32,
    salt: u32,
    edit: Vec<u8>,
    lists: [List; 2], // controls 3 and 4
    extensions: [Vec<Vec<u8>>; 2],
    // carried from case to case
    saved_name: Vec<u8>,
    scenario_name: Vec<u8>,
    time: u32,
    objects: u32,
    pending: (u32, i32), // the pending save object's number and references
    live: i32,
    intro: Vec<u8>,
    movie: usize,
    load_type: i64,
    lobby_type: u32,
    lobby_map: Vec<u8>,
}

fn cat(parts: &[&[u8]]) -> Vec<u8> {
    parts.concat()
}

fn hash(salt: u32, text: &[u8]) -> u32 {
    text.iter().fold(salt, |h, &b| h.wrapping_mul(31).wrapping_add(b as u32))
}

fn event_name(event: SaveLoadEvent) -> &'static str {
    match event {
        SaveLoadEvent::Activate => "class EEUIESLEActivateForm",
        SaveLoadEvent::Delete
        | SaveLoadEvent::SavedGames(PickerEvent::Delete)
        | SaveLoadEvent::Scenarios(PickerEvent::Delete) => "class EEUIESLEDeleteFile",
        SaveLoadEvent::Load(FileKind::SavedGame) => "class EEUIESLELoadFile '.ees' 'Saved Games\\'",
        SaveLoadEvent::Load(FileKind::Scenario) => "class EEUIESLELoadFile '.scn' 'Scenarios\\'",
        SaveLoadEvent::Save(FileKind::SavedGame) => "class EEUIESLESaveFile '.ees' ''",
        SaveLoadEvent::Save(FileKind::Scenario) => "class EEUIESLESaveFile '.scn' 'data\\Scenarios\\'",
        SaveLoadEvent::OpenSave(FileKind::SavedGame) => "class EEUIESLSaveScreen '.ees' 'data\\Saved Games\\'",
        SaveLoadEvent::OpenSave(FileKind::Scenario) => "class EEUIESLSaveScreen '.scn' 'data\\Scenarios\\'",
        SaveLoadEvent::OpenLoad(FileKind::SavedGame) => "class EEUIESLLoadScreen '.ees' 'data\\Saved Games\\'",
        SaveLoadEvent::OpenLoad(FileKind::Scenario) => "class EEUIESLLoadScreen '.scn' 'data\\Scenarios\\'",
        SaveLoadEvent::ShowSelected => "class EEUIESLDisplayNewFile",
        SaveLoadEvent::CancelSave => "class EEUIESLECancelSave",
        SaveLoadEvent::SavedGames(PickerEvent::Open) => "class EEUIESPLEOpen",
        SaveLoadEvent::SavedGames(PickerEvent::Fill) => "class EEUIESPLLoadScreen '.ees' 'data\\Saved Games\\'",
        SaveLoadEvent::SavedGames(PickerEvent::Load) => "class EEUIESPLELoadFile '.ees' 'Saved Games\\'",
        SaveLoadEvent::SavedGames(PickerEvent::Cancel) => "class EEUIESPLECancel",
        SaveLoadEvent::Scenarios(PickerEvent::Open) => "class EEUIESCLEOpen",
        SaveLoadEvent::Scenarios(PickerEvent::Fill) => "class EEUIESCLLoadScreen '.scn' 'data\\Scenarios\\'",
        SaveLoadEvent::Scenarios(PickerEvent::Load) => "class EEUIESCLELoadFile '.scn' 'Scenarios\\'",
        SaveLoadEvent::Scenarios(PickerEvent::Cancel) => "class EEUIESCLECancel",
        SaveLoadEvent::Saved | SaveLoadEvent::CancelLoad => panic!("event {event:?}"),
    }
}

impl Driver {
    fn line(&mut self, text: &str) {
        self.out.push(format!("  {text}").into_bytes());
    }
    fn bytes(&mut self, parts: &[&[u8]]) {
        self.out.push(cat(&[b"  ", &cat(parts)]));
    }
    fn list(&mut self, control: u32) -> &mut List {
        &mut self.lists[(control - 3) as usize]
    }
    fn time(&mut self) -> u32 {
        self.time += 7;
        self.time
    }
    /// EEOpenSaveGameFile: its result, and whether it made a file
    fn open_save(&mut self, file: &[u8], directory: &[u8]) -> (bool, bool) {
        let h = hash(self.salt, file);
        let ok = !h.is_multiple_of(5);
        self.bytes(&[b"opensave '", file, b"' '", directory, format!("' -> {}", if ok { 0 } else { 1 }).as_bytes()]);
        let made = ok || h % 7 == 1;
        if made {
            self.live += 1;
        }
        (ok, made)
    }
    fn release_pending(&mut self) {
        self.pending.1 -= 1;
        if self.pending.1 == 0 {
            self.line(&format!("release #{}", self.pending.0));
        }
    }
    fn send(&mut self, sim_world: &mut ee_sim::World) {
        self.line(&format!("sendall #{} 15000 12", self.pending.0));
        dispatch(self, SaveLoadEvent::Saved, sim_world);
    }
    fn post(&mut self, sim_world: &mut ee_sim::World) {
        self.line(&format!("postaction #{}", self.pending.0));
        self.pending.1 += 1;
        self.release_pending();
        dispatch(self, SaveLoadEvent::Saved, sim_world);
    }
}

/// The form a save has; `Driver::pending` counts its references.
enum Pending {
    Request,
    Action,
}

impl SaveLoadHost for Driver {
    type Save = Pending;
    fn pause_server(&mut self) {
        if self.cast && !self.paused {
            self.line("pausegame");
            self.line("postpause 1");
        }
    }
    fn submit_save(&mut self, save: Pending, world: &mut ee_sim::World) {
        match save {
            Pending::Request => self.send(world),
            Pending::Action => self.post(world),
        }
    }
    fn open_saved_main_form(&mut self, _world: &mut ee_sim::World) {
        self.line("openform 11");
    }
    fn post_event(&mut self, event: SaveLoadEvent, world: &mut ee_sim::World) {
        self.line(&format!("postevent {} 999", event_name(event)));
        dispatch(self, event, world);
    }

    fn cancel_load(&mut self, _: &World) {
        unreachable!("the recording has no in-game load cancelled");
    }
    fn open_screen(&mut self, screen: ScreenId, _: &mut World) {
        self.line(&format!("openform {}", screen.number()));
    }
    fn close_screen(&mut self) {
        self.line("closeform 999");
    }
    fn push(&mut self, screen: ScreenId, _: &mut World) {
        self.line(&format!("push {}", screen.number()));
    }
    fn swap(&mut self, screen: ScreenId, _: &mut World) {
        self.line(&format!("swap {}", screen.number()));
    }
    fn pop(&mut self, _: &mut World) {
        self.line("pop");
    }
    fn current_form_is(&mut self, screen: ScreenId) -> bool {
        self.current == screen.number()
    }
    fn message(&mut self, text: &[u8]) {
        self.bytes(&[b"display '", text, b"' 1 999 0 1"]);
    }
    fn pending_save_name(&mut self) -> Option<Vec<u8>> {
        (!self.submitted).then(|| self.edit.clone())
    }
    fn set_save_submitted(&mut self, submitted: bool) {
        self.submitted = submitted;
    }
    fn show_name(&mut self, text: &[u8]) {
        self.bytes(&[b"settext 5 '", text, b"'"]);
    }
    fn selected(&mut self, screen: Option<ScreenId>, list: FileList) -> Option<Vec<u8>> {
        let control = list as u32;
        assert!(screen.is_none_or(|screen| (screen, control) == (ScreenId::SaveGame, 4)));
        let list = self.list(control);
        if list.lines.is_empty() || !list.has || list.selection == u32::MAX {
            return None;
        }
        Some(list.lines.get(list.selection as usize).cloned().unwrap_or_default())
    }
    fn fill(&mut self, screen: ScreenId, list: FileList, directory: &[u8], extension: &[u8], name: &[u8]) {
        let control = list as u32;
        assert_eq!(control, if screen == ScreenId::ScenarioPicker { 3 } else { 4 });
        self.line("volume 'C:'");
        self.bytes(&[b"directory '\\Game\\", directory, b"'"]);
        self.line("adddirectory 1");
        self.line(&format!("searchpaths {control} 1"));
        self.line(&format!("createentries {control} 1"));
        self.extensions[(control - 3) as usize].push(extension.to_vec());
        if let Some(i) = self.list(control).lines.iter().position(|l| *l == name) {
            self.line(&format!("listselect {control} {i} 1 0"));
        }
    }
    fn ask_delete(&mut self, list: FileList, text: &[u8]) {
        let control = list as u32;
        self.bytes(&[b"question '", text, format!("' 1 1 0 {}", self.answer).as_bytes()]);
        if self.answer == 1 {
            self.line(&format!("deletefile {control}"));
        }
    }
    fn free_camera(&mut self, _: &World) -> bool {
        self.free
    }
    fn is_multiplayer(&mut self, _: &World) -> bool {
        self.multi
    }
    fn is_server(&mut self, _: &World) -> bool {
        self.server
    }
    fn screen_active(&mut self, _: &World) -> bool {
        self.active
    }
    fn in_editor(&mut self) -> bool {
        self.editor
    }
    fn has_saved_main_form(&mut self, _: &World) -> bool {
        self.main
    }
    fn ticks_processed(&mut self, _: &World) -> u32 {
        self.cts
    }
    fn extension(&mut self, kind: FileKind, _: &mut World) -> Vec<u8> {
        match kind {
            FileKind::SavedGame => b".ees".to_vec(),
            FileKind::Scenario => b".scn".to_vec(),
        }
    }
    fn last_name(&mut self, kind: FileKind, _: &mut World) -> Vec<u8> {
        match kind {
            FileKind::SavedGame => self.saved_name.clone(),
            FileKind::Scenario => self.scenario_name.clone(),
        }
    }
    fn set_last_name(&mut self, kind: FileKind, name: &[u8]) {
        match kind {
            FileKind::SavedGame => self.saved_name = name.to_vec(),
            FileKind::Scenario => self.scenario_name = name.to_vec(),
        }
    }
    fn file_exists(&mut self, file: &[u8], directory: &[u8]) -> bool {
        self.bytes(&[b"file '", file, b"'"]);
        self.bytes(&[b"directory '\\Game\\", directory, b"'"]);
        let ok = (hash(self.salt, file) >> 3).is_multiple_of(3);
        self.bytes(&[b"open '", file, format!("' 1 -> {}", if ok { 0 } else { 1 }).as_bytes()]);
        if ok {
            self.line("close");
        }
        ok
    }
    fn post_load(&mut self, file: &[u8], directory: &[u8]) -> bool {
        let (ok, _) = self.open_save(file, directory);
        if !ok {
            return false;
        }
        self.bytes(&[b"postload '", file, b"'"]);
        self.live -= 1;
        true
    }
    fn load_saved_game(&mut self, file: &[u8], directory: &[u8], _: &mut World) {
        let (ok, made) = self.open_save(file, directory);
        let h = hash(self.salt, file);
        if ok {
            let opened = !(h >> 5).is_multiple_of(4);
            self.bytes(&[b"fileopen '", file, format!("' 1 -> {}", if opened { 0 } else { 1 }).as_bytes()]);
            if opened {
                let valid = !(h >> 7).is_multiple_of(3);
                self.bytes(&[b"validate '", file, format!("' -> {}", valid as u8).as_bytes()]);
                if !valid {
                    self.bytes(&[b"display 'invalid ", file, b"' 1 999 0 1"]);
                    self.live -= 1;
                    return;
                }
                self.line("setdefaults");
                self.lobby_type = 2;
                self.lobby_map = file.to_vec();
                self.saved_name = file[..file.len() - 4].to_vec();
                self.live -= 1;
                self.line("server EEName 0 0 0 1 1");
                self.line("startthreads");
                self.load_type = 2;
                let time = self.time();
                self.line(&format!("localinput 255 startloading 1 {time}"));
                return;
            }
        }
        if made {
            self.live -= 1;
        }
    }
    fn load_intro(&mut self, file: &[u8], directory: &[u8], _: &mut World) -> bool {
        let (ok, _) = self.open_save(file, directory);
        if !ok {
            return false;
        }
        let loaded = !(hash(self.salt, file) >> 9).is_multiple_of(3);
        self.bytes(&[b"header '", file, format!("' 12 34 -> {}", if loaded { 0 } else { 1 }).as_bytes()]);
        if !loaded {
            self.live -= 1;
            return false;
        }
        self.movie = utf8::char_len(&cat(&[b"movie of ", file]));
        if !self.intro.is_empty() {
            self.live -= 1;
        }
        self.intro = file.to_vec();
        self.scenario_name = file[..file.len() - 4].to_vec();
        true
    }
    fn save_request(&mut self, text: &[u8]) -> Pending {
        self.objects += 1;
        self.pending = (self.objects, 1);
        let time = self.time();
        self.bytes(&[
            b"savemessage #",
            format!("{} '", self.objects).as_bytes(),
            text,
            format!("' {time} 0 0 {} 0", self.cts).as_bytes(),
        ]);
        Pending::Request
    }
    fn save_action(&mut self, file: &[u8], directory: &[u8]) -> Pending {
        self.objects += 1;
        self.pending = (self.objects, 1);
        self.bytes(&[b"saveaction #", format!("{} '", self.objects).as_bytes(), file, b"' 1 '", directory, b"'"]);
        Pending::Action
    }
    fn ask_overwrite(&mut self, save: Pending, text: &[u8], world: &mut World) {
        self.bytes(&[b"question '", text, format!("' 1 1 1 {}", self.answer).as_bytes()]);
        match self.answer {
            1 => self.submit_save(save, world),
            2 => self.release_pending(),
            _ => {}
        }
    }
    fn string(&mut self, id: u32, _: &mut World) -> Vec<u8> {
        self.line(&format!("string {id}"));
        format!("S{id}").into_bytes()
    }
}

/// The quoted texts of a part of a header line, in order.
fn quoted(line: &[u8]) -> Vec<Vec<u8>> {
    line.split(|&b| b == b'\'').skip(1).step_by(2).map(|t| t.to_vec()).collect()
}

fn find(line: &[u8], key: &[u8]) -> usize {
    line.windows(key.len()).position(|w| w == key).unwrap()
}

/// A list's part of the header: `SELECTION HAS 'line'...`.
fn parse_list(part: &[u8]) -> List {
    let text = String::from_utf8_lossy(part).into_owned();
    let t: Vec<&str> = text.trim().split(' ').collect();
    List { selection: t[0].parse().unwrap(), has: t[1] == "1", lines: quoted(part) }
}

#[test]
fn a_repeated_save_waits_for_activation_even_after_editing_the_name() {
    let mut world = ee_sim::World::new();
    let mut driver = Driver { edit: b"first".to_vec(), ..Default::default() };
    dispatch(&mut driver, SaveLoadEvent::Saved, &mut world);
    driver.edit = b"second".to_vec();
    for kind in [FileKind::SavedGame, FileKind::Scenario] {
        dispatch(&mut driver, SaveLoadEvent::Save(kind), &mut world);
    }
    assert!(driver.out.is_empty());
    dispatch(&mut driver, SaveLoadEvent::Activate, &mut world);
    assert_eq!(driver.pending_save_name(), Some(b"second".to_vec()));
}

#[test]
fn replays_the_cpp_golden() {
    let sim_world = &mut ee_sim::World::new();
    // the driver's text-mode stdout ends its lines CR LF
    let lines: Vec<&[u8]> =
        GOLDEN.split(|&b| b == b'\n').map(|l| l.strip_suffix(b"\r").unwrap_or(l)).filter(|l| !l.is_empty()).collect();
    let starts: Vec<usize> = (0..lines.len()).filter(|&i| lines[i].starts_with(b"case ")).collect();
    assert_eq!(starts.len(), 2000);
    let mut d = Driver {
        saved_name: b"Game 1".to_vec(),
        scenario_name: b"My Scenario".to_vec(),
        time: 1000,
        ..Default::default()
    };
    let mut seen = [0usize; 19];
    for (n, &a) in starts.iter().enumerate() {
        let b = starts.get(n + 1).copied().unwrap_or(lines.len());
        let head = lines[a];
        let edit_at = find(head, b" edit '");
        let fields = String::from_utf8_lossy(&head[..edit_at]).into_owned();
        let t: Vec<&str> = fields.split(' ').collect();
        let field = |key: &str| t[t.iter().position(|&s| s == key).unwrap() + 1];
        let flag = |key: &str| field(key) == "1";
        let kind: usize = field("kind").parse().unwrap();
        let scenario = flag("scenario");
        d.free = flag("free");
        d.current = field("current").parse().unwrap();
        d.multi = flag("multi");
        d.paused = flag("paused");
        d.cts = field("cts").parse().unwrap();
        d.server = flag("server");
        d.cast = flag("cast");
        d.active = flag("active");
        d.editor = flag("editor");
        d.main = flag("main");
        d.answer = field("answer").parse().unwrap();
        d.salt = field("salt").parse().unwrap();
        let l3 = find(head, b" list3 ");
        let l4 = find(head, b" list4 ");
        let names = quoted(&head[edit_at..l3]);
        d.edit = names[0].clone();
        d.saved_name = names[1].clone();
        d.scenario_name = names[2].clone();
        d.lists = [parse_list(&head[l3 + 7..l4]), parse_list(&head[l4 + 7..])];
        d.out = vec![head.to_vec()];
        let event = match kind {
            0 => Some(SaveLoadEvent::Activate),
            1 => SaveLoadEvent::of_control(if scenario { 11 } else { 12 }, d.active, d.editor),
            2 => SaveLoadEvent::of_control(if scenario { 13 } else { 17 }, d.active, d.editor),
            3 => SaveLoadEvent::of_control(14, d.active, d.editor),
            4 => Some(SaveLoadEvent::OpenSave(FileKind::of(scenario))),
            5 => Some(SaveLoadEvent::OpenLoad(FileKind::of(scenario))),
            6 => SaveLoadEvent::of_control(20, d.active, d.editor),
            7 => SaveLoadEvent::of_control(16, d.active, d.editor),
            8 => Some(SaveLoadEvent::SavedGames(PickerEvent::Open)),
            9 => Some(SaveLoadEvent::SavedGames(PickerEvent::Fill)),
            10 => SaveLoadEvent::of_saved_games_control(if scenario { 41 } else { 42 }),
            11 => SaveLoadEvent::of_saved_games_control(43),
            12 => SaveLoadEvent::of_saved_games_control(44),
            13 => Some(SaveLoadEvent::Scenarios(PickerEvent::Open)),
            14 => Some(SaveLoadEvent::Scenarios(PickerEvent::Fill)),
            15 => SaveLoadEvent::of_scenarios_control(if scenario { 101 } else { 102 }),
            16 => SaveLoadEvent::of_scenarios_control(103),
            17 => SaveLoadEvent::of_scenarios_control(104),
            _ => None,
        };
        if kind == 18 {
            for id in 0..112u32 {
                let made = [
                    if id == 15 {
                        Some(format!("class EEUIECancel {}", if d.active { 11 } else { 40 }))
                    } else {
                        SaveLoadEvent::of_control(id, d.active, d.editor).map(|e| event_name(e).to_string())
                    },
                    SaveLoadEvent::of_scenarios_control(id).map(|e| event_name(e).to_string()),
                    SaveLoadEvent::of_saved_games_control(id).map(|e| event_name(e).to_string()),
                ];
                for (k, name) in made.iter().enumerate() {
                    if let Some(name) = name {
                        d.line(&format!("factory {k} {id} {name}"));
                    }
                }
                match id {
                    11 => {
                        d.line(&format!("formfactory 11 {}", event_name(SaveLoadEvent::SavedGames(PickerEvent::Open))))
                    }
                    12 => {
                        d.line(&format!("formfactory 12 {}", event_name(SaveLoadEvent::Scenarios(PickerEvent::Open))))
                    }
                    _ => {}
                }
            }
        } else {
            let event = event.unwrap();
            d.line(&format!("event {}", event_name(event)));
            dispatch(&mut d, event, sim_world);
        }
        for i in 0..2 {
            for e in std::mem::take(&mut d.extensions[i]) {
                d.bytes(&[format!("extension {} '", i + 3).as_bytes(), &e, b"'"]);
            }
        }
        let result = cat(&[
            b"  result saved '",
            &d.saved_name,
            b"' scen '",
            &d.scenario_name,
            format!("' files {} loadtype {} intro '", d.live, d.load_type).as_bytes(),
            &d.intro,
            format!("' 0 {} lobby {} '", d.movie, d.lobby_type).as_bytes(),
            &d.lobby_map,
            b"' 0",
        ]);
        d.out.push(result);
        let want: Vec<Vec<u8>> = lines[a..b].iter().map(|l| l.to_vec()).collect();
        for (i, (got, want)) in d.out.iter().zip(&want).enumerate() {
            assert_eq!(String::from_utf8_lossy(got), String::from_utf8_lossy(want), "case {n} line {i}");
        }
        assert_eq!(d.out.len(), want.len(), "case {n}");
        seen[kind] += 1;
    }
    assert!(seen.iter().all(|&s| s > 50), "{seen:?}");
}

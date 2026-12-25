//! Replay the original lobby recording with the game and model effects preserved.
//! The 98 retired multiplayer activations exercise the shared LobbyOpen. Their button
//! bindings are seeded once. The trace omits drawing, keyboard capture and ping timers.
//! Slot ping values remain part of the game data checked after a player change. The texts and the visibility of the
//! setup's own controls ([`crate::lobby::recorded`]) are the iced screen's now.

use ee_sim::ai::seat::ComputerEngine;
use std::cell::RefCell;
use std::collections::BTreeMap;

use super::*;
use crate::lobby::recorded::is_shown_only;
use crate::lobby::setup::Flag;

const GOLDEN: &[u8] = include_bytes!("../golden_lobby_form.txt");

thread_local! {
    static STATE: RefCell<LobbyForm> = const { RefCell::new(LobbyForm::new()) };
}

const NAMES: [&[u8]; 6] = [b"Max", "Zo\u{eb}".as_bytes(), b"Computer", b"", b"Bob", b"Long player name"];

fn event_name(event: Option<LobbyEvent>) -> &'static str {
    event.map_or("null", name_of)
}

/// The toolkit's number of what fires an event (lle/UIControl.h).
fn trigger_number(fire: Fire) -> u32 {
    match fire {
        Fire::Checked => 1001,
        Fire::Unchecked => 1002,
        Fire::Selection => 1003,
        Fire::ButtonUp => 1008,
        Fire::RightUp => 1014,
    }
}

/// The load screen's list double-clicked.
const DOUBLE_CLICK: u32 = 1004;

/// The load screen's controls are recorded as this and their number.
const LOAD_SCREEN: u32 = 400;

/// An event's class name.
fn name_of(event: LobbyEvent) -> &'static str {
    match event {
        LobbyEvent::CancelLoad => "class EEUIELECancelLoad",
        LobbyEvent::LoadSavedGame => "class EEUIELELoadSavedGame",
        LobbyEvent::OpenLoadSavedGame => "class EEUIELEOpenLoadSavedGame",
        LobbyEvent::LoadScenario => "class EEUIELELoadScenarioGame",
        LobbyEvent::OpenLoadScenario => "class EEUIELEOpenLoadScenarioGame",
        LobbyEvent::Citizens => "class EEUIELEChangeCitizenBonus",
        LobbyEvent::Engine => "class EEUIELEChangeEngine",
        LobbyEvent::Cancel => "class EEUIELECancel",
        LobbyEvent::Start => "class EEUIELEStart",
        LobbyEvent::ColourUp => "class EEUIELEIncChangeColor",
        LobbyEvent::ColourDown => "class EEUIELEDecChangeColor",
        LobbyEvent::Team => "class EEUIELEChangeTeam",
        LobbyEvent::PlayerType => "class EEUIELEChangePlayerType",
        LobbyEvent::Ready => "class EEUIELEChangeReady",
        LobbyEvent::Victory => "class EEUIELEChangeVictory",
        LobbyEvent::GameType => "class EEUIELEGameType",
        LobbyEvent::MapSize => "class EEUIELEGameMapSize",
        LobbyEvent::MapType => "class EEUIELEGameMapType",
        LobbyEvent::Resources => "class EEUIELEGameResources",
        LobbyEvent::EpochStart => "class EEUIELEGameEpochStart",
        LobbyEvent::EpochEnd => "class EEUIELEEpochEnd",
        LobbyEvent::UnitLimit => "class EEUIELEGameUnitLimit",
        LobbyEvent::Wonders => "class EEUIELEGameWondersForVictory",
        LobbyEvent::Variant => "class EEUIELEGameVariant",
        LobbyEvent::Difficulty => "class EEUIELEGameDifficulty",
        LobbyEvent::Speed => "class EEUIELEGameSpeed",
        LobbyEvent::RecordGames => "class EEUIELEGameRecordGames",
        LobbyEvent::RevealMap => "class EEUIELEGameRevealMap",
        LobbyEvent::CustomCivs => "class EEUIELEGameTeamIslands",
        LobbyEvent::LockTeams => "class EEUIELEGameLockTeams",
        LobbyEvent::LockSpeed => "class EEUIELEGameLockSpeed",
        LobbyEvent::CheatCodes => "class EEUIELEGameCheatCodes",
        LobbyEvent::ActivateSingle => "class EEUIELEActivateSinglePlayer",
        LobbyEvent::OpenForm => "none: the port's own",
    }
}
fn event_of(name: &str) -> LobbyEvent {
    (0x1a00..0x1a30).filter_map(LobbyEvent::from_number).find(|&e| name_of(e) == name).unwrap()
}

/// The driver's name hash (`HK`).
fn hk(text: &[u8], key: u32) -> u32 {
    let mut h = 7u32.wrapping_add(key.wrapping_mul(101));
    for &b in text {
        h = h.wrapping_mul(31).wrapping_add(b as u32);
    }
    h >> 3
}

fn s(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

#[derive(Clone, Default)]
struct Options {
    r: EeScreensLobbyOptionsRecord,
    map: Vec<u8>,
}

/// The loaded header (the driver's LoadFromFile from the file's hash).
struct Header {
    file: Vec<u8>,
    players: u32,
    checksum: u32,
    options: Options,
    slots: Vec<LobbyPlayer>,
}

fn header_of(f: &[u8]) -> Header {
    let mut o = Options::default();
    o.r.map_size = hk(f, 5) % 5;
    o.r.resources = hk(f, 6) % 6;
    o.r.epoch_start = (hk(f, 7) % 6) as i32;
    o.r.epoch_end = (hk(f, 8) % 6) as i32;
    o.r.unit_limit = 50 * (hk(f, 9) % 6);
    o.r.wonders = hk(f, 10) % 4;
    o.r.variant = hk(f, 11) % 8;
    o.r.difficulty = hk(f, 12) % 4;
    o.r.speed = hk(f, 13) % 4;
    o.r.record_games = !hk(f, 14).is_multiple_of(2);
    o.r.custom_civs = !hk(f, 15).is_multiple_of(2);
    o.r.reveal_map = !hk(f, 16).is_multiple_of(2);
    o.r.lock_teams = !hk(f, 17).is_multiple_of(2);
    o.r.lock_speed = !hk(f, 18).is_multiple_of(2);
    o.r.cheat_codes = !hk(f, 19).is_multiple_of(2);
    o.r.victory = !hk(f, 20).is_multiple_of(2);
    let slots = (0..16)
        .map(|j| LobbyPlayer {
            r: EeScreensLobbyPlayerRecord {
                kind: PlayerKind::from_number(hk(f, 30 + j) % 5),
                loaded_type: (hk(f, 50 + j) % 5) as i32,
                citizens: 1 + hk(f, 90 + j) % 20,
                color: hk(f, 110 + j) % 16,
                team: hk(f, 130 + j) % 5,
                b36: !hk(f, 150 + j).is_multiple_of(2),
                engine: ComputerEngine::from_number(hk(f, 170 + j) % 4),
                slot: j,
                ..Default::default()
            },
            name: NAMES[(hk(f, 70 + j) % 6) as usize].to_vec(),
        })
        .collect();
    Header { file: f.to_vec(), players: 1 + hk(f, 3) % 9, checksum: hk(f, 4) & 0xffff, options: o, slots }
}

fn ping4(p: &LobbyPlayer) -> i32 {
    (p.r.ping * 4.0).round_ties_even() as i32
}
fn player_text(p: &LobbyPlayer) -> String {
    let r = &p.r;
    format!(
        "{} {} '{}' {} {} {} {} {} {} {} {} {}",
        r.kind as u32,
        r.loaded_type,
        s(&p.name),
        ping4(p),
        r.slot,
        r.color,
        r.team,
        r.citizens,
        r.is_local as i32,
        r.is_ready as i32,
        r.b36 as i32,
        r.engine.number()
    )
}
fn print_player(what: &str, p: &LobbyPlayer) -> String {
    let r = &p.r;
    format!(
        "  {what} type {} loaded {} name '{}' ping {} slot {} color {} team {} citizens {} local {} ready {} \
         b36 {} engine {}",
        r.kind as u32,
        r.loaded_type,
        s(&p.name),
        ping4(p),
        r.slot,
        r.color,
        r.team,
        r.citizens,
        r.is_local as i32,
        r.is_ready as i32,
        r.b36 as i32,
        r.engine.number()
    )
}
fn flags(o: &EeScreensLobbyOptionsRecord) -> String {
    [o.record_games, o.custom_civs, o.reveal_map, o.lock_teams, o.lock_speed, o.cheat_codes, o.victory]
        .iter()
        .map(|&b| if b { '1' } else { '0' })
        .collect()
}
fn options_text(o: &Options) -> String {
    let r = &o.r;
    format!(
        "{} {} {} {} {} {} {} {} {} {} {} {} '{}'",
        r.load_type,
        r.multiplayer as i32,
        r.map_size,
        r.resources,
        r.epoch_start,
        r.epoch_end,
        r.unit_limit,
        r.wonders,
        r.variant,
        r.difficulty,
        r.speed,
        flags(r),
        s(&o.map)
    )
}
fn print_options(what: &str, o: &Options) -> String {
    let r = &o.r;
    format!(
        "  {what} load {} mp {} size {} res {} epochs {} {} limit {} wonders {} variant {} difficulty {} speed {} \
         flags {} map '{}'",
        r.load_type,
        r.multiplayer as i32,
        r.map_size,
        r.resources,
        r.epoch_start,
        r.epoch_end,
        r.unit_limit,
        r.wonders,
        r.variant,
        r.difficulty,
        r.speed,
        flags(r),
        s(&o.map)
    )
}

/// The driver's world.
#[derive(Default)]
struct World {
    engine_choices: Option<&'static [ComputerEngine]>,
    out: Vec<String>,
    players: Vec<LobbyPlayer>,
    options: Options,
    copy: Options,
    server: bool,
    client: bool,
    visible: bool,
    stack: Vec<u32>,
    checks: BTreeMap<u32, bool>,
    selections: BTreeMap<u32, u32>,
    lines: BTreeMap<u32, usize>,
    list: (u32, bool, Vec<Vec<u8>>),
    names: (Vec<u8>, Vec<u8>),
    /// By the numbers of the control and of what fires it.
    triggers: BTreeMap<(u32, u32), LobbyEvent>,
    open_event: Option<LobbyEvent>,
    question: Option<LobbyPlayer>,
    levels: (i32, i32),
    /// the server's game state, load responses and load state
    server_state: (u32, u32, u32),
    header: Option<Header>,
    last_file: Vec<u8>,
    missing: Vec<u8>,
    rand: u32,
}

impl World {
    fn line(&mut self, text: String) {
        self.out.push(text);
    }
    fn set_trigger(&mut self, c: u32, kind: u32, event: Option<LobbyEvent>) {
        self.line(format!("  trigger {c} {kind} {}", event_name(event)));
        match event {
            Some(event) => self.triggers.insert((c, kind), event),
            None => self.triggers.remove(&(c, kind)),
        };
    }
    fn send(&mut self) {
        self.line("  send 255 255".into());
    }
    fn options_of(&self, source: LobbySource) -> &Options {
        match source {
            LobbySource::Header => &self.header.as_ref().unwrap().options,
            LobbySource::Copy => &self.copy,
            LobbySource::Lobby => &self.options,
        }
    }
    /// EEOpenSaveGameFile, the header, the options check (the start's or the load screen's)
    fn load(&mut self, file: &[u8], directory: &[u8], load: LobbyLoad) -> LoadOutcome {
        let start = load == LobbyLoad::Start;
        let found = !hk(file, 0).is_multiple_of(5);
        self.line(format!("  opensave '{}' '{}' -> {}", s(file), s(directory), (!found) as i32));
        self.last_file = file.to_vec();
        if !start {
            self.header = None;
        }
        if !found {
            return LoadOutcome::NotFound;
        }
        let read = !hk(file, 1).is_multiple_of(4);
        self.line(format!("  header '{}' 12 34 -> {}", s(file), (!read) as i32));
        if !read {
            return LoadOutcome::ReadError;
        }
        let header = header_of(file);
        let ok = !hk(&self.last_file, 2).is_multiple_of(3);
        let current = match load {
            LobbyLoad::Start => self.options.r.load_type,
            LobbyLoad::Lobby(load_type) => load_type,
        };
        self.line(format!(
            "  checksaved {} {} load {current} -> {}",
            start as i32,
            header.players as i32 - 1,
            ok as i32
        ));
        if !start {
            self.header = Some(header);
        }
        if ok {
            LoadOutcome::Loaded
        } else {
            self.missing = b"m1\nm2\n".to_vec();
            LoadOutcome::Mismatch
        }
    }
}

fn set_option(o: &mut EeScreensLobbyOptionsRecord, option: LobbyOption, v: u32) {
    match option {
        LobbyOption::LoadType => o.load_type = v,
        LobbyOption::MapSize => o.map_size = v,
        LobbyOption::Resources => o.resources = v,
        LobbyOption::EpochStart => o.epoch_start = v as i32,
        LobbyOption::EpochEnd => o.epoch_end = v as i32,
        LobbyOption::UnitLimit => o.unit_limit = v,
        LobbyOption::Wonders => o.wonders = v,
        LobbyOption::Variant => o.variant = v,
        LobbyOption::Difficulty => o.difficulty = v,
        LobbyOption::Speed => o.speed = v,
        LobbyOption::RecordGames => o.record_games = v != 0,
        LobbyOption::CustomCivs => o.custom_civs = v != 0,
        LobbyOption::RevealMap => o.reveal_map = v != 0,
        LobbyOption::LockTeams => o.lock_teams = v != 0,
        LobbyOption::LockSpeed => o.lock_speed = v != 0,
        LobbyOption::CheatCodes => o.cheat_codes = v != 0,
        LobbyOption::Victory => o.victory = v != 0,
        other => panic!("{other:?}"),
    }
}

impl SetupValues for World {
    fn engine_choices(&self) -> &'static [ComputerEngine] {
        use ComputerEngine::{Classic, Listed, Random};
        self.engine_choices.unwrap_or(&[Classic, Random, Listed(0), Listed(1)])
    }
    fn epoch_titles(&self, _sim_world: &ee_sim::World) -> ee_sim::tech::tech_ids::EpochTitles {
        ee_sim::tech::tech_ids::EpochTitles::sequential(6, 600)
    }
    fn rule(&mut self, rule: LobbyRule) -> u32 {
        use LobbyRule::*;
        match rule {
            UnitLimits | ResourceLevels => 6,
            UnitLimit(i) => 50 * (i + 1),
            WondersMaximum | StartingCitizens => 3,
            MapSizes => 5,
            MapSizeName(i) => 700 + i,
            Difficulties | Speeds | Generators => 4,
            DifficultyName(i) => 800 + i,
            SpeedName(i) => 900 + i,
            Variants => 8,
            VariantSelectable(i) => (i % 3 != 1) as u32,
            VariantName(i) => 400 + i,
            ResourceLevelName(i) => 500 + i,
            DefaultColour(slot) => [0, 1, 4, 9, 2, 15, 5, 6, 8, 9, 10, 11, 12, 13, 14, 15][slot as usize],
        }
    }
    fn string(&mut self, id: u32) -> Vec<u8> {
        format!("S{id}").into_bytes()
    }
    fn engine_name(&mut self, choice: ComputerEngine) -> Vec<u8> {
        match choice.number() {
            2 => b"AI one".to_vec(),
            3 => "Zo\u{eb} AI".as_bytes().to_vec(),
            1 => b"S33171".to_vec(),
            _ => b"S33170".to_vec(),
        }
    }
    fn generator_display(&mut self, line: u32) -> Vec<u8> {
        format!("DM{line}").into_bytes()
    }
    fn find_generator(&mut self, source: LobbySource, _sim_world: &ee_sim::World) -> Option<u32> {
        match self.options_of(source).map.as_slice() {
            [b'M', d @ b'0'..=b'3'] => Some((d - b'0').into()),
            _ => None,
        }
    }
    fn player(&mut self, source: LobbySource, seat: LobbySeat, _sim_world: &ee_sim::World) -> LobbyPlayer {
        match source {
            LobbySource::Header => self.header.as_ref().unwrap().slots[seat.index()].clone(),
            _ => self.players[seat.index()].clone(),
        }
    }
    fn options(&mut self, source: LobbySource, _sim_world: &ee_sim::World) -> EeScreensLobbyOptionsRecord {
        self.options_of(source).r
    }
}

impl LobbyHost for World {
    fn change(&mut self, change: ControlChange<'_>) {
        match change {
            ControlChange::SetTrigger(control, fire, event) => {
                self.set_trigger(control.number(), trigger_number(fire), event);
            }
            ControlChange::SetChecked(control, checked) => {
                let c = control.number();
                self.line(format!("  set {c} {}", checked as i32));
                self.checks.insert(c, checked);
            }
            ControlChange::Clear(control) => {
                let c = control.number();
                self.line(format!("  deleteall {c}"));
                self.lines.insert(c, 0);
            }
            ControlChange::Append(control, text) => {
                let c = control.number();
                self.line(format!("  append {c} '{}'", s(text)));
                *self.lines.entry(c).or_default() += 1;
            }
            ControlChange::InsertFirst(control, text) => {
                let c = control.number();
                self.line(format!("  insertline {c} '{}' 0", s(text)));
                *self.lines.entry(c).or_default() += 1;
            }
            ControlChange::RemoveFirst(control) => {
                let c = control.number();
                self.line(format!("  deleteline {c} 0"));
                let n = self.lines.entry(c).or_default();
                *n = n.saturating_sub(1);
            }
            ControlChange::Pick(control, line) => {
                let c = control.number();
                self.line(format!("  sel {c} {}", line as i32));
                self.selections.insert(c, line);
            }
            // the box's event was taken away for it
            ControlChange::Select(control, line) => {
                let (c, selection) = (control.number(), trigger_number(Fire::Selection));
                let event = self.triggers.get(&(c, selection)).copied();
                if event.is_some() {
                    self.set_trigger(c, selection, None);
                }
                self.line(format!("  sel {c} {}", line as i32));
                self.selections.insert(c, line);
                if event.is_some() {
                    self.set_trigger(c, selection, event);
                }
            }
        }
    }
    fn checked(&mut self, control: Control) -> bool {
        self.checks.get(&control.number()).copied().unwrap_or(false)
    }
    fn lines(&mut self, control: Control) -> usize {
        self.lines.get(&control.number()).copied().unwrap_or(0)
    }
    fn selection(&mut self, control: Control) -> Option<u32> {
        self.selections.get(&control.number()).copied().filter(|&line| line != u32::MAX)
    }
    fn has_trigger(&mut self, control: Control, fire: Fire) -> bool {
        self.triggers.contains_key(&(control.number(), trigger_number(fire)))
    }

    fn visible(&mut self) -> bool {
        self.visible
    }
    fn on_top(&mut self) -> bool {
        self.stack.last() == Some(&26)
    }
    fn close_form(&mut self) {
        self.line("  closeform 999".into());
    }
    fn message(&mut self, text: &[u8]) {
        let t = s(text).replace('\n', "|");
        self.line(format!("  display '{t}' 1 999 0 1"));
    }
    fn ask_to_boot(&mut self, question: &[u8], p: LobbyPlayer) {
        let line = format!(
            "  question '{}' 1 slot {} type {} name '{}' 1 1",
            s(question),
            p.r.slot,
            p.r.kind as u32,
            s(&p.name)
        );
        self.line(line);
        self.question = Some(p);
    }

    fn open_load_screen(&mut self, event: LobbyEvent, sim_world: &mut ee_sim::World) {
        self.line(format!("  openevent 4 {}", name_of(event)));
        self.open_event = Some(event);
        self.line("  push 4".into());
        self.stack.push(4);
        STATE.with(|s| dispatch(self, s, event, None, sim_world));
    }
    fn fill_load_screen(&mut self, files: LoadScreen<'_>) {
        self.line("  volume 'C:'".into());
        self.line(format!("  directory '\\Game\\{}'", s(files.directory)));
        self.line("  adddirectory 1".into());
        self.line("  searchpaths 404 1".into());
        self.line("  createentries 404 1".into());
        if let Some(i) = self.list.2.iter().position(|l| l == files.name) {
            self.line(format!("  listselect 404 {i} 1 0"));
        }
        let button_up = trigger_number(Fire::ButtonUp);
        self.set_trigger(LOAD_SCREEN + 2, button_up, Some(LobbyEvent::CancelLoad));
        self.set_trigger(LOAD_SCREEN + 1, button_up, Some(files.load));
        self.set_trigger(LOAD_SCREEN + 4, DOUBLE_CLICK, Some(files.load));
        if let Some(title) = files.title {
            self.line(format!("  text 406 '{}' 1", s(title)));
        }
    }
    fn picked_file(&mut self) -> Option<Vec<u8>> {
        let (selection, has, lines) = &self.list;
        has.then(|| lines.get(*selection as usize).cloned()).flatten()
    }
    fn close_load_screen(&mut self, _: &mut ee_sim::World) {
        self.line("  openevent 4 null".into());
        self.open_event = None;
        self.line("  pop".into());
        self.stack.pop();
    }

    fn call(&mut self, request: LobbyCall, _: &mut ee_sim::World) {
        match request {
            LobbyCall::PlayerInfo { field, slot, value } => {
                self.line(format!("  playerinfo {} {slot} {} 0", field as u32, value as i32));
                self.send();
            }
            LobbyCall::SendOption { option, value } => {
                self.line(format!("  gameoption {} {} ''", option as i32, value as i32));
                self.send();
            }
            LobbyCall::SetOption { option, value } => set_option(&mut self.options.r, option, value),
            LobbyCall::DifficultyLevels(level) => self.levels = (level as i32, level as i32),
            LobbyCall::Disconnect => self.line("  send 36 255 disconnect 0".into()),
            LobbyCall::RemoveHost => self.line("  postaction remove 254".into()),
            LobbyCall::StartServer => {
                self.line("  allownew 0".into());
                self.line("  allownew 0".into());
                self.server_state = (1, 0, 1);
            }
            LobbyCall::StartLoading { humans, seed } => {
                self.line(format!("  send 93 255 startloading {humans} {}", seed as i32));
            }
            LobbyCall::SaveLastOptions => {
                let o = &self.options;
                let text = format!("  lastoptions {} {} {}", o.r.load_type, o.r.map_size, s(&o.map));
                self.line(text);
            }
            LobbyCall::FullPlayer(seat) => {
                let text = print_player("fullplayer", &self.players[seat.index()]);
                self.line(text);
                self.send();
            }
            LobbyCall::ApplySaved => {
                let h = self.header.as_ref().unwrap().options.r;
                let o = &mut self.options.r;
                (o.map_size, o.resources, o.epoch_start, o.epoch_end) =
                    (h.map_size, h.resources, h.epoch_start, h.epoch_end);
                (o.unit_limit, o.wonders, o.variant, o.difficulty, o.speed) =
                    (h.unit_limit, h.wonders, h.variant, h.difficulty, h.speed);
                (o.record_games, o.custom_civs, o.reveal_map) = (h.record_games, h.custom_civs, h.reveal_map);
                (o.lock_teams, o.lock_speed, o.cheat_codes, o.victory) =
                    (h.lock_teams, h.lock_speed, h.cheat_codes, h.victory);
                let text = print_options("fulloptions", &self.options);
                self.line(text);
                self.send();
            }
            LobbyCall::RandomMapOptions => {
                self.copy = self.options.clone();
                self.copy.r.load_type = 0;
                self.options = self.copy.clone();
            }
        }
    }
    fn is_server(&mut self) -> bool {
        self.server
    }
    fn is_client(&mut self) -> bool {
        self.client
    }
    fn random_seed(&mut self) -> u32 {
        // the MSVC CRT's first rand after srand(1234)
        let rand = 1234u32.wrapping_mul(214013).wrapping_add(2531011);
        (rand >> 16) & 0x7fff
    }
    fn refuse(&mut self, player: &LobbyPlayer) {
        let text = print_player("refuse", player);
        self.line(text);
    }
    fn put_player(&mut self, player: &LobbyPlayer, _sim_world: &mut ee_sim::World) {
        self.players[player.r.slot as usize] = player.clone();
    }
    fn map_type(&mut self, _sim_world: &ee_sim::World) -> Vec<u8> {
        self.options.map.clone()
    }
    fn set_map_type(&mut self, name: &[u8], _sim_world: &mut ee_sim::World) {
        self.options.map = name.to_vec();
    }
    fn send_map_type(&mut self, line: u32, name: &[u8]) {
        self.line(format!("  gameoption 2 {line} '{}'", s(name)));
        self.send();
    }
    fn generator_name(&mut self, line: u32) -> Vec<u8> {
        format!("M{}", line % 4).into_bytes()
    }
    fn header_players(&mut self) -> u32 {
        self.header.as_ref().unwrap().players
    }
    fn check_file(&mut self, load: LobbyLoad, file: &[u8], directory: &[u8], _: &mut ee_sim::World) -> LoadOutcome {
        self.load(file, directory, load)
    }
    fn missing_files(&mut self) -> Vec<u8> {
        self.missing.clone()
    }
    fn extension(&mut self, kind: FileKind) -> Vec<u8> {
        match kind {
            FileKind::Scenario => b".scn".to_vec(),
            FileKind::SavedGame => b".ees".to_vec(),
        }
    }
    fn last_name(&mut self, kind: FileKind) -> Vec<u8> {
        match kind {
            FileKind::Scenario => self.names.1.clone(),
            FileKind::SavedGame => self.names.0.clone(),
        }
    }
    fn set_last_name(&mut self, kind: FileKind, name: &[u8]) {
        match kind {
            FileKind::Scenario => self.names.1 = name.to_vec(),
            FileKind::SavedGame => self.names.0 = name.to_vec(),
        }
    }
}

/// A line's quoted texts and plain words.
fn words(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = line.trim_start();
    while !rest.is_empty() {
        if let Some(r) = rest.strip_prefix('\'') {
            let end = r.find('\'').unwrap();
            out.push(r[..end].to_string());
            rest = r[end + 1..].trim_start();
        } else {
            let end = rest.find(' ').unwrap_or(rest.len());
            out.push(rest[..end].to_string());
            rest = rest[end..].trim_start();
        }
    }
    out
}

fn parse_player(w: &[String]) -> LobbyPlayer {
    let n = |i: usize| w[i].parse::<i64>().unwrap();
    LobbyPlayer {
        r: EeScreensLobbyPlayerRecord {
            kind: PlayerKind::from_number(n(0) as u32),
            loaded_type: n(1) as i32,
            ping: n(3) as f32 / 4.0,
            slot: n(4) as u32,
            color: n(5) as u32,
            team: n(6) as u32,
            citizens: n(7) as u32,
            is_local: n(8) != 0,
            is_ready: n(9) != 0,
            b36: n(10) != 0,
            engine: ComputerEngine::from_number(n(11) as u32),
        },
        name: w[2].as_bytes().to_vec(),
    }
}

fn parse_options(w: &[String], into: &mut Options) {
    let n = |i: usize| w[i].parse::<i64>().unwrap();
    let f: Vec<bool> = w[11].bytes().map(|b| b == b'1').collect();
    let r = &mut into.r;
    r.load_type = n(0) as u32;
    r.multiplayer = n(1) != 0;
    r.map_size = n(2) as u32;
    r.resources = n(3) as u32;
    r.epoch_start = n(4) as i32;
    r.epoch_end = n(5) as i32;
    r.unit_limit = n(6) as u32;
    r.wonders = n(7) as u32;
    r.variant = n(8) as u32;
    r.difficulty = n(9) as u32;
    r.speed = n(10) as u32;
    (r.record_games, r.custom_civs, r.reveal_map, r.lock_teams, r.lock_speed, r.cheat_codes, r.victory) =
        (f[0], f[1], f[2], f[3], f[4], f[5], f[6]);
    into.map = w[12].as_bytes().to_vec();
}

/// A case's perturbation applied to the world.
fn perturb(w: &mut World, n: usize, line: &str) {
    let v = words(line);
    match v[0].as_str() {
        "options" => parse_options(&v[1..], &mut w.options),
        "world" => {
            (w.server, w.client, w.visible) = (v[1] == "1", v[2] == "1", v[3] == "1");
            w.stack = v[6..].iter().map(|x| x.parse().unwrap()).collect();
        }
        "check" => {
            let c: u32 = v[1].parse().unwrap();
            w.checks.insert(c, v[2] == "1");
        }
        "combo" => {
            let c: u32 = v[1].parse().unwrap();
            w.selections.insert(c, v[2].parse::<i64>().unwrap() as u32);
            w.lines.insert(c, v[3].parse().unwrap());
        }
        "list" => w.list = (v[1].parse().unwrap(), v[2] == "1", v[3..].iter().map(|x| x.as_bytes().to_vec()).collect()),
        "names" => w.names = (v[1].as_bytes().to_vec(), v[2].as_bytes().to_vec()),
        p if p.starts_with('p') => w.players[p[1..].parse::<usize>().unwrap()] = parse_player(&v[1..]),
        other => panic!("case {n}: {other}"),
    }
}

/// The case's action.
fn act(w: &mut World, n: usize, action: &[String], sim_world: &mut ee_sim::World) {
    match action[0].as_str() {
        "fire" => {
            let (c, t): (u32, u32) = (action[1].parse().unwrap(), action[2].parse().unwrap());
            let event = w.triggers[&(c, t)];
            assert_eq!(name_of(event), action[3..].join(" "), "case {n}");
            let seat = Control::from_number(c).and_then(Control::seat);
            STATE.with(|s| dispatch(w, s, event, seat, sim_world));
        }
        "open" => STATE.with(|s| lobby_open(w, s, sim_world)),
        "activate" => STATE.with(|s| dispatch(w, s, event_of(&action[1..].join(" ")), None, sim_world)),
        "updateplayer" => {
            let part = match action[2].parse().unwrap() {
                // the whole row
                8 => None,
                // no value of a slot. The original showed nothing for it, as for the ping.
                7 => Some(SlotField::Ping),
                part => Some(SlotField::from_number(part).expect("a slot's value")),
            };
            let seat = LobbySeat::from_index(action[1].parse().unwrap()).unwrap();
            STATE.with(|s| update_player(w, s, seat, part, sim_world))
        }
        "updateoptions" => show_game_options(w, LobbySource::Lobby, sim_world),
        "updateform" => STATE.with(|s| update_form(w, s, sim_world)),
        "answer" => {
            let player = w.question.take().unwrap();
            boot_answer(w, player, action[1] == "yes", sim_world);
        }
        other => panic!("case {n}: action {other}"),
    }
}

#[test]
fn golden_lobby_form() {
    let sim_world = &mut ee_sim::World::new();
    let text = std::str::from_utf8(GOLDEN).unwrap();
    let mut cases: Vec<Vec<&str>> = Vec::new();
    for line in text.lines() {
        if line.starts_with("case ") {
            cases.push(Vec::new());
        }
        cases.last_mut().unwrap().push(line);
    }
    // the session's 2,000 cases less the multiplayer lobby's chat (56) and chat focus (27) cases (p3-2c), and the engine's file
    // transfer's (its progress 38, a start it refused 3)
    assert_eq!(cases.len(), 1876);
    let mut w = World { players: vec![LobbyPlayer::default(); 16], ..Default::default() };
    // The first recorded case installed both buttons. Their bindings persist across
    // later cases, including those before the first full single-player activation.
    w.triggers.insert((Control::Cancel.number(), trigger_number(Fire::ButtonUp)), LobbyEvent::Cancel);
    w.triggers.insert((Control::Start.number(), trigger_number(Fire::ButtonUp)), LobbyEvent::Start);
    w.names = (b"Game 1".to_vec(), b"My Scenario".to_vec());
    let mut kinds = BTreeMap::<String, usize>::new();
    for (n, case) in cases.iter().enumerate() {
        let mut k = 1;
        while case[k].starts_with("  ") {
            perturb(&mut w, n, case[k]);
            k += 1;
        }
        let before: Vec<String> = w.players.iter().map(player_text).collect();
        let before_options = options_text(&w.options);
        let action = words(case[k]);
        let kind = if action[0] == "fire" { action[3..].join(" ") } else { action[0].clone() };
        *kinds.entry(kind).or_default() += 1;
        w.out.clear();
        act(&mut w, n, &action, sim_world);
        for (i, p) in w.players.clone().iter().enumerate() {
            let t = player_text(p);
            if t != before[i] {
                w.line(format!("  a{i} {t}"));
            }
        }
        let t = options_text(&w.options);
        if t != before_options {
            w.line(format!("  after {t}"));
        }
        let ss = w.server_state;
        let line = format!(
            "  server {} {} {} levels {} {} forms {} names '{}' '{}'",
            ss.0,
            ss.1,
            ss.2,
            w.levels.0,
            w.levels.1,
            w.stack.len(),
            s(&w.names.0),
            s(&w.names.1)
        );
        w.line(line);
        let expected: Vec<&str> = case[k + 1..].iter().copied().filter(|line| !is_shown_only(line)).collect();
        for (i, e) in expected.iter().enumerate() {
            assert!(i < w.out.len(), "case {n} ({}): missing line {i}: {e}", case[k]);
            assert_eq!(w.out[i], *e, "case {n} ({}) line {i}", case[k]);
        }
        assert_eq!(w.out.len(), expected.len(), "case {n}: extra lines");
    }
    assert_eq!(kinds["open"], 98);
    assert_eq!(kinds["activate"], 57);
    // 30 fired control event kinds, plus six other actions.
    assert_eq!(kinds.len(), 36, "{kinds:?}");
}

/// Compare the real setup effects to the recorded form adapter, including
/// message order, option values and per-seat mutations.
#[test]
fn a_filtered_engine_line_sets_the_stored_choice() {
    use ComputerEngine::{Classic, Listed, Random};
    let mut world = ee_sim::World::new();
    let state = RefCell::new(LobbyForm::new());
    let mut host = World {
        engine_choices: Some(&[Classic, Random, Listed(1)]),
        server: true,
        players: vec![LobbyPlayer::default(); 16],
        ..Default::default()
    };
    host.players[0].r.kind = PlayerKind::Human;
    host.players[1].r.slot = 1;
    host.players[1].r.kind = PlayerKind::Computer;
    let choice = Choice::Engine(crate::lobby::setup::Seat::new(1).unwrap());
    for (line, saved) in [(2, Listed(1)), (0, Classic), (3, Classic), (1, Random)] {
        host.selections.insert(Control::from(choice).number(), line);
        apply_setup(&mut host, &state, Command::Select { choice, line }, &mut world);
        assert_eq!(host.players[1].r.engine, saved);
    }
}

#[test]
fn typed_setup_commands_match_legacy_lobby_effects() {
    use crate::lobby::setup::Seat;
    let seat = Seat::new(1).unwrap();
    let mut sim_world = ee_sim::World::new();
    let mut compare = |command, event, control: Control| {
        let run = |typed: bool, world: &mut ee_sim::World| {
            let state = RefCell::new(LobbyForm::new());
            let mut host = World { server: true, players: vec![LobbyPlayer::default(); 16], ..Default::default() };
            host.players[0].r.kind = PlayerKind::Human;
            host.players[1].r.slot = 1;
            host.players[1].r.kind = PlayerKind::Computer;
            host.players[1].r.color = 1;
            host.selections.insert(control.number(), 1);
            host.checks.insert(control.number(), true);
            if typed {
                apply_setup(&mut host, &state, command, world);
            } else {
                dispatch(&mut host, &state, event, control.seat(), world);
            }
            (host.out, options_text(&host.options), player_text(&host.players[1]), host.server_state, host.levels)
        };
        assert_eq!(run(true, &mut sim_world), run(false, &mut sim_world), "{command:?}");
    };
    compare(Command::Start, LobbyEvent::Start, Control::Start);
    compare(Command::Cancel, LobbyEvent::Cancel, Control::Cancel);
    compare(Command::CycleColor { seat, back: false }, LobbyEvent::ColourUp, Control::Colour(seat.into()));
    compare(Command::CycleColor { seat, back: true }, LobbyEvent::ColourDown, Control::Colour(seat.into()));
    for (choice, event) in [
        (Choice::Team(seat), LobbyEvent::Team),
        (Choice::PlayerType(seat), LobbyEvent::PlayerType),
        (Choice::Citizens(seat), LobbyEvent::Citizens),
        (Choice::Engine(seat), LobbyEvent::Engine),
        (Choice::MapSize, LobbyEvent::MapSize),
        (Choice::MapType, LobbyEvent::MapType),
        (Choice::Resources, LobbyEvent::Resources),
        (Choice::EpochStart, LobbyEvent::EpochStart),
        (Choice::EpochEnd, LobbyEvent::EpochEnd),
        (Choice::UnitLimit, LobbyEvent::UnitLimit),
        (Choice::Wonders, LobbyEvent::Wonders),
        (Choice::Variant, LobbyEvent::Variant),
        (Choice::Difficulty, LobbyEvent::Difficulty),
        (Choice::Speed, LobbyEvent::Speed),
    ] {
        compare(Command::Select { choice, line: 1 }, event, choice.into());
    }
    for (flag, event) in [
        (Flag::RevealMap, LobbyEvent::RevealMap),
        (Flag::CustomCivs, LobbyEvent::CustomCivs),
        (Flag::LockTeams, LobbyEvent::LockTeams),
        (Flag::LockSpeed, LobbyEvent::LockSpeed),
        (Flag::CheatCodes, LobbyEvent::CheatCodes),
    ] {
        compare(Command::Set { flag, checked: true }, event, flag.into());
    }
}

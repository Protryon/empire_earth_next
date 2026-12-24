//! The menus against the real C++: a scratch driver (`build/sc4/menus_driver.cpp`) ran the unmodified units
//! (`EEUIEMainScreenEvents.cpp`, `EEUIEEmpireEarthEditorsEvents.cpp`, `EEUIESinglePlayerEvents.cpp`) over fake forms,
//! manager, user interface thread, server and messages and the real `UWideString` and name check: 2,000 cases of
//! every event (a third of them the random map) with the typed name, the player name, the flags the events change,
//! the WON connection, the network adapter and the civilization builder's points drawn at random; every toolkit and
//! game call is a trace line (`golden_menus.txt`). The replay runs [`execute`] over a host that prints what the
//! driver's fakes print for each call and checks every line up to the case's `result` (the random map's slot dump
//! after it is the C++ host's, which the driver relinked over `EEScreens.cpp` prints the same).
//!
//! The play campaign screen the same way (`build/sc4/campaign_driver.cpp` over the unmodified
//! `EEUIEPlayCampaignEvents.cpp`: 2,000 cases of its eight events, a quarter of them the mouse over a control 2..6,
//! the campaign files loading or not, the Please wait string missing or not, the manager's all-open flag; the state
//! carried from case to case; `golden_campaign.txt`).

use super::*;
use crate::hud::main_game::MainGameEvent;
use crate::lobby::lobby_form::LobbyEvent;
use crate::menu::custom_campaign::Command;
use crate::menu::settings_form::SettingsEvent;

const GOLDEN: &[u8] = include_bytes!("../golden_menus.txt");
const CAMPAIGN: &[u8] = include_bytes!("../golden_campaign.txt");

fn cat(parts: &[&[u8]]) -> Vec<u8> {
    parts.concat()
}

/// The driver's fakes, as the host.
#[derive(Default)]
struct Driver {
    out: Vec<Vec<u8>>,
    form: u32,
    typed: Vec<u8>,
    player: Vec<u8>,
    lobby_mp: bool,
    state_mp: bool,
    editor: bool,
    saved: bool,
    won: bool,
    adapter: Vec<u8>,
    points: u64,
    civ_max: u64,
    // the play campaign driver's: the entity's index, the Please wait string missing, the files' salt, the campaign
    // form manager's fields
    entity: u32,
    missing: bool,
    salt: usize,
    manager: [Vec<u8>; 3],
    all_open: bool,
}

fn event_name(event: impl Into<MenuEvent>) -> &'static str {
    match event.into() {
        MenuEvent::Menu(MenuCommand::SinglePlayerOpened) => "class EEUIESPEOpen",
        MenuEvent::Menu(MenuCommand::CampaignOpened) => "class EEUIEPCEFormOpen",
        MenuEvent::CampaignScenarios(CampaignEvent::Open) => "class EEUIECSSEFormOpen",
        MenuEvent::CampaignScenarios(CampaignEvent::Close) => "class EEUIECSSEFormClose",
        MenuEvent::CustomCampaign(Command::Open) => "class EEUIECCCEFormOpen",
        MenuEvent::CustomCampaign(Command::Closed) => "class EEUIECCCEFormClose",
        MenuEvent::Settings(SettingsEvent::OpenInMenu) => "class EEUIEGSEOutOfGameOpen",
        MenuEvent::Lobby(LobbyEvent::ActivateSingle) => "class EEUIELEActivateSinglePlayer",
        MenuEvent::Game(MainGameEvent::DumpMedia { replace: false, leaks: true }) => {
            "class EEUIEMGDumpLoadedMedia(0,1)"
        }
        MenuEvent::Game(MainGameEvent::DumpMedia { replace: true, leaks: true }) => "class EEUIEMGDumpLoadedMedia(1,1)",
        MenuEvent::Numbered(PC_MOUSE_OVER) => "class EEUIEPCEMouseOver",
        event => panic!("no name for {event:?}"),
    }
}

impl Driver {
    fn line(&mut self, text: String) {
        self.out.push(format!("  {text}").into_bytes());
    }

    /// The main menu's open as the toolkit form did it: the copyright label shown, the build label's version and the
    /// media dump's two hot keys, now the main menu's screen model's (`iced_ui::main_menu`: no form 12), as the
    /// driver's lines; the rest of the open is [`execute`]'s.
    fn main_menu_model(&mut self, sim_world: &mut ee_sim::World) {
        use crate::iced_ui::main_menu::{BUILD_LABEL, COPYRIGHT_LABEL, HOT_KEYS};
        self.line(format!("mode {COPYRIGHT_LABEL} 1"));
        let version = self.text(MenuText::Version, sim_world);
        self.out.push(cat(&[format!("  label {BUILD_LABEL} '").as_bytes(), &version, b"' 1"]));
        let form = self.form;
        for k in &HOT_KEYS {
            self.line(format!(
                "hotkey {form} {} {} {} null null {} null 0 0",
                k.key,
                k.m1,
                k.m2,
                event_name(k.event.number())
            ));
        }
    }
}

impl MenuHost for Driver {
    fn push(&mut self, screen: ScreenId, _sim_world: &mut ee_sim::World) {
        self.line(format!("push {}", screen.number()));
    }
    fn pop(&mut self, _sim_world: &mut ee_sim::World) {
        self.line("pop".into());
    }
    fn switch_to(&mut self, screen: ScreenId, _sim_world: &mut ee_sim::World) {
        self.line(format!("switch {}", screen.number()));
    }
    fn set_open_event(&mut self, screen: ScreenId, event: MenuEvent, _sim_world: &mut ee_sim::World) {
        self.line(format!("openevent {} {}", screen.number(), event_name(event)));
    }
    fn typed_name(&mut self) -> Vec<u8> {
        self.typed.clone()
    }
    fn show_name(&mut self, text: &[u8]) {
        let control = SP_NAME_BOX;
        self.typed = text.to_vec();
        self.out.push(cat(&[format!("  edit {control} '").as_bytes(), text, b"'"]));
    }
    fn string(&mut self, id: u32, _sim_world: &mut ee_sim::World) -> Vec<u8> {
        format!("S{id}").into_bytes()
    }
    fn message(&mut self, text: &[u8], last: bool, _sim_world: &mut ee_sim::World) {
        self.out.push(cat(&[b"  display '", text, format!("' 1 999 0 {}", last as u8).as_bytes()]));
    }
    fn text(&mut self, field: MenuText, _sim_world: &mut ee_sim::World) -> Vec<u8> {
        match field {
            MenuText::Version => b"v1.0 build".to_vec(),
            MenuText::Player => self.player.clone(),
            MenuText::Campaign(campaign) => {
                ["AOCRoman", "AOCPacific", "AOCAsian", "EELearningCampaign"][campaign.index()].as_bytes().to_vec()
            }
        }
    }
    fn set_close_event(&mut self, screen: ScreenId, event: MenuEvent, _sim_world: &mut ee_sim::World) {
        self.line(format!("closeevent {} {}", screen.number(), event_name(event)));
    }
    fn open_form(&mut self, screen: ScreenId, _sim_world: &mut ee_sim::World) {
        self.line(format!("openform {}", screen.number()));
    }
    fn string_checked(&mut self, id: u32, sim_world: &mut ee_sim::World) -> Option<Vec<u8>> {
        (!(self.missing && id == string_ids::IDS_PLEASE_WAIT)).then(|| self.string(id, sim_world))
    }
    fn set_campaign(&mut self, field: CampaignField, text: &[u8], _sim_world: &mut ee_sim::World) {
        let index = match field {
            CampaignField::Name => 0,
            CampaignField::Description => 1,
            CampaignField::FirstScenario => 2,
        };
        self.manager[index] = text.to_vec();
    }
    fn campaign_info(&mut self, name: &[u8], _sim_world: &mut ee_sim::World) -> Option<(Vec<u8>, Vec<u8>)> {
        // the driver's files: one loads when its name's length and the salt are odd together
        let file = cat(&[b"Campaigns\\", name, b".eec"]);
        let ok = (file.len() + self.salt) & 1 != 0;
        self.out.push(cat(&[b"  load '", &file, format!("' 0 -> {}", ok as u8).as_bytes()]));
        ok.then(|| (cat(&[b"desc of ", &file]), format!("civ{}", file.len()).into_bytes()))
    }
    fn set_player_name(&mut self, name: &[u8], _sim_world: &mut ee_sim::World) {
        self.player = name.to_vec();
    }
    fn apply(&mut self, effect: MenuEffect, _sim_world: &mut ee_sim::World) {
        match effect {
            MenuEffect::ShowSinglePlayer => self.line("showsingle".into()),
            MenuEffect::UnlockScenarios(learning) => self.all_open = learning,
            MenuEffect::Quit => self.line("quit".into()),
            MenuEffect::OpenLobby => self.line("externallobby".into()),
            MenuEffect::LeaveEditor => self.editor = false,
            MenuEffect::Multiplayer(enabled) => self.state_mp = enabled,
            MenuEffect::DeleteEditor => self.line("deleteeditor".into()),
            MenuEffect::DisconnectLegacyLobby => {
                if self.won {
                    self.line("wonvirtual 0".into());
                    self.won = false;
                }
            }
            MenuEffect::CreateEditor => self.line("createeditor".into()),
            MenuEffect::StartEditor => self.line("starteditor".into()),
            MenuEffect::NewCivilization => {
                // the host: upgrades cleared, the points back to the maximum, then SetPointsAndMax (the driver's
                // fake: points x 3, maximum x 5)
                let (p, m) = (self.points, self.civ_max);
                self.line(format!("civpoints {p} (had {m} {m})"));
                self.civ_max = p * 5;
                self.line(format!("civbuilder points {} max {} upgrades 0 0", p * 3, p * 5));
            }
            MenuEffect::ForgetMainForm => self.saved = false,
            MenuEffect::BeginOptions => {
                self.line("writelock".into());
                self.line("lastoptions".into());
            }
            MenuEffect::ReleaseOptions => self.line("writeunlock".into()),
        }
    }
    fn lobby_fill(&mut self, slots: &[StartSlot; 16], _: &[u8], _: &[u8], _sim_world: &ee_sim::World) {
        assert_eq!(slots, &single_player::RANDOM_MAP_SLOTS);
        self.lobby_mp = false;
        self.line("writeunlock".into());
    }
    fn start_local_server(&mut self, human: &[u8], _sim_world: &mut ee_sim::World) {
        let adapter = String::from_utf8(self.adapter.clone()).unwrap();
        self.line(format!("server EEName {adapter}"));
        self.out.push(cat(&[b"  localinput 255 ", human, b" v1.0 build 7 0"]));
    }
}

/// The play campaign form's mouse over (its event code), its description label and the campaign buttons it hung on:
/// the screen's model now (`campaign_description`, the iced screen's hover), checked against the golden's lines.
const PC_MOUSE_OVER: u32 = 0x0805;
const PC_INTRO_LABEL: u32 = 2;
const PC_CAMPAIGN_BUTTONS: [u32; 3] = [3, 4, 5];
const TRIGGER_MOUSE_OVER: u32 = 0x3f2;

impl Driver {
    /// The open's triggers on the campaign buttons, as the form's controls got them.
    fn campaign_triggers(&mut self) {
        for button in PC_CAMPAIGN_BUTTONS {
            self.line(format!("trigger {button} {TRIGGER_MOUSE_OVER} {}", event_name(PC_MOUSE_OVER)));
        }
    }

    /// The mouse over the entity: the description the screen shows for it, as the form's label got it.
    fn campaign_mouse_over(&mut self, state: &RefCell<Menus>) {
        let campaign = PC_CAMPAIGN_BUTTONS.iter().position(|&b| b == self.entity).unwrap_or(usize::MAX);
        let text = campaign_description(&state.borrow(), campaign);
        self.line(format!("deletearray {PC_INTRO_LABEL}"));
        self.out.push(cat(&[format!("  append {PC_INTRO_LABEL} '").as_bytes(), &text, b"'"]));
    }
}

/// The text between `key '` and the next `' `.
fn quoted<'a>(line: &'a [u8], key: &str) -> &'a [u8] {
    let k = format!("{key} '");
    let at = line.windows(k.len()).position(|w| w == k.as_bytes()).unwrap() + k.len();
    let end = at + line[at..].windows(2).position(|w| w == b"' ").unwrap();
    &line[at..end]
}

/// The word after `key ` (the first one after `after`).
fn word<'a>(line: &'a [u8], key: &str) -> &'a [u8] {
    let k = format!(" {key} ");
    let at = line.windows(k.len()).rposition(|w| w == k.as_bytes()).unwrap() + k.len();
    let end = line[at..].iter().position(|&b| b == b' ').map_or(line.len(), |e| at + e);
    &line[at..end]
}

fn flag(line: &[u8], key: &str) -> bool {
    word(line, key) == b"1"
}

fn command(name: &[u8]) -> MenuCommand {
    match name {
        b"MSEOpen" => MenuCommand::MainOpened,
        b"MSEGameSettings" => MenuCommand::Settings,
        b"MSEExitGame" => MenuCommand::Quit,
        b"MSESinglePlayer" => MenuCommand::SinglePlayer,
        b"MSEMultiPlayer" => MenuCommand::Multiplayer,
        b"EEEESubMenuOpen" => MenuCommand::GameTools,
        b"EEEEEditor" => MenuCommand::CampaignEditor,
        b"EEEEMainMenu" => MenuCommand::LeaveTools,
        b"EEEEScenarioEditor" => MenuCommand::ScenarioEditor,
        b"EEEECivBuilder" => MenuCommand::CivilizationBuilder,
        b"SPEOpen" => MenuCommand::SinglePlayerOpened,
        b"SPECampaign" => MenuCommand::CampaignPicker,
        b"SPECivCampaign" => MenuCommand::LoadScenario,
        b"SPELoadGame" => MenuCommand::LoadGame,
        b"SPEMainMenu" => MenuCommand::LeaveSinglePlayer,
        b"SPERandomMap" => MenuCommand::RandomMap,
        _ => panic!("event {}", String::from_utf8_lossy(name)),
    }
}

#[test]
fn replays_the_menus_golden() {
    let sim_world = &mut ee_sim::World::new();
    // (the driver's stdout is in text mode: CR LF)
    let lines: Vec<&[u8]> =
        GOLDEN.split(|&b| b == b'\n').map(|l| l.strip_suffix(b"\r").unwrap_or(l)).filter(|l| !l.is_empty()).collect();
    let starts: Vec<usize> = (0..lines.len()).filter(|&i| lines[i].starts_with(b"case ")).collect();
    assert_eq!(starts.len(), 2000);
    let mut civ_max = 0;
    let mut seen = std::collections::BTreeSet::new();
    for (n, &a) in starts.iter().enumerate() {
        let head = lines[a];
        let name = word(head, "event");
        let event = command(name);
        seen.insert(name);
        let mut d = Driver {
            form: std::str::from_utf8(word(head, "form")).unwrap().parse().unwrap(),
            typed: quoted(head, "name").to_vec(),
            player: quoted(head, "player").to_vec(),
            lobby_mp: flag(head, "mp"),
            state_mp: flag(head, "state"),
            editor: flag(head, "editor"),
            saved: flag(head, "saved"),
            won: flag(head, "won"),
            adapter: word(head, "adapter").to_vec(),
            points: std::str::from_utf8(word(head, "points")).unwrap().parse().unwrap(),
            civ_max,
            ..Default::default()
        };
        if event == MenuCommand::MainOpened {
            d.main_menu_model(sim_world);
        }
        execute(&mut d, &RefCell::default(), event, sim_world);
        civ_max = d.civ_max;
        let state = format!(
            "' mp {} state {} editor {} saved {} won {} box '",
            d.lobby_mp as u8, d.state_mp as u8, d.editor as u8, d.saved as u8, d.won as u8
        );
        let result = cat(&[b"  result 0 player '", &d.player, state.as_bytes(), &d.typed, b"'"]);
        d.out.push(result);
        let b = starts.get(n + 1).copied().unwrap_or(lines.len());
        let golden = &lines[a + 1..b];
        for (k, x) in d.out.iter().enumerate() {
            assert_eq!(
                String::from_utf8_lossy(x),
                String::from_utf8_lossy(golden.get(k).copied().unwrap_or(b"(none)")),
                "case {n} line {k}"
            );
        }
        // the random map's slots after the result: the C++ host's lobby options
        let rest = &golden[d.out.len()..];
        assert!(rest.iter().all(|l| l.starts_with(b"  slot ")), "case {n}");
        assert_eq!(rest.len(), if event == MenuCommand::RandomMap { 16 } else { 0 }, "case {n}");
    }
    assert_eq!(seen.len(), 16);
}

#[test]
fn replays_the_play_campaign_golden() {
    let sim_world = &mut ee_sim::World::new();
    let lines: Vec<&[u8]> =
        CAMPAIGN.split(|&b| b == b'\n').map(|l| l.strip_suffix(b"\r").unwrap_or(l)).filter(|l| !l.is_empty()).collect();
    let starts: Vec<usize> = (0..lines.len()).filter(|&i| lines[i].starts_with(b"case ")).collect();
    assert_eq!(starts.len(), 2000);
    let state = RefCell::default();
    let mut manager: [Vec<u8>; 3] = Default::default();
    let mut seen = std::collections::BTreeSet::new();
    for (n, &a) in starts.iter().enumerate() {
        let head = lines[a];
        let num = |key: &str| -> usize { std::str::from_utf8(word(head, key)).unwrap().parse().unwrap() };
        let name = word(head, "event");
        let event = match name {
            b"Back" => Some(MenuCommand::LeaveCampaign),
            b"Campaign1" => Some(MenuCommand::Play(BuiltInCampaign::Roman)),
            b"Campaign2" => Some(MenuCommand::Play(BuiltInCampaign::Pacific)),
            b"Campaign3" => Some(MenuCommand::Play(BuiltInCampaign::Asian)),
            // The screen answers the mouse over a button by itself.
            b"MouseOver" => None,
            b"FormOpen" => Some(MenuCommand::CampaignOpened),
            b"Custom" => Some(MenuCommand::CustomCampaign),
            b"Learning" => Some(MenuCommand::Play(BuiltInCampaign::Tutorial)),
            other => panic!("event {}", String::from_utf8_lossy(other)),
        };
        seen.insert(name);
        let mut d = Driver {
            entity: num("entity") as u32,
            missing: num("missing") == 1,
            salt: num("salt"),
            manager: manager.clone(),
            all_open: num("open") == 1,
            ..Default::default()
        };
        match event {
            Some(command) => execute(&mut d, &state, command, sim_world),
            None => d.campaign_mouse_over(&state),
        }
        if event == Some(MenuCommand::CampaignOpened) {
            d.campaign_triggers();
        }
        let result = cat(&[
            b"  result 0 name '",
            &d.manager[0],
            b"' description '",
            &d.manager[1],
            b"' first '",
            &d.manager[2],
            format!("' open {}", d.all_open as u8).as_bytes(),
        ]);
        d.out.push(result);
        manager = d.manager.clone();
        let b = starts.get(n + 1).copied().unwrap_or(lines.len());
        let golden = &lines[a + 1..b];
        assert_eq!(d.out.len(), golden.len(), "case {n}");
        for (k, (x, y)) in d.out.iter().zip(golden).enumerate() {
            assert_eq!(String::from_utf8_lossy(x), String::from_utf8_lossy(y), "case {n} line {k}");
        }
    }
    assert_eq!(seen.len(), 8);
}

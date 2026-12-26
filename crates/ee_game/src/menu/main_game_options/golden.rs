//! The in-game options menu against the real C++: a scratch driver (`build/sc7/options_driver.cpp`) ran the
//! unmodified `EEUIEMainGameOptionsEvents.cpp` over fake forms (the menu's buttons, the main game form's options
//! button), triggers, the close event, hot keys, manager, user interface thread, communications (server and client),
//! the physics thread, the world, its players and the intro manager: one session of 2,000 cases, each perturbing the
//! state (printed), then opening the menu, firing one stored trigger (an event kind drawn first), the Escape hot key,
//! the form's close event, a queued posted event, the manager's briefing event or a pending question's yes
//! (`golden_main_game_options.txt`). The replay runs [`dispatch`] over a host that keeps the same world and prints
//! what the driver's fakes print for each host call. The driver relinked over `EEScreens.cpp` and this crate prints the
//! same file, and the same on seeds 2-4 at ten times the size.

use std::collections::{BTreeMap, VecDeque};

use super::*;

const GOLDEN: &[u8] = include_bytes!("../golden_main_game_options.txt");

/// The buttons' trigger (`lle/UIControl.h`).
const BUTTON_UP: u32 = 0x3f0;

fn event_name(event: impl Into<MenuEvent>) -> String {
    let event = match event.into() {
        MenuEvent::Options(event) => event,
        other => return format!("screen {}", other.number()),
    };
    match event {
        OptionsEvent::ReturnToGame => "class EEUIEMGOEReturnToGame",
        OptionsEvent::Resign => "class EEUIEMGOEResign",
        OptionsEvent::Restart => "class EEUIEMGOERestartGame",
        OptionsEvent::ReturnToEditor => "class EEUIEMGOEReturnToEditor",
        OptionsEvent::LoadSavedGame => "class EEUIEMGOELoadSavedGame",
        OptionsEvent::SaveGame => "class EEUIEMGOESaveGame",
        OptionsEvent::Pause => "class EEUIEMGOEPauseGame",
        OptionsEvent::PreviousMessages => "class EEUIEMGOEPreviousMessages",
        OptionsEvent::LoadScenario | OptionsEvent::LoadScenarioPosted => "class EEUIEMGOELoadScenario",
        OptionsEvent::Briefing => "class EEUIEMGOEGameBriefing",
        OptionsEvent::Settings => "class EEUIEMGOEGameSettings",
        OptionsEvent::Exit => "class EEUIEMGOEExitGame",
        OptionsEvent::Open => "class EEUIEMGOEOpenOptionsScreen",
        OptionsEvent::Close => "class EEUIEMGOECloseOptions",
        OptionsEvent::DisplayIntro => "class EEUIEMGDisplayScenarioIntro",
        OptionsEvent::ResignYes
        | OptionsEvent::RestartYes
        | OptionsEvent::ReturnToEditorYes
        | OptionsEvent::ExitYes => return format!("screen {}", event.number()),
    }
    .to_string()
}

/// The driver's world.
#[derive(Default)]
struct World {
    out: Vec<String>,
    server: bool,
    migrating: bool,
    playback: bool,
    cts: u32,
    multiplayer: bool,
    editor: bool,
    paused: bool,
    observer: bool,
    scenario: bool,
    intro: bool,
    close_result: i32,
    open_result: i32,
    music: String,
    flags: (bool, bool),
    saved: u32,
    string_id: u32,
    triggers: BTreeMap<(u32, u32), OptionsEvent>,
    hot_key: Option<OptionsEvent>,
    scenario_posted: bool,
    posted: VecDeque<MenuEvent>,
    yes: Option<OptionsEvent>,
}

impl World {
    fn line(&mut self, text: String) {
        self.out.push(text);
    }
}

impl OptionsHost for World {
    fn pause(&mut self) {
        self.line("  worldpause".into());
    }
    fn return_to_editor(&mut self) {
        self.line("  threadpost 0x402 1".into());
        self.line(format!("  posteditor {}", self.editor as i32));
        self.line("  postpause 1".into());
    }
    fn toggle_user_pause(&mut self) {
        self.line("  postaction class EEAUserPauseGame".into());
    }
    fn request_pause(&mut self) {
        self.line("  local 57 255".into());
    }
    fn open_scenario_load(&mut self, _world: &mut ee_sim::World) {
        self.line("  pop".into());
        self.line("  swap 20".into());
        self.line("  serverpause".into());
        self.line("  postpause 1".into());
        self.flags = (false, true);
        self.saved = 1;
    }
    fn show_briefing(&mut self, _world: &mut ee_sim::World) {
        self.line("  displayintro".into());
    }
    fn exit_game(&mut self, _world: &mut ee_sim::World) {
        self.line("  exitgame".into());
    }
    fn replace_scenario_posted(&mut self, posted: bool) -> bool {
        std::mem::replace(&mut self.scenario_posted, posted)
    }
    fn post_event(&mut self, event: MenuEvent) {
        self.line(format!("  postevent {} 999", event_name(event)));
        self.posted.push_back(event);
    }

    fn resign(&mut self) {
        self.line("  local 163 255".into());
    }
    fn restart(&mut self) {
        self.line("  postrestart".into());
    }

    fn open_screen(&mut self, screen: ScreenId, _world: &mut ee_sim::World) {
        self.line(format!("  openform {} -> {}", screen.number(), self.open_result));
    }
    fn close_screen(&mut self, _world: &mut ee_sim::World) {
        self.line(format!("  closeform 999 -> {}", self.close_result));
    }
    fn open_settings(&mut self, world: &mut ee_sim::World) {
        self.line(format!("  openevent 5 {}", event_name(crate::menu::settings_form::SettingsEvent::OpenInGame)));
        self.open_screen(ScreenId::Settings, world);
    }

    fn is_server(&mut self, _world: &ee_sim::World) -> bool {
        self.server
    }
    fn is_multiplayer(&mut self, _world: &ee_sim::World) -> bool {
        self.multiplayer
    }
    fn ticks_processed(&mut self, _world: &ee_sim::World) -> u32 {
        self.cts
    }
    fn in_editor(&mut self) -> bool {
        self.editor
    }
    fn user_paused(&mut self, _world: &ee_sim::World) -> bool {
        self.paused
    }
    fn resign_hidden(&mut self, _world: &ee_sim::World) -> bool {
        self.observer || self.scenario
    }
    fn cannot_exit(&mut self, _world: &ee_sim::World) -> bool {
        if self.server {
            self.migrating
        } else {
            self.playback
        }
    }
    fn has_briefing_screen(&mut self, _world: &ee_sim::World) -> bool {
        self.intro
    }

    fn stop_options_blinking(&mut self) {
        self.line("  blinking 403 0".into());
    }
    fn set_escape_event(&mut self, event: OptionsEvent) {
        self.line("  removehotkeys 28".into());
        self.line(format!("  hotkey 28 1 32767 32767 32767 {} null null null 0 0", event_name(event)));
        self.hot_key = Some(event);
    }
    fn set_button_event(&mut self, button: Button, event: OptionsEvent) {
        self.line(format!("  trigger {} {BUTTON_UP} {}", button.control(), event_name(event)));
        self.triggers.insert((button.control(), BUTTON_UP), event);
    }
    fn show_button(&mut self, button: Button, shown: bool) {
        self.line(format!("  mode {} {}", button.control(), shown as u32));
    }
    fn set_button_text(&mut self, button: Button, text: &[u8]) {
        self.line(format!("  buttontext {} '{}' font 1", button.control(), String::from_utf8_lossy(text)));
    }
    fn set_button_help(&mut self, button: Button, id: u32) {
        assert_eq!(button, Button::Exit);
        self.string_id = id;
    }

    fn ask(&mut self, text: &[u8], yes: OptionsEvent) {
        self.line(format!("  question '{}' 1 999 1 0", String::from_utf8_lossy(text)));
        self.yes = Some(yes);
    }
    fn message(&mut self, text: &[u8]) {
        self.line(format!("  display '{}' 1 999 0 1", String::from_utf8_lossy(text)));
    }
    fn string(&mut self, id: u32, _sim_world: &mut ee_sim::World) -> Vec<u8> {
        format!("S{id}").into_bytes()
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

#[test]
fn play_scenario_posts_once_per_open_and_the_posted_event_runs_without_a_menu() {
    let mut state = ee_sim::World::new();
    let mut host = World { server: true, cts: 1, intro: true, ..Default::default() };
    for _ in 0..2 {
        dispatch(&mut host, OptionsEvent::Open, &mut state);
        host.out.clear();
        dispatch(&mut host, OptionsEvent::LoadScenario, &mut state);
        assert_eq!(host.posted.pop_front(), Some(OptionsEvent::LoadScenarioPosted.into()));
        assert_eq!(host.out.len(), 1);
        host.out.clear();
        dispatch(&mut host, OptionsEvent::LoadScenario, &mut state);
        assert!(host.posted.is_empty());
        assert!(host.out.iter().any(|action| action == "  swap 20"));
    }
    let mut next = World { server: true, cts: 1, intro: true, ..Default::default() };
    dispatch(&mut next, OptionsEvent::LoadScenarioPosted, &mut state);
    assert!(next.out.iter().any(|action| action == "  swap 20"));
    assert!(next.posted.is_empty());
}

#[test]
fn golden_main_game_options() {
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
    let mut w = World::default();
    let mut kinds = BTreeMap::<String, usize>::new();
    for (n, case) in cases.iter().enumerate() {
        let v = words(case[1]);
        assert_eq!(v[0], "state");
        let b = |i: usize| v[i] == "1";
        (w.server, w.migrating, w.playback) = (b(2), b(4), b(6));
        w.cts = v[8].parse().unwrap();
        (w.multiplayer, w.editor, w.paused, w.observer, w.scenario, w.intro) =
            (b(10), b(12), b(14), b(16), b(18), b(20));
        (w.close_result, w.open_result) = (v[22].parse().unwrap(), v[24].parse().unwrap());
        w.music = v[26].clone();
        w.flags = (b(28), b(29));
        let action = words(case[2]);
        let name = action[1..].join(" ");
        let kind = if action[0] == "fire" { action[3..].join(" ") } else { action[0].clone() };
        *kinds.entry(kind).or_default() += 1;
        w.out.clear();
        let event = match action[0].as_str() {
            "open" => Some(OptionsEvent::Open),
            "hotkey" => w.hot_key,
            "close" => Some(OptionsEvent::Close),
            "intro" => Some(OptionsEvent::DisplayIntro),
            // another screen's event is only taken off the queue
            "posted" => match w.posted.pop_front().unwrap() {
                MenuEvent::Options(event) => Some(event),
                _ => None,
            },
            "yes" => {
                let yes = w.yes.take().unwrap();
                dispatch(&mut w, yes, sim_world);
                None
            }
            "fire" => {
                let key = (action[1].parse().unwrap(), action[2].parse().unwrap());
                assert_eq!(event_name(w.triggers[&key]), action[3..].join(" "), "case {n}");
                Some(w.triggers[&key])
            }
            other => panic!("case {n}: {other}"),
        };
        if let Some(e) = event {
            if action[0] != "fire" {
                assert_eq!(event_name(e), name, "case {n}");
            }
            dispatch(&mut w, e, sim_world);
        }
        let after = format!(
            "  after music '{}' flags {} {} saved {} stringid {}",
            w.music, w.flags.0 as i32, w.flags.1 as i32, w.saved, w.string_id
        );
        w.line(after);
        // (the opening hung a close event that does nothing on the form; no screen keeps one now, and an event has no
        // result)
        let gone = ["  closeevent 28 ", "  result "];
        let expected: Vec<_> = case[3..].iter().filter(|line| !gone.iter().any(|g| line.starts_with(g))).collect();
        for (i, e) in expected.iter().enumerate() {
            assert!(i < w.out.len(), "case {n} ({}): missing line {i}: {e}", case[2]);
            assert_eq!(w.out[i], **e, "case {n} ({}) line {i}", case[2]);
        }
        assert_eq!(w.out.len(), expected.len(), "case {n}: extra lines");
    }
    // the 12 control event kinds fired, and the six other actions ran
    assert_eq!(kinds.len(), 18, "{kinds:?}");
}

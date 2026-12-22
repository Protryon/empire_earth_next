//! The campaign scenario select form (form 33) and the scenario intro form (form 19) whole: the original
//! `EEUIECampaignSelectScreenEvents.cpp` and the events of `EEUIEScenarioIntroEvents.cpp` (and the intro buttons' empty
//! mouse over and out events of `EEUIManager.cpp`) over a host for each form ([`CampaignHost`], [`IntroHost`]). The campaign and its progress, the scenario files and the intro form's
//! manager (`EEUISCIFormManager`: the media strings and files) stay the game's, behind the host; the one state here is
//! the intro's briefing sound.
//!
//! Intro events are posted without a form.

use std::sync::Mutex;

use ee_base::plat_core::utf8;
use ee_sim::World;

// ---- the events (EEScreenEvent::mEvent)

/// The campaign scenario select form: its open event (set by the play campaign and custom campaign screens and the
/// post-game summary), its close event (nothing), the custom campaign list's and the scenario list's selection, the
/// difficulty, Start, Back, and the open-error message's callback (no event object).
pub const EE_SCREENS_CS_OPEN: u32 = 0x2101;
pub const EE_SCREENS_CS_CLOSE: u32 = 0x2102;
pub const EE_SCREENS_CS_SELECT_CAMPAIGN: u32 = 0x2103;
pub const EE_SCREENS_CS_SELECT_SCENARIO: u32 = 0x2104;
pub const EE_SCREENS_CS_DIFFICULTY: u32 = 0x2105;
pub const EE_SCREENS_CS_START: u32 = 0x2106;
pub const EE_SCREENS_CS_BACK: u32 = 0x2107;
pub const EE_SCREENS_CS_CLOSE_CALLBACK: u32 = 0x2108;
/// The scenario intro form: its open and close events, Back, the briefing, hints and history pages, the map, the movie
/// button (the original played the scenario's movie, then the sound; no movie plays: the sound-over event is posted
/// at once, as the original did for a scenario without a movie), Start, and the buttons' mouse over and out (nothing).
pub const EE_SCREENS_SI_OPEN: u32 = 0x1301;
pub const EE_SCREENS_SI_CLOSE: u32 = 0x1302;
pub const EE_SCREENS_SI_BACK: u32 = 0x1303;
pub const EE_SCREENS_SI_BRIEFING: u32 = 0x1304;
pub const EE_SCREENS_SI_HINTS: u32 = 0x1305;
pub const EE_SCREENS_SI_HISTORY: u32 = 0x1306;
pub const EE_SCREENS_SI_MAP: u32 = 0x1307;
pub const EE_SCREENS_SI_MOVIE: u32 = 0x1308;
pub const EE_SCREENS_SI_SOUND_OVER: u32 = 0x1309;
pub const EE_SCREENS_SI_START: u32 = 0x130a;
pub const EE_SCREENS_SI_MOUSE: u32 = 0x130b;

// ---- the numbers of the screens' shared view and of the replays

#[cfg(test)]
pub const EE_SCREENS_OP_REMOVE_BACKGROUND: u32 = 0x180; // (id) RemoveBackground(GetBackgroundByID(id)) when there is one
pub const EE_SCREENS_GAME_SI_FLAGS: u32 = 0x188; // -> the intro manager's flags (SI_FLAG_*)
#[cfg(test)]
pub const EE_SCREENS_GAME_SI_SET_FLAG: u32 = 0x189; // (flag, on) sets one
#[cfg(test)]
pub const EE_SCREENS_GAME_SI_BLINK_OFF: u32 = 0x18a; // the intro manager's SetBlinking(false)
pub const EE_SCREENS_GAME_SOUND_STOP: u32 = 0x18b; // (id) gSoundManager->Stop(id, false)
pub const EE_SCREENS_GAME_SOUND_LATENCY: u32 = 0x18c; // (ms) gSoundManager->SetLatency
#[cfg(test)]
pub const EE_SCREENS_GAME_SI_OPEN_MAP: u32 = 0x18d; // -> the intro manager's OpenMap()
#[cfg(test)]
pub const EE_SCREENS_GAME_SI_OPEN_SOUND: u32 = 0x18f; // -> OpenSound()
#[cfg(test)]
pub const EE_SCREENS_GAME_SI_PLAY_SOUND: u32 = 0x191; // (id) GetSound, the briefing sound loaded and registered -> its id
#[cfg(test)]
pub const EE_SCREENS_GAME_SI_GET_SCENARIO: u32 = 0x193; // -> GetScenario (the host keeps the spec)
#[cfg(test)]
pub const EE_SCREENS_GAME_SI_POST_LOAD: u32 = 0x194; // PostLoadSavedGame(that spec)
#[cfg(test)]
pub const EE_SCREENS_GAME_SI_START_GAME: u32 = 0x195; // (campaign) the options, a local server, start loading
#[cfg(test)]
pub const EE_SCREENS_GAME_CAMPAIGN_UPDATE_CHECKSUM: u32 = 0x196; // the campaign form manager's UpdateChecksum()
pub const EE_SCREENS_GAME_CAMPAIGN_CHECKSUM: u32 = 0x197; // -> its mChecksum
pub const EE_SCREENS_GAME_DIFFICULTY: u32 = 0x199; // -> gDifficultyLevel
#[cfg(test)]
pub const EE_SCREENS_GAME_CS_SET_DIFFICULTY: u32 = 0x19a; // (level) the campaign's, the game's and the options'
pub const EE_SCREENS_GAME_CAMPAIGN_ALL_OPEN_GET: u32 = 0x19b; // -> the campaign form manager's mAllScenariosOpen
/// The intro manager's flags.
pub const EE_SCREENS_SI_FLAG_IN_GAME: u32 = 1;
pub const EE_SCREENS_SI_FLAG_LOADING: u32 = 2;
pub const EE_SCREENS_SI_FLAG_CAMPAIGN: u32 = 4;
pub const EE_SCREENS_SI_FLAG_SCROLL: u32 = 8;
/// Texts.
pub const EE_SCREENS_TEXT_SI_BRIEFING: u32 = 0x50; // the intro manager's GetBriefing()
pub const EE_SCREENS_TEXT_SI_HINTS: u32 = 0x51; // GetHints()
pub const EE_SCREENS_TEXT_SI_HISTORY: u32 = 0x52; // GetHistory()
pub const EE_SCREENS_TEXT_CS_CAMPAIGN_NAME: u32 = 0x53; // the campaign form manager's mCampaignName
pub const EE_SCREENS_TEXT_CS_DESCRIPTION: u32 = 0x57; // the campaign form manager's mDescription

/// The forms.
pub const SC_FORM_INTRO: u32 = 19;
pub const SC_FORM_SELECT: u32 = 33;
pub(crate) const SC_FORM_SCENARIO_LOAD: u32 = 20;
// the controls (ee/EEUIManager.h), backgrounds and strings (ee/EEStringIDs.h)
const SC_SI_MAP_BUTTON: u32 = 0;
const SC_SI_MOVIE_BUTTON: u32 = 4;
const SC_SI_START_BUTTON: u32 = 5;
pub(crate) const SC_SI_TEXT: u32 = 7;
pub(crate) const SC_SI_TITLE: u32 = 8;
pub(crate) const SC_CS_SCENARIOS: u32 = 2;
pub(crate) const SC_CS_DESCRIPTION: u32 = 4;
pub(crate) const SC_CS_DIFFICULTY_LABEL: u32 = 5;
pub(crate) const SC_CS_DIFFICULTY: u32 = 6;
const SC_CS_START: u32 = 7;
const SC_CS_BACK: u32 = 8;
pub(crate) const SC_CS_CAMPAIGNS: u32 = 9;
pub(crate) const SC_CS_PROGRESS: u32 = 10;
const SC_BACKGROUND_TEXT: u32 = 0x49;
const SC_BACKGROUND_81: u32 = 0x81;
const SC_IDS_MENU_BRIEFING: u32 = 7075;
const SC_IDS_MENU_HISTORY: u32 = 7076;
const SC_IDS_MENU_HINTS: u32 = 7077;
const SC_IDS_NO_DESCRIPTION: u32 = 7124;
const SC_IDS_FILE_COULDNT_BE_OPENED: u32 = 7152;
const SC_IDS_DIFFICULTIES: [u32; 3] = [30269, 30248, 30270]; // easy, medium, hard
const SC_IDS_CAMPAIGN_COMPLETED: u32 = 31806;
const SC_IDS_SCENARIO_COMPLETED: u32 = 31807;
/// The intro's briefing sound (`sSoundID`: its close and sound-over stop it, its open resets it to none).
pub struct ScenarioScreens {
    /// The playing instance (`None`: no sound). It starts as the original's zeroed static, instance 0.
    pub sound: Option<u32>,
}

impl ScenarioScreens {
    pub const fn new() -> Self {
        ScenarioScreens { sound: Some(0) }
    }
}

impl Default for ScenarioScreens {
    fn default() -> Self {
        Self::new()
    }
}

/// The intro manager's flags.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct IntroFlags {
    /// Opened over a running game.
    pub(crate) in_game: bool,
    /// A saved game of the scenario is being loaded.
    pub(crate) loading: bool,
    pub(crate) campaign: bool,
    /// The briefing opens at its end.
    pub(crate) scroll_to_end: bool,
}

/// A page of the intro's text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum IntroPage {
    Briefing,
    Hints,
    History,
}

/// The checksum of a built-in campaign that any file passes.
const ANY_CHECKSUM: u32 = 1;

/// What the campaign scenario select screen shows of the game. Texts are the game's UTF-8 bytes.
pub(crate) trait CampaignView {
    /// A resource string (whatever `GetString` left when it fails).
    fn string(&mut self, id: u32, world: &mut World) -> Vec<u8>;
    fn difficulty(&mut self, world: &World) -> u32;
    /// Every scenario can be chosen, not only the completed ones and the next.
    fn all_open(&mut self, world: &World) -> bool;
    fn scenarios(&mut self, world: &mut World) -> Vec<Vec<u8>>;
    /// The scenarios the player has completed, none when the progress does not load.
    fn completed(&mut self, world: &mut World) -> Vec<Vec<u8>>;
    /// "`completed` of `scenarios`".
    fn progress(&mut self, completed: usize, scenarios: usize) -> Vec<u8>;
    fn description(&mut self, world: &mut World) -> Vec<u8>;
}

/// What the campaign scenario select form asks of its screen and of the game.
pub(crate) trait CampaignHost: CampaignView {
    // ---- the screen

    fn show_difficulty(&mut self);
    /// The event of a list's or the box's selection, or of a button's press.
    fn set_trigger(&mut self, control: u32, trigger: CampaignTrigger, event: u32);
    fn clear_scenarios(&mut self);
    fn append_scenario(&mut self, text: &[u8]);
    fn scenario_count(&mut self) -> u32;
    fn scenario_line(&mut self, line: u32) -> Vec<u8>;
    fn selected_line(&mut self) -> u32;
    fn select_line(&mut self, line: u32);
    /// The custom campaign list's selected line.
    fn selected_campaign(&mut self) -> Vec<u8>;
    fn clear_difficulties(&mut self);
    fn append_difficulty(&mut self, text: &[u8]);
    fn selected_difficulty(&mut self) -> u32;
    fn select_difficulty(&mut self, level: u32);
    fn set_description(&mut self, text: &[u8]);
    /// The progress line, hidden without a text.
    fn show_progress(&mut self, text: Option<&[u8]>);
    fn remove_map(&mut self);
    /// The campaign's picture behind the screen, when the data path has it.
    fn show_map(&mut self);
    fn open_intro(&mut self, world: &mut World);
    fn close_screen(&mut self);
    /// A message whose end closes the screen.
    fn report_and_close(&mut self, text: &[u8]);

    // ---- the campaign

    fn show_single_player(&mut self, world: &mut World);
    fn campaign_name(&mut self, world: &mut World) -> Vec<u8>;
    fn set_campaign_name(&mut self, name: &[u8]);
    fn set_scenario_name(&mut self, name: &[u8]);
    fn campaign_extension(&mut self, world: &mut World) -> Vec<u8>;
    /// The checksum a built-in campaign must have, `None` for another campaign.
    fn built_in(&mut self, name: &[u8], world: &mut World) -> Option<u32>;
    /// The campaign loaded, or the error's text.
    fn load_campaign(&mut self, name: &[u8], world: &mut World) -> Result<(), Vec<u8>>;
    fn update_checksum(&mut self, world: &mut World);
    fn checksum(&mut self, world: &World) -> u32;
    /// The campaign's file found and, when it is `valid`, its archive added to the data path: whether it was added.
    fn add_archive(&mut self, valid: bool, file: &[u8], world: &mut World) -> bool;
    fn set_difficulty(&mut self, level: i32, world: &mut World);
    /// Whether the campaign's scenario is there and its header loads.
    fn scenario_loads(&mut self, name: &[u8], world: &mut World) -> bool;
    /// The campaign's scenario put into the intro's manager: false when its file or its header does not load.
    fn prepare_intro(&mut self, name: &[u8], world: &mut World) -> bool;
}

/// What fires an event of the campaign scenario select form.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CampaignTrigger {
    SelectionChanged,
    ButtonUp,
}

/// What the scenario intro shows of the game.
pub(crate) trait IntroView {
    fn string(&mut self, id: u32, world: &mut World) -> Vec<u8>;
    fn text(&mut self, page: IntroPage, world: &mut World) -> Vec<u8>;
    fn flags(&mut self, world: &World) -> IntroFlags;
    /// The scenario's map picture opened: whether it has one.
    fn open_map(&mut self) -> bool;
    /// The scenario's briefing sound opened: whether it has one.
    fn open_sound(&mut self) -> bool;
}

/// What the scenario intro form asks of its screen and of the game.
pub(crate) trait IntroHost: IntroView {
    // ---- the screen

    /// The page's heading, hidden without a text.
    fn show_title(&mut self, text: Option<&[u8]>);
    fn show_button(&mut self, control: u32, visible: bool);
    fn enable_buttons(&mut self);
    fn show_background(&mut self, id: u32, visible: bool);
    fn set_tab_stop(&mut self, stop: u32);
    fn set_text(&mut self, text: &[u8]);
    fn clear_text(&mut self);
    fn text_lines(&mut self) -> u32;
    fn scroll_to(&mut self, line: u32);
    fn remove_map(&mut self);
    /// The scenario's map picture behind the screen, unless it shows already.
    fn show_map(&mut self);
    /// The event through the user interface's messages.
    fn post_event(&mut self, event: u32, world: &mut World);
    /// The event with the next input.
    fn queue_event(&mut self, event: u32);
    fn open_scenario_load(&mut self, world: &mut World);
    fn open_main_game(&mut self);
    fn close_screen(&mut self);
    fn stop_blinking(&mut self);
    fn sleep(&mut self, milliseconds: u32);

    // ---- the sound

    fn stop_sound(&mut self, sound: u32, world: &World);
    /// The briefing sound played once after `last`: its instance.
    fn play_sound(&mut self, last: Option<u32>) -> Option<u32>;
    fn set_sound_latency(&mut self, milliseconds: u32, world: &World);
    /// The sound manager's volume to 0.
    fn mute(&mut self, world: &World);

    // ---- the scenario

    fn set_scroll_to_end(&mut self, enabled: bool);
    fn clear_in_game(&mut self);
    fn clear_loading(&mut self);
    /// The scenario's file taken from the intro's manager: whether there is one.
    fn take_scenario(&mut self) -> bool;
    /// The taken file's load posted.
    fn post_load(&mut self);
    /// The single player game of the taken file started.
    fn start_game(&mut self, campaign: bool, world: &mut World);
}

/// The scenario intro form's event for a control event id (its buttons, their mouse over and out); 0 for another.
pub fn scenario_intro_event_for(id: u32) -> u32 {
    match id {
        94 => EE_SCREENS_SI_BACK,
        95 => EE_SCREENS_SI_BRIEFING,
        96 => EE_SCREENS_SI_HINTS,
        97 => EE_SCREENS_SI_HISTORY,
        98 => EE_SCREENS_SI_MAP,
        99 => EE_SCREENS_SI_MOVIE,
        100 => EE_SCREENS_SI_START,
        124..=137 => EE_SCREENS_SI_MOUSE,
        _ => 0,
    }
}

pub fn is_scenario_event(event: u32) -> bool {
    (EE_SCREENS_CS_OPEN..=EE_SCREENS_CS_CLOSE_CALLBACK).contains(&event)
        || (EE_SCREENS_SI_OPEN..=EE_SCREENS_SI_MOUSE).contains(&event)
}

/// `name.GetIndexedSubstring(0, name.Find(suffix, 0) - 1)` of a `UWideString`: the characters before the first
/// match of `suffix` (compared character by character from each character on; the whole name when none).
pub fn without_suffix<'a>(name: &'a [u8], suffix: &[u8]) -> &'a [u8] {
    let chars = utf8::char_len(name);
    let suffix_chars = utf8::char_len(suffix);
    let mut found = chars;
    if chars >= suffix_chars {
        let last = chars - suffix_chars;
        for i in 0..=last {
            let at = utf8::bytes_of_chars(name, i);
            if name[at..].starts_with(suffix) {
                found = i;
                break;
            }
        }
    }
    &name[..utf8::bytes_of_chars(name, found)]
}

/// The text shown after a finished scenario's name: a space and the completed string.
fn completed_suffix(host: &mut impl CampaignHost, world: &mut World) -> Vec<u8> {
    [b" ".as_slice(), &host.string(SC_IDS_SCENARIO_COMPLETED, world)].concat()
}

fn close_campaign_message(host: &mut impl CampaignHost, error: &[u8], name: &[u8]) {
    host.report_and_close(&[error, b"\n\"", name, b"\""].concat());
}

/// The selected scenario list line's scenario name (without the completed text); none for an empty list.
fn selected_scenario(host: &mut impl CampaignHost, world: &mut World) -> Option<Vec<u8>> {
    let selection = host.selected_line();
    if host.scenario_count() == 0 {
        return None;
    }
    let suffix = completed_suffix(host, world);
    let line = host.scenario_line(selection);
    Some(without_suffix(&line, &suffix).to_vec())
}

/// The current campaign loaded and its open scenarios listed (completed ones marked), the progress text, the map
/// backdrop (`show_map`), the next scenario selected and the difficulty shown; a campaign that does not load or
/// open reports it and closes the form. `built_in` is the checksum a built-in campaign must have.
fn refresh(host: &mut impl CampaignHost, built_in: Option<u32>, show_map: bool, world: &mut World) {
    host.show_single_player(world);
    host.clear_scenarios();
    host.clear_difficulties();
    for id in SC_IDS_DIFFICULTIES {
        let text = host.string(id, world);
        host.append_difficulty(&text);
    }
    host.remove_map();
    let name = host.campaign_name(world);
    let file = [b"Campaigns\\".as_slice(), &name, &host.campaign_extension(world)].concat();
    if let Err(error) = host.load_campaign(&name, world) {
        close_campaign_message(host, &error, &file);
        return;
    }
    let mut valid = true;
    if let Some(expected) = built_in {
        host.update_checksum(world);
        valid = expected == ANY_CHECKSUM || expected == host.checksum(world);
    }
    if !host.add_archive(valid, &file, world) {
        let error = host.string(SC_IDS_FILE_COULDNT_BE_OPENED, world);
        close_campaign_message(host, &error, &file);
        return;
    }
    if show_map {
        host.show_map();
    }
    let scenarios = host.scenarios(world);
    host.update_checksum(world);
    let completed = host.completed(world);
    let suffix = completed_suffix(host, world);
    let marked = |scenario: &[u8]| [scenario, &suffix].concat();
    if !host.all_open(world) {
        // the completed ones (marked), then the first one not completed
        for i in 0..=completed.len() {
            if i >= scenarios.len() {
                continue;
            }
            if i < completed.len() {
                if scenarios.contains(&completed[i]) {
                    host.append_scenario(&marked(&scenarios[i]));
                }
            } else {
                host.append_scenario(&scenarios[i]);
                break;
            }
        }
        if completed.is_empty() {
            host.show_progress(None);
        } else {
            let text = if completed.len() == scenarios.len() {
                host.string(SC_IDS_CAMPAIGN_COMPLETED, world)
            } else {
                host.progress(completed.len(), scenarios.len())
            };
            host.show_progress(Some(&text));
        }
    } else {
        for scenario in &scenarios {
            if completed.contains(scenario) {
                host.append_scenario(&marked(scenario));
            } else {
                host.append_scenario(scenario);
            }
        }
        host.show_progress(None);
    }
    // the next scenario: the first one not completed when all are open, else the last listed one
    let count = host.scenario_count();
    let mut selection = count;
    if host.all_open(world) {
        let suffix = completed_suffix(host, world);
        for i in 0..count {
            selection = i + 1;
            let line = host.scenario_line(i);
            if !completed.iter().any(|c| c.as_slice() == without_suffix(&line, &suffix)) {
                break;
            }
        }
    }
    host.select_line(selection.saturating_sub(1));
    let level = host.difficulty(world);
    host.select_difficulty(level);
}

/// One page of the intro's text under its heading.
fn page(host: &mut impl IntroHost, page: IntroPage, world: &mut World) {
    let title = match page {
        IntroPage::Briefing => SC_IDS_MENU_BRIEFING,
        IntroPage::Hints => SC_IDS_MENU_HINTS,
        IntroPage::History => SC_IDS_MENU_HISTORY,
    };
    let text = host.string(title, world);
    host.show_title(Some(&text));
    host.show_background(SC_BACKGROUND_TEXT, true);
    if page == IntroPage::Briefing {
        host.set_tab_stop(1);
    }
    let text = host.text(page, world);
    host.set_text(&text);
}

/// One of the two forms' events; false for another code (nothing called).
pub(crate) fn dispatch<H: CampaignHost + IntroHost>(
    host: &mut H,
    state: &Mutex<ScenarioScreens>,
    event: u32,
    world: &mut World,
) -> bool {
    campaign_event(host, event, world) || intro_event(host, state, event, world)
}

/// An event of the campaign scenario select form; false for another code (nothing called).
fn campaign_event(host: &mut impl CampaignHost, event: u32, world: &mut World) -> bool {
    match event {
        EE_SCREENS_CS_OPEN => {
            let name = host.campaign_name(world);
            let built_in = host.built_in(&name, world);
            host.show_difficulty();
            for (control, trigger, code) in [
                (SC_CS_CAMPAIGNS, CampaignTrigger::SelectionChanged, EE_SCREENS_CS_SELECT_CAMPAIGN),
                (SC_CS_SCENARIOS, CampaignTrigger::SelectionChanged, EE_SCREENS_CS_SELECT_SCENARIO),
                (SC_CS_DIFFICULTY, CampaignTrigger::SelectionChanged, EE_SCREENS_CS_DIFFICULTY),
                (SC_CS_START, CampaignTrigger::ButtonUp, EE_SCREENS_CS_START),
                (SC_CS_BACK, CampaignTrigger::ButtonUp, EE_SCREENS_CS_BACK),
            ] {
                host.set_trigger(control, trigger, code);
            }
            refresh(host, built_in, true, world);
        }
        EE_SCREENS_CS_SELECT_CAMPAIGN => {
            let name = host.selected_campaign();
            host.set_campaign_name(&name);
            refresh(host, None, false, world);
        }
        EE_SCREENS_CS_SELECT_SCENARIO => {
            // the campaign's description for the selected scenario, whose name is remembered
            let Some(name) = selected_scenario(host, world) else { return true };
            if host.scenario_loads(&name, world) {
                let mut text = host.description(world);
                if text.is_empty() {
                    text = host.string(SC_IDS_NO_DESCRIPTION, world);
                }
                host.set_description(&text);
                host.set_scenario_name(&name);
            }
        }
        EE_SCREENS_CS_DIFFICULTY => {
            let level = host.selected_difficulty();
            host.set_difficulty(level as i32, world);
        }
        EE_SCREENS_CS_START => {
            // the selected scenario's header into the intro form, which opens; one that does not open is reported
            let Some(name) = selected_scenario(host, world) else { return true };
            if host.prepare_intro(&name, world) {
                host.open_intro(world);
            } else {
                let error = host.string(SC_IDS_FILE_COULDNT_BE_OPENED, world);
                close_campaign_message(host, &error, &name);
            }
        }
        EE_SCREENS_CS_BACK | EE_SCREENS_CS_CLOSE_CALLBACK => host.close_screen(),
        EE_SCREENS_CS_CLOSE => {}
        _ => return false,
    }
    true
}

/// An event of the scenario intro form; false for another code (nothing called). No lock is held across a host call.
fn intro_event(host: &mut impl IntroHost, state: &Mutex<ScenarioScreens>, event: u32, world: &mut World) -> bool {
    match event {
        EE_SCREENS_SI_MOUSE => {}
        EE_SCREENS_SI_BACK => {
            // back to the game, the main game form, the campaign or the scenario load screen
            host.show_title(None);
            let flags = host.flags(world);
            if flags.in_game {
                host.close_screen();
            } else if flags.loading {
                host.open_main_game();
            } else if flags.campaign {
                host.close_screen();
            } else {
                host.open_scenario_load(world);
            }
        }
        EE_SCREENS_SI_BRIEFING => {
            page(host, IntroPage::Briefing, world);
            if host.flags(world).scroll_to_end {
                let lines = host.text_lines();
                if lines > 0 {
                    host.scroll_to(lines - 1);
                }
                host.set_scroll_to_end(false);
            }
        }
        EE_SCREENS_SI_HINTS => page(host, IntroPage::Hints, world),
        EE_SCREENS_SI_HISTORY => page(host, IntroPage::History, world),
        EE_SCREENS_SI_MAP => {
            host.show_title(None);
            host.clear_text();
            host.show_background(SC_BACKGROUND_TEXT, false);
        }
        EE_SCREENS_SI_CLOSE => {
            // the briefing's blinking and sound stopped, the map backdrop dropped
            host.stop_blinking();
            host.clear_in_game();
            host.clear_loading();
            let sound = state.lock().unwrap().sound;
            if let Some(sound) = sound {
                host.stop_sound(sound, world);
                host.set_sound_latency(200, world);
            }
            host.remove_map();
            host.sleep(500);
        }
        EE_SCREENS_SI_MOVIE => {
            // the sound at once (the original played the scenario's movie first when it had one)
            host.post_event(EE_SCREENS_SI_SOUND_OVER, world);
        }
        EE_SCREENS_SI_SOUND_OVER => {
            // the briefing sound once, then the briefing page
            let last = state.lock().unwrap().sound;
            if let Some(sound) = last {
                host.stop_sound(sound, world);
            }
            host.enable_buttons();
            if host.open_sound() {
                let sound = host.play_sound(last);
                state.lock().unwrap().sound = sound;
            }
            host.post_event(EE_SCREENS_SI_BRIEFING, world);
        }
        EE_SCREENS_SI_OPEN => {
            // the map backdrop, the buttons that apply (the movie button for the sound alone: no movie plays), then the
            // sound or the briefing; no media: start at once
            state.lock().unwrap().sound = None;
            host.show_map();
            host.show_background(SC_BACKGROUND_81, false);
            let map = host.open_map();
            host.show_button(SC_SI_MAP_BUTTON, map);
            let sound = host.open_sound();
            host.show_button(SC_SI_MOVIE_BUTTON, sound);
            let flags = host.flags(world);
            host.show_button(SC_SI_START_BUTTON, !flags.in_game);
            let next = if !flags.in_game && !flags.loading {
                EE_SCREENS_SI_MOVIE
            } else {
                if flags.in_game {
                    host.set_scroll_to_end(true);
                }
                EE_SCREENS_SI_BRIEFING
            };
            let start = host.text(IntroPage::Briefing, world).is_empty()
                && host.text(IntroPage::Hints, world).is_empty()
                && host.text(IntroPage::History, world).is_empty()
                && !host.open_map()
                && !host.open_sound();
            if start {
                host.queue_event(EE_SCREENS_SI_START);
            } else {
                host.post_event(next, world);
            }
        }
        EE_SCREENS_SI_START => {
            // the saved game loaded, or a single player game of the scenario (or the campaign's) started
            host.show_title(None);
            if host.take_scenario() {
                host.mute(world);
                let flags = host.flags(world);
                if flags.loading {
                    host.post_load();
                    host.clear_loading();
                } else if !flags.in_game {
                    host.start_game(flags.campaign, world);
                }
            }
        }
        _ => return false,
    }
    true
}

#[cfg(test)]
mod golden;
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suffixes() {
        assert_eq!(without_suffix(b"Scenario 1 S31807", b" S31807"), b"Scenario 1");
        assert_eq!(without_suffix(b"Scenario 1", b" S31807"), b"Scenario 1");
        assert_eq!(without_suffix(b" S1", b" S1"), b"");
        assert_eq!(without_suffix("Zo\u{eb} x Zo\u{eb} x".as_bytes(), b" x"), "Zo\u{eb}".as_bytes());
        assert_eq!(without_suffix(b"ab", b"abc"), b"ab");
    }

    #[test]
    fn events() {
        assert_eq!(scenario_intro_event_for(94), EE_SCREENS_SI_BACK);
        assert_eq!(scenario_intro_event_for(100), EE_SCREENS_SI_START);
        assert_eq!(scenario_intro_event_for(101), 0);
        assert_eq!(scenario_intro_event_for(124), EE_SCREENS_SI_MOUSE);
        assert_eq!(scenario_intro_event_for(137), EE_SCREENS_SI_MOUSE);
        assert_eq!(scenario_intro_event_for(138), 0);
        assert!(is_scenario_event(EE_SCREENS_CS_CLOSE_CALLBACK) && is_scenario_event(EE_SCREENS_SI_MOUSE));
        assert!(!is_scenario_event(0x2109) && !is_scenario_event(0x130c));
    }

    /// A briefing sound that opens; every other question gets a no.
    struct Sounds {
        play: Option<u32>,
        log: Vec<String>,
    }

    impl IntroView for Sounds {
        fn string(&mut self, _: u32, _: &mut World) -> Vec<u8> {
            Vec::new()
        }
        fn text(&mut self, _: IntroPage, _: &mut World) -> Vec<u8> {
            Vec::new()
        }
        fn flags(&mut self, _: &World) -> IntroFlags {
            IntroFlags::default()
        }
        fn open_map(&mut self) -> bool {
            false
        }
        fn open_sound(&mut self) -> bool {
            true
        }
    }

    impl IntroHost for Sounds {
        fn show_title(&mut self, _: Option<&[u8]>) {}
        fn show_button(&mut self, _: u32, _: bool) {}
        fn enable_buttons(&mut self) {}
        fn show_background(&mut self, _: u32, _: bool) {}
        fn set_tab_stop(&mut self, _: u32) {}
        fn set_text(&mut self, _: &[u8]) {}
        fn clear_text(&mut self) {}
        fn text_lines(&mut self) -> u32 {
            0
        }
        fn scroll_to(&mut self, _: u32) {}
        fn remove_map(&mut self) {}
        fn show_map(&mut self) {}
        fn post_event(&mut self, _: u32, _: &mut World) {}
        fn queue_event(&mut self, _: u32) {}
        fn open_scenario_load(&mut self, _: &mut World) {}
        fn open_main_game(&mut self) {}
        fn close_screen(&mut self) {}
        fn stop_blinking(&mut self) {}
        fn sleep(&mut self, _: u32) {}
        fn stop_sound(&mut self, sound: u32, _: &World) {
            self.log.push(format!("stop {sound}"));
        }
        fn play_sound(&mut self, last: Option<u32>) -> Option<u32> {
            self.log.push(format!("play after {last:?}"));
            self.play
        }
        fn set_sound_latency(&mut self, _: u32, _: &World) {}
        fn mute(&mut self, _: &World) {}
        fn set_scroll_to_end(&mut self, _: bool) {}
        fn clear_in_game(&mut self) {}
        fn clear_loading(&mut self) {}
        fn take_scenario(&mut self) -> bool {
            false
        }
        fn post_load(&mut self) {}
        fn start_game(&mut self, _: bool, _: &mut World) {}
    }

    /// The briefing sound: the zeroed start stops instance 0, a played instance is stopped and passed on, and a
    /// play that finds no instance leaves nothing to stop.
    #[test]
    fn the_briefing_sound_is_stopped_only_when_one_plays() {
        let world = &mut World::new();
        let state = Mutex::new(ScenarioScreens::new());
        let mut h = Sounds { play: Some(7), log: Vec::new() };
        intro_event(&mut h, &state, EE_SCREENS_SI_SOUND_OVER, world);
        assert_eq!(h.log, ["stop 0", "play after Some(0)"]);
        assert_eq!(state.lock().unwrap().sound, Some(7));
        h.log.clear();
        h.play = None;
        intro_event(&mut h, &state, EE_SCREENS_SI_SOUND_OVER, world);
        assert_eq!(h.log, ["stop 7", "play after Some(7)"]);
        assert_eq!(state.lock().unwrap().sound, None);
        h.log.clear();
        intro_event(&mut h, &state, EE_SCREENS_SI_SOUND_OVER, world);
        intro_event(&mut h, &state, EE_SCREENS_SI_CLOSE, world);
        assert_eq!(h.log, ["play after None"]);
    }
}

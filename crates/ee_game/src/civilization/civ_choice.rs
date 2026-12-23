//! The civilization choice form (form 35, the predefined civilizations a player picks in game) whole: the original
//! `EEUIEPDCSEvents.cpp` and its header's in-class bodies (the form's open and close events, the list's selection,
//! the posted load of the selected civilization, Ok, Cancel and the statistics' clearing; the file helper
//! `GetSelectedCivilizationFile`) over a host ([`CivChoiceHost`]). The civilizations reach it as their name and file
//! texts by index.
//!
//! The form's controls: 0 Cancel, 1 Ok, 3 the civilization list (`EECBUIListBox`: lines "category/name/..."), 4 the
//! selected civilization's statistics (its upgrades), 5 the "Please wait" label.
//!
//! The form is model-backed (docs/progress/iced-phase3-plan.md, "The pattern"): its toolkit form is never created.
//! Its controls' state is [`CivChoiceForm`] (the two lists, the label), which [`FormHost`] reads and changes, handing
//! the game's calls to the game's host; the iced screen draws it.

use std::collections::BTreeMap;

use crate::civilization::civ_list;
use crate::civilization::civ_list_state::CivListBox;
use crate::civilization::civ_whole::CivCatalog;
use ee_sim::tech::civ_file::Civilization;

/// An event of the form.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CivChoiceEvent {
    Open,
    /// The form's close event (empty).
    Close,
    /// The civilization list's selection changed.
    Select,
    /// Ok (its button, Enter, the keypad's Enter, a double click on the list).
    Ok,
    Cancel,
    /// A button pressed on the civilization list: the statistics cleared without a selection past the first line.
    Clear,
    /// The posted load of the selected civilization, by its file's slot in [`PostedLoads`].
    Load(u8),
}

impl CivChoiceEvent {
    pub(crate) fn from_number(number: u32) -> Option<Self> {
        Some(match number {
            0x2301 => Self::Open,
            0x2302 => Self::Close,
            0x2303 => Self::Select,
            0x2304 => Self::Ok,
            0x2305 => Self::Cancel,
            0x2306 => Self::Clear,
            _ if number & 0xffff == 0x2307 => Self::Load(u8::try_from(number >> 16).ok()?),
            _ => return None,
        })
    }

    pub(crate) fn number(self) -> u32 {
        match self {
            Self::Open => 0x2301,
            Self::Close => 0x2302,
            Self::Select => 0x2303,
            Self::Ok => 0x2304,
            Self::Cancel => 0x2305,
            Self::Clear => 0x2306,
            Self::Load(slot) => 0x2307 | u32::from(slot) << 16,
        }
    }
}

/// `gWorld.PauseGame()` in the screens' call traces (`ui_host/screen_replay.rs`).
#[cfg(test)]
pub const EE_SCREENS_GAME_PDCS_PAUSE: u32 = 0x2c0;
/// The loaded civilization requested for the current player, in the screens' call traces.
#[cfg(test)]
pub const EE_SCREENS_GAME_PDCS_REQUEST: u32 = 0x2c8;
/// The game's text op that loads a civilization file for the form (`ui_host/game_texts.rs`).
#[cfg(test)]
pub const EE_SCREENS_TEXT_PDCS_LOAD: u32 = 0x86;

const PDCS_IDS_FILE_COULDNT_BE_OPENED: u32 = 7152;
const PDCS_IDS_PLEASE_WAIT: u32 = 31842;
const PDCS_IDS_PLEASE_SELECT_CIVILIZATION_FROM_LIST: u32 = 31846;

/// What the player does to the form that runs one of its events.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChoiceInput {
    CancelReleased,
    OkReleased,
    Enter,
    KeypadEnter,
    CivilizationDoubleClicked,
    CivilizationSelected,
    CivilizationPressed,
}

/// The form's two lists.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChoiceList {
    Civilizations,
    /// The selected civilization's upgrades.
    Statistics,
}

/// How a list is set up: its lines sorted, whether its lines are the statistics' (no points, every line selectable),
/// and its selection's colour. Neither list selects a line by itself.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ListStyle {
    pub sorted: bool,
    pub statistics: bool,
    /// Red, green, blue.
    pub selection: [f32; 3],
}

/// The civilization choice's state: the posted loads and the form's controls.
#[derive(Debug, Default)]
pub struct CivChoice {
    pub loads: PostedLoads,
    pub form: CivChoiceForm,
}

/// The form's controls' state (they held it while the form was the toolkit's).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CivChoiceForm {
    /// Control 3: the civilizations (tabbing on: its table row's start-checked flag).
    pub civs: CivListBox,
    /// Control 4: the selected civilization's upgrades.
    pub stats: CivListBox,
    /// Control 5: its text and whether it is shown (hidden at first).
    pub label: Vec<u8>,
    pub label_shown: bool,
}

impl Default for CivChoiceForm {
    fn default() -> Self {
        CivChoiceForm {
            civs: CivListBox::new(true),
            stats: CivListBox::new(false),
            label: Vec::new(),
            label_shown: false,
        }
    }
}

/// The posted loads' files by slot (the original's `EEUIEPDCSLoadCiv::mFile`, which the event carried).
#[derive(Debug, Default)]
pub struct PostedLoads {
    files: BTreeMap<u8, Vec<u8>>,
    last: u8,
}

impl PostedLoads {
    /// The event that loads `file`.
    fn post(&mut self, file: Vec<u8>) -> CivChoiceEvent {
        self.last = self.last % 255 + 1;
        self.files.insert(self.last, file);
        CivChoiceEvent::Load(self.last)
    }
}

/// The calls of the civilization choice form.
pub trait CivChoiceHost {
    /// The event `event` run on `input`.
    fn bind(&mut self, input: ChoiceInput, event: CivChoiceEvent);
    fn set_style(&mut self, list: ChoiceList, style: ListStyle);
    /// `gCivilizationManager.FillCivilizationList` on the civilization list.
    fn fill_civilizations(&mut self);
    /// The form's tab stop on the civilization list.
    fn focus_civilizations(&mut self);
    /// `GetHasSelection` of the civilization list (even without lines).
    fn has_selection(&mut self) -> bool;
    /// The civilization list's selected line's index (`GetCurrentSelection`).
    fn selected_index(&mut self) -> Option<u32>;
    /// The civilization list's selected line.
    fn selected_line(&mut self) -> Option<Vec<u8>>;
    /// The civilization list's `ResetSelection`.
    fn reset_selection(&mut self);

    fn clear_statistics(&mut self);
    /// A civilization's upgrades in the statistics list (`SetCivilizationUpgrades`).
    fn show_upgrades(&mut self, upgrades: &[u32], sim_world: &ee_sim::World);
    fn set_label(&mut self, text: &[u8]);
    fn show_label(&mut self, shown: bool);

    /// How many civilizations there are (`gCivilizationManager.GetCivilizations`), then the name and the file of one.
    fn civilization_count(&mut self) -> u32;
    fn civilization_name(&mut self, index: u32) -> Option<Vec<u8>>;
    fn civilization_file(&mut self, index: u32) -> Option<Vec<u8>>;
    /// A civilization file loaded from the civilizations' directory; the loader's error.
    fn load(&mut self, file: &[u8], sim_world: &mut ee_sim::World) -> Result<Civilization, u32>;
    /// A civilization requested for the current player (`EEMCivUpgradesRequested`: to the server in a multiplayer
    /// session, else executed at once).
    fn request(&mut self, civilization: &Civilization, sim_world: &mut ee_sim::World);

    fn string(&mut self, id: u32) -> Vec<u8>;
    fn message(&mut self, text: &[u8], sim_world: &mut ee_sim::World);
    fn post(&mut self, event: CivChoiceEvent, sim_world: &mut ee_sim::World);
    /// `gWorld.PauseGame()`.
    fn pause(&mut self, sim_world: &mut ee_sim::World);
    /// `gUserInterface->CloseForm(NULL)`: closed when the UI thread gets to it.
    fn close_screen(&mut self);
    /// `gUIManager->Pop()`: closed at once.
    fn pop(&mut self, sim_world: &mut ee_sim::World);
}

/// `UWideString::Tokenize` on "/": the runs between separators (no empty token).
fn tokens(line: &[u8]) -> Vec<&[u8]> {
    line.split(|&c| c == b'/').filter(|t| !t.is_empty()).collect()
}

/// `GetSelectedCivilizationFile`: the file of the civilization whose name is the selected line's second token (the
/// first such civilization); `None` without a selection, with fewer than three tokens or an empty file.
fn selected_file<H: CivChoiceHost>(h: &mut H) -> Option<Vec<u8>> {
    let line = h.selected_line()?;
    let tokens = tokens(&line);
    if tokens.len() <= 2 {
        return None;
    }
    let name = tokens[1];
    let index = (0..h.civilization_count()).find(|&i| h.civilization_name(i).unwrap_or_default() == name)?;
    h.civilization_file(index).filter(|file| !file.is_empty())
}

/// `EEUIEPDCSFormOpen`: Cancel, Ok (its button, Enter, the keypad's Enter, the list's double click), the selection
/// and the clearing hooked up, both lists styled, the civilizations listed, the tab stop on the list, the selection's
/// statistics shown (the selection event run on the list), the game paused.
fn open<H: CivChoiceHost>(h: &mut H, state: &mut PostedLoads, sim_world: &mut ee_sim::World) {
    for (input, event) in [
        (ChoiceInput::CancelReleased, CivChoiceEvent::Cancel),
        (ChoiceInput::OkReleased, CivChoiceEvent::Ok),
        (ChoiceInput::Enter, CivChoiceEvent::Ok),
        (ChoiceInput::KeypadEnter, CivChoiceEvent::Ok),
        (ChoiceInput::CivilizationDoubleClicked, CivChoiceEvent::Ok),
        (ChoiceInput::CivilizationSelected, CivChoiceEvent::Select),
        (ChoiceInput::CivilizationPressed, CivChoiceEvent::Clear),
    ] {
        h.bind(input, event);
    }
    h.set_style(ChoiceList::Civilizations, ListStyle { sorted: false, statistics: false, selection: [0.0, 0.0, 0.39] });
    h.set_style(ChoiceList::Statistics, ListStyle { sorted: true, statistics: true, selection: [0.18, 0.18, 0.28] });
    h.fill_civilizations();
    h.focus_civilizations();
    if h.has_selection() {
        select(h, state, sim_world);
    }
    h.pause(sim_world);
}

/// `EEUIEPDCSSelectCiv`: the statistics cleared; for a selected civilization with a file, "Please wait" shown and its
/// load posted.
fn select<H: CivChoiceHost>(h: &mut H, state: &mut PostedLoads, sim_world: &mut ee_sim::World) {
    h.clear_statistics();
    let Some(file) = selected_file(h) else { return };
    let event = state.post(file);
    let wait = h.string(PDCS_IDS_PLEASE_WAIT);
    h.set_label(&wait);
    h.show_label(true);
    h.post(event, sim_world);
}

/// `EEUIEPDCSLoadCiv`: the posted civilization's file loaded: its upgrades in the statistics and the label hidden, or
/// the list's selection reset and the error shown.
fn load<H: CivChoiceHost>(h: &mut H, file: &[u8], sim_world: &mut ee_sim::World) {
    if let Ok(civilization) = h.load(file, sim_world) {
        h.show_upgrades(&civilization.upgrades, sim_world);
        h.show_label(false);
    } else {
        h.reset_selection();
        let error = h.string(PDCS_IDS_FILE_COULDNT_BE_OPENED);
        h.set_label(&error);
    }
}

/// `EEUIEPDCSOk`: the selected civilization requested for the current player and the form closed, or why not shown.
fn ok<H: CivChoiceHost>(h: &mut H, sim_world: &mut ee_sim::World) {
    let message = match selected_file(h) {
        Some(file) => {
            if let Ok(civilization) = h.load(&file, sim_world) {
                h.request(&civilization, sim_world);
                h.close_screen();
                return;
            }
            PDCS_IDS_FILE_COULDNT_BE_OPENED
        }
        None => PDCS_IDS_PLEASE_SELECT_CIVILIZATION_FROM_LIST,
    };
    let text = h.string(message);
    h.message(&text, sim_world);
}

/// Runs one of the form's events.
pub fn dispatch<H: CivChoiceHost>(
    h: &mut H,
    state: &mut PostedLoads,
    event: CivChoiceEvent,
    sim_world: &mut ee_sim::World,
) {
    match event {
        CivChoiceEvent::Open => open(h, state, sim_world),
        CivChoiceEvent::Close => {}
        CivChoiceEvent::Select => select(h, state, sim_world),
        CivChoiceEvent::Ok => ok(h, sim_world),
        CivChoiceEvent::Cancel => h.pop(sim_world),
        CivChoiceEvent::Clear => {
            // no selection, or the first line
            if h.selected_index().is_none_or(|line| line == 0) {
                h.clear_statistics();
            }
        }
        CivChoiceEvent::Load(slot) => {
            let file = state.files.remove(&slot).unwrap_or_default();
            load(h, &file, sim_world);
        }
    }
}

/// The game's side of the model-backed form: the civilization lists' lookups and strings ([`CivCatalog`]) and
/// the premade civilizations.
pub trait CivChoiceGame: CivCatalog {
    /// The eras' name ids and each premade civilization's era and name ids (the civilization manager's tables).
    fn civilizations(&mut self) -> (Vec<i32>, Vec<(i32, i32)>);
}

/// The game's calls the form makes.
pub trait ChoiceCalls<C: CivChoiceGame> {
    /// A string of the language (`None` when missing).
    fn string(&mut self, id: u32) -> Option<Vec<u8>>;
    /// The premade civilizations' count, then civilization `i`'s name and file.
    fn civilizations(&mut self, catalog: &C) -> u32;
    fn civilization_name(&mut self, catalog: &C, i: u32) -> Option<Vec<u8>>;
    fn civilization_file(&mut self, catalog: &C, i: u32) -> Option<Vec<u8>>;
    /// A civilization file loaded for the form; the loader's error.
    fn load(&mut self, file: &[u8], sim_world: &mut ee_sim::World) -> Result<Civilization, u32>;
    /// A civilization requested for the current player.
    fn request(&mut self, civilization: &Civilization, sim_world: &mut ee_sim::World);
    /// `gWorld.PauseGame()`.
    fn pause(&mut self, sim_world: &mut ee_sim::World);
    /// The screen event `event` posted.
    fn post(&mut self, event: CivChoiceEvent, sim_world: &mut ee_sim::World);
    /// `CloseForm(NULL)` and the manager's `Pop`.
    fn close(&mut self);
    fn pop(&mut self, sim_world: &mut ee_sim::World);
    /// A message shown.
    fn message(&mut self, text: &[u8], sim_world: &mut ee_sim::World);
}

/// The model-backed form's host: its controls are `form`'s, the game's calls are made on `game` and the lists'
/// lookups on `cb`.
pub struct FormHost<'a, G: ChoiceCalls<C>, C: CivChoiceGame> {
    pub game: &'a mut G,
    pub cb: &'a mut C,
    pub form: &'a mut CivChoiceForm,
}

impl<G: ChoiceCalls<C>, C: CivChoiceGame> CivChoiceHost for FormHost<'_, G, C> {
    // the screen's own widgets and keys send the form's events, and it opens on its list
    fn bind(&mut self, _: ChoiceInput, _: CivChoiceEvent) {}
    fn focus_civilizations(&mut self) {}

    // (the selection's colour is the screen's constant)
    fn set_style(&mut self, list: ChoiceList, style: ListStyle) {
        let list = match list {
            ChoiceList::Civilizations => &mut self.form.civs,
            ChoiceList::Statistics => &mut self.form.stats,
        };
        list.auto_select = false;
        if style.statistics {
            list.show_points = false;
            list.upgrades_only = false;
        }
        list.sort = style.sorted;
    }
    /// The list filled, then its line 0 selected as the list takes tabs.
    fn fill_civilizations(&mut self) {
        let (eras, civilizations) = self.cb.civilizations();
        let civs = &mut self.form.civs;
        crate::civilization::civ_manager_calls::fill_civilization_list_of(self.cb, civs, &eras, &civilizations);
        if civs.tabable {
            civ_list::change_selection(civs, 0, false);
        }
    }
    fn has_selection(&mut self) -> bool {
        self.form.civs.has_selection
    }
    fn selected_index(&mut self) -> Option<u32> {
        self.form.civs.current()
    }
    fn selected_line(&mut self) -> Option<Vec<u8>> {
        self.form.civs.current_line()
    }
    fn reset_selection(&mut self) {
        // (the class's ChangeSelectionIndex, which passes over a header)
        civ_list::change_selection(&mut self.form.civs, 0, false);
    }

    fn clear_statistics(&mut self) {
        self.form.stats.delete_all();
    }
    fn show_upgrades(&mut self, upgrades: &[u32], sim_world: &ee_sim::World) {
        civ_list::set_civilization_upgrades(self.cb, &mut self.form.stats, upgrades, sim_world);
    }
    fn set_label(&mut self, text: &[u8]) {
        self.form.label = text.to_vec();
    }
    fn show_label(&mut self, shown: bool) {
        self.form.label_shown = shown;
    }

    fn civilization_count(&mut self) -> u32 {
        self.game.civilizations(self.cb)
    }
    fn civilization_name(&mut self, index: u32) -> Option<Vec<u8>> {
        self.game.civilization_name(self.cb, index)
    }
    fn civilization_file(&mut self, index: u32) -> Option<Vec<u8>> {
        self.game.civilization_file(self.cb, index)
    }
    fn load(&mut self, file: &[u8], sim_world: &mut ee_sim::World) -> Result<Civilization, u32> {
        self.game.load(file, sim_world)
    }
    fn request(&mut self, civilization: &Civilization, sim_world: &mut ee_sim::World) {
        self.game.request(civilization, sim_world);
    }

    fn string(&mut self, id: u32) -> Vec<u8> {
        self.game.string(id).unwrap_or_default()
    }
    fn message(&mut self, text: &[u8], sim_world: &mut ee_sim::World) {
        self.game.message(text, sim_world);
    }
    fn post(&mut self, event: CivChoiceEvent, sim_world: &mut ee_sim::World) {
        self.game.post(event, sim_world);
    }
    fn pause(&mut self, sim_world: &mut ee_sim::World) {
        self.game.pause(sim_world);
    }
    fn close_screen(&mut self) {
        self.game.close();
    }
    fn pop(&mut self, sim_world: &mut ee_sim::World) {
        self.game.pop(sim_world);
    }
}

/// A click on the civilization list's line `line` (the list's `ButtonDown`): the line selected (the class's
/// `ChangeSelectionIndex`, firing), then the list's button-down trigger. -> the events to run, in order.
pub fn click_line(form: &mut CivChoiceForm, line: u32) -> Vec<CivChoiceEvent> {
    let mut events = Vec::new();
    if (line as usize) < form.civs.lines.len() {
        civ_list::change_selection(&mut form.civs, line, true);
        if form.civs.take_fired() {
            events.push(CivChoiceEvent::Select);
        }
    }
    events.push(CivChoiceEvent::Clear);
    events
}

#[cfg(test)]
mod golden;

#[cfg(test)]
#[path = "civ_choice/model_tests.rs"]
mod model_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn events_and_tokens() {
        assert_eq!(CivChoiceEvent::from_number(0x2301), Some(CivChoiceEvent::Open));
        assert_eq!(CivChoiceEvent::from_number(0x2306), Some(CivChoiceEvent::Clear));
        assert_eq!(CivChoiceEvent::from_number(0x0007_2307), Some(CivChoiceEvent::Load(7)));
        assert_eq!(CivChoiceEvent::Load(7).number(), 0x0007_2307);
        for number in [0x2300, 0x2308, 0x0001_2301, 0x0f00_2307] {
            assert_eq!(CivChoiceEvent::from_number(number), None);
        }
        assert_eq!(tokens(b"//a/b//c/"), [&b"a"[..], b"b", b"c"]);
        let mut s = PostedLoads { last: 254, ..PostedLoads::default() };
        assert_eq!(s.post(b"x".to_vec()), CivChoiceEvent::Load(255));
        assert_eq!(s.post(b"y".to_vec()), CivChoiceEvent::Load(1));
    }
}

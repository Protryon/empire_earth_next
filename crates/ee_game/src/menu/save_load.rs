//! In-game save and load forms, single-player saves and scenario selection.
//! Once a pending save is handed off, subsequent presses are ignored until
//! the save form activates again. Save completion can arrive synchronously.

use crate::iced_ui::ScreenId;
use ee_base::string_ids;
use std::cell::RefCell;

use ee_sim::World;

// ---- the events

/// An event of the load and save screens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaveLoadEvent {
    /// The save form activated: a save may be handed on again.
    Activate,
    /// A save was handed on (the overwrite question's yes and the direct path).
    Saved,
    /// The save form's Save: its button, Enter in the name box, a double click in the list.
    Save(FileKind),
    /// The save screen's opening, posted by the in-game options and the editor.
    OpenSave(FileKind),
    /// The save list's focused file into the name box.
    ShowSelected,
    CancelSave,
    /// Delete on the save or the load form: the question, the selected file deleted on yes.
    Delete,
    /// The load form's Load: its button, a double click.
    Load(FileKind),
    /// The load screen's opening.
    OpenLoad(FileKind),
    CancelLoad,
    /// Of the single player load screen.
    SavedGames(PickerEvent),
    /// Of the scenario load screen, whose Load goes on to the scenario intro.
    Scenarios(PickerEvent),
}

/// An event of a screen that loads a file before a game.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PickerEvent {
    /// The screen opened: posts `Fill`.
    Open,
    Fill,
    Load,
    Cancel,
    Delete,
}

const NUMBERS: [(u32, SaveLoadEvent); 24] = [
    (0x0301, SaveLoadEvent::Activate),
    (0x0302, SaveLoadEvent::Save(FileKind::SavedGame)),
    (0x0303, SaveLoadEvent::Save(FileKind::Scenario)),
    (0x0304, SaveLoadEvent::OpenSave(FileKind::SavedGame)),
    (0x0305, SaveLoadEvent::OpenSave(FileKind::Scenario)),
    (0x0306, SaveLoadEvent::ShowSelected),
    (0x0307, SaveLoadEvent::CancelSave),
    (0x0308, SaveLoadEvent::Delete),
    (0x0309, SaveLoadEvent::Saved),
    (0x0401, SaveLoadEvent::Load(FileKind::SavedGame)),
    (0x0402, SaveLoadEvent::Load(FileKind::Scenario)),
    (0x0403, SaveLoadEvent::OpenLoad(FileKind::SavedGame)),
    (0x0404, SaveLoadEvent::OpenLoad(FileKind::Scenario)),
    (0x0d01, SaveLoadEvent::SavedGames(PickerEvent::Open)),
    (0x0d02, SaveLoadEvent::SavedGames(PickerEvent::Fill)),
    (0x0d03, SaveLoadEvent::SavedGames(PickerEvent::Load)),
    (0x0d04, SaveLoadEvent::SavedGames(PickerEvent::Cancel)),
    (0x0d05, SaveLoadEvent::SavedGames(PickerEvent::Delete)),
    (0x1401, SaveLoadEvent::Scenarios(PickerEvent::Open)),
    (0x1402, SaveLoadEvent::Scenarios(PickerEvent::Fill)),
    (0x1403, SaveLoadEvent::Scenarios(PickerEvent::Load)),
    (0x1404, SaveLoadEvent::Scenarios(PickerEvent::Cancel)),
    (0x1405, SaveLoadEvent::Scenarios(PickerEvent::Delete)),
    (0x0001_0001, SaveLoadEvent::CancelLoad),
];

impl SaveLoadEvent {
    pub(crate) fn from_number(number: u32) -> Option<Self> {
        NUMBERS.iter().find(|&&(n, _)| n == number).map(|&(_, event)| event)
    }

    /// Its number, for the recorded cases.
    #[cfg(test)]
    pub(crate) fn number(self) -> u32 {
        NUMBERS.iter().find(|&&(_, event)| event == self).expect("every event has its number").0
    }
}

// ---- the numbers of the screens' shared view, of the lobby's host and of the replays

#[cfg(test)]
pub const EE_SCREENS_OP_CURRENT_FORM_IS: u32 = 0x171; // (form) -> the manager's current form is it
#[cfg(test)]
pub const EE_SCREENS_OP_POST_EVENT: u32 = 0x172; // (code) gUserInterface->PostEvent(the code's event, NULL)
#[cfg(test)]
pub const EE_SCREENS_OP_FORM_LIST_SELECTED: u32 = 0x173; // (form + 1 or 0: the event's, control) -> the selection, MAX: none
#[cfg(test)]
pub const EE_SCREENS_GAME_MULTIPLAYER_SESSION: u32 = 0x175; // -> gCommunications->GetIsMultiplayerSession()
#[cfg(test)]
pub const EE_SCREENS_GAME_IN_EDITOR: u32 = 0x177; // -> the manager's in_scenario_editor
#[cfg(test)]
pub const EE_SCREENS_GAME_PAUSE_SERVER: u32 = 0x178; // the local server, when running: PauseGame, the pause posted
#[cfg(test)]
pub const EE_SCREENS_GAME_CTS_PROCESSED: u32 = 0x179; // -> gCommunications->GetNumberOfCTsProcessedInPhysics()
#[cfg(test)]
pub const EE_SCREENS_GAME_OPEN_SAVED_MAIN_FORM: u32 = 0x17d; // OpenForm(gSavedMainGameForm)
/// Texts.
#[cfg(test)]
pub const EE_SCREENS_TEXT_SAVED_EXTENSION: u32 = 0x40; // gSavedGameExtension
#[cfg(test)]
pub const EE_SCREENS_TEXT_SCENARIO_EXTENSION: u32 = 0x41; // gScenarioExtension
#[cfg(test)]
pub const EE_SCREENS_TEXT_LOAD_SAVED_NAME: u32 = 0x42; // gLoadSavedGameName; put: the settings' SetLoadSavedGameName
#[cfg(test)]
pub const EE_SCREENS_TEXT_LOAD_SCENARIO_NAME: u32 = 0x43; // gLoadScenarioName; put: SetLoadScenarioName
#[cfg(test)]
pub const EE_SCREENS_TEXT_FILE_LIST: u32 = 0x44; // put (form << 16 | control, extension\0directory\0name): the fill

/// The file list of a screen, by its control's number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FileList {
    /// The scenario load form's.
    Scenarios = 3,
    /// The save, load and single player load forms'.
    Files = 4,
}

/// The save form's name edit box.
pub(super) const NAME_BOX: u32 = 5;

crate::menu::menu_event::screen_events! {
    /// The events of the forms' controls, by their `dbuicontrolevents` numbers.
    enum ControlEvent {
        LoadDelete = 11,
        SaveDelete = 12,
        LoadGame = 13,
        SaveGame = 14,
        CancelLoad = 15,
        CancelSave = 16,
        LoadByDoubleClick = 17,
        SaveByEnter = 18,
        SaveByDoubleClick = 19,
        SaveFocusedFile = 20,
        /// Of the single player load form.
        SavedGamesLoad = 41,
        SavedGamesLoadByDoubleClick = 42,
        SavedGamesCancel = 43,
        SavedGamesDelete = 44,
        /// Of the scenario load form.
        ScenariosLoad = 101,
        ScenariosLoadByDoubleClick = 102,
        ScenariosCancel = 103,
        ScenariosDelete = 104,
    }
}

/// The screens' state: a save was handed on (`sSaved`).
#[derive(Default)]
pub struct SaveLoad {
    pub saved: bool,
}

/// What a screen saves or loads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileKind {
    SavedGame,
    Scenario,
}

impl FileKind {
    /// Scenarios in the editor, else saved games.
    pub(crate) fn of(scenario: bool) -> Self {
        if scenario {
            Self::Scenario
        } else {
            Self::SavedGame
        }
    }

    /// The files' directory below the startup one.
    fn directory(self) -> &'static [u8] {
        match self {
            Self::SavedGame => b"data\\Saved Games\\",
            Self::Scenario => b"data\\Scenarios\\",
        }
    }

    /// The files' directory below the data one, where a load looks.
    fn load_directory(self) -> &'static [u8] {
        match self {
            Self::SavedGame => b"Saved Games\\",
            Self::Scenario => b"Scenarios\\",
        }
    }
}

/// What the load and save screens ask of the toolkit and the game. Texts are the game's UTF-8 bytes. A list or a box
/// is named by its form and its control.
pub(crate) trait SaveLoadHost {
    /// A save not yet submitted.
    type Save;
    // ---- the screens

    fn open_screen(&mut self, screen: ScreenId, world: &mut World);
    fn close_screen(&mut self);
    fn push(&mut self, screen: ScreenId, world: &mut World);
    /// The form in the current one's place.
    fn swap(&mut self, screen: ScreenId, world: &mut World);
    fn pop(&mut self, world: &mut World);
    fn current_form_is(&mut self, screen: ScreenId) -> bool;
    fn open_saved_main_form(&mut self, world: &mut World);
    /// The form the in-game load was made for: the scenario editor's before the game screen, else the main game form.
    fn cancel_load(&mut self, world: &World);
    fn post_event(&mut self, event: SaveLoadEvent, world: &mut World);
    fn string(&mut self, id: u32, world: &mut World) -> Vec<u8>;
    fn message(&mut self, text: &[u8]);

    // ---- the controls

    /// The name typed in the save form.
    fn typed(&mut self) -> Vec<u8>;
    fn show_name(&mut self, name: &[u8]);
    /// The selected line of a list, of the event's form without `screen`.
    fn selected(&mut self, screen: Option<ScreenId>, list: FileList) -> Option<Vec<u8>>;
    /// The files of `directory` with `extension` into a list, the file `name` selected when it is there.
    fn fill(&mut self, screen: ScreenId, list: FileList, directory: &[u8], extension: &[u8], name: &[u8]);
    /// The question before the selected file of a list of the event's form is deleted.
    fn ask_delete(&mut self, list: FileList, text: &[u8]);

    // ---- the game

    fn free_camera(&mut self, world: &World) -> bool;
    fn is_multiplayer(&mut self, world: &World) -> bool;
    fn is_server(&mut self, world: &World) -> bool;
    fn screen_active(&mut self, world: &World) -> bool;
    fn in_editor(&mut self) -> bool;
    /// A main game form is kept while the scenario editor's screens show.
    fn has_saved_main_form(&mut self, world: &World) -> bool;
    /// The communication ticks the physics has run.
    fn ticks_processed(&mut self, world: &World) -> u32;
    fn pause_server(&mut self);

    // ---- the files

    fn extension(&mut self, kind: FileKind, world: &mut World) -> Vec<u8>;
    /// The last loaded name.
    fn last_name(&mut self, kind: FileKind, world: &mut World) -> Vec<u8>;
    fn set_last_name(&mut self, kind: FileKind, name: &[u8]);
    /// Whether the file opens in the directory below the startup one.
    fn file_exists(&mut self, file: &[u8], directory: &[u8]) -> bool;
    /// The file's load posted: whether it was found.
    fn post_load(&mut self, file: &[u8], directory: &[u8]) -> bool;
    /// The saved game loaded in a new local server, or the reason why not shown.
    fn load_saved_game(&mut self, file: &[u8], directory: &[u8], world: &mut World);
    /// The scenario's header into the scenario intro: whether it loaded.
    fn load_intro(&mut self, file: &[u8], directory: &[u8], world: &mut World) -> bool;
    /// The save as a message to every player.
    fn save_request(&mut self, file: &[u8]) -> Self::Save;
    /// The save as an action.
    fn save_action(&mut self, file: &[u8], directory: &[u8]) -> Self::Save;
    /// Ask before `save` writes over a file; yes submits it.
    fn ask_overwrite(&mut self, save: Self::Save, text: &[u8], world: &mut World);
    /// The save sent or posted, then the save screen told.
    fn submit_save(&mut self, save: Self::Save, world: &mut World);
}

impl SaveLoadEvent {
    /// The save and in-game load forms' event for a control event id. Made when the form is created: the screen and
    /// the editor then decide between the saved games and the scenarios.
    pub(crate) fn of_control(id: u32, screen_active: bool, in_editor: bool) -> Option<Self> {
        Some(match ControlEvent::from_number(id)? {
            ControlEvent::LoadDelete | ControlEvent::SaveDelete => Self::Delete,
            ControlEvent::LoadGame | ControlEvent::LoadByDoubleClick => {
                Self::Load(FileKind::of(in_editor && !screen_active))
            }
            ControlEvent::CancelLoad => Self::CancelLoad,
            ControlEvent::SaveGame | ControlEvent::SaveByEnter | ControlEvent::SaveByDoubleClick => {
                Self::Save(FileKind::of(in_editor))
            }
            ControlEvent::CancelSave => Self::CancelSave,
            ControlEvent::SaveFocusedFile => Self::ShowSelected,
            _ => return None,
        })
    }

    /// The single player load form's event for a control event id.
    pub(crate) fn of_saved_games_control(id: u32) -> Option<Self> {
        Some(Self::SavedGames(match ControlEvent::from_number(id)? {
            ControlEvent::SavedGamesLoad | ControlEvent::SavedGamesLoadByDoubleClick => PickerEvent::Load,
            ControlEvent::SavedGamesCancel => PickerEvent::Cancel,
            ControlEvent::SavedGamesDelete => PickerEvent::Delete,
            _ => return None,
        }))
    }

    /// The scenario load form's event for a control event id.
    pub(crate) fn of_scenarios_control(id: u32) -> Option<Self> {
        Some(Self::Scenarios(match ControlEvent::from_number(id)? {
            ControlEvent::ScenariosLoad | ControlEvent::ScenariosLoadByDoubleClick => PickerEvent::Load,
            ControlEvent::ScenariosCancel => PickerEvent::Cancel,
            ControlEvent::ScenariosDelete => PickerEvent::Delete,
            _ => return None,
        }))
    }
}

/// The last loaded name a list preselects: the scenario's in the editor, else the saved game's.
fn last_name(host: &mut impl SaveLoadHost, world: &mut World) -> Vec<u8> {
    let kind = FileKind::of(host.in_editor());
    host.last_name(kind, world)
}

/// A file list filled with the files of `kind`, `name` selected when listed.
fn fill(
    host: &mut impl SaveLoadHost,
    screen: ScreenId,
    list: FileList,
    kind: FileKind,
    name: &[u8],
    world: &mut World,
) {
    let extension = host.extension(kind, world);
    host.fill(screen, list, kind.directory(), &extension, name);
}

fn delete(host: &mut impl SaveLoadHost, list: FileList, world: &mut World) {
    let text = host.string(string_ids::IDS_DELETE_SELECTED_FILE, world);
    host.ask_delete(list, &text);
}

fn message(host: &mut impl SaveLoadHost, id: u32, world: &mut World) {
    let text = host.string(id, world);
    host.message(&text);
}

/// Submit `save`, or ask first when it writes over a file.
fn hand_on<H: SaveLoadHost>(host: &mut H, save: H::Save, overwrites: bool, world: &mut World) {
    if overwrites {
        let text = host.string(string_ids::IDS_FILE_ALREADY_EXISTS, world);
        host.ask_overwrite(save, &text, world);
    } else {
        host.submit_save(save, world);
    }
}

/// Save under the typed name: in a running game the host's save message (asking before an overwrite), in the
/// editor (or before the game screen) a save action; a name is required; ignored after a save was handed on.
fn save(host: &mut impl SaveLoadHost, state: &RefCell<SaveLoad>, kind: FileKind, world: &mut World) {
    if state.borrow().saved {
        return;
    }
    // (a saved game's message names the file alone)
    let directory = if kind == FileKind::Scenario { kind.directory() } else { b"" };
    let name = host.typed();
    if name.is_empty() {
        message(host, string_ids::IDS_YOU_MUST_ENTER_FILE_NAME_BEFORE, world);
        return;
    }
    let file = [name.as_slice(), &host.extension(kind, world)].concat();
    if !host.in_editor() && host.screen_active(world) {
        host.set_last_name(FileKind::SavedGame, &name);
        if host.is_server(world) && host.ticks_processed(world) > 0 {
            let save = host.save_request(&[directory, &file].concat());
            let overwrites = host.file_exists(&file, FileKind::SavedGame.directory());
            hand_on(host, save, overwrites, world);
        }
    } else {
        host.set_last_name(FileKind::Scenario, &name);
        let save = host.save_action(&file, directory);
        let overwrites = host.file_exists(&file, directory);
        hand_on(host, save, overwrites, world);
    }
}

/// The selected file of a list of the event's form, with its kind's extension: its name, then the file.
fn selected_file(
    host: &mut impl SaveLoadHost,
    list: FileList,
    kind: FileKind,
    world: &mut World,
) -> Option<(Vec<u8>, Vec<u8>)> {
    let name = host.selected(None, list)?;
    let file = [name.as_slice(), &host.extension(kind, world)].concat();
    Some((name, file))
}

/// The in-game options are the current form, which a load or save screen takes the place of.
fn over_options(host: &mut impl SaveLoadHost, world: &World) -> bool {
    !host.free_camera(world) && host.current_form_is(ScreenId::PauseMenu)
}

/// One of the screens' events. No lock is held across a host call.
pub(crate) fn dispatch(
    host: &mut impl SaveLoadHost,
    state: &RefCell<SaveLoad>,
    event: SaveLoadEvent,
    world: &mut World,
) {
    match event {
        SaveLoadEvent::Activate => state.borrow_mut().saved = false,
        SaveLoadEvent::Saved => state.borrow_mut().saved = true,
        SaveLoadEvent::Delete | SaveLoadEvent::SavedGames(PickerEvent::Delete) => delete(host, FileList::Files, world),
        SaveLoadEvent::Scenarios(PickerEvent::Delete) => delete(host, FileList::Scenarios, world),
        SaveLoadEvent::Load(kind) => {
            // the selected file posted for loading, its name the last loaded one
            let Some((name, file)) = selected_file(host, FileList::Files, kind, world) else { return };
            if host.post_load(&file, kind.load_directory()) {
                let last = FileKind::of(!host.screen_active(world) && host.in_editor());
                host.set_last_name(last, &name);
            }
        }
        SaveLoadEvent::Save(kind) => save(host, state, kind, world),
        SaveLoadEvent::OpenLoad(kind) => {
            // single player only: over the in-game options, the game paused
            if !host.is_multiplayer(world) {
                if over_options(host, world) {
                    host.pop(world);
                }
                host.swap(ScreenId::InGameLoad, world);
                host.pause_server();
                let name = last_name(host, world);
                fill(host, ScreenId::InGameLoad, FileList::Files, kind, &name, world);
            }
        }
        SaveLoadEvent::OpenSave(kind) => {
            if over_options(host, world) {
                host.swap(ScreenId::SaveGame, world);
            } else {
                host.push(ScreenId::SaveGame, world);
            }
            host.pause_server();
            let name = last_name(host, world);
            fill(host, ScreenId::SaveGame, FileList::Files, kind, &name, world);
            state.borrow_mut().saved = false;
        }
        SaveLoadEvent::ShowSelected => {
            if let Some(name) = host.selected(Some(ScreenId::SaveGame), FileList::Files) {
                host.show_name(&name);
            }
        }
        SaveLoadEvent::CancelSave => host.close_screen(),
        SaveLoadEvent::SavedGames(PickerEvent::Open) => {
            host.post_event(SaveLoadEvent::SavedGames(PickerEvent::Fill), world)
        }
        SaveLoadEvent::Scenarios(PickerEvent::Open) => {
            host.post_event(SaveLoadEvent::Scenarios(PickerEvent::Fill), world)
        }
        SaveLoadEvent::SavedGames(PickerEvent::Fill) => {
            let name = last_name(host, world);
            fill(host, ScreenId::LoadSave, FileList::Files, FileKind::SavedGame, &name, world);
        }
        SaveLoadEvent::Scenarios(PickerEvent::Fill) => {
            let name = host.last_name(FileKind::Scenario, world);
            fill(host, ScreenId::ScenarioPicker, FileList::Scenarios, FileKind::Scenario, &name, world);
        }
        SaveLoadEvent::SavedGames(PickerEvent::Load) => {
            // the selected saved game validated and loaded in a new local server (the host reports an invalid one)
            let kind = FileKind::SavedGame;
            let Some((_, file)) = selected_file(host, FileList::Files, kind, world) else { return };
            host.load_saved_game(&file, kind.load_directory(), world);
        }
        SaveLoadEvent::Scenarios(PickerEvent::Load) => {
            // the selected scenario's header into the scenario intro, which opens; an invalid file reported
            let kind = FileKind::Scenario;
            let Some((_, file)) = selected_file(host, FileList::Scenarios, kind, world) else { return };
            if host.load_intro(&file, kind.load_directory(), world) {
                host.open_screen(ScreenId::ScenarioIntro, world);
            } else {
                message(host, string_ids::IDS_SAVE_GAME_ISNT_VALID, world);
            }
        }
        SaveLoadEvent::Scenarios(PickerEvent::Cancel) => {
            if host.has_saved_main_form(world) {
                host.open_saved_main_form(world);
            } else {
                host.pop(world);
            }
        }
        SaveLoadEvent::SavedGames(PickerEvent::Cancel) => host.pop(world),
        SaveLoadEvent::CancelLoad => host.cancel_load(world),
    }
}

/// A folder's file `names` as a file list's lines: those whose last four bytes are `extension`, without them, sorted
/// case-folded (a stable sort: equal lines keep the folder's order).
pub(crate) fn lines_of(names: Vec<Vec<u8>>, extension: &[u8]) -> Vec<Vec<u8>> {
    let mut lines: Vec<Vec<u8>> = names
        .into_iter()
        .filter(|n| n.len() >= 4 && n[n.len() - 4..] == *extension)
        .map(|n| n[..n.len() - 4].to_vec())
        .collect();
    lines.sort_by(|l, r| crate::civilization::civ_list::compare_no_case(l, r));
    lines
}

#[cfg(test)]
mod golden;
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_lists_lines_are_its_folders_files_with_the_extension() {
        let names =
            ["b.ees", "A.ees", "c.txt", "ees", ".ees", "Zed.EES", "a.ees", "x.eesx"].map(|n| n.as_bytes().to_vec());
        // the last four bytes are the extension (exactly: not ".EES"), cut off; sorted case-folded, equal ones in the
        // folder's order
        let lines = lines_of(names.to_vec(), b".ees");
        assert_eq!(lines, [&b""[..], b"A", b"a", b"b"].map(<[u8]>::to_vec));
        assert!(lines_of(Vec::new(), b".ees").is_empty());
    }

    #[test]
    fn the_control_tables() {
        let of_control = SaveLoadEvent::of_control;
        assert_eq!(of_control(11, false, false), Some(SaveLoadEvent::Delete));
        assert_eq!(of_control(13, false, true), Some(SaveLoadEvent::Load(FileKind::Scenario)));
        assert_eq!(of_control(17, true, true), Some(SaveLoadEvent::Load(FileKind::SavedGame)));
        assert_eq!(of_control(19, true, true), Some(SaveLoadEvent::Save(FileKind::Scenario)));
        assert_eq!(of_control(18, true, false), Some(SaveLoadEvent::Save(FileKind::SavedGame)));
        assert_eq!(of_control(15, false, false), Some(SaveLoadEvent::CancelLoad));
        assert_eq!(of_control(21, false, false), None);
        let picked = SaveLoadEvent::of_saved_games_control;
        assert_eq!(picked(42), Some(SaveLoadEvent::SavedGames(PickerEvent::Load)));
        assert_eq!(picked(40), None);
        let picked = SaveLoadEvent::of_scenarios_control;
        assert_eq!(picked(104), Some(SaveLoadEvent::Scenarios(PickerEvent::Delete)));
        assert_eq!(picked(105), None);
    }

    #[test]
    fn every_event_has_its_own_number() {
        for (number, event) in NUMBERS {
            assert_eq!((event.number(), SaveLoadEvent::from_number(number)), (number, Some(event)));
        }
        for number in [0, 0x0300, 0x030a, 0x0405, 0x0d06, 0x1406] {
            assert_eq!(SaveLoadEvent::from_number(number), None);
        }
    }
}

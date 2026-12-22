//! In-game save and load forms, single-player saves and scenario selection.
//! Once a pending save is handed off, subsequent presses are ignored until
//! the save form activates again. Save completion can arrive synchronously.

use std::sync::Mutex;

use ee_sim::World;

// ---- the events (EEScreenEvent::mEvent)

/// The save form's activate event (clears the saved flag).
pub const EE_SCREENS_SL_ACTIVATE: u32 = 0x0301;
/// The save form's Save (its button, Enter in the name box, a double click in the list): a saved game (the saved
/// games' extension, no directory: the message names the file) or a scenario (the editor's: `data\Scenarios\`).
pub const EE_SCREENS_SL_SAVE_GAME: u32 = 0x0302;
pub const EE_SCREENS_SL_SAVE_SCENARIO: u32 = 0x0303;
/// The save screen's opening (`EEUIESLSaveScreen`, posted by the in-game options and the editor): the saved games of
/// `data\Saved Games\` or the scenarios of `data\Scenarios\`.
pub const EE_SCREENS_SL_SAVE_SCREEN_GAME: u32 = 0x0304;
pub const EE_SCREENS_SL_SAVE_SCREEN_SCENARIO: u32 = 0x0305;
/// The save list's focused file into the name box.
pub const EE_SCREENS_SL_DISPLAY_NEW_FILE: u32 = 0x0306;
/// The save form's Cancel.
pub const EE_SCREENS_SL_CANCEL_SAVE: u32 = 0x0307;
/// Delete on the save or load form (their list, control 4): the question, the selected file deleted on yes.
pub const EE_SCREENS_SL_DELETE: u32 = 0x0308;
/// The save handed on (the overwrite question's yes and the direct path: the host's callbacks).
pub const EE_SCREENS_SL_SAVED: u32 = 0x0309;
/// The load form's Load (its button, a double click): a saved game of `Saved Games\` or a scenario of `Scenarios\`.
pub const EE_SCREENS_SL_LOAD_GAME: u32 = 0x0401;
pub const EE_SCREENS_SL_LOAD_SCENARIO: u32 = 0x0402;
/// The load screen's opening (`EEUIESLLoadScreen`): saved games or scenarios as the save screen's.
pub const EE_SCREENS_SL_LOAD_SCREEN_GAME: u32 = 0x0403;
pub const EE_SCREENS_SL_LOAD_SCREEN_SCENARIO: u32 = 0x0404;
/// The single player load screen: its open event (posts the fill), the fill, Load, Cancel, Delete.
pub const EE_SCREENS_SPL_OPEN: u32 = 0x0d01;
pub const EE_SCREENS_SPL_LOAD_SCREEN: u32 = 0x0d02;
pub const EE_SCREENS_SPL_LOAD: u32 = 0x0d03;
pub const EE_SCREENS_SPL_CANCEL: u32 = 0x0d04;
pub const EE_SCREENS_SPL_DELETE: u32 = 0x0d05;
/// The scenario load screen: its open event, the fill, Load (into the scenario intro), Cancel, Delete.
pub const EE_SCREENS_SCL_OPEN: u32 = 0x1401;
pub const EE_SCREENS_SCL_LOAD_SCREEN: u32 = 0x1402;
pub const EE_SCREENS_SCL_LOAD: u32 = 0x1403;
pub const EE_SCREENS_SCL_CANCEL: u32 = 0x1404;
pub const EE_SCREENS_SCL_DELETE: u32 = 0x1405;

// ---- the numbers of the screens' shared view, of the lobby's host and of the replays

pub const EE_SCREENS_OP_CURRENT_FORM_IS: u32 = 0x171; // (form) -> the manager's current form is it
#[cfg(test)]
pub const EE_SCREENS_OP_POST_EVENT: u32 = 0x172; // (code) gUserInterface->PostEvent(the code's event, NULL)
pub const EE_SCREENS_OP_FORM_LIST_SELECTED: u32 = 0x173; // (form + 1 or 0: the event's, control) -> the selection, MAX: none
pub const EE_SCREENS_GAME_FREE_CAMERA: u32 = 0x174; // -> gFreeCamera
pub const EE_SCREENS_GAME_MULTIPLAYER_SESSION: u32 = 0x175; // -> gCommunications->GetIsMultiplayerSession()
pub const EE_SCREENS_GAME_SCREEN_ACTIVE: u32 = 0x176; // -> gGameScreenActive
pub const EE_SCREENS_GAME_IN_EDITOR: u32 = 0x177; // -> the manager's mInScenarioEditor
#[cfg(test)]
pub const EE_SCREENS_GAME_PAUSE_SERVER: u32 = 0x178; // the local server, when running: PauseGame, the pause posted
pub const EE_SCREENS_GAME_CTS_PROCESSED: u32 = 0x179; // -> gCommunications->GetNumberOfCTsProcessedInPhysics()
#[cfg(test)]
pub const EE_SCREENS_GAME_SAVE_SEND: u32 = 0x17a; // the pending save message to every player (then SL_SAVED)
#[cfg(test)]
pub const EE_SCREENS_GAME_SAVE_POST: u32 = 0x17b; // the pending save action posted (then SL_SAVED)
pub const EE_SCREENS_GAME_SAVED_MAIN_FORM: u32 = 0x17c; // -> gSavedMainGameForm is set
#[cfg(test)]
pub const EE_SCREENS_GAME_OPEN_SAVED_MAIN_FORM: u32 = 0x17d; // OpenForm(gSavedMainGameForm)
/// Texts.
pub const EE_SCREENS_TEXT_SAVED_EXTENSION: u32 = 0x40; // gSavedGameExtension
pub const EE_SCREENS_TEXT_SCENARIO_EXTENSION: u32 = 0x41; // gScenarioExtension
pub const EE_SCREENS_TEXT_LOAD_SAVED_NAME: u32 = 0x42; // gLoadSavedGameName; put: the settings' SetLoadSavedGameName
pub const EE_SCREENS_TEXT_LOAD_SCENARIO_NAME: u32 = 0x43; // gLoadScenarioName; put: SetLoadScenarioName
pub const EE_SCREENS_TEXT_FILE_LIST: u32 = 0x44; // put (form << 16 | control, extension\0directory\0name): the fill

// the forms, controls and strings (ee/EEUIManager.h, ee/EEStringIDs.h)
const SL_FORM_SAVE: u32 = 3;
const SL_FORM_LOAD: u32 = 4;
const SL_FORM_SP_LOAD: u32 = 13;
const SL_FORM_INTRO: u32 = 19;
const SL_FORM_SCENARIO_LOAD: u32 = 20;
const SL_FORM_GAME_OPTIONS: u32 = 28;
const SL_LIST: u32 = 4; // the save, load and single player load forms' file list
const SL_SCENARIO_LIST: u32 = 3; // the scenario load form's
const SL_NAME_BOX: u32 = 5; // the save form's name edit box
const SL_IDS_SAVE_GAME_ISNT_VALID: u32 = 7153;
const SL_IDS_DELETE_SELECTED_FILE: u32 = 10013;
const SL_IDS_YOU_MUST_ENTER_FILE_NAME: u32 = 10015;
const SL_IDS_FILE_ALREADY_EXISTS: u32 = 10051;

// the control events (ee/EEControlEventID.h)
const SL_EVENT_LOAD_DELETE: u32 = 11;
const SL_EVENT_SAVE_DELETE: u32 = 12;
const SL_EVENT_LOAD_GAME: u32 = 13;
const SL_EVENT_SAVE_GAME: u32 = 14;
const SL_EVENT_CANCEL_SAVE: u32 = 16;
const SL_EVENT_LOAD_BY_DOUBLE_CLICK: u32 = 17;
const SL_EVENT_SAVE_BY_ENTER: u32 = 18;
const SL_EVENT_SAVE_BY_DOUBLE_CLICK: u32 = 19;
const SL_EVENT_SAVE_FOCUSED_FILE: u32 = 20;
const SL_EVENT_SP_LOAD: u32 = 41;
const SL_EVENT_SP_LOAD_BY_DOUBLE_CLICK: u32 = 42;
const SL_EVENT_SP_CANCEL: u32 = 43;
const SL_EVENT_SP_DELETE: u32 = 44;
const SL_EVENT_SCENARIO_LOAD: u32 = 101;
const SL_EVENT_SCENARIO_LOAD_BY_DOUBLE_CLICK: u32 = 102;
const SL_EVENT_SCENARIO_CANCEL: u32 = 103;
const SL_EVENT_SCENARIO_DELETE: u32 = 104;

/// The screens' state: a save was handed on (`sSaved`).
#[derive(Default)]
pub struct SaveLoad {
    pub saved: bool,
}

/// What a screen saves or loads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FileKind {
    SavedGame,
    Scenario,
}

impl FileKind {
    fn of(scenario: bool) -> Self {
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
    // ---- the screens

    fn open_screen(&mut self, id: u32, world: &mut World);
    fn close_screen(&mut self);
    fn push(&mut self, form: u32, world: &mut World);
    /// The form in the current one's place.
    fn swap(&mut self, form: u32, world: &mut World);
    fn pop(&mut self, world: &mut World);
    fn current_form_is(&mut self, form: u32) -> bool;
    fn open_saved_main_form(&mut self, world: &mut World);
    fn post_event(&mut self, event: u32, world: &mut World);
    fn string(&mut self, id: u32, world: &mut World) -> Vec<u8>;
    fn message(&mut self, text: &[u8]);

    // ---- the controls

    /// The typed line of an edit box of the event's form.
    fn typed(&mut self, control: u32) -> Vec<u8>;
    fn set_box(&mut self, form: u32, control: u32, text: &[u8]);
    /// The selected line of a list, of the event's form without `form`.
    fn selected(&mut self, form: Option<u32>, control: u32) -> Option<Vec<u8>>;
    /// The files of `directory` with `extension` into a list, the file `name` selected when it is there.
    fn fill(&mut self, form: u32, control: u32, directory: &[u8], extension: &[u8], name: &[u8]);
    /// The question before the selected file of a list of the event's form is deleted.
    fn ask_delete(&mut self, control: u32, text: &[u8]);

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
    /// The pending save becomes a message to every player.
    fn prepare_save_request(&mut self, file: &[u8]);
    /// The pending save becomes an action.
    fn prepare_save_action(&mut self, file: &[u8], directory: &[u8]);
    /// Ask before the pending save writes over a file; yes sends the request or posts the action.
    fn ask_overwrite(&mut self, pending: Pending, text: &[u8], world: &mut World);
    fn send_save_request(&mut self, world: &mut World);
    fn post_save_action(&mut self, world: &mut World);
}

/// The form a pending save has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Pending {
    Request,
    Action,
}

/// The save/load form's event (forms 3 and 4) for a control event id; 0 for another (the load form's Cancel,
/// `EEUIECancel` over a form, stays C++'s). Made when the form is created: the screen and the editor then decide
/// the saved games' or the scenarios' kind.
pub fn save_load_event_for(id: u32, screen_active: bool, in_editor: bool) -> u32 {
    match id {
        SL_EVENT_LOAD_DELETE | SL_EVENT_SAVE_DELETE => EE_SCREENS_SL_DELETE,
        SL_EVENT_LOAD_GAME | SL_EVENT_LOAD_BY_DOUBLE_CLICK => {
            if screen_active || !in_editor {
                EE_SCREENS_SL_LOAD_GAME
            } else {
                EE_SCREENS_SL_LOAD_SCENARIO
            }
        }
        SL_EVENT_SAVE_GAME | SL_EVENT_SAVE_BY_ENTER | SL_EVENT_SAVE_BY_DOUBLE_CLICK => {
            if in_editor {
                EE_SCREENS_SL_SAVE_SCENARIO
            } else {
                EE_SCREENS_SL_SAVE_GAME
            }
        }
        SL_EVENT_CANCEL_SAVE => EE_SCREENS_SL_CANCEL_SAVE,
        SL_EVENT_SAVE_FOCUSED_FILE => EE_SCREENS_SL_DISPLAY_NEW_FILE,
        _ => 0,
    }
}

/// The single player load form's event for a control event id; 0 for another.
pub fn sp_load_event_for(id: u32) -> u32 {
    match id {
        SL_EVENT_SP_LOAD | SL_EVENT_SP_LOAD_BY_DOUBLE_CLICK => EE_SCREENS_SPL_LOAD,
        SL_EVENT_SP_CANCEL => EE_SCREENS_SPL_CANCEL,
        SL_EVENT_SP_DELETE => EE_SCREENS_SPL_DELETE,
        _ => 0,
    }
}

/// The scenario load form's event for a control event id; 0 for another.
pub fn scenario_load_event_for(id: u32) -> u32 {
    match id {
        SL_EVENT_SCENARIO_LOAD | SL_EVENT_SCENARIO_LOAD_BY_DOUBLE_CLICK => EE_SCREENS_SCL_LOAD,
        SL_EVENT_SCENARIO_CANCEL => EE_SCREENS_SCL_CANCEL,
        SL_EVENT_SCENARIO_DELETE => EE_SCREENS_SCL_DELETE,
        _ => 0,
    }
}

pub fn is_save_load_event(event: u32) -> bool {
    (EE_SCREENS_SL_ACTIVATE..=EE_SCREENS_SL_SAVED).contains(&event)
        || (EE_SCREENS_SL_LOAD_GAME..=EE_SCREENS_SL_LOAD_SCREEN_SCENARIO).contains(&event)
        || (EE_SCREENS_SPL_OPEN..=EE_SCREENS_SPL_DELETE).contains(&event)
        || (EE_SCREENS_SCL_OPEN..=EE_SCREENS_SCL_DELETE).contains(&event)
}

/// The last loaded name a list preselects: the scenario's in the editor, else the saved game's.
fn last_name(host: &mut impl SaveLoadHost, world: &mut World) -> Vec<u8> {
    let kind = FileKind::of(host.in_editor());
    host.last_name(kind, world)
}

/// A file list filled with the files of `kind`, `name` selected when listed.
fn fill(host: &mut impl SaveLoadHost, form: u32, control: u32, kind: FileKind, name: &[u8], world: &mut World) {
    let extension = host.extension(kind, world);
    host.fill(form, control, kind.directory(), &extension, name);
}

fn delete(host: &mut impl SaveLoadHost, control: u32, world: &mut World) {
    let text = host.string(SL_IDS_DELETE_SELECTED_FILE, world);
    host.ask_delete(control, &text);
}

fn message(host: &mut impl SaveLoadHost, id: u32, world: &mut World) {
    let text = host.string(id, world);
    host.message(&text);
}

fn ask_overwrite(host: &mut impl SaveLoadHost, pending: Pending, world: &mut World) {
    let text = host.string(SL_IDS_FILE_ALREADY_EXISTS, world);
    host.ask_overwrite(pending, &text, world);
}

/// Save under the typed name: in a running game the host's save message (asking before an overwrite), in the
/// editor (or before the game screen) a save action; a name is required; ignored after a save was handed on.
fn save(host: &mut impl SaveLoadHost, state: &Mutex<SaveLoad>, kind: FileKind, world: &mut World) {
    if state.lock().unwrap().saved {
        return;
    }
    // (a saved game's message names the file alone)
    let directory = if kind == FileKind::Scenario { kind.directory() } else { b"" };
    let name = host.typed(SL_NAME_BOX);
    if name.is_empty() {
        message(host, SL_IDS_YOU_MUST_ENTER_FILE_NAME, world);
        return;
    }
    let file = [name.as_slice(), &host.extension(kind, world)].concat();
    if !host.in_editor() && host.screen_active(world) {
        host.set_last_name(FileKind::SavedGame, &name);
        if host.is_server(world) && host.ticks_processed(world) > 0 {
            host.prepare_save_request(&[directory, &file].concat());
            if host.file_exists(&file, FileKind::SavedGame.directory()) {
                ask_overwrite(host, Pending::Request, world);
            } else {
                host.send_save_request(world);
            }
        }
    } else {
        host.set_last_name(FileKind::Scenario, &name);
        host.prepare_save_action(&file, directory);
        if host.file_exists(&file, directory) {
            ask_overwrite(host, Pending::Action, world);
        } else {
            host.post_save_action(world);
        }
    }
}

/// The selected file of a list of the event's form, with its kind's extension: its name, then the file.
fn selected_file(
    host: &mut impl SaveLoadHost,
    control: u32,
    kind: FileKind,
    world: &mut World,
) -> Option<(Vec<u8>, Vec<u8>)> {
    let name = host.selected(None, control)?;
    let file = [name.as_slice(), &host.extension(kind, world)].concat();
    Some((name, file))
}

/// The in-game options are the current form, which a load or save screen takes the place of.
fn over_options(host: &mut impl SaveLoadHost, world: &World) -> bool {
    !host.free_camera(world) && host.current_form_is(SL_FORM_GAME_OPTIONS)
}

/// One of the screens' events; false for another code (nothing called). No lock is held across a host call.
pub(crate) fn dispatch(host: &mut impl SaveLoadHost, state: &Mutex<SaveLoad>, event: u32, world: &mut World) -> bool {
    match event {
        EE_SCREENS_SL_ACTIVATE | EE_SCREENS_SL_SAVED => {
            state.lock().unwrap().saved = event == EE_SCREENS_SL_SAVED;
        }
        EE_SCREENS_SL_DELETE | EE_SCREENS_SPL_DELETE => delete(host, SL_LIST, world),
        EE_SCREENS_SCL_DELETE => delete(host, SL_SCENARIO_LIST, world),
        EE_SCREENS_SL_LOAD_GAME | EE_SCREENS_SL_LOAD_SCENARIO => {
            // the selected file posted for loading, its name the last loaded one
            let kind = FileKind::of(event == EE_SCREENS_SL_LOAD_SCENARIO);
            let Some((name, file)) = selected_file(host, SL_LIST, kind, world) else { return true };
            if host.post_load(&file, kind.load_directory()) {
                let last = FileKind::of(!host.screen_active(world) && host.in_editor());
                host.set_last_name(last, &name);
            }
        }
        EE_SCREENS_SL_SAVE_GAME | EE_SCREENS_SL_SAVE_SCENARIO => {
            save(host, state, FileKind::of(event == EE_SCREENS_SL_SAVE_SCENARIO), world)
        }
        EE_SCREENS_SL_LOAD_SCREEN_GAME | EE_SCREENS_SL_LOAD_SCREEN_SCENARIO => {
            // single player only: over the in-game options, the game paused
            if !host.is_multiplayer(world) {
                if over_options(host, world) {
                    host.pop(world);
                }
                host.swap(SL_FORM_LOAD, world);
                host.pause_server();
                let name = last_name(host, world);
                let kind = FileKind::of(event == EE_SCREENS_SL_LOAD_SCREEN_SCENARIO);
                fill(host, SL_FORM_LOAD, SL_LIST, kind, &name, world);
            }
        }
        EE_SCREENS_SL_SAVE_SCREEN_GAME | EE_SCREENS_SL_SAVE_SCREEN_SCENARIO => {
            if over_options(host, world) {
                host.swap(SL_FORM_SAVE, world);
            } else {
                host.push(SL_FORM_SAVE, world);
            }
            host.pause_server();
            let name = last_name(host, world);
            let kind = FileKind::of(event == EE_SCREENS_SL_SAVE_SCREEN_SCENARIO);
            fill(host, SL_FORM_SAVE, SL_LIST, kind, &name, world);
            state.lock().unwrap().saved = false;
        }
        EE_SCREENS_SL_DISPLAY_NEW_FILE => {
            if let Some(name) = host.selected(Some(SL_FORM_SAVE), SL_LIST) {
                host.set_box(SL_FORM_SAVE, SL_NAME_BOX, &name);
            }
        }
        EE_SCREENS_SL_CANCEL_SAVE => host.close_screen(),
        EE_SCREENS_SPL_OPEN => host.post_event(EE_SCREENS_SPL_LOAD_SCREEN, world),
        EE_SCREENS_SCL_OPEN => host.post_event(EE_SCREENS_SCL_LOAD_SCREEN, world),
        EE_SCREENS_SPL_LOAD_SCREEN => {
            let name = last_name(host, world);
            fill(host, SL_FORM_SP_LOAD, SL_LIST, FileKind::SavedGame, &name, world);
        }
        EE_SCREENS_SCL_LOAD_SCREEN => {
            let name = host.last_name(FileKind::Scenario, world);
            fill(host, SL_FORM_SCENARIO_LOAD, SL_SCENARIO_LIST, FileKind::Scenario, &name, world);
        }
        EE_SCREENS_SPL_LOAD => {
            // the selected saved game validated and loaded in a new local server (the host reports an invalid one)
            let kind = FileKind::SavedGame;
            let Some((_, file)) = selected_file(host, SL_LIST, kind, world) else { return true };
            host.load_saved_game(&file, kind.load_directory(), world);
        }
        EE_SCREENS_SCL_LOAD => {
            // the selected scenario's header into the scenario intro, which opens; an invalid file reported
            let kind = FileKind::Scenario;
            let Some((_, file)) = selected_file(host, SL_SCENARIO_LIST, kind, world) else { return true };
            if host.load_intro(&file, kind.load_directory(), world) {
                host.open_screen(SL_FORM_INTRO, world);
            } else {
                message(host, SL_IDS_SAVE_GAME_ISNT_VALID, world);
            }
        }
        EE_SCREENS_SCL_CANCEL => {
            if host.has_saved_main_form(world) {
                host.open_saved_main_form(world);
            } else {
                host.pop(world);
            }
        }
        EE_SCREENS_SPL_CANCEL => host.pop(world),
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
    fn factories() {
        assert_eq!(save_load_event_for(11, false, false), EE_SCREENS_SL_DELETE);
        assert_eq!(save_load_event_for(13, false, true), EE_SCREENS_SL_LOAD_SCENARIO);
        assert_eq!(save_load_event_for(17, true, true), EE_SCREENS_SL_LOAD_GAME);
        assert_eq!(save_load_event_for(19, true, true), EE_SCREENS_SL_SAVE_SCENARIO);
        assert_eq!(save_load_event_for(18, true, false), EE_SCREENS_SL_SAVE_GAME);
        assert_eq!(save_load_event_for(15, false, false), 0); // the load form's Cancel: C++'s
        assert_eq!(sp_load_event_for(42), EE_SCREENS_SPL_LOAD);
        assert_eq!(sp_load_event_for(40), 0);
        assert_eq!(scenario_load_event_for(104), EE_SCREENS_SCL_DELETE);
        assert_eq!(scenario_load_event_for(105), 0);
        for code in [
            EE_SCREENS_SL_ACTIVATE,
            EE_SCREENS_SL_SAVED,
            EE_SCREENS_SL_LOAD_SCREEN_SCENARIO,
            EE_SCREENS_SPL_DELETE,
            EE_SCREENS_SCL_OPEN,
        ] {
            assert!(is_save_load_event(code));
        }
        for code in [0x0300, 0x030a, 0x0405, 0x0d06, 0x1406] {
            assert!(!is_save_load_event(code));
        }
    }
}

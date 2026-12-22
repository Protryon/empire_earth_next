//! Save and load forms on the iced navigation stack. The host hands a pending
//! save to the network or local action queue and forwards control events.

use std::sync::Mutex;

use ee_sim::World;

use crate::hud::main_game::MainGameHost;
use crate::iced_ui::nav::FileSource;
use crate::menu::menus::EE_SCREENS_TEXT_STRING;
use crate::menu::menus_ffi::{control_call, ControlCall, Form};
use crate::menu::save_load::*;
use crate::ui_host::{
    game_calls,
    game_cpp::{Cpp, EeScreensShimText, Ffi},
    game_texts,
};
use crate::ui_runtime::ui_objects_ffi;

/// The screens' state (the UI thread's; locked only around its own reads and writes).
static SAVE_LOAD: Mutex<SaveLoad> = Mutex::new(SaveLoad { saved: false });

/// One of the load and save screens' events; false for another form's.
pub(crate) fn dispatch(host: &mut Form, event: u32, sim_world: &mut ee_sim::World) -> bool {
    if event == crate::ui_runtime::factories::EE_SCREENS_CPP_CANCEL_LOAD {
        cancel_load(sim_world);
        return true;
    }
    is_save_load_event(event) && crate::menu::save_load::dispatch(host, &SAVE_LOAD, event, sim_world)
}

/// The load screen's Cancel (`EEUIECancel`, made by the form's factory: `EE_SCREENS_CPP_CANCEL_LOAD`): the form the
/// load was made for opened, the scenario editor's before the game screen, else the main game form's.
fn cancel_load(sim_world: &ee_sim::World) {
    let c = &mut Ffi;
    let back = if c.game_screen_active(sim_world) {
        crate::ui_runtime::ui_objects::main_game_word()
    } else {
        crate::ui_runtime::ui_objects::editor_word()
    };
    c.ev_open_form(back);
}

/// The lines of a file list filled from `source` (`UIFileListBox::CreateEntries(1)`): the files of its folder (below
/// the startup directory) whose last four bytes are its extension, without it, sorted case-folded.
pub(crate) fn file_lines(source: &FileSource) -> Vec<Vec<u8>> {
    let mut names = Vec::new();
    let folder = [&startup_directory()[..], &source.directory].concat();
    if let Some(entries) = crate::ui_runtime::startup_files::native(&folder).and_then(|d| std::fs::read_dir(d).ok()) {
        for entry in entries.flatten() {
            if entry.file_type().is_ok_and(|t| t.is_file()) {
                names.push(entry.file_name().to_string_lossy().into_owned().into_bytes());
            }
        }
    }
    lines_of(names, &source.extension)
}

/// The startup directory (`gStartupDirectory`), in the game's form.
fn startup_directory() -> Vec<u8> {
    ee_base::ustring::startup_path(true).bytes().to_vec()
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

/// The files of `directory` with `extension` into the list `control` of `form`'s screen, the file `name` selected when
/// it is there.
pub(crate) fn fill_files(form: u32, control: u32, directory: &[u8], extension: &[u8], name: &[u8]) {
    let source = FileSource { directory: directory.to_vec(), extension: extension.to_vec() };
    let lines = file_lines(&source);
    control_call(form, control, ControlCall::FillFiles { lines, source, select: name });
}

/// Ask even if nothing is selected, as before. Only Yes on a valid selection carries a deletion.
pub(crate) fn ask_delete(form: u32, control: u32, text: &[u8]) {
    use crate::menu::dialog::request::{Answer, Request};
    let yes = crate::iced_ui::delete_question(form, control).map(Answer::Delete);
    crate::menu::dialog_inputs_ffi::show(
        crate::menu::dialog::EE_SCREENS_DIALOG_QUESTION,
        Request::new(text.to_vec(), [yes, None]),
        false,
    );
}

pub(crate) fn delete_answered(target: crate::iced_ui::nav::DeleteFile) {
    crate::iced_ui::confirm_delete(target, |file| {
        let path = [&startup_directory()[..], file].concat();
        crate::ui_runtime::startup_files::native(&path).is_some_and(|p| std::fs::remove_file(p).is_ok())
    });
}

impl SaveLoadHost for Form {
    fn open_screen(&mut self, id: u32, world: &mut World) {
        ui_objects_ffi::open_form(id, world);
    }
    fn close_screen(&mut self) {
        ui_objects_ffi::close_form();
    }
    fn push(&mut self, form: u32, world: &mut World) {
        crate::iced_ui::navigate(form, false, world);
    }
    fn swap(&mut self, form: u32, world: &mut World) {
        crate::iced_ui::navigate(form, true, world);
    }
    fn pop(&mut self, world: &mut World) {
        crate::iced_ui::close_top(world);
    }
    fn current_form_is(&mut self, form: u32) -> bool {
        crate::iced_ui::current_form_is(form)
    }
    fn open_saved_main_form(&mut self, world: &mut World) {
        game_calls::open_saved_main_form(&mut Ffi, world);
    }
    fn post_event(&mut self, event: u32, _: &mut World) {
        game_calls::post_event(&mut Ffi, event);
    }
    fn string(&mut self, id: u32, world: &mut World) -> Vec<u8> {
        self.get(EE_SCREENS_TEXT_STRING, id, world)
    }
    fn message(&mut self, text: &[u8]) {
        Ffi.tp_message(EeScreensShimText::of(text), true);
    }

    fn typed(&mut self, control: u32) -> Vec<u8> {
        crate::iced_ui::nav_edit_text(control)
    }
    fn set_box(&mut self, form: u32, control: u32, text: &[u8]) {
        control_call(form, control, ControlCall::SetEdit(text));
    }
    fn selected(&mut self, form: Option<u32>, control: u32) -> Option<Vec<u8>> {
        let form = form.or_else(crate::iced_ui::nav_event_form)?;
        let line = control_call(form, control, ControlCall::ListSelected).value();
        (line != u32::MAX).then(|| control_call(form, control, ControlCall::ListLine(line)).text())
    }
    fn fill(&mut self, form: u32, control: u32, directory: &[u8], extension: &[u8], name: &[u8]) {
        fill_files(form, control, directory, extension, name);
    }
    fn ask_delete(&mut self, control: u32, text: &[u8]) {
        if let Some(form) = crate::iced_ui::nav_event_form() {
            ask_delete(form, control, text);
        }
    }

    fn free_camera(&mut self, world: &World) -> bool {
        self.view_flag(EE_SCREENS_GAME_FREE_CAMERA, 0, world)
    }
    fn is_multiplayer(&mut self, world: &World) -> bool {
        MainGameHost::is_multiplayer(self, world)
    }
    fn is_server(&mut self, world: &World) -> bool {
        MainGameHost::is_server(self, world)
    }
    fn screen_active(&mut self, world: &World) -> bool {
        self.view_flag(EE_SCREENS_GAME_SCREEN_ACTIVE, 0, world)
    }
    fn in_editor(&mut self) -> bool {
        crate::ui_runtime::ui_objects::in_scenario_editor()
    }
    fn has_saved_main_form(&mut self, world: &World) -> bool {
        self.view_flag(EE_SCREENS_GAME_SAVED_MAIN_FORM, 0, world)
    }
    fn ticks_processed(&mut self, world: &World) -> u32 {
        MainGameHost::ticks_processed(self, world)
    }
    fn pause_server(&mut self) {
        game_calls::pause_server(&mut Ffi);
    }

    fn extension(&mut self, kind: FileKind, world: &mut World) -> Vec<u8> {
        let which = match kind {
            FileKind::SavedGame => EE_SCREENS_TEXT_SAVED_EXTENSION,
            FileKind::Scenario => EE_SCREENS_TEXT_SCENARIO_EXTENSION,
        };
        self.get(which, 0, world)
    }
    fn last_name(&mut self, kind: FileKind, world: &mut World) -> Vec<u8> {
        let which = match kind {
            FileKind::SavedGame => EE_SCREENS_TEXT_LOAD_SAVED_NAME,
            FileKind::Scenario => EE_SCREENS_TEXT_LOAD_SCENARIO_NAME,
        };
        self.get(which, 0, world)
    }
    fn set_last_name(&mut self, kind: FileKind, name: &[u8]) {
        let name = EeScreensShimText::of(name);
        match kind {
            FileKind::SavedGame => Ffi.tp_load_saved_name(name),
            FileKind::Scenario => Ffi.tp_load_scenario_name(name),
        }
    }
    fn file_exists(&mut self, file: &[u8], directory: &[u8]) -> bool {
        game_texts::file_exists(&mut Ffi, file, directory)
    }
    fn post_load(&mut self, file: &[u8], directory: &[u8]) -> bool {
        game_texts::post_load(&mut Ffi, file, directory)
    }
    fn load_saved_game(&mut self, file: &[u8], directory: &[u8], world: &mut World) {
        let owner = crate::ui_runtime::ui_objects::ui().expect("active menu interface").owner;
        game_texts::load_saved_game(&mut Ffi, file, directory, world, owner);
    }
    fn load_intro(&mut self, file: &[u8], directory: &[u8], world: &mut World) -> bool {
        game_texts::load_intro(&mut Ffi, file, directory, world)
    }
    fn prepare_save_request(&mut self, file: &[u8]) {
        Ffi.tp_save_message(EeScreensShimText::of(file));
    }
    fn prepare_save_action(&mut self, file: &[u8], directory: &[u8]) {
        Ffi.tp_save_action(EeScreensShimText::of(file), EeScreensShimText::of(directory));
    }
    fn ask_overwrite(&mut self, pending: Pending, text: &[u8], _: &mut World) {
        Ffi.tp_save_question((pending == Pending::Action).into(), EeScreensShimText::of(text));
    }
    fn send_save_request(&mut self, world: &mut World) {
        game_calls::save_send(&mut Ffi, world);
    }
    fn post_save_action(&mut self, world: &mut World) {
        game_calls::save_post(&mut Ffi, world);
    }
}

#[cfg(test)]
#[path = "save_load_ffi_tests.rs"]
mod tests;

//! Campaign editor events on the live game. The screen stack owns all control state.
//! Keep calls into the game and its dialogs outside the navigation model lock.

use crate::iced_ui::nav::Model;
use crate::iced_ui::with_campaign_editor as with_model;
use crate::iced_ui::ScreenId;
use crate::menu::campaign_editor::*;
use crate::menu::campaign_model::{CampaignList, Field};
use crate::menu::campaign_model_calls::CampaignFiles;
use crate::ui_host::game_calls;
use crate::ui_host::game_cpp::{Cpp, EeScreensShimOut, EeScreensShimText, Ffi};
use ee_base::string_ids;

pub(crate) fn unlocked() -> bool {
    with_model(|model| model.unlocked(&mut CampaignFiles(Ffi)))
}

struct Editor;

/// Both the iced page and deferred events (posted saves, dialog answers) use the same host.
pub(crate) fn dispatch(event: CampaignEditorEvent, sim_world: &mut ee_sim::World) {
    crate::menu::campaign_editor::dispatch(&mut Editor, event, sim_world);
}

/// The scenarios' folder the background combo box lists (`gStartupDirectory` + `data\Scenarios\`).
const SCENARIOS: &[u8] = b"data\\Scenarios\\";

/// `call` on the screen's model; nothing (and no value) while the editor is not on the screen stack.
fn on_model<R: Default>(call: impl FnOnce(&mut Model) -> R) -> R {
    crate::iced_ui::with_nav_model(ScreenId::CampaignEditor, call).unwrap_or_default()
}

impl EditorControls for Editor {
    fn is_kind(&mut self, control: Control, kind: ControlKind) -> bool {
        on_model(|m| EditorControls::is_kind(m, control, kind))
    }
    fn list_selected(&mut self, control: Control) -> Option<u32> {
        on_model(|m| m.list_selected(control))
    }
    fn list_count(&mut self, control: Control) -> u32 {
        on_model(|m| EditorControls::list_count(m, control))
    }
    fn list_line(&mut self, control: Control, line: u32) -> Vec<u8> {
        on_model(|m| EditorControls::list_line(m, control, line))
    }
    fn list_append(&mut self, control: Control, lines: &[Vec<u8>]) {
        on_model(|m| EditorControls::list_append(m, control, lines));
    }
    fn list_select(&mut self, control: Control, line: u32, scroll: bool) {
        on_model(|m| EditorControls::list_select(m, control, line, scroll));
    }
    fn list_clear_selection(&mut self, control: Control) {
        on_model(|m| EditorControls::list_clear_selection(m, control));
    }
    fn list_clear(&mut self, control: Control) {
        on_model(|m| EditorControls::list_clear(m, control));
    }
    fn combo_selection(&mut self, control: Control) -> Option<u32> {
        on_model(|m| EditorControls::combo_selection(m, control))
    }
    fn combo_count(&mut self, control: Control) -> u32 {
        on_model(|m| m.combo_count(control))
    }
    fn combo_line(&mut self, control: Control, line: u32) -> Vec<u8> {
        on_model(|m| m.combo_line(control, line))
    }
    fn combo_select(&mut self, control: Control, line: u32) {
        on_model(|m| EditorControls::combo_select(m, control, line));
    }
    fn combo_equals(&mut self, control: Control, line: u32, text: &[u8]) -> bool {
        on_model(|m| m.combo_equals(control, line, text))
    }
    fn enable_page(&mut self, page: Page, enabled: bool) {
        on_model(|m| m.enable_page(page, enabled));
    }
    fn first_line(&mut self, control: Control) -> Vec<u8> {
        on_model(|m| m.first_line(control))
    }
    fn all_text(&mut self, control: Control) -> Vec<u8> {
        on_model(|m| m.all_text(control))
    }
    fn set_edit_text(&mut self, control: Control, text: &[u8]) {
        on_model(|m| EditorControls::set_edit_text(m, control, text));
    }
    fn set_label(&mut self, control: Control, text: &[u8]) {
        on_model(|m| EditorControls::set_label(m, control, text));
    }
}

impl CampaignEditorHost for Editor {
    fn launch_scenario_editor(&mut self, world: &mut ee_sim::World) {
        game_calls::create_editor(&mut Ffi, world);
        game_calls::start_editor(&mut Ffi, world);
    }
    fn post_save_continuation(&mut self) {
        game_calls::post_event(&mut Ffi, CampaignEditorEvent::SaveContinued);
    }
    fn close_screen(&mut self) {
        crate::ui_runtime::ui_objects_ffi::close_form();
    }
    fn reset(&mut self) {
        with_model(|m| m.reset(&mut CampaignFiles(Ffi)));
    }
    fn new_campaign(&mut self) -> bool {
        with_model(|m| m.new_campaign(&mut CampaignFiles(Ffi))) == 0
    }
    fn unlocked(&mut self) -> bool {
        unlocked()
    }
    fn password_entered(&mut self) -> bool {
        with_model(|m| m.password_entered)
    }
    fn save(&mut self, world: &mut ee_sim::World) -> bool {
        with_model(|m| m.save(&mut CampaignFiles(Ffi), world))
    }
    fn list_ok(&mut self) -> bool {
        with_model(|m| m.list_ok)
    }
    fn changed(&mut self, control: Control, field: Field) -> bool {
        self.first_line(control) != self.field(field)
    }
    fn field(&mut self, field: Field) -> Vec<u8> {
        with_model(|m| m.field(&mut CampaignFiles(Ffi), field))
    }
    fn set_field(&mut self, field: Field, text: &[u8]) {
        with_model(|m| m.set_field(&mut CampaignFiles(Ffi), field, text))
    }
    fn campaign_list(&mut self, list: CampaignList, world: &mut ee_sim::World) -> Vec<Vec<u8>> {
        with_model(|m| m.list(&mut CampaignFiles(Ffi), list, world))
    }
    fn error(&mut self) -> Vec<u8> {
        with_model(|m| m.error.clone())
    }
    fn string(&mut self, id: u32) -> Vec<u8> {
        game_calls::string(id)
    }
    fn campaign_extension(&mut self) -> Vec<u8> {
        let mut bytes = vec![];
        Ffi.gt_campaign_extension(EeScreensShimOut::of(&mut bytes));
        bytes
    }
    fn add_scenario(&mut self, text: &[u8]) -> bool {
        with_model(|m| m.add_scenario(&mut CampaignFiles(Ffi), text))
    }
    fn remove_scenario(&mut self, text: &[u8]) -> bool {
        with_model(|m| m.remove_scenario(&mut CampaignFiles(Ffi), text))
    }
    fn move_scenario(&mut self, text: &[u8], delta: i32) -> bool {
        with_model(|m| m.move_scenario(&mut CampaignFiles(Ffi), text, delta))
    }
    fn delete(&mut self, text: &[u8]) -> bool {
        with_model(|m| m.delete(&mut CampaignFiles(Ffi), text))
    }
    fn load(&mut self, text: &[u8]) -> bool {
        with_model(|m| m.load(&mut CampaignFiles(Ffi), text))
    }
    fn question(&mut self, prompt: CampaignPrompt, text: &[u8]) {
        crate::ui_host::scr_direct::campaign_question(prompt, text);
    }
    fn translate(&mut self, text: &[u8]) -> Vec<u8> {
        crate::ui_runtime::ui_helpers::translate(&mut Ffi, text)
    }
    fn message(&mut self, text: &[u8], close: bool) {
        Ffi.tp_message(EeScreensShimText::of(text), close);
    }
    fn none_found(&mut self, text: &[u8]) {
        Ffi.tp_message_none_found(EeScreensShimText::of(text));
    }
    /// Every fill is alike here: the files are read again before the model is locked.
    fn fill_backgrounds(&mut self, _setup: bool) {
        use crate::ui_runtime::startup_files::{directory, file_names};
        let lines = background_lines(file_names(&directory(SCENARIOS)));
        let none = game_calls::string(string_ids::IDS_SE_MAP_NONE);
        on_model(|m| fill_backgrounds(m, lines, &none));
    }
}

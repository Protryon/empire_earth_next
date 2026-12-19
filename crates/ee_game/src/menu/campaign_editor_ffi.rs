//! Campaign editor events on the live game. The screen stack owns all control state.
//! Keep calls into the game and its dialogs outside the navigation model lock.

use crate::iced_ui::FORM_CAMPAIGN_EDITOR;
use crate::menu::campaign_editor::*;
use crate::menu::campaign_model::{CampaignList, Field};
use crate::menu::campaign_model_calls::CampaignFiles;
use crate::menu::campaign_model_ffi::{self, model};
use crate::ui_host::game_calls;
use crate::ui_host::game_cpp::{Cpp, EeScreensShimOut, EeScreensShimText, Ffi};

struct Editor;

/// Both the iced page and deferred events (posted saves, dialog answers) use the same host.
pub(crate) fn dispatch(event: u32, sim_world: &mut ee_sim::World) -> Option<i32> {
    crate::menu::campaign_editor::dispatch(&mut Editor, event, sim_world)
}

/// `IDS_SE_MAP_NONE`: the background combo box's "none" line.
const IDS_NONE: u32 = 20009;
/// The scenarios' folder the background combo box lists (`gStartupDirectory` + `data\Scenarios\`).
const SCENARIOS: &[u8] = b"data\\Scenarios\\";

impl CampaignEditorHost for Editor {
    fn launch_scenario_editor(&mut self, world: &mut ee_sim::World) {
        game_calls::create_editor(&mut Ffi, world);
        game_calls::start_editor(&mut Ffi, world);
    }
    fn post_save_continuation(&mut self) {
        game_calls::post_event(&mut Ffi, EE_SCREENS_CE_SAVE_CONTINUED);
    }
    fn close_screen(&mut self) {
        crate::ui_runtime::ui_objects_ffi::close_form();
    }
    fn reset(&mut self, world: &mut ee_sim::World) {
        model().reset(&mut CampaignFiles(Ffi), world);
    }
    fn new_campaign(&mut self) -> i32 {
        model().new_campaign(&mut CampaignFiles(Ffi))
    }
    fn unlocked(&mut self) -> bool {
        campaign_model_ffi::unlocked()
    }
    fn password_entered(&mut self) -> bool {
        model().password_entered
    }
    fn save(&mut self, world: &mut ee_sim::World) -> bool {
        model().save(&mut CampaignFiles(Ffi), world)
    }
    fn list_ok(&mut self) -> bool {
        model().list_ok
    }
    fn changed(&mut self, control: u32, field: Field) -> bool {
        self.control(control, ControlOp::EditText).text() != self.field(field)
    }
    fn field(&mut self, field: Field) -> Vec<u8> {
        model().field(&mut CampaignFiles(Ffi), field)
    }
    fn set_field(&mut self, field: Field, text: &[u8]) {
        model().set_field(&mut CampaignFiles(Ffi), field, text)
    }
    fn campaign_list(&mut self, list: CampaignList, world: &mut ee_sim::World) -> Vec<Vec<u8>> {
        model().list(&mut CampaignFiles(Ffi), list, world)
    }
    fn error(&mut self) -> Vec<u8> {
        model().error.clone()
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
        model().add_scenario(&mut CampaignFiles(Ffi), text)
    }
    fn remove_scenario(&mut self, text: &[u8]) -> bool {
        model().remove_scenario(&mut CampaignFiles(Ffi), text)
    }
    fn move_scenario(&mut self, text: &[u8], delta: i32) -> bool {
        model().move_scenario(&mut CampaignFiles(Ffi), text, delta)
    }
    fn delete(&mut self, text: &[u8]) -> bool {
        model().delete(&mut CampaignFiles(Ffi), text)
    }
    fn load(&mut self, text: &[u8], world: &mut ee_sim::World) -> bool {
        model().load(&mut CampaignFiles(Ffi), text, world)
    }
    fn question(&mut self, prompt: CampaignPrompt, text: &[u8]) {
        Ffi.tp_ce_question(0, prompt as u32, EeScreensShimText::of(text));
    }
    fn translate(&mut self, text: &[u8]) -> Vec<u8> {
        crate::ui_runtime::ui_helpers::translate(&mut Ffi, text);
        let mut bytes = vec![];
        Ffi.gt_campaign_editor_translated(EeScreensShimOut::of(&mut bytes));
        bytes
    }
    fn message(&mut self, text: &[u8], close: bool) {
        Ffi.tp_message(EeScreensShimText::of(text), close);
    }
    fn none_found(&mut self, text: &[u8]) {
        Ffi.tp_message_none_found(EeScreensShimText::of(text));
    }
    // the form's controls are the screen's model's (nothing while the editor is not on the screen stack)
    fn control(&mut self, control: u32, mut call: ControlOp<'_>) -> ControlAnswer {
        if let ControlOp::FillBackgrounds { lines, none, .. } = &mut call {
            // (`UIFileComboBox::CreateEntries(1)` over the scenarios' folder; read before the model is locked)
            let names =
                crate::ui_runtime::startup_files::file_names(&crate::ui_runtime::startup_files::directory(SCENARIOS));
            *lines = background_lines(names);
            *none = game_calls::string(IDS_NONE);
        }
        crate::iced_ui::with_nav_model(FORM_CAMPAIGN_EDITOR, |m| apply(m, control, call))
            .unwrap_or(ControlAnswer::Value(0))
    }
}

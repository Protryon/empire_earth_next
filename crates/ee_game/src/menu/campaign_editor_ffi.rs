//! Campaign editor events on the live game. The screen stack owns all control state.
//! Keep calls into the game and its dialogs outside the navigation model lock.

use crate::iced_ui::FORM_CAMPAIGN_EDITOR;
use crate::menu::campaign_editor::*;
use crate::menu::campaign_model_ffi;
use crate::menu::custom_campaign::EE_SCREENS_TEXT_CAMPAIGN_EXTENSION;
use crate::menu::menus::EE_SCREENS_TEXT_STRING;
use crate::menu::settings_form::EE_SCREENS_OP_CLOSE_FORM;
use crate::ui_host::game_cpp::{Cpp, EeScreensShimOut, Ffi};
use crate::ui_host::{game_calls, texts_calls};
use crate::ui_runtime::ui_objects_ffi;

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
    fn call(&mut self, op: u32, a: u32, b: u32, c: u32, sim_world: &mut ee_sim::World) -> u32 {
        if op == EE_SCREENS_GAME_CE_CHANGED {
            // the edit box's first line against the model's field (`UWideString` `!=`)
            let edit = self.control(a, ControlOp::EditText).text();
            let field = campaign_model_ffi::text(EE_SCREENS_TEXT_CE_FIELD, b, sim_world).unwrap_or_default();
            return (edit != field) as u32;
        }
        if op == EE_SCREENS_OP_CLOSE_FORM {
            // Pop asynchronously, after any pending modal, as the UI thread did for CloseForm(NULL).
            ui_objects_ffi::post_if_ui(0x419);
            return 0;
        }
        // The posted save and the two scenario editor startup calls use the game's event queue.
        campaign_model_ffi::call(op, sim_world)
            .or_else(|| {
                game_calls::call(
                    &mut Ffi,
                    0,
                    op,
                    a,
                    b,
                    c,
                    0,
                    sim_world,
                    crate::ui_runtime::ui_objects::ui().expect("active menu interface").owner,
                )
            })
            .unwrap_or(0)
    }
    fn text(&mut self, which: u32, arg: u32, sim_world: &mut ee_sim::World) -> Vec<u8> {
        let mut bytes = Vec::new();
        match which {
            EE_SCREENS_TEXT_STRING => return game_calls::string(arg),
            EE_SCREENS_TEXT_CAMPAIGN_EXTENSION => Ffi.gt_campaign_extension(EeScreensShimOut::of(&mut bytes)),
            EE_SCREENS_TEXT_CE_TRANSLATED => Ffi.gt_campaign_editor_translated(EeScreensShimOut::of(&mut bytes)),
            _ => return campaign_model_ffi::text(which, arg, sim_world).unwrap_or_default(),
        }
        bytes
    }
    fn put_text(&mut self, which: u32, arg: u32, text: &[u8], sim_world: &mut ee_sim::World) -> u32 {
        campaign_model_ffi::put(which, arg, text, sim_world)
            .or_else(|| texts_calls::put(&mut Ffi, 0, which, arg, text, sim_world))
            .unwrap_or(0)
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

//! The campaign editor's events' host (`campaign_editor.rs`; `UI Events/EEScreens.cpp`). The editor is model-backed
//! (`iced_ui::nav`): form 24 is never made, and what its controls held (the edit boxes' texts, the list boxes' lines
//! and selections, the background combo box's files, the labels, the entity groups) is the screen's model, reached
//! by the form's id through the editor's typed [`ControlOp`]s. The editor's model's ops are Rust's
//! (`campaign_model.rs`); the rest (strings, messages, questions, the posted save, the close, the scenario editor's
//! start) the formless host's.

use crate::screens::campaign_editor::*;
use crate::screens::menus::EE_SCREENS_TEXT_STRING;
use crate::screens::menus_ffi::Form;

/// `IDS_SE_MAP_NONE`: the background combo box's "none" line.
const IDS_NONE: u32 = 20009;
/// The scenarios' folder the background combo box lists (`gStartupDirectory` + `data\Scenarios\`).
const SCENARIOS: &[u8] = b"data\\Scenarios\\";

/// `call` on the editor's control `control` (its model's; nothing while the editor is not on the screen stack).
fn on(host: &mut Form, control: u32, mut call: ControlOp<'_>) -> ControlAnswer {
    if let ControlOp::FillBackgrounds { lines, none } = &mut call {
        // (`UIFileComboBox::CreateEntries(1)` over the scenarios' folder; read before the model is locked)
        let names = crate::screens::startup_files::file_names(&crate::screens::startup_files::directory(SCENARIOS));
        *lines = background_lines(names);
        *none = host.get(EE_SCREENS_TEXT_STRING, IDS_NONE);
    }
    crate::iced_ui::with_nav_model(FORM_CAMPAIGN_EDITOR, |m| apply(m, control, call)).unwrap_or(ControlAnswer::Value(0))
}

impl CampaignEditorHost for Form {
    // the form's controls are the screen's model's, the editor's model Rust's; the rest the formless host's
    fn call(&mut self, op: u32, a: u32, b: u32, c: u32) -> u32 {
        if op == EE_SCREENS_GAME_CE_CHANGED {
            // the edit box's first line against the model's field (`UWideString` `!=`)
            let edit = on(self, a, ControlOp::EditText).text();
            let field = crate::screens::campaign_model_ffi::text(EE_SCREENS_TEXT_CE_FIELD, b).unwrap_or_default();
            return (edit != field) as u32;
        }
        if let Some((control, call)) = decode_call(op, a, b) {
            return on(self, control, call).value();
        }
        crate::screens::campaign_model_ffi::call(op).unwrap_or_else(|| self.op(op, a, b, c, 0))
    }
    fn text(&mut self, which: u32, arg: u32) -> Vec<u8> {
        if let Some((control, call)) = decode_text(which, arg) {
            return on(self, control, call).text();
        }
        crate::screens::campaign_model_ffi::text(which, arg).unwrap_or_else(|| self.get(which, arg))
    }
    fn put_text(&mut self, which: u32, arg: u32, text: &[u8]) -> u32 {
        if let Some((control, call)) = decode_put(which, arg, text) {
            return on(self, control, call).value();
        }
        crate::screens::campaign_model_ffi::put(which, arg, text).unwrap_or_else(|| self.put(which, arg, text))
    }
}

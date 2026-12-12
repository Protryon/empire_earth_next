//! The campaign editor's (form 24) reader and executor (lane P3-5). The editor is model-backed: what its form's
//! controls held is the screen's model (`nav::Model`, the screen stack's entry for form 24), which the reader copies
//! and the executor writes; its events run on the formless host.

#[cfg(not(test))]
use super::super::campaign_editor::{self, FORM_CAMPAIGN_EDITOR};
#[cfg(not(test))]
use super::super::nav::Model;

/// The editor's model as the screen reads it, with the game's strings and the editor's lock state.
#[cfg(not(test))]
struct ModelHost(Model);

#[cfg(not(test))]
fn text(bytes: Vec<u8>) -> String {
    String::from_utf8_lossy(&bytes).into_owned()
}

#[cfg(not(test))]
impl campaign_editor::CampaignEditorUiHost for ModelHost {
    fn string(&mut self, id: u32) -> String {
        crate::screens::hud_direct::resource_string(id as i64).map(|b| text(b.to_vec())).unwrap_or_default()
    }

    fn edit_text(&mut self, control: u32) -> String {
        text(self.0.edit_text(control))
    }

    fn label(&mut self, control: u32) -> String {
        text(self.0.label(control))
    }

    fn list_lines(&mut self, control: u32) -> Vec<String> {
        self.0.list_lines(control).into_iter().map(text).collect()
    }

    fn list_selected(&mut self, control: u32) -> Option<usize> {
        let selected = self.0.list_selection_checked(control).filter(|_| self.0.list_count(control) > 0);
        selected.map(|s| s as usize)
    }

    fn combo_lines(&mut self, control: u32) -> Vec<String> {
        self.0.combo_lines(control).into_iter().map(text).collect()
    }

    fn combo_selected(&mut self, control: u32) -> Option<usize> {
        self.0.combo_selection_checked(control).map(|s| s as usize)
    }

    fn is_unlocked(&mut self) -> bool {
        crate::screens::campaign_model_ffi::call(crate::screens::campaign_editor::EE_SCREENS_GAME_CE_UNLOCKED)
            .is_some_and(|unlocked| unlocked != 0)
    }

    fn description_top(&mut self) -> Option<u32> {
        Some(self.0.edit_top(campaign_editor::CTL_DESCRIPTION_EDIT))
    }
}

/// The editor's state, read from its model (empty while it is not on the screen stack).
#[cfg(not(test))]
pub(crate) fn read_campaign_editor_snapshot() -> campaign_editor::Snapshot {
    let model = crate::iced_ui::with_nav_model(FORM_CAMPAIGN_EDITOR, |m| m.clone()).unwrap_or_default();
    campaign_editor::Snapshot::read(&mut ModelHost(model))
}

/// One of the editor screen's actions: its controls' state into its model, or one of its events.
#[cfg(not(test))]
pub(crate) fn dispatch_campaign_editor_action(action: campaign_editor::Action) {
    use crate::screens::campaign_editor::{apply, ControlOp};
    let on = |control: u32, call: ControlOp<'_>| {
        crate::iced_ui::with_nav_model(FORM_CAMPAIGN_EDITOR, |m| apply(m, control, call));
    };
    match action {
        campaign_editor::Action::SetEditText { control, text } => on(control, ControlOp::SetEditText(text.as_bytes())),
        campaign_editor::Action::SelectListLine { control, line } => {
            on(control, ControlOp::ListSelect { line, scroll: true })
        }
        campaign_editor::Action::SelectComboLine { control, line } => on(control, ControlOp::ComboSelect(line)),
        campaign_editor::Action::Event(event) => {
            let mut host = crate::screens::menus_ffi::Form(std::ptr::null_mut(), std::ptr::null_mut());
            crate::screens::campaign_editor::dispatch(&mut host, event);
        }
        campaign_editor::Action::DescriptionTop(top) => {
            crate::iced_ui::with_nav_model(FORM_CAMPAIGN_EDITOR, |m| {
                m.set_edit_top(campaign_editor::CTL_DESCRIPTION_EDIT, top)
            });
        }
    }
}

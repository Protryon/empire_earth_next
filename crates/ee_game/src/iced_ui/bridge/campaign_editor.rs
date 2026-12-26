//! The campaign editor's (form 24) reader and executor (lane P3-5). The editor is model-backed: what its form's
//! controls held is the screen's model (`nav::Model`, the screen stack's entry for form 24), which the reader copies
//! and the executor writes; its events run on the formless host.

#[cfg(not(test))]
use super::super::campaign_editor;
use super::super::campaign_editor::Action;
use super::super::nav::Model;
#[cfg(not(test))]
use super::super::ScreenId;
use crate::menu::campaign_editor::{CampaignEditorEvent, Control, EditorControls};
use crate::menu::menu_event::MenuEvent;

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
        crate::hud::hud_direct::resource_string(id as i64).map(|b| text(b.to_vec())).unwrap_or_default()
    }

    fn edit_text(&mut self, control: Control) -> String {
        text(self.0.edit_text(control.number()))
    }

    fn label(&mut self, control: Control) -> String {
        text(self.0.label(control.number()))
    }

    fn list_lines(&mut self, control: Control) -> Vec<String> {
        self.0.list_lines(control.number()).into_iter().map(text).collect()
    }

    fn list_selected(&mut self, control: Control) -> Option<usize> {
        let selected =
            self.0.list_selection_checked(control.number()).filter(|_| self.0.list_count(control.number()) > 0);
        selected.map(|s| s as usize)
    }

    fn combo_lines(&mut self, control: Control) -> Vec<String> {
        self.0.combo_lines(control.number()).into_iter().map(text).collect()
    }

    fn combo_selected(&mut self, control: Control) -> Option<usize> {
        self.0.combo_selection_checked(control.number()).map(|s| s as usize)
    }

    fn is_unlocked(&mut self, _sim_world: &mut ee_sim::World) -> bool {
        crate::menu::campaign_editor_ffi::unlocked()
    }
    fn description_top(&mut self) -> Option<u32> {
        Some(self.0.edit_top(Control::Description.number()))
    }
}

/// The editor's state, read from its model (empty while it is not on the screen stack).
#[cfg(not(test))]
pub(crate) fn read_campaign_editor_snapshot(sim_world: &mut ee_sim::World) -> campaign_editor::Snapshot {
    let model = crate::iced_ui::with_nav_model(ScreenId::CampaignEditor, |m| m.clone()).unwrap_or_default();
    campaign_editor::Snapshot::read(&mut ModelHost(model), sim_world)
}

/// Both fixture and mouse selection go through the model's change trigger.
fn register_selection(model: &mut Model) {
    model.set_selection_event(Control::Campaigns.number(), CampaignEditorEvent::SelectCampaign);
}

#[cfg(not(test))]
pub(super) fn opened(sim_world: &mut ee_sim::World) {
    crate::iced_ui::with_nav_model(ScreenId::CampaignEditor, register_selection);
    crate::menu::campaign_editor_ffi::dispatch(CampaignEditorEvent::Open, sim_world);
}

/// Apply a widget action while the navigation model is borrowed. Return any event
/// for dispatch after the borrow ends, since it can read and refresh the same model.
fn model_action(model: &mut Model, action: Action) -> Option<MenuEvent> {
    match action {
        Action::SetEditText { control, text } => {
            EditorControls::set_edit_text(model, control, text.as_bytes());
        }
        Action::SelectListLine { control, line } => return model.list_select(control.number(), line, true),
        Action::SelectComboLine { control, line } => {
            model.combo_select(control.number(), line);
        }
        Action::Event(event) => return Some(event.into()),
        Action::DescriptionTop(top) => model.set_edit_top(Control::Description.number(), top),
    }
    None
}

#[cfg(not(test))]
pub(crate) fn dispatch_campaign_editor_action(action: Action, sim_world: &mut ee_sim::World) {
    if let Some(Some(event)) = crate::iced_ui::with_nav_model(ScreenId::CampaignEditor, |m| model_action(m, action)) {
        crate::menu::menus_ffi::dispatch_screen_event(event, None, sim_world);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_changed_campaign_row_loads_a_campaign() {
        let mut model = Model::default();
        register_selection(&mut model);
        for control in [Control::Campaigns, Control::Available] {
            model.list_append(control.number(), b"one");
            model.list_append(control.number(), b"two");
        }
        let select = |control, line| Action::SelectListLine { control, line };
        let list = Control::Campaigns;
        assert_eq!(model_action(&mut model, select(list, 0)), Some(CampaignEditorEvent::SelectCampaign.into()));
        assert_eq!(model_action(&mut model, select(list, 0)), None);
        assert_eq!(model_action(&mut model, select(Control::Available, 1)), None);
        assert_eq!(model_action(&mut model, select(list, 1)), Some(CampaignEditorEvent::SelectCampaign.into()));
        assert_eq!(model.list_selection_checked(list.number()), Some(1));
    }
}

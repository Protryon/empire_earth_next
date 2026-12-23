//! Dialog callbacks dispatch to their own screen. Overwrite requests carry the
//! pending save itself so only the selected answer can submit it.

use crate::menu::dialog::request::Question;

use crate::menu::campaign_editor::*;
#[cfg(not(test))]
use crate::menu::dialog::request::PendingSave;
#[cfg(not(test))]
use crate::menu::menus_ffi::Form;
#[cfg(not(test))]
use crate::menu::save_load::SaveLoadEvent;

/// Each queue takes the producer's reference before the save screen advances.
#[cfg(not(test))]
pub(crate) fn submit_save(save: PendingSave, sim_world: &mut ee_sim::World) {
    match save {
        PendingSave::Message(message) => crate::editor::es_direct::save_send_wait(message),
        PendingSave::Action(action) => crate::commands::runtime::post_owned(action),
    }
    crate::menu::save_load_ffi::dispatch(&mut Form::model(), SaveLoadEvent::Saved, sim_world);
}

/// The events a question's Yes and No run. Campaign deletion deliberately has no negative action.
pub(crate) fn campaign(prompt: CampaignPrompt) -> [Option<Question>; 2] {
    let (yes, no) = match prompt {
        CampaignPrompt::Open => (CampaignEditorEvent::SaveBeforeOpen, Some(CampaignEditorEvent::DiscardBeforeOpen)),
        CampaignPrompt::New => (CampaignEditorEvent::SaveBeforeNew, Some(CampaignEditorEvent::DiscardBeforeNew)),
        CampaignPrompt::Main => (CampaignEditorEvent::SaveBeforeMain, Some(CampaignEditorEvent::DiscardBeforeMain)),
        CampaignPrompt::Editor => {
            (CampaignEditorEvent::SaveBeforeEditor, Some(CampaignEditorEvent::DiscardBeforeEditor))
        }
        CampaignPrompt::Delete => (CampaignEditorEvent::DeleteYes, None),
    };
    [Some(yes), no].map(|event| event.map(Question::Campaign))
}

pub(crate) fn scenario_exit() -> [Option<Question>; 2] {
    use crate::editor::scenario_editor::{EE_SCREENS_SE_EXIT_WITHOUT_SAVING, EE_SCREENS_SE_SAVE_BEFORE_EXIT};
    [EE_SCREENS_SE_SAVE_BEFORE_EXIT, EE_SCREENS_SE_EXIT_WITHOUT_SAVING].map(|event| Some(Question::Scenario(event)))
}

#[cfg(not(test))]
pub(crate) fn dispatch(answer: Question, sim_world: &mut ee_sim::World) {
    match answer {
        Question::Options(event) => {
            crate::menu::main_game_options_ffi::dispatch(&mut Form::model(), event, sim_world);
        }
        Question::Campaign(event) => {
            crate::menu::campaign_editor_ffi::dispatch(event, sim_world);
        }
        Question::Scenario(event) => {
            let _ = crate::editor::scenario_editor_ffi::dispatch(0, event, sim_world);
        }
        Question::Civilization { which, form } => {
            crate::civilization::civ_whole_ffi::ee_screens_cb_answer(which, form, sim_world)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn editor_questions_keep_their_typed_answers() {
        assert_eq!(
            scenario_exit()[1],
            Some(Question::Scenario(crate::editor::scenario_editor::EE_SCREENS_SE_EXIT_WITHOUT_SAVING))
        );
        assert_eq!(campaign(CampaignPrompt::Delete), [Some(Question::Campaign(CampaignEditorEvent::DeleteYes)), None]);
        assert_eq!(
            campaign(CampaignPrompt::Main),
            [CampaignEditorEvent::SaveBeforeMain, CampaignEditorEvent::DiscardBeforeMain]
                .map(|event| Some(Question::Campaign(event)))
        );
    }
}

//! The front-end menus' and shells' actions (lane P3-1): the main menu, single player, settings, the campaign
//! picker, custom campaign, campaign scenario, scenario intro, the file pickers, save game, splash and the modal
//! dialog; and the game tools' (the pilot, P3-0), whose buttons are menu events.

use super::ScreenAction;
use crate::iced_ui::ScreenId;
use crate::iced_ui::{
    campaign, campaign_scenario, custom_campaign, file_picker, main_menu, modal_dialog, save_game, scenario_intro,
    settings, single_player, splash,
};
use crate::menu::save_load::SaveLoadEvent;
use crate::menu::scenario_screens::IntroEvent;

/// A front-end screen's action, run by `bridge::menus::run_menu_action` on the sender's form.
#[derive(Debug, PartialEq)]
pub(crate) enum MenuAction {
    /// A typed command for a front-end menu.
    Command(crate::menu::menus::MenuCommand),
    /// A main game form's event a model-backed screen's hot key sends (the main menu's media dump:
    /// `hud::main_game::dispatch`).
    MainGameEvent(crate::hud::main_game::MainGameEvent),
    SetEditText {
        control: u32,
        text: String,
    },
    Settings(settings::Action),
    /// A load or save screen's event (`menu::save_load_ffi::dispatch`).
    SaveLoadEvent(SaveLoadEvent),
    /// A button of the model-backed screen pressed (`iced_ui::nav_press`: the event its opener hung on it, else its
    /// form's factory's).
    Press(u32),
    ListSelect {
        screen: ScreenId,
        control: u32,
        line: u32,
    },
    /// The scenario intro's event (`menu::scenario_screens_ffi::run_intro_event`).
    ScenarioIntroEvent(IntroEvent),
    CustomCampaign(custom_campaign::Action),
    CampaignScenario(campaign_scenario::Action),
    ModalDialog(modal_dialog::Action),
    /// A button that did its work on the screen: only its sound is left.
    Click,
    /// Ends the game and starts it again, for other mods.
    Restart,
}

impl MenuAction {
    pub(super) fn plays_click_sound(&self) -> bool {
        if let Self::Settings(action) = self {
            return action.plays_click_sound();
        }
        matches!(
            self,
            MenuAction::Command(_)
                | MenuAction::SaveLoadEvent(_)
                | MenuAction::ListSelect { screen: ScreenId::SaveGame, .. }
                | MenuAction::Press(_)
                | MenuAction::ScenarioIntroEvent(_)
                | MenuAction::CustomCampaign(custom_campaign::Action::Accept | custom_campaign::Action::Cancel)
                | MenuAction::CampaignScenario(campaign_scenario::Action::Event(_))
                | MenuAction::ModalDialog(modal_dialog::Action::TriggerButton(_))
                | MenuAction::Click
        )
    }
}

pub(crate) fn main_menu(screen: &mut main_menu::MainMenu, message: main_menu::Message) -> Vec<ScreenAction> {
    super::sent(screen.update(message).map(MenuAction::Command))
}

pub(crate) fn single_player(
    screen: &mut single_player::SinglePlayer,
    message: single_player::Message,
) -> Vec<ScreenAction> {
    super::sent(screen.update(message).map(|a| match a {
        single_player::Action::Command(event) => MenuAction::Command(event),
        single_player::Action::SetEditText { control, text } => MenuAction::SetEditText { control, text },
    }))
}

pub(crate) fn settings(screen: &mut settings::SettingsScreen, message: settings::Message) -> Vec<ScreenAction> {
    let mods_tab = screen.active_tab() == settings::Tab::Mods;
    let clicks = match &message {
        settings::Message::SelectTab(settings::Tab::Mods) => true,
        settings::Message::RestoreDefaults => mods_tab,
        settings::Message::Mods(message) => message.clicks(),
        _ => false,
    };
    let restarts = message == settings::Message::Ok && screen.restarts();
    let action = screen.update(message);
    if action.is_none() && clicks {
        return super::sent([MenuAction::Click]);
    }
    // (OK closes the screen, and with it goes what a batch has after it)
    let restart = (restarts && action.is_some()).then_some(MenuAction::Restart);
    super::sent(restart.into_iter().chain(action.map(MenuAction::Settings)))
}

pub(crate) fn campaign(screen: &mut campaign::CampaignPicker, message: campaign::Message) -> Vec<ScreenAction> {
    super::sent(screen.update(message).map(MenuAction::Command))
}

pub(crate) fn file_picker(screen: &mut file_picker::FilePicker, message: file_picker::Message) -> Vec<ScreenAction> {
    super::sent(screen.update(message).into_iter().map(|a| match a {
        file_picker::Action::SelectLine { screen, control, line } => MenuAction::ListSelect { screen, control, line },
        file_picker::Action::Press(control) => MenuAction::Press(control),
    }))
}

pub(crate) fn save_game(screen: &mut save_game::SaveGameDialog, message: save_game::Message) -> Vec<ScreenAction> {
    super::sent(screen.update(message).into_iter().map(|a| match a {
        save_game::Action::SetEditText { control, text } => MenuAction::SetEditText { control, text },
        save_game::Action::SelectLine { screen, control, line } => MenuAction::ListSelect { screen, control, line },
        save_game::Action::Event(event) => MenuAction::SaveLoadEvent(event),
    }))
}

pub(crate) fn scenario_intro(
    screen: &mut scenario_intro::ScenarioIntroDialog,
    message: scenario_intro::Message,
) -> Vec<ScreenAction> {
    super::sent(screen.update(message).map(MenuAction::ScenarioIntroEvent))
}

pub(crate) fn custom_campaign(
    screen: &mut custom_campaign::CustomCampaignDialog,
    message: custom_campaign::Message,
) -> Vec<ScreenAction> {
    super::sent(screen.update(message).map(MenuAction::CustomCampaign))
}

pub(crate) fn campaign_scenario(
    screen: &mut campaign_scenario::CampaignScenarioScreen,
    message: campaign_scenario::Message,
) -> Vec<ScreenAction> {
    super::sent(screen.update(message).map(MenuAction::CampaignScenario))
}

pub(crate) fn splash(screen: &mut splash::SplashScreen, message: splash::Message) -> Vec<ScreenAction> {
    screen.update(message);
    Vec::new()
}

pub(crate) fn modal_dialog(
    screen: &mut modal_dialog::ModalDialogScreen,
    message: modal_dialog::Message,
) -> Vec<ScreenAction> {
    super::sent(screen.update(message).into_iter().map(MenuAction::ModalDialog))
}

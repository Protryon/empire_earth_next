//! Game setup's actions (lane P3-2): the random map, the civilization builder and the civilization choice.

use super::ScreenAction;
use crate::iced_ui::{civ_builder, civ_choice, random_map};

/// A setup screen's action, run by `bridge::setup::run_setup_action` on the sender's form.
#[derive(Debug, PartialEq)]
pub(crate) enum SetupAction {
    RandomMap(random_map::Action),
    /// The fixture's act on a control of the lobby's form (its model's): picked, checked or clicked, its event run.
    LobbyAct {
        control: crate::lobby::lobby_form::Control,
        act: crate::lobby::setup_model::LobbyAct,
    },
    CivBuilder(civ_builder::Action),
    CivChoice(civ_choice::Action),
}

impl SetupAction {
    pub(super) fn plays_click_sound(&self) -> bool {
        match self {
            Self::RandomMap(command) => command.plays_click_sound(),
            Self::CivChoice(civ_choice::Action::Event(_)) => true,
            _ => false,
        }
    }
}

pub(crate) fn random_map(screen: &mut random_map::RandomMap, message: random_map::Message) -> Vec<ScreenAction> {
    super::sent(screen.update(message).map(SetupAction::RandomMap))
}

/// The builder's actions (its scroll bars' moves among them: the model's lists' first lines shown).
pub(crate) fn civ_builder(
    screen: &mut civ_builder::CivBuilderScreen,
    message: civ_builder::Message,
) -> Vec<ScreenAction> {
    super::sent(screen.update(message).into_iter().map(SetupAction::CivBuilder))
}

pub(crate) fn civ_choice(screen: &mut civ_choice::CivChoiceScreen, message: civ_choice::Message) -> Vec<ScreenAction> {
    super::sent(screen.update(message).map(SetupAction::CivChoice))
}

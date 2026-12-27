//! Events sent to the game thread, and the Iced content returned after
//! the regular desktop controllers have processed those events.
use crate::iced_ui::{civ_builder, civ_choice, diplomacy, ui_db::UiDb, ScreenId};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Command {
    Diplomacy,
    Negotiate { action: diplomacy::Action, shift: bool },
    Civilization,
    Choose(civ_choice::Action),
    Build(Vec<civ_builder::Action>),
    Answer(bool),
    Cancel,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Change {
    Diplomacy { snapshot: Box<diplomacy::Snapshot>, orders: Vec<ee_match_api::Order> },
    Choice(civ_choice::Snapshot),
    Builder(Box<civ_builder::Snapshot>),
    Question(String),
    Close,
    Orders(Vec<ee_match_api::Order>),
    Alert(String),
}

/// The peer that draws the HUD owns its local Iced forms and forwards
/// their actions in order, including clicks between two game-thread reads.
pub struct View {
    pub diplomacy: diplomacy::DiplomacyDialog,
    pub choice: civ_choice::CivChoiceScreen,
    pub builder: civ_builder::CivBuilderScreen,
    pub question: Option<String>,
    pub active: Option<ScreenId>,
    pub alert: Option<String>,
    actions: VecDeque<Command>,
}

impl View {
    pub fn new(db: &UiDb) -> Result<Self, String> {
        Ok(Self {
            diplomacy: diplomacy::DiplomacyDialog::new(diplomacy::Assets::load(db)?, Default::default()),
            choice: civ_choice::CivChoiceScreen::new(civ_choice::Assets::load(db)?, Default::default()),
            builder: civ_builder::CivBuilderScreen::new(civ_builder::Assets::load(db)?, Default::default()),
            question: None,
            active: None,
            alert: None,
            actions: Default::default(),
        })
    }

    pub fn reset(&mut self) {
        self.active = None;
        self.alert = None;
        self.question = None;
        self.actions.clear();
    }

    pub fn scale(&mut self, scale: f32) {
        self.diplomacy.set_render_scale(scale);
        self.choice.set_render_scale(scale);
        self.builder.set_render_scale(scale);
    }

    pub fn negotiate(&mut self, message: diplomacy::Message, shift: bool) {
        if let Some(action) = self.diplomacy.update(message) {
            self.actions.push_back(Command::Negotiate { action, shift })
        }
    }

    pub fn choose(&mut self, message: civ_choice::Message) {
        if let Some(action) = self.choice.update(message) {
            self.actions.push_back(Command::Choose(action));
        }
    }

    pub fn build(&mut self, message: civ_builder::Message) -> bool {
        let actions = self.builder.update(message);
        if actions.is_empty() {
            return false;
        }
        self.actions.push_back(Command::Build(actions));
        true
    }

    pub fn answer(&mut self, yes: bool) {
        self.actions.push_back(Command::Answer(yes));
    }

    pub fn cancel(&mut self) {
        self.actions.push_back(Command::Cancel);
    }

    pub(super) fn next(&mut self) -> Option<Command> {
        self.actions.pop_front()
    }

    pub(super) fn receive(&mut self, change: Change, game: &mut ee_play::game::Game) {
        match change {
            Change::Diplomacy { snapshot, orders } => {
                game.orders.extend(orders);
                if self.active == Some(ScreenId::Diplomacy) {
                    self.diplomacy.refresh_snapshot(*snapshot);
                } else {
                    self.diplomacy.set_snapshot(*snapshot);
                }
                self.active = Some(ScreenId::Diplomacy);
            }
            Change::Choice(snapshot) => {
                self.choice.set_snapshot(snapshot);
                self.active = Some(ScreenId::CivChoice);
            }
            Change::Builder(snap) => {
                if self.active == Some(ScreenId::CivBuilder) {
                    self.builder.refresh_snapshot(*snap)
                } else {
                    self.builder.set_snapshot(*snap)
                }
                self.active = Some(ScreenId::CivBuilder);
            }
            Change::Question(text) => self.question = Some(text),
            Change::Alert(text) => self.alert = Some(text),
            Change::Close => self.reset(),
            Change::Orders(orders) => {
                game.orders.extend(orders);
                self.reset();
            }
        }
    }
}

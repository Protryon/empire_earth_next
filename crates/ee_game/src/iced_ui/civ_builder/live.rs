//! Adapters shared by the window and the simulation thread.
use super::{Action, ScrollList};
use crate::civilization::{civ_builder::CivBuilderEvent, civ_builder_model::CivBuilderForms};
pub(crate) struct GameTexts;

impl super::CivTexts for GameTexts {
    fn string(&mut self, id: u32) -> String {
        String::from_utf8_lossy(&crate::ui_host::game_calls::string(id)).into_owned()
    }

    fn is_power_level(&mut self, level: u32) -> bool {
        ee_sim::tech::civ::is_power_level(&crate::gamecpp::database::data().rules, level)
    }
}

impl Action {
    /// Apply the widget's own list selection or typed value before
    /// dispatching the corresponding toolkit events in their original order.
    pub(crate) fn apply(self, model: &mut CivBuilderForms) -> Vec<CivBuilderEvent> {
        use CivBuilderEvent as Event;
        match self {
            Self::Event(event) => vec![event],
            Self::BuyUpgrade { line } => {
                model.available.select(line, false);
                vec![Event::PotentialSelected, Event::Purchase]
            }
            Self::ReturnUpgrade { line } => {
                model.bought.select(line, false);
                vec![Event::PurchasedSelected, Event::Returned]
            }
            Self::TypeName(field, text) => {
                *model.typed(field) = text.into_bytes();
                Vec::new()
            }
            Self::SelectFile { dialog, line, event } => {
                model.files(dialog).select(line, false);
                event.into_iter().collect()
            }
            Self::Scroll { list, offset } => {
                *match list {
                    ScrollList::Available => &mut model.available.scroll,
                    ScrollList::Purchased => &mut model.bought.scroll,
                    ScrollList::SaveFiles => &mut model.save_files.scroll,
                    ScrollList::LoadFiles => &mut model.load_files.scroll,
                } = offset;
                Vec::new()
            }
        }
    }
}

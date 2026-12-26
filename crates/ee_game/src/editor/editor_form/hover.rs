//! Editor hover targets in inclusive design pixels.
use super::*;
use crate::editor::editor_map::MapRow;
use crate::editor::editor_players::{DiplomacyGrid, PlayerPage};
use crate::editor::editor_tsubs::TriggerSubScreen;
use crate::editor::editor_unit::UnitPalette;
use ee_base::string_ids;

fn strip_help(x: i32, y: i32) -> Option<i64> {
    let inside = |left: i32, top: i32| (left..left + 32).contains(&x) && (top..top + 32).contains(&y);
    if let Some(tab) = EDITOR_TABS.iter().find(|tab| inside(tab.page as i32 * 44, 735)) {
        return Some(tab.help.into());
    }
    if inside(CIV_LEFT as i32, 735) {
        return Some(string_ids::IDS_CIVILIZATION_BUILDER_TOOL.into());
    }
    TOOLBAR_BUTTONS
        .iter()
        .find(|b| {
            let [x, y] = b.origin();
            inside(x as i32, y as i32)
        })
        .map(|b| b.help.into())
}

impl EditorModel {
    fn help_id(&self, x: i32, y: i32) -> Option<i64> {
        let tab = self.current_tab;
        if tab == EditorPage::Triggers {
            if (849..869).contains(&x) && (718..738).contains(&y) {
                return Some(8538);
            }
            if self.viewport.hide_requested {
                return None;
            }
        }
        if let Some(help) = strip_help(x, y) {
            return Some(help);
        }
        match tab {
            EditorPage::Map => MapRow::all().find_map(|row| {
                if row.help_id() == 0 || !row.visible(&self.map, self.map_mode) {
                    return None;
                }
                let [l, t, r, b] = row.bounds();
                ((l..=r).contains(&(x as f32)) && (t..=b).contains(&(y as f32))).then(|| row.help_id().into())
            }),
            EditorPage::Units => match (x, y) {
                (0..210, 0..25) => Some(UnitPalette::ALL[x as usize / 35].help().into()),
                (500..550, 633..683) => Some(8516),
                _ => None,
            },
            EditorPage::Triggers => self
                .help
                .effect_control
                .and_then(|control| self.trigger_draft.effect_help.string_id(control))
                .map(i64::from),
            EditorPage::Instructions => crate::editor::editor_instructions::help_at(x, y),
            EditorPage::Players => self.diplomacy.hovered.map(|pair| self.diplomacy.stance(pair).help().into()),
            _ => None,
        }
    }

    /// Only restart the deadline when the target changes. Two diplomacy cells with
    /// identical text are distinct targets. A changed stance refreshes in place.
    pub(crate) fn move_pointer(&mut self, x: i32, y: i32) -> Option<Option<i64>> {
        self.help.pointer = [x, y];
        let previous = self.diplomacy.hovered;
        self.diplomacy.hovered = if self.current_tab == EditorPage::Players && self.player_page == PlayerPage::Options {
            DiplomacyGrid::hit(self.help.pointer, self.player_counts.count())
        } else {
            None
        };
        let previous_effect = self.help.effect_control;
        self.help.effect_control = if self.current_tab == EditorPage::Triggers
            && self.trigger_screen == Some(TriggerSubScreen::Effects)
            && !self.viewport.hide_requested
        {
            self.trigger_draft.effect_help.hit(x, y)
        } else {
            None
        };
        let id = self.help_id(x, y);
        let changed = previous_effect != self.help.effect_control
            || previous != self.diplomacy.hovered
            || (previous.is_none() && self.help.resource != id);
        self.help.resource = id;
        changed.then_some(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::editor_players::PlayerPair;

    #[test]
    fn toolbar_hover_switches_once_and_respects_gaps_and_hidden_panels() {
        let mut model = EditorModel::default();
        assert_eq!(model.move_pointer(0, 735), Some(Some(8506)));
        assert_eq!(model.move_pointer(31, 766), None);
        assert_eq!(model.help.pointer, [31, 766]);
        assert_eq!(model.move_pointer(32, 766), Some(None));
        assert_eq!(model.move_pointer(307, 735), Some(Some(8537)));
        assert_eq!(model.move_pointer(822, 767), Some(Some(8511)));
        model.current_tab = EditorPage::Triggers;
        assert_eq!(model.move_pointer(849, 736), Some(Some(8538)));
        model.viewport.hide_requested = true;
        assert_eq!(model.move_pointer(822, 767), Some(None));
    }

    #[test]
    fn effect_fields_restart_timers_and_clear_when_the_page_changes() {
        let mut model = EditorModel {
            current_tab: EditorPage::Triggers,
            trigger_screen: Some(TriggerSubScreen::Effects),
            ..EditorModel::default()
        };
        model.trigger_draft.effect_help.show(0, 28504, true);
        assert_eq!(model.move_pointer(10, 692), Some(Some(28504)));
        assert_eq!(model.move_pointer(135, 712), None);
        assert_eq!(model.move_pointer(135, 713), Some(Some(28504)));
        model.trigger_screen = Some(TriggerSubScreen::Conditions);
        assert_eq!(model.move_pointer(135, 713), Some(None));
    }

    #[test]
    fn changing_the_hovered_diplomacy_stance_keeps_its_deadline() {
        let mut model = EditorModel {
            current_tab: EditorPage::Players,
            player_page: PlayerPage::Options,
            ..EditorModel::default()
        };
        assert_eq!(model.move_pointer(299, 125), Some(Some(8601)));
        model.diplomacy.toggle(PlayerPair::by_id(1245).unwrap());
        assert_eq!(model.move_pointer(300, 125), None);
        assert_eq!(model.move_pointer(322, 125), Some(None));
        assert_eq!(model.move_pointer(299, 125), Some(Some(8600)));
    }

    #[test]
    fn only_visible_map_fields_and_active_unit_tools_have_help() {
        let mut model = EditorModel::default();
        assert_eq!(model.move_pointer(299, 631), Some(Some(11006)));
        assert_eq!(model.move_pointer(449, 656), Some(None));
        model.map_mut().refresh_files(vec![b"ridge.dat".to_vec()]);
        model.map_mut().pick(crate::editor::editor_map::MapChoice::ElevationFile, 1);
        assert_eq!(model.move_pointer(449, 656), Some(Some(11010)));
        model.current_tab = EditorPage::Units;
        assert_eq!(model.move_pointer(34, 24), Some(Some(8501)));
        assert_eq!(model.move_pointer(35, 24), Some(Some(8505)));
        assert_eq!(model.move_pointer(210, 24), Some(None));
        assert_eq!(model.move_pointer(549, 682), Some(Some(8516)));
        model.current_tab = EditorPage::Instructions;
        assert_eq!(model.move_pointer(20, 494), Some(Some(11001)));
        assert_eq!(model.move_pointer(20, 494), None);
        assert_eq!(model.move_pointer(0, 735), Some(Some(8506)));
    }
}

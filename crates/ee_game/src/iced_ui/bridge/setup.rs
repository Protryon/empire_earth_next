//! Model adapters and the executor for the setup screens (Random Map, Civ Builder, Civ Choice; lane P3-2).

#[cfg(not(test))]
use super::super::actions::SetupAction;
#[cfg(not(test))]
use super::super::random_map;
use super::super::{civ_builder, civ_choice};
#[cfg(not(test))]
use crate::civilization::civ_builder_model::BuilderForm;
#[cfg(test)]
use crate::civilization::civ_builder_model::{BuilderForm, CivBuilderForms};
use crate::civilization::civ_list::{CivilizationLine, UpgradeLine};

#[cfg(not(test))]
pub(crate) fn read_random_map_snapshot(sim_world: &mut ee_sim::World) -> random_map::Snapshot {
    let host = &mut crate::lobby::lobby_form_ffi::LobbyFormHost::new(0);
    crate::lobby::lobby_form::read_options(host, random_map::Snapshot::read, sim_world)
}

struct GameTexts;

impl civ_builder::CivTexts for GameTexts {
    fn string(&mut self, id: u32) -> String {
        String::from_utf8_lossy(&crate::ui_host::game_calls::string(id)).into_owned()
    }

    fn is_power_level(&mut self, level: u32) -> bool {
        ee_sim::tech::civ::is_power_level(&crate::gamecpp::database::data().rules, level)
    }
}

/// The builder's snapshot from its model (its forms are model-backed: `civilization::civ_builder_model`), with the
/// dialog identified by the screen being read.
#[cfg(not(test))]
pub(crate) fn read_civ_builder_snapshot(screen: super::super::ScreenId) -> civ_builder::Snapshot {
    let form = BuilderForm::of_screen(screen).expect("builder screen");
    crate::iced_ui::with_civ_builder(|model| civ_builder::Snapshot::read(model, form, &mut GameTexts))
}

#[cfg(not(test))]
fn dispatch_civ_builder_action(action: civ_builder::Action, sim_world: &mut ee_sim::World) {
    use crate::civilization::civ_builder::CivBuilderEvent;
    use crate::civilization::civ_builder_ffi::dispatch;
    match action {
        civ_builder::Action::Event(event) => {
            dispatch(event, sim_world);
        }
        civ_builder::Action::BuyUpgrade { line } => {
            crate::iced_ui::with_civ_builder(|m| m.available.select(line, false));
            dispatch(CivBuilderEvent::PotentialSelected, sim_world);
            dispatch(CivBuilderEvent::Purchase, sim_world);
        }
        civ_builder::Action::ReturnUpgrade { line } => {
            crate::iced_ui::with_civ_builder(|m| m.bought.select(line, false));
            dispatch(CivBuilderEvent::PurchasedSelected, sim_world);
            dispatch(CivBuilderEvent::Returned, sim_world);
        }
        civ_builder::Action::TypeName(field, text) => {
            crate::iced_ui::with_civ_builder(|m| *m.typed(field) = text.into_bytes());
        }
        civ_builder::Action::SelectFile { dialog, line, event } => {
            crate::iced_ui::with_civ_builder(|m| m.files(dialog).select(line, false));
            if let Some(ev) = event {
                dispatch(ev, sim_world);
            }
        }
        civ_builder::Action::Scroll { list, offset } => {
            use civ_builder::ScrollList;
            crate::iced_ui::with_civ_builder(|m| {
                *match list {
                    ScrollList::Available => &mut m.available.scroll,
                    ScrollList::Purchased => &mut m.bought.scroll,
                    ScrollList::SaveFiles => &mut m.save_files.scroll,
                    ScrollList::LoadFiles => &mut m.load_files.scroll,
                } = offset;
            });
        }
    }
}

impl civ_choice::CivChoiceUiHost for crate::civilization::civ_choice::CivChoiceForm {
    fn string(&mut self, id: u32) -> String {
        String::from_utf8_lossy(&crate::ui_host::game_calls::string(id)).into_owned()
    }

    fn civ_list(&mut self) -> (Vec<CivilizationLine>, Option<usize>) {
        let civs = &self.civs;
        (civs.lines.clone(), civs.current().map(|s| s as usize))
    }

    fn stats_list(&mut self) -> Vec<UpgradeLine> {
        self.stats.lines.clone()
    }

    fn is_power_level(&mut self, level: u32) -> bool {
        ee_sim::tech::civ::is_power_level(&crate::gamecpp::database::data().rules, level)
    }

    fn is_visible(&mut self, control: u32) -> bool {
        // the Cancel button stays hidden (its table row's); the label as its model says
        control == civ_choice::CTL_LOADING_LABEL && self.label_shown
    }

    fn label_text(&mut self, control: u32) -> String {
        if control == civ_choice::CTL_LOADING_LABEL {
            String::from_utf8_lossy(&self.label).into_owned()
        } else {
            String::new()
        }
    }
}

/// The civilization choice's snapshot, from its model (it has no toolkit form).
#[cfg(not(test))]
pub(crate) fn read_civ_choice_snapshot() -> civ_choice::Snapshot {
    crate::iced_ui::with_civ_choice(|m| civ_choice::Snapshot::read(&mut m.form))
}

/// One setup action (the UI's lock held).
#[cfg(not(test))]
pub(super) fn run_setup_action(action: SetupAction, sim_world: &mut ee_sim::World) {
    match action {
        SetupAction::RandomMap(command) => crate::lobby::lobby_form_ffi::run_setup(command, sim_world),
        SetupAction::LobbyAct { control, act } => crate::lobby::lobby_form_ffi::act(control, act, sim_world),
        SetupAction::CivBuilder(act) => dispatch_civ_builder_action(act, sim_world),
        SetupAction::CivChoice(act) => match act {
            civ_choice::Action::SelectCiv(line) => crate::civilization::civ_choice_ffi::click_line(line, sim_world),
            civ_choice::Action::Event(event) => crate::civilization::civ_choice_ffi::dispatch(event, sim_world),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn civ_builder_snapshot_borrows_the_live_lists_and_dialog() {
        use crate::civilization::civ_list::tests::{heading, upgrade};
        use civ_builder::{DialogSnapshot, UpgradeRow};
        let mut model =
            CivBuilderForms { title: b"Civ".to_vec(), typed_file: b"New".to_vec(), ..CivBuilderForms::default() };
        model.available.lines = vec![heading("Economy", 0), upgrade("Economy", "Hit Points", 15, 65538, 25, "15%")];
        model.available.select(1, false);
        model.available.scroll = 1;
        model.available.show_points = true;
        model.save_files.lines = vec![b"First".to_vec(), b"Second".to_vec()];
        model.save_files.select(1, false);
        model.save_files.scroll = 1;
        let snapshot = civ_builder::Snapshot::read(&model, BuilderForm::Save, &mut GameTexts);
        assert_eq!(snapshot.main.civ_name, "Civ");
        assert!(snapshot.main.available_show_points);
        assert!(matches!(snapshot.main.available[1], UpgradeRow::Upgrade { selected: true, .. }));
        assert_eq!((snapshot.scroll.available, snapshot.scroll.save_files), (1, 1));
        assert!(
            matches!(snapshot.dialog, DialogSnapshot::Save {name, files, selected: Some(1), ..} if name == "New" && files == ["First","Second"])
        );
    }

    #[test]
    fn civ_choice_snapshot_reads_loading_and_selection_without_mutating_the_model() {
        let mut model = crate::civilization::civ_choice::CivChoiceForm {
            label: b"Loading".to_vec(),
            label_shown: true,
            ..Default::default()
        };
        model.civs.lines =
            vec![CivilizationLine::Era(b"Era".to_vec()), CivilizationLine::Civilization(b"Civ".to_vec())];
        model.civs.select(1, false);
        let before = model.clone();
        let snapshot = civ_choice::Snapshot::read(&mut model);
        assert_eq!(snapshot.loading_text.as_deref(), Some("Loading"));
        assert_eq!(snapshot.selected, Some(1));
        assert_eq!(model, before);
    }
}

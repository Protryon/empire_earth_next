//! What the forms show, read from the civilization builder on the UI thread.

use super::*;

/// What the builder's snapshot asks of the game besides its model.
#[cfg(not(target_os = "unknown"))]
pub trait CivTexts {
    fn string(&mut self, id: u32) -> String;
    fn is_power_level(&mut self, level: u32) -> bool;
}

#[cfg(not(target_os = "unknown"))]
pub(super) fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// One row of an `EECBUIListBox` (`Available Bonuses` or `Purchased Bonuses`).
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum UpgradeRow {
    Header { category: String, is_special: bool },
    Upgrade { line: u32, label: String, points: String, selected: bool },
}

/// The rows of a list as the toolkit's `EECBUIListBox::DrawTextA` drew them.
#[cfg(not(target_os = "unknown"))]
pub fn upgrade_rows(host: &mut impl CivTexts, list: &CivListBox<UpgradeLine>, special_powers: &str) -> Vec<UpgradeRow> {
    let selected = list.current();
    let mut row = |(line, entry): (usize, &UpgradeLine)| match entry {
        UpgradeLine::Category { name, .. } => {
            let category = text(name);
            let is_special = !special_powers.is_empty() && category == special_powers;
            UpgradeRow::Header { category, is_special }
        }
        UpgradeLine::Upgrade(entry) => {
            let (name, value) = (text(&entry.name), text(&entry.value));
            let is_power = host.is_power_level(entry.upgrade.level());
            let label = if is_power || value.is_empty() { name } else { format!("{value} {name}") };
            UpgradeRow::Upgrade {
                line: line as u32,
                label,
                points: entry.points.to_string(),
                selected: selected == Some(line as u32),
            }
        }
    };
    list.lines.iter().enumerate().map(&mut row).collect()
}

/// Snapshot of the main Civilization Builder form (form 7).
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct MainSnapshot {
    pub civ_name: String,
    pub purchased_label: String,
    pub cost_label: String,
    pub available_label: String,
    pub points_spent_label: String,
    pub points_spent: String,
    pub points_left_label: String,
    pub points_left: String,
    pub show_points_left: bool,
    pub new_civ_label: String,
    pub show_new_civ: bool,
    pub show_load: bool,
    pub show_save: bool,
    pub show_accept: bool,
    pub show_exit: bool,
    pub help_load: String,
    pub help_save: String,
    pub help_accept: String,
    pub help_exit: String,
    pub purchased: Vec<UpgradeRow>,
    pub purchased_show_points: bool,
    pub available: Vec<UpgradeRow>,
    pub available_show_points: bool,
    pub locked: bool,
}

impl MainSnapshot {
    #[cfg(not(target_os = "unknown"))]
    pub fn read(model: &CivBuilderForms, host: &mut impl CivTexts) -> Self {
        let special = host.string(IDS_SPECIAL_POWERS);
        let available = upgrade_rows(host, &model.available, &special);
        let purchased = upgrade_rows(host, &model.bought, &special);
        let points = |of: fn(&ShownPoints) -> i32| model.points.as_ref().map(|p| of(p).to_string()).unwrap_or_default();

        MainSnapshot {
            civ_name: text(&model.title),
            purchased_label: host.string(string_ids::IDS_CIVILIZATION_BONUSES),
            cost_label: host.string(string_ids::IDS_COST),
            available_label: host.string(string_ids::IDS_AVAILABLE_BONUSES),
            points_spent_label: host.string(string_ids::IDS_TOTAL_POINTS_SPENT),
            points_spent: points(|p| p.spent),
            points_left_label: host.string(string_ids::IDS_POINTS_LEFT),
            points_left: points(|p| p.left),
            show_points_left: !model.shown.hide_points,
            new_civ_label: host.string(string_ids::IDS_RENAME),
            // its table row hides it, and nothing shows it
            show_new_civ: false,
            show_load: model.shown.load,
            show_save: model.shown.save,
            show_accept: model.shown.accept,
            show_exit: model.shown.exit,
            help_load: host.string(string_ids::IDS_LOAD_SAVED_CIVILIZATION),
            help_save: host.string(string_ids::IDS_SAVE_THIS_CIVILIZATION_FOR_USE_IN_GAME),
            help_accept: host.string(string_ids::IDS_CONFIRM_PURCHASES_AND_EXIT),
            help_exit: host.string(string_ids::IDS_EXIT_CIV_BUILDER),
            purchased,
            purchased_show_points: model.bought.show_points,
            available,
            available_show_points: model.available.show_points,
            locked: model.state.locked,
        }
    }
}

/// Snapshot of an active Civilization Builder sub-dialog (forms 15, 16, 17).
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum DialogSnapshot {
    #[default]
    None,
    Name {
        title: String,
        name: String,
        ok_label: String,
        cancel_label: String,
    },
    Save {
        title: String,
        name_label: String,
        name: String,
        files: Vec<String>,
        selected: Option<usize>,
        delete_label: String,
        save_label: String,
        cancel_label: String,
    },
    Load {
        title: String,
        files: Vec<String>,
        selected: Option<usize>,
        delete_label: String,
        load_label: String,
        cancel_label: String,
    },
}

impl DialogSnapshot {
    #[cfg(not(target_os = "unknown"))]
    pub fn read(model: &CivBuilderForms, form: BuilderForm, host: &mut impl CivTexts) -> Self {
        let files = |list: &CivListBox<Vec<u8>>| {
            let names = list.lines.iter().map(|line| text(line)).collect();
            (names, list.current().map(|line| line as usize))
        };
        match form {
            BuilderForm::Name => DialogSnapshot::Name {
                title: host.string(string_ids::IDS_CIVILIZATION_NAME),
                name: text(&model.typed_name),
                ok_label: host.string(string_ids::IDS_MENU_OK),
                cancel_label: host.string(string_ids::IDS_MENU_CANCEL),
            },
            BuilderForm::Save => {
                let (files, selected) = files(&model.save_files);
                DialogSnapshot::Save {
                    title: host.string(string_ids::IDS_SAVE_AS),
                    name_label: host.string(string_ids::IDS_CIVILIZATION_NAME),
                    name: text(&model.typed_file),
                    files,
                    selected,
                    delete_label: host.string(string_ids::IDS_MENU_DELETE),
                    save_label: host.string(string_ids::IDS_SAVE),
                    cancel_label: host.string(string_ids::IDS_MENU_CANCEL),
                }
            }
            BuilderForm::Load => {
                let (files, selected) = files(&model.load_files);
                DialogSnapshot::Load {
                    title: host.string(string_ids::IDS_MENU_LOAD),
                    files,
                    selected,
                    delete_label: host.string(string_ids::IDS_MENU_DELETE),
                    load_label: host.string(string_ids::IDS_MENU_LOAD),
                    cancel_label: host.string(string_ids::IDS_MENU_CANCEL),
                }
            }
            BuilderForm::Builder => DialogSnapshot::None,
        }
    }

    pub fn form(&self) -> BuilderForm {
        match self {
            DialogSnapshot::None => BuilderForm::Builder,
            DialogSnapshot::Name { .. } => BuilderForm::Name,
            DialogSnapshot::Save { .. } => BuilderForm::Save,
            DialogSnapshot::Load { .. } => BuilderForm::Load,
        }
    }
}

/// Complete snapshot of the Civilization Builder and any active sub-dialog.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Snapshot {
    pub main: MainSnapshot,
    pub dialog: DialogSnapshot,
    /// Current toolkit scrollbar offsets (`EeUiListCall::DisplayLine`) for the four lists.
    pub scroll: ScrollOffsets,
}

impl Snapshot {
    #[cfg(not(target_os = "unknown"))]
    pub fn read(model: &CivBuilderForms, form: BuilderForm, host: &mut impl CivTexts) -> Self {
        let main = MainSnapshot::read(model, host);
        let dialog = DialogSnapshot::read(model, form, host);
        let scroll = ScrollOffsets {
            available: model.available.scroll,
            purchased: model.bought.scroll,
            save_files: if form == BuilderForm::Save { model.save_files.scroll } else { 0 },
            load_files: if form == BuilderForm::Load { model.load_files.scroll } else { 0 },
        };
        Snapshot { main, dialog, scroll }
    }
}

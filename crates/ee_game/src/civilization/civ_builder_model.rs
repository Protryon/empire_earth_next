//! The civilization builder's four forms as a model (docs/progress/iced-phase3-plan.md, "The pattern"): the builder
//! (7), its name dialog (15), its save dialog (16) and its load dialog (17) are model-backed, so the toolkit creates
//! none of them. What their controls held is [`CivBuilderForms`], which the builder (`civ_whole.rs`) reads and changes
//! directly.

use crate::civilization::civ_builder::{BuilderButton, OpenButtons};
use crate::civilization::civ_list::UpgradeLine;
use crate::civilization::civ_list_state::CivListBox;
use crate::civilization::civ_whole::*;
use crate::iced_ui::ScreenId;

/// The builder's forms.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuilderForm {
    Builder,
    Name,
    Save,
    Load,
}

impl BuilderForm {
    pub const fn screen(self) -> ScreenId {
        match self {
            Self::Builder => ScreenId::CivBuilder,
            Self::Name => ScreenId::CivName,
            Self::Save => ScreenId::CivSave,
            Self::Load => ScreenId::CivLoad,
        }
    }

    pub const fn of_screen(screen: ScreenId) -> Option<Self> {
        match screen {
            ScreenId::CivBuilder => Some(Self::Builder),
            ScreenId::CivName => Some(Self::Name),
            ScreenId::CivSave => Some(Self::Save),
            ScreenId::CivLoad => Some(Self::Load),
            _ => None,
        }
    }
}

/// The builder form's two upgrade lists.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpgradeList {
    Available,
    Bought,
}

/// The dialogs with a list of the saved civilization files.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileDialog {
    Save,
    Load,
}

impl FileDialog {
    pub const fn form(self) -> BuilderForm {
        match self {
            FileDialog::Save => BuilderForm::Save,
            FileDialog::Load => BuilderForm::Load,
        }
    }
}

/// The points on the builder's two labels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShownPoints {
    pub spent: i32,
    pub left: i32,
}

/// The builder form's music as its table row gives it (`dbuiforms`, `civbuilder_main_form`).
const BUILDER_MUSIC: &[u8] = b"none";

/// The four forms' controls' state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CivBuilderForms {
    /// Form 7's upgrade lists (203, 204).
    pub available: CivListBox<UpgradeLine>,
    pub bought: CivListBox<UpgradeLine>,
    /// The save and load dialogs' file lists (420, 425): `Users\default\Civilizations\*.civ`, the names without
    /// their extension, sorted.
    pub save_files: CivListBox<Vec<u8>>,
    pub load_files: CivListBox<Vec<u8>>,
    /// The builder's title: the civilization's name.
    pub title: Vec<u8>,
    /// Empty until the builder opens.
    pub points: Option<ShownPoints>,
    /// The name dialog's box and the save dialog's.
    pub typed_name: Vec<u8>,
    pub typed_file: Vec<u8>,
    /// What the builder shows of its buttons and points.
    pub shown: OpenButtons,
    /// What the builder shows when it opens, set before its push.
    pub open_buttons: Option<OpenButtons>,
    /// The builder form's music (its row's; the game clears it while the builder opens in game).
    pub music: Vec<u8>,
    /// What the builder keeps from one of its events to the next.
    pub state: CbState,
}

impl Default for CivBuilderForms {
    fn default() -> Self {
        CivBuilderForms {
            available: CivListBox::new(false),
            bought: CivListBox::new(false),
            save_files: CivListBox::default(),
            load_files: CivListBox::default(),
            title: Vec::new(),
            points: None,
            typed_name: Vec::new(),
            typed_file: Vec::new(),
            shown: OpenButtons { accept: true, exit: true, load: true, save: true, hide_points: false },
            open_buttons: None,
            music: BUILDER_MUSIC.to_vec(),
            state: CbState::default(),
        }
    }
}

impl CivBuilderForms {
    /// The upgrade list `which`.
    pub fn upgrades(&mut self, which: UpgradeList) -> &mut CivListBox<UpgradeLine> {
        match which {
            UpgradeList::Available => &mut self.available,
            UpgradeList::Bought => &mut self.bought,
        }
    }

    /// The dialog's file list.
    pub fn files(&mut self, dialog: FileDialog) -> &mut CivListBox<Vec<u8>> {
        match dialog {
            FileDialog::Save => &mut self.save_files,
            FileDialog::Load => &mut self.load_files,
        }
    }

    /// The text typed in a box.
    pub fn typed(&mut self, field: NameField) -> &mut Vec<u8> {
        match field {
            NameField::Civilization => &mut self.typed_name,
            NameField::File => &mut self.typed_file,
        }
    }

    pub fn show_button(&mut self, button: BuilderButton, shown: bool) {
        *match button {
            BuilderButton::Accept => &mut self.shown.accept,
            BuilderButton::Exit => &mut self.shown.exit,
            BuilderButton::Load => &mut self.shown.load,
            BuilderButton::Save => &mut self.shown.save,
        } = shown;
    }
}

/// The civilization files' names (`Users\default\Civilizations\*.civ` entries, `.civ` matched as the toolkit's file
/// list matched it) without their extension, sorted as the list inserts them (case folded, stable).
pub fn civilization_file_lines(mut names: Vec<Vec<u8>>) -> Vec<Vec<u8>> {
    names.retain(|n| n.len() >= 4 && &n[n.len() - 4..] == b".civ");
    let mut lines: Vec<Vec<u8>> = names.into_iter().map(|n| n[..n.len() - 4].to_vec()).collect();
    lines.sort_by(|l, r| crate::civilization::civ_list::compare_no_case(l, r));
    lines
}

#[cfg(test)]
#[path = "civ_builder_model_tests.rs"]
mod tests;

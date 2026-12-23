//! The civilization builder's four forms as a model (docs/progress/iced-phase3-plan.md, "The pattern"): the builder
//! (7), its name dialog (15), its save dialog (16) and its load dialog (17) are model-backed, so the toolkit creates
//! none of them. What their controls held is [`CivBuilderForms`]: the two upgrade lists (control ids 203 and 204,
//! [`UpgradeList`]), the two file lists ([`FileDialog`]), the labels' and the edit boxes' texts, the controls' display
//! modes, the forms' open and close events and the builder's music. The builder (`civ_whole.rs`) reads and changes them
//! directly; a form is named by its id.

use std::collections::{BTreeMap, BTreeSet};

use crate::civilization::civ_builder::OpenButtons;
use crate::civilization::civ_list_state::CivListBox;
use crate::civilization::civ_whole::*;

/// The builder's forms.
pub const BUILDER_FORMS: [i64; 4] = [FORM_BUILDER, FORM_NAME, FORM_SAVE, FORM_LOAD];

/// Whether `form` (an id) is one of the builder's forms.
pub fn is_builder_form(form: i64) -> bool {
    BUILDER_FORMS.contains(&form)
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
    /// Its form's id.
    pub const fn form(self) -> i64 {
        match self {
            FileDialog::Save => FORM_SAVE,
            FileDialog::Load => FORM_LOAD,
        }
    }

    /// The dialog whose form is `form`.
    pub fn of_form(form: i64) -> Option<Self> {
        [FileDialog::Save, FileDialog::Load].into_iter().find(|dialog| dialog.form() == form)
    }
}

/// The forms' text labels (`dbuicontrols` types 15 and 20) and edit boxes (type 8), by (form, control id).
const LABELS: [(i64, i64); 13] = [
    (FORM_BUILDER, CTL_NAME_TITLE),
    (FORM_BUILDER, 199),
    (FORM_BUILDER, 200),
    (FORM_BUILDER, 201),
    (FORM_BUILDER, 202),
    (FORM_BUILDER, 205),
    (FORM_BUILDER, CTL_POINTS_SPENT),
    (FORM_BUILDER, CTL_POINTS_LEFT_LABEL),
    (FORM_BUILDER, CTL_POINTS_LEFT),
    (FORM_NAME, 409),
    (FORM_SAVE, 419),
    (FORM_SAVE, 563),
    (FORM_LOAD, 424),
];
const EDITS: [(i64, i64); 2] = [(FORM_NAME, CTL_NEW_NAME), (FORM_SAVE, CTL_SAVE_NAME)];
/// The controls hidden by their table rows (`mIsVisible` 0): the new civilization button, the add and remove
/// buttons.
const HIDDEN_AT_FIRST: [(i64, i64); 3] = [(FORM_BUILDER, 197), (FORM_BUILDER, 207), (FORM_BUILDER, 208)];

/// The builder form's music as its table row gives it (`dbuiforms`, `civbuilder_main_form`).
const BUILDER_MUSIC: &[u8] = b"none";

/// The four forms' controls' state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CivBuilderForms {
    /// Form 7's upgrade lists (203, 204).
    pub available: CivListBox,
    pub bought: CivListBox,
    /// The save and load dialogs' file lists (420, 425): `Users\default\Civilizations\*.civ`, the names without
    /// their extension, sorted.
    pub save_files: CivListBox,
    pub load_files: CivListBox,
    pub labels: BTreeMap<(i64, i64), Vec<u8>>,
    pub edits: BTreeMap<(i64, i64), Vec<u8>>,
    /// The hidden controls (display mode hidden), by (form, control id).
    pub hidden: BTreeSet<(i64, i64)>,
    /// What the builder shows when it opens, set before its push.
    pub open_buttons: Option<OpenButtons>,
    /// The edit box last selected for typing (`SelectText` and the form's tab stop).
    pub focus: Option<(i64, i64)>,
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
            labels: BTreeMap::new(),
            edits: BTreeMap::new(),
            hidden: HIDDEN_AT_FIRST.into_iter().collect(),
            open_buttons: None,
            focus: None,
            music: BUILDER_MUSIC.to_vec(),
            state: CbState::default(),
        }
    }
}

impl CivBuilderForms {
    /// The upgrade list `which`.
    pub fn upgrades(&mut self, which: UpgradeList) -> &mut CivListBox {
        match which {
            UpgradeList::Available => &mut self.available,
            UpgradeList::Bought => &mut self.bought,
        }
    }

    /// The dialog's file list.
    pub fn files(&mut self, dialog: FileDialog) -> &mut CivListBox {
        match dialog {
            FileDialog::Save => &mut self.save_files,
            FileDialog::Load => &mut self.load_files,
        }
    }

    /// The upgrade list named `list` (its control id), if it is one.
    pub fn upgrade_list(&mut self, list: usize) -> Option<&mut CivListBox> {
        match list as i64 {
            LIST_AVAILABLE => Some(&mut self.available),
            LIST_BOUGHT => Some(&mut self.bought),
            _ => None,
        }
    }

    /// The file list of dialog `form` (its control `control`), if it has it.
    pub fn file_list(&mut self, form: i64, control: i64) -> Option<&mut CivListBox> {
        match (form, control) {
            (FORM_SAVE, CTL_SAVE_LIST) => Some(&mut self.save_files),
            (FORM_LOAD, CTL_LOAD_LIST) => Some(&mut self.load_files),
            _ => None,
        }
    }

    /// A scrollable list identified by its form and control.
    pub fn list(&mut self, form: i64, control: i64) -> Option<&mut CivListBox> {
        if form == FORM_BUILDER {
            self.upgrade_list(control as usize)
        } else {
            self.file_list(form, control)
        }
    }

    /// Edits from iced and from the builder's events target the same two text boxes; whether it is one of them.
    pub fn set_edit_text(&mut self, form: i64, control: i64, text: &[u8]) -> bool {
        let found = EDITS.contains(&(form, control));
        if found {
            self.edits.insert((form, control), text.to_vec());
        }
        found
    }

    /// A text label's text; whether the control is one.
    pub fn set_label(&mut self, form: i64, control: i64, text: &[u8]) -> bool {
        let found = LABELS.contains(&(form, control));
        if found {
            self.labels.insert((form, control), text.to_vec());
        }
        found
    }

    /// Whether the control `control` (an id) of `form` is shown.
    pub fn is_shown(&self, form: i64, control: i64) -> bool {
        !self.hidden.contains(&(form, control))
    }

    /// The control `control` (an id) of `form` shown or hidden.
    pub fn set_shown(&mut self, form: i64, control: i64, shown: bool) {
        if shown {
            self.hidden.remove(&(form, control));
        } else {
            self.hidden.insert((form, control));
        }
    }

    /// A label's or an edit box's text (empty until set).
    pub fn text(&self, form: i64, control: i64) -> Vec<u8> {
        let key = (form, control);
        self.labels.get(&key).or_else(|| self.edits.get(&key)).cloned().unwrap_or_default()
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

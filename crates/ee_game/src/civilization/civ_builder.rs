//! The civilization builder's events whole: the original `EECBUIEvents.cpp` (the builder form's and its load, save
//! and name dialogs' 18 control events) and the builder form's open and close events (`EEUIECBShowOrHideButtons`,
//! `EEUIECBCleanUp`, out of `EECBCivilizationFiles.cpp`), over a host ([`CivBuilderHost`]) whose calls are each one of
//! the builder's helpers (`civ_whole.rs`' `CivBuilder*`). The one state of the original unit, whether the next accepted
//! name change is the first one, is a [`CivBuilder`] record here.

use crate::civilization::civ_builder_model::{FileDialog, UpgradeList};
use crate::civilization::civ_whole::{NameField, CTL_ACCEPT, FORM_LOAD};
use crate::menu::menu_event::screen_events;

screen_events! {
    /// An event of a control of the builder or of its load, save or name dialog.
    pub enum CivBuilderEvent {
        ShowChangeName = 0x0701,
        AcceptChangeName = 0x0702,
        ShowLoad = 0x0703,
        AcceptLoad = 0x0704,
        ShowSave = 0x0705,
        CancelSave = 0x0706,
        CancelLoad = 0x0707,
        CancelName = 0x0708,
        AcceptSave = 0x0709,
        SaveNameSelected = 0x070a,
        PurchasedSelected = 0x070b,
        PotentialSelected = 0x070c,
        Purchase = 0x070d,
        Returned = 0x070e,
        UpdateControls = 0x070f,
        CancelChanges = 0x0710,
        AcceptChanges = 0x0711,
        /// The load and save dialogs' delete buttons.
        Delete = 0x0712,
    }
}

const ERROR_NOT_FOUND: i32 = 3;
const ERROR_NOT_ALLOWED: i32 = 0xd;

/// The builder form's buttons that its open event shows or hides.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuilderButton {
    Accept,
    Exit,
    Load,
    Save,
}

impl BuilderButton {
    /// Its control on the builder form.
    pub const fn control(self) -> i64 {
        match self {
            Self::Accept => CTL_ACCEPT,
            Self::Exit => 212,
            Self::Load => 198,
            Self::Save => 211,
        }
    }
}

/// What the builder shows when it opens.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OpenButtons {
    pub accept: bool,
    pub exit: bool,
    pub load: bool,
    pub save: bool,
    pub hide_points: bool,
}

/// Why a file list names no file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoFile {
    /// The event's form does not have that list.
    NoList,
    NoSelection,
}

/// The builder's helpers (`CivBuilder*`), on the event's form. An `i32` is the helper's result code, 0 for success.
pub trait CivBuilderHost {
    /// The event's form's id.
    fn form(&self) -> i64;
    fn is_multiplayer(&mut self) -> bool;
    fn show_name_dialog(&mut self, sim_world: &mut ee_sim::World) -> i32;
    /// `CivBuilderGetTypedName`, `CivBuilderGetTypedFileName`.
    fn typed_name(&mut self, field: NameField) -> Result<Vec<u8>, i32>;
    fn accept_name(&mut self) -> i32;
    /// The builder closed, the edits applied when `apply`.
    fn close(&mut self, apply: bool, sim_world: &mut ee_sim::World) -> i32;
    fn save_as(&mut self, sim_world: &mut ee_sim::World) -> i32;
    fn show_load(&mut self, sim_world: &mut ee_sim::World) -> i32;
    fn show_save(&mut self, sim_world: &mut ee_sim::World) -> i32;
    /// The file selected in the load dialog's list (`CivBuilderGetLoadFileList`), or in the event's form's save list.
    fn selected_file(&mut self, dialog: FileDialog) -> Result<Vec<u8>, NoFile>;
    /// The builder's title set to the edited civilization's name.
    fn set_name_from_civilization(&mut self) -> i32;
    fn close_form(&mut self) -> i32;
    fn is_unchanged(&mut self, sim_world: &ee_sim::World) -> bool;
    fn save_name_selected(&mut self) -> i32;
    fn can_change(&mut self, sim_world: &ee_sim::World) -> bool;
    /// `CivBuilderResetAvailableSelection`, `CivBuilderResetBoughtSelection`.
    fn reset_selection(&mut self, list: UpgradeList) -> i32;
    /// Whether the upgrade lists are read-only (gB565566).
    fn is_locked(&mut self) -> bool;
    /// The selected available upgrade bought.
    fn buy(&mut self, sim_world: &ee_sim::World) -> i32;
    /// The selected bought upgrade returned.
    fn return_upgrade(&mut self, sim_world: &ee_sim::World) -> i32;
    fn points_left(&mut self) -> u32;
    fn ask_accept(&mut self) -> i32;
    fn accept_changes(&mut self, sim_world: &mut ee_sim::World);
    fn ask_delete(&mut self) -> i32;
    /// The edited civilization deleted.
    fn clean_up(&mut self);
    fn show_button(&mut self, button: BuilderButton, shown: bool);
    /// The points left shown, or hidden with the accept button.
    fn show_points(&mut self, shown: bool);
    /// Whether the next accepted name is an unchanged civilization's save, set to `on` -> what it was.
    fn set_naming_a_save(&mut self, on: bool) -> bool;
    /// `CivBuilderSetCivilizationName`: the edited civilization's name.
    fn set_civilization_name(&mut self, name: &[u8]);
    /// `CivBuilderSetName`: the builder's title.
    fn set_name(&mut self, name: &[u8]) -> i32;
    fn load_civilization(&mut self, file: &[u8], sim_world: &mut ee_sim::World) -> i32;
}

/// `EEUIECBAcceptChangeName`: the typed name the civilization's, the edits applied and the builder closed; after an
/// unchanged civilization's save the file saved instead.
fn accept_change_name<H: CivBuilderHost>(h: &mut H, sim_world: &mut ee_sim::World) -> i32 {
    let name = match h.typed_name(NameField::Civilization) {
        Ok(name) => name,
        Err(error) => return error,
    };
    h.set_civilization_name(&name);
    let r = h.accept_name();
    if r != 0 {
        return r;
    }
    if h.set_naming_a_save(false) {
        h.save_as(sim_world)
    } else {
        h.close(true, sim_world)
    }
}

/// `EEUIECBAcceptLoadCivilization`: the load list's selected file loaded, its name shown, the dialog closed.
fn accept_load<H: CivBuilderHost>(h: &mut H, sim_world: &mut ee_sim::World) -> i32 {
    let file = match h.selected_file(FileDialog::Load) {
        Ok(file) => file,
        Err(NoFile::NoList) => return ERROR_NOT_FOUND,
        Err(NoFile::NoSelection) => return ERROR_NOT_ALLOWED,
    };
    let mut r = h.load_civilization(&file, sim_world);
    if r == 0 {
        r = h.set_name_from_civilization();
        if r == 0 {
            r = h.close_form();
        }
    }
    r
}

/// `EEUIECBAcceptSaveCivilization`: the civilization saved; an unchanged one first takes the typed file name as its
/// name.
fn accept_save<H: CivBuilderHost>(h: &mut H, sim_world: &mut ee_sim::World) -> i32 {
    if !h.is_unchanged(sim_world) {
        return h.save_as(sim_world);
    }
    let name = match h.typed_name(NameField::File) {
        Ok(name) => name,
        Err(error) => return error,
    };
    h.set_civilization_name(&name);
    let r = h.set_name(&name);
    h.set_naming_a_save(true);
    if r == 0 {
        h.save_as(sim_world)
    } else {
        r
    }
}

/// The builder opened: its accept, exit, load and save buttons and the points left shown or hidden.
pub fn opened<H: CivBuilderHost>(h: &mut H, shown: OpenButtons) {
    h.show_button(BuilderButton::Accept, shown.accept);
    h.show_button(BuilderButton::Exit, shown.exit);
    h.show_button(BuilderButton::Load, shown.load);
    h.show_button(BuilderButton::Save, shown.save);
    // the forms outlive a session: points hidden in the scenario editor come back in a game
    h.show_points(!shown.hide_points);
}

/// `EEUIECBAcceptChanges`: in multiplayer with points left over the player is asked first.
fn accept_changes<H: CivBuilderHost>(h: &mut H, sim_world: &mut ee_sim::World) -> i32 {
    let can_change = h.can_change(sim_world);
    if h.is_multiplayer() && can_change && h.points_left() > 0 {
        h.ask_accept()
    } else {
        h.accept_changes(sim_world);
        0
    }
}

/// `EEUIECBDelete`: the load or save dialog's selected file, when there is one, deleted if the player says so.
fn delete<H: CivBuilderHost>(h: &mut H) -> i32 {
    let dialog = if h.form() == FORM_LOAD { FileDialog::Load } else { FileDialog::Save };
    if h.selected_file(dialog).is_ok() {
        h.ask_delete()
    } else {
        0
    }
}

/// Runs one of the builder's events -> its result code, 0 for success.
pub fn dispatch<H: CivBuilderHost>(h: &mut H, event: CivBuilderEvent, sim_world: &mut ee_sim::World) -> i32 {
    use CivBuilderEvent as E;
    match event {
        E::ShowChangeName => h.show_name_dialog(sim_world),
        E::AcceptChangeName => accept_change_name(h, sim_world),
        E::ShowLoad => h.show_load(sim_world),
        E::AcceptLoad => accept_load(h, sim_world),
        E::ShowSave => h.show_save(sim_world),
        E::CancelSave | E::CancelLoad | E::CancelName => h.close_form(),
        E::AcceptSave => accept_save(h, sim_world),
        E::SaveNameSelected => h.save_name_selected(),
        E::PurchasedSelected if h.can_change(sim_world) => h.reset_selection(UpgradeList::Available),
        E::PotentialSelected => h.reset_selection(UpgradeList::Bought),
        E::Purchase if !h.is_locked() => h.buy(sim_world),
        E::Returned if !h.is_locked() => h.return_upgrade(sim_world),
        E::PurchasedSelected | E::Purchase | E::Returned | E::UpdateControls => 0,
        E::CancelChanges => h.close(false, sim_world),
        E::AcceptChanges => accept_changes(h, sim_world),
        E::Delete => delete(h),
    }
}

#[cfg(test)]
mod golden;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn events() {
        assert_eq!(CivBuilderEvent::from_number(0x0701), Some(CivBuilderEvent::ShowChangeName));
        assert_eq!(CivBuilderEvent::from_number(0x0712), Some(CivBuilderEvent::Delete));
        for number in [0x0700, 0x0713, 0x0714, 0x0720, 0x0740] {
            assert_eq!(CivBuilderEvent::from_number(number), None);
        }
    }
}

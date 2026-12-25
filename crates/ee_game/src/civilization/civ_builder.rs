//! The civilization builder's events whole: the original `EECBUIEvents.cpp` (the builder form's and its load, save
//! and name dialogs' 18 control events) and the builder form's open and close events (`EEUIECBShowOrHideButtons`,
//! `EEUIECBCleanUp`, out of `EECBCivilizationFiles.cpp`), over a host ([`CivBuilderHost`]) whose calls are each one of
//! the builder's helpers (`civ_whole.rs`' `CivBuilder*`).

use crate::civilization::civ_builder_model::{BuilderForm, FileDialog, UpgradeList};
use crate::civilization::civ_whole::NameField;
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

/// A failed builder command. A file error retains the reason returned by the loader.
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum BuilderError {
    NotFound,
    NotAllowed,
    ReservedName,
    MissingText,
    Pause,
    File(ee_base::fs::Error),
    /// Status drawn by the original event driver for an injected helper failure.
    #[cfg(test)]
    Recorded(i32),
}

pub type BuilderResult<T = ()> = Result<T, BuilderError>;

/// The buttons that the builder shows or hides when it opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuilderButton {
    Accept,
    Exit,
    Load,
    Save,
}

/// What the builder shows of its buttons and the points left.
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

/// The builder's helpers (`CivBuilder*`), on the event's form.
pub trait CivBuilderHost {
    /// The event's form.
    fn form(&self) -> BuilderForm;
    fn is_multiplayer(&mut self) -> bool;
    fn show_name_dialog(&mut self, sim_world: &mut ee_sim::World) -> BuilderResult;
    /// `CivBuilderGetTypedName`, `CivBuilderGetTypedFileName`.
    fn typed_name(&mut self, field: NameField) -> BuilderResult<Vec<u8>>;
    fn accept_name(&mut self) -> BuilderResult;
    /// The builder closed, the edits applied when `apply`.
    fn close(&mut self, apply: bool, sim_world: &mut ee_sim::World) -> BuilderResult;
    fn save_as(&mut self, sim_world: &mut ee_sim::World) -> BuilderResult;
    fn show_load(&mut self, sim_world: &mut ee_sim::World) -> BuilderResult;
    fn show_save(&mut self, sim_world: &mut ee_sim::World) -> BuilderResult;
    /// The file selected in the load dialog's list (`CivBuilderGetLoadFileList`), or in the event's form's save list.
    fn selected_file(&mut self, dialog: FileDialog) -> Result<Vec<u8>, NoFile>;
    /// The builder's title set to the edited civilization's name.
    fn set_name_from_civilization(&mut self) -> BuilderResult;
    fn close_form(&mut self) -> BuilderResult;
    fn is_unchanged(&mut self, sim_world: &ee_sim::World) -> bool;
    fn save_name_selected(&mut self) -> BuilderResult;
    fn can_change(&mut self, sim_world: &ee_sim::World) -> bool;
    /// `CivBuilderResetAvailableSelection`, `CivBuilderResetBoughtSelection`.
    fn reset_selection(&mut self, list: UpgradeList) -> BuilderResult;
    /// Whether the upgrade lists are read-only (gB565566).
    fn is_locked(&mut self) -> bool;
    /// The selected available upgrade bought.
    fn buy(&mut self, sim_world: &ee_sim::World) -> BuilderResult;
    /// The selected bought upgrade returned.
    fn return_upgrade(&mut self, sim_world: &ee_sim::World) -> BuilderResult;
    fn points_left(&mut self) -> u32;
    fn ask_accept(&mut self) -> BuilderResult;
    fn accept_changes(&mut self, sim_world: &mut ee_sim::World);
    fn ask_delete(&mut self, dialog: FileDialog) -> BuilderResult;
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
    fn set_name(&mut self, name: &[u8]) -> BuilderResult;
    fn load_civilization(&mut self, file: &[u8], sim_world: &mut ee_sim::World) -> BuilderResult;
}

/// `EEUIECBAcceptChangeName`: the typed name the civilization's, the edits applied and the builder closed; after an
/// unchanged civilization's save the file saved instead.
fn accept_change_name<H: CivBuilderHost>(h: &mut H, sim_world: &mut ee_sim::World) -> BuilderResult {
    let name = h.typed_name(NameField::Civilization)?;
    h.set_civilization_name(&name);
    h.accept_name()?;
    if h.set_naming_a_save(false) {
        h.save_as(sim_world)
    } else {
        h.close(true, sim_world)
    }
}

/// `EEUIECBAcceptLoadCivilization`: the load list's selected file loaded, its name shown, the dialog closed.
fn accept_load<H: CivBuilderHost>(h: &mut H, sim_world: &mut ee_sim::World) -> BuilderResult {
    let file = h.selected_file(FileDialog::Load).map_err(|reason| match reason {
        NoFile::NoList => BuilderError::NotFound,
        NoFile::NoSelection => BuilderError::NotAllowed,
    })?;
    h.load_civilization(&file, sim_world)?;
    h.set_name_from_civilization()?;
    h.close_form()
}

/// `EEUIECBAcceptSaveCivilization`: the civilization saved; an unchanged one first takes the typed file name as its
/// name.
fn accept_save<H: CivBuilderHost>(h: &mut H, sim_world: &mut ee_sim::World) -> BuilderResult {
    if !h.is_unchanged(sim_world) {
        return h.save_as(sim_world);
    }
    let name = h.typed_name(NameField::File)?;
    h.set_civilization_name(&name);
    let title = h.set_name(&name);
    // Even a failed title update leaves the next accepted name in save mode.
    h.set_naming_a_save(true);
    title?;
    h.save_as(sim_world)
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
fn accept_changes<H: CivBuilderHost>(h: &mut H, sim_world: &mut ee_sim::World) -> BuilderResult {
    let can_change = h.can_change(sim_world);
    if h.is_multiplayer() && can_change && h.points_left() > 0 {
        h.ask_accept()
    } else {
        h.accept_changes(sim_world);
        Ok(())
    }
}

/// `EEUIECBDelete`: the load or save dialog's selected file, when there is one, deleted if the player says so.
fn delete<H: CivBuilderHost>(h: &mut H) -> BuilderResult {
    let dialog = if h.form() == BuilderForm::Load { FileDialog::Load } else { FileDialog::Save };
    if h.selected_file(dialog).is_ok() {
        h.ask_delete(dialog)
    } else {
        Ok(())
    }
}

/// Run one builder event, stopping at the first failed step.
pub fn dispatch<H: CivBuilderHost>(h: &mut H, event: CivBuilderEvent, sim_world: &mut ee_sim::World) -> BuilderResult {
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
        E::PurchasedSelected | E::Purchase | E::Returned | E::UpdateControls => Ok(()),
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

//! The civilization builder's events whole: the original `EECBUIEvents.cpp` (the builder form's and its load, save
//! and name dialogs' 18 control events) and the builder form's open and close events (`EEUIECBShowOrHideButtons`,
//! `EEUIECBCleanUp`, out of `EECBCivilizationFiles.cpp`), over a host ([`CivBuilderHost`]) whose calls are each one of
//! the builder's helpers (`civ_whole.rs`' `CivBuilder*`). The one state of the original unit, whether the next accepted
//! name change is the first one, is a [`CivBuilder`] record here.

use std::sync::Mutex;

use crate::civilization::civ_builder_model::{FileDialog, UpgradeList};
use crate::civilization::civ_whole::{NameField, CTL_ACCEPT, FORM_LOAD};

// ---- the events (EEScreenEvent::mEvent; the builder is form 7)

pub const EE_SCREENS_CB_SHOW_CHANGE_NAME: u32 = 0x0701;
pub const EE_SCREENS_CB_ACCEPT_CHANGE_NAME: u32 = 0x0702;
pub const EE_SCREENS_CB_SHOW_LOAD: u32 = 0x0703;
pub const EE_SCREENS_CB_ACCEPT_LOAD: u32 = 0x0704;
pub const EE_SCREENS_CB_SHOW_SAVE: u32 = 0x0705;
/// The save, load and name dialogs' cancel buttons (one body in the original, three classes).
pub const EE_SCREENS_CB_CANCEL_SAVE: u32 = 0x0706;
pub const EE_SCREENS_CB_CANCEL_LOAD: u32 = 0x0707;
pub const EE_SCREENS_CB_CANCEL_NAME: u32 = 0x0708;
pub const EE_SCREENS_CB_ACCEPT_SAVE: u32 = 0x0709;
pub const EE_SCREENS_CB_SAVE_NAME_SELECTED: u32 = 0x070a;
pub const EE_SCREENS_CB_PURCHASED_SELECTED: u32 = 0x070b;
pub const EE_SCREENS_CB_POTENTIAL_SELECTED: u32 = 0x070c;
pub const EE_SCREENS_CB_PURCHASE: u32 = 0x070d;
pub const EE_SCREENS_CB_RETURNED: u32 = 0x070e;
pub const EE_SCREENS_CB_UPDATE_CONTROLS: u32 = 0x070f;
pub const EE_SCREENS_CB_CANCEL_CHANGES: u32 = 0x0710;
pub const EE_SCREENS_CB_ACCEPT_CHANGES: u32 = 0x0711;
/// The load and save dialogs' delete buttons.
pub const EE_SCREENS_CB_DELETE: u32 = 0x0712;
/// The builder form's close event: the edited civilization deleted.
pub const EE_SCREENS_CB_CLEAN_UP: u32 = 0x0713;
/// The builder form's open event: this code plus its five flags (bit 0 the accept button shown, 1 exit, 2 load,
/// 3 save, 4 the points hidden).
pub const EE_SCREENS_CB_BUTTONS: u32 = 0x0720;

pub fn is_civ_builder_event(event: u32) -> bool {
    (EE_SCREENS_CB_SHOW_CHANGE_NAME..=EE_SCREENS_CB_CLEAN_UP).contains(&event)
        || (EE_SCREENS_CB_BUTTONS..EE_SCREENS_CB_BUTTONS + 32).contains(&event)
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
    /// In the order of the open event's flags 0..3.
    const ALL: [Self; 4] = [Self::Accept, Self::Exit, Self::Load, Self::Save];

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

/// Why a file list names no file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoFile {
    /// The event's form does not have that list.
    NoList,
    NoSelection,
}

/// The builder's events' state: whether the next accepted name change is the first one (the original's file static,
/// initially true).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CivBuilder {
    pub first_change: bool,
}

impl CivBuilder {
    pub const fn new() -> Self {
        Self { first_change: true }
    }
}

impl Default for CivBuilder {
    fn default() -> Self {
        Self::new()
    }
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
    fn hide_points(&mut self);
    /// `CivBuilderSetCivilizationName`: the edited civilization's name.
    fn set_civilization_name(&mut self, name: &[u8]);
    /// `CivBuilderSetName`: the builder's title.
    fn set_name(&mut self, name: &[u8]) -> i32;
    fn load_civilization(&mut self, file: &[u8], sim_world: &mut ee_sim::World) -> i32;
}

/// `EEUIECBAcceptChangeName`: the typed name the civilization's, the edits applied and the builder closed; after an
/// unchanged civilization's save (the flag cleared) the file saved instead and the flag set again.
fn accept_change_name<H: CivBuilderHost>(h: &mut H, state: &Mutex<CivBuilder>, sim_world: &mut ee_sim::World) -> i32 {
    let name = match h.typed_name(NameField::Civilization) {
        Ok(name) => name,
        Err(error) => return error,
    };
    h.set_civilization_name(&name);
    let r = h.accept_name();
    if r != 0 {
        return r;
    }
    let first = state.lock().unwrap().first_change;
    if first {
        h.close(true, sim_world)
    } else {
        let r = h.save_as(sim_world);
        state.lock().unwrap().first_change = true;
        r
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
/// name (the first-change flag cleared).
fn accept_save<H: CivBuilderHost>(h: &mut H, state: &Mutex<CivBuilder>, sim_world: &mut ee_sim::World) -> i32 {
    if !h.is_unchanged(sim_world) {
        return h.save_as(sim_world);
    }
    let name = match h.typed_name(NameField::File) {
        Ok(name) => name,
        Err(error) => return error,
    };
    h.set_civilization_name(&name);
    let r = h.set_name(&name);
    state.lock().unwrap().first_change = false;
    if r == 0 {
        h.save_as(sim_world)
    } else {
        r
    }
}

/// `EEUIECBShowOrHideButtons`: the builder's accept, exit, load and save buttons shown or hidden, the points
/// hidden with the fifth flag.
fn show_or_hide_buttons<H: CivBuilderHost>(h: &mut H, flags: u32) {
    for (bit, button) in BuilderButton::ALL.into_iter().enumerate() {
        h.show_button(button, flags >> bit & 1 != 0);
    }
    if flags & 0x10 != 0 {
        h.hide_points();
    }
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

/// One of the builder's events; `None` for another form's, else its `ProcessEvent` result.
pub fn dispatch<H: CivBuilderHost>(
    h: &mut H,
    state: &Mutex<CivBuilder>,
    event: u32,
    sim_world: &mut ee_sim::World,
) -> Option<i32> {
    if !is_civ_builder_event(event) {
        return None;
    }
    Some(match event {
        EE_SCREENS_CB_SHOW_CHANGE_NAME => h.show_name_dialog(sim_world),
        EE_SCREENS_CB_ACCEPT_CHANGE_NAME => accept_change_name(h, state, sim_world),
        EE_SCREENS_CB_SHOW_LOAD => h.show_load(sim_world),
        EE_SCREENS_CB_ACCEPT_LOAD => accept_load(h, sim_world),
        EE_SCREENS_CB_SHOW_SAVE => h.show_save(sim_world),
        EE_SCREENS_CB_CANCEL_SAVE | EE_SCREENS_CB_CANCEL_LOAD | EE_SCREENS_CB_CANCEL_NAME => h.close_form(),
        EE_SCREENS_CB_ACCEPT_SAVE => accept_save(h, state, sim_world),
        EE_SCREENS_CB_SAVE_NAME_SELECTED => h.save_name_selected(),
        EE_SCREENS_CB_PURCHASED_SELECTED if h.can_change(sim_world) => h.reset_selection(UpgradeList::Available),
        EE_SCREENS_CB_POTENTIAL_SELECTED => h.reset_selection(UpgradeList::Bought),
        EE_SCREENS_CB_PURCHASE if !h.is_locked() => h.buy(sim_world),
        EE_SCREENS_CB_RETURNED if !h.is_locked() => h.return_upgrade(sim_world),
        EE_SCREENS_CB_PURCHASED_SELECTED
        | EE_SCREENS_CB_PURCHASE
        | EE_SCREENS_CB_RETURNED
        | EE_SCREENS_CB_UPDATE_CONTROLS => 0,
        EE_SCREENS_CB_CANCEL_CHANGES => h.close(false, sim_world),
        EE_SCREENS_CB_ACCEPT_CHANGES => accept_changes(h, sim_world),
        EE_SCREENS_CB_DELETE => delete(h),
        EE_SCREENS_CB_CLEAN_UP => {
            h.clean_up();
            0
        }
        _ => {
            show_or_hide_buttons(h, event - EE_SCREENS_CB_BUTTONS);
            0
        }
    })
}

#[cfg(test)]
mod golden;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn events() {
        assert!(is_civ_builder_event(EE_SCREENS_CB_SHOW_CHANGE_NAME) && is_civ_builder_event(EE_SCREENS_CB_CLEAN_UP));
        assert!(is_civ_builder_event(EE_SCREENS_CB_BUTTONS) && is_civ_builder_event(EE_SCREENS_CB_BUTTONS + 31));
        assert!(!is_civ_builder_event(0x0700) && !is_civ_builder_event(0x0714) && !is_civ_builder_event(0x0740));
        assert!(CivBuilder::default().first_change);
    }
}

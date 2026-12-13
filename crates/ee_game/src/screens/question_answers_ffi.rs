//! Dialog callbacks dispatch to their own screen. Overwrite requests carry the
//! pending save itself so only the selected answer can submit it.

use core::ffi::c_void;

use crate::screens::campaign_editor::*;
use crate::screens::dialog::request::{PendingSave, SaveSlot};
use crate::screens::lobby_form::{EE_SCREENS_LE_BOOT_NO, EE_SCREENS_LE_BOOT_YES};
use crate::screens::main_game_options::*;
use crate::screens::menus_ffi::Form;
use crate::screens::save_load::EE_SCREENS_SL_SAVED;

pub(crate) static SAVE: SaveSlot = SaveSlot::new();

/// Each queue takes the producer's reference before the save screen advances.
pub(crate) fn submit_save(save: PendingSave) {
    match save {
        PendingSave::Message(message) => super::es_direct::save_send_wait(message),
        PendingSave::Action(action) => super::actions_ffi::post_owned(action),
    }
    super::save_load_ffi::dispatch(&mut Form(core::ptr::null_mut(), core::ptr::null_mut()), EE_SCREENS_SL_SAVED);
}

pub(crate) type Answer = unsafe extern "C" fn(*mut c_void);

/// The tables (`EE_SCREENS_QA_*`): the in-game options' yeses, the campaign
/// editor's yeses and noes (by its question index), the boot question's yes and no.
pub const EE_SCREENS_QA_GO_YES: u32 = 1;
pub const EE_SCREENS_QA_CE_YES: u32 = 2;
pub const EE_SCREENS_QA_CE_NO: u32 = 3;
pub const EE_SCREENS_QA_BOOT: u32 = 4;
/// The scenario editor's: the text export's and import's answers (`EESEExportTextAnswer`, `EESEImportTextAnswer`), the
/// exit question's save and exit without saving.
pub const EE_SCREENS_QA_SEIA: u32 = 5;
pub const EE_SCREENS_QA_SE_EXIT: u32 = 6;

macro_rules! answers {
    ($($name:ident => $event:expr, $dispatch:ident;)*) => {
        $(
            extern "C" fn $name(form: *mut c_void) {
                $dispatch(form as usize, $event);
            }
        )*
    };
}

fn options(_: usize, event: u32) {
    let _ = super::main_game_options_ffi::dispatch(&mut Form(core::ptr::null_mut(), core::ptr::null_mut()), event);
}

fn campaign(_: usize, event: u32) {
    let _ = super::campaign_editor_ffi::dispatch(event);
}

fn scenario(form: usize, event: u32) {
    let _ = super::scenario_editor_ffi::dispatch(form, event);
}

answers! {
    go_resign => EE_SCREENS_GO_RESIGN_YES, options;
    go_restart => EE_SCREENS_GO_RESTART_YES, options;
    go_to_editor => EE_SCREENS_GO_RETURN_TO_EDITOR_YES, options;
    go_exit => EE_SCREENS_GO_EXIT_YES, options;
    ce_save_before_open => EE_SCREENS_CE_SAVE_BEFORE_OPEN, campaign;
    ce_discard_before_open => EE_SCREENS_CE_DISCARD_BEFORE_OPEN, campaign;
    ce_save_before_new => EE_SCREENS_CE_SAVE_BEFORE_NEW, campaign;
    ce_discard_before_new => EE_SCREENS_CE_DISCARD_BEFORE_NEW, campaign;
    ce_save_before_main => EE_SCREENS_CE_SAVE_BEFORE_MAIN, campaign;
    ce_show_main => EE_SCREENS_CE_SHOW_MAIN, campaign;
    ce_save_before_editor => EE_SCREENS_CE_SAVE_BEFORE_EDITOR, campaign;
    ce_show_editor => EE_SCREENS_CE_SHOW_EDITOR, campaign;
    ce_delete_yes => EE_SCREENS_CE_DELETE_YES, campaign;
    se_save_before_exit => crate::screens::scenario_editor::EE_SCREENS_SE_SAVE_BEFORE_EXIT, scenario;
    se_exit_without_saving => crate::screens::scenario_editor::EE_SCREENS_SE_EXIT_WITHOUT_SAVING, scenario;
}

unsafe extern "C" fn seia_export(spec: *mut c_void) {
    crate::screens::editor_selt_ffi::ee_screens_seia_answer(spec, false);
}

unsafe extern "C" fn seia_import(info: *mut c_void) {
    crate::screens::editor_selt_ffi::ee_screens_seia_answer(info, true);
}

unsafe extern "C" fn boot_yes(copy: *mut c_void) {
    super::es_direct::lobby_boot_set(copy as usize);
    super::lobby_form_ffi::dispatch(EE_SCREENS_LE_BOOT_YES);
}

unsafe extern "C" fn boot_no(copy: *mut c_void) {
    super::es_direct::lobby_boot_set(copy as usize);
    super::lobby_form_ffi::dispatch(EE_SCREENS_LE_BOOT_NO);
}

/// The answer at a dialog table index. Some questions have no negative callback.
pub(crate) fn answer(table: u32, index: u32) -> Option<Answer> {
    let t: &[Option<Answer>] = match table {
        EE_SCREENS_QA_GO_YES => &[Some(go_resign), Some(go_restart), Some(go_to_editor), Some(go_exit)],
        EE_SCREENS_QA_CE_YES => &[
            Some(ce_save_before_open),
            Some(ce_save_before_new),
            Some(ce_save_before_main),
            Some(ce_save_before_editor),
            Some(ce_delete_yes),
        ],
        EE_SCREENS_QA_CE_NO => {
            &[Some(ce_discard_before_open), Some(ce_discard_before_new), Some(ce_show_main), Some(ce_show_editor), None]
        }
        EE_SCREENS_QA_BOOT => &[Some(boot_yes), Some(boot_no)],
        EE_SCREENS_QA_SEIA => &[Some(seia_export), Some(seia_import)],
        EE_SCREENS_QA_SE_EXIT => &[Some(se_save_before_exit), Some(se_exit_without_saving)],
        _ => &[],
    };
    t.get(index as usize).copied().flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn editor_questions_keep_their_typed_answers() {
        let exit = answer(EE_SCREENS_QA_SE_EXIT, 1).unwrap();
        assert!(std::ptr::fn_addr_eq(exit, se_exit_without_saving as Answer));
        let import = answer(EE_SCREENS_QA_SEIA, 1).unwrap();
        assert!(std::ptr::fn_addr_eq(import, seia_import as Answer));
        assert!(answer(EE_SCREENS_QA_CE_NO, 4).is_none());
        assert!(answer(EE_SCREENS_QA_SE_EXIT, 2).is_none());
        assert!(answer(u32::MAX, 0).is_none());
    }
}

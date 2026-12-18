//! Entry points for the civilization builder and file application.

use crate::civilization::civ_builder_model::{form_op, FormOp};
use crate::civilization::civ_whole::{self, CbHost, EeScreensCbOut};

pub(crate) use crate::civilization::civ_host::Host;

impl CbHost for Host {
    fn op(
        &mut self,
        op: u32,
        p: usize,
        a: i64,
        b: i64,
        c: i64,
        text: &[u8],
        out: &mut EeScreensCbOut,
        sim_world: &mut ee_sim::World,
    ) -> i64 {
        // the builder's forms are model-backed (civ_builder_model.rs): their ops are the model's
        let current = crate::iced_ui::nav_top_form().map(i64::from);
        let model = crate::iced_ui::with_civ_builder(|m| form_op(m, current, op, p, a, b, c, text, out, sim_world));
        match model {
            Some(FormOp::Answer(r)) => r,
            Some(FormOp::Push(form)) => {
                crate::civilization::civ_builder_ffi::push(form, sim_world);
                0
            }
            Some(FormOp::PushChoice) => {
                crate::civilization::civ_choice_ffi::push(sim_world);
                0
            }
            Some(FormOp::Fill(form)) => {
                fill_file_list(form);
                0
            }
            Some(FormOp::Delete(form)) => delete_selected_file(form),
            None => crate::civilization::civ_host::op(
                &mut crate::ui_host::game_cpp::Ffi,
                self,
                op,
                p,
                a,
                b,
                c,
                text,
                out,
                sim_world,
            ),
        }
    }
}

/// The civilizations' directory (`gStartupDirectory` + `Users\default\Civilizations\`), in the game's form.
fn civilizations_directory() -> Vec<u8> {
    crate::ui_runtime::startup_files::directory(b"Users\\default\\Civilizations\\")
}

/// `UIFileListBox::CreateEntries(1)` on the dialog `form`'s file list: the civilization files listed, sorted.
fn fill_file_list(form: i64) {
    let names = crate::ui_runtime::startup_files::file_names(&civilizations_directory());
    let lines = crate::civilization::civ_builder_model::civilization_file_lines(names);
    crate::iced_ui::with_civ_builder(|m| {
        let control = if form == civ_whole::FORM_SAVE { civ_whole::CTL_SAVE_LIST } else { civ_whole::CTL_LOAD_LIST };
        if let Some(list) = m.file_list(form, control) {
            list.delete_all();
            list.lines = lines;
            list.scroll = 0;
        }
    });
}

/// `UIFileListBox::DeleteSelectedFile` on the dialog `form`'s file list: the selected line's file deleted and its
/// line removed -> 0, or the error (no selection, the file not deleted).
fn delete_selected_file(form: i64) -> i64 {
    const ERROR_NOT_ALLOWED: i64 = 0xd;
    const ERROR_FAILED: i64 = 3;
    let control = if form == civ_whole::FORM_SAVE { civ_whole::CTL_SAVE_LIST } else { civ_whole::CTL_LOAD_LIST };
    let selected = crate::iced_ui::with_civ_builder(|m| {
        m.file_list(form, control).and_then(|l| l.current().map(|s| (s, l.lines.get(s as usize).cloned())))
    });
    let Some((index, Some(name))) = selected else { return ERROR_NOT_ALLOWED };
    let mut path = civilizations_directory();
    path.extend_from_slice(&name);
    path.extend_from_slice(b".civ");
    if !crate::ui_runtime::startup_files::native(&path).is_some_and(|p| std::fs::remove_file(p).is_ok()) {
        return ERROR_FAILED;
    }
    crate::iced_ui::with_civ_builder(|m| {
        if let Some(list) = m.file_list(form, control) {
            list.delete(index);
        }
    });
    0
}

/// `EEApplyCivilizationFile(name, player)`: gives a player (the `EEPlayer*`) the civilization of a file (the
/// game's, else the user's), buying its upgrades at no cost; a game file's premade civilization keeps its localized
/// name; then the capture's CVAF record (TEST ONLY). The load's result.
pub(crate) fn apply_civilization_file(
    owner: &dyn ee_sim::world::game_hooks::GameWorld,
    name: &[u8],
    player: usize,
    sim_world: &mut ee_sim::World,
) -> i32 {
    let files = ee_sim::tech::capture_rec::CivilizationFiles::from_world(sim_world);
    let mut io = crate::ui_host::game_cpp::Ffi;
    let result = match crate::civilization::civ_load::resolve(&mut io, &files, name) {
        Ok(choice) => {
            let purchase =
                choice.begin(owner, player as u64, Some(crate::civilization::allow_custom(sim_world)), sim_world);
            if let Some(capture) = purchase.capture() {
                crate::civilization::civ_capture::manager(&mut io, capture);
            }
            purchase.finish(sim_world);
            0
        }
        Err(result) => result,
    };
    if files.recording().active() {
        files.commit(b"CVAF", &crate::civilization::civ_capture::apply_file(sim_world, name, player, result));
    }
    result
}

/// Copy the player's file name before loading can change its civilization.
pub(crate) fn apply_player_civilization(
    owner: &dyn ee_sim::world::game_hooks::GameWorld,
    player: usize,
    sim_world: &mut ee_sim::World,
) {
    if player == 0 {
        return;
    }
    let names = ee_sim::units::player_objects::names_of(player as u64);
    let name = crate::gamecpp::records::ref_of(names).mCivilizationFile.bytes_vec();
    apply_civilization_file(owner, &name, player, sim_world);
}

// ---- the builder's entry points

/// `EEProcessTimerExpired`.
pub fn ee_screens_cb_timer_expired(sim_world: &mut ee_sim::World) -> i32 {
    let Some(manager) = crate::ui_runtime::ui_objects::manager() else { return 0 };
    civ_whole::process_timer_expired(&mut Host::for_owner(manager.owner), &manager.session.camera, sim_world)
}

/// `EESetCivBuilderButtonBlinking`.
pub fn ee_screens_cb_set_blinking(blinking: bool, sim_world: &mut ee_sim::World) -> i32 {
    civ_whole::set_blinking(&mut Host::default(), blinking, sim_world)
}

/// `CivBuilderSaveCivilization(name, overwrite)` (UTF-8 bytes).
pub fn ee_screens_cb_save_civilization(name: &[u8], overwrite: bool, sim_world: &mut ee_sim::World) -> i32 {
    civ_whole::save_civilization(&mut Host::default(), name, overwrite, sim_world)
}

/// `CivBuilderEditCurrentCivilization`: the current player's civilization edited.
pub fn ee_screens_cb_edit_current(sim_world: &mut ee_sim::World) {
    civ_whole::edit_current_civilization(&mut Host::default(), sim_world)
}

/// A question's Yes (`EE_SCREENS_CBW_ANSWER_*`) with its form.
pub fn ee_screens_cb_answer(which: i64, form: usize, sim_world: &mut ee_sim::World) {
    if let Some(mut host) = Host::for_event(sim_world) {
        civ_whole::answer(&mut host, which, form, sim_world);
    }
}

//! Entry points for the civilization builder and file application.

use crate::civilization::civ_builder_model::{CivBuilderForms, FileDialog};
use crate::civilization::civ_whole::{self, CbHost, CivQuestion};
use crate::ui_host::game_cpp::{Cpp as _, Ffi};

/// The builder's host in the game.
pub(crate) type Host = crate::civilization::civ_host::Host<Ffi>;

impl Host {
    pub(crate) fn for_owner(owner: &'static crate::sim_world::WorldCell) -> Self {
        Self::new(Ffi, Some(owner))
    }

    /// A builder event can outlive the UI that posted it.
    pub(super) fn for_event(world: &ee_sim::World) -> Option<Self> {
        let manager = crate::ui_runtime::ui_objects::manager()?;
        std::sync::Arc::ptr_eq(&manager.session, &world.shared).then(|| Self::for_owner(manager.owner))
    }
}

impl CbHost for Host {
    fn forms<R>(&mut self, f: impl FnOnce(&mut CivBuilderForms) -> R) -> R {
        crate::iced_ui::with_civ_builder(f)
    }
    fn top_form(&mut self) -> Option<i64> {
        crate::iced_ui::nav_top_form().map(i64::from)
    }
    fn push(&mut self, form: i64, sim_world: &mut ee_sim::World) {
        crate::civilization::civ_builder_ffi::push(form, sim_world);
    }
    fn push_choice(&mut self, sim_world: &mut ee_sim::World) {
        crate::civilization::civ_choice_ffi::push(sim_world);
    }
    fn close_top_form(&mut self) -> i32 {
        Ffi.cbh_close_form()
    }
    /// `UIFileListBox::CreateEntries(1)`: the civilization files listed, sorted.
    fn fill_files(&mut self, dialog: FileDialog) {
        let names = crate::ui_runtime::startup_files::file_names(&civilizations_directory());
        let lines = crate::civilization::civ_builder_model::civilization_file_lines(names);
        self.forms(|m| {
            let list = m.files(dialog);
            list.delete_all();
            list.lines = lines;
            list.scroll = 0;
        });
    }
    /// `UIFileListBox::DeleteSelectedFile`: the selected line's file deleted and its line removed.
    fn delete_selected_file(&mut self, dialog: FileDialog) -> bool {
        let Some((index, name)) = self.forms(|m| m.files(dialog).current().zip(m.files(dialog).current_line())) else {
            return false;
        };
        let mut path = civilizations_directory();
        path.extend_from_slice(&name);
        path.extend_from_slice(b".civ");
        let deleted = crate::ui_runtime::startup_files::native(&path).is_some_and(|p| std::fs::remove_file(p).is_ok());
        if deleted {
            self.forms(|m| m.files(dialog).delete(index));
        }
        deleted
    }
}

/// The civilizations' directory (`gStartupDirectory` + `Users\default\Civilizations\`), in the game's form.
fn civilizations_directory() -> Vec<u8> {
    crate::ui_runtime::startup_files::directory(b"Users\\default\\Civilizations\\")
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
    let mut io = Ffi;
    let result = match crate::civilization::civ_load::resolve(&mut io, &files, name) {
        Ok(choice) => {
            let purchase = choice.begin(
                owner,
                ee_sim::ids::PlayerHandle::from_raw(player),
                Some(crate::civilization::allow_custom(sim_world)),
                sim_world,
            );
            if let Some(capture) = purchase.capture() {
                crate::civilization::civ_capture::manager(&mut io, capture);
            }
            let purchase = if io.civf_in_scenario_editor() { purchase.without_traits() } else { purchase };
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
    let name = crate::gamecpp::records::with_player(player, |p| p.names.mCivilizationFile.bytes_vec(), sim_world);
    apply_civilization_file(owner, &name, player, sim_world);
}

// ---- the builder's entry points

/// `EEProcessTimerExpired`.
pub fn ee_screens_cb_timer_expired(sim_world: &mut ee_sim::World) -> i32 {
    let Some(manager) = crate::ui_runtime::ui_objects::manager() else { return 0 };
    civ_whole::process_timer_expired(&mut Host::for_owner(manager.owner), &manager.owner.camera, sim_world)
}

/// The builder's host outside a game session (nothing it does here purchases upgrades).
fn detached() -> Host {
    Host::new(Ffi, None)
}

/// `EESetCivBuilderButtonBlinking`.
pub fn ee_screens_cb_set_blinking(blinking: bool, _: &mut ee_sim::World) {
    civ_whole::set_blinking(&mut detached(), blinking);
}

/// `CivBuilderSaveCivilization(name, overwrite)` (UTF-8 bytes).
pub fn ee_screens_cb_save_civilization(name: &[u8], overwrite: bool, sim_world: &mut ee_sim::World) -> i32 {
    civ_whole::save_civilization(&mut detached(), name, overwrite, sim_world)
}

/// `CivBuilderEditCurrentCivilization`: the current player's civilization edited.
pub fn ee_screens_cb_edit_current(sim_world: &mut ee_sim::World) {
    civ_whole::edit_current_civilization(&mut detached(), sim_world)
}

/// A question's Yes ([`CivQuestion::code`]) with its form.
pub fn ee_screens_cb_answer(which: i64, form: usize, sim_world: &mut ee_sim::World) {
    if let Some(mut host) = Host::for_event(sim_world) {
        civ_whole::answer(&mut host, CivQuestion::from_code(which), form as i64, sim_world);
    }
}

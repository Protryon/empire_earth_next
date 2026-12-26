//! Entry points for the civilization builder and file application.

use crate::civilization::civ_builder_model::{BuilderForm, CivBuilderForms, FileDialog};
use crate::civilization::civ_host::civilizations_directory;
use crate::civilization::civ_whole::{self, CbHost, CivQuestion};
use crate::iced_ui::ScreenId;
use crate::ui_host::game_cpp::{Cpp as _, Ffi};
use ee_base::fs::{self, ResultCode as _};
use ee_sim::ids::PlayerHandle;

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
    fn set_edited(&mut self, edit: Option<std::sync::Arc<crate::civilization::civ_edit::Editable>>) {
        crate::iced_ui::set_edited_civilization(edit);
    }
    fn top_screen(&mut self) -> Option<ScreenId> {
        crate::iced_ui::nav_top()
    }
    fn push(&mut self, form: BuilderForm, sim_world: &mut ee_sim::World) {
        crate::civilization::civ_builder_ffi::push(form, sim_world);
    }
    fn push_choice(&mut self, sim_world: &mut ee_sim::World) {
        crate::civilization::civ_choice_ffi::push(sim_world);
    }
    fn close_top_form(&mut self) {
        Ffi.cbh_close_form()
    }
    fn fill_files(&mut self, dialog: FileDialog) {
        fill_files(self, dialog);
    }
    fn delete_selected_file(&mut self, dialog: FileDialog) -> bool {
        delete_selected_file(self, dialog)
    }
}

/// `UIFileListBox::CreateEntries(1)`: the civilization files listed, sorted.
pub(crate) fn fill_files(host: &mut impl CbHost, dialog: FileDialog) {
    let names = crate::ui_runtime::startup_files::file_names(&civilizations_directory());
    let lines = crate::civilization::civ_builder_model::civilization_file_lines(names);
    host.forms(|m| {
        let list = m.files(dialog);
        list.delete_all();
        list.lines = lines;
        list.scroll = 0;
    });
}
/// `UIFileListBox::DeleteSelectedFile`: the selected line's file deleted and its line removed.
pub(crate) fn delete_selected_file(host: &mut impl CbHost, dialog: FileDialog) -> bool {
    let Some((index, name)) = host.forms(|m| m.files(dialog).current().zip(m.files(dialog).current_line().cloned()))
    else {
        return false;
    };
    let mut path = civilizations_directory();
    path.extend_from_slice(&name);
    path.extend_from_slice(b".civ");
    let deleted = crate::ui_runtime::startup_files::native(&path).is_some_and(|p| std::fs::remove_file(p).is_ok());
    if deleted {
        host.forms(|m| m.files(dialog).delete(index));
    }
    deleted
}

/// `EEApplyCivilizationFile(name, player)`: gives a player (the `EEPlayer*`) the civilization of a file (the
/// game's, else the user's), buying its upgrades at no cost; a game file's premade civilization keeps its localized
/// name; then the capture's CVAF record (TEST ONLY). The load's result.
pub(crate) fn apply_civilization_file(
    owner: &dyn ee_sim::world::game_hooks::GameWorld,
    name: &[u8],
    player: Option<PlayerHandle>,
    sim_world: &mut ee_sim::World,
) -> fs::Result<()> {
    let files = ee_sim::tech::capture_rec::CivilizationFiles::from_world(sim_world);
    let mut io = Ffi;
    let result = crate::civilization::civ_load::resolve(&mut io, &files, name).map(|choice| {
        let purchase = choice.begin(owner, player, Some(crate::civilization::allow_custom(sim_world)), sim_world);
        if let Some(capture) = purchase.capture() {
            crate::civilization::civ_capture::manager(&mut io, capture);
        }
        let purchase =
            if crate::ui_runtime::ui_objects::in_scenario_editor() { purchase.without_traits() } else { purchase };
        purchase.finish(sim_world);
    });
    if files.recording().active() {
        files.commit(b"CVAF", &crate::civilization::civ_capture::apply_file(sim_world, name, player, result.code()));
    }
    result
}

/// Copy the player's file name before loading can change its civilization.
pub(crate) fn apply_player_civilization(
    owner: &dyn ee_sim::world::game_hooks::GameWorld,
    player: Option<PlayerHandle>,
    sim_world: &mut ee_sim::World,
) {
    if player.is_none() {
        return;
    }
    let name = crate::gamecpp::records::with_player(player, |p| p.names.civilization_file.bytes_vec(), sim_world);
    let _ = apply_civilization_file(owner, &name, player, sim_world);
}

// ---- the builder's entry points

/// `EEProcessTimerExpired`.
pub fn civ_builder_timer_expired(sim_world: &mut ee_sim::World) {
    if let Some(manager) = crate::ui_runtime::ui_objects::manager() {
        let _ = civ_whole::process_timer_expired(&mut Host::for_owner(manager.owner), &manager.owner.camera, sim_world);
    }
}

/// The builder's host outside a game session (nothing it does here purchases upgrades).
fn detached() -> Host {
    Host::new(Ffi, None)
}

/// `EESetCivBuilderButtonBlinking`.
pub fn civ_builder_set_blinking(blinking: bool, _: &mut ee_sim::World) {
    civ_whole::set_blinking(&mut detached(), blinking);
}

/// The current player's civilization saved as the user's file `name` (UTF-8 bytes).
pub(crate) fn save_player_civilization(name: &[u8], sim_world: &mut ee_sim::World) {
    civ_whole::save_player_civilization(&mut detached(), name, sim_world);
}

/// A question's Yes.
pub fn civ_builder_answer(question: CivQuestion, sim_world: &mut ee_sim::World) {
    if let Some(mut host) = Host::for_event(sim_world) {
        civ_whole::answer(&mut host, question, sim_world);
    }
}

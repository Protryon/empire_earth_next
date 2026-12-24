//! Game manager host operations and the scenario editor lifecycle.

pub(crate) mod database;

use crate::ui_host::game_cpp::{Cpp, EeScreensShimOut, EeScreensShimText};
use crate::ui_runtime::ui_ids::EEFormID;
use crate::ui_runtime::ui_manager::*;
use crate::ui_runtime::ui_objects::ManagerKey;
use ee_data::world_constants::EEWorldConstant;
use ee_sim::app::options_fields::PlayerKind;
use ee_sim::World;

/// Only gameplay loads its world input layout from the forms file.
pub(crate) const EE_SCREENS_UMC_FORM_MAIN_GAME: u32 = EEFormID::kFormMainGame as u32;
/// The game's control types (`kDbControl*`, `CreateUserDefinedControl`'s cases).
#[cfg(test)]
pub const EE_SCREENS_UMC_STATUS_BUTTON: u32 = 0x3e8;
#[cfg(test)]
pub const EE_SCREENS_UMC_MINI_MAP: u32 = 0x3e9;
#[cfg(test)]
pub const EE_SCREENS_UMC_ERROR_LOG: u32 = 0x3eb;
#[cfg(test)]
pub const EE_SCREENS_UMC_ATTRIBUTE: u32 = 0x3ed;
#[cfg(test)]
pub const EE_SCREENS_UMC_MAIN_GAME_STATUS_BAR: u32 = 0x3ee;
#[cfg(test)]
pub const EE_SCREENS_UMC_SELECT_UNITS: u32 = 0x3ef;
#[cfg(test)]
pub const EE_SCREENS_UMC_COMMAND_UNITS: u32 = 0x3f0;
#[cfg(test)]
pub const EE_SCREENS_UMC_PORTRAIT: u32 = 0x3f1;
#[cfg(test)]
pub const EE_SCREENS_UMC_CHAT_LINE: u32 = 0x3f2;
#[cfg(test)]
pub const EE_SCREENS_UMC_WON_STAT_BOX: u32 = 0x3f5;
#[cfg(test)]
pub const EE_SCREENS_UMC_UNIT_ICON_BAR: u32 = 0x3f6;
#[cfg(test)]
pub const EE_SCREENS_UMC_SAVED_GROUP: u32 = 0x3f7;
#[cfg(test)]
pub const EE_SCREENS_UMC_PGS_LINE_GRAPH: u32 = 0x3f8;
#[cfg(test)]
pub const EE_SCREENS_UMC_PING: u32 = 0x3f9;
#[cfg(test)]
pub const EE_SCREENS_UMC_WON_ROOMS_BOX: u32 = 0x3fa;
#[cfg(test)]
pub const EE_SCREENS_UMC_WON_GAMES_BOX: u32 = 0x3fb;

/// One synchronous manager operation owns both localized editor player names.
pub(crate) struct ManagerCall<'a, C: Cpp> {
    c: &'a mut C,
    manager: ManagerKey,
    owner: &'static crate::sim_world::WorldCell,
    names: [Vec<u8>; 2],
}

impl<'a, C: Cpp> ManagerCall<'a, C> {
    pub(crate) fn new(c: &'a mut C, manager: ManagerKey, owner: &'static crate::sim_world::WorldCell) -> Self {
        Self { c, manager, owner, names: Default::default() }
    }
}

impl<C: Cpp> ManagerHost for ManagerCall<'_, C> {
    fn load_database(&mut self, world: &mut World) {
        self.c.um_load_database(self.manager, world);
    }
    fn attach_forms(&mut self, world: &mut World) {
        self.c.um_attach_forms(world);
    }
    fn set_music_volume(&mut self) {
        self.c.um_music();
    }
}

impl<C: Cpp> EditorHost for ManagerCall<'_, C> {
    fn lock_options(&mut self, world: &mut World) {
        self.c.lobby_options_write_lock(world);
    }
    fn unlock_options(&mut self, world: &mut World) {
        self.c.lobby_options_write_unlock(world);
    }
    fn enter_editor(&mut self, world: &mut World) {
        self.c.um_set_in_editor(self.manager, world);
        self.c.um_clear_multiplayer();
    }
    fn replace_server(&mut self) {
        if self.c.comms_present() {
            self.c.comms_delete();
        }
        self.c.um_new_server(self.owner);
        self.c.server_start_threads();
        self.c.server_clear_load_responses();
    }
    fn set_default_options(&mut self, world: &mut World) {
        self.c.lobby_set_map_size(1, world);
        self.c.lobby_set_load_type(3, world);
        self.c.lobby_set_epoch_prehistoric(world);
        self.c.lobby_set_variant(0, world);
    }
    fn load_name(&mut self, name: EditorName) {
        // IDS_SE_HUMAN, IDS_COMPUTER
        let id = match name {
            EditorName::Human => 20552,
            EditorName::Computer => 30241,
        };
        let text = &mut self.names[name as usize];
        text.clear();
        self.c.um_player_name(id, EeScreensShimOut::of(text));
    }
    fn starting_citizens(&mut self) -> u32 {
        self.c.sbt_world_long(EEWorldConstant::kWorldStartingCitizensDefault as i64) as u32
    }
    fn set_player(&mut self, player: EditorPlayer, world: &World) {
        let EditorPlayer { slot, human, starting_citizens } = player;
        let name = if human { EditorName::Human } else { EditorName::Computer };
        self.c.lobby_player_reset(slot, world);
        let kind = if human { PlayerKind::Human } else { PlayerKind::Computer };
        self.c.lobby_player_set_type(slot, kind, world);
        self.c.lobby_player_set_name(slot, EeScreensShimText::of(&self.names[name as usize]), world);
        self.c.lobby_player_set_slot(slot, slot, world);
        self.c.lobby_player_set_color(slot, slot, world);
        self.c.lobby_player_set_citizens(slot, starting_citizens, world);
        self.c.lobby_player_set_local(slot, human, world);
        self.c.lobby_player_set_ready(slot, true, world);
    }
    fn start_loading(&mut self) {
        self.c.server_stop_ping();
        self.c.server_set_load_state(true);
        self.c.comms_start_loading();
    }
}

/// `EEUIManager::CreateScenarioEditor`: the editor form on first use.
pub(crate) fn create_editor(c: &mut impl Cpp, m: ManagerKey, sim_world: &mut ee_sim::World) {
    if c.um_editor_form(m).is_none() {
        c.um_new_editor(m, sim_world);
    }
}

/// `EEUIManager::DeleteScenarioEditor`.
pub(crate) fn delete_editor(c: &mut impl Cpp, m: ManagerKey, sim_world: &mut ee_sim::World) {
    c.um_delete_editor(m, sim_world);
    c.um_clear_editor(m);
}

#[cfg(not(test))]
pub(crate) mod ffi {
    use crate::ui_host::game_cpp::Ffi;
    use crate::ui_runtime::ui_objects::ManagerKey;

    /// `EEUIManager::CreateScenarioEditor`.
    pub fn ee_screens_um_create_editor(manager: ManagerKey, sim_world: &mut ee_sim::World) {
        super::create_editor(&mut Ffi, manager, sim_world)
    }
    /// `EEUIManager::DeleteScenarioEditor`.
    pub fn ee_screens_um_delete_editor(manager: ManagerKey, sim_world: &mut ee_sim::World) {
        super::delete_editor(&mut Ffi, manager, sim_world)
    }
}

#[cfg(test)]
#[path = "ui_manager_calls_tests.rs"]
mod tests;

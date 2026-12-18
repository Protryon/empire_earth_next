//! Bind a main game event to its originating form and borrowed world.

use crate::hud::main_game::{selected_command_record, MainGameActions, MainGameHost};
use crate::menu::menus::EE_SCREENS_TEXT_STRING;
use crate::menu::menus_ffi::Form;
use crate::ui_host::{game_calls, game_cpp::Ffi, sgvw};

/// One of the main game form's events and its result; `None` for another form's.
pub(crate) fn dispatch(host: &mut Form, event: u32, sim_world: &mut ee_sim::World) -> Option<i32> {
    crate::hud::main_game::dispatch(host, event, sim_world)
}

impl MainGameHost for Form {
    fn switch_screen(&mut self, id: u32, _world: &mut ee_sim::World) {
        crate::ui_runtime::ui_objects_ffi::switch_to(id);
    }

    fn call(&mut self, op: u32, a: u32, b: u32, sim_world: &mut ee_sim::World) -> u32 {
        use crate::hud::main_game::{EE_SCREENS_GAME_MG_CLOCK, EE_SCREENS_GAME_MG_SET_CLOCK};
        match op {
            EE_SCREENS_GAME_MG_CLOCK => crate::iced_ui::hud_model::clock_mode(None),
            EE_SCREENS_GAME_MG_SET_CLOCK => {
                crate::iced_ui::hud_model::clock_mode(Some(a));
                0
            }
            crate::menu::menus::EE_SCREENS_OP_SHOW if a == crate::iced_ui::hud::CTL_CANCEL_UI_MODE => {
                crate::iced_ui::hud_model::record_visible(a, b != 0);
                0
            }
            _ => self.op(op, a, b, 0, 0, sim_world),
        }
    }
    fn put_text(&mut self, which: u32, arg: u32, text: &[u8], sim_world: &mut ee_sim::World) {
        self.put(which, arg, text, sim_world);
    }
    fn string(&mut self, id: u32, sim_world: &mut ee_sim::World) -> Vec<u8> {
        self.get(EE_SCREENS_TEXT_STRING, id, sim_world)
    }
}

/// Resolve the active session only for actions that need its services.
fn event_owner() -> &'static crate::sim_world::WorldCell {
    crate::ui_runtime::ui_objects::ui().expect("active HUD interface").owner
}

impl MainGameActions for Form {
    fn clear_ghosts(&mut self, world: &mut ee_sim::World) {
        game_calls::mg_clear_ghosts(&mut Ffi, self.0 as usize, world);
    }
    fn clear_gate_ghosts(&mut self, world: &mut ee_sim::World) {
        game_calls::mg_clear_gate_ghosts(&mut Ffi, self.0 as usize, world);
    }
    fn set_ui_state(&mut self, state: i32, world: &mut ee_sim::World) {
        game_calls::mg_set_ui_state(&mut Ffi, self.0 as usize, state, world);
    }
    fn reset_pointer(&mut self, _world: &mut ee_sim::World) {
        game_calls::mg_pointer(&mut Ffi, 0);
    }
    fn dump_media(&mut self, replace: bool, leaks: bool, world: &mut ee_sim::World) -> i32 {
        game_calls::mg_dump_media(&mut Ffi, replace, leaks, world, event_owner()) as i32
    }
    fn show_dialog(&mut self, _world: &mut ee_sim::World) -> i32 {
        game_calls::mg_show_dialog(&mut Ffi) as i32
    }
    fn set_entity_group(&mut self, group: u32, world: &mut ee_sim::World) {
        game_calls::mg_entity_group(&mut Ffi, self.0 as usize, group, world);
    }
    fn set_shift(&mut self, pressed: bool, world: &mut ee_sim::World) {
        game_calls::mg_shift(&mut Ffi, pressed, world);
    }
    fn enter_editor(&mut self, world: &mut ee_sim::World) -> i32 {
        game_calls::mg_to_editor(&mut Ffi, self.0 as usize, world, event_owner()) as i32
    }
    fn quick_save(&mut self, _world: &mut ee_sim::World) {
        game_calls::mg_quick_save(&mut Ffi);
    }
    fn set_hidden_mode(&mut self, mode: u32, _world: &mut ee_sim::World) {
        game_calls::mg_set_hidden_mode(&mut Ffi, mode);
    }
    fn mark_hidden_moved(&mut self, world: &mut ee_sim::World) {
        game_calls::mg_mark_hidden_moved(&mut Ffi, world);
    }
    fn follow_lead(&mut self, world: &mut ee_sim::World) {
        game_calls::mg_follow_lead(&mut Ffi, false, world, event_owner());
    }
    fn set_camera_mode(&mut self, mode: u32, world: &mut ee_sim::World) {
        game_calls::mg_set_camera_mode(&mut Ffi, mode, world, event_owner());
    }
    fn save_zoom_style(&mut self, world: &mut ee_sim::World) {
        game_calls::mg_zoom_style(&mut Ffi, world);
    }
    fn selected_command(&mut self, index: u32, world: &mut ee_sim::World) -> u32 {
        let begun = sgvw::begin();
        let command = game_calls::mg_selected_command(&mut Ffi, index, world);
        if let Some(read) = begun {
            sgvw::record(read, &selected_command_record(index, command));
        }
        command
    }
    fn set_formation(&mut self, formation: i32, world: &mut ee_sim::World) {
        game_calls::mg_set_formation(&mut Ffi, formation, world);
    }
    fn post_user_pause(&mut self, world: &mut ee_sim::World) {
        game_calls::go_user_pause(&mut Ffi, world);
    }
}

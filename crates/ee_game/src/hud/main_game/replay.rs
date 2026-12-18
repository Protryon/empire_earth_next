//! Translate typed actions to the archived event recorder's numeric vocabulary.
//! This adapter is shared by the main game and camera replays.
use super::{MainGameActions, MainGameHost};
use crate::menu::main_game_options::EE_SCREENS_GAME_GO_USER_PAUSE;

pub const EE_SCREENS_GAME_MG_CLEAR_GHOSTS: u32 = 0x212;
pub const EE_SCREENS_GAME_MG_CLEAR_GATE_GHOSTS: u32 = 0x213;
pub const EE_SCREENS_GAME_MG_SET_UI_STATE: u32 = 0x214;
pub const EE_SCREENS_GAME_MG_POINTER: u32 = 0x215;
pub const EE_SCREENS_GAME_MG_DUMP_MEDIA: u32 = 0x218;
pub const EE_SCREENS_GAME_MG_SHOW_DIALOG: u32 = 0x219;
pub const EE_SCREENS_GAME_MG_ENTITY_GROUP: u32 = 0x21b;
pub const EE_SCREENS_GAME_MG_SHIFT: u32 = 0x21f;
pub const EE_SCREENS_GAME_MG_TO_EDITOR: u32 = 0x223;
pub const EE_SCREENS_GAME_MG_QUICK_SAVE: u32 = 0x224;
pub const EE_SCREENS_GAME_MG_SET_HIDDEN_MODE: u32 = 0x22c;
pub const EE_SCREENS_GAME_MG_MARK_HIDDEN_MOVED: u32 = 0x22d;
pub const EE_SCREENS_GAME_MG_FOLLOW_LEAD: u32 = 0x22e;
pub const EE_SCREENS_GAME_MG_SET_CAMERA_MODE: u32 = 0x230;
pub const EE_SCREENS_GAME_MG_ZOOM_STYLE: u32 = 0x231;
pub const EE_SCREENS_GAME_MG_SELECTED_COMMAND: u32 = super::SELECTED_COMMAND_TRACE_ID;
pub const EE_SCREENS_GAME_MG_SET_FORMATION: u32 = 0x23a;

impl<T: MainGameHost + ?Sized> MainGameActions for T {
    fn clear_ghosts(&mut self, world: &mut ee_sim::World) {
        self.call(EE_SCREENS_GAME_MG_CLEAR_GHOSTS, 0, 0, world);
    }
    fn clear_gate_ghosts(&mut self, world: &mut ee_sim::World) {
        self.call(EE_SCREENS_GAME_MG_CLEAR_GATE_GHOSTS, 0, 0, world);
    }
    fn set_ui_state(&mut self, state: i32, world: &mut ee_sim::World) {
        self.call(EE_SCREENS_GAME_MG_SET_UI_STATE, state as u32, 0, world);
    }
    fn reset_pointer(&mut self, world: &mut ee_sim::World) {
        self.call(EE_SCREENS_GAME_MG_POINTER, 0, 0, world);
    }
    fn dump_media(&mut self, replace: bool, leaks: bool, world: &mut ee_sim::World) -> i32 {
        self.call(EE_SCREENS_GAME_MG_DUMP_MEDIA, u32::from(replace), u32::from(leaks), world) as i32
    }
    fn show_dialog(&mut self, world: &mut ee_sim::World) -> i32 {
        self.call(EE_SCREENS_GAME_MG_SHOW_DIALOG, 0, 0, world) as i32
    }
    fn set_entity_group(&mut self, group: u32, world: &mut ee_sim::World) {
        self.call(EE_SCREENS_GAME_MG_ENTITY_GROUP, group, 0, world);
    }
    fn set_shift(&mut self, pressed: bool, world: &mut ee_sim::World) {
        self.call(EE_SCREENS_GAME_MG_SHIFT, u32::from(pressed), 0, world);
    }
    fn enter_editor(&mut self, world: &mut ee_sim::World) -> i32 {
        self.call(EE_SCREENS_GAME_MG_TO_EDITOR, 0, 0, world) as i32
    }
    fn quick_save(&mut self, world: &mut ee_sim::World) {
        self.call(EE_SCREENS_GAME_MG_QUICK_SAVE, 0, 0, world);
    }
    fn set_hidden_mode(&mut self, mode: u32, world: &mut ee_sim::World) {
        self.call(EE_SCREENS_GAME_MG_SET_HIDDEN_MODE, mode, 0, world);
    }
    fn mark_hidden_moved(&mut self, world: &mut ee_sim::World) {
        self.call(EE_SCREENS_GAME_MG_MARK_HIDDEN_MOVED, 0, 0, world);
    }
    fn follow_lead(&mut self, world: &mut ee_sim::World) {
        self.call(EE_SCREENS_GAME_MG_FOLLOW_LEAD, 0, 0, world);
    }
    fn set_camera_mode(&mut self, mode: u32, world: &mut ee_sim::World) {
        self.call(EE_SCREENS_GAME_MG_SET_CAMERA_MODE, mode, 0, world);
    }
    fn save_zoom_style(&mut self, world: &mut ee_sim::World) {
        self.call(EE_SCREENS_GAME_MG_ZOOM_STYLE, 0, 0, world);
    }
    fn selected_command(&mut self, index: u32, world: &mut ee_sim::World) -> u32 {
        self.call(EE_SCREENS_GAME_MG_SELECTED_COMMAND, index, 0, world)
    }
    fn set_formation(&mut self, formation: i32, world: &mut ee_sim::World) {
        self.call(EE_SCREENS_GAME_MG_SET_FORMATION, formation as u32, 0, world);
    }
    fn post_user_pause(&mut self, world: &mut ee_sim::World) {
        self.call(EE_SCREENS_GAME_GO_USER_PAUSE, 1, 0, world);
    }
}

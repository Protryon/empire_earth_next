//! The typed calls as the numbers of the archived event recorder. The main game, camera and lag replays share it.
use super::*;
use crate::lobby::lobby_form::EE_SCREENS_GAME_LE_IS_CLIENT;
use crate::menu::main_game_options::EE_SCREENS_GAME_GO_USER_PAUSE;
use crate::menu::menus::{EE_SCREENS_OP_SHOW, EE_SCREENS_OP_SWITCH};
use crate::menu::save_load::{
    EE_SCREENS_GAME_CTS_PROCESSED, EE_SCREENS_GAME_IN_EDITOR, EE_SCREENS_GAME_MULTIPLAYER_SESSION,
};
use crate::menu::settings_form::EE_SCREENS_GAME_IS_SERVER;

pub const EE_SCREENS_GAME_MG_UI_STATE: u32 = 0x210;
pub const EE_SCREENS_GAME_MG_CLEAR_GHOSTS: u32 = 0x212;
pub const EE_SCREENS_GAME_MG_CLEAR_GATE_GHOSTS: u32 = 0x213;
pub const EE_SCREENS_GAME_MG_SET_UI_STATE: u32 = 0x214;
pub const EE_SCREENS_GAME_MG_POINTER: u32 = 0x215;
pub const EE_SCREENS_GAME_MG_CURSOR_LOCK: u32 = 0x216;
pub const EE_SCREENS_GAME_MG_REFRESH_GROUP: u32 = 0x217;
pub const EE_SCREENS_GAME_MG_DUMP_MEDIA: u32 = 0x218;
pub const EE_SCREENS_GAME_MG_SHOW_DIALOG: u32 = 0x219;
pub const EE_SCREENS_GAME_MG_CURRENT_GROUP: u32 = 0x21a;
pub const EE_SCREENS_GAME_MG_ENTITY_GROUP: u32 = 0x21b;
pub const EE_SCREENS_GAME_MG_CIV_BUILDER: u32 = 0x21d;
pub const EE_SCREENS_GAME_MG_SHIFT: u32 = 0x21f;
pub const EE_SCREENS_GAME_MG_RALLY: u32 = 0x221;
pub const EE_SCREENS_GAME_MG_TO_EDITOR: u32 = 0x223;
pub const EE_SCREENS_GAME_MG_QUICK_SAVE: u32 = 0x224;
pub const EE_SCREENS_GAME_MG_DIALOG_SHOWN: u32 = 0x226;
pub const EE_SCREENS_GAME_MG_CLOCK: u32 = 0x227;
pub const EE_SCREENS_GAME_MG_SET_CLOCK: u32 = 0x228;
pub const EE_SCREENS_GAME_MG_KILL: u32 = 0x229;
pub const EE_SCREENS_GAME_MG_ATTACK: u32 = 0x22a;
pub const EE_SCREENS_GAME_MG_SET_HIDDEN_MODE: u32 = 0x22c;
pub const EE_SCREENS_GAME_MG_MARK_HIDDEN_MOVED: u32 = 0x22d;
pub const EE_SCREENS_GAME_MG_FOLLOW_LEAD: u32 = 0x22e;
pub const EE_SCREENS_GAME_MG_SET_CAMERA_MODE: u32 = 0x230;
pub const EE_SCREENS_GAME_MG_ZOOM_STYLE: u32 = 0x231;
pub const EE_SCREENS_GAME_MG_SEND_SPEED: u32 = 0x235;
pub const EE_SCREENS_GAME_MG_SELECTED_COMMAND: u32 = 0x236;
pub const EE_SCREENS_GAME_MG_BEHAVIOR: u32 = 0x237;
pub const EE_SCREENS_GAME_MG_CLOSE_BEHAVIORS: u32 = 0x238;
pub const EE_SCREENS_GAME_MG_COPY_BITMAPS: u32 = 0x239;
pub const EE_SCREENS_GAME_MG_SET_FORMATION: u32 = 0x23a;
pub const EE_SCREENS_TEXT_MG_CHAT_LOG: u32 = 0x72;
pub const EE_SCREENS_TEXT_MG_QUICK_LOAD: u32 = 0x73;

/// A host that answers the recorder's numbers.
pub trait Numbered {
    fn call(&mut self, op: u32, a: u32, b: u32) -> u32;
    fn put_text(&mut self, which: u32, _arg: u32, _text: &[u8]) {
        panic!("unexpected text {which:#x}")
    }
    fn string(&mut self, id: u32) -> Vec<u8> {
        panic!("unexpected string {id}")
    }
}

/// One line a method: what it answers, its number and its arguments.
macro_rules! numbered {
    ($($name:ident($($arg:ident: $t:ty),*) $(-> $r:ty)? = $op:expr, $a:expr, $b:expr, $answer:expr;)*) => {
        $(fn $name(&mut self, $($arg: $t),*) $(-> $r)? {
            #[allow(clippy::redundant_closure_call)]
            ($answer)(self.call($op, $a, $b))
        })*
    };
}

fn bits(v: u32) -> f32 {
    f32::from_bits(v)
}

#[rustfmt::skip]
impl<T: Numbered + ?Sized> MainGameHost for T {
    numbered! {
        is_server(_world: &ee_sim::World) -> bool = EE_SCREENS_GAME_IS_SERVER, 0, 0, |r| r != 0;
        is_client(_world: &ee_sim::World) -> bool = EE_SCREENS_GAME_LE_IS_CLIENT, 0, 0, |r| r != 0;
        is_multiplayer(_world: &ee_sim::World) -> bool = EE_SCREENS_GAME_MULTIPLAYER_SESSION, 0, 0, |r| r != 0;
        ticks_processed(_world: &ee_sim::World) -> u32 = EE_SCREENS_GAME_CTS_PROCESSED, 0, 0, |r| r;
        in_editor() -> bool = EE_SCREENS_GAME_IN_EDITOR, 0, 0, |r| r != 0;
        has_player(_world: &ee_sim::World) -> bool = EE_SCREENS_GAME_MG_HAS_PLAYER, 0, 0, |r| r != 0;
        airport_selected(_world: &ee_sim::World) -> bool = EE_SCREENS_GAME_MG_AIRPORT_SELECTED, 0, 0, |r| r != 0;
        hot_key_mode(_world: &ee_sim::World) -> HotKeyMode = EE_SCREENS_GAME_MG_HOT_KEY_MODE, 0, 0, |r: u32| HotKeyMode::from_number(r.into()).unwrap();
        hidden_mode(_world: &ee_sim::World) -> HiddenUnits = EE_SCREENS_GAME_MG_HIDDEN_MODE, 0, 0, HiddenUnits::from_number;
        camera_mode(_world: &ee_sim::World) -> ZoomMode = EE_SCREENS_GAME_MG_CAMERA_MODE, 0, 0, ZoomMode::from_number;
        speed_locked(_world: &ee_sim::World) -> bool = EE_SCREENS_GAME_MG_LOCK_SPEED, 0, 0, |r| r != 0;
        game_speed(_world: &ee_sim::World) -> f32 = EE_SCREENS_GAME_MG_GAME_SPEED, 0, 0, bits;
        speed_entry(entry: SpeedEntry, _world: &ee_sim::World) -> f32 =
            EE_SCREENS_GAME_MG_SPEED_TABLE, entry as u32, 0, bits;
        ui_state() -> MouseMode = EE_SCREENS_GAME_MG_UI_STATE, 0, 0, |r: u32| crate::hud::main_form::golden::state_mode(r.into());
        set_ui_state(mode: MouseMode, _world: &mut ee_sim::World) =
            EE_SCREENS_GAME_MG_SET_UI_STATE, crate::hud::main_form::golden::mode_state(mode) as u32, 0, |_| ();
        ghosts(_world: &ee_sim::World) -> u32 = EE_SCREENS_GAME_MG_GHOSTS, 0, 0, |r| r;
        clear_ghosts(_world: &mut ee_sim::World) = EE_SCREENS_GAME_MG_CLEAR_GHOSTS, 0, 0, |_| ();
        clear_gate_ghosts(_world: &mut ee_sim::World) = EE_SCREENS_GAME_MG_CLEAR_GATE_GHOSTS, 0, 0, |_| ();
        reset_pointer(_world: &mut ee_sim::World) = EE_SCREENS_GAME_MG_POINTER, 0, 0, |_| ();
        unlock_cursor() = EE_SCREENS_GAME_MG_CURSOR_LOCK, 0, 0, |_| ();
        show_cancel(shown: bool) = EE_SCREENS_OP_SHOW, crate::iced_ui::hud::CTL_CANCEL_UI_MODE, shown as u32, |_| ();
        refresh_group() = EE_SCREENS_GAME_MG_REFRESH_GROUP, 0, 0, |_| ();
        set_main_panel(panel: MainPanel) = EE_SCREENS_GAME_MG_CURRENT_GROUP, panel as u32, 0, |_| ();
        set_entity_group(group: ControlGroup, _world: &mut ee_sim::World) = EE_SCREENS_GAME_MG_ENTITY_GROUP, group as u32, 0, |_| ();
        clock_mode() -> ClockMode = EE_SCREENS_GAME_MG_CLOCK, 0, 0, |r: u32| ClockMode::from_number(r.into());
        set_clock_mode(mode: ClockMode) = EE_SCREENS_GAME_MG_SET_CLOCK, mode as u32, 0, |_| ();
        selected_command(index: u32, _world: &mut ee_sim::World) -> u32 =
            EE_SCREENS_GAME_MG_SELECTED_COMMAND, index, 0, |r| r;
        close_behaviors() = EE_SCREENS_GAME_MG_CLOSE_BEHAVIORS, 0, 0, |_| ();
        copy_button_look(slot: u32, source: u32) = EE_SCREENS_GAME_MG_COPY_BITMAPS, slot, source, |_| ();
        switch_screen(screen: crate::iced_ui::ScreenId) = EE_SCREENS_OP_SWITCH, screen.number(), 0, |_| ();
        dialog_shown(_world: &ee_sim::World) -> bool = EE_SCREENS_GAME_MG_DIALOG_SHOWN, 0, 0, |r| r != 0;
        show_dialog(_world: &mut ee_sim::World) -> i32 = EE_SCREENS_GAME_MG_SHOW_DIALOG, 0, 0, |r| r as i32;
        open_civ_builder() -> i32 = EE_SCREENS_GAME_MG_CIV_BUILDER, 0, 0, |r| r as i32;
        set_formation(formation: i32, _world: &mut ee_sim::World) =
            EE_SCREENS_GAME_MG_SET_FORMATION, formation as u32, 0, |_| ();
        set_shift(pressed: bool, _world: &mut ee_sim::World) = EE_SCREENS_GAME_MG_SHIFT, pressed as u32, 0, |_| ();
        post_user_pause() = EE_SCREENS_GAME_GO_USER_PAUSE, 1, 0, |_| ();
        enter_editor(_world: &mut ee_sim::World) -> i32 = EE_SCREENS_GAME_MG_TO_EDITOR, 0, 0, |r| r as i32;
        quick_save(_world: &mut ee_sim::World) = EE_SCREENS_GAME_MG_QUICK_SAVE, 0, 0, |_| ();
        dump_media(replace: bool, leaks: bool, _world: &mut ee_sim::World) -> i32 =
            EE_SCREENS_GAME_MG_DUMP_MEDIA, replace as u32, leaks as u32, |r| r as i32;
        set_hidden_mode(mode: HiddenUnits, _world: &mut ee_sim::World) = EE_SCREENS_GAME_MG_SET_HIDDEN_MODE, mode as u32, 0, |_| ();
        mark_hidden_moved(_world: &mut ee_sim::World) = EE_SCREENS_GAME_MG_MARK_HIDDEN_MOVED, 0, 0, |_| ();
        follow_lead(_world: &mut ee_sim::World) = EE_SCREENS_GAME_MG_FOLLOW_LEAD, 0, 0, |_| ();
        set_camera_mode(mode: ZoomMode, _world: &mut ee_sim::World) = EE_SCREENS_GAME_MG_SET_CAMERA_MODE, mode as u32, 0, |_| ();
        save_zoom_style(_world: &mut ee_sim::World) = EE_SCREENS_GAME_MG_ZOOM_STYLE, 0, 0, |_| ();
    }

    fn string(&mut self, id: u32, _world: &mut ee_sim::World) -> Vec<u8> {
        Numbered::string(self, id)
    }
    fn chat_log(&mut self, text: &[u8]) {
        self.put_text(EE_SCREENS_TEXT_MG_CHAT_LOG, 0, text);
    }
    fn quick_load(&mut self, save: QuickSave, not_found: &[u8]) {
        self.put_text(EE_SCREENS_TEXT_MG_QUICK_LOAD, u32::from(save == QuickSave::Auto), not_found);
    }
    fn send(&mut self, message: MainGameMessage, _world: &mut ee_sim::World) -> i32 {
        let (op, a) = match message {
            MainGameMessage::IncrementRallyTimer(timer) => (EE_SCREENS_GAME_MG_RALLY, timer as u32),
            MainGameMessage::KillUnits { all } => (EE_SCREENS_GAME_MG_KILL, u32::from(all)),
            MainGameMessage::AttackPlayers { allies } => (EE_SCREENS_GAME_MG_ATTACK, u32::from(allies)),
            MainGameMessage::GameSpeed(speed) => (EE_SCREENS_GAME_MG_SEND_SPEED, speed.to_bits()),
            MainGameMessage::SetBehavior(behavior) => (EE_SCREENS_GAME_MG_BEHAVIOR, behavior.number()),
        };
        self.call(op, a, 0) as i32
    }
}

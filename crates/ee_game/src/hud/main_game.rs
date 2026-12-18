//! Main game events from the HUD, hot keys and posted requests.
//! The event number identifies the original binding. Actions run on the
//! originating form and borrow the world held for the event.

use crate::lobby::lobby_form::EE_SCREENS_GAME_LE_IS_CLIENT;
use crate::menu::main_game_options::EE_SCREENS_GO_OPEN;
use crate::menu::menus::{EE_SCREENS_OP_OPEN_EVENT, EE_SCREENS_OP_SHOW};
use crate::menu::save_load::{
    EE_SCREENS_GAME_CTS_PROCESSED, EE_SCREENS_GAME_IN_EDITOR, EE_SCREENS_GAME_MULTIPLAYER_SESSION,
};
use crate::menu::settings_form::EE_SCREENS_GAME_IS_SERVER;

// ---- the events (EEScreenEvent::mEvent): the main game form's control events, hot keys and posted events

pub const EE_SCREENS_MG_CANCEL_UI_MODE: u32 = 0x0b01;
/// The media dump (`EEUIEMGDumpLoadedMedia(replace, leaks)`): the main screen's two hot keys, the scenario editor's.
pub const EE_SCREENS_MG_DUMP_MEDIA: u32 = 0x0b02; // (false, true)
pub const EE_SCREENS_MG_DUMP_MEDIA_ALL: u32 = 0x0b03; // (true, true)
pub const EE_SCREENS_MG_DUMP_MEDIA_EDITOR: u32 = 0x0b04; // (false, false)
pub const EE_SCREENS_MG_DUMP_MEDIA_EDITOR_ALL: u32 = 0x0b05; // (true, false)
pub const EE_SCREENS_MG_END_SCENARIO_DIALOG: u32 = 0x0b06;
pub const EE_SCREENS_MG_DISPLAY_STATISTICS: u32 = 0x0b07;
pub const EE_SCREENS_MG_DISPLAY_CIV_BUILDER: u32 = 0x0b08;
pub const EE_SCREENS_MG_DISPLAY_CHAT: u32 = 0x0b09;
pub const EE_SCREENS_MG_DISPLAY_DIPLOMACY: u32 = 0x0b0a;
pub const EE_SCREENS_MG_DISPLAY_OPTIONS: u32 = 0x0b0b;
pub const EE_SCREENS_MG_ENTER_SHIFT: u32 = 0x0b0c;
pub const EE_SCREENS_MG_EXIT_SHIFT: u32 = 0x0b0d;
pub const EE_SCREENS_MG_FLARE: u32 = 0x0b0e;
/// The airport's rally timers (`EEUIEMGIncrementRallyTimer(1..3)`).
pub const EE_SCREENS_MG_RALLY_FIGHTER: u32 = 0x0b0f;
pub const EE_SCREENS_MG_RALLY_BOMBER: u32 = 0x0b10;
pub const EE_SCREENS_MG_RALLY_ATOMIC: u32 = 0x0b11;
pub const EE_SCREENS_MG_ENTER_EDITOR: u32 = 0x0b12;
/// F4: quick save, Shift+F4 quick load, Ctrl+F4 the auto save's load (`EEUIEMGInGameLoadAndSave(0..2)`).
pub const EE_SCREENS_MG_QUICK_SAVE: u32 = 0x0b13;
pub const EE_SCREENS_MG_QUICK_LOAD: u32 = 0x0b14;
pub const EE_SCREENS_MG_AUTO_LOAD: u32 = 0x0b15;
/// F3, the status button's pause and the server's posted pause (`EEUIEMGPauseGame`).
pub const EE_SCREENS_MG_PAUSE: u32 = 0x0b16;
pub const EE_SCREENS_MG_CANCEL_UPDATE_STATE: u32 = 0x0b17;
pub const EE_SCREENS_MG_TOGGLE_CLOCK: u32 = 0x0b18;
pub const EE_SCREENS_MG_KILL: u32 = 0x0b19;
pub const EE_SCREENS_MG_KILL_ALL: u32 = 0x0b1a;
pub const EE_SCREENS_MG_ATTACK: u32 = 0x0b1b;
pub const EE_SCREENS_MG_ATTACK_ALLIES: u32 = 0x0b1c;
pub const EE_SCREENS_MG_TOGGLE_HIDDEN: u32 = 0x0b1d;
/// The period key: follow the lead unit (`EEUIEMGFollowUnit(false)`, its only creator).
pub const EE_SCREENS_MG_FOLLOW: u32 = 0x0b1e;
pub const EE_SCREENS_MG_PERSPECTIVE: u32 = 0x0b1f;
pub const EE_SCREENS_MG_FASTER: u32 = 0x0b20;
pub const EE_SCREENS_MG_SLOWER: u32 = 0x0b21;
/// The behaviour menu (`EEUIEMGUnitBehavior(0, 1, 2, 5)`).
pub const EE_SCREENS_MG_BEHAVIOR_SCOUT: u32 = 0x0b22;
pub const EE_SCREENS_MG_BEHAVIOR_STAND_GROUND: u32 = 0x0b23;
pub const EE_SCREENS_MG_BEHAVIOR_GUARD: u32 = 0x0b24;
pub const EE_SCREENS_MG_BEHAVIOR_AGGRESSIVE: u32 = 0x0b25;
pub const EE_SCREENS_MG_PREVIOUS_MESSAGES: u32 = 0x0b26;
/// The formation menu's eight buttons (`EEUIEFormationChange(0..7)`): this code plus the formation type.
pub const EE_SCREENS_MG_FORMATION: u32 = 0x0b27;

pub fn is_main_game_event(event: u32) -> bool {
    (EE_SCREENS_MG_CANCEL_UI_MODE..=EE_SCREENS_MG_FORMATION + 7).contains(&event)
}

// Remaining toolkit, read-view and HUD message operations.

pub const EE_SCREENS_GAME_MG_UI_STATE: u32 = 0x210; // -> the form's mUIState
pub const EE_SCREENS_GAME_MG_GHOSTS: u32 = 0x211; // -> gWorld.GetNumGhostUnits()
pub const EE_SCREENS_GAME_MG_CURSOR_LOCK: u32 = 0x216; // (locked) the form's mIsCursorLocked
pub const EE_SCREENS_GAME_MG_REFRESH_GROUP: u32 = 0x217; // the manager's main game form (if any): mRefreshGroup
pub const EE_SCREENS_GAME_MG_CURRENT_GROUP: u32 = 0x21a; // (group) the form's mCurrentGroup
pub const EE_SCREENS_GAME_MG_REFRESH_FORM: u32 = 0x21c; // the form's FnE123D
pub const EE_SCREENS_GAME_MG_CIV_BUILDER: u32 = 0x21d; // -> PostDisplayCivBuilder()
pub const EE_SCREENS_GAME_MG_HAS_PLAYER: u32 = 0x21e; // -> gWorld.GetCurrentPlayer() != NULL
pub const EE_SCREENS_GAME_MG_AIRPORT_SELECTED: u32 = 0x220; // -> an airport among the current player's selection
pub const EE_SCREENS_GAME_MG_RALLY: u32 = 0x221; // (timer) EEMIncrementRallyTimer
pub const EE_SCREENS_GAME_MG_HOT_KEY_MODE: u32 = 0x222; // -> the manager's main game form's mHotKeyMode
pub const EE_SCREENS_GAME_MG_DIALOG_SHOWN: u32 = 0x226; // -> the dialog message control shown, or a cinematic
pub const EE_SCREENS_GAME_MG_CLOCK: u32 = 0x227; // -> the form's mClockMode
pub const EE_SCREENS_GAME_MG_SET_CLOCK: u32 = 0x228; // (mode)
pub const EE_SCREENS_GAME_MG_KILL: u32 = 0x229; // (all) EEMKillUnit -> the input's result
pub const EE_SCREENS_GAME_MG_ATTACK: u32 = 0x22a; // (allies) EEMAttackPlayers for the current player -> the result
pub const EE_SCREENS_GAME_MG_HIDDEN_MODE: u32 = 0x22b; // -> gHiddenUnitsMode
pub const EE_SCREENS_GAME_MG_CAMERA_MODE: u32 = 0x22f; // -> the camera's mMode
pub const EE_SCREENS_GAME_MG_LOCK_SPEED: u32 = 0x232; // -> the game options' speed lock
pub const EE_SCREENS_GAME_MG_GAME_SPEED: u32 = 0x233; // -> the world's speed (float bits)
pub const EE_SCREENS_GAME_MG_SPEED_TABLE: u32 = 0x234; // (0 step, 1 lowest, 2 highest) -> float bits
pub const EE_SCREENS_GAME_MG_SEND_SPEED: u32 = 0x235; // (bits) EEMGameSpeed
pub const EE_SCREENS_GAME_MG_BEHAVIOR: u32 = 0x237; // (behaviour) EEMSetUnitBehavior
pub const EE_SCREENS_GAME_MG_CLOSE_BEHAVIORS: u32 = 0x238; // the main game form's group 9 off, background 0x97 hidden
pub const EE_SCREENS_GAME_MG_COPY_BITMAPS: u32 = 0x239; // (to, from) the main game form's button bitmaps
/// Texts (ee_screenscpp_put_text).
pub const EE_SCREENS_TEXT_MG_CHAT_LOG: u32 = 0x72; // AddChatLogEntry(text, 0)
/// (auto) the last quick (or auto) save's load; the text is the not-found message, shown when its file is missing.
pub const EE_SCREENS_TEXT_MG_QUICK_LOAD: u32 = 0x73;

// the controls (ee/EEUIManager.h), forms and strings (ee/EEStringIDs.h)
const MG_CANCEL_UI_MODE: u32 = 244;
const MG_BEHAVIOR_STAND_GROUND: u32 = 228;
const MG_BEHAVIOR_AGGRESSIVE: u32 = 229;
const MG_BEHAVIOR_SCOUT: u32 = 232;
const MG_BEHAVIOR_GUARD: u32 = 233;
const MG_COMMAND_BUTTONS: u32 = 0x4e;
const MG_COMMAND_BEHAVIOR: u32 = 0x1d;
const MG_COMMAND_FORMATION: u32 = 30;
/// The formation menu's buttons, one per formation type (`kMainGameFormationShortLine` ..).
const MG_FORMATION_BUTTONS: u32 = 236;
const MG_SHOWN: u32 = 1;
const MG_HIDDEN: u32 = 0;
const MG_FORM_CHAT: u32 = 18;
const MG_FORM_DIPLOMACY: u32 = 27;
const MG_FORM_OPTIONS: u32 = 28;
const MG_FORM_CHAT_LOG: u32 = 29;
const MG_UI_STATE_GATE: u32 = 0xb;
const MG_UI_STATE_FLARE: i32 = 0x12;
const IDS_FILE_NAME_NOT_FOUND: u32 = 10019;
const IDS_QUICK_LOAD_IS_FOR_SINGLE_PLAYER: u32 = 30664;
const IDS_QUICK_SAVE_AND_LOAD_ARE_ONLY: u32 = 30665;
const IDS_NORMAL_HIDDEN_UNITS_MODE: u32 = 8618;
const IDS_BUILDINGS_ALWAYS_TRANSPARENT: u32 = 8619;
const IDS_BUILDINGS_ALWAYS_OPAQUE: u32 = 8620;
const IDS_EPIC_ZOOM_MODE: u32 = 8616;
const IDS_ISOMETRIC_ZOOM_MODE: u32 = 8617;
const IDS_NORMAL_ZOOM_MODE: u32 = 8615;

/// Actions that use the current event's world and, where needed, its form.
pub trait MainGameActions {
    fn clear_ghosts(&mut self, world: &mut ee_sim::World);
    fn clear_gate_ghosts(&mut self, world: &mut ee_sim::World);
    fn set_ui_state(&mut self, state: i32, world: &mut ee_sim::World);
    fn reset_pointer(&mut self, world: &mut ee_sim::World);
    fn dump_media(&mut self, replace: bool, leaks: bool, world: &mut ee_sim::World) -> i32;
    fn show_dialog(&mut self, world: &mut ee_sim::World) -> i32;
    fn set_entity_group(&mut self, group: u32, world: &mut ee_sim::World);
    fn set_shift(&mut self, pressed: bool, world: &mut ee_sim::World);
    fn enter_editor(&mut self, world: &mut ee_sim::World) -> i32;
    fn quick_save(&mut self, world: &mut ee_sim::World);
    fn set_hidden_mode(&mut self, mode: u32, world: &mut ee_sim::World);
    fn mark_hidden_moved(&mut self, world: &mut ee_sim::World);
    fn follow_lead(&mut self, world: &mut ee_sim::World);
    fn set_camera_mode(&mut self, mode: u32, world: &mut ee_sim::World);
    fn save_zoom_style(&mut self, world: &mut ee_sim::World);
    fn selected_command(&mut self, index: u32, world: &mut ee_sim::World) -> u32;
    fn set_formation(&mut self, formation: i32, world: &mut ee_sim::World);
    fn post_user_pause(&mut self, world: &mut ee_sim::World);
}

/// Toolkit controls, world queries and HUD messages.
pub trait MainGameHost {
    #[cfg(not(test))]
    fn switch_screen(&mut self, id: u32, world: &mut ee_sim::World);
    #[cfg(test)]
    fn switch_screen(&mut self, id: u32, world: &mut ee_sim::World) {
        self.call(crate::menu::menus::EE_SCREENS_OP_SWITCH, id, 0, world);
    }

    /// `EE_SCREENS_OP_*` / `EE_SCREENS_GAME_*` with up to three arguments and an answer.
    fn call(&mut self, op: u32, a: u32, b: u32, sim_world: &mut ee_sim::World) -> u32;
    /// A text into the game.
    fn put_text(&mut self, which: u32, arg: u32, text: &[u8], sim_world: &mut ee_sim::World);
    /// A resource string.
    fn string(&mut self, id: u32, sim_world: &mut ee_sim::World) -> Vec<u8>;
}

fn op<H: MainGameHost + ?Sized>(h: &mut H, op: u32, sim_world: &mut ee_sim::World) -> u32 {
    h.call(op, 0, 0, sim_world)
}
fn chat_log<H: MainGameHost + ?Sized>(h: &mut H, id: u32, sim_world: &mut ee_sim::World) {
    let text = h.string(id, sim_world);
    h.put_text(EE_SCREENS_TEXT_MG_CHAT_LOG, 0, &text, sim_world);
}
fn f32_of(bits: u32) -> f32 {
    f32::from_bits(bits)
}

/// `EEUIEMGDisplayOptions`: the in-game options menu with its open event.
fn display_options<H: MainGameHost + ?Sized>(h: &mut H, sim_world: &mut ee_sim::World) {
    h.call(EE_SCREENS_OP_OPEN_EVENT, MG_FORM_OPTIONS, EE_SCREENS_GO_OPEN, sim_world);
    h.switch_screen(MG_FORM_OPTIONS, sim_world);
}

/// The ghost units cleared, the mode, the pointer and the cursor lock reset (the cancel's and Escape's common part).
fn reset_mode<H: MainGameHost + MainGameActions + ?Sized>(h: &mut H, sim_world: &mut ee_sim::World) {
    h.set_ui_state(0, sim_world);
    h.reset_pointer(sim_world);
    h.call(EE_SCREENS_GAME_MG_CURSOR_LOCK, 0, 0, sim_world);
}

/// `EEUIEMGChangeGameSpeed`: one step up or down within the world table's range (none past it), unless locked.
fn change_speed<H: MainGameHost + ?Sized>(h: &mut H, faster: bool, sim_world: &mut ee_sim::World) {
    if op(h, EE_SCREENS_GAME_MG_LOCK_SPEED, sim_world) != 0 {
        return;
    }
    let speed = f32_of(op(h, EE_SCREENS_GAME_MG_GAME_SPEED, sim_world));
    let step = f32_of(h.call(EE_SCREENS_GAME_MG_SPEED_TABLE, 0, 0, sim_world));
    let mut delta = 0.0f32;
    if faster {
        if speed + step <= f32_of(h.call(EE_SCREENS_GAME_MG_SPEED_TABLE, 2, 0, sim_world)) {
            delta = step;
        }
    } else if speed - step >= f32_of(h.call(EE_SCREENS_GAME_MG_SPEED_TABLE, 1, 0, sim_world)) {
        delta = -step;
    }
    h.call(EE_SCREENS_GAME_MG_SEND_SPEED, (speed + delta).to_bits(), 0, sim_world);
    if delta != 0.0 {
        let text = format!("Game speed: {:.1}x", speed + delta);
        crate::gamecpp::wstr::add_chat_text(text.as_bytes());
    }
}

// SGVW compares the exact historic command index and the three unused operands.
const SELECTED_COMMAND_TRACE_ID: u32 = 0x236;

pub(super) fn selected_command_record(index: u32, command: u32) -> String {
    format!("C {SELECTED_COMMAND_TRACE_ID} {index} 0 0 0 -> {command}")
}

/// Commands must be read before the action can change the selected unit.
fn selected_commands<H: MainGameActions + ?Sized>(h: &mut H, world: &mut ee_sim::World) -> [u32; 9] {
    std::array::from_fn(|index| h.selected_command(index as u32, world))
}

/// `EEUIEMGUnitBehavior`: the behaviour sent, the menu closed, the chosen behaviour's bitmaps on the selected unit's
/// first behaviour command button.
fn unit_behavior<H: MainGameHost + MainGameActions + ?Sized>(h: &mut H, behavior: u32, sim_world: &mut ee_sim::World) {
    // (the unit's commands as the original read them: before the message)
    let commands = selected_commands(h, sim_world);
    h.call(EE_SCREENS_GAME_MG_BEHAVIOR, behavior, 0, sim_world);
    op(h, EE_SCREENS_GAME_MG_CLOSE_BEHAVIORS, sim_world);
    let Some(i) = commands.iter().position(|&c| c == MG_COMMAND_BEHAVIOR) else {
        return;
    };
    let from = match behavior {
        0 => MG_BEHAVIOR_SCOUT,
        1 => MG_BEHAVIOR_STAND_GROUND,
        2 => MG_BEHAVIOR_GUARD,
        _ => MG_BEHAVIOR_AGGRESSIVE,
    };
    h.call(EE_SCREENS_GAME_MG_COPY_BITMAPS, MG_COMMAND_BUTTONS + i as u32, from, sim_world);
}

/// `EEUIEFormationChange`: the formation set and posted, the menu closed, the chosen formation's bitmaps on the
/// selected unit's first formation command button.
fn formation_change<H: MainGameHost + MainGameActions + ?Sized>(
    h: &mut H,
    formation: u32,
    sim_world: &mut ee_sim::World,
) {
    // (the unit as the original took it: before the formation; its class's commands do not change)
    let commands = selected_commands(h, sim_world);
    h.set_formation(formation as i32, sim_world);
    if let Some(i) = commands.iter().position(|&c| c == MG_COMMAND_FORMATION) {
        h.call(
            EE_SCREENS_GAME_MG_COPY_BITMAPS,
            MG_COMMAND_BUTTONS + i as u32,
            MG_FORMATION_BUTTONS + formation,
            sim_world,
        );
    }
}

/// `EEUIEMGInGameLoadAndSave`: the host's quick save or load of a running game (the loads in single player only); a
/// client is told they are the host's.
fn load_and_save<H: MainGameHost + MainGameActions + ?Sized>(h: &mut H, mode: u32, sim_world: &mut ee_sim::World) {
    if op(h, EE_SCREENS_GAME_IS_SERVER, sim_world) != 0 && op(h, EE_SCREENS_GAME_CTS_PROCESSED, sim_world) > 0 {
        if mode == 0 {
            h.quick_save(sim_world);
        } else if op(h, EE_SCREENS_GAME_MULTIPLAYER_SESSION, sim_world) == 0 {
            // (the not-found message goes with the load: the host shows it before the file goes)
            let text = h.string(IDS_FILE_NAME_NOT_FOUND, sim_world);
            h.put_text(EE_SCREENS_TEXT_MG_QUICK_LOAD, (mode == 2) as u32, &text, sim_world);
        } else {
            chat_log(h, IDS_QUICK_LOAD_IS_FOR_SINGLE_PLAYER, sim_world);
        }
    } else if op(h, EE_SCREENS_GAME_LE_IS_CLIENT, sim_world) != 0 && op(h, EE_SCREENS_GAME_CTS_PROCESSED, sim_world) > 0
    {
        chat_log(h, IDS_QUICK_SAVE_AND_LOAD_ARE_ONLY, sim_world);
    }
}

/// One of the main game form's events; `None` for another form's, else its `ProcessEvent` result.
pub fn dispatch<H: MainGameHost + MainGameActions + ?Sized>(
    h: &mut H,
    event: u32,
    sim_world: &mut ee_sim::World,
) -> Option<i32> {
    if !is_main_game_event(event) {
        return None;
    }
    let mut result: i32 = 0;
    let signed = |v: u32| v as i32;
    match event {
        EE_SCREENS_MG_CANCEL_UI_MODE => {
            if op(h, EE_SCREENS_GAME_MG_UI_STATE, sim_world) != MG_UI_STATE_GATE {
                if op(h, EE_SCREENS_GAME_MG_GHOSTS, sim_world) > 0 {
                    h.clear_ghosts(sim_world);
                }
            } else {
                h.clear_gate_ghosts(sim_world);
            }
            reset_mode(h, sim_world);
            h.call(EE_SCREENS_OP_SHOW, MG_CANCEL_UI_MODE, MG_HIDDEN, sim_world);
            op(h, EE_SCREENS_GAME_MG_REFRESH_GROUP, sim_world);
        }
        EE_SCREENS_MG_DUMP_MEDIA..=EE_SCREENS_MG_DUMP_MEDIA_EDITOR_ALL => {
            let n = event - EE_SCREENS_MG_DUMP_MEDIA;
            result = h.dump_media(n & 1 != 0, n < 2, sim_world);
        }
        EE_SCREENS_MG_END_SCENARIO_DIALOG => result = h.show_dialog(sim_world),
        EE_SCREENS_MG_DISPLAY_STATISTICS => {
            h.call(EE_SCREENS_GAME_MG_CURRENT_GROUP, 1, 0, sim_world);
            h.set_entity_group(2, sim_world);
            op(h, EE_SCREENS_GAME_MG_REFRESH_FORM, sim_world);
        }
        EE_SCREENS_MG_DISPLAY_CIV_BUILDER => result = signed(op(h, EE_SCREENS_GAME_MG_CIV_BUILDER, sim_world)),
        EE_SCREENS_MG_DISPLAY_CHAT | EE_SCREENS_MG_DISPLAY_DIPLOMACY => {
            if op(h, EE_SCREENS_GAME_MG_HAS_PLAYER, sim_world) != 0 {
                let form = if event == EE_SCREENS_MG_DISPLAY_CHAT { MG_FORM_CHAT } else { MG_FORM_DIPLOMACY };
                h.switch_screen(form, sim_world);
            }
        }
        EE_SCREENS_MG_DISPLAY_OPTIONS => display_options(h, sim_world),
        EE_SCREENS_MG_ENTER_SHIFT | EE_SCREENS_MG_EXIT_SHIFT => {
            h.set_shift(event == EE_SCREENS_MG_ENTER_SHIFT, sim_world);
        }
        EE_SCREENS_MG_FLARE => {
            h.set_ui_state(MG_UI_STATE_FLARE, sim_world);
            h.call(EE_SCREENS_OP_SHOW, MG_CANCEL_UI_MODE, MG_SHOWN, sim_world);
            op(h, EE_SCREENS_GAME_MG_REFRESH_GROUP, sim_world);
        }
        EE_SCREENS_MG_RALLY_FIGHTER..=EE_SCREENS_MG_RALLY_ATOMIC => {
            if op(h, EE_SCREENS_GAME_MG_AIRPORT_SELECTED, sim_world) != 0 {
                h.call(EE_SCREENS_GAME_MG_RALLY, event - EE_SCREENS_MG_RALLY_FIGHTER + 1, 0, sim_world);
            }
        }
        EE_SCREENS_MG_ENTER_EDITOR => {
            if op(h, EE_SCREENS_GAME_IS_SERVER, sim_world) != 0
                && op(h, EE_SCREENS_GAME_CTS_PROCESSED, sim_world) > 0
                && op(h, EE_SCREENS_GAME_MULTIPLAYER_SESSION, sim_world) == 0
                && (op(h, EE_SCREENS_GAME_IN_EDITOR, sim_world) != 0
                    || op(h, EE_SCREENS_GAME_MG_HOT_KEY_MODE, sim_world) > 0)
            {
                result = h.enter_editor(sim_world);
            }
        }
        EE_SCREENS_MG_QUICK_SAVE..=EE_SCREENS_MG_AUTO_LOAD => {
            load_and_save(h, event - EE_SCREENS_MG_QUICK_SAVE, sim_world)
        }
        EE_SCREENS_MG_PAUSE => {
            if op(h, EE_SCREENS_GAME_CTS_PROCESSED, sim_world) > 0 && op(h, EE_SCREENS_GAME_IS_SERVER, sim_world) != 0 {
                h.post_user_pause(sim_world);
            }
        }
        EE_SCREENS_MG_CANCEL_UPDATE_STATE => {
            if op(h, EE_SCREENS_GAME_MG_UI_STATE, sim_world) != 0 {
                h.clear_ghosts(sim_world);
                reset_mode(h, sim_world);
            } else if op(h, EE_SCREENS_GAME_MG_DIALOG_SHOWN, sim_world) != 0 {
                result = h.show_dialog(sim_world);
            } else {
                // divergence (the original's): Escape with no mode and no message opens the in-game menu
                display_options(h, sim_world);
            }
        }
        EE_SCREENS_MG_TOGGLE_CLOCK => {
            let next = match op(h, EE_SCREENS_GAME_MG_CLOCK, sim_world) {
                1 => 2,
                2 => 0,
                _ => 1,
            };
            h.call(EE_SCREENS_GAME_MG_SET_CLOCK, next, 0, sim_world);
        }
        EE_SCREENS_MG_KILL | EE_SCREENS_MG_KILL_ALL => {
            result = signed(h.call(EE_SCREENS_GAME_MG_KILL, (event == EE_SCREENS_MG_KILL_ALL) as u32, 0, sim_world));
        }
        EE_SCREENS_MG_ATTACK | EE_SCREENS_MG_ATTACK_ALLIES => {
            if op(h, EE_SCREENS_GAME_MULTIPLAYER_SESSION, sim_world) == 0 {
                result = signed(h.call(
                    EE_SCREENS_GAME_MG_ATTACK,
                    (event == EE_SCREENS_MG_ATTACK_ALLIES) as u32,
                    0,
                    sim_world,
                ));
            }
        }
        EE_SCREENS_MG_TOGGLE_HIDDEN => {
            let (next, id) = match op(h, EE_SCREENS_GAME_MG_HIDDEN_MODE, sim_world) {
                0 => (1, IDS_NORMAL_HIDDEN_UNITS_MODE),
                1 => (2, IDS_BUILDINGS_ALWAYS_TRANSPARENT),
                _ => (0, IDS_BUILDINGS_ALWAYS_OPAQUE),
            };
            h.set_hidden_mode(next, sim_world);
            let text = h.string(id, sim_world);
            if next == 1 {
                h.mark_hidden_moved(sim_world);
            }
            h.put_text(EE_SCREENS_TEXT_MG_CHAT_LOG, 0, &text, sim_world);
        }
        EE_SCREENS_MG_FOLLOW => {
            h.follow_lead(sim_world);
        }
        EE_SCREENS_MG_PERSPECTIVE => {
            let (next, id) = match op(h, EE_SCREENS_GAME_MG_CAMERA_MODE, sim_world) {
                0 => (1, IDS_EPIC_ZOOM_MODE),
                1 => (2, IDS_ISOMETRIC_ZOOM_MODE),
                _ => (0, IDS_NORMAL_ZOOM_MODE),
            };
            h.set_camera_mode(next, sim_world);
            let text = h.string(id, sim_world);
            h.save_zoom_style(sim_world);
            h.put_text(EE_SCREENS_TEXT_MG_CHAT_LOG, 0, &text, sim_world);
        }
        EE_SCREENS_MG_FASTER | EE_SCREENS_MG_SLOWER => change_speed(h, event == EE_SCREENS_MG_FASTER, sim_world),
        EE_SCREENS_MG_BEHAVIOR_SCOUT => unit_behavior(h, 0, sim_world),
        EE_SCREENS_MG_BEHAVIOR_STAND_GROUND => unit_behavior(h, 1, sim_world),
        EE_SCREENS_MG_BEHAVIOR_GUARD => unit_behavior(h, 2, sim_world),
        EE_SCREENS_MG_BEHAVIOR_AGGRESSIVE => unit_behavior(h, 5, sim_world),
        EE_SCREENS_MG_PREVIOUS_MESSAGES => {
            h.switch_screen(MG_FORM_CHAT_LOG, sim_world);
        }
        _ if (EE_SCREENS_MG_FORMATION..EE_SCREENS_MG_FORMATION + 8).contains(&event) => {
            formation_change(h, event - EE_SCREENS_MG_FORMATION, sim_world)
        }
        _ => return None,
    }
    Some(result)
}

#[cfg(test)]
mod replay;
#[cfg(test)]
pub use replay::*;

#[cfg(test)]
mod golden;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn events() {
        assert!(
            is_main_game_event(EE_SCREENS_MG_CANCEL_UI_MODE) && is_main_game_event(EE_SCREENS_MG_PREVIOUS_MESSAGES)
        );
        assert!(is_main_game_event(EE_SCREENS_MG_FORMATION) && is_main_game_event(EE_SCREENS_MG_FORMATION + 7));
        assert!(!is_main_game_event(0x0b00) && !is_main_game_event(0x0b2f));
    }

    #[test]
    fn formation_reads_all_nine_commands_before_replacing_the_group() {
        struct Selection(Vec<(u32, u32, u32)>);
        impl MainGameHost for Selection {
            fn call(&mut self, op: u32, a: u32, b: u32, _: &mut ee_sim::World) -> u32 {
                self.0.push((op, a, b));
                if op == EE_SCREENS_GAME_MG_SELECTED_COMMAND && matches!(a, 2 | 6) {
                    MG_COMMAND_FORMATION
                } else {
                    0
                }
            }
            fn put_text(&mut self, _: u32, _: u32, _: &[u8], _: &mut ee_sim::World) {
                unreachable!()
            }
            fn string(&mut self, _: u32, _: &mut ee_sim::World) -> Vec<u8> {
                unreachable!()
            }
        }
        let mut selection = Selection(Vec::new());
        dispatch(&mut selection, EE_SCREENS_MG_FORMATION + 7, &mut ee_sim::World::new()).unwrap();
        let mut expected: Vec<_> = (0..9).map(|i| (EE_SCREENS_GAME_MG_SELECTED_COMMAND, i, 0)).collect();
        expected.push((EE_SCREENS_GAME_MG_SET_FORMATION, 7, 0));
        expected.push((EE_SCREENS_GAME_MG_COPY_BITMAPS, MG_COMMAND_BUTTONS + 2, MG_FORMATION_BUTTONS + 7));
        assert_eq!(selection.0, expected);
        assert_eq!(selected_command_record(2, MG_COMMAND_FORMATION), "C 566 2 0 0 0 -> 30");
    }

    #[test]
    fn speed_steps_stay_in_range() {
        let sim_world = &mut ee_sim::World::new();
        struct H(Vec<(u32, u32)>, [f32; 4], bool);
        impl MainGameHost for H {
            fn call(&mut self, op: u32, a: u32, _b: u32, _sim_world: &mut ee_sim::World) -> u32 {
                match op {
                    EE_SCREENS_GAME_MG_LOCK_SPEED => self.2 as u32,
                    EE_SCREENS_GAME_MG_GAME_SPEED => self.1[0].to_bits(),
                    EE_SCREENS_GAME_MG_SPEED_TABLE => self.1[1 + a as usize].to_bits(),
                    _ => {
                        self.0.push((op, a));
                        0
                    }
                }
            }
            fn put_text(&mut self, _: u32, _: u32, _: &[u8], _sim_world: &mut ee_sim::World) {}
            fn string(&mut self, _: u32, _sim_world: &mut ee_sim::World) -> Vec<u8> {
                Vec::new()
            }
        }
        let mut h = H(Vec::new(), [1.0, 0.5, 0.5, 1.5], false);
        dispatch(&mut h, EE_SCREENS_MG_FASTER, sim_world);
        dispatch(&mut h, EE_SCREENS_MG_SLOWER, sim_world);
        h.1[0] = 1.25;
        dispatch(&mut h, EE_SCREENS_MG_FASTER, sim_world);
        h.2 = true;
        dispatch(&mut h, EE_SCREENS_MG_FASTER, sim_world);
        let sent: Vec<f32> = h.0.iter().map(|&(_, a)| f32::from_bits(a)).collect();
        assert_eq!(sent, vec![1.5, 0.5, 1.25]);
    }
}

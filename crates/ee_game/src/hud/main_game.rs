//! Main game events from the HUD, hot keys and posted requests.
//! The event number identifies the original binding. Actions run on the
//! originating form and borrow the world held for the event.

use crate::hud::main_group::Behavior;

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

// The reads of the screens' shared view (`ui_host/game_view.rs`), by the numbers the world trace writes.

pub const EE_SCREENS_GAME_MG_GHOSTS: u32 = 0x211;
pub const EE_SCREENS_GAME_MG_HAS_PLAYER: u32 = 0x21e;
pub const EE_SCREENS_GAME_MG_AIRPORT_SELECTED: u32 = 0x220;
pub const EE_SCREENS_GAME_MG_HOT_KEY_MODE: u32 = 0x222;
pub const EE_SCREENS_GAME_MG_HIDDEN_MODE: u32 = 0x22b;
pub const EE_SCREENS_GAME_MG_CAMERA_MODE: u32 = 0x22f;
pub const EE_SCREENS_GAME_MG_LOCK_SPEED: u32 = 0x232;
pub const EE_SCREENS_GAME_MG_GAME_SPEED: u32 = 0x233; // (float bits)
pub const EE_SCREENS_GAME_MG_SPEED_TABLE: u32 = 0x234; // (0 step, 1 lowest, 2 highest) -> float bits

// the controls (ee/EEUIManager.h), forms and strings (ee/EEStringIDs.h)
const MG_BEHAVIOR_STAND_GROUND: u32 = 228;
const MG_BEHAVIOR_AGGRESSIVE: u32 = 229;
const MG_BEHAVIOR_SCOUT: u32 = 232;
const MG_BEHAVIOR_GUARD: u32 = 233;
const MG_COMMAND_BUTTONS: u32 = 0x4e;
const MG_COMMAND_BEHAVIOR: u32 = 0x1d;
const MG_COMMAND_FORMATION: u32 = 30;
/// The formation menu's buttons, one per formation type (`kMainGameFormationShortLine` ..).
const MG_FORMATION_BUTTONS: u32 = 236;
const MG_FORM_CHAT: u32 = 18;
const MG_FORM_DIPLOMACY: u32 = 27;
const MG_FORM_OPTIONS: u32 = 28;
const MG_FORM_CHAT_LOG: u32 = 29;
const MG_UI_STATE_GATE: i32 = 0xb;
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

/// The airport's three rally timers, by the number their message carries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RallyTimer {
    Fighter = 1,
    Bomber,
    Atomic,
}

/// The entries of the world's game speed table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpeedEntry {
    Step,
    Lowest,
    Highest,
}

/// The save a quick load takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuickSave {
    Last,
    Auto,
}

/// The input messages of the main game's events.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MainGameMessage {
    IncrementRallyTimer(RallyTimer),
    KillUnits {
        all: bool,
    },
    /// The current player attacks the others (its allies too).
    AttackPlayers {
        allies: bool,
    },
    GameSpeed(f32),
    SetBehavior(Behavior),
}

/// What the events read and do: the session, the world, the main game's form and the HUD's controls.
pub trait MainGameHost {
    fn is_server(&mut self, world: &ee_sim::World) -> bool;
    fn is_client(&mut self, world: &ee_sim::World) -> bool;
    fn is_multiplayer(&mut self, world: &ee_sim::World) -> bool;
    /// The communications ticks the simulation has processed: 0 before a game runs.
    fn ticks_processed(&mut self, world: &ee_sim::World) -> u32;
    fn in_editor(&mut self) -> bool;
    fn has_player(&mut self, world: &ee_sim::World) -> bool;
    fn airport_selected(&mut self, world: &ee_sim::World) -> bool;
    fn hot_key_mode(&mut self, world: &ee_sim::World) -> u32;
    fn hidden_mode(&mut self, world: &ee_sim::World) -> u32;
    fn camera_mode(&mut self, world: &ee_sim::World) -> u32;
    fn speed_locked(&mut self, world: &ee_sim::World) -> bool;
    fn game_speed(&mut self, world: &ee_sim::World) -> f32;
    fn speed_entry(&mut self, entry: SpeedEntry, world: &ee_sim::World) -> f32;
    fn string(&mut self, id: u32, world: &mut ee_sim::World) -> Vec<u8>;

    fn ui_state(&mut self) -> i32;
    fn set_ui_state(&mut self, state: i32, world: &mut ee_sim::World);
    fn ghosts(&mut self, world: &ee_sim::World) -> u32;
    fn clear_ghosts(&mut self, world: &mut ee_sim::World);
    fn clear_gate_ghosts(&mut self, world: &mut ee_sim::World);
    fn reset_pointer(&mut self, world: &mut ee_sim::World);
    fn unlock_cursor(&mut self);
    /// The button that leaves the current mouse mode.
    fn show_cancel(&mut self, shown: bool);
    fn refresh_group(&mut self);
    fn set_current_group(&mut self, group: u32);
    fn set_entity_group(&mut self, group: u32, world: &mut ee_sim::World);

    fn clock_mode(&mut self) -> u32;
    fn set_clock_mode(&mut self, mode: u32);
    /// The nine command buttons' commands of the selected unit.
    fn selected_command(&mut self, index: u32, world: &mut ee_sim::World) -> u32;
    fn close_behaviors(&mut self);
    /// Gives the command button at `slot` the look of the menu button `source`.
    fn copy_button_look(&mut self, slot: u32, source: u32);

    fn switch_screen(&mut self, id: u32);
    /// Whether the scenario's message is shown, or a cinematic runs.
    fn dialog_shown(&mut self, world: &ee_sim::World) -> bool;
    fn show_dialog(&mut self, world: &mut ee_sim::World) -> i32;
    fn open_civ_builder(&mut self) -> i32;
    fn chat_log(&mut self, text: &[u8]);

    /// The input's result.
    fn send(&mut self, message: MainGameMessage, world: &mut ee_sim::World) -> i32;
    fn set_formation(&mut self, formation: i32, world: &mut ee_sim::World);
    fn set_shift(&mut self, pressed: bool, world: &mut ee_sim::World);
    fn post_user_pause(&mut self, world: &mut ee_sim::World);
    fn enter_editor(&mut self, world: &mut ee_sim::World) -> i32;
    fn quick_save(&mut self, world: &mut ee_sim::World);
    /// Loads that save; the text is shown when its file is missing.
    fn quick_load(&mut self, save: QuickSave, not_found: &[u8]);
    fn dump_media(&mut self, replace: bool, leaks: bool, world: &mut ee_sim::World) -> i32;

    fn set_hidden_mode(&mut self, mode: u32, world: &mut ee_sim::World);
    fn mark_hidden_moved(&mut self, world: &mut ee_sim::World);
    fn follow_lead(&mut self, world: &mut ee_sim::World);
    fn set_camera_mode(&mut self, mode: u32, world: &mut ee_sim::World);
    fn save_zoom_style(&mut self, world: &mut ee_sim::World);
}

fn chat_log<H: MainGameHost + ?Sized>(h: &mut H, id: u32, sim_world: &mut ee_sim::World) {
    let text = h.string(id, sim_world);
    h.chat_log(&text);
}

/// The mode, the pointer and the cursor lock reset (the cancel's and Escape's common part).
fn reset_mode<H: MainGameHost + ?Sized>(h: &mut H, sim_world: &mut ee_sim::World) {
    h.set_ui_state(0, sim_world);
    h.reset_pointer(sim_world);
    h.unlock_cursor();
}

/// `EEUIEMGChangeGameSpeed`: one step up or down within the world table's range (none past it), unless locked.
fn change_speed<H: MainGameHost + ?Sized>(h: &mut H, faster: bool, sim_world: &mut ee_sim::World) {
    if h.speed_locked(sim_world) {
        return;
    }
    let speed = h.game_speed(sim_world);
    let step = h.speed_entry(SpeedEntry::Step, sim_world);
    let mut delta = 0.0f32;
    if faster {
        if speed + step <= h.speed_entry(SpeedEntry::Highest, sim_world) {
            delta = step;
        }
    } else if speed - step >= h.speed_entry(SpeedEntry::Lowest, sim_world) {
        delta = -step;
    }
    h.send(MainGameMessage::GameSpeed(speed + delta), sim_world);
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
fn selected_commands<H: MainGameHost + ?Sized>(h: &mut H, world: &mut ee_sim::World) -> [u32; 9] {
    std::array::from_fn(|index| h.selected_command(index as u32, world))
}

/// `EEUIEMGUnitBehavior`: the behaviour sent, the menu closed, the chosen behaviour's bitmaps on the selected unit's
/// first behaviour command button.
fn unit_behavior<H: MainGameHost + ?Sized>(h: &mut H, behavior: Behavior, sim_world: &mut ee_sim::World) {
    // (the unit's commands as the original read them: before the message)
    let commands = selected_commands(h, sim_world);
    h.send(MainGameMessage::SetBehavior(behavior), sim_world);
    h.close_behaviors();
    let Some(i) = commands.iter().position(|&c| c == MG_COMMAND_BEHAVIOR) else {
        return;
    };
    let from = match behavior {
        Behavior::Scout => MG_BEHAVIOR_SCOUT,
        Behavior::StandGround => MG_BEHAVIOR_STAND_GROUND,
        Behavior::Guard => MG_BEHAVIOR_GUARD,
        Behavior::Aggressive => MG_BEHAVIOR_AGGRESSIVE,
    };
    h.copy_button_look(MG_COMMAND_BUTTONS + i as u32, from);
}

/// `EEUIEFormationChange`: the formation set and posted, the menu closed, the chosen formation's bitmaps on the
/// selected unit's first formation command button.
fn formation_change<H: MainGameHost + ?Sized>(h: &mut H, formation: u32, sim_world: &mut ee_sim::World) {
    // (the unit as the original took it: before the formation; its class's commands do not change)
    let commands = selected_commands(h, sim_world);
    h.set_formation(formation as i32, sim_world);
    if let Some(i) = commands.iter().position(|&c| c == MG_COMMAND_FORMATION) {
        h.copy_button_look(MG_COMMAND_BUTTONS + i as u32, MG_FORMATION_BUTTONS + formation);
    }
}

fn rally<H: MainGameHost + ?Sized>(h: &mut H, timer: RallyTimer, sim_world: &mut ee_sim::World) {
    if h.airport_selected(sim_world) {
        h.send(MainGameMessage::IncrementRallyTimer(timer), sim_world);
    }
}

/// Whether this machine hosts a running game.
fn hosts_game<H: MainGameHost + ?Sized>(h: &mut H, world: &ee_sim::World) -> bool {
    h.is_server(world) && h.ticks_processed(world) > 0
}

/// `EEUIEMGInGameLoadAndSave`: the host's quick save, or load (`Some`) of a running game (the loads in single player
/// only); a client is told they are the host's.
fn load_and_save<H: MainGameHost + ?Sized>(h: &mut H, load: Option<QuickSave>, sim_world: &mut ee_sim::World) {
    if hosts_game(h, sim_world) {
        let Some(save) = load else {
            h.quick_save(sim_world);
            return;
        };
        if h.is_multiplayer(sim_world) {
            chat_log(h, IDS_QUICK_LOAD_IS_FOR_SINGLE_PLAYER, sim_world);
        } else {
            let text = h.string(IDS_FILE_NAME_NOT_FOUND, sim_world);
            h.quick_load(save, &text);
        }
    } else if h.is_client(sim_world) && h.ticks_processed(sim_world) > 0 {
        chat_log(h, IDS_QUICK_SAVE_AND_LOAD_ARE_ONLY, sim_world);
    }
}

/// One of the main game form's events; `None` for another form's, else its `ProcessEvent` result.
pub fn dispatch<H: MainGameHost + ?Sized>(h: &mut H, event: u32, sim_world: &mut ee_sim::World) -> Option<i32> {
    if !is_main_game_event(event) {
        return None;
    }
    let mut result: i32 = 0;
    match event {
        EE_SCREENS_MG_CANCEL_UI_MODE => {
            if h.ui_state() != MG_UI_STATE_GATE {
                if h.ghosts(sim_world) > 0 {
                    h.clear_ghosts(sim_world);
                }
            } else {
                h.clear_gate_ghosts(sim_world);
            }
            reset_mode(h, sim_world);
            h.show_cancel(false);
            h.refresh_group();
        }
        EE_SCREENS_MG_DUMP_MEDIA..=EE_SCREENS_MG_DUMP_MEDIA_EDITOR_ALL => {
            let n = event - EE_SCREENS_MG_DUMP_MEDIA;
            result = h.dump_media(n & 1 != 0, n < 2, sim_world);
        }
        EE_SCREENS_MG_END_SCENARIO_DIALOG => result = h.show_dialog(sim_world),
        EE_SCREENS_MG_DISPLAY_STATISTICS => {
            h.set_current_group(1);
            h.set_entity_group(2, sim_world);
        }
        EE_SCREENS_MG_DISPLAY_CIV_BUILDER => result = h.open_civ_builder(),
        EE_SCREENS_MG_DISPLAY_CHAT | EE_SCREENS_MG_DISPLAY_DIPLOMACY => {
            if h.has_player(sim_world) {
                let form = if event == EE_SCREENS_MG_DISPLAY_CHAT { MG_FORM_CHAT } else { MG_FORM_DIPLOMACY };
                h.switch_screen(form);
            }
        }
        EE_SCREENS_MG_DISPLAY_OPTIONS => h.switch_screen(MG_FORM_OPTIONS),
        EE_SCREENS_MG_ENTER_SHIFT | EE_SCREENS_MG_EXIT_SHIFT => {
            h.set_shift(event == EE_SCREENS_MG_ENTER_SHIFT, sim_world);
        }
        EE_SCREENS_MG_FLARE => {
            h.set_ui_state(MG_UI_STATE_FLARE, sim_world);
            h.show_cancel(true);
            h.refresh_group();
        }
        EE_SCREENS_MG_RALLY_FIGHTER => rally(h, RallyTimer::Fighter, sim_world),
        EE_SCREENS_MG_RALLY_BOMBER => rally(h, RallyTimer::Bomber, sim_world),
        EE_SCREENS_MG_RALLY_ATOMIC => rally(h, RallyTimer::Atomic, sim_world),
        EE_SCREENS_MG_ENTER_EDITOR => {
            if hosts_game(h, sim_world)
                && !h.is_multiplayer(sim_world)
                && (h.in_editor() || h.hot_key_mode(sim_world) > 0)
            {
                result = h.enter_editor(sim_world);
            }
        }
        EE_SCREENS_MG_QUICK_SAVE => load_and_save(h, None, sim_world),
        EE_SCREENS_MG_QUICK_LOAD => load_and_save(h, Some(QuickSave::Last), sim_world),
        EE_SCREENS_MG_AUTO_LOAD => load_and_save(h, Some(QuickSave::Auto), sim_world),
        EE_SCREENS_MG_PAUSE => {
            if h.ticks_processed(sim_world) > 0 && h.is_server(sim_world) {
                h.post_user_pause(sim_world);
            }
        }
        EE_SCREENS_MG_CANCEL_UPDATE_STATE => {
            if h.ui_state() != 0 {
                h.clear_ghosts(sim_world);
                reset_mode(h, sim_world);
            } else if h.dialog_shown(sim_world) {
                result = h.show_dialog(sim_world);
            } else {
                // divergence (the original's): Escape with no mode and no message opens the in-game menu
                h.switch_screen(MG_FORM_OPTIONS);
            }
        }
        EE_SCREENS_MG_TOGGLE_CLOCK => {
            let next = match h.clock_mode() {
                1 => 2,
                2 => 0,
                _ => 1,
            };
            h.set_clock_mode(next);
        }
        EE_SCREENS_MG_KILL | EE_SCREENS_MG_KILL_ALL => {
            result = h.send(MainGameMessage::KillUnits { all: event == EE_SCREENS_MG_KILL_ALL }, sim_world);
        }
        EE_SCREENS_MG_ATTACK | EE_SCREENS_MG_ATTACK_ALLIES => {
            if !h.is_multiplayer(sim_world) {
                result =
                    h.send(MainGameMessage::AttackPlayers { allies: event == EE_SCREENS_MG_ATTACK_ALLIES }, sim_world);
            }
        }
        EE_SCREENS_MG_TOGGLE_HIDDEN => {
            let (next, id) = match h.hidden_mode(sim_world) {
                0 => (1, IDS_NORMAL_HIDDEN_UNITS_MODE),
                1 => (2, IDS_BUILDINGS_ALWAYS_TRANSPARENT),
                _ => (0, IDS_BUILDINGS_ALWAYS_OPAQUE),
            };
            h.set_hidden_mode(next, sim_world);
            let text = h.string(id, sim_world);
            if next == 1 {
                h.mark_hidden_moved(sim_world);
            }
            h.chat_log(&text);
        }
        EE_SCREENS_MG_FOLLOW => {
            h.follow_lead(sim_world);
        }
        EE_SCREENS_MG_PERSPECTIVE => {
            let (next, id) = match h.camera_mode(sim_world) {
                0 => (1, IDS_EPIC_ZOOM_MODE),
                1 => (2, IDS_ISOMETRIC_ZOOM_MODE),
                _ => (0, IDS_NORMAL_ZOOM_MODE),
            };
            h.set_camera_mode(next, sim_world);
            let text = h.string(id, sim_world);
            h.save_zoom_style(sim_world);
            h.chat_log(&text);
        }
        EE_SCREENS_MG_FASTER | EE_SCREENS_MG_SLOWER => change_speed(h, event == EE_SCREENS_MG_FASTER, sim_world),
        EE_SCREENS_MG_BEHAVIOR_SCOUT => unit_behavior(h, Behavior::Scout, sim_world),
        EE_SCREENS_MG_BEHAVIOR_STAND_GROUND => unit_behavior(h, Behavior::StandGround, sim_world),
        EE_SCREENS_MG_BEHAVIOR_GUARD => unit_behavior(h, Behavior::Guard, sim_world),
        EE_SCREENS_MG_BEHAVIOR_AGGRESSIVE => unit_behavior(h, Behavior::Aggressive, sim_world),
        EE_SCREENS_MG_PREVIOUS_MESSAGES => {
            h.switch_screen(MG_FORM_CHAT_LOG);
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
        impl Numbered for Selection {
            fn call(&mut self, op: u32, a: u32, b: u32) -> u32 {
                self.0.push((op, a, b));
                if op == EE_SCREENS_GAME_MG_SELECTED_COMMAND && matches!(a, 2 | 6) {
                    MG_COMMAND_FORMATION
                } else {
                    0
                }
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
        impl Numbered for H {
            fn call(&mut self, op: u32, a: u32, _b: u32) -> u32 {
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

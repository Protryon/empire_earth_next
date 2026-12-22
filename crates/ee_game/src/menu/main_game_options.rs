//! In-game options events and confirmation answers for form 28.
//! Each opening resets the Play Scenario button. The first press posts a
//! follow-up event. That event and later presses enter the scenario picker.

use std::sync::Mutex;

use crate::menu::save_load::{
    EE_SCREENS_SL_LOAD_SCREEN_GAME, EE_SCREENS_SL_SAVE_SCREEN_GAME, EE_SCREENS_SL_SAVE_SCREEN_SCENARIO,
};
use crate::menu::settings_form::EE_SCREENS_GS_IN_GAME_OPEN;

// ---- the events (EEScreenEvent::mEvent): form 28's, the main game form's briefing, the questions' answers

pub const EE_SCREENS_GO_RETURN_TO_GAME: u32 = 0x1c01;
pub const EE_SCREENS_GO_RESIGN: u32 = 0x1c02;
pub const EE_SCREENS_GO_RESTART: u32 = 0x1c03;
pub const EE_SCREENS_GO_RETURN_TO_EDITOR: u32 = 0x1c04;
pub const EE_SCREENS_GO_LOAD_SAVED_GAME: u32 = 0x1c05;
pub const EE_SCREENS_GO_SAVE_GAME: u32 = 0x1c06;
pub const EE_SCREENS_GO_PAUSE: u32 = 0x1c07;
pub const EE_SCREENS_GO_PREVIOUS_MESSAGES: u32 = 0x1c08;
pub const EE_SCREENS_GO_LOAD_SCENARIO: u32 = 0x1c09;
pub const EE_SCREENS_GO_BRIEFING: u32 = 0x1c0a;
pub const EE_SCREENS_GO_SETTINGS: u32 = 0x1c0b;
pub const EE_SCREENS_GO_EXIT: u32 = 0x1c0c;
/// The form's open event (the main game form's options button) and its close event (nothing).
pub const EE_SCREENS_GO_OPEN: u32 = 0x1c0d;
pub const EE_SCREENS_GO_CLOSE: u32 = 0x1c0e;
/// The main game form's briefing (`EEUIEMGDisplayScenarioIntro`: the briefing's body, the manager's factory).
pub const EE_SCREENS_GO_DISPLAY_INTRO: u32 = 0x1c0f;
/// The questions answered yes (no event object: the host's callbacks).
pub const EE_SCREENS_GO_RESIGN_YES: u32 = 0x1c10;
pub const EE_SCREENS_GO_RESTART_YES: u32 = 0x1c11;
pub const EE_SCREENS_GO_RETURN_TO_EDITOR_YES: u32 = 0x1c12;
pub const EE_SCREENS_GO_EXIT_YES: u32 = 0x1c13;
/// Play Scenario's posted run (the original posted its own object, its flag set: that run loads).
pub const EE_SCREENS_GO_LOAD_SCENARIO_POSTED: u32 = 0x1c14;

pub fn is_options_event(event: u32) -> bool {
    (EE_SCREENS_GO_RETURN_TO_GAME..=EE_SCREENS_GO_LOAD_SCENARIO_POSTED).contains(&event)
}

// The numbers of the shared view's reads (`ui_host::game_view`).

pub const EE_SCREENS_GAME_GO_FORM_EXISTS: u32 = 0x205; // (form) -> the manager has the form
pub const EE_SCREENS_GAME_GO_CANNOT_EXIT: u32 = 0x208; // -> the host migrating, or a playback session
pub const EE_SCREENS_GAME_GO_USER_PAUSED: u32 = 0x20b; // -> gWorld.mUserPaused
pub const EE_SCREENS_GAME_GO_HIDE_RESIGN: u32 = 0x20f; // -> the local player observes or the game is a scenario

// The retired game effects, which `ui_host`'s replay still names.
#[cfg(test)]
pub const EE_SCREENS_GAME_GO_TO_EDITOR: u32 = 0x202; // the physics' 0x402, PostEnterScenarioEditor, PostPauseInformation
#[cfg(test)]
pub const EE_SCREENS_GAME_GO_USER_PAUSE: u32 = 0x203; // PostAction(new EEAUserPauseGame)
#[cfg(test)]
pub const EE_SCREENS_GAME_GO_REQUEST_PAUSE: u32 = 0x204; // NEMClientRequestPause to the local input
#[cfg(test)]
pub const EE_SCREENS_GAME_GO_TO_SCENARIO_LOAD: u32 = 0x206; // the scenario load form swapped in, the game paused
#[cfg(test)]
pub const EE_SCREENS_GAME_GO_BRIEFING: u32 = 0x207; // EEDisplayScenarioIntro
#[cfg(test)]
pub const EE_SCREENS_GAME_GO_EXIT: u32 = 0x209; // EEExitGame

/// The menu's buttons, by their control (`dbuicontrols`, form 28).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Button {
    ReturnToGame = 0,
    Resign = 1,
    Pause = 2,
    Restart = 3,
    PreviousMessages = 4,
    LoadGame = 5,
    LoadScenario = 6,
    Save = 7,
    Briefing = 8,
    Settings = 9,
    Exit = 10,
}

impl Button {
    pub fn control(self) -> u32 {
        self as u32
    }
}

// forms, keys and strings (ee/EEStringIDs.h)
const GO_FORM_SETTINGS: u32 = 5;
const GO_FORM_CHAT_LOG: u32 = 29;
const GO_KEY_ESCAPE: u32 = 1;
const GO_IDS_QUIT_AND_VIEW: u32 = 8549;
const GO_IDS_QUIT: u32 = 10043;
const GO_IDS_RESIGN: u32 = 10044;
const GO_IDS_RESTART: u32 = 10045;
const GO_IDS_TO_EDITOR: u32 = 10046;
const GO_IDS_UNPAUSE: u32 = 30666;
const GO_IDS_RETURN_TO_EDITOR: u32 = 31257;
const GO_IDS_CANNOT_EXIT: u32 = 32807;

/// The Play Scenario event's posted flag (`EEUIEMGOELoadScenario::mPosted`, cleared when an opening hooks the button up).
pub struct MainGameOptions {
    pub posted: bool,
}

impl MainGameOptions {
    pub const fn new() -> Self {
        MainGameOptions { posted: false }
    }
}

impl Default for MainGameOptions {
    fn default() -> Self {
        Self::new()
    }
}

/// What the menu reads and does, on the event's form (none for a posted event or an answer).
pub trait OptionsHost {
    fn pause(&mut self);
    fn return_to_editor(&mut self);
    fn toggle_user_pause(&mut self, world: &mut ee_sim::World);
    fn request_pause(&mut self);
    fn open_scenario_load(&mut self, world: &mut ee_sim::World);
    fn show_briefing(&mut self, world: &mut ee_sim::World);
    fn exit_game(&mut self, world: &mut ee_sim::World);
    /// The local player's resignation, sent.
    fn resign(&mut self);
    fn restart(&mut self);
    fn post_event(&mut self, event: u32);

    /// Both answer an error code, 0 for none.
    fn open_screen(&mut self, id: u32, world: &mut ee_sim::World) -> i32;
    fn close_screen(&mut self, world: &mut ee_sim::World) -> i32;
    /// The event the settings screen runs when it opens.
    fn set_settings_open_event(&mut self, event: u32);

    fn is_server(&mut self, world: &ee_sim::World) -> bool;
    fn is_multiplayer(&mut self, world: &ee_sim::World) -> bool;
    /// Communications ticks the physics has handled: 0 before the game runs.
    fn ticks_processed(&mut self, world: &ee_sim::World) -> u32;
    fn in_editor(&mut self) -> bool;
    fn user_paused(&mut self, world: &ee_sim::World) -> bool;
    /// The local player observes, or the game is a scenario.
    fn resign_hidden(&mut self, world: &ee_sim::World) -> bool;
    /// The host is migrating, or the session is a playback.
    fn cannot_exit(&mut self, world: &ee_sim::World) -> bool;
    fn has_briefing_screen(&mut self, world: &ee_sim::World) -> bool;

    /// The main game's options button stops blinking.
    fn stop_options_blinking(&mut self);
    fn clear_hot_keys(&mut self);
    /// `key` without a modifier fires `event`.
    fn add_hot_key(&mut self, key: u32, event: u32);
    /// `button`'s release fires `event`.
    fn set_button_event(&mut self, button: Button, event: u32);
    fn show_button(&mut self, button: Button, shown: bool);
    fn set_button_text(&mut self, button: Button, text: &[u8]);
    /// The resource string of `button`'s help.
    fn set_button_help(&mut self, button: Button, id: u32);

    /// The yes or no question `text`; yes runs the event `yes`.
    fn ask(&mut self, text: &[u8], yes: u32);
    fn message(&mut self, text: &[u8]);
    /// A resource string.
    fn string(&mut self, id: u32, sim_world: &mut ee_sim::World) -> Vec<u8>;
}

fn ask<H: OptionsHost + ?Sized>(h: &mut H, id: u32, yes: u32, sim_world: &mut ee_sim::World) {
    let text = h.string(id, sim_world);
    h.ask(&text, yes);
}

/// `EEUIEMGOEOpenOptionsScreen`: the game paused, the options button's blinking stopped, Pause or Unpause, every
/// button's event; Save for the host only, restart and the loads in single player only, Exit or Return to Editor,
/// Resign hidden for an observer or a scenario.
fn open<H: OptionsHost + ?Sized>(h: &mut H, s: &Mutex<MainGameOptions>, sim_world: &mut ee_sim::World) {
    h.pause();
    h.stop_options_blinking();
    if h.user_paused(sim_world) {
        let text = h.string(GO_IDS_UNPAUSE, sim_world);
        h.set_button_text(Button::Pause, &text);
    }
    // divergence: Escape closes the menu (the other half of the main game's Escape toggle); the form keeps its hot
    // keys between openings, so the previous opening's go first
    h.clear_hot_keys();
    h.add_hot_key(GO_KEY_ESCAPE, EE_SCREENS_GO_RETURN_TO_GAME);
    h.set_button_event(Button::ReturnToGame, EE_SCREENS_GO_RETURN_TO_GAME);
    h.set_button_event(Button::Resign, EE_SCREENS_GO_RESIGN);
    h.set_button_event(Button::Pause, EE_SCREENS_GO_PAUSE);
    h.set_button_event(Button::PreviousMessages, EE_SCREENS_GO_PREVIOUS_MESSAGES);
    h.set_button_event(Button::Briefing, EE_SCREENS_GO_BRIEFING);
    h.set_button_event(Button::Settings, EE_SCREENS_GO_SETTINGS);
    let server = h.is_server(sim_world);
    if server {
        h.set_button_event(Button::Save, EE_SCREENS_GO_SAVE_GAME);
    }
    h.show_button(Button::Save, server);
    let single_player = !h.is_multiplayer(sim_world);
    h.show_button(Button::Restart, single_player);
    h.show_button(Button::LoadGame, single_player);
    h.show_button(Button::LoadScenario, single_player);
    if single_player {
        h.set_button_event(Button::LoadGame, EE_SCREENS_GO_LOAD_SAVED_GAME);
        h.set_button_event(Button::LoadScenario, EE_SCREENS_GO_LOAD_SCENARIO);
        s.lock().unwrap().posted = false; // a new Play Scenario event on the button
        h.set_button_event(Button::Restart, EE_SCREENS_GO_RESTART);
    }
    if h.in_editor() {
        h.set_button_event(Button::Exit, EE_SCREENS_GO_RETURN_TO_EDITOR);
        let text = h.string(GO_IDS_RETURN_TO_EDITOR, sim_world);
        h.set_button_text(Button::Exit, &text);
        h.set_button_help(Button::Exit, GO_IDS_TO_EDITOR);
    } else {
        h.set_button_event(Button::Exit, EE_SCREENS_GO_EXIT);
        h.set_button_help(Button::Exit, GO_IDS_QUIT_AND_VIEW);
    }
    if h.resign_hidden(sim_world) {
        h.show_button(Button::Resign, false);
    }
}

/// The host of a running single player game.
fn single_player_host<H: OptionsHost + ?Sized>(h: &mut H, sim_world: &ee_sim::World) -> bool {
    h.is_server(sim_world) && h.ticks_processed(sim_world) > 0 && !h.is_multiplayer(sim_world)
}

/// Play Scenario's load: the scenario load form swapped in for a single player host's game.
fn load_scenario<H: OptionsHost + ?Sized>(h: &mut H, sim_world: &mut ee_sim::World) {
    if single_player_host(h, sim_world) && h.has_briefing_screen(sim_world) {
        h.open_scenario_load(sim_world);
    }
}

/// One of the menu's events; `None` for another form's, else its `ProcessEvent` result (Return to Game's and
/// Pause's: `CloseForm`'s; Game Settings': `OpenForm`'s; the rest `kErrorOK`).
pub fn dispatch<H: OptionsHost + ?Sized>(
    h: &mut H,
    s: &Mutex<MainGameOptions>,
    event: u32,
    sim_world: &mut ee_sim::World,
) -> Option<i32> {
    if !is_options_event(event) {
        return None;
    }
    let mut result: i32 = 0;
    match event {
        EE_SCREENS_GO_RETURN_TO_GAME => result = h.close_screen(sim_world),
        EE_SCREENS_GO_RESIGN => ask(h, GO_IDS_RESIGN, EE_SCREENS_GO_RESIGN_YES, sim_world),
        EE_SCREENS_GO_RESIGN_YES => {
            h.resign();
            h.close_screen(sim_world);
        }
        EE_SCREENS_GO_RESTART => ask(h, GO_IDS_RESTART, EE_SCREENS_GO_RESTART_YES, sim_world),
        EE_SCREENS_GO_RESTART_YES => h.restart(),
        EE_SCREENS_GO_RETURN_TO_EDITOR => ask(h, GO_IDS_TO_EDITOR, EE_SCREENS_GO_RETURN_TO_EDITOR_YES, sim_world),
        EE_SCREENS_GO_RETURN_TO_EDITOR_YES => {
            if single_player_host(h, sim_world) {
                h.return_to_editor();
            }
        }
        EE_SCREENS_GO_LOAD_SAVED_GAME => {
            h.post_event(EE_SCREENS_SL_LOAD_SCREEN_GAME);
        }
        EE_SCREENS_GO_SAVE_GAME => {
            let screen =
                if h.in_editor() { EE_SCREENS_SL_SAVE_SCREEN_SCENARIO } else { EE_SCREENS_SL_SAVE_SCREEN_GAME };
            h.post_event(screen);
        }
        EE_SCREENS_GO_PAUSE => {
            if h.ticks_processed(sim_world) > 0 {
                if h.is_server(sim_world) {
                    h.toggle_user_pause(sim_world);
                } else {
                    h.request_pause();
                }
            }
            result = h.close_screen(sim_world);
        }
        EE_SCREENS_GO_PREVIOUS_MESSAGES => {
            h.open_screen(GO_FORM_CHAT_LOG, sim_world);
        }
        EE_SCREENS_GO_LOAD_SCENARIO => {
            // the first press posts the event again; its later runs load (a single player host's)
            let posted = std::mem::replace(&mut s.lock().unwrap().posted, true);
            if !posted {
                h.post_event(EE_SCREENS_GO_LOAD_SCENARIO_POSTED);
            } else {
                load_scenario(h, sim_world);
            }
        }
        EE_SCREENS_GO_LOAD_SCENARIO_POSTED => load_scenario(h, sim_world),
        EE_SCREENS_GO_BRIEFING | EE_SCREENS_GO_DISPLAY_INTRO => {
            h.show_briefing(sim_world);
        }
        EE_SCREENS_GO_SETTINGS => {
            h.set_settings_open_event(EE_SCREENS_GS_IN_GAME_OPEN);
            result = h.open_screen(GO_FORM_SETTINGS, sim_world);
        }
        EE_SCREENS_GO_EXIT => ask(h, GO_IDS_QUIT, EE_SCREENS_GO_EXIT_YES, sim_world),
        EE_SCREENS_GO_EXIT_YES => {
            if h.cannot_exit(sim_world) {
                let text = h.string(GO_IDS_CANNOT_EXIT, sim_world);
                h.message(&text);
            } else {
                h.exit_game(sim_world);
            }
        }
        EE_SCREENS_GO_OPEN => open(h, s, sim_world),
        EE_SCREENS_GO_CLOSE => {}
        _ => return None,
    }
    Some(result)
}

#[cfg(test)]
mod golden;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn events() {
        assert!(is_options_event(EE_SCREENS_GO_RETURN_TO_GAME) && is_options_event(EE_SCREENS_GO_EXIT_YES));
        assert!(!is_options_event(0x1c00) && !is_options_event(0x1c15));
    }
}

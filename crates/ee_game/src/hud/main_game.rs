//! Main game events from the HUD, hot keys and posted requests.
//! Actions run on the originating form and borrow the world held for the event.

use crate::hud::main_form::{ClockMode, ControlGroup, HotKeyMode, MainPanel};
use crate::hud::main_group::Behavior;
use crate::input::mouse_modes::MouseMode;

/// What the main game form's buttons, hot keys and posted events ask for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MainGameEvent {
    /// The cancel button: the mouse mode left.
    CancelMode,
    /// The loaded media written to a file: the main menu's two hot keys, the scenario editor's.
    DumpMedia {
        replace: bool,
        leaks: bool,
    },
    ScenarioDialog,
    Statistics,
    CivBuilder,
    Chat,
    Diplomacy,
    Options,
    /// Shift pressed or released.
    Shift(bool),
    Flare,
    Rally(RallyTimer),
    EnterEditor,
    QuickSave,
    QuickLoad(QuickSave),
    /// F3, the status button's pause and the server's posted pause.
    Pause,
    /// Escape: the mouse mode or the scenario's message left, else the in-game menu.
    Escape,
    ToggleClock,
    Kill {
        all: bool,
    },
    /// The current player attacks the others (its allies too).
    Attack {
        allies: bool,
    },
    ToggleHidden,
    /// Follow the lead unit.
    Follow,
    Perspective,
    Speed {
        faster: bool,
    },
    Behavior(Behavior),
    PreviousMessages,
    /// The formation menu's eight buttons, by the formation type.
    Formation(u32),
}

impl MainGameEvent {
    /// The number of the first event: a script of the fixture names an event by its number.
    const FIRST: u32 = 0x0b01;
    const NUMBERED: [Self; 38] = [
        Self::CancelMode,
        Self::DumpMedia { replace: false, leaks: true },
        Self::DumpMedia { replace: true, leaks: true },
        Self::DumpMedia { replace: false, leaks: false },
        Self::DumpMedia { replace: true, leaks: false },
        Self::ScenarioDialog,
        Self::Statistics,
        Self::CivBuilder,
        Self::Chat,
        Self::Diplomacy,
        Self::Options,
        Self::Shift(true),
        Self::Shift(false),
        Self::Flare,
        Self::Rally(RallyTimer::Fighter),
        Self::Rally(RallyTimer::Bomber),
        Self::Rally(RallyTimer::Atomic),
        Self::EnterEditor,
        Self::QuickSave,
        Self::QuickLoad(QuickSave::Last),
        Self::QuickLoad(QuickSave::Auto),
        Self::Pause,
        Self::Escape,
        Self::ToggleClock,
        Self::Kill { all: false },
        Self::Kill { all: true },
        Self::Attack { allies: false },
        Self::Attack { allies: true },
        Self::ToggleHidden,
        Self::Follow,
        Self::Perspective,
        Self::Speed { faster: true },
        Self::Speed { faster: false },
        Self::Behavior(Behavior::Scout),
        Self::Behavior(Behavior::StandGround),
        Self::Behavior(Behavior::Guard),
        Self::Behavior(Behavior::Aggressive),
        Self::PreviousMessages,
    ];
    const FORMATION: u32 = Self::FIRST + Self::NUMBERED.len() as u32;

    /// The event a script means by `number`.
    pub(crate) fn from_number(number: u32) -> Option<Self> {
        if (Self::FORMATION..Self::FORMATION + 8).contains(&number) {
            return Some(Self::Formation(number - Self::FORMATION));
        }
        Self::NUMBERED.get(number.checked_sub(Self::FIRST)? as usize).copied()
    }

    #[cfg(test)]
    pub(crate) fn number(self) -> u32 {
        if let Self::Formation(formation) = self {
            return Self::FORMATION + formation;
        }
        Self::FIRST + Self::NUMBERED.iter().position(|&event| event == self).unwrap() as u32
    }
}

// The reads of the screens' shared view (`ui_host/game_view.rs`), by the numbers the world trace writes.

#[cfg(test)]
pub const EE_SCREENS_GAME_MG_GHOSTS: u32 = 0x211;
#[cfg(test)]
pub const EE_SCREENS_GAME_MG_HAS_PLAYER: u32 = 0x21e;
#[cfg(test)]
pub const EE_SCREENS_GAME_MG_AIRPORT_SELECTED: u32 = 0x220;
#[cfg(test)]
pub const EE_SCREENS_GAME_MG_HOT_KEY_MODE: u32 = 0x222;
#[cfg(test)]
pub const EE_SCREENS_GAME_MG_HIDDEN_MODE: u32 = 0x22b;
#[cfg(test)]
pub const EE_SCREENS_GAME_MG_CAMERA_MODE: u32 = 0x22f;
#[cfg(test)]
pub const EE_SCREENS_GAME_MG_LOCK_SPEED: u32 = 0x232;
#[cfg(test)]
pub const EE_SCREENS_GAME_MG_GAME_SPEED: u32 = 0x233; // (float bits)
#[cfg(test)]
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

/// How a building that hides a unit is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HiddenUnits {
    /// Always opaque.
    Opaque = 0,
    /// See-through while a unit is behind it.
    Normal = 1,
    /// Always see-through.
    Transparent = 2,
}

impl HiddenUnits {
    /// The setting's number. The game goes from any other to the first, as from the last.
    pub fn from_number(number: u32) -> Self {
        match number {
            0 => Self::Opaque,
            1 => Self::Normal,
            _ => Self::Transparent,
        }
    }
}

/// The camera's zoom mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ZoomMode {
    Normal = 0,
    Epic = 1,
    Isometric = 2,
}

impl ZoomMode {
    /// The camera's number. The game goes from any other to the first, as from the last.
    pub fn from_number(number: u32) -> Self {
        match number {
            0 => Self::Normal,
            1 => Self::Epic,
            _ => Self::Isometric,
        }
    }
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
    fn hot_key_mode(&mut self, world: &ee_sim::World) -> HotKeyMode;
    fn hidden_mode(&mut self, world: &ee_sim::World) -> HiddenUnits;
    fn camera_mode(&mut self, world: &ee_sim::World) -> ZoomMode;
    fn speed_locked(&mut self, world: &ee_sim::World) -> bool;
    fn game_speed(&mut self, world: &ee_sim::World) -> f32;
    fn speed_entry(&mut self, entry: SpeedEntry, world: &ee_sim::World) -> f32;
    fn string(&mut self, id: u32, world: &mut ee_sim::World) -> Vec<u8>;

    fn ui_state(&mut self) -> MouseMode;
    fn set_ui_state(&mut self, mode: MouseMode, world: &mut ee_sim::World);
    fn ghosts(&mut self, world: &ee_sim::World) -> u32;
    fn clear_ghosts(&mut self, world: &mut ee_sim::World);
    fn clear_gate_ghosts(&mut self, world: &mut ee_sim::World);
    fn reset_pointer(&mut self, world: &mut ee_sim::World);
    fn unlock_cursor(&mut self);
    /// The button that leaves the current mouse mode.
    fn show_cancel(&mut self, shown: bool);
    fn refresh_group(&mut self);
    fn set_main_panel(&mut self, panel: MainPanel);
    fn set_entity_group(&mut self, group: ControlGroup, world: &mut ee_sim::World);

    fn clock_mode(&mut self) -> ClockMode;
    fn set_clock_mode(&mut self, mode: ClockMode);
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

    fn set_hidden_mode(&mut self, mode: HiddenUnits, world: &mut ee_sim::World);
    fn mark_hidden_moved(&mut self, world: &mut ee_sim::World);
    fn follow_lead(&mut self, world: &mut ee_sim::World);
    fn set_camera_mode(&mut self, mode: ZoomMode, world: &mut ee_sim::World);
    fn save_zoom_style(&mut self, world: &mut ee_sim::World);
}

fn chat_log<H: MainGameHost + ?Sized>(h: &mut H, id: u32, sim_world: &mut ee_sim::World) {
    let text = h.string(id, sim_world);
    h.chat_log(&text);
}

/// The mode, the pointer and the cursor lock reset (the cancel's and Escape's common part).
fn reset_mode<H: MainGameHost + ?Sized>(h: &mut H, sim_world: &mut ee_sim::World) {
    h.set_ui_state(MouseMode::Normal, sim_world);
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

pub(super) fn selected_command_record(index: u32, command: u32) -> String {
    format!("C selected_command {index} -> {command}")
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

/// Runs one of the main game form's events: its `ProcessEvent` result.
pub fn dispatch<H: MainGameHost + ?Sized>(h: &mut H, event: MainGameEvent, sim_world: &mut ee_sim::World) -> i32 {
    let mut result: i32 = 0;
    match event {
        MainGameEvent::CancelMode => {
            if h.ui_state() != MouseMode::Gate {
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
        MainGameEvent::DumpMedia { replace, leaks } => result = h.dump_media(replace, leaks, sim_world),
        MainGameEvent::ScenarioDialog => result = h.show_dialog(sim_world),
        MainGameEvent::Statistics => {
            h.set_main_panel(MainPanel::Statistics);
            h.set_entity_group(ControlGroup::Statistics, sim_world);
        }
        MainGameEvent::CivBuilder => result = h.open_civ_builder(),
        MainGameEvent::Chat | MainGameEvent::Diplomacy => {
            if h.has_player(sim_world) {
                let form = if event == MainGameEvent::Chat { MG_FORM_CHAT } else { MG_FORM_DIPLOMACY };
                h.switch_screen(form);
            }
        }
        MainGameEvent::Options => h.switch_screen(MG_FORM_OPTIONS),
        MainGameEvent::Shift(pressed) => h.set_shift(pressed, sim_world),
        MainGameEvent::Flare => {
            h.set_ui_state(MouseMode::Flare, sim_world);
            h.show_cancel(true);
            h.refresh_group();
        }
        MainGameEvent::Rally(timer) => rally(h, timer, sim_world),
        MainGameEvent::EnterEditor => {
            if hosts_game(h, sim_world)
                && !h.is_multiplayer(sim_world)
                && (h.in_editor() || h.hot_key_mode(sim_world) != HotKeyMode::First)
            {
                result = h.enter_editor(sim_world);
            }
        }
        MainGameEvent::QuickSave => load_and_save(h, None, sim_world),
        MainGameEvent::QuickLoad(save) => load_and_save(h, Some(save), sim_world),
        MainGameEvent::Pause => {
            if h.ticks_processed(sim_world) > 0 && h.is_server(sim_world) {
                h.post_user_pause(sim_world);
            }
        }
        MainGameEvent::Escape => {
            if h.ui_state() != MouseMode::Normal {
                h.clear_ghosts(sim_world);
                reset_mode(h, sim_world);
            } else if h.dialog_shown(sim_world) {
                result = h.show_dialog(sim_world);
            } else {
                // divergence (the original's): Escape with no mode and no message opens the in-game menu
                h.switch_screen(MG_FORM_OPTIONS);
            }
        }
        MainGameEvent::ToggleClock => {
            let next = match h.clock_mode() {
                ClockMode::GameTime => ClockMode::FrameRate,
                ClockMode::FrameRate => ClockMode::Hidden,
                ClockMode::Hidden => ClockMode::GameTime,
            };
            h.set_clock_mode(next);
        }
        MainGameEvent::Kill { all } => {
            result = h.send(MainGameMessage::KillUnits { all }, sim_world);
        }
        MainGameEvent::Attack { allies } => {
            if !h.is_multiplayer(sim_world) {
                result = h.send(MainGameMessage::AttackPlayers { allies }, sim_world);
            }
        }
        MainGameEvent::ToggleHidden => {
            let (next, id) = match h.hidden_mode(sim_world) {
                HiddenUnits::Opaque => (HiddenUnits::Normal, IDS_NORMAL_HIDDEN_UNITS_MODE),
                HiddenUnits::Normal => (HiddenUnits::Transparent, IDS_BUILDINGS_ALWAYS_TRANSPARENT),
                HiddenUnits::Transparent => (HiddenUnits::Opaque, IDS_BUILDINGS_ALWAYS_OPAQUE),
            };
            h.set_hidden_mode(next, sim_world);
            let text = h.string(id, sim_world);
            if next == HiddenUnits::Normal {
                h.mark_hidden_moved(sim_world);
            }
            h.chat_log(&text);
        }
        MainGameEvent::Follow => {
            h.follow_lead(sim_world);
        }
        MainGameEvent::Perspective => {
            let (next, id) = match h.camera_mode(sim_world) {
                ZoomMode::Normal => (ZoomMode::Epic, IDS_EPIC_ZOOM_MODE),
                ZoomMode::Epic => (ZoomMode::Isometric, IDS_ISOMETRIC_ZOOM_MODE),
                ZoomMode::Isometric => (ZoomMode::Normal, IDS_NORMAL_ZOOM_MODE),
            };
            h.set_camera_mode(next, sim_world);
            let text = h.string(id, sim_world);
            h.save_zoom_style(sim_world);
            h.chat_log(&text);
        }
        MainGameEvent::Speed { faster } => change_speed(h, faster, sim_world),
        MainGameEvent::Behavior(behavior) => unit_behavior(h, behavior, sim_world),
        MainGameEvent::PreviousMessages => {
            h.switch_screen(MG_FORM_CHAT_LOG);
        }
        MainGameEvent::Formation(formation) => formation_change(h, formation, sim_world),
    }
    result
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
        for number in 0x0b01..0x0b2f {
            assert_eq!(MainGameEvent::from_number(number).unwrap().number(), number);
        }
        // Numbers the harness' scripts send.
        for (number, event) in [
            (0x0b01, MainGameEvent::CancelMode),
            (0x0b08, MainGameEvent::CivBuilder),
            (0x0b1f, MainGameEvent::Perspective),
            (0x0b20, MainGameEvent::Speed { faster: true }),
            (0x0b21, MainGameEvent::Speed { faster: false }),
            (0x0b26, MainGameEvent::PreviousMessages),
            (0x0b2e, MainGameEvent::Formation(7)),
        ] {
            assert_eq!(MainGameEvent::from_number(number), Some(event));
        }
        assert_eq!([0, 0x0b00, 0x0b2f].map(MainGameEvent::from_number), [None; 3]);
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
        dispatch(&mut selection, MainGameEvent::Formation(7), &mut ee_sim::World::new());
        let mut expected: Vec<_> = (0..9).map(|i| (EE_SCREENS_GAME_MG_SELECTED_COMMAND, i, 0)).collect();
        expected.push((EE_SCREENS_GAME_MG_SET_FORMATION, 7, 0));
        expected.push((EE_SCREENS_GAME_MG_COPY_BITMAPS, MG_COMMAND_BUTTONS + 2, MG_FORMATION_BUTTONS + 7));
        assert_eq!(selection.0, expected);
        assert_eq!(selected_command_record(2, MG_COMMAND_FORMATION), "C selected_command 2 -> 30");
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
        dispatch(&mut h, MainGameEvent::Speed { faster: true }, sim_world);
        dispatch(&mut h, MainGameEvent::Speed { faster: false }, sim_world);
        h.1[0] = 1.25;
        dispatch(&mut h, MainGameEvent::Speed { faster: true }, sim_world);
        h.2 = true;
        dispatch(&mut h, MainGameEvent::Speed { faster: true }, sim_world);
        let sent: Vec<f32> = h.0.iter().map(|&(_, a)| f32::from_bits(a)).collect();
        assert_eq!(sent, vec![1.5, 0.5, 1.25]);
    }
}

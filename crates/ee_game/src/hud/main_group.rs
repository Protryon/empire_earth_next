//! Main game panel selection, status, command buttons and airport timers.
//! Command layout lives in [`crate::hud::command_panel`].
//! State reads and writes resolve the registered group independently. Units are transient handles.

use crate::hud::command_panel::{Command, PanelMode};
use crate::input::mouse_modes::MouseMode;
use ee_sim::ids::UnitHandle;
use ee_sim::World;

/// A unit in the arena for the length of one panel call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PanelUnit(pub(crate) UnitHandle);

/// What decides the panel's mode for a unit.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct UnitTraits {
    /// The unit has a complex unit.
    pub complex: bool,
    /// The unit is the current player's.
    pub local: bool,
    pub land_citizen: bool,
    /// The unit is a market (`kUnitTypeMarketCP`).
    pub market: bool,
}

/// The behaviors with a button face, in the order the panel asks about them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Behavior {
    Scout,
    StandGround,
    Guard,
    Aggressive,
}

impl Behavior {
    /// The number units and messages carry.
    pub fn number(self) -> u32 {
        match self {
            Self::Scout => 0,
            Self::StandGround => 1,
            Self::Guard => 2,
            Self::Aggressive => 5,
        }
    }
}

/// A command whose current state has no button face.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MissingFace {
    Behavior,
    Formation,
}

/// What to do with a command's hot key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HotKeyStep {
    /// The key always fires and presses and releases the status button.
    Press,
    /// The key joins the form's group 2.
    Add,
    /// A copy with Shift held presses the status button and joins the form.
    AddShifted,
}

/// The queue whose technologies the research buttons count.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuildQueue {
    Production,
    /// A land or naval citizen's queued buildings.
    Citizen,
}

/// The cancel-mode button, the research buttons, the first command slot (0x4e), the airport's
/// first timer button (0xd0).
const CANCEL_UI_MODE: u32 = 244;
const RESEARCH_BUTTONS: std::ops::Range<u32> = 0x6e..0xce;
const ACTION_BUTTON: u32 = 0x4e;
const TIMER_BUTTON: u32 = 0xd0;
/// The behavior and formation buttons whose faces a command button takes: scout, stand ground, guard, aggressive
/// (behaviors 0, 1, 2, 5); the eight formations in their types' order.
const BEHAVIOR_SCOUT: u32 = 232;
const BEHAVIOR_STAND_GROUND: u32 = 228;
const BEHAVIOR_GUARD: u32 = 233;
const BEHAVIOR_AGGRESSIVE: u32 = 229;
const FORMATION_FIRST: u32 = 236;
/// The status box's control slots' controls, in `Open`'s order: the portrait, the civilization's name, the unit's
/// name, the left and middle status, the armour title, the small and middle status bars.
const BOX_CONTROLS: [u32; 8] = [42, 100, 43, 30, 31, 41, 50, 51];

/// The panel's own state, the status box, the HUD's buttons and the reads of the selection. Controls are slots of the
/// main game form.
pub trait GroupHost {
    fn mode(&mut self) -> PanelMode;
    fn set_mode(&mut self, mode: PanelMode);
    fn hit_points(&mut self) -> i32;
    fn set_hit_points(&mut self, hp: i32);
    fn shown_id(&mut self) -> u32;
    fn set_shown_id(&mut self, id: u32);
    fn previous_id(&mut self) -> u32;
    fn set_previous_id(&mut self, id: u32);
    fn reset_status(&mut self);
    fn set_class_value(&mut self, value: i32);
    fn has_unit(&mut self) -> bool;
    fn set_has_unit(&mut self, shown: bool);
    fn reset_pending(&mut self) -> bool;
    fn clear_reset(&mut self);

    /// The form's interface state (`mUIState`).
    fn ui_state(&mut self) -> MouseMode;
    fn in_cinematic(&mut self, world: &World) -> bool;
    fn show_control(&mut self, control: u32, shown: bool);
    /// The behaviors' and the formations' panels closed, with their backgrounds.
    fn close_unit_panels(&mut self);

    /// The units in the current player's selected group.
    fn selected_count(&mut self, world: &World) -> usize;
    fn selected(&mut self, index: usize, world: &World) -> Option<PanelUnit>;
    /// The current player's `mSelectedViewedUnit`.
    fn viewed_unit(&mut self, world: &World) -> Option<PanelUnit>;
    /// `gWorld.GetUnit(id)`.
    fn world_unit(&mut self, id: u32, world: &World) -> Option<PanelUnit>;
    /// The current player's `GetUnit(id)`.
    fn player_unit(&mut self, id: u32, world: &World) -> Option<PanelUnit>;

    fn unit_hit_points(&mut self, unit: PanelUnit, world: &World) -> i32;
    fn unit_id(&mut self, unit: PanelUnit, world: &World) -> u32;
    fn unit_traits(&mut self, unit: PanelUnit, world: &World) -> UnitTraits;
    /// The unit's class's `mL294`.
    fn unit_class_value(&mut self, unit: PanelUnit, world: &World) -> i32;
    /// The unit is on the map and the current player's.
    fn on_map_and_local(&mut self, unit: PanelUnit, world: &World) -> bool;
    fn is_airport(&mut self, unit: PanelUnit, world: &World) -> bool;
    /// The unit's complex unit is the current player's.
    fn is_local(&mut self, unit: PanelUnit, world: &World) -> bool;
    /// The unit is a land or naval citizen.
    fn is_worker(&mut self, unit: PanelUnit, world: &World) -> bool;
    /// `None` for a behavior without a face.
    fn behavior(&mut self, unit: PanelUnit, world: &World) -> Option<Behavior>;
    /// The unit's class's `mCommands[index]`.
    fn class_command(&mut self, unit: PanelUnit, index: usize, world: &World) -> Command;
    /// The unit's player has not reached `kTechEpochAtomicWW2`.
    fn before_ww2(&mut self, unit: PanelUnit, world: &World) -> bool;
    /// The time left in the unit's goal queue.
    fn goal_time_left(&mut self, unit: PanelUnit, queue: u32, world: &World) -> u32;
    fn queue_len(&mut self, unit: PanelUnit, queue: BuildQueue, world: &World) -> u32;
    fn queued_technology(&mut self, unit: PanelUnit, queue: BuildQueue, index: u32, world: &World) -> i32;
    /// The market's cloak effect added or removed.
    fn cloak(&mut self, unit: PanelUnit, on: bool, world: &mut World);
    /// The formation type of the current player's selected group.
    fn formation(&mut self, world: &World) -> i32;

    fn hide_status_box(&mut self, world: &World);
    /// One of the status box's own controls, in its order.
    fn bind_box_control(&mut self, index: usize, control: u32);
    /// One of the status box's nine icons with its label.
    fn bind_box_icon(&mut self, index: u32);
    fn fill_status_box(&mut self, unit: Option<PanelUnit>, world: &World);
    fn refresh_status_box(&mut self, unit: PanelUnit, world: &World);
    /// The counts of the unit's queued improvements.
    fn update_box_queue(&mut self, unit: PanelUnit, world: &World);
    fn update_icon_bar(&mut self, world: &mut World);

    fn show_commands(&mut self, unit: Option<PanelUnit>, world: &mut World);
    fn button_exists(&mut self, command: Command) -> bool;
    fn set_command(&mut self, control: u32, command: Command);
    /// The control takes the normal and pressed pictures of the control `source`.
    fn copy_face(&mut self, control: u32, source: u32);
    fn missing_face(&mut self, face: MissingFace);
    /// The form's hot keys for commands (its group 2) removed.
    fn remove_command_hot_keys(&mut self);
    fn has_hot_key(&mut self, command: Command) -> bool;
    fn hot_key(&mut self, command: Command, step: HotKeyStep, control: u32);
    /// An airport's countdown shown as "m:ss".
    fn show_timer(&mut self, control: u32, time: u32, world: &World);

    fn reset_queued(&mut self, control: u32);
    fn add_queued(&mut self, control: u32, count: i32);
    /// The mods may give the button another number than its count.
    fn number_button(&mut self, _unit: PanelUnit, _control: u32, _technology: i32, _world: &World) {}
    /// The technology a control researches, `None` for a command.
    fn research_technology(&mut self, control: u32) -> Option<i32>;
}

/// `GetSelectedUnit` (0x268162): the first living selected unit (the last one when none lives), else none, else the
/// viewed unit when nothing is selected.
pub fn selected_unit(h: &mut impl GroupHost, world: &World) -> Option<PanelUnit> {
    let count = h.selected_count(world);
    let mut unit = None;
    for i in 0..count {
        unit = h.selected(i, world);
        if unit.is_some_and(|unit| h.unit_hit_points(unit, world) != 0) {
            break;
        }
    }
    if unit.is_some() {
        return unit;
    }
    if count != 0 {
        h.selected(0, world)
    } else {
        h.viewed_unit(world)
    }
}

/// `WantsRefresh` (0x26915e): the selection is not the unit shown (or a unit is selected while none is shown).
pub fn wants_refresh(h: &mut impl GroupHost, world: &World) -> bool {
    let unit = selected_unit(h, world);
    if h.has_unit() {
        let id = h.shown_id();
        unit != h.world_unit(id, world)
    } else {
        unit.is_some()
    }
}

/// `Refresh` (0x267f61): the cancel button shown in a mode (not in a cinematic); then a lost unit cleared, another
/// unit shown (the unit panels off for both), the same one updated (shown again first when reset), or a first unit
/// shown.
pub fn refresh(h: &mut impl GroupHost, world: &mut World) {
    let selected = selected_unit(h, world);
    let shown = h.ui_state() != MouseMode::Normal && !h.in_cinematic(world);
    h.show_control(CANCEL_UI_MODE, shown);
    let Some(unit) = selected else {
        if h.has_unit() {
            h.set_has_unit(false);
            set_unit(h, None, world);
            h.close_unit_panels();
        }
        return;
    };
    if !h.has_unit() {
        h.set_has_unit(true);
        let id = h.unit_id(unit, world);
        h.set_shown_id(id);
        set_unit(h, selected, world);
    } else if h.unit_id(unit, world) != h.shown_id() {
        let id = h.unit_id(unit, world);
        h.set_shown_id(id);
        set_unit(h, selected, world);
        h.close_unit_panels();
    } else {
        if h.reset_pending() {
            h.clear_reset();
            set_unit(h, selected, world);
        }
        update(h, unit, world);
    }
}

/// `SetUnit` (0x268070): the market's cloak off the previous unit, the mode (3 the local player's complex units, 4
/// a market, cloaked; else 0), the hit points and class value kept, the status box filled, the icon bar updated, the
/// commands shown.
pub fn set_unit(h: &mut impl GroupHost, unit: Option<PanelUnit>, world: &mut World) {
    if h.mode() == PanelMode::Market {
        let previous = h.previous_id();
        if previous != 0 {
            if let Some(old) = h.player_unit(previous, world) {
                h.cloak(old, false, world);
            }
        }
    }
    let traits = unit.map(|unit| (unit, h.unit_traits(unit, world)));
    match traits {
        Some((unit, UnitTraits { complex: true, local: true, land_citizen: false, market: true })) => {
            h.set_mode(PanelMode::Market);
            h.cloak(unit, true, world);
        }
        Some((_, UnitTraits { complex: true, local: true, .. })) => h.set_mode(PanelMode::CommandsAndResearch),
        _ => h.set_mode(PanelMode::None),
    }
    let id = h.shown_id();
    h.set_previous_id(id);
    if let Some(unit) = unit {
        let hp = h.unit_hit_points(unit, world);
        h.set_hit_points(hp);
        let value = h.unit_class_value(unit, world);
        h.set_class_value(value);
    } else {
        h.set_hit_points(0);
        h.set_class_value(0);
    }
    h.fill_status_box(unit, world);
    h.reset_status();
    h.update_icon_bar(world);
    h.show_commands(unit, world);
}

/// `Open` (0x2681c2): the status box's backgrounds hidden and its controls bound to the form's, the group's hot keys
/// removed, no unit shown.
pub fn open(h: &mut impl GroupHost, world: &World) {
    h.hide_status_box(world);
    for (index, control) in BOX_CONTROLS.into_iter().enumerate() {
        h.bind_box_control(index, control);
    }
    for index in 0..9 {
        h.bind_box_icon(index);
    }
    h.remove_command_hot_keys();
    h.set_has_unit(false);
}

/// `ShowCommandButton` (0x2682ea) of the unit's `command` on the status button `control`: the behavior's or
/// the formation's face for those two commands, shown; its hot key (always firing, pressing the button) added, with a
/// Shift copy in the market's mode.
pub fn show_command_button(
    h: &mut impl GroupHost,
    unit: Option<PanelUnit>,
    command: Command,
    control: u32,
    world: &World,
) {
    if !h.button_exists(command) {
        return;
    }
    h.set_command(control, command);
    if command == Command::Behaviors {
        match unit.and_then(|unit| h.behavior(unit, world)) {
            Some(behavior) => h.copy_face(
                control,
                match behavior {
                    Behavior::Scout => BEHAVIOR_SCOUT,
                    Behavior::StandGround => BEHAVIOR_STAND_GROUND,
                    Behavior::Guard => BEHAVIOR_GUARD,
                    Behavior::Aggressive => BEHAVIOR_AGGRESSIVE,
                },
            ),
            None => h.missing_face(MissingFace::Behavior),
        }
    } else if command == Command::Formations {
        match u32::try_from(h.formation(world)) {
            Ok(formation @ 0..8) => h.copy_face(control, FORMATION_FIRST + formation),
            _ => h.missing_face(MissingFace::Formation),
        }
    }
    h.show_control(control, true);
    if !h.has_hot_key(command) {
        return;
    }
    h.hot_key(command, HotKeyStep::Press, control);
    h.hot_key(command, HotKeyStep::Add, control);
    if h.mode() == PanelMode::Market {
        h.hot_key(command, HotKeyStep::AddShifted, control);
    }
}

/// `ShowSpecialButtons` (0x268dee): an airport's three timed rally countdowns (shown while running), and for the
/// local player's its atomic bombers' rally hidden before the WW2 epoch.
pub fn show_special_buttons(h: &mut impl GroupHost, unit: PanelUnit, world: &World) {
    if !h.is_airport(unit, world) {
        return;
    }
    for (control, queue) in (TIMER_BUTTON..).zip(1..4) {
        let left = h.goal_time_left(unit, queue, world);
        if left > 0 {
            h.show_timer(control, left, world);
        } else {
            h.show_control(control, false);
        }
    }
    if !h.is_local(unit, world) {
        return;
    }
    for (control, index) in (ACTION_BUTTON..).zip(0..9) {
        if h.class_command(unit, index, world) == Command::AtomicBomberRally && h.before_ww2(unit, world) {
            h.show_control(control, false);
        }
    }
}

/// `Update` (0x268f3f) of the same unit: the research buttons' counts cleared; the commands shown again when the
/// unit just died, else for the local player's unit on the map each run of equal queued technologies counted on its
/// research button, the airport's timers, the status box's queued counts; then the status box refreshed.
pub fn update(h: &mut impl GroupHost, unit: PanelUnit, world: &mut World) {
    for control in RESEARCH_BUTTONS {
        h.reset_queued(control);
    }
    if h.unit_hit_points(unit, world) == 0 && h.hit_points() != 0 {
        h.show_commands(Some(unit), world);
    } else if h.on_map_and_local(unit, world) {
        let queue = if h.is_worker(unit, world) { BuildQueue::Citizen } else { BuildQueue::Production };
        let timers = h.is_airport(unit, world);
        let count = h.queue_len(unit, queue, world);
        let mut j = 0u32;
        while j < count {
            let key = h.queued_technology(unit, queue, j, world);
            let mut run = 1i32;
            let mut k = j + 1;
            while k < count {
                if h.queued_technology(unit, queue, k, world) != key {
                    break;
                }
                j += 1;
                run += 1;
                k += 1;
            }
            for control in RESEARCH_BUTTONS {
                if h.research_technology(control) == Some(key) {
                    h.add_queued(control, run);
                    break;
                }
            }
            j += 1;
        }
        for control in RESEARCH_BUTTONS {
            if let Some(technology) = h.research_technology(control) {
                h.number_button(unit, control, technology, world);
            }
        }
        if timers {
            show_special_buttons(h, unit, world);
        }
        h.update_box_queue(unit, world);
    }
    h.refresh_status_box(unit, world);
}

#[cfg(test)]
pub(crate) mod golden;

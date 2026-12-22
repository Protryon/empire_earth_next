//! Main game panel selection, status, command buttons and airport timers.
//! Command layout lives in [`crate::hud::command_panel`].
//! State reads and writes resolve the registered group independently. Units are transient handles.

use ee_sim::World;

/// What the panel does with a unit of the selection.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct UnitKind {
    pub complex: bool,
    /// The current player's.
    pub local: bool,
    pub land_citizen: bool,
    /// `kUnitTypeMarketCP`.
    pub market: bool,
}

/// What to do with a command's hot key, in the order the panel asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HotKeyStep {
    /// It always fires, and presses and releases the status button (`EEUIEMGHotKeyStatusButton`s).
    Press,
    /// It is added to the form (group 2).
    Add,
    /// A copy with Shift held, pressing and releasing the status button, is added to the form.
    AddShifted,
}

/// The cancel-mode button, the first research button (0x6e..0xce), the first command slot (0x4e), the airport's
/// first timer button (0xd0).
const CANCEL_UI_MODE: u32 = 244;
const RESEARCH_BUTTON: u32 = 0x6e;
const ACTION_BUTTON: u32 = 0x4e;
const TIMER_BUTTON: u32 = 0xd0;
/// The behaviour and formation buttons whose faces a command button takes: scout, stand ground, guard, aggressive
/// (behaviours 0, 1, 2, 5); the eight formations in their types' order.
const BEHAVIOR_SCOUT: u32 = 232;
const BEHAVIOR_STAND_GROUND: u32 = 228;
const BEHAVIOR_GUARD: u32 = 233;
const BEHAVIOR_AGGRESSIVE: u32 = 229;
const FORMATION_FIRST: u32 = 236;
/// The behaviour and formation commands.
const COMMAND_BEHAVIOR: u32 = 0x1d;
const COMMAND_FORMATION: u32 = 0x1e;
/// The command an airport's slot hides before the WW2 epoch.
const COMMAND_EARLY_HIDDEN: u32 = 0xc;
/// The status box's control slots' controls, in `Open`'s order: the portrait, the civilization's name, the unit's
/// name, the left and middle status, the armour title, the small and middle status bars.
const BOX_CONTROLS: [u32; 8] = [42, 100, 43, 30, 31, 41, 50, 51];

/// The panel's form, its world and its members. A unit is its transient handle, 0 for none; `complex` ones are those
/// that have a complex unit. A control is a slot of the main game form.
pub trait GroupHost {
    /// The form's `mUIState`.
    fn ui_state(&mut self) -> i32;
    /// The form's control's `SetDisplayMode`.
    fn show_control(&mut self, control: u32, shown: bool);
    /// The form's unit panels off: entity group 9, background 0x97, entity group 8, background 0x98.
    fn close_unit_panels(&mut self);
    /// `ShowCommands(unit)`.
    fn show_commands(&mut self, unit: i64, world: &mut World);
    /// The form's `RemoveAllHotKeysForAGroup(group)`.
    fn remove_hot_keys(&mut self, group: u32);
    /// The icon bar's (0xde) `Update()` when it exists.
    fn update_icon_bar(&mut self, world: &mut World);

    /// `gWorld.mInCinematic`.
    fn in_cinematic(&mut self, world: &World) -> bool;
    /// The current player's selected group's `GetNumUnits()`.
    fn selected_count(&mut self, world: &World) -> u32;
    /// The selected group's `GetUnit(index)`.
    fn selected_unit(&mut self, index: u32, world: &World) -> i64;
    /// The current player's `mSelectedViewedUnit`.
    fn viewed_unit(&mut self, world: &World) -> i64;
    /// `gWorld.GetUnit(id)`.
    fn world_unit(&mut self, id: u32, world: &World) -> i64;
    /// The current player's `GetUnit(id)`.
    fn player_unit(&mut self, id: u32, world: &World) -> i64;
    /// The current player's selected group's formation's `GetType()`.
    fn formation(&mut self, world: &World) -> i32;

    fn unit_hit_points(&mut self, unit: i64, world: &World) -> i32;
    fn unit_id(&mut self, unit: i64, world: &World) -> u32;
    fn unit_kind(&mut self, unit: i64, world: &World) -> UnitKind;
    /// The unit's class's `mL294`.
    fn unit_class_value(&mut self, unit: i64, world: &World) -> i32;
    /// The unit is on the map (`GetTileNode()`) and the current player's.
    fn on_map_and_local(&mut self, unit: i64, world: &World) -> bool;
    /// `EEAddCloakEffect` or `EERemoveCloakEffect`.
    fn set_cloaked(&mut self, unit: i64, cloaked: bool, world: &mut World);
    /// The complex unit's behaviour: k for `EEUnitBehavior::Get(k)`, k in 0, 1, 2, 5 (asked in that order).
    fn behavior(&mut self, unit: i64, world: &World) -> Option<u32>;
    /// The complex unit is an airport (`kUnitTypeAirport`; false without a complex unit).
    fn is_airport(&mut self, unit: i64, world: &World) -> bool;
    /// The complex unit is the current player's.
    fn complex_is_local(&mut self, unit: i64, world: &World) -> bool;
    /// The complex unit is a land or naval citizen.
    fn is_worker(&mut self, unit: i64, world: &World) -> bool;
    /// The complex unit's player's epoch is before `kTechEpochAtomicWW2`.
    fn before_ww2(&mut self, unit: i64, world: &World) -> bool;
    /// The complex unit's class's `mCommands[slot]`.
    fn command(&mut self, unit: i64, slot: u32, world: &World) -> u32;
    /// The complex unit's goal queue's `GetTimeLeft()`.
    fn time_left(&mut self, unit: i64, queue: u32, world: &World) -> u32;
    /// The size of a worker's citizen build queue, or of another unit's build queue.
    fn queue_len(&mut self, unit: i64, worker: bool, world: &World) -> u32;
    /// The queued item's technology, from the same queue as [`GroupHost::queue_len`].
    fn queued_technology(&mut self, unit: i64, worker: bool, index: u32, world: &World) -> i32;

    /// `EEButtonObject::Get(button) != NULL`.
    fn has_button_object(&mut self, button: u32) -> bool;
    /// The button object's hot key exists (`GetHotKey() != NULL`).
    fn has_hot_key(&mut self, button: u32) -> bool;
    /// The button object's hot key, for the status button `control`.
    fn hot_key(&mut self, button: u32, control: u32, step: HotKeyStep);
    /// The status button's `SetCommandButton(button)`.
    fn set_command(&mut self, control: u32, button: u32);
    /// The button's normal and pressed bitmaps = the button `source`'s.
    fn copy_bitmaps(&mut self, control: u32, source: u32);
    /// The button's text = the time as "m:ss" (`gPhysics->GetMinutesAndSeconds`), shown.
    fn show_timer(&mut self, control: u32, time: u32, world: &World);
    /// The status button's technology; `None` for a command button.
    fn button_technology(&mut self, control: u32) -> Option<i32>;
    /// The status button's `mCount = 0`.
    fn reset_count(&mut self, control: u32);
    /// The status button's `mCount += count`.
    fn add_count(&mut self, control: u32, count: i32);
    /// `ESVERIFY_AT(false, line)`.
    fn verify_failed(&mut self, line: u32);

    /// The status box's `Fill(unit)`.
    fn fill_status_box(&mut self, unit: i64, world: &World);
    /// The status box's `Refresh(unit)`.
    fn refresh_status_box(&mut self, unit: i64, world: &World);
    /// The status box's `HideBackgrounds()`.
    fn hide_status_box(&mut self, world: &World);
    /// The status box's `UpdateQueuedCounts(the unit's complex unit, its player's researched improvement of its type)`.
    fn update_queued_counts(&mut self, unit: i64, world: &World);
    /// The status box's control slot (`mC8C`, `mC94`, `mC90`, `mC84`, `mC88`, `mC98`, `mCAC`, `mCA8`) = the form's
    /// control.
    fn bind_status_box(&mut self, slot: u32, control: u32);
    /// The status box's attribute `index`'s pair of controls bound.
    fn bind_status_box_pair(&mut self, index: u32);

    fn mode(&mut self) -> i32;
    fn set_mode(&mut self, mode: i32);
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
}

/// `GetSelectedUnit` (0x268162): the first living selected unit (the last one when none lives), else none, else the
/// viewed unit when nothing is selected.
pub fn selected_unit(h: &mut impl GroupHost, world: &mut World) -> i64 {
    let count = h.selected_count(world);
    let mut unit = 0;
    for i in 0..count {
        unit = h.selected_unit(i, world);
        if h.unit_hit_points(unit, world) != 0 {
            break;
        }
    }
    if unit != 0 {
        return unit;
    }
    if count != 0 {
        h.selected_unit(0, world)
    } else {
        h.viewed_unit(world)
    }
}

/// `WantsRefresh` (0x26915e): the selection is not the unit shown (or a unit is selected while none is shown).
pub fn wants_refresh(h: &mut impl GroupHost, world: &mut World) -> bool {
    let unit = selected_unit(h, world);
    if h.has_unit() {
        let id = h.shown_id();
        unit != h.world_unit(id, world)
    } else {
        unit != 0
    }
}

/// `Refresh` (0x267f61): the cancel button shown in a mode (not in a cinematic); then a lost unit cleared, another
/// unit shown (the unit panels off for both), the same one updated (shown again first when reset), or a first unit
/// shown.
pub fn refresh(h: &mut impl GroupHost, world: &mut World) {
    let unit = selected_unit(h, world);
    let shown = h.ui_state() != 0 && !h.in_cinematic(world);
    h.show_control(CANCEL_UI_MODE, shown);
    if h.has_unit() {
        if unit == 0 {
            h.set_has_unit(false);
            set_unit(h, 0, world);
            h.close_unit_panels();
        } else if h.unit_id(unit, world) != h.shown_id() {
            let id = h.unit_id(unit, world);
            h.set_shown_id(id);
            set_unit(h, unit, world);
            h.close_unit_panels();
        } else {
            if h.reset_pending() {
                h.clear_reset();
                set_unit(h, unit, world);
            }
            update(h, unit, world);
        }
    } else if unit != 0 {
        h.set_has_unit(true);
        let id = h.unit_id(unit, world);
        h.set_shown_id(id);
        set_unit(h, unit, world);
    }
}

/// `SetUnit` (0x268070): the market's cloak off the previous unit, the mode (3 the local player's complex units, 4
/// a market, cloaked; else 0), the hit points and class value kept, the status box filled, the icon bar updated, the
/// commands shown.
pub fn set_unit(h: &mut impl GroupHost, unit: i64, world: &mut World) {
    if h.mode() == 4 {
        let previous = h.previous_id();
        if previous != 0 {
            let old = h.player_unit(previous, world);
            if old != 0 {
                h.set_cloaked(old, false, world);
            }
        }
    }
    let kind = if unit != 0 { h.unit_kind(unit, world) } else { UnitKind::default() };
    if unit != 0 && kind.complex && kind.local {
        if kind.land_citizen {
            h.set_mode(3);
        } else if kind.market {
            h.set_mode(4);
            h.set_cloaked(unit, true, world);
        } else {
            h.set_mode(3);
        }
    } else {
        h.set_mode(0);
    }
    let id = h.shown_id();
    h.set_previous_id(id);
    if unit != 0 {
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
pub fn open(h: &mut impl GroupHost, world: &mut World) {
    h.hide_status_box(world);
    for (slot, control) in BOX_CONTROLS.iter().enumerate() {
        h.bind_status_box(slot as u32, *control);
    }
    for i in 0..9 {
        h.bind_status_box_pair(i);
    }
    h.remove_hot_keys(2);
    h.set_has_unit(false);
}

/// `ShowCommandButton` (0x2682ea) of the unit's command `button` on the status button `control`: the behaviour's or
/// the formation's face for those two commands, shown; its hot key (always firing, pressing the button) added, with a
/// Shift copy in the market's mode.
pub fn show_command_button(h: &mut impl GroupHost, unit: i64, button: u32, control: u32, world: &mut World) {
    if !h.has_button_object(button) {
        return;
    }
    h.set_command(control, button);
    if button == COMMAND_BEHAVIOR {
        let source = match h.behavior(unit, world) {
            Some(0) => Some(BEHAVIOR_SCOUT),
            Some(1) => Some(BEHAVIOR_STAND_GROUND),
            Some(2) => Some(BEHAVIOR_GUARD),
            Some(5) => Some(BEHAVIOR_AGGRESSIVE),
            _ => None,
        };
        match source {
            Some(s) => {
                h.copy_bitmaps(control, s);
            }
            None => {
                h.verify_failed(415);
            }
        }
    } else if button == COMMAND_FORMATION {
        let formation = h.formation(world);
        if (0..8).contains(&formation) {
            h.copy_bitmaps(control, FORMATION_FIRST + formation as u32);
        } else {
            h.verify_failed(462);
        }
    }
    h.show_control(control, true);
    if !h.has_hot_key(button) {
        return;
    }
    h.hot_key(button, control, HotKeyStep::Press);
    h.hot_key(button, control, HotKeyStep::Add);
    if h.mode() != 4 {
        return;
    }
    h.hot_key(button, control, HotKeyStep::AddShifted);
}

/// `ShowSpecialButtons` (0x268dee): an airport's three timed rally countdowns (shown while running), and for the
/// local player's its command 0xc's slot hidden before the WW2 epoch.
pub fn show_special_buttons(h: &mut impl GroupHost, unit: i64, world: &mut World) {
    if !h.is_airport(unit, world) {
        return;
    }
    for i in 1..4 {
        let left = h.time_left(unit, i, world);
        let button = TIMER_BUTTON + i - 1;
        if left > 0 {
            h.show_timer(button, left, world);
        } else {
            h.show_control(button, false);
        }
    }
    if !h.complex_is_local(unit, world) {
        return;
    }
    for k in 0..9 {
        if h.command(unit, k, world) != COMMAND_EARLY_HIDDEN {
            continue;
        }
        if h.before_ww2(unit, world) {
            h.show_control(ACTION_BUTTON + k, false);
        }
    }
}

/// `Update` (0x268f3f) of the same unit: the research buttons' counts cleared; the commands shown again when the
/// unit just died, else for the local player's unit on the map each run of equal queued technologies counted on its
/// research button, the airport's timers, the status box's queued counts; then the status box refreshed.
pub fn update(h: &mut impl GroupHost, unit: i64, world: &mut World) {
    for i in RESEARCH_BUTTON..RESEARCH_BUTTON + 0x60 {
        h.reset_count(i);
    }
    if h.unit_hit_points(unit, world) == 0 && h.hit_points() != 0 {
        h.show_commands(unit, world);
    } else if h.on_map_and_local(unit, world) {
        let worker = h.is_worker(unit, world);
        let timers = h.is_airport(unit, world);
        let count = h.queue_len(unit, worker, world);
        let mut j = 0u32;
        while j < count {
            let key = h.queued_technology(unit, worker, j, world);
            let mut run = 1i32;
            let mut k = j + 1;
            while k < count {
                if h.queued_technology(unit, worker, k, world) != key {
                    break;
                }
                j += 1;
                run += 1;
                k += 1;
            }
            for n in 0..0x60 {
                if h.button_technology(n + RESEARCH_BUTTON) == Some(key) {
                    h.add_count(n + RESEARCH_BUTTON, run);
                    break;
                }
            }
            j += 1;
        }
        if timers {
            show_special_buttons(h, unit, world);
        }
        h.update_queued_counts(unit, world);
    }
    h.refresh_status_box(unit, world);
}

#[cfg(test)]
pub(crate) mod golden;

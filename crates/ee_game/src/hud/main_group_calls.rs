//! The main panel group over one-statement calls: `ShowCommands` (the panel's buttons for the selected unit; the layout
//! itself is `command_panel.rs`'), the hot keys of a status button (`EEMainGroupHotKey`), the hot key event's
//! `ProcessEvent` and the two host calls that take more than one statement. `group` is a command panel key, buttons are
//! HUD slots.

// `c_ulong` is `u32` on Windows and `u64` on LP64: the casts to the shims' `u32` stay
#![allow(clippy::unnecessary_cast)]

use crate::hud::command_panel::*;
use crate::hud::main_group::*;
use crate::hud::status_button::{CommandTarget, Research, TRADES};
use crate::iced_ui::hud_model::bind_command;
use crate::input::hotkeyobj::HotKey;
use crate::ui_host::game_cpp::{Cpp, EeScreensShimText, EeScreensShimULongOut};
use crate::ui_runtime::ui_ids::EEMainGameControl;

/// `kMainGameActionButton1`: the stop button's control.
pub(crate) const EE_SCREENS_MGC_ACTION_BUTTON1: u32 = EEMainGameControl::kMainGameActionButton1 as u32;
/// The timed rally buttons (`kMainGameTimedFighterRally`, `kMainGameTimedBomberRally`,
/// `kMainGameTimedAtomicBomberRally`).
pub(crate) const EE_SCREENS_MGC_TIMED_RALLIES: [u32; 3] = [
    EEMainGameControl::kMainGameTimedFighterRally as u32,
    EEMainGameControl::kMainGameTimedBomberRally as u32,
    EEMainGameControl::kMainGameTimedAtomicBomberRally as u32,
];

/// The unit's complex unit's behavior, asked in the order of the faces.
pub(crate) fn behavior(c: &mut impl Cpp, unit: PanelUnit, world: &ee_sim::World) -> Option<Behavior> {
    [(0, Behavior::Scout), (1, Behavior::StandGround), (2, Behavior::Guard), (5, Behavior::Aggressive)]
        .into_iter()
        .find(|(number, _)| c.mg_unit_behavior_is(unit.handle(), *number, world))
        .map(|(_, behavior)| behavior)
}

/// An airport's countdown on its button, as `gPhysics->GetMinutesAndSeconds` splits it.
pub(crate) fn show_timer(c: &mut impl Cpp, group: usize, control: u32, time: u32, world: &ee_sim::World) {
    let (mut minutes, mut seconds): (u32, u32) = (0, 0);
    c.mg_minutes_seconds(time, EeScreensShimULongOut::of(&mut minutes), EeScreensShimULongOut::of(&mut seconds), world);
    let text = format!("{minutes}:{seconds:02}");
    c.mg_show(group, control);
    c.mg_timer_text(group, control, EeScreensShimText::of(text.as_bytes()));
}

/// `EEMainGroupHotKey`: one step for the hot key `key` of the status button `button`.
pub(crate) fn hot_key(c: &mut impl Cpp, group: usize, key: HotKey, button: usize, step: HotKeyStep) {
    match step {
        HotKeyStep::Press => {
            c.mg_hot_key_always_fire(key);
            hot_key_events(c, key, button);
        }
        HotKeyStep::Add => c.mg_add_hot_key(group, key),
        HotKeyStep::AddShifted => {
            let copy = c.mg_hot_key_copy(group, key);
            c.mg_hot_key_shift(copy);
            hot_key_events(c, copy, button);
            c.mg_add_hot_key(group, copy);
            c.mg_hot_key_delete(copy);
        }
    }
}

/// A hot key's pressed and released events (`EEUIEMGHotKeyStatusButton`) on the button.
fn hot_key_events(c: &mut impl Cpp, key: HotKey, button: usize) {
    let event = c.mg_hot_key_event_new(button, true);
    c.mg_hot_key_pressed_event(key, event);
    if let Some(event) = event {
        c.event_dereference(event);
    }
    let event = c.mg_hot_key_event_new(button, false);
    c.mg_hot_key_unpressed_event(key, event);
    if let Some(event) = event {
        c.event_dereference(event);
    }
}

/// `EEUIEMGHotKeyStatusButton::ProcessEvent` (now the screen event `EE_SCREENS_EV_HOT_KEY`, cpp_events.rs): the
/// button pressed (the saved groups' state reset) or released.
pub(crate) fn hot_key_event(c: &mut impl Cpp, button: usize, pressed: bool, sim_world: &mut ee_sim::World) {
    if button == 0 {
        return;
    }
    let fire = crate::iced_ui::hud_model::command_hot_key(button as u32, pressed);
    if pressed {
        c.mg_saved_groups_reset(sim_world);
    } else if fire {
        #[cfg(not(test))]
        crate::iced_ui::hud_model::dispatch_command(button as u32, false, c.sbt_shift(), sim_world);
    }
}

pub(crate) trait CommandPanel: GroupHost {
    fn node_kind(&self, node: usize, sim_world: &ee_sim::World) -> i64;
}

/// `EEUIFMGMainGroup::ShowCommands`: the command and research buttons of the player's selected unit (civ power
/// buttons, the class's commands, its available techs with hot keys, the airport's timers); all hidden for others.
/// Nested command and timer updates use the same panel host as the refresh.
pub(crate) fn show_commands(
    c: &mut impl Cpp,
    group: usize,
    shown: Option<PanelUnit>,
    host: &mut impl CommandPanel,
    sim_world: &mut ee_sim::World,
) {
    let unit = shown.map_or(0, PanelUnit::handle);
    let complex = if unit != 0 { c.mg_unit_complex(unit, sim_world) } else { 0 };
    c.mg_remove_hot_keys(group);
    crate::iced_ui::hud_model::clear_commands();
    for control in (0x6e..0xce).chain(0x4e..0x57) {
        c.mg_hide(group, control);
    }
    for control in EE_SCREENS_MGC_TIMED_RALLIES {
        c.mg_hide(group, control);
    }
    let local = c.mg_current_player(sim_world);
    let player = if c.mg_player_observer(local, sim_world) { 0 } else { local };
    let mut view = EeScreensPanelView { unit: unit != 0, complex: complex != 0, ..Default::default() };
    if unit != 0 && complex != 0 {
        view.built = c.mg_complex_built(complex, sim_world);
        view.alive = c.mg_unit_alive(unit, sim_world);
        view.commandable = c.mg_complex_commandable(complex, sim_world);
        view.owned = c.mg_unit_player(unit, sim_world) == player;
    }
    view.cancel_hidden = c.mg_cancel_hidden(group);
    view.player = player != 0;
    if !panel_gate(&view) {
        return;
    }
    view.human = c.mg_player_human(player, sim_world);
    if !panel_shown(&view) {
        return;
    }
    let mode = c.mg_mode(group);
    view.mode = mode as _;
    if mode == 1 || mode == 3 {
        let powers = c.mg_rally_powers(player, unit, sim_world);
        view.fanatic = powers.fanaticism;
        view.jit = powers.jit;
        view.jit_on = powers.jit_on;
        let objects = [
            c.mg_button_object(Command::Fanaticism.button()),
            c.mg_button_object(Command::DisableJustInTime.button()),
            c.mg_button_object(Command::EnableJustInTime.button()),
        ];
        let mut position = |o: usize| if o != 0 { c.mg_object_position(o) as _ } else { 0 };
        view.fanatic_position = position(objects[0]);
        view.jit_positions = [position(objects[1]), position(objects[2])];
    } else if mode == 4 {
        for (position, trade) in view.trade_positions.iter_mut().zip(TRADES) {
            let object = c.mg_button_object(Command::Trade(trade).button());
            *position = c.mg_object_position(object) as _;
        }
    }
    for k in 0..9 {
        view.commands[k] = Command::in_slot(c.mg_class_command(unit, k as u32, sim_world) as u32);
    }
    let mut research = Vec::new();
    let mut nodes = Vec::new();
    if mode == 2 || mode == 3 {
        let count = c.mg_research_count(unit, sim_world);
        for m in 0..count {
            let technology = c.mg_research_tech(unit, m, sim_world);
            let node = c.mg_player_node(player, technology, sim_world);
            let object = c.mg_node_object(node, sim_world);
            let position = c.mg_object_position(object);
            let command = c.mg_object_id(object);
            let kind = host.node_kind(node, sim_world);
            let eligible = (0..10000).contains(&position)
                && c.mg_node_available(node, sim_world)
                && (c.mg_node_allowed(node, sim_world) || c.mg_research_queued(complex, node, sim_world));
            research.push(EeScreensPanelResearch {
                position: position as _,
                command: command as _,
                kind: kind as _,
                eligible,
            });
            nodes.push(node);
        }
    }
    let capacity = 8 + 2 + 9 + research.len() + 1;
    for entry in panel_buttons(&view, &research).into_iter().take(capacity) {
        let m = match entry.action {
            PanelAction::Command(command) => {
                show_command_button(host, shown, command, entry.control, sim_world);
                continue;
            }
            PanelAction::Stop => {
                bind_command(EE_SCREENS_MGC_ACTION_BUTTON1, CommandTarget::Command(Command::Stop));
                c.mg_show(group, EE_SCREENS_MGC_ACTION_BUTTON1);
                continue;
            }
            PanelAction::Research(m) => m,
        };
        {
            let node = nodes[m];
            let control = entry.control;
            let button = control as usize;
            let technology = c.mg_research_tech(unit, m as i64, sim_world);
            let (kind, id) = (c.mg_unit_class_type(unit, sim_world), c.mg_unit_id(unit, sim_world));
            bind_command(
                control,
                CommandTarget::Research(Research { technology: technology as i32, unit_id: id, unit_type: kind }),
            );
            c.mg_show(group, control);
            if let Some(key) = c.sbt_node_hot_key(node, sim_world) {
                for step in [HotKeyStep::Press, HotKeyStep::AddShifted, HotKeyStep::Add] {
                    hot_key(c, group, key, button, step);
                }
            }
        }
    }
    if c.mg_complex_airport(complex, sim_world) {
        if let Some(unit) = shown {
            show_special_buttons(host, unit, sim_world);
        }
    }
}

#[cfg(test)]
#[path = "main_group_calls_tests.rs"]
mod tests;

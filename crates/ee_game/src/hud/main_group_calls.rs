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
use crate::ui_runtime::cpp_events::ScreenEvent;
use crate::ui_runtime::ui_ids::EEMainGameControl;
use ee_sim::ids::TechNodeId;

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
        .find(|(number, _)| c.mg_unit_behavior_is(unit.0, *number, world))
        .map(|(_, behavior)| behavior)
}

/// An airport's countdown on its button, as `gPhysics->GetMinutesAndSeconds` splits it.
pub(crate) fn show_timer(c: &mut impl Cpp, control: u32, time: u32, world: &ee_sim::World) {
    let (mut minutes, mut seconds): (u32, u32) = (0, 0);
    c.mg_minutes_seconds(time, EeScreensShimULongOut::of(&mut minutes), EeScreensShimULongOut::of(&mut seconds), world);
    let text = format!("{minutes}:{seconds:02}");
    c.mg_show(control);
    c.mg_timer_text(control, EeScreensShimText::of(text.as_bytes()));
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
    let event = c.screen_event_new(ScreenEvent::Command { button, pressed: true });
    c.mg_hot_key_pressed_event(key, Some(event));
    let event = c.screen_event_new(ScreenEvent::Command { button, pressed: false });
    c.mg_hot_key_unpressed_event(key, Some(event));
}

/// `EEUIEMGHotKeyStatusButton::ProcessEvent` (now [`ScreenEvent::Command`]): the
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
    fn node_kind(&self, node: TechNodeId, sim_world: &ee_sim::World) -> i64;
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
    let unit = shown.map(|unit| unit.0);
    let complex = unit.and_then(|unit| c.mg_unit_complex(unit, sim_world));
    c.mg_remove_hot_keys(group);
    crate::iced_ui::hud_model::clear_commands();
    for control in (0x6e..0xce).chain(0x4e..0x57) {
        c.mg_hide(control);
    }
    for control in EE_SCREENS_MGC_TIMED_RALLIES {
        c.mg_hide(control);
    }
    let player = c.mg_current_player(sim_world).filter(|&player| !c.mg_player_observer(player, sim_world));
    let mut view = EeScreensPanelView { unit: unit.is_some(), complex: complex.is_some(), ..Default::default() };
    if let (Some(unit), Some(complex)) = (unit, complex) {
        view.built = c.mg_complex_built(complex, sim_world);
        view.alive = c.mg_unit_alive(unit, sim_world);
        view.commandable = c.mg_complex_commandable(complex, sim_world);
        view.owned = c.mg_unit_player(unit, sim_world) == player;
    }
    view.cancel_hidden = c.mg_cancel_hidden();
    view.player = player.is_some();
    if !panel_gate(&view) {
        return;
    }
    let (Some(unit), Some(complex), Some(player)) = (unit, complex, player) else { return };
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
        view.fanatic_position = c.mg_button_position(Command::Fanaticism.button()) as _;
        view.jit_positions = [Command::DisableJustInTime, Command::EnableJustInTime]
            .map(|command| c.mg_button_position(command.button()) as _);
    } else if mode == 4 {
        for (position, trade) in view.trade_positions.iter_mut().zip(TRADES) {
            *position = c.mg_button_position(Command::Trade(trade).button()) as _;
        }
    }
    for (k, command) in view.commands.iter_mut().enumerate() {
        *command = Command::in_slot(c.mg_class_command(unit, k as u32, sim_world));
    }
    let mut technologies = Vec::new();
    if mode == 2 || mode == 3 {
        c.mg_research(unit, &mut technologies, sim_world);
    }
    let mut research = Vec::new();
    let mut nodes = Vec::new();
    for &technology in &technologies {
        let node = c.mg_player_node(player, technology, sim_world);
        nodes.push(node);
        research.push(node.map_or_else(EeScreensPanelResearch::default, |node| {
            let position = c.mg_node_position(node, sim_world);
            let command = c.mg_node_command(node, sim_world);
            let kind = host.node_kind(node, sim_world);
            let eligible = (0..10000).contains(&position)
                && c.mg_node_available(node, sim_world)
                && (c.mg_node_allowed(node, sim_world) || c.mg_research_queued(complex, node, sim_world));
            EeScreensPanelResearch { position: position as _, command: command as _, kind: kind as _, eligible }
        }));
    }
    let capacity = 8 + 2 + 9 + research.len() + 1;
    for entry in panel_buttons(&view, &research).into_iter().take(capacity) {
        let control = entry.control;
        let m = match entry.action {
            PanelAction::Command(command) => {
                show_command_button(host, shown, command, control, sim_world);
                continue;
            }
            PanelAction::Stop => {
                bind_command(EE_SCREENS_MGC_ACTION_BUTTON1, CommandTarget::Command(Command::Stop));
                c.mg_show(EE_SCREENS_MGC_ACTION_BUTTON1);
                continue;
            }
            PanelAction::Research(m) => m,
        };
        let (unit_type, unit_id) = (c.mg_unit_class_type(unit, sim_world), c.mg_unit_id(unit, sim_world));
        bind_command(control, CommandTarget::Research(Research { technology: technologies[m], unit_id, unit_type }));
        c.mg_show(control);
        if let Some(key) = nodes[m].and_then(|node| c.sbt_node_hot_key(node, sim_world)) {
            for step in [HotKeyStep::Press, HotKeyStep::AddShifted, HotKeyStep::Add] {
                hot_key(c, group, key, control as usize, step);
            }
        }
    }
    if c.mg_complex_airport(complex, sim_world) {
        show_special_buttons(host, PanelUnit(unit), sim_world);
    }
}

#[cfg(test)]
#[path = "main_group_calls_tests.rs"]
mod tests;

//! Command and research placement for both hosts of the Iced HUD.
use crate::iced_ui::hud::Control;
use ee_hud::panel::{Command, TRADES};

/// The simulation can select a female citizen when it promotes the
/// citizen in the queue. Both variants use the same production button.
pub fn production_button(technology: u32) -> u32 {
    use ee_data::known::tech;
    if technology == tech::FEMALE_CITIZEN.raw() as u32 {
        tech::CITIZEN.raw() as u32
    } else {
        technology
    }
}

/// Which buttons the main group shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PanelMode {
    #[default]
    None,
    Commands,
    /// The research and the stop button.
    Research,
    CommandsAndResearch,
    Market,
}

impl PanelMode {
    pub fn commands(self) -> bool {
        matches!(self, Self::Commands | Self::CommandsAndResearch)
    }

    pub fn research(self) -> bool {
        matches!(self, Self::Research | Self::CommandsAndResearch)
    }

    /// The original's number, which the recorded traces hold.
    #[cfg(test)]
    pub fn from_number(number: i64) -> Self {
        [Self::None, Self::Commands, Self::Research, Self::CommandsAndResearch, Self::Market][number as usize]
    }
}

/// What `EEUIFMGMainGroup::ShowCommands` reads before it lays the panel out: whether it shows at all (a built,
/// living, commandable complex unit of the local human, non-observing player, no targeting mode on) and what the
/// mode's buttons need.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeScreensPanelView {
    pub unit: bool,
    pub complex: bool,
    pub built: bool,
    pub alive: bool,
    pub commandable: bool,
    /// The unit's owner is the local player (not observing).
    pub owned: bool,
    pub cancel_hidden: bool,
    pub player: bool,
    pub human: bool,
    pub mode: PanelMode,
    /// The fanaticism power and a fanatic-capable unit; the just-in-time power and a rally point; its state.
    pub fanatic: bool,
    pub jit: bool,
    pub jit_on: bool,
    /// The button objects' positions: fanaticism, just in time disabled and enabled, the eight trades.
    pub fanatic_position: i32,
    pub jit_positions: [i32; 2],
    pub trade_positions: [i32; 8],
    /// The class's nine command slots, `None` a free one.
    pub commands: [Option<Command>; 9],
}

/// One research technology of the class: its button object's position and id, whether it is
/// researched as often as it is paid, and whether it is
/// shown (a position in 0..10000, available, allowed or already queued).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeScreensPanelResearch {
    pub position: i32,
    pub command: i32,
    pub repeatable: bool,
    pub eligible: bool,
}

/// What a button of the panel does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelAction {
    /// A command button's (`ShowCommandButton(button, control)`).
    Command(Command),
    /// The class's research technology of this index (`SetTechButton`).
    Research(usize),
    /// The stop command, on the first action button.
    Stop,
}

/// One button the panel shows, in the order the original shows them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EeScreensPanelButton {
    pub action: PanelAction,
    pub control: Control,
}

/// The panel's gate but for the player's `IsHuman` (the original asks it last).
pub fn panel_gate(v: &EeScreensPanelView) -> bool {
    v.unit && v.complex && v.built && v.alive && v.commandable && v.owned && v.cancel_hidden && v.player
}

/// Whether the panel shows any button for the selection.
pub fn panel_shown(v: &EeScreensPanelView) -> bool {
    panel_gate(v) && v.human
}

/// `ShowCommands`' layout: the buttons the panel shows and where (a repeatable research command takes the next free slot from the first, the original's slot search
/// never running in mode 2, where no slot was counted).
pub fn panel_buttons(v: &EeScreensPanelView, research: &[EeScreensPanelResearch]) -> Vec<EeScreensPanelButton> {
    let mut out = Vec::new();
    if !panel_shown(v) {
        return out;
    }
    let command = |command, control| EeScreensPanelButton { action: PanelAction::Command(command), control };
    let mut free_slot: i32 = -1;
    match v.mode {
        PanelMode::Market => {
            for (&trade, &position) in TRADES.iter().zip(&v.trade_positions) {
                out.push(command(Command::Trade(trade), Control::Research(position as u32)));
            }
        }
        PanelMode::Commands | PanelMode::CommandsAndResearch => {
            if v.fanatic {
                out.push(command(Command::Fanaticism, Control::Research(v.fanatic_position as u32)));
            }
            if v.jit {
                let (button, position) = if v.jit_on {
                    (Command::DisableJustInTime, v.jit_positions[0])
                } else {
                    (Command::EnableJustInTime, v.jit_positions[1])
                };
                out.push(command(button, Control::Research(position as u32)));
            }
            for (k, &c) in v.commands.iter().enumerate() {
                if let Some(c) = c {
                    out.push(command(c, Control::Action(k as u32)));
                } else if free_slot < 0 {
                    free_slot = k as i32;
                }
            }
        }
        PanelMode::Research => {
            out.push(EeScreensPanelButton { action: PanelAction::Stop, control: Control::Action(0) })
        }
        PanelMode::None => {}
    }
    if v.mode.research() {
        for (m, r) in research.iter().enumerate() {
            if !r.eligible {
                continue;
            }
            let index = if r.position < 0 || r.position > 0x5f { 0x5f } else { r.position };
            if r.command < 0x32 && r.repeatable {
                // `for (unsigned long n = theFreeSlot; ...)`: a slot of -1 searches nothing
                let mut n = free_slot as u32;
                while n < 9 {
                    if v.commands[n as usize].is_none() {
                        out.push(command(Command::from_button(r.command as u32), Control::Action(n)));
                        free_slot += 1;
                        break;
                    }
                    n += 1;
                }
            } else {
                out.push(EeScreensPanelButton {
                    action: PanelAction::Research(m),
                    control: Control::Research(index as u32),
                });
            }
        }
    }
    out
}

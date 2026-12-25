//! The in-game command panel's buttons (`User Interface Thread/EEUIFMGStatusButton.cpp`): whether a button is
//! available (`CopyData`: a command by its own test, a technology by the player's `CanProduce` or, for a calamity
//! with a cost, by a selected unit that can pay it), which icon it draws, what its tooltip is made of
//! (`GetHelpString`), and the targeting modes its commands start (`Command`); and the panel's layout
//! (`EEUIFMGMainGroup::ShowCommands`: which command, trade, civ power and research buttons show, and where).
//!
//! The buttons, the selected group, the tech nodes, the strings and every call into the simulation are the caller's; it
//! hands over what the tests read (per selected unit only what the button's test needs) and applies the answer.

use crate::hud::status_button::{Trade, TRADES};
use crate::iced_ui::hud::Control;
use crate::input::mouse_modes::MouseMode;
use crate::rts::mouse::PointerShape;
use ee_data::known;
use ee_sim::ids::ClassId;

/// What a command button does. The database gives a unit's commands as button numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    SecondPage,
    FirstPage,
    Unload,
    Stop,
    TimedAtomicBomberRally,
    AttackGround,
    Rally,
    FighterRally,
    BomberRally,
    AtomicBomberRally,
    TimedRally,
    TimedFighterRally,
    TimedBomberRally,
    Patrol,
    ReplantFarms,
    /// A priest's conversion.
    Convert,
    ClearAirport,
    Explore,
    Garrison,
    Lock,
    Unlock,
    Repair,
    SelfDestruct,
    /// The panel of unit behaviors, and that of formations.
    Behaviors,
    Formations,
    Disband,
    Heal,
    /// A cyber's conversion.
    Assimilate,
    Pack,
    Unpack,
    ParatrooperRally,
    Fanaticism,
    DisableJustInTime,
    EnableJustInTime,
    Trade(Trade),
    /// A button without an action: it shows its icon and its help.
    Other(u32),
}

/// Each command's button, but for the trades'.
const BUTTONS: [(u32, Command); 34] = [
    (0, Command::SecondPage),
    (1, Command::FirstPage),
    (2, Command::Unload),
    (3, Command::Stop),
    (5, Command::TimedAtomicBomberRally),
    (6, Command::AttackGround),
    (7, Command::Rally),
    (9, Command::FighterRally),
    (10, Command::BomberRally),
    (12, Command::AtomicBomberRally),
    (13, Command::TimedRally),
    (14, Command::TimedFighterRally),
    (15, Command::TimedBomberRally),
    (18, Command::Patrol),
    (19, Command::ReplantFarms),
    (20, Command::Convert),
    (22, Command::ClearAirport),
    (23, Command::Explore),
    (24, Command::Garrison),
    (25, Command::Lock),
    (26, Command::Unlock),
    (27, Command::Repair),
    (28, Command::SelfDestruct),
    (29, Command::Behaviors),
    (30, Command::Formations),
    (31, Command::Disband),
    (34, Command::Heal),
    (35, Command::Assimilate),
    (36, Command::Pack),
    (37, Command::Unpack),
    (38, Command::ParatrooperRally),
    (40, Command::Fanaticism),
    (41, Command::DisableJustInTime),
    (42, Command::EnableJustInTime),
];
/// The first market trade's button; the others follow in the order of [`TRADES`].
const FIRST_TRADE: u32 = 1500;

impl Command {
    /// The command of the database's button `number`.
    pub fn from_button(number: u32) -> Self {
        let trade = number.checked_sub(FIRST_TRADE).and_then(|k| TRADES.get(k as usize));
        if let Some(&trade) = trade {
            return Self::Trade(trade);
        }
        BUTTONS.iter().find(|(button, _)| *button == number).map_or(Self::Other(number), |&(_, command)| command)
    }

    /// The command of a unit class's slot holding `number`; `None` for a free slot.
    pub fn in_slot(number: u32) -> Option<Self> {
        (2..0x32).contains(&number).then(|| Self::from_button(number))
    }

    /// The command's button: its row in the database, its help and its icon.
    pub fn button(self) -> u32 {
        match self {
            Self::Other(number) => number,
            Self::Trade(trade) => FIRST_TRADE + TRADES.iter().position(|t| *t == trade).unwrap_or(0) as u32,
            _ => BUTTONS.iter().find(|(_, command)| *command == self).map_or(0, |&(button, _)| button),
        }
    }
}

/// What decides whether a button is available.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonTest {
    /// A command button that is always available.
    Always,
    /// Go fanatic (0x28): a selected unit in unit set 0x2f that is not cloaked.
    Fanatic,
    /// Unload (2): a selected unit that is not a teleporter short of the fortress unload power.
    Unload,
    /// A market trade: the player can afford it.
    Trade,
    /// Just-in-time manufacturing (0x29, 0x2a): not in the deathmatch delay.
    JustInTime,
    /// A technology: the player's `CanProduce`.
    Produce,
    /// A calamity with a cost: a selected unit of the node's types with the power to pay it.
    Power,
}

/// The test a command button's availability takes.
pub fn command_test(command: Command) -> ButtonTest {
    match command {
        Command::Fanaticism => ButtonTest::Fanatic,
        Command::Unload => ButtonTest::Unload,
        Command::Trade(_) => ButtonTest::Trade,
        Command::EnableJustInTime | Command::DisableJustInTime => ButtonTest::JustInTime,
        _ => ButtonTest::Always,
    }
}

/// A technology button's test: a calamity with a cost by the selected units' power, anything else `CanProduce`.
pub fn tech_test(calamity: bool, cost: i32) -> ButtonTest {
    if calamity && cost != 0 {
        ButtonTest::Power
    } else {
        ButtonTest::Produce
    }
}

/// What a button's test reads of one selected unit (`present` false: the group's entry is empty).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeScreensButtonUnit {
    pub present: bool,
    pub unit_type: ClassId,
    pub power: i32,
    /// The fanatic test: in unit set 0x2f, cloaked.
    pub in_set: bool,
    pub cloaked: bool,
    /// The calamity test: the tech node holds the unit's type.
    pub in_node: bool,
}

/// What a button's test reads besides the units.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeScreensButtonFacts {
    /// The player has a selected group (else no unit test passes).
    pub has_group: bool,
    pub affordable: bool,
    pub can_produce: bool,
    /// `gGameResources`, the game clock and the deathmatch JIT delay (seconds: `kWorldDeathmatchJitManufacturingDelay`).
    pub game_resources: i32,
    pub clock: f32,
    pub jit_delay: u32,
    pub unload_cost: i32,
    pub calamity_cost: i32,
}

/// Whether the button is available under its test (the original's "found" loops: any unit that passes).
pub fn available(test: ButtonTest, facts: &EeScreensButtonFacts, units: &[EeScreensButtonUnit]) -> bool {
    let any = |f: &dyn Fn(&EeScreensButtonUnit) -> bool| facts.has_group && units.iter().any(f);
    match test {
        ButtonTest::Fanatic => any(&|u| u.present && u.in_set && !u.cloaked),
        ButtonTest::Unload => {
            any(&|u| u.present && !(u.unit_type == known::unit::B_TELEPORTER && u.power < facts.unload_cost))
        }
        ButtonTest::Trade => facts.affordable,
        // `gGameResources == 4 && clock < (float)(long)(delay * 1000)`: unavailable
        ButtonTest::JustInTime => {
            let delay = facts.jit_delay.wrapping_mul(1000) as i32 as f32;
            !(facts.game_resources == 4 && facts.clock < delay)
        }
        ButtonTest::Produce => facts.can_produce,
        ButtonTest::Power => any(&|u| u.present && u.power >= facts.calamity_cost && u.in_node),
        ButtonTest::Always => true,
    }
}

/// The bitmap a button draws its icon as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonIcon {
    Face,
    Pressed,
}

/// The icon `CopyData` draws: none without a button object or for the buttons of the behaviors and the
/// formations, else pressed when the state's bitmap is the pressed one (a state
/// past the three draws none, which is the pressed one only when there is none).
pub fn icon(
    has_object: bool,
    command: Option<Command>,
    state: u32,
    normal_is_pressed: bool,
    focused_is_pressed: bool,
    pressed_is_none: bool,
) -> Option<ButtonIcon> {
    if !has_object || matches!(command, Some(Command::Behaviors | Command::Formations)) {
        return None;
    }
    let pressed = match state {
        0 => normal_is_pressed,
        1 => focused_is_pressed,
        2 => true,
        _ => pressed_is_none,
    };
    Some(if pressed { ButtonIcon::Pressed } else { ButtonIcon::Face })
}

/// The first string of a command button's tooltip (`IDS_ACTION_BUTTON_HELP_FIRST` + the button).
pub fn command_help_string(command: Command) -> i32 {
    (command.button() as i32).wrapping_add(6001)
}

/// Whether a command's tooltip adds the selected priest's conversion cost.
pub fn command_help_priest(command: Command) -> bool {
    matches!(command, Command::Convert | Command::Assimilate)
}

/// The class a technology actually finds in the player's table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TechClass {
    pub id: ClassId,
    pub upgrade_named: bool,
    pub population: i32,
}

/// The source of a technology's display name and the key it needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TechName {
    Class(ClassId),
    Upgrade(ClassId),
    Node(i32),
}

/// Everything the button needs after it has read the node and class.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TechHelp {
    pub name: TechName,
    /// Show this power cost in place of the ordinary cost string.
    pub power: Option<i32>,
    pub population: Option<i32>,
    /// The node's name after the cost, for units with a name.
    pub unit_name: Option<i32>,
}

/// `GetHelpString` compares the class population as an unsigned count.
/// Keep the signed value for the game's text formatter.
pub fn tech_help(class: Option<TechClass>, calamity_cost: i32, makes_unit: bool, name_id: i32) -> TechHelp {
    let name = match class {
        None => TechName::Node(name_id),
        Some(c) if c.upgrade_named => TechName::Upgrade(c.id),
        Some(c) => TechName::Class(c.id),
    };
    TechHelp {
        name,
        power: (calamity_cost != 0).then_some(calamity_cost),
        population: class.map(|c| c.population).filter(|&p| p as u32 > 1),
        unit_name: (makes_unit && name_id > 0).then_some(name_id),
    }
}

/// A targeting mode a command starts (`Command`): the main game form's mode, and for the attack ground and
/// garrison commands the pointer the cursor is locked to first. The form then shows its cancel button and refreshes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeScreensCommandMode {
    pub mode: MouseMode,
    pub pointer: Option<PointerShape>,
}

/// The targeting mode of `command`, if it starts one.
pub fn command_mode(command: Command) -> Option<EeScreensCommandMode> {
    let mode = |mode| EeScreensCommandMode { mode, pointer: None };
    let locked = |mode, pointer| EeScreensCommandMode { mode, pointer: Some(pointer) };
    Some(match command {
        Command::TimedAtomicBomberRally => mode(MouseMode::TimedAtomicBomberRally),
        Command::AttackGround => locked(MouseMode::AttackGround, PointerShape::AttackGround),
        Command::Rally => mode(MouseMode::Rally),
        Command::FighterRally => mode(MouseMode::FighterRally),
        Command::BomberRally => mode(MouseMode::BomberRally),
        Command::ParatrooperRally => mode(MouseMode::ParatrooperRally),
        Command::AtomicBomberRally => mode(MouseMode::AtomicBomberRally),
        Command::TimedRally => mode(MouseMode::TimedRally),
        Command::TimedFighterRally => mode(MouseMode::TimedFighterRally),
        Command::TimedBomberRally => mode(MouseMode::TimedBomberRally),
        Command::Garrison => locked(MouseMode::Garrison, PointerShape::Garrison),
        _ => return None,
    })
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

#[cfg(test)]
mod golden;
#[cfg(test)]
mod golden_layout;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tests() {
        assert_eq!(command_test(Command::Fanaticism), ButtonTest::Fanatic);
        assert_eq!(command_test(Command::from_button(0x5e3)), ButtonTest::Trade);
        assert_eq!(command_test(Command::from_button(0x5e4)), ButtonTest::Always);
        let facts = EeScreensButtonFacts { has_group: true, unload_cost: 100, ..Default::default() };
        let teleporter = EeScreensButtonUnit {
            present: true,
            unit_type: known::unit::B_TELEPORTER,
            power: 99,
            ..Default::default()
        };
        assert!(!available(ButtonTest::Unload, &facts, &[teleporter]));
        assert!(available(
            ButtonTest::Unload,
            &facts,
            &[teleporter, EeScreensButtonUnit { present: true, ..teleporter }.with_type(ClassId::new(1))]
        ));
        assert!(!available(
            ButtonTest::Unload,
            &EeScreensButtonFacts { has_group: false, ..facts },
            &[teleporter.with_type(ClassId::new(1))]
        ));
        let jit = EeScreensButtonFacts { game_resources: 4, clock: 59_999.0, jit_delay: 60, ..facts };
        assert!(!available(ButtonTest::JustInTime, &jit, &[]));
        assert!(available(ButtonTest::JustInTime, &EeScreensButtonFacts { clock: 60_000.0, ..jit }, &[]));
        assert_eq!(tech_test(true, 0), ButtonTest::Produce);
        assert_eq!(tech_test(true, 5), ButtonTest::Power);
    }

    impl EeScreensButtonUnit {
        fn with_type(self, unit_type: ClassId) -> Self {
            EeScreensButtonUnit { unit_type, ..self }
        }
    }

    #[test]
    fn technology_help_keeps_the_key_for_each_name_and_cost() {
        let id = ClassId::new(19);
        let class = TechClass { id, upgrade_named: false, population: 2 };
        assert_eq!(
            tech_help(Some(class), 40, true, 7),
            TechHelp { name: TechName::Class(id), power: Some(40), population: Some(2), unit_name: Some(7) }
        );
        assert_eq!(
            tech_help(None, 0, false, 5),
            TechHelp { name: TechName::Node(5), power: None, population: None, unit_name: None }
        );
        let upgrade = TechClass { upgrade_named: true, population: 1, ..class };
        assert_eq!(
            tech_help(Some(upgrade), 0, true, -1),
            TechHelp { name: TechName::Upgrade(id), power: None, population: None, unit_name: None }
        );
        let legacy = TechClass { population: -1, ..class };
        assert_eq!(tech_help(Some(legacy), 0, false, 5).population, Some(-1));
    }

    #[test]
    fn icons_help_and_modes() {
        assert_eq!(icon(true, Some(Command::Behaviors), 0, false, false, false), None);
        assert_eq!(icon(true, Some(Command::Stop), 2, false, false, false), Some(ButtonIcon::Pressed));
        assert_eq!(icon(true, None, 3, false, false, true), Some(ButtonIcon::Pressed));
        assert_eq!(icon(true, Some(Command::Stop), 0, false, true, false), Some(ButtonIcon::Face));
        assert_eq!(command_help_string(Command::Stop), 6004);
        assert_eq!(
            command_mode(Command::AttackGround),
            Some(EeScreensCommandMode { mode: MouseMode::AttackGround, pointer: Some(PointerShape::AttackGround) })
        );
        assert_eq!(command_mode(Command::Stop), None);
    }

    #[test]
    fn every_button_is_one_command() {
        for number in (0..0x40).chain(0x5d0..0x5f0) {
            assert_eq!(Command::from_button(number).button(), number);
        }
        assert_eq!(Command::from_button(0x5dc), Command::Trade(TRADES[0]));
        assert_eq!(Command::from_button(0x5e3), Command::Trade(TRADES[7]));
        assert_eq!(Command::from_button(0x5e4), Command::Other(0x5e4));
        // the slots past the commands are free, whatever they hold
        assert_eq!([0, 1, 0x32, 0x5dc].map(Command::in_slot), [None; 4]);
        assert_eq!(Command::in_slot(2), Some(Command::Unload));
        assert_eq!(Command::in_slot(0x31), Some(Command::Other(0x31)));
    }
}

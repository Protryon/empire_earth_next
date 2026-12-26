//! The in-game command panel's buttons (`User Interface Thread/EEUIFMGStatusButton.cpp`): whether a button is
//! available (`CopyData`: a command by its own test, a technology by the player's `CanProduce` or, for a calamity
//! with a cost, by a selected unit that can pay it), which icon it draws, what its tooltip is made of
//! (`GetHelpString`), and the targeting modes its commands start (`Command`); and the panel's layout
//! (`EEUIFMGMainGroup::ShowCommands`: which command, trade, civ power and research buttons show, and where).
//!
//! The buttons, the selected group, the tech nodes, the strings and every call into the simulation are the caller's; it
//! hands over what the tests read (per selected unit only what the button's test needs) and applies the answer.

#[cfg(test)]
use crate::hud::status_button::TRADES;
use crate::input::mouse_modes::MouseMode;
use crate::rts::mouse::PointerShape;
use ee_sim::ids::ClassId;

pub use ee_hud::panel::Command;

pub use ee_hud::buttons::{available, command_test, tech_test, ButtonTest, EeScreensButtonFacts, EeScreensButtonUnit};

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

pub use super::panel_layout::*;

#[cfg(test)]
mod golden;
#[cfg(test)]
mod golden_layout;

#[cfg(test)]
mod tests {
    use super::*;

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

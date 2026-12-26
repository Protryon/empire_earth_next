//! Availability and message construction for both presentations of the command panel.
//! The input host handles buttons which change its cursor or require another click.
pub use crate::panel::AirportCommand;
use crate::panel::{Command, Trade};
use ee_data::known;
use ee_sim::controls::Command as Msg;
use ee_sim::ids::{ClassId, PlayerHandle, SavedUnitId, UnitHandle};
use ee_sim::message_ids::GameMessageKind as Kind;

#[derive(Default)]
pub struct RallyPowers {
    pub fanaticism: bool,
    pub jit: bool,
    pub jit_on: bool,
}

fn can_rally(world: &ee_sim::World, unit: UnitHandle) -> bool {
    use ee_sim::unit_ids::EEUnitCategory::{kUnitCategoryNavalBuilding, kUnitCategorySpaceBuilding};
    let Some(class) = world
        .units()
        .get_by_handle(unit)
        .and_then(|part| world.units().get(part.unit.complex_unit?))
        .and_then(|unit| world.class(unit.unit.unit_class?))
    else {
        return false;
    };
    let f = &class.fields;
    let is_land = ee_sim::units::cls_dispatch::is_land_building(f.category);
    (is_land && f.can_set_rally_point)
        || ((f.category == kUnitCategoryNavalBuilding || f.category == kUnitCategorySpaceBuilding)
            && f.air_traffic_type != 0)
        || f.unit_type == known::unit::CP_MISSILE_BASE
}

pub fn rally_powers(player: PlayerHandle, unit: UnitHandle, sim_world: &ee_sim::World) -> RallyPowers {
    let world = sim_world;
    world
        .player_by_handle(player)
        .map(|p| {
            let has = |power| ee_sim::units::player_civ::has_power(world.data(), p, power);
            RallyPowers {
                fanaticism: has(known::civ_power::FANATICISM)
                    && ee_sim::units::UnitMembership { unit: Some(unit), index: 0x2f }.resolve(world),
                jit: has(known::civ_power::JUST_IN_TIME_MANUFACTURING) && can_rally(world, unit),
                jit_on: p.fields.jit_manufacturing,
            }
        })
        .unwrap_or_default()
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

/// A message a press sends to the simulation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonMessage {
    /// The first selected unit unloads where it stands.
    Unload,
    Stop,
    Disband,
    SelfDestruct,
    Patrol,
    ReplantFarms,
    ClearAirport,
    Explore,
    Lock(bool),
    Pack(bool),
    GoFanatic,
    JustInTime,
    Exchange {
        trade: Trade,
        shift: bool,
    },
    /// The button's technology, or five of its units.
    Research {
        five: bool,
    },
    CancelResearch {
        five: bool,
    },
}

/// A send that does not require the selected unit's ID or a production node.
pub fn status_button(message: ButtonMessage) -> Option<Msg> {
    let kind = match message {
        ButtonMessage::Stop => Kind::StopActiveGroup,
        ButtonMessage::Disband => Kind::Disband,
        ButtonMessage::SelfDestruct => Kind::SelfDestruct,
        ButtonMessage::Patrol => return Some(Msg::new(Kind::Patrol, &[(-1).into()])),
        ButtonMessage::ReplantFarms => return Some(Msg::new(Kind::ReplantFarms, &[(-1).into()])),
        ButtonMessage::ClearAirport => Kind::ClearAirportCommands,
        ButtonMessage::Explore => Kind::Explore,
        ButtonMessage::Lock(lock) => return Some(Msg::new(Kind::LockUnlock, &[lock.into()])),
        ButtonMessage::Pack(pack) => return Some(Msg::new(Kind::PackUnpack, &[pack.into()])),
        ButtonMessage::GoFanatic => Kind::GoFanatic,
        ButtonMessage::JustInTime => Kind::JitManufacturing,
        ButtonMessage::Exchange { trade, shift } => {
            return Some(Msg::new(
                Kind::ExchangeResources,
                &[trade.sell.into(), (trade.resource as i32).into(), shift.into()],
            ));
        }
        ButtonMessage::Unload | ButtonMessage::Research { .. } | ButtonMessage::CancelResearch { .. } => {
            return None;
        }
    };
    Some(Msg::new(kind, &[]))
}

pub fn airport(command: AirportCommand, at: [f32; 2], target: Option<SavedUnitId>, queued: bool) -> Msg {
    Msg::new(
        Kind::SetAirportCommand,
        &[at.into(), (command as i32).into(), SavedUnitId::to_record(target).into(), queued.into()],
    )
}

pub fn improvement(unit: u32, kind: ee_sim::game_ids::EEImprovementKind, buy: bool) -> Msg {
    let command = if buy { Kind::ImproveUnit } else { Kind::RemoveImprovement };
    Msg::new(command, &[unit.into(), (kind as i32).into()])
}

pub fn cast(caster: i32, target: i32, [x, y]: [i32; 2], tech: ee_sim::ids::TechnologyId) -> Msg {
    Msg::new(Kind::CastCalamity, &[caster.into(), target.into(), x.into(), y.into(), tech.raw().into()])
}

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
}

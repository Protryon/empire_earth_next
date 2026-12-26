//! The setup's controls: those that hold a value or start something. What is only shown belongs to the iced screen.

use crate::lobby::setup::{Choice, Flag, Seat};
#[cfg(not(target_os = "unknown"))]
use ee_sim::app::options_fields::LobbyOption;
#[cfg(not(target_os = "unknown"))]
use ee_sim::ids::LobbySeat;

// The browser setup needs only the visible seats. It never invents a player id.
#[cfg(target_os = "unknown")]
type LobbySeat = Seat;

/// A control of the setup. The live tests and EE-SIM name one by its number in the database, and the order here is
/// that of the numbers: the fixture reports the controls in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Control {
    Start,
    Cancel,
    Ready(LobbySeat),
    PlayerType(LobbySeat),
    Team(LobbySeat),
    Colour(LobbySeat),
    Citizens(LobbySeat),
    GameType,
    MapSize,
    MapType,
    Resources,
    EpochStart,
    EpochEnd,
    UnitLimit,
    Wonders,
    Variant,
    Difficulty,
    Speed,
    RecordGames,
    RevealMap,
    CustomCivs,
    LockTeams,
    LockSpeed,
    CheatCodes,
    Victory,
    /// The port's menu of AIs.
    Engine(LobbySeat),
}

impl Control {
    /// The option boxes with check marks.
    pub(crate) const CHECKS: [Self; 7] = [
        Self::RecordGames,
        Self::RevealMap,
        Self::CustomCivs,
        Self::LockTeams,
        Self::LockSpeed,
        Self::CheatCodes,
        Self::Victory,
    ];

    /// The control's number in the database; a seat's follow the first seat's.
    pub fn number(self) -> u32 {
        let of = |seat: LobbySeat, first: u32| first + u32::from(seat.raw());
        match self {
            Self::Start => 10,
            Self::Cancel => 11,
            Self::Ready(seat) => of(seat, 12),
            Self::PlayerType(seat) => of(seat, 30),
            Self::Team(seat) => of(seat, 62),
            Self::Colour(seat) => of(seat, 78),
            Self::Citizens(seat) => of(seat, 126),
            Self::GameType => 175,
            Self::MapSize => 177,
            Self::MapType => 179,
            Self::Resources => 181,
            Self::EpochStart => 183,
            Self::EpochEnd => 185,
            Self::UnitLimit => 187,
            Self::Wonders => 189,
            Self::Variant => 205,
            Self::Difficulty => 207,
            Self::Speed => 209,
            Self::RecordGames => 214,
            Self::RevealMap => 215,
            Self::CustomCivs => 216,
            Self::LockTeams => 217,
            Self::LockSpeed => 218,
            Self::CheatCodes => 219,
            Self::Victory => 220,
            Self::Engine(seat) => of(seat, 275),
        }
    }

    fn all() -> impl Iterator<Item = Self> {
        const OF_A_SEAT: [fn(LobbySeat) -> Control; 6] =
            [Control::Ready, Control::PlayerType, Control::Team, Control::Colour, Control::Citizens, Control::Engine];
        [
            Self::Start,
            Self::Cancel,
            Self::GameType,
            Self::MapSize,
            Self::MapType,
            Self::Resources,
            Self::EpochStart,
            Self::EpochEnd,
            Self::UnitLimit,
            Self::Wonders,
            Self::Variant,
            Self::Difficulty,
            Self::Speed,
        ]
        .into_iter()
        .chain(Self::CHECKS)
        .chain(OF_A_SEAT.into_iter().flat_map(|of| LobbySeat::all().map(of)))
    }

    /// The control a live test or EE-SIM names.
    pub fn from_number(number: u32) -> Option<Self> {
        Self::all().find(|control| control.number() == number)
    }

    /// The seat whose row it is in.
    #[cfg(not(target_os = "unknown"))]
    pub(crate) fn seat(self) -> Option<LobbySeat> {
        match self {
            Self::Ready(seat)
            | Self::PlayerType(seat)
            | Self::Team(seat)
            | Self::Colour(seat)
            | Self::Citizens(seat)
            | Self::Engine(seat) => Some(seat),
            _ => None,
        }
    }
}

#[cfg(not(target_os = "unknown"))]
impl From<Seat> for LobbySeat {
    fn from(seat: Seat) -> Self {
        Self::from_index(seat.place()).expect("the setup shows fewer seats than the lobby has")
    }
}

fn visible_seat(seat: Seat) -> LobbySeat {
    #[cfg(target_os = "unknown")]
    let result = seat;
    #[cfg(not(target_os = "unknown"))]
    let result = seat.into();
    result
}

impl From<Choice> for Control {
    fn from(choice: Choice) -> Self {
        match choice {
            Choice::PlayerType(seat) => Self::PlayerType(visible_seat(seat)),
            Choice::Team(seat) => Self::Team(visible_seat(seat)),
            Choice::Citizens(seat) => Self::Citizens(visible_seat(seat)),
            Choice::Engine(seat) => Self::Engine(visible_seat(seat)),
            Choice::MapSize => Self::MapSize,
            Choice::MapType => Self::MapType,
            Choice::Resources => Self::Resources,
            Choice::EpochStart => Self::EpochStart,
            Choice::EpochEnd => Self::EpochEnd,
            Choice::UnitLimit => Self::UnitLimit,
            Choice::Wonders => Self::Wonders,
            Choice::Variant => Self::Variant,
            Choice::Difficulty => Self::Difficulty,
            Choice::Speed => Self::Speed,
        }
    }
}

impl From<Flag> for Control {
    fn from(flag: Flag) -> Self {
        match flag {
            Flag::RevealMap => Self::RevealMap,
            Flag::CustomCivs => Self::CustomCivs,
            Flag::LockTeams => Self::LockTeams,
            Flag::LockSpeed => Self::LockSpeed,
            Flag::CheatCodes => Self::CheatCodes,
        }
    }
}

#[cfg(not(target_os = "unknown"))]
impl Flag {
    pub(super) fn option(self) -> LobbyOption {
        match self {
            Self::RevealMap => LobbyOption::RevealMap,
            Self::CustomCivs => LobbyOption::CustomCivs,
            Self::LockTeams => LobbyOption::LockTeams,
            Self::LockSpeed => LobbyOption::LockSpeed,
            Self::CheatCodes => LobbyOption::CheatCodes,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_control_has_its_own_number_in_the_order_of_the_controls() {
        let mut controls: Vec<Control> = Control::all().collect();
        controls.sort();
        assert_eq!(controls.len(), 20 + 6 * LobbySeat::COUNT);
        assert!(controls.is_sorted_by(|a, b| a.number() < b.number()), "{controls:?}");
        for control in controls {
            assert_eq!(Control::from_number(control.number()), Some(control));
        }
        assert_eq!([0, 9, 28, 46, 94, 174, 176, 291].map(Control::from_number), [None; 8]);
    }
}

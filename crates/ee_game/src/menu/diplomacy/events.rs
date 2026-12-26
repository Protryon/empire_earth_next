//! The diplomacy form's controls and events.
use crate::hud::resource::Resource;
use crate::menu::menu_event::screen_events;

screen_events! {
    /// The events of the diplomacy form.
    #[derive(serde::Serialize,serde::Deserialize)]
    pub enum DiplomacyEvent {
        /// The form's open event (`EECreateFormEvent`'s `kFormEventDSOpen`).
        Open = 0x1b01,
        /// The allied and custom chat check boxes' events (empty: OK reads the boxes).
        Allied = 0x1b02,
        CustomChat = 0x1b03,
        /// A tribute button's left click (raise) and right click (lower).
        TributeRaise = 0x1b04,
        TributeLower = 0x1b05,
        Accept = 0x1b06,
        Clear = 0x1b07,
        Cancel = 0x1b08,
    }
}

/// A control of the form.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Control {
    Title,
    /// The heading of a column.
    Heading(Cell),
    /// The local player's icon, name, civilization and amounts.
    Status,
    Name,
    Civilization,
    Amount(Resource),
    /// A cell of the row of another player, counted from 0.
    Row(u32, Cell),
    Ok,
    Clear,
    Cancel,
}

/// A cell of a row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cell {
    Status,
    CustomChat,
    Name,
    Civilization,
    Stance,
    Allied,
    Tribute(Resource),
}

impl Cell {
    const ALL: [Self; 11] = [
        Self::Status,
        Self::CustomChat,
        Self::Name,
        Self::Civilization,
        Self::Stance,
        Self::Allied,
        Self::Tribute(Resource::Food),
        Self::Tribute(Resource::Wood),
        Self::Tribute(Resource::Stone),
        Self::Tribute(Resource::Gold),
        Self::Tribute(Resource::Iron),
    ];

    /// Its place in [`Self::ALL`].
    fn index(self) -> u32 {
        match self {
            Self::Status => 0,
            Self::CustomChat => 1,
            Self::Name => 2,
            Self::Civilization => 3,
            Self::Stance => 4,
            Self::Allied => 5,
            Self::Tribute(resource) => 6 + resource.index() as u32,
        }
    }
}

/// The rows of the form.
pub const ROWS: u32 = 15;
const CELLS: u32 = Cell::ALL.len() as u32;
const FIRST_ROW: u32 = 19;
const AFTER_ROWS: u32 = FIRST_ROW + ROWS * CELLS;

impl Control {
    /// The number of its `dbuicontrols` row.
    pub(crate) fn number(self) -> u32 {
        match self {
            Self::Title => 0,
            Self::Heading(cell) => cell.index(),
            Self::Status => 11,
            Self::Name => 12,
            Self::Civilization => 13,
            Self::Amount(resource) => 14 + resource.index() as u32,
            Self::Row(row, cell) => FIRST_ROW + row * CELLS + cell.index(),
            Self::Ok => AFTER_ROWS,
            Self::Clear => AFTER_ROWS + 1,
            Self::Cancel => AFTER_ROWS + 2,
        }
    }

    /// The control of a row with that number.
    pub(crate) fn in_rows(number: u32) -> Option<Self> {
        let place = number.checked_sub(FIRST_ROW).filter(|_| number < AFTER_ROWS)?;
        Some(Self::Row(place / CELLS, Cell::ALL[(place % CELLS) as usize]))
    }
}

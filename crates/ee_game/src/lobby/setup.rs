//! Commands from the single-player random map screen. The UI can choose a
//! setting or player row, but cannot pair it with an unrelated event number.

/// One player in the single-player lobby, independent of the page on screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Seat(u8);

impl Seat {
    /// The world also reserves player zero for Gaia.
    pub const COUNT: usize = ee_data::ids::PlayerId::MAX_SLOTS - 1;

    pub fn new(index: usize) -> Option<Self> {
        (index < Self::COUNT).then_some(Self(index as u8))
    }

    pub fn all() -> impl Iterator<Item = Self> {
        (0..Self::COUNT as u8).map(Self)
    }

    pub fn raw(self) -> u8 {
        self.0
    }

    pub fn index(self) -> u32 {
        u32::from(self.0)
    }

    /// Its place in a list of the seats.
    pub fn place(self) -> usize {
        usize::from(self.0)
    }
}

/// A choice with a zero-based line, translated to its game value by the
/// lobby rules (e.g. citizen count, unit step and selectable variants).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    PlayerType(Seat),
    Team(Seat),
    Citizens(Seat),
    Engine(Seat),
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
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flag {
    RevealMap,
    CustomCivs,
    LockTeams,
    LockSpeed,
    CheatCodes,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Start,
    Cancel,
    CycleColor { seat: Seat, back: bool },
    Select { choice: Choice, line: u32 },
    Set { flag: Flag, checked: bool },
}

impl Command {
    pub fn plays_click_sound(self) -> bool {
        matches!(self, Self::Start | Self::Cancel | Self::CycleColor { .. })
    }
}

/// The final entry on the starting epoch menu is Random.
pub fn first_end_epoch(start: u32, count: u32) -> u32 {
    if start < count {
        start
    } else {
        0
    }
}

/// The original player colour control wraps in either direction.
pub fn next_colour(colour: u32, back: bool) -> u32 {
    match (colour, back) {
        (0..15, false) => colour + 1,
        (_, false) => 0,
        (0, true) => 15,
        (_, true) => colour - 1,
    }
}

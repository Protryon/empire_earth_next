/// Who plays a slot of the options. The numbers are those saved and sent by the game options.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PlayerKind {
    #[default]
    Computer = 0,
    Human = 1,
    Observer = 2,
    /// A slot anyone may take.
    Open = 3,
    Closed = 4,
    /// A number past the others, which a file or another machine may hold.
    Unknown = 5,
}

impl PlayerKind {
    pub fn from_number(number: u32) -> Self {
        match number {
            0 => Self::Computer,
            1 => Self::Human,
            2 => Self::Observer,
            3 => Self::Open,
            4 => Self::Closed,
            _ => Self::Unknown,
        }
    }

    /// Whether the slot is a person's (a human or an observer).
    pub fn is_person(self) -> bool {
        matches!(self, Self::Human | Self::Observer)
    }
}

/// Stock game-wide population limits for settings and network lobbies that run
/// before the world's rules are loaded. Keep in sync with dbworld rows 26 and 27.
pub const DEFAULT_UNIT_LIMIT: u32 = 2_000;
pub const MAX_UNIT_LIMIT: u32 = 10_000;

/// What plays a computer seat, as the lobby offers it and the game options keep it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub enum ComputerEngine {
    /// The manifest's AI marked "classic".
    #[default]
    Classic,
    /// One of those the manifest lets Random pick, chosen when the game starts.
    Random,
    /// The manifest's entry with this index.
    Listed(u32),
}

impl ComputerEngine {
    /// The engine that the options, a message or a control mean by `number`.
    pub const fn from_number(number: u32) -> Self {
        match number {
            0 => Self::Classic,
            1 => Self::Random,
            _ => Self::Listed(number - 2),
        }
    }

    pub const fn number(self) -> u32 {
        match self {
            Self::Classic => 0,
            Self::Random => 1,
            Self::Listed(entry) => entry + 2,
        }
    }

    /// `EECPEngineChoiceCount`: how many engines there are with a manifest of `entries`.
    pub const fn count(entries: usize) -> u32 {
        Self::Listed(entries as u32).number()
    }

    /// The engine of a number from outside; Classic for one that a list of `count` engines does not have.
    pub fn among(number: u32, count: u32) -> Self {
        if number < count {
            Self::from_number(number)
        } else {
            Self::Classic
        }
    }
}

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

//! The five resources of a player, as the HUD, the market and the diplomacy form name them.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Resource {
    Food = 2,
    Wood = 3,
    Stone = 4,
    Gold = 5,
    Iron = 6,
}

impl Resource {
    /// In the order of the HUD's labels and of a player's amounts.
    pub const ALL: [Self; 5] = [Self::Food, Self::Wood, Self::Stone, Self::Gold, Self::Iron];

    /// Its place in [`Self::ALL`].
    pub const fn index(self) -> usize {
        self as usize - Self::Food as usize
    }
}

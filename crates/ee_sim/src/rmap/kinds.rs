//! What the random map scripts name by number: what a map is like, the objects laid out on it, and whose land it is.

use crate::numbered::with_from_id;

/// What a map is like (the scripts' `MapCharacteristics`). The bits stay in the saved map and its checksum. A script
/// may set others than these: they are kept, and no rule reads them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MapCharacteristics(u32);

impl MapCharacteristics {
    pub const NONE: Self = Self(0);
    /// The players start on islands.
    pub const ISLANDS: Self = Self(1);
    pub const WATERLESS: Self = Self(2);
    pub const PLANETS: Self = Self(4);
    pub const EARTH: Self = Self(8);
    /// Its trees are carbon.
    pub const MARS: Self = Self(0x10);
    /// Land here is cut off from other land by water or space.
    pub const ISLANDS_OR_PLANETS: Self = Self(Self::ISLANDS.0 | Self::PLANETS.0);
    pub const EARTH_OR_MARS: Self = Self(Self::EARTH.0 | Self::MARS.0);

    /// Whether one of `others` is here.
    pub const fn has_any(self, others: Self) -> bool {
        self.0 & others.0 != 0
    }

    /// The number a script or a saved map holds.
    pub const fn from_bits(bits: u32) -> Self {
        Self(bits)
    }

    pub const fn bits(self) -> u32 {
        self.0
    }
}

with_from_id! {
/// What the generator lays out, by the scripts' names. The scripts' tables hold a row for each.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MapObject {
    Stone = 0,
    Gold = 1,
    Tree = 2,
    Berry = 3,
    Animal = 4,
    Fish = 5,
    Iron = 6,
}
}

impl MapObject {
    pub const ALL: [Self; 7] = [Self::Stone, Self::Gold, Self::Tree, Self::Berry, Self::Animal, Self::Fish, Self::Iron];
}

/// Whose land a start area is. A new area is the first team's until it is given out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LandTeam {
    /// The team with this index.
    Of(u32),
    InnerNeutral,
    OuterNeutral,
    Moon,
}

impl Default for LandTeam {
    fn default() -> Self {
        Self::Of(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The scripts, the saved maps and the generator's digests hold these numbers.
    #[test]
    fn the_scripts_numbers() {
        let c = [
            MapCharacteristics::ISLANDS,
            MapCharacteristics::WATERLESS,
            MapCharacteristics::PLANETS,
            MapCharacteristics::EARTH,
            MapCharacteristics::MARS,
        ];
        assert_eq!(c.map(MapCharacteristics::bits), [1, 2, 4, 8, 16]);
        assert_eq!(MapCharacteristics::from_bits(0x43).bits(), 0x43);
        assert!(MapCharacteristics::from_bits(0x48).has_any(MapCharacteristics::EARTH_OR_MARS));
        for (i, kind) in MapObject::ALL.into_iter().enumerate() {
            assert_eq!((kind as usize, MapObject::from_id(i as u32)), (i, Some(kind)));
        }
        assert_eq!([7, u32::MAX].map(MapObject::from_id), [None; 2]);
    }
}

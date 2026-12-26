//! What the computer players' map is made of: the areas, their tiles and the continents. Saves, captures and the
//! path masks hold the numbers; 0 there is "none yet", which is `None` here.

use crate::numbered::with_from_id;

with_from_id! {
/// What an area of the map is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AreaType {
    Continent = 1,
    ChokePoint = 2,
    Forest = 3,
    Town = 5,
    Hill = 7,
    /// An area the scenario's author drew.
    Rectangle = 8,
    Herd = 9,
    PathArea = 10,
}
}

with_from_id! {
/// What a tile is to a path, and with it the path area or sub-sector grown from it. A shore tile touches the other
/// element, a near-shore tile touches a shore tile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TileKind {
    Land = 1,
    Water = 2,
    Cliff = 3,
    Forest = 4,
    GaiaObstacle = 5,
    MapEdge = 6,
    Shallows = 7,
    ShallowsShore = 8,
    ShallowsNearShore = 9,
    Shore = 10,
    NearShore = 11,
    UnitObstacle = 12,
    Wall = 13,
    Gate = 14,
    Space = 15,
}
}

impl TileKind {
    /// Shallows and shores of any sort: where water and land meet.
    pub fn is_shallows_or_shore(self) -> bool {
        use TileKind::*;
        matches!(self, Shallows | ShallowsShore | ShallowsNearShore | Shore | NearShore)
    }
}

/// The place of a kind in a path mask; a tile of no kind has the first.
pub fn mask_index(kind: Option<TileKind>) -> usize {
    kind.map_or(0, |kind| kind as usize)
}

with_from_id! {
/// What a continent is made of. Its first tile decides, and only tiles of the same category join it. A continent
/// without a tile has no category yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContinentCategory {
    /// Any ground that is none of the others, the shallows included.
    Land = 1,
    /// Deep water.
    Water = 2,
    Cliff = 3,
    Space = 4,
    /// The rim of the map, whatever its ground.
    MapEdge = 5,
}
}

with_from_id! {
/// The three groups of trees, named for their sounds in dbambientsounds.csv.
/// The original class table puts cacti in the first group.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ForestKind {
    NewEngland = 1,
    Jungle = 2,
    Desert = 3,
}
}

impl ForestKind {
    pub(super) fn count_mut(self, trees: &mut [i32; 3]) -> &mut i32 {
        &mut trees[self as usize - 1]
    }
}

/// A kind as a save holds it: `Some(None)` for 0, `None` for a number of no kind.
pub(super) fn stored<T>(number: i32, from_id: impl FnOnce(u32) -> Option<T>) -> Option<Option<T>> {
    match number {
        0 => Some(None),
        n => from_id(n as u32).map(Some),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Saves and captures hold these numbers.
    #[test]
    fn a_number_is_its_kind_or_refused() {
        for n in -2..40 {
            let id = n as u32;
            assert_eq!(stored(n, AreaType::from_id), if n == 0 { Some(None) } else { AreaType::from_id(id).map(Some) });
            assert!(AreaType::from_id(id).is_none_or(|kind| kind as i32 == n));
            assert!(ForestKind::from_id(id).is_none_or(|kind| kind as i32 == n));
            assert!(TileKind::from_id(id).is_none_or(|kind| kind as i32 == n));
            assert!(ContinentCategory::from_id(id).is_none_or(|kind| kind as i32 == n));
        }
        assert_eq!((1..40).filter(|&n| TileKind::from_id(n).is_some()).count(), 15);
        assert_eq!((1..40).filter(|&n| ContinentCategory::from_id(n).is_some()).count(), 5);
        assert_eq!((4..=10).filter(|&n| AreaType::from_id(n).is_none()).collect::<Vec<_>>(), [4, 6]);
        assert_eq!(stored(16, TileKind::from_id), None);
        assert_eq!(stored(-1, ContinentCategory::from_id), None);
    }
}

/// What a path search or a fill of the map is for (`EEAIMachineType`). Saves, captures and requests hold the number,
/// and one without a name here stays valid: such a search takes the plain rules of the land.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MachineType(i32);

impl MachineType {
    /// A search without a walker.
    pub const NO_WALKER: Self = Self(0);
    pub const LAND: Self = Self(1);
    pub const WATER: Self = Self(2);
    /// A search inside a window.
    pub const BOUNDED: Self = Self(4);
    pub const CONTINENT: Self = Self(6);
    pub const CHAIN: Self = Self(7);
    pub const CHOKE_POINT: Self = Self(9);
    pub const HILL: Self = Self(10);
    /// The way to a target through whatever may be attacked.
    pub const ATTACK: Self = Self(0xb);
    pub const PATH_AREA: Self = Self(0xe);
    pub const PATH_SECTOR: Self = Self(0xf);
    pub const SPACE: Self = Self(0x10);

    /// The type of this number.
    pub const fn new(number: i32) -> Self {
        Self(number)
    }

    /// Its number as saves and captures hold it.
    pub const fn raw(self) -> i32 {
        self.0
    }
}

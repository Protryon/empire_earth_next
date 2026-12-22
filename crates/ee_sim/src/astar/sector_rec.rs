//! The path sectors' and sub sectors' records (`EEAIPathSector`, `EEAIPathSubSector`): every member but the sub
//! sector's tile set, the C++ classes' private bases. A sector holds its sub sectors by id (`std::map<unsigned
//! short, EEAIPathSubSector*>`: an insert of a present id keeps the old one), the continents touching it
//! (`AddNeighbor`: `std::find`, then `push_back`) and its sorted path area ids (`AddPathAreaID`: `binary_search`,
//! `push_back`, `std::sort`; `RemovePathAreaID`: `lower_bound`, erase when equal). A sub sector holds its links
//! (`std::multimap<unsigned short, pair<sub, sub>>`: by id, an insert after the equal ones) and its neighbours. The
//! objects are handles; the continents' neighbours are `continent`'s.
//!
//! RUST_PLAN 2.1: the containers' orders exactly the C++'s.

use crate::astar::area_geom::EeHullRect;
use crate::astar::hull::EeHullPoint;
use crate::ids::AreaHandle;

/// One sub sector of a sector (`mSubSectors`' entry).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeAStarSectorSub {
    pub id: u16,
    /// the `EEAIPathSubSector*`; a damaged save can file none
    pub sub: Option<AreaHandle>,
}

/// One link of a sub sector (`mLinks`' entry: the other's id, then the two corner sub sectors).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeAStarSubSectorLink {
    pub id: u16,
    pub first: Option<AreaHandle>,
    pub second: Option<AreaHandle>,
}

/// A sector's lists (opaque to C++).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EeAStarSectorLists {
    pub sub_sectors: Vec<EeAStarSectorSub>,
    pub neighbors: Vec<Option<AreaHandle>>,
    pub path_area_ids: Vec<u16>,
}

/// A sub sector's lists (opaque to C++).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EeAStarSubSectorLists {
    pub links: Vec<EeAStarSubSectorLink>,
    pub neighbors: Vec<Option<AreaHandle>>,
}

/// `EEAIPathSector`'s members.
#[derive(Debug)]
pub struct EeAStarSectorRecord {
    /// the lists (`ee_astar_sector_*`)
    pub lists: EeAStarSectorLists,
    /// `mBounds` (`U2DRectangle<long>`'s layout)
    pub bounds: EeHullRect,
    /// `mCenter` (`U2DPoint<long>`'s layout)
    pub center: EeHullPoint,
    /// `mID`: its index in the manager's sectors
    pub id: u16,
}

/// `EEAIPathSubSector`'s members but the tiles.
#[derive(Debug)]
pub struct EeAStarSubSectorRecord {
    /// the lists (`ee_astar_sub_sector_*`)
    pub lists: EeAStarSubSectorLists,
    /// `mLocation`: the tiles' center
    pub location: EeHullPoint,
    /// `mSector`: the `EEAIPathSector*`
    pub sector: Option<AreaHandle>,
    /// `mNumTiles`
    pub num_tiles: i32,
    /// `mContinentID`, `mPathAreaID`, `mID`
    pub continent_id: u16,
    pub path_area_id: u16,
    pub id: u16,
    /// `mKind`: the tile kind
    pub kind: i32,
    /// `mPlayerID`
    pub player_id: i32,
    /// `mIsStale`: its path area is being repaired
    pub is_stale: bool,
}

impl EeAStarSectorRecord {
    pub fn lists(&self) -> Option<&EeAStarSectorLists> {
        Some(&self.lists)
    }

    pub fn lists_mut(&mut self) -> Option<&mut EeAStarSectorLists> {
        Some(&mut self.lists)
    }
}

impl EeAStarSubSectorRecord {
    pub fn lists(&self) -> Option<&EeAStarSubSectorLists> {
        Some(&self.lists)
    }

    pub fn lists_mut(&mut self) -> Option<&mut EeAStarSubSectorLists> {
        Some(&mut self.lists)
    }
}

impl EeAStarSectorLists {
    /// `mSubSectors.insert((id, sub))`.
    pub fn insert_sub(&mut self, id: u16, sub: Option<AreaHandle>) {
        if let Err(at) = crate::order::search_by(&self.sub_sectors, |s| s.id.cmp(&id)) {
            self.sub_sectors.insert(at, EeAStarSectorSub { id, sub });
        }
    }

    /// `AddNeighbor`: unless listed.
    pub fn add_neighbor(&mut self, continent: AreaHandle) {
        if !self.neighbors.contains(&Some(continent)) {
            self.neighbors.push(Some(continent));
        }
    }

    /// `AddPathAreaID`.
    pub fn add_path_area_id(&mut self, id: u16) {
        if crate::order::search(&self.path_area_ids, &id).is_err() {
            self.path_area_ids.push(id);
            self.path_area_ids.sort();
        }
    }

    /// `RemovePathAreaID`.
    pub fn remove_path_area_id(&mut self, id: u16) {
        let at = self.path_area_ids.partition_point(|&v| v < id);
        if at < self.path_area_ids.len() && self.path_area_ids[at] == id {
            self.path_area_ids.remove(at);
        }
    }
}

impl EeAStarSubSectorLists {
    /// The links listed under `id` (`lower_bound`..`upper_bound`).
    pub fn links_of(&self, id: u16) -> &[EeAStarSubSectorLink] {
        let lo = self.links.partition_point(|l| l.id < id);
        let hi = self.links.partition_point(|l| l.id <= id);
        &self.links[lo..hi]
    }

    /// `mLinks.insert((id, (first, second)))`: after the links under `id`.
    pub fn insert_link(&mut self, link: EeAStarSubSectorLink) {
        let at = self.links.partition_point(|l| l.id <= link.id);
        self.links.insert(at, link);
    }

    /// `RemoveLinks`: the links under `id` erased.
    pub fn remove_links(&mut self, id: u16) {
        self.links.retain(|l| l.id != id);
    }

    /// `RemoveNeighbor`: every link to `other` (its id) or through it, then `other` from the neighbours (the first);
    /// whether it was a neighbour.
    pub fn remove_neighbor(&mut self, other: AreaHandle, other_id: u16) -> bool {
        let other = Some(other);
        self.links.retain(|l| !(l.id == other_id || l.first == other || l.second == other));
        match self.neighbors.iter().position(|&n| n == other) {
            Some(at) => {
                self.neighbors.remove(at);
                true
            }
            None => false,
        }
    }
}

impl EeAStarSectorRecord {
    pub fn new() -> Self {
        Self {
            lists: EeAStarSectorLists::default(),
            bounds: EeHullRect::default(),
            center: EeHullPoint::default(),
            id: 0,
        }
    }

    pub fn free(&mut self) {
        self.lists = EeAStarSectorLists::default();
    }

    pub fn insert_sub(&mut self, id: u16, sub: Option<AreaHandle>) {
        self.lists.insert_sub(id, sub);
    }

    pub fn add_neighbor(&mut self, continent: AreaHandle, unique: bool) {
        if unique {
            self.lists.add_neighbor(continent);
        } else {
            self.lists.neighbors.push(Some(continent));
        }
    }

    pub fn add_path_area_id(&mut self, id: u16) {
        self.lists.add_path_area_id(id);
    }
}

impl Default for EeAStarSectorRecord {
    fn default() -> Self {
        Self::new()
    }
}

impl EeAStarSubSectorRecord {
    pub fn new() -> Self {
        Self {
            lists: EeAStarSubSectorLists::default(),
            location: EeHullPoint::default(),
            sector: None,
            num_tiles: 0,
            continent_id: 0,
            path_area_id: 0,
            id: 0,
            kind: 0,
            player_id: 0,
            is_stale: false,
        }
    }

    pub fn free(&mut self) {
        self.lists = EeAStarSubSectorLists::default();
    }

    pub fn neighbors(&self) -> &[Option<AreaHandle>] {
        &self.lists.neighbors
    }
}

impl Default for EeAStarSubSectorRecord {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(handle: usize) -> Option<AreaHandle> {
        AreaHandle::from_raw(handle)
    }

    #[test]
    fn sector_lists_keep_the_containers_orders() {
        let mut s = EeAStarSectorLists::default();
        s.insert_sub(5, area(0x50));
        s.insert_sub(2, area(0x20));
        s.insert_sub(5, area(0x55));
        assert_eq!(
            s.sub_sectors,
            vec![EeAStarSectorSub { id: 2, sub: area(0x20) }, EeAStarSectorSub { id: 5, sub: area(0x50) }]
        );
        for continent in [7, 3, 7] {
            s.add_neighbor(AreaHandle::fixture(continent));
        }
        assert_eq!(s.neighbors, vec![area(7), area(3)]);
        for id in [4, 1, 4, 9] {
            s.add_path_area_id(id);
        }
        s.remove_path_area_id(4);
        s.remove_path_area_id(5);
        assert_eq!(s.path_area_ids, vec![1, 9]);
    }

    #[test]
    fn sub_sector_links_are_a_multimap() {
        let mut l = EeAStarSubSectorLists::default();
        l.insert_link(EeAStarSubSectorLink { id: 3, first: area(1), second: None });
        l.insert_link(EeAStarSubSectorLink { id: 1, first: area(2), second: None });
        l.insert_link(EeAStarSubSectorLink { id: 3, first: area(4), second: area(5) });
        assert_eq!(
            l.links.iter().map(|k| (k.id, k.first)).collect::<Vec<_>>(),
            vec![(1, area(2)), (3, area(1)), (3, area(4))]
        );
        assert_eq!(l.links_of(3).len(), 2);
        assert_eq!(l.links_of(2).len(), 0);
        l.neighbors = vec![area(9), area(8), area(9)];
        assert!(l.remove_neighbor(AreaHandle::fixture(9), 1));
        assert_eq!(l.neighbors, vec![area(8), area(9)]);
        assert_eq!(l.links.iter().map(|k| (k.id, k.first)).collect::<Vec<_>>(), vec![(3, area(1)), (3, area(4))]);
        assert!(!l.remove_neighbor(AreaHandle::fixture(5), 7)); // not a neighbour; the links through it go
        assert_eq!(l.links, vec![EeAStarSubSectorLink { id: 3, first: area(1), second: None }]);
        l.remove_links(3);
        assert!(l.links.is_empty());
        assert!(!l.remove_neighbor(AreaHandle::fixture(1), 0));
    }
}

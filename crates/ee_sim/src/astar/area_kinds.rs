//! The other area kinds' records: `EEAIPathArea`, `EEAIChokePoint`, `EEAIForest`, `EEAIHill` and `EEAIRectangleArea`'s
//! own members (the area's are `area`'s). The lists: a path area's sorted sector ids (`AddSectorID`: `binary_search`,
//! then `push_back` and `std::sort`), a choke point's area serials (`AddAreaSerials` appends). The forest's resource
//! kind (`UpdateResourceKind`) and its counts' upkeep when a tile goes (`RemoveTile`) are here.

use crate::astar::area_geom::EeHullRect;
use crate::astar::kinds::{ForestKind, TileKind};

/// A list of ids.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EeAStarIdList(pub Vec<u16>);

/// A list of area serials.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EeAStarSerialList(pub Vec<u32>);

/// `EEAIPathArea`'s members.
#[derive(Debug)]
pub struct EeAStarPathAreaRecord {
    /// `mSectorIDs`: the path sectors it is in (sorted, unique)
    pub sector_ids: Vec<u16>,
    /// `mContinentID`
    pub continent_id: u16,
    /// `id`: the index in the manager's path areas
    pub id: u16,
    /// `kind`: the tile kind (`EEAIGetTileKind`)
    pub kind: Option<TileKind>,
    /// `unit_id`: the wall or gate of an obstacle area, -1
    pub unit_id: i32,
    /// the region ids by kind
    pub surface_region: u16,
    pub water_body: u16,
    pub land_mass: u16,
    pub space_region: u16,
}

/// `EEAIChokePoint`'s members.
#[derive(Debug)]
pub struct EeAStarChokeRecord {
    /// `mAreaSerials`: the areas it joins
    pub area_serials: Vec<u32>,
    /// `index`: its index in the manager's choke points
    pub index: i32,
    /// `mContinentID`
    pub continent_id: u16,
}

/// `EEAIForest`'s members.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeAStarForestRecord {
    /// `mResourceKind`: the highest kind (1..3) with trees
    pub resource_kind: i32,
    /// the trees by kind 1, 2, 3
    pub resources: [i32; 3],
    /// `mL78` (only zeroed)
    pub l78: i32,
    /// `mNextRenewal`: the game time of the next regrowth
    pub next_renewal: u32,
    /// `mContinentID`, `id`
    pub continent_id: u16,
    pub id: u16,
}

/// `EEAIHill`'s members.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeAStarHillRecord {
    pub continent_id: u16,
    pub id: u16,
}

/// `EEAIRectangleArea`'s members.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeAStarRectRecord {
    /// `rect`: the scenario area's tiles
    pub rect: EeHullRect,
    /// `mScenarioAreaID`
    pub scenario_area_id: i32,
    /// the tiles by continent category (`UpdateContinents`)
    pub num_land_tiles: i32,
    pub num_water_tiles: i32,
    pub num_space_tiles: i32,
    /// `mContinentID`: the continent with most of its tiles
    pub continent_id: u16,
    /// `id`
    pub id: u16,
}

impl EeAStarPathAreaRecord {
    pub fn sector_ids(&self) -> &[u16] {
        &self.sector_ids
    }

    /// `AddSectorID`: unless present (`binary_search`), `push_back` + `std::sort`.
    pub fn add_sector_id(&mut self, id: u16) {
        if crate::order::search(&self.sector_ids, &id).is_err() {
            self.sector_ids.push(id);
            self.sector_ids.sort();
        }
    }
}

impl EeAStarChokeRecord {
    pub fn area_serials_mut(&mut self) -> Option<&mut Vec<u32>> {
        Some(&mut self.area_serials)
    }
}

impl EeAStarForestRecord {
    /// The last group with a positive count wins, even if another has more trees.
    /// An empty forest retains the number from the record.
    pub fn update_resource_kind(&mut self) {
        if let Some(index) = self.resources.iter().rposition(|&count| count > 0) {
            self.resource_kind = index as i32 + 1;
        }
    }

    pub fn remove_resource(&mut self, kind: Option<ForestKind>) {
        if let Some(kind) = kind {
            let count = kind.count_mut(&mut self.resources);
            *count = count.wrapping_sub(1);
        }
    }

    /// Zero lets the next visible forest choose the sound. Any unknown nonzero
    /// number selects the first sound and stays intact in saves and captures.
    pub(super) fn sound_kind(&self) -> Option<ForestKind> {
        (self.resource_kind != 0)
            .then(|| ForestKind::from_id(self.resource_kind as u32).unwrap_or(ForestKind::NewEngland))
    }
}

impl EeAStarPathAreaRecord {
    pub fn new() -> Self {
        Self {
            sector_ids: Vec::new(),
            continent_id: 0,
            id: 0,
            kind: None,
            unit_id: -1,
            surface_region: 0,
            water_body: 0,
            land_mass: 0,
            space_region: 0,
        }
    }

    pub fn free(&mut self) {
        self.sector_ids.clear();
    }

    pub fn set_sector_ids(&mut self, ids: &[u16]) {
        self.sector_ids.clear();
        self.sector_ids.extend_from_slice(ids);
    }
}

impl Default for EeAStarPathAreaRecord {
    fn default() -> Self {
        Self::new()
    }
}

impl EeAStarChokeRecord {
    pub fn new() -> Self {
        Self { area_serials: Vec::new(), index: 0, continent_id: 0 }
    }

    pub fn free(&mut self) {
        self.area_serials.clear();
    }

    pub fn area_serials(&self) -> &[u32] {
        &self.area_serials
    }

    pub fn add_area_serials(&mut self, serials: &[u32], clear: bool) {
        if clear {
            self.area_serials.clear();
        }
        self.area_serials.extend_from_slice(serials);
    }
}

impl Default for EeAStarChokeRecord {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn path_area_sector_ids_sorted_unique() {
        let mut r = EeAStarPathAreaRecord::new();
        assert_eq!(r.unit_id, -1);
        for id in [5, 2, 5, 9, 2] {
            r.add_sector_id(id);
        }
        assert_eq!(r.sector_ids(), &[2, 5, 9]);
        r.set_sector_ids(&[7, 1]);
        assert_eq!(r.sector_ids(), &[7, 1]);
        r.free();
    }

    #[test]
    fn choke_serials_append() {
        let mut r = EeAStarChokeRecord::new();
        r.add_area_serials(&[4_u32, 3], false);
        r.add_area_serials(&[4_u32], false);
        assert_eq!(r.area_serials(), &[4, 3, 4]);
        r.add_area_serials(&[], true);
        assert!(r.area_serials().is_empty());
        r.free();
    }

    #[test]
    fn forest_sound_uses_the_saved_number_until_the_next_count() {
        let mut f = EeAStarForestRecord::default();
        assert_eq!(f.sound_kind(), None);
        for word in [-1, 4, 258] {
            f.resource_kind = word;
            f.update_resource_kind();
            assert_eq!(f.sound_kind(), Some(ForestKind::NewEngland));
            assert_eq!(f.resource_kind, word);
        }
        f.resources = [5, 1, i32::MIN];
        f.update_resource_kind();
        assert_eq!(f.sound_kind(), Some(ForestKind::Jungle));
        f.remove_resource(Some(ForestKind::Desert));
        assert_eq!(f.resources, [5, 1, i32::MAX]);
        assert_eq!(f.sound_kind(), Some(ForestKind::Jungle));
        f.update_resource_kind();
        assert_eq!(f.sound_kind(), Some(ForestKind::Desert));
    }

    #[test]
    fn forest_resource_kind() {
        let mut f = EeAStarForestRecord { resources: [2, 0, 1], ..Default::default() };
        f.update_resource_kind();
        assert_eq!(f.resource_kind, 3);
        f.remove_resource(ForestKind::from_id(3));
        f.remove_resource(ForestKind::from_id(7));
        assert_eq!(f.resources, [2, 0, 0]);
        f.update_resource_kind();
        assert_eq!(f.resource_kind, 1);
        let mut g = EeAStarForestRecord { resource_kind: 2, ..Default::default() };
        g.update_resource_kind();
        assert_eq!(g.resource_kind, 2);
    }
}

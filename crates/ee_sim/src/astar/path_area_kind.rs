//! The continent manager's region fills' start tests (`EEAIContinentManager::CreatePathAreaKind`, 0x4204ea, and
//! `CreateContinents`' corner test, 0x41f8ae), line by line: which map tile starts a water body, land mass, space
//! region or surface region fill (by its terrain, its place against the map's diagonal edges, its path area's kind
//! and region ids and, for an obstacle area, a live dock or space dock on it), and whether a fill checks corners.
//!
//! Part of the deterministic game (RUST_PLAN 2.1): wrapping `long` arithmetic as `i32`, the C++'s tests in order.

use crate::astar::cm_query::PathRegion;
use crate::astar::kinds::TileKind;
use crate::astar::tile_kind::EeTileUnit;
use crate::game_ids::TerrainType;

/// The map's diagonal edge lines (`EEMap::mL195608`, `l195610`, `l19560c`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeMapEdges {
    pub sum_low: i32,
    pub half: i32,
    pub sum_high: i32,
}

impl EeMapEdges {
    /// Whether `(x, y)` lies on none of the four diagonal edge lines.
    pub fn off_edges(&self, x: i32, y: i32) -> bool {
        x.wrapping_add(y) != self.sum_low
            && y.wrapping_sub(x) != self.half
            && x.wrapping_add(y) != self.sum_high
            && x.wrapping_sub(y) != self.half
    }
}

/// A fill's `mCheckCorners` at a start tile: not of terrain `no_corners` (`TerrainType::CLIFF` in `CreateContinents`;
/// the literal 3 in `CreatePathAreaKind`, kept) and off the diagonal edges.
pub fn check_corners(terrain: TerrainType, no_corners: TerrainType, x: i32, y: i32, edges: &EeMapEdges) -> bool {
    terrain != no_corners && edges.off_edges(x, y)
}

/// The tile's path area as the start test reads it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EePathAreaIDs {
    /// the area exists
    pub present: bool,
    pub kind: Option<TileKind>,
    pub land_mass: u16,
    pub water_body: u16,
    pub space_region: u16,
    pub surface_region: u16,
}

/// One tile of `CreatePathAreaKind`'s loop: whether a fill of `kind` starts there.
#[allow(clippy::too_many_arguments)]
pub fn starts_fill(
    kind: PathRegion,
    terrain: TerrainType,
    x: i32,
    y: i32,
    edges: &EeMapEdges,
    area: &EePathAreaIDs,
    units: &[EeTileUnit],
) -> bool {
    let starts = match kind {
        PathRegion::WaterBody => terrain == TerrainType::DEEP_WATER || terrain == TerrainType::SHALLOW_WATER,
        PathRegion::LandMass => terrain != TerrainType::DEEP_WATER && terrain != TerrainType::SPACE,
        PathRegion::Space => terrain == TerrainType::SPACE,
        PathRegion::Surface => terrain != TerrainType::SPACE && edges.off_edges(x, y),
    };
    if !starts || !area.present {
        return false;
    }
    let live = |u: &&EeTileUnit| u.alive && !u.foundation;
    match kind {
        PathRegion::WaterBody => {
            area.water_body == 0
                && match area.kind {
                    Some(TileKind::Water) => true,
                    Some(TileKind::UnitObstacle) => units.iter().filter(live).any(|u| u.dock),
                    kind => kind.is_some_and(TileKind::is_shallows_or_shore),
                }
        }
        PathRegion::LandMass => area.kind != Some(TileKind::Forest) && area.land_mass == 0,
        PathRegion::Space => {
            if area.kind == Some(TileKind::Forest) || area.space_region != 0 {
                false
            } else if area.kind == Some(TileKind::UnitObstacle) {
                units.iter().filter(live).any(|u| u.space_dock)
            } else {
                area.kind == Some(TileKind::Space)
            }
        }
        PathRegion::Surface => area.surface_region == 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EDGES: EeMapEdges = EeMapEdges { sum_low: 10, half: 10, sum_high: 30 };

    fn area(kind: Option<TileKind>) -> EePathAreaIDs {
        EePathAreaIDs { present: true, kind, ..Default::default() }
    }

    fn run(kind: PathRegion, terrain: TerrainType, area: &EePathAreaIDs, units: &[EeTileUnit]) -> bool {
        starts_fill(kind, terrain, 8, 9, &EDGES, area, units)
    }

    #[test]
    fn edges_and_corners() {
        assert!(EDGES.off_edges(8, 9));
        assert!(!EDGES.off_edges(4, 6));
        assert!(!EDGES.off_edges(15, 15));
        assert!(!EDGES.off_edges(2, 12));
        assert!(!EDGES.off_edges(12, 2));
        assert!(check_corners(TerrainType::LAND, TerrainType::CLIFF, 8, 9, &EDGES));
        assert!(!check_corners(TerrainType::CLIFF, TerrainType::CLIFF, 8, 9, &EDGES));
        assert!(!check_corners(TerrainType::LAND, TerrainType::CLIFF, 12, 2, &EDGES));
        // the wrapping sums never trap
        assert!(!EeMapEdges { sum_low: i32::MIN, half: 0, sum_high: 0 }.off_edges(i32::MAX, 1));
    }

    #[test]
    fn water_bodies() {
        assert!(run(PathRegion::WaterBody, TerrainType::DEEP_WATER, &area(Some(TileKind::Water)), &[]));
        assert!(run(PathRegion::WaterBody, TerrainType::SHALLOW_WATER, &area(Some(TileKind::Shore)), &[]));
        assert!(run(PathRegion::WaterBody, TerrainType::SHALLOW_WATER, &area(Some(TileKind::NearShore)), &[]));
        assert!(!run(PathRegion::WaterBody, TerrainType::LAND, &area(Some(TileKind::Water)), &[]));
        assert!(!run(PathRegion::WaterBody, TerrainType::DEEP_WATER, &area(Some(TileKind::Forest)), &[]));
        assert!(!run(PathRegion::WaterBody, TerrainType::DEEP_WATER, &area(Some(TileKind::Cliff)), &[]));
        assert!(!run(PathRegion::WaterBody, TerrainType::DEEP_WATER, &area(Some(TileKind::Wall)), &[]));
        assert!(!run(
            PathRegion::WaterBody,
            TerrainType::DEEP_WATER,
            &EePathAreaIDs { water_body: 3, ..area(Some(TileKind::Water)) },
            &[]
        ));
        assert!(!run(
            PathRegion::WaterBody,
            TerrainType::DEEP_WATER,
            &EePathAreaIDs { present: false, ..area(Some(TileKind::Water)) },
            &[]
        ));
        let dock = EeTileUnit { dock: true, alive: true, ..Default::default() };
        assert!(run(PathRegion::WaterBody, TerrainType::SHALLOW_WATER, &area(Some(TileKind::UnitObstacle)), &[dock]));
        assert!(!run(
            PathRegion::WaterBody,
            TerrainType::SHALLOW_WATER,
            &area(Some(TileKind::UnitObstacle)),
            &[EeTileUnit { foundation: true, ..dock }]
        ));
        assert!(!run(
            PathRegion::WaterBody,
            TerrainType::SHALLOW_WATER,
            &area(Some(TileKind::UnitObstacle)),
            &[EeTileUnit { alive: false, ..dock }]
        ));
    }

    #[test]
    fn land_space_and_surface() {
        assert!(run(PathRegion::LandMass, TerrainType::LAND, &area(Some(TileKind::Land)), &[]));
        assert!(run(PathRegion::LandMass, TerrainType::SHALLOW_WATER, &area(Some(TileKind::Cliff)), &[]));
        assert!(!run(PathRegion::LandMass, TerrainType::DEEP_WATER, &area(Some(TileKind::Land)), &[]));
        assert!(!run(PathRegion::LandMass, TerrainType::SPACE, &area(Some(TileKind::Land)), &[]));
        assert!(!run(PathRegion::LandMass, TerrainType::LAND, &area(Some(TileKind::Forest)), &[]));
        assert!(!run(
            PathRegion::LandMass,
            TerrainType::LAND,
            &EePathAreaIDs { land_mass: 1, ..area(Some(TileKind::Land)) },
            &[]
        ));
        assert!(run(PathRegion::Space, TerrainType::SPACE, &area(Some(TileKind::Space)), &[]));
        assert!(!run(PathRegion::Space, TerrainType::SPACE, &area(Some(TileKind::Shore)), &[]));
        assert!(!run(PathRegion::Space, TerrainType::LAND, &area(Some(TileKind::Space)), &[]));
        let station = EeTileUnit { space_dock: true, alive: true, ..Default::default() };
        assert!(run(
            PathRegion::Space,
            TerrainType::SPACE,
            &area(Some(TileKind::UnitObstacle)),
            &[EeTileUnit::default(), station]
        ));
        assert!(run(PathRegion::Surface, TerrainType::LAND, &area(Some(TileKind::Forest)), &[]));
        assert!(!run(PathRegion::Surface, TerrainType::SPACE, &area(Some(TileKind::Land)), &[]));
        assert!(!run(
            PathRegion::Surface,
            TerrainType::LAND,
            &EePathAreaIDs { surface_region: 2, ..area(Some(TileKind::Land)) },
            &[]
        ));
        assert!(!starts_fill(PathRegion::Surface, TerrainType::LAND, 4, 6, &EDGES, &area(Some(TileKind::Land)), &[]));
    }
}

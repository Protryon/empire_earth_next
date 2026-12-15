//! `EEAIContinent`'s shore members whole (was EEAIContinent.cpp): `GetShoreNextTo` (the shore tiles next to an
//! area, each asked through the manager's `IsNextToArea` with its CNTQ record) and `GetShoreInRegions` (the walk of
//! area_geom.rs over the manager's queries, with its TEST ONLY AREA 6 record).

use crate::app::capture_record::Geometry;
use crate::astar::area_geom::{self, ShoreHost};
use crate::astar::area_ops::{points, GeometryCapture};
use crate::astar::cm::EeAStarCmRecord;
use crate::astar::cm_queries;
use crate::astar::hull::EeHullPoint;
use crate::astar::objects;

const CATEGORY_LAND: u8 = 1;
const PATH_WATER_BODY: i32 = 1;
const PATH_SPACE_REGION: i32 = 3;

fn record() -> &'static EeAStarCmRecord {
    crate::astar::world_view::cm().expect("the continent manager")
}

fn shore(world: &crate::World, h: u64) -> Vec<EeHullPoint> {
    let Some(objects::AreaPayload::Continent(c)) = world.areas().payload(h) else {
        return Vec::new();
    };
    c.rec.lists().map_or(Vec::new(), |l| l.shore().to_vec())
}

/// The manager's queries the walk asks (the C++'s `EeShoreCallbacks` over `gContinentManager`).
struct Manager<'w> {
    world: &'w crate::World,
    record: &'w EeAStarCmRecord,
}

impl ShoreHost for Manager<'_> {
    fn path_area_region(&mut self, tile: EeHullPoint, space: bool) -> Option<u16> {
        let pt = crate::astar::continent_grid::EePoint { x: tile.x, y: tile.y };
        let a = self.record.area_at_in(self.world, crate::astar::cm_queries::CmArea::PathArea, pt);
        objects::inspect_path_area_in(self.world, a, |p| if space { p.space_region } else { p.water_body })
    }
    fn is_land(&mut self, tile: EeHullPoint) -> bool {
        let pt = crate::astar::continent_grid::EePoint { x: tile.x, y: tile.y };
        let c = self.record.continent_at_in(self.world, pt);
        objects::inspect_continent_in(self.world, c, |r| r.category == CATEGORY_LAND).unwrap_or(false)
    }
    fn region(&mut self, tile: EeHullPoint, space: bool) -> u16 {
        let pt = crate::astar::continent_grid::EePoint { x: tile.x, y: tile.y };
        self.record.region_id_in(self.world, pt, if space { PATH_SPACE_REGION } else { PATH_WATER_BODY })
    }
    fn map_size(&self) -> (u32, u32) {
        (self.record.width, self.record.height)
    }
}

/// `GetShoreNextTo(id, out)`: the shore tiles (from the last) next to area `id` (every one for 0).
pub fn ee_astar_continent_shore_next_to(h: u64, id: u16) -> Vec<(i32, i32)> {
    let mut out = Vec::new();
    let own = super::world_view::read_world(|w| shore(w, h));
    for t in own.iter().rev() {
        if id == 0 || cm_queries::is_next_to_area(record(), t.x, t.y, id) {
            out.push((t.x, t.y));
        }
    }
    out
}

/// `GetShoreInRegions(ids, out, kind)`: each shore tile found in `world`.
pub(crate) fn continent_shore_in_regions_in(
    world: &crate::World,
    h: u64,
    ids: &[u16],
    space: bool,
    region_type: i32,
) -> Vec<(i32, i32)> {
    let own = shore(world, h);
    let r = super::world_view::RegisteredManager::in_world(world).record().expect("the continent manager");
    let mut tiles = Vec::new();
    let mut manager = Manager { world, record: r };
    area_geom::shore_in_regions(&own, ids, space, &mut manager, &mut tiles);
    if let Some(mut record) = GeometryCapture::TopLevel.begin(&world.shared.recording, Geometry::ShoreInRegions) {
        points(&mut record, &own, false);
        record.i32(ids.len() as i32);
        for &i in ids {
            record.i32(i32::from(i));
        }
        record.i32(region_type);
        points(&mut record, &tiles, false);
        record.commit();
    }
    tiles.into_iter().map(|t| (t.x, t.y)).collect()
}

/// `GetShoreInRegions(ids, out, kind)`: each shore tile found.
pub fn ee_astar_continent_shore_in_regions(h: u64, ids: &[u16], kind: i32) -> Vec<(i32, i32)> {
    super::world_view::read_world(|w| continent_shore_in_regions_in(w, h, ids, kind == PATH_SPACE_REGION, kind))
}

//! The continent manager's inline lookups the C++ header wrote out (ee/EEAIContinentManager.h: the tile and unit
//! overloads of GetContinentID, GetContinentAt, GetPathSector, GetPathSubSectorID, GetPathSubSectorAt, the area
//! lookups by a unit, CanGetToUnit) and the list fillers of its members that hand back vectors (the adjacent ids,
//! the choke points, the tiles next to an area): each member is now one call of these. A unit is its handle, read
//! through the world's views (its tile); none of these writes a capture record of its own (the CNTQ records are
//! the queries' they call, in the order the C++ called them).

#![allow(clippy::unnecessary_cast)] // c_long is i32 on Windows, i64 on LP64

use crate::astar::cm::{EeAStarCmRecord, EeAStarCmTable};
use crate::astar::cm_queries::{self, CmArea};
use crate::astar::cm_query::PathRegion;
use crate::astar::continent_grid::TilePoint;

/// Area effects and calamities use the non-space path region.
pub fn non_space_region(world: &crate::World, x: i32, y: i32) -> i32 {
    world
        .continent_record
        .as_deref()
        .map_or(0, |cm| i32::from(cm.region_id_in(world, TilePoint { x, y }, PathRegion::Surface)))
}

pub fn unit_non_space_region(world: &crate::World, unit: u64) -> i32 {
    let (_, x, y) = cm_queries::unit_facts_in(world, unit);
    non_space_region(world, x, y)
}

impl EeAStarCmRecord {
    /// The continent of id `id` (`GetContinentAt`'s second half): 0 for id 0 or past the table.
    pub fn continent_of_id(&self, id: u16) -> u64 {
        if id == 0 {
            0
        } else {
            self.table_at(EeAStarCmTable::Continents, id as usize)
        }
    }

    /// The path sector at tile (x, y) (`GetPathSector(tile)`): 0 off the map.
    pub fn sector_at(&self, x: i32, y: i32) -> u64 {
        self.sector_index(x, y).map_or(0, |i| self.table_at(EeAStarCmTable::PathSectors, i))
    }

    /// The sub sector of id `id` (`GetPathSubSectorAt`'s second half): 0 for id 0.
    pub fn sub_sector_of_id(&self, id: u16) -> u64 {
        if id == 0 {
            0
        } else {
            self.table_at(EeAStarCmTable::PathSubSectors, id as usize)
        }
    }

    /// Region at the unit's tile with its CNTQ record.
    pub fn unit_region_id_in(&self, world: &crate::World, unit: u64, kind: PathRegion) -> u16 {
        let (_, x, y) = cm_queries::unit_facts_in(world, unit);
        self.region_id_in(world, TilePoint { x, y }, kind)
    }

    /// The area lookups by a unit (`GetChokePointAt`, `GetForestAt`, `GetPathAreaAt` of a unit) at its tile.
    pub fn unit_area_at_in(&self, world: &crate::World, kind: CmArea, unit: u64) -> u64 {
        let (_, x, y) = cm_queries::unit_facts_in(world, unit);
        self.area_at_in(world, kind, TilePoint { x, y })
    }

    /// `GetPathSubSectorAt(x, y)`: the sub sector at the tile (0 if none).
    pub(crate) fn sub_sector_at_in(&self, world: &crate::World, p: TilePoint) -> u64 {
        self.sub_sector_of_id(self.sub_sector_id_at_in(world, p))
    }

    pub(crate) fn continent_id_at_in(&self, world: &crate::World, p: TilePoint) -> u16 {
        self.continent_id_with_capture(world, p, super::area_ops::GeometryCapture::TopLevel)
    }

    /// Grid reads need no capture. The fallback sector walk probes hulls
    /// and must honor the caller's capture policy during scenario validation.
    pub(crate) fn continent_id_with_capture(
        &self,
        world: &crate::World,
        p: TilePoint,
        capture: super::area_ops::GeometryCapture,
    ) -> u16 {
        if let Some(id) = self.grid_continent_id(p.x, p.y) {
            return id;
        }
        let Some(sector) =
            self.sector_index(p.x, p.y).map(|i| self.table_at(EeAStarCmTable::PathSectors, i)).filter(|&s| s != 0)
        else {
            return 0;
        };
        let Some(sector) = world.areas().sector(sector) else { return 0 };
        let h = sector
            .lists
            .neighbors
            .iter()
            .rev()
            .copied()
            .find(|&h| h != 0 && super::area_ops::area_contains_in(world, h, p, capture))
            .unwrap_or_default();
        world.areas().continent(h).map_or(0, |c| c.rec.id)
    }

    pub(crate) fn continent_at_in(&self, world: &crate::World, p: TilePoint) -> u64 {
        self.continent_of_id(self.continent_id_at_in(world, p))
    }

    pub(crate) fn sub_sector_id_at_in(&self, world: &crate::World, p: TilePoint) -> u16 {
        if !((p.x as u32) < self.width && (p.y as u32) < self.height) {
            return 0;
        }
        if let Some(g) = self.sub_sector_ids.as_ref() {
            let at = self.width.wrapping_mul(p.x as u32).wrapping_add(p.y as u32) as usize;
            return g.get(at).copied().unwrap_or(0);
        }
        let Some(s) =
            self.sector_index(p.x, p.y).map(|i| self.table_at(EeAStarCmTable::PathSectors, i)).filter(|&s| s != 0)
        else {
            return 0;
        };
        let Some(sec) = world.areas().sector(s) else { return 0 };
        sec.lists
            .sub_sectors
            .iter()
            .find_map(|e| world.areas().sub_object(e.sub).filter(|o| o.tiles.set.contains(p)).map(|o| o.rec.id))
            .unwrap_or(0)
    }
}

use super::area_geom::EeHullRect;
#[cfg(test)]
use super::cm_passes::RegionOwner;
use super::hull::EeHullPoint;
use crate::cp::herd::EeHerdPoint;
use ee_base::random::RandomStream;
use std::ops::ControlFlow;

/// Sparse runs must outlive the borrow because the random stream's observer
/// can delete or change the source area on the first draw.
fn tile_set(world: &crate::World, area: u64) -> Option<ee_base::sparse::set::SparseArray> {
    let tiles = &super::objects::area_ref_in(world.areas(), world.towns(), area)?.tiles.set;
    (tiles.size() > 0).then(|| tiles.clone())
}

/// An owned snapshot of a continent's sparse tile runs. The caller supplies
/// draws after releasing the map and only for a populated set.
pub(crate) struct ContinentSample(Option<ee_base::sparse::set::SparseArray>);

impl ContinentSample {
    pub(crate) fn read(world: &crate::World, area: u64) -> Self {
        Self(tile_set(world, area))
    }

    fn draw(self, mut draw: impl FnMut() -> Option<f32>) -> Option<(i32, i32)> {
        let Some(set) = self.0 else { return Some((0, 0)) };
        let point = set.try_random_point(&mut draw)?;
        Some((point.x, point.y))
    }
}

/// Sample a random point on `area` in `owner`, snapshotting the sparse tile set
/// before drawing so a random-stream observer can mutate or delete the area.
#[cfg(test)]
pub(crate) fn continent_point_in(
    owner: &dyn crate::world::game_hooks::GameWorld,
    area: u64,
    sim_world: &mut crate::World,
) -> EeHerdPoint {
    let (sample, session) = (ContinentSample::read(sim_world, area), sim_world.shared.clone());
    let (x, y) = sample.draw(|| owner.draw_after_delivery(&session, sim_world)).unwrap();
    EeHerdPoint::new(x, y)
}

/// Snapshot ground tiles with the fallback map check. An air unit chooses its
/// continent first, so its random observer may change the tiles we later read.
pub(crate) enum ContinentChoice {
    Ground(ContinentSample),
    Air(Vec<u64>),
}

impl ContinentChoice {
    pub(crate) fn read(world: &crate::World, u: &crate::world::UnitView<'_>) -> Option<Self> {
        const MOVEMENT_AIR: u8 = 1;
        const UNIT_TYPE_SP15_SPACE_FIGHTER: u64 = ee_data::known::unit::SP15_SPACE_FIGHTER as u64;
        let manager = crate::units::rec::order_terrain(world)?;
        let class = u.class_in(world);
        let domains = class.as_ref().map_or(0, |c| c.domains());
        let blocked = domains & MOVEMENT_AIR != 0
            && crate::units::rec::MapSource::Order.select(world).is_some_and(|m| m.terrain.is_space_map())
            && !class.as_ref().is_some_and(|c| {
                crate::units::cls_answers::can_move_on_terrain(
                    &c.unit_class().fields,
                    u.stats().map(|s| &s.upgrade().fields),
                    12,
                )
            });
        let ground = (domains & MOVEMENT_AIR == 0 || blocked)
            && class.as_ref().map_or(0, |c| c.unit_type()) != UNIT_TYPE_SP15_SPACE_FIGHTER;
        if ground {
            let (x, y) = u.tile_xy();
            let area = manager.continent_at_in(world, TilePoint { x: x as i32, y: y as i32 });
            return (area != 0).then(|| Self::Ground(ContinentSample::read(world, area)));
        }
        let candidates = super::cm_query::matching_continents_in(world, manager, super::cm_query::CATEGORY_NONE);
        Some(Self::Air(candidates))
    }

    /// A ground sample is complete. Choosing an air continent must release
    /// the world first and then read the selected area's current tiles.
    pub(crate) fn point_for(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        session: &crate::world::game_hooks::SharedWorld,
        sim_world: &mut crate::World,
    ) -> Option<(i32, i32)> {
        use crate::cp::Selection;
        match self {
            Self::Ground(sample) => sample.draw(|| owner.draw_after_delivery(session, sim_world)),
            Self::Air(candidates) => {
                if candidates.is_empty() {
                    return None;
                }
                let draw = owner.draw_for_reselection(session, sim_world)?;
                let area = super::cm_query::random_of(&candidates, || draw);
                if area == 0 {
                    return None;
                }
                let (sample, current) =
                    SelectedContinent(area).read_for(owner, |w, sample| (sample, w.shared.clone()), sim_world)?;
                sample.draw(|| owner.draw_after_delivery(&current, sim_world))
            }
        }
    }
}

pub(crate) struct SelectedContinent(u64);

impl crate::cp::Selection for SelectedContinent {
    type Matched<'w> = ContinentSample;

    fn select_in(self, world: &crate::World) -> Option<ContinentSample> {
        // A removed area still yields a default point, unlike a missed choice.
        Some(ContinentSample::read(world, self.0))
    }
}

#[cfg(test)]
fn explore_continent_point_in(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: u64,
    sim_world: &mut crate::World,
) -> Option<(i32, i32)> {
    let (choice, session) = {
        let world = &*sim_world;
        let view = crate::world::UnitView::from_world_handle(world, unit)?;
        (ContinentChoice::read(world, &view)?, world.shared.clone())
    };
    choice.point_for(owner, &session, sim_world)
}

/// The initial area choice for an animal exit or a snow storm.
#[derive(Clone, Copy)]
pub enum TerrainRegion {
    MapEdge,
    Cliff,
    Hill,
}

enum AreaRead {
    Choose(TerrainRegion),
    Record(super::cm_capture::Query),
    Start,
    Vertical { x: i32, remaining: u8 },
    Check { point: EeHullPoint, remaining: u8 },
    Rectangle(EeHullPoint),
}

enum AreaDraw {
    Candidates(Vec<u64>, super::cm_capture::Query),
    Recorded(super::cm_capture::Query),
    Horizontal(EeHullRect, u8),
    Vertical { bounds: EeHullRect, x: i32, remaining: u8 },
    Sparse { set: Option<ee_base::sparse::set::SparseArray>, rectangle: bool },
    Shuffle { first: EeHullPoint, tiles: Vec<TilePoint> },
    Chosen(EeHullPoint),
}

fn hull_bounds(world: &crate::World, area: u64) -> EeHullRect {
    super::objects::area_ref_in(world.areas(), world.towns(), area).map(|a| a.area.hull_bounds).unwrap_or_default()
}

fn coordinate(draw: f32, lo: i32, hi: i32) -> i32 {
    lo.wrapping_add(RandomStream::integer_from_draw(draw, 0, hi.wrapping_sub(lo)))
}

impl AreaRead {
    /// Only a draw or a capture needs to leave the current map. Keep the
    /// hull and sparse fallback in the same generation as the validation.
    fn resolve(
        self,
        world: &crate::World,
        area: u64,
        terrain: Option<&EeAStarCmRecord>,
    ) -> (AreaDraw, Option<crate::app::capture_record::Record>) {
        use super::objects::AreaKind;
        let mut record = None;
        let draw = match self {
            Self::Choose(region) => {
                let cm = terrain.or(world.continent_record.as_deref()).expect("registered continent manager");
                let (candidates, mut query) = match region {
                    TerrainRegion::MapEdge => cm.random_continent_in(world, 5),
                    TerrainRegion::Cliff => cm.random_continent_in(world, 3),
                    TerrainRegion::Hill => cm.random_area_in(world, 7, 0),
                };
                if candidates.is_empty() {
                    // No draw or observer can intervene before recording the miss.
                    query.area_in(world, 0);
                    AreaDraw::Recorded(query)
                } else {
                    AreaDraw::Candidates(candidates, query)
                }
            }
            Self::Record(mut query) => {
                query.area_in(world, area);
                AreaDraw::Recorded(query)
            }
            Self::Start => {
                let kind =
                    world.areas().area_kind_of(area).or_else(|| world.towns().contains(area).then_some(AreaKind::Town));
                if matches!(kind, Some(AreaKind::Herd | AreaKind::Town)) && world.map().is_some() {
                    AreaDraw::Horizontal(hull_bounds(world, area), 16)
                } else {
                    AreaDraw::Sparse {
                        set: tile_set(world, area),
                        rectangle: kind == Some(AreaKind::Cm(EeAStarCmTable::RectangleAreas)),
                    }
                }
            }
            Self::Vertical { x, remaining } => AreaDraw::Vertical { bounds: hull_bounds(world, area), x, remaining },
            Self::Check { point, remaining } => {
                let inside = world
                    .map()
                    .and_then(|m| m.tile(i64::from(point.x), i64::from(point.y)))
                    .and_then(|_| super::objects::area_ref_in(world.areas(), world.towns(), area))
                    .is_some_and(|a| {
                        let (inside, capture) = super::area_ops::hull_test(
                            &world.shared.recording,
                            &a.area,
                            point,
                            super::area_ops::GeometryCapture::TopLevel,
                        );
                        record = capture;
                        inside
                    });
                if inside {
                    AreaDraw::Chosen(point)
                } else if remaining == 0 {
                    AreaDraw::Sparse { set: tile_set(world, area), rectangle: false }
                } else {
                    AreaDraw::Horizontal(hull_bounds(world, area), remaining)
                }
            }
            Self::Rectangle(first) => AreaDraw::Shuffle { first, tiles: rect_candidates(world, area, first) },
        };
        (draw, record)
    }
}

/// One read of live area data. The caller can start it alongside the
/// decision to sample, then supply fresh borrows only after draws or output.
pub struct AreaSample {
    area: u64,
    next: AreaRead,
}

/// Owned terrain data for the next draw, including any pending hull note.
#[must_use]
pub struct PointDraw {
    area: u64,
    starts_point: bool,
    draw: AreaDraw,
    record: Option<crate::app::capture_record::Record>,
}

impl AreaSample {
    pub fn at(area: u64) -> Self {
        Self { area, next: AreaRead::Start }
    }

    pub fn terrain(region: TerrainRegion) -> Self {
        Self { area: 0, next: AreaRead::Choose(region) }
    }

    pub fn read(self, world: &crate::World) -> PointDraw {
        self.read_with_terrain(world, None)
    }

    pub(crate) fn read_with_terrain(self, world: &crate::World, terrain: Option<&EeAStarCmRecord>) -> PointDraw {
        let Self { area, next } = self;
        let starts_point = matches!(next, AreaRead::Start);
        let (draw, record) = next.resolve(world, area, terrain);
        PointDraw { area, starts_point, draw, record }
    }
}

/// A completed area sample without a pending random draw or capture write.
pub(crate) enum AreaResult {
    Miss,
    Hit([i32; 2]),
}

impl PointDraw {
    /// A region choice uses the requesting session. After its draw and query
    /// capture, the selected area's first read binds a new point sample.
    /// Later hull reads and sparse retries must keep that sample's stream.
    pub(crate) fn starts_point(&self) -> bool {
        self.starts_point
    }

    pub(crate) fn resolved(&self) -> Option<AreaResult> {
        if self.record.is_some() {
            return None;
        }
        match &self.draw {
            AreaDraw::Chosen(p) => Some(AreaResult::Hit([p.x, p.y])),
            // Empty runs return the default point with no draw. A rectangle
            // still has a map lookup and a possible shuffle to perform.
            AreaDraw::Sparse { set: None, rectangle: false } => Some(AreaResult::Hit([0, 0])),
            AreaDraw::Recorded(query) if self.area == 0 && !query.on() => Some(AreaResult::Miss),
            _ => None,
        }
    }

    /// Run outside the borrow. After sampling X, reread vertical bounds.
    /// After Y, check the current hull. After sixteen misses use sparse runs.
    pub fn draw(self, random: &RandomStream) -> ControlFlow<Option<EeHerdPoint>, AreaSample> {
        self.try_draw(|| Some(random.generate())).expect("infallible area source")
    }

    /// A detached sample cannot consume draws from a newly installed game.
    /// Stop at the first refused draw, including within a sparse retry.
    pub(crate) fn try_draw(
        self,
        mut random: impl FnMut() -> Option<f32>,
    ) -> Option<ControlFlow<Option<EeHerdPoint>, AreaSample>> {
        use ControlFlow::{Break, Continue};
        let Self { mut area, draw, record, .. } = self;
        if let Some(record) = record {
            record.commit();
        }
        let point = |p: EeHullPoint| Some(Break(Some(EeHerdPoint::new(p.x, p.y))));
        let next = match draw {
            AreaDraw::Candidates(candidates, query) => {
                let choice = random()?;
                area = super::cm_query::random_of(&candidates, || choice);
                if query.on() {
                    AreaRead::Record(query)
                } else if area == 0 {
                    return Some(Break(None));
                } else {
                    AreaRead::Start
                }
            }
            AreaDraw::Recorded(query) => {
                // CNTQ can mutate the chosen area's sparse set too.
                drop(query);
                if area == 0 {
                    return Some(Break(None));
                }
                AreaRead::Start
            }
            AreaDraw::Horizontal(bounds, remaining) => {
                AreaRead::Vertical { x: coordinate(random()?, bounds.left, bounds.right), remaining }
            }
            AreaDraw::Vertical { bounds, x, remaining } => AreaRead::Check {
                point: EeHullPoint::new(x, coordinate(random()?, bounds.top, bounds.bottom)),
                remaining: remaining - 1,
            },
            AreaDraw::Chosen(p) => return point(p),
            AreaDraw::Sparse { set, rectangle } => {
                let (x, y) = ContinentSample(set).draw(&mut random)?;
                let first = EeHullPoint::new(x, y);
                if !rectangle {
                    return point(first);
                }
                AreaRead::Rectangle(first)
            }
            AreaDraw::Shuffle { first, tiles } => {
                if tiles.is_empty() {
                    return point(first);
                }
                let tile = rect_on_map_point(&tiles, |min, max| {
                    random().map(|x| RandomStream::integer_from_draw(x, min, max))
                })?;
                return point(EeHullPoint::new(tile.x, tile.y));
            }
        };
        Some(Continue(AreaSample { area, next }))
    }
}

#[cfg(test)]
pub(super) fn sample_for_test(
    owner: &dyn crate::world::game_hooks::GameWorld,
    mut sample: AreaSample,
    terrain: Option<&RandomStream>,
) -> Option<EeHerdPoint> {
    let mut random = None;
    loop {
        let draw = owner.inspect(|w| {
            let draw = sample.read(w);
            if draw.starts_point() {
                random = Some(w.shared.random.clone());
            }
            draw
        });
        match draw.draw(random.as_deref().or(terrain).expect("area draw source")) {
            ControlFlow::Break(result) => return result,
            ControlFlow::Continue(next) => sample = next,
        }
    }
}

#[cfg(test)]
fn sample_point(owner: &dyn crate::world::game_hooks::GameWorld, area: u64) -> EeHerdPoint {
    sample_for_test(owner, AreaSample::at(area), None).unwrap()
}

/// Resolve the map and area together. Only a failed first pick needs the
/// whole point list, in reverse BuildPointList order for the shuffle.
pub(super) fn rect_candidates(
    world: &crate::World,
    area: u64,
    first: crate::astar::hull::EeHullPoint,
) -> Vec<TilePoint> {
    let mut points = Vec::new();
    let Some(map) = world.map() else { return points };
    if map.tile(i64::from(first.x), i64::from(first.y)).is_some() {
        return points;
    }
    if let Some(record) = crate::astar::objects::area_ref_in(world.areas(), world.towns(), area) {
        record.tiles.set.points(crate::astar::sparse::PointList::All(1), &mut points);
        points.retain(|p| map.tile(i64::from(p.x), i64::from(p.y)).is_some());
        points.reverse();
    }
    points
}

/// Shuffle eligible tiles only after releasing the map borrow.
fn rect_on_map_point(tiles: &[TilePoint], mut random: impl FnMut(i32, i32) -> Option<i32>) -> Option<TilePoint> {
    // In the forward shuffle each new slot is untouched until its swap.
    // Only a swap with zero changes the result.
    let mut first = 0;
    for at in 1..tiles.len() {
        if random(0, at as i32)? == 0 {
            first = at;
        }
    }
    tiles.get(first).copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record() -> EeAStarCmRecord {
        EeAStarCmRecord::new()
    }

    #[test]
    fn the_rectangles_point_is_a_shuffled_on_map_tile() {
        let p = |x, y| TilePoint { x, y };
        let mut world = crate::World::new();
        let mut map = Box::new(crate::world::Map::new(1.0));
        map.rts.mSize = 5;
        map.rts.mU19561C = 5;
        map.reserve_tiles(25);
        map.reset_grid(25);
        for x in [1, 2, 4] {
            let (idx, _) = map.take_next_tile(0.0).unwrap();
            map.set_grid_slot(x, 1, Some(idx));
        }
        world.install_map(map);
        let (_, h) = world.towns_mut().alloc_town(0);
        world.towns_mut().get_mut(h).unwrap().area.tiles.set.create(&[p(1, 1), p(2, 1), p(3, 1), p(4, 1)]);
        let candidates = rect_candidates(&world, h, crate::astar::hull::EeHullPoint::new(3, 1));
        assert_eq!(candidates, [p(1, 1), p(2, 1), p(4, 1)]);
        // the on-map tiles from the back: (1,1), (2,1), (4,1); draws (0, 1) -> 0, (0, 2) -> 2
        let mut draws = vec![];
        let got = rect_on_map_point(&candidates, |a, b| {
            draws.push((a, b));
            Some(if b == 2 { 2 } else { 0 })
        });
        assert_eq!(draws, vec![(0, 1), (0, 2)]);
        // [(1,1),(2,1),(4,1)] -> swap(1,0) -> [(2,1),(1,1),(4,1)] -> swap(2,2) -> first (2,1)
        assert_eq!(got, Some(p(2, 1)));
        let first = crate::astar::hull::EeHullPoint::new(1, 1);
        let none = rect_candidates(&world, h, first);
        assert_eq!(rect_on_map_point(&none, |_, _| panic!("no shuffle on a valid first tile")), None);
    }

    #[test]
    fn hull_coordinates_use_signed_offsets() {
        let random = ee_base::random::RandomStream::default();
        let reference = ee_base::random::RandomStream::default();
        assert_eq!(coordinate(random.generate(), -5, -3), -5 + reference.generate_int(0, 2));
        assert_eq!(coordinate(random.generate(), 3, 7), 3 + reference.generate_int(0, 4));
        assert_eq!(random.seed(), reference.seed());
    }

    #[test]
    fn hull_sampling_rereads_bounds_between_draws_then_falls_back_after_sixteen_misses() {
        use std::sync::{
            atomic::{AtomicUsize, Ordering},
            Arc,
        };
        let owner = Arc::new(crate::world::game_hooks::TestOwner::default());
        let session = RegionOwner(owner.as_ref());
        let (town, random) = session.0.update(|world| {
            let mut map = Box::new(crate::world::Map::new(1.0));
            map.rts.mSize = 5;
            map.rts.mU19561C = 5;
            map.reserve_tiles(25);
            map.reset_grid(25);
            let (idx, _) = map.take_next_tile(0.0).unwrap();
            map.set_grid_slot(2, 3, Some(idx));
            world.install_map(map);
            let (_, h) = world.towns_mut().alloc_town(0);
            world.towns_mut().get_mut(h).unwrap().area.area.set_hull(&[EeHullPoint::new(2, 1)]);
            (h, world.shared.random.clone())
        });
        let draws = Arc::new(AtomicUsize::new(0));
        let observed = draws.clone();
        let callback_owner = owner.clone();
        random.set_trace(Some(Arc::new(move |_, _| {
            let draw = observed.fetch_add(1, Ordering::Relaxed) + 1;
            if draw == 1 || draw == 34 {
                (callback_owner.as_ref() as &dyn crate::world::game_hooks::GameWorld).update(|w| {
                    let area = &mut w.towns_mut().get_mut(town).unwrap().area;
                    if draw == 1 {
                        area.area.set_hull(&[EeHullPoint::new(2, 3)]);
                    } else {
                        // The fallback must see the last Y draw's mutation.
                        area.tiles.set.create(&[TilePoint { x: 5, y: 6 }]);
                    }
                });
            }
        })));
        assert_eq!(sample_point(owner.as_ref(), town), EeHerdPoint::new(2, 3));
        assert_eq!(draws.load(Ordering::Relaxed), 2);
        session.0.update(|w| w.towns_mut().get_mut(town).unwrap().area.area.set_hull(&[EeHullPoint::new(4, 1)]));
        assert_eq!(sample_point(owner.as_ref(), town), EeHerdPoint::new(5, 6));
        // Two initial draws, sixteen missed pairs, then sparse column, run and Y.
        assert_eq!(draws.load(Ordering::Relaxed), 2 + 2 * 16 + 3);
        random.set_trace(None);
    }

    #[test]
    fn empty_hill_choice_records_a_miss_in_the_initial_read() {
        use crate::app::capture::{record_bytes, tests::recorded_on};
        use crate::astar::cm_capture::{Kind, CNTQ};
        let mut world = crate::World::new();
        super::super::world_view::install_manager(&mut world);
        let random = &world.shared.random;
        let seed = random.seed();
        let unrecorded = AreaSample::terrain(TerrainRegion::Hill).read(&world);
        assert!(matches!(unrecorded.resolved(), Some(AreaResult::Miss)));
        let bytes = recorded_on("empty hills", world.shared.recording.clone(), |_| {
            let choice = AreaSample::terrain(TerrainRegion::Hill).read(&world);
            assert!(choice.resolved().is_none());
            assert!(matches!(choice.draw(random), ControlFlow::Break(None)));
        });
        assert_eq!(random.seed(), seed);
        let payload: Vec<_> = [Kind::RandomArea as i32, 7, 0, -1, -1].into_iter().flat_map(i32::to_le_bytes).collect();
        assert_eq!(bytes, record_bytes(CNTQ, &payload));
    }

    #[test]
    fn hull_record_is_written_after_releasing_the_area() {
        use crate::world::game_hooks::TestOwner;
        use std::sync::{
            atomic::{AtomicUsize, Ordering},
            Arc, Weak,
        };
        struct Probe {
            owner: Weak<TestOwner>,
            writes: Arc<AtomicUsize>,
        }
        impl std::io::Write for Probe {
            fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
                let owner = self.owner.upgrade().unwrap();
                assert!(owner.0.try_lock().is_ok());
                self.writes.fetch_add(1, Ordering::Relaxed);
                Ok(bytes.len())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        let owner = Arc::new(TestOwner::default());
        let (town, recording) = RegionOwner(owner.as_ref()).0.update(|world| {
            let mut map = Box::new(crate::world::Map::new(1.0));
            map.rts.mSize = 1;
            map.rts.mU19561C = 1;
            map.reserve_tiles(1);
            map.reset_grid(1);
            let (idx, _) = map.take_next_tile(0.0).unwrap();
            map.set_grid_slot(0, 0, Some(idx));
            world.install_map(map);
            let (_, town) = world.towns_mut().alloc_town(0);
            world.towns_mut().get_mut(town).unwrap().area.area.set_hull(&[EeHullPoint::new(0, 0)]);
            (town, world.shared.recording.clone())
        });
        let writes = Arc::new(AtomicUsize::new(0));
        recording.attach(Probe { owner: Arc::downgrade(&owner), writes: writes.clone() }, &[]).unwrap();
        assert_eq!(sample_point(owner.as_ref(), town), EeHerdPoint::new(0, 0));
        assert_eq!(writes.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn specialized_areas_can_draw_from_their_base_without_recursion() {
        use crate::astar::objects;
        let owner = crate::world::game_hooks::TestOwner::default();
        let town = (&owner as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| objects::new_town_storage(&owner, 0, sim_world));
        let herd = (&owner as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| objects::new_herd(&owner, 9, sim_world));
        for h in [town, herd] {
            RegionOwner(&owner).0.update(|w| {
                objects::with_area_in(w, h, |_, tiles| tiles.set.create(&[TilePoint { x: 6, y: 11 }])).unwrap();
            });
            let picked = sample_point(&owner, h);
            assert_eq!((picked.mX, picked.mY), (6, 11));
        }
        (&owner as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| objects::delete_town_storage(&owner, town, sim_world));
        (&owner as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| objects::delete_herd_storage(&owner, herd, sim_world));
    }

    #[test]
    fn random_draw_can_reenter_and_free_the_source_area() {
        let owner = Arc::new(crate::world::game_hooks::TestOwner::default());
        let h = (owner.as_ref() as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
            crate::astar::objects::new_object(owner.as_ref(), EeAStarCmTable::RectangleAreas, sim_world)
        });
        let random = RegionOwner(owner.as_ref()).0.update(|w| {
            crate::astar::objects::with_area_in(w, h, |_, tiles| tiles.set.create(&[TilePoint { x: 2, y: 7 }]))
                .unwrap();
            w.shared.random.clone()
        });
        use std::sync::{
            atomic::{AtomicUsize, Ordering},
            Arc,
        };
        let draws = Arc::new(AtomicUsize::new(0));
        let observed = draws.clone();
        let callback_owner = owner.clone();
        random.set_trace(Some(Arc::new(move |_, _| {
            if observed.fetch_add(1, Ordering::Relaxed) == 0 {
                crate::astar::objects::free_object(callback_owner.as_ref(), h);
            }
        })));
        let picked = sample_point(owner.as_ref(), h);
        assert_eq!((picked.mX, picked.mY), (2, 7));
        let before = draws.load(Ordering::Relaxed);
        assert!(before > 0);
        let missing = sample_point(owner.as_ref(), h);
        random.set_trace(None);
        assert_eq!((missing.mX, missing.mY), (0, 0));
        assert_eq!(draws.load(Ordering::Relaxed), before);
    }

    #[test]
    fn lookups_of_an_empty_manager_are_none() {
        let r = record();
        let world = crate::World::new();
        assert_eq!(r.continent_id_at_in(&world, TilePoint { x: 3, y: 4 }), 0);
        assert_eq!(r.continent_at_in(&world, TilePoint { x: -1, y: 4 }), 0);
        assert_eq!(r.sector_at(0, 0), 0);
        let point = TilePoint { x: 0, y: 0 };
        assert_eq!(r.sub_sector_id_at_in(&world, point), 0);
        assert_eq!(r.sub_sector_at_in(&world, point), 0);
    }

    #[test]
    fn ids_of_a_table_entry() {
        let mut r = record();
        r.tables_mut().tables[EeAStarCmTable::Continents as usize].resize(3, 0);
        r.tables_mut().tables[EeAStarCmTable::Continents as usize][2] = 0x50;
        assert_eq!(r.continent_of_id(2), 0x50);
        assert_eq!(r.continent_of_id(0), 0);
        assert_eq!(r.continent_of_id(7), 0);
        assert_eq!(r.sub_sector_of_id(0), 0);
    }

    #[test]
    fn continent_point_and_explore_choice_isolate_worlds_and_preserve_observer_draw_order() {
        use std::sync::{
            atomic::{AtomicUsize, Ordering},
            Arc, Mutex,
        };
        struct Owner(Mutex<crate::World>);
        impl crate::world::game_hooks::GameWorld for Owner {
            fn read(&self, _: &'static std::panic::Location<'static>, f: &mut dyn FnMut(&crate::World)) {
                f(&self.0.try_lock().expect("no outstanding world borrow"));
            }
            fn write(&self, _: &'static std::panic::Location<'static>, f: &mut dyn FnMut(&mut crate::World)) {
                f(&mut self.0.try_lock().expect("no outstanding world borrow"));
            }
        }
        const H1: u64 = 0xc101;
        const H2: u64 = 0xc102;
        let make_continent = |id: u16, tile: TilePoint| {
            let mut obj = Box::<crate::astar::objects::EeAStarContinentObj>::default();
            obj.rec.id = id;
            obj.rec.category = 1;
            obj.base.tiles.set.create(&[tile]);
            obj
        };
        let setup = |seed: u32, t1: TilePoint, t2: TilePoint| {
            let cell = Arc::new(Owner(Mutex::new(crate::World::new())));
            let owner: &dyn crate::world::game_hooks::GameWorld = cell.as_ref();
            let unit = owner.update(|w| {
                w.shared.random.set_seed(seed);
                let a = w.areas_mut().insert_continent_for_test(H1, make_continent(1, t1));
                let b = w.areas_mut().insert_continent_for_test(H2, make_continent(2, t2));
                assert_eq!((a.index(), b.index()), (0, 1));
                {
                    let rec = crate::astar::world_view::install_manager(w);
                    rec.width = 16;
                    rec.height = 16;
                    rec.tables_mut().tables[EeAStarCmTable::Continents as usize] = vec![0, H1, H2];
                }
                let cid = crate::ids::ClassId::new(0);
                let mut cls = crate::world::UnitClass::new();
                cls.fields.mDomains = 1;
                cls.fields.mUnitType = 0x2f6;
                w.unit_classes_mut().insert(cid, cls);
                let mut u = Box::new(crate::world::Unit::new(true));
                u.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
                u.unit.mUnitClass = Some(cid);
                w.units_mut().insert(u, true).1
            });
            (cell, unit)
        };
        // A missed choice and an empty ground sample consume no draw. A
        // vanished ground area still resolves to the origin.
        let empty = ContinentChoice::Air(Vec::new());

        let gone = ContinentChoice::Ground(ContinentSample(None));

        let (first_cell, first_air) = setup(77, TilePoint { x: 3, y: 9 }, TilePoint { x: 14, y: 15 });
        let (second_cell, second_air) = setup(901, TilePoint { x: 41, y: 42 }, TilePoint { x: 88, y: 89 });
        let first: &dyn crate::world::game_hooks::GameWorld = first_cell.as_ref();
        let second: &dyn crate::world::game_hooks::GameWorld = second_cell.as_ref();
        let session = first.inspect(|w| w.shared.clone());
        assert_eq!(first.update(|sim_world| empty.point_for(first, &session, sim_world)), None);
        assert_eq!(first.update(|sim_world| gone.point_for(first, &session, sim_world)), Some((0, 0)));
        assert_eq!(session.random.seed(), 77);
        let second_seed_before = second.inspect(|w| w.shared.random.seed());

        // Observer on first draw deletes H1 in `first`; `ContinentSample` already snapshotted its tiles.
        let first_rng = first.inspect(|w| w.shared.random.clone());
        let draws = Arc::new(AtomicUsize::new(0));
        let trace_draws = draws.clone();
        first_rng.set_trace_in(move |_, _, w: &mut crate::World| {
            if trace_draws.fetch_add(1, Ordering::Relaxed) == 0 {
                assert!(w.areas_mut().free_by_handle(H1));
            }
        });
        let picked_first = first.update(|sim_world| continent_point_in(first, H1, sim_world));
        assert_eq!((picked_first.mX, picked_first.mY), (3, 9));
        let draw_count = draws.load(Ordering::Relaxed);
        assert!(draw_count > 0);
        let gone = first.update(|sim_world| continent_point_in(first, H1, sim_world));
        first_rng.set_trace(None);
        assert_eq!((gone.mX, gone.mY), (0, 0));
        assert_eq!(draws.load(Ordering::Relaxed), draw_count);

        // `second` uses the exact same continent handle H1 and keeps its own tiles and RNG state.
        assert_eq!(second.inspect(|w| w.shared.random.seed()), second_seed_before);
        let picked_second = second.update(|sim_world| continent_point_in(second, H1, sim_world));
        assert_eq!((picked_second.mX, picked_second.mY), (41, 42));

        // Restore H1 in `first` and verify exact random draw order against a reference stream.
        first.update(|w| {
            w.shared.random.set_seed(77);
            w.areas_mut().insert_continent_for_test(H1, make_continent(1, TilePoint { x: 5, y: 6 }));
        });
        let ref_rng = ee_base::random::RandomStream::default();
        ref_rng.set_seed(77);
        let candidates = [H2, H1];
        let k = ee_base::random::float_to_long(ref_rng.generate() * 2.0).min(1) as usize;
        let expected_set = first.inspect(|w| tile_set(w, candidates[k])).unwrap();
        let expected_pt = expected_set.random_point(&mut || ref_rng.generate());
        assert_eq!(
            first.update(|sim_world| explore_continent_point_in(first, first_air, sim_world)),
            Some((expected_pt.x, expected_pt.y))
        );
        assert_eq!(first.inspect(|w| w.shared.random.seed()), ref_rng.seed());

        // Observer on draw #0 (the continent choice draw) mutates both continents BEFORE the tile snapshot.
        let choice_draws = Arc::new(AtomicUsize::new(0));
        let observed = choice_draws.clone();
        first_rng.set_trace_in(move |_, _, w: &mut crate::World| {
            if observed.fetch_add(1, Ordering::Relaxed) == 0 {
                {
                    for h in [H1, H2] {
                        w.areas_mut().continent_mut(h).unwrap().base.tiles.set.create(&[TilePoint { x: 71, y: 72 }]);
                    }
                }
            }
        });
        assert_eq!(first.update(|sim_world| explore_continent_point_in(first, first_air, sim_world)), Some((71, 72)));
        first_rng.set_trace(None);
        let second_explore = second.update(|sim_world| explore_continent_point_in(second, second_air, sim_world));
        assert!(matches!(second_explore, Some((41, 42) | (88, 89))));

        // Air selection re-reads the chosen continent even in a new arena.
        // Its tile draws belong to that arena, unlike an interrupted ground sample.
        first_rng.set_trace_in(move |stream, _, w: &mut crate::World| {
            stream.set_trace(None);
            {
                *w = crate::World::new();
                for h in [H1, H2] {
                    w.areas_mut().insert_continent_for_test(h, make_continent(1, TilePoint { x: 24, y: 25 }));
                }
            }
        });
        assert_eq!(first.update(|sim_world| explore_continent_point_in(first, first_air, sim_world)), Some((24, 25)));
        let mut expected = ee_base::random::LcgRandom::default();
        for _ in 0..3 {
            expected.generate();
        }
        assert_eq!(first.inspect(|world| world.shared.random.seed()), expected.seed);
    }
}

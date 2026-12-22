//! The continent manager's queries over a unit's class (the paths lane's round 1; was EEAIContinentManager.cpp and
//! EEComplexUnit.cpp): `CanGetTo`, `AreConnectedForUnit` with their CNTQ records (kinds 6 and 13) and
//! `EEComplexUnit::GetFootprintContinent`. The queries they make inside are the manager's own entry points
//! (`ee_astar_cmq_*`, recorded only when outermost, as the C++ calls were), the footprint the unit utilities'
//! `EEGetFootprintTiles` (its UUNT note). A planet id is assigned only when an aircraft on a space map needs it.

#![allow(clippy::unnecessary_cast)] // c_long is i32 on Windows, i64 on LP64

/// `EEUnitClass::mDomains`' bits
pub const MOVEMENT_AIR: u8 = 1;
pub const MOVEMENT_SEA: u8 = 4;
pub const MOVEMENT_SEA_OR_SPACE: u8 = 4 | 8;
/// `kUnitCategoryPlanetSpaceship`, `kUnitTypeAirport`
pub const CATEGORY_PLANET_SPACESHIP: u64 = 0x22;
pub const TYPE_AIRPORT: u64 = ee_data::known::unit::B_AIRPORT as u64;
/// the space terrain (`CanMoveOnTerrain(unit, 0xc)`)
pub const TERRAIN_SPACE: i32 = 0xc;

/// What `CanGetTo` reads of the unit and its complex unit.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Reach {
    /// the unit's class domains and whether it can move on space tiles
    pub domains: u8,
    pub can_space: bool,
    /// the complex unit's class: category, domains, type (None: no complex unit)
    pub complex: Option<(u64, u8, u64)>,
}

use crate::astar::cm_query::PathRegion;
use crate::astar::continent_grid::TilePoint;
use crate::ids::{AreaHandle, UnitHandle};
use crate::units::rec::order_terrain;

/// Only assigning a missing planet or recording a footprint requires
/// leaving the initial World read. All other routes finish in that read.
#[derive(Debug, PartialEq, Eq)]
enum ReachDecision {
    Done(bool),
    AssignPlanet(Option<UnitHandle>),
    Footprint { unit: Option<UnitHandle>, kind: PathRegion },
}

fn region_at(world: &crate::World, (x, y): (i32, i32), kind: PathRegion) -> u16 {
    RegionGrid::in_world(world).map_or(0, |grid| grid.region((x, y), kind))
}

fn region_matches(world: &crate::World, id: u16, to: (i32, i32), kind: PathRegion) -> bool {
    id != 0 && id == region_at(world, to, kind)
}

/// `GetFootprintContinent(kind)`'s choice: the first non-zero region of the footprint's tiles.
pub fn first_region(regions: impl IntoIterator<Item = u16>) -> u16 {
    // A region lookup emits its own note, even after the result is known.
    regions.into_iter().fold(0, |first, region| if first == 0 { region } else { first })
}

/// Keep the part and its complex unit distinct. The grid check uses the
/// part's location while the planet and footprint belong to its owner.
struct ReachInput {
    id: u32,
    reach: Reach,
    tile: (i32, i32),
    complex: Option<UnitHandle>,
    complex_tile: (i32, i32),
    planet: u16,
    space_map: bool,
}

impl ReachInput {
    fn decide(&self, world: &crate::World, to: (i32, i32)) -> ReachDecision {
        use ReachDecision::{AssignPlanet, Done, Footprint};
        let Some(manager) = order_terrain(world) else { return Done(false) };
        let on = |(x, y): (i32, i32)| (x as u32) < manager.width && (y as u32) < manager.height;
        if !on(self.tile) || !on(to) {
            return Done(false);
        }
        let at = |(x, y)| manager.continent_at_in(world, TilePoint { x, y });
        let blocked = self.reach.domains & MOVEMENT_AIR != 0 && !self.reach.can_space;
        if at(self.tile) == at(to) && !blocked {
            return Done(true);
        }
        let Some((category, domains, unit_type)) = self.reach.complex else { return Done(false) };
        if category == CATEGORY_PLANET_SPACESHIP {
            return Done(true);
        }
        if domains & MOVEMENT_SEA_OR_SPACE != 0 {
            let kind = if domains & MOVEMENT_SEA != 0 { PathRegion::WaterBody } else { PathRegion::Space };
            return Footprint { unit: self.complex, kind };
        }
        if domains & MOVEMENT_AIR == 0 && unit_type != TYPE_AIRPORT {
            return Done(false);
        }
        if !self.space_map || !blocked {
            return Done(true);
        }
        let id = if domains & MOVEMENT_AIR == 0 {
            region_at(world, self.complex_tile, PathRegion::Surface)
        } else if self.planet != 0 {
            self.planet
        } else {
            return AssignPlanet(self.complex);
        };
        Done(region_matches(world, id, to, PathRegion::Surface))
    }

    fn read(world: &crate::World, unit: Option<UnitHandle>) -> Option<Self> {
        let u = crate::world::UnitView::from_world_handle(world, unit)?;
        let class = u.class_in(world);
        let complex = u.complex_unit_in(world);
        let reach = Reach {
            domains: class.map_or(0, |c| c.unit_class().fields.mDomains),
            can_space: class.is_some_and(|c| {
                crate::units::cls_answers::can_move_on_terrain(
                    &c.unit_class().fields,
                    u.stats().as_ref().map(|s| &s.upgrade().fields),
                    TERRAIN_SPACE,
                )
            }),
            complex: complex
                .and_then(|c| c.class_in(world))
                .map(|c| (c.category(), c.unit_class().fields.mDomains, c.unit_type())),
        };
        let tile = |v: crate::world::UnitView<'_>| {
            let (x, y) = v.tile_xy();
            (x as i32, y as i32)
        };
        Some(Self {
            id: u.id(),
            reach,
            tile: tile(u),
            complex: complex.map(|c| c.key()),
            complex_tile: complex.map_or((0, 0), tile),
            planet: complex.filter(|c| c.is_complex()).map_or(0, |c| c.complex_fields().mPlanetID),
            space_map: world.map().is_some_and(|m| m.terrain.is_space_map()),
        })
    }
}

fn connection_flags(world: &crate::World, unit: Option<UnitHandle>) -> (i64, i32) {
    let Some(u) = crate::world::UnitView::from_world_handle(world, unit) else { return (-1, 0) };
    let flags = u.class_in(world).map_or(0, |c| {
        crate::units::cls_answers::passable_flags(
            &c.unit_class().fields,
            u.stats().as_ref().map(|s| &s.upgrade().fields),
        )
    });
    (i64::from(u.id()), flags)
}

/// `AreConnectedForUnit` with the unit's passable flags and its CNTQ record.
pub(crate) fn connected_for_unit_in(
    world: &crate::World,
    unit: Option<UnitHandle>,
    first: Option<AreaHandle>,
    second: Option<AreaHandle>,
) -> bool {
    use super::cm_capture::{Kind, Query};
    let (id, flags) = connection_flags(world, unit);
    let mut q = Query::in_world(world, Kind::ConnectedForUnit);
    q.i(id);
    q.area_in(world, first.map(Into::into));
    q.area_in(world, second.map(Into::into));
    let result = crate::astar::cm_query::are_connected(world.areas(), first, second, flags);
    q.i(result as i64);
    result
}

/// The source and destination of a region query must use the same grid.
/// A utility note or random draw can replace the manager between queries.
pub(crate) struct RegionGrid<'w> {
    world: &'w crate::World,
    manager: &'w super::cm::EeAStarCmRecord,
}

impl<'w> RegionGrid<'w> {
    pub(crate) fn in_world(world: &'w crate::World) -> Option<Self> {
        Some(Self { world, manager: order_terrain(world)? })
    }

    pub(crate) fn dimensions(&self) -> (u32, u32) {
        (self.manager.width, self.manager.height)
    }

    pub(crate) fn region(&self, (x, y): (i32, i32), kind: PathRegion) -> u16 {
        self.manager.region_id_in(self.world, TilePoint { x, y }, kind)
    }

    /// Record all tiles, including those after the first non-zero region.
    fn footprint(&self, tiles: &[[i32; 2]], kind: PathRegion) -> u16 {
        first_region(tiles.iter().map(|&[x, y]| self.region((x, y), kind)))
    }
}

pub(crate) fn footprint_region_in(world: &crate::World, tiles: &[[i32; 2]], kind: PathRegion) -> u16 {
    RegionGrid::in_world(world).map_or(0, |grid| grid.footprint(tiles, kind))
}

fn footprint_matches(world: &crate::World, tiles: &[[i32; 2]], to: (i32, i32), kind: PathRegion) -> bool {
    let Some(grid) = RegionGrid::in_world(world) else { return false };
    let id = grid.footprint(tiles, kind);
    id != 0 && id == grid.region(to, kind)
}

fn assign_and_check(world: &mut crate::World, unit: Option<UnitHandle>, to: (i32, i32)) -> bool {
    let planet = world
        .units()
        .id_of_handle(unit)
        .and_then(|id| crate::units::uu_cloak::assign_planet(world, id))
        .expect("live aircraft");
    region_matches(world, planet, to, PathRegion::Surface)
}

/// A standalone map may have just a terrain grid. Only an installed
/// sector graph needs the game's deferred wall-update pass.
pub(crate) fn installed_sectors(world: &crate::World) -> bool {
    crate::units::rec::standalone_orders(world)
        && world
            .path_manager
            .as_ref()
            .and_then(|paths| paths.terrain.as_deref())
            .is_some_and(|grid| grid.sector_size > 0 && !grid.clearing && !grid.tables().areas.is_empty())
}

/// Reject partial area archives before placement draws a tile or assigns
/// an ID. Generated maps may release either lookup grid after construction.
/// Check their sparse replacement without emitting gameplay query captures.
pub(crate) fn supports_blocking_buildings(world: &crate::World) -> bool {
    use super::cm::EeAStarCmTable;
    let Some(grid) = super::world_view::search_terrain(world) else { return true };
    let paths = grid.table(EeAStarCmTable::PathAreas);
    if paths.iter().all(|area| area.is_none()) {
        // A storm-only graph has route samples but no path areas or
        // geometric sectors to repair when land occupancy changes.
        return grid.tables().areas.is_empty() && grid.sector_size == 0;
    }
    let size = grid.width as i32;
    let Some(map) = world.map() else { return false };
    let cells = grid.width as usize * grid.height as usize;
    if !installed_sectors(world)
        || size <= 0
        || grid.next_path_area_id == 0
        || grid.width != grid.height
        || map.rts.mSize != size
        || map.grid_len() != cells
        || grid.sub_sector_ids.as_ref().is_some_and(|ids| ids.len() != cells)
        || grid.continent_ids.as_ref().is_some_and(|ids| ids.len() != cells)
    {
        return false;
    }
    let side = super::sectors::sectors_per_side(size, grid.sector_size);
    if grid.sectors_x != side || grid.sectors_y != side {
        return false;
    }
    let sectors_complete = (0..side).all(|x| {
        (0..side).all(|y| {
            let id = (x * side + y + 1) as usize;
            let handle = grid.table_at(EeAStarCmTable::PathSectors, id);
            let rect = super::sectors::sector_rect(x, y, grid.sector_size, size);
            world.areas().sector(handle).is_some_and(|s| {
                usize::from(s.id) == id
                    && (s.bounds.left, s.bounds.top, s.bounds.right, s.bounds.bottom)
                        == (rect.left, rect.top, rect.right, rect.bottom)
            })
        })
    });
    if !sectors_complete || (grid.sub_sector_ids.is_some() && grid.continent_ids.is_some()) {
        return sectors_complete;
    }
    (0..size).all(|x| {
        (0..size).all(|y| {
            if map.tile(x.into(), y.into()).is_none() {
                return true;
            }
            let point = TilePoint { x, y };
            let continent = grid.continent_id_with_capture(world, point, super::area_ops::GeometryCapture::Suppressed);
            let sub = grid.sub_sector_at_in(world, point);
            grid.continent_of_id(continent).is_some()
                && world.areas().sub(sub).is_some_and(|s| {
                    s.sector == grid.sector_at(x, y)
                        && s.continent_id == continent
                        && grid.table_at(EeAStarCmTable::PathAreas, usize::from(s.path_area_id)).is_some()
                })
        })
    })
}

/// Begin the manager call in the wall edit unless pending outputs must run
/// first. In either case CNTQ observes the queues after PMRQ delivery, and
/// the query itself drops only after the last world borrow has ended.
pub(super) fn schedule_wall(
    owner: &dyn crate::world::game_hooks::GameWorld,
    prepare: impl FnOnce(&mut crate::World) -> Option<(super::cm_capture::Query, Option<bool>)>,
    sim_world: &mut crate::World,
) {
    use super::cm_capture::Query;
    use super::pm::{call_then, consume_call, PathCall};
    use std::ops::ControlFlow::{Break, Continue};

    fn finish(world: &crate::World, mut query: Query) -> Query {
        if query.on() {
            if let Some(r) = order_terrain(world) {
                query.state_in(world, r);
            }
        }
        query
    }
    let mut pending = None;
    let query = consume_call(
        owner,
        |world| {
            let Some((query, now)) = prepare(world) else { return Break(None) };
            let Some(now) = now else { return Break(Some(query)) };
            let call = PathCall::SetRegionUpdates { on: true, now };
            if world.has_outputs() {
                pending = Some(call);
                return Break(Some(query));
            }
            Continue((Some((call, ())), query))
        },
        |world, _, query| Some(finish(world, query)),
        sim_world,
    );
    if let (Some(call), Some(query)) = (pending, query) {
        drop(call_then(owner, |_| (call, ()), |world, _| finish(world, query), sim_world));
    }
}

#[cfg(not(test))]
mod game {
    use super::*;
    use crate::astar::cm_capture::{Kind, Query};
    use crate::units::uu_ffi::footprint_note;
    use crate::world::{game_hooks::GameWorld, UnitView};

    /// End the outer CNTQ only after any footprint and planet edits finish.
    pub(crate) fn can_get_to_in(world: &mut crate::World, unit: Option<UnitHandle>, to: (i32, i32)) -> bool {
        let input = ReachInput::read(world, unit).expect("a live unit");
        let mut query = Query::in_world(world, Kind::CanGetTo);
        query.i(i64::from(input.id));
        query.tile(i64::from(to.0), i64::from(to.1));
        let result = match input.decide(world, to) {
            ReachDecision::Done(value) => value,
            ReachDecision::AssignPlanet(complex) => assign_and_check(world, complex, to),
            ReachDecision::Footprint { unit, kind } => {
                let mut tiles = Vec::new();
                // Commit UUTL before the nested region queries.
                drop(footprint_note(world, UnitHandle::opt_u64(unit), &mut tiles));
                footprint_matches(world, &tiles, to, kind)
            }
        };
        query.i(i64::from(result));
        result
    }

    /// `CanGetTo(unit, x, y)` with its CNTQ record.
    pub fn can_get_to_unit(world: &mut crate::World, unit: Option<UnitHandle>, x: i32, y: i32) -> bool {
        can_get_to_in(world, unit, (x, y))
    }

    /// `EEAIContinentManager::UpdateWallUnit(unit, now)` with its CNTQ record (kind 24, the unit's id, `now`, the
    /// manager's state after): a finished blocking unit's or gate's footprint tiles queued for a sector rebuild and
    /// the path manager told (`SetRegionUpdates(true, now)`); nothing while the manager clears, before it has areas or
    /// without a map, nor for a foundation.
    ///
    /// # Safety
    /// `unit` a live complex unit.
    pub fn update_wall_unit(
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: Option<UnitHandle>,
        now: bool,
        sim_world: &mut crate::World,
    ) {
        update_wall(owner, unit, crate::units::player_units::WallUpdate::Explicit(now), sim_world);
    }

    pub(crate) fn update_wall(
        owner: &dyn GameWorld,
        unit: Option<UnitHandle>,
        request: crate::units::player_units::WallUpdate,
        sim_world: &mut crate::World,
    ) {
        schedule_wall(
            owner,
            |world| {
                let now = request.timing(world, UnitHandle::opt_u64(unit))?;
                let u = UnitView::from_world_handle(world, unit);
                let id = u.as_ref().map_or(-1, |u| i64::from(u.id()));
                let ready = world.map().is_some()
                    && order_terrain(world).is_some_and(|r| !r.clearing && !r.tables().areas.is_empty());
                let blocks = u.is_some_and(|u| {
                    !(u.is_complex() && u.complex_fields().mIsFoundation)
                        && u.class_in(world)
                            .is_some_and(|c| c.blocks_tile() || c.category() == crate::astar::world_view::CATEGORY_GATE)
                });
                let mut q = Query::in_world(world, Kind::UpdateWallUnit);
                q.i(id);
                q.i(now as i64);
                if !ready || !blocks {
                    if q.on() {
                        if let Some(r) = order_terrain(world) {
                            q.state_in(world, r);
                        }
                    }
                    return Some((q, None));
                }
                let mut tiles = Vec::new();
                let note = footprint_note(world, UnitHandle::opt_u64(unit), &mut tiles);
                let points: Vec<_> =
                    tiles.into_iter().map(|[x, y]| crate::astar::hull::EeHullPoint::new(x, y)).collect();
                drop(note);
                crate::astar::cm_passes::queue_wall_tiles(world, &points);
                Some((q, Some(now)))
            },
            sim_world,
        );
    }
}

#[cfg(not(test))]
pub use game::*;

#[cfg(test)]
#[path = "cm_unit_tests.rs"]
mod tests;

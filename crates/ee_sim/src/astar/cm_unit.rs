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
pub const TYPE_AIRPORT: u64 = 0x42;
/// `kAIPathNonSpace`: the region id kind of the land and water tiles
pub const PATH_NON_SPACE: i32 = 4;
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

use crate::astar::continent_grid::TilePoint;
use crate::astar::world_view::RegisteredManager;

/// Only assigning a missing planet or recording a footprint requires
/// leaving the initial World read. All other routes finish in that read.
#[derive(Debug, PartialEq, Eq)]
enum ReachDecision {
    Done(bool),
    AssignPlanet(u64),
    Footprint { unit: u64, kind: i32 },
}

fn region_at(world: &crate::World, (x, y): (i32, i32), kind: i32) -> u16 {
    RegionGrid::in_world(world).map_or(0, |grid| grid.region((x, y), kind))
}

fn region_matches(world: &crate::World, id: u16, to: (i32, i32), kind: i32) -> bool {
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
    complex: u64,
    complex_tile: (i32, i32),
    planet: u16,
    space_map: bool,
}

impl ReachInput {
    fn decide(&self, world: &crate::World, to: (i32, i32)) -> ReachDecision {
        use ReachDecision::{AssignPlanet, Done, Footprint};
        let Some(manager) = RegisteredManager::in_world(world).record() else { return Done(false) };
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
            let kind = if domains & MOVEMENT_SEA != 0 {
                super::cm_query::PATH_WATER_BODY
            } else {
                super::cm_query::PATH_SPACE_REGION
            };
            return Footprint { unit: self.complex, kind };
        }
        if domains & MOVEMENT_AIR == 0 && unit_type != TYPE_AIRPORT {
            return Done(false);
        }
        if !self.space_map || !blocked {
            return Done(true);
        }
        let id = if domains & MOVEMENT_AIR == 0 {
            region_at(world, self.complex_tile, PATH_NON_SPACE)
        } else if self.planet != 0 {
            self.planet
        } else {
            return AssignPlanet(self.complex);
        };
        Done(region_matches(world, id, to, PATH_NON_SPACE))
    }

    fn read(world: &crate::World, unit: u64) -> Option<Self> {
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
            complex: complex.map_or(0, |c| c.handle()),
            complex_tile: complex.map_or((0, 0), tile),
            planet: complex.filter(|c| c.is_complex()).map_or(0, |c| c.complex_fields().mPlanetID),
            space_map: world.map().is_some_and(|m| m.terrain.is_space_map()),
        })
    }
}

fn connection_flags(world: &crate::World, unit: u64) -> (i64, i32) {
    let Some(u) = crate::world::UnitView::from_world_handle(world, unit) else { return (-1, 0) };
    let flags = u.class_in(world).map_or(0, |c| {
        crate::units::cls_answers::passable_flags(
            &c.unit_class().fields,
            u.stats().as_ref().map(|s| &s.upgrade().fields),
        )
    });
    (i64::from(u.id()), flags)
}

/// The source and destination of a region query must use the same grid.
/// A utility note or random draw can replace the manager between queries.
pub(crate) struct RegionGrid<'w> {
    world: &'w crate::World,
    manager: &'w super::cm::EeAStarCmRecord,
}

impl<'w> RegionGrid<'w> {
    pub(crate) fn in_world(world: &'w crate::World) -> Option<Self> {
        Some(Self { world, manager: RegisteredManager::in_world(world).record()? })
    }

    pub(crate) fn dimensions(&self) -> (u32, u32) {
        (self.manager.width, self.manager.height)
    }

    pub(crate) fn region(&self, (x, y): (i32, i32), kind: i32) -> u16 {
        self.manager.region_id_in(self.world, TilePoint { x, y }, kind)
    }

    /// Record all tiles, including those after the first non-zero region.
    fn footprint(&self, tiles: &[[i32; 2]], kind: i32) -> u16 {
        first_region(tiles.iter().map(|&[x, y]| self.region((x, y), kind)))
    }
}

pub(crate) fn footprint_region_in(world: &crate::World, tiles: &[[i32; 2]], kind: i32) -> u16 {
    RegionGrid::in_world(world).map_or(0, |grid| grid.footprint(tiles, kind))
}

fn footprint_matches(world: &crate::World, tiles: &[[i32; 2]], to: (i32, i32), kind: i32) -> bool {
    let Some(grid) = RegionGrid::in_world(world) else { return false };
    let id = grid.footprint(tiles, kind);
    id != 0 && id == grid.region(to, kind)
}

fn assign_and_check(world: &mut crate::World, unit: u64, to: (i32, i32)) -> bool {
    let planet = world
        .units()
        .id_of_handle(unit)
        .and_then(|id| crate::units::uu_cloak::assign_planet(world, id))
        .expect("live aircraft");
    region_matches(world, planet, to, PATH_NON_SPACE)
}

#[cfg(not(test))]
mod game {
    use super::*;
    use crate::astar::cm_capture::{Kind, Query};
    use crate::units::{step::UnitStep, uu_ffi::footprint_note, uu_note::Note};
    use crate::world::{game_hooks::GameWorld, UnitView};

    pub(crate) enum Destination {
        Tile(i32, i32),
        Unit(u64),
    }

    enum ReachResult {
        Done(bool),
        Planet(u64),
        Recorded { tiles: Vec<[i32; 2]>, kind: i32, note: Note<'static> },
    }

    /// Read-only callers can finish ordinary and unrecorded footprint checks
    /// immediately. Keep the outer CNTQ open across any utility writer.
    pub(crate) struct ReachCheck {
        result: ReachResult,
        to: (i32, i32),
        query: Query,
    }
    impl ReachCheck {
        pub(crate) fn read(world: &crate::World, unit: u64, to: (i32, i32)) -> Self {
            let input = ReachInput::read(world, unit).expect("a live unit");
            let query = Query::in_world(world, Kind::CanGetTo);
            query.i(i64::from(input.id));
            query.tile(i64::from(to.0), i64::from(to.1));
            let result = match input.decide(world, to) {
                ReachDecision::Done(result) => ReachResult::Done(result),
                ReachDecision::AssignPlanet(unit) => ReachResult::Planet(unit),
                ReachDecision::Footprint { unit, kind } => {
                    let mut tiles = Vec::new();
                    let note = footprint_note(world, unit, &mut tiles);
                    if note.on() {
                        ReachResult::Recorded { tiles, kind, note }
                    } else {
                        ReachResult::Done(footprint_matches(world, &tiles, to, kind))
                    }
                }
            };
            Self { result, to, query }
        }

        pub(crate) fn finish(self, owner: &dyn GameWorld) -> bool {
            let Self { result, to, query } = self;
            let result = match result {
                ReachResult::Done(value) => value,
                ReachResult::Planet(unit) => {
                    UnitStep::for_owner(owner, unit, |step| assign_and_check(step.world, unit, to))
                }
                ReachResult::Recorded { tiles, kind, note } => {
                    drop(note);
                    crate::astar::cm_passes::RegionOwner(owner)
                        .inspect(|world| footprint_matches(world, &tiles, to, kind))
                }
            };
            query.i(result as i64);
            result
        }
    }

    /// A vanished target does not emit a CNTQ record. Assign the planet
    /// in the same edit that determined the complex unit needs one.
    pub(crate) fn can_get_to_unit_safe(owner: &dyn GameWorld, unit: u64, destination: Destination) -> bool {
        let check = UnitStep::for_owner(owner, unit, |step| {
            let world = step.world;
            let tile = match destination {
                Destination::Tile(x, y) => (x, y),
                Destination::Unit(target) => {
                    let target = world.units().get_by_handle(target)?;
                    (target.rts.mTileX, target.rts.mTileY)
                }
            };
            let mut check = ReachCheck::read(world, unit, tile);
            if let ReachResult::Planet(complex) = check.result {
                check.result = ReachResult::Done(assign_and_check(world, complex, tile));
            }
            Some(check)
        });
        check.is_some_and(|check| check.finish(owner))
    }

    /// `CanGetTo(unit, x, y)` with its CNTQ record.
    pub fn can_get_to_unit(owner: &dyn GameWorld, unit: u64, x: i32, y: i32) -> bool {
        can_get_to_unit_safe(owner, unit, Destination::Tile(x, y))
    }

    /// `EEAIContinentManager::UpdateWallUnit(unit, now)` with its CNTQ record (kind 24, the unit's id, `now`, the
    /// manager's state after): a finished blocking unit's or gate's footprint tiles queued for a sector rebuild and
    /// the path manager told (`SetRegionUpdates(true, now)`); nothing while the manager clears, before it has areas or
    /// without a map, nor for a foundation.
    ///
    /// # Safety
    /// `unit` a live complex unit.
    pub fn update_wall_unit(owner: &dyn crate::world::game_hooks::GameWorld, unit: u64, now: bool) {
        enum Wall {
            Skip,
            Queued,
            Recorded(Note<'static>, Vec<crate::astar::hull::EeHullPoint>),
        }
        let (q, wall) = UnitStep::for_owner(owner, unit, |step| {
            let world = step.world;
            let u = UnitView::from_world_handle(world, unit);
            let id = u.as_ref().map_or(-1, |u| i64::from(u.id()));
            let ready = world.map().is_some()
                && RegisteredManager::in_world(world)
                    .record()
                    .is_some_and(|r| !r.clearing && !r.tables().areas.is_empty());
            let blocks = u.is_some_and(|u| {
                !(u.is_complex() && u.complex_fields().mIsFoundation)
                    && u.class_in(world)
                        .is_some_and(|c| c.blocks_tile() || c.category() == crate::astar::world_view::CATEGORY_GATE)
            });
            let q = Query::in_world(world, Kind::UpdateWallUnit);
            q.i(id);
            q.i(now as i64);
            if !ready || !blocks {
                if q.on() {
                    if let Some(r) = RegisteredManager::in_world(world).record() {
                        q.state_in(world, r);
                    }
                }
                return (q, Wall::Skip);
            }
            let mut tiles = Vec::new();
            let note = footprint_note(world, unit, &mut tiles);
            let points: Vec<_> = tiles.into_iter().map(|[x, y]| crate::astar::hull::EeHullPoint::new(x, y)).collect();
            let wall = if note.on() {
                Wall::Recorded(note, points)
            } else {
                crate::astar::cm_passes::queue_wall_tiles(world, &points);
                Wall::Queued
            };
            (q, wall)
        });
        match wall {
            Wall::Skip => return,
            Wall::Queued => {}
            Wall::Recorded(note, points) => {
                drop(note);
                UnitStep::for_owner(owner, unit, |step| crate::astar::cm_passes::queue_wall_tiles(step.world, &points));
            }
        }
        let update = crate::astar::pm::PathCall::SetRegionUpdates { on: true, now };
        if q.on() {
            crate::astar::pm::call_then(
                owner,
                |_| (update, ()),
                |world, _| {
                    if let Some(r) = RegisteredManager::in_world(world).record() {
                        q.state_in(world, r);
                    }
                },
            );
        } else {
            crate::astar::pm::call(owner, update);
        }
    }

    /// `AreConnectedForUnit` with the unit's passable flags and its CNTQ record.
    pub(crate) fn connected_for_unit_in(world: &crate::World, unit: u64, first: u64, second: u64) -> bool {
        let (id, flags) = connection_flags(world, unit);
        let q = Query::in_world(world, Kind::ConnectedForUnit);
        q.i(id);
        q.area_in(world, first);
        q.area_in(world, second);
        let result = crate::astar::cm_query::are_connected(world.areas(), first, second, flags);
        q.i(result as i64);
        result
    }
}

#[cfg(not(test))]
pub use game::*;

#[cfg(test)]
#[path = "cm_unit_tests.rs"]
mod tests;

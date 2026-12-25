//! The continent manager's build passes whole (was EEAIContinentManager.cpp and EEAIChokePoint.cpp): the
//! continents and their grid (`CreateContinents`), the hills, the path areas, forests, path sectors and sub sectors
//! with their links (`CreatePathAreas`, `CreatePathSectors`, `LinkSubSectorGrid`), the region ids
//! (`CreatePathAreaKind`), the choke points (`EEAIBuildChokePoints`, `PruneChokePoints`), the scenario areas, the
//! continental chains, `Clear`, `BuildRegions`, `Reset` and the sector rebuild (`Rebuild`, `RelinkSubSectors`).
//!
//! Each pass drives the fills (flood.rs) over the world view (world_view.rs) as the C++ did, makes the objects
//! (objects.rs) and files them in the record. The queries the passes made through the manager's public members
//! (`GetPathAreaAt`, `GetForestAt`, `RepairPathArea`) are the queries with their CNTQ records (cm_queries.rs). Each
//! fill borrows the current pass grid until it returns.
//!
//! RUST_PLAN 2.1: the C++'s loops (from the last tile, x outer), its maps by id (`BTreeMap`), its set of path areas
//! (`BTreeSet` of the ids, in the order the areas were made), its f32 sums.

#![allow(clippy::unnecessary_cast)] // c_long is i32 on Windows, i64 on LP64

mod chains;
mod chokes;
mod jobs;
mod land;
mod path_areas;
mod sectors;

use crate::astar::kinds::{AreaType, ContinentCategory, TileKind};
use crate::game_ids::ResourceType;
use crate::game_ids::TerrainType;
use crate::unit_ids::EEUnitCategory;
use ee_data::known;
use std::collections::{BTreeMap, BTreeSet};

use std::sync::Arc;

use crate::astar::area_ops;
use crate::astar::cm::{EeAStarCmGrid, EeAStarCmRecord, EeAStarCmTable};
use crate::astar::cm_io;
use crate::astar::cm_queries;
use crate::astar::cm_query::PathRegion;
use crate::astar::continent::EeAStarContinentList;
use crate::astar::continent_grid::{self, TilePoint};
use crate::astar::flood::{self, ChainGraph, EeAStarFlood, EeAStarFloodKind, EeAStarFloodState};
use crate::astar::graph::Obj;
use crate::astar::hull::EeHullPoint;
use crate::astar::manager::{self, EeScenarioArea, PruneHost};
use crate::astar::objects::{self, AreaPayload};
use crate::astar::path_area_kind::{EeMapEdges, EePathAreaIDs};
use crate::astar::search_note::{CaptureRun, TAG_TILE_RUN};
use crate::astar::storage::AStarRect;
use crate::astar::tile_kind::EeTileUnit;
use crate::astar::world_view::EeAStarWorldView;
use crate::ids::{AreaHandle, AreaRef, MapHandle, UnitHandle};
use crate::world::{TileView, UnitView};

use chains::{ContinentChains, Rectangles};
#[cfg(test)]
use chokes::{choke_forest, choke_tile_info};
use chokes::{ChokeGeometry, ChokeScan};
#[cfg(test)]
use jobs::{Output, RepairResult, Stage};
pub use jobs::{RegionJob, RegionOutput};
pub(super) use jobs::{Repair, RepairOutput};
use land::{Landform, TerrainRows, TerrainScan};
#[cfg(test)]
use path_areas::PathGeometry;
use path_areas::{center_point, KindScan, PathAreaFill, RegionCapture, RegionScan, ScanCapture};
pub(super) use sectors::sector_rect_in;
use sectors::SectorScan;

/// "CNTB", "CNTR"
const CNTB: u32 = 0x4254_4e43;
const CNTR: u32 = 0x5254_4e43;

/// Only town and herd edits still hold the owner across callbacks.
#[derive(Clone, Copy)]
// The game build only borrows the owner for the edit's length; the tests read it.
pub(super) struct RegionOwner<'a>(#[allow(dead_code)] pub(super) &'a dyn crate::world::game_hooks::GameWorld);

impl RegionOwner<'_> {
    #[track_caller]
    pub(super) fn update<R>(self, edit: impl FnOnce(&mut crate::World) -> R, sim_world: &mut crate::World) -> R {
        edit(sim_world)
    }
}

/// Capture the pass geometry, never a map reference across a fill or capture.
/// The caller's handle enables the callbacks. The RTS header chooses the map,
/// which may be older than the most recently installed map during loading.
struct Pass {
    recording: std::sync::Arc<crate::app::capture::Recording>,
    handle: Option<MapHandle>,
    published: Option<MapHandle>,
    size: i32,
    region: i32,
    keep_continent_ids: bool,
    edges: EeMapEdges,
    step: f32,
}

#[derive(Clone, Copy)]
struct Terrain {
    kind: TerrainType,
    height: f32,
}

impl Pass {
    fn tile_in<'w>(&self, world: &'w crate::World, x: i32, y: i32) -> Option<TileView<'w>> {
        let map = world.map_by_handle(self.published)?;
        map.tile(i64::from(x), i64::from(y)).map(TileView::from_tile)
    }

    fn row_in(&self, world: &crate::World, x: i32, row: &mut Vec<Option<Terrain>>) {
        row.clear();
        let map = world.map_by_handle(self.published);
        row.extend((0..self.size).map(|y| {
            let tile = map?.tile(i64::from(x), i64::from(y))?;
            Some(Terrain { kind: tile.terrain_type(), height: tile.height() })
        }));
    }
}

/// A fill and its view (`EEAIAStarView` of the pass's map).
struct Fill {
    f: Box<EeAStarFlood>,
    view: EeAStarWorldView,
}

impl Fill {
    fn new(kind: EeAStarFloodKind, p: &Pass) -> Self {
        let f = Box::new(EeAStarFlood::new(kind, p.size));
        let view = EeAStarWorldView {
            map: p.handle,
            quiet: false,
            notes: crate::astar::search_note::Notes::new(p.recording.clone()),
            ..Default::default()
        };
        Fill { f, view }
    }
    fn state_ref(&self) -> &EeAStarFloodState {
        self.f.state()
    }
    fn state(&mut self) -> &mut EeAStarFloodState {
        self.f.state_mut()
    }
    fn init(&mut self, w: i32, h: i32) {
        self.f.init(w, h)
    }
    fn id(&self, x: i32, y: i32) -> u32 {
        self.f.id_at(x, y)
    }
    fn corners(&mut self, on: bool) {
        self.f.set_check_corners(on)
    }
    fn run_in(
        &mut self,
        world: &crate::World,
        cm: &Cm,
        start: (i32, i32),
        size: i32,
        sector: Option<AreaHandle>,
    ) -> CaptureRun {
        self.f.run_in(start, (size, size), self.view.bind_grid(world, cm.rec()), sector)
    }
    fn collect(&mut self, id: u32) -> Vec<TilePoint> {
        self.f.collect(id);
        self.f.tiles().to_vec()
    }
    fn finish(&mut self, bounds: Option<AStarRect>) {
        self.f.finish(bounds)
    }
}

// ---- world-owned terrain and region edits

/// A region pass owns the grid between yields. Retained terrain snapshots
/// are immutable and detach only on the first write.
struct Cm(Arc<EeAStarCmRecord>);

enum Grid {
    Live,
    Standalone,
}

impl Grid {
    fn slot<'w>(&self, world: &'w mut crate::World) -> &'w mut Option<Arc<EeAStarCmRecord>> {
        match self {
            Grid::Live => &mut world.continent_record,
            Grid::Standalone => &mut world.path_manager.as_mut().expect("installed paths").terrain,
        }
    }

    fn edit<R>(self, world: &mut crate::World, edit: impl FnOnce(&mut crate::World, &mut Cm) -> R) -> Option<R> {
        let mut cm = Cm(self.slot(world).take()?);
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| edit(world, &mut cm)));
        *self.slot(world) = Some(cm.0);
        match result {
            Ok(value) => Some(value),
            Err(panic) => std::panic::resume_unwind(panic),
        }
    }
}

/// Apply saved tables and serials in the same edit. Report diagnostics
/// after the borrow ends so an observer sees the finished grid.
pub fn restore_regions(world: &mut crate::World, block: &[u8]) -> Option<Vec<String>> {
    Grid::Live.edit(world, |world, cm| {
        let record = cm.rec_mut();
        let restored = record.restore_loaded_in(world, block)?;
        Some(record.apply_region_restore(restored))
    })?
}

pub fn register_rebuilt_areas(world: &mut crate::World) {
    Grid::Live.edit(world, |world, cm| cm.rec_mut().register_rebuilt_areas(world)).expect("live continent manager");
}

pub fn shutdown(world: &mut crate::World) {
    let _ = Grid::Live.edit(world, |world, cm| cm.rec_mut().shutdown(world.areas_mut()));
}

/// Publish a restored town or herd under a fresh serial before its owner
/// adds it to the player list. No area borrow spans table insertion.
pub(crate) fn register_player_area(world: &mut crate::World, area: AreaRef) {
    Cm::edit_terrain(world, |world, cm| {
        let serial = cm.new_serial();
        objects::restore_serial(world, area, Some(serial)).expect("live town or herd");
        cm.rec_mut().tables_mut().add_area(serial, area);
    })
    .expect("installed continent manager");
}

impl Cm {
    fn edit_terrain<R>(world: &mut crate::World, edit: impl FnOnce(&mut crate::World, &mut Cm) -> R) -> Option<R> {
        let grid = if crate::units::rec::standalone_orders(world)
            && world.path_manager.as_ref().is_some_and(|manager| manager.terrain.is_some())
        {
            Grid::Standalone
        } else {
            Grid::Live
        };
        grid.edit(world, edit)
    }

    fn rec(&self) -> &EeAStarCmRecord {
        &self.0
    }

    fn rec_mut(&mut self) -> &mut EeAStarCmRecord {
        Arc::make_mut(&mut self.0)
    }

    fn resize(&mut self, t: EeAStarCmTable, n: usize) {
        self.rec_mut().tables_mut().tables[t as usize].resize(n, None);
    }

    fn set(&mut self, t: EeAStarCmTable, id: usize, h: Option<AreaHandle>) {
        if let Some(slot) = self.rec_mut().tables_mut().tables[t as usize].get_mut(id) {
            *slot = h;
        }
    }

    fn at(&mut self, t: EeAStarCmTable, id: usize) -> Option<AreaHandle> {
        self.rec().table_at(t, id)
    }

    /// Register filled areas in ascending ID order, preserving their original
    /// serial assignment and the insertion order in each continent's list.
    fn register_areas(
        &mut self,
        store: &mut objects::AreaTable,
        areas: BTreeMap<u16, (AreaHandle, u16)>,
        table: EeAStarCmTable,
        list: EeAStarContinentList,
    ) {
        for (id, (handle, continent)) in areas {
            let serial = self.new_serial();
            let Some(base) = store.payload_mut(handle).and_then(AreaPayload::area_base_mut) else { continue };
            base.area.serial = serial;
            self.set(table, id as usize, Some(handle));
            let c = self.at(EeAStarCmTable::Continents, continent as usize);
            if let Some(c) = store.continent_mut(c) {
                c.rec.lists_mut().add_id(list, id);
            }
            self.rec_mut().tables_mut().add_area(serial, handle);
        }
    }

    fn new_serial(&mut self) -> u32 {
        self.rec_mut().next_area_serial()
    }
}

/// `Create(tiles)` of an area of the manager's kinds, then `UpdateBounds(gWorld.mInfluenceTable)`.
fn create_area(base: &mut objects::EeAStarAreaObj, area_type: AreaType, tiles: &[TilePoint], p: &Pass) -> AStarRect {
    let area = &mut base.area;
    area.area_type = Some(area_type);
    base.tiles.set.create(tiles);
    area_ops::update_hull_captured(&p.recording, area, &base.tiles, p.region);
    area.update_bounds(p.region);
    let b = area.hull_bounds;
    AStarRect { bottom: b.bottom as i32, left: b.left as i32, right: b.right as i32, top: b.top as i32 }
}

/// `EEAITileUnits`: the units of a map tile, in its list's order.
pub(crate) fn tile_units_in(world: &crate::World, tl: &TileView<'_>) -> Vec<EeTileUnit> {
    tl.units_in(world).flatten().map(|u| tile_unit(world, &u)).collect()
}

fn tile_unit(world: &crate::World, u: &UnitView<'_>) -> EeTileUnit {
    let c = u.class_in(world);
    let unit_type = c.map(|c| c.unit_type()).unwrap_or_default();
    EeTileUnit {
        wood: c.is_some_and(|c| c.unit_class().fields.resource_type == ResourceType::WOOD),
        has_amount: u.resource_amount() > 0,
        blocks: c.is_some_and(|c| c.blocks_tile()),
        gate: c.is_some_and(|c| c.category() == EEUnitCategory::kUnitCategoryGate),
        wall: c.is_some_and(|c| c.wall()),
        foundation: u.is_complex() && u.complex_fields().is_foundation,
        alive: u.hit_points() > 0,
        dock: unit_type == known::unit::B_DOCK || unit_type == known::unit::B_NAVY_YARD,
        space_dock: unit_type == known::unit::B_SPACE_DOCK
            || unit_type == known::unit::B_SPACE_TURRET
            || unit_type == known::unit::W_ORBITAL_SPACE_STATION,
        id: u.id() as i32,
    }
}

// ---- the deletes and the whole passes

impl EeAStarCmRecord {
    fn delete_continents(&mut self, areas: &mut objects::AreaTable) {
        cm_io::delete_table(areas, self, EeAStarCmTable::Continents);
        self.num_land_tiles = 0;
        self.num_water_tiles = 0;
        self.num_space_tiles = 0;
    }

    fn delete_path_sectors(&mut self, areas: &mut objects::AreaTable) {
        cm_io::delete_table(areas, self, EeAStarCmTable::PathSectors);
        self.sectors_deleted();
    }

    /// `Reset()`: every object deleted, the tables, lists and counters emptied (not the grids).
    fn reset(&mut self, areas: &mut objects::AreaTable) {
        self.tables_mut().sector_tiles.clear();
        for t in [EeAStarCmTable::ChokePoints, EeAStarCmTable::Forests, EeAStarCmTable::Hills] {
            cm_io::delete_table(areas, self, t);
        }
        self.delete_continents(areas);
        cm_io::delete_table(areas, self, EeAStarCmTable::RectangleAreas);
        cm_io::delete_table(areas, self, EeAStarCmTable::PathAreas);
        self.delete_path_sectors(areas);
        self.tables_mut().tables[EeAStarCmTable::PathSubSectors as usize].clear();
        self.reset_tables();
    }

    fn free_grids(&mut self) {
        for g in [
            EeAStarCmGrid::TileFlags,
            EeAStarCmGrid::ContinentIds,
            EeAStarCmGrid::TileValues,
            EeAStarCmGrid::SubSectorIds,
        ] {
            self.set_grid(g, None);
        }
    }

    /// `Shutdown()` of the manager: `Reset`, then the four grids freed.
    pub fn shutdown(&mut self, areas: &mut objects::AreaTable) {
        self.reset(areas);
        self.free_grids();
    }

    /// `AddSectorTiles(tiles)`: sorted and unique, then each (from the last) queued under its path sector's id.
    pub fn add_sector_tiles_in(&mut self, areas: &objects::AreaTable, tiles: &[EeHullPoint]) {
        let mut list = tiles.to_vec();
        list.sort_by(crate::astar::cm::point_cmp);
        list.dedup();
        for &t in list.iter().rev() {
            let s = self.sector_at(t.x, t.y);
            if let Some(id) = areas.sector(s).map(|sec| sec.id) {
                self.tables_mut().add_sector_tile(id, t);
            }
        }
    }
}

/// Queue the wall footprint using its own world's sector table before
/// notifying the path manager outside the edit.
pub(super) fn queue_wall_tiles(world: &mut crate::World, tiles: &[EeHullPoint]) {
    Cm::edit_terrain(world, |world, cm| cm.rec_mut().add_sector_tiles_in(world.areas(), tiles))
        .expect("live continent manager");
}

fn pass_in(owner: &crate::World, map: Option<MapHandle>) -> Option<Pass> {
    map?;
    let world = crate::world::WorldView::from_world(owner);
    let published = match &world {
        Some(view) => view.map_handle(),
        None if crate::units::rec::standalone_orders(owner) => map,
        None => return None,
    };
    let m = owner.map_by_handle(published)?;
    let r = &m.rts;
    let region = crate::cp::influence::EeCpInfluence::region_size_in(owner);
    let keep_continent_ids =
        r.l195610 >= 0x4b || world.is_none_or(|view| view.num_players() >= 5 || view.population_limit() >= 1000);
    Some(Pass {
        recording: owner.shared.recording.clone(),
        handle: map,
        published,
        size: m.size() as i32,
        region,
        keep_continent_ids,
        edges: EeMapEdges { sum_low: r.l195608 as i32, half: r.l195610 as i32, sum_high: r.l19560c as i32 },
        step: r.f1955f4,
    })
}

/// Remove a town or herd from the continent manager before erasing its list entry.
pub(crate) fn unregister_player_area(world: &mut crate::World, area: AreaRef) {
    Cm::edit_terrain(world, |world, cm| cm.rec_mut().remove_object_area_in(world, area))
        .expect("installed continent manager");
}

/// Update the installed forest after the departing tree has stopped supplying wood.
pub(crate) fn remove_player_forest_tile(world: &mut crate::World, unit: Option<UnitHandle>) {
    Cm::edit_terrain(world, |world, cm| cm_queries::remove_forest_tile(world, cm.rec_mut(), unit))
        .expect("installed continent manager");
}

#[cfg(test)]
#[path = "cm_passes_tests.rs"]
mod tests;

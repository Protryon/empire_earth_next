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

use crate::astar::kinds::{AreaType, ContinentCategory, TileKind};
use crate::game_ids::ResourceType;
use crate::game_ids::TerrainType;
use crate::unit_ids::EEUnitCategory;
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

const TYPE_DOCK: u64 = ee_data::known::unit::B_DOCK as u64;
const TYPE_NAVY_YARD: u64 = ee_data::known::unit::B_NAVY_YARD as u64;
const TYPE_SPACE_DOCK: u64 = ee_data::known::unit::B_SPACE_DOCK as u64;
const TYPE_SPACE_TURRET: u64 = ee_data::known::unit::B_SPACE_TURRET as u64;
const TYPE_ORBITAL_STATION: u64 = ee_data::known::unit::W_ORBITAL_SPACE_STATION as u64;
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
    fn new(kind: EeAStarFloodKind, machine: i32, p: &Pass) -> Self {
        let f = Box::new(EeAStarFlood::new(kind, machine, p.size));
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
    let unit_type = c.map_or(0, |c| c.unit_type());
    EeTileUnit {
        wood: c.is_some_and(|c| c.unit_class().fields.resource_type == ResourceType::WOOD),
        has_amount: u.resource_amount() > 0,
        blocks: c.is_some_and(|c| c.blocks_tile()),
        gate: c.is_some_and(|c| c.category() == EEUnitCategory::kUnitCategoryGate),
        wall: c.is_some_and(|c| c.wall()),
        foundation: u.is_complex() && u.complex_fields().is_foundation,
        alive: u.hit_points() > 0,
        dock: unit_type == TYPE_DOCK || unit_type == TYPE_NAVY_YARD,
        space_dock: unit_type == TYPE_SPACE_DOCK || unit_type == TYPE_SPACE_TURRET || unit_type == TYPE_ORBITAL_STATION,
        id: u.id() as i32,
    }
}

// ---- the continents

/// Keep a row stable across a capture writer. The next row must use the
/// published map as it stands *after* all fills in the current row.
struct TerrainRows {
    x: i32,
    y: Option<i32>,
    row: Vec<Option<Terrain>>,
}

impl TerrainRows {
    fn new(bounds: AStarRect) -> Self {
        Self { x: bounds.right, y: None, row: Vec::new() }
    }

    /// A rebuild can change bounds during a row. The new left edge applies
    /// at the next row test, but the top edge applies immediately.
    fn next(&mut self, world: &crate::World, p: &Pass, bounds: AStarRect) -> Option<(TilePoint, Option<Terrain>)> {
        loop {
            if self.y.is_none() {
                if self.x < bounds.left {
                    return None;
                }
                p.row_in(world, self.x, &mut self.row);
                self.y = Some(bounds.bottom);
            }
            let y = self.y.expect("started a terrain row");
            if y < bounds.top {
                self.x -= 1;
                self.y = None;
                continue;
            }
            self.y = Some(y - 1);
            return Some((TilePoint { x: self.x, y }, self.row.get(y as usize).copied().flatten()));
        }
    }
}

impl Pass {
    fn bounds(&self) -> AStarRect {
        AStarRect { right: self.size - 1, bottom: self.size - 1, ..Default::default() }
    }
}

enum Landform {
    Continent(Box<objects::EeAStarContinentObj>),
    Hill(Box<objects::EeAStarHillObj>),
}

struct TerrainScan {
    fill: Fill,
    rows: TerrainRows,
    continents: BTreeMap<u16, (AreaHandle, Option<ContinentCategory>, i32)>,
    categories: Option<Vec<Option<ContinentCategory>>>,
    hills: BTreeMap<u16, (AreaHandle, u16)>,
}

impl TerrainScan {
    fn new(p: &Pass) -> Self {
        let mut fill = Fill::new(EeAStarFloodKind::Continent, 6, p);
        fill.init(p.size, p.size);
        Self {
            fill,
            rows: TerrainRows::new(p.bounds()),
            continents: BTreeMap::new(),
            categories: None,
            hills: BTreeMap::new(),
        }
    }

    // Construct the hull only after ASRN has been emitted. A HULL writer
    // must see the previous objects, never the one under construction.
    fn geometry(&mut self, p: &Pass) -> (Landform, AStarRect) {
        let fill = &mut self.fill;
        let id = fill.state().next_id as u16;
        let tiles = fill.collect(u32::from(id));
        if self.categories.is_some() {
            let mut obj = Box::<objects::EeAStarHillObj>::default();
            obj.rec.id = id;
            obj.rec.continent_id = fill.state().hill.continent_id;
            let bounds = create_area(&mut obj.base, AreaType::Hill, &tiles, p);
            (Landform::Hill(obj), bounds)
        } else {
            let mut obj = Box::<objects::EeAStarContinentObj>::default();
            obj.rec.id = id;
            obj.rec.category = fill.state().continent.kind;
            let bounds = create_area(&mut obj.base, AreaType::Continent, &tiles, p);
            (Landform::Continent(obj), bounds)
        }
    }

    fn publish(&mut self, world: &mut crate::World, (area, bounds): (Landform, AStarRect)) {
        match area {
            Landform::Continent(obj) => {
                let (id, category, count) = (obj.rec.id, obj.rec.category, obj.base.tiles.set.size() as i32);
                let h = objects::publish_in(world, AreaPayload::Continent(obj));
                self.continents.insert(id, (h, category, count));
            }
            Landform::Hill(obj) => {
                let (id, continent) = (obj.rec.id, obj.rec.continent_id);
                let h = objects::publish_in(world, AreaPayload::Hill(obj));
                self.hills.insert(id, (h, continent));
            }
        }
        self.fill.finish(Some(bounds));
        self.fill.state().next_id += 1;
    }

    fn advance(&mut self, world: &mut crate::World, cm: &mut Cm, p: &Pass) -> Option<CaptureRun> {
        loop {
            while let Some((point, tile)) = self.rows.next(world, p, p.bounds()) {
                let TilePoint { x, y } = point;
                if let Some(categories) = &self.categories {
                    let id = cm.rec().continent_id_at_in(world, point);
                    if cm.rec().continent_of_id(id).is_none()
                        || matches!(
                            categories[id as usize],
                            Some(ContinentCategory::Water) | Some(ContinentCategory::Space)
                        )
                        || self.fill.id(x, y) != 0
                    {
                        continue;
                    }
                    let Some(tile) = tile else { continue };
                    let level = crate::astar::world_view::height_level(tile.height, p.step);
                    if tile.kind == TerrainType::CLIFF || level < 4 {
                        continue;
                    }
                } else {
                    if self.fill.id(x, y) != 0 {
                        continue;
                    }
                    let Some(tile) = tile else { continue };
                    self.fill.corners(crate::astar::path_area_kind::check_corners(
                        tile.kind,
                        TerrainType::CLIFF,
                        x,
                        y,
                        &p.edges,
                    ));
                }
                let run = self.fill.run_in(world, cm, (x, y), p.size, None);
                // HULL can be enabled even when ASRN is filtered out.
                if run.on() || p.recording.active() {
                    return Some(run);
                }
                let area = self.geometry(p);
                self.publish(world, area);
            }
            if self.categories.is_some() {
                cm.resize(EeAStarCmTable::Hills, self.fill.state_ref().next_id as usize);
                cm.register_areas(
                    world.areas_mut(),
                    std::mem::take(&mut self.hills),
                    EeAStarCmTable::Hills,
                    EeAStarContinentList::Hills,
                );
                return None;
            }
            self.categories = Some(cm.register_continents(world, p, &self.fill, std::mem::take(&mut self.continents)));
            self.fill = Fill::new(EeAStarFloodKind::Hill, 10, p);
            self.fill.init(p.size, p.size);
            self.fill.corners(false);
            self.rows = TerrainRows::new(p.bounds());
        }
    }
}

impl Cm {
    fn register_continents(
        &mut self,
        w: &mut crate::World,
        p: &Pass,
        fill: &Fill,
        continents: BTreeMap<u16, (AreaHandle, Option<ContinentCategory>, i32)>,
    ) -> Vec<Option<ContinentCategory>> {
        let mut categories = vec![None; fill.state_ref().next_id as usize];
        self.rec_mut().delete_continents(w.areas_mut());
        self.resize(EeAStarCmTable::Continents, categories.len());
        for (id, (h, category, n)) in continents {
            categories[id as usize] = category;
            let rec = self.rec_mut();
            match category {
                Some(ContinentCategory::Water) => rec.num_water_tiles += n,
                Some(ContinentCategory::Space) => rec.num_space_tiles += n,
                _ => rec.num_land_tiles += n,
            }
            let serial = self.new_serial();
            if let Some(c) = w.areas_mut().continent_mut(h) {
                c.base.area.serial = serial;
            }
            self.rec_mut().tables_mut().add_area(serial, h);
            self.set(EeAStarCmTable::Continents, id as usize, Some(h));
        }
        self.create_continent_grid(w, fill, p, &categories);
        categories
    }
}

impl Cm {
    /// `CreateContinentGrid(fill, map)`.
    fn create_continent_grid(
        &mut self,
        world: &mut crate::World,
        fill: &Fill,
        p: &Pass,
        categories: &[Option<ContinentCategory>],
    ) {
        let size = p.size as usize;
        {
            let rec = self.rec_mut();
            rec.width = p.size as u32;
            rec.height = p.size as u32;
            rec.set_grid(EeAStarCmGrid::ContinentIds, Some(size * size));
            rec.flags_width = fill.state_ref().next_id as i32;
            let w = rec.flags_width as usize;
            rec.set_grid(EeAStarCmGrid::TileFlags, Some(w * w));
        }
        let mut ids = vec![0u16; size * size];
        let mut kinds = vec![None; size * size];
        let mut terrain = vec![None; size * size];
        let mut row = Vec::new();
        for x in 0..p.size {
            p.row_in(world, x, &mut row);
            for y in 0..p.size {
                let i = x as usize * size + y as usize;
                ids[i] = fill.id(x, y) as u16;
                kinds[i] = ContinentCategory::from_id(u32::from(fill.f.extra_at(x, y)));
                terrain[i] = row[y as usize].map(|t| t.kind);
            }
        }
        let fill_tiles: Vec<crate::astar::continent_grid::FillTile> =
            ids.iter().zip(&kinds).map(|(&id, &kind)| crate::astar::continent_grid::FillTile { id, kind }).collect();
        let grid = crate::astar::continent_grid::create_continent_grid(
            p.size,
            &fill_tiles,
            &terrain,
            categories,
            categories.len() as i32,
        );
        self.rec_mut().apply_continent_grid(world.areas_mut(), grid);
    }
}

// ---- the path areas, forests and region ids

/// A path area fill's areas (`EEAIAStarPathAreaGoal`'s maps) and, in a kind pass, the map's path areas by tile.
struct PathAreaFill {
    fill: Fill,
    path_areas: BTreeMap<u16, (AreaHandle, u16)>,
    forests: BTreeMap<u16, (AreaHandle, u16)>,
    /// `x * size + y`
    areas: Vec<Option<AreaHandle>>,
    size: usize,
}

impl Cm {
    /// `EEAIAssignKindIDs`: the next kind id to every path area under the tiles and to their continents' lists.
    fn finish_kind(&mut self, world: &mut crate::World, pf: &mut PathAreaFill) {
        let next_id = pf.fill.state_ref().next_id as u32;
        let tiles = pf.fill.collect(next_id);
        let st = pf.fill.state();
        st.next_kind_id = st.next_kind_id.wrapping_add(1);
        let mode = st.path_area.mode;
        let kind_id = st.next_kind_id;
        let cm = self.rec();
        let store = world.areas_mut();
        // Keep deterministic AreaId slot order, independent of the transient handles.
        let mut ids = BTreeSet::new();
        for t in tiles.iter().rev() {
            let (x, y) = (t.x as u32 as usize, t.y as u32 as usize);
            if x < pf.size && y < pf.size {
                if let Some(id) = store.id_of(pf.areas[pf.size * x + y]) {
                    ids.insert(id);
                }
            }
        }
        for id in ids {
            let Some(area) = store.path_area_mut(id) else { continue };
            let (field, list) = match mode {
                Some(PathRegion::WaterBody) => (&mut area.rec.water_body, EeAStarContinentList::IdsBc),
                Some(PathRegion::Space) => (&mut area.rec.space_region, EeAStarContinentList::IdsDc),
                Some(PathRegion::LandMass) => (&mut area.rec.land_mass, EeAStarContinentList::IdsCc),
                _ => (&mut area.rec.surface_region, EeAStarContinentList::IdsEc),
            };
            *field = kind_id;
            let c = cm.table_at(EeAStarCmTable::Continents, area.rec.continent_id as usize);
            if let Some(continent) = store.continent_mut(c) {
                continent.rec.lists_mut().add_id(list, kind_id);
            }
        }
        pf.fill.finish(None);
    }
}

enum PathGeometry {
    Path(Box<objects::EeAStarPathAreaObj>),
    Forest(Box<objects::EeAStarForestObj>),
}

impl PathAreaFill {
    /// Hull capture may inspect the registered areas. A forest's path must
    /// already be published when its own hull is reported.
    fn geometry(&mut self, p: &Pass) -> PathGeometry {
        let next_id = self.fill.state_ref().next_id as u32;
        let tiles = self.fill.collect(next_id);
        let st = self.fill.state();
        debug_assert_eq!(st.path_area.mode, None);
        let id = st.next_id as u16;
        let mut obj = Box::<objects::EeAStarPathAreaObj>::default();
        let continent_id = st.path_area.continent_id;
        let kind = st.path_area.kind;
        obj.rec.id = id;
        obj.rec.continent_id = continent_id;
        obj.rec.kind = kind;
        create_area(&mut obj.base, AreaType::PathArea, &tiles, p);
        if kind == Some(TileKind::UnitObstacle) {
            obj.rec.unit_id = st.path_area.owner_id as i32;
        }
        PathGeometry::Path(obj)
    }

    fn forest_geometry(&self, p: &Pass) -> PathGeometry {
        let st = &self.fill.state_ref().path_area;
        let mut forest = Box::<objects::EeAStarForestObj>::default();
        let resources = st.resources;
        forest.rec.id = st.next_forest_id;
        forest.rec.continent_id = st.continent_id;
        create_area(&mut forest.base, AreaType::Forest, self.fill.f.tiles(), p);
        forest.rec.num_resources1 = resources[0] as i32;
        forest.rec.num_resources3 = resources[2] as i32;
        forest.rec.num_resources2 = resources[1] as i32;
        forest.rec.update_resource_kind();
        PathGeometry::Forest(forest)
    }

    /// A wooded path still needs its forest hull. Keep the fill's tiles
    /// alive until the forest is published, including across HULL writes.
    fn publish(&mut self, world: &mut crate::World, area: PathGeometry) -> bool {
        let st = self.fill.state();
        match area {
            PathGeometry::Path(obj) => {
                let (id, continent) = (obj.rec.id, obj.rec.continent_id);
                let h = objects::publish_in(world, AreaPayload::PathArea(obj));
                self.path_areas.insert(id, (h, continent));
                st.next_id += 1;
                if st.path_area.kind == Some(TileKind::Forest) {
                    return true;
                }
            }
            PathGeometry::Forest(obj) => {
                let (id, continent) = (obj.rec.id, obj.rec.continent_id);
                let h = objects::publish_in(world, AreaPayload::Forest(obj));
                self.forests.insert(id, (h, continent));
                st.path_area.next_forest_id = st.path_area.next_forest_id.wrapping_add(1);
            }
        }
        self.fill.finish(None);
        false
    }
}

enum ScanCapture {
    Lookup(super::cm_capture::Query),
    Flood(CaptureRun),
}

/// A lookup is committed before the next tile and a flood before its IDs.
/// The row remains stable even if a capture writer changes the map.
struct KindScan {
    kind: PathRegion,
    pf: PathAreaFill,
    lookups: std::ops::Range<i64>,
    starts: TerrainRows,
    publish: bool,
}

impl KindScan {
    fn new(p: &Pass, kind: PathRegion) -> Self {
        let size = p.size as usize;
        let mut pf = PathAreaFill {
            fill: Fill::new(EeAStarFloodKind::PathArea, 0xe, p),
            path_areas: BTreeMap::new(),
            forests: BTreeMap::new(),
            areas: vec![None; size * size],
            size,
        };

        pf.fill.init(p.size, p.size);
        pf.fill.corners(true);

        let side = i64::from(p.size.max(0));
        Self { kind, pf, lookups: 0..side * side, starts: TerrainRows::new(p.bounds()), publish: false }
    }
    fn advance(&mut self, world: &mut crate::World, cm: &mut Cm, p: &Pass) -> Option<ScanCapture> {
        let Self { kind, pf, lookups, starts, publish } = self;
        let size = pf.size;
        let edges = p.edges;
        for index in lookups.by_ref().rev() {
            let x = (index / i64::from(p.size)) as i32;
            let y = (index % i64::from(p.size)) as i32;
            let rec = cm.rec();
            if (x as u32) < rec.width && (y as u32) < rec.height && p.tile_in(world, x, y).is_some() {
                let (handle, query) = rec.area_query(world, cm_queries::CmArea::PathArea, TilePoint { x, y });
                pf.areas[x as usize * size + y as usize] = handle;
                if query.on() {
                    return Some(ScanCapture::Lookup(query));
                }
            }
        }

        if std::mem::take(publish) {
            cm.finish_kind(world, pf);
        }
        while let Some((TilePoint { x, y }, tile)) = starts.next(world, p, p.bounds()) {
            let Some(tl) = tile else { continue };
            let h = pf.areas[x as usize * size + y as usize];
            let ids = match world.areas().payload(h) {
                Some(AreaPayload::PathArea(area)) => {
                    let a = &area.rec;
                    EePathAreaIDs {
                        present: true,
                        kind: a.kind,
                        land_mass: a.land_mass,
                        water_body: a.water_body,
                        space_region: a.space_region,
                        surface_region: a.surface_region,
                    }
                }
                _ => EePathAreaIDs::default(),
            };
            let units = p.tile_in(world, x, y).map_or_else(Vec::new, |tile| tile_units_in(world, &tile));

            let terrain = tl.kind;
            if !crate::astar::path_area_kind::starts_fill(*kind, terrain, x, y, &edges, &ids, &units) {
                continue;
            }
            pf.fill.state().path_area.mode = Some(*kind);
            pf.fill.corners(crate::astar::path_area_kind::check_corners(terrain, TerrainType::new(3), x, y, &edges));
            let run = pf.fill.run_in(world, cm, (x, y), p.size, None);
            if run.on() {
                return Some(ScanCapture::Flood(run));
            }
            cm.finish_kind(world, pf);
        }
        let next = pf.fill.state().next_kind_id as i32;
        let rec = cm.rec_mut();
        match *kind {
            PathRegion::LandMass => rec.next_land_mass = next,
            PathRegion::WaterBody => rec.next_water_body = next,
            PathRegion::Space => rec.next_space_region = next,
            PathRegion::Surface => rec.next_surface_region = next,
        }
        None
    }
    fn commit(&mut self, capture: ScanCapture) {
        match capture {
            ScanCapture::Lookup(query) => drop(query),
            ScanCapture::Flood(run) => {
                run.commit(TAG_TILE_RUN);
                self.publish = true;
            }
        }
    }
}

/// A path and its optional forest share one flood. A capture writer may
/// inspect the world between path publication and forest construction.
enum RegionCapture {
    Path(CaptureRun),
    Forest,
    Sector(CaptureRun),
}

struct RegionScan {
    paths: Option<PathAreaFill>,
    pending: Option<PathGeometry>,
    sectors: Option<SectorScan>,
    cells: std::ops::Range<i64>,
}

impl RegionScan {
    fn new(p: &Pass) -> Self {
        let mut fill = Fill::new(EeAStarFloodKind::PathArea, 0xe, p);
        fill.init(p.size, p.size);
        fill.corners(true);
        let paths =
            PathAreaFill { fill, path_areas: BTreeMap::new(), forests: BTreeMap::new(), areas: Vec::new(), size: 0 };
        let side = i64::from(p.size.max(0));
        Self { paths: Some(paths), pending: None, sectors: None, cells: 0..side * side }
    }

    /// Keep the last path publication and the sector table setup together.
    /// Only ASRN or HULL writers need a released world.
    fn advance(
        &mut self,
        world: &mut crate::World,
        cm: &mut Cm,
        p: &Pass,
    ) -> std::ops::ControlFlow<Vec<super::choke::EeChokeTileInfo>, RegionCapture> {
        use std::ops::ControlFlow::{Break, Continue};
        if let Some(pf) = self.paths.as_mut() {
            if let Some(area) = self.pending.take() {
                if pf.publish(world, area) {
                    return Continue(RegionCapture::Forest);
                }
            }
            for index in self.cells.by_ref().rev() {
                let x = (index / i64::from(p.size)) as i32;
                let y = (index % i64::from(p.size)) as i32;
                let id = cm.rec().continent_id_at_in(world, TilePoint { x, y });
                if cm.rec().continent_of_id(id).is_none() || pf.fill.id(x, y) != 0 {
                    continue;
                }
                let run = pf.fill.run_in(world, cm, (x, y), p.size, None);
                if run.on() || p.recording.active() {
                    return Continue(RegionCapture::Path(run));
                }
                let area = pf.geometry(p);
                if pf.publish(world, area) {
                    let forest = pf.forest_geometry(p);
                    pf.publish(world, forest);
                }
            }
            let pf = self.paths.take().expect("finished path scan");
            self.sectors = Some(cm.start_sectors(world, p, pf));
        }
        let sectors = self.sectors.as_mut().expect("started sector scan");
        if let Some(run) = sectors.advance(world, cm, p) {
            return Continue(RegionCapture::Sector(run));
        }
        Break(cm.finish_sectors(world, p, self.sectors.take().expect("finished sector scan")))
    }

    fn capture(&mut self, p: &Pass, record: RegionCapture) {
        match record {
            RegionCapture::Path(run) => {
                let pf = self.paths.as_mut().expect("path capture");
                run.commit(TAG_TILE_RUN);
                self.pending = Some(pf.geometry(p));
            }
            RegionCapture::Forest => {
                self.pending = Some(self.paths.as_ref().expect("forest capture").forest_geometry(p));
            }
            RegionCapture::Sector(run) => run.commit(TAG_TILE_RUN),
        }
    }
}

// ---- the path sectors and sub sectors

/// `ComputeCenterPoint(true)` of a sub sector's tiles (`U2DComputeCenterPoint`).
fn center_point(tiles: &crate::astar::ffi::SparsePoints) -> EeHullPoint {
    let mut points: Vec<TilePoint> = Vec::new();
    tiles.set.points(crate::astar::sparse::PointList::All(1), &mut points);
    let n = points.len() as i32;
    let mut center = EeHullPoint::default();
    if points.is_empty() {
        return center;
    }
    let (mut fx, mut fy) = (0.0f32, 0.0f32);
    for p in points.iter().rev() {
        fx += p.x as i32 as f32 / n as f32;
        fy += p.y as i32 as f32 / n as f32;
    }
    center = EeHullPoint::new(fx as i32, fy as i32);
    let hp = |p: &TilePoint| EeHullPoint::new(p.x as i32, p.y as i32);
    let d2 = |a: EeHullPoint, b: EeHullPoint| {
        let (dx, dy) = (a.x.wrapping_sub(b.x), a.y.wrapping_sub(b.y));
        dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy))
    };
    if !points.iter().any(|p| hp(p) == center) {
        let mut closest = hp(points.last().unwrap());
        let mut best = d2(center, closest);
        for p in points[..points.len() - 1].iter().rev() {
            let d = d2(center, hp(p));
            if d <= best {
                closest = hp(p);
                best = d;
            }
        }
        center = closest;
    }
    center
}

impl Cm {
    /// `EEAIPathSectorCreate`: a sub sector of the sorted filled tiles under a new id, in its sector and `out`.
    fn sub_sector_create(
        &mut self,
        world: &mut crate::World,
        fill: &mut Fill,
        sector: Option<AreaHandle>,
        out: &mut BTreeMap<u16, AreaHandle>,
    ) {
        let id = self.rec_mut().new_sub_sector_id();
        let mut tiles = fill.collect(id as u32);
        let st = fill.state().sector.clone();
        let mut sub = Box::<objects::EeAStarSubSectorObj>::default();
        tiles.sort_by(|a, b| continent_grid::point_cmp(*a, *b));
        let (sr, sub_tiles) = (&mut sub.rec, &mut sub.tiles);
        sr.sector = sector;
        sr.id = id;
        sr.continent_id = st.continent_id;
        sr.path_area_id = st.path_area_id;
        sr.num_tiles = st.tile_count as i32;
        sub_tiles.set.create(&tiles);
        sr.kind = if !st.classify_tiles { st.path_area_kind } else { st.kind };
        let s = objects::publish_in(world, AreaPayload::SubSector(sub));
        out.insert(id, s);
        fill.finish(None);
    }
}

pub(super) fn sector_rect_in(world: &crate::World, s: Option<AreaHandle>) -> AStarRect {
    let b = world.areas().sector(s).map(|sec| sec.bounds).unwrap_or_default();
    AStarRect { bottom: b.bottom as i32, left: b.left as i32, right: b.right as i32, top: b.top as i32 }
}

/// Initial construction covers the whole map. A repair starts with the
/// pending sector, then follows the bounds reported by each flood.
struct SectorScan {
    fill: Fill,
    bounds: AStarRect,
    rows: TerrainRows,
    repair: bool,
    /// The sector of a fill whose record is out; the sector itself can be missing.
    pending: Option<Option<AreaHandle>>,
    subs: BTreeMap<u16, AreaHandle>,
}

impl SectorScan {
    fn new(fill: Fill, bounds: AStarRect, repair: bool) -> Self {
        Self { fill, bounds, rows: TerrainRows::new(bounds), repair, pending: None, subs: BTreeMap::new() }
    }

    fn advance(&mut self, world: &mut crate::World, cm: &mut Cm, p: &Pass) -> Option<CaptureRun> {
        if let Some(sector) = self.pending.take() {
            cm.sub_sector_create(world, &mut self.fill, sector, &mut self.subs);
        }
        while let Some((TilePoint { x, y }, tile)) = self.rows.next(world, p, self.bounds) {
            if self.fill.id(x, y) != 0 || tile.is_none() {
                continue;
            }
            let sector = cm.rec().sector_at(x, y);
            let run = self.fill.run_in(world, cm, (x, y), p.size, sector);
            if self.repair {
                self.bounds = self.fill.state_ref().sector.sector_bounds;
            }
            if run.on() {
                self.pending = Some(sector);
                return Some(run);
            }
            cm.sub_sector_create(world, &mut self.fill, sector, &mut self.subs);
        }
        None
    }
}

impl Cm {
    /// Register the path areas and forests before building the sector grid.
    /// Only the fill's ID grid is needed once the two tables are published.
    fn start_sectors(&mut self, world: &mut crate::World, p: &Pass, pf: PathAreaFill) -> SectorScan {
        let mut fill = Fill::new(EeAStarFloodKind::PathSector, 0xf, p);
        let mut id: u16 = 1;
        let count = pf.fill.state_ref().next_id as u16;
        self.resize(EeAStarCmTable::PathAreas, count as usize);
        self.rec_mut().next_path_area_id = count;
        self.register_areas(
            world.areas_mut(),
            pf.path_areas,
            EeAStarCmTable::PathAreas,
            EeAStarContinentList::PathAreas,
        );
        self.resize(EeAStarCmTable::Forests, pf.fill.state_ref().path_area.next_forest_id as usize);
        self.register_areas(world.areas_mut(), pf.forests, EeAStarCmTable::Forests, EeAStarContinentList::Forests);
        self.rec_mut().delete_path_sectors(world.areas_mut());
        let sizes = crate::astar::sectors::sector_sizes(p.edges.half);
        self.rec_mut().set_archive_region_size(sizes.region_size as i32);
        fill.init(p.size, p.size);
        self.rec_mut().init_sectors(p.size as i32, sizes.sector_size as i32);
        let (sx, sy, sector_size) = (self.rec().sectors_x, self.rec().sectors_y, self.rec().sector_size);
        self.resize(EeAStarCmTable::PathSectors, (sx * sy + 1) as usize);
        for x in 0..sx {
            for y in 0..sy {
                let mut obj = Box::<objects::EeAStarSectorObj>::default();
                let sid = id;
                id = id.wrapping_add(1);
                let rect = crate::astar::sectors::sector_rect(x as i32, y as i32, sector_size as i32, p.size);
                let sr = &mut obj.rec;
                sr.id = sid;
                sr.center = EeHullPoint::new(rect.center_x as i32, rect.center_y as i32);
                sr.bounds.top = rect.top as i32;
                sr.bounds.left = rect.left as i32;
                sr.bounds.bottom = rect.bottom as i32;
                sr.bounds.right = rect.right as i32;
                let s = objects::publish_in(world, AreaPayload::Sector(obj));
                self.set(EeAStarCmTable::PathSectors, sid as usize, Some(s));
            }
        }
        fill.corners(false);
        fill.state().sector.path_area_storage = Some(std::sync::Arc::from(pf.fill.f));
        SectorScan::new(fill, p.bounds(), false)
    }

    fn finish_sectors(
        &mut self,
        w: &mut crate::World,
        p: &Pass,
        scan: SectorScan,
    ) -> Vec<super::choke::EeChokeTileInfo> {
        let SectorScan { fill, subs, .. } = scan;
        let last = self.rec().last_sub_sector_id as usize;
        self.resize(EeAStarCmTable::PathSubSectors, last + 1);
        let store = w.areas_mut();
        for (&sid, &s) in &subs {
            let (loc, path_area_id) = store
                .sub_mut(s)
                .map(|sub| {
                    sub.rec.location = center_point(&sub.tiles);
                    (sub.rec.location, sub.rec.path_area_id)
                })
                .unwrap_or_default();
            self.set(EeAStarCmTable::PathSubSectors, sid as usize, Some(s));
            let a = self.at(EeAStarCmTable::PathAreas, path_area_id as usize);
            if a.is_none() {
                continue;
            }
            let sector = self.rec().sector_at(loc.x, loc.y);
            let Some(sec_id) = store.sector(sector).map(|s| s.id) else { continue };
            if let Some(area) = store.path_record_mut(a) {
                area.add_sector_id(sec_id);
                let id = area.id;
                if let Some(s) = store.sector_mut(sector) {
                    s.add_path_area_id(id);
                }
            }
        }
        self.link_sub_sector_grid(w, &fill);
        let areas = w.areas_mut();
        let record = self.rec();
        for &s in record.table(EeAStarCmTable::PathSubSectors).iter().rev() {
            let Some(sub) = areas.sub(s) else { continue };
            let c = record.table_at(EeAStarCmTable::Continents, sub.continent_id as usize);
            let sector = sub.sector;
            if let Some(c) = c {
                if let Some(sector) = areas.sector_mut(sector) {
                    sector.add_neighbor(c, true);
                }
            }
        }
        // Release the flood grids before allocating the choke tile buffer.
        drop(fill);
        self.choke_inputs(w, p)
    }
}

/// The link walks' view of the sub sectors: the id at a tile from the fill's grid (null: the manager's lookup).
struct GridView<'a> {
    world: &'a crate::World,
    r: &'a EeAStarCmRecord,
    fill: Option<&'a EeAStarFlood>,
}

impl crate::astar::sub_sector_links::Grid for GridView<'_> {
    fn id_at(&mut self, x: i32, y: i32) -> u16 {
        if let Some(fill) = self.fill {
            return fill.id_at(x, y) as u16;
        }
        let r = self.r;
        if (x as i32 as u32) >= r.width || (y as i32 as u32) >= r.height {
            return 0;
        }
        r.sub_sector_id_at_in(self.world, TilePoint { x: x as i32, y: y as i32 })
    }
    fn present(&mut self, id: u16) -> bool {
        self.r.table_at(EeAStarCmTable::PathSubSectors, id as usize).is_some()
    }
}

impl Cm {
    fn walk(&mut self, world: &mut crate::World, fill: Option<&EeAStarFlood>, x0: i32, x1: i32, y0: i32, y1: i32) {
        let mut links = Vec::new();
        let mut view = GridView { world, r: self.rec(), fill };
        crate::astar::sub_sector_links::link_walk(&mut view, x0, x1, y0, y1, &mut links);
        self.rec().apply_links(world.areas_mut(), &links);
    }
}

impl Cm {
    /// `LinkSubSectorGrid(fill)`: the fill's ids into the grid, then every neighbouring pair linked.
    fn link_sub_sector_grid(&mut self, world: &mut crate::World, fill: &Fill) {
        let (w, h) = (self.rec().width, self.rec().height);
        self.rec_mut().set_grid(EeAStarCmGrid::SubSectorIds, Some((h * w) as usize));
        let (sx, sy) = fill.f.size();
        if let Some(ids) = self.rec_mut().sub_sector_ids.as_mut() {
            for x in 0..sx {
                for y in 0..sy {
                    ids[(w as usize) * x as usize + y as usize] = fill.id(x, y) as u16;
                }
            }
        }
        self.walk(world, Some(&fill.f), 0, sx, 0, sy);
    }
}

// ---- the scenario areas

/// Reserve the serial before the HULL writer. Publish the rectangle and
/// read the next serial or the finished chain graph in the next edit.
struct Rectangles {
    plan: std::vec::IntoIter<manager::EeScenarioAreaPlan>,
    ids: Vec<i32>,
    ready: Option<Box<objects::EeAStarRectObj>>,
}

impl Rectangles {
    fn new(cm: &mut Cm, inputs: &[EeScenarioArea], ids: Vec<i32>) -> Self {
        let plan = manager::scenario_area_plan(inputs);
        if !plan.is_empty() {
            cm.resize(EeAStarCmTable::RectangleAreas, 0);
            cm.resize(EeAStarCmTable::RectangleAreas, plan.len() + 1);
        }
        Self { plan: plan.into_iter(), ids, ready: None }
    }

    fn geometry(&mut self, p: &Pass, e: manager::EeScenarioAreaPlan, serial: u32) {
        let ids = &self.ids;
        let mut obj = Box::<objects::EeAStarRectObj>::default();
        let scenario_area_id = ids.get(e.index as usize).copied().unwrap_or(0);
        let a = &mut obj.rec;
        a.num_land_tiles = 0;
        a.num_water_tiles = 0;
        a.num_space_tiles = 0;
        a.id = e.id;
        a.scenario_area_id = scenario_area_id;
        a.rect.top = e.top as i32;
        a.rect.bottom = e.bottom as i32;
        a.rect.left = e.left as i32;
        a.rect.right = e.right as i32;
        let mut tiles = Vec::new();
        for x in e.left..=e.right {
            for y in e.top..=e.bottom {
                tiles.push(TilePoint { x, y });
            }
        }
        // `Create`: the tiles and the hull (no bounds: the C++ did not update them here)
        let (area, tile_set) = (&mut obj.base.area, &mut obj.base.tiles);
        area.serial = serial;
        area.area_type = Some(AreaType::Rectangle);
        tile_set.set.create(&tiles);
        area_ops::update_hull_captured(&p.recording, area, tile_set, p.region);

        self.ready = Some(obj);
    }

    fn publish(&mut self, world: &mut crate::World, cm: &mut Cm) {
        if let Some(obj) = self.ready.take() {
            let serial = obj.base.area.serial;
            let id = obj.rec.id;
            let h = objects::publish_in(world, AreaPayload::Rect(obj));
            cm.set(EeAStarCmTable::RectangleAreas, id as usize, Some(h));
            cm.rec().rect_update_continents_in(world, h);
            cm.rec_mut().tables_mut().add_area(serial, h);
        }
    }
}

// ---- the continental chains

/// A graph run records search events through the world. Keep links and
/// counters local across the six searches so no live area borrow spans a note.
struct ContinentChains {
    order: Vec<Option<AreaHandle>>,
    vertices: BTreeMap<AreaHandle, ChainVertex>,
    next_ids: [u16; 7],
}

struct ChainVertex {
    generation: crate::ids::AreaId,
    id: i32,
    category: Option<ContinentCategory>,
    center: TilePoint,
    neighbors: Vec<Option<AreaHandle>>,
    counts: [u16; 7],
}

impl ContinentChains {
    fn read(areas: &objects::AreaTable, order: Vec<Option<AreaHandle>>, next_ids: [u16; 7]) -> Self {
        let mut pending = order.clone();
        let mut vertices = BTreeMap::new();
        while let Some(h) = pending.pop() {
            let Some(h) = h.filter(|h| !vertices.contains_key(h)) else { continue };
            let Some(AreaPayload::Continent(c)) = areas.payload(h) else { continue };
            let generation = areas.id_of(h).expect("resolved continent");
            let center = c.base.area.hull_center;
            let neighbors = c.rec.lists().map_or_else(Vec::new, |l| l.neighbors().to_vec());
            pending.extend_from_slice(&neighbors);
            vertices.insert(
                h,
                ChainVertex {
                    generation,
                    id: c.rec.id as i32,
                    category: c.rec.category,
                    center: TilePoint { x: center.x as i32, y: center.y as i32 },
                    neighbors,
                    counts: c.rec.counts,
                },
            );
        }
        Self { order, vertices, next_ids }
    }

    fn publish(self, areas: &mut objects::AreaTable) {
        for (h, node) in self.vertices {
            if areas.id_of(h) != Some(node.generation) {
                continue;
            }
            if let Some(AreaPayload::Continent(c)) = areas.payload_mut(h) {
                c.rec.counts = node.counts;
            }
        }
    }

    fn vertex(&self, continent: Obj) -> Option<&ChainVertex> {
        self.vertices.get(&continent?)
    }
}

impl ChainGraph for ContinentChains {
    fn count(&self) -> i32 {
        self.order.len() as i32
    }
    fn continent(&self, i: i32) -> Obj {
        self.order[i as usize]
    }
    fn category(&self, o: Obj) -> Option<ContinentCategory> {
        self.vertex(o).and_then(|c| c.category)
    }
    fn id(&self, o: Obj) -> i32 {
        self.vertex(o).map_or(0, |c| c.id)
    }
    fn chain_id(&self, o: Obj, slot: flood::ChainSlot) -> u16 {
        self.vertex(o).map_or(0, |c| c.counts[slot.index()])
    }
    fn set_chain_id(&mut self, o: Obj, slot: flood::ChainSlot, id: u16) {
        if let Some(node) = o.and_then(|o| self.vertices.get_mut(&o)) {
            node.counts[slot.index()] = id;
        }
    }
    fn center(&self, o: Obj) -> TilePoint {
        self.vertex(o).map(|c| c.center).unwrap_or_default()
    }
    fn num_neighbors(&self, o: Obj) -> u32 {
        self.vertex(o).map_or(0, |c| c.neighbors.len() as u32)
    }
    fn neighbor(&self, o: Obj, i: u32) -> Obj {
        self.vertex(o).expect("a continent with neighbours").neighbors[i as usize]
    }
    fn next_chain_id(&mut self, slot: flood::ChainSlot) -> u16 {
        let next = &mut self.next_ids[slot.index()];
        *next = next.wrapping_add(1);
        *next
    }
}

// ---- the choke points

/// `EEAIChokeGetTileInfo`: the immutable part of a tile's classification.
/// The caller resolves forest records only for resource tiles.
fn choke_tile_info(
    world: &crate::World,
    tile: Option<TileView<'_>>,
    continent: Option<AreaHandle>,
) -> crate::astar::choke::EeChokeTileInfo {
    let mut info = crate::astar::choke::EeChokeTileInfo::default();
    let Some(tl) = tile else { return info };
    info.tile = true;
    if let Some(AreaPayload::Continent(c)) = world.areas().payload(continent) {
        info.category = c.rec.category;
        info.continent_serial = c.base.area.serial;
    }
    if matches!(info.category, Some(ContinentCategory::Land) | Some(ContinentCategory::Cliff)) {
        info.resource = crate::astar::world_view::tile_resource_kind_in(world, Some(tl)) != 0;
    }
    info
}

/// Forest handles must be resolved through the manager's ID table, including
/// slot zero for a missing forest.
fn choke_forest(
    areas: &objects::AreaTable,
    manager: &EeAStarCmRecord,
    handle: Option<AreaHandle>,
    info: &mut crate::astar::choke::EeChokeTileInfo,
) {
    let id = match areas.payload(handle) {
        Some(AreaPayload::Forest(f)) => f.rec.id,
        _ => 0,
    };
    let handle = manager.table_at(EeAStarCmTable::Forests, id as usize);
    if let Some(area) = areas.payload(handle).and_then(AreaPayload::area_base) {
        info.forest = true;
        info.forest_serial = area.area.serial;
        info.forest_tiles = area.tiles.set.size();
    }
}

impl Cm {
    /// Classify tiles against the sectors just linked. Smoothing and floods
    /// run after the region tables have been released.
    fn choke_inputs(&mut self, world: &crate::World, p: &Pass) -> Vec<super::choke::EeChokeTileInfo> {
        let size = p.size;
        let mut infos =
            vec![crate::astar::choke::EeChokeTileInfo::default(); (size.max(0) as usize) * (size.max(0) as usize)];
        let manager = self.rec();
        // For a missing ID grid the sparse lookup emits hull records.
        // Keep them in reverse tile order with the corresponding forest query.
        for x in (0..size).rev() {
            for y in (0..size).rev() {
                let Some(tile) = p.tile_in(world, x, y) else { continue };
                let point = TilePoint { x, y };
                let id = manager.continent_id_at_in(world, point);
                let continent = manager.table_at(EeAStarCmTable::Continents, id as usize);
                let mut info = choke_tile_info(world, Some(tile), continent);
                if info.resource {
                    let forest = manager.area_at_in(world, cm_queries::CmArea::Forest, point);
                    choke_forest(world.areas(), manager, forest, &mut info);
                }
                infos[(x * size + y) as usize] = info;
            }
        }
        infos
    }
}

struct ChokeGeometry {
    object: Box<objects::EeAStarChokeObj>,
    first: Option<TilePoint>,
    bounds: AStarRect,
}

impl ChokeGeometry {
    fn read(fill: &mut Fill, p: &Pass) -> Self {
        let number = fill.state_ref().next_id;
        let tiles = fill.collect(number as u32);
        let mut object = Box::<objects::EeAStarChokeObj>::default();
        object.rec.index = number as i32;
        let bounds = create_area(&mut object.base, AreaType::ChokePoint, &tiles, p);
        let serials: Vec<u32> = fill.f.unique_serials().iter().map(|&v| v as u32).collect();
        object.rec.add_area_serials(&serials, false);
        Self { object, first: tiles.first().copied(), bounds }
    }
}

struct ChokeScan {
    fill: Fill,
    chokes: BTreeMap<i32, (AreaHandle, u16)>,
    cells: std::ops::Range<i32>,
    pending: Option<ChokeGeometry>,
}

impl ChokeScan {
    fn new(p: &Pass, grids: crate::astar::choke::Grids) -> Self {
        let size = p.size;
        let mut fill = Fill::new(EeAStarFloodKind::Choke, 9, p);
        fill.view.choke = Some(Box::new(grids));
        fill.init(size, size);
        fill.corners(false);

        Self { fill, chokes: BTreeMap::new(), cells: 0..size * size, pending: None }
    }
    fn advance(
        &mut self,
        world: &mut crate::World,
        cm: &mut Cm,
        p: &Pass,
    ) -> std::ops::ControlFlow<super::area_continent::Measurements, CaptureRun> {
        use std::ops::ControlFlow::{Break, Continue};
        let Self { fill, chokes, cells, pending } = self;
        let size = p.size;
        loop {
            if let Some(ChokeGeometry { mut object, first, bounds }) = pending.take() {
                if let Some(point) = first {
                    object.rec.continent_id = cm.rec().continent_id_at_in(world, point);
                }
                let continent = object.rec.continent_id;
                let h = objects::publish_in(world, AreaPayload::Choke(object));
                fill.finish(Some(bounds));
                chokes.insert(fill.state_ref().next_id, (h, continent));
                fill.state().next_id += 1;
            }
            let Some(index) = cells.by_ref().rev().find(|&index| {
                fill.view.choke.as_ref().and_then(|grids| grids.choke_tile(index)).is_some()
                    && fill.id(index / size, index % size) == 0
            }) else {
                break;
            };
            let (x, y) = (index / size, index % size);
            let run = fill.run_in(world, cm, (x, y), size, None);
            if run.on() || p.recording.active() {
                return Continue(run);
            }
            *pending = Some(ChokeGeometry::read(fill, p));
        }
        cm.resize(EeAStarCmTable::ChokePoints, fill.state_ref().next_id as usize);
        let store = world.areas_mut();
        for (index, (h, continent)) in std::mem::take(chokes) {
            let serial = cm.new_serial();
            let Some(base) = store.payload_mut(h).and_then(AreaPayload::area_base_mut) else { continue };
            base.area.serial = serial;
            cm.set(EeAStarCmTable::ChokePoints, index as usize, Some(h));
            let c = cm.at(EeAStarCmTable::Continents, continent as usize);
            if let Some(c) = store.continent_mut(c) {
                c.rec.lists_mut().add_choke_point(index);
            }
            cm.rec_mut().tables_mut().add_area(serial, h);
        }

        Break(cm.prune_choke_points(world))
    }
}

struct Prune<'a> {
    cm: &'a mut EeAStarCmRecord,
    world: &'a mut crate::World,
    measurements: &'a mut super::area_continent::Measurements,
}

impl Prune<'_> {
    fn choke(&self, i: usize) -> Option<AreaHandle> {
        self.cm.table_at(EeAStarCmTable::ChokePoints, i)
    }
    fn serials(&self, choke: usize) -> &[u32] {
        match self.world.areas().payload(self.choke(choke)) {
            Some(AreaPayload::Choke(obj)) => obj.rec.area_serials(),
            _ => &[],
        }
    }
}

impl PruneHost for Prune<'_> {
    fn choke_exists(&mut self, choke: usize) -> bool {
        self.choke(choke).is_some()
    }
    fn area_count(&mut self, choke: usize) -> usize {
        self.serials(choke).len()
    }
    fn area(&mut self, choke: usize, k: usize) -> i32 {
        let Some(area) = self.cm.tables().area(self.serials(choke)[k]) else { return -2 };
        let continents = self.cm.table(EeAStarCmTable::Continents);
        area.pathing().and_then(|a| continents.iter().rposition(|&c| c == Some(a))).map_or(-1, |i| i as i32)
    }
    fn near(&mut self, edge: usize, choke: usize, k: Option<usize>) -> bool {
        let target = match k {
            None => self.choke(choke).map(AreaRef::Pathing),
            Some(k) => self.cm.tables().area(self.serials(choke)[k]),
        };
        let c = self.cm.table_at(EeAStarCmTable::Continents, edge);
        let (a, b) = self.measurements.closest_points(self.world, c, target).1;
        let (dx, dy) = (a.x.wrapping_sub(b.x), a.y.wrapping_sub(b.y));
        dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy)) <= 1
    }
    fn remove(&mut self, choke: usize) {
        let h = self.choke(choke);
        let store = self.world.areas_mut();
        let serial = store.serial(h);
        store.free_by_handle(h);
        if let Some(serial) = serial {
            self.cm.tables_mut().remove_area(serial);
        }
        self.cm.tables_mut().tables[EeAStarCmTable::ChokePoints as usize][choke] = None;
    }
}

impl Cm {
    /// Geometry and deletions are local to these two tables. No search
    /// callbacks run until pruning finishes.
    fn prune_choke_points(&mut self, world: &mut crate::World) -> super::area_continent::Measurements {
        let mut measurements = super::area_continent::Measurements::default();
        let cm = self.rec_mut();
        let categories: Vec<Option<ContinentCategory>> = cm
            .table(EeAStarCmTable::Continents)
            .iter()
            .map(|&c| match world.areas().payload(c) {
                Some(AreaPayload::Continent(obj)) => obj.rec.category,
                _ => None,
            })
            .collect();
        let chokes = cm.table(EeAStarCmTable::ChokePoints).len();
        manager::prune_choke_points(&categories, chokes, &mut Prune { cm, world, measurements: &mut measurements });
        measurements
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

/// A clear or build holds geometry and scan progress, never a world or
/// manager pointer. No choice of a map requests the current one during restore.
pub struct RegionJob {
    pass: Option<Pass>,
    scenario: (Vec<EeScenarioArea>, Vec<i32>),
    stage: Stage,
}

enum Stage {
    Clear(Option<Option<MapHandle>>),
    Build(Option<Option<MapHandle>>),
    Terrain(Box<TerrainScan>, Option<(Landform, AStarRect)>),
    Paths(Box<RegionScan>),
    Chokes(Box<ChokeScan>),
    Classify,
    Kind(Box<KindScan>),
    Rectangles(Rectangles),
    Chains(ContinentChains),
    Finish,
}

const KINDS: [PathRegion; 4] = [PathRegion::WaterBody, PathRegion::LandMass, PathRegion::Space, PathRegion::Surface];

enum Output {
    Terrain(CaptureRun),
    Path(RegionCapture),
    Grids(Vec<super::choke::EeChokeTileInfo>),
    Choke(CaptureRun),
    Measurements(super::area_continent::Measurements),
    Kind(ScanCapture),
    Rectangle(manager::EeScenarioAreaPlan, u32),
    Number(ContinentChains),
    Built(Vec<u8>),
}

/// A pending capture owns the suspended scan. Commit with no world borrow,
/// then resume against the same session.
#[must_use]
pub struct RegionOutput(RegionJob, Output);

impl RegionJob {
    pub fn clear(map: Option<Option<MapHandle>>) -> Self {
        Self { pass: None, scenario: Default::default(), stage: Stage::Clear(map) }
    }
    pub fn build(map: Option<Option<MapHandle>>) -> Self {
        Self { stage: Stage::Build(map), ..Self::clear(None) }
    }

    pub fn advance(mut self, world: &mut crate::World) -> Option<RegionOutput> {
        let output = Grid::Live.edit(world, |world, cm| self.advance_in(world, cm))??;
        Some(RegionOutput(self, output))
    }

    fn advance_in(&mut self, world: &mut crate::World, cm: &mut Cm) -> Option<Output> {
        use std::ops::ControlFlow::{Break, Continue};
        if let Stage::Clear(map) | Stage::Build(map) = self.stage {
            let map = map.unwrap_or_else(|| world.map().and_then(crate::world::Map::key));
            if matches!(self.stage, Stage::Clear(_)) {
                cm.rec_mut().clearing = true;
                cm.rec_mut().shutdown(world.areas_mut());
                let p = pass_in(world, map)?;
                self.stage = Stage::Terrain(Box::new(TerrainScan::new(&p)), None);
                self.pass = Some(p);
            } else {
                self.scenario = crate::scenario::entry::region_inputs(world);
                let p = pass_in(world, map)?;
                let rec = cm.rec_mut();
                let n = (rec.height * rec.width) as usize;
                rec.set_grid(EeAStarCmGrid::TileValues, Some(n));
                rec.update_tile_values(world, true);
                self.stage = Stage::Paths(Box::new(RegionScan::new(&p)));
                self.pass = Some(p);
            }
        }
        let p = self.pass.as_ref().expect("started region pass");
        assert!(std::sync::Arc::ptr_eq(&p.recording, &world.shared.recording), "region resumed on a different world");
        loop {
            match &mut self.stage {
                Stage::Clear(_) | Stage::Build(_) => unreachable!(),
                Stage::Terrain(scan, pending) => {
                    if let Some(area) = pending.take() {
                        scan.publish(world, area);
                    }
                    return scan.advance(world, cm, p).map(Output::Terrain);
                }
                Stage::Paths(scan) => {
                    return Some(match scan.advance(world, cm, p) {
                        Continue(record) => Output::Path(record),
                        Break(infos) => Output::Grids(infos),
                    })
                }
                Stage::Chokes(scan) => {
                    return Some(match scan.advance(world, cm, p) {
                        Continue(run) => Output::Choke(run),
                        Break(measurements) => Output::Measurements(measurements),
                    })
                }
                Stage::Classify => {
                    cm.rec_mut().update_tile_values(world, false);
                    self.stage = Stage::Kind(Box::new(KindScan::new(p, KINDS[0])));
                }
                Stage::Kind(scan) => {
                    if let Some(capture) = scan.advance(world, cm, p) {
                        return Some(Output::Kind(capture));
                    }
                    let index = KINDS.iter().position(|kind| *kind == scan.kind).expect("region kind");
                    self.stage = if let Some(&next) = KINDS.get(index + 1) {
                        Stage::Kind(Box::new(KindScan::new(p, next)))
                    } else {
                        let (areas, ids) = std::mem::take(&mut self.scenario);
                        Stage::Rectangles(Rectangles::new(cm, &areas, ids))
                    };
                }
                Stage::Rectangles(scan) => {
                    scan.publish(world, cm);
                    if let Some(rect) = scan.plan.next() {
                        return Some(Output::Rectangle(rect, cm.new_serial()));
                    }
                    let manager = cm.rec();
                    let order = manager.table(EeAStarCmTable::Continents).to_vec();
                    return Some(Output::Number(ContinentChains::read(world.areas(), order, manager.next_ids)));
                }
                Stage::Chains(_) => {
                    let Stage::Chains(graph) = std::mem::replace(&mut self.stage, Stage::Finish) else {
                        unreachable!()
                    };
                    cm.rec_mut().next_ids = graph.next_ids;
                    graph.publish(world.areas_mut());
                    if p.recording.active() {
                        return Some(Output::Built(cm_io::capture_fill_in(world, cm.rec())));
                    }
                }
                Stage::Finish => {
                    let rec = cm.rec_mut();
                    rec.set_grid(EeAStarCmGrid::TileValues, None);
                    if !p.keep_continent_ids {
                        rec.set_grid(EeAStarCmGrid::ContinentIds, None);
                    }
                    rec.set_grid(EeAStarCmGrid::SubSectorIds, None);
                    rec.checksum = 0;
                    rec.clearing = false;
                    return None;
                }
            }
        }
    }
}

impl RegionOutput {
    pub fn commit(self) -> RegionJob {
        let Self(mut job, output) = self;
        let p = job.pass.as_ref().expect("active pass");
        match (&mut job.stage, output) {
            (Stage::Terrain(scan, pending), Output::Terrain(run)) => {
                run.commit(TAG_TILE_RUN);
                *pending = Some(scan.geometry(p));
            }
            (Stage::Paths(scan), Output::Path(record)) => scan.capture(p, record),
            (Stage::Paths(_), Output::Grids(infos)) => {
                let grids = super::choke::Grids::build(p.size, super::sectors::choke_passes(p.edges.half), &infos);
                job.stage = Stage::Chokes(Box::new(ChokeScan::new(p, grids)));
            }
            (Stage::Chokes(scan), Output::Choke(run)) => {
                run.commit(TAG_TILE_RUN);
                scan.pending = Some(ChokeGeometry::read(&mut scan.fill, p));
            }
            (Stage::Chokes(_), Output::Measurements(measurements)) => {
                measurements.commit();
                job.stage = Stage::Classify;
            }
            (Stage::Kind(scan), Output::Kind(record)) => scan.commit(record),
            (Stage::Rectangles(scan), Output::Rectangle(rect, serial)) => scan.geometry(p, rect, serial),
            (Stage::Rectangles(_), Output::Number(mut graph)) => {
                let mut notes = crate::astar::search_note::Notes::new(p.recording.clone());
                for kind in 1..=6 {
                    flood::number_chains(kind, &mut graph, &mut notes);
                }
                job.stage = Stage::Chains(graph);
            }
            (Stage::Finish, Output::Built(bytes)) => p.recording.commit(CNTB, &bytes),
            _ => unreachable!("capture must accompany its suspended scan"),
        }
        job
    }
}

/// A rebuild consumes only the first pending sector. Discard its old
/// links and queued tiles together, retaining its bounds for the first fill.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct PendingSector {
    id: u16,
    bounds: AStarRect,
}

impl EeAStarCmRecord {
    fn take_pending_sector(&mut self, world: &mut crate::World) -> Option<PendingSector> {
        let id = self.tables().sector_tiles.first()?.id;
        let sector = self.table_at(EeAStarCmTable::PathSectors, id as usize);
        self.remove_sub_sectors(world.areas_mut(), sector);
        cm_queries::remove_sector_tiles_in(world.areas(), self, sector);
        Some(PendingSector { id, bounds: sector_rect_in(world, sector) })
    }
}

impl PendingSector {
    // Extend the initially zero rectangle by both corners, as U2DRectangle does.
    fn tile_bounds(self) -> AStarRect {
        let b = self.bounds;
        AStarRect {
            left: 0.min(b.left).min(b.right),
            right: 0.max(b.left).max(b.right),
            top: 0.min(b.top).min(b.bottom),
            bottom: 0.max(b.top).max(b.bottom),
        }
    }
}

/// Keep only owned progress across flood and lookup captures.
struct Rebuild {
    p: Pass,
    pending: Option<PendingSector>,
    scan: Option<SectorScan>,
    subs: Vec<AreaHandle>,
    stale: Vec<TilePoint>,
    link: Option<(AreaHandle, Option<AreaHandle>, EeHullPoint)>,
}

impl Rebuild {
    fn begin(world: &mut crate::World, cm: &mut Cm) -> Result<Self, bool> {
        let map = world.map().and_then(crate::world::Map::key);
        let Some(p) = pass_in(world, map) else { return Err(cm.rec().tables().sector_tiles.is_empty()) };
        let pending = cm.rec_mut().take_pending_sector(world);
        let mut fill = Fill::new(EeAStarFloodKind::PathSector, 0xf, &p);
        fill.corners(true);
        fill.state().sector.classify_tiles = true;
        fill.state().sector.tile_bounds = pending
            .map_or(AStarRect { bottom: p.size, right: p.size, ..Default::default() }, PendingSector::tile_bounds);
        fill.init(p.size, p.size);
        let bounds = pending.map_or(AStarRect { right: -1, ..Default::default() }, |s| s.bounds);

        Ok(Self {
            p,
            pending,
            scan: Some(SectorScan::new(fill, bounds, true)),
            subs: Vec::new(),
            stale: Vec::new(),
            link: None,
        })
    }

    /// Publish the completed subsectors, then relink and repair in reverse
    /// order. A CNTQ writer must see the stale flag before reciprocal links.
    fn advance(&mut self, w: &mut crate::World, cm: &mut Cm) -> std::ops::ControlFlow<Option<Vec<u8>>, ScanCapture> {
        use std::ops::ControlFlow::{Break, Continue};
        let Self { p, pending, scan, subs, stale, link } = self;
        if let Some(mut current) = scan.take() {
            if let Some(run) = current.advance(w, cm, p) {
                *scan = Some(current);
                return Continue(ScanCapture::Flood(run));
            }
            let SectorScan { fill, subs: new_subs, .. } = current;
            let last = cm.rec().last_sub_sector_id as usize;
            if cm.rec().tables().tables[EeAStarCmTable::PathSubSectors as usize].len() <= last {
                cm.resize(EeAStarCmTable::PathSubSectors, last + 1);
            }
            *stale = fill.f.stale().to_vec();
            drop(fill);
            let areas = w.areas_mut();
            for (&sid, &s) in &new_subs {
                if let Some(sub) = areas.sub_mut(s) {
                    sub.rec.location = center_point(&sub.tiles);
                    sub.rec.is_stale = true;
                }
                cm.set(EeAStarCmTable::PathSubSectors, sid as usize, Some(s));
                subs.push(s);
            }
            cm.relink_sub_sectors(w, p.size, *pending, subs);
            cm.rec_mut().state = 2;
        }
        let rec = cm.rec_mut();
        while let Some(tile) = stale.pop() {
            let query = cm_queries::repair_path_area(w, rec, tile);
            if query.on() {
                return Continue(ScanCapture::Lookup(query));
            }
        }
        if let Some((s, a, loc)) = link.take() {
            rec.file_sub_sector_in(w, s, a, loc);
        }
        while let Some(s) = subs.pop() {
            let loc = w
                .areas_mut()
                .sub_mut(s)
                .map(|sub| {
                    sub.rec.is_stale = true;
                    sub.rec.location
                })
                .unwrap_or_default();

            // The query observes the stale flag before either reciprocal link.
            let (a, query) = rec.area_query(w, cm_queries::CmArea::PathArea, TilePoint { x: loc.x, y: loc.y });
            if query.on() {
                *link = Some((s, a, loc));
                return Continue(ScanCapture::Lookup(query));
            }
            rec.file_sub_sector_in(w, s, a, loc);
        }
        rec.state = 0;
        rec.checksum = 0;
        Break(p.recording.active().then(|| cm_io::capture_fill_in(w, rec)))
    }
}

/// One sector repair. Neither the manager pointer nor a world reference
/// survives a capture. The final writer can itself queue another sector.
#[derive(Default)]
pub(super) struct Repair(RepairPhase);

#[derive(Default)]
enum RepairPhase {
    #[default]
    Start,
    Scanning(Box<Rebuild>),
    CheckPending,
}

pub(super) struct RepairOutput(RepairResult);

enum RepairResult {
    Complete(bool),
    Paused(Box<Rebuild>, ScanCapture),
    Record(std::sync::Arc<crate::app::capture::Recording>, Vec<u8>),
}

impl Repair {
    pub(super) fn advance(self, world: &mut crate::World) -> RepairOutput {
        Cm::edit_terrain(world, |world, cm| self.advance_in(world, cm))
            .unwrap_or(RepairOutput(RepairResult::Complete(true)))
    }

    fn advance_in(self, world: &mut crate::World, cm: &mut Cm) -> RepairOutput {
        use std::ops::ControlFlow::{Break, Continue};
        let mut active = match self.0 {
            RepairPhase::Start => match Rebuild::begin(world, cm) {
                Ok(active) => Box::new(active),
                Err(done) => return RepairOutput(RepairResult::Complete(done)),
            },
            RepairPhase::Scanning(active) => active,
            RepairPhase::CheckPending => {
                return RepairOutput(RepairResult::Complete(cm.rec().tables().sector_tiles.is_empty()))
            }
        };
        RepairOutput(match active.advance(world, cm) {
            Continue(capture) => RepairResult::Paused(active, capture),
            Break(Some(bytes)) => RepairResult::Record(active.p.recording.clone(), bytes),
            Break(None) => RepairResult::Complete(cm.rec().tables().sector_tiles.is_empty()),
        })
    }
}

impl RepairOutput {
    pub(super) fn commit(self) -> std::ops::ControlFlow<bool, Repair> {
        use std::ops::ControlFlow::{Break, Continue};
        match self.0 {
            RepairResult::Complete(done) => Break(done),
            RepairResult::Paused(active, capture) => {
                match capture {
                    ScanCapture::Lookup(query) => drop(query),
                    ScanCapture::Flood(run) => run.commit(TAG_TILE_RUN),
                }
                Continue(Repair(RepairPhase::Scanning(active)))
            }
            RepairResult::Record(recording, bytes) => {
                recording.commit(CNTR, &bytes);
                Continue(Repair(RepairPhase::CheckPending))
            }
        }
    }
}

impl EeAStarCmRecord {
    fn file_sub_sector_in(&mut self, w: &mut crate::World, s: AreaHandle, a: Option<AreaHandle>, loc: EeHullPoint) {
        let areas = w.areas_mut();
        let area_id = areas.path_record_mut(a).map(|ar| ar.id);
        if let Some(area_id) = area_id {
            let sector = self.sector_at(loc.x, loc.y);
            if let Some(sec) = areas.sector_mut(sector) {
                sec.add_path_area_id(area_id);
                let sec_id = sec.id;
                if let Some(path) = areas.path_record_mut(a) {
                    path.add_sector_id(sec_id);
                }
            }
        }
        if let Some(sub) = areas.sub_mut(s) {
            if let Some(id) = area_id {
                sub.rec.path_area_id = id;
            }
            sub.rec.is_stale = false;
        }
    }
}

impl Cm {
    /// `RelinkSubSectors(sectors, subs)`: the new sub sectors into the id grid, then every pending sector's tiles (grown
    /// by one) linked again through the manager's lookup.
    fn relink_sub_sectors(
        &mut self,
        w: &mut crate::World,
        size: i32,
        pending: Option<PendingSector>,
        subs: &[AreaHandle],
    ) {
        let rec = self.rec_mut();
        let width = rec.width as usize;
        if let Some(ids) = rec.sub_sector_ids.as_mut() {
            for &s in subs.iter().rev() {
                let Some(sub) = w.areas().sub_object(s) else { continue };
                let mut points = Vec::new();
                sub.tiles.set.points(crate::astar::sparse::PointList::All(1), &mut points);
                for t in points.iter().rev() {
                    ids[t.x as usize * width + t.y as usize] = sub.rec.id;
                }
            }
        }
        if let Some(PendingSector { id, .. }) = pending {
            let s = self.at(EeAStarCmTable::PathSectors, id as usize);
            let b = sector_rect_in(w, s);
            let end_x = (b.right + 2).min(size);
            let end_y = (b.bottom + 2).min(size);
            let x = if b.left - 1 < 1 { 0 } else { b.left - 1 };
            let y = if b.top - 1 < 1 { 0 } else { b.top - 1 };
            self.walk(w, None, x as i32, end_x as i32, y as i32, end_y as i32);
        }
    }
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
mod tests {
    use super::*;

    #[test]
    fn live_grid_edits_borrow_the_current_pass_and_preserve_other_worlds() {
        use crate::astar::area_goals::AreaView;
        use crate::astar::world_view::{continent_checksum, install_manager};
        let mut a = crate::World::new();
        let mut b = crate::World::new();
        install_manager(&mut a).checksum = 13;
        install_manager(&mut b).checksum = 19;
        let snapshot = a.continent_record.clone().unwrap();
        Grid::Live
            .edit(&mut a, |world, cm| {
                let record = cm.rec_mut();
                record.checksum = 31;
                record.width = 1;
                record.height = 1;
                record.tile_values = Some(vec![47].into());
                let mut view = EeAStarWorldView::default();
                assert_eq!(view.bind_grid(world, cm.rec()).tile_value(0, 0), 47);
            })
            .unwrap();
        assert_eq!(snapshot.checksum, 13);
        assert_eq!((continent_checksum(&a), continent_checksum(&b)), (31, 19));
        let held = Arc::downgrade(a.continent_record.as_ref().unwrap());
        a.clear();
        assert!(held.upgrade().is_none());
        assert_eq!((continent_checksum(&a), continent_checksum(&b)), (0, 19));
    }

    #[test]
    fn failed_live_pass_returns_the_edited_grid_before_unwinding() {
        let mut world = crate::World::new();
        crate::astar::world_view::install_manager(&mut world);
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            Grid::Live.edit(&mut world, |_, cm| {
                cm.rec_mut().checksum = 43;
                panic!("stop the pass");
            })
        }));
        assert!(result.is_err());
        assert_eq!(crate::astar::world_view::continent_checksum(&world), 43);
    }

    #[test]
    fn installed_herd_serial_survives_removal_and_reallocation() {
        let mut world = crate::World::new();
        world.set_standalone_rate(2, 1.);
        let mut map = Box::new(crate::world::Map::new(1.));
        map.rts.size = 2;
        world.install_map(map);
        let mut grid = EeAStarCmRecord::new();
        grid.width = 2;
        grid.height = 2;
        grid.last_serial = 17;
        let snapshot = crate::astar::pm::install_standalone(&mut world, grid);
        let (_, herd) = world.areas_mut().alloc_herd(crate::astar::kinds::AreaType::Herd);
        register_player_area(&mut world, herd.into());
        assert_eq!(objects::restore_serial(&mut world, herd, None), Some(18));
        assert_eq!(crate::units::rec::order_terrain(&world).unwrap().tables().area(18), Some(herd.into()));
        unregister_player_area(&mut world, herd.into());
        assert_eq!(crate::units::rec::order_terrain(&world).unwrap().tables().area(18), None);

        let (_, next) = world.areas_mut().alloc_herd(crate::astar::kinds::AreaType::Herd);
        register_player_area(&mut world, next.into());
        assert_eq!(crate::units::rec::order_terrain(&world).unwrap().tables().area(19), Some(next.into()));
        assert_eq!(snapshot.last_serial, 17);
        assert_eq!(snapshot.tables().area(18), None);
    }

    #[test]
    fn kind_scan_releases_the_world_for_each_query_and_resumes_in_tile_order() {
        use crate::world::game_hooks::TestOwner;
        use std::sync::{Arc, Mutex, Weak};
        struct Probe {
            owner: Weak<TestOwner>,
            tiles: Arc<Mutex<Vec<(i32, i32)>>>,
        }
        impl std::io::Write for Probe {
            fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
                let owner = self.owner.upgrade().unwrap();
                assert!(owner.0.try_lock().is_ok(), "CNTQ writer must be able to access the world");
                let word = |at: usize| i32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
                assert_eq!(word(0) as u32, crate::astar::cm_capture::CNTQ);
                assert_eq!(word(8), crate::astar::cm_capture::Kind::PathAreaAt as i32);
                self.tiles.lock().unwrap().push((word(12), word(16)));
                Ok(bytes.len())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        let mut world = crate::World::new();
        let mut map = Box::new(crate::world::Map::new(1.));
        map.rts.size = 2;
        map.rts.u19561c = 2;
        map.reserve_tiles(4);
        map.reset_grid(4);
        for x in 0..2 {
            for y in 0..2 {
                let (index, _) = map.take_next_tile(0.).unwrap();
                map.set_grid_slot(x, y, Some(index));
            }
        }
        let published = Some(world.install_map(map));
        let recording = world.shared.recording.clone();
        let owner = Arc::new(TestOwner(Mutex::new(world)));
        let tiles = Arc::new(Mutex::new(Vec::new()));
        recording.attach(Probe { owner: Arc::downgrade(&owner), tiles: tiles.clone() }, &[]).unwrap();
        let mut record = EeAStarCmRecord::new();
        record.width = 2;
        record.height = 2;
        record.tables_mut().recording = Some(recording.clone());
        let pass = Pass {
            recording,
            handle: published,
            published,
            size: 2,
            region: 0,
            keep_continent_ids: false,
            edges: Default::default(),
            step: 1.,
        };
        let mut scan = KindScan::new(&pass, PathRegion::LandMass);
        let mut cm = Cm(Arc::new(record));
        while let Some(capture) = RegionOwner(owner.as_ref()).0.update(|world| scan.advance(world, &mut cm, &pass)) {
            scan.commit(capture);
        }
        assert_eq!(*tiles.lock().unwrap(), [(1, 1), (1, 0), (0, 1), (0, 0)]);
    }

    #[test]
    fn a_region_job_runs_all_four_classifications_before_numbering_and_cleanup() {
        let mut world = crate::World::new();
        let mut record = EeAStarCmRecord::new();
        record.clearing = true;
        record.checksum = 13;
        record.set_grid(EeAStarCmGrid::TileValues, Some(4));
        record.set_grid(EeAStarCmGrid::ContinentIds, Some(4));
        record.set_grid(EeAStarCmGrid::SubSectorIds, Some(4));
        record.next_water_body = -1;
        record.next_land_mass = -1;
        record.next_space_region = -1;
        record.next_surface_region = -1;
        let pass = Pass {
            recording: world.shared.recording.clone(),
            handle: None,
            published: None,
            size: 2,
            region: 0,
            keep_continent_ids: true,
            edges: Default::default(),
            step: 1.,
        };
        let scan = KindScan::new(&pass, PathRegion::WaterBody);
        let mut job = RegionJob { pass: Some(pass), scenario: Default::default(), stage: Stage::Kind(Box::new(scan)) };
        let mut cm = Cm(Arc::new(record));
        let event = job.advance_in(&mut world, &mut cm).unwrap();
        assert!(matches!(event, Output::Number(_)));
        assert_eq!(
            [
                cm.rec().next_water_body,
                cm.rec().next_land_mass,
                cm.rec().next_space_region,
                cm.rec().next_surface_region
            ],
            [0; 4]
        );
        assert!(cm.rec().clearing);
        assert!(cm.rec().tile_values.is_some());
        let mut job = RegionOutput(job, event).commit();
        assert!(job.advance_in(&mut world, &mut cm).is_none());
        assert!(!cm.rec().clearing);
        assert_eq!(cm.rec().checksum, 0);
        assert!(cm.rec().tile_values.is_none());
        assert!(cm.rec().sub_sector_ids.is_none());
        assert!(cm.rec().continent_ids.is_some());
    }

    #[test]
    fn final_repair_capture_can_queue_another_sector_before_the_completion_check() {
        use crate::world::game_hooks::{GameWorld, TestOwner};
        use std::sync::{Arc, Mutex, Weak};
        struct Probe(Weak<TestOwner>);
        impl std::io::Write for Probe {
            fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
                assert_eq!(bytes, crate::app::capture::record_bytes(CNTR, &[11]));
                let fixture = self.0.upgrade().unwrap();
                let owner: &dyn GameWorld = fixture.as_ref();
                owner.update(|world| {
                    Grid::Live
                        .edit(world, |_, cm| cm.rec_mut().tables_mut().add_sector_tile(2, EeHullPoint::new(3, 5)))
                        .unwrap();
                });
                Ok(bytes.len())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        let mut world = crate::World::new();
        super::super::world_view::install_manager(&mut world);
        let recording = world.shared.recording.clone();
        let fixture = Arc::new(TestOwner(Mutex::new(world)));
        let owner: &dyn GameWorld = fixture.as_ref();
        recording.attach(Probe(Arc::downgrade(&fixture)), &[]).unwrap();
        let output = RepairOutput(RepairResult::Record(recording, vec![11]));
        let std::ops::ControlFlow::Continue(repair) = output.commit() else { panic!("expected pending check") };
        let checked = owner.update(|world| repair.advance(world));
        assert!(matches!(checked.commit(), std::ops::ControlFlow::Break(false)));
    }

    #[test]
    fn installed_sector_tracks_a_blocking_building_and_its_removal() {
        exercise_wall_repair(false, false);
        exercise_wall_repair(true, false);
    }

    #[test]
    fn published_sector_tracks_a_blocking_building_and_its_removal() {
        exercise_wall_repair(false, true);
        exercise_wall_repair(true, true);
    }

    fn exercise_wall_repair(release_grids: bool, live: bool) {
        use crate::astar::{cm_unit::supports_blocking_buildings, world_view::search_terrain};
        use crate::ids::ClassId;
        use crate::world::{view_tests::FakeWorld, WorldView};
        use crate::world::{Map, Unit, UnitClass};
        use std::ops::ControlFlow;
        let mut header = Box::<FakeWorld>::default();
        let mut world = crate::World::new();
        world.set_standalone_rate(2, 1.);
        let mut map = Box::new(Map::new(1.));
        map.rts.size = 2;
        map.rts.u19561c = 2;
        map.rts.l195608 = -1;
        map.rts.l19560c = 4;
        map.rts.l195610 = 3;
        map.reserve_tiles(4);
        map.reset_grid(4);
        let mut points = Vec::new();
        for x in 0..2 {
            for y in 0..2 {
                let (index, _) = map.take_next_tile(0.).unwrap();
                map.set_grid_slot(x, y, Some(index));
                points.push(TilePoint { x: x as i32, y: y as i32 });
            }
        }
        let handle = world.install_map(map);
        if live {
            header.rts.map = Some(handle);
            crate::world::game_hooks::GameSession::publish(&mut world, WorldView::fixture(&header).fixture_records());
        }
        let mut continent = Box::<objects::EeAStarContinentObj>::default();
        continent.rec.id = 1;
        continent.rec.category = Some(ContinentCategory::Land);
        continent.rec.lists_mut().add_id(EeAStarContinentList::PathAreas, 1);
        let continent = objects::publish_in(&mut world, AreaPayload::Continent(continent));
        crate::astar::cm_host::area_create_in(&mut world, continent, &points);
        let mut land = Box::<objects::EeAStarPathAreaObj>::default();
        land.rec.id = 1;
        land.rec.kind = Some(TileKind::Land);
        land.rec.continent_id = 1;
        land.rec.add_sector_id(1);
        land.base.area.serial = 1;
        let land = objects::publish_in(&mut world, AreaPayload::PathArea(land));
        crate::astar::cm_host::area_create_in(&mut world, land, &points);
        let mut sector = Box::<objects::EeAStarSectorObj>::default();
        sector.rec.id = 1;
        sector.rec.add_neighbor(continent, true);
        sector.rec.bounds.bottom = 1;
        sector.rec.bounds.right = 1;
        sector.rec.add_path_area_id(1);
        let sector = objects::publish_in(&mut world, AreaPayload::Sector(sector));
        let mut grid = EeAStarCmRecord::new();
        grid.width = 2;
        grid.height = 2;
        grid.last_serial = 1;
        grid.next_path_area_id = 2;
        grid.init_sectors(2, 2);
        grid.tables_mut().add_area(1, land);
        grid.tables_mut().tables[EeAStarCmTable::Continents as usize] = vec![None, Some(continent)];
        grid.tables_mut().tables[EeAStarCmTable::PathSectors as usize] = vec![None, Some(sector)];
        grid.tables_mut().tables[EeAStarCmTable::PathAreas as usize] = vec![None, Some(land)];
        grid.continent_ids = Some(vec![1; 4].into());
        grid.sub_sector_ids = Some(vec![0; 4].into());
        let snapshot = if live {
            crate::astar::pm::install(&mut world);
            grid.tables_mut().recording = Some(world.shared.recording.clone());
            world.continent_record.insert(Arc::new(grid)).clone()
        } else {
            let snapshot = crate::astar::pm::install_standalone(&mut world, grid);
            assert!(supports_blocking_buildings(&world));
            // The sparse lists are not usable until the first repair populates them.
            Cm::edit_terrain(&mut world, |_, cm| cm.rec_mut().sub_sector_ids = None).unwrap();
            assert!(!supports_blocking_buildings(&world));
            Cm::edit_terrain(&mut world, |_, cm| cm.rec_mut().sub_sector_ids = Some(vec![0; 4].into())).unwrap();
            snapshot
        };

        let mut class = UnitClass::new();
        class.fields.blocks_tile = true;
        class.fields.category = crate::unit_ids::EEUnitCategory::kUnitCategoryBuilding;
        world.unit_classes_mut().insert(ClassId::new(1), class);
        let mut building = Box::new(Unit::new(true));
        building.rts.object_kind.value = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        building.rts.unit_id = 42;
        building.unit.hit_points = 100;
        building.unit.unit_class = Some(ClassId::new(1));
        let (_, handle) = world.units_mut().insert(building, false);
        for expected in [TileKind::UnitObstacle, TileKind::Land].map(Some) {
            let tile = world.map_mut().unwrap().tile_mut(0, 0).unwrap();
            if expected == Some(TileKind::UnitObstacle) {
                tile.add_unit_raw(handle);
            } else {
                assert!(tile.remove_unit_raw(handle));
            }
            queue_wall_tiles(&mut world, &[EeHullPoint::new(0, 0)]);
            assert_eq!(search_terrain(&world).unwrap().tables().sector_tiles.len(), 1);
            let mut repair = Repair::default();
            loop {
                match repair.advance(&mut world).commit() {
                    ControlFlow::Continue(next) => repair = next,
                    ControlFlow::Break(done) => {
                        assert!(done);
                        break;
                    }
                }
            }
            let grid = search_terrain(&world).unwrap();
            assert!(grid.tables().sector_tiles.is_empty());
            let at = TilePoint { x: 0, y: 0 };
            let sub = grid.sub_sector_at_in(&world, at);
            assert_eq!(world.areas().sub(sub).unwrap().kind, expected);
            let area = grid.area_at_in(&world, cm_queries::CmArea::PathArea, at);
            assert_eq!(world.areas().path_area(area).unwrap().rec.kind, expected);
            if release_grids && expected == Some(TileKind::UnitObstacle) {
                // The native final pass releases the direct grids. Remove the
                // building and relink its neighbors using only sector geometry.
                Cm::edit_terrain(&mut world, |_, cm| cm.rec_mut().sub_sector_ids = None).unwrap();
                if !live {
                    assert!(supports_blocking_buildings(&world));
                }
                Cm::edit_terrain(&mut world, |_, cm| cm.rec_mut().continent_ids = None).unwrap();
            }
            if !live {
                assert!(supports_blocking_buildings(&world));
            }
        }
        assert!(snapshot.tables().sector_tiles.is_empty());
        assert_eq!(snapshot.last_sub_sector_id, 0);
    }

    #[test]
    fn rebuild_takes_only_the_first_pending_sector_and_recycles_its_subs() {
        let mut world = crate::World::new();
        let mut record = EeAStarCmRecord::new();
        let mut sector = Box::<objects::EeAStarSectorObj>::default();
        sector.rec.id = 1;
        sector.rec.bounds.left = 3;
        sector.rec.bounds.top = 1;
        sector.rec.bounds.right = 7;
        sector.rec.bounds.bottom = 5;
        let first = objects::publish_in(&mut world, AreaPayload::Sector(sector));
        let mut second = Box::<objects::EeAStarSectorObj>::default();
        second.rec.id = 2;
        let other = objects::publish_in(&mut world, AreaPayload::Sector(second));
        record.tables_mut().tables[EeAStarCmTable::PathSectors as usize] = vec![None, Some(first), Some(other)];
        let mut sub = Box::<objects::EeAStarSubSectorObj>::default();
        sub.rec.id = 1;
        sub.rec.sector = Some(first);
        let old = objects::publish_in(&mut world, AreaPayload::SubSector(sub));
        record.last_sub_sector_id = 1;
        record.tables_mut().tables[EeAStarCmTable::PathSubSectors as usize] = vec![None, Some(old)];
        record.tables_mut().add_sector_tile(2, EeHullPoint::new(8, 3));
        record.tables_mut().add_sector_tile(1, EeHullPoint::new(5, 2));
        record.tables_mut().add_sector_tile(1, EeHullPoint::new(6, 2));
        let pending = record.take_pending_sector(&mut world).unwrap();
        assert_eq!(pending.id, 1);
        assert_eq!(pending.bounds, AStarRect { left: 3, top: 1, right: 7, bottom: 5 });
        assert_eq!(pending.tile_bounds(), AStarRect { left: 0, top: 0, right: 7, bottom: 5 });
        assert!(world.areas().sub(old).is_none());
        assert_eq!(record.sub_sector_of_id(1), None);
        assert_eq!(record.new_sub_sector_id(), 1);
        assert_eq!(record.tables().sector_tiles.len(), 1);
        assert_eq!(record.take_pending_sector(&mut world).unwrap().id, 2);
        assert_eq!(record.take_pending_sector(&mut world), None);
    }

    #[test]
    fn scenario_rectangle_replaces_counts_and_breaks_continent_ties_by_id() {
        let mut world = crate::World::new();
        let mut map = Box::new(crate::world::Map::new(1.0));
        map.rts.size = 2;
        map.reserve_tiles(2);
        map.reset_grid(4);
        for y in 0..2 {
            let (index, _) = map.take_next_tile(0.).unwrap();
            map.set_grid_slot(0, y, Some(index));
        }
        world.install_map(map);
        let mut record = EeAStarCmRecord::new();
        record.width = 2;
        record.height = 2;
        record.continent_ids = Some(vec![2, 1, 2, 1].into_boxed_slice());
        let mut continents = vec![None];
        for (id, category) in [(1, Some(ContinentCategory::Land)), (2, Some(ContinentCategory::Water))] {
            let mut c = Box::<objects::EeAStarContinentObj>::default();
            c.rec.id = id;
            c.rec.category = category;
            continents.push(Some(objects::publish_in(&mut world, AreaPayload::Continent(c))));
        }
        record.tables_mut().tables[EeAStarCmTable::Continents as usize] = continents;
        let mut rect = Box::<objects::EeAStarRectObj>::default();
        rect.rec.rect.left = 0;
        rect.rec.rect.top = 0;
        rect.rec.rect.right = 1;
        rect.rec.rect.bottom = 1;
        rect.rec.num_space_tiles = 12;
        let handle = objects::publish_in(&mut world, AreaPayload::Rect(rect));
        assert_eq!(record.rect_update_continents_in(&mut world, handle), 1);
        let counts = objects::with_rect_in(&mut world, handle, |r| {
            (r.num_land_tiles, r.num_water_tiles, r.num_space_tiles, r.continent_id)
        });
        assert_eq!(counts, Some((1, 1, 0, 1)));
    }

    #[test]
    fn a_fill_publishes_into_its_supplied_session() {
        struct Isolated;
        impl crate::world::game_hooks::GameWorld for Isolated {
            fn read(&self, _: &'static std::panic::Location<'static>, _: &mut dyn FnMut(&crate::World)) {
                panic!("publishing a completed fill only needs a single write");
            }
            fn write(&self, _: &'static std::panic::Location<'static>, edit: &mut dyn FnMut(&mut crate::World)) {
                let mut world = crate::World::new();
                edit(&mut world);
                // The first area in this isolated world must have been the supplied hill.
                assert_eq!(world.areas().len(), 1);
            }
        }
        RegionOwner(&Isolated).0.update(|sim_world| {
            objects::publish(RegionOwner(&Isolated), AreaPayload::Hill(Default::default()), sim_world)
        });
    }

    #[test]
    fn subsector_center_breaks_distance_ties_in_sparse_column_order() {
        let mut tiles = crate::astar::ffi::SparsePoints::default();
        assert_eq!(center_point(&tiles), EeHullPoint::default());
        tiles.set.create(&[TilePoint { x: 2, y: 1 }, TilePoint { x: 4, y: 1 }]);
        assert_eq!(center_point(&tiles), EeHullPoint::new(4, 1));
    }

    #[test]
    fn publishing_geometry_advances_only_its_own_region_counter() {
        let world = crate::World::new();
        let recording = world.shared.recording.clone();
        let owner = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(world));
        let pass = Pass {
            recording,
            handle: None,
            published: None,
            size: 2,
            region: 0,
            keep_continent_ids: false,
            edges: Default::default(),
            step: 1.,
        };
        let mut scan = RegionScan::new(&pass);
        let pf = scan.paths.as_mut().unwrap();
        pf.fill.state().next_id = 3;
        pf.fill.state().path_area.next_forest_id = 7;
        pf.fill.state().path_area.kind = Some(TileKind::Forest);
        pf.fill.state().path_area.continent_id = 2;
        let mut area = Box::<objects::EeAStarPathAreaObj>::default();
        area.rec.id = 3;
        area.rec.continent_id = 2;
        area.rec.kind = Some(TileKind::Forest);
        scan.pending = Some(PathGeometry::Path(area));
        let mut cm = Cm(Arc::new(EeAStarCmRecord::new()));
        let step = RegionOwner(&owner).0.update(|world| scan.advance(world, &mut cm, &pass));
        let std::ops::ControlFlow::Continue(RegionCapture::Forest) = step else {
            panic!("forest hull must see the path");
        };
        let pf = scan.paths.as_ref().unwrap();
        RegionOwner(&owner).0.inspect(|world| {
            assert!(world.areas().path_area(pf.path_areas[&3].0).is_some());
            assert!(pf.forests.is_empty());
            assert_eq!(pf.fill.state_ref().next_id, 4);
            assert_eq!(pf.fill.state_ref().path_area.next_forest_id, 7);
        });
        scan.capture(&pass, RegionCapture::Forest);
        let pf = scan.paths.as_mut().unwrap();
        RegionOwner(&owner).0.update(|world| {
            assert!(!pf.publish(world, scan.pending.take().unwrap()));
            assert_eq!(pf.fill.state_ref().next_id, 4);
            assert_eq!(pf.fill.state_ref().path_area.next_forest_id, 8);
            let (a, c) = pf.path_areas[&3];
            let (f, d) = pf.forests[&7];
            assert_eq!((c, d), (2, 2));
            assert_eq!(world.areas().path_area(a).unwrap().rec.id, 3);
            assert!(matches!(world.areas().payload(f),Some(AreaPayload::Forest(record)) if record.rec.id==7));
        });
    }

    #[test]
    fn filled_areas_keep_id_order_for_serials_and_continent_lists() {
        let mut record = EeAStarCmRecord::new();
        record.last_serial = 20;
        let mut cm = Cm(Arc::new(record));
        let owner = crate::world::game_hooks::TestOwner::default();
        let session = RegionOwner(&owner);
        let land = session
            .0
            .update(|sim_world| objects::publish(session, AreaPayload::Continent(Default::default()), sim_world));
        let second =
            session.0.update(|sim_world| objects::publish(session, AreaPayload::Hill(Default::default()), sim_world));
        let first =
            session.0.update(|sim_world| objects::publish(session, AreaPayload::Hill(Default::default()), sim_world));
        cm.resize(EeAStarCmTable::Continents, 2);
        cm.set(EeAStarCmTable::Continents, 1, Some(land));
        cm.resize(EeAStarCmTable::Hills, 4);
        session.0.update(|w| {
            cm.register_areas(
                w.areas_mut(),
                BTreeMap::from([(3, (second, 1)), (1, (first, 1))]),
                EeAStarCmTable::Hills,
                EeAStarContinentList::Hills,
            )
        });
        assert_eq!(cm.rec().table(EeAStarCmTable::Hills), &[None, Some(first), None, Some(second)]);
        for (serial, handle) in [(21, first), (22, second)] {
            assert_eq!(cm.rec().tables().area(serial), Some(handle.into()));
            assert_eq!(session.0.inspect(|w| objects::inspect_area_in(w, handle, |a, _| a.serial)), Some(serial));
        }
        let ids = session.0.inspect(|w| {
            objects::inspect_continent_in(w, land, |c| c.lists().unwrap().ids(EeAStarContinentList::Hills).to_vec())
        });
        assert_eq!(ids, Some(vec![1, 3]));
        for handle in [first, second, land] {
            session.0.update(|w| assert!(w.areas_mut().free_by_handle(handle)));
        }
    }

    #[test]
    fn terrain_scan_resumes_from_the_existing_row_and_refreshes_the_next() {
        let mut world = crate::World::new();
        let mut map = Box::new(crate::world::Map::new(1.));
        map.rts.size = 2;
        map.rts.u19561c = 2;
        map.reserve_tiles(4);
        map.reset_grid(4);
        for x in 0..2 {
            for y in 0..2 {
                let (index, _) = map.take_next_tile(0.).unwrap();
                map.set_grid_slot(x, y, Some(index));
            }
        }
        let published = Some(world.install_map(map));
        let recording = world.shared.recording.clone();
        let owner = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(world));
        let pass = Pass {
            recording,
            handle: published,
            published,
            size: 2,
            region: 0,
            keep_continent_ids: false,
            edges: Default::default(),
            step: 1.,
        };
        let mut rows = TerrainRows::new(pass.bounds());
        let next = |rows: &mut TerrainRows, bounds| {
            RegionOwner(&owner).0.inspect(|world| {
                rows.next(world, &pass, bounds).map(|(point, tile)| ((point.x, point.y), tile.unwrap().height))
            })
        };
        assert_eq!(next(&mut rows, pass.bounds()), Some(((1, 1), 0.)));
        // A capture can edit either the current row or one we haven't read yet.
        RegionOwner(&owner).0.update(|world| {
            let map = world.map_by_handle_mut(published).unwrap();
            map.tile_mut(1, 0).unwrap().set_height(1.);
            map.tile_mut(0, 1).unwrap().set_height(2.);
        });
        assert_eq!(next(&mut rows, pass.bounds()), Some(((1, 0), 0.)));
        let clipped = AStarRect { top: 1, ..pass.bounds() };
        assert_eq!(next(&mut rows, clipped), Some(((0, 1), 2.)));
        assert_eq!(next(&mut rows, clipped), None);

        let mut rows = TerrainRows::new(pass.bounds());
        assert_eq!(next(&mut rows, pass.bounds()), Some(((1, 1), 0.)));
        // A changed left edge only applies after finishing the current row.
        let shifted = AStarRect { left: 2, ..pass.bounds() };
        assert_eq!(next(&mut rows, shifted), Some(((1, 0), 1.)));
        assert_eq!(next(&mut rows, shifted), None);
    }

    #[test]
    fn a_fill_reads_the_published_map_row_even_when_a_new_map_is_staged() {
        let mut owner = crate::World::new();
        let mut map = Box::new(crate::world::Map::new(1.));
        map.rts.size = 2;
        map.rts.u19561c = 2;
        map.reserve_tiles(4);
        map.reset_grid(4);
        let (index, _) = map.take_next_tile(-0.5).unwrap();
        map.set_grid_slot(0, 1, Some(index));
        map.tile_mut(0, 1).unwrap().set_terrain_type(TerrainType::new(3));
        let published = Some(owner.install_map(map));
        let handle = Some(owner.install_map(Box::new(crate::world::Map::new(1.))));
        let recording = owner.shared.recording.clone();
        let owner = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(owner));
        let pass = Pass {
            recording,
            handle,
            published,
            size: 2,
            region: 0,
            keep_continent_ids: false,
            edges: Default::default(),
            step: 1.,
        };
        RegionOwner(&owner).0.update(|w| {
            let mut row = Vec::new();
            pass.row_in(w, 0, &mut row);
            assert!(row[0].is_none());
            let cell = row[1].unwrap();
            assert_eq!((cell.kind, cell.height), (TerrainType::new(3), -0.5));
            assert!(pass.tile_in(w, 0, 1).is_some());
            w.map_by_handle_mut(published).unwrap().tile_mut(0, 1).unwrap().set_height(1.);
            pass.row_in(w, 0, &mut row);
            assert_eq!(row[1].unwrap().height, 1.);
            w.remove_map(published).unwrap();
            pass.row_in(w, 0, &mut row);
            assert!(row.iter().all(Option::is_none));
            assert!(pass.tile_in(w, 0, 1).is_none());
        });
    }

    #[test]
    fn choke_facts_use_the_continent_and_the_forest_registered_for_its_id() {
        let mut world = crate::World::new();
        let mut manager = EeAStarCmRecord::new();
        let areas = world.areas_mut();
        let (_, land) = areas.alloc(EeAStarCmTable::Continents);
        let Some(AreaPayload::Continent(c)) = areas.payload_mut(land) else { panic!() };
        c.rec.category = Some(ContinentCategory::Land);
        c.base.area.serial = 27;
        let (_, source) = areas.alloc(EeAStarCmTable::Forests);
        let Some(AreaPayload::Forest(f)) = areas.payload_mut(source) else { panic!() };
        f.rec.id = 1;
        let (_, mapped) = areas.alloc(EeAStarCmTable::Forests);
        let Some(AreaPayload::Forest(f)) = areas.payload_mut(mapped) else { panic!() };
        f.base.area.serial = 42;
        f.base.tiles.set.create(&[TilePoint { x: 1, y: 2 }]);
        manager.tables_mut().tables[EeAStarCmTable::Forests as usize] = vec![None, Some(mapped)];
        assert!(!choke_tile_info(&world, None, Some(land)).tile);
        let tile = crate::world::map::Tile::default();
        let mut info = choke_tile_info(&world, Some(TileView::from_tile(&tile)), Some(land));
        assert_eq!(
            (info.tile, info.category, info.continent_serial, info.resource),
            (true, Some(ContinentCategory::Land), 27, false)
        );
        choke_forest(world.areas(), &manager, None, &mut info);
        assert!(!info.forest);
        choke_forest(world.areas(), &manager, Some(source), &mut info);
        assert_eq!((info.forest, info.forest_serial, info.forest_tiles), (true, 42, 1));
    }

    #[test]
    fn chain_projection_keeps_table_order_and_rejects_a_recycled_continent() {
        let mut areas = objects::AreaTable::new();
        let (first_id, first) = areas.alloc(EeAStarCmTable::Continents);
        let (_, second) = areas.alloc(EeAStarCmTable::Continents);
        let (_, last) = areas.alloc(EeAStarCmTable::Continents);
        for (id, handle, links) in [(1, first, vec![Some(second)]), (2, second, vec![Some(first)]), (3, last, vec![])] {
            let Some(AreaPayload::Continent(c)) = areas.payload_mut(handle) else { panic!() };
            c.rec.category = Some(ContinentCategory::Land);
            c.rec.id = id;
            *c.rec.lists_mut().neighbors_mut() = links;
        }
        let mut graph = ContinentChains::read(&areas, vec![None, Some(first), Some(second), Some(last)], [0; 7]);
        for kind in 1..=6 {
            flood::number_chains(kind, &mut graph, &mut Default::default());
        }
        assert_eq!(graph.next_ids, [0, 2, 2, 2, 2, 2, 2]);
        assert!(areas.free(first_id));
        let (replacement_id, replacement) = areas.alloc(EeAStarCmTable::Continents);
        assert_ne!(replacement_id, first_id);
        graph.publish(&mut areas);
        for (handle, count) in [(second, 2), (last, 1), (replacement, 0)] {
            let Some(AreaPayload::Continent(c)) = areas.payload(handle) else { panic!() };
            assert_eq!(c.rec.counts[1..], [count; 6]);
        }
    }

    #[test]
    fn the_sector_tiles_are_sorted_and_unique_before_they_are_queued() {
        let mut v =
            vec![EeHullPoint::new(2, 1), EeHullPoint::new(1, 1), EeHullPoint::new(2, 1), EeHullPoint::new(0, 0)];
        v.sort_by(crate::astar::cm::point_cmp);
        v.dedup();
        // lower y first, then the larger x (U2DPoint's operator<)
        assert_eq!(v, vec![EeHullPoint::new(0, 0), EeHullPoint::new(2, 1), EeHullPoint::new(1, 1)]);
    }

    #[test]
    fn a_map_edge_test_reads_the_three_lines() {
        assert_eq!(CNTB.to_le_bytes(), *b"CNTB");
        assert_eq!(CNTR.to_le_bytes(), *b"CNTR");
    }
}

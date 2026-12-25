//! The path areas, forests and region ids: the fills by kind and the scans that start them.

use super::*;

// ---- the path areas, forests and region ids

/// A path area fill's areas (`EEAIAStarPathAreaGoal`'s maps) and, in a kind pass, the map's path areas by tile.
pub(super) struct PathAreaFill {
    pub(super) fill: Fill,
    pub(super) path_areas: BTreeMap<u16, (AreaHandle, u16)>,
    pub(super) forests: BTreeMap<u16, (AreaHandle, u16)>,
    /// `x * size + y`
    pub(super) areas: Vec<Option<AreaHandle>>,
    pub(super) size: usize,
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

pub(super) enum PathGeometry {
    Path(Box<objects::EeAStarPathAreaObj>),
    Forest(Box<objects::EeAStarForestObj>),
}

impl PathAreaFill {
    /// Hull capture may inspect the registered areas. A forest's path must
    /// already be published when its own hull is reported.
    pub(super) fn geometry(&mut self, p: &Pass) -> PathGeometry {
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
            obj.rec.unit_id = crate::ids::SavedUnitId::to_record(st.path_area.blocker.and_then(|b| b.unit_id));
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
        forest.rec.num_resources1 = resources[0];
        forest.rec.num_resources3 = resources[2];
        forest.rec.num_resources2 = resources[1];
        forest.rec.update_resource_kind();
        PathGeometry::Forest(forest)
    }

    /// A wooded path still needs its forest hull. Keep the fill's tiles
    /// alive until the forest is published, including across HULL writes.
    pub(super) fn publish(&mut self, world: &mut crate::World, area: PathGeometry) -> bool {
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

pub(super) enum ScanCapture {
    Lookup(super::super::cm_capture::Query),
    Flood(CaptureRun),
}

/// A lookup is committed before the next tile and a flood before its IDs.
/// The row remains stable even if a capture writer changes the map.
pub(super) struct KindScan {
    pub(super) kind: PathRegion,
    pub(super) pf: PathAreaFill,
    lookups: std::ops::Range<i64>,
    starts: TerrainRows,
    pub(super) publish: bool,
}

impl KindScan {
    pub(super) fn new(p: &Pass, kind: PathRegion) -> Self {
        let size = p.size as usize;
        let mut pf = PathAreaFill {
            fill: Fill::new(EeAStarFloodKind::PathArea, p),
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
    pub(super) fn advance(&mut self, world: &mut crate::World, cm: &mut Cm, p: &Pass) -> Option<ScanCapture> {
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
    pub(super) fn commit(&mut self, capture: ScanCapture) {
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
pub(super) enum RegionCapture {
    Path(CaptureRun),
    Forest,
    Sector(CaptureRun),
}

pub(super) struct RegionScan {
    pub(super) paths: Option<PathAreaFill>,
    pub(super) pending: Option<PathGeometry>,
    pub(super) sectors: Option<SectorScan>,
    pub(super) cells: std::ops::Range<i64>,
}

impl RegionScan {
    pub(super) fn new(p: &Pass) -> Self {
        let mut fill = Fill::new(EeAStarFloodKind::PathArea, p);
        fill.init(p.size, p.size);
        fill.corners(true);
        let paths =
            PathAreaFill { fill, path_areas: BTreeMap::new(), forests: BTreeMap::new(), areas: Vec::new(), size: 0 };
        let side = i64::from(p.size.max(0));
        Self { paths: Some(paths), pending: None, sectors: None, cells: 0..side * side }
    }

    /// Keep the last path publication and the sector table setup together.
    /// Only ASRN or HULL writers need a released world.
    pub(super) fn advance(
        &mut self,
        world: &mut crate::World,
        cm: &mut Cm,
        p: &Pass,
    ) -> std::ops::ControlFlow<Vec<super::super::choke::EeChokeTileInfo>, RegionCapture> {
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

    pub(super) fn capture(&mut self, p: &Pass, record: RegionCapture) {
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
pub(super) fn center_point(tiles: &crate::astar::ffi::SparsePoints) -> EeHullPoint {
    let mut points: Vec<TilePoint> = Vec::new();
    tiles.set.points(crate::astar::sparse::PointList::All(1), &mut points);
    let n = points.len() as i32;
    let mut center = EeHullPoint::default();
    if points.is_empty() {
        return center;
    }
    let (mut fx, mut fy) = (0.0f32, 0.0f32);
    for p in points.iter().rev() {
        fx += p.x as f32 / n as f32;
        fy += p.y as f32 / n as f32;
    }
    center = EeHullPoint::new(fx as i32, fy as i32);
    let hp = |p: &TilePoint| EeHullPoint::new(p.x, p.y);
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

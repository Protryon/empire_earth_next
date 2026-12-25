//! The path sectors, their sub sectors and the links between these.

use super::*;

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

pub(in crate::astar) fn sector_rect_in(world: &crate::World, s: Option<AreaHandle>) -> AStarRect {
    let b = world.areas().sector(s).map(|sec| sec.bounds).unwrap_or_default();
    AStarRect { bottom: b.bottom as i32, left: b.left as i32, right: b.right as i32, top: b.top as i32 }
}

/// Initial construction covers the whole map. A repair starts with the
/// pending sector, then follows the bounds reported by each flood.
pub(super) struct SectorScan {
    pub(super) fill: Fill,
    pub(super) bounds: AStarRect,
    pub(super) rows: TerrainRows,
    pub(super) repair: bool,
    /// The sector of a fill whose record is out; the sector itself can be missing.
    pub(super) pending: Option<Option<AreaHandle>>,
    pub(super) subs: BTreeMap<u16, AreaHandle>,
}

impl SectorScan {
    pub(super) fn new(fill: Fill, bounds: AStarRect, repair: bool) -> Self {
        Self { fill, bounds, rows: TerrainRows::new(bounds), repair, pending: None, subs: BTreeMap::new() }
    }

    pub(super) fn advance(&mut self, world: &mut crate::World, cm: &mut Cm, p: &Pass) -> Option<CaptureRun> {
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
    pub(super) fn start_sectors(&mut self, world: &mut crate::World, p: &Pass, pf: PathAreaFill) -> SectorScan {
        let mut fill = Fill::new(EeAStarFloodKind::PathSector, p);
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

    pub(super) fn finish_sectors(
        &mut self,
        w: &mut crate::World,
        p: &Pass,
        scan: SectorScan,
    ) -> Vec<super::super::choke::EeChokeTileInfo> {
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
    pub(super) fn walk(
        &mut self,
        world: &mut crate::World,
        fill: Option<&EeAStarFlood>,
        x0: i32,
        x1: i32,
        y0: i32,
        y1: i32,
    ) {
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

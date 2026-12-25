//! The passes as steps of a job: a whole build, the rebuild of a sector, and the repair after a wall.

use super::*;

/// A clear or build holds geometry and scan progress, never a world or
/// manager pointer. No choice of a map requests the current one during restore.
pub struct RegionJob {
    pub(super) pass: Option<Pass>,
    pub(super) scenario: (Vec<EeScenarioArea>, Vec<i32>),
    pub(super) stage: Stage,
}

pub(super) enum Stage {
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

pub(super) enum Output {
    Terrain(CaptureRun),
    Path(RegionCapture),
    Grids(Vec<super::super::choke::EeChokeTileInfo>),
    Choke(CaptureRun),
    Measurements(super::super::area_continent::Measurements),
    Kind(ScanCapture),
    Rectangle(manager::EeScenarioAreaPlan, u32),
    Number(ContinentChains),
    Built(Vec<u8>),
}

/// A pending capture owns the suspended scan. Commit with no world borrow,
/// then resume against the same session.
#[must_use]
pub struct RegionOutput(pub(super) RegionJob, pub(super) Output);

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

    pub(super) fn advance_in(&mut self, world: &mut crate::World, cm: &mut Cm) -> Option<Output> {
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
                let grids = super::super::choke::Grids::build(
                    p.size,
                    super::super::sectors::choke_passes(p.edges.half),
                    &infos,
                );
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
pub(super) struct PendingSector {
    pub(super) id: u16,
    pub(super) bounds: AStarRect,
}

impl EeAStarCmRecord {
    pub(super) fn take_pending_sector(&mut self, world: &mut crate::World) -> Option<PendingSector> {
        let id = self.tables().sector_tiles.first()?.id;
        let sector = self.table_at(EeAStarCmTable::PathSectors, id as usize);
        self.remove_sub_sectors(world.areas_mut(), sector);
        cm_queries::remove_sector_tiles_in(world.areas(), self, sector);
        Some(PendingSector { id, bounds: sector_rect_in(world, sector) })
    }
}

impl PendingSector {
    // Extend the initially zero rectangle by both corners, as U2DRectangle does.
    pub(super) fn tile_bounds(self) -> AStarRect {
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
pub(super) struct Rebuild {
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
        let mut fill = Fill::new(EeAStarFloodKind::PathSector, &p);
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
    pub(super) fn advance(
        &mut self,
        w: &mut crate::World,
        cm: &mut Cm,
    ) -> std::ops::ControlFlow<Option<Vec<u8>>, ScanCapture> {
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
pub(in crate::astar) struct Repair(RepairPhase);

#[derive(Default)]
enum RepairPhase {
    #[default]
    Start,
    Scanning(Box<Rebuild>),
    CheckPending,
}

pub(in crate::astar) struct RepairOutput(pub(super) RepairResult);

pub(super) enum RepairResult {
    Complete(bool),
    Paused(Box<Rebuild>, ScanCapture),
    Record(std::sync::Arc<crate::app::capture::Recording>, Vec<u8>),
}

impl Repair {
    pub(in crate::astar) fn advance(self, world: &mut crate::World) -> RepairOutput {
        Cm::edit_terrain(world, |world, cm| self.advance_in(world, cm))
            .unwrap_or(RepairOutput(RepairResult::Complete(true)))
    }

    pub(super) fn advance_in(self, world: &mut crate::World, cm: &mut Cm) -> RepairOutput {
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
    pub(in crate::astar) fn commit(self) -> std::ops::ControlFlow<bool, Repair> {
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

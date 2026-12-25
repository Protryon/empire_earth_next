//! The choke points: where they lie, what they join, and which ones go again.

use super::*;

// ---- the choke points

/// `EEAIChokeGetTileInfo`: the immutable part of a tile's classification.
/// The caller resolves forest records only for resource tiles.
pub(super) fn choke_tile_info(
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
pub(super) fn choke_forest(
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
    pub(super) fn choke_inputs(&mut self, world: &crate::World, p: &Pass) -> Vec<super::super::choke::EeChokeTileInfo> {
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

pub(super) struct ChokeGeometry {
    object: Box<objects::EeAStarChokeObj>,
    pub(super) first: Option<TilePoint>,
    pub(super) bounds: AStarRect,
}

impl ChokeGeometry {
    pub(super) fn read(fill: &mut Fill, p: &Pass) -> Self {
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

pub(super) struct ChokeScan {
    pub(super) fill: Fill,
    chokes: BTreeMap<i32, (AreaHandle, u16)>,
    pub(super) cells: std::ops::Range<i32>,
    pub(super) pending: Option<ChokeGeometry>,
}

impl ChokeScan {
    pub(super) fn new(p: &Pass, grids: crate::astar::choke::Grids) -> Self {
        let size = p.size;
        let mut fill = Fill::new(EeAStarFloodKind::Choke, p);
        fill.view.choke = Some(Box::new(grids));
        fill.init(size, size);
        fill.corners(false);

        Self { fill, chokes: BTreeMap::new(), cells: 0..size * size, pending: None }
    }
    pub(super) fn advance(
        &mut self,
        world: &mut crate::World,
        cm: &mut Cm,
        p: &Pass,
    ) -> std::ops::ControlFlow<super::super::area_continent::Measurements, CaptureRun> {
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
    measurements: &'a mut super::super::area_continent::Measurements,
}

impl Prune<'_> {
    pub(super) fn choke(&self, i: usize) -> Option<AreaHandle> {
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
    fn prune_choke_points(&mut self, world: &mut crate::World) -> super::super::area_continent::Measurements {
        let mut measurements = super::super::area_continent::Measurements::default();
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

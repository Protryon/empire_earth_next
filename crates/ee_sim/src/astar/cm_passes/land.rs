//! The scan of the terrain into continents and their hills, and the continent grid.

use super::*;

// ---- the continents

/// Keep a row stable across a capture writer. The next row must use the
/// published map as it stands *after* all fills in the current row.
pub(super) struct TerrainRows {
    pub(super) x: i32,
    pub(super) y: Option<i32>,
    pub(super) row: Vec<Option<Terrain>>,
}

impl TerrainRows {
    pub(super) fn new(bounds: AStarRect) -> Self {
        Self { x: bounds.right, y: None, row: Vec::new() }
    }

    /// A rebuild can change bounds during a row. The new left edge applies
    /// at the next row test, but the top edge applies immediately.
    pub(super) fn next(
        &mut self,
        world: &crate::World,
        p: &Pass,
        bounds: AStarRect,
    ) -> Option<(TilePoint, Option<Terrain>)> {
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
    pub(super) fn bounds(&self) -> AStarRect {
        AStarRect { right: self.size - 1, bottom: self.size - 1, ..Default::default() }
    }
}

pub(super) enum Landform {
    Continent(Box<objects::EeAStarContinentObj>),
    Hill(Box<objects::EeAStarHillObj>),
}

pub(super) struct TerrainScan {
    pub(super) fill: Fill,
    pub(super) rows: TerrainRows,
    pub(super) continents: BTreeMap<u16, (AreaHandle, Option<ContinentCategory>, i32)>,
    pub(super) categories: Option<Vec<Option<ContinentCategory>>>,
    hills: BTreeMap<u16, (AreaHandle, u16)>,
}

impl TerrainScan {
    pub(super) fn new(p: &Pass) -> Self {
        let mut fill = Fill::new(EeAStarFloodKind::Continent, p);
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
    pub(super) fn geometry(&mut self, p: &Pass) -> (Landform, AStarRect) {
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

    pub(super) fn publish(&mut self, world: &mut crate::World, (area, bounds): (Landform, AStarRect)) {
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

    pub(super) fn advance(&mut self, world: &mut crate::World, cm: &mut Cm, p: &Pass) -> Option<CaptureRun> {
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
            self.fill = Fill::new(EeAStarFloodKind::Hill, p);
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

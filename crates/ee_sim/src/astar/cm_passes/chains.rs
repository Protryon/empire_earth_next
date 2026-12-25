//! The scenario areas and the continental chains.

use super::*;

// ---- the scenario areas

/// Reserve the serial before the HULL writer. Publish the rectangle and
/// read the next serial or the finished chain graph in the next edit.
pub(super) struct Rectangles {
    pub(super) plan: std::vec::IntoIter<manager::EeScenarioAreaPlan>,
    pub(super) ids: Vec<i32>,
    ready: Option<Box<objects::EeAStarRectObj>>,
}

impl Rectangles {
    pub(super) fn new(cm: &mut Cm, inputs: &[EeScenarioArea], ids: Vec<i32>) -> Self {
        let plan = manager::scenario_area_plan(inputs);
        if !plan.is_empty() {
            cm.resize(EeAStarCmTable::RectangleAreas, 0);
            cm.resize(EeAStarCmTable::RectangleAreas, plan.len() + 1);
        }
        Self { plan: plan.into_iter(), ids, ready: None }
    }

    pub(super) fn geometry(&mut self, p: &Pass, e: manager::EeScenarioAreaPlan, serial: u32) {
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

    pub(super) fn publish(&mut self, world: &mut crate::World, cm: &mut Cm) {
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
pub(super) struct ContinentChains {
    pub(super) order: Vec<Option<AreaHandle>>,
    vertices: BTreeMap<AreaHandle, ChainVertex>,
    pub(super) next_ids: [u16; 7],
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
    pub(super) fn read(areas: &objects::AreaTable, order: Vec<Option<AreaHandle>>, next_ids: [u16; 7]) -> Self {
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

    pub(super) fn publish(self, areas: &mut objects::AreaTable) {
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

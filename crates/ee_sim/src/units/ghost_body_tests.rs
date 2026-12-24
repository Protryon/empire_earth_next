use super::*;
use crate::ids::{GhostId, PlayerHandle, UnitClassHandle, UnitHandle};
use std::{cell::Cell, collections::BTreeMap, rc::Rc};

#[derive(Default)]
pub(crate) struct Mock {
    pub records: Vec<(Class, GhostObj)>,
    pub ghosts: Vec<GhostId>,
    pub parts: Vec<i32>,
    pub turns: Vec<(i32, i32)>,
    pub corners: Vec<i32>,
    pub changed: bool,
    pub nested: Option<Box<Mock>>,
    pub locked: Rc<Cell<bool>>,
    pub blocked: Vec<[i32; 2]>,
    pub terrain: BTreeMap<[i64; 2], i32>,
    pub units: Vec<u64>,
    pub overlap_queries: usize,
    pub hidden: bool,
    pub off_map: bool,
    pub located: Vec<[f32; 3]>,
    pub released: Vec<u64>,
    pub immunity: bool,
    pub edits: usize,
    pub flood_on_check: bool,
    pub checks: Vec<([i32; 2], i64)>,
}

/// The mock's ghosts by their order of creation, from 1.
pub(crate) fn nth(n: usize) -> GhostId {
    GhostId::from_parts(n as u32, 1)
}

fn slot(g: GhostId) -> usize {
    g.to_raw() as u32 as usize - 1
}

pub(crate) struct Guard(Rc<Cell<bool>>);
impl Drop for Guard {
    fn drop(&mut self) {
        assert!(self.0.replace(false));
    }
}

impl GhostHost for Mock {
    type Records = Self;
    fn read_ghosts<R>(&self, read: impl FnOnce(&Self) -> R, _sim_world: &crate::World) -> R {
        read(self)
    }
    fn edit_ghosts<R>(&mut self, edit: impl FnOnce(&mut Self) -> R, _sim_world: &mut crate::World) -> R {
        self.edits += 1;
        edit(self)
    }
    type Guard = Guard;
    fn lock(&self) -> Guard {
        assert!(!self.locked.replace(true));
        Guard(self.locked.clone())
    }
    fn changed(&mut self, on: bool) {
        assert!(self.locked.get());
        self.changed = on;
    }
    fn clear(&mut self, _sim_world: &mut crate::World) {
        assert!(self.locked.get());
        self.ghosts.clear();
    }
    fn create(&mut self, class: Class, _: Option<PlayerHandle>, sim_world: &mut crate::World) -> Option<GhostId> {
        class.handle?;
        if self.records.is_empty() {
            if let Some(inner) = self.nested.as_deref_mut() {
                crate::units::ghost_make::build_wall_ghosts(
                    inner,
                    &[[77, 88]],
                    &[5],
                    12,
                    Some(PlayerHandle::fixture(9)),
                    0.,
                    sim_world,
                );
            }
        }
        let mut o = GhostObj::default();
        o.reset();
        self.records.push((class, o));
        Some(nth(self.records.len()))
    }
    fn wall_piece(&mut self, index: i32) -> (usize, bool) {
        self.parts.push(index);
        if index == 5 {
            (2, true)
        } else {
            (0, false)
        }
    }
    fn can_place(&mut self, live: Placement, _: [f32; 3], x: i32, y: i32, _sim_world: &crate::World) -> bool {
        self.checks.push(([x, y], live.class.kind));
        if self.flood_on_check {
            self.flood_on_check = false;
            self.terrain.insert([x.into(), y.into()], TERRAIN_DEEP_WATER);
            self.records[0].0.kind = 99;
        }
        !self.blocked.contains(&[x, y])
    }
    fn space_site_open(&self, _: Placement, _sim_world: &crate::World) -> bool {
        true
    }
    fn space_yaw(&self, _: [i32; 2], _sim_world: &crate::World) -> f32 {
        0.75
    }
    fn facing(&self, _: [i32; 2], _: bool, _sim_world: &crate::World) -> usize {
        0
    }
    fn in_view(&self) -> bool {
        !self.hidden
    }
    fn ground(&mut self, _sim_world: &crate::World) -> (bool, [f32; 3]) {
        (!self.off_map, [10.2, 10.9, -1.])
    }
    fn pick(&self, _sim_world: &mut crate::World) -> Option<UnitHandle> {
        Some(UnitHandle::fixture(31))
    }
    fn release(&mut self, u: UnitHandle, _sim_world: &mut crate::World) {
        self.released.push(u.raw_u64());
    }
    fn cursor_tile(&self, _sim_world: &crate::World) -> [i32; 2] {
        [0, 0]
    }
}

impl GhostRecords for Mock {
    fn farm_slot(&self, tile: [i32; 2], direction: i32) -> [i32; 2] {
        crate::units::uu_tiles::slot_tile(tile, direction)
    }

    fn parts<const N: usize>(&self, i: usize) -> (usize, [Option<GhostId>; N]) {
        let tail = self.ghosts.get(i..).unwrap_or_default();
        (self.ghosts.len(), std::array::from_fn(|n| tail.get(n).copied()))
    }
    fn classes<const N: usize>(&self, indices: [i64; N]) -> [Class; N] {
        indices.map(|index| Class {
            handle: UnitClassHandle::from_u64(index as u64),
            kind: index,
            size: 1,
            fixed: index == UNIT_TYPE_ROBOTIC_FARM,
            ..Default::default()
        })
    }
    fn gate_class(&self, handle: Option<UnitClassHandle>) -> Class {
        self.class(UnitClassHandle::opt_u64(handle) as i64)
    }
    fn wall_class(&self, _: Option<PlayerHandle>, tech: i64) -> Class {
        self.class(tech)
    }
    fn farm_type(&self, _: Option<PlayerHandle>) -> i64 {
        UNIT_TYPE_ROBOTIC_FARM
    }
    fn orient_wall(&mut self, _: GhostId, c: i32) {
        self.corners.push(c);
    }
    fn animate(&mut self, g: GhostId, index: i32) {
        self.edit(g, |o| o.fields.mAnimation = index);
    }
    fn placement(&self, g: GhostId) -> Placement {
        let (class, o) = self.records[slot(g)];
        Placement {
            class,
            tile: [o.fields.mTileX, o.fields.mTileY],
            transformation: o.transformation,
            placeable: o.fields.mCanPlace,
            ..Default::default()
        }
    }
    fn edit(&mut self, target: impl Into<GhostEdit>, edit: impl FnOnce(&mut GhostObj)) {
        let target = target.into();
        edit(&mut self.records[slot(target.id())].1);
        if let GhostEdit::Publish(g) = target {
            self.ghosts.push(g);
        }
    }
    fn terrain(&self, x: i64, y: i64) -> Option<i32> {
        (x >= 0 && y >= 0).then(|| *self.terrain.get(&[x, y]).unwrap_or(&0))
    }
    fn terrain_height(&self, _: i32, _: i32) -> f32 {
        2.
    }
    fn mesh_height(&self, _: f32, _: f32) -> f32 {
        3.
    }
    fn unblocked(&mut self, _: GhostId, x: i32, y: i32) -> bool {
        !self.blocked.contains(&[x, y])
    }
    fn edge(&self, x: i32, y: i32) -> bool {
        x == 0 || y == 0
    }
    fn volcano_blocked(&self, _: GhostId, _: [i32; 2]) -> bool {
        self.immunity
    }
    fn mining_site(&mut self, g: GhostId) -> (Placement, bool) {
        let can = self.units.iter().any(|&unit| {
            self.overlap_queries += 1;
            unit == 40
        });
        (self.placement(g), can)
    }
    fn land_building(&self, _: Class) -> bool {
        true
    }
    fn locate(&mut self, g: GhostId, position: [f32; 3]) {
        self.located.push(position);
        let [x, y] = self.placement(g).tile;
        if self.terrain(x.into(), y.into()).is_none() {
            self.edit(g, |o| o.fields.mCanPlace = false);
        }
    }
    fn wall(&self, u: UnitHandle) -> Option<Wall> {
        Some(Wall { tile: [3, 4], marked_direction: (u.raw() == 31).then_some(3) })
    }
    fn gate_site(&self, [x, y]: [i32; 2], _: i64) -> Option<GateSite> {
        self.terrain(x.into(), y.into())?;
        let marked = self
            .units
            .iter()
            .map_while(|&u| UnitHandle::from_u64(u))
            .find_map(|u| self.wall(u))
            .and_then(|w| w.marked_direction);
        Some(GateSite { ghosts: self.parts(0).1, marked, points: (0..5).map(|i| [x + i, y]).collect() })
    }
    fn turn_gate(&mut self, _: GhostId, d: i32, p: i32) {
        self.turns.push((d, p));
    }
}

fn building(kind: i64, size: i64, sim_world: &mut crate::World) -> Mock {
    let mut h = Mock::default();
    // (type 0 has no class of its own here, and a preview needs one)
    let class = h.class(kind);
    let handle = class.handle.or(UnitClassHandle::from_u64(99));
    let g = h.create(Class { size, handle, ..class }, Some(PlayerHandle::fixture(9)), sim_world).unwrap();
    h.edit(g, |o| o.tile(10, 10));
    h.add(g);
    h
}

#[test]
fn the_footprint_offset_follows_the_size() {
    let sim_world = &mut crate::World::new();
    for (size, d) in [(1, 1.), (3, 2.), (4, 2.5)] {
        assert_eq!(footprint_offset(&mut building(0, size, sim_world), nth(1), sim_world), d);
    }
}

#[test]
fn a_plain_building_fills_its_square_and_heights() {
    let sim_world = &mut crate::World::new();
    let mut h = building(0, 2, sim_world);
    h.terrain.insert([10, 10], TERRAIN_SHALLOW_WATER);
    fill_square(&mut h, nth(1), sim_world);
    let f = h.records[0].1.fields;
    assert!(f.mCanPlace);
    assert_eq!(f.mFootprint.iter().flatten().filter(|&&v| v).count(), 9);
    assert_eq!(f.mHeights[ROW as usize + 1], 0.);
    assert_eq!(f.mHeights[0], 2.);
    h.blocked.push([11, 11]);
    fill_square(&mut h, nth(1), sim_world);
    assert!(h.placement(nth(1)).placeable);
    h.blocked.push([9, 9]);
    fill_square(&mut h, nth(1), sim_world);
    assert!(!h.placement(nth(1)).placeable);
}

#[test]
fn a_dock_needs_three_land_rim_tiles() {
    let sim_world = &mut crate::World::new();
    let mut h = building(UNIT_TYPE_DOCK, 1, sim_world);
    for i in 9..=11 {
        for j in 9..=11 {
            h.terrain.insert([i, j], TERRAIN_DEEP_WATER);
        }
    }
    for j in 9..=11 {
        h.terrain.insert([9, j], 0);
        fill_square(&mut h, nth(1), sim_world);
        assert_eq!(h.placement(nth(1)).placeable, j == 11);
        assert_eq!(h.records[0].1.fields.mFootprint[0][0], j == 11);
    }
}

#[test]
fn a_space_dock_turns_to_its_yaw() {
    let sim_world = &mut crate::World::new();
    let mut h = building(UNIT_TYPE_SPACE_DOCK, 3, sim_world);
    fill_square(&mut h, nth(1), sim_world);
    let o = h.records[0].1;
    let mut expected = GhostObj::default();
    expected.yaw(0.75);
    assert_eq!(o.transformation, expected.transformation);
    assert!(o.fields.mCanPlace);
    assert_eq!(o.fields.mFootprint.iter().flatten().filter(|&&v| v).count(), 9);
}

#[test]
fn a_mining_building_needs_its_overlap_unit() {
    let sim_world = &mut crate::World::new();
    let mut h = building(0, 3, sim_world);
    h.records[0].0.category = EEUnitCategory::kUnitCategoryMiningBuilding;
    h.units = vec![40, 41];
    fill_square(&mut h, nth(1), sim_world);
    assert!(h.placement(nth(1)).placeable);
    assert_eq!(h.overlap_queries, 1);
    assert_eq!(h.records[0].1.fields.mFootprint.iter().flatten().filter(|&&v| v).count(), 9);
}

#[test]
fn the_preview_moves_each_ghost_and_refills_it() {
    let sim_world = &mut crate::World::new();
    let mut h = building(0, 1, sim_world);
    preview_placement(&mut h, sim_world);
    assert!(!h.locked.get());
    assert!(h.changed);
    assert_eq!(h.located, [[10.5, 10.5, 3.]]);
    assert!(h.placement(nth(1)).placeable);
    h.off_map = true;
    preview_placement(&mut h, sim_world);
    assert_eq!(h.placement(nth(1)).position(), [10.2, 10.9, -1.]);
    assert!(!h.placement(nth(1)).placeable);
    h.hidden = true;
    preview_placement(&mut h, sim_world);
    assert!(!h.changed);
    assert_eq!(h.located.len(), 2);
    assert!(!h.locked.get());
}

#[test]
fn the_gate_preview_takes_a_marked_walls_direction() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default();
    crate::units::ghost_make::create_gate(
        &mut h,
        0.,
        Some(UnitClassHandle::fixture(50)),
        Some(PlayerHandle::fixture(9)),
        sim_world,
    );
    h.turns.clear();
    h.units = vec![31];
    h.terrain.insert([3, 4], TERRAIN_SHALLOW_WATER);
    let mut d = 1;
    h.edits = 0;
    preview_gate(&mut h, &mut d, sim_world);
    assert_eq!(h.edits, 1);
    assert_eq!(d, 3);
    assert_eq!(h.released, [31]);
    assert_eq!(h.turns, [(3, 2), (3, 0), (3, 4)]);
    assert!(h.records.iter().all(|(_, g)| g.fields.mCanPlace && g.fields.mFootprint[0][0]));
    assert_eq!(h.placement(nth(2)).position(), [5.5, 4.5, 0.]);
    h.units = vec![0, 31];
    preview_gate(&mut h, &mut d, sim_world);
    assert!(h.records.iter().all(|(_, g)| !g.fields.mCanPlace));
    h.units = vec![30, 31];
    preview_gate(&mut h, &mut d, sim_world);
    assert!(h.records.iter().all(|(_, g)| !g.fields.mCanPlace));
}

#[test]
fn placement_reloads_terrain_and_class_across_each_query() {
    let sim_world = &mut crate::World::new();
    let mut h = building(0, 1, sim_world);
    h.flood_on_check = true;
    fill_square(&mut h, nth(1), sim_world);
    assert_eq!(h.checks, [([10, 10], 0), ([10, 11], 99), ([11, 10], 99), ([11, 11], 99)]);
    assert_eq!(h.records[0].1.fields.mHeights[0], 0.);
    assert_eq!(h.records[0].1.fields.mHeights[1], 2.);
    let mut dock = building(UNIT_TYPE_DOCK, 1, sim_world);
    dock.flood_on_check = true;
    fill_square(&mut dock, nth(1), sim_world);
    assert_eq!(dock.records[0].1.fields.mHeights[ROW as usize + 1], 2., "rim samples precede placement");
}

#[test]
fn volcano_needs_unblocked_interior_without_immunity() {
    let sim_world = &mut crate::World::new();
    let mut h = building(UNIT_TYPE_VOLCANO, 1, sim_world);
    fill_square(&mut h, nth(1), sim_world);
    assert_eq!(h.edits, 1);
    assert!(h.checks.is_empty());
    assert!(h.placement(nth(1)).placeable);
    h.immunity = true;
    fill_square(&mut h, nth(1), sim_world);
    assert!(!h.placement(nth(1)).placeable);
    h.immunity = false;
    h.edit(nth(1), |o| o.tile(0, 1));
    fill_square(&mut h, nth(1), sim_world);
    assert!(!h.placement(nth(1)).placeable);
}

#[test]
fn invalid_runway_disqualifies_the_whole_airport() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default();
    crate::units::ghost_make::create(&mut h, UNIT_TYPE_AIRPORT, Some(PlayerHandle::fixture(9)), 0., false, sim_world);
    h.blocked.push([10, 12]);
    preview_placement(&mut h, sim_world);
    assert_eq!(h.placement(nth(4)).tile, [10, 13]);
    assert!(h.records.iter().all(|(_, o)| !o.fields.mCanPlace));
}

#[test]
fn both_farm_types_take_their_slot_from_the_initial_cursor_tile() {
    let sim_world = &mut crate::World::new();
    let mut h = building(0, 1, sim_world);
    for kind in [UNIT_TYPE_FARM, UNIT_TYPE_ROBOTIC_FARM] {
        let g = h.create(h.class(kind), Some(PlayerHandle::fixture(9)), sim_world).unwrap();
        h.add(g);
    }
    preview_placement(&mut h, sim_world);
    assert_eq!(h.placement(nth(1)).tile, [10, 10]);
    assert_eq!(h.placement(nth(2)).tile, [8, 12]);
    assert_eq!(h.placement(nth(3)).tile, [10, 12]);
}

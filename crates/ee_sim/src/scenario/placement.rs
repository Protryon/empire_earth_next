//! `EESMObject::FindPlacement`, `IsNearTile` and `IsNearUnit`: where a Create effect puts a new unit (a free spot
//! that meets the object's area and nearness filters) and whether an object's units are near a tile or a unit. The
//! tile lists come from the world (`EEGetTilesNearPoint`, the side and corner tiles, an area's tiles) through
//! [`Host::tiles`]. Proximity checks borrow geometry until the next callback.
//! The membership tests the original made with `std::find` over vectors are set lookups here (the same
//! answers; no set is ever iterated).

use crate::ids::{ClassId, SavedUnitId, UnitHandle};
use crate::scenario::host::ScenarioRead;
use crate::units::uu_tiles::TileSquare;
use std::collections::HashSet;

use crate::scenario::area::{AreaPoint, EeScenarioAreaRecord};
use crate::scenario::area_fields::NO_TILE;
use crate::scenario::condition::shuffle;
use crate::scenario::fields::EeScenarioObjectFields;
use crate::scenario::ftol;
use crate::scenario::host::*;

/// Initial inputs to one placement attempt. A retry takes another snapshot
/// because evaluating nearby objects may have changed the area or filter.
pub(crate) struct Search {
    pub object: crate::ids::ScenarioElementId,
    pub fields: EeScenarioObjectFields,
    pub area: Option<EeScenarioAreaRecord>,
}

impl Search {
    pub(super) fn read(lists: &super::store::ScenarioLists<'_>, object: crate::ids::ScenarioElementId) -> Self {
        let fields = lists.object_by_id(object).expect("live object").fields;
        let area = lists.area(fields.area as usize).map(|a| a.fields.record());
        Self { object, fields, area }
    }
}

/// A scenario stores this selector as a full word. Unrecognized values
/// never satisfy a proximity test and clear a living unit's source tiles.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NearMode {
    Sight,
    Reach,
    Adjacent,
    Unknown,
}

impl NearMode {
    pub(super) fn from_record(raw: u32) -> Self {
        match raw {
            0 => Self::Sight,
            1 => Self::Reach,
            2 => Self::Adjacent,
            _ => Self::Unknown,
        }
    }
}

/// A missing or dead unit reuses the previous tiles. A live unit with
/// no applicable geometry clears them, even when its radius is zero.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PlacementSource {
    Reuse,
    Clear,
    Radius(i32, i32, f32),
    Adjacent(i32, i32, i32),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TileQuery {
    NearPoint(i32, i32, f32),
    Side(i32, i32, i32),
    Corner(i32, i32, i32),
    Area(u32),
}

/// What [`find_placement`] answers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Placement {
    None,
    /// The location is written.
    Found,
    /// Not found: to be tried again without the random tries, as a search of its own.
    Retry,
}

#[derive(Clone, Copy)]
enum Target {
    Unit { id: SavedUnitId, from_unit: bool },
    Tile((i32, i32)),
}

#[derive(Debug, PartialEq)]
pub enum ReachTarget<T = Option<UnitHandle>> {
    Unit(T),
    Tile((i32, i32)),
}

#[derive(Debug, PartialEq)]
pub enum NearStep {
    Done(bool),
    Evaluate(u32),
    Reach(UnitHandle, ReachTarget),
}

/// Only the index and original count survive a reach callback. The next
/// element and its player bucket must come from the newly published list.
pub struct NearScan {
    object: u32,
    target: Target,
    mode: NearMode,
    evaluate_from: Option<SavedUnitId>,
    next: usize,
    count: Option<usize>,
}

pub(super) trait Proximity {
    fn members(&self, object: u32) -> &[u32];
    fn exists(&self, id: SavedUnitId) -> bool;
    /// The unit's tile, `None` off the map ((0, 0) without a unit).
    fn unit_tile(&self, id: SavedUnitId) -> Option<(i32, i32)>;
    fn line_of_sight(&self, id: SavedUnitId) -> f32;
    fn nearest_tile(&self, id: SavedUnitId, other: SavedUnitId) -> (i32, i32);
    fn footprint_distance(&self, id: SavedUnitId, tile: (i32, i32)) -> f32;
    fn complex(&self, id: SavedUnitId) -> Option<UnitHandle>;
    fn handle(&self, id: SavedUnitId) -> Option<UnitHandle>;
}

#[cfg(not(test))]
impl Proximity for super::world_views::ScenarioRecords<'_> {
    fn members(&self, object: u32) -> &[u32] {
        use crate::world::unit_arrays::VecMember;
        self.current_lists().object(object as usize).expect("live object").units.as_slice()
    }
    fn exists(&self, id: SavedUnitId) -> bool {
        self.saved(id.raw()).object_unit().is_some()
    }
    fn unit_tile(&self, id: SavedUnitId) -> Option<(i32, i32)> {
        self.saved(id.raw()).unit_tile()
    }
    fn line_of_sight(&self, id: SavedUnitId) -> f32 {
        self.saved(id.raw()).line_of_sight()
    }
    fn nearest_tile(&self, id: SavedUnitId, other: SavedUnitId) -> (i32, i32) {
        self.saved(id.raw()).nearest_tile(other.raw())
    }
    fn footprint_distance(&self, id: SavedUnitId, tile: (i32, i32)) -> f32 {
        self.saved(id.raw()).footprint_distance(tile)
    }
    fn complex(&self, id: SavedUnitId) -> Option<UnitHandle> {
        self.complex_handle(id.raw())
    }
    fn handle(&self, id: SavedUnitId) -> Option<UnitHandle> {
        self.saved(id.raw()).handle
    }
}

impl NearScan {
    fn new(object: u32, target: Target, mode: NearMode) -> Self {
        let evaluate_from = match target {
            Target::Unit { id, .. } => Some(id),
            Target::Tile(_) => None,
        };
        Self { object, target, mode, evaluate_from, next: 0, count: None }
    }

    pub(super) fn step(&mut self, records: &impl Proximity) -> NearStep {
        if let Some(id) = self.evaluate_from.take() {
            if records.unit_tile(id).is_none() {
                return NearStep::Done(false);
            }
            return NearStep::Evaluate(self.object);
        }
        let members = records.members(self.object);
        let count = *self.count.get_or_insert(members.len());
        // A reach callback can replace the list. A shorter list ends
        // the scan, and a longer one cannot extend the original walk.
        while self.next < count.min(members.len()) {
            let other = SavedUnitId::new(members[self.next]);
            self.next += 1;
            if !records.exists(other) {
                continue;
            }
            let (source, target, distance) = match self.target {
                Target::Unit { id, from_unit } => {
                    if other == id || records.unit_tile(other).is_none() {
                        continue;
                    }
                    let (ox, oy) = records.nearest_tile(id, other);
                    let (x, y) = records.nearest_tile(other, id);
                    let (dx, dy) = (ox.wrapping_sub(x), oy.wrapping_sub(y));
                    let distance = dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy)) as f32;
                    let (a, b) = if from_unit { (id, other) } else { (other, id) };
                    (a, ReachTarget::Unit(b), distance)
                }
                Target::Tile(tile) => (other, ReachTarget::Tile(tile), records.footprint_distance(other, tile)),
            };
            match self.mode {
                NearMode::Sight => {
                    let range = records.line_of_sight(source);
                    if distance <= range * range {
                        return NearStep::Done(true);
                    }
                }
                NearMode::Reach => {
                    let unit = records.complex(source);
                    if let Some(unit) = unit {
                        let target = match target {
                            ReachTarget::Unit(id) => ReachTarget::Unit(records.handle(id)),
                            ReachTarget::Tile(tile) => ReachTarget::Tile(tile),
                        };
                        return NearStep::Reach(unit, target);
                    }
                }
                NearMode::Adjacent if distance <= 2.0 => return NearStep::Done(true),
                NearMode::Adjacent | NearMode::Unknown => {}
            }
        }
        NearStep::Done(false)
    }

    fn run(mut self, h: &mut impl Host, sim_world: &mut crate::World) -> bool {
        loop {
            match h.proximity(&mut self, sim_world) {
                NearStep::Done(result) => return result,
                NearStep::Evaluate(object) => {
                    h.evaluate_members(object, false, sim_world);
                }
                NearStep::Reach(unit, target) => {
                    if h.reaches(unit, target, sim_world) {
                        return true;
                    }
                    if self.count == Some(self.next) {
                        return false;
                    }
                }
            }
        }
    }
}

/// Evaluate the object after checking that the reference unit is on the map.
pub fn near_unit<H: Host>(
    h: &mut H,
    object: u32,
    unit: SavedUnitId,
    mode: NearMode,
    from_unit: bool,
    sim_world: &mut crate::World,
) -> bool {
    NearScan::new(object, Target::Unit { id: unit, from_unit }, mode).run(h, sim_world)
}

/// Use the object's existing list without evaluating it.
pub fn near_tile<H: Host>(
    h: &mut H,
    object: u32,
    tile: (i32, i32),
    mode: NearMode,
    sim_world: &mut crate::World,
) -> bool {
    NearScan::new(object, Target::Tile(tile), mode).run(h, sim_world)
}

/// The map's tiles as the original walks them: `width` diagonal rows of `height` tiles from (row, row + height),
/// x up and y down; with `pairs`, each tile followed by its neighbour (x + 1, y).
fn map_walk(height: u32, width: u32, pairs: bool, mut visit: impl FnMut((i32, i32))) {
    for row in 0..width {
        let (mut x, mut y) = (row as i32, row.wrapping_add(height) as i32);
        for _ in 0..height {
            visit((x, y));
            if pairs {
                visit((x.wrapping_add(1), y));
            }
            x = x.wrapping_add(1);
            y = y.wrapping_sub(1);
        }
    }
}

fn set_of(tiles: &[(i32, i32)]) -> HashSet<(i32, i32)> {
    tiles.iter().copied().collect()
}

/// `EESMObject::FindPlacement(unit_type, location, try_random)`'s body for object `f` with its area (`area`: the
/// record of `GetArea(f.area)`, `None` for no area): a free spot for a unit of the type, written into `location` as
/// the original wrote it (also where it then answers false). Random tries (25 tiles) for a 'not in the area'
/// (with `try_random`) or 'not near' filter, else every tile of the area and near the object's units; the
/// candidates shuffled; the first the type's footprint fits on (a larger unit also needs its far corner among the
/// candidates; types 0x24 and 0x41 a dry tile around them). [`Placement::Retry`] asks the caller for the
/// retry without random tries.
pub fn find_placement<H: Host>(
    h: &mut H,
    f: &EeScenarioObjectFields,
    area: Option<&EeScenarioAreaRecord>,
    unit_type: ClassId,
    try_random: bool,
    location: &mut [f32; 2],
    sim_world: &mut crate::World,
) -> Placement {
    let object = f.near_object;
    let mode = NearMode::from_record(f.near_mode);
    let has_object = h.selection_check(object, sim_world).is_some();
    let area_id = f.area;
    let (height, width) = h.map_size(sim_world);
    let (height, width) = (height as u32, width as u32);
    let (in_area, near) = (f.in_area_check, f.near_check);
    let mut candidates: Vec<(i32, i32)> = Vec::new();
    let mut found = false;
    let mut tried_random = false;
    if (try_random && in_area == 2 && area.is_some()) || (near == 2 && has_object) {
        tried_random = true;
        if near == 2 && has_object {
            h.evaluate_members(object, false, sim_world);
        }
        for _ in 0..25 {
            let a = h.read(ScenarioRead::Random(0, width.wrapping_sub(1) as i32), sim_world) as i32;
            let b = h.read(ScenarioRead::Random(0, height.wrapping_sub(1) as i32), sim_world) as i32;
            let x = b.wrapping_add(a);
            let y = (height as i32).wrapping_add(b).wrapping_sub(a);
            let mut allowed = true;
            if in_area == 2
                && area.is_some()
                && h.area_contains(area_id, AreaPoint::Tile(ftol(x as f32), ftol(y as f32)), sim_world)
                    .expect("live area")
            {
                allowed = false;
            }
            if near == 2 && has_object && near_tile(h, object, (x, y), mode, sim_world) {
                allowed = false;
            }
            if allowed {
                candidates.push((x, y));
            }
        }
    } else {
        let mut no_area = false;
        let mut area_tiles: Vec<(i32, i32)> = Vec::new();
        let mut object_tiles: Vec<(i32, i32)> = Vec::new();
        // `theTiles` and `theOtherTiles`: a unit's lists, which a missing or dead unit leaves as they were (the area's
        // own tiles at first), and the loop appends them all the same
        let mut tiles: Vec<(i32, i32)> = Vec::new();
        let mut other: Vec<(i32, i32)> = Vec::new();
        match area {
            Some(a) if in_area == 1 => {
                if a.is_unset() {
                    no_area = true;
                    *location = [NO_TILE as f32; 2];
                    found = true;
                } else if !a.is_off_map() {
                    area_tiles = h.tiles(TileQuery::Area(area_id), sim_world);
                }
            }
            Some(a) if in_area == 2 => {
                // every map tile outside the area (each with its neighbour)
                if !a.is_unset() && a.select_mode != 0 {
                    tiles = h.tiles(TileQuery::Area(area_id), sim_world);
                }
                let inside = set_of(&tiles);
                map_walk(height, width, true, |(x, y)| {
                    let keep = if a.is_unset() {
                        true
                    } else if a.select_mode == 0 {
                        !h.area_contains(area_id, AreaPoint::Tile(x, y), sim_world).expect("live area")
                    } else {
                        !inside.contains(&(x, y))
                    };
                    if keep {
                        area_tiles.push((x, y));
                    }
                });
            }
            _ => {}
        }
        if near != 0
            && has_object
            && ((h.selection_check(object, sim_world).is_some_and(|check| check != 0)
                && h.read(ScenarioRead::ObjectUnitCount(object as i32), sim_world) > 0)
                || h.evaluate_members(object, false, sim_world))
        {
            for source in h.placement_sources(object, mode, sim_world) {
                if source != PlacementSource::Reuse {
                    tiles.clear();
                    other.clear();
                }
                match source {
                    PlacementSource::Radius(x, y, radius) if radius > 0.0 => {
                        tiles = h.tiles(TileQuery::NearPoint(x, y, radius), sim_world);
                    }
                    PlacementSource::Adjacent(x, y, size) => {
                        tiles = h.tiles(TileQuery::Side(x, y, size), sim_world);
                        other = h.tiles(TileQuery::Corner(x, y, size), sim_world);
                    }
                    _ => {}
                }
                object_tiles.extend_from_slice(&tiles);
                object_tiles.extend_from_slice(&other);
            }
            if near == 2 {
                // every map tile not near the units
                let near_tiles = set_of(&object_tiles);
                object_tiles.clear();
                map_walk(height, width, false, |t| {
                    if !near_tiles.contains(&t) {
                        object_tiles.push(t);
                    }
                });
            }
        }
        if in_area == 0 {
            if near != 0 {
                candidates = object_tiles;
            }
        } else if near == 0 {
            candidates = area_tiles;
        } else {
            let near_tiles = set_of(&object_tiles);
            candidates = area_tiles.into_iter().filter(|t| near_tiles.contains(t)).collect();
        }
        if no_area {
            return Placement::Found;
        }
    }
    let size = h.class_tile_size(unit_type, sim_world);
    shuffle(h, &mut candidates, sim_world);
    let mut lookup: Option<HashSet<(i32, i32)>> = None;
    for &(x, y) in &candidates {
        if found {
            break;
        }
        if !h.block_takes(unit_type, TileSquare::new([x, y], size), sim_world) {
            continue;
        }
        if size == 1 {
            found = true;
            *location = [x as f32, y as f32];
            continue;
        }
        let corner = (size.wrapping_sub(1).wrapping_add(x), size.wrapping_sub(1).wrapping_add(y));
        if lookup.get_or_insert_with(|| set_of(&candidates)).contains(&corner) {
            found = true;
            *location = [x as f32, y as f32];
        }
        // a dock or navy yard touches dry land; the yard's test does not depend on the corner (nor writes the location)
        use ee_data::known::unit::{B_DOCK, B_NAVY_YARD};
        if (found && unit_type == B_DOCK) || unit_type == B_NAVY_YARD {
            found = false;
            'dry: for tx in x.wrapping_sub(1)..=x.wrapping_add(size) {
                for ty in y.wrapping_sub(1)..=y.wrapping_add(size) {
                    if h.dry_tile([tx, ty], sim_world) {
                        found = true;
                        break 'dry;
                    }
                }
            }
        }
    }
    if found {
        Placement::Found
    } else if try_random && tried_random {
        Placement::Retry
    } else {
        Placement::None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    /// A 4 x 3 map (height 4, width 3: x + y from 4 to 10), units by id: (alive, tile, line of sight, range, size,
    /// in reach), object 1's units, the area's tiles, scripted random draws, blocked and wet tiles; a log of the
    /// world calls.
    type Unit = (bool, (i32, i32), f32, f32, i32, bool);

    struct World {
        units: BTreeMap<u32, Unit>,
        object: Vec<u32>,
        selected_by: u32,
        area: Vec<(i32, i32)>,
        draws: Vec<i64>,
        blocked: Vec<(i32, i32)>,
        dry: Vec<(i32, i32)>,
        log: Vec<String>,
    }

    fn world() -> World {
        let mut units = BTreeMap::new();
        units.insert(5, (true, (6, 1), 1.5, 2.0, 1, true));
        units.insert(6, (true, (2, 6), 0.0, 0.0, 2, false));
        units.insert(7, (false, (0, 0), 9.0, 9.0, 1, true)); // dead
        World {
            units,
            object: vec![5],
            selected_by: 0,
            area: vec![(5, 2), (6, 2), (5, 3)],
            draws: vec![],
            blocked: vec![],
            dry: vec![],
            log: vec![],
        }
    }

    impl Proximity for World {
        fn members(&self, _: u32) -> &[u32] {
            &self.object
        }
        fn exists(&self, id: SavedUnitId) -> bool {
            self.units.contains_key(&id.raw())
        }
        fn complex(&self, id: SavedUnitId) -> Option<UnitHandle> {
            UnitHandle::from_u64(id.raw().into())
        }
        fn handle(&self, id: SavedUnitId) -> Option<UnitHandle> {
            UnitHandle::from_u64(id.raw().into())
        }
        fn unit_tile(&self, id: SavedUnitId) -> Option<(i32, i32)> {
            self.units.get(&id.raw()).map_or(Some((0, 0)), |u| (u.1 .0 != NO_TILE).then_some(u.1))
        }
        fn line_of_sight(&self, id: SavedUnitId) -> f32 {
            self.units.get(&id.raw()).map_or(0.0, |u| u.2)
        }
        fn nearest_tile(&self, id: SavedUnitId, _: SavedUnitId) -> (i32, i32) {
            self.unit_tile(id).expect("a placed unit")
        }
        fn footprint_distance(&self, id: SavedUnitId, (x, y): (i32, i32)) -> f32 {
            let (tx, ty) = self.unit_tile(id).expect("a placed unit");
            let (dx, dy) = ((tx - x) as f32, (ty - y) as f32);
            dx * dx + dy * dy
        }
    }

    impl Host for World {
        fn selection_check(&self, object: u32, _world: &crate::World) -> Option<u32> {
            (object == 1).then_some(self.selected_by)
        }
        fn evaluate_members(&mut self, object: u32, include_dead: bool, _world: &mut crate::World) -> bool {
            assert!(!include_dead);
            self.log.push(format!("evaluate {object}"));
            true
        }
        fn area_contains(&mut self, _index: u32, point: AreaPoint, _world: &crate::World) -> Option<bool> {
            let AreaPoint::Tile(x, y) = point else { panic!("expected tile") };
            self.log.push(format!("contains {x} {y}"));
            Some(self.area.contains(&(x, y)))
        }
        fn dry_tile(&self, [x, y]: [i32; 2], _world: &crate::World) -> bool {
            self.dry.contains(&(x, y))
        }
        fn class_tile_size(&self, class: ClassId, _world: &crate::World) -> i32 {
            if matches!(class.raw(), 0x41 | 2) {
                2
            } else {
                1
            }
        }
        fn block_takes(&self, class: ClassId, square: TileSquare, world: &crate::World) -> bool {
            assert_eq!(square.side, self.class_tile_size(class, world));
            let [x, y] = square.origin;
            !self.blocked.contains(&(x, y))
        }
        fn map_size(&mut self, _sim_world: &crate::World) -> (i32, i32) {
            (4, 3)
        }
        fn proximity(&mut self, scan: &mut NearScan, _sim_world: &crate::World) -> NearStep {
            scan.step(self)
        }
        fn reaches(&mut self, unit: UnitHandle, target: ReachTarget, _sim_world: &mut crate::World) -> bool {
            let u = self.units[&u32::try_from(unit.raw()).unwrap()];
            u.5 && match target {
                ReachTarget::Unit(_) => true,
                ReachTarget::Tile((x, _)) => x == u.1 .0,
            }
        }
        fn placement_sources(
            &mut self,
            _object: u32,
            mode: NearMode,
            _sim_world: &crate::World,
        ) -> Vec<PlacementSource> {
            self.object
                .iter()
                .map(|id| {
                    let Some(&(true, (x, y), sight, range, size, _)) = self.units.get(id) else {
                        return PlacementSource::Reuse;
                    };
                    match mode {
                        NearMode::Sight => PlacementSource::Radius(x, y, sight),
                        NearMode::Reach => PlacementSource::Radius(x, y, range),
                        NearMode::Adjacent => PlacementSource::Adjacent(x, y, size),
                        NearMode::Unknown => PlacementSource::Clear,
                    }
                })
                .collect()
        }
        fn read(&mut self, op: ScenarioRead, _sim_world: &mut crate::World) -> i64 {
            match op {
                ScenarioRead::ObjectUnitCount(_a) => self.object.len() as i64,
                ScenarioRead::ObjectUnitAt(_a, b) => self.object[b as usize] as i64,
                ScenarioRead::Random(a, b) => {
                    self.log.push(format!("random {a} {b}"));
                    if self.draws.is_empty() {
                        0
                    } else {
                        self.draws.remove(0).min(b as i64)
                    }
                }
                _ => panic!("read {op:?}"),
            }
        }
        fn tiles(&mut self, op: TileQuery, _sim_world: &mut crate::World) -> Vec<(i32, i32)> {
            self.log.push(format!("tiles {op:?}"));
            match op {
                TileQuery::Area(_) => self.area.clone(),
                TileQuery::NearPoint(a, b, _) => vec![(a, b), (a + 1, b)],
                TileQuery::Side(a, b, _) => vec![(a - 1, b)],
                TileQuery::Corner(a, b, _) => vec![(a - 1, b - 1)],
            }
        }
    }

    fn object(in_area: u64, near: u64, mode: u64) -> EeScenarioObjectFields {
        EeScenarioObjectFields {
            area: 3,
            near_object: 1,
            in_area_check: in_area as _,
            near_check: near as _,
            near_mode: mode as _,
            ..Default::default()
        }
    }

    fn area(select_mode: u32, anchor: i32) -> EeScenarioAreaRecord {
        EeScenarioAreaRecord { select_mode, anchor_x: anchor, anchor_y: anchor, ..Default::default() }
    }

    fn place(
        w: &mut World,
        f: &EeScenarioObjectFields,
        a: Option<&EeScenarioAreaRecord>,
        t: ClassId,
        r: bool,
        sim_world: &mut crate::World,
    ) -> (Placement, [f32; 2]) {
        let mut at = [-1.0, -1.0];
        let result = find_placement(w, f, a, t, r, &mut at, sim_world);
        (result, at)
    }

    #[test]
    fn the_map_walk_is_the_originals() {
        let mut v = vec![];
        map_walk(2, 2, false, |t| v.push(t));
        assert_eq!(v, [(0, 2), (1, 1), (1, 3), (2, 2)]);
        let mut v = vec![];
        map_walk(1, 1, true, |t| v.push(t));
        assert_eq!(v, [(0, 1), (1, 1)]);
    }

    #[test]
    fn reach_resumes_on_the_current_list_with_the_initial_count() {
        let mut w = world();
        w.object = vec![6, 6];
        let mut scan = NearScan::new(1, Target::Tile((2, 6)), NearMode::Reach);
        assert_eq!(scan.step(&w), NearStep::Reach(UnitHandle::fixture(6), ReachTarget::Tile((2, 6))));
        w.object = vec![6, 5, 7];
        assert_eq!(scan.step(&w), NearStep::Reach(UnitHandle::fixture(5), ReachTarget::Tile((2, 6))));
        assert_eq!(scan.step(&w), NearStep::Done(false));
    }

    #[test]
    fn a_reach_callback_can_remove_the_remaining_candidates() {
        let mut w = world();
        w.object = vec![6, 5];
        let mut scan = NearScan::new(1, Target::Tile((2, 6)), NearMode::Reach);
        assert_eq!(scan.step(&w), NearStep::Reach(UnitHandle::fixture(6), ReachTarget::Tile((2, 6))));
        w.object.truncate(1);
        assert_eq!(scan.step(&w), NearStep::Done(false));
    }

    #[test]
    fn proximity_selectors_do_not_truncate_a_saved_word() {
        for (raw, mode) in [
            (0, NearMode::Sight),
            (1, NearMode::Reach),
            (2, NearMode::Adjacent),
            (0x1_0001, NearMode::Unknown),
            (u32::MAX, NearMode::Unknown),
        ] {
            assert_eq!(NearMode::from_record(raw), mode);
        }
    }

    #[test]
    fn near_a_unit_by_sight_reach_and_contact() {
        let sim_world = &mut crate::World::new();
        let mut w = world();
        // unit 6 at (2, 6) and object unit 5 at (6, 1): 16 + 25 = 41 apart; sight 1.5 too short
        assert!(!near_unit(&mut w, 1, SavedUnitId::new(6), NearMode::Sight, false, sim_world));
        assert_eq!(w.log, ["evaluate 1"]);
        w.units.get_mut(&5).unwrap().2 = 6.5;
        assert!(near_unit(&mut w, 1, SavedUnitId::new(6), NearMode::Sight, false, sim_world));
        // the unit's own sight (0) when from the unit
        assert!(!near_unit(&mut w, 1, SavedUnitId::new(6), NearMode::Sight, true, sim_world));
        // reach: unit 5 reaches, unit 6 does not
        assert!(near_unit(&mut w, 1, SavedUnitId::new(6), NearMode::Reach, false, sim_world));
        assert!(!near_unit(&mut w, 1, SavedUnitId::new(6), NearMode::Reach, true, sim_world));
        assert!(!near_unit(&mut w, 1, SavedUnitId::new(6), NearMode::Adjacent, false, sim_world));
        // the unit itself is skipped, an off-map unit is never near
        assert!(!near_unit(&mut w, 1, SavedUnitId::new(5), NearMode::Adjacent, false, sim_world));
        w.units.get_mut(&6).unwrap().1 = (NO_TILE, 0);
        w.log.clear();
        assert!(!near_unit(&mut w, 1, SavedUnitId::new(6), NearMode::Sight, false, sim_world));
        assert!(w.log.is_empty());
    }

    #[test]
    fn proximity_keeps_every_bit_of_a_saved_unit_across_callbacks() {
        // The low word collides with the other unit. Only the exact ID
        // is excluded when scanning the object's own members.
        let mut w = world();
        let id = SavedUnitId::new(0x8100_0005);
        w.units.insert(id.raw(), (true, (3, 4), 1., 1., 1, true));
        w.object = vec![id.raw(), 5];
        let mut scan = NearScan::new(1, Target::Unit { id, from_unit: true }, NearMode::Reach);
        assert_eq!(scan.step(&w), NearStep::Evaluate(1));
        assert_eq!(
            scan.step(&w),
            NearStep::Reach(UnitHandle::from_u64(id.raw().into()).unwrap(), ReachTarget::Unit(UnitHandle::from_u64(5)))
        );
        assert_eq!(scan.step(&w), NearStep::Done(false));
    }

    #[test]
    fn near_a_tile_by_sight_reach_and_contact() {
        let sim_world = &mut crate::World::new();
        let mut w = world();
        w.object = vec![9, 5];
        assert!(near_tile(&mut w, 1, (6, 2), NearMode::Sight, sim_world));
        assert!(!near_tile(&mut w, 1, (4, 1), NearMode::Sight, sim_world));
        assert!(near_tile(&mut w, 1, (6, 9), NearMode::Reach, sim_world));
        assert!(near_tile(&mut w, 1, (7, 2), NearMode::Adjacent, sim_world));
        assert!(!near_tile(&mut w, 1, (8, 1), NearMode::Adjacent, sim_world));
        assert!(!near_tile(&mut w, 1, (6, 1), NearMode::Unknown, sim_world));
        assert!(w.log.is_empty());
    }

    #[test]
    fn an_unset_area_places_at_no_tile_after_the_nearness_work() {
        let sim_world = &mut crate::World::new();
        let mut w = world();
        let (r, at) = place(&mut w, &object(1, 1, 2), Some(&area(0, NO_TILE)), ClassId::new(1), true, sim_world);
        assert_eq!((r, at), (Placement::Found, [-10000.0, -10000.0]));
        // the object evaluated and its tiles made, no shuffle
        assert_eq!(w.log, ["evaluate 1", "tiles Side(6, 1, 1)", "tiles Corner(6, 1, 1)"]);
    }

    #[test]
    fn in_the_area_a_shuffled_free_tile() {
        let sim_world = &mut crate::World::new();
        let mut w = world();
        w.draws = vec![1, 0];
        w.blocked = vec![(6, 2)];
        let (r, at) = place(&mut w, &object(1, 0, 0), Some(&area(1, 4)), ClassId::new(1), true, sim_world);
        // (5, 2), (6, 2), (5, 3) -> swap 1 with 1, swap 2 with 0: (5, 3), (6, 2), (5, 2)
        assert_eq!((r, at), (Placement::Found, [5.0, 3.0]));
        assert_eq!(w.log, ["tiles Area(3)", "random 0 1", "random 0 2"]);
        // off the map: no candidates, no retry without random tries
        let mut w = world();
        let (r, at) = place(&mut w, &object(1, 0, 0), Some(&area(1, -4)), ClassId::new(1), true, sim_world);
        assert_eq!((r, at), (Placement::None, [-1.0, -1.0]));
    }

    #[test]
    fn outside_the_area_every_map_tile_and_its_neighbour() {
        let sim_world = &mut crate::World::new();
        // select mode 0 asks the area per tile; the map has 12 tiles, 24 visits
        let mut w = world();
        let (r, _) = place(&mut w, &object(2, 0, 0), Some(&area(0, 4)), ClassId::new(1), false, sim_world);
        assert_eq!(r, Placement::Found);
        assert_eq!(w.log.iter().filter(|l| l.starts_with("contains")).count(), 24);
        // other modes leave out the area's own tiles: with every tile blocked, nothing (and no retry: not random)
        let mut w = world();
        let mut all = vec![];
        map_walk(4, 3, true, |t| all.push(t));
        w.blocked = all;
        let (r, _) = place(&mut w, &object(2, 0, 0), Some(&area(1, 4)), ClassId::new(1), false, sim_world);
        assert_eq!(r, Placement::None);
        assert_eq!(w.log[0], "tiles Area(3)");
    }

    #[test]
    fn near_the_objects_units_with_the_stale_lists_of_a_dead_unit() {
        let sim_world = &mut crate::World::new();
        // area check 2 (not random) leaves the area's tiles in the unit list; dead unit 7 appends them again
        let mut w = world();
        w.object = vec![7, 5];
        w.selected_by = 1;
        let mut all = vec![];
        map_walk(4, 3, true, |t| all.push(t));
        w.blocked = all.clone();
        let (r, _) = place(&mut w, &object(2, 1, 0), Some(&area(1, 4)), ClassId::new(1), false, sim_world);
        assert_eq!(r, Placement::None);
        // selected-by objects with units are not evaluated; sight 1.5 > 0: tiles near (6, 1)
        assert!(!w.log.iter().any(|l| l.starts_with("evaluate")));
        assert!(w.log.contains(&"tiles NearPoint(6, 1, 1.5)".to_string()));
        // range 2.0 for mode 1: the tiles near (6, 1), (7, 1), shuffled (the draw 1 keeps them)
        let mut w = world();
        w.draws = vec![1];
        let (r, at) = place(&mut w, &object(0, 1, 1), None, ClassId::new(1), true, sim_world);
        assert_eq!((r, at), (Placement::Found, [6.0, 1.0]));
        assert!(w.log.contains(&"tiles NearPoint(6, 1, 2.0)".to_string()));
    }

    #[test]
    fn not_near_tries_25_random_tiles_then_asks_for_the_retry() {
        let sim_world = &mut crate::World::new();
        let mut w = world();
        let mut all = vec![];
        map_walk(4, 3, true, |t| all.push(t));
        w.blocked = all;
        w.blocked.push((4, 4));
        let (r, _) = place(&mut w, &object(0, 2, 2), None, ClassId::new(1), true, sim_world);
        assert_eq!(r, Placement::Retry);
        // 25 tries of two draws (width - 1, height - 1); the draws 0 give (0, 4), not near (6, 1)
        assert_eq!(w.log[0], "evaluate 1");
        // (and the shuffle's draws for k = 2 and 3)
        assert_eq!(w.log.iter().filter(|l| *l == "random 0 2").count(), 26);
        assert_eq!(w.log.iter().filter(|l| *l == "random 0 3").count(), 26);
        // the 25 candidates shuffled: 24 draws (k = 1 .. 24)
        assert_eq!(w.log.iter().filter(|l| l.starts_with("random")).count(), 50 + 24);
        // without try_random the same work answers none
        let mut w2 = world();
        w2.blocked = w.blocked.clone();
        let (r, _) = place(&mut w2, &object(0, 2, 2), None, ClassId::new(1), false, sim_world);
        assert_eq!(r, Placement::None);
    }

    #[test]
    fn larger_units_need_their_far_corner_and_the_coastal_types_dry_land() {
        let sim_world = &mut crate::World::new();
        let mut w = world();
        // area (5, 2), (6, 2), (5, 3); size 2: (5, 2)'s corner (6, 3) is no candidate, nothing else either
        let (r, _) = place(&mut w, &object(1, 0, 0), Some(&area(1, 4)), ClassId::new(2), false, sim_world);
        assert_eq!(r, Placement::None);
        w.area.push((6, 3));
        let (r, at) = place(&mut w, &object(1, 0, 0), Some(&area(1, 4)), ClassId::new(2), false, sim_world);
        assert_eq!((r, at), (Placement::Found, [5.0, 2.0]));
        // 0x41 without dry land: none; with it found, the location the earlier corner's write or none
        let mut w = world();
        let (r, at) = place(&mut w, &object(1, 0, 0), Some(&area(1, 4)), ClassId::new(0x41), false, sim_world);
        assert_eq!((r, at), (Placement::None, [-1.0, -1.0]));
        w.dry = vec![(4, 1)];
        let (r, at) = place(&mut w, &object(1, 0, 0), Some(&area(1, 4)), ClassId::new(0x41), false, sim_world);
        assert_eq!((r, at), (Placement::Found, [-1.0, -1.0]));
    }
}

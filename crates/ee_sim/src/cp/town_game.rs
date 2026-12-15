//! The town's game host (Rust's whole: town_world.rs; the area's draws herd_world.rs `area_draw`) and the entry
//! points `EETown`'s members forward to. Absent from a test binary.

#![cfg(not(test))]

use std::ffi::c_void;

use super::herd::EeHerdPoint;
use super::town::{EeTownFields, EeTownUnit, Point, Town, TownHost};
use super::town_world;
use crate::astar::{continent_grid::EePoint, hull::EeHullPoint, objects};

use crate::astar::objects::AreaEdit;

struct Game {
    transition: (bool, bool),
    town: u64,
}

fn continent(id: u16) -> Option<u64> {
    crate::astar::world_view::cm()?.tables().tables[crate::astar::cm::EeAStarCmTable::Continents as usize]
        .get(id as usize)
        .copied()
        .filter(|&h| h != 0)
}

impl TownHost for Game {
    fn unit(&self, unit: u64) -> EeTownUnit {
        town_world::unit(unit).unwrap_or_default()
    }
    fn is_town_unit(&self, unit: u64) -> bool {
        town_world::ee_cp_town_is_town_unit(unit)
    }
    fn has_tiles(&self) -> bool {
        objects::with_area(self.town, |_, tiles| tiles.set.size() != 0).unwrap_or(false)
    }
    fn hull_contains(&self, (x, y): Point) -> bool {
        crate::astar::world_view::read_world(|w| {
            crate::astar::area_ops::hull_contains_in(w, self.town, EeHullPoint::new(x, y))
        })
    }
    fn hull_points(&self) -> Vec<Point> {
        objects::with_area(self.town, |rec, _| rec.hull_points().iter().map(|p| (p.x, p.y)).collect())
            .unwrap_or_default()
    }
    fn insert_tile(&mut self, (x, y): Point) {
        objects::with_area(self.town, |_, tiles| tiles.set.insert(EePoint { x, y }));
    }
    fn contains_tile(&self, (x, y): Point) -> bool {
        objects::with_area(self.town, |_, tiles| tiles.set.contains(EePoint { x, y })).unwrap_or(false)
    }
    fn remove_tile(&mut self, (x, y): Point) {
        objects::with_area(self.town, |_, tiles| tiles.set.remove(EePoint { x, y }));
    }
    fn tiles(&self, other: Option<u64>) -> Vec<Point> {
        let target = other.filter(|&h| h != 0).unwrap_or(self.town);
        let mut points = Vec::new();
        objects::with_area(target, |_, tiles| tiles.set.points(ee_base::sparse::set::PointList::All(1), &mut points));
        points.into_iter().map(|p| (p.x, p.y)).collect()
    }
    fn create(&mut self, points: &[Point]) {
        let points: Vec<_> = points.iter().map(|&(x, y)| EePoint { x, y }).collect();
        crate::astar::cm_host::area_create(self.town, &points);
    }
    fn set_hull(&mut self, points: &[Point]) {
        let points: Vec<_> = points.iter().map(|&(x, y)| EeHullPoint::new(x, y)).collect();
        objects::set_hull(self.town, &points);
    }
    fn clear_hull(&mut self) {
        objects::with_area(self.town, |rec, _| rec.clear_hull());
    }
    fn closest_hull(&self, (x, y): Point) -> Point {
        let q = crate::astar::world_view::read_world(|w| {
            crate::astar::area_ops::closest_in(w, self.town, EeHullPoint::new(x, y))
        })
        .unwrap_or_default();
        (q.x, q.y)
    }
    fn continent_at(&self, (x, y): Point) -> u16 {
        crate::astar::world_view::cm().map_or(0, |r| r.continent_id_at(x, y))
    }
    fn connected(&self, id: u16) -> Vec<u16> {
        crate::astar::world_view::cm().map(|r| crate::astar::cm_queries::adjacent_ids(r, id, true)).unwrap_or_default()
    }
    fn category(&self, id: u16) -> i64 {
        let Some(c) = continent(id) else { return -1 };
        objects::with_continent(c, |r| i64::from(r.category)).unwrap_or(0)
    }
    fn closest_points(&mut self, id: u16) -> Option<(Point, Point)> {
        let mut measurements = crate::astar::area_continent::Measurements::default();
        let result = crate::astar::world_view::with_manager(|world, manager| {
            let c = manager.record()?.table_at(crate::astar::cm::EeAStarCmTable::Continents, id as usize);
            if c == 0 {
                return None;
            }
            let (found, (a, b)) = measurements.closest_points(world, c, self.town);
            found.then_some(((a.x, a.y), (b.x, b.y)))
        });
        measurements.commit();
        result
    }
    fn find_patrol(&mut self, f: &mut EeTownFields) {
        town_world::find_patrol(self.town, f)
    }
    fn new_patrol(&mut self, f: &mut EeTownFields) {
        town_world::new_patrol(f)
    }
    fn set_patrol(&mut self, f: &EeTownFields, points: &[Point]) {
        town_world::set_patrol(f, points)
    }
    fn drop_patrol(&mut self, f: &mut EeTownFields) {
        town_world::drop_patrol(f)
    }
    fn flags(&self) -> (bool, bool) {
        self.transition
    }
}

fn town_random_point(town: u64, assets: std::sync::Arc<crate::world::game_hooks::SharedWorld>) -> EeHerdPoint {
    super::herd::random_area_point(&mut super::herd_world::Game {
        tick: (),
        assets,
        herd: town,
        runtime: Default::default(),
    })
}

fn edit_town<R>(edit: AreaEdit<EeTownFields>, body: impl FnOnce(&mut Town<'_, Game>) -> R) -> (u64, R) {
    edit.run(|town, fields, runtime| {
        let mut game = Game { town, transition: runtime.transition };
        (town, body(&mut Town::new(&mut game, fields)))
    })
}

fn with_town<R>(town: u64, body: impl FnOnce(&mut Town<'_, Game>) -> R) -> R {
    edit_town(AreaEdit::Update(town), body).1
}

/// `EETown::AddUnit`.
pub(crate) fn add_unit(town: u64, unit: u64) -> bool {
    with_town(town, |t| t.add_unit(unit))
}

/// `EETown::RemoveUnit`.
pub(crate) fn remove_unit(town: u64, unit: u64) -> bool {
    with_town(town, |t| t.remove_unit(unit))
}

/// `EETown::CanTake`.
pub(crate) fn can_take(town: u64, unit: u64) -> bool {
    with_town(town, |t| t.can_take(unit))
}

/// `EETown::Merge` snapshots both towns before entering the simulation.
pub(crate) fn ee_cp_town_merge(town: u64, other: u64) {
    AreaEdit::<EeTownFields>::Update(town).run_with(
        |world| world.towns().get(other).map(|obj| obj.town),
        |_, fields, runtime, source| {
            if let Some(source) = source {
                let mut game = Game { town, transition: runtime.transition };
                Town::new(&mut game, fields).merge(other, &source);
            }
        },
    );
}

/// `EETown::UpdateNearWater`.
pub(crate) fn update_near_water(town: u64) -> bool {
    with_town(town, |t| t.update_near_water())
}

/// `EETown::RefreshPatrolGroup`.
pub fn ee_cp_town_refresh_patrol_group(town: u64) {
    with_town(town, |t| t.refresh_patrol_group())
}

/// `EEAIArea::GetRandomPoint` (slot +0x20, by the area's kind: the town's, the herd's, the rectangle area's, else the
/// area's own). Was EEAIRectangleArea.cpp's.
pub fn ee_cp_area_random_point(area: *mut c_void) -> EeHerdPoint {
    use crate::astar::cm_inline::{area_sample, AreaSample};
    let h = area as u64;
    match area_sample(h, false) {
        AreaSample::Town(assets) => town_random_point(h, assets),
        AreaSample::Herd => super::herd_game::herd_random_point(h),
        AreaSample::Tiles { set, on_map, random } => {
            let p = crate::astar::cm_world::ee_astar_area_random_point(h, set, on_map, &random);
            EeHerdPoint { mX: p.x, mY: p.y }
        }
    }
}

/// `new EETown(player, id)`: allocated in `AreaTable`, the record value-initialized with its owner, then the
/// constructor's body. Its handle (the `EEAIArea*`).
pub fn new_town(player: u64, id: i32) -> u64 {
    edit_town(AreaEdit::Create(player), |t| {
        t.set_town_id(id);
        t.reset();
    })
    .0
}

/// `delete` of a town (0: nothing): `Reset`, then the area's hull and tile set.
///
/// # Safety
/// `h` 0 or a live town from [`new_town`], not used after.
pub fn delete_town(h: u64) {
    if h == 0 {
        return;
    }
    edit_town(AreaEdit::Delete(h), |t| t.reset());
}

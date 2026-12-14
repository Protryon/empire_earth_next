//! The town's game host (Rust's whole: town_world.rs; the area's draws herd_world.rs `area_draw`) and the entry
//! points `EETown`'s members forward to. Absent from a test binary.

#![cfg(not(test))]

use std::ffi::c_void;

use super::herd::{EeHerdIo, EeHerdPoint};
use super::town::{EeTownFields, EeTownUnit, Point, Town, TownHost};
use super::town_world;
use crate::astar::{continent_grid::EePoint, hull::EeHullPoint, objects};

struct Game {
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
        objects::with_area(self.town, |rec, _| crate::astar::area_ops::hull_contains(rec, EeHullPoint::new(x, y)))
            .unwrap_or(false)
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
        objects::with_area(self.town, |rec, _| crate::astar::area_ops::set_hull_points(rec, &points));
    }
    fn clear_hull(&mut self) {
        objects::with_area(self.town, |rec, _| rec.clear_hull());
    }
    fn closest_hull(&self, (x, y): Point) -> Point {
        let q = objects::with_area(self.town, |rec, _| {
            crate::astar::area_ops::closest_hull_point(rec, EeHullPoint::new(x, y))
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
        let c = continent(id)?;
        let (mut a, mut b) = (EeHullPoint::new(0, 0), EeHullPoint::new(0, 0));
        crate::astar::area_continent::ee_astar_area_closest_points_of(c, self.town, &mut a, &mut b)
            .then_some(((a.x, a.y), (b.x, b.y)))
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
        let flags = crate::cp::transition_flags();
        (flags & 1 != 0, flags & 2 != 0)
    }
}

fn town_random_point(town: u64) -> EeHerdPoint {
    super::herd::random_area_point(|op, v| {
        let mut io = EeHerdIo::default();
        io.v[..v.len()].copy_from_slice(v);
        let r = super::herd_world::area_op(town, op, &mut io).unwrap_or_else(|| super::herd_world::area_draw(op, &io));
        (r, io)
    })
}

/// Runs `body` over the live town `town`. As the herd's (herd_game.rs `with_herd`): the body works
/// on a copy of the town's record, which the World keeps meanwhile, and only the members the body changed are written
/// back (the patrol group's holders write `mPatrolGroup` in place, from inside the body's host calls).
fn with_town<R>(town: u64, body: impl FnOnce(&mut Town<'_, Game>) -> R) -> R {
    let before = crate::astar::objects::town_fields_get(town);
    let mut fields = before.unwrap_or_default();
    let mut game = Game { town };
    let result = {
        let mut t = Town::new(&mut game, &mut fields);
        body(&mut t)
    };
    if let Some(before) = before {
        crate::astar::objects::with_town_fields_mut(town, |stored| stored.merge_changed(&before, fields));
    }
    result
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

/// `EETown::Merge` of the town `other` (its record `o`).
pub fn ee_cp_town_merge(town: u64, other: u64, o: &EeTownFields) {
    let o = *o;
    with_town(town, |t| t.merge(other, &o))
}

/// `EETown::Reset`.
pub(crate) fn reset(town: u64) {
    with_town(town, |t| t.reset())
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
    use crate::astar::cm::EeAStarCmTable;
    use crate::astar::objects::{area_kind_of, AreaKind};
    let h = area as u64;
    use crate::astar::cm_world::{ee_astar_area_random_point, AreaPick};
    let pick = match area_kind_of(h) {
        Some(AreaKind::Town) => return town_random_point(h),
        Some(AreaKind::Herd) => return super::herd_game::herd_random_point(h),
        Some(AreaKind::Cm(EeAStarCmTable::RectangleAreas)) => AreaPick::OnMap,
        _ => AreaPick::Any,
    };
    let p = ee_astar_area_random_point(h, pick);
    EeHerdPoint { mX: p.x as _, mY: p.y as _ }
}

/// `new EETown(player, id)`: allocated in `AreaTable`, the record value-initialized with its owner, then the
/// constructor's body. Its handle (the `EEAIArea*`).
pub fn new_town(player: u64, id: i32) -> u64 {
    let h = crate::astar::objects::new_town_storage(player);
    crate::astar::objects::with_area(h, |a, _| a.area_type = 5); // kAIAreaTown
    with_town(h, |t| {
        t.set_town_id(id);
        t.reset();
    });
    h
}

/// `delete` of a town (0: nothing): `Reset`, then the area's hull and tile set.
///
/// # Safety
/// `h` 0 or a live town from [`new_town`], not used after.
pub fn delete_town(h: u64) {
    if h == 0 {
        return;
    }
    reset(h);
    crate::astar::objects::delete_town_storage(h);
}

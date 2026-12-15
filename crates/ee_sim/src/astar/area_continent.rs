//! `EEAIContinent::GetClosestPoints` (was EEAIContinent.cpp) and the slot's dispatch by the area's kind: a
//! continent's shore tile and another continent's hull outline point closest to each other, with its TEST ONLY
//! AREA 2 record; any other pair is `EEAIArea::GetClosestPoints` (area_ops.rs, AREA 1).

use crate::app::capture_record::{Geometry, Record};
use crate::astar::area_geom;
use crate::astar::area_ops::{self, points};
use crate::astar::hull::EeHullPoint;
use crate::astar::objects;

/// `kAIAreaContinent`
const CONTINENT: i32 = 1;

/// A single read of the two area bases and their optional continent shores.
/// The second area can be absent. A continent still produces its AREA 2 record.
struct Pair<'w> {
    first: &'w objects::EeAStarAreaObj,
    second: Option<&'w objects::EeAStarAreaObj>,
    shore: &'w [EeHullPoint],
    other_has_shore: bool,
}

impl<'w> Pair<'w> {
    fn read(world: &'w crate::World, a: u64, b: u64) -> Option<Self> {
        let areas = world.areas();
        let first = objects::area_ref_in(areas, world.towns(), a)?;
        let second = objects::area_ref_in(areas, world.towns(), b);
        let shore = |h| match areas.payload(h) {
            Some(objects::AreaPayload::Continent(c)) => c.rec.lists().map_or(&[][..], |l| l.shore()),
            _ => &[],
        };
        Some(Self { first, second, shore: shore(a), other_has_shore: !shore(b).is_empty() })
    }

    fn closest(&self, record: Option<&mut Record>) -> (bool, (EeHullPoint, EeHullPoint)) {
        let mut out = (EeHullPoint::default(), EeHullPoint::default());
        let ordinary = |out: &mut (EeHullPoint, EeHullPoint), record| {
            self.second.is_some_and(|other| {
                area_ops::closest_points(record, &self.first.tiles, &other.area, &other.tiles, &mut out.0, &mut out.1)
            })
        };
        if self.first.area.area_type != CONTINENT {
            return (ordinary(&mut out, record), out);
        }
        let other_continent = self.second.filter(|o| o.area.area_type == CONTINENT);
        let result = if let Some(other) = other_continent.filter(|_| !self.shore.is_empty() && self.other_has_shore) {
            if let Some(pair) = area_geom::closest_points_to_hull(self.shore, other.area.hull_points()) {
                out = pair;
            }
            true
        } else {
            ordinary(&mut out, None)
        };
        if let Some(record) = record {
            points(record, self.shore, false);
            record.i32(other_continent.is_some() as i32);
            record.i32(self.second.map_or(0, |o| o.tiles.set.size()));
            points(record, self.second.map_or(&[], |o| o.area.hull_points()), false);
            record.i32(result as i32);
            record.geom_point(out.0.x, out.0.y);
            record.geom_point(out.1.x, out.1.y);
        }
        (result, out)
    }
}

/// Both objects and the capture owner must belong to the same world. Commit
/// only after releasing that borrow, including for a nested continent fallback.
fn query<R: Default>(a: u64, b: u64, kind: Geometry, body: impl FnOnce(Pair<'_>, Option<&mut Record>) -> R) -> R {
    let mut record = None;
    let result = crate::world::game_hooks::with_world(|w| {
        let pair = Pair::read(w, a, b)?;
        let kind = match kind {
            Geometry::ClosestPoints if pair.first.area.area_type == CONTINENT => Geometry::ContinentClosestPoints,
            _ if pair.second.is_none() => return None,
            other => other,
        };
        record = w.shared.recording.active().then(|| Record::geometry(kind, w.shared.recording.clone()));
        Some(body(pair, record.as_mut()))
    });
    if let Some(record) = record {
        record.commit();
    }
    result.unwrap_or_default()
}

pub(crate) fn hull_distance_squared(a: u64, b: u64) -> f32 {
    query(a, b, Geometry::HullDistance, |pair, record| {
        let other = pair.second.expect("both hulls resolved");
        area_ops::measure_hulls(&pair.first.area, &other.area, record)
    })
}

pub fn closest_points_of(this: u64, other: u64) -> (bool, (EeHullPoint, EeHullPoint)) {
    query(this, other, Geometry::ClosestPoints, |pair, record| pair.closest(record))
}

/// `EEAIArea::GetClosestPoints` / `EEAIContinent::GetClosestPoints` for the C++ (the slot of `this`'s kind).
pub fn ee_astar_area_closest_points_of(
    this: u64,
    other: u64,
    out_this: &mut EeHullPoint,
    out_other: &mut EeHullPoint,
) -> bool {
    let (r, (a, b)) = closest_points_of(this, other);
    *out_this = a;
    *out_other = b;
    r
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::astar::{cm::EeAStarCmTable, continent_grid::EePoint};

    #[test]
    fn continents_use_shore_only_when_both_shores_exist() {
        let a = objects::new_object(EeAStarCmTable::Continents);
        let b = objects::new_object(EeAStarCmTable::Continents);
        for (h, x) in [(a, 0), (b, 10)] {
            objects::with_area(h, |rec, tiles| {
                rec.area_type = CONTINENT;
                tiles.set.create(&[
                    EePoint { x, y: 0 },
                    EePoint { x, y: 3 },
                    EePoint { x: x + 2, y: 0 },
                    EePoint { x: x + 2, y: 3 },
                ]);
                rec.update_hull(&tiles.set, 1);
            })
            .unwrap();
        }
        let shore = EeHullPoint::new(0, 3);
        objects::with_continent(a, |c| c.lists_mut().add_shore_tile(shore)).unwrap();
        let fallback = closest_points_of(a, b);
        assert!(fallback.0);
        assert_ne!(fallback.1 .0, shore);
        objects::with_continent(b, |c| c.lists_mut().add_shore_tile(EeHullPoint::new(10, 1))).unwrap();
        assert_eq!(closest_points_of(a, b).1 .0, shore);
        assert!(hull_distance_squared(a, b) > 0.);
        objects::free_object(b);
        assert_eq!(closest_points_of(a, b), Default::default());
        assert_eq!(hull_distance_squared(a, b), 0.);
        objects::free_object(a);
    }
}

//! `EEAIContinent::GetClosestPoints` (was EEAIContinent.cpp) and the slot's dispatch by the area's kind: a
//! continent's shore tile and another continent's hull outline point closest to each other, with its TEST ONLY
//! AREA 2 record; any other pair is `EEAIArea::GetClosestPoints` (area_ops.rs, AREA 1).

use crate::app::capture_record::{Geometry, Record};
use crate::astar::area_geom;
use crate::astar::area_ops::{self, points};
use crate::astar::hull::EeHullPoint;
use crate::astar::kinds::AreaType;
use crate::astar::objects::{self, AreaKey};
use crate::ids::AreaRef;

/// A single read of the two area bases and their optional continent shores.
/// The second area can be absent. A continent still produces its AREA 2 record.
struct Pair<'w> {
    first: &'w objects::EeAStarAreaObj,
    second: Option<&'w objects::EeAStarAreaObj>,
    shore: &'w [EeHullPoint],
    other_has_shore: bool,
}

impl<'w> Pair<'w> {
    fn read(world: &'w crate::World, a: impl AreaKey, b: impl AreaKey) -> Option<Self> {
        let areas = world.areas();
        let [a, b] = [a.find(areas, world.towns()), b.find(areas, world.towns())];
        let first = objects::area_ref_in(areas, world.towns(), a)?;
        let second = objects::area_ref_in(areas, world.towns(), b);
        let shore = |area: Option<AreaRef>| match areas.payload(area.and_then(AreaRef::pathing)) {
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
        if self.first.area.area_type != Some(AreaType::Continent) {
            return (ordinary(&mut out, record), out);
        }
        let other_continent = self.second.filter(|o| o.area.area_type == Some(AreaType::Continent));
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

/// Build geometry records in query order against the same arena snapshot.
/// The caller releases its borrow before flushing them to the session.
#[derive(Default)]
pub(crate) struct Measurements(Vec<Record>);

impl Measurements {
    fn query<R: Default>(
        &mut self,
        w: &crate::World,
        a: impl AreaKey,
        b: impl AreaKey,
        kind: Geometry,
        body: impl FnOnce(Pair<'_>, Option<&mut Record>) -> R,
    ) -> R {
        let Some(pair) = Pair::read(w, a, b) else { return R::default() };
        let kind = match kind {
            Geometry::ClosestPoints if pair.first.area.area_type == Some(AreaType::Continent) => {
                Geometry::ContinentClosestPoints
            }
            _ if pair.second.is_none() => return R::default(),
            other => other,
        };
        let mut record = w.shared.recording.active().then(|| Record::geometry(kind, w.shared.recording.clone()));
        let result = body(pair, record.as_mut());
        if let Some(record) = record {
            self.0.push(record)
        }
        result
    }

    pub(crate) fn hull_distance_squared(&mut self, w: &crate::World, a: impl AreaKey, b: impl AreaKey) -> f32 {
        self.query(w, a, b, Geometry::HullDistance, |pair, record| {
            let other = pair.second.expect("both hulls resolved");
            area_ops::measure_hulls(&pair.first.area, &other.area, record)
        })
    }

    pub(crate) fn closest_points(
        &mut self,
        w: &crate::World,
        a: impl AreaKey,
        b: impl AreaKey,
    ) -> (bool, (EeHullPoint, EeHullPoint)) {
        self.query(w, a, b, Geometry::ClosestPoints, |pair, record| pair.closest(record))
    }

    pub(crate) fn commit(self) {
        for record in self.0 {
            record.commit();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::astar::{cm::EeAStarCmTable, continent_grid::TilePoint};

    #[test]
    fn continents_use_shore_only_when_both_shores_exist() {
        let mut world = crate::World::new();
        let closest_points_of = |w: &crate::World, a, b| {
            let mut query = Measurements::default();
            let result = query.closest_points(w, a, b);
            query.commit();
            result
        };
        let hull_distance_squared = |w: &crate::World, a, b| {
            let mut query = Measurements::default();
            let result = query.hull_distance_squared(w, a, b);
            query.commit();
            result
        };
        let (_, a) = world.areas_mut().alloc(EeAStarCmTable::Continents);
        let (_, b) = world.areas_mut().alloc(EeAStarCmTable::Continents);
        for (h, x) in [(a, 0), (b, 10)] {
            objects::with_area_in(&mut world, h, |rec, tiles| {
                rec.area_type = Some(AreaType::Continent);
                tiles.set.create(&[
                    TilePoint { x, y: 0 },
                    TilePoint { x, y: 3 },
                    TilePoint { x: x + 2, y: 0 },
                    TilePoint { x: x + 2, y: 3 },
                ]);
                rec.update_hull(&tiles.set, 1);
            })
            .unwrap();
        }
        let shore = EeHullPoint::new(0, 3);
        objects::with_continent_in(&mut world, a, |c| c.lists_mut().add_shore_tile(shore)).unwrap();
        let fallback = closest_points_of(&world, a, b);
        assert!(fallback.0);
        assert_ne!(fallback.1 .0, shore);
        objects::with_continent_in(&mut world, b, |c| c.lists_mut().add_shore_tile(EeHullPoint::new(10, 1))).unwrap();
        assert_eq!(closest_points_of(&world, a, b).1 .0, shore);
        assert!(hull_distance_squared(&world, a, b) > 0.);
        assert!(world.areas_mut().free_by_handle(b));
        assert_eq!(closest_points_of(&world, a, b), Default::default());
        assert_eq!(hull_distance_squared(&world, a, b), 0.);
        assert!(world.areas_mut().free_by_handle(a));
    }
}

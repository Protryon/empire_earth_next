//! Forest regrowth in simulation order. Only spawning a tree leaves the world borrow.

use crate::astar::{cm_host, cm_io, cm_queries::CmArea, continent_grid::TilePoint, world_view::RegisteredManager};
use crate::units::rec;
use crate::World;

/// The next tree and the remaining draws. Keep the original stream and
/// clock, but resolve the forest again after every unit creation.
pub(crate) struct Regrowth {
    pub tile: [i32; 2],
    forest: u64,
    origin: TilePoint,
    radius: i32,
    remaining: i32,
    random: std::sync::Arc<ee_base::random::RandomStream>,
    clock: std::sync::Arc<crate::units::physics_save::SessionClock>,
}

impl Regrowth {
    pub(crate) fn begin(world: &mut World, unit: u64, by: u64) -> Option<Self> {
        let source = rec::unit_and_class_in(world, unit);
        let kind = source.and_then(|(_, c)| c).map_or(0, |c| c.fields.mUnitType);
        if matches!(kind, 0x2fb | 0x306 | 0x307 | 0x340..=0x345 | 0x348 | 0x24b | 0x24c) {
            return None;
        }
        let forest = RegisteredManager::in_world(world).record().expect("live continent manager").unit_area_at_in(
            world,
            CmArea::Forest,
            unit,
        );
        let area = world.areas().forest(forest)?;
        let clock = world.shared.clock.clone();
        let now = clock.simulation_snapshot().map_or(0, |p| p.mGameTime);
        if area.rec.next_renewal > now as u32 || area.base.tiles.set.size() <= 1 {
            return None;
        }

        let origin = source.map_or(TilePoint { x: 0, y: 0 }, |(u, _)| TilePoint { x: u.rts.mTileX, y: u.rts.mTileY });
        let random = world.shared.random.clone();
        let citizen = rec::unit_and_class_in(world, by)
            .and_then(|(_, c)| c)
            .is_some_and(|c| matches!(c.fields.mCategory, 6 | 0x16));
        let (radius, count) = if citizen { (random.generate_int(0, 2), random.generate_int(1, 2)) } else { (3, 3) };
        // The second containment check records the hull query even though
        // the forest lookup just tested the same tile.
        let remaining = if cm_host::contains_in(world, forest, origin) { count } else { 0 };
        Self { tile: [0; 2], forest, origin, radius, remaining, random, clock }.next(world)
    }

    /// Commit the created complex unit before drawing another tile.
    pub(crate) fn created(self, world: &mut World, unit: u64) -> Option<Self> {
        if let Some(link) = world.units().get_by_handle(unit).and_then(|u| u.unit.mComplexUnit) {
            if let Some(complex) = world.units_mut().get_mut(link) {
                complex.complex.mIsRegrowing = true;
            }
        }
        self.next(world)
    }

    fn next(mut self, world: &mut World) -> Option<Self> {
        if self.remaining == 0 {
            let now = self.clock.simulation_snapshot().map_or(0, |p| p.mGameTime);
            let next = now.wrapping_add(self.random.generate_int(125_000, 275_000));
            cm_io::set_forest_next_renewal_in(world, self.forest, next as u32);
            return None;
        }
        self.remaining -= 1;
        let TilePoint { x, y } = self.origin;
        let r = self.radius;
        self.tile = [x, y];
        for _ in 0..11 {
            let ty = self.random.generate_int((y - r).max(0), y + r);
            let tx = self.random.generate_int((x - r).max(0), x + r);
            if cm_host::contains_in(world, self.forest, TilePoint { x: tx, y: ty }) {
                self.tile = [tx, ty];
                break;
            }
        }
        Some(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::astar::cm::EeAStarCmTable as Table;
    use crate::astar::continent::EeAStarContinentList;
    use crate::astar::objects::AreaPayload;
    use crate::world::{Unit, UnitClass};
    use ee_base::random::URandom;

    fn fixture() -> (World, u64, u64) {
        let mut world = World::new();
        let (_, land) = world.areas_mut().alloc(Table::Continents);
        let Some(AreaPayload::Continent(c)) = world.areas_mut().payload_mut(land) else { panic!() };
        c.rec.lists_mut().add_id(EeAStarContinentList::Forests, 1);
        let (_, forest) = world.areas_mut().alloc(Table::Forests);
        let points: Vec<_> = (0..7).flat_map(|y| (0..7).rev().map(move |x| TilePoint { x, y })).collect();
        cm_host::area_create_in(&mut world, forest, &points);
        cm_io::set_forest_next_renewal_in(&mut world, forest, 0);
        crate::astar::world_view::install_manager(&mut world, |mut r| {
            r.width = 7;
            r.height = 7;
            r.continent_ids = Some(vec![1; 49].into());
            let tables = &mut r.tables_mut().tables;
            tables[Table::Continents as usize] = vec![0, land];
            tables[Table::Forests as usize] = vec![0, forest];
            Box::into_raw(Box::new(r))
        });
        let mut tree = Box::new(Unit::new(false));
        tree.rts.mTileX = 3;
        tree.rts.mTileY = 3;
        let (_, unit) = world.units_mut().insert(tree, false);
        world.shared.random.set_seed(1);
        (world, forest, unit)
    }

    #[test]
    fn new_trees_refresh_forest_membership_and_renew_after_the_last_creation() {
        let (mut world, forest, unit) = fixture();
        let mut expected = URandom::new(1);
        let mut tree = Regrowth::begin(&mut world, unit, 0).unwrap();
        let y = expected.generate_int(0, 6);
        let x = expected.generate_int(0, 6);
        assert_eq!(tree.tile, [x, y]);
        assert_eq!(world.shared.random.seed(), expected.seed);

        let (id, created) = world.units_mut().insert(Box::new(Unit::new(true)), true);
        world.units_mut().get_mut(id).unwrap().unit.mComplexUnit = Some(id);
        // The first creation removed the forest tiles. Both subsequent
        // placements must exhaust all eleven attempts and use the origin.
        cm_host::area_create_in(&mut world, forest, &[]);
        for _ in 0..2 {
            tree = tree.created(&mut world, created).unwrap();
            assert!(world.units().get(id).unwrap().complex.mIsRegrowing);
            assert_eq!(tree.tile, [3, 3]);
            for _ in 0..22 {
                expected.next_in_series();
            }
            assert_eq!(world.shared.random.seed(), expected.seed);
            assert_eq!(world.areas().forest(forest).unwrap().rec.next_renewal, 0);
        }
        world.shared.clock.update(|p| p.mGameTime = i32::MAX);
        world.shared.clock.publish();
        assert!(tree.created(&mut world, created).is_none());
        let renewal = i32::MAX.wrapping_add(expected.generate_int(125_000, 275_000));
        assert_eq!(world.areas().forest(forest).unwrap().rec.next_renewal, renewal as u32);
        assert_eq!(world.shared.random.seed(), expected.seed);
    }

    #[test]
    fn only_a_due_forest_draws_the_citizen_radius_and_count_before_the_first_tile() {
        let (mut world, forest, unit) = fixture();
        let class = crate::ids::ClassId::new(1);
        let mut citizen = UnitClass::new();
        citizen.fields.mCategory = 6;
        world.unit_classes_mut().insert(class, citizen);
        let mut worker = Box::new(Unit::new(true));
        worker.unit.mUnitClass = Some(class);
        let (_, worker) = world.units_mut().insert(worker, true);
        cm_io::set_forest_next_renewal_in(&mut world, forest, 1);
        assert!(Regrowth::begin(&mut world, unit, worker).is_none());
        assert_eq!(world.shared.random.seed(), 1);
        cm_io::set_forest_next_renewal_in(&mut world, forest, 0);
        let mut expected = URandom::new(1);
        let radius = expected.generate_int(0, 2);
        let count = expected.generate_int(1, 2);
        let y = expected.generate_int(3 - radius, 3 + radius);
        let x = expected.generate_int(3 - radius, 3 + radius);
        let tree = Regrowth::begin(&mut world, unit, worker).unwrap();
        assert_eq!((tree.radius, tree.remaining, tree.tile), (radius, count - 1, [x, y]));
        assert_eq!(world.shared.random.seed(), expected.seed);
    }

    #[test]
    fn excluded_resource_skips_the_manager_lookup_and_all_draws() {
        let mut world = World::new();
        let class = crate::ids::ClassId::new(1);
        let mut rock = UnitClass::new();
        rock.fields.mUnitType = 0x2fb;
        world.unit_classes_mut().insert(class, rock);
        let mut mine = Box::new(Unit::new(false));
        mine.unit.mUnitClass = Some(class);
        let (_, unit) = world.units_mut().insert(mine, false);
        let seed = world.shared.random.seed();
        assert!(Regrowth::begin(&mut world, unit, 0).is_none());
        assert_eq!(world.shared.random.seed(), seed);
    }
}

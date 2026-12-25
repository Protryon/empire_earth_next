//! Forest regrowth in simulation order. Only spawning a tree leaves the world borrow.

use crate::astar::{cm_host, cm_io, cm_queries::CmArea, continent_grid::TilePoint, world_view::search_terrain};
#[cfg(test)]
use crate::ids::ClassId;
use crate::ids::{AreaHandle, UnitHandle};
use crate::unit_ids::EEUnitCategory;
use crate::units::rec;
use crate::World;

/// Only retain placement progress across unit creation. Resume in the same
/// world to resolve the forest, draw the next tile and read the final time.
pub(crate) struct Regrowth {
    pub tile: [i32; 2],
    forest: AreaHandle,
    origin: TilePoint,
    radius: i32,
    remaining: i32,
}

impl Regrowth {
    pub(crate) fn begin(world: &mut World, unit: Option<UnitHandle>, by: Option<UnitHandle>) -> Option<Self> {
        let source = rec::unit_and_class_in(world, unit);
        let class = source.and_then(|(_, c)| c);
        if class.is_some_and(|c| !c.fields.has_role(ee_data::unit_roles::Role::Regrows)) {
            return None;
        }
        let forest =
            search_terrain(world).expect("installed continent manager").unit_area_at_in(world, CmArea::Forest, unit)?;
        let area = world.areas().forest(forest)?;
        if area.rec.next_renewal > world.simulation_time_ms() || area.base.tiles.set.size() <= 1 {
            return None;
        }

        let origin = source.map_or(TilePoint { x: 0, y: 0 }, |(u, _)| {
            let [x, y] = u.rts.tile_or_far();
            TilePoint { x, y }
        });
        let citizen = rec::unit_and_class_in(world, by).and_then(|(_, c)| c).is_some_and(|c| {
            matches!(
                c.fields.category,
                EEUnitCategory::kUnitCategoryLandCitizen | EEUnitCategory::kUnitCategoryNavalCitizen
            )
        });
        let (radius, count) = if citizen { (world.draw_int(0, 2), world.draw_int(1, 2)) } else { (3, 3) };
        // The second containment check records the hull query even though
        // the forest lookup just tested the same tile.
        let remaining = if cm_host::contains_in(world, forest, origin) { count } else { 0 };
        Self { tile: [0; 2], forest, origin, radius, remaining }.next(world)
    }

    /// Commit the created complex unit before drawing another tile.
    pub(crate) fn created(self, world: &mut World, unit: Option<UnitHandle>) -> Option<Self> {
        if let Some(link) = world.units().get_by_handle(unit).and_then(|u| u.unit.complex_unit) {
            if let Some(complex) = world.units_mut().get_mut(link) {
                complex.complex.is_regrowing = true;
            }
        }
        self.next(world)
    }

    fn next(mut self, world: &mut World) -> Option<Self> {
        if self.remaining == 0 {
            let now = world.simulation_time_ms();
            let delay = world.draw_int(125_000, 275_000);
            cm_io::set_forest_next_renewal_in(world, self.forest, now.wrapping_add_signed(delay));
            return None;
        }
        self.remaining -= 1;
        let TilePoint { x, y } = self.origin;
        let r = self.radius;
        self.tile = [x, y];
        for _ in 0..11 {
            let ty = world.draw_int((y - r).max(0), y + r);
            let tx = world.draw_int((x - r).max(0), x + r);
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

    fn fixture() -> (World, AreaHandle, Option<UnitHandle>) {
        let mut world = World::new();
        let (_, land) = world.areas_mut().alloc(Table::Continents);
        let Some(AreaPayload::Continent(c)) = world.areas_mut().payload_mut(land) else { panic!() };
        c.rec.lists_mut().add_id(EeAStarContinentList::Forests, 1);
        let (_, forest) = world.areas_mut().alloc(Table::Forests);
        let points: Vec<_> = (0..7).flat_map(|y| (0..7).rev().map(move |x| TilePoint { x, y })).collect();
        cm_host::area_create_in(&mut world, forest, &points);
        cm_io::set_forest_next_renewal_in(&mut world, forest, 0);
        {
            let r = crate::astar::world_view::install_manager(&mut world);
            r.width = 7;
            r.height = 7;
            r.continent_ids = Some(vec![1; 49].into());
            let tables = &mut r.tables_mut().tables;
            tables[Table::Continents as usize] = vec![None, Some(land)];
            tables[Table::Forests as usize] = vec![None, Some(forest)];
        }
        let mut tree = Box::new(Unit::new(false));
        tree.rts.tile_xy = Some([3, 3]);
        let (_, unit) = world.units_mut().insert(tree, false);
        world.restore_gameplay_seed(1);
        (world, forest, Some(unit))
    }

    #[test]
    fn new_trees_refresh_forest_membership_and_renew_after_the_last_creation() {
        let (mut world, forest, unit) = fixture();
        let mut expected = URandom::new(1);
        let mut tree = Regrowth::begin(&mut world, unit, None).unwrap();
        let y = expected.generate_int(0, 6);
        let x = expected.generate_int(0, 6);
        assert_eq!(tree.tile, [x, y]);
        assert_eq!(world.gameplay_seed(), expected.seed);

        let (id, created) = world.units_mut().insert(Box::new(Unit::new(true)), true);
        world.units_mut().get_mut(id).unwrap().unit.complex_unit = Some(id);
        // The first creation removed the forest tiles. Both subsequent
        // placements must exhaust all eleven attempts and use the origin.
        cm_host::area_create_in(&mut world, forest, &[]);
        for _ in 0..2 {
            tree = tree.created(&mut world, Some(created)).unwrap();
            assert!(world.units().get(id).unwrap().complex.is_regrowing);
            assert_eq!(tree.tile, [3, 3]);
            for _ in 0..22 {
                expected.next_in_series();
            }
            assert_eq!(world.gameplay_seed(), expected.seed);
            assert_eq!(world.areas().forest(forest).unwrap().rec.next_renewal, 0);
        }
        world.install_legacy_physics(crate::units::physics_save::EeUnitsPhysicsSaved {
            game_time: i32::MAX,
            ..world.saved_physics()
        });
        world.publish_clock();
        assert!(tree.created(&mut world, Some(created)).is_none());
        let renewal = i32::MAX.wrapping_add(expected.generate_int(125_000, 275_000));
        assert_eq!(world.areas().forest(forest).unwrap().rec.next_renewal, renewal as u32);
        assert_eq!(world.gameplay_seed(), expected.seed);
    }

    #[test]
    fn staged_time_is_hidden_and_standalone_renewal_resamples_after_spawn() {
        let (mut world, forest, unit) = fixture();
        world.install_legacy_physics(crate::units::physics_save::EeUnitsPhysicsSaved {
            game_time: 50,
            ..world.saved_physics()
        });
        cm_io::set_forest_next_renewal_in(&mut world, forest, 50);
        assert!(Regrowth::begin(&mut world, unit, None).is_none());
        assert_eq!(world.gameplay_seed(), 1);
        world.set_standalone_rate(20, 1.);
        let first = Regrowth::begin(&mut world, unit, None).unwrap();
        let second = first.created(&mut world, None).unwrap();
        let third = second.created(&mut world, None).unwrap();
        // Creation can consume a draw and advance the simulation before returning.
        world.draw();
        world.install_legacy_physics(crate::units::physics_save::EeUnitsPhysicsSaved {
            game_time: 17_123,
            ..world.saved_physics()
        });
        let mut expected = URandom::new(world.gameplay_seed());
        let renewal = 17_123 + expected.generate_int(125_000, 275_000);
        assert!(third.created(&mut world, None).is_none());
        assert_eq!(world.areas().forest(forest).unwrap().rec.next_renewal, renewal as u32);
        assert_eq!(world.gameplay_seed(), expected.seed);
    }

    #[test]
    fn only_a_due_forest_draws_the_citizen_radius_and_count_before_the_first_tile() {
        let (mut world, forest, unit) = fixture();
        let class = crate::ids::ClassId::new(1);
        let mut citizen = UnitClass::new();
        citizen.fields.category = EEUnitCategory::kUnitCategoryLandCitizen;
        world.unit_classes_mut().insert(class, citizen);
        let mut worker = Box::new(Unit::new(true));
        worker.unit.unit_class = Some(class);
        let (_, worker) = world.units_mut().insert(worker, true);
        cm_io::set_forest_next_renewal_in(&mut world, forest, 1);
        assert!(Regrowth::begin(&mut world, unit, Some(worker)).is_none());
        assert_eq!(world.gameplay_seed(), 1);
        cm_io::set_forest_next_renewal_in(&mut world, forest, 0);
        let mut expected = URandom::new(1);
        let radius = expected.generate_int(0, 2);
        let count = expected.generate_int(1, 2);
        let y = expected.generate_int(3 - radius, 3 + radius);
        let x = expected.generate_int(3 - radius, 3 + radius);
        let tree = Regrowth::begin(&mut world, unit, Some(worker)).unwrap();
        assert_eq!((tree.radius, tree.remaining, tree.tile), (radius, count - 1, [x, y]));
        assert_eq!(world.gameplay_seed(), expected.seed);
    }

    #[test]
    fn excluded_resource_skips_the_manager_lookup_and_all_draws() {
        let mut world = World::new();
        let class = crate::ids::ClassId::new(1);
        let mut rock = UnitClass::new();
        rock.fields.unit_type = ClassId::new(0x2fb);
        world.unit_classes_mut().insert(class, rock);
        let mut mine = Box::new(Unit::new(false));
        mine.unit.unit_class = Some(class);
        let (_, unit) = world.units_mut().insert(mine, false);
        let seed = world.gameplay_seed();
        assert!(Regrowth::begin(&mut world, Some(unit), None).is_none());
        assert_eq!(world.gameplay_seed(), seed);
    }
}

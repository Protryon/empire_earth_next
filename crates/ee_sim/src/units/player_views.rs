//! Unit bookkeeping and player roster snapshots.

use super::player::PlayerQuery;
use crate::units::cls_dispatch::{EE_UNITS_BODY_IS_LAND_BUILDING, EE_UNIT_CLASS_BODIES};
use crate::units::player_units::EeUnitsPlayerUnit;
use crate::world::{ClassView, UnitView, WorldView};

/// `GetPopulationCost()`: every class kind's body is `mWeight`
fn population(c: &ClassView<'_>) -> i32 {
    c.unit_class().fields.mWeight
}

/// `IsLandBuilding()`: the class body table's answer for its category (1 or 3)
pub(crate) fn land_building(c: &ClassView<'_>) -> bool {
    let category = c.category();
    let body = if category < 256 { EE_UNIT_CLASS_BODIES[EE_UNITS_BODY_IS_LAND_BUILDING][category as usize] } else { 0 };
    body == 1 || body == 3
}

/// Bookkeeping record of unit `u` (the C++ read the class, then the unit, then its complex unit)
pub(crate) fn unit_info(world: &crate::World, handle: u64) -> EeUnitsPlayerUnit {
    let Some(u) = UnitView::from_world_handle(world, handle) else { return EeUnitsPlayerUnit::default() };
    let mut r = EeUnitsPlayerUnit::default();
    let x = u.complex_unit_in(world);
    r.complex = x.map_or(0, |c| c.handle());
    if let Some(c) = u.class_in(world) {
        r.unit_type = c.unit_type() as u32;
        r.technology = c.technology() as i32;
        r.population = population(&c);
        r.category = c.category() as u32;
        r.ai_kind = c.ai_kind() as u32;
        r.wonder_bonus = c.unit_class().fields.mWonderBonus;
        r.wonder_unit_set = c.unit_class().fields.mWonderUnitSet;
        r.land_building = land_building(&c);
        r.vital = c.vital();
        r.inactive = c.inactive();
        r.blocks_tile = c.blocks_tile();
        r.wall = c.wall();
        r.tree = c.tree();
    }
    r.on_tile = u.has_tile_node();
    r.built = x.is_some_and(|x| x.is_built());
    r.first_part = x.is_some_and(|x| world.units().handle_of_opt(x.previous_part_id()) == 0);
    r.hit_points = u.hit_points() as i32;
    r.tile_x = u.tile_xy().0 as i32;
    r.resource_amount = u.resource_amount() as i32;
    r.container = x.map_or(0, |x| world.units().handle_of_opt(x.container_id()));
    r.current_research = x.map_or(0, |x| x.current_research() as i32);
    r.build_queue = x.map_or(0, |x| x.build_queue_len() as i32);
    r
}

/// The pending list is not mutated during population counting. Sum it within one arena read.
pub(super) struct PendingPopulation;
impl PlayerQuery for PendingPopulation {
    type Output = i32;
    fn read(self, w: &crate::World, p: u64) -> i32 {
        let Some(pl) = crate::world::PlayerView::from_world_handle(w, p) else { return 0 };
        (0..pl.pending_units_len())
            .filter_map(|i| {
                let u = UnitView::from_world_handle(w, pl.pending_unit_handle(i))?;
                Some(population(&u.class_in(w)?))
            })
            .fold(0, i32::wrapping_add)
    }
}
pub(super) struct Players;
impl PlayerQuery for Players {
    type Output = i64;
    fn read(self, w: &crate::World, _: u64) -> i64 {
        WorldView::from_world(w).map_or(0, |v| v.num_players() as i64)
    }
}
pub(super) struct PlayerAt(pub i64);
impl PlayerQuery for PlayerAt {
    type Output = i64;
    fn read(self, w: &crate::World, _: u64) -> i64 {
        WorldView::from_world(w)
            .filter(|v| (self.0 as u64) < v.num_players())
            .and_then(|v| v.player(self.0 as usize))
            .map_or(0, |p| p.handle() as i64)
    }
}
pub(super) struct InSet(pub i32, pub u32);
impl PlayerQuery for InSet {
    type Output = bool;
    fn read(self, w: &crate::World, _: u64) -> bool {
        crate::app::unit_sets::contains_in(w, self.0 as u32 as usize, self.1)
    }
}

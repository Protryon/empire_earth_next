//! The player host's plain operations answered through the world views (the object-storage plan's lane P): the
//! reads of a unit, its class and complex unit, the player and the world that `EEPlayerHost` (EEPlayer.cpp) used to
//! answer. [`FnHost`](crate::units::player::FnHost) asks [`answer`] before calling the C++; the other operations
//! (virtuals, the towns and herds, the tech tree, the RNG, the sound and UI) stay host calls. The unit tests' hosts
//! answer every operation themselves, so the bodies' tests are unchanged.

use super::player::PlayerQuery;
use crate::units::cls_dispatch::{EE_UNITS_BODY_IS_LAND_BUILDING, EE_UNIT_CLASS_BODIES};
#[cfg(not(test))]
use crate::units::patrol_group::{game_dereference, game_last, game_remove, reference};
use crate::units::player::EeUnitsPlayerIo;
use crate::units::player_areas::{EE_UNITS_PLAYER_AREA_AT, EE_UNITS_PLAYER_AREA_COUNT};
use crate::units::player_split_more::EE_UNITS_PLAYER_X_EXPLORATION_AMOUNT;
#[cfg(not(test))]
use crate::units::player_split_more::{
    EE_UNITS_PLAYER_X_PG_DEREFERENCE, EE_UNITS_PLAYER_X_PG_LAST, EE_UNITS_PLAYER_X_PG_REFERENCE,
    EE_UNITS_PLAYER_X_PG_REMOVE,
};
use crate::units::player_units::EeUnitsPlayerUnit;
use crate::world::{ClassView, UnitView, WorldView};

/// `kCivPowerExploration`
const POWER_EXPLORATION: i32 = 0x2c;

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
/// The answer of a plain operation `op` of player `player`'s host (None: the C++ answers it).
pub fn answer(player: u64, op: i32, io: &mut EeUnitsPlayerIo) -> Option<i64> {
    // no game hooks yet (a unit test's host never gets here: its hosts answer every operation)
    if !crate::world::game_hooks::is_installed() {
        return None;
    }
    crate::units::rec::with_read(|t| {
        let me = crate::units::rec::player_view(t, player)?;
        let (a0, a1) = (io.i[0], io.i[1]);
        Some(match op {
            EE_UNITS_PLAYER_AREA_COUNT => (if a0 == 0 { me.towns_len() } else { me.herds_len() }) as i64,
            EE_UNITS_PLAYER_X_EXPLORATION_AMOUNT => {
                io.f[0] = crate::tech::civ::with_tables(|t| t.power(POWER_EXPLORATION).map_or(0.0, |p| p.mAmount));
                0
            }
            // the patrol groups (patrol_group.rs)
            #[cfg(not(test))]
            EE_UNITS_PLAYER_X_PG_LAST => game_last(a0 as u64) as i64,
            #[cfg(not(test))]
            EE_UNITS_PLAYER_X_PG_REMOVE => {
                game_remove(a0 as u64, a1 as u64);
                0
            }
            #[cfg(not(test))]
            EE_UNITS_PLAYER_X_PG_REFERENCE => {
                reference(a0 as u64);
                0
            }
            #[cfg(not(test))]
            EE_UNITS_PLAYER_X_PG_DEREFERENCE => {
                game_dereference(a0 as u64);
                0
            }
            EE_UNITS_PLAYER_AREA_AT => {
                (if a0 == 0 { me.town_handle(a1 as usize) } else { me.herd_handle(a1 as usize) }) as i64
            }
            _ => return None,
        })
    })
}

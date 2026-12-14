//! Player record and world operations. The body adapter handles game-owned
//! services separately so no simulation borrow crosses a game callback.

#![allow(clippy::unnecessary_cast)] // c_long is i32 on Windows, i64 on LP64

use std::ffi::c_void;

/// Town `t`'s three addresses as ee_cp's town bodies take them (EETown.h: the object, its `EEAIArea`, its record).
fn town_parts(t: u64) -> (*mut c_void, *mut c_void, *mut crate::cp::town::EeTownFields) {
    let area = ptr(t);
    (ptr(t), area, town(t))
}

/// `EEPlayer::RestartTowns` of player `p`: every town's `UpdateNearWater`, the last first.
///
/// # Safety
/// `p` is a live player.
pub fn restart_towns(p: u64) {
    use crate::units::player_lists::{player_op, ListOp, EE_UNITS_LISTS_TOWNS};
    let n = player_op(p, EE_UNITS_LISTS_TOWNS, ListOp::Len) as usize;
    for i in (0..n).rev() {
        let t = player_op(p, EE_UNITS_LISTS_TOWNS, ListOp::At(i));
        if t != 0 {
            let (town, area, f) = town_parts(t);
            crate::cp::town_game::update_near_water(town, area, f);
        }
    }
}

/// A handle as a typed pointer member's value.
pub(super) fn ptr<T>(v: u64) -> *mut T {
    std::ptr::with_exposed_provenance_mut(v as usize)
}

/// Town `t`'s record (an `EETown*`).
fn town(t: u64) -> *mut crate::cp::town::EeTownFields {
    crate::astar::objects::town_fields_ptr(t)
}

pub(super) fn refresh_town(town: u64) {
    let (t, area, f) = town_parts(town);
    crate::cp::town_game::ee_cp_town_refresh_patrol_group(t, area, f);
}

use crate::cp::town_world::game::ee_cp_town_is_town_unit as g_cp_town_is_town_unit;

pub(super) fn edit_unit<R: Default>(unit: u64, f: impl FnOnce(&mut crate::world::unit::Unit) -> R) -> R {
    crate::units::rec::with_unit_mut(unit, f).unwrap_or_default()
}

/// Player operations which must resolve a linked record before writing it.
pub(super) enum PlayerEdit {
    Capacity { unit: u64, old: i32, target: super::player_units::Capacity },
    DepleteTree { unit: u64 },
    WonderTimer { unit: u64, add: bool },
    TerrainVisibility { player: u64 },
    ShareBonus { remove: bool },
    Kill { player: u64, unit: u64, force: bool },
    Healed { player: u64, index: Option<usize> },
    Sight { unit: u64, value: Option<f32> },
}

impl PlayerEdit {
    pub(super) fn apply(self) -> Option<i64> {
        crate::world::game_hooks::with_world_mut(|world| self.apply_in(world))
    }

    fn apply_in(self, world: &mut crate::World) -> Option<i64> {
        match self {
            Self::Capacity { unit, old, target } => {
                let c = &mut super::rec::unit_mut_in(world, unit)?.complex;
                let value = match target {
                    super::player_units::Capacity::Flight(_) => &mut c.mFlightTime,
                    super::player_units::Capacity::Power(_) => &mut c.mPower,
                };
                *value = target.scale(*value, old);
            }
            Self::DepleteTree { unit } => {
                let amount = &mut super::rec::unit_mut_in(world, unit)?.unit.mResourceAmount;
                if *amount != 0 {
                    *amount = 0;
                }
            }
            Self::WonderTimer { unit, add } => {
                let t = if add { crate::world::WorldView::from_world(world)?.game_time() as u32 } else { 0 };
                super::rec::unit_mut_in(world, unit)?.complex.mCloaked = t;
            }
            Self::TerrainVisibility { player } => {
                // Use the published RTS map, which can be behind an editor test map.
                let handle = crate::world::WorldView::from_world(world)?.map()?.handle();
                let index = world.player_by_handle(player)?.raw_id() as usize;
                let map = world.map_by_handle_mut(handle)?;
                crate::units::player_body::copy_visibility(map, index);
            }
            Self::ShareBonus { remove } => {
                let view = crate::world::WorldView::from_world(world)?;
                let players = view.num_players() as usize;
                if players == 0 {
                    return Some(0);
                }
                let limit = view.player_population_limit() as i32;
                let bonus = ee_data::tables::ee_data_world_entry(
                    ee_data::world_constants::EEWorldConstant::kWorldWonderPopulationBonus as u32,
                );
                crate::units::player_units::apply_share_bonus(
                    world,
                    players,
                    remove,
                    bonus.mFloatValue,
                    bonus.mFloatValue2,
                    limit,
                );
            }
            Self::Kill { player, unit, force } => {
                return crate::units::player_units::queue_kill_in(world, player, unit, force)
            }
            Self::Healed { player, index } => {
                let set = index.map_or(0, |i| crate::app::unit_sets::set_handle_in(world, i));
                world.player_by_handle_mut(player)?.objects.mHealedUnitSet =
                    crate::units::player_objects::UnitSetHandle::from_raw(set as usize);
            }
            Self::Sight { unit, value } => {
                let units = world.units_mut();
                let Some(src) = units.get_by_handle(unit) else { return value.map(|_| 0) };
                let cx = src.unit.mComplexUnit;
                if let Some(u) = cx.and_then(|id| units.get_mut(id)) {
                    u.complex.mSight = value.unwrap_or(0.0);
                }
            }
        }
        Some(0)
    }
}

use super::patrol_group;
use super::player::{EeUnitsPlayerRefs, PlayerQuery};
use super::player_areas::{
    AreaKind,
    AreaKind::{Herd, Town},
    Areas,
};
use super::player_lists::{player_op, ListOp, EE_UNITS_LISTS_HERDS, EE_UNITS_LISTS_TOWNS};
use crate::cp::{herd_game, town_game};

impl AreaKind {
    fn list(self) -> u32 {
        match self {
            Town => EE_UNITS_LISTS_TOWNS,
            Herd => EE_UNITS_LISTS_HERDS,
        }
    }
}

struct PatrolGroup(u64);
impl PlayerQuery for PatrolGroup {
    type Output = i64;
    fn read(self, w: &crate::World, _: u64) -> i64 {
        w.towns().get(self.0).and_then(|t| t.town.mPatrolGroup).map_or(0, crate::ids::PatrolGroupId::to_raw) as i64
    }
}

/// Scan to the next patrol goal under one arena borrow, then release the
/// arena before asking the goal for its group or redirecting it.
struct NextPatrol(i64);
impl PlayerQuery for NextPatrol {
    type Output = Option<(i64, u64)>;
    fn read(self, w: &crate::World, p: u64) -> Self::Output {
        let mut previous = self.0;
        loop {
            let u = super::player_units::next_unit_in(w, p, previous as u64)?;
            if u == 0 {
                return None;
            }
            previous = u;
            let unit = crate::world::UnitView::from_world_handle(w, u as u64)?;
            let Some(complex) = unit.complex_unit_in(w) else {
                continue;
            };
            let Some(goal) = complex.complex_fields().mGoalState else {
                continue;
            };
            if super::goal_obj::goal_kind_at_in(w, goal.to_raw() as usize) == 9 {
                return Some((u, goal.to_raw()));
            }
        }
    }
}
impl Areas for EeUnitsPlayerRefs {
    fn count(&self, kind: AreaKind) -> i64 {
        player_op(self.player as u64, kind.list(), ListOp::Len) as i64
    }
    fn at(&self, kind: AreaKind, index: i64) -> i64 {
        player_op(self.player as u64, kind.list(), ListOp::At(index as usize)) as i64
    }
    fn town_unit(&self, unit: i64) -> bool {
        g_cp_town_is_town_unit(unit as u64)
    }
    fn animal(&self, unit: i64) -> bool {
        crate::cp::herd_world::ee_cp_is_animal_on_map(unit as u64)
    }
    fn can_take(&self, kind: AreaKind, area: i64, unit: i64) -> bool {
        match kind {
            Town => {
                let (t, a, f) = town_parts(area as u64);
                town_game::can_take(t, a, f, unit as u64)
            }
            Herd => herd_game::can_take(area as u64, unit as u64, true),
        }
    }
    fn herd_has(&self, herd: i64, unit: i64) -> bool {
        herd_game::has_unit(herd as u64, unit as u64)
    }
    fn add(&mut self, kind: AreaKind, area: i64, unit: i64) -> bool {
        match kind {
            Town => {
                let (t, a, f) = town_parts(area as u64);
                town_game::add_unit(t, a, f, unit as u64)
            }
            Herd => herd_game::add_unit(area as u64, unit as u64),
        }
    }
    fn remove(&mut self, kind: AreaKind, area: i64, unit: i64) {
        match kind {
            Town => {
                let (t, a, f) = town_parts(area as u64);
                town_game::remove_unit(t, a, f, unit as u64);
            }
            Herd => {
                herd_game::remove_unit(area as u64, unit as u64);
            }
        }
    }
    fn holder(&self, unit: i64) -> i64 {
        super::player_units::UnitQuery::Unit(unit as u64)
            .read(|w, h| {
                crate::world::UnitView::from_world_handle(w, h)
                    .map_or(0, |u| w.units().handle_of_opt(u.holder_id()) as i64)
            })
            .unwrap_or(0)
    }
    fn random(&mut self, hi: i64) -> i64 {
        i64::from(super::uc_view::physics_random_range(0, hi as i32))
    }
    fn tiles(&self, area: i64) -> i64 {
        i64::from(crate::astar::cm_io::area_tile_count(area as u64))
    }
    fn town_contains(&self, town: i64, (x, y): (i64, i64)) -> bool {
        crate::astar::cm_host::contains(town as u64, x as i32, y as i32)
    }
    fn area_tile(&mut self, unit: i64) -> (i64, i64) {
        let (x, y) = super::unit_calls::game::area_tile(unit as u64, true, 1);
        (i64::from(x as i32), i64::from(y as i32))
    }
    fn assignment_tile(&self, unit: i64) -> (i64, i64) {
        super::player_units::UnitQuery::Unit(unit as u64)
            .read(|w, h| {
                let u = crate::world::UnitView::from_world_handle(w, h)?;
                let building = u.complex_unit_in(w)?;
                Some(super::player_areas::assignment_tile(
                    u.tile_xy(),
                    building.tile_xy().0,
                    building.complex_fields().mLastMapPosition,
                ))
            })
            .flatten()
            .unwrap_or_default()
    }
    fn create(&mut self, kind: AreaKind, unit: i64) -> i64 {
        // Reserve an ID in the matching sequence and release the world fields
        // before invoking either reentrant constructor.
        enum Reservation {
            Town(i32),
            Herd { animal: i32, id: u16 },
        }
        let animal = match kind {
            Town => None,
            Herd => {
                let Some(animal) = super::rec::with_unit_class(unit as u64, |_, c| c.fields.mAnimalID) else {
                    return 0;
                };
                Some(animal)
            }
        };
        let reservation = super::rec::with_world_fields_mut(|w| {
            if let Some(animal) = animal {
                w.mHerdIDCounter = w.mHerdIDCounter.wrapping_add(1);
                Reservation::Herd { animal, id: w.mHerdIDCounter }
            } else {
                w.mTownIDCounter = w.mTownIDCounter.wrapping_add(1);
                Reservation::Town(w.mTownIDCounter)
            }
        });
        let player = self.player as u64;
        match reservation {
            Some(Reservation::Herd { animal, id }) => herd_game::new_herd(player, animal, id) as i64,
            Some(Reservation::Town(id)) => town_game::new_town(player, id) as i64,
            None => 0,
        }
    }
    fn publish(&mut self, area: i64) {
        crate::astar::cm_passes::register_player_area(area as u64);
    }
    fn append(&mut self, kind: AreaKind, area: i64) {
        player_op(self.player as u64, kind.list(), ListOp::Add(area as u64));
    }
    fn unregister(&mut self, area: i64) {
        crate::astar::cm_passes::unregister_player_area(area as u64);
    }
    fn erase(&mut self, kind: AreaKind, index: i64) {
        player_op(self.player as u64, kind.list(), ListOp::EraseAt(index as usize));
    }
    fn delete(&mut self, kind: AreaKind, area: i64) {
        match kind {
            Town => town_game::delete_town(area as u64),
            Herd => herd_game::delete_herd(area as u64),
        }
    }
    fn merge_members(&mut self, town: i64, old: i64) {
        let (t, a, f) = town_parts(town as u64);
        if let Some(fields) = crate::astar::objects::town_fields_get(old as u64) {
            town_game::ee_cp_town_merge(t, a, f, old as u64, &fields);
        }
    }
    fn group(&self, town: i64) -> i64 {
        self.read(PatrolGroup(town as u64))
    }
    fn refresh(&mut self, town: i64) {
        refresh_town(town as u64);
    }
    fn last_point(&self, group: i64) -> u64 {
        patrol_group::game_last(group as u64)
    }
    fn remove_point(&mut self, group: i64, point: u64) {
        patrol_group::game_remove(group as u64, point);
    }
    fn unpatrol(&mut self, point: u64) {
        super::cu_world::set_patrol_group(&mut super::cu_body::game::Game::default(), point, 0);
    }
    fn kill(&mut self, point: u64) {
        super::unit_calls::game::kill(point, true, false, false);
    }
    fn queue_kill(&mut self, point: u64) {
        super::player_units::kill_unit(super::rec::unit_player_handle(point), point, false);
    }
    fn retain(&mut self, group: i64) {
        patrol_group::reference(group as u64);
    }
    fn release(&mut self, group: i64) {
        patrol_group::game_dereference(group as u64);
    }
    fn next_patrol(&self, previous: i64) -> Option<(i64, u64)> {
        self.read(NextPatrol(previous))
    }
    fn patrol_group(&self, goal: u64) -> i64 {
        super::goal_obj::invoke(goal, super::rust_goal::GoalAction::PatrolGroup, (0, 0))
    }
    fn set_patrol(&mut self, goal: u64, group: i64) {
        super::goal_obj::invoke(goal, super::rust_goal::GoalAction::PatrolSetGroup, (group as u64, 0));
    }
}

//! Player record and world operations. The body adapter handles game-owned
//! services separately so no simulation borrow crosses a game callback.

#![allow(clippy::unnecessary_cast)] // c_long is i32 on Windows, i64 on LP64

/// `EEPlayer::RestartTowns` of player `p`: every town's `UpdateNearWater`, the last first.
///
/// # Safety
/// `p` is a live player.
pub fn restart_towns(p: u64) {
    let n = player_op(p, PlayerList::Towns, ListOp::Len) as usize;
    for i in (0..n).rev() {
        let t = player_op(p, PlayerList::Towns, ListOp::At(i));
        if t != 0 {
            crate::cp::town_game::update_near_water(t);
        }
    }
}

pub(super) fn refresh_town(town: u64) {
    crate::cp::town_game::ee_cp_town_refresh_patrol_group(town);
}

use crate::cp::town_world::game::ee_cp_town_is_town_unit as g_cp_town_is_town_unit;

/// Like PlayerQuery, an edit returns owned data. This lets the next phase
/// invoke the game or resume a roster walk without retaining a world guard.
pub(super) trait PlayerMutation: Sized {
    type Output;
    fn apply_in(self, world: &mut crate::World) -> Self::Output;
    fn apply(self) -> Self::Output {
        crate::world::game_hooks::with_world_mut(|world| self.apply_in(world))
    }
}

/// Player operations which must resolve a linked record before writing it.
pub(super) enum PlayerEdit {
    Cloak { unit: u64, change: super::player_rest::CloakChange },
    WonderTimers { player: u64, change: super::player_rest::WonderChange },
    Detach { player: u64, unit: u64 },
    ResetRecord { player: u64 },
    ResetControls { player: u64 },
    Stance { player: u64, target: usize, stance: u32 },
    LoadStances { player: u64, enemies: [u32; 17], send_chat: [bool; 17] },
    OffMapReason { unit: u64, reason: i32 },
    RepairOffMap { player: u64 },
    Capacity { unit: u64, old: i32, target: super::player_units::Capacity },
    DepleteTree { unit: u64 },
    WonderTimer { unit: u64, add: bool },
    TerrainVisibility { player: u64 },
    ShareBonus { remove: bool },
    Kill { player: u64, unit: u64, force: bool },
    Healed { player: u64, index: Option<usize> },
    Sight { unit: u64, value: Option<f32> },
}

impl PlayerMutation for PlayerEdit {
    type Output = Option<()>;
    fn apply_in(self, world: &mut crate::World) -> Option<()> {
        match self {
            Self::Cloak { unit, change } => change.apply_in(world.units_mut(), unit),
            Self::WonderTimers { player, change } => change.update(world, player),
            Self::Detach { player, unit } => super::player_kind::detach_in(world, player, unit),
            Self::ResetRecord { player } => super::players::reset_record(world, player),
            Self::ResetControls { player } => {
                super::atc::initialize_player(world, player);
                let starting =
                    ee_data::tables::ee_data_world_entry(super::player_body::WORLD_STARTING_CITIZENS).mLongValue;
                let limit = ee_data::tables::ee_data_world_entry(super::player_body::WORLD_GATHERERS_MAX).mLongValue;
                let pl = world.player_by_handle_mut(player)?;
                super::player::reset_fields(&mut pl.fields, starting, limit);
                pl.objects.mHealedUnitSet = super::player_objects::UnitSetHandle::NONE;
            }
            Self::Stance { player, target, stance } => super::players::set_stance(world, player, target, stance),
            Self::LoadStances { player, enemies, send_chat } => {
                super::players::load_stances(world, player, enemies, send_chat)
            }
            Self::OffMapReason { unit, reason } => return super::player_lists::set_reason_in(world, unit, reason),
            Self::RepairOffMap { player } => return super::player_lists::repair_off_map(world, player),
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
                    return Some(());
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
                let src = units.get_by_handle(unit)?;
                let cx = src.unit.mComplexUnit;
                if let Some(u) = cx.and_then(|id| units.get_mut(id)) {
                    u.complex.mSight = value.unwrap_or(0.0);
                }
            }
        }
        Some(())
    }
}

use super::patrol_group;
use super::player::{EeUnitsPlayerRefs, PlayerQuery};
use super::player_areas::{
    AreaKind,
    AreaKind::{Herd, Town},
    Areas,
};
use super::player_lists::{player_op, ListOp, PlayerList};
use crate::cp::{herd_game, town_game};

impl AreaKind {
    fn list(self) -> PlayerList {
        match self {
            Town => PlayerList::Towns,
            Herd => PlayerList::Herds,
        }
    }
}

struct PatrolGroup(u64);
impl PlayerQuery for PatrolGroup {
    type Output = u64;
    fn read(self, w: &crate::World, _: u64) -> u64 {
        w.towns().get(self.0).and_then(|t| t.town.mPatrolGroup).map_or(0, crate::ids::PatrolGroupId::to_raw)
    }
}

/// Scan to the next patrol goal under one arena borrow, then release the
/// arena before asking the goal for its group or redirecting it.
struct NextPatrol(u64);
impl PlayerQuery for NextPatrol {
    type Output = Option<(u64, u64)>;
    fn read(self, w: &crate::World, p: u64) -> Self::Output {
        let mut previous = self.0;
        loop {
            let u = super::player_units::next_unit_in(w, p, previous)?;
            if u == 0 {
                return None;
            }
            previous = u;
            let unit = crate::world::UnitView::from_world_handle(w, u)?;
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
    fn count(&self, kind: AreaKind) -> usize {
        player_op(self.player as u64, kind.list(), ListOp::Len) as usize
    }
    fn at(&self, kind: AreaKind, index: usize) -> u64 {
        player_op(self.player as u64, kind.list(), ListOp::At(index))
    }
    fn town_unit(&self, unit: u64) -> bool {
        g_cp_town_is_town_unit(unit)
    }
    fn animal(&self, unit: u64) -> bool {
        crate::cp::herd_world::ee_cp_is_animal_on_map(unit)
    }
    fn can_take(&self, kind: AreaKind, area: u64, unit: u64) -> bool {
        match kind {
            Town => town_game::can_take(area, unit),
            Herd => herd_game::can_take(area, unit, true),
        }
    }
    fn herd_has(&self, herd: u64, unit: u64) -> bool {
        herd_game::has_unit(herd, unit)
    }
    fn add(&mut self, kind: AreaKind, area: u64, unit: u64) -> bool {
        match kind {
            Town => town_game::add_unit(area, unit),
            Herd => herd_game::add_unit(area, unit),
        }
    }
    fn remove(&mut self, kind: AreaKind, area: u64, unit: u64) {
        match kind {
            Town => {
                town_game::remove_unit(area, unit);
            }
            Herd => {
                herd_game::remove_unit(area, unit);
            }
        }
    }
    fn holder(&self, unit: u64) -> u64 {
        super::player_units::UnitQuery::Unit(unit)
            .read(|w, h| {
                crate::world::UnitView::from_world_handle(w, h).map_or(0, |u| w.units().handle_of_opt(u.holder_id()))
            })
            .unwrap_or(0)
    }
    fn random(&mut self, hi: i32) -> i32 {
        super::uc_view::physics_random_range(0, hi)
    }
    fn tiles(&self, area: u64) -> i32 {
        crate::astar::cm_io::area_tile_count(area)
    }
    fn town_contains(&self, town: u64, (x, y): (i32, i32)) -> bool {
        crate::astar::cm_host::contains(town, x, y)
    }
    fn area_tile(&mut self, unit: u64) -> (i32, i32) {
        let (x, y) = super::unit_calls::game::area_tile(unit, true, 1);
        (x as i32, y as i32)
    }
    fn assignment_tile(&self, unit: u64) -> (i32, i32) {
        super::player_units::UnitQuery::Unit(unit)
            .read(|w, h| {
                let u = crate::world::UnitView::from_world_handle(w, h)?;
                let building = u.complex_unit_in(w)?;
                Some(super::player_areas::assignment_tile(
                    (u.rts_fields().mTileX, u.rts_fields().mTileY),
                    building.rts_fields().mTileX,
                    building.complex_fields().mLastMapPosition,
                ))
            })
            .flatten()
            .unwrap_or_default()
    }
    fn create(&mut self, kind: AreaKind, unit: u64) -> u64 {
        // Reserve an ID in the matching sequence and release the world fields
        // before invoking either reentrant constructor.
        enum Reservation {
            Town(i32),
            Herd { animal: i32, id: u16 },
        }
        let animal = match kind {
            Town => None,
            Herd => {
                let Some(animal) = super::rec::with_unit_class(unit, |_, c| c.fields.mAnimalID) else {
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
            Some(Reservation::Herd { animal, id }) => herd_game::new_herd(player, animal, id),
            Some(Reservation::Town(id)) => town_game::new_town(player, id),
            None => 0,
        }
    }
    fn publish(&mut self, area: u64) {
        crate::astar::cm_passes::register_player_area(area);
    }
    fn append(&mut self, kind: AreaKind, area: u64) {
        player_op(self.player as u64, kind.list(), ListOp::Add(area));
    }
    fn unregister(&mut self, area: u64) {
        crate::astar::cm_passes::unregister_player_area(area);
    }
    fn erase(&mut self, kind: AreaKind, index: usize) {
        player_op(self.player as u64, kind.list(), ListOp::EraseAt(index));
    }
    fn delete(&mut self, kind: AreaKind, area: u64) {
        match kind {
            Town => town_game::delete_town(area),
            Herd => herd_game::delete_herd(area),
        }
    }
    fn merge_members(&mut self, town: u64, old: u64) {
        if let Some(fields) = crate::astar::objects::town_fields_get(old) {
            town_game::ee_cp_town_merge(town, old, &fields);
        }
    }
    fn group(&self, town: u64) -> u64 {
        self.read(PatrolGroup(town))
    }
    fn refresh(&mut self, town: u64) {
        refresh_town(town);
    }
    fn last_point(&self, group: u64) -> u64 {
        patrol_group::game_last(group)
    }
    fn remove_point(&mut self, group: u64, point: u64) {
        patrol_group::game_remove(group, point);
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
    fn retain(&mut self, group: u64) {
        patrol_group::reference(group);
    }
    fn release(&mut self, group: u64) {
        patrol_group::game_dereference(group);
    }
    fn next_patrol(&self, previous: u64) -> Option<(u64, u64)> {
        self.read(NextPatrol(previous))
    }
    fn patrol_group(&self, goal: u64) -> u64 {
        super::goal_obj::invoke(goal, super::rust_goal::GoalAction::PatrolGroup, (0, 0)) as u64
    }
    fn set_patrol(&mut self, goal: u64, group: u64) {
        super::goal_obj::invoke(goal, super::rust_goal::GoalAction::PatrolSetGroup, (group, 0));
    }
}

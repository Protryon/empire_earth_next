//! Player record and world operations. The body adapter handles game-owned
//! services separately so no simulation borrow crosses a game callback.

#![allow(clippy::unnecessary_cast)] // c_long is i32 on Windows, i64 on LP64

/// `EEPlayer::RestartTowns` of player `p` in `owner`: every town's `UpdateNearWater`, the last first.
pub fn restart_towns_in(owner: &dyn crate::world::game_hooks::GameWorld, p: u64) {
    // UpdateNearWater changes only the flags on each town. Release the
    // roster before any geometry queries or captures.
    let towns = owner.inspect(|world| {
        super::player::with_player_in(world, p, |pl| pl.lists.as_deref().map(|l| l[PlayerList::Towns].clone()))
            .flatten()
            .expect("live player for mLists")
    });
    for t in towns.into_iter().rev() {
        if t != 0 {
            crate::cp::town_game::update_near_water_in(owner, t);
        }
    }
}

pub(super) fn refresh_town_in(owner: &dyn crate::world::game_hooks::GameWorld, town: u64) {
    crate::cp::town_game::refresh_patrol_group_in(owner, town);
}

pub(crate) use super::player::PlayerMutation;

/// Player operations which must resolve a linked record before writing it.
pub(super) enum PlayerEdit {
    LocalSelection(bool),
    Detach { player: u64, unit: u64 },
    Stance { player: u64, target: usize, stance: u32 },
    OffMapReason { unit: u64, reason: i32 },
    RepairOffMap { player: u64 },
    DepleteTree { unit: u64 },
    WonderTimer { unit: u64, add: bool },
    TerrainVisibility { player: u64 },
    ShareBonus { remove: bool },
    Sight { unit: u64, value: Option<f32> },
}

impl PlayerMutation for PlayerEdit {
    type Output = Option<()>;
    fn apply_in(self, world: &mut crate::World) -> Option<()> {
        match self {
            Self::LocalSelection(local) => world.executing_local_selection = local,
            Self::Detach { player, unit } => super::player_kind::detach_in(world, player, unit),
            Self::Stance { player, target, stance } => super::players::set_stance(world, player, target, stance),
            Self::OffMapReason { unit, reason } => return super::player_lists::set_reason_in(world, unit, reason),
            Self::RepairOffMap { player } => return super::player_lists::repair_off_map(world, player),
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
                let bonus =
                    world.data.entry(ee_data::world_constants::EEWorldConstant::kWorldWonderPopulationBonus as u32);
                crate::units::player_units::apply_share_bonus(
                    world,
                    players,
                    remove,
                    bonus.mFloatValue,
                    bonus.mFloatValue2,
                    limit,
                );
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
use super::player::PlayerQuery;
use super::player_areas::{
    AreaKind,
    AreaKind::{Herd, Town},
    Areas,
};
use super::player_lists::PlayerList;
use crate::cp::{herd_game, town_game};

fn contains_tile(world: &crate::World, town: u64, (x, y): (i32, i32)) -> bool {
    crate::astar::cm_host::contains_in(world, town, crate::astar::continent_grid::TilePoint { x, y })
}

fn herd_has(world: &crate::World, herd: u64, unit: u64) -> bool {
    world.areas().herd_fields(herd).is_some_and(|fields| {
        fields
            .mLists
            .units
            .iter()
            .any(|&id| super::ffi::resolve_unit_in(world, id).is_some_and(|member| member.as_handle() == unit))
    })
}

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
/// Player area operations bound to an explicit simulation [`GameWorld`](crate::world::game_hooks::GameWorld).
pub struct OwnedPlayerAreas<'a> {
    pub owner: &'a dyn crate::world::game_hooks::GameWorld,
    pub player: u64,
}

impl OwnedPlayerAreas<'_> {
    fn query<Q: PlayerQuery>(&self, q: Q) -> Q::Output {
        self.owner.inspect(|w| q.query_in(w, self.player))
    }
}

impl Areas for OwnedPlayerAreas<'_> {
    fn unassigned(&self, kind: AreaKind) -> Vec<u64> {
        self.owner.inspect(|world| {
            let Some(player) = world.player_by_handle(self.player) else { return Vec::new() };
            let view = crate::world::PlayerView::from_player(player);
            let areas = view.list(kind.list());
            view.units_in(world)
                .filter_map(|u| {
                    let complex = u.complex_unit_in(world)?;
                    let handle = complex.handle();
                    match kind {
                        Town => {
                            let info = super::player_views::unit_info(world, handle);
                            if !info.land_building || info.container != 0 {
                                return None;
                            }
                            let tile = super::player_areas::assignment_tile(
                                (u.rts_fields().mTileX, u.rts_fields().mTileY),
                                complex.rts_fields().mTileX,
                                complex.complex_fields().mLastMapPosition,
                            );
                            (tile.0 != super::player_areas::OFF_MAP
                                && !areas.iter().rev().any(|&town| contains_tile(world, town, tile)))
                            .then_some(handle)
                        }
                        Herd => {
                            let animal = world.units().get_by_handle(handle)?;
                            (crate::cp::herd_world::is_placed_animal(world, animal)
                                && !areas.iter().rev().any(|&herd| herd_has(world, herd, handle)))
                            .then_some(handle)
                        }
                    }
                })
                .collect()
        })
    }
    fn previous_area(&self, kind: AreaKind, before: usize, tile: Option<(i32, i32)>) -> Option<(usize, u64)> {
        self.owner.inspect(|world| {
            let player = world.player_by_handle(self.player)?;
            let areas = &player.lists.as_deref()?[kind.list()];
            areas
                .iter()
                .copied()
                .enumerate()
                .take(before)
                .rev()
                .find(|&(_, area)| tile.is_none_or(|t| contains_tile(world, area, t)))
        })
    }
    fn town_unit(&self, unit: u64) -> bool {
        crate::cp::town_world::is_town_unit_in(self.owner, unit)
    }
    fn animal(&self, unit: u64) -> bool {
        crate::cp::herd_world::is_animal_on_map_in(self.owner, unit)
    }
    fn can_take(&self, kind: AreaKind, area: u64, unit: u64) -> bool {
        match kind {
            Town => town_game::can_take_in(self.owner, area, unit),
            Herd => herd_game::can_take_in(self.owner, area, unit, true),
        }
    }
    fn herd_has(&self, herd: u64, unit: u64) -> bool {
        herd_game::has_unit_in(self.owner, herd, unit)
    }
    fn add(&mut self, kind: AreaKind, area: u64, unit: u64) -> bool {
        match kind {
            Town => town_game::add_unit_in(self.owner, area, unit),
            Herd => herd_game::add_unit_in(self.owner, area, unit),
        }
    }
    fn remove(&mut self, kind: AreaKind, area: u64, unit: u64) {
        match kind {
            Town => {
                town_game::remove_unit_in(self.owner, area, unit);
            }
            Herd => {
                herd_game::remove_unit_in(self.owner, area, unit);
            }
        }
    }
    fn choose_herd(&mut self, unit: u64, candidates: &[u64]) -> u64 {
        let Some((holder, random)) = self.owner.inspect(|w| {
            let h = super::player_units::UnitQuery::Unit(unit).resolve(w)?;
            let holder =
                crate::world::UnitView::from_world_handle(w, h).map_or(0, |u| w.units().handle_of_opt(u.holder_id()));
            Some((holder, w.shared.random.clone()))
        }) else {
            return candidates.first().copied().unwrap_or(0);
        };
        super::player_areas::select_herd(
            candidates,
            holder,
            |herd, member| herd_game::has_unit_in(self.owner, herd, member),
            |hi| random.generate_int(0, hi),
        )
    }
    fn tiles(&self, area: u64) -> i32 {
        self.owner.inspect(|w| {
            crate::astar::objects::area_ref_in(w.areas(), w.towns(), area).map_or(0, |a| a.tiles.set.size() as i32)
        })
    }
    fn area_tile(&mut self, unit: u64) -> (i32, i32) {
        let (x, y) = super::unit_calls::game::area_tile(self.owner, unit, true, 1);
        (x as i32, y as i32)
    }
    fn create(&mut self, kind: AreaKind, unit: u64) -> u64 {
        use super::player_areas::Reservation;
        // Construct empty towns in the reservation. Herd creation can reenter
        // the simulation and must wait until the borrow has ended.
        let player = self.player;
        let reservation = self.owner.update(|w| super::player_areas::reserve(w, kind, player, unit));
        match reservation {
            Some(Reservation::Herd { animal, id }) => herd_game::new_herd_in(self.owner, player, (animal, id)),
            Some(Reservation::Town(handle)) => handle,
            None => 0,
        }
    }
    fn publish(&mut self, area: u64) {
        crate::astar::cm_passes::register_player_area_in(self.owner, area);
    }
    fn append(&mut self, kind: AreaKind, area: u64) {
        let list = kind.list();
        self.owner.update(|w| {
            super::player::with_player_mut_in(w, self.player, |pl| pl.lists.as_deref_mut().map(|l| l[list].push(area)))
                .flatten()
                .expect("live player for mLists");
        });
    }
    fn unregister(&mut self, area: u64) {
        crate::astar::cm_passes::unregister_player_area_in(self.owner, area);
    }
    fn erase(&mut self, kind: AreaKind, area: u64, index: Option<usize>) -> bool {
        self.owner.update(|w| {
            let player = w.player_by_handle_mut(self.player).expect("area owner");
            let list = &mut player.lists.as_deref_mut().expect("live player for mLists")[kind.list()];
            let Some(slot) = index.or_else(|| list.iter().position(|&a| a == area)) else { return false };
            if slot >= list.len() {
                return false;
            }
            list.remove(slot);
            true
        })
    }
    fn delete(&mut self, kind: AreaKind, area: u64) {
        match kind {
            Town => town_game::delete_town_in(self.owner, area),
            Herd => herd_game::delete_herd_in(self.owner, area),
        }
    }
    fn merge_members(&mut self, town: u64, old: u64) {
        town_game::merge_in(self.owner, town, old);
    }
    fn group(&self, town: u64) -> u64 {
        self.query(PatrolGroup(town))
    }
    fn refresh(&mut self, town: u64) {
        refresh_town_in(self.owner, town);
    }
    fn last_point(&self, group: u64) -> u64 {
        struct LastPoint(u64);
        impl PlayerQuery for LastPoint {
            type Output = u64;
            fn read(self, w: &crate::World, _: u64) -> u64 {
                patrol_group::last_in(w.patrol_groups(), self.0)
            }
        }
        self.query(LastPoint(group))
    }
    fn remove_point(&mut self, group: u64, point: u64) {
        patrol_group::game_remove(self.owner, group, point);
    }
    fn unpatrol(&mut self, point: u64) {
        super::cu_world::set_patrol_group(&mut super::cu_body::game::Game::for_owner(self.owner), point, 0);
    }
    fn kill(&mut self, point: u64) {
        super::unit_calls::game::kill_for(self.owner, point, true, false, false);
    }
    fn queue_kill(&mut self, point: u64) {
        super::player_units::kill_unit(self.owner, super::player_units::Roster::OwnerOf(point), point, false);
    }
    fn retain(&mut self, group: u64) {
        patrol_group::reference(self.owner, group);
    }
    fn release(&mut self, group: u64) {
        patrol_group::game_dereference(self.owner, group);
    }
    fn next_patrol(&self, previous: u64) -> Option<(u64, u64)> {
        self.query(NextPatrol(previous))
    }
    fn patrol_group(&self, goal: u64) -> u64 {
        super::goal_obj::invoke_in(self.owner, goal, super::rust_goal::GoalAction::PatrolGroup, (0, 0)) as u64
    }
    fn set_patrol(&mut self, goal: u64, group: u64) {
        super::goal_obj::invoke_in(self.owner, goal, super::rust_goal::GoalAction::PatrolSetGroup, (group, 0));
    }
}

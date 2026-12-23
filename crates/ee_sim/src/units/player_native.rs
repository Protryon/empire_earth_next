//! Player record and world operations. The body adapter handles game-owned
//! services separately so no simulation borrow crosses a game callback.

#![allow(clippy::unnecessary_cast)] // c_long is i32 on Windows, i64 on LP64

/// `EEPlayer::RestartTowns` of player `p` in `owner`: every town's `UpdateNearWater`, the last first.
pub fn restart_towns_in(
    owner: &dyn crate::world::game_hooks::GameWorld,
    p: PlayerHandle,
    sim_world: &mut crate::World,
) {
    OwnedPlayerAreas { owner, player: p }.roster(
        |roster| {
            super::town_split::restart(roster.world, roster.player);
        },
        sim_world,
    );
}

pub(crate) use super::player::PlayerMutation;

use super::patrol_group;
use super::player_areas::{
    AreaChoice, AreaKind,
    AreaKind::{Herd, Town},
    AreaRoster, Areas, Membership, Reservation,
};
use super::player_lists::PlayerList;
use crate::astar::objects::AreaKey;
use crate::cp::{herd_game, town_game};
use crate::ids::{AreaRef, GoalId, HerdHandle, PlayerHandle, TownHandle, UnitHandle};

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

/// Player area operations bound to an explicit simulation [`GameWorld`](crate::world::game_hooks::GameWorld).
pub struct OwnedPlayerAreas<'a> {
    pub owner: &'a dyn crate::world::game_hooks::GameWorld,
    pub player: PlayerHandle,
}

use super::player::PlayerEdit;

impl AreaRoster for PlayerEdit<'_> {
    type Patrol = crate::cp::town_world::PatrolPoints;
    fn append(&mut self, kind: AreaKind, area: u64) {
        let list = kind.list();
        let w = &mut *self.world;
        super::player::with_player_mut_in(w, self.player, |pl| pl.lists.as_deref_mut().map(|l| l[list].push(area)))
            .flatten()
            .expect("live player for mLists");
    }
    fn erase(&mut self, kind: AreaKind, area: u64, index: Option<usize>) -> bool {
        let w = &mut *self.world;
        let listed = match kind {
            Town => TownHandle::from_u64(area).map(AreaRef::Town),
            Herd => HerdHandle::from_u64(area).map(AreaRef::Herd),
        };
        if let Some(listed) = listed {
            crate::astar::cm_passes::unregister_player_area(w, listed);
        }
        let player = w.player_by_handle_mut(self.player).expect("area owner");
        let list = &mut player.lists.as_deref_mut().expect("live player for mLists")[kind.list()];
        let Some(slot) = index.or_else(|| list.iter().position(|&a| a == area)) else { return false };
        if slot >= list.len() {
            return false;
        }
        list.remove(slot);
        true
    }
    fn new_town(&mut self, unit: u64) -> u64 {
        match super::player_areas::reserve(self.world, Town, self.player, unit) {
            Some(Reservation::Town(handle)) => handle,
            _ => 0,
        }
    }
    fn publish(&mut self, area: u64) {
        let area = area.find(self.world.areas(), self.world.towns()).expect("live town or herd");
        crate::astar::cm_passes::register_player_area(self.world, area);
    }
    fn take_last_or_retain(&mut self, group: u64) -> Option<u64> {
        patrol_group::take_last_or_retain(self.world, group)
    }
    fn unassigned(&self, kind: AreaKind) -> Vec<u64> {
        let world = &*self.world;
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
    }
    fn previous_area(&self, kind: AreaKind, before: usize, tile: Option<(i32, i32)>) -> Option<(usize, u64)> {
        let world = &*self.world;
        let player = world.player_by_handle(self.player)?;
        let areas = &player.lists.as_deref()?[kind.list()];
        areas
            .iter()
            .copied()
            .enumerate()
            .take(before)
            .rev()
            .find(|&(_, area)| tile.is_none_or(|t| contains_tile(world, area, t)))
    }
    fn town_tile(&self, unit: u64) -> Option<(i32, i32)> {
        crate::cp::town_world::town_tile(self.world, UnitHandle::from_u64(unit)?)
    }
    fn town_accepts(&mut self, town: u64, unit: u64) -> bool {
        let (Some(town), Some(unit)) = (TownHandle::from_u64(town), UnitHandle::from_u64(unit)) else { return false };
        town_game::can_take(self.world, town, unit)
    }
    fn animal(&self, unit: u64) -> bool {
        self.world.units().get_by_handle(unit).is_some_and(|u| crate::cp::herd_world::is_placed_animal(self.world, u))
    }
    fn herd_has(&self, herd: u64, unit: u64) -> bool {
        herd_has(self.world, herd, unit)
    }
    fn herd_choice(&mut self, unit: u64) -> AreaChoice {
        use std::ops::ControlFlow::Break;
        let world = &*self.world;
        let placed = UnitHandle::from_u64(unit).and_then(|unit| crate::cp::herd_world::placed_animal(world, unit));
        let Some(animal) = placed else {
            return Break(Membership::Rejected);
        };
        let herds = world
            .player_by_handle(self.player)
            .and_then(|p| p.lists.as_deref())
            .map_or(&[][..], |lists| &lists[PlayerList::Herds][..]);
        if let Some(choice) = super::player_areas::herd_choice(
            herds,
            unit,
            UnitHandle::opt_u64(animal.holder),
            |herd| HerdHandle::from_u64(herd).is_some_and(|herd| crate::cp::herd_world::can_join(world, herd, &animal)),
            |herd, member| herd_has(world, herd, member),
        ) {
            return choice;
        }
        Break(match super::player_areas::reserve(self.world, Herd, self.player, unit) {
            Some(Reservation::Herd { animal, id }) => Membership::NewHerd { animal, id },
            _ => Membership::Rejected,
        })
    }
    fn tiles(&self, area: u64) -> i32 {
        crate::astar::objects::area_ref_in(self.world.areas(), self.world.towns(), area)
            .map_or(0, |a| a.tiles.set.size() as i32)
    }
    fn group(&self, town: u64) -> u64 {
        self.world.towns().get(town).and_then(|t| t.town.mPatrolGroup).map_or(0, crate::ids::PatrolGroupId::to_raw)
    }
    fn missing_patrol(
        &mut self,
        mode: super::player_rest::TownRefresh,
        scan: &mut super::player_rest::PatrolScan,
    ) -> Option<Self::Patrol> {
        scan.advance(self.world, self.player, mode)
    }
    fn next_patrol(&self, mut previous: u64) -> Option<(u64, GoalId)> {
        let w = &*self.world;
        loop {
            let u = super::player_units::next_unit_in(w, self.player, previous)?;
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
            if super::goal_obj::goal_kind_at_in(w, goal) == 9 {
                return Some((u, goal));
            }
        }
    }
}

impl Areas for OwnedPlayerAreas<'_> {
    type Patrol = crate::cp::town_world::PatrolPoints;
    type Records<'w> = PlayerEdit<'w>;
    fn roster<R>(&mut self, scan: impl FnOnce(&mut Self::Records<'_>) -> R, sim_world: &mut crate::World) -> R {
        PlayerEdit::run(self.owner, self.player, scan, sim_world)
    }
    fn membership(
        &mut self,
        kind: AreaKind,
        unit: u64,
        pending: Option<u64>,
        sim_world: &mut crate::World,
    ) -> Membership {
        use std::ops::ControlFlow::{Break, Continue};
        let (tie, draw) = match self.roster(
            |r| r.plan_member(kind, unit, pending).map_continue(|tie| (tie, r.world.try_gameplay_draw())),
            sim_world,
        ) {
            Break(choice) => return choice,
            Continue(pair) => pair,
        };
        let draw = match draw {
            Ok(draw) => draw,
            Err(wait) => {
                let Some(draw) = wait.finish(self.owner, sim_world) else { return Membership::Rejected };
                draw
            }
        };
        tie.choose(|hi| ee_base::random::RandomStream::integer_from_draw(draw, 0, hi))
    }
    fn add(&mut self, kind: AreaKind, area: u64, unit: u64, sim_world: &mut crate::World) -> bool {
        let Some(unit) = UnitHandle::from_u64(unit) else { return false };
        match kind {
            Town => {
                TownHandle::from_u64(area).is_some_and(|town| town_game::add_unit_in(self.owner, town, unit, sim_world))
            }
            Herd => {
                HerdHandle::from_u64(area).is_some_and(|herd| herd_game::add_unit_in(self.owner, herd, unit, sim_world))
            }
        }
    }
    fn remove(&mut self, kind: AreaKind, area: u64, unit: u64, sim_world: &mut crate::World) {
        let Some(unit) = UnitHandle::from_u64(unit) else { return };
        match kind {
            Town => {
                if let Some(town) = TownHandle::from_u64(area) {
                    town_game::remove_unit_in(self.owner, town, unit, sim_world);
                }
            }
            Herd => {
                if let Some(herd) = HerdHandle::from_u64(area) {
                    herd_game::remove_unit_in(self.owner, herd, unit, sim_world);
                }
            }
        }
    }
    fn create_herd(&mut self, animal: i32, id: u16, sim_world: &mut crate::World) -> u64 {
        let player = self.player;
        herd_game::new_herd_in(self.owner, player, (animal, id), sim_world).raw_u64()
    }
    fn delete(&mut self, kind: AreaKind, area: u64, sim_world: &mut crate::World) {
        match kind {
            Town => {
                if let Some(town) = TownHandle::from_u64(area) {
                    town_game::delete_town_in(self.owner, town, sim_world);
                }
            }
            Herd => {
                if let Some(herd) = HerdHandle::from_u64(area) {
                    herd_game::delete_herd_in(self.owner, herd, sim_world);
                }
            }
        }
    }
    fn merge_members(&mut self, town: u64, old: u64, sim_world: &mut crate::World) {
        if let (Some(town), Some(old)) = (TownHandle::from_u64(town), TownHandle::from_u64(old)) {
            town_game::merge_in(self.owner, town, old, sim_world);
        }
    }
    fn refresh(&mut self, route: Self::Patrol, sim_world: &mut crate::World) {
        route.apply(self.owner, sim_world);
    }
    fn unpatrol(&mut self, point: u64, sim_world: &mut crate::World) {
        super::cu_world::set_patrol_group(
            &mut super::cu_body::game::Game::for_owner(self.owner),
            crate::ids::UnitHandle::from_u64(point),
            0,
            sim_world,
        );
    }
    fn kill(&mut self, point: u64, sim_world: &mut crate::World) {
        super::unit_calls::game::kill_for(self.owner, point, true, false, false, sim_world);
    }
    fn queue_kill(&mut self, point: u64, sim_world: &mut crate::World) {
        super::player_units::kill_unit(
            self.owner,
            super::player_units::Roster::OwnerOf(point),
            point,
            false,
            sim_world,
        );
    }
    fn release(&mut self, group: u64, sim_world: &mut crate::World) {
        patrol_group::game_dereference(self.owner, group, sim_world);
    }
    fn patrol_group(&self, goal: GoalId, sim_world: &mut crate::World) -> u64 {
        super::goal_obj::invoke_in(
            self.owner,
            goal,
            super::rust_goal::GoalAction::PatrolGroup,
            crate::units::rust_goal::GoalArgs::None,
            sim_world,
        ) as u64
    }
    fn set_patrol(&mut self, goal: GoalId, group: u64, sim_world: &mut crate::World) {
        super::goal_obj::invoke_in(
            self.owner,
            goal,
            super::rust_goal::GoalAction::PatrolSetGroup,
            crate::units::rust_goal::GoalArgs::Route { group: crate::ids::PatrolGroupId::from_raw(group), point: None },
            sim_world,
        );
    }
}

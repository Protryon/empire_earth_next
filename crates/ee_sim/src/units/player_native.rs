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
    AreaRoster, Areas, Membership, OwnedArea, Reservation,
};
use crate::cp::{herd_game, town_game};
use crate::ids::{AreaRef, GoalId, HerdHandle, PatrolGroupId, PlayerHandle, TownHandle, UnitHandle};

fn contains_tile(world: &crate::World, town: TownHandle, (x, y): (i32, i32)) -> bool {
    crate::astar::cm_host::contains_in(world, town, crate::astar::continent_grid::TilePoint { x, y })
}

fn herd_has(world: &crate::World, herd: HerdHandle, unit: UnitHandle) -> bool {
    world.areas().herd_fields(herd).is_some_and(|fields| {
        fields
            .mLists
            .units
            .iter()
            .any(|&id| super::ffi::resolve_unit_in(world, id).is_some_and(|member| member.key() == Some(unit)))
    })
}

/// Player area operations bound to an explicit simulation [`GameWorld`](crate::world::game_hooks::GameWorld).
pub struct OwnedPlayerAreas<'a> {
    pub owner: &'a dyn crate::world::game_hooks::GameWorld,
    pub player: PlayerHandle,
}

use super::player::PlayerEdit;

/// The occupied slots below `before`, the last first.
fn last_occupied<T: Copy>(slots: &[Option<T>], before: usize) -> impl Iterator<Item = (usize, T)> + '_ {
    slots.iter().enumerate().take(before).rev().filter_map(|(index, &area)| Some((index, area?)))
}

impl AreaRoster for PlayerEdit<'_> {
    type Patrol = crate::cp::town_world::PatrolPoints;
    fn append(&mut self, area: OwnedArea) {
        let player = self.world.player_by_handle_mut(self.player);
        let lists = player.and_then(|p| p.lists.as_deref_mut()).expect("live player for mLists");
        match area {
            OwnedArea::Town(town) => lists.towns.push(Some(town)),
            OwnedArea::Herd(herd) => lists.herds.push(Some(herd)),
        }
    }
    fn erase(&mut self, area: OwnedArea, index: Option<usize>) -> bool {
        fn erase_slot<T: PartialEq>(list: &mut Vec<Option<T>>, area: T, index: Option<usize>) -> bool {
            let slot = index.or_else(|| list.iter().position(|a| a.as_ref() == Some(&area)));
            slot.filter(|&slot| slot < list.len()).map(|slot| list.remove(slot)).is_some()
        }
        crate::astar::cm_passes::unregister_player_area(self.world, area.into());
        let player = self.world.player_by_handle_mut(self.player).expect("area owner");
        let lists = player.lists.as_deref_mut().expect("live player for mLists");
        match area {
            OwnedArea::Town(town) => erase_slot(&mut lists.towns, town, index),
            OwnedArea::Herd(herd) => erase_slot(&mut lists.herds, herd, index),
        }
    }
    fn new_town(&mut self, unit: UnitHandle) -> Option<TownHandle> {
        match super::player_areas::reserve(self.world, Town, self.player, unit)? {
            Reservation::Town(town) => Some(town),
            Reservation::Herd { .. } => None,
        }
    }
    fn publish(&mut self, area: OwnedArea) {
        crate::astar::cm_passes::register_player_area(self.world, area.into());
    }
    fn take_last_or_retain(&mut self, group: PatrolGroupId) -> Option<UnitHandle> {
        patrol_group::take_last_or_retain(self.world, group)
    }
    fn unassigned(&self, kind: AreaKind) -> Vec<UnitHandle> {
        let world = &*self.world;
        let Some(player) = world.player_by_handle(self.player) else { return Vec::new() };
        let view = crate::world::PlayerView::from_player(player);
        view.units_in(world)
            .filter_map(|u| {
                let complex = u.complex_unit_in(world)?;
                let handle = complex.key();
                match kind {
                    Town => {
                        let info = super::player_views::unit_info(world, handle);
                        if !info.land_building || info.container.is_some() {
                            return None;
                        }
                        let tile = super::player_areas::assignment_tile(
                            (u.rts_fields().mTileX, u.rts_fields().mTileY),
                            complex.rts_fields().mTileX,
                            complex.complex_fields().mLastMapPosition,
                        );
                        (tile.0 != super::player_areas::OFF_MAP
                            && !view.towns().iter().rev().flatten().any(|&town| contains_tile(world, town, tile)))
                        .then_some(handle)
                    }
                    Herd => {
                        let animal = world.units().get_by_handle(handle)?;
                        (crate::cp::herd_world::is_placed_animal(world, animal)
                            && !view.herds().iter().rev().flatten().any(|&herd| herd_has(world, herd, handle)))
                        .then_some(handle)
                    }
                }
            })
            .collect()
    }
    fn previous_town(&self, before: usize, tile: Option<(i32, i32)>) -> Option<(usize, TownHandle)> {
        let towns = &self.world.player_by_handle(self.player)?.lists.as_deref()?.towns;
        last_occupied(towns, before).find(|&(_, town)| tile.is_none_or(|tile| contains_tile(self.world, town, tile)))
    }
    fn previous_herd(&self, before: usize) -> Option<(usize, HerdHandle)> {
        last_occupied(&self.world.player_by_handle(self.player)?.lists.as_deref()?.herds, before).next()
    }
    fn town_tile(&self, unit: UnitHandle) -> Option<(i32, i32)> {
        crate::cp::town_world::town_tile(self.world, unit)
    }
    fn town_accepts(&mut self, town: TownHandle, unit: UnitHandle) -> bool {
        town_game::can_take(self.world, town, unit)
    }
    fn animal(&self, unit: UnitHandle) -> bool {
        self.world.units().get_by_handle(unit).is_some_and(|u| crate::cp::herd_world::is_placed_animal(self.world, u))
    }
    fn herd_has(&self, herd: HerdHandle, unit: UnitHandle) -> bool {
        herd_has(self.world, herd, unit)
    }
    fn herd_choice(&mut self, unit: UnitHandle) -> AreaChoice {
        use std::ops::ControlFlow::Break;
        let world = &*self.world;
        let Some(animal) = crate::cp::herd_world::placed_animal(world, unit) else {
            return Break(Membership::Rejected);
        };
        let herds = world
            .player_by_handle(self.player)
            .and_then(|p| p.lists.as_deref())
            .map_or(&[][..], |lists| &lists.herds[..]);
        if let Some(choice) = super::player_areas::herd_choice(
            herds,
            unit,
            animal.holder,
            |herd| crate::cp::herd_world::can_join(world, herd, &animal),
            |herd, member| herd_has(world, herd, member),
        ) {
            return choice;
        }
        Break(match super::player_areas::reserve(self.world, Herd, self.player, unit) {
            Some(Reservation::Herd { animal, id }) => Membership::NewHerd { animal, id },
            _ => Membership::Rejected,
        })
    }
    fn tiles(&self, area: OwnedArea) -> i32 {
        crate::astar::objects::area_ref_in(self.world.areas(), self.world.towns(), AreaRef::from(area))
            .map_or(0, |a| a.tiles.set.size() as i32)
    }
    fn group(&self, town: TownHandle) -> Option<PatrolGroupId> {
        self.world.towns().get(town).and_then(|t| t.town.mPatrolGroup)
    }
    fn missing_patrol(
        &mut self,
        mode: super::player_rest::TownRefresh,
        scan: &mut super::player_rest::PatrolScan,
    ) -> Option<Self::Patrol> {
        scan.advance(self.world, self.player, mode)
    }
    fn next_patrol(&self, mut previous: Option<UnitHandle>) -> Option<(UnitHandle, GoalId)> {
        let w = &*self.world;
        loop {
            let u = super::player_units::next_unit_in(w, self.player, previous)?;
            previous = Some(u);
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
        unit: UnitHandle,
        pending: Option<OwnedArea>,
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
    fn add(&mut self, area: OwnedArea, unit: UnitHandle, sim_world: &mut crate::World) -> bool {
        match area {
            OwnedArea::Town(town) => town_game::add_unit_in(self.owner, town, unit, sim_world),
            OwnedArea::Herd(herd) => herd_game::add_unit_in(self.owner, herd, unit, sim_world),
        }
    }
    fn remove(&mut self, area: OwnedArea, unit: UnitHandle, sim_world: &mut crate::World) {
        match area {
            OwnedArea::Town(town) => {
                town_game::remove_unit_in(self.owner, town, unit, sim_world);
            }
            OwnedArea::Herd(herd) => {
                herd_game::remove_unit_in(self.owner, herd, unit, sim_world);
            }
        }
    }
    fn create_herd(&mut self, animal: i32, id: u16, sim_world: &mut crate::World) -> HerdHandle {
        herd_game::new_herd_in(self.owner, self.player, (animal, id), sim_world)
    }
    fn delete(&mut self, area: OwnedArea, sim_world: &mut crate::World) {
        match area {
            OwnedArea::Town(town) => town_game::delete_town_in(self.owner, town, sim_world),
            OwnedArea::Herd(herd) => herd_game::delete_herd_in(self.owner, herd, sim_world),
        }
    }
    fn merge_members(&mut self, town: TownHandle, old: TownHandle, sim_world: &mut crate::World) {
        town_game::merge_in(self.owner, town, old, sim_world);
    }
    fn refresh(&mut self, route: Self::Patrol, sim_world: &mut crate::World) {
        route.apply(self.owner, sim_world);
    }
    fn unpatrol(&mut self, point: UnitHandle, sim_world: &mut crate::World) {
        super::cu_world::set_patrol_group(
            &mut super::cu_body::game::Game::for_owner(self.owner),
            Some(point),
            None,
            sim_world,
        );
    }
    fn kill(&mut self, point: UnitHandle, sim_world: &mut crate::World) {
        super::unit_calls::game::kill_for(self.owner, Some(point), true, false, false, sim_world);
    }
    fn queue_kill(&mut self, point: UnitHandle, sim_world: &mut crate::World) {
        super::player_units::kill_unit(
            self.owner,
            super::player_units::Roster::OwnerOf(Some(point)),
            point,
            false,
            sim_world,
        );
    }
    fn release(&mut self, group: PatrolGroupId, sim_world: &mut crate::World) {
        patrol_group::game_dereference(self.owner, group, sim_world);
    }
    fn patrol_group(&self, goal: GoalId, sim_world: &mut crate::World) -> Option<PatrolGroupId> {
        let group = super::goal_obj::invoke_in(
            self.owner,
            goal,
            super::rust_goal::GoalAction::PatrolGroup,
            crate::units::rust_goal::GoalArgs::None,
            sim_world,
        );
        PatrolGroupId::from_raw(group as u64)
    }
    fn set_patrol(&mut self, goal: GoalId, group: PatrolGroupId, sim_world: &mut crate::World) {
        super::goal_obj::invoke_in(
            self.owner,
            goal,
            super::rust_goal::GoalAction::PatrolSetGroup,
            crate::units::rust_goal::GoalArgs::Route { group: Some(group), point: None },
            sim_world,
        );
    }
}

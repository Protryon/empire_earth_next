//! The teams' store (were `EEWorld::mTeams`, a `std::vector<EETeam>`; Rust owns them since round 12 and is their
//! only store since game core round 16), with stances read from its player slots.

use super::teams::{self, Teams};
use crate::ids::{PlayerId, UnitHandle};
use std::sync::Arc;

/// The team count (`mTeams.size()`).
pub fn count_in(world: &crate::World) -> usize {
    world.teams.len()
}

/// Team membership and the matching save counters at a single instant.
/// A subsequent diplomatic change copies the lists only if a reader still holds them.
pub struct TeamSnapshot {
    pub teams: Arc<Teams>,
    pub area_ids: crate::units::player_areas::AreaIds,
}

impl TeamSnapshot {
    pub fn sole_team(&self) -> Option<&[PlayerId]> {
        match self.teams.as_slice() {
            [team] => Some(team),
            _ => None,
        }
    }
}

/// The records copied into a save never need to visit a team's units.
pub fn snapshot(world: &crate::World) -> TeamSnapshot {
    TeamSnapshot { teams: Arc::clone(&world.teams), area_ids: world.area_ids }
}

/// Player slots for this team, empty when absent.
pub fn players_in(world: &crate::World, team: usize) -> &[PlayerId] {
    world.teams.get(team).map_or(&[], Vec::as_slice)
}

/// Earlier completion wins. The lower player number breaks a tie.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) struct Wonder {
    pub built_ms: u32,
    pub player: PlayerId,
}

fn winning_wonder(wonders: impl Iterator<Item = Wonder>, needed: usize, entries: &mut Vec<Wonder>) -> Option<Wonder> {
    let index = needed.checked_sub(1)?;
    if index == 0 {
        return wonders.min();
    }
    entries.clear();
    entries.extend(wonders);
    if index >= entries.len() {
        return None;
    }
    entries.sort();
    Some(entries[index])
}

fn wonders(world: &crate::World, player: PlayerId) -> &[UnitHandle] {
    let lists = world.player(player).and_then(|player| player.lists.as_deref());
    lists.map_or(&[][..], |l| l.wonders.as_slice())
}

/// In match order, yield each eligible team's original index and the wonder
/// that started its clock. Keep just one scratch list across teams.
pub(crate) fn standings_in(world: &crate::World, needed: usize) -> impl Iterator<Item = (usize, Wonder)> + '_ {
    let teams = if needed == 0 { &[][..] } else { world.teams.as_slice() };
    let mut entries = Vec::new();
    teams.iter().enumerate().filter_map(move |(team_index, players)| {
        let candidates = players.iter().flat_map(|&player| {
            wonders(world, player).iter().take(needed).map(move |&handle| {
                // The wonder's construction time occupies its cloak word.
                let built_ms = crate::units::rec::unit_in(world, handle).map_or(0, |unit| unit.complex.cloaked);
                Wonder { built_ms, player }
            })
        });
        Some((team_index, winning_wonder(candidates, needed, &mut entries)?))
    })
}

pub fn has_enough_wonders_in(w: &crate::World, team: usize) -> bool {
    let Some(view) = crate::world::WorldView::from_world(w) else { return false };
    meets_wonder_goal(w, team, view.wonders_to_win() as u32)
}

pub(crate) fn meets_wonder_goal(w: &crate::World, team: usize, needed: u32) -> bool {
    needed != 0
        && players_in(w, team).iter().fold(0u32, |count, &id| count.wrapping_add(wonders(w, id).len() as u32)) >= needed
}

/// Borrow team membership in match order.
pub fn all_in(world: &crate::World) -> &Teams {
    &world.teams
}

/// A Lua call must never skip the destructor of an owned team list. Keep
/// the usual case on the stack and page longer overlapping lists in order.
#[derive(Clone, Copy)]
pub(crate) struct Allies {
    pub slots: [u8; 32],
    pub more: bool,
}

impl Allies {
    pub fn read(teams: &Teams, player: PlayerId, present: &[bool; PLAYERS], skip: usize) -> Self {
        let mut members = teams
            .iter()
            .filter(|team| team.contains(&player))
            .flatten()
            .copied()
            .filter(|&id| id != player && id != PlayerId::GAIA && present[id.index()])
            .skip(skip);
        let slots = std::array::from_fn(|_| members.next().map_or(0, PlayerId::raw));
        Self { slots, more: members.next().is_some() }
    }
}

/// Test membership in a specific team.
pub fn contains_in(world: &crate::World, team: usize, player: PlayerId) -> bool {
    world.teams.get(team).is_some_and(|p| p.contains(&player))
}

/// Snapshot only the player facts needed to regroup teams before changing them.
struct Stances {
    present: [bool; PLAYERS],
    observer: [bool; PLAYERS],
    enemy: [[bool; PLAYERS]; PLAYERS],
}

/// `players[17]`.
const PLAYERS: usize = 17;

impl Stances {
    /// Reads stances directly from `world`'s player slots (`0..17`).
    fn from_world(world: &crate::World) -> Self {
        let mut s =
            Stances { present: [false; PLAYERS], observer: [false; PLAYERS], enemy: [[false; PLAYERS]; PLAYERS] };
        for (pid, pl) in world.players() {
            let i = pid.index();
            if i >= PLAYERS {
                continue;
            }
            s.present[i] = true;
            s.observer[i] = pl.rts.observer_mode;
            for j in 0..PLAYERS {
                s.enemy[i][j] = pl.saved.enemies.get(j).is_some_and(|&e| e != 0);
            }
        }
        s
    }

    fn present(&self, p: PlayerId) -> bool {
        self.present[p.index()]
    }
    fn enemy(&self, a: PlayerId, b: PlayerId) -> bool {
        self.enemy[a.index()][b.index()]
    }
}

/// `EEWorld::AddAlliance`.
pub fn ally_in(world: &mut crate::World, pair: (PlayerId, PlayerId)) {
    let s = Stances::from_world(world);
    teams::add_alliance(Arc::make_mut(&mut world.teams), pair.0, pair.1, &|x, y| s.enemy(x, y));
}

/// `EEWorld::BreakAlliance`.
pub fn break_alliance_in(world: &mut crate::World, pair: (PlayerId, PlayerId)) {
    let s = Stances::from_world(world);
    teams::break_alliance(Arc::make_mut(&mut world.teams), pair.0, pair.1, &|p| s.present(p), &|x, y| s.enemy(x, y));
}

/// `EEWorld::RemovePlayerFromTeams`.
pub fn remove_player_in(world: &mut crate::World, player: PlayerId) {
    let s = Stances::from_world(world);
    teams::remove_player(Arc::make_mut(&mut world.teams), player, &|p| s.present(p), &|x, y| s.enemy(x, y));
}

/// Regroup the active players using their current stances.
pub fn rebuild_in(world: &mut crate::World, player_count: usize) {
    let s = Stances::from_world(world);
    world.teams = Arc::new(teams::rebuild(player_count, &|i| s.observer[i.index()], &|a, b| s.enemy(a, b)));
}

/// Preserve the order of loaded teams, including empty slots.
pub fn append_in(world: &mut crate::World, teams: Teams) {
    Arc::make_mut(&mut world.teams).extend(teams);
}

/// Clear the teams for a new game or world reset.
pub fn clear_in(world: &mut crate::World) {
    if let Some(teams) = Arc::get_mut(&mut world.teams) {
        teams.clear();
    } else {
        world.teams = Arc::default();
    }
}

/// Replace a team in the supplied world, allowing empty slots before it.
pub fn set_team_in(world: &mut crate::World, team: usize, players: &[PlayerId]) {
    let teams = Arc::make_mut(&mut world.teams);
    if team >= teams.len() {
        teams.resize(team + 1, Vec::new());
    }
    teams[team] = players.to_vec();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seat(number: u8) -> PlayerId {
        PlayerId::new(number).unwrap()
    }

    fn seats<const N: usize>(numbers: [u8; N]) -> Vec<PlayerId> {
        numbers.map(seat).to_vec()
    }

    #[test]
    fn player_allies_follow_team_order_across_pages_and_skip_missing_slots() {
        let mut world = crate::World::new();
        let mut present = [false; PLAYERS];
        present[1..=3].fill(true);
        world.teams = Arc::new(vec![seats([2, 3]), seats([1, 0, 4, 3]), seats([1, 2, 3, 2])]);
        Arc::make_mut(&mut world.teams).extend((0..29).map(|_| seats([2, 1])));
        let page = Allies::read(&world.teams, seat(1), &present, 0);
        assert!(page.more);
        assert_eq!(&page.slots[..4], &[3, 2, 3, 2]);
        assert!(page.slots[4..].iter().all(|&x| x == 2));
        let next = Allies::read(&world.teams, seat(1), &present, page.slots.len());
        assert!(!next.more);
        assert_eq!(&next.slots[..2], &[2, 0]);
    }

    #[test]
    fn team_snapshots_are_bound_to_the_supplied_world() {
        let mut first = crate::World::new();
        let mut second = crate::World::new();
        set_team_in(&mut first, 0, &seats([1, 3]));
        set_team_in(&mut second, 0, &seats([4]));
        first.area_ids.town = 11;
        second.area_ids.town = 22;
        let saved = snapshot(&first);
        let other = snapshot(&second);
        clear_in(&mut first);
        assert_eq!(saved.sole_team(), Some(seats([1, 3]).as_slice()));
        assert_eq!(saved.area_ids.town, 11);
        assert_eq!(other.sole_team(), Some(seats([4]).as_slice()));
        assert_eq!(other.area_ids.town, 22);
    }

    #[test]
    fn the_store_answers_count_players_and_membership() {
        let mut w = crate::World::new();
        append_in(&mut w, vec![seats([1, 3]), seats([2])]);
        let saved = snapshot(&w);
        assert_eq!(saved.teams.len(), 2);
        assert_eq!(saved.sole_team(), None);
        assert!(contains_in(&w, 0, seat(3)) && !contains_in(&w, 1, seat(3)) && !contains_in(&w, 9, seat(1)));
        clear_in(&mut w);
        assert!(all_in(&w).is_empty());
        assert_eq!(*saved.teams, vec![seats([1, 3]), seats([2])]);
        append_in(&mut w, vec![vec![]]);
        assert_eq!(snapshot(&w).sole_team(), Some([].as_slice()));
    }

    #[test]
    fn standing_bounds_each_players_wonders_and_uses_unsigned_times() {
        let mut world = crate::World::new();
        set_team_in(&mut world, 0, &seats([3, 2]));
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.complex.cloaked = u32::MAX;
        let (_, handle) = world.units_mut().insert(unit, false);
        let gone = UnitHandle::fixture(0xdead);
        for (index, values) in [(3, vec![handle, gone]), (2, vec![gone])] {
            let mut p = Box::new(crate::world::player::Player::new());
            p.lists.get_or_insert_with(Default::default).wonders = values;
            world.set_player(crate::ids::PlayerId::new(index).unwrap(), p);
        }
        set_team_in(&mut world, 1, &seats([1]));
        set_team_in(&mut world, 2, &seats([2]));
        let winner = |slot| Wonder { built_ms: 0, player: seat(slot) };
        assert!(standings_in(&world, 1).eq([(0, winner(2)), (2, winner(2))]));
        assert!(standings_in(&world, 2).eq([(0, winner(3))]));
        assert!(standings_in(&world, 3).eq([(0, Wonder { built_ms: u32::MAX, player: seat(3) })]));
        assert!(standings_in(&world, 0).next().is_none());
        assert!(standings_in(&world, 4).next().is_none());
    }

    #[test]
    fn the_required_wonder_uses_time_then_player() {
        let wonder = |built_ms, slot| Wonder { built_ms, player: seat(slot) };
        let entries = [wonder(5000, 3), wonder(1000, 2), wonder(1000, 1), wonder(9000, 2)];
        let mut sorted = entries;
        sorted.sort();
        let mut scratch = Vec::new();
        assert_eq!(winning_wonder(entries.into_iter(), 0, &mut scratch), None);
        assert_eq!(winning_wonder(entries.into_iter(), 1, &mut scratch), Some(wonder(1_000, 1)));
        assert_eq!(scratch.capacity(), 0);
        for needed in 2..=entries.len() + 1 {
            assert_eq!(winning_wonder(entries.into_iter(), needed, &mut scratch), sorted.get(needed - 1).copied());
        }
    }

    #[test]
    fn setting_a_team_in_an_explicit_world_keeps_empty_slots() {
        let mut world = crate::World::default();
        set_team_in(&mut world, 2, &seats([3]));
        set_team_in(&mut world, 0, &seats([1, 2]));
        assert_eq!(all_in(&world), &[seats([1, 2]), vec![], seats([3])]);
    }

    #[test]
    fn ordered_regrouping_uses_occupied_slots_and_skips_observers() {
        use crate::{ids::PlayerId, world::player::Player};

        let mut world = crate::World::default();
        for i in 1..=4 {
            let mut pl = Box::new(Player::new());
            pl.rts.observer_mode = i == 4;
            for (j, e) in pl.saved.enemies.iter_mut().enumerate() {
                *e = u32::from((i == 3) != (j == 3));
            }
            world.set_player(PlayerId::from_index(i).unwrap(), pl);
        }
        rebuild_in(&mut world, 5);
        let expected = teams::rebuild(5, &|p| p == seat(4), &|a, b| (a == seat(3)) != (b == seat(3)));
        assert_eq!(*world.teams, expected);
        assert_eq!(*world.teams, [seats([3]), seats([1, 2])]);
        let one = PlayerId::new(1).unwrap();
        world.player_mut(one).unwrap().saved.enemies[2] = 1;
        break_alliance_in(&mut world, (seat(1), seat(2)));
        assert_eq!(*world.teams, [seats([3]), seats([2]), seats([1])]);
        world.player_mut(one).unwrap().saved.enemies[2] = 0;
        ally_in(&mut world, (seat(1), seat(2)));
        assert_eq!(*world.teams, expected);
        remove_player_in(&mut world, PlayerId::new(3).unwrap());
        assert_eq!(*world.teams, [seats([1, 2])]);
        let stances = Stances::from_world(&world);
        assert!(!stances.present(seat(0)) && !stances.present(seat(16)));
    }
}

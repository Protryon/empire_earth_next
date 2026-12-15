//! The teams' store (were `EEWorld::mTeams`, a `std::vector<EETeam>`; Rust owns them since round 12 and is their
//! only store since game core round 16), with stances read from its player slots.

use super::teams::{self, Teams};
use crate::world::game_hooks::{with_world, with_world_mut};

fn with_teams_read<R>(f: impl FnOnce(&crate::World) -> R) -> R {
    with_world(f)
}

/// [`count`] operating directly on `world`.
pub fn count_in(world: &crate::World) -> usize {
    world.teams.len()
}

/// The team count (`mTeams.size()`).
pub fn count() -> usize {
    with_teams_read(count_in)
}

/// Player slots for this team, empty when absent.
pub fn players_in(world: &crate::World, team: usize) -> &[u32] {
    world.teams.get(team).map_or(&[], Vec::as_slice)
}

/// Current team membership and the first `needed` timestamps per player.
/// The winning entry is selected afterwards, without retaining unit handles.
pub struct Standing {
    pub players: Vec<u32>,
    pub wonders: Vec<(u32, u32)>,
}

fn standing_in<'a>(
    world: &crate::World,
    team: usize,
    needed: u32,
    wonders: impl Fn(u32) -> &'a [u64],
) -> Option<Standing> {
    let players = world.teams.get(team)?.clone();
    let mut entries = Vec::new();
    if needed != 0 {
        for &id in &players {
            for &handle in wonders(id).iter().take(needed as usize) {
                // The wonder's construction time occupies its cloak word.
                let time = crate::units::rec::unit_in(world, handle).map_or(0, |unit| unit.complex.mCloaked);
                entries.push((time, id));
            }
        }
    }
    Some(Standing { players, wonders: entries })
}

pub fn standing(team: usize, needed: u32) -> Option<Standing> {
    use crate::units::player_lists::PlayerList;
    with_teams_read(|world| {
        let view = crate::world::WorldView::from_world(world);
        standing_in(world, team, needed, |slot| {
            let lists = view.as_ref().and_then(|v| v.player(slot as usize)).and_then(|p| p.player().lists.as_deref());
            lists.map_or(&[][..], |l| l[PlayerList::Wonders].as_slice())
        })
    })
}

pub fn has_enough_wonders_in(w: &crate::World, team: usize) -> bool {
    use crate::units::player_lists::PlayerList;
    let Some(view) = crate::world::WorldView::from_world(w) else { return false };
    let needed = view.wonders_to_win() as u32;
    needed != 0
        && players_in(w, team).iter().fold(0u32, |count, &id| {
            let lists = view.player(id as usize).and_then(|p| p.player().lists.as_deref());
            count.wrapping_add(lists.map_or(0, |l| l[PlayerList::Wonders].len() as u32))
        }) >= needed
}

/// [`all`] operating directly on `world`.
pub fn all_in(world: &crate::World) -> &Teams {
    &world.teams
}

/// The teams, copied.
pub fn all() -> Teams {
    with_teams_read(|w| all_in(w).clone())
}

/// Test membership in a specific team.
pub fn contains_in(world: &crate::World, team: usize, player: u32) -> bool {
    world.teams.get(team).is_some_and(|p| p.contains(&player))
}

/// Snapshot only the player facts needed to regroup teams before changing them.
struct Stances {
    present: [bool; PLAYERS],
    observer: [bool; PLAYERS],
    enemy: [[bool; PLAYERS]; PLAYERS],
}

/// `mPlayers[17]`.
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
            s.observer[i] = pl.rts.mObserverMode;
            for j in 0..PLAYERS {
                s.enemy[i][j] = pl.saved.mEnemies.get(j).is_some_and(|&e| e != 0);
            }
        }
        s
    }

    fn present(&self, p: u32) -> bool {
        self.present.get(p as usize).copied().unwrap_or(false)
    }
    fn enemy(&self, a: u32, b: u32) -> bool {
        self.enemy.get(a as usize).and_then(|r| r.get(b as usize)).copied().unwrap_or(false)
    }
}

/// `EEWorld::AddAlliance`.
pub fn ally_in(world: &mut crate::World, pair: (u32, u32)) {
    let s = Stances::from_world(world);
    teams::add_alliance(&mut world.teams, pair.0, pair.1, &|x, y| s.enemy(x, y));
}

/// `EEWorld::BreakAlliance`.
pub fn break_alliance_in(world: &mut crate::World, pair: (u32, u32)) {
    let s = Stances::from_world(world);
    teams::break_alliance(&mut world.teams, pair.0, pair.1, &|p| s.present(p), &|x, y| s.enemy(x, y));
}

/// `EEWorld::RemovePlayerFromTeams`.
pub fn remove_player_in(world: &mut crate::World, player: u32) {
    let s = Stances::from_world(world);
    teams::remove_player(&mut world.teams, player, &|p| s.present(p), &|x, y| s.enemy(x, y));
}

/// Regroup the active players using their current stances.
pub fn rebuild_in(world: &mut crate::World, player_count: u32) {
    let s = Stances::from_world(world);
    world.teams =
        teams::rebuild(player_count, &|i| s.observer.get(i as usize).copied().unwrap_or(false), &|a, b| s.enemy(a, b));
}

/// Team edits requested by the game. A rebuild reads its players and installs
/// the ordered result under a single borrow. Follow-up game actions run afterwards.
pub enum TeamChange {
    Ally(u32, u32),
    Break(u32, u32),
    Remove(u32),
    Rebuild(u32),
    Append(Teams),
    Clear,
}

pub fn change(edit: TeamChange) {
    with_world_mut(|world| match edit {
        TeamChange::Ally(a, b) => ally_in(world, (a, b)),
        TeamChange::Break(a, b) => break_alliance_in(world, (a, b)),
        TeamChange::Remove(p) => remove_player_in(world, p),
        TeamChange::Rebuild(n) => rebuild_in(world, n),
        TeamChange::Append(teams) => world.teams.extend(teams),
        TeamChange::Clear => clear_in(world),
    });
}

/// Clear the teams for a new game or world reset.
pub fn clear_in(world: &mut crate::World) {
    world.teams.clear();
}

/// Replace a team in the supplied world, allowing empty slots before it.
pub fn set_team_in(world: &mut crate::World, team: usize, players: &[u32]) {
    if team >= world.teams.len() {
        world.teams.resize(team + 1, Vec::new());
    }
    world.teams[team] = players.to_vec();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_store_answers_count_players_and_membership() {
        change(TeamChange::Clear);
        change(TeamChange::Append(vec![vec![1, 3], vec![2]]));
        assert_eq!(count(), 2);
        assert_eq!(standing(0, 0).unwrap().players, vec![1, 3]);
        assert!(standing(5, 0).is_none());
        with_teams_read(|w| assert!(contains_in(w, 0, 3) && !contains_in(w, 1, 3) && !contains_in(w, 9, 1)));
        assert_eq!(all(), vec![vec![1, 3], vec![2]]);
        change(TeamChange::Clear);
        assert_eq!(count(), 0);
    }

    #[test]
    fn standing_bounds_each_players_wonders_and_uses_unsigned_times() {
        let mut world = crate::World::new();
        set_team_in(&mut world, 0, &[3, 2]);
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.complex.mCloaked = u32::MAX;
        let (_, handle) = world.units_mut().insert(unit, false);
        let third = [handle, 0];
        let second = [0];
        let team = standing_in(&world, 0, 1, |slot| if slot == 3 { &third } else { &second }).unwrap();
        assert_eq!(team.players, [3, 2]);
        assert_eq!(team.wonders, [(u32::MAX, 3), (0, 2)]);
        assert!(standing_in(&world, 0, 0, |_| panic!("no wonder victory")).unwrap().wonders.is_empty());
    }

    #[test]
    fn setting_a_team_in_an_explicit_world_keeps_empty_slots() {
        let mut world = crate::World::default();
        set_team_in(&mut world, 2, &[3]);
        set_team_in(&mut world, 0, &[1, 2]);
        assert_eq!(all_in(&world), &[vec![1, 2], vec![], vec![3]]);
    }

    #[test]
    fn ordered_regrouping_uses_occupied_slots_and_skips_observers() {
        use crate::{ids::PlayerId, world::player::Player};

        let mut world = crate::World::default();
        for i in 1..=4 {
            let mut pl = Box::new(Player::new());
            pl.rts.mObserverMode = i == 4;
            for (j, e) in pl.saved.mEnemies.iter_mut().enumerate() {
                *e = u32::from((i == 3) != (j == 3));
            }
            world.set_player(PlayerId::from_index(i).unwrap(), pl);
        }
        rebuild_in(&mut world, 5);
        let expected = teams::rebuild(5, &|p| p == 4, &|a, b| (a == 3) != (b == 3));
        assert_eq!(world.teams, expected);
        assert_eq!(world.teams, [vec![3], vec![1, 2]]);
        let one = PlayerId::new(1).unwrap();
        world.player_mut(one).unwrap().saved.mEnemies[2] = 1;
        break_alliance_in(&mut world, (1, 2));
        assert_eq!(world.teams, [vec![3], vec![2], vec![1]]);
        world.player_mut(one).unwrap().saved.mEnemies[2] = 0;
        ally_in(&mut world, (1, 2));
        assert_eq!(world.teams, expected);
        remove_player_in(&mut world, 3);
        assert_eq!(world.teams, [vec![1, 2]]);
        let stances = Stances::from_world(&world);
        assert!(!stances.present(0) && !stances.present(17) && !stances.present(400));
    }
}

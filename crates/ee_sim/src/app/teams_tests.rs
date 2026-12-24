//! The teams' tests: the merges as the C++ made them.

use super::teams::*;
use crate::ids::PlayerId;

fn seat(number: u8) -> PlayerId {
    PlayerId::new(number).unwrap()
}

fn seats<const N: usize>(numbers: [u8; N]) -> Vec<PlayerId> {
    numbers.map(seat).to_vec()
}

fn stances(war: &'static [(u8, u8)]) -> impl Fn(PlayerId, PlayerId) -> bool {
    move |a, b| war.contains(&(a.raw(), b.raw()))
}

#[test]
fn a_rebuild_allies_the_players_at_peace() {
    // 1 and 2 at peace, 3 at war with 1 (one way), 4 observes
    let enemy = stances(&[(1, 3), (3, 2), (2, 3)]);
    let t = rebuild(5, &|i| i == seat(4), &enemy);
    assert_eq!(t, vec![seats([3]), seats([1, 2])]);
    let t = rebuild(4, &|_| false, &|_, _| true);
    assert_eq!(t, vec![seats([1]), seats([2]), seats([3])]);
}

#[test]
fn a_team_merges_the_teams_without_war_either_way() {
    let enemy = stances(&[(3, 1)]);
    let mut t: Teams = vec![seats([2]), seats([3]), seats([4])];
    add_team(&mut t, &seats([1, 1]), &|i| i != seat(4), &enemy);
    // 2 merges; 3 is at war with 1; 4 is no player (NULL): its team has no member to test and merges
    assert_eq!(t, vec![seats([3]), seats([1, 1, 2, 4])]);
}

#[test]
fn breaking_an_alliance_splits_its_teams() {
    let peace = |_: PlayerId, _: PlayerId| false;
    let mut t: Teams = vec![seats([1, 2, 3]), seats([4])];
    // at war now: the two halves are added again (and merge back where at peace)
    let enemy = stances(&[(1, 2), (2, 1)]);
    break_alliance(&mut t, seat(1), seat(2), &|_| true, &enemy);
    assert_eq!(t, vec![seats([2, 3, 4]), seats([1, 3])]);
    let mut t: Teams = vec![seats([1, 2]), seats([3])];
    remove_player(&mut t, seat(2), &|_| true, &peace);
    assert_eq!(t, vec![seats([1, 3])]);
    let mut t: Teams = vec![seats([5])];
    add_alliance(&mut t, seat(1), seat(2), &stances(&[(5, 1)]));
    assert_eq!(t, vec![seats([5]), seats([1, 2])]);
    assert_eq!(without(&seats([1, 2, 1]), seat(1)), seats([2, 1]));
}

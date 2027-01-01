//! Pure selection logic for the desktop and browser views. The live simulation
//! supplies the eligible units in player-list order. A view can change its
//! selection several times between simulation ticks, including while paused.

/// Each candidate carries its source index, saved unit ID and selection state.
/// Desktop selection sends pop the result from the back.
pub fn choose(units: &[(usize, u32, bool)], select_all: bool) -> Vec<(usize, u32)> {
    if units.is_empty() {
        return Vec::new();
    }
    if !select_all {
        let (mut lowest_selected, mut highest_selected, mut lowest_unselected) = (None, None, None);
        let id = |u: Option<(usize, u32)>| u.map(|(_, id)| id);
        for &(i, uid, selected) in units {
            if selected {
                if id(lowest_selected).is_none_or(|l| uid < l) {
                    lowest_selected = Some((i, uid));
                }
                if id(highest_selected).is_none_or(|l| uid > l) {
                    highest_selected = Some((i, uid));
                }
            } else if id(lowest_unselected).is_none_or(|l| uid < l) {
                lowest_unselected = Some((i, uid));
            }
        }
        let next = if let Some((_, highest)) = highest_selected {
            let mut next: Option<(usize, u32)> = None;
            for &(i, uid, selected) in units {
                if uid > highest && id(next).is_none_or(|n| uid < n) && !selected {
                    next = Some((i, uid));
                }
            }
            next.or(lowest_unselected).or(lowest_selected)
        } else {
            lowest_unselected
        };
        vec![next.expect("a candidate")]
    } else {
        units.iter().rev().map(|&(i, uid, _)| (i, uid)).collect()
    }
}

/// Keep the first aircraft when several are equally close to the view centre.
pub fn closest(units: impl Iterator<Item = (u32, f32, bool)>, replace: bool) -> Option<u32> {
    let mut closest: Option<(u32, f32)> = None;
    for (id, distance, selected) in units {
        if (replace || !selected) && closest.is_none_or(|(_, best)| distance < best) {
            closest = Some((id, distance));
        }
    }
    closest.map(|(id, _)| id)
}

/// A unit that [`Walk`] may choose.
#[derive(Clone, Copy, Debug)]
pub struct Stop {
    /// Its place in the list it came from.
    pub index: usize,
    pub id: u32,
    /// The squared distance from the view's centre.
    pub distance: f32,
    pub selected: bool,
}

/// Visits units one key press at a time, nearest to the view first. Each
/// choice moves the view, so the nearest one alone would go back and forth
/// between two neighbours. The walk remembers whom it has visited in this round.
#[derive(Clone, Debug, Default)]
pub struct Walk {
    visited: Vec<u32>,
}

impl Walk {
    /// The next unit. A new walk starts when the last unit it chose is no
    /// longer selected (`is_selected`): the player has moved on.
    pub fn next(&mut self, stops: &[Stop], is_selected: impl Fn(u32) -> bool) -> Option<Stop> {
        if !self.visited.last().is_some_and(|&id| is_selected(id)) {
            self.visited.clear();
        }
        let nearest = |may: &dyn Fn(&Stop) -> bool| {
            stops
                .iter()
                .filter(|stop| may(stop))
                .min_by(|a, b| a.distance.total_cmp(&b.distance).then(a.id.cmp(&b.id)))
                .copied()
        };
        let mut next = nearest(&|stop| !stop.selected && !self.visited.contains(&stop.id));
        if next.is_none() {
            // everyone has had a turn: the next round
            self.visited.clear();
            next = nearest(&|stop| !stop.selected).or_else(|| nearest(&|_| true));
        }
        self.visited.extend(next.map(|stop| stop.id));
        next
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Presses the key `count` times. The view follows each choice, as does
    /// the selection unless `add` keeps the earlier units in it.
    fn press(walk: &mut Walk, units: &[(u32, f32)], view: &mut f32, selected: &mut Vec<u32>, count: usize) -> Vec<u32> {
        let mut out = Vec::new();
        for _ in 0..count {
            let stop = |(index, &(id, x)): (usize, &(u32, f32))| {
                let distance = (x - *view) * (x - *view);
                Stop { index, id, distance, selected: selected.contains(&id) }
            };
            let stops = units.iter().enumerate().map(stop).collect::<Vec<_>>();
            let next = walk.next(&stops, |id| selected.contains(&id)).unwrap();
            assert_eq!(units[next.index].0, next.id);
            *view = units[next.index].1;
            *selected = vec![next.id];
            out.push(next.id);
        }
        out
    }

    #[test]
    fn a_walk_starts_nearby_and_reaches_everyone_each_round() {
        // two neighbours near the view, and two units far away
        let units = [(1, 90.), (2, 10.), (3, 12.), (4, 60.)];
        let (mut walk, mut view, mut selected) = (Walk::default(), 9., vec![]);
        assert_eq!(press(&mut walk, &units, &mut view, &mut selected, 4), [2, 3, 4, 1]);
        assert_eq!(press(&mut walk, &units, &mut view, &mut selected, 4), [4, 1, 3, 2]);
        // Another selection ends the walk, and the next one starts at the view.
        press(&mut walk, &units, &mut view, &mut selected, 1);
        (view, selected) = (11.5, vec![77]);
        assert_eq!(press(&mut walk, &units, &mut view, &mut selected, 2), [3, 2]);
    }

    #[test]
    fn a_walk_goes_on_after_its_last_unit_got_work() {
        let units = [(1, 0.), (2, 1.), (3, 9.)];
        let (mut walk, mut view, mut selected) = (Walk::default(), 0., vec![]);
        assert_eq!(press(&mut walk, &units, &mut view, &mut selected, 2), [1, 2]);
        // 2 is busy now, but still selected. 1 is nearer than 3 and had its turn.
        assert_eq!(press(&mut walk, &[units[0], units[2]], &mut view, &mut selected, 1), [3]);
    }

    #[test]
    fn a_walk_takes_a_selected_unit_only_when_no_other_is_left() {
        let stop = |id, distance, selected| Stop { index: 0, id, distance, selected };
        let mut walk = Walk::default();
        assert!(walk.next(&[], |_| false).is_none());
        let next =
            |walk: &mut Walk, stops: &[Stop]| walk.next(stops, |id| stops.iter().any(|s| s.selected && s.id == id));
        assert_eq!(next(&mut walk, &[stop(5, 1., true), stop(6, 2., false)]).unwrap().id, 6);
        assert_eq!(next(&mut walk, &[stop(5, 1., true), stop(6, 2., true)]).unwrap().id, 5);
        // equally far: the lowest id, whatever the order of the list
        assert_eq!(next(&mut Walk::default(), &[stop(9, 1., false), stop(8, 1., false)]).unwrap().id, 8);
    }
    #[test]
    fn cycle_uses_ids_for_one_and_player_order_for_all() {
        let mut units = [(0, 43, false), (1, 19, false), (2, 62, false)];
        assert_eq!(choose(&units, false), [(1, 19)]);
        units[1].2 = true;
        assert_eq!(choose(&units, false), [(0, 43)]);
        units[2].2 = true;
        assert_eq!(choose(&units, false), [(0, 43)]);
        units[0].2 = true;
        assert_eq!(choose(&units, false), [(1, 19)]);
        assert_eq!(choose(&units, true), [(2, 62), (1, 19), (0, 43)]);
        assert!(choose(&[], false).is_empty());
    }

    #[test]
    fn shift_aircraft_skips_the_selected_unit() {
        let units = [(10, 1.0, true), (12, 1.0, false), (8, 2.0, false)];
        assert_eq!(closest(units.into_iter(), true), Some(10));
        assert_eq!(closest(units.into_iter(), false), Some(12));
    }
}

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

#[cfg(test)]
mod tests {
    use super::*;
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

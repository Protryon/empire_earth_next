use super::*;

/// An id per handle: the handle times ten.
fn ids(unit: Option<UnitHandle>) -> u32 {
    UnitHandle::opt_raw(unit) as u32 * 10
}

fn units<const N: usize>(raw: [usize; N]) -> [Option<UnitHandle>; N] {
    raw.map(UnitHandle::from_raw)
}

#[test]
fn a_region_keeps_the_order_units_entered_and_erases_the_first_copy() {
    let mut t = EeCombatUnitRegions::new(4, 3);
    assert_eq!((t.size(), t.count()), (3, 16));
    t.add(1, 2, Some(UnitHandle::fixture(7)));
    t.add(1, 2, Some(UnitHandle::fixture(8)));
    t.add(1, 2, Some(UnitHandle::fixture(7)));
    t.add(1, 2, Some(UnitHandle::fixture(9)));
    assert_eq!(t.region(1, 2).unwrap(), &units([7, 8, 7, 9]));
    t.remove(1, 2, Some(UnitHandle::fixture(7)));
    assert_eq!(t.region(1, 2).unwrap(), &units([8, 7, 9]));
    // a unit not there, a region off the grid: nothing
    t.remove(1, 2, Some(UnitHandle::fixture(5)));
    t.add(4, 0, Some(UnitHandle::fixture(1)));
    t.remove(4, 0, Some(UnitHandle::fixture(1)));
    assert_eq!(t.region(1, 2).unwrap(), &units([8, 7, 9]));
    // the array is column-major, as the original's (x * side + y)
    assert_eq!(t.at(6).unwrap(), &units([8, 7, 9]));
    // off the grid: none (a negative coordinate is a large unsigned one)
    assert!(t.region(4, 0).is_none() && t.region(0, -1i32 as u32).is_none());
}

#[test]
fn the_values_walk_the_regions_backwards_from_the_last_unit_and_collect_sorts() {
    let mut t = EeCombatUnitRegions::new(3, 3);
    t.add(0, 0, Some(UnitHandle::fixture(5)));
    t.add(0, 0, Some(UnitHandle::fixture(3)));
    t.add(0, 1, Some(UnitHandle::fixture(9)));
    t.add(1, 0, Some(UnitHandle::fixture(3)));
    t.add(2, 2, Some(UnitHandle::fixture(1)));
    // tiles 0..5 by 0..5: regions (0,0), (0,1), (1,0), (1,1); from the last region and its last unit
    assert_eq!(t.values(TileRect::from([0, 0, 5, 5])), units([3, 9, 3, 5]));
    assert_eq!(t.collect(TileRect::from([0, 0, 5, 5])), units([3, 5, 9]));
    // the low edges clamped to 0, the high ones not (regions off the grid skipped)
    assert_eq!(t.values(TileRect::from([-7, -7, 100, 100])), units([1, 3, 9, 3, 5]));
    // C's truncating division: tile -1 is region 0
    assert_eq!(t.rect(TileRect::from([-1, -4, 2, 3])), (0, -1, 0, 1));
}

#[test]
fn the_collector_s_walk_goes_column_by_column_each_region_backwards() {
    let mut t = EeCombatUnitRegions::new(3, 3);
    t.add(0, 0, Some(UnitHandle::fixture(5)));
    t.add(0, 0, Some(UnitHandle::fixture(3)));
    t.add(0, 1, Some(UnitHandle::fixture(9)));
    t.add(1, 0, Some(UnitHandle::fixture(4)));
    t.add(2, 2, Some(UnitHandle::fixture(1)));
    // regions (0,0), (0,1), then (1,0), (1,1): x outer, y inner, each region from its last unit
    assert_eq!(t.walk(TileRect::from([0, 0, 5, 5])), units([3, 5, 9, 4]));
    // no clamping: region -1 is off the grid and skipped, as an unsigned coordinate
    assert_eq!(t.walk(TileRect::from([-4, -4, 8, 8])), units([3, 5, 9, 4, 1]));
}

#[test]
fn a_footprint_enters_or_leaves_every_region_under_it() {
    let mut t = EeCombatUnitRegions::new(4, 3);
    // tiles 2..5 by 2..5: regions 0..1 by 0..1
    t.footprint(TileSquare::new([2, 2], 4), Some(UnitHandle::fixture(7)), true);
    for (x, y) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
        assert_eq!(t.region(x, y).unwrap(), &units([7]));
    }
    assert!(t.region(2, 2).unwrap().is_empty());
    // a one-tile unit: one region
    t.footprint(TileSquare::new([4, 4], 1), Some(UnitHandle::fixture(8)), true);
    assert_eq!(t.region(1, 1).unwrap(), &units([7, 8]));
    t.footprint(TileSquare::new([2, 2], 4), Some(UnitHandle::fixture(7)), false);
    assert_eq!(t.region(1, 1).unwrap(), &units([8]));
    assert!(t.region(0, 0).unwrap().is_empty());
}

#[test]
fn the_saved_order_lists_the_regions_of_two_units_or_more() {
    let mut t = EeCombatUnitRegions::new(2, 3);
    t.add(0, 1, Some(UnitHandle::fixture(4)));
    t.add(0, 1, None);
    t.add(1, 0, Some(UnitHandle::fixture(6)));
    t.add(1, 1, Some(UnitHandle::fixture(2)));
    t.add(1, 1, Some(UnitHandle::fixture(3)));
    t.add(1, 1, Some(UnitHandle::fixture(1)));
    // two regions: index 1 (a unit without a complex unit: -1) and index 3
    assert_eq!(t.order(ids), [2, 1, 2, 40, u32::MAX, 3, 3, 20, 30, 10]);
    assert_eq!(EeCombatUnitRegions::new(2, 3).order(ids), [0]);
}

#[test]
fn a_restore_puts_the_saved_order_back_only_for_the_same_units() {
    let mut t = EeCombatUnitRegions::new(2, 3);
    for u in units([1, 2, 3, 2]) {
        t.add(1, 1, u);
    }
    assert!(t.restore(3, &[20, 30, 20, 10], ids));
    assert_eq!(t.region(1, 1).unwrap(), &units([2, 3, 2, 1]));
    // another unit, another count: left as it is
    assert!(!t.restore(3, &[20, 30, 20, 40], ids));
    assert!(!t.restore(3, &[20, 30, 10], ids));
    assert_eq!(t.region(1, 1).unwrap(), &units([2, 3, 2, 1]));
    // an empty region and no ids: put back (nothing to do)
    assert!(t.restore(0, &[], ids));
}

#[test]
fn region_queries_handle_missing_tables_and_off_grid_cells() {
    let world = crate::World::new();
    let mut r = EeCombatUnitRegions::new(2, 3);
    r.add(1, 0, Some(UnitHandle::fixture(11)));
    r.footprint(TileSquare::new([0, 0], 1), Some(UnitHandle::fixture(12)), true);
    assert_eq!(r.size(), 3);
    assert_eq!(r.region(1, 0).map(Vec::as_slice), Some(&units([11])[..]));
    assert_eq!(r.region(2, 0), None);
    assert_eq!((r.region(0, 0).map_or(-1, |v| v.len() as i32), r.region(0, 5).map_or(-1, |v| v.len() as i32)), (1, -1));
    assert_eq!(r.collect(TileRect::from([0, 0, 5, 5])), units([11, 12]));
    // no region of two units: the order is its count 0
    assert_eq!(regions_order_in(&world, Some(&r)), vec![0]);
    assert_eq!(regions_order_in(&world, None), vec![0]);
    // no table, a region off the table: -1 (the load stops)
    assert_eq!(regions_restore_in(&world, None, 0, &[]), -1);
    assert_eq!(regions_restore_in(&world, Some(&mut r), 4, &[]), -1);
    r.remove(1, 0, Some(UnitHandle::fixture(11)));
    assert_eq!(r.region(1, 0).map_or(-1, |v| v.len() as i32), 0);
}

#[test]
fn clipped_windows_keep_global_region_coordinates_and_duplicate_members() {
    let mut table = EeCombatUnitRegions::new(4, 3);
    let a = Some(UnitHandle::fixture(22));
    let b = Some(UnitHandle::fixture(97));
    table.add(0, 2, b);
    table.add(1, 2, a);
    table.add(1, 2, b);
    table.add(1, 2, a);
    table.add(2, 1, b);
    let tiles = TileRect { left: 3, top: 4, right: 10, bottom: 9 };
    let copy = table.search_window(tiles);
    assert_eq!(copy.count(), 9);
    assert_eq!(copy.region(0, 2), None);
    assert!(copy.region(1, 1).unwrap().is_empty());
    assert_eq!(copy.values(tiles), vec![b, a, b, a]);
    assert_eq!(copy.walk(tiles), vec![a, b, a, b]);
    assert_eq!(copy.under(tiles).collect::<Vec<_>>(), vec![a, b, a, b]);
    assert_eq!(copy.collect(tiles), vec![a, b]);
    assert_eq!(copy.walk(tiles), table.walk(tiles));
    for empty in [TileRect { left: 9, right: 4, ..tiles }, TileRect { top: 12, bottom: 14, ..tiles }] {
        assert_eq!(copy.search_window(empty).count(), 0);
        assert!(copy.values(empty).is_empty());
    }
}

#[test]
fn far_edges_only_visit_the_intersecting_cells() {
    let mut grid = EeCombatUnitRegions::new(3, 1);
    let unit = Some(UnitHandle::fixture(7));
    let square = TileSquare::new([1, 1], i32::MAX);
    grid.footprint(square, unit, true);
    let whole = TileRect { left: i32::MIN, top: i32::MIN, right: i32::MAX, bottom: i32::MAX };
    assert_eq!(grid.values(whole), vec![unit; 4]);
    let one = grid.search_window(TileRect { left: 2, top: 2, ..whole });
    assert_eq!(one.count(), 1);
    assert_eq!(one.walk(whole), vec![unit]);
    assert_eq!(one.under(whole).count(), 1);
    grid.footprint(square, unit, false);
    assert!(grid.values(whole).is_empty());
}

#[test]
fn signed_edges_and_zero_width_match_the_original_region_walk() {
    let mut grid = EeCombatUnitRegions::new(3, 3);
    let unit = Some(UnitHandle::fixture(7));
    for (start, side, expected) in [(-3, 1, 0), (-1, 1, 1), (0, 0, 1), (3, 0, 0), (4, 0, 1), (2, 2, 4), (7, 12, 1)] {
        let square = TileSquare::new([start, start], side);
        grid.footprint(square, unit, true);
        assert_eq!(grid.regions.iter().map(Vec::len).sum::<usize>(), expected, "{square:?}");
        grid.footprint(square, unit, false);
        assert!(grid.regions.iter().all(Vec::is_empty));
    }
}

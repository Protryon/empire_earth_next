use super::*;

/// The map sizes, transformations and bounds of the original's `Update` over random worlds: little-endian, the record
/// as it was given and as it came back.
const GOLDEN: &str = include_str!("../golden_mini_map.txt");

/// The words of a record: the map's width, height and size, the transformation's six entries, the units texture's
/// extent (the game has no such texture), the bounds (left, top, right, bottom).
fn words(record: &str) -> [u32; 14] {
    std::array::from_fn(|i| u32::from_str_radix(&record[i * 8..i * 8 + 8], 16).unwrap().swap_bytes())
}

#[test]
fn the_maps_bounds_are_the_originals() {
    let mut count = 0;
    for (n, line) in GOLDEN.lines().enumerate() {
        let record = line.strip_prefix("U|U ").and_then(|line| line.split_once('=')).unwrap().0;
        let (given, wanted) = record.split_once(' ').unwrap();
        let given = words(given);
        let [width, height, size] = std::array::from_fn(|i| given[i] as i32);
        let mut map_to_pixel = GeTransformation::default();
        for (i, (row, column)) in [(0, 0), (0, 1), (0, 3), (1, 0), (1, 1), (1, 3)].into_iter().enumerate() {
            map_to_pixel.m[row][column] = f32::from_bits(given[3 + i]);
        }
        let b = bounds(MapExtent { height, width, size }, &map_to_pixel);
        assert_eq!([b.left, b.top, b.right, b.bottom].map(f32::to_bits), words(wanted)[10..], "line {}", n + 1);
        count += 1;
    }
    assert_eq!(count, 179);
}

#[test]
fn iced_camera_outline_closes_in_order_for_game_and_editor_on_a_wide_window() {
    let corners = [[32.0, 0.0], [32.0, 64.0], [96.0, 0.0], [96.0, 64.0]];
    let expected = [[0.25, 0.0, 0.75, 0.0], [0.75, 0.0, 0.75, 0.5], [0.75, 0.5, 0.25, 0.5], [0.25, 0.5, 0.25, 0.0]];
    for (width, height) in [(256.0, 192.0), (192.0, 192.0), (0.0, 0.0)] {
        let edges = camera_outline(corners, 1600, 900, width, height);
        for (actual, target) in edges.into_iter().flatten().zip(expected.into_iter().flatten()) {
            assert!((actual - target).abs() < 1e-6, "{width}x{height} {edges:?}");
        }
    }
}

#[test]
fn signal_uses_the_map_projection_only_while_visible() {
    let mut map_to_pixel = GeTransformation::default();
    map_to_pixel.m[0] = [1.0, -1.0, 0.0, 64.0];
    map_to_pixel.m[1] = [0.5, 0.5, 0.0, 2.0];
    let signal = |on: bool, free| signal_point(&map_to_pixel, on.then_some([16.0, 4.0]), free);
    assert_eq!(signal(true, false), Some([76.0, 12.0]));
    assert_eq!(signal(false, false), None);
    assert_eq!(signal(true, true), None);
}

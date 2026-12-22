//! The working map takes the World's changes and publishes finished snapshots.

use super::*;
use ee_sim::app::minimap::EeAppMiniMapItem;
use ee_sim::World;

/// A placed map of 64 x 64 tiles, drawn once.
fn placed() -> (Published, World, WorkingMap) {
    let (published, mut world, mut map) = (Published::default(), World::new(), WorkingMap::default());
    world.minimap.install();
    world.minimap.push(Change::Extent { height: 64, width: 64, size: 128 });
    map.draw(&published, &mut world);
    (published, world, map)
}

fn unit() -> EeAppMiniMapItem {
    EeAppMiniMapItem { player: 1, color: 0xabc, tile_size: 1, shown: true, unit: true, ..Default::default() }
}

#[test]
fn a_snapshot_never_changes_and_a_new_one_follows_only_a_visible_change() {
    let (published, mut world, mut map) = placed();
    let first = published.latest().unwrap();
    let show = Change::Unit { item: unit(), from: [ee_sim::app::minimap::OFF_MAP; 2], to: [64, 64] };
    world.minimap.push(show);
    map.draw(&published, &mut world);
    let second = published.latest().unwrap();
    assert!(second.revision > first.revision);
    assert!(first.pixels.cells.iter().all(|&pixel| pixel == 0xf000));
    assert_eq!(second.pixels.cells.iter().filter(|&&pixel| pixel == 0xabc).count(), 1);
    // A battle does not show, and nothing at all happened after it.
    world.minimap.push(Change::Battle([64.0, 64.0]));
    map.draw(&published, &mut world);
    map.draw(&published, &mut world);
    assert!(Arc::ptr_eq(&second, &published.latest().unwrap()));
    // A flare does, without a copy of the pixels.
    world.minimap.push(Change::Flare(Some([3.0, 4.0])));
    map.draw(&published, &mut world);
    let third = published.latest().unwrap();
    assert_eq!((second.flare, third.flare), (None, Some([3.0, 4.0])));
    assert!(Arc::ptr_eq(&second.pixels.cells, &third.pixels.cells));
}

#[test]
fn a_closed_worlds_map_is_gone_at_once_and_the_next_one_starts_empty() {
    let (published, mut world, mut map) = placed();
    world.minimap.push(Change::Unit { item: unit(), from: [ee_sim::app::minimap::OFF_MAP; 2], to: [64, 64] });
    world.minimap.push(Change::Flare(Some([1.0, 1.0])));
    map.draw(&published, &mut world);
    world.minimap.push(Change::Sight { tile: [64, 64], on: true });
    remove(&published, &mut world);
    assert!(published.latest().is_none() && !installed(&world));
    map.draw(&published, &mut world);
    assert!(published.latest().is_none(), "a late change must not bring the old map back");
    world.minimap.install();
    world.minimap.push(Change::Battle([1.0, 1.0]));
    map.draw(&published, &mut world);
    assert!(published.latest().is_none(), "no map to show before its extent is known");
    world.minimap.push(Change::Extent { height: 64, width: 64, size: 128 });
    map.draw(&published, &mut world);
    let next = published.latest().unwrap();
    assert!(next.pixels.cells.iter().all(|&pixel| pixel == 0xf000));
    assert_eq!(next.flare, None);
}

#[test]
fn a_change_is_noted_until_the_map_has_taken_it() {
    let (published, mut world, mut map) = placed();
    published.note(&world);
    assert!(!published.pending());
    world.minimap.redraw();
    published.note(&world);
    assert!(published.pending());
    map.draw(&published, &mut world);
    assert!(!published.pending());
}

/// A map whose cells are half its tiles.
fn halved() -> WorkingMap {
    let mut map = WorkingMap::default();
    map.layers.map_to_cell.m[0][0] = 0.5;
    map.layers.map_to_cell.m[1][1] = 0.5;
    map
}

#[test]
fn a_battle_flags_the_cell_under_the_point() {
    let mut map = halved();
    map.battle(Ge2DPoint { x: 6.0, y: 9.0 });
    // (6.5 / 2, 9.5 / 2) -> (3, 4)
    assert_eq!(map.battles[4 * FLAGS_SIDE + 3], 8);
    assert_eq!(map.battles.iter().filter(|&&flag| flag != 0).count(), 1);
}

#[test]
fn battles_off_the_map_do_not_alias_live_cells() {
    let mut map = halved();
    for (x, y) in [(128.0, 0.0), (0.0, 128.0), (-2.0, 0.0), (1.0, -2.0), (512.0, 0.0), (f32::NAN, 1.0)] {
        map.battle(Ge2DPoint { x, y });
    }
    assert!(map.battles.is_empty());
    map.battle(Ge2DPoint { x: 127.0, y: 127.0 });
    assert_eq!(map.battles.iter().position(|&flag| flag == 8), Some(FLAGS_SIDE * FLAGS_SIDE - 1));
}

#[test]
fn the_layout_outlives_the_installed_map() {
    let (published, mut world, _) = placed();
    assert_eq!(published.layout().pixel_to_map.m, GeTransformation::IDENTITY.m);
    assert_eq!(published.layout().bounds, GeRectangle::default());
    let mut inverse = GeTransformation::IDENTITY;
    inverse.m[0][3] = 7.0;
    let bounds = GeRectangle { left: 1.0, top: 2.0, right: 3.0, bottom: 4.0 };
    published.set_layout(Layout { pixel_to_map: inverse, bounds });
    remove(&published, &mut world);
    assert!(published.latest().is_none());
    assert_eq!(published.layout().pixel_to_map.m, inverse.m);
    assert_eq!(published.layout().bounds, bounds);
}

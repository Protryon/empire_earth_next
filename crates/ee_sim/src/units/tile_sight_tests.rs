use super::*;
use crate::ids::PlayerId;
use crate::units::player_lists::{EeUnitsPlayerLists, PlayerList};
use crate::world::{Map, Player};

const SIZE: usize = 16;

fn fixture() -> (World, [PlayerHandle; 5]) {
    let mut w = World::new();
    let mut map = Box::new(Map::new(1.0));
    map.rts.mSize = 16;
    map.set_player_count(5);
    map.reserve_tiles(SIZE * SIZE);
    map.reset_grid(SIZE * SIZE);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let (index, _) = map.take_next_tile(0.).unwrap();
            map.set_grid_slot(x, y, Some(index));
        }
    }
    w.install_map(map);
    let players = std::array::from_fn(|id| {
        let mut p = Box::new(Player::new());
        p.rts.mPlayerID = id as _;
        p.saved.mSharedLOS = false;
        p.saved.mEnemies.fill(1);
        p.lists = Some(Box::<EeUnitsPlayerLists>::default());
        let handle = w.name_player(&mut p);
        w.set_player(PlayerId::from_index(id).unwrap(), p);
        handle
    });
    (w, players)
}

fn apply(w: &mut World, mut change: Change) -> Vec<PlayerHandle> {
    let mut out = Vec::new();
    while let Some((_, player)) = change.advance(w, None) {
        out.extend(player);
    }
    out
}

fn sweep(w: &mut World, player: PlayerHandle, sweep: Sweep) -> Vec<[i32; 2]> {
    sweep.tiles().filter(|&at| !apply(w, Change::player(sweep.on, true, Some(player), None, at)).is_empty()).collect()
}
#[test]
fn the_rings_are_the_ceiling_distances() {
    let r = sight_rings();
    assert_eq!(r[0], vec![(0.0, 0.0)]);
    assert_eq!(r[1], vec![(-1.0, 0.0), (0.0, -1.0), (0.0, 1.0), (1.0, 0.0)]);
    // ring 2: distance in (1, 2]: the diagonals and the axis points at 2
    assert_eq!(r[2].len(), 8);
    for (radius, offsets) in r.iter().enumerate() {
        let mut expected = Vec::new();
        for x in -32i32..=32 {
            for y in -32i32..=32 {
                let distance = f64::from(x * x + y * y).sqrt() as f32;
                if distance.ceil() as usize == radius {
                    expected.push((x as f32, y as f32));
                }
            }
        }
        assert_eq!(*offsets, expected, "radius {radius}");
    }
    let total: usize = r.iter().map(|ring| ring.len()).sum();
    let within = (-32i32..=32).flat_map(|x| (-32i32..=32).map(move |y| (x, y))).filter(|&(x, y)| x * x + y * y <= 1024);
    assert_eq!(total, within.count());
}

#[test]
fn a_tile_counts_each_player_in_its_half() {
    let (mut w, p) = fixture();
    let tile = tile_at(&w, None, [2, 3]);
    let word = |world: &World| world.map().unwrap().tile(2, 3).unwrap().visibility_word(1).unwrap();
    apply(&mut w, Change::count_only(true, tile, Some(p[3])));
    assert_eq!(word(&w), 2 << 16);
    apply(&mut w, Change::count_only(true, tile, Some(p[3])));
    apply(&mut w, Change::count_only(true, tile, Some(p[2])));
    assert_eq!(word(&w), (3 << 16) | 2);
    for _ in 0..3 {
        apply(&mut w, Change::count_only(false, tile, Some(p[3])));
    }
    assert_eq!(word(&w), (1 << 16) | 2);
    set_visibility(w.map_mut().unwrap().tile_mut(2, 3).unwrap(), 2, 0);
    assert_eq!(word(&w), 1 << 16);
    // The low byte controls first sight, even after a carry into the high byte.
    set_visibility(w.map_mut().unwrap().tile_mut(2, 3).unwrap(), 2, 255);
    apply(&mut w, Change::count_only(true, tile, Some(p[2])));
    assert_eq!(word(&w), (1 << 16) | 256);
    apply(&mut w, Change::count_only(true, tile, Some(p[2])));
    assert_eq!(word(&w), (1 << 16) | 2);
    assert_eq!(w.player_by_handle(p[3]).unwrap().stats_store.last(0x18), 0);
}

#[test]
fn shared_sight_reaches_the_allies_that_share_it_in_reverse_order() {
    let (mut w, p) = fixture();
    let tile = tile_at(&w, None, [4, 4]);
    w.player_by_handle_mut(p[1]).unwrap().lists.as_deref_mut().unwrap()[PlayerList::Allies]
        .extend(p[2..].iter().map(|p| p.raw_u64()));
    for i in [1, 2, 4] {
        w.player_by_handle_mut(p[i]).unwrap().saved.mSharedLOS = true;
    }
    let change = |on, shared| Change::player(on, shared, Some(p[1]), Some(tile), [4, 4]);
    assert_eq!(apply(&mut w, change(true, true)), [p[1], p[4], p[2]]);
    assert_eq!(w.map().unwrap().tile(4, 4).unwrap().visibility_words(), &[2 << 16, 2, 2]);
    assert_eq!(apply(&mut w, change(true, true)), [p[1], p[4], p[2]]);
    assert_eq!(apply(&mut w, change(false, false)), [p[1]]);
    assert_eq!(w.player_by_handle(p[1]).unwrap().stats_store.last(0x18), 1);
    assert_eq!(w.player_by_handle(p[2]).unwrap().stats_store.last(0x18), 0);
    assert!(apply(&mut w, Change::player(true, true, Some(p[1]), Some(None), [0, 0])).is_empty());
}

#[test]
fn ally_walk_samples_count_after_owner_and_rereads_handles_after_each_callback() {
    let (mut w, p) = fixture();
    let tile = tile_at(&w, None, [1, 1]);
    for &player in &p[1..] {
        w.player_by_handle_mut(player).unwrap().saved.mSharedLOS = true;
    }
    let mut change = Change::player(true, true, Some(p[1]), Some(tile), [1, 1]);
    assert_eq!(change.advance(&mut w, None), Some((tile.unwrap(), Some(p[1]))));
    assert_eq!(w.map().unwrap().tile(1, 1).unwrap().visibility(2), 0);
    w.player_by_handle_mut(p[1]).unwrap().lists.as_deref_mut().unwrap()[PlayerList::Allies]
        .extend(p[2..4].iter().map(|p| p.raw_u64()));
    assert_eq!(change.advance(&mut w, None), Some((tile.unwrap(), Some(p[3]))));
    let allies = &mut w.player_by_handle_mut(p[1]).unwrap().lists.as_deref_mut().unwrap()[PlayerList::Allies];
    allies[0] = p[4].raw_u64();
    allies.push(p[2].raw_u64());
    assert_eq!(apply(&mut w, change), [p[4]]);
    assert_eq!(w.map().unwrap().tile(1, 1).unwrap().visibility(2), 0);
}

#[test]
fn a_circle_shows_its_tiles_to_the_current_player_only() {
    let (mut w, p) = fixture();
    w.map_mut().unwrap().set_grid_slot(5, 6, None);
    assert!(shows(&w, Some(p[1]), Some(p[1])));
    let tiles = sweep(&mut w, p[1], Sweep::circle(true, [5.5, 5.5], 1.2));
    assert_eq!(tiles, [[5, 5], [4, 5], [5, 4], [6, 5]]);
    assert!(!shows(&w, Some(p[1]), Some(p[2])));
    for (a, b) in [(1, 2), (2, 1)] {
        let saved = &mut w.player_by_handle_mut(p[a]).unwrap().saved;
        saved.mEnemies[b] = 0;
        saved.mSharedLOS = true;
    }
    assert!(shows(&w, Some(p[1]), Some(p[2])));
}

#[test]
fn a_one_tile_step_touches_only_the_outer_rings() {
    let (mut w, p) = fixture();
    sweep(&mut w, p[1], Sweep::circle(true, [5.5, 5.5], 2.0));
    for pass in Sweep::movement([5.5, 5.5], [6.5, 5.5], 2.0) {
        sweep(&mut w, p[1], pass);
    }
    let (mut direct, q) = fixture();
    sweep(&mut direct, q[1], Sweep::circle(true, [6.5, 5.5], 2.0));
    for y in 0..16 {
        for x in 0..16 {
            let va = w.map().unwrap().tile(x, y).unwrap().visibility(1);
            let vb = direct.map().unwrap().tile(x, y).unwrap().visibility(1);
            assert!(va == vb || (va == 1 && vb == 0), "{va} {vb}");
        }
    }
    for pass in Sweep::movement([6.5, 5.5], [12.5, 12.5], 2.0) {
        sweep(&mut w, p[1], pass);
    }
    assert_eq!(w.map().unwrap().tile(12, 12).unwrap().visibility(1), 2);
    assert_eq!(w.map().unwrap().tile(6, 5).unwrap().visibility(1), 1);
}

#[test]
fn fog_explore_and_the_save_pass() {
    let (mut w, p) = fixture();
    apply(&mut w, Change::player(true, false, Some(p[1]), None, [1, 1]));
    MapPass::Fog(Some(p[1])).run(&mut w, None);
    assert_eq!(w.map().unwrap().tile(1, 1).unwrap().visibility(1), 1);
    MapPass::Explore(Some(p[2])).run(&mut w, None);
    MapPass::Explore(Some(p[0])).run(&mut w, None);
    for y in 0..16 {
        for x in 0..16 {
            assert_eq!(w.map().unwrap().tile(x, y).unwrap().visibility(2), 1);
        }
    }
    MapPass::PrepareSave.run(&mut w, None);
    for y in 0..16 {
        for x in 0..16 {
            assert_eq!(w.map().unwrap().tile(x, y).unwrap().visibility_words(), &[1, 0, 0]);
        }
    }
}

#[test]
fn staged_owner_visibility_keeps_exploration_distinct_from_raw_tile_counts() {
    use crate::units::player::PlayerQuery;
    let mut w = crate::World::new();
    let mut map = Box::new(crate::world::Map::new(1.));
    map.rts.mSize = 1;
    map.rts.mU19561C = 2;
    w.name_map(&mut map);
    map.reserve_tiles(1);
    map.reset_grid(1);
    let (index, _) = map.take_next_tile(0.).unwrap();
    map.set_grid_slot(0, 0, Some(index));
    let tile = map.tile_mut(0, 0).unwrap();
    tile.resize_visibility(1);
    tile.set_visibility_word(0, (1 << 16) | 2);
    let query = VisibleTile(TileHandle::from_u64(tile.as_handle()));
    w.install_map(map);
    let id = crate::ids::PlayerId::new(1).unwrap();
    let mut player = Box::new(crate::world::Player::new());
    player.rts.mPlayerID = 1;
    let player = w.register_unplaced_player(player);
    w.stage_player(id, player.raw());
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.rts.mPlayer = Some(id);
    let (_, unit) = w.units_mut().insert(unit, true);
    assert!(query.for_owner(&w, unit));
    assert!(!query.for_owner(&w, None::<crate::ids::UnitHandle>));
    assert!(query.read(&w, Some(player)));
    assert!(!sees_tile_in(&w, Some(player), [0, 0], true));
    assert!(sees_tile_in(&w, None, [0, 0], false));
    assert!(!sees_tile_in(&w, None, [0, 0], true));
    w.player_by_handle_mut(player).unwrap().rts.mSeesAll = true;
    assert!(sees_tile_in(&w, Some(player), [0, 0], true));
    assert!(!sees_tile_in(&w, Some(player), [0, 0], false));
    assert!(!sees_tile_in(&w, Some(player), [-1, 0], true));
    assert!(!VisibleTile(None).read(&w, Some(player)));
    // the save pass clears the staged player's explored mark
    MapPass::PrepareSave.run(&mut w, None);
    assert_eq!(w.map().unwrap().tile(0, 0).unwrap().visibility_words(), &[2]);
}

#[test]
fn a_published_map_cannot_write_visibility_to_a_different_active_grid() {
    use crate::world::view_tests::FakeWorld;
    let (mut w, p) = fixture();
    let mut header = FakeWorld::default();
    let published = w.map().unwrap().as_handle();
    header.rts.mMap = published as usize;
    let header = Some(header.publish_in(&mut w));
    let tile_in = |w: &crate::World| tile_at(w, header.map(|header| header.of(w)), [1, 1]);
    let tile = tile_in(&w);
    let mut other = Box::new(Map::new(1.0));
    other.rts.mSize = 2;
    other.set_player_count(2);
    other.reserve_tiles(1);
    other.reset_grid(4);
    let (index, _) = other.take_next_tile(0.0).unwrap();
    other.set_grid_slot(1, 1, Some(index));
    let active = w.install_map(other);
    assert_eq!(tile_in(&w), tile);
    assert_ne!(tile_at(&w, None, [1, 1]), tile);
    MapPass::Explore(Some(p[1])).run(&mut w, header);
    apply(&mut w, Change::count_only(true, tile, Some(p[1])));
    for handle in [active, published] {
        assert_eq!(w.map_by_handle(handle).unwrap().tile(1, 1).unwrap().visibility(1), 0);
    }
    w.remove_map(active);
    MapPass::Explore(Some(p[1])).run(&mut w, header);
    assert_eq!(w.map().unwrap().tile(1, 1).unwrap().visibility(1), 1);
}

#[test]
fn a_sweep_keeps_its_initial_viewer_until_the_next_pass() {
    use crate::world::view_tests::FakeWorld;
    let (mut world, players) = fixture();
    let mut header = FakeWorld::default();
    header.fields.mCurrentPlayer = 1;
    header.rts.mNumPlayers = 3;
    header.rts.mPlayers[1] = players[1].raw();
    let header = Some(header.publish_in(&mut world));
    let mut sweep = SweepView::new(Some(players[2]));
    assert!(!sweep.visible(&world, header));
    for (a, b) in [(1, 2), (2, 1)] {
        let saved = &mut world.player_by_handle_mut(players[a]).unwrap().saved;
        saved.mEnemies[b] = 0;
        saved.mSharedLOS = true;
    }
    assert!(!sweep.visible(&world, header));
    assert!(SweepView::new(Some(players[2])).visible(&world, header));
}

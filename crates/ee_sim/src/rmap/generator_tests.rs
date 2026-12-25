use super::*;
use crate::rmap::map::{Grid, URandomState};
use ee_base::random::URandom;

fn seat(number: u8) -> PlayerId {
    PlayerId::new(number).unwrap()
}

fn start_of(number: u8) -> LandOwner {
    LandOwner::Player(seat(number))
}

fn test_map(size: u32) -> Map {
    let n = size + 1;
    let mut map = Map::default();
    map.s.grid_size = size;
    map.s.maximum_x = size;
    map.s.maximum_y = size;
    map.s.max_loop_count = 200;
    map.s.max_iterations_clump_growth = 100;
    map.s.convergent_sample_size = 2.0;
    map.s.convergent_threshold = 0.1;
    map.s.tile_count = n * n;
    map.valid_tiles = Grid::new(n, 1);
    map.claimed_tiles = Grid::new(n, 0);
    map.flat_tiles = Grid::new(n, 0);
    map.tiles = Grid::new(n, 0);
    map.heights = Grid::new(n, 0.5);
    map.random = URandomState(URandom::new(11));
    map.random_integers = URandomState(URandom::new(13));
    let radius = size as f32 * 0.25;
    map.s.ring =
        Ring { center: Point::new(size as f32 * 0.5, size as f32 * 0.5), min_radius: radius, max_radius: radius };
    map
}

fn two_players(map: &mut Map) {
    map.teams = vec![
        Team { players: vec![seat(1)], positions: vec![Point::default()] },
        Team { players: vec![seat(2)], positions: vec![Point::default()] },
    ];
}

#[test]
fn wrap_angle_brings_angles_into_range() {
    assert_eq!(wrap_angle(0.5), 0.5);
    assert!((wrap_angle(7.0) - (7.0 - 6.2831855)).abs() < 1e-5);
    assert!((wrap_angle(-7.0) + (7.0 - 6.2831855)).abs() < 1e-5);
}

#[test]
fn player_positions_add_owners_and_assign_teams() {
    let mut map = test_map(32);
    two_players(&mut map);
    generate_player_positions(&mut map);
    assert_eq!(map.s.num_team_players, 2);
    assert_eq!(map.lands.len(), 2);
    assert_eq!(map.lands[0].owner, start_of(1));
    assert_eq!(map.lands[1].owner, start_of(2));
    assert!(map.lands.iter().all(|p| p.is_placed && !p.is_neutral()));
    assert_eq!(map.lands[0].team, LandTeam::Of(0));
    assert_eq!(map.lands[1].team, LandTeam::Of(1));
}

#[test]
fn neutrals_get_their_kinds_and_indices() {
    let mut map = test_map(32);
    map.s.num_outer_neutrals = 1;
    map.s.num_inner_neutrals = 1;
    map.s.num_moons = 1;
    map.s.neutral_ring = map.s.ring;
    map.s.moon_ring = map.s.ring;
    generate_neutral_positions(&mut map);
    assert_eq!(map.lands.len(), 3);
    assert_eq!(map.lands[0].team, LandTeam::OuterNeutral);
    assert_eq!((map.lands[1].team, map.lands[1].owner), (LandTeam::InnerNeutral, LandOwner::Neutral(1)));
    assert_eq!((map.lands[2].team, map.lands[2].owner), (LandTeam::Moon, LandOwner::Neutral(2)));
    assert!(map.lands[2].is_moon && map.lands[2].is_outer);
}

#[test]
fn land_water_records_tiles_and_radius() {
    let mut map = test_map(32);
    two_players(&mut map);
    generate_player_positions(&mut map);
    map.s.percent_land = 0.2;
    map.s.player_land_clumps = 2;
    map.s.player_land_chaos = 0.5;
    map.s.num_inner_neutrals = 1;
    map.s.num_outer_neutrals = 1;
    create_land_water_map(&mut map);
    for player in &map.lands {
        assert_eq!(player.tile_count as usize, player.tiles.len());
        assert!(player.tile_count > 0);
        assert!(player.radius > 0.0);
        assert!(!player.clump_centers.is_empty());
    }
    assert_eq!(map.clump_circles.len(), 2);
}

#[test]
fn shallows_are_skipped_unless_asked_for() {
    let mut map = test_map(16);
    map.lands.push(Land { tiles: vec![Point::new(1.0, 1.0)], ..Land::default() });
    map.lands.push(Land { tiles: vec![Point::new(12.0, 12.0)], ..Land::default() });
    map.s.shallows_elevation = 0.9;
    map.s.shallows_width = 2;
    let before = map.heights.clone();
    generate_shallows(&mut map);
    assert_eq!(map.heights, before);
    map.s.generate_shallows = 1;
    map.s.max_shallow_connections_per_player = 1;
    generate_shallows(&mut map);
    assert_eq!(map.heights.get(6, 6), 0.9);
}

#[test]
fn connect_next_links_the_nearest_and_extra_short_links() {
    let mut remaining = vec![Point::new(0.0, 0.0), Point::new(1.0, 0.0)];
    let mut connected = vec![Point::new(10.0, 0.0), Point::new(3.0, 0.0)];
    let mut segments = Vec::new();
    connect_next(&mut remaining, &mut connected, &mut segments, 2);
    assert_eq!(segments.len(), 2);
    assert_eq!(segments[0].end, Point::new(3.0, 0.0));
    assert_eq!(segments[1].end, Point::new(1.0, 0.0)); // the shortest other link
    assert_eq!(connected.len(), 3);
    assert_eq!(remaining.len(), 1);
}

#[test]
fn trees_without_tree_types_do_nothing() {
    let mut map = test_map(16);
    map.lands.push(Land { clump_centers: vec![Point::new(8.0, 8.0)], ..Land::default() });
    create_trees(&mut map);
    assert!(map.objects.is_empty());
}

#[test]
fn spread_teams_keeps_members_within_the_maximum_angle() {
    let ring = Ring { center: Point::new(0.0, 0.0), min_radius: 10.0, max_radius: 10.0 };
    let mut teams =
        vec![Team { players: vec![seat(1), seat(2)], positions: vec![Point::new(10.0, 0.0), Point::new(-10.0, 0.0)] }];
    spread_teams(&mut teams, &ring, 0.5);
    let a = teams[0].positions[0];
    let b = teams[0].positions[1];
    // the chord of 0.5 radians on a ring of radius 10: 2 r sin(0.25)
    assert!((a.distance_to(b) - 2.0 * 10.0 * 0.247_404).abs() < 0.1, "{a:?} {b:?}");
}

#[test]
fn aoi_land_makes_two_continents_with_dry_starts() {
    let mut map = test_map(64);
    map.aoi = true;
    map.lands = vec![
        Land { position: Point::new(14.0, 32.0), owner: start_of(1), ..Land::default() },
        Land { position: Point::new(50.0, 30.0), owner: start_of(2), ..Land::default() },
    ];
    aoi_land(&mut map);
    for (i, player) in map.lands.iter().enumerate() {
        let (x, y) = (player.position.x as u32, player.position.y as u32);
        assert_ne!(map.tiles.get(x, y) & 0x7fff, 0, "player {} starts in the sea", i + 1);
        assert_eq!(player.tile_count as usize, player.tiles.len());
        assert!(player.tile_count > 100, "player {} has {} tiles", i + 1, player.tile_count);
        assert!(!player.clump_centers.is_empty());
        assert!(player.tiles.iter().all(|t| map.tiles.get(t.x as u32, t.y as u32) & 0x7fff != 0));
    }
    // the channel between them is water
    assert_eq!(map.tiles.get(32, 32) & 0x7fff, 0);
}

#[test]
fn aoi_highlands_raise_land_but_not_the_start_disc() {
    let mut map = test_map(64);
    map.aoi = true;
    map.aoi_opts = [1, 0, 1, 1, 0];
    map.s.land_elevation_threshold = 0.5;
    map.lands = vec![Land { position: Point::new(32.0, 32.0), owner: start_of(1), ..Land::default() }];
    aoi_land(&mut map);
    let before = map.heights.clone();
    aoi_highlands(&mut map);
    let raised = (0..64).any(|x| (0..64).any(|y| map.heights.get(x, y) > before.get(x, y) + 1e-6));
    assert!(raised, "a continent got no high ground");
    // the start's flat disc is untouched
    assert_eq!(map.heights.get(32, 32), before.get(32, 32));
    assert_eq!(map.flat_tiles.get(32, 32), 1);
}

#[test]
fn aoi_layouts_produce_distinct_land_counts() {
    let run = |layout: i32| {
        let mut map = test_map(64);
        map.aoi = true;
        map.aoi_opts = [layout, 0, 1, 1, 0];
        map.lands = vec![
            Land { position: Point::new(16.0, 20.0), owner: start_of(1), ..Land::default() },
            Land { position: Point::new(48.0, 44.0), owner: start_of(2), ..Land::default() },
        ];
        aoi_land(&mut map);
        (0..64).flat_map(|x| (0..64).map(move |y| (x, y))).filter(|&(x, y)| map.tiles.get(x, y) & 0x7fff != 0).count()
    };
    let counts: Vec<usize> = (0..5).map(run).collect();
    // every layout makes some land
    assert!(counts.iter().all(|&c| c > 100), "a layout made almost no land: {counts:?}");
    // the archipelago (islands) is the least land of the set
    assert_eq!(counts[3], *counts.iter().min().unwrap(), "archipelago is not the least land: {counts:?}");
    // the one continent and donut are the most
    assert!(counts[1] > counts[3] && counts[4] > counts[3], "layout land counts: {counts:?}");
}

#[test]
fn aoi_more_rivers_carve_more_water() {
    let run = |rivers: i32| {
        let mut map = test_map(64);
        map.aoi = true;
        map.aoi_opts = [0, 0, 1, 1, rivers];
        map.s.min_int_elevation = -10;
        map.s.max_int_elevation = 10;
        map.s.land_elevation_threshold = 0.5;
        map.lands = vec![
            Land { position: Point::new(14.0, 32.0), owner: start_of(1), ..Land::default() },
            Land { position: Point::new(50.0, 32.0), owner: start_of(2), ..Land::default() },
        ];
        aoi_land(&mut map);
        aoi_rivers(&mut map);
        let sea = -(map.s.min_int_elevation as f32 / 20.0);
        (0..64).flat_map(|x| (0..64).map(move |y| (x, y))).filter(|&(x, y)| map.heights.get(x, y) < sea).count()
    };
    let one = run(1);
    let two = run(2);
    assert!(one > 0, "rivers=1 carved nothing");
    assert!(two > one, "rivers=2 ({two}) did not carve more than rivers=1 ({one})");
}

#[test]
fn aoi_one_continent_has_no_central_channel() {
    let mut map = test_map(64);
    map.aoi = true;
    map.aoi_opts = [1, 0, 1, 1, 0];
    map.lands = vec![
        Land { position: Point::new(20.0, 32.0), owner: start_of(1), ..Land::default() },
        Land { position: Point::new(44.0, 32.0), owner: start_of(2), ..Land::default() },
    ];
    aoi_land(&mut map);
    // one continent: the middle column is mostly dry (no north-south channel)
    let dry = (4..60).filter(|&y| map.tiles.get(32, y) & 0x7fff != 0).count();
    assert!(dry > 40, "one-continent map has a channel: only {dry} dry of 56");
}

#[test]
fn aoi_two_continents_are_split_by_a_channel() {
    let mut map = test_map(64);
    map.aoi = true;
    map.aoi_opts = [0, 0, 1, 1, 0];
    map.lands = vec![
        Land { position: Point::new(14.0, 32.0), owner: start_of(1), ..Land::default() },
        Land { position: Point::new(50.0, 32.0), owner: start_of(2), ..Land::default() },
    ];
    aoi_land(&mut map);
    // the middle column is mostly water (the channel)
    let water = (4..60).filter(|&y| map.tiles.get(32, y) & 0x7fff == 0).count();
    assert!(water > 30, "two-continent map has no channel: only {water} water of 56");
}

#[test]
fn aoi_rotation_keeps_starts_dry() {
    for rot in 0..4 {
        let mut map = test_map(64);
        map.aoi = true;
        map.aoi_opts = [0, rot, 1, 1, 0];
        map.lands = vec![
            Land { position: Point::new(14.0, 32.0), owner: start_of(1), ..Land::default() },
            Land { position: Point::new(50.0, 32.0), owner: start_of(2), ..Land::default() },
        ];
        aoi_land(&mut map);
        for p in &map.lands {
            let (x, y) = (p.position.x as u32, p.position.y as u32);
            assert_ne!(map.tiles.get(x, y) & 0x7fff, 0, "rot {rot}: start in sea");
        }
    }
}

#[test]
fn aoi_rotation_changes_the_land_mask() {
    let base = |rot: i32| {
        let mut map = test_map(64);
        map.aoi = true;
        map.aoi_opts = [0, rot, 1, 1, 0];
        map.lands = vec![
            Land { position: Point::new(14.0, 32.0), owner: start_of(1), ..Land::default() },
            Land { position: Point::new(50.0, 32.0), owner: start_of(2), ..Land::default() },
        ];
        aoi_land(&mut map);
        map
    };
    let m0 = base(0);
    let m1 = base(1);
    // rotation must change at least one tile's land/water status
    let mut diff = 0;
    for x in 0..64 {
        for y in 0..64 {
            let a = m0.tiles.get(x, y) & 0x7fff != 0;
            let b = m1.tiles.get(x, y) & 0x7fff != 0;
            if a != b {
                diff += 1;
            }
        }
    }
    assert!(diff > 100, "rotation 1 changed only {diff} tiles");
}

#[test]
fn aoi_land_option_changes_continent_height() {
    // land_scale (opts[2]) must affect the continent's vertical extent
    let run = |land: i32| {
        let mut map = test_map(64);
        map.aoi = true;
        map.aoi_opts = [0, 0, land, 1, 0];
        map.lands = vec![
            Land { position: Point::new(14.0, 32.0), owner: start_of(1), ..Land::default() },
            Land { position: Point::new(50.0, 32.0), owner: start_of(2), ..Land::default() },
        ];
        aoi_land(&mut map);
        map
    };
    let a = run(0);
    let b = run(2);
    // the number of land tiles should differ
    let la: usize =
        (0..64).flat_map(|x| (0..64).map(move |y| (x, y))).filter(|&(x, y)| a.tiles.get(x, y) & 0x7fff != 0).count();
    let lb: usize =
        (0..64).flat_map(|x| (0..64).map(move |y| (x, y))).filter(|&(x, y)| b.tiles.get(x, y) & 0x7fff != 0).count();
    assert!((la as i32 - lb as i32).abs() > 50, "land option changed land by only {}", (la as i32 - lb as i32).abs());
}

#[test]
fn aoi_rivers_option_carves_water() {
    let run = |rivers: i32| {
        let mut map = test_map(64);
        map.aoi = true;
        map.aoi_opts = [0, 0, 1, 1, rivers];
        map.s.min_int_elevation = -10;
        map.s.max_int_elevation = 10;
        map.s.land_elevation_threshold = 0.5;
        map.lands = vec![Land { position: Point::new(14.0, 32.0), owner: start_of(1), ..Land::default() }];
        aoi_land(&mut map);
        aoi_rivers(&mut map);
        map
    };
    let a = run(0);
    let b = run(1);
    // rivers=1 must carve at least one cell below the sea level
    let carved_a = (0..64).any(|x| (0..64).any(|y| a.heights.get(x, y) < 0.5));
    let carved_b = (0..64).any(|x| (0..64).any(|y| b.heights.get(x, y) < 0.5));
    assert!(!carved_a, "rivers=0 carved a river");
    assert!(carved_b, "rivers=1 carved no river");
}

#[test]
fn aoi_rotation_turns_the_channel() {
    // rotation 1 (a quarter turn) moves the vertical channel to a horizontal one
    let mut map = test_map(64);
    map.aoi = true;
    map.aoi_opts = [0, 1, 1, 1, 0];
    map.lands = vec![
        Land { position: Point::new(14.0, 32.0), owner: start_of(1), ..Land::default() },
        Land { position: Point::new(50.0, 30.0), owner: start_of(2), ..Land::default() },
    ];
    aoi_land(&mut map);
    // the centre stays water
    assert_eq!(map.tiles.get(32, 32) & 0x7fff, 0);
    // a horizontal band through the middle is mostly water
    let water: usize = (0..=64).filter(|&x| map.tiles.get(x, 32) & 0x7fff == 0).count();
    assert!(water > 32, "rotation did not open a horizontal channel: {water}");
}

#[test]
fn aoi_archipelago_gives_each_start_its_own_island() {
    let mut map = test_map(64);
    map.aoi = true;
    map.aoi_opts = [3, -1, 1, 1, 1];
    map.lands = vec![
        Land { position: Point::new(20.0, 20.0), owner: start_of(1), ..Land::default() },
        Land { position: Point::new(44.0, 44.0), owner: start_of(2), ..Land::default() },
    ];
    aoi_land(&mut map);
    for player in &map.lands {
        let (x, y) = (player.position.x as u32, player.position.y as u32);
        assert_ne!(map.tiles.get(x, y) & 0x7fff, 0, "a start is in the sea");
        assert!(player.tile_count > 100, "a start has only {} tiles", player.tile_count);
    }
    // the middle between the two islands is deep water
    assert_eq!(map.tiles.get(32, 32) & 0x7fff, 0);
}

#[test]
fn aoi_donut_keeps_the_centre_at_sea() {
    let mut map = test_map(64);
    map.aoi = true;
    map.aoi_opts = [4, -1, 1, 1, 1];
    map.lands = vec![
        Land { position: Point::new(20.0, 20.0), owner: start_of(1), ..Land::default() },
        Land { position: Point::new(44.0, 20.0), owner: start_of(2), ..Land::default() },
        Land { position: Point::new(20.0, 44.0), owner: start_of(3), ..Land::default() },
        Land { position: Point::new(44.0, 44.0), owner: start_of(4), ..Land::default() },
    ];
    aoi_land(&mut map);
    for player in &map.lands {
        let (x, y) = (player.position.x as u32, player.position.y as u32);
        assert_ne!(map.tiles.get(x, y) & 0x7fff, 0, "a start is in the sea");
    }
    assert_eq!(map.tiles.get(32, 32) & 0x7fff, 0, "the donut's centre is not sea");
}

#[test]
fn aoi_rivers_carve_water_and_leave_fords() {
    let mut map = test_map(64);
    map.aoi = true;
    map.s.min_int_elevation = -10;
    map.s.max_int_elevation = 10;
    map.s.land_elevation_threshold = 0.5;
    map.aoi_opts = [0, -1, 1, 1, 1];
    map.lands = vec![Land { position: Point::new(14.0, 32.0), owner: start_of(1), ..Land::default() }];
    map.tiles = Grid::new(65, 1);
    aoi_rivers(&mut map);
    // a water cell in the river and none in the ford rows
    assert!((8..=20).any(|x| map.heights.get(x, 10) < map.s.land_elevation_threshold));
    assert!((0..64).all(|x| map.heights.get(x, 1) >= map.s.land_elevation_threshold));
}

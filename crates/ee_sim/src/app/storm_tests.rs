//! Exercise storm state transitions against a simulation world without renderer callbacks.

use crate::app::storm::{self, StormState, STORM_BLIZZARD, STORM_RAIN, STORM_SNOW};
use crate::astar::kinds::TileKind;
use crate::world::game_hooks::{GameSession, TestOwner};
use crate::world::{view_tests::FakeWorld, WorldView};

#[test]
fn names_and_the_constructor() {
    assert_eq!(storm::type_name(STORM_SNOW).to_bytes(), b"Snow");
    assert_eq!(storm::type_name(8).to_bytes(), b"PlaceHolder4");
    assert_eq!(storm::type_name(9).to_bytes(), b"Type Not defined");
    let s = storm::new_fields(STORM_BLIZZARD);
    assert!(s.is_severe && s.state == 1 && s.end_time == 0xffff_ffff && s.step == 0.02);
    assert!(!storm::new_fields(STORM_RAIN).is_severe);
}

#[test]
fn the_fades_step_toward_the_target() {
    let mut s = storm::new_fields(STORM_RAIN);
    storm::set_target_intensity(&mut s, 5.0);
    assert_eq!(s.target_intensity, 2.0);
    storm::set_target_intensity(&mut s, -1.0);
    assert_eq!(s.target_intensity, 0.0);
    s.intensity = 0.0;
    s.target_intensity = 1.0;
    storm::grow(&mut s);
    assert_eq!(s.intensity, 0.15);
    storm::grow(&mut s);
    assert_eq!(s.intensity, 0.02 * 0.15 + 0.15);
    s.intensity = 0.005;
    s.target_intensity = 0.0;
    storm::shrink(&mut s);
    assert_eq!(s.intensity, 0.0);
}

#[test]
fn the_step_routes_moves_lingers_and_ends() {
    use crate::astar::request;
    let mut header = FakeWorld::default();
    header.rts.game_speed = 2.;
    let mut world = crate::World::new();
    let mut map = Box::new(crate::world::Map::new(1.));
    map.rts.size = 4;
    map.reserve_tiles(16);
    map.reset_grid(16);
    for y in 0..4 {
        for x in 0..4 {
            let (slot, _) = map.take_next_tile(0.).unwrap();
            map.set_grid_slot(x, y, Some(slot));
        }
    }
    header.rts.map = Some(world.install_map(map));
    // An explicit game publication takes precedence over a standalone clock.
    world.set_standalone_rate(2, 1.);
    // Installed and published maps can diverge during editor transitions.
    world.install_map(Box::new(crate::world::Map::new(1.)));
    let session = GameSession::publish(&mut world, WorldView::fixture(&header).fixture_records());
    world.restore_gameplay_seed(6000);
    let owner = &TestOwner(std::sync::Mutex::new(world));
    let recording = &session.shared.recording;
    let mut expected = ee_base::random::URandom::new(6000);
    let handle = request::new(owner, 1, 0, [1, 0], [10, 0], &[true; 17]);
    let mut s = StormState {
        fields: storm::new_fields(STORM_RAIN),
        request: Some(handle),
        center: [1, 0],
        tiles: [[0, 0], [2, 0], [1, 2]].repeat(15),
        ..Default::default()
    };
    s.fields.state = 2;
    s.route.goal = [10, 0];
    let tick = |storm: &mut StormState, time| {
        owner.0.lock().unwrap().storms.add_state(crate::world::environment::weather_key(1), 1, std::mem::take(storm));
        let step = (owner as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| {
                crate::world::environment::Storms::step_storms(
                    owner,
                    crate::world::environment::weather_key(1),
                    time,
                    recording,
                    None,
                    sim_world,
                )
            })
            .pop()
            .unwrap();
        if !step.expired {
            owner.0.lock().unwrap().storms.remove_storm(crate::world::environment::weather_key(1), 0);
        }
        *storm = step.state.clone();
        step
    };
    let output = tick(&mut s, 0).output;
    assert_eq!(s.fields.state, 2);
    assert_eq!(s.fields.target_intensity, 0.4);
    assert_eq!(output.intensity, Some(1.0 - 0.02));
    request::set_path(owner, handle, &[(1, 0), (-5, 6)], 2);
    tick(&mut s, 0);
    assert_eq!(s.fields.state, 3);
    assert_eq!(s.request, None);
    assert_eq!(s.path, [[-5, 6], [1, 0]]);
    assert!(tick(&mut s, 10).moved);
    assert_eq!(s.path, [[-5, 6]]);
    assert_eq!(s.tiles, [[0, 0], [1, 1], [0, 3]].repeat(15));
    assert_eq!(s.center, [0, 1]);
    assert_eq!(s.area.bounds(), crate::world::environment::StormRect { left: 0, top: 0, right: 1, bottom: 3 });
    assert!(expected.generate() > 0.25);
    assert_eq!((s.fields.state, s.fields.next_move_time), (3, 30010));
    s.tiles.truncate(10);
    assert!(!tick(&mut s, 20).moved);
    assert_eq!(s.fields.state, 5);
    assert!(!tick(&mut s, 20).moved);
    assert!(s.is_over());
    assert!(tick(&mut s, 20).output.end_effect);
    let mut snow = StormState { fields: storm::new_fields(STORM_SNOW), tiles: vec![[0, 0]; 100], ..Default::default() };
    snow.fields.state = 3;
    tick(&mut snow, 5);
    let stay = expected.generate_range(15000., 45000.);
    assert_eq!((snow.fields.state, snow.fields.next_move_time), (7, ee_base::math::um::lrintf(stay * 2.) as u32 + 5));
    assert_eq!(owner.0.lock().unwrap().gameplay_seed(), expected.seed);
    snow.fields.state = 2;
    snow.restore([5, 5], &[[5, 5]]);
    assert_eq!(snow.fields.state, 8);
    assert_eq!(snow.center, [5, 5]);
    snow.fields.end_time = 0;
    assert!(!tick(&mut snow, 5).output.reset_color);
    assert_eq!(snow.fields.state, 5);
    s.fields.end_time = 0;
    assert!(tick(&mut s, 5).output.reset_color);
}

#[test]
fn the_route_costs() {
    // land: +2, a hill 1; cliffs 1; forest +20; edge +500; walls +5; others +100 (snow)
    assert_eq!(storm::snow_cost(false, false, Some(TileKind::Land), &mut || false), 3);
    assert_eq!(storm::snow_cost(true, true, Some(TileKind::Land), &mut || true), 1);
    assert_eq!(storm::snow_cost(true, false, Some(TileKind::Cliff), &mut || false), 1);
    assert_eq!(storm::snow_cost(true, false, Some(TileKind::Forest), &mut || false), 34);
    assert_eq!(storm::snow_cost(true, true, Some(TileKind::MapEdge), &mut || false), 510);
    assert_eq!(storm::snow_cost(false, true, Some(TileKind::Gate), &mut || false), 6);
    assert_eq!(storm::snow_cost(false, true, Some(TileKind::Water), &mut || true), 101);
    // rain: water, shallows, cliffs +20; edge, space +500; shores 1; others +100
    assert_eq!(storm::rain_cost(true, true, Some(TileKind::Water),), 30);
    assert_eq!(storm::rain_cost(true, false, Some(TileKind::Space)), 514);
    assert_eq!(storm::rain_cost(true, false, Some(TileKind::Shore)), 1);
    assert_eq!(storm::rain_cost(false, false, Some(TileKind::Land)), 101);
}

#[test]
fn storm_roll_and_wind_share_the_ordered_stream() {
    use storm::{advance_wind, roll_for_rain, WindChange};
    let mut random = ee_base::random::RandomStream::default();
    random.set_seed(17);
    let mut expected = ee_base::random::URandom::new(17);
    assert!(!roll_for_rain(|| random.generate(), 3, 3));
    assert!(matches!(advance_wind(||random.generate(),0.,3.,1.),WindChange::Step(value) if value==1.));
    assert_eq!(random.seed(), 17);
    assert!(roll_for_rain(|| random.generate(), 2, 3));
    expected.generate();
    expected.generate();
    assert_eq!(random.seed(), expected.seed);
    let target = expected.generate_range(1.25e-06, 1.4285714e-06);
    let WindChange::Target { target: actual, rate } = advance_wind(|| random.generate(), 1.25e-06, 1.25e-06, 1e-08)
    else {
        panic!("new wind target")
    };
    assert_eq!(actual, target);
    assert!(rate.is_some());
    assert_eq!(random.seed(), expected.seed);
    random.set_seed(6000);
    assert!(!roll_for_rain(|| random.generate(), 1, 3));
    assert_eq!(random.seed(), ee_base::random::URandom::new(6000).next_in_series());
}

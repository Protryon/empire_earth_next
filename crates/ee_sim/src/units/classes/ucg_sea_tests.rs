use super::*;
use crate::units::uc_mock::Mock;
use ee_data::known;

#[derive(Default)]
pub(crate) struct Sea {
    mesh: f32,
    probes: Vec<[f32; 2]>,
    creation: Option<(i32, bool, u64)>,
    created_at: usize,
    location: [f32; 3],
    placed: Option<(u64, [f32; 3])>,
    seabed: Option<(u64, [f32; 3])>,
}
impl SeaPlacement for Mock {
    fn create_at(
        &mut self,
        _: Option<UnitClassHandle>,
        t: GeTransformation,
        player: RecordedPlayer,
        foundation: bool,
        creator: Option<crate::ids::UnitHandle>,
        _sim_world: &mut crate::World,
    ) -> Option<crate::ids::UnitHandle> {
        self.sea.creation = Some((player.number() as i32, foundation, crate::ids::UnitHandle::opt_u64(creator)));
        self.sea.created_at = self.ground_calls.len();
        self.sea.location = [t.m[0][3], t.m[1][3], t.m[2][3]];
        Some(crate::ids::UnitHandle::fixture(40))
    }
}
impl SeabedHost for Mock {
    fn seabed(&mut self, unit: Option<crate::ids::UnitHandle>, at: [f32; 3]) -> f32 {
        self.sea.seabed = Some((crate::ids::UnitHandle::opt_u64(unit), at));
        -3.0
    }
}
impl UcgSeaRust for Mock {
    fn mesh_z(&mut self, x: f32, y: f32) -> f32 {
        self.sea.probes.push([x, y]);
        self.sea.mesh
    }
    fn place(&mut self, unit: Option<crate::ids::UnitHandle>, at: [f32; 3], _sim_world: &mut crate::World) {
        self.sea.placed = Some((crate::ids::UnitHandle::opt_u64(unit), at))
    }
}

#[test]
fn only_cattails_find_their_water_tile() {
    use crate::units::kinds::ClassKinds;
    assert!(Projection::for_class(ClassKinds::AMBIENT, ClassId::new(7), 0.0).is_none());
    let cattails = Projection::for_class(ClassKinds::AMBIENT, known::unit::AMB_CATTAILS_1, 0.0).unwrap();
    assert_eq!(cattails.tile(Ge3DLine::default(), [2.5, 3.5, 4.0], |_| panic!("no terrain projection")), [0, 0]);
}

fn sloped_line() -> Ge3DLine {
    Ge3DLine { direction: ee_base::math::types::GeVector { x: 1.0, y: -1.0, z: -1.0 }, ..Default::default() }
}

#[test]
fn a_submarine_stays_over_the_sea_floor() {
    let mut h = Mock::default();
    h.sea.mesh = -2.0;
    let mut p = [1.0, 2.0, -5.0];
    submerged_ground_location(&mut h, &mut p);
    assert_eq!(p, [1.0, 2.0, -2.0]);
    assert_eq!(h.sea.probes[0], [1.0, 2.0]);
    let mut p = [1.0, 2.0, -1.0];
    submerged_ground_location(&mut h, &mut p);
    assert_eq!(p[2], -1.0);
}

#[test]
fn a_submarine_tile_asks_the_ground_under_the_cruise_depth() {
    let projection =
        Projection::for_class(crate::units::kinds::ClassKinds::SUBMERGED_NAVAL, ClassId::new(0), 1.0).unwrap();
    let tile = projection.tile(sloped_line(), [6.5, 7.5, 3.0], |p| {
        assert_eq!([p.x, p.y, p.z], [10.5, 3.5, -1.0]);
        0.5
    });
    assert_eq!(tile, [9, 5]);
}

#[test]
fn a_new_submarine_is_grounded_then_put_on_the_seabed() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default().with_complex(Some(crate::ids::UnitHandle::fixture(41)));
    h.grounded = Some([1.0, 2.0, -0.5]);
    let mut m = [[0.0f32; 4]; 4];
    m[0][3] = 1.0;
    m[1][3] = 2.0;
    let unit = submerged_create_unit_at(
        &mut h,
        Some(UnitClassHandle::fixture(1)),
        &m,
        RecordedPlayer::from_record(u32::MAX),
        true,
        Some(crate::ids::UnitHandle::fixture(9)),
        sim_world,
    );
    assert_eq!(unit, Some(crate::ids::UnitHandle::fixture(40)));
    assert_eq!(h.sea.creation, Some((-1, true, 9)));
    assert_eq!(h.sea.seabed, Some((41, [1.0, 2.0, -0.5])));
    assert_eq!(h.sea.placed, Some((41, [1.0, 2.0, -3.0])));
    let mut h = Mock::default();
    submerged_create_unit(
        &mut h,
        Some(UnitClassHandle::fixture(1)),
        [3.0, 4.0, -4.0],
        RecordedPlayer::from(crate::ids::PlayerId::new(2).unwrap()),
        false,
        None,
        sim_world,
    );
    assert_eq!(h.ground_calls[0].1, [3.0, 4.0, -4.0]);
    assert_eq!(h.sea.creation, Some((2, false, 0)));
    assert_eq!(h.sea.created_at, 1);
}

#[test]
fn a_submarine_joins_its_tile_as_its_complex_unit() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default().with_complex(Some(crate::ids::UnitHandle::fixture(8))).with_tile(5);
    submerged_add_to_tile(
        &mut h,
        Some(UnitClassHandle::fixture(1)),
        Some(crate::ids::UnitHandle::fixture(7)),
        sim_world,
    );
    assert_eq!(h.ground.tiles, [(5, 8, true)]);
    let mut h = Mock::default().with_complex(Some(crate::ids::UnitHandle::fixture(8)));
    submerged_add_to_tile(
        &mut h,
        Some(UnitClassHandle::fixture(1)),
        Some(crate::ids::UnitHandle::fixture(7)),
        sim_world,
    );
    assert!(h.ground.tiles.is_empty());
}

#[test]
fn a_submarine_arrives_when_slow_or_sinking() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default();
    h.ground.hull.sinking = true;
    assert!(submerged_has_arrived(
        &mut h,
        Some(UnitClassHandle::fixture(1)),
        Some(crate::ids::UnitHandle::fixture(2)),
        9.0,
        sim_world
    ));
    let mut h = Mock::default().with_coords(3, 0);
    assert!(submerged_has_arrived(
        &mut h,
        Some(UnitClassHandle::fixture(1)),
        Some(crate::ids::UnitHandle::fixture(2)),
        0.05,
        sim_world
    ));
    assert!(!submerged_has_arrived(
        &mut h,
        Some(UnitClassHandle::fixture(1)),
        Some(crate::ids::UnitHandle::fixture(2)),
        0.06,
        sim_world
    ));
    let mut h = Mock::default();
    h.ground.waypoints.0 = 2;
    h.ground.hull.radius = 1.0;
    assert!(submerged_has_arrived(
        &mut h,
        Some(UnitClassHandle::fixture(1)),
        Some(crate::ids::UnitHandle::fixture(2)),
        1.0,
        sim_world
    ));
    assert!(!submerged_has_arrived(
        &mut h,
        Some(UnitClassHandle::fixture(1)),
        Some(crate::ids::UnitHandle::fixture(2)),
        1.5,
        sim_world
    ));
}

fn adjust_depth(
    path: &mut [[f32; 3]],
    depth: f32,
    dolphin: bool,
    ground: impl FnMut(f32, f32) -> f32,
    draw: impl FnMut(f32, f32) -> f32,
) {
    struct Source<G, D>(G, D);
    impl<G: FnMut(f32, f32) -> f32, D: FnMut(f32, f32) -> f32> DepthSource for Source<G, D> {
        fn ground(&mut self, x: f32, y: f32) -> f32 {
            (self.0)(x, y)
        }
        fn sample(&mut self, low: f32, high: f32) -> Result<f32, PendingDraw> {
            Ok((self.1)(low, high))
        }
    }
    let kind = if dolphin { known::unit::RES_DOLPHIN } else { ClassId::new(0) };
    assert!(SeaDepth::new(depth, kind, path.len()).adjust(&mut Source(ground, draw), path, None).is_ok());
}

#[test]
fn a_fish_path_stays_between_the_surface_and_the_floor() {
    let mut probes = Vec::new();
    let mut draws = 0;
    let mut path = [[1.0, 1.0, 0.0], [2.0, 2.0, 0.0]];
    adjust_depth(
        &mut path,
        0.,
        false,
        |x, y| {
            probes.push([x, y]);
            -2.
        },
        |_, _| {
            draws += 1;
            0.4
        },
    );
    // from depth 0: target min(-0.6, -0.8) = -0.8, step 0.4 down: -0.4, capped at -0.6
    assert_eq!(path[1][2], -0.6);
    assert_eq!(path[0][2], -1.0);
    assert_eq!(probes, [[2., 2.], [1., 1.]]);
    assert_eq!(draws, 4);
}

#[test]
fn a_dolphin_may_dive_after_its_first_point() {
    let mut ranges = Vec::new();
    let mut path = [[1.0, 1.0, 0.0], [2.0, 2.0, 0.0], [3.0, 3.0, 0.0]];
    adjust_depth(
        &mut path,
        0.,
        true,
        |_, _| -10.,
        |low, high| {
            ranges.push([low, high]);
            if low == 0. {
                0.1
            } else {
                0.5
            }
        },
    );
    assert_eq!(ranges, [[0.1, 0.81], [0.2, 1.2], [0., 1.], [0.45, 0.85], [0.2, 1.2], [0.1, 0.81], [0.2, 1.2]]);
}

#[test]
fn each_wheel_updates() {
    let sim_world = &mut crate::World::new();
    use crate::world::unit_fields::EeUnitsWheel;
    let mut w = crate::World::new();
    let mut stats = crate::world::UnitClassUpgrade::new(None);
    stats.fields.max_velocity = 4.0;
    stats.fields.inverse_max_velocity = 0.25;
    let stats = w.register_upgrade(stats);
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.unit.stats = Some(stats);
    unit.physical_model.scale = 2.0;
    unit.complex.current_physics_action = 0;
    unit.complex.velocity = 2.0;
    unit.complex.num_wheels = 3;
    unit.complex.wheels =
        [1.0, 2.0, 0.0, 1.0].map(|radius| EeUnitsWheel { radius, angle: 1.0, ..Default::default() }).to_vec();
    let (id, handle) = w.units_mut().insert(unit, false);
    w.set_physics_rate(2, 1.);
    w.publish_clock();
    let mut h = Mock::default();
    update_wheels(&mut h, Some(handle), sim_world);
    assert_eq!(h.edits.len(), 1);
    let (_, target, edit) = h.edits[0];
    edit.apply_in(&mut w, UnitHandle::from_u64(target)).unwrap();
    let angles: Vec<_> = w.units().get(id).unwrap().complex.wheels.iter().map(|x| x.angle).collect();
    assert_eq!(angles, [0.5, 0.75, 1.0, 1.0]);
}

#[test]
fn the_water_and_cruise_tiles() {
    use crate::units::kinds::ClassKinds;
    for (kind, expected) in [(ClassKinds::SPACE_BUILDING, [6, 7]), (ClassKinds::NAVAL, [9, 4])] {
        let p = Projection::for_class(kind, ClassId::new(0), 3.0).unwrap();
        assert_eq!(p.tile(sloped_line(), [6.5, 7.5, 3.0], |_| panic!("no terrain projection")), expected);
    }
}

#[test]
fn water_units_are_made_on_the_water_plane() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default();
    assert_eq!(
        naval_citizen_create_unit(
            &mut h,
            Some(UnitClassHandle::fixture(1)),
            3,
            4,
            RecordedPlayer::from(crate::ids::PlayerId::new(2).unwrap()),
            true,
            Some(crate::ids::UnitHandle::fixture(9)),
            sim_world
        ),
        Some(crate::ids::UnitHandle::fixture(40))
    );
    assert_eq!(h.sea.creation, Some((2, true, 9)));
    assert_eq!(h.sea.location, [3.0, 4.0, 0.0]);
    let mut m = [[0.0f32; 4]; 4];
    m[2][3] = 5.0;
    assert_eq!(
        naval_priest_create_unit_at(
            &mut h,
            Some(UnitClassHandle::fixture(1)),
            &m,
            RecordedPlayer::from(crate::ids::PlayerId::new(2).unwrap()),
            false,
            Some(crate::ids::UnitHandle::fixture(9)),
            sim_world
        ),
        Some(crate::ids::UnitHandle::fixture(40))
    );
    assert_eq!(h.sea.location[2], 0.0);
}

#[test]
fn docks_sit_on_the_water_and_buildings_just_above_the_ground() {
    let sim_world = &mut crate::World::new();
    let mut p = [1.0f32, 2.0, 3.0];
    let mut h = Mock::default().unit_type(known::unit::B_DOCK);
    building_ground_location(&mut h, UnitClassHandle::fixture(1), &mut p, sim_world);
    assert_eq!(p[2], 0.0);
    let mut h = Mock::default();
    building_ground_location(&mut h, UnitClassHandle::fixture(1), &mut p, sim_world);
    assert_eq!(p[2], BUILDING_LIFT);
}

#[test]
fn sea_animal_paths_use_the_installed_seabed_without_extra_draws() {
    let mut world = crate::World::new();
    let mut map = Box::new(crate::world::Map::new(1.));
    map.terrain.create_flat_mesh(4, 4);
    for x in 2..=5 {
        for y in 3..=4 {
            map.terrain.set_z(x, y, if x < 4 { -0.25 } else { -0.5 });
        }
    }
    world.install_map(map);
    world.set_standalone_rate(2, 1.);
    let mut random = ee_base::random::URandom::new(23);
    world.restore_gameplay_seed(random.seed);
    let mut path = [[2.5, 3.5, 0.], [4.5, 3.5, 0.]];
    assert!(SeaDepth::new(-1., ClassId::new(0), path.len()).advance(&mut world, &mut path, None).is_ok());
    assert_eq!(path[0][2], -0.25 + SEA_ANIMAL_BOTTOM_CLEARANCE);
    assert_eq!(path[1][2], -0.5 + SEA_ANIMAL_BOTTOM_CLEARANCE);
    for _ in 0..4 {
        let _ = random.generate();
    }
    assert_eq!(world.gameplay_seed(), random.seed);
}

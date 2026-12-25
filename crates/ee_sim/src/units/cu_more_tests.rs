use super::*;
use crate::ids::TechnologyId;
use crate::ids::UnitHandle;
use crate::units::cu_records::{ClassField, Query, Trace};
use std::collections::BTreeMap;

/// A recording host: each statement asked (op, a, b, c, f in); its answer from `answers` keyed by (op, a) and its
/// floats out from `floats` keyed by op.
#[derive(Default)]
struct Mock {
    log: Vec<(Trace, u64, i64, i64, [f32; 4])>,
    answers: BTreeMap<(Trace, u64), i64>,
    floats: BTreeMap<Trace, [f32; 4]>,
    placed: Option<[[f32; 4]; 4]>,
}

impl Mock {
    fn answer(mut self, op: Trace, a: u64, v: i64) -> Self {
        self.answers.insert((op, a), v);
        self
    }
    fn float(mut self, op: Trace, f: [f32; 4]) -> Self {
        self.floats.insert(op, f);
        self
    }
    fn ops(&self) -> Vec<Trace> {
        self.log.iter().map(|e| e.0).collect()
    }
    fn asked(&self, op: Trace) -> (Trace, u64, i64, i64, [f32; 4]) {
        *self.log.iter().find(|e| e.0 == op).unwrap()
    }
}

impl CuHost for Mock {
    fn pm_set_location(&mut self, unit: Option<UnitHandle>, m: &[[f32; 4]; 4], sim_world: &mut crate::World) -> bool {
        self.placed = Some(*m);
        self.record(Trace::SetLocation, unit, 0, 0, 0, &mut [0.; 4], sim_world);
        true
    }
    fn set_unit_transformation(
        &mut self,
        unit: Option<UnitHandle>,
        target: Option<UnitHandle>,
        m: &[[f32; 4]; 4],
        sim_world: &mut crate::World,
    ) {
        assert_eq!(target, unit);
        self.placed = Some(*m);
        self.record(Trace::ApplyTransformation, unit, 0, 0, 0, &mut [0.; 4], sim_world);
    }
    fn record(
        &mut self,
        op: Trace,
        unit: Option<UnitHandle>,
        a: u64,
        b: i64,
        c: i64,
        f: &mut [f32; 4],
        _sim_world: &crate::World,
    ) -> i64 {
        let unit = UnitHandle::opt_u64(unit);
        assert_eq!(unit, 1);
        self.log.push((op, a, b, c, *f));
        if let Some(v) = self.floats.get(&op) {
            *f = *v;
        }
        *self.answers.get(&(op, a)).unwrap_or(&0)
    }
}

impl CuMoreHost for Mock {
    fn effect_top(&mut self, unit: Option<UnitHandle>, current_frame: bool, sim_world: &mut crate::World) -> f32 {
        let mut f = [0.; 4];
        self.record(Trace::EffectTop, unit, 0, i64::from(current_frame), 0, &mut f, sim_world);
        f[2]
    }
    fn location_transform(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> GeTransformation {
        let mut f = [0.; 4];
        self.record(Trace::LocationOut, unit, 0, 0, 0, &mut f, sim_world);
        let mut t = GeTransformation::IDENTITY;
        for (row, value) in t.m.iter_mut().take(3).zip(f) {
            row[3] = value;
        }
        t
    }
    fn ground_point(&mut self, unit: Option<UnitHandle>, p: [f32; 3], sim_world: &mut crate::World) -> [f32; 3] {
        self.record(Trace::GroundPoint, unit, 0, 0, 0, &mut [p[0], p[1], p[2], 0.], sim_world);
        p
    }
    fn terrain_tilt(&mut self, t: &GeTransformation, axis: SlopeAxis, sim_world: &mut crate::World) -> f32 {
        assert_eq!(t.m.map(|row| row[3]), [1.0, 2.0, 3.0, 1.0]);
        let key = match axis {
            SlopeAxis::Pitch => Trace::TerrainPitch,
            SlopeAxis::Roll => Trace::TerrainRoll,
        };
        let mut f = [0.; 4];
        self.record(key, Some(UnitHandle::fixture(1)), 0, 0, 0, &mut f, sim_world);
        f[0]
    }
    fn target_point(&mut self, target: Option<UnitHandle>, sim_world: &crate::World) -> TargetPoint {
        let mut f = [0.; 4];
        if self.record(
            Trace::TopPointOf,
            Some(UnitHandle::fixture(1)),
            UnitHandle::opt_u64(target),
            0,
            0,
            &mut f,
            sim_world,
        ) != 0
        {
            TargetPoint::ModelTop([f[0], f[1], f[2]])
        } else {
            self.record(
                Trace::PositionOf,
                Some(UnitHandle::fixture(1)),
                UnitHandle::opt_u64(target),
                0,
                0,
                &mut [0.; 4],
                sim_world,
            );
            TargetPoint::Position([0.; 3])
        }
    }
    fn project_target(&mut self, target: Option<UnitHandle>, point: [f32; 3], sim_world: &crate::World) -> [f32; 3] {
        self.record(
            Trace::ApplyOf,
            Some(UnitHandle::fixture(1)),
            UnitHandle::opt_u64(target),
            0,
            0,
            &mut [point[0], point[1], point[2], 0.],
            sim_world,
        );
        point
    }
    fn queue_uncaptured(
        &mut self,
        unit: Option<UnitHandle>,
        technology: TechnologyId,
        front: bool,
        sim_world: &mut crate::World,
    ) {
        self.record(
            Trace::QueueUncaptured,
            unit,
            0,
            i64::from(technology.raw()),
            i64::from(front),
            &mut [0.0; 4],
            sim_world,
        );
    }
}

#[test]
fn the_tqrs_tag_is_the_capture_tags_order() {
    assert_eq!(TQRS, 0x5352_5154);
}

#[test]
fn queue_research_records_tqrs_around_the_body() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default();
    assert!(queue_research(&mut h, Some(UnitHandle::fixture(1)), TechnologyId::new(7), true, None, sim_world).is_none());
    assert_eq!(h.ops(), vec![Trace::QueueUncaptured]);
    let mut h = Mock::default()
        .answer(Trace::Read(Query::PlayerId), 0, 2)
        .answer(Trace::Read(Query::UnitId), 0, 30)
        .answer(Trace::Read(Query::Class(ClassField::UnitType)), 0, 40)
        .answer(Trace::Read(Query::QueueSize), 0, 1);
    let record = queue_research(
        &mut h,
        Some(UnitHandle::fixture(1)),
        TechnologyId::new(7),
        false,
        Some(Default::default()),
        sim_world,
    )
    .unwrap();
    let words: Vec<u32> = [2u32, 30, 40, 7, 0, 1, 1].to_vec();
    let bytes: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
    assert_eq!(record.data, bytes);
    let at = h.ops().iter().position(|o| *o == Trace::QueueUncaptured).unwrap();
    assert_eq!(h.ops()[at - 1], Trace::Read(Query::QueueSize));
    assert_eq!(h.ops()[at + 1], Trace::Read(Query::QueueSize));
}

#[test]
fn offsets_and_heights() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default().answer(Trace::Read(Query::Class(ClassField::TileSize)), 0, 3);
    assert_eq!(add_center_offset(&mut h, Some(UnitHandle::fixture(1)), 2.0, 5.0, sim_world), (3.5, 6.5));
    let mut h = Mock::default();
    assert_eq!(add_center_offset(&mut h, Some(UnitHandle::fixture(1)), 2.0, 5.0, sim_world), (2.5, 5.5));
    // half built: half the scaled top
    let mut h = Mock::default()
        .float(Trace::EffectTop, [0.0, 0.0, 4.0, 0.0])
        .answer(Trace::ReadFloat(FloatField::Scale), 0, i64::from(1.5f32.to_bits()))
        .answer(Trace::Read(Query::HitPoints), 0, 5)
        .answer(Trace::Read(Query::MaxHitPoints), 0, 10);
    assert_eq!(effect_height(&mut h, Some(UnitHandle::fixture(1)), true, sim_world), 3.0);
    assert_eq!(h.asked(Trace::EffectTop).2, 1);
}

fn assert_pose(h: &Mock, p: [f32; 3], yaw: f32, roll: f32) {
    let mut expected = GeTransformation::IDENTITY;
    for (row, coord) in expected.m.iter_mut().zip(p) {
        row[3] = coord;
    }
    expected.set_orientation(RotationOrder::Ypr, yaw, 0., roll);
    assert_eq!(h.placed, Some(expected.m));
}

#[test]
fn facing_a_point_and_a_square() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default().float(Trace::LocationOut, [1.0, 1.0, 0.0, 0.0]);
    face_toward(&mut h, Some(UnitHandle::fixture(1)), [1.0, 3.0, 0.0], sim_world);
    assert_pose(&h, [1.0, 1.0, 0.0], um_arctan2(-0.0, 2.0), 0.0);
    assert_eq!(*h.ops().last().unwrap(), Trace::ApplyTransformation);
    // a 3x3 square at (4, 4): its centre tile (5, 5), facing from (5.5, 1.5)
    let mut h = Mock::default().float(Trace::LocationOut, [5.5, 1.5, 0.0, 0.0]);
    face_toward_square(&mut h, Some(UnitHandle::fixture(1)), TileSquare::new([4, 4], 3), sim_world);
    assert_pose(&h, [5.5, 1.5, 0.0], um_arctan2(-0.0, 4.0), 0.0);
}

#[test]
fn facing_uses_the_middle_tile_on_both_sides_of_zero() {
    assert_eq!(TileSquare::new([-4, 1], 3).facing_point(), [-2.5, 2.5]);
    assert_eq!(TileSquare::new([-4, 1], 4).facing_point(), [-1.5, 3.5]);
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default().float(Trace::LocationOut, [-1.5, 1.5, 0.0, 0.0]);
    face_toward_square(&mut h, Some(UnitHandle::fixture(1)), TileSquare::new([-4, 1], 4), sim_world);
    assert_pose(&h, [-1.5, 1.5, 0.0], um_arctan2(-0.0, 2.0), 0.0);
}

#[test]
fn facing_a_target() {
    let sim_world = &mut crate::World::new();
    // a large target: its square
    let mut h = Mock::default()
        .answer(Trace::Peer(Query::Class(ClassField::TileSize)), 9, 2)
        .answer(Trace::Peer(Query::TileX), 9, 3)
        .answer(Trace::Peer(Query::TileY), 9, 4);
    face_target(&mut h, Some(UnitHandle::fixture(1)), Some(UnitHandle::fixture(9)), sim_world);
    assert!(h.placed.is_some());
    assert!(!h.ops().contains(&Trace::TopPointOf));
    // a modelled target: its top point scaled in x and y
    let mut h = Mock::default().answer(Trace::TopPointOf, 9, 1).float(Trace::TopPointOf, [1.0, 2.0, 3.0, 0.0]).answer(
        Trace::PeerFloat(FloatField::ComplexScale),
        9,
        i64::from(2.0f32.to_bits()),
    );
    face_target(&mut h, Some(UnitHandle::fixture(1)), Some(UnitHandle::fixture(9)), sim_world);
    assert_eq!(h.asked(Trace::ApplyOf).4, [2.0, 4.0, 3.0, 0.0]);
    assert!(!h.ops().contains(&Trace::PositionOf));
    let mut h = Mock::default();
    face_target(&mut h, Some(UnitHandle::fixture(1)), Some(UnitHandle::fixture(9)), sim_world);
    assert!(h.ops().windows(2).any(|pair| pair == [Trace::TopPointOf, Trace::PositionOf]));
    assert!(!h.ops().contains(&Trace::ApplyOf));
}

/// A worker at (5.25, 7.75), 1.5 above the ground of its tile, and a target at tile (8, 9): no class, no complex part.
fn worker_and_target() -> (crate::World, [(crate::ids::UnitId, Option<UnitHandle>); 2]) {
    let mut world = crate::World::new();
    let ids = [[5, 7], [8, 9]].map(|[x, y]| {
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.rts.tile_xy = Some([x, y]);
        let (id, handle) = world.units_mut().insert(unit, true);
        (id, Some(handle))
    });
    let m = &mut world.units_mut().get_mut(ids[0].0).unwrap().physical_model.location.m;
    [m[0][3], m[1][3], m[2][3]] = [5.25, 7.75, 1.5];
    (world, ids)
}

#[test]
fn a_worker_turns_on_its_tile_towards_a_tree_a_mine_and_a_unit() {
    let (mut world, [(worker, _), (target, handle)]) = worker_and_target();
    let way = |world: &crate::World| turn_in_place(world, world.units().get(worker).unwrap(), handle);
    // a tree: the middle of its tile
    assert_eq!(way(&world), Some([3.25, 1.75]));
    // a mine of 3 x 3 tiles: the middle of the tile at its centre
    let class = crate::ids::ClassId::new(1);
    let mut mine = crate::world::UnitClass::new();
    mine.fields.tile_size = 3;
    world.unit_classes_mut().insert(class, mine);
    world.units_mut().get_mut(target).unwrap().unit.unit_class = Some(class);
    assert_eq!(way(&world), Some([4.25, 2.75]));
    // an animal without a top point in its model: where its model stands
    let animal = world.units_mut().get_mut(target).unwrap();
    animal.unit.unit_class = None;
    animal.unit.complex_unit = Some(target);
    let m = &mut animal.physical_model.location.m;
    [m[0][3], m[1][3]] = [6.25, 7.];
    assert_eq!(way(&world), Some([1., -0.75]));
}

#[test]
fn a_turn_on_the_spot_changes_only_the_rotation_without_a_placement() {
    let (mut world, [(worker, unit), (_, target)]) = worker_and_target();
    let mut h = Mock::default();
    face_target(&mut h, unit, target, &mut world);
    assert!(h.log.is_empty() && h.placed.is_none());
    let mut full = GeTransformation::IDENTITY;
    [full.m[0][3], full.m[1][3], full.m[2][3]] = [5.25, 7.75, 1.5];
    full.set_orientation(RotationOrder::Ypr, um_arctan2(-3.25, 1.75), 0.0, 0.0);
    assert_eq!(world.units().get(worker).unwrap().physical_model.location.m, full.m);
}

#[test]
fn a_worker_faces_its_target_only_when_a_turn_would_change_nothing() {
    type Edit = fn(&mut crate::world::Unit, &mut crate::world::Unit);
    let (mut world, [(worker, unit), (_, target)]) = worker_and_target();
    let mut turns = |edit: Edit| {
        let (first, second) = world.units_mut().get2_by_handle_mut([unit, target]).unwrap();
        edit(first, second);
        let before = world.units().get(worker).unwrap();
        let (faces, m) = (faces_target(&world, before, target.unwrap()), before.physical_model.location.m);
        face_target(&mut Mock::default(), unit, target, &mut world);
        let after = world.units().get(worker).unwrap();
        assert!(faces_target(&world, after, target.unwrap()));
        (faces, m == after.physical_model.location.m)
    };
    assert_eq!(turns(|_, _| {}), (false, false), "the first turn");
    assert_eq!(turns(|_, _| {}), (true, true));
    assert_eq!(
        turns(|_, target| target.rts.tile_xy.get_or_insert_default()[0] = 2),
        (false, false),
        "the target went elsewhere"
    );
    assert_eq!(turns(|worker, _| worker.physical_model.location.m[0][3] = 5.5), (false, false), "a step aside");
    assert_eq!(turns(|worker, _| worker.physical_model.location.m[1][0] = 0.), (false, false), "turned by others");
    assert_eq!(turns(|worker, _| worker.physical_model.location.m[2][3] = 9.), (true, true), "only lifted");
}

#[test]
fn a_moved_walking_or_swimming_worker_takes_the_full_placement() {
    let (mut world, [(worker, _), (_, target)]) = worker_and_target();
    let mut way = |edit: fn(&mut crate::world::Unit)| {
        edit(world.units_mut().get_mut(worker).unwrap());
        turn_in_place(&world, world.units().get(worker).unwrap(), target)
    };
    assert_eq!(way(|u| u.complex.animation = 2), None);
    assert_eq!(way(|u| u.complex.animation = 0xd), None);
    assert!(way(|u| u.complex.animation = 7).is_some());
    assert_eq!(way(|u| u.rts.tile_xy.get_or_insert_default()[0] = 4), None);
}

#[test]
fn placing_on_the_ground() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default()
        .answer(Trace::Read(Query::Class(ClassField::Rolls)), 0, 1)
        .float(Trace::TerrainRoll, [0.25, 0.0, 0.0, 0.0]);
    place_on_ground(&mut h, Some(UnitHandle::fixture(1)), [1.0, 2.0, 3.0], sim_world);
    assert_eq!(h.asked(Trace::GroundPoint).4, [1.0, 2.0, 3.0, 0.0]);
    assert_pose(&h, [1., 2., 3.], um_arctan2(-0.0, 1.0), 0.25);
    assert!(!h.ops().contains(&Trace::TerrainPitch));
    assert_eq!(*h.ops().last().unwrap(), Trace::SetLocation);
}

#[test]
fn pitch_and_roll_observe_the_same_projected_pose_in_capture_order() {
    let mut samples = Vec::new();
    let g = Geometry { point: [3., 4., 8.], ..Geometry::default() };
    let t = g.settle(|loc, axis| {
        samples.push((matches!(axis, SlopeAxis::Roll), loc.m));
        if matches!(axis, SlopeAxis::Roll) {
            0.5
        } else {
            0.125
        }
    });
    assert_eq!(samples.len(), 2);
    assert!(!samples[0].0 && samples[1].0);
    assert_eq!(samples[0].1, samples[1].1);
    assert_eq!(t.m.map(|r| r[3]), [3., 4., 8., 1.]);
}

#[test]
fn nested_placement_keeps_the_outer_point_transform_and_up_vector() {
    let mut outer = Geometry { point: [1.0, 2.0, 3.0], ..Geometry::default() };
    outer.position_at_point();
    outer.apply_up();
    let mut nested = Geometry { point: [4.0, 5.0, 6.0], ..Geometry::default() };
    nested.transform.m[1][1] = -1.0;
    nested.position_at_point();
    nested.apply_up();
    assert_eq!(nested.vector, [0.0, -1.0, 0.0]);
    assert_eq!(outer.vector, [0.0, 1.0, 0.0]);
    assert_eq!(outer.point, [1.0, 2.0, 3.0]);
    assert_eq!(outer.transform.m.map(|row| row[3]), [1.0, 2.0, 3.0, 1.0]);
}

#[test]
fn pending_effect_height_releases_the_session_before_model_lookup() {
    let mut world = crate::World::new();
    let session = std::sync::Arc::downgrade(&world.shared);
    let mut record = Box::new(crate::world::Unit::new(true));
    record.complex.is_built = true;
    record.physical_model.frame = 17;
    let (key, unit) = world.units_mut().insert(record, true);
    let height = EffectHeight::read(&world, Some(unit), world.units().get(key));
    assert!(std::sync::Arc::ptr_eq(&height.graphics, world.graphics()));
    drop(world);
    assert!(session.upgrade().is_none());
    assert_eq!(height.frame, 17);
    assert_eq!(height.resolve(true), 0.);
}

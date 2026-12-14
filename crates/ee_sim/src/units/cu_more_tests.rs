use super::*;
use crate::units::cu_records::{ClassField, Query, Trace};
use std::collections::BTreeMap;

/// A recording host: each statement asked (op, a, b, c, f in); its answer from `answers` keyed by (op, a) and its
/// floats out from `floats` keyed by op.
#[derive(Default)]
struct Mock {
    log: Vec<(Trace, u64, i64, i64, [f32; 4])>,
    answers: BTreeMap<(Trace, u64), i64>,
    floats: BTreeMap<Trace, [f32; 4]>,
    active: bool,
    records: Vec<Record>,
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
    fn record(&mut self, op: Trace, unit: u64, a: u64, b: i64, c: i64, f: &mut [f32; 4]) -> i64 {
        assert_eq!(unit, 1);
        self.log.push((op, a, b, c, *f));
        if let Some(v) = self.floats.get(&op) {
            *f = *v;
        }
        *self.answers.get(&(op, a)).unwrap_or(&0)
    }
}

impl CuMoreHost for Mock {
    fn queue_uncaptured(&mut self, unit: u64, technology: i32, front: bool) {
        self.record(Trace::QueueUncaptured, unit, 0, i64::from(technology), i64::from(front), &mut [0.0; 4]);
    }
    fn capture_active(&mut self) -> bool {
        self.active
    }
    fn commit(&mut self, r: &Record) {
        self.records.push(r.clone());
    }
}

#[test]
fn the_tqrs_tag_is_the_capture_tags_order() {
    assert_eq!(TQRS, 0x5352_5154);
}

#[test]
fn queue_research_records_tqrs_around_the_body() {
    let mut h = Mock::default();
    queue_research(&mut h, 1, 7, true);
    assert_eq!(h.ops(), vec![Trace::QueueUncaptured]);
    assert!(h.records.is_empty());
    let mut h = Mock { active: true, ..Default::default() }
        .answer(Trace::Read(Query::PlayerId), 0, 2)
        .answer(Trace::Read(Query::UnitId), 0, 30)
        .answer(Trace::Read(Query::Class(ClassField::UnitType)), 0, 40)
        .answer(Trace::Read(Query::QueueSize), 0, 1);
    queue_research(&mut h, 1, 7, false);
    let words: Vec<u32> = [2u32, 30, 40, 7, 0, 1, 1].to_vec();
    let bytes: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
    assert_eq!(h.records[0].data, bytes);
    let at = h.ops().iter().position(|o| *o == Trace::QueueUncaptured).unwrap();
    assert_eq!(h.ops()[at - 1], Trace::Read(Query::QueueSize));
    assert_eq!(h.ops()[at + 1], Trace::Read(Query::QueueSize));
}

#[test]
fn turrets_offsets_and_heights() {
    let mut h = Mock::default();
    resize_turret_angles(&mut h, 1, 2);
    assert_eq!(
        h.ops(),
        vec![Trace::SetClearTurrets, Trace::SetNewTurrets, Trace::SetResetTurret, Trace::SetResetTurret]
    );
    let mut h = Mock::default();
    resize_turret_angles(&mut h, 1, 0);
    assert_eq!(h.ops(), vec![Trace::SetClearTurrets, Trace::SetClearTurrets]);
    let mut h = Mock::default().answer(Trace::Read(Query::Class(ClassField::TileSize)), 0, 3);
    assert_eq!(add_center_offset(&mut h, 1, 2.0, 5.0), (3.5, 6.5));
    let mut h = Mock::default();
    assert_eq!(add_center_offset(&mut h, 1, 2.0, 5.0), (2.5, 5.5));
    // half built: half the scaled top
    let mut h = Mock::default()
        .float(Trace::Other(EE_UNITS_CUM_POINT_OUT), [0.0, 0.0, 4.0, 0.0])
        .answer(Trace::Read(Query::Scale), 0, i64::from(1.5f32.to_bits()))
        .answer(Trace::Read(Query::HitPoints), 0, 5)
        .answer(Trace::Read(Query::MaxHitPoints), 0, 10);
    assert_eq!(effect_height(&mut h, 1, true), 3.0);
    assert_eq!(h.asked(Trace::Other(EE_UNITS_CUM_EFFECT_TOP)).2, 1);
}

#[test]
fn facing_a_point_and_a_square() {
    let mut h = Mock::default().float(Trace::Other(EE_UNITS_CUM_LOCATION_OUT), [1.0, 1.0, 0.0, 0.0]);
    face_toward(&mut h, 1, [1.0, 3.0, 0.0]);
    let ypr = h.asked(Trace::Other(EE_UNITS_CUM_SET_YPR)).4;
    assert_eq!(ypr[0], um_arctan2(-0.0, 2.0));
    assert_eq!(*h.ops().last().unwrap(), Trace::Other(EE_UNITS_CUM_APPLY_TRANSFORMATION));
    // a 3x3 square at (4, 4): its centre tile (5, 5), facing from (5.5, 1.5)
    let mut h = Mock::default().float(Trace::Other(EE_UNITS_CUM_LOCATION_OUT), [5.5, 1.5, 0.0, 0.0]);
    face_toward_square(&mut h, 1, 4, 4, 3);
    let ypr = h.asked(Trace::Other(EE_UNITS_CUM_SET_YPR)).4;
    assert_eq!(ypr[0], um_arctan2(-0.0, 4.0));
}

#[test]
fn facing_a_target() {
    // a large target: its square
    let mut h = Mock::default()
        .answer(Trace::Peer(Query::Class(ClassField::TileSize)), 9, 2)
        .answer(Trace::Peer(Query::TileX), 9, 3)
        .answer(Trace::Peer(Query::TileY), 9, 4);
    face_target(&mut h, 1, 9);
    assert!(h.ops().contains(&Trace::Other(EE_UNITS_CUM_SET_YPR)));
    assert!(!h.ops().contains(&Trace::Other(EE_UNITS_CUM_TOP_POINT_OF)));
    // a modelled target: its top point scaled in x and y
    let mut h = Mock::default()
        .answer(Trace::Other(EE_UNITS_CUM_TOP_POINT_OF), 9, 1)
        .float(Trace::Other(EE_UNITS_CUM_TOP_POINT_OF), [1.0, 2.0, 3.0, 0.0])
        .answer(Trace::Peer(Query::ComplexScale), 9, i64::from(2.0f32.to_bits()));
    face_target(&mut h, 1, 9);
    assert_eq!(h.asked(Trace::Other(EE_UNITS_CUM_APPLY_OF)).4, [2.0, 4.0, 3.0, 0.0]);
    assert!(!h.ops().contains(&Trace::Other(EE_UNITS_CUM_POSITION_OF)));
}

#[test]
fn placing_on_the_ground() {
    let mut h = Mock::default()
        .float(Trace::Other(EE_UNITS_CUM_VECTOR_OUT), [0.0, 1.0, 0.0, 0.0])
        .answer(Trace::Read(Query::Class(ClassField::Rolls)), 0, 1)
        .float(Trace::Other(EE_UNITS_CUM_TERRAIN_ROLL), [0.25, 0.0, 0.0, 0.0]);
    place_on_ground(&mut h, 1, [1.0, 2.0, 3.0]);
    assert_eq!(h.asked(Trace::Other(EE_UNITS_CUM_GROUND_POINT)).4, [1.0, 2.0, 3.0, 0.0]);
    assert_eq!(h.asked(Trace::Other(EE_UNITS_CUM_SET_YPR)).4, [um_arctan2(-0.0, 1.0), 0.0, 0.25, 0.0]);
    assert!(!h.ops().contains(&Trace::Other(EE_UNITS_CUM_TERRAIN_PITCH)));
    assert_eq!(*h.ops().last().unwrap(), Trace::Other(EE_UNITS_CUM_SET_LOCATION));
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

use super::*;
use crate::units::{
    ghost_body::tests::{nth, Mock},
    obj_fields::GhostObj,
};
use ee_data::known;

#[test]
fn an_airport_brings_three_runways() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default();
    create(&mut h, known::unit::B_AIRPORT, Some(PlayerHandle::fixture(9)), 0.5, false, sim_world);
    assert_eq!(h.count(), 4);
    let mut expected = GhostObj::default();
    expected.yaw(0.5);
    for (i, (c, o)) in h.records.iter().enumerate() {
        assert_eq!(c.kind, if i == 0 { known::unit::B_AIRPORT } else { known::unit::B_AIRPORT_RUNWAY });
        assert_eq!(o.transformation, expected.transformation);
    }
}

#[test]
fn a_granary_brings_its_farms_and_robotic_pieces_turn() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default();
    create(&mut h, known::unit::B_GRANARY, Some(PlayerHandle::fixture(9)), 0.5, false, sim_world);
    assert_eq!(h.count(), 9);
    assert_eq!(h.parts, [0, 1, 2, 3, 5, 6, 7, 8]);
    let mut expected = GhostObj::default();
    expected.yaw(WALL_ROTATIONS[2]);
    assert_eq!(h.records[5].1.transformation, expected.transformation);
    assert_eq!(h.records[5].1.fields.animation, ANIMATION_CORNER as i32);
    preview_placement(&mut h, sim_world);
    assert_eq!(h.placement(nth(3)).tile, crate::units::uu_tiles::slot_tile([10, 10], 2));
    create(&mut h, known::unit::B_GRANARY, Some(PlayerHandle::fixture(9)), 0.5, true, sim_world);
    assert_eq!(h.count(), 1);
}

#[test]
fn a_gate_has_three_turned_parts() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default();
    create_gate(&mut h, 0.25, Some(UnitClassHandle::fixture(50)), Some(PlayerHandle::fixture(9)), sim_world);
    assert_eq!(h.turns, [(2, 0), (2, 2), (2, 4)]);
    assert_eq!(h.count(), 3);
}

#[test]
fn wall_ghosts_stand_on_the_ground_of_their_tiles() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default();
    build_wall_ghosts(
        &mut h,
        &[[3, 4], [-1, 7]],
        &[2, 6],
        TechnologyId::new(12),
        Some(PlayerHandle::fixture(9)),
        0.,
        sim_world,
    );
    assert_eq!(h.corners, [2, 6]);
    assert!(h.changed);
    assert_eq!(h.placement(nth(1)).position(), [3.5, 4.5, 3.]);
    assert_eq!(h.placement(nth(2)).position(), [-0.5, 7.5, 0.]);
    assert!(h.placement(nth(1)).placeable);
    assert!(!h.placement(nth(2)).placeable);
}

#[test]
fn nested_preview_keeps_each_wall_plan_intact() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock { nested: Some(Box::default()), ..Default::default() };
    build_wall_ghosts(
        &mut h,
        &[[1, 2], [3, 4]],
        &[0, 6],
        TechnologyId::new(12),
        Some(PlayerHandle::fixture(9)),
        0.,
        sim_world,
    );
    let inner = h.nested.as_ref().unwrap();
    assert_eq!(inner.placement(nth(1)).tile, [77, 88]);
    assert_eq!(inner.corners, [5]);
    assert_eq!(h.placement(nth(1)).tile, [1, 2]);
    assert_eq!(h.placement(nth(2)).tile, [3, 4]);
    assert_eq!(h.corners, [0, 6]);
}

#[test]
fn a_preview_whose_class_is_missing_makes_no_ghost() {
    let sim_world = &mut crate::World::new();
    let player = Some(PlayerHandle::fixture(9));
    let mut h = Mock::default();
    // The mock knows no class 0.
    create(&mut h, ClassId::new(0), player, 0.5, false, sim_world);
    assert_eq!((h.count(), h.edits, h.changed), (0, 0, false));
    create_gate(&mut h, 0.25, None, player, sim_world);
    assert_eq!((h.count(), h.edits, h.turns.len()), (0, 0, 0));
    build_wall_ghosts(&mut h, &[[4, 5], [5, 5]], &[1, 2], TechnologyId::new(0), player, 0., sim_world);
    assert_eq!((h.count(), h.edits, h.corners.len()), (0, 0, 0));
    // The ghosts of the preview before are gone all the same.
    create(&mut h, ClassId::new(7), player, 0.5, false, sim_world);
    assert_eq!(h.count(), 1);
    create(&mut h, ClassId::new(0), player, 0.5, false, sim_world);
    assert_eq!(h.count(), 0);
}

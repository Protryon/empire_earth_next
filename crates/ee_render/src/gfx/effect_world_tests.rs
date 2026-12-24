//! effect_world.rs' tests: a missing map, a gate's posts, the clock an effect is stepped with.

use super::*;
use ee_base::math::types::{GeTransformation, GeVector};

fn set_position(t: &mut GeTransformation, x: f32, y: f32, z: f32) {
    (t.m[0][3], t.m[1][3], t.m[2][3]) = (x, y, z);
}

#[test]
fn a_missing_map_has_no_visibility_even_at_the_origin() {
    let world = ee_sim::World::new();
    assert_eq!(tile_seen([0, 0], &world), None);
    assert_eq!(tile_seen([-1, 0], &world), None);
}

#[test]
fn a_wall_reads_both_gate_posts_in_its_issuing_world() {
    let mut world = ee_sim::World::new();
    let source = {
        let id = ee_sim::ids::ClassId::new(1);
        let mut class = ee_sim::world::UnitClass::new();
        class.fields.category = EEUnitCategory::kUnitCategoryGate;
        world.unit_classes_mut().insert(id, class);
        let links = [1, 2, 3, 4, 5].map(|x| {
            let mut unit = Box::new(ee_sim::world::Unit::new(true));
            unit.rts.object_kind.value = ee_sim::units::kinds::EE_OBJECT_COMPLEX_UNIT;
            unit.unit.unit_class = Some(id);
            set_position(&mut unit.physical_model.location, x as f32, 8., 2.);
            world.units_mut().insert(unit, false)
        });
        for pair in links.windows(2) {
            world.units_mut().get_mut(pair[0].0).unwrap().complex.next_part = Some(pair[1].0);
            world.units_mut().get_mut(pair[1].0).unwrap().complex.previous_part = Some(pair[0].0);
        }
        world.units_mut().get_mut(links[1].0).unwrap().unit.complex_unit = Some(links[0].0);
        links[1].0
    };
    assert_eq!(
        gate_posts(world.units().get(source).unwrap(), &world),
        Some((Ge3DPoint::new(4., 8., 2.), Ge3DPoint::new(5., 8., 2.)))
    );
}

#[test]
fn admitted_effect_time_is_independent_of_later_creation_and_both_display_rates() {
    use ee_sim::units::physics_save::EeUnitsPhysicsSaved;
    let mut world = ee_sim::World::new();
    world.install_legacy_physics(EeUnitsPhysicsSaved {
        game_time: -1,
        game_clock: 50.25,
        tick_seconds: 0.125,
        ..Default::default()
    });
    assert_eq!(world.effect_tick().speed, 1.);
    world.shared.clock.set_timer_seconds(1.5);
    let admitted = world.effect_tick();
    world.shared.clock.set_timer_seconds(2.);
    world.install_legacy_physics(EeUnitsPhysicsSaved {
        game_time: 201,
        game_clock: 201.5,
        tick_seconds: 0.25,
        ..Default::default()
    });
    let now = world.effect_tick();
    let wind = Ge3DPoint::new(1., 2., 3.);
    let mut show = |timing, viewer, wind: Ge3DPoint, speed| {
        world.world_record.current_player = viewer;
        world.world_record.wind_direction = GeVector { x: wind.x, y: wind.y, z: wind.z };
        world.rts_record.game_speed = speed;
        shown(timing, &world)
    };
    let [two, three] = [2, 3].map(ee_sim::ids::PlayerId::new);
    let frame = show(admitted, 2, wind, 1.25);
    let created = show(now, 3, Ge3DPoint::default(), 1.);
    assert_eq!((created.speed, created.world_speed), (2., 1.));
    assert_eq!((frame.game_time, frame.game_time_bits, frame.game_clock), (-1, u32::MAX, 50.25));
    assert_eq!(
        (frame.tick_seconds, frame.viewer, frame.wind, frame.speed, frame.world_speed),
        (0.125, two, wind, 1.5, 1.25)
    );
    assert_eq!(
        (created.game_time, created.game_clock, created.tick_seconds, created.viewer),
        (201, 201.5, 0.25, three)
    );
}

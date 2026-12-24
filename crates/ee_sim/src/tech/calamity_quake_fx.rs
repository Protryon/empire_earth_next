//! Earthquake source travel, radial cracks and camera timing. The camera
//! projection affects presentation only and never controls a random draw.

use super::calamity_record::{DisasterStep, OrderMedia, OrderObservation};
use crate::world::graphic_effects::GraphicEffectId;
use crate::{
    units::rec::UnitKey,
    world::{
        effects::{EffectPlace, EffectRequest},
        outputs::MediaRequest,
    },
};
use ee_base::math::types::{Ge3DPoint, GeRectangle, GeTransformation, GeVector};
use std::f32::consts::{PI, TAU};

fn set_area(step: &mut DisasterStep<'_>, sim_world: &mut crate::World) {
    let at = step.links.mTargetLocation;
    let radius = step.class.radius;
    step.links.mRectangle =
        GeRectangle { bottom: at.y + radius, left: at.x - radius, right: at.x + radius, top: at.y - radius };
    step.commit(sim_world);
}

/// A point-pair effect always admits a zero result, including detail
/// rejection. A missing renderer or a media load error must not change the
/// source travel time or the number of cracks.
pub(super) fn launch(
    world: &mut crate::World,
    links: &super::calamity_record::EeCalamityLinks,
    graphic_effect: Option<GraphicEffectId>,
) -> Option<Ge3DPoint> {
    let (_, unit) = UnitKey::ComplexOf(links.mCasterUnit).resolve(world)?;
    let t = &unit.physical_model.location;
    let from = Ge3DPoint::new(t.x(), t.y(), t.z());
    if graphic_effect.is_some() {
        let to = links.mTargetLocation;
        world.emit_effect(EffectRequest { graphic_effect, place: EffectPlace::Between { from, to } });
    }
    Some(from)
}

/// The source graphic may retire the caster. Use the sampled point even
/// then, and only publish the travel time after delivery.
pub(super) fn travel(step: &mut DisasterStep<'_>, from: Option<Ge3DPoint>, sim_world: &mut crate::World) {
    if step.links.mCasterUnit.is_none() {
        step.fields.mFloatPlaceHolder2 = 0.;
        return;
    }
    set_area(step, sim_world);
    if let Some(from) = from {
        step.fields.mFloatPlaceHolder2 = from.distance_to(step.links.mTargetLocation) / step.class.quake_source_speed;
    }
}

pub(super) fn cracks(step: &mut DisasterStep<'_>, sim_world: &mut crate::World) {
    if step.capture {
        OrderObservation::Cracks.emit(step.owner, sim_world);
    }
    set_area(step, sim_world);
    let from = step.links.mTargetLocation;
    let count = step.class.crack_count;
    let spacing = TAU / count as f32;
    let graphic_effect = step.class.effects[0];
    let mut transform = GeTransformation::IDENTITY;
    // Each angle rotates the previous transform. Keep the radial draw
    // before the angular one, and deliver the crack before the next pair.
    for _ in 0..count {
        let radius = sim_world.draw() - 0.5 + step.class.radius;
        let yaw = (sim_world.draw() * 0.5 - 0.25) * spacing + spacing;
        transform.rotate(yaw, 0., 0.);
        let offset = transform.apply_vector(GeVector::new(0., radius, 0.));
        let to = Ge3DPoint::new(from.x + offset.x, offset.y + from.y, 0.);
        if graphic_effect.is_some() {
            MediaRequest::effect(EffectRequest { graphic_effect, place: EffectPlace::Between { from, to } })
                .submit(step.owner, sim_world);
        }
    }
}

pub(super) fn camera(step: &mut DisasterStep<'_>, seconds: f32, sim_world: &mut crate::World) {
    let class = step.class;
    let (volume, minimum) = if step.fields.mBoolPlaceHolder1 {
        (class.quake_quake_volume, class.quake_quake_minimum_factor)
    } else {
        (class.quake_volume, class.quake_minimum_factor)
    };
    // Cross at most one interval per update. The draw precedes both
    // visibility and the local player's once-per-update shake guard.
    let mut timer = step.fields.mFloatPlaceHolder1 + seconds;
    let shake = if timer > class.quake_shake_interval {
        timer -= class.quake_shake_interval;
        let value = sim_world.draw();
        if step.capture {
            OrderObservation::RandomGenerate(value).emit(step.owner, sim_world);
        }
        Some([value * TAU - PI, class.quake_shake as f32 * seconds])
    } else {
        None
    };
    OrderMedia::QuakeCamera { handle: step.handle, volume, minimum, falloff: class.quake_falloff, shake }
        .emit(step.owner, sim_world);
    step.fields.mFloatPlaceHolder1 = timer;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        tech::calamity_class::ClassSnapshot,
        world::{
            game_hooks::{Access, GameWorld, LocalHost, WorldStore},
            heads::CalamityHead,
            outputs::Output,
            Unit,
        },
        World,
    };
    use std::sync::Mutex;

    struct Scene {
        store: WorldStore,
        outputs: Mutex<Vec<Output>>,
    }

    impl GameWorld for Scene {
        fn access(&self, _: &'static std::panic::Location<'static>) -> Access<'_> {
            Access::Connected(self)
        }
    }

    impl LocalHost for Scene {
        fn store(&self) -> &WorldStore {
            &self.store
        }
        fn deliver(&self, batch: Vec<Output>) {
            self.outputs.lock().unwrap().extend(batch);
        }
    }

    fn source(step: &mut DisasterStep<'_>, sim_world: &mut crate::World) {
        let from = step.owner.update(|world| launch(world, &step.links, step.class.effects[1]));
        travel(step, from, sim_world);
    }

    fn beam(graphic_effect: Option<GraphicEffectId>, from: Ge3DPoint, to: Ge3DPoint) -> Output {
        Output::Effect {
            request: EffectRequest { graphic_effect, place: EffectPlace::Between { from, to } },
            reserved: None,
        }
    }

    #[test]
    fn standalone_source_uses_complex_part_and_three_dimensional_distance() {
        let sim_world = &mut crate::World::new();
        let mut world = World::new();
        let mut head = Box::new(Unit::new(true));
        head.physical_model.location.m[0][3] = 4.;
        head.physical_model.location.m[1][3] = 5.;
        head.physical_model.location.m[2][3] = 6.;
        let (id, _) = world.units_mut().insert_unit(head, false);
        let mut part = Box::new(Unit::new(false));
        part.unit.mComplexUnit = Some(id);
        let (_, caster) = world.units_mut().insert_unit(part, false);
        let store = WorldStore::new(world);
        let class = ClassSnapshot {
            effects: [11, 12, 0, 0].map(GraphicEffectId::from_handle),
            radius: 3.,
            quake_source_speed: 2.,
            ..Default::default()
        };
        let mut links = CalamityHead::empty().links;
        links.mCasterUnit = Some(caster);
        let to = Ge3DPoint::new(7., 5., 2.);
        links.mTargetLocation = to;
        let mut step = DisasterStep::fixture(&store, &class, links);
        source(&mut step, sim_world);
        assert_eq!(step.fields.mFloatPlaceHolder2, 2.5);
        assert_eq!(step.links.mRectangle, GeRectangle { left: 4., right: 10., top: 2., bottom: 8. });
        assert_eq!(
            store.update(World::take_outputs).unwrap(),
            [beam(GraphicEffectId::from_handle(12), Ge3DPoint::new(4., 5., 6.), to)]
        );
        step.links.mCasterUnit = None;
        source(&mut step, sim_world);
        assert_eq!(step.fields.mFloatPlaceHolder2, 0.);
        assert!(store.update(World::take_outputs).is_none());
    }

    #[test]
    fn source_graphic_can_remove_the_caster_before_travel_time_is_committed() {
        let sim_world = &mut crate::World::new();
        struct Retire {
            store: WorldStore,
            key: crate::ids::UnitId,
        }
        impl GameWorld for Retire {
            fn access(&self, _: &'static std::panic::Location<'static>) -> Access<'_> {
                Access::Connected(self)
            }
        }
        impl LocalHost for Retire {
            fn store(&self) -> &WorldStore {
                &self.store
            }
            fn deliver_in(&self, batch: Vec<Output>, sim_world: &mut crate::World) {
                assert_eq!(
                    batch,
                    [beam(GraphicEffectId::from_handle(12), Ge3DPoint::default(), Ge3DPoint::new(0., 6., 8.))]
                );
                {
                    let world = &mut *sim_world;
                    {
                        world.units_mut().remove(self.key).unwrap();
                    }
                };
            }
        }
        let mut world = World::new();
        let (key, caster) = world.units_mut().insert_unit(Box::new(Unit::new(true)), false);
        let unit = world.units_mut().get_mut(key).unwrap();
        unit.unit.mComplexUnit = Some(key);
        crate::units::pm::set_position(&mut unit.physical_model.location, Ge3DPoint::default());
        let scene = Retire { store: WorldStore::new(world), key };
        let class = ClassSnapshot {
            effects: [0, 12, 0, 0].map(GraphicEffectId::from_handle),
            quake_source_speed: 2.,
            ..Default::default()
        };
        let mut links = CalamityHead::empty().links;
        links.mCasterUnit = Some(caster);
        links.mTargetLocation = Ge3DPoint::new(0., 6., 8.);
        let mut step = DisasterStep::fixture(&scene, &class, links);
        source(&mut step, sim_world);
        assert_eq!(step.fields.mFloatPlaceHolder2, 5.);
        assert!(scene.store.inspect(|world| world.units().get(key).is_none()));
    }

    #[test]
    fn absent_graphics_and_camera_do_not_suppress_draws() {
        let sim_world = &mut crate::World::new();
        let store = WorldStore::new(World::new());
        let class = ClassSnapshot { crack_count: 3, quake_shake_interval: 0.5, ..Default::default() };
        let mut step = DisasterStep::fixture(&store, &class, CalamityHead::empty().links);
        let mut random = ee_base::random::RandomStream::default();
        random.set_seed(17);
        sim_world.restore_gameplay_seed(17);
        cracks(&mut step, sim_world);
        camera(&mut step, 1., sim_world);
        for _ in 0..7 {
            random.generate();
        }
        assert_eq!(sim_world.gameplay_seed(), random.seed());
        assert!(store.update(World::take_outputs).is_none());
    }

    #[test]
    fn cracks_consume_two_draws_each_then_shake_crosses_only_one_interval() {
        let sim_world = &mut crate::World::new();
        let scene = Scene { store: WorldStore::new(World::new()), outputs: Default::default() };
        let class = ClassSnapshot {
            effects: [15, 0, 0, 0].map(GraphicEffectId::from_handle),
            radius: 4.,
            crack_count: 2,
            quake_shake_interval: 0.5,
            quake_shake: 3,
            quake_volume: 0.25,
            quake_minimum_factor: 0.1,
            quake_quake_volume: 2.,
            quake_quake_minimum_factor: 0.2,
            quake_falloff: 0.5,
            ..Default::default()
        };
        let from = Ge3DPoint::new(8., 6., 1.);
        let mut links = CalamityHead::empty().links;
        links.mTargetLocation = from;
        let mut step = DisasterStep::fixture(&scene, &class, links);
        step.capture = true;
        sim_world.restore_gameplay_seed(361);
        let mut random = ee_base::random::RandomStream::default();
        random.set_seed(361);
        camera(&mut step, 0.5, sim_world);
        assert_eq!(sim_world.gameplay_seed(), 361);
        cracks(&mut step, sim_world);
        step.fields.mBoolPlaceHolder1 = true;
        camera(&mut step, 1., sim_world);
        assert_eq!(step.fields.mFloatPlaceHolder1, 1.);
        let mut rotation = GeTransformation::IDENTITY;
        let mut crack = || {
            let radius = random.generate() - 0.5 + 4.;
            rotation.rotate((random.generate() * 0.5 - 0.25) * PI + PI, 0., 0.);
            let d = rotation.apply_vector(GeVector::new(0., radius, 0.));
            beam(GraphicEffectId::from_handle(15), from, Ge3DPoint::new(from.x + d.x, from.y + d.y, 0.))
        };
        let first = crack();
        let second = crack();
        let value = random.generate();
        assert_eq!(sim_world.gameplay_seed(), random.seed());
        let camera_output = |volume, minimum, shake| {
            Output::OrderMedia(OrderMedia::QuakeCamera { handle: step.handle, volume, minimum, falloff: 0.5, shake })
        };
        assert_eq!(
            *scene.outputs.lock().unwrap(),
            [
                camera_output(0.25, 0.1, None),
                Output::ObserveOrder(OrderObservation::Cracks),
                first,
                second,
                Output::ObserveOrder(OrderObservation::RandomGenerate(value)),
                camera_output(2., 0.2, Some([value * TAU - PI, 3.])),
            ]
        );
    }
}

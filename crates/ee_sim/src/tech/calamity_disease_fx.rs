//! Contagion visuals. Keep random draws, logical handles and observations
//! in cast order even when no renderer consumes the effects.

use super::{
    calamity_record::{InfectionStep, OrderObservation},
    calamity_spread::leprosy_tiles,
};
use crate::{
    units::{
        rec::{self, UnitKey},
        unit_geom,
    },
    world::{
        effects::{EffectPlace, EffectRequest},
        outputs::MediaRequest,
        Map,
    },
    World,
};
use ee_base::math::{types::Ge3DPoint, um::floor};

pub(super) fn fire(step: &InfectionStep<'_>) {
    let graphic_effect = step.class.effects[0];
    let unit = step.links.mTargetUnit as u64;
    if unit != 0 && graphic_effect != 0 {
        let place = EffectPlace::Unit { unit, keeps_unit: false, tag_point: 0, goal_index: 0 };
        MediaRequest::effect(EffectRequest { graphic_effect, place }).submit(step.owner);
    }
}

pub(super) fn plague(step: &InfectionStep<'_>) {
    let graphic_effect = step.class.effects[0];
    let from = step.links.mCasterUnit as u64;
    let to = step.links.mTargetUnit as u64;
    if from == 0 || graphic_effect == 0 {
        return;
    }
    step.owner.update(|world| {
        let kind = world.shared.graphic_effects.read(graphic_effect as usize, |row| row.fields.mKind);
        let place = match kind {
            Some(0x23) => {
                // Disease samples positions now. The tracer follows both units.
                let position = |unit: u64| {
                    let [x, y, z] = unit_geom::geometry_in(world, unit, |_, view| Some(unit_geom::position(view)))
                        .unwrap_or_default();
                    Ge3DPoint::new(x, y, z)
                };
                EffectPlace::Between { from: position(from), to: position(to) }
            }
            Some(0x40) => EffectPlace::BetweenUnits { from, to },
            _ => return,
        };
        world.emit_effect(EffectRequest { graphic_effect, place });
    });
}

fn map(world: &World) -> Option<&Map> {
    rec::MapSource::Published.select(world).or_else(|| world.map())
}

pub(super) fn leprosy(step: &InfectionStep<'_>) {
    scatter(step, leprosy_tiles(step));
}

fn scatter(step: &InfectionStep<'_>, tiles: Vec<[i32; 2]>) {
    let caster = UnitKey::ComplexOf(step.links.mCasterUnit as u64);
    let from = rec::with_world_unit_in(step.owner, caster, |_, _, unit| {
        let m = &unit.physical_model.location.m;
        Ge3DPoint::new(m[0][3], m[1][3], m[2][3])
    })
    .unwrap_or(step.links.mTargetLocation);
    let graphic_effect = step.class.effects[0];
    for [tx, ty] in tiles {
        // Effect setup may run between tiles. Consume both draws even if
        // the graphic is absent, preserving single-precision rounding.
        step.owner.update(|world| {
            let random = &world.shared.random;
            let x = tx as f32 + (random.generate() - 0.5) + 0.5;
            let y = ty as f32 + (random.generate() - 0.5) + 0.5;
            let z = map(world).and_then(|m| m.tile(i64::from(tx), i64::from(ty))).map_or(0., |tile| tile.height());
            if graphic_effect != 0 {
                let place = EffectPlace::Between { from, to: Ge3DPoint::new(x, y, z) };
                world.emit_effect(EffectRequest { graphic_effect, place });
            }
        });
    }
}

fn caster_effect(step: &InfectionStep<'_>, ground: bool) -> Option<(Ge3DPoint, u32)> {
    let unit = step.links.mCasterUnit as u64;
    let graphic_effect = step.class.effects[0];
    if unit == 0 || graphic_effect == 0 {
        return None;
    }
    let mut at = step.links.mTargetLocation;
    if ground {
        at.z = step.owner.inspect(|world| {
            let Some(map) = map(world) else { return 0. };
            let tile = map.tile(i64::from(floor(at.x)), i64::from(floor(at.y)));
            if tile.is_some_and(|tile| matches!(tile.terrain_type(), 1 | 10)) {
                0.
            } else {
                map.terrain.mesh_z(at.x, at.y)
            }
        });
    }
    if step.capture {
        OrderObservation::StartPoint(at).emit(step.owner);
    }
    let place = EffectPlace::UnitToPoint { unit, at, goal_index: 0 };
    let handle = step.owner.update(|world| world.create_effect(EffectRequest { graphic_effect, place }).handle.0);
    Some((at, handle))
}

pub(super) fn area(step: &InfectionStep<'_>) -> Option<u32> {
    caster_effect(step, true).map(|(_, handle)| handle)
}

/// Extra damage and mind control allocate a launch handle too, but keep
/// only the sound position. Without a launch they play at the origin.
pub(super) fn launch(step: &InfectionStep<'_>) -> Ge3DPoint {
    caster_effect(step, false).map(|(at, _)| at).unwrap_or_default()
}

pub(super) fn placed(step: &InfectionStep<'_>) -> Option<u32> {
    let graphic_effect = step.class.effects[1];
    if graphic_effect == 0 {
        return None;
    }
    let mut at = step.links.mTargetLocation;
    let effect = step.owner.update(|world| {
        at.z = map(world).map_or(0., |map| map.terrain.mesh_z(at.x, at.y)) + 0.05;
        let place = EffectPlace::Placed { at };
        world.create_effect(EffectRequest { graphic_effect, place }).handle.0
    });
    if step.capture {
        OrderObservation::PlacedEffect { effect, at }.emit(step.owner);
    }
    Some(effect)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        tech::calamity_class::ClassSnapshot,
        world::{
            effects::EffectHandle,
            game_hooks::{Access, GameWorld, OutputBatch, OutputSink, WorldStore},
            heads::CalamityHead,
            outputs::Output,
            Unit,
        },
    };
    use std::sync::Mutex;

    struct Scene {
        store: WorldStore,
        outputs: Mutex<Vec<Output>>,
    }

    impl GameWorld for Scene {
        fn access(&self, _: &'static std::panic::Location<'static>) -> Access<'_> {
            Access::Connected { store: &self.store, sink: self }
        }
    }

    impl OutputSink for Scene {
        fn deliver(&self, batch: OutputBatch<'_>) {
            for output in batch.into_records() {
                if let Output::Effect { request: EffectRequest { place: EffectPlace::Between { .. }, .. }, .. } =
                    &output
                {
                    self.store.shared().random.generate();
                }
                self.outputs.lock().unwrap().push(output);
            }
        }
    }

    fn terrain() -> World {
        let mut world = World::new();
        let mut map = Box::new(Map::new(1.));
        map.rts.mSize = 8;
        map.reserve_tiles(1);
        map.reset_grid(64);
        let (slot, _) = map.take_next_tile(3.25).unwrap();
        map.set_grid_slot(2, 2, Some(slot));
        map.tile_mut(2, 2).unwrap().set_terrain_type(10);
        map.terrain.create_flat_mesh(8, 8);
        for x in 2..=3 {
            for y in 2..=3 {
                map.terrain.set_z(x, y, 4.);
            }
        }
        world.install_map(map);
        world
    }

    #[test]
    fn launch_and_delayed_placement_reserve_in_order_and_observe_different_heights() {
        let mut world = terrain();
        let graphic = |kind| {
            world
                .shared
                .graphic_effects
                .fixture(ee_data::tables::EeDataGraphicEffectFields { mKind: kind, ..Default::default() }, 0)
                as u64
        };
        let class = ClassSnapshot { effects: [graphic(0x14), graphic(2), 0, 0], ..Default::default() };
        let (id, unit) = world.units_mut().insert(Box::new(Unit::new(true)), false);
        let caster = world.units_mut().get_mut(id).unwrap();
        caster.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        caster.unit.mComplexUnit = Some(id);
        let scene = Scene { store: WorldStore::new(world), outputs: Default::default() };
        let mut links = CalamityHead::empty().links;
        links.mCasterUnit = unit as usize;
        let target = Ge3DPoint::new(2.5, 2.5, 8.);
        links.mTargetLocation = target;
        let mut step = InfectionStep::fixture(&scene, &class, links);
        step.capture = true;
        assert_eq!(area(&step), Some(1));
        assert_eq!(launch(&step), target);
        assert_eq!(placed(&step), Some(3));
        let sea = Ge3DPoint { z: 0., ..target };
        let ground = Ge3DPoint { z: 4.05, ..target };
        let shot = |at, handle| Output::Effect {
            request: EffectRequest {
                graphic_effect: class.effects[0],
                place: EffectPlace::UnitToPoint { unit, at, goal_index: 0 },
            },
            reserved: Some(EffectHandle(handle)),
        };
        assert_eq!(
            *scene.outputs.lock().unwrap(),
            [
                Output::ObserveOrder(OrderObservation::StartPoint(sea)),
                shot(sea, 1),
                Output::ObserveOrder(OrderObservation::StartPoint(target)),
                shot(target, 2),
                Output::Effect {
                    request: EffectRequest {
                        graphic_effect: class.effects[1],
                        place: EffectPlace::Placed { at: ground }
                    },
                    reserved: Some(EffectHandle(3))
                },
                Output::ObserveOrder(OrderObservation::PlacedEffect { effect: 3, at: ground }),
            ]
        );
        step.links.mCasterUnit = 0;
        assert_eq!(area(&step), None);
        assert_eq!(launch(&step), Ge3DPoint::default());
    }

    #[test]
    fn scatter_without_a_caster_interleaves_draws_with_each_tile_effect() {
        let scene = Scene { store: WorldStore::new(terrain()), outputs: Default::default() };
        let class = ClassSnapshot { effects: [19, 0, 0, 0], ..Default::default() };
        let mut links = CalamityHead::empty().links;
        let from = Ge3DPoint::new(3., 4., 5.);
        links.mTargetLocation = from;
        let step = InfectionStep::fixture(&scene, &class, links);
        let random = ee_base::random::RandomStream::default();
        random.set_seed(82);
        scene.store.shared().random.set_seed(82);
        scatter(&step, vec![[2, 2], [2, 2]]);
        let expected = || {
            let x = 2. + (random.generate() - 0.5) + 0.5;
            let y = 2. + (random.generate() - 0.5) + 0.5;
            random.generate();
            let place = EffectPlace::Between { from, to: Ge3DPoint::new(x, y, 3.25) };
            Output::Effect { request: EffectRequest { graphic_effect: 19, place }, reserved: None }
        };
        assert_eq!(*scene.outputs.lock().unwrap(), [expected(), expected()]);
        assert_eq!(scene.store.shared().random.seed(), random.seed());
    }

    #[test]
    fn fire_attaches_to_the_target_and_plague_distinguishes_beams_from_fixed_endpoints() {
        let mut world = World::new();
        let graphic = |kind| {
            world
                .shared
                .graphic_effects
                .fixture(ee_data::tables::EeDataGraphicEffectFields { mKind: kind, ..Default::default() }, 0)
                as u64
        };
        let disease = ClassSnapshot { effects: [graphic(0x23), 0, 0, 0], ..Default::default() };
        let beam = ClassSnapshot { effects: [graphic(0x40), 0, 0, 0], ..Default::default() };
        let mut unit = |x| {
            let mut head = Box::new(Unit::new(true));
            head.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
            head.physical_model.location.m[0][3] = x;
            let (id, handle) = world.units_mut().insert(head, false);
            world.units_mut().get_mut(id).unwrap().unit.mComplexUnit = Some(id);
            handle
        };
        let from = unit(1.);
        let to = unit(4.);
        let scene = Scene { store: WorldStore::new(world), outputs: Default::default() };
        let mut links = CalamityHead::empty().links;
        links.mCasterUnit = from as usize;
        links.mTargetUnit = to as usize;
        let step = InfectionStep::fixture(&scene, &disease, links);
        fire(&step);
        plague(&step);
        plague(&InfectionStep::fixture(&scene, &beam, links));
        let output =
            |graphic_effect, place| Output::Effect { request: EffectRequest { graphic_effect, place }, reserved: None };
        assert_eq!(
            *scene.outputs.lock().unwrap(),
            [
                output(
                    disease.effects[0],
                    EffectPlace::Unit { unit: to, keeps_unit: false, tag_point: 0, goal_index: 0 }
                ),
                output(
                    disease.effects[0],
                    EffectPlace::Between { from: Ge3DPoint::new(1., 0., 0.), to: Ge3DPoint::new(4., 0., 0.) }
                ),
                output(beam.effects[0], EffectPlace::BetweenUnits { from, to }),
            ]
        );
    }
}

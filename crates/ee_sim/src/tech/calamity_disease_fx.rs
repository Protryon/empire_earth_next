//! Contagion visuals. Keep random draws, logical handles and observations
//! in cast order even when no renderer consumes the effects.

use super::{
    calamity_record::{InfectionStep, OrderObservation},
    calamity_spread::tiles,
    calamity_update::kind,
};
use crate::{
    units::{
        rec::{self, UnitKey},
        unit_geom,
    },
    world::{
        effects::{EffectPlace, EffectRequest},
        Map,
    },
    World,
};
use ee_base::math::{types::Ge3DPoint, um::floor};

/// Fire requires a live target even when the class has no graphic.
/// Plague can start without a caster, in which case it shows no beam.
pub(super) fn targeted(world: &mut World, step: &InfectionStep<'_>) -> bool {
    let graphic_effect = step.class.effects[0];
    let from = step.links.mCasterUnit as u64;
    let to = step.links.mTargetUnit as u64;
    let place = if step.class.kind == kind::FIRE {
        if rec::unit_in(world, to).is_none() {
            return false;
        }
        if graphic_effect == 0 {
            return true;
        }
        EffectPlace::Unit { unit: to, keeps_unit: false, tag_point: 0, goal_index: 0 }
    } else {
        if from == 0 || graphic_effect == 0 {
            return true;
        }
        let kind = world.shared.graphic_effects.read(graphic_effect as usize, |row| row.fields.mKind);
        match kind {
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
            _ => return true,
        }
    };
    world.emit_effect(EffectRequest { graphic_effect, place });
    true
}

fn map(world: &World) -> Option<&Map> {
    rec::MapSource::Published.select(world).or_else(|| world.map())
}

struct Scatter {
    from: Ge3DPoint,
    remaining: std::vec::IntoIter<[i32; 2]>,
}

impl Scatter {
    fn prepare(world: &World, step: &InfectionStep<'_>) -> Self {
        let remaining = tiles(world, step).into_iter();
        let caster = UnitKey::ComplexOf(step.links.mCasterUnit as u64);
        let from = caster.resolve(world).map_or(step.links.mTargetLocation, |(_, unit)| {
            let t = &unit.physical_model.location;
            Ge3DPoint::new(t.x(), t.y(), t.z())
        });
        Self { from, remaining }
    }

    fn advance(&mut self, world: &mut World, graphic_effect: u64) -> bool {
        let random = &world.shared.random;
        for [tx, ty] in self.remaining.by_ref() {
            // Consume both draws even with no graphic. Effect delivery may
            // change the next tile's height or consume more random draws.
            let x = tx as f32 + (random.generate() - 0.5) + 0.5;
            let y = ty as f32 + (random.generate() - 0.5) + 0.5;
            if graphic_effect != 0 {
                let z = map(world).and_then(|m| m.tile(i64::from(tx), i64::from(ty))).map_or(0., |tile| tile.height());
                let place = EffectPlace::Between { from: self.from, to: Ge3DPoint::new(x, y, z) };
                world.emit_effect(EffectRequest { graphic_effect, place });
                return !self.remaining.as_slice().is_empty();
            }
        }
        false
    }
}

pub(super) fn leprosy(step: &InfectionStep<'_>) {
    let mut scatter = None;
    while step.owner.update(|world| {
        let scatter = scatter.get_or_insert_with(|| Scatter::prepare(world, step));
        scatter.advance(world, step.class.effects[0])
    }) {}
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum AreaPhase {
    Launch,
    Impact,
}

fn launch_height(world: &World, at: Ge3DPoint) -> f32 {
    let Some(map) = map(world) else { return 0. };
    let tile = map.tile(i64::from(floor(at.x)), i64::from(floor(at.y)));
    if tile.is_some_and(|tile| matches!(tile.terrain_type(), 1 | 10)) {
        0.
    } else {
        map.terrain.mesh_z(at.x, at.y)
    }
}

/// Resolve terrain and reserve the effect in one borrow, except when the
/// launch observation must run between them. A launch without a graphic
/// leaves the handle unchanged, while a rejected graphic returns zero.
pub(super) fn area_effect(step: &InfectionStep<'_>, phase: AreaPhase) -> Option<(Ge3DPoint, u32)> {
    let unit = step.links.mCasterUnit as u64;
    let graphic_effect = match phase {
        AreaPhase::Launch if unit == 0 => return None,
        AreaPhase::Launch => step.class.effects[0],
        AreaPhase::Impact => step.class.effects[1],
    };
    if graphic_effect == 0 {
        return None;
    }
    let mut at = step.links.mTargetLocation;
    let ground = step.class.kind == kind::AREA_EFFECT;
    if phase == AreaPhase::Launch && step.capture {
        if ground {
            at.z = step.owner.inspect(|world| launch_height(world, at));
        }
        OrderObservation::StartPoint(at).emit(step.owner);
    }
    let effect = step.owner.update(|world| {
        let place = match phase {
            AreaPhase::Launch => {
                if ground && !step.capture {
                    at.z = launch_height(world, at);
                }
                EffectPlace::UnitToPoint { unit, at, goal_index: 0 }
            }
            AreaPhase::Impact => {
                at.z = map(world).map_or(0., |map| map.terrain.mesh_z(at.x, at.y)) + 0.05;
                EffectPlace::Placed { at }
            }
        };
        world.create_effect(EffectRequest { graphic_effect, place }).handle.0
    });
    if phase == AreaPhase::Impact && step.capture {
        OrderObservation::PlacedEffect { effect, at }.emit(step.owner);
    }
    Some((at, effect))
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
                    self.store.update(|world| {
                        if let Some(tile) = world.map_mut().and_then(|map| map.tile_mut(3, 4)) {
                            tile.set_height(6.5);
                        }
                    });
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
        map.terrain.create_flat_mesh(4, 4);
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
        let class =
            ClassSnapshot { kind: kind::AREA_EFFECT, effects: [graphic(0x14), graphic(2), 0, 0], ..Default::default() };
        let staged = ClassSnapshot { kind: kind::AE_EXTRA_DAMAGE, ..class };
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
        assert_eq!(area_effect(&step, AreaPhase::Launch), Some((Ge3DPoint { z: 0., ..target }, 1)));
        step.class = &staged;
        assert_eq!(area_effect(&step, AreaPhase::Launch), Some((target, 2)));
        assert_eq!(area_effect(&step, AreaPhase::Impact), Some((Ge3DPoint { z: 4.05, ..target }, 3)));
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
        assert_eq!(area_effect(&step, AreaPhase::Launch), None);
        step.capture = false;
        step.class = &class;
        step.links.mCasterUnit = unit as usize;
        assert_eq!(area_effect(&step, AreaPhase::Launch), Some((sea, 4)));
    }

    #[test]
    fn scatter_without_a_caster_interleaves_draws_with_each_tile_effect() {
        use crate::world::{game_hooks::GameSession, view_tests::FakeWorld, WorldView};
        let mut header = FakeWorld::default();
        let mut world = World::new();
        let mut map = Box::new(Map::new(1.));
        map.rts.mSize = 8;
        map.reserve_tiles(2);
        map.reset_grid(64);
        for x in 2..=3 {
            let (slot, _) = map.take_next_tile(3.25).unwrap();
            map.set_grid_slot(x, 4, Some(slot));
        }
        header.rts.mMap = std::ptr::with_exposed_provenance_mut(world.install_map(map) as usize);
        GameSession::publish(&mut world, WorldView::fixture(&header).fixture_records());
        let scene = Scene { store: WorldStore::new(world), outputs: Default::default() };
        let class =
            ClassSnapshot { kind: kind::LEPROSY, radius_tiles: 1, effects: [19, 0, 0, 0], ..Default::default() };
        let mut links = CalamityHead::empty().links;
        let from = Ge3DPoint::new(3., 4., 5.);
        links.mTargetLocation = from;
        let step = InfectionStep::fixture(&scene, &class, links);
        let random = ee_base::random::RandomStream::default();
        random.set_seed(82);
        scene.store.shared().random.set_seed(82);
        leprosy(&step);
        let expected = |tx: f32, height| {
            let x = tx + (random.generate() - 0.5) + 0.5;
            let y = 4. + (random.generate() - 0.5) + 0.5;
            random.generate();
            let place = EffectPlace::Between { from, to: Ge3DPoint::new(x, y, height) };
            Output::Effect { request: EffectRequest { graphic_effect: 19, place }, reserved: None }
        };
        assert_eq!(*scene.outputs.lock().unwrap(), [expected(2., 3.25), expected(3., 6.5)]);
        assert_eq!(scene.store.shared().random.seed(), random.seed());

        let silent = ClassSnapshot { effects: [0; 4], ..class };
        leprosy(&InfectionStep::fixture(&scene, &silent, links));
        for _ in 0..4 {
            random.generate();
        }
        assert_eq!(scene.store.shared().random.seed(), random.seed());
        assert_eq!(scene.outputs.lock().unwrap().len(), 2);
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
        let disease = ClassSnapshot { kind: kind::PLAGUE, effects: [graphic(0x23), 0, 0, 0], ..Default::default() };
        let beam = ClassSnapshot { kind: kind::PLAGUE, effects: [graphic(0x40), 0, 0, 0], ..Default::default() };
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
        let fire = ClassSnapshot { kind: kind::FIRE, ..disease };
        let start = |class: &ClassSnapshot, links| {
            super::super::calamity_disease::start(&mut InfectionStep::fixture(&scene, class, links))
        };
        assert!(start(&fire, links));
        assert!(start(&disease, links));
        assert!(start(&beam, links));
        let silent = ClassSnapshot { kind: kind::FIRE, ..Default::default() };
        assert!(start(&silent, links));
        links.mTargetUnit = 0;
        assert!(!start(&silent, links));
        assert!(!start(&fire, links));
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

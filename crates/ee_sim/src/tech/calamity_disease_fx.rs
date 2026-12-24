//! Contagion visuals. Keep random draws, logical handles and observations
//! in cast order even when no renderer consumes the effects.

use super::{
    calamity_record::{OrderObservation, UnitSpell},
    calamity_spread::tiles,
};
use crate::game_ids::EECalamityEnum as Calamity;
#[cfg(test)]
use crate::ids::CalamityId;
#[cfg(test)]
use crate::world::game_hooks::GameWorld;
use crate::world::graphic_effects::GraphicEffectId;
use crate::{
    ids::UnitHandle,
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
fn targeted(world: &mut World, step: &UnitSpell<'_>) -> bool {
    let graphic_effect = step.class.effects[0];
    let from = step.links.caster_unit;
    let to = step.links.target_unit;
    let place = if step.class.kind == Some(Calamity::kCalamityFire) {
        let Some(to) = to.filter(|&to| rec::unit_in(world, to).is_some()) else { return false };
        if graphic_effect.is_none() {
            return true;
        }
        EffectPlace::Unit { unit: Some(to), keeps_unit: false, tag_point: 0, goal_index: 0 }
    } else {
        let Some(from) = from.filter(|_| graphic_effect.is_some()) else { return true };
        let kind = world.shared.graphic_effects.read(graphic_effect, |row| row.fields.kind);
        match kind {
            Some(0x23) => {
                // Disease samples positions now. The tracer follows both units.
                let position = |unit: Option<UnitHandle>| {
                    let [x, y, z] = unit_geom::geometry_in(world, unit, |_, view| Some(unit_geom::position(view)))
                        .unwrap_or_default();
                    Ge3DPoint::new(x, y, z)
                };
                EffectPlace::Between { from: position(Some(from)), to: position(to) }
            }
            Some(0x40) => EffectPlace::BetweenUnits { from: Some(from), to },
            _ => return true,
        }
    };
    world.emit_effect(EffectRequest { graphic_effect, place });
    true
}

fn map(world: &World) -> Option<&Map> {
    rec::MapSource::Published.select(world).or_else(|| world.map())
}

pub(super) enum Launch {
    Targeted(bool),
    Scatter(Scatter),
    Area(AreaLaunch),
}

impl Launch {
    pub(super) fn prepare(world: &mut World, step: &mut UnitSpell<'_>) -> Self {
        match step.class.kind {
            Some(Calamity::kCalamityFire | Calamity::kCalamityPlague) => return Self::Targeted(targeted(world, step)),
            Some(Calamity::kCalamityLeprosy | Calamity::kCalamityAEExtraDamage | Calamity::kCalamityAEMindControl) => {
                step.fields.int_place_holder1 = super::calamity_infection::install_empty(world, step);
                step.commit_in(world);
                if step.class.kind == Some(Calamity::kCalamityLeprosy) {
                    return Self::Scatter(Scatter::prepare(world, step));
                }
            }
            Some(Calamity::kCalamityAreaEffect) => {}
            _ => unreachable!("unexpected contagion class"),
        }
        Self::Area(AreaLaunch::prepare(world, step))
    }
}

pub(super) struct Scatter {
    from: Ge3DPoint,
    tiles: std::vec::IntoIter<[i32; 2]>,
    graphic_effect: Option<GraphicEffectId>,
}
impl Scatter {
    fn prepare(world: &World, step: &UnitSpell<'_>) -> Self {
        let tiles = tiles(world, step);
        let caster = UnitKey::ComplexOf(step.links.caster_unit);
        let from = caster.resolve(world).map_or(step.links.target_location, |(_, unit)| {
            let t = &unit.physical_model.location;
            Ge3DPoint::new(t.x(), t.y(), t.z())
        });
        Self { from, tiles: tiles.into_iter(), graphic_effect: step.class.effects[0] }
    }

    pub(super) fn exhausted(&self) -> bool {
        self.tiles.len() == 0
    }

    #[cfg(test)]
    pub(super) fn release(&mut self, owner: &dyn GameWorld) {
        while let Some(beam) = owner.update(|world| self.next_beam(world)) {
            owner.update(|world| beam.emit(world));
        }
    }
}

pub(super) struct Beam {
    tile: [i32; 2],
    point: [f32; 2],
    from: Ge3DPoint,
    graphic_effect: Option<GraphicEffectId>,
}

impl Scatter {
    /// Draws even when the spell has no graphic.
    pub(super) fn next_beam(&mut self, world: &mut World) -> Option<Beam> {
        for tile in self.tiles.by_ref() {
            let point = tile.map(|v| v as f32 + (world.draw() - 0.5) + 0.5);
            if self.graphic_effect.is_some() {
                return Some(Beam { tile, point, from: self.from, graphic_effect: self.graphic_effect });
            }
        }
        None
    }
}

impl Beam {
    /// Each pair of draws can reenter and change the destination height.
    pub(super) fn emit(self, world: &mut World) {
        let [tx, ty] = self.tile;
        let [x, y] = self.point;
        let z = map(world).and_then(|m| m.tile(i64::from(tx), i64::from(ty))).map_or(0., |tile| tile.height());
        let place = EffectPlace::Between { from: self.from, to: Ge3DPoint::new(x, y, z) };
        world.emit_effect(EffectRequest { graphic_effect: self.graphic_effect, place });
    }
}

fn launch_height(world: &World, at: Ge3DPoint) -> f32 {
    let Some(map) = map(world) else { return 0. };
    let tile = map.tile(i64::from(floor(at.x)), i64::from(floor(at.y)));
    if tile.is_some_and(|tile| tile.terrain_type().is_water()) {
        0.
    } else {
        map.terrain.mesh_z(at.x, at.y)
    }
}

type Placement = (Ge3DPoint, u32);

/// A launch point is frozen before CALT. Effect acceptance and handle
/// reservation must see the world after that observation has returned.
pub(super) enum AreaLaunch {
    Missing,
    Reserved(Placement),
    Observed { unit: UnitHandle, graphic: Option<GraphicEffectId>, at: Ge3DPoint },
}

impl AreaLaunch {
    fn prepare(world: &mut World, step: &UnitSpell<'_>) -> Self {
        let graphic = step.class.effects[0];
        let Some(unit) = step.links.caster_unit.filter(|_| graphic.is_some()) else { return Self::Missing };
        let mut at = step.links.target_location;
        if step.class.kind == Some(Calamity::kCalamityAreaEffect) {
            at.z = launch_height(world, at);
        }
        if step.capture {
            Self::Observed { unit, graphic, at }
        } else {
            Self::Reserved(place(world, graphic, at, Some(unit)))
        }
    }

    pub(super) fn observation(&self) -> Option<Ge3DPoint> {
        if let Self::Observed { at, .. } = self {
            Some(*at)
        } else {
            None
        }
    }

    pub(super) fn after_point(&mut self, world: &mut World) {
        let Self::Observed { unit, graphic, at } = *self else { unreachable!("area launch already resolved") };
        *self = Self::Reserved(place(world, graphic, at, Some(unit)));
    }

    pub(super) fn result(self) -> Option<Placement> {
        match self {
            Self::Missing => None,
            Self::Reserved(result) => Some(result),
            Self::Observed { .. } => unreachable!("point observation must precede admission"),
        }
    }

    #[cfg(test)]
    pub(super) fn observe(&mut self, owner: &dyn GameWorld, sim_world: &mut crate::World) {
        if let Some(at) = self.observation() {
            OrderObservation::StartPoint(at).emit(owner, sim_world);
            owner.update(|world| self.after_point(world));
        }
    }
}

fn place(
    world: &mut World,
    graphic_effect: Option<GraphicEffectId>,
    mut at: Ge3DPoint,
    source: Option<UnitHandle>,
) -> Placement {
    let place = if let Some(unit) = source {
        EffectPlace::UnitToPoint { unit: Some(unit), at, goal_index: 0 }
    } else {
        at.z = map(world).map_or(0., |map| map.terrain.mesh_z(at.x, at.y)) + 0.05;
        EffectPlace::Placed { at }
    };
    let effect = world.create_effect(EffectRequest { graphic_effect, place }).handle.0;
    (at, effect)
}

pub(super) fn impact_in(world: &mut World, step: &UnitSpell<'_>) -> Option<Placement> {
    let graphic = step.class.effects[1];
    graphic.is_some().then(|| place(world, graphic, step.links.target_location, None))
}

pub(super) fn publish_impact(step: &mut UnitSpell<'_>, (at, effect): Placement, sim_world: &mut crate::World) {
    if step.capture {
        OrderObservation::PlacedEffect { effect, at }.emit(step.owner, sim_world);
    }
    step.links.effect_handle.value = effect;
    step.commit(sim_world);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game_ids::TerrainType;
    use crate::ids::{CalamityClassHandle, CastHandle};
    use crate::{
        tech::calamity_class::ClassSnapshot,
        world::{
            effects::EffectHandle,
            game_hooks::{Access, GameWorld, LocalHost, WorldStore},
            heads::CalamityHead,
            outputs::Output,
            Unit,
        },
    };
    use std::sync::Mutex;

    fn launch(step: &UnitSpell<'_>, sim_world: &mut crate::World) -> Option<Placement> {
        let mut launch = step.owner.update(|world| AreaLaunch::prepare(world, step));
        launch.observe(step.owner, sim_world);
        launch.result()
    }

    fn leprosy(step: &UnitSpell<'_>) {
        step.owner.inspect(|world| Scatter::prepare(world, step)).release(step.owner);
    }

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
        fn deliver_in(&self, batch: Vec<Output>, sim_world: &mut crate::World) {
            for output in batch {
                if let Output::Effect { request: EffectRequest { place: EffectPlace::Between { .. }, .. }, .. } =
                    &output
                {
                    sim_world.draw();
                    {
                        let world = &mut *sim_world;
                        {
                            if let Some(tile) = world.map_mut().and_then(|map| map.tile_mut(3, 4)) {
                                tile.set_height(6.5);
                            }
                        }
                    };
                }
                self.outputs.lock().unwrap().push(output);
            }
        }
    }

    fn terrain() -> World {
        let mut world = World::new();
        let mut map = Box::new(Map::new(1.));
        map.rts.size = 8;
        map.reserve_tiles(1);
        map.reset_grid(64);
        let (slot, _) = map.take_next_tile(3.25).unwrap();
        map.set_grid_slot(2, 2, Some(slot));
        map.tile_mut(2, 2).unwrap().set_terrain_type(TerrainType::SHALLOW_WATER);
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
        let sim_world = &mut crate::World::new();
        let mut world = terrain();
        let graphic = |kind| {
            Some(
                world
                    .shared
                    .graphic_effects
                    .fixture(ee_data::tables::EeDataGraphicEffectFields { kind, ..Default::default() }, None),
            )
        };
        let class = ClassSnapshot {
            kind: Some(Calamity::kCalamityAreaEffect),
            effects: [graphic(0x14), graphic(2), None, None],
            ..Default::default()
        };
        let staged = ClassSnapshot { kind: Some(Calamity::kCalamityAEExtraDamage), ..class };
        let (id, unit) = world.units_mut().insert(Box::new(Unit::new(true)), false);
        let caster = world.units_mut().get_mut(id).unwrap();
        caster.rts.object_kind.value = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        caster.unit.complex_unit = Some(id);
        let scene = Scene { store: WorldStore::new(world), outputs: Default::default() };
        let mut links = CalamityHead::empty().links;
        links.caster_unit = Some(unit);
        let target = Ge3DPoint::new(2.5, 2.5, 8.);
        links.target_location = target;
        let mut step = UnitSpell::fixture(&scene, &class, links);
        step.capture = true;
        assert_eq!(launch(&step, sim_world), Some((Ge3DPoint { z: 0., ..target }, 1)));
        step.class = staged;
        assert_eq!(launch(&step, sim_world), Some((target, 2)));
        let impact = step.owner.update(|world| impact_in(world, &step)).unwrap();
        assert_eq!(impact, (Ge3DPoint { z: 4.05, ..target }, 3));
        publish_impact(&mut step, impact, sim_world);
        assert_eq!(step.links.effect_handle.value, 3);
        let sea = Ge3DPoint { z: 0., ..target };
        let ground = Ge3DPoint { z: 4.05, ..target };
        let shot = |at, handle| Output::Effect {
            request: EffectRequest {
                graphic_effect: class.effects[0],
                place: EffectPlace::UnitToPoint { unit: Some(unit), at, goal_index: 0 },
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
        step.links.caster_unit = None;
        assert_eq!(launch(&step, sim_world), None);
        step.capture = false;
        step.class = class;
        step.links.caster_unit = Some(unit);
        assert_eq!(launch(&step, sim_world), Some((sea, 4)));
    }

    #[test]
    fn scatter_observer_sees_empty_helper() {
        let sim_world = &mut crate::World::new();
        use crate::world::{
            game_hooks::{GameSession, TestOwner},
            view_tests::FakeWorld,
            WorldView,
        };
        let mut header = FakeWorld::default();
        let mut world = World::new();
        let mut map = Box::new(Map::new(1.));
        map.rts.size = 8;
        map.reserve_tiles(1);
        map.reset_grid(64);
        let (slot, _) = map.take_next_tile(3.).unwrap();
        map.set_grid_slot(3, 4, Some(slot));
        header.rts.map = Some(world.install_map(map));
        GameSession::publish(&mut world, WorldView::fixture(&header).fixture_records());
        world.restore_gameplay_seed(82);
        world.observe_draws(move |_, world| {
            let helper = world.contagions.helpers().next().unwrap();
            assert!(helper.units.is_empty());
            assert_eq!(helper.calamity, Some(CastHandle::fixture(1)));
        });
        let owner = TestOwner(Mutex::new(world));
        let class = ClassSnapshot {
            kind: Some(Calamity::kCalamityLeprosy),
            radius_tiles: 1,
            functor: Some(Default::default()),
            ..Default::default()
        };
        let mut links = CalamityHead::empty().links;
        links.target_location = Ge3DPoint::new(3., 4., 5.);
        let mut step = UnitSpell::fixture(&owner, &class, links);
        assert!(super::super::calamity_disease::start(&mut step, sim_world));
        let mut expected = ee_base::random::RandomStream::default();
        expected.set_seed(82);
        expected.generate();
        expected.generate();
        assert_eq!(owner.0.lock().unwrap().gameplay_seed(), expected.seed());
        assert!(owner.0.lock().unwrap().contagions.helper(step.fields.int_place_holder1).is_some());
    }

    #[test]
    fn admitted_leprosy_finishes_the_beam_before_publishing_sound() {
        use crate::tech::calamity_record::{CastOrder, CastTarget, OrderMedia};
        use crate::world::{game_hooks::GameSession, view_tests::FakeWorld, WorldView};
        let mut header = FakeWorld::default();
        let mut world = World::new();
        let mut map = Box::new(Map::new(1.));
        map.rts.size = 8;
        map.reserve_tiles(1);
        map.reset_grid(64);
        let (slot, _) = map.take_next_tile(3.25).unwrap();
        map.set_grid_slot(3, 4, Some(slot));
        header.rts.map = Some(world.install_map(map));
        GameSession::publish(&mut world, WorldView::fixture(&header).fixture_records());
        let db = world.shared.environment.calamities.clone();
        let graphic = Some(
            world
                .shared
                .graphic_effects
                .fixture(ee_data::tables::EeDataGraphicEffectFields { kind: 0x23, ..Default::default() }, None),
        );
        world.calamity_classes.replace_classes(vec![Some(ClassSnapshot {
            handle: Some(CalamityClassHandle::fixture(17)),
            kind: Some(Calamity::kCalamityLeprosy),
            radius_tiles: 1,
            effects: [graphic, None, None, None],
            functor: Some(Default::default()),
            ..Default::default()
        })]);
        let order =
            CastOrder { class: CalamityId::new(0), caster: u32::MAX, player: 5, target: CastTarget::Location(3, 4) };
        let admission = order.issue(&mut world);
        assert!(admission.accepted());
        let scene = Scene { store: WorldStore::new(world), outputs: Default::default() };
        assert!((&scene as &dyn GameWorld).update(|sim_world| admission.finish(&scene, sim_world)));
        let handle = scene.store.inspect(|world| world.active_casts.active_handle(0).unwrap());
        let outputs = scene.outputs.lock().unwrap();
        let mut events = outputs.iter().filter(|e| matches!(e, Output::Effect { .. } | Output::OrderMedia(_)));
        let Some(Output::Effect { request: EffectRequest { place: EffectPlace::Between { from, to }, .. }, .. }) =
            events.next()
        else {
            panic!("expected a leprosy beam")
        };
        assert_eq!(*from, Ge3DPoint::new(3.5, 4.5, 3.25));
        assert_eq!(to.z, 3.25);
        assert_eq!(events.next(), Some(&Output::OrderMedia(OrderMedia::StartSound { handle })));
        assert_eq!(events.next(), None);
    }

    #[test]
    fn scatter_without_a_caster_interleaves_draws_with_each_tile_effect() {
        use crate::world::{game_hooks::GameSession, view_tests::FakeWorld, WorldView};
        let mut header = FakeWorld::default();
        let mut world = World::new();
        let mut map = Box::new(Map::new(1.));
        map.rts.size = 8;
        map.reserve_tiles(2);
        map.reset_grid(64);
        for x in 2..=3 {
            let (slot, _) = map.take_next_tile(3.25).unwrap();
            map.set_grid_slot(x, 4, Some(slot));
        }
        header.rts.map = Some(world.install_map(map));
        GameSession::publish(&mut world, WorldView::fixture(&header).fixture_records());
        let scene = Scene { store: WorldStore::new(world), outputs: Default::default() };
        let class = ClassSnapshot {
            kind: Some(Calamity::kCalamityLeprosy),
            radius_tiles: 1,
            effects: [19, 0, 0, 0].map(GraphicEffectId::from_handle),
            ..Default::default()
        };
        let mut links = CalamityHead::empty().links;
        let from = Ge3DPoint::new(3., 4., 5.);
        links.target_location = from;
        let step = UnitSpell::fixture(&scene, &class, links);
        let mut random = ee_base::random::RandomStream::default();
        random.set_seed(82);
        scene.store.update(|world| world.restore_gameplay_seed(82));
        leprosy(&step);
        let mut expected = |tx: f32, height| {
            let x = tx + (random.generate() - 0.5) + 0.5;
            let y = 4. + (random.generate() - 0.5) + 0.5;
            random.generate();
            let place = EffectPlace::Between { from, to: Ge3DPoint::new(x, y, height) };
            Output::Effect { request: EffectRequest { graphic_effect: class.effects[0], place }, reserved: None }
        };
        assert_eq!(*scene.outputs.lock().unwrap(), [expected(2., 3.25), expected(3., 6.5)]);
        assert_eq!(scene.store.inspect(|world| world.gameplay_seed()), random.seed());

        let silent = ClassSnapshot { effects: [None; 4], ..class };
        leprosy(&UnitSpell::fixture(&scene, &silent, links));
        for _ in 0..4 {
            random.generate();
        }
        assert_eq!(scene.store.inspect(|world| world.gameplay_seed()), random.seed());
        assert_eq!(scene.outputs.lock().unwrap().len(), 2);
    }

    #[test]
    fn fire_attaches_to_the_target_and_plague_distinguishes_beams_from_fixed_endpoints() {
        let sim_world = &mut crate::World::new();
        let mut world = World::new();
        let graphic = |kind| {
            Some(
                world
                    .shared
                    .graphic_effects
                    .fixture(ee_data::tables::EeDataGraphicEffectFields { kind, ..Default::default() }, None),
            )
        };
        let disease = ClassSnapshot {
            kind: Some(Calamity::kCalamityPlague),
            effects: [graphic(0x23), None, None, None],
            ..Default::default()
        };
        let beam = ClassSnapshot {
            kind: Some(Calamity::kCalamityPlague),
            effects: [graphic(0x40), None, None, None],
            ..Default::default()
        };
        let mut unit = |x| {
            let mut head = Box::new(Unit::new(true));
            head.rts.object_kind.value = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
            head.physical_model.location.m[0][3] = x;
            let (id, handle) = world.units_mut().insert(head, false);
            world.units_mut().get_mut(id).unwrap().unit.complex_unit = Some(id);
            handle
        };
        let from = unit(1.);
        let to = unit(4.);
        let scene = Scene { store: WorldStore::new(world), outputs: Default::default() };
        let mut links = CalamityHead::empty().links;
        links.caster_unit = Some(from);
        links.target_unit = Some(to);
        let fire = ClassSnapshot { kind: Some(Calamity::kCalamityFire), ..disease };
        let mut start = |class: &ClassSnapshot, links| {
            super::super::calamity_disease::start(&mut UnitSpell::fixture(&scene, class, links), sim_world)
        };
        assert!(start(&fire, links));
        assert!(start(&disease, links));
        assert!(start(&beam, links));
        let silent = ClassSnapshot { kind: Some(Calamity::kCalamityFire), ..Default::default() };
        assert!(start(&silent, links));
        links.target_unit = None;
        assert!(!start(&silent, links));
        assert!(!start(&fire, links));
        let output =
            |graphic_effect, place| Output::Effect { request: EffectRequest { graphic_effect, place }, reserved: None };
        assert_eq!(
            *scene.outputs.lock().unwrap(),
            [
                output(
                    disease.effects[0],
                    EffectPlace::Unit { unit: Some(to), keeps_unit: false, tag_point: 0, goal_index: 0 }
                ),
                output(
                    disease.effects[0],
                    EffectPlace::Between { from: Ge3DPoint::new(1., 0., 0.), to: Ge3DPoint::new(4., 0., 0.) }
                ),
                output(beam.effects[0], EffectPlace::BetweenUnits { from: Some(from), to: Some(to) }),
            ]
        );
    }
}

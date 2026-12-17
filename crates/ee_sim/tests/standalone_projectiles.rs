//! A server turn owns the retained generations and damage draws even if
//! every presentation record returned to its caller is discarded.
use ee_base::math::types::{Ge3DPoint, GeTransformation};
use ee_base::random::RandomStream;
use ee_data::tables::EeDataGraphicEffectFields;
use ee_sim::{
    geom::graphic_store::{GraphicAllocation, GraphicTable},
    ids::{ClassId, StatsHandle},
    units::tick_driver::offline::{Server, Turn},
    world::{
        effects::{EffectPlace, EffectRequest},
        game_hooks::WorldStore,
        graphic_effects::EffectRow,
        outputs::Output,
        unit_class_fields::GraphicObjectHandle,
        Unit, UnitClass, UnitClassUpgrade,
    },
    World,
};
use std::sync::Arc;

#[test]
fn idle_cancellation_and_impact_retain_the_right_endpoints_without_rendering() {
    let mut world = World::new();
    world.shared.clock.set_standalone_rate(1, 1.);
    world.shared.clock.publish();
    world.shared.random.set_seed(123);
    let draws = RandomStream::default();
    draws.set_seed(123);
    let mut table = GraphicTable::default();
    let mut model = GraphicAllocation {
        record: Default::default(),
        names: Box::new(std::array::from_fn(|_| Box::default())),
        parts: Default::default(),
    };
    model.record.fields.mMediaIndex = 1;
    model.record.mDefaultPoint = Ge3DPoint::new(1., 0., 2.);
    let handle = table.push(model, &world.shared.collision);
    drop(world.shared.graphics.replace(table, |_| {}));
    let mut stats = UnitClassUpgrade::new(None);
    stats.links.mModel = GraphicObjectHandle::from_raw(handle);
    stats.fields.mMaxVelocity = 1.;
    let stats = StatsHandle::from_u64(world.register_upgrade(stats));
    let class = ClassId::new(1);
    let mut space = UnitClass::new();
    space.fields.mDomains = 8;
    world.unit_classes_mut().insert(class, space);
    let [(a, from), (b, to)] = [1., 11.].map(|y| {
        let mut unit = Box::new(Unit::new(true));
        unit.rts.mObjectKind.mValue = ee_sim::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        unit.unit.mUnitClass = Some(class);
        unit.unit.mHitPoints = 1;
        unit.unit.mStats = stats;
        unit.physical_model.location = GeTransformation::IDENTITY;
        unit.physical_model.location.m[1][3] = y;
        let (key, handle) = world.units_mut().insert(unit, false);
        world.units_mut().get_mut(key).unwrap().unit.mComplexUnit = Some(key);
        (key, handle)
    });
    let row = |kind, duration| {
        Some(EffectRow {
            fields: EeDataGraphicEffectFields {
                mKind: kind,
                mDuration: duration,
                mParam5: 0.75,
                mParam7: 0.75,
                ..Default::default()
            },
            object: 0,
            linked: [3, 0, 0],
        })
    };
    let graphics = world.shared.graphic_effects.clone();
    graphics.replace(vec![
        None,
        row(0x21, 625),
        row(0x40, 1500),
        Some(EffectRow { fields: Default::default(), object: 0, linked: [0; 3] }),
    ]);
    let request =
        |i| EffectRequest { graphic_effect: graphics.get(i) as u64, place: EffectPlace::BetweenUnits { from, to } };
    let shot = world.create_effect(request(1)).handle;
    let store = Arc::new(WorldStore::new(world));
    let mut server = Server::default();
    let step = server.step(&store, None, Turn::default());
    assert!(step.tick.unwrap().is_none());
    assert_eq!(step.outputs, [Output::Effect { request: request(1), reserved: Some(shot) }]);
    let holders = || store.inspect(|world| [a, b].map(|id| world.units().holders(id).unwrap()));
    assert_eq!(holders(), [1, 2]);
    let canceled = store.update(|world| {
        let id = world.create_effect(request(2)).handle;
        world.destroy_effect(id);
        id
    });
    assert_eq!(holders(), [2, 3]);
    let step = server.step(&store, None, Turn::default());
    assert!(step.tick.unwrap().is_none());
    assert_eq!(
        step.outputs,
        [Output::Effect { request: request(2), reserved: Some(canceled) }, Output::DestroyEffect(canceled)]
    );
    assert_eq!(holders(), [2, 3]);
    let beam = store.update(|world| world.create_effect(request(2)).handle);
    assert_eq!(holders(), [3, 4]);
    store.shared().clock.update(|s| s.mTicksToProcess = 2);
    let first = server.step(&store, None, Turn::default());
    assert!(first.tick.unwrap().is_some());
    assert!(first.outputs.contains(&Output::Effect { request: request(2), reserved: Some(beam) }));
    assert_eq!(holders(), [2, 3]);
    for _ in 0..2 {
        draws.generate();
    } // physics tick and wind
    assert_eq!(store.shared().random.seed(), draws.seed());
    let second = server.step(&store, None, Turn::default());
    assert!(second.tick.unwrap().is_some());
    let impacts: Vec<_> = second
        .outputs
        .iter()
        .filter_map(|event| match event {
            Output::Effect {
                request: EffectRequest { graphic_effect, place: EffectPlace::Placed { at } },
                reserved: None,
            } if *graphic_effect == graphics.get(3) as u64 => Some(*at),
            _ => None,
        })
        .collect();
    assert_eq!(impacts, [Ge3DPoint::new(1., 11., 2.), Ge3DPoint::new(1., 7.25, 2.)]);
    assert_eq!(holders(), [1, 1]);
    for _ in 0..6 {
        draws.generate();
    } // physics, wind and two rolls
    assert_eq!(store.shared().random.seed(), draws.seed());
}

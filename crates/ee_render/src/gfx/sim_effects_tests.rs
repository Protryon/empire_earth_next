//! sim_effects.rs' tests: each of ee_sim's effect places becomes the entry point's arguments that
//! `EEEffectManager`'s `Create*` method builds (ee/EEEffectManager.h), every other member at its default.

use ee_sim::ids::ClassId;
use super::sim_effects::args_of;
use crate::gfx::effect_reads::GraphicEffectId;
use crate::gfx::manager_obj::EeGfxEffectArgs;
use ee_base::math::types::{Ge3DLine, Ge3DPoint, GeTransformation, GeVector};
use ee_sim::ids::UnitHandle;
use ee_sim::world::effect_store::EffectEntry;
use ee_sim::world::effects::{EffectPlace, EffectRequest};

fn graphic() -> Option<GraphicEffectId> {
    GraphicEffectId::from_handle(0x1234_5678)
}

fn args(place: EffectPlace) -> EeGfxEffectArgs {
    args_of(&EffectRequest { graphic_effect: graphic(), place }).unwrap()
}

fn base(entry: EffectEntry) -> EeGfxEffectArgs<'static> {
    EeGfxEffectArgs { entry, graphic_effect: graphic(), ..EeGfxEffectArgs::default() }
}

fn same(a: &EeGfxEffectArgs, b: &EeGfxEffectArgs) {
    assert_eq!(a.entry, b.entry);
    assert_eq!(a.graphic_effect, b.graphic_effect);
    assert_eq!((a.unit, a.to_unit), (b.unit, b.to_unit));
    assert_eq!((a.at, a.to), (b.at, b.to));
    assert_eq!(a.transformation, b.transformation);
    assert_eq!(a.line, b.line);
    assert_eq!(a.tiles, b.tiles);
    assert_eq!((a.keeps_unit, a.tag_point, a.goal_index), (b.keeps_unit, b.tag_point, b.goal_index));
}

const P: Ge3DPoint = Ge3DPoint { x: 1.5, y: -2.0, z: 3.25 };
const Q: Ge3DPoint = Ge3DPoint { x: 7.0, y: 8.0, z: 9.0 };

#[test]
fn on_a_unit() {
    let a = args(EffectPlace::Unit {
        unit: ee_sim::ids::UnitHandle::from_u64(0x10),
        keeps_unit: true,
        tag_point: 4,
        goal_index: 2,
    });
    same(
        &a,
        &EeGfxEffectArgs {
            unit: UnitHandle::from_raw(0x10),
            keeps_unit: true,
            tag_point: 4,
            goal_index: 2,
            ..base(EffectEntry::Unit)
        },
    );
}

#[test]
fn between_units_and_to_a_point() {
    let a = args(EffectPlace::BetweenUnits {
        from: ee_sim::ids::UnitHandle::from_u64(0x10),
        to: ee_sim::ids::UnitHandle::from_u64(0x20),
    });
    same(
        &a,
        &EeGfxEffectArgs {
            unit: UnitHandle::from_raw(0x10),
            to_unit: UnitHandle::from_raw(0x20),
            ..base(EffectEntry::BetweenUnits)
        },
    );
    let a = args(EffectPlace::UnitToPoint { unit: ee_sim::ids::UnitHandle::from_u64(0x30), at: P, goal_index: 1 });
    same(
        &a,
        &EeGfxEffectArgs { unit: UnitHandle::from_raw(0x30), at: P, goal_index: 1, ..base(EffectEntry::UnitToPoint) },
    );
}

#[test]
fn placed_transformation_line_between() {
    same(&args(EffectPlace::Placed { at: P }), &EeGfxEffectArgs { at: P, ..base(EffectEntry::Placed) });
    let mut t = GeTransformation::IDENTITY;
    t.m[0][3] = 5.0;
    same(
        &args(EffectPlace::Transformation(t)),
        &EeGfxEffectArgs { transformation: t, ..base(EffectEntry::Transformation) },
    );
    let l = Ge3DLine { start: P, direction: GeVector { x: 0.0, y: 1.0, z: 0.0 } };
    same(&args(EffectPlace::Line(l)), &EeGfxEffectArgs { line: l, ..base(EffectEntry::Line) });
    same(
        &args(EffectPlace::Between { from: P, to: Q }),
        &EeGfxEffectArgs { at: P, to: Q, ..base(EffectEntry::Between) },
    );
}

#[test]
fn weather_tiles_as_x_y_pairs() {
    let tiles = [[3, 4], [5, 6], [7, 8]];
    let a = args(EffectPlace::Weather { tiles: &tiles });
    assert_eq!(a.entry, EffectEntry::Weather);
    assert_eq!(a.tiles.as_flattened(), &[3, 4, 5, 6, 7, 8]);
    same(&a, &EeGfxEffectArgs { tiles: &tiles, ..base(EffectEntry::Weather) });
}

#[test]
fn decals_use_the_ambient_placement_path_and_specific_animal_offsets() {
    use super::effect_placement::TrackAnimal;
    let at = Ge3DPoint::default();
    for place in [
        EffectPlace::ImpactDecal { at },
        EffectPlace::TrackDecal { at, unit_type: ClassId::new(0x124), heading: [1., 0.] },
    ] {
        assert!(args_of(&EffectRequest { graphic_effect: graphic(), place }).is_none());
    }
    assert_eq!(TrackAnimal::of(ClassId::new(0x124)), TrackAnimal::Giraffe);
    assert_eq!(TrackAnimal::of(ClassId::new(0x175)), TrackAnimal::Horse);
    assert_eq!(TrackAnimal::of(ClassId::new(0x23)), TrackAnimal::Other);
}

#[test]
fn decal_hosts_draw_from_their_own_effect_session() {
    use super::effect_obj::decal_host;
    use super::effect_placement::DecalHost;
    use super::effect_reads::EffectScope;
    let token = ee_sim::world::WorldRead::unpublished();
    let first = ee_sim::World::new();
    let second = ee_sim::World::new();
    let graphics = std::sync::Arc::new(crate::renderer::system::Graphics::new(Default::default()));
    let host =
        &decal_host(EffectScope { graphics: &graphics, world: &token, session: first.shared.effect_resources() });
    first.shared.effect_random.set_random_seed(712);
    let mut expected = ee_base::random::URandom::new(712);
    assert_eq!(host.rng().random(), expected.generate());
    assert_eq!(first.shared.effect_random.random_seed(), expected.seed);
    assert_eq!(second.shared.effect_random.random_seed(), 1);
}

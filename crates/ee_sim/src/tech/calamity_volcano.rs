//! Volcano placement, footprint clearance and the shared storm/volcano retirement.
use super::calamity_class::ClassSnapshot;
use crate::ids::UnitHandle;
use crate::world::graphic_effects::GraphicEffectId;
use crate::{
    terrain::TerrainField,
    units::rec,
    world::effects::{EffectPlace, EffectRequest},
};
use ee_base::math::{types::Ge3DPoint, um::floor};

#[cfg(not(test))]
use crate::{
    units::{cu_body, group_host::GameGroups, selection, u12a_small, uck_kinds, unit_calls, uu_reads::VolcanoSite},
    world::game_hooks::GameWorld,
};

// The Windows max macro takes the second operand on ties and unordered comparisons.
fn wmax(a: f32, b: f32) -> f32 {
    if a > b {
        a
    } else {
        b
    }
}

fn maximum_height(terrain: &TerrainField, at: Ge3DPoint) -> f32 {
    let radius = floor(3.5);
    let (cx, cy) = (floor(at.x), floor(at.y));
    let mut maximum = None;
    // Keep the original tile and corner order for ties and unordered heights.
    for y in (cy.wrapping_sub(radius)..cy.wrapping_add(radius)).rev() {
        let y = y + 1;
        for x in cx.wrapping_sub(radius)..cx.wrapping_add(radius) {
            for (u, v) in [(x, y + 1), (x + 1, y + 1), (x + 1, y), (x, y)] {
                // At a diamond edge a tile can have only some corners on the mesh.
                if terrain.is_valid_point(u as u32, v as u32) {
                    maximum = Some(wmax(maximum.unwrap_or(f32::MIN), terrain.z(u as u32, v as u32)));
                }
            }
        }
    }
    maximum.unwrap_or(at.z)
}

pub(super) fn launch_point(target: Ge3DPoint) -> Ge3DPoint {
    Ge3DPoint::new(target.x - 0.5, target.y - 1.5, target.z)
}

pub(super) fn launch(world: &mut crate::World, class: &ClassSnapshot, target: Ge3DPoint) -> f32 {
    let at = launch_point(target);
    world.emit_effect(EffectRequest { graphic_effect: class.effects[0], place: EffectPlace::Placed { at } });
    let map = rec::MapSource::Order.select(world).expect("volcano on a live map");
    maximum_height(&map.terrain, at) + class.start_size
}

#[cfg(not(test))]
pub(super) struct Clearance {
    class: Option<crate::ids::UnitClassHandle>,
    scan: Option<(VolcanoSite, std::vec::IntoIter<UnitHandle>)>,
    tiles: Vec<[i32; 2]>,
}

#[cfg(not(test))]
pub(super) struct Move {
    unit: UnitHandle,
    reset_path: bool,
    transform: ee_base::math::types::GeTransformation,
}

#[cfg(not(test))]
impl Clearance {
    pub(super) fn new(class: Option<crate::ids::UnitClassHandle>) -> Self {
        Self { class, scan: None, tiles: Vec::new() }
    }

    // Collect the original footprint once. Resolve each part after any
    // preceding movement callback and keep stationary parts in this edit.
    pub(super) fn advance(&mut self, world: &mut crate::World, at: Ge3DPoint) -> Option<Move> {
        let (site, parts) = self.scan.get_or_insert_with(|| {
            let size = world.unit_classes().by_handle(self.class).expect("live volcano class").fields.mTileSize;
            let site = VolcanoSite::new([floor(at.x - 0.5), floor(at.y - 0.5)], size);
            let mut parts = Vec::new();
            site.collect_units(world, &mut parts);
            (site, parts.into_iter())
        });
        parts.find_map(|part| {
            let displacement = site.displacement(world, Some(part), &mut self.tiles)?;
            let unit = displacement.unit?;
            let mut transform = world.units().get_by_handle(unit)?.physical_model.location;
            [transform.m[0][3], transform.m[1][3], transform.m[2][3]] = displacement.point;
            Some(Move { unit, reset_path: displacement.reset_path, transform })
        })
    }
}

#[cfg(not(test))]
impl Move {
    pub(super) fn deliver(self, owner: &dyn GameWorld, sim_world: &mut crate::World) -> Option<UnitHandle> {
        u12a_small::game::set_transformation_of(owner, self.unit, &self.transform.m, true, sim_world);
        self.reset_path.then_some(self.unit)
    }

    pub(super) fn idle(owner: &dyn GameWorld, unit: UnitHandle, sim_world: &mut crate::World) {
        cu_body::start_action(
            &mut cu_body::game::Game::for_owner(owner),
            Some(unit),
            crate::unit_ids::EEUnitActionID::kActionIdle as i64,
            sim_world,
        );
        uck_kinds::game::current_action(owner, Some(unit), false, sim_world);
    }
}

/// Both effects are attempted even on failed placement. The lava glow
/// precedes the smoke generator and neither retains a handle.
pub(super) fn erupt(world: &mut crate::World, unit: Option<UnitHandle>, effects: [Option<GraphicEffectId>; 4]) -> i32 {
    let request = |graphic_effect| EffectRequest {
        graphic_effect,
        place: EffectPlace::Unit { unit, keeps_unit: false, tag_point: 0, goal_index: 0 },
    };
    world.emit_effect(request(effects[2]));
    emit_smoke(world, request(effects[1]))
}

fn emit_smoke(world: &mut crate::World, smoke: EffectRequest<'static>) -> i32 {
    // Smoke generator setup always succeeds after admission. Let the
    // renderer assign the handle after any nested effects it creates.
    let plan = smoke.admission(world).expect("unit effect");
    if plan.create {
        world.emit_effect(smoke);
    }
    plan.result
}

#[cfg(not(test))]
pub(super) fn kill_target(owner: &dyn GameWorld, target: UnitHandle, sim_world: &mut crate::World) {
    unit_calls::game::kill_for(owner, Some(target), false, false, false, sim_world);
    selection::deselect_owned_unit(&mut GameGroups::for_owner(owner), target, sim_world);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standalone_launch_uses_installed_terrain_and_emits_at_the_shifted_target() {
        let mut world = crate::World::new();
        let mut map = Box::new(crate::world::Map::new(1.));
        map.terrain.create_flat_mesh(32, 32);
        map.terrain.set_z(29, 36, 4.);
        world.install_map(map);
        world.set_standalone_rate(2, 1.);
        let class = ClassSnapshot {
            start_size: 2.,
            effects: [91, 0, 0, 0].map(GraphicEffectId::from_handle),
            ..Default::default()
        };
        assert_eq!(launch(&mut world, &class, Ge3DPoint::new(33., 34., 1.)), 6.);
        assert_eq!(
            world.take_outputs().unwrap(),
            [crate::world::outputs::Output::Effect {
                request: EffectRequest {
                    graphic_effect: class.effects[0],
                    place: EffectPlace::Placed { at: Ge3DPoint::new(32.5, 32.5, 1.) }
                },
                reserved: None,
            }]
        );
    }

    #[test]
    fn highest_corner_uses_the_shifted_six_tile_square() {
        let mut terrain = TerrainField::default();
        terrain.create_flat_mesh(32, 32);
        let at = Ge3DPoint::new(32.5, 32.5, 1.);
        terrain.set_z(29, 36, 4.);
        terrain.set_z(35, 30, 6.);
        terrain.set_z(35, 29, 8.);
        terrain.set_z(36, 35, 10.);
        assert_eq!(maximum_height(&terrain, at), 6.);
        terrain.set_z(29, 36, 7.);
        assert_eq!(maximum_height(&terrain, at), 7.);
    }

    #[test]
    fn partial_footprints_keep_valid_corners_along_the_diamond() {
        let mut terrain = TerrainField::default();
        terrain.create_flat_mesh(32, 32);
        // A rectangular bounds test would still allow (28, 0).
        assert!(!terrain.is_valid_point(28, 0));
        terrain.set_z(31, 0, 9.);
        assert_eq!(maximum_height(&terrain, Ge3DPoint::new(32., 0., 1.)), 9.);
        terrain.set_z(0, 32, 8.);
        assert_eq!(maximum_height(&terrain, Ge3DPoint::new(0., 32., 1.)), 8.);
        terrain.set_z(32, 64, 7.);
        assert_eq!(maximum_height(&terrain, Ge3DPoint::new(32., 63., 1.)), 7.);
        assert_eq!(maximum_height(&terrain, Ge3DPoint::new(-10., -10., 1.)), 1.);
    }

    #[test]
    fn equal_and_unordered_heights_take_the_second_corner() {
        assert_eq!(wmax(f32::NAN, 1.), 1.);
        assert!(wmax(1., f32::NAN).is_nan());
        assert_eq!(wmax(-0., 0.).to_bits(), 0.0f32.to_bits());
    }

    #[test]
    fn glow_precedes_smoke_and_missing_units_still_get_glow() {
        use crate::world::outputs::Output;
        let mut world = crate::World::new();
        let (key, unit) = world.units_mut().insert_unit(Box::new(crate::world::Unit::new(true)), false);
        let record = world.units_mut().get_mut(key).unwrap();
        record.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        record.unit.mComplexUnit = Some(key);
        let fields = ee_data::tables::EeDataGraphicEffectFields { mKind: 0x2b, ..Default::default() };
        let smoke = world.shared.graphic_effects.fixture(fields, None);
        let glow = GraphicEffectId::from_handle(97);
        let effects = [None, Some(smoke), glow, None];
        let request = |unit, graphic_effect| Output::Effect {
            request: EffectRequest {
                graphic_effect,
                place: EffectPlace::Unit {
                    unit: crate::ids::UnitHandle::from_u64(unit),
                    keeps_unit: false,
                    tag_point: 0,
                    goal_index: 0,
                },
            },
            reserved: None,
        };
        erupt(&mut world, Some(unit), effects);
        assert_eq!(
            world.take_outputs().unwrap(),
            [request(unit.raw_u64(), glow), request(unit.raw_u64(), Some(smoke))]
        );
        erupt(&mut world, None, effects);
        assert_eq!(world.take_outputs().unwrap(), [request(0, glow)]);
    }

    #[test]
    fn smoke_without_a_volcano_reports_failure_unless_filtered_by_detail() {
        let mut world = crate::World::new();
        let table = world.shared.graphic_effects.clone();
        let fields = ee_data::tables::EeDataGraphicEffectFields { mKind: 0x2b, mDetailLevel: 1, ..Default::default() };
        let smoke = EffectRequest {
            graphic_effect: Some(table.fixture(fields, None)),
            place: EffectPlace::Unit { unit: None, keeps_unit: false, tag_point: 0, goal_index: 0 },
        };
        assert_eq!(emit_smoke(&mut world, smoke), 0);
        table.set_detail(1);
        assert_eq!(emit_smoke(&mut world, smoke), crate::world::effects::EFFECT_NOT_MADE);
        assert!(world.take_outputs().is_none());
    }
}

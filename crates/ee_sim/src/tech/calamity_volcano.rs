//! Volcano placement, footprint clearance and the shared storm/volcano retirement.
use super::calamity_record::{DisasterStep, OrderMedia, OrderObservation};
use crate::{
    terrain::TerrainField,
    units::rec,
    world::{
        effects::{EffectPlace, EffectRequest},
        outputs::MediaRequest,
    },
};
use ee_base::math::{types::Ge3DPoint, um::floor};

#[cfg(not(test))]
use crate::{
    units::{
        cu_body, group_host::GameGroups, selection, step::UnitStep, u12a_small, uck_dispatch, uck_kinds, unit_calls,
        uu_reads::VolcanoSite, waypoints,
    },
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
    let mut maximum = f32::MIN;
    // Keep the original tile and corner order for ties and unordered heights.
    for y in (cy.wrapping_sub(radius)..cy.wrapping_add(radius)).rev() {
        let y = y + 1;
        for x in cx.wrapping_sub(radius)..cx.wrapping_add(radius) {
            for (u, v) in [(x, y + 1), (x + 1, y + 1), (x + 1, y), (x, y)] {
                maximum = wmax(maximum, terrain.z(u as u32, v as u32));
            }
        }
    }
    maximum
}

pub(super) fn start(step: &mut DisasterStep<'_>) {
    let target = step.links.mTargetLocation;
    let at = Ge3DPoint::new(target.x - 0.5, target.y - 1.5, target.z);
    if step.capture {
        OrderObservation::StartPoint(at).emit(step.owner);
    }
    MediaRequest::effect(EffectRequest { graphic_effect: step.class.effects[0], place: EffectPlace::Placed { at } })
        .submit(step.owner);
    let maximum = step.owner.inspect(|world| {
        let map = rec::MapSource::Published.select(world).expect("volcano on a published map");
        maximum_height(&map.terrain, at)
    });
    step.fields.mHeight = maximum + step.class.start_size;
    step.commit();
    OrderMedia::StartSound { handle: step.handle }.emit(step.owner);
}

#[cfg(not(test))]
fn clear_area(owner: &dyn GameWorld, class: u64, at: Ge3DPoint) {
    let mut parts = Vec::new();
    let site = owner.inspect(|world| {
        let size = world.unit_classes().by_handle(class).expect("live volcano class").fields.mTileSize;
        let site = VolcanoSite::new([floor(at.x - 0.5), floor(at.y - 0.5)], size);
        site.collect_units(world, &world.shared.recording, &mut parts);
        site
    });
    let mut tiles = Vec::new();
    for part in parts {
        // A prior move may have occupied a ring tile or retired this unit.
        let Some((move_to, mut transform)) = owner.update(|world| {
            let displacement = site.displacement(world, part, &mut tiles)?;
            let location = world.units().get_by_handle(displacement.unit)?.physical_model.location;
            Some((displacement, location))
        }) else {
            continue;
        };
        let unit = move_to.unit;
        [transform.m[0][3], transform.m[1][3], transform.m[2][3]] = move_to.point;
        u12a_small::game::set_transformation_of(owner, unit, &transform.m, true);
        if move_to.reset_path {
            waypoints::drop_path(owner, unit);
            cu_body::start_action(
                &mut cu_body::game::Game::for_owner(owner),
                unit,
                crate::unit_ids::EEUnitActionID::kActionIdle as i64,
            );
            let class = owner.inspect(|world| rec::unit_class_handle_in(world, unit));
            uck_kinds::game::action_changed_in(owner, class, unit);
        }
    }
}

#[cfg(not(test))]
fn build(step: &mut DisasterStep<'_>) {
    let owner = step.owner;
    let Some((class, half)) = owner.inspect(|world| {
        let row = world.unit_classes().at(step.class.unit_class as usize)?;
        Some((row.as_handle(), row.fields.mTileSize as f32 * 0.5))
    }) else {
        return;
    };
    let at = step.links.mTargetLocation;
    let mut matrix = ee_base::math::types::GeTransformation::IDENTITY.m;
    matrix[0][3] = at.x - half;
    matrix[1][3] = at.y - half;
    matrix[2][3] = step.fields.mHeight - 0.9;
    let player = i64::from(step.fields.mPlayerNumber as i32);
    let unit = uck_dispatch::game::create_unit_at(owner, class, 0, Some(matrix), player, 0) as u64;
    if unit == 0 {
        return;
    }
    let complex = owner.inspect(|world| rec::complex_handle_in(world, unit));
    cu_body::game::set_built(owner, complex, true, false, true);
    clear_area(owner, class, at);
    let old = step.links.mTargetUnit as u64;
    if old != 0 {
        crate::units::cu_fwd_view::release_unit_ref_in(owner, old);
    }
    step.fields.mTargetUnitID = UnitStep::for_owner(owner, unit, |mut actor| {
        actor.retain().expect("created volcano");
        actor.id
    });
    step.links.mTargetUnit = unit as usize;
    step.fields.mHasTargetUnit = true;
    step.commit();
}

#[cfg(not(test))]
pub(super) fn create(step: &mut DisasterStep<'_>) -> i32 {
    build(step);
    // Both effects are attempted even on failed placement. The lava glow
    // precedes the smoke generator and neither retains a handle.
    let unit = step.links.mTargetUnit as u64;
    let request = |graphic_effect| EffectRequest {
        graphic_effect,
        place: EffectPlace::Unit { unit, keeps_unit: false, tag_point: 0, goal_index: 0 },
    };
    MediaRequest::effect(request(step.class.effects[2])).submit(step.owner);
    let smoke = request(step.class.effects[1]);
    let result = step.owner.update(|world| emit_smoke(world, smoke));
    if step.capture {
        OrderObservation::CreateVolcano(result).emit(step.owner);
    }
    result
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
pub(super) fn kill_target(owner: &dyn GameWorld, target: u64) {
    unit_calls::game::kill_for(owner, target, false, false, false);
    let player = owner.inspect(|world| {
        let id = world.units().get_by_handle(target).and_then(|unit| unit.rts.mPlayer);
        rec::player_handle_in(world, id)
    });
    selection::deselect_unit(&mut GameGroups::for_owner(owner), player, target);
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn equal_and_unordered_heights_take_the_second_corner() {
        assert_eq!(wmax(f32::NAN, 1.), 1.);
        assert!(wmax(1., f32::NAN).is_nan());
        assert_eq!(wmax(-0., 0.).to_bits(), 0.0f32.to_bits());
    }

    #[test]
    fn smoke_without_a_volcano_reports_failure_unless_filtered_by_detail() {
        let mut world = crate::World::new();
        let table = world.shared.graphic_effects.clone();
        let fields = ee_data::tables::EeDataGraphicEffectFields { mKind: 0x2b, mDetailLevel: 1, ..Default::default() };
        let smoke = EffectRequest {
            graphic_effect: table.fixture(fields, 0) as u64,
            place: EffectPlace::Unit { unit: 0, keeps_unit: false, tag_point: 0, goal_index: 0 },
        };
        assert_eq!(emit_smoke(&mut world, smoke), 0);
        table.set_detail(1);
        assert_eq!(emit_smoke(&mut world, smoke), crate::world::effects::EFFECT_NOT_MADE);
        assert!(world.take_outputs().is_none());
    }
}

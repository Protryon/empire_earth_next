//! Hurricane launch, placement and lightning. The spawned unit is retained
//! by the cast only after its visual and completion callbacks have run.

use super::calamity_record::DisasterStep;
use crate::world::{
    effects::{EffectPlace, EffectRequest},
    outputs::MediaRequest,
};
use ee_base::math::types::Ge3DPoint;

#[cfg(not(test))]
use {
    super::calamity_record::OrderObservation,
    crate::units::{
        cu_body, rec,
        step::{StepUnit, UnitStep},
        uck_dispatch,
    },
    crate::world::game_hooks::GameWorld,
};

pub(super) fn launch(step: &DisasterStep<'_>, at: Ge3DPoint) {
    MediaRequest::effect(EffectRequest {
        graphic_effect: step.class.effects[0],
        place: EffectPlace::UnitToPoint { unit: step.links.mCasterUnit as u64, at, goal_index: 0 },
    })
    .submit(step.owner);
}

/// A storm and a volcano both spawn at the corner of a square centred
/// on the target. The caller supplies the height, independent of target Z.
#[cfg(not(test))]
pub(super) fn spawn(step: &DisasterStep<'_>, height: f32) -> Option<(u64, u64)> {
    let mut at = step.links.mTargetLocation;
    at.z = height;
    let created =
        uck_dispatch::game::create_centered(step.owner, step.class.unit_class, at, step.fields.mPlayerNumber as i32)?;
    (created.unit != 0).then_some((created.class, created.unit))
}

#[cfg(not(test))]
pub(super) fn set_built(owner: &dyn GameWorld, unit: u64) {
    if let Some(complex) = rec::with_unit_in(owner, rec::UnitKey::ComplexOf(unit), |part| part.as_handle()) {
        cu_body::game::set_built(owner, complex, true, false, true);
    }
}

#[cfg(not(test))]
pub(super) fn bind_target(step: &mut DisasterStep<'_>, unit: u64) {
    let previous = step.links.mTargetUnit as u64;
    if previous != 0 {
        crate::units::cu_fwd_view::release_unit_ref_in(step.owner, previous);
    }
    step.fields.mTargetUnitID = UnitStep::for_owner(step.owner, unit, |mut actor| {
        actor.retain().expect("created disaster unit");
        actor.id
    });
    step.links.mTargetUnit = unit as usize;
    step.fields.mHasTargetUnit = true;
    step.commit();
}

fn attached(unit: u64) -> EffectPlace<'static> {
    EffectPlace::Unit { unit, keeps_unit: false, tag_point: 0, goal_index: 0 }
}

#[cfg(not(test))]
pub(super) fn create(step: &mut DisasterStep<'_>) -> bool {
    let Some((_, unit)) = spawn(step, step.fields.mHeight) else { return false };
    MediaRequest::effect(EffectRequest { graphic_effect: step.class.effects[1], place: attached(unit) })
        .submit(step.owner);
    set_built(step.owner, unit);
    bind_target(step, unit);
    true
}

#[cfg(not(test))]
pub(super) fn prepare(step: &DisasterStep<'_>) -> Option<Ge3DPoint> {
    UnitStep::for_owner(step.owner, StepUnit::ComplexOf(step.links.mTargetUnit as u64), |target| {
        let storm = target.world.units_mut().get_mut(target.key?)?;
        storm.complex.mIsDeletable = false;
        Some(crate::units::pm::position(&storm.physical_model.location))
    })
}

fn lightning(world: &crate::World, [storm, unit]: [u64; 2], graphic_effect: u64) -> EffectRequest<'static> {
    let kind = world.shared.graphic_effects.read(graphic_effect as usize, |row| row.fields.mKind);
    let place = if kind == Some(0x8) { attached(unit) } else { EffectPlace::BetweenUnits { from: storm, to: unit } };
    EffectRequest { graphic_effect, place }
}

#[cfg(not(test))]
pub(super) fn strike(step: &DisasterStep<'_>, unit: u64) {
    let Some((id, request)) = rec::with_world_unit_in(step.owner, unit, |world, _, victim| {
        let storm = rec::complex_handle_in(world, step.links.mTargetUnit as u64);
        (victim.rts.mUnitID, lightning(world, [storm, unit], step.class.effects[2]))
    }) else {
        return;
    };
    if step.capture {
        OrderObservation::Strike(id).emit(step.owner);
    }
    MediaRequest::effect(request).submit(step.owner);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lightning_attaches_to_the_victim_only_for_2d_graphics() {
        let world = crate::World::new();
        let graphic = |kind| {
            world
                .shared
                .graphic_effects
                .fixture(ee_data::tables::EeDataGraphicEffectFields { mKind: kind, ..Default::default() }, 0)
                as u64
        };
        assert_eq!(lightning(&world, [5, 7], graphic(8)).place, attached(7));
        assert_eq!(lightning(&world, [5, 7], graphic(0x40)).place, EffectPlace::BetweenUnits { from: 5, to: 7 });
    }
}

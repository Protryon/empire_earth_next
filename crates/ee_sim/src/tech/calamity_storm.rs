//! Hurricane launch, placement and lightning. The spawned unit is retained
//! by the cast only after its visual and completion callbacks have run.

use super::calamity_record::DisasterStep;
use crate::world::{
    effects::{EffectPlace, EffectRequest},
    outputs::MediaRequest,
};
use ee_base::math::types::Ge3DPoint;

#[cfg(not(test))]
use crate::units::{cu_body, step::UnitStep, uck_dispatch};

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
fn spawn(step: &DisasterStep<'_>, height: f32) -> Option<(u64, u64)> {
    let mut at = step.links.mTargetLocation;
    at.z = height;
    let created =
        uck_dispatch::game::create_centered(step.owner, step.class.unit_class, at, step.fields.mPlayerNumber as i32)?;
    (created.unit != 0).then_some((created.class, created.unit))
}

/// The timer is visible before creation. Test the retained target in
/// that same edit, after the sound observer can change the world.
fn needs_volcano(step: &DisasterStep<'_>, world: &crate::World) -> bool {
    step.fields.mTimeAlive > step.class.volcano_delay as f32
        && crate::units::rec::unit_in(world, step.links.mTargetUnit as u64).is_none()
}

#[cfg(not(test))]
pub(super) enum Target {
    CheckVolcano,
    Created(u64),
    Failed,
}

#[cfg(not(test))]
pub(super) fn bind_target(step: &mut DisasterStep<'_>, mut state: Target) -> i32 {
    use super::{calamity_record::OrderObservation, calamity_update::kind, calamity_volcano as volcano};
    enum Pause {
        Resume,
        Spawn,
        Move(volcano::Move),
        Release,
        Bound(i32),
        Skip,
    }
    let previous = step.links.mTargetUnit as u64;
    let mut release = previous != 0;
    let mut publish_timer = matches!(state, Target::CheckVolcano);
    let mut clearance: Option<volcano::Clearance> = None;
    loop {
        let target = match state {
            Target::Created(unit) => unit,
            _ => previous,
        };
        let pause = UnitStep::with_world(step.owner, target, |mut actor| {
            if publish_timer {
                step.commit_in(actor.world);
                publish_timer = false;
                if actor.world.has_outputs() {
                    return Pause::Resume;
                }
            }
            if matches!(state, Target::CheckVolcano) {
                return if needs_volcano(step, actor.world) { Pause::Spawn } else { Pause::Skip };
            }
            if let Some(scan) = &mut clearance {
                if let Some(action) = scan.advance(actor.world, step.links.mTargetLocation) {
                    return Pause::Move(action);
                }
                clearance = None;
                if actor.world.has_outputs() {
                    return Pause::Resume;
                }
            }
            if matches!(state, Target::Created(_)) {
                if release {
                    return Pause::Release;
                }
                actor.retain().expect("created disaster unit");
                step.fields.mTargetUnitID = actor.id;
                step.links.mTargetUnit = target as usize;
                step.fields.mHasTargetUnit = true;
                step.commit_in(actor.world);
            }
            // Failed placement still attempts both effects on the old link.
            Pause::Bound(if step.class.kind == kind::VOLCANO {
                volcano::erupt(actor.world, target, step.class.effects)
            } else {
                0
            })
        });
        match pause {
            Pause::Resume => continue,
            Pause::Skip => return 0,
            Pause::Spawn => {
                state = match spawn(step, step.fields.mHeight - 0.9) {
                    Some((class, unit)) => {
                        cu_body::game::complete_spawned(step.owner, unit);
                        clearance = Some(volcano::Clearance::new(class));
                        Target::Created(unit)
                    }
                    None => Target::Failed,
                };
            }
            Pause::Move(action) => action.deliver(step.owner),
            Pause::Release => {
                crate::units::cu_fwd_view::release_unit_ref_in(step.owner, previous);
                release = false;
            }
            Pause::Bound(result) => {
                if step.capture && step.class.kind == kind::VOLCANO {
                    OrderObservation::CreateVolcano(result).emit(step.owner);
                }
                return result;
            }
        }
    }
}

fn attached(unit: u64) -> EffectPlace<'static> {
    EffectPlace::Unit { unit, keeps_unit: false, tag_point: 0, goal_index: 0 }
}

#[cfg(not(test))]
pub(super) fn create(step: &mut DisasterStep<'_>) -> bool {
    let Some((_, unit)) = spawn(step, step.fields.mHeight) else { return false };
    MediaRequest::effect(EffectRequest { graphic_effect: step.class.effects[1], place: attached(unit) })
        .submit(step.owner);
    cu_body::game::complete_spawned(step.owner, unit);
    bind_target(step, Target::Created(unit));
    true
}

pub(super) fn lightning(world: &crate::World, [storm, unit]: [u64; 2], graphic_effect: u64) -> EffectRequest<'static> {
    let kind = world.shared.graphic_effects.read(graphic_effect as usize, |row| row.fields.mKind);
    let place = if kind == Some(0x8) { attached(unit) } else { EffectPlace::BetweenUnits { from: storm, to: unit } };
    EffectRequest { graphic_effect, place }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn volcano_requires_a_strict_deadline_and_a_missing_live_target() {
        use crate::{
            tech::calamity_class::ClassSnapshot,
            world::{game_hooks::TestOwner, heads::CalamityHead, Unit},
        };
        let owner = TestOwner::default();
        let mut world = crate::World::new();
        let class = ClassSnapshot { volcano_delay: 1000, ..Default::default() };
        let mut step = DisasterStep::fixture(&owner, &class, CalamityHead::empty().links);
        step.fields.mTimeAlive = 1000.;
        assert!(!needs_volcano(&step, &world));
        step.fields.mTimeAlive = 1010.;
        assert!(needs_volcano(&step, &world));
        let (_, target) = world.units_mut().insert(Box::new(Unit::new(false)), false);
        step.links.mTargetUnit = target as usize;
        assert!(!needs_volcano(&step, &world));
    }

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

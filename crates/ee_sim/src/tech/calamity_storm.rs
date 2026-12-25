//! Hurricane launch, placement and lightning. The spawned unit is retained
//! by the cast only after its visual and completion callbacks have run.

use super::calamity_record::DisasterStep;
#[cfg(not(test))]
use crate::game_ids::EECalamityEnum as Calamity;
use crate::ids::UnitHandle;
use crate::world::graphic_effects::GraphicEffectId;
use crate::world::{
    effects::{EffectPlace, EffectRequest},
    outputs::MediaRequest,
};
use ee_base::math::types::Ge3DPoint;

#[cfg(not(test))]
use crate::units::{cu_body, uck_dispatch};

pub(super) fn launch(step: &DisasterStep<'_>, at: Ge3DPoint, sim_world: &mut crate::World) {
    MediaRequest::effect(EffectRequest {
        graphic_effect: step.class.effects[0],
        place: EffectPlace::UnitToPoint { unit: step.links.caster_unit, at, goal_index: 0 },
    })
    .submit(step.owner, sim_world);
}

/// A storm and a volcano both spawn at the corner of a square centred
/// on the target. The caller supplies the height, independent of target Z.
#[cfg(not(test))]
fn spawn(
    step: &DisasterStep<'_>,
    height: f32,
    sim_world: &mut crate::World,
) -> Option<(Option<crate::ids::UnitClassHandle>, UnitHandle)> {
    let mut at = step.links.target_location;
    at.z = height;
    let created = uck_dispatch::game::create_centered(
        step.owner,
        step.class.unit_class?,
        at,
        crate::units::uu_body::SpawnOwner::from_record(step.fields.player_number),
        sim_world,
    )?;
    Some((created.class, created.unit?))
}

/// The timer is visible before creation. Test the retained target in
/// that same edit, after the sound observer can change the world.
fn needs_volcano(step: &DisasterStep<'_>, world: &crate::World) -> bool {
    step.fields.time_alive > step.class.volcano_delay as f32
        && crate::units::rec::unit_in(world, step.links.target_unit).is_none()
}

#[cfg(not(test))]
pub(super) enum Target {
    CheckVolcano,
    Created(UnitHandle),
    Failed,
}

/// The old target stays visible until its final release finishes. Ordinary
/// holder decrements and the new retain share a single edit.
fn replace_target(
    world: &mut crate::World,
    step: &mut DisasterStep<'_>,
    previous: &mut Option<UnitHandle>,
    target: UnitHandle,
) -> Option<crate::units::FinalRelease> {
    if let Some(unit) = previous.take() {
        if let Some(last) = crate::units::FinalRelease::take(world, Some(unit)) {
            return Some(last);
        }
    }
    let mut actor = crate::units::step::UnitStep::for_tick(world, target);
    actor.retain().expect("created disaster unit");
    step.fields.target_unit_id = actor.id;
    step.links.target_unit = Some(target);
    step.fields.has_target_unit = true;
    step.commit_in(world);
    None
}

#[cfg(not(test))]
pub(super) fn bind_target(step: &mut DisasterStep<'_>, mut state: Target, sim_world: &mut crate::World) -> i32 {
    use super::{calamity_record::OrderObservation, calamity_volcano as volcano};
    enum Pause {
        Resume,
        Spawn,
        Move(volcano::Move),
        Release(crate::units::FinalRelease),
        Idle(UnitHandle),
        Bound(i32),
        Skip,
    }
    let previous = step.links.target_unit;
    let mut release = previous;
    let mut reset: Option<UnitHandle> = None;
    let mut publish_timer = matches!(state, Target::CheckVolcano);
    let mut clearance: Option<volcano::Clearance> = None;
    loop {
        let created = match state {
            Target::Created(unit) => Some(unit),
            _ => None,
        };
        let pause = step.owner.update_in(sim_world, |world| {
            if let Some(unit) = reset.take() {
                crate::units::waypoints::drop_path(world, unit);
                return Pause::Idle(unit);
            }
            if publish_timer {
                step.commit_in(world);
                publish_timer = false;
                if world.has_outputs() {
                    return Pause::Resume;
                }
            }
            if matches!(state, Target::CheckVolcano) {
                return if needs_volcano(step, world) { Pause::Spawn } else { Pause::Skip };
            }
            if let Some(scan) = &mut clearance {
                if let Some(action) = scan.advance(world, step.links.target_location) {
                    return Pause::Move(action);
                }
                clearance = None;
                if world.has_outputs() {
                    return Pause::Resume;
                }
            }
            if let Some(target) = created {
                if let Some(last) = replace_target(world, step, &mut release, target) {
                    return Pause::Release(last);
                }
            }
            // Failed placement still attempts both effects on the old link.
            Pause::Bound(if step.class.kind == Some(Calamity::kCalamityVolcano) {
                volcano::erupt(world, created.or(previous), step.class.effects)
            } else {
                0
            })
        });
        match pause {
            Pause::Resume => continue,
            Pause::Skip => return 0,
            Pause::Spawn => {
                state = match spawn(step, step.fields.height - 0.9, sim_world) {
                    Some((class, unit)) => {
                        cu_body::game::complete_spawned(step.owner, Some(unit), sim_world);
                        clearance = Some(volcano::Clearance::new(class));
                        Target::Created(unit)
                    }
                    None => Target::Failed,
                };
            }
            Pause::Move(action) => reset = action.deliver(step.owner, sim_world),
            Pause::Idle(unit) => volcano::Move::idle(step.owner, unit, sim_world),
            Pause::Release(last) => last.finish(step.owner, sim_world),
            Pause::Bound(result) => {
                if step.capture && step.class.kind == Some(Calamity::kCalamityVolcano) {
                    OrderObservation::CreateVolcano(result).emit(step.owner, sim_world);
                }
                return result;
            }
        }
    }
}

fn attached(unit: UnitHandle) -> EffectPlace<'static> {
    EffectPlace::Unit { unit: Some(unit), keeps_unit: false, tag_point: 0, goal_index: 0 }
}

#[cfg(not(test))]
pub(super) fn create(step: &mut DisasterStep<'_>, sim_world: &mut crate::World) -> bool {
    let Some((_, unit)) = spawn(step, step.fields.height, sim_world) else { return false };
    MediaRequest::effect(EffectRequest { graphic_effect: step.class.effects[1], place: attached(unit) })
        .submit(step.owner, sim_world);
    cu_body::game::complete_spawned(step.owner, Some(unit), sim_world);
    bind_target(step, Target::Created(unit), sim_world);
    true
}

pub(super) fn lightning(
    world: &crate::World,
    [storm, unit]: [UnitHandle; 2],
    graphic_effect: Option<GraphicEffectId>,
) -> EffectRequest<'static> {
    let kind = world.shared.graphic_effects.read(graphic_effect, |row| row.fields.kind);
    let place = if kind == Some(0x8) {
        attached(unit)
    } else {
        EffectPlace::BetweenUnits { from: Some(storm), to: Some(unit) }
    };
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
        step.fields.time_alive = 1000.;
        assert!(!needs_volcano(&step, &world));
        step.fields.time_alive = 1010.;
        assert!(needs_volcano(&step, &world));
        let (_, target) = world.units_mut().insert(Box::new(Unit::new(false)), false);
        step.links.target_unit = Some(target);
        assert!(!needs_volcano(&step, &world));
    }

    #[test]
    fn binding_waits_for_last_release_and_charges_the_new_target_once() {
        use crate::{
            tech::calamity_class::ClassSnapshot,
            world::{game_hooks::TestOwner, heads::CalamityHead, Unit},
        };
        for last in [false, true] {
            let owner = TestOwner::default();
            let mut world = crate::World::new();
            let class = ClassSnapshot::default();
            let mut step = DisasterStep::fixture(&owner, &class, CalamityHead::empty().links);
            let (key, old) = world.units_mut().insert(Box::new(Unit::new(false)), false);
            if !last {
                world.units_mut().add_holder(key).unwrap();
            }
            let (new, target) = world.units_mut().insert(Box::new(Unit::new(false)), false);
            step.links.target_unit = Some(old);
            let mut release = Some(old);
            let pending = replace_target(&mut world, &mut step, &mut release, target);
            assert_eq!(pending.is_some(), last);
            assert_eq!(release, None);
            if last {
                assert_eq!(step.links.target_unit, Some(old));
                assert_eq!(world.units().holders(new), Some(1));
                world.units_mut().remove(key);
                assert!(replace_target(&mut world, &mut step, &mut release, target).is_none());
            } else {
                assert_eq!(world.units().holders(key), Some(1));
            }
            assert_eq!(step.links.target_unit, Some(target));
            assert_eq!(world.units().holders(new), Some(2));
        }
    }

    #[test]
    fn lightning_attaches_to_the_victim_only_for_2d_graphics() {
        let world = crate::World::new();
        let graphic = |kind| {
            Some(
                world
                    .shared
                    .graphic_effects
                    .fixture(ee_data::tables::EeDataGraphicEffectFields { kind, ..Default::default() }, None),
            )
        };
        assert_eq!(
            lightning(&world, [UnitHandle::fixture(5), UnitHandle::fixture(7)], graphic(8)).place,
            attached(UnitHandle::fixture(7))
        );
        assert_eq!(
            lightning(&world, [UnitHandle::fixture(5), UnitHandle::fixture(7)], graphic(0x40)).place,
            EffectPlace::BetweenUnits {
                from: Some(crate::ids::UnitHandle::fixture(5)),
                to: Some(crate::ids::UnitHandle::fixture(7))
            }
        );
    }
}

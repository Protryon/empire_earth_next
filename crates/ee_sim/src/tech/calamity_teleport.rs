//! Teleport gameplay. The original caster owns the two unreserved visuals.
//! Its current complex unit is the object that leaves and reenters the map.

use super::{calamity_class::ClassSnapshot, calamity_placement, calamity_record::EeCalamityLinks};
use crate::units::{
    rec,
    step::{StepUnit, UnitStep},
};
use crate::world::{
    effects::{EffectPlace, EffectRequest},
    game_hooks::GameWorld,
    outputs::MediaRequest,
};
use ee_base::math::um::{floor, lrintf};

pub(super) fn alive(owner: &dyn GameWorld, caster: u64) -> bool {
    rec::with_unit_in(owner, caster, |unit| unit.unit.mHitPoints > 0).unwrap_or(false)
}

/// Test the part's health and disable its current complex unit together.
/// The hold repeats SetDisabled with reason zero, leaving the original
/// reason intact if the caster is already disabled.
fn disable(owner: &dyn GameWorld, caster: u64, reason: i32) -> Option<crate::ids::UnitId> {
    let (key, change) = UnitStep::for_owner(owner, StepUnit::ComplexOf(caster), |step| {
        if rec::unit_in(step.world, caster)?.unit.mHitPoints <= 0 {
            return None;
        }
        Some((step.key?, step.set_disabled(true, reason)))
    })?;
    #[cfg(not(test))]
    if let Some(change) = change {
        crate::units::cu_misc::finish_disabled(
            &mut crate::units::cu_body::game::Game::for_owner(owner),
            change,
            true,
            reason,
        );
    }
    #[cfg(test)]
    let _ = change;
    Some(key)
}

fn enable(owner: &dyn GameWorld, source: StepUnit) {
    #[cfg(not(test))]
    crate::units::cu_misc::set_actor_disabled(
        &mut crate::units::cu_body::game::Game::for_owner(owner),
        source,
        false,
        0,
    );
    #[cfg(test)]
    UnitStep::for_owner(owner, source, |step| {
        let _ = step.set_disabled(false, 0);
    });
}

fn visual(caster: u64, graphic_effect: u64) -> EffectRequest<'static> {
    EffectRequest {
        graphic_effect,
        place: EffectPlace::Unit { unit: caster, keeps_unit: false, tag_point: 0, goal_index: 0 },
    }
}

pub(super) fn start(owner: &dyn GameWorld, caster: u64, class: &ClassSnapshot) -> bool {
    if disable(owner, caster, 0x10).is_none() {
        return false;
    }
    MediaRequest::effect(visual(caster, class.effects[0])).submit(owner);
    true
}

pub(super) fn hold(owner: &dyn GameWorld, caster: u64) {
    let Some(key) = disable(owner, caster, 0) else { return };
    let unit = UnitStep::for_owner(owner, StepUnit::Retained(key), |step| {
        let unit = step.world.units_mut().get_mut(key)?;
        let location = &unit.physical_model.location;
        unit.complex.mU0DC.x = location.x();
        unit.complex.mU0DC.y = location.y();
        Some(step.handle)
    });
    if let Some(unit) = unit {
        calamity_placement::off_map(owner, unit, 4);
    }
}

fn arrival_health(points: i32, share: f32) -> i32 {
    lrintf(points as f32 * share).max(1)
}

/// Read health only after the group reservation and arrival visual. Both
/// the effect and the health notification can deliver outputs immediately.
fn arrive(
    owner: &dyn GameWorld,
    caster: u64,
    class: &ClassSnapshot,
    (key, unit): (crate::ids::UnitId, u64),
    [x, y]: [f32; 2],
) -> bool {
    let tile = [floor(x) as u32, floor(y) as u32];
    let Some(transform) = calamity_placement::find_placement(owner, class, unit, tile) else { return false };
    calamity_placement::set_transformation(owner, unit, &transform);
    UnitStep::for_owner(owner, StepUnit::Retained(key), |step| {
        UnitStep::retained(step.world, key).reserve_destination([transform.x(), transform.y(), transform.z()]);
        step.world.emit_effect(visual(caster, class.effects[1]));
    });
    let Some(points) = rec::with_world_unit_in(owner, key, |_, _, unit| {
        arrival_health(unit.unit.mHitPoints, class.teleport_damage_share)
    }) else {
        return true;
    };
    #[cfg(not(test))]
    crate::units::eu_body::game::set_hit_points_in(owner, unit, i64::from(points));
    #[cfg(test)]
    UnitStep::for_owner(owner, StepUnit::Retained(key), |step| {
        step.world.units_mut().get_mut(key).unwrap().unit.mHitPoints = points;
    });
    enable(owner, StepUnit::Retained(key));
    true
}

/// The lifecycle driver checks the caster before playing its arrival sound.
/// Snapshot the fallback before either placement can change the unit.
pub(super) fn jump(owner: &dyn GameWorld, links: &EeCalamityLinks, class: &ClassSnapshot) {
    let caster = links.mCasterUnit as u64;
    let Some((origin, departure)) = rec::with_world_unit_in(owner, rec::UnitKey::ComplexOf(caster), |_, key, unit| {
        let point = &unit.complex.mU0DC;
        ((key, unit.as_handle()), [point.x, point.y])
    }) else {
        return;
    };
    let at = links.mTargetLocation;
    if arrive(owner, caster, class, origin, [at.x, at.y]) {
        return;
    }
    // Placement may change the current complex link. Retry on the new
    // part but retain the original one for a failed return.
    let current =
        rec::with_world_unit_in(owner, rec::UnitKey::ComplexOf(caster), |_, key, unit| (key, unit.as_handle()));
    if current.is_some_and(|unit| arrive(owner, caster, class, unit, departure)) {
        return;
    }
    #[cfg(not(test))]
    if let Some(unit) = rec::with_world_unit_in(owner, origin.0, |_, _, unit| unit.as_handle()) {
        crate::units::unit_calls::game::kill_for(owner, unit, true, false, false);
    }
}

pub(super) fn stop(owner: &dyn GameWorld, caster: u64) {
    enable(owner, StepUnit::ComplexOf(caster));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::{game_hooks::TestOwner, outputs::Output, Unit};

    #[test]
    fn caster_health_controls_departure_but_the_complex_part_keeps_the_fallback() {
        let owner: &dyn GameWorld = &TestOwner::default();
        let (head, part, caster) = owner.update(|world| {
            let mut unit = Box::new(Unit::new(true));
            unit.physical_model.location.m[0][3] = 7.25;
            unit.physical_model.location.m[1][3] = 8.75;
            let (head, _) = world.units_mut().insert(unit, false);
            let mut part = Box::new(Unit::new(false));
            part.unit.mComplexUnit = Some(head);
            part.unit.mHitPoints = 0;
            let (part, caster) = world.units_mut().insert(part, false);
            (head, part, caster)
        });
        let class = ClassSnapshot { effects: [89, 90, 0, 0], ..Default::default() };
        assert!(!alive(owner, caster));
        assert!(!start(owner, caster, &class));
        owner.update(|w| w.units_mut().get_mut(part).unwrap().unit.mHitPoints = 2);
        assert!(alive(owner, caster));
        assert!(start(owner, caster, &class));
        assert_eq!(
            owner.update(crate::World::take_outputs).unwrap(),
            [Output::Effect { request: visual(caster, 89), reserved: None }]
        );
        hold(owner, caster);
        owner.inspect(|w| {
            let cx = &w.units().get(head).unwrap().complex;
            assert!(cx.mIsDisabled);
            assert_eq!(cx.mDisabledReason, 0x10);
            assert_eq!([cx.mU0DC.x, cx.mU0DC.y], [7.25, 8.75]);
        });
        stop(owner, caster);
        assert!(!owner.inspect(|w| w.units().get(head).unwrap().complex.mIsDisabled));
    }

    #[test]
    fn arrival_rounds_the_damage_share_to_even_and_leaves_at_least_one_point() {
        assert_eq!(arrival_health(5, 0.5), 2);
        assert_eq!(arrival_health(7, 0.5), 4);
        assert_eq!(arrival_health(1, 0.1), 1);
    }
}

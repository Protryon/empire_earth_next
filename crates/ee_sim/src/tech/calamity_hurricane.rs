//! A hurricane follows its storm unit. Sound tracks the previous position,
//! while this tick's strikes use the position sampled after the sound update.

use super::{
    calamity_class::ClassSnapshot,
    calamity_record::{DisasterStep, EeCalamityFields, OrderObservation},
    calamity_storm,
};
#[cfg(not(test))]
use super::{calamity_damage, calamity_record::OrderMedia};
#[cfg(not(test))]
use crate::game_ids::EECalamityEnum as Calamity;
use ee_base::math::{types::Ge3DPoint, um::lrintf};

fn launch_point(class: &ClassSnapshot, fields: &mut EeCalamityFields, mut target: Ge3DPoint) -> Option<Ge3DPoint> {
    fields.mHeight = class.start_size;
    target.z += fields.mHeight;
    class.effects[0].is_some().then_some(target)
}

pub(super) fn start(step: &mut DisasterStep<'_>, sim_world: &mut crate::World) -> bool {
    let Some(at) = launch_point(step.class, &mut step.fields, step.links.mTargetLocation) else {
        return true;
    };
    step.commit(sim_world);
    // Admission holds the caster through media loading and Start.
    if step.links.mCasterUnit.is_some() {
        if step.capture {
            OrderObservation::StartPoint(at).emit(step.owner, sim_world);
        }
        calamity_storm::launch(step, at, sim_world);
    }
    true
}

fn ready(class: &ClassSnapshot, age: f32) -> bool {
    class.effects[0].is_none() || age >= class.storm_delay as f32
}

#[derive(Debug, PartialEq)]
pub(super) struct Strike {
    pub(super) damage: i32,
    pub(super) remainder: i32,
}

/// The total is visible during damage callbacks. Only afterwards does the
/// remainder replace it. Both rounding operations use the unrounded sum.
fn advance_timer(class: &ClassSnapshot, fields: &mut EeCalamityFields, elapsed: f32) -> Option<Strike> {
    let time = fields.mIntPlaceHolder1 as f32 + elapsed;
    fields.mIntPlaceHolder1 = lrintf(time);
    let tick = class.storm_tick_time as f32;
    if time >= tick {
        let ticks = lrintf(time / tick);
        Some(Strike { damage: class.damage.wrapping_mul(ticks), remainder: lrintf(time - tick * ticks as f32) })
    } else {
        None
    }
}

#[cfg(not(test))]
fn track(step: &mut DisasterStep<'_>, elapsed: f32, sim_world: &mut crate::World) {
    let handle = step.handle;
    // Creation and save repair both retain the target until Stop. Its
    // presence selects the sound before we sample its current position.
    if step.links.mTargetUnit.is_none() {
        let created = calamity_storm::create(step, sim_world);
        if step.capture {
            OrderObservation::CreateStorm(created).emit(step.owner, sim_world);
        }
        OrderMedia::StartSound { handle }.emit(step.owner, sim_world);
    } else {
        OrderMedia::UpdateSound { handle, secondary: false }.emit(step.owner, sim_world);
    }
    calamity_damage::hurricane(step, elapsed, sim_world);
}

/// Sample the current part after the sound callback, in the same edit
/// that collects the strike candidates. Publish the full elapsed timer
/// for observers and leave its remainder until all hits are delivered.
pub(super) fn sample(world: &mut crate::World, step: &mut DisasterStep<'_>, elapsed: f32) -> Option<Strike> {
    let key = crate::units::rec::unit_in(world, step.links.mTargetUnit)?.unit.mComplexUnit?;
    let storm = world.units_mut().get_mut(key)?;
    storm.complex.mIsDeletable = false;
    step.links.mTargetLocation = crate::units::pm::position(&storm.physical_model.location);
    let strike = advance_timer(step.class, &mut step.fields, elapsed)?;
    step.commit_in(world);
    Some(strike)
}

#[cfg(not(test))]
pub(super) fn update(step: &mut DisasterStep<'_>, elapsed: f32, sim_world: &mut crate::World) -> i32 {
    // Test the previous age, including on the last tick of the cast.
    if ready(step.class, step.fields.mTimeAlive) {
        track(step, elapsed, sim_world);
    }
    let age = super::calamity::update_time_alive(step.fields.mTimeAlive, elapsed, step.class.lifetime);
    step.fields.mTimeAlive = age.time_alive;
    if age.done {
        7
    } else {
        0
    }
}

/// Both storm and volcano units are retained until after the sounds stop.
/// Keep the link visible through death, deselection and final release.
#[cfg(not(test))]
pub(super) fn stop(step: &mut DisasterStep<'_>, sim_world: &mut crate::World) {
    let handle = step.handle;
    match step.class.kind {
        Some(Calamity::kCalamityHurricane) => OrderMedia::StopSounds { handle },
        Some(Calamity::kCalamityVolcano) => OrderMedia::StopPrimary { handle },
        _ => unreachable!("unexpected disaster unit"),
    }
    .emit(step.owner, sim_world);
    if let Some(target) = step.links.mTargetUnit {
        super::calamity_volcano::kill_target(step.owner, target, sim_world);
        crate::units::cu_fwd_view::release_unit_ref_in(step.owner, Some(target), sim_world);
        step.fields.mTargetUnitID = u32::MAX;
        step.fields.mHasTargetUnit = false;
        step.links.mTargetUnit = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::graphic_effects::GraphicEffectId;

    #[test]
    fn height_is_saved_even_without_the_delayed_launch() {
        let mut class = ClassSnapshot { start_size: 2., storm_delay: 90, ..Default::default() };
        let mut fields = EeCalamityFields::default();
        let at = Ge3DPoint::new(1., 2., 3.);
        assert_eq!(launch_point(&class, &mut fields, at), None);
        assert_eq!(fields.mHeight, 2.);
        assert!(ready(&class, 0.));
        class.effects[0] = GraphicEffectId::from_handle(91);
        assert_eq!(launch_point(&class, &mut fields, at), Some(Ge3DPoint::new(1., 2., 5.)));
        assert!(!ready(&class, 89.));
        assert!(ready(&class, 90.));
    }

    #[test]
    fn storm_sampling_uses_the_relinked_part_and_only_advances_for_a_live_generation() {
        use crate::world::{game_hooks::TestOwner, heads::CalamityHead, Unit};
        let mut world = crate::World::new();
        let mut storm = Box::new(Unit::new(true));
        storm.complex.mIsDeletable = true;
        storm.physical_model.location.m[0][3] = 5.5;
        let (key, _) = world.units_mut().insert_unit(storm, false);
        let (part, target) = world.units_mut().insert_unit(Box::new(Unit::new(false)), false);
        let class = ClassSnapshot { damage: 4, storm_tick_time: 30, ..Default::default() };
        let owner = TestOwner::default();
        let mut step = DisasterStep::fixture(&owner, &class, CalamityHead::empty().links);
        step.links.mTargetUnit = Some(target);
        assert_eq!(sample(&mut world, &mut step, 25.), None);
        world.units_mut().get_mut(part).unwrap().unit.mComplexUnit = Some(key);
        assert_eq!(sample(&mut world, &mut step, 10.), None);
        assert_eq!(step.fields.mIntPlaceHolder1, 10);
        assert_eq!(step.links.mTargetLocation.x, 5.5);
        assert!(!world.units().get(key).unwrap().complex.mIsDeletable);
        assert_eq!(sample(&mut world, &mut step, 25.), Some(Strike { damage: 4, remainder: 5 }));
        assert_eq!(step.fields.mIntPlaceHolder1, 35);
        world.units_mut().remove(key);
        world.units_mut().insert_unit(Box::new(Unit::new(true)), false);
        assert_eq!(sample(&mut world, &mut step, 30.), None);
        assert_eq!(step.fields.mIntPlaceHolder1, 35);
    }

    #[test]
    fn storm_damage_combines_ticks_and_rounds_the_signed_remainder() {
        let class = ClassSnapshot { damage: 7, storm_tick_time: 300, ..Default::default() };
        let mut fields = EeCalamityFields { mIntPlaceHolder1: 250, ..Default::default() };
        let strike = advance_timer(&class, &mut fields, 400.).unwrap();
        assert_eq!(fields.mIntPlaceHolder1, 650);
        assert_eq!(strike, Strike { damage: 14, remainder: 50 });
        fields.mIntPlaceHolder1 = strike.remainder;
        assert_eq!(advance_timer(&class, &mut fields, 249.75), None);
        assert_eq!(fields.mIntPlaceHolder1, 300);
        assert_eq!(advance_timer(&class, &mut fields, 150.), Some(Strike { damage: 14, remainder: -150 }));
    }
}

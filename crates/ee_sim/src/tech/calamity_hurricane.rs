//! A hurricane follows its storm unit. Sound tracks the previous position,
//! while this tick's strikes use the position sampled after the sound update.

use super::{
    calamity_class::ClassSnapshot,
    calamity_record::{DisasterStep, EeCalamityFields, OrderObservation},
    calamity_storm,
};
#[cfg(not(test))]
use super::{calamity_damage, calamity_record::OrderMedia};
use ee_base::math::{types::Ge3DPoint, um::lrintf};

fn launch_point(class: &ClassSnapshot, fields: &mut EeCalamityFields, mut target: Ge3DPoint) -> Option<Ge3DPoint> {
    fields.mHeight = class.start_size;
    target.z += fields.mHeight;
    (class.effects[0] != 0).then_some(target)
}

pub(super) fn start(step: &mut DisasterStep<'_>) -> bool {
    let Some(at) = launch_point(step.class, &mut step.fields, step.links.mTargetLocation) else {
        return true;
    };
    step.commit();
    // Admission holds the caster through media loading and Start.
    if step.links.mCasterUnit != 0 {
        if step.capture {
            OrderObservation::StartPoint(at).emit(step.owner);
        }
        calamity_storm::launch(step, at);
    }
    true
}

fn ready(class: &ClassSnapshot, age: f32) -> bool {
    class.effects[0] == 0 || age >= class.storm_delay as f32
}

#[derive(Debug, PartialEq)]
struct Strike {
    damage: i32,
    remainder: i32,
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
fn track(step: &mut DisasterStep<'_>, elapsed: f32) {
    let handle = step.handle;
    // Creation and save repair both retain the target until Stop. Its
    // presence selects the sound before we sample its current position.
    if step.links.mTargetUnit == 0 {
        let created = calamity_storm::create(step);
        if step.capture {
            OrderObservation::CreateStorm(created).emit(step.owner);
        }
        OrderMedia::StartSound { handle }.emit(step.owner);
    } else {
        OrderMedia::UpdateSound { handle, secondary: false }.emit(step.owner);
    }
    let Some(at) = calamity_storm::prepare(step) else { return };
    step.links.mTargetLocation = at;
    if let Some(strike) = advance_timer(step.class, &mut step.fields, elapsed) {
        step.commit();
        calamity_damage::hurricane(step, strike.damage);
        step.fields.mIntPlaceHolder1 = strike.remainder;
    }
}

#[cfg(not(test))]
pub(super) fn update(step: &mut DisasterStep<'_>, elapsed: f32) -> i32 {
    // Test the previous age, including on the last tick of the cast.
    if ready(step.class, step.fields.mTimeAlive) {
        track(step, elapsed);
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
pub(super) fn stop(step: &mut DisasterStep<'_>) {
    use super::calamity_update::kind;
    let handle = step.handle;
    match step.class.kind {
        kind::HURRICANE => OrderMedia::StopSounds { handle },
        kind::VOLCANO => OrderMedia::StopPrimary { handle },
        _ => unreachable!("unexpected disaster unit"),
    }
    .emit(step.owner);
    let target = step.links.mTargetUnit as u64;
    if target != 0 {
        super::calamity_volcano::kill_target(step.owner, target);
        crate::units::cu_fwd_view::release_unit_ref_in(step.owner, target);
        step.fields.mTargetUnitID = u32::MAX;
        step.fields.mHasTargetUnit = false;
        step.links.mTargetUnit = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn height_is_saved_even_without_the_delayed_launch() {
        let mut class = ClassSnapshot { start_size: 2., storm_delay: 90, ..Default::default() };
        let mut fields = EeCalamityFields::default();
        let at = Ge3DPoint::new(1., 2., 3.);
        assert_eq!(launch_point(&class, &mut fields, at), None);
        assert_eq!(fields.mHeight, 2.);
        assert!(ready(&class, 0.));
        class.effects[0] = 91;
        assert_eq!(launch_point(&class, &mut fields, at), Some(Ge3DPoint::new(1., 2., 5.)));
        assert!(!ready(&class, 89.));
        assert!(ready(&class, 90.));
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

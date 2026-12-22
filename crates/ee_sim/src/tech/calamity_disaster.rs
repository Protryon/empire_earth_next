//! A meteor storm schedules launches against the previous launch deadline
//! and sounds against the current age. A volcano can erupt on its final tick.

use super::{
    calamity_class::ClassSnapshot,
    calamity_record::{DisasterStep, EeCalamityFields},
};

#[cfg(not(test))]
use super::{
    calamity_meteor,
    calamity_record::{OrderMedia, OrderObservation},
    calamity_storm as storm,
    calamity_update::kind,
};

pub(super) fn start_meteor(step: &mut DisasterStep<'_>) -> bool {
    step.fields.mFloatPlaceHolder1 = 100.;
    step.fields.mFloatPlaceHolder2 = 0.;
    true
}

#[derive(Debug, PartialEq, Eq)]
enum MeteorTick {
    Finished,
    Waiting,
    Launch,
}

fn meteor_tick(fields: &EeCalamityFields, lifetime: f32) -> MeteorTick {
    if fields.mTimeAlive < lifetime {
        if fields.mTimeAlive > fields.mFloatPlaceHolder1 {
            MeteorTick::Launch
        } else {
            MeteorTick::Waiting
        }
    } else {
        MeteorTick::Finished
    }
}

/// Advance by one interval even if several launches are overdue.
fn schedule_launch(fields: &mut EeCalamityFields, class: &ClassSnapshot, random: f32) {
    let min = class.meteor_minimum_interval;
    fields.mFloatPlaceHolder1 += min + (class.meteor_maximum_interval - min) * random;
}

fn sound_delay(random: f32) -> f32 {
    random * (2000. - 500.) + 500.
}

#[cfg(not(test))]
fn meteor_storm(
    step: &mut DisasterStep<'_>,
    random: &ee_base::random::RandomStream,
    sim_world: &mut crate::World,
) -> i32 {
    match meteor_tick(&step.fields, step.class.lifetime) {
        MeteorTick::Finished => return 7,
        MeteorTick::Waiting => return 0,
        MeteorTick::Launch => {}
    }
    let owner = step.owner;
    if step.capture {
        OrderObservation::LaunchMeteor.emit(owner, sim_world);
    }
    calamity_meteor::launch(owner, step.class, &step.links, random, sim_world);
    let draw = random.generate();
    if step.capture {
        OrderObservation::RandomGenerate(draw).emit(owner, sim_world);
    }
    schedule_launch(&mut step.fields, step.class, draw);
    let time = step.fields.mTimeAlive;
    if step.fields.mFloatPlaceHolder2 < time {
        step.commit(sim_world);
        OrderMedia::PlayAtTarget { handle: step.handle }.emit(owner, sim_world);
        let delay = sound_delay(random.generate());
        if step.capture {
            OrderObservation::RandomRange(delay).emit(owner, sim_world);
        }
        step.fields.mFloatPlaceHolder2 = delay + time;
    }
    0
}

fn volcano_result(class: &ClassSnapshot, time: f32, effect: i32) -> i32 {
    if time > class.lifetime {
        7
    } else {
        effect
    }
}

#[cfg(not(test))]
pub(super) fn update(
    step: &mut DisasterStep<'_>,
    elapsed: f32,
    random: &ee_base::random::RandomStream,
    sim_world: &mut crate::World,
) -> i32 {
    let time = step.fields.mTimeAlive + elapsed;
    if step.class.kind == kind::VOLCANO {
        OrderMedia::UpdateSound { handle: step.handle, secondary: false }.emit(step.owner, sim_world);
    }
    step.fields.mTimeAlive = time;
    match step.class.kind {
        kind::METEOR_STORM => {
            step.commit(sim_world);
            meteor_storm(step, random, sim_world)
        }
        kind::VOLCANO => {
            let effect = storm::bind_target(step, storm::Target::CheckVolcano, sim_world);
            volcano_result(step.class, time, effect)
        }
        _ => unreachable!("unexpected disaster class"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meteor_deadlines_use_the_prior_launch_and_current_sound_time() {
        let class = ClassSnapshot {
            lifetime: 3000.,
            meteor_minimum_interval: 100.,
            meteor_maximum_interval: 300.,
            ..Default::default()
        };
        let mut fields = EeCalamityFields { mTimeAlive: 50., ..Default::default() };
        assert_eq!(meteor_tick(&fields, class.lifetime), MeteorTick::Launch);
        schedule_launch(&mut fields, &class, 0.5);
        assert_eq!(fields.mFloatPlaceHolder1, 200.);
        assert_eq!(sound_delay(0.2) + fields.mTimeAlive, 850.);
        fields.mTimeAlive = 200.;
        assert_eq!(meteor_tick(&fields, class.lifetime), MeteorTick::Waiting);
        fields.mTimeAlive = 2999.;
        assert_eq!(meteor_tick(&fields, class.lifetime), MeteorTick::Launch);
        schedule_launch(&mut fields, &class, 0.5);
        assert_eq!(fields.mFloatPlaceHolder1, 400.);
        fields.mTimeAlive = 3000.;
        assert_eq!(meteor_tick(&fields, class.lifetime), MeteorTick::Finished);
    }

    #[test]
    fn volcano_preserves_effect_result_until_strictly_past_lifetime() {
        let class = ClassSnapshot { lifetime: 8000., volcano_delay: 1000, ..Default::default() };
        assert_eq!(volcano_result(&class, 1010., 3), 3);
        assert_eq!(volcano_result(&class, 8000., 3), 3);
        assert_eq!(volcano_result(&class, 8010., 3), 7);
    }
}

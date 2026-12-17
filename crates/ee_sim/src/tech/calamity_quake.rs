//! An earthquake propagates from the caster to the epicenter, then outward.
//! Travel and duration use seconds. Damage accumulates rounded milliseconds.

use super::{
    calamity_class::ClassSnapshot,
    calamity_quake_fx as fx,
    calamity_record::{DisasterStep, EeCalamityFields, OrderMedia},
    ftol,
};
use ee_base::math::um::lrintf;

pub(super) fn start(step: &mut DisasterStep<'_>) -> bool {
    fx::source(step);
    step.commit();
    OrderMedia::StartSound { handle: step.handle }.emit(step.owner);
    step.fields.mBoolPlaceHolder1 = false;
    true
}

fn damage_factor(world: &crate::World) -> f32 {
    let variant = crate::world::view::game_variant(world);
    if crate::world::WorldView::from_world(world).is_some() {
        return variant.expect("active world game variant").mEarthquakeDamageFactor;
    }
    variant.map_or(1., |v| v.mEarthquakeDamageFactor)
}

struct Wave {
    seconds: f32,
    radius: f32,
    open_cracks: bool,
    finished: bool,
}

impl Wave {
    fn advance(class: &ClassSnapshot, fields: &EeCalamityFields, elapsed: f32) -> Self {
        let seconds = elapsed * 0.001;
        let delay = fields.mFloatPlaceHolder2;
        let time = fields.mTimeAlive * 0.001;
        // The radius uses the previous age. Crossing tests add two rounded
        // second values, independently of the saved millisecond age.
        let new_time = time + seconds;
        let front = (time - delay) * class.quake_speed;
        // Windows min/max take the second operand on ties and NaNs.
        let radius = if front < class.radius { front } else { class.radius };
        Self {
            seconds,
            radius: if 0. > radius { 0. } else { radius },
            open_cracks: new_time >= delay && !fields.mBoolPlaceHolder1,
            finished: delay + class.quake_duration < new_time,
        }
    }
}

/// Count the whole tick that opens the cracks. At exact equality the
/// accumulated time waits until the next update.
fn damage(class: &ClassSnapshot, fields: &mut EeCalamityFields, elapsed: f32, factor: f32) -> Option<i32> {
    if !fields.mBoolPlaceHolder1 {
        return None;
    }
    let counter = &mut fields.mIntPlaceHolder1;
    *counter = counter.wrapping_add(lrintf(elapsed));
    let interval = class.quake_tick_time;
    if *counter <= interval {
        return None;
    }
    let ticks = counter.checked_div(interval).unwrap_or(0);
    let amount = ftol(factor * class.damage as f32 * ticks as f32);
    *counter = counter.wrapping_sub(interval.wrapping_mul(ticks));
    Some(amount)
}

fn volume(class: &ClassSnapshot, active: bool) -> f32 {
    let volume = if active { class.quake_quake_volume } else { class.quake_volume };
    volume.clamp(0., 1.)
}

#[cfg(not(test))]
pub(super) fn update(step: &mut DisasterStep<'_>, elapsed: f32) -> i32 {
    let (factor, continent) = step.owner.inspect(|world| {
        let caster = step.links.mCasterUnit as u64;
        (damage_factor(world), crate::astar::cm_inline::unit_non_space_region(world, caster))
    });
    let time_alive = step.fields.mTimeAlive + elapsed;
    let wave = Wave::advance(step.class, &step.fields, elapsed);
    if wave.open_cracks {
        fx::cracks(step);
        step.fields.mBoolPlaceHolder1 = true;
    }
    let amount = damage(step.class, &mut step.fields, elapsed, factor);
    step.commit();
    if let Some(amount) = amount {
        super::calamity_damage::earthquake(step, continent, wave.radius, amount);
    }
    fx::camera(step, wave.seconds);
    step.commit();
    let volume = volume(step.class, step.fields.mBoolPlaceHolder1);
    OrderMedia::QuakeSound { handle: step.handle, volume }.emit(step.owner);
    step.fields.mTimeAlive = time_alive;
    if wave.finished {
        7
    } else {
        0
    }
}

#[cfg(not(test))]
pub(super) fn stop(step: &mut DisasterStep<'_>) {
    OrderMedia::StopSounds { handle: step.handle }.emit(step.owner);
}

#[cfg(test)]
mod tests {
    use super::*;
    use ee_data::tables::{EeDataGameVariantFields, SimulationData};

    fn quake() -> ClassSnapshot {
        ClassSnapshot {
            damage: 10,
            quake_tick_time: 100,
            quake_duration: 5.,
            radius: 4.,
            quake_speed: 2.,
            quake_volume: 0.5,
            quake_quake_volume: 2.,
            ..Default::default()
        }
    }

    #[test]
    fn damage_uses_the_world_variant_and_carries_remainder() {
        let mut world = crate::World::new();
        assert_eq!(damage_factor(&world), 1.);
        let mut data = SimulationData::default();
        data.variants.push(EeDataGameVariantFields { mEarthquakeDamageFactor: 1.5, ..Default::default() });
        world.install_data(std::sync::Arc::new(data));
        let class = quake();
        let mut fields = EeCalamityFields {
            mTimeAlive: 2000.,
            mFloatPlaceHolder2: 1.,
            mIntPlaceHolder1: 150,
            mBoolPlaceHolder1: true,
            ..Default::default()
        };
        let wave = Wave::advance(&class, &fields, 1000.);
        assert_eq!(wave.seconds, 1.);
        assert_eq!(wave.radius, 2.);
        assert!(!wave.open_cracks);
        assert!(!wave.finished);
        assert_eq!(damage(&class, &mut fields, 1000., damage_factor(&world)), Some(165));
        assert_eq!(fields.mIntPlaceHolder1, 50);
        assert_eq!(volume(&class, true), 1.);
        fields.mTimeAlive = 5999.;
        assert!(Wave::advance(&class, &fields, 2.).finished);
    }

    #[test]
    fn crack_crossing_counts_the_full_tick_but_damage_waits_past_equality() {
        let mut fields = EeCalamityFields { mTimeAlive: 450., mFloatPlaceHolder2: 0.5, ..Default::default() };
        let class = quake();
        assert!(!Wave::advance(&class, &fields, 40.).open_cracks);
        assert_eq!(volume(&class, false), 0.5);
        assert_eq!(damage(&class, &mut fields, 40., 1.), None);
        fields.mTimeAlive += 40.;
        let wave = Wave::advance(&class, &fields, 40.);
        assert!(wave.open_cracks);
        assert_eq!(wave.radius, 0.);
        fields.mBoolPlaceHolder1 = true;
        assert_eq!(damage(&class, &mut fields, 40., 1.), None);
        assert_eq!(fields.mIntPlaceHolder1, 40);
        assert_eq!(damage(&class, &mut fields, 60., 1.), None);
        assert_eq!(damage(&class, &mut fields, 1., 1.), Some(10));
        assert_eq!(fields.mIntPlaceHolder1, 1);
    }
}

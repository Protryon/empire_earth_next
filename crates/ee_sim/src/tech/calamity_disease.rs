//! Fire and plague bind their helper during reset. Leprosy and the two
//! staged area casts bind it at start. The basic area cast waits for impact.

use super::{
    calamity_disease_fx as fx, calamity_infection as infection,
    calamity_record::{EeCalamityFields, InfectionStep, OrderMedia},
    calamity_update::kind,
};

#[cfg(not(test))]
use super::{calamity_record::OrderObservation, calamity_spread};

pub(super) fn start(step: &mut InfectionStep<'_>) -> bool {
    let handle = step.handle;
    let sound = OrderMedia::StartSound { handle };
    match step.class.kind {
        kind::FIRE | kind::PLAGUE => {
            let started = step.owner.update(|world| fx::targeted(world, step));
            if !started {
                return false;
            }
            if step.class.kind == kind::FIRE && step.class.sounds[0] != 0 {
                sound.emit(step.owner);
            }
        }
        kind::LEPROSY | kind::AE_EXTRA_DAMAGE | kind::AE_MIND_CONTROL => {
            // With no initial target, creation installs the helper without
            // invoking any unit callbacks that could remove it.
            step.fields.mIntPlaceHolder1 = infection::create(step, 0);
            step.commit();
            if step.class.kind == kind::LEPROSY {
                fx::leprosy(step);
                sound.emit(step.owner);
            } else {
                // Launch reserves a handle but only the impact is retained for destruction.
                let at = fx::area_effect(step, fx::AreaPhase::Launch).map(|(at, _)| at).unwrap_or_default();
                OrderMedia::StartAt { handle, at }.emit(step.owner);
            }
        }
        kind::AREA_EFFECT => {
            let Some((_, effect)) = fx::area_effect(step, fx::AreaPhase::Launch) else { return false };
            step.links.mEffectHandle.mValue = effect;
            step.commit();
            if step.class.sounds[0] != 0 {
                sound.emit(step.owner);
            }
        }
        _ => unreachable!("unexpected contagion class"),
    }
    true
}

pub(super) fn ticking_helper(class: i32, fields: &EeCalamityFields) -> Option<i32> {
    if class == kind::AREA_EFFECT && !fields.mBoolPlaceHolder1 {
        return None;
    }
    let id = fields.mIntPlaceHolder1;
    (id != -1).then_some(id)
}

fn impact_due(fields: &EeCalamityFields, delay: u32) -> bool {
    !fields.mBoolPlaceHolder1 && fields.mTimeAlive >= delay as f32
}

fn spread_due(fields: &EeCalamityFields, time: i32) -> bool {
    !fields.mBoolPlaceHolder2 && fields.mTimeAlive >= time as f32
}

#[cfg(not(test))]
pub(super) fn update(step: &mut InfectionStep<'_>, elapsed: f32) -> i32 {
    let class = step.class;
    let handle = step.handle;
    let sound = || OrderMedia::UpdateSound { handle, secondary: false };
    if class.kind == kind::FIRE && class.sounds[0] != 0 {
        sound().emit(step.owner);
    }
    // The helper sees the old age. Process impact even on the final tick.
    let age = super::calamity::update_time_alive(step.fields.mTimeAlive, elapsed, class.lifetime);
    if let Some(id) = ticking_helper(class.kind, &step.fields) {
        infection::update(step, id, elapsed);
    }
    step.fields.mTimeAlive = age.time_alive;
    step.commit();
    match class.kind {
        kind::FIRE | kind::PLAGUE => {}
        kind::LEPROSY => {
            if impact_due(&step.fields, class.area_delay) {
                calamity_spread::apply(step);
                step.fields.mBoolPlaceHolder1 = true;
                step.commit();
            }
            sound().emit(step.owner);
        }
        kind::AREA_EFFECT => {
            if class.sounds[0] != 0 {
                sound().emit(step.owner);
            }
            if impact_due(&step.fields, class.area_delay) {
                let id = infection::create(step, 0);
                if step.capture {
                    OrderObservation::CreateHelper(id).emit(step.owner);
                }
                step.fields.mIntPlaceHolder1 = id;
                step.commit();
                calamity_spread::apply(step);
                step.fields.mBoolPlaceHolder1 = true;
            }
        }
        kind::AE_EXTRA_DAMAGE | kind::AE_MIND_CONTROL => {
            if class.sounds[0] != 0 {
                sound().emit(step.owner);
            }
            if impact_due(&step.fields, class.area_delay) {
                step.fields.mBoolPlaceHolder1 = true;
                step.commit();
                if let Some((_, effect)) = fx::area_effect(step, fx::AreaPhase::Impact) {
                    step.links.mEffectHandle.mValue = effect;
                    step.commit();
                }
            }
            // This timer is independent of the placement delay.
            if spread_due(&step.fields, class.area_time2) {
                step.fields.mBoolPlaceHolder2 = true;
                step.commit();
                calamity_spread::apply(step);
            }
        }
        _ => unreachable!("unexpected contagion class"),
    }
    if age.done {
        7
    } else {
        0
    }
}

#[cfg(not(test))]
pub(super) fn stop(step: &mut InfectionStep<'_>) {
    let id = step.fields.mIntPlaceHolder1;
    let effect = step.links.mEffectHandle.mValue;
    if matches!(step.class.kind, kind::AREA_EFFECT | kind::AE_EXTRA_DAMAGE | kind::AE_MIND_CONTROL) && effect != 0 {
        if step.capture {
            OrderObservation::DestroyEffect(effect).emit(step.owner);
        }
        step.owner.update(|world| world.destroy_effect(crate::world::effects::EffectHandle(effect)));
        step.links.mEffectHandle.mValue = 0;
        step.commit();
    }
    OrderMedia::StopSounds { handle: step.handle }.emit(step.owner);
    infection::destroy(step, id);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_basic_area_waits_for_impact_to_tick_its_helper() {
        let mut fields = EeCalamityFields { mIntPlaceHolder1: 0, ..Default::default() };
        assert_eq!(ticking_helper(kind::AREA_EFFECT, &fields), None);
        for class in [kind::FIRE, kind::PLAGUE, kind::LEPROSY, kind::AE_EXTRA_DAMAGE, kind::AE_MIND_CONTROL] {
            assert_eq!(ticking_helper(class, &fields), Some(0));
        }
        fields.mBoolPlaceHolder1 = true;
        assert_eq!(ticking_helper(kind::AREA_EFFECT, &fields), Some(0));
        fields.mIntPlaceHolder1 = -1;
        assert_eq!(ticking_helper(kind::AREA_EFFECT, &fields), None);
    }

    #[test]
    fn staged_area_timers_can_fire_together_or_in_reverse_order_once() {
        let mut fields = EeCalamityFields { mTimeAlive: 600., ..Default::default() };
        assert!(impact_due(&fields, 600));
        assert!(spread_due(&fields, 600));
        assert!(!impact_due(&fields, 601));
        fields.mBoolPlaceHolder2 = true;
        fields.mTimeAlive += 1.;
        assert!(impact_due(&fields, 601));
        assert!(!spread_due(&fields, 600));
        fields.mBoolPlaceHolder1 = true;
        assert!(!impact_due(&fields, 601));
    }
}

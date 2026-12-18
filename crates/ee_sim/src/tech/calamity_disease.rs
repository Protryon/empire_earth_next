//! Fire and plague bind their helper during reset. Leprosy and the two
//! staged area casts bind it at start. The basic area cast waits for impact.

use super::{
    calamity_disease_fx as fx,
    calamity_record::{EeCalamityFields, OrderMedia, UnitSpell},
    calamity_update::kind,
};

use super::{calamity_infection as infection, calamity_record::OrderObservation, calamity_spread};

#[cfg(test)]
pub(super) fn start(step: &mut UnitSpell<'_>, sim_world: &mut crate::World) -> bool {
    let mut launch = step.owner.update(|world| fx::Launch::prepare(world, step));
    match &mut launch {
        fx::Launch::Area(area) => area.observe(step.owner, sim_world),
        fx::Launch::Scatter(scatter) => scatter.release(step.owner),
        fx::Launch::Targeted(_) => {}
    }
    finish_start(step, launch, sim_world)
}

pub(super) fn finish_start(step: &mut UnitSpell<'_>, launch: fx::Launch, sim_world: &mut crate::World) -> bool {
    let handle = step.handle;
    let sound = OrderMedia::StartSound { handle };
    let owner = step.owner;
    match launch {
        fx::Launch::Targeted(false) => return false,
        fx::Launch::Targeted(true) => {
            if step.class.kind == kind::FIRE && step.class.sounds[0] != 0 {
                sound.emit(owner, sim_world);
            }
        }
        fx::Launch::Scatter(scatter) => {
            debug_assert!(scatter.exhausted());
            sound.emit(owner, sim_world);
        }
        fx::Launch::Area(area) => {
            let placed = area.result();
            if step.class.kind == kind::AREA_EFFECT {
                let Some((_, effect)) = placed else {
                    return false;
                };
                step.links.mEffectHandle.mValue = effect;
                step.commit(sim_world);
                if step.class.sounds[0] != 0 {
                    sound.emit(owner, sim_world);
                }
            } else {
                // Only the impact is retained for staged spells.
                let at = placed.map(|(at, _)| at).unwrap_or_default();
                OrderMedia::StartAt { handle, at }.emit(owner, sim_world);
            }
        }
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

#[derive(Debug, PartialEq, Eq)]
enum Phase {
    Helper(i32),
    Advance,
    Targets,
    Impact,
    Spread,
    Done,
}

fn due(step: &UnitSpell<'_>) -> Phase {
    let class = step.class;
    let impact = impact_due(&step.fields, class.area_delay);
    match class.kind {
        kind::LEPROSY | kind::AREA_EFFECT if impact => Phase::Spread,
        kind::AE_EXTRA_DAMAGE | kind::AE_MIND_CONTROL if impact => Phase::Impact,
        kind::AE_EXTRA_DAMAGE | kind::AE_MIND_CONTROL if spread_due(&step.fields, class.area_time2) => Phase::Spread,
        kind::FIRE
        | kind::PLAGUE
        | kind::LEPROSY
        | kind::AREA_EFFECT
        | kind::AE_EXTRA_DAMAGE
        | kind::AE_MIND_CONTROL => Phase::Done,
        _ => unreachable!("unexpected contagion class"),
    }
}

fn advance(step: &mut UnitSpell<'_>, time: f32, sim_world: &mut crate::World) -> Phase {
    step.fields.mTimeAlive = time;
    step.commit_in(sim_world);
    due(step)
}

pub(super) enum Event {
    Helper(i32, Option<super::contagion_store::ActiveHelper>),
    Sound,
    Placed(ee_base::math::types::Ge3DPoint, u32),
    Announce(Option<i32>),
    Target(calamity_spread::Spread),
    Done,
}

pub(super) struct Disease {
    phase: Phase,
    returning: Option<super::contagion_store::ActiveHelper>,
    candidates: Option<Vec<u64>>,
    age: super::calamity::EeCalamityAge,
    area_sound: bool,
}

impl Disease {
    pub(super) fn begin(step: &mut UnitSpell<'_>, elapsed: f32, sim_world: &mut crate::World) -> Self {
        let owner = step.owner;
        let class = step.class;
        let handle = step.handle;
        let sound =
            |sim_world: &mut crate::World| OrderMedia::UpdateSound { handle, secondary: false }.emit(owner, sim_world);
        if class.kind == kind::FIRE && class.sounds[0] != 0 {
            sound(sim_world);
        }
        let area_sound = matches!(class.kind, kind::AREA_EFFECT | kind::AE_EXTRA_DAMAGE | kind::AE_MIND_CONTROL)
            && class.sounds[0] != 0;
        let age = super::calamity::update_time_alive(step.fields.mTimeAlive, elapsed, class.lifetime);
        let phase = match ticking_helper(class.kind, &step.fields) {
            Some(id) => Phase::Helper(id),
            None => {
                let next = advance(step, age.time_alive, sim_world);
                if area_sound {
                    sound(sim_world);
                }
                next
            }
        };

        Self { phase, area_sound, age, returning: None, candidates: None }
    }

    pub(super) fn needs_world(&self) -> bool {
        self.phase != Phase::Done
    }

    // Return the held units before publishing the new age. A missing helper
    // with no observer can advance in the same edit as its lookup.
    pub(super) fn advance_in(&mut self, world: &mut crate::World, step: &mut UnitSpell<'_>) -> Event {
        if let Some(active) = self.returning.take() {
            active.finish(&mut world.contagions);
        }
        if let Phase::Helper(id) = self.phase {
            self.phase = Phase::Advance;
            let pending = world.contagions.begin_update(id);
            if pending.is_some() || step.capture {
                return Event::Helper(id, pending);
            }
        }
        if self.phase == Phase::Advance {
            self.phase = advance(step, self.age.time_alive, world);
            if self.area_sound {
                return Event::Sound;
            }
        }
        if self.phase == Phase::Impact {
            step.fields.mBoolPlaceHolder1 = true;
            step.commit_in(world);
            self.phase = due(step);
            if let Some((at, effect)) = fx::impact_in(world, step) {
                return Event::Placed(at, effect);
            }
        }
        if self.phase == Phase::Spread {
            self.phase = Phase::Targets;
            let created = match step.class.kind {
                kind::AREA_EFFECT => Some(infection::install_empty(world, step)),
                kind::LEPROSY => None,
                _ => {
                    step.fields.mBoolPlaceHolder2 = true;
                    step.commit_in(world);
                    None
                }
            };
            if step.capture {
                return Event::Announce(created);
            }
            if let Some(id) = created {
                step.fields.mIntPlaceHolder1 = id;
                step.commit_in(world);
            }
        }
        if self.phase == Phase::Targets {
            calamity_spread::apply_in(world, step, &mut self.candidates).map_or(Event::Done, Event::Target)
        } else {
            Event::Done
        }
    }

    pub(super) fn deliver(
        &mut self,
        step: &mut UnitSpell<'_>,
        elapsed: f32,
        event: Event,
        random: &ee_base::random::RandomStream,
        sim_world: &mut crate::World,
    ) -> bool {
        let owner = step.owner;
        match event {
            Event::Helper(id, pending) => {
                self.returning = infection::update(step, id, elapsed, pending, random, sim_world)
            }
            Event::Sound => OrderMedia::UpdateSound { handle: step.handle, secondary: false }.emit(owner, sim_world),
            Event::Placed(at, effect) => fx::publish_impact(step, (at, effect), sim_world),
            Event::Announce(created) => {
                if let Some(id) = created {
                    // The creation observation sees the old ID. The apply
                    // observation sees its replacement before the unit scan.
                    OrderObservation::CreateHelper(id).emit(owner, sim_world);
                    step.fields.mIntPlaceHolder1 = id;
                    step.commit(sim_world);
                }
                OrderObservation::ApplyEffect.emit(owner, sim_world);
            }
            Event::Target(calamity_spread::Spread::Infect { unit, active }) => {
                infection::infect(step, &active, unit, sim_world);
                self.returning = Some(active);
            }
            Event::Target(calamity_spread::Spread::Immunity) => {}
            Event::Done => return false,
        }

        self.needs_world()
    }

    pub(super) fn finish(&self, step: &mut UnitSpell<'_>, sim_world: &mut crate::World) -> i32 {
        if self.phase == Phase::Targets && matches!(step.class.kind, kind::LEPROSY | kind::AREA_EFFECT) {
            step.fields.mBoolPlaceHolder1 = true;
            if step.class.kind == kind::LEPROSY {
                step.commit(sim_world);
            }
        }
        if step.class.kind == kind::LEPROSY {
            OrderMedia::UpdateSound { handle: step.handle, secondary: false }.emit(step.owner, sim_world);
        }
        // Quiet helpers already published their timers during the edit.
        // Only target completion or the sound callback can require a final write.
        if self.phase == Phase::Targets || step.class.kind == kind::LEPROSY {
            step.commit(sim_world);
        }
        if self.age.done {
            7
        } else {
            0
        }
    }
}

#[cfg(not(test))]
pub(super) fn stop(step: &mut UnitSpell<'_>, sim_world: &mut crate::World) {
    let id = step.fields.mIntPlaceHolder1;
    let effect = step.links.mEffectHandle.mValue;
    if matches!(step.class.kind, kind::AREA_EFFECT | kind::AE_EXTRA_DAMAGE | kind::AE_MIND_CONTROL) && effect != 0 {
        step.links.retire_effect(step.owner, step.capture, sim_world);
        step.commit(sim_world);
    }
    OrderMedia::StopSounds { handle: step.handle }.emit(step.owner, sim_world);
    infection::destroy(step, id, sim_world);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn staged_impact_precedes_a_simultaneous_spread_even_on_expiry() {
        use crate::tech::calamity_class::ClassSnapshot;
        use crate::world::{game_hooks::TestOwner, heads::CalamityHead};
        let class = ClassSnapshot {
            kind: kind::AE_EXTRA_DAMAGE,
            area_delay: 200,
            area_time2: 200,
            lifetime: 200.,
            ..Default::default()
        };
        let owner = TestOwner::default();
        let mut step = UnitSpell::fixture(&owner, &class, CalamityHead::empty().links);
        assert_eq!(
            (&owner as &dyn crate::world::game_hooks::GameWorld).update(|world| advance(&mut step, 199., world)),
            Phase::Done
        );
        assert_eq!(
            (&owner as &dyn crate::world::game_hooks::GameWorld).update(|world| advance(&mut step, 200., world)),
            Phase::Impact
        );
        step.fields.mBoolPlaceHolder1 = true;
        assert_eq!(due(&step), Phase::Spread);
        step.fields.mBoolPlaceHolder2 = true;
        assert_eq!(due(&step), Phase::Done);
    }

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

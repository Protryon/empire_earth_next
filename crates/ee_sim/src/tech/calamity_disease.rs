//! Fire and plague bind their helper during reset. Leprosy and the two
//! staged area casts bind it at start. The basic area cast waits for impact.

use super::{
    calamity_disease_fx as fx,
    calamity_record::{EeCalamityFields, OrderMedia, UnitSpell},
};
use crate::game_ids::EECalamityEnum as Calamity;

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
            if step.class.kind == Some(Calamity::kCalamityFire) && step.class.sounds[0].is_some() {
                sound.emit(owner, sim_world);
            }
        }
        fx::Launch::Scatter(scatter) => {
            debug_assert!(scatter.exhausted());
            sound.emit(owner, sim_world);
        }
        fx::Launch::Area(area) => {
            let placed = area.result();
            if step.class.kind == Some(Calamity::kCalamityAreaEffect) {
                let Some((_, effect)) = placed else {
                    return false;
                };
                step.links.effect_handle.value = effect;
                step.commit(sim_world);
                if step.class.sounds[0].is_some() {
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

pub(super) fn ticking_helper(class: Calamity, fields: &EeCalamityFields) -> Option<i32> {
    if class == Calamity::kCalamityAreaEffect && !fields.bool_place_holder1 {
        return None;
    }
    let id = fields.int_place_holder1;
    (id != -1).then_some(id)
}

fn impact_due(fields: &EeCalamityFields, delay: u32) -> bool {
    !fields.bool_place_holder1 && fields.time_alive >= delay as f32
}

fn spread_due(fields: &EeCalamityFields, time: i32) -> bool {
    !fields.bool_place_holder2 && fields.time_alive >= time as f32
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
        Some(Calamity::kCalamityLeprosy | Calamity::kCalamityAreaEffect) if impact => Phase::Spread,
        Some(Calamity::kCalamityAEExtraDamage | Calamity::kCalamityAEMindControl) if impact => Phase::Impact,
        Some(Calamity::kCalamityAEExtraDamage | Calamity::kCalamityAEMindControl)
            if spread_due(&step.fields, class.area_time2) =>
        {
            Phase::Spread
        }
        Some(
            Calamity::kCalamityFire
            | Calamity::kCalamityPlague
            | Calamity::kCalamityLeprosy
            | Calamity::kCalamityAreaEffect
            | Calamity::kCalamityAEExtraDamage
            | Calamity::kCalamityAEMindControl,
        ) => Phase::Done,
        _ => unreachable!("unexpected contagion class"),
    }
}

fn advance(step: &mut UnitSpell<'_>, time: f32, sim_world: &mut crate::World) -> Phase {
    step.fields.time_alive = time;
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
    candidates: Option<Vec<crate::ids::UnitHandle>>,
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
        if class.kind == Some(Calamity::kCalamityFire) && class.sounds[0].is_some() {
            sound(sim_world);
        }
        let area_sound = matches!(
            class.kind,
            Some(Calamity::kCalamityAreaEffect | Calamity::kCalamityAEExtraDamage | Calamity::kCalamityAEMindControl)
        ) && class.sounds[0].is_some();
        let age = super::calamity::update_time_alive(step.fields.time_alive, elapsed, class.lifetime);
        let phase = match class.kind.and_then(|kind| ticking_helper(kind, &step.fields)) {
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
            step.fields.bool_place_holder1 = true;
            step.commit_in(world);
            self.phase = due(step);
            if let Some((at, effect)) = fx::impact_in(world, step) {
                return Event::Placed(at, effect);
            }
        }
        if self.phase == Phase::Spread {
            self.phase = Phase::Targets;
            let created = match step.class.kind {
                Some(Calamity::kCalamityAreaEffect) => Some(infection::install_empty(world, step)),
                Some(Calamity::kCalamityLeprosy) => None,
                _ => {
                    step.fields.bool_place_holder2 = true;
                    step.commit_in(world);
                    None
                }
            };
            if step.capture {
                return Event::Announce(created);
            }
            if let Some(id) = created {
                step.fields.int_place_holder1 = id;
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
        sim_world: &mut crate::World,
    ) -> bool {
        let owner = step.owner;
        match event {
            Event::Helper(id, pending) => self.returning = infection::update(step, id, elapsed, pending, sim_world),
            Event::Sound => OrderMedia::UpdateSound { handle: step.handle, secondary: false }.emit(owner, sim_world),
            Event::Placed(at, effect) => fx::publish_impact(step, (at, effect), sim_world),
            Event::Announce(created) => {
                if let Some(id) = created {
                    // The creation observation sees the old ID. The apply
                    // observation sees its replacement before the unit scan.
                    OrderObservation::CreateHelper(id).emit(owner, sim_world);
                    step.fields.int_place_holder1 = id;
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
        if self.phase == Phase::Targets
            && matches!(step.class.kind, Some(Calamity::kCalamityLeprosy | Calamity::kCalamityAreaEffect))
        {
            step.fields.bool_place_holder1 = true;
            if step.class.kind == Some(Calamity::kCalamityLeprosy) {
                step.commit(sim_world);
            }
        }
        if step.class.kind == Some(Calamity::kCalamityLeprosy) {
            OrderMedia::UpdateSound { handle: step.handle, secondary: false }.emit(step.owner, sim_world);
        }
        // Quiet helpers already published their timers during the edit.
        // Only target completion or the sound callback can require a final write.
        if self.phase == Phase::Targets || step.class.kind == Some(Calamity::kCalamityLeprosy) {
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
    let id = step.fields.int_place_holder1;
    let effect = step.links.effect_handle.value;
    if matches!(
        step.class.kind,
        Some(Calamity::kCalamityAreaEffect | Calamity::kCalamityAEExtraDamage | Calamity::kCalamityAEMindControl)
    ) && effect != 0
    {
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
            kind: Some(Calamity::kCalamityAEExtraDamage),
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
        step.fields.bool_place_holder1 = true;
        assert_eq!(due(&step), Phase::Spread);
        step.fields.bool_place_holder2 = true;
        assert_eq!(due(&step), Phase::Done);
    }

    #[test]
    fn only_basic_area_waits_for_impact_to_tick_its_helper() {
        let mut fields = EeCalamityFields { int_place_holder1: 0, ..Default::default() };
        assert_eq!(ticking_helper(Calamity::kCalamityAreaEffect, &fields), None);
        for class in [
            Calamity::kCalamityFire,
            Calamity::kCalamityPlague,
            Calamity::kCalamityLeprosy,
            Calamity::kCalamityAEExtraDamage,
            Calamity::kCalamityAEMindControl,
        ] {
            assert_eq!(ticking_helper(class, &fields), Some(0));
        }
        fields.bool_place_holder1 = true;
        assert_eq!(ticking_helper(Calamity::kCalamityAreaEffect, &fields), Some(0));
        fields.int_place_holder1 = -1;
        assert_eq!(ticking_helper(Calamity::kCalamityAreaEffect, &fields), None);
    }

    #[test]
    fn staged_area_timers_can_fire_together_or_in_reverse_order_once() {
        let mut fields = EeCalamityFields { time_alive: 600., ..Default::default() };
        assert!(impact_due(&fields, 600));
        assert!(spread_due(&fields, 600));
        assert!(!impact_due(&fields, 601));
        fields.bool_place_holder2 = true;
        fields.time_alive += 1.;
        assert!(impact_due(&fields, 601));
        assert!(!spread_due(&fields, 600));
        fields.bool_place_holder1 = true;
        assert!(!impact_due(&fields, 601));
    }
}

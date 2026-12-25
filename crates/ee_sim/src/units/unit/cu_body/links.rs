//! The links that a unit gives up when it goes.

use super::*;

/// Ordered teardown of the reference-counted members. Some fields must be
/// cleared even when the old handle no longer resolves.
#[derive(Clone, Copy)]
pub(in crate::units) enum LinkSlot {
    Blocking,
    LastResource,
    Owner,
    LastAttacker,
    Holder,
    Previous,
    Next,
    Home,
    Container,
    Mine,
}

impl LinkSlot {
    pub(super) fn fields(self) -> (LinkedUnit, Link) {
        match self {
            Self::Blocking => (LinkedUnit::Blocking, Link::BlockingUnit),
            Self::LastResource => (LinkedUnit::LastResource, Link::LastResource),
            Self::Owner => (LinkedUnit::Owner, Link::Owner),
            Self::LastAttacker => (LinkedUnit::LastAttacker, Link::LastAttacker),
            Self::Holder => (LinkedUnit::Holder, Link::Holder),
            Self::Previous => (LinkedUnit::PreviousPart, Link::PreviousPart),
            Self::Next => (LinkedUnit::NextPart, Link::NextPart),
            Self::Home => (LinkedUnit::HomeBase, Link::HomeBase),
            Self::Container => (LinkedUnit::Container, Link::Container),
            Self::Mine => (LinkedUnit::Mine, Link::Mine),
        }
    }

    fn always_clear(self) -> bool {
        matches!(self, Self::Owner | Self::LastAttacker | Self::Holder)
    }
}

#[derive(Default)]
pub(in crate::units) struct LinkDrain {
    pub(super) targets: Option<usize>,
    pub(super) index: usize,
    pub(super) resume: Option<crate::ids::UnitId>,
}

impl LinkDrain {
    pub(in crate::units) fn advance(
        &mut self,
        mut step: super::super::step::UnitStep<'_>,
        slots: &[LinkSlot],
    ) -> Option<super::super::cu_records::FinalRelease> {
        let key = step.key?;
        if let Some(original) = self.resume.take() {
            if key != original {
                return None;
            }
            if self.targets.is_none() {
                step.change(Change::Link(slots[self.index].fields().1, None));
                self.index += 1;
            }
        }
        // Invalidation walks the live citizen queue without popping it:
        // each final release may change the remaining targets.
        while let Some(index) = self.targets {
            let queue = &step.world.units().get(key)?.complex.citizen_build_queue;
            let Some(&entry) = queue.get(index) else {
                step.change(Change::Field(Field::ClearBuildTargets));
                self.targets = None;
                break;
            };
            self.targets = Some(index + 1);
            if let Some(target) = entry.and_then(|id| step.world.units().key_of(id)) {
                if let Some(last) = super::super::cu_records::FinalRelease::take(step.world, Some(target)) {
                    self.resume = Some(key);
                    return Some(last);
                }
            }
        }
        while let Some(&slot) = slots.get(self.index) {
            let (query, field) = slot.fields();
            let target = query.get(step.world, step.handle);
            if target.is_some() {
                if let Some(last) = super::super::cu_records::FinalRelease::take(step.world, target) {
                    self.resume = Some(key);
                    return Some(last);
                }
            }
            if target.is_some() || slot.always_clear() {
                step.change(Change::Link(field, None));
            }
            self.index += 1;
        }
        None
    }
}

/// Death accounting precedes the first link release. Each notification may
/// change the next refund total or the links that still need to be released.
#[cfg(not(test))]
pub(super) enum BeforeDrain {
    Death { killed: bool, suppress: bool },
    Refund(f32),
    Notices(NextNotice),
    Ready,
}

#[cfg(not(test))]
struct DrainPass<'a> {
    release: UnitRelease,
    slots: &'a [LinkSlot],
    before: BeforeDrain,
    death: DeathPass,
}

#[cfg(not(test))]
enum DrainPause {
    Enemy(PlayerHandle),
    Commit,
    Effect(super::super::uu_cases::Attachment),
    Notice(RefundNotice),
    Release(ReleasePause),
    Done(bool),
}

#[cfg(not(test))]
impl DrainPass<'_> {
    pub(super) fn advance(
        &mut self,
        world: &mut crate::World,
        source: super::super::step::StepUnit,
    ) -> (Option<UnitHandle>, DrainPause) {
        use std::ops::ControlFlow;
        let mut step = super::super::step::UnitStep::resolve(world, source);
        loop {
            let unit = step.handle;
            match &mut self.before {
                BeforeDrain::Death { killed, suppress } => {
                    if let Some(enemy) = self.death.next_enemy_in(step.world, unit, *killed) {
                        return (unit, DrainPause::Enemy(enemy));
                    }
                    let killed = *killed;
                    self.before =
                        death_activity(&mut step, killed, *suppress).map_or(BeforeDrain::Ready, BeforeDrain::Refund);
                    if killed && step.world.hears(SimEvent::UnitKilled) {
                        let head = LinkedUnit::PreviousPart.get(step.world, unit).is_none();
                        let killer = LinkedUnit::LastAttacker.get(step.world, unit);
                        let killer = step.world.script_unit(killer);
                        if head {
                            step.world.announce_unit(SimEvent::UnitKilled, unit, &[killer]);
                        }
                    }
                    if step.world.has_outputs() {
                        return (unit, DrainPause::Commit);
                    }
                }
                BeforeDrain::Refund(fraction) => {
                    if let Some((target, notices)) = pay_insurance_in(step.world, unit, *fraction) {
                        self.before = BeforeDrain::Notices(notices);
                        return (unit, DrainPause::Effect(target));
                    }
                    self.before = BeforeDrain::Ready;
                    if step.world.has_outputs() {
                        return (unit, DrainPause::Commit);
                    }
                }
                BeforeDrain::Notices(next) => {
                    if let Some(notice) = next.resolve(step.world, None) {
                        next.start = notice.index + 1;
                        return (unit, DrainPause::Notice(notice));
                    }
                    self.before = BeforeDrain::Ready;
                }
                BeforeDrain::Ready => {
                    return (
                        unit,
                        match self.release.advance(step, self.slots) {
                            ControlFlow::Break(sound) => DrainPause::Done(sound),
                            ControlFlow::Continue(pause) => DrainPause::Release(pause),
                        },
                    )
                }
            }
        }
    }
}

#[cfg(not(test))]
impl UnitRelease {
    pub(in crate::units) fn run_release(
        self,
        h: &mut (impl CuHost + ?Sized),
        source: super::super::step::StepUnit,
        sim_world: &mut crate::World,
    ) {
        self.run(h, source, &[], BeforeDrain::Ready, sim_world);
    }

    pub(super) fn run(
        self,
        h: &mut (impl CuHost + ?Sized),
        source: impl Into<super::super::step::StepUnit>,
        slots: &[LinkSlot],
        before: BeforeDrain,
        sim_world: &mut crate::World,
    ) -> bool {
        let mut source = source.into();
        let mut pass = DrainPass { release: self, slots, before, death: DeathPass::default() };
        loop {
            let (unit, call) = h.world_owner().update_in(sim_world, |world| pass.advance(world, source));
            source = unit.into();
            match call {
                DrainPause::Done(sound) => return sound,
                DrainPause::Enemy(enemy) => h.update_free_unit_power(unit, Some(enemy), sim_world),
                DrainPause::Commit | DrainPause::Release(ReleasePause::Commit) => {}
                DrainPause::Effect(target) => target.emit(
                    h.world_owner(),
                    crate::game_ids::EEGraphicEffectID::kGraphicEffectDisbandUnitEmitter,
                    true,
                    sim_world,
                ),
                DrainPause::Notice(notice) => notice.deliver(h.world_owner(), sim_world),
                DrainPause::Release(ReleasePause::Kill(cargo)) => h.kill_unit(cargo, sim_world),
                DrainPause::Release(ReleasePause::Last(next, last)) => {
                    last.finish(h.world_owner(), sim_world);
                    source = next;
                }
            }
        }
    }
}

pub(in crate::units) fn release_links<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    slots: &[LinkSlot],
    sim_world: &mut crate::World,
) {
    #[cfg(not(test))]
    UnitRelease::Links(LinkDrain::default()).run(h, unit, slots, BeforeDrain::Ready, sim_world);
    #[cfg(test)]
    for &slot in slots {
        let (get, clear) = slot.fields();
        let object = h.read_record(unit, get, sim_world);
        if object.is_some() {
            h.dereference(unit, object, sim_world);
        }
        if object.is_some() || slot.always_clear() {
            h.write_record(unit, Change::Link(clear, None), sim_world);
        }
    }
}

/// `Invalidate()`: the unit removed from play (its path, goals, queues, sound and every unit reference it holds),
/// then `EEUnit::Remove` and the class's buttons.
pub fn invalidate<H: CuHost + ?Sized>(h: &mut H, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
    if TechnologyId::from_record(h.read_record(unit, Query::Research, sim_world) as i32).is_some() {
        h.play_effect(unit, None, sim_world);
    }
    #[cfg(not(test))]
    super::super::audio::VoiceChange::Invalidate.apply(h.world_owner(), unit, sim_world);
    #[cfg(test)]
    {
        h.drop_path(unit, sim_world);
        h.stop_sound(unit, false, sim_world);
        if h.read_record(unit, Query::HasSound, sim_world) != 0 {
            h.dereference_sound(unit, sim_world);
        }
        h.write_record(unit, Change::Field(Field::Sound(None)), sim_world);
    }
    clear_goal_queues(h, unit, sim_world);
    let initial = [LinkSlot::Owner, LinkSlot::LastAttacker];
    #[cfg(not(test))]
    UnitRelease::Links(LinkDrain { targets: Some(0), ..Default::default() }).run(
        h,
        unit,
        &initial,
        BeforeDrain::Ready,
        sim_world,
    );
    #[cfg(test)]
    {
        let mut j: i64 = 0;
        while j < h.read_record(unit, Query::TargetCount, sim_world) {
            h.build_target_dereference(unit, j, sim_world);
            j += 1;
        }
        h.write_record(unit, Change::Field(Field::ClearBuildTargets), sim_world);
        release_links(h, unit, &initial, sim_world);
    }
    #[cfg(not(test))]
    if let Some(unit) = unit {
        super::super::patrol_group::invalidate_point(h.world_owner(), unit, sim_world);
    }
    #[cfg(test)]
    {
        let group = crate::ids::PatrolGroupId::tagged(h.read_record(unit, Query::PatrolGroup, sim_world) as u64);
        if let Some(group) = group {
            h.patrol_remove(unit, group, sim_world);
            // Removal may have changed the unit's route through a callback.
            let remaining =
                crate::ids::PatrolGroupId::tagged(h.read_record(unit, Query::PatrolGroup, sim_world) as u64);
            if let Some(remaining) = remaining {
                h.patrol_dereference(unit, remaining, sim_world);
                h.write_record(unit, Change::PatrolGroup(None), sim_world);
            }
        }
    }
    let links = [
        LinkSlot::Previous,
        LinkSlot::Next,
        LinkSlot::Home,
        LinkSlot::Container,
        LinkSlot::Mine,
        LinkSlot::Owner,
        LinkSlot::LastAttacker,
    ];
    #[cfg(not(test))]
    let sound = UnitRelease::Invalidate(LinkDrain::default()).run(h, unit, &links, BeforeDrain::Ready, sim_world);
    #[cfg(test)]
    let sound = {
        release_links(h, unit, &links, sim_world);
        crate::units::cu_world::clear_contacts(h, unit, sim_world);
        h.write_records(unit, [Change::Field(Field::ClearActiveGoal), Change::Field(Field::ClearGoal)], sim_world);
        if h.read_record(unit, LinkedUnit::Holder, sim_world).is_some() {
            h.holder_release(unit, sim_world);
            h.clear_holder(unit, sim_world);
        } else {
            crate::units::cu_world::release_held_units(h, unit, sim_world);
        }
        h.write_record(unit, Change::Field(Field::ClearIgnored), sim_world);
        h.read_record(unit, Query::HasSound, sim_world) != 0
    };
    if sound {
        #[cfg(not(test))]
        super::super::audio::VoiceChange::StopAndClear { unless_looping: false }.apply(
            h.world_owner(),
            unit,
            sim_world,
        );
        #[cfg(test)]
        {
            h.stop_sound(unit, false, sim_world);
            h.release_sound(unit, sim_world);
        }
    }
    h.unit_remove(unit, sim_world);
    h.write_record(unit, Change::Field(Field::Foundation(false)), sim_world);
}

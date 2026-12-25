//! A unit's death: what it leaves, whom it tells, and the insurance.

use super::*;

/// A policy covers only members of its unit set. A farm must also be built.
/// Copy the amount before paying, since the refund can reenter the simulation.
#[derive(Clone, Copy)]
pub(super) struct Insurance;

impl Insurance {
    pub(super) const POWER: crate::ids::CivPower = known::civ_power::INSURANCE;

    fn coverage(power: &crate::tech::civ::EeTechCivPower, mut query: impl FnMut(Query) -> i64) -> Option<f32> {
        (query(Query::InUnitSet(power.unit_set as u32)) != 0
            && (super::super::cu_records::unit_type_in(query(Query::Class(ClassField::UnitType)))
                != Some(known::unit::B_FARM)
                || query(Query::Built) != 0))
            .then_some(power.amount)
    }
}

impl RecordQuery for Insurance {
    type Value = Option<f32>;
    fn resolve(self, world: &crate::World, unit: Option<UnitHandle>) -> Self::Value {
        if !super::super::player_civ::has_power_in(
            world,
            super::super::player_units::Roster::OwnerOf(unit),
            Self::POWER,
        ) {
            return None;
        }
        let power = world.tech().civ.power(Self::POWER)?;
        Self::coverage(power, |q| q.get(world, unit))
    }

    #[cfg(test)]
    fn recorded(
        self,
        peer: Option<u64>,
        mut read: impl FnMut(crate::units::cu_records::Trace, u64, i64) -> i64,
    ) -> Self::Value {
        use crate::units::cu_records::Trace;
        if read(Trace::HasInsurance, 0, 0) == 0 || read(Trace::GetInsurance, 0, 0) == 0 {
            return None;
        }
        Self::coverage(&Default::default(), |q| q.recorded(peer, &mut read))
    }
}

#[cfg(test)]
pub(super) fn bits(value: f32) -> i64 {
    i64::from(value.to_bits())
}

/// `UMFloor`: the nearest integer (`lrintf`), one lower when that is above `value` (compared as a float)
pub(super) fn floor(value: f32) -> i32 {
    let rounded = ee_base::math::um::lrintf(value);
    if rounded as f32 > value {
        rounded.wrapping_sub(1)
    } else {
        rounded
    }
}

/// A spawn can run scripts, so resolve the two choices independently.
#[derive(Clone, Copy)]
pub(in crate::units) enum DeathObject {
    Spawn,
    Remains,
}

impl DeathObject {
    fn eligible(self, mut read: impl FnMut(Query) -> i64) -> bool {
        let class_ok = match self {
            Self::Spawn => read(Query::Class(ClassField::HasDeathSpawn)) != 0,
            Self::Remains => {
                read(Query::Class(ClassField::HasRemains)) != 0 && read(Query::Class(ClassField::IsProjectile)) == 0
            }
        };
        class_ok && read(Query::WorldClearing) == 0
    }
}

impl RecordQuery for DeathObject {
    type Value = bool;
    fn resolve(self, world: &crate::World, unit: Option<UnitHandle>) -> bool {
        self.eligible(|q| q.get(world, unit)) && !world.shared.camera.free()
    }

    #[cfg(test)]
    fn recorded(
        self,
        peer: Option<u64>,
        mut read: impl FnMut(crate::units::cu_records::Trace, u64, i64) -> i64,
    ) -> bool {
        self.eligible(|q| q.recorded(peer, &mut read)) && read(crate::units::cu_records::Trace::FreeCamera, 0, 0) == 0
    }
}

/// The set is checked once. An enemy's free-unit callback can change
/// the remaining roster and diplomacy before we visit the next slot.
#[derive(Default)]
pub(super) struct DeathPass {
    pub(super) next: Option<u16>,
}

impl DeathPass {
    pub(super) fn next_enemy_in(
        &mut self,
        world: &crate::World,
        unit: Option<UnitHandle>,
        killed: bool,
    ) -> Option<PlayerHandle> {
        self.next_enemy(
            killed,
            world,
            |world, query| match query {
                // Installed seats can be sparse. Visit the entire slot range
                // only for an admitted match. A published count of zero wins.
                Query::NumPlayers if world.standalone_match() => crate::ids::PlayerId::MAX_SLOTS as i64,
                _ => query.get(world, unit),
            },
            |world, slot| SlotPlayer(slot).resolve(world, unit),
        )
    }

    pub(super) fn next_enemy<R>(
        &mut self,
        killed: bool,
        mut records: R,
        read: impl Fn(&mut R, Query) -> i64,
        player_at: impl Fn(&mut R, u16) -> Option<PlayerHandle>,
    ) -> Option<PlayerHandle> {
        if self.next.is_none()
            && (!killed
                || read(&mut records, Query::WorldClearing) != 0
                || read(&mut records, Query::InUnitSet(0x92)) == 0)
        {
            return None;
        }
        let mut slot = self.next.unwrap_or_default();
        let count = read(&mut records, Query::NumPlayers);
        while i64::from(slot) < count {
            let player = player_at(&mut records, slot);
            slot = slot.wrapping_add(1);
            if player.is_some() && read(&mut records, Query::EnemyState(player)) == 1 {
                self.next = Some(slot);
                return player;
            }
        }
        None
    }

    #[cfg(test)]
    pub(super) fn run(
        mut self,
        h: &mut (impl CuHost + ?Sized),
        unit: Option<UnitHandle>,
        killed: bool,
        suppress: bool,
        sim_world: &mut crate::World,
    ) -> Option<f32> {
        while let Some(enemy) = self.next_enemy(
            killed,
            &mut *h,
            |h, query| h.read_record(unit, query, sim_world),
            |h, slot| h.read_record(unit, SlotPlayer(slot), sim_world),
        ) {
            h.update_free_unit_power(unit, Some(enemy), sim_world);
        }
        if h.read_record(unit, Query::Class(ClassField::Inactive), sim_world) != 0 {
            h.record(crate::units::cu_records::Trace::Activate, unit, 0, 0, 0, &mut [0.; 4], sim_world);
        }
        if let Some(count) = DeathCount::dying_unit(killed, h.read_record(unit, DeathSwap(None), sim_world)) {
            h.record_death(unit, count, sim_world);
        }
        if killed && !suppress {
            h.read_record(unit, Insurance, sim_world)
        } else {
            None
        }
    }
}

/// Inactive classes still step while dying. Activation, replacement
/// accounting and the insurance decision all precede the refund callback.
pub(super) fn death_activity(step: &mut super::super::step::UnitStep<'_>, killed: bool, suppress: bool) -> Option<f32> {
    let unit = step.handle;
    if Query::Class(ClassField::Inactive).get(step.world, unit) != 0 {
        crate::app::active_ffi::queue_unit_in(step.world, unit, true);
    }
    if let Some(count) = DeathCount::dying_unit(killed, DeathSwap(None).resolve(step.world, unit)) {
        count.apply(step.world, unit);
    }
    if killed && !suppress {
        Insurance.resolve(step.world, unit)
    } else {
        None
    }
}

/// `Kill(killed, keep_research, other)`: the dying unit's world released (the statistics, the insurance, its
/// references, cargo, holder, paths, air traffic, parts, death and remains units, goals and effects), then
/// `EEUnit::Kill`.
pub fn kill<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    killed: bool,
    keep_research: bool,
    other: bool,
    sim_world: &mut crate::World,
) {
    let suppress = keep_research || other;
    if h.read_record(unit, Query::HitPoints, sim_world) == 0 {
        return;
    }
    h.unit_taken(unit, suppress, sim_world);
    let attackers = [LinkSlot::LastAttacker, LinkSlot::Owner];
    #[cfg(not(test))]
    UnitRelease::Links(LinkDrain::default()).run(
        h,
        unit,
        &attackers,
        BeforeDrain::Death { killed, suppress },
        sim_world,
    );
    #[cfg(test)]
    {
        if let Some(amount) = DeathPass::default().run(h, unit, killed, suppress, sim_world) {
            h.pay_insurance(unit, amount, sim_world);
        }
        release_links(h, unit, &attackers, sim_world);
    }
    h.update_jit(unit, sim_world);
    #[cfg(not(test))]
    UnitRelease::Death.run_release(h, unit.into(), sim_world);
    #[cfg(test)]
    {
        crate::units::cu_world::clear_contacts(h, unit, sim_world);
        h.kill_cargo(unit, sim_world);
        h.write_record(unit, Change::Field(Field::ClearGarrison), sim_world);
        if h.read_record(unit, LinkedUnit::Holder, sim_world).is_some() {
            h.holder_release(unit, sim_world);
            release_links(h, unit, &[LinkSlot::Holder], sim_world);
        } else {
            crate::units::cu_world::release_held_units(h, unit, sim_world);
        }
    }
    #[cfg(not(test))]
    if let Some(unit) = unit {
        super::super::waypoints::cancel_and_drop(h.world_owner(), unit, sim_world);
    }
    #[cfg(test)]
    {
        h.cancel_paths(unit);
        h.drop_path(unit, sim_world);
    }
    #[cfg(not(test))]
    if let Some(unit) = unit {
        super::super::atc::lose_unit(h.world_owner(), unit, sim_world);
    }
    #[cfg(test)]
    {
        let traffic = h.read_record(unit, Query::Class(ClassField::AirTrafficType), sim_world);
        if traffic != 0 {
            if h.is_air_base(unit, sim_world) {
                h.atc_remove_airport(unit, traffic, sim_world);
            } else {
                h.atc_remove_cargo(unit, traffic, sim_world);
            }
        }
        h.write_record(unit, Change::Field(Field::ClearCollision), sim_world);
    }
    h.start_action(unit, if killed { EEUnitActionID::kActionDying } else { EEUnitActionID::kActionDead }, sim_world);
    h.action_changed(unit, sim_world);
    let next = h.read_record(unit, LinkedUnit::NextPart, sim_world);
    if next.is_some() {
        h.kill_part(next, killed, sim_world);
    }
    if !suppress {
        h.try_spawn_on_death(unit, sim_world);
        h.try_create_remains(unit, sim_world);
    }
    #[cfg(not(test))]
    super::super::cu_cargo::release_passenger(h, None, unit, sim_world);
    #[cfg(test)]
    if h.read_record(unit, LinkedUnit::Container, sim_world).is_some() {
        h.release_container(unit, sim_world);
    }
    h.clear_gathered_resource(unit, sim_world);
    release_links(h, unit, &[LinkSlot::Blocking, LinkSlot::LastResource], sim_world);
    if !keep_research {
        h.cancel_queued_production(unit, sim_world);
    }
    clear_goal_queues(h, unit, sim_world);
    #[cfg(not(test))]
    super::super::cu_misc::finish_kill_effects(h, unit, sim_world);
    #[cfg(test)]
    {
        h.keep_strongest(unit, sim_world);
        h.clear_effects(unit, crate::tech::area_effect::UnitEffectList::Affecting, sim_world);
        h.clear_effects(unit, crate::tech::area_effect::UnitEffectList::Generated, sim_world);
        h.release_conversion_effect(unit, sim_world);
        h.release_heal_effect(unit, sim_world);
        h.write_record(unit, Change::Field(Field::Tinted(false)), sim_world);
        h.release_fire_effect(unit, sim_world);
        h.write_records(unit, [Change::Field(Field::ClearGoal), Change::Field(Field::ClearActiveGoal)], sim_world);
    }
    let flags = i64::from(killed) | i64::from(keep_research) << 1 | i64::from(other) << 2;
    h.unit_kill(unit, flags, sim_world);
}

/// `for (i = 0; i < mGoalQueues.size(); i++) ClearGoalQueue(i)` (the size asked each pass)
pub(super) fn clear_goal_queues<H: CuHost + ?Sized>(h: &mut H, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
    #[cfg(not(test))]
    super::super::cu_small::clear_actor_queues(
        h,
        super::super::goals::QueueActor::Listed { unit, complex_only: false },
        sim_world,
    );
    #[cfg(test)]
    super::super::cu_small::clear_all_goal_queues(h, unit, sim_world);
}

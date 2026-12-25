//! Units that enter or leave a group of an order, and the order from its goal to its end.

use super::*;

/// Admission is checked exactly once. Removing a previous member or
/// releasing its group can change the unit before insertion.
#[derive(Clone, Copy)]
pub enum Admission {
    Check { remove_old: bool },
    Removed,
    Released,
}

#[derive(Debug, PartialEq)]
pub enum Departure {
    Remove(GroupId),
    Release(GroupId),
}

pub(in crate::units) enum AdmissionDecision {
    Done,
    Wait(Departure),
    Append { join: bool },
}

impl Admission {
    pub(in crate::units) fn decide(
        self,
        world: &World,
        records: &impl GroupRecords,
        group: GroupId,
        unit: UnitHandle,
        member: &GroupUnit,
    ) -> AdmissionDecision {
        if let Self::Check { remove_old } = self {
            if !admissible(member) {
                return AdmissionDecision::Done;
            }
            if remove_old {
                let old = active_group_in(world, records, member.player, unit);
                if let Some(old) = old {
                    return AdmissionDecision::Wait(Departure::Remove(old));
                }
            }
        }
        if matches!(self, Self::Released) {
            return AdmissionDecision::Append { join: true };
        }
        if member.active_group == Some(group) {
            return AdmissionDecision::Append { join: false };
        }
        if let Some(old) = member.active_group {
            return AdmissionDecision::Wait(Departure::Release(old));
        }
        AdmissionDecision::Append { join: true }
    }

    pub(in crate::units) fn apply(self, world: &mut World, group: GroupId, unit: UnitHandle) -> Option<Departure> {
        let member = world.snapshot(unit);
        match self.decide(world, world, group, unit, &member) {
            AdmissionDecision::Wait(departure) => Some(departure),
            AdmissionDecision::Done => None,
            AdmissionDecision::Append { join } => {
                let mut step = super::super::step::UnitStep::for_tick(world, unit);
                if join {
                    step.change_membership(Membership::Join(group));
                }
                step.append_member(group, &member, Append::Active);
                None
            }
        }
    }
}

impl Departure {
    fn complete(self, h: &mut impl GroupHost, unit: UnitHandle, sim_world: &mut crate::World) -> Admission {
        match self {
            Departure::Remove(old) => {
                remove_unit(h, old, unit, sim_world);
                Admission::Removed
            }
            Departure::Release(old) => {
                dereference(h, old, sim_world);
                Admission::Released
            }
        }
    }
}

pub(in crate::units) fn finish_admission(
    h: &mut impl GroupHost,
    group: GroupId,
    unit: UnitHandle,
    pending: Option<Departure>,
    sim_world: &mut crate::World,
) {
    let Some(departure) = pending else { return };
    let phase = departure.complete(h, unit, sim_world);
    #[cfg(not(test))]
    AdmissionPass::Member { group, unit, phase }.run(h, sim_world);
    #[cfg(test)]
    {
        let mut phase = phase;
        while let Some(next) = h.admit_member(group, unit, phase, sim_world) {
            phase = next.complete(h, unit, sim_world);
        }
    }
}

/// Resolve the initial member and group in the admission edit. Only a
/// removal or last group release can interrupt it. On resume use the
/// original handles and read the unit's current membership.
#[cfg(not(test))]
pub(in crate::units) enum AdmissionPass<'a> {
    Member { group: GroupId, unit: UnitHandle, phase: Admission },
    Command { group: GroupId, member: CommandMember },
    Split { groups: &'a mut super::super::ag::SplitGroups, unit: UnitHandle, route: super::super::ag::SplitRoute },
}

#[cfg(not(test))]
impl AdmissionPass<'_> {
    pub(super) fn advance(self, world: &mut World) -> Option<(GroupId, UnitHandle, Departure)> {
        let (group, unit, phase) = match self {
            Self::Member { group, unit, phase } => (group, unit, phase),
            Self::Command { group, member } => {
                let unit = match member {
                    CommandMember::Live(id) => super::super::unit_queries::UnitQueries::order(id).resolve(world).handle,
                    CommandMember::Linked(id) => world.command_member(id).and_then(|u| u.complex_key_in(world)),
                };
                (group, unit?, Admission::Check { remove_old: true })
            }
            Self::Split { groups, unit, route } => {
                let parent = groups.parent;
                let split = groups.destination(world, unit, route)?;
                let (group, pending) = join_split(world, (parent, *split), unit);
                *split = Some(group);
                return Some((group, unit, pending?));
            }
        };
        Some((group, unit, phase.apply(world, group, unit)?))
    }
    pub(in crate::units) fn run(mut self, h: &mut impl GroupHost, sim_world: &mut crate::World) {
        while let Some((group, unit, departure)) = h.world_owner().update_in(sim_world, |world| self.advance(world)) {
            self = Self::Member { group, unit, phase: departure.complete(h, unit, sim_world) };
        }
    }
}

/// Boarding uses the live unit directly. A group order for a building
/// part admits the complex unit linked from the saved selection record.
#[cfg(not(test))]
pub(in crate::units) enum CommandMember {
    Live(u32),
    Linked(u32),
}

#[cfg(not(test))]
impl CommandMember {
    pub(in crate::units) fn join(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        group: GroupId,
        sim_world: &mut crate::World,
    ) {
        AdmissionPass::Command { group, member: self }
            .run(&mut super::super::group_host::GameGroups::for_owner(owner), sim_world);
    }
}

/// A split always creates an active group, even for an ineligible first
/// member. Only a prior group release needs to leave the arena.
pub(in crate::units) fn join_split(
    world: &mut World,
    (parent, split): (GroupId, Option<GroupId>),
    unit: UnitHandle,
) -> (GroupId, Option<Departure>) {
    let group = split.unwrap_or_else(|| new_split_group(world, parent));
    (group, Admission::Check { remove_old: false }.apply(world, group, unit))
}

/// `EEPlayer::GetActiveGroupOf(unit)`: the running group holding the unit (from the last), else the pending one.
pub(in crate::units) fn active_group_in(
    world: &World,
    records: &impl GroupRecords,
    player: Option<PlayerHandle>,
    unit: UnitHandle,
) -> Option<GroupId> {
    SAVED_LISTS.into_iter().find_map(|list| {
        records
            .player_groups(player, list)
            .iter()
            .rev()
            .copied()
            .find(|&g| world.groups().get(g).is_some_and(|gr| gr.units.contains(&unit)))
    })
}

/// `AddMember(unit, remove_old)`: a living unit (not a naval mine) joins, first leaving its old active group when
/// asked; the speeds recomputed.
pub fn add_member<H: GroupHost>(
    h: &mut H,
    g: GroupId,
    unit: UnitHandle,
    remove_old: bool,
    sim_world: &mut crate::World,
) {
    let group = g;
    #[cfg(not(test))]
    AdmissionPass::Member { group, unit, phase: Admission::Check { remove_old } }.run(h, sim_world);
    #[cfg(test)]
    {
        let pending = h.admit_member(group, unit, Admission::Check { remove_old }, sim_world);
        finish_admission(h, group, unit, pending, sim_world);
    }
}

/// Validation freezes the goal before returning an action. Other callers
/// end the group's current order at the start of the edit.
#[derive(Clone, Copy)]
pub enum OrderEnd {
    /// The caller already disposed of the previous goal.
    Install {
        goal: Option<GoalId>,
        queued: bool,
        action: Option<EEUnitActionID>,
    },
    Clear,
    Finish,
    /// A smart farmers order transfers its initial reference to this player's
    /// pending list before any goal destructor can inspect the group.
    FinishPending(PlayerHandle),
    Validated(Option<GoalId>),
}

impl OrderEnd {
    pub(in crate::units) fn goal(self, world: &World, group: GroupId) -> Option<GoalId> {
        match self {
            Self::Validated(goal) => goal,
            Self::Install { .. } => unreachable!("install does not delete the new goal"),
            Self::Clear | Self::Finish | Self::FinishPending(_) => group_in(world, group).goal,
        }
    }

    /// Leave the old goal base and group link visible through its destructor.
    /// Resume by deallocating that exact generation, even after a replacement.
    pub(in crate::units) fn retire(
        self,
        world: &mut World,
        group: GroupId,
        released: Option<GoalId>,
    ) -> Option<super::super::goal_obj::PendingDelete> {
        if let Self::Install { goal, queued, action } = self {
            install_goal::<super::super::group_host::GameGroups<'_>>(world, group, goal, queued, action);
            return None;
        }
        if let Some(goal) = released {
            super::super::goal_obj::dealloc_in(world, goal);
        } else {
            if let Self::FinishPending(player) = self {
                group_lists_mut(world, player).pending.push(group);
            }
            let goal = self.goal(world, group);
            if let Some(pending) = super::super::goal_obj::PendingDelete::prepare(world, goal) {
                return Some(pending);
            }
        }
        if let Some(player) = self.publish(world, group) {
            group_lists_mut(world, player).finished.push(group);
        }
        None
    }

    pub(in crate::units) fn publish(self, world: &mut World, group: GroupId) -> Option<PlayerHandle> {
        if matches!(self, Self::Clear) {
            live_group(world, group).goal = None;
            None
        } else {
            finish_in(world, group)
        }
    }
}

/// `ClearGoal()`.
pub fn clear_goal<H: GroupHost>(h: &mut H, g: GroupId, sim_world: &mut crate::World) {
    h.end_order(g, OrderEnd::Clear, sim_world);
}

/// `SetGoal(goal, queued)`: the group moves together for a location goal asking for it.
pub fn set_goal<H: GroupHost>(h: &mut H, g: GroupId, goal: Option<GoalId>, queued: bool, sim_world: &mut crate::World) {
    order_goal(h, g, goal, queued, None, sim_world);
}

pub(crate) fn install_goal<H: GroupHost>(
    world: &mut World,
    g: GroupId,
    goal: Option<GoalId>,
    queued: bool,
    action: Option<EEUnitActionID>,
) {
    let together = H::goal_moves_together(world, goal);
    GroupOrder {
        group: g,
        goal: Some(goal),
        queued: Some(queued),
        together: Some(together),
        action,
        ..GroupOrder::new(g)
    }
    .apply_in(world)
    .expect("live group handle");
}

pub(crate) fn order_goal<H: GroupHost>(
    h: &mut H,
    g: GroupId,
    goal: Option<GoalId>,
    queued: bool,
    action: Option<EEUnitActionID>,
    sim_world: &mut crate::World,
) {
    h.end_order(g, OrderEnd::Install { goal, queued, action }, sim_world);
}

/// `Finish()`: the goal dropped, the group (referenced) into the player's finished groups.
pub fn finish<H: GroupHost>(h: &mut H, g: GroupId, sim_world: &mut crate::World) {
    h.end_order(g, OrderEnd::Finish, sim_world);
}

/// Publish only after goal destruction returns. Clearing the link, taking
/// the list's reference and marking completion need no further callbacks.
pub(in crate::units) fn finish_in(world: &mut World, group: GroupId) -> Option<PlayerHandle> {
    let gr = live_group(world, group);
    gr.goal = None;
    let player = gr.player;
    HoldGroup { group, finished: true }.apply_in(world);
    player
}

/// Freeze the bound before the old goal is deleted, but resolve members
/// only after the group has been cleared and the formation transferred.
#[derive(Clone, Copy)]
pub struct Fill {
    pub(super) group: GroupId,
    pub(in crate::units) selection: GroupId,
    pub(super) count: usize,
    pub(in crate::units) sort: bool,
    pub(super) slot: i64,
}

impl Fill {
    pub(super) fn prepare_in(&self, world: &mut World) -> crate::units::ffi::SelectedMembers {
        self.begin(world);
        if self.sort {
            let order = MemberOrder::Selection;
            let sorted = order.prepare(world, world, self.selection);
            order.publish(world, self.selection, sorted);
        }
        self.candidates(world, world)
    }

    #[cfg(test)]
    fn admit(&self, h: &mut impl GroupHost, taken: crate::units::ffi::SelectedMembers, sim_world: &mut crate::World) {
        let indices = taken.finish();
        if !indices.is_empty() {
            h.add_members(
                GroupSource::Known(self.group),
                MemberBatch::Fill { selection: self.selection, indices },
                sim_world,
            );
        }
    }

    pub(in crate::units) fn begin(&self, world: &mut World) {
        GroupSetup::Fill { group: self.group, selection: self.selection }.apply_in(world);
    }
    pub(in crate::units) fn candidates(
        &self,
        world: &World,
        records: &impl GroupRecords,
    ) -> crate::units::ffi::SelectedMembers {
        let group = group_in(world, self.selection);
        let ids = group.units.iter().take(self.count).map(|&u| records.snapshot(u).id).collect::<Vec<_>>();
        records.fill_members(group.player, &ids, self.slot)
    }
}

/// `Fill(selection, sort, slot)`: emptied, idle, the selection's formation; the selection's valid living units of the
/// formation slot taken in its order (sorted first for sort 0), each out of its old active group; the speeds; for
/// sort 1 sorted slowest first.
#[cfg(test)]
pub fn fill<H: GroupHost>(
    h: &mut H,
    g: GroupId,
    selection: GroupId,
    sort: i64,
    slot: i64,
    sim_world: &mut crate::World,
) {
    let (count, goal) = (len(sim_world, selection), group_in(sim_world, g).goal);
    if let Some(goal) = goal {
        h.delete_goal(goal, sim_world);
    }
    let clear = h.world_owner().update_in(sim_world, |world| {
        GroupOrder { group: g, goal: Some(None), reset_offsets: true, ..GroupOrder::new(g) }
            .apply_in(world)
            .expect("live group handle");
        ClearGroup::begin(world, g)
    });
    clear.finish(h, sim_world);
    let fill = Fill { group: g, selection, count, sort: sort == 0, slot };
    let taken = h.fill_candidates(fill, sim_world);
    fill.admit(h, taken, sim_world);
    h.order_members(g, MemberOrder::Active { by_speed: sort == 1 }, sim_world);
}

/// Fill and sort a fresh group in the allocation borrow. Commit the
/// selection capture before admitting anyone. Only a member leaving its
/// previous group or a group destructor can interrupt the edit.
pub(in crate::units) fn form_group(
    h: &mut super::super::group_host::GameGroups<'_>,
    player: PlayerHandle,
    selection: GroupId,
    formation: super::super::host::Formation,
    sim_world: &mut crate::World,
) -> Option<(GroupId, Option<UnitHandle>)> {
    use super::super::host::{Formation, GroupTransfer};
    use std::ops::ControlFlow;
    let mut pending = None;
    loop {
        let next = (|world: &mut crate::World| {
            let (group, indices) = pending.get_or_insert_with(|| {
                let group = new_in(world, GroupKind::Active, player, 0);
                let fill = Fill {
                    group,
                    selection,
                    count: len(world, selection),
                    sort: !formation.by_speed(),
                    slot: formation.slot().into(),
                };
                (group, fill.prepare_in(world).finish().into_iter())
            });
            let group = *group;
            for index in indices.by_ref() {
                let source = MemberSource::Selected { source: selection, index: index as usize };
                let after = source.publish_in(world, group);
                if !matches!(after, AddedMember::Done) {
                    return ControlFlow::Continue((group, after));
                }
            }
            let order = MemberOrder::Active { by_speed: formation.by_speed() };
            let sorted = order.prepare(world, world, group);
            order.publish(world, group, sorted);
            if let Formation::Attack { queued, .. } = formation {
                live_group(world, group).fields.is_queued = queued;
            }
            match formation.transfer(members(world, group).is_empty()) {
                GroupTransfer::Keep => (),
                GroupTransfer::Pending => group_lists_mut(world, player).pending.push(group),
                GroupTransfer::Release => return ControlFlow::Break(Err(ReleaseGroup(group).apply_in(world))),
            }
            let resource = if let Formation::Resource { queued, target } = formation {
                live_group(world, group).fields.is_queued = queued;
                super::super::unit_queries::UnitQueries::order(target).resolve(world).handle
            } else {
                None
            };
            ControlFlow::Break(Ok((group, resource)))
        })(sim_world);
        match next {
            ControlFlow::Continue((group, after)) => after.finish(h, group, sim_world),
            ControlFlow::Break(Ok(kept)) => return Some(kept),
            ControlFlow::Break(Err(clear)) => {
                if let Some(clear) = clear {
                    destroy(h, clear, sim_world);
                }
                return None;
            }
        }
    }
}

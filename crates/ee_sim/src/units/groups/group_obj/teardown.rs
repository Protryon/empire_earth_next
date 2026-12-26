//! The end of all groups of a player.

use super::*;

// ---- the player's groups (EEPlayer's destructor, Reset, Clear, RemovalsDone and tick)

/// The running list belongs to Reset and Clear as well as the destructor.
/// Only the destructor releases finished groups and selection slots.
#[derive(Clone, Copy)]
pub enum GroupTeardown {
    Running,
    Remaining,
}

pub(in crate::units) struct GroupRelease {
    groups: std::vec::IntoIter<GroupId>,
    after_clear: Option<GroupId>,
}

impl GroupTeardown {
    pub(in crate::units) fn begin(self, records: &impl GroupRecords, player: PlayerHandle) -> GroupRelease {
        let groups = match self {
            Self::Running => records.player_groups(player, GroupList::Running).to_vec(),
            Self::Remaining => {
                let mut finished = records.player_groups(player, GroupList::Finished).to_vec();
                finished.extend(records.player_group_slots(player).in_order().flatten());
                finished
            }
        };
        GroupRelease { groups: groups.into_iter(), after_clear: None }
    }
}

impl GroupRelease {
    /// Freeze only the handles. A destructor can change any later group.
    /// Keep both Clear calls for selections: each one publishes outlines.
    pub(in crate::units) fn advance(&mut self, world: &mut World) -> Option<GroupCallback> {
        loop {
            let group = if let Some(group) = self.after_clear.take() {
                group
            } else {
                let group = self.groups.next()?;
                let clear = ClearGroup::begin(world, group);
                if clear.needs_callback() {
                    self.after_clear = Some(group);
                    return Some(GroupCallback::Clear(clear));
                }
                group
            };
            if let Some(callback) = ReleaseGroup(group).apply_in(world).map(GroupCallback::Destroy) {
                return Some(callback);
            }
        }
    }
}

pub fn release_running<H: GroupHost>(h: &mut H, player: PlayerHandle, sim_world: &mut crate::World) {
    h.release_groups(player, GroupTeardown::Running, sim_world);
}

pub fn release_others<H: GroupHost>(h: &mut H, player: PlayerHandle, sim_world: &mut crate::World) {
    h.release_groups(player, GroupTeardown::Remaining, sim_world);
}

/// `Reset`'s and `Clear`'s: the active selection and the 20 hot-key groups emptied.
pub fn clear_selections<H: GroupHost>(h: &mut H, player: PlayerHandle, sim_world: &mut crate::World) {
    clear_active_selection(h, player, sim_world);
    for index in 0..20 {
        clear_with_notice(h, GroupSource::Saved { player, index }, None, sim_world);
    }
}

/// The running list is fixed at entry. The finished list is sampled only
/// after every goal destructor returns. A release can change either list.
pub(in crate::units) struct GroupRemovals {
    pub(super) running: std::vec::IntoIter<GroupId>,
    pub(super) finished: Option<std::vec::IntoIter<GroupId>>,
    resume: RemovalStep,
    pub(super) callback: Option<GroupCallback>,
}

enum RemovalStep {
    Scan,
    Publish(GroupId),
    ReleaseFinished(GroupId),
    CheckRunning(GroupId),
    Erase(GroupId),
}

pub(in crate::units) enum GroupCallback {
    DeleteGoal(GoalId),
    Clear(ClearGroup),
    Destroy(ClearGroup),
}

pub(in crate::units) fn group_lists_mut(world: &mut World, player: PlayerHandle) -> &mut EeUnitsPlayerGroups {
    world.player_by_handle_mut(player).and_then(|pl| pl.group_lists.as_mut()).expect("live player group lists")
}

impl GroupRemovals {
    pub(in crate::units) fn begin(world: &World, player: PlayerHandle) -> Option<Box<Self>> {
        let lists =
            world.player_by_handle(player).and_then(|pl| pl.group_lists.as_ref()).expect("live player for group lists");
        if lists.running.is_empty() && lists.finished.is_empty() {
            return None;
        }
        Some(Box::new(Self {
            running: lists.running.clone().into_iter(),
            finished: None,
            resume: RemovalStep::Scan,
            callback: None,
        }))
    }

    pub(in crate::units) fn advance(&mut self, world: &mut World, player: PlayerHandle) -> bool {
        debug_assert!(self.callback.is_none());
        loop {
            match std::mem::replace(&mut self.resume, RemovalStep::Scan) {
                RemovalStep::Scan => {
                    if let Some(group) = self.running.next() {
                        if world.player_groups(player, GroupList::Finished).contains(&group) {
                            continue;
                        }
                        let gr = group_in(world, group);
                        if !gr.units.is_empty() {
                            continue;
                        }
                        self.resume = RemovalStep::Publish(group);
                        if let Some(goal) = gr.goal {
                            self.callback = Some(GroupCallback::DeleteGoal(goal));
                            return true;
                        }
                        continue;
                    }
                    let finished = self
                        .finished
                        .get_or_insert_with(|| group_lists_mut(world, player).finished.clone().into_iter());
                    let Some(group) = finished.next() else {
                        group_lists_mut(world, player).finished.clear();
                        return false;
                    };
                    self.resume = RemovalStep::ReleaseFinished(group);
                    let clear = ClearGroup::begin(world, group);
                    if clear.needs_callback() {
                        self.callback = Some(GroupCallback::Clear(clear));
                        return true;
                    }
                }
                RemovalStep::Publish(group) => {
                    let owner = finish_in(world, group);
                    group_lists_mut(world, owner.expect("a running group has a player")).finished.push(group);
                }
                RemovalStep::ReleaseFinished(group) => {
                    self.resume = RemovalStep::CheckRunning(group);
                    if let Some(callback) = ReleaseGroup(group).apply_in(world).map(GroupCallback::Destroy) {
                        self.callback = Some(callback);
                        return true;
                    }
                }
                RemovalStep::CheckRunning(group) => {
                    if world.player_groups(player, GroupList::Running).contains(&group) {
                        self.resume = RemovalStep::Erase(group);
                        if let Some(callback) = ReleaseGroup(group).apply_in(world).map(GroupCallback::Destroy) {
                            self.callback = Some(callback);
                            return true;
                        }
                    }
                }
                RemovalStep::Erase(group) => group_lists_mut(world, player).erase_first(GroupList::Running, group),
            }
        }
    }

    pub(in crate::units) fn deliver(&mut self, host: &mut impl GroupHost, sim_world: &mut crate::World) {
        self.callback.take().expect("group removal callback").deliver(host, sim_world);
    }
}

impl GroupCallback {
    pub(in crate::units) fn deliver(self, host: &mut impl GroupHost, sim_world: &mut crate::World) {
        match self {
            GroupCallback::DeleteGoal(goal) => host.delete_goal(goal, sim_world),
            GroupCallback::Clear(clear) => clear.finish(host, sim_world),
            GroupCallback::Destroy(clear) => destroy(host, clear, sim_world),
        }
    }
}

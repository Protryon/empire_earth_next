//! How units leave a group: one member, all of them, and a member on its way.

use super::*;

/// Advance only after the caller releases the previous member. Dereferencing
/// it can append members or remove the entire remaining list.
struct ClearMembers {
    group: GroupId,
    released: bool,
    selection: bool,
}

impl PlayerMutation for ClearMembers {
    type Output = Option<UnitHandle>;

    fn apply_in(self, world: &mut World) -> Self::Output {
        let gr = live_group(world, self.group);
        if self.released && !gr.units.is_empty() {
            gr.units.remove(0);
        }
        if let Some(&next) = gr.units.first() {
            return Some(next);
        }
        gr.kind_flags = UnitKinds::NONE;
        gr.type_counts.clear();
        if self.selection {
            gr.needs_sort = false;
        } else if gr.kind == GroupKind::Active {
            update_group_speeds(world, self.group);
        }
        None
    }
}

/// Stop before clearing a link that triggered group destruction. The
/// destructor still observes that link, and can replace later members.
pub(in crate::units) fn unlink_active_in(
    world: &mut World,
    group: GroupId,
    indices: &mut std::ops::Range<usize>,
) -> Result<Option<UnitHandle>, (UnitHandle, ClearGroup)> {
    for index in indices {
        let Some(unit) = unit_at(world, group, index) else { continue };
        let old = crate::world::UnitView::from_world_handle(world, unit)
            .filter(|view| view.is_complex())
            .and_then(|view| view.active_group_id());
        if let Some(old) = old {
            if let Some(clear) = ReleaseGroup(old).begin(world) {
                return Err((unit, clear));
            }
        }
        super::super::step::UnitStep::for_tick(world, unit).change_membership(Membership::Clear);
    }
    Ok(first_active_release(world, group))
}

pub(in crate::units) fn first_active_release(world: &mut World, group: GroupId) -> Option<UnitHandle> {
    ClearMembers { group, selection: false, released: false }.apply_in(world)
}

/// The initial group count belongs to the command. Only the active group
/// uses that count. Releasing each unit can change the remaining list.
pub(crate) struct ClearGroup {
    pub(super) group: GroupId,
    pub(super) kind: GroupKind,
    unlink: usize,
    pub(super) next: Option<UnitHandle>,
}

impl ClearGroup {
    pub(super) fn needs_callback(&self) -> bool {
        self.unlink != 0 || self.next.is_some() || self.kind == GroupKind::Selected
    }

    pub(super) fn begin(world: &mut World, group: GroupId) -> Self {
        let gr = group_in(world, group);
        let kind = gr.kind;
        let unlink = if kind == GroupKind::Active { gr.units.len() } else { 0 };
        let next = if unlink == 0 {
            ClearMembers { group, selection: kind == GroupKind::Selected, released: false }.apply_in(world)
        } else {
            None
        };
        Self { group, kind, unlink, next }
    }

    pub(super) fn finish(self, h: &mut impl GroupHost, sim_world: &mut crate::World) {
        let Self { group, kind, unlink, mut next } = self;
        let selection = kind == GroupKind::Selected;
        if unlink > 0 {
            next = h.unlink_active(group, unlink, sim_world);
        }
        while let Some(unit) = next {
            h.dereference_unit(unit, sim_world);
            next = apply_group_mutation(h, ClearMembers { group, selection, released: true }, sim_world);
        }
        if selection {
            h.refresh_outlines(group, SelectionRefresh::Cleared, sim_world);
        }
    }
}

/// Unlink active members before releasing their references. A saved button
/// is posted after the group has finished clearing.
pub(super) fn clear_with_notice(
    h: &mut impl GroupHost,
    source: GroupSource,
    button: Option<i32>,
    sim_world: &mut crate::World,
) -> Option<GroupId> {
    let g = h.resolve_group(sim_world, source)?;
    let clear = h.world_owner().update_in(sim_world, |world| ClearGroup::begin(world, g));
    let group = clear.group;
    clear.finish(h, sim_world);
    if let Some(index) = button {
        h.post_saved_group(index, sim_world);
    }
    Some(group)
}

pub fn clear<H: GroupHost>(h: &mut H, g: GroupId, sim_world: &mut crate::World) {
    clear_with_notice(h, GroupSource::Known(g), None, sim_world);
}

pub(in crate::units) fn clear_active_selection(
    h: &mut impl GroupHost,
    player: PlayerHandle,
    sim_world: &mut crate::World,
) -> Option<GroupId> {
    clear_with_notice(h, GroupSource::Active(player), None, sim_world)
}

pub(in crate::units) fn clear_saved_button(
    h: &mut impl GroupHost,
    player: PlayerHandle,
    index: i32,
    sim_world: &mut crate::World,
) {
    clear_with_notice(h, GroupSource::Saved { player, index: i64::from(index) }, Some(index + 1), sim_world);
}

pub struct RemoveMember {
    pub(in crate::units) group: GroupId,
    pub(in crate::units) unit: UnitHandle,
    pub(in crate::units) slot: Option<(usize, ClassId)>,
    pub(in crate::units) active: bool,
}

impl RemoveMember {
    pub(in crate::units) fn erase(&self, world: &mut World) -> bool {
        let Some((index, unit_type)) = self.slot else { return false };
        let gr = live_group(world, self.group);
        gr.units.remove(index);
        let Some(count) = gr.type_counts.get_mut(&unit_type) else { return false };
        *count -= 1;
        if *count != 0 {
            return false;
        }
        gr.type_counts.remove(&unit_type);
        true
    }

    pub(in crate::units) fn remaining_flags(&self, world: &World, records: &impl GroupRecords) -> UnitKinds {
        group_in(world, self.group)
            .units
            .iter()
            .fold(UnitKinds::NONE, |flags, &unit| flags | records.snapshot(unit).kind_flags)
    }

    pub(in crate::units) fn previous(&self, records: &impl GroupRecords) -> Option<GroupId> {
        if self.active {
            records.snapshot(self.unit).active_group
        } else {
            None
        }
    }
    pub(in crate::units) fn publish_flags(&self, world: &mut World, flags: UnitKinds) {
        live_group(world, self.group).kind_flags = flags;
    }

    pub(super) fn prepare(
        world: &World,
        records: &impl GroupRecords,
        group: GroupId,
        unit: UnitHandle,
        active: bool,
    ) -> Self {
        let slot = group_in(world, group)
            .units
            .iter()
            .position(|&u| u == unit)
            .map(|index| (index, records.snapshot(unit).unit_type));
        Self { group, unit, slot, active }
    }
}

pub(in crate::units) fn owns_selection(records: &impl GroupRecords, player: Option<PlayerHandle>) -> bool {
    player == records.current_selection().map(|(local, _)| local)
}

/// The active selection is fixed before replacing complex units. Hot keys
/// remain live until all previous membership callbacks have returned.
pub struct GroupSwap {
    player: PlayerHandle,
    old: UnitHandle,
    new: UnitHandle,
    replace: Option<bool>,
    hotkeys: std::ops::Range<i64>,
    current: (GroupId, bool),
    notice: bool,
}

impl GroupSwap {
    pub(super) fn next(&mut self, world: &World, records: &impl GroupRecords, active: GroupId) -> Option<GroupId> {
        if self.replace.is_none() {
            self.replace = Some(records.snapshot(self.old).player == records.snapshot(self.new).player);
            if contains(world, active, self.old) {
                self.current = (active, true);
                return Some(active);
            }
        }
        for index in self.hotkeys.by_ref() {
            let Some(saved) = records.saved_group_at(self.player, index) else {
                continue;
            };
            if contains(world, saved, self.old) {
                self.current = (saved, false);
                return Some(saved);
            }
        }
        self.notice = owns_selection(records, Some(self.player));
        None
    }
}

pub(in crate::units) fn swap_selection(
    h: &mut impl super::super::selection::SelectionHost,
    player: PlayerHandle,
    active: GroupId,
    (old, new): (UnitHandle, UnitHandle),
    sim_world: &mut crate::World,
) {
    let mut swap =
        GroupSwap { player, old, new, replace: None, hotkeys: 0..20, current: (active, true), notice: false };
    while h.remove_member(active, RemovalSource::Swap(&mut swap), sim_world).is_some() {
        let (group, selected) = swap.current;
        if swap.replace == Some(true) {
            add(h, group, new, sim_world);
        }
        if selected {
            copy_player_selection(h, player, sim_world);
        }
    }
    if swap.notice {
        h.post_selection(sim_world);
    }
}

pub enum RemovalSource<'a> {
    Swap(&'a mut GroupSwap),
    Notified(UnitHandle),
    Unit(UnitHandle),
    Filter { test: u32, start: usize },
}

pub enum Removal {
    Notify { group: GroupId, index: i32, unit: UnitHandle },
    Member { removal: RemoveMember, selection: Option<Option<PlayerHandle>> },
}

impl RemovalSource<'_> {
    pub(in crate::units) fn prepare(
        self,
        world: &World,
        records: &impl GroupRecords,
        group: GroupId,
    ) -> Option<(usize, Removal)> {
        let (index, unit, group) = match self {
            Self::Swap(swap) => (0, swap.old, swap.next(world, records, group)?),
            Self::Notified(unit) => {
                let removal = RemoveMember::prepare(world, records, group, unit, false);
                return Some((0, Removal::Member { removal, selection: None }));
            }
            Self::Unit(unit) => (0, unit, group),
            Self::Filter { test, start } => {
                let members = &world.groups().get(group)?.units;
                let (index, unit) =
                    members.iter().copied().enumerate().skip(start).find(|&(_, unit)| !records.keeps(test, unit))?;
                (index, unit, group)
            }
        };
        let gr = group_in(world, group);
        let plan = if gr.kind == GroupKind::Saved && gr.units.first() == Some(&unit) {
            Removal::Notify { group, index: gr.index, unit }
        } else {
            Removal::Member {
                removal: RemoveMember::prepare(world, records, group, unit, gr.kind == GroupKind::Active),
                selection: (gr.kind == GroupKind::Selected).then_some(gr.player),
            }
        };
        Some((index, plan))
    }
}

/// The first release must see the original slot. After a destructor
/// returns, recalculate flags and active links from the surviving records.
enum RemovePhase<'a> {
    #[cfg(not(test))]
    Scan {
        walk: &'a mut super::super::ag::FilterWalk,
        groups: &'a mut super::super::ag::SplitGroups,
        result: &'a mut Option<(UnitHandle, super::super::ag::Departure)>,
    },
    Locate(RemovalSource<'a>),
    Release(RemoveMember),
    Erase(RemoveMember),
    DropGroup(UnitHandle, GroupId),
    Unlink(UnitHandle),
    DropHold(UnitHandle),
    Refresh(UnitHandle, Option<PlayerHandle>),
    Stamp,
    Done,
}

pub(super) enum RemoveCall {
    Saved(i32),
    Release(super::super::cu_records::FinalRelease),
    Destroy(ClearGroup),
    Cancel(PathRequestId),
    Selection,
    Publish,
}

pub(in crate::units) struct RemovePass<'a> {
    phase: RemovePhase<'a>,
    group: GroupId,
    index: Option<usize>,
    /// The owner of the selection a member leaves, which a group without a player also has none of.
    selection: Option<Option<PlayerHandle>>,
}

impl<'a> RemovePass<'a> {
    pub(in crate::units) fn new(group: GroupId, source: RemovalSource<'a>) -> Self {
        Self { phase: RemovePhase::Locate(source), group, index: None, selection: None }
    }

    pub(super) fn advance(&mut self, world: &mut World) -> Option<RemoveCall> {
        use super::super::cu_records::FinalRelease;
        use super::super::step::UnitStep;
        use RemovePhase::*;
        loop {
            match std::mem::replace(&mut self.phase, Done) {
                #[cfg(not(test))]
                Scan { walk, groups, result } => {
                    use super::super::ag::Departure;
                    let (unit, call) = walk.next(world, groups)?;
                    // The walk can switch to the split group while scanning.
                    self.group = walk.group;
                    match call {
                        Departure::CheckRange { .. } => {
                            *result = Some((unit, call));
                            return None;
                        }
                        // The caller keeps a separate hold through split admission.
                        Departure::HoldAttacker => {
                            UnitStep::for_tick(world, unit).retain();
                        }
                        _ => {}
                    }
                    *result = Some((unit, call));
                    self.phase = Locate(RemovalSource::Unit(unit));
                }
                Locate(source) => {
                    let (index, plan) = source.prepare(world, world, self.group)?;
                    self.index.get_or_insert(index);
                    match plan {
                        Removal::Notify { group, index, unit } => {
                            self.group = group;
                            self.phase = Locate(RemovalSource::Notified(unit));
                            return Some(RemoveCall::Saved(index));
                        }
                        Removal::Member { removal, selection } => {
                            self.group = removal.group;
                            self.selection = selection;
                            if removal.active {
                                UnitStep::for_tick(world, removal.unit).retain();
                            }
                            self.phase = Release(removal);
                        }
                    }
                }
                Release(removal) => {
                    let last = removal.slot.and_then(|_| FinalRelease::take(world, Some(removal.unit)));
                    self.phase = Erase(removal);
                    if let Some(last) = last {
                        return Some(RemoveCall::Release(last));
                    }
                }
                Erase(removal) => {
                    if removal.erase(world) {
                        let flags = removal.remaining_flags(world, world);
                        removal.publish_flags(world, flags);
                    }
                    if removal.active {
                        let old = removal.previous(world);
                        self.phase = old.map_or(Unlink(removal.unit), |old| DropGroup(removal.unit, old));
                    } else if let Some(player) = self.selection {
                        self.phase = Refresh(removal.unit, player);
                    }
                }
                DropGroup(unit, old) => {
                    self.phase = Unlink(unit);
                    if let Some(clear) = ReleaseGroup(old).begin(world) {
                        return Some(RemoveCall::Destroy(clear));
                    }
                }
                Unlink(unit) => {
                    self.phase = DropHold(unit);
                    let mut step = UnitStep::for_tick(world, unit);
                    if let Some(path) = step.change_membership(Membership::Remove(self.group)) {
                        return Some(RemoveCall::Cancel(path));
                    }
                }
                DropHold(unit) => return FinalRelease::take(world, Some(unit)).map(RemoveCall::Release),
                Refresh(unit, player) => {
                    self.phase = Stamp;
                    if (SelectionRefresh::Removed { unit, player }).apply_in(world, self.group) {
                        return Some(RemoveCall::Selection);
                    }
                }
                Stamp => {
                    stamp_membership_change(world, self.group);
                    return None;
                }
                Done => return None,
            }
            if world.has_outputs() {
                return Some(RemoveCall::Publish);
            }
        }
    }
}

#[cfg(not(test))]
pub(in crate::units) fn next_departure(
    h: &mut super::super::group_host::GameGroups<'_>,
    walk: &mut super::super::ag::FilterWalk,
    groups: &mut super::super::ag::SplitGroups,
    sim_world: &mut crate::World,
) -> Option<(UnitHandle, super::super::ag::Departure)> {
    let mut result = None;
    RemovePass {
        group: walk.group,
        phase: RemovePhase::Scan { walk, groups, result: &mut result },
        index: None,
        selection: None,
    }
    .run(h, sim_world);
    result
}

impl RemovePass<'_> {
    pub(in crate::units) fn run(
        mut self,
        h: &mut super::super::group_host::GameGroups<'_>,
        sim_world: &mut crate::World,
    ) -> Option<usize> {
        while let Some(call) =
            super::super::group_host::GroupWorld::world_owner(h).update_in(sim_world, |world| self.advance(world))
        {
            match call {
                RemoveCall::Saved(index) => h.post_saved_group(index, sim_world),
                RemoveCall::Release(last) => {
                    #[cfg(not(test))]
                    last.finish(super::super::group_host::GroupWorld::world_owner(h), sim_world);
                    #[cfg(test)]
                    let _ = last;
                }
                RemoveCall::Destroy(clear) => destroy(h, clear, sim_world),
                RemoveCall::Cancel(path) => h.cancel_and_release(path, sim_world),
                RemoveCall::Selection => h.post_selection(sim_world),
                RemoveCall::Publish => {}
            }
            if matches!(self.phase, RemovePhase::Done) {
                break;
            }
        }
        self.index
    }
}

#[test]
fn active_removal_keeps_the_last_holder_until_the_link_is_cleared() {
    let mut world = World::new();
    let group = new_active_group(&mut world, None);
    let (key, _) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    let unit = world.units().key_of(key).unwrap();
    world.units_mut().get_mut(key).unwrap().rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    live_group(&mut world, group).units.push(unit);
    super::super::step::UnitStep::for_tick(&mut world, unit).change_membership(Membership::Join(group));
    let mut pass = RemovePass::new(group, RemovalSource::Unit(unit));
    let Some(RemoveCall::Release(last)) = pass.advance(&mut world) else { panic!("expected last release") };
    assert_eq!(last.unit, Some(unit));
    assert!(group_in(&world, group).units.is_empty());
    assert_eq!(world.units().get(key).unwrap().complex.active_group, None);
    assert_eq!(references(&world, group), 1);
    assert!(pass.advance(&mut world).is_none());
}

#[test]
fn saved_removal_resolves_the_slot_after_notice_and_erases_after_final_release() {
    let mut world = World::new();
    let saved = unowned(&mut world, GroupKind::Saved, 10);
    let [key, first, late] =
        [(); 3].map(|()| world.units_mut().insert(Box::new(crate::world::Unit::new(false)), false).0);
    let [victim, first, late] = [key, first, late].map(|id| world.units().key_of(id).unwrap());
    world.units_mut().get_mut(key).unwrap().rts.object_kind = crate::units::kinds::ObjectKind::Unit;
    let kind = world.snapshot(victim).unit_type;
    let gr = live_group(&mut world, saved);
    gr.units = vec![victim, first];
    gr.type_counts.insert(kind, 2);
    let mut pass = RemovePass::new(saved, RemovalSource::Unit(victim));
    assert!(matches!(pass.advance(&mut world), Some(RemoveCall::Saved(10))));
    assert_eq!(world.units().holders(key), Some(1));
    live_group(&mut world, saved).units.swap(0, 1);
    let Some(RemoveCall::Release(last)) = pass.advance(&mut world) else { panic!("expected last release") };
    assert_eq!(last.unit, Some(victim));
    assert_eq!(group_in(&world, saved).units, [first, victim]);
    world.units_mut().remove(key).unwrap();
    live_group(&mut world, saved).units.push(late);
    assert!(pass.advance(&mut world).is_none());
    assert_eq!(group_in(&world, saved).units, [first, late]);
    assert_eq!(group_in(&world, saved).type_counts[&kind], 1);
}

/// `RemoveUnit(unit)` (virtual): a hot-key group refreshes its button first when the unit was its first; a selection
/// refreshes the outlines and the user interface after and forgets its saved group; an active group also unlinks
/// the unit, forgets its destination, recomputes its speeds and takes it out of its path request (cancelling one
/// left empty). The unit is held across (the original's use after free of a dead unit's last reference).
pub fn remove_unit<H: GroupHost>(h: &mut H, g: GroupId, unit: UnitHandle, sim_world: &mut crate::World) {
    h.remove_member(g, RemovalSource::Unit(unit), sim_world).expect("explicit member");
}

pub(in crate::units) fn remove_path_member(world: &mut World, group: GroupId, member_id: u32) -> Option<PathRequestId> {
    for request in live_group(world, group).requests.values_mut() {
        if let Some(pos) = request.unit_ids.iter().position(|&id| id == member_id as i32) {
            request.unit_ids.remove(pos);
            return request.path.filter(|_| request.unit_ids.is_empty());
        }
    }
    None
}

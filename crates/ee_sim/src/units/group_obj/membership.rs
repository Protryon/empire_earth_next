//! How units join a list of a group.

use super::*;

/// The previous reference is released first, outside the membership edit,
/// since releasing it can run callbacks and destroy the old group.
#[derive(Clone, Copy)]
pub enum Membership {
    Join(GroupId),
    Remove(GroupId),
    Clear,
}

impl Membership {
    pub(in crate::units) fn link(self) -> Option<GroupId> {
        match self {
            Self::Join(group) => Some(group),
            Self::Remove(_) | Self::Clear => None,
        }
    }
    /// Finish all group bookkeeping before a path cancellation can reenter.
    pub(in crate::units) fn apply(self, world: &mut World, id: u32) -> Option<PathRequestId> {
        match self {
            Self::Join(group) => {
                let gr = world.groups_mut().get_mut(group).expect("live group handle");
                gr.references = gr.references.wrapping_add(1);
                None
            }
            Self::Remove(group) => {
                world.groups_mut().get_mut(group).expect("live group handle").destinations.remove(&id);
                update_group_speeds(world, group);
                let path = remove_path_member(world, group, id)?;
                // The saved map key can differ from the restored path ID.
                // Cancel by the live ID, as CancelPathRequest does.
                let key = i64::from(request::get_in(world, path).expect("live path request").r.id);
                TakeRequest(group, key).apply_in(world)?.path
            }
            Self::Clear => None,
        }
    }
}

impl super::super::step::UnitStep<'_> {
    pub(in crate::units) fn change_membership(&mut self, change: Membership) -> Option<PathRequestId> {
        if let Some(unit) = self.key.and_then(|id| self.world.units_mut().get_mut(id)) {
            unit.complex.active_group = change.link();
        }
        change.apply(self.world, self.id)
    }
}

/// A plain insertion also covers restoring an active group before its saved speeds are applied.
#[derive(Clone, Copy)]
pub enum Append {
    Plain,
    Selection { sort: bool },
    Active,
}

/// Resolve one source at a time. Button notifications, selection changes
/// and previous group releases can change the next source record.
#[derive(Clone, Copy)]
pub enum MemberSource {
    Unit(UnitHandle),
    Fill(UnitHandle),
    JoinAfterRelease(UnitHandle),
    Selected { source: GroupId, index: usize },
    Restore(u32),
    Copy { source: GroupId, index: usize },
}

/// A copy into a saved slot posts its button before the source remembers
/// the slot. Selecting a slot instead stamps the target after the last add.
#[derive(Clone, Copy)]
pub enum CopyEnd {
    Plain,
    Assign,
    Select { remember: bool },
}

pub enum MemberBatch {
    One(MemberSource),
    Copy { source: GroupId, end: CopyEnd },
    Restore,
    Fill { selection: GroupId, indices: Vec<u32> },
}

impl MemberBatch {
    /// Freeze only the count or saved IDs. Never cache membership or
    /// eligibility across a button post, a selection notice or a departure.
    pub(in crate::units) fn begin(
        &self,
        world: &mut World,
        group: GroupId,
        copy_count: Option<usize>,
    ) -> impl ExactSizeIterator<Item = MemberSource> + '_ {
        let mut ids = Vec::new();
        let count = match self {
            Self::One(_) => 1,
            Self::Copy { source, .. } => {
                let count = copy_count.expect("source count before target clear");
                GroupSetup::Copy { group, other: *source, count }.apply_in(world);
                count
            }
            Self::Restore => {
                ids = std::mem::take(&mut live_group(world, group).saved_units);
                ids.len()
            }
            Self::Fill { indices, .. } => indices.len(),
        };
        (0..count).map(move |index| match self {
            Self::One(member) => *member,
            Self::Copy { source, .. } => MemberSource::Copy { source: *source, index },
            Self::Restore => MemberSource::Restore(ids[index]),
            Self::Fill { selection, indices } => {
                MemberSource::Selected { source: *selection, index: indices[index] as usize }
            }
        })
    }

    pub(in crate::units) fn finish_copy(&self, world: &mut World, group: GroupId) -> AddedMember {
        if let Self::Copy { source, end, .. } = self {
            match end {
                CopyEnd::Plain => (),
                CopyEnd::Assign => return AddedMember::Saved(group_in(world, group).index),
                CopyEnd::Select { remember } => {
                    let saved = if *remember { HotKeyLink::Group(*source) } else { HotKeyLink::None };
                    SelectionChange { group, saved: Some(saved), stamp: true }.apply_in(world);
                }
            }
        }
        AddedMember::Done
    }

    pub(super) fn needs_finish(&self) -> bool {
        matches!(self, Self::Restore | Self::Copy { end: CopyEnd::Assign | CopyEnd::Select { .. }, .. })
    }
}

/// Only effects that can reenter the group need to leave the edit.
pub enum AddedMember {
    Done,
    Saved(i32),
    Selected { unit: UnitHandle },
    Admit { unit: UnitHandle, departure: Departure },
    RemoveForFill { unit: UnitHandle, old: GroupId },
    FillAfterRelease { unit: UnitHandle, old: Option<GroupId> },
}

impl AddedMember {
    pub(crate) fn finish(self, h: &mut impl GroupHost, g: GroupId, sim_world: &mut crate::World) {
        match self {
            Self::Done => {}
            Self::Saved(index) => h.post_saved_group(index, sim_world),
            Self::Selected { unit } => {
                h.post_selection(sim_world);
                h.refresh_outlines(g, SelectionRefresh::Added(unit), sim_world);
            }
            Self::Admit { unit, departure } => finish_admission(h, g, unit, Some(departure), sim_world),
            Self::RemoveForFill { unit, old } => {
                remove_unit(h, old, unit, sim_world);
                h.add_members(GroupSource::Known(g), MemberBatch::One(MemberSource::Fill(unit)), sim_world);
            }
            Self::FillAfterRelease { unit, old } => {
                if let Some(old) = old {
                    dereference(h, old, sim_world);
                }
                h.add_members(GroupSource::Known(g), MemberBatch::One(MemberSource::JoinAfterRelease(unit)), sim_world);
            }
        }
    }
}

pub(in crate::units) struct Addition {
    pub unit: UnitHandle,
    pub member: GroupUnit,
    pub mode: Append,
    pub join: bool,
    pub after: AddedMember,
}

impl MemberSource {
    pub(crate) fn publish_in(self, world: &mut World, g: GroupId) -> AddedMember {
        if let Self::JoinAfterRelease(unit) = self {
            // Fill assigns the link even if the release made Add ineligible.
            super::super::step::UnitStep::for_tick(world, unit).change_membership(Membership::Join(g));
        }
        match self.prepare(world, world, g) {
            Ok(add) => add.publish(world, g),
            Err(after) => after,
        }
    }

    pub(in crate::units) fn prepare(
        self,
        world: &World,
        records: &impl GroupRecords,
        g: GroupId,
    ) -> Result<Addition, AddedMember> {
        use AddedMember::Done;
        let unit = match self {
            Self::Unit(u) | Self::Fill(u) | Self::JoinAfterRelease(u) => u,
            Self::Copy { source, index } | Self::Selected { source, index } => {
                unit_at(world, source, index).ok_or(Done)?
            }
            Self::Restore(id) => {
                let unit = records.member_by_id(id).ok_or(Done)?;
                records.snapshot(unit).complex.ok_or(Done)?
            }
        };
        self.prepare_resolved(world, records, g, unit, records.snapshot(unit))
    }

    /// Native loading can resolve the unit before its stored HP fraction
    /// has been converted. Use the projected record for the same Add rules.
    pub(in crate::units) fn prepare_resolved(
        self,
        world: &World,
        records: &impl GroupRecords,
        g: GroupId,
        unit: UnitHandle,
        member: GroupUnit,
    ) -> Result<Addition, AddedMember> {
        use AddedMember::Done;
        if let (Self::Selected { .. }, Some(old)) = (self, member.active_group) {
            return Err(AddedMember::RemoveForFill { unit, old });
        }
        let group = group_in(world, g);
        let mut add = Addition { unit, member, mode: Append::Plain, join: false, after: Done };
        // Fill assigns the active link even if Add will reject the unit.
        // A prior release may change eligibility, so check again after it returns.
        if matches!(self, Self::Fill(_) | Self::Selected { .. })
            && member.active_group != Some(g)
            && (member.active_group.is_some() || !admissible(&member))
        {
            return Err(AddedMember::FillAfterRelease { unit, old: member.active_group });
        }
        if matches!(self, Self::Copy { .. }) && (!member.valid || member.tile.is_none()) {
            return Err(Done);
        }
        match group.kind {
            GroupKind::Saved => {
                if member.hit_points <= 0 {
                    return Err(Done);
                }
                if group.units.is_empty() || group.units.first() == Some(&unit) {
                    add.after = AddedMember::Saved(group.index);
                }
            }
            GroupKind::Selected => {
                if !member.valid || group.units.contains(&unit) {
                    return Err(Done);
                }
                let current = records.current_selection().map(|(player, _)| player);
                add.mode = Append::Selection { sort: true };
                if group.player == current {
                    add.after = AddedMember::Selected { unit };
                }
            }
            GroupKind::Active => {
                let check = Admission::Check { remove_old: false };
                match check.decide(world, records, g, unit, &member) {
                    AdmissionDecision::Done => return Err(Done),
                    AdmissionDecision::Wait(departure) => return Err(AddedMember::Admit { unit, departure }),
                    AdmissionDecision::Append { join } => add.join = join,
                }
                add.mode = Append::Active;
            }
        }
        Ok(add)
    }
}

impl Addition {
    pub(in crate::units) fn publish(self, world: &mut World, g: GroupId) -> AddedMember {
        let mut step = super::super::step::UnitStep::for_tick(world, self.unit);
        if self.join {
            step.change_membership(Membership::Join(g));
        }
        step.append_member(g, &self.member, self.mode);
        if matches!(self.mode, Append::Selection { .. }) && matches!(self.after, AddedMember::Done) {
            SelectionRefresh::Added(self.unit).stamp(world, g);
        }
        self.after
    }
}

impl super::super::step::UnitStep<'_> {
    /// Retaining a unit only increments its arena holder count, so publish its
    /// membership and update the type counts under the same world borrow.
    pub(in crate::units) fn append_member(&mut self, group: GroupId, unit: &GroupUnit, mode: Append) {
        self.world.groups_mut().get_mut(group).expect("live group handle").units.extend(self.handle);
        self.retain();
        let gr = self.world.groups_mut().get_mut(group).expect("live group handle");
        gr.kind_flags |= unit.kind_flags;
        *gr.type_counts.entry(unit.unit_type).or_insert(0) += 1;
        gr.needs_sort |= matches!(mode, Append::Selection { sort: true });
        if matches!(mode, Append::Active) {
            update_group_speeds(self.world, group);
        }
    }
}

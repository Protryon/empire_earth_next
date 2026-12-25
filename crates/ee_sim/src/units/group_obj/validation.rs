//! Members that are gone: found and taken out.

use super::*;

/// Next action after inspecting the current membership. Never carry a
/// borrowed group or unit across one of these callbacks.
#[derive(Debug, PartialEq, Eq)]
pub(in crate::units) enum Validation {
    Remove { index: usize, unit: UnitHandle, refresh: Option<i32> },
    Move { selection: bool },
    ShowSelection,
    Finish,
}

impl Validation {
    fn removal(kind: GroupKind, slot: i32, (index, unit): (usize, UnitHandle)) -> Self {
        Self::Remove { index, unit, refresh: (kind == GroupKind::Saved && index == 0).then_some(slot) }
    }

    pub(in crate::units) fn after_members(group: &Group) -> Option<Self> {
        match group.kind {
            GroupKind::Saved => None,
            _ if !group.requests.is_empty() => Some(Self::Move { selection: group.kind == GroupKind::Selected }),
            GroupKind::Selected if !group.units.is_empty() => Some(Self::ShowSelection),
            GroupKind::Active if group.units.is_empty() => Some(Self::Finish),
            _ => None,
        }
    }
}

fn validation_in(world: &World, group: &Group, start: usize) -> Option<Validation> {
    match first_invalid_in(world, group, start) {
        Some(member) => Some(Validation::removal(group.kind, group.index, member)),
        None => Validation::after_members(group),
    }
}

/// Only read the facts needed to validate the member. Neither a unit reference nor
/// a borrowed group crosses a removal, path or UI callback.
fn first_invalid_in(world: &World, group: &Group, start: usize) -> Option<(usize, UnitHandle)> {
    group.units.iter().copied().enumerate().skip(start).find(|&(_, handle)| {
        let Some(unit) = world.units().get_by_handle(handle) else { return true };
        let mut facts =
            GroupUnit { valid: unit.rts.is_valid, hit_points: i64::from(unit.unit.hit_points), ..Default::default() };
        match group.kind {
            GroupKind::Saved => facts.player = crate::units::rec::player_key_in(world, unit.rts.player),
            GroupKind::Selected if !facts.valid => {
                facts.has_tile = unit.rts.tile.and_then(|pos| world.map()?.tile_at_pos(pos)).is_some();
                facts.category = unit.unit.unit_class.and_then(|id| world.class(id)).map(|c| c.fields.category);
                if unit.rts.object_kind.is_complex() {
                    facts.container = world.units().key_of_opt(unit.complex.container);
                }
            }
            _ => {}
        }
        !keep_member(group.kind, group.player, &facts)
    })
}

const FIXED_GROUPS: usize = 2 + crate::units::player_objects::EE_UNITS_PLAYER_HOT_KEY_GROUPS;

/// Freeze the selection, hot-key and running group order before validation.
/// Removals and path movement can change the members still to be inspected.
pub(in crate::units) struct GroupValidation {
    fixed: std::iter::Flatten<std::array::IntoIter<Option<GroupId>, FIXED_GROUPS>>,
    pub(super) running: std::vec::IntoIter<GroupId>,
    retry: Option<(GroupId, usize)>,
    pub(super) button: Option<i32>,
    moved: Option<GroupId>,
}

pub(in crate::units) enum GroupAction {
    Remove { group: GroupId, unit: UnitHandle },
    Move(GroupId),
    Finish { group: GroupId, goal: Option<GoalId> },
    Button(i32),
}

impl GroupAction {
    pub(in crate::units) fn deliver(self, host: &mut impl GroupHost, sim_world: &mut crate::World) {
        match self {
            Self::Remove { group, unit } => remove_unit(host, group, unit, sim_world),
            Self::Move(group) => move_along_found_paths(host, group, sim_world),
            Self::Finish { group, goal } => host.end_order(group, OrderEnd::Validated(goal), sim_world),
            Self::Button(index) => host.post_saved_group(index, sim_world),
        }
    }
}

impl GroupValidation {
    pub(in crate::units) fn begin(records: &impl GroupRecords, player: PlayerHandle) -> Self {
        let slots = records.player_group_slots(player);
        let mut fixed = [None; FIXED_GROUPS];
        fixed[..2].copy_from_slice(&[slots.active, slots.selected]);
        fixed[2..].copy_from_slice(&slots.hot_keys);
        Self {
            fixed: fixed.into_iter().flatten(),
            running: records.player_groups(player, GroupList::Running).to_vec().into_iter(),
            retry: None,
            button: None,
            moved: None,
        }
    }

    #[cfg(test)]
    pub(in crate::units) fn single(group: GroupId) -> Self {
        let fixed = [None; FIXED_GROUPS].into_iter().flatten();
        Self { fixed, running: vec![group].into_iter(), retry: None, button: None, moved: None }
    }

    pub(in crate::units) fn advance(&mut self, world: &mut World) -> Option<GroupAction> {
        if let Some(group) = self.moved.take() {
            if !members(world, group).is_empty() {
                super::super::group_host::refresh_outlines_in(world, group, None);
            }
        }
        loop {
            let (group, start) = if let Some(retry) = self.retry.take() {
                retry
            } else {
                if let Some(index) = self.button.take() {
                    return Some(GroupAction::Button(index));
                }
                (self.fixed.next().or_else(|| self.running.next())?, 0)
            };
            let gr = group_in(world, group);
            let Some(action) = validation_in(world, gr, start) else { continue };
            match action {
                Validation::Remove { index, unit, refresh } => {
                    self.retry = Some((group, index));
                    if let Some(button) = refresh {
                        self.button.get_or_insert(button);
                    }
                    return Some(GroupAction::Remove { group, unit });
                }
                Validation::Move { selection } => {
                    self.moved = selection.then_some(group);
                    return Some(GroupAction::Move(group));
                }
                Validation::ShowSelection => super::super::group_host::refresh_outlines_in(world, group, None),
                Validation::Finish => return Some(GroupAction::Finish { group, goal: gr.goal }),
            }
        }
    }
}

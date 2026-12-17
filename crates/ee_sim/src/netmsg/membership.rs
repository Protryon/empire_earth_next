//! Membership is applied inside the caller's fast-selection scope. Membership
//! notifications can modify the selection before the next unit or replay pass.
use super::{accepted, box_ids, t, Record, Simulation, View};
use crate::netmsg::records::EE_NETMSG_RECORD_BYTES;
use crate::World;

#[derive(Debug, PartialEq, Eq)]
#[must_use]
pub struct AcceptedSelection {
    slot: u8,
    edit: Edit,
    pub(super) executing_selection: bool,
}

#[derive(Debug, PartialEq, Eq)]
enum Edit {
    Replace(Vec<i32>),
    Add(Vec<i32>),
    Toggle(Vec<i32>),
    ToggleOne(u32),
    AddOne(u32),
    Remove(i32),
    Select(u32),
    Clear,
    Explicit(Vec<u32>),
    AddSaved(u8),
    ClearSaved(u8),
    CreateSaved(u8),
    Recall { index: u8, center_camera: bool },
    Patrol(u32),
}

/// Presentation information for a recalled group. Membership and formation
/// are applied by the same input whether or not anyone observes this request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SavedRecall {
    pub slot: u8,
    pub center_camera: bool,
}

impl AcceptedSelection {
    pub fn recall(&self) -> Option<SavedRecall> {
        let Edit::Recall { center_camera, .. } = self.edit else { return None };
        Some(SavedRecall { slot: self.slot, center_camera })
    }

    /// The communications replay flag is distinct from the local player's
    /// temporary selection scope. Only toggles run twice during replay.
    pub fn decode(
        slot: u8,
        kind: u8,
        fields: &mut [u8; EE_NETMSG_RECORD_BYTES],
        list: &[u8],
        executing_selection: bool,
    ) -> Option<Self> {
        let mut input = Self::from_record(slot, &Record::new(kind, fields), list)?;
        input.executing_selection = input.toggles() && executing_selection;
        Some(input)
    }

    pub(super) fn toggles(&self) -> bool {
        matches!(self.edit, Edit::Toggle(_) | Edit::ToggleOne(_))
    }

    pub(super) fn from_record(slot: u8, record: &Record<'_>, list: &[u8]) -> Option<Self> {
        let edit = match record.message_type {
            t::SELECT_UNITS => Edit::Replace(box_ids(list)),
            t::ADD_UNITS_TO_SELECTED_GROUP => Edit::Add(box_ids(list)),
            t::ADD_AND_REMOVE_UNITS_FROM_SELECTED_GROUP => Edit::Toggle(box_ids(list)),
            t::ADD_UNIT_TO_SELECTED_GROUP => Edit::ToggleOne(record.u32(1)),
            t::ALWAYS_ADD_UNIT_TO_SELECTED_GROUP => Edit::AddOne(record.u32(1)),
            t::REMOVE_UNIT_FROM_SELECTED_GROUP => Edit::Remove(record.i32(1)),
            t::SELECT_UNIT => Edit::Select(record.u32(1)),
            t::UNSELECT_ALL_UNITS => Edit::Clear,
            t::SELECT_THESE_UNITS => {
                Edit::Explicit(list.as_chunks::<4>().0.iter().map(|c| u32::from_le_bytes(*c)).collect())
            }
            t::SAVED_GROUP_ADD_SELECTION => Edit::AddSaved(record.u8(1)),
            t::SAVED_GROUP_CLEAR => Edit::ClearSaved(record.u8(1)),
            t::SAVED_GROUP_SELECT => Edit::Recall { index: record.u8(1), center_camera: record.bool(2) },
            t::SAVED_GROUP_CREATE => Edit::CreateSaved(record.u8(1)),
            t::SELECT_PATROL_GROUP => Edit::Patrol(record.u32(1)),
            _ => return None,
        };
        Some(Self { slot, edit, executing_selection: false })
    }

    fn prepare(&self, world: &World) -> Option<Selection> {
        let p = accepted::sender(world, self.slot)?;
        let active = p.objects.mActiveGroup.raw() as u64;
        let mut selection = Selection { player: p.as_handle(), active, ..Default::default() };
        match self.edit {
            Edit::ToggleOne(id) | Edit::AddOne(id) => selection.unit = accepted::linked_unit(world, id)?,
            Edit::CreateSaved(_) if View(world).group_count(active) == 0 => return None,
            Edit::CreateSaved(index) | Edit::ClearSaved(index) | Edit::AddSaved(index) | Edit::Recall { index, .. } => {
                selection.saved = p.objects.mGroups.get(index as usize)?.raw() as u64;
                if matches!(self.edit, Edit::Recall { .. }) {
                    world.groups().get_raw(selection.saved)?;
                    world.groups().get_raw(active)?;
                }
                if matches!(self.edit, Edit::ClearSaved(_)) && View(world).group_count(selection.saved) == 0 {
                    return None;
                }
            }
            Edit::Patrol(id) => {
                use crate::units::kinds::{object_kinds_of, EE_OBJECT_KIND_COMPLEX_UNIT};
                let unit = world.units().get_by_handle(accepted::linked_unit(world, id)?)?;
                if object_kinds_of(unit.rts.mObjectKind.mValue) & EE_OBJECT_KIND_COMPLEX_UNIT == 0 {
                    return None;
                }
                // A patrol group may change when a point is selected.
                selection.points =
                    world.patrol_groups().get_raw(unit.complex.mPatrolGroup?.to_raw())?.points().to_vec();
            }
            _ => {}
        }
        if self.toggles() {
            use crate::netmsg::decisions::{capture_decision, DecisionKind};
            selection.passes = crate::netmsg::execute::selection_passes(self.executing_selection);
            capture_decision(
                &world.shared.recording,
                DecisionKind::SelectionPasses,
                &[i64::from(self.executing_selection), i64::from(selection.passes)],
            );
        }
        Some(selection)
    }

    #[cfg(not(test))]
    pub fn apply(self, owner: &dyn crate::world::game_hooks::GameWorld) {
        use crate::units::{
            group_host::GameGroups,
            group_obj::{self, G},
            player_body, selection,
        };
        let Some(Selection { player, active, saved, points, unit, passes }) = owner.inspect(|w| self.prepare(w)) else {
            return;
        };
        let mut groups = GameGroups::for_owner(owner);
        match self.edit {
            Edit::Replace(ids) => selection::select_units(&mut groups, player, &ids),
            Edit::Add(ids) => selection::add_units(&mut groups, player, &ids, false),
            Edit::Toggle(ids) => {
                for _ in 0..passes {
                    selection::add_units(&mut groups, player, &ids, true)
                }
            }
            Edit::ToggleOne(id) => {
                for _ in 0..passes {
                    let holds = owner.inspect(|world| {
                        let group = world.player_by_handle(player)?.objects.mActiveGroup.raw() as u64;
                        Some(View(world).group_contains(group, View(world).complex(unit)))
                    });
                    match holds {
                        Some(true) => selection::remove_unit_from_selected(&mut groups, player, i64::from(id as i32)),
                        Some(false) => selection::add_unit_to_selected(&mut groups, player, i64::from(id), true),
                        None => break,
                    }
                }
            }
            Edit::AddOne(id) => selection::add_unit_to_selected(&mut groups, player, i64::from(id), true),
            Edit::Remove(id) => selection::remove_unit_from_selected(&mut groups, player, i64::from(id)),
            Edit::Select(id) => selection::select_unit(&mut groups, player, i64::from(id), true, true),
            Edit::Clear => player_body::unselect_all_units(&mut groups, player),
            edit @ (Edit::Explicit(_) | Edit::AddSaved(_)) => {
                let mut members = if let Edit::Explicit(ids) = edit {
                    group_obj::clear(&mut groups, active as G);
                    Members::Explicit(ids.into_iter())
                } else {
                    Members::Saved { saved, index: 0 }
                };
                while let Some(member) = owner.inspect(|world| members.next_in(world, active)) {
                    group_obj::add(&mut groups, active as G, member);
                }
            }
            Edit::ClearSaved(index) => player_body::clear_saved_group(&mut groups, player, i32::from(index)),
            Edit::Recall { .. } => group_obj::select_saved_group(&mut groups, active as G, saved as G, true),
            Edit::CreateSaved(_) => group_obj::assign(&mut groups, saved as G, active as G),
            Edit::Patrol(_) => {
                for point in points {
                    if !selection::try_select_unit(&mut groups, player, point, true) {
                        break;
                    }
                }
            }
        }
    }
}

/// Scan past invalid IDs and duplicates in one borrow. Adding a unit can
/// change the saved group, so only retain a cursor across notifications.
#[cfg(not(test))]
enum Members {
    Explicit(std::vec::IntoIter<u32>),
    Saved { saved: u64, index: usize },
}

#[cfg(not(test))]
impl Members {
    fn next_in(&mut self, world: &World, active: u64) -> Option<u64> {
        match self {
            Self::Explicit(ids) => ids.find_map(|id| {
                let unit = accepted::linked_unit(world, id)?;
                Some(View(world).complex(unit))
            }),
            Self::Saved { saved, index } => {
                let members = &world.groups().get_raw(*saved)?.units;
                while let Some(&member) = members.get(*index) {
                    *index += 1;
                    if member != 0 && !View(world).group_contains(active, member) {
                        return Some(member);
                    }
                }
                None
            }
        }
    }
}

#[derive(Default, Debug, PartialEq, Eq)]
struct Selection {
    player: u64,
    active: u64,
    saved: u64,
    points: Vec<u64>,
    unit: u64,
    passes: u32,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::{PlayerId, SavedUnitId};
    use crate::netmsg::records::record_member;
    use crate::world::{Player, Unit};

    #[test]
    fn replay_passes_are_captured_only_after_the_toggle_target_exists() {
        let mut w = World::new();
        let slot = PlayerId::new(1).unwrap();
        let mut p = Box::new(Player::new());
        p.rts.mSlot = 4;
        let player = p.as_handle();
        w.set_player(slot, p);
        let id = SavedUnitId::from_parts(slot, 9).raw();
        let kind = t::ADD_UNIT_TO_SELECTED_GROUP;
        let mut record = [0; EE_NETMSG_RECORD_BYTES];
        let offset = record_member(kind, 1).offset as usize;
        record[offset..offset + 4].copy_from_slice(&id.to_le_bytes());
        let input = AcceptedSelection::decode(4, kind, &mut record, &[], true).unwrap();
        let recording = w.shared.recording.clone();
        let bytes = crate::app::capture::tests::recorded_on("toggle", recording, |_| {
            assert!(input.prepare(&w).is_none());
            let mut unit = Box::new(Unit::new(true));
            unit.rts.mUnitID = id;
            let (_, unit) = w.units_mut().insert(unit, false);
            let bucket = &mut w.player_mut(slot).unwrap().buckets[id as usize & 0x7f];
            bucket.first = unit as usize;
            bucket.count = 1;
            assert_eq!(input.prepare(&w), Some(Selection { player, unit, passes: 2, ..Default::default() }));
        });
        let payload =
            crate::netmsg::decisions::payload(crate::netmsg::decisions::DecisionKind::SelectionPasses, &[1, 2]);
        assert_eq!(bytes, crate::app::capture::record_bytes(u32::from_le_bytes(*b"NMDC"), &payload));
    }

    #[test]
    fn explicit_membership_owns_complete_ids_in_wire_order() {
        let mut list = vec![255, 255, 255, 254, 5, 0, 0, 0, 5, 0, 0, 0, 255];
        let input =
            AcceptedSelection::decode(1, t::SELECT_THESE_UNITS, &mut [0; EE_NETMSG_RECORD_BYTES], &list, true).unwrap();
        list.clear();
        assert_eq!(input.edit, Edit::Explicit(vec![0xfeff_ffff, 5, 5]));
        assert!(!input.executing_selection);
    }
}

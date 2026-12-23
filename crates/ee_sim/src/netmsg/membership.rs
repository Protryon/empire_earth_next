//! Membership is applied inside the caller's fast-selection scope. Membership
//! notifications can modify the selection before the next unit or replay pass.
use super::{accepted, box_ids, t, Record, Simulation, View};
use crate::ids::PlayerHandle;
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
        let active = p.objects.mActiveGroup;
        let mut selection = Selection { player: Some(p.handle()), active, ..Default::default() };
        match self.edit {
            Edit::ToggleOne(id) | Edit::AddOne(id) => selection.unit = accepted::linked_unit(world, id)?,
            Edit::CreateSaved(_) if View(world).group_count(active?.to_raw()) == 0 => return None,
            Edit::CreateSaved(index) | Edit::ClearSaved(index) | Edit::AddSaved(index) | Edit::Recall { index, .. } => {
                let saved = p.objects.mGroups.get(index as usize).copied().flatten()?;
                selection.saved = Some(saved);
                if matches!(self.edit, Edit::Recall { .. }) {
                    world.groups().get(saved)?;
                    world.groups().get(active?)?;
                }
                if matches!(self.edit, Edit::ClearSaved(_)) && View(world).group_count(saved.to_raw()) == 0 {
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
                selection.points = world
                    .patrol_groups()
                    .get(unit.complex.mPatrolGroup?)?
                    .points()
                    .iter()
                    .map(|p| p.raw_u64())
                    .collect();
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
    pub fn apply(self, owner: &dyn crate::world::game_hooks::GameWorld, sim_world: &mut crate::World) {
        self.into_pass().apply(owner, sim_world);
    }

    #[cfg(not(test))]
    pub(super) fn into_pass(self) -> super::UnitPass {
        super::UnitPass::Selection(SelectionPass::new(self))
    }
}

pub(super) struct SelectionPass {
    input: AcceptedSelection,
    current: Option<Selection>,
}

pub(super) struct SelectionStep {
    input: AcceptedSelection,
    selection: Selection,
    action: Action,
}

impl SelectionPass {
    pub(super) fn new(input: AcceptedSelection) -> Self {
        Self { input, current: None }
    }

    pub(super) fn advance(self, world: &mut World) -> Option<SelectionStep> {
        let Self { input, current } = self;
        let mut selection = match current {
            Some(current) => current,
            None => input.prepare(world)?,
        };
        loop {
            let action = selection.advance(world, &input.edit)?;
            // Plain insertions have no observer. Resolve the next member
            // immediately unless committing the edit can publish outputs.
            if matches!(action, Action::Publish(crate::units::group_obj::AddedMember::Done)) && !world.has_outputs() {
                continue;
            }
            return Some(SelectionStep { input, selection, action });
        }
    }
}

#[cfg(not(test))]
impl SelectionStep {
    pub(super) fn deliver(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        sim_world: &mut crate::World,
    ) -> Option<SelectionPass> {
        use crate::units::{group_host::GameGroups, group_obj, player_body, selection};
        let Self { input, selection, action } = self;
        let mut groups = GameGroups::for_owner(owner);
        let Selection { player, active, saved, passes, .. } = selection;
        match action {
            Action::Clear => group_obj::clear(&mut groups, active?, sim_world),
            Action::Publish(after) => after.finish(&mut groups, active?, sim_world),
            Action::Toggle { id, remove } => {
                if remove {
                    selection::remove_unit_from_selected(&mut groups, player?, i64::from(id as i32), sim_world);
                } else {
                    selection::add_unit_to_selected(&mut groups, player?, i64::from(id), true, sim_world);
                }
                if selection.index == passes as usize {
                    return None;
                }
            }
            Action::Once => {
                match input.edit {
                    Edit::Replace(ids) => selection::select_units(&mut groups, player?, &ids, sim_world),
                    Edit::Add(ids) => selection::add_units(&mut groups, player?, &ids, false, sim_world),
                    Edit::Toggle(ids) => {
                        for _ in 0..passes {
                            selection::add_units(&mut groups, player?, &ids, true, sim_world)
                        }
                    }
                    Edit::AddOne(id) => {
                        selection::add_unit_to_selected(&mut groups, player?, i64::from(id), true, sim_world)
                    }
                    Edit::Remove(id) => {
                        selection::remove_unit_from_selected(&mut groups, player?, i64::from(id), sim_world)
                    }
                    Edit::Select(id) => {
                        selection::select_unit(&mut groups, player?, i64::from(id), true, true, sim_world)
                    }
                    Edit::Clear => player_body::unselect_all_units(&mut groups, player?, sim_world),
                    Edit::ClearSaved(index) => {
                        player_body::clear_saved_group(&mut groups, player?, i32::from(index), sim_world)
                    }
                    Edit::Recall { .. } => group_obj::select_saved_group(&mut groups, active?, saved?, true, sim_world),
                    Edit::CreateSaved(_) => group_obj::assign(&mut groups, saved?, active?, sim_world),
                    Edit::Patrol(_) => {
                        for point in selection.points {
                            if !selection::try_select_unit(
                                &mut groups,
                                player?,
                                crate::ids::UnitHandle::from_u64(point)?,
                                true,
                                sim_world,
                            ) {
                                break;
                            }
                        }
                    }
                    Edit::ToggleOne(_) | Edit::Explicit(_) | Edit::AddSaved(_) => {
                        unreachable!("resumable selection")
                    }
                }
                return None;
            }
        }
        Some(SelectionPass { input, current: Some(selection) })
    }
}

enum Action {
    Once,
    Clear,
    Publish(crate::units::group_obj::AddedMember),
    Toggle { id: u32, remove: bool },
}

impl Selection {
    /// The first toggle and saved-group member are resolved with the sender.
    /// Read subsequent slots only after the previous notification. Explicit
    /// lists must clear the group before looking up even the first wire ID.
    fn advance(&mut self, world: &mut World, edit: &Edit) -> Option<Action> {
        use crate::units::group_obj::MemberSource;
        let member = match edit {
            Edit::ToggleOne(id) => {
                let group =
                    world.player_by_handle(self.player)?.objects.mActiveGroup.map_or(0, crate::ids::GroupId::to_raw);
                let remove = View(world).group_contains(group, View(world).complex(self.unit));
                self.index += 1;
                return Some(Action::Toggle { id: *id, remove });
            }
            Edit::Explicit(ids) => {
                if self.index == 0 {
                    self.index = 1;
                    return Some(Action::Clear);
                }
                loop {
                    let id = *ids.get(self.index - 1)?;
                    self.index += 1;
                    // A unit without a complex unit adds nothing; the rest of the list still counts.
                    let unit = accepted::linked_unit(world, id).map(|unit| View(world).complex(unit));
                    if let Some(member) = unit.and_then(crate::ids::UnitHandle::from_u64) {
                        break member;
                    }
                }
            }
            Edit::AddSaved(_) => {
                let members = &world.groups().get(self.saved?)?.units;
                loop {
                    let member = *members.get(self.index)?;
                    self.index += 1;
                    if !View(world).group_contains(self.active?.to_raw(), member.raw_u64()) {
                        break member;
                    }
                }
            }
            _ => return Some(Action::Once),
        };
        Some(Action::Publish(MemberSource::Unit(member).publish_in(world, self.active?)))
    }
}

#[derive(Default, Debug, PartialEq, Eq)]
struct Selection {
    index: usize,
    player: Option<PlayerHandle>,
    active: Option<crate::ids::GroupId>,
    saved: Option<crate::ids::GroupId>,
    points: Vec<u64>,
    unit: u64,
    passes: u32,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::UnitHandle;
    use crate::ids::{PlayerId, SavedUnitId};
    use crate::netmsg::records::record_member;
    use crate::world::{Player, Unit};

    #[test]
    fn replay_passes_are_captured_only_after_the_toggle_target_exists() {
        let mut w = World::new();
        let slot = PlayerId::new(1).unwrap();
        let mut p = Box::new(Player::new());
        p.rts.mSlot = 4;
        let player = w.name_player(&mut p);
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
            assert_eq!(
                input.prepare(&w),
                Some(Selection { player: Some(player), unit, passes: 2, ..Default::default() })
            );
        });
        let payload =
            crate::netmsg::decisions::payload(crate::netmsg::decisions::DecisionKind::SelectionPasses, &[1, 2]);
        assert_eq!(bytes, crate::app::capture::record_bytes(u32::from_le_bytes(*b"NMDC"), &payload));
    }

    #[test]
    fn an_explicit_list_goes_on_after_a_unit_without_a_complex_unit() {
        use crate::units::group_obj::AddedMember;
        let mut world = World::new();
        let owner = PlayerId::new(1).unwrap();
        world.set_player(owner, Box::new(Player::new()));
        let ids = [9, 10].map(|number| SavedUnitId::from_parts(owner, number).raw());
        let [_, whole] = [(ids[0], false), (ids[1], true)].map(|(number, complex)| {
            let mut unit = Box::new(Unit::new(true));
            unit.rts.mUnitID = number;
            unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
            unit.unit.mHitPoints = 10;
            let (id, handle) = world.units_mut().insert(unit, false);
            world.units_mut().get_mut(id).unwrap().unit.mComplexUnit = complex.then_some(id);
            let bucket = &mut world.player_mut(owner).unwrap().buckets[number as usize & 0x7f];
            bucket.first = handle as usize;
            bucket.count = 1;
            id
        });
        let member = world.units().key_of(whole).unwrap();
        let active = world.groups_mut().alloc(crate::world::Group::default());
        let mut selection = Selection { active: Some(active), index: 1, ..Default::default() };
        let edit = Edit::Explicit(ids.to_vec());
        assert!(matches!(selection.advance(&mut world, &edit), Some(Action::Publish(AddedMember::Saved(..)))));
        assert_eq!(world.groups().get(active).unwrap().units, [member]);
    }

    #[test]
    fn saved_members_resume_after_publication_and_skip_new_duplicates() {
        use crate::units::group_obj::AddedMember;
        use crate::world::Group;
        let mut world = World::new();
        let mut add = || {
            let mut unit = Box::new(Unit::new(true));
            unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
            unit.unit.mHitPoints = 10;
            let id = world.units_mut().insert(unit, false).0;
            world.units().key_of(id).unwrap()
        };
        let first = add();
        let old = add();
        let replacement = add();
        let active = world.groups_mut().alloc(Group::default());
        let saved = world.groups_mut().alloc(Group { units: vec![first, old], ..Default::default() });
        let mut selection = Selection { active: Some(active), saved: Some(saved), ..Default::default() };
        let edit = Edit::AddSaved(0);
        assert!(matches!(selection.advance(&mut world, &edit), Some(Action::Publish(AddedMember::Saved(..)))));
        assert_eq!(world.groups().get(active).unwrap().units, [first]);
        // The notification replaced the next member and appended a new one.
        world.groups_mut().get_mut(saved).unwrap().units = vec![first, first, replacement];
        let input = AcceptedSelection { slot: 0, edit, executing_selection: false };
        let resumed = SelectionPass { input, current: Some(selection) };
        // The final insertion has no observer and needs no further callback.
        assert!(resumed.advance(&mut world).is_none());
        assert_eq!(world.groups().get(active).unwrap().units, [first, replacement]);
    }

    #[test]
    fn toggle_rechecks_the_current_group_after_each_pass() {
        let mut world = World::new();
        let player = PlayerId::new(1).unwrap();
        world.set_player(player, Box::new(Player::new()));
        let (id, unit) = world.units_mut().insert(Box::new(Unit::new(true)), false);
        world.units_mut().get_mut(id).unwrap().unit.mComplexUnit = Some(id);
        let mut pass = Selection { player: world.player_key(player), unit, passes: 2, ..Default::default() };
        let toggle = Edit::ToggleOne(23);
        assert!(matches!(pass.advance(&mut world, &toggle), Some(Action::Toggle { id: 23, remove: false })));
        let group = world
            .groups_mut()
            .alloc(crate::world::Group { units: vec![UnitHandle::from_u64(unit).unwrap()], ..Default::default() });
        world.player_mut(player).unwrap().objects.mActiveGroup = Some(group);
        assert!(matches!(pass.advance(&mut world, &toggle), Some(Action::Toggle { id: 23, remove: true })));
        assert_eq!(pass.index, 2);
        assert!(matches!(pass.advance(&mut world, &Edit::Clear), Some(Action::Once)));
    }

    #[test]
    fn explicit_membership_clears_before_resolving_the_first_wire_id() {
        let mut world = World::new();
        let mut player = Box::new(Player::new());
        player.rts.mSlot = 4;
        world.set_player(PlayerId::new(1).unwrap(), player);
        let input = AcceptedSelection { slot: 4, edit: Edit::Explicit(vec![0]), executing_selection: false };
        let step = SelectionPass::new(input).advance(&mut world).unwrap();
        assert!(matches!(step.action, Action::Clear));
        assert_eq!(step.selection.index, 1);
        let next = SelectionPass { input: step.input, current: Some(step.selection) };
        assert!(next.advance(&mut world).is_none());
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

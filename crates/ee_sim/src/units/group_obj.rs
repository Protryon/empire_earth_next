//! Simulation groups are owned by the issuing world's generational arena.
//! Orders carry IDs across callbacks and reacquire records before each edit.
//! Selection, hot-key and active groups share the same storage.

// `c_long` and `c_ulong` are 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use crate::astar::kinds::MachineType;
use crate::astar::request;
use crate::formations::units::{self as formations, FormationSource};
use crate::formations::FormationKind;
use crate::unit_ids::EEUnitActionID;
use crate::unit_ids::EEUnitGoalKind;
use crate::unit_ids::{Domains, EEUnitCategory, UnitKinds};
use crate::units::ag_fields::EeUnitsActiveGroupFields;
use ee_data::known;

use crate::units::msvc_sort;
use crate::units::player::PlayerMutation;
use crate::units::save_prim::SaveIo;
use crate::world::group::{Group, GroupKind, HotKeyLink};
use crate::world::state::World;
use crate::world::ui_posts::UiPost;
use ee_data::unit_roles::{Role, Roles};
use std::collections::BTreeMap;

use crate::ids::{
    ClassId, FormationHandle, GoalId, GroupId, PathRequestId, PlayerHandle, PlayerKey, UnitClassHandle, UnitHandle,
    UnitHandleKey,
};

/// A group path request (`EEGroupPathRequest`): the path manager's request (referenced), the ids of the units that
/// follow it, the units' flags (zero but for a loaded request) and a word (0 but for a loaded request).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PathRequest {
    pub path: Option<PathRequestId>,
    pub unit_ids: Vec<i32>,
    pub flags_player: i32,
    pub flags: [u8; 17],
    pub l30: i32,
}

/// A cluster `MakeClusters` splits units into (`EEGroupCluster`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cluster {
    pub units: Vec<UnitHandle>,
    pub flags: [u8; 17],
    /// `mBounds` (`U2DRectangle<long>`): bottom, left, right, top
    pub bottom: i64,
    pub left: i64,
    pub right: i64,
    pub top: i64,
    pub continent: u16,
    /// 1: units near each other; 2: flyers by continent; 3: land buildings by continent
    pub kind: i32,
}

fn live_group(world: &mut World, group: GroupId) -> &mut Group {
    world.groups_mut().get_mut(group).expect("live group")
}

fn group_in(world: &World, g: GroupId) -> &Group {
    world.groups().get(g).expect("live group")
}

/// Returns the owning player handle of group `g` in `w` (`None` for a missing group).
pub fn player_of_in(w: &World, g: GroupId) -> Option<PlayerHandle> {
    w.groups().get(g).and_then(|gr| gr.player)
}

/// The formation of group `g`. A missing group has none.
pub fn formation_of_in(w: &World, g: GroupId) -> Option<FormationHandle> {
    w.groups().get(g)?.formation
}

pub(super) fn marker_formation(world: &World, group: GroupId) -> FormationKind {
    let gr = world.groups().get(group).expect("live group handle");
    formations::formation_fields_in(world, gr.formation).kind
}

struct SelectedFormation;

impl super::player::PlayerQuery for SelectedFormation {
    type Output = Option<FormationKind>;

    fn read(self, world: &World, player: Option<crate::ids::PlayerHandle>) -> Option<FormationKind> {
        let group = world.player_by_handle(player).expect("current player").objects.selected_group;
        let selected = world.groups().get(group).expect("live group handle");
        selected.formation.map(|formation| formations::formation_fields_in(world, formation).kind)
    }
}

/// The local menu displays the player's selection, not the network selection.
pub fn selected_formation(world: &World) -> Option<FormationKind> {
    use super::player::PlayerQuery;
    SelectedFormation.query_in(world, super::player_units::Roster::Current)
}

/// Returns `kind_flags` of group `g` (`None` for a missing group).
pub fn kind_flags_of(world: &World, g: GroupId) -> UnitKinds {
    world.groups().get(g).map_or(UnitKinds::NONE, |gr| gr.kind_flags)
}

/// Returns the active group's owned goal handle (`None` for a missing group).
pub fn goal_of(world: &World, g: GroupId) -> Option<GoalId> {
    world.groups().get(g).and_then(|gr| gr.goal)
}

#[cfg(test)]
pub(crate) fn set_goal_raw(h: &impl GroupHost, g: GroupId, goal: Option<GoalId>, sim_world: &mut crate::World) {
    apply_group_mutation(h, GroupOrder { group: g, goal: Some(goal), ..GroupOrder::new(g) }, sim_world);
}

/// The saved group a selection remembers (none for a missing group).
pub fn saved_group_of(world: &World, g: GroupId) -> HotKeyLink {
    world.groups().get(g).map_or(HotKeyLink::None, |gr| gr.saved_group)
}

/// Sets the saved group a selection remembers via `h`.
pub fn set_saved_group_in<H: GroupHost>(h: &H, g: GroupId, saved: HotKeyLink, sim_world: &mut crate::World) {
    apply_group_mutation(h, SelectionChange { group: g, saved: Some(saved), stamp: false }, sim_world);
}

/// Returns a selection's last change timestamp (`None` for a missing group).
pub fn change_time_of(world: &World, g: GroupId) -> i32 {
    world.groups().get(g).map_or(0, |gr| gr.change_time)
}

/// Returns whether a selection needs sorting (`mNeedsSort`).
pub fn needs_sort_of(world: &World, g: GroupId) -> bool {
    world.groups().get(g).is_some_and(|gr| gr.needs_sort)
}

/// Returns a copy of an active group's plain fields (`EeUnitsActiveGroupFields`).
pub fn active_group_fields(world: &World, g: GroupId) -> EeUnitsActiveGroupFields {
    world.groups().get(g).map(|gr| gr.fields).unwrap_or_default()
}

/// Install the portions of an order furnished by the caller. In particular,
/// a goal without an explicit action keeps the previous action.
pub(crate) struct GroupOrder {
    pub group: GroupId,
    pub action: Option<EEUnitActionID>,
    pub queued: Option<bool>,
    pub together: Option<bool>,
    pub special_attack: bool,
    pub reset_offsets: bool,
    /// `Some(None)` takes the group's goal away; `None` leaves it.
    pub goal: Option<Option<GoalId>>,
}

impl GroupOrder {
    pub(super) fn new(group: GroupId) -> Self {
        Self {
            group,
            action: None,
            queued: None,
            together: None,
            special_attack: false,
            reset_offsets: false,
            goal: None,
        }
    }
}

impl PlayerMutation for GroupOrder {
    type Output = Option<PlayerHandle>;
    fn apply_in(self, world: &mut World) -> Self::Output {
        let gr = world.groups_mut().get_mut(self.group)?;
        if let Some(goal) = self.goal {
            gr.goal = goal;
        }
        if let Some(queued) = self.queued {
            gr.fields.is_queued = queued;
        }
        if let Some(together) = self.together {
            gr.fields.moves_together = together;
        }
        if let Some(action) = self.action {
            gr.fields.action = action;
        }
        gr.fields.is_special_attack |= self.special_attack;
        if self.reset_offsets {
            gr.u48.clear();
            gr.u58.clear();
        }
        gr.player
    }
}

/// What the bodies read of a unit (an `EEComplexUnit`, its class and its stats; zeros for 0).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GroupUnit {
    pub id: u32,
    pub hit_points: i64,
    pub valid: bool,
    pub has_tile: bool,
    /// `tile_node != NULL` (on the map's tile lists)
    pub has_tile_node: bool,
    pub resource_amount: i64,
    /// The tile, `None` off the map.
    pub tile: Option<(i64, i64)>,
    pub location: [f32; 3],
    pub disabled: bool,
    pub built: bool,
    pub container: Option<UnitHandle>,
    pub player: Option<PlayerHandle>,
    pub complex: Option<UnitHandle>,
    pub active_group: Option<GroupId>,
    pub class: Option<UnitClassHandle>,
    pub unit_type: ClassId,
    pub kind_flags: UnitKinds,
    pub category: Option<EEUnitCategory>,
    pub land_building: bool,
    pub domains: Domains,
    pub melee: bool,
    pub set_roles: Option<Roles>,
    pub stats: Option<crate::ids::StatsHandle>,
    pub max_hit_points: i64,
    pub range: f32,
    pub scale: f32,
    pub attack: f32,
    pub max_velocity: f32,
    pub ae_templates: [i64; 4],
    pub ae_scale: f32,
}

impl GroupUnit {
    /// The tile for what measures from it, far from everything off the map.
    pub(super) fn tile_or_far(&self) -> (i64, i64) {
        let far = i64::from(crate::world::unit_fields::EeUnitsRtsUnitFields::OFF_MAP);
        self.tile.unwrap_or((far, far))
    }
}

/// A formation in the save of an active group.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SavedFormation {
    /// `None` for a number of the save that names no formation.
    pub kind: Option<FormationKind>,
    pub orientation: [f32; 16],
    pub center: [f32; 3],
    pub heading: f32,
    pub b5c: bool,
}

/// Fixed slots read together before callbacks begin. The running, pending and
/// finished lists have independent lifetimes and are read at their point of use.
#[derive(Default)]
pub struct PlayerGroupSlots {
    pub active: Option<GroupId>,
    pub selected: Option<GroupId>,
    pub hot_keys: [Option<GroupId>; crate::units::player_objects::EE_UNITS_PLAYER_HOT_KEY_GROUPS],
}

/// The local and network selections, without copying every hot-key slot.
#[derive(Default, Clone, Copy)]
pub struct SelectionPair {
    pub active: Option<GroupId>,
    pub selected: Option<GroupId>,
}

/// Resolve the slot at the start of its edit, after any preceding
/// group releases or selection notifications have run.
#[derive(Clone, Copy)]
pub enum GroupSource {
    Known(GroupId),
    Active(PlayerHandle),
    Saved { player: PlayerHandle, index: i64 },
}

impl GroupSource {
    pub(super) fn resolve(self, records: &impl GroupRecords) -> Option<GroupId> {
        match self {
            Self::Known(group) => Some(group),
            Self::Active(player) => records.selection_pair(player).active,
            Self::Saved { player, index } => records.saved_group_at(player, index),
        }
    }
}

impl PlayerGroupSlots {
    fn in_order(self) -> impl Iterator<Item = Option<GroupId>> {
        [self.active, self.selected].into_iter().chain(self.hot_keys)
    }

    /// The saved game stores the last matching slot, or -1 when none matched.
    fn saved_index(&self, link: HotKeyLink) -> u32 {
        let HotKeyLink::Group(group) = link else { return u32::MAX };
        self.hot_keys.iter().rposition(|&g| g == Some(group)).map_or(u32::MAX, |i| i as u32)
    }
}

/// Projection of one fixed member list at successive path centres.
pub trait PathLayout {
    fn positions(&self, center: [f32; 3]) -> Vec<[f32; 3]>;
    fn radius(&self, index: usize) -> f32;
}

/// Only immutable data can be inspected together. Release all records before
/// changing membership, dispatching commands or refreshing an upgrade.
pub trait GroupRecords {
    fn player_id(&self, player: impl PlayerKey) -> u32;
    /// Compute accepted positions while the source units still belong to this selection.
    fn fill_members(&self, player: impl PlayerKey, ids: &[u32], slot: i64) -> crate::units::ffi::SelectedMembers;
    type Layout<'a>: PathLayout;
    fn path_layout<'a>(&self, formation: FormationHandle, units: &'a [UnitHandle]) -> Self::Layout<'a>;
    /// Resolve a player-local world ID, preserving the high player byte.
    fn member_by_id(&self, id: u32) -> Option<UnitHandle>;
    /// Look up the exact player's bucket, including when staged during loading.
    fn player_unit(&self, player: impl PlayerKey, id: u32) -> Option<UnitHandle>;
    fn is_complex(&self, unit: impl UnitHandleKey) -> bool;
    fn complex_by_id(&self, id: u32) -> Option<UnitHandle> {
        let unit = self.member_by_id(id)?;
        self.is_complex(unit).then_some(unit)
    }
    fn path_member(&self, id: u32) -> Option<UnitHandle> {
        let unit = self.complex_by_id(id)?;
        let facts = self.snapshot(unit);
        (facts.hit_points > 0 && !facts.disabled && facts.has_tile).then_some(unit)
    }
    fn snapshot(&self, unit: impl UnitHandleKey) -> GroupUnit;
    fn keeps(&self, test: u32, unit: impl UnitHandleKey) -> bool;
    /// Published player handles in save order, including zero for an empty slot.
    fn world_players(&self) -> Vec<Option<PlayerHandle>>;
    fn player_groups(&self, player: impl PlayerKey, list: GroupList) -> &[GroupId];
    fn player_group_slots(&self, player: impl PlayerKey) -> PlayerGroupSlots;
    /// `mUnitClass->GetTerrainFlags(unit, flags)`
    fn terrain_flags(&self, unit: impl UnitHandleKey) -> [u8; 17];
    /// `gContinentManager.GetContinentID(unit)`
    fn continent_of(&self, unit: impl UnitHandleKey) -> u16;
    /// `gContinentManager.GetContinent(tile, kAIPathNonSpace)`
    fn continent_at(&self, x: i64, y: i64) -> u16;
    /// `gContinentManager.GetPathSubSectorAt(x, y)->GetLocation()`
    fn subsector_at(&self, x: i64, y: i64) -> (i64, i64);
    /// `gContinentManager.GetPathAreaIDAt(x, y)`
    fn path_area_at(&self, x: i64, y: i64) -> u16;
    /// as `path_area_at` when the tile is on the map (`< gMapWidth`, `< gMapHeight` unsigned), else None
    fn slot_area_at(&self, x: i64, y: i64) -> Option<u16>;
    /// the player's units from `first_unit` by `next` (`EEUnit*`)
    fn player_units(&self, player: impl PlayerKey) -> Vec<UnitHandle>;
    fn selection_pair(&self, player: impl PlayerKey) -> SelectionPair;
    fn viewed_unit(&self, player: impl PlayerKey) -> Option<UnitHandle>;
    fn saved_group_at(&self, player: impl PlayerKey, index: i64) -> Option<GroupId>;
    fn current_selection(&self) -> Option<(PlayerHandle, Option<GroupId>)>;
    fn area_effect_radius(&self, template: i64) -> f32;
}

/// The previous reference is released first, outside the membership edit,
/// since releasing it can run callbacks and destroy the old group.
#[derive(Clone, Copy)]
pub enum Membership {
    Join(GroupId),
    Remove(GroupId),
    Clear,
}

impl Membership {
    pub(super) fn link(self) -> Option<GroupId> {
        match self {
            Self::Join(group) => Some(group),
            Self::Remove(_) | Self::Clear => None,
        }
    }
    /// Finish all group bookkeeping before a path cancellation can reenter.
    pub(super) fn apply(self, world: &mut World, id: u32) -> Option<PathRequestId> {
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

impl super::step::UnitStep<'_> {
    pub(super) fn change_membership(&mut self, change: Membership) -> Option<PathRequestId> {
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
    pub(super) fn begin(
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

    pub(super) fn finish_copy(&self, world: &mut World, group: GroupId) -> AddedMember {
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

    fn needs_finish(&self) -> bool {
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

pub(super) struct Addition {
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
            super::step::UnitStep::for_tick(world, unit).change_membership(Membership::Join(g));
        }
        match self.prepare(world, world, g) {
            Ok(add) => add.publish(world, g),
            Err(after) => after,
        }
    }

    pub(super) fn prepare(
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
    pub(super) fn prepare_resolved(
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
    pub(super) fn publish(self, world: &mut World, g: GroupId) -> AddedMember {
        let mut step = super::step::UnitStep::for_tick(world, self.unit);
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

impl super::step::UnitStep<'_> {
    /// Retaining a unit only increments its arena holder count, so publish its
    /// membership and update the type counts under the same world borrow.
    pub(super) fn append_member(&mut self, group: GroupId, unit: &GroupUnit, mode: Append) {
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

/// Host operations used by the group bodies.
pub trait GroupHost: super::group_host::GroupWorld {
    type Records: GroupRecords;
    fn records<'a>(&'a self, world: &'a World) -> &'a Self::Records;
    /// Drop each active link before releasing the member list. Only the
    /// final reference to a group can invoke its destructor.
    fn unlink_active(&mut self, group: GroupId, count: usize, sim_world: &mut crate::World) -> Option<UnitHandle>
    where
        Self: Sized,
    {
        let mut indices = 0..count;
        let mut released = None;
        loop {
            let step = self.world_owner().update_in(sim_world, |world| {
                if let Some(unit) = released.take() {
                    super::step::UnitStep::for_tick(world, unit).change_membership(Membership::Clear);
                }
                unlink_active_in(world, group, &mut indices)
            });
            match step {
                Ok(next) => return next,
                Err((unit, clear)) => {
                    destroy(self, clear, sim_world);
                    released = Some(unit);
                }
            }
        }
    }
    /// Return the removed slot so a filter can resume on the live list.
    fn remove_member(
        &mut self,
        group: GroupId,
        source: RemovalSource<'_>,
        sim_world: &mut crate::World,
    ) -> Option<usize>;
    fn add_members(&mut self, target: GroupSource, batch: MemberBatch, sim_world: &mut crate::World)
    where
        Self: Sized,
    {
        let Some(group) = self.resolve_group(sim_world, target) else {
            return;
        };
        let mut setup = None;
        let mut pending = None;
        loop {
            let step = (|world: &mut crate::World| {
                if setup.is_none() {
                    if let MemberBatch::Copy { source, end } = batch {
                        if matches!(end, CopyEnd::Assign) {
                            let order = MemberOrder::Selection;
                            let sorted = order.prepare(world, world, source);
                            order.publish(world, source, sorted);
                        }
                        // A release can change the source. Freeze only its length.
                        setup = Some((group, Some(len(world, source))));
                        let clear = ClearGroup::begin(world, group);
                        if clear.needs_callback() || world.has_outputs() {
                            return Err(clear);
                        }
                    } else {
                        setup = Some((group, None));
                    }
                }
                let (group, count) = setup.expect("resolved group");
                let members = pending.get_or_insert_with(|| batch.begin(world, group, count));
                let pause = members.find_map(|source| match source.publish_in(world, group) {
                    AddedMember::Done => None,
                    after => Some(after),
                });
                if let Some(after) = pause {
                    return Ok((group, after, members.len() == 0 && !batch.needs_finish()));
                }
                if matches!(batch, MemberBatch::Restore) {
                    let _ = SelectionRefresh::Restore.apply_in(world, group);
                }
                Ok((group, batch.finish_copy(world, group), true))
            })(sim_world);
            let (group, after, done) = match step {
                Ok(step) => step,
                Err(clear) => {
                    clear.finish(self, sim_world);
                    continue;
                }
            };
            after.finish(self, group, sim_world);
            if done {
                break;
            }
        }
    }

    #[cfg(test)]
    fn admit_member(
        &mut self,
        group: GroupId,
        unit: UnitHandle,
        phase: Admission,
        sim_world: &mut crate::World,
    ) -> Option<Departure> {
        self.world_owner().update_in(sim_world, |world| phase.apply(world, group, unit))
    }
    /// Read the keys, sort and publish before another operation can change
    /// membership. Active groups refresh their speeds in the same edit.
    #[cfg(test)]
    fn order_members(&self, g: GroupId, order: MemberOrder, sim_world: &mut crate::World) {
        {
            let world = sim_world;
            let sorted = order.prepare(world, world, g);
            order.publish(world, g, sorted);
        }
    }

    #[cfg(test)]
    fn fill_candidates(&self, fill: Fill, sim_world: &mut crate::World) -> crate::units::ffi::SelectedMembers {
        self.world_owner().update_in(sim_world, |world| fill.prepare_in(world))
    }

    /// Copy the current membership after releasing the old selection.
    /// The returned viewed unit belongs to the start of the operation.
    fn transfer_selection(&mut self, source: SelectionSource, sim_world: &mut crate::World) -> Option<UnitHandle>;
    fn reference_unit(&mut self, unit: UnitHandle, sim_world: &mut crate::World);
    fn dereference_unit(&mut self, unit: UnitHandle, sim_world: &mut crate::World);
    /// Install the reply or prepare its immediate delivery after the
    /// manager returns its queue and releases its recording references.
    fn request_cluster(
        &mut self,
        g: GroupId,
        cluster: ClusterRequest,
        to: (i64, i64),
        batch: &mut ClusterBatch,
        sim_world: &mut crate::World,
    ) -> Option<PathDelivery>;
    fn cancel_and_release(&mut self, path: PathRequestId, sim_world: &mut crate::World);
    /// the unit's `SetGroupPathGoals(points)`
    fn set_group_path(&mut self, unit: UnitHandle, points: &[[f32; 3]], sim_world: &mut crate::World);
    /// `gUserInterface->PostMessage424Once()`
    fn post_selection(&mut self, sim_world: &mut crate::World) {
        UiPost::IconBar.queue(sim_world);
    }
    fn post_saved_group(&mut self, index: i32, sim_world: &mut crate::World) {
        UiPost::SavedGroup(i64::from(index)).queue(sim_world);
    }

    fn resolve_group(&self, world: &World, source: GroupSource) -> Option<GroupId> {
        source.resolve(world)
    }
    /// Empty and release each group in the player's teardown order.
    fn release_groups(&mut self, player: PlayerHandle, which: GroupTeardown, sim_world: &mut crate::World);
    /// Append to the end of the specified list.
    fn player_groups_push(
        &mut self,
        player: PlayerHandle,
        list: GroupList,
        group: GroupId,
        sim_world: &mut crate::World,
    ) {
        apply_group_mutation(self, GroupSetup::Enqueue { player, list, group }, sim_world);
    }
    fn end_order(&mut self, group: GroupId, end: OrderEnd, sim_world: &mut crate::World);
    /// the goal's `GetGoalLocation`
    fn goal_location(&mut self, target: PathTarget, sim_world: &mut crate::World) -> [f32; 3];
    /// Detach only the next ready path and compute all its deliveries before
    /// allowing the first unit to change group membership or path requests.
    fn prepare_path(
        &self,
        g: GroupId,
        work: PathWork,
        batch: Option<&mut ClusterBatch>,
        sim_world: &mut crate::World,
    ) -> Option<PathDelivery> {
        self.world_owner().update_in(sim_world, |world| {
            let ready = work.take(world, g);
            next_path(world, world, g, ready, batch)
        })
    }
    /// `delete goal`
    fn delete_goal(&mut self, goal: GoalId, sim_world: &mut crate::World);
    /// the goal is a location goal using group movement (`SetGoal`)
    fn goal_moves_together(world: &World, goal: Option<GoalId>) -> bool;
    /// Recompute the local selection's outlines, optionally only for a changed building.
    /// Returns whether a removal changed the local player's selection.
    fn refresh_outlines(&mut self, group: GroupId, update: SelectionRefresh, sim_world: &mut crate::World) -> bool {
        apply_group_mutation(self, RefreshSelection { group, update }, sim_world)
    }
}

/// The number that a save has for a group without a formation.
pub(super) const NO_FORMATION: u32 = 8;
const OK: i32 = 0;
/// `EESGUnitSorter`'s wounded share
const WOUNDED: f32 = 0.1;

fn apply_group_mutation<H: GroupHost + ?Sized, M: PlayerMutation>(
    h: &H,
    m: M,
    sim_world: &mut crate::World,
) -> M::Output {
    h.world_owner().update_in(sim_world, |world| m.apply_in(world))
}

// ---- life

/// A new group of `kind` for `player` (`new EESavedGroup(player, index)`, `new EESelectedGroup(player)`, `new
/// EEActiveGroup(player)`): one reference.
pub fn new<H: GroupHost>(
    h: &mut H,
    kind: GroupKind,
    player: Option<PlayerHandle>,
    index: i32,
    sim_world: &mut crate::World,
) -> GroupId {
    apply_group_mutation(h, NewGroup::Owned { player, kind, index }, sim_world)
}

pub(crate) fn new_in(world: &mut World, kind: GroupKind, player: PlayerHandle, index: i32) -> GroupId {
    NewGroup::Owned { player: Some(player), kind, index }.apply_in(world)
}

/// A group of no player.
#[cfg(test)]
pub(super) fn unowned(world: &mut World, kind: GroupKind, index: i32) -> GroupId {
    NewGroup::Owned { player: None, kind, index }.apply_in(world)
}

pub(super) fn new_split_group(world: &mut World, parent: GroupId) -> GroupId {
    let player = player_of_in(world, parent);
    new_active_group(world, player)
}

pub(crate) fn new_active_group(world: &mut World, player: Option<PlayerHandle>) -> GroupId {
    NewGroup::Owned { player, kind: GroupKind::Active, index: 0 }.apply_in(world)
}

pub(super) fn update_group_speeds(world: &mut crate::World, group: GroupId) {
    use ee_data::world_constants::EEWorldConstant;
    let cap = world.data.entry(EEWorldConstant::kWorldGroupSpeedCapFactor as u32).float_value;
    let members = world.groups().get(group).map_or(&[][..], |g| g.units.as_slice());
    let values = crate::units::ag::compute_values(
        cap,
        members.iter().map(|&handle| {
            let Some(unit) = crate::world::UnitView::from_world_handle(world, handle) else { return [0.0; 4] };
            let Some(stats) = unit.stats() else { return [0.0; 4] };
            let f = &stats.upgrade().fields;
            [f.max_velocity, f.acceleration, f.max_angular_velocity, f.angular_acceleration]
        }),
    );
    if let Some(gr) = world.groups_mut().get_mut(group) {
        gr.fields.set_values(&values);
    }
}

struct HoldGroup {
    group: GroupId,
    finished: bool,
}

impl PlayerMutation for HoldGroup {
    type Output = ();
    fn apply_in(self, world: &mut World) {
        let gr = live_group(world, self.group);
        gr.references = gr.references.wrapping_add(1);
        gr.fields.is_finished |= self.finished;
    }
}

struct ReleaseGroup(GroupId);

impl ReleaseGroup {
    // Link replacement and restore must pause on the final reference even
    // for empty groups. Their callers still need to observe the old link.
    fn begin(self, world: &mut World) -> Option<ClearGroup> {
        let gr = live_group(world, self.0);
        gr.references = gr.references.wrapping_sub(1);
        (gr.references == 0).then(|| ClearGroup::begin(world, self.0))
    }
}

impl PlayerMutation for ReleaseGroup {
    type Output = Option<ClearGroup>;

    fn apply_in(self, world: &mut World) -> Self::Output {
        let clear = self.begin(world)?;
        let group = group_in(world, clear.group);
        if clear.needs_callback()
            || (clear.kind == GroupKind::Active && group.goal.is_some())
            || !group.requests.is_empty()
        {
            return Some(clear);
        }
        RetireGroup::Drain { group: clear.group, kind: clear.kind }.apply_in(world);
        None
    }
}

/// `Reference()` via `h`.
#[cfg(test)]
pub fn reference_in<H: GroupHost>(h: &H, g: GroupId, sim_world: &mut crate::World) {
    apply_group_mutation(h, HoldGroup { group: g, finished: false }, sim_world);
}

/// `Dereference()`: the last one destroys the group.
pub fn dereference<H: GroupHost>(h: &mut H, g: GroupId, sim_world: &mut crate::World) {
    if let Some(clear) = apply_group_mutation(h, ReleaseGroup(g), sim_world) {
        destroy(h, clear, sim_world);
    }
}

/// The reference count (tests, `GetReferenceCount`).
pub fn references(world: &World, g: GroupId) -> u32 {
    let gr = group_in(world, g);
    gr.references
}

/// The kind's destructor, then `~EEGroup` (its path requests cancelled and deleted, its formation released), then
/// the arena slot freed.
pub(super) fn destroy<H: GroupHost>(h: &mut H, clear: ClearGroup, sim_world: &mut crate::World) {
    let kind = clear.kind;
    let g = clear.group;
    clear.finish(h, sim_world);
    if kind == GroupKind::Active {
        clear_goal(h, g, sim_world);
    }
    let group = g;
    let mut retirement = RetireGroup::Drain { group, kind };
    while let Some((requests, formation)) = apply_group_mutation(h, retirement, sim_world) {
        for r in requests.into_values() {
            if let Some(path) = r.path {
                h.cancel_and_release(path, sim_world);
            }
        }
        retirement = RetireGroup::Release { group, formation };
    }
}

/// Path cancellation can observe the group and its formation. Keep both
/// live across those calls, but release a group with no requests immediately.
enum RetireGroup {
    Drain { group: GroupId, kind: GroupKind },
    Release { group: GroupId, formation: Option<FormationHandle> },
}

impl PlayerMutation for RetireGroup {
    type Output = Option<(BTreeMap<i64, PathRequest>, Option<FormationHandle>)>;

    fn apply_in(self, world: &mut World) -> Self::Output {
        let (group, formation) = match self {
            Self::Drain { group, kind } => {
                let gr = world.groups_mut().get_mut(group).expect("live group handle");
                if kind == GroupKind::Active {
                    gr.u48.clear();
                    gr.u58.clear();
                }
                if !gr.requests.is_empty() {
                    return Some((std::mem::take(&mut gr.requests), gr.formation));
                }
                (group, gr.formation)
            }
            Self::Release { group, formation } => (group, formation),
        };
        formations::formation_dereference_in(world, formation);
        world.groups_mut().remove(group);
        None
    }
}

// ---- the plain group (EEGroup)

/// Borrow the ordered member handles. Missing and retired groups behave like empty groups.
pub fn members(world: &World, g: GroupId) -> &[UnitHandle] {
    world.groups().get(g).map_or(&[], |gr| gr.units.as_slice())
}

/// `GetNumUnits()`.
pub fn len(world: &World, g: GroupId) -> usize {
    members(world, g).len()
}

/// Read the bounds and handle together. Recheck after every host call because
/// removing a member shifts the next unit into the same index.
fn member_at(world: &World, g: GroupId, i: usize) -> Option<UnitHandle> {
    members(world, g).get(i).copied()
}

/// `GetUnit(i)` (0 past the end, where the original read past it).
pub fn unit_at(world: &World, g: GroupId, i: usize) -> Option<UnitHandle> {
    member_at(world, g, i)
}

/// The units (a copy).
pub fn units(world: &World, g: GroupId) -> Vec<UnitHandle> {
    members(world, g).to_vec()
}

/// Read the selected and running groups against the same unit arena as their owner.
/// Copy only the IDs for a dump. The synchronization checksum needs no allocation.
pub struct PlayerGroups<'a> {
    world: &'a World,
    player: &'a crate::world::Player,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct GroupDump {
    pub selected: Option<Vec<u32>>,
    pub running: Vec<Vec<u32>>,
}

impl<'w> PlayerGroups<'w> {
    pub fn in_world(world: &'w World, handle: impl PlayerKey) -> Option<Self> {
        Some(Self { world, player: world.player_by_handle(handle)? })
    }

    /// The physics tick already selected the player slots. Resolve those
    /// exact handles in one arena generation, including the aircraft queues.
    pub fn sync_checksum(world: &'w World, players: impl IntoIterator<Item = PlayerHandle>, flags: u32) -> u32 {
        players.into_iter().fold(0u32, |mut sum, handle| {
            let groups = Self::in_world(world, handle).expect("live player in synchronization checksum");
            if flags & 0x200 != 0 {
                sum = sum.wrapping_add(groups.checksum());
            }
            if flags & 0x40 != 0 {
                sum = sum.wrapping_add(groups.air_traffic_checksum());
            }
            sum
        })
    }

    fn members(&self, group: Option<GroupId>) -> impl Iterator<Item = u32> + '_ {
        let members = group.and_then(|id| self.world.groups().get(id)).map_or(&[][..], |group| group.units.as_slice());
        members.iter().map(|&handle| self.world.units().get_by_handle(handle).expect("live group member").rts.unit_id)
    }

    /// The UI selection may differ from the active command group. Resolve
    /// members against this arena and skip stale handles in list order.
    pub fn selected_units(&self) -> impl Iterator<Item = crate::world::UnitView<'_>> + '_ {
        let selected = self.player.objects.selected_group;
        self.world
            .groups()
            .get(selected)
            .into_iter()
            .flat_map(|group| &group.units)
            .filter_map(|&handle| crate::world::UnitView::from_world_handle(self.world, handle))
    }

    pub fn dump(self) -> GroupDump {
        let selected = self.player.objects.active_group;
        let running = self.player.group_lists.as_ref().map_or(&[][..], |lists| lists.running.as_slice());
        GroupDump {
            selected: selected.map(|id| self.members(Some(id)).collect()),
            running: running.iter().map(|&group| self.members(Some(group)).collect()).collect(),
        }
    }

    pub fn air_traffic_checksum(&self) -> u32 {
        self.player.objects.air_traffic.iter().flatten().fold(0u32, |sum, &id| {
            sum.wrapping_add(self.world.atcs().get(id).expect("live AtcId").checksum(self.world))
        })
    }

    pub fn checksum(&self) -> u32 {
        let player = self.player.raw_id();
        self.members(self.player.objects.active_group).fold(0, |sum, id| sum.wrapping_add(id.wrapping_mul(player)))
    }
}

#[test]
fn member_checksum_preserves_duplicates_and_wraps_like_the_dump() {
    use crate::world::unit::Unit;
    let mut world = World::new();
    let mut insert = |value| {
        let mut unit = Box::new(Unit::new(true));
        unit.rts.unit_id = value;
        let id = world.units_mut().insert(unit, true).0;
        world.units().key_of(id).unwrap()
    };
    let first = insert(u32::MAX - 1);
    let second = insert(7);
    let id = world.groups_mut().alloc(Group { units: vec![first, second, first], ..Group::default() });
    let mut player = crate::world::Player::new();
    player.rts.player_id = 3;
    player.objects.active_group = Some(id);
    player.group_lists =
        Some(EeUnitsPlayerGroups { running: vec![GroupId::from_parts(u32::MAX, 1), id], ..Default::default() });
    let selected = world
        .groups_mut()
        .alloc(Group { units: vec![UnitHandle::fixture(999), second, first, second], ..Group::default() });
    player.objects.selected_group = Some(selected);
    let ids: Vec<_> = PlayerGroups { world: &world, player: &player }.selected_units().map(|u| u.id()).collect();
    assert_eq!(ids, [7, u32::MAX - 1, 7]);
    let expected = vec![u32::MAX - 1, 7, u32::MAX - 1];
    let dump = PlayerGroups { world: &world, player: &player }.dump();
    assert_eq!(dump.running, [Vec::new(), expected.clone()]);
    assert_eq!(dump.selected, Some(expected));
    assert_eq!(PlayerGroups { world: &world, player: &player }.checksum(), 9);
    use crate::units::atc::{EeUnitsAtc, Item, Slot};
    world.units_mut().get_by_handle_mut(first).unwrap().rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    let [airport, simple] = [first, second].map(|handle| world.units().id_of_handle(handle).unwrap());
    let slot = Slot {
        airport: airport.into(),
        landing: [Item::new(simple, 1)].into(),
        takeoff: [Item::new(airport, 3)].into(),
    };
    let atc = EeUnitsAtc { slots: vec![slot], max_cargo: 11, used_cargo: 5 };
    player.objects.air_traffic[2] = Some(world.atcs_mut().insert(atc));
    // Two IDs of -2, a non-complex plane with no ID contribution, and kinds 1 and 3.
    assert_eq!(PlayerGroups { world: &world, player: &player }.air_traffic_checksum(), 16);
    let slot = crate::ids::PlayerId::new(3).unwrap();
    let mut installed = Box::new(player);
    let handle = world.name_player(&mut installed);
    world.set_player(slot, installed);
    assert!(PlayerGroups::in_world(&world, None).is_none());
    assert_eq!(PlayerGroups::sync_checksum(&world, [handle], 0x200), 9);
    assert_eq!(PlayerGroups::sync_checksum(&world, [handle], 0x40), 16);
    assert_eq!(PlayerGroups::sync_checksum(&world, [handle], 0x240), 25);
    world.groups_mut().remove(id);
    let dump = PlayerGroups::in_world(&world, handle).unwrap().dump();
    assert_eq!(dump.selected, Some(Vec::new()));
    assert_eq!(PlayerGroups::sync_checksum(&world, [handle], 0x200), 0);
    world.player_by_handle_mut(handle).unwrap().objects.active_group = Default::default();
    assert_eq!(PlayerGroups::in_world(&world, handle).unwrap().dump().selected, None);
}

/// Wire IDs keep empty slots distinct from stale, nonzero handles.
pub(super) fn command_id(world: &World, member: impl UnitHandleKey) -> u32 {
    match member.key() {
        None => u32::MAX,
        Some(member) => world.units().get_by_handle(member).map_or(0, |unit| unit.rts.unit_id),
    }
}

/// `GetFirstUnit()`: 0 when empty.
pub fn first_unit(world: &World, g: GroupId) -> Option<UnitHandle> {
    unit_at(world, g, 0)
}

/// `Contains(unit)`.
pub fn contains(world: &World, g: GroupId, unit: impl UnitHandleKey) -> bool {
    unit.key().is_some_and(|unit| members(world, g).contains(&unit))
}

/// `HasUnitType(type)`.
pub fn has_unit_type(world: &World, g: GroupId, unit_type: ClassId) -> bool {
    world.groups().get(g).is_some_and(|gr| gr.type_counts.contains_key(&unit_type))
}

/// `GetUnitTypeCount(type)`: 0 when absent.
pub fn unit_type_count(world: &World, g: GroupId, unit_type: ClassId) -> i64 {
    world.groups().get(g).and_then(|gr| gr.type_counts.get(&unit_type).copied()).unwrap_or(0)
}

/// The type counts in their order (the active groups' save, tests).
pub fn type_counts(world: &World, g: GroupId) -> Vec<(ClassId, i64)> {
    world.groups().get(g).map(|gr| gr.type_counts.iter().map(|(&k, &v)| (k, v)).collect()).unwrap_or_default()
}

/// `Add(unit)`: the destination kind selects hot-key, selection or active membership.
pub fn add<H: GroupHost>(h: &mut H, g: GroupId, unit: UnitHandle, sim_world: &mut crate::World) {
    h.add_members(GroupSource::Known(g), MemberBatch::One(MemberSource::Unit(unit)), sim_world);
}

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
pub(super) fn unlink_active_in(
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
        super::step::UnitStep::for_tick(world, unit).change_membership(Membership::Clear);
    }
    Ok(first_active_release(world, group))
}

pub(super) fn first_active_release(world: &mut World, group: GroupId) -> Option<UnitHandle> {
    ClearMembers { group, selection: false, released: false }.apply_in(world)
}

/// The initial group count belongs to the command. Only the active group
/// uses that count. Releasing each unit can change the remaining list.
pub(crate) struct ClearGroup {
    group: GroupId,
    kind: GroupKind,
    unlink: usize,
    next: Option<UnitHandle>,
}

impl ClearGroup {
    fn needs_callback(&self) -> bool {
        self.unlink != 0 || self.next.is_some() || self.kind == GroupKind::Selected
    }

    fn begin(world: &mut World, group: GroupId) -> Self {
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

    fn finish(self, h: &mut impl GroupHost, sim_world: &mut crate::World) {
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
fn clear_with_notice(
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

pub(super) fn clear_active_selection(
    h: &mut impl GroupHost,
    player: PlayerHandle,
    sim_world: &mut crate::World,
) -> Option<GroupId> {
    clear_with_notice(h, GroupSource::Active(player), None, sim_world)
}

pub(super) fn clear_saved_button(
    h: &mut impl GroupHost,
    player: PlayerHandle,
    index: i32,
    sim_world: &mut crate::World,
) {
    clear_with_notice(h, GroupSource::Saved { player, index: i64::from(index) }, Some(index + 1), sim_world);
}

pub struct RemoveMember {
    pub(super) group: GroupId,
    pub(super) unit: UnitHandle,
    pub(super) slot: Option<(usize, ClassId)>,
    pub(super) active: bool,
}

impl RemoveMember {
    pub(super) fn erase(&self, world: &mut World) -> bool {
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

    pub(super) fn remaining_flags(&self, world: &World, records: &impl GroupRecords) -> UnitKinds {
        group_in(world, self.group)
            .units
            .iter()
            .fold(UnitKinds::NONE, |flags, &unit| flags | records.snapshot(unit).kind_flags)
    }

    pub(super) fn previous(&self, records: &impl GroupRecords) -> Option<GroupId> {
        if self.active {
            records.snapshot(self.unit).active_group
        } else {
            None
        }
    }
    pub(super) fn publish_flags(&self, world: &mut World, flags: UnitKinds) {
        live_group(world, self.group).kind_flags = flags;
    }

    fn prepare(world: &World, records: &impl GroupRecords, group: GroupId, unit: UnitHandle, active: bool) -> Self {
        let slot = group_in(world, group)
            .units
            .iter()
            .position(|&u| u == unit)
            .map(|index| (index, records.snapshot(unit).unit_type));
        Self { group, unit, slot, active }
    }
}

pub(super) fn owns_selection(records: &impl GroupRecords, player: Option<PlayerHandle>) -> bool {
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
    fn next(&mut self, world: &World, records: &impl GroupRecords, active: GroupId) -> Option<GroupId> {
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

pub(super) fn swap_selection(
    h: &mut impl super::selection::SelectionHost,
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
    pub(super) fn prepare(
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
        walk: &'a mut super::ag::FilterWalk,
        groups: &'a mut super::ag::SplitGroups,
        result: &'a mut Option<(UnitHandle, super::ag::Departure)>,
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

enum RemoveCall {
    Saved(i32),
    Release(super::cu_records::FinalRelease),
    Destroy(ClearGroup),
    Cancel(PathRequestId),
    Selection,
    Publish,
}

pub(super) struct RemovePass<'a> {
    phase: RemovePhase<'a>,
    group: GroupId,
    index: Option<usize>,
    /// The owner of the selection a member leaves, which a group without a player also has none of.
    selection: Option<Option<PlayerHandle>>,
}

impl<'a> RemovePass<'a> {
    pub(super) fn new(group: GroupId, source: RemovalSource<'a>) -> Self {
        Self { phase: RemovePhase::Locate(source), group, index: None, selection: None }
    }

    fn advance(&mut self, world: &mut World) -> Option<RemoveCall> {
        use super::cu_records::FinalRelease;
        use super::step::UnitStep;
        use RemovePhase::*;
        loop {
            match std::mem::replace(&mut self.phase, Done) {
                #[cfg(not(test))]
                Scan { walk, groups, result } => {
                    use super::ag::Departure;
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
pub(super) fn next_departure(
    h: &mut super::group_host::GameGroups<'_>,
    walk: &mut super::ag::FilterWalk,
    groups: &mut super::ag::SplitGroups,
    sim_world: &mut crate::World,
) -> Option<(UnitHandle, super::ag::Departure)> {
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
    pub(super) fn run(
        mut self,
        h: &mut super::group_host::GameGroups<'_>,
        sim_world: &mut crate::World,
    ) -> Option<usize> {
        while let Some(call) =
            super::group_host::GroupWorld::world_owner(h).update_in(sim_world, |world| self.advance(world))
        {
            match call {
                RemoveCall::Saved(index) => h.post_saved_group(index, sim_world),
                RemoveCall::Release(last) => {
                    #[cfg(not(test))]
                    last.finish(super::group_host::GroupWorld::world_owner(h), sim_world);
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
    super::step::UnitStep::for_tick(&mut world, unit).change_membership(Membership::Join(group));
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

pub(super) fn remove_path_member(world: &mut World, group: GroupId, member_id: u32) -> Option<PathRequestId> {
    for request in live_group(world, group).requests.values_mut() {
        if let Some(pos) = request.unit_ids.iter().position(|&id| id == member_id as i32) {
            request.unit_ids.remove(pos);
            return request.path.filter(|_| request.unit_ids.is_empty());
        }
    }
    None
}

struct TakeRequest(GroupId, i64);

impl PlayerMutation for TakeRequest {
    type Output = Option<PathRequest>;
    fn apply_in(self, world: &mut World) -> Self::Output {
        live_group(world, self.0).requests.remove(&self.1)
    }
}

struct InstallRequest {
    group: GroupId,
    key: i64,
    request: PathRequest,
    restoring: bool,
}

impl PlayerMutation for InstallRequest {
    type Output = ();
    fn apply_in(self, world: &mut World) {
        let requests = &mut live_group(world, self.group).requests;
        if self.restoring {
            requests.insert(self.key, self.request);
        } else {
            // New requests use std::map::insert: keep the existing entry on duplicate keys.
            requests.entry(self.key).or_insert(self.request);
        }
    }
}

/// `FindPathRequest(unit)`: the key of the first request (in key order) that carries the unit id.
pub fn find_path_request(world: &World, g: GroupId, id: u32) -> Option<i64> {
    let gr = group_in(world, g);
    gr.requests.iter().find(|(_, r)| r.unit_ids.contains(&(id as i32))).map(|(&k, _)| k)
}

/// The path of the request carrying `id` (`FindPathRequest(unit)->mPath`, 0 for none).
pub fn path_of_unit(world: &World, g: GroupId, id: u32) -> Option<PathRequestId> {
    let gr = group_in(world, g);
    path_for_member(gr, id)
}

pub(super) fn path_for_member(group: &Group, id: u32) -> Option<PathRequestId> {
    group.requests.values().find(|r| r.unit_ids.contains(&(id as i32)))?.path
}

/// The path requests in key order.
#[cfg(test)]
pub fn requests(world: &World, g: GroupId) -> Vec<(i64, PathRequest)> {
    let gr = group_in(world, g);
    gr.requests.iter().map(|(&k, r)| (k, r.clone())).collect()
}

/// Resolve the goal heading and live member geometry in the same generation.
/// Angle notes and goal callbacks run after this edit returns.
pub(super) struct Arrange {
    pub group: GroupId,
    pub center: [f32; 3],
    pub facing: super::ag::FormationFacing,
}

impl PlayerMutation for Arrange {
    type Output = Option<super::ag::Arrangement>;

    fn apply_in(self, world: &mut World) -> Self::Output {
        use super::ag::{unload_heading, Arrangement, FormationFacing, FormationMember, Slot};
        use super::goal_obj::GoalOrder;
        use super::rust_goal::BodySnapshot;
        let Self { group, center, facing } = self;
        let first = *world.groups().get(group)?.units.first()?;
        let yaw = match facing {
            FormationFacing::Current => None,
            FormationFacing::Location(goal) => Some(GoalOrder::read_in(world.goals(), goal).body.location().yaw),
            FormationFacing::Unload(goal) => {
                let order = GoalOrder::read_in(world.goals(), goal);
                let destination = match (order.base, order.body) {
                    (Some(base), BodySnapshot::Unload(u)) if base.kind == EEUnitGoalKind::kGoalUnloadTransport => {
                        u.destination()
                    }
                    _ => (0, 0),
                };
                let origin = crate::world::UnitView::from_world_handle(world, first).map_or((0, 0), |unit| {
                    let (x, y) = unit.tile_or_far();
                    (x as i32, y as i32)
                });
                Some(unload_heading(destination, origin))
            }
        };
        let slots = formations::place_at_in(world, center, group, yaw)
            .into_iter()
            .map(|s| Slot {
                position: s.position,
                unit: s.unit.and_then(|id| world.units().key_of(id)),
                heading: s.heading,
            })
            .collect();
        let active = world.groups().get(group).expect("live group");
        let members = active
            .units
            .iter()
            .map(|&unit| {
                let view = crate::world::UnitView::from_world_handle(world, unit).expect("live group member");
                let class = view.class_in(world);
                FormationMember {
                    unit,
                    location: view.complex_unit_in(world).map_or([0.0; 3], |x| x.location()),
                    position: super::unit_geom::position(&view),
                    max_velocity: class.map_or(0.0, |c| c.unit_class().fields.max_velocity),
                    inner_sphere: class.map_or(0.0, |c| c.unit_class().fields.inner_collision_sphere),
                }
            })
            .collect();
        Some(Arrangement { slots, members, speed: active.fields.speed, moves_together: active.fields.moves_together })
    }
}

pub enum FormationOrder {
    /// Take the reference created before posting. Resolve the selection only
    /// after posting and closing the menu, since both may reenter UI code.
    Menu(formations::Formation),
    /// Network orders address the sender's active group, including its saved link.
    Network { kind: FormationKind, b5c: bool },
}

impl FormationOrder {
    pub(crate) fn apply_in(self, world: &mut World, player: PlayerHandle) {
        GroupSetup::Order { player, order: self }.apply_in(world);
    }
}

pub fn set_player_formation_in(player: PlayerHandle, order: FormationOrder, sim_world: &mut crate::World) {
    GroupSetup::Order { player, order }.apply_in(sim_world);
}

/// Resolve players, groups and formation references in one generation.
/// Unit callbacks and path restoration run outside this edit.
enum GroupSetup<'a> {
    Enqueue { player: PlayerHandle, list: GroupList, group: GroupId },
    Order { player: PlayerHandle, order: FormationOrder },
    Assign { group: GroupId, source: FormationSource },
    Copy { group: GroupId, other: GroupId, count: usize },
    Fill { group: GroupId, selection: GroupId },
    Restore { group: GroupId, saved: &'a SavedGroup },
}

impl PlayerMutation for GroupSetup<'_> {
    type Output = ();

    fn apply_in(self, world: &mut World) {
        match self {
            Self::Enqueue { player, list, group } => group_lists_mut(world, player).get_mut(list).push(group),
            Self::Order { player, order } => {
                let objects = &world.player_by_handle(player).expect("formation player").objects;
                let (group, source) = match order {
                    FormationOrder::Menu(formation) => (objects.selected_group, FormationSource::Menu(formation)),
                    FormationOrder::Network { kind, b5c } => {
                        (objects.active_group, FormationSource::Selection { kind, b5c })
                    }
                };
                if let Some(group) = group {
                    formations::replace_group_in(world, group, source);
                }
            }
            Self::Assign { group, source } => {
                formations::replace_group_in(world, group, source);
            }
            Self::Copy { group, other, count } => {
                let formation = world.groups().get(other).expect("live source group").formation;
                formations::replace_group_in(world, group, FormationSource::Shared(formation));
                world.groups_mut().get_mut(group).unwrap().units.reserve(count);
            }
            Self::Fill { group, selection } => {
                let gr = world.groups_mut().get_mut(group).expect("live active group");
                gr.fields.action = EEUnitActionID::kActionIdle;
                gr.goal = None;
                let formation = world.groups().get(selection).expect("live selection").formation;
                formations::replace_group_in(world, group, FormationSource::Shared(formation));
            }
            Self::Restore { group, saved: s } => {
                let source = FormationSource::Saved(s.formation);
                formations::replace_group_in(world, group, source);
                let gr = world.groups_mut().get_mut(group).unwrap();
                gr.type_counts = s.type_counts.iter().map(|&(k, v)| (k, v.into())).collect();
                gr.kind_flags = s.kind_flags;
                gr.fields.action = s.action;
                for &(id, p) in &s.destinations {
                    gr.destinations.insert(id, p);
                }
                gr.u48 = s.u48.clone();
                gr.u58 = s.u58.clone();
                gr.fields.set_values(&s.values);
                gr.fields.is_finished = s.flags[0];
                gr.fields.is_queued = s.flags[1];
                gr.fields.moves_together = s.flags[2];
                gr.fields.is_special_attack = s.flags[3];
            }
        }
    }
}

/// `GetBounds(out)`: `out` (bottom, left, right, top) set to the first unit on the map's point and extended by the
/// others'; untouched when none is on the map.
pub fn selected_bounds(world: &World, player: PlayerHandle, out: &mut [f32; 4]) {
    selected_bounds_in(world, world, player, out);
}

pub(super) fn selected_bounds_in(world: &World, records: &impl GroupRecords, player: PlayerHandle, out: &mut [f32; 4]) {
    let selected = records.selection_pair(player).selected;
    let Some(group) = selected.and_then(|id| world.groups().get(id)) else { return };
    let mut first = false;
    for &handle in &group.units {
        let u = records.snapshot(handle);
        let (x, y) = (u.location[0], u.location[1]);
        if !u.has_tile || u.tile.is_none() {
            continue;
        }
        if first {
            out[1] = if out[1] < x { out[1] } else { x };
            out[2] = if out[2] > x { out[2] } else { x };
            out[3] = if out[3] < y { out[3] } else { y };
            out[0] = if out[0] > y { out[0] } else { y };
        } else {
            first = true;
            out[0] = y;
            out[2] = x;
            out[3] = y;
            out[1] = x;
        }
    }
}

/// `GetFlags()`: the terrain flags every unit shares (from the last unit).
pub fn flags(world: &World, g: GroupId) -> [u8; 17] {
    let mut result = [1u8; 17];
    let Some(group) = world.groups().get(g) else {
        return result;
    };
    for &unit in group.units.iter().rev() {
        let flags = world.terrain_flags(unit);
        for k in (0..17).rev() {
            result[k] = u8::from(result[k] != 0 && flags[k] != 0);
        }
    }
    result
}

/// The category of a member, None for one that is gone. Category scans need no stats, player or terrain snapshot.
fn member_category(world: &World, unit: UnitHandle) -> Option<EEUnitCategory> {
    world.units().get_by_handle(unit).and_then(|u| world.class(u.unit.unit_class?)).map(|class| class.fields.category)
}

/// `FindUnitOfCategory(category)`: the first such unit, or 0.
pub fn find_unit_of_category(world: &World, g: GroupId, category: EEUnitCategory) -> Option<UnitHandle> {
    members(world, g).iter().copied().find(|&unit| member_category(world, unit) == Some(category))
}

/// The first unit whose class is one of `kinds` (none unless the group's own kinds have one).
pub fn first_of_kinds(world: &World, g: GroupId, kinds: UnitKinds) -> Option<UnitHandle> {
    let group = group_in(world, g);
    if !group.kind_flags.has_any(kinds) {
        return None;
    }
    group.units.iter().copied().find(|&u| world.snapshot(u).kind_flags.has_any(kinds))
}

/// `CountUnitsOfKind(category)`.
pub fn count_units_of_kind(world: &World, g: GroupId, category: EEUnitCategory) -> i32 {
    members(world, g).iter().filter(|&&unit| member_category(world, unit) == Some(category)).count() as i32
}

#[test]
fn borrowed_categories_follow_the_group_generation_and_preserve_duplicates() {
    let mut world = World::new();
    let cid = crate::ids::ClassId::new(2);
    let mut class = crate::world::UnitClass::new();
    class.fields.category = EEUnitCategory::kUnitCategoryNaval;
    world.unit_classes_mut().insert(cid, class);
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    unit.unit.unit_class = Some(cid);
    let id = world.units_mut().insert(unit, false).0;
    let handle = world.units().key_of(id).unwrap();
    let g =
        world.groups_mut().alloc(Group { units: vec![UnitHandle::fixture(999), handle, handle], ..Default::default() });
    let group = g;
    assert_eq!(find_unit_of_category(&world, group, EEUnitCategory::kUnitCategoryNaval), Some(handle));
    assert_eq!(count_units_of_kind(&world, group, EEUnitCategory::kUnitCategoryNaval), 2);
    // the member that is gone has no category
    assert_eq!(count_units_of_kind(&world, group, EEUnitCategory::kUnitCategoryAmbient), 0);
    world.groups_mut().remove(g);
    assert_eq!(find_unit_of_category(&world, group, EEUnitCategory::kUnitCategoryNaval), None);
    assert_eq!(count_units_of_kind(&world, group, EEUnitCategory::kUnitCategoryNaval), 0);
    assert_eq!(flags(&world, group), [1; 17]);
}

pub(super) fn install_selection(world: &mut World, target: GroupId, source: GroupId) {
    let source = group_in(world, source);
    let (counts, units, flags) = (source.type_counts.clone(), source.units.clone(), source.kind_flags);
    let (sort, saved) = (source.needs_sort, source.saved_group);
    for &handle in &units {
        super::step::UnitStep::for_tick(world, handle).retain();
    }
    let time = world.shared.clock.presentation_ms() as i32;
    let group = live_group(world, target);
    group.type_counts = counts;
    group.units = units;
    group.kind_flags = flags;
    group.needs_sort = sort;
    group.saved_group = saved;
    group.change_time = time;
}

#[derive(Clone, Copy)]
pub enum SelectionSource {
    Groups { target: GroupId, source: GroupId },
    Player(PlayerHandle),
}

impl SelectionSource {
    pub(super) fn prepare(
        self,
        world: &World,
        records: &impl GroupRecords,
    ) -> (Option<SelectionCopy>, Option<UnitHandle>) {
        match self {
            Self::Groups { target, source } => (Some(SelectionCopy::prepare(world, target, source)), None),
            Self::Player(player) => (SelectionCopy::for_player(world, records, player), records.viewed_unit(player)),
        }
    }
}

/// Only the previous selection is frozen. Releasing an old reference can
/// reenter gameplay and change the source membership before the copy.
pub(crate) struct SelectionCopy {
    pub(super) target: GroupId,
    pub(super) source: GroupId,
    pub(super) previous: std::vec::IntoIter<UnitHandle>,
}

impl SelectionCopy {
    pub(crate) fn prepare(world: &World, target: GroupId, source: GroupId) -> Self {
        Self { target, source, previous: units(world, target).into_iter() }
    }

    pub(super) fn for_player(world: &World, records: &impl GroupRecords, player: PlayerHandle) -> Option<Self> {
        let groups = records.selection_pair(player);
        Some(Self::prepare(world, groups.selected?, groups.active?))
    }

    pub(crate) fn advance(&mut self, world: &mut World) -> Option<super::cu_records::FinalRelease> {
        for old in self.previous.by_ref() {
            if let Some(last) = super::cu_records::FinalRelease::take(world, Some(old)) {
                return Some(last);
            }
        }
        install_selection(world, self.target, self.source);
        None
    }
}

/// `CopyUnits(other)`: emptied (its kind's Clear), the other's formation, then each of the other's valid units on
/// the map added (its kind's Add).
pub fn copy_units<H: GroupHost>(h: &mut H, g: GroupId, other: GroupId, sim_world: &mut crate::World) {
    copy_members(h, g, other, CopyEnd::Plain, sim_world);
}

fn copy_members(h: &mut impl GroupHost, g: GroupId, source: GroupId, end: CopyEnd, sim_world: &mut crate::World) {
    h.add_members(GroupSource::Known(g), MemberBatch::Copy { source, end }, sim_world);
}

/// `MoveAlong(request)`: each living, enabled unit on the map of the request still in the group follows its
/// formation slot at each step of the found path (the step's centre when the slot lies in another path area); an
/// empty path when none was found. Path centres are local and never change a shared formation.
pub struct PathDelivery {
    key: i64,
    path: PathRequestId,
    units: Vec<UnitHandle>,
    paths: Vec<Vec<[f32; 3]>>,
}

/// Keep the slot order through a narrow section. Try smaller offsets only
/// when the normal fallback would stack members at the center. Reject the
/// whole adjustment if any member leaves the area or overlaps a neighbor.
pub(super) fn fit_group_slots(
    layout: &impl PathLayout,
    slots: &mut [[f32; 3]],
    center: [f32; 3],
    in_area: impl Fn([f32; 3]) -> bool,
) {
    let tile = |p: [f32; 3]| (um_floor(p[0]), um_floor(p[1]));
    let mut at_center = 0;
    let mut outside = Vec::new();
    for (i, &slot) in slots.iter().enumerate() {
        if !in_area(slot) {
            outside.push(i);
            at_center += 1;
        } else if tile(slot) == tile(center) {
            at_center += 1;
        }
    }
    if !outside.is_empty() && at_center > 1 {
        let mut candidate: Vec<[f32; 3]> = Vec::with_capacity(slots.len());
        'scale: for scale in [0.75, 0.5] {
            candidate.clear();
            for (i, &[x, y, z]) in slots.iter().enumerate() {
                let p = [center[0] + scale * (x - center[0]), center[1] + scale * (y - center[1]), z];
                if !in_area(p) {
                    continue 'scale;
                }
                for (j, &q) in candidate.iter().enumerate() {
                    let dx = p[0] - q[0];
                    let dy = p[1] - q[1];
                    let spacing = layout.radius(i) + layout.radius(j);
                    if tile(p) == tile(q) || dx * dx + dy * dy < spacing * spacing {
                        continue 'scale;
                    }
                }
                candidate.push(p);
            }
            slots.copy_from_slice(&candidate);
            return;
        }
    }
    for i in outside {
        slots[i] = center;
    }
}

impl PathDelivery {
    pub(super) fn plan(world: &World, records: &impl GroupRecords, g: GroupId, key: i64, r: PathRequest) -> Self {
        let group = group_in(world, g);
        let units = r
            .unit_ids
            .iter()
            .rev()
            .filter_map(|&id| records.path_member(id as u32))
            .filter(|unit| group.units.contains(unit))
            .collect::<Vec<_>>();
        let mut paths = vec![Vec::new(); units.len()];
        let path = r.path.expect("a found path");
        let route = request::get_in(world, path).expect("live path request");
        if !units.is_empty() && route.path.len() > 2 {
            let steps = route.path[1..route.path.len() - 1]
                .iter()
                .map(|&[x, y]| {
                    let (sx, sy) = records.subsector_at(i64::from(x), i64::from(y));
                    [sx as i32 as f32 + 0.5, sy as i32 as f32 + 0.5, 0.0]
                })
                .collect::<Vec<_>>();
            let layout = group.formation.map(|formation| records.path_layout(formation, &units));
            // Each step's placement record precedes its area queries.
            for point in steps {
                let mut slots = layout.as_ref().map_or_else(Vec::new, |layout| layout.positions(point));
                if slots.is_empty() {
                    slots.push(point);
                }
                if let Some(layout) = &layout {
                    let area = records.path_area_at(um_floor(point[0]) as i64, um_floor(point[1]) as i64);
                    fit_group_slots(layout, &mut slots, point, |slot| {
                        records.slot_area_at(um_floor(slot[0]) as i64, um_floor(slot[1]) as i64) == Some(area)
                    });
                }
                for path in paths.iter_mut().rev() {
                    path.push(*slots.last().expect("a slot"));
                    if slots.len() > 1 {
                        slots.pop();
                    }
                }
            }
        }
        Self { key, path, units, paths }
    }

    fn deliver(self, h: &mut impl GroupHost, sim_world: &mut crate::World) {
        for (unit, path) in self.units.into_iter().zip(self.paths).rev() {
            h.set_group_path(unit, &path, sim_world);
        }
    }
}

use crate::units::load::um_floor;

/// A path manager reply transfers its reference either to the group's
/// waiting list or to the immediate delivery. Queued paths resume by key,
/// since callbacks may remove entries or install later ones.
pub enum PathWork {
    Reply(PathRequest),
    Delivered(PathRequestId),
    Poll { previous: Option<(i64, PathRequestId)> },
}

impl PathWork {
    pub(super) fn take(self, world: &mut World, g: GroupId) -> Option<(i64, PathRequest)> {
        use std::ops::Bound::{Excluded, Unbounded};
        match self {
            // With no path manager RequestPath returns no request. Advance to the
            // next cluster without installing a request that can never complete.
            Self::Reply(request) => {
                let record = request::get_in(world, request.path?).expect("live path request");
                let key = i64::from(record.r.id);
                if record.r.done {
                    return Some((key, request));
                }
                InstallRequest { group: g, key, request, restoring: false }.apply_in(world);
                None
            }
            Self::Delivered(path) => {
                request::release_in(world, path);
                None
            }
            Self::Poll { previous } => {
                let from = if let Some((key, path)) = previous {
                    request::release_in(world, path);
                    Excluded(key)
                } else {
                    Unbounded
                };
                let key = group_in(world, g).requests.range((from, Unbounded)).find_map(|(&key, r)| {
                    r.path
                        .is_some_and(|path| request::get_in(world, path).expect("live path request").r.done)
                        .then_some(key)
                })?;
                Some((key, TakeRequest(g, key).apply_in(world)?))
            }
        }
    }
}

/// `MoveAlongFoundPaths()`: release the delivered reference before
/// examining the next request in the live map.
pub fn move_along_found_paths<H: GroupHost>(h: &mut H, g: GroupId, sim_world: &mut crate::World) {
    let mut previous = None;
    while let Some(delivery) = h.prepare_path(g, PathWork::Poll { previous }, None, sim_world) {
        previous = Some((delivery.key, delivery.path));
        delivery.deliver(h, sim_world);
    }
}

/// Clusters are fixed after the goal callback. Resolve the next start
/// tile only after installing a queued reply or releasing a delivered one.
#[derive(Default)]
pub struct ClusterBatch {
    remaining: Vec<Cluster>,
    next: Option<ClusterRequest>,
}

type PathStart = std::ops::ControlFlow<([f32; 3], ClusterBatch), (PathTarget, Option<Vec<UnitHandle>>)>;

impl ClusterBatch {
    /// Keep the original member order across a goal callback, then sample
    /// the first cluster from the same records as the refreshed tiles.
    fn start(
        world: &World,
        records: &impl GroupRecords,
        g: GroupId,
        subset: Option<&[UnitHandle]>,
        resolved: Option<&([f32; 3], Option<Vec<UnitHandle>>)>,
    ) -> PathStart {
        use std::ops::ControlFlow::{Break, Continue};
        let (location, members) = if let Some((location, all)) = resolved {
            (*location, subset.or(all.as_deref()).expect("path request members"))
        } else {
            let group = group_in(world, g);
            let goal = super::goal_obj::GoalLink::read(world, group.goal);
            let Some(location) = goal.stored_location() else {
                // Only dispatched goals can change the group. Preserve
                // the original order but sample tiles after dispatch.
                let target = PathTarget(goal.prepare(super::rust_goal::GoalAction::Location));
                return Continue((target, subset.is_none().then(|| group.units.clone())));
            };
            (location, subset.unwrap_or(&group.units))
        };
        let mut batch = ClusterBatch { remaining: clusters_in(records, members, 10, true), next: None };
        batch.advance(world, records, g);
        Break((location, batch))
    }

    fn advance(&mut self, world: &World, records: &impl GroupRecords, g: GroupId) {
        self.next = self.remaining.pop().map(|cluster| ClusterRequest::prepare(world, records, g, &cluster));
    }
}

pub(super) fn next_path(
    world: &World,
    records: &impl GroupRecords,
    g: GroupId,
    ready: Option<(i64, PathRequest)>,
    batch: Option<&mut ClusterBatch>,
) -> Option<PathDelivery> {
    if let Some((key, request)) = ready {
        return Some(PathDelivery::plan(world, records, g, key, request));
    }
    if let Some(batch) = batch {
        batch.advance(world, records, g);
    }
    None
}

/// Re-read the cluster's first unit and player after any preceding path
/// callbacks. The cluster IDs are submitted in reverse member order.
pub struct ClusterRequest {
    player: u32,
    from: (i64, i64),
    ids: Vec<i32>,
    flags: [u8; 17],
}

impl ClusterRequest {
    pub(super) fn prepare(world: &World, records: &impl GroupRecords, g: GroupId, cluster: &Cluster) -> Self {
        let (&first, tail) = cluster.units.split_first().expect("non-empty path cluster");
        let start = records.snapshot(first);
        let mut ids = Vec::with_capacity(cluster.units.len());
        ids.extend(tail.iter().rev().map(|&u| records.snapshot(u).id as i32));
        ids.push(start.id as i32);
        let player = records.player_id(group_in(world, g).player);
        Self { player, from: start.tile_or_far(), ids, flags: cluster.flags }
    }

    pub(super) fn call(&self, to: (i64, i64)) -> crate::astar::pm::PathCall {
        crate::astar::pm::PathCall::RequestPath {
            player: i64::from(self.player as i32),
            from: (self.from.0 as i32, self.from.1 as i32),
            to: (to.0 as i32, to.1 as i32),
            flags: request::EePathAsgFlags { player: 0, flags: self.flags.map(|b| b != 0) },
            kind: MachineType::LAND,
            revs: -1,
            modifier: None,
            unlimited: false,
        }
    }

    pub(super) fn reply(self, path: Option<PathRequestId>) -> PathWork {
        PathWork::Reply(PathRequest { path, unit_ids: self.ids, ..Default::default() })
    }

    fn submit(
        self,
        h: &mut impl GroupHost,
        g: GroupId,
        to: (i64, i64),
        batch: &mut ClusterBatch,
        sim_world: &mut crate::World,
    ) {
        if let Some(delivery) = h.request_cluster(g, self, to, batch, sim_world) {
            let path = delivery.path;
            delivery.deliver(h, sim_world);
            h.prepare_path(g, PathWork::Delivered(path), Some(batch), sim_world);
        }
    }
}

/// `EEGroup::MakeClusters(units, clusters, distance, square)` (from the last unit): land buildings by continent
/// (kind 3), flyers by continent (kind 2), the others into the latest cluster with the same terrain flags whose
/// bounds contain the tile or lie within the distance of it (kind 1, a new one else). The continents' and the
/// flyers' clusters follow, in continent order.
pub(super) fn clusters_in(
    records: &impl GroupRecords,
    units: &[UnitHandle],
    distance: i64,
    square: bool,
) -> Vec<Cluster> {
    let distance = if square { distance.wrapping_mul(distance) } else { distance };
    let mut continents: BTreeMap<u16, Vec<UnitHandle>> = BTreeMap::new();
    let mut flyers: BTreeMap<u16, Vec<UnitHandle>> = BTreeMap::new();
    let mut out: Vec<Cluster> = Vec::new();
    for &unit in units.iter().rev() {
        let continent = records.continent_of(unit);
        let u = records.snapshot(unit);
        if u.land_building {
            continents.entry(continent).or_default().push(unit);
        } else if u.domains.has(Domains::AIR) {
            flyers.entry(continent).or_default().push(unit);
        } else {
            let flags = records.terrain_flags(unit);
            let (tx, ty) = u.tile_or_far();
            let mut new_cluster = true;
            for c in out.iter_mut().rev() {
                if c.flags != flags {
                    continue;
                }
                let mut near = !square || distance < 1;
                if !near {
                    let cx = (c.right.wrapping_sub(c.left)) / 2 + c.left;
                    let cy = (c.bottom.wrapping_sub(c.top)) / 2 + c.top;
                    let contained = tx >= c.left && tx <= c.right && ty >= c.top && ty <= c.bottom;
                    if contained || square_distance((cx, cy), (tx, ty)) <= distance {
                        near = true;
                    } else {
                        let corner = closest_corner(c, (tx, ty));
                        near = square_distance((tx, ty), corner) <= distance;
                    }
                }
                if !near {
                    continue;
                }
                new_cluster = false;
                c.units.push(unit);
                c.left = c.left.min(tx);
                c.right = c.right.max(tx);
                c.top = c.top.min(ty);
                c.bottom = c.bottom.max(ty);
                break;
            }
            if new_cluster {
                out.push(Cluster {
                    units: vec![unit],
                    flags,
                    kind: 1,
                    bottom: ty,
                    left: tx,
                    right: tx,
                    top: ty,
                    continent: 0,
                });
            }
        }
    }
    for (continent, units) in continents {
        out.push(Cluster { units, kind: 3, continent, ..Default::default() });
    }
    for (continent, units) in flyers {
        out.push(Cluster { units, kind: 2, continent, ..Default::default() });
    }
    out
}

/// `U2DPoint<long>::DistanceToSquared`.
fn square_distance(a: (i64, i64), b: (i64, i64)) -> i64 {
    let dx = a.0.wrapping_sub(b.0);
    let dy = a.1.wrapping_sub(b.1);
    dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy))
}

/// `U2DRectangle<long>::GetClosestCorner(point)`: top left, bottom left, top right, bottom right; the first on ties
/// (the distances as `DistanceToSquaredF`: the x part converted, then the y part added as a float).
fn closest_corner(c: &Cluster, p: (i64, i64)) -> (i64, i64) {
    let distance = |q: (i64, i64)| -> f32 {
        let dx = p.0.wrapping_sub(q.0);
        let dy = p.1.wrapping_sub(q.1);
        dx.wrapping_mul(dx) as i32 as f32 + dy.wrapping_mul(dy) as i32 as f32
    };
    let mut closest = (c.left, c.top);
    let mut best = distance(closest);
    for corner in [(c.left, c.bottom), (c.right, c.top), (c.right, c.bottom)] {
        let d = distance(corner);
        if d < best {
            best = d;
            closest = corner;
        }
    }
    closest
}

/// `Load(major, minor, file)` (virtual): the formation kind (8 keeps it) and the unit ids (`RepairPointers` makes
/// them units); a selection then its saved group's index. The first read error.
pub(super) fn load<F: SaveIo + ?Sized>(world: &mut World, g: GroupId, file: &mut F) -> i32 {
    let mut kind: u32 = NO_FORMATION;
    file.read_ulong(&mut kind);
    if let Some(kind) = FormationKind::from_id(kind) {
        GroupSetup::Assign { group: g, source: FormationSource::New(kind) }.apply_in(world);
    }
    let mut count: u32 = 0;
    let mut result = file.read_ulong(&mut count);
    if result == OK {
        let mut i: u32 = 0;
        while i < count && result == OK {
            let mut id: u32 = 0;
            result = file.read_ulong(&mut id);
            // A short read still stores the partially decoded member.
            live_group(world, g).saved_units.push(id);
            i += 1;
        }
    }
    if group_in(world, g).kind != GroupKind::Selected || result != OK {
        return result;
    }
    let mut index: u32 = 0;
    result = file.read_ulong(&mut index);
    SelectionChange { group: g, saved: Some(HotKeyLink::Slot(index as i32)), stamp: false }.apply_in(world);
    result
}

fn formation_number(kind: Option<FormationKind>) -> u32 {
    kind.map_or(NO_FORMATION, |kind| kind as u32)
}

/// `Save(major, minor, file)` (virtual): the formation kind (8 for none), the unit count and ids; a selection then
/// its saved group's index (the last hot-key slot holding it, -1 for none). The first write error.
pub(super) fn save<F: SaveIo + ?Sized>(world: &World, records: &impl GroupRecords, g: GroupId, file: &mut F) -> i32 {
    let group = group_in(world, g);
    let kind = group.formation.map(|formation| formations::formation_fields_in(world, formation).kind);
    let mut result = file.write_ulong(formation_number(kind));
    if result == OK {
        result = file.write_ulong(group.units.len() as u32);
    }
    for &unit in &group.units {
        if result != OK {
            return result;
        }
        result = file.write_ulong(records.snapshot(unit).id as u32);
    }
    if group.kind == GroupKind::Selected && result == OK {
        let index = records.player_group_slots(group.player).saved_index(group.saved_group);
        result = file.write_ulong(index);
    }
    result
}

/// `RepairPointers(major, minor)` (virtual): the loaded ids back to units (its kind's Add; the ids no unit has
/// dropped); a selection then its saved group from its index (-1: none) and its outlines. 0.
pub(super) fn repair_pointers(h: &mut impl GroupHost, source: GroupSource, sim_world: &mut crate::World) -> i32 {
    h.add_members(source, MemberBatch::Restore, sim_world);
    OK
}

fn keep_member(kind: GroupKind, player: Option<PlayerHandle>, u: &GroupUnit) -> bool {
    match kind {
        GroupKind::Saved => u.valid && u.hit_points > 0 && u.player == player,
        GroupKind::Selected => {
            u.valid
                || u.has_tile
                || (u.category.is_some()
                    && Role::Airplane.is_of(u.set_roles, u.unit_type, u.category)
                    && u.container.is_some())
        }
        GroupKind::Active => u.valid && u.hit_points > 0,
    }
}

/// Next action after inspecting the current membership. Never carry a
/// borrowed group or unit across one of these callbacks.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Validation {
    Remove { index: usize, unit: UnitHandle, refresh: Option<i32> },
    Move { selection: bool },
    ShowSelection,
    Finish,
}

impl Validation {
    fn removal(kind: GroupKind, slot: i32, (index, unit): (usize, UnitHandle)) -> Self {
        Self::Remove { index, unit, refresh: (kind == GroupKind::Saved && index == 0).then_some(slot) }
    }

    pub(super) fn after_members(group: &Group) -> Option<Self> {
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
pub(super) struct GroupValidation {
    fixed: std::iter::Flatten<std::array::IntoIter<Option<GroupId>, FIXED_GROUPS>>,
    running: std::vec::IntoIter<GroupId>,
    retry: Option<(GroupId, usize)>,
    button: Option<i32>,
    moved: Option<GroupId>,
}

pub(super) enum GroupAction {
    Remove { group: GroupId, unit: UnitHandle },
    Move(GroupId),
    Finish { group: GroupId, goal: Option<GoalId> },
    Button(i32),
}

impl GroupAction {
    pub(super) fn deliver(self, host: &mut impl GroupHost, sim_world: &mut crate::World) {
        match self {
            Self::Remove { group, unit } => remove_unit(host, group, unit, sim_world),
            Self::Move(group) => move_along_found_paths(host, group, sim_world),
            Self::Finish { group, goal } => host.end_order(group, OrderEnd::Validated(goal), sim_world),
            Self::Button(index) => host.post_saved_group(index, sim_world),
        }
    }
}

impl GroupValidation {
    pub(super) fn begin(records: &impl GroupRecords, player: PlayerHandle) -> Self {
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
    pub(super) fn single(group: GroupId) -> Self {
        let fixed = [None; FIXED_GROUPS].into_iter().flatten();
        Self { fixed, running: vec![group].into_iter(), retry: None, button: None, moved: None }
    }

    pub(super) fn advance(&mut self, world: &mut World) -> Option<GroupAction> {
        if let Some(group) = self.moved.take() {
            if !members(world, group).is_empty() {
                super::group_host::refresh_outlines_in(world, group, None);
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
                Validation::ShowSelection => super::group_host::refresh_outlines_in(world, group, None),
                Validation::Finish => return Some(GroupAction::Finish { group, goal: gr.goal }),
            }
        }
    }
}

// ---- the hot-key group (EESavedGroup)

/// `EESavedGroup::Assign(selection)` (`EEGroup::Assign`): the sorted selection's units, the button refreshed, and the
/// selection's saved group this one.
pub fn assign<H: GroupHost>(h: &mut H, g: GroupId, selection: GroupId, sim_world: &mut crate::World) {
    #[cfg(test)]
    sort_units(h, selection, sim_world);
    copy_members(h, g, selection, CopyEnd::Assign, sim_world);
    set_saved_group_in(h, selection, HotKeyLink::Group(g), sim_world);
}

// ---- the selection (EESelectedGroup)

struct SelectionChange {
    group: GroupId,
    saved: Option<HotKeyLink>,
    stamp: bool,
}

impl PlayerMutation for SelectionChange {
    type Output = ();
    fn apply_in(self, world: &mut World) {
        let time = self.stamp.then(|| world.shared.clock.presentation_ms() as i32);
        let Some(gr) = world.groups_mut().get_mut(self.group) else { return };
        if let Some(saved) = self.saved {
            gr.saved_group = saved;
        }
        if let Some(time) = time {
            gr.change_time = time;
        }
    }
}

#[derive(Clone, Copy)]
pub enum MemberOrder {
    Selection,
    Active { by_speed: bool },
}

impl MemberOrder {
    pub(super) fn prepare(self, world: &World, records: &impl GroupRecords, g: GroupId) -> Option<Vec<UnitHandle>> {
        let group = group_in(world, g);
        match self {
            Self::Selection if !group.needs_sort => return None,
            Self::Active { by_speed: false } => return None,
            _ => {}
        }
        let mut keyed = group.units.iter().map(|&u| (u, records.snapshot(u))).collect::<Vec<_>>();
        match self {
            Self::Selection => msvc_sort::sort_by(&mut keyed, |a, b| selection_less(&a.1, &b.1)),
            Self::Active { .. } => msvc_sort::sort_by(&mut keyed, |a, b| velocity_less(&a.1, &b.1)),
        }
        Some(keyed.into_iter().map(|(unit, _)| unit).collect())
    }

    pub(super) fn publish(self, world: &mut World, g: GroupId, sorted: Option<Vec<UnitHandle>>) {
        if let Self::Active { .. } = self {
            update_group_speeds(world, g);
        }
        if let Some(units) = sorted {
            let gr = live_group(world, g);
            gr.units = units;
            if let Self::Selection = self {
                gr.needs_sort = false;
            }
        }
    }
}

/// `CopySelection(other)`: its units, sort flag and saved group; the time stamped.
pub fn copy_selection<H: GroupHost>(h: &mut H, g: GroupId, other: GroupId, sim_world: &mut crate::World) {
    h.transfer_selection(SelectionSource::Groups { target: g, source: other }, sim_world);
}

/// The viewed unit belongs to the player at the start of the copy. Keep
/// its handle for the network selection even when releasing the old group
/// changes the player's current view.
pub fn copy_player_selection(
    h: &mut impl GroupHost,
    player: PlayerHandle,
    sim_world: &mut crate::World,
) -> Option<UnitHandle> {
    h.transfer_selection(SelectionSource::Player(player), sim_world)
}

/// `SelectSavedGroup(group, remember)`: the saved group's units; the group remembered when asked; the time stamped.
pub fn select_saved_group<H: GroupHost>(
    h: &mut H,
    g: GroupId,
    group: GroupId,
    remember: bool,
    sim_world: &mut crate::World,
) {
    copy_members(h, g, group, CopyEnd::Select { remember }, sim_world);
}

/// `SortUnits()`: sorted by `EESGUnitSorter` (MSVC's `std::sort`) when a change asked for it.
#[cfg(test)]
pub fn sort_units<H: GroupHost>(h: &mut H, g: GroupId, sim_world: &mut crate::World) {
    h.order_members(g, MemberOrder::Selection, sim_world);
}

/// `EESGUnitSorter::Compare`: same class healthy before wounded (10% or less of the hit points), then by id; else
/// shorter range first, then (both ranged) smaller scale, then unit type; else stronger attack, then unit type.
pub fn selection_less(a: &GroupUnit, b: &GroupUnit) -> bool {
    let second_health = b.hit_points as i32 as f32 / b.max_hit_points as i32 as f32;
    let first_health = a.hit_points as i32 as f32 / a.max_hit_points as i32 as f32;
    let first_wounded = first_health <= WOUNDED;
    let second_wounded = second_health <= WOUNDED;
    if a.class == b.class {
        if !first_wounded && second_wounded {
            true
        } else if first_wounded && !second_wounded {
            false
        } else {
            a.id < b.id
        }
    } else if a.range < b.range {
        true
    } else if a.range > b.range {
        false
    } else if !a.melee && !b.melee {
        if a.scale < b.scale {
            true
        } else if a.scale > b.scale {
            false
        } else {
            (a.unit_type) < (b.unit_type)
        }
    } else if a.attack > b.attack {
        true
    } else if a.attack < b.attack {
        false
    } else {
        (a.unit_type) < (b.unit_type)
    }
}

/// `EEAGIncreasingVelocityUnitSorter`: slower first; the same stats by fewer hit points.
pub fn velocity_less(a: &GroupUnit, b: &GroupUnit) -> bool {
    if a.stats == b.stats {
        a.hit_points < b.hit_points
    } else {
        a.max_velocity < b.max_velocity
    }
}

/// `ShowSelectionAreas()`: for the current player's selection, the area-effect range and continent of every built
/// building of the type of the selection's first built building (not an airport) with an area effect; else the
/// outlines cleared (once).
pub fn show_selection_areas<H: GroupHost>(h: &mut H, g: GroupId, sim_world: &mut crate::World) {
    h.refresh_outlines(g, SelectionRefresh::Show, sim_world);
}

#[derive(Clone, Copy)]
pub enum SelectionRefresh {
    Show,
    Restore,
    Added(UnitHandle),
    Removed { unit: UnitHandle, player: Option<PlayerHandle> },
    Cleared,
}

pub(super) fn saved_selection(world: &World, records: &impl GroupRecords, group: GroupId) -> Option<HotKeyLink> {
    let gr = group_in(world, group);
    if gr.kind != GroupKind::Selected {
        return None;
    }
    let slot = match gr.saved_group {
        HotKeyLink::Slot(-1) => return Some(HotKeyLink::None),
        HotKeyLink::Slot(slot) => slot,
        // The members just added forgot the loaded slot: the first one is read, as in the original.
        HotKeyLink::None => 0,
        HotKeyLink::Group(_) => return Some(gr.saved_group),
    };
    Some(records.saved_group_at(gr.player, i64::from(slot)).map_or(HotKeyLink::None, HotKeyLink::Group))
}

pub(super) fn stamp_membership_change(world: &mut World, group: GroupId) {
    SelectionChange { group, saved: Some(HotKeyLink::None), stamp: true }.apply_in(world);
}

struct RefreshSelection {
    group: GroupId,
    update: SelectionRefresh,
}

impl PlayerMutation for RefreshSelection {
    type Output = bool;
    fn apply_in(self, world: &mut World) -> Self::Output {
        self.update.apply_in(world, self.group)
    }
}

impl SelectionRefresh {
    fn apply_in(self, world: &mut World, group: GroupId) -> bool {
        if let Self::Restore = self {
            let Some(saved) = saved_selection(world, world, group) else { return false };
            live_group(world, group).saved_group = saved;
        }
        super::group_host::refresh_outlines_in(world, group, self.changed());
        self.stamp(world, group);
        if let Self::Removed { player, .. } = self {
            return owns_selection(world, player);
        }
        false
    }

    pub(super) fn changed(self) -> Option<UnitHandle> {
        match self {
            Self::Added(unit) | Self::Removed { unit, .. } => Some(unit),
            _ => None,
        }
    }
    // Removals still have to post to the interface before stamping.
    pub(super) fn stamp(self, world: &mut World, group: GroupId) {
        match self {
            Self::Added(_) => stamp_membership_change(world, group),
            Self::Cleared => SelectionChange { group, saved: None, stamp: true }.apply_in(world),
            _ => {}
        }
    }
}

pub(super) enum Outlines {
    Keep,
    Clear,
    Draw { areas: Vec<[i64; 4]>, continents: Vec<u16> },
}

/// The selected buildings, owned units and continent grid all belong to the
/// same world. Only the computed coordinates survive into the map edit.
pub(super) fn selection_outlines(
    world: &World,
    records: &impl GroupRecords,
    g: GroupId,
    changed: Option<UnitHandle>,
) -> Outlines {
    if changed.is_some_and(|unit| records.snapshot(unit).category != Some(EEUnitCategory::kUnitCategoryBuilding)) {
        return Outlines::Keep;
    }
    let Some((player, selected)) = records.current_selection() else { return Outlines::Keep };
    if Some(g) != selected {
        return Outlines::Keep;
    }
    let building = world.groups().get(selected).and_then(|group| {
        group.units.iter().find_map(|&unit| {
            let u = records.snapshot(unit);
            if u.category != Some(EEUnitCategory::kUnitCategoryBuilding)
                || !u.built
                || u.unit_type == known::unit::B_AIRPORT
            {
                return None;
            }
            let &template = u.ae_templates.iter().find(|&&t| t as i32 as u32 != 0)?;
            Some((u.unit_type, u.ae_scale, template))
        })
    });
    let Some((unit_type, scale, template)) = building else { return Outlines::Clear };
    let radius = scale * records.area_effect_radius(template);
    let mut areas = Vec::new();
    let mut continents = Vec::new();
    for other in records.player_units(player) {
        let info = records.snapshot(other);
        if info.unit_type != unit_type {
            continue;
        }
        let c = if info.complex == Some(other) { info } else { records.snapshot(info.complex) };
        if !c.built {
            continue;
        }
        let (x, y) = (c.location[0], c.location[1]);
        areas.push([
            um_floor(x - radius) as i64,
            um_floor(x + radius) as i64,
            um_floor(y - radius) as i64,
            um_floor(y + radius) as i64,
        ]);
        continents.push(if c.unit_type == known::unit::B_SPACE_DOCK {
            0
        } else {
            records.continent_at(um_floor(x) as i64, um_floor(y) as i64)
        });
    }
    Outlines::Draw { areas, continents }
}

/// `GetContinent()`: the continent most units are on (the lowest id on a tie).
pub(super) fn continent_in(world: &World, records: &impl GroupRecords, g: GroupId) -> u16 {
    let mut counts: BTreeMap<u16, u32> = BTreeMap::new();
    if let Some(group) = world.groups().get(g) {
        for &unit in &group.units {
            *counts.entry(records.continent_of(unit)).or_insert(0) += 1;
        }
    }
    let mut best: Option<(u16, u32)> = None;
    for (&k, &n) in &counts {
        if best.is_none_or(|(_, b)| n > b) {
            best = Some((k, n));
        }
    }
    best.map_or(0, |(k, _)| k)
}

// ---- the active group (EEActiveGroup)

fn admissible(unit: &GroupUnit) -> bool {
    unit.hit_points > 0 && unit.class.is_some() && unit.unit_type != known::unit::S10_NAVAL_MINE
}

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

pub(super) enum AdmissionDecision {
    Done,
    Wait(Departure),
    Append { join: bool },
}

impl Admission {
    pub(super) fn decide(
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

    pub(super) fn apply(self, world: &mut World, group: GroupId, unit: UnitHandle) -> Option<Departure> {
        let member = world.snapshot(unit);
        match self.decide(world, world, group, unit, &member) {
            AdmissionDecision::Wait(departure) => Some(departure),
            AdmissionDecision::Done => None,
            AdmissionDecision::Append { join } => {
                let mut step = super::step::UnitStep::for_tick(world, unit);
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

pub(super) fn finish_admission(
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
pub(super) enum AdmissionPass<'a> {
    Member { group: GroupId, unit: UnitHandle, phase: Admission },
    Command { group: GroupId, member: CommandMember },
    Split { groups: &'a mut super::ag::SplitGroups, unit: UnitHandle, route: super::ag::SplitRoute },
}

#[cfg(not(test))]
impl AdmissionPass<'_> {
    fn advance(self, world: &mut World) -> Option<(GroupId, UnitHandle, Departure)> {
        let (group, unit, phase) = match self {
            Self::Member { group, unit, phase } => (group, unit, phase),
            Self::Command { group, member } => {
                let unit = match member {
                    CommandMember::Live(id) => super::unit_queries::UnitQueries::order(id).resolve(world).handle,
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
    pub(super) fn run(mut self, h: &mut impl GroupHost, sim_world: &mut crate::World) {
        while let Some((group, unit, departure)) = h.world_owner().update_in(sim_world, |world| self.advance(world)) {
            self = Self::Member { group, unit, phase: departure.complete(h, unit, sim_world) };
        }
    }
}

/// Boarding uses the live unit directly. A group order for a building
/// part admits the complex unit linked from the saved selection record.
#[cfg(not(test))]
pub(super) enum CommandMember {
    Live(u32),
    Linked(u32),
}

#[cfg(not(test))]
impl CommandMember {
    pub(super) fn join(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        group: GroupId,
        sim_world: &mut crate::World,
    ) {
        AdmissionPass::Command { group, member: self }
            .run(&mut super::group_host::GameGroups::for_owner(owner), sim_world);
    }
}

/// A split always creates an active group, even for an ineligible first
/// member. Only a prior group release needs to leave the arena.
pub(super) fn join_split(
    world: &mut World,
    (parent, split): (GroupId, Option<GroupId>),
    unit: UnitHandle,
) -> (GroupId, Option<Departure>) {
    let group = split.unwrap_or_else(|| new_split_group(world, parent));
    (group, Admission::Check { remove_old: false }.apply(world, group, unit))
}

/// `EEPlayer::GetActiveGroupOf(unit)`: the running group holding the unit (from the last), else the pending one.
pub(super) fn active_group_in(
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
    pub(super) fn goal(self, world: &World, group: GroupId) -> Option<GoalId> {
        match self {
            Self::Validated(goal) => goal,
            Self::Install { .. } => unreachable!("install does not delete the new goal"),
            Self::Clear | Self::Finish | Self::FinishPending(_) => group_in(world, group).goal,
        }
    }

    /// Leave the old goal base and group link visible through its destructor.
    /// Resume by deallocating that exact generation, even after a replacement.
    pub(super) fn retire(
        self,
        world: &mut World,
        group: GroupId,
        released: Option<GoalId>,
    ) -> Option<super::goal_obj::PendingDelete> {
        if let Self::Install { goal, queued, action } = self {
            install_goal::<super::group_host::GameGroups<'_>>(world, group, goal, queued, action);
            return None;
        }
        if let Some(goal) = released {
            super::goal_obj::dealloc_in(world, goal);
        } else {
            if let Self::FinishPending(player) = self {
                group_lists_mut(world, player).pending.push(group);
            }
            let goal = self.goal(world, group);
            if let Some(pending) = super::goal_obj::PendingDelete::prepare(world, goal) {
                return Some(pending);
            }
        }
        if let Some(player) = self.publish(world, group) {
            group_lists_mut(world, player).finished.push(group);
        }
        None
    }

    pub(super) fn publish(self, world: &mut World, group: GroupId) -> Option<PlayerHandle> {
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
pub(super) fn finish_in(world: &mut World, group: GroupId) -> Option<PlayerHandle> {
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
    group: GroupId,
    pub(super) selection: GroupId,
    count: usize,
    pub(super) sort: bool,
    slot: i64,
}

impl Fill {
    fn prepare_in(&self, world: &mut World) -> crate::units::ffi::SelectedMembers {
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

    pub(super) fn begin(&self, world: &mut World) {
        GroupSetup::Fill { group: self.group, selection: self.selection }.apply_in(world);
    }
    pub(super) fn candidates(&self, world: &World, records: &impl GroupRecords) -> crate::units::ffi::SelectedMembers {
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
pub(super) fn form_group(
    h: &mut super::group_host::GameGroups<'_>,
    player: PlayerHandle,
    selection: GroupId,
    formation: super::host::Formation,
    sim_world: &mut crate::World,
) -> Option<(GroupId, Option<UnitHandle>)> {
    use super::host::{Formation, GroupTransfer};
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
                super::unit_queries::UnitQueries::order(target).resolve(world).handle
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

/// Prepare the goal and, for RequestAllPaths, the original group order
/// before invoking GetGoalLocation. The call may mutate the group.
pub struct PathTarget(pub(super) super::goal_obj::GoalCall);

fn start_paths(
    h: &mut impl GroupHost,
    g: GroupId,
    subset: Option<&[UnitHandle]>,
    sim_world: &mut crate::World,
) -> bool {
    use std::ops::ControlFlow::{Break, Continue};
    let mut resolved: Option<([f32; 3], Option<Vec<UnitHandle>>)> = None;
    let (location, mut batch) = loop {
        let request = ClusterBatch::start(sim_world, h.records(sim_world), g, subset, resolved.as_ref());
        match request {
            Continue((target, all)) => resolved = Some((h.goal_location(target, sim_world), all)),
            Break(ready) => break ready,
        }
    };
    let to = (um_floor(location[0]) as i64, um_floor(location[1]) as i64);
    let started = batch.next.is_some();
    while let Some(next) = batch.next.take() {
        next.submit(h, g, to, &mut batch, sim_world);
    }
    started
}

/// `RequestPaths(units)`: request paths in reverse cluster order.
pub fn request_paths<H: GroupHost>(h: &mut H, g: GroupId, units: &[UnitHandle], sim_world: &mut crate::World) -> bool {
    start_paths(h, g, Some(units), sim_world)
}

/// `RequestAllPaths()`.
pub fn request_all_paths<H: GroupHost>(h: &mut H, g: GroupId, sim_world: &mut crate::World) {
    start_paths(h, g, None, sim_world);
}

/// `KeepNonCitizens()` (0), `KeepGroundAttackers()` (1), `KeepCitizens()` (2): the units failing the store's test
/// removed.
pub fn keep<H: GroupHost>(h: &mut H, g: GroupId, test: u32, sim_world: &mut crate::World) {
    // Scan each retained run together. Removing a unit can post events and
    // release references, so resume at that index in the resulting group.
    let mut start = 0;
    while let Some(index) = h.remove_member(g, RemovalSource::Filter { test, start }, sim_world) {
        start = index;
    }
}

/// Freeze the original group order. A build-target destructor can change
/// membership or remove the builder. Resume only the same generation,
/// leaving any new builder's queue alone.
pub(super) struct ResetPaths {
    builders: std::vec::IntoIter<UnitHandle>,
    suspended: Option<crate::ids::UnitId>,
}

impl ResetPaths {
    pub(super) fn begin(world: &World, group: GroupId) -> Self {
        Self { builders: units(world, group).into_iter(), suspended: None }
    }

    pub(super) fn advance(&mut self, world: &mut World) -> Option<super::cu_records::FinalRelease> {
        use super::{cu_world::BuildQueueStep, step::UnitStep};
        loop {
            let (builder, phase) = match self.suspended.take() {
                Some(id) => (UnitStep::retained(world, id), BuildQueueStep::RemoveFront),
                None => {
                    let handle = self.builders.next()?;
                    (UnitStep::for_tick(world, handle), BuildQueueStep::Start)
                }
            };
            let key = builder.key;
            if let Some(last) = builder.drain_targets(phase) {
                self.suspended = key;
                return Some(last);
            }
        }
    }
}

struct Reservation {
    group: GroupId,
    id: u32,
    location: [f32; 3],
}

impl PlayerMutation for Reservation {
    type Output = ();
    fn apply_in(self, world: &mut World) {
        live_group(world, self.group).destinations.insert(self.id, self.location);
    }
}

impl<'w> super::step::UnitStep<'w> {
    /// Return the same world borrow for any goal writes that follow the reservation.
    pub(crate) fn reserve_destination(self, location: [f32; 3]) -> &'w mut World {
        let Some(group) = self.key.and_then(|key| self.world.units().get(key)).and_then(|u| u.complex.active_group)
        else {
            return self.world;
        };
        Reservation { group, id: self.id, location }.apply_in(self.world);
        self.world
    }
}

/// `TellGroup(unit, location)`: the unit's reserved destination.
pub(super) fn tell_group(world: &mut World, g: GroupId, id: u32, location: [f32; 3]) {
    Reservation { group: g, id, location }.apply_in(world);
}

/// The reserved destinations in id order (`mDestinations`).
pub fn destinations(world: &World, g: GroupId) -> Vec<(u32, [f32; 3])> {
    let gr = group_in(world, g);
    gr.destinations.iter().map(|(&k, &p)| (k, p)).collect()
}

/// Transfer the rebuilt path to its waiting group, or remove a failed
/// request. Only destruction of the group's final reference can reenter.
pub(crate) fn path_resolved(
    world: &mut World,
    g: GroupId,
    key: i64,
    request: Option<PathRequestId>,
) -> Option<RestorePause> {
    let requests = &mut live_group(world, g).requests;
    let release = if request.is_none() {
        requests.remove(&key).and_then(|old| old.path)
    } else if let Some(old) = requests.get_mut(&key) {
        std::mem::replace(&mut old.path, request)
    } else {
        request
    };
    request::release_in(world, release);
    ReleaseGroup(g).begin(world).map(RestorePause::Destroy)
}

// ---- the active groups in a saved game (save 0.279, EESaveHasActiveGroups)

/// A path request as the saved game holds it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SavedRequest {
    pub key: i32,
    pub unit_ids: Vec<i32>,
    pub flags_player: i32,
    pub flags: [bool; 17],
    pub l30: i32,
    pub request: crate::astar::pm::RequestRecord,
}

/// An active group as the saved game holds it (every member but its goal, which only the command that made the
/// group reads).
#[derive(Clone, Debug, PartialEq)]
pub struct SavedGroup {
    /// the id, whether the unit's `active_group` is this group
    pub units: Vec<(i32, bool)>,
    pub formation: Option<SavedFormation>,
    pub type_counts: Vec<(ClassId, i32)>,
    pub kind_flags: UnitKinds,
    pub action: EEUnitActionID,
    pub destinations: Vec<(u32, [f32; 3])>,
    pub u48: Vec<[f32; 3]>,
    pub u58: Vec<[f32; 3]>,
    pub values: [f32; 17],
    pub flags: [bool; 4],
    pub requests: Vec<SavedRequest>,
}

impl Default for SavedGroup {
    fn default() -> Self {
        SavedGroup {
            units: Vec::new(),
            formation: None,
            type_counts: Vec::new(),
            kind_flags: UnitKinds::NONE,
            action: EEUnitActionID::kActionInvalid,
            destinations: Vec::new(),
            u48: Vec::new(),
            u58: Vec::new(),
            values: [0.0; 17],
            flags: [false; 4],
            requests: Vec::new(),
        }
    }
}

/// The saved game's path requests (`EESaveAutoPathRequest`, `EELoadAutoPathRequest`).
pub trait SavedPaths {
    #[cfg(test)]
    fn before_group(&mut self, _world: &mut crate::World) {}
    fn save_path(&mut self, path: &crate::astar::pm::RequestRecord);
    fn load_path(&mut self) -> Result<crate::astar::pm::RequestRecord, i32>;
}

fn write_point<F: SaveIo + ?Sized>(file: &mut F, p: &[f32; 3]) {
    for &v in p {
        file.write_float(v);
    }
}

fn read_point<F: SaveIo + ?Sized>(file: &mut F, p: &mut [f32; 3]) -> i32 {
    let mut result = file.read_float(&mut p[0]);
    if result == OK {
        result = file.read_float(&mut p[1]);
    }
    if result == OK {
        result = file.read_float(&mut p[2]);
    }
    result
}

/// A single group is frozen before any file or path callbacks.
struct ActiveSave {
    units: Vec<(i32, bool)>,
    formation: Option<SavedFormation>,
    counts: Vec<(ClassId, i64)>,
    kind_flags: UnitKinds,
    fields: EeUnitsActiveGroupFields,
    u48: Vec<[f32; 3]>,
    u58: Vec<[f32; 3]>,
    destinations: Vec<(u32, [f32; 3])>,
    requests: Vec<(i64, PathRequest, crate::astar::pm::RequestRecord)>,
}

impl ActiveSave {
    fn read(world: &World, records: &impl GroupRecords, g: GroupId) -> Self {
        let gr = group_in(world, g);
        let units = gr
            .units
            .iter()
            .map(|&unit| {
                let info = records.snapshot(unit);
                (info.id as i32, info.active_group == Some(g))
            })
            .collect();
        let formation = gr.formation.map(|formation| {
            let f = formations::formation_fields_in(world, formation);
            let mut orientation = [0.0; 16];
            orientation.copy_from_slice(f.orientation.as_flattened());
            SavedFormation { kind: Some(f.kind), orientation, center: f.center, heading: f.heading, b5c: f.b5c }
        });
        let requests = gr
            .requests
            .iter()
            .filter_map(|(&key, r)| {
                let path = request::get_in(world, r.path?).expect("live path request");
                Some((key, r.clone(), path.record()))
            })
            .collect();
        ActiveSave {
            units,
            formation,
            counts: type_counts(world, g),
            kind_flags: gr.kind_flags,
            fields: gr.fields,
            u48: gr.u48.clone(),
            u58: gr.u58.clone(),
            destinations: destinations(world, g),
            requests,
        }
    }

    fn write<F: SaveIo + SavedPaths + ?Sized>(self, file: &mut F) {
        file.write_ulong(self.units.len() as u32);
        for (id, member) in self.units {
            file.write_long(id);
            file.write_bool(member);
        }
        file.write_ulong(formation_number(self.formation.and_then(|f| f.kind)));
        if let Some(s) = self.formation {
            for &v in &s.orientation {
                file.write_float(v);
            }
            write_point(file, &s.center);
            file.write_float(s.heading);
            file.write_bool(s.b5c);
        }
        let counts = self.counts;
        file.write_ulong(counts.len() as u32);
        for (k, v) in counts {
            file.write_long(k.raw().into());
            file.write_long(v as i32);
        }
        let f = self.fields;
        file.write_long(self.kind_flags.bits() as i32);
        file.write_long(f.action as i32);
        let destinations = self.destinations;
        file.write_ulong(destinations.len() as u32);
        for (id, p) in &destinations {
            file.write_ulong(*id);
            write_point(file, p);
        }
        for list in [self.u48, self.u58] {
            file.write_ulong(list.len() as u32);
            for p in &list {
                write_point(file, p);
            }
        }
        for v in f.values() {
            file.write_float(v);
        }
        file.write_bool(f.is_finished);
        file.write_bool(f.is_queued);
        file.write_bool(f.moves_together);
        file.write_bool(f.is_special_attack);
        file.write_ulong(self.requests.len() as u32);
        for (key, r, path) in &self.requests {
            file.write_long(*key as i32);
            file.write_ulong(r.unit_ids.len() as u32);
            for &id in &r.unit_ids {
                file.write_long(id);
            }
            file.write_long(r.flags_player);
            for &b in &r.flags {
                file.write_bool(b != 0);
            }
            file.write_long(r.l30);
            file.save_path(path);
        }
    }
}

/// One active group from the saved game (`EELoadActiveGroup`): the first read error.
pub fn load_active<F: SaveIo + SavedPaths + ?Sized>(file: &mut F, g: &mut SavedGroup) -> i32 {
    let mut count: u32 = 0;
    let mut result = file.read_ulong(&mut count);
    let mut i = 0;
    while i < count && result == OK {
        let mut id: i32 = 0;
        let mut member = false;
        result = file.read_long(&mut id);
        if result == OK {
            result = file.read_bool(&mut member);
        }
        g.units.push((id, member));
        i += 1;
    }
    let mut kind = NO_FORMATION;
    if result == OK {
        result = file.read_ulong(&mut kind);
    }
    if result == OK && kind != NO_FORMATION {
        let kind = FormationKind::from_id(kind);
        let formation = g.formation.insert(SavedFormation { kind, b5c: true, ..Default::default() });
        let mut f = 0;
        while f < 16 && result == OK {
            result = file.read_float(&mut formation.orientation[f]);
            f += 1;
        }
        if result == OK {
            result = read_point(file, &mut formation.center);
        }
        if result == OK {
            result = file.read_float(&mut formation.heading);
        }
        if result == OK {
            result = file.read_bool(&mut formation.b5c);
        }
    }
    if result == OK {
        result = file.read_ulong(&mut count);
    }
    let mut i = 0;
    while i < count && result == OK {
        let (mut k, mut v): (i32, i32) = (0, 0);
        result = file.read_long(&mut k);
        if result == OK {
            result = file.read_long(&mut v);
        }
        // a count of a number that names no type counts nothing
        g.type_counts.extend(ClassId::from_record(k).map(|k| (k, v)));
        i += 1;
    }
    if result == OK {
        let mut kinds = 0;
        result = file.read_long(&mut kinds);
        g.kind_flags = UnitKinds::from_bits(kinds as u32);
    }
    if result == OK {
        let mut action = 0;
        result = file.read_long(&mut action);
        g.action = EEUnitActionID::from_id(action as u32).unwrap_or_default();
    }
    if result == OK {
        result = file.read_ulong(&mut count);
    }
    let mut i = 0;
    while i < count && result == OK {
        let mut id: u32 = 0;
        let mut p = [0.0f32; 3];
        result = file.read_ulong(&mut id);
        if result == OK {
            result = read_point(file, &mut p);
        }
        g.destinations.push((id as u32, p));
        i += 1;
    }
    for list in 0..2 {
        if result == OK {
            result = file.read_ulong(&mut count);
        }
        let mut i = 0;
        while i < count && result == OK {
            let mut p = [0.0f32; 3];
            result = read_point(file, &mut p);
            if list == 0 {
                g.u48.push(p);
            } else {
                g.u58.push(p);
            }
            i += 1;
        }
    }
    let mut v = 0;
    while v < 17 && result == OK {
        result = file.read_float(&mut g.values[v]);
        v += 1;
    }
    let mut f = 0;
    while f < 4 && result == OK {
        result = file.read_bool(&mut g.flags[f]);
        f += 1;
    }
    if result == OK {
        result = file.read_ulong(&mut count);
    }
    let mut i = 0;
    while i < count && result == OK {
        g.requests.push(SavedRequest::default());
        let r = g.requests.last_mut().expect("pushed");
        let mut ids: u32 = 0;
        result = file.read_long(&mut r.key);
        if result == OK {
            result = file.read_ulong(&mut ids);
        }
        let mut u = 0;
        while u < ids && result == OK {
            let mut id: i32 = 0;
            result = file.read_long(&mut id);
            r.unit_ids.push(id);
            u += 1;
        }
        if result == OK {
            result = file.read_long(&mut r.flags_player);
        }
        let mut f = 0;
        while f < 17 && result == OK {
            result = file.read_bool(&mut r.flags[f]);
            f += 1;
        }
        if result == OK {
            result = file.read_long(&mut r.l30);
        }
        if result == OK {
            match file.load_path() {
                Ok(request) => r.request = request,
                Err(error) => return error,
            }
        }
        i += 1;
    }
    result
}

/// The player slots are sampled on the first tick. Keep only saved data and
/// handles between edits, since releasing an old group or displacing a path
/// waiter can change the units and requests that follow.
pub(crate) struct GroupRestore {
    players: Option<Vec<Option<PlayerHandle>>>,
    lists: Vec<Vec<SavedGroup>>,
    list: usize,
    index: usize,
    phase: RestorePhase,
}

enum RestorePhase {
    Start,
    Members { group: GroupId, next: usize, rejoin: Option<UnitHandle> },
    Requests { group: GroupId, next: usize },
    Register { group: GroupId, next: usize, id: i64, key: i64 },
}

pub(crate) enum RestorePause {
    Destroy(ClearGroup),
    #[cfg(test)]
    Observe(request::Observer, Option<PathRequestId>),
}

impl RestorePause {
    pub(crate) fn run(self, owner: &dyn crate::world::game_hooks::GameWorld, sim_world: &mut crate::World) {
        match self {
            Self::Destroy(clear) => destroy(&mut super::group_host::GameGroups::for_owner(owner), clear, sim_world),
            #[cfg(test)]
            Self::Observe(observer, request) => observer(owner, request, sim_world),
        }
    }
}

impl GroupRestore {
    pub(crate) fn new(lists: Vec<Vec<SavedGroup>>) -> Box<Self> {
        Box::new(Self { players: None, lists, list: 0, index: 0, phase: RestorePhase::Start })
    }

    pub(crate) fn advance(&mut self, world: &mut World) -> Option<RestorePause> {
        let players = self.players.get_or_insert_with(|| world.world_players());
        while let Some(list) = self.lists.get_mut(self.list) {
            let Some(saved) = list.get_mut(self.index) else {
                self.list += 1;
                self.index = 0;
                continue;
            };
            let player = players.get(self.list / SAVED_LISTS.len()).copied().flatten();
            let Some(player) = player else {
                self.index += 1;
                continue;
            };
            match self.phase {
                RestorePhase::Start => {
                    self.phase =
                        RestorePhase::Members { group: new_active_group(world, Some(player)), next: 0, rejoin: None };
                }
                RestorePhase::Members { group, mut next, rejoin } => {
                    if let Some(unit) = rejoin {
                        super::step::UnitStep::for_tick(world, unit).change_membership(Membership::Join(group));
                    }
                    while let Some(&(id, linked)) = saved.units.get(next) {
                        next += 1;
                        let Some(unit) = world.complex_by_id(id as u32) else { continue };
                        let member = world.snapshot(unit);
                        let old = member.active_group;
                        let mut step = super::step::UnitStep::for_tick(world, unit);
                        if linked && old.is_none() {
                            step.change_membership(Membership::Join(group));
                        }
                        // Saved speeds and counts replace the initial ones after all members.
                        step.append_member(group, &member, Append::Plain);
                        if let Some(old) = old.filter(|&id| linked && id != group) {
                            if let Some(clear) = ReleaseGroup(old).begin(world) {
                                self.phase = RestorePhase::Members { group, next, rejoin: Some(unit) };
                                return Some(RestorePause::Destroy(clear));
                            }
                            super::step::UnitStep::for_tick(world, unit).change_membership(Membership::Join(group));
                        }
                    }
                    GroupSetup::Restore { group, saved }.apply_in(world);
                    self.phase = RestorePhase::Requests { group, next: 0 };
                }
                RestorePhase::Register { group, next, id, key } => {
                    // The original incoming group wins over any registration
                    // made during the displaced group's callback.
                    request::register(world, id, request::Attach::Group { group, key });
                    self.phase = RestorePhase::Requests { group, next };
                }
                RestorePhase::Requests { group, mut next } => {
                    while let Some(r) = saved.requests.get_mut(next) {
                        next += 1;
                        let key = i64::from(r.key);
                        let pending = (!r.request.r.done).then_some(i64::from(r.request.r.id));
                        let path = request::from_record_in(world, std::mem::take(&mut r.request));
                        let request = PathRequest {
                            path: Some(path),
                            unit_ids: std::mem::take(&mut r.unit_ids),
                            flags_player: r.flags_player,
                            flags: r.flags.map(u8::from),
                            l30: r.l30,
                        };
                        InstallRequest { group, key, request, restoring: true }.apply_in(world);
                        if let Some(id) = pending {
                            HoldGroup { group, finished: false }.apply_in(world);
                            if let Some(pause) =
                                request::displace(world, id).and_then(|previous| previous.resolve_in(world, None))
                            {
                                self.phase = RestorePhase::Register { group, next, id, key };
                                return Some(pause);
                            }
                            request::register(world, id, request::Attach::Group { group, key });
                        }
                    }
                    let kind = SAVED_LISTS[self.list % SAVED_LISTS.len()];
                    group_lists_mut(world, player).get_mut(kind).push(group);
                    self.index += 1;
                    self.phase = RestorePhase::Start;
                }
            }
        }
        None
    }
}

/// `EESaveActiveGroups`: per world player its running, then its pending active groups.
/// A file callback may edit the next list or group, so visit only the next
/// record while borrowed. Even an empty list has a count in the file.
pub fn save_all<H: GroupHost, F: SaveIo + SavedPaths + ?Sized>(h: &mut H, file: &mut F, sim_world: &mut crate::World) {
    enum Entry {
        Count(usize),
        Group(Box<ActiveSave>),
    }
    let mut slots: Option<std::vec::IntoIter<(Option<PlayerHandle>, GroupList)>> = None;
    let mut members = Vec::new().into_iter();
    while let Some(entry) = (|world: &crate::World| {
        let records = h.records(world);
        if let Some(g) = members.next() {
            return Some(Entry::Group(Box::new(ActiveSave::read(world, records, g))));
        }
        let Some(players) = &mut slots else {
            let players = records.world_players();
            let count = players.len();
            slots = Some(
                players
                    .into_iter()
                    .flat_map(|player| SAVED_LISTS.map(move |list| (player, list)))
                    .collect::<Vec<_>>()
                    .into_iter(),
            );
            return Some(Entry::Count(count));
        };
        let (player, list) = players.next()?;
        let groups: Vec<_> = player
            .into_iter()
            .flat_map(|player| records.player_groups(player, list))
            .copied()
            .filter(|&g| world.groups().get(g).is_some_and(|gr| gr.kind == GroupKind::Active))
            .collect();
        members = groups.into_iter();
        Some(Entry::Count(members.len()))
    })(sim_world)
    {
        match entry {
            Entry::Count(len) => {
                file.write_ulong(len as u32);
            }
            Entry::Group(group) => {
                #[cfg(test)]
                file.before_group(sim_world);
                group.write(file)
            }
        }
    }
}

/// Read running and pending lists without publishing any arena references.
/// Only groups with a live destination player install paths at restore.
pub fn load_all<F: SaveIo + SavedPaths + ?Sized>(file: &mut F) -> Result<Vec<Vec<SavedGroup>>, i32> {
    let mut lists: Vec<Vec<SavedGroup>> = Vec::new();
    let mut count: u32 = 0;
    let mut result = file.read_ulong(&mut count);
    let mut p: u32 = 0;
    while p < count.wrapping_mul(2) && result == OK {
        lists.push(Vec::new());
        let mut groups: u32 = 0;
        result = file.read_ulong(&mut groups);
        let mut i = 0;
        while i < groups && result == OK {
            let list = lists.last_mut().expect("pushed");
            list.push(SavedGroup::default());
            result = load_active(file, list.last_mut().expect("pushed"));
            i += 1;
        }
        p += 1;
    }
    if result != OK {
        return Err(result);
    }
    Ok(lists)
}

// ---- the player's groups (EEPlayer's destructor, Reset, Clear, RemovalsDone and tick)

/// The running list belongs to Reset and Clear as well as the destructor.
/// Only the destructor releases finished groups and selection slots.
#[derive(Clone, Copy)]
pub enum GroupTeardown {
    Running,
    Remaining,
}

pub(super) struct GroupRelease {
    groups: std::vec::IntoIter<GroupId>,
    after_clear: Option<GroupId>,
}

impl GroupTeardown {
    pub(super) fn begin(self, records: &impl GroupRecords, player: PlayerHandle) -> GroupRelease {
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
    pub(super) fn advance(&mut self, world: &mut World) -> Option<GroupCallback> {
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
pub(super) struct GroupRemovals {
    running: std::vec::IntoIter<GroupId>,
    finished: Option<std::vec::IntoIter<GroupId>>,
    resume: RemovalStep,
    callback: Option<GroupCallback>,
}

enum RemovalStep {
    Scan,
    Publish(GroupId),
    ReleaseFinished(GroupId),
    CheckRunning(GroupId),
    Erase(GroupId),
}

pub(super) enum GroupCallback {
    DeleteGoal(GoalId),
    Clear(ClearGroup),
    Destroy(ClearGroup),
}

pub(super) fn group_lists_mut(world: &mut World, player: PlayerHandle) -> &mut EeUnitsPlayerGroups {
    world.player_by_handle_mut(player).and_then(|pl| pl.group_lists.as_mut()).expect("live player group lists")
}

impl GroupRemovals {
    pub(super) fn begin(world: &World, player: PlayerHandle) -> Option<Box<Self>> {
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

    pub(super) fn advance(&mut self, world: &mut World, player: PlayerHandle) -> bool {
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

    pub(super) fn deliver(&mut self, host: &mut impl GroupHost, sim_world: &mut crate::World) {
        self.callback.take().expect("group removal callback").deliver(host, sim_world);
    }
}

impl GroupCallback {
    pub(super) fn deliver(self, host: &mut impl GroupHost, sim_world: &mut crate::World) {
        match self {
            GroupCallback::DeleteGoal(goal) => host.delete_goal(goal, sim_world),
            GroupCallback::Clear(clear) => clear.finish(host, sim_world),
            GroupCallback::Destroy(clear) => destroy(host, clear, sim_world),
        }
    }
}

// ---- the player's group lists (the groups lane, round 2: were EEPlayer's mRunningGroups, mPendingGroups and
// mFinishedGroups, `std::vector<EEGroup*>`)

/// Running and pending groups participate in the save stream. A finished
/// group remains alive until the removal pass at the end of the tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum GroupList {
    Running,
    Pending,
    Finished,
}

const SAVED_LISTS: [GroupList; 2] = [GroupList::Running, GroupList::Pending];

/// Lists keep the command order. The group bodies own the references.
#[derive(Debug, Default)]
pub struct EeUnitsPlayerGroups {
    pub running: Vec<GroupId>,
    pub pending: Vec<GroupId>,
    pub finished: Vec<GroupId>,
}
impl EeUnitsPlayerGroups {
    pub fn get(&self, list: GroupList) -> &[GroupId] {
        match list {
            GroupList::Running => &self.running,
            GroupList::Pending => &self.pending,
            GroupList::Finished => &self.finished,
        }
    }
    pub(super) fn get_mut(&mut self, list: GroupList) -> &mut Vec<GroupId> {
        match list {
            GroupList::Running => &mut self.running,
            GroupList::Pending => &mut self.pending,
            GroupList::Finished => &mut self.finished,
        }
    }
    /// Erase the first occurrence without disturbing the order of the rest.
    pub(super) fn erase_first(&mut self, list: GroupList, group: GroupId) {
        let entries = self.get_mut(list);
        if let Some(index) = entries.iter().position(|&g| g == group) {
            entries.remove(index);
        }
    }
    /// Pending references are still needed until `ReleasePendingUnits`.
    pub fn start_pending(&mut self) {
        self.running.extend_from_slice(&self.pending);
    }
}

enum NewGroup<'a> {
    Owned { player: Option<PlayerHandle>, kind: GroupKind, index: i32 },
    Detached(&'a [UnitHandle]),
}

impl PlayerMutation for NewGroup<'_> {
    type Output = GroupId;

    fn apply_in(self, world: &mut World) -> GroupId {
        let group = match self {
            Self::Owned { player, kind, index } => {
                let mut group = Group { player, kind, index, references: 1, ..Group::default() };
                if kind == GroupKind::Active {
                    group.fields.action = EEUnitActionID::kActionIdle;
                    group.fields.is_finished = false;
                    group.fields.is_queued = false;
                    group.fields.moves_together = false;
                    group.fields.is_special_attack = false;
                }
                group.formation = Some(formations::formation_new_in(world, FormationKind::ShortLine));
                group
            }
            Self::Detached(units) => {
                Group { kind: GroupKind::Saved, references: 1, units: units.to_vec(), ..Group::default() }
            }
        };
        let active = group.kind == GroupKind::Active;
        let id = world.groups_mut().alloc(group);
        if active {
            update_group_speeds(world, id);
        }
        id
    }
}

impl World {
    /// Install the two selections and hot keys required by the player tick
    /// when setting up a fresh roster without the game player constructor.
    pub fn initialize_player_groups(&mut self, slot: crate::ids::PlayerId) {
        let player = self.player_mut(slot).expect("installed player");
        player.group_lists.get_or_insert_with(Default::default);
        if player.objects.active_group.is_none() {
            let handle = player.handle();
            ResetGroups(handle).apply_in(self);
        }
    }
}

/// Selected and saved groups have no ComputeValues callback. Allocate them
/// in reset order and install all handles before releasing running groups.
pub(super) struct ResetGroups(pub PlayerHandle);

impl PlayerMutation for ResetGroups {
    type Output = PlayerGroupSlots;

    fn apply_in(self, world: &mut World) -> PlayerGroupSlots {
        let mut create = |kind, index| Some(NewGroup::Owned { player: Some(self.0), kind, index }.apply_in(world));
        let slots = PlayerGroupSlots {
            active: create(GroupKind::Selected, 0),
            selected: create(GroupKind::Selected, 0),
            hot_keys: std::array::from_fn(|i| create(GroupKind::Saved, i as i32 + 1)),
        };
        if let Some(owner) = world.player_by_handle_mut(self.0) {
            owner.objects.active_group = slots.active;
            owner.objects.selected_group = slots.selected;
            owner.objects.groups = slots.hot_keys;
        }
        slots
    }
}

#[test]
fn menu_and_network_formations_target_distinct_live_selections() {
    use super::player::PlayerQuery;
    let mut world = World::new();
    let player = world.register_unplaced_player(Box::new(crate::world::Player::new()));
    let slots = ResetGroups(player).apply_in(&mut world);
    let saved = slots.hot_keys[3];
    world.groups_mut().get_mut(slots.active.unwrap()).unwrap().saved_group = HotKeyLink::Group(saved.unwrap());
    let pending = formations::Formation::new(FormationKind::StaggeredLine);
    // The send may run the network order before the menu hands over its reference.
    GroupSetup::Order { player, order: FormationOrder::Network { kind: FormationKind::ShallowWedge, b5c: false } }
        .apply_in(&mut world);
    assert_eq!(SelectedFormation.read(&world, Some(player)), Some(FormationKind::ShortLine));
    let active = formation_of_in(&world, slots.active.unwrap());
    assert_eq!(formation_of_in(&world, saved.unwrap()), active);
    let fields = formations::formation_fields_in(&world, active);
    assert_eq!(fields.kind, FormationKind::ShallowWedge);
    assert!(!fields.b5c);
    GroupSetup::Order { player, order: FormationOrder::Menu(pending) }.apply_in(&mut world);
    assert_eq!(SelectedFormation.read(&world, Some(player)), Some(FormationKind::StaggeredLine));
    let pending = formation_of_in(&world, slots.selected.unwrap());
    assert_ne!(active, pending);
    assert!(formations::formation_fields_in(&world, pending).b5c);
    assert_eq!(formation_of_in(&world, slots.active.unwrap()), active);
    assert_eq!(formation_of_in(&world, saved.unwrap()), active);
}

#[test]
fn an_order_without_a_formation_keeps_the_group_s() {
    let mut world = World::new();
    let player = world.register_unplaced_player(Box::new(crate::world::Player::new()));
    let active = ResetGroups(player).apply_in(&mut world).active.unwrap();
    FormationOrder::Network { kind: FormationKind::ShallowWedge, b5c: true }.apply_in(&mut world, player);
    let formation = formation_of_in(&world, active);
    assert_eq!(formations::formation_fields_in(&world, formation).kind, FormationKind::ShallowWedge);
    for kind in [i32::MIN, -1, 8, i32::MAX] {
        FormationOrder::Network { kind, b5c: false }.apply_in(&mut world, player);
        assert_eq!(formation_of_in(&world, active), formation, "type {kind}");
    }
}

#[test]
fn reset_installs_two_selections_then_saved_groups_with_distinct_formations() {
    let mut world = World::new();
    let p = world.register_unplaced_player(Box::new(crate::world::Player::new()));
    let slots = ResetGroups(p).apply_in(&mut world);
    let objects = &world.player_by_handle(p).unwrap().objects;
    assert_eq!(objects.active_group, slots.active);
    assert_eq!(objects.selected_group, slots.selected);
    assert_eq!(objects.groups, slots.hot_keys);
    let mut seen = std::collections::BTreeSet::new();
    for (i, g) in [slots.active, slots.selected].into_iter().chain(slots.hot_keys).enumerate() {
        let group = world.groups().get(g.unwrap()).unwrap();
        assert_eq!(group.player, Some(p));
        assert_eq!(group.kind, if i < 2 { GroupKind::Selected } else { GroupKind::Saved });
        assert_eq!(group.index, i.saturating_sub(1) as i32);
        assert_eq!(group.references, 1);
        assert!(group.formation.is_some());
        assert!(seen.insert(group.formation));
    }
}

/// A plain group for GroupView tests. It owns no references.
pub fn detached(world: &mut World, units: &[UnitHandle]) -> GroupId {
    NewGroup::Detached(units).apply_in(world)
}

/// Release the arena slot once all group-owned references have been dropped.
pub fn free_detached(world: &mut World, g: GroupId) {
    RetireGroup::Release { group: g, formation: None }.apply_in(world);
}

#[test]
fn borrowed_members_keep_duplicates_and_reject_retired_handles() {
    let mut world = World::new();
    let [first, second, third] = [41, 42, 25].map(UnitHandle::fixture);
    let old = detached(&mut world, &[first, second, first]);
    assert_eq!(members(&world, old), &[first, second, first]);
    assert_eq!(member_at(&world, old, 1), Some(second));
    assert_eq!(member_at(&world, old, 3), None);
    free_detached(&mut world, old);
    let current = detached(&mut world, &[third]);
    assert!(members(&world, old).is_empty());
    assert_eq!(members(&world, current), &[third]);
    free_detached(&mut world, current);
}

#[test]
fn fixed_group_slots_keep_duplicates_and_save_the_last_matching_hot_key() {
    let id = |index| Some(GroupId::from_parts(index, 1));
    let mut slots = PlayerGroupSlots { active: id(5), selected: id(7), ..Default::default() };
    slots.hot_keys[2] = id(30);
    slots.hot_keys[19] = id(30);
    assert_eq!(slots.saved_index(HotKeyLink::Group(id(30).unwrap())), 19);
    assert_eq!(slots.saved_index(HotKeyLink::Group(id(7).unwrap())), u32::MAX);
    assert_eq!(slots.saved_index(HotKeyLink::None), u32::MAX);
    let order: Vec<_> = slots.in_order().collect();
    assert_eq!(order.len(), 22);
    assert_eq!(&order[..2], &[id(5), id(7)]);
    assert_eq!((order[4], order[21]), (id(30), id(30)));
}

#[test]
fn placement_tracks_each_member_and_keeps_the_virtual_position_separate() {
    use crate::units::kinds::ObjectKind;
    use crate::world::{unit::Unit, unit_class::UnitClass};
    let mut w = World::new();
    let f = formations::formation_new_in(&mut w, FormationKind::ShortLine);
    let id = crate::ids::ClassId::new(1);
    let mut class = UnitClass::new();
    class.fields.max_velocity = 0.75;
    class.fields.inner_collision_sphere = 0.125;
    class.fields.outer_collision_sphere = 0.25;
    w.unit_classes_mut().insert(id, class);
    let mut complex = Box::new(Unit::new(true));
    complex.rts.object_kind = ObjectKind::ComplexUnit;
    complex.unit.unit_class = Some(id);
    complex.physical_model.location.m[0][3] = 6.25;
    let (link, c) = w.units_mut().insert(complex, false);
    w.units_mut().get_mut(link).unwrap().unit.complex_unit = Some(link);
    let mut simple = Box::new(Unit::new(false));
    simple.rts.object_kind = ObjectKind::Unit;
    simple.rts.tile_xy = Some([3, 4]);
    simple.unit.unit_class = Some(id);
    simple.unit.complex_unit = Some(link);
    let (_, s) = w.units_mut().insert(simple, false);
    let g = w.groups_mut().alloc(Group { formation: f, units: [c, s, c].to_vec(), ..Default::default() });
    let layout = Arrange { group: g, center: [8., 9., 0.], facing: super::ag::FormationFacing::Current }
        .apply_in(&mut w)
        .unwrap();
    assert_eq!(layout.slots.len(), 3);
    assert_eq!(layout.members.iter().map(|m| m.unit).collect::<Vec<_>>(), [c, s, c]);
    assert_eq!(layout.members[0].position[0], 6.25);
    assert_eq!(layout.members[1].position, [3.5, 4.5, 0.0]);
    assert_eq!(layout.members[1].location[0], 6.25);
    assert_eq!(layout.members[2].max_velocity, 0.75);
    assert_eq!(layout.members[2].inner_sphere, 0.125);

    // Removing the original first member exposes the simple unit's tile
    // (3,4), not its linked complex unit's physical position.
    let goal = super::goal_obj::goal_new_in(&mut w, EEUnitGoalKind::kGoalUnloadTransport, false, 0);
    w.goals_mut().set_kind_state(goal, crate::world::GoalKind::Unload(super::unload::EMPTY));
    w.groups_mut().get_mut(g).unwrap().units.remove(0);
    let facing = super::ag::FormationFacing::Unload(Some(goal));
    let plan = Arrange { group: g, center: [5., 7., 0.], facing };
    assert_eq!(plan.apply_in(&mut w).unwrap().members.len(), 2);
    let state = formations::formation_fields_in(&w, f);
    assert_eq!(state.heading, ee_base::math::um::um_arctan2(3., -4.));
    w.groups_mut().get_mut(g).unwrap().units.clear();
    let empty = Arrange { group: g, center: [1., 2., 0.], facing: super::ag::FormationFacing::Current };
    assert!(empty.apply_in(&mut w).is_none());
    assert_eq!(formations::formation_fields_in(&w, f).center, [5., 7., 0.]);
}

#[test]
fn membership_moves_retain_the_group_and_clear_only_the_unit_destination() {
    use crate::units::step::UnitStep;
    let mut world = World::new();
    let (id, handle) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    world.units_mut().get_mut(id).unwrap().rts.unit_id = 420;
    let key = world.groups_mut().alloc(Group { references: 1, ..Group::default() });
    assert_eq!(UnitStep::new(&mut world, handle, false).change_membership(Membership::Join(key)), None);
    assert_eq!(world.units().get(id).unwrap().complex.active_group, Some(key));
    UnitStep::new(&mut world, handle, false).reserve_destination([1.; 3]);
    let path = request::from_record_in(
        &mut world,
        crate::astar::pm::RequestRecord {
            r: crate::astar::pm::EePathRequestRecord { id: 7, ..Default::default() },
            ..Default::default()
        },
    );
    let group = world.groups_mut().get_mut(key).unwrap();
    assert_eq!(group.references, 2);
    assert_eq!(group.destinations.get(&420), Some(&[1.; 3]));
    group.destinations.insert(421, [2.; 3]);
    // Releasing the old reference precedes the membership change.
    group.references -= 1;
    group.requests.insert(7, PathRequest { path: Some(path), unit_ids: vec![420], ..Default::default() });
    assert_eq!(UnitStep::new(&mut world, handle, false).change_membership(Membership::Remove(key)), Some(path));
    assert!(world.groups().get(key).unwrap().requests.is_empty());
    assert_eq!(world.units().get(id).unwrap().complex.active_group, None);
    UnitStep::new(&mut world, handle, false).reserve_destination([3.; 3]);
    let group = world.groups().get(key).unwrap();
    assert_eq!(group.references, 1);
    assert!(!group.destinations.contains_key(&420));
    assert!(group.destinations.contains_key(&421));
}

#[test]
fn flight_rescale_rounds_up_and_keeps_nonpositive_results_unchanged() {
    use crate::units::step::UnitStep;
    let mut world = World::new();
    let (id, handle) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    for (time, old, new, expected) in [(3, 4, 9, 7), (1, 4, 0, 1), (0, 10, 20, 0), (-1, 10, 20, -1)] {
        world.units_mut().get_mut(id).unwrap().complex.flight_time = time;
        UnitStep::new(&mut world, handle, false).rescale_flight_time(old, new);
        assert_eq!(world.units().get(id).unwrap().complex.flight_time, expected);
    }
}

#[test]
fn path_edits_preserve_duplicate_keys_and_consume_the_first_member_in_key_order() {
    let mut world = World::new();
    let group = world.groups_mut().alloc(Group::default());
    let path = |index| Some(PathRequestId::from_parts(index, 1));
    let install = |key, index, ids, restoring| InstallRequest {
        group,
        key,
        request: PathRequest { path: path(index), unit_ids: ids, ..Default::default() },
        restoring,
    };
    install(4, 29, vec![20], false).apply_in(&mut world);
    install(2, 17, vec![20, 20], false).apply_in(&mut world);
    install(2, 88, vec![20], false).apply_in(&mut world);
    assert_eq!(remove_path_member(&mut world, group, 20), None);
    assert_eq!(remove_path_member(&mut world, group, 20), path(17));
    assert_eq!(remove_path_member(&mut world, group, 20), path(29));
    install(2, 66, vec![21], true).apply_in(&mut world);
    let restored = TakeRequest(group, 2).apply_in(&mut world).unwrap();
    assert_eq!((restored.path, restored.unit_ids), (path(66), vec![21]));
    assert!(TakeRequest(group, 2).apply_in(&mut world).is_none());
}

#[cfg(test)]
mod retirement_tests {
    use super::*;

    #[test]
    fn empty_group_retires_in_the_release_edit_unless_the_goal_still_needs_delivery() {
        let mut world = World::new();
        let group = new_active_group(&mut world, None);
        assert!(ReleaseGroup(group).apply_in(&mut world).is_none());
        assert!(world.groups().get(group).is_none());

        let pending = new_active_group(&mut world, None);
        live_group(&mut world, pending).goal = Some(GoalId::fixture(7));
        assert!(ReleaseGroup(pending).apply_in(&mut world).is_some());
        assert_eq!(group_in(&world, pending).goal, Some(GoalId::fixture(7)));
    }
}

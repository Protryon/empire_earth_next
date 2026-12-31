//! Simulation groups are owned by the issuing world's generational arena.
//! Orders carry IDs across callbacks and reacquire records before each edit.
//! Selection, hot-key and active groups share the same storage.

mod admission;
mod membership;
mod paths;
mod records;
mod removal;
mod saved;
mod selection;
mod teardown;
mod validation;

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
    AreaEffectId, ClassId, FormationHandle, GoalId, GroupId, PathRequestId, PlayerHandle, PlayerKey, UnitClassHandle,
    UnitHandle, UnitHandleKey,
};

#[cfg(test)]
pub use admission::fill;
#[cfg(test)]
pub(super) use admission::{active_group_in, join_split};
pub use admission::{add_member, clear_goal, finish, set_goal, Admission, Departure, Fill, OrderEnd};
pub(super) use admission::{finish_admission, finish_in, form_group, AdmissionDecision};
pub(crate) use admission::{install_goal, order_goal};
#[cfg(not(test))]
pub(super) use admission::{AdmissionPass, CommandMember};
pub use membership::{AddedMember, Append, CopyEnd, MemberBatch, MemberSource, Membership};
pub(crate) use paths::path_resolved;
#[cfg(test)]
pub(super) use paths::{clusters_in, fit_group_slots};
pub use paths::{
    destinations, keep, move_along_found_paths, request_all_paths, request_paths, ClusterBatch, ClusterRequest,
    PathDelivery, PathTarget, PathWork,
};
pub(super) use paths::{next_path, tell_group, ResetPaths};
pub use records::{GroupRecords, GroupSource, GroupUnit, PathLayout, PlayerGroupSlots, SavedFormation, SelectionPair};
use removal::clear_with_notice;
#[cfg(test)]
pub(super) use removal::first_active_release;
#[cfg(not(test))]
pub(super) use removal::next_departure;
pub(crate) use removal::ClearGroup;
pub use removal::{clear, remove_unit, GroupSwap, Removal, RemovalSource, RemoveMember};
pub(super) use removal::{
    clear_active_selection, clear_saved_button, owns_selection, remove_path_member, swap_selection, unlink_active_in,
    RemovePass,
};
use saved::keep_member;
pub(super) use saved::{load, repair_pointers, save};
pub use saved::{load_active, load_all, save_all, SavedGroup, SavedPaths, SavedRequest};
pub(crate) use saved::{GroupRestore, RestorePause};
#[cfg(test)]
pub use selection::sort_units;
pub(crate) use selection::SelectionCopy;
pub(super) use selection::{continent_in, selection_outlines, stamp_membership_change, Outlines};
use selection::{copy_members, GroupSetup, RefreshSelection};
pub use selection::{
    copy_player_selection, copy_selection, copy_units, count_units_of_kind, find_unit_of_category, first_of_kinds,
    flags, select_saved_group, selected_bounds, selection_less, show_selection_areas, velocity_less, SelectionRefresh,
    SelectionSource,
};
#[cfg(test)]
pub(super) use selection::{install_selection, saved_selection, selected_bounds_in};
pub use teardown::{clear_selections, release_others, release_running, GroupTeardown};
pub(super) use teardown::{group_lists_mut, GroupRemovals};
#[cfg(test)]
pub(super) use validation::Validation;
pub(super) use validation::{GroupAction, GroupValidation};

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
    player.rts.player_id = crate::ids::PlayerId::new(3).unwrap();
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
    use crate::units::atc::{EeUnitsAtc, Item, RequestKind, Slot};
    world.units_mut().get_by_handle_mut(first).unwrap().rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    let [airport, simple] = [first, second].map(|handle| world.units().id_of_handle(handle).unwrap());
    let slot = Slot {
        airport: airport.into(),
        landing: [Item::new(simple, RequestKind::LANDING)].into(),
        takeoff: [Item::new(airport, RequestKind::from_saved(3))].into(),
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

/// Where a unit will stand after its waiting orders. An order without a
/// place of its own ends where the unit is.
fn last_stop(world: &World, unit: UnitHandle) -> Option<([f32; 2], bool)> {
    use crate::world::GoalKind;
    let u = world.units().get_by_handle(unit)?;
    let at = |unit| {
        let u = crate::world::UnitView::from_world_handle(world, unit)?;
        let [x, y, _] = super::unit_geom::position(&u);
        Some([x, y])
    };
    // The last worksite in the citizen's own list comes after its goals.
    let site = u.complex.citizen_build_queue.last().copied().flatten().and_then(|id| at(world.units().key_of(id)?));
    let queue = u.owned_goal_queue(0).map_or(&[][..], |q| q.goals.as_slice());
    let goal = queue.last().and_then(|&goal| world.goals().kind_state(goal));
    let stop = site.or_else(|| match goal? {
        GoalKind::Location(l) => Some([l.location[0], l.location[1]]),
        GoalKind::AttackGround(g) => Some([g.point().x, g.point().y]),
        GoalKind::AttackUnit(a) => at(a.target?),
        GoalKind::Build(b) => at(b.target()?),
        _ => None,
    });
    Some((stop.or_else(|| at(unit))?, stop.is_some()))
}

/// The heading from the centre of the members' last stops to `to`.
pub(in crate::units) fn queued_heading(world: &World, group: GroupId, to: [f32; 2]) -> Option<f32> {
    let units = &world.groups().get(group)?.units;
    let stops = units.iter().filter_map(|&unit| last_stop(world, unit)).collect::<Vec<_>>();
    if !stops.iter().any(|&(_, waits)| waits) {
        return None;
    }
    let count = stops.len() as f32;
    let [x, y] = stops.iter().fold([0.; 2], |sum, (at, _)| [sum[0] + at[0], sum[1] + at[1]]);
    let from = [x / count, y / count];
    let (dx, dy) = (to[0] - from[0], to[1] - from[1]);
    // Ignore a second click on the same spot.
    (dx * dx + dy * dy > 0.25).then(|| super::uu_world::heading_between([from[0], from[1], 0.], [to[0], to[1], 0.]))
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
                    range: view.stats().map_or(0.0, |s| s.upgrade().fields.range),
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

use ee_base::math::um::indefinite::floor as um_floor;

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

// ---- the active group (EEActiveGroup)

fn admissible(unit: &GroupUnit) -> bool {
    unit.hit_points > 0 && unit.class.is_some() && unit.unit_type != known::unit::S10_NAVAL_MINE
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
fn a_shift_leg_starts_at_the_last_waypoints_of_the_group() {
    use crate::units::kinds::ObjectKind;
    use crate::world::{unit::Unit, GoalKind};
    let mut w = World::new();
    let mut soldier = |x: f32| {
        let mut unit = Box::new(Unit::new(true));
        unit.rts.object_kind = ObjectKind::ComplexUnit;
        unit.physical_model.location.m[0][3] = x;
        let (id, handle) = w.units_mut().insert(unit, false);
        super::goals::grow_unit_goal_queues(w.units_mut().get_mut(id).unwrap(), 1);
        (id, handle)
    };
    let units = [soldier(0.), soldier(2.)];
    let g = w.groups_mut().alloc(Group { units: units.map(|u| u.1).to_vec(), ..Default::default() });
    // A group without orders starts where it stands: the click's own facing is right.
    assert_eq!(queued_heading(&w, g, [1., 10.]), None);
    for ((id, _), x) in units.into_iter().zip([9., 11.]) {
        let goal = super::goal_obj::goal_new_in(&mut w, EEUnitGoalKind::kGoalLocation, true, 0);
        let stop = super::location::EeUnitsLocationGoal { location: [x, 10., 0.], ..Default::default() };
        w.goals_mut().set_kind_state(goal, GoalKind::Location(stop));
        w.units_mut().get_mut(id).unwrap().owned_goal_queue_mut(0).unwrap().goals.push(Some(goal));
    }
    let heading = |from, to| Some(super::uu_world::heading_between(from, to));
    assert_eq!(queued_heading(&w, g, [10., 2.]), heading([10., 10., 0.], [10., 2., 0.]));
    assert_eq!(queued_heading(&w, g, [10., 10.]), None);
    // A member that has arrived counts with its place.
    w.units_mut().get_mut(units[0].0).unwrap().owned_goal_queue_mut(0).unwrap().goals.clear();
    assert_eq!(queued_heading(&w, g, [5.5, 0.]), heading([5.5, 5., 0.], [5.5, 0., 0.]));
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
    let g = w.groups_mut().alloc(Group { formation: Some(f), units: [c, s, c].to_vec(), ..Default::default() });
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
    use crate::units::improvement::StatChange;
    use crate::units::step::UnitStep;
    let mut world = World::new();
    let (id, handle) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    for (time, old, new, expected) in [
        (3, 4, 9, 7),
        (1, 4, 0, 1),
        (0, 10, 20, 0),
        (-1, 10, 20, -1),
        (3, -4, -9, 7),
        (3, 0, 9, 3),
        (1, 1, 16_777_217, 16_777_216),
    ] {
        world.units_mut().get_mut(id).unwrap().complex.flight_time = time;
        UnitStep::new(&mut world, handle, false).rescale_flight_time(StatChange { old, new });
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
#[path = "group_obj_retirement_tests.rs"]
mod retirement_tests;

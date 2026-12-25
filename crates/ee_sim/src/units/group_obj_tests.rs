//! The group objects over a mock world (group_obj.rs): the kinds' adds and removals, the type counts and kind flags,
//! the reference counts, the selection's sort, save, load and repair, the active group's fill, finish and path
//! requests, the clusters, and the active groups' save and restore.

// The mock host's methods call the world helpers through closures named for the world they take, as the game host
// does; calling them in place keeps that shape.
#![allow(clippy::redundant_closure_call)]

#[path = "group_obj_tests/bodies.rs"]
mod bodies;
#[path = "group_obj_tests/callbacks.rs"]
mod callbacks;
#[path = "group_obj_tests/saves.rs"]
mod saves;
#[path = "group_obj_tests/selection.rs"]
mod selection;

use super::group_obj::*;
use crate::astar::kinds::MachineType;
use crate::astar::{
    pm::{EePathRequestRecord, RequestRecord},
    request,
};
use crate::formations::FormationKind;
use crate::ids::{AreaEffectId, GroupId};
use crate::ids::{
    ClassId, GoalId, HerdHandle, PathRequestId, PlayerHandle, PlayerKey, TownHandle, UnitHandle, UnitHandleKey,
};
use crate::unit_ids::EEUnitGoalKind;
use crate::unit_ids::{Domains, EEUnitActionID, EEUnitCategory, UnitKinds};
use crate::units::player_body::RepairRecords;
use crate::units::player_lists::{EeUnitsPlayerLists, HeldUnits, ListOp};
use crate::units::save_prim::{Primitive, SaveIo};
use crate::world::group::{GroupKind, HotKeyLink};
use std::collections::{BTreeMap, VecDeque};

use saves::drain_validation;

const PLAYER: PlayerHandle = PlayerHandle::fixture(0x5000);
const OTHER_PLAYER: PlayerHandle = PlayerHandle::fixture(0x5100);

#[derive(Default)]
struct World {
    arena: std::sync::Arc<crate::world::game_hooks::TestOwner>,
    areas_shown: bool,
    units: BTreeMap<u64, GroupUnit>,
    refs: BTreeMap<u64, i32>,
    append_on_release: Option<(GroupId, UnitHandle)>,
    append_on_delete: Option<(GroupId, UnitHandle)>,
    reverse_on_notice: Option<GroupId>,
    switch_on_notice: Option<(usize, GroupId)>,
    flags: BTreeMap<u64, [u8; 17]>,
    remove_on_delivery: Option<(GroupId, UnitHandle)>,
    move_on_delivery: Option<(UnitHandle, i64)>,
    move_on_goal: Option<(GroupId, UnitHandle)>,
    next_path: i32,
    immediate: bool,
    slot_spacing: Option<f32>,
    group_paths: Vec<(u64, Vec<[f32; 3]>)>,
    log: Vec<String>,
    current: Option<PlayerHandle>,
    selected: Option<GroupId>,
    hot_keys: Vec<Option<GroupId>>,
    slot_reads: std::cell::Cell<usize>,
    lists: BTreeMap<(PlayerHandle, GroupList), Vec<GroupId>>,
    keeps: BTreeMap<u32, bool>,
    selections: [Option<GroupId>; 2],
    viewed: u64,
    sees_all: bool,
    hidden: Option<u64>,
    acks: (i32, i32),
    // the player's bodies (player_body.rs)
    body_answers: BTreeMap<&'static str, VecDeque<i64>>,
    complex_order: Vec<UnitHandle>,
    player_lists: EeUnitsPlayerLists,
}

impl Removal {
    /// The recording fixture owns synthetic references and links outside the arena.
    fn replay(self, h: &mut World, sim_world: &mut crate::World) {
        match self {
            Self::Notify { group, index, unit } => {
                h.post_saved_group(index, sim_world);
                h.remove_member(group, RemovalSource::Notified(unit), sim_world).expect("explicit member");
            }
            Self::Member { removal, selection } => {
                let RemoveMember { group, unit, active, .. } = removal;
                if active {
                    h.reference_unit(unit, sim_world);
                }
                if removal.slot.is_some() {
                    h.dereference_unit(unit, sim_world);
                }
                let old = (|world: &mut crate::World| {
                    if removal.erase(world) {
                        let flags = removal.remaining_flags(world, &*h);
                        removal.publish_flags(world, flags);
                    }
                    removal.previous(&*h)
                })(sim_world);
                if active {
                    if let Some(old) = old {
                        dereference(h, old, sim_world);
                    }
                    if let Some(path) = h.change_membership(unit.raw_u64(), Membership::Remove(group), sim_world) {
                        h.cancel_and_release(path, sim_world);
                    }
                    h.dereference_unit(unit, sim_world);
                }
                if let Some(player) = selection {
                    if h.refresh_outlines(group, SelectionRefresh::Removed { unit, player }, sim_world) {
                        h.post_selection(sim_world);
                    }
                    (|world: &mut crate::World| stamp_membership_change(world, group))(sim_world);
                }
            }
        }
    }
}

impl World {
    fn change_membership(
        &mut self,
        unit: u64,
        change: Membership,
        sim_world: &mut crate::World,
    ) -> Option<PathRequestId> {
        let id = self.units.get_mut(&unit).map_or(0, |u| {
            u.active_group = change.link();
            u.id
        });
        (|world: &mut crate::World| change.apply(world, id))(sim_world)
    }

    fn store_path(&self, id: i32, done: bool, path: Vec<[i32; 2]>) -> PathRequestId {
        let record = RequestRecord { r: EePathRequestRecord { id, done, ..Default::default() }, path };
        self.update_world(|world| request::from_record_in(world, record))
    }
    fn path_refs(&self, path: PathRequestId) -> u32 {
        self.inspect(|world, _| request::get_in(world, path).map_or(0, request::PathRequest::references))
    }
    fn unit(&mut self, handle: UnitHandle, id: u32, unit_type: ClassId, kinds: u32) -> UnitHandle {
        self.units.insert(
            handle.raw_u64(),
            GroupUnit {
                id,
                hit_points: 10,
                valid: true,
                has_tile: true,
                tile: Some(((id % 7) as i64, (id % 5) as i64)),
                location: [id as f32, id as f32 * 2.0, 0.0],
                player: Some(PLAYER),
                complex: Some(handle),
                class: crate::ids::UnitClassHandle::from_u64(0x100 + unit_type.raw() as u64),
                unit_type,
                kind_flags: UnitKinds::from_bits(kinds),
                category: Some(EEUnitCategory::kUnitCategoryResource),
                stats: Some(crate::ids::StatsHandle::fixture(0x200 + unit_type.index())),
                max_hit_points: 10,
                max_velocity: unit_type.raw() as f32,
                ..Default::default()
            },
        );
        handle
    }
    fn u(&mut self, handle: UnitHandle) -> &mut GroupUnit {
        self.units.get_mut(&handle.raw_u64()).unwrap()
    }
    fn refs(&self, handle: UnitHandle) -> i32 {
        self.refs.get(&handle.raw_u64()).copied().unwrap_or(0)
    }
}

struct TestLayout(usize, f32);
impl PathLayout for TestLayout {
    fn radius(&self, _: usize) -> f32 {
        1.
    }

    fn positions(&self, center: [f32; 3]) -> Vec<[f32; 3]> {
        (0..self.0).map(|i| [center[0] + i as f32 * self.1, center[1], 0.0]).collect()
    }
}

impl GroupRecords for World {
    fn player_id(&self, player: impl PlayerKey) -> crate::ids::PlayerId {
        use crate::ids::PlayerId;
        // Handles are opaque. Use the last real slot for the player issuing the orders.
        match player.key() {
            Some(PLAYER) => PlayerId::new(16).unwrap(),
            Some(OTHER_PLAYER) => PlayerId::new(2).unwrap(),
            None => PlayerId::GAIA,
            Some(other) => panic!("unregistered fixture player {other:?}"),
        }
    }
    fn fill_members(&self, _player: impl PlayerKey, ids: &[u32], slot: i64) -> crate::units::ffi::SelectedMembers {
        let members = (0..ids.len() as u32).filter(|&i| slot == 0 || ids[i as usize] % 2 == 1).collect();
        crate::units::ffi::SelectedMembers::unrecorded(members)
    }
    type Layout<'a> = TestLayout;
    fn path_layout(&self, _: crate::ids::FormationHandle, units: &[UnitHandle]) -> TestLayout {
        TestLayout(units.len(), self.slot_spacing.unwrap_or(1.))
    }

    fn player_group_slots(&self, _player: impl PlayerKey) -> PlayerGroupSlots {
        self.slot_reads.set(self.slot_reads.get() + 1);
        PlayerGroupSlots {
            active: self.selections[0],
            selected: self.selections[1],
            hot_keys: std::array::from_fn(|i| self.hot_keys.get(i).copied().flatten()),
        }
    }
    fn world_players(&self) -> Vec<Option<PlayerHandle>> {
        vec![Some(PLAYER), None]
    }
    fn player_groups(&self, player: impl PlayerKey, list: GroupList) -> &[crate::ids::GroupId] {
        player.key().and_then(|player| self.lists.get(&(player, list))).map_or(&[], Vec::as_slice)
    }
    fn terrain_flags(&self, unit: impl UnitHandleKey) -> [u8; 17] {
        self.flags.get(&UnitHandle::opt_u64(unit.key())).copied().unwrap_or([1; 17])
    }
    fn continent_of(&self, unit: impl UnitHandleKey) -> u16 {
        (self.units[&UnitHandle::opt_u64(unit.key())].tile_or_far().0 % 2) as u16
    }
    fn continent_at(&self, x: i64, _y: i64) -> u16 {
        x as u16
    }
    fn subsector_at(&self, x: i64, y: i64) -> (i64, i64) {
        (x, y)
    }
    fn path_area_at(&self, x: i64, _y: i64) -> u16 {
        (x / 4) as u16
    }
    fn slot_area_at(&self, x: i64, y: i64) -> Option<u16> {
        (x >= 0 && y >= 0).then_some((x / 4) as u16)
    }
    fn player_units(&self, _player: impl PlayerKey) -> Vec<UnitHandle> {
        self.units.keys().filter_map(|&unit| UnitHandle::from_u64(unit)).collect()
    }
    fn saved_group_at(&self, _player: impl PlayerKey, index: i64) -> Option<GroupId> {
        self.hot_keys.get(index as usize).copied().flatten()
    }
    fn viewed_unit(&self, _player: impl PlayerKey) -> Option<UnitHandle> {
        UnitHandle::from_u64(self.viewed)
    }
    fn selection_pair(&self, _player: impl PlayerKey) -> SelectionPair {
        SelectionPair { active: self.selections[0], selected: self.selections[1] }
    }
    fn area_effect_radius(&self, template: AreaEffectId) -> Option<f32> {
        (1..=3).contains(&template.raw()).then_some(2.0)
    }
    fn current_selection(&self) -> Option<(PlayerHandle, Option<GroupId>)> {
        Some((self.current?, self.selected))
    }
    fn member_by_id(&self, id: u32) -> Option<UnitHandle> {
        self.units.iter().find(|(_, u)| u.id == id).and_then(|(&h, _)| UnitHandle::from_u64(h))
    }
    fn player_unit(&self, player: impl PlayerKey, id: u32) -> Option<UnitHandle> {
        let player = player.key();
        self.units.iter().find(|(_, u)| u.id == id && u.player == player).and_then(|(&h, _)| UnitHandle::from_u64(h))
    }
    fn is_complex(&self, unit: impl UnitHandleKey) -> bool {
        self.units.contains_key(&UnitHandle::opt_u64(unit.key()))
    }
    fn keeps(&self, _test: u32, unit: impl UnitHandleKey) -> bool {
        self.keeps.get(&self.snapshot(unit).id).copied().unwrap_or(true)
    }
    fn snapshot(&self, unit: impl UnitHandleKey) -> GroupUnit {
        self.units.get(&UnitHandle::opt_u64(unit.key())).copied().unwrap_or_default()
    }
}

impl super::group_host::GroupWorld for World {
    fn world_owner(&self) -> &dyn crate::world::game_hooks::GameWorld {
        self.arena.as_ref()
    }
}

impl World {
    fn update_world<R>(&self, f: impl FnOnce(&mut crate::World) -> R) -> R {
        f(&mut self.arena.0.try_lock().unwrap())
    }
    fn inspect<R>(&self, read: impl FnOnce(&crate::World, &Self) -> R) -> R {
        read(&self.arena.0.try_lock().unwrap(), self)
    }
}

impl GroupHost for World {
    type Records = Self;
    fn records<'a>(&'a self, _world: &'a crate::World) -> &'a Self {
        self
    }
    fn unlink_active(&mut self, group: GroupId, count: usize, sim_world: &mut crate::World) -> Option<UnitHandle> {
        for index in 0..count {
            let unit = (|world: &crate::World, _: &World| unit_at(world, group, index))(sim_world, self);
            let old = self.snapshot(unit).active_group;
            if let Some(old) = old {
                dereference(self, old, sim_world);
            }
            self.change_membership(UnitHandle::opt_u64(unit), Membership::Clear, sim_world);
        }
        (|world: &mut crate::World| first_active_release(world, group))(sim_world)
    }
    fn remove_member(
        &mut self,
        group: GroupId,
        source: RemovalSource<'_>,
        sim_world: &mut crate::World,
    ) -> Option<usize> {
        let (index, removal) =
            (|world: &crate::World, records: &World| source.prepare(world, records, group))(sim_world, self)?;
        removal.replay(self, sim_world);
        Some(index)
    }
    fn add_members(&mut self, target: GroupSource, batch: MemberBatch, sim_world: &mut crate::World) {
        let Some(group) = target.resolve(self) else {
            return;
        };
        let count = if let MemberBatch::Copy { source, .. } = batch {
            let count = (|world: &crate::World, _: &World| len(world, source))(sim_world, self);
            clear(self, group, sim_world);
            Some(count)
        } else {
            None
        };
        let members = (|world: &mut crate::World| batch.begin(world, group, count))(sim_world);
        for source in members {
            if let MemberSource::JoinAfterRelease(unit) = source {
                self.change_membership(unit.raw_u64(), Membership::Join(group), sim_world);
            }
            let after = match (|world: &crate::World, records: &World| source.prepare(world, records, group))(
                sim_world, self,
            ) {
                Ok(add) => {
                    if add.join {
                        self.u(add.unit).active_group = Some(group);
                    }
                    self.reference_unit(add.unit, sim_world);
                    (|world: &mut crate::World| add.publish(world, group))(sim_world)
                }
                Err(after) => after,
            };
            after.finish(self, group, sim_world);
        }
        (|world: &mut crate::World| batch.finish_copy(world, group))(sim_world).finish(self, group, sim_world);
        if matches!(batch, MemberBatch::Restore) {
            self.refresh_outlines(group, SelectionRefresh::Restore, sim_world);
        }
    }
    fn admit_member(
        &mut self,
        group: crate::ids::GroupId,
        unit: UnitHandle,
        phase: Admission,
        sim_world: &mut crate::World,
    ) -> Option<Departure> {
        let member = self.snapshot(unit);
        let decision = (|world: &crate::World, records: &World| phase.decide(world, records, group, unit, &member))(
            sim_world, self,
        );
        match decision {
            AdmissionDecision::Wait(departure) => Some(departure),
            AdmissionDecision::Done => None,
            AdmissionDecision::Append { join } => {
                if join {
                    self.change_membership(unit.raw_u64(), Membership::Join(group), sim_world);
                }
                self.reference_unit(unit, sim_world);
                (|world: &mut crate::World| {
                    super::step::UnitStep::new(world, unit, false).append_member(group, &member, Append::Active)
                })(sim_world);
                None
            }
        }
    }
    fn order_members(&self, g: GroupId, order: MemberOrder, sim_world: &mut crate::World) {
        (|world: &mut crate::World| {
            let sorted = order.prepare(world, self, g);
            order.publish(world, g, sorted);
        })(sim_world)
    }
    fn fill_candidates(&self, fill: Fill, sim_world: &mut crate::World) -> crate::units::ffi::SelectedMembers {
        (|world: &mut crate::World| fill.begin(world))(sim_world);
        if fill.sort {
            self.order_members(fill.selection, MemberOrder::Selection, sim_world);
        }
        (|world: &crate::World, records: &World| fill.candidates(world, records))(sim_world, self)
    }
    fn transfer_selection(&mut self, source: SelectionSource, sim_world: &mut crate::World) -> Option<UnitHandle> {
        let (copy, viewed) = (|world: &crate::World, records: &World| source.prepare(world, records))(sim_world, self);
        let Some(copy) = copy else {
            return viewed;
        };
        for unit in copy.previous {
            self.dereference_unit(unit, sim_world);
        }
        let (target, source) = (copy.target, copy.source);
        // This fixture keeps synthetic unit handles in a separate table.
        let copied = (|world: &mut crate::World| {
            install_selection(world, target, source);
            units(world, target)
        })(sim_world);
        for unit in copied {
            self.reference_unit(unit, sim_world);
        }
        viewed
    }
    fn reference_unit(&mut self, unit: UnitHandle, _sim_world: &mut crate::World) {
        *self.refs.entry(unit.raw_u64()).or_insert(0) += 1;
    }
    fn dereference_unit(&mut self, unit: UnitHandle, sim_world: &mut crate::World) {
        if let Some((group, extra)) = self.append_on_release.take() {
            assert_eq!((|world: &crate::World, _: &World| first_unit(world, group))(sim_world, self), Some(unit));
            add(self, group, extra, sim_world);
        }
        *self.refs.entry(unit.raw_u64()).or_insert(0) -= 1;
    }
    fn request_cluster(
        &mut self,
        g: GroupId,
        cluster: ClusterRequest,
        to: (i64, i64),
        batch: &mut ClusterBatch,
        sim_world: &mut crate::World,
    ) -> Option<PathDelivery> {
        let crate::astar::pm::PathCall::RequestPath {
            player,
            from,
            to,
            kind: MachineType::LAND,
            revs: -1,
            unlimited: false,
            modifier: None,
            flags,
        } = cluster.call(to)
        else {
            panic!("expected group path request")
        };
        assert_eq!(flags.player, 0);
        self.log.push(format!("request {} {from:?} {to:?}", player.number()));
        self.next_path += 1;
        let path = request::from_record_in(
            sim_world,
            RequestRecord {
                r: EePathRequestRecord { id: 40 + self.next_path, done: self.immediate, ..Default::default() },
                path: vec![[from.0, from.1], [1, 1], [5, 2], [to.0, to.1]],
            },
        );
        self.prepare_path(g, cluster.reply(Some(path)), Some(batch), sim_world)
    }
    fn cancel_and_release(&mut self, path: PathRequestId, sim_world: &mut crate::World) {
        self.log.push(format!("cancel {:#x}", path.to_raw()));
        (|world: &mut crate::World| request::release_in(world, path))(sim_world);
    }
    fn set_group_path(&mut self, unit: UnitHandle, points: &[[f32; 3]], sim_world: &mut crate::World) {
        self.group_paths.push((unit.raw_u64(), points.to_vec()));
        if let Some((member, x)) = self.move_on_delivery.take() {
            self.u(member).tile.as_mut().unwrap().0 = x;
        }
        if let Some((group, member)) = self.remove_on_delivery.take() {
            remove_unit(self, group, member, sim_world);
        }
    }
    fn post_selection(&mut self, _: &mut crate::World) {
        self.log.push("post selection".into());
    }
    fn post_saved_group(&mut self, index: i32, sim_world: &mut crate::World) {
        self.log.push(format!("post saved {index}"));
        if let Some((slot, group)) = self.switch_on_notice.take() {
            self.hot_keys[slot] = Some(group);
            self.current = Some(OTHER_PLAYER);
        }
        if let Some(group) = self.reverse_on_notice.take() {
            (|world: &mut crate::World| world.groups_mut().get_mut(group).unwrap().units.reverse())(sim_world);
        }
    }
    fn resolve_group(&self, _: &crate::World, source: GroupSource) -> Option<GroupId> {
        source.resolve(self)
    }
    fn release_groups(&mut self, player: PlayerHandle, which: GroupTeardown, sim_world: &mut crate::World) {
        let mut release = which.begin(self, player);
        while let Some(callback) = (|world: &mut crate::World| release.advance(world))(sim_world) {
            callback.deliver(self, sim_world);
        }
        if matches!(which, GroupTeardown::Running) {
            self.lists.remove(&(player, GroupList::Running));
        }
    }
    fn player_groups_push(
        &mut self,
        player: PlayerHandle,
        list: GroupList,
        group: crate::ids::GroupId,
        _sim_world: &mut crate::World,
    ) {
        self.lists.entry((player, list)).or_default().push(group);
    }
    fn end_order(&mut self, group: crate::ids::GroupId, end: OrderEnd, sim_world: &mut crate::World) {
        if let OrderEnd::Install { goal, queued, action } = end {
            (|world: &mut crate::World| install_goal::<Self>(world, group, goal, queued, action))(sim_world);
            return;
        }
        if let OrderEnd::FinishPending(player) = end {
            self.player_groups_push(player, GroupList::Pending, group, sim_world);
        }
        let goal = (|world: &crate::World, _: &World| end.goal(world, group))(sim_world, self);
        if let Some(goal) = goal {
            self.delete_goal(goal, sim_world);
        }
        if let Some(player) = (|world: &mut crate::World| end.publish(world, group))(sim_world) {
            self.player_groups_push(player, GroupList::Finished, group, sim_world);
        }
    }
    fn prepare_path(
        &self,
        g: GroupId,
        work: PathWork,
        batch: Option<&mut ClusterBatch>,
        sim_world: &mut crate::World,
    ) -> Option<PathDelivery> {
        (|world: &mut crate::World| {
            let ready = work.take(world, g);
            next_path(world, self, g, ready, batch)
        })(sim_world)
    }
    fn goal_location(&mut self, _target: PathTarget, sim_world: &mut crate::World) -> [f32; 3] {
        if let Some((group, unit)) = self.move_on_goal.take() {
            self.u(unit).tile.as_mut().unwrap().0 = 31;
            (|world: &mut crate::World| world.groups_mut().get_mut(group).unwrap().units.clear())(sim_world);
        }
        [9.5, 3.25, 0.0]
    }
    fn delete_goal(&mut self, goal: GoalId, sim_world: &mut crate::World) {
        self.log.push(format!("delete goal {goal:#x}", goal = GoalId::tag(goal)));
        if let Some((g, unit)) = self.append_on_delete.take() {
            add(self, g, unit, sim_world);
        }
    }
    fn goal_moves_together(_: &crate::World, goal: Option<GoalId>) -> bool {
        goal == Some(GoalId::fixture(0xaa))
    }
    fn refresh_outlines(&mut self, group: GroupId, update: SelectionRefresh, sim_world: &mut crate::World) -> bool {
        if let SelectionRefresh::Restore = update {
            let Some(saved) = saved_selection(sim_world, self, group) else { return false };
            set_saved_group_in(self, group, saved, sim_world);
        }
        let changed = update.changed();
        match (|world: &crate::World, records: &World| selection_outlines(world, records, group, changed))(
            sim_world, self,
        ) {
            Outlines::Keep => {}
            Outlines::Clear => {
                if std::mem::take(&mut self.areas_shown) {
                    self.log.push("clear outlines".into());
                }
            }
            Outlines::Draw { areas, continents } => {
                self.log.push(format!("outlines {areas:?} {continents:?}"));
                self.areas_shown = true;
            }
        }
        (|world: &mut crate::World| update.stamp(world, group))(sim_world);
        if let SelectionRefresh::Removed { player, .. } = update {
            return owns_selection(self, player);
        }
        false
    }
}

#[test]
fn split_group_takes_the_parent_player_from_the_borrowed_world() {
    let first = World::default();
    let second = World::default();
    let parent = |world: &mut crate::World, player| {
        world.groups_mut().alloc(crate::world::group::Group { player, ..Default::default() })
    };
    let a = first.update_world(|w| parent(w, Some(PLAYER)));
    let b = second.update_world(|w| parent(w, Some(OTHER_PLAYER)));
    assert_eq!(a, b);
    let split = first.update_world(|world| {
        let split = new_split_group(world, a);
        assert_eq!(player_of_in(world, split), Some(PLAYER));
        assert_ne!(split, a);
        split
    });
    assert_eq!(second.inspect(|other, _| player_of_in(other, split)), None);
}

#[test]
fn identical_group_handles_use_their_hosts_reference_counts_and_formations() {
    let mut first = World::default();
    let mut second = World::default();
    let a = first.arena.clone().edit(|sim_world| new(&mut first, GroupKind::Saved, Some(PLAYER), 0, sim_world));
    let b = second.arena.clone().edit(|sim_world| new(&mut second, GroupKind::Saved, Some(PLAYER), 0, sim_world));
    assert_eq!(a, b);

    first.arena.clone().edit(|sim_world| reference_in(&first, a, sim_world));
    first.update_world(|world| {
        crate::formations::units::replace_group_in(
            world,
            a,
            crate::formations::units::FormationSource::New(FormationKind::InwardCircle),
        )
    });
    assert_eq!(first.inspect(|w, _| (references(w, a), marker_formation(w, a))), (2, FormationKind::InwardCircle));
    assert_eq!(second.inspect(|w, _| (references(w, b), marker_formation(w, b))), (1, FormationKind::ShortLine));

    second.arena.clone().edit(|sim_world| dereference(&mut second, b, sim_world));
    assert!(second.inspect(|w, _| w.formations.is_empty()));
    first.arena.clone().edit(|sim_world| dereference(&mut first, a, sim_world));
    assert_eq!(first.inspect(|w, _| references(w, a)), 1);
    first.arena.clone().edit(|sim_world| dereference(&mut first, a, sim_world));
    assert!(first.inspect(|w, _| w.formations.is_empty()));
}

#[test]
fn filtering_a_hot_key_rechecks_the_slot_after_the_button_callback() {
    let mut w = World::default();
    let first = w.unit(UnitHandle::fixture(0x10), 1, ClassId::new(7), 1);
    let second = w.unit(UnitHandle::fixture(0x20), 2, ClassId::new(8), 2);
    let group = w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Saved, Some(PLAYER), 4, sim_world));
    w.arena.clone().edit(|sim_world| add(&mut w, group, first, sim_world));
    w.arena.clone().edit(|sim_world| add(&mut w, group, second, sim_world));
    w.log.clear();
    w.reverse_on_notice = Some(group);
    w.keeps.insert(1, false);
    w.arena.clone().edit(|sim_world| keep(&mut w, group, 0, sim_world));
    assert_eq!(w.log, ["post saved 4"]);
    assert_eq!(w.inspect(|world, _| units(world, group)), [second]);
    assert_eq!(w.inspect(|world, _| type_counts(world, group)), [(ClassId::new(8), 1)]);
    assert_eq!((w.refs(first), w.refs(second)), (0, 1));
    w.arena.clone().edit(|sim_world| dereference(&mut w, group, sim_world));
}

#[test]
fn a_hot_key_group_counts_types_and_kind_flags_and_tells_the_interface() {
    let mut w = World::default();
    let a = w.unit(UnitHandle::fixture(0x10), 1, ClassId::new(7), 0b01);
    let b = w.unit(UnitHandle::fixture(0x20), 2, ClassId::new(7), 0b10);
    let c = w.unit(UnitHandle::fixture(0x30), 3, ClassId::new(9), 0b100);
    let g = w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Saved, Some(PLAYER), 4, sim_world));
    {
        assert_eq!(w.inspect(|world, _| marker_formation(world, g)), FormationKind::ShortLine);
        w.arena.clone().edit(|sim_world| add(&mut w, g, a, sim_world));
        w.arena.clone().edit(|sim_world| add(&mut w, g, b, sim_world));
        w.arena.clone().edit(|sim_world| add(&mut w, g, c, sim_world));
        // only the first add posts (the group's first unit)
        assert_eq!(w.log, vec!["post saved 4"]);
        assert_eq!(w.inspect(|world, _| kind_flags_of(world, g)), UnitKinds::from_bits(0b111));
        assert_eq!(w.inspect(|world, _| type_counts(world, g)), vec![(ClassId::new(7), 2), (ClassId::new(9), 1)]);
        assert_eq!((w.refs(a), w.refs(b), w.refs(c)), (1, 1, 1));
        // a dead unit is not taken
        let d = w.unit(UnitHandle::fixture(0x40), 4, ClassId::new(9), 0);
        w.u(d).hit_points = 0;
        w.arena.clone().edit(|sim_world| add(&mut w, g, d, sim_world));
        assert_eq!(w.inspect(|world, _| len(world, g)), 3);
        // removing the last of a type recomputes the flags; the first unit's removal posts first
        w.arena.clone().edit(|sim_world| remove_unit(&mut w, g, c, sim_world));
        assert_eq!(w.inspect(|world, _| kind_flags_of(world, g)), UnitKinds::from_bits(0b011));
        assert_eq!(w.inspect(|world, _| type_counts(world, g)), vec![(ClassId::new(7), 2)]);
        w.arena.clone().edit(|sim_world| remove_unit(&mut w, g, a, sim_world));
        assert_eq!(w.log.last().unwrap(), "post saved 4");
        assert_eq!(
            w.inspect(|world, _| kind_flags_of(world, g)),
            UnitKinds::from_bits(0b011),
            "a type still counted keeps the flags"
        );
        assert_eq!(w.inspect(|world, _| units(world, g)), [b]);
        // validate drops a unit given away and posts again when the first went
        w.u(b).player = Some(OTHER_PLAYER);
        w.log.clear();
        w.arena.clone().edit(|sim_world| drain_validation(&mut w, GroupValidation::single(g), sim_world));
        assert_eq!(w.inspect(|world, _| len(world, g)), 0);
        assert_eq!(w.log, vec!["post saved 4", "post saved 4"]);
        assert_eq!(w.refs(b), 0);
        w.arena.clone().edit(|sim_world| dereference(&mut w, g, sim_world));
    }
    assert!(w.inspect(|world, _| world.formations.is_empty()), "the formation released with the group");
}

#[test]
fn player_copy_keeps_the_viewed_handle_and_reads_the_source_after_releases() {
    let mut w = World::default();
    let old = w.unit(UnitHandle::fixture(0x10), 1, ClassId::new(4), 1);
    let more = w.unit(UnitHandle::fixture(0x20), 3, ClassId::new(7), 2);
    let active = w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Selected, Some(PLAYER), 0, sim_world));
    let selected = w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Selected, Some(PLAYER), 0, sim_world));
    w.selections = [Some(active), Some(selected)];
    w.viewed = old.raw_u64();
    w.arena.clone().edit(|sim_world| add(&mut w, active, old, sim_world));
    w.arena.clone().edit(|sim_world| add(&mut w, selected, old, sim_world));
    w.append_on_release = Some((active, more));
    assert_eq!(w.arena.clone().edit(|sim_world| copy_player_selection(&mut w, PLAYER, sim_world)), Some(old));
    assert_eq!(w.inspect(|world, _| units(world, selected)), [old, more]);
    assert_eq!((w.refs(old), w.refs(more)), (2, 2));
    let mut bounds = [0.0; 4];
    w.inspect(|world, records| selected_bounds_in(world, records, PLAYER, &mut bounds));
    assert_eq!(bounds, [6., 1., 3., 2.]);
    w.arena.clone().edit(|sim_world| dereference(&mut w, selected, sim_world));
    w.arena.clone().edit(|sim_world| dereference(&mut w, active, sim_world));
    assert_eq!((w.refs(old), w.refs(more)), (0, 0));
}

#[test]
fn a_selection_adds_once_sorts_and_stamps_its_changes() {
    let mut w = World::default();
    let a = w.unit(UnitHandle::fixture(0x10), 5, ClassId::new(7), 0);
    let b = w.unit(UnitHandle::fixture(0x20), 2, ClassId::new(7), 0);
    let c = w.unit(UnitHandle::fixture(0x30), 3, ClassId::new(9), 0);
    w.u(c).range = 4.0;
    w.u(b).hit_points = 1; // wounded: after the healthy one of its class
    let g = w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Selected, Some(PLAYER), 0, sim_world));
    w.current = Some(PLAYER);
    w.selected = Some(g);
    {
        let clock = w.inspect(|world, _| world.shared.clock.clone());
        clock.set_presentation_ms(1);
        w.arena.clone().edit(|sim_world| add(&mut w, g, a, sim_world));
        clock.set_presentation_ms(2);
        w.arena.clone().edit(|sim_world| add(&mut w, g, a, sim_world));
        assert_eq!(w.inspect(|world, _| change_time_of(world, g)), 1);
        w.arena.clone().edit(|sim_world| add(&mut w, g, b, sim_world));
        clock.set_presentation_ms(3);
        w.arena.clone().edit(|sim_world| add(&mut w, g, c, sim_world));
        assert_eq!(w.inspect(|world, _| len(world, g)), 3);
        assert!(w.inspect(|world, _| needs_sort_of(world, g)));
        assert_eq!(w.log.iter().filter(|l| *l == "post selection").count(), 3);
        assert_eq!(w.inspect(|world, _| change_time_of(world, g)), 3);
        w.update_world(|world| w.order_members(g, MemberOrder::Selection, world));
        // range 0 before range 4; in class 7 the healthy unit 5 before the wounded unit 2
        assert_eq!(w.inspect(|world, _| units(world, g)), [a, b, c]);
        assert!(!w.inspect(|world, _| needs_sort_of(world, g)));
        // a copy moves the references and keeps the counts
        let copy = w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Selected, Some(PLAYER), 0, sim_world));
        w.arena.clone().edit(|sim_world| copy_selection(&mut w, copy, g, sim_world));
        assert_eq!(w.inspect(|world, _| units(world, copy)), w.inspect(|world, _| units(world, g)));
        assert_eq!(w.refs(a), 2);
        assert_eq!(w.inspect(|world, _| unit_type_count(world, copy, ClassId::new(7))), 2);
        w.arena.clone().edit(|sim_world| clear(&mut w, copy, sim_world));
        assert_eq!(w.refs(a), 1);
        w.arena.clone().edit(|sim_world| dereference(&mut w, copy, sim_world));
        w.arena.clone().edit(|sim_world| dereference(&mut w, g, sim_world));
    }
    assert_eq!((w.refs(a), w.refs(b), w.refs(c)), (0, 0, 0));
}

#[test]
fn the_selection_sorter_follows_its_rules() {
    let base = GroupUnit {
        class: Some(crate::ids::UnitClassHandle::fixture(1)),
        hit_points: 10,
        max_hit_points: 10,
        ..Default::default()
    };
    let healthy = GroupUnit { id: 9, ..base };
    let wounded = GroupUnit { id: 1, hit_points: 1, ..base };
    assert!(selection_less(&healthy, &wounded) && !selection_less(&wounded, &healthy));
    let a = GroupUnit { id: 1, ..base };
    let b = GroupUnit { id: 2, ..base };
    assert!(selection_less(&a, &b));
    let short = GroupUnit { class: Some(crate::ids::UnitClassHandle::fixture(2)), range: 1.0, ..base };
    let long = GroupUnit { class: Some(crate::ids::UnitClassHandle::fixture(3)), range: 2.0, ..base };
    assert!(selection_less(&short, &long));
    let small = GroupUnit {
        class: Some(crate::ids::UnitClassHandle::fixture(2)),
        scale: 1.0,
        unit_type: ClassId::new(9),
        ..base
    };
    let big = GroupUnit {
        class: Some(crate::ids::UnitClassHandle::fixture(3)),
        scale: 2.0,
        unit_type: ClassId::new(1),
        ..base
    };
    assert!(selection_less(&small, &big));
    let strong = GroupUnit { class: Some(crate::ids::UnitClassHandle::fixture(2)), melee: true, attack: 5.0, ..base };
    let weak = GroupUnit { class: Some(crate::ids::UnitClassHandle::fixture(3)), attack: 1.0, ..base };
    assert!(selection_less(&strong, &weak));
    let slow = GroupUnit { stats: Some(crate::ids::StatsHandle::fixture(1)), max_velocity: 1.0, ..base };
    let fast = GroupUnit { stats: Some(crate::ids::StatsHandle::fixture(2)), max_velocity: 2.0, ..base };
    assert!(velocity_less(&slow, &fast) && !velocity_less(&fast, &slow));
    let few = GroupUnit { stats: Some(crate::ids::StatsHandle::fixture(1)), hit_points: 2, ..base };
    assert!(velocity_less(&few, &slow));
}

#[test]
fn fill_uses_the_original_limit_with_the_selection_sorted_after_goal_deletion() {
    let mut w = World::default();
    let first = w.unit(UnitHandle::fixture(0x10), 2, ClassId::new(7), 0);
    let added = w.unit(UnitHandle::fixture(0x20), 1, ClassId::new(7), 0);
    let selection = w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Selected, Some(PLAYER), 0, sim_world));
    let group = w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Active, Some(PLAYER), 0, sim_world));
    w.arena.clone().edit(|sim_world| add(&mut w, selection, first, sim_world));
    w.arena.clone().edit(|sim_world| set_goal_raw(&w, group, Some(GoalId::fixture(0x77)), sim_world));
    w.append_on_delete = Some((selection, added));
    w.arena.clone().edit(|sim_world| fill(&mut w, group, selection, 0, 0, sim_world));
    assert!(w.append_on_delete.is_none());
    w.inspect(|world, _| {
        assert_eq!(units(world, selection), [added, first]);
        assert_eq!(units(world, group), [added]);
    });
    w.arena.clone().edit(|sim_world| clear(&mut w, group, sim_world));
    w.arena.clone().edit(|sim_world| dereference(&mut w, group, sim_world));
    w.arena.clone().edit(|sim_world| dereference(&mut w, selection, sim_world));
}

#[test]
fn an_active_group_fills_moves_members_and_finishes() {
    let mut w = World::default();
    let a = w.unit(UnitHandle::fixture(0x10), 1, ClassId::new(7), 0);
    let b = w.unit(UnitHandle::fixture(0x20), 2, ClassId::new(8), 0);
    let c = w.unit(UnitHandle::fixture(0x30), 3, ClassId::new(9), 0);
    let sel = w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Selected, Some(PLAYER), 0, sim_world));
    let g = w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Active, Some(PLAYER), 0, sim_world));
    {
        assert_eq!(
            w.inspect(|world, _| active_group_fields(world, g)).action,
            crate::unit_ids::EEUnitActionID::kActionIdle
        );
        for u in [c, b, a] {
            w.arena.clone().edit(|sim_world| add(&mut w, sel, u, sim_world));
        }
        // slot 1 takes the odd ids, in the selection's order; sort 1 sorts them slowest first
        w.arena.clone().edit(|sim_world| fill(&mut w, g, sel, 1, 1, sim_world));
        assert_eq!(w.inspect(|world, _| units(world, g)), [a, c]);
        assert_eq!(w.u(a).active_group, Some(g));
        assert_eq!(w.inspect(|world, _| references(world, g)), 3, "its own and its two units'");
        // a second group taking the unit takes it out of the first
        let g2 = w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Active, Some(PLAYER), 0, sim_world));
        w.lists.insert((PLAYER, GroupList::Running), vec![g]);
        w.arena.clone().edit(|sim_world| add_member(&mut w, g2, a, true, sim_world));
        assert_eq!(w.inspect(|world, _| units(world, g)), [c]);
        assert_eq!(w.u(a).active_group, Some(g2));
        assert_eq!(w.inspect(|world, _| references(world, g)), 2);
        assert_eq!(w.inspect(|world, records| active_group_in(world, records, Some(PLAYER), c)), Some(g));
        w.lists.insert((PLAYER, GroupList::Pending), vec![g2, GroupId::from_parts(u32::MAX, 1)]);
        assert_eq!(w.inspect(|world, records| active_group_in(world, records, Some(PLAYER), a)), Some(g2));
        w.lists.remove(&(PLAYER, GroupList::Pending));
        // the goal, the destinations, the finish
        w.arena.clone().edit(|sim_world| set_goal(&mut w, g, Some(GoalId::fixture(0xaa)), true, sim_world));
        assert!(
            w.inspect(|world, _| active_group_fields(world, g)).is_queued
                && w.inspect(|world, _| active_group_fields(world, g)).moves_together
        );
        let id = w.snapshot(c).id;
        w.update_world(|world| tell_group(world, g, id, [1.0, 2.0, 3.0]));
        assert_eq!(w.inspect(|world, _| destinations(world, g)), vec![(3, [1.0, 2.0, 3.0])]);
        w.u(c).hit_points = 0;
        w.arena.clone().edit(|sim_world| drain_validation(&mut w, GroupValidation::single(g), sim_world));
        assert_eq!(w.inspect(|world, _| len(world, g)), 0);
        assert!(w.inspect(|world, _| destinations(world, g)).is_empty());
        assert!(w.inspect(|world, _| active_group_fields(world, g)).is_finished);
        assert!(w.log.contains(&"delete goal 0xaa".to_string()));
        assert_eq!(w.lists[&(PLAYER, GroupList::Finished)], vec![g]);
        assert_eq!(w.inspect(|world, _| references(world, g)), 2, "its own and the finished list's");
        w.arena.clone().edit(|sim_world| dereference(&mut w, g, sim_world));
        w.arena.clone().edit(|sim_world| dereference(&mut w, g, sim_world));
        w.arena.clone().edit(|sim_world| clear(&mut w, g2, sim_world));
        assert_eq!(w.u(a).active_group, None);
        w.arena.clone().edit(|sim_world| dereference(&mut w, g2, sim_world));
        w.arena.clone().edit(|sim_world| dereference(&mut w, sel, sim_world));
    }
    assert_eq!((w.refs(a), w.refs(b), w.refs(c)), (0, 0, 0));
}

#[test]
fn clusters_split_by_continent_air_and_distance() {
    let mut w = World::default();
    let near1 = w.unit(UnitHandle::fixture(0x10), 1, ClassId::new(7), 0);
    let near2 = w.unit(UnitHandle::fixture(0x20), 2, ClassId::new(7), 0);
    let far = w.unit(UnitHandle::fixture(0x30), 3, ClassId::new(7), 0);
    let flyer = w.unit(UnitHandle::fixture(0x40), 4, ClassId::new(7), 0);
    let building = w.unit(UnitHandle::fixture(0x50), 5, ClassId::new(7), 0);
    w.u(near1).tile = Some((10, 10));
    w.u(near2).tile = Some((12, 13));
    w.u(far).tile = Some((40, 40));
    w.u(flyer).domains = Domains::AIR;
    w.u(building).land_building = true;
    let clusters = clusters_in(&w, &[near1, near2, far, flyer, building], 10, true);
    assert_eq!(clusters.len(), 4);
    // from the last unit: the far one first, then near2 with near1 joining it
    assert_eq!((clusters[0].kind, clusters[0].units.clone()), (1, [far].to_vec()));
    assert_eq!((clusters[1].kind, clusters[1].units.clone()), (1, [near2, near1].to_vec()));
    assert_eq!((clusters[1].left, clusters[1].right, clusters[1].top, clusters[1].bottom), (10, 12, 10, 13));
    assert_eq!((clusters[2].kind, clusters[2].units.clone()), (3, [building].to_vec()));
    assert_eq!((clusters[3].kind, clusters[3].units.clone()), (2, [flyer].to_vec()));
    // other terrain flags make another cluster
    w.flags.insert(near1.raw_u64(), [0; 17]);
    let clusters = clusters_in(&w, &[near1, near2], 10, true);
    assert_eq!(clusters.len(), 2);
}

#[test]
fn path_requests_borrow_location_goals_but_resample_tiles_after_dispatch() {
    use crate::units::location::EeUnitsLocationGoal;
    let mut w = World { immediate: true, ..Default::default() };
    let unit = w.unit(UnitHandle::fixture(0x10), 1, ClassId::new(7), 0);
    let group = w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Active, Some(PLAYER), 0, sim_world));
    w.arena.clone().edit(|sim_world| add(&mut w, group, unit, sim_world));
    w.move_on_goal = Some((group, unit));
    let goal = w.update_world(|world| {
        let goals = world.goals_mut();
        let id = goals.alloc(EEUnitGoalKind::kGoalLocation, false, 0);
        goals.get_mut(id).unwrap().state =
            crate::world::GoalKind::Location(EeUnitsLocationGoal { location: [12.75, 16.5, 1.], ..Default::default() });
        id
    });
    w.arena.clone().edit(|sim_world| set_goal_raw(&w, group, Some(goal), sim_world));
    w.arena.clone().edit(|sim_world| request_all_paths(&mut w, group, sim_world));
    assert!(w.move_on_goal.is_some());
    assert_eq!(w.log, ["request 16 (1, 1) (12, 16)"]);
    w.arena.clone().edit(|sim_world| set_goal_raw(&w, group, None, sim_world));
    w.arena.clone().edit(|sim_world| request_all_paths(&mut w, group, sim_world));
    assert_eq!(w.log[1], "request 16 (31, 1) (9, 3)");
    assert!(w.move_on_goal.is_none());
}

#[test]
fn a_second_cluster_uses_the_tile_after_immediate_delivery() {
    let mut w = World { immediate: true, ..Default::default() };
    let a = w.unit(UnitHandle::fixture(0x10), 1, ClassId::new(7), 0);
    let b = w.unit(UnitHandle::fixture(0x20), 2, ClassId::new(7), 0);
    w.u(b).tile.as_mut().unwrap().0 = 40;
    let g = w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Active, Some(PLAYER), 0, sim_world));
    w.arena.clone().edit(|sim_world| add(&mut w, g, a, sim_world));
    w.arena.clone().edit(|sim_world| add(&mut w, g, b, sim_world));
    w.move_on_delivery = Some((b, 55));
    w.arena.clone().edit(|sim_world| request_all_paths(&mut w, g, sim_world));
    assert_eq!(w.log, ["request 16 (1, 1) (9, 3)", "request 16 (55, 2) (9, 3)"]);
    assert!(w.inspect(|world, _| world.path_requests.is_empty()));
    w.arena.clone().edit(|sim_world| clear(&mut w, g, sim_world));
    w.arena.clone().edit(|sim_world| dereference(&mut w, g, sim_world));
}

#[test]
fn missing_request_does_not_install_a_null_path() {
    let mut w = World::default();
    let unit = w.unit(UnitHandle::fixture(0x10), 1, ClassId::new(7), 0);
    let g = w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Active, Some(PLAYER), 0, sim_world));
    w.arena.clone().edit(|sim_world| add(&mut w, g, unit, sim_world));
    assert!(w
        .arena
        .clone()
        .edit(|sim_world| w.prepare_path(g, PathWork::Reply(PathRequest::default()), None, sim_world))
        .is_none());
    w.inspect(|world, _| assert!(requests(world, g).is_empty()));
}

#[test]
fn live_group_finishes_requests_even_without_a_path_manager() {
    use crate::units::group_host::OwnedGroups;
    use crate::world::game_hooks::TestOwner;
    let owner = TestOwner::default();
    let arena: &dyn crate::world::game_hooks::GameWorld = &owner;
    let mut host = OwnedGroups::for_owner(arena);
    let (group, request, path) = arena.update(|world| {
        let mut member = Box::new(crate::world::Unit::new(true));
        member.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
        let (_, unit) = world.units_mut().insert(member, true);
        let group = detached(world, &[unit]);
        let cluster = Cluster { units: vec![unit], flags: [2; 17], ..Default::default() };
        let request = ClusterRequest::prepare(world, world, group, &cluster);
        let path = request::from_record_in(world, RequestRecord::default());
        (group, request, path)
    });
    let crate::astar::pm::PathCall::RequestPath { flags, .. } = request.call((2, 1)) else { unreachable!() };
    assert_eq!(flags.flags, [true; 17]);
    assert!(arena
        .update(|sim_world| host.request_cluster(group, request, (2, 1), &mut ClusterBatch::default(), sim_world))
        .is_none());
    arena.inspect(|world| {
        assert!(requests(world, group).is_empty());
        assert_eq!(request::get_in(world, path).unwrap().references(), 1);
    });
    arena.update(|sim_world| host.cancel_and_release(path, sim_world));
    assert!(arena.inspect(|world| request::get_in(world, path).is_none()));
}

#[test]
fn immediate_paths_deliver_in_order_and_release_after_membership_changes() {
    let mut w = World { immediate: true, ..Default::default() };
    let a = w.unit(UnitHandle::fixture(0x10), 1, ClassId::new(7), 0);
    let b = w.unit(UnitHandle::fixture(0x20), 2, ClassId::new(7), 0);
    let g = w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Active, Some(PLAYER), 0, sim_world));
    w.arena.clone().edit(|sim_world| add(&mut w, g, a, sim_world));
    w.arena.clone().edit(|sim_world| add(&mut w, g, b, sim_world));
    w.remove_on_delivery = Some((g, b));
    w.arena.clone().edit(|sim_world| request_all_paths(&mut w, g, sim_world));
    assert_eq!(w.group_paths.iter().map(|p| p.0).collect::<Vec<_>>(), [a.raw_u64(), b.raw_u64()]);
    w.inspect(|world, _| {
        assert!(requests(world, g).is_empty());
        assert_eq!(units(world, g), [a]);
        assert!(world.path_requests.is_empty());
    });
    w.arena.clone().edit(|sim_world| dereference(&mut w, g, sim_world));
}

#[test]
fn path_requests_wait_follow_and_cancel() {
    let mut w = World::default();
    let a = w.unit(UnitHandle::fixture(0x10), 1, ClassId::new(7), 0);
    let b = w.unit(UnitHandle::fixture(0x20), 2, ClassId::new(7), 0);
    let g = w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Active, Some(PLAYER), 0, sim_world));
    {
        w.arena.clone().edit(|sim_world| add(&mut w, g, a, sim_world));
        w.arena.clone().edit(|sim_world| add(&mut w, g, b, sim_world));
        w.update_world(|world| {
            let id = formation_of_in(world, g);
            let f = crate::formations::units::formation_fields_mut_in(world, id);
            f.heading = 1.5;
            f.b5c = false;
            f.orientation = [[0.5; 4]; 4];
        });
        w.arena.clone().edit(|sim_world| set_goal_raw(&w, g, Some(GoalId::fixture(0x77)), sim_world));
        let members = w.inspect(|world, _| units(world, g));
        assert!(w.arena.clone().edit(|sim_world| request_paths(&mut w, g, &members, sim_world)));
        assert_eq!(w.log[0], "request 16 (2, 2) (9, 3)");
        let r = w.inspect(|world, _| requests(world, g));
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].0, 41);
        assert_eq!(r[0].1.unit_ids, vec![1, 2], "the cluster's units (from the last) reversed");
        let path = r[0].1.path.unwrap();
        assert_eq!(w.path_refs(path), 1, "the request's reference");
        assert_eq!(w.inspect(|world, _| path_of_unit(world, g, 1)), Some(path));
        // not found yet: kept; found: followed and dropped
        w.arena.clone().edit(|sim_world| move_along_found_paths(&mut w, g, sim_world));
        assert_eq!(w.inspect(|world, _| requests(world, g)).len(), 1);
        w.update_world(|world| {
            let id = path;
            world.path_requests.get_mut(id).unwrap().r.done = true;
        });
        w.arena.clone().edit(|sim_world| move_along_found_paths(&mut w, g, sim_world));
        assert!(w.inspect(|world, _| requests(world, g)).is_empty());
        assert_eq!(w.path_refs(path), 0);
        // the units by id from the last: b then a; the inner steps' centres (1.5, 1.5) and (5.5, 2.5)
        assert_eq!(w.group_paths.len(), 2);
        assert_eq!(w.group_paths[0].0, a.raw_u64());
        assert_eq!(w.group_paths[0].1.len(), 2);
        // removing every unit of a request cancels it
        w.arena.clone().edit(|sim_world| request_all_paths(&mut w, g, sim_world));
        let path = w.inspect(|world, _| requests(world, g))[0].1.path.unwrap();
        w.arena.clone().edit(|sim_world| remove_unit(&mut w, g, a, sim_world));
        w.arena.clone().edit(|sim_world| remove_unit(&mut w, g, b, sim_world));
        assert!(w.inspect(|world, _| requests(world, g)).is_empty());
        assert!(w.log.contains(&format!("cancel {:#x}", path.to_raw())));
        assert_eq!(w.path_refs(path), 0);
        w.arena.clone().edit(|sim_world| dereference(&mut w, g, sim_world));
    }
}

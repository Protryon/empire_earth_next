//! The group objects over a mock world (group_obj.rs): the kinds' adds and removals, the type counts and kind flags,
//! the reference counts, the selection's sort, save, load and repair, the active group's fill, finish and path
//! requests, the clusters, and the active groups' save and restore.

// The mock host's methods call the world helpers through closures named for the world they take, as the game host
// does; calling them in place keeps that shape.
#![allow(clippy::redundant_closure_call)]

use super::group_obj::*;
use crate::astar::{
    pm::{EePathRequestRecord, RequestRecord},
    request,
};
use crate::ids::GroupId;
use crate::ids::{GoalId, PlayerHandle, PlayerKey, UnitHandle, UnitHandleKey};
use crate::units::player_body::{PlayerBodyHost, RepairRecords};
use crate::units::player_lists::{ListOp, PlayerList};
use crate::units::save_prim::{Primitive, SaveIo};
use crate::world::group::GroupKind;
use std::collections::{BTreeMap, VecDeque};

const PLAYER: u64 = 0x5000;
const OTHER_PLAYER: u64 = 0x5100;

#[derive(Default)]
struct World {
    arena: std::sync::Arc<crate::world::game_hooks::TestOwner>,
    areas_shown: bool,
    units: BTreeMap<u64, GroupUnit>,
    refs: BTreeMap<u64, i32>,
    append_on_release: Option<(GroupId, u64)>,
    append_on_delete: Option<(GroupId, u64)>,
    reverse_on_notice: Option<GroupId>,
    switch_on_notice: Option<(usize, u64)>,
    flags: BTreeMap<u64, [u8; 17]>,
    remove_on_delivery: Option<(GroupId, u64)>,
    move_on_delivery: Option<(u64, i64)>,
    move_on_goal: Option<(GroupId, u64)>,
    next_path: i32,
    immediate: bool,
    slot_spacing: Option<f32>,
    group_paths: Vec<(u64, Vec<[f32; 3]>)>,
    log: Vec<String>,
    current: u64,
    selected: u64,
    hot_keys: Vec<u64>,
    slot_reads: std::cell::Cell<usize>,
    lists: BTreeMap<(u64, GroupList), Vec<GroupId>>,
    keeps: BTreeMap<u32, bool>,
    selections: [u64; 2],
    viewed: u64,
    sees_all: bool,
    hidden: Option<u64>,
    acks: (i32, i32),
    // the player's bodies (player_body.rs)
    body_answers: BTreeMap<&'static str, VecDeque<i64>>,
    complex_order: Vec<u64>,
    body_lists: BTreeMap<PlayerList, Vec<u64>>,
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
                    if let Some(path) = h
                        .change_membership(unit.raw_u64(), Membership::Remove(group), sim_world)
                        .filter(|&path| path != 0)
                    {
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
    fn change_membership(&mut self, unit: u64, change: Membership, sim_world: &mut crate::World) -> Option<u64> {
        let id = self.units.get_mut(&unit).map_or(0, |u| {
            u.active_group = change.link();
            u.id
        });
        (|world: &mut crate::World| change.apply(world, id))(sim_world)
    }

    fn store_path(&self, id: i32, done: bool, path: Vec<[i32; 2]>) -> u64 {
        let record = RequestRecord { r: EePathRequestRecord { id, done, ..Default::default() }, path };
        self.update_world(|world| request::from_record_in(world, record))
    }
    fn path_refs(&self, path: u64) -> u32 {
        self.inspect(|world, _| request::get_in(world, path).map_or(0, request::PathRequest::references))
    }
    fn unit(&mut self, handle: u64, id: u32, unit_type: i64, kind_flags: i64) -> u64 {
        self.units.insert(
            handle,
            GroupUnit {
                id,
                hit_points: 10,
                valid: true,
                has_tile: true,
                tile_x: (id % 7) as i64,
                tile_y: (id % 5) as i64,
                location: [id as f32, id as f32 * 2.0, 0.0],
                player: PlayerHandle::from_u64(PLAYER),
                complex: UnitHandle::from_u64(handle),
                class: crate::ids::UnitClassHandle::from_u64(0x100 + unit_type as u64),
                unit_type,
                kind_flags,
                category: 1,
                stats: 0x200 + unit_type as u64,
                max_hit_points: 10,
                max_velocity: unit_type as f32,
                ..Default::default()
            },
        );
        handle
    }
    fn u(&mut self, handle: u64) -> &mut GroupUnit {
        self.units.get_mut(&handle).unwrap()
    }
    fn refs(&self, handle: u64) -> i32 {
        self.refs.get(&handle).copied().unwrap_or(0)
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
    fn player_id(&self, player: impl PlayerKey) -> u32 {
        (PlayerHandle::opt_u64(player.key()) >> 8) as u32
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
            active: GroupId::from_raw(self.selections[0]),
            selected: GroupId::from_raw(self.selections[1]),
            hot_keys: std::array::from_fn(|i| self.hot_keys.get(i).copied().and_then(GroupId::from_raw)),
        }
    }
    fn world_players(&self) -> Vec<Option<PlayerHandle>> {
        vec![PlayerHandle::from_u64(PLAYER), None]
    }
    fn player_groups(&self, player: impl PlayerKey, list: GroupList) -> &[crate::ids::GroupId] {
        self.lists.get(&(PlayerHandle::opt_u64(player.key()), list)).map_or(&[], Vec::as_slice)
    }
    fn terrain_flags(&self, unit: impl UnitHandleKey) -> [u8; 17] {
        self.flags.get(&UnitHandle::opt_u64(unit.key())).copied().unwrap_or([1; 17])
    }
    fn continent_of(&self, unit: impl UnitHandleKey) -> u16 {
        (self.units[&UnitHandle::opt_u64(unit.key())].tile_x % 2) as u16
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
        self.hot_keys.get(index as usize).copied().and_then(GroupId::from_raw)
    }
    fn viewed_unit(&self, _player: impl PlayerKey) -> Option<UnitHandle> {
        UnitHandle::from_u64(self.viewed)
    }
    fn selection_pair(&self, _player: impl PlayerKey) -> SelectionPair {
        SelectionPair { active: GroupId::from_raw(self.selections[0]), selected: GroupId::from_raw(self.selections[1]) }
    }
    fn area_effect_radius(&self, _template: i64) -> f32 {
        2.0
    }
    fn current_selection(&self) -> Option<(PlayerHandle, u64)> {
        Some((PlayerHandle::from_u64(self.current)?, self.selected))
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
                        self.u(add.unit.raw_u64()).active_group = Some(group);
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
            add(self, group, UnitHandle::from_u64(extra).unwrap(), sim_world);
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
            kind: 1,
            revs: -1,
            unlimited: false,
            modifier: None,
            flags,
        } = cluster.call(to)
        else {
            panic!("expected group path request")
        };
        assert_eq!(flags.player, 0);
        self.log.push(format!("request {player} {from:?} {to:?}"));
        self.next_path += 1;
        let path = request::from_record_in(
            sim_world,
            RequestRecord {
                r: EePathRequestRecord { id: 40 + self.next_path, done: self.immediate, ..Default::default() },
                path: vec![[from.0, from.1], [1, 1], [5, 2], [to.0, to.1]],
            },
        );
        self.prepare_path(g, cluster.reply(path), Some(batch), sim_world)
    }
    fn cancel_and_release(&mut self, path: u64, sim_world: &mut crate::World) {
        self.log.push(format!("cancel {path:#x}"));
        (|world: &mut crate::World| request::release_in(world, path))(sim_world);
    }
    fn set_group_path(&mut self, unit: UnitHandle, points: &[[f32; 3]], sim_world: &mut crate::World) {
        self.group_paths.push((unit.raw_u64(), points.to_vec()));
        if let Some((member, x)) = self.move_on_delivery.take() {
            self.u(member).tile_x = x;
        }
        if let Some((group, member)) = self.remove_on_delivery.take() {
            remove_unit(self, group, UnitHandle::from_u64(member).unwrap(), sim_world);
        }
    }
    fn post_selection(&mut self, _: &mut crate::World) {
        self.log.push("post selection".into());
    }
    fn post_saved_group(&mut self, index: i32, sim_world: &mut crate::World) {
        self.log.push(format!("post saved {index}"));
        if let Some((slot, group)) = self.switch_on_notice.take() {
            self.hot_keys[slot] = group;
            self.current = OTHER_PLAYER;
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
            self.lists.remove(&(player.raw_u64(), GroupList::Running));
        }
    }
    fn player_groups_push(
        &mut self,
        player: PlayerHandle,
        list: GroupList,
        group: crate::ids::GroupId,
        _sim_world: &mut crate::World,
    ) {
        self.lists.entry((player.raw_u64(), list)).or_default().push(group);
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
            self.u(unit).tile_x = 31;
            (|world: &mut crate::World| world.groups_mut().get_mut(group).unwrap().units.clear())(sim_world);
        }
        [9.5, 3.25, 0.0]
    }
    fn delete_goal(&mut self, goal: GoalId, sim_world: &mut crate::World) {
        self.log.push(format!("delete goal {goal:#x}", goal = GoalId::tag(goal)));
        if let Some((g, unit)) = self.append_on_delete.take() {
            add(self, g, UnitHandle::from_u64(unit).unwrap(), sim_world);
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
    let a = first.update_world(|w| parent(w, PlayerHandle::from_u64(PLAYER)));
    let b = second.update_world(|w| parent(w, PlayerHandle::from_u64(OTHER_PLAYER)));
    assert_eq!(a, b);
    let split = first.update_world(|world| {
        let split = new_split_group(world, a);
        assert_eq!(player_of_in(world, split), PlayerHandle::from_u64(PLAYER));
        assert_ne!(split, a);
        split
    });
    assert_eq!(second.inspect(|other, _| player_of_in(other, split)), None);
}

#[test]
fn identical_group_handles_use_their_hosts_reference_counts_and_formations() {
    let mut first = World::default();
    let mut second = World::default();
    let a = first
        .arena
        .clone()
        .edit(|sim_world| new(&mut first, GroupKind::Saved, PlayerHandle::from_u64(PLAYER), 0, sim_world));
    let b = second
        .arena
        .clone()
        .edit(|sim_world| new(&mut second, GroupKind::Saved, PlayerHandle::from_u64(PLAYER), 0, sim_world));
    assert_eq!(a, b);

    first.arena.clone().edit(|sim_world| reference_in(&first, a, sim_world));
    first.update_world(|world| {
        crate::formations::units::replace_group_in(world, a, crate::formations::units::FormationSource::New(6))
    });
    assert_eq!(first.inspect(|w, _| (references(w, a), marker_formation(w, a))), (2, 6));
    assert_eq!(second.inspect(|w, _| (references(w, b), marker_formation(w, b))), (1, 0));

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
    let first = w.unit(0x10, 1, 7, 1);
    let second = w.unit(0x20, 2, 8, 2);
    let group =
        w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Saved, PlayerHandle::from_u64(PLAYER), 4, sim_world));
    w.arena.clone().edit(|sim_world| add(&mut w, group, UnitHandle::from_u64(first).unwrap(), sim_world));
    w.arena.clone().edit(|sim_world| add(&mut w, group, UnitHandle::from_u64(second).unwrap(), sim_world));
    w.log.clear();
    w.reverse_on_notice = Some(group);
    w.keeps.insert(1, false);
    w.arena.clone().edit(|sim_world| keep(&mut w, group, 0, sim_world));
    assert_eq!(w.log, ["post saved 4"]);
    assert_eq!(w.inspect(|world, _| units(world, group)), UnitHandle::known([second]));
    assert_eq!(w.inspect(|world, _| type_counts(world, group)), [(8, 1)]);
    assert_eq!((w.refs(first), w.refs(second)), (0, 1));
    w.arena.clone().edit(|sim_world| dereference(&mut w, group, sim_world));
}

#[test]
fn a_hot_key_group_counts_types_and_kind_flags_and_tells_the_interface() {
    let mut w = World::default();
    let a = w.unit(0x10, 1, 7, 0b01);
    let b = w.unit(0x20, 2, 7, 0b10);
    let c = w.unit(0x30, 3, 9, 0b100);
    let g =
        w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Saved, PlayerHandle::from_u64(PLAYER), 4, sim_world));
    {
        assert_eq!(w.inspect(|world, _| marker_formation(world, g)), 0);
        w.arena.clone().edit(|sim_world| add(&mut w, g, UnitHandle::from_u64(a).unwrap(), sim_world));
        w.arena.clone().edit(|sim_world| add(&mut w, g, UnitHandle::from_u64(b).unwrap(), sim_world));
        w.arena.clone().edit(|sim_world| add(&mut w, g, UnitHandle::from_u64(c).unwrap(), sim_world));
        // only the first add posts (the group's first unit)
        assert_eq!(w.log, vec!["post saved 4"]);
        assert_eq!(w.inspect(|world, _| kind_flags_of(world, g)), 0b111);
        assert_eq!(w.inspect(|world, _| type_counts(world, g)), vec![(7, 2), (9, 1)]);
        assert_eq!((w.refs(a), w.refs(b), w.refs(c)), (1, 1, 1));
        // a dead unit is not taken
        let d = w.unit(0x40, 4, 9, 0);
        w.u(d).hit_points = 0;
        w.arena.clone().edit(|sim_world| add(&mut w, g, UnitHandle::from_u64(d).unwrap(), sim_world));
        assert_eq!(w.inspect(|world, _| len(world, g)), 3);
        // removing the last of a type recomputes the flags; the first unit's removal posts first
        w.arena.clone().edit(|sim_world| remove_unit(&mut w, g, UnitHandle::from_u64(c).unwrap(), sim_world));
        assert_eq!(w.inspect(|world, _| kind_flags_of(world, g)), 0b011);
        assert_eq!(w.inspect(|world, _| type_counts(world, g)), vec![(7, 2)]);
        w.arena.clone().edit(|sim_world| remove_unit(&mut w, g, UnitHandle::from_u64(a).unwrap(), sim_world));
        assert_eq!(w.log.last().unwrap(), "post saved 4");
        assert_eq!(w.inspect(|world, _| kind_flags_of(world, g)), 0b011, "a type still counted keeps the flags");
        assert_eq!(w.inspect(|world, _| units(world, g)), UnitHandle::known([b]));
        // validate drops a unit given away and posts again when the first went
        w.u(b).player = PlayerHandle::from_u64(OTHER_PLAYER);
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
    let old = w.unit(0x10, 1, 4, 1);
    let more = w.unit(0x20, 3, 7, 2);
    let active = w
        .arena
        .clone()
        .edit(|sim_world| new(&mut w, GroupKind::Selected, PlayerHandle::from_u64(PLAYER), 0, sim_world));
    let selected = w
        .arena
        .clone()
        .edit(|sim_world| new(&mut w, GroupKind::Selected, PlayerHandle::from_u64(PLAYER), 0, sim_world));
    w.selections = [active.to_raw(), selected.to_raw()];
    w.viewed = old;
    w.arena.clone().edit(|sim_world| add(&mut w, active, UnitHandle::from_u64(old).unwrap(), sim_world));
    w.arena.clone().edit(|sim_world| add(&mut w, selected, UnitHandle::from_u64(old).unwrap(), sim_world));
    w.append_on_release = Some((active, more));
    assert_eq!(
        w.arena.clone().edit(|sim_world| copy_player_selection(
            &mut w,
            PlayerHandle::from_u64(PLAYER).unwrap(),
            sim_world
        )),
        UnitHandle::from_u64(old)
    );
    assert_eq!(w.inspect(|world, _| units(world, selected)), UnitHandle::known([old, more]));
    assert_eq!((w.refs(old), w.refs(more)), (2, 2));
    let mut bounds = [0.0; 4];
    w.inspect(|world, records| {
        selected_bounds_in(world, records, PlayerHandle::from_u64(PLAYER).unwrap(), &mut bounds)
    });
    assert_eq!(bounds, [6., 1., 3., 2.]);
    w.arena.clone().edit(|sim_world| dereference(&mut w, selected, sim_world));
    w.arena.clone().edit(|sim_world| dereference(&mut w, active, sim_world));
    assert_eq!((w.refs(old), w.refs(more)), (0, 0));
}

#[test]
fn a_selection_adds_once_sorts_and_stamps_its_changes() {
    let mut w = World::default();
    let a = w.unit(0x10, 5, 7, 0);
    let b = w.unit(0x20, 2, 7, 0);
    let c = w.unit(0x30, 3, 9, 0);
    w.u(c).range = 4.0;
    w.u(b).hit_points = 1; // wounded: after the healthy one of its class
    let g = w
        .arena
        .clone()
        .edit(|sim_world| new(&mut w, GroupKind::Selected, PlayerHandle::from_u64(PLAYER), 0, sim_world));
    w.current = PLAYER;
    w.selected = g.to_raw();
    {
        let clock = w.inspect(|world, _| world.shared.clock.clone());
        clock.set_presentation_ms(1);
        w.arena.clone().edit(|sim_world| add(&mut w, g, UnitHandle::from_u64(a).unwrap(), sim_world));
        clock.set_presentation_ms(2);
        w.arena.clone().edit(|sim_world| add(&mut w, g, UnitHandle::from_u64(a).unwrap(), sim_world));
        assert_eq!(w.inspect(|world, _| change_time_of(world, g)), 1);
        w.arena.clone().edit(|sim_world| add(&mut w, g, UnitHandle::from_u64(b).unwrap(), sim_world));
        clock.set_presentation_ms(3);
        w.arena.clone().edit(|sim_world| add(&mut w, g, UnitHandle::from_u64(c).unwrap(), sim_world));
        assert_eq!(w.inspect(|world, _| len(world, g)), 3);
        assert!(w.inspect(|world, _| needs_sort_of(world, g)));
        assert_eq!(w.log.iter().filter(|l| *l == "post selection").count(), 3);
        assert_eq!(w.inspect(|world, _| change_time_of(world, g)), 3);
        w.update_world(|world| w.order_members(g, MemberOrder::Selection, world));
        // range 0 before range 4; in class 7 the healthy unit 5 before the wounded unit 2
        assert_eq!(w.inspect(|world, _| units(world, g)), UnitHandle::known([a, b, c]));
        assert!(!w.inspect(|world, _| needs_sort_of(world, g)));
        // a copy moves the references and keeps the counts
        let copy = w
            .arena
            .clone()
            .edit(|sim_world| new(&mut w, GroupKind::Selected, PlayerHandle::from_u64(PLAYER), 0, sim_world));
        w.arena.clone().edit(|sim_world| copy_selection(&mut w, copy, g, sim_world));
        assert_eq!(w.inspect(|world, _| units(world, copy)), w.inspect(|world, _| units(world, g)));
        assert_eq!(w.refs(a), 2);
        assert_eq!(w.inspect(|world, _| unit_type_count(world, copy, 7)), 2);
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
    let small = GroupUnit { class: Some(crate::ids::UnitClassHandle::fixture(2)), scale: 1.0, unit_type: 9, ..base };
    let big = GroupUnit { class: Some(crate::ids::UnitClassHandle::fixture(3)), scale: 2.0, unit_type: 1, ..base };
    assert!(selection_less(&small, &big));
    let strong = GroupUnit { class: Some(crate::ids::UnitClassHandle::fixture(2)), melee: true, attack: 5.0, ..base };
    let weak = GroupUnit { class: Some(crate::ids::UnitClassHandle::fixture(3)), attack: 1.0, ..base };
    assert!(selection_less(&strong, &weak));
    let slow = GroupUnit { stats: 1, max_velocity: 1.0, ..base };
    let fast = GroupUnit { stats: 2, max_velocity: 2.0, ..base };
    assert!(velocity_less(&slow, &fast) && !velocity_less(&fast, &slow));
    let few = GroupUnit { stats: 1, hit_points: 2, ..base };
    assert!(velocity_less(&few, &slow));
}

/// A saved game's file of plain values.
#[derive(Default)]
struct File {
    values: VecDeque<(i32, i64, f32)>,
    paths: Vec<RequestRecord>,
    loaded: VecDeque<RequestRecord>,
}

impl SaveIo for File {
    fn transfer(&mut self, field: Primitive<'_>) -> i32 {
        use Primitive::*;
        match field {
            WriteU32(v) => self.values.push_back((0, i64::from(v), 0.0)),
            WriteI32(v) => self.values.push_back((1, i64::from(v), 0.0)),
            WriteF32(v) => self.values.push_back((2, 0, v)),
            WriteBool(v) => self.values.push_back((3, i64::from(v), 0.0)),
            read => {
                let Some((kind, i, f)) = self.values.pop_front() else { return 2 };
                match (kind, read) {
                    (0, ReadU32(out)) => *out = i as u32,
                    (1, ReadI32(out)) => *out = i as i32,
                    (2, ReadF32(out)) => *out = f,
                    (3, ReadBool(out)) => *out = i as u8 != 0,
                    (k, r) => panic!("unexpected group field {r:?} for stored type {k}"),
                }
            }
        }
        0
    }
}
impl SavedPaths for File {
    fn save_path(&mut self, path: &RequestRecord) {
        self.paths.push(path.clone());
    }
    fn load_path(&mut self) -> Result<RequestRecord, i32> {
        self.loaded.pop_front().ok_or(-92)
    }
}

#[test]
fn short_group_read_preserves_the_failed_id_slot_without_consuming_a_selection_index() {
    let mut w = World::default();
    let group = w
        .arena
        .clone()
        .edit(|sim_world| new(&mut w, GroupKind::Selected, PlayerHandle::from_u64(PLAYER), 0, sim_world));
    w.arena.clone().edit(|sim_world| set_saved_group_in(&w, group, 7, sim_world));
    let mut file = File::default();
    for word in [8, 2, 55] {
        assert_eq!(file.write_ulong(word), 0);
    }
    assert_eq!(w.update_world(|world| load(world, group, &mut file)), 2);
    w.inspect(|world, _| {
        assert!(units(world, group).is_empty());
        assert_eq!(world.groups().get(group).unwrap().saved_units, [55, 0]);
        assert_eq!(saved_group_of(world, group), 7);
    });
    w.update_world(|world| world.groups_mut().get_mut(group).unwrap().units.clear());
    w.arena.clone().edit(|sim_world| dereference(&mut w, group, sim_world));
}

#[test]
fn a_selection_saves_and_repairs_as_the_original() {
    let mut w = World::default();
    let a = w.unit(0x10, 11, 7, 0);
    let b = w.unit(0x20, 12, 7, 0);
    let hot =
        w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Saved, PlayerHandle::from_u64(PLAYER), 1, sim_world));
    let hot2 =
        w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Saved, PlayerHandle::from_u64(PLAYER), 2, sim_world));
    w.hot_keys = vec![hot.to_raw(), hot2.to_raw()];
    let g = w
        .arena
        .clone()
        .edit(|sim_world| new(&mut w, GroupKind::Selected, PlayerHandle::from_u64(PLAYER), 0, sim_world));
    let mut f = File::default();
    {
        w.arena.clone().edit(|sim_world| add(&mut w, g, UnitHandle::from_u64(a).unwrap(), sim_world));
        w.arena.clone().edit(|sim_world| add(&mut w, g, UnitHandle::from_u64(b).unwrap(), sim_world));
        w.arena.clone().edit(|sim_world| set_saved_group_in(&w, g, hot2.to_raw(), sim_world));
        assert_eq!(w.inspect(|world, records| save(world, records, g, &mut f)), 0);
        let v: Vec<i64> = f.values.iter().map(|x| x.1).collect();
        // the formation kind 0, two ids, the saved group's slot
        assert_eq!(v, vec![0, 2, 11, 12, 1]);
        let l = w
            .arena
            .clone()
            .edit(|sim_world| new(&mut w, GroupKind::Selected, PlayerHandle::from_u64(PLAYER), 0, sim_world));
        assert_eq!(w.update_world(|world| load(world, l, &mut f)), 0);
        assert_eq!(
            w.inspect(|world, _| world.groups().get(l).unwrap().saved_units.clone()),
            [11, 12],
            "ids until RepairPointers"
        );
        assert_eq!(w.inspect(|world, _| saved_group_of(world, l)) as usize, 1);
        w.selections[0] = l.to_raw();
        w.arena.clone().edit(|sim_world| {
            repair_pointers(&mut w, GroupSource::Active(PlayerHandle::from_u64(PLAYER).unwrap()), sim_world)
        });
        assert_eq!(w.inspect(|world, _| units(world, l)), UnitHandle::known([a, b]));
        // the adds forgot the saved group (AddIfAbsent): the repair reads index 0, as the original did
        assert_eq!(w.inspect(|world, _| saved_group_of(world, l)), hot.to_raw());
        // none saved: -1; an empty selection keeps it
        let e = w
            .arena
            .clone()
            .edit(|sim_world| new(&mut w, GroupKind::Selected, PlayerHandle::from_u64(PLAYER), 0, sim_world));
        let mut f2 = File::default();
        w.inspect(|world, records| save(world, records, e, &mut f2));
        assert_eq!(f2.values.back().unwrap().1, u32::MAX as i64);
        let e2 = w
            .arena
            .clone()
            .edit(|sim_world| new(&mut w, GroupKind::Selected, PlayerHandle::from_u64(PLAYER), 0, sim_world));
        w.update_world(|world| load(world, e2, &mut f2));
        w.arena.clone().edit(|sim_world| repair_pointers(&mut w, GroupSource::Known(e2), sim_world));
        assert_eq!(w.inspect(|world, _| saved_group_of(world, e2)), 0);
        for x in [g, l, e, e2, hot, hot2] {
            w.arena.clone().edit(|sim_world| dereference(&mut w, x, sim_world));
        }
    }
    assert_eq!((w.refs(a), w.refs(b)), (0, 0));
}

#[test]
fn fill_uses_the_original_limit_with_the_selection_sorted_after_goal_deletion() {
    let mut w = World::default();
    let first = w.unit(0x10, 2, 7, 0);
    let added = w.unit(0x20, 1, 7, 0);
    let selection = w
        .arena
        .clone()
        .edit(|sim_world| new(&mut w, GroupKind::Selected, PlayerHandle::from_u64(PLAYER), 0, sim_world));
    let group =
        w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Active, PlayerHandle::from_u64(PLAYER), 0, sim_world));
    w.arena.clone().edit(|sim_world| add(&mut w, selection, UnitHandle::from_u64(first).unwrap(), sim_world));
    w.arena.clone().edit(|sim_world| set_goal_raw(&w, group, Some(GoalId::fixture(0x77)), sim_world));
    w.append_on_delete = Some((selection, added));
    w.arena.clone().edit(|sim_world| fill(&mut w, group, selection, 0, 0, sim_world));
    assert!(w.append_on_delete.is_none());
    w.inspect(|world, _| {
        assert_eq!(units(world, selection), UnitHandle::known([added, first]));
        assert_eq!(units(world, group), UnitHandle::known([added]));
    });
    w.arena.clone().edit(|sim_world| clear(&mut w, group, sim_world));
    w.arena.clone().edit(|sim_world| dereference(&mut w, group, sim_world));
    w.arena.clone().edit(|sim_world| dereference(&mut w, selection, sim_world));
}

#[test]
fn an_active_group_fills_moves_members_and_finishes() {
    let mut w = World::default();
    let a = w.unit(0x10, 1, 7, 0);
    let b = w.unit(0x20, 2, 8, 0);
    let c = w.unit(0x30, 3, 9, 0);
    let sel = w
        .arena
        .clone()
        .edit(|sim_world| new(&mut w, GroupKind::Selected, PlayerHandle::from_u64(PLAYER), 0, sim_world));
    let g =
        w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Active, PlayerHandle::from_u64(PLAYER), 0, sim_world));
    {
        assert_eq!(w.inspect(|world, _| active_group_fields(world, g)).mAction, 5000);
        for u in [c, b, a] {
            w.arena.clone().edit(|sim_world| add(&mut w, sel, UnitHandle::from_u64(u).unwrap(), sim_world));
        }
        // slot 1 takes the odd ids, in the selection's order; sort 1 sorts them slowest first
        w.arena.clone().edit(|sim_world| fill(&mut w, g, sel, 1, 1, sim_world));
        assert_eq!(w.inspect(|world, _| units(world, g)), UnitHandle::known([a, c]));
        assert_eq!(w.u(a).active_group, Some(g));
        assert_eq!(w.inspect(|world, _| references(world, g)), 3, "its own and its two units'");
        // a second group taking the unit takes it out of the first
        let g2 = w
            .arena
            .clone()
            .edit(|sim_world| new(&mut w, GroupKind::Active, PlayerHandle::from_u64(PLAYER), 0, sim_world));
        w.lists.insert((PLAYER, GroupList::Running), vec![g]);
        w.arena.clone().edit(|sim_world| add_member(&mut w, g2, UnitHandle::from_u64(a).unwrap(), true, sim_world));
        assert_eq!(w.inspect(|world, _| units(world, g)), UnitHandle::known([c]));
        assert_eq!(w.u(a).active_group, Some(g2));
        assert_eq!(w.inspect(|world, _| references(world, g)), 2);
        assert_eq!(
            w.inspect(|world, records| active_group_in(
                world,
                records,
                PlayerHandle::from_u64(PLAYER),
                UnitHandle::from_u64(c).unwrap()
            )),
            Some(g)
        );
        w.lists.insert((PLAYER, GroupList::Pending), vec![g2, GroupId::from_parts(u32::MAX, 1)]);
        assert_eq!(
            w.inspect(|world, records| active_group_in(
                world,
                records,
                PlayerHandle::from_u64(PLAYER),
                UnitHandle::from_u64(a).unwrap()
            )),
            Some(g2)
        );
        w.lists.remove(&(PLAYER, GroupList::Pending));
        // the goal, the destinations, the finish
        w.arena.clone().edit(|sim_world| set_goal(&mut w, g, Some(GoalId::fixture(0xaa)), true, sim_world));
        assert!(
            w.inspect(|world, _| active_group_fields(world, g)).mIsQueued
                && w.inspect(|world, _| active_group_fields(world, g)).mMovesTogether
        );
        let id = w.snapshot(c).id;
        w.update_world(|world| tell_group(world, g, id, [1.0, 2.0, 3.0]));
        assert_eq!(w.inspect(|world, _| destinations(world, g)), vec![(3, [1.0, 2.0, 3.0])]);
        w.u(c).hit_points = 0;
        w.arena.clone().edit(|sim_world| drain_validation(&mut w, GroupValidation::single(g), sim_world));
        assert_eq!(w.inspect(|world, _| len(world, g)), 0);
        assert!(w.inspect(|world, _| destinations(world, g)).is_empty());
        assert!(w.inspect(|world, _| active_group_fields(world, g)).mIsFinished);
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
    let near1 = w.unit(0x10, 1, 7, 0);
    let near2 = w.unit(0x20, 2, 7, 0);
    let far = w.unit(0x30, 3, 7, 0);
    let flyer = w.unit(0x40, 4, 7, 0);
    let building = w.unit(0x50, 5, 7, 0);
    w.u(near1).tile_x = 10;
    w.u(near1).tile_y = 10;
    w.u(near2).tile_x = 12;
    w.u(near2).tile_y = 13;
    w.u(far).tile_x = 40;
    w.u(far).tile_y = 40;
    w.u(flyer).domains = 1;
    w.u(building).land_building = true;
    let clusters = clusters_in(
        &w,
        &[
            UnitHandle::from_u64(near1).unwrap(),
            UnitHandle::from_u64(near2).unwrap(),
            UnitHandle::from_u64(far).unwrap(),
            UnitHandle::from_u64(flyer).unwrap(),
            UnitHandle::from_u64(building).unwrap(),
        ],
        10,
        true,
    );
    assert_eq!(clusters.len(), 4);
    // from the last unit: the far one first, then near2 with near1 joining it
    assert_eq!((clusters[0].kind, clusters[0].units.clone()), (1, UnitHandle::known([far]).to_vec()));
    assert_eq!((clusters[1].kind, clusters[1].units.clone()), (1, UnitHandle::known([near2, near1]).to_vec()));
    assert_eq!((clusters[1].left, clusters[1].right, clusters[1].top, clusters[1].bottom), (10, 12, 10, 13));
    assert_eq!((clusters[2].kind, clusters[2].units.clone()), (3, UnitHandle::known([building]).to_vec()));
    assert_eq!((clusters[3].kind, clusters[3].units.clone()), (2, UnitHandle::known([flyer]).to_vec()));
    // other terrain flags make another cluster
    w.flags.insert(near1, [0; 17]);
    let clusters =
        clusters_in(&w, &[UnitHandle::from_u64(near1).unwrap(), UnitHandle::from_u64(near2).unwrap()], 10, true);
    assert_eq!(clusters.len(), 2);
}

#[test]
fn path_requests_borrow_location_goals_but_resample_tiles_after_dispatch() {
    use crate::units::location::{EeUnitsLocationGoal, GOAL_LOCATION};
    let mut w = World { immediate: true, ..Default::default() };
    let unit = w.unit(0x10, 1, 7, 0);
    let group =
        w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Active, PlayerHandle::from_u64(PLAYER), 0, sim_world));
    w.arena.clone().edit(|sim_world| add(&mut w, group, UnitHandle::from_u64(unit).unwrap(), sim_world));
    w.move_on_goal = Some((group, unit));
    let goal = w.update_world(|world| {
        let goals = world.goals_mut();
        let id = goals.alloc(GOAL_LOCATION, false, 0);
        goals.get_mut(id).unwrap().state =
            crate::world::GoalKind::Location(EeUnitsLocationGoal { location: [12.75, 16.5, 1.], ..Default::default() });
        id
    });
    w.arena.clone().edit(|sim_world| set_goal_raw(&w, group, Some(goal), sim_world));
    w.arena.clone().edit(|sim_world| request_all_paths(&mut w, group, sim_world));
    assert!(w.move_on_goal.is_some());
    assert_eq!(w.log, ["request 80 (1, 1) (12, 16)"]);
    w.arena.clone().edit(|sim_world| set_goal_raw(&w, group, None, sim_world));
    w.arena.clone().edit(|sim_world| request_all_paths(&mut w, group, sim_world));
    assert_eq!(w.log[1], "request 80 (31, 1) (9, 3)");
    assert!(w.move_on_goal.is_none());
}

#[test]
fn a_second_cluster_uses_the_tile_after_immediate_delivery() {
    let mut w = World { immediate: true, ..Default::default() };
    let a = w.unit(0x10, 1, 7, 0);
    let b = w.unit(0x20, 2, 7, 0);
    w.u(b).tile_x = 40;
    let g =
        w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Active, PlayerHandle::from_u64(PLAYER), 0, sim_world));
    w.arena.clone().edit(|sim_world| add(&mut w, g, UnitHandle::from_u64(a).unwrap(), sim_world));
    w.arena.clone().edit(|sim_world| add(&mut w, g, UnitHandle::from_u64(b).unwrap(), sim_world));
    w.move_on_delivery = Some((b, 55));
    w.arena.clone().edit(|sim_world| request_all_paths(&mut w, g, sim_world));
    assert_eq!(w.log, ["request 80 (1, 1) (9, 3)", "request 80 (55, 2) (9, 3)"]);
    assert!(w.inspect(|world, _| world.path_requests.is_empty()));
    w.arena.clone().edit(|sim_world| clear(&mut w, g, sim_world));
    w.arena.clone().edit(|sim_world| dereference(&mut w, g, sim_world));
}

#[test]
fn missing_request_does_not_install_a_null_path() {
    let mut w = World::default();
    let unit = w.unit(0x10, 1, 7, 0);
    let g =
        w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Active, PlayerHandle::from_u64(PLAYER), 0, sim_world));
    w.arena.clone().edit(|sim_world| add(&mut w, g, UnitHandle::from_u64(unit).unwrap(), sim_world));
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
        member.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        let (_, unit) = world.units_mut().insert(member, true);
        let group = detached(world, &[UnitHandle::from_u64(unit).unwrap()]);
        let cluster =
            Cluster { units: vec![UnitHandle::from_u64(unit).unwrap()], flags: [2; 17], ..Default::default() };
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
    let a = w.unit(0x10, 1, 7, 0);
    let b = w.unit(0x20, 2, 7, 0);
    let g =
        w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Active, PlayerHandle::from_u64(PLAYER), 0, sim_world));
    w.arena.clone().edit(|sim_world| add(&mut w, g, UnitHandle::from_u64(a).unwrap(), sim_world));
    w.arena.clone().edit(|sim_world| add(&mut w, g, UnitHandle::from_u64(b).unwrap(), sim_world));
    w.remove_on_delivery = Some((g, b));
    w.arena.clone().edit(|sim_world| request_all_paths(&mut w, g, sim_world));
    assert_eq!(w.group_paths.iter().map(|p| p.0).collect::<Vec<_>>(), [a, b]);
    w.inspect(|world, _| {
        assert!(requests(world, g).is_empty());
        assert_eq!(units(world, g), UnitHandle::known([a]));
        assert!(world.path_requests.is_empty());
    });
    w.arena.clone().edit(|sim_world| dereference(&mut w, g, sim_world));
}

#[test]
fn path_requests_wait_follow_and_cancel() {
    let mut w = World::default();
    let a = w.unit(0x10, 1, 7, 0);
    let b = w.unit(0x20, 2, 7, 0);
    let g =
        w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Active, PlayerHandle::from_u64(PLAYER), 0, sim_world));
    {
        w.arena.clone().edit(|sim_world| add(&mut w, g, UnitHandle::from_u64(a).unwrap(), sim_world));
        w.arena.clone().edit(|sim_world| add(&mut w, g, UnitHandle::from_u64(b).unwrap(), sim_world));
        w.update_world(|world| {
            let id = formation_of_in(world, g);
            let f = crate::formations::units::formation_fields_mut_in(world, id);
            f.mHeading = 1.5;
            f.mB5C = false;
            f.mOrientation = [[0.5; 4]; 4];
        });
        w.arena.clone().edit(|sim_world| set_goal_raw(&w, g, Some(GoalId::fixture(0x77)), sim_world));
        let members = w.inspect(|world, _| units(world, g));
        assert!(w.arena.clone().edit(|sim_world| request_paths(&mut w, g, &members, sim_world)));
        assert_eq!(w.log[0], "request 80 (2, 2) (9, 3)");
        let r = w.inspect(|world, _| requests(world, g));
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].0, 41);
        assert_eq!(r[0].1.unit_ids, vec![1, 2], "the cluster's units (from the last) reversed");
        let path = r[0].1.path;
        assert_eq!(w.path_refs(path), 1, "the request's reference");
        assert_eq!(w.inspect(|world, _| path_of_unit(world, g, 1)), path);
        // not found yet: kept; found: followed and dropped
        w.arena.clone().edit(|sim_world| move_along_found_paths(&mut w, g, sim_world));
        assert_eq!(w.inspect(|world, _| requests(world, g)).len(), 1);
        w.update_world(|world| {
            let id = crate::ids::PathRequestId::from_raw(path).unwrap();
            world.path_requests.get_mut(id).unwrap().r.done = true;
        });
        w.arena.clone().edit(|sim_world| move_along_found_paths(&mut w, g, sim_world));
        assert!(w.inspect(|world, _| requests(world, g)).is_empty());
        assert_eq!(w.path_refs(path), 0);
        // the units by id from the last: b then a; the inner steps' centres (1.5, 1.5) and (5.5, 2.5)
        assert_eq!(w.group_paths.len(), 2);
        assert_eq!(w.group_paths[0].0, a);
        assert_eq!(w.group_paths[0].1.len(), 2);
        // removing every unit of a request cancels it
        w.arena.clone().edit(|sim_world| request_all_paths(&mut w, g, sim_world));
        let path = w.inspect(|world, _| requests(world, g))[0].1.path;
        w.arena.clone().edit(|sim_world| remove_unit(&mut w, g, UnitHandle::from_u64(a).unwrap(), sim_world));
        w.arena.clone().edit(|sim_world| remove_unit(&mut w, g, UnitHandle::from_u64(b).unwrap(), sim_world));
        assert!(w.inspect(|world, _| requests(world, g)).is_empty());
        assert!(w.log.contains(&format!("cancel {path:#x}")));
        assert_eq!(w.path_refs(path), 0);
        w.arena.clone().edit(|sim_world| dereference(&mut w, g, sim_world));
    }
}

#[test]
fn copied_and_filled_groups_keep_the_source_formation_alive() {
    let mut w = World::default();
    let source =
        w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Saved, PlayerHandle::from_u64(PLAYER), 0, sim_world));
    let copied =
        w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Saved, PlayerHandle::from_u64(PLAYER), 1, sim_world));
    let active =
        w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Active, PlayerHandle::from_u64(PLAYER), 0, sim_world));
    w.update_world(|world| {
        crate::formations::units::replace_group_in(world, source, crate::formations::units::FormationSource::New(6))
    });
    w.arena.clone().edit(|sim_world| copy_units(&mut w, copied, source, sim_world));
    w.arena.clone().edit(|sim_world| fill(&mut w, active, copied, 1, 1, sim_world));
    w.arena.clone().edit(|sim_world| dereference(&mut w, source, sim_world));
    assert_eq!(w.inspect(|world, _| marker_formation(world, copied)), 6);
    w.arena.clone().edit(|sim_world| dereference(&mut w, copied, sim_world));
    assert_eq!(w.inspect(|world, _| marker_formation(world, active)), 6);
    w.arena.clone().edit(|sim_world| dereference(&mut w, active, sim_world));
}

// The receiving session has different handles and a live player bucket for each saved ID.
fn restore_roster(w: &World) -> (crate::world::view_tests::FakeWorld, PlayerHandle, [u64; 2]) {
    w.update_world(|world| {
        let mut player = Box::new(crate::world::Player::new());
        player.group_lists = Some(Default::default());
        let handles = [1u32, 2].map(|id| {
            let mut unit = Box::new(crate::world::Unit::new(true));
            unit.rts.mUnitID = id;
            unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
            let (slot, handle) = world.units_mut().insert(unit, true);
            world.units_mut().get_mut(slot).unwrap().unit.mComplexUnit = Some(slot);
            player.buckets[id as usize].first = handle as usize;
            player.buckets[id as usize].count = 1;
            handle
        });
        let player = world.register_unplaced_player(player);
        let mut header = crate::world::view_tests::FakeWorld::default();
        header.rts.mNumPlayers = 2;
        header.rts.mPlayers[0] = player.raw();
        (header, player, handles)
    })
}

fn publish_roster(w: &World, header: &crate::world::view_tests::FakeWorld) {
    w.update_world(|world| {
        crate::world::game_hooks::GameSession::publish(
            world,
            crate::world::WorldView::fixture(header).fixture_records(),
        )
    });
}

#[test]
fn a_saved_group_without_a_formation_releases_the_default() {
    let mut w = World::default();
    let (header, player, _) = restore_roster(&w);
    publish_roster(&w, &header);
    let mut restore = GroupRestore::new(vec![vec![SavedGroup::default()]]);
    let restored = w.update_world(|world| {
        assert!(restore.advance(world).is_none());
        let restored = world.player_groups(player.raw_u64(), GroupList::Running)[0];
        assert_eq!(formation_of_in(world, restored), None);
        restored
    });
    w.arena.clone().edit(|sim_world| dereference(&mut w, restored, sim_world));
}

#[test]
fn group_restore_resumes_after_last_reference_and_waits_before_publishing() {
    let mut w = World::default();
    let (mut header, player, [unit, second]) = restore_roster(&w);
    publish_roster(&w, &header);
    let old = w.update_world(|world| {
        let old = new_active_group(world, Some(player));
        world.units_mut().get_by_handle_mut(unit).unwrap().complex.mActiveGroup = Some(old);
        old
    });
    let mut saved = SavedGroup { units: vec![(1, true), (2, true)], ..Default::default() };
    for (key, done) in [(10, true), (11, false), (12, true), (13, false)] {
        let request = RequestRecord {
            r: EePathRequestRecord { id: key + 100, done, ..Default::default() },
            ..Default::default()
        };
        saved.requests.push(SavedRequest { key, request, ..Default::default() });
    }
    let gone = SavedGroup { requests: vec![SavedRequest::default()], ..Default::default() };
    let mut restore = GroupRestore::new(vec![vec![saved], vec![SavedGroup::default()], vec![gone]]);
    let Some(RestorePause::Destroy(clear)) = w.update_world(|world| restore.advance(world)) else {
        panic!("last old reference")
    };
    w.arena.clone().edit(|sim_world| destroy(&mut w, clear, sim_world));
    // Player slots stay frozen, but the second member must be looked up again.
    header.rts.mPlayers[1] = player.raw();
    publish_roster(&w, &header);
    w.update_world(|world| {
        assert!(world.groups().get(old).is_none());
        world.player_by_handle_mut(player).unwrap().buckets[2].count = 0;
        assert!(world.units().get_by_handle(second).is_some());
        // The first pending owner needs no pause. The second one must
        // displace an earlier waiter before publishing this group.
        request::register(world, 113, request::Attach::Observe(Box::new(|_, _, _| {})));
        let Some(RestorePause::Observe(_, 0)) = restore.advance(world) else {
            panic!("expected the previous owner of 113")
        };
        let mut waiting = request::begin_resolve(world);
        let Some(request::Attach::Group { group, key: 11 }) = waiting.remove(&111) else {
            panic!("first owner was not registered")
        };
        assert!(waiting.is_empty(), "displaced owner must see 113 absent");
        assert_eq!(requests(world, group).len(), 4);
        assert_eq!(units(world, group), UnitHandle::known([unit]));
        assert_eq!(world.snapshot(unit).active_group, Some(group));
        assert!(world.player_groups(player.raw_u64(), GroupList::Running).is_empty());
        request::register(world, 113, request::Attach::Group { group: GroupId::from_parts(902, 1), key: 8 });
        assert!(restore.advance(world).is_none());
        assert!(matches!(request::begin_resolve(world).remove(&113),
            Some(request::Attach::Group { group: owner, key: 13 }) if owner == group));
        assert_eq!(world.player_groups(player.raw_u64(), GroupList::Running).len(), 1);
        assert_eq!(world.player_groups(player.raw_u64(), GroupList::Pending).len(), 1);
        assert_eq!(world.path_requests.len(), 4, "missing players never allocate paths");
    });
}

#[test]
fn active_group_writer_freezes_only_the_group_currently_being_written() {
    struct Writer {
        groups: [u64; 2],
        file: File,
    }
    impl SaveIo for Writer {
        fn transfer(&mut self, field: Primitive<'_>) -> i32 {
            self.file.transfer(field)
        }
    }
    impl SavedPaths for Writer {
        fn before_group(&mut self, world: &mut crate::World) {
            if self.file.values.len() == 2 {
                for group in self.groups {
                    world.groups_mut().get_raw_mut(group).unwrap().fields.mAction = 72;
                }
            }
        }
        fn save_path(&mut self, path: &RequestRecord) {
            self.file.save_path(path);
        }
        fn load_path(&mut self) -> Result<RequestRecord, i32> {
            self.file.load_path()
        }
    }
    let mut w = World::default();
    let groups = [0, 1].map(|index| {
        w.arena
            .clone()
            .edit(|sim_world| new(&mut w, GroupKind::Active, PlayerHandle::from_u64(PLAYER), index, sim_world))
            .to_raw()
    });
    w.lists.insert((PLAYER, GroupList::Running), groups.map(|id| GroupId::from_raw(id).unwrap()).to_vec());
    w.update_world(|world| world.groups_mut().get_raw_mut(groups[0]).unwrap().fields.mAction = 71);
    let mut writer = Writer { groups, file: File::default() };
    w.arena.clone().edit(|sim_world| save_all(&mut w, &mut writer, sim_world));
    let lists = load_all(&mut writer.file).unwrap();
    assert_eq!((lists[0][0].action, lists[0][1].action), (71, 72));
}

#[test]
fn active_groups_save_load_and_restore() {
    let mut w = World::default();
    let a = w.unit(0x10, 1, 7, 0b1);
    let b = w.unit(0x20, 2, 9, 0b10);
    let g =
        w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Active, PlayerHandle::from_u64(PLAYER), 0, sim_world));
    {
        w.arena.clone().edit(|sim_world| add_member(&mut w, g, UnitHandle::from_u64(a).unwrap(), false, sim_world));
        let member = w.snapshot(b);
        w.arena.clone().edit(|sim_world| w.reference_unit(UnitHandle::from_u64(b).unwrap(), sim_world));
        w.update_world(|world| super::step::UnitStep::for_tick(world, b).append_member(g, &member, Append::Plain));
        use super::player::PlayerMutation;
        w.update_world(|world| {
            GroupOrder { group: g, action: Some(77), queued: Some(true), ..GroupOrder::new(g) }.apply_in(world)
        });
        let id = w.snapshot(b).id;
        w.update_world(|world| tell_group(world, g, id, [4.0, 5.0, 6.0]));
        w.update_world(|world| {
            world.groups_mut().get_mut(g).unwrap().fields.mSpeed = 2.5;
            let id = formation_of_in(world, g);
            let f = crate::formations::units::formation_fields_mut_in(world, id);
            f.mHeading = 1.5;
            f.mB5C = false;
            f.mOrientation = [[0.5; 4]; 4];
        });
        w.arena.clone().edit(|sim_world| set_goal_raw(&w, g, Some(GoalId::fixture(0x77)), sim_world));
        w.arena.clone().edit(|sim_world| request_all_paths(&mut w, g, sim_world));
        // Stale entries and non-active groups must not enter the stream.
        let stale = w.update_world(|world| detached(world, &[]));
        w.update_world(|world| free_detached(world, stale));
        let saved = w.update_world(|world| detached(world, &[]));
        w.lists.insert((PLAYER, GroupList::Running), vec![stale, g]);
        w.lists.insert((PLAYER, GroupList::Pending), vec![saved]);
        let mut f = File::default();
        w.arena.clone().edit(|sim_world| save_all(&mut w, &mut f, sim_world));
        w.update_world(|world| free_detached(world, saved));
        let path = w.inspect(|world, _| requests(world, g))[0].1.path;
        assert_eq!(f.paths, vec![w.inspect(|world, _| request::get_in(world, path).unwrap().record())]);
        let mut record = f.paths[0].clone();
        record.r.id = 99;
        f.loaded.push_back(record.clone());
        let before_load = w.inspect(|world, _| world.path_requests.len());
        let lists = load_all(&mut f).expect("loaded");
        assert_eq!(w.inspect(|world, _| world.path_requests.len()), before_load);
        assert!(f.values.is_empty(), "every value read back");
        assert_eq!(lists.len(), 4, "two players' running and pending lists");
        assert_eq!(lists[0].len(), 1);
        assert!(lists[1..].iter().all(Vec::is_empty));
        let s = &lists[0][0];
        assert_eq!(s.units, vec![(1, true), (2, false)]);
        assert_eq!(s.type_counts, vec![(7, 1), (9, 1)]);
        assert_eq!((s.kind_flags, s.action), (0b11, 77));
        assert_eq!(s.destinations, vec![(2, [4.0, 5.0, 6.0])]);
        assert_eq!(s.values[0], 2.5);
        assert_eq!(s.flags, [false, true, false, false]);
        assert_eq!(s.requests[0].unit_ids, vec![1, 2]);
        assert_eq!(s.formation.heading, 1.5);
        let saved = s.formation;
        let (header, player, [first, second]) = restore_roster(&w);
        publish_roster(&w, &header);
        let mut restore = GroupRestore::new(lists);
        let Some(request::Attach::Group { group, key: 41 }) = w.update_world(|world| {
            assert!(restore.advance(world).is_none());
            request::begin_resolve(world).remove(&99)
        }) else {
            panic!("request 99 must wait")
        };
        let r = group;
        w.update_world(|world| {
            assert!(restore.advance(world).is_none());
            assert_eq!(world.player_groups(player.raw_u64(), GroupList::Running), [group]);
            assert_eq!(units(world, r), UnitHandle::known([first, second]));
            assert_eq!(world.snapshot(first).active_group, Some(group));
            assert_eq!(world.snapshot(second).active_group, None);
        });
        assert_eq!(w.inspect(|world, _| type_counts(world, r)), vec![(7, 1), (9, 1)]);
        w.inspect(|world, _| {
            let id = formation_of_in(world, r);
            assert_ne!(id, formation_of_in(world, g));
            let f = crate::formations::units::formation_fields_in(world, id);
            assert_eq!(f.mOrientation.as_flattened(), &saved.orientation);
            assert_eq!(f.mHeading, saved.heading);
            assert_eq!(f.mCenter, saved.center);
            assert_eq!(f.mB5C, saved.b5c);
        });
        assert_eq!(w.inspect(|world, _| active_group_fields(world, r)).mAction, 77);
        assert!(w.inspect(|world, _| active_group_fields(world, r)).mIsQueued);
        assert_eq!(w.inspect(|world, _| destinations(world, r)), vec![(2, [4.0, 5.0, 6.0])]);
        let loaded = w.inspect(|world, _| requests(world, r))[0].1.path;
        assert_ne!(loaded, path);
        assert_eq!(w.inspect(|world, _| request::get_in(world, loaded).unwrap().record()), record);
        assert_eq!(w.path_refs(loaded), 1, "the group request's reference");
        // the search resolved: the rebuilt request replaces the loaded one; the wait's group reference released
        let rebuilt = w.store_path(99, false, vec![]);
        let before = w.inspect(|world, _| references(world, r));
        assert!(w.update_world(|world| path_resolved(world, r, 41, rebuilt)).is_none());
        assert_eq!(w.inspect(|world, _| requests(world, r))[0].1.path, rebuilt);
        assert_eq!(w.path_refs(loaded), 0);
        assert_eq!(w.inspect(|world, _| references(world, r)), before - 1);
    }
}

fn drain_validation(w: &mut World, mut validation: GroupValidation, sim_world: &mut crate::World) {
    while let Some(action) = validation.advance(sim_world) {
        action.deliver(w, sim_world);
    }
}

#[test]
fn the_players_groups_finish_release_and_validate() {
    let mut w = World::default();
    let a = w.unit(0x10, 1, 7, 0);
    let busy =
        w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Active, PlayerHandle::from_u64(PLAYER), 0, sim_world));
    {
        w.arena.clone().edit(|sim_world| add_member(&mut w, busy, UnitHandle::from_u64(a).unwrap(), false, sim_world));
        w.lists.insert((PLAYER, GroupList::Running), vec![busy]);
        // validation: a dead unit leaves the running group, which finishes
        w.selections = [
            w.arena
                .clone()
                .edit(|sim_world| new(&mut w, GroupKind::Selected, PlayerHandle::from_u64(PLAYER), 0, sim_world))
                .to_raw(),
            w.arena
                .clone()
                .edit(|sim_world| new(&mut w, GroupKind::Selected, PlayerHandle::from_u64(PLAYER), 0, sim_world))
                .to_raw(),
        ];
        w.hot_keys = (0..20)
            .map(|i| {
                w.arena
                    .clone()
                    .edit(|sim_world| new(&mut w, GroupKind::Saved, PlayerHandle::from_u64(PLAYER), i + 1, sim_world))
                    .to_raw()
            })
            .collect();
        w.u(a).hit_points = 0;
        let validation = GroupValidation::begin(&w, PlayerHandle::from_u64(PLAYER).unwrap());
        w.arena.clone().edit(|sim_world| drain_validation(&mut w, validation, sim_world));
        assert_eq!(w.slot_reads.get(), 1);
        assert_eq!(w.inspect(|world, _| len(world, busy)), 0);
        assert_eq!(w.lists[&(PLAYER, GroupList::Finished)], vec![busy]);
        w.arena.clone().edit(|sim_world| clear_selections(&mut w, PlayerHandle::from_u64(PLAYER).unwrap(), sim_world));
        w.arena.clone().edit(|sim_world| release_running(&mut w, PlayerHandle::from_u64(PLAYER).unwrap(), sim_world));
        assert!(!w.lists.contains_key(&(PLAYER, GroupList::Running)));
        w.arena.clone().edit(|sim_world| release_others(&mut w, PlayerHandle::from_u64(PLAYER).unwrap(), sim_world));
        assert_eq!(w.slot_reads.get(), 2);
    }
    assert_eq!(w.refs(a), 0);
    assert!(w.inspect(|world, _| world.formations.is_empty()), "every group released its formation");
}

impl crate::units::selection::SelectionRecords for World {
    fn selection_candidate(&self, unit: impl UnitHandleKey) -> Option<GroupUnit> {
        Some(self.snapshot(unit))
    }
    fn has_doppelganger(&self, _player: PlayerHandle, unit: UnitHandle) -> bool {
        self.hidden == Some(unit.raw_u64())
    }
    fn sees_all(&self, _player: impl PlayerKey) -> bool {
        self.sees_all
    }
}

impl crate::units::selection::SelectionHost for World {
    fn edit_members(
        &mut self,
        player: PlayerHandle,
        requests: crate::units::selection::SelectionMembers<'_>,
        sim_world: &mut crate::World,
    ) -> Option<UnitHandle> {
        use crate::units::selection::{MemberChange, SelectionMembers};
        let picked: Vec<u32>;
        let requests = match requests {
            SelectionMembers::Pick { group, ids } => {
                picked = ids.iter().copied().filter(|i| i % 2 == 1).collect();
                SelectionMembers::Pick { group, ids: &picked }
            }
            other => other,
        };
        let mut last = None;
        for i in 0..requests.count() {
            match (|world: &crate::World, records: &World| requests.resolve(i, world, records, player))(sim_world, self)
            {
                Some(MemberChange::Add(group, unit)) => {
                    last = unit;
                    if let Some(unit) = unit {
                        add(self, group, unit, sim_world);
                    }
                }
                Some(MemberChange::Remove(group, unit)) => remove_unit(self, group, unit, sim_world),
                None => (),
            }
        }
        last
    }
    fn replace_view(
        &mut self,
        player: PlayerHandle,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> Option<GroupId> {
        let group = self.selection_pair(player).active;
        if self.viewed != 0 {
            self.log.push(format!("body unit_dereference {:#x} 0 0", self.viewed));
            self.dereference_unit(UnitHandle::from_u64(self.viewed).unwrap(), sim_world);
            self.log.push(format!("body set_viewed {:#x} 0 0", UnitHandle::opt_u64(unit)));
        }
        self.viewed = UnitHandle::opt_u64(unit);
        if let Some(unit) = unit {
            self.reference_unit(unit, sim_world);
        }
        group
    }
    fn play_sound(
        &mut self,
        player: PlayerHandle,
        speaker: crate::units::selection::Speaker,
        cue: crate::units::selection::Sound,
        sim_world: &mut crate::World,
    ) {
        if cue == crate::units::selection::Sound::Acknowledgement {
            let (change, now) = (|world: &crate::World, records: &World| {
                (
                    change_time_of(world, records.selection_pair(player).active.unwrap()),
                    world.shared.clock.presentation_ms(),
                )
            })(sim_world, self);
            if !crate::units::selection::acknowledgement_due(self.acks, change, now, 5) {
                return;
            }
            self.acks = (change, now as i32);
        }
        let unit = (|world: &crate::World, _: &World| speaker.resolve(world))(sim_world, self);
        self.log.push(format!("sound {cue:?} {:#x}", UnitHandle::opt_u64(unit)));
    }
}

#[test]
fn foreign_units_require_visibility_and_ignore_a_missing_deselection_id() {
    let sim_world = &mut crate::World::new();
    use crate::units::selection as sel;
    let mut w = World::default();
    let foreign = w.unit(0x40, 4, 7, 0);
    w.u(foreign).player = PlayerHandle::from_u64(OTHER_PLAYER);
    w.hidden = Some(foreign);
    w.selections = [
        new(&mut w, GroupKind::Selected, PlayerHandle::from_u64(PLAYER), 0, sim_world).to_raw(),
        new(&mut w, GroupKind::Selected, PlayerHandle::from_u64(PLAYER), 0, sim_world).to_raw(),
    ];
    sel::select_unit(&mut w, PlayerHandle::from_u64(PLAYER).unwrap(), 4, true, false, sim_world);
    assert_eq!(w.viewed, 0);
    w.sees_all = true;
    sel::select_unit(&mut w, PlayerHandle::from_u64(PLAYER).unwrap(), 4, true, false, sim_world);
    assert_eq!(w.viewed, foreign);
    assert_eq!(w.refs(foreign), 1);
    sel::remove_unit_from_selected(&mut w, PlayerHandle::from_u64(PLAYER).unwrap(), 99, sim_world);
    assert_eq!(w.viewed, foreign);
    sel::remove_unit_from_selected(&mut w, PlayerHandle::from_u64(PLAYER).unwrap(), 4, sim_world);
    assert_eq!(w.refs(foreign), 0);
    assert_eq!(w.viewed, 0);
}

#[test]
fn a_missing_add_preserves_the_view_but_a_missing_replacement_clears_it() {
    let sim_world = &mut crate::World::new();
    use crate::units::selection as sel;
    let mut w = World::default();
    let foreign = w.unit(0x40, 4, 7, 0);
    w.u(foreign).player = PlayerHandle::from_u64(OTHER_PLAYER);
    w.selections[0] = new(&mut w, GroupKind::Selected, PlayerHandle::from_u64(PLAYER), 0, sim_world).to_raw();
    sel::select_unit(&mut w, PlayerHandle::from_u64(PLAYER).unwrap(), 4, true, false, sim_world);
    assert_eq!(w.viewed, foreign);
    sel::add_unit_to_selected(&mut w, PlayerHandle::from_u64(PLAYER).unwrap(), 99, true, sim_world);
    assert_eq!((w.viewed, w.refs(foreign)), (foreign, 1));
    sel::select_unit(&mut w, PlayerHandle::from_u64(PLAYER).unwrap(), 99, true, true, sim_world);
    assert_eq!((w.viewed, w.refs(foreign)), (0, 0));
}

#[test]
fn a_resource_can_still_be_viewed_after_its_hit_points_run_out() {
    let sim_world = &mut crate::World::new();
    use crate::units::selection as sel;
    let mut w = World::default();
    let resource = w.unit(0x40, 4, 7, 0);
    w.u(resource).player = PlayerHandle::from_u64(OTHER_PLAYER);
    w.u(resource).hit_points = 0;
    w.u(resource).resource_amount = 5;
    w.selections[0] = new(&mut w, GroupKind::Selected, PlayerHandle::from_u64(PLAYER), 0, sim_world).to_raw();
    w.hidden = Some(resource);
    sel::select_unit(&mut w, PlayerHandle::from_u64(PLAYER).unwrap(), 4, true, false, sim_world);
    assert_eq!(w.viewed, 0);
    w.hidden = None;
    sel::select_unit(&mut w, PlayerHandle::from_u64(PLAYER).unwrap(), 4, true, false, sim_world);
    assert_eq!((w.viewed, w.refs(resource)), (resource, 1));
    w.u(resource).unit_type = 0x2a;
    sel::select_unit(&mut w, PlayerHandle::from_u64(PLAYER).unwrap(), 4, true, false, sim_world);
    assert_eq!((w.viewed, w.refs(resource)), (0, 0));
}

#[test]
fn an_empty_group_does_not_consume_the_acknowledgement_delay() {
    fn acknowledge(w: &mut World, group: crate::ids::GroupId, sim_world: &mut crate::World) {
        let speaker = sel::acknowledgement_member(w.arena.as_ref(), group, |_, speaker| speaker, sim_world);
        if let Some(speaker) = speaker {
            speaker.play(w, PlayerHandle::from_u64(PLAYER).unwrap(), sim_world);
        }
    }

    use crate::units::selection as sel;
    let mut w = World::default();
    let unit = w.unit(0x10, 1, 7, 0);
    let group = w
        .arena
        .clone()
        .edit(|sim_world| new(&mut w, GroupKind::Selected, PlayerHandle::from_u64(PLAYER), 0, sim_world));
    w.selections[0] = group.to_raw();
    w.arena.clone().edit(|sim_world| acknowledge(&mut w, group, sim_world));
    assert!(w.log.is_empty());
    w.arena.clone().edit(|sim_world| add(&mut w, group, UnitHandle::from_u64(unit).unwrap(), sim_world));
    w.log.clear();
    w.inspect(|world, _| world.shared.clock.set_presentation_ms(42));
    w.arena.clone().edit(|world| world.restore_gameplay_seed(42));
    w.arena.clone().edit(|sim_world| acknowledge(&mut w, group, sim_world));
    w.arena.clone().edit(|sim_world| acknowledge(&mut w, group, sim_world));
    let mut expected = ee_base::random::URandom::new(42);
    expected.generate();
    expected.generate();
    assert_eq!(w.inspect(|world, _| world.gameplay_seed()), expected.seed);
    assert_eq!(w.log, ["sound Acknowledgement 0x10"]);
}

#[test]
fn group_acknowledgement_cancels_when_a_draw_observer_replaces_the_world() {
    let mut w = World::default();
    let unit = w.unit(0x10, 1, 7, 0);
    let group = w
        .arena
        .clone()
        .edit(|sim_world| new(&mut w, GroupKind::Selected, PlayerHandle::from_u64(PLAYER), 0, sim_world));
    w.arena.clone().edit(|sim_world| add(&mut w, group, UnitHandle::from_u64(unit).unwrap(), sim_world));
    let owner = w.arena;
    owner.0.lock().unwrap().observe_draws(|_, world| *world = crate::World::new());
    assert!((owner.as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| crate::units::selection::acknowledgement_member(
            owner.as_ref(),
            group,
            |_, _| (),
            sim_world
        ))
        .is_none());
}

#[test]
fn batch_selection_rechecks_duplicates_and_plays_only_the_last_addition() {
    use crate::units::selection as sel;
    let mut w = World::default();
    let unit = w.unit(0x10, 1, 7, 0);
    w.u(unit).built = true;
    let path = w.unit(0x20, 2, 0xdf, 0);
    w.u(path).built = true;
    let group = w
        .arena
        .clone()
        .edit(|sim_world| new(&mut w, GroupKind::Selected, PlayerHandle::from_u64(PLAYER), 0, sim_world));
    w.selections[0] = group.to_raw();
    w.arena.clone().edit(|sim_world| {
        sel::add_units(&mut w, PlayerHandle::from_u64(PLAYER).unwrap(), &[1, 1, 2, 99], false, sim_world)
    });
    assert_eq!(w.inspect(|world, _| units(world, group)), UnitHandle::known([unit]));
    assert_eq!(w.log.last().unwrap(), "sound Selection 0x10");
    w.arena
        .clone()
        .edit(|sim_world| sel::add_units(&mut w, PlayerHandle::from_u64(PLAYER).unwrap(), &[1, 1, 1], true, sim_world));
    assert!(w.inspect(|world, _| units(world, group)).is_empty());
    assert_eq!(w.refs(unit), 0);
    assert_eq!(w.log.last().unwrap(), "sound Selection 0x10");
}

#[test]
fn the_selection_members_select_view_toggle_and_acknowledge() {
    use crate::units::selection as sel;
    let mut w = World::default();
    let a = w.unit(0x10, 1, 7, 0);
    let b = w.unit(0x20, 2, 7, 0);
    let c = w.unit(0x30, 3, 7, 0);
    for u in [a, b, c] {
        w.u(u).has_tile_node = true;
        w.u(u).built = true;
    }
    let foreign = w.unit(0x40, 4, 7, 0);
    w.u(foreign).player = PlayerHandle::from_u64(OTHER_PLAYER);
    w.selections = [
        w.arena
            .clone()
            .edit(|sim_world| new(&mut w, GroupKind::Selected, PlayerHandle::from_u64(PLAYER), 0, sim_world))
            .to_raw(),
        w.arena
            .clone()
            .edit(|sim_world| new(&mut w, GroupKind::Selected, PlayerHandle::from_u64(PLAYER), 0, sim_world))
            .to_raw(),
    ];
    let g = crate::ids::GroupId::from_raw(w.selections[0]).expect("group key");
    {
        // the pick keeps the odd ids; the last plays its sound
        w.arena.clone().edit(|sim_world| {
            sel::select_units(&mut w, PlayerHandle::from_u64(PLAYER).unwrap(), &[1, 2, 3], sim_world)
        });
        assert_eq!(w.inspect(|world, _| units(world, g)), UnitHandle::known([a, c]));
        assert_eq!(w.log.last().unwrap(), &format!("sound Selection {c:#x}"));
        // Neither a missing ID nor a foreign bucket entry can join this selection.
        w.u(foreign).built = true;
        w.arena.clone().edit(|sim_world| {
            sel::add_units(&mut w, PlayerHandle::from_u64(PLAYER).unwrap(), &[4, 999], false, sim_world)
        });
        assert_eq!(w.inspect(|world, _| units(world, g)), UnitHandle::known([a, c]));
        // toggling removes the selected ones and adds the others
        w.arena.clone().edit(|sim_world| {
            sel::add_units(&mut w, PlayerHandle::from_u64(PLAYER).unwrap(), &[1, 2], true, sim_world)
        });
        assert_eq!(w.inspect(|world, _| units(world, g)), UnitHandle::known([c, b]));
        // a foreign unit is refused while own units are selected, and only viewed when none are
        assert!(!w.arena.clone().edit(|sim_world| sel::try_select_unit(
            &mut w,
            PlayerHandle::from_u64(PLAYER).unwrap(),
            UnitHandle::from_u64(foreign).unwrap(),
            true,
            sim_world
        )));
        w.arena.clone().edit(|sim_world| clear(&mut w, g, sim_world));
        assert!(w.arena.clone().edit(|sim_world| sel::try_select_unit(
            &mut w,
            PlayerHandle::from_u64(PLAYER).unwrap(),
            UnitHandle::from_u64(foreign).unwrap(),
            true,
            sim_world
        )));
        assert_eq!(w.viewed, foreign);
        assert_eq!(w.refs(foreign), 1);
        // selecting own units again drops the viewed one
        w.arena.clone().edit(|sim_world| {
            sel::select_unit(&mut w, PlayerHandle::from_u64(PLAYER).unwrap(), 1, true, true, sim_world)
        });
        assert_eq!(w.viewed, 0);
        assert_eq!(w.refs(foreign), 0);
        assert_eq!(w.inspect(|world, _| units(world, g)), UnitHandle::known([a]));
        // a new selection for another player's unit
        w.arena.clone().edit(|sim_world| {
            sel::add_unit_to_selected(&mut w, PlayerHandle::from_u64(PLAYER).unwrap(), 4, true, sim_world)
        });
        assert!(w.inspect(|world, _| units(world, g)).is_empty());
        assert_eq!(w.viewed, foreign);
        w.arena.clone().edit(|sim_world| {
            sel::deselect_unit(
                &mut w,
                PlayerHandle::from_u64(PLAYER).unwrap(),
                UnitHandle::from_u64(foreign),
                sim_world,
            )
        });
        assert_eq!(w.viewed, 0);
        // a unit that is gone also closes an open view
        w.viewed = foreign;
        w.arena
            .clone()
            .edit(|sim_world| sel::deselect_unit(&mut w, PlayerHandle::from_u64(PLAYER).unwrap(), None, sim_world));
        assert_eq!(w.viewed, 0);
        // the acknowledgement: once per delay for the same selection
        w.log.clear();
        let change = w.inspect(|world, _| change_time_of(world, g));
        w.inspect(|world, _| world.shared.clock.set_presentation_ms(42));
        w.acks = (change, 42);
        w.arena.clone().edit(|sim_world| {
            sel::play_acknowledgement(
                &mut w,
                PlayerHandle::from_u64(PLAYER).unwrap(),
                UnitHandle::from_u64(a).unwrap(),
                sim_world,
            )
        });
        assert!(w.log.is_empty(), "within the delay");
        w.acks = (change - 1, 0);
        w.arena.clone().edit(|sim_world| {
            sel::play_acknowledgement(
                &mut w,
                PlayerHandle::from_u64(PLAYER).unwrap(),
                UnitHandle::from_u64(a).unwrap(),
                sim_world,
            )
        });
        assert_eq!(w.log, vec![format!("sound Acknowledgement {a:#x}")]);
        assert_eq!(w.acks, (change, 42));
        // Equal to the delay is still suppressed across a clock rollover.
        w.acks = (change, -3);
        w.inspect(|world, _| world.shared.clock.set_presentation_ms(2));
        w.arena.clone().edit(|sim_world| {
            sel::play_acknowledgement(
                &mut w,
                PlayerHandle::from_u64(PLAYER).unwrap(),
                UnitHandle::from_u64(a).unwrap(),
                sim_world,
            )
        });
        assert_eq!(w.acks, (change, -3));
        assert_eq!(w.log.len(), 1);
        w.inspect(|world, _| world.shared.clock.set_presentation_ms(3));
        w.arena.clone().edit(|sim_world| {
            sel::play_acknowledgement(
                &mut w,
                PlayerHandle::from_u64(PLAYER).unwrap(),
                UnitHandle::from_u64(a).unwrap(),
                sim_world,
            )
        });
        assert_eq!(w.acks, (change, 3));
        assert_eq!(w.log.len(), 2);
        for s in w.selections {
            w.arena
                .clone()
                .edit(|sim_world| dereference(&mut w, crate::ids::GroupId::from_raw(s).expect("group key"), sim_world));
        }
    }
}

#[test]
fn a_unit_type_only_change_does_not_refresh_members() {
    use crate::units::selection::{UpgradeBatch, UpgradeValues};
    let w = World::default();
    let before = UpgradeValues { unit_type: 4, ..Default::default() };
    let after = UpgradeValues { unit_type: 7, ..before };
    assert!(UpgradeBatch::prepare(&w, PlayerHandle::from_u64(PLAYER).unwrap(), before, after).is_none());
    assert!(UpgradeBatch::prepare(
        &w,
        PlayerHandle::from_u64(PLAYER).unwrap(),
        before,
        UpgradeValues { kind: 1, ..after }
    )
    .is_some());
}

#[test]
fn the_player_group_lists_keep_the_vectors_order() {
    use crate::units::group_obj::EeUnitsPlayerGroups;
    let mut l = EeUnitsPlayerGroups::default();
    l.pending.extend([GroupId::from_parts(0x10, 1), GroupId::from_parts(0x20, 1)]);
    l.running.push(GroupId::from_parts(0x30, 1));
    l.start_pending();
    assert_eq!(l.running, [GroupId::from_parts(0x30, 1), GroupId::from_parts(0x10, 1), GroupId::from_parts(0x20, 1)]);
    assert_eq!(l.pending, [GroupId::from_parts(0x10, 1), GroupId::from_parts(0x20, 1)]);
    l.running.push(GroupId::from_parts(0x10, 1));
    l.erase_first(GroupList::Running, GroupId::from_parts(0x10, 1));
    assert_eq!(l.running, [GroupId::from_parts(0x30, 1), GroupId::from_parts(0x20, 1), GroupId::from_parts(0x10, 1)]);
    l.erase_first(GroupList::Running, GroupId::from_parts(0x99, 1));
    assert_eq!(l.running.len(), 3);
    l.get_mut(GroupList::Finished).push(GroupId::from_parts(0x40, 1));
    assert_eq!(l.finished.first(), Some(&GroupId::from_parts(0x40, 1)));
    assert_eq!(l.finished.get(1), None);
    l.pending.clear();
    assert!(l.pending.is_empty());
    assert_eq!(l.running, [GroupId::from_parts(0x30, 1), GroupId::from_parts(0x20, 1), GroupId::from_parts(0x10, 1)]);
}

// ---- the player's bodies (player_body.rs) over the same world

impl World {
    fn world_long(&mut self, row: u32) -> i32 {
        self.log.push(format!("body world_long 0x0 {} 0", row));
        self.answer("world_long") as i32
    }
    fn answer(&mut self, name: &str) -> i64 {
        self.body_answers.get_mut(name).and_then(|q| q.pop_front()).unwrap_or_default()
    }
}
impl World {
    fn reset_groups(&mut self, player: u64) {
        use crate::units::player::PlayerMutation;
        let groups = self.update_world(|world| ResetGroups(PlayerHandle::from_u64(player).unwrap()).apply_in(world));
        self.set_active(player, groups.active.unwrap().to_raw());
        self.set_selected(player, groups.selected.unwrap().to_raw());
        for (slot, group) in groups.hot_keys.into_iter().enumerate() {
            self.set_hot_key(player, group.unwrap().to_raw(), slot);
        }
    }
    fn set_active(&mut self, _player: u64, group: u64) {
        self.log.push(format!("body set_active {:#x} 0 0", group));
        self.selections[0] = group;
    }
    fn set_selected(&mut self, _player: u64, group: u64) {
        self.log.push(format!("body set_selected {:#x} 0 0", group));
        self.selections[1] = group;
    }
    fn set_hot_key(&mut self, _player: u64, group: u64, slot: usize) {
        self.log.push(format!("body set_hot_key {:#x} {} 0", group, slot));
        if self.hot_keys.len() <= slot {
            self.hot_keys.resize(slot + 1, 0);
        }
        self.hot_keys[slot] = group;
    }
}
impl crate::units::player_body::PlayerBodyHost for World {
    type MediaOwner = ();
    fn delete_town(&mut self, town: u64, _sim_world: &mut crate::World) {
        self.log.push(format!("delete town {town:#x}"));
    }
    fn delete_herd(&mut self, herd: u64, _sim_world: &mut crate::World) {
        self.log.push(format!("delete herd {herd:#x}"));
    }
    fn next_complex(&mut self, player: PlayerHandle, walk: &mut super::player_body::SwapWalk) -> Option<UnitHandle> {
        let previous = walk.previous;
        if previous.is_none() {
            walk.active = self.selection_pair(player.raw_u64()).active;
        }
        self.log.push(format!("body next_complex {:#x} 0 0", UnitHandle::opt_u64(previous)));
        let i = previous.map_or(0, |previous| {
            self.complex_order.iter().position(|&u| u == previous.raw_u64()).map_or(usize::MAX, |i| i + 1)
        });
        self.complex_order.get(i).and_then(|&u| UnitHandle::from_u64(u))
    }
    fn swap_player_lists(&mut self, swap: super::player_lists::PlayerListSwap, sim_world: &mut crate::World) {
        let super::player_lists::PlayerListSwap { player, old, new } = swap;
        let [old, new] = [old, new].map(UnitHandle::raw_u64);
        self.log.push(format!("body unbuilt_wall {new:#x} 0 0"));
        if self.answer("unbuilt_wall") != 0 && self.list_op(player, PlayerList::Sites, ListOp::Has(new), sim_world) == 0
        {
            self.list_op(player, PlayerList::Sites, ListOp::Add(new), sim_world);
        }
        self.list_op(player, PlayerList::Wonders, ListOp::Replace(old, new), sim_world);
    }
    fn unregister_doppelgangers(&mut self, _player: PlayerHandle, _sim_world: &mut crate::World) {
        self.log.push("body doppelgangers 0x0 0 0".to_owned());
    }
    fn clear_events(&mut self, _player: PlayerHandle, owned: bool, _sim_world: &mut crate::World) {
        self.log.push(format!("body events_clear 0x0 {} 0", i64::from(owned)));
    }
    fn graphic_effect(&mut self, _: &Self::MediaOwner, id: i64) -> u64 {
        self.log.push(format!("body effect 0x0 {} 0", id));
        self.answer("effect") as u64
    }
    fn media_unload(&mut self, _: &Self::MediaOwner, media: u64) {
        self.log.push(format!("body media_unload {:#x} 0 0", media));
    }
    fn herd_repair(&mut self, herd: u64, version: (u32, u32), _sim_world: &mut crate::World) {
        self.log.push(format!("body herd_repair {:#x} {} {}", herd, version.0 as i32, version.1 as i32));
    }
    fn register_herds(&mut self, _player: PlayerHandle, _sim_world: &mut crate::World) {
        self.log.push("body register_herds 0x0 0 0".to_owned());
    }
    fn repair_events_and_selection(
        &mut self,
        player: PlayerHandle,
        version: (u32, u32),
        sim_world: &mut crate::World,
    ) -> i32 {
        self.log.push(format!("body events_repair 0x0 {} {}", version.0 as i32, version.1 as i32));
        let result = self.answer("events_repair") as i32;
        self.log.push("body requeue 0x0 0 0".to_owned());
        copy_player_selection(self, player, sim_world);
        result
    }
    fn media_batch(&mut self, player: PlayerHandle, sim_world: &mut crate::World) -> (Self::MediaOwner, usize) {
        ((), self.list_len(player, PlayerList::Media, sim_world))
    }
    fn next_entry(
        &mut self,
        _player: PlayerHandle,
        list: PlayerList,
        walk: &mut crate::units::player_body::ListWalk,
    ) -> Option<u64> {
        walk.next(self.body_lists.entry(list).or_default())
    }
    fn keep_mobile(&mut self, group: crate::ids::GroupId, _sim_world: &mut crate::World) {
        self.log.push(format!("body keep_mobile {:#x} 0 0", group.to_raw()));
    }
    fn plan_patrol(&mut self, group: crate::ids::GroupId, _sim_world: &mut crate::World) {
        self.log.push(format!("body plan {:#x} 0 0", group.to_raw()));
    }
    fn apply_camouflage(&mut self, player: PlayerHandle, on: bool, _sim_world: &mut crate::World) {
        self.log.push("body has_camouflage 0x0 0 0".to_owned());
        if self.answer("has_camouflage") == 0 {
            return;
        }
        self.log.push("body camouflage_set 0x0 0 0".to_owned());
        if self.answer("camouflage_set") == 0 {
            return;
        }
        let mut previous = 0;
        loop {
            previous = self.next_player_unit(player, previous);
            if previous == 0 {
                break;
            }
            let unit = self.answer("complex_of") as u64;
            if unit == 0 || self.answer("set_has") == 0 || (on && self.answer("command_type") != 5000) {
                continue;
            }
            let timer = if on {
                self.world_long(crate::units::player_body::WORLD_CAMOUFLAGE_TIMING) as u32
            } else {
                self.log.push(format!("body cloakable_off {:#x} 0 0", unit));
                self.log.push(format!("body cloaked_off {:#x} 0 0", unit));
                0
            };
            self.log.push(format!("body set_camouflage_timer {:#x} {} 0", unit, timer));
            if !on {
                self.log.push(format!("body clear_u32c {:#x} 0 0", unit));
            }
        }
    }
    fn replace_complex(&mut self, unit: u64, swaps: &[(u64, u64)]) {
        self.log.push(format!("swaps complex {unit:#x} {swaps:x?}"));
    }
    fn replace_air_traffic(&mut self, player: PlayerHandle, swaps: &[(u64, u64)], _sim_world: &mut crate::World) {
        self.log.push(format!("swaps traffic {:#x} {swaps:x?}", player.raw()));
    }
    fn list_op(&mut self, _player: PlayerHandle, list: PlayerList, op: ListOp, _sim_world: &mut crate::World) -> u64 {
        match op {
            ListOp::Len | ListOp::At(_) | ListOp::Has(_) => {}
            ListOp::Clear(release) => self.log.push(format!("list clear {list:?} {release}")),
            _ => self.log.push(format!("list {list:?} {op:?}")),
        }
        let l = self.body_lists.entry(list).or_default();
        crate::units::player_lists::apply_vec(l, list, op)
    }
    fn clear_routes(&mut self, player: PlayerHandle, sim_world: &mut crate::World) {
        self.log.push("clear off map".to_string());
        self.list_clear(player, PlayerList::Patrols, true, sim_world);
    }
}

impl World {
    fn repair_links(
        &mut self,
        repair: &mut crate::units::player_body::PlayerRepair,
        _sim_world: &mut crate::World,
    ) -> crate::units::player_body::RepairCallback<u64> {
        use crate::units::player_body::RepairCallback;
        loop {
            self.log.push("repair borrow".into());
            match repair.advance_links(self) {
                RepairCallback::Relink { unit, group } => {
                    self.log.push(format!("relink {} {}", unit.raw(), group.to_raw()))
                }
                RepairCallback::AddBuilding(unit) => self.log.push(format!("body add_to_town {:#x} 0 0", unit.raw())),
                RepairCallback::Refresh(town) => self.log.push(format!("body town_refresh {:#x} 0 0", town)),
                RepairCallback::Diagnostic(text) => self.log.push(text),
                end => return end,
            }
        }
    }
}
impl crate::units::player_body::RepairRecords for World {
    type Patrol = u64;
    fn next_repair(
        &mut self,
        _: PlayerHandle,
        _: u64,
        _: (u32, u32),
    ) -> Option<crate::units::dop_repair::PendingRepair> {
        None
    }

    fn restore_placements(&mut self, player: PlayerHandle) {
        let sim_world = &mut crate::World::new();
        for (source, destination) in
            [(PlayerList::SiteIds, PlayerList::Sites), (PlayerList::WonderIds, PlayerList::Wonders)]
        {
            for id in self.body_lists.get(&source).cloned().unwrap_or_default() {
                let unit = self.member_by_id(id as u32);
                if unit.is_some() && self.snapshot(unit).has_tile_node {
                    self.list_op(
                        player,
                        destination,
                        ListOp::Add(UnitHandle::opt_u64(self.snapshot(unit).complex)),
                        sim_world,
                    );
                }
            }
            self.list_clear(player, source, false, sim_world);
        }
        self.log.push("body recount_population 0x0 0 0".to_owned());
    }

    fn patrols(
        &mut self,
        _player: PlayerHandle,
        _routes: &mut crate::units::player_body::Routes,
    ) -> Option<(UnitHandle, crate::ids::PatrolGroupId)> {
        for group in self.body_lists.get(&PlayerList::Patrols).into_iter().flatten() {
            self.log.push(format!("patrol repair {group:#x}"));
        }
        None
    }
    fn saved_towns(&mut self, _player: PlayerHandle, apply: bool) -> (bool, Option<String>) {
        if apply {
            self.log.push("body apply_saved_towns 0x0 0 0".to_owned());
            (true, None)
        } else {
            self.log.push("body make_saved_towns 0x0 0 0".to_owned());
            (self.answer("make_saved_towns") != 0, None)
        }
    }
    fn repair_traffic(&mut self, player: PlayerHandle) -> crate::units::player_body::TrafficRepair {
        let sim_world = &mut crate::World::new();
        let mut status = 0;
        for index in 0..4 {
            self.log.push(format!("body atc_repair 0x0 {} 0", index));
            status = self.answer("atc_repair") as i32;
        }
        self.list_clear(player, PlayerList::LoadedIds, false, sim_world);
        crate::units::player_body::TrafficRepair { status, restore_towns: self.player_id(player.raw_u64()) >= 1 }
    }
    fn next_player_unit(&mut self, _player: PlayerHandle, previous: u64) -> u64 {
        self.log.push(format!("body next_unit {:#x} 0 0", previous));
        self.answer("next_unit") as u64
    }
    fn has_civ_points(&mut self, _player: PlayerHandle) -> bool {
        self.log.push("body civ_points 0x0 0 0".to_owned());
        self.answer("civ_points") != 0
    }
    fn restore_town_techs(&mut self, _player: PlayerHandle) {
        self.log.push("body restore_town_techs".to_owned());
    }
    fn finish_unit_repair(&mut self, player: PlayerHandle, legacy: bool) {
        if legacy {
            let mut unit = self.next_player_unit(player, 0);
            while unit != 0 {
                if self.answer("tile_x") == -10000 {
                    self.log.push(format!("body add_off_map {:#x} 0 0", unit));
                }
                unit = self.next_player_unit(player, unit);
            }
        } else {
            self.log.push("repair off map".to_string());
        }
        self.log.push("body recount_heroes 0x0 0 0".to_owned());
    }
    fn next_refresh(
        &mut self,
        player: PlayerHandle,
        adopt: bool,
        scan: &mut crate::units::player_rest::PatrolScan,
    ) -> Option<u64> {
        let sim_world = &mut crate::World::new();
        let cursor = scan.remaining.get_or_insert_with(|| self.list_len(player, PlayerList::Towns, sim_world));
        while *cursor != 0 {
            *cursor -= 1;
            let index = *cursor;
            let town = self.list_at(player, PlayerList::Towns, index, sim_world);
            if town == 0 {
                continue;
            }
            self.log.push(format!("body town_patrol {:#x} 0 0", town));
            if self.answer("town_patrol") != 0 {
                continue;
            }
            if adopt {
                self.log.push(format!("adopt {town:#x}"));
            }
            return Some(town);
        }
        None
    }
}

fn bodies(log: &[String]) -> Vec<String> {
    const KEPT: [&str; 6] = ["body ", "swaps ", "record", "fields", "list ", "post"];
    log.iter().filter(|l| KEPT.iter().any(|k| l.starts_with(k))).cloned().collect()
}

#[test]
fn swapping_rechecks_later_slots_and_local_player_after_button_notifications() {
    let mut w = World::default();
    let old = w.unit(0x10, 1, 7, 0);
    let replacement = w.unit(0x20, 2, 7, 0);
    let active = w
        .arena
        .clone()
        .edit(|sim_world| new(&mut w, GroupKind::Selected, PlayerHandle::from_u64(PLAYER), 0, sim_world));
    let first =
        w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Saved, PlayerHandle::from_u64(PLAYER), 1, sim_world));
    let second =
        w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Saved, PlayerHandle::from_u64(PLAYER), 2, sim_world));
    w.arena.clone().edit(|sim_world| add(&mut w, first, UnitHandle::from_u64(old).unwrap(), sim_world));
    w.arena.clone().edit(|sim_world| add(&mut w, second, UnitHandle::from_u64(old).unwrap(), sim_world));
    w.hot_keys = vec![first.to_raw(), 0];
    w.current = PLAYER;
    w.switch_on_notice = Some((1, second.to_raw()));
    w.log.clear();
    w.arena.clone().edit(|sim_world| {
        swap_selection(
            &mut w,
            PlayerHandle::from_u64(PLAYER).unwrap(),
            active,
            (UnitHandle::from_u64(old).unwrap(), UnitHandle::from_u64(replacement).unwrap()),
            sim_world,
        )
    });
    assert_eq!(w.log, ["post saved 1", "post saved 1", "post saved 2", "post saved 2"]);
    assert_eq!(w.refs(old), 0);
    assert_eq!(w.refs(replacement), 2);
    for g in [active, first, second] {
        w.arena.clone().edit(|sim_world| dereference(&mut w, g, sim_world));
    }
    assert_eq!(w.refs(replacement), 0);
}

#[test]
fn swapped_units_move_through_the_selection_and_hot_keys() {
    use crate::units::player_body::*;
    let mut w = World::default();
    let old = w.unit(0x10, 1, 7, 0);
    let new_unit = w.unit(0x20, 2, 7, 0);
    let foreign = w.unit(0x30, 3, 7, 0);
    w.u(old).player = PlayerHandle::from_u64(PLAYER);
    w.u(new_unit).player = PlayerHandle::from_u64(PLAYER);
    w.u(foreign).player = PlayerHandle::from_u64(OTHER_PLAYER);
    let active = w
        .arena
        .clone()
        .edit(|sim_world| new(&mut w, GroupKind::Selected, PlayerHandle::from_u64(PLAYER), 0, sim_world));
    let selected = w
        .arena
        .clone()
        .edit(|sim_world| new(&mut w, GroupKind::Selected, PlayerHandle::from_u64(PLAYER), 0, sim_world));
    w.selections = [active.to_raw(), selected.to_raw()];
    w.hot_keys = (0..20)
        .map(|i| {
            w.arena
                .clone()
                .edit(|sim_world| new(&mut w, GroupKind::Saved, PlayerHandle::from_u64(PLAYER), i + 1, sim_world))
                .to_raw()
        })
        .collect();
    let (h3, h4, h5) = (
        crate::ids::GroupId::from_raw(w.hot_keys[3]).expect("group key"),
        crate::ids::GroupId::from_raw(w.hot_keys[4]).expect("group key"),
        crate::ids::GroupId::from_raw(w.hot_keys[5]).expect("group key"),
    );
    {
        w.arena.clone().edit(|sim_world| add(&mut w, active, UnitHandle::from_u64(old).unwrap(), sim_world));
        w.arena.clone().edit(|sim_world| add(&mut w, h3, UnitHandle::from_u64(old).unwrap(), sim_world));
        w.arena.clone().edit(|sim_world| add(&mut w, h5, UnitHandle::from_u64(old).unwrap(), sim_world));
    }
    w.complex_order = vec![old, new_unit];
    w.current = PLAYER;
    w.log.clear();
    w.arena.clone().edit(|sim_world| {
        units_swapped(&mut w, PlayerHandle::from_u64(PLAYER).unwrap(), &[(0, new_unit), (old, new_unit)], sim_world)
    });
    {
        assert!(
            !w.inspect(|world, _| contains(world, active, old))
                && w.inspect(|world, _| contains(world, active, new_unit))
        );
        assert!(w.inspect(|world, _| contains(world, selected, new_unit)));
        assert!(
            w.inspect(|world, _| contains(world, h3, new_unit)) && w.inspect(|world, _| contains(world, h5, new_unit))
        );
        assert!(!w.inspect(|world, _| contains(world, h4, new_unit)));
    }
    let b = bodies(&w.log);
    assert_eq!(
        b[..6],
        [
            "body next_complex 0x0 0 0".to_owned(),
            "swaps complex 0x10 [(0, 20), (10, 20)]".to_string(),
            "body next_complex 0x10 0 0".to_owned(),
            "swaps complex 0x20 [(0, 20), (10, 20)]".to_string(),
            "body next_complex 0x20 0 0".to_owned(),
            format!("swaps traffic {PLAYER:#x} [(0, 20), (10, 20)]"),
        ]
    );
    // the pair without an old unit skipped (the groups' own posts: the selection's removal and add, the two hot-key
    // groups'); the local player's post; the wall test answered 0: no site
    let tail = b[6..].to_vec();
    assert_eq!(
        tail,
        vec![
            "post selection".to_string(),
            "post selection".to_string(),
            "post saved 4".to_string(),
            "post saved 4".to_string(),
            "post saved 6".to_string(),
            "post saved 6".to_string(),
            "post selection".to_string(),
            "body unbuilt_wall 0x20 0 0".to_owned(),
            format!("list {:?} {:?}", PlayerList::Wonders, ListOp::Replace(0x10, 0x20)),
        ]
    );
    // a foreign new unit leaves the groups without joining them; an unbuilt wall becomes a site
    w.body_answers.insert("unbuilt_wall", [1].into());
    w.log.clear();
    w.arena.clone().edit(|sim_world| {
        units_swapped(&mut w, PlayerHandle::from_u64(PLAYER).unwrap(), &[(new_unit, foreign)], sim_world)
    });
    {
        assert!(
            !w.inspect(|world, _| contains(world, active, new_unit))
                && !w.inspect(|world, _| contains(world, active, foreign))
        );
        assert!(!w.inspect(|world, _| contains(world, h3, foreign)));
    }
    assert!(w.log.contains(&format!("list {:?} {:?}", PlayerList::Sites, ListOp::Add(0x30))));
}

#[test]
fn reset_releases_the_viewed_unit_after_registration() {
    use crate::units::player_body::*;
    let mut w = World::default();
    w.viewed = w.unit(0x10, 1, 7, 0);
    w.refs.insert(0x10, 1);
    w.reset_groups(PLAYER);
    w.arena.clone().edit(|sim_world| clear_reset_groups(&mut w, PlayerHandle::from_u64(PLAYER).unwrap(), sim_world));
    assert_eq!(w.hot_keys.len(), 20);
    assert_ne!(w.selections[0], w.selections[1]);
    assert_eq!(w.viewed, 0);
    assert_eq!(w.refs[&0x10], 0);
    let hot = "body set_hot_key ".to_owned();
    let ops: Vec<String> = bodies(&w.log).into_iter().filter(|l| !l.starts_with(&hot)).collect();
    let (a, s) = (w.selections[0], w.selections[1]);
    assert_eq!(
        ops,
        vec![
            format!("body set_active {a:#x} 0 0"),
            format!("body set_selected {s:#x} 0 0"),
            "body unit_dereference 0x10 0 0".to_owned(),
            "body set_viewed 0x0 0 0".to_owned(),
        ]
    );
}

#[test]
fn repair_pointers_answers_the_air_traffic_then_the_events() {
    use crate::units::player_body::*;
    let mut w = World::default();
    let active = w
        .arena
        .clone()
        .edit(|sim_world| new(&mut w, GroupKind::Selected, PlayerHandle::from_u64(PLAYER), 0, sim_world));
    let selected = w
        .arena
        .clone()
        .edit(|sim_world| new(&mut w, GroupKind::Selected, PlayerHandle::from_u64(PLAYER), 0, sim_world));
    w.selections = [active.to_raw(), selected.to_raw()];
    w.hot_keys = (0..20)
        .map(|i| {
            w.arena
                .clone()
                .edit(|sim_world| new(&mut w, GroupKind::Saved, PlayerHandle::from_u64(PLAYER), i + 1, sim_world))
                .to_raw()
        })
        .collect();
    let site = w.unit(0x40, 9, 7, 0);
    w.u(site).has_tile_node = true;
    w.u(site).complex = Some(UnitHandle::fixture(0x40));
    w.body_lists.insert(crate::units::player_lists::PlayerList::SiteIds, vec![9, 77]);
    w.body_answers.insert("atc_repair", [0, 0, 0, 3].into());
    w.body_answers.insert("events_repair", [7].into());
    w.body_lists.insert(PlayerList::Towns, vec![0x50, 0x60]);
    w.body_answers.insert("town_patrol", [0, 1].into());
    // the player's id (PLAYER >> 8) is past 0: its towns come back as saved
    w.body_answers.insert("make_saved_towns", [1].into());
    let mut repair = begin_repair(PlayerHandle::from_u64(PLAYER).unwrap(), (0, 0x100));
    assert!(matches!(w.arena.clone().edit(|sim_world| w.repair_links(&mut repair, sim_world)), RepairCallback::Groups));
    w.arena.clone().edit(|sim_world| set_saved_group_in(&w, active, 2, sim_world));
    assert_eq!(w.arena.clone().edit(|sim_world| repair.repair_groups(&mut w, sim_world)), 7);
    assert!(matches!(w.arena.clone().edit(|sim_world| w.repair_links(&mut repair, sim_world)), RepairCallback::Done));
    assert_eq!(
        w.inspect(|world, _| saved_group_of(world, active)),
        2,
        "last air traffic failure skips active selection repair"
    );
    let b = bodies(&w.log);
    assert!(b.contains(&format!("list {:?} {:?}", PlayerList::Sites, ListOp::Add(0x40))));
    // the second town (0x60) is asked first and refreshed; the first answered patrolled
    assert!(b.contains(&"body town_refresh 0x60 0 0".to_owned()));
    assert!(!b.contains(&"body town_refresh 0x50 0 0".to_owned()));
    // a newer save repairs the off-map records instead of rescanning the units
    assert!(w.log.contains(&"repair off map".to_string()));
    assert!(b.contains(&"body restore_town_techs".to_owned()));
    assert_eq!(b.last().unwrap(), &"body recount_heroes 0x0 0 0".to_owned());
}

#[test]
fn civ_blink_is_requested_before_site_repair_when_points_are_available() {
    use crate::units::player_body::*;
    let mut w = World::default();
    w.body_answers.insert("atc_repair", [0, 0, 0, 3].into());
    w.body_answers.insert("civ_points", [1].into());
    w.body_answers.insert("make_saved_towns", [1].into());
    let mut repair = begin_repair(PlayerHandle::from_u64(PLAYER).unwrap(), (0, 0x100));
    assert!(matches!(
        w.arena.clone().edit(|sim_world| w.repair_links(&mut repair, sim_world)),
        crate::units::player_body::RepairCallback::Blink
    ));
    let b = bodies(&w.log);
    assert_eq!(b.last().unwrap(), &"body civ_points 0x0 0 0".to_owned());
    assert!(!b.contains(&"body recount_population 0x0 0 0".to_owned()));
    let active = w
        .arena
        .clone()
        .edit(|sim_world| new(&mut w, GroupKind::Selected, PlayerHandle::from_u64(PLAYER), 0, sim_world));
    let selected = w
        .arena
        .clone()
        .edit(|sim_world| new(&mut w, GroupKind::Selected, PlayerHandle::from_u64(PLAYER), 0, sim_world));
    w.selections = [active.to_raw(), selected.to_raw()];
    w.hot_keys = (0..20)
        .map(|i| {
            w.arena
                .clone()
                .edit(|sim_world| new(&mut w, GroupKind::Saved, PlayerHandle::from_u64(PLAYER), i + 1, sim_world))
                .to_raw()
        })
        .collect();
    w.body_answers.insert("events_repair", [9].into());
    w.arena.clone().edit(|sim_world| set_saved_group_in(&w, active, 2, sim_world));
    assert!(matches!(w.arena.clone().edit(|sim_world| w.repair_links(&mut repair, sim_world)), RepairCallback::Groups));
    assert_eq!(w.arena.clone().edit(|sim_world| repair.repair_groups(&mut w, sim_world)), 9);
    assert!(matches!(w.arena.clone().edit(|sim_world| w.repair_links(&mut repair, sim_world)), RepairCallback::Done));
    assert_eq!(
        w.inspect(|world, _| saved_group_of(world, active)),
        w.hot_keys[2],
        "blink success overrides air traffic failure"
    );
}

#[test]
fn the_media_unload_last_first() {
    let sim_world = &mut crate::World::new();
    use crate::units::player_body::*;
    let mut w = World::default();
    w.body_lists.insert(PlayerList::Media, vec![0xa, 0xb]);
    unload_all_media(&mut w, PlayerHandle::from_u64(PLAYER).unwrap(), sim_world);
    assert_eq!(
        bodies(&w.log),
        vec![
            "body media_unload 0xb 0 0".to_owned(),
            "body media_unload 0xa 0 0".to_owned(),
            format!("list clear {:?} false", PlayerList::Media),
        ]
    );
}

impl crate::units::player_body::MapRules for World {
    fn is_local(&mut self, _player: PlayerHandle) -> bool {
        self.log.push("body is_local 0x0 0 0".to_owned());
        self.answer("is_local") != 0
    }
    fn restrict_docks(&mut self, _player: PlayerHandle, dock: crate::units::player_body::Dock) -> bool {
        use crate::units::player_body::Dock;
        let name = match dock {
            Dock::Water => "waterless",
            Dock::Space => "not_space",
        };
        self.log.push(format!("body {name} 0x0 0 0"));
        if self.answer(name) == 0 {
            return false;
        }
        for tech in dock.technologies() {
            self.log.push(format!("body tech_allow 0x0 {tech} 0"));
        }
        true
    }
}

fn apply_map_restrictions(w: &mut World, player: u64) -> impl Iterator<Item = Option<i32>> + '_ {
    let mut pass = crate::units::player_body::MapRestrictions::new(PlayerHandle::from_u64(player).unwrap());
    std::iter::from_fn(move || pass.apply(w).break_value())
}

#[test]
fn restrictions_resume_after_a_shortcut_changes_the_local_player() {
    let mut w = World::default();
    w.body_answers.insert("is_local", [1, 1, 0].into());
    let mut pass = crate::units::player_body::MapRestrictions::new(PlayerHandle::from_u64(PLAYER).unwrap());
    assert_eq!(pass.apply(&mut w).break_value(), Some(None));
    assert_eq!(pass.apply(&mut w).break_value(), Some(Some(36)));
    assert!(pass.apply(&mut w).is_continue());
    assert!(pass.apply(&mut w).is_continue());
}

#[test]
fn a_waterless_map_forbids_the_water_techs_and_a_space_map_adds_the_hot_key() {
    let mut w = World::default();
    w.body_answers.insert("is_local", [1, 1].into());
    w.body_answers.insert("waterless", [1].into());
    assert_eq!(apply_map_restrictions(&mut w, PLAYER).collect::<Vec<_>>(), [None, Some(728)]);
    let b = bodies(&w.log);
    assert_eq!(b[1], "body waterless 0x0 0 0".to_owned());
    for t in [2023, 10007, 3047, 1022] {
        assert!(b.contains(&format!("body tech_allow 0x0 {t} 0")));
    }
    // a space map (NOT_SPACE answered 0): the local player's Ctrl+D selects the space docks
    assert_eq!(b.last().unwrap(), &"body is_local 0x0 0 0".to_owned());
}

#[test]
fn both_docks_bind_in_order_and_remote_players_only_apply_tech_restrictions() {
    let mut w = World::default();
    w.body_answers.insert("is_local", [1, 1, 1].into());
    assert_eq!(apply_map_restrictions(&mut w, PLAYER).collect::<Vec<_>>(), [None, Some(36), Some(728)]);
    w.log.clear();
    w.body_answers.insert("not_space", [1].into());
    assert_eq!(apply_map_restrictions(&mut w, PLAYER).count(), 0);
    let b = bodies(&w.log);
    for t in [15000, 15009, 1089, 15029] {
        assert!(b.contains(&format!("body tech_allow 0x0 {t} 0")));
    }
}

#[test]
fn the_camouflage_power_times_the_idle_units_of_its_set() {
    let sim_world = &mut crate::World::new();
    use crate::units::player_body::*;
    let mut w = World::default();
    w.body_answers.insert("has_camouflage", [1, 1].into());
    w.body_answers.insert("camouflage_set", [0x77, 0x77].into());
    // two units: 0x10 (complex 0x11, in the set, idle), 0x20 (no complex unit)
    w.body_answers.insert("next_unit", [0x10, 0x20, 0, 0x10, 0x20, 0].into());
    w.body_answers.insert("complex_of", [0x11, 0, 0x11, 0].into());
    w.body_answers.insert("set_has", [1, 1].into());
    w.body_answers.insert("command_type", [5000].into());
    w.body_answers.insert("world_long", [12].into());
    camouflage(&mut w, PlayerHandle::from_u64(PLAYER).unwrap(), true, sim_world);
    assert!(w.log.contains(&"body set_camouflage_timer 0x11 12 0".to_owned()));
    w.log.clear();
    camouflage(&mut w, PlayerHandle::from_u64(PLAYER).unwrap(), false, sim_world);
    let b = bodies(&w.log);
    let n = b.iter().position(|l| l.starts_with("body cloakable_off ")).unwrap();
    assert_eq!(
        b[n..n + 4],
        [
            "body cloakable_off 0x11 0 0".to_owned(),
            "body cloaked_off 0x11 0 0".to_owned(),
            "body set_camouflage_timer 0x11 0 0".to_owned(),
            "body clear_u32c 0x11 0 0".to_owned(),
        ]
    );
    // without the power nothing is asked past it
    w.log.clear();
    camouflage(&mut w, PlayerHandle::from_u64(PLAYER).unwrap(), true, sim_world);
    assert_eq!(bodies(&w.log).len(), 1);
}

#[test]
fn member_addition_retains_the_unit_in_the_groups_world() {
    use crate::world::{group::Group, unit::Unit};
    let mut world = crate::World::new();
    let (id, handle) = world.units_mut().insert(Box::new(Unit::new(true)), true);
    let count = world.units().holders(id).unwrap();
    let group = world.groups_mut().alloc(Group { kind: GroupKind::Selected, ..Default::default() });
    let member = GroupUnit { unit_type: 17, kind_flags: 4, ..Default::default() };
    super::step::UnitStep::new(&mut world, handle, false).append_member(
        group,
        &member,
        Append::Selection { sort: true },
    );
    let selection = world.groups().get(group).unwrap();
    assert_eq!(selection.units, UnitHandle::known([handle]));
    assert_eq!(selection.kind_flags, 4);
    assert_eq!(selection.type_counts.get(&17), Some(&1));
    assert!(selection.needs_sort);
    assert_eq!(world.units().holders(id), Some(count + 1));
}

#[test]
fn unlinking_active_members_stops_at_the_last_group_reference() {
    use crate::world::{group::Group, unit::Unit};
    let mut world = crate::World::new();
    let group = world.groups_mut().alloc(Group { kind: GroupKind::Active, references: 2, ..Default::default() });
    let other = world.groups_mut().alloc(Group { kind: GroupKind::Saved, references: 1, ..Default::default() });
    let mut add_link = |link| {
        let mut unit = Box::new(Unit::new(true));
        unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        unit.complex.mActiveGroup = Some(link);
        world.units_mut().insert(unit, true)
    };
    let (first_id, first) = add_link(group);
    let (second_id, second) = add_link(other);
    world.groups_mut().get_mut(group).unwrap().units =
        [first, second].map(|unit| UnitHandle::from_u64(unit).unwrap()).to_vec();
    let mut indices = 0..2;
    let g = group;
    let (pending, _clear) = unlink_active_in(&mut world, g, &mut indices).unwrap_err();
    assert_eq!(pending, UnitHandle::from_u64(second).unwrap());
    assert_eq!(indices.len(), 0);
    assert_eq!(world.groups().get(group).unwrap().references, 1);
    assert_eq!(world.groups().get(other).unwrap().references, 0);
    assert_eq!(world.units().get(first_id).unwrap().complex.mActiveGroup, None);
    assert_eq!(world.units().get(second_id).unwrap().complex.mActiveGroup, Some(other));
    assert_eq!(units(&world, g), UnitHandle::known([first, second]));
}

#[test]
fn clearing_a_group_observes_members_appended_by_a_release_callback() {
    let mut w = World::default();
    let a = w.unit(0x10, 1, 7, 1);
    let b = w.unit(0x20, 2, 9, 2);
    let g =
        w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Saved, PlayerHandle::from_u64(PLAYER), 0, sim_world));
    w.arena.clone().edit(|sim_world| add(&mut w, g, UnitHandle::from_u64(a).unwrap(), sim_world));
    w.append_on_release = Some((g, b));
    w.arena.clone().edit(|sim_world| clear(&mut w, g, sim_world));
    assert!(w.append_on_release.is_none());
    assert_eq!((w.refs(a), w.refs(b)), (0, 0));
    assert!(w.inspect(|world, _| units(world, g)).is_empty());
    assert!(w.inspect(|world, _| type_counts(world, g)).is_empty());
    assert_eq!(w.inspect(|world, _| kind_flags_of(world, g)), 0);
    w.arena.clone().edit(|sim_world| dereference(&mut w, g, sim_world));
}

#[test]
fn live_validation_resumes_at_removed_member() {
    use crate::world::{
        group::{Group, GroupKind},
        unit::Unit,
    };
    let mut world = crate::World::new();
    let mut live = Box::new(Unit::new(true));
    live.rts.mIsValid = true;
    live.unit.mHitPoints = 40;
    let (_, a) = world.units_mut().insert(live, true);
    let (_, b) = world.units_mut().insert(Box::new(Unit::new(true)), true);
    let id = world.groups_mut().alloc(Group {
        kind: GroupKind::Active,
        units: [a, b, a].map(|unit| UnitHandle::from_u64(unit).unwrap()).to_vec(),
        ..Default::default()
    });
    let idle = world.groups_mut().alloc(Group::default());
    let empty = world.groups_mut().alloc(Group { kind: GroupKind::Active, ..Default::default() });
    let mut validation = GroupValidation::single(id);
    assert!(matches!(
        validation.advance(&mut world),
        Some(GroupAction::Remove {group,unit}) if group==id && unit==UnitHandle::from_u64(b).unwrap()
    ));
    // A callback also invalidates an earlier member. Only this slot and
    // later slots should be rechecked.
    let gr = world.groups_mut().get_mut(id).unwrap();
    gr.units.remove(1);
    gr.units[0] = UnitHandle::from_u64(b).unwrap();
    assert!(validation.advance(&mut world).is_none());
    let mut validation = GroupValidation::single(idle);
    assert!(validation.advance(&mut world).is_none());
    let mut validation = GroupValidation::single(empty);
    assert!(matches!(validation.advance(&mut world),Some(GroupAction::Finish{group,goal:None}) if group==empty));
    let group = world.groups_mut().get_mut(id).unwrap();
    group.kind = GroupKind::Selected;
    group.units[0] = UnitHandle::from_u64(a).unwrap();
    assert_eq!(Validation::after_members(group), Some(Validation::ShowSelection));
    group.requests.insert(1, PathRequest::default());
    let mut validation = GroupValidation::single(id);
    assert!(matches!(validation.advance(&mut world),Some(GroupAction::Move(group)) if group==id));
    world.groups_mut().get_mut(id).unwrap().units.clear();
    assert!(validation.advance(&mut world).is_none());
}

#[test]
fn selection_outlines_clear_once_when_the_building_loses_its_template() {
    let mut w = World::default();
    let building = w.unit(0x10, 1, 7, 0);
    let u = w.u(building);
    u.category = 2;
    u.built = true;
    u.ae_templates[0] = 1;
    u.ae_scale = 1.0;
    let g = w
        .arena
        .clone()
        .edit(|sim_world| new(&mut w, GroupKind::Selected, PlayerHandle::from_u64(PLAYER), 0, sim_world));
    w.arena.clone().edit(|sim_world| add(&mut w, g, UnitHandle::from_u64(building).unwrap(), sim_world));
    w.current = PLAYER;
    w.selected = g.to_raw();
    w.log.clear();
    w.arena.clone().edit(|sim_world| show_selection_areas(&mut w, g, sim_world));
    assert!(w.log[0].starts_with("outlines "));
    w.u(building).ae_templates[0] = 0;
    w.arena.clone().edit(|sim_world| show_selection_areas(&mut w, g, sim_world));
    w.arena.clone().edit(|sim_world| show_selection_areas(&mut w, g, sim_world));
    assert_eq!(&w.log[1..], ["clear outlines"]);
    w.arena.clone().edit(|sim_world| dereference(&mut w, g, sim_world));
}

#[test]
fn delivering_a_route_can_cancel_a_later_route_before_it_is_followed() {
    let mut w = World::default();
    let g =
        w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Active, PlayerHandle::from_u64(PLAYER), 0, sim_world));
    let first = w.unit(1, 1, 7, 0);
    let second = w.unit(2, 2, 7, 0);
    w.arena.clone().edit(|sim_world| add(&mut w, g, UnitHandle::from_u64(first).unwrap(), sim_world));
    w.arena.clone().edit(|sim_world| add(&mut w, g, UnitHandle::from_u64(second).unwrap(), sim_world));
    let a = w.store_path(10, true, vec![]);
    let b = w.store_path(20, true, vec![]);
    w.update_world(|world| {
        let group = world.groups_mut().get_mut(g).unwrap();
        group.requests.insert(10, PathRequest { path: a, unit_ids: vec![1], ..Default::default() });
        group.requests.insert(20, PathRequest { path: b, unit_ids: vec![2], ..Default::default() });
    });
    w.remove_on_delivery = Some((g, second));
    w.arena.clone().edit(|sim_world| move_along_found_paths(&mut w, g, sim_world));
    assert_eq!(w.group_paths, vec![(first, vec![])]);
    assert!(w.log.contains(&format!("cancel {b:#x}")));
    assert_eq!((w.path_refs(a), w.path_refs(b)), (0, 0));
    w.arena.clone().edit(|sim_world| dereference(&mut w, g, sim_world));
}

#[test]
fn path_members_preserve_request_order_and_skip_missing_dead_disabled_and_departed_units() {
    let mut w = World::default();
    let g =
        w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Active, PlayerHandle::from_u64(PLAYER), 0, sim_world));
    for index in 1..=6 {
        let u = w.unit(index, if index == 1 { 0x8000_0001 } else { index as u32 }, 7, 0);
        if index != 5 {
            w.arena.clone().edit(|sim_world| add(&mut w, g, UnitHandle::from_u64(u).unwrap(), sim_world));
        }
    }
    w.u(2).hit_points = 0;
    w.u(3).disabled = true;
    w.u(4).has_tile = false;
    let path = w.store_path(13, true, vec![]);
    let request =
        PathRequest { path, unit_ids: vec![6, 2, 3, 4, 99, 5, 6, 0x8000_0001_u32 as i32], ..Default::default() };
    w.update_world(|world| {
        world.groups_mut().get_mut(g).unwrap().requests.insert(i64::MAX, request);
    });
    w.arena.clone().edit(|sim_world| move_along_found_paths(&mut w, g, sim_world));
    assert_eq!(w.path_refs(path), 0);
    assert_eq!(w.group_paths, vec![(6, vec![]), (6, vec![]), (1, vec![])]);
    w.arena.clone().edit(|sim_world| dereference(&mut w, g, sim_world));
}

#[test]
fn keeping_members_resumes_at_the_removed_slot_and_releases_references() {
    let mut world = World::default();
    let group = world
        .arena
        .clone()
        .edit(|sim_world| new(&mut world, GroupKind::Saved, PlayerHandle::from_u64(PLAYER), 4, sim_world));
    let units_to_add = [1, 2, 3, 4, 5].map(|id| world.unit(0x100 + id as u64, id, 7, 1));
    for unit in units_to_add {
        world.arena.clone().edit(|sim_world| add(&mut world, group, UnitHandle::from_u64(unit).unwrap(), sim_world));
    }
    for id in [1, 3, 4] {
        world.keeps.insert(id, false);
    }
    world.arena.clone().edit(|sim_world| keep(&mut world, group, 1, sim_world));
    assert_eq!(world.inspect(|world, _| units(world, group)), UnitHandle::known([units_to_add[1], units_to_add[4]]));
    assert_eq!(units_to_add.map(|u| world.refs(u)), [0, 1, 0, 0, 1]);
    world.arena.clone().edit(|sim_world| dereference(&mut world, group, sim_world));
}

#[test]
fn save_repair_pauses_only_for_eligible_buildings_before_the_blink() {
    let sim_world = &mut crate::World::new();
    let mut w = World::default();
    for (unit, kind) in [(0x10, 7), (0x20, 0x2a), (0x30, 9)] {
        w.unit(unit, unit as u32, kind, 0);
        w.u(unit).land_building = true;
        w.u(unit).built = unit == 0x30;
    }
    w.body_answers.insert("next_unit", [0x10, 0x20, 0x30, 0].into());
    w.body_answers.insert("civ_points", [1].into());
    let mut repair = crate::units::player_body::begin_repair(PlayerHandle::from_u64(PLAYER).unwrap(), (0, 254));
    assert!(matches!(w.repair_links(&mut repair, sim_world), crate::units::player_body::RepairCallback::Blink));
    let trace: Vec<_> = w
        .log
        .iter()
        .map(String::as_str)
        .filter(|s| {
            s.starts_with("repair borrow") || s.starts_with("body add_to_town") || s.starts_with("body civ_points")
        })
        .collect();
    assert_eq!(
        trace,
        [
            "repair borrow",
            "body add_to_town 0x20 0 0",
            "repair borrow",
            "body add_to_town 0x30 0 0",
            "repair borrow",
            "body civ_points 0x0 0 0"
        ]
    );
}

#[test]
fn selected_region_prefers_the_lowest_continent_on_a_tie() {
    let mut w = World::default();
    let a = w.unit(0x10, 1, 7, 0);
    let b = w.unit(0x20, 2, 7, 0);
    let c = w.unit(0x30, 3, 7, 0);
    w.u(a).tile_x = 1;
    w.u(b).tile_x = 2;
    w.u(c).tile_x = 3;
    let group = w
        .arena
        .clone()
        .edit(|sim_world| new(&mut w, GroupKind::Selected, PlayerHandle::from_u64(PLAYER), 0, sim_world));
    w.update_world(|world| {
        world.groups_mut().get_mut(group).unwrap().units =
            [a, b].map(|unit| UnitHandle::from_u64(unit).unwrap()).to_vec();
        assert_eq!(continent_in(world, &w, group), 0);
        world.groups_mut().get_mut(group).unwrap().units.push(UnitHandle::from_u64(c).unwrap());
        assert_eq!(continent_in(world, &w, group), 1);
        world.groups_mut().get_mut(group).unwrap().units.clear();
    });
    w.arena.clone().edit(|sim_world| dereference(&mut w, group, sim_world));
}

#[test]
fn copied_selection_rechecks_each_source_and_only_retains_new_live_members() {
    use crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
    let mut world = crate::World::new();
    let source = unowned(&mut world, GroupKind::Saved, 0);
    let target = unowned(&mut world, GroupKind::Selected, 0);
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.rts.mObjectKind.mValue = EE_OBJECT_COMPLEX_UNIT;
    unit.rts.mIsValid = true;
    unit.rts.mTileX = 3;
    unit.rts.mTileY = 4;
    let (key, handle) = world.units_mut().insert(unit, true);
    let before = world.units().holders(key).unwrap();
    world.groups_mut().get_mut(source).unwrap().units.extend(UnitHandle::known([handle, handle]));
    let source_at = |index| MemberSource::Copy { source, index };
    let Ok(add) = source_at(0).prepare(&world, &world, target) else { panic!("valid on-map member") };
    assert!(
        matches!(add.publish(&mut world, target), AddedMember::Selected { unit, .. } if unit == UnitHandle::from_u64(handle).unwrap())
    );
    assert!(matches!(source_at(1).prepare(&world, &world, target), Err(AddedMember::Done)));
    assert_eq!(world.units().holders(key), Some(before + 1));
    assert_eq!(units(&world, target), UnitHandle::known([handle]));
    let another = unowned(&mut world, GroupKind::Selected, 0);
    world.units_mut().get_mut(key).unwrap().rts.mTileX = -10000;
    assert!(matches!(source_at(1).prepare(&world, &world, another), Err(AddedMember::Done)));
    assert_eq!(world.units().holders(key), Some(before + 1));
}

#[test]
fn removing_the_last_of_a_type_includes_members_added_by_the_release() {
    let mut w = World::default();
    let old = w.unit(0x10, 1, 7, 1);
    let added = w.unit(0x20, 2, 9, 4);
    let g =
        w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Saved, PlayerHandle::from_u64(PLAYER), 0, sim_world));
    w.arena.clone().edit(|sim_world| add(&mut w, g, UnitHandle::from_u64(old).unwrap(), sim_world));
    w.append_on_release = Some((g, added));
    w.arena.clone().edit(|sim_world| remove_unit(&mut w, g, UnitHandle::from_u64(old).unwrap(), sim_world));
    w.inspect(|world, _| {
        assert_eq!(members(world, g), UnitHandle::known([added]));
        assert_eq!(type_counts(world, g), [(9, 1)]);
        assert_eq!(kind_flags_of(world, g), 4);
    });
    assert_eq!((w.refs(old), w.refs(added)), (0, 1));
}

#[test]
fn teardown_observes_members_added_by_an_earlier_goal_destructor() {
    let mut w = World::default();
    let member = w.unit(0x10, 1, 7, 0);
    let first =
        w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Active, PlayerHandle::from_u64(PLAYER), 0, sim_world));
    let second =
        w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Active, PlayerHandle::from_u64(PLAYER), 0, sim_world));
    w.lists.insert((PLAYER, GroupList::Running), vec![first, second]);
    w.arena.clone().edit(|sim_world| set_goal_raw(&w, first, Some(GoalId::fixture(0x77)), sim_world));
    w.append_on_delete = Some((second, member));
    w.arena.clone().edit(|sim_world| release_running(&mut w, PlayerHandle::from_u64(PLAYER).unwrap(), sim_world));
    assert!(w.append_on_delete.is_none());
    assert_eq!(w.refs(member), 0);
    assert_eq!(w.u(member).active_group, None);
    assert!(!w.lists.contains_key(&(PLAYER, GroupList::Running)));
    w.inspect(|world, _| {
        assert!(world.groups().get(first).is_none());
        assert!(world.groups().get(second).is_none());
    });
}

#[test]
fn group_removal_resumes_the_live_roster_after_goal_deletion() {
    let mut w = World::default();
    let member = w.unit(0x10, 1, 7, 0);
    let player = w.update_world(|world| world.register_unplaced_player(Box::new(crate::world::Player::new())));
    w.u(member).player = Some(player);
    let first = w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Active, Some(player), 0, sim_world));
    let second = w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Active, Some(player), 0, sim_world));
    w.arena.clone().edit(|sim_world| set_goal_raw(&w, first, Some(GoalId::fixture(0x77)), sim_world));
    w.append_on_delete = Some((second, member));
    let mut cleanup = w.update_world(|world| {
        world.player_by_handle_mut(player).unwrap().group_lists =
            Some(EeUnitsPlayerGroups { running: vec![first, second], ..Default::default() });
        GroupRemovals::begin(world, player).unwrap()
    });
    while w.update_world(|world| cleanup.advance(world, player)) {
        w.arena.clone().edit(|sim_world| cleanup.deliver(&mut w, sim_world));
    }
    w.inspect(|world, _| {
        assert!(world.groups().get(first).is_none());
        assert_eq!(world.player_groups(player.raw_u64(), GroupList::Running), &[second]);
        assert!(world.player_groups(player.raw_u64(), GroupList::Finished).is_empty());
        assert_eq!(units(world, second), UnitHandle::known([member]));
        assert_eq!(references(world, second), 2);
    });
}

#[test]
fn validation_refreshes_a_saved_button_once_after_rechecking_the_shifted_member() {
    use crate::ids::PlayerId;
    use crate::world::{Player, Unit};
    let mut world = crate::World::new();
    let slot = PlayerId::new(1).unwrap();
    world.set_player(slot, Box::new(Player::new()));
    let player = world.player(slot).unwrap().as_handle();
    let group = new_in(&mut world, GroupKind::Saved, PlayerHandle::from_u64(player).unwrap(), 7);
    let mut unit = Box::new(Unit::new(true));
    unit.rts.mPlayer = Some(slot);
    unit.rts.mIsValid = true;
    unit.unit.mHitPoints = 10;
    let (id, member) = world.units_mut().insert(unit, true);
    world.groups_mut().get_mut(group).unwrap().units =
        [member, member].map(|unit| UnitHandle::from_u64(unit).unwrap()).to_vec();
    assert!(GroupValidation::single(group).advance(&mut world).is_none());
    world.units_mut().get_mut(id).unwrap().rts.mPlayer = None;
    let mut validation = GroupValidation::single(group);
    for _ in 0..2 {
        assert!(
            matches!(validation.advance(&mut world), Some(GroupAction::Remove { unit, .. }) if unit == UnitHandle::from_u64(member).unwrap())
        );
        world.groups_mut().get_mut(group).unwrap().units.remove(0);
    }
    assert!(matches!(validation.advance(&mut world), Some(GroupAction::Button(7))));
    assert!(validation.advance(&mut world).is_none());
}

#[test]
fn repair_requeues_before_releasing_selection_and_copies_the_live_active_group() {
    use crate::world::{group::Group, unit::Unit};

    let mut world = crate::World::new();
    let (old_id, old) = world.units_mut().insert(Box::new(Unit::new(false)), false);
    let (kept_id, kept) = world.units_mut().insert(Box::new(Unit::new(false)), false);
    world.units_mut().add_holder(kept_id).unwrap();
    let mut group = |units| world.groups_mut().alloc(Group { kind: GroupKind::Selected, units, ..Default::default() });
    let selected = group(vec![UnitHandle::from_u64(kept).unwrap(), UnitHandle::from_u64(old).unwrap()]);
    let active = group(vec![UnitHandle::from_u64(old).unwrap()]);
    let mut pl = Box::new(crate::world::Player::new());
    pl.objects.mSelectedGroup = Some(selected);
    pl.objects.mActiveGroup = Some(active);
    // An unavailable class must be removed from the saved queue.
    pl.fields.mQueued.map.insert(3, (7., vec![5]));
    let player = world.register_unplaced_player(pl);

    let mut copy = super::player::PlayerEdit { world: &mut world, player }.repair_selection().unwrap();
    assert_eq!(copy.advance(&mut world).unwrap().unit, crate::ids::UnitHandle::from_u64(old));
    assert!(world.player_by_handle(player).unwrap().fields.mQueued.map.is_empty());
    assert_eq!(world.units().holders(kept_id), Some(1));
    assert_eq!(world.groups().get(selected).unwrap().units, UnitHandle::known([kept, old]));

    // The last holder callback changes the source while the copy is suspended.
    world.groups_mut().get_mut(active).unwrap().units = vec![UnitHandle::from_u64(kept).unwrap()];
    world.units_mut().remove(old_id).unwrap();
    assert!(copy.advance(&mut world).is_none());
    assert_eq!(world.groups().get(selected).unwrap().units, UnitHandle::known([kept]));
    assert_eq!(world.units().holders(kept_id), Some(2));
}

#[test]
fn copying_a_group_reads_each_index_after_the_previous_button_notice() {
    let mut w = World::default();
    let source = w
        .arena
        .clone()
        .edit(|sim_world| new(&mut w, GroupKind::Selected, PlayerHandle::from_u64(PLAYER), 0, sim_world));
    let target =
        w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Saved, PlayerHandle::from_u64(PLAYER), 4, sim_world));
    let first = w.unit(0x10, 1, 7, 1);
    let second = w.unit(0x20, 2, 8, 2);
    w.arena.clone().edit(|sim_world| add(&mut w, source, UnitHandle::from_u64(first).unwrap(), sim_world));
    w.arena.clone().edit(|sim_world| add(&mut w, source, UnitHandle::from_u64(second).unwrap(), sim_world));
    w.log.clear();
    w.reverse_on_notice = Some(source);
    w.arena.clone().edit(|sim_world| copy_units(&mut w, target, source, sim_world));
    assert_eq!(w.inspect(|world, _| units(world, target)), UnitHandle::known([first, first]));
    assert_eq!(w.log, ["post saved 4", "post saved 4"]);
    assert_eq!((w.refs(first), w.refs(second)), (3, 1));
}

#[test]
fn copying_freezes_the_source_count_before_target_release() {
    let mut w = World::default();
    let source =
        w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Saved, PlayerHandle::from_u64(PLAYER), 1, sim_world));
    let target =
        w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Saved, PlayerHandle::from_u64(PLAYER), 2, sim_world));
    let shared = w.unit(0x10, 1, 7, 1);
    let late = w.unit(0x20, 2, 8, 2);
    w.arena.clone().edit(|sim_world| add(&mut w, source, UnitHandle::from_u64(shared).unwrap(), sim_world));
    w.arena.clone().edit(|sim_world| add(&mut w, target, UnitHandle::from_u64(shared).unwrap(), sim_world));
    w.append_on_release = Some((source, late));
    w.arena.clone().edit(|sim_world| copy_units(&mut w, target, source, sim_world));
    w.inspect(|world, _| {
        assert_eq!(units(world, source), UnitHandle::known([shared, late]));
        assert_eq!(units(world, target), UnitHandle::known([shared]));
    });
    assert_eq!((w.refs(shared), w.refs(late)), (2, 1));
}

#[test]
fn fill_after_release_links_even_an_ineligible_member_without_appending() {
    let mut world = crate::World::new();
    let active = unowned(&mut world, GroupKind::Active, 0);
    let (id, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    world.units_mut().get_mut(id).unwrap().rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
    let holders = world.units().holders(id);
    assert!(matches!(
        MemberSource::JoinAfterRelease(UnitHandle::from_u64(unit).unwrap()).publish_in(&mut world, active),
        AddedMember::Done
    ));
    assert!(units(&world, active).is_empty());
    assert_eq!(world.units().holders(id), holders);
    assert_eq!(references(&world, active), 2);
    assert_eq!(world.units().get(id).unwrap().complex.mActiveGroup, crate::ids::GroupId::from_raw(active.to_raw()));
}

#[test]
fn routing_group_narrows_at_an_area_boundary_without_stacking_on_the_leader() {
    // Each area is four tiles wide. The first two centers have room for
    // a two-tile offset but a four-tile offset would leave the area.
    let mut w = World { immediate: true, slot_spacing: Some(4.), ..Default::default() };
    let a = w.unit(0x10, 1, 7, 0);
    let b = w.unit(0x20, 2, 7, 0);
    let g = w.arena.clone().edit(|world| new(&mut w, GroupKind::Active, PlayerHandle::from_u64(PLAYER), 0, world));
    w.arena.clone().edit(|world| {
        add(&mut w, g, UnitHandle::from_u64(a).unwrap(), world);
        add(&mut w, g, UnitHandle::from_u64(b).unwrap(), world);
        request_all_paths(&mut w, g, world);
    });
    assert_eq!(w.group_paths.len(), 2);
    assert_eq!(w.group_paths[0].1, [[3.5, 1.5, 0.], [7.5, 2.5, 0.]]);
    assert_eq!(w.group_paths[1].1, [[1.5, 1.5, 0.], [5.5, 2.5, 0.]]);
    w.arena.clone().edit(|world| dereference(&mut w, g, world));
}

#[test]
fn routing_group_does_not_squeeze_large_units_into_overlapping_slots() {
    let center = [1.5, 1.5, 0.];
    let mut slots = [[0.5, 1.5, 0.], [3.5, 1.5, 0.], [5.5, 1.5, 0.]];
    // At 75% the ships would be on distinct tiles but their hulls overlap.
    fit_group_slots(&TestLayout(3, 2.), &mut slots, center, |p| p[0] < 3.5 || p[0] == 4.5);
    assert_eq!(slots, [[0.5, 1.5, 0.], center, center]);
}

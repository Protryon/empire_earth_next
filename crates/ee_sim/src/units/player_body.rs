//! `EEPlayer`'s bodies over its C++ members (the groups lane, round 2; were EEPlayer.cpp): the destructor, `Reset`,
//! `Clear`, `RepairPointers`, `ExecuteSelectionMessage`, `SetSelectedViewedUnit`, `UnitsSwapped`,
//! `UnselectAllUnits`, `ClearSavedGroup`, `RestorePatrols`, `KillStrandedUnits`, the player effects' and the loaded
//! media's loads and unloads. Group and selection operations share their original sequencing with
//! the other player actions exposed by [`PlayerBodyHost`].

use crate::ids::{PatrolGroupId, PlayerHandle, UnitHandle};
use crate::units::group_obj::{self as go, GroupHost, GroupRecords};
use crate::units::player_lists::{ListOp, PlayerList, PlayerListSwap};
use crate::units::selection::{self as sel, SelectionHost};

/// `kActionMoveToNextPatrolPoint`
const ACTION_MOVE_TO_NEXT_PATROL_POINT: i32 = 8013;
/// `kWorldStartingCitizensDefault`, `kWorldGatherersPerResourceMax` (the world table's rows)
pub(super) const WORLD_STARTING_CITIZENS: u32 = 48;
pub(super) const WORLD_GATHERERS_MAX: u32 = 22;
/// the effects every player loads (`sPlayerEffects`, 0x4429c0)
const PLAYER_EFFECTS: [i64; 3] = [271, 274, 275];
/// `kTechTownCenter`, `kTechSettlement`, `kTechCapitol`
const TECH_TOWN_CENTER: i64 = ee_data::known::tech::B_TOWN_CENTER as i64;
const TECH_SETTLEMENT: i64 = ee_data::known::tech::B_SETTLEMENT as i64;
const TECH_CAPITOL: i64 = ee_data::known::tech::B_CAPITOL as i64;
/// `kUnitTypeFarm`
const TYPE_FARM: i64 = ee_data::known::unit::B_FARM as i64;
const OK: i32 = 0;
const OFF_MAP: i32 = -10000;

/// A callback can change a player's list between entries. Teardown keeps
/// its original bounds while herd repair checks the current end each time.
pub enum ListWalk {
    Backward(Option<usize>),
    Forward { next: usize, limit: Option<usize> },
    Live(usize),
}

impl ListWalk {
    pub(super) fn next(&mut self, entries: &[u64]) -> Option<u64> {
        let index = match self {
            Self::Backward(remaining) => {
                let cursor = remaining.get_or_insert(entries.len());
                *cursor = cursor.checked_sub(1)?;
                *cursor
            }
            Self::Forward { next, limit } => {
                let count = *limit.get_or_insert(entries.len());
                if *next >= count {
                    return None;
                }
                *next += 1;
                *next - 1
            }
            Self::Live(next) => {
                let value = *entries.get(*next)?;
                *next += 1;
                return Some(value);
            }
        };
        Some(entries.get(index).copied().unwrap_or(0))
    }
}

/// Player lifecycle and gameplay operations beyond groups and selection.
pub trait PlayerBodyHost: SelectionHost {
    #[cfg(test)]
    type MediaOwner;
    fn delete_town(&mut self, town: u64, sim_world: &mut crate::World);
    fn delete_herd(&mut self, herd: u64, sim_world: &mut crate::World);
    #[cfg(test)]
    fn next_complex(&mut self, player: PlayerHandle, walk: &mut SwapWalk) -> Option<UnitHandle>;
    fn swap_player_lists(&mut self, swap: PlayerListSwap, sim_world: &mut crate::World);
    fn unregister_doppelgangers(&mut self, player: PlayerHandle, sim_world: &mut crate::World);
    fn clear_events(&mut self, player: PlayerHandle, owned: bool, sim_world: &mut crate::World);
    #[cfg(test)]
    fn graphic_effect(&mut self, assets: &Self::MediaOwner, id: i64) -> u64;
    #[cfg(test)]
    fn media_unload(&mut self, assets: &Self::MediaOwner, media: u64);
    fn herd_repair(&mut self, herd: u64, version: (u32, u32), sim_world: &mut crate::World);
    fn register_herds(&mut self, player: PlayerHandle, sim_world: &mut crate::World);
    fn repair_events_and_selection(
        &mut self,
        player: PlayerHandle,
        version: (u32, u32),
        sim_world: &mut crate::World,
    ) -> i32;
    #[cfg(test)]
    fn media_batch(&mut self, player: PlayerHandle, sim_world: &mut crate::World) -> (Self::MediaOwner, usize);
    fn keep_mobile(&mut self, group: crate::ids::GroupId, sim_world: &mut crate::World);
    fn plan_patrol(&mut self, group: crate::ids::GroupId, sim_world: &mut crate::World);
    fn apply_camouflage(&mut self, player: PlayerHandle, on: bool, sim_world: &mut crate::World);
    #[cfg(test)]
    fn replace_complex(&mut self, unit: UnitHandle, swaps: &[(u64, u64)]);
    fn replace_air_traffic(&mut self, player: PlayerHandle, swaps: &[(u64, u64)], sim_world: &mut crate::World);
    #[cfg(test)]
    fn next_entry(&mut self, player: PlayerHandle, list: PlayerList, walk: &mut ListWalk) -> Option<u64>;
    /// Apply an edit to the player's lists.
    fn list_op(&mut self, player: PlayerHandle, list: PlayerList, op: ListOp, sim_world: &mut crate::World) -> u64;
    #[cfg(test)]
    fn list_len(&mut self, player: PlayerHandle, list: PlayerList, sim_world: &mut crate::World) -> usize {
        self.list_op(player, list, ListOp::Len, sim_world) as usize
    }
    #[cfg(test)]
    fn list_at(&mut self, player: PlayerHandle, list: PlayerList, i: usize, sim_world: &mut crate::World) -> u64 {
        self.list_op(player, list, ListOp::At(i), sim_world)
    }
    fn list_clear(&mut self, player: PlayerHandle, list: PlayerList, release: bool, sim_world: &mut crate::World) {
        self.list_op(player, list, ListOp::Clear(release), sim_world);
    }
    /// Release off-map units before detaching patrol groups.
    fn clear_routes(&mut self, player: PlayerHandle, sim_world: &mut crate::World);
}

/// Server messages transfer the network view and then restore the saved
/// local view. A release can run a destructor, so re-read the player after
/// each one. With no holder to release, finish in the same world edit.
enum ViewChange {
    BeginMessage(LocalSelection),
    Select { player: PlayerHandle, unit: Option<UnitHandle> },
    EndMessage(Option<(PlayerHandle, Option<UnitHandle>, Option<crate::ids::GroupId>)>),
    Install { player: PlayerHandle, unit: Option<UnitHandle>, local: Option<Option<UnitHandle>> },
    RestoreLocal { player: PlayerHandle, unit: Option<UnitHandle> },
}

enum ViewCallback {
    Message,
    Release(UnitHandle),
    #[cfg(not(test))]
    Last(super::cu_records::FinalRelease),
}

impl ViewChange {
    fn advance(mut self, world: &mut crate::World) -> Option<(ViewCallback, Self)> {
        use super::player_objects::RtsUnitHandle;
        loop {
            let (release, next) = match self {
                Self::BeginMessage(mode) => {
                    let saved = match mode {
                        LocalSelection::Client => {
                            world.executing_local_selection = true;
                            None
                        }
                        LocalSelection::Server(player) => {
                            let (unit, group) = begin_selection(world, player);
                            Some((player, unit, group))
                        }
                    };
                    return Some((ViewCallback::Message, Self::EndMessage(saved)));
                }
                Self::Select { player, unit } => {
                    let old = world
                        .player_by_handle(player)
                        .and_then(|pl| UnitHandle::from_raw(pl.objects.mSelectedViewedUnit.raw()));
                    (old, Self::Install { player, unit, local: None })
                }
                Self::EndMessage(None) => {
                    world.executing_local_selection = false;
                    return None;
                }
                Self::EndMessage(Some((player, local, group))) => {
                    let (unit, old) = end_selection(world, player, group);
                    (old, Self::Install { player, unit, local: Some(local) })
                }
                Self::Install { player, unit, local } => {
                    let mut viewed = None;
                    if let Some(pl) = world.player_by_handle_mut(player) {
                        pl.objects.mSelectedViewedUnit = RtsUnitHandle::from_raw(UnitHandle::opt_raw(unit));
                        viewed = UnitHandle::from_raw(pl.objects.mViewedUnit.raw());
                    }
                    if let Some(id) = unit.and_then(|unit| world.units().id_of_handle(unit)) {
                        world.units_mut().add_holder(id);
                    }
                    (viewed, Self::RestoreLocal { player, unit: local? })
                }
                Self::RestoreLocal { player, unit } => {
                    // The holder from begin_selection belongs to the restored view.
                    if let Some(pl) = world.player_by_handle_mut(player) {
                        pl.objects.mViewedUnit = RtsUnitHandle::from_raw(UnitHandle::opt_raw(unit));
                    }
                    return None;
                }
            };
            if let Some(release) = release {
                if cfg!(test) || world.has_outputs() {
                    return Some((ViewCallback::Release(release), next));
                }
                #[cfg(not(test))]
                if let Some(last) = super::cu_records::FinalRelease::take(world, Some(release)) {
                    return Some((ViewCallback::Last(last), next));
                }
            }
            self = next;
        }
    }

    fn run(mut self, h: &mut impl GroupHost, execute: impl FnOnce(&mut crate::World), sim_world: &mut crate::World) {
        let mut execute = Some(execute);
        while let Some((callback, next)) = h.world_owner().update_in(sim_world, |world| self.advance(world)) {
            match callback {
                ViewCallback::Message => execute.take().expect("one local selection message")(sim_world),
                ViewCallback::Release(unit) => h.dereference_unit(unit, sim_world),
                #[cfg(not(test))]
                ViewCallback::Last(last) => last.finish(h.world_owner(), sim_world),
            }
            self = next;
        }
    }
}

pub fn set_selected_viewed_unit<H: GroupHost>(
    h: &mut H,
    player: PlayerHandle,
    unit: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    ViewChange::Select { player, unit }.run(h, |_| {}, sim_world);
}

/// The server temporarily makes the network selection active. Keep the
/// viewed unit alive while the caller releases the guard and runs the message.
fn begin_selection(
    world: &mut crate::World,
    player: PlayerHandle,
) -> (Option<UnitHandle>, Option<crate::ids::GroupId>) {
    let (unit, active) = world
        .player_by_handle(player)
        .map(|pl| (UnitHandle::from_raw(pl.objects.mViewedUnit.raw()), pl.objects.mActiveGroup))
        .unwrap_or_default();
    if let Some(id) = unit.and_then(|unit| world.units().id_of_handle(unit)) {
        world.units_mut().add_holder(id);
    }
    if let Some(pl) = world.player_by_handle_mut(player) {
        pl.objects.mActiveGroup = pl.objects.mSelectedGroup;
    }
    world.executing_local_selection = true;
    (unit, active)
}

fn end_selection(
    world: &mut crate::World,
    player: PlayerHandle,
    group: Option<crate::ids::GroupId>,
) -> (Option<UnitHandle>, Option<UnitHandle>) {
    world.executing_local_selection = false;
    let Some(pl) = world.player_by_handle_mut(player) else { return (None, None) };
    pl.objects.mSelectedGroup = pl.objects.mActiveGroup;
    pl.objects.mActiveGroup = group;
    let [local, network] = [pl.objects.mViewedUnit, pl.objects.mSelectedViewedUnit];
    (UnitHandle::from_raw(local.raw()), UnitHandle::from_raw(network.raw()))
}

/// A fast client message already has the correct selection active. The
/// server swaps in the player's network group and retains the local view.
pub enum LocalSelection {
    Client,
    Server(PlayerHandle),
}

impl LocalSelection {
    /// The server's form. Without a local player there is no selection to swap, and the message still runs.
    pub fn server(local: Option<PlayerHandle>) -> Self {
        local.map_or(Self::Client, Self::Server)
    }

    pub fn execute<H: GroupHost>(
        self,
        h: &mut H,
        execute: impl FnOnce(&mut crate::World),
        sim_world: &mut crate::World,
    ) {
        ViewChange::BeginMessage(self).run(h, execute, sim_world);
    }
}

/// Capture the active selection once alongside the first complex unit.
/// Re-read the successor after every replacement.
#[cfg(test)]
#[derive(Default)]
pub struct SwapWalk {
    pub(super) previous: Option<UnitHandle>,
    pub(super) active: Option<crate::ids::GroupId>,
}

/// `UnitsSwapped(swaps)`: every complex unit and air traffic controller replaces the old units by the new ones; each
/// (old, new) pair (both there) moves out of the selection and the hot-key groups (the new unit in when it is of
/// the old one's player), the interface is told for the local player, an unbuilt wall becomes a construction site
/// and a wonder is replaced.
pub fn units_swapped<H: PlayerBodyHost>(
    h: &mut H,
    p: PlayerHandle,
    swaps: &[(u64, u64)],
    sim_world: &mut crate::World,
) {
    #[cfg(not(test))]
    let group = {
        let swaps: Vec<_> = swaps
            .iter()
            .map(|&(old, new)| (crate::ids::UnitHandle::from_u64(old), crate::ids::UnitHandle::from_u64(new)))
            .collect();
        super::cu_world::replace_player_units(h.world_owner(), p, &swaps, sim_world)
    };
    #[cfg(test)]
    let group = {
        let mut walk = SwapWalk::default();
        loop {
            let Some(unit) = h.next_complex(p, &mut walk) else { break };
            h.replace_complex(unit, swaps);
            walk.previous = Some(unit);
        }
        walk.active
    };
    h.replace_air_traffic(p, swaps, sim_world);
    for &(old, new) in swaps {
        let Some((old, new)) = UnitHandle::from_u64(old).zip(UnitHandle::from_u64(new)) else { continue };
        if let Some(group) = group {
            go::swap_selection(h, p, group, (old, new), sim_world);
        }
        h.swap_player_lists(PlayerListSwap { player: p, old, new }, sim_world);
    }
}

/// A wall gains its site holder before the old wonder can be released.
/// Return the pending wonder replacement so teardown can run outside the borrow.
pub(super) fn swap_player_lists(world: &mut crate::World, swap: PlayerListSwap) -> bool {
    let PlayerListSwap { player, old, new } = swap;
    let wall = super::rec::unit_in(world, new).is_some_and(|u| {
        !u.complex.mIsBuilt && u.unit.mUnitClass.and_then(|id| world.class(id)).is_some_and(|c| c.fields.mIsWall)
    });
    let lists =
        world.player_by_handle_mut(player).and_then(|p| p.lists.as_deref_mut()).expect("live player for mLists");
    let add = wall && !lists[PlayerList::Sites].contains(&new.raw_u64());
    if add {
        lists[PlayerList::Sites].push(new.raw_u64());
    }
    let replaced = if let Some(slot) = lists[PlayerList::Wonders].iter_mut().find(|u| **u == old.raw_u64()) {
        *slot = new.raw_u64();
        true
    } else {
        false
    };
    if add {
        if let Some(id) = world.units().id_of_handle(new) {
            world.units_mut().add_holder(id);
        }
    }
    replaced
}

/// `UnselectAllUnits()`: no viewed unit, the selection emptied.
pub fn unselect_all_units<H: PlayerBodyHost>(h: &mut H, p: PlayerHandle, sim_world: &mut crate::World) {
    sel::update_selection(h, p, None, true, sim_world);
    go::clear_active_selection(h, p, sim_world);
}

/// `ClearSavedGroup(index)`: the hot-key group emptied, the interface told (index + 1).
pub fn clear_saved_group<H: PlayerBodyHost>(h: &mut H, p: PlayerHandle, index: i32, sim_world: &mut crate::World) {
    go::clear_saved_button(h, p, index, sim_world);
}

/// Retain the original catalog across a media call. Resolve each effect
/// only after the previous load has returned and its handle has been
/// appended to the current list. Media entries do not retain unit references.
struct PlayerEffects {
    assets: std::sync::Arc<crate::tech::area_records::AreaRecords>,
    remaining: std::array::IntoIter<i64, 3>,
    loaded: Option<u64>,
}

impl PlayerEffects {
    fn begin(world: &mut crate::World, player: PlayerHandle) -> Self {
        if let Some(pl) = world.player_by_handle_mut(player) {
            super::player_tick::reset_trade_and_buildings(&mut pl.saved);
        }
        Self { assets: world.shared.areas.clone(), remaining: PLAYER_EFFECTS.into_iter(), loaded: None }
    }

    fn advance(&mut self, world: &mut crate::World, player: PlayerHandle) -> Option<u64> {
        if let Some(media) = self.loaded.take() {
            let lists = world.player_by_handle_mut(player).and_then(|p| p.lists.as_mut()).expect("live player lists");
            lists[PlayerList::Media].push(media);
        }
        for id in self.remaining.by_ref() {
            let media = self.assets.graphic_effects.get(id as u32) as u64;
            if media != 0 {
                self.loaded = Some(media);
                return Some(media);
            }
        }
        None
    }
}

/// `UnloadAllMedia()`: the player's media unloaded, the last first; the list emptied.
#[cfg(test)]
pub fn unload_all_media<H: PlayerBodyHost>(h: &mut H, p: PlayerHandle, sim_world: &mut crate::World) -> H::MediaOwner {
    let (assets, count) = h.media_batch(p, sim_world);
    let mut walk = ListWalk::Backward(Some(count));
    while let Some(media) = h.next_entry(p, PlayerList::Media, &mut walk) {
        if media != 0 {
            h.media_unload(&assets, media);
        }
    }
    h.list_clear(p, PlayerList::Media, false, sim_world);
    assets
}

/// `KillStrandedUnits()`: each stranded unit (the last first) killed, taken from the player and released; the list
/// emptied.
#[cfg(not(test))]
pub fn kill_stranded_units(h: &mut super::group_host::GameGroups<'_>, p: PlayerHandle, sim_world: &mut crate::World) {
    use super::group_host::GroupWorld;
    use super::player_units::{StrandedAction, StrandedCleanup};
    let mut cleanup = StrandedCleanup::new(p);
    while let Some(next) = h.world_owner().update_in(sim_world, |world| cleanup.advance(world)) {
        match next {
            StrandedAction::Kill(unit) => unit.kill(h.world_owner(), false, false, false, sim_world),
            StrandedAction::Release(last) => last.finish(h.world_owner(), sim_world),
        }
    }
}

/// The point can have its own patrol, distinct from the town's route.
#[derive(Debug, PartialEq)]
struct PatrolTarget {
    unit: UnitHandle,
    point: UnitHandle,
    patrol: PatrolGroupId,
}

/// The nearest-town search reads geometry and records its outline checks
/// without leaving the borrow that creates the active group.
fn repatrol_target(world: &crate::World, player: PlayerHandle, index: usize) -> Option<PatrolTarget> {
    let lists = world.player_by_handle(player)?.lists.as_deref()?;
    let unit = UnitHandle::from_u64(*lists[PlayerList::Repatrol].get(index)?)?;
    let units = world.units();
    let member = units.get_by_handle(unit)?;
    if member.complex.mIsDisabled {
        return None;
    }
    let point = nearest_patrol(world, unit)?.1?;
    let patrol = units.get_by_handle(point)?.complex.mPatrolGroup?;
    Some(PatrolTarget { unit, point, patrol })
}

/// Scenario patrols use the town route, while restoring existing orders
/// uses the nearest point's own patrol group. A route can be without points.
pub(crate) fn nearest_patrol(world: &crate::World, unit: UnitHandle) -> Option<(PatrolGroupId, Option<UnitHandle>)> {
    use super::cu_records::RecordQuery;
    use crate::astar::area_ops::GeometryCapture;
    let units = world.units();
    let member = units.get_by_handle(unit)?;
    let town = super::cu_world::NearestTown(GeometryCapture::TopLevel).resolve(world, Some(unit))?;
    let id = world.towns().get(town)?.town.mPatrolGroup?;
    let route = world.patrol_groups().get(id)?;
    let point = route.closest(units, [member.rts.mTileX, member.rts.mTileY]);
    Some((id, point))
}

#[derive(Default)]
struct PatrolRestore {
    remaining: Option<usize>,
    phase: PatrolPhase,
}

#[derive(Default)]
enum PatrolPhase {
    #[default]
    Next,
    Publish {
        group: crate::ids::GroupId,
        target: PatrolTarget,
    },
    Goal {
        group: crate::ids::GroupId,
        target: PatrolTarget,
    },
    Install {
        group: crate::ids::GroupId,
        goal: Option<crate::ids::GoalId>,
    },
}

enum PatrolAction {
    Depart { group: crate::ids::GroupId, unit: UnitHandle, departure: go::Departure },
    Filter(crate::ids::GroupId),
    Delete(crate::ids::GoalId),
    Plan(crate::ids::GroupId),
}

impl PatrolRestore {
    /// Freeze the list length, but find the nearest point only after all
    /// callbacks for later entries have finished. Admission can destroy a
    /// previous group, so publish the new one only after it completes.
    fn advance<H: GroupHost>(&mut self, world: &mut crate::World, player: PlayerHandle) -> Option<PatrolAction> {
        loop {
            match std::mem::take(&mut self.phase) {
                PatrolPhase::Next => {
                    let count = self.remaining.get_or_insert_with(|| {
                        super::player_lists::with_player_lists_in(world, player, |lists| {
                            lists[PlayerList::Repatrol].len()
                        })
                        .expect("live player for mLists")
                    });
                    *count = count.checked_sub(1)?;
                    let Some(target) = repatrol_target(world, player, *count) else { continue };
                    let group = go::new_active_group(world, Some(player));
                    let unit = target.unit;
                    self.phase = PatrolPhase::Publish { group, target };
                    let admission = go::Admission::Check { remove_old: false };
                    if let Some(departure) = admission.apply(world, group, unit) {
                        return Some(PatrolAction::Depart { group, unit, departure });
                    }
                }
                PatrolPhase::Publish { group, target } => {
                    go::group_lists_mut(world, player).pending.push(group);
                    self.phase = PatrolPhase::Goal { group, target };
                    return Some(PatrolAction::Filter(group));
                }
                PatrolPhase::Goal { group, target } => {
                    let goal = super::goal_obj::GoalSeed::PatrolRoute {
                        group: Some(target.patrol),
                        target: Some(target.point),
                    }
                    .insert_in(world, true)
                    .expect("a patrol accepts absent targets");
                    self.phase = PatrolPhase::Install { group, goal: Some(goal) };
                    // Filtering may have installed a goal. Its destructor
                    // must still see the old link and the new goal's holders.
                    if let Some(old) = go::goal_of(world, group) {
                        return Some(PatrolAction::Delete(old));
                    }
                }
                PatrolPhase::Install { group, goal } => {
                    go::install_goal::<H>(world, group, goal, false, Some(ACTION_MOVE_TO_NEXT_PATROL_POINT));
                    return Some(PatrolAction::Plan(group));
                }
            }
        }
    }
}

/// Restore patrols from the last waiting unit to the first. Release the
/// waiting list only after every new order has run.
pub fn restore_patrols<H: PlayerBodyHost>(h: &mut H, p: PlayerHandle, sim_world: &mut crate::World) {
    let mut pass = PatrolRestore::default();
    while let Some(action) = h.world_owner().update_in(sim_world, |world| pass.advance::<H>(world, p)) {
        match action {
            PatrolAction::Depart { group, unit, departure } => {
                go::finish_admission(h, group, unit, Some(departure), sim_world)
            }
            PatrolAction::Filter(group) => h.keep_mobile(group, sim_world),
            PatrolAction::Delete(goal) => h.delete_goal(goal, sim_world),
            PatrolAction::Plan(group) => h.plan_patrol(group, sim_world),
        }
    }
    h.list_clear(p, PlayerList::Repatrol, true, sim_world);
}

/// The registration alert may have changed the groups or viewed unit.
pub(super) fn clear_reset_groups<H: PlayerBodyHost>(h: &mut H, p: PlayerHandle, sim_world: &mut crate::World) {
    go::release_running(h, p, sim_world);
    go::clear_selections(h, p, sim_world);
    h.replace_view(p, None, sim_world);
}

pub(crate) struct CreateTechTree(pub u64);
impl super::player::PlayerMutation for CreateTechTree {
    type Output = crate::ids::TechTreeId;
    fn apply_in(self, world: &mut crate::World) -> Self::Output {
        let id = world.tech_mut().create_player_tree();
        world.player_by_handle_mut(self.0).expect("creating player tree").objects.mTechnologies = Some(id);
        id
    }
}

/// A newly allocated tree cannot contain old nodes whose media need
/// releasing. Copy the database and initialize the controls in one edit.
fn reset_records(world: &mut crate::World, player: PlayerHandle) -> Option<super::player_events::EventBatch> {
    use super::player::PlayerMutation;
    super::players::reset_record(world, player);
    for index in 0..world.unit_classes().len() {
        let upgrade =
            u16::try_from(index).map_or(0, |id| super::uc_rest::create_upgrade(world, crate::ids::ClassId::new(id)));
        world.player_by_handle_mut(player).expect("live player").objects.upgrades[index] = upgrade;
    }
    let tree = CreateTechTree(player.raw_u64()).apply_in(world);
    assert!(world.tech_mut().begin_copy(tree).is_none(), "a fresh tree has no nodes to release");
    super::atc::initialize_player(world, player);
    let starting = world.data.entry(WORLD_STARTING_CITIZENS).mLongValue;
    let limit = world.data.entry(WORLD_GATHERERS_MAX).mLongValue;
    let pl = world.player_by_handle_mut(player)?;
    super::player::reset_fields(&mut pl.fields, starting, limit);
    pl.objects.mHealedUnitSet = None;
    super::player_events::EventBatch::reset(pl)
}

/// Area destructors and pointer repair may change the remaining list.
/// Teardown clears its plain handles in the last scan. Repair keeps them.
#[cfg(not(test))]
fn visit_areas(
    h: &mut impl PlayerBodyHost,
    player: PlayerHandle,
    list: PlayerList,
    version: Option<(u32, u32)>,
    sim_world: &mut crate::World,
) {
    let mut walk = if version.is_some() { ListWalk::Live(0) } else { ListWalk::Forward { next: 0, limit: None } };
    while let Some(area) = h.world_owner().update_in(sim_world, |world| {
        let lists =
            world.player_by_handle_mut(player).and_then(|p| p.lists.as_deref_mut()).expect("live player for mLists");
        let area = walk.next(&lists[list]);
        if area.is_none() && version.is_none() {
            lists[list] = Vec::new();
        }
        area
    }) {
        match version {
            Some(v) => h.herd_repair(area, v, sim_world),
            None if list == PlayerList::Towns => h.delete_town(area, sim_world),
            None => h.delete_herd(area, sim_world),
        }
    }
}

/// The towns' (`towns`) or the herds' `EEDeletePointers`: each area deleted in order, then the list cleared.
fn delete_areas<H: PlayerBodyHost>(h: &mut H, p: PlayerHandle, towns: bool, sim_world: &mut crate::World) {
    let list = if towns { PlayerList::Towns } else { PlayerList::Herds };
    #[cfg(not(test))]
    visit_areas(h, p, list, None, sim_world);
    #[cfg(test)]
    {
        let mut walk = ListWalk::Forward { next: 0, limit: None };
        while let Some(area) = h.next_entry(p, list, &mut walk) {
            if towns {
                h.delete_town(area, sim_world);
            } else {
                h.delete_herd(area, sim_world);
            }
        }
        h.list_clear(p, list, false, sim_world);
    }
}

/// The private lists, the towns, the herds, the off-map records and the patrols dropped (the destructor's and
/// `Clear`'s middle; `destroying`: the destructor's order, the repatrol list after the towns).
fn drop_areas<H: PlayerBodyHost>(h: &mut H, p: PlayerHandle, destroying: bool, sim_world: &mut crate::World) {
    delete_areas(h, p, true, sim_world);
    if destroying {
        h.list_clear(p, PlayerList::Repatrol, true, sim_world);
        delete_areas(h, p, false, sim_world);
    } else {
        delete_areas(h, p, false, sim_world);
        h.list_clear(p, PlayerList::Repatrol, true, sim_world);
    }
    h.clear_routes(p, sim_world);
}

/// `~EEPlayer()`: the groups, the construction sites, the viewed units, the doppelgangers, the media, the tech tree,
/// the air traffic, the upgrades, the areas, the containers, the effects and the Rust objects released.
#[cfg(not(test))]
fn release_before_tree<H: PlayerBodyHost>(h: &mut H, p: PlayerHandle, sim_world: &mut crate::World) {
    go::release_running(h, p, sim_world);
    h.clear_events(p, false, sim_world);
    go::release_others(h, p, sim_world);
    h.list_clear(p, PlayerList::Sites, true, sim_world);
    h.replace_view(p, None, sim_world);
    set_selected_viewed_unit(h, p, None, sim_world);
    h.unregister_doppelgangers(p, sim_world);
}

#[cfg(not(test))]
fn release_after_upgrades<H: PlayerBodyHost>(h: &mut H, p: PlayerHandle, sim_world: &mut crate::World) {
    drop_areas(h, p, true, sim_world);
    h.list_clear(p, PlayerList::Wonders, true, sim_world);
    h.list_clear(p, PlayerList::Sites, true, sim_world);
}

/// `Clear()`: the doppelgangers, the running groups, the selection and hot-key groups, the viewed unit, the events,
/// the areas and the patrols, then `RTSPlayer::Clear`.
pub fn clear<H: PlayerBodyHost>(h: &mut H, p: PlayerHandle, sim_world: &mut crate::World) {
    h.unregister_doppelgangers(p, sim_world);
    go::release_running(h, p, sim_world);
    go::clear_selections(h, p, sim_world);
    h.replace_view(p, None, sim_world);
    h.clear_events(p, true, sim_world);
    drop_areas(h, p, false, sim_world);
}

/// Pre-0xd7 saves have no off-map list. Adding a record only retains its
/// unit, so the list and holder counts can be restored in the same edit.
fn restore_old_off_map(world: &mut crate::World, player: PlayerHandle) {
    use super::player_lists::{ListReference, RefChange};
    let Some(view) = crate::world::WorldView::from_world(world) else { return };
    let time = view.game_time() as u32;
    let mut previous = None;
    let mut changes = Vec::new();
    while let Some(unit) = super::player_units::next_unit_in(world, player, previous) {
        let Some(u) = world.units().get_by_handle(unit) else { break };
        previous = Some(unit);
        if u.rts.mTileX != OFF_MAP {
            continue;
        }
        let y = u.rts.mTileY;
        let Some(lists) = world.player_by_handle_mut(player).and_then(|p| p.lists.as_deref_mut()) else { return };
        lists.off_map_add(&mut changes, unit, OFF_MAP, y, time);
        for change in changes.drain(..) {
            let RefChange::Retain(ListReference::Unit(handle)) = change else { unreachable!("off-map retain") };
            if let Some(id) = world.units().id_of_handle(handle) {
                world.units_mut().add_holder(id);
            }
        }
    }
}

pub struct TrafficRepair {
    pub(super) status: i32,
    pub(super) restore_towns: bool,
}

fn repair_traffic(world: &mut crate::World, player: PlayerHandle) -> TrafficRepair {
    super::atc::repair_player(world, player);
    let pl = world.player_by_handle_mut(player).expect("air traffic owner");
    pl.lists.as_deref_mut().expect("live player for mLists")[PlayerList::LoadedIds].clear();
    TrafficRepair { status: OK, restore_towns: pl.raw_id() >= 1 }
}

/// Site and wonder IDs are resolved in save order. Both lists only retain
/// units, so population can be recounted before releasing the world.
fn restore_placements(world: &mut crate::World, player: PlayerHandle) {
    use super::player::PlayerMutation;
    for (source, destination) in
        [(PlayerList::SiteIds, PlayerList::Sites), (PlayerList::WonderIds, PlayerList::Wonders)]
    {
        let ids = world.player_by_handle(player).and_then(|pl| pl.lists.as_deref()).expect("live player for mLists");
        let placed: Vec<_> = ids[source]
            .iter()
            .filter_map(|&id| {
                let unit = world.member_by_id(id as u32);
                let entry = world.snapshot(unit?);
                entry.complex.filter(|_| entry.has_tile_node)
            })
            .collect();
        for &handle in &placed {
            if let Some(id) = world.units().id_of_handle(handle) {
                world.units_mut().add_holder(id);
            }
        }
        let lists =
            world.player_by_handle_mut(player).and_then(|pl| pl.lists.as_deref_mut()).expect("live player for mLists");
        lists[destination].extend(placed.into_iter().map(UnitHandle::raw_u64));
        lists[source].clear();
    }
    super::player_units::RecountRoster(&[player]).apply_in(world);
}

fn finish_unit_repair(world: &mut crate::World, player: PlayerHandle, legacy: bool) {
    use super::player::PlayerMutation;
    if legacy {
        restore_old_off_map(world, player);
    } else {
        super::player_lists::repair_off_map(world, player);
    }
    super::player_units::RecountHeroes(player).apply_in(world);
}

/// Patrol repair can reenter when a point was already owned by a different route.
/// Retain the original group and prefix until that callback returns.
#[derive(Default)]
pub(super) struct Routes {
    index: usize,
    active: Option<(PatrolGroupId, super::patrol_group::Repair, Option<UnitHandle>)>,
}

impl Routes {
    fn next(&mut self, world: &mut crate::World, player: PlayerHandle) -> Option<(UnitHandle, PatrolGroupId)> {
        loop {
            if self.active.is_none() {
                let lists = world.player_by_handle(player)?.lists.as_deref()?;
                let &group = lists[PlayerList::Patrols].get(self.index)?;
                self.index += 1;
                let group = PatrolGroupId::from_raw(group).expect("live patrol group");
                self.active = Some((group, Default::default(), None));
            }
            let (group, repair, relinked) = self.active.as_mut()?;
            if let Ok(Some(unit)) = repair.advance(world, *group, relinked.take()) {
                *relinked = Some(unit);
                return Some((unit, *group));
            }
            // As in the original walk, a bad ID stops only its route.
            self.active = None;
        }
    }
}

/// All methods operate on an already borrowed roster. Only the actions
/// returned by advance_links are allowed to call back into the simulation.
pub(super) trait RepairRecords: GroupRecords {
    type Patrol;
    fn next_repair(
        &mut self,
        player: PlayerHandle,
        previous: Option<UnitHandle>,
        version: (u32, u32),
    ) -> Option<super::dop_repair::PendingRepair>;
    fn restore_placements(&mut self, player: PlayerHandle);
    fn patrols(&mut self, player: PlayerHandle, routes: &mut Routes) -> Option<(UnitHandle, PatrolGroupId)>;
    fn repair_traffic(&mut self, player: PlayerHandle) -> TrafficRepair;
    fn saved_towns(&mut self, player: PlayerHandle, apply: bool) -> (bool, Option<String>);
    fn next_player_unit(&mut self, player: PlayerHandle, previous: Option<UnitHandle>) -> Option<UnitHandle>;
    fn has_civ_points(&mut self, player: PlayerHandle) -> bool;
    fn restore_town_techs(&mut self, player: PlayerHandle);
    fn next_refresh(
        &mut self,
        player: PlayerHandle,
        adopt: bool,
        scan: &mut super::player_rest::PatrolScan,
    ) -> Option<Self::Patrol>;
    fn finish_unit_repair(&mut self, player: PlayerHandle, legacy: bool);
}

impl RepairRecords for crate::World {
    type Patrol = crate::cp::town_world::PatrolPoints;
    fn next_repair(
        &mut self,
        player: PlayerHandle,
        mut previous: Option<UnitHandle>,
        version: (u32, u32),
    ) -> Option<super::dop_repair::PendingRepair> {
        use super::dop_records::RecordUpdate;
        while let Some(unit) = super::player_units::next_unit_in(self, player, previous) {
            if let Some(repair) = super::dop_repair::BeginRepair(version).apply(self, unit) {
                return Some(repair);
            }
            previous = Some(unit);
        }
        None
    }

    fn restore_placements(&mut self, player: PlayerHandle) {
        restore_placements(self, player);
    }
    fn patrols(&mut self, player: PlayerHandle, routes: &mut Routes) -> Option<(UnitHandle, PatrolGroupId)> {
        routes.next(self, player)
    }
    fn repair_traffic(&mut self, player: PlayerHandle) -> TrafficRepair {
        repair_traffic(self, player)
    }
    fn saved_towns(&mut self, player: PlayerHandle, apply: bool) -> (bool, Option<String>) {
        super::town_save::repair_in(self, player, apply)
    }
    fn next_player_unit(&mut self, player: PlayerHandle, previous: Option<UnitHandle>) -> Option<UnitHandle> {
        super::player_units::next_unit_in(self, player, previous)
    }
    fn has_civ_points(&mut self, player: PlayerHandle) -> bool {
        self.player_by_handle(player)
            .is_some_and(|pl| !pl.civilization.mNoPointsAdded && pl.civilization.mAvailablePoints != 0)
    }
    fn restore_town_techs(&mut self, player: PlayerHandle) {
        restore_town_techs(self, player)
    }
    fn next_refresh(
        &mut self,
        player: PlayerHandle,
        adopt: bool,
        scan: &mut super::player_rest::PatrolScan,
    ) -> Option<Self::Patrol> {
        scan.advance(self, player, super::player_rest::TownRefresh::Repair { adopt })
    }
    fn finish_unit_repair(&mut self, player: PlayerHandle, legacy: bool) {
        finish_unit_repair(self, player, legacy)
    }
}

/// Saved computer tasks can refer to towns owned by later seats. From save
/// 0.260, restore them in seat order after the last town has been rebuilt.
/// Replacing a controller can destroy it before then, so any replacement
/// makes the entire roster use the original per-player order.
#[must_use]
pub struct RosterRepair {
    version: (u32, u32),
    deferred: Option<Vec<(crate::ids::PlayerHandle, i32)>>,
}

impl RosterRepair {
    /// Assign a scenario slot while its player can still be staged.
    pub fn claim_slot(world: &mut crate::World, player: PlayerHandle, name: &[u8]) {
        let seat = world.player_by_handle_mut(player).expect("loaded scenario player");
        seat.names.mName.assign_bytes(name);
        if !seat.is_human() {
            seat.computer_mut().expect("loaded computer player").fields.mReplaceOnLoad = true;
        }
    }

    /// Check again after the player's own repair, just before replacing it.
    pub fn needs_replacement(world: &crate::World, player: PlayerHandle) -> bool {
        let seat = world.player_by_handle(player).expect("loaded roster player");
        !seat.objects.mComputerPlayer.is_null()
            && seat.computer().expect("linked computer player").fields.mReplaceOnLoad
    }

    pub fn new(world: &crate::World, version: (u32, u32), players: &[PlayerHandle]) -> Self {
        let defer = crate::save_versions::EESaveHasTowns(version.0, version.1)
            && !players.iter().any(|&player| Self::needs_replacement(world, player));
        Self { version, deferred: defer.then(Vec::new) }
    }

    /// A replacement copy or closed player has no subsequent roster pass.
    pub fn individual(version: (u32, u32)) -> Self {
        Self { version, deferred: None }
    }
}

enum LinkPhase {
    Units(Option<UnitHandle>),
    Routes(Routes),
    Buildings(Option<UnitHandle>),
    Blink,
    Placements,
    Technologies,
    Patrols(super::player_rest::PatrolScan),
    Done,
}

pub(super) enum RepairCallback<T = crate::cp::town_world::PatrolPoints> {
    Unit(super::dop_repair::PendingRepair),
    Blink,
    Groups,
    Relink { unit: UnitHandle, group: PatrolGroupId },
    AddBuilding(UnitHandle),
    Diagnostic(String),
    Refresh(T),
    Done,
}

/// The load pass performs the HUD operation between restoring towns and sites.
/// No player or world borrow crosses that boundary.
#[must_use = "finish restoring the player's sites, groups, events and technologies"]
pub(super) struct PlayerRepair {
    player: PlayerHandle,
    version: (u32, u32),
    air_traffic: i32,
    phase: LinkPhase,
}

/// Rebuild the base player, patrols, air traffic and towns after applying civilization effects.
pub(super) fn begin_repair(player: PlayerHandle, version: (u32, u32)) -> PlayerRepair {
    PlayerRepair { player, version, air_traffic: OK, phase: LinkPhase::Units(None) }
}

impl PlayerRepair {
    /// Resume after the last game callback. A silent HUD check can
    /// restore sites and wonders immediately in the same roster borrow.
    pub(super) fn advance(&mut self, world: &mut crate::World) -> RepairCallback {
        self.advance_links(world)
    }

    pub(super) fn advance_links<R: RepairRecords>(&mut self, records: &mut R) -> RepairCallback<R::Patrol> {
        let p = self.player;
        let (major, minor) = self.version;
        let live = crate::save_versions::EESaveHasLiveState(major, minor);
        loop {
            match &mut self.phase {
                LinkPhase::Units(previous) => {
                    // A repair callback may replace the next link.
                    if let Some(repair) = records.next_repair(p, *previous, self.version) {
                        *previous = Some(repair.unit);
                        return RepairCallback::Unit(repair);
                    }
                    self.phase = LinkPhase::Routes(Routes::default());
                }
                LinkPhase::Routes(routes) => {
                    if let Some((unit, group)) = records.patrols(p, routes) {
                        return RepairCallback::Relink { unit, group };
                    }
                    let traffic = records.repair_traffic(p);
                    self.air_traffic = traffic.status;
                    self.phase = LinkPhase::Blink;
                    if traffic.restore_towns {
                        let (made, diagnostic) = records.saved_towns(p, false);
                        if !made {
                            self.phase = LinkPhase::Buildings(None);
                        }
                        if let Some(text) = diagnostic {
                            return RepairCallback::Diagnostic(text);
                        }
                    }
                }
                LinkPhase::Buildings(previous) => {
                    // Re-read mNext only after the previous building joined its town.
                    let Some(unit) = records.next_player_unit(p, *previous) else {
                        self.phase = LinkPhase::Blink;
                        continue;
                    };
                    *previous = Some(unit);
                    let v = records.snapshot(unit);
                    if let Some(complex) =
                        v.complex.filter(|_| !(live && v.land_building && !v.built && v.unit_type != TYPE_FARM))
                    {
                        return RepairCallback::AddBuilding(complex);
                    }
                }
                LinkPhase::Blink => {
                    self.phase = LinkPhase::Placements;
                    if records.has_civ_points(p) {
                        // The legacy blink routine always returned OK, even
                        // without a HUD. Its success supersedes traffic status.
                        self.air_traffic = OK;
                        return RepairCallback::Blink;
                    }
                }
                LinkPhase::Placements => {
                    records.restore_placements(p);
                    self.phase = LinkPhase::Technologies;
                    return RepairCallback::Groups;
                }
                LinkPhase::Technologies => {
                    records.restore_town_techs(p);
                    let (_, diagnostic) = records.saved_towns(p, true);
                    self.phase = LinkPhase::Patrols(Default::default());
                    if let Some(text) = diagnostic {
                        return RepairCallback::Diagnostic(text);
                    }
                }
                LinkPhase::Patrols(scan) => {
                    if let Some(route) = records.next_refresh(p, live, scan) {
                        return RepairCallback::Refresh(route);
                    }
                    records.finish_unit_repair(p, major == 0 && minor < 0xd7);
                    self.phase = LinkPhase::Done;
                }
                LinkPhase::Done => return RepairCallback::Done,
            }
        }
    }

    pub(super) fn repair_groups<H: PlayerBodyHost>(&self, h: &mut H, sim_world: &mut crate::World) -> i32 {
        let p = self.player;
        let version = self.version;
        if self.air_traffic == OK {
            go::repair_pointers(h, go::GroupSource::Active(p), sim_world);
        }
        for index in 0..20 {
            go::repair_pointers(h, go::GroupSource::Saved { player: p, index }, sim_world);
        }
        #[cfg(not(test))]
        visit_areas(h, p, PlayerList::Herds, Some(version), sim_world);
        #[cfg(test)]
        {
            let mut walk = ListWalk::Live(0);
            while let Some(herd) = h.next_entry(p, PlayerList::Herds, &mut walk) {
                h.herd_repair(herd, version, sim_world);
            }
        }
        h.register_herds(p, sim_world);
        h.repair_events_and_selection(p, version, sim_world)
    }
}

// ---- the second batch (the groups lane, round 2): the sight pulse, the map restrictions, the camouflage power, the
// construction site and team searches, the citizens' passability, the class button swap, the terrain's visibility,
// the patrol search, the damage, the tech tree's reset, the complex-unit walk and the constructors

/// `kTechDock`, `kTechNavyYard`, `kTechLighthouseOfAlexandria`, `kTechHurricane` (off on a waterless map)
const WATER_TECHS: [i64; 4] = [
    ee_data::known::tech::B_DOCK as i64,
    ee_data::known::tech::B_NAVY_YARD as i64,
    ee_data::known::tech::W_LIGHTHOUSE_OF_ALEXANDRIA as i64,
    ee_data::known::tech::ZZZHURRICANE as i64,
];
/// `kTechSpaceDock`, `kTechSpaceTurret`, `kTechMeteorStorm`, `kTechOrbitalSpaceStation` (off off a space map)
const SPACE_TECHS: [i64; 4] = [
    ee_data::known::tech::B_SPACE_DOCK as i64,
    ee_data::known::tech::B_SPACE_TURRET as i64,
    ee_data::known::tech::METEOR_STORM as i64,
    ee_data::known::tech::W_ORBITAL_SPACE_STATION as i64,
];
/// `kUnitTypeDock`, `kUnitTypeSpaceDock` (the Ctrl+D selection's unit type)
const TYPE_DOCK: i32 = ee_data::known::unit::B_DOCK;
const TYPE_SPACE_DOCK: i32 = ee_data::known::unit::B_SPACE_DOCK;
/// `kUnitTypeCitizen`
pub(super) const TYPE_CITIZEN: usize = ee_data::known::unit::CITIZEN as usize;
/// `kActionIdle`
#[cfg(not(test))]
const ACTION_IDLE: i64 = 5000;
/// `kWorldCamouflageTiming`
pub(super) const WORLD_CAMOUFLAGE_TIMING: u32 = 85;

#[derive(Clone, Copy, Debug, PartialEq)]
enum SightPulse {
    Begin(f32),
    Raise(f32),
    Lower,
    Restore,
}

#[derive(Debug, PartialEq)]
struct SightChange {
    unit: UnitHandle,
    tile: [u32; 2],
    on: bool,
}

impl SightPulse {
    /// Removing sight addresses the current complex part. Adding it addresses
    /// the original unit. Either call may have moved the unit or changed its part.
    fn advance(self, world: &mut crate::World, unit: UnitHandle) -> (Option<Self>, Option<SightChange>) {
        use super::cu_records::{FloatField, RecordQuery};
        let next = match self {
            Self::Begin(sight) => Some(Self::Raise(sight - FloatField::LineOfSight.resolve(world, Some(unit)))),
            Self::Raise(_) => Some(Self::Lower),
            Self::Lower => Some(Self::Restore),
            Self::Restore => None,
        };
        let on = matches!(self, Self::Raise(_) | Self::Restore);
        let units = world.units_mut();
        let part = units.get_by_handle(unit).and_then(|u| u.unit.mComplexUnit);
        let target = if on {
            if let Some(complex) = part.and_then(|id| units.get_mut(id)) {
                complex.complex.mSight = match self {
                    Self::Raise(value) => value,
                    _ => 0.,
                };
            }
            Some(unit)
        } else {
            part.and_then(|part| units.key_of(part))
        };
        let change = target.and_then(|target| {
            let u = units.get_by_handle(target)?;
            (u.rts.mObjectKind.mValue == super::kinds::EE_OBJECT_COMPLEX_UNIT).then_some(SightChange {
                unit: target,
                tile: [u.rts.mTileX as u32, u.rts.mTileY as u32],
                on,
            })
        });
        (next, change)
    }
}

/// Freeze the matching handles before the first call can change the player list.
/// Each step still resolves the unit's current part, tile and sight.
#[derive(Clone, Copy)]
pub(crate) enum PulseTargets {
    Exploration { player: PlayerHandle, unit: UnitHandle },
    Placed { player: usize, kind: i32, radius: f32 },
}

impl PulseTargets {
    fn collect(self, world: &crate::World) -> Pulses {
        let mut units = Vec::new();
        let radius = match self {
            Self::Exploration { player, unit } => {
                use super::player_units::{TYPE_CAPITOL, TYPE_TOWN_CENTER};
                let kind = super::rec::unit_and_class_in(world, unit).and_then(|(_, c)| c).map(|c| c.fields.mUnitType);
                if !matches!(kind, Some(TYPE_TOWN_CENTER | TYPE_CAPITOL))
                    || !super::player_civ::has_power_in(world, player, super::player_units::POWER_EXPLORATION)
                {
                    return Pulses { units: units.into_iter(), radius: 0., current: None };
                }
                let amount = world.tech().civ.power(super::player_units::POWER_EXPLORATION).map_or(0., |p| p.mAmount);
                let id = super::rec::unit_in(world, unit).map_or(0, |u| u.rts.mUnitID);
                let handle = super::uu_cases::world_unit_in(world, id);
                units.extend(handle);
                amount
            }
            Self::Placed { player, kind, radius } => {
                let player = super::player_units::Roster::Slot(player).resolve_key(world);
                let mut previous = None;
                while let Some(unit) =
                    player.and_then(|player| super::player_units::next_unit_in(world, player, previous))
                {
                    previous = Some(unit);
                    let Some(view) = crate::world::UnitView::from_world_handle(world, unit) else { continue };
                    let unit_type = view.class_in(world).map_or(0, |c| c.unit_type() as i32);
                    if view.has_tile_node() && unit_type == kind {
                        units.push(unit);
                    }
                }
                radius
            }
        };
        Pulses { units: units.into_iter(), radius, current: None }
    }

    #[cfg(not(test))]
    pub(crate) fn run(self, groups: &impl GroupHost, sim_world: &mut crate::World) {
        let owner = groups.world_owner();
        let mut pulses = None;
        loop {
            let next = owner.update_in(sim_world, |world| {
                let pass = pulses.get_or_insert_with(|| self.collect(world));
                let change = pass.advance(world)?;
                let sight = super::sight_host::PreparedSight::read(world, change.unit.raw_u64());
                let done = pass.current.is_none() && pass.units.as_slice().is_empty();
                Some((sight, change, done))
            });
            let Some((sight, change, done)) = next else { break };
            sight.run(owner, change.tile, change.on, sim_world);
            if done {
                break;
            }
        }
    }
}

struct Pulses {
    units: std::vec::IntoIter<UnitHandle>,
    radius: f32,
    current: Option<(UnitHandle, SightPulse)>,
}

impl Pulses {
    fn advance(&mut self, world: &mut crate::World) -> Option<SightChange> {
        loop {
            let (unit, phase) = match self.current.take() {
                Some(current) => current,
                None => (self.units.next()?, SightPulse::Begin(self.radius)),
            };
            let (next, change) = phase.advance(world, unit);
            self.current = next.map(|step| (unit, step));
            if change.is_some() {
                return change;
            }
        }
    }
}

/// Apply technology restrictions until a local Ctrl+D binding must change.
/// The next call observes any changes made by the shortcut handler.
pub struct MapRestrictions {
    player: PlayerHandle,
    step: DockStep,
}

enum DockStep {
    Clear,
    Water,
    Space,
    Done,
}

pub(super) trait MapRules {
    fn is_local(&mut self, player: PlayerHandle) -> bool;
    fn restrict_docks(&mut self, player: PlayerHandle, dock: Dock) -> bool;
}

impl MapRules for crate::World {
    fn is_local(&mut self, player: PlayerHandle) -> bool {
        let participant = self.player_by_handle(player).map(crate::world::PlayerView::from_player);
        let publication = crate::world::view::WorldPublication::for_player(participant);
        publication.view_in(self).and_then(|view| view.current_player_handle()) == Some(player.raw_u64())
    }
    fn restrict_docks(&mut self, player: PlayerHandle, dock: Dock) -> bool {
        let forbidden = super::rec::order_map(self).is_some_and(|map| match dock {
            Dock::Water => map.fields().get().mMapCharacteristics & 2 == 2,
            Dock::Space => !map.as_map().terrain.is_space_map(),
        });
        if forbidden {
            if let Some(tree) = self.player_by_handle(player).and_then(|p| p.objects.mTechnologies) {
                for tech in dock.technologies() {
                    // A scenario may supply a partial tree, and a mod may leave the space docks out.
                    if let Some(node) = self.tech().tree_get(tree, tech as i32) {
                        self.tech_mut().fields_mut(node).mIsAllowed = false;
                    }
                }
            }
        }
        forbidden
    }
}

impl MapRestrictions {
    pub fn new(player: PlayerHandle) -> Self {
        Self { player, step: DockStep::Clear }
    }
    pub fn advance(&mut self, world: &mut crate::World) -> std::ops::ControlFlow<Option<i32>> {
        self.apply(world)
    }

    pub(super) fn apply(&mut self, rules: &mut impl MapRules) -> std::ops::ControlFlow<Option<i32>> {
        use std::ops::ControlFlow::{Break, Continue};
        loop {
            let dock = match self.step {
                DockStep::Clear => {
                    self.step = DockStep::Water;
                    if rules.is_local(self.player) {
                        return Break(None);
                    }
                    continue;
                }
                DockStep::Water => {
                    self.step = DockStep::Space;
                    Dock::Water
                }
                DockStep::Space => {
                    self.step = DockStep::Done;
                    Dock::Space
                }
                DockStep::Done => return Continue(()),
            };
            if !rules.restrict_docks(self.player, dock) && rules.is_local(self.player) {
                return Break(Some(match dock {
                    Dock::Water => TYPE_DOCK,
                    Dock::Space => TYPE_SPACE_DOCK,
                }));
            }
        }
    }
}

#[derive(Clone, Copy)]
pub(super) enum Dock {
    Water,
    Space,
}

impl Dock {
    pub(super) fn technologies(self) -> [i64; 4] {
        match self {
            Self::Water => WATER_TECHS,
            Self::Space => SPACE_TECHS,
        }
    }
}

fn restore_town_techs(world: &mut crate::World, player: PlayerHandle) {
    let Some(pl) = world.player_by_handle(player) else { return };
    if pl.objects.mTechnologies.is_some() {
        repair_town_techs(world, player).expect("the tree's town tech nodes");
    }
}

/// Resolve the three nodes before changing permissions so a partial
/// standalone catalog can fail without modifying any technology.
pub(super) fn repair_town_techs(world: &mut crate::World, player: PlayerHandle) -> Option<()> {
    let pl = world.player_by_handle(player)?;
    let tree = pl.objects.mTechnologies?;
    let capitols = pl.saved.mNumCapitols;
    let tech = world.tech_mut();
    let capitol = tech.tree_get(tree, TECH_CAPITOL as i32)?;
    let settlement = tech.tree_get(tree, TECH_SETTLEMENT as i32)?;
    let town = tech.tree_get(tree, TECH_TOWN_CENTER as i32)?;
    tech.fields_mut(capitol).mIsAllowed = capitols == 0;
    let obsolete = tech.is_obsolete(settlement);
    if !obsolete {
        tech.fields_mut(settlement).mIsAllowed = capitols > 0;
    }
    tech.fields_mut(town).mIsAllowed = obsolete && capitols > 0;
    Some(())
}

/// `EnableCamouflagePower()` (`on`) / `DisableCamouflagePower()`: with the power, each complex unit of its set gets
/// the cloak timer when idle (on), or is uncloaked and made uncloakable with its timers cleared (off).
pub fn camouflage<H: PlayerBodyHost>(h: &mut H, p: PlayerHandle, on: bool, sim_world: &mut crate::World) {
    h.apply_camouflage(p, on, sim_world);
}

fn distance_squared(a: (i32, i32), b: (i32, i32)) -> i32 {
    let (dx, dy) = (a.0.wrapping_sub(b.0), a.1.wrapping_sub(b.1));
    dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy))
}

/// `GetNearestConstructionSite(unit)`: the first nearest site within a squared distance below 100 .
pub(super) fn nearest_construction_site(world: &crate::World, p: PlayerHandle, unit: UnitHandle) -> Option<UnitHandle> {
    let tile = |u| super::rec::unit_in(world, u).map(|u| (u.rts.mTileX, u.rts.mTileY)).unwrap_or_default();
    let center = tile(unit);
    let lists = world.player_by_handle(p).and_then(|pl| pl.lists.as_deref()).expect("live player for mLists");
    lists[PlayerList::Sites]
        .iter()
        .filter_map(|&site| UnitHandle::from_u64(site))
        .map(|site| (site, distance_squared(center, tile(site))))
        .filter(|&(_, distance)| distance < 100)
        .min_by_key(|&(_, distance)| distance)
        .map(|(site, _)| site)
}

/// `GetCitizenPassability()`: the citizens' terrain mask as passability flags (1 land 4, 0x200 1, 2 2, 0x1000 8).
pub(crate) fn citizen_passability_in(world: &crate::World, p: PlayerHandle) -> i32 {
    use super::player::PlayerQuery;
    let stats = super::player_upgrades::SlotAt(TYPE_CITIZEN).read(world, Some(p)).upgrade;
    world.upgrade(stats).map_or(0, |s| passability(s.fields.mTerrainMask))
}

fn passability(flags: u32) -> i32 {
    let mut result = 0;
    if flags & 1 != 0 {
        result = 4;
    }
    if flags & 0x200 != 0 {
        result |= 1;
    }
    if flags & 2 != 0 {
        result |= 2;
    }
    if flags & 0x1000 != 0 {
        result |= 8;
    }
    result
}

/// `GetTeamIndex()`: the first team holding the player's id (0 none).
pub(crate) fn team_index(world: &crate::World, p: PlayerHandle) -> usize {
    let id = world.player_by_handle(p).map_or(0, crate::world::Player::raw_id);
    world.teams.iter().position(|members| members.contains(&id)).unwrap_or(0)
}

/// Only a human player with a loaded class button participates in a swap.
/// The class table bounds apply even to staged players and missing classes.
pub(crate) fn has_loaded_buttons(world: &crate::World, player: PlayerHandle, class: u32) -> bool {
    use super::player::PlayerQuery;
    let stats = super::player_upgrades::SlotAt(class as usize).read(world, Some(player)).upgrade;
    world.upgrade(stats).is_some_and(|u| u.fields.mButtonLoadCount > 0)
        && world.player_by_handle(player).is_some_and(|p| !p.objects.mHumanPlayer.is_null())
}

pub(super) fn copy_visibility(map: &mut crate::world::Map, index: usize) {
    let size = map.size() as u32;
    for x in 0..size {
        for y in 0..size {
            if let Some(tile) = map.tile(i64::from(x), i64::from(y)) {
                let count = tile.visibility(index) as u16;
                map.terrain.set_tile_reference_count(x, y, count);
            }
        }
    }
}

#[test]
fn visibility_copies_the_selected_players_byte_and_skips_grid_holes() {
    let mut map = crate::world::Map::new(1.0);
    map.rts.mSize = 4;
    map.rts.mU19561C = 4;
    map.reserve_tiles(16);
    map.reset_grid(16);
    let (index, _) = map.take_next_tile(2.5).unwrap();
    map.set_grid_slot(1, 2, Some(index));
    map.tile_mut(1, 2).unwrap().set_visibility_word(1, 0x1234_abcd);
    map.terrain.create_flat_mesh(4, 4);
    map.terrain.set_tile_reference_count(2, 1, 91);
    copy_visibility(&mut map, 3);
    assert_eq!(map.terrain.tile(1, 2).reference_count, 0x34);
    assert_eq!(map.terrain.tile(2, 1).reference_count, 91);
    copy_visibility(&mut map, 2);
    assert_eq!(map.terrain.tile(1, 2).reference_count, 0xcd);
}

/// Copy visibility to the published terrain in column order under a single map borrow.
pub fn refresh_terrain_visibility(world: &mut crate::World, player: PlayerHandle) {
    // Use the published RTS map, which can be behind an editor test map.
    let Some(handle) = crate::world::WorldView::from_world(world).and_then(|v| v.map()).map(|m| m.handle()) else {
        return;
    };
    let Some(index) = world.player_by_handle(player).map(|p| p.raw_id() as usize) else { return };
    if let Some(map) = world.map_by_handle_mut(handle) {
        copy_visibility(map, index);
    }
}

/// GetPatrolGroup: the first list entry with the saved ID. An empty or
/// stale list slot counts as ID zero and ends the search with no route.
pub(super) struct PatrolById(pub u32);

impl crate::units::player::PlayerQuery for PatrolById {
    type Output = Option<PatrolGroupId>;
    fn read(self, world: &crate::World, player: Option<PlayerHandle>) -> Self::Output {
        let lists =
            world.player_by_handle(player).and_then(|owner| owner.lists.as_deref()).expect("live player for mLists");
        lists[PlayerList::Patrols]
            .iter()
            .map(|&g| PatrolGroupId::from_raw(g))
            .find(|&g| g.and_then(|g| world.patrol_groups().get(g)).map_or(0, |route| route.id()) == self.0)
            .flatten()
    }
}

/// `DamageTaken(from, amount, unit)`: the damage counted against its player; an enemy's puts the player in combat.
pub(crate) fn record_damage(world: &mut crate::World, player: PlayerHandle, from: usize, amount: i32) {
    let Some(pl) = world.player_by_handle_mut(player) else { return };
    pl.fields.mDamageFrom[from] += amount;
    if from == 0 {
        return;
    }
    use crate::ai::MatchRoster;
    let attacker = match MatchRoster::current(world) {
        Some(MatchRoster::Published(view)) => view.player_in(world, from),
        Some(MatchRoster::Installed(world)) => {
            let Some(slot) = crate::ids::PlayerId::from_index(from) else { return };
            let Some(attacker) = crate::world::PlayerView::from_world(world, slot) else { return };
            Some(attacker)
        }
        None => return,
    };
    if attacker.as_ref().is_some_and(|other| other.handle() == player.raw_u64()) {
        return;
    }
    let index = attacker.map_or(0, |other| other.id()) as usize;
    let pl = world.player_by_handle_mut(player).expect("damage recipient");
    if pl.saved.mEnemies[index] != 0 {
        pl.saved.mCombatState = 2;
    }
}

/// `GetNextComplexUnit(unit)`: the next unit after `unit` (the first for none) with a complex unit, its complex unit (none
/// at the end, or for a player whose last unit is none).
pub(super) fn next_complex_unit(
    world: &crate::World,
    player: PlayerHandle,
    mut previous: Option<UnitHandle>,
) -> Option<UnitHandle> {
    if world.player_by_handle(player).is_none_or(|pl| pl.objects.mLastUnit.is_null()) {
        return None;
    }
    while let Some(unit) = super::player_units::next_unit_in(world, player, previous) {
        let view = crate::world::UnitView::from_world_handle(world, unit)?;
        let complex = view.complex_unit_in(world).map(|complex| complex.key());
        if complex.is_some() {
            return complex;
        }
        previous = Some(unit);
    }
    None
}

/// The two controller types supported by player construction.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NewKind {
    Human,
    Computer,
}

fn prepare_controller(pl: &mut crate::world::Player, kind: NewKind) {
    use super::player_objects::{ComputerPlayerHandle, HumanPlayerHandle};
    pl.objects.mComputerPlayer = ComputerPlayerHandle::NONE;
    pl.objects.mHumanPlayer = HumanPlayerHandle::NONE;
    if kind == NewKind::Human {
        pl.kind.mKind = super::player_kind::EeUnitsPlayerKindTag::Human;
        pl.names.mHumanName.assign_str("");
        pl.objects.mHumanPlayer = HumanPlayerHandle::from_raw(pl.as_handle() as usize);
    }
}

/// The viewed-unit fields, list containers and group queues belong to the
/// allocation before it becomes visible, including during reset callbacks.
struct RegisterPlayer(Box<crate::world::Player>);

impl RegisterPlayer {
    fn install(self, w: &mut crate::World) -> PlayerHandle {
        let mut player = self.0;
        player.events = super::player_events::EeUnitsPlayerEventList::new(w);
        player.objects.mViewedUnit = super::player_objects::RtsUnitHandle::NONE;
        player.objects.mSelectedViewedUnit = super::player_objects::RtsUnitHandle::NONE;
        reset_queues(&mut player);
        player.lists = Some(Box::default());
        player.group_lists = Some(go::EeUnitsPlayerGroups::default());
        w.register_unplaced_player(player)
    }
}

/// Initial game options. Loaded players retain the values read from their save instead.
pub struct StartingResources {
    pub citizens: i32,
    pub civ_points: Option<u32>,
    pub caps: [i32; 5],
}

/// Stage a game-state player without replacing a still-installed player in the same slot.
pub struct StagePlayer {
    pub index: usize,
    pub handle: PlayerHandle,
    pub initial: Option<StartingResources>,
}

impl StagePlayer {
    pub fn stage(self, world: &mut crate::World) {
        // A previous game may still occupy this slot. Always initialize the
        // exact new allocation, independently of which player is visible.
        if let Some(initial) = self.initial {
            let player = world.player_by_handle_mut(self.handle).expect("new player registered before staging");
            if let Some(points) = initial.civ_points {
                player.civilization.mMaxPoints = points;
                player.civilization.mAvailablePoints = points;
            }
            player.fields.mMaxStartingCitizens = initial.citizens;
            player.saved.mResourceCaps[2..].copy_from_slice(&initial.caps);
        }
        if let Some(id) = crate::ids::PlayerId::from_index(self.index) {
            world.stage_player(id, self.handle);
        }
    }
}

/// Normal game and replacement players rebind their tree. Editor-created
/// players instead retain the binding from their named constructor.
#[derive(Clone, Copy)]
pub enum TreeBinding {
    Keep,
    Bind,
}

/// Publish a new RTS slot or rebind an unchanged player to its technology tree.
pub struct InstallPlayer {
    pub slot: Option<crate::ids::PlayerId>,
    pub handle: Option<PlayerHandle>,
    pub binding: TreeBinding,
}

impl InstallPlayer {
    /// Keep the returned allocation alive until the caller has released the world borrow.
    pub fn install(
        self,
        world: &mut crate::World,
    ) -> (Option<Box<crate::world::Player>>, Option<crate::ids::TechTreeId>) {
        // None rebinds an unchanged RTS slot without replacing its owner.
        let old = self.slot.and_then(|slot| match self.handle {
            None => world.take_player(slot),
            Some(player) => world.install_player_from_handle(slot, player),
        });
        if matches!(self.binding, TreeBinding::Keep) {
            return (old, None);
        }
        let slot = world.player_id_of_addr(self.handle).expect("installed technology owner");
        let player = world.player(slot).expect("technology owner occupies a slot");
        let tree = TreeOwner::of(player).bind(world);
        (old, Some(tree))
    }
}

struct TreeOwner {
    tree: crate::ids::TechTreeId,
    player: super::player_objects::HumanPlayerHandle,
    index: i32,
}

impl TreeOwner {
    fn of(player: &crate::world::Player) -> Self {
        Self {
            tree: player.objects.mTechnologies.expect("player has a technology tree"),
            player: super::player_objects::HumanPlayerHandle::from_raw(player.as_handle() as usize),
            index: player.raw_id() as i32,
        }
    }

    fn bind(self, world: &mut crate::World) -> crate::ids::TechTreeId {
        let record = world.tech_mut().tree_fields_mut(self.tree);
        record.mPlayer = self.player;
        record.mPlayerIndex = self.index;
        self.tree
    }
}

enum ResetTarget {
    Controller(NewKind),
    Economy,
}

/// Runs after Reset or the global tree copy returns. Neither external call
/// can retain a borrow of the player or of the old tree.
struct FinishReset {
    handle: PlayerHandle,
    target: ResetTarget,
    bind_tree: bool,
}

impl FinishReset {
    fn finish(self, world: &mut crate::World) {
        let Some(player) = world.player_by_handle_mut(self.handle) else {
            assert!(matches!(self.target, ResetTarget::Economy), "registered player");
            return;
        };
        // SetPlayer immediately overwrote SetPlayerIndex with the actual
        // player ID. No callback observed the intermediate assignment.
        let owner = self.bind_tree.then(|| TreeOwner::of(player));
        match self.target {
            ResetTarget::Controller(kind) => prepare_controller(player, kind),
            ResetTarget::Economy => {
                player.fields.mBB44 = false;
                player.fields.mPopulationLimitBonus = 0;
                player.fields.mTributeFee = super::player::EE_UNITS_PLAYER_TRIBUTE_FEE;
            }
        }
        if let Some(owner) = owner {
            owner.bind(world);
        }
    }
}

/// The database copy can replace the tree. Bind the current one only
/// after that callback returns.
pub(super) fn finish_editor_reset(world: &mut crate::World, player: PlayerHandle) {
    FinishReset { handle: player, target: ResetTarget::Economy, bind_tree: true }.finish(world);
}

enum RetireAssets {
    Media(ListWalk),
    Tree,
    Unlink,
    Traffic(super::atc::RetireTraffic),
    Upgrades(std::ops::Range<usize>),
}

enum ReleaseAsset {
    Media(u64),
    Tree(crate::ids::TechTreeId),
    Airport(super::atc::AirportRelease),
    Upgrade(super::upgrade_media::MediaSession),
}

impl RetireAssets {
    /// Keep the tree linked during deletion. After the last airport release,
    /// freeze the class count for the media callbacks and clear the live slots
    /// only when the entire batch has returned.
    fn advance(&mut self, world: &mut crate::World, player: PlayerHandle) -> Option<ReleaseAsset> {
        loop {
            match self {
                Self::Media(walk) => {
                    // Freeze the original length only. A callback may replace
                    // any earlier entry before we reach it.
                    let lists =
                        world.player_by_handle_mut(player).and_then(|p| p.lists.as_mut()).expect("live player lists");
                    let entries = &mut lists[PlayerList::Media];
                    while let Some(media) = walk.next(entries) {
                        if media != 0 {
                            return Some(ReleaseAsset::Media(media));
                        }
                    }
                    *entries = Vec::new();
                    *self = Self::Tree;
                }
                Self::Tree => {
                    *self = Self::Unlink;
                    if let Some(tree) = world.player_by_handle(player).and_then(|p| p.objects.mTechnologies) {
                        return Some(ReleaseAsset::Tree(tree));
                    }
                }
                Self::Unlink => {
                    if let Some(pl) = world.player_by_handle_mut(player) {
                        pl.objects.mTechnologies = None;
                    }
                    *self = Self::Traffic(super::atc::RetireTraffic::new(player));
                }
                Self::Traffic(cursor) => {
                    if let Some(airport) = cursor.advance(world) {
                        return Some(ReleaseAsset::Airport(airport));
                    }
                    *self = Self::Upgrades(0..world.unit_classes().len());
                }
                Self::Upgrades(slots) => {
                    if let Some(session) =
                        super::upgrade_media::MediaSession::next_release(world, player.raw_u64(), slots)
                    {
                        return Some(ReleaseAsset::Upgrade(session));
                    }
                    if let Some(pl) = world.player_by_handle_mut(player) {
                        pl.objects.upgrades.clear();
                    }
                    return None;
                }
            }
        }
    }
}

/// An earlier release may have loaded effects again. Remove only the
/// first matching handle for each effect before unloading it.
fn retire_effect(
    world: &mut crate::World,
    player: PlayerHandle,
    assets: &crate::tech::area_records::AreaRecords,
    remaining: &mut std::array::IntoIter<i64, 3>,
) -> Option<u64> {
    for id in remaining {
        let media = assets.graphic_effects.get(id as u32) as u64;
        if media != 0 {
            let lists = world.player_by_handle_mut(player).and_then(|p| p.lists.as_mut()).expect("live player lists");
            if lists.remove(PlayerList::Media, media) {
                return Some(media);
            }
        }
    }
    None
}

struct RetirePlayer(PlayerHandle);

impl RetirePlayer {
    fn detach(self, w: &mut crate::World) -> Option<Box<crate::world::Player>> {
        let mut player = super::us_fill::detach_player(w, self.0)?;
        reset_queues(&mut player);
        player.lists = None;
        player.group_lists = None;
        player.events.shutdown(w);
        Some(player)
    }
}

fn reset_queues(p: &mut crate::world::Player) {
    p.fields.mQueued.map.clear();
    p.fields.mWonderState.counts.clear();
    p.fields.mWonderState.powers.clear();
}

#[cfg(not(test))]
pub mod game {
    use super::*;
    use crate::tech::tree_objects as to;
    use crate::units::group_host::{GameGroups, GroupWorld, OwnedGroups};
    use crate::units::player_native::PlayerMutation;
    use crate::units::{
        player::{self, PlayerQuery},
        player_events, player_lists, player_native as native, player_rest, player_units, upgrade_media,
    };

    use crate::ai::units_state::{Pause, RetirePlayer as Scripts, Retirement};
    use std::ops::ControlFlow::{self, Break, Continue};

    impl RosterRepair {
        /// Re-resolve the controllers now that every surviving town is installed.
        pub fn finish(self, owner: &dyn crate::world::game_hooks::GameWorld, sim_world: &mut crate::World) {
            use crate::cp::player_game::{restore_managers, Cp};
            if let Some(queue) = self.deferred {
                for (player, result) in queue {
                    restore_managers(&Cp::in_world(owner, player, sim_world), self.version, result, sim_world);
                }
            }
        }
    }

    /// Restore one player's links after reapplying its purchased civilization.
    /// Only presentation leaves the engine. A callback can change the next unit
    /// in the roster, so take a fresh world borrow for each subsequent step.
    #[must_use]
    pub struct LoadedPlayerRepair<'a> {
        owner: &'a dyn crate::world::game_hooks::GameWorld,
        links: PlayerRepair,
        computer: Option<crate::cp::place_game::EeCpPlaceCtx>,
        roster: &'a mut RosterRepair,
        events: Option<i32>,
    }

    impl<'a> LoadedPlayerRepair<'a> {
        pub fn new(
            owner: &'a dyn crate::world::game_hooks::GameWorld,
            player: PlayerHandle,
            roster: &'a mut RosterRepair,
        ) -> Self {
            Self { owner, links: begin_repair(player, roster.version), computer: None, roster, events: None }
        }

        pub fn advance(&mut self, world: &mut crate::World) -> RepairStep<'_, 'a> {
            if matches!(self.links.phase, LinkPhase::Units(None)) {
                self.computer = crate::cp::player_game::computer_context(world, self.links.player);
                if let Some(ctx) = &mut self.computer {
                    ctx.capture = ctx.session.recording.active();
                }
            }
            let callback = self.links.advance(world);
            RepairStep { callback, load: self }
        }
    }

    #[must_use]
    pub struct RepairStep<'step, 'session> {
        callback: RepairCallback,
        load: &'step mut LoadedPlayerRepair<'session>,
    }

    #[must_use]
    #[derive(Debug, Eq, PartialEq)]
    pub enum RepairProgress {
        Continue,
        Blink,
        Diagnostic(String),
        Done,
    }

    impl RepairStep<'_, '_> {
        /// Run after the world borrow ends, including the final manager pass.
        pub fn resume(self, sim_world: &mut crate::World) -> RepairProgress {
            use crate::units::player_areas::Areas;
            let load = self.load;
            let owner = load.owner;
            let player = load.links.player;
            match self.callback {
                RepairCallback::Unit(repair) => repair.finish(owner, sim_world),
                RepairCallback::Relink { unit, group } => crate::units::cu_world::set_patrol_group(
                    &mut crate::units::cu_body::game::Game::for_owner(owner),
                    Some(unit),
                    Some(group),
                    sim_world,
                ),
                RepairCallback::AddBuilding(unit) => {
                    native::OwnedPlayerAreas { owner, player }.add_unit_to_town(unit, sim_world);
                }
                RepairCallback::Refresh(route) => route.apply(owner, sim_world),
                RepairCallback::Diagnostic(text) => return RepairProgress::Diagnostic(text),
                RepairCallback::Blink => return RepairProgress::Blink,
                RepairCallback::Groups => {
                    load.events = Some(load.links.repair_groups(&mut GameGroups::for_owner(owner), sim_world));
                }
                RepairCallback::Done => {
                    if let Some(ctx) = load.computer.take() {
                        let result = load.events.expect("group repair precedes manager repair");
                        if let Some(queue) = &mut load.roster.deferred {
                            queue.push((ctx.player, result));
                        } else {
                            use crate::cp::player_game::{restore_managers, Cp};
                            restore_managers(&Cp { owner, ctx }, load.links.version, result, sim_world);
                        }
                    }
                    return RepairProgress::Done;
                }
            }
            RepairProgress::Continue
        }
    }

    enum ResetPhase {
        Register(Box<crate::world::Player>),
        Records(PlayerHandle),
        Clear(PlayerHandle, Box<player_events::EventBatch>),
        Effects(PlayerHandle, PlayerEffects),
    }

    enum ResetCallback {
        Groups(PlayerHandle),
        Clear(PlayerHandle, Box<(player_events::EventBatch, player_events::EventBoundary)>),
        Load(PlayerHandle, PlayerEffects, u64),
    }

    /// Registration precedes group creation. Named players bind the database
    /// tree only after the final effect has been installed.
    pub struct Construction {
        phase: ResetPhase,
        kind: NewKind,
        named: bool,
    }

    pub struct ConstructionPause {
        callback: ResetCallback,
        kind: NewKind,
        named: bool,
    }

    pub struct Constructed {
        player: PlayerHandle,
        warnings: crate::ai::personality::Warnings,
    }

    impl Constructed {
        pub fn report(self) -> PlayerHandle {
            self.warnings.report();
            self.player
        }
    }

    impl Construction {
        pub fn new(player: Box<crate::world::Player>, kind: NewKind, named: bool) -> Self {
            Self { phase: ResetPhase::Register(player), kind, named }
        }

        pub fn advance(self, world: &mut crate::World) -> ControlFlow<Constructed, ConstructionPause> {
            self.advance_at(world, None)
        }

        /// The candidate has no registration callbacks. Its newly created groups
        /// cannot contain running orders, selection members or viewed units.
        /// Do not silently skip any other delivery boundary.
        pub(crate) fn stage_native(
            self,
            world: &mut crate::World,
            difficulty: u32,
        ) -> Result<PlayerHandle, &'static str> {
            let Continue(ConstructionPause { callback: ResetCallback::Groups(handle), kind, named }) =
                self.advance_at(world, Some(difficulty))
            else {
                return Err("unexpected native registration phase");
            };
            let mut next = Self { phase: ResetPhase::Records(handle), kind, named };
            loop {
                match next.advance_at(world, Some(difficulty)) {
                    Break(done) => return Ok(done.player),
                    Continue(ConstructionPause { callback: ResetCallback::Load(player, mut effects, _), .. }) => {
                        // The native catalog supplies effect metadata for timing. No
                        // renderer acquired media, so never record an unload obligation.
                        effects.loaded = None;
                        next = Self { phase: ResetPhase::Effects(player, effects), kind, named };
                    }
                    Continue(_) => return Err("native registration requires external delivery"),
                }
            }
        }

        fn advance_at(
            self,
            world: &mut crate::World,
            difficulty: Option<u32>,
        ) -> ControlFlow<Constructed, ConstructionPause> {
            let Self { phase, kind, named } = self;
            let pause = |callback| Continue(ConstructionPause { callback, kind, named });
            let (player, mut effects) = match phase {
                ResetPhase::Register(player) => {
                    let handle = RegisterPlayer(player).install(world);
                    go::ResetGroups(handle).apply_in(world);
                    return pause(ResetCallback::Groups(handle));
                }
                ResetPhase::Records(player) => {
                    if let Some(mut clear) = reset_records(world, player) {
                        if let Some(boundary) = clear.advance(world) {
                            return pause(ResetCallback::Clear(player, Box::new((clear, boundary))));
                        }
                    }
                    (player, PlayerEffects::begin(world, player))
                }
                ResetPhase::Clear(player, mut clear) => {
                    if let Some(boundary) = clear.advance(world) {
                        return pause(ResetCallback::Clear(player, Box::new((*clear, boundary))));
                    }
                    (player, PlayerEffects::begin(world, player))
                }
                ResetPhase::Effects(player, effects) => (player, effects),
            };
            if let Some(media) = effects.advance(world, player) {
                return pause(ResetCallback::Load(player, effects, media));
            }
            FinishReset { handle: player, target: ResetTarget::Controller(kind), bind_tree: named }.finish(world);
            let mut warnings = crate::ai::personality::Warnings::default();
            if kind == NewKind::Computer {
                if let Some(level) = difficulty {
                    crate::cp::player_game::construct_at_difficulty(world, player, &mut warnings, level);
                } else {
                    crate::cp::player_game::construct_in(world, player, &mut warnings);
                }
            }
            Break(Constructed { player, warnings })
        }
    }

    impl ConstructionPause {
        pub fn resume(
            self,
            owner: &dyn crate::world::game_hooks::GameWorld,
            sim_world: &mut crate::World,
        ) -> Construction {
            let phase = match self.callback {
                ResetCallback::Groups(player) => {
                    clear_reset_groups(&mut GameGroups::for_owner(owner), player, sim_world);
                    ResetPhase::Records(player)
                }
                ResetCallback::Clear(player, clear) => {
                    let (batch, boundary) = *clear;
                    boundary.deliver(owner, sim_world);
                    ResetPhase::Clear(player, Box::new(batch))
                }
                ResetCallback::Load(player, effects, media) => {
                    effects.assets.object_media(owner, media as usize, true, sim_world);
                    ResetPhase::Effects(player, effects)
                }
            };
            Construction { phase, kind: self.kind, named: self.named }
        }
    }

    enum Phase {
        Scripts(Scripts),
        BeginResources,
        Resources(RetireAssets, std::sync::Arc<crate::tech::area_records::AreaRecords>),
        Effects(std::array::IntoIter<i64, 3>, std::sync::Arc<crate::tech::area_records::AreaRecords>),
    }

    enum Callback {
        Script(Pause),
        Released(Box<crate::ai::units_state::Released>),
        Asset(ReleaseAsset),
        Areas,
    }

    /// Keep the allocation registered until the script and all gameplay
    /// resources are released. A script reset never detaches the player.
    pub struct PlayerRetirement {
        player: PlayerHandle,
        reason: Retirement,
        phase: Phase,
    }

    pub struct RetirementPause {
        cursor: PlayerRetirement,
        callback: Callback,
    }

    impl PlayerRetirement {
        pub fn reset_scripts(player: PlayerHandle) -> Self {
            Self { player, reason: Retirement::Reset, phase: Phase::Scripts(Scripts::Detach(Retirement::Reset)) }
        }
        pub fn destroy(player: PlayerHandle) -> Self {
            Self { player, reason: Retirement::Destroy, phase: Phase::Scripts(Scripts::Delete) }
        }
        pub fn advance(
            mut self,
            world: &mut crate::World,
        ) -> ControlFlow<Option<Box<crate::world::Player>>, RetirementPause> {
            let callback = match &mut self.phase {
                Phase::BeginResources => {
                    let mut cursor = RetireAssets::Media(ListWalk::Backward(None));
                    let assets = world.shared.areas.clone();
                    let next = cursor.advance(world, self.player);
                    self.phase = Phase::Resources(cursor, assets);
                    next.map_or(Callback::Areas, Callback::Asset)
                }
                Phase::Scripts(scripts) => match scripts.advance(world, crate::ai::CpHandle(self.player)) {
                    None => return Break(None),
                    Some(Continue(pause)) => Callback::Script(pause),
                    Some(Break(released)) => Callback::Released(Box::new(released)),
                },
                Phase::Resources(cursor, _) => {
                    cursor.advance(world, self.player).map_or(Callback::Areas, Callback::Asset)
                }
                Phase::Effects(remaining, assets) => match retire_effect(world, self.player, assets, remaining) {
                    Some(media) => Callback::Asset(ReleaseAsset::Media(media)),
                    None => return Break(RetirePlayer(self.player).detach(world)),
                },
            };
            Continue(RetirementPause { cursor: self, callback })
        }
    }

    impl RetirementPause {
        pub fn resume(
            self,
            owner: &dyn crate::world::game_hooks::GameWorld,
            sim_world: &mut crate::World,
        ) -> Option<PlayerRetirement> {
            let Self { mut cursor, callback } = self;
            let p = cursor.player;
            match callback {
                Callback::Script(Pause::ReleaseUnit(unit)) => crate::units::cu_fwd_view::release_unit_ref_in(
                    owner,
                    crate::ids::UnitHandle::from_u64(unit),
                    sim_world,
                ),
                Callback::Script(Pause::Close(vm)) => vm.close(),
                Callback::Released(released) => {
                    drop(released);
                    if cursor.reason == Retirement::Reset {
                        return None;
                    }
                    release_before_tree(&mut GameGroups::for_owner(owner), p, sim_world);
                    cursor.phase = Phase::BeginResources;
                }
                Callback::Asset(ReleaseAsset::Media(media)) => {
                    let (Phase::Resources(_, assets) | Phase::Effects(_, assets)) = &cursor.phase else {
                        unreachable!()
                    };
                    assets.object_media(owner, media as usize, false, sim_world);
                }
                Callback::Asset(ReleaseAsset::Tree(id)) => to::delete_tree_in(owner, id, sim_world),
                Callback::Asset(ReleaseAsset::Airport(airport)) => airport.release(owner, sim_world),
                Callback::Asset(ReleaseAsset::Upgrade(session)) => {
                    upgrade_media::game::unload_player_upgrade(owner, session, sim_world)
                }
                Callback::Areas => {
                    let Phase::Resources(_, assets) = cursor.phase else { unreachable!() };
                    release_after_upgrades(&mut GameGroups::for_owner(owner), p, sim_world);
                    cursor.phase = Phase::Effects(PLAYER_EFFECTS.into_iter(), assets);
                }
            }
            Some(cursor)
        }
    }

    pub(crate) use super::CreateTechTree;
    use crate::ids::UnitSetHandle;
    struct CamouflageUnits;
    impl PlayerQuery for CamouflageUnits {
        type Output = Option<UnitSetHandle>;
        fn read(self, w: &crate::World, _: Option<crate::ids::PlayerHandle>) -> Self::Output {
            // The power table also has entries for unloaded slots.
            let id = crate::tech_consts::EECivPowerID::kCivPowerCamouflage as i32;
            let index = (id - crate::tech::civ::POWER_FIRST) as usize;
            w.tech()
                .civ
                .powers
                .get(index)
                .and_then(|power| crate::app::unit_sets::set_handle_in(w, power.mUnitSet as u32 as usize))
        }
    }
    struct CamouflageMember {
        unit: UnitHandle,
        set: Option<UnitSetHandle>,
        on: bool,
    }
    impl PlayerQuery for CamouflageMember {
        type Output = Option<u64>;
        fn read(self, w: &crate::World, _: Option<crate::ids::PlayerHandle>) -> Self::Output {
            let unit = crate::world::UnitView::from_world_handle(w, self.unit)?;
            let complex = unit.complex_unit_handle_in(w);
            if complex == 0 {
                return None;
            }
            let kind = unit.class_in(w).map_or(0, |c| c.unit_type() as u32);
            if !crate::app::unit_sets::contains_handle_in(w, self.set, kind) {
                return None;
            }
            if self.on && crate::world::UnitView::from_world_handle(w, complex)?.command_type() as i64 != ACTION_IDLE {
                return None;
            }
            Some(complex)
        }
    }
    struct Camouflage {
        player: PlayerHandle,
        on: bool,
    }

    impl PlayerMutation for Camouflage {
        type Output = ();
        fn apply_in(self, world: &mut crate::World) {
            let set = CamouflageUnits.read(world, Some(self.player));
            if set.is_none() {
                return;
            }
            let timer = self.on.then(|| world.data.entry(WORLD_CAMOUFLAGE_TIMING).mLongValue as u32);
            // Only flags and timers change. Neither the owner list nor the
            // part links can be changed by a callback during this walk.
            let mut previous = None;
            while let Some(unit) = player_units::next_unit_in(world, self.player, previous) {
                previous = Some(unit);
                let member = CamouflageMember { unit, set, on: self.on };
                if let Some(target) = member.read(world, Some(self.player)) {
                    player_rest::camouflage_timer(world.units_mut(), target, timer);
                }
            }
        }
    }

    macro_rules! impl_player_body_host {
        ($($ty:tt)+) => {
            impl PlayerBodyHost for $($ty)+ {
                fn delete_town(&mut self, town: u64, sim_world: &mut crate::World) {
                    if let Some(town) = crate::ids::TownHandle::from_u64(town) {
                        crate::cp::town_game::delete_town_in(self.world_owner(), town, sim_world);
                    }
                }
                fn delete_herd(&mut self, herd: u64, sim_world: &mut crate::World) {
                    if let Some(herd) = crate::ids::HerdHandle::from_u64(herd) {
                        crate::cp::herd_game::delete_herd_in(self.world_owner(), herd, sim_world);
                    }
                }
                fn swap_player_lists(&mut self, swap: PlayerListSwap, sim_world: &mut crate::World) {
                    self.drain_lists([player_lists::ListEdit::Swap(swap)], sim_world);
                }
                fn unregister_doppelgangers(&mut self, player: PlayerHandle, sim_world: &mut crate::World) {
                    use crate::units::dm_body;
                    let sweep = dm_body::ImageSweep::prepare(sim_world, player.raw_u64());
                    sweep.apply(&mut dm_body::game::Game::for_owner(self.world_owner()), sim_world);
                }
                fn clear_events(&mut self, player: PlayerHandle, owned: bool, sim_world: &mut crate::World) {
                    self.deliver_events(player_events::EventBatch::clear(player,owned), None, sim_world);
                }
                fn herd_repair(&mut self, herd: u64, version: (u32, u32), sim_world: &mut crate::World) {
                    if let Some(herd) = crate::ids::HerdHandle::from_u64(herd) {
                        crate::cp::herd_game::repair_pointers_in(self.world_owner(), herd, version, sim_world);
                    }
                }
                fn register_herds(&mut self, player: PlayerHandle, sim_world: &mut crate::World) {
                    use crate::units::player_areas::{Areas,AreaKind};
                    native::OwnedPlayerAreas{owner:self.world_owner(),player}.register_areas(AreaKind::Herd, sim_world);
                }
                fn repair_events_and_selection(&mut self, player: PlayerHandle, _version: (u32, u32), sim_world: &mut crate::World) -> i32 {
                    self.deliver_events(player_events::EventBatch::repair(player), Some(player), sim_world);
                    0
                }
                fn keep_mobile(&mut self, group: crate::ids::GroupId, sim_world: &mut crate::World) {
                    crate::units::ag_host::GroupAction::KeepMobile.apply(self.world_owner(),group, sim_world);
                }
                fn plan_patrol(&mut self, group: crate::ids::GroupId, sim_world: &mut crate::World) {
                    // Restoring a patrol enqueues patrol goals, never local order markers.
                    crate::units::ag::plan(&mut crate::units::ag_host::AgGame{owner:self.world_owner(),markers:false}, group, sim_world);
                }
                fn apply_camouflage(&mut self,player: PlayerHandle, on: bool, sim_world: &mut crate::World) {
                    { let world = sim_world;
                        let power=crate::tech_consts::EECivPowerID::kCivPowerCamouflage as i32;
                        if crate::units::player_civ::has_power_in(world,player,power) {
                            Camouflage {player,on}.apply_in(world);
                        }
                    }
                }
                fn replace_air_traffic(&mut self, player: PlayerHandle, swaps: &[(u64, u64)], sim_world: &mut crate::World) {
                    crate::units::atc::replace_player_units(self.world_owner(), player, swaps, sim_world);
                }
                fn list_op(&mut self, player: PlayerHandle, list: PlayerList, op: ListOp, sim_world: &mut crate::World) -> u64 {
                    self.drain_lists([player_lists::ListEdit::Entry(player.into(), list, op)], sim_world)
                }
                fn clear_routes(&mut self, player: PlayerHandle, sim_world: &mut crate::World) {
                    self.drain_lists([
                        player_lists::ListEdit::OffMap(player, player_lists::OffMapOp::Clear),
                        player_lists::ListEdit::Entry(player.into(), PlayerList::Patrols, ListOp::Clear(true)),
                    ], sim_world);
                }
            }
        };
    }

    impl OwnedGroups<'_> {
        fn deliver_events(
            &self,
            mut batch: player_events::EventBatch,
            repair: Option<PlayerHandle>,
            sim_world: &mut crate::World,
        ) {
            enum Pause {
                Event(player_events::EventBoundary),
                Release(crate::units::cu_records::FinalRelease),
            }
            let mut selection = None;
            while let Some(pause) = self.world_owner().update_in(sim_world, |world| {
                if selection.is_none() {
                    if let Some(event) = batch.advance(world) {
                        return Some(Pause::Event(event));
                    }
                    // Requeue only once after event callbacks. A last holder can
                    // change the active group before we install its selection.
                    selection = player::PlayerEdit { world, player: repair? }.repair_selection();
                }
                selection.as_mut()?.advance(world).map(Pause::Release)
            }) {
                match pause {
                    Pause::Event(boundary) => boundary.deliver(self.world_owner(), sim_world),
                    Pause::Release(last) => last.finish(self.world_owner(), sim_world),
                }
            }
        }

        fn drain_lists<const N: usize>(&self, edits: [player_lists::ListEdit; N], sim_world: &mut crate::World) -> u64 {
            let mut drain = player_lists::ListDrain::new(edits);
            while let Some(release) = self.world_owner().update_in(sim_world, |world| drain.advance(world)) {
                release.finish(self.world_owner(), sim_world);
                if drain.done() {
                    break;
                }
            }
            drain.result
        }
    }

    impl_player_body_host!(OwnedGroups<'_>);

    /// `UnitsSwapped(swaps)`.
    pub(crate) fn ee_units_player_units_swapped(
        owner: &dyn crate::world::game_hooks::GameWorld,
        player: PlayerHandle,
        swaps: &[(UnitHandle, UnitHandle)],
        sim_world: &mut crate::World,
    ) {
        let swaps: Vec<_> = swaps.iter().map(|&(old, new)| (old.raw_u64(), new.raw_u64())).collect();
        units_swapped(&mut GameGroups::for_owner(owner), player, &swaps, sim_world)
    }
}

#[cfg(test)]
mod selection_transaction_tests {
    use super::*;
    use crate::units::player_objects::RtsUnitHandle;
    #[test]
    fn reset_binds_the_staged_owner_and_preserves_the_controller() {
        let mut world = crate::World::new();
        let tree = world.tech_mut().new_tree();
        let mut player = Box::new(crate::world::Player::new());
        player.objects.mTechnologies = Some(tree);
        player.rts.mPlayerID = 5;
        player.fields.mPopulationLimitBonus = 22;
        let handle = RegisterPlayer(player).install(&mut world);
        FinishReset { handle, target: ResetTarget::Controller(NewKind::Human), bind_tree: true }.finish(&mut world);
        assert_eq!(world.tech().tree_fields(tree).mPlayerIndex, 5);
        assert_eq!(world.player_by_handle(handle).unwrap().fields.mPopulationLimitBonus, 22);
        world.tech_mut().tree_fields_mut(tree).mPlayerIndex = 9;
        FinishReset { handle, target: ResetTarget::Economy, bind_tree: true }.finish(&mut world);
        let player = world.player_by_handle(handle).unwrap();
        assert_eq!(player.objects.mHumanPlayer.raw(), handle.raw());
        assert_eq!(player.fields.mPopulationLimitBonus, 0);
        assert_eq!(player.fields.mTributeFee, crate::units::player::EE_UNITS_PLAYER_TRIBUTE_FEE);
        assert_eq!(world.tech().tree_fields(tree).mPlayerIndex, 5);
    }

    #[test]
    fn installation_rebinds_the_tree_with_the_player_id_even_when_the_slot_is_unchanged() {
        let mut world = crate::World::new();
        let slot = crate::ids::PlayerId::new(1).unwrap();
        let tree = world.tech_mut().new_tree();
        let mut player = Box::new(crate::world::Player::new());
        player.objects.mTechnologies = Some(tree);
        player.rts.mPlayerID = 7;
        let handle = RegisterPlayer(player).install(&mut world);
        let install = |slot, binding| InstallPlayer { slot, handle: Some(handle), binding };
        world.tech_mut().tree_fields_mut(tree).mPlayerIndex = 4;
        install(Some(slot), TreeBinding::Keep).install(&mut world);
        assert_eq!(world.tech().tree_fields(tree).mPlayerIndex, 4);
        let (old, bound) = install(None, TreeBinding::Bind).install(&mut world);
        assert!(old.is_none());
        assert_eq!(bound, Some(tree));
        let record = world.tech().tree_fields(tree);
        assert_eq!(record.mPlayer.raw(), handle.raw());
        assert_eq!(record.mPlayerIndex, 7);
        assert_eq!(world.player_key(slot), Some(handle));
        let clear = InstallPlayer { slot: Some(slot), handle: None, binding: TreeBinding::Keep };
        let (removed, _) = clear.install(&mut world);
        assert_eq!(removed.unwrap().handle(), handle);
        assert_eq!(world.player_handle(slot), 0);
    }

    #[test]
    fn staging_a_new_player_preserves_the_previous_owner_and_saved_caps() {
        let mut world = crate::World::new();
        let slot = crate::ids::PlayerId::new(1).unwrap();
        let mut old = Box::new(crate::world::Player::new());
        old.civilization.mMaxPoints = 101;
        world.set_player(slot, old);
        let mut player = Box::new(crate::world::Player::new());
        player.saved.mResourceCaps = [10, 20, 0, 0, 0, 0, 0];
        let handle = RegisterPlayer(player).install(&mut world);
        let stage = |world: &mut crate::World, initial| {
            StagePlayer { index: slot.index(), handle, initial }.stage(world);
        };
        stage(&mut world, Some(StartingResources { citizens: 8, civ_points: Some(55), caps: [-1, 2, 3, 4, 5] }));
        assert_eq!(world.player(slot).unwrap().civilization.mMaxPoints, 101);
        world.take_player(slot).unwrap();
        stage(&mut world, None);
        assert_eq!(world.player_key(slot), Some(handle));
        let staged = world.player_by_handle(handle).unwrap();
        assert_eq!(staged.civilization.mMaxPoints, 55);
        assert_eq!(staged.civilization.mAvailablePoints, 55);
        assert_eq!(staged.fields.mMaxStartingCitizens, 8);
        assert_eq!(staged.saved.mResourceCaps, [10, 20, -1, 2, 3, 4, 5]);
    }

    #[test]
    fn replacing_an_installed_player_returns_the_old_allocation_and_keeps_staged_resources() {
        let mut world = crate::World::new();
        let slot = crate::ids::PlayerId::new(2).unwrap();
        let mut old = Box::new(crate::world::Player::new());
        let old_handle = world.name_player(&mut old);
        world.set_player(slot, old);
        let handle = RegisterPlayer(Box::new(crate::world::Player::new())).install(&mut world);
        StagePlayer {
            index: slot.index(),
            handle,
            initial: Some(StartingResources { citizens: 4, civ_points: None, caps: [1, 2, 3, 4, 5] }),
        }
        .stage(&mut world);
        assert_eq!(world.player_key(slot), Some(old_handle));
        let (old, tree) =
            InstallPlayer { slot: Some(slot), handle: Some(handle), binding: TreeBinding::Keep }.install(&mut world);
        assert_eq!(old.unwrap().handle(), old_handle);
        assert!(tree.is_none());
        assert_eq!(world.player_key(slot), Some(handle));
        assert_eq!(world.player(slot).unwrap().saved.mResourceCaps[2..], [1, 2, 3, 4, 5]);
    }

    #[test]
    fn owners_are_fully_registered_until_their_final_detach() {
        let mut world = crate::World::new();
        let slot = crate::ids::PlayerId::new(1).unwrap();
        let mut old = Box::new(crate::world::Player::new());
        old.rts.mPlayerID = 1;
        let installed = world.name_player(&mut old);
        world.set_player(slot, old);
        let mut player = Box::new(crate::world::Player::new());
        player.rts.mPlayerID = 1;
        let p = RegisterPlayer(player).install(&mut world);
        let pl = world.player_by_handle_mut(p).unwrap();
        prepare_controller(pl, NewKind::Human);
        assert_eq!(pl.objects.mHumanPlayer.raw(), p.raw());
        prepare_controller(pl, NewKind::Computer);
        assert_eq!(pl.objects.mHumanPlayer.raw(), 0);
        pl.group_lists.as_mut().unwrap().running.push(crate::ids::GroupId::from_parts(9, 1));
        pl.lists.as_deref_mut().unwrap()[PlayerList::Pending].push(7);
        let retired = RetirePlayer(p).detach(&mut world).unwrap();
        assert_eq!(retired.handle(), p);
        assert!(world.player_by_handle(p).is_none());
        assert_eq!(world.player_key(slot), Some(installed));
        assert!(retired.group_lists.is_none());
        assert!(retired.lists.is_none());
        use crate::world::outputs::{
            Output::PlayerAlert,
            PlayerAlert::{Close, Open},
        };
        assert!(
            matches!(world.take_outputs().unwrap().as_slice(), [PlayerAlert(Open(a)), PlayerAlert(Close(b))] if a == b)
        );
    }

    #[test]
    fn a_network_selection_holds_the_original_view_and_keeps_the_updated_network_group() {
        let mut world = crate::World::new();
        let (id, unit) = world.units_mut().insert(Box::new(crate::world::unit::Unit::new(false)), false);
        let mut player = Box::new(crate::world::Player::new());
        player.objects.mActiveGroup = Some(crate::ids::GroupId::from_parts(7, 1));
        player.objects.mSelectedGroup = Some(crate::ids::GroupId::from_parts(11, 1));
        player.objects.mViewedUnit = RtsUnitHandle::from_raw(unit as usize);
        let p = world.register_unplaced_player(player);
        let before = world.units().holders(id).unwrap();
        let (saved, group) = begin_selection(&mut world, p);
        assert_eq!((saved, group), (UnitHandle::from_u64(unit), Some(crate::ids::GroupId::from_parts(7, 1))));
        assert_eq!(world.units().holders(id), Some(before + 1));
        assert!(world.executing_local_selection);
        let live = &mut world.player_by_handle_mut(p).unwrap().objects;
        assert_eq!(live.mActiveGroup.unwrap().index(), 11);
        live.mActiveGroup = Some(crate::ids::GroupId::from_parts(12, 1));
        live.mViewedUnit = RtsUnitHandle::from_raw(0);
        assert_eq!(end_selection(&mut world, p, group), (None, None));
        assert!(!world.executing_local_selection);
        let live = &world.player_by_handle(p).unwrap().objects;
        assert_eq!(live.mSelectedGroup.unwrap().index(), 12);
        assert_eq!(live.mActiveGroup.unwrap().index(), 7);
        assert_eq!(world.units().holders(id), Some(before + 1));
    }

    #[test]
    fn two_worlds_sharing_player_town_and_herd_handles_stay_isolated() {
        use crate::astar::objects::{with_town_fields_mut_in, AreaEdit};
        use crate::cp::{herd::EeHerdFields, town::EeTownFields};
        use crate::units::town_save::TownHost;
        use crate::units::town_split::{TownSplit, TownSplitHost};
        use crate::world::game_hooks::GameWorld;

        struct Owner(std::sync::Mutex<crate::World>);
        impl GameWorld for Owner {
            fn read(&self, _: &'static std::panic::Location<'static>, f: &mut dyn FnMut(&crate::World)) {
                match self.0.try_lock() {
                    Ok(guard) => f(&guard),
                    Err(std::sync::TryLockError::Poisoned(e)) => f(&e.into_inner()),
                    Err(std::sync::TryLockError::WouldBlock) => panic!("no nested player_body borrow"),
                }
            }
            fn write(&self, _: &'static std::panic::Location<'static>, f: &mut dyn FnMut(&mut crate::World)) {
                match self.0.try_lock() {
                    Ok(mut guard) => f(&mut guard),
                    Err(std::sync::TryLockError::Poisoned(e)) => f(&mut e.into_inner()),
                    Err(std::sync::TryLockError::WouldBlock) => panic!("no nested player_body borrow"),
                }
            }
        }

        const TOWN_A: crate::ids::TownHandle = crate::ids::TownHandle::issued(0x7200);
        const TOWN_B: crate::ids::TownHandle = crate::ids::TownHandle::issued(0x7201);
        const HERD: crate::ids::HerdHandle = crate::ids::HerdHandle::issued(0x8200);

        struct OwnerSplit<'a> {
            owner: &'a dyn GameWorld,
            player: PlayerHandle,
        }
        impl TownSplitHost for OwnerSplit<'_> {
            fn player(&self, _: u32) -> Option<PlayerHandle> {
                Some(self.player)
            }
            fn counter(&self) -> i32 {
                self.owner.inspect(|w| w.area_ids.town)
            }
            fn players(&self) -> u32 {
                1
            }
            fn area(&self, _: u64) -> Vec<u8> {
                Vec::new()
            }
            fn debug(&mut self, _: &str) {}
            fn snapshot(&self, _: PlayerHandle, _: usize) -> crate::units::town_save::SavedTown {
                unreachable!()
            }
            fn edit_fields(&mut self, town: u64, edit: impl FnOnce(&mut EeTownFields)) {
                self.owner.update(|w| {
                    with_town_fields_mut_in(w, town, edit).expect("live town");
                });
            }
            fn create(&mut self, player: PlayerHandle, id: i32) -> u64 {
                crate::ids::TownHandle::opt_u64(self.owner.update(|sim_world| {
                    AreaEdit::<EeTownFields>::Create(Some(player)).run_in(
                        self.owner,
                        |h, t, _, _sim_world| {
                            t.mTownID = id;
                            h
                        },
                        sim_world,
                    )
                }))
            }
            fn restore_area(&mut self, _: u64, bytes: &[u8]) -> bool {
                !bytes.is_empty()
            }
            fn delete(&mut self, town: u64) {
                self.owner.update(|sim_world| {
                    AreaEdit::<EeTownFields>::Delete(crate::ids::TownHandle::from_u64(town)).run_in(
                        self.owner,
                        |_, _, _, _sim_world| (),
                        sim_world,
                    );
                });
            }
            fn register_area(&mut self, _: u64) {}
            fn file(&mut self) -> impl crate::units::save_prim::FilePrims + crate::units::save_prim::SaveIo {
                struct Unused;
                impl crate::units::save_prim::SaveIo for Unused {
                    fn transfer(&mut self, _: crate::units::save_prim::Primitive<'_>) -> i32 {
                        0
                    }
                }
                impl crate::units::save_prim::FilePrims for Unused {
                    fn read_bytes(&mut self, _: &mut [u8], _: &mut u32) -> i32 {
                        0
                    }
                    fn write_bytes(&mut self, _: &[u8], _: &mut u32) -> i32 {
                        0
                    }
                }
                Unused
            }
            fn read_towns<R>(&self, player: PlayerHandle, read: impl FnOnce(&[u64]) -> R) -> R {
                self.owner
                    .inspect(|w| read(&w.player_by_handle(player).unwrap().lists.as_ref().unwrap()[PlayerList::Towns]))
            }
            fn edit_towns(&mut self, player: PlayerHandle, edit: impl FnOnce(&mut Vec<u64>)) {
                self.owner.update(|w| {
                    edit(&mut w.player_by_handle_mut(player).unwrap().lists.as_mut().unwrap()[PlayerList::Towns]);
                });
            }
        }

        let setup = |town_val: u32, herd_young: i32, allowed: bool| {
            let cell = Owner(std::sync::Mutex::new(crate::World::new()));
            let owner: &dyn GameWorld = &cell;
            let slot = crate::ids::PlayerId::new(1).unwrap();
            let (player, tree, node) = owner.update(|w| {
                let source = w.tech_mut().global_tree();
                w.tech_mut().grow_epochs(source, 1);
                let tree = w.tech_mut().create_player_tree();
                w.tech_mut().grow_epochs(tree, 1);
                let epoch = w.tech().tree_fields(tree).epochs()[0];
                let node = w.tech_mut().new_node(false);
                let data = w.tech_mut().new_data();
                w.tech_mut().data_mut(data).unwrap().fields.mID = 77;
                w.tech_mut().fields_mut(node).mData = Some(data);
                w.tech_mut().fields_mut(node).mIsAllowed = allowed;
                w.tech_mut().index_database_node(epoch, 0, node);

                let mut pl = Box::new(crate::world::Player::new());
                pl.rts.mPlayerID = 1;
                pl.objects.mTechnologies = Some(tree);
                pl.lists = Some(Box::default());
                pl.lists.as_mut().unwrap()[PlayerList::Towns] = vec![TOWN_A.raw_u64(), TOWN_B.raw_u64()];
                pl.lists.as_mut().unwrap()[PlayerList::Herds] = vec![HERD.raw_u64()];
                let handle = w.name_player(&mut pl);
                w.set_player(slot, pl);

                w.towns_mut().insert_town_for_test(TOWN_A, handle.raw_u64());
                w.towns_mut().insert_town_for_test(TOWN_B, handle.raw_u64());
                w.towns_mut().get_mut(TOWN_A).unwrap().town.mValue = town_val;
                w.towns_mut().get_mut(TOWN_B).unwrap().town.mValue = town_val + 1;
                w.areas_mut().insert_herd_for_test(HERD, 9);
                w.areas_mut().herd_fields_mut(HERD).unwrap().mNumYoung = herd_young;
                (handle, tree, node)
            });
            (cell, player, tree, node)
        };

        let (first, p1, tree1, node1) = setup(10, 2, false);
        let (second, p2, tree2, node2) = setup(80, 7, true);
        assert_eq!((tree1, node1), (tree2, node2));
        let owner1: &dyn GameWorld = &first;
        let owner2: &dyn GameWorld = &second;
        let groups1 = crate::units::group_host::GameGroups::for_owner(owner1);
        let groups2 = crate::units::group_host::GameGroups::for_owner(owner2);

        // Re-entrant AreaEdit + tech allow/obsolete + TownSplit staging/reorder in `first` never leak into `second`.
        owner1.update(|sim_world| {
            AreaEdit::<EeHerdFields>::TimedUpdate(Some(HERD)).run_in(
                crate::units::group_host::GroupWorld::world_owner(&groups1),
                |_, outer, _, sim_world| {
                    outer.mBirthTimer = 1234;
                    // Re-entry during AreaEdit callback succeeds cleanly because the arena borrow was released.
                    AreaEdit::<EeTownFields>::Update(Some(TOWN_A)).run_in(
                        crate::units::group_host::GroupWorld::world_owner(&groups1),
                        |_, town, _, _sim_world| town.mValue = 55,
                        sim_world,
                    );
                    {
                        let w = sim_world;
                        let resolved = w.tech().tree_get(tree1, 77).unwrap();
                        assert!(!w.tech().is_obsolete(resolved));
                        w.tech_mut().fields_mut(resolved).mIsAllowed = true;
                    }
                },
                sim_world,
            )
        });
        assert_eq!(
            crate::units::group_host::GroupWorld::world_owner(&groups2).inspect(|w| w
                .towns()
                .get(TOWN_A)
                .unwrap()
                .town
                .mValue),
            80
        );

        let mut split = TownSplit::new(OwnerSplit { owner: owner1, player: p1 });
        split.reorder(0, &[1, 0]);
        let saved = crate::units::town_save::SavedTown {
            id: 99,
            hull: Vec::new(),
            counters: [300, 1, 0, 0, 0, 0, 4, 256],
            near_water: true,
            near_map_edge: false,
            continent: 3,
            area: vec![1],
        };
        assert!(split.stage(0, &saved));
        split.commit(0);

        // Illegal nested borrow inside an active `inspect` still traps and releases cleanly.
        let nested = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            owner1.inspect(|_| owner1.update(crate::World::note_tick));
        }));
        assert!(nested.is_err());

        assert_eq!(
            owner1.inspect(|w| (
                w.towns().get(TOWN_A).unwrap().town.mValue,
                w.areas().herd_fields(HERD).unwrap().mBirthTimer,
                w.areas().herd_fields(HERD).unwrap().mNumYoung,
                w.tech().fields(node1).mIsAllowed,
                w.player_by_handle(p1).unwrap().lists.as_ref().unwrap()[PlayerList::Towns].len(),
            )),
            (55, 1234, 2, true, 3)
        );
        assert_eq!(
            owner2.inspect(|w| (
                w.towns().get(TOWN_A).unwrap().town.mValue,
                w.areas().herd_fields(HERD).unwrap().mBirthTimer,
                w.areas().herd_fields(HERD).unwrap().mNumYoung,
                w.tech().fields(node2).mIsAllowed,
                w.player_by_handle(p2).unwrap().lists.as_ref().unwrap()[PlayerList::Towns].clone(),
            )),
            (80, 0, 7, true, vec![TOWN_A.raw_u64(), TOWN_B.raw_u64()])
        );
    }
}

#[test]
fn restored_patrol_retains_its_point_before_replacing_a_goal_installed_by_filtering() {
    use crate::units::group_host::GameGroups;
    let mut world = crate::World::new();
    world.goals_mut().enable_fixture_orders();
    let player = world.register_unplaced_player(Box::new(crate::world::Player::new()));
    let group = go::new_active_group(&mut world, Some(player));
    let route = world.patrol_groups_mut().alloc(Default::default());
    let (id, point) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    let point = UnitHandle::from_u64(point).unwrap();
    let held = world.units().holders(id).unwrap();
    let old = world.goals_mut().alloc(1, true, 0);
    world.groups_mut().get_mut(group).unwrap().goal = Some(old);
    let target = PatrolTarget { unit: UnitHandle::fixture(999), point, patrol: route };
    let mut restore = PatrolRestore { remaining: Some(0), phase: PatrolPhase::Goal { group, target } };
    assert!(matches!(restore.advance::<GameGroups>(&mut world,player),Some(PatrolAction::Delete(goal)) if goal==old));
    assert_eq!(go::goal_of(&world, group), Some(old));
    assert_eq!(world.units().holders(id), Some(held + 1));
    assert!(
        matches!(restore.advance::<GameGroups>(&mut world,player),Some(PatrolAction::Plan(planned)) if planned==group)
    );
    let goal = go::goal_of(&world, group);
    assert_ne!(goal, Some(old));
    assert_eq!(super::patrol::group_in(&world, goal), Some(route));
    let fields = go::active_group_fields(&world, group);
    assert_eq!(fields.mAction, ACTION_MOVE_TO_NEXT_PATROL_POINT);
    assert!(!fields.mIsQueued);
    assert!(restore.advance::<GameGroups>(&mut world, player).is_none());
}

#[test]
fn repatrol_uses_the_points_patrol_and_rejects_a_recycled_route() {
    use crate::units::patrol_group::EeUnitsPatrolGroup;
    use crate::world::Unit;
    let mut world = crate::World::new();
    let mut owner = Box::new(crate::world::Player::new());
    let owner_handle = world.name_player(&mut owner);
    let town = world.towns_mut().alloc_town(owner_handle).1;
    let (id, member) = world.units_mut().insert(Box::new(Unit::new(true)), false);
    let (point_id, point) = world.units_mut().insert(Box::new(Unit::new(true)), false);
    let (member_key, point) = (UnitHandle::from_u64(member).unwrap(), UnitHandle::from_u64(point).unwrap());
    let route = world.patrol_groups_mut().alloc(EeUnitsPatrolGroup::for_test(vec![point]));
    let point_route = world.patrol_groups_mut().alloc(Default::default());
    world.units_mut().get_mut(point_id).unwrap().complex.mPatrolGroup = Some(point_route);
    world.towns_mut().get_mut(town).unwrap().town.mPatrolGroup = Some(route);
    owner.lists = Some(Box::default());
    owner.lists.as_mut().unwrap()[PlayerList::Repatrol].push(member);
    let pid = crate::ids::PlayerId::new(1).unwrap();
    owner.lists.as_mut().unwrap()[PlayerList::Towns].push(town.raw_u64());
    world.set_player(pid, owner);
    let player = world.player_handle(pid);
    world.units_mut().get_mut(id).unwrap().rts.mPlayer = Some(pid);
    assert_eq!(nearest_patrol(&world, member_key), Some((route, Some(point))));
    assert_eq!(
        repatrol_target(&world, PlayerHandle::from_u64(player).unwrap(), 0),
        Some(PatrolTarget { unit: member_key, point, patrol: point_route })
    );
    world.units_mut().get_mut(id).unwrap().complex.mIsDisabled = true;
    assert_eq!(repatrol_target(&world, PlayerHandle::from_u64(player).unwrap(), 0), None);
    world.units_mut().get_mut(id).unwrap().complex.mIsDisabled = false;
    world.patrol_groups_mut().remove(route).unwrap();
    let replacement = world.patrol_groups_mut().alloc(EeUnitsPatrolGroup::for_test(vec![point]));
    assert_ne!(route, replacement);
    assert_eq!(nearest_patrol(&world, member_key), None);
    assert_eq!(repatrol_target(&world, PlayerHandle::from_u64(player).unwrap(), 0), None);
}

#[test]
fn installed_map_restricts_dock_production_without_a_local_hud_or_full_tree() {
    for (waterless, space) in [(true, false), (false, true), (true, true), (false, false)] {
        let mut world = crate::World::new();
        let mut map = Box::new(crate::world::Map::new(1.));
        map.fields.mMapCharacteristics = if waterless { 2 } else { 0 };
        map.terrain.create_flat_mesh(4, 4);
        if space {
            map.terrain.set_is_space(1, 2, true);
        }
        world.install_map(map);
        let store = world.tech_mut();
        let global = store.global_tree();
        store.grow_epochs(global, 1);
        let tree = store.create_player_tree();
        store.grow_epochs(tree, 1);
        let epoch = store.tree_fields(tree).epochs()[0];
        let nodes = [WATER_TECHS[3], SPACE_TECHS[2], TECH_CAPITOL].map(|id| {
            let node = store.new_node(false);
            let data = store.new_data();
            store.data_mut(data).unwrap().fields.mID = id as i32;
            let fields = store.fields_mut(node);
            fields.mData = Some(data);
            fields.mIsAllowed = true;
            store.index_database_node(epoch, 0, node);
            node
        });
        let mut player = Box::new(crate::world::Player::new());
        player.objects.mTechnologies = Some(tree);
        player.rts.mPlayerID = 4;
        let handle = world.name_player(&mut player);
        world.set_player(crate::ids::PlayerId::new(4).unwrap(), player);
        assert!(MapRestrictions::new(handle).advance(&mut world).is_continue());
        assert!(nodes.iter().all(|&id| world.tech().fields(id).mIsAllowed));
        world.set_standalone_rate(2, 1.);
        assert!(MapRestrictions::new(handle).advance(&mut world).is_continue());
        assert_eq!(nodes.map(|id| world.tech().fields(id).mIsAllowed), [!waterless, space, true]);
    }
}

#[test]
fn partial_town_catalog_is_rejected_before_changing_permission() {
    let mut world = crate::World::new();
    let store = world.tech_mut();
    let global = store.global_tree();
    store.grow_epochs(global, 1);
    let tree = store.create_player_tree();
    store.grow_epochs(tree, 1);
    let epoch = store.tree_fields(tree).epochs()[0];
    let capitol = store.new_node(false);
    let data = store.new_data();
    store.data_mut(data).unwrap().fields.mID = TECH_CAPITOL as i32;
    store.fields_mut(capitol).mData = Some(data);
    store.fields_mut(capitol).mIsAllowed = false;
    store.index_database_node(epoch, 0, capitol);
    let mut player = Box::new(crate::world::Player::new());
    player.objects.mTechnologies = Some(tree);
    player.saved.mNumCapitols = 0;
    let player = world.register_unplaced_player(player);
    assert_eq!(repair_town_techs(&mut world, player), None);
    assert!(!world.tech().fields(capitol).mIsAllowed);
}

#[test]
fn town_tech_repair_restores_both_settlement_branches_from_the_capitol_count() {
    let mut world = crate::World::new();
    let store = world.tech_mut();
    let global = store.global_tree();
    store.grow_epochs(global, 1);
    let tree = store.create_player_tree();
    store.grow_epochs(tree, 1);
    let epoch = store.tree_fields(tree).epochs()[0];
    let [capitol, settlement, town_center] = [TECH_CAPITOL, TECH_SETTLEMENT, TECH_TOWN_CENTER].map(|id| {
        let node = store.new_node(id == TECH_SETTLEMENT);
        let data = store.new_data();
        store.data_mut(data).unwrap().fields.mID = id as i32;
        store.fields_mut(node).mData = Some(data);
        store.index_database_node(epoch, 0, node);
        node
    });
    let mut player = Box::new(crate::world::Player::new());
    player.objects.mTechnologies = Some(tree);
    let player = world.register_unplaced_player(player);
    for (count, obsolete, expected) in [
        (0, false, [true, false, false]),
        (1, false, [false, true, false]),
        (1, true, [false, false, true]),
        (0, true, [true, true, false]),
    ] {
        world.player_by_handle_mut(player).unwrap().saved.mNumCapitols = count;
        world.tech_mut().fields_mut(settlement).mIsObsolete = obsolete;
        world.tech_mut().fields_mut(settlement).mIsAllowed = count == 0;
        restore_town_techs(&mut world, player);
        assert_eq!([capitol, settlement, town_center].map(|id| world.tech().fields(id).mIsAllowed), expected);
    }
}

#[test]
fn damage_counts_every_source_but_uses_the_attackers_id_for_combat() {
    use crate::ids::PlayerId;
    use crate::world::{game_hooks::GameSession, view_tests::FakeWorld, WorldView};
    let header = FakeWorld::default();
    let mut world = crate::World::new();
    GameSession::publish(&mut world, WorldView::fixture(&header).fixture_records());
    let mut victim = Box::new(crate::world::Player::new());
    victim.rts.mPlayerID = 1;
    victim.saved.mEnemies.fill(0);
    victim.saved.mEnemies[1] = 1;
    victim.saved.mEnemies[3] = 1;
    victim.saved.mCombatState = 0;
    let player = world.name_player(&mut victim);
    world.set_player(PlayerId::new(1).unwrap(), victim);
    let mut attacker = Box::new(crate::world::Player::new());
    attacker.rts.mPlayerID = 3;
    world.set_player(PlayerId::new(2).unwrap(), attacker);
    record_damage(&mut world, player, 0, 11);
    record_damage(&mut world, player, 1, 12);
    assert_eq!(world.player_by_handle(player).unwrap().saved.mCombatState, 0);
    record_damage(&mut world, player, 2, 13);
    let victim = world.player_by_handle(player).unwrap();
    assert_eq!(victim.saved.mCombatState, 2);
    assert_eq!(&victim.fields.mDamageFrom[..3], &[11, 12, 13]);
}

#[test]
fn legacy_off_map_repair_retains_only_the_units_with_an_off_map_x() {
    use crate::units::player_objects::UnitPtrHandle;
    use crate::world::{game_hooks::GameSession, view_tests::FakeWorld, Unit, WorldView};
    let header = FakeWorld::default();
    let mut world = crate::World::new();
    GameSession::publish(&mut world, WorldView::fixture(&header).fixture_records());
    let mut player = Box::new(crate::world::Player::new());
    player.lists = Some(Box::default());
    let [(first, head), (second, _)] = [(7, OFF_MAP), (OFF_MAP, 9)].map(|(x, y)| {
        let mut u = Box::new(Unit::new(false));
        u.rts.mTileX = x;
        u.rts.mTileY = y;
        world.units_mut().insert(u, false)
    });
    world.units_mut().get_mut(first).unwrap().rts.mNext = Some(second);
    player.objects.mFirstUnit = UnitPtrHandle::from_raw(head as usize);
    let player = world.register_unplaced_player(player);
    let before = [first, second].map(|id| world.units().holders(id).unwrap());
    restore_old_off_map(&mut world, player);
    let entries = &world.player_by_handle(player).unwrap().lists.as_ref().unwrap().off_map;
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].mLocation, [OFF_MAP, 9]);
    assert_eq!(world.units().holders(first), Some(before[0]));
    assert_eq!(world.units().holders(second), Some(before[1] + 1));
}

#[cfg(test)]
mod borrowed_player_tests {
    use super::*;
    use crate::ids::ClassId;
    use crate::units::group_host::OwnedGroups;
    use crate::units::player_objects::{RtsUnitHandle, UnitPtrHandle};
    use crate::world::{game_hooks::WorldStore, Player, Unit, UnitClass, UnitClassUpgrade};

    #[test]
    fn client_selection_keeps_the_active_group_and_does_not_restore_the_old_view() {
        let mut world = crate::World::new();
        let (id, local) = world.units_mut().insert(Box::new(Unit::new(false)), false);
        let mut pl = Box::new(Player::new());
        pl.objects.mActiveGroup = Some(crate::ids::GroupId::from_parts(7, 1));
        pl.objects.mSelectedGroup = Some(crate::ids::GroupId::from_parts(11, 1));
        pl.objects.mViewedUnit = RtsUnitHandle::from_raw(local as usize);
        let player = world.register_unplaced_player(pl);
        let store = WorldStore::new(world);
        let mut groups = OwnedGroups::for_owner(&store);
        store.update(|sim_world| {
            LocalSelection::Client.execute(
                &mut groups,
                |_sim_world| {
                    let world = &mut *_sim_world;
                    assert!(world.executing_local_selection);
                    assert_eq!(world.units().holders(id), Some(1));
                    let pl = world.player_by_handle_mut(player).unwrap();
                    assert_eq!(pl.objects.mActiveGroup.unwrap().index(), 7);
                    pl.objects.mActiveGroup = Some(crate::ids::GroupId::from_parts(9, 1));
                    pl.objects.mViewedUnit = RtsUnitHandle::NONE;
                },
                sim_world,
            )
        });
        store.inspect(|world| {
            assert!(!world.executing_local_selection);
            let objects = &world.player_by_handle(player).unwrap().objects;
            assert_eq!((objects.mActiveGroup.unwrap().index(), objects.mSelectedGroup.unwrap().index()), (9, 11));
            assert_eq!(objects.mViewedUnit.raw(), 0);
            assert_eq!(world.units().holders(id), Some(1));
        });
    }

    #[test]
    fn a_server_without_a_local_player_still_runs_the_message() {
        let store = WorldStore::new(crate::World::new());
        let mut runs = 0;
        store.update(|sim_world| {
            LocalSelection::server(None).execute(
                &mut OwnedGroups::for_owner(&store),
                |world| {
                    assert!(world.executing_local_selection);
                    runs += 1;
                },
                sim_world,
            )
        });
        assert_eq!(runs, 1);
        assert!(!store.inspect(|world| world.executing_local_selection));
    }

    #[test]
    fn network_restore_observes_a_view_changed_during_release() {
        let mut world = crate::World::new();
        let [(local_id, local), (_, old), (next_id, next), (_, changed)] =
            [(); 4].map(|_| world.units_mut().insert(Box::new(Unit::new(false)), false));
        let mut pl = Box::new(Player::new());
        pl.objects.mViewedUnit = RtsUnitHandle::from_raw(next as usize);
        pl.objects.mSelectedViewedUnit = RtsUnitHandle::from_raw(old as usize);
        let player = world.register_unplaced_player(pl);
        let end = ViewChange::EndMessage(Some((player, UnitHandle::from_u64(local), None)));
        let (released, install) = end.advance(&mut world).unwrap();
        assert!(matches!(released,ViewCallback::Release(unit) if unit.raw_u64() == old));
        assert_eq!(world.units().holders(next_id), Some(1));
        world.player_by_handle_mut(player).unwrap().objects.mViewedUnit = RtsUnitHandle::from_raw(changed as usize);
        let (released, restore) = install.advance(&mut world).unwrap();
        assert!(matches!(released,ViewCallback::Release(unit) if unit.raw_u64() == changed));
        assert_eq!(world.units().holders(next_id), Some(2));
        assert!(restore.advance(&mut world).is_none());
        let pl = world.player_by_handle(player).unwrap();
        assert_eq!(pl.objects.mSelectedViewedUnit.raw(), next as usize);
        assert_eq!(pl.objects.mViewedUnit.raw(), local as usize);
        assert_eq!(world.units().holders(local_id), Some(1));
    }

    #[test]
    fn network_message_restores_local_view_and_moves_the_network_holder() {
        let mut world = crate::World::new();
        let [(local_id, local), (old_id, old), (next_id, next)] =
            [(); 3].map(|_| world.units_mut().insert(Box::new(Unit::new(false)), false));
        let mut pl = Box::new(Player::new());
        pl.objects.mActiveGroup = Some(crate::ids::GroupId::from_parts(7, 1));
        pl.objects.mSelectedGroup = Some(crate::ids::GroupId::from_parts(11, 1));
        pl.objects.mViewedUnit = RtsUnitHandle::from_raw(local as usize);
        world.units_mut().add_holder(local_id);
        let player = world.register_unplaced_player(pl);
        let store = WorldStore::new(world);
        let mut h = OwnedGroups::for_owner(&store);
        store.update(|sim_world| set_selected_viewed_unit(&mut h, player, UnitHandle::from_u64(old), sim_world));
        store.update(|sim_world| {
            LocalSelection::Server(player).execute(
                &mut h,
                |_sim_world| {
                    let world = &mut *_sim_world;
                    assert!(world.executing_local_selection);
                    assert_eq!(world.units().holders(local_id), Some(3));
                    let pl = world.player_by_handle_mut(player).unwrap();
                    assert_eq!(pl.objects.mActiveGroup.unwrap().index(), 11);
                    pl.objects.mActiveGroup = Some(crate::ids::GroupId::from_parts(12, 1));
                    pl.objects.mViewedUnit = RtsUnitHandle::from_raw(next as usize);
                    world.units_mut().release_holder(local_id);
                    world.units_mut().add_holder(next_id);
                },
                sim_world,
            )
        });
        store.inspect(|world| {
            assert!(!world.executing_local_selection);
            let objects = &world.player_by_handle(player).unwrap().objects;
            assert_eq!((objects.mActiveGroup.unwrap().index(), objects.mSelectedGroup.unwrap().index()), (7, 12));
            assert_eq!((objects.mViewedUnit.raw(), objects.mSelectedViewedUnit.raw()), (local as usize, next as usize));
            assert_eq!(world.units().holders(local_id), Some(2));
            assert_eq!(world.units().holders(old_id), Some(1));
            assert_eq!(world.units().holders(next_id), Some(2));
        });
        store.update(|sim_world| set_selected_viewed_unit(&mut h, player, None, sim_world));
        assert_eq!(store.inspect(|world| world.units().holders(next_id)), Some(1));
    }

    #[test]
    fn swapping_a_wall_adds_one_site_holder_and_replaces_only_the_first_wonder() {
        let mut world = crate::World::new();
        let class = ClassId::new(2);
        let mut wall = UnitClass::new();
        wall.fields.mIsWall = true;
        world.unit_classes_mut().insert(class, wall);
        let mut unit = Box::new(Unit::new(true));
        unit.unit.mUnitClass = Some(class);
        unit.complex.mIsBuilt = false;
        let (id, new) = world.units_mut().insert(unit, false);
        let player = RegisterPlayer(Box::new(Player::new())).install(&mut world);
        world.player_by_handle_mut(player).unwrap().lists.as_mut().unwrap()[PlayerList::Wonders].extend([21, 21]);
        let [old, missing] = [21, 22].map(UnitHandle::fixture);
        let unit = UnitHandle::from_u64(new).unwrap();
        assert!(swap_player_lists(&mut world, PlayerListSwap { player, old, new: unit }));
        assert!(!swap_player_lists(&mut world, PlayerListSwap { player, old: missing, new: unit }));
        let lists = world.player_by_handle(player).unwrap().lists.as_deref().unwrap();
        assert_eq!(lists[PlayerList::Sites], [new]);
        assert_eq!(lists[PlayerList::Wonders], [new, 21]);
        assert_eq!(world.units().holders(id), Some(2));
    }

    #[test]
    fn nearest_site_uses_list_order_for_ties_and_excludes_ten_tiles() {
        let mut world = crate::World::new();
        let [center, far, first, second] = [(10, 10), (20, 10), (13, 14), (15, 10)].map(|(x, y)| {
            let mut u = Box::new(Unit::new(false));
            u.rts.mTileX = x;
            u.rts.mTileY = y;
            UnitHandle::from_u64(world.units_mut().insert(u, false).1).unwrap()
        });
        let player = RegisterPlayer(Box::new(Player::new())).install(&mut world);
        world.player_by_handle_mut(player).unwrap().lists.as_mut().unwrap()[PlayerList::Sites]
            .extend([far, first, second].map(UnitHandle::raw_u64));
        assert_eq!(nearest_construction_site(&world, player, center), Some(first));
        world.player_by_handle_mut(player).unwrap().lists.as_mut().unwrap()[PlayerList::Sites].truncate(1);
        assert_eq!(nearest_construction_site(&world, player, center), None);
    }

    #[test]
    fn citizen_mask_and_first_team_come_from_the_staged_player() {
        let mut world = crate::World::new();
        let class = ClassId::new(TYPE_CITIZEN as u16);
        world.unit_classes_mut().insert(class, UnitClass::new());
        let mut upgrade = UnitClassUpgrade::new(Some(class));
        upgrade.fields.mTerrainMask = 1 | 2 | 0x1000;
        let mut pl = Box::new(Player::new());
        pl.rts.mPlayerID = 4;
        pl.objects.upgrades.resize(TYPE_CITIZEN + 1, 0);
        pl.objects.upgrades[TYPE_CITIZEN] = world.register_upgrade(upgrade);
        let player = world.register_unplaced_player(pl);
        world.teams = std::sync::Arc::new(vec![vec![1], vec![3, 4], vec![4]]);
        assert_eq!(team_index(&world, player), 1);
        assert_eq!(citizen_passability_in(&world, player), 14);
        assert_eq!(citizen_passability_in(&world, PlayerHandle::fixture(999)), 0);
    }

    #[test]
    fn complex_walk_follows_the_live_links_and_respects_an_empty_tail() {
        let mut world = crate::World::new();
        let (first_id, first) = world.units_mut().insert(Box::new(Unit::new(false)), false);
        let (last_id, last) = world.units_mut().insert(Box::new(Unit::new(true)), false);
        world.units_mut().get_mut(first_id).unwrap().rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_UNIT;
        world.units_mut().get_mut(last_id).unwrap().rts.mObjectKind.mValue =
            crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        world.units_mut().get_mut(first_id).unwrap().rts.mNext = Some(last_id);
        world.units_mut().get_mut(last_id).unwrap().unit.mComplexUnit = Some(last_id);
        let mut pl = Box::new(Player::new());
        pl.objects.mFirstUnit = UnitPtrHandle::from_raw(first as usize);
        pl.objects.mLastUnit = UnitPtrHandle::from_raw(last as usize);
        let player = world.register_unplaced_player(pl);
        assert_eq!(next_complex_unit(&world, player, None), UnitHandle::from_u64(last));
        assert_eq!(next_complex_unit(&world, player, UnitHandle::from_u64(last)), None);
        world.player_by_handle_mut(player).unwrap().objects.mLastUnit = UnitPtrHandle::NONE;
        assert_eq!(next_complex_unit(&world, player, None), None);
    }
}

#[test]
fn scenario_claims_control_the_entire_rosters_manager_timing() {
    use super::player_kind::EeUnitsPlayerKindTag;
    use super::player_objects::ComputerPlayerHandle;
    use crate::wide_text::WideText;
    use crate::world::Player;

    let mut world = crate::World::new();
    let mut human = Box::new(Player::new());
    human.kind.mKind = EeUnitsPlayerKindTag::Human;
    human.names.mName = WideText::new();
    let human = world.register_unplaced_player(human);
    let mut computer = Box::new(Player::new_computer());
    computer.kind.mKind = EeUnitsPlayerKindTag::Computer;
    computer.names.mName = WideText::new();
    computer.objects.mComputerPlayer = ComputerPlayerHandle::from_raw(world.name_player(&mut computer).raw());
    let computer = world.register_unplaced_player(computer);
    let players = [human, computer];

    RosterRepair::claim_slot(&mut world, human, b"original");
    assert_eq!(world.player_by_handle(human).unwrap().names.mName.bytes(), b"original");
    assert!(!RosterRepair::needs_replacement(&world, human));
    assert!(RosterRepair::new(&world, (0, 259), &players).deferred.is_none());
    let roster = RosterRepair::new(&world, (0, 260), &players);
    assert_eq!(roster.version, (0, 260));
    assert!(roster.deferred.is_some());
    assert!(RosterRepair::individual((0, 260)).deferred.is_none());

    RosterRepair::claim_slot(&mut world, computer, b"replacement");
    world.install_player_from_handle(crate::ids::PlayerId::new(2).unwrap(), computer);
    assert_eq!(world.player_by_handle(computer).unwrap().names.mName.bytes(), b"replacement");
    assert!(RosterRepair::needs_replacement(&world, computer));
    assert!(RosterRepair::new(&world, (0, 260), &players).deferred.is_none());
    assert!(RosterRepair::new(&world, (1, 0), &[human]).deferred.is_some());

    // Replacement is sampled again after restoring the player's managers.
    world.player_by_handle_mut(computer).unwrap().computer_mut().unwrap().fields.mReplaceOnLoad = false;
    assert!(!RosterRepair::needs_replacement(&world, computer));
}

#[test]
fn pointer_repair_consumes_id_lists_only_at_their_own_phase() {
    let mut world = crate::World::new();
    let mut player = Box::new(crate::world::Player::new());
    player.rts.mPlayerID = 3;
    let lists = player.lists.get_or_insert_with(Default::default);
    lists[PlayerList::LoadedIds].push(7);
    lists[PlayerList::WonderIds].push(9);
    lists[PlayerList::SiteIds].push(8);
    player.saved.mPopulationCount = 54;
    player.fields.mNumHeroes = 5;
    let handle = world.register_unplaced_player(player);
    super::atc::initialize_player(&mut world, handle);
    let civilization = &mut world.player_by_handle_mut(handle).unwrap().civilization;
    civilization.mNoPointsAdded = false;
    civilization.mAvailablePoints = 1;
    let mut repair =
        PlayerRepair { player: handle, version: (0, 254), air_traffic: 3, phase: LinkPhase::Routes(Routes::default()) };
    assert!(matches!(repair.advance(&mut world), RepairCallback::Blink));
    assert_eq!(repair.air_traffic, OK);
    let lists = world.player_by_handle(handle).unwrap().lists.as_ref().unwrap();
    assert!(lists[PlayerList::LoadedIds].is_empty());
    assert_eq!(lists[PlayerList::WonderIds], [9]);
    assert_eq!(lists[PlayerList::SiteIds], [8]);
    assert!(matches!(repair.advance(&mut world), RepairCallback::Groups));
    let player = world.player_by_handle(handle).unwrap();
    assert_eq!(player.saved.mPopulationCount, 0);
    assert_eq!(player.fields.mNumHeroes, 5);
    let lists = player.lists.as_ref().unwrap();
    for list in [PlayerList::WonderIds, PlayerList::SiteIds, PlayerList::Wonders, PlayerList::Sites] {
        assert!(lists[list].is_empty());
    }
    assert!(matches!(repair.advance(&mut world), RepairCallback::Done));
    assert_eq!(world.player_by_handle(handle).unwrap().fields.mNumHeroes, 0);
}

#[test]
fn exploration_pulse_uses_the_player_bucket_and_keeps_the_original_target() {
    let mut world = crate::World::new();
    let mut header = crate::world::view_tests::FakeWorld::default();
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.rts.mUnitID = 0x01000007;
    unit.rts.mObjectKind.mValue = super::kinds::EE_OBJECT_COMPLEX_UNIT;
    let (id, source) = world.units_mut().insert(unit, false);
    world.units_mut().get_mut(id).unwrap().unit.mComplexUnit = Some(id);
    let mut player = Box::new(crate::world::Player::new());
    player.buckets[7].first = source as usize;
    player.buckets[7].count = 1;
    let handle = world.register_unplaced_player(player);
    header.rts.mPlayers[1] = handle.raw();
    header.rts.mNumPlayers = 2;
    crate::world::game_hooks::GameSession::publish(
        &mut world,
        crate::world::WorldView::fixture(&header).fixture_records(),
    );
    let targets = PulseTargets::Exploration { player: handle, unit: UnitHandle::from_u64(source).unwrap() };
    assert!(targets.collect(&world).advance(&mut world).is_none());
    super::player_civ::grant_for_test(&mut world, handle, super::player_units::POWER_EXPLORATION);
    assert!(targets.collect(&world).advance(&mut world).is_none());
    let mut class = crate::world::UnitClass::new();
    class.fields.mUnitType = super::player_units::TYPE_TOWN_CENTER;
    let class_id = crate::ids::ClassId::new(4);
    world.unit_classes_mut().insert(class_id, class);
    world.units_mut().get_mut(id).unwrap().unit.mUnitClass = Some(class_id);
    let mut pulse = targets.collect(&world);
    assert!(!pulse.advance(&mut world).unwrap().on);
    world.player_by_handle_mut(handle).unwrap().buckets[7].count = 0;
    assert!(targets.collect(&world).advance(&mut world).is_none());
    for on in [true, false, true] {
        assert_eq!(pulse.advance(&mut world).unwrap().on, on);
    }
    assert!(pulse.advance(&mut world).is_none());
    assert!(PulseTargets::Placed { player: 1, kind: 0, radius: 2. }.collect(&world).advance(&mut world).is_none());
}

#[test]
fn sight_pulse_rereads_the_part_and_tile_after_each_callback() {
    let mut world = crate::World::new();
    let [(id, source), (second, other)] = [4, 8].map(|x| {
        let mut u = Box::new(crate::world::Unit::new(true));
        u.rts.mObjectKind.mValue = super::kinds::EE_OBJECT_COMPLEX_UNIT;
        u.rts.mTileX = x;
        u.rts.mTileY = 1;
        world.units_mut().insert(u, false)
    });
    world.units_mut().get_mut(id).unwrap().unit.mComplexUnit = Some(id);
    let (raise, off) = SightPulse::Begin(9.).advance(&mut world, source);
    assert_eq!(off, Some(SightChange { unit: source, tile: [4, 1], on: false }));
    let u = world.units_mut().get_mut(id).unwrap();
    u.rts.mTileX = 6;
    u.unit.mComplexUnit = Some(second);
    let (lower, on) = raise.unwrap().advance(&mut world, source);
    assert_eq!(on, Some(SightChange { unit: source, tile: [6, 1], on: true }));
    assert_eq!(world.units().get(second).unwrap().complex.mSight, 9.);
    let (restore, off) = lower.unwrap().advance(&mut world, source);
    assert_eq!(off, Some(SightChange { unit: other, tile: [8, 1], on: false }));
    let (done, on) = restore.unwrap().advance(&mut world, source);
    assert_eq!(on, Some(SightChange { unit: source, tile: [6, 1], on: true }));
    assert_eq!(done, None);
    assert_eq!(world.units().get(second).unwrap().complex.mSight, 0.);
}

#[test]
fn retirement_keeps_the_tree_during_delete_then_clears_current_slots() {
    let mut world = crate::World::new();
    let tree = world.tech_mut().new_tree();
    let mut player = Box::new(crate::world::Player::new());
    player.objects.mTechnologies = Some(tree);
    let player = world.register_unplaced_player(player);
    let lists = world.player_by_handle_mut(player).unwrap().lists.get_or_insert_with(Box::default);
    lists[PlayerList::Media].extend([4, 0, 9]);
    let mut phase = RetireAssets::Media(ListWalk::Backward(None));
    assert!(matches!(phase.advance(&mut world, player), Some(ReleaseAsset::Media(9))));
    // An unload can replace an earlier handle or append a new one. The
    // callback sees the original list, and the walk keeps its initial end.
    let lists = world.player_by_handle_mut(player).unwrap().lists.as_mut().unwrap();
    assert_eq!(lists[PlayerList::Media], [4, 0, 9]);
    lists[PlayerList::Media][0] = 8;
    lists[PlayerList::Media].push(10);
    assert!(matches!(phase.advance(&mut world, player), Some(ReleaseAsset::Media(8))));
    assert!(matches!(phase.advance(&mut world, player), Some(ReleaseAsset::Tree(id)) if id == tree));
    assert_eq!(world.player_by_handle(player).unwrap().objects.mTechnologies, Some(tree));
    assert!(world.player_by_handle(player).unwrap().lists.as_ref().unwrap()[PlayerList::Media].is_empty());
    // Simulate slots installed by the deletion callback.
    super::atc::initialize_player(&mut world, player);
    let control = world.player_by_handle(player).unwrap().objects.mAirTraffic[0].unwrap();
    let (id, _) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    world.units_mut().add_holder(id);
    world.atcs_mut().get_mut(control).unwrap().slots.push(super::atc::Slot::new(id));
    let Some(ReleaseAsset::Airport(airport)) = phase.advance(&mut world, player) else { panic!("airport release") };
    assert!(world.player_by_handle(player).unwrap().objects.mTechnologies.is_none());
    let owner = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(world));
    (&owner as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| airport.release(&owner, sim_world));
    let mut world = owner.0.into_inner().unwrap();
    assert_eq!(world.units().holders(id), Some(1));
    world.unit_classes_mut().insert(crate::ids::ClassId::new(1), crate::world::unit_class::UnitClass::new());
    let cold = world.register_upgrade(crate::world::UnitClassUpgrade::new(None));
    let hot = world.register_upgrade(crate::world::UnitClassUpgrade::new(None));
    world.upgrade_mut(hot).unwrap().fields.mMediaCount = 1;
    world.player_by_handle_mut(player).unwrap().objects.upgrades = vec![cold, hot];
    let Some(ReleaseAsset::Upgrade(_session)) = phase.advance(&mut world, player) else { panic!("loaded slot") };
    assert!(!world.is_live_upgrade(cold));
    assert!(world.is_live_upgrade(hot));
    assert_eq!(world.player_by_handle(player).unwrap().objects.upgrades.len(), 2);
    drop(world.remove_upgrade(hot));
    assert!(phase.advance(&mut world, player).is_none());
    let records = &world.player_by_handle(player).unwrap().objects;
    assert!(records.mAirTraffic.iter().all(Option::is_none));
    assert!(records.upgrades.is_empty());
}

#[test]
fn construction_copies_the_database_and_sets_up_controls_before_clearing_events() {
    let sim_world = &mut crate::World::new();
    use crate::world::game_hooks::{GameWorld, TestOwner};
    let cell = TestOwner::default();
    let owner: &dyn GameWorld = &cell;
    let (player, mut clear) = owner.update(|world| {
        let global = world.tech_mut().global_tree();
        world.tech_mut().tree_fields_mut(global).mStartEpoch = 3;
        let mut player = Box::new(crate::world::Player::new());
        player.fields.mHeroLimit = 19;
        player.saved.mNumVitalBuildings = 8;
        let handle = RegisterPlayer(player).install(world);
        let clear = reset_records(world, handle).expect("registered alert list");
        let pl = world.player_by_handle(handle).unwrap();
        let tree = pl.objects.mTechnologies.unwrap();
        assert_ne!(tree, global);
        assert_eq!(world.tech().tree_fields(tree).mStartEpoch, 3);
        assert!(pl.objects.mAirTraffic.iter().all(Option::is_some));
        assert_eq!(pl.fields.mHeroLimit, 1);
        assert_eq!(pl.saved.mNumVitalBuildings, 8);
        (handle, clear)
    });
    while let Some(boundary) = owner.update(|world| clear.advance(world)) {
        boundary.deliver(owner, sim_world);
    }
    owner.update(|world| {
        let mut effects = PlayerEffects::begin(world, player);
        assert_eq!(world.player_by_handle(player).unwrap().saved.mNumVitalBuildings, 0);
        assert_eq!(effects.advance(world, player), None);
    });
}

#[test]
fn effect_loading_records_only_successive_nonempty_handles_after_each_callback() {
    let mut world = crate::World::new();
    let player = RegisterPlayer(Box::new(crate::world::Player::new())).install(&mut world);
    let entries = (0..=275)
        .map(|index| {
            matches!(index, 271 | 275).then(|| crate::world::graphic_effects::EffectRow {
                fields: Default::default(),
                object: 0,
                linked: [0; 3],
            })
        })
        .collect();
    world.shared.graphic_effects.replace(entries);
    let mut effects = PlayerEffects::begin(&mut world, player);
    let first = effects.advance(&mut world, player).unwrap();
    assert_eq!(first, world.shared.graphic_effects.get(271) as u64);
    let lists = world.player_by_handle_mut(player).unwrap().lists.as_mut().unwrap();
    assert!(lists[PlayerList::Media].is_empty());
    lists[PlayerList::Media].push(42);
    let last = effects.advance(&mut world, player).unwrap();
    assert_eq!(last, world.shared.graphic_effects.get(275) as u64);
    assert_eq!(world.player_by_handle(player).unwrap().lists.as_ref().unwrap()[PlayerList::Media], [42, first]);
    assert_eq!(effects.advance(&mut world, player), None);
    assert_eq!(world.player_by_handle(player).unwrap().lists.as_ref().unwrap()[PlayerList::Media], [42, first, last]);

    // Effects reloaded during retirement are removed one at a time. The
    // first unload can remove the later effect before its turn.
    let mut remaining = PLAYER_EFFECTS.into_iter();
    assert_eq!(retire_effect(&mut world, player, &effects.assets, &mut remaining), Some(first));
    let lists = world.player_by_handle_mut(player).unwrap().lists.as_mut().unwrap();
    assert_eq!(lists[PlayerList::Media], [42, last]);
    lists[PlayerList::Media].pop();
    assert_eq!(retire_effect(&mut world, player, &effects.assets, &mut remaining), None);
}

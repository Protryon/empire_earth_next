//! Owner lists and the 128 RTS unit buckets. The owner list is independent of
//! the map's tile links. Unit IDs in the list identify arena generations.

use crate::ids::{PlayerHandle, SavedUnitId, UnitHandle, UnitId};
use crate::units::player_objects::EeRtsUnitBucket;
use crate::world::unit::Units;
use crate::World;

/// The published slot can refer to a staged player while loading. Its
/// header must be resolved in the same world as the saved owner chain.
fn player_at(w: &World, index: u32) -> Option<&crate::world::Player> {
    let Some(header) = crate::world::WorldView::from_world(w) else {
        return w.player(crate::ids::PlayerId::from_index(index as usize)?);
    };
    w.player_by_handle(header.player(index as usize)?.key())
}

/// Copy only IDs so the driver releases its borrow before writing the file.
pub fn unit_ids(w: &World, index: u32) -> Vec<u32> {
    let Some(owner) = player_at(w, index) else { return Vec::new() };
    crate::world::PlayerView::from_player(owner).units_in(w).map(|u| u.id()).collect()
}

pub(super) struct PlayerOrder {
    pub units: Vec<UnitHandle>,
    pub heads: Vec<(usize, UnitHandle)>,
}

/// Keep the first occurrence of each saved unit. Insert unlisted units
/// immediately after their bucket's last member in current list order.
pub(super) fn restored_order(
    current: &[UnitHandle],
    ids: &[u32],
    resolve: impl Fn(u32) -> Option<UnitHandle>,
    unit_id: impl Fn(UnitHandle) -> u32,
) -> Result<Option<PlayerOrder>, ()> {
    let mut units = Vec::with_capacity(current.len());
    for &id in ids {
        if let Some(unit) = resolve(id).filter(|unit| !units.contains(unit)) {
            units.push(unit);
        }
    }
    let bucket = |unit| unit_id(unit) as usize & 0x7f;
    for &unit in current {
        if units.contains(&unit) {
            continue;
        }
        let wanted = bucket(unit);
        let at = units.iter().rposition(|&u| bucket(u) == wanted).map_or(units.len(), |i| i + 1);
        units.insert(at, unit);
    }
    if units.len() != current.len() {
        return Err(());
    }
    if units == current {
        return Ok(None);
    }
    let mut seen = [false; 0x80];
    let mut heads = Vec::new();
    for &unit in &units {
        let index = bucket(unit);
        if !seen[index] {
            heads.push((index, unit));
            seen[index] = true;
        }
    }
    Ok(Some(PlayerOrder { units, heads }))
}

/// Publish one complete saved roster after the file read has finished.
pub fn restore_order(w: &mut World, index: u32, ids: &[u32]) -> bool {
    let Some(owner) = player_at(w, index) else { return true };
    let player = owner.handle();
    let current: Vec<_> = crate::world::PlayerView::from_player(owner).units_in(w).map(|u| u.key()).collect();
    let Ok(order) = restored_order(
        &current,
        ids,
        |id| super::player_units::find_bucket_unit(w.units(), owner.buckets[id as usize & 0x7f], id),
        |handle| w.units().get_by_handle(handle).expect("live player unit").rts.unit_id,
    ) else {
        return false;
    };
    let Some(order) = order else {
        return true;
    };
    publish_order(w, player, order);
    true
}

pub(super) fn publish_order(w: &mut World, player: PlayerHandle, order: PlayerOrder) {
    // Publish links, endpoints and bucket heads in one mutation. No
    // file or debug calls can see the partially reconstructed roster.
    let ids: Vec<_> = order.units.iter().map(|&unit| w.units().id_of_handle(unit).expect("live player unit")).collect();
    for (index, &id) in ids.iter().enumerate() {
        let unit = &mut w.units_mut().get_mut(id).unwrap().rts;
        unit.previous = index.checked_sub(1).map(|i| ids[i]);
        unit.next = ids.get(index + 1).copied();
    }
    let owner = w.player_by_handle_mut(player).unwrap();
    owner.objects.first_unit = Some(order.units[0]);
    owner.objects.last_unit = order.units.last().copied();
    for (index, head) in order.heads {
        owner.buckets[index].first = Some(head);
    }
}

fn detach(units: &mut Units, unit: UnitHandle) {
    let links = &mut units.get_by_handle_mut(unit).expect("live unit").rts;
    let next = links.next.take();
    let prev = links.previous.take();
    if let Some(u) = next.and_then(|id| units.get_mut(id)) {
        u.rts.previous = prev;
    }
    if let Some(u) = prev.and_then(|id| units.get_mut(id)) {
        u.rts.next = next;
    }
}

fn insert(w: &mut World, player: PlayerHandle, unit: UnitHandle, id: SavedUnitId) {
    let pl = w.player_by_handle_mut(player).expect("unit owner");
    pl.rts.unit_count = pl.rts.unit_count.wrapping_add(1);
    let bucket = &mut pl.buckets[id.sequence() as usize & 0x7f];
    let after = if pl.objects.first_unit.is_none() {
        pl.objects.first_unit = Some(unit);
        None
    } else if bucket.count == 0 {
        pl.objects.last_unit
    } else {
        bucket.first
    };
    if after.is_none() || bucket.count == 0 {
        *bucket = EeRtsUnitBucket { first: Some(unit), count: 1 };
    } else {
        bucket.count += 1;
    }
    let units = w.units_mut();
    detach(units, unit);
    let here = units.id_of_handle(unit);
    let prev = units.id_of_handle(after);
    let next = prev.and_then(|id| units.get_mut(id)).and_then(|u| std::mem::replace(&mut u.rts.next, here));
    if let Some(u) = next.and_then(|id| units.get_mut(id)) {
        u.rts.previous = here;
    }
    let links = &mut units.get_by_handle_mut(unit).expect("unit being inserted").rts;
    links.next = next;
    links.previous = prev;
    if next.is_none() {
        w.player_by_handle_mut(player).unwrap().objects.last_unit = Some(unit);
    }
}

fn remove(w: &mut World, player: PlayerHandle, unit: UnitHandle, id: SavedUnitId) {
    let links = &w.units().get_by_handle(unit).expect("killed unit").rts;
    let next = w.units().key_of_opt(links.next);
    let prev = w.units().key_of_opt(links.previous);
    let pl = w.player_by_handle_mut(player).expect("unit owner");
    if pl.objects.first_unit == Some(unit) {
        pl.objects.first_unit = next;
    }
    if pl.objects.last_unit == Some(unit) {
        pl.objects.last_unit = prev;
    }
    let bucket = &mut pl.buckets[id.sequence() as usize & 0x7f];
    bucket.count = bucket.count.wrapping_sub(1);
    if bucket.count == 0 {
        bucket.first = None;
    } else if bucket.first == Some(unit) {
        bucket.first = next;
    }
    detach(w.units_mut(), unit);
}

use super::cu_records::FinalRelease;
use super::player::{GrantAction, UnitGrant};
use super::player_units::{PendingCursor, PendingPass};
use super::unit_calls::LifecycleUnit;

/// Advance one batch of arena edits at a time. Each returned action runs
/// outside the borrow, and the next batch sees any changes it made.
#[cfg_attr(test, derive(Debug, PartialEq))]
enum Action {
    Pending(PendingCursor),
    PendingSight { cursor: PendingCursor, unit: UnitHandle, complex: Option<UnitId> },
    Grant { cursor: Option<PendingCursor>, unit: UnitHandle, phase: UnitGrant },
    PendingAdded { cursor: PendingCursor, unit: UnitHandle },
    PendingRelease { cursor: PendingCursor, release: FinalRelease },
    Register { unit: UnitHandle, keep_id: bool },
    SightOn { unit: UnitHandle, complex: Option<UnitId> },
    BeginKills,
    Killing { id: UnitId, unit: LifecycleUnit, next: Option<UnitId> },
    Next(usize),
    Removing { unit: UnitHandle, id: SavedUnitId, index: usize, sight: bool },
    ClearQueue { unit: UnitHandle, index: usize, queue: u32 },
    Release { unit: LifecycleUnit, index: usize },
    FinalizeKilled { release: FinalRelease, index: usize },
    RemovalsDone,
    Invalidate(UnitHandle),
    InvalidUnit(UnitHandle),
    Done,
}

impl Action {
    // Sight callbacks can change the saved ID. Read it here, after the
    // callback, and retain the arena generation before publishing its links.
    fn attach(w: &mut World, player: PlayerHandle, unit: UnitHandle, complex: Option<UnitId>) -> Self {
        let owner = w.player_by_handle(player).expect("unit owner").rts.player_id;
        let id = w.units().id_of_handle(unit).expect("new unit");
        w.units_mut().add_holder(id);
        let u = &mut w.units_mut().get_mut(id).expect("retained unit").rts;
        let registered = u.unit_id;
        u.player = Some(owner);
        if registered != u32::MAX {
            w.unit_ids.register(registered, unit);
        }
        super::us_fill::insert(w, unit, Some((u32::from(owner.raw()), Some(player))));
        insert(w, player, unit, SavedUnitId::new(registered));
        // The complex part was selected before sight. Its activation depends
        // on the live placement and ID after sight and roster registration.
        let complex = complex.and_then(|id| w.units().key_of(id));
        if let Some(complex) = complex.filter(|&complex| super::player_views::unit_info(w, complex).starts_active()) {
            crate::app::active_ffi::queue_unit_in(w, Some(complex), true);
        }
        Self::Grant { unit, cursor: None, phase: UnitGrant::Begin }
    }

    // Kill can unlink the unit. Capture the successor's generation first,
    // then queue the killed unit and prepare that successor in one edit.
    fn prepare_kill(w: &mut World, player: PlayerHandle, id: Option<UnitId>) -> Self {
        let units = w.units_mut();
        let Some((id, unit)) = id.and_then(|id| units.key_of(id).map(|unit| (id, unit))) else {
            return Self::Next(0).advance(w, Some(player));
        };
        let u = units.get(id).unwrap();
        let unit = LifecycleUnit::read(unit, Some(u));
        let next = u.rts.next;
        let complex = u.unit.complex_unit;
        if let Some(cx) = complex.and_then(|id| units.get_mut(id)) {
            super::u12a_small::clear_collision_state(&mut cx.complex);
        }
        Self::Killing { id, unit, next }
    }

    /// Register in the edit which reads the pending unit, or consume
    /// retained holders until the first final dereference needs a callback.
    fn pending(w: &mut World, player: PlayerHandle, mut cursor: PendingCursor) -> Self {
        while let Some((pass, unit)) = cursor.next(w, player) {
            match pass {
                PendingPass::Add { .. } => {
                    return match Self::register(w, player, unit, cursor.keep_id) {
                        Self::SightOn { complex, .. } => Self::PendingSight { cursor, unit, complex },
                        Self::Grant { phase, .. } => Self::Grant { cursor: Some(cursor), unit, phase },
                        _ => unreachable!("registration only pauses for sight"),
                    }
                }
                PendingPass::Release => {
                    if let Some(release) = FinalRelease::take(w, Some(unit)) {
                        return Self::PendingRelease { cursor, release };
                    }
                }
            }
        }
        Self::Done
    }

    /// UnitRemoved checks the object kind once, but callbacks can change the
    /// queue count. Re-read it on every step. Invalidation uses the final kind.
    fn after_removal(w: &mut World, player: PlayerHandle, (unit, index): (UnitHandle, usize), queue: u32) -> Self {
        let row = w.units().get_by_handle(unit);
        if row.is_some_and(|u| (queue != 0 || u.rts.object_kind.is_complex()) && queue < u.goal_queue_count() as u32) {
            return Self::ClearQueue { unit, index, queue };
        }
        let count = &mut w.player_by_handle_mut(player).unwrap().rts.unit_count;
        *count = count.wrapping_sub(1);
        let unit = LifecycleUnit::read(unit, w.units().get_by_handle(unit));
        Self::Release { unit, index: index + 1 }
    }

    fn advance(self, w: &mut World, player: Option<PlayerHandle>) -> Self {
        // A unit is invalidated the same way whether or not a player owns it.
        if let Self::Invalidate(unit) | Self::InvalidUnit(unit) = self {
            return Self::invalidate(w, unit, matches!(self, Self::InvalidUnit(_)));
        }
        let player = player.expect("a roster change has its player");
        match self {
            Self::Pending(cursor) | Self::PendingAdded { cursor, .. } => Self::pending(w, player, cursor),
            Self::PendingSight { cursor, unit, complex } => {
                Self::attach(w, player, unit, complex);
                Self::Grant { cursor: Some(cursor), unit, phase: UnitGrant::Begin }
            }
            Self::Grant { .. } => self,
            Self::PendingRelease { .. } => unreachable!("complete final release before resuming"),
            Self::Register { unit, keep_id } => Self::register(w, player, unit, keep_id),
            Self::SightOn { unit, complex } => Self::attach(w, player, unit, complex),
            Self::BeginKills => {
                let first = w.player_by_handle(player).expect("unit owner").objects.first_unit;
                let id = w.units().id_of_handle(first);
                Self::prepare_kill(w, player, id)
            }
            Self::Killing { id, unit, next } => {
                if w.units().key_of(id) == Some(unit.handle) {
                    super::player_units::queue_kill_in(w, player, unit.handle, false);
                }
                Self::prepare_kill(w, player, next)
            }
            Self::Release { unit, index } => {
                if let Some(release) = FinalRelease::take(w, Some(unit.handle)) {
                    return Self::FinalizeKilled { release, index };
                }
                Self::Next(index).advance(w, Some(player))
            }
            Self::FinalizeKilled { .. } => unreachable!("finish destruction before reading the next kill"),
            Self::Next(index) => {
                // Re-read the queue after dereference: callbacks can append kills.
                let pl = w.player_by_handle(player).expect("unit owner");
                let Some(&unit) = pl.lists.as_ref().unwrap().killed.get(index) else {
                    return Self::RemovalsDone;
                };
                let u = &w.units().get_by_handle(unit).expect("queued unit").rts;
                Self::Removing {
                    unit,
                    id: SavedUnitId::new(u.unit_id),
                    index,
                    sight: u.tile_node.is_some() && pl.rts.save_vis_map,
                }
            }
            Self::Removing { unit, id, index, .. } => {
                remove(w, player, unit, id);
                w.remove_stored_unit(unit);
                Self::after_removal(w, player, (unit, index), 0)
            }
            Self::ClearQueue { unit, index, queue } => Self::after_removal(w, player, (unit, index), queue + 1),
            Self::RemovalsDone => {
                w.player_by_handle_mut(player).unwrap().lists.as_mut().unwrap().killed.clear();
                Self::Done
            }
            Self::Invalidate(_) | Self::InvalidUnit(_) | Self::Done => unreachable!(),
        }
    }

    fn invalidate(w: &mut World, unit: UnitHandle, deactivated: bool) -> Self {
        if !deactivated {
            super::eu_more::deactivate(w, unit);
            if !w.units().get_by_handle(unit).expect("unit").rts.is_valid {
                return Self::InvalidUnit(unit);
            }
        }
        detach(w.units_mut(), unit);
        if w.units().get_by_handle(unit).unwrap().rts.tile_node.is_some() {
            super::placement::Change::Unlink.apply_in(w, Some(unit));
        }
        w.units_mut().get_by_handle_mut(unit).unwrap().rts.is_valid = false;
        Self::Done
    }

    /// Capture the original complex unit and update population before assigning
    /// the new ID. Sight callbacks may change both the unit and its ID.
    fn register(w: &mut World, player: PlayerHandle, unit: UnitHandle, keep_id: bool) -> Self {
        let info = super::player_views::unit_info(w, unit);
        let complex = info.complex.and_then(|complex| w.units().id_of_handle(complex));
        let owner = w.player_by_handle_mut(player).expect("unit owner");
        owner.saved.population_count = owner.saved.population_count.wrapping_add(info.population);
        if !keep_id {
            let pl = &mut owner.rts;
            let id = u32::from(pl.player_id.raw()).wrapping_mul(0x100_0000).wrapping_add(pl.next_unique_id);
            pl.next_unique_id = (pl.next_unique_id + 1) & 0xff_ffff;
            let u = &mut w.units_mut().get_by_handle_mut(unit).expect("new unit").rts;
            u.unit_id = id;
            let placed = u.tile_node.is_some();
            if let Some((paths, walker)) = w.path_manager.as_mut().zip(Some(unit)) {
                paths.name_walker(walker, id);
            }
            if placed {
                return Action::SightOn { unit, complex };
            }
        }
        Action::attach(w, player, unit, complex)
    }
}

enum WalkMode {
    Additions,
    Removals,
    KillAll,
}

/// Resolve the next slot only after callbacks for the previous player have
/// returned. The recipient stays pinned throughout that player's walk.
pub(crate) struct RosterWalk {
    slots: std::ops::Range<usize>,
    mode: WalkMode,
    current: Option<(Option<PlayerHandle>, Action)>,
    groups: Option<Box<super::group_obj::GroupRemovals>>,
    grant: Option<(crate::tech::nodes::BoundTree, GrantAction)>,
}

impl RosterWalk {
    pub(crate) fn additions(players: usize) -> Self {
        Self { slots: 0..players, mode: WalkMode::Additions, current: None, groups: None, grant: None }
    }

    pub(crate) fn removals(players: usize) -> Self {
        Self { mode: WalkMode::Removals, ..Self::additions(players) }
    }

    fn single(player: impl Into<Option<PlayerHandle>>, action: Action) -> Self {
        let mode = match action {
            Action::BeginKills => WalkMode::KillAll,
            Action::Next(_) => WalkMode::Removals,
            _ => WalkMode::Additions,
        };
        Self { mode, current: Some((player.into(), action)), ..Self::additions(0) }
    }

    /// An empty slot or a finished list needs no delivery. A sight,
    /// registration or final-release notification ends the borrowed phase.
    pub(crate) fn advance(&mut self, world: &mut World) -> bool {
        loop {
            let (player, action) = match self.current.take() {
                Some(current) => current,
                None => {
                    let Some(player) = self.slots.find_map(|slot| crate::app::active::player_at(world, slot)) else {
                        return false;
                    };
                    let action = if matches!(self.mode, WalkMode::Removals) {
                        Action::Next(0)
                    } else {
                        Action::Pending(PendingCursor::new(PendingPass::Add { release: true }, false))
                    };
                    (Some(player), action)
                }
            };
            if let Some((groups, player)) = self.groups.as_mut().zip(player) {
                if groups.advance(world, player) {
                    self.current = Some((Some(player), action));
                    return true;
                }
                self.groups = None;
            }
            let release_pending = matches!(self.mode, WalkMode::KillAll) && matches!(action, Action::RemovalsDone);
            let mut next = action.advance(world, player);
            if let Some(player) = player.filter(|_| release_pending) {
                // KillAll also drains unregistered units after group callbacks
                // and after the killed list has been cleared.
                next = Action::pending(world, player, PendingCursor::new(PendingPass::Release, false));
            }
            if let (&mut Action::Grant { cursor, unit, ref mut phase }, Some(player)) = (&mut next, player) {
                // Start with the roster edit that attached the unit. Each
                // callback can change both the tree and the construction state.
                let source = super::unit_queries::UnitQueries { unit: Some(unit), class: None };
                self.grant = phase.next(source.resolve(world), player);
                if self.grant.is_none() {
                    next = cursor.map_or(Action::Done, |cursor| Action::PendingAdded { cursor, unit });
                }
            }
            if let Some(player) = player.filter(|_| matches!(next, Action::RemovalsDone)) {
                self.groups = super::group_obj::GroupRemovals::begin(world, player);
                self.current = Some((Some(player), next));
                continue;
            }
            if !matches!(next, Action::Done) {
                self.current = Some((player, next));
                return true;
            }
        }
    }
}

#[cfg(not(test))]
pub(super) fn pending_units(
    owner: &dyn crate::world::game_hooks::GameWorld,
    player: PlayerHandle,
    cursor: PendingCursor,
    sim_world: &mut crate::World,
) {
    change_roster(owner, player, Action::Pending(cursor), sim_world);
}

#[cfg(not(test))]
pub(super) fn add_unit(
    owner: &dyn crate::world::game_hooks::GameWorld,
    player: PlayerHandle,
    unit: UnitHandle,
    keep_id: bool,
    sim_world: &mut crate::World,
) {
    change_roster(owner, player, Action::Register { unit, keep_id }, sim_world);
}

#[cfg(not(test))]
pub fn kill_all(owner: &dyn crate::world::game_hooks::GameWorld, player: PlayerHandle, sim_world: &mut crate::World) {
    change_roster(owner, player, Action::BeginKills, sim_world);
}

/// Kill every unit of a player whose units come back as copies with the same numbers.
///
/// The units that wait to join the player join it first. They have places on the map already, and would stay there with
/// nobody to take them off. The queues of units to start and stop know a unit by its number alone, so they are settled
/// here, while the numbers still name the dead: later the copies would give up the holders that the dead have there.
#[cfg(not(test))]
pub fn make_way(owner: &dyn crate::world::game_hooks::GameWorld, player: PlayerHandle, sim_world: &mut crate::World) {
    super::player_units::add_pending_units(owner, player, false, true, sim_world);
    kill_all(owner, player, sim_world);
    crate::app::active::update_active_units(owner, sim_world);
}

#[cfg(not(test))]
pub fn remove_killed_units(
    owner: &dyn crate::world::game_hooks::GameWorld,
    player: PlayerHandle,
    sim_world: &mut crate::World,
) {
    change_roster(owner, player, Action::Next(0), sim_world);
}

#[cfg(not(test))]
fn change_roster(
    owner: &dyn crate::world::game_hooks::GameWorld,
    player: impl Into<Option<PlayerHandle>>,
    action: Action,
    sim_world: &mut crate::World,
) {
    let walk = RosterWalk::single(player, action);
    crate::app::active::drain_roster(owner, walk, sim_world);
}

#[cfg(not(test))]
impl RosterWalk {
    pub(crate) fn deliver(&mut self, owner: &dyn crate::world::game_hooks::GameWorld, sim_world: &mut crate::World) {
        use super::{uck_dispatch::game as tiles, unit_calls::game};
        let (player, mut action) = self.current.take().expect("pending roster notification");
        if let Action::Grant { unit, cursor, ref phase } = action {
            let (tree, grant) = self.grant.take().expect("prepared unit technology");
            match grant {
                GrantAction::Enable(tech) => {
                    tree.walk_in(owner).set_node_available(tech, true, sim_world);
                }
                GrantAction::Research(tech) => {
                    tree.walk_in(owner).research(tech, None, sim_world);
                }
                GrantAction::Disable(tech) => {
                    tree.walk_in(owner).set_node_available(tech, false, sim_world);
                }
            }
            if !matches!(phase, UnitGrant::Done) {
                self.current = Some((player, action));
                return;
            }
            // Placement follows the last technology callback directly.
            // A direct AddUnit accounts for placement in its caller.
            let Some(cursor) = cursor else { return };
            action = Action::PendingAdded { cursor, unit };
        }
        match action {
            Action::SightOn { unit, .. } | Action::PendingSight { unit, .. } => {
                game::sight_here_in(owner, unit, true, sim_world)
            }
            Action::PendingAdded { unit, .. } => {
                if let Some(refs) = super::player::refs_of(owner, player) {
                    super::player::with_ref(&refs, |p| p.finish_registration(owner, unit, sim_world));
                }
            }
            Action::PendingRelease { cursor, release } => {
                release.finish(owner, sim_world);
                action = Action::Pending(cursor);
            }
            Action::InvalidUnit(_) => {
                ee_base::error::verify(r"C:\EEX\RTS Engine\Units\RTSUnit.cpp", 80, "this->mIsValid == true")
            }
            Action::Killing { unit, .. } => unit.kill(owner, false, false, false, sim_world),
            Action::Removing { unit, sight, .. } => {
                if sight {
                    game::sight_here_in(owner, unit, false, sim_world);
                }
                if let Some(class) = tiles::remove_from_tiles(owner, Some(unit), sim_world) {
                    tiles::region_membership(
                        owner,
                        class,
                        Some(unit),
                        crate::cp::influence::InfluenceChange::Remove,
                        sim_world,
                    );
                }
            }
            Action::ClearQueue { unit, queue, .. } => {
                super::cu_misc::clear_goal_queue(
                    &mut super::cu_body::game::Game::for_owner(owner),
                    unit,
                    i64::from(queue),
                    sim_world,
                );
            }
            Action::Release { unit, .. } => unit.invalidate(owner, sim_world),
            Action::FinalizeKilled { release, index } => {
                release.finish(owner, sim_world);
                action = Action::Next(index);
            }
            Action::RemovalsDone => {
                self.groups
                    .as_mut()
                    .expect("pending group cleanup")
                    .deliver(&mut super::group_host::GameGroups::for_owner(owner), sim_world);
            }
            Action::Done
            | Action::Grant { .. }
            | Action::Pending(_)
            | Action::Register { .. }
            | Action::BeginKills
            | Action::Next(_)
            | Action::Invalidate(_) => {
                unreachable!("roster entry must advance before callback")
            }
        }
        self.current = Some((player, action));
    }
}

#[cfg(not(test))]
pub(super) fn invalidate(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: UnitHandle,
    sim_world: &mut crate::World,
) {
    change_roster(owner, None, Action::Invalidate(unit), sim_world);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::TechnologyId;
    use Action::*;

    #[test]
    fn walk_skips_gaps_and_keeps_the_recipient_until_the_next_slot() {
        let mut world = World::new();
        let install = |world: &mut World, slot| {
            let mut pl = Box::new(crate::world::Player::new());
            pl.lists = Some(Box::default());
            pl.group_lists = Some(Default::default());
            let id = crate::ids::PlayerId::new(slot).unwrap();
            world.set_player(id, pl);
            world.player(id).unwrap().handle()
        };
        let first = install(&mut world, 2);
        let mut empty = RosterWalk::additions(5);
        assert!(!empty.advance(&mut world));
        let mut empty = RosterWalk::removals(5);
        assert!(!empty.advance(&mut world));
        // Empty groups without goals can now be retired inline. Give each
        // player a goal whose destructor interrupts the roster walk.
        let running = |world: &mut World, player| {
            let id = super::super::group_obj::new_active_group(world, player);
            let goal = world.goals_mut().alloc(crate::unit_ids::EEUnitGoalKind::kGoalLocation, false, 0);
            world.groups_mut().get_mut(id).unwrap().goal = Some(goal);
            world.player_by_handle_mut(player).unwrap().group_lists.as_mut().unwrap().running.push(id);
            goal
        };
        let first_goal = running(&mut world, Some(first));
        let mut walk = RosterWalk::removals(5);
        assert!(walk.advance(&mut world));
        assert!(matches!(walk.current,Some((p,RemovalsDone)) if p==Some(first)));
        let second = install(&mut world, 4);
        let second_goal = running(&mut world, Some(second));
        let store = crate::world::game_hooks::WorldStore::new(world);
        let mut host = super::super::group_host::GameGroups::for_owner(&store);
        store.update(|sim_world| walk.groups.as_mut().unwrap().deliver(&mut host, sim_world));
        store.update(|w| {
            assert!(walk.advance(w));
            assert!(w.goals().get(first_goal).is_none());
            assert!(w.goals().get(second_goal).is_some());
        });
        assert!(matches!(walk.current,Some((p,RemovalsDone)) if p==Some(second)));
        store.update(|sim_world| walk.groups.as_mut().unwrap().deliver(&mut host, sim_world));
        store.update(|w| {
            assert!(!walk.advance(w));
            assert!(w.goals().get(second_goal).is_none());
        });
    }

    #[test]
    fn pending_registration_observes_sight_changes_and_releases_the_retained_roster_together() {
        let mut w = World::new();
        let mut pl = Box::new(crate::world::Player::new());
        pl.rts.player_id = crate::ids::PlayerId::new(2).unwrap();
        pl.rts.next_unique_id = 7;
        pl.lists = Some(Box::default());
        let player = w.register_unplaced_player(pl);
        let [(a, first), (b, second)] = [0, 1].map(|_| {
            let (id, unit) = w.units_mut().insert(Box::new(crate::world::Unit::new(false)), false);
            w.units_mut().get_mut(id).unwrap().rts.object_kind = crate::units::kinds::ObjectKind::Unit;
            (id, unit)
        });
        w.units_mut().get_mut(a).unwrap().rts.tile_node = Some(a);
        w.player_by_handle_mut(player).unwrap().lists.as_mut().unwrap().pending.push(first);
        let mut walk =
            RosterWalk::single(player, Pending(PendingCursor::new(PendingPass::Add { release: true }, false)));
        assert!(walk.advance(&mut w));
        assert!(matches!(walk.current, Some((_, PendingSight{unit,..})) if unit==first));
        assert_eq!(w.units().holders(a), Some(1));
        w.units_mut().get_mut(a).unwrap().rts.unit_id = 0x0200_0042;
        assert!(walk.advance(&mut w));
        assert!(matches!(walk.current, Some((_, PendingAdded{unit,..})) if unit==first));
        assert_eq!(w.units().holders(a), Some(2));
        assert_eq!(w.player_by_handle(player).unwrap().buckets[0x42].first, Some(first));
        w.player_by_handle_mut(player).unwrap().lists.as_mut().unwrap().pending.push(second);
        assert!(walk.advance(&mut w));
        assert!(matches!(walk.current,Some((_,PendingAdded{unit,..})) if unit==second));
        assert_eq!(w.units().holders(b), Some(2));
        assert!(!walk.advance(&mut w));
        assert_eq!(w.units().holders(a), Some(1));
        assert_eq!(w.units().holders(b), Some(1));
        assert!(w.player_by_handle(player).unwrap().lists.as_ref().unwrap().pending.is_empty());
    }

    #[test]
    fn pending_placement_waits_for_the_original_technology_to_be_restored() {
        let mut world = World::new();
        let store = world.tech_mut();
        let global = store.global_tree();
        store.grow_epochs(global, 1);
        let tree = store.create_player_tree();
        store.grow_epochs(tree, 1);
        let epoch = store.tree_fields(tree).epochs()[0];
        let node = store.new_node(false);
        let data = store.new_data();
        store.data_mut(data).unwrap().fields.id = TechnologyId::new(1025);
        store.fields_mut(node).data = Some(data);
        store.fields_mut(node).is_available = false;
        store.index_database_node(epoch, 0, node);
        let class = crate::ids::ClassId::new(2);
        let mut definition = crate::world::UnitClass::new();
        definition.fields.technology = Some(TechnologyId::new(1025));
        world.unit_classes_mut().insert(class, definition);
        let mut item = Box::new(crate::world::Unit::new(false));
        item.rts.object_kind = crate::units::kinds::ObjectKind::Unit;
        item.unit.unit_class = Some(class);
        let (key, unit) = world.units_mut().insert(item, false);
        let mut pl = Box::new(crate::world::Player::new());
        pl.objects.technologies = Some(tree);
        pl.rts.player_id = crate::ids::PlayerId::new(2).unwrap();
        pl.lists = Some(Box::default());
        pl.lists.as_mut().unwrap().pending.push(unit);
        let player = world.register_unplaced_player(pl);
        let mut walk =
            RosterWalk::single(player, Pending(PendingCursor::new(PendingPass::Add { release: true }, false)));
        assert!(walk.advance(&mut world));
        assert!(matches!(walk.grant.take(), Some((_, GrantAction::Enable(id))) if id.raw() == 1025));
        assert_eq!(world.units().holders(key), Some(2));
        // Changing the class during enable must not redirect the restore.
        world.units_mut().get_mut(key).unwrap().unit.unit_class = None;
        world.tech_mut().fields_mut(node).is_available = true;
        assert!(walk.advance(&mut world));
        assert!(matches!(walk.grant.take(), Some((_, GrantAction::Disable(id))) if id.raw() == 1025));
        assert!(walk.advance(&mut world));
        assert!(matches!(walk.current, Some((_, PendingAdded{unit:added,..})) if added==unit));
        assert_eq!(world.player_by_handle(player).unwrap().rts.unit_count, 1);
        assert!(!walk.advance(&mut world));
        assert_eq!(world.units().holders(key), Some(1));
    }

    #[test]
    fn a_final_release_can_append_to_the_pending_queue_before_it_is_cleared() {
        let mut w = World::new();
        let mut pl = Box::new(crate::world::Player::new());
        let [(a, first), (b, last)] =
            [0, 1].map(|_| w.units_mut().insert(Box::new(crate::world::Unit::new(false)), false));
        pl.lists = Some(Box::default());
        pl.lists.as_mut().unwrap().pending.push(first);
        let player = w.register_unplaced_player(pl);
        let action = Pending(PendingCursor::new(PendingPass::Release, false)).advance(&mut w, Some(player));
        let PendingRelease { cursor, release } = action else { panic!("missing final release") };
        assert_eq!(release.unit, Some(first));
        assert_eq!(release.release, super::super::cu_records::Release::Simple);
        w.units_mut().remove(a).unwrap();
        w.units_mut().add_holder(b);
        let pending = &mut w.player_by_handle_mut(player).unwrap().lists.as_mut().unwrap().pending;
        assert_eq!(pending.as_slice(), &[first]);
        pending.push(last);
        assert_eq!(Pending(cursor).advance(&mut w, Some(player)), Done);
        assert_eq!(w.units().holders(b), Some(1));
        assert!(w.player_by_handle(player).unwrap().lists.as_ref().unwrap().pending.is_empty());
    }

    #[test]
    fn only_kill_all_drains_pending_holders_after_group_cleanup() {
        let mut world = World::new();
        let mut pl = Box::new(crate::world::Player::new());
        pl.lists = Some(Box::default());
        pl.group_lists = Some(Default::default());
        let (key, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(false)), false);
        pl.lists.as_mut().unwrap().pending.push(unit);
        let player = world.register_unplaced_player(pl);
        assert!(!RosterWalk::single(player, Next(0)).advance(&mut world));
        let mut walk = RosterWalk::single(player, BeginKills);
        assert!(walk.advance(&mut world));
        let Some((_, PendingRelease { cursor, release })) = walk.current.take() else { panic!("last pending unit") };
        assert_eq!(release.unit, Some(unit));
        world.units_mut().remove(key);
        walk.current = Some((Some(player), Pending(cursor)));
        assert!(!walk.advance(&mut world));
        assert!(world.player_by_handle(player).unwrap().lists.as_ref().unwrap().pending.is_empty());
    }

    #[test]
    fn kill_all_captures_next_before_callback_and_queues_each_unit_once() {
        let mut w = World::new();
        let mut pl = Box::new(crate::world::Player::new());
        pl.lists = Some(Box::default());
        let player = w.register_unplaced_player(pl);
        let [(i, a), (j, b)] = [0, 1].map(|_| {
            let pair = w.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
            let u = w.units_mut().get_mut(pair.0).unwrap();
            u.unit.complex_unit = Some(pair.0);
            u.complex.collision_state = 2;
            pair
        });
        w.player_by_handle_mut(player).unwrap().objects.first_unit = Some(a);
        w.units_mut().get_mut(i).unwrap().rts.next = Some(j);
        let action = BeginKills.advance(&mut w, Some(player));
        assert_eq!(action, Killing { id: i, unit: LifecycleUnit::read(a, w.units().get_by_handle(a)), next: Some(j) });
        assert_eq!(w.units().get(i).unwrap().complex.collision_state, 0);
        assert_eq!(w.units().get(j).unwrap().complex.collision_state, 2);
        // The kill callback unlinks this unit and can already enqueue it.
        w.units_mut().get_mut(i).unwrap().rts.next = None;
        super::super::player_units::queue_kill_in(&mut w, player, a, false);
        let action = action.advance(&mut w, Some(player));
        assert_eq!(action, Killing { id: j, unit: LifecycleUnit::read(b, w.units().get_by_handle(b)), next: None });
        assert_eq!(w.units().get(j).unwrap().complex.collision_state, 0);
        assert!(matches!(action.advance(&mut w,Some(player)),Removing{unit,index:0,..} if unit==a));
        assert_eq!(w.player_by_handle(player).unwrap().lists.as_ref().unwrap().killed, [a, b]);
    }

    #[test]
    fn restore_saved_order_rebuilds_both_directions_and_keeps_unlisted_bucket_members() {
        use crate::world::{game_hooks::GameSession, view_tests::FakeWorld, WorldView};
        let mut w = World::new();
        let mut header = FakeWorld::default();
        let mut staged = Box::new(crate::world::Player::new());
        header.rts.num_players = 2;
        header.rts.players[1] = Some(w.name_player(&mut staged));
        let player = w.register_unplaced_player(staged);
        // Slot one already has an installed player, but the save refers to the staged owner.
        w.set_player(crate::ids::PlayerId::new(1).unwrap(), Box::new(crate::world::Player::new()));
        GameSession::publish(&mut w, WorldView::fixture(&header).fixture_records());
        let [a, b, c] = [1, 2, 129].map(|id| {
            let mut u = Box::new(crate::world::Unit::new(false));
            u.rts.unit_id = id;
            let unit = w.units_mut().insert(u, false).1;
            insert(&mut w, player, unit, SavedUnitId::new(id));
            unit
        });
        assert!(unit_ids(&w, 0).is_empty());
        assert!(restore_order(&mut w, 0, &[129]));
        assert_eq!(unit_ids(&w, 1), [1, 129, 2]);
        assert!(restore_order(&mut w, 1, &[2, 2, 999, 129]));
        assert_eq!(unit_ids(&w, 1), [2, 129, 1]);
        let p = w.player_by_handle(player).unwrap();
        assert_eq!(p.buckets[1].first, Some(c));
        assert_eq!(p.buckets[1].count, 2);
        assert_eq!(p.objects.first_unit, Some(b));
        assert_eq!(p.objects.last_unit, Some(a));
        assert_eq!(w.units().get_by_handle(a).unwrap().rts.previous, w.units().id_of_handle(c));
        assert_eq!(w.units().get_by_handle(b).unwrap().rts.previous, None);
        assert_eq!(w.units().get_by_handle(a).unwrap().rts.next, None);
    }

    #[test]
    fn queue_cleanup_rechecks_length_and_defers_the_count_until_invalidation() {
        let mut w = World::new();
        let mut pl = Box::new(crate::world::Player::new());
        pl.rts.unit_count = 2;
        let p = w.register_unplaced_player(pl);
        let mut record = Box::new(crate::world::Unit::new(true));
        record.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
        record.push_owned_goal_queue(Box::default());
        let (key, unit) = w.units_mut().insert(record, true);
        let mut action = Action::after_removal(&mut w, p, (unit, 4), 0);
        assert_eq!(action, ClearQueue { unit, index: 4, queue: 0 });
        let row = w.units_mut().get_mut(key).unwrap();
        row.push_owned_goal_queue(Box::default());
        row.rts.object_kind = crate::units::kinds::ObjectKind::Unit;
        action = action.advance(&mut w, Some(p));
        assert_eq!(action, ClearQueue { unit, index: 4, queue: 1 });
        assert_eq!(w.player_by_handle(p).unwrap().rts.unit_count, 2);
        action = action.advance(&mut w, Some(p));
        let simple = LifecycleUnit::read(unit, None);
        assert_eq!(action, Release { unit: simple, index: 5 });
        assert_eq!(w.player_by_handle(p).unwrap().rts.unit_count, 1);
        // A simple object at the beginning skips even populated queues.
        assert_eq!(Action::after_removal(&mut w, p, (unit, 5), 0), Release { unit: simple, index: 6 });
    }

    #[test]
    fn loaded_units_have_numbers_of_their_own_below_their_players_counters() {
        // Gaia's and player 1's units; the counters are 5 and 3
        let fit = |numbers: [&[u32]; 2], counters: [u32; 2]| {
            let mut w = World::new();
            let players = [0, 1].map(|index: usize| {
                let mut pl = Box::new(crate::world::Player::new());
                pl.rts.player_id = crate::ids::PlayerId::from_index(index).unwrap();
                pl.rts.next_unique_id = counters[index];
                pl.lists = Some(Box::default());
                w.register_unplaced_player(pl)
            });
            for (player, numbers) in players.into_iter().zip(numbers) {
                for &id in numbers {
                    let mut record = Box::new(crate::world::unit::Unit::new(false));
                    record.rts.object_kind = crate::units::kinds::ObjectKind::Unit;
                    record.rts.unit_id = id;
                    let unit = w.units_mut().insert(record, false).1;
                    RosterWalk::single(player, Register { unit, keep_id: true }).advance(&mut w);
                }
            }
            crate::units::player_units::loaded_numbers_fit(&w, &players)
        };
        assert!(fit([&[4, 1], &[0x100_0002, 0x100_0000]], [5, 3]));
        assert!(fit([&[], &[]], [0, 0x7f_ffff]));
        // a unit that came from another player, or from one who is not in the file
        assert!(fit([&[0x100_0001], &[4, 0x700_0009]], [5, 3]));
        for (gaia, one) in [(&[5][..], &[][..]), (&[], &[0x100_0003]), (&[0x100_0003], &[]), (&[4], &[4])] {
            assert!(!fit([gaia, one], [5, 3]), "{gaia:x?} {one:x?}");
        }
        assert!(!fit([&[], &[]], [5, 1 << 23]));
    }

    #[test]
    fn a_loaded_unit_that_is_nowhere_does_not_fit() {
        let fit = |axis: usize, value: f32| {
            let mut w = World::new();
            let mut pl = Box::new(crate::world::Player::new());
            pl.lists = Some(Box::default());
            let player = w.register_unplaced_player(pl);
            let mut record = Box::new(crate::world::unit::Unit::new(false));
            record.rts.object_kind = crate::units::kinds::ObjectKind::Unit;
            record.physical_model.location.m[axis][3] = value;
            let unit = w.units_mut().insert(record, false).1;
            RosterWalk::single(player, Register { unit, keep_id: false }).advance(&mut w);
            crate::units::player_units::loaded_places_fit(&w, &[player])
        };
        for axis in 0..3 {
            assert!([0., 200., -40.5].iter().all(|&value| fit(axis, value)), "{axis}");
            assert!([f32::NAN, f32::INFINITY, 1e30, -1e6].iter().all(|&value| !fit(axis, value)), "{axis}");
        }
    }

    #[test]
    fn ids_buckets_and_the_owner_list() {
        let mut w = World::new();
        let mut pl = Box::new(crate::world::Player::new());
        pl.rts.player_id = crate::ids::PlayerId::new(2).unwrap();
        pl.rts.next_unique_id = 0x7f;
        pl.lists = Some(Box::default());
        let p = w.register_unplaced_player(pl);
        let [a, b, c] =
            [0, 1, 2].map(|_| w.units_mut().insert(Box::new(crate::world::unit::Unit::new(false)), false).1);
        w.units_mut().get_by_handle_mut(c).unwrap().rts.unit_id = 0x0200_00ff;
        let class = crate::ids::ClassId::new(5);
        let mut cls = crate::world::unit_class::UnitClass::new();
        cls.fields.weight = 7;
        w.unit_classes_mut().insert(class, cls);
        for (unit, id) in [(a, 0x0200_007f), (b, 0x0200_0080), (c, 0x0200_00ff)] {
            let key = w.units().id_of_handle(unit).unwrap();
            let holders = w.units().holders(key).unwrap();
            let record = w.units_mut().get_mut(key).unwrap();
            record.rts.object_kind = crate::units::kinds::ObjectKind::Unit;
            record.unit.unit_class = Some(class);
            assert!(!RosterWalk::single(p, Register { unit, keep_id: unit == c }).advance(&mut w));
            assert_eq!(w.units().holders(key), Some(holders + 1));
            assert_eq!(w.unit_store.object_of(id), Some(unit));
            assert!(w.units().get_by_handle(unit).unwrap().rts.in_unit_store);
            assert_eq!(w.unit_ids.resolve(id, crate::units::ffi::UnitLookup::Live), Some(unit));
        }
        let pl = w.player_by_handle_mut(p).unwrap();
        assert_eq!(pl.saved.population_count, 21);
        assert_eq!(pl.rts.next_unique_id, 0x81);
        assert_eq!(pl.rts.unit_count, 3);
        assert_eq!(pl.objects.last_unit, Some(b));
        assert_eq!((pl.buckets[0x7f].first, pl.buckets[0x7f].count), (Some(a), 2));
        pl.lists.as_mut().unwrap().killed.push(c);
        let next = |w: &World, handle| w.units().key_of_opt(w.units().get_by_handle(handle).unwrap().rts.next);
        assert_eq!(next(&w, a), Some(c));
        assert_eq!(next(&w, c), Some(b));
        let mut action = Next(0);
        for (index, unit, id) in [(0, c, 0x0200_00ff), (1, a, 0x0200_007f)] {
            action = action.advance(&mut w, Some(p));
            assert_eq!(action, Removing { unit, id: SavedUnitId::new(id), index, sight: false });
            action = action.advance(&mut w, Some(p));
            assert_eq!(w.unit_store.object_of(id), None);
            assert!(!w.units().get_by_handle(unit).unwrap().rts.in_unit_store);
            assert_eq!(w.player_by_handle(p).unwrap().rts.unit_count, 2 - index as u32);
            assert_eq!(
                action,
                Release { unit: LifecycleUnit::read(unit, w.units().get_by_handle(unit)), index: index + 1 }
            );
            if index == 0 {
                assert_eq!(next(&w, a), Some(b));
                // An additional kill from a callback must join this pass.
                w.player_by_handle_mut(p).unwrap().lists.as_mut().unwrap().killed.push(a);
            }
        }
        assert_eq!(action.advance(&mut w, Some(p)), RemovalsDone);
        for removed in [a, c] {
            assert_eq!(w.units().holders(w.units().id_of_handle(removed).unwrap()), Some(1));
        }
        assert_eq!(RemovalsDone.advance(&mut w, Some(p)), Done);
        let pl = w.player_by_handle(p).unwrap();
        assert!(pl.lists.as_ref().unwrap().killed.is_empty());
        assert_eq!(pl.rts.unit_count, 1);
        assert_eq!(pl.objects.first_unit, Some(b));
        assert_eq!(pl.buckets[0x7f].first, None);
        assert_eq!(w.units().get_by_handle(b).unwrap().rts.previous, None);
    }
    #[test]
    fn sight_can_change_the_unit_id_before_registration() {
        let mut w = World::new();
        let mut owner = Box::new(crate::world::Player::new());
        owner.rts.player_id = crate::ids::PlayerId::new(2).unwrap();
        owner.rts.next_unique_id = 7;
        let player = w.register_unplaced_player(owner);
        let (id, unit) = w.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
        let u = w.units_mut().get_mut(id).unwrap();
        u.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
        u.unit.complex_unit = Some(id);
        u.rts.tile_node = Some(id);
        let next = Register { unit, keep_id: false }.advance(&mut w, Some(player));
        assert_eq!(next, SightOn { unit, complex: Some(id) });
        assert_eq!(w.units().get(id).unwrap().rts.unit_id, 0x0200_0007);
        assert_eq!(w.player_by_handle(player).unwrap().rts.unit_count, 0);
        // The callback runs here with the arena unlocked.
        let class = crate::ids::ClassId::new(4);
        w.unit_classes_mut().insert(class, crate::world::UnitClass::new());
        let u = w.units_mut().get_mut(id).unwrap();
        u.unit.unit_class = Some(class);
        u.rts.tile_xy.get_or_insert_default()[0] = 4;
        u.rts.unit_id = 0x0200_0009;
        assert!(!RosterWalk::single(player, next).advance(&mut w));
        assert_eq!(crate::app::active_ffi::active_list_in(&w, crate::app::active::StepList::Activate), [0x0200_0009]);
        assert_eq!(w.unit_store.object_of(0x0200_0009), Some(unit));
        assert_eq!(w.unit_store.object_of(0x0200_0007), None);
        assert_eq!(w.player_by_handle(player).unwrap().rts.unit_count, 1);
    }

    #[test]
    fn invalidation_queues_deactivation_only_once_across_a_warning() {
        let mut world = World::new();
        let (id, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
        let class = crate::ids::ClassId::new(1);
        world.unit_classes_mut().insert(class, crate::world::UnitClass::new());
        let u = world.units_mut().get_mut(id).unwrap();
        u.unit.unit_class = Some(class);
        u.rts.unit_id = u32::MAX;
        u.unit.complex_unit = Some(id);
        u.unit.hit_points = 5;
        u.rts.is_valid = false;
        let warning = Invalidate(unit).advance(&mut world, None);
        assert_eq!(warning, InvalidUnit(unit));
        assert_eq!(world.units().get(id).unwrap().unit.hit_points, 0);
        let pending =
            |world: &mut World| crate::app::active::Lists::InWorld(&std::cell::RefCell::new(world)).take_unborn();
        assert_eq!(pending(&mut world), crate::ids::UnitHandle::list(vec![unit.raw_u64()]));
        assert_eq!(warning.advance(&mut world, None), Done);
        assert!(pending(&mut world).is_empty());
    }

    #[test]
    fn invalidate_detaches_the_tile_chain_in_place() {
        let mut w = World::new();
        let (id, unit) = w.units_mut().insert(Box::new(crate::world::unit::Unit::new(false)), false);
        let rts = &mut w.units_mut().get_mut(id).unwrap().rts;
        rts.is_valid = true;
        rts.tile_node = Some(id);
        use crate::units::placement::{first_in, Change};
        w.units_mut().get_mut(id).unwrap().tile_node = Some(Default::default());
        Change::Link(crate::world::unit::Before::Head).apply_in(&mut w, Some(unit));
        assert_eq!(first_in(w.units()), Some(unit));
        assert_eq!(Invalidate(unit).advance(&mut w, None), Done);
        assert_eq!(first_in(w.units()), None);
        assert!(!w.units().get(id).unwrap().rts.is_valid);
    }
}

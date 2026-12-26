//! Units that wait to be placed or removed.

use super::*;

pub(super) fn pending_at(player: &crate::world::Player, index: usize) -> Option<UnitHandle> {
    player.lists.as_deref()?.pending.get(index).copied()
}

/// The pending unit at `index`, which moves behind it.
pub(in crate::units) fn next_pending(player: &crate::world::Player, index: &mut usize) -> Option<UnitHandle> {
    let unit = pending_at(player, *index)?;
    *index += 1;
    Some(unit)
}

pub fn pending_unit(world: &crate::World, player: PlayerHandle, index: usize) -> Option<UnitHandle> {
    UnitQuery::Pending { player: Some(player), index }.resolve(world)
}

/// Loading a unit's media may have replaced or removed it. Queue the
/// entry currently at that index, without holding a borrow over the load.
pub struct EditorPending {
    pub player: PlayerHandle,
    pub index: usize,
}

impl EditorPending {
    pub fn queue_in(self, w: &mut crate::World) {
        if let Some(unit) = pending_unit(w, self.player, self.index) {
            super::super::placement::Change::Queue(None).apply_in(w, Some(unit));
        }
    }
}

/// Resume after the previous slot owner has been released. New players
/// inherit the scenario epochs unless their tree came from a save.
/// Replacements keep their existing range and pass no scenario epochs.
pub struct PlayerStartup {
    pub(super) tree: crate::tech::nodes::BoundTree,
    pub(super) epochs: Option<(i32, i32)>,
    pub(super) pending: PendingPlacements,
    after_effects: Option<UnitHandle>,
}

impl PlayerStartup {
    pub fn new(player: PlayerHandle, tree: crate::tech::nodes::BoundTree, epochs: Option<(i32, i32)>) -> Self {
        Self { tree, epochs, pending: PendingPlacements::new(player), after_effects: None }
    }

    /// Run area effects for the returned unit before resuming. Those
    /// callbacks can append pending units or change the player's epoch.
    pub fn resume_in(&mut self, world: &mut crate::World, map: Option<MapHandle>, effects: bool) -> Option<UnitHandle> {
        if let Some((start, end)) = self.epochs.take() {
            self.tree.initialize_range(world, start, end);
        }
        if let Some(unit) = self.after_effects.take() {
            super::super::placement::queue_in(world, Some(unit), None);
        }
        self.after_effects = self.pending.queue_in(world, map, effects);
        self.after_effects
    }

    /// Replay research after pending units, map restrictions and fog.
    pub fn apply_saved(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        loading_saved_game: bool,
        sim_world: &mut crate::World,
    ) {
        self.tree.walk_in(owner).apply_saved_state(loading_saved_game, true, sim_world);
    }
}

/// Each placement can append to the player's list. Keep only its owner
/// and position between callbacks, never the list or a world borrow.
pub struct PendingPlacements {
    pub(super) player: PlayerHandle,
    pub(super) index: usize,
}

#[derive(Debug, PartialEq)]
pub(super) struct PendingPlacement {
    pub(super) unit: UnitHandle,
    pub(super) linked: bool,
}

impl PendingPlacements {
    pub fn new(player: PlayerHandle) -> Self {
        Self { player, index: 0 }
    }

    /// Update tiles on the supplied map and retain each queued unit. Stop
    /// before queuing any linked unit that needs area effects. The caller
    /// runs those effects and queues that unit before resuming the walk.
    pub fn queue_in(&mut self, w: &mut crate::World, map: Option<MapHandle>, effects: bool) -> Option<UnitHandle> {
        while let Some(next) = self.next_in(w, map) {
            if effects && next.linked {
                return Some(next.unit);
            }
            super::super::placement::Change::Queue(None).apply_in(w, Some(next.unit));
        }
        None
    }

    pub(super) fn next_in(&mut self, w: &mut crate::World, map: Option<MapHandle>) -> Option<PendingPlacement> {
        let player = w.player_by_handle(self.player).filter(|p| p.lists.is_some()).expect("live player for mLists");
        let unit = next_pending(player, &mut self.index)?;
        let linked = update_tile_in(w, unit, map);
        Some(PendingPlacement { unit, linked })
    }
}

/// Terrain projection, tile coordinates, and the tile link belong to the
/// same map. The camera object never needs the editor's scratch registers.
pub(super) struct CameraPlacement {
    pub(super) unit: UnitHandle,
    pub(super) map: Option<MapHandle>,
    pub(super) point: ee_base::math::types::Ge3DPoint,
}

impl CameraPlacement {
    pub(super) fn place(self, w: &mut crate::World) {
        let tile = w.map_by_handle(self.map).expect("editor map").terrain.closest_tile_to_point(self.point);
        let fields = &mut w.units_mut().get_by_handle_mut(self.unit).expect("editor camera").rts;
        fields.tile_xy = Some(tile.into());
        update_tile_in(w, self.unit, self.map);
    }
}

#[cfg(not(test))]
pub fn place_editor_camera(
    world: &mut crate::World,
    unit: UnitHandle,
    map: Option<MapHandle>,
    point: ee_base::math::types::Ge3DPoint,
) {
    CameraPlacement { unit, map, point }.place(world);
}

pub(in crate::units) fn update_tile_in(w: &mut crate::World, unit: UnitHandle, map: Option<MapHandle>) -> bool {
    let map = w.map_by_handle(map);
    let at = w.units().get_by_handle(unit).expect("live unit").rts.tile_xy;
    // A unit beside the map is off it.
    let found = at.filter(|&[x, y]| map.and_then(|m| m.tile(i64::from(x as u32), i64::from(y as u32))).is_some());
    let fields = &mut w.units_mut().get_by_handle_mut(unit).expect("live unit").rts;
    fields.tile = found.map(|[x, y]| crate::ids::TilePos::new(x as u16, y as u16));
    fields.tile_xy = found;
    fields.tile_node.is_some()
}

/// KillUnit records every forced kill and queues an ordinary kill once. Resolve
/// both records in one world so deletion cannot leave an orphan queue entry.
#[cfg(not(test))]
pub fn kill_unit(
    owner: &dyn crate::world::game_hooks::GameWorld,
    player: impl Into<Roster>,
    unit: UnitHandle,
    force: bool,
    sim_world: &mut crate::World,
) {
    RosterEdit::Kill(force).run(owner, player, unit, sim_world);
}

pub(crate) fn queue_kill_in(
    world: &mut crate::World,
    player: impl Into<Roster>,
    unit: UnitHandle,
    force: bool,
) -> Option<()> {
    let key = world.units().id_of_handle(unit)?;
    queue_kill_key(world, player, key, force)
}

pub(in crate::units) fn queue_kill_key(
    world: &mut crate::World,
    player: impl Into<Roster>,
    key: crate::ids::UnitId,
    force: bool,
) -> Option<()> {
    let player = player.into().resolve_key(world);
    world.player_by_handle(player)?.lists.as_deref()?;
    let unit = world.units_mut().get_mut(key)?;
    if !unit.rts.is_queued_for_delete || force {
        unit.rts.is_queued_for_delete = true;
        let handle = unit.key()?;
        world.player_by_handle_mut(player)?.lists.as_deref_mut()?.killed.push(handle);
    }
    Some(())
}

/// Kill callbacks may change the live list. The reverse walk keeps its
/// original upper bound and only releases a unit after queueing deletion.
pub(in crate::units) struct StrandedCleanup {
    pub(super) player: PlayerHandle,
    pub(super) walk: super::super::player_body::ListWalk,
    pub(super) killed: Option<UnitHandle>,
}

pub(in crate::units) enum StrandedAction {
    Kill(super::super::unit_calls::LifecycleUnit),
    Release(super::super::cu_records::FinalRelease),
}

impl StrandedCleanup {
    pub(in crate::units) fn new(player: PlayerHandle) -> Self {
        Self { player, walk: super::super::player_body::ListWalk::Backward(None), killed: None }
    }

    pub(in crate::units) fn advance(&mut self, world: &mut crate::World) -> Option<StrandedAction> {
        if let Some(unit) = self.killed.take() {
            queue_kill_in(world, self.player, unit, false);
            if let Some(last) = super::super::cu_records::FinalRelease::take(world, Some(unit)) {
                return Some(StrandedAction::Release(last));
            }
        }
        let lists = world
            .player_by_handle_mut(self.player)
            .and_then(|p| p.lists.as_deref_mut())
            .expect("live player for mLists");
        if let Some(unit) = self.walk.next(&lists.stranded) {
            self.killed = Some(unit);
            let unit = super::super::unit_calls::LifecycleUnit::read(unit, world.units().get_by_handle(unit));
            return Some(StrandedAction::Kill(unit));
        }
        // The individual releases above already consumed the list's holders.
        lists.stranded.clear();
        None
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::units) enum PendingPass {
    Add { release: bool },
    Release,
}

/// No list borrow crosses a sight, placement, or final-release callback.
/// Additions made during either pass participate in that pass.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::units) struct PendingCursor {
    pub(super) pass: PendingPass,
    pub(super) index: usize,
    pub(in crate::units) keep_id: bool,
    paid_site: Option<UnitHandle>,
}

impl PendingCursor {
    pub(in crate::units) fn new(pass: PendingPass, keep_id: bool) -> Self {
        Self { pass, index: 0, keep_id, paid_site: None }
    }
    pub(in crate::units) fn construction(paid_site: Option<UnitHandle>) -> Self {
        Self { paid_site, ..Self::new(PendingPass::Add { release: true }, false) }
    }
    pub(in crate::units) fn next(
        &mut self,
        world: &mut crate::World,
        player: PlayerHandle,
    ) -> Option<(PendingPass, UnitHandle)> {
        // Payment may move or replace the complex unit. Resolve it after
        // payment, once, before any registration or sight callback.
        if let Some(unit) = self.paid_site.take() {
            super::super::step::UnitStep::for_tick(world, unit).pay_placed_site();
        }
        let pl = world.player_by_handle_mut(player)?;
        loop {
            if self.index == 0 {
                if let Some(groups) = pl.group_lists.as_mut() {
                    match self.pass {
                        PendingPass::Add { .. } => groups.start_pending(),
                        PendingPass::Release => groups.pending.clear(),
                    }
                }
            }
            if let Some(unit) = next_pending(pl, &mut self.index) {
                return Some((self.pass, unit));
            }
            match self.pass {
                PendingPass::Add { release: true } => {
                    self.pass = PendingPass::Release;
                    self.index = 0;
                }
                PendingPass::Add { release: false } => return None,
                PendingPass::Release => {
                    if let Some(lists) = pl.lists.as_deref_mut() {
                        lists.pending.clear();
                    }
                    return None;
                }
            }
        }
    }
}

#[cfg(not(test))]
pub fn add_pending_units(
    owner: &dyn crate::world::game_hooks::GameWorld,
    player: PlayerHandle,
    keep_id: bool,
    release: bool,
    sim_world: &mut crate::World,
) {
    super::super::player_roster::pending_units(
        owner,
        player,
        PendingCursor::new(PendingPass::Add { release }, keep_id),
        sim_world,
    );
}

#[cfg(not(test))]
pub fn release_pending_units(
    owner: &dyn crate::world::game_hooks::GameWorld,
    player: PlayerHandle,
    sim_world: &mut crate::World,
) {
    super::super::player_roster::pending_units(
        owner,
        player,
        PendingCursor::new(PendingPass::Release, false),
        sim_world,
    );
}

/// RTSPlayer::GetChecksum writes the name before the two fixed tags.
pub(in crate::units) fn checksum(pl: &crate::world::Player, out: &mut ee_base::error::checksum::ErrorChecksum) {
    let fields = &pl.rts;
    let value = u32::from(fields.player_id.raw())
        .wrapping_mul(10)
        .wrapping_add(fields.unit_count)
        .wrapping_add(fields.next_unique_id);
    let name = &pl.names.name;
    out.add_wide((!name.is_null()).then(|| name.bytes()), name.checksum());
    out.add(b"RTSPlayer-HashChecksum", 0);
    out.add(b"RTSPlayer", value);
}

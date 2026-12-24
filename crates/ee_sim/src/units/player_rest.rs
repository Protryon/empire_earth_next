//! More of `EEPlayer`'s bodies (the world lane, round 2: were EEPlayer.cpp's): `GetNearestArea`, `GetChecksum`,
//! `GetHerdsOfType`, `RegisterTowns`/`RegisterHerds`, `UnitRemoved`, `RemoveAlly`, `RemovePatrolGroup`,
//! `FinishUnitsLoad`, `UnitGoalDone`, `RefreshTownGroups`, the wonders'
//! timers, `SetAllResources`, `UpdateAirTraffic`, `RemovingUnit`, `SetGameResult` and `AdoptTownPatrol`.
//! [`RestHost`] separates the ordered player operations from their live records and game services.

#![allow(clippy::unnecessary_cast)] // c_long and c_ulong are 32 bits on Windows, 64 on LP64

use crate::ids::FamilyId;
use crate::ids::{PlayerHandle, TownHandle, UnitHandle, UnitHandleKey};
use crate::unit_ids::EEUnitActionID;
use crate::unit_ids::EEUnitCategory;
use ee_data::known;

use ee_base::error::checksum::ErrorChecksum;
use ee_base::fs::spec::MemoryFile;

/// Placement callbacks can
/// replace the building, so the ring must keep the original dimensions.
struct Footprint {
    x: i32,
    y: i32,
    size: i32,
}

#[derive(Clone, Copy)]
enum FootprintTarget {
    Waypoint([f32; 3]),
    Ring { tile: [i32; 2], valid: bool },
}

impl FootprintTarget {
    fn point(self, z: f32, mesh: impl FnOnce(f32, f32) -> f32) -> [f32; 3] {
        match self {
            Self::Waypoint(point) => point,
            Self::Ring { tile: [x, y], valid } => {
                let (x, y) = (x as f32 + 0.5, y as f32 + 0.5);
                [x, y, if valid { mesh(x, y) } else { z }]
            }
        }
    }
}

trait FootprintRecords {
    fn advance_outside(&mut self, unit: UnitHandle, bounds: [f32; 4]) -> Option<[f32; 3]>;
    /// No result for an occupied or impassable tile. A valid mesh supplies the height.
    fn free_tile(&mut self, unit: UnitHandle, tile: (i32, i32)) -> Option<bool>;
    /// The building tile and extent, unless its class needs no footprint clearance.
    fn footprint(&mut self, building: UnitHandle) -> Option<Footprint>;
    /// Resolve the complex unit and check its movement class together. Exclude the building itself.
    fn movable_complex(&mut self, u: Option<UnitHandle>, building: UnitHandle) -> Option<UnitHandle>;
    /// the unit utilities (uu_ffi.rs, with their captures' notes): `EEUnitsInRectangle` into the vector `units`,
    /// `EEBlockRing(0, ..)` into the vector `tiles`, `EECanStandOn`
    fn units_in_rectangle(&mut self, bounds: [f32; 4], units: &mut Vec<UnitHandle>);
    fn block_ring(&mut self, footprint: &Footprint, tiles: &mut Vec<[i32; 2]>);
}

pub trait TownSearch {
    fn continent_id(&mut self, x: i32, y: i32) -> u16;
    fn nearest_town(&mut self, player: PlayerHandle, point: (i32, i32), continent: Option<u16>) -> Option<TownHandle>;
}

/// Test runs may keep the idle local player in the game. Only a world
/// edit can change the policy or count an attempted defeat.
#[derive(Debug, Default)]
pub struct DefeatGuard {
    enabled: bool,
    /// EE-SIM can put a computer in the local seat. The match then ends
    /// by the normal victory rules even when no human is playing.
    pub computer_match: bool,
    hits: i32,
    report: std::sync::Weak<std::sync::atomic::AtomicI32>,
}

/// An EE-SIM timeout report must not wait on the simulation thread.
/// The mirror is output only and never consulted for gameplay.
#[derive(Debug, Default)]
pub struct DefeatReport(std::sync::Arc<std::sync::atomic::AtomicI32>);

impl DefeatReport {
    pub fn hits(&self) -> i32 {
        self.0.load(std::sync::atomic::Ordering::Relaxed)
    }
}

impl DefeatGuard {
    pub fn configure(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    pub fn begin_report(&mut self, report: &DefeatReport) {
        self.hits = 0;
        self.computer_match = false;
        self.report = std::sync::Arc::downgrade(&report.0);
        self.publish();
    }

    fn publish(&self) {
        if let Some(counter) = self.report.upgrade() {
            counter.store(self.hits, std::sync::atomic::Ordering::Relaxed);
        }
    }

    pub fn hits(&self) -> i32 {
        self.hits
    }

    pub fn prevent_local_defeat(&mut self) -> bool {
        if !self.enabled {
            return false;
        }
        self.hits = self.hits.wrapping_add(1);
        self.publish();
        true
    }
}

pub trait RestHost {
    fn kill_herd_unit(&mut self, unit: UnitHandle, killed: bool, sim_world: &mut crate::World);
}

/// `GetNearestArea(tile, same continent)`: the town nearest to the tile (the last of equals in the towns' order,
/// walked from the end).
pub fn nearest_area<H: TownSearch + ?Sized>(
    h: &mut H,
    p: PlayerHandle,
    x: i32,
    y: i32,
    same: bool,
) -> Option<TownHandle> {
    let continent = h.continent_id(x, y);
    h.nearest_town(p, (x, y), same.then_some(continent))
}

fn closest_in_order(
    (x, y): (i32, i32),
    towns: &[Option<TownHandle>],
    mut tile: impl FnMut(TownHandle) -> Option<(i32, i32)>,
) -> Option<TownHandle> {
    let mut best: i32 = 0;
    let mut area = None;
    for &town in towns.iter().rev().flatten() {
        let Some((cx, cy)) = tile(town) else { continue };
        let (dy, dx) = (cy.wrapping_sub(y), cx.wrapping_sub(x));
        let distance = dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy));
        if area.is_none() || distance < best {
            best = distance;
            area = Some(town);
        }
    }
    area
}

/// Borrow the list and all of its town records together. The continent
/// manager has already answered the map query before this read starts.
struct NearestTown {
    point: (i32, i32),
    continent: Option<u16>,
}
impl crate::units::player::PlayerQuery for NearestTown {
    type Output = Option<TownHandle>;
    fn read(self, world: &crate::World, player: Option<crate::ids::PlayerHandle>) -> Option<TownHandle> {
        let lists = world.player_by_handle(player).and_then(|p| p.lists.as_deref()).expect("live player for mLists");
        let (x, y) = self.point;
        let point = ee_base::sparse::TilePoint { x, y };
        closest_in_order(self.point, &lists.towns, |town| {
            crate::astar::cm_io::closest_town_tile(world, Some(town), point, self.continent).map(|p| (p.x, p.y))
        })
    }
}

/// The RTS entries precede verification of missing technologies. Keep only
/// the calculated values across that boundary, never a player or output borrow.
#[must_use]
pub struct PlayerChecksum {
    tree: crate::tech::nodes::TreeChecksum,
    sum: u32,
}

impl PlayerChecksum {
    /// Verification may report an error to the game. Call after releasing the World.
    pub fn verified(self) -> [(&'static [u8], u32); 2] {
        [(b"EETechTree", self.tree.verified()), (b"EEPlayer", self.sum)]
    }
}

/// A staged player owns its saved numbers before it has a slot. The RTS
/// header and tree only participate once the player has been installed.
pub fn checksum(world: &crate::World, player: PlayerHandle, out: &mut ErrorChecksum) -> PlayerChecksum {
    let installed = world.player_id_of_addr(player).and_then(|id| world.player(id));
    if let Some(pl) = installed {
        super::player_units::checksum(pl, out);
    }
    let saved = &world.player_by_handle(player).expect("checksum player").saved;
    let sum = saved.resource_caps.iter().fold(0_u32, |sum, &amount| sum.wrapping_add(amount as u32));
    let tree = installed
        .and_then(|pl| pl.objects.technologies)
        .map(|tree| world.tech().tree_checksum(tree))
        .unwrap_or_default();
    PlayerChecksum { tree, sum: sum.wrapping_add(saved.population_count as u32) }
}

/// Remove the first matching ally for each player retained by the load.
pub fn remove_ally(world: &mut crate::World, players: &[PlayerHandle], other: PlayerHandle) {
    for &player in players {
        let lists = world.player_by_handle_mut(player).and_then(|p| p.lists.as_deref_mut()).expect("live player lists");
        super::player_lists::remove_first(&mut lists.allies, other);
    }
}

/// Finish the player's roster in list order after a save has loaded. A save up to version 0.200 did not say which
/// buildings are foundations: `legacy` finds them.
pub fn finish_units(world: &mut crate::World, player: PlayerHandle, version: (u32, u32)) {
    use super::dop_records::{RecordEdit, RecordUpdate};
    let legacy = matches!(version, (0, 0..=200));
    let mut previous = None;
    while let Some(unit) = super::player_units::next_unit_in(world, player, previous) {
        let Some(row) = world.units().get_by_handle(unit) else { return };
        if row.rts.object_kind.is_complex() {
            RecordEdit::FinishFractions { legacy }.apply(world, unit);
        }
        super::step::UnitStep::for_tick(world, unit).finish_load();
        previous = Some(unit);
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum GoalFinish {
    Computer(crate::ids::PlayerHandle),
    Done,
    Leave(crate::ids::GroupId),
}

/// Resolve the controller before changing any plain-player detach flags.
/// Group and transport callbacks run after the unit step releases the world.
impl super::step::UnitStep<'_> {
    pub(super) fn finish_goal(&mut self) -> GoalFinish {
        let Some(id) = self.key else { return GoalFinish::Done };
        let player = self.world.units().get(id).and_then(|u| u.rts.player);
        if let Some(owner) = player.and_then(|id| self.world.player(id)).filter(|p| p.is_computer()) {
            return GoalFinish::Computer(owner.handle());
        }
        let Some(u) = self.world.units_mut().get_mut(id) else { return GoalFinish::Done };
        u.complex.is_detached_from_ai = false;
        if u.owned_goal_queue(0).is_some_and(|q| q.len() > 1) || !u.complex.citizen_build_queue.is_empty() {
            return GoalFinish::Done;
        }
        u.complex.active_group.map_or(GoalFinish::Done, GoalFinish::Leave)
    }
}

#[cfg(not(test))]
impl super::step::UnitStep<'_> {
    pub(super) fn advance_goal(
        mut self,
        computer: &mut Option<crate::cp::player_game::GoalDone>,
    ) -> Option<crate::cp::player_game::GoalCallback> {
        if computer.is_none() {
            match self.finish_goal() {
                GoalFinish::Done => return None,
                GoalFinish::Leave(group) => return Some(crate::cp::player_game::GoalCallback::Leave(group)),
                GoalFinish::Computer(player) => {
                    *computer = Some(crate::cp::player_game::GoalDone::start(&self, player))
                }
            }
        }
        computer.as_mut()?.advance(self.world)
    }
}

/// Re-read each slot after the preceding town's refresh callback. During
/// live-state repair a free route on the hull can replace the refresh.
pub(super) fn town_needing_refresh(
    world: &mut crate::World,
    player: PlayerHandle,
    index: usize,
    adopt: bool,
) -> Option<TownHandle> {
    let lists = world.player_by_handle(player)?.lists.as_deref()?;
    let town = (*lists.towns.get(index)?)?;
    if world.towns().get(town).and_then(|t| t.town.patrol_group).is_some() {
        return None;
    }
    if !adopt {
        return Some(town);
    }
    let Some(record) = world.towns().get(town) else { return Some(town) };
    let hull = record.area.area.hull_points();
    let candidate = lists.patrols.iter().copied().find(|&group| {
        let Some(route) = world.patrol_groups().get(group) else { return false };
        if !route.is_town_patrol()
            || lists
                .towns
                .iter()
                .flatten()
                .filter_map(|&t| world.towns().get(t)?.town.patrol_group)
                .any(|id| id == group)
        {
            return false;
        }
        route.points().iter().any(|&unit| {
            let tile = world.units().get_by_handle(unit).map_or((0, 0), |u| u.rts.tile_or_far().into());
            hull.iter().any(|p| (p.x, p.y) == tile)
        })
    });
    let Some(group) = candidate else { return Some(town) };
    world.towns_mut().get_mut(town).expect("live town").town.patrol_group = Some(group);
    world.patrol_groups_mut().get_mut(group).expect("live town patrol").retain();
    None
}

/// Normal refresh skips computer players, but save repair must visit their
/// towns too. Both use the initial length and reread each slot after callbacks.
#[derive(Clone, Copy)]
pub enum TownRefresh {
    Normal,
    Assigned,
    Repair { adopt: bool },
}

/// The initial list length is fixed, but each slot and town generation
/// must be read after the previous route's unit callbacks.
#[derive(Default)]
pub struct PatrolScan {
    pub(super) remaining: Option<usize>,
    pending: Option<(crate::ids::AreaId, crate::ids::PatrolGroupId)>,
}

impl PatrolScan {
    pub(crate) fn advance(
        &mut self,
        world: &mut crate::World,
        player: PlayerHandle,
        mode: TownRefresh,
    ) -> Option<crate::cp::town_world::PatrolPoints> {
        if let Some((town, group)) = self.pending.take() {
            world.towns_mut().assign_patrol(town, group);
        }
        while let Some(town) = mode.next(world, player, &mut self.remaining) {
            if let Some((id, route)) = crate::cp::town_world::PatrolPoints::plan(world, town) {
                self.pending = Some((id, route.group()));
                return Some(route);
            }
        }
        None
    }
}

impl TownRefresh {
    pub(super) fn next(
        self,
        world: &mut crate::World,
        player: PlayerHandle,
        remaining: &mut Option<usize>,
    ) -> Option<TownHandle> {
        if remaining.is_none() {
            let pl = world.player_by_handle(player)?;
            if matches!(self, Self::Normal) && pl.kind.kind == super::player_kind::EeUnitsPlayerKindTag::Computer {
                return None;
            }
            *remaining = Some(pl.lists.as_deref().expect("live player for mLists").towns.len());
        }
        let adopt = matches!(self, Self::Repair { adopt: true });
        let cursor = remaining.as_mut()?;
        while *cursor != 0 {
            *cursor -= 1;
            if let Some(town) = town_needing_refresh(world, player, *cursor, adopt) {
                return Some(town);
            }
        }
        None
    }
}

#[derive(Clone, Copy)]
pub enum WonderChange {
    Restart { other: PlayerHandle },
    Delay(i32),
}

impl WonderChange {
    pub(crate) fn update(self, world: &mut crate::World, player: PlayerHandle) {
        match self {
            Self::Restart { other } => {
                let time = world.game_time_ms();
                for handle in [other, player] {
                    Self::apply(world, handle, |_| time);
                }
            }
            Self::Delay(amount) => Self::apply(world, player, |start| start.wrapping_add(amount as u32)),
        }
    }
    fn apply(world: &mut crate::World, player: PlayerHandle, change: impl Fn(u32) -> u32) {
        let Some(lists) = world.player_by_handle(player).and_then(|p| p.lists.as_deref()) else { return };
        for unit in lists.wonders.clone() {
            if let Some(wonder) = world.units_mut().get_by_handle_mut(unit) {
                let start = &mut wonder.complex.cloaked;
                *start = change(*start);
            }
        }
    }
}

/// `SetAllResources(value)`: resources 2..6.
pub fn set_all_resources(world: &mut crate::World, player: PlayerHandle, value: i32) {
    world.player_by_handle_mut(player).expect("resource owner").saved.resource_caps[2..7].fill(value);
}

/// Silent results are stored immediately. Keep an owned name across
/// chat delivery and resolve the player's allocation again for the write.
pub struct GameResult {
    player: PlayerHandle,
    state: u32,
    announcement: Vec<u8>,
}

impl GameResult {
    fn prepare(world: &mut crate::World, player: PlayerHandle, state: i32) -> Option<Self> {
        use crate::world::{view::WorldPublication, PlayerView};
        let pl = world.player_by_handle(player).expect("game result player");
        let publication = WorldPublication::for_player(Some(PlayerView::from_player(pl)));
        let local = publication.view_in(world).and_then(|w| w.current_player_key()) == Some(player);
        Self::prepare_for(world, player, state, local)
    }

    pub(super) fn prepare_for(world: &mut crate::World, player: PlayerHandle, state: i32, local: bool) -> Option<Self> {
        let pl = world.player_by_handle(player).expect("game result player");
        let state = state as u32;
        let announce = !local && matches!(state, 1 | 2) && pl.saved.game_result != state;
        if !announce {
            if state == 2 && local && world.defeat_guard.prevent_local_defeat() {
                return None;
            }
            world.player_by_handle_mut(player).expect("game result player").saved.game_result = state;
            return None;
        }
        let announcement = {
            // Like the original name lookup, only installed slots supply names.
            let installed = world.player_id_of_addr(player).and_then(|id| world.player(id));
            let name = installed.map(|p| p.names.name.bytes_vec()).unwrap_or_default();
            if pl.is_human() {
                name
            } else {
                let civ = installed.map(|p| p.civilization.name.bytes_vec()).unwrap_or_default();
                [&civ[..], b" - (", &name[..], b")"].concat()
            }
        };
        Some(Self { player, state, announcement })
    }

    pub(super) fn store(self, world: &mut crate::World) {
        world.player_by_handle_mut(self.player).expect("game result player").saved.game_result = self.state;
    }
}

/// Resolve the allocation once before posting, then recheck that allocation
/// in a fresh borrow for the commit. Silent changes need only the first edit.
pub enum ResultChange {
    Request { player: PlayerHandle, state: i32 },
    Announced(GameResult),
}
impl ResultChange {
    pub fn advance(self, world: &mut crate::World) -> Option<GameResult> {
        match self {
            Self::Request { player, state } => {
                let mut change = GameResult::prepare(world, player, state)?;
                world.announce_result(change.state == 1, std::mem::take(&mut change.announcement));
                Some(change)
            }
            Self::Announced(change) => {
                change.store(world);
                None
            }
        }
    }
}

impl GameResult {
    /// Victory sweeps expose an announcement directly between world edits.
    pub fn announcement(&self) -> (bool, &[u8]) {
        (self.state == 1, &self.announcement)
    }
}

/// The unit set of buildings whose footprint is never cleared
const SET_NO_FOOTPRINT: i64 = 0x4c;

/// Keep the initial dimensions, occupant order and sorted ring across moves.
/// Occupancy and path state are live again after each movement callback.
struct Clearance {
    building: UnitHandle,
    footprint: Footprint,
    bounds: [f32; 4],
    units: std::vec::IntoIter<UnitHandle>,
    tiles: Vec<[i32; 2]>,
    ring: Option<(UnitHandle, usize)>,
}

impl Clearance {
    fn begin(records: &mut impl FootprintRecords, building: UnitHandle) -> Option<Self> {
        let footprint = records.footprint(building)?;
        let Footprint { x, y, size } = footprint;
        let right = (size - 1).wrapping_add(x);
        let bottom = (size - 1).wrapping_add(y);
        let bounds = [x as f32, y as f32, right as f32, bottom as f32];
        let mut units = Vec::new();
        records.units_in_rectangle(bounds, &mut units);
        Some(Self { building, footprint, bounds, units: units.into_iter(), tiles: Vec::new(), ring: None })
    }

    /// Visit every free tile in order, even after the first successful move.
    fn next(&mut self, records: &mut impl FootprintRecords) -> Option<(UnitHandle, FootprintTarget)> {
        loop {
            if let Some((unit, start)) = self.ring.take() {
                for (index, &[x, y]) in self.tiles.iter().enumerate().skip(start) {
                    if let Some(valid) = records.free_tile(unit, (x, y)) {
                        self.ring = Some((unit, index + 1));
                        return Some((unit, FootprintTarget::Ring { tile: [x, y], valid }));
                    }
                }
            }
            let occupant = self.units.next()?;
            let Some(unit) = records.movable_complex(Some(occupant), self.building) else { continue };
            if let Some(point) = records.advance_outside(unit, self.bounds) {
                return Some((unit, FootprintTarget::Waypoint(point)));
            }
            // The capture includes the previous ring before it is replaced.
            records.block_ring(&self.footprint, &mut self.tiles);
            let Footprint { x, y, size } = self.footprint;
            let right = (size - 1).wrapping_add(x);
            let d = |t: &[i32; 2]| {
                let (dy, dx) = (y.wrapping_sub(t[1]), right.wrapping_sub(t[0]));
                dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy))
            };
            crate::units::msvc_sort::sort_by(&mut self.tiles, |a, b| d(a) < d(b));
            self.ring = Some((unit, 0));
        }
    }
}

/// The editor can replace the tree during upgrade refresh. Resolve the
/// installed generation after refresh and use its owner for the statistic.
fn restore_epochs(
    world: &mut crate::World,
    player: PlayerHandle,
    (start, end): (i32, i32),
) -> Option<(crate::tech::nodes::BoundTree, Option<PlayerHandle>)> {
    let id = crate::tech::nodes::active_tree(world, player)?;
    let tree = crate::tech::nodes::BoundTree::resolve(world, id)?;
    let fields = world.tech_mut().tree_fields_mut(id);
    fields.start_epoch = start;
    fields.end_epoch = end;
    fields.current_epoch = start;
    Some((tree, fields.player))
}

/// Only these operations can reenter the simulation during editor reload.
trait ReloadHost {
    fn copy_database(&mut self, tree: crate::ids::TechTreeId, sim_world: &mut crate::World);
    fn deliver_upgrade(&mut self, action: super::selection::UpgradeAction, sim_world: &mut crate::World);
    fn apply_research(&mut self, tree: crate::tech::nodes::BoundTree, research: bool, sim_world: &mut crate::World);
}

#[derive(Clone, Copy)]
enum ReloadStep {
    Capture,
    Bind,
    Refresh,
    Load,
}

/// Work that can call back into the editor. Run it after releasing the arena.
pub enum ReloadWork {
    Copy(crate::ids::TechTreeId),
    Refresh,
    Apply(Option<crate::tech::nodes::BoundTree>),
}

/// The editor keeps only the original epoch range across
/// callbacks. The player's installed tree can change at every boundary.
pub struct TechTreeReload {
    player: PlayerHandle,
    skip_research: bool,
    file: MemoryFile,
    step: ReloadStep,
    refresh: super::selection::UpgradeRefresh,
    upgrade: Option<super::selection::UpgradeAction>,
    epoch_range: (i32, i32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReloadProgress {
    Continue,
    RefreshPurchased,
    Finished,
}
impl TechTreeReload {
    pub fn new(player: PlayerHandle, skip_research: bool) -> Self {
        Self {
            player,
            skip_research,
            epoch_range: (0, 0),
            file: MemoryFile::new(ee_base::fs::MemoryBuffer::new(1000, true, 1)),
            step: ReloadStep::Capture,
            refresh: Default::default(),
            upgrade: None,
        }
    }

    fn capture(&mut self, world: &crate::World) {
        // The range belongs to this allocation, even if a different player
        // currently occupies its slot and supplies the serialized tree.
        let Some(tree) = world.player_by_handle(self.player).and_then(|p| p.objects.technologies) else { return };
        let store = world.tech();
        let fields = store.tree_fields(tree);
        self.epoch_range = (fields.start_epoch, fields.end_epoch);
    }

    pub fn advance(&mut self, world: &mut crate::World) -> ReloadWork {
        use crate::tech::nodes::{active_tree, load_player_tree_in, save_player_tree_in};
        use ee_base::fs::GameFile;
        match self.step {
            ReloadStep::Capture => {
                self.capture(world);
                if let Some(tree) = active_tree(world, self.player) {
                    // Editor reload ignores the save status, and still resets
                    // the database before testing the result of the load.
                    save_player_tree_in(world, tree, GameFile::of_memory(&mut self.file));
                }
                super::player_units::share_bonus_in(world, true);
                if let Some(tree) = world.player_by_handle(self.player).and_then(|p| p.objects.technologies) {
                    return ReloadWork::Copy(tree);
                }
            }
            ReloadStep::Bind | ReloadStep::Refresh => {}
            ReloadStep::Load => {
                let _ = self.file.state_mut().set_position(0, 0);
                if let Some(tree) = active_tree(world, self.player) {
                    let result = load_player_tree_in(
                        world,
                        tree,
                        GameFile::of_memory(&mut self.file),
                        crate::save_versions::CURRENT,
                    );
                    if result != 0 {
                        return ReloadWork::Apply(None);
                    }
                }
                let restored = restore_epochs(world, self.player, self.epoch_range).map(|(tree, player)| {
                    super::player_stats::series(player, 0xc).set_in(world, self.epoch_range.0);
                    tree
                });
                return ReloadWork::Apply(restored);
            }
        }
        // Bind and start the first upgrade in this edit. Subsequent
        // panel and effect callbacks resume the cursor without rebinding.
        if !matches!(self.step, ReloadStep::Refresh) {
            super::player_body::finish_editor_reset(world, self.player);
        }
        self.upgrade = self.refresh.advance(world, self.player);
        ReloadWork::Refresh
    }

    #[cfg(not(test))]
    pub fn apply(
        &mut self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        work: ReloadWork,
        sim_world: &mut crate::World,
    ) -> ReloadProgress {
        self.apply_with(&mut game::Reload(owner), work, sim_world)
    }

    fn apply_with(
        &mut self,
        host: &mut impl ReloadHost,
        work: ReloadWork,
        sim_world: &mut crate::World,
    ) -> ReloadProgress {
        self.step = match work {
            ReloadWork::Copy(tree) => {
                host.copy_database(tree, sim_world);
                ReloadStep::Bind
            }
            ReloadWork::Refresh => {
                let Some(action) = self.upgrade.take() else {
                    self.step = ReloadStep::Load;
                    return ReloadProgress::RefreshPurchased;
                };
                host.deliver_upgrade(action, sim_world);
                ReloadStep::Refresh
            }
            ReloadWork::Apply(tree) => {
                if let Some(tree) = tree {
                    host.apply_research(tree, !self.skip_research, sim_world);
                }
                return ReloadProgress::Finished;
            }
        };
        ReloadProgress::Continue
    }
}

/// A walk stops at the first part whose flag already has the desired value.
pub trait CloakHost {
    fn change_cloakable(&mut self, unit: UnitHandle, value: bool) -> bool;
    fn change_cloaked(&mut self, unit: UnitHandle, value: bool) -> bool;
    fn next_part(&mut self, unit: UnitHandle) -> Option<UnitHandle>;
}

impl CloakHost for crate::world::unit::Units {
    fn change_cloakable(&mut self, unit: UnitHandle, value: bool) -> bool {
        let Some(u) = self.get_by_handle_mut(unit).filter(|u| u.complex.is_cloakable != value) else {
            return false;
        };
        u.complex.is_cloakable = value;
        true
    }
    fn change_cloaked(&mut self, unit: UnitHandle, value: bool) -> bool {
        let Some(u) = self.get_by_handle_mut(unit).filter(|u| u.complex.is_cloaked != value) else {
            return false;
        };
        u.complex.is_cloaked = value;
        true
    }
    fn next_part(&mut self, unit: UnitHandle) -> Option<UnitHandle> {
        self.key_of(self.get_by_handle(unit)?.complex.next_part?)
    }
}

/// `EEComplexUnit::SetCloakableChain(value)`: the unit and its following parts cloakable or not (a part already so
/// stops the walk); turning it off uncloaks them.
pub fn set_cloakable_chain<H: CloakHost + ?Sized>(h: &mut H, unit: UnitHandle, value: bool) {
    if h.change_cloakable(unit, value) {
        if let Some(next) = h.next_part(unit) {
            set_cloakable_chain(h, next, value);
        }
    }
    if !value {
        set_cloaked_chain(h, unit, false);
    }
}

/// `EEComplexUnit::SetCloakedChain(value)`: the unit and its following parts cloaked or not (a part already so stops
/// the walk).
pub fn set_cloaked_chain<H: CloakHost + ?Sized>(h: &mut H, unit: UnitHandle, value: bool) {
    if !h.change_cloaked(unit, value) {
        return;
    }
    if let Some(next) = h.next_part(unit) {
        set_cloaked_chain(h, next, value);
    }
}

/// One chain change, also used in pairs to reset camouflage without releasing the arena.
pub enum CloakChange {
    Opacity(f32),
    Cloakable(bool),
    Cloaked(bool),
}
impl CloakChange {
    /// Editor actions address a source unit, possibly a building part.
    pub fn apply_to_complex(self, world: &mut crate::World, source: impl UnitHandleKey) {
        let units = world.units_mut();
        let Some(complex) =
            units.get_by_handle(source).and_then(|u| u.unit.complex_unit).and_then(|id| units.key_of(id))
        else {
            return;
        };
        self.apply_in(units, complex);
    }
    /// A missing unit has no chain.
    pub(crate) fn apply_in(self, units: &mut crate::world::unit::Units, unit: impl Into<Option<UnitHandle>>) {
        let Some(unit) = unit.into() else { return };
        match self {
            Self::Opacity(value) => super::uca_air::set_opacity(units, Some(unit), value),
            Self::Cloakable(on) => set_cloakable_chain(units, unit, on),
            Self::Cloaked(on) => set_cloaked_chain(units, unit, on),
        }
    }
}

pub(super) fn camouflage_timer(units: &mut crate::world::unit::Units, target: UnitHandle, timer: Option<u32>) {
    if timer.is_none() {
        CloakChange::Cloakable(false).apply_in(units, target);
        CloakChange::Cloaked(false).apply_in(units, target);
    }
    if let Some(unit) = units.get_by_handle_mut(target) {
        unit.complex.camouflage_timer = timer.unwrap_or(0);
        if timer.is_none() {
            unit.complex.u32c = 0;
        }
    }
}

/// `KillHerdUnits(herd, killed)`: the herd's units, the last first, killed.
pub fn kill_herd_units<H: RestHost + ?Sized>(
    h: &mut H,
    members: &[UnitHandle],
    killed: bool,
    sim_world: &mut crate::World,
) {
    for &u in members.iter().rev() {
        h.kill_herd_unit(u, killed, sim_world);
    }
}

/// A unit that outlived the game. The rows are owned: no file operation runs while a unit is borrowed.
pub struct LeakedUnit {
    pub tile: [i32; 2],
    pub id: u32,
    pub command: EEUnitActionID,
    pub growth: f32,
    pub class_name: String,
}

/// The pooled units, the last allocated first.
pub fn leaked_units(w: &crate::World) -> Vec<LeakedUnit> {
    let mut leaks: Vec<_> = w
        .units()
        .entries()
        .filter(|(_, entry)| entry.pooled)
        .map(|(_, entry)| {
            let unit = &entry.unit;
            let class = unit.unit.unit_class.and_then(|id| w.class(id));
            LeakedUnit {
                tile: unit.rts.tile_or_far(),
                id: unit.rts.unit_id,
                command: crate::units::script::command_kind(w, unit.complex.command),
                growth: unit.complex.growth,
                class_name: class.map(|c| c.name_str().to_owned()).unwrap_or_default(),
            }
        })
        .collect();
    leaks.reverse();
    leaks
}

/// Repair resolves the unit's owner and retains each member once. This
/// cannot call unit teardown, so the roster and holder change together.
pub(super) fn add_to_repatrol(world: &mut crate::World, unit: UnitHandle) {
    let Some(id) = world.units().id_of_handle(unit) else { return };
    let Some(owner) = world.units().get(id).and_then(|u| u.rts.player) else { return };
    // while a game loads, the owner is only staged for its slot
    let player = world.player_key(owner);
    let Some(lists) = world.player_by_handle_mut(player).and_then(|pl| pl.lists.as_deref_mut()) else { return };
    if !lists.repatrol.contains(&unit) {
        lists.repatrol.push(unit);
        world.units_mut().add_holder(id);
    }
}

/// The centers and herds of a loaded player name units that nothing holds for them until the repair finds them. When
/// the load ends before that, the names go: the player's end would release what it does not hold.
pub fn forget_loaded_units(world: &mut crate::World, player: PlayerHandle) {
    let Some(owner) = world.player_by_handle_mut(player) else { return };
    if let Some(lists) = owner.computer_mut().and_then(|cp| cp.fields.lists.as_deref_mut()) {
        lists.centers.clear();
        lists.kill.clear();
    }
    let herds = owner.lists.as_deref().map(|lists| lists.herds.clone()).unwrap_or_default();
    for herd in herds.into_iter().flatten() {
        if let Some(herd) = world.areas_mut().herd_fields_mut(herd) {
            herd.lists.units.clear();
            (herd.leader, herd.target) = (crate::cp::herd::NO_UNIT, crate::cp::herd::NO_UNIT);
        }
    }
}

#[test]
fn a_player_whose_load_ended_early_releases_no_units() {
    use crate::ai::units_state::RetirePlayer;
    let mut world = crate::World::new();
    let mut owner = Box::new(crate::world::Player::new_computer());
    owner.kind.kind = crate::units::player_kind::EeUnitsPlayerKindTag::Computer;
    let mut center = crate::cp::lists::new_center();
    center.units.push(1);
    let fields = &mut owner.computer_mut().unwrap().fields;
    fields.lists = Some(Box::default());
    fields.lists_mut().centers.push(center);
    let herd = world.areas_mut().alloc_herd(crate::astar::kinds::AreaType::Herd).1;
    owner.lists = Some(Box::default());
    owner.lists.as_mut().unwrap().herds = vec![None, Some(herd)];
    let fields = world.areas_mut().herd_fields_mut(herd).unwrap();
    fields.lists.units = vec![1];
    (fields.leader, fields.target) = (1, 1);
    let player = world.register_unplaced_player(owner);
    world.unit_ids.register(1, Some(UnitHandle::fixture(101)));

    forget_loaded_units(&mut world, player);
    let fields = world.areas().herd_fields(herd).unwrap();
    assert!(fields.lists.units.is_empty());
    assert_eq!([fields.leader, fields.target], [crate::cp::herd::NO_UNIT; 2]);
    // (with the center's unit there the first step would be to release it)
    let ended = RetirePlayer::Delete.advance(&mut world, crate::ai::CpHandle(player)).unwrap();
    assert!(ended.is_break());
}

/// `RTSPlayer::SetColor(from)`: sets the player's color and its 0.6 shade.
pub fn set_player_color(
    color: &mut ee_base::math::types::GeColor,
    shade: &mut ee_base::math::types::GeColor,
    from: [f32; 3],
) {
    color.red = from[0];
    color.green = from[1];
    color.blue = from[2];
    shade.red = from[0] * 0.6;
    shade.green = from[1] * 0.6;
    shade.blue = from[2] * 0.6;
}

/// `EEAddDeadUnitStatistic`: the statistics series a dead unit counts in (14 a citizen, 15 a hero, 13 another moving
/// unit that is not a shot; 0 none: a resource, an ambient object, an animal, a path point) from its class's category,
/// family and type and its upgrade's maximum velocity.
pub fn dead_unit_statistic(category: EEUnitCategory, family: FamilyId, unit_type: u64, max_velocity: f32) -> i32 {
    use EEUnitCategory as C;
    const TYPE_PATH_POINT: u64 = ee_data::known::unit::PATHPOINT as u64;
    if family == known::family::ANIMAL || unit_type == TYPE_PATH_POINT {
        return 0;
    }
    match category {
        C::kUnitCategoryResource | C::kUnitCategoryAmbient => 0,
        C::kUnitCategoryLandCitizen | C::kUnitCategoryNavalCitizen => 14,
        _ if family == known::family::HERO => 15,
        C::kUnitCategoryProjectile | C::kUnitCategoryMissile | C::kUnitCategoryBomb | C::kUnitCategoryTorpedo => 0,
        _ if max_velocity > 0.0 => 13,
        _ => 0,
    }
}

pub(super) fn death_series(world: &crate::World, unit: UnitHandle) -> i32 {
    let Some(u) = crate::world::UnitView::from_world_handle(world, unit) else { return 0 };
    // A release callback can leave only the RTS base while the arena
    // still resolves the handle. Its class and upgrade are no longer live.
    if !u.is_unit() {
        return 0;
    }
    let Some(c) = u.class_in(world) else { return 0 };
    let velocity = u.stats().map_or(0.0, |s| s.upgrade().fields.max_velocity);
    dead_unit_statistic(c.category(), c.family(), c.unit_type(), velocity)
}

pub fn wonder_time(world: &crate::World, player: PlayerHandle, index: usize) -> i32 {
    world
        .player_by_handle(player)
        .and_then(|p| p.lists.as_deref())
        .and_then(|lists| lists.wonders.get(index))
        .and_then(|&wonder| world.units().get_by_handle(wonder))
        .map_or(0, |u| u.complex.cloaked as i32)
}

mod clearance {
    use super::*;
    use crate::units::rec;

    impl FootprintRecords for crate::World {
        fn advance_outside(&mut self, unit: UnitHandle, bounds: [f32; 4]) -> Option<[f32; 3]> {
            crate::units::waypoints::advance_outside(rec::unit_mut_in(self, unit)?, bounds)
        }
        fn free_tile(&mut self, unit: UnitHandle, (x, y): (i32, i32)) -> Option<bool> {
            // The order map can be staged separately from the active movement grid.
            let map = rec::order_map(self)?;
            let tile = map.tile(x.into(), y.into())?;
            if !tile.as_tile().is_units_empty() {
                return None;
            }
            let valid = map.as_map().terrain.is_valid_tile(x as u32, y as u32);
            let active = self.map().is_some_and(|m| m.key() == map.key());
            let tile = if active { tile.as_tile().key() } else { None };
            crate::units::uu_note::stand_check(
                &mut crate::units::uu_cases::View(self),
                [x, y],
                Some(unit),
                tile,
                &*self,
            )
            .then_some(valid)
        }
        fn footprint(&mut self, building: UnitHandle) -> Option<Footprint> {
            let (unit, class) = rec::unit_and_class_in(self, building)?;
            let class = class?;
            let kind = class.fields.unit_type;
            if class.fields.has_role(ee_data::unit_roles::Role::LeavesUnitsInFootprint)
                || crate::app::unit_sets::contains_in(self, SET_NO_FOOTPRINT as usize, kind)
            {
                return None;
            }
            let [x, y] = unit.rts.tile_or_far();
            Some(Footprint { x, y, size: class.fields.tile_size })
        }
        fn movable_complex(&mut self, u: Option<UnitHandle>, building: UnitHandle) -> Option<UnitHandle> {
            let (_, unit) = rec::UnitKey::ComplexOf(u).resolve(self)?;
            let handle = unit.key()?;
            if handle == building {
                return None;
            }
            let fields = &unit.unit.unit_class.and_then(|cid| self.class(cid)).expect("a unit has a class").fields;
            crate::units::uu_reads::is_unit_movable(unit.unit.hit_points.into(), fields).then_some(handle)
        }
        fn units_in_rectangle(&mut self, bounds: [f32; 4], units: &mut Vec<UnitHandle>) {
            crate::units::uu_note::units_in_rectangle_in(&mut crate::units::uu_cases::View(self), bounds, units);
        }
        fn block_ring(&mut self, footprint: &Footprint, tiles: &mut Vec<[i32; 2]>) {
            let Footprint { x, y, size } = *footprint;
            crate::units::uu_note::block_ring_in(self, 0, [x, y, size, size], tiles, false, true);
        }
    }

    #[derive(Default)]
    pub(in crate::units) struct BuildingClearance(Option<Clearance>);

    pub(in crate::units) struct Displacement {
        unit: UnitHandle,
        matrix: Option<[[f32; 4]; 4]>,
        idle: bool,
    }

    impl BuildingClearance {
        pub(in crate::units) fn advance(
            &mut self,
            step: &mut crate::units::step::UnitStep<'_>,
        ) -> Option<Displacement> {
            if self.0.is_none() {
                self.0 = Clearance::begin(step.world, step.handle?);
            }
            let (unit, target) = self.0.as_mut()?.next(step.world)?;
            let matrix = rec::unit_in(step.world, unit).map(|u| {
                let mut matrix = u.physical_model.location.m;
                let point = target.point(matrix[2][3], |x, y| {
                    rec::MapSource::Order.select(step.world).expect("terrain map").terrain.mesh_z(x, y)
                });
                for (row, value) in matrix.iter_mut().zip(point) {
                    row[3] = value;
                }
                matrix
            });
            Some(Displacement { unit, matrix, idle: matches!(target, FootprintTarget::Ring { .. }) })
        }
    }

    #[cfg(not(test))]
    impl Displacement {
        pub(in crate::units) fn run(
            self,
            owner: &dyn crate::world::game_hooks::GameWorld,
            sim_world: &mut crate::World,
        ) {
            use crate::units::cu_body::{CommandChange, MovementCommand};
            let Self { unit, matrix, idle } = self;
            if let Some(matrix) = matrix {
                let game = &mut crate::units::cu_body::game::Game::for_owner(owner);
                crate::units::u12a_small::set_transformation(game, unit, &matrix, true, sim_world);
            }
            if idle {
                CommandChange::Movement { unit: Some(unit), command: MovementCommand::Displaced }.run(owner, sim_world);
            }
        }
    }

    #[test]
    fn installed_building_moves_the_occupant_to_the_free_ring_tile_at_mesh_height() {
        use crate::ids::ClassId;
        use crate::world::{Map, Unit, UnitClass};

        let mut world = crate::World::new();
        let mut building_class = UnitClass::new();
        building_class.fields.tile_size = 1;
        world.unit_classes_mut().insert(ClassId::new(1), building_class);
        let mut mobile_class = UnitClass::new();
        mobile_class.fields.category = EEUnitCategory::kUnitCategoryLandCitizen;
        mobile_class.fields.domains = crate::unit_ids::Domains::AIR;
        world.unit_classes_mut().insert(ClassId::new(2), mobile_class);
        let mut building = Box::new(Unit::new(true));
        building.unit.unit_class = Some(ClassId::new(1));
        building.rts.tile_xy = Some([3, 3]);
        let (_, building) = world.units_mut().insert(building, true);
        let mut mobile = Box::new(Unit::new(true));
        mobile.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
        mobile.unit.unit_class = Some(ClassId::new(2));
        mobile.unit.hit_points = 1;
        mobile.physical_model.location.m[2][3] = 9.;
        let (id, occupant) = world.units_mut().insert(mobile, true);
        world.units_mut().get_mut(id).unwrap().unit.complex_unit = Some(id);

        let mut map = Box::new(Map::new(1.));
        map.rts.size = 8;
        map.reserve_tiles(3);
        map.reset_grid(64);
        map.terrain.create_flat_mesh(4, 4);
        for x in 2..=4 {
            let (index, _) = map.take_next_tile(0.).unwrap();
            map.set_grid_slot(x, 3, Some(index));
        }
        map.tile_mut(3, 3).unwrap().add_unit_raw(occupant);
        map.tile_mut(2, 3).unwrap().add_unit_raw(building);
        for x in 4..=5 {
            for y in 3..=4 {
                map.terrain.set_z(x, y, 2.);
            }
        }
        world.install_map(map);
        world.set_standalone_rate(2, 1.);
        let step = &mut crate::units::step::UnitStep::new(&mut world, building, false);
        let mut pass = BuildingClearance::default();
        let movement = pass.advance(step).unwrap();
        assert_eq!(movement.unit, occupant);
        assert!(movement.idle);
        let matrix = movement.matrix.unwrap();
        assert_eq!([matrix[0][3], matrix[1][3], matrix[2][3]], [4.5, 3.5, 2.]);
        assert!(pass.advance(step).is_none());
    }
}

#[cfg(not(test))]
pub mod game {
    use super::*;

    pub(in crate::units) use super::clearance::{BuildingClearance, Displacement};

    pub(super) struct Reload<'a>(pub(super) &'a dyn crate::world::game_hooks::GameWorld);

    impl ReloadHost for Reload<'_> {
        fn copy_database(&mut self, tree: crate::ids::TechTreeId, sim_world: &mut crate::World) {
            crate::tech::tree_objects::copy_database(sim_world, tree);
        }
        fn apply_research(
            &mut self,
            tree: crate::tech::nodes::BoundTree,
            research: bool,
            sim_world: &mut crate::World,
        ) {
            tree.walk_in(self.0).apply_saved_state(true, research, sim_world);
        }
        fn deliver_upgrade(&mut self, action: crate::units::selection::UpgradeAction, sim_world: &mut crate::World) {
            action.deliver(self.0, sim_world);
        }
    }

    pub struct Game<'a>(pub &'a dyn crate::world::game_hooks::GameWorld);

    pub(crate) struct Towns<'a>(pub(crate) &'a crate::World);
    impl TownSearch for Towns<'_> {
        fn continent_id(&mut self, x: i32, y: i32) -> u16 {
            crate::units::rec::order_terrain(self.0)
                .expect("continent terrain must be installed")
                .continent_id_at_in(self.0, ee_base::sparse::TilePoint { x, y })
        }
        fn nearest_town(
            &mut self,
            player: PlayerHandle,
            point: (i32, i32),
            continent: Option<u16>,
        ) -> Option<TownHandle> {
            use crate::units::player::PlayerQuery;
            NearestTown { point, continent }.query_in(self.0, player)
        }
    }

    impl RestHost for Game<'_> {
        fn kill_herd_unit(&mut self, unit: UnitHandle, killed: bool, sim_world: &mut crate::World) {
            use crate::units::unit_calls as vc;
            vc::game::kill_for(self.0, Some(unit), killed, false, false, sim_world);
        }
    }
}

#[cfg(test)]
#[path = "player_rest_tests.rs"]
mod tests;

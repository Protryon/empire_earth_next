//! More of `EEPlayer`'s bodies (the world lane, round 2: were EEPlayer.cpp's): `GetNearestArea`, `GetChecksum`,
//! `GetHerdsOfType`, `RegisterTowns`/`RegisterHerds`, `UnitRemoved`, `RemoveAlly`, `RemovePatrolGroup`,
//! `FinishUnitsLoad`, `LoadAllClassMedia`/`UnloadAllClassMedia`, `UnitGoalDone`, `RefreshTownGroups`, the wonders'
//! timers, `SetAllResources`, `UpdateAirTraffic`, `RemovingUnit`, `SetGameResult` and `AdoptTownPatrol`.
//! [`RestHost`] separates the ordered player operations from their live records and game services.

#![allow(clippy::unnecessary_cast)] // c_long and c_ulong are 32 bits on Windows, 64 on LP64

use crate::units::player_lists::{ListOp, PlayerList};
use crate::units::player_upgrades::LoadedClass;

/// IDS_MSG_GAME, IDS_PLAYER_HAS_BEEN_DEFEATED, IDS_PLAYER_IS_VICTORIOUS (ee/EEStringIDs.h)
#[cfg(not(test))]
const IDS_MSG_GAME: i64 = 31813;
#[cfg(not(test))]
const IDS_PLAYER_HAS_BEEN_DEFEATED: i64 = 31814;
#[cfg(not(test))]
const IDS_PLAYER_IS_VICTORIOUS: i64 = 31815;

use ee_base::error::checksum::ErrorChecksum;
use ee_base::fs::spec::MemoryFile;

/// Retain the session while clearing each occupant. Placement callbacks can
/// replace the building, so the ring must keep the original dimensions.
pub struct Footprint {
    pub x: i32,
    pub y: i32,
    pub size: i32,
    pub recording: std::sync::Arc<crate::app::capture::Recording>,
}

#[derive(Clone, Copy)]
pub enum FootprintTarget {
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

pub trait FootprintHost {
    fn advance_outside(&mut self, unit: u64, bounds: [f32; 4]) -> Option<[f32; 3]>;
    /// No result for an occupied or impassable tile. A valid mesh supplies the height.
    fn free_tile(&mut self, unit: u64, tile: (i32, i32)) -> Option<bool>;
    fn drop_path(&mut self, unit: u64);
    fn start_idle(&mut self, unit: u64);
    fn action_changed(&mut self, unit: u64);
    /// The building tile and extent, unless its class needs no footprint clearance.
    fn footprint(&mut self, building: u64) -> Option<Footprint>;
    /// Resolve the complex unit and check its movement class together. Exclude the building itself.
    fn movable_complex(&mut self, u: u64, building: u64) -> Option<u64>;
    fn move_unit_to(&mut self, unit: u64, target: FootprintTarget);
    /// the unit utilities (uu_ffi.rs, with their captures' notes): `EEUnitsInRectangle` into the vector `units`,
    /// `EEBlockRing(0, ..)` into the vector `tiles`, `EECanStandOn`
    fn units_in_rectangle(
        &mut self,
        recording: &crate::app::capture::Recording,
        bounds: [f32; 4],
        units: &mut Vec<u64>,
    );
    fn block_ring(&mut self, footprint: &Footprint, tiles: &mut Vec<[i32; 2]>);
}

/// Player lists and their linked town, route and unit records.
pub trait ListHost {
    fn register_area(&mut self, area: u64);
    fn unload_media(&mut self, index: usize);
    /// the player's lists (player_lists.rs): one operation
    fn list_op(&mut self, p: u64, list: PlayerList, op: ListOp) -> u64;
    /// the player's list `list`'s entries
    fn list_all(&mut self, p: u64, list: PlayerList) -> Vec<u64> {
        (0..self.list_len(p, list)).map(|i| self.list_at(p, list, i)).collect()
    }
    /// the player's `mTowns`, `mHerds`, `mAllies` (null entries kept)
    fn towns(&mut self, p: u64) -> Vec<u64> {
        self.list_all(p, PlayerList::Towns)
    }
    fn herds(&mut self, p: u64) -> Vec<u64> {
        self.list_all(p, PlayerList::Herds)
    }
    fn allies(&mut self, p: u64) -> Vec<u64> {
        self.list_all(p, PlayerList::Allies)
    }
    /// the player's list `list`: length, entry, push, cleared
    fn list_len(&mut self, p: u64, list: PlayerList) -> usize {
        self.list_op(p, list, ListOp::Len) as usize
    }
    fn list_at(&mut self, p: u64, list: PlayerList, i: usize) -> u64 {
        self.list_op(p, list, ListOp::At(i))
    }
    fn list_add(&mut self, p: u64, list: PlayerList, v: u64) {
        self.list_op(p, list, ListOp::Add(v));
    }
    fn list_clear(&mut self, p: u64, list: PlayerList) {
        self.list_op(p, list, ListOp::Clear(false));
    }
    fn pg_dereference(&mut self, g: u64);
}
pub trait MediaCheck {
    fn missing_media(&mut self, player: u64, class: i32, buttons: bool) -> Option<Vec<u8>>;
    /// Append a warning to the player's media list.
    fn media_warning(&mut self, p: u64, text: Vec<u8>);
}
pub trait TownSearch {
    fn continent_id(&mut self, x: i32, y: i32) -> u16;
    fn nearest_town(&mut self, player: u64, point: (i32, i32), continent: Option<u16>) -> u64;
}

pub trait RemovedUnitOrders {
    fn is_complex(&mut self, unit: u64) -> bool;
    fn goal_queues(&mut self, unit: u64) -> u32;
    fn clear_goal_queue(&mut self, unit: u64, queue: u32);
}

/// Test runs may keep the idle local player in the game. The driver reads
/// the count after the match, even if the player records have been retired.
#[derive(Debug, Default)]
pub struct DefeatGuard {
    enabled: std::sync::atomic::AtomicBool,
    hits: std::sync::atomic::AtomicI32,
}

impl DefeatGuard {
    pub fn configure(&self, enabled: bool) {
        self.enabled.store(enabled, std::sync::atomic::Ordering::Relaxed);
    }

    pub fn reset_hits(&self) {
        self.hits.store(0, std::sync::atomic::Ordering::Relaxed);
    }

    pub fn hits(&self) -> i32 {
        self.hits.load(std::sync::atomic::Ordering::Relaxed)
    }

    pub fn prevent_local_defeat(&self) -> bool {
        if !self.enabled.load(std::sync::atomic::Ordering::Relaxed) {
            return false;
        }
        self.hits.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        true
    }
}

pub trait RestHost {
    fn loaded_media(&mut self, player: u64, previous: Option<LoadedClass>) -> Option<LoadedClass>;
    fn load_media(&mut self, media: LoadedClass);
    fn change_wonders(&mut self, player: u64, change: WonderChange);
    fn kill_herd_unit(&mut self, unit: u64, killed: bool);
}

/// `GetNearestArea(tile, same continent)`: the town nearest to the tile (the last of equals in the towns' order,
/// walked from the end), 0 for none.
pub fn nearest_area<H: TownSearch + ?Sized>(h: &mut H, p: u64, x: i32, y: i32, same: bool) -> u64 {
    let continent = h.continent_id(x, y);
    h.nearest_town(p, (x, y), same.then_some(continent))
}

fn closest_in_order((x, y): (i32, i32), towns: &[u64], mut tile: impl FnMut(u64) -> Option<(i32, i32)>) -> u64 {
    let mut best: i32 = 0;
    let mut area = 0u64;
    for &town in towns.iter().rev().filter(|&&t| t != 0) {
        let Some((cx, cy)) = tile(town) else { continue };
        let (dy, dx) = (cy.wrapping_sub(y), cx.wrapping_sub(x));
        let distance = dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy));
        if area == 0 || distance < best {
            best = distance;
            area = town;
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
    type Output = u64;
    fn read(self, world: &crate::World, player: u64) -> u64 {
        let lists = world.player_by_handle(player).and_then(|p| p.lists.as_deref()).expect("live player for mLists");
        let (x, y) = self.point;
        let point = ee_base::sparse::TilePoint { x, y };
        closest_in_order(self.point, &lists[PlayerList::Towns], |town| {
            crate::astar::cm_io::closest_town_tile(world, town, point, self.continent).map(|p| (p.x, p.y))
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
pub fn checksum(world: &crate::World, player: u64, out: &mut ErrorChecksum) -> PlayerChecksum {
    let installed = world.player_id_of_addr(player as usize).and_then(|id| world.player(id));
    if let Some(pl) = installed {
        super::player_units::checksum(pl, out);
    }
    let saved = &world.player_by_handle(player).expect("checksum player").saved;
    let sum = saved.mResourceCaps.iter().fold(0_u32, |sum, &amount| sum.wrapping_add(amount as u32));
    let tree = installed
        .and_then(|pl| pl.objects.mTechnologies)
        .map(|tree| world.tech().tree_checksum(tree))
        .unwrap_or_default();
    PlayerChecksum { tree, sum: sum.wrapping_add(saved.mPopulationCount as u32) }
}

/// `RegisterTowns` (kind 0) and `RegisterHerds` (1): each area, the last first, under a new serial.
pub fn register<H: ListHost + ?Sized>(h: &mut H, p: u64, kind: i64) {
    let areas = if kind == 0 { h.towns(p) } else { h.herds(p) };
    for &area in areas.iter().rev() {
        if area == 0 {
            continue;
        }
        h.register_area(area);
    }
}

/// `UnitRemoved(unit)`: a complex unit's goal queues cleared.
pub fn unit_removed<H: RemovedUnitOrders + ?Sized>(h: &mut H, unit: u64) {
    if unit == 0 || !h.is_complex(unit) {
        return;
    }
    let mut i = 0;
    while i < h.goal_queues(unit) {
        h.clear_goal_queue(unit, i);
        i += 1;
    }
}

/// `RemoveAlly(player)`: its first entry out of `mAllies`.
pub fn remove_ally<H: ListHost + ?Sized>(h: &mut H, p: u64, other: u64) {
    h.list_op(p, PlayerList::Allies, ListOp::Remove(other));
}

/// `RemovePatrolGroup(group)`: out of `mPatrolGroups`, dereferenced.
pub fn remove_patrol_group<H: ListHost + ?Sized>(h: &mut H, p: u64, group: u64) {
    let n = h.list_len(p, PlayerList::Patrols);
    if let Some(i) = (0..n).find(|&i| h.list_at(p, PlayerList::Patrols, i) == group) {
        h.list_op(p, PlayerList::Patrols, ListOp::EraseAt(i));
    }
    h.pg_dereference(group);
}

/// Loading can unload media and re-enter the game. Re-read the list after each callback.
pub trait UnitLoader {
    fn next_unit(&mut self, player: u64, previous: u64) -> u64;
    fn finish_load(&mut self, unit: u64, version: (i32, i32));
}

#[cfg(not(test))]
pub struct LoadUnits<'a>(pub &'a dyn crate::world::game_hooks::GameWorld);

#[cfg(not(test))]
impl UnitLoader for LoadUnits<'_> {
    fn next_unit(&mut self, player: u64, previous: u64) -> u64 {
        super::player_units::next(self.0, player, previous)
    }
    fn finish_load(&mut self, unit: u64, (major, minor): (i32, i32)) {
        crate::units::unit_calls::game::finish_load(self.0, unit, major, minor);
    }
}

/// `FinishUnitsLoad(major, minor)`: each unit's `FinishLoad` in list order.
pub fn finish_units_load<H: UnitLoader + ?Sized>(h: &mut H, p: u64, major: i32, minor: i32) {
    let mut u = h.next_unit(p, 0);
    while u != 0 {
        h.finish_load(u, (major, minor));
        u = h.next_unit(p, u);
    }
}

/// `LoadAllClassMedia`: each class with media loads its class media and is recorded for the unload.
pub fn load_all_class_media<H: RestHost + ?Sized>(h: &mut H, p: u64) {
    let mut previous = None;
    while let Some(media) = h.loaded_media(p, previous) {
        h.load_media(media);
        previous = Some(media);
    }
}

/// `UnloadAllClassMedia`: the recorded classes' class media unloaded, the record emptied.
pub fn unload_all_class_media<H: ListHost + ?Sized>(h: &mut H, p: u64) {
    let mut i = 0;
    while i < h.list_len(p, PlayerList::SoundClasses) {
        let unit_type = h.list_at(p, PlayerList::SoundClasses, i);
        h.unload_media(unit_type as usize);
        i += 1;
    }
    h.list_clear(p, PlayerList::SoundClasses);
}

#[derive(Debug, PartialEq, Eq)]
enum GoalFinish {
    Computer,
    Done,
    Leave(u64),
}

/// The computer player's override and group callbacks run only after the
/// queue read and the plain player's detach flag update have finished.
fn unit_goal_done(world: &mut crate::World, player: u64, unit: u64) -> GoalFinish {
    if world.player_by_handle(player).is_some_and(crate::world::Player::is_computer) {
        return GoalFinish::Computer;
    }
    let Some(u) = super::rec::unit_mut_in(world, unit) else { return GoalFinish::Done };
    u.complex.mIsDetachedFromAI = false;
    if u.owned_goal_queue(0).is_some_and(|q| q.len() > 1) || !u.complex.mCitizenBuildQueue.is_empty() {
        return GoalFinish::Done;
    }
    u.complex.mActiveGroup.map_or(GoalFinish::Done, |id| GoalFinish::Leave(id.to_raw()))
}

/// Re-read each slot after the preceding town's refresh callback. During
/// live-state repair a free route on the hull can replace the refresh.
pub(super) fn town_needing_refresh(world: &mut crate::World, player: u64, index: usize, adopt: bool) -> Option<u64> {
    let lists = world.player_by_handle(player)?.lists.as_deref()?;
    let &town = lists[PlayerList::Towns].get(index)?;
    if town == 0 || world.towns().get(town).and_then(|t| t.town.mPatrolGroup).is_some() {
        return None;
    }
    if !adopt {
        return Some(town);
    }
    let Some(record) = world.towns().get(town) else { return Some(town) };
    let hull = record.area.area.hull_points();
    let candidate = lists[PlayerList::Patrols].iter().copied().find(|&group| {
        let Some(route) = world.patrol_groups().get_raw(group) else { return false };
        if !route.is_town_patrol()
            || lists[PlayerList::Towns]
                .iter()
                .filter_map(|&t| world.towns().get(t)?.town.mPatrolGroup)
                .any(|id| id.to_raw() == group)
        {
            return false;
        }
        route.points().iter().any(|&unit| {
            let tile = world.units().get_by_handle(unit).map_or((0, 0), |u| (u.rts.mTileX, u.rts.mTileY));
            hull.iter().any(|p| (p.x, p.y) == tile)
        })
    });
    let Some(group) = candidate else { return Some(town) };
    world.towns_mut().get_mut(town).expect("live town").town.mPatrolGroup = crate::ids::PatrolGroupId::from_raw(group);
    world.patrol_groups_mut().get_raw_mut(group).expect("live town patrol").retain();
    None
}

/// Normal refresh skips computer players, but save repair must visit their
/// towns too. Both use the initial length and reread each slot after callbacks.
#[derive(Clone, Copy)]
pub(super) enum TownRefresh {
    Normal,
    Repair { adopt: bool },
}

impl TownRefresh {
    fn next(self, world: &mut crate::World, player: u64, remaining: &mut Option<usize>) -> Option<u64> {
        if remaining.is_none() {
            let pl = world.player_by_handle(player)?;
            if matches!(self, Self::Normal) && pl.kind.mKind == super::player_kind::EeUnitsPlayerKindTag::Computer {
                return None;
            }
            *remaining = Some(pl.lists.as_deref().expect("live player for mLists")[PlayerList::Towns].len());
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

    #[cfg(not(test))]
    pub(super) fn run(self, owner: &dyn crate::world::game_hooks::GameWorld, player: u64) {
        let mut remaining = None;
        while let Some(town) = owner.update(|world| self.next(world, player, &mut remaining)) {
            super::player_native::refresh_town_in(owner, town);
        }
    }
}

#[derive(Clone, Copy)]
pub enum WonderChange {
    Restart { other: u64 },
    Delay(i32),
}

impl WonderChange {
    pub(super) fn update(self, world: &mut crate::World, player: u64) {
        match self {
            Self::Restart { other } => {
                let time = crate::world::WorldView::from_world(world).map_or(0, |view| view.game_time() as u32);
                for handle in [other, player] {
                    Self::apply(world, handle, |_| time);
                }
            }
            Self::Delay(amount) => Self::apply(world, player, |start| start.wrapping_add(amount as u32)),
        }
    }
    fn apply(world: &mut crate::World, player: u64, change: impl Fn(u32) -> u32) {
        let Some(lists) = world.player_by_handle(player).and_then(|p| p.lists.as_deref()) else { return };
        for unit in lists[PlayerList::Wonders].clone() {
            if let Some(wonder) = world.units_mut().get_by_handle_mut(unit) {
                let start = &mut wonder.complex.mCloaked;
                *start = change(*start);
            }
        }
    }
}

/// `ResetWonderTimers(other)`: both players' wonders (the other's first) restart at the game time.
pub fn reset_wonder_timers<H: RestHost + ?Sized>(h: &mut H, p: u64, other: u64) {
    h.change_wonders(p, WonderChange::Restart { other });
}

pub fn delay_wonder_timers<H: RestHost + ?Sized>(h: &mut H, p: u64, amount: i32) {
    h.change_wonders(p, WonderChange::Delay(amount));
}

/// `SetAllResources(value)`: resources 2..6.
pub fn set_all_resources(world: &mut crate::World, player: u64, value: i32) {
    world.player_by_handle_mut(player).expect("resource owner").saved.mResourceCaps[2..7].fill(value);
}

pub trait UnitRemoval {
    fn remove_from_tile(&mut self, unit: u64);
    fn remove_from_region_if_placed(&mut self, unit: u64) -> bool;
    fn remove_influence(&mut self, unit: u64);
    fn influence(&mut self, u: u64) -> i32;
}

/// `RemovingUnit(unit)`: off its tile; when on one, out of its region and the influence table.
pub fn removing_unit<H: UnitRemoval + ?Sized>(h: &mut H, unit: u64) {
    h.remove_from_tile(unit);
    if h.remove_from_region_if_placed(unit) && h.influence(unit) != 0 {
        h.remove_influence(unit);
    }
}

/// Silent results are stored immediately. Keep an owned name across
/// chat delivery and resolve the player's allocation again for the write.
struct GameResult {
    player: u64,
    state: u32,
    announcement: Vec<u8>,
}

impl GameResult {
    fn prepare(world: &mut crate::World, player: u64, state: i32) -> Option<Self> {
        use crate::world::{view::WorldPublication, PlayerView};
        let pl = world.player_by_handle(player).expect("game result player");
        let publication = WorldPublication::for_player(Some(PlayerView::from_player(pl))).read();
        let local = publication.view().and_then(|w| w.current_player()).is_some_and(|p| p.handle() == player);
        if state == 2 && local && world.shared.defeat_guard.prevent_local_defeat() {
            return None;
        }
        let state = state as u32;
        let announce = !local && matches!(state, 1 | 2) && pl.saved.mGameResult != state;
        if !announce {
            world.player_by_handle_mut(player).expect("game result player").saved.mGameResult = state;
            return None;
        }
        let announcement = {
            // Like the original name lookup, only installed slots supply names.
            let installed = world.player_id_of_addr(player as usize).and_then(|id| world.player(id));
            let name = installed.map(|p| p.names.mName.bytes_vec()).unwrap_or_default();
            if pl.is_human() {
                name
            } else {
                let civ = installed.map(|p| p.civilization.mName.bytes_vec()).unwrap_or_default();
                [&civ[..], b" - (", &name[..], b")"].concat()
            }
        };
        Some(Self { player, state, announcement })
    }

    fn store(self, world: &mut crate::World) {
        world.player_by_handle_mut(self.player).expect("game result player").saved.mGameResult = self.state;
    }
}

/// Post the result before committing it. String lookup and the chat queue
/// run outside both the read of the old result and the following write.
#[cfg(not(test))]
pub fn set_game_result(game: &mut game::Game<'_>, player: u64, state: i32) {
    let Some((change, shared)) =
        game.0.update(|world| GameResult::prepare(world, player, state).map(|change| (change, world.shared.clone())))
    else {
        return;
    };
    {
        let name = &change.announcement;
        let id = if change.state == 1 { IDS_PLAYER_IS_VICTORIOUS } else { IDS_PLAYER_HAS_BEEN_DEFEATED };
        let resource = |id: i64| {
            let mut text = ee_base::util::strings::resource_string_for_get(id as u16).unwrap_or_default();
            text.pop();
            text
        };
        let (reason, title) = (resource(id), resource(IDS_MSG_GAME));
        let line = format_s(&reason, name);
        let message = crate::world::ui_posts::ChatMessage::announcement(&shared.data(), [1.0; 3], &title, &line);
        shared.ui.post_chat(message);
    }
    game.0.update(|world| change.store(world));
}

/// `sprintf(out, format, text)` for a format of `%s` and `%%` conversions (each `%s` takes `text`).
pub fn format_s(format: &[u8], text: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(format.len() + text.len());
    let mut i = 0;
    while i < format.len() {
        match (format[i], format.get(i + 1)) {
            (b'%', Some(b's')) => {
                out.extend_from_slice(text);
                i += 2;
            }
            (b'%', Some(b'%')) => {
                out.push(b'%');
                i += 2;
            }
            (c, _) => {
                out.push(c);
                i += 1;
            }
        }
    }
    out
}

/// `kUnitTypeRoboticFarm`, the unit set of buildings whose footprint is never cleared
#[cfg(not(test))]
const TYPE_ROBOTIC_FARM: i32 = 0x33a;
const SET_NO_FOOTPRINT: i64 = 0x4c;

/// `ClearFootprint(building)`: each movable unit standing in the building's tiles (not the building) goes to the first
/// waypoint of its path outside them, else to every free tile of the ring around the building it can stand on, the
/// nearest to the building's top right first (the last one taken wins), its path dropped and idle there.
pub fn clear_footprint<H: FootprintHost + ?Sized>(h: &mut H, building: u64) {
    let Some(footprint) = h.footprint(building) else { return };
    let Footprint { x, y, size, .. } = footprint;
    let right = (size - 1).wrapping_add(x);
    // the GERectangle: bottom, left, right, top
    let (bottom, top, left, right_f) = ((size - 1).wrapping_add(y) as f32, y as f32, x as f32, right as f32);
    let mut units = Vec::new();
    let mut tiles = Vec::new();
    h.units_in_rectangle(&footprint.recording, [left, top, right_f, bottom], &mut units);
    for u in units {
        let Some(unit) = h.movable_complex(u, building) else { continue };
        if let Some(point) = h.advance_outside(unit, [left, top, right_f, bottom]) {
            h.move_unit_to(unit, FootprintTarget::Waypoint(point));
            continue;
        }
        h.block_ring(&footprint, &mut tiles);
        // std::sort by EETileDistanceLess(right, y) (MSVC's: the ties' order is its)
        let d = |t: &[i32; 2]| {
            let (dy, dx) = (y.wrapping_sub(t[1]), right.wrapping_sub(t[0]));
            dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy))
        };
        crate::units::msvc_sort::sort_by(&mut tiles, |a, b| d(a) < d(b));
        for &[tx, ty] in &tiles {
            let Some(valid) = h.free_tile(unit, (tx, ty)) else { continue };
            h.move_unit_to(unit, FootprintTarget::Ring { tile: [tx, ty], valid });
            h.drop_path(unit);
            h.start_idle(unit);
            h.action_changed(unit);
        }
    }
}

/// The file loader can replace the tree. Bind the installed generation only
/// when it succeeds, and use that tree's own player for the epoch statistic.
fn restore_epochs(
    world: &mut crate::World,
    player: u64,
    (start, end): (i32, i32),
) -> Option<(crate::tech::nodes::BoundTree, u64)> {
    let id = crate::tech::nodes::active_tree(world, player)?;
    let tree = crate::tech::nodes::BoundTree::resolve(world, id)?;
    let fields = world.tech_mut().tree_fields_mut(id);
    fields.mStartEpoch = start;
    fields.mEndEpoch = end;
    fields.mCurrentEpoch = start;
    Some((tree, fields.mPlayer.raw() as u64))
}

/// Only these operations can reenter the simulation during editor reload.
trait ReloadHost {
    fn save_tree(&mut self, tree: crate::ids::TechTreeId, file: &mut MemoryFile);
    fn copy_database(&mut self, tree: crate::ids::TechTreeId);
    fn refresh_upgrades(&mut self, player: u64);
    fn load_tree(&mut self, tree: crate::ids::TechTreeId, file: &mut MemoryFile) -> i32;
    fn apply_research(&mut self, tree: crate::tech::nodes::BoundTree, research: bool);
    fn unload_player_class(&mut self, player: u64, class: i32);
}

enum ReloadStep {
    Capture,
    Reset,
    Bind,
    Load,
    Restore,
}

enum ReloadWork {
    Save(crate::ids::TechTreeId),
    Copy(crate::ids::TechTreeId),
    Refresh,
    Load(crate::ids::TechTreeId),
    Apply(Option<crate::tech::nodes::BoundTree>),
}

/// The editor keeps only the original media order and epoch range across
/// callbacks. The player's installed tree can change at every boundary.
pub struct TechTreeReload {
    player: u64,
    epoch_range: (i32, i32),
    media: Vec<i32>,
}

impl TechTreeReload {
    fn capture(&mut self, world: &crate::World) {
        // Media belongs to this allocation, even if a different player
        // currently occupies its slot and supplies the serialized tree.
        let Some(tree) = world.player_by_handle(self.player).and_then(|p| p.objects.mTechnologies) else { return };
        let store = world.tech();
        let fields = store.tree_fields(tree);
        self.epoch_range = (fields.mStartEpoch, fields.mEndEpoch);
        self.media = store
            .node_keys(tree, None)
            .filter_map(|id| store.tree_get(tree, id))
            .filter(|&n| store.fields(n).mIsUnitMediaLoaded)
            .filter_map(|n| store.node_data(n).map(|d| d.fields.mUnitClass))
            .collect();
    }

    fn advance(&mut self, world: &mut crate::World, mut step: ReloadStep) -> ReloadWork {
        use crate::tech::nodes::active_tree;
        loop {
            step = match step {
                ReloadStep::Capture => {
                    self.capture(world);
                    if let Some(tree) = active_tree(world, self.player) {
                        return ReloadWork::Save(tree);
                    }
                    ReloadStep::Reset
                }
                ReloadStep::Reset => {
                    super::player_units::share_bonus_in(world, true);
                    if let Some(tree) = world.player_by_handle(self.player).and_then(|p| p.objects.mTechnologies) {
                        return ReloadWork::Copy(tree);
                    }
                    ReloadStep::Bind
                }
                ReloadStep::Bind => {
                    super::player_body::finish_editor_reset(world, self.player);
                    return ReloadWork::Refresh;
                }
                ReloadStep::Load => {
                    if let Some(tree) = active_tree(world, self.player) {
                        return ReloadWork::Load(tree);
                    }
                    ReloadStep::Restore
                }
                ReloadStep::Restore => {
                    let restored = restore_epochs(world, self.player, self.epoch_range).map(|(tree, player)| {
                        super::player_stats::series(player, 0xc).set_in(world, self.epoch_range.0);
                        tree
                    });
                    return ReloadWork::Apply(restored);
                }
            }
        }
    }

    #[cfg(not(test))]
    pub fn run(
        owner: &dyn crate::world::game_hooks::GameWorld,
        player: u64,
        skip_research: bool,
        refresh: impl FnOnce(u64),
    ) {
        Self::run_with(owner, &mut game::Reload(owner), player, skip_research, refresh)
    }

    fn run_with(
        owner: &dyn crate::world::game_hooks::GameWorld,
        host: &mut impl ReloadHost,
        player: u64,
        skip_research: bool,
        refresh: impl FnOnce(u64),
    ) {
        let mut reload = Self { player, epoch_range: (0, 0), media: Vec::new() };
        let mut file = MemoryFile::new(ee_base::fs::EeFsMemFile::new(1000, true, 1));
        let mut step = ReloadStep::Capture;
        let mut refresh = Some(refresh);
        loop {
            step = match owner.update(|world| reload.advance(world, step)) {
                ReloadWork::Save(tree) => {
                    host.save_tree(tree, &mut file);
                    ReloadStep::Reset
                }
                ReloadWork::Copy(tree) => {
                    host.copy_database(tree);
                    ReloadStep::Bind
                }
                ReloadWork::Refresh => {
                    host.refresh_upgrades(player);
                    refresh.take().expect("single editor refresh")(player);
                    file.state_mut().set_position(0, 0);
                    ReloadStep::Load
                }
                ReloadWork::Load(tree) => {
                    if host.load_tree(tree, &mut file) != 0 {
                        break;
                    }
                    ReloadStep::Restore
                }
                ReloadWork::Apply(tree) => {
                    if let Some(tree) = tree {
                        host.apply_research(tree, !skip_research);
                    }
                    break;
                }
            };
        }
        for class in reload.media {
            host.unload_player_class(player, class);
        }
    }
}

/// `CheckButtonsPreloaded(class)` (`buttons`) and `LoadUnitClassMedia(class)` (which loads nothing): a warning for
/// the media dump when the class's buttons (media) were not preloaded for the player.
pub fn media_check<H: MediaCheck + ?Sized>(h: &mut H, p: u64, class: i32, buttons: bool) {
    if let Some(text) = h.missing_media(p, class, buttons) {
        h.media_warning(p, text);
    }
}

/// The warning's text, NUL-terminated (the original's `sprintf`; the id as `%ld`).
pub fn media_warning(name: &[u8], buttons: bool, id: u32) -> Vec<u8> {
    let mut text = b"The unit ".to_vec();
    text.extend_from_slice(name);
    let kind: &[u8] = if buttons { b" BUTTONS might" } else { b" might" };
    text.extend_from_slice(kind);
    let id = id as i32;
    text.extend(format!(" not have been preloaded for player {id} - have a programmer verify this.\n\0").bytes());
    text
}

/// A walk stops at the first part whose flag already has the desired value.
pub trait CloakHost {
    fn change_cloakable(&mut self, unit: u64, value: bool) -> bool;
    fn change_cloaked(&mut self, unit: u64, value: bool) -> bool;
    fn next_part(&mut self, unit: u64) -> u64;
}

impl CloakHost for crate::world::unit::Units {
    fn change_cloakable(&mut self, unit: u64, value: bool) -> bool {
        let Some(u) = self.get_by_handle_mut(unit).filter(|u| u.complex.mIsCloakable != value) else {
            return false;
        };
        u.complex.mIsCloakable = value;
        true
    }
    fn change_cloaked(&mut self, unit: u64, value: bool) -> bool {
        let Some(u) = self.get_by_handle_mut(unit).filter(|u| u.complex.mIsCloaked != value) else {
            return false;
        };
        u.complex.mIsCloaked = value;
        true
    }
    fn next_part(&mut self, unit: u64) -> u64 {
        self.get_by_handle(unit).map_or(0, |u| self.handle_of_opt(u.complex.mNextPart))
    }
}

/// `EEComplexUnit::SetCloakableChain(value)`: the unit and its following parts cloakable or not (a part already so
/// stops the walk); turning it off uncloaks them.
pub fn set_cloakable_chain<H: CloakHost + ?Sized>(h: &mut H, unit: u64, value: bool) {
    if h.change_cloakable(unit, value) {
        let next = h.next_part(unit);
        if next != 0 {
            set_cloakable_chain(h, next, value);
        }
    }
    if !value {
        set_cloaked_chain(h, unit, false);
    }
}

/// `EEComplexUnit::SetCloakedChain(value)`: the unit and its following parts cloaked or not (a part already so stops
/// the walk).
pub fn set_cloaked_chain<H: CloakHost + ?Sized>(h: &mut H, unit: u64, value: bool) {
    if !h.change_cloaked(unit, value) {
        return;
    }
    let next = h.next_part(unit);
    if next != 0 {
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
    pub(super) fn apply_in(self, units: &mut crate::world::unit::Units, unit: u64) {
        match self {
            Self::Opacity(value) => super::uca_air::set_opacity(units, unit, value),
            Self::Cloakable(on) => set_cloakable_chain(units, unit, on),
            Self::Cloaked(on) => set_cloaked_chain(units, unit, on),
        }
    }
}

pub(super) fn camouflage_timer(units: &mut crate::world::unit::Units, target: u64, timer: Option<u32>) {
    if timer.is_none() {
        CloakChange::Cloakable(false).apply_in(units, target);
        CloakChange::Cloaked(false).apply_in(units, target);
    }
    if let Some(unit) = units.get_by_handle_mut(target) {
        unit.complex.mCamouflageTimer = timer.unwrap_or(0);
        if timer.is_none() {
            unit.complex.mU32C = 0;
        }
    }
}

/// `KillHerdUnits(herd, killed)`: the herd's units, the last first, killed.
pub fn kill_herd_units<H: RestHost + ?Sized>(h: &mut H, members: &[u64], killed: bool) {
    for &u in members.iter().rev() {
        h.kill_herd_unit(u, killed);
    }
}

/// Owned report rows. No file operations run while a player, upgrade or unit is borrowed.
pub struct MediaReport {
    pub players: Vec<Option<PlayerMedia>>,
    pub leaks: Vec<LeakedUnit>,
}

pub struct LeakedUnit {
    pub tile: [i32; 2],
    pub id: u32,
    pub command: u32,
    pub growth: f32,
    pub class_name: String,
}

pub struct PlayerMedia {
    id: i32,
    name: Vec<u8>,
    counts: Vec<(String, i32)>,
    warnings: Vec<std::ffi::CString>,
}

impl PlayerMedia {
    fn capture(w: &crate::World, handle: u64) -> Option<Self> {
        let player = w.player_by_handle(handle)?;
        // The name follows the installed slot, even if the header currently
        // refers to a staged player. Media counts and warnings use the handle.
        let name = w
            .player_id_of_addr(handle as usize)
            .and_then(|slot| w.player(slot))
            .map(|p| p.names.mName.bytes_vec())
            .unwrap_or_default();
        let counts = player
            .objects
            .upgrades
            .iter()
            .filter_map(|&handle| {
                let upgrade = w.upgrade(handle)?;
                let count = upgrade.fields.mMediaCount;
                if count <= 0 {
                    return None;
                }
                let class = w.class(upgrade.class_id()?)?;
                Some((class.name_str().to_owned(), count))
            })
            .collect();
        let warnings = player.lists.as_deref().expect("live player for mLists").warnings.clone();
        Some(Self { id: player.raw_id() as i32, name, counts, warnings })
    }

    pub fn write(&self, mut write: impl FnMut(&[u8])) {
        let head = format!("Media Information For Player {}, The Players Name is ", self.id);
        write(&[head.as_bytes(), &self.name, b"\n\n"].concat());
        for (name, count) in &self.counts {
            write(format!("\t{name} has a media count of {count}\n").as_bytes());
        }
        write(b"\n\n\t\tMedia that might not have been loaded correctly:\n");
        for warning in &self.warnings {
            let mut line = b"\t\t".to_vec();
            line.extend_from_slice(warning.as_bytes());
            write(&line);
        }
    }
}

struct CaptureMedia<'a> {
    players: &'a [u64],
    leaks: bool,
}

impl super::player::PlayerQuery for CaptureMedia<'_> {
    type Output = MediaReport;
    fn read(self, w: &crate::World, _: u64) -> MediaReport {
        let players = self.players.iter().map(|&handle| PlayerMedia::capture(w, handle)).collect();
        let mut leaks = Vec::new();
        if self.leaks {
            for (_, entry) in w.units().entries().filter(|(_, e)| e.pooled) {
                let unit = &entry.unit;
                let class_name = unit
                    .unit
                    .mUnitClass
                    .and_then(|id| w.class(id))
                    .map(|c| c.name_str().to_owned())
                    .unwrap_or_default();
                leaks.push(LeakedUnit {
                    tile: [unit.rts.mTileX, unit.rts.mTileY],
                    id: unit.rts.mUnitID,
                    command: crate::units::script::command_kind(w, unit.complex.mCommand),
                    growth: unit.complex.mGrowth,
                    class_name,
                });
            }
            // The pool diagnostic walks allocated slots from last to first.
            leaks.reverse();
        }
        MediaReport { players, leaks }
    }
}

impl MediaReport {
    pub fn capture(owner: &dyn crate::world::game_hooks::GameWorld, players: &[u64], leaks: bool) -> Self {
        use super::player::PlayerQuery;
        owner.inspect(|w| CaptureMedia { players, leaks }.read(w, 0))
    }
}

/// Repair resolves the unit's owner and retains each member once. This
/// cannot call unit teardown, so the roster and holder change together.
pub(super) fn add_to_repatrol(world: &mut crate::World, unit: u64) {
    let Some(id) = world.units().id_of_handle(unit) else { return };
    let Some(owner) = world.units().get(id).and_then(|u| u.rts.mPlayer) else { return };
    let player = world.player_handle(owner);
    let Some(lists) = world.player_by_handle_mut(player).and_then(|pl| pl.lists.as_deref_mut()) else { return };
    if !lists[PlayerList::Repatrol].contains(&unit) {
        lists[PlayerList::Repatrol].push(unit);
        world.units_mut().add_holder(id);
    }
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
pub fn dead_unit_statistic(category: u64, family: u64, unit_type: u64, max_velocity: f32) -> i32 {
    const AMBIENT: u64 = 0;
    const RESOURCE: u64 = 1;
    const LAND_CITIZEN: u64 = 6;
    const PROJECTILE: u64 = 9;
    const BOMB: u64 = 0xb;
    const MISSILE: u64 = 0xc;
    const TORPEDO: u64 = 0x14;
    const NAVAL_CITIZEN: u64 = 0x16;
    const FAMILY_HERO: u64 = 8;
    const FAMILY_ANIMAL: u64 = 0x11;
    const TYPE_PATH_POINT: u64 = 0xdf;
    if category == RESOURCE || category == AMBIENT || family == FAMILY_ANIMAL || unit_type == TYPE_PATH_POINT {
        return 0;
    }
    if category == LAND_CITIZEN || category == NAVAL_CITIZEN {
        14
    } else if family == FAMILY_HERO {
        15
    } else if ![PROJECTILE, MISSILE, BOMB, TORPEDO].contains(&category) && max_velocity > 0.0 {
        13
    } else {
        0
    }
}

pub(super) fn death_series(world: &crate::World, unit: u64) -> i32 {
    let Some(u) = crate::world::UnitView::from_world_handle(world, unit) else { return 0 };
    let Some(c) = u.class_in(world) else { return 0 };
    let velocity = u.stats().map_or(0.0, |s| s.upgrade().fields.mMaxVelocity);
    dead_unit_statistic(c.category(), c.family(), c.unit_type(), velocity)
}

pub fn wonder_time(world: &crate::World, player: u64, index: usize) -> i32 {
    world
        .player_by_handle(player)
        .and_then(|p| p.lists.as_deref())
        .and_then(|lists| lists[PlayerList::Wonders].get(index))
        .and_then(|&wonder| world.units().get_by_handle(wonder))
        .map_or(0, |u| u.complex.mCloaked as i32)
}

#[cfg(not(test))]
pub mod game {
    /// Finish the queue edit before re-entering the group or computer player.
    pub(crate) fn finish_goal_in(owner: &dyn crate::world::game_hooks::GameWorld, player: u64, unit: u64) {
        match owner.update(|world| unit_goal_done(world, player, unit)) {
            GoalFinish::Computer => crate::cp::player_game::unit_goal_done_in(owner, player, unit),
            GoalFinish::Done => {}
            GoalFinish::Leave(group) => {
                crate::units::group_obj::remove_unit(
                    &mut crate::units::group_host::GameGroups::for_owner(owner),
                    std::ptr::with_exposed_provenance_mut(group as usize),
                    unit,
                );
            }
        }
    }

    use super::*;
    use crate::units::patrol_group::game_dereference;

    use crate::units::rec;

    pub(super) struct Reload<'a>(pub(super) &'a dyn crate::world::game_hooks::GameWorld);

    impl ReloadHost for Reload<'_> {
        fn save_tree(&mut self, id: crate::ids::TechTreeId, file: &mut MemoryFile) {
            ee_base::fs::FileHandle::lend_memory(file, |file| {
                crate::tech::nodes::save_player_tree_in(self.0, id, crate::units::player_save::SaveCtx::of(file))
            });
        }
        fn copy_database(&mut self, tree: crate::ids::TechTreeId) {
            crate::tech::tree_objects::copy_database_in(self.0, tree);
        }
        fn load_tree(&mut self, id: crate::ids::TechTreeId, file: &mut MemoryFile) -> i32 {
            ee_base::fs::FileHandle::lend_memory(file, |file| {
                crate::tech::nodes::load_player_tree_in(
                    self.0,
                    id,
                    crate::units::player_save::SaveCtx::of(file),
                    crate::save_versions::CURRENT,
                )
            })
        }
        fn apply_research(&mut self, tree: crate::tech::nodes::BoundTree, research: bool) {
            tree.walk_in(self.0).apply_saved_state(true, research);
        }
        fn unload_player_class(&mut self, player: u64, class: i32) {
            crate::units::host_fwd::player_class_media(
                self.0,
                player,
                class,
                crate::units::upgrade_media::EE_UNITS_UPGRADE_MEDIA_UNLOAD,
            );
        }
        fn refresh_upgrades(&mut self, p: u64) {
            crate::units::selection::refresh_upgrades(&mut crate::units::group_host::GameGroups::for_owner(self.0), p);
        }
    }

    pub struct Game<'a>(pub &'a dyn crate::world::game_hooks::GameWorld);

    pub(in crate::units) struct RemoveUnit<'a>(pub(in crate::units) &'a dyn crate::world::game_hooks::GameWorld);

    impl UnitRemoval for RemoveUnit<'_> {
        fn remove_from_tile(&mut self, unit: u64) {
            let class = crate::units::cu_fwd_view::class_for(self.0, unit);
            crate::units::uck_dispatch::game::tile_membership(self.0, class, unit, false);
        }
        fn remove_from_region_if_placed(&mut self, unit: u64) -> bool {
            let Some(class) = rec::with_unit_and_class_in(self.0, unit, |_, unit, class| {
                unit.rts.mTileNode.map(|_| class.map_or(0, crate::world::UnitClass::as_handle))
            })
            .flatten() else {
                return false;
            };
            crate::units::uck_dispatch::game::region_membership(self.0, class, unit, false);
            true
        }
        fn remove_influence(&mut self, unit: u64) {
            crate::units::host_fwd::update_influence_in(self.0, unit, crate::cp::influence::InfluenceChange::Remove);
        }
        fn influence(&mut self, unit: u64) -> i32 {
            rec::with_unit_and_class_in(self.0, unit, |_, _, class| class.map_or(0, |c| c.fields.mInfluence))
                .unwrap_or(0)
        }
    }

    pub(in crate::units) struct ClearFootprint<'a>(pub(in crate::units) &'a dyn crate::world::game_hooks::GameWorld);
    impl FootprintHost for ClearFootprint<'_> {
        fn advance_outside(&mut self, unit: u64, bounds: [f32; 4]) -> Option<[f32; 3]> {
            crate::units::step::UnitStep::for_owner(self.0, unit, |step| {
                crate::units::waypoints::advance_outside(rec::unit_mut_in(step.world, unit)?, bounds)
            })
        }
        fn free_tile(&mut self, unit: u64, (x, y): (i32, i32)) -> Option<bool> {
            // The original occupancy check used the published map. The movement
            // check additionally requires that map to be the active one.
            let (valid, record, tile, recording) = self.0.inspect(|w| {
                super::super::player_units::UnitQuery::Unit(unit).read_in(w, |world, unit| {
                    let map = crate::world::WorldView::from_world(world)?.map()?;
                    let tile = map.tile(x.into(), y.into())?;
                    if !tile.as_tile().is_units_empty() {
                        return None;
                    }
                    let valid = map.as_map().terrain.is_valid_tile(x as u32, y as u32);
                    let active = world.map().is_some_and(|m| m.as_handle() == map.handle());
                    let record = crate::units::uu::UuView(crate::units::uu::unit_record(world, unit));
                    Some((
                        valid,
                        record,
                        if active { tile.handle() } else { 0 },
                        crate::units::uu_note::Session::from_world(world),
                    ))
                })
            })??;
            // Terrain movement and capture can both re-enter the simulation.
            crate::units::uu_ffi::stand_check(self.0, recording, [x, y], unit, record, tile).then_some(valid)
        }
        fn drop_path(&mut self, unit: u64) {
            crate::units::step::UnitStep::for_owner(self.0, unit, |mut step| step.drop_path());
        }
        fn start_idle(&mut self, unit: u64) {
            crate::units::cu_body::start_action(&mut crate::units::cu_body::game::Game::for_owner(self.0), unit, 5000);
        }
        fn action_changed(&mut self, unit: u64) {
            crate::units::uck_kinds::game::action_changed_in(
                self.0,
                crate::units::cu_fwd_view::class_for(self.0, unit),
                unit,
            );
        }
        fn footprint(&mut self, building: u64) -> Option<Footprint> {
            rec::with_unit_and_class_in(self.0, building, |world, unit, class| {
                let class = class?;
                let kind = class.fields.mUnitType;
                if kind == TYPE_ROBOTIC_FARM as u32
                    || crate::app::unit_sets::contains_in(world, SET_NO_FOOTPRINT as usize, kind)
                {
                    return None;
                }
                Some(Footprint {
                    x: unit.rts.mTileX,
                    y: unit.rts.mTileY,
                    size: class.fields.mTileSize,
                    recording: world.shared.recording.clone(),
                })
            })?
        }
        fn movable_complex(&mut self, u: u64, building: u64) -> Option<u64> {
            rec::with_unit_and_class_in(self.0, rec::UnitKey::ComplexOf(u), |_, unit, class| {
                let handle = unit.as_handle();
                if handle == building {
                    return None;
                }
                let fields = &class.expect("a unit has a class").fields;
                crate::units::uu_reads::is_unit_movable(
                    unit.unit.mHitPoints.into(),
                    fields.mCategory.into(),
                    fields.mMaxVelocity,
                )
                .then_some(handle)
            })?
        }
        fn move_unit_to(&mut self, unit: u64, target: FootprintTarget) {
            // The stand check can move the unit. Re-read both its orientation
            // and the published terrain before entering the movement callback.
            let Some((mut matrix, point)) = rec::with_world_unit_in(self.0, unit, |world, _, u| {
                let matrix = u.physical_model.location.m;
                let point = target.point(matrix[2][3], |x, y| {
                    rec::MapSource::Published.select(world).expect("terrain map").terrain.mesh_z(x, y)
                });
                (matrix, point)
            }) else {
                return;
            };
            for (row, value) in matrix.iter_mut().zip(point) {
                row[3] = value;
            }
            crate::units::u12a_small::set_transformation(
                &mut crate::units::cu_body::game::Game::for_owner(self.0),
                unit,
                &matrix,
                true,
            );
        }
        fn units_in_rectangle(
            &mut self,
            recording: &crate::app::capture::Recording,
            b: [f32; 4],
            units: &mut Vec<u64>,
        ) {
            crate::units::uu_ffi::units_in_rectangle(self.0, recording, b, units);
        }
        fn block_ring(&mut self, footprint: &Footprint, tiles: &mut Vec<[i32; 2]>) {
            let Footprint { x, y, size, .. } = *footprint;
            crate::units::uu_ffi::block_ring(self.0, 0, x, y, size, size, tiles, false, true);
        }
    }

    pub struct Lists<'a>(pub &'a dyn crate::world::game_hooks::GameWorld);
    impl ListHost for Lists<'_> {
        fn register_area(&mut self, area: u64) {
            crate::astar::cm_passes::register_player_area_in(self.0, area);
        }
        fn unload_media(&mut self, index: usize) {
            crate::units::uc_media::class_media(self.0, crate::units::uc_media::ClassSource::Slot(index), false);
        }
        fn list_op(&mut self, p: u64, list: PlayerList, op: ListOp) -> u64 {
            crate::units::player_lists::player_op_in(self.0, p, list, op)
        }
        fn list_all(&mut self, p: u64, list: PlayerList) -> Vec<u64> {
            crate::units::player_lists::list_snapshot(self.0, p, list).expect("live player for mLists")
        }
        fn pg_dereference(&mut self, group: u64) {
            game_dereference(self.0, group)
        }
    }
    impl MediaCheck for crate::World {
        fn missing_media(&mut self, player: u64, class: i32, buttons: bool) -> Option<Vec<u8>> {
            use crate::units::player::PlayerQuery;
            crate::units::player_upgrades::MissingMedia { class, buttons }.query_in(self, player)
        }
        fn media_warning(&mut self, p: u64, text: Vec<u8>) {
            {
                let l = self
                    .player_by_handle_mut(p)
                    .and_then(|pl| pl.lists.as_deref_mut())
                    .expect("live player for mLists");
                l.warnings.push(std::ffi::CString::from_vec_with_nul(text).unwrap_or_default());
            }
        }
    }
    pub(crate) struct Towns<'a>(pub(crate) &'a crate::World);
    impl TownSearch for Towns<'_> {
        fn continent_id(&mut self, x: i32, y: i32) -> u16 {
            crate::astar::world_view::RegisteredManager::in_world(self.0)
                .record()
                .expect("the continent manager's record is registered")
                .continent_id_at_in(self.0, ee_base::sparse::TilePoint { x, y })
        }
        fn nearest_town(&mut self, player: u64, point: (i32, i32), continent: Option<u16>) -> u64 {
            use crate::units::player::PlayerQuery;
            NearestTown { point, continent }.query_in(self.0, player)
        }
    }

    impl RemovedUnitOrders for RemoveUnit<'_> {
        fn goal_queues(&mut self, unit: u64) -> u32 {
            crate::units::goals::queue_count(self.0, unit) as u32
        }
        fn clear_goal_queue(&mut self, unit: u64, queue: u32) {
            crate::units::cu_misc::clear_goal_queue(
                &mut crate::units::cu_body::game::Game::for_owner(self.0),
                unit,
                i64::from(queue),
            );
        }
        fn is_complex(&mut self, u: u64) -> bool {
            crate::units::rec::with_unit_in(self.0, u, |v| {
                v.rts.mObjectKind.mValue == crate::units::kinds::EE_OBJECT_COMPLEX_UNIT
            })
            .unwrap_or(false)
        }
    }

    impl RestHost for Game<'_> {
        fn loaded_media(&mut self, player: u64, previous: Option<LoadedClass>) -> Option<LoadedClass> {
            self.0.update(|w| crate::units::player_upgrades::next_loaded_media(w, player, previous))
        }
        fn load_media(&mut self, media: LoadedClass) {
            crate::units::uc_media::class_media(self.0, crate::units::uc_media::ClassSource::Handle(media.class), true);
        }
        fn change_wonders(&mut self, player: u64, change: WonderChange) {
            self.0.update(|w| change.update(w, player));
        }
        fn kill_herd_unit(&mut self, unit: u64, killed: bool) {
            use crate::units::unit_calls as vc;
            vc::game::kill_for(self.0, unit, killed, false, false);
        }
    }

    /// `EEAddDeadUnitStatistic(unit)` (an `EEComplexUnit*` as its `RTSUnit` address; see [`dead_unit_statistic`]).
    pub fn ee_units_dead_unit_statistic(owner: &dyn crate::world::game_hooks::GameWorld, unit: u64) -> i32 {
        crate::world::RecordRead::scope_for(owner, |t| {
            let Some(u) = crate::units::rec::unit_view(t, unit) else { return 0 };
            let Some(c) = u.class() else { return 0 };
            let velocity: f32 = u.stats().map_or(0.0, |s| s.upgrade().fields.mMaxVelocity);
            dead_unit_statistic(c.category(), c.family(), c.unit_type(), velocity)
        })
    }

    pub use super::CloakChange;
    impl CloakChange {
        pub fn apply_for(self, owner: &dyn crate::world::game_hooks::GameWorld, unit: u64) {
            owner.update(|world| self.apply_in(world.units_mut(), unit));
        }
    }
}

#[cfg(test)]
#[path = "player_rest_tests.rs"]
mod tests;

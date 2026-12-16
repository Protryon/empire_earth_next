//! More of `EEPlayer`'s bodies (the world lane, round 2: were EEPlayer.cpp's): `GetNearestArea`, `GetChecksum`,
//! `GetHerdsOfType`, `RegisterTowns`/`RegisterHerds`, `UnitRemoved`, `RemoveAlly`, `RemovePatrolGroup`,
//! `FinishUnitsLoad`, `LoadAllClassMedia`/`UnloadAllClassMedia`, `UnitGoalDone`, `RefreshTownGroups`, the wonders'
//! timers, `SetAllResources`, `UpdateAirTraffic`, `RemovingUnit`, `SetGameResult` and `AdoptTownPatrol`.
//! [`RestHost`] separates the ordered player operations from their live records and game services.

#![allow(clippy::unnecessary_cast)] // c_long and c_ulong are 32 bits on Windows, 64 on LP64

use crate::units::player_lists::{ListOp, PlayerList};
use crate::units::player_save::EeUnitsPlayerSaved;
use crate::units::player_upgrades::LoadedClass;

/// IDS_MSG_GAME, IDS_PLAYER_HAS_BEEN_DEFEATED, IDS_PLAYER_IS_VICTORIOUS (ee/EEStringIDs.h)
const IDS_MSG_GAME: i64 = 31813;
const IDS_PLAYER_HAS_BEEN_DEFEATED: i64 = 31814;
const IDS_PLAYER_IS_VICTORIOUS: i64 = 31815;

/// Borrow the output only for each append phase. Walking the technology
/// tree can re-enter the host between phases.
pub trait ChecksumTarget {
    fn target(&mut self) -> &mut ee_base::error::checksum::ErrorChecksum;
}

impl ChecksumTarget for ee_base::error::checksum::ErrorChecksum {
    fn target(&mut self) -> &mut Self {
        self
    }
}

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

/// A player's route considered for assignment to one particular town.
pub struct PatrolCandidate {
    pub town: u64,
    pub group: u64,
}

pub trait FootprintHost {
    fn has_waypoints(&mut self, unit: u64) -> bool;
    fn advance_waypoint(&mut self, unit: u64) -> bool;
    fn path_start(&mut self, unit: u64) -> Option<[f32; 3]>;
    /// No result for an occupied or impassable tile. A valid mesh supplies the height.
    fn free_tile(&mut self, unit: u64, tile: (i32, i32)) -> Option<bool>;
    fn drop_path(&mut self, unit: u64);
    fn start_idle(&mut self, unit: u64);
    fn action_changed(&mut self, unit: u64);
    /// The building tile and extent, unless its class needs no footprint clearance.
    fn footprint(&mut self, building: u64) -> Option<Footprint>;
    /// Resolve the complex unit and check its movement class together. Exclude the building itself.
    fn movable_complex(&mut self, u: u64, building: u64) -> Option<u64>;
    fn location_z(&mut self, u: u64) -> f32;
    fn mesh_height(&mut self, x: f32, y: f32) -> f32;
    fn move_unit_to(&mut self, unit: u64, point: [f32; 3]);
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
    fn can_adopt_patrol(&mut self, player: u64, candidate: PatrolCandidate) -> bool;
    fn set_town_patrol(&mut self, town: u64, group: u64);
    fn wonder_start(&mut self, wonder: u64) -> u32;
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
    /// patrol group `g` (patrol_group.rs): referenced, dereferenced, a town's patrol, its points
    fn pg_reference(&mut self, g: u64);
    fn pg_dereference(&mut self, g: u64);
    /// unit `u`'s `mPlayer`
    fn unit_player(&mut self, u: u64) -> u64;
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
    fn rts_checksum(&mut self, player: u64, out: &mut ErrorChecksum);
    fn tech_checksum(&mut self, player: u64) -> u32;
    fn loaded_media(&mut self, player: u64, start: usize) -> Option<LoadedClass>;
    fn load_media(&mut self, player: u64, media: LoadedClass);
    /// Reattach to the AI and return the group to leave when there is no pending work.
    fn finish_goal(&mut self, player: u64, unit: u64) -> GoalFinish;
    fn group_remove(&mut self, group: u64, unit: u64);
    fn change_wonders(&mut self, player: u64, change: WonderChange);
    fn is_local(&mut self, player: u64) -> bool;
    fn is_human(&mut self, player: u64) -> bool;
    fn prevent_defeat(&mut self, local: bool) -> bool;

    fn kill_herd_unit(&mut self, unit: u64, killed: bool);
    /// runs `f` on the player's saved record (`EeUnitsPlayerSaved`)
    fn with_saved_mut(&mut self, p: u64, f: &mut dyn FnMut(&mut EeUnitsPlayerSaved));
    /// unit `u` is an `EEComplexUnit` (`EEUnitCast<EEComplexUnit>`), its `mTileNode` is set, its tile, its class's
    /// `mInfluence`
    fn tile(&mut self, u: u64) -> (i32, i32);
    /// the player's `mPlayerID`; the C string at `text`
    fn player_id(&mut self, p: u64) -> u32;
    type Chat;
    fn chat_result(&mut self, chat: Self::Chat, title: &[u8], line: &[u8]);
    /// the player's `mName` and its civilization's `mName` (`EEPlayer::mCivilization`)
    fn names(&mut self, p: u64) -> (Vec<u8>, Vec<u8>, Self::Chat);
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

fn with_saved<H: RestHost + ?Sized, R>(h: &mut H, p: u64, f: impl FnOnce(&mut EeUnitsPlayerSaved) -> R) -> R {
    let mut f = Some(f);
    let mut out = None;
    h.with_saved_mut(p, &mut |s| {
        if let Some(func) = f.take() {
            out = Some(func(s));
        }
    });
    out.expect("RestHost::with_saved_mut did not invoke callback")
}

/// `GetChecksum(io)`: `RTSPlayer`'s, then the resources and population summed (unsigned), the tech tree's, and the
/// sum as "EEPlayer".
pub fn checksum<H: RestHost + ?Sized>(h: &mut H, p: u64, io: &mut impl ChecksumTarget) {
    h.rts_checksum(p, io.target());
    let (caps, population) = with_saved(h, p, |s| (s.mResourceCaps, s.mPopulationCount));
    let mut sum: u32 = 0;
    for c in caps {
        sum = sum.wrapping_add(c as u32);
    }
    sum = sum.wrapping_add(population as u32);
    let tech = h.tech_checksum(p);
    let out = io.target();
    out.add(b"EETechTree", tech);
    out.add(b"EEPlayer", sum);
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
        self.0.inspect(|world| crate::units::player_units::next_unit_in(world, player, previous).unwrap_or(0))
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
    let mut i = 0;
    while let Some(media) = h.loaded_media(p, i) {
        h.load_media(p, media);
        i = media.index + 1;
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

pub enum GoalFinish {
    Computer,
    Done,
    Leave(u64),
}

/// The computer player's override and group callbacks must run after
/// checking the unit's queues and clearing the plain player's detach flag.
pub fn unit_goal_done<H: RestHost + ?Sized>(h: &mut H, player: u64, unit: u64) -> GoalFinish {
    let outcome = h.finish_goal(player, unit);
    if let GoalFinish::Leave(group) = outcome {
        h.group_remove(group, unit);
    }
    outcome
}

/// Fetch the list entry and patrol link together after each callback.
pub(super) struct UnpatrolledTown(pub usize);
impl crate::units::player::PlayerQuery for UnpatrolledTown {
    type Output = Option<u64>;
    fn read(self, world: &crate::World, player: u64) -> Self::Output {
        let lists = world.player_by_handle(player)?.lists.as_deref()?;
        let &town = lists[PlayerList::Towns].get(self.0)?;
        (town != 0 && world.towns().get(town).and_then(|t| t.town.mPatrolGroup).is_none()).then_some(town)
    }
}

impl crate::units::player::PlayerQuery for PatrolCandidate {
    type Output = bool;
    fn read(self, world: &crate::World, player: u64) -> bool {
        let Some(route) = world.patrol_groups().get_raw(self.group) else { return false };
        if !route.is_town_patrol() || OwnsPatrol(self.group).read(world, player) {
            return false;
        }
        let Some(town) = world.towns().get(self.town) else { return false };
        let hull = town.area.area.hull_points();
        route.points().iter().any(|&unit| {
            let tile = world.units().get_by_handle(unit).map_or((0, 0), |u| (u.rts.mTileX, u.rts.mTileY));
            hull.iter().any(|p| (p.x, p.y) == tile)
        })
    }
}

struct OwnsPatrol(u64);
impl crate::units::player::PlayerQuery for OwnsPatrol {
    type Output = bool;
    fn read(self, world: &crate::World, player: u64) -> bool {
        let lists = world.player_by_handle(player).and_then(|p| p.lists.as_deref()).expect("live player for mLists");
        lists[PlayerList::Towns]
            .iter()
            .filter_map(|&town| world.towns().get(town)?.town.mPatrolGroup)
            .any(|id| id.to_raw() == self.0)
    }
}

/// `RefreshTownGroups`: each town without a patrol group gets one, the last first.
pub fn refresh_town_groups<H: super::player_body::PlayerBodyHost>(h: &mut H, p: u64) {
    let n = h.list_len(p, PlayerList::Towns);
    for i in (0..n).rev() {
        if let Some(town) = h.unpatrolled_town(p, i) {
            h.town_refresh(town);
        }
    }
}

#[derive(Clone, Copy)]
pub enum WonderChange {
    Restart,
    Delay(i32),
}

impl WonderChange {
    pub(super) fn update(self, world: &mut crate::World, player: u64) {
        let Some(lists) = world.player_by_handle(player).and_then(|p| p.lists.as_deref()) else { return };
        let handles = lists[PlayerList::Wonders].clone();
        for unit in handles {
            let time = match self {
                Self::Restart => crate::world::WorldView::from_world(world).map_or(0, |view| view.game_time() as u32),
                Self::Delay(amount) => amount as u32,
            };
            if let Some(wonder) = world.units_mut().get_by_handle_mut(unit) {
                let start = &mut wonder.complex.mCloaked;
                *start = match self {
                    Self::Restart => time,
                    Self::Delay(_) => start.wrapping_add(time),
                };
            }
        }
    }
}

/// `ResetWonderTimers(other)`: both players' wonders (the other's first) restart at the game time.
pub fn reset_wonder_timers<H: RestHost + ?Sized>(h: &mut H, p: u64, other: u64) {
    for player in [other, p] {
        h.change_wonders(player, WonderChange::Restart);
    }
}

pub fn delay_wonder_timers<H: RestHost + ?Sized>(h: &mut H, p: u64, amount: i32) {
    h.change_wonders(p, WonderChange::Delay(amount));
}

/// `SetAllResources(value)`: resources 2..6.
pub fn set_all_resources<H: RestHost + ?Sized>(h: &mut H, p: u64, value: i32) {
    with_saved(h, p, |s| s.mResourceCaps[2..7].fill(value));
}

pub trait UnitRemoval {
    fn remove_from_tile(&mut self, unit: u64);
    fn remove_from_region(&mut self, unit: u64);
    fn remove_influence(&mut self, unit: u64);
    fn on_tile(&mut self, u: u64) -> bool;
    fn influence(&mut self, u: u64) -> i32;
}

/// `RemovingUnit(unit)`: off its tile; when on one, out of its region and the influence table.
pub fn removing_unit<H: UnitRemoval + ?Sized>(h: &mut H, unit: u64) {
    h.remove_from_tile(unit);
    if !h.on_tile(unit) {
        return;
    }
    h.remove_from_region(unit);
    if h.influence(unit) != 0 {
        h.remove_influence(unit);
    }
}

/// `SetGameResult(state)`: a new victory (1) or defeat (2) of a player other than the local one is announced; the
/// state stored (TEST ONLY: the headless simulation never defeats the idle local human).
pub fn set_game_result<H: RestHost + ?Sized>(h: &mut H, p: u64, state: i32) {
    let local = h.is_local(p);
    if state == 2 && h.prevent_defeat(local) {
        return;
    }
    let old = with_saved(h, p, |s| s.mGameResult);
    let announce = if state == 1 { old != 1 } else { state == 2 && old != 2 };
    if announce && !local {
        announce_result(h, p, state == 1);
    }
    with_saved(h, p, |s| s.mGameResult = state as u32);
}

/// The chat log's line of a player's victory or defeat ("--GAME--", the reason with the player's name; a computer
/// player's civilization before its name), white, shown twice the chat log's display time.
pub fn announce_result<H: RestHost + ?Sized>(h: &mut H, p: u64, victory: bool) {
    let id = if victory { IDS_PLAYER_IS_VICTORIOUS } else { IDS_PLAYER_HAS_BEEN_DEFEATED };
    // gResource->GetString: a missing string leaves the text empty
    let resource = |id: i64| {
        let mut t = ee_base::util::strings::resource_string_for_get(id as u16).unwrap_or_default();
        t.pop();
        t
    };
    let (reason, title) = (resource(id), resource(IDS_MSG_GAME));
    let human = h.is_human(p);
    let (player, civ, chat) = h.names(p);
    let name = if human { player } else { [&civ[..], b" - (", &player[..], b")"].concat() };
    h.chat_result(chat, &title, &format_s(&reason, &name));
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

/// `AdoptTownPatrol(town)`: a town patrol no other town holds, with a point on one of the town's hull vertices,
/// becomes the town's (referenced); whether one was found.
pub fn adopt_town_patrol<H: ListHost + ?Sized>(h: &mut H, p: u64, town: u64) -> bool {
    let groups = h.list_len(p, PlayerList::Patrols);
    for g in 0..groups {
        let group = h.list_at(p, PlayerList::Patrols, g);
        if group != 0 && h.can_adopt_patrol(p, PatrolCandidate { town, group }) {
            h.set_town_patrol(town, group);
            h.pg_reference(group);
            return true;
        }
    }
    false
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
        let mut moved = false;
        if h.has_waypoints(unit) {
            while h.advance_waypoint(unit) {
                let Some(point) = h.path_start(unit) else {
                    continue;
                };
                // GERectangle::Contains: the edges included
                if point[0] >= left && point[0] <= right_f && point[1] >= top && point[1] <= bottom {
                    continue;
                }
                h.move_unit_to(unit, point);
                moved = true;
                break;
            }
        }
        if moved {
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
            let mut z = h.location_z(unit);
            let xy = [tx as f32 + 0.5, ty as f32 + 0.5];
            if valid {
                z = h.mesh_height(xy[0], xy[1]);
            }
            let point = [xy[0], xy[1], z];
            h.move_unit_to(unit, point);
            h.drop_path(unit);
            h.start_idle(unit);
            h.action_changed(unit);
        }
    }
}

trait ReloadHost {
    /// the unit classes of the tech tree's nodes whose unit media are loaded (each epoch's nodes in id order), its
    /// epoch range
    fn tree_media(&mut self, p: u64) -> ((i32, i32), Vec<i32>);
    /// `ResetTechTree` (player_body.rs) and `RefreshUpgrades` (selection.rs)
    fn reset_tech_tree(&mut self, p: u64);
    fn refresh_upgrades(&mut self, p: u64);
    fn save_tree(&mut self, player: u64, file: &mut MemoryFile);
    fn load_tree(&mut self, player: u64, file: &mut MemoryFile) -> i32;
    fn remove_shared_bonus(&mut self);
    fn reset_epoch_range(&mut self, player: u64, epochs: (i32, i32));
    fn apply_saved_tech(&mut self, player: u64, research: bool);
    fn unload_player_class(&mut self, player: u64, class: i32);
}

/// The editor refreshes a player's classes, applies purchased civilization
/// effects through the game and then restores research and media. No player
/// borrow spans the application of those effects.
#[must_use = "restore the saved technology tree after applying civilization effects"]
pub struct TechTreeReload {
    player: u64,
    epoch_range: (i32, i32),
    file: ee_base::fs::spec::MemoryFile,
    media: Vec<i32>,
}

impl TechTreeReload {
    #[cfg(not(test))]
    pub fn run(
        owner: &dyn crate::world::game_hooks::GameWorld,
        player: u64,
        skip_research: bool,
        refresh: impl FnOnce(u64),
    ) {
        let host = &mut game::Reload(owner);
        let saved = Self::save_and_reset(host, player);
        refresh(player);
        saved.restore_with(host, skip_research);
    }

    fn save_and_reset<H: ReloadHost + ?Sized>(h: &mut H, p: u64) -> Self {
        let ((start, end), media) = h.tree_media(p);
        let mut file = ee_base::fs::spec::MemoryFile::new(ee_base::fs::EeFsMemFile::new(1000, true, 1));

        h.save_tree(p, &mut file);
        h.remove_shared_bonus();
        h.reset_tech_tree(p);
        h.refresh_upgrades(p);
        Self { player: p, epoch_range: (start, end), file, media }
    }

    fn restore_with<H: ReloadHost + ?Sized>(self, h: &mut H, skip_research: bool) {
        let Self { player: p, epoch_range: (start, end), mut file, media } = self;
        file.state_mut().set_position(0, 0);
        if h.load_tree(p, &mut file) == 0 {
            h.reset_epoch_range(p, (start, end));
            h.apply_saved_tech(p, !skip_research);
        }
        for class in media {
            h.unload_player_class(p, class);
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

/// Resolve each controller again after callbacks from the previous one.
pub fn update_air_traffic(owner: &dyn crate::world::game_hooks::GameWorld, player: u64) {
    for index in 0..4 {
        let id = owner.inspect(|world| {
            crate::units::player::with_player_in(world, crate::units::player::PlayerLookup::SlotOf(player), |pl| {
                pl.objects.mAirTraffic[index]
            })
            .flatten()
        });
        if let Some(id) = id {
            crate::units::atc::host_update(owner, id);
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

/// `AddUnitToRepatrol(unit)`: one of the player's own units into the repatrol list once (referenced).
pub fn add_to_repatrol<H: ListHost + ?Sized>(h: &mut H, p: u64, unit: u64) {
    if unit == 0 || h.unit_player(unit) != p {
        return;
    }
    h.list_add(p, crate::units::player_lists::PlayerList::Repatrol, unit);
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

pub fn wonder_time<H: ListHost + ?Sized>(h: &mut H, p: u64, index: usize) -> i32 {
    let wonder = h.list_at(p, PlayerList::Wonders, index);
    h.wonder_start(wonder as u64) as i32
}

#[cfg(not(test))]
pub mod game {
    use super::super::player_native::PlayerMutation;
    struct PlayerTechChecksum;
    impl crate::units::player::PlayerQuery for PlayerTechChecksum {
        type Output = crate::tech::nodes::TreeChecksum;
        fn read(self, world: &crate::World, player: u64) -> Self::Output {
            crate::tech::nodes::active_tree(world, player)
                .map(|tree| world.tech().tree_checksum(tree))
                .unwrap_or_default()
        }
    }

    /// Finish the queue edit before re-entering the group or computer player.
    pub(crate) fn finish_goal_in(owner: &dyn crate::world::game_hooks::GameWorld, player: u64, unit: u64) {
        match owner.update(|world| FinishGoal { player, unit }.apply_in(world)) {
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

    struct FinishGoal {
        player: u64,
        unit: u64,
    }
    impl PlayerMutation for FinishGoal {
        type Output = GoalFinish;
        fn apply_in(self, world: &mut crate::World) -> GoalFinish {
            if world
                .player_by_handle(self.player)
                .is_some_and(|pl| pl.kind.mKind == crate::units::player_kind::EeUnitsPlayerKindTag::Computer)
            {
                return GoalFinish::Computer;
            }
            let Some(u) = rec::unit_mut_in(world, self.unit) else { return GoalFinish::Done };
            u.complex.mIsDetachedFromAI = false;
            if u.owned_goal_queue(0).is_some_and(|q| q.len() > 1) || !u.complex.mCitizenBuildQueue.is_empty() {
                return GoalFinish::Done;
            }
            u.complex.mActiveGroup.map_or(GoalFinish::Done, |id| GoalFinish::Leave(id.to_raw()))
        }
    }
    use super::*;
    use crate::units::patrol_group::{game_dereference, reference};

    use crate::tech::nodes::ActiveTree;
    use crate::units::rec;

    pub(super) struct Reload<'a>(pub(super) &'a dyn crate::world::game_hooks::GameWorld);

    impl Reload<'_> {
        fn tree_for(&self, player: u64) -> Option<crate::ids::TechTreeId> {
            self.0.inspect(|world| {
                crate::units::player::with_player_in(world, crate::units::player::PlayerLookup::SlotOf(player), |p| {
                    p.objects.mTechnologies
                })
                .flatten()
            })
        }
    }

    impl ReloadHost for Reload<'_> {
        fn save_tree(&mut self, player: u64, file: &mut MemoryFile) {
            if let Some(id) = self.tree_for(player) {
                ee_base::fs::FileHandle::lend_memory(file, |file| {
                    crate::tech::nodes::save_player_tree_in(self.0, id, crate::units::player_save::SaveCtx::of(file))
                });
            }
        }
        fn load_tree(&mut self, player: u64, file: &mut MemoryFile) -> i32 {
            let Some(id) = self.tree_for(player) else { return 0 };
            ee_base::fs::FileHandle::lend_memory(file, |file| {
                crate::tech::nodes::load_player_tree_in(
                    self.0,
                    id,
                    crate::units::player_save::SaveCtx::of(file),
                    crate::save_versions::CURRENT,
                )
            })
        }
        fn remove_shared_bonus(&mut self) {
            self.0.update(|w| crate::units::player_native::PlayerEdit::ShareBonus { remove: true }.apply_in(w));
        }
        fn reset_epoch_range(&mut self, player: u64, (start, end): (i32, i32)) {
            use crate::units::player::PlayerQuery;
            if let Some(tree) = self.0.inspect(|world| ActiveTree.query_in(world, player)) {
                tree.walk_in(self.0).reset_epoch_range(start, end);
            }
        }
        fn apply_saved_tech(&mut self, player: u64, research: bool) {
            use crate::units::player::PlayerQuery;
            if let Some(tree) = self.0.inspect(|world| ActiveTree.query_in(world, player)) {
                tree.walk_in(self.0).apply_saved_state(true, research);
            }
        }
        fn unload_player_class(&mut self, player: u64, class: i32) {
            crate::units::host_fwd::player_class_media(
                self.0,
                player,
                class,
                crate::units::upgrade_media::EE_UNITS_UPGRADE_MEDIA_UNLOAD,
            );
        }
        fn tree_media(&mut self, p: u64) -> ((i32, i32), Vec<i32>) {
            use crate::units::player::PlayerQuery;
            struct LoadedMedia;
            impl PlayerQuery for LoadedMedia {
                type Output = ((i32, i32), Vec<i32>);
                fn read(self, world: &crate::World, player: u64) -> Self::Output {
                    let Some(tree) = world.player_by_handle(player).and_then(|p| p.objects.mTechnologies) else {
                        return Default::default();
                    };
                    let store = world.tech();
                    let fields = store.tree_fields(tree);
                    let media = store
                        .node_keys(tree, None)
                        .filter_map(|id| store.tree_get(tree, id))
                        .filter(|&n| store.fields(n).mIsUnitMediaLoaded)
                        .filter_map(|n| store.node_data(n).map(|d| d.fields.mUnitClass))
                        .collect();
                    ((fields.mStartEpoch, fields.mEndEpoch), media)
                }
            }
            self.0.inspect(|world| LoadedMedia.query_in(world, p))
        }
        fn reset_tech_tree(&mut self, p: u64) {
            crate::units::player_body::reset_tech_tree(&mut crate::units::group_host::GameGroups::for_owner(self.0), p);
        }
        fn refresh_upgrades(&mut self, p: u64) {
            crate::units::selection::refresh_upgrades(&mut crate::units::group_host::GameGroups::for_owner(self.0), p);
        }
    }

    pub struct Game<'a>(pub &'a dyn crate::world::game_hooks::GameWorld);

    pub(in crate::units) struct RemoveUnit<'a>(pub(in crate::units) &'a dyn crate::world::game_hooks::GameWorld);

    impl UnitRemoval for RemoveUnit<'_> {
        fn remove_from_tile(&mut self, unit: u64) {
            let class = self.0.inspect(|world| rec::unit_class_handle_in(world, unit));
            crate::units::uck_dispatch::game::tile_membership(self.0, class, unit, false);
        }
        fn remove_from_region(&mut self, unit: u64) {
            let class = self.0.inspect(|world| rec::unit_class_handle_in(world, unit));
            crate::units::uck_dispatch::game::region_membership(self.0, class, unit, false);
        }
        fn remove_influence(&mut self, unit: u64) {
            crate::units::host_fwd::update_influence_in(self.0, unit, crate::cp::influence::InfluenceChange::Remove);
        }
        fn on_tile(&mut self, unit: u64) -> bool {
            rec::with_unit_in(self.0, unit, |u| u.rts.mTileNode.is_some()).unwrap_or(false)
        }
        fn influence(&mut self, unit: u64) -> i32 {
            rec::with_unit_and_class_in(self.0, unit, |_, _, class| class.map_or(0, |c| c.fields.mInfluence))
                .unwrap_or(0)
        }
    }

    pub(in crate::units) struct ClearFootprint<'a>(pub(in crate::units) &'a dyn crate::world::game_hooks::GameWorld);
    impl FootprintHost for ClearFootprint<'_> {
        fn has_waypoints(&mut self, unit: u64) -> bool {
            rec::with_unit_in(self.0, unit, |u| u.waypoints.as_deref().is_some_and(|w| !w.is_empty())).unwrap_or(false)
        }
        fn advance_waypoint(&mut self, unit: u64) -> bool {
            crate::units::waypoints::advance_waypoint_in(self.0, unit)
        }
        fn path_start(&mut self, unit: u64) -> Option<[f32; 3]> {
            rec::with_unit_in(self.0, unit, |u| u.waypoints.as_deref()?.path_start().map(|(point, _)| point))?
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
                self.0.inspect(|w| rec::unit_class_handle_in(w, unit)),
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
        fn move_unit_to(&mut self, unit: u64, point: [f32; 3]) {
            // Keep the original orientation. Release the read before tile updates.
            let mut matrix = rec::with_unit_in(self.0, unit, |u| u.physical_model.location.m).unwrap_or([[0.; 4]; 4]);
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
        fn mesh_height(&mut self, x: f32, y: f32) -> f32 {
            self.0.inspect(|w| rec::MapSource::Published.select(w).expect("terrain map").terrain.mesh_z(x, y))
        }
        fn location_z(&mut self, u: u64) -> f32 {
            crate::units::rec::with_unit_in(self.0, u, |v| v.physical_model.location.m[2][3]).unwrap_or(0.0)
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
        fn can_adopt_patrol(&mut self, player: u64, candidate: PatrolCandidate) -> bool {
            use crate::units::player::PlayerQuery;
            self.0.inspect(|world| candidate.query_in(world, player))
        }
        fn set_town_patrol(&mut self, town: u64, group: u64) {
            self.0.update(|w| {
                crate::astar::objects::with_town_fields_mut_in(w, town, |t| {
                    t.mPatrolGroup = crate::ids::PatrolGroupId::from_raw(group)
                });
            });
        }
        fn wonder_start(&mut self, wonder: u64) -> u32 {
            self.0.inspect(|w| rec::unit_in(w, wonder).map_or(0, |u| u.complex.mCloaked as u32))
        }
        fn list_op(&mut self, p: u64, list: PlayerList, op: ListOp) -> u64 {
            crate::units::player_lists::player_op_in(self.0, p, list, op)
        }
        fn list_all(&mut self, p: u64, list: PlayerList) -> Vec<u64> {
            self.0
                .inspect(|world| crate::units::player_lists::with_player_lists_in(world, p, |l| l[list].clone()))
                .expect("live player for mLists")
        }
        fn pg_reference(&mut self, group: u64) {
            reference(self.0, group)
        }
        fn pg_dereference(&mut self, group: u64) {
            game_dereference(self.0, group)
        }
        fn unit_player(&mut self, u: u64) -> u64 {
            self.0.inspect(|w| rec::unit_in(w, u).map_or(0, |unit| rec::player_handle_in(w, unit.rts.mPlayer)))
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
        fn rts_checksum(&mut self, player: u64, out: &mut ErrorChecksum) {
            self.0.inspect(|w| {
                crate::units::player::with_player_in(w, crate::units::player::PlayerLookup::SlotOf(player), |p| {
                    crate::units::player_units::checksum(p, out)
                })
            });
        }
        fn tech_checksum(&mut self, player: u64) -> u32 {
            use crate::units::player::PlayerQuery;
            self.0.inspect(|w| PlayerTechChecksum.query_in(w, player)).verified()
        }
        fn loaded_media(&mut self, player: u64, start: usize) -> Option<LoadedClass> {
            use crate::units::player::PlayerQuery;
            self.0.inspect(|w| crate::units::player_upgrades::LoadedMedia(start).query_in(w, player))
        }
        fn load_media(&mut self, player: u64, media: LoadedClass) {
            use crate::units::player_native::PlayerMutation;
            crate::units::uc_media::class_media(self.0, crate::units::uc_media::ClassSource::Handle(media.class), true);
            self.0.update(|w| crate::units::player_upgrades::RecordLoadedClass { player, media }.apply_in(w));
        }
        fn finish_goal(&mut self, player: u64, unit: u64) -> GoalFinish {
            self.0.update(|w| FinishGoal { player, unit }.apply_in(w))
        }
        fn group_remove(&mut self, group: u64, unit: u64) {
            crate::units::group_obj::remove_unit(
                &mut crate::units::group_host::GameGroups::for_owner(self.0),
                std::ptr::with_exposed_provenance_mut(group as usize),
                unit,
            );
        }
        fn change_wonders(&mut self, player: u64, change: WonderChange) {
            self.0.update(|w| crate::units::player_native::PlayerEdit::WonderTimers { player, change }.apply_in(w));
        }
        fn is_local(&mut self, player: u64) -> bool {
            crate::units::player::local_player(self.0, player) == Some(player)
        }
        fn is_human(&mut self, player: u64) -> bool {
            self.0.inspect(|w| crate::units::player::with_player_in(w, player, |pl| pl.kind.mKind))
                == Some(crate::units::player_kind::EeUnitsPlayerKindTag::Human)
        }
        fn prevent_defeat(&mut self, local: bool) -> bool {
            local && self.0.inspect(|world| world.shared.defeat_guard.prevent_local_defeat())
        }
        fn kill_herd_unit(&mut self, unit: u64, killed: bool) {
            use crate::units::unit_calls as vc;
            vc::game::kill_for(self.0, unit, killed, false, false);
        }
        fn with_saved_mut(&mut self, p: u64, f: &mut dyn FnMut(&mut EeUnitsPlayerSaved)) {
            self.0.update(|w| crate::units::player::with_player_mut_in(w, p, |pl| f(&mut pl.saved)));
        }
        fn tile(&mut self, u: u64) -> (i32, i32) {
            crate::units::rec::with_unit_in(self.0, u, |v| (v.rts.mTileX as i32, v.rts.mTileY as i32)).unwrap_or((0, 0))
        }
        fn player_id(&mut self, p: u64) -> u32 {
            crate::units::host_fwd::player_id_of(self.0, p)
        }
        type Chat = std::sync::Arc<crate::world::game_hooks::SharedWorld>;
        fn chat_result(&mut self, owner: Self::Chat, title: &[u8], line: &[u8]) {
            let message = crate::world::ui_posts::ChatMessage::announcement(&owner.data(), [1.0; 3], title, line);
            owner.ui.post_chat(message);
        }
        fn names(&mut self, p: u64) -> (Vec<u8>, Vec<u8>, Self::Chat) {
            use crate::units::player::PlayerQuery;
            struct Announcement;
            impl PlayerQuery for Announcement {
                type Output = (Vec<u8>, Vec<u8>, std::sync::Arc<crate::world::game_hooks::SharedWorld>);
                fn read(self, world: &crate::World, player: u64) -> Self::Output {
                    let (name, civ) = world
                        .player_id_of_addr(player as usize)
                        .and_then(|id| world.player(id))
                        .map(|pl| (pl.names.mName.bytes_vec(), pl.civilization.mName.bytes_vec()))
                        .unwrap_or_default();
                    (name, civ, world.shared.clone())
                }
            }
            self.0.inspect(|w| Announcement.query_in(w, p))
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

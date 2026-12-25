//! Patrol routes live in the world's generational arena. Route editing and
//! save repair run on borrowed records up to the next unit creation,
//! destruction or reference release that can reenter the simulation.
//!
//! Points are the units' handles. Between `Load` and `RepairPointers` a route has only the saved ids of its points.

use super::goal_obj::GoalMutation;
use super::player::PlayerMutation;
use crate::arena::Arena;
use crate::ids::{GoalId, PatrolGroupId, PlayerHandle, PlayerId, UnitHandle};
#[cfg(not(test))]
use ee_data::known;

/// The patrol group's fields that the bodies read and write (`id`, `mIsLoop`, `mIsTownPatrol`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GroupFields {
    pub id: u32,
    pub is_loop: bool,
    pub is_town_patrol: bool,
}

/// Immutable save data, gathered before any file operation.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct PatrolSave {
    pub fields: GroupFields,
    pub ids: Vec<u32>,
    pub next_id: u32,
}

/// Calls that must happen outside a route edit.
pub trait PatrolGroupHost {
    /// the unit's `SetPatrolGroup(NULL)`
    fn unlink(&mut self, unit: UnitHandle, sim_world: &mut crate::World);
    /// the unit's `Kill(1, 0, 0)` (when `kill`), then its player's `KillUnit(unit, false)`
    fn kill_unit(&mut self, unit: UnitHandle, kill: bool, sim_world: &mut crate::World);
    /// `EESaveHasLiveState(major, minor)`
    fn live_state(&mut self, major: u32, minor: u32) -> bool;
    /// the file's typed calls (`unsigned long`, `bool`)
    fn write_u32(&mut self, value: u32) -> ee_base::fs::Result<()>;
    fn write_bool(&mut self, value: bool) -> ee_base::fs::Result<()>;
    fn read_u32(&mut self) -> ee_base::fs::Result<u32>;
    fn read_bool(&mut self) -> ee_base::fs::Result<bool>;
}

fn detach_points(points: Vec<UnitHandle>, host: &mut dyn PatrolGroupHost, sim_world: &mut crate::World) {
    for unit in points {
        host.unlink(unit, sim_world);
        host.kill_unit(unit, false, sim_world);
    }
}

fn nearest_by(points: &[UnitHandle], mut distance_to: impl FnMut(UnitHandle) -> f32) -> Option<UnitHandle> {
    let mut result = *points.first()?;
    for &unit in &points[1..] {
        let distance = distance_to(unit);
        if distance_to(result) > distance {
            result = unit;
        }
    }
    Some(result)
}

fn point_index(points: &[UnitHandle], unit: UnitHandle, nearest: impl FnOnce() -> Option<UnitHandle>) -> usize {
    if let Some(i) = points.iter().position(|&point| point == unit) {
        return i;
    }
    let near = nearest();
    points.iter().position(|&point| Some(point) == near).unwrap_or(points.len())
}

enum Direction {
    Next,
    Previous,
}

fn adjacent(
    points: &[UnitHandle],
    index: Option<usize>,
    direction: Direction,
    looped: impl FnOnce() -> bool,
) -> Option<UnitHandle> {
    let &first = points.first()?;
    let Some(index) = index else { return Some(first) };
    match direction {
        Direction::Next => {
            if index + 1 < points.len() {
                Some(points[index + 1])
            } else if looped() || points.len() == 1 {
                Some(first)
            } else {
                None
            }
        }
        Direction::Previous => {
            if index > 0 {
                Some(points[index - 1])
            } else if looped() {
                points.last().copied()
            } else {
                None
            }
        }
    }
}

/// File reads can fail after any word. A missing count retains the old
/// points and a missing counter must not advance the saved ID floor.
pub struct RestoredRoute {
    fields: GroupFields,
    ids: Option<Vec<u32>>,
    floor: u32,
    id_read: bool,
    result: ee_base::fs::Result<()>,
}

impl RestoredRoute {
    fn read(fields: GroupFields, major: u32, minor: u32, host: &mut dyn PatrolGroupHost) -> Self {
        let mut route = Self { fields, ids: None, floor: 0, id_read: false, result: Ok(()) };
        route.result = route.read_fields(major, minor, host);
        route
    }

    /// The fields in file order, each kept as it is read; the first failed read.
    fn read_fields(&mut self, major: u32, minor: u32, host: &mut dyn PatrolGroupHost) -> ee_base::fs::Result<()> {
        self.fields.id = host.read_u32()?;
        self.id_read = true;
        let count = host.read_u32()?;
        let ids = self.ids.insert(Vec::new());
        for _ in 0..count {
            ids.push(host.read_u32()?);
        }
        self.fields.is_loop = host.read_bool()?;
        if host.live_state(major, minor) {
            self.fields.is_town_patrol = host.read_bool()?;
            self.floor = host.read_u32()?;
        }
        Ok(())
    }

    /// A newly loaded route consumes a provisional number even on a failed
    /// read. The archive still holds the only reference until it publishes
    /// the route or releases the partially restored points.
    fn install(self, groups: &mut PatrolGroups) -> (PatrolGroupId, ee_base::fs::Result<()>) {
        let provisional = groups.reserve_loaded_id(self.floor);
        let mut fields = self.fields;
        if !self.id_read {
            fields.id = provisional;
        }
        let route = EeUnitsPatrolGroup { refs: 1, points: Vec::new(), saved: self.ids.unwrap_or_default(), fields };
        (groups.alloc(route), self.result)
    }
}

impl RestoredRoute {
    /// Publication transfers the loader's reference to the player list. A
    /// partial route still belongs to the loader until its callbacks finish.
    pub(super) fn publish(
        self,
        world: &mut crate::World,
        player: PlayerHandle,
    ) -> Result<(), (PatrolGroupId, ee_base::fs::Error)> {
        let (group, status) = self.install(world.patrol_groups_mut());
        if let Err(e) = status {
            return Err((group, e));
        }
        let lists = world
            .player_by_handle_mut(player)
            .expect("live patrol owner")
            .lists
            .as_deref_mut()
            .expect("live player lists");
        lists.patrols.push(group);
        Ok(())
    }
}

/// Save repair publishes a prefix before resolving the next ID. Relinking
/// a member of another route can destroy that route and change later IDs.
#[derive(Default)]
pub(super) struct Repair {
    ids: Option<std::vec::IntoIter<u32>>,
    prefix: Vec<UnitHandle>,
}

impl Repair {
    pub(super) fn advance(
        &mut self,
        world: &mut crate::World,
        group: PatrolGroupId,
        relinked: Option<UnitHandle>,
    ) -> Result<Option<UnitHandle>, i32> {
        use super::player_units::UnitQuery;
        let ids = self.ids.get_or_insert_with(|| {
            let route = world.patrol_groups_mut().get_mut(group).expect("live patrol group");
            std::mem::take(&mut route.saved).into_iter()
        });
        if let Some(unit) = relinked {
            self.prefix.push(unit);
            world.patrol_groups_mut().get_mut(group).expect("live patrol group").points.clone_from(&self.prefix);
        }
        for id in ids {
            let unit = UnitQuery::WorldComplex(id).resolve(world).ok_or(3)?;
            let old = world.units().get_by_handle(unit).and_then(|u| u.complex.patrol_group);
            match old {
                Some(old) if old != group => return Ok(Some(unit)),
                None => {
                    super::cu_records::Change::PatrolGroup(Some(group)).apply(world, Some(unit));
                }
                _ => {}
            }
            self.prefix.push(unit);
            world.patrol_groups_mut().get_mut(group).expect("live patrol group").points.push(unit);
        }
        Ok(None)
    }
}

/// `Save` (0x160ce4): the id, the point unit ids, the loop flag; from save 0.254 the town flag and the id counter.
/// The first write error.
pub fn save(record: PatrolSave, major: u32, minor: u32, host: &mut dyn PatrolGroupHost) -> ee_base::fs::Result<()> {
    let PatrolSave { fields: f, ids, next_id } = record;
    host.write_u32(f.id)?;
    host.write_u32(ids.len() as u32)?;
    for id in ids {
        host.write_u32(id)?;
    }
    host.write_bool(f.is_loop)?;
    if host.live_state(major, minor) {
        host.write_bool(f.is_town_patrol)?;
        host.write_u32(next_id)?;
    }
    Ok(())
}

// ---- the group's state (stored in an Arena<PatrolGroupId, EeUnitsPatrolGroup>)

/// A patrol group: its reference count (`UReferenceCounter`'s, 1 when made), its points, the saved ids
/// that `Load` read until `RepairPointers` resolves them, and its fields.
#[derive(Debug, Default)]
pub struct EeUnitsPatrolGroup {
    refs: u64,
    points: Vec<UnitHandle>,
    saved: Vec<u32>,
    fields: GroupFields,
}

/// Arena of live patrol groups addressed by generational [`PatrolGroupId`].
#[derive(Debug, Default)]
pub struct PatrolGroups {
    next_id: u32,
    arena: Arena<PatrolGroupId, EeUnitsPatrolGroup>,
}

impl PatrolGroups {
    pub(super) fn iter(&self) -> impl Iterator<Item = (PatrolGroupId, &EeUnitsPatrolGroup)> {
        self.arena.iter()
    }

    /// Route numbers are global to the session. The first route is
    /// numbered zero, distinct from a null arena handle.
    pub(crate) fn by_id(&self, saved: u32) -> Option<PatrolGroupId> {
        self.iter().find_map(|(id, route)| (route.fields.id == saved).then_some(id))
    }

    pub(crate) fn cursor(&self) -> u32 {
        self.next_id
    }

    /// The archive has validated the complete set, including holes from
    /// retired routes. Replaying allocations would lose the saved high water mark.
    pub(crate) fn restore_cursor(&mut self, next: u32) {
        self.next_id = next;
    }

    /// One list reference and one backlink per point. Goals acquire their
    /// own references when they resolve this number in the new world.
    pub(crate) fn restore_listed(&mut self, fields: GroupFields, points: Vec<UnitHandle>) -> PatrolGroupId {
        self.alloc(EeUnitsPatrolGroup { refs: 1 + points.len() as u64, fields, points, saved: Vec::new() })
    }

    /// Creates an empty patrol-group arena.
    pub fn new() -> Self {
        Self { arena: Arena::new(), next_id: 0 }
    }

    /// Every native route consumes a provisional number, then raises the
    /// cursor to the saved floor. Later routes may advance it past that floor.
    pub(super) fn reserve_loaded_id(&mut self, floor: u32) -> u32 {
        let provisional = self.take_id();
        self.next_id = self.next_id.max(floor);
        provisional
    }

    fn take_id(&mut self) -> u32 {
        let id = self.next_id;
        self.next_id = id.wrapping_add(1);
        id
    }

    /// Inserts a patrol group into the arena and returns its [`PatrolGroupId`].
    pub fn alloc(&mut self, group: EeUnitsPatrolGroup) -> PatrolGroupId {
        self.arena.insert(group)
    }

    /// Looks up a live patrol group by [`PatrolGroupId`].
    pub fn get(&self, id: PatrolGroupId) -> Option<&EeUnitsPatrolGroup> {
        self.arena.get(id)
    }

    /// Mutably looks up a live patrol group by [`PatrolGroupId`].
    pub fn get_mut(&mut self, id: PatrolGroupId) -> Option<&mut EeUnitsPatrolGroup> {
        self.arena.get_mut(id)
    }

    /// Removes a patrol group and returns it.
    pub fn remove(&mut self, id: PatrolGroupId) -> Option<EeUnitsPatrolGroup> {
        self.arena.remove(id)
    }

    /// Number of live patrol groups.
    pub fn len(&self) -> usize {
        self.arena.len()
    }

    /// Returns `true` if no patrol groups are live.
    pub fn is_empty(&self) -> bool {
        self.arena.is_empty()
    }

    /// Clears all patrol groups.
    pub fn clear(&mut self) {
        self.arena.clear();
        self.reset_ids();
    }

    /// `ResetIDs` (0x160cdc): restart the counter without retiring any
    /// groups still held by the outgoing world.
    pub(super) fn reset_ids(&mut self) {
        self.next_id = 0;
    }
}

/// Pin a matching route before releasing the same roster it was selected from.
pub(crate) struct RetainRoute<F>(pub F);

impl<F: FnOnce(&crate::World) -> Option<PatrolGroupId>> PlayerMutation for RetainRoute<F> {
    type Output = Option<PatrolGroupId>;
    fn apply_in(self, world: &mut crate::World) -> Self::Output {
        let id = self.0(world)?;
        world.patrol_groups_mut().arena.get_mut(id).expect("live patrol group handle").retain();
        Some(id)
    }
}

/// The route stays visible while its points detach. Reentrant releases
/// can still wrap the counter, but cannot retire it twice.
struct ReleaseRoute(PatrolGroupId);

impl PlayerMutation for ReleaseRoute {
    type Output = Option<Vec<UnitHandle>>;
    fn apply_in(self, world: &mut crate::World) -> Self::Output {
        let routes = world.patrol_groups_mut();
        let route = routes.arena.get_mut(self.0).expect("live patrol group handle");
        route.refs = route.refs.wrapping_sub(1);
        if route.refs != 0 {
            return None;
        }
        let points = route.points.clone();
        if points.is_empty() {
            routes.arena.remove(self.0);
        }
        Some(points)
    }
}

struct RetireRoute(PatrolGroupId);

impl PlayerMutation for RetireRoute {
    type Output = ();
    fn apply_in(self, world: &mut crate::World) {
        world.patrol_groups_mut().arena.remove(self.0).expect("live patrol group handle");
    }
}

pub(super) fn new_group_in(pg: &mut PatrolGroups) -> PatrolGroupId {
    let g = EeUnitsPatrolGroup {
        refs: 1,
        fields: GroupFields { id: pg.take_id(), is_loop: false, is_town_patrol: false },
        ..Default::default()
    };
    pg.alloc(g)
}

/// `Dereference()`: at 0 the destructor's body (`~EEPPatrolGroup`), then the object freed; true when freed. A
/// reference given back while the body runs (a point's `SetPatrolGroup(NULL)`) wraps the count past 0, as the
/// original's `unsigned long` did, and frees nothing.
pub fn dereference(
    owner: &dyn crate::world::game_hooks::GameWorld,
    group: PatrolGroupId,
    host: &mut dyn PatrolGroupHost,
    sim_world: &mut crate::World,
) -> bool {
    Release::Group(group).run(owner, host, sim_world)
}

impl EeUnitsPatrolGroup {
    pub(crate) fn references(&self) -> u64 {
        self.refs
    }

    pub(super) fn retain(&mut self) {
        self.refs = self.refs.wrapping_add(1);
    }

    #[allow(clippy::unnecessary_cast)] // c_ulong is 64 bits off Windows
    pub(super) fn snapshot(&self, world: &crate::World) -> PatrolSave {
        let units = world.units();
        PatrolSave {
            fields: self.fields,
            ids: self.points.iter().map(|&p| units.get_by_handle(p).map_or(0, |u| u.rts.unit_id as u32)).collect(),
            next_id: world.patrol_groups().next_id,
        }
    }

    pub fn closest(&self, units: &crate::world::unit::Units, [x, y]: [i32; 2]) -> Option<UnitHandle> {
        nearest_by(&self.points, |handle| {
            let location = units.get_by_handle(handle).map_or([0.0; 2], |unit| {
                let m = &unit.physical_model.location.m;
                [m[0][3], m[1][3]]
            });
            crate::units::u12a_small::distance_squared_to_tile(location, x, y)
        })
    }

    pub(super) fn adjacent_to(
        &self,
        units: &crate::world::unit::Units,
        unit: Option<UnitHandle>,
        forward: bool,
    ) -> Option<UnitHandle> {
        self.neighbor(units, unit, if forward { Direction::Next } else { Direction::Previous })
    }

    fn neighbor(
        &self,
        units: &crate::world::unit::Units,
        unit: Option<UnitHandle>,
        direction: Direction,
    ) -> Option<UnitHandle> {
        let index = unit.filter(|_| !self.points.is_empty()).map(|unit| {
            point_index(&self.points, unit, || {
                let tile = units.get_by_handle(unit).map_or([0, 0], |u| u.rts.tile_or_far());
                self.closest(units, tile)
            })
        });
        adjacent(&self.points, index, direction, || self.fields.is_loop)
    }

    /// `id`
    pub fn id(&self) -> u32 {
        self.fields.id
    }
    /// `mIsLoop`
    pub fn is_loop(&self) -> bool {
        self.fields.is_loop
    }
    /// `mIsTownPatrol`
    pub fn is_town_patrol(&self) -> bool {
        self.fields.is_town_patrol
    }
    #[cfg(test)]
    pub(super) fn for_test(points: Vec<UnitHandle>) -> Self {
        Self { points, ..Default::default() }
    }

    /// `mPatrolPoints`
    pub fn points(&self) -> &[UnitHandle] {
        &self.points
    }
}

fn remove_first(points: &mut Vec<UnitHandle>, unit: UnitHandle) -> bool {
    if let Some(i) = points.iter().position(|&p| p == unit) {
        points.remove(i);
    }
    points.is_empty()
}

pub fn set_group_points(world: &mut crate::World, group: PatrolGroupId, points: &[UnitHandle]) {
    let route = world.patrol_groups_mut().get_mut(group).expect("live patrol group");
    route.points.clear();
    route.points.extend_from_slice(points);
}

/// Release the roster reference as soon as its last point is gone. An
/// empty route can retire immediately without detaching any units.
fn remove_point(world: &mut crate::World, group: PatrolGroupId, unit: UnitHandle) -> bool {
    let route = world.patrol_groups_mut().get_mut(group).expect("live patrol group");
    if !remove_first(&mut route.points, unit) {
        return false;
    }
    super::player::with_player_mut_in(world, super::player_units::Roster::OwnerOf(Some(unit)), |player| {
        super::player_lists::remove_first(&mut player.lists.as_deref_mut().expect("live player lists").patrols, group);
    })
    .expect("live patrol owner");
    let released = ReleaseRoute(group).apply_in(world);
    debug_assert!(released.is_none_or(|points| points.is_empty()));
    true
}

fn tile_of(world: &crate::World, handle: UnitHandle) -> (i64, i64) {
    world.units().get_by_handle(handle).map_or((0, 0), |u| u.rts.tile_or_far().map(i64::from).into())
}

/// Creation may have changed the route. Resolve the insertion position
/// against its current order, falling back to the nearest remaining point.
fn insert_created(world: &mut crate::World, group: PatrolGroupId, after: Option<UnitHandle>, unit: UnitHandle) {
    let route = world.patrol_groups().get(group).expect("live patrol group");
    let count = route.points.len();
    let index = after.map_or(count, |after| {
        let at = point_index(&route.points, after, || {
            let (x, y) = tile_of(world, after);
            route.closest(world.units(), [x as i32, y as i32])
        });
        (at + 1).min(count)
    });
    world.patrol_groups_mut().get_mut(group).unwrap().points.insert(index, unit);
}

/// Adding a point on the first point's tile only closes the loop. Creation
/// uses the integer tile coordinates and never consumes terrain height. The
/// answer is the point to add after: `Some(None)` is a route without points.
fn append_after(world: &mut crate::World, group: PatrolGroupId, at: [i32; 2]) -> Option<Option<UnitHandle>> {
    let route = world.patrol_groups().get(group).expect("live patrol group");
    let on_tile = |first: UnitHandle| {
        world.map().and_then(|m| m.tile(at[0].into(), at[1].into())).is_some_and(|t| t.has_unit(first))
    };
    if route.points.first().is_some_and(|&first| on_tile(first)) {
        world.patrol_groups_mut().get_mut(group).unwrap().fields.is_loop = true;
        None
    } else {
        Some(route.points.last().copied())
    }
}

#[derive(Debug, PartialEq)]
enum RouteAction {
    Delete(UnitHandle),
    Detach { after: Option<UnitHandle>, unit: UnitHandle, retire: Release, points: Vec<UnitHandle> },
    Create { at: [i32; 2], after: Option<UnitHandle>, player: PlayerId },
}
enum Resume {
    Start,
    Append { at: [i32; 2], player: PlayerId },
    Deleted,
    Created { after: Option<UnitHandle>, unit: Option<UnitHandle> },
    Detached { after: Option<UnitHandle>, unit: UnitHandle, retire: Release },
}

/// Both manual and town routes publish a new point in the same borrow
/// that links it. Releasing a previous route can destroy units, so in
/// that case resume against the live order after SetPatrolGroup returns.
enum RouteEdit<'a> {
    Single,
    Register { owner: PlayerHandle, goal: Option<GoalId> },
    Town(TownEdit<'a>),
}

impl RouteEdit<'_> {
    fn advance(&mut self, w: &mut crate::World, group: PatrolGroupId, resume: Resume) -> Option<RouteAction> {
        let deleted = matches!(resume, Resume::Deleted);
        let starting = matches!(resume, Resume::Start);
        match resume {
            Resume::Append { at, player } => {
                let after = append_after(w, group, at)?;
                return Some(RouteAction::Create { at, after, player });
            }
            Resume::Created { after, unit } => {
                // A point that could not be made adds nothing.
                let unit = super::rec::complex_of(w, unit);
                if let Some(unit) = unit {
                    if let std::ops::ControlFlow::Continue((retire, points)) =
                        (Release::Relink { unit, next: Some(group) }).prepare_in(w)
                    {
                        return Some(RouteAction::Detach { after, unit, retire, points });
                    }
                    insert_created(w, group, after, unit);
                }
            }
            Resume::Detached { after, unit, retire } => {
                let retired = retire.prepare_in(w);
                debug_assert!(matches!(retired, std::ops::ControlFlow::Break(true)));
                insert_created(w, group, after, unit);
            }
            Resume::Start | Resume::Deleted => {}
        }
        let Self::Town(edit) = self else { return None };
        if deleted {
            edit.points.remove(edit.remove);
            w.patrol_groups_mut().get_mut(group).expect("live patrol group").points.clone_from(&edit.points);
        } else {
            edit.points.clone_from(&w.patrol_groups().get(group).expect("live patrol group").points);
            if starting {
                edit.player =
                    w.player_by_handle(edit.owner).and_then(crate::world::Player::player_id).unwrap_or(PlayerId::GAIA);
            } else {
                edit.remove = edit.points.len();
            }
        }
        edit.next_action(w, group)
    }
}

/// A town retains the original order across point deletion callbacks. Once
/// a new point is created, the live order becomes the next working list.
struct TownEdit<'a> {
    tiles: &'a [(i64, i64)],
    owner: PlayerHandle,
    player: PlayerId,
    points: Vec<UnitHandle>,
    remove: usize,
    add: usize,
}
impl<'a> TownEdit<'a> {
    fn new(owner: PlayerHandle, tiles: &'a [(i64, i64)]) -> Self {
        Self { tiles, owner, player: PlayerId::GAIA, points: Vec::new(), remove: 0, add: 0 }
    }
    fn next_action(&mut self, w: &mut crate::World, group: PatrolGroupId) -> Option<RouteAction> {
        while let Some(&unit) = self.points.get(self.remove) {
            if !self.tiles.contains(&tile_of(w, unit)) {
                return Some(RouteAction::Delete(unit));
            }
            self.remove += 1;
        }
        while let Some(&(x, y)) = self.tiles.get(self.add) {
            self.add += 1;
            if self.points.iter().any(|&unit| tile_of(w, unit) == (x, y)) {
                continue;
            }
            let at = [x as f32 as i32, y as f32 as i32];
            if let Some(after) = append_after(w, group, at) {
                return Some(RouteAction::Create { at, after, player: self.player });
            }
        }
        let kept = self
            .tiles
            .iter()
            .filter_map(|&tile| self.points.iter().copied().find(|&unit| tile_of(w, unit) == tile))
            .collect();
        let route = w.patrol_groups_mut().get_mut(group).expect("live patrol group");
        route.points = kept;
        route.fields.is_loop = true;
        None
    }
}

#[cfg(not(test))]
struct Ffi<'a> {
    owner: &'a dyn crate::world::game_hooks::GameWorld,
    /// The saved game's, while a route is loaded or saved.
    file: Option<&'a mut ee_base::fs::GameFile>,
}

#[cfg(not(test))]
impl<'a> Ffi<'a> {
    fn new(owner: &'a dyn crate::world::game_hooks::GameWorld) -> Self {
        Self { owner, file: None }
    }
    fn file(&mut self) -> &mut ee_base::fs::GameFile {
        self.file.as_deref_mut().expect("a route's load or save has a file")
    }
    fn create_point(&mut self, tile: [i32; 2], player: PlayerId, sim_world: &mut crate::World) -> Option<UnitHandle> {
        let owner = self.owner;
        crate::units::uck_dispatch::game::create_from_slot(
            owner,
            known::unit::PATHPOINT,
            tile,
            player.raw().into(),
            sim_world,
        )
        .unwrap_or_else(|| {
            crate::units::uck_dispatch::game::create_unit(
                owner,
                None,
                None,
                tile,
                player.raw().into(),
                false,
                sim_world,
            )
        })
    }
}

#[cfg(not(test))]
impl PatrolGroupHost for Ffi<'_> {
    fn unlink(&mut self, unit: UnitHandle, sim_world: &mut crate::World) {
        Release::Relink { unit, next: None }.run(self.owner, self, sim_world);
    }
    fn kill_unit(&mut self, unit: UnitHandle, kill: bool, sim_world: &mut crate::World) {
        if kill {
            // SAFETY: a live unit's `Kill(true)`
            crate::units::unit_calls::game::kill_for(self.owner, Some(unit), true, false, false, sim_world);
        }
        crate::units::player_units::kill_unit(
            self.owner,
            crate::units::player_units::Roster::OwnerOf(Some(unit)),
            unit,
            false,
            sim_world,
        );
    }
    fn live_state(&mut self, major: u32, minor: u32) -> bool {
        crate::save_versions::EESaveHasLiveState(major, minor)
    }
    fn write_u32(&mut self, value: u32) -> ee_base::fs::Result<()> {
        ee_base::fs::FsWrite::write_u32(self.file(), value)
    }
    fn write_bool(&mut self, value: bool) -> ee_base::fs::Result<()> {
        ee_base::fs::FsWrite::write_bool(self.file(), value)
    }
    fn read_u32(&mut self) -> ee_base::fs::Result<u32> {
        ee_base::fs::FsFile::read_u32(self.file())
    }
    fn read_bool(&mut self) -> ee_base::fs::Result<bool> {
        ee_base::fs::FsFile::read_bool(self.file())
    }
}

/// Commands resolve the player, target and tail together before creating a point.
pub(super) enum PatrolAppend {
    Target { unit: u32, target: u32 },
    Tile { group: PatrolGroupId, at: [i32; 2] },
}

impl PatrolAppend {
    #[cfg(not(test))]
    pub(super) fn issue(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        player: PlayerHandle,
        sim_world: &mut crate::World,
    ) {
        run_edit(owner, RouteEdit::Single, RouteCursor::Ordered { player, command: self }, sim_world);
    }
}

/// A new patrol takes its player ID and prepares the first point in
/// the allocation borrow. Subsequent phases always resume a live route.
enum RouteCursor {
    Lone { owner: PlayerHandle, at: [i32; 2] },
    Goal { owner: PlayerHandle, goal: Option<GoalId>, at: [i32; 2] },
    Ordered { player: PlayerHandle, command: PatrolAppend },
    Existing(PatrolGroupId, Resume),
}

impl GoalMutation for (RouteCursor, &mut RouteEdit<'_>) {
    type Pending = (Option<PatrolGroupId>, Option<RouteAction>);
    fn prepare_in(self, world: &mut crate::World) -> Self::Pending {
        let (cursor, edit) = self;
        let (group, resume) = match cursor {
            RouteCursor::Lone { owner, at } => {
                let group = new_group_in(world.patrol_groups_mut());
                let player =
                    world.player_by_handle(owner).and_then(crate::world::Player::player_id).unwrap_or(PlayerId::GAIA);
                (Some(group), Resume::Append { at, player })
            }
            RouteCursor::Goal { owner, goal, at } => {
                let group = super::patrol::group_in(world, goal);
                let player =
                    world.player_by_handle(owner).and_then(crate::world::Player::player_id).unwrap_or(PlayerId::GAIA);
                (group, Resume::Append { at, player })
            }
            RouteCursor::Ordered { player, command } => {
                let (group, at) = match command {
                    PatrolAppend::Tile { group, at } => (Some(group), at),
                    PatrolAppend::Target { unit, target } => {
                        let group = world.command_member(unit).and_then(|u| u.patrol_group_id());
                        let (x, y) = world.command_member(target).map_or((0, 0), |u| u.tile_or_far());
                        (group, [x as f32 as i32, y as f32 as i32])
                    }
                };
                let player = crate::world::PlayerView::from_world_handle(world, player)
                    .and_then(|p| p.player_id())
                    .unwrap_or(PlayerId::GAIA);
                (group, Resume::Append { at, player })
            }
            RouteCursor::Existing(group, resume) => (Some(group), resume),
        };
        // An order without a route has nothing to add its point to.
        let Some(group) = group else { return (None, None) };
        let action = edit.advance(world, group, resume);
        if let (None, RouteEdit::Register { owner, goal }) = (&action, edit) {
            // A point callback may have replaced the goal's route.
            let route = goal.map_or(Some(group), |goal| super::patrol::group_in(world, goal));
            register_player_route(world, *owner, route.expect("the goal's live route"));
        }
        (Some(group), action)
    }
}

#[cfg(not(test))]
pub(super) fn game_new_lone(
    owner: &dyn crate::world::game_hooks::GameWorld,
    player: PlayerHandle,
    at: [i32; 2],
    sim_world: &mut crate::World,
) -> PatrolGroupId {
    run_edit(
        owner,
        RouteEdit::Register { owner: player, goal: None },
        RouteCursor::Lone { owner: player, at },
        sim_world,
    )
    .expect("a new route")
}

#[cfg(not(test))]
pub(super) fn game_goal_point(
    owner: &dyn crate::world::game_hooks::GameWorld,
    player: PlayerHandle,
    goal: Option<GoalId>,
    at: [i32; 2],
    sim_world: &mut crate::World,
) {
    run_edit(
        owner,
        RouteEdit::Register { owner: player, goal },
        RouteCursor::Goal { owner: player, goal, at },
        sim_world,
    );
}

/// `SetPatrolPoints`'s tiles for the group of player `player`.
#[cfg(not(test))]
pub(crate) fn game_set_points(
    owner: &dyn crate::world::game_hooks::GameWorld,
    group: PatrolGroupId,
    pairs: &[(i64, i64)],
    player: PlayerHandle,
    sim_world: &mut crate::World,
) {
    run_edit(
        owner,
        RouteEdit::Town(TownEdit::new(player, pairs)),
        RouteCursor::Existing(group, Resume::Start),
        sim_world,
    );
}

#[cfg(not(test))]
fn run_edit(
    owner: &dyn crate::world::game_hooks::GameWorld,
    mut edit: RouteEdit<'_>,
    mut cursor: RouteCursor,
    sim_world: &mut crate::World,
) -> Option<PatrolGroupId> {
    let mut host = Ffi::new(owner);
    loop {
        let (group, action) = (cursor, &mut edit).commit_for(owner, sim_world);
        let (Some(route), Some(action)) = (group, action) else { return group };
        let resume = match action {
            RouteAction::Delete(unit) => {
                host.unlink(unit, sim_world);
                host.kill_unit(unit, true, sim_world);
                Resume::Deleted
            }
            RouteAction::Detach { after, unit, retire, points } => {
                detach_points(points, &mut host, sim_world);
                Resume::Detached { after, unit, retire }
            }
            RouteAction::Create { at, after, player } => {
                let unit = host.create_point(at, player, sim_world);
                Resume::Created { after, unit }
            }
        };
        cursor = RouteCursor::Existing(route, resume);
    }
}

/// `Dereference()` (the last one detaches and kills the points and frees the group)
#[cfg(not(test))]
pub fn game_dereference(
    owner: &dyn crate::world::game_hooks::GameWorld,
    group: PatrolGroupId,
    sim_world: &mut crate::World,
) {
    dereference(owner, group, &mut Ffi::new(owner), sim_world);
}

/// Register a finished patrol with the current leader's owner. Appending a
/// patrol always takes a reference and never invokes the point callbacks.
pub(crate) fn register_route(world: &mut crate::World, leader: UnitHandle, route: PatrolGroupId) {
    let player = super::player_units::Roster::OwnerOf(Some(leader)).resolve_key(world);
    register_player_route(world, player.expect("live patrol owner"), route);
}

fn register_player_route(world: &mut crate::World, player: PlayerHandle, route: PatrolGroupId) {
    let owner = world.player_by_handle_mut(player).expect("live patrol owner");
    owner.lists.as_deref_mut().expect("live player lists").patrols.push(route);
    world.patrol_groups_mut().get_mut(route).expect("live patrol group handle").retain();
}

/// A town owns the initial reference, and the owner's patrol list retains
/// the second one. Neither reference is observable before both are installed.
pub(crate) struct TownPatrol(pub PlayerHandle);

impl TownPatrol {
    fn attach(self, world: &mut crate::World) -> PatrolGroupId {
        let groups = world.patrol_groups_mut();
        let fields = GroupFields { id: groups.take_id(), is_town_patrol: true, is_loop: false };
        let route = groups.alloc(EeUnitsPatrolGroup { refs: 2, fields, ..Default::default() });
        let owner = world.player_by_handle_mut(self.0).expect("live town owner");
        let lists = owner.lists.as_deref_mut().expect("live player lists");
        lists.patrols.push(route);
        route
    }
}

impl PlayerMutation for TownPatrol {
    type Output = PatrolGroupId;
    fn apply_in(self, world: &mut crate::World) -> Self::Output {
        self.attach(world)
    }
}

/// `AddPoint(point, player)`
#[cfg(not(test))]
pub fn game_add_point(
    owner: &dyn crate::world::game_hooks::GameWorld,
    group: PatrolGroupId,
    x: f32,
    y: f32,
    player: PlayerId,
    sim_world: &mut crate::World,
) {
    let at = [x as i32, y as i32];
    run_edit(owner, RouteEdit::Single, RouteCursor::Existing(group, Resume::Append { at, player }), sim_world);
}

/// `InsertPatrolPointAt(point, player, after)`
#[cfg(not(test))]
pub fn game_insert_at(
    owner: &dyn crate::world::game_hooks::GameWorld,
    group: PatrolGroupId,
    x: f32,
    y: f32,
    player: PlayerId,
    after: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    let unit = Ffi::new(owner).create_point([x as i32, y as i32], player, sim_world);
    run_edit(owner, RouteEdit::Single, RouteCursor::Existing(group, Resume::Created { after, unit }), sim_world);
}

/// Remove one point in the town merge walk. The last iteration
/// holds the emptied route before the old town can release it.
pub(super) fn take_last_or_retain(world: &mut crate::World, group: PatrolGroupId) -> Option<UnitHandle> {
    let route = world.patrol_groups_mut().get_mut(group).expect("live patrol group");
    let Some(point) = route.points.last().copied() else {
        route.retain();
        return None;
    };
    remove_point(world, group, point);
    Some(point)
}

/// A point and the route it belongs to after the release.
type PointLink = (UnitHandle, Option<PatrolGroupId>);

/// Invalidation drops the point and its reference together. Both forms
/// of release keep the original list readable until the last callback.
#[derive(Debug, PartialEq)]
pub(super) enum Release {
    Group(PatrolGroupId),
    Point(UnitHandle),
    Relink { unit: UnitHandle, next: Option<PatrolGroupId> },
    Retire { group: PatrolGroupId, link: Option<PointLink> },
}

impl GoalMutation for Release {
    type Pending = std::ops::ControlFlow<bool, (Self, Vec<UnitHandle>)>;
    fn prepare_in(self, world: &mut crate::World) -> Self::Pending {
        use std::ops::ControlFlow::{Break, Continue};
        fn set_link(world: &mut crate::World, link: Option<PointLink>) {
            if let Some((unit, next)) = link {
                super::cu_records::Change::PatrolGroup(next).apply(world, Some(unit));
            }
        }
        let (group, link) = match self {
            Self::Group(group) => (group, None),
            Self::Point(unit) => {
                let Some(group) = world.units().get_by_handle(unit).and_then(|u| u.complex.patrol_group) else {
                    return Break(false);
                };
                remove_point(world, group, unit);
                (group, Some((unit, None)))
            }
            Self::Relink { unit, next } => {
                // SetPatrolGroup releases the old link even when the replacement
                // is the same group. Unlike invalidation, keep the point list.
                let link = Some((unit, next));
                let Some(group) = world.units().get_by_handle(unit).and_then(|u| u.complex.patrol_group) else {
                    set_link(world, link);
                    return Break(false);
                };
                (group, link)
            }
            Self::Retire { group, link } => {
                RetireRoute(group).apply_in(world);
                set_link(world, link);
                return Break(true);
            }
        };
        match ReleaseRoute(group).apply_in(world) {
            Some(points) if !points.is_empty() => Continue((Self::Retire { group, link }, points)),
            released => {
                set_link(world, link);
                Break(released.is_some())
            }
        }
    }
}

#[cfg(not(test))]
pub(super) fn detach_route_points(
    owner: &dyn crate::world::game_hooks::GameWorld,
    points: Vec<UnitHandle>,
    sim_world: &mut crate::World,
) {
    detach_points(points, &mut Ffi::new(owner), sim_world);
}

impl Release {
    fn run(
        mut self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        host: &mut dyn PatrolGroupHost,
        sim_world: &mut crate::World,
    ) -> bool {
        use std::ops::ControlFlow::{Break, Continue};
        loop {
            match self.commit_for(owner, sim_world) {
                Break(removed) => return removed,
                Continue((resume, points)) => {
                    detach_points(points, host, sim_world);
                    self = resume;
                }
            }
        }
    }
}

#[cfg(not(test))]
pub(super) fn relink_point(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: UnitHandle,
    next: Option<PatrolGroupId>,
    sim_world: &mut crate::World,
) {
    Release::Relink { unit, next }.run(owner, &mut Ffi::new(owner), sim_world);
}

#[cfg(not(test))]
pub(super) fn invalidate_point(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: UnitHandle,
    sim_world: &mut crate::World,
) {
    Release::Point(unit).run(owner, &mut Ffi::new(owner), sim_world);
}

/// Read the route outside the archive borrow, including partial records.
#[cfg(not(test))]
pub fn read_route(
    owner: &dyn crate::world::game_hooks::GameWorld,
    major: u32,
    minor: u32,
    file: &mut ee_base::fs::GameFile,
) -> RestoredRoute {
    RestoredRoute::read(GroupFields::default(), major, minor, &mut Ffi { owner, file: Some(file) })
}

/// `Save(major, minor, file)`: the first write error
#[cfg(not(test))]
pub fn game_save(
    owner: &dyn crate::world::game_hooks::GameWorld,
    record: PatrolSave,
    major: u32,
    minor: u32,
    file: &mut ee_base::fs::GameFile,
) -> ee_base::fs::Result<()> {
    save(record, major, minor, &mut Ffi { owner, file: Some(file) })
}

#[cfg(test)]
#[path = "patrol_group_tests.rs"]
mod tests;

#[cfg(test)]
#[test]
fn restored_patrol_list_counts_backlinks_before_goals_and_keeps_the_allocator_gap() {
    let mut routes = PatrolGroups::new();
    let zero = routes.restore_listed(
        GroupFields { id: 0, is_loop: true, is_town_patrol: false },
        UnitHandle::known([91, 27]).to_vec(),
    );
    routes.restore_cursor(8);
    assert_eq!(routes.by_id(0), Some(zero));
    assert_eq!(routes.by_id(1), None);
    let route = routes.get_mut(zero).unwrap();
    assert_eq!(route.points(), &UnitHandle::known([91, 27]));
    assert_eq!(route.references(), 3);
    route.retain();
    assert_eq!(route.references(), 4);
    let next = new_group_in(&mut routes);
    assert_eq!(routes.get(next).unwrap().id(), 8);
    assert_eq!(routes.cursor(), 9);
}

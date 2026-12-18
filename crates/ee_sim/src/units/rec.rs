//! A unit's records by its handle (units round 15, the data records pass): the hosts' field-only C++ cases
//! (`return theUnit->mHitPoints;` and the like) are answered here, before the C++ host is asked, from the records the
//! C++ classes derive from (world unit_fields.rs, unit_class_fields.rs, stats_fields.rs). A handle is the unit's
//! `RTSUnit*` (the first base of every unit object); each answer keeps the C++ statement's conversion.

// the game hosts use it; the unit tests' hosts answer from their own tables
#![cfg_attr(test, allow(dead_code))]
// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use crate::world::unit::Unit;
pub(crate) use crate::world::unit::UnitKey;
use crate::world::unit_class::{UnitClass, UnitClassTable};
use crate::world::{RecordRead, UnitView, WorldRead, WorldView};

/// Runs `f` mutably on the world's [`Units`](crate::world::unit::Units) arena.
/// Do not call a host function or reacquire the world inside `f`.
#[cfg(test)]
pub(crate) fn with_units_mut<R>(f: impl FnOnce(&mut crate::world::unit::Units) -> R) -> R {
    crate::world::game_hooks::with_world_mut(|w| f(w.units_mut()))
}

/// Resolves `handle` to a [`UnitId`](crate::ids::UnitId) in `w`, returning `None` if `handle == 0` or not in `Units`.
#[inline]
pub(crate) fn unit_id_in(w: &crate::World, handle: u64) -> Option<crate::ids::UnitId> {
    if handle == 0 {
        return None;
    }
    w.units().id_of_handle(handle)
}

/// Resolves `handle`'s `mComplexUnit` in `w` (`0` when `None` or absent).
#[inline]
pub(crate) fn complex_handle_in(w: &crate::World, handle: u64) -> u64 {
    if handle == 0 {
        return 0;
    }
    UnitKey::ComplexOf(handle).resolve(w).map_or(0, |(_, u)| u.as_handle())
}

/// Safe [`UnitView`] lookup for a live or dying unit handle via `w`'s [`Units`](crate::world::unit::Units) arena.
#[inline]
pub fn unit_view_in<'t>(t: &'t RecordRead<'t>, w: &crate::World, handle: u64) -> Option<UnitView<'t>> {
    UnitView::of_handle_in(t, w, handle)
}

/// Looks up the arena [`Unit`] for `handle` in `w`, returning `None` if `handle == 0` or not in `Units`.
#[inline]
pub fn unit_in(w: &crate::World, handle: u64) -> Option<&Unit> {
    if handle == 0 {
        return None;
    }
    w.units().get_by_handle(handle)
}

/// Looks up the arena [`Unit`] and its optional [`UnitClass`] for `handle` in `w`.
#[inline]
pub(crate) fn unit_and_class_in(w: &crate::World, handle: u64) -> Option<(&Unit, Option<&UnitClass>)> {
    let u = unit_in(w, handle)?;
    let cls = u.unit.mUnitClass.and_then(|cid| w.class(cid));
    Some((u, cls))
}

/// Looks up the arena [`Unit`] mutably for `handle` in `w`, returning `None` if `handle == 0` or not in `Units`.
#[inline]
pub fn unit_mut_in(w: &mut crate::World, handle: u64) -> Option<&mut Unit> {
    if handle == 0 {
        return None;
    }
    w.units_mut().get_by_handle_mut(handle)
}

/// Runs `f` on the arena [`Unit`] for `handle` in `owner`, returning `None` if `handle == 0` or not in `Units`.
/// Do not call a host function or reacquire the world inside `f`.
#[inline]
pub fn with_unit_in<R>(
    owner: &dyn crate::world::game_hooks::GameWorld,
    handle: impl Into<UnitKey>,
    f: impl FnOnce(&Unit) -> R,
    sim_world: &crate::World,
) -> Option<R> {
    with_world_unit_in(owner, handle, |_, _, unit| f(unit), sim_world)
}

/// Runs `f` on the arena [`Unit`] for `handle`, returning `None` if `handle == 0` or not in `Units`.
/// Do not call a host function or reacquire the world inside `f`.
#[inline]
#[cfg(test)]
pub(crate) fn with_unit<R>(handle: impl Into<UnitKey>, f: impl FnOnce(&Unit) -> R) -> Option<R> {
    with_world_unit(handle, |_, _, unit| f(unit))
}

/// Runs `f` mutably on the arena [`Unit`] for `handle`, returning `None` if `handle == 0` or not in `Units`.
/// Do not call a host function or reacquire the world inside `f`.
#[cfg(test)]
pub(crate) fn with_unit_mut<R>(handle: u64, f: impl FnOnce(&mut Unit) -> R) -> Option<R> {
    if handle == 0 {
        return None;
    }
    crate::world::game_hooks::with_world_mut(|w| unit_mut_in(w, handle).map(f))
}

/// Resolve the unit and its generational ID once in `owner`. Linked records are read
/// from the same owner and callbacks must run after this borrow ends.
#[track_caller]
pub fn with_world_unit_in<R>(
    _owner: &dyn crate::world::game_hooks::GameWorld,
    key: impl Into<UnitKey>,
    read: impl FnOnce(&crate::World, crate::ids::UnitId, &Unit) -> R,
    sim_world: &crate::World,
) -> Option<R> {
    let key = key.into();
    if matches!(key, UnitKey::Handle(0) | UnitKey::ComplexOf(0)) {
        return None;
    }
    key.resolve(sim_world).map(|(id, u)| read(sim_world, id, u))
}

/// Resolve the unit and its generational ID once. Linked records are read
/// from the same owner and callbacks must run after this borrow ends.
#[track_caller]
#[cfg(test)]
pub(crate) fn with_world_unit<R>(
    key: impl Into<UnitKey>,
    read: impl FnOnce(&crate::World, crate::ids::UnitId, &Unit) -> R,
) -> Option<R> {
    let key = key.into();
    if matches!(key, UnitKey::Handle(0) | UnitKey::ComplexOf(0)) {
        return None;
    }
    crate::world::game_hooks::with_world(|w| key.resolve(w).map(|(id, u)| read(w, id, u)))
}

/// Resolves `unit` once by key in `owner` and runs `f` with `(&World, &Unit, Option<&UnitClass>)`.
pub fn with_unit_and_class_in<R>(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: impl Into<UnitKey>,
    f: impl FnOnce(&crate::world::World, &Unit, Option<&crate::world::UnitClass>) -> R,
    sim_world: &crate::World,
) -> Option<R> {
    with_world_unit_in(owner, unit, |w, _, u| f(w, u, u.unit.mUnitClass.and_then(|cid| w.class(cid))), sim_world)
}

/// Runs `f` on the arena [`Unit`] for `handle` and its `mUnitClass`.
/// Do not call a host function or reacquire the world inside `f`.
#[inline]
pub(crate) fn with_unit_class_in<R>(
    owner: &dyn crate::world::game_hooks::GameWorld,
    handle: u64,
    f: impl FnOnce(&Unit, &crate::world::UnitClass) -> R,
    sim_world: &crate::World,
) -> Option<R> {
    with_unit_and_class_in(owner, handle, |_, u, class| class.map(|c| f(u, c)), sim_world)?
}

/// Resolves an `Option<PlayerId>` to its transitional `u64` handle (`0` when `None` or absent) in `w`.
#[inline]
pub(crate) fn player_handle_in(w: &crate::World, id: Option<crate::ids::PlayerId>) -> u64 {
    id.map_or(0, |pid| w.player_handle(pid))
}

/// Resolves `handle`'s `mUnitClass` to its transitional `u64` handle (`0` when `None` or absent) in `w`.
#[inline]
pub(crate) fn unit_class_handle_in(w: &crate::World, handle: u64) -> u64 {
    unit_and_class_in(w, handle).and_then(|(_, cls)| cls).map_or(0, UnitClass::as_handle)
}

/// Resolves an `Option<TilePos>` to its transitional `u64` handle (`0` when `None` or absent) in `w`.
#[inline]
pub(crate) fn tile_handle_in(w: &crate::World, pos: Option<crate::ids::TilePos>) -> u64 {
    pos.and_then(|p| w.map()?.tile_at_pos(p)).map_or(0, crate::world::map::Tile::as_handle)
}

/// Read only the map published as `gWorld.mMap`. Random map generation can
/// already have an installed terrain while the live map is still absent.
pub(super) fn published_map<'t>(token: &'t WorldRead<'_>) -> Option<crate::world::MapView<'t>> {
    token.view()?.map()
}

/// Safe view of a live player handle (returns `None` when `player == 0`).
pub(crate) fn player_view<'t>(t: &'t RecordRead<'t>, player: u64) -> Option<crate::world::PlayerView<'t>> {
    // SAFETY: simulation thread holds the world; handle is 0 or a live player
    {
        crate::world::PlayerView::of(t, player)
    }
}

/// Safe view of a live class handle (returns `None` when `class_obj == 0`).
pub(crate) fn class_view<'t>(t: &'t RecordRead<'t>, class_obj: u64) -> Option<crate::world::view::ClassView<'t>> {
    // SAFETY: simulation thread holds the world; handle is 0 or a live class
    {
        crate::world::view::ClassView::of(t, class_obj)
    }
}

/// Safe view of a live stats handle (returns `None` when `stats == 0`).
pub(crate) fn stats_view<'t>(t: &'t RecordRead<'t>, stats: u64) -> Option<crate::world::view::StatsView<'t>> {
    // SAFETY: simulation thread holds the world; handle is 0 or a live stats object
    {
        crate::world::view::StatsView::of(t, stats)
    }
}

/// Raw handles can refer to an editor map. Coordinate queries use the order
/// map, with a published RTS header taking precedence over standalone terrain.
/// A unit's stored tile uses the active map.
#[derive(Clone, Copy)]
pub(super) enum TileSource {
    Handle(u64),
    Order(i64, i64),
    Unit(u64),
}

impl TileSource {
    fn source(self) -> MapSource {
        match self {
            Self::Handle(handle) => MapSource::ContainingTile(handle),
            Self::Order(..) => MapSource::Order,
            Self::Unit(_) => MapSource::Active(0),
        }
    }

    fn resolve<'a>(self, world: &crate::World, map: &'a crate::world::Map) -> Option<&'a crate::world::Tile> {
        match self {
            Self::Handle(handle) => map.tile_by_array_index(map.array_index_of_handle(handle)? as usize),
            Self::Order(x, y) => map.tile(x, y),
            Self::Unit(unit) => map.tile_at_pos(world.units().get_by_handle(unit)?.rts.mTile?),
        }
    }

    pub(super) fn in_world(self, world: &crate::World) -> Option<&crate::world::Tile> {
        self.resolve(world, self.source().select(world)?)
    }

    /// Preserve one position per entry, including null and stale handles.
    pub(super) fn unit_handles_in(self, world: &crate::World) -> Option<Vec<u64>> {
        let tile = self.in_world(world)?;
        Some(crate::world::TileView::from_tile(tile).units_in(world).map(|u| u.map_or(0, |u| u.handle())).collect())
    }
}

/// Runs `f` on a live `ClassView` (returns `None` when `class_obj == 0`).
pub(crate) fn with_class<R>(class_obj: u64, f: impl FnOnce(crate::world::view::ClassView<'_>) -> R) -> Option<R> {
    RecordRead::scope(|t| class_view(t, class_obj).map(f))
}

/// Runs `f` on a live `StatsView` (returns `None` when `stats == 0`).
pub(crate) fn with_stats<R>(stats: u64, f: impl FnOnce(crate::world::view::StatsView<'_>) -> R) -> Option<R> {
    RecordRead::scope(|t| stats_view(t, stats).map(f))
}

/// The last installed map can differ from the game's RTS map in the editor.
/// Active queries retain the optional handle check; terrain queries resolve
/// the exact installed handle, including an editor map behind a test game.
#[derive(Clone, Copy)]
pub(crate) enum MapSource {
    Active(u64),
    /// RTS publication can lag behind terrain installation, or select a
    /// different map while the editor is testing a game.
    Published,
    /// Orders can also run on the installed terrain of a standalone match.
    Order,
    Installed(u64),
    ContainingTile(u64),
}

/// Live startup can install a map before publishing the RTS header. Only
/// opt in to installed order inputs after standalone physics is configured.
pub(crate) fn standalone_orders(world: &crate::World) -> bool {
    world.map().is_some() && world.standalone_match()
}

/// Transport and scenario queries must use the same continent tables as
/// the active map. A staged game may have terrain before it publishes a
/// header, so only select path-manager terrain in standalone orders.
pub(crate) fn order_terrain(world: &crate::World) -> Option<&crate::astar::cm::EeAStarCmRecord> {
    if standalone_orders(world) {
        crate::astar::world_view::search_terrain(world)
    } else {
        world.continent_record.as_deref()
    }
}

/// Keep staged map views usable while the installed map can still differ.
pub(super) fn order_map(world: &crate::World) -> Option<crate::world::view::MapView<'_>> {
    if let Some(view) = WorldView::from_world(world) {
        return view.map();
    }
    if !standalone_orders(world) {
        return None;
    }
    world.map().map(crate::world::view::MapView::from_map)
}

pub(super) fn order_player(world: &crate::World, slot: usize) -> Option<crate::world::PlayerView<'_>> {
    if let Some(view) = WorldView::from_world(world) {
        return view.player(slot);
    }
    if !standalone_orders(world) {
        return None;
    }
    crate::world::PlayerView::from_world(world, crate::ids::PlayerId::from_index(slot)?)
}

impl MapSource {
    /// Keep explicit meshes authoritative, including inactive editor terrain.
    pub(crate) fn order_terrain(handle: u64) -> Self {
        if handle == 0 {
            Self::Order
        } else {
            Self::Installed(handle)
        }
    }

    fn published_handle(world: &crate::World) -> Option<u64> {
        // Only take the address. The arena validates it before any map read.
        Some(WorldView::from_world(world)?.rts().get().mMap.addr() as u64)
    }

    pub(crate) fn select(self, world: &crate::World) -> Option<&crate::world::Map> {
        match self {
            Self::Order if standalone_orders(world) => world.map(),
            Self::Order | Self::Published => world.map_by_handle(Self::published_handle(world)?),
            Self::Installed(handle) => world.map_by_handle(handle),
            Self::ContainingTile(tile) => world.map_for_tile(tile),
            Self::Active(expected) => world.map().filter(|m| expected == 0 || m.as_handle() == expected),
        }
    }

    pub(crate) fn read<R>(
        self,
        _owner: &dyn crate::world::game_hooks::GameWorld,
        f: impl FnOnce(&crate::World, &crate::world::Map) -> R,
        sim_world: &crate::World,
    ) -> Option<R> {
        self.select(sim_world).map(|map| f(sim_world, map))
    }

    pub(crate) fn select_mut(self, world: &mut crate::World) -> Option<&mut crate::world::Map> {
        match self {
            Self::Order if standalone_orders(world) => world.map_mut(),
            Self::Order | Self::Published => world.map_by_handle_mut(MapSource::published_handle(world)?),
            MapSource::Installed(handle) => world.map_by_handle_mut(handle),
            MapSource::ContainingTile(tile) => world.map_by_handle_mut(world.map_for_tile(tile)?.as_handle()),
            MapSource::Active(expected) => world.map_mut().filter(|m| expected == 0 || m.as_handle() == expected),
        }
    }
}

/// Couple map access to its world-side update, even if the installed
/// map has disappeared. No host callbacks run while selecting the map.
pub(crate) enum MapWrite {
    Plain(MapSource),
    ShowOutlines(Option<u64>),
    ClearOutlines,
}

impl MapWrite {
    fn target(self, world: &mut crate::World) -> Option<&mut crate::world::Map> {
        let source = match self {
            Self::Plain(source) => source,
            Self::ShowOutlines(handle) => {
                world.groups_mut().areas_shown = true;
                MapSource::Installed(handle?)
            }
            Self::ClearOutlines => {
                if !std::mem::take(&mut world.groups_mut().areas_shown) {
                    return None;
                }
                MapSource::Active(0)
            }
        };
        source.select_mut(world)
    }

    pub(crate) fn edit_in<R>(self, world: &mut crate::World, f: impl FnOnce(&mut crate::world::Map) -> R) -> Option<R> {
        self.target(world).map(f)
    }
}

/// Update fixtures supply equivalent clock fields without a live session.
#[cfg(test)]
#[derive(Default)]
pub(super) struct Tick {
    pub ms: i32,
    pub seconds: f32,
    pub number: u32,
}

/// Lookup in the registered class table, either from an object link or a table slot.
#[derive(Clone, Copy)]
pub enum ClassRef {
    Handle(u64),
    Slot(crate::ids::ClassId),
}

impl From<u64> for ClassRef {
    fn from(handle: u64) -> Self {
        Self::Handle(handle)
    }
}

impl From<crate::ids::ClassId> for ClassRef {
    fn from(id: crate::ids::ClassId) -> Self {
        Self::Slot(id)
    }
}

impl ClassRef {
    /// A table slot supplied by a file or UI index, without wrapping large values.
    pub fn at(index: usize) -> Option<Self> {
        Some(Self::Slot(crate::ids::ClassId::new(u16::try_from(index).ok()?)))
    }

    pub fn resolve(self, w: &crate::World) -> Option<&UnitClass> {
        self.in_table(w.unit_classes())
    }

    fn in_table(self, classes: &UnitClassTable) -> Option<&UnitClass> {
        match self {
            Self::Handle(handle) => classes.by_handle(handle),
            Self::Slot(id) => classes.get(id),
        }
    }
}

/// For terrain and death actions the requested class is authoritative,
/// even if the live unit has gone away or its current class differs.
pub(super) struct ClassUnit<'w> {
    pub world: &'w crate::World,
    pub class: &'w UnitClass,
    pub unit: Option<&'w Unit>,
}

#[cfg(test)]
mod terrain_tests {
    use super::{MapSource, MapWrite, TileSource};

    #[test]
    fn order_inputs_require_standalone_rate_and_yield_to_empty_publication() {
        use crate::world::{game_hooks::GameSession, view_tests::FakeWorld, Map, Player, WorldView};
        let mut world = crate::World::new();
        let player = Box::new(Player::new());
        let handle = player.as_handle();
        world.set_player(crate::ids::PlayerId::new(1).unwrap(), player);
        let map = world.install_map(Box::new(Map::new(1.)));
        assert!(MapSource::Order.select(&world).is_none());
        assert!(super::order_player(&world, 1).is_none());
        assert_eq!(crate::units::player_units::Roster::Slot(1).resolve(&world), 0);
        assert!(super::order_map(&world).is_none());
        world.set_standalone_rate(2, 1.);
        assert_eq!(MapSource::Order.select(&world).unwrap().as_handle(), map);
        assert_eq!(super::order_player(&world, 1).unwrap().handle(), handle);
        assert_eq!(crate::units::player_units::Roster::Slot(1).resolve(&world), handle);
        assert_eq!(crate::units::player_units::Roster::Slot(usize::MAX).resolve(&world), 0);
        assert_eq!(super::order_map(&world).unwrap().handle(), map);
        assert!(MapSource::Published.select(&world).is_none());
        let header = FakeWorld::default();
        GameSession::publish(&mut world, WorldView::fixture(&header).fixture_records());
        assert!(MapSource::Order.select(&world).is_none());
        assert!(super::order_player(&world, 1).is_none());
        assert_eq!(crate::units::player_units::Roster::Slot(1).resolve(&world), 0);
        assert!(super::order_map(&world).is_none());
    }

    #[test]
    fn units_follow_the_stored_position_on_the_active_map() {
        let mut world = crate::World::new();
        let (id, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
        let source = TileSource::Unit(unit);
        let resolve = |w: &crate::World| {
            let map = source.source().select(w)?;
            source.resolve(w, map).map(|tile| tile.height())
        };
        let make_map = |height| {
            let mut map = Box::new(crate::world::Map::new(1.0));
            map.rts.mSize = 2;
            map.reserve_tiles(1);
            map.reset_grid(4);
            let (i, _) = map.take_next_tile(height).unwrap();
            map.set_grid_slot(1, 1, Some(i));
            map
        };
        world.install_map(make_map(3.0));
        assert_eq!(resolve(&world), None);
        world.units_mut().get_mut(id).unwrap().rts.mTile = Some(crate::ids::TilePos::new(1, 1));
        assert_eq!(resolve(&world), Some(3.0));
        let later = world.install_map(make_map(4.5));
        assert_eq!(resolve(&world), Some(4.5));
        world.remove_map(later);
        assert_eq!(resolve(&world), Some(3.0));
        world.units_mut().remove(id);
        assert_eq!(resolve(&world), None);
    }

    #[test]
    fn map_and_tile_reads_and_edits_stay_with_their_owner() {
        let sim_world = &mut crate::World::new();
        use crate::world::game_hooks::{GameWorld, TestOwner};
        let a: &dyn GameWorld = &TestOwner(std::sync::Mutex::new(crate::World::new()));
        let b: &dyn GameWorld = &TestOwner(std::sync::Mutex::new(crate::World::new()));
        let install = |owner: &dyn GameWorld, height| {
            owner.update(|world| {
                let mut map = Box::new(crate::world::Map::new(1.0));
                map.rts.mSize = 1;
                map.reserve_tiles(1);
                map.reset_grid(1);
                let (idx, tile) = map.take_next_tile(height).unwrap();
                map.set_grid_slot(0, 0, Some(idx));
                (world.install_map(map), tile)
            })
        };
        let (map, tile) = install(a, 2.0);
        let (_, other) = install(b, 8.0);
        let order = TileSource::Order(0, 0);
        assert!(a.inspect(|w| order.in_world(w).is_none()));
        a.update(|w| w.set_standalone_rate(10, 1.));
        assert_eq!(a.inspect(|w| order.in_world(w).unwrap().as_handle()), tile);
        assert!(b.inspect(|w| order.in_world(w).is_none()));
        let src = TileSource::Handle(tile);
        assert_eq!(a.inspect(|w| src.in_world(w).unwrap().as_handle()), tile);
        assert!(b.inspect(|w| src.in_world(w).is_none()));
        assert_eq!(a.inspect(|w| src.unit_handles_in(w)), Some(vec![]));
        assert_eq!(b.inspect(|w| src.unit_handles_in(w)), None);
        let occupant = a.update(|world| {
            let mut unit = Box::new(crate::world::Unit::new(true));
            unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
            let (_, handle) = world.units_mut().insert(unit, true);
            world.map_mut().unwrap().tile_mut(0, 0).unwrap().add_unit_raw(handle);
            handle
        });
        b.update(|world| world.set_standalone_rate(10, 1.));
        assert_eq!(a.inspect(|w| order.unit_handles_in(w)), Some(vec![occupant]));
        assert_eq!(b.inspect(|w| order.unit_handles_in(w)), Some(vec![]));
        let source = MapSource::Installed(map);
        assert!(source.read(b, |_, _| (), sim_world).is_none());
        assert!(b.update(|w| source.select_mut(w).is_none()));
        a.update(|w| source.select_mut(w).unwrap().tile_mut(0, 0).unwrap().set_height(4.0));
        assert_eq!(a.inspect(|w| src.in_world(w).map(|t| t.height())), Some(4.0));
        assert_eq!(b.inspect(|w| TileSource::Handle(other).in_world(w).map(|t| t.height())), Some(8.0));
    }

    #[test]
    fn selection_publication_targets_the_drawn_map_but_clears_the_active_map_once() {
        use crate::world::map_fields::EeMapTileRun;
        let mut w = crate::World::new();
        let first = w.install_map(Box::new(crate::world::Map::new(1.0)));
        let second = w.install_map(Box::new(crate::world::Map::new(2.0)));
        let run = EeMapTileRun::default();
        w.map_mut().unwrap().tile_runs.push(run);
        MapWrite::ShowOutlines(Some(first)).target(&mut w).unwrap().tile_runs.push(run);
        assert_eq!(w.map_by_handle(first).unwrap().tile_runs, [run]);
        let clear = MapWrite::ClearOutlines.target(&mut w).unwrap();
        assert_eq!(clear.as_handle(), second);
        clear.tile_runs.clear();
        assert!(MapWrite::ClearOutlines.target(&mut w).is_none());
        assert_eq!(w.map_by_handle(first).unwrap().tile_runs, [run]);
        w.remove_map(first);
        for dropped in [Some(first), None] {
            assert!(MapWrite::ShowOutlines(dropped).target(&mut w).is_none());
            assert!(MapWrite::ClearOutlines.target(&mut w).is_some());
            assert!(MapWrite::ClearOutlines.target(&mut w).is_none());
        }
    }

    #[test]
    fn class_projection_resolves_slots_and_links_in_the_same_catalog() {
        use super::{ClassRef, UnitClass, UnitClassTable};
        use crate::ids::ClassId;

        let mut world = crate::World::new();
        let (source, target) = (ClassId::new(1), ClassId::new(2));
        let mut class = UnitClass::new();
        class.links.mProjectileClass = Some(target);
        let handle = world.unit_classes_mut().insert(source, class);
        let projectile = world.unit_classes_mut().insert(target, UnitClass::new());
        let project = |class: &UnitClass, classes: &UnitClassTable| {
            class.links.mProjectileClass.and_then(|id| classes.get(id)).map(UnitClass::as_handle)
        };
        for key in [ClassRef::Handle(handle), ClassRef::Slot(source)] {
            assert_eq!(key.resolve(&world).map(|c| project(c, world.unit_classes())), Some(Some(projectile)));
        }
        let query = crate::units::unit_queries::UnitQueries { class: handle, unit: 0 };
        assert!(query.resolve(&world).dispatch().unwrap().unit.is_none());
        world.unit_classes_mut().set_slot(target, 0);
        assert_eq!(ClassRef::Slot(source).resolve(&world).map(|c| project(c, world.unit_classes())), Some(None),);
        world.clear_unit_classes();
        assert!(query.resolve(&world).dispatch().is_none());
        assert_eq!(ClassRef::Handle(handle).resolve(&world).map(|c| project(c, world.unit_classes())), None);
    }

    #[test]
    fn editor_and_test_maps_keep_independent_terrain_handles() {
        let mut w = crate::World::new();
        let first = w.install_map(Box::new(crate::world::Map::new(1.0)));
        let editor = w.map_by_handle_mut(first).unwrap();
        editor.reserve_tiles(1);
        let (_, tile) = editor.take_next_tile(0.0).unwrap();
        let second = w.install_map(Box::new(crate::world::Map::new(2.0)));
        // No RTS world has been published. A terrain request without a
        // specific handle must not silently use the last installed map.
        assert!(MapSource::order_terrain(0).select(&w).is_none());
        let named = MapSource::order_terrain(first);
        assert_eq!(named.select(&w).unwrap().as_handle(), first);
        assert_eq!(MapSource::Active(0).select(&w).unwrap().as_handle(), second);
        assert!(MapSource::Active(first).select(&w).is_none());
        let by_tile = MapSource::ContainingTile(tile);
        assert_eq!(by_tile.select(&w).unwrap().as_handle(), first);
        assert!(MapSource::ContainingTile(tile + 1).select(&w).is_none());
        w.remove_map(first);
        assert!(by_tile.select(&w).is_none());
        assert!(named.select(&w).is_none());
    }
}

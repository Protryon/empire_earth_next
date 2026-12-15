//! A unit's records by its handle (units round 15, the data records pass): the hosts' field-only C++ cases
//! (`return theUnit->mHitPoints;` and the like) are answered here, before the C++ host is asked, from the records the
//! C++ classes derive from (world unit_fields.rs, unit_class_fields.rs, stats_fields.rs). A handle is the unit's
//! `RTSUnit*` (the first base of every unit object); each answer keeps the C++ statement's conversion.

// the game hosts use it; the unit tests' hosts answer from their own tables
#![cfg_attr(test, allow(dead_code))]
// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use crate::tech::nodes::EeTechNodeFields;
use crate::world::stats_fields::EeUnitsUnitClassUpgradeFields;
use crate::world::unit::Unit;
pub(crate) use crate::world::unit::UnitKey;
use crate::world::unit_class::{ClassQuery, UnitClass, UnitClassTable};
use crate::world::{UnitView, WorldRead, WorldView};
use ee_data::tables::EeDataGraphicObjectFields;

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

/// Resolves `handle`'s `mComplexUnit` in one arena borrow.
#[inline]
pub(crate) fn complex_handle(handle: u64) -> u64 {
    if handle == 0 {
        return 0;
    }
    with_unit(UnitKey::ComplexOf(handle), Unit::as_handle).unwrap_or(0)
}

/// Safe [`UnitView`] lookup for a live or dying unit handle via `w`'s [`Units`](crate::world::unit::Units) arena.
#[inline]
pub fn unit_view_in<'t>(t: &'t WorldRead, w: &crate::World, handle: u64) -> Option<UnitView<'t>> {
    UnitView::of_handle_in(t, w, handle)
}

/// Safe [`UnitView`] lookup for a live or dying unit handle via the [`Units`](crate::world::unit::Units) arena.
#[inline]
pub(crate) fn unit_view<'t>(t: &'t WorldRead, handle: u64) -> Option<UnitView<'t>> {
    UnitView::of(t, handle)
}

/// Looks up the arena [`Unit`] for `handle` in `w`, returning `None` if `handle == 0` or not in `Units`.
#[inline]
pub fn unit_in(w: &crate::World, handle: u64) -> Option<&Unit> {
    if handle == 0 {
        return None;
    }
    w.units().get_by_handle(handle)
}

/// Looks up the arena [`Unit`] mutably for `handle` in `w`, returning `None` if `handle == 0` or not in `Units`.
#[inline]
pub fn unit_mut_in(w: &mut crate::World, handle: u64) -> Option<&mut Unit> {
    if handle == 0 {
        return None;
    }
    w.units_mut().get_by_handle_mut(handle)
}

/// Runs `f` on the arena [`Unit`] for `handle`, returning `None` if `handle == 0` or not in `Units`.
/// Do not call a host function or reacquire the world inside `f`.
#[inline]
pub(crate) fn with_unit<R>(handle: impl Into<UnitKey>, f: impl FnOnce(&Unit) -> R) -> Option<R> {
    with_world_unit(handle, |_, _, unit| f(unit))
}

/// Runs `f` mutably on the arena [`Unit`] for `handle`, returning `None` if `handle == 0` or not in `Units`.
/// Do not call a host function or reacquire the world inside `f`.
#[inline]
pub(crate) fn with_unit_mut<R>(handle: u64, f: impl FnOnce(&mut Unit) -> R) -> Option<R> {
    if handle == 0 {
        return None;
    }
    crate::world::game_hooks::with_world_mut(|w| unit_mut_in(w, handle).map(f))
}

/// Update the complex fields of this exact record. This does not follow
/// the mComplexUnit link to a different part of a multi-part unit.
pub(crate) fn write_complex(
    unit: u64,
    edit: impl FnOnce(&mut crate::world::unit_fields::EeUnitsComplexUnitFields),
) -> bool {
    with_unit_mut(unit, |u| edit(&mut u.complex)).is_some()
}

/// Resolve the unit and its generational ID once. Linked records are read
/// from the same owner and callbacks must run after this borrow ends.
#[track_caller]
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

/// Resolves `unit` once by key and runs `f` with `(&World, &Unit, Option<&UnitClass>)`.
pub(crate) fn with_unit_and_class<R>(
    unit: impl Into<UnitKey>,
    f: impl FnOnce(&crate::world::World, &Unit, Option<&crate::world::UnitClass>) -> R,
) -> Option<R> {
    with_world_unit(unit, |w, _, u| f(w, u, u.unit.mUnitClass.and_then(|cid| w.class(cid))))
}

/// Runs `f` on the arena [`Unit`] for `handle` and its `mUnitClass`.
/// Do not call a host function or reacquire the world inside `f`.
#[inline]
pub(crate) fn with_unit_class<R>(handle: u64, f: impl FnOnce(&Unit, &crate::world::UnitClass) -> R) -> Option<R> {
    with_unit_and_class(handle, |_, u, class| class.map(|c| f(u, c)))?
}

/// Resolves an `Option<PlayerId>` to its transitional `u64` handle (`0` when `None` or absent) in `w`.
#[inline]
pub(crate) fn player_handle_in(w: &crate::World, id: Option<crate::ids::PlayerId>) -> u64 {
    id.map_or(0, |pid| w.player_handle(pid))
}

/// Resolves `handle`'s `mPlayer` to its transitional `u64` handle (`0` when `None` or absent) in one lock.
#[inline]
pub(crate) fn unit_player_handle(handle: u64) -> u64 {
    with_world_unit(handle, |w, _, u| player_handle_in(w, u.rts.mPlayer)).unwrap_or(0)
}

/// Resolves `handle`'s `mUnitClass` to its transitional `u64` handle (`0` when `None` or absent) in one lock.
#[inline]
pub(crate) fn unit_class_handle(handle: u64) -> u64 {
    with_unit_class(handle, |_, class| class.as_handle()).unwrap_or(0)
}

/// Resolves an `Option<TilePos>` to its transitional `u64` handle (`0` when `None` or absent) in `w`.
#[inline]
pub(crate) fn tile_handle_in(w: &crate::World, pos: Option<crate::ids::TilePos>) -> u64 {
    pos.and_then(|p| w.map()?.tile_at_pos(p)).map_or(0, crate::world::map::Tile::as_handle)
}

/// Runs `f` with a [`WorldRead`] token on the simulation thread.
#[inline]
pub(crate) fn with_read<R>(f: impl FnOnce(&WorldRead) -> R) -> R {
    let t = WorldRead::begin();
    f(&t)
}

/// Read only the map published as `gWorld.mMap`. Random map generation can
/// already have an installed terrain while the live map is still absent.
pub(super) fn published_map(token: &WorldRead) -> Option<crate::world::MapView<'_>> {
    token.view()?.map()
}

/// Safe view of a live tile handle (returns `None` when `tile == 0`).
pub(crate) fn tile_view<'t>(t: &'t WorldRead, tile: u64) -> Option<crate::world::TileView<'t>> {
    // SAFETY: simulation thread holds the world; handle is 0 or a live tile
    {
        crate::world::TileView::of(t, tile)
    }
}

/// Safe view of a live player handle (returns `None` when `player == 0`).
pub(crate) fn player_view<'t>(t: &'t WorldRead, player: u64) -> Option<crate::world::PlayerView<'t>> {
    // SAFETY: simulation thread holds the world; handle is 0 or a live player
    {
        crate::world::PlayerView::of(t, player)
    }
}

/// Safe view of a live class handle (returns `None` when `class_obj == 0`).
pub(crate) fn class_view<'t>(t: &'t WorldRead, class_obj: u64) -> Option<crate::world::view::ClassView<'t>> {
    // SAFETY: simulation thread holds the world; handle is 0 or a live class
    {
        crate::world::view::ClassView::of(t, class_obj)
    }
}

/// Safe view of a live group handle (returns `None` when `group == 0`).
pub(crate) fn group_view<'t>(t: &'t WorldRead, group: u64) -> Option<crate::world::GroupView<'t>> {
    crate::world::GroupView::of(t, group)
}

/// Safe view of a live stats handle (returns `None` when `stats == 0`).
pub(crate) fn stats_view<'t>(t: &'t WorldRead, stats: u64) -> Option<crate::world::view::StatsView<'t>> {
    // SAFETY: simulation thread holds the world; handle is 0 or a live stats object
    {
        crate::world::view::StatsView::of(t, stats)
    }
}

/// Safe view of a live tech node handle (returns `None` when `node == 0`).
pub(crate) fn node_view<'t>(t: &'t WorldRead, node: u64) -> Option<crate::world::tech_view::NodeView<'t>> {
    crate::world::tech_view::NodeView::of(t, node)
}

/// Runs `f` on a live `TileView` (returns `None` when `tile == 0`).
pub(crate) fn with_tile<R>(tile: u64, f: impl FnOnce(crate::world::TileView<'_>) -> R) -> Option<R> {
    with_read(|t| tile_view(t, tile).map(f))
}

/// Raw handles can refer to an editor map. Coordinate queries use the
/// published RTS map, while a unit's stored tile uses the active map.
#[derive(Clone, Copy)]
pub(super) enum TileSource {
    Handle(u64),
    Published(i64, i64),
    Unit(u64),
}

impl TileSource {
    fn source(self) -> MapSource {
        match self {
            Self::Handle(handle) => MapSource::ContainingTile(handle),
            Self::Published(..) => MapSource::Published,
            Self::Unit(_) => MapSource::Active(0),
        }
    }

    fn resolve<'a>(self, world: &crate::World, map: &'a crate::world::Map) -> Option<&'a crate::world::Tile> {
        match self {
            Self::Handle(handle) => map.tile_by_array_index(map.array_index_of_handle(handle)? as usize),
            Self::Published(x, y) => map.tile(x, y),
            Self::Unit(unit) => map.tile_at_pos(world.units().get_by_handle(unit)?.rts.mTile?),
        }
    }

    pub(super) fn read<R>(self, f: impl FnOnce(&crate::world::Tile) -> R) -> Option<R> {
        self.source().read(|world, map| self.resolve(world, map).map(f))?
    }

    /// Movement and placement compare identity across calls that can move the unit.
    pub(super) fn handle(self) -> u64 {
        self.read(crate::world::Tile::as_handle).unwrap_or(0)
    }

    /// Preserve one position per entry, including null and stale handles.
    pub(super) fn unit_handles(self) -> Option<Vec<u64>> {
        self.source().read(|world, map| {
            let tile = self.resolve(world, map)?;
            Some(crate::world::TileView::from_tile(tile).units_in(world).map(|u| u.map_or(0, |u| u.handle())).collect())
        })?
    }
}

/// Runs `f` on a live `PlayerView` (returns `None` when `player == 0`).
pub(crate) fn with_player<R>(player: u64, f: impl FnOnce(crate::world::PlayerView<'_>) -> R) -> Option<R> {
    with_read(|t| player_view(t, player).map(f))
}

/// Runs `f` on a live `ClassView` (returns `None` when `class_obj == 0`).
pub(crate) fn with_class<R>(class_obj: u64, f: impl FnOnce(crate::world::view::ClassView<'_>) -> R) -> Option<R> {
    with_read(|t| class_view(t, class_obj).map(f))
}

/// Runs `f` on a live `GroupView` (returns `None` when `group == 0`).
pub(crate) fn with_group<R>(group: u64, f: impl FnOnce(crate::world::GroupView<'_>) -> R) -> Option<R> {
    with_read(|t| group_view(t, group).map(f))
}

/// Runs `f` on a live `StatsView` (returns `None` when `stats == 0`).
pub(crate) fn with_stats<R>(stats: u64, f: impl FnOnce(crate::world::view::StatsView<'_>) -> R) -> Option<R> {
    with_read(|t| stats_view(t, stats).map(f))
}

/// Runs `f` on a live `NodeView` (returns `None` when `node == 0`).
pub(crate) fn with_node<R>(node: u64, f: impl FnOnce(crate::world::tech_view::NodeView<'_>) -> R) -> Option<R> {
    with_read(|t| node_view(t, node).map(f))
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
    Installed(u64),
    ContainingTile(u64),
}

impl MapSource {
    pub(crate) fn terrain(handle: u64) -> Self {
        if handle == 0 {
            Self::Published
        } else {
            Self::Installed(handle)
        }
    }

    fn published_handle(world: &crate::World) -> Option<u64> {
        // Only take the address. The arena validates it before any map read.
        Some(WorldView::from_world(world)?.rts().get().mMap.addr() as u64)
    }

    pub(super) fn select(self, world: &crate::World) -> Option<&crate::world::Map> {
        match self {
            Self::Published => world.map_by_handle(Self::published_handle(world)?),
            Self::Installed(handle) => world.map_by_handle(handle),
            Self::ContainingTile(tile) => world.map_for_tile(tile),
            Self::Active(expected) => world.map().filter(|m| expected == 0 || m.as_handle() == expected),
        }
    }

    pub(crate) fn read<R>(self, f: impl FnOnce(&crate::World, &crate::world::Map) -> R) -> Option<R> {
        crate::world::game_hooks::with_world(|world| self.select(world).map(|map| f(world, map)))
    }

    pub(crate) fn edit<R>(self, f: impl FnOnce(&mut crate::world::Map) -> R) -> Option<R> {
        MapWrite::Plain(self).edit(f)
    }
}

/// Couple map access to its world-side update, even if the installed
/// map has disappeared. No host callbacks run while selecting the map.
pub(crate) enum MapWrite<'a> {
    Plain(MapSource),
    BindGenerator { installed: u64, generator: &'a mut crate::rmap::object::RandomMap },
    ShowOutlines(Option<u64>),
    ClearOutlines,
}

impl MapWrite<'_> {
    fn target(self, world: &mut crate::World) -> Option<&mut crate::world::Map> {
        let source = match self {
            Self::Plain(source) => source,
            Self::BindGenerator { installed, generator } => {
                generator.bind_script_tables(world);
                MapSource::Installed(installed)
            }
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
        match source {
            MapSource::Published => world.map_by_handle_mut(MapSource::published_handle(world)?),
            MapSource::Installed(handle) => world.map_by_handle_mut(handle),
            MapSource::ContainingTile(tile) => world.map_by_handle_mut(world.map_for_tile(tile)?.as_handle()),
            MapSource::Active(expected) => world.map_mut().filter(|m| expected == 0 || m.as_handle() == expected),
        }
    }

    pub(crate) fn edit<R>(self, f: impl FnOnce(&mut crate::world::Map) -> R) -> Option<R> {
        crate::world::game_hooks::with_world_mut(|world| self.target(world).map(f))
    }
}

/// Runs `f` mutably on the tile for `tile` in the active map.
/// Never call any host function or `with_world*` inside `f`.
pub(crate) fn with_tile_mut<R>(tile: u64, f: impl FnOnce(&mut crate::world::map::Tile) -> R) -> Option<R> {
    if tile == 0 {
        return None;
    }
    MapSource::Active(0)
        .edit(|m| {
            let idx = m.array_index_of_handle(tile)?;
            m.tile_by_array_index_mut(idx as usize).map(f)
        })
        .flatten()
}

/// Apply the edit even during save restoration. Only return follow-up work
/// (such as rescaling live units) during normal play. Callers run it after
/// releasing the world so callbacks can acquire their own borrows.
#[track_caller]
pub(crate) fn edit_before_live_update<R>(edit: impl FnOnce(&mut crate::World) -> Option<R>) -> Option<R> {
    crate::world::game_hooks::with_world_mut(|world| {
        let update = edit(world)?;
        let loading = WorldView::from_world(world).is_some_and(|view| view.loading_saved_game());
        (!loading).then_some(update)
    })
}

/// Tick data used by unit updates, searches and captures. Copy the clock values
/// without retaining a borrow of physics across any simulation call.
#[derive(Default)]
pub(super) struct Tick {
    pub game_time: i32,
    pub ms: i32,
    pub seconds: f32,
    pub number: u32,
    pub random: i32,
}

pub(super) fn current_tick() -> Tick {
    with_read(|token| {
        let Some(record) = token.view().and_then(|w| w.physics()) else {
            return Tick::default();
        };
        let tick = record.get();
        Tick {
            game_time: tick.mGameTime,
            ms: tick.mTickTimeMs,
            seconds: tick.mTickSeconds,
            number: tick.mNumTicksDone,
            random: tick.mTickRandom,
        }
    })
}

/// Runs `f` on `handle`'s `mStats` (`EeUnitsUnitClassUpgradeFields`), returning `None` if absent.
#[inline]
pub fn with_unit_stats<R>(handle: u64, f: impl FnOnce(&EeUnitsUnitClassUpgradeFields) -> R) -> Option<R> {
    with_unit_upgrade(handle, |upgrade| f(&upgrade.fields))
}

/// Runs `f` on `handle`'s `mStats` (`UnitClassUpgrade`), returning `None` if absent.
#[inline]
pub(crate) fn with_unit_upgrade<R>(handle: u64, f: impl FnOnce(&crate::world::UnitClassUpgrade) -> R) -> Option<R> {
    with_world_unit(handle, |w, _, u| {
        let st = crate::ids::StatsHandle::opt_u64(u.unit.mStats);
        Some(f(w.upgrade(st)?))
    })?
}

/// Lookup in the registered class table, either from an object link or a table slot.
pub enum ClassRef {
    Handle(u64),
    Slot(crate::ids::ClassId),
}

impl From<u64> for ClassRef {
    fn from(handle: u64) -> Self {
        Self::Handle(handle)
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

/// A class and its related records, including its projectile, must come
/// from one catalog. This lookup needs no access to the live unit arena.
struct ClassProjection<F> {
    key: ClassRef,
    project: F,
}

impl<R, F: FnOnce(&UnitClass, &UnitClassTable) -> R> ClassQuery for ClassProjection<F> {
    type Output = Option<R>;

    fn read(self, classes: &UnitClassTable) -> Option<R> {
        let class = self.key.in_table(classes)?;
        Some((self.project)(class, classes))
    }
}

pub fn with_class_ref<R>(
    key: impl Into<ClassRef>,
    project: impl FnOnce(&UnitClass, &UnitClassTable) -> R,
) -> Option<R> {
    ClassProjection { key: key.into(), project }.query()
}

/// For terrain and death actions the requested class is authoritative,
/// even if the live unit has gone away or its current class differs.
pub(super) struct ClassUnit<'w> {
    pub world: &'w crate::World,
    pub class: &'w UnitClass,
    pub unit: Option<&'w Unit>,
}

impl<'w> ClassUnit<'w> {
    pub(super) fn resolve(world: &'w crate::World, class: u64, unit: u64) -> Option<Self> {
        Some(Self { world, class: world.unit_classes().by_handle(class)?, unit: unit_in(world, unit) })
    }

    pub(super) fn inspect<R>(class: u64, unit: u64, read: impl FnOnce(ClassUnit<'_>) -> Option<R>) -> Option<R> {
        crate::world::game_hooks::with_world(|world| read(ClassUnit::resolve(world, class, unit)?))
    }
}

/// Changes the record of the tech node a host call names by its handle (`TechNodeId::to_raw`; panics for none:
/// the callers pass a live node).
pub(crate) fn update_node<R>(node: u64, f: impl FnOnce(&mut EeTechNodeFields) -> R) -> R {
    let n = crate::tech::tree_objects::from_handle(node as i64).expect("a live tech node");
    crate::tech::tree_objects::with_node_mut(n, f)
}

/// Runs `f` on the data of the tech node a host call names by its handle, returning `None` without node or data.
#[inline]
pub(crate) fn with_node_data<R>(n: u64, f: impl FnOnce(&crate::tech::store::TechNodeData) -> R) -> Option<R> {
    crate::tech::tree_objects::with_node_data(crate::tech::tree_objects::from_handle(n as i64)?, f)
}

/// Runs `f` on a validated `EEGraphicObject`'s fields snapshot, returning `None` if `object` is 0 or not registered.
#[inline]
pub(crate) fn with_graphic_fields<R>(object: u64, f: impl FnOnce(&EeDataGraphicObjectFields) -> R) -> Option<R> {
    if object == 0 {
        return None;
    }
    let fields = crate::world::game_hooks::shared().graphics.fields(object)?;
    Some(f(&fields))
}

#[cfg(test)]
mod terrain_tests {
    use super::{MapSource, MapWrite, TileSource};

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
        use super::{ClassProjection, ClassQuery, ClassRef, ClassUnit, UnitClass, UnitClassTable};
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
            assert_eq!(ClassProjection { key, project }.read(world.unit_classes()), Some(Some(projectile)));
        }
        assert!(ClassUnit::resolve(&world, handle, 0).unwrap().unit.is_none());
        world.unit_classes_mut().set_slot(target, 0);
        assert_eq!(ClassProjection { key: ClassRef::Slot(source), project }.read(world.unit_classes()), Some(None));
        world.clear_unit_classes();
        assert!(ClassUnit::resolve(&world, handle, 0).is_none());
        assert_eq!(ClassProjection { key: ClassRef::Handle(handle), project }.read(world.unit_classes()), None);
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
        assert!(MapSource::terrain(0).select(&w).is_none());
        let named = MapSource::terrain(first);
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

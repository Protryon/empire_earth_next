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
use crate::world::{UnitView, WorldRead, WorldView};
use ee_data::tables::EeDataGraphicObjectFields;

/// Runs `f` on the world's [`Units`](crate::world::unit::Units) arena.
/// Never call any host function or `with_store` inside `f` (lock ordering invariant).
#[inline]
pub(crate) fn with_units<R>(f: impl FnOnce(&crate::world::unit::Units) -> R) -> R {
    crate::world::game_hooks::with_world(|w| f(w.units()))
}

/// Runs `f` mutably on the world's [`Units`](crate::world::unit::Units) arena.
/// Never call any host function or `with_store` inside `f` (lock ordering invariant).
#[inline]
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

/// Resolves a transitional `u64` handle to a [`UnitId`](crate::ids::UnitId) via the global `Units` arena.
#[inline]
pub(crate) fn unit_id(handle: u64) -> Option<crate::ids::UnitId> {
    if handle == 0 {
        return None;
    }
    with_units(|units| units.id_of_handle(handle))
}

/// Resolves an `Option<UnitId>` to its transitional `u64` handle (`0` when `None` or absent) via the global `Units` arena.
#[inline]
pub(crate) fn unit_handle(id: Option<crate::ids::UnitId>) -> u64 {
    let Some(id) = id else {
        return 0;
    };
    with_units(|units| units.handle_of(id).unwrap_or(0))
}

/// Runs `f` on `unit`'s complex unit (`mComplexUnit`).
pub(crate) fn with_complex_unit<R>(unit: u64, f: impl FnOnce(&Unit) -> R) -> Option<R> {
    with_units(|units| {
        let u = units.get_by_handle(unit)?;
        let cid = u.unit.mComplexUnit?;
        units.get(cid).map(f)
    })
}

/// Resolves `handle`'s `mComplexUnit` in one arena borrow.
#[inline]
pub(crate) fn complex_handle(handle: u64) -> u64 {
    if handle == 0 {
        return 0;
    }
    with_complex_unit(handle, Unit::as_handle).unwrap_or(0)
}

/// Safe [`UnitView`] lookup for a live or dying unit handle via `w`'s [`Units`](crate::world::unit::Units) arena.
#[inline]
pub fn unit_view_in<'t>(t: &'t WorldRead, w: &crate::World, handle: u64) -> Option<UnitView<'t>> {
    UnitView::of_handle_in(t, w, handle)
}

/// Safe [`UnitView`] lookup for a live or dying unit handle via the [`Units`](crate::world::unit::Units) arena.
#[inline]
pub(crate) fn unit_view<'t>(t: &'t WorldRead, handle: u64) -> Option<UnitView<'t>> {
    crate::world::game_hooks::with_world(|w| unit_view_in(t, w, handle))
}

/// Resolve links from the same World as the unit. Release the borrow before host callbacks.
#[inline]
pub(crate) fn with_unit_view<'t, R>(
    t: &'t WorldRead,
    handle: u64,
    f: impl FnOnce(&crate::World, UnitView<'t>) -> R,
) -> Option<R> {
    crate::world::game_hooks::with_world(|w| unit_view_in(t, w, handle).map(|u| f(w, u)))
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
/// Never call any host function or `with_store` inside `f` (lock ordering invariant).
#[inline]
pub(crate) fn with_unit<R>(handle: u64, f: impl FnOnce(&Unit) -> R) -> Option<R> {
    if handle == 0 {
        return None;
    }
    crate::world::game_hooks::with_world(|w| unit_in(w, handle).map(f))
}

/// Runs `f` mutably on the arena [`Unit`] for `handle`, returning `None` if `handle == 0` or not in `Units`.
/// Never call any host function or `with_store` inside `f` (lock ordering invariant).
#[inline]
pub(crate) fn with_unit_mut<R>(handle: u64, f: impl FnOnce(&mut Unit) -> R) -> Option<R> {
    if handle == 0 {
        return None;
    }
    crate::world::game_hooks::with_world_mut(|w| unit_mut_in(w, handle).map(f))
}

/// Resolve a unit and a linked record under the same World borrow.
#[inline]
pub(crate) fn with_world_unit<R>(handle: u64, read: impl FnOnce(&crate::World, &Unit) -> R) -> Option<R> {
    if handle == 0 {
        return None;
    }
    crate::world::game_hooks::with_world(|w| unit_in(w, handle).map(|u| read(w, u)))
}

/// Resolves `unit` once by handle and runs `f` with `(&World, &Unit, Option<&UnitClass>)`.
pub(crate) fn with_unit_and_class<R>(
    unit: u64,
    f: impl FnOnce(&crate::world::World, &Unit, Option<&crate::world::UnitClass>) -> R,
) -> Option<R> {
    with_world_unit(unit, |w, u| f(w, u, u.unit.mUnitClass.and_then(|cid| w.class(cid))))
}

/// Runs `f` on the arena [`Unit`] for `handle` and its `mUnitClass`.
/// Never call any host function or `with_store` inside `f` (lock ordering invariant).
#[inline]
pub(crate) fn with_unit_class<R>(handle: u64, f: impl FnOnce(&Unit, &crate::world::UnitClass) -> R) -> Option<R> {
    with_unit_and_class(handle, |_, u, class| class.map(|c| f(u, c)))?
}

/// Resolves an `Option<PlayerId>` to its transitional `u64` handle (`0` when `None` or absent) in `w`.
#[inline]
pub(crate) fn player_handle_in(w: &crate::World, id: Option<crate::ids::PlayerId>) -> u64 {
    id.map_or(0, |pid| w.player_handle(pid))
}

/// Resolves an `Option<PlayerId>` to its transitional `u64` handle (`0` when `None` or absent).
#[inline]
pub(crate) fn player_handle(id: Option<crate::ids::PlayerId>) -> u64 {
    let Some(pid) = id else {
        return 0;
    };
    crate::world::game_hooks::with_world(|w| w.player_handle(pid))
}

/// Resolves `handle`'s `mPlayer` to its transitional `u64` handle (`0` when `None` or absent) in one lock.
#[inline]
pub(crate) fn unit_player_handle(handle: u64) -> u64 {
    with_world_unit(handle, |w, u| player_handle_in(w, u.rts.mPlayer)).unwrap_or(0)
}

/// Resolves an `Option<ClassId>` to its transitional `u64` handle (`0` when `None` or absent) using the active table.
#[inline]
pub(crate) fn class_handle(id: Option<crate::ids::ClassId>) -> u64 {
    id.and_then(|cid| crate::world::unit_class::class_handle_at(cid.index())).unwrap_or(0)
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

/// Resolves `handle`'s `mTile` to its transitional `u64` handle (`0` when `None` or absent) in one lock.
#[inline]
pub(crate) fn unit_tile_handle(handle: u64) -> u64 {
    with_world_unit(handle, |w, u| tile_handle_in(w, u.rts.mTile)).unwrap_or(0)
}

pub(crate) fn read_token() -> WorldRead {
    // SAFETY: the hosts' callers run on the thread that holds the world
    {
        WorldRead::begin()
    }
}

/// Runs `f` with a [`WorldRead`] token on the simulation thread.
#[inline]
pub(crate) fn with_read<R>(f: impl FnOnce(&WorldRead) -> R) -> R {
    let t = read_token();
    f(&t)
}

/// Read only the map published as `gWorld.mMap`. Random map generation can
/// already have an installed terrain while the live map is still absent.
pub(crate) fn with_published_map<R>(f: impl FnOnce(crate::world::MapView<'_>) -> R) -> Option<R> {
    with_read(|token| WorldView::global(token)?.map().map(f))
}

/// Safe view of a live tile handle (returns `None` when `tile == 0`).
pub(crate) fn tile_view<'t>(t: &'t WorldRead, tile: u64) -> Option<crate::world::TileView<'t>> {
    // SAFETY: simulation thread holds the world; handle is 0 or a live tile
    {
        crate::world::TileView::of(t, tile)
    }
}

/// Reads `(mNext, mPrev)` from a unit's owned [`RtsUnitLink`](crate::world::unit::RtsUnitLink) via its encoded
/// [`UnitId`](crate::ids::UnitId) tile-node handle (`0` or stale id returns `(0, 0)`).
pub(crate) fn tile_node_links(node: u64) -> (u64, u64) {
    let Some(id) = crate::ids::UnitId::from_raw(node) else {
        return (0, 0);
    };
    with_units(|units| units.get(id).and_then(|u| u.tile_node).map_or((0, 0), |l| (l.next as u64, l.prev as u64)))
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
    Installed(u64),
}

impl MapSource {
    #[cfg(not(test))]
    pub(crate) fn terrain(handle: u64) -> Self {
        use crate::units::uu::UuHost;
        Self::Installed(if handle == 0 { crate::units::uu_host::Game.map() } else { handle })
    }

    fn select(self, world: &crate::World) -> Option<&crate::world::Map> {
        match self {
            Self::Installed(handle) => world.map_by_handle(handle),
            Self::Active(expected) => world.map().filter(|m| expected == 0 || m.as_handle() == expected),
        }
    }

    pub(crate) fn read<R>(self, f: impl FnOnce(&crate::world::Map) -> R) -> Option<R> {
        crate::world::game_hooks::with_world(|world| self.select(world).map(f))
    }

    pub(crate) fn edit<R>(self, f: impl FnOnce(&mut crate::world::Map) -> R) -> Option<R> {
        crate::world::game_hooks::with_world_mut(|world| {
            let map = match self {
                Self::Installed(handle) => world.map_by_handle_mut(handle),
                Self::Active(expected) => world.map_mut().filter(|m| expected == 0 || m.as_handle() == expected),
            }?;
            Some(f(map))
        })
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

/// Runs `f` on the player for `player` in `World`.
/// Never call any host function or re-enter the world lock inside `f`.
pub(crate) fn with_player_ref<R>(player: u64, f: impl FnOnce(&crate::world::Player) -> R) -> Option<R> {
    if player == 0 {
        return None;
    }
    crate::world::game_hooks::with_world(|w| {
        let id = w.player_id_of_addr(player as usize)?;
        w.player(id).map(f)
    })
}

/// Runs `f` mutably on the player for `player` in `World`.
/// Never call any host function or re-enter the world lock inside `f`.
pub(crate) fn with_player_mut<R>(player: u64, f: impl FnOnce(&mut crate::world::Player) -> R) -> Option<R> {
    if player == 0 {
        return None;
    }
    crate::world::game_hooks::with_world_mut(|w| {
        let id = w.player_id_of_addr(player as usize)?;
        w.player_mut(id).map(f)
    })
}

/// `gWorld.mLoadingSavedGame`.
pub(crate) fn loading_saved_game() -> bool {
    let t = read_token();
    WorldView::global(&t).is_some_and(|w| w.loading_saved_game())
}

/// Runs `f` mutably on `gWorld`'s `EeWorldFields` record on the simulation thread.
pub(crate) fn with_world_fields_mut<R>(f: impl FnOnce(&mut crate::records::EeWorldFields) -> R) -> Option<R> {
    let t = read_token();
    let ptr = WorldView::global(&t)?.fields().ptr().cast_mut();
    // SAFETY: a live, unaliased record (host contract, unverified: census-laundering.md)
    Some(f(unsafe { crate::world::unit_arrays::mut_at(ptr as usize) }))
}

/// Reads `gPhysics`'s saved block (`EeUnitsPhysicsSaved`), if `gPhysics` is live.
pub(crate) fn physics_saved(w: &WorldView<'_>) -> Option<crate::units::physics_save::EeUnitsPhysicsSaved> {
    Some(*w.physics()?.get())
}

/// Tick data used by unit searches and captures. Copy only these two words,
/// without retaining a borrow of physics across any simulation call.
#[derive(Default)]
pub(super) struct Tick {
    pub number: u32,
    pub random: i32,
}

pub(super) fn current_tick() -> Tick {
    with_read(|token| {
        let Some(record) = WorldView::global(token).and_then(|w| w.physics()) else {
            return Tick::default();
        };
        let tick = record.get();
        Tick { number: tick.mNumTicksDone, random: tick.mTickRandom }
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
    with_world_unit(handle, |w, u| {
        let st = crate::ids::StatsHandle::opt_u64(u.unit.mStats);
        Some(f(w.upgrade(st)?))
    })?
}

/// Lookup in the registered class table, either from an object link or a table slot.
pub(crate) enum ClassRef {
    Handle(u64),
    Slot(crate::ids::ClassId),
}

impl From<u64> for ClassRef {
    fn from(handle: u64) -> Self {
        Self::Handle(handle)
    }
}

impl ClassRef {
    pub(crate) fn resolve(self, w: &crate::World) -> Option<&crate::world::UnitClass> {
        match self {
            Self::Handle(handle) => w.unit_classes().by_handle(handle),
            Self::Slot(id) => w.class(id),
        }
    }
}

/// Reads one registered class without retaining the world while using the result.
#[inline]
pub(crate) fn with_class_ref<R>(key: impl Into<ClassRef>, f: impl FnOnce(&crate::world::UnitClass) -> R) -> Option<R> {
    crate::world::game_hooks::with_world(|w| key.into().resolve(w).map(f))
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
    use super::MapSource;

    #[test]
    fn editor_and_test_maps_keep_independent_terrain_handles() {
        let mut w = crate::World::new();
        let first = w.install_map(Box::new(crate::world::Map::new(1.0)));
        let second = w.install_map(Box::new(crate::world::Map::new(2.0)));
        let named = MapSource::Installed(first);
        assert_eq!(named.select(&w).unwrap().as_handle(), first);
        assert_eq!(MapSource::Active(0).select(&w).unwrap().as_handle(), second);
        assert!(MapSource::Active(first).select(&w).is_none());
        w.remove_map(first);
        assert!(named.select(&w).is_none());
    }
}

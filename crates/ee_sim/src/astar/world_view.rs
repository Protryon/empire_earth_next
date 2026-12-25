//! A* tile and flood views. Searches retain only map, recording and fill data
//! between runs. Each expansion borrows one world for all its tile queries,
//! including quiet queries made by modifiers. The query numbers and order
//! of non-quiet answers are part of the ASRN capture format.

use crate::astar::area_goals::{AreaView, EeAStarBlocker, EeAStarContinentInfo, EeAStarPathAreaInfo};
use crate::astar::cm::EeAStarCmRecord;
use crate::astar::goals::View;
use crate::astar::kinds::ForestKind;
use crate::astar::machine::TileStep;
use crate::astar::modifier_obj;
use crate::astar::modifiers::{ModView, Skip};
use crate::astar::path_goals::PathView;
use crate::astar::search_note::{self, NoteKind};
use crate::game_ids::ResourceType;
use crate::game_ids::TerrainType;
use crate::ids::{AreaHandle, ClassId, GroupId, MapHandle, PlayerId, SavedUnitId, UnitHandle, UnitId};
use crate::unit_ids::EEUnitActionID;
use crate::unit_ids::{Domains, EEUnitCategory};
use crate::world::{Map, TileView, UnitView, WorldView};
use ee_data::known;

// ---- the C++ facts

#[cfg(not(test))]
use crate::units::unit_calls::game::is_passable_by_in as passable_by;

/// The manager's `GetPathAreaAt` and `GetHillAt` as the view asks them: the queries with their CNTQ records
/// (cm_queries.rs; none before the manager is registered).
pub(crate) fn view_hill_at(world: &crate::World, x: i32, y: i32) -> Option<AreaHandle> {
    view_area_at(world, search_terrain(world), crate::astar::cm_queries::CmArea::Hill, x, y)
}

fn view_area_at(
    world: &crate::World,
    terrain: Option<&EeAStarCmRecord>,
    kind: crate::astar::cm_queries::CmArea,
    x: i32,
    y: i32,
) -> Option<AreaHandle> {
    terrain?.area_at_in(world, kind, crate::astar::continent_grid::TilePoint { x, y })
}

#[cfg(test)]
pub(crate) mod cpp {
    pub(super) fn passable_by(
        _: &crate::World,
        _u: crate::ids::UnitHandle,
        _w: Option<crate::ids::UnitHandle>,
    ) -> bool {
        true
    }
}
#[cfg(test)]
use cpp::*;

/// A view of the world: `map` the search's map, `quiet` a modifier's view whose answers are not noted.
#[derive(Debug)]
pub struct EeAStarWorldView {
    pub map: Option<MapHandle>,
    pub quiet: bool,
    pub(crate) notes: search_note::Notes,
    pub(super) draws: SearchDraws,
    #[cfg(test)]
    pub(crate) terrain_rows: Vec<Vec<u8>>,
    pub(crate) choke: Option<Box<crate::astar::choke::Grids>>,
}

impl Default for EeAStarWorldView {
    fn default() -> Self {
        Self {
            map: None,
            quiet: true,
            choke: None,
            notes: Default::default(),
            draws: Default::default(),
            #[cfg(test)]
            terrain_rows: Vec::new(),
        }
    }
}

/// The gameplay draws of one expansion, which only reads the World. They come from a copy of its generator, and
/// [`SearchDraws::commit`] makes the World draw as many.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct SearchDraws {
    ahead: ee_base::random::RandomStream,
    taken: u32,
}

impl SearchDraws {
    pub(super) fn of(world: &crate::World) -> Self {
        Self { ahead: world.gameplay_stream(), taken: 0 }
    }

    pub(super) fn draw(&mut self) -> f32 {
        self.taken += 1;
        self.ahead.generate()
    }

    pub(super) fn commit(self, world: &mut crate::World) {
        for _ in 0..self.taken {
            world.draw();
        }
    }
}

/// Install the live map's continent tables. No game storage or lifetime
/// extension is needed, even when the World later moves into a session.
pub fn install_manager(world: &mut crate::World) -> &mut EeAStarCmRecord {
    let mut record = EeAStarCmRecord::new();
    record.tables_mut().recording = Some(world.shared.recording.clone());
    std::sync::Arc::get_mut(world.continent_record.insert(std::sync::Arc::new(record))).unwrap()
}

/// A staged standalone map can supply its own tables before publication.
pub(crate) fn search_terrain(world: &crate::World) -> Option<&EeAStarCmRecord> {
    world.path_manager.as_ref().and_then(|manager| manager.terrain.as_deref()).or(world.continent_record.as_deref())
}

/// Rebind restored player areas on the same grid used by path queries.
pub(crate) fn search_terrain_mut(world: &mut crate::World) -> Option<&mut EeAStarCmRecord> {
    world
        .path_manager
        .as_mut()
        .and_then(|manager| manager.terrain.as_mut())
        .or(world.continent_record.as_mut())
        .map(std::sync::Arc::make_mut)
}

/// The physics checksum is zero before this world has a continent manager.
pub fn continent_checksum(world: &crate::World) -> u32 {
    search_terrain(world).map_or(0, |record| record.checksum as u32)
}

/// The dimensions and active terrain limits used by map searches.
/// During editor loads the terrain can differ from the continent manager.
pub(crate) struct SearchMap {
    pub dimensions: Option<(u32, u32)>,
    pub limits: [i32; 2],
}

pub(crate) fn search_map_in(world: &crate::World) -> SearchMap {
    SearchMap {
        dimensions: search_terrain(world).map(|r| (r.width, r.height)),
        limits: world.map().map(|map| [map.rts.l195614, map.rts.l195610]).unwrap_or_default(),
    }
}

/// What a search asks of the world, by its number in the capture files.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
enum Question {
    HasTile = 1,
    Terrain = 2,
    Edge = 3,
    HasUnits = 4,
    AiValue = 5,
    HeightLevel = 6,
    ContinentId = 7,
    ContinentAt = 8,
    TileFlag = 9,
    TileValue = 10,
    PathAreaAt = 11,
    PathArea = 12,
    StoredPathAreaId = 13,
    ChokeTile = 14,
    ResourceKind = 15,
    HasBlocker = 16,
    FirstBlockerId = 17,
    FirstBlocker = 18,
    FirstObstacleId = 19,
    OwnWallFirst = 20,
    AreaGateOwner = 21,
    SectorGateOwner = 22,
    LiveDock = 23,
    LiveSpaceDock = 24,
    CanMoveOn = 25,
    ArePassable = 26,
    CrowdCost = 27,
    IsWide = 28,
    FormationRank = 29,
    IgnoresFormation = 30,
    RankProbe = 31,
    CanEnter = 32,
    ModifierCost = 33,
}

/// the path goals' full hit point fraction (.rdata 0x439ff4)
const FULL: f32 = 1.0;

// ---- the pure decisions

/// What the area fills read of a unit on a tile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct TileUnit {
    pub id: Option<SavedUnitId>,
    pub hit_points: i64,
    /// `None`: no class
    pub category: Option<EEUnitCategory>,
    pub unit_type: ClassId,
    pub blocks_tile: bool,
    pub is_wall: bool,
    pub foundation: bool,
    pub player_id: PlayerId,
}

impl TileUnit {
    fn blocker(&self) -> EeAStarBlocker {
        EeAStarBlocker {
            unit_id: self.id,
            player_id: self.player_id,
            is_gate: self.category == Some(EEUnitCategory::kUnitCategoryGate),
            is_wall: self.is_wall,
        }
    }

    fn alive_or_resource(&self) -> bool {
        self.hit_points > 0 || self.category == Some(EEUnitCategory::kUnitCategoryResource)
    }
    /// The area fills' blocker: (it blocks tiles or is a gate), not a foundation, alive or a resource.
    pub(crate) fn blocks_area(&self) -> bool {
        (self.blocks_tile || self.category == Some(EEUnitCategory::kUnitCategoryGate))
            && !self.foundation
            && self.alive_or_resource()
    }
    /// `GetFirstObstacleID`'s test (the same facts in its own order).
    pub(crate) fn is_obstacle(&self) -> bool {
        self.alive_or_resource()
            && ((self.blocks_tile && !self.foundation) || self.category == Some(EEUnitCategory::kUnitCategoryGate))
    }
}

/// Classify the tree by its class, even if the terrain has a different climate.
pub(crate) fn resource_kind(unit_type: ClassId) -> ForestKind {
    use known::unit::{
        TREE_01_MAPLE, TREE_02_MAPLE, TREE_03_SPRUCE, TREE_07_SPRUCE, TREE_09_SPRUCE, TREE_10_SPRUCE, TREE_11_SPRUCE,
        TREE_12_SPRUCE, TREE_15_CACTUS, TREE_16_CACTUS, TREE_18, TREE_19, TREE_20, TREE_21_PALM, TREE_24, TREE_25,
    };
    match unit_type {
        TREE_01_MAPLE | TREE_02_MAPLE | TREE_03_SPRUCE | TREE_07_SPRUCE | TREE_09_SPRUCE | TREE_10_SPRUCE
        | TREE_11_SPRUCE | TREE_12_SPRUCE | TREE_15_CACTUS | TREE_16_CACTUS => ForestKind::NewEngland,
        TREE_18 | TREE_19 | TREE_20 | TREE_21_PALM | TREE_24 | TREE_25 => ForestKind::Desert,
        _ => ForestKind::Jungle,
    }
}

/// `GetHeightLevel`: `UMFloor(height / (step * 0.5f) + 0.00001f)`.
pub(crate) fn height_level(height: f32, step: f32) -> i32 {
    ee_base::math::um::floor(height / (step * 0.5f32) + 0.00001f32)
}

/// What the crowd cost and the step blockers read of a unit with a complex unit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Mover {
    pub handle: UnitHandle,
    pub collidable: bool,
    pub foundation: bool,
    pub active_group: Option<GroupId>,
    pub collision_radius: f32,
    pub command_type: EEUnitActionID,
    pub velocity: f32,
    pub domains: Domains,
    /// `None`: no class
    pub category: Option<EEUnitCategory>,
    pub air_traffic_type: i64,
}

/// One unit's part of `GetCrowdCost` for `walker` (its group and whether its class's inner sphere is small).
pub(crate) fn crowd_step(
    u: &Mover,
    walker: Option<UnitHandle>,
    walker_group: Option<GroupId>,
    walker_small: bool,
) -> i32 {
    if Some(u.handle) == walker || !u.collidable || u.foundation {
        return 0;
    }
    if u.active_group.is_some() && u.active_group == walker_group && u.collision_radius < FULL {
        return 0;
    }
    if u.command_type != EEUnitActionID::kActionIdle && u.command_type != EEUnitActionID::kActionAttackEnemyUnit {
        return 0;
    }
    if u.collision_radius >= FULL && walker_small {
        150
    } else {
        50
    }
}

fn submerged(category: Option<EEUnitCategory>) -> bool {
    matches!(category, Some(EEUnitCategory::kUnitCategorySubmergedNaval | EEUnitCategory::kUnitCategorySeaAnimal))
}

/// `EEAStarIsSeaBlocker` (the walker's handle, group and category).
pub(crate) fn sea_blocker(
    u: &Mover,
    walker: UnitHandle,
    walker_group: Option<GroupId>,
    walker_category: Option<EEUnitCategory>,
) -> bool {
    if u.velocity != 0.0 || u.handle == walker {
        return false;
    }
    if !u.domains.has(Domains::SEA) || !u.collidable {
        return false;
    }
    (u.active_group.is_none()
        || u.active_group != walker_group
        || (u.category == Some(EEUnitCategory::kUnitCategoryNavalBuilding) && u.air_traffic_type != 0))
        && submerged(u.category) == submerged(walker_category)
}

/// `EEAStarIsLandBlocker` (the space walkers' step blocker).
pub(crate) fn land_blocker(u: &Mover, walker: UnitHandle, walker_group: Option<GroupId>) -> bool {
    if u.velocity != 0.0 || u.handle == walker {
        return false;
    }
    u.domains.has(Domains::SPACE) && u.collidable && (u.active_group.is_none() || u.active_group != walker_group)
}

// ---- the reads

fn note(v: &mut EeAStarWorldView, question: Question, x: i32, y: i32, answer: i32, arg: i32, arg2: i32) -> i32 {
    if v.quiet {
        return answer;
    }
    v.notes.answer(NoteKind::View, [question as i32, x, y, arg, arg2], answer)
}

fn note_unit(
    view: &mut EeAStarWorldView,
    question: Question,
    tile: [i32; 2],
    unit: Option<SavedUnitId>,
    player: Option<PlayerId>,
) -> Option<SavedUnitId> {
    let [x, y] = tile;
    SavedUnitId::from_record(note(
        view,
        question,
        x,
        y,
        SavedUnitId::to_record(unit),
        player.map_or(0, |p| p.raw().into()),
        0,
    ))
}

fn note_bool(v: &mut EeAStarWorldView, question: Question, x: i32, y: i32, answer: bool, arg: i32, arg2: i32) -> bool {
    note(v, question, x, y, i32::from(answer), arg, arg2) != 0
}

/// A search sees the map currently published by the RTS world, even when
/// another map has been staged for loading. Validate it against the owner.
pub(crate) fn published_map(world: &crate::World) -> Option<&Map> {
    let handle = WorldView::from_world(world)?.map_handle()?;
    world.map_by_handle(handle)
}

/// An empty published slot must not expose a staged editor map.
pub(crate) fn storm_map(world: &crate::World) -> Option<&Map> {
    if world.standalone_match() {
        return Some(world.map().expect("standalone storm movement requires an installed map"));
    }
    published_map(world)
}

struct TileFacts {
    terrain: TerrainType,
    ai: i32,
    height: f32,
    step: f32,
    occupied: bool,
}

impl TileFacts {
    fn at(map: &Map, x: i32, y: i32) -> Option<Self> {
        let tile = map.tile(i64::from(x), i64::from(y))?;
        Some(Self {
            terrain: tile.terrain_type(),
            ai: i32::from(tile.ai_value()),
            height: tile.height(),
            step: map.rts.f1955f4,
            // A node counts even when the associated unit is null.
            occupied: !tile.units().is_empty(),
        })
    }
}

impl EeAStarWorldView {
    fn map_in<'w>(&self, world: &'w crate::World, standalone: bool) -> Option<&'w Map> {
        self.map?;
        if standalone && WorldView::from_world(world).is_none() {
            return world.map_by_handle(self.map);
        }
        published_map(world)
    }
}
/// The same borrowed world is used for the search and all its modifiers.
pub(super) struct SearchView<'a> {
    view: &'a mut EeAStarWorldView,
    pub(super) world: &'a crate::World,
    terrain: Option<&'a EeAStarCmRecord>,
    selected_map: Option<&'a Map>,
}

impl EeAStarWorldView {
    pub(super) fn bind<'a>(&'a mut self, world: &'a crate::World) -> SearchView<'a> {
        let standalone = world.path_manager.as_ref().is_some_and(|m| m.terrain.is_some());
        let selected_map = self.map_in(world, standalone);
        SearchView { view: self, world, terrain: search_terrain(world), selected_map }
    }

    /// During a region build the pass owns the evolving grid. Flood queries
    /// borrow it directly for just this run.
    pub(super) fn bind_grid<'a>(&'a mut self, world: &'a crate::World, grid: &'a EeAStarCmRecord) -> SearchView<'a> {
        // A standalone pass has temporarily removed its grid from the
        // installation. Select its map from the session, not the slot.
        let selected_map = self.map_in(world, crate::units::rec::standalone_orders(world));
        SearchView { view: self, world, terrain: Some(grid), selected_map }
    }
    #[cfg(test)]
    pub(super) fn grid(terrain_rows: Vec<Vec<u8>>) -> Self {
        assert!(terrain_rows.iter().all(|row| row.len() == terrain_rows.len()));
        Self { terrain_rows, ..Default::default() }
    }
}

impl std::ops::Deref for SearchView<'_> {
    type Target = EeAStarWorldView;
    fn deref(&self) -> &Self::Target {
        self.view
    }
}

impl std::ops::DerefMut for SearchView<'_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.view
    }
}

impl SearchView<'_> {
    fn tile_facts(&self, x: i32, y: i32) -> Option<TileFacts> {
        TileFacts::at(self.selected_map?, x, y)
    }
}

/// Adapter for legacy unit-test fixtures sharing this thread’s arena.
#[cfg(test)]
pub(crate) struct RegisteredWorld;

#[cfg(test)]
impl crate::world::game_hooks::GameWorld for RegisteredWorld {
    fn read(&self, _: &'static std::panic::Location<'static>, f: &mut dyn FnMut(&crate::World)) {
        read_world(f);
    }

    fn write(&self, _: &'static std::panic::Location<'static>, f: &mut dyn FnMut(&mut crate::World)) {
        write_world(f);
    }
}

/// Shared read access to the simulation [`crate::World`] at an `astar` boundary.
#[cfg(test)]
#[track_caller]
pub(crate) fn read_world<R>(f: impl FnOnce(&crate::World) -> R) -> R {
    crate::scenario::world_views::read_world(f)
}

/// Exclusive write access to the simulation [`crate::World`] at an `astar` boundary.
#[cfg(test)]
#[track_caller]
pub(crate) fn write_world<R>(f: impl FnOnce(&mut crate::World) -> R) -> R {
    crate::scenario::world_views::write_world(f)
}

impl<'a> SearchView<'a> {
    fn unit(&self, walker: Option<UnitId>) -> Option<&'a crate::world::Unit> {
        self.world.units().get(walker?)
    }

    fn walker(&self, walker: Option<UnitId>) -> Option<UnitView<'a>> {
        UnitView::from_world_id(self.world, walker?)
    }

    /// The walker as the movers and the units' passability test name it.
    fn walker_handle(&self, walker: Option<UnitId>) -> Option<UnitHandle> {
        self.world.units().key_of(walker?)
    }
}

/// `IsFoundation()` (the complex unit's member; a plain unit is none).
fn foundation(u: &UnitView<'_>) -> bool {
    u.is_complex() && u.complex_fields().is_foundation
}

/// The original view treats the map handle as an enabled flag and reads
/// the current map. Keep all tile and occupant lookups in that same World.
fn tile_in<'w>(world: &'w crate::World, v: &EeAStarWorldView, x: i32, y: i32) -> Option<TileView<'w>> {
    v.map?;
    world.map()?.tile(i64::from(x), i64::from(y)).map(TileView::from_tile)
}

fn tile_unit(world: &crate::World, u: &UnitView<'_>) -> TileUnit {
    let c = u.class_in(world);
    TileUnit {
        id: SavedUnitId::from_record(u.id() as i32),
        hit_points: u.hit_points(),
        category: c.map(|c| c.category()),
        unit_type: c.map(|c| c.unit_type()).unwrap_or_default(),
        blocks_tile: c.is_some_and(|c| c.blocks_tile()),
        is_wall: c.is_some_and(|c| c.wall()),
        foundation: foundation(u),
        player_id: u.player_in(world).map_or(PlayerId::GAIA, |p| p.player_id()),
    }
}

/// The tile's units' facts in the list's order (a node without a unit skipped).
fn tile_units(v: &SearchView<'_>, x: i32, y: i32) -> Vec<TileUnit> {
    let world = v.world;
    let Some(tile) = tile_in(world, v, x, y) else { return Vec::new() };
    tile.units_in(world).flatten().map(|u| tile_unit(world, &u)).collect()
}

fn mover(world: &crate::World, u: &UnitView<'_>) -> Mover {
    let c = u.class_in(world);
    let f = c.map(|c| &c.unit_class().fields);
    let complex = u.complex_fields();
    Mover {
        handle: u.key(),
        collidable: f.is_some_and(|f| f.is_collidable),
        foundation: foundation(u),
        active_group: complex.active_group,
        collision_radius: complex.collision_radius,
        command_type: u.command_type(),
        velocity: complex.velocity,
        domains: f.map_or(Domains::NONE, |f| f.domains),
        category: c.map(|c| c.category()),
        air_traffic_type: f.map_or(0, |f| f.air_traffic_type as i64),
    }
}

/// The complex units of the tile's units (`theNode->mUnit->mComplexUnit`, none skipped), in order.
fn tile_movers<'w>(world: &'w crate::World, v: &SearchView<'_>, x: i32, y: i32) -> impl Iterator<Item = Mover> + 'w {
    tile_in(world, v, x, y)
        .into_iter()
        .flat_map(move |tl| tl.units_in(world))
        .flatten()
        .filter_map(move |u| u.complex_unit_in(world))
        .map(move |u| mover(world, &u))
}

fn walker_sphere(world: &crate::World, w: &UnitView<'_>) -> f32 {
    w.class_in(world).map_or(0.0, |c| c.unit_class().fields.inner_collision_sphere)
}

fn can_move_on_terrain(world: &crate::World, w: &UnitView<'_>, terrain: TerrainType) -> bool {
    let Some(c) = w.class_in(world) else { return false };
    let stats = w.stats();
    crate::units::cls_answers::can_move_on_terrain(
        &c.unit_class().fields,
        stats.as_ref().map(|s| &s.upgrade().fields),
        terrain,
    )
}

/// The first tree on this tile, skipping units that have no live class.
pub(crate) fn tile_resource_kind_in(world: &crate::World, tl: Option<TileView<'_>>) -> Option<ForestKind> {
    let tile = tl?;
    if tile.terrain_type() == TerrainType::DEEP_WATER {
        return None;
    }
    for u in tile.units_in(world).flatten() {
        let Some(c) = u.class_in(world) else { continue };
        if c.unit_class().fields.resource_type == ResourceType::WOOD {
            return Some(resource_kind(c.unit_type()));
        }
    }
    None
}

/// The manager's inline `GetContinentID(x, y)`.
fn continent_id(v: &SearchView<'_>, x: i32, y: i32) -> u16 {
    let world = v.world;
    v.terrain.map_or(0, |r| r.continent_id_at_in(world, crate::astar::continent_grid::TilePoint { x, y }))
}

/// The continent manager's tile flag is independent of the search's map flag.
pub fn astar_tile_flag(world: &crate::World, x: i32, y: i32) -> i32 {
    crate::units::rec::MapSource::Order.select(world).and_then(|map| TileFacts::at(map, x, y)).map_or(0, |tile| tile.ai)
}

/// A tile kind as the captures hold it.
fn kind_number(kind: Option<crate::astar::kinds::TileKind>) -> i32 {
    kind.map_or(0, |kind| kind as i32)
}

fn path_area_info_in(world: &crate::World, h: Option<AreaHandle>) -> EeAStarPathAreaInfo {
    world
        .areas()
        .path_area(h)
        .map(|o| {
            let p = &o.rec;
            EeAStarPathAreaInfo { found: true, id: p.id, continent_id: p.continent_id, kind: p.kind }
        })
        .unwrap_or_default()
}

fn terrain_mask_bit14(w: &UnitView<'_>) -> bool {
    w.stats().is_some_and(|s| (s.upgrade().fields.terrain_mask >> 14) & 1 != 0)
}

impl View for SearchView<'_> {
    fn has_tile(&mut self, x: i32, y: i32) -> bool {
        #[cfg(test)]
        if !self.terrain_rows.is_empty() {
            return (x as usize) < self.terrain_rows.len() && (y as usize) < self.terrain_rows.len();
        }
        let answer = self.tile_facts(x, y).is_some();
        note_bool(self, Question::HasTile, x, y, answer, 0, 0)
    }

    fn terrain(&mut self, x: i32, y: i32) -> TerrainType {
        #[cfg(test)]
        if !self.terrain_rows.is_empty() {
            return TerrainType::new(i32::from(self.terrain_rows[y as usize][x as usize]));
        }
        let a = self.tile_facts(x, y).map_or_else(TerrainType::default, |tile| tile.terrain);
        TerrainType::new(note(self, Question::Terrain, x, y, a.raw(), 0, 0))
    }

    fn is_edge(&mut self, x: i32, y: i32) -> bool {
        #[cfg(test)]
        if !self.terrain_rows.is_empty() {
            return false;
        }
        let a = self.selected_map.is_some_and(|m| {
            let r = &m.rts;
            let (a, b, c): (i32, i32, i32) = (r.l195608, r.l19560c, r.l195610);
            x.wrapping_add(y) == a || y.wrapping_sub(x) == c || x.wrapping_add(y) == b || x.wrapping_sub(y) == c
        });
        note_bool(self, Question::Edge, x, y, a, 0, 0)
    }

    fn height_level(&mut self, x: i32, y: i32) -> i32 {
        let a = self.tile_facts(x, y).map_or(0, |tile| height_level(tile.height, tile.step));
        note(self, Question::HeightLevel, x, y, a, 0, 0)
    }

    fn continent_id(&mut self, x: i32, y: i32) -> u16 {
        let answer = i32::from(continent_id(self, x, y));
        note(self, Question::ContinentId, x, y, answer, 0, 0) as u16
    }

    fn choke_tile(&mut self, index: i32) -> Option<u32> {
        let s = self.choke.as_ref().and_then(|grids| grids.choke_tile(index));
        match s {
            Some(s) => note_bool(self, Question::ChokeTile, index, 0, true, s as i32, 0).then_some(s),
            None => {
                note_bool(self, Question::ChokeTile, index, 0, false, 0, 0);
                None
            }
        }
    }
}

impl ModView for SearchView<'_> {
    fn ai_value(&mut self, x: i32, y: i32) -> i32 {
        let a = self.tile_facts(x, y).map_or(0, |tile| tile.ai);
        note(self, Question::AiValue, x, y, a, 0, 0)
    }

    fn tile_flag(&mut self, x: i32, y: i32) -> i32 {
        let answer = astar_tile_flag(self.world, x, y);
        note(self, Question::TileFlag, x, y, answer, 0, 0)
    }

    fn can_move_on(&mut self, walker: Option<UnitId>, terrain: TerrainType) -> bool {
        #[cfg(test)]
        if !self.terrain_rows.is_empty() {
            return terrain == TerrainType::LAND;
        }
        let world = self.world;
        let (a, id) =
            self.walker(walker).map_or((false, 0), |w| (can_move_on_terrain(world, &w, terrain), w.id() as i32));
        note_bool(self, Question::CanMoveOn, terrain.raw(), 0, a, id, 0)
    }

    fn are_passable(&mut self, walker: Option<UnitId>, x: i32, y: i32, skip: Skip) -> bool {
        #[cfg(test)]
        if !self.terrain_rows.is_empty() {
            return true;
        }
        let world = self.world;
        let other = self.walker_handle(walker);
        let a = self.selected_map.and_then(|m| m.tile(i64::from(x), i64::from(y))).is_none_or(|tile| {
            let tile = TileView::from_tile(tile);
            let mut occupants = tile.units_in(world).flatten().filter_map(|u| {
                let skipped = match skip {
                    Skip::None => false,
                    Skip::Walls => u.class_in(world).is_some_and(|c| c.wall()),
                    Skip::Trees => u.class_in(world).is_some_and(|c| c.tree()),
                };
                (!skipped).then(|| u.key())
            });
            occupants.all(|unit| passable_by(world, unit, other))
        });
        if skip != Skip::None {
            // `ArePassableExcept` is a modifier's read: not noted
            return a;
        }
        let id = self.unit(walker).map_or(0, |u| u.rts.unit_id as i32);
        note_bool(self, Question::ArePassable, x, y, a, id, 0)
    }

    fn formation_rank(&mut self, walker: Option<UnitId>) -> i32 {
        let (rank, id) =
            self.unit(walker).map(|u| (u.complex.formation_rank, u.rts.unit_id as i32)).unwrap_or_default();
        note(self, Question::FormationRank, 0, 0, rank, id, 0)
    }

    fn step_blocker(&mut self, walker: Option<UnitId>, sea: bool, x: i32, y: i32) -> bool {
        let world = self.world;
        let Some(w) = self.walker(walker) else { return false };
        let (handle, group) = (w.key(), w.complex_fields().active_group);
        let category = w.class_in(world).map(|c| c.category());
        tile_movers(world, self, x, y).any(|m| {
            if sea {
                sea_blocker(&m, handle, group, category)
            } else {
                land_blocker(&m, handle, group)
            }
        })
    }

    fn unit_region_state(&mut self, x: i32, y: i32) -> i32 {
        let Some(m) = self.selected_map else { return -1 };
        let Some(regions) = m.unit_regions_ref() else { return -1 };
        let size = regions.size();
        let n = regions.region((x / size) as u32, (y / size) as u32).map_or(-1, |r| r.len() as i32);
        if n < 0 {
            -1
        } else if n == 0 {
            0
        } else {
            1
        }
    }

    fn era(&mut self, walker: Option<UnitId>) -> Option<ee_data::era::Era> {
        let world = self.world;
        let Some(tech) = self
            .unit(walker)
            .and_then(|u| u.rts.player)
            .and_then(|id| world.player(id))
            .and_then(|p| p.objects.technologies)
        else {
            return world.tech().era(0);
        };
        world.tech().era(world.tech().tree_fields(tech).current_epoch)
    }

    fn is_alone(&mut self, walker: Option<UnitId>) -> bool {
        let world = self.world;
        let Some(w) = self.walker(walker) else { return true };
        let group = w.complex_fields().active_group.and_then(|id| world.groups().get(id));
        group.is_none_or(|g| g.units.len() <= 1)
    }

    fn water_state(&mut self, walker: Option<UnitId>) -> i32 {
        self.unit(walker).map_or(0, |u| u.complex.water_state)
    }

    fn is_sea_going(&mut self, walker: Option<UnitId>) -> bool {
        let world = self.world;
        self.walker(walker)
            .and_then(|w| w.class_in(world))
            .is_some_and(|c| c.unit_class().fields.domains.has(Domains::SEA))
    }

    fn has_hill(&mut self, x: i32, y: i32) -> bool {
        view_area_at(self.world, self.terrain, crate::astar::cm_queries::CmArea::Hill, x, y).is_some()
    }

    fn random_at_most(&mut self, chance: f32) -> bool {
        self.view.draws.draw() <= chance
    }
}

impl PathView for SearchView<'_> {
    fn crowd_cost(&mut self, walker: Option<UnitId>, x: i32, y: i32) -> i32 {
        #[cfg(test)]
        if !self.terrain_rows.is_empty() {
            return 0;
        }
        let world = self.world;
        let (group, small, id) = self.walker(walker).map_or((None, false, 0), |w| {
            (w.complex_fields().active_group, walker_sphere(world, &w) < FULL, w.id() as i32)
        });
        let handle = self.walker_handle(walker);
        let cost = tile_movers(world, self, x, y)
            .fold(0i32, |total, m| total.wrapping_add(crowd_step(&m, handle, group, small)));
        note(self, Question::CrowdCost, x, y, cost, id, 0)
    }

    fn is_wide(&mut self, walker: Option<UnitId>) -> bool {
        #[cfg(test)]
        if !self.terrain_rows.is_empty() {
            return false;
        }
        let world = self.world;
        let (wide, id) = self.walker(walker).map_or((false, 0), |w| (walker_sphere(world, &w) >= FULL, w.id() as i32));
        note_bool(self, Question::IsWide, 0, 0, wide, id, 0)
    }

    fn ignores_formation(&mut self, walker: Option<UnitId>) -> bool {
        let (a, id) = self.walker(walker).map_or((false, 0), |w| (terrain_mask_bit14(&w), w.id() as i32));
        note_bool(self, Question::IgnoresFormation, 0, 0, a, id, 0)
    }

    fn rank_probe_blocked(&mut self, walker: Option<UnitId>, continent: u16, x: i32, y: i32) -> bool {
        let world = self.world;
        let unit = self.walker(walker);
        let blocked = world.map().and_then(|m| m.tile(i64::from(x), i64::from(y))).is_some_and(|tile| {
            tile.ai_value() != 0
                || !unit.as_ref().is_some_and(|w| can_move_on_terrain(world, w, tile.terrain_type()))
                || continent != continent_id(self, x, y)
        });
        let id = unit.map_or(0, |w| w.id() as i32);
        note_bool(self, Question::RankProbe, x, y, blocked, id, i32::from(continent))
    }

    fn can_enter(&mut self, modifier: modifier_obj::TileModifier, x: i32, y: i32, at_goal: bool) -> bool {
        let a = modifier.query(self.world).can_enter(x, y, &mut self.view.draws);
        note_bool(self, Question::CanEnter, x, y, a, i32::from(at_goal), 0)
    }

    fn modifier_cost(&mut self, modifier: modifier_obj::TileModifier, step: TileStep) -> i32 {
        let cost = modifier.query(self.world).cost(step);
        let parent = step.modifier_parent();
        note(self, Question::ModifierCost, step.to.x, step.to.y, cost, step.from.x, step.from.y);
        note(self, Question::ModifierCost, step.to.x, step.to.y, cost, parent.x, parent.y)
    }
}

impl AreaView for SearchView<'_> {
    fn has_units(&mut self, x: i32, y: i32) -> bool {
        let a = self.tile_facts(x, y).is_some_and(|tile| tile.occupied);
        note_bool(self, Question::HasUnits, x, y, a, 0, 0)
    }

    fn continent_at(&mut self, x: i32, y: i32) -> EeAStarContinentInfo {
        let world = self.world;
        let info = self
            .terrain
            .and_then(|r| {
                let c = r.continent_at_in(world, crate::astar::continent_grid::TilePoint { x, y });
                world.areas().continent(c).map(|o| EeAStarContinentInfo { id: o.rec.id, category: o.rec.category })
            })
            .unwrap_or_default();
        note(self, Question::ContinentAt, x, y, i32::from(info.id), info.category.map_or(0, |c| c as i32), 0);
        info
    }

    fn tile_value(&mut self, x: i32, y: i32) -> i32 {
        let w = self.world;
        let a = match self.terrain {
            Some(r) if r.tile_values.is_some() => {
                let at = (r.width as i32).wrapping_mul(x).wrapping_add(y);
                // the manager's value grid, as the C++ indexed it
                r.tile_values.as_ref().and_then(|g| g.get(at as usize)).map_or(0, |&value| value)
            }
            _ => astar_tile_flag(w, x, y),
        };
        note(self, Question::TileValue, x, y, a, 0, 0)
    }

    fn path_area_at(&mut self, x: i32, y: i32) -> EeAStarPathAreaInfo {
        let world = self.world;
        let h = view_area_at(world, self.terrain, crate::astar::cm_queries::CmArea::PathArea, x, y);
        let info = path_area_info_in(world, h);
        note(self, Question::PathAreaAt, x, y, i32::from(info.found), i32::from(info.id), i32::from(info.continent_id));
        note(self, Question::PathAreaAt, x, y, kind_number(info.kind), 0, 0);
        info
    }

    fn path_area(&mut self, id: u16) -> EeAStarPathAreaInfo {
        let world = self.world;
        let info = {
            let h = self
                .terrain
                .and_then(|r| {
                    r.tables().tables[crate::astar::cm::EeAStarCmTable::PathAreas as usize]
                        .get(usize::from(id))
                        .copied()
                })
                .flatten();
            path_area_info_in(world, h)
        };
        note(
            self,
            Question::PathArea,
            i32::from(id),
            0,
            i32::from(info.id),
            i32::from(info.continent_id),
            kind_number(info.kind),
        );
        EeAStarPathAreaInfo { found: true, ..info }
    }

    fn stored_path_area_id(&mut self, storage: Option<&crate::astar::flood::EeAStarFlood>, x: i32, y: i32) -> u16 {
        let a = storage.map_or(0, |s| s.id_at(x, y));
        note(self, Question::StoredPathAreaId, x, y, a as i32, 0, 0) as u16
    }

    fn resource_kind(&mut self, x: i32, y: i32) -> Option<ForestKind> {
        let answer = tile_resource_kind_in(self.world, tile_in(self.world, self, x, y));
        note(self, Question::ResourceKind, x, y, answer.map_or(0, |kind| kind as i32), 0, 0);
        answer
    }

    fn has_blocker(&mut self, x: i32, y: i32) -> bool {
        let a = tile_units(self, x, y).iter().any(TileUnit::blocks_area);
        note_bool(self, Question::HasBlocker, x, y, a, 0, 0)
    }

    fn first_blocker_id(&mut self, x: i32, y: i32) -> Option<SavedUnitId> {
        let a = tile_units(self, x, y).iter().find(|u| u.blocks_area()).and_then(|u| u.id);
        note_unit(self, Question::FirstBlockerId, [x, y], a, None)
    }

    fn first_blocker(&mut self, x: i32, y: i32) -> Option<EeAStarBlocker> {
        let blocker = tile_units(self, x, y).iter().find(|u| u.blocks_area()).map(TileUnit::blocker);
        let (unit, player, gate, wall) = match blocker {
            Some(b) => (b.unit_id, b.player_id, b.is_gate, b.is_wall),
            None => (None, PlayerId::GAIA, false, false),
        };
        note(
            self,
            Question::FirstBlocker,
            x,
            y,
            i32::from(blocker.is_some()),
            SavedUnitId::to_record(unit),
            player.raw().into(),
        );
        note(self, Question::FirstBlocker, x, y, i32::from(gate), i32::from(wall), 0);
        blocker
    }

    fn first_obstacle_id(&mut self, x: i32, y: i32) -> Option<SavedUnitId> {
        let a = tile_units(self, x, y).iter().find(|u| u.is_obstacle()).and_then(|u| u.id);
        note_unit(self, Question::FirstObstacleId, [x, y], a, None)
    }

    fn own_wall_first(&mut self, x: i32, y: i32, player_id: PlayerId) -> bool {
        for u in tile_units(self, x, y) {
            if u.is_wall
                && u.hit_points > 0
                && u.category != Some(EEUnitCategory::kUnitCategoryGate)
                && u.player_id == player_id
                && !u.foundation
            {
                return note_bool(self, Question::OwnWallFirst, x, y, true, player_id.raw().into(), 0);
            }
            if u.blocks_area() {
                return note_bool(self, Question::OwnWallFirst, x, y, false, player_id.raw().into(), 0);
            }
        }
        note_bool(self, Question::OwnWallFirst, x, y, false, player_id.raw().into(), 0)
    }

    fn area_gate_owner(&mut self, x: i32, y: i32, player_id: PlayerId) -> Option<SavedUnitId> {
        for u in tile_units(self, x, y) {
            if !(u.hit_points > 0) && u.category != Some(EEUnitCategory::kUnitCategoryResource) {
                continue;
            }
            if u.category == Some(EEUnitCategory::kUnitCategoryGate) && u.player_id == player_id {
                return note_unit(self, Question::AreaGateOwner, [x, y], u.id, Some(player_id));
            }
            if (u.blocks_tile || u.category == Some(EEUnitCategory::kUnitCategoryGate)) && !u.foundation {
                return note_unit(self, Question::AreaGateOwner, [x, y], u.id, Some(player_id));
            }
        }
        note_unit(self, Question::AreaGateOwner, [x, y], None, Some(player_id))
    }

    fn sector_gate_owner(&mut self, x: i32, y: i32, player_id: PlayerId) -> Option<SavedUnitId> {
        for u in tile_units(self, x, y) {
            if (u.category == Some(EEUnitCategory::kUnitCategoryGate) && u.hit_points > 0 && u.player_id == player_id)
                || u.blocks_area()
            {
                return note_unit(self, Question::SectorGateOwner, [x, y], u.id, Some(player_id));
            }
        }
        note_unit(self, Question::SectorGateOwner, [x, y], None, Some(player_id))
    }

    fn live_dock(&mut self, x: i32, y: i32) -> bool {
        let a = tile_units(self, x, y).iter().any(|u| {
            (u.unit_type == known::unit::B_DOCK || u.unit_type == known::unit::B_NAVY_YARD)
                && u.hit_points > 0
                && !u.foundation
        });
        note_bool(self, Question::LiveDock, x, y, a, 0, 0)
    }

    fn live_space_dock(&mut self, x: i32, y: i32) -> bool {
        let a = tile_units(self, x, y).iter().any(|u| {
            (u.unit_type == known::unit::B_SPACE_DOCK
                || u.unit_type == known::unit::B_SPACE_TURRET
                || u.unit_type == known::unit::W_ORBITAL_SPACE_STATION)
                && u.hit_points > 0
                && !u.foundation
        });
        note_bool(self, Question::LiveSpaceDock, x, y, a, 0, 0)
    }
}

#[cfg(test)]
#[path = "world_view_tests.rs"]
mod tests;

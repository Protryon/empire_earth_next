//! The unit utilities' host in the game: every [`UuHost`] call one C++ function (User Interface
//! Thread/EEFOFindNewTargetNearOldTarget.cpp, `ee_units_uu_host_*`), and the C++ vectors the entry points read and
//! fill. Absent from a test binary.

#![cfg(not(test))]

use crate::astar::world_view::RegisteredManager;
use crate::units::uu_world_ops;

use ee_base::math::types::GeTransformation;

use crate::units::rec::{self, unit_view};
use crate::units::uu::{class_record, EeUnitsUuClass, PlacementReader, PublishedMap, UuHost};
use crate::units::uu_tiles::Tile;
use crate::units::uu_world::{SearchWindow, UuWorld};
use crate::world::{ClassView, GroupView, PlayerView, RecordRead, TileView};

/// The player's active group (`mActiveGroup`: an `EESelectedGroup` is its group's record).
fn active_group(player: u64) -> *mut crate::units::group_obj::EeUnitsGroup {
    player_read(player, |p| p.player().objects.mActiveGroup.cast())
}

/// `map->mTerrainMesh->GetZ(x, y)` (the map's mesh point's height; was EEFOFindNewTargetNearOldTarget.cpp's)
pub(crate) fn ee_units_uu_host_mesh_z(
    owner: &dyn crate::world::game_hooks::GameWorld,
    map: u64,
    x: i32,
    y: i32,
) -> f32 {
    crate::units::rec::MapSource::terrain(map).read(owner, |_, m| m.terrain.z(x as u32, y as u32)).expect("terrain map")
}

/// `f` on a live `PlayerView` (default when 0).
pub(crate) fn player_read<R: Default>(player: u64, f: impl FnOnce(PlayerView<'_>) -> R) -> R {
    crate::units::rec::with_player(player, f).unwrap_or_default()
}

/// `f` on a live `ClassView` (default when 0).
pub(crate) fn class_read<R: Default>(class_obj: u64, f: impl FnOnce(ClassView<'_>) -> R) -> R {
    crate::units::rec::with_class(class_obj, f).unwrap_or_default()
}

/// `f` on a live `GroupView` (default when 0).
fn group_read<R: Default>(group: u64, f: impl FnOnce(GroupView<'_>) -> R) -> R {
    crate::units::rec::with_group(group, f).unwrap_or_default()
}

/// Legacy utility calls that do not yet have a session.
pub struct Game;

/// Searches and world updates borrow the caller's game session. In particular,
/// utility callbacks must finish one arena visit before beginning the next.
pub struct Session<'a>(pub &'a dyn crate::world::game_hooks::GameWorld);

impl super::uu::SearchHost for Session<'_> {
    fn surrounding_tiles(&mut self, target: u64, virtual_call: bool) -> Vec<Tile> {
        // `target->mUnitClass->GetSurroundingTiles(target, tiles, 1, false)` (ucn_noted.rs) or its
        // `BaseGetSurroundingTiles` (uc_rest.rs), into a fresh C++ list as the original's local
        let class = self.0.inspect(|w| rec::unit_class_handle_in(w, target));
        if virtual_call {
            return surrounding_tiles_of(self.0, class, target, 1);
        }
        let mut tiles = Vec::new();
        crate::units::uc_rest::game::collect_surrounding(self.0, (class, target), 1, false, &mut tiles);
        tiles
    }

    fn position(&mut self, obj: u64) -> [f32; 3] {
        crate::units::unit_geom::position_of_for(self.0, obj)
    }
    fn line_blocked(&mut self, x1: i32, y1: i32, x2: i32, y2: i32) -> bool {
        crate::units::uu_world::line_blocked(self, x1, y1, x2, y2).0
    }
    fn container_continent(&mut self, container: u64, unit: u64) -> u64 {
        let Some((cls, cx)) = self.0.inspect(|w| {
            let (u, class) = rec::unit_and_class_in(w, container)?;
            Some((class.map_or(0, |c| c.as_handle()), w.units().handle_of_opt(u.unit.mComplexUnit)))
        }) else {
            return 0;
        };
        crate::units::uc_rest::container_continent(
            &mut crate::units::uc_body::game::Game::for_owner(self.0),
            cls,
            cx,
            unit,
        )
    }
    fn continent_number(&mut self, continent: u64) -> u16 {
        self.0.inspect(|w| crate::astar::objects::inspect_continent_in(w, continent, |c| c.id)).unwrap_or(0)
    }
    fn farm_candidate(&mut self, unit: u64, player: u64, free_only: bool) -> Option<u64> {
        super::step::UnitStep::for_owner(self.0, unit, |step| step.farm_candidate(player, free_only))
    }
}

trait PlacementSource {
    fn read_map<R>(
        &self,
        source: super::rec::MapSource,
        read: impl FnOnce(&crate::World, &crate::world::Map) -> R,
    ) -> Option<R> {
        self.manager(|w, _| source.select(w).map(|map| read(w, map)))
    }
    fn placement_owner(&self) -> Option<&dyn crate::world::game_hooks::GameWorld>;
    fn manager<R>(&self, read: impl FnOnce(&crate::World, RegisteredManager) -> R) -> R;
    fn visit(&self, read: &mut dyn FnMut(&mut dyn PlacementReader));
}

impl PlacementSource for Session<'_> {
    fn placement_owner(&self) -> Option<&dyn crate::world::game_hooks::GameWorld> {
        Some(self.0)
    }
    fn manager<R>(&self, read: impl FnOnce(&crate::World, RegisteredManager) -> R) -> R {
        self.0.inspect(|world| read(world, RegisteredManager::in_world(world)))
    }
    fn visit(&self, read: &mut dyn FnMut(&mut dyn PlacementReader)) {
        super::uu_cases::read_records_in(self.0, |view| read(view))
    }
}

impl PlacementSource for Game {
    fn placement_owner(&self) -> Option<&dyn crate::world::game_hooks::GameWorld> {
        None
    }
    fn manager<R>(&self, read: impl FnOnce(&crate::World, RegisteredManager) -> R) -> R {
        // Legacy ring and map callers still use the placement records' registered read.
        super::uu_cases::read_records(|view| read(view.0, RegisteredManager::in_world(view.0)))
    }
    fn visit(&self, read: &mut dyn FnMut(&mut dyn PlacementReader)) {
        super::uu_cases::read_records(|view| read(view))
    }
}

impl<T: PlacementSource> UuHost for T {
    fn visit_placement(&mut self, read: &mut dyn FnMut(&mut dyn PlacementReader)) {
        self.visit(read)
    }
    fn published_map(&mut self) -> PublishedMap {
        // Random map generation installs terrain before publishing it to RTS.
        // LevelGround must see no world map until start_game attaches it.
        self.read_map(super::rec::MapSource::Published, |_, m| PublishedMap {
            handle: m.as_handle(),
            size: m.size() as i32,
        })
        .unwrap_or_default()
    }
    fn map_tile(&mut self, map: u64, x: i32, y: i32) -> u64 {
        self.read_map(super::rec::MapSource::Active(map), |_, m| {
            m.tile(x.into(), y.into()).map_or(0, |t| t.as_handle())
        })
        .unwrap_or(0)
    }
    fn tile_terrain(&mut self, tile: u64) -> i32 {
        self.manager(|w, _| {
            rec::TileSource::Handle(tile).in_world(w).map_or(0, |t| TileView::from_tile(t).terrain_type() as i32)
        })
    }
    fn tile_height(&mut self, tile: u64) -> f32 {
        self.manager(|w, _| rec::TileSource::Handle(tile).in_world(w).map_or(0., |t| TileView::from_tile(t).height()))
    }
    fn tile_units(&mut self, tile: u64, out: &mut Vec<u64>) {
        *out = self.manager(|w, _| rec::TileSource::Handle(tile).unit_handles_in(w)).unwrap_or_default();
    }
    fn is_edge_tile(&mut self, x: i32, y: i32) -> bool {
        self.read_map(rec::MapSource::Active(0), |_, m| crate::terrain::ground::is_edge_tile(&m.rts, x, y))
            .unwrap_or(false)
    }
    #[allow(clippy::unnecessary_cast)]
    fn raised_corners(&mut self, map: u64, x: i32, y: i32) -> i32 {
        self.read_map(super::rec::MapSource::Installed(map), |_, m| m.raised_corners(x as u32, y as u32)).unwrap_or(0)
    }
    fn mesh_z(&mut self, map: u64, x: i32, y: i32) -> f32 {
        self.read_map(rec::MapSource::terrain(map), |_, m| m.terrain.z(x as u32, y as u32)).expect("terrain map")
    }
    fn mesh_ground(&mut self, x: f32, y: f32) -> f32 {
        self.read_map(rec::MapSource::terrain(0), |_, m| m.terrain.mesh_z(x, y)).expect("terrain map")
    }

    fn class(&mut self, class_obj: u64) -> EeUnitsUuClass {
        class_read(class_obj, |c| class_record(&c))
    }
    fn passable_by(&mut self, obj: u64, by: u64) -> bool {
        use super::uu::PlacementRead;
        self.read_placement(|view| view.passable(obj, by))
    }
    fn can_move_on_terrain(&mut self, class_obj: u64, unit: u64, terrain: i32) -> bool {
        class_read(class_obj, |c| {
            RecordRead::scope(|t| {
                let stats = unit_view(t, unit).and_then(|u| u.stats());
                crate::units::cls_answers::can_move_on_terrain(
                    &c.unit_class().fields,
                    stats.as_ref().map(|s| &s.upgrade().fields),
                    terrain,
                )
            })
        })
    }
    fn passable_flags(&mut self, class_obj: u64, unit: u64) -> i32 {
        class_read(class_obj, |c| {
            RecordRead::scope(|t| {
                let stats = unit_view(t, unit).and_then(|u| u.stats());
                crate::units::cls_answers::passable_flags(
                    &c.unit_class().fields,
                    stats.as_ref().map(|s| &s.upgrade().fields),
                )
            })
        })
    }
    // the continent manager's lookups: its Rust record (ee_sim::astar), its entry points where the C++ called them
    fn continent_id(&mut self, x: i32, y: i32) -> u16 {
        self.manager(|w, m| {
            m.record().map_or(0, |r| r.continent_id_at_in(w, crate::astar::continent_grid::EePoint { x, y }))
        })
    }
    fn continent_by_id(&mut self, id: u16) -> u64 {
        self.manager(|_, m| continent_by_id(m.record(), id))
    }
    fn continent_at(&mut self, x: i32, y: i32) -> u64 {
        self.manager(|w, m| {
            let Some(r) = m.record() else { return 0 };
            let id = r.continent_id_at_in(w, crate::astar::continent_grid::EePoint { x, y });
            r.continent_of_id(id)
        })
    }
    fn are_connected(&mut self, a: u64, b: u64, flags: i32) -> bool {
        self.manager(|w, _| crate::astar::cm_queries::are_connected(w, a, b, flags))
    }
    fn are_connected_for_unit(&mut self, unit: u64, a: u64, b: u64) -> bool {
        // SAFETY: as are_connected; a live unit
        crate::astar::cm_unit::connected_for_unit(unit, a, b)
    }
    fn continent_tile_flag(&mut self, x: i32, y: i32) -> i32 {
        self.manager(|w, _| crate::astar::world_view::ee_astar_tile_flag(w, x, y))
    }
    fn continent_link(&mut self, row: u16, column: u16) -> bool {
        self.manager(|_, m| m.record().is_some_and(|r| r.adjacent(row as usize, column as usize)))
    }
    fn tile_line(
        &mut self,
        capture: &crate::units::uu_line::CombatCapture,
        from: Tile,
        to: Tile,
        ends: bool,
        thin: bool,
    ) -> Vec<Tile> {
        let tiles = crate::units::uu_line::tile_line_recorded(
            &mut crate::units::uu_line::game_host(),
            capture,
            from,
            to,
            ends,
            thin,
        );
        tiles.iter().map(|&(x, y)| [x, y]).collect()
    }

    fn ground_point(&mut self, point: [f32; 3]) -> [f32; 3] {
        let at = ee_base::math::types::Ge3DPoint::new(point[0], point[1], point[2]);
        let p = self
            .read_map(rec::MapSource::terrain(0), |_, m| crate::terrain::ground::ground_point(&m.terrain, &at))
            .expect("terrain map");
        [p.x, p.y, p.z]
    }
    fn terrain_tilt(&mut self, m: &GeTransformation, roll: bool) -> f32 {
        use crate::terrain::ground::{record_tilt, sample_tilt, SlopeAxis};
        let axis = if roll { SlopeAxis::Roll } else { SlopeAxis::Pitch };
        let (result, recording) = self.manager(|world, _| sample_tilt(world, rec::MapSource::Active(0), m, axis));
        record_tilt(recording, result, m, axis)
    }
    fn enemy(&mut self, player: u64, other_id: i32) -> bool {
        player_read(player, |p| p.enemy(other_id as usize) != 0)
    }
    fn is_human(&mut self, player: u64) -> bool {
        crate::units::player_kind::kind_of(player) == crate::units::player_kind::EeUnitsPlayerKindTag::Human
    }
    fn player_units(&mut self, index: i32) -> Vec<u64> {
        crate::units::player_units::Roster::Slot(index as usize).handles(false)
    }
    fn part(&mut self, complex: u64, next: bool) -> u64 {
        RecordRead::scope(|t| {
            unit_view(t, complex).map_or(0, |u| if next { u.next_part_handle() } else { u.previous_part_handle() })
        })
    }
    fn facing_quarter(&mut self, x: i32, y: i32) -> i32 {
        crate::units::ucn_noted::facing_quarter(self.placement_owner(), x, y)
    }
    fn location(&mut self, complex: u64) -> GeTransformation {
        GeTransformation { m: RecordRead::scope(|t| unit_view(t, complex).map(|u| u.transform())).unwrap_or_default() }
    }
    fn set_animation(&mut self, complex: u64, animation: i32) {
        crate::units::cu_body::set_animation(
            &mut crate::units::cu_body::game::Game::default(),
            complex,
            animation as i64,
            -1,
            false,
        );
    }
    fn set_transformation(&mut self, complex: u64, m: &GeTransformation) {
        crate::units::u12a_small::game::set_transformation_of(complex, &m.m, true);
    }
    fn is_tile_flat(&mut self, x: i32, y: i32) -> bool {
        self.read_map(super::rec::MapSource::Active(0), |_, m| m.tile_flat(x as u32, y as u32)).unwrap_or(false)
    }
    fn tile_visible_to(&mut self, tile: u64, player: u64) -> bool {
        use crate::units::player::PlayerQuery;
        self.manager(|w, _| crate::units::tile_sight::VisibleTile(tile).query_in(w, player))
    }
    fn group_units(&mut self, player: u64) -> i32 {
        let g = player_read(player, |p| p.active_group_handle());
        group_read(g, |g| g.len() as i32)
    }
    fn group_continent(&mut self, player: u64) -> u16 {
        // SAFETY: a live player
        crate::units::group_obj::continent(&mut crate::units::group_host::GameGroups, active_group(player))
    }
    fn citizen_passability(&mut self, player: u64) -> i32 {
        crate::units::player_body::citizen_passability(&mut crate::units::group_host::GameGroups, player)
    }
    fn saves_visibility(&mut self, player: u64) -> bool {
        player_read(player, |p| p.save_vis_map())
    }
    fn continent_category_by_id(&mut self, id: u16) -> Option<u8> {
        self.manager(|w, m| {
            let continent = continent_by_id(m.record(), id);
            (continent != 0)
                .then(|| crate::astar::objects::inspect_continent_in(w, continent, |c| c.category).unwrap_or(0))
        })
    }
    fn are_connected_by_id(&mut self, a: u16, b: u16, flags: i32) -> bool {
        self.manager(|w, m| {
            let record = m.record();
            crate::astar::cm_queries::are_connected(w, continent_by_id(record, a), continent_by_id(record, b), flags)
        })
    }
    fn naval_occupied(&mut self, x: i32, y: i32) -> (bool, crate::units::uu_line::CombatCapture) {
        self.read_map(super::rec::MapSource::Published, |w, map| {
            let regions = map.unit_regions_ref().expect("published unit regions");
            let occupied = super::uu_place::naval_occupied([x, y], regions.size(), |rx, ry| {
                regions.region(rx as u32, ry as u32).map_or(-1, |v| v.len() as i32)
            });
            (occupied, crate::units::uu_line::CombatCapture::new(&w.shared.recording))
        })
        .expect("naval path requires a published region table")
    }
    fn goal_kind(&mut self, unit: u64) -> i32 {
        RecordRead::scope(|t| unit_view(t, unit).and_then(|u| u.goal()).map_or(-1, |g| i32::from(g.0)))
    }
    fn stats_range(&mut self, unit: u64) -> f32 {
        RecordRead::scope(|t| unit_view(t, unit).and_then(|u| u.stats()).map_or(0.0, |s| s.range()))
    }
    fn center_offset(&mut self, complex: u64, x: f32, y: f32) -> (f32, f32) {
        crate::units::cu_more::game::center_offset(complex, x, y)
    }
    fn valid_tile(&mut self, x: u32, y: u32) -> bool {
        self.read_map(super::rec::MapSource::terrain(0), |_, m| m.terrain.is_valid_tile(x, y)).unwrap_or(false)
    }
    fn space_tile(&mut self, x: u32, y: u32) -> bool {
        self.read_map(super::rec::MapSource::terrain(0), |_, m| m.terrain.is_space_tile(x, y)).unwrap_or(false)
    }

    fn shore_tile(&mut self, x: i32, y: i32) -> bool {
        self.manager(|_, m| m.record().is_some_and(|r| r.tables().is_shore(crate::astar::hull::EeHullPoint { x, y })))
    }
    fn continent_of(&mut self, x: i32, y: i32, kind: i32) -> u16 {
        self.manager(|w, m| {
            m.record().map_or(0, |r| r.region_id_in(w, crate::astar::continent_grid::EePoint { x, y }, kind))
        })
    }
    fn footprint_continent(&mut self, complex: u64, kind: i32) -> u16 {
        let actor = self.manager(|w, _| super::uu_ffi::recorded_actor(w, complex));
        let mut tiles = Vec::new();
        super::uu_ffi::footprint_recorded(self, actor, &mut tiles);
        self.manager(|w, _| crate::astar::cm_unit::footprint_region_in(w, &tiles, kind))
    }
    fn in_same_area(&mut self, tiles: &[Tile], kind: i32) -> bool {
        let pts: Vec<crate::astar::hull::EeHullPoint> =
            tiles.iter().map(|t| crate::astar::hull::EeHullPoint { x: t[0], y: t[1] }).collect();
        self.manager(|w, m| m.record().is_some_and(|r| crate::astar::cm_queries::in_same_area(w, r, &pts, kind)))
    }
    fn has_shore_tile(&mut self, tiles: &[Tile]) -> bool {
        let pts: Vec<crate::astar::hull::EeHullPoint> =
            tiles.iter().map(|t| crate::astar::hull::EeHullPoint { x: t[0], y: t[1] }).collect();
        self.manager(|_, m| m.record().is_some_and(|r| crate::astar::cm_queries::has_shore_tile(r, &pts)))
    }
    fn drop_point(&mut self, target: u64) -> [f32; 3] {
        uu_world_ops::drop_point(&mut Ops, target)
    }
    fn part_left_out(&mut self, _piece: u64) -> bool {
        false
    }
    fn path_area_id(&mut self, x: i32, y: i32) -> u16 {
        uu_world_ops::path_area_id(&mut Ops, x, y)
    }
    fn set_launch_yaw(&mut self, unit: u64, yaw: f32) {
        use crate::units::uc_body::{EditTarget, UnitEdit};
        EditTarget::Direct(unit).edit(&mut crate::units::eu_more::Game, UnitEdit::LaunchYaw(yaw));
    }
}

/// `gContinentManager.CanGetTo(unit, x, y)` (the AI lane's C++: landing.rs).
pub(crate) fn can_get_to(unit: u64, x: i32, y: i32) -> bool {
    // SAFETY: a live unit
    crate::astar::cm_unit::can_get_to_unit(unit, x, y)
}

/// Preserve slot zero for GetContinentByID. GetContinentAt treats zero as no continent.
fn continent_by_id(manager: Option<&crate::astar::cm::EeAStarCmRecord>, id: u16) -> u64 {
    use crate::astar::cm::EeAStarCmTable;
    manager.map_or(0, |r| r.tables().tables[EeAStarCmTable::Continents as usize].get(id as usize).copied().unwrap_or(0))
}

/// The citizen class's `HasGatherPoint(unit, resource)` (its UCBD note: gather_spot.rs's accessibility test).
pub(crate) fn has_gather_point(owner: &dyn crate::world::game_hooks::GameWorld, unit: u64, resource: u64) -> bool {
    let class = (super::unit_queries::UnitQueries { unit, class: 0 }).inspect_target_for(owner, |t| {
        let cls = t
            .unit()
            .and_then(|u| u.unit.mUnitClass)
            .and_then(|id| super::rec::ClassRef::Slot(id).resolve(t.world))
            .map_or(0, crate::world::UnitClass::as_handle);
        crate::units::host_fwd::class_of_kind_in(t.world, cls, crate::units::kinds::EE_CLASS_KIND_BASIC_CITIZEN)
    });
    crate::units::ucn_noted::ee_units_ucn_has_gather_point(owner, class, unit, resource)
}

pub(super) struct Ops;

impl super::uu_world::InteractionHost for Session<'_> {
    fn gather_reach(&mut self, distance: f32, unit: u64, target: u64) -> bool {
        crate::combat::cg_query::cgq_in_gather_reach(self.0, distance, unit, target)
    }
}

impl super::uu_world::StepAsideHost for Session<'_> {
    fn step_aside(&mut self, complex: u64, player: u64, class: u64, x: i32, y: i32, force: bool) {
        uu_world_ops::step_aside(&mut super::uu_cases::OwnedOps(self.0), complex, player, class, x, y, force);
    }
}
impl UuWorld for Session<'_> {
    fn group_len(&mut self, group: u64) -> i32 {
        self.0.inspect(|w| w.groups().get_raw(group).map_or(0, |g| g.units.len() as i32))
    }
    fn group_unit(&mut self, group: u64, i: i32) -> u64 {
        self.0.inspect(|w| w.groups().get_raw(group).and_then(|g| g.units.get(i as usize)).copied().unwrap_or(0))
    }
    fn add_build_target(&mut self, unit: u64, piece: u64) {
        uu_world_ops::add_build_target(&mut super::uu_cases::OwnedOps(self.0), unit, piece);
    }
    fn restart_idle(&mut self, unit: u64) {
        uu_world_ops::restart_idle(&mut super::uu_cases::OwnedOps(self.0), unit);
    }
    fn line_of_sight(&mut self, complex: u64) -> f32 {
        // `GetLineOfSight()`: the stats' sight and the unit's own
        self.0.inspect(|w| {
            let u = crate::world::UnitView::from_world_handle(w, complex).expect("a live unit");
            let base = w
                .upgrade(crate::ids::StatsHandle::opt_u64(u.unit_fields().mStats))
                .map_or(0.0, |s| s.fields.mLineOfSight);
            base + u.sight()
        })
    }
    fn units_near(&mut self, center: [f32; 3], radius: f32) -> Vec<u64> {
        crate::units::uu_ffi::units_near_in(self.0, center, radius)
    }
    fn tile_unit(&mut self, tile: u64, unit: u64, add: bool) {
        uu_world_ops::tile_unit(&mut super::uu_cases::OwnedOps(self.0), tile, unit, add);
    }
    fn clear_ambient(&mut self, unit: u64) {
        uu_world_ops::clear_ambient(&mut super::uu_cases::OwnedOps(self.0), unit);
    }
    fn regions_footprint(&mut self, x: i32, y: i32, size: i32, complex: u64, add: bool) -> bool {
        use crate::units::uu_cases::Updates;
        crate::units::eu_more::Game::for_owner(self.0).change_footprint([x, y], size, complex, add)
    }
    fn wall_rise(&mut self, wall: u64) -> f32 {
        uu_world_ops::wall_rise(&mut super::uu_cases::OwnedOps(self.0), wall)
    }
    fn find_path(
        &mut self,
        unit: u64,
        from: Tile,
        to: Tile,
        search: SearchWindow,
        limit: u32,
        walls: bool,
    ) -> Option<Tile> {
        // FindPath(unit, the map, from, to, (left, top, right, bottom), kind 0xb, the limit, the walls' modifier)
        let SearchWindow { map, bounds } = search;
        let modifier = walls.then(|| crate::astar::modifier_obj::new_walls(self.0));
        let window = crate::astar::pm_entry::EePathWindow {
            top: bounds[1],
            left: bounds[0],
            bottom: bounds[3],
            right: bounds[2],
        };
        // SAFETY: a live unit, the live map, the modifier made here
        let path = {
            crate::astar::pm_entry::find_path(
                self.0,
                unit,
                map,
                (from[0], from[1]),
                (to[0], to[1]),
                window,
                0xb,
                limit as i32,
                crate::astar::modifier_obj::handle_of(modifier.as_ref()),
            )
        };
        drop(modifier);
        path.first().map(|p| [p.x, p.y])
    }
    fn editor_transport_takes(&mut self, player: u64, unit_type: i32) -> bool {
        uu_world_ops::editor_transport_takes(&mut super::uu_cases::OwnedOps(self.0), player, unit_type)
    }
    fn spacing_candidates(&mut self, x: i32, y: i32) -> Vec<u64> {
        self.0
            .inspect(|world| {
                super::rec::MapSource::Published.select(world).map(|map| {
                    let regions = map.unit_regions_ref().expect("published unit regions");
                    super::uu_world::spacing_candidates([x, y], regions.size(), |rx, ry, units| {
                        if let Some(region) = regions.region(rx as u32, ry as u32) {
                            units.extend_from_slice(region);
                        }
                    })
                })
            })
            .expect("editor spacing requires a published region table")
    }

    fn can_produce(&mut self, player: u64, class: u64) -> bool {
        let tech = (super::unit_queries::UnitQueries { unit: 0, class })
            .inspect_target_for(self.0, |t| crate::units::uu_body::ClassSummary::in_world(t.world, class).technology);
        crate::units::player_kind::can_produce(self.0, player, (tech, 0x20, 1), true, 3, None)
    }
    fn make_wall_piece(
        &mut self,
        class: u64,
        player: u64,
        x: i32,
        y: i32,
        corner: i32,
        placement: &mut crate::units::uu_world::WallPlacement<'_>,
    ) -> u64 {
        uu_world_ops::make_wall_piece(&mut super::uu_cases::OwnedOps(self.0), class, player, x, y, corner, placement)
    }

    fn can_take(&mut self, _container: u64, _unit: u64, _kind: u32) {
        // The original CanTake query is pure and its result is discarded.
    }
    fn deposit_site(&mut self, container: u64) -> (f32, super::uu::EeUnitsUuUnit) {
        let (variant, site) = super::uu_cases::read_records_in(self.0, |view| {
            (crate::world::view::game_variant_id(view.0), super::uu::inspect_unit(view.0, container, None).0)
        });
        (ee_data::tables::game_variant(variant).unwrap_or_default().mDepositFactor, site)
    }
    type DepositTarget = crate::units::uu_cases::Attachment;
    fn last_resource(&mut self, unit: u64) -> (u64, Self::DepositTarget) {
        crate::units::uu_cases::last_resource_in(self.0, unit)
    }
    fn distance_squared_to_unit(&mut self, complex: u64, other: u64) -> f32 {
        crate::units::unit_geom::distance_squared_to_unit_of_for(self.0, complex, other)
    }
    fn deposit_effect(&mut self, target: Self::DepositTarget) {
        target.create(crate::game_ids::EEGraphicEffectID::kGraphicEffectDisbandUnitEmitter, true);
    }
    fn add_resource(&mut self, container: u64, unit: u64, amount: i32, carried: i32, near: bool, bonus: f32) {
        crate::units::host_fwd::deposit_resource(self.0, container, unit, amount, carried, near, bonus);
    }
    fn statistic(&mut self, container: u64, series: i32, amount: i32) {
        let stats = crate::units::player_stats::series(crate::units::player_units::Roster::OwnerOf(container), series);
        self.0.update(|world| stats.raise_in(world, amount));
    }
    fn clear_resource_amount(&mut self, unit: u64) {
        self.0.update(|w| crate::units::cu_view::UnitEdit::ResourceAmount(0).apply_in(w, unit));
    }
}

/// Returns a fresh surrounding-tile list, including for recursive searches.
pub(crate) fn surrounding_tiles_of(
    owner: &dyn crate::world::game_hooks::GameWorld,
    class: u64,
    unit: u64,
    corners: i32,
) -> Vec<Tile> {
    let mut tiles = Vec::new();
    crate::units::ucn_noted::ee_units_ucn_surrounding_tiles(owner, class, unit, &mut tiles, corners, false);
    tiles
}

/// Return the camera position for a visible source. A spectator still needs a
/// valid tile. Project the result only after leaving the arena.
pub(super) fn sound_camera(world: &crate::World, source: Option<[f32; 3]>) -> Option<[f32; 3]> {
    let w = crate::world::WorldView::from_world(world)?;
    if let Some(at) = source {
        let tile = w.map()?.tile(i64::from(at[0].floor() as i32 as u32), i64::from(at[1].floor() as i32 as u32))?;
        let player = w.current_player()?;
        if !player.sees_all() && tile.visibility(player.id() as usize) <= 1 {
            return None;
        }
    }
    let m = &w.rts().get().mTransformation.m;
    Some([m[0][3], m[1][3], m[2][3]])
}

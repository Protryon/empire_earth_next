//! The unit utilities' host in the game: every [`UuHost`] call one C++ function (User Interface
//! Thread/EEFOFindNewTargetNearOldTarget.cpp, `ee_units_uu_host_*`), and the C++ vectors the entry points read and
//! fill. Absent from a test binary.

#![cfg(not(test))]

use crate::astar::cm_query::PathRegion;
use crate::ids::{AreaHandle, PlayerHandle, UnitClassHandle, UnitHandle};
use crate::units::uu_world_ops;

use ee_base::math::types::GeTransformation;

use super::unit_queries::UnitQueries;
use crate::units::rec;
use crate::units::uu::{PlacementReader, PublishedMap, UuHost};
use crate::units::uu_tiles::Tile;
use crate::units::uu_world::{SearchWindow, UuWorld};
use crate::world::TileView;

/// Searches and world updates borrow the caller's game session. In particular,
/// utility callbacks must finish one arena visit before beginning the next.
pub struct Session<'a>(pub &'a dyn crate::world::game_hooks::GameWorld);

// A placement search may read many candidate tiles and lines. It never
// changes a unit or calls back into the owner while checking them.
impl super::uu::SearchHost for &crate::World {
    fn search_terrain<R>(&mut self, read: impl FnOnce(&mut dyn super::uu::SearchTerrain) -> R) -> R {
        read(&mut super::uu_cases::View(self))
    }
    fn position(&mut self, obj: Option<UnitHandle>) -> [f32; 3] {
        crate::units::unit_geom::position_of_in(self, obj)
    }
    fn line_blocked(&mut self, x1: i32, y1: i32, x2: i32, y2: i32, _sim_world: &crate::World) -> bool {
        let mut reader = super::uu_cases::View(self);
        let endpoints = super::uu_world::LineEndpoints::read(&mut reader, [x1, y1], [x2, y2]);
        super::uu_world::check_line(&mut reader, endpoints).0
    }
}

impl UuHost for &crate::World {
    fn visit_placement(&mut self, read: &mut dyn FnMut(&mut dyn PlacementReader), _sim_world: &crate::World) {
        read(&mut super::uu_cases::View(self))
    }
    fn published_map(&mut self, _sim_world: &crate::World) -> PublishedMap {
        rec::MapSource::Published
            .select(self)
            .map(|m| PublishedMap { handle: UnitHandle::from_u64(m.as_handle()), size: m.size() as i32 })
            .unwrap_or_default()
    }
    fn map_tile(&mut self, map: u64, x: i32, y: i32, _sim_world: &crate::World) -> u64 {
        super::uu_cases::View(self).tile_handle(map, [x, y])
    }
    fn is_edge_tile(&mut self, x: i32, y: i32, _sim_world: &crate::World) -> bool {
        crate::World::map(self).is_some_and(|m| crate::terrain::ground::is_edge_tile(&m.rts, x, y))
    }
    fn tile_line(
        &mut self,
        capture: &crate::units::uu_line::CombatCapture,
        from: Tile,
        to: Tile,
        ends: bool,
        thin: bool,
    ) -> Vec<Tile> {
        tile_line(capture, from, to, ends, thin)
    }
}

impl super::uu::SearchTerrain for super::uu_cases::View<'_> {
    fn ground_point(&mut self, point: [f32; 3]) -> [f32; 3] {
        crate::terrain::ground::project_in(self.0, 0, point)
    }
    fn terrain_tilt(&mut self, m: &GeTransformation, roll: bool) -> f32 {
        use crate::terrain::ground::{record_tilt, sample_tilt, SlopeAxis};
        let axis = if roll { SlopeAxis::Roll } else { SlopeAxis::Pitch };
        let (result, recording) = sample_tilt(self.0, rec::MapSource::Active(0), m, axis);
        record_tilt(recording, result, m, axis)
    }
    fn continent_of(&mut self, [x, y]: Tile, kind: PathRegion) -> u16 {
        rec::order_terrain(self.0)
            .map_or(0, |r| r.region_id_in(self.0, crate::astar::continent_grid::TilePoint { x, y }, kind))
    }
    fn passable_flags(&mut self, class: Option<UnitClassHandle>, unit: Option<UnitHandle>) -> i32 {
        let target = UnitQueries { unit, class }.resolve(self.0);
        target.dispatch().map_or(0, |d| crate::units::cls_answers::passable_flags(&d.class.fields, target.stats()))
    }
    fn build_continent(&mut self, [x, y]: Tile) -> u16 {
        crate::astar::world_view::search_terrain(self.0)
            .map_or(0, |r| r.continent_id_at_in(self.0, crate::astar::continent_grid::TilePoint { x, y }))
    }
    fn build_region(&mut self, id: u16) -> u64 {
        continent_by_id(crate::astar::world_view::search_terrain(self.0), id)
    }
    fn selected_region(&mut self, player: Option<PlayerHandle>) -> Option<(u64, u8)> {
        let group = self.0.player_by_handle(player)?.objects.mActiveGroup?;
        if self.0.groups().get(group)?.units.is_empty() {
            return None;
        }
        let id = super::group_obj::continent_in(self.0, self.0, group);
        let region = self.build_region(id);
        (region != 0)
            .then(|| (region, crate::astar::objects::inspect_continent_in(self.0, region, |c| c.category).unwrap_or(0)))
    }
    fn citizen_flags(&mut self, player: Option<PlayerHandle>) -> i32 {
        player.map_or(0, |player| super::player_body::citizen_passability_in(self.0, player))
    }
    fn surface(&mut self, tile: u64) -> i32 {
        rec::TileSource::Handle(tile).in_world(self.0).map_or(0, |t| TileView::from_tile(t).terrain_type() as i32)
    }
    fn flat_site(&mut self, [x, y]: Tile) -> bool {
        rec::MapSource::Active(0).select(self.0).is_some_and(|m| m.tile_flat(x as u32, y as u32))
    }
    fn surrounding_tiles(&mut self, target: Option<UnitHandle>, virtual_call: bool) -> Vec<Tile> {
        // `target->mUnitClass->GetSurroundingTiles(target, tiles, 1, false)` (ucn_noted.rs) or its
        // `BaseGetSurroundingTiles` (uc_rest.rs), into a fresh C++ list as the original's local
        let world = self.0;
        let class = rec::unit_class_handle_in(world, target);
        let mut tiles = Vec::new();
        if virtual_call {
            super::ucn_noted::surrounding_tiles_in(world, (class, UnitHandle::opt_u64(target)), &mut tiles, 1, false);
        } else {
            super::uc_rest::game::base_ring(world, (class, UnitHandle::opt_u64(target)), 1, false, &mut tiles);
        }
        tiles
    }

    fn container_continent(&mut self, container: Option<UnitHandle>, unit: Option<UnitHandle>) -> u64 {
        let Some((u, class)) = rec::unit_and_class_in(self.0, container) else { return 0 };
        let cls = class.map(crate::world::UnitClass::as_handle);
        let cx = self.0.units().handle_of_opt(u.unit.mComplexUnit);
        crate::units::uc_rest::container_continent(self, cls, cx, UnitHandle::opt_u64(unit))
    }
    fn linked(&mut self, a: u64, b: u64) -> bool {
        let number =
            |continent| crate::astar::objects::inspect_continent_in(self.0, continent, |c| c.id).unwrap_or(0) as usize;
        let row = number(a);
        let column = number(b);
        rec::order_terrain(self.0).is_some_and(|r| r.adjacent(row, column))
    }
    fn tile_continent(&mut self, [x, y]: Tile) -> u64 {
        let Some(r) = rec::order_terrain(self.0) else { return 0 };
        let id = r.continent_id_at_in(self.0, crate::astar::continent_grid::TilePoint { x, y });
        AreaHandle::opt_u64(r.continent_of_id(id))
    }
    fn connected_for(&mut self, unit: Option<UnitHandle>, pair: [u64; 2]) -> bool {
        let [from, to] = pair.map(AreaHandle::from_u64);
        crate::astar::cm_unit::connected_for_unit_in(self.0, unit, from, to)
    }
    fn connected(&mut self, pair: [u64; 2], flags: i32) -> bool {
        crate::astar::cm_queries::are_connected(
            self.0,
            AreaHandle::from_u64(pair[0]),
            AreaHandle::from_u64(pair[1]),
            flags,
        )
    }
    fn drop_point(&mut self, target: Option<UnitHandle>) -> [f32; 3] {
        uu_world_ops::drop_point(self, target)
    }
    fn unit_tile(&mut self, obj: Option<UnitHandle>) -> (bool, Tile) {
        crate::world::UnitView::from_world_handle(self.0, obj)
            .map_or_else(Default::default, |u| (u.has_tile_node(), [u.rts_fields().mTileX, u.rts_fields().mTileY]))
    }
    fn unit_point(&mut self, obj: Option<UnitHandle>) -> [f32; 3] {
        crate::units::unit_geom::position_of_in(self.0, obj)
    }
    fn crosses_trees(&mut self, actor: UnitQueries<Option<UnitHandle>>) -> bool {
        let t = actor.resolve(self.0);
        t.dispatch().is_some_and(|d| crate::units::cls_answers::can_move_on_terrain(&d.class.fields, t.stats(), 0xe))
    }
}

impl Session<'_> {
    fn read_map<R>(
        &self,
        source: super::rec::MapSource,
        read: impl FnOnce(&crate::World, &crate::world::Map) -> R,
        sim_world: &crate::World,
    ) -> Option<R> {
        source.read(self.0, read, sim_world)
    }
}

fn tile_line(
    capture: &crate::units::uu_line::CombatCapture,
    from: Tile,
    to: Tile,
    ends: bool,
    thin: bool,
) -> Vec<Tile> {
    let tiles = crate::units::uu_line::tile_line_recorded(
        crate::app::capture_record::Record::commit,
        capture,
        from,
        to,
        ends,
        thin,
    );
    tiles.into_iter().map(|(x, y)| [x, y]).collect()
}

impl super::uu_place::DockTerrain for super::uu_cases::View<'_> {
    fn dock_line(
        &mut self,
        capture: &crate::units::uu_line::CombatCapture,
        from: Tile,
        to: Tile,
        thin: bool,
    ) -> Vec<Tile> {
        tile_line(capture, from, to, true, thin)
    }
    fn open_water_tile(&mut self, [ux, uy]: [u32; 2], [x, y]: Tile) -> bool {
        rec::MapSource::Order.select(self.0).is_some_and(|map| {
            map.terrain.is_valid_tile(ux, uy)
                && map.terrain.is_space_tile(ux, uy)
                && !rec::order_terrain(self.0)
                    .is_some_and(|r| r.tables().is_shore(crate::astar::hull::EeHullPoint { x, y }))
        })
    }
    fn footprint_continent(&mut self, complex: Option<UnitHandle>, kind: PathRegion) -> u16 {
        let mut tiles = Vec::new();
        let _note = super::uu_ffi::footprint_note(self.0, complex, &mut tiles);
        crate::astar::cm_unit::footprint_region_in(self.0, &tiles, kind)
    }
    fn clear_channel(&mut self, tiles: &[Tile], kind: PathRegion) -> bool {
        let pts: Vec<_> = tiles.iter().map(|&[x, y]| crate::astar::hull::EeHullPoint { x, y }).collect();
        rec::order_terrain(self.0).is_some_and(|r| {
            crate::astar::cm_queries::in_same_area(self.0, r, &pts, kind)
                && !crate::astar::cm_queries::has_shore_tile(r, &pts)
        })
    }
}

impl crate::units::uu::UnitEdits for Session<'_> {
    fn set_animation(&mut self, complex: Option<UnitHandle>, animation: i32, sim_world: &mut crate::World) {
        crate::units::cu_body::set_animation(
            &mut crate::units::cu_body::game::Game::for_owner(self.0),
            complex,
            animation as i64,
            -1,
            false,
            sim_world,
        );
    }
    fn set_transformation(
        &mut self,
        complex: Option<UnitHandle>,
        m: &GeTransformation,
        sim_world: &mut crate::World,
    ) -> [[f32; 4]; 4] {
        crate::units::u12a_small::place_transform(
            &mut crate::units::cu_body::game::Game::for_owner(self.0),
            UnitHandle::opt_u64(complex),
            &m.m,
            true,
            sim_world,
        )
    }
    fn center_offset(
        &mut self,
        complex: Option<UnitHandle>,
        x: f32,
        y: f32,
        sim_world: &mut crate::World,
    ) -> (f32, f32) {
        crate::units::cu_more::game::center_offset(self.0, complex, x, y, sim_world)
    }
}

impl UuHost for Session<'_> {
    fn visit_placement(&mut self, read: &mut dyn FnMut(&mut dyn PlacementReader), sim_world: &crate::World) {
        super::uu_cases::read_records_in(self.0, |view| read(view), sim_world)
    }
    fn published_map(&mut self, sim_world: &crate::World) -> PublishedMap {
        // Random map generation installs terrain before publishing it to RTS.
        // LevelGround must see no world map until start_game attaches it.
        self.read_map(
            super::rec::MapSource::Published,
            |_, m| PublishedMap { handle: UnitHandle::from_u64(m.as_handle()), size: m.size() as i32 },
            sim_world,
        )
        .unwrap_or_default()
    }
    fn map_tile(&mut self, map: u64, x: i32, y: i32, sim_world: &crate::World) -> u64 {
        self.read_map(
            super::rec::MapSource::Active(map),
            |_, m| m.tile(x.into(), y.into()).map_or(0, |t| t.as_handle()),
            sim_world,
        )
        .unwrap_or(0)
    }
    fn is_edge_tile(&mut self, x: i32, y: i32, sim_world: &crate::World) -> bool {
        self.read_map(rec::MapSource::Active(0), |_, m| crate::terrain::ground::is_edge_tile(&m.rts, x, y), sim_world)
            .unwrap_or(false)
    }

    fn tile_line(
        &mut self,
        capture: &crate::units::uu_line::CombatCapture,
        from: Tile,
        to: Tile,
        ends: bool,
        thin: bool,
    ) -> Vec<Tile> {
        tile_line(capture, from, to, ends, thin)
    }
}

/// Preserve slot zero for GetContinentByID. GetContinentAt treats zero as no continent.
fn continent_by_id(manager: Option<&crate::astar::cm::EeAStarCmRecord>, id: u16) -> u64 {
    let table = crate::astar::cm::EeAStarCmTable::Continents;
    AreaHandle::opt_u64(manager.and_then(|r| r.table_at(table, id as usize)))
}

impl super::uu_world::WorldSearch for super::uu_cases::View<'_> {
    fn valid_ground(&mut self, [x, y]: Tile) -> bool {
        rec::MapSource::Order.select(self.0).is_some_and(|m| m.terrain.is_valid_tile(x as u32, y as u32))
    }
    fn wall_crew(&mut self, group: u64, pieces: &[u64]) -> super::uu_world::WallCrew {
        let count = self.0.groups().get_raw(group).map_or(0, |g| g.units.len() as i32);
        let ids = super::uu_note::noted_units(self.0, pieces);
        let note = super::uu_note::Note::begin(self.0, 73);
        note.i(count.into()).ids(ids.into_iter());
        super::uu_world::WallCrew { group, count, note: note.pause() }
    }
    fn record_assignment(&mut self, builder: Option<UnitHandle>, piece: Option<UnitHandle>) {
        let words = uu_world_ops::build_target_note(self, builder, piece);
        super::uu_note::event(self.0, words);
    }
    fn group_unit(&mut self, group: u64, index: i32) -> Option<UnitHandle> {
        UnitHandle::from_u64(
            self.0.groups().get_raw(group).and_then(|g| g.units.get(index as usize)).copied().unwrap_or(0),
        )
    }
    fn line_of_sight(&mut self, complex: Option<UnitHandle>) -> f32 {
        let u = crate::world::UnitView::from_world_handle(self.0, complex).expect("a live unit");
        let base = self
            .0
            .upgrade(crate::ids::StatsHandle::opt_u64(u.unit_fields().mStats))
            .map_or(0.0, |s| s.fields.mLineOfSight);
        base + u.sight()
    }
    fn units_near(&mut self, center: [f32; 3], radius: f32) -> Vec<u64> {
        let mut out = Vec::new();
        super::uu_ffi::collect_matching(
            self.0,
            super::uu_reads::near_rect(center, radius),
            super::uu_ffi::RegionFilter::Near(center, radius),
            &mut out,
        );
        out
    }
    fn placement_position(&mut self, unit: Option<UnitHandle>) -> [f32; 3] {
        super::unit_geom::position_of_in(self.0, unit)
    }
    fn editor_transport_takes(&mut self, player: Option<PlayerHandle>, unit_type: i32) -> bool {
        uu_world_ops::editor_transport_takes(self, player, unit_type)
    }
    fn spacing_candidates(&mut self, x: i32, y: i32) -> Vec<u64> {
        let map = rec::MapSource::Published.select(self.0).expect("editor spacing requires a published region table");
        let regions = map.unit_regions_ref().expect("published unit regions");
        super::uu_world::spacing_candidates([x, y], regions.size(), |rx, ry, units| {
            if let Some(region) = regions.region(rx as u32, ry as u32) {
                units.extend(region.iter().map(|&unit| UnitHandle::opt_u64(unit)));
            }
        })
    }
}

impl UuWorld for Session<'_> {
    fn read_search<R>(
        &mut self,
        read: impl FnOnce(&mut dyn super::uu_world::WorldSearch) -> R,
        sim_world: &crate::World,
    ) -> R {
        super::uu_cases::read_records_in(self.0, |reader| read(reader), sim_world)
    }

    fn add_build_target(&mut self, unit: Option<UnitHandle>, piece: Option<UnitHandle>, sim_world: &mut crate::World) {
        uu_world_ops::UuOps::add_build_target(&mut super::uu_cases::OwnedOps(self.0), unit, piece, sim_world);
    }
    fn restart_idle(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        uu_world_ops::restart_idle(&mut super::uu_cases::OwnedOps(self.0), unit, sim_world);
    }
    fn wall_rise(&mut self, wall: Option<UnitHandle>, sim_world: &crate::World) -> f32 {
        uu_world_ops::wall_rise(&mut super::uu_cases::OwnedOps(self.0), wall, sim_world)
    }
    fn find_path(
        &mut self,
        unit: Option<UnitHandle>,
        from: Tile,
        to: Tile,
        search: SearchWindow,
        limit: u32,
        walls: bool,
        sim_world: &mut crate::World,
    ) -> Option<Tile> {
        // FindPath(unit, the map, from, to, (left, top, right, bottom), kind 0xb, the limit, the walls' modifier)
        let SearchWindow { map, bounds } = search;
        let modifier = walls.then(crate::astar::modifier_obj::TilePlan::walls);
        let window = crate::astar::pm_entry::EePathWindow {
            top: bounds[1],
            left: bounds[0],
            bottom: bounds[3],
            right: bounds[2],
        };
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
                modifier,
                sim_world,
            )
        };
        path.first().map(|p| [p.x, p.y])
    }
    fn make_wall_piece(
        &mut self,
        class: Option<UnitClassHandle>,
        player: Option<PlayerHandle>,
        x: i32,
        y: i32,
        corner: i32,
        placement: &mut crate::units::uu_world::WallPlacement<'_>,
        sim_world: &mut crate::World,
    ) -> Option<UnitHandle> {
        uu_world_ops::make_wall_piece(
            &mut super::uu_cases::OwnedOps(self.0),
            class,
            player,
            x,
            y,
            corner,
            placement,
            sim_world,
        )
    }
}

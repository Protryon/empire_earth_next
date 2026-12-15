//! The unit utilities' host in the game: every [`UuHost`] call one C++ function (User Interface
//! Thread/EEFOFindNewTargetNearOldTarget.cpp, `ee_units_uu_host_*`), and the C++ vectors the entry points read and
//! fill. Absent from a test binary.

#![cfg(not(test))]

use crate::units::uu_world_ops;

use ee_base::math::types::GeTransformation;

use crate::units::rec::{unit_view, with_unit, with_unit_mut};
use crate::units::uu::{class_flags, unit_record, EeUnitsUuClass, EeUnitsUuUnit, PublishedMap, UuHost};
use crate::units::uu_tiles::Tile;
use crate::units::uu_world::{SearchWindow, UuWorld};
use crate::world::{ClassView, GroupView, PlayerView, TileView, WorldRead};

/// The player's active group (`mActiveGroup`: an `EESelectedGroup` is its group's record).
fn active_group(player: u64) -> *mut crate::units::group_obj::EeUnitsGroup {
    player_read(player, |p| p.player().objects.mActiveGroup.cast())
}

/// `map->mTerrainMesh->GetZ(x, y)` (the map's mesh point's height; was EEFOFindNewTargetNearOldTarget.cpp's)
pub(crate) fn ee_units_uu_host_mesh_z(map: u64, x: i32, y: i32) -> f32 {
    crate::units::rec::MapSource::terrain(map).read(|m| m.terrain.z(x as u32, y as u32)).expect("terrain map")
}

/// `f` of the world map's unit regions (None before there are any).
pub(crate) fn with_regions<R>(f: impl FnOnce(&crate::combat::regions::EeCombatUnitRegions) -> R) -> Option<R> {
    read(|token| crate::units::rec::published_map(token)?.unit_regions_ref().map(f))
}

/// `f` of a read token (the utilities' callers hold the world).
pub(crate) fn read<R>(f: impl FnOnce(&WorldRead) -> R) -> R {
    crate::units::rec::with_read(f)
}

/// `f` on a live `TileView` (default when 0).
fn tile_read<R: Default>(tile: u64, f: impl FnOnce(TileView<'_>) -> R) -> R {
    crate::units::rec::with_tile(tile, f).unwrap_or_default()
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

/// A class's record (`ee_units_uu_host_class` was).
fn class_record(c: &ClassView<'_>) -> EeUnitsUuClass {
    let (land_building, flies_over) = class_flags(c);
    EeUnitsUuClass { obj: c.handle(), fields: c.unit_class().fields, land_building, flies_over }
}

pub(super) fn class_for_slot(index: usize) -> Option<EeUnitsUuClass> {
    let slot = super::rec::ClassRef::at(index)?;
    super::rec::with_class_ref(slot, |c, _| class_record(&ClassView::from_class(c)))
}

/// The game's world.
pub struct Game;

impl UuHost for Game {
    fn published_map(&mut self) -> PublishedMap {
        // Random map generation installs terrain before publishing it to RTS.
        // LevelGround must see no world map until start_game attaches it.
        crate::units::rec::MapSource::Published
            .read(|m| PublishedMap { handle: m.as_handle(), size: m.size() as i32 })
            .unwrap_or_default()
    }
    fn map_tile(&mut self, map: u64, x: i32, y: i32) -> u64 {
        crate::units::rec::MapSource::Active(map)
            .read(|m| m.tile(x.into(), y.into()).map_or(0, |t| t.as_handle()))
            .unwrap_or(0)
    }
    fn tile_terrain(&mut self, tile: u64) -> i32 {
        tile_read(tile, |t| t.terrain_type() as i32)
    }
    fn tile_height(&mut self, tile: u64) -> f32 {
        tile_read(tile, |t| t.height())
    }
    fn tile_units(&mut self, tile: u64, out: &mut Vec<u64>) {
        *out = crate::units::rec::TileSource::Handle(tile).unit_handles().unwrap_or_default();
    }
    fn is_edge_tile(&mut self, x: i32, y: i32) -> bool {
        crate::units::host_fwd::is_edge_tile(x, y)
    }
    #[allow(clippy::unnecessary_cast)]
    fn raised_corners(&mut self, map: u64, x: i32, y: i32) -> i32 {
        crate::units::rec::MapSource::Installed(map).read(|m| m.raised_corners(x as u32, y as u32)).unwrap_or(0)
    }
    fn mesh_z(&mut self, map: u64, x: i32, y: i32) -> f32 {
        ee_units_uu_host_mesh_z(map, x, y)
    }
    fn mesh_ground(&mut self, x: f32, y: f32) -> f32 {
        crate::terrain::ground::mesh_z(x, y)
    }
    fn unit(&mut self, obj: u64) -> EeUnitsUuUnit {
        crate::world::game_hooks::with_world(|world| unit_record(world, obj))
    }
    fn class_of_type(&mut self, unit_type: i32) -> EeUnitsUuClass {
        class_for_slot(unit_type as usize).unwrap_or_default()
    }
    fn class(&mut self, class_obj: u64) -> EeUnitsUuClass {
        class_read(class_obj, |c| class_record(&c))
    }
    fn position(&mut self, obj: u64) -> [f32; 3] {
        crate::units::unit_geom::position_of(obj)
    }
    fn passable_by(&mut self, obj: u64, by: u64) -> bool {
        crate::units::unit_calls::game::is_passable_by(obj, by)
    }
    fn is_foundation(&mut self, obj: u64) -> bool {
        with_unit(obj, |u| {
            u.rts.mObjectKind.mValue == crate::units::kinds::EE_OBJECT_COMPLEX_UNIT && u.complex.mIsFoundation
        })
        .unwrap_or(false)
    }
    fn can_move_on_terrain(&mut self, class_obj: u64, unit: u64, terrain: i32) -> bool {
        class_read(class_obj, |c| {
            read(|t| {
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
            read(|t| {
                let stats = unit_view(t, unit).and_then(|u| u.stats());
                crate::units::cls_answers::passable_flags(
                    &c.unit_class().fields,
                    stats.as_ref().map(|s| &s.upgrade().fields),
                )
            })
        })
    }
    fn surrounding_tiles(&mut self, target: u64, virtual_call: bool) -> Vec<Tile> {
        // `target->mUnitClass->GetSurroundingTiles(target, tiles, 1, false)` (ucn_noted.rs) or its
        // `BaseGetSurroundingTiles` (uc_rest.rs), into a fresh C++ list as the original's local
        let class = read(|t| unit_view(t, target).and_then(|u| u.class()).map_or(0, |c| c.handle()));
        if virtual_call {
            return surrounding_tiles_of(class, target, 1);
        }
        let mut tiles = Vec::new();
        crate::units::uc_rest::game::collect_surrounding((class, target), 1, false, &mut tiles);
        tiles
    }
    fn container_continent(&mut self, container: u64, unit: u64) -> u64 {
        let Some((cls, cx)) = crate::units::rec::with_unit_and_class(container, |w, u, class| {
            (class.map_or(0, |c| c.as_handle()), w.units().handle_of_opt(u.unit.mComplexUnit))
        }) else {
            return 0;
        };
        crate::units::uc_rest::container_continent(&mut crate::units::uc_body::game::Game::default(), cls, cx, unit)
    }
    // the continent manager's lookups: its Rust record (ee_sim::astar), its entry points where the C++ called them
    fn continent_id(&mut self, x: i32, y: i32) -> u16 {
        cm_lookup::continent_id(x, y)
    }
    fn continent_by_id(&mut self, id: u16) -> u64 {
        cm_lookup::continent_by_id(id)
    }
    fn continent_at(&mut self, x: i32, y: i32) -> u64 {
        match cm_lookup::continent_id(x, y) {
            0 => 0,
            id => cm_lookup::continent_by_id(id),
        }
    }
    fn continent_number(&mut self, continent: u64) -> u16 {
        crate::astar::objects::with_continent(continent, |c| c.id).unwrap_or(0)
    }
    fn are_connected(&mut self, a: u64, b: u64, flags: i32) -> bool {
        crate::astar::cm_queries::are_connected(a, b, flags)
    }
    fn are_connected_for_unit(&mut self, unit: u64, a: u64, b: u64) -> bool {
        // SAFETY: as are_connected; a live unit
        crate::astar::cm_unit::connected_for_unit(unit, a, b)
    }
    fn continent_tile_flag(&mut self, x: i32, y: i32) -> i32 {
        crate::astar::world_view::ee_astar_tile_flag(x, y)
    }
    fn continent_link(&mut self, row: u16, column: u16) -> bool {
        cm_lookup::adjacent(row, column)
    }
    fn line_blocked(&mut self, x1: i32, y1: i32, x2: i32, y2: i32) -> bool {
        crate::units::uu_world::line_blocked(self, x1, y1, x2, y2).0
    }
    fn tile_line(&mut self, x1: i32, y1: i32, x2: i32, y2: i32, ends: bool, thin: bool) -> Vec<Tile> {
        // `EEGetTileLine` (uu_line.rs: one call, its CBTL record written once)
        let tiles = crate::units::uu_line::tile_line_recorded(
            &mut crate::units::uu_line::game_host(),
            x1,
            y1,
            x2,
            y2,
            ends,
            thin,
        );
        tiles.iter().map(|&(x, y)| [x, y]).collect()
    }
    fn reserved(&mut self, group: u64, point: [f32; 3]) -> bool {
        crate::world::game_hooks::with_world(|world| {
            let group = world.groups().get_raw(group).expect("live group handle");
            crate::units::ag::is_reserved(world, group, point)
        })
    }
    fn ground_point(&mut self, point: [f32; 3]) -> [f32; 3] {
        crate::terrain::ground::project(0, point)
    }
    fn terrain_tilt(&mut self, m: &GeTransformation, roll: bool) -> f32 {
        use crate::terrain::ground::{terrain_tilt, SlopeAxis};
        terrain_tilt(crate::units::rec::MapSource::Active(0), m, if roll { SlopeAxis::Roll } else { SlopeAxis::Pitch })
    }
    fn enemy(&mut self, player: u64, other_id: i32) -> bool {
        player_read(player, |p| p.enemy(other_id as usize) != 0)
    }
    fn is_human(&mut self, player: u64) -> bool {
        crate::units::player_kind::kind_of(player) == crate::units::player_kind::EeUnitsPlayerKindTag::Human
    }
    fn unit_set_contains(&mut self, unit_type: u32, set: i32) -> bool {
        // SAFETY: a C++ read of the unit set manager (the type in the player's place)
        crate::app::unit_sets::ee_unit_sets_contains(set as u32 as usize, unit_type as i32 as u32)
    }
    fn player_units(&mut self, index: i32) -> Vec<u64> {
        crate::units::player_units::Roster::Slot(index as usize).handles(false)
    }
    fn part(&mut self, complex: u64, next: bool) -> u64 {
        read(|t| {
            unit_view(t, complex).map_or(0, |u| if next { u.next_part_handle() } else { u.previous_part_handle() })
        })
    }
    fn facing_quarter(&mut self, x: i32, y: i32) -> i32 {
        crate::units::ucn_noted::facing_quarter(x, y)
    }
    fn resource_users(&mut self, unit: u64) -> i32 {
        // SAFETY: a live unit
        crate::units::host_fwd::resource_users(unit)
    }
    fn random_long(&mut self, min: i32, max: i32) -> i32 {
        // SAFETY: the physics' generator
        crate::units::uc_view::physics_random_range(min, max)
    }
    fn random_float(&mut self, min: f32, max: f32) -> f32 {
        // SAFETY: the physics' generator
        crate::units::uc_view::physics_generate() * (max - min) + min
    }
    fn location(&mut self, complex: u64) -> GeTransformation {
        GeTransformation { m: read(|t| unit_view(t, complex).map(|u| u.transform())).unwrap_or_default() }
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
        crate::units::rec::MapSource::Active(0).read(|m| m.tile_flat(x as u32, y as u32)).unwrap_or(false)
    }
    fn tile_visible_to(&mut self, tile: u64, player: u64) -> bool {
        use crate::units::player::PlayerQuery;
        crate::units::tile_sight::VisibleTile(tile).query(player)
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
    fn continent_category(&mut self, continent: u64) -> u8 {
        crate::astar::objects::with_continent(continent, |c| c.category).unwrap_or(0)
    }
    fn are_connected_by_id(&mut self, a: u16, b: u16, flags: i32) -> bool {
        let (second, first) = (cm_lookup::continent_by_id(b), cm_lookup::continent_by_id(a));
        crate::astar::cm_queries::are_connected(first, second, flags)
    }
    fn naval_occupied(&mut self, x: i32, y: i32) -> bool {
        with_regions(|regions| {
            super::uu_place::naval_occupied([x, y], regions.size(), |rx, ry| {
                regions.region(rx as u32, ry as u32).map_or(-1, |v| v.len() as i32)
            })
        })
        .expect("naval path requires a published region table")
    }
    fn goal_kind(&mut self, unit: u64) -> i32 {
        read(|t| unit_view(t, unit).and_then(|u| u.goal()).map_or(-1, |g| i32::from(g.0)))
    }
    fn stats_range(&mut self, unit: u64) -> f32 {
        read(|t| unit_view(t, unit).and_then(|u| u.stats()).map_or(0.0, |s| s.range()))
    }
    fn center_offset(&mut self, complex: u64, x: f32, y: f32) -> (f32, f32) {
        crate::units::cu_more::game::center_offset(complex, x, y)
    }
    fn valid_tile(&mut self, x: u32, y: u32) -> bool {
        crate::units::rec::MapSource::terrain(0).read(|m| m.terrain.is_valid_tile(x, y)).unwrap_or(false)
    }
    fn space_tile(&mut self, x: u32, y: u32) -> bool {
        crate::units::rec::MapSource::terrain(0).read(|m| m.terrain.is_space_tile(x, y)).unwrap_or(false)
    }

    fn shore_tile(&mut self, x: i32, y: i32) -> bool {
        crate::astar::world_view::cm().is_some_and(|r| r.tables().is_shore(crate::astar::hull::EeHullPoint { x, y }))
    }
    fn continent_of(&mut self, x: i32, y: i32, kind: i32) -> u16 {
        crate::astar::world_view::cm().map_or(0, |r| r.region_id(x, y, kind))
    }
    fn footprint_continent(&mut self, complex: u64, kind: i32) -> u16 {
        crate::astar::cm_unit::footprint_region(complex, kind)
    }
    fn in_same_area(&mut self, tiles: &[Tile], kind: i32) -> bool {
        let pts: Vec<crate::astar::hull::EeHullPoint> =
            tiles.iter().map(|t| crate::astar::hull::EeHullPoint { x: t[0], y: t[1] }).collect();
        let Some(r) = crate::astar::world_view::cm() else { return false };
        crate::astar::cm_queries::in_same_area(r, &pts, kind)
    }
    fn has_shore_tile(&mut self, tiles: &[Tile]) -> bool {
        let pts: Vec<crate::astar::hull::EeHullPoint> =
            tiles.iter().map(|t| crate::astar::hull::EeHullPoint { x: t[0], y: t[1] }).collect();
        let Some(r) = crate::astar::world_view::cm() else { return false };
        crate::astar::cm_queries::has_shore_tile(r, &pts)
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
    fn gate_ends(&mut self, gate: u64) -> [[f32; 3]; 2] {
        uu_world_ops::gate_ends(&mut Ops, gate)
    }
    fn set_launch_yaw(&mut self, unit: u64, yaw: f32) {
        with_unit_mut(unit, |u| u.complex.mLaunchYaw = yaw);
    }
}

/// `gContinentManager.CanGetTo(unit, x, y)` (the AI lane's C++: landing.rs).
pub(crate) fn can_get_to(unit: u64, x: i32, y: i32) -> bool {
    // SAFETY: a live unit
    crate::astar::cm_unit::can_get_to_unit(unit, x, y)
}

/// The continent manager's inline lookups (ee/EEAIContinentManager.h) over its record.
mod cm_lookup {
    use crate::astar::cm::EeAStarCmTable;
    use crate::astar::world_view::cm;

    /// `GetContinentID(x, y)`: 0 off the map
    pub fn continent_id(x: i32, y: i32) -> u16 {
        cm().map_or(0, |r| r.continent_id_at(x, y))
    }
    /// `GetContinentByID(id)` (0: none)
    pub fn continent_by_id(id: u16) -> u64 {
        cm().map_or(0, |r| {
            r.tables().tables[EeAStarCmTable::Continents as usize].get(id as usize).copied().unwrap_or(0)
        })
    }
    /// `AreAdjacent(row, column)`: `mTileFlags[row * mFlagsWidth + column]`
    pub fn adjacent(row: u16, column: u16) -> bool {
        let Some(r) = cm() else { return false };
        r.adjacent(row as usize, column as usize)
    }
}

/// The citizen class's `HasGatherPoint(unit, resource)` (its UCBD note: gather_spot.rs's accessibility test).
pub(crate) fn has_gather_point(unit: u64, resource: u64) -> bool {
    crate::units::ucn_noted::ee_units_ucn_has_gather_point(
        crate::units::host_fwd::class_of_kind(
            crate::units::rec::unit_class_handle(unit),
            crate::units::kinds::EE_CLASS_KIND_BASIC_CITIZEN,
        ),
        unit,
        resource,
    )
}

pub(super) struct Ops;

impl UuWorld for Game {
    fn line_of_sight(&mut self, complex: u64) -> f32 {
        // `GetLineOfSight()`: the stats' sight and the unit's own
        read(|t| {
            let u = unit_view(t, complex).expect("a live unit");
            let base: f32 = u.stats().map_or(0.0, |s| s.upgrade().fields.mLineOfSight);
            base + u.sight()
        })
    }
    fn units_near(&mut self, center: [f32; 3], radius: f32) -> Vec<u64> {
        crate::units::uu_ffi::units_near(center, radius)
    }
    fn gather_reach(&mut self, distance: f32, unit: u64, target: u64) -> bool {
        crate::combat::cg_query::cgq_in_gather_reach(distance, unit, target)
    }
    fn tile_unit(&mut self, tile: u64, unit: u64, add: bool) {
        uu_world_ops::tile_unit(&mut Ops, tile, unit, add);
    }
    fn clear_ambient(&mut self, unit: u64) {
        uu_world_ops::clear_ambient(&mut Ops, unit);
    }
    fn regions_footprint(&mut self, x: i32, y: i32, size: i32, complex: u64, add: bool) -> bool {
        crate::units::rec::edit_before_live_update(|world| {
            if let Some(regions) = world.map_mut().and_then(|map| map.unit_regions_mut()) {
                regions.footprint(x, y, size, complex, add);
            }
            add.then_some(())
        })
        .is_some()
    }
    fn step_aside(&mut self, complex: u64, player: u64, class: u64, x: i32, y: i32, force: bool) {
        uu_world_ops::step_aside(&mut Ops, complex, player, class, x, y, force);
    }
    fn group_len(&mut self, group: u64) -> i32 {
        group_read(group, |g| g.len() as i32)
    }
    fn group_unit(&mut self, group: u64, i: i32) -> u64 {
        group_read(group, |g| g.unit_handle(i as usize))
    }
    fn add_build_target(&mut self, unit: u64, piece: u64) {
        uu_world_ops::add_build_target(&mut Ops, unit, piece);
    }
    fn restart_idle(&mut self, unit: u64) {
        uu_world_ops::restart_idle(&mut Ops, unit);
    }
    fn can_produce(&mut self, player: u64, class: u64) -> bool {
        let tech = crate::units::uu_body::ClassSummary::lookup(class).technology;
        crate::units::player_kind::can_produce(player, (tech, 0x20, 1), true, 3, None)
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
        uu_world_ops::make_wall_piece(&mut Ops, class, player, x, y, corner, placement)
    }
    fn wall_rise(&mut self, wall: u64) -> f32 {
        uu_world_ops::wall_rise(&mut Ops, wall)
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
        let modifier = walls.then(crate::astar::modifier_obj::new_walls);
        let window = crate::astar::pm_entry::EePathWindow {
            top: bounds[1],
            left: bounds[0],
            bottom: bounds[3],
            right: bounds[2],
        };
        // SAFETY: a live unit, the live map, the modifier made here
        let path = {
            crate::astar::pm_entry::find_path(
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
    fn can_take(&mut self, _container: u64, _unit: u64, _kind: u32) {
        // The original CanTake query is pure and its result is discarded.
    }
    fn deposit_factor(&mut self) -> f32 {
        crate::units::host_fwd::game_variant_fields().mDepositFactor
    }
    fn last_resource(&mut self, unit: u64) -> u64 {
        crate::units::uu_cases::last_resource(unit)
    }
    fn distance_squared_to_unit(&mut self, complex: u64, other: u64) -> f32 {
        crate::units::unit_geom::distance_squared_to_unit_of(complex, other)
    }
    fn deposit_effect(&mut self, unit: u64) {
        use crate::units::host_fwd::{create_unit_effect, graphic_effect};
        create_unit_effect(
            unit,
            graphic_effect(crate::game_ids::EEGraphicEffectID::kGraphicEffectDisbandUnitEmitter as u32),
            true,
        );
    }
    fn add_resource(&mut self, container: u64, unit: u64, amount: i32, carried: i32, near: bool, bonus: f32) {
        crate::units::host_fwd::deposit_resource(container, unit, amount, carried, near, bonus);
    }
    fn statistic(&mut self, container: u64, series: i32, amount: i32) {
        crate::units::player_stats::series(crate::units::rec::unit_player_handle(container), series).raise(amount);
    }
    fn editor_transport_takes(&mut self, player: u64, unit_type: i32) -> bool {
        uu_world_ops::editor_transport_takes(&mut Ops, player, unit_type)
    }
    fn spacing_candidates(&mut self, x: i32, y: i32) -> Vec<u64> {
        with_regions(|regions| {
            super::uu_world::spacing_candidates([x, y], regions.size(), |rx, ry, units| {
                if let Some(region) = regions.region(rx as u32, ry as u32) {
                    units.extend_from_slice(region);
                }
            })
        })
        .expect("editor spacing requires a published region table")
    }
    fn clear_resource_amount(&mut self, unit: u64) {
        crate::units::cu_view::UnitEdit::ResourceAmount(0).apply(unit);
    }
}

/// Returns a fresh surrounding-tile list, including for recursive searches.
pub(crate) fn surrounding_tiles_of(class: u64, unit: u64, corners: i32) -> Vec<Tile> {
    let mut tiles = Vec::new();
    crate::units::ucn_noted::ee_units_ucn_surrounding_tiles(class, unit, &mut tiles, corners, false);
    tiles
}

/// The unprojected camera position for Doppler, or for a visible sound source.
/// A spectator still needs a valid tile. Do not borrow the world while projecting.
pub(crate) fn sound_camera(source: Option<[f32; 3]>) -> Option<[f32; 3]> {
    read(|t| {
        let w = t.view()?;
        if let Some(at) = source {
            let tile = w.map()?.tile(i64::from(at[0].floor() as i32 as u32), i64::from(at[1].floor() as i32 as u32))?;
            let player = w.current_player()?;
            if !player.sees_all() && tile.visibility(player.id() as usize) <= 1 {
                return None;
            }
        }
        let m = &w.rts().get().mTransformation.m;
        Some([m[0][3], m[1][3], m[2][3]])
    })
}

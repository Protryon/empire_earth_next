//! The game's random map whole (world lane, round 1): the generator state (`EERandomMapData`, the Default generator
//! PIMs' struct), the try (`EERandomMap`: its set-up, the generator's steps, the game's passes, the start location)
//! and the retries of `EERandomMap::CreateRandomMap` are one Rust object. The UI owns the immutable generator
//! list. Each generation attempt borrows its own game adapter and player slice.
//!
//! The state moved from the C++ struct field for field: the grids, the players, the teams, the lists a script builds,
//! the scalar block (`EeRmapScriptScalars`, the twin of the struct's block from `map_size`), the rings and the flat
//! area. A generator step sees what `Default.cpp`'s adapter handed it (a copy of the state as `Map`) and keeps what
//! the adapter copied back (the seeds, the team player count, the four grids, the players, the team positions, the
//! objects, the features, the clump circles and the player order); a game pass reads the state through the same
//! `EeRmapGameState` the C++ view built (the grids by their rows) and takes the advanced seeds back.
//!
//! Simulation input: the order of the C++ calls and of every random draw is the original's (RUST_PLAN 2.1).

#![allow(clippy::unnecessary_cast)] // `long` and `unsigned long` are 32-bit here, 64-bit on LP64

use crate::ids::ClassId;
use crate::game_ids::ResourceType;
use ee_base::plat_core::utf8;

use ee_base::math::types::Ge2DPoint;
use ee_base::random::URandom;

use crate::game_ids::TerrainType;
use crate::ids::{MapHandle, PlayerHandle, UnitHandle};
use crate::rmap::game::{
    grid_size, rings, EeRmapGameClass, EeRmapGameForest, EeRmapGameLists, EeRmapGamePlayer, EeRmapGameRadii,
    EeRmapGameRegion, EeRmapGameState, EeRmapGameTerrain, EeRmapGameTerrainInfo, EeRmapGameTile, EeRmapGameUnitName,
    EeRmapGameWall, Game, GameHost, HeightMesh, PaintScan, Rows, TileGrid, Tiles,
};
use crate::rmap::generator::{run_step, Step};
use crate::rmap::map::{
    Circle, Feature, Grid, Map, Object, Player, Rect, ResourceKind, ResourceSlot, Ring, Settings, SpacingRule, Team,
    URandomState,
};
use crate::rmap::math::Point;
use crate::rmap::rmv::{
    read_script, EeRmapScriptRegion, EeRmapScriptScalars, EeRmapScriptTerrain, EeRmapScriptWall, ScriptHost,
    ScriptTables,
};
use crate::rmap::views;
use crate::rmap_ids::EERMMapCharacteristic::{kRMMapMarsMap, kRMMapPlanetsMap};
use crate::units::rec::MapSource;
use crate::units::uu_note::Note;
use crate::units::uu_tiles::{self, Tile};

/// Preserve the last matching Space index across maps of this world.
fn resolve_space_terrain(world: &mut crate::World, terrains: &[(Vec<u8>, i32)]) -> i32 {
    if let Some((_, index)) = terrains.iter().rev().find(|(name, _)| name.eq_ignore_ascii_case(b"Space")) {
        world.rmap_space_terrain = *index;
    }
    world.rmap_space_terrain
}

/// The wall's mid-build animation.
const ANIMATION_WALL_BUILDING: i32 = 0xb;

/// `EERMForest`.
#[derive(Clone, Debug, Default)]
pub struct Forest {
    pub tree_types: Vec<u32>,
    pub id: i32,
    pub terrain_texture: i32,
}

/// `EERandomMapData`, the generator state, and the try's own members.
#[derive(Clone, Debug, Default)]
pub struct RandomMap {
    pub random: URandomState,
    pub random_integers: URandomState,
    pub kind_spacing: [[u32; 2]; 7],
    pub flat_tiles: Grid<u8>,
    pub heights: Grid<f32>,
    pub tiles: Grid<u32>,
    pub claimed_tiles: Grid<u8>,
    pub players: Vec<Player>,
    pub valid_tiles: Grid<u8>,
    /// `mUnitNames`: name, unit class, size
    pub unit_names: Vec<(Vec<u8>, i32, u32)>,
    /// Sparse database slots for terrain and footprint checks. Never keep
    /// a class address across the generator's game callbacks.
    classes: Vec<Option<views::Class>>,
    pub teams: Vec<Team>,
    pub objects: Vec<Object>,
    pub water_points: Vec<Point>,
    pub cliff_names: Vec<(Vec<u8>, i32)>,
    pub terrain_names: Vec<(Vec<u8>, i32)>,
    pub space_terrain: i32,
    tile_unit: f32,
    /// Port: "Age of AI" biome texture indices (found in `initialize_values`), -1 when absent.
    pub aoi_snow: i32,
    pub aoi_grass: i32,
    pub aoi_sand: i32,
    pub aoi_desert: i32,
    /// Port: "Age of AI" 9-biome texture indices (ice desert, tundra, taiga, steppe, grassland, woodland, desert, savanna, tropics)
    /// "Age of AI": each of the 9 biomes ground textures (several with shares, the first plain)
    pub aoi_biome_tex: Vec<Vec<i32>>,
    /// Port: this map is the mod's "Age of AI" type (the default generator's ambient units and walls are off)
    pub aoi: bool,
    /// Port: the "Age of AI" map options ([layout, rotation, land, climate, rivers])
    pub aoi_opts: [i32; 5],
    pub features: Vec<Feature>,
    pub walls: Vec<EeRmapScriptWall>,
    pub terrains: Vec<EeRmapScriptTerrain>,
    pub terrain_regions: Vec<EeRmapScriptRegion>,
    pub clump_circles: Vec<Vec<Circle>>,
    pub available_animals: Vec<u32>,
    pub forests: Vec<Forest>,
    pub tree_types: Vec<i32>,
    pub resource_kinds: Vec<ResourceKind>,
    pub resource_kind_ids: Vec<i32>,
    pub resource_slots: Vec<ResourceSlot>,
    pub spacing_rules: Vec<SpacingRule>,
    pub flat_area: Rect,
    pub ring: Ring,
    pub neutral_ring: Ring,
    pub moon_ring: Ring,
    /// the block from `map_size` to `mIsSpaceMap`
    pub sc: EeRmapScriptScalars,
    /// BuildPlayerOrder's order (the adapter's globals, reset by every script read)
    pub player_order: Vec<i32>,
    pub player_order_index: u32,
}

impl RandomMap {
    /// The generator's settings (the adapter's `FillSettings`).
    pub fn settings(&self) -> Settings {
        let m = &self.sc;
        let mut s = Settings {
            random_seed: self.random.0.seed,
            random_integers_seed: self.random_integers.0.seed,
            player_order_index: self.player_order_index,
            seed: m.seed as u32,
            maximum_x: m.maximum_x as u32,
            maximum_y: m.maximum_y as u32,
            grid_size: m.grid_size as u32,
            tile_count: m.tile_count as u32,
            map_characteristics: m.map_characteristics as u32,
            river_width: m.river_width as u32,
            num_team_players: m.num_team_players as u32,
            num_moons: m.num_moons as u32,
            num_inner_neutrals: m.num_inner_neutrals as u32,
            num_outer_neutrals: m.num_outer_neutrals as u32,
            moon_size: m.moon_size as u32,
            moon_resources: m.moon_resources as u32,
            num_terrain_bands: m.num_terrain_bands as u32,
            terrain_band_offset: m.terrain_band_offset as u32,
            max_loop_count: m.max_loop_count as u32,
            max_tree_loop_count: m.max_tree_loop_count as u32,
            max_clumps_per_forest: m.max_clumps_per_forest as u32,
            forests_per_player: m.forests_per_player as u32,
            inner_neutral_flat_clumps: m.inner_neutral_flat_clumps as u32,
            inner_neutral_land_clumps: m.inner_neutral_land_clumps as u32,
            outer_neutral_flat_clumps: m.outer_neutral_flat_clumps as u32,
            outer_neutral_land_clumps: m.outer_neutral_land_clumps as u32,
            player_flat_clumps: m.player_flat_clumps as u32,
            player_land_clumps: m.player_land_clumps as u32,
            resource_to_edge_distance: m.resource_to_edge_distance as u32,
            resource_to_water_distance: m.resource_to_water_distance as u32,
            max_iterations_clump_growth: m.max_iterations_clump_growth as i32,
            water_border: m.water_border as i32,
            max_int_elevation: m.max_int_elevation as i32,
            min_int_elevation: m.min_int_elevation as i32,
            shallows_width: m.shallows_width as i32,
            max_shallow_connections_per_player: m.max_shallow_connections_per_player as i32,
            outer_push_from_map_center: m.outer_push_from_map_center as i32,
            inner_push_from_map_center: m.inner_push_from_map_center as i32,
            minimum_start_position_to_map_edge: m.minimum_start_position_to_map_edge as i32,
            coastal_to_deeper_water_percentage: m.coastal_to_deeper_water_percentage,
            convergent_sample_size: m.convergent_sample_size,
            convergent_threshold: m.convergent_threshold,
            elevation_scale: m.elevation_scale,
            elevation_unit: m.elevation_unit,
            flat_elevation: m.flat_elevation,
            forest_chaos_level: m.forest_chaos_level,
            forest_free_radius: m.forest_free_radius,
            initial_elevation: m.initial_elevation,
            inner_neutral_flat_chaos: m.inner_neutral_flat_chaos,
            inner_neutral_land_chaos: m.inner_neutral_land_chaos,
            inner_neutral_percent_flat: m.inner_neutral_percent_flat,
            inner_neutral_percent_land: m.inner_neutral_percent_land,
            inner_neutral_tree_percentage: m.inner_neutral_tree_percentage,
            land_elevation_threshold: m.land_elevation_threshold,
            max_angle_between_team_members: m.max_angle_between_team_members,
            max_resource_elevation: m.max_resource_elevation,
            max_tree_elevation: m.max_tree_elevation,
            outer_neutral_flat_chaos: m.outer_neutral_flat_chaos,
            outer_neutral_land_chaos: m.outer_neutral_land_chaos,
            outer_neutral_percent_flat: m.outer_neutral_percent_flat,
            outer_neutral_percent_land: m.outer_neutral_percent_land,
            outer_neutral_tree_percentage: m.outer_neutral_tree_percentage,
            percent_land: m.percent_land,
            player_flat_chaos: m.player_flat_chaos,
            player_land_chaos: m.player_land_chaos,
            player_percent_flat: m.player_percent_flat,
            player_tree_percentage: m.player_tree_percentage,
            shallows_elevation: m.shallows_elevation,
            height_map_chaos: m.height_map_chaos,
            landfill_percentage: m.landfill_percentage,
            resource_seperation: m.resource_seperation,
            half_map_size: m.half_map_size,
            flat_area: self.flat_area,
            ring: self.ring,
            neutral_ring: self.neutral_ring,
            moon_ring: self.moon_ring,
            team_growth: m.team_growth as u8,
            generate_shallows: m.generate_shallows as u8,
            is_space_map: m.is_space_map as u8,
            ..Settings::default()
        };
        for i in 0..7 {
            s.resource_per_player[i] = m.resource_per_player[i] as i32;
            s.resource_per_neutral_land[i] = m.resource_per_neutral_land[i] as u32;
            s.kind_spacing[i] = [self.kind_spacing[i][0] as u32, self.kind_spacing[i][1] as u32];
        }
        s
    }

    /// One generator step: the state as the adapter's `Flatten` handed it, and back what its `Unflatten` kept.
    pub fn run_step(&mut self, step: Step) {
        let mut map = Map {
            s: self.settings(),
            random: self.random,
            random_integers: self.random_integers,
            flat_tiles: std::mem::take(&mut self.flat_tiles),
            heights: std::mem::take(&mut self.heights),
            tiles: std::mem::take(&mut self.tiles),
            claimed_tiles: std::mem::take(&mut self.claimed_tiles),
            valid_tiles: self.valid_tiles.clone(),
            players: std::mem::take(&mut self.players),
            teams: self.teams.clone(),
            objects: std::mem::take(&mut self.objects),
            water_points: self.water_points.clone(),
            features: std::mem::take(&mut self.features),
            clump_circles: std::mem::take(&mut self.clump_circles),
            tree_types: self.tree_types.clone(),
            resource_kinds: self.resource_kinds.clone(),
            resource_kind_ids: self.resource_kind_ids.clone(),
            resource_slots: self.resource_slots.clone(),
            spacing_rules: self.spacing_rules.clone(),
            player_order: std::mem::take(&mut self.player_order),
            aoi: self.aoi,
            aoi_opts: self.aoi_opts,
        };
        run_step(&mut map, step);
        self.random = map.random;
        self.random_integers = map.random_integers;
        self.sc.num_team_players = map.s.num_team_players as u32;
        self.flat_tiles = map.flat_tiles;
        self.claimed_tiles = map.claimed_tiles;
        self.heights = map.heights;
        self.tiles = map.tiles;
        self.players = map.players;
        for (team, out) in self.teams.iter_mut().zip(map.teams.iter()) {
            for (position, new) in team.positions.iter_mut().zip(out.positions.iter()) {
                *position = *new;
            }
        }
        self.objects = map.objects;
        self.features = map.features;
        self.clump_circles = map.clump_circles;
        self.player_order = map.player_order;
        self.player_order_index = map.s.player_order_index;
    }
}

/// Game operations for one generation attempt. No process-wide registration.
pub trait MapGame {
    fn paint_terrain(&self, tile: [i32; 2], texture: i32, sim_world: &mut crate::World);
    fn terrain(&self, texture: i32) -> Option<EeRmapGameTerrainInfo>;
    fn terrain_unit_class(&self, texture: i32, index: u32) -> i32;
    fn max_starting_citizens(&self, player: Option<PlayerHandle>, sim_world: &crate::World) -> i32;
    fn enemies(&self, player: Option<PlayerHandle>, other: Option<PlayerHandle>, sim_world: &crate::World) -> bool;
    /// Supply the same bytes for repeated requests during a map generation.
    fn script(&self, name: &[u8]) -> Option<Vec<u8>>;
}

#[derive(Clone, Copy)]
pub struct World<'a> {
    pub owner: &'a dyn crate::world::game_hooks::GameWorld,
    pub game: &'a dyn MapGame,
    pub players: &'a [Option<PlayerHandle>],
    /// The map the generator fills; `None` in tests without one.
    pub map: Option<MapHandle>,
}

impl World<'_> {
    /// The generated map, also while the editor shows another one.
    fn source(&self) -> MapSource {
        MapSource::Installed(self.map)
    }

    fn complete_building(&self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        #[cfg(not(test))]
        crate::units::cu_body::game::complete_building(self.owner, unit, false, sim_world);
        #[cfg(test)]
        unreachable!("no live buildings in map tests: {unit:?}");
    }

    fn player(&self, index: u32) -> Option<PlayerHandle> {
        self.players[index as usize]
    }
}

/// The game passes' host over the world, the water points kept in Rust.
struct PassHost<'a> {
    world: World<'a>,
    classes: &'a [Option<views::Class>],
    water_points: &'a mut Vec<Point>,
}

/// Pure generation passes borrow only the selected map, including when the
/// editor has temporarily installed a different map for test play.
struct TilePass<'a> {
    map: Option<&'a crate::world::Map>,
    water_points: &'a mut Vec<Point>,
    /// The World whose capture notes the wall lines.
    noted: &'a crate::World,
}

use crate::units::uc_create::ClassProfile;

impl Tiles for crate::world::Map {
    fn tile(&self, x: u32, y: u32, _sim_world: &crate::World) -> Option<EeRmapGameTile> {
        views::tile(self, x.into(), y.into())
    }
}

impl Tiles for TilePass<'_> {
    fn tile(&self, x: u32, y: u32, sim_world: &crate::World) -> Option<EeRmapGameTile> {
        Tiles::tile(self.map?, x, y, sim_world)
    }
}

impl TileGrid for TilePass<'_> {
    fn push_water_point(&mut self, point: Point) {
        self.water_points.push(point);
    }
    fn wall_tiles(&mut self, start: Point, end: Point, out: &mut Vec<(i32, i32)>) {
        *out = wall_line_tiles(self.noted, start, end).iter().map(|t| (t[0], t[1])).collect();
    }
}

struct Surface<'a> {
    map: &'a mut crate::world::Map,
    active: bool,
}

impl<'a> Surface<'a> {
    fn installed(world: &'a mut crate::World, installed: Option<MapHandle>) -> Option<Self> {
        let active = world.map().is_some_and(|map| map.key() == installed);
        Some(Self { map: world.map_by_handle_mut(installed)?, active })
    }
}

/// Each pause leaves the terrain available to the game's paint operation.
/// An editor callback can switch the active map before the next vertex.
pub struct HeightScan<'a> {
    pass: super::game::HeightPass<'a>,
    next: [u32; 2],
    installed: Option<MapHandle>,
}

impl HeightScan<'_> {
    pub fn advance(&mut self, world: &mut crate::World) -> Option<([i32; 2], i32)> {
        self.pass.apply_heights(&mut Surface::installed(world, self.installed)?, &mut self.next)
    }
}

pub struct StartPoint {
    installed: Option<MapHandle>,
    position: Option<[f32; 2]>,
    characteristics: Option<u32>,
}

impl StartPoint {
    pub fn publish(self, world: &mut crate::World) -> [f32; 3] {
        if let Some(flags) = self.characteristics {
            if let Some(active) = world.map_mut() {
                active.fields.map_characteristics = flags;
            }
        }
        views::start_location(world.map_by_handle(self.installed), self.position)
    }
}

impl HeightMesh for Surface<'_> {
    fn mesh_z(&mut self, x: u32, y: u32) -> f32 {
        self.map.terrain.z(x, y)
    }
    fn mesh_set_z(&mut self, x: u32, y: u32, z: f32) {
        self.map.terrain.set_z(x, y, z);
    }
    fn mesh_valid_point(&mut self, x: u32, y: u32) -> bool {
        self.map.terrain.is_valid_point(x, y)
    }
    fn mesh_valid_tile(&mut self, x: u32, y: u32) -> bool {
        self.map.terrain.is_valid_tile(x, y)
    }
    fn mesh_set_water_color_set(&mut self, x: u32, y: u32) {
        self.map.terrain.set_water_color_set(x, y);
    }
    fn mesh_vertex_normal(&mut self, x: u32, y: u32) {
        self.map.terrain.compute_vertex_normal(x, y);
    }
    fn mesh_set_is_water(&mut self, x: u32, y: u32, water: bool) {
        self.map.terrain.set_is_water(x, y, water);
    }
    fn mesh_shorelines(&mut self, x: u32, y: u32) {
        self.map.terrain.compute_shorelines(x, y);
    }
    fn set_tile_height(&mut self, x: u32, y: u32, height: f32) {
        if self.active {
            if let Some(tile) = self.map.tile_mut(x.into(), y.into()) {
                tile.set_height(height);
            }
        }
    }
}

impl PassHost<'_> {
    fn terrain_pass<R>(&mut self, mut pass: impl FnMut(&mut TilePass<'_>) -> R, sim_world: &crate::World) -> R {
        let mut run = |map: Option<&crate::world::Map>| {
            pass(&mut TilePass { map, water_points: self.water_points, noted: sim_world })
        };
        self.world.source().read(self.world.owner, |_, map| run(Some(map)), sim_world).unwrap_or_else(|| run(None))
    }
}

impl Tiles for PassHost<'_> {
    fn tile(&self, x: u32, y: u32, sim_world: &crate::World) -> Option<EeRmapGameTile> {
        self.world.source().read(self.world.owner, |_, map| Tiles::tile(map, x, y, sim_world), sim_world).flatten()
    }
}

impl GameHost for PassHost<'_> {
    fn interior_tile(&mut self, x: i32, y: i32, sim_world: &crate::World) -> Option<EeRmapGameTile> {
        self.world
            .source()
            .read(
                self.world.owner,
                |_, map| {
                    let tile = Tiles::tile(map, x as u32, y as u32, sim_world)?;
                    (!crate::terrain::ground::is_edge_tile(&map.rts, x, y)).then_some(tile)
                },
                sim_world,
            )
            .flatten()
    }
    fn next_texture(&mut self, game: &Game, scan: &mut PaintScan, sim_world: &crate::World) -> Option<([u32; 2], i32)> {
        self.world
            .source()
            .read(
                self.world.owner,
                |_, map| scan.next_texture(game, map, |x, y| map.terrain.z(x, y), sim_world),
                sim_world,
            )
            .flatten()
    }
    fn paint_terrain(&mut self, x: i32, y: i32, texture: i32, sim_world: &mut crate::World) {
        self.world.game.paint_terrain([x, y], texture, sim_world)
    }
    fn terrain(&mut self, texture: i32) -> Option<EeRmapGameTerrainInfo> {
        self.world.game.terrain(texture)
    }
    fn terrain_unit_class(&mut self, texture: i32, index: u32) -> i32 {
        self.world.game.terrain_unit_class(texture, index)
    }
    fn unit_class_count(&mut self) -> u32 {
        self.classes.len() as u32
    }
    fn unit_class(&mut self, class: u32) -> Option<EeRmapGameClass> {
        self.classes.get(class as usize)?.as_ref().map(|c| c.placement)
    }
    fn class_allows_terrain(&mut self, class: u32, terrain_type: TerrainType) -> bool {
        self.classes
            .get(class as usize)
            .and_then(Option::as_ref)
            .and_then(|c| c.terrain_types.get(terrain_type.index()).copied())
            .unwrap_or(false)
    }
    fn max_starting_citizens(&mut self, player: u32, sim_world: &crate::World) -> i32 {
        self.world.game.max_starting_citizens(self.world.player(player), sim_world)
    }
    fn create_unit_at_point(
        &mut self,
        owner: u32,
        class: u32,
        x: f32,
        y: f32,
        heading: f32,
        sim_world: &mut crate::World,
    ) -> Option<ResourceType> {
        let u = create_unit(
            self.world,
            PlacementClass::Slot(ClassId::from_record(class as i32)),
            self.world.player(owner),
            Site::Point(x, y),
            heading,
            sim_world,
        );
        let complex = u.complex;
        if complex.is_some() {
            self.world.complete_building(complex, sim_world);
            // SetBuilt marks every part paid after completion callbacks,
            // including units already built when they were placed.
            return None;
        }
        let resource = u.resource_type;
        (ResourceType::STOCKED.contains(&resource) && u.resource_amount > 0).then_some(resource)
    }
    fn create_unit_at_tile(
        &mut self,
        owner: u32,
        class: u32,
        x: i32,
        y: i32,
        heading: f32,
        sim_world: &mut crate::World,
    ) {
        create_unit(
            self.world,
            PlacementClass::Slot(ClassId::from_record(class as i32)),
            self.world.player(owner),
            Site::Tile(x, y),
            heading,
            sim_world,
        );
    }
    fn place_wall(&mut self, class: u32, start: Point, end: Point, player: u32, sim_world: &mut crate::World) {
        let player = self.world.player(player);
        let world = self.world;
        let mut line = WallLine { tiles: wall_line_tiles(sim_world, start, end), ..Default::default() };
        // Each building can change both occupancy and the class of the next piece.
        let source = world.source();
        while let Some(([x, y], corner, profile)) =
            source.read(world.owner, |w, map| line.next_piece(w, map, player, class), sim_world).flatten()
        {
            let unit =
                create_unit(world, PlacementClass::Wall(profile), player, Site::Tile(x, y), 3.1415927, sim_world);
            world.complete_building(unit.complex, sim_world);
            line.placed.push([x, y]);
            // Completion can reshape the tile, so sample its slope afterwards.
            shape_wall(world.owner, unit.complex, world.map, ([x, y], corner), sim_world);
        }
        make_wall_junctions(world.owner, &line.existing, &line.placed, player, world.map, sim_world);
    }
}

/// A wall already selected its class alongside the occupancy query.
enum PlacementClass {
    /// `None` for a number of a map's data that names no class
    Slot(Option<ClassId>),
    Wall(ClassProfile),
}

enum Site {
    Point(f32, f32),
    Tile(i32, i32),
}

impl Site {
    /// Match the map host's unsigned tile conversion before centering.
    /// Its rounded float cast saturates before the wrapping correction.
    fn coordinates(self) -> ([f32; 3], [i64; 2]) {
        match self {
            Self::Point(x, y) => {
                let tile = |v: f32| {
                    let r = ee_base::math::um::rint(v) as u32;
                    i64::from(if r as f32 > v { r.wrapping_sub(1) } else { r } as i32)
                };
                ([x, y, 0.0], [tile(x), tile(y)])
            }
            Self::Tile(x, y) => ([(x as u32 as f32) + 0.5, (y as u32 as f32) + 0.5, 0.0], [i64::from(x), i64::from(y)]),
        }
    }
}

#[cfg(not(test))]
fn create_unit(
    world: World,
    class: PlacementClass,
    player: Option<PlayerHandle>,
    site: Site,
    heading: f32,
    sim_world: &mut crate::World,
) -> views::Placement {
    use crate::units::{
        uc_body::{game::Game, UcHost},
        uc_create,
    };
    let mut game = Game::for_owner(world.owner);
    let selected = match class {
        PlacementClass::Slot(slot) => {
            slot.map_or_else(Default::default, |class| game.class_by_type(class, sim_world))
        }
        PlacementClass::Wall(kind) => (kind.handle, kind),
    };
    let (point, tile) = site.coordinates();
    let unit = uc_create::place_pending_unit(&mut game, selected, player, point, tile, world.map, heading, sim_world);
    crate::units::cu_fwd_view::release_and_read_in(world.owner, unit, views::Placement::read, sim_world)
        .unwrap_or_default()
}

#[cfg(test)]
fn create_unit(
    _: World,
    class: PlacementClass,
    _: Option<PlayerHandle>,
    _: Site,
    _: f32,
    _sim_world: &mut crate::World,
) -> views::Placement {
    let key = match class {
        PlacementClass::Slot(slot) => slot.map_or(u64::MAX, |class| class.raw().into()),
        PlacementClass::Wall(profile) => crate::ids::UnitClassHandle::opt_u64(profile.handle),
    };
    unreachable!("unit placement for class {key} requires the live simulation")
}

/// A wall line's tiles (`EERMWallLineTiles`): a point every tile along the line, truncated to tiles, the diagonal
/// corners dropped (a line only), then the repeats (the unit utilities' notes 15 and 46, as `ee_units_uu_drop_tiles`
/// wrote them).
pub fn wall_line_tiles(world: &crate::World, start: Point, end: Point) -> Vec<Tile> {
    let mut tiles: Vec<Tile> = Vec::new();
    if start != end {
        // GE2DPoint::InterpolateTo forwards to ee_base's (not the generator's copy in rmap::math)
        let (from, to) = (Ge2DPoint::new(start.x, start.y), Ge2DPoint::new(end.x, end.y));
        from.interpolate_to(to, 1.0, |p| tiles.push([p.x as i32, p.y as i32]));
        let corners = Note::begin(world, 15);
        corners.t(&tiles);
        uu_tiles::drop_diagonal_corners(&mut tiles);
        corners.t(&tiles);
    } else {
        tiles.push([start.x as i32, start.y as i32]);
    }
    let repeats = Note::begin(world, 46);
    repeats.t(&tiles);
    uu_tiles::drop_repeated_tiles(&mut tiles);
    repeats.t(&tiles);
    tiles
}

/// Filter and choose pieces once, then scan until the next creation.
#[derive(Default)]
struct WallLine {
    tiles: Vec<Tile>,
    corners: Vec<i32>,
    next: usize,
    existing: Vec<UnitHandle>,
    placed: Vec<Tile>,
}

impl WallLine {
    fn next_piece(
        &mut self,
        world: &crate::World,
        installed: &crate::world::Map,
        player: Option<PlayerHandle>,
        class: u32,
    ) -> Option<(Tile, i32, ClassProfile)> {
        if self.next == 0 {
            self.tiles.retain(|&[x, y]| {
                installed.tile(x.into(), y.into()).is_some_and(|tile| tile.terrain_type() != TerrainType::CLIFF)
                    && !crate::terrain::ground::is_edge_tile(&installed.rts, x, y)
            });
            self.corners = crate::units::uu::pick_wall_pieces_in(world, installed.key(), &self.tiles);
        }
        while let Some(&[x, y]) = self.tiles.get(self.next) {
            let corner = self.corners[self.next];
            self.next += 1;
            let Some((terrain, occupied)) = views::wall_site(world, installed, x.into(), y.into()) else { continue };
            if let Some(u) = occupied {
                if u.player == player
                    && u.ai_kind == crate::unit_ids::AiKind::FORTIFICATION
                    && u.animation != ANIMATION_WALL_BUILDING
                {
                    self.existing.extend(u.complex);
                }
            } else if !terrain.is_water() {
                let profile = crate::units::rec::ClassRef::at(class as usize)
                    .and_then(|key| ClassProfile::in_world(world, key))
                    .unwrap_or_default();
                return Some(([x, y], corner, profile));
            }
        }
        None
    }
}

/// Junctions and wall shaping, including the note 76 capture, run after the map borrow.
#[cfg(not(test))]
mod walls {
    use crate::ids::{MapHandle, PlayerHandle, UnitHandle};
    use crate::units::uu;
    use crate::units::uu_host::Session;
    use crate::units::uu_tiles::Tile;

    pub fn make_wall_junctions(
        owner: &dyn crate::world::game_hooks::GameWorld,
        units: &[UnitHandle],
        placed: &[Tile],
        player: Option<PlayerHandle>,
        map: Option<MapHandle>,
        sim_world: &mut crate::World,
    ) {
        uu::make_wall_junctions(&mut Session(owner), units, placed, player, map, sim_world)
    }
    pub fn shape_wall(
        owner: &dyn crate::world::game_hooks::GameWorld,
        complex: Option<UnitHandle>,
        map: Option<MapHandle>,
        piece: (Tile, i32),
        sim_world: &mut crate::World,
    ) {
        crate::units::uu_ffi::shape_wall_in(owner, complex, map, piece, sim_world);
    }
}

/// The tests run no C++.
#[cfg(test)]
mod walls {
    use crate::ids::{MapHandle, PlayerHandle, UnitHandle};
    use crate::units::uu_tiles::Tile;

    pub fn make_wall_junctions(
        _: &dyn crate::world::game_hooks::GameWorld,
        _: &[UnitHandle],
        _: &[Tile],
        _: Option<PlayerHandle>,
        _: Option<MapHandle>,
        _sim_world: &mut crate::World,
    ) {
        panic!("no C++ in the tests (make_wall_junctions)")
    }
    pub fn shape_wall(
        _: &dyn crate::world::game_hooks::GameWorld,
        _: Option<UnitHandle>,
        _: Option<MapHandle>,
        _: (Tile, i32),
        _sim_world: &mut crate::World,
    ) {
        panic!("no C++ in the tests (shape_wall)")
    }
}
use walls::{make_wall_junctions, shape_wall};

/// Scripts are host inputs. Random draws always use the map's own streams.
struct ReadHost<'a> {
    script: &'a dyn Fn(&[u8]) -> Option<Vec<u8>>,
    random: &'a mut URandom,
    random_integers: &'a mut URandom,
}

impl ScriptHost for ReadHost<'_> {
    fn read(&mut self, name: &[u8]) -> Option<Vec<u8>> {
        (self.script)(name)
    }
    fn draw_long(&mut self, minimum: i32, maximum: i32) -> i32 {
        self.random_integers.generate_int(minimum, maximum)
    }
    fn draw_float(&mut self, minimum: f32, maximum: f32) -> f32 {
        self.random.generate_range(minimum, maximum)
    }
}

/// Script loading can change grid settings, but the installed terrain
/// keeps its shape. Retain only its row bounds while reading the script.
#[derive(Default)]
pub struct GridLayout {
    dimensions: crate::app::map::EeAppMapDims,
    rows: Vec<(u32, u32)>,
}

impl GridLayout {
    pub fn height(&self) -> u32 {
        self.dimensions.l195610 as u32
    }

    fn capture(map: &crate::world::Map) -> Self {
        let rows = map.terrain.point_rows().iter().map(|row| (row.start, row.count)).collect();
        Self { dimensions: views::dimensions(map), rows }
    }

    fn valid_points(&self, n: u32) -> (Grid<u8>, u32) {
        let mut points = Grid::new(n, 0);
        let mut total = 0;
        for (y, &(start, count)) in self.rows.iter().take(n as usize).enumerate() {
            for x in start..start.saturating_add(count).min(n) {
                points.set(x, y as u32, 1);
                total += 1;
            }
        }
        (points, total)
    }
}

impl RandomMap {
    /// `InitializeValues`: the seeds, the map dimensions and size class, the players, the start epoch, and the unit,
    /// terrain and cliff names (spaces removed) the scripts refer to.
    pub fn initialize_values(
        &mut self,
        grid: &GridLayout,
        seed: u32,
        slots: usize,
        start_epoch: i32,
        script_size: i32,
    ) {
        self.sc.seed = seed as u32;
        self.random.0.seed = seed;
        self.random_integers.0.seed = seed;
        let dimensions = &grid.dimensions;
        let height = i64::from(dimensions.l195610);
        self.sc.maximum_y = (height << 1) as u32;
        self.sc.maximum_x = (i64::from(dimensions.l195614) << 1) as u32;
        self.sc.tile_count = crate::app::map::tile_count(dimensions);
        self.clump_circles.clear();
        self.sc.player_count = (slots as i32).wrapping_sub(1);
        self.sc.start_epoch = start_epoch;
        self.sc.map_size = script_size;
        self.features.clear();
    }

    pub fn bind(&mut self, world: &mut crate::World, installed: Option<MapHandle>) -> GridLayout {
        self.bind_script_tables(world);
        let Some(map) = world.map_by_handle(installed) else {
            self.tile_unit = 0.;
            return GridLayout::default();
        };
        self.tile_unit = map.rts.f1955f4;
        GridLayout::capture(map)
    }

    fn setup_textures(&mut self) {
        // Port: "Age of AI" biome texture indices (found by name, case-insensitive substring)
        let find = |needle: &[u8]| -> i32 {
            self.terrain_names
                .iter()
                .find(|(n, _)| n.windows(needle.len()).any(|w| w.eq_ignore_ascii_case(needle)))
                .map(|(_, t)| *t)
                .unwrap_or(-1)
        };
        self.aoi_snow = find(b"Snow");
        self.aoi_grass = find(b"Grass");
        self.aoi_sand = find(b"Sand");
        self.aoi_desert = find(b"Desert");
        // the list of a biome's ground textures that exist (the first plain), deduped, falling back to `fallback`
        let list = |names: &[&[u8]], fallback: i32| -> Vec<i32> {
            let mut out = Vec::new();
            for name in names {
                let texture = find(name);
                if texture >= 0 && !out.contains(&texture) {
                    out.push(texture);
                }
            }
            if out.is_empty() {
                out.push(fallback);
            }
            out
        };
        // 9 biomes: (ice desert, tundra, taiga, steppe, grassland, woodland, desert, savanna, tropics), each with
        // several ground textures per upstream's shares (mapgen.c's k_mg_biome.land)
        self.aoi_biome_tex = vec![
            list(&[b"Snow", b"Ice", b"Snow-DirtPatches"], self.aoi_snow),
            list(&[b"Snow", b"Snow-GrassPatches", b"Snow-Tufts"], self.aoi_snow),
            list(&[b"Snow-Tufts", b"Snow", b"Snow-GrassPatches"], self.aoi_snow),
            list(&[b"Grass-Sparse", b"Grass", b"Grass-Patches", b"Grass-Tufts"], self.aoi_grass),
            list(&[b"Grass", b"Grass-Tufts", b"Grass-Tall", b"Grass-Patches"], self.aoi_grass),
            list(&[b"Grass", b"Grass-Tall", b"Grass-Tufts", b"Grass-Overgrown"], self.aoi_grass),
            list(&[b"Sand-Fine", b"Sand-Medium", b"Desert", b"Sand-Cracked"], self.aoi_desert),
            list(&[b"Grass-Patches", b"Grass-Sparse", b"Sand-Medium"], self.aoi_sand),
            list(&[b"Grass-Overgrown", b"Grass-Tall", b"Grass", b"Grass-Tufts"], self.aoi_grass),
        ];
    }

    fn bind_script_tables(&mut self, world: &mut crate::World) {
        self.classes = views::classes(world.unit_classes(), &mut self.unit_names);
        self.space_terrain = resolve_space_terrain(world, &self.terrain_names);
    }

    /// The Default generator's `SetRandomMapValues`: resets the player order, then reads the script into the map (the
    /// defaults, the script, the rescaled elevations, the flat area, the forests' tree types).
    pub fn set_random_map_values(&mut self, script: &[u8], read: impl Fn(&[u8]) -> Option<Vec<u8>>) {
        self.player_order.clear();
        self.player_order_index = 0;
        let tables = ScriptTables {
            units: self.unit_names.iter().map(|(n, _, size)| (n.clone(), *size)).collect(),
            terrains: self.terrain_names.clone(),
            cliffs: self.cliff_names.clone(),
        };
        let mut host =
            ReadHost { script: &read, random: &mut self.random.0, random_integers: &mut self.random_integers.0 };
        let lists = read_script(&mut host, &tables, &mut self.sc, &mut self.kind_spacing, script);
        self.flat_area.top = lists.flat_area[0];
        self.flat_area.left = lists.flat_area[1];
        self.flat_area.bottom = lists.flat_area[2];
        self.flat_area.right = lists.flat_area[3];
        self.features = lists
            .features
            .iter()
            .map(|f| Feature {
                angle: f.angle,
                position: Point::new(f.x, f.y),
                unit_type: f.unit_type as i32,
                index: f.index as i32,
                is_world_unit: f.is_world_unit as u8,
                in_ring: f.in_ring as u8,
                is_herd: f.is_herd as u8,
            })
            .collect();
        self.walls = lists.walls;
        self.terrains = lists.terrains;
        self.terrain_regions = lists.regions;
        self.available_animals = lists.animals;
        self.tree_types = lists.tree_types.iter().map(|&t| t as i32).collect();
        self.resource_kinds = lists
            .kinds
            .iter()
            .map(|k| ResourceKind {
                minimum: k.minimum as i32,
                maximum: k.maximum as i32,
                id: k.id as i32,
                unit_type: k.unit_type as i32,
                area: k.area as u32,
            })
            .collect();
        self.resource_kind_ids = lists.kind_ids.iter().map(|&k| k as i32).collect();
        self.resource_slots = lists
            .slots
            .iter()
            .map(|s| ResourceSlot { id: s.id as i32, per_player: s.per_player as u8, random_kind: s.random_kind as u8 })
            .collect();
        self.spacing_rules = lists
            .rules
            .iter()
            .map(|r| SpacingRule { kind: r.kind as i32, minimum: r.minimum as i32, maximum: r.maximum as i32 })
            .collect();
        self.forests = lists
            .forests
            .iter()
            .map(|f| Forest {
                tree_types: lists.forest_trees[f.first as usize..(f.first + f.count) as usize].to_vec(),
                id: f.id,
                terrain_texture: f.terrain_texture,
            })
            .collect();
    }

    /// `CreateGrids`: the grids at the power of two above the map (64 to 1024), at the initial elevation, and the
    /// player, neutral and moon rings.
    fn create_grids(&mut self, layout: GridLayout) -> u32 {
        let dimensions = layout.dimensions;
        let (height, width, size) = (dimensions.l195610, dimensions.l195614, dimensions.size);
        self.sc.grid_size = grid_size(height as u32, width as u32, self.sc.grid_size as u32) as u32;
        let n = (self.sc.grid_size as u32).wrapping_add(1);
        self.claimed_tiles = Grid::new(n, 0);
        self.tiles = Grid::new(n, 0);
        self.heights = Grid::new(n, self.sc.initial_elevation);
        self.flat_tiles = Grid::new(n, 0);
        let (valid_tiles, count) = layout.valid_points(n);
        self.valid_tiles = valid_tiles;
        let radii = EeRmapGameRadii {
            player_inner: self.sc.player_inner_radius,
            player_outer: self.sc.player_outer_radius,
            neutral_inner: self.sc.neutral_inner_radius,
            neutral_outer: self.sc.neutral_outer_radius,
        };
        let r = rings(self.flat_area, size as i32, radii);
        self.sc.half_map_size = r.half_map_size;
        self.ring = r.ring;
        self.neutral_ring = r.neutral_ring;
        self.moon_ring = r.moon_ring;
        count
    }

    /// `CreateTeams`: each player not yet placed starts a team with the later players it is not at war with.
    pub fn create_teams(&mut self, world: World, sim_world: &crate::World) {
        self.teams.clear();
        let count = world.players.len() as u32;
        let mut assigned = vec![false; count as usize];
        for i in 1..count {
            if assigned[i as usize] {
                continue;
            }
            let mut team = Team { players: vec![i as i32], positions: vec![Point::default()] };
            assigned[i as usize] = true;
            for j in i + 1..count {
                if assigned[j as usize] {
                    continue;
                }
                if !world.game.enemies(world.player(i), world.player(j), sim_world) {
                    team.players.push(j as i32);
                    team.positions.push(Point::default());
                    assigned[j as usize] = true;
                }
            }
            self.teams.push(team);
        }
    }

    /// `SetUp`: the state from the game, the script's values, then the grids, the valid map and the teams.
    pub fn set_up(&mut self, game: &dyn MapGame, script: &[u8], grid: GridLayout, options: Option<&[u8]>) -> u32 {
        self.setup_textures();
        // Port: "Age of AI" (Grille's mapgen) has no .rmv of its own: it borrows the Default generator's script
        // for the settings (Continental) and shapes its own map inside the pipeline (land at `PlayerLandWater`,
        // rivers after `SmoothHeights`, biomes after `PaintTiles`).
        self.aoi = script == b"Age of AI";
        self.aoi_opts = if self.aoi { crate::rmap::game::Game::aoi_options(options) } else { [0, -1, 1, 1, 1] };
        let effective = if self.aoi { b"Continental" } else { script };
        self.set_random_map_values(effective, |name| game.script(name));
        self.create_grids(grid)
    }

    /// The state as the game passes read it (`EERMGameView`), with the buffers it points into.
    fn pass<R>(&mut self, world: World, pass: impl FnOnce(&mut Game, &mut PassHost) -> R) -> R {
        let players: Vec<EeRmapGamePlayer> = self
            .players
            .iter()
            .map(|p| EeRmapGamePlayer { position: p.position, index: p.index, is_neutral: p.is_neutral as u8 })
            .collect();
        let walls: Vec<EeRmapGameWall> = self
            .walls
            .iter()
            .map(|w| EeRmapGameWall {
                start_x: w.start_x as i32,
                start_y: w.start_y as i32,
                end_x: w.end_x as i32,
                end_y: w.end_y as i32,
                unit_type: w.unit_type as i32,
            })
            .collect();
        let unit_names: Vec<EeRmapGameUnitName> = self
            .unit_names
            .iter()
            .map(|(_, class, size)| EeRmapGameUnitName { unit_class: *class, size: *size })
            .collect();
        let terrains: Vec<EeRmapGameTerrain> = self
            .terrains
            .iter()
            .map(|t| EeRmapGameTerrain { textures: std::array::from_fn(|e| t.textures[e] as i32) })
            .collect();
        let regions: Vec<EeRmapGameRegion> = self
            .terrain_regions
            .iter()
            .map(|r| EeRmapGameRegion { from: r.from as i32, to: r.to as i32, terrain: r.terrain as u32 })
            .collect();
        let mut forest_tree_types: Vec<u32> = Vec::new();
        let forests: Vec<EeRmapGameForest> = self
            .forests
            .iter()
            .map(|f| {
                let r = EeRmapGameForest {
                    tree_types_start: forest_tree_types.len() as u32,
                    tree_types_len: f.tree_types.len() as u32,
                    terrain_texture: f.terrain_texture as i32,
                };
                forest_tree_types.extend(f.tree_types.iter().map(|&t| t as u32));
                r
            })
            .collect();
        let animals: Vec<u32> = self.available_animals.iter().map(|&a| a as u32).collect();
        let m = &self.sc;
        let state = EeRmapGameState {
            grid_size: m.grid_size as u32,
            maximum_y: m.maximum_y as u32,
            map_characteristics: m.map_characteristics as u32,
            is_space_map: m.is_space_map as u8,
            half_map_size: m.half_map_size,
            water_border: m.water_border as i32,
            ring_center: self.ring.center,
            flat_area: self.flat_area,
            min_int_elevation: m.min_int_elevation as i32,
            max_int_elevation: m.max_int_elevation as i32,
            height_map_smoothness: m.height_map_smoothness,
            terrain_chaos: m.terrain_chaos,
            seed: m.seed as u32,
            num_terrain_bands: m.num_terrain_bands as u32,
            terrain_band_offset: m.terrain_band_offset as u32,
            max_loop_count: m.max_loop_count as u32,
            tile_unit: self.tile_unit,
            space_terrain: self.space_terrain,
            random_seed: self.random.0.seed,
            random_integers_seed: self.random_integers.0.seed,
            resource_terrain_texture: std::array::from_fn(|i| m.resource_terrain_texture[i] as i32),
            aoi: self.aoi as u8,
        };
        let lists = EeRmapGameLists {
            players: &players,
            features: &self.features,
            walls: &walls,
            unit_names: &unit_names,
            terrains: &terrains,
            terrain_regions: &regions,
            objects: &self.objects,
            forests: &forests,
            forest_tree_types: &forest_tree_types,
            available_animals: &animals,
        };
        let mut host = PassHost { world, classes: &self.classes, water_points: &mut self.water_points };
        let (result, seeds) = {
            let mut game = Game::new(
                &state,
                Rows::from_grid(&mut self.heights),
                Rows::from_grid(&mut self.tiles),
                Rows::from_grid(&mut self.claimed_tiles),
                Rows::from_grid(&mut self.valid_tiles),
                lists,
            );
            let result = pass(&mut game, &mut host);
            (result, (game.random.seed, game.random_integers.seed))
        };
        self.random.0.seed = seeds.0;
        self.random_integers.0.seed = seeds.1;
        result
    }

    /// `EERMArePlayersConnected`: every start dry, non-space land and no two players too close.
    pub fn players_connected(&mut self, world: World, sim_world: &crate::World) -> bool {
        let seeds = (self.random.0.seed, self.random_integers.0.seed);
        let connected =
            self.pass(world, |g, host| host.terrain_pass(|grid| g.players_connected(grid, sim_world), sim_world));
        // (the C++ read a view of its own and kept its seeds)
        self.random.0.seed = seeds.0;
        self.random_integers.0.seed = seeds.1;
        connected
    }

    pub fn begin_terrain(&mut self) -> bool {
        if self.sc.map_characteristics as u32 & kRMMapPlanetsMap as u32 != 0 {
            let last = self.terrain_regions[self.terrain_regions.len() - 1].to as i32;
            self.sc.num_terrain_bands = (last.wrapping_add(1) as u32 as u32) / 100;
            self.sc.terrain_band_offset =
                self.random_integers.generate_int(0, self.sc.num_terrain_bands as u32 as i32) as u32 as u32;
        }
        self.sc.map_characteristics as u32 & kRMMapMarsMap as u32 != 0
    }

    pub fn shape_water(&mut self, world: World, sim_world: &crate::World) {
        self.water_points.clear();
        self.pass(world, |g, host| host.terrain_pass(|grid| g.water_points(grid, sim_world), sim_world));
    }

    pub fn smooth(&mut self, world: World, sim_world: &crate::World) {
        self.pass(world, |g, host| host.terrain_pass(|grid| g.smooth_heights(grid, sim_world), sim_world));
        if self.aoi {
            // "Age of AI": the plateaus and rivers, after the smoothing (which would fill a one-tile channel) and
            // before the mesh. The rivers carve through the plateaus.
            self.run_step(Step::AoiHighlands);
            self.run_step(Step::AoiRivers);
        }
    }

    pub fn heights(&mut self, installed: Option<MapHandle>) -> HeightScan<'_> {
        HeightScan {
            installed,
            next: [0, 0],
            pass: super::game::HeightPass {
                heights: Rows::from_grid(&mut self.heights),
                tiles: Rows::from_grid(&mut self.tiles),
                maximum_y: self.sc.maximum_y,
                min_int_elevation: self.sc.min_int_elevation,
                max_int_elevation: self.sc.max_int_elevation,
                space: self.sc.is_space_map,
                tile_unit: self.tile_unit,
                space_terrain: self.space_terrain,
            },
        }
    }

    pub fn paint(&mut self, world: World, sim_world: &mut crate::World) {
        self.pass(world, |g, host| g.paint_tiles(host, sim_world));
        if self.aoi {
            // "Age of AI": the biomes over the painted land, before the resources paint their own ground
            let biome_tex = self.aoi_biome_tex.clone();
            let opts = self.aoi_opts;
            self.pass(world, |g, host| g.aoi_biomes(host, &biome_tex, opts, sim_world));
        }
    }

    pub fn resources(&mut self, world: World, sim_world: &crate::World) {
        self.pass(world, |g, host| host.terrain_pass(|grid| g.mark_features(grid, sim_world), sim_world));
        self.run_step(Step::Resources);
    }

    pub fn place(&mut self, world: World, sim_world: &mut crate::World) {
        self.pass(world, |g, host| g.place_features(host, sim_world));
        self.pass(world, |g, host| g.place_objects(host, sim_world));
    }

    pub fn start_point(&self, installed: Option<MapHandle>, player: u32, complete: bool) -> StartPoint {
        let position = (player > 0).then(|| {
            let p = self.players[player as usize - 1].position;
            [p.x, p.y]
        });
        let characteristics = complete.then_some(self.sc.map_characteristics as u32);
        StartPoint { installed, position, characteristics }
    }

    /// Draw even on the final attempt to preserve the generator's random stream.
    pub fn retry_seed(&mut self, world: World, attempts: u32, sim_world: &crate::World) -> Option<u32> {
        let connected = self.players_connected(world, sim_world);
        let seed = self.random_integers.generate_int(0, 2000000) as u32;
        (!connected && attempts <= 10).then_some(seed)
    }
}

/// One random map generator (the original's `EERMGenerator`).
#[derive(Clone, Debug, PartialEq)]
pub struct Generator {
    /// The script's name (the game options' map type).
    pub name: Vec<u8>,
    /// The string table's display name, else the name.
    pub display: Vec<u8>,
    /// The generator plug-in the script names ("Default").
    pub module: Vec<u8>,
}

impl Generator {
    pub fn new(name: &[u8], display: &[u8], module: &[u8]) -> Generator {
        let z = |b: &[u8]| [b, &[0]].concat();
        Generator { name: z(name), display: z(display), module: z(module) }
    }
    fn text(field: &[u8]) -> &[u8] {
        &field[..field.len() - 1]
    }
}

/// `std::sort` by display name (`UWideString::operator<`: the multibyte order). A stable sort: the C++'s insertion
/// sort for up to 32 entries is stable too.
pub fn sort_generators(list: &mut [Generator]) {
    list.sort_by(|a, b| Generator::text(&a.display).cmp(Generator::text(&b.display)));
}

/// The index of the generator named `name` (`==`: the multibyte order's equality).
pub fn find_generator(list: &[Generator], name: &[u8]) -> Option<usize> {
    list.iter().position(|g| Generator::text(&g.name) == name)
}

/// An immutable list in script-index order. Readers retain the whole list for
/// one operation even if the UI installs another list or shuts down.
#[derive(Debug, Clone, Default)]
pub struct GeneratorCatalog(std::sync::Arc<[Generator]>);

impl From<Vec<Generator>> for GeneratorCatalog {
    fn from(scripts: Vec<Generator>) -> Self {
        Self(scripts.into())
    }
}

impl GeneratorCatalog {
    pub fn count(&self) -> u32 {
        self.0.len() as u32
    }

    /// The original C string interface returns an empty string past the end.
    pub fn text(&self, index: u32, display: bool) -> std::ffi::CString {
        self.0
            .get(index as usize)
            .map(|g| {
                std::ffi::CString::new(Generator::text(if display { &g.display } else { &g.name })).unwrap_or_default()
            })
            .unwrap_or_default()
    }

    pub fn display_name(&self, index: u32) -> Option<String> {
        self.0.get(index as usize).map(|g| String::from_utf8_lossy(Generator::text(&g.display)).into_owned())
    }

    pub fn find_index(&self, name: &[u8]) -> Option<u32> {
        find_generator(&self.0, name).map(|index| index as u32)
    }

    pub fn display_by_name(&self, name: &[u8]) -> Option<std::ffi::CString> {
        self.find_index(name).map(|i| self.text(i, true))
    }

    /// The editor selects by index and the generator resolves the resulting
    /// script name case-insensitively. Keep that first-match behavior even for
    /// differently cased duplicates, using the same immutable catalog.
    pub fn script_at(&self, index: u32) -> Option<&Generator> {
        self.script(self.0.get(index as usize).map_or(&[], |g| Generator::text(&g.name)))
    }

    /// Creating a map uses case-insensitive comparison, unlike option assignment.
    pub fn script(&self, name: &[u8]) -> Option<&Generator> {
        self.0.iter().find(|g| utf8::compare_folded(Generator::text(&g.name), name).is_eq())
    }
}

impl Generator {
    pub fn default_script(&self) -> Option<&[u8]> {
        utf8::compare_folded(Self::text(&self.module), b"Default").is_eq().then(|| Self::text(&self.name))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn point_placement_and_explicit_tiles_preserve_their_distinct_conversions() {
        assert_eq!(Site::Point(1.9, 0.5).coordinates(), ([1.9, 0.5, 0.0], [1, 0]));
        assert_eq!(Site::Point(-0.6, 3.0).coordinates(), ([-0.6, 3.0, 0.0], [-1, 3]));
        assert_eq!(Site::Tile(-1, 3).coordinates(), ([u32::MAX as f32, 3.5, 0.0], [-1, 3]));
    }

    struct TestGame {
        hostile: bool,
    }
    impl MapGame for TestGame {
        fn paint_terrain(&self, _tile: [i32; 2], _texture: i32, _sim_world: &mut crate::World) {
            unreachable!()
        }
        fn terrain(&self, _texture: i32) -> Option<EeRmapGameTerrainInfo> {
            unreachable!()
        }
        fn terrain_unit_class(&self, _texture: i32, _index: u32) -> i32 {
            unreachable!()
        }
        fn max_starting_citizens(&self, _player: Option<PlayerHandle>, _sim_world: &crate::World) -> i32 {
            unreachable!()
        }
        fn enemies(
            &self,
            player: Option<PlayerHandle>,
            other: Option<PlayerHandle>,
            _sim_world: &crate::World,
        ) -> bool {
            assert_eq!([player, other], [41, 52].map(PlayerHandle::from_raw));
            self.hostile
        }
        fn script(&self, _: &[u8]) -> Option<Vec<u8>> {
            unreachable!()
        }
    }

    #[test]
    fn map_attempts_use_their_own_diplomacy_for_identical_player_handles() {
        let sim_world = &mut crate::World::new();
        let allied = World {
            owner: &crate::world::game_hooks::TestOwner(std::sync::Mutex::new(crate::World::new())),
            game: &TestGame { hostile: false },
            players: &[0, 41, 52].map(PlayerHandle::from_raw),
            map: None,
        };
        let hostile = World { game: &TestGame { hostile: true }, ..allied };
        let mut map = RandomMap::default();
        for (world, expected) in [(allied, 1), (hostile, 2), (allied, 1)] {
            map.create_teams(world, sim_world);
            assert_eq!(map.teams.len(), expected);
            assert_eq!(map.teams.iter().flat_map(|t| t.players.iter().copied()).collect::<Vec<_>>(), [1, 2]);
        }
    }

    #[test]
    fn script_grid_uses_the_bound_mesh_even_when_the_grid_clips_a_row() {
        let mut map = crate::world::Map::new(1.0);
        map.terrain.create_flat_mesh(8, 4);
        let layout = GridLayout::capture(&map);
        for n in [0, 3, 8, 17] {
            let (points, count) = layout.valid_points(n);
            let mut expected = 0;
            for x in 0..n {
                for y in 0..n {
                    let valid = u8::from(map.terrain.is_valid_point(x, y));
                    assert_eq!(points.get(x, y), valid);
                    expected += u32::from(valid);
                }
            }
            assert_eq!(count, expected);
        }
        assert_eq!(GridLayout::default().valid_points(3), (Grid::new(3, 0), 0));
    }

    #[test]
    fn editor_generation_reads_its_installed_map_but_edits_only_the_active_map() {
        use crate::world::game_hooks::{GameWorld, TestOwner};
        let mut arena = crate::World::new();
        arena.unit_classes_mut().insert(crate::ids::ClassId::new(0), crate::world::UnitClass::new());
        let mut map = Box::new(crate::world::Map::new(1.0));
        map.rts.size = 2;
        map.rts.l195610 = 7;
        map.rts.l195614 = 8;
        map.reserve_tiles(1);
        map.reset_grid(4);
        let (i, _) = map.take_next_tile(1.0).unwrap();
        map.set_grid_slot(1, 1, Some(i));
        let installed = Some(arena.install_map(map));
        let owner: &dyn GameWorld = &TestOwner(std::sync::Mutex::new(arena));
        let mut host = PassHost {
            world: World { owner, game: &TestGame { hostile: false }, players: &[], map: installed },
            classes: &[],
            water_points: &mut Vec::new(),
        };
        let other = owner.update(|w| w.install_map(Box::new(crate::world::Map::new(1.0))));
        let mut generator = RandomMap::default();
        generator.terrain_names.push((b"Space".to_vec(), 17));
        let layout = owner.update(|w| generator.bind(w, installed));
        assert_eq!(layout.height(), 7);
        generator.initialize_values(&layout, 71, 4, 2, 5);
        assert_eq!((generator.sc.maximum_x, generator.sc.maximum_y), (16, 14));
        assert_eq!((generator.sc.player_count, generator.sc.start_epoch, generator.sc.map_size), (3, 2, 5));
        let grid = layout.dimensions;
        let start = |position, characteristics| {
            owner.update(|w| StartPoint { installed, position, characteristics }.publish(w))
        };
        let set_height =
            || owner.update(|w| Surface::installed(w, installed).map(|mut s| s.set_tile_height(1, 1, 7.5)));
        assert_eq!((grid.l195610, grid.l195614, grid.size), (7, 8, 2));
        assert_eq!(generator.space_terrain, 17);
        assert_eq!(generator.classes.len(), 1);
        set_height().unwrap();
        assert_eq!(owner.update(|sim_world| host.tile(1, 1, sim_world)).unwrap().height, 1.0);
        assert_eq!(start(None, Some(17)), [1.5, 1.5, 1.0]);
        assert_eq!(start(None, None), [1.5, 1.5, 1.0]);
        let removed = owner.update(|w| w.remove_map(other)).unwrap();
        assert_eq!(removed.fields.map_characteristics, 17);
        set_height().unwrap();
        assert_eq!(owner.update(|sim_world| host.tile(1, 1, sim_world)).unwrap().height, 7.5);
        assert!(owner.update(|sim_world| host.tile(u32::MAX, 0, sim_world)).is_none());
        owner.update(|w| w.remove_map(installed)).unwrap();
        assert!(owner.update(|sim_world| host.tile(0, 0, sim_world)).is_none());
        assert!(owner.update(|sim_world| host.terrain_pass(|grid| grid.tile(0, 0, sim_world), sim_world)).is_none());
        assert!(set_height().is_none());
        assert_eq!(start(Some([2., 3.]), None), [2.5, 3.5, 0.]);
        assert_eq!(start(None, None), [0.5, 0.5, 0.]);
    }

    #[test]
    fn a_step_keeps_what_the_adapter_copied_back() {
        let mut m = RandomMap::default();
        m.sc.grid_size = 64;
        m.sc.num_team_players = 3;
        m.random.0.seed = 7;
        m.random_integers.0.seed = 9;
        m.water_points = vec![Point::new(1.0, 2.0)];
        m.tree_types = vec![4];
        let s = m.settings();
        assert_eq!((s.grid_size, s.num_team_players, s.random_seed, s.random_integers_seed), (64, 3, 7, 9));
        // a step of no players changes nothing it does not own; the lists it does not return stay
        m.run_step(Step::Shallows);
        assert_eq!(m.water_points, vec![Point::new(1.0, 2.0)]);
        assert_eq!(m.tree_types, vec![4]);
    }

    #[test]
    fn wall_planning_filters_edges_and_rechecks_occupancy_after_completion() {
        let mut world = crate::World::new();
        let mut map = Box::new(crate::world::Map::new(1.0));
        map.terrain.create_flat_mesh(2, 2);
        map.rts.size = 4;
        map.rts.l195608 = 1;
        map.rts.l19560c = 8;
        map.rts.l195610 = 7;
        map.reserve_tiles(4);
        map.reset_grid(16);
        for x in 0..4 {
            let (i, _) = map.take_next_tile(0.0).unwrap();
            map.set_grid_slot(x, 1, Some(i));
        }
        map.tile_mut(3, 1).unwrap().set_terrain_type(TerrainType::CLIFF);
        let handle = world.install_map(map);
        let mut line = WallLine { tiles: vec![[0, 1], [1, 1], [2, 1], [3, 1], [4, 1]], ..Default::default() };
        let class = crate::ids::ClassId::new(1);
        let original = world.unit_classes_mut().insert(class, crate::world::UnitClass::new());
        let (tile, corner, profile) = line.next_piece(&world, world.map_by_handle(handle).unwrap(), None, 1).unwrap();
        assert_eq!((tile, corner, profile.handle), ([1, 1], 0, Some(original)));
        assert_eq!(line.tiles, [[1, 1], [2, 1]]);
        world.map_mut().unwrap().tile_mut(2, 1).unwrap().add_unit_raw(crate::ids::UnitHandle::fixture(913));
        assert!(line.next_piece(&world, world.map().unwrap(), None, 1).is_none());
        assert!(line.existing.is_empty());
    }

    /// `EERandomMap::PlaceWall` skips deep and shallow water, whatever their numbers, and builds on every dry terrain.
    #[test]
    fn walls_stand_on_dry_land_only() {
        let mut world = crate::World::new();
        let mut map = Box::new(crate::world::Map::new(1.0));
        map.terrain.create_flat_mesh(4, 4);
        map.rts.size = 8;
        map.rts.l195608 = 1;
        map.rts.l19560c = 16;
        map.rts.l195610 = 15;
        map.reserve_tiles(6);
        map.reset_grid(64);
        // the types 2 and 3 are plain land types of the terrain table
        let row = [
            TerrainType::SHALLOW_WATER,
            TerrainType::ROCK,
            TerrainType::DEEP_WATER,
            TerrainType::new(3),
            TerrainType::SNOW,
            TerrainType::SPACE,
        ];
        for (x, terrain) in (1..).zip(row) {
            let (i, _) = map.take_next_tile(0.0).unwrap();
            map.set_grid_slot(x, 3, Some(i));
            map.tile_mut(x as i64, 3).unwrap().set_terrain_type(terrain);
        }
        let handle = world.install_map(map);
        world.unit_classes_mut().insert(crate::ids::ClassId::new(1), crate::world::UnitClass::new());
        let mut line = WallLine { tiles: (1..7).map(|x| [x, 3]).collect(), ..Default::default() };
        let mut built = Vec::new();
        while let Some((tile, ..)) = line.next_piece(&world, world.map_by_handle(handle).unwrap(), None, 1) {
            built.push(tile);
        }
        assert_eq!(line.tiles.len(), 6);
        assert_eq!(built, [[2, 3], [4, 3], [5, 3], [6, 3]]);
    }

    #[test]
    fn wall_line_tiles_truncate_and_drop_repeats() {
        let world = &crate::World::new();
        let tiles = wall_line_tiles(world, Point::new(1.5, 1.5), Point::new(1.5, 1.5));
        assert_eq!(tiles, vec![[1, 1]]);
        let tiles = wall_line_tiles(world, Point::new(0.0, 0.0), Point::new(3.0, 0.0));
        assert_eq!(tiles, vec![[0, 0], [1, 0], [2, 0], [3, 0]]);
    }

    #[test]
    fn rows_point_at_each_x() {
        let mut g = Grid::new(3, 0u8);
        g.set(2, 1, 5);
        let r = Rows::from_grid(&mut g);
        assert_eq!(r.len(), 3);
        assert_eq!(r.get(2, 1), 5);
    }

    #[test]
    fn settings_carry_the_scalars_and_the_rings() {
        let mut m = RandomMap::default();
        m.sc.percent_land = 0.5;
        m.sc.is_space_map = true;
        m.kind_spacing[3] = [4, 5];
        m.ring.min_radius = 2.0;
        let s = m.settings();
        assert_eq!(s.percent_land, 0.5);
        assert_eq!(s.is_space_map, 1);
        assert_eq!(s.kind_spacing[3], [4, 5]);
        assert_eq!(s.ring.min_radius, 2.0);
    }
}

#[cfg(test)]
mod generator_tests {
    use super::*;

    #[test]
    fn space_index_is_retained_only_in_the_generating_world() {
        let mut world = crate::World::new();
        let names = [(b"Space".to_vec(), 2), (b"sPACE".to_vec(), 8)];
        assert_eq!(resolve_space_terrain(&mut world, &names), 8);
        assert_eq!(resolve_space_terrain(&mut world, &[]), 8);
        assert_eq!(resolve_space_terrain(&mut crate::World::new(), &[]), 0);
    }

    #[test]
    fn generators_sort_by_display_name_and_keep_equal_ones_in_order() {
        let mut list = vec![
            Generator::new(b"b", b"Zulu", b"Default"),
            Generator::new(b"a", b"Alpha", b"Default"),
            Generator::new(b"c", b"Zulu", b"Default"),
        ];
        sort_generators(&mut list);
        let names: Vec<&[u8]> = list.iter().map(|g| Generator::text(&g.name)).collect();
        assert_eq!(names, [&b"a"[..], b"b", b"c"]);
        assert_eq!(list[0].display, b"Alpha\0");
    }

    #[test]
    fn a_generator_is_found_by_its_exact_name() {
        let list = vec![Generator::new(b"Continental", b"Continents", b"Default")];
        assert_eq!(find_generator(&list, b"Continental"), Some(0));
        assert_eq!(find_generator(&list, b"continental"), None);
        assert_eq!(find_generator(&list, b"Continental2"), None);
    }

    #[test]
    fn editor_uses_the_first_case_insensitive_match_from_one_catalog() {
        let catalog = GeneratorCatalog(
            [Generator::new(b"First", b"Original", b"Default"), Generator::new(b"FIRST", b"Second", b"Default")].into(),
        );
        assert_eq!(catalog.script_at(1).unwrap().display, b"Original\0");
        assert!(catalog.script_at(u32::MAX).is_none());
    }

    #[test]
    fn owned_generator_queries_survive_replacing_the_source_catalog() {
        let mut source = GeneratorCatalog([Generator::new(b"Continental", b"Continents", b"Default")].into());
        let catalog = source.clone();
        assert_eq!(catalog.count(), 1);
        let name = catalog.text(0, false);
        let disp = catalog.text(0, true);
        let past = catalog.text(5, true);
        let by_name = catalog.display_by_name(b"Continental");
        assert_eq!(catalog.find_index(b"Continental"), Some(0));
        assert_eq!(catalog.display_name(0).as_deref(), Some("Continents"));
        source = GeneratorCatalog::default();
        assert_eq!(source.count(), 0);
        assert_eq!(catalog.find_index(b"continental"), None);
        assert_eq!(catalog.script(b"continental").unwrap().name, b"Continental\0");
        assert_eq!(name.as_bytes(), b"Continental");
        assert_eq!(disp.as_bytes(), b"Continents");
        assert_eq!(past.as_bytes(), b"");
        assert_eq!(by_name.unwrap().as_bytes(), b"Continents");
    }
}

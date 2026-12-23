//! The game map's own bodies in Rust (game core lane, round 9; was EEMap.cpp): the destructor's frees and terrain
//! unloads, the tile array and its visibility words, the region tables, the screen line and the tile under a screen
//! point, the ground's pitch and roll, the terrain sets' registration, the tile terrain, the saved tiles, the
//! out-of-sync dump, the save's and the map host's compound operations, the sight capture's tile index. Each C++
//! call or member is a case of EEEffectHost.cpp's `EECore9OpB`; the C++
//! methods forward here (`ee_gamecpp_map_*`).
//!
//! Simulation code (RUST_PLAN 2.1): the pitch and roll are the C++'s float operations in its order (the inline
//! `GETransformation::Apply`, `UMArcCos`).

#![allow(clippy::not_unsafe_ptr_arg_deref, clippy::missing_safety_doc)]

use ee_base::math::types::{Ge2DPoint, Ge3DLine, Ge3DPoint, GeVector};
use ee_base::math::um;
use ee_render::renderer::terrain_state::{TerrainRender, TerrainTextureSet, TextureSetId};
use ee_sim::app::map::{self as app_map, tile_count, EeAppMapDims, MapHost, Terrain};
use ee_sim::ids::{HandleKey, MapHandle, PlayerHandle, PlayerKey, TileHandle, UnitHandle};
use ee_sim::terrain::TerrainField;
use ee_sim::world::map_fields::{EeUnitsMapFields, EeUnitsRtsMapFields};

use super::db_media;
use super::P;
use ee_base::fs::spec::FileSpec;
use ee_base::fs::FileHandle;

use super::global_objects::{edit_map, edit_tile, with_map, with_tile};
pub(crate) fn rts(m: impl HandleKey<MapHandle>, sim_world: &ee_sim::World) -> EeUnitsRtsMapFields {
    with_map(m, |map| map.rts, sim_world)
}
fn fields(m: MapHandle, sim_world: &ee_sim::World) -> EeUnitsMapFields {
    with_map(m, |map| map.fields, sim_world)
}

/// The map's unit regions cleared.
fn free_unit_regions(m: MapHandle, sim_world: &mut ee_sim::World) {
    edit_map(m, |map| map.clear_unit_regions(), sim_world);
}

/// `gWorld.mMap`, from the world views.
pub(crate) fn map_in(sim_world: &ee_sim::World) -> Option<MapHandle> {
    super::records::PublishedWorld::from_world(sim_world).map
}

pub(crate) fn terrain_in(sim_world: &ee_sim::World) -> &TerrainField {
    &sim_world.map_by_handle(map_in(sim_world)).expect("published world map").terrain
}

pub(crate) fn terrain_mut_in(world: &mut ee_sim::World) -> &mut TerrainField {
    let key = map_in(world);
    &mut world.map_by_handle_mut(key).expect("published world map").terrain
}

/// `gWorld.mNumPlayers`.
pub(crate) fn num_players(sim_world: &ee_sim::World) -> i64 {
    i64::from(super::records::PublishedWorld::from_world(sim_world).count)
}

/// `gWorld.mPlayers[gWorld.mCurrentPlayer]` of the published world.
pub(crate) fn local(sim_world: &ee_sim::World) -> Option<PlayerHandle> {
    super::records::PublishedWorld::from_world(sim_world).current()
}

/// [`local`] as a number, for the callers that other lanes are changing.
pub(crate) fn local_player(sim_world: &ee_sim::World) -> P {
    PlayerHandle::opt_raw(local(sim_world))
}

#[cfg(test)]
use ee_sim::terrain::ground::is_edge_tile;

/// The map `m`'s `GetTile((unsigned long)x, (unsigned long)y)` (none off the map).
pub(crate) fn map_tile(m: impl HandleKey<MapHandle>, x: i64, y: i64, sim_world: &ee_sim::World) -> Option<TileHandle> {
    let m = m.key()?;
    with_map(m, |map| map.tile(i64::from(x as u32), i64::from(y as u32)).and_then(|tile| tile.key()), sim_world)
}

/// `RTSMap::Create` (rts map.rs; the engine half of the map, folded into EEMap): the tile table and the flat mesh.
pub(crate) fn rts_create(
    owner: &crate::sim_world::WorldCell,
    m: MapHandle,
    width: i32,
    height: i32,
    players: u32,
    create_tiles: bool,
    sim_world: &mut ee_sim::World,
) {
    release_tile_holders(owner, m, sim_world);
    crate::rts::map::create(
        sim_world.map_by_handle_mut(m).expect("installed map"),
        width,
        height,
        players,
        create_tiles,
    );
}

/// The unit the world knows by its saved id.
pub(crate) fn unit_by_id(id: u32, sim_world: &ee_sim::World) -> Option<UnitHandle> {
    crate::rts::world::g_world_unit(id, sim_world)
}

/// [`unit_by_id`] as a number, for the callers that other lanes are changing.
pub(crate) fn world_unit(id: i64, sim_world: &ee_sim::World) -> P {
    UnitHandle::opt_raw(unit_by_id(id as u32, sim_world))
}

pub(crate) fn map_tile_at(m: MapHandle, i: i64, sim_world: &ee_sim::World) -> Option<TileHandle> {
    with_map(m, |map| map.tile_by_array_index(i as usize).and_then(|t| t.key()), sim_world)
}

pub(crate) fn map_rts_tile(m: MapHandle, i: i64, sim_world: &ee_sim::World) -> Option<TileHandle> {
    with_map(m, |map| map.tile_by_grid_index(i as usize).and_then(|t| t.key()), sim_world)
}

pub(crate) fn tile_height(t: impl HandleKey<TileHandle>, sim_world: &ee_sim::World) -> f32 {
    with_tile(t, |tile| tile.height(), sim_world)
}

pub(crate) fn tile_set_terrain_type(t: TileHandle, kind: i32, sim_world: &mut ee_sim::World) {
    edit_tile(t, |tile| tile.set_terrain_type(kind), sim_world);
}

/// The tile `t`'s `GetVisibility(player)`.
pub(crate) fn tile_visibility(t: impl HandleKey<TileHandle>, player: usize, sim_world: &ee_sim::World) -> u32 {
    let Some(t) = t.key() else { return 0 };
    with_tile(t, |tile| tile.visibility(player), sim_world)
}

/// Snapshot before processing a unit, which can itself update the tile list.
pub(crate) fn tile_units(
    tile: impl HandleKey<TileHandle>,
    sim_world: &ee_sim::World,
) -> impl Iterator<Item = UnitHandle> {
    let handles = tile.key().map_or_else(Vec::new, |tile| with_tile(tile, |tile| tile.unit_snapshot(), sim_world));
    handles.into_iter()
}

/// `tile->mTerrainType`.
#[cfg_attr(test, allow(dead_code))]
pub(crate) fn tile_terrain_type(t: impl HandleKey<TileHandle>, sim_world: &ee_sim::World) -> i32 {
    with_tile(t, |tile| tile.terrain_type() as i32, sim_world)
}

/// Copy only the viewer facts needed throughout a terrain pass.
#[derive(Clone, Copy)]
pub(crate) struct Sight {
    id: usize,
    all: bool,
}
impl Sight {
    pub(crate) fn capture(player: impl PlayerKey, world: &ee_sim::World) -> Self {
        super::records::with_player(player, |p| Self { id: p.rts.mPlayerID as usize, all: p.rts.mSeesAll }, world)
    }
    pub(crate) fn word(self, tile: impl HandleKey<TileHandle>, sim_world: &ee_sim::World) -> (u32, bool) {
        (tile_visibility(tile, self.id, sim_world), self.all)
    }
    pub(crate) fn seen(self, tile: impl HandleKey<TileHandle>, sim_world: &ee_sim::World) -> bool {
        self.all || tile_visibility(tile, self.id, sim_world) > 1
    }
    pub(crate) fn visible(self, tile: impl HandleKey<TileHandle>, sim_world: &ee_sim::World) -> bool {
        self.all || tile_visibility(tile, self.id, sim_world) > 0
    }
}

pub(crate) fn player_is_ally(player: impl PlayerKey, other: impl PlayerKey, world: &ee_sim::World) -> bool {
    let (player, other) = (player.key(), other.key());
    if player == other {
        return true;
    }
    let Some(id) = super::records::try_with_player(other, |p| p.rts.mPlayerID as usize, world) else { return false };
    super::records::try_with_player(player, |p| p.saved.mEnemies.get(id) == Some(&0), world).unwrap_or(false)
}

/// `tile->mDoppelgangers`: the doppelgangers seen on the tile.
pub(crate) fn tile_doppelgangers(
    t: impl HandleKey<TileHandle>,
    sim_world: &ee_sim::World,
) -> Vec<ee_sim::ids::DoppelgangerId> {
    let Some(t) = t.key() else { return Vec::new() };
    with_tile(t, |tile| tile.doppelgangers().to_vec(), sim_world)
}

/// Detach one tile list before each sequence of callbacks. A final release
/// can destroy a unit and re-enter the map, so no tile borrow survives it.
fn release_tile_holders(owner: &crate::sim_world::WorldCell, m: MapHandle, sim_world: &mut ee_sim::World) {
    let Some(map) = sim_world.map_by_handle(m) else { return };
    for i in 0..map.tile_array_len() {
        let Some(units) =
            sim_world.map_by_handle_mut(m).and_then(|map| map.tile_by_array_index_mut(i)).map(|tile| tile.take_units())
        else {
            break;
        };
        for unit in units {
            ee_sim::units::cu_fwd_view::release_unit_ref_in(owner, Some(unit), sim_world);
        }
    }
}

/// `UMCeilUnsigned`: rounded to nearest, then up when below the value.
fn ceil_unsigned(value: f32) -> u32 {
    let mut r = um::lrintf(value) as u32;
    if (r as f32) < value {
        r = r.wrapping_add(1);
    }
    r
}

/// The map's ground point under `at`.
pub(crate) fn ground_point(m: impl HandleKey<MapHandle>, at: &Ge3DPoint, sim_world: &ee_sim::World) -> Ge3DPoint {
    with_map(m, |map| ee_sim::terrain::ground::ground_point(&map.terrain, at), sim_world)
}

/// The map's effect regions freed (`delete mEffectRegions`; the map's id is set again after).
fn free_effect_regions(owner: &crate::sim_world::WorldCell, m: MapHandle, sim_world: &mut ee_sim::World) {
    let graphics = owner.graphics();
    edit_map(m, |map| graphics.media().effects.free_regions(map.effect_regions()), sim_world);
}

/// `mTerrainMesh->GetTextureSetID(x, y)`.
fn texture_set_id(m: MapHandle, x: u32, y: u32, sim_world: &ee_sim::World) -> u32 {
    with_map(m, |map| u32::from(map.terrain.tile(x, y).texture_set_id), sim_world)
}

/// `EETerrainTable::Get(id)->Load(*mTerrainMesh)` (`Unload` when not `load`).
fn terrain_mesh(render: &mut TerrainRender, id: i64, load: bool) {
    super::db_media::terrain_mesh(db_media::terrain_get(id as i32), render, load);
}

/// The unit and effect region tables made again for the map's size.
fn make_regions(owner: &crate::sim_world::WorldCell, m: MapHandle, sim_world: &mut ee_sim::World) {
    let size = rts(m, sim_world).mSize;
    free_unit_regions(m, sim_world);
    free_effect_regions(owner, m, sim_world);
    let effect_reg = owner.graphics().media().effects.create_regions(ceil_unsigned(size as f32 / 10.0) as u32, 10);
    edit_map(
        m,
        |map| {
            map.init_unit_regions(ceil_unsigned(size as f32 / 3.0) as u32, 3);
            map.set_effect_regions(Some(effect_reg));
        },
        sim_world,
    );
}

/// The map's dimensions for ee_app map.rs.
fn dims(m: MapHandle, sim_world: &ee_sim::World) -> EeAppMapDims {
    let (r, f) = (rts(m, sim_world), fields(m, sim_world));
    EeAppMapDims {
        size: r.mSize,
        l195610: r.mL195610,
        l195614: r.mL195614,
        f1955f4: r.mF1955F4,
        base_terrain: f.mU195650 as i32,
        cliff_terrain: f.mU19565C as i32,
        players: r.mU19561C,
    }
}

/// EEMap::~EEMap: the region tables and tiles freed, the terrain textures unloaded.
pub fn map_destroy(owner: &crate::sim_world::WorldCell, m: MapHandle, sim_world: &mut ee_sim::World) {
    if map_in(sim_world) == Some(m) {
        crate::rts::frame::release_map(owner);
    }
    let Some(map) = sim_world.map_by_handle_mut(m) else { return };
    map.clear_unit_regions();
    owner.graphics().media().effects.free_regions(map.effect_regions());
    release_tile_holders(owner, m, sim_world);
    let Some(map) = sim_world.map_by_handle_mut(m) else { return };
    map.clear_tiles();
    let mut render = owner.terrain_views.take(m);
    let water = render.global_water_set().0;
    terrain_mesh(&mut render, water as i64, false);
    let n = map.rts.mSize.wrapping_add(1) as u32;
    for x in 0..n {
        for y in 0..n {
            if map.terrain.is_valid_tile(x, y) {
                let id = map.terrain.tile(x, y).texture_set_id;
                if db_media::terrain_get(id as i32).is_some() {
                    terrain_mesh(&mut render, id as i64, false);
                }
            }
        }
    }
}

/// EEMap::SetPlayerCount: every tile's visibility words resized, the visibility kept.
pub fn map_set_player_count(m: MapHandle, players: u32, sim_world: &mut ee_sim::World) {
    edit_map(m, |map| map.set_player_count(players as u32), sim_world);
}

/// EEMap::GetTileCount (ee_app map.rs).
pub fn map_tile_count(m: MapHandle, sim_world: &ee_sim::World) -> u32 {
    tile_count(&dims(m, sim_world))
}

/// EEMap::CreateMap's body (after its capture scope): the base map, fresh region tables, every tile on the base
/// terrain (ee_app map.rs).
pub fn map_create_map(
    owner: &crate::sim_world::WorldCell,
    m: MapHandle,
    width: i32,
    height: i32,
    players: u32,
    sim_world: &mut ee_sim::World,
) {
    rts_create(owner, m, width, height, players, true, sim_world);
    make_regions(owner, m, sim_world);
    let dimensions = dims(m, sim_world);
    app_map::fill_base_terrain(&mut MapIoHost { owner, map: m, world: sim_world }, &dimensions);
}

/// The 3D line through a screen point from the near to the far clipping plane (EEMap::GetScreenLine).
pub(crate) fn screen_line(at: Ge2DPoint) -> Ge3DLine {
    let scale = 1.0 / super::rast::game_viewport().half_width;
    let xc = super::rast::game_viewport().x_center;
    let yc = super::rast::game_viewport().y_center;
    let point = Ge3DPoint::new((at.x - xc) * scale, -((at.y - yc) * scale), 0.0);
    let far_point = Ge3DPoint::new(point.x, point.y, 1.0);
    let ortho = super::global_objects::with_settings(|p| p.mB5D6);
    // SAFETY: live game viewport
    let vp = super::rast::game_viewport();
    let (near, far) = if !ortho {
        let front = super::rast::game_viewport().front_clipping_distance;
        let rear = super::rast::game_viewport().rear_clipping_distance;
        (vp.denormalize_perspective_point(point, front), vp.denormalize_perspective_point(far_point, rear))
    } else {
        (vp.denormalize_orthographic_point(point), vp.denormalize_orthographic_point(far_point))
    };
    Ge3DLine { start: near, direction: GeVector::new(far.x - near.x, far.y - near.y, far.z - near.z) }
}

/// Closest tile on the screen ray, including coordinates outside the grid.
pub(crate) fn closest_tile(
    m: impl HandleKey<MapHandle>,
    at: Ge2DPoint,
    sim_world: &ee_sim::World,
) -> (Option<TileHandle>, i32, i32) {
    let m = m.key();
    let line = screen_line(at);
    let (tx, ty) = if super::global_objects::with_settings(|p| p.mB5D6) {
        let point = line.solve_for_z_point(0.0).map_or(line.start, |(_, pt)| pt);
        with_map(m, |map| map.terrain.closest_tile_to_point(point), sim_world)
    } else {
        with_map(m, |map| map.terrain.closest_tile_to_line(&line), sim_world)
    };
    (map_tile(m, tx.into(), ty.into(), sim_world), tx, ty)
}

/// Prepare the same published map used for visibility, then remove players
/// from the doppelganger manager in slot order within the original capture.
pub fn prepare_save(owner: &crate::sim_world::WorldCell, sim_world: &mut ee_sim::World) {
    use ee_sim::app::sight_capture::Sight;
    crate::sim_world::WorldScope::outputs(sim_world).apply(|scope| {
        let world = scope.header().expect("save world");
        ee_sim::app::sight_capture::whole(
            scope.token(),
            ee_sim::app::sight_capture::map_recording(Some(world.of(sim_world).in_arena(sim_world))).as_deref(),
            Sight::PrepareSave,
            None,
            sim_world,
            |sim_world| {
                ee_sim::units::tile_sight_host::prepare_save_in(owner, scope.token(), sim_world);
                for i in 1..world.of(sim_world).in_arena(sim_world).map().expect("save map").player_count() as usize {
                    let sweep = {
                        let arena = &*sim_world;
                        let player = world.of(sim_world).player_handle(i).and_then(PlayerHandle::from_u64);
                        ee_sim::units::dm_body::ImageSweep::prepare(arena, player)
                    };
                    sweep.apply(&mut ee_sim::units::dm_body::game::Game::for_owner(owner), sim_world);
                }
            },
        );
    });
}

/// EEMap::Initialize: empty (no tiles or region tables), its random generator seeded, the terrain sets registered.
pub(super) fn map_initialize(map: &mut ee_sim::world::Map, render: &mut TerrainRender) {
    map.fields.mU195650 = 0;
    // The original seeded the map's unused random generator with TMGetTime().
    let _ = ee_base::time::current_time();
    map.clear_unit_regions();
    map.set_effect_regions(None);
    map.clear_tiles();
    map.fields.mChecksumCursor = 0;
    map_register_terrain_sets(map, render);
    map.fields.mMapCharacteristics = 0;
    let water = render.global_water_set().0;
    db_media::terrain_mesh(db_media::terrain_get(water as i32), render, true);
}

/// EEMap::SetTileTerrain: a tile's texture set, the new terrain's textures loaded (the old one's unloaded first).
fn map_set_tile_terrain(
    owner: &crate::sim_world::WorldCell,
    m: MapHandle,
    x: i32,
    y: i32,
    set: i32,
    unload: bool,
    sim_world: &mut ee_sim::World,
) {
    let mut render = owner.terrain_views.write(m);
    if unload {
        terrain_mesh(&mut render, texture_set_id(m, x as u32, y as u32, sim_world) as i64, false);
    }
    terrain_mesh(&mut render, set as i64, true);
    let id = db_media::terrain_texture_set_id(db_media::terrain_get(set)) as u32;
    edit_map(m, |map| map.terrain.set_texture_set(x as u32, y as u32, id as u8), sim_world);
}

/// EEMap::LoadTile: the next tile from the saved game (saves up to 0.46 also carry its terrain).
pub fn map_load_tile(
    owner: &crate::sim_world::WorldCell,
    m: MapHandle,
    major: u32,
    minor: u32,
    file: FileHandle,
    x: i32,
    y: i32,
    sim_world: &mut ee_sim::World,
) -> TileHandle {
    let next = fields(m, sim_world).mNextTile;
    let tile = map_tile_at(m, next as i64, sim_world).expect("a tile for each place of the grid");
    edit_map(m, |map| map.fields.mNextTile = next.wrapping_add(1), sim_world);
    if major == 0 && minor <= 0x2e {
        // the terrain (0 when the read fails), then the model, read past
        let mut f = file;
        let terrain = ee_base::fs::FsFile::read_u32(&mut f).unwrap_or(0) as i32;
        let _ = ee_base::fs::FsFile::read_u32(&mut f);
        let t = db_media::terrain_get(terrain);
        if t.is_some() {
            let set = db_media::terrain_texture_set_id(t);
            map_set_tile_terrain(owner, m, x, y, set, true, sim_world);
        } else {
            map_set_tile_terrain(owner, m, x, y, fields(m, sim_world).mU195650 as i32, true, sim_world);
        }
    }
    super::tile::tile_load(owner, tile, (major, minor), file, rts(m, sim_world).mU19561C, sim_world);
    tile
}

/// EEMap::DumpOutOfSynch: every tile's state to the out-of-sync dump file.
pub fn map_dump(
    owner: &dyn ee_sim::world::game_hooks::GameWorld,
    m: MapHandle,
    file: &mut FileSpec,
    sim_world: &mut ee_sim::World,
) {
    file.write_stream(
        b"OUT OF SYNCH DUMP: ************************************************* MAP *********************************\n\n",
    );
    let size = rts(m, sim_world).mSize;
    for y in 0..size {
        for x in 0..size {
            let Some(tile) = super::map::map_tile(m, x as i64, y as i64, sim_world) else { continue };
            let title = format!("Tile X({}), Y({})\n", x, y);
            file.write_stream(title.as_bytes());
            let players = rts(m, sim_world).mU19561C as u32;
            file.write_stream(super::tile::tile_dump(owner, tile, players, sim_world).as_bytes());
            file.write_stream(b"\n");
        }
    }
}

/// EEMap::RegisterTerrainSets: every terrain's texture set and every terrain type's colour set registered with the
/// terrain mesh, then the water state and the colour table.
fn map_register_terrain_sets(map: &mut ee_sim::world::Map, render: &mut TerrainRender) {
    let mut colors: Vec<[f32; 3]> = Vec::new();
    let mut water_set = TextureSetId(0);
    let terrains = db_media::terrains_len();
    for i in 0..terrains {
        let terrain = db_media::terrain_get(i as i32);
        let textures = terrain.map(|terrain| {
            let tf = crate::gamecpp::records::terrain_record(terrain);
            TerrainTextureSet::new(tf.mColumns as u32, tf.mRows as u32, tf.mTextureTileCoverage as u32)
        });
        let id = render.register_texture_set(textures);
        // (a set is registered only for a terrain)
        if let (Some(terrain), Some(set)) = (terrain, render.texture_set_mut(id)) {
            if crate::gamecpp::records::terrain_record(terrain).mIsWater {
                water_set = id;
            }
            db_media::terrain_attach(terrain, set);
            db_media::terrain_set_texture_set_id(terrain, id.0 as i32);
        }
    }
    let color_sets: Vec<i32> = super::database::data()
        .terrain_types
        .iter()
        .map(|kind| {
            let colors: Vec<u32> = (kind.mFirstColor..=kind.mLastColor).map(|color| color as u32).collect();
            map.terrain.register_color_set(&colors).0 as i32
        })
        .collect();
    super::database::edit(|data| {
        for (kind, set) in data.terrain_types.iter_mut().zip(color_sets) {
            kind.mColorSetID = set;
        }
    });
    let count = db_media::terrain_color_count();
    for c in 0..count {
        if db_media::terrain_color_exists(c) {
            colors.push(db_media::terrain_color_at(c));
        }
    }
    if let Some(water) = db_media::terrain_get(water_set.0 as i32) {
        let color_type = crate::gamecpp::records::terrain_record(water).mColorType;
        let color_set = terrain_type_color_set(color_type);
        let period = crate::gamecpp::records::terrain_record(water).mWaterAnimationPeriod as i64;
        let level = -(map.rts.mF1955F4 * (crate::gamecpp::records::terrain_record(water).mWaterDepth as f64 as f32));
        render.set_global_water_state(&mut map.terrain, water_set, color_set as u32, period as u32, level);
    }
    map.terrain.set_color_table(&colors);
}

// ---- the save's compound operations (EEMapSaveOperation)

/// TILE_SAVE: the tile at (x, y), if any, saved.
pub(super) fn map_save_tile(
    owner: &crate::sim_world::WorldCell,
    m: MapHandle,
    file: FileHandle,
    x: i32,
    y: i32,
    sim_world: &ee_sim::World,
) -> i32 {
    let size = rts(m, sim_world).mSize;
    let Some(tile) = map_rts_tile(m, size.wrapping_mul(y).wrapping_add(x) as i64, sim_world) else { return 0 };
    super::tile::tile_save(owner, tile, file, rts(m, sim_world).mU19561C, sim_world) as i32
}

/// Resolve the saved terrain or select the configured default.
pub(super) fn pick_default_terrain(
    m: MapHandle,
    saved: bool,
    sim_world: &mut ee_sim::World,
) -> Option<db_media::TerrainIndex> {
    if saved {
        if db_media::terrain_get(fields(m, sim_world).mU195650 as i32).is_none() {
            edit_map(m, |map| map.fields.mU195650 = db_media::default_terrain() as u32, sim_world);
        }
        db_media::terrain_get(fields(m, sim_world).mU195650 as i32)
    } else {
        let t = db_media::default_terrain();
        if t != -1 {
            db_media::terrain_get(t)
        } else {
            None
        }
    }
}

/// The tile's texture table and its terrain type, if available.
pub(super) fn tile_terrain(
    m: MapHandle,
    x: i32,
    y: i32,
    sim_world: &ee_sim::World,
) -> Option<(db_media::TerrainIndex, i32)> {
    let table = db_media::terrain_get(texture_set_id(m, x as u32, y as u32, sim_world) as i32)?;
    Some((table, crate::gamecpp::records::terrain_record(table).mTerrainType))
}

/// SET_TYPE (and the map host's SET_TERRAIN_TYPE): the tile's terrain type.
pub fn map_set_terrain_type(m: MapHandle, x: i32, y: i32, kind: i32, sim_world: &mut ee_sim::World) -> i32 {
    let tile = map_tile(m, x as i64, y as i64, sim_world).expect("installed tile");
    super::tile::tile_set_terrain_type(tile, kind, x, y, m, sim_world);
    0
}

/// SET_DEFAULT: the tile on the default terrain (its texture set, then its type).
pub fn map_save_set_default(
    owner: &crate::sim_world::WorldCell,
    m: MapHandle,
    default: Option<db_media::TerrainIndex>,
    x: i32,
    y: i32,
    sim_world: &mut ee_sim::World,
) -> i32 {
    let set = db_media::terrain_texture_set_id(default);
    let default = default.expect("a default terrain");
    map_set_tile_terrain(owner, m, x, y, set, false, sim_world);
    map_set_terrain_type(
        m,
        x,
        y,
        (crate::gamecpp::records::terrain_record(default).mTerrainType as i64) as i32,
        sim_world,
    )
}

/// FINISH: fresh region tables, the cliffs over the whole map.
pub fn map_save_finish(owner: &crate::sim_world::WorldCell, m: MapHandle, sim_world: &mut ee_sim::World) -> i32 {
    make_regions(owner, m, sim_world);
    let size = rts(m, sim_world).mSize as i64;
    super::map_more::update_cliffs(owner, m, [0, size as i32, 0, size as i32], sim_world);
    0
}

// ---- the map's host for ee_app map.rs (was EEMapHostOp, EEMapHost, EEMapEdit)

fn terrain_type_color_set(color_type: i32) -> i64 {
    super::database::data().terrain_type(color_type as u32 as usize).map_or(0, |t| t.mColorSetID as i64)
}

/// Direct Rust [`MapHost`] implementation for `EEMap`.
pub(super) struct MapIoHost<'a> {
    world: &'a mut ee_sim::World,
    owner: &'a crate::sim_world::WorldCell,
    map: MapHandle,
}
impl MapHost for MapIoHost<'_> {
    fn tile(&mut self, x: i32, y: i32) -> bool {
        super::map::map_tile(self.map, x as i64, y as i64, self.world).is_some()
    }
    fn terrain_type(&mut self, x: i32, y: i32) -> i32 {
        super::map::tile_terrain_type(super::map::map_tile(self.map, x as i64, y as i64, self.world), self.world) as i32
    }
    fn set_terrain_type(&mut self, x: i32, y: i32, terrain_type: i32) {
        map_set_terrain_type(self.map, x, y, terrain_type, self.world);
    }
    fn set_tile_terrain(&mut self, x: i32, y: i32, texture_set: i32, unload: bool) {
        map_set_tile_terrain(self.owner, self.map, x, y, texture_set, unload, self.world);
    }
    fn terrain(&mut self, id: i32) -> Terrain {
        let Some(t) = db_media::terrain_get(id) else {
            return Terrain { texture_set: 0, terrain_type: 0, color_type: 0 };
        };
        Terrain {
            texture_set: db_media::terrain_texture_set_id(Some(t)),
            terrain_type: (crate::gamecpp::records::terrain_record(t).mTerrainType as i64) as i32,
            color_type: (crate::gamecpp::records::terrain_record(t).mColorType as i64) as i32,
        }
    }
    fn color_set(&mut self, color_type: i32) -> u32 {
        terrain_type_color_set(color_type) as u32
    }
    fn cliff(&mut self, id: i32) -> (i32, i32) {
        let cliff = db_media::cliff_fields(id as u32).unwrap_or_default();
        (cliff.mFirstTerrain, cliff.mLastTerrain)
    }
    fn z(&mut self, x: u32, y: u32) -> f32 {
        with_map(self.map, |map| map.terrain.z(x, y), self.world)
    }
    fn normal(&mut self, x: u32, y: u32) -> GeVector {
        with_map(self.map, |map| *map.terrain.point(x, y).normal.expect("a quantized normal"), self.world)
    }
    fn texture_set(&mut self, x: u32, y: u32) -> u32 {
        with_map(self.map, |map| map.terrain.tile(x, y).texture_set_id as u32, self.world)
    }
    fn valid_tile(&mut self, x: u32, y: u32) -> bool {
        with_map(self.map, |map| map.terrain.is_valid_tile(x, y), self.world)
    }
    fn valid_point(&mut self, x: u32, y: u32) -> bool {
        with_map(self.map, |map| map.terrain.is_valid_point(x, y), self.world)
    }
    fn space_tile(&mut self, x: u32, y: u32) -> bool {
        with_map(self.map, |map| map.terrain.is_space_tile(x, y), self.world)
    }
    fn set_color_set(&mut self, x: u32, y: u32, set: u32) {
        edit_map(self.map, |map| map.terrain.set_color_set(x, y, ee_sim::terrain::ColorSetId(set)), self.world)
    }
    fn set_water_color_set(&mut self, x: u32, y: u32) {
        edit_map(self.map, |map| map.terrain.set_water_color_set(x, y), self.world)
    }
}

/// Bind a terrain operation to the dimensions of its own map.
pub(super) fn edit(
    owner: &crate::sim_world::WorldCell,
    map: MapHandle,
    apply: impl FnOnce(&mut MapIoHost<'_>, &EeAppMapDims),
    sim_world: &mut ee_sim::World,
) {
    let dimensions = dims(map, sim_world);
    apply(&mut MapIoHost { owner, map, world: sim_world }, &dimensions)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_four_diagonals_are_map_edges() {
        let map = EeUnitsRtsMapFields { mL195608: 4, mL19560C: 12, mL195610: 4, ..Default::default() };
        for (x, y) in [(2, 2), (6, 6), (2, 6), (6, 2)] {
            assert!(is_edge_tile(&map, x, y));
        }
        assert!(!is_edge_tile(&map, 4, 4));
        assert!(!is_edge_tile(&map, 0, 0));
    }

    #[test]
    fn two_players_share_a_visibility_word() {
        assert_eq!(ee_sim::world::map::words_per_tile(1), 1);
        assert_eq!(ee_sim::world::map::words_per_tile(2), 1);
        assert_eq!(ee_sim::world::map::words_per_tile(3), 2);
        assert_eq!(ee_sim::world::map::words_per_tile(8), 4);
    }

    #[test]
    fn the_ceiling_rounds_up_below_the_value() {
        assert_eq!(ceil_unsigned(64.0 / 3.0), 22);
        assert_eq!(ceil_unsigned(30.0 / 10.0), 3);
        assert_eq!(ceil_unsigned(0.0), 0);
    }
}

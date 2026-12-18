//! The game map's own bodies in Rust (game core lane, round 9; was EEMap.cpp): the destructor's frees and terrain
//! unloads, the tile array and its visibility words, the region tables, the screen line and the tile under a screen
//! point, the ground's pitch and roll, the terrain sets' registration, the tile terrain, the saved tiles, the
//! out-of-sync dump, the save's and the map host's compound operations, the sight capture's tile index. Each C++
//! call or member is a case of EEEffectHost.cpp's `EECore9OpB` ([`super::EeGameCpp`]'s lane B section); the C++
//! methods forward here (`ee_gamecpp_map_*`).
//!
//! Simulation code (RUST_PLAN 2.1): the pitch and roll are the C++'s float operations in its order (the inline
//! `GETransformation::Apply`, `UMArcCos`).

#![allow(clippy::not_unsafe_ptr_arg_deref, clippy::missing_safety_doc)]

use ee_base::math::types::{Ge2DPoint, Ge3DLine, Ge3DPoint, GeVector};
use ee_base::math::um;
use ee_render::gfx::effect_obj::EffectRegions;
use ee_render::renderer::terrain_state::{TerrainRender, TerrainTextureSet, TextureSetId};
use ee_sim::app::map::{self as app_map, tile_count, EeAppMapDims, MapHost, Terrain};
use ee_sim::terrain::TerrainField;
use ee_sim::world::map_fields::{EeUnitsMapFields, EeUnitsRtsMapFields};

use super::db_media;
use super::{fwrite_bytes, P};
use ee_base::fs::FileHandle;

use super::global_objects::{edit_map, edit_tile, with_map, with_tile};
pub(crate) fn rts(m: P) -> EeUnitsRtsMapFields {
    with_map(m, |map| map.rts)
}
fn fields(m: P) -> EeUnitsMapFields {
    with_map(m, |map| map.fields)
}

/// The map's unit regions cleared.
fn free_unit_regions(m: P) {
    edit_map(m, |map| map.clear_unit_regions());
}

/// `gWorld.mMap` (0 before the world has one), from the world views.
pub(crate) fn map_in(sim_world: &ee_sim::World) -> P {
    super::records::PublishedWorld::from_world(sim_world).map
}

pub(crate) fn terrain_in(sim_world: &ee_sim::World) -> &TerrainField {
    &sim_world.map_by_handle(map_in(sim_world) as u64).expect("published world map").terrain
}

pub(crate) fn terrain_mut_in(world: &mut ee_sim::World) -> &mut TerrainField {
    let key = map_in(world);
    &mut world.map_by_handle_mut(key as u64).expect("published world map").terrain
}

/// `gWorld.mNumPlayers`.
pub(crate) fn num_players(sim_world: &ee_sim::World) -> i64 {
    i64::from(super::records::PublishedWorld::from_world(sim_world).count)
}

/// `gWorld.mPlayers[gWorld.mCurrentPlayer]` (0: none).
pub(crate) fn local_player(sim_world: &ee_sim::World) -> P {
    super::records::PublishedWorld::from_world(sim_world).current()
}

#[cfg(test)]
use ee_sim::terrain::ground::is_edge_tile;

/// The map `m`'s `GetTile((unsigned long)x, (unsigned long)y)` (0: off the map).
pub(crate) fn map_tile(m: P, x: i64, y: i64) -> P {
    if m == 0 {
        return 0;
    }
    with_map(m, |map| map.tile(i64::from(x as u32), i64::from(y as u32)).map_or(0, |tile| tile.as_handle() as P))
}

/// `RTSMap::Create` (rts map.rs; the engine half of the map, folded into EEMap): the tile table and the flat mesh.
pub(crate) fn rts_create(
    owner: &crate::sim_world::WorldCell,
    m: P,
    width: i32,
    height: i32,
    players: u32,
    create_tiles: bool,
    sim_world: &mut ee_sim::World,
) {
    release_tile_holders(owner, m, sim_world);
    crate::rts::map::create(
        sim_world.map_by_handle_mut(m as u64).expect("installed map"),
        width,
        height,
        players,
        create_tiles,
    );
}

/// `gWorld.GetUnit(id)` (0: none).
pub(crate) fn world_unit(id: i64, sim_world: &ee_sim::World) -> P {
    crate::rts::world::g_world_unit(id as u32, sim_world) as P
}

pub(crate) fn map_tile_at(m: P, i: i64) -> P {
    with_map(m, |map| map.tile_by_array_index(i as usize).map_or(0, |t| t.as_handle() as P))
}

pub(crate) fn map_rts_tile(m: P, i: i64) -> P {
    with_map(m, |map| map.tile_by_grid_index(i as usize).map_or(0, |t| t.as_handle() as P))
}

pub(crate) fn tile_height(t: P) -> f32 {
    with_tile(t, |tile| tile.height())
}

pub(crate) fn tile_set_terrain_type(t: P, kind: i32) {
    edit_tile(t, |tile| tile.set_terrain_type(kind));
}

/// The tile `t`'s `GetVisibility(player)`.
pub(crate) fn tile_visibility(t: P, player: usize) -> u32 {
    if t == 0 {
        return 0;
    }
    with_tile(t, |tile| tile.visibility(player))
}

/// Snapshot before processing a unit, which can itself update the tile list.
pub(crate) fn tile_units(tile: P) -> impl Iterator<Item = P> {
    let handles = if tile == 0 { Vec::new() } else { with_tile(tile, |tile| tile.unit_snapshot()) };
    handles.into_iter().map(|unit| unit as P)
}

/// `tile->mTerrainType`.
#[cfg_attr(test, allow(dead_code))]
pub(crate) fn tile_terrain_type(t: P) -> i32 {
    with_tile(t, |tile| tile.terrain_type() as i32)
}

/// Keep the visibility word and its player's override together when a caller
/// needs both thresholds. A visibility of one is visible but not explored.
pub(crate) fn player_tile_sight(tile: P, player: P) -> (u32, bool) {
    let r = super::records::presented_player(player).rts;
    (tile_visibility(tile, r.mPlayerID as usize), r.mSeesAll)
}

/// `tile->IsVisibleTo(player)`: the player sees the tile now (its visibility above 0) or sees everything.
#[cfg_attr(test, allow(dead_code))]
pub(crate) fn tile_visible_to(t: P, player: P) -> bool {
    let (visibility, sees_all) = player_tile_sight(t, player);
    visibility > 0 || sees_all
}

/// `player->IsAlly(other)`: the same player, or not its enemy.
pub(crate) fn player_is_ally(player: P, other: P) -> bool {
    use super::records::presented_player;
    other == player || presented_player(player).saved.mEnemies[presented_player(other).rts.mPlayerID as usize] == 0
}

/// `tile->IsSeenBy(player)`: the player explored the tile (its visibility above 1) or sees everything.
pub(crate) fn tile_seen_by(t: P, player: P) -> bool {
    let (visibility, sees_all) = player_tile_sight(t, player);
    visibility > 1 || sees_all
}

/// `tile->mDoppelgangers`: the doppelgangers seen on the tile.
pub(crate) fn tile_doppelgangers(t: P) -> Vec<ee_sim::ids::DoppelgangerId> {
    if t == 0 {
        return Vec::new();
    }
    with_tile(t, |tile| tile.doppelgangers().to_vec())
}

/// Detach one tile list before each sequence of callbacks. A final release
/// can destroy a unit and re-enter the map, so no tile borrow survives it.
fn release_tile_holders(owner: &crate::sim_world::WorldCell, m: P, sim_world: &mut ee_sim::World) {
    let Some(map) = sim_world.map_by_handle(m as u64) else { return };
    for i in 0..map.tile_array_len() {
        let Some(units) = sim_world
            .map_by_handle_mut(m as u64)
            .and_then(|map| map.tile_by_array_index_mut(i))
            .map(|tile| tile.take_units())
        else {
            break;
        };
        for unit in units {
            if unit != 0 {
                ee_sim::units::cu_fwd_view::release_unit_ref_in(owner, unit, sim_world);
            }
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
pub(crate) fn ground_point(m: P, at: &Ge3DPoint) -> Ge3DPoint {
    with_map(m, |map| ee_sim::terrain::ground::ground_point(&map.terrain, at))
}

/// The map's effect regions freed (`delete mEffectRegions`; the map's id is set again after).
fn free_effect_regions(m: P) {
    edit_map(m, |map| EffectRegions::free(map.effect_regions()));
}

/// `mTerrainMesh->GetTextureSetID(x, y)`.
fn texture_set_id(m: P, x: u32, y: u32) -> u32 {
    with_map(m, |map| u32::from(map.terrain.tile(x, y).texture_set_id))
}

/// `EETerrainTable::Get(id)->Load(*mTerrainMesh)` (`Unload` when not `load`).
fn terrain_mesh(render: &mut TerrainRender, id: i64, load: bool) {
    super::db_media::terrain_mesh(db_media::terrain_get(id as i32), render, load);
}

/// The unit and effect region tables made again for the map's size.
fn make_regions(m: P) {
    let size = rts(m).mSize;
    free_unit_regions(m);
    free_effect_regions(m);
    let effect_reg = EffectRegions::create(ceil_unsigned(size as f32 / 10.0) as u32, 10);
    edit_map(m, |map| {
        map.init_unit_regions(ceil_unsigned(size as f32 / 3.0) as u32, 3);
        map.set_effect_regions(Some(effect_reg));
    });
}

/// The map's dimensions for ee_app map.rs.
fn dims(m: P) -> EeAppMapDims {
    let (r, f) = (rts(m), fields(m));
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
pub fn map_destroy(owner: &crate::sim_world::WorldCell, m: P, sim_world: &mut ee_sim::World) {
    if map_in(sim_world) == m {
        crate::rts::frame::release_map(owner);
    }
    let Some(map) = sim_world.map_by_handle_mut(m as u64) else { return };
    map.clear_unit_regions();
    EffectRegions::free(map.effect_regions());
    release_tile_holders(owner, m, sim_world);
    let Some(map) = sim_world.map_by_handle_mut(m as u64) else { return };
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
pub fn map_set_player_count(m: P, players: u32) {
    edit_map(m, |map| map.set_player_count(players as u32));
}

/// EEMap::GetTileCount (ee_app map.rs).
pub fn map_tile_count(m: P) -> u32 {
    tile_count(&dims(m))
}

/// EEMap::CreateMap's body (after its capture scope): the base map, fresh region tables, every tile on the base
/// terrain (ee_app map.rs).
pub fn map_create_map(
    owner: &crate::sim_world::WorldCell,
    m: P,
    width: i32,
    height: i32,
    players: u32,
    sim_world: &mut ee_sim::World,
) {
    rts_create(owner, m, width, height, players, true, sim_world);
    make_regions(m);
    app_map::fill_base_terrain(&mut MapIoHost { owner, map: m }, &dims(m));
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
pub(crate) fn closest_tile(m: P, at: Ge2DPoint) -> (P, i32, i32) {
    let line = screen_line(at);
    let (tx, ty) = if super::global_objects::with_settings(|p| p.mB5D6) {
        let point = line.solve_for_z_point(0.0).map_or(line.start, |(_, pt)| pt);
        with_map(m, |map| map.terrain.closest_tile_to_point(point))
    } else {
        with_map(m, |map| map.terrain.closest_tile_to_line(&line))
    };
    (map_tile(m, tx.into(), ty.into()), tx, ty)
}

/// Prepare the same published map used for visibility, then remove players
/// from the doppelganger manager in slot order within the original capture.
pub fn prepare_save(owner: &crate::sim_world::WorldCell, sim_world: &mut ee_sim::World) {
    use ee_sim::app::sight_capture::Sight;
    crate::sim_world::WorldScope::outputs(sim_world).apply(|scope| {
        let world = scope.view().expect("save world");
        ee_sim::app::sight_capture::whole(
            scope.token(),
            ee_sim::app::sight_capture::map_recording(Some(world.in_arena(sim_world))).as_deref(),
            Sight::PrepareSave,
            0,
            sim_world,
            |sim_world| {
                ee_sim::units::tile_sight_host::prepare_save_in(owner, scope.token(), sim_world);
                for i in 1..world.in_arena(sim_world).map().expect("save map").player_count() as usize {
                    let sweep = {
                        let arena = &*sim_world;
                        let player = world.player_handle(i).unwrap_or(0);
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
fn map_set_tile_terrain(owner: &crate::sim_world::WorldCell, m: P, x: i32, y: i32, set: i32, unload: bool) {
    let mut render = owner.terrain_views.write(m);
    if unload {
        terrain_mesh(&mut render, texture_set_id(m, x as u32, y as u32) as i64, false);
    }
    terrain_mesh(&mut render, set as i64, true);
    let id = db_media::terrain_texture_set_id(db_media::terrain_get(set)) as u32;
    edit_map(m, |map| map.terrain.set_texture_set(x as u32, y as u32, id as u8));
}

/// EEMap::LoadTile: the next tile from the saved game (saves up to 0.46 also carry its terrain).
pub fn map_load_tile(
    owner: &crate::sim_world::WorldCell,
    m: P,
    major: u32,
    minor: u32,
    file: FileHandle,
    x: i32,
    y: i32,
    sim_world: &mut ee_sim::World,
) -> P {
    let next = fields(m).mNextTile;
    let tile = map_tile_at(m, next as i64);
    edit_map(m, |map| map.fields.mNextTile = next.wrapping_add(1));
    if major == 0 && minor <= 0x2e {
        // the terrain (0 when the read fails), then the model, read past
        let mut f = file;
        let terrain = ee_base::fs::FsFile::read_u32(&mut f).unwrap_or(0) as i32;
        let _ = ee_base::fs::FsFile::read_u32(&mut f);
        let t = db_media::terrain_get(terrain);
        if t.is_some() {
            let set = db_media::terrain_texture_set_id(t);
            map_set_tile_terrain(owner, m, x, y, set, true);
        } else {
            map_set_tile_terrain(owner, m, x, y, fields(m).mU195650 as i32, true);
        }
    }
    super::tile::tile_load(owner, tile, (major, minor), file, rts(m).mU19561C, sim_world);
    tile
}

/// EEMap::DumpOutOfSynch: every tile's state to the out-of-sync dump file.
pub fn map_dump(
    owner: &dyn ee_sim::world::game_hooks::GameWorld,
    m: P,
    file: FileHandle,
    sim_world: &mut ee_sim::World,
) {
    fwrite_bytes(
        file,
        b"OUT OF SYNCH DUMP: ************************************************* MAP *********************************\n\n", sim_world
    );
    let size = rts(m).mSize;
    for y in 0..size {
        for x in 0..size {
            let tile = super::map::map_tile(m, x as i64, y as i64);
            if tile == 0 {
                continue;
            }
            let title = format!("Tile X({}), Y({})\n", x, y);
            fwrite_bytes(file, title.as_bytes(), sim_world);
            super::tile::tile_dump(owner, tile, file, rts(m).mU19561C as u32, sim_world);
            fwrite_bytes(file, b"\n", sim_world);
        }
    }
}

/// EEMap::RegisterTerrainSets: every terrain's texture set and every terrain type's colour set registered with the
/// terrain mesh, then the water state and the colour table.
fn map_register_terrain_sets(map: &mut ee_sim::world::Map, render: &mut TerrainRender) {
    let mut colors: Vec<[f32; 3]> = Vec::new();
    let mut set: Vec<u32> = Vec::new();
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
    let types = ee_data::tables::EeDataList::TerrainTypes.count() as u32;
    for j in 0..types {
        let Some(kind) = ee_data::tables::terrain_type(j as usize) else { continue };
        set.clear();
        let (first, last) = ((kind.mFirstColor as i64) as u32, (kind.mLastColor as i64) as i32);
        let mut k = first;
        while (k as i32) <= last {
            set.push(k);
            k = k.wrapping_add(1);
        }
        let id = map.terrain.register_color_set(&set).0;
        ee_data::tables::set_terrain_type_color_set(j as usize, id as i32);
    }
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
    m: P,
    file: FileHandle,
    x: i32,
    y: i32,
    sim_world: &ee_sim::World,
) -> i32 {
    let size = rts(m).mSize;
    let tile = map_rts_tile(m, size.wrapping_mul(y).wrapping_add(x) as i64);
    if tile == 0 {
        return 0;
    }
    super::tile::tile_save(owner, tile, file, rts(m).mU19561C, sim_world) as i32
}

/// Resolve the saved terrain or select the configured default.
pub(super) fn pick_default_terrain(m: P, saved: bool) -> Option<db_media::TerrainIndex> {
    if saved {
        if db_media::terrain_get(fields(m).mU195650 as i32).is_none() {
            edit_map(m, |map| map.fields.mU195650 = db_media::default_terrain() as i32 as u32);
        }
        db_media::terrain_get(fields(m).mU195650 as i32)
    } else {
        let t = db_media::default_terrain() as i32;
        if t != -1 {
            db_media::terrain_get(t)
        } else {
            None
        }
    }
}

/// The tile's texture table and its terrain type, if available.
pub(super) fn tile_terrain(m: P, x: i32, y: i32) -> Option<(db_media::TerrainIndex, i32)> {
    let table = db_media::terrain_get(texture_set_id(m, x as u32, y as u32) as i32)?;
    Some((table, crate::gamecpp::records::terrain_record(table).mTerrainType))
}

/// SET_TYPE (and the map host's SET_TERRAIN_TYPE): the tile's terrain type.
pub fn map_set_terrain_type(m: P, x: i32, y: i32, kind: i32) -> i32 {
    let tile = map_tile(m, x as i64, y as i64);
    super::tile::tile_set_terrain_type(tile, kind, x, y, m);
    0
}

/// SET_DEFAULT: the tile on the default terrain (its texture set, then its type).
pub fn map_save_set_default(
    owner: &crate::sim_world::WorldCell,
    m: P,
    default: Option<db_media::TerrainIndex>,
    x: i32,
    y: i32,
) -> i32 {
    let set = db_media::terrain_texture_set_id(default);
    let default = default.expect("a default terrain");
    map_set_tile_terrain(owner, m, x, y, set, false);
    map_set_terrain_type(m, x, y, (crate::gamecpp::records::terrain_record(default).mTerrainType as i64) as i32)
}

/// FINISH: fresh region tables, the cliffs over the whole map.
pub fn map_save_finish(owner: &crate::sim_world::WorldCell, m: P) -> i32 {
    make_regions(m);
    let size = rts(m).mSize as i64;
    super::map_more::update_cliffs(owner, m, [0, size as i32, 0, size as i32]);
    0
}

// ---- the map's host for ee_app map.rs (was EEMapHostOp, EEMapHost, EEMapEdit)

fn terrain_type_color_set(color_type: i32) -> i64 {
    ee_data::tables::terrain_type(color_type as u32 as usize).map_or(0, |t| t.mColorSetID as i64)
}

/// Direct Rust [`MapHost`] implementation for `EEMap`.
pub(super) struct MapIoHost<'a> {
    owner: &'a crate::sim_world::WorldCell,
    map: P,
}
impl MapHost for MapIoHost<'_> {
    fn tile(&mut self, x: i32, y: i32) -> bool {
        super::map::map_tile(self.map, x as i64, y as i64) != 0
    }
    fn terrain_type(&mut self, x: i32, y: i32) -> i32 {
        super::map::tile_terrain_type(super::map::map_tile(self.map, x as i64, y as i64)) as i32
    }
    fn set_terrain_type(&mut self, x: i32, y: i32, terrain_type: i32) {
        map_set_terrain_type(self.map, x, y, terrain_type);
    }
    fn set_tile_terrain(&mut self, x: i32, y: i32, texture_set: i32, unload: bool) {
        map_set_tile_terrain(self.owner, self.map, x, y, texture_set, unload);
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
        with_map(self.map, |map| map.terrain.z(x, y))
    }
    fn normal(&mut self, x: u32, y: u32) -> GeVector {
        with_map(self.map, |map| *map.terrain.point(x, y).normal.expect("a quantized normal"))
    }
    fn texture_set(&mut self, x: u32, y: u32) -> u32 {
        with_map(self.map, |map| map.terrain.tile(x, y).texture_set_id as u32)
    }
    fn valid_tile(&mut self, x: u32, y: u32) -> bool {
        with_map(self.map, |map| map.terrain.is_valid_tile(x, y))
    }
    fn valid_point(&mut self, x: u32, y: u32) -> bool {
        with_map(self.map, |map| map.terrain.is_valid_point(x, y))
    }
    fn space_tile(&mut self, x: u32, y: u32) -> bool {
        with_map(self.map, |map| map.terrain.is_space_tile(x, y))
    }
    fn set_color_set(&mut self, x: u32, y: u32, set: u32) {
        edit_map(self.map, |map| map.terrain.set_color_set(x, y, ee_sim::terrain::ColorSetId(set)))
    }
    fn set_water_color_set(&mut self, x: u32, y: u32) {
        edit_map(self.map, |map| map.terrain.set_water_color_set(x, y))
    }
}

/// Bind a terrain operation to the dimensions of its own map.
pub(super) fn edit(owner: &crate::sim_world::WorldCell, map: P, apply: impl FnOnce(&mut MapIoHost<'_>, &EeAppMapDims)) {
    apply(&mut MapIoHost { owner, map }, &dims(map))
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

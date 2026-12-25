//! The map's constructors, captured terrain edits, cliff switch, screen picks, load and save.
//! Nearby sight and its TSGT and MAPS captures live in ee_sim.

use ee_base::fs::field_io::FileFieldIo;
use ee_base::fs::GameFile;
use ee_base::math::types::{Ge2DPoint, Ge3DLine, Ge3DPoint};
use ee_sim::app::map as terrain;
use ee_sim::game_ids::TerrainType;
use ee_sim::ids::{HandleKey, MapHandle, TileHandle};
use ee_sim::terrain::raise::{terrain_location_on_line, terrain_tile_on_line, Terrain};
use ee_sim::units::map_save::{map_load, map_save, GridHeader, MapChange, MapIo, MapRecords};

use ee_sim::world::map_fields::EeUnitsRtsMapFields;

use crate::app::map_capture::MapEdit;

use super::map::{
    edit, map_create_map, map_initialize, map_save_finish, map_save_set_default, map_save_tile, map_set_terrain_type,
    screen_line,
};

// ---- the MAPC scope (was ee/EEAppCapture.h's EEAppMapScope: Enter at its start, Leave at its end)

/// An edit between its scope's hooks: the kind, its six arguments and the tile rectangle the hash reads.
fn scoped(
    m: MapHandle,
    kind: MapEdit,
    args: [i32; 6],
    rect: [i32; 4],
    edit: impl FnOnce(&mut ee_sim::World),
    sim_world: &mut ee_sim::World,
) {
    let outer = sim_world.map_edit_scope(edit);
    super::global_objects::with_map(
        m,
        |map| crate::app::map_capture::capture_map_edit(outer, map, kind, args, rect),
        sim_world,
    );
}

/// EEMap::UpdateWater: the four tiles around a vertex re-typed, the vertex's colour set.
fn update_water(owner: &crate::sim_world::WorldCell, map: MapHandle, x: i32, y: i32, sim_world: &mut ee_sim::World) {
    let a = [x, y, 0, 0, 0, 0];
    scoped(
        map,
        MapEdit::UpdateWater,
        a,
        [x - 1, x, y - 1, y],
        |sim_world| edit(owner, map, |h, d| terrain::update_water(h, d, x, y), sim_world),
        sim_world,
    );
}

/// EEMap::CreateMap: a new map of the size on the base terrain.
fn create_map(
    owner: &crate::sim_world::WorldCell,
    map: MapHandle,
    GridHeader { width, height, players }: GridHeader,
    sim_world: &mut ee_sim::World,
) {
    scoped(
        map,
        MapEdit::CreateMap,
        [width, height, players as i32, 0, 0, 0],
        [1, 0, 0, 0],
        |sim_world| map_create_map(owner, map, width, height, players, sim_world),
        sim_world,
    );
}

/// EEMap::PaintTerrainRect: a rectangle painted but for the tiles `left_out`, its vertices recoloured.
pub fn paint_rect(
    owner: &crate::sim_world::WorldCell,
    map: MapHandle,
    area: terrain::PaintRect,
    terrain: i32,
    cliff: i32,
    left_out: &std::collections::BTreeSet<[i32; 2]>,
    sim_world: &mut ee_sim::World,
) {
    let terrain::PaintRect { left, right, top, bottom } = area;
    let a = [left, right, top, bottom, terrain, cliff];
    scoped(
        map,
        MapEdit::PaintTerrainRect,
        a,
        [left, right, bottom, top],
        |sim_world| {
            edit(owner, map, |h, d| terrain::paint_terrain_rect(h, d, area, terrain, cliff, left_out), sim_world)
        },
        sim_world,
    );
}

/// EEMap::PaintTerrain: a tile's terrain and the textures of it and its lower-left neighbours.
pub fn paint(
    owner: &crate::sim_world::WorldCell,
    map: MapHandle,
    [x, y]: [i32; 2],
    terrain: i32,
    sim_world: &mut ee_sim::World,
) {
    let a = [x, y, terrain, 0, 0, 0];
    scoped(
        map,
        MapEdit::PaintTerrain,
        a,
        [x - 1, x, y - 1, y],
        |sim_world| {
            edit(
                owner,
                map,
                |h, d| terrain::paint_terrain(h, d, ee_base::sparse::TilePoint { x, y }, terrain),
                sim_world,
            )
        },
        sim_world,
    );
}

/// EEMap::UpdateCliffs: the steep tiles of a rectangle made cliffs.
pub fn update_cliffs(
    owner: &crate::sim_world::WorldCell,
    map: MapHandle,
    area: terrain::CliffBounds,
    sim_world: &mut ee_sim::World,
) {
    let terrain::CliffBounds { left, right, bottom, top } = area;
    let a = [left, right, bottom, top, 0, 0];
    scoped(
        map,
        MapEdit::UpdateCliffs,
        a,
        [left - 1, right, bottom - 1, top],
        |sim_world| edit(owner, map, |h, d| terrain::update_cliffs(h, d, area), sim_world),
        sim_world,
    );
}

/// EEMap::RemoveFlatCliffs: the cliffs of a rectangle no longer steep back on the base terrain.
pub fn remove_flat_cliffs(
    owner: &crate::sim_world::WorldCell,
    map: MapHandle,
    area: terrain::CliffBounds,
    sim_world: &mut ee_sim::World,
) {
    let terrain::CliffBounds { left, right, bottom, top } = area;
    let a = [left, right, bottom, top, 0, 0];
    scoped(
        map,
        MapEdit::RemoveFlatCliffs,
        a,
        [left - 1, right, bottom - 1, top],
        |sim_world| edit(owner, map, |h, d| terrain::remove_flat_cliffs(h, d, area), sim_world),
        sim_world,
    );
}

/// Whether a cliff terrain index names a cliff table (`GetNumCliffTerrains`, `sCliffTable`).
fn cliff_valid(index: u32) -> bool {
    index < super::db_media::cliff_count() && super::db_media::cliff_fields(index).is_some()
}

/// A cliff terrain to switch to: a bad one (a random map script without CliffTexture passes -1) is the first.
fn cliff_or_first(cliff: i32, valid: impl FnOnce(u32) -> bool, first: impl FnOnce() -> i32) -> i32 {
    if cliff < 0 || !valid(cliff as u32) {
        first()
    } else {
        cliff
    }
}

/// EEMap::SetCliffTexture: another cliff terrain, the cliffs re-detected over the whole map. Fixed: the original
/// indexed the cliff table at [-1] for a script without CliffTexture; as Load does with a bad saved index, it takes
/// the first cliff terrain.
pub fn set_cliff_texture(
    owner: &crate::sim_world::WorldCell,
    map: MapHandle,
    cliff: i32,
    sim_world: &mut ee_sim::World,
) {
    let cliff = cliff_or_first(cliff, cliff_valid, super::db_media::first_cliff_terrain);
    scoped(
        map,
        MapEdit::SetCliffTexture,
        [cliff, 0, 0, 0, 0, 0],
        [1, 0, 0, 0],
        |sim_world| {
            super::global_objects::edit_map(map, |m| m.fields.u19565c = cliff as u32, sim_world);
            let size = super::map::rts(map, sim_world).size;
            update_cliffs(owner, map, terrain::CliffBounds::square(size), sim_world);
        },
        sim_world,
    );
}

/// Set up the base terrain and render resources before publishing the map.
/// The grid constructor requires an installed handle for its terrain edits.
fn alloc_map_base(
    owner: &crate::sim_world::WorldCell,
    terrain: Option<i32>,
    sim_world: &mut ee_sim::World,
) -> (MapHandle, std::sync::Arc<ee_sim::world::game_hooks::SharedWorld>) {
    let mut map = Box::new(ee_sim::world::Map::new(0.40824828f32));
    let mut render = ee_render::renderer::terrain_state::TerrainRender::new();
    // The ground's shades, which only drawing reads: one pattern per game, so that its saves are equal (the original
    // took the clock). Mixed, or the shades would follow the heights, a fractal of the same seed.
    // MAPC and MMPX captures pin the visual seed even when the variable is empty.
    let seed = if std::env::var_os("EE_SIM_CAPTURE").is_some() {
        1
    } else {
        crate::ui_runtime::ui_objects::ui().map_or(0, |ui| ui.seed()) ^ 0x5bd1_e995
    };
    map.terrain = ee_sim::terrain::TerrainField::new(seed);
    // The empty constructor sets the default before Initialize resets it.
    // The grid constructor installs its explicit terrain after Initialize.
    if terrain.is_none() {
        map.fields.u195650 = super::db_media::default_terrain() as u32;
    }
    map_initialize(&mut map, &mut render);
    if let Some(terrain) = terrain {
        map.fields.u195650 = terrain as u32;
    }
    let (handle, session) = {
        let w = &mut *sim_world;
        (w.install_map(map), w.shared.clone())
    };
    owner.terrain_views.attach(handle, render);
    (handle, session)
}

/// Allocates and constructs an empty `Map` owned by `owner`'s `ee_sim::World`.
pub fn map_new_empty(owner: &crate::sim_world::WorldCell, sim_world: &mut ee_sim::World) -> MapHandle {
    alloc_map_base(owner, None, sim_world).0
}

/// Allocates and constructs a `Map(width, height, players, terrain)` owned by `owner`'s `ee_sim::World`.
pub fn map_new(
    owner: &crate::sim_world::WorldCell,
    grid: GridHeader,
    terrain: i32,
    sim_world: &mut ee_sim::World,
) -> (MapHandle, std::sync::Arc<ee_sim::world::game_hooks::SharedWorld>) {
    let (map, session) = alloc_map_base(owner, Some(terrain), sim_world);
    create_map(owner, map, grid, sim_world);
    sim_world.map_by_handle_mut(map).expect("newly installed map").fields.u19565c =
        super::db_media::first_cliff_terrain() as u32;
    (map, session)
}

/// Destroys and frees the `Map` owned by `owner`'s `ee_sim::World`.
pub fn map_delete(owner: &crate::sim_world::WorldCell, map: MapHandle, sim_world: &mut ee_sim::World) {
    super::map::map_destroy(owner, map, sim_world);
    // the map itself, not whichever was installed last (a game state's and a world's live at once)
    let _ = {
        let w = &mut *sim_world;
        w.remove_map(map)
    };
}

// ---- the terrain edits' and picks' host (ee_sim terrain/raise.rs; scenario/RTS 5: was EEMap.cpp's EEMapRaiseOps)

/// Brush operations on a world-owned map.
struct RaiseTiles<'a>(MapHandle, &'a crate::sim_world::WorldCell, &'a mut ee_sim::World);

// A water update or unit settlement may look up this map again. Keep each
// terrain borrow inside the operation that uses it.
impl Terrain for RaiseTiles<'_> {
    fn valid_point(&self, x: u32, y: u32) -> bool {
        crate::rts::map::read_terrain(self.0, |t| t.is_valid_point(x, y), self.2)
    }
    fn valid_tile(&self, x: u32, y: u32) -> bool {
        crate::rts::map::read_terrain(self.0, |t| t.is_valid_tile(x, y), self.2)
    }
    fn z(&self, x: u32, y: u32) -> f32 {
        crate::rts::map::read_terrain(self.0, |t| t.z(x, y), self.2)
    }
    fn set_z(&mut self, x: u32, y: u32, z: f32) {
        super::global_objects::edit_map(self.0, |m| m.terrain.set_z(x, y, z), self.2)
    }
    fn set_water(&mut self, x: u32, y: u32, water: bool) {
        super::global_objects::edit_map(self.0, |m| m.terrain.set_is_water(x, y, water), self.2)
    }
    fn vertex_normal(&mut self, x: u32, y: u32) {
        super::global_objects::edit_map(self.0, |m| m.terrain.compute_vertex_normal(x, y), self.2)
    }
    fn shorelines(&mut self, x: u32, y: u32) {
        super::global_objects::edit_map(self.0, |m| m.terrain.compute_shorelines(x, y), self.2)
    }

    fn has_tile(&self, x: u32, y: u32) -> bool {
        super::map::map_tile(self.0, x.into(), y.into(), self.2).is_some()
    }
    fn settle_tile(&mut self, x: u32, y: u32, height: f32) {
        let world = &mut *self.2;
        let Some(tile) = world.map_by_handle_mut(self.0).and_then(|map| map.tile_mut(x.into(), y.into())) else {
            return;
        };
        tile.set_height(height);
        for unit in tile.unit_snapshot() {
            ee_sim::units::cu_more::game::place_unit_on_ground(world, Some(unit));
        }
    }
    fn update_water(&mut self, x: i32, y: i32) {
        update_water(self.1, self.0, x, y, self.2)
    }
}

/// A screen ray can intersect the mesh outside the playable tile grid.
/// Preserve the intersection even when there is no tile at that point.
pub(crate) fn pick_tile(
    camera: &ee_render::camera::GameCamera,
    map: impl HandleKey<MapHandle>,
    point: Ge2DPoint,
    water: bool,
    sim_world: &ee_sim::World,
) -> (Option<TileHandle>, Option<(i32, i32)>) {
    super::global_objects::with_map(
        map,
        |map| {
            terrain_tile_on_line(
                &map.terrain,
                |x, y| map.tile(x.into(), y.into()).and_then(|t| t.key()),
                &screen_line(camera, point),
                water,
            )
        },
        sim_world,
    )
}

pub(crate) fn location_on_line(
    map: impl HandleKey<MapHandle>,
    line: &Ge3DLine,
    water: bool,
    sim_world: &ee_sim::World,
) -> (Option<TileHandle>, Option<Ge3DPoint>) {
    super::global_objects::with_map(
        map,
        |map| {
            terrain_location_on_line(
                &map.terrain,
                |x, y| map.tile(x.into(), y.into()).and_then(|t| t.key()),
                line,
                water,
            )
        },
        sim_world,
    )
}

pub(crate) fn location_at(
    camera: &ee_render::camera::GameCamera,
    map: impl HandleKey<MapHandle>,
    at: Ge2DPoint,
    water: bool,
    sim_world: &ee_sim::World,
) -> (Option<TileHandle>, Option<Ge3DPoint>) {
    location_on_line(map, &screen_line(camera, at), water, sim_world)
}

/// Bounds are left, right, top, bottom. The terrain pass expands them in place.
pub(crate) fn raise(
    owner: &crate::sim_world::WorldCell,
    map: MapHandle,
    bounds: &mut [i32; 4],
    [height, slope, edge_height, edge_slope]: [f32; 4],
    raise: bool,
    world: &mut ee_sim::World,
) {
    // The two spread counters are scratch space for the current brush stroke.
    let mut counters = EeUnitsRtsMapFields::default();
    ee_sim::terrain::raise::raise(
        &mut RaiseTiles(map, owner, world),
        &mut counters,
        bounds,
        height,
        slope,
        edge_height,
        edge_slope,
        raise,
    );
    let fields = &mut world.map_by_handle_mut(map).expect("terrain edit on installed map").rts;
    fields.l195600 = counters.l195600;
    fields.l195604 = counters.l195604;
}

// ---- Load and Save (ee_units map_save.rs over the records and the operations below)

/// The map and terrain tables used during one load or save.
struct MapTransfer<'f> {
    owner: &'static crate::sim_world::WorldCell,
    map: MapHandle,
    file: &'f mut GameFile,
    major: u32,
    minor: u32,
    default: Option<super::db_media::TerrainIndex>,
    terrain: Option<super::db_media::TerrainIndex>,
}

fn context<'f>(
    owner: &'static crate::sim_world::WorldCell,
    map: MapHandle,
    file: &'f mut GameFile,
    major: u32,
    minor: u32,
) -> MapTransfer<'f> {
    MapTransfer { owner, map, file, major, minor, default: None, terrain: None }
}

/// EEMap::Load: the map, its base terrain, characteristics and cliff terrain.
pub fn load(
    owner: &'static crate::sim_world::WorldCell,
    map: MapHandle,
    file: &mut GameFile,
    major: u32,
    minor: u32,
    sim_world: &mut ee_sim::World,
) -> ee_base::fs::Result<()> {
    let mut c = context(owner, map, file, major, minor);
    map_load(&mut c, major, minor, sim_world)
}

/// EEMap::Save: the map, its base terrain, characteristics and cliff terrain; the first error.
pub fn save(
    owner: &'static crate::sim_world::WorldCell,
    map: MapHandle,
    file: &mut GameFile,
    major: u32,
    minor: u32,
    sim_world: &ee_sim::World,
) -> ee_base::fs::Result<()> {
    let mut c = context(owner, map, file, major, minor);
    map_save(&mut c, sim_world)
}

impl ee_sim::units::save_prim::SaveIo for MapTransfer<'_> {
    fn remaining_bytes(&self) -> Option<usize> {
        ee_sim::units::save_prim::SaveIo::remaining_bytes(&*self.file)
    }

    fn transfer(&mut self, field: ee_sim::units::save_prim::Primitive<'_>) -> ee_base::fs::Result<()> {
        ee_sim::units::save_prim::SaveIo::transfer(self.file, field)
    }
}
impl MapIo for MapTransfer<'_> {
    fn records(&self, sim_world: &ee_sim::World) -> MapRecords {
        {
            let world = sim_world;
            let map = world.map_by_handle(self.map).expect("map save requires its installed map");
            MapRecords::capture(&map.rts, &map.fields)
        }
    }
    fn apply(&mut self, change: MapChange, sim_world: &mut ee_sim::World) {
        {
            let world = &mut *sim_world;
            let map = world.map_by_handle_mut(self.map).expect("map load requires its installed map");
            change.apply(&mut map.rts, &mut map.fields)
        }
    }
    fn create_map(&mut self, GridHeader { width, height, players }: GridHeader, sim_world: &mut ee_sim::World) {
        super::map::rts_create(self.owner, self.map, width, height, players, false, sim_world);
    }
    fn load_tile(&mut self, [x, y]: [i32; 2], present: bool, sim_world: &mut ee_sim::World) {
        let idx = if present {
            let tile =
                super::map::map_load_tile(self.owner, self.map, (self.major, self.minor), self.file, [x, y], sim_world);
            super::global_objects::with_map(self.map, |m| m.array_index_of_handle(tile), sim_world)
        } else {
            None
        };
        super::global_objects::edit_map(self.map, |m| m.set_grid_slot(x as usize, y as usize, idx), sim_world);
    }
    fn save_tile(&mut self, [x, y]: [i32; 2], sim_world: &ee_sim::World) -> ee_base::fs::Result<()> {
        map_save_tile(self.map, self.file, x, y, sim_world)
    }
    fn load_mesh(&mut self, sim_world: &mut ee_sim::World) -> ee_base::fs::Result<()> {
        let valid = self.owner.terrain_views.read(self.map).valid_texture_sets();
        super::global_objects::edit_map(
            self.map,
            |m| m.terrain.load(&mut FileFieldIo(&mut *self.file), &valid),
            sim_world,
        )
    }
    fn save_mesh(&mut self, sim_world: &ee_sim::World) -> ee_base::fs::Result<()> {
        crate::rts::map::read_terrain(self.map, |t| t.save(&mut FileFieldIo(&mut *self.file)), sim_world)
    }
    fn choose_default(&mut self, saved: bool, sim_world: &mut ee_sim::World) {
        self.default = super::map::pick_default_terrain(self.map, saved, sim_world);
    }
    fn valid_tile(&self, [x, y]: [i32; 2], sim_world: &ee_sim::World) -> bool {
        crate::rts::map::read_terrain(self.map, |t| t.is_valid_tile(x as u32, y as u32), sim_world)
    }
    fn select_terrain(&mut self, [x, y]: [i32; 2], sim_world: &ee_sim::World) -> Option<TerrainType> {
        let table = super::map::tile_terrain(self.map, x, y, sim_world);
        self.terrain = table.map(|(id, _)| id);
        table.map(|(_, kind)| kind)
    }
    fn space_tile(&self, [x, y]: [i32; 2], sim_world: &ee_sim::World) -> bool {
        crate::rts::map::read_terrain(self.map, |t| t.is_space_tile(x as u32, y as u32), sim_world)
    }
    fn set_terrain_type(&mut self, [x, y]: [i32; 2], terrain_type: TerrainType, sim_world: &mut ee_sim::World) {
        map_set_terrain_type(self.map, x, y, terrain_type, sim_world);
    }
    fn load_selected_terrain(&mut self) {
        let mut render = self.owner.terrain_views.write(self.map);
        super::db_media::terrain_mesh(self.terrain, &mut render, true);
    }
    fn apply_default(&mut self, [x, y]: [i32; 2], sim_world: &mut ee_sim::World) {
        map_save_set_default(self.owner, self.map, self.default, x, y, sim_world);
    }
    fn valid_cliff(&self, id: u32) -> bool {
        cliff_valid(id)
    }
    fn first_cliff(&self) -> u32 {
        super::db_media::first_cliff_terrain() as u32
    }
    fn finish_load(&mut self, sim_world: &mut ee_sim::World) {
        map_save_finish(self.owner, self.map, sim_world);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bad_cliff_terrain_is_the_first() {
        assert_eq!(cliff_or_first(-1, |_| panic!("not asked"), || 3), 3);
        assert_eq!(cliff_or_first(5, |_| false, || 3), 3);
        assert_eq!(cliff_or_first(5, |i| i == 5, || 3), 5);
    }

    #[test]
    fn map_transfers_start_without_a_prior_terrain_selection() {
        let map = MapHandle::from_raw(3).unwrap();
        let mut file = super::super::persistent::MemFile::new(64, 1);
        let c = context(crate::sim_world::cell(), map, file.file(), 0, 239);
        assert_eq!((c.map, c.major, c.minor), (map, 0, 239));
        assert!(c.default.is_none() && c.terrain.is_none());
    }
}

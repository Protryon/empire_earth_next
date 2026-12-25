//! Decode the current native diamond before attaching any saved unit or AI
//! links. The map chunk contains visibility, heights and images. The logical
//! tile types come from the end of the world chunk, after path searches.
use super::{
    super::{restore_forests, ForestLayout, NativeRoster, NativeStart},
    native_images::{read_image, NativeImage},
    NativeSetup, Phase,
};
use crate::game_ids::TerrainType;
use crate::rmap::kinds::MapCharacteristics;
use crate::save_versions::SaveVersion;
use crate::{
    astar::{cm::EeAStarCmRecord, pm},
    ids::PlayerId,
    units::{map_save::diamond_rows, save_prim::NativeFields, tick_driver::offline::terrain},
    world::Map,
};
use ee_base::fs::field_io::BufferIo;

pub(super) struct TerrainInputs {
    pub(super) tail: Option<super::super::native_roster::NativeWorldTail>,
    pub(super) images: Vec<NativeImage>,
}

pub struct NativeTerrain {
    map: Box<Map>,
    images: Vec<NativeImage>,
}

impl NativeTerrain {
    /// Decode chunk 4 and the TileTypes suffix of chunk 7. The suffix may
    /// follow the entire chunk or just the unsampled tail after NativeRoster.
    pub fn decode(map_chunk: &[u8], world_chunk: &[u8], version: SaveVersion) -> Result<Self, &'static str> {
        Self::read_map(map_chunk, version, |map| restore_types(map, world_chunk))
    }

    /// NativeRoster consumed the variable-length world prefix. Campaign
    /// messages can follow TileTypes, so the grid must be read forwards.
    pub fn from_suffix(map_chunk: &[u8], suffix: &[u8], version: SaveVersion) -> Result<Self, &'static str> {
        Self::read_map(map_chunk, version, |map| restore_suffix(map, suffix))
    }

    fn read_map(
        map_chunk: &[u8],
        version: SaveVersion,
        types: impl FnOnce(&mut Map) -> Result<(), &'static str>,
    ) -> Result<Self, &'static str> {
        if !super::NativeHeader::supports(version) {
            return Err("unsupported native terrain version");
        }
        let mut input = NativeFields(map_chunk);
        let width = input.number()? as i32;
        let height = input.number()? as i32;
        let players = input.number()?;
        let side = width.checked_add(height).ok_or("oversized native map")?;
        if width <= 0 || height <= 0 || side > 0x4000 || !(1..=PlayerId::MAX_SLOTS).contains(&(players as usize)) {
            return Err("invalid native map dimensions");
        }
        let rows = diamond_rows(side, height);
        let used = rows.iter().map(|&(left, right)| (right - left + 1) as usize).sum::<usize>();
        let count = (side * side) as usize;
        // RTSMap::Create also reserves the unused corners. Bound the square
        // allocation before reading any variable-length image payloads.
        if count > input.0.len() || used > input.0.len() / (8 + 4 * players.div_ceil(2) as usize) {
            return Err("truncated native tile grid");
        }
        let mut map = Box::new(Map::new(0.40824828));
        map.configure_dimensions(crate::world::map::GridHeader { width, height, players });
        map.rts.b195620 = true;
        map.rts.f1955f8 = 84.;
        map.rts.f1955fc = 42.;
        map.reserve_tiles(count);
        map.reset_grid(count);
        let mut images = Vec::new();
        for (y, (left, right)) in rows.into_iter().enumerate() {
            for x in left..=right {
                let z = f32::from_bits(input.number()?);
                if !z.is_finite() {
                    return Err("nonfinite native tile height");
                }
                let (index, _) = map.take_next_tile(z).ok_or("invalid native tile count")?;
                map.set_grid_slot(x as usize, y, Some(index));
                let tile = map.tile_by_array_index_mut(index as usize).ok_or("missing native tile")?;
                for word in tile.visibility_words_mut() {
                    *word = input.number()?;
                }
                for _ in 0..input.number()? {
                    images.push(read_image(&mut input.0, index, version)?);
                }
            }
        }

        // Check both mesh dimensions before TerrainField allocates its rows.
        let mut size = NativeFields(input.0);
        if size.number()? as i32 != width || size.number()? as i32 != height {
            return Err("native mesh dimensions disagree");
        }
        let mut mesh = BufferIo::reader(input.0.to_vec());
        // Native texture IDs are inputs, independent of renderer registration.
        map.terrain.load(&mut mesh, &[1; 256]).map_err(|_| "invalid native terrain mesh")?;
        if map.terrain.point_rows().iter().flat_map(|row| &row.items).any(|p| !p.z.is_finite()) {
            return Err("nonfinite native mesh height");
        }
        input.0 = &input.0[mesh.position..];
        map.fields.u195650 = input.number()?;
        map.fields.map_characteristics = MapCharacteristics::from_bits(input.number()?);
        map.fields.u19565c = input.number()?;
        if !input.0.is_empty() {
            return Err("trailing native map bytes");
        }
        types(&mut map)?;
        map.init_unit_regions((side as u32).div_ceil(3), 3);
        Ok(Self { map, images })
    }

    pub fn map(&self) -> &Map {
        &self.map
    }
}

fn restore_suffix(map: &mut Map, suffix: &[u8]) -> Result<(), &'static str> {
    let mut input = NativeFields(suffix);
    if input.number()? as i32 != map.rts.size {
        return Err("native tile type dimensions disagree");
    }
    let mut start = 0;
    while start < map.grid_len() {
        let count = input.number()? as usize;
        let kind = input.number()? as i32;
        if count == 0 || count > map.grid_len() - start {
            return Err("invalid native tile run");
        }
        for i in start..start + count {
            match map.tile_by_grid_index_mut(i) {
                Some(tile) if kind >= 0 => tile.set_terrain_type(TerrainType::new(kind)),
                None if kind == -1 => {}
                _ => return Err("native tile type outside diamond"),
            }
        }
        start += count;
    }
    // Chat log and main form blink flags are presentation state only.
    for _ in 0..input.number()? {
        input.number()?; // kind
        input.text()?; // sender
        input.take::<12>().ok_or("truncated chat colour")?;
        input.text()?; // message
        input.number()?; // time
    }
    input.flag()?;
    input.flag()?;
    if !input.0.is_empty() {
        return Err("trailing native world bytes");
    }
    Ok(())
}

// Walk backwards from the six fixed trailer bytes. Consume exactly one
// grid, then require its saved side, without scanning unrelated sections.
fn restore_types(map: &mut Map, world: &[u8]) -> Result<(), &'static str> {
    let mut tail = world.split_last_chunk::<6>().ok_or("missing native world trailer")?.0;
    let mut end = map.grid_len();
    while end > 0 {
        let (rest, bytes) = tail.split_last_chunk::<8>().ok_or("truncated native tile types")?;
        let mut run = NativeFields(bytes);
        let count = run.number()? as usize;
        let kind = run.number()? as i32;
        if count == 0 || count > end {
            return Err("invalid native tile run");
        }
        for i in end - count..end {
            match map.tile_by_grid_index_mut(i) {
                Some(tile) if kind >= 0 => tile.set_terrain_type(TerrainType::new(kind)),
                None if kind == -1 => {}
                _ => return Err("native tile type outside diamond"),
            }
        }
        end -= count;
        tail = rest;
    }
    if !tail.ends_with(&map.rts.size.to_le_bytes()) {
        return Err("native tile type dimensions disagree");
    }
    Ok(())
}

impl NativeSetup {
    /// Consume only a fresh player candidate. Any failure drops the complete
    /// private setup, including partially registered areas or physics state.
    pub fn stage_terrain(
        mut self,
        terrain: NativeTerrain,
        roster: &NativeRoster,
        start: &NativeStart,
    ) -> Result<Self, &'static str> {
        let world = &mut self.world;
        if self.phase != Phase::Players || world.map().is_some() || world.path_manager.is_some() {
            return Err("native terrain requires fresh players");
        }
        if terrain.map.player_count() < self.pending.seats.count as u64 {
            return Err("native terrain missing player visibility");
        }
        world.install_map(terrain.map);
        world.area_ids = start.area_ids;
        super::native_areas::stage_areas(world, &self.pending, roster)?;
        let mut regions = EeAStarCmRecord::new();
        let restored =
            regions.restore_loaded_in(world, &roster.continents).ok_or("invalid native continent regions")?;
        if !restored.all_player_areas_matched() {
            return Err("native area serial mismatch");
        }
        regions.finish_region_restore(restored);
        if !restore_forests(world, Some(&regions), &start.forests, ForestLayout::Saved) {
            return Err("native forest renewal mismatch");
        }
        terrain::routes(world, &regions)?;
        pm::install_standalone(world, regions);
        // StartGame retries pending unit routes with fresh history. The
        // saved request cursor and region clock return on the first tick.
        start.paths.validate_native(world).map_err(|_| "invalid native path schedule")?;
        if pm::LoadedPaths::Running(start.paths.clone()).install(world) != 0 {
            return Err("native path manager unavailable");
        }
        self.restore_schedule(start.schedule)?;
        self.terrain = Some(TerrainInputs { images: terrain.images, tail: Some(roster.tail.clone()) });
        Ok(self)
    }

    pub fn map(&self) -> Option<&Map> {
        self.world.map()
    }

    pub fn transport_counters(&self) -> [u32; 8] {
        self.counters
    }
}

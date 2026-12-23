//! `RTSTile`'s bodies (LLE round 8, from `src/RTS Engine/Map/RTSTile.cpp`; Phase 3 WP-C: backed by
//! `ee_sim::world::Tile`): a tile's saved height and visibility words, its dump, and
//! its unit list operations. Simulation code (the oracle and the saves).

use ee_base::fs::FileHandle;
#[cfg(not(test))]
use ee_base::fs::ResultCode as _;
use ee_sim::ids::TileHandle;

/// Tile operations for [`load`], [`save`], and [`dump`].
pub trait TileCpp {
    fn terrain_type(&mut self, tile: TileHandle, sim_world: &ee_sim::World) -> i32;
    fn visibility_word(&mut self, tile: TileHandle, index: usize, sim_world: &ee_sim::World) -> u32;
    fn height(&mut self, tile: TileHandle, sim_world: &ee_sim::World) -> f32;
    fn set_height(&mut self, tile: TileHandle, value: f32, sim_world: &mut ee_sim::World);
    fn read_float(&mut self, file: FileHandle, out: &mut f32) -> i32;
    fn write_float(&mut self, file: FileHandle, value: f32) -> i32;
    fn read_visibility(
        &mut self,
        tile: TileHandle,
        file: FileHandle,
        bytes: &u32,
        sim_world: &mut ee_sim::World,
    ) -> i32;
    fn write_visibility(&mut self, tile: TileHandle, file: FileHandle, bytes: &u32, sim_world: &ee_sim::World) -> i32;
    fn write_line(&mut self, file: FileHandle, line: &str, sim_world: &mut ee_sim::World);
}

#[cfg(not(test))]
use crate::gamecpp::global_objects::{edit_tile, with_tile};
/// The calls [`TileCpp`] answers in Rust over [`ee_sim::world::Tile`], the C++ file through
/// [`CppFile`], and the dump's lines through the game's shared file writer.
#[cfg(not(test))]
impl TileCpp for ee_base::seam::Live {
    fn terrain_type(&mut self, tile: TileHandle, sim_world: &ee_sim::World) -> i32 {
        with_tile(tile, |t| t.terrain_type() as i32, sim_world)
    }
    fn visibility_word(&mut self, tile: TileHandle, index: usize, sim_world: &ee_sim::World) -> u32 {
        with_tile(tile, |t| t.visibility_words()[index], sim_world)
    }
    fn height(&mut self, tile: TileHandle, sim_world: &ee_sim::World) -> f32 {
        with_tile(tile, |t| t.height, sim_world)
    }
    fn set_height(&mut self, tile: TileHandle, value: f32, sim_world: &mut ee_sim::World) {
        edit_tile(tile, |t| t.height = value, sim_world);
    }
    fn read_float(&mut self, file: FileHandle, out: &mut f32) -> i32 {
        ee_base::fs::FsFile::read_f32(&mut { file }).store_in(out)
    }
    fn write_float(&mut self, file: FileHandle, value: f32) -> i32 {
        ee_base::fs::FsWrite::write_f32(&mut { file }, value).code()
    }
    fn read_visibility(
        &mut self,
        tile: TileHandle,
        file: FileHandle,
        bytes: &u32,
        sim_world: &mut ee_sim::World,
    ) -> i32 {
        let mut buf = vec![0u8; *bytes as usize];
        let status = file.read_text(&mut buf).code();
        edit_tile(
            tile,
            |t| {
                let words = t.visibility_words_mut();
                let (chunks, _) = buf.as_chunks::<4>();
                for (dst, chunk) in words.iter_mut().zip(chunks) {
                    *dst = u32::from_le_bytes(*chunk);
                }
            },
            sim_world,
        );
        status as i32
    }
    fn write_visibility(&mut self, tile: TileHandle, file: FileHandle, bytes: &u32, sim_world: &ee_sim::World) -> i32 {
        let buf = with_tile(
            tile,
            |t| {
                let words = t.visibility_words();
                let mut buf = Vec::with_capacity(*bytes as usize);
                for &w in words {
                    buf.extend_from_slice(&w.to_le_bytes());
                }
                buf.truncate(*bytes as usize);
                buf
            },
            sim_world,
        );
        let status = file.write_text(&buf).code();
        status as i32
    }
    fn write_line(&mut self, file: FileHandle, line: &str, sim_world: &mut ee_sim::World) {
        crate::gamecpp::fwrite_bytes(file, line.as_bytes(), sim_world);
    }
}

#[cfg(test)]
impl TileCpp for ee_base::seam::Fake {
    fn terrain_type(&mut self, _: TileHandle, _sim_world: &ee_sim::World) -> i32 {
        self.next("terrain_type") as i32
    }
    fn visibility_word(&mut self, _: TileHandle, _: usize, _sim_world: &ee_sim::World) -> u32 {
        self.next("visibility_word") as u32
    }
    fn height(&mut self, _: TileHandle, _sim_world: &ee_sim::World) -> f32 {
        f32::from_bits(self.next("height") as u32)
    }
    fn set_height(&mut self, _: TileHandle, _: f32, _sim_world: &mut ee_sim::World) {}
    fn read_float(&mut self, _: FileHandle, _: &mut f32) -> i32 {
        self.next("read_float") as i32
    }
    fn write_float(&mut self, _: FileHandle, _: f32) -> i32 {
        self.next("write_float") as i32
    }
    fn read_visibility(&mut self, _: TileHandle, _: FileHandle, _: &u32, _sim_world: &mut ee_sim::World) -> i32 {
        self.next("read_visibility") as i32
    }
    fn write_visibility(&mut self, _: TileHandle, _: FileHandle, _: &u32, _sim_world: &ee_sim::World) -> i32 {
        self.next("write_visibility") as i32
    }
    fn write_line(&mut self, _: FileHandle, line: &str, _sim_world: &mut ee_sim::World) {
        self.log.push(line.to_owned());
    }
}

const OK: i32 = 0;

/// `GetVisibility`: player `id`'s count, two 16-bit entries a word, its low byte.
fn visibility_of<C: TileCpp>(c: &mut C, tile: TileHandle, id: u32, sim_world: &ee_sim::World) -> u32 {
    let w = c.visibility_word(tile, (id >> 1) as usize, sim_world);
    (w >> ((id & 1) << 4)) & 0xff
}

/// The visibility words' bytes for `players` (two players a word).
fn visibility_bytes(players: u32) -> u32 {
    ((players >> 1) + (players & 1)) * 4
}

/// `RTSTile::Load`: the height, then the visibility words.
pub fn load<C: TileCpp>(
    c: &mut C,
    tile: TileHandle,
    file: FileHandle,
    players: u32,
    sim_world: &mut ee_sim::World,
) -> i32 {
    let mut height = 0.0f32;
    let r = c.read_float(file, &mut height);
    if r != OK {
        return r;
    }
    c.set_height(tile, height, sim_world);
    let bytes = visibility_bytes(players);
    c.read_visibility(tile, file, &bytes, sim_world)
}

/// `RTSTile::Save`: the height, then the visibility words.
pub fn save<C: TileCpp>(c: &mut C, tile: TileHandle, file: FileHandle, players: u32, sim_world: &ee_sim::World) -> i32 {
    let height = c.height(tile, sim_world);
    let r = c.write_float(file, height);
    if r != OK {
        return r;
    }
    let bytes = visibility_bytes(players);
    c.write_visibility(tile, file, &bytes, sim_world)
}

/// `RTSTile::Dump`: every player's visibility count, then the terrain type.
pub fn dump<C: TileCpp>(c: &mut C, tile: TileHandle, file: FileHandle, players: u32, sim_world: &mut ee_sim::World) {
    for i in 0..players {
        let count = visibility_of(c, tile, i, sim_world);
        c.write_line(file, &format!("Tile Vis Count For Player {i} has a value of {count}\n"), sim_world);
    }
    let terrain = c.terrain_type(tile, sim_world);
    c.write_line(file, &format!("Tile Terrain Type has value {terrain}\n"), sim_world);
}

/// No-op: `Tile::units` is a `Vec<u64>` directly on each tile (retired `NODE_POOL`).
#[allow(dead_code)]
pub(crate) fn release_unit_list_pool() {}

/// No-op: `Tile::units` is a `Vec<u64>` directly on each tile (retired `NODE_POOL`).
#[allow(dead_code)]
pub(crate) fn set_unit_list_pool_size(_chunk_size: u32, _max_chunks: u32) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dump_preserves_visibility_order_and_terrain_line() {
        let sim_world = &mut ee_sim::World::new();
        let mut c = ee_base::seam::Fake::default();
        c.answer("visibility_word", &[0x0203_0105, 0x0203_0105]);
        c.answer("terrain_type", &[-1]);
        dump(&mut c, TileHandle::from_raw(1).unwrap(), FileHandle::NULL, 2, sim_world);
        assert_eq!(
            c.log.concat(),
            "Tile Vis Count For Player 0 has a value of 5\nTile Vis Count For Player 1 has a value of 3\nTile Terrain Type has value -1\n"
        );
    }

    #[test]
    fn visibility_packs_two_players_per_word() {
        assert_eq!(visibility_bytes(3), 8);
        assert_eq!(visibility_bytes(4), 8);
        assert_eq!(visibility_bytes(1), 4);
    }
}

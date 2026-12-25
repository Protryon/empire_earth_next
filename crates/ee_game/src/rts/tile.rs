//! A map tile's own part of the saved game and of the out-of-sync dump: its height and the players' visibility counts.
//! Simulation code (the oracle and the saves).

use ee_base::fs::{FsFile as _, FsWrite as _, GameFile, Result};
use ee_sim::ids::TileHandle;
use ee_sim::world::Tile;

use crate::gamecpp::global_objects::{edit_tile, with_tile};

/// `GetVisibility`: player `id`'s count, two 16-bit entries a word, its low byte.
fn visibility_of(tile: &Tile, id: u32) -> u32 {
    let word = tile.visibility_words()[(id >> 1) as usize];
    (word >> ((id & 1) << 4)) & 0xff
}

/// The visibility words' bytes for `players` (two players a word).
fn visibility_bytes(players: u32) -> usize {
    players.div_ceil(2) as usize * 4
}

/// `RTSTile::Load`: the height, then the visibility words. What a short file lacks of the words is 0.
pub fn load(tile: TileHandle, file: &mut GameFile, players: u32, sim_world: &mut ee_sim::World) -> Result<()> {
    let height = file.read_f32()?;
    edit_tile(tile, |t| t.height = height, sim_world);
    let mut bytes = vec![0; visibility_bytes(players)];
    let read = file.read_text(&mut bytes);
    edit_tile(
        tile,
        |t| {
            for (word, bytes) in t.visibility_words_mut().iter_mut().zip(bytes.as_chunks::<4>().0) {
                *word = u32::from_le_bytes(*bytes);
            }
        },
        sim_world,
    );
    read.map(drop)
}

/// `RTSTile::Save`: the height, then the visibility words.
pub fn save(tile: TileHandle, file: &mut GameFile, players: u32, sim_world: &ee_sim::World) -> Result<()> {
    let (height, mut bytes) = with_tile(
        tile,
        |t| (t.height, t.visibility_words().iter().flat_map(|word| word.to_le_bytes()).collect::<Vec<_>>()),
        sim_world,
    );
    file.write_f32(height)?;
    bytes.truncate(visibility_bytes(players));
    file.write_text(&bytes).map(drop)
}

/// `RTSTile::Dump`: every player's visibility count, then the terrain type.
pub fn dump(tile: &Tile, players: u32) -> String {
    let mut text = String::new();
    for i in 0..players {
        let count = visibility_of(tile, i);
        text += &format!("Tile Vis Count For Player {i} has a value of {count}\n");
    }
    text + &format!("Tile Terrain Type has value {}\n", tile.terrain_type().raw())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dump_preserves_visibility_order_and_terrain_line() {
        let mut tile = Tile::with_visibility_words(1);
        tile.visibility_words_mut()[0] = 0x0203_0105;
        tile.set_terrain_type(ee_sim::game_ids::TerrainType::new(-1));
        assert_eq!(
            dump(&tile, 2),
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

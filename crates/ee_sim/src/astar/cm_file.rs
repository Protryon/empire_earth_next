//! The continent manager's regions block in a saved game's file (AI Thread cluster round 8; was EEAIContinentSave.cpp's
//! EESaveContinentRegions, EELoadContinentRegions, EEContinentRegionsPending and the block it kept for
//! EERestoreContinentRegions): a 32-bit size, then the bytes of `cm_io::write_regions_in`. A load keeps the block until
//! the regions are put back at the game's start (`cm_restore.rs`); a failed read keeps none.

use ee_base::fs::{Error, FsFile, FsWrite, Result};

/// Writes the block: its size, then its bytes (none for an empty one).
pub fn save(file: &mut impl FsWrite, bytes: &[u8]) -> Result<()> {
    file.write_u32(bytes.len() as u32)?;
    if !bytes.is_empty() {
        file.write_bytes(bytes)?;
    }
    Ok(())
}

/// The most [`read_sized`] reads at once.
const PIECE: usize = 64 << 10;

/// `size` bytes, or `None` when the file holds fewer. It reads piece by piece, so a damaged size allocates no more
/// than the file holds.
pub(super) fn read_sized(file: &mut impl FsFile, size: usize) -> Result<Option<Vec<u8>>> {
    let mut bytes = Vec::new();
    while bytes.len() < size {
        let start = bytes.len();
        bytes.resize(size.min(start + PIECE), 0);
        if file.read_bytes(&mut bytes[start..])? != bytes.len() - start {
            return Ok(None);
        }
    }
    Ok(Some(bytes))
}

/// Reads a block: its size, then its bytes (a short read is `BeyondEnd`).
pub fn load(file: &mut impl FsFile) -> Result<Vec<u8>> {
    let size = file.read_u32()?;
    read_sized(file, size as usize)?.ok_or(Error::BeyondEnd)
}

/// Capture the manager registered by this save's world and the areas it owns.
/// The caller writes these bytes only after releasing the world borrow.
pub fn encode_regions(world: &crate::World) -> Vec<u8> {
    let manager = world.continent_record.as_deref().expect("registered continent manager");
    super::cm_io::write_regions_in(world, manager)
}

/// Install a block read by [`load`] into this save's destination world.
/// A failed or empty read must discard any block staged by a previous load.
pub fn stage_regions(world: &mut crate::World, bytes: Vec<u8>) {
    world.cm_loaded_regions = bytes;
}

/// Hand a pending save block to the startup sequence once. The caller keeps
/// the owned bytes while players and the map are prepared, without a world borrow.
pub fn take_regions(world: &mut crate::World) -> Option<Vec<u8>> {
    let block = std::mem::take(&mut world.cm_loaded_regions);
    (!block.is_empty()).then_some(block)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Mem {
        data: Vec<u8>,
        at: usize,
    }

    impl FsFile for Mem {
        fn read_bytes(&mut self, out: &mut [u8]) -> Result<usize> {
            let k = out.len().min(self.data.len() - self.at);
            out[..k].copy_from_slice(&self.data[self.at..self.at + k]);
            self.at += k;
            Ok(k)
        }
        fn read_value(&mut self, out: &mut [u8]) -> Result<()> {
            if self.at + out.len() > self.data.len() {
                return Err(Error::BeyondEnd);
            }
            self.read_bytes(out).map(drop)
        }
    }

    impl FsWrite for Mem {
        fn write_bytes(&mut self, d: &[u8]) -> Result<usize> {
            self.data.extend_from_slice(d);
            Ok(d.len())
        }
    }

    #[test]
    fn pending_regions_are_consumed_once() {
        let mut loaded = crate::World::new();
        let mut other = crate::World::new();
        stage_regions(&mut loaded, vec![1, 2, 3]);
        assert!(take_regions(&mut other).is_none());
        assert_eq!(take_regions(&mut loaded), Some(vec![1, 2, 3]));
        assert!(take_regions(&mut loaded).is_none());
    }

    #[test]
    fn a_block_reads_back_as_written() {
        let mut m = Mem { data: Vec::new(), at: 0 };
        assert_eq!(save(&mut m, b"regions"), Ok(()));
        assert_eq!(m.data, [7, 0, 0, 0, b'r', b'e', b'g', b'i', b'o', b'n', b's']);
        assert_eq!(load(&mut m), Ok(b"regions".to_vec()));
        // an empty block is its size alone
        let mut e = Mem { data: Vec::new(), at: 0 };
        save(&mut e, b"").unwrap();
        assert_eq!(e.data, [0, 0, 0, 0]);
        assert_eq!(load(&mut e), Ok(Vec::new()));
    }

    #[test]
    fn a_block_of_several_pieces_reads_back() {
        for size in [PIECE - 1, PIECE, PIECE + 1, 2 * PIECE + 7] {
            let bytes: Vec<u8> = (0..size).map(|i| ((i * 31) >> 3) as u8).collect();
            let mut m = Mem { data: Vec::new(), at: 0 };
            save(&mut m, &bytes).unwrap();
            m.data.push(0xee);
            assert_eq!(load(&mut m), Ok(bytes));
            assert_eq!(m.at, 4 + size, "the next field is untouched");
        }
    }

    /// Found by fuzzing (docs/progress/fuzzing.md): the declared size was allocated before a byte was read.
    #[test]
    fn a_damaged_size_reads_no_further_than_the_file() {
        struct Longest(Mem, usize);
        impl FsFile for Longest {
            fn read_bytes(&mut self, out: &mut [u8]) -> Result<usize> {
                self.1 = self.1.max(out.len());
                self.0.read_bytes(out)
            }
            fn read_value(&mut self, out: &mut [u8]) -> Result<()> {
                self.0.read_value(out)
            }
        }
        let mut m = Longest(Mem { data: vec![0xff, 0xff, 0xff, 0xff, 1, 2, 3], at: 0 }, 0);
        assert_eq!(load(&mut m), Err(Error::BeyondEnd));
        assert_eq!(m.1, PIECE);
    }

    #[test]
    fn a_short_block_keeps_nothing() {
        let mut m = Mem { data: vec![9, 0, 0, 0, 1, 2, 3], at: 0 };
        let mut world = crate::World::new();
        stage_regions(&mut world, vec![8, 9]);
        let result = load(&mut m);
        assert_eq!(result, Err(Error::BeyondEnd));
        stage_regions(&mut world, result.unwrap_or_default());
        assert!(take_regions(&mut world).is_none());
        let mut none = Mem { data: vec![1, 0], at: 0 };
        assert_eq!(load(&mut none), Err(Error::BeyondEnd));
    }
}

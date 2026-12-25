use super::*;

/// A little-endian file in memory (a failed read leaves the value as it was and returns 1).
#[derive(Default)]
struct Mem {
    bytes: Vec<u8>,
    at: usize,
}

impl Mem {
    fn take(&mut self, n: usize) -> Option<Vec<u8>> {
        (self.at + n <= self.bytes.len()).then(|| {
            self.at += n;
            self.bytes[self.at - n..self.at].to_vec()
        })
    }
}

impl FilePrims for Mem {
    fn read_bytes(&mut self, data: &mut [u8]) -> fs::Result<usize> {
        let bytes = self.take(data.len()).ok_or(fs::Error::Native)?;
        data.copy_from_slice(&bytes);
        Ok(data.len())
    }
    fn write_bytes(&mut self, data: &[u8]) -> fs::Result<usize> {
        self.bytes.extend_from_slice(data);
        Ok(data.len())
    }
}

#[test]
fn an_error_after_part_of_a_level_keeps_the_prefix_and_seeded_suffix() {
    struct Short;
    impl FilePrims for Short {
        fn read_bytes(&mut self, out: &mut [u8]) -> fs::Result<usize> {
            out[..5].copy_from_slice(&[1, 2, 3, 4, 5]);
            Err(fs::Error::Other(-27))
        }
        fn write_bytes(&mut self, _: &[u8]) -> fs::Result<usize> {
            unreachable!()
        }
    }
    let mut levels = [-1; 16];
    assert_eq!(read_levels(&mut Short, &mut levels), Err(fs::Error::Other(-27)));
    assert_eq!(levels[0].to_ne_bytes(), [1, 2, 3, 4]);
    assert_eq!(levels[1].to_ne_bytes(), [5, 255, 255, 255]);
    assert_eq!(&levels[2..], &[-1; 14]);
}

#[test]
fn values_round_trip_at_the_saved_games_widths() {
    let mut m = crate::cp::file::test_file::Bytes::default();
    assert_eq!(m.write_ulong(0xffff_fffe), Ok(()));
    assert_eq!(m.write_long(-3), Ok(()));
    assert_eq!(m.write_float(1.5), Ok(()));
    assert_eq!(m.write_bool(true), Ok(()));
    assert_eq!(m.write_ushort(0x2345), Ok(()));
    assert_eq!(m.data, [254, 255, 255, 255, 253, 255, 255, 255, 0, 0, 192, 63, 1, 69, 35]);
    m.data[12] = 7;
    let (mut u, mut i, mut f, mut b, mut s) = (0, 0, 0., false, 0);
    assert_eq!(m.read_ulong(&mut u), Ok(()));
    assert_eq!(m.read_long(&mut i), Ok(()));
    assert_eq!(m.read_float(&mut f), Ok(()));
    assert_eq!(m.read_bool(&mut b), Ok(()));
    assert_eq!(m.read_ushort(&mut s), Ok(()));
    assert_eq!((u, i, f, b, s), (0xffff_fffe, -3, 1.5, true, 0x2345));
}

#[test]
fn a_failed_read_preserves_seeded_fields() {
    let mut m = crate::cp::file::test_file::Bytes::default();
    let (mut u, mut i, mut b) = (u32::MAX, -5, true);
    assert_eq!(m.read_ulong(&mut u), Err(fs::Error::BeyondEnd));
    assert_eq!(m.read_long(&mut i), Err(fs::Error::BeyondEnd));
    assert_eq!(m.read_bool(&mut b), Err(fs::Error::BeyondEnd));
    assert_eq!((u, i, b), (u32::MAX, -5, true));
}

#[test]
fn levels_are_0x40_raw_bytes() {
    let mut m = Mem::default();
    let out: [i32; 16] = core::array::from_fn(|i| (i as i32) * 3 - 5);
    assert_eq!(write_levels(&mut m, &out), Ok(()));
    assert_eq!(m.bytes.len(), 0x40);
    let mut back = [0i32; 16];
    assert_eq!(read_levels(&mut m, &mut back), Ok(()));
    assert_eq!(back, out);
}

/// A saved game is decompressed before it is loaded, which closes its file. The counts in it are still compared with
/// what is left.
#[test]
fn an_intact_record_loads_from_a_decompressed_file() {
    use crate::units::player_stats::{load, save, EeUnitsPlayerStats, Recording, Statistic};
    use ee_base::fs::{spec::MemoryFile, MemoryBuffer};
    let mut stats = EeUnitsPlayerStats::default();
    stats.set(Statistic::ArmySize, 4, 10, Recording::On);
    let mut out = MemoryFile::new(MemoryBuffer::new(1024, true, 1));
    assert_eq!(save(&stats, 1234, out.as_mut()), Ok(()));
    out.state_mut().compress(0x1000).expect("compressed");
    out.state_mut().open().expect("open");
    out.state_mut().decompress().expect("decompressed");
    let length = out.state().length();
    let file: &mut GameFile = out.as_mut();
    assert!(!file.as_memory().unwrap().state().is_open());
    assert_eq!(file.remaining_bytes(), Some(length));
    let (mut loaded, mut end) = (EeUnitsPlayerStats::default(), 0);
    assert_eq!(load(&mut loaded, &mut end, file), Ok(()));
    assert_eq!((loaded, end, file.remaining_bytes()), (stats, 1234, Some(0)));
}

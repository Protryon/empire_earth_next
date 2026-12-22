//! Read the elevation file pair picked on the map tab (`data\Scenarios\Elevation Maps\NAME.txt`: "WIDTH HEIGHT",
//! and `NAME.dat`: the heights, row by row).

use crate::editor::editor_map::MapElevation;
use crate::editor::editor_whole::SewElevation;

/// Both files read whole, with the tab's cutoffs and heights. `open` gives a file's reads by its name: each fills
/// the buffer as far as the file goes and returns the count.
fn read_pair<R: FnMut(&mut [u8]) -> usize>(
    input: MapElevation,
    mut open: impl FnMut(&[u8]) -> Option<R>,
) -> Option<SewElevation> {
    let mut map = open(&[&input.file[..], b".dat"].concat())?;
    let mut info = open(&[&input.file[..], b".txt"].concat())?;
    let mut line = [0u8; 32];
    let read = info(&mut line);
    let (width, height) = scan_two(&line[..read.min(line.len())]);
    Some(SewElevation {
        width,
        height,
        data: read_heights(&mut map, width, height)?,
        water_cutoff: input.water_cutoff,
        water_depth: input.water_depth,
        land_height: input.land_height,
        land_cutoff: input.land_cutoff,
    })
}

/// The two numbers `sscanf("%ld%ld")` reads from the line (0 for one it cannot read), as the original's unsigned
/// longs (32 bits).
fn scan_two(line: &[u8]) -> (u32, u32) {
    let mut at = 0;
    let mut one = || -> Option<u32> {
        while at < line.len() && matches!(line[at], b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r') {
            at += 1;
        }
        let negative = at < line.len() && line[at] == b'-';
        if at < line.len() && (line[at] == b'-' || line[at] == b'+') {
            at += 1;
        }
        let start = at;
        let mut value: i64 = 0;
        while at < line.len() && line[at].is_ascii_digit() {
            value = value.wrapping_mul(10).wrapping_add(i64::from(line[at] - b'0'));
            at += 1;
        }
        if at == start {
            return None;
        }
        Some((if negative { value.wrapping_neg() } else { value }) as u32)
    };
    match one() {
        None => (0, 0),
        Some(width) => (width, one().unwrap_or(0)),
    }
}

/// Elevation maps contain signed little-endian samples. Decode bounded reads so an
/// incomplete file cannot force an allocation based solely on its dimensions.
fn read_heights(mut read: impl FnMut(&mut [u8]) -> usize, width: u32, height: u32) -> Option<Vec<i16>> {
    let mut remaining = width.checked_mul(height)?.checked_mul(2)? as usize;
    if remaining == 0 {
        return None;
    }
    let mut data = Vec::new();
    let mut buf = [0u8; 8192];
    while remaining > 0 {
        let n = remaining.min(buf.len());
        if read(&mut buf[..n]) != n {
            return None;
        }
        data.extend(buf[..n].as_chunks::<2>().0.iter().copied().map(i16::from_le_bytes));
        remaining -= n;
    }
    Some(data)
}

#[cfg(not(test))]
pub(crate) use live::read;

#[cfg(not(test))]
mod live {
    use super::{read_pair, MapElevation, SewElevation};
    use crate::ui_host::fs_direct;
    use ee_base::fs::FileHandle;

    /// A file of the elevation maps' directory, open until it is dropped.
    struct OpenFile(FileHandle);

    impl OpenFile {
        fn open(name: &[u8]) -> Option<Self> {
            let spec = fs_direct::spec_new();
            fs_direct::set_directory_startup(spec, b"data\\Scenarios\\Elevation Maps\\");
            fs_direct::spec_set_file(spec, crate::ui_host::game_cpp::EeScreensShimText::of(name));
            if fs_direct::spec_open_read(spec).is_err() {
                fs_direct::spec_delete(spec);
                return None;
            }
            Some(Self(spec))
        }

        /// Reads go through the owner: a closure that named the handle alone would copy it out and let the file close.
        fn read(&mut self, buf: &mut [u8]) -> usize {
            self.0.with(|f| f.as_file_mut().read(buf)).unwrap_or_default()
        }
    }

    impl Drop for OpenFile {
        fn drop(&mut self) {
            fs_direct::spec_close(self.0);
            fs_direct::spec_delete(self.0);
        }
    }

    pub(crate) fn read(input: MapElevation) -> Option<SewElevation> {
        read_pair(input, |name| {
            let mut file = OpenFile::open(name)?;
            Some(move |buf: &mut [u8]| file.read(buf))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reads(mut data: Vec<u8>) -> impl FnMut(&mut [u8]) -> usize {
        move |buf| {
            let n = buf.len().min(data.len());
            buf[..n].copy_from_slice(&data[..n]);
            data.drain(..n);
            n
        }
    }

    #[test]
    fn scan_reads_two_longs_as_sscanf() {
        assert_eq!(scan_two(b"128 64\r\n"), (128, 64));
        assert_eq!(scan_two(b"  12\t-1"), (12, u32::MAX));
        assert_eq!(scan_two(b"7"), (7, 0));
        assert_eq!(scan_two(b"x 7"), (0, 0));
    }

    fn picked() -> MapElevation {
        MapElevation { file: b"Alps".to_vec(), water_cutoff: 1, water_depth: 2, land_height: 3, land_cutoff: 4 }
    }

    #[test]
    fn both_files_are_read_by_the_picked_name() {
        let read = read_pair(picked(), |name| {
            Some(reads(match name {
                b"Alps.txt" => b"2 1\r\n".to_vec(),
                b"Alps.dat" => vec![5, 0, 0xff, 0xff],
                _ => unreachable!(),
            }))
        });
        let expected = SewElevation {
            width: 2,
            height: 1,
            data: vec![5, -1],
            water_cutoff: 1,
            water_depth: 2,
            land_height: 3,
            land_cutoff: 4,
        };
        assert_eq!(read, Some(expected));
        let missing = |name: &[u8]| (name != b"Alps.txt").then(|| reads(vec![0; 64]));
        assert_eq!(read_pair(picked(), missing), None);
    }

    #[test]
    fn truncated_and_overflowing_sizes_are_rejected_and_samples_decoded_across_reads() {
        assert!(read_heights(reads(Vec::new()), u32::MAX, 2).is_none());
        assert!(read_heights(reads(Vec::new()), 0, 42).is_none());
        assert!(read_heights(reads(vec![1, 2, 3]), 2, 1).is_none());
        let mut data = vec![0; 8192];
        data.extend_from_slice(&(-234i16).to_le_bytes());
        let heights = read_heights(reads(data), 4097, 1).unwrap();
        assert_eq!(heights.len(), 4097);
        assert_eq!(heights.last(), Some(&-234));
    }
}

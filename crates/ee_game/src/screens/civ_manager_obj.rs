//! Load civilization and power tables from the game database.

use crate::screens::game_cpp::{Cpp, EeScreensShimOut};

/// `EECivReadAll(file)`: the file's bytes (whole chunks of 0x1000 while a chunk reads, then byte by byte); None
/// when it does not open. The file is closed either way.
pub(crate) fn read_all<C: Cpp + ?Sized>(c: &mut C, file: usize) -> Option<Vec<u8>> {
    let result = c.civm_file_open(file);
    let mut bytes = Vec::new();
    while result == 0 && c.civm_read_chunk(file) == 0 {
        c.civm_chunk_bytes(EeScreensShimOut::of(&mut bytes));
    }
    while result == 0 && c.civm_read_byte(file) == 0 {
        bytes.push(c.civm_byte());
    }
    c.civm_file_close(file);
    (result == 0).then_some(bytes)
}

pub(crate) enum CivFile {
    Categories,
    Premade,
    Powers,
}

/// The file is closed and the builder cost resolved before startup takes the World write guard.
pub(crate) fn read_database<C: Cpp + ?Sized>(
    c: &mut C,
    file: usize,
    table: CivFile,
) -> Option<(ee_sim::tech::civ::CivDatabase, Vec<u8>)> {
    use ee_sim::tech::civ::CivDatabase;
    let bytes = read_all(c, file)?;
    let source = match table {
        CivFile::Categories => CivDatabase::categories(c.civm_powers_cost() as i32, &ee_data::ffi::game_rules()),
        CivFile::Premade => CivDatabase::Premade,
        CivFile::Powers => CivDatabase::Powers,
    };
    Some((source, bytes))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::screens::game_cpp::Fake;

    #[test]
    fn a_file_reads_in_chunks_then_bytes() {
        let mut fake = Fake::default();
        fake.answer("civm_read_chunk", &[0, 1]).text("civm_chunk_bytes", b"ab");
        fake.answer("civm_read_byte", &[0, 0, 1]).answer("civm_byte", &[7, 8]);
        assert_eq!(read_all(&mut fake, 3), Some(b"ab\x07\x08".to_vec()));
        assert!(fake.calls().ends_with("civm_read_byte(3)\ncivm_file_close(3)"));
        let mut fake = Fake::default();
        fake.answer("civm_file_open", &[2]);
        assert_eq!(read_all(&mut fake, 3), None);
        assert_eq!(fake.calls(), "civm_file_open(3)\ncivm_file_close(3)");
        let mut fake = Fake::default();
        fake.answer("civm_file_open", &[2]);
        assert!(read_database(&mut fake, 3, CivFile::Categories).is_none());
        assert_eq!(fake.calls(), "civm_file_open(3)\ncivm_file_close(3)");
    }
}

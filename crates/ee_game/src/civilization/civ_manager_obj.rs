//! Load civilization and power tables from the game database.

use crate::ui_host::game_cpp::{Cpp, EeScreensShimOut};
use ee_base::fs::FileHandle;

/// `EECivReadAll(file)`: the file's bytes (whole chunks of 0x1000 while a chunk reads, then byte by byte); None
/// when it does not open. The file is closed either way.
pub(crate) fn read_all<C: Cpp + ?Sized>(c: &mut C, file: FileHandle) -> Option<Vec<u8>> {
    let opened = c.civm_file_open(file).is_ok();
    let mut bytes = Vec::new();
    while opened && c.civm_read_chunk(file, EeScreensShimOut::of(&mut bytes)).is_ok() {}
    while opened && c.civm_read_byte(file, EeScreensShimOut::of(&mut bytes)).is_ok() {}
    c.civm_file_close(file);
    opened.then_some(bytes)
}

pub(crate) enum CivFile {
    Categories,
    Premade,
    Powers,
}

/// The file is closed and the builder cost resolved before startup takes the World write guard.
pub(crate) fn read_database<C: Cpp + ?Sized>(
    c: &mut C,
    file: FileHandle,
    table: CivFile,
) -> Option<(ee_sim::tech::civ::CivDatabase, Vec<u8>)> {
    use ee_sim::tech::civ::CivDatabase;
    let bytes = read_all(c, file)?;
    let source = match table {
        CivFile::Categories => {
            let data = crate::gamecpp::database::data();
            CivDatabase::categories(c.civm_powers_cost() as i32, &data.rules, &data.civilizations.categories)
        }
        CivFile::Premade => CivDatabase::Premade,
        CivFile::Powers => CivDatabase::Powers,
    };
    Some((source, bytes))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui_host::game_cpp::Fake;

    #[test]
    fn a_file_reads_in_chunks_then_bytes() {
        let mut fake = Fake::default();
        fake.answer("civm_read_chunk", &[0, 1]).text("civm_read_chunk", b"ab");
        fake.answer("civm_read_byte", &[0, 0, 1]).text("civm_read_byte", b"\x07").text("civm_read_byte", b"\x08");
        assert_eq!(read_all(&mut fake, FileHandle::from_raw(3)), Some(b"ab\x07\x08".to_vec()));
        assert!(fake.calls().ends_with("civm_read_byte(FileHandle(3), out)\ncivm_file_close(FileHandle(3))"));
        let mut fake = Fake::default();
        fake.answer("civm_file_open", &[2]);
        assert_eq!(read_all(&mut fake, FileHandle::from_raw(3)), None);
        assert_eq!(fake.calls(), "civm_file_open(FileHandle(3))\ncivm_file_close(FileHandle(3))");
        let mut fake = Fake::default();
        fake.answer("civm_file_open", &[2]);
        assert!(read_database(&mut fake, FileHandle::from_raw(3), CivFile::Categories).is_none());
        assert_eq!(fake.calls(), "civm_file_open(FileHandle(3))\ncivm_file_close(FileHandle(3))");
    }
}

//! Load civilization and power tables from the game database.

use crate::ui_host::game_cpp::Cpp;
use ee_base::fs::GameFile;

pub(crate) enum CivFile {
    Categories,
    Premade,
    Powers,
}

/// The file is closed and the builder cost resolved before startup takes the World write guard.
pub(crate) fn read_database<C: Cpp + ?Sized>(
    c: &mut C,
    file: &mut GameFile,
    table: CivFile,
) -> Option<(ee_sim::tech::civ::CivDatabase, Vec<u8>)> {
    use ee_sim::tech::civ::CivDatabase;
    let bytes = crate::gamecpp::db_text::read_whole_file(file)?;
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
    fn a_table_is_read_whole_and_closed() {
        use ee_base::fs::{spec::MemoryFile, MemoryBuffer};
        let bytes: Vec<u8> = (0..0x1005).map(|i| i as u8).collect();
        let mut file = MemoryFile::new(MemoryBuffer::over(bytes.clone().into_boxed_slice(), 1000, true));
        let file = GameFile::of_memory(&mut file);
        let mut fake = Fake::default();
        for _ in 0..2 {
            let (_, read) = read_database(&mut fake, file, CivFile::Powers).expect("the table");
            assert_eq!(read, bytes);
            // (a memory file's own `is_open` always says yes)
            assert!(!file.as_memory().unwrap().state().is_open());
        }
        assert_eq!(fake.calls(), "");
    }
}

//! `EECBCivilizationFiles.cpp`'s `EELoadCivilization` in Rust (UI lane round 12; player/tech round 13: no C++
//! function any more, the upgrades a Rust list): the file found on the data path (else the startup
//! volume's), read whole, parsed by `ee_sim::tech::civ_file`, its name set and its upgrades appended, a parse error
//! shown; then the capture's CVLD record.

use ee_base::fs::{self, ResultCode as _};
use ee_base::plat_core::utf8;
use ee_base::ustring::until_nul;
use ee_sim::ids::CivUpgrade;
use ee_sim::tech::capture_rec::CivilizationFiles;
use ee_sim::tech::civ_file::{self, Civilization};

use crate::ui_host::game_cpp::{Cpp, EeScreensShimOut, EeScreensShimText};

/// `kCivKey`: a civilization file's extension.
const CIV_KEY: &[u8] = b".civ";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Directory {
    Game,
    User,
}

/// A partial read can replace the name and append upgrades even when it fails.
/// Capture every attempt, including an open error, with the fields as the caller sees them.
pub(super) fn load_civilization(
    io: &mut (impl Cpp + ?Sized),
    files: &CivilizationFiles,
    name: &[u8],
    directory: Directory,
    choice: &mut Civilization,
) -> fs::Result<()> {
    let name = until_nul(name);
    let user = directory == Directory::User;
    let mut path = Vec::new();
    io.civl_directory(user, EeScreensShimOut::of(&mut path));
    let filename = [name, CIV_KEY].concat();
    let mut buffer = Vec::new();
    let source = match files.mods().file(name).filter(|_| !user) {
        Some(bytes) => Ok(bytes),
        None => io
            .civl_file(
                EeScreensShimText::of(&path),
                EeScreensShimText::of(&filename),
                EeScreensShimOut::of(&mut buffer),
            )
            .map(|()| buffer.as_slice()),
    };
    let result = source.and_then(|bytes| {
        let read = civ_file::read_file(files.tables(), files.rules(), bytes, &filename);
        if let Some(text) = read.name {
            choice.name = until_nul(&text).to_vec();
        }
        choice.upgrades.extend(read.upgrades);
        if let Some(error) = read.error.filter(|e| !e.is_empty()) {
            io.civl_message(EeScreensShimText::of(&error));
        }
        read.failure.map_or(Ok(()), Err)
    });
    io.civl_capture(
        EeScreensShimText::of(name),
        user,
        result.code(),
        EeScreensShimText::of(&choice.name),
        &choice.upgrades,
        files.recording(),
    );
    result
}

/// Each premade civilization's file name and its upgrades, sorted, for `CivilizationMods::premades`. One whose file
/// cannot be read is not there.
pub(crate) fn premades(files: &CivilizationFiles) -> Vec<(String, Vec<CivUpgrade>)> {
    let read = |entry: &ee_sim::tech::civ::EeTechCivEntry| {
        let name = ee_sim::tech::civ::c_bytes(&entry.file_name);
        let file = [name.as_slice(), CIV_KEY].concat();
        let bytes = match files.mods().file(&name) {
            Some(bytes) => bytes.to_vec(),
            None => crate::gamecpp::db_text::read_data_file(&[b"Civilizations\\", file.as_slice()].concat())?,
        };
        let mut read = civ_file::read_file(files.tables(), files.rules(), &bytes, &file);
        read.upgrades.sort_unstable();
        read.failure.is_none().then(|| (String::from_utf8_lossy(&name).into_owned(), read.upgrades))
    };
    files.tables().premade_civilizations().iter().filter_map(read).collect()
}

/// The civilization picker has only the game's files, including mod additions.
pub(super) fn load_premade(
    io: &mut (impl Cpp + ?Sized),
    files: &CivilizationFiles,
    file: &[u8],
) -> fs::Result<Civilization> {
    let mut choice = Civilization::default();
    load_civilization(io, files, file, Directory::Game, &mut choice)?;
    Ok(choice)
}

/// The builder and campaign both try the user folder on failure, keeping the first attempt's
/// partial fields. Only a game file can have its name localized after the load.
pub(super) fn load_with_fallback(
    io: &mut (impl Cpp + ?Sized),
    files: &CivilizationFiles,
    file: &[u8],
) -> fs::Result<(Civilization, Directory)> {
    let mut choice = Civilization::default();
    if load_civilization(io, files, file, Directory::Game, &mut choice).is_ok() {
        return Ok((choice, Directory::Game));
    }
    load_civilization(io, files, file, Directory::User, &mut choice)?;
    Ok((choice, Directory::User))
}

pub(super) fn resolve(io: &mut impl Cpp, files: &CivilizationFiles, file: &[u8]) -> fs::Result<Civilization> {
    let (mut choice, directory) = load_with_fallback(io, files, file)?;
    if directory == Directory::Game {
        let characters = utf8::char_len(&choice.name) as u32;
        let premade = choice.premade_name(files.tables(), file, characters);
        if let Some(name) = premade.and_then(|id| crate::gamecpp::wstr::resource_text(i64::from(id))) {
            choice.name = name;
        }
    }
    Ok(choice)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui_host::game_cpp::Fake;

    #[test]
    fn user_fallback_keeps_partial_upgrades_and_both_capture_records() {
        let files = ee_sim::tech::capture_rec::CivilizationFiles::from_world(&ee_sim::World::new());
        let mut fake = Fake::default();
        let partial = [0u32, 2, 9].map(u32::to_le_bytes).concat();
        let user = [0u32, 1, 3].map(u32::to_le_bytes).concat();
        fake.text("civl_file", &partial).text("civl_file", &user);
        let choice = resolve(&mut fake, &files, b"Mine").unwrap();
        assert_eq!(choice.upgrades, [9, 3].map(|level| CivUpgrade::new(0, level)));
        let calls = fake.calls();
        assert_eq!(calls.matches("civl_capture(").count(), 2);
        assert!(calls.contains("civl_directory(true, out)"));
    }

    #[test]
    fn two_failed_loads_return_the_user_error_without_a_choice() {
        let files = ee_sim::tech::capture_rec::CivilizationFiles::from_world(&ee_sim::World::new());
        let mut fake = Fake::default();
        fake.answer("civl_file", &[5, 6]);
        assert_eq!(resolve(&mut fake, &files, b"None"), Err(fs::Error::Other(6)));
    }

    #[test]
    fn a_file_that_does_not_open_changes_nothing() {
        let mut fake = Fake::default();
        fake.text("civl_directory", b"Civilizations\\");
        fake.answer("civl_file", &[5]);
        let files = ee_sim::tech::capture_rec::CivilizationFiles::from_world(&ee_sim::World::new());
        let before = Civilization { name: b"before".to_vec(), upgrades: vec![CivUpgrade::new(0, 7)] };
        let mut choice = before.clone();
        assert_eq!(
            load_civilization(&mut fake, &files, b"cbgate1\0x", Directory::Game, &mut choice),
            Err(fs::Error::AlreadyOpen)
        );
        assert_eq!(choice, before);
        let calls = fake.calls();
        assert!(
            calls.ends_with(
                "civl_file(\"Civilizations\\\\\", \"cbgate1.civ\", out)\n\
                 civl_capture(\"cbgate1\", false, 5, \"before\", [7], Recording { opened: false })"
            ),
            "{calls}"
        );
    }

    #[test]
    fn a_mod_s_civilization_needs_no_file() {
        let mut world = ee_sim::World::new();
        let declared = ee_data::traits::DeclaredCivilization {
            file: "Napaj".into(),
            text: [0u32, 1, 9].map(u32::to_le_bytes).concat(),
            computers: None,
        };
        let mods = ee_data::traits::CivilizationMods { declared: vec![declared], ..Default::default() };
        world.install_data(std::sync::Arc::new(ee_data::tables::SimulationData {
            civilizations: mods.into(),
            ..Default::default()
        }));
        let files = ee_sim::tech::capture_rec::CivilizationFiles::from_world(&world);
        let mut fake = Fake::default();
        let mut choice = load_premade(&mut fake, &files, b"napaj").unwrap();
        assert_eq!(choice.upgrades, [CivUpgrade::new(0, 9)]);
        assert!(!fake.calls().contains("civl_file"));
        // the player's own folder has only what is in it
        let _ = load_civilization(&mut fake, &files, b"napaj", Directory::User, &mut choice);
        assert!(fake.calls().contains("civl_file"));
    }

    #[test]
    fn an_empty_file_reads_as_nothing() {
        let mut fake = Fake::default();
        fake.text("civl_directory", b"d/");
        let files = ee_sim::tech::capture_rec::CivilizationFiles::from_world(&ee_sim::World::new());
        let mut choice = Civilization::default();
        let r = load_civilization(&mut fake, &files, b"x", Directory::User, &mut choice).code();
        assert_eq!(choice, Civilization::default());
        let calls = fake.calls();
        assert!(calls.starts_with("civl_directory(true, out)\ncivl_file(\"d/\", \"x.civ\", out)\n"), "{calls}");
        assert!(calls.ends_with(&format!("civl_capture(\"x\", true, {r}, \"\", [], Recording {{ opened: false }})")));
    }
}

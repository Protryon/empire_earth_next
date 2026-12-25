//! `EECBCivilizationFiles.cpp`'s `EELoadCivilization` in Rust (UI lane round 12; player/tech round 13: no C++
//! function any more, the upgrades a Rust list): the file found on the data path (else the startup
//! volume's), read whole, parsed by `ee_sim::tech::civ_file`, its name set and its upgrades appended, a parse error
//! shown; then the capture's CVLD record.

use ee_base::plat_core::utf8;
use ee_base::ustring::until_nul;
use ee_sim::ids::CivUpgrade;

use crate::ui_host::game_cpp::{Cpp, EeScreensShimOut, EeScreensShimText};

/// `kCivKey`: a civilization file's extension.
const CIV_KEY: &[u8] = b".civ";

/// `EELoadCivilization(name, EEGetCivilizationDirectory(user), out name, out upgrades)` -> the read's result.
/// `name` is the file's name (cut at its first 0, as the callers' `UString(const char*)`), `civ_name` becomes the name
/// in the file, `upgrades` the list the file's upgrades are appended to.
pub(crate) fn load_civilization<C: Cpp + ?Sized>(
    c: &mut C,
    files: &ee_sim::tech::capture_rec::CivilizationFiles,
    name: &[u8],
    user: bool,
    civ_name: &mut Vec<u8>,
    upgrades: &mut Vec<CivUpgrade>,
) -> i32 {
    let n = &name[..name.iter().position(|b| *b == 0).unwrap_or(name.len())];
    let mut d = Vec::new();
    c.civl_directory(user, EeScreensShimOut::of(&mut d));
    let mut file_name = n.to_vec();
    file_name.extend_from_slice(CIV_KEY);
    let added = files.mods().file(n).filter(|_| !user);
    if let Some(bytes) = added {
        let read = ee_sim::tech::civ_file::read_file(files.tables(), files.rules(), bytes, &file_name);
        let result = finish(c, read, civ_name, upgrades);
        c.civl_capture(
            EeScreensShimText::of(n),
            user,
            result,
            EeScreensShimText::of(civ_name),
            upgrades,
            files.recording(),
        );
        return result;
    }
    let mut bytes = Vec::new();
    let opened =
        c.civl_file(EeScreensShimText::of(&d), EeScreensShimText::of(&file_name), EeScreensShimOut::of(&mut bytes));
    let result = match opened {
        // (what could not be read parses as an empty file)
        Ok(()) => {
            let read = ee_sim::tech::civ_file::read_file(files.tables(), files.rules(), &bytes, &file_name);
            finish(c, read, civ_name, upgrades)
        }
        Err(error) => error.code(),
    };
    c.civl_capture(
        EeScreensShimText::of(n),
        user,
        result,
        EeScreensShimText::of(civ_name),
        upgrades,
        files.recording(),
    );
    result
}

/// What was read given to the caller, a parse error shown -> the read's result.
fn finish<C: Cpp + ?Sized>(
    c: &mut C,
    read: ee_sim::tech::civ_file::CivFile,
    civ_name: &mut Vec<u8>,
    upgrades: &mut Vec<CivUpgrade>,
) -> i32 {
    if let Some(text) = &read.name {
        *civ_name = until_nul(text).to_vec();
    }
    upgrades.extend_from_slice(&read.upgrades);
    if let Some(error) = read.error.as_ref().filter(|e| !e.is_empty()) {
        c.civl_message(EeScreensShimText::of(error));
    }
    read.failure.map_or(0, ee_base::fs::Error::code)
}

/// Each premade civilization's file name and its upgrades, sorted, for `CivilizationMods::premades`. One whose file
/// cannot be read is not there.
pub(crate) fn premades(files: &ee_sim::tech::capture_rec::CivilizationFiles) -> Vec<(String, Vec<CivUpgrade>)> {
    let read = |entry: &ee_sim::tech::civ::EeTechCivEntry| {
        let name = ee_sim::tech::civ::c_bytes(&entry.file_name);
        let file = [name.as_slice(), CIV_KEY].concat();
        let bytes = match files.mods().file(&name) {
            Some(bytes) => bytes.to_vec(),
            None => crate::gamecpp::db_text::read_data_file(&[b"Civilizations\\", file.as_slice()].concat())?,
        };
        let mut read = ee_sim::tech::civ_file::read_file(files.tables(), files.rules(), &bytes, &file);
        read.upgrades.sort_unstable();
        read.failure.is_none().then(|| (String::from_utf8_lossy(&name).into_owned(), read.upgrades))
    };
    files.tables().premade_civilizations().iter().filter_map(read).collect()
}

/// A premade civilization's file of the game's own directory.
pub(crate) fn load_premade(
    io: &mut (impl Cpp + ?Sized),
    files: &ee_sim::tech::capture_rec::CivilizationFiles,
    file: &[u8],
) -> Result<ee_sim::tech::civ_file::Civilization, i32> {
    let (mut name, mut upgrades) = (Vec::new(), Vec::new());
    match load_civilization(io, files, file, false, &mut name, &mut upgrades) {
        0 => Ok(ee_sim::tech::civ_file::Civilization { name, upgrades }),
        error => Err(error),
    }
}

/// Try the game directory first. Both loads share their outputs because a
/// failed parse can already have appended valid upgrades before the error.
pub(crate) fn resolve(
    io: &mut impl Cpp,
    files: &ee_sim::tech::capture_rec::CivilizationFiles,
    file: &[u8],
) -> Result<ee_sim::tech::civ_file::Civilization, i32> {
    let (mut name, mut upgrades) = (Vec::new(), Vec::new());
    let game_file = load_civilization(io, files, file, false, &mut name, &mut upgrades) == 0;
    if !game_file {
        let result = load_civilization(io, files, file, true, &mut name, &mut upgrades);
        if result != 0 {
            return Err(result);
        }
    }
    let characters = utf8::char_len(&name) as u32;
    let mut choice = ee_sim::tech::civ_file::Civilization { name, upgrades };
    if game_file {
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
        assert_eq!(resolve(&mut fake, &files, b"None"), Err(6));
    }

    #[test]
    fn a_file_that_does_not_open_changes_nothing() {
        let mut fake = Fake::default();
        fake.text("civl_directory", b"Civilizations\\");
        fake.answer("civl_file", &[5]);
        let files = ee_sim::tech::capture_rec::CivilizationFiles::from_world(&ee_sim::World::new());
        let mut upgrades = vec![CivUpgrade::new(0, 7)];
        let mut name = b"before".to_vec();
        assert_eq!(load_civilization(&mut fake, &files, b"cbgate1\0x", false, &mut name, &mut upgrades), 5);
        assert_eq!(name, b"before");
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
        let mut upgrades = Vec::new();
        let mut fake = Fake::default();
        let mut name = Vec::new();
        assert_eq!(load_civilization(&mut fake, &files, b"napaj", false, &mut name, &mut upgrades), 0);
        assert_eq!(upgrades, [CivUpgrade::new(0, 9)]);
        assert!(!fake.calls().contains("civl_file"));
        // the player's own folder has only what is in it
        load_civilization(&mut fake, &files, b"napaj", true, &mut name, &mut upgrades);
        assert!(fake.calls().contains("civl_file"));
    }

    #[test]
    fn an_empty_file_reads_as_nothing() {
        let mut fake = Fake::default();
        fake.text("civl_directory", b"d/");
        let files = ee_sim::tech::capture_rec::CivilizationFiles::from_world(&ee_sim::World::new());
        let mut upgrades = Vec::new();
        let r = load_civilization(&mut fake, &files, b"x", true, &mut Vec::new(), &mut upgrades);
        let calls = fake.calls();
        assert!(calls.starts_with("civl_directory(true, out)\ncivl_file(\"d/\", \"x.civ\", out)\n"), "{calls}");
        assert!(calls.ends_with(&format!("civl_capture(\"x\", true, {r}, \"\", [], Recording {{ opened: false }})")));
    }
}

//! `EECBCivilizationFiles.cpp`'s `EELoadCivilization` in Rust (UI lane round 12; player/tech round 13: no C++
//! function any more, the upgrades a Rust list): the file found on the data path (else the startup volume's spec,
//! through the unit's global spec as the original built it), read whole, parsed by `ee_sim::tech::civ_file`, its
//! name set and its upgrades appended, a parse error shown; then the capture's CVLD record.

use crate::ui_host::game_cpp::{Cpp, EeScreensShimFileOut, EeScreensShimOut, EeScreensShimText};

/// `kCivKey`: a civilization file's extension.
const CIV_KEY: &[u8] = b".civ";

/// The upgrades of a shim text's bytes.
#[cfg_attr(test, allow(dead_code))]
pub(crate) fn upgrades_of(bytes: &[u8]) -> Vec<u32> {
    bytes.as_chunks::<4>().0.iter().map(|b| u32::from_le_bytes(*b)).collect()
}

/// `EELoadCivilization(name, EEGetCivilizationDirectory(user), out name, out upgrades)` -> the read's result.
/// `name` is the file's name (cut at its first 0, as the callers' `UString(const char*)`), `out_name` the
/// `UWideString*` the file's name is assigned to, `upgrades` the list the file's upgrades are appended to.
pub(crate) fn load_civilization<C: Cpp + ?Sized>(
    c: &mut C,
    files: &ee_sim::tech::capture_rec::CivilizationFiles,
    name: &[u8],
    user: bool,
    out_name: usize,
    upgrades: &mut Vec<u32>,
) -> i32 {
    let n = &name[..name.iter().position(|b| *b == 0).unwrap_or(name.len())];
    let mut d = Vec::new();
    c.civl_directory(user, EeScreensShimOut::of(&mut d));
    let mut file_name = n.to_vec();
    file_name.extend_from_slice(CIV_KEY);
    let added = files.mods().file(n).filter(|_| !user);
    let mut path = d.clone();
    path.extend_from_slice(&file_name);
    if let Some(bytes) = added {
        let read = ee_sim::tech::civ_file::read_file(files.tables(), files.rules(), bytes, &file_name);
        let result = finish(c, read, out_name, upgrades);
        c.civl_capture(EeScreensShimText::of(n), user, result, out_name, upgrades, files.recording());
        return result;
    }
    let mut file = ee_base::fs::FileHandle::NULL;
    c.civl_global_close();
    if c.civl_find(EeScreensShimText::of(&path), EeScreensShimFileOut::of(&mut file)).is_err() {
        file = c.civl_spec_new();
        c.civl_global_volume();
        c.civl_global_directory(EeScreensShimText::of(&d));
        c.civl_global_file(EeScreensShimText::of(&file_name));
        c.civl_spec_assign_global(file);
    }
    let mut result = c.civl_open(file);
    if result == 0 {
        let mut bytes = Vec::new();
        if let Ok(size) = c.civl_length(file) {
            // (what could not be read parses as an empty file)
            let _ = c.civl_read(file, size, EeScreensShimOut::of(&mut bytes));
        }
        let read = ee_sim::tech::civ_file::read_file(files.tables(), files.rules(), &bytes, &file_name);
        result = finish(c, read, out_name, upgrades);
    }
    c.civl_close(file);
    c.civl_delete(file);
    c.civl_capture(EeScreensShimText::of(n), user, result, out_name, upgrades, files.recording());
    result
}

/// What was read given to the caller, a parse error shown -> the read's result.
fn finish<C: Cpp + ?Sized>(
    c: &mut C,
    read: ee_sim::tech::civ_file::CivFile,
    out_name: usize,
    upgrades: &mut Vec<u32>,
) -> i32 {
    if let Some(text) = &read.name {
        c.civl_set_name(out_name, EeScreensShimText::of(text));
    }
    upgrades.extend_from_slice(&read.upgrades);
    if let Some(error) = read.error.as_ref().filter(|e| !e.is_empty()) {
        c.civl_message(EeScreensShimText::of(error));
    }
    read.result
}

/// Each premade civilization's file name and its upgrades, sorted, for `CivilizationMods::premades`. One whose file
/// cannot be read is not there.
pub(crate) fn premades(files: &ee_sim::tech::capture_rec::CivilizationFiles) -> Vec<(String, Vec<u32>)> {
    let read = |entry: &ee_sim::tech::civ::EeTechCivEntry| {
        let name = ee_sim::tech::civ::c_bytes(&entry.mFileName);
        let file = [name.as_slice(), CIV_KEY].concat();
        let bytes = match files.mods().file(&name) {
            Some(bytes) => bytes.to_vec(),
            None => crate::gamecpp::db_text::read_data_file(&[b"Civilizations\\", file.as_slice()].concat())?,
        };
        let mut read = ee_sim::tech::civ_file::read_file(files.tables(), files.rules(), &bytes, &file);
        read.upgrades.sort_unstable();
        (read.result == 0).then(|| (String::from_utf8_lossy(&name).into_owned(), read.upgrades))
    };
    files.tables().premade_civilizations().iter().filter_map(read).collect()
}

/// A premade civilization's file of the game's own directory.
pub(crate) fn load_premade(
    io: &mut (impl Cpp + ?Sized),
    files: &ee_sim::tech::capture_rec::CivilizationFiles,
    file: &[u8],
) -> Result<ee_sim::tech::civ_file::Civilization, i32> {
    use crate::gamecpp::wstr;
    let name = wstr::WStr::new();
    let mut upgrades = Vec::new();
    match load_civilization(io, files, file, false, name.0, &mut upgrades) {
        0 => Ok(ee_sim::tech::civ_file::Civilization { name: wstr::bytes(name.0), upgrades }),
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
    use crate::gamecpp::wstr;
    let name = wstr::WStr::new();
    let mut upgrades = Vec::new();
    let game_file = load_civilization(io, files, file, false, name.0, &mut upgrades) == 0;
    if !game_file {
        let result = load_civilization(io, files, file, true, name.0, &mut upgrades);
        if result != 0 {
            return Err(result);
        }
    }
    let mut choice = ee_sim::tech::civ_file::Civilization { name: wstr::bytes(name.0), upgrades };
    if game_file {
        if let Some(id) = choice.premade_name(files.tables(), file, wstr::len(name.0) as u32) {
            wstr::resource(name.0, i64::from(id));
            choice.name = wstr::bytes(name.0);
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
        fake.text("civl_read", &partial).text("civl_read", &user);
        let choice = resolve(&mut fake, &files, b"Mine").unwrap();
        assert_eq!(choice.upgrades, [9, 3]);
        let calls = fake.calls();
        assert_eq!(calls.matches("civl_capture(").count(), 2);
        assert!(calls.contains("civl_directory(true, out)"));
    }

    #[test]
    fn two_failed_loads_return_the_user_error_without_a_choice() {
        let files = ee_sim::tech::capture_rec::CivilizationFiles::from_world(&ee_sim::World::new());
        let mut fake = Fake::default();
        fake.answer("civl_open", &[5, 6]);
        assert_eq!(resolve(&mut fake, &files, b"None"), Err(6));
    }

    #[test]
    fn a_file_not_on_the_data_path_is_the_startup_volumes() {
        let mut fake = Fake::default();
        fake.text("civl_directory", b"Civilizations\\");
        fake.answer("civl_find", &[2]).answer("civl_spec_new", &[40]).answer("civl_open", &[5]);
        let files = ee_sim::tech::capture_rec::CivilizationFiles::from_world(&ee_sim::World::new());
        let mut upgrades = vec![7];
        assert_eq!(load_civilization(&mut fake, &files, b"cbgate1\0x", false, 3, &mut upgrades), 5);
        let calls = fake.calls();
        assert!(
            calls.contains("civl_find(\"Civilizations\\\\cbgate1.civ\", out)\ncivl_spec_new()\ncivl_global_volume()")
        );
        assert!(
            calls.ends_with(
                "civl_open(FileHandle(40))\ncivl_close(FileHandle(40))\ncivl_delete(FileHandle(40))\n\
                 civl_capture(\"cbgate1\", false, 5, 3, [7], Recording { opened: false })"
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
        assert_eq!(load_civilization(&mut fake, &files, b"napaj", false, 3, &mut upgrades), 0);
        assert_eq!(upgrades, [9]);
        assert!(!fake.calls().contains("civl_open"));
        // the player's own folder has only what is in it
        load_civilization(&mut fake, &files, b"napaj", true, 3, &mut upgrades);
        assert!(fake.calls().contains("civl_open"));
    }

    #[test]
    fn an_empty_file_reads_as_nothing() {
        let mut fake = Fake::default();
        fake.text("civl_directory", b"d/").out("civl_find", 30);
        let files = ee_sim::tech::capture_rec::CivilizationFiles::from_world(&ee_sim::World::new());
        let mut upgrades = Vec::new();
        let r = load_civilization(&mut fake, &files, b"x", true, 3, &mut upgrades);
        let calls = fake.calls();
        assert!(calls.contains("civl_length(FileHandle(30))\ncivl_read(FileHandle(30), 0, out)\n"), "{calls}");
        assert!(calls.starts_with("civl_directory(true, out)\n"), "{calls}");
        assert!(calls.ends_with(&format!("civl_capture(\"x\", true, {r}, 3, [], Recording {{ opened: false }})")));
    }
}

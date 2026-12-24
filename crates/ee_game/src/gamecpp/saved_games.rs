//! "update_saved_games" (EECommandLine.cpp's EEUpdateSavedGames and EEConvertGameFile, game core round 10): every
//! saved game and scenario loaded and saved again as "UPDATED <name>", a log written beside the exe, each original
//! deleted once its conversion succeeded. The C++ calls are EECommandLine.cpp's EECommandLineOp cases.

use std::ffi::CStr;

use ee_base::fs::spec::{FileSpec, TempSpec};
use ee_base::time::{current_time, TimeOfDay};
use ee_base::ustring::startup_path;

use crate::sim_world::ReleasedWorld;

/// The log's first line (the C++'s `%02ld/%02ld/%02ld, %02ld:%02ld.%02ld`, the month counted from 1).
pub fn saved_games_log_start(t: &TimeOfDay) -> String {
    format!(
        "Saved game conversion started on {:02}/{:02}/{:02}, {:02}:{:02}.{:02}\n",
        t.month + 1,
        t.day,
        t.year,
        t.hour,
        t.minute,
        t.second
    )
}

/// A file the pass converts: not one it made (`Find("UPDATED ", 0) != 0`).
pub fn saved_games_wanted(name: &[u8]) -> bool {
    !name.starts_with(b"UPDATED ")
}

/// The one-line verdict after "Beginning conversion of file ...".
pub fn saved_games_verdict(converted: bool) -> &'static str {
    if converted {
        "success!\n"
    } else {
        "failed!\n"
    }
}

/// A line of the conversion log, flushed at once (`fputs` then `fflush`): a conversion that crashes the game keeps the
/// lines naming the file it was on.
fn puts(log: &mut FileSpec, text: &[u8]) {
    if log.has_stream() {
        let bytes: Vec<u8> = text.iter().copied().filter(|&b| b != 0).collect();
        log.write_stream(&bytes);
        log.flush_stream();
    }
}

/// EEConvertGameFile: loads one saved game or scenario from a directory and saves it again under a new name; the
/// first error.
fn convert(
    owner: &'static crate::sim_world::WorldCell,
    session: &ee_sim::world::game_hooks::SharedWorld,
    directory: &[u8],
    file: &[u8],
    new_file: &[u8],
    world: &mut ReleasedWorld<'_>,
) -> ee_base::fs::Result<()> {
    // EELoadSavedGameFile(file, true, false, directory, 0)
    super::persist_save::reload_from_directory(file, false, directory, world, owner)
        .map_err(|failure| failure.error)?;
    world.command(|sim_world| {
        super::camera_io::CameraIoHost::new(sim_world, owner, &owner.camera).set_changed();
        super::camera_host::update(owner, session, 1., sim_world);
        // SaveGame(new_file, TMGetTime(), directory)
        super::persist_save::save_game(owner, new_file, current_time() as u32, directory, sim_world)
            .map_err(|failure| failure.error)
    })
}

/// Finish enumeration before a conversion creates or deletes files in this folder.
fn matching_names(search: &mut FileSpec, pattern: &CStr) -> Vec<Vec<u8>> {
    let mut file = TempSpec::startup();
    let mut names = Vec::new();
    let mut status = search.first_file(pattern, &mut file.0, startup_path(false), startup_path(true));
    while status == Ok(()) {
        let name = file.0.file.bytes();
        if saved_games_wanted(name) {
            names.push(name.to_vec());
        }
        status = search.next_file(&mut file.0);
    }
    names
}

/// One folder's pass: the files matching `pattern` not made by an earlier pass, each converted and its original
/// deleted when that succeeded.
fn folder(
    owner: &'static crate::sim_world::WorldCell,
    session: &ee_sim::world::game_hooks::SharedWorld,
    log: &mut FileSpec,
    directory: &[u8],
    pattern: &CStr,
    world: &mut ReleasedWorld<'_>,
) {
    let mut search = TempSpec::startup();
    search.0.directory.append_bytes(directory);
    for name in matching_names(&mut search.0, pattern) {
        let mut line = b"Beginning conversion of file ".to_vec();
        line.extend_from_slice(&name);
        line.extend_from_slice(b"... ");
        puts(log, &line);
        let mut updated = b"UPDATED ".to_vec();
        updated.extend_from_slice(&name);
        let converted = convert(owner, session, directory, &name, &updated, world).is_ok();
        puts(log, saved_games_verdict(converted).as_bytes());
        if converted {
            let mut original = TempSpec::startup();
            original.0.directory.append_bytes(directory);
            original.0.file.assign_bytes(&name);
            let _ = original.0.basic_delete();
        }
    }
}

/// EEUpdateSavedGames: with the plane models made and a local server started. Every reload waits for the media loader,
/// so the World is held for one step at a time.
pub fn ee_gamecpp_update_saved_games(
    owner: &'static crate::sim_world::WorldCell,
    session: &ee_sim::world::game_hooks::SharedWorld,
    world: &mut ReleasedWorld<'_>,
) {
    super::startup::create_plane_models(&owner.graphics());
    super::comm_delete(false);
    super::entry_new_server(owner);
    if let Some(s) = super::net::global().server {
        s.start_threads().ok();
    }
    let time = super::time_of_day();
    let mut log = TempSpec::startup();
    log.0.file.assign_bytes(b"saved game conversion.log");
    let _ = log.0.basic_delete();
    let _ = log.0.create();
    if log.0.fopen(c"w") == Ok(()) {
        puts(&mut log.0, saved_games_log_start(&time).as_bytes());
        folder(owner, session, &mut log.0, b"Data\\Saved Games\\", c"*.ees", world);
        folder(owner, session, &mut log.0, b"Data\\Scenarios\\", c"*.scn", world);
        puts(&mut log.0, b"Conversion completed!\n");
        let _ = log.0.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_log_line_counts_months_from_one_and_pads_to_two() {
        let t = TimeOfDay { month: 0, day: 5, year: 2026, hour: 9, minute: 3, second: 7 };
        assert_eq!(saved_games_log_start(&t), "Saved game conversion started on 01/05/2026, 09:03.07\n");
    }

    #[test]
    fn only_files_not_yet_updated_are_converted() {
        assert!(saved_games_wanted(b"my game.ees"));
        assert!(saved_games_wanted(b"x UPDATED y.ees"));
        assert!(!saved_games_wanted(b"UPDATED my game.ees"));
        assert_eq!(saved_games_verdict(true), "success!\n");
        assert_eq!(saved_games_verdict(false), "failed!\n");
    }

    #[test]
    fn enumeration_keeps_separate_names_and_skips_previous_conversions() {
        let dir = std::env::temp_dir().join(format!("ee_saved_games_scan_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for file in ["one.ees", "two.ees", "UPDATED one.ees", "other.scn"] {
            std::fs::write(dir.join(file), b"").unwrap();
        }
        let mut spec = TempSpec::new();
        let mut directory = dir.to_string_lossy().into_owned().into_bytes();
        directory.push(std::path::MAIN_SEPARATOR as u8);
        spec.0.directory.assign_bytes(&directory);
        let mut names = matching_names(&mut spec.0, c"*.ees");
        std::fs::remove_dir_all(dir).unwrap();
        names.sort();
        assert_eq!(names, [b"one.ees".to_vec(), b"two.ees".to_vec()]);
    }

    #[test]
    fn a_log_line_is_on_disk_before_the_log_closes() {
        // wave 8 (5bed16fcf) replaced fputs + fflush with an unflushed fwrite: the lines stayed in the stream's buffer
        let dir = std::env::temp_dir().join(format!("ee_saved_games_log_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut spec = ee_base::fs::spec::TempSpec::new();
        let mut directory = dir.to_string_lossy().into_owned().into_bytes();
        directory.push(std::path::MAIN_SEPARATOR as u8);
        spec.0.directory.assign_bytes(&directory);
        spec.0.file.assign_bytes(b"conversion.log");
        assert_eq!(spec.0.fopen(c"wb"), Ok(()));
        puts(&mut spec.0, b"Beginning conversion of file a\0b.ees\n");
        let on_disk = std::fs::read(dir.join("conversion.log")).unwrap();
        let _ = spec.0.close();
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(on_disk, b"Beginning conversion of file ab.ees\n");
    }
}

//! A lobby game's scenario or saved game as the host picks and shares it (Internet and LAN alike): the files a game
//! type lists (`Data\Scenarios\*.scn`, `Data\Saved Games\*.ees`), their bytes, and the seats they give.
//!
//! The seats a file gives (the slot patches the share carries) are planned in `ee_net::lobby::seats`, re-exported
//! here: the service plans them again from the room it changes. A scenario's count comes from its header as the
//! original's `EECheckSavedGameOptions` counts it ([`file_seats`]).
//!
//! Not kept, as the room has nowhere to put them: a saved player's starting citizens, and a saved observer's being
//! one (their seat is a player's; the old room flagged it as an observer's).

use ee_lobby_api::GameMode;

pub use ee_net::lobby::seats::{
    scenario_patches, scenario_people, seat_patches, seat_plan, FileSeats, SavedPlayer, SeatError,
};

/// The data folder and the extension of a game type's files (`None`: a random map has none).
pub fn folder(mode: GameMode) -> Option<(&'static str, &'static str)> {
    match mode {
        GameMode::RandomMap => None,
        GameMode::Scenario => Some(("Scenarios", ".scn")),
        GameMode::SavedGame => Some(("Saved Games", ".ees")),
    }
}

/// `name` without its extension (as the file list shows it).
pub fn display_name(name: &str) -> &str {
    match name.rfind('.') {
        Some(at) if at > 0 => &name[..at],
        _ => name,
    }
}

/// Whether `name` is a plain file name with `extension` (case-insensitive).
fn has_extension(name: &str, extension: &str) -> bool {
    name.len() > extension.len()
        && name.is_char_boundary(name.len() - extension.len())
        && name[name.len() - extension.len()..].eq_ignore_ascii_case(extension)
        && !name.contains(['/', '\\'])
}

/// The files `mode` lists, by file name (extension included), sorted case-insensitively.
pub fn list(mode: GameMode) -> Vec<String> {
    use ee_base::plat_sys::game_file::{self, ATTR_DIRECTORY};
    let Some((folder, extension)) = folder(mode) else { return Vec::new() };
    let pattern = format!("Data\\{folder}\\*{extension}");
    let Ok(entries) = game_file::find(pattern.as_bytes()) else { return Vec::new() };
    let mut names: Vec<String> = entries
        .into_iter()
        .filter(|entry| entry.attributes & ATTR_DIRECTORY == 0)
        .filter_map(|entry| String::from_utf8(entry.name).ok())
        .filter(|name| has_extension(name, extension))
        .collect();
    names.sort_by_key(|name| name.to_lowercase());
    names
}

/// The bytes of `name` in `mode`'s folder.
pub fn read(mode: GameMode, name: &str) -> Result<Vec<u8>, String> {
    let (folder, _) = folder(mode).ok_or("a random map has no file")?;
    let path = format!("Data\\{folder}\\{name}");
    ee_base::plat_sys::game_file::read(path.as_bytes()).map_err(|error| error.to_string())
}

/// The seats of the file `name` of `mode`, from its header's options; `None` when its header cannot be read (or for
/// a random map).
#[cfg(not(test))]
pub fn file_seats(mode: GameMode, name: &str, sim_world: &ee_sim::World) -> Option<FileSeats> {
    use crate::gamecpp::{global_objects as gobj, persist_parts, records, wstr};
    let (folder, _) = folder(mode)?;
    let directory = format!("{folder}\\");
    let file = crate::screens::ui15a_direct::find_save_game_file(name.as_bytes(), directory.as_bytes()).ok()?;
    let header = persist_parts::Header::new(sim_world);
    let loaded = persist_parts::ee_gamecpp_hdr_load_from_file(header.0 as *mut std::ffi::c_void, file, sim_world) == 0;
    let seats = loaded.then(|| {
        let options = persist_parts::hdr_options(header.0);
        let player = |index: usize| records::options_player(gobj::opt_slot(options, index as u32));
        match mode {
            GameMode::Scenario => {
                // EECheckSavedGameOptions (load type 1): the scenario's human and every open player of its count
                // that is not kept for the computer (mB36)
                let count = persist_parts::with_header(header.0, |f| f.mNumPlayers).saturating_sub(1) as usize;
                let open = (0..16.min(count)).filter(|&index| player(index).mType == 0 && !player(index).mB36);
                FileSeats::Scenario(1 + open.count())
            }
            _ => FileSeats::Saved(
                (0..super::launch::ROOM_PLAYERS)
                    .map(|index| {
                        let slot = gobj::opt_slot(options, index as u32);
                        let fields = player(index);
                        let name = String::from_utf8_lossy(&wstr::bytes(gobj::opt_player_name(slot))).into_owned();
                        SavedPlayer { kind: fields.mType, name, team: fields.mTeam, color: fields.mColor }
                    })
                    .collect(),
            ),
        }
    });
    file.free();
    seats
}

/// (Tests have no game data: no file header reads.)
#[cfg(test)]
pub fn file_seats(_mode: GameMode, _name: &str) -> Option<FileSeats> {
    None
}

/// `IDS_THERE_ARE_TOO_MANY_PLAYERS_TO_PLAY` with the scenario's `count`.
#[cfg(not(test))]
pub fn too_many_players_text(count: usize) -> String {
    use crate::screens::editor_selt::{c_format, EeScreensSeltArg as Arg};
    let format = crate::screens::game_calls::string(ee_base::string_ids::IDS_THERE_ARE_TOO_MANY_PLAYERS_TO_PLAY);
    String::from_utf8_lossy(&c_format(&format, &[Arg::Number(count as i64)])).into_owned()
}

/// (Tests have no string table.)
#[cfg(test)]
pub fn too_many_players_text(count: usize) -> String {
    format!("too many players: {count}")
}

#[cfg(test)]
#[path = "game_files_tests.rs"]
mod tests;

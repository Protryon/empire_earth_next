//! A lobby game's scenario or saved game as the host picks and shares it (Internet and LAN alike): the files a game
//! type lists (`Data\Scenarios\*.scn`, `Data\Saved Games\*.ees`), their bytes, and the seats they give.
//!
//! A saved game's seats follow the original lobby's `EELobbySetupSavedGame`: every player seated in the room keeps
//! their slot and takes the saved player of their name's team and colour (a seated player who is not in the saved
//! game refuses it, `EELobbyInterface.PlayerNotInGame`); the other saved players, in order, take the free slots in
//! order: a computer a computer slot, a human (or observer) a seat reserved for their name (`ee_lobby_rooms`: only
//! that player joins it), an open or closed one an open or closed slot. The launch then maps room slot `i` to game
//! player `i` (`launch::plan`), as the original's `EELobbyFillPlayers`.
//!
//! A scenario gives each of the room's humans and observers one of its open players (`EEGameState::Create`); its
//! count comes from its header as the original's `EECheckSavedGameOptions` counts it, and more people refuse it.
//!
//! Not kept, as the room has nowhere to put them: a saved player's starting citizens, and a saved observer's being
//! one (their seat is a player's; the old room flagged it as an observer's).

use ee_lobby_api::{GameMode, SlotKind, SlotPatch, Staging};

/// A game player of a saved game's options (`EEGameOptionsPlayer`, the eight lobby seats).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SavedPlayer {
    /// `mType`: 0 a computer, 1 a human, 2 an observer, 3 open, 4 closed.
    pub kind: u32,
    pub name: String,
    pub team: u32,
    pub color: u32,
}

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

/// What a shared file says about the room's seats.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FileSeats {
    /// A saved game's eight lobby seats ([`seat_patches`]).
    Saved(Vec<SavedPlayer>),
    /// A multiplayer scenario's people at most ([`scenario_patches`]).
    Scenario(usize),
}

/// Why a file cannot seat the room's people.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SeatError {
    /// A player seated in the room who is not in the saved game.
    NotInGame(String),
    /// More people in the room than the scenario has players for (its count).
    TooMany(usize),
}

/// The slot patches that seat the room's people for `seats` ([`seat_patches`], [`scenario_patches`]).
pub fn seat_plan(seats: &FileSeats, staging: &Staging) -> Result<Vec<(u8, SlotPatch)>, SeatError> {
    match seats {
        FileSeats::Saved(saved) => seat_patches(saved, staging).map_err(SeatError::NotInGame),
        FileSeats::Scenario(count) => scenario_patches(*count, staging).map_err(SeatError::TooMany),
    }
}

/// The seats of the file `name` of `mode`, from its header's options; `None` when its header cannot be read (or for
/// a random map).
#[cfg(not(test))]
pub fn file_seats(mode: GameMode, name: &str) -> Option<FileSeats> {
    use crate::gamecpp::{global_objects as gobj, persist_parts, records, wstr};
    let (folder, _) = folder(mode)?;
    let directory = format!("{folder}\\");
    let file = crate::screens::ui15a_direct::find_save_game_file(name.as_bytes(), directory.as_bytes()).ok()?;
    let header = persist_parts::Header::new();
    let loaded = persist_parts::ee_gamecpp_hdr_load_from_file(header.0 as *mut std::ffi::c_void, file) == 0;
    let seats = loaded.then(|| {
        let options = persist_parts::hdr_options(header.0);
        let player = |index: usize| records::opt_player_mut(gobj::opt_slot(options, index as u32));
        match mode {
            GameMode::Scenario => {
                // EECheckSavedGameOptions (load type 1): the scenario's human and every open player of its count
                // that is not kept for the computer (mB36)
                let count = persist_parts::hdr_mut(header.0).mNumPlayers.saturating_sub(1) as usize;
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
    let format = crate::screens::game_calls::string(ee_base::string_ids::IDS_THERE_ARE_TOO_MANY_PLAYERS_TO_PLAY as u32);
    String::from_utf8_lossy(&c_format(&format, &[Arg::Number(count as i64)])).into_owned()
}

/// (Tests have no string table.)
#[cfg(test)]
pub fn too_many_players_text(count: usize) -> String {
    format!("too many players: {count}")
}

/// The people a scenario game gives one of its players: the room's seated humans and its observers.
pub fn scenario_people(staging: &Staging) -> usize {
    let rooms = staging.game.max_players.min(super::launch::ROOM_PLAYERS as u8);
    staging
        .slots
        .iter()
        .filter(|slot| match slot.kind {
            SlotKind::Human => slot.index < rooms && slot.user.is_some(),
            SlotKind::Observer => slot.user.is_some(),
            _ => false,
        })
        .count()
}

/// The slot patches for a multiplayer scenario of `count` people at most (`EECheckSavedGameOptions`: the game maps
/// every human and observer to one of the scenario's open players, `EEGameState::Create`): `Err(count)` when the
/// room's people are more; otherwise the open player slots past the room's room for more are closed. A reserved seat
/// is open once the game type is a scenario.
pub fn scenario_patches(count: usize, staging: &Staging) -> Result<Vec<(u8, SlotPatch)>, usize> {
    let rooms = staging.game.max_players.min(super::launch::ROOM_PLAYERS as u8);
    let player_slot = |slot: &&ee_lobby_api::Slot| slot.index < rooms;
    let mut free = count.checked_sub(scenario_people(staging)).ok_or(count)?;
    let mut patches = Vec::new();
    let mut open: Vec<_> = staging
        .slots
        .iter()
        .filter(|slot| player_slot(slot) && matches!(slot.kind, SlotKind::Open | SlotKind::Reserved))
        .map(|slot| slot.index)
        .collect();
    open.sort_unstable();
    for index in open {
        if free > 0 {
            free -= 1;
        } else {
            patches.push((index, SlotPatch { kind: Some(SlotKind::Closed), ..SlotPatch::default() }));
        }
    }
    Ok(patches)
}

/// The slot patches that seat the saved game's players in `staging`'s room ([`self`]'s rules), by slot index; `Err`
/// names a player seated in the room who is not in the saved game.
pub fn seat_patches(saved: &[SavedPlayer], staging: &Staging) -> Result<Vec<(u8, SlotPatch)>, String> {
    let rooms = staging.game.max_players.min(super::launch::ROOM_PLAYERS as u8);
    let saved = &saved[..saved.len().min(super::launch::ROOM_PLAYERS)];
    // the saved humans' and observers' names, each at its last place (the original's std::map)
    let place = |name: &str| {
        saved.iter().rposition(|player| matches!(player.kind, 1 | 2) && player.name.eq_ignore_ascii_case(name))
    };
    let mut free_players: Vec<usize> = (0..saved.len()).collect();
    let mut free_slots: Vec<u8> = Vec::new();
    let mut patches = Vec::new();
    for index in 0..rooms {
        let slot = staging.slots.iter().find(|slot| slot.index == index);
        let seated = slot.filter(|slot| slot.kind == SlotKind::Human).and_then(|slot| slot.user.as_ref());
        let Some(user) = seated else {
            free_slots.push(index);
            continue;
        };
        let at = place(&user.name).ok_or_else(|| user.name.clone())?;
        let player = &saved[at];
        free_players.retain(|&free| free != at);
        let patch = SlotPatch {
            team: Some(team(player)),
            color: (player.kind == 1).then(|| color(player)),
            reserved_name: Some(player.name.clone()),
            ..SlotPatch::default()
        };
        patches.push((index, patch));
    }
    for (index, at) in free_slots.iter().zip(free_players) {
        patches.push((*index, seat_patch(&saved[at])));
    }
    // a slot past the saved game's players stays as it is
    patches.sort_by_key(|(index, _)| *index);
    Ok(patches)
}

fn team(player: &SavedPlayer) -> u8 {
    u8::try_from(player.team).unwrap_or(0)
}

fn color(player: &SavedPlayer) -> u8 {
    player.color as u8
}

/// A free slot from a saved player (`EELobbySetSlot`).
fn seat_patch(player: &SavedPlayer) -> SlotPatch {
    let kind = |kind| SlotPatch { kind: Some(kind), ..SlotPatch::default() };
    match player.kind {
        0 => SlotPatch { team: Some(team(player)), ..kind(SlotKind::Computer) },
        1 | 2 if !player.name.is_empty() => SlotPatch {
            reserved_name: Some(player.name.clone()),
            team: Some(team(player)),
            color: (player.kind == 1).then(|| color(player)),
            ..kind(SlotKind::Reserved)
        },
        3 => kind(SlotKind::Open),
        _ => kind(SlotKind::Closed),
    }
}

#[cfg(test)]
#[path = "game_files_tests.rs"]
mod tests;

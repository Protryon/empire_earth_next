//! The room's seats for a shared scenario or saved game (the game's file picker, `ee_game::lobby::game_files`): the
//! slot patches the host sends after the settings name the file ([`LobbyAction::ShareFile`](super::LobbyAction)).
//!
//! A saved game's seats follow the original lobby's `EELobbySetupSavedGame`: every player seated in the room keeps
//! their slot and takes the saved player of their name's team and colour (a seated player who is not in the saved
//! game refuses it, `EELobbyInterface.PlayerNotInGame`); the other saved players, in order, take the free slots in
//! order: a computer a computer slot, a human (or observer) a seat reserved for their name (`ee_lobby_rooms`: only
//! that player joins it), an open or closed one an open or closed slot. The launch then maps room slot `i` to game
//! player `i`, as the original's `EELobbyFillPlayers`.
//!
//! A scenario gives each of the room's humans and observers one of its open players (`EEGameState::Create`); more
//! people refuse it.

use ee_lobby_api::{SlotKind, SlotPatch, Staging};

/// The room's player slots a launch maps to game players (the original lobby's eight).
pub const ROOM_PLAYERS: usize = 8;

/// A game player of a saved game's options (`EEGameOptionsPlayer`, the eight lobby seats).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SavedPlayer {
    /// `mType`: 0 a computer, 1 a human, 2 an observer, 3 open, 4 closed.
    pub kind: u32,
    pub name: String,
    pub team: u32,
    pub color: u32,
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

/// The people a scenario game gives one of its players: the room's seated humans and its observers.
pub fn scenario_people(staging: &Staging) -> usize {
    let rooms = staging.game.max_players.min(ROOM_PLAYERS as u8);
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
    let rooms = staging.game.max_players.min(ROOM_PLAYERS as u8);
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
    let rooms = staging.game.max_players.min(ROOM_PLAYERS as u8);
    let saved = &saved[..saved.len().min(ROOM_PLAYERS)];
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
#[path = "seats_tests.rs"]
mod tests;

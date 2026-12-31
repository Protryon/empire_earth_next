//! The room's seats for a shared scenario or saved game (the game's file picker, `ee_game::lobby::game_files`): the
//! slot patches the host sends after the settings name the file ([`LobbyAction::ShareFile`](super::LobbyAction)).
//! The service plans them from the staging the settings change returns, and again from a fresh read when a patch is
//! refused (a player joined between the host's view and the share).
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

#[cfg(not(target_arch = "wasm32"))]
use ee_lobby_api::{Id, ProblemCode};
use ee_lobby_api::{SlotKind, SlotPatch, Staging};
#[cfg(not(target_arch = "wasm32"))]
use ee_lobby_client::client::{ClientError, LobbyClient};

#[cfg(not(target_arch = "wasm32"))]
use super::LobbyProblem;

/// Every room slot can be a player. Slots beyond the room's limit are for observers.
pub const ROOM_PLAYERS: usize = ee_lobby_api::validate::limits::MAX_PLAYERS_MAX as usize;

/// Who had a seat of a saved game.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SavedSeat {
    #[default]
    Computer,
    Human,
    Observer,
    Open,
    Closed,
}

/// A game player of a saved game's options (`EEGameOptionsPlayer`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SavedPlayer {
    pub kind: SavedSeat,
    pub name: String,
    pub team: u32,
    pub color: u32,
}

/// What a shared file says about the room's seats.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FileSeats {
    /// A saved game's lobby seats ([`seat_patches`]).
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
    /// A saved player would be omitted by a room with too few playing seats.
    RoomTooSmall { required: usize, available: usize },
}

impl std::fmt::Display for SeatError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotInGame(name) => write!(f, "{name} is not in the saved game"),
            Self::TooMany(count) => write!(f, "the scenario has {count} players, fewer than the room's people"),
            Self::RoomTooSmall { required, available } => {
                write!(f, "The saved game needs {required} player slots. This room has {available}.")
            }
        }
    }
}

impl std::error::Error for SeatError {}

/// Seats the room for a shared file: the slot patches planned from `staging` (the room the settings change returned)
/// and sent in order. A patch refused as invalid while the room's slots changed under the plan (a player joined the
/// slot it changes since) is planned once more from the room read again; refused again,
/// [`LobbyProblem::SeatsChanged`]. A refusal with the room unchanged is the server's own.
#[cfg(not(target_arch = "wasm32"))]
pub async fn seat_room(
    client: &LobbyClient,
    game: &Id,
    seats: &FileSeats,
    mut staging: Staging,
) -> Result<Staging, LobbyProblem> {
    for attempt in 0..2 {
        let plan = seat_plan(seats, &staging).map_err(LobbyProblem::Seats)?;
        let planned = staging.slots.clone();
        match send_patches(client, game, &plan, staging).await {
            Ok(seated) => return Ok(seated),
            Err(ClientError::Problem(problem)) if problem.code == ProblemCode::Invalid => {
                if attempt > 0 {
                    return Err(LobbyProblem::SeatsChanged);
                }
                staging = client.staging(game).await?;
                if !seats_changed(&planned, &staging) {
                    return Err(ClientError::Problem(problem).into());
                }
            }
            Err(error) => return Err(error.into()),
        }
    }
    Err(LobbyProblem::SeatsChanged)
}

/// Whether someone took or left a slot since `planned` (the patches the plan sent change only kinds, names,
/// teams and colours of slots nobody holds, or a holder's team and colour).
#[cfg(not(target_arch = "wasm32"))]
fn seats_changed(planned: &[ee_lobby_api::Slot], now: &Staging) -> bool {
    let people = |slots: &mut dyn Iterator<Item = &ee_lobby_api::Slot>| {
        slots.filter_map(|slot| slot.user.as_ref().map(|user| (slot.index, user.id.clone()))).collect::<Vec<_>>()
    };
    people(&mut planned.iter()) != people(&mut now.slots.iter())
}

/// The slot patches of a seat plan in order; the room after the last (`staging` with none).
#[cfg(not(target_arch = "wasm32"))]
async fn send_patches(
    client: &LobbyClient,
    game: &Id,
    plan: &[(u8, SlotPatch)],
    mut staging: Staging,
) -> Result<Staging, ClientError> {
    for (slot, patch) in plan {
        staging = client.update_slot(game, *slot, patch).await?;
    }
    Ok(staging)
}

/// The slot patches that seat the room's people for `seats` ([`seat_patches`], [`scenario_patches`]).
pub fn seat_plan(seats: &FileSeats, staging: &Staging) -> Result<Vec<(u8, SlotPatch)>, SeatError> {
    match seats {
        FileSeats::Saved(saved) => seat_patches(saved, staging),
        FileSeats::Scenario(count) => scenario_patches(*count, staging),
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
/// every human and observer to one of the scenario's open players, `EEGameState::Create`): [`SeatError::TooMany`] when the
/// room's people are more; otherwise the open player slots past the room's room for more are closed. A reserved seat
/// is open once the game type is a scenario.
pub fn scenario_patches(count: usize, staging: &Staging) -> Result<Vec<(u8, SlotPatch)>, SeatError> {
    let rooms = staging.game.max_players.min(ROOM_PLAYERS as u8);
    let player_slot = |slot: &&ee_lobby_api::Slot| slot.index < rooms;
    let mut free = count.checked_sub(scenario_people(staging)).ok_or(SeatError::TooMany(count))?;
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

/// The slot patches that seat the saved game's players in `staging`'s room ([`self`]'s rules), by slot index;
/// [`SeatError::NotInGame`] for a player seated in the room who is not in the saved game.
pub fn seat_patches(saved: &[SavedPlayer], staging: &Staging) -> Result<Vec<(u8, SlotPatch)>, SeatError> {
    let rooms = staging.game.max_players.min(ROOM_PLAYERS as u8);
    let saved = &saved[..saved.len().min(ROOM_PLAYERS)];
    // the saved humans' and observers' names, each at its last place (the original's std::map)
    let place = |name: &str| {
        saved.iter().rposition(|player| {
            matches!(player.kind, SavedSeat::Human | SavedSeat::Observer) && player.name.eq_ignore_ascii_case(name)
        })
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
        let at = place(&user.name).ok_or_else(|| SeatError::NotInGame(user.name.clone()))?;
        let player = &saved[at];
        free_players.retain(|&free| free != at);
        let patch = SlotPatch {
            team: Some(team(player)),
            color: color(player),
            reserved_name: Some(player.name.clone()),
            ..SlotPatch::default()
        };
        patches.push((index, patch));
    }
    // An observer who is already watching must not also be required in a
    // reserved playing seat. A saved observer can rejoin as an observer
    // even when all playing seats are full.
    for user in staging.slots.iter().filter(|slot| slot.kind == SlotKind::Observer).filter_map(|s| s.user.as_ref()) {
        if let Some(at) = place(&user.name).filter(|&at| saved[at].kind == SavedSeat::Observer) {
            free_players.retain(|&free| free != at);
        }
    }
    // Do not silently omit a human or computer when sharing a large save
    // with a smaller room.
    if let Some(last) = free_players.iter().rposition(|&at| match saved[at].kind {
        SavedSeat::Computer => true,
        SavedSeat::Human => !saved[at].name.is_empty(),
        SavedSeat::Observer | SavedSeat::Closed | SavedSeat::Open => false,
    }) {
        if last >= free_slots.len() {
            return Err(SeatError::RoomTooSmall { required: patches.len() + last + 1, available: rooms.into() });
        }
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

fn color(player: &SavedPlayer) -> Option<u8> {
    (player.kind != SavedSeat::Observer && player.color < ROOM_PLAYERS as u32).then_some(player.color as u8)
}

/// A free slot from a saved player (`EELobbySetSlot`).
fn seat_patch(player: &SavedPlayer) -> SlotPatch {
    let kind = |kind| SlotPatch { kind: Some(kind), ..SlotPatch::default() };
    match player.kind {
        SavedSeat::Computer => SlotPatch { team: Some(team(player)), color: color(player), ..kind(SlotKind::Computer) },
        SavedSeat::Human | SavedSeat::Observer if !player.name.is_empty() => SlotPatch {
            reserved_name: Some(player.name.clone()),
            team: Some(team(player)),
            color: color(player),
            ..kind(SlotKind::Reserved)
        },
        SavedSeat::Open => kind(SlotKind::Open),
        _ => kind(SlotKind::Closed),
    }
}

#[cfg(test)]
#[path = "seats_tests.rs"]
mod tests;

//! A shared file's seats in the room, as the original lobby set them up.

use super::*;
use serde_json::{json, Value};

fn user(id: &str, name: &str) -> Value {
    json!({"id": id, "name": name, "presence": "in_staging"})
}

/// A four-player room: the host in slot 0, `Bea` in slot 2, slot 1 a computer, slot 3 open.
fn room() -> Staging {
    serde_json::from_value(json!({
        "game": {"id": "game_0001", "name": "Game", "host": user("user_host", "Host"), "players": 2,
                 "maxPlayers": 4, "status": "open", "passwordProtected": false},
        "slots": [
            {"index": 0, "kind": "human", "user": user("user_host", "Host")},
            {"index": 1, "kind": "computer"},
            {"index": 2, "kind": "human", "user": user("user_beaa", "Bea")},
            {"index": 3, "kind": "open"},
        ],
        "settings": {}, "revision": 1}))
    .unwrap()
}

fn saved(kind: SavedSeat, name: &str, team: u32, color: u32) -> SavedPlayer {
    SavedPlayer { kind, name: name.to_owned(), team, color }
}

#[test]
fn seated_players_keep_their_slots_and_the_rest_fill_the_free_ones_in_order() {
    let players = [
        saved(SavedSeat::Human, "Ann", 1, 4),
        saved(SavedSeat::Computer, "", 2, 0),
        saved(SavedSeat::Human, "bea", 2, 6),
        saved(SavedSeat::Human, "Host", 1, 2),
        saved(SavedSeat::Open, "", 0, 0),
        saved(SavedSeat::Closed, "", 0, 0),
        saved(SavedSeat::Closed, "", 0, 0),
        saved(SavedSeat::Closed, "", 0, 0),
    ];
    let patches = seat_patches(&players, &room()).unwrap();
    let reserved = |name: &str, team, color| SlotPatch {
        kind: Some(SlotKind::Reserved),
        reserved_name: Some(name.to_owned()),
        team: Some(team),
        color: Some(color),
        ..SlotPatch::default()
    };
    let seated = |name: &str, team, color| SlotPatch {
        reserved_name: Some(name.to_owned()),
        team: Some(team),
        color: Some(color),
        ..SlotPatch::default()
    };
    assert_eq!(
        patches,
        [
            (0, seated("Host", 1, 2)),
            // the free slots 1 and 3 take the saved players 0 and 1 (2 and 3 are seated)
            (1, reserved("Ann", 1, 4)),
            (2, seated("bea", 2, 6)),
            (3, SlotPatch { kind: Some(SlotKind::Computer), team: Some(2), ..SlotPatch::default() }),
        ]
    );
}

#[test]
fn a_seated_player_missing_from_the_saved_game_refuses_it() {
    let players = [saved(SavedSeat::Human, "Host", 1, 2), saved(SavedSeat::Human, "Ann", 2, 3)];
    assert_eq!(seat_patches(&players, &room()), Err(SeatError::NotInGame("Bea".to_owned())));
}

#[test]
fn empty_saved_names_close_and_observers_are_reserved_without_a_colour() {
    let players = [
        saved(SavedSeat::Human, "Host", 0, 0),
        saved(SavedSeat::Observer, "Watcher", 3, 5),
        saved(SavedSeat::Human, "", 0, 0),
        saved(SavedSeat::Human, "Bea", 0, 1),
    ];
    let patches = seat_patches(&players, &room()).unwrap();
    assert_eq!(patches[1].1.kind, Some(SlotKind::Reserved));
    assert_eq!((patches[1].1.team, patches[1].1.color), (Some(3), None));
    assert_eq!(patches[3].1.kind, Some(SlotKind::Closed), "a nameless human's seat closes");
}

#[test]
fn a_scenario_takes_the_rooms_people_up_to_its_players_and_closes_the_open_slots_past_them() {
    // two people (Host, Bea), one open slot: a scenario for three keeps it open, one for two closes it
    assert_eq!(scenario_patches(3, &room()), Ok(Vec::new()));
    let closed = SlotPatch { kind: Some(SlotKind::Closed), ..SlotPatch::default() };
    assert_eq!(scenario_patches(2, &room()), Ok(vec![(3, closed.clone())]));
    assert_eq!(scenario_patches(1, &room()), Err(SeatError::TooMany(1)), "more people than players");
    // a seated observer is one of the scenario's people too (the game maps observers to its players)
    let mut watched = room();
    watched.slots.push(
        serde_json::from_value(json!({"index": 8, "kind": "observer", "user": user("user_obs", "Obs")})).unwrap(),
    );
    assert_eq!(scenario_patches(2, &watched), Err(SeatError::TooMany(2)));
    assert_eq!(scenario_patches(3, &watched), Ok(vec![(3, closed)]));
}

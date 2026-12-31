//! The staging room as the game's options and players.

use super::*;
use ee_sim::ai::seat::ComputerEngine;
use serde_json::{json, Value};

fn user(id: &str, name: &str) -> Value {
    json!({"id": id, "name": name, "presence": "in_staging"})
}

fn staging(slots: Value, settings: Value) -> Staging {
    serde_json::from_value(json!({
        "game": {"id": "game_0001", "name": "Game", "host": user("user_host", "Host"), "players": 2,
                 "maxPlayers": 4, "status": "open", "passwordProtected": false},
        "slots": slots, "settings": settings, "revision": 1}))
    .unwrap()
}

fn id(text: &str) -> Id {
    text.parse().unwrap()
}

#[test]
fn defaults_are_the_staging_screens() {
    let o = options(&Default::default());
    let d = ScreenSettings::default();
    assert_eq!(o.load_type, 0);
    assert_eq!(o.map_size, Some(d.map_size_idx as u32));
    assert_eq!((o.epoch_start, o.epoch_end), (d.starting_epoch_idx as i32, d.ending_epoch_idx as i32));
    assert_eq!(o.variant, d.variant_idx as u32 + 1);
    assert_eq!(o.speed, Some(d.game_speed_idx as u32));
    assert_eq!(o.unit_limit, d.unit_limit);
    assert_eq!(o.unit_limit, 2_000);
    assert_eq!(options(&serde_json::from_str(r#"{"unitLimit":10000}"#).unwrap()).unit_limit, 10_000);
    assert_eq!(options(&serde_json::from_str(r#"{"unitLimit":5000}"#).unwrap()).unit_limit, 5_000);
    assert_eq!((o.custom_civs, o.reveal_map), (d.custom_civs_allowed, d.reveal_map));
}

#[test]
fn settings_map_as_the_lans_room_options() {
    let settings = serde_json::from_value(json!({
        "mode": "scenario", "mapType": 3, "mapSize": 7, "startEpoch": 2, "endEpoch": 9, "resources": 0,
        "variant": 2, "difficulty": 3, "speed": 9, "unitLimit": 1200, "wonders": 1,
        "flags": {"reveal_map": true, "lock_teams": true, "custom_civs_allowed": false}}))
    .unwrap();
    let o = options(&settings);
    assert_eq!(o.load_type, 1, "a scenario is load type 1");
    assert_eq!(o.map_size, None, "out of range: the defaults' kept");
    assert_eq!(o.speed, None);
    assert_eq!((o.map_type, o.resources, o.epoch_start, o.epoch_end), (3, 0, 2, 9));
    assert_eq!((o.variant, o.difficulty, o.unit_limit, o.wonders), (3, 3, 1200, 1));
    assert!(o.reveal_map && o.lock_teams && !o.custom_civs && !o.lock_speed);
}

#[test]
fn a_scenario_or_saved_game_names_its_file() {
    let file = "a".repeat(64);
    let named = |mode: &str, file: Option<&str>| {
        options(
            &serde_json::from_value(json!({"mode": mode, "file": file, "fileName": "Island.scn", "mapType": 4}))
                .unwrap(),
        )
    };
    let scenario = named("scenario", Some(&file));
    assert_eq!((scenario.load_type, scenario.file_name.as_deref()), (1, Some("Island.scn")));
    assert_eq!(named("saved_game", Some(&file)).file_name.as_deref(), Some("Island.scn"));
    assert_eq!(named("random_map", Some(&file)).file_name, None, "a random map has no file");
    assert_eq!(named("scenario", None).file_name, None, "no file shared yet");
    assert_eq!((file_folder(1), file_folder(2), file_folder(0)), (Some("Scenarios"), Some("Saved Games"), None));
}

#[test]
fn only_plain_file_names_are_written() {
    assert_eq!(safe_file_name("Island Wars.scn"), Some("Island Wars.scn"));
    for bad in
        ["", "../x.scn", "a/b.scn", "a\\b.sav", "C:x.sav", ".hidden", " padded.scn", "nul\0.scn", "CON.scn", "x.scn."]
    {
        assert_eq!(safe_file_name(bad), None, "{bad:?}");
    }
}

#[test]
fn a_shared_file_leaves_the_player_s_own_of_that_name() {
    let root = std::env::temp_dir().join(format!("ee_shared_file_{}", std::process::id()));
    let folder = root.join("Scenarios");
    let files = || {
        let text = |e: std::fs::DirEntry| {
            (e.file_name().into_string().unwrap(), std::fs::read_to_string(e.path()).unwrap_or_default())
        };
        let mut files: Vec<_> = std::fs::read_dir(&folder).unwrap().map(|e| text(e.unwrap())).collect();
        files.sort();
        files
    };
    let list = |list: &[(&str, &str)]| list.iter().map(|(n, t)| (n.to_string(), t.to_string())).collect::<Vec<_>>();
    let write = |bytes: &str| write_shared_file(&folder, "Isle 1.5.scn", bytes.as_bytes());
    assert_eq!(write("mine").unwrap(), None);
    let changed = std::fs::metadata(folder.join("Isle 1.5.scn")).unwrap().modified().unwrap();
    assert_eq!(write("mine").unwrap(), None);
    assert_eq!(files(), list(&[("Isle 1.5.scn", "mine")]));

    std::fs::write(folder.join("Isle 1.5 (2).scn"), "older").unwrap();
    assert_eq!(write("host's").unwrap().as_deref(), Some("Isle 1.5 (3).scn"));
    let kept = [("Isle 1.5 (2).scn", "older"), ("Isle 1.5 (3).scn", "mine"), ("Isle 1.5.scn", "host's")];
    assert_eq!(files(), list(&kept));
    assert_eq!(std::fs::metadata(folder.join("Isle 1.5 (3).scn")).unwrap().modified().unwrap(), changed);

    // The host's file cannot be written: the player's stays under its name.
    std::fs::create_dir(folder.join("Isle 1.5.scn.tmp")).unwrap();
    assert!(write("another").is_err());
    let blocked = [&kept[..], &[("Isle 1.5.scn.tmp", "")]].concat();
    assert_eq!(files(), list(&blocked));
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_free_name_is_a_plain_one_too() {
    assert_eq!(numbered_name("Isle.scn", 2), "Isle (2).scn");
    assert_eq!(numbered_name("Isle", 12), "Isle (12)");
    let long = format!("{}.scn", "\u{e9}".repeat(118));
    assert_eq!(safe_file_name(&long), Some(long.as_str()));
    let free = numbered_name(&long, 100);
    assert_eq!(safe_file_name(&free), Some(free.as_str()));
    assert!(free.ends_with("\u{e9} (100).scn"), "{free}");
}

#[test]
fn players_host_first_by_name() {
    let s = staging(
        json!([
            {"index": 0, "kind": "human", "user": user("user_join", "Joiner"), "team": 2, "color": 4,
             "ready": true, "hasFiles": true},
            {"index": 1, "kind": "computer", "team": 1, "ready": false, "hasFiles": true},
            {"index": 2, "kind": "human", "user": user("user_host", "Host"), "team": 1, "ready": false,
             "hasFiles": true},
            {"index": 3, "kind": "closed", "team": 0, "ready": false, "hasFiles": true},
            {"index": 8, "kind": "observer", "user": user("user_look", "Looker"), "team": 0, "ready": false,
             "hasFiles": true}
        ]),
        json!({}),
    );
    let plan = plan(&s, &id("user_join")).unwrap();
    assert_eq!(plan.players.len(), GAME_PLAYERS);
    assert_eq!(plan.name, "Joiner");
    assert_eq!(plan.humans, 3, "the two humans and the observer connect");
    use PlayerKind::{Closed, Computer, Human, Observer};
    let kinds: Vec<_> = plan.players.iter().map(|p| p.kind).take(5).collect();
    assert_eq!(
        kinds,
        [Human, Computer, Human, Closed, Closed],
        "the host swapped to player 0, the observer not among the seats"
    );
    assert_eq!((plan.players[0].name.as_str(), plan.players[0].is_local), ("Host", false));
    assert_eq!(plan.players[0].color, Some(2), "a slot without a colour has its index's");
    let joiner = &plan.players[2];
    assert_eq!((joiner.name.as_str(), joiner.is_local, joiner.color, joiner.team), ("Joiner", true, Some(4), Some(2)));
    assert_eq!(plan.players[1].team, Some(1));
    assert!(plan.players[3..8].iter().all(|p| p.kind == Closed));
    let looker = &plan.players[8];
    assert_eq!((looker.kind, looker.name.as_str(), looker.is_local), (Observer, "Looker", false), "the observer at 8");
    assert_eq!((looker.color, looker.team), (None, None), "an observer has no colour or team of the room's");
    assert!(plan.players[9..].iter().all(|p| p.kind == Closed));

    assert!(super::plan(&s, &id("user_none")).is_none(), "not seated: no session");
}

/// The host's per-slot starting citizens reach the game (they used to be always the default 5).
#[test]
fn players_carry_the_hosts_starting_citizens() {
    let s = staging(
        json!([
            {"index": 0, "kind": "human", "user": user("user_host", "Host"), "team": 1, "ready": true,
             "hasFiles": true, "startingCitizens": 12},
            {"index": 1, "kind": "computer", "team": 2, "ready": true, "hasFiles": true, "startingCitizens": 20},
            {"index": 2, "kind": "human", "user": user("user_join", "Joiner"), "team": 2, "ready": true,
             "hasFiles": true}
        ]),
        json!({}),
    );
    let plan = plan(&s, &id("user_join")).unwrap();
    let citizens: Vec<_> = plan.players[..3].iter().map(|p| p.citizens).collect();
    assert_eq!(citizens, [Some(12), Some(20), None], "unset: the game's default");
}

#[test]
fn observers_follow_the_seats_and_connect() {
    let s = staging(
        json!([
            {"index": 0, "kind": "human", "user": user("user_host", "Host"), "team": 0, "ready": true,
             "hasFiles": true},
            {"index": 1, "kind": "open", "team": 0, "ready": false, "hasFiles": true},
            {"index": 9, "kind": "observer", "user": user("user_two", "Second"), "team": 0, "ready": false,
             "hasFiles": true},
            {"index": 8, "kind": "observer", "user": user("user_one", "First"), "team": 3, "ready": false,
             "hasFiles": true},
            {"index": 10, "kind": "observer", "team": 0, "ready": false, "hasFiles": true}
        ]),
        json!({}),
    );
    let plan = plan(&s, &id("user_two")).unwrap();
    assert_eq!(plan.name, "Second", "an observer is seated by name too");
    assert_eq!(plan.humans, 3);
    let observers: Vec<_> = plan.players[8..11].iter().map(|p| (p.kind, &*p.name)).collect();
    assert_eq!(
        observers,
        [(PlayerKind::Observer, "First"), (PlayerKind::Observer, "Second"), (PlayerKind::Closed, "")],
        "slot order; an open observer slot is none"
    );
    assert!(plan.players[9].is_local);
    assert_eq!(plan.players[8].team, None, "an observer slot's team is not carried");
}

#[test]
fn every_room_size_can_use_all_sixteen_connections() {
    for limit in 2..=16 {
        let mut slots = Vec::new();
        for i in (0..16).rev() {
            let person =
                if i == 0 { user("user_host", "Host") } else { user(&format!("account_{i}"), &format!("Player {i}")) };
            let kind = if i < limit { "human" } else { "observer" };
            slots.push(json!({"index": i, "kind": kind, "user": person, "team": 8, "startingCitizens": 19}));
        }
        let mut room = staging(json!(slots), json!({}));
        room.game.max_players = limit;
        for account in ["user_host", "account_15"] {
            let setup = plan(&room, &id(account)).unwrap();
            assert_eq!(setup.humans, 16);
            assert_eq!(setup.players.iter().filter(|p| p.is_local).count(), 1);
            assert_eq!(setup.players[15].is_local, account == "account_15");
            for (index, p) in setup.players.iter().enumerate() {
                if index < usize::from(limit) {
                    assert_eq!(
                        (p.kind, p.color, p.team, p.citizens),
                        (PlayerKind::Human, Some(index as u32), Some(8), Some(19))
                    );
                } else {
                    assert_eq!((p.kind, p.color, p.team, p.citizens), (PlayerKind::Observer, None, None, None));
                }
            }
        }
    }
}

#[test]
fn a_sparse_high_seat_keeps_its_number_and_computer_settings() {
    let mut room = staging(
        json!([
            {"index": 15, "kind": "computer", "computerDifficulty": 2, "computerEngine": 2, "team": 7, "startingCitizens": 18},
            {"index": 0, "kind": "human", "user": user("user_host", "Host")}
        ]),
        json!({}),
    );
    room.game.max_players = 16;
    let me = id("user_host");
    let setup = plan(&room, &me).unwrap();
    assert!(setup.players[1..15].iter().all(|p| p.kind == PlayerKind::Closed));
    let cpu = &setup.players[15];
    assert_eq!(
        (cpu.kind, cpu.engine, cpu.computer_difficulty),
        (PlayerKind::Computer, ComputerEngine::Listed(0), Some(2))
    );
    assert_eq!((cpu.team, cpu.citizens, cpu.color), (Some(7), Some(18), Some(15)));
    room.game.max_players = 15;
    assert!(plan(&room, &me).is_none(), "the last seat is reserved for observers");
    room.game.max_players = 16;
    room.slots[0].index = 16;
    assert!(plan(&room, &me).is_none(), "out-of-range room slot");
    room.slots[0].index = 0;
    assert!(plan(&room, &me).is_none(), "duplicate room slot");
}

#[test]
fn a_computer_s_ai_and_own_difficulty_and_the_lock_are_carried_a_civilization_is_not() {
    let s = staging(
        json!([
            {"index": 0, "kind": "human", "user": user("user_host", "Host"), "team": 1, "civilization": "Rome",
             "ready": true, "hasFiles": true},
            {"index": 1, "kind": "computer", "computerDifficulty": 3, "computerEngine": 2, "team": 2, "color": 14,
             "civilization": "Greece", "ready": true, "hasFiles": true},
            {"index": 2, "kind": "computer", "ready": true, "hasFiles": true}
        ]),
        json!({"difficulty": 1, "flags": {"lock_difficulty": true}}),
    );
    let plan = plan(&s, &id("user_host")).unwrap();
    assert_eq!(plan.options.difficulty, 1, "the game's difficulty is the room's");
    assert!(plan.options.lock_difficulty);
    let computer = &plan.players[1];
    assert_eq!((computer.kind, computer.team, computer.color), (PlayerKind::Computer, Some(2), Some(14)));
    assert_eq!((computer.engine, computer.computer_difficulty), (ComputerEngine::Listed(0), Some(3)));
    let plain = &plan.players[2];
    assert_eq!(
        (plain.engine, plain.computer_difficulty),
        (ComputerEngine::Classic, None),
        "the classic at the game's difficulty"
    );
    assert!(!options(&ee_lobby_api::GameSettings::default()).lock_difficulty, "no lock unless the room sets it");
}

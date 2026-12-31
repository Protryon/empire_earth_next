//! The staging rules without a host: each request's checks, in their order, and the events and presence changes it
//! produces.

use ee_lobby_api::event::RemovalReason;
use ee_lobby_api::game::GameListQuery;
use ee_lobby_api::{
    CreateGame, Event, GameChatText, GameSettings, GameStatus, Id, Identity, JoinGame, Launch, LaunchRoute,
    ProblemCode, Sha256, SlotKind, SlotPatch,
};
use ee_lobby_rooms::{slot_index, Audience, GamePlace, Games, Member, Outbox, PlaceChange, RoomError, SharedGames};
use time::OffsetDateTime;

fn id(text: &str) -> Id {
    text.parse().unwrap()
}

fn member(name: &str) -> Member {
    Member { id: id(&format!("{name}-0001")), name: name.to_owned() }
}

fn identity() -> Identity {
    Identity { build: "b".into(), data: "d".into(), mods: None }
}

fn create(name: &str, max_players: u8, password: Option<&str>) -> CreateGame {
    CreateGame {
        name: name.into(),
        password: password.map(str::to_owned),
        max_players,
        skill: None,
        room_id: None,
        identity: identity(),
        settings: GameSettings::default(),
    }
}

fn join(observer: bool) -> JoinGame {
    JoinGame { password: None, identity: identity(), observer }
}

fn code<T: std::fmt::Debug>(result: Result<T, RoomError>) -> ProblemCode {
    result.unwrap_err().code().expect("a refusal")
}

fn file(byte: char) -> Sha256 {
    std::iter::repeat_n(byte, 64).collect::<String>().parse().unwrap()
}

/// Games with `host` hosting game `game0001` (4 players), and an empty outbox.
fn hosted() -> (Games, Id) {
    let mut games = Games::default();
    let game = id("game0001");
    games.host(game.clone(), member("host"), create("Test Game", 4, None), &mut Outbox::default());
    (games, game)
}

fn joined(games: &mut Games, game: &Id, who: &Member) {
    games.join(game, who.clone(), &join(false), &mut Outbox::default()).unwrap();
}

fn event_kinds(out: &Outbox) -> Vec<&'static str> {
    out.events
        .iter()
        .map(|(_, event)| match event {
            Event::Staging(_) => "staging",
            Event::GameListed(_) => "game_listed",
            Event::GameUnlisted(_) => "game_unlisted",
            Event::RemovedFromGame(_) => "removed_from_game",
            Event::Chat(_) => "chat",
            Event::Launch(_) => "launch",
            _ => "other",
        })
        .collect()
}

#[test]
fn hosting_seats_the_host_and_announces_the_game() {
    let mut games = Games::default();
    let mut out = Outbox::default();
    let host = member("host");
    let hosted = games.host(id("game0001"), host.clone(), create("Test Game", 4, None), &mut out);
    assert_eq!(hosted.dissolved, None);
    assert_eq!(hosted.staging.revision, 1);
    assert_eq!(event_kinds(&out), ["staging", "game_listed"]);
    assert_eq!(out.events[0].0, Audience::account(&host.id));
    assert_eq!(out.events[1].0, Audience::Everyone);
    assert_eq!(
        out.places,
        [PlaceChange {
            account: host.id.clone(),
            name: "host".into(),
            place: Some(GamePlace::Staging(id("game0001")))
        }]
    );
    assert_eq!(games.game_of(&host.id), Some(&id("game0001")));
}

#[test]
fn hosting_again_dissolves_the_hosts_old_game() {
    let (mut games, old) = hosted();
    let guest = member("guest");
    joined(&mut games, &old, &guest);
    let mut out = Outbox::default();
    let hosted = games.host(id("game0002"), member("host"), create("Second", 2, None), &mut out);
    assert_eq!(hosted.dissolved, Some(old.clone()));
    assert!(games.find(&old).is_err());
    assert_eq!(games.game_of(&guest.id), None, "the old game's members are out of it");
    assert_eq!(event_kinds(&out), ["removed_from_game", "game_unlisted", "staging", "game_listed"]);
}

#[test]
fn joins_are_refused_in_order() {
    let (mut games, game) = hosted();
    let guest = member("guest");
    let mut out = Outbox::default();
    assert_eq!(code(games.join(&id("nogame01"), guest.clone(), &join(false), &mut out)), ProblemCode::NotFound);

    let current = games.find_mut(&game).unwrap();
    current.password = Some("secret".into());
    current.banned.insert(guest.id.clone());
    current.phase = ee_lobby_rooms::Phase::InProgress;
    let wrong = JoinGame {
        password: Some("nope".into()),
        identity: Identity { build: "x".into(), ..identity() },
        ..join(false)
    };
    assert_eq!(code(games.join(&game, guest.clone(), &wrong, &mut out)), ProblemCode::GameStarted);
    games.find_mut(&game).unwrap().phase = ee_lobby_rooms::Phase::Staging;
    assert_eq!(code(games.join(&game, guest.clone(), &wrong, &mut out)), ProblemCode::Banned);
    games.find_mut(&game).unwrap().banned.clear();
    assert_eq!(code(games.join(&game, guest.clone(), &wrong, &mut out)), ProblemCode::WrongPassword);
    let right = JoinGame { password: Some("secret".into()), ..wrong.clone() };
    assert_eq!(code(games.join(&game, guest.clone(), &right, &mut out)), ProblemCode::IdentityMismatch);
    let modded = Identity { mods: Some("m".into()), ..identity() };
    let right = JoinGame { identity: modded, ..right };
    assert_eq!(code(games.join(&game, guest.clone(), &right, &mut out)), ProblemCode::ModsMismatch);
    for index in 1..4 {
        games.find_mut(&game).unwrap().slots[index].occupant = ee_lobby_rooms::Occupant::Closed;
    }
    let right = JoinGame { identity: identity(), ..right };
    assert_eq!(code(games.join(&game, guest.clone(), &right, &mut out)), ProblemCode::GameFull);
    assert!(out.events.is_empty(), "a refusal changes nothing");

    let observer = JoinGame { observer: true, ..right };
    let joined = games.join(&game, guest.clone(), &observer, &mut out).unwrap();
    assert_eq!(joined.staging.slots.last().unwrap().kind, SlotKind::Observer);
    assert_eq!(joined.staging.revision, 2);
}

#[test]
fn joining_again_is_a_no_op_and_joining_elsewhere_leaves() {
    let (mut games, game) = hosted();
    let guest = member("guest");
    joined(&mut games, &game, &guest);
    let mut out = Outbox::default();
    let again = games.join(&game, guest.clone(), &join(false), &mut out).unwrap();
    assert!(out.events.is_empty());
    assert_eq!(again.staging.revision, 2);

    let other = id("game0002");
    games.host(other.clone(), member("other"), create("Other", 2, None), &mut Outbox::default());
    let mut out = Outbox::default();
    let moved = games.join(&other, guest.clone(), &join(false), &mut out).unwrap();
    assert_eq!(moved.dissolved, None);
    assert_eq!(games.find(&game).unwrap().slot_of(&guest.id), None);
    assert_eq!(games.game_of(&guest.id), Some(&other));
    assert_eq!(event_kinds(&out), ["staging", "game_listed", "staging", "game_listed"]);
}

#[test]
fn a_joiner_needs_the_games_file() {
    let (mut games, game) = hosted();
    games.find_mut(&game).unwrap().settings.file = Some(file('a'));
    let guest = member("guest");
    joined(&mut games, &game, &guest);
    let staging = games.staging_for(&game, &guest.id).unwrap();
    assert!(staging.slots[0].has_files && !staging.slots[1].has_files);

    let mut out = Outbox::default();
    games.mark_has_files(&guest.id, &file('b'), &mut out);
    assert!(out.events.is_empty(), "another file changes nothing");
    games.mark_has_files(&guest.id, &file('a'), &mut out);
    assert!(games.staging_for(&game, &guest.id).unwrap().slots[1].has_files);
    assert_eq!(event_kinds(&out), ["staging", "game_listed"]);
    let mut out = Outbox::default();
    games.mark_has_files(&guest.id, &file('a'), &mut out);
    assert!(out.events.is_empty(), "having it again is no change");
}

#[test]
fn staging_is_for_members_and_hosts_rule() {
    let (mut games, game) = hosted();
    let guest = member("guest");
    assert_eq!(code(games.staging_for(&game, &guest.id)), ProblemCode::Forbidden);
    joined(&mut games, &game, &guest);
    assert!(games.staging_for(&game, &guest.id).is_ok());
    let mut out = Outbox::default();
    assert_eq!(code(games.dissolve_by(&game, &guest.id, &mut out)), ProblemCode::Forbidden);
    assert_eq!(code(games.check_upload(&game, &guest.id)), ProblemCode::Forbidden);
    assert_eq!(code(games.launch_file(&game, &guest.id)), ProblemCode::Forbidden);
    assert_eq!(code(games.check_upload(&id("nogame01"), &guest.id)), ProblemCode::NotFound);
    assert!(games.check_upload(&game, &member("host").id).is_ok());
}

#[test]
fn leaving_frees_the_slot_and_the_host_leaving_dissolves() {
    let (mut games, game) = hosted();
    let guest = member("guest");
    let stranger = member("stranger");
    joined(&mut games, &game, &guest);
    let mut out = Outbox::default();
    assert_eq!(games.leave_game(&game, &stranger.id, &mut out), Ok(None));
    assert!(out.events.is_empty());
    assert_eq!(games.leave_game(&game, &guest.id, &mut out), Ok(None));
    assert_eq!(games.find(&game).unwrap().slots[1].kind(), SlotKind::Open);
    assert_eq!(out.places, [PlaceChange { account: guest.id.clone(), name: "guest".into(), place: None }]);

    joined(&mut games, &game, &guest);
    let mut out = Outbox::default();
    assert_eq!(games.leave_game(&game, &member("host").id, &mut out), Ok(Some(game.clone())));
    assert_eq!(event_kinds(&out), ["removed_from_game", "game_unlisted"]);
    match &out.events[0] {
        (Audience::Accounts(to), Event::RemovedFromGame(removed)) => {
            assert_eq!(to, std::slice::from_ref(&guest.id));
            assert_eq!(removed.reason, RemovalReason::HostLeft);
        }
        other => panic!("{other:?}"),
    }
    assert!(games.games.is_empty() && games.member_of.is_empty());
}

#[test]
fn leaving_after_the_host_is_idempotent_and_preserves_the_next_game() {
    let (mut games, game) = hosted();
    let guest = member("guest");
    let host = member("host");
    joined(&mut games, &game, &guest);
    games.leave_game(&game, &host.id, &mut Outbox::default()).unwrap();
    let mut out = Outbox::default();
    assert_eq!(games.leave_game(&game, &guest.id, &mut out), Ok(None));
    assert_eq!(games.leave_game(&game, &host.id, &mut out), Ok(None));

    let next = id("game0002");
    games.host(next.clone(), guest.clone(), create("Next", 2, None), &mut Outbox::default());
    assert_eq!(games.leave_game(&game, &guest.id, &mut out), Ok(None));
    assert_eq!(games.member_of.get(&guest.id), Some(&next));
    assert!(out.places.is_empty() && out.events.is_empty());
}

#[test]
fn the_host_dissolving_tells_the_others_why() {
    let (mut games, game) = hosted();
    joined(&mut games, &game, &member("guest"));
    let mut out = Outbox::default();
    games.dissolve_by(&game, &member("host").id, &mut out).unwrap();
    let Event::RemovedFromGame(removed) = &out.events[0].1 else { panic!() };
    assert_eq!(removed.reason, RemovalReason::Dissolved);
}

#[test]
fn kicks_ban_and_are_checked() {
    let (mut games, game) = hosted();
    let host = member("host");
    let guest = member("guest");
    joined(&mut games, &game, &guest);
    let mut out = Outbox::default();
    assert_eq!(code(games.kick(&game, &guest.id, &host.id, false, &mut out)), ProblemCode::Forbidden);
    assert_eq!(code(games.kick(&game, &host.id, &host.id, false, &mut out)), ProblemCode::Invalid);
    assert_eq!(code(games.kick(&game, &host.id, &member("nobody").id, false, &mut out)), ProblemCode::NotFound);
    assert!(out.events.is_empty());

    games.kick(&game, &host.id, &guest.id, true, &mut out).unwrap();
    assert_eq!(event_kinds(&out), ["removed_from_game", "staging", "game_listed"]);
    let (to, Event::RemovedFromGame(removed)) = &out.events[0] else { panic!() };
    assert_eq!((to, removed.reason), (&Audience::account(&guest.id), RemovalReason::Banned));
    assert_eq!(code(games.join(&game, guest.clone(), &join(false), &mut out)), ProblemCode::Banned);
}

#[test]
fn settings_clear_ready_and_a_new_file_resets_who_has_it() {
    let (mut games, game) = hosted();
    let host = member("host");
    let guest = member("guest");
    joined(&mut games, &game, &guest);
    games.set_ready(&game, &guest.id, true, &mut Outbox::default()).unwrap();
    let mut out = Outbox::default();
    let patch = serde_json::json!({"mapSize": 3});
    assert_eq!(code(games.update_settings(&game, &guest.id, &patch, &mut out)), ProblemCode::Forbidden);
    assert_eq!(code(games.update_settings(&game, &host.id, &serde_json::json!([1]), &mut out)), ProblemCode::Invalid);
    assert_eq!(
        code(games.update_settings(&game, &host.id, &serde_json::json!({"mapSize": "big"}), &mut out)),
        ProblemCode::Invalid
    );

    let staging = games.update_settings(&game, &host.id, &patch, &mut out).unwrap();
    assert_eq!(staging.settings.map_size, Some(3));
    assert!(!staging.slots[1].ready, "a change clears ready");
    assert!(staging.slots[1].has_files, "no file is needed yet");
    let revision = staging.revision;
    let mut out = Outbox::default();
    let same = games.update_settings(&game, &host.id, &patch, &mut out).unwrap();
    assert_eq!(same.revision, revision, "an unchanged result changes nothing");
    assert!(out.events.is_empty());

    let staging =
        games.update_settings(&game, &host.id, &serde_json::json!({"file": file('c').as_str()}), &mut out).unwrap();
    assert!(staging.slots[0].has_files && !staging.slots[1].has_files);
    games.find_mut(&game).unwrap().phase = ee_lobby_rooms::Phase::InProgress;
    assert_eq!(code(games.update_settings(&game, &host.id, &patch, &mut out)), ProblemCode::GameStarted);
}

#[test]
fn a_full_room_keeps_distinct_colors_as_people_join_and_swap() {
    let mut games = Games::default();
    let game = id("game0016");
    let host = member("host");
    let mut out = Outbox::default();
    games.host(game.clone(), host.clone(), create("Full Room", 16, None), &mut out);
    let patch = |team, color| SlotPatch { team: Some(team), color: Some(color), ..SlotPatch::default() };
    games.update_slot(&game, &host.id, 0, &patch(8, 15), &mut out).unwrap();
    for i in 1..16 {
        joined(&mut games, &game, &member(&format!("guest{i}")));
    }
    let last = member("guest15");
    let before = games.find(&game).unwrap().staging();
    assert_eq!(before.slots[15].color, Some(0));
    assert_eq!(code(games.update_slot(&game, &last.id, 15, &patch(1, 15), &mut out)), ProblemCode::Invalid);
    assert_eq!(code(games.update_slot(&game, &host.id, 15, &patch(9, 2), &mut out)), ProblemCode::Invalid);
    assert_eq!(code(games.update_slot(&game, &host.id, 15, &patch(1, 16), &mut out)), ProblemCode::Invalid);
    assert_eq!(games.find(&game).unwrap().staging(), before);
    let after = games.update_slot(&game, &host.id, 15, &patch(8, 15), &mut out).unwrap();
    assert_eq!(after.slots[15].team, 8);
    assert!(after.slots.iter().all(|slot| slot.color.unwrap_or(slot.index) == slot.index));
}

#[test]
fn slots_follow_who_may_change_what() {
    let (mut games, game) = hosted();
    let host = member("host");
    let guest = member("guest");
    joined(&mut games, &game, &guest);
    let mut out = Outbox::default();
    let team = SlotPatch { team: Some(2), color: Some(5), ..SlotPatch::default() };
    let computer = SlotPatch { kind: Some(SlotKind::Computer), computer_difficulty: Some(3), ..SlotPatch::default() };

    assert_eq!(code(games.update_slot(&game, &member("nobody").id, 1, &team, &mut out)), ProblemCode::Forbidden);
    assert_eq!(code(games.update_slot(&game, &guest.id, 0, &team, &mut out)), ProblemCode::Forbidden, "not their own");
    assert_eq!(code(games.update_slot(&game, &guest.id, 2, &computer, &mut out)), ProblemCode::Forbidden);
    let civ = SlotPatch { civilization: Some(Some("Rome".into())), ..SlotPatch::default() };
    assert_eq!(code(games.update_slot(&game, &guest.id, 1, &civ, &mut out)), ProblemCode::Forbidden, "only the host");
    let staging = games.update_slot(&game, &guest.id, 1, &team, &mut out).unwrap();
    assert_eq!((staging.slots[1].team, staging.slots[1].color), (2, Some(5)));

    let kick = SlotPatch { kind: Some(SlotKind::Open), ..SlotPatch::default() };
    assert_eq!(code(games.update_slot(&game, &host.id, 1, &kick, &mut out)), ProblemCode::Invalid);
    let person = SlotPatch { kind: Some(SlotKind::Human), ..SlotPatch::default() };
    assert_eq!(code(games.update_slot(&game, &host.id, 2, &person, &mut out)), ProblemCode::Invalid);
    assert_eq!(code(games.update_slot(&game, &host.id, 2, &team, &mut out)), ProblemCode::Invalid, "open: no team");
    let difficulty = SlotPatch { computer_difficulty: Some(1), ..SlotPatch::default() };
    assert_eq!(code(games.update_slot(&game, &host.id, 1, &difficulty, &mut out)), ProblemCode::Invalid);
    assert_eq!(code(games.update_slot(&game, &host.id, 5, &computer, &mut out)), ProblemCode::Invalid, "observer seat");

    let staging = games.update_slot(&game, &host.id, 2, &computer, &mut out).unwrap();
    assert_eq!((staging.slots[2].kind, staging.slots[2].computer_difficulty), (SlotKind::Computer, Some(3)));
    assert!(staging.slots[2].ready && staging.slots[2].has_files, "computers are always ready");
    let mut out = Outbox::default();
    games.update_slot(&game, &host.id, 2, &computer, &mut out).unwrap();
    assert!(out.events.is_empty(), "a change that does not show is not announced");

    // port: a computer's AI goes with it, and changes on a computer (the host's) without resetting its difficulty
    let engine = SlotPatch { computer_engine: Some(4), ..SlotPatch::default() };
    assert_eq!(code(games.update_slot(&game, &guest.id, 2, &engine, &mut out)), ProblemCode::Forbidden);
    assert_eq!(code(games.update_slot(&game, &host.id, 3, &engine, &mut out)), ProblemCode::Invalid, "not a computer");
    let staging = games.update_slot(&game, &host.id, 2, &engine, &mut out).unwrap();
    let slot = &staging.slots[2];
    assert_eq!((slot.kind, slot.computer_engine, slot.computer_difficulty), (SlotKind::Computer, Some(4), Some(3)));
    let open = SlotPatch { kind: Some(SlotKind::Open), ..SlotPatch::default() };
    let staging = games.update_slot(&game, &host.id, 2, &open, &mut out).unwrap();
    assert_eq!(staging.slots.get(2).and_then(|s| s.computer_engine), None, "an open slot keeps no AI");

    assert_eq!(slot_index("15"), Ok(15));
    assert_eq!(slot_index("16").unwrap_err().code(), Some(ProblemCode::Invalid));
    assert_eq!(slot_index("x").unwrap_err().code(), Some(ProblemCode::Invalid));
}

/// port: the original's per-slot starting citizens (the new lobby used to drop them, so every change elsewhere showed
/// 5 again and every game started with 5): the host's, 1 to 20, kept when other settings change.
#[test]
fn starting_citizens_are_the_hosts_and_survive_other_changes() {
    let (mut games, game) = hosted();
    let host = member("host");
    let guest = member("guest");
    joined(&mut games, &game, &guest);
    let mut out = Outbox::default();
    let citizens = |n| SlotPatch { starting_citizens: Some(n), ..SlotPatch::default() };
    assert_eq!(code(games.update_slot(&game, &guest.id, 1, &citizens(9), &mut out)), ProblemCode::Forbidden);
    assert_eq!(code(games.update_slot(&game, &host.id, 1, &citizens(0), &mut out)), ProblemCode::Invalid);
    assert_eq!(code(games.update_slot(&game, &host.id, 1, &citizens(21), &mut out)), ProblemCode::Invalid);
    assert_eq!(code(games.update_slot(&game, &host.id, 2, &citizens(9), &mut out)), ProblemCode::Invalid, "open");
    let invalid = SlotPatch { kind: Some(SlotKind::Computer), ..citizens(21) };
    assert_eq!(code(games.update_slot(&game, &host.id, 2, &invalid, &mut out)), ProblemCode::Invalid);
    assert_eq!(games.staging_for(&game, &host.id).unwrap().slots[2].kind, SlotKind::Open);
    assert!(out.events.is_empty());
    let staging = games.update_slot(&game, &host.id, 1, &citizens(12), &mut out).unwrap();
    assert_eq!(staging.slots[1].starting_citizens, Some(12));
    assert!(!out.events.is_empty(), "the change is announced to everyone");
    let team = SlotPatch { team: Some(2), ..SlotPatch::default() };
    games.update_slot(&game, &guest.id, 1, &team, &mut out).unwrap();
    let settings = serde_json::json!({"mode": "random_map"});
    games.update_settings(&game, &host.id, &settings, &mut out).unwrap();
    let staging = games.staging_for(&game, &host.id).unwrap();
    assert_eq!((staging.slots[1].team, staging.slots[1].starting_citizens), (2, Some(12)));
    assert_eq!(staging.slots[0].starting_citizens, None, "unset: the default");
}

#[test]
fn ready_is_for_members_in_staging() {
    let (mut games, game) = hosted();
    let guest = member("guest");
    let mut out = Outbox::default();
    assert_eq!(code(games.set_ready(&game, &guest.id, true, &mut out)), ProblemCode::Forbidden);
    joined(&mut games, &game, &guest);
    games.set_ready(&game, &guest.id, true, &mut out).unwrap();
    assert_eq!(event_kinds(&out), ["staging", "game_listed"]);
    let mut out = Outbox::default();
    games.set_ready(&game, &guest.id, true, &mut out).unwrap();
    assert!(out.events.is_empty(), "no change, no event");
    games.find_mut(&game).unwrap().phase = ee_lobby_rooms::Phase::InProgress;
    assert_eq!(code(games.set_ready(&game, &guest.id, false, &mut out)), ProblemCode::GameStarted);
}

#[test]
fn chat_reaches_the_game_or_the_senders_team() {
    let (mut games, game) = hosted();
    let host = member("host");
    let red = member("red");
    let blue = member("blue");
    joined(&mut games, &game, &red);
    joined(&mut games, &game, &blue);
    let team = |games: &mut Games, who: &Member, team| {
        let patch = SlotPatch { team: Some(team), ..SlotPatch::default() };
        let index = games.find(&game).unwrap().slot_of(&who.id).unwrap() as u8;
        games.update_slot(&game, &who.id, index, &patch, &mut Outbox::default()).unwrap();
    };
    team(&mut games, &host, 1);
    team(&mut games, &red, 1);
    team(&mut games, &blue, 2);
    let say = |games: &Games, who: &Member, team_only| {
        let mut out = Outbox::default();
        let chat = GameChatText { text: "hi".into(), team_only };
        games.chat(&game, who, chat, OffsetDateTime::UNIX_EPOCH, &mut out).map(|()| out.events.remove(0).0)
    };
    let mut all = vec![host.id.clone(), red.id.clone(), blue.id.clone()];
    all.sort();
    assert_eq!(say(&games, &red, false), Ok(Audience::Accounts(all)));
    let mut ones = vec![host.id.clone(), red.id.clone()];
    ones.sort();
    assert_eq!(say(&games, &red, true), Ok(Audience::Accounts(ones)));
    team(&mut games, &blue, 0);
    assert_eq!(say(&games, &blue, true), Ok(Audience::account(&blue.id)), "team 0 is no team");
    assert_eq!(say(&games, &member("nobody"), false).unwrap_err().code(), Some(ProblemCode::Forbidden));
}

fn launch_of(game: &Id) -> impl FnMut(&Id, u16) -> Launch + '_ {
    move |member, peer| Launch {
        game_id: game.clone(),
        peer,
        route: LaunchRoute::Relay {
            ticket: format!("{member}-{peer}"),
            relay: url::Url::parse("ws://relay.invalid/").unwrap(),
        },
    }
}

#[test]
fn launch_waits_for_ready_players_and_files() {
    let (mut games, game) = hosted();
    let host = member("host");
    let guest = member("guest");
    let watcher = member("watcher");
    joined(&mut games, &game, &guest);
    games.join(&game, watcher.clone(), &join(true), &mut Outbox::default()).unwrap();
    let mut out = Outbox::default();
    assert_eq!(code(games.launch(&game, &guest.id, None, true, &mut out, launch_of(&game))), ProblemCode::Forbidden);
    assert_eq!(code(games.launch(&game, &host.id, None, true, &mut out, launch_of(&game))), ProblemCode::NotReady);
    games.set_ready(&game, &guest.id, true, &mut out).unwrap();

    games.update_settings(&game, &host.id, &serde_json::json!({"file": file('d').as_str()}), &mut out).unwrap();
    assert_eq!(
        code(games.set_ready(&game, &guest.id, true, &mut out)),
        ProblemCode::FilesMissing,
        "ready needs the file"
    );
    games.mark_has_files(&guest.id, &file('d'), &mut out);
    games.set_ready(&game, &guest.id, true, &mut out).unwrap();
    let mut out = Outbox::default();
    assert_eq!(
        code(games.launch(&game, &host.id, None, true, &mut out, launch_of(&game))),
        ProblemCode::NotReady,
        "the settings changed since launch_file"
    );
    let named = games.launch_file(&game, &host.id).unwrap();
    assert_eq!(named, Some(file('d')));
    let refusal = games.launch(&game, &host.id, named.as_ref(), false, &mut out, launch_of(&game)).unwrap_err();
    assert_eq!(refusal, RoomError::with_detail(ProblemCode::FilesMissing, "the file is not on the server"));
    assert_eq!(
        code(games.launch(&game, &host.id, named.as_ref(), true, &mut out, launch_of(&game))),
        ProblemCode::FilesMissing
    );
    games.mark_has_files(&watcher.id, &file('d'), &mut out);
    assert!(out.events.iter().all(|(_, event)| !matches!(event, Event::Launch(_))));

    let mut out = Outbox::default();
    games.launch(&game, &host.id, named.as_ref(), true, &mut out, launch_of(&game)).unwrap();
    let launches: Vec<(Audience, u16, String)> = out
        .events
        .iter()
        .filter_map(|(to, event)| match event {
            Event::Launch(launch) => {
                Some((to.clone(), launch.launch.peer, launch.launch.relay().unwrap().1.to_owned()))
            }
            _ => None,
        })
        .collect();
    assert_eq!(
        launches,
        [host.id.clone(), guest.id.clone(), watcher.id.clone()]
            .iter()
            .enumerate()
            .map(|(peer, who)| (Audience::account(who), peer as u16, format!("{who}-{peer}")))
            .collect::<Vec<_>>(),
        "the host is peer 0, then the others in slot order"
    );
    assert_eq!(event_kinds(&out)[3..], ["staging", "game_listed"]);
    assert!(out.places.iter().all(|change| change.place == Some(GamePlace::Playing(game.clone()))));
    assert_eq!(games.find(&game).unwrap().status(), GameStatus::InProgress);
    assert_eq!(
        code(games.launch(&game, &host.id, named.as_ref(), true, &mut out, launch_of(&game))),
        ProblemCode::GameStarted
    );
}

#[test]
fn the_list_filters_and_sorts_by_name() {
    let mut games = Games::default();
    games.host(id("game0002"), member("one"), create("beta", 2, None), &mut Outbox::default());
    games.host(id("game0001"), member("two"), create("Alpha", 2, Some("pw")), &mut Outbox::default());
    games.host(id("game0003"), member("three"), create("alpha", 2, None), &mut Outbox::default());
    let all = GameListQuery { status: None, room_id: None, q: None };
    let names: Vec<_> = games.list(&all).into_iter().map(|game| (game.name, game.id)).collect();
    assert_eq!(
        names,
        [("Alpha".into(), id("game0001")), ("alpha".into(), id("game0003")), ("beta".into(), id("game0002"))]
    );
    let beta = GameListQuery { q: Some("BET".into()), ..all.clone() };
    assert_eq!(games.list(&beta).len(), 1);
    assert!(games.list(&all)[0].password_protected);
    assert_eq!(games.named_files(), Vec::<String>::new());
}

#[test]
fn shared_games_publish_before_returning_presence() {
    let shared = SharedGames::default();
    let mut published = Vec::new();
    let (staging, places) = shared.update(
        |games, out| games.host(id("game0001"), member("host"), create("Test", 2, None), out).staging,
        |audience, _| published.push(audience),
    );
    assert_eq!(staging.revision, 1);
    assert_eq!(published.len(), 2);
    assert_eq!(places.len(), 1);
    assert_eq!(shared.read(|games| games.games.len()), 1);
}

/// The host shares a saved game whose players are `host`, `guest` and `absent` (seats as the game's lobby sets them:
/// the host's slot kept for its name, slot 1 reserved for `guest` on team 2 with colour 3, slot 2 for `absent`).
fn saved_game(games: &mut Games, game: &Id) {
    let host = member("host");
    let mut out = Outbox::default();
    let settings = serde_json::json!({"mode": "saved_game", "file": file('e').as_str(), "fileName": "Siege.ees"});
    games.update_settings(game, &host.id, &settings, &mut out).unwrap();
    let seat = |name: &str, team| SlotPatch {
        kind: Some(SlotKind::Reserved),
        reserved_name: Some(name.to_owned()),
        team: Some(team),
        color: Some(3),
        ..SlotPatch::default()
    };
    let own = SlotPatch { reserved_name: Some("host".into()), ..SlotPatch::default() };
    games.update_slot(game, &host.id, 0, &own, &mut out).unwrap();
    games.update_slot(game, &host.id, 1, &seat("Guest", 2), &mut out).unwrap();
    games.update_slot(game, &host.id, 2, &seat("absent", 1), &mut out).unwrap();
    let closed = SlotPatch { kind: Some(SlotKind::Closed), ..SlotPatch::default() };
    games.update_slot(game, &host.id, 3, &closed, &mut out).unwrap();
}

#[test]
fn a_saved_games_players_join_their_reserved_seats() {
    let (mut games, game) = hosted();
    let host = member("host");
    saved_game(&mut games, &game);
    let staging = games.staging_for(&game, &host.id).unwrap();
    assert_eq!(staging.slots[1].kind, SlotKind::Reserved);
    assert_eq!(staging.slots[1].reserved_name.as_deref(), Some("Guest"));
    assert_eq!(staging.slots[0].reserved_name.as_deref(), Some("host"), "the host's seat is kept for its name");
    assert_eq!(staging.game.status, GameStatus::Open, "a reserved seat is open to its player");
    let mut out = Outbox::default();
    assert_eq!(
        code(games.join(&game, member("stranger"), &join(false), &mut out)),
        ProblemCode::NotInSavedGame,
        "only the saved game's players join"
    );
    let reserved = SlotPatch { kind: Some(SlotKind::Reserved), ..SlotPatch::default() };
    assert_eq!(code(games.update_slot(&game, &host.id, 3, &reserved, &mut out)), ProblemCode::Invalid, "no name");
    let guest = member("guest");
    joined(&mut games, &game, &guest);
    let staging = games.staging_for(&game, &guest.id).unwrap();
    let seat = &staging.slots[1];
    assert_eq!((seat.kind, seat.team, seat.color), (SlotKind::Human, 2, Some(3)), "the seat keeps its team and colour");
    assert_eq!(seat.user.as_ref().map(|user| user.name.as_str()), Some("guest"));
    assert!(!seat.has_files, "the joiner fetches the saved game");
    games.mark_has_files(&guest.id, &file('e'), &mut out);
    games.set_ready(&game, &guest.id, true, &mut out).unwrap();
    let named = games.launch_file(&game, &host.id).unwrap();
    let refusal = games.launch(&game, &host.id, named.as_ref(), true, &mut out, launch_of(&game)).unwrap_err();
    assert_eq!(refusal, RoomError::with_detail(ProblemCode::NotReady, "a saved game's player has not joined"));

    // the player leaving keeps the seat for them again
    games.leave_game(&game, &guest.id, &mut out).unwrap();
    let staging = games.staging_for(&game, &host.id).unwrap();
    assert_eq!((staging.slots[1].kind, staging.slots[1].team), (SlotKind::Reserved, 2));
    assert_eq!(staging.slots[1].reserved_name.as_deref(), Some("Guest"));

    // the host gives the absent player's seat to a computer: the game can start
    joined(&mut games, &game, &guest);
    games.mark_has_files(&guest.id, &file('e'), &mut out);
    games.set_ready(&game, &guest.id, true, &mut out).unwrap();
    let computer = SlotPatch { kind: Some(SlotKind::Computer), ..SlotPatch::default() };
    games.update_slot(&game, &host.id, 2, &computer, &mut out).unwrap();
    games.launch(&game, &host.id, named.as_ref(), true, &mut out, launch_of(&game)).unwrap();
}

#[test]
fn another_game_type_releases_the_reserved_seats() {
    let (mut games, game) = hosted();
    let host = member("host");
    saved_game(&mut games, &game);
    let mut out = Outbox::default();
    let staging = games.update_settings(&game, &host.id, &serde_json::json!({"mode": "random_map"}), &mut out).unwrap();
    assert_eq!(staging.slots[1].kind, SlotKind::Open);
    assert_eq!(staging.slots[0].reserved_name, None);
    joined(&mut games, &game, &member("stranger"));
}

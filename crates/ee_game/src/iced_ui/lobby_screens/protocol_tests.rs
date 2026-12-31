//! The Internet screens on the lobby service: the fake backend's state into the screens' models, the screens'
//! messages through their own `update` into the service's actions.

use super::*;
use crate::iced_ui::lobby_screens::backend::{CurrentRoom, FakeBackend, Server};
use crate::iced_ui::{lobby_dialogs, lobby_internet as wi, lobby_staging as ws};
use ee_lobby_api::{
    Account, ChatLine, DirectRoute, GameSummary, Identity, Launch, LaunchRoute, Room, ServerInfo, Slot, Staging,
    UserSummary,
};
use time::OffsetDateTime;

fn id(s: &str) -> Id {
    s.parse().unwrap()
}

fn user(name: &str) -> UserSummary {
    UserSummary {
        id: id(&format!("user_{name:0>4}")),
        name: name.to_owned(),
        presence: Presence::InRoom,
        room_id: None,
        game_id: None,
    }
}

fn server() -> Server {
    Server {
        info: ServerInfo {
            name: "Test".into(),
            api_version: "1".into(),
            min_client_version: "0.1.0".into(),
            motd: Some("Hello".into()),
            news: Vec::new(),
            terms_of_use: Some("Be nice.".into()),
            terms_version: Some(3),
            password_reset_by_email: false,
            guest_login: false,
            lan: None,
        },
        email_reset: false,
    }
}

fn signed_out() -> FakeBackend {
    let mut b = FakeBackend::default();
    b.state.connection = Connection::SignedOut;
    b.state.server = Some(server());
    b
}

fn identity(build: &str) -> Identity {
    Identity { build: build.into(), data: "d".into(), mods: None }
}

fn game(gid: &str, name: &str, password: bool) -> GameSummary {
    GameSummary {
        id: id(gid),
        name: name.into(),
        host: user("Host"),
        players: 1,
        max_players: 8,
        status: ApiStatus::Open,
        password_protected: password,
        skill: Some(SkillLevel::Advanced),
        room_id: None,
        relay_rtt_ms: Some(42),
        identity: Some(identity("abc")),
    }
}

fn signed_in() -> FakeBackend {
    let mut b = signed_out();
    b.state.connection = Connection::SignedIn;
    let me = user("Max");
    b.state.account = Some(Account {
        id: me.id.clone(),
        name: me.name.clone(),
        email: "max@example.org".into(),
        email_verified: false,
        created: OffsetDateTime::UNIX_EPOCH,
    });
    let lobby =
        Room { id: id("room_0001"), name: "Lobby".into(), members: 2, password_protected: false, official: true };
    let locked =
        Room { id: id("room_0002"), name: "Locked".into(), members: 0, password_protected: true, official: false };
    b.state.rooms = vec![lobby.clone(), locked];
    b.state.room = Some(CurrentRoom { room: lobby, members: vec![me, user("Ann")] });
    b.state.identity = Some(identity("abc"));
    b.state.games = vec![game("game_0001", "Open", false), game("game_0002", "Secret", true)];
    b
}

fn lobby(b: FakeBackend) -> ProtocolLobby<FakeBackend> {
    let mut l = ProtocolLobby::new(b, |r: &str, n: &str| match (r, n) {
        ("Service", _) => crate::lobby::strings::strings().get(r, n).map(str::to_owned),
        ("RoutingLogic", "Error") => Some("Error.".to_owned()),
        ("LobbyGameStatus", "GameFull") => Some("The game is full.".to_owned()),
        _ => None,
    });
    l.poll();
    l
}

/// The Internet screen over the controller's snapshot.
fn screen(l: &mut ProtocolLobby<FakeBackend>) -> wi::LobbyRootScreen {
    wi::LobbyRootScreen::new(wi::Assets::synthetic(), l.internet_snapshot(wi::Texts::default()))
}

/// `messages` through the screen, its actions through the controller; the screen refreshed after each.
fn drive(l: &mut ProtocolLobby<FakeBackend>, s: &mut wi::LobbyRootScreen, messages: Vec<wi::Message>) {
    for m in messages {
        for a in s.update(m) {
            assert_eq!(l.internet_action(a), None);
        }
        l.poll();
        s.refresh_snapshot(l.internet_snapshot(wi::Texts::default()));
    }
}

#[test]
fn service_login_points_to_a_live_button_and_uses_the_account_limits() {
    use ee_lobby_api::validate::limits;
    let mut l = lobby(signed_out());
    let texts = l
        .internet_snapshot(wi::Texts {
            other_multiplayer: "Other Multiplayer".into(),
            getting_started_desc: "Click Help".into(),
            username_desc: "two characters".into(),
            password_desc: "four characters".into(),
            ..Default::default()
        })
        .texts;
    assert!(texts.getting_started_desc.contains("Other Multiplayer"));
    assert!(!texts.getting_started_desc.contains("Help"));
    assert!(texts.username_desc.contains(&limits::ACCOUNT_NAME_MIN.to_string()));
    assert!(texts.password_desc.contains(&limits::PASSWORD_MIN.to_string()));
}

#[test]
fn signed_out_shows_the_login_with_the_servers_motd_and_lobby_rules() {
    let mut l = lobby(signed_out());
    let snap = l.internet_snapshot(wi::Texts::default());
    assert_eq!(snap.sub_view, wi::LobbySubView::Login);
    assert_eq!(snap.connection_status, wi::ConnectionStatus::Connected);
    assert_eq!(snap.motd, "Hello");
    assert_eq!(snap.tou_text, "Be nice.");
    assert_eq!(snap.account_rules, wi::AccountRules::Lobby);
    assert!(!snap.is_logged_in);
    l.backend_mut().state.connection = Connection::NoServer;
    assert_eq!(l.internet_snapshot(wi::Texts::default()).connection_status, wi::ConnectionStatus::Disconnected);
}

#[test]
fn only_lobbies_offering_guests_send_a_temporary_login() {
    let mut l = lobby(signed_out());
    let mut s = screen(&mut l);
    drive(&mut l, &mut s, vec![wi::Message::SubmitGuest]);
    assert!(l.backend().sent.is_empty());
    l.backend_mut().state.server.as_mut().unwrap().info.guest_login = true;
    let mut s = screen(&mut l);
    drive(
        &mut l,
        &mut s,
        vec![
            wi::Message::LoginUsernameChanged("Visitor".into()),
            wi::Message::LoginPasswordChanged("not for the guest".into()),
            wi::Message::ToggleRememberPassword,
            wi::Message::SubmitGuest,
        ],
    );
    assert_eq!(l.backend().sent, vec![LobbyAction::Guest { name: "Visitor".into() }]);
    assert!(s.login_form().password.is_empty());
    assert!(!s.login_form().remember_password);
}

#[test]
fn login_sends_a_sign_in_and_the_session_opens_the_lobby() {
    let mut l = lobby(signed_out());
    let mut s = screen(&mut l);
    drive(
        &mut l,
        &mut s,
        vec![
            wi::Message::LoginUsernameChanged("Max".into()),
            wi::Message::LoginPasswordChanged("correct horse".into()),
            wi::Message::ToggleRememberPassword,
            wi::Message::SubmitLogin,
        ],
    );
    assert_eq!(
        l.backend().sent,
        vec![LobbyAction::SignIn { name: "Max".into(), password: "correct horse".into(), remember: true }]
    );
    // the session: the lobby
    *l.backend_mut() = signed_in();
    l.poll();
    assert_eq!(l.internet_snapshot(wi::Texts::default()).sub_view, wi::LobbySubView::InternetLobby);
    // signed out again: the login
    l.backend_mut().state.account = None;
    l.poll();
    assert_eq!(l.internet_snapshot(wi::Texts::default()).sub_view, wi::LobbySubView::Login);
}

fn fill_account(email: &str, password: &str) -> Vec<wi::Message> {
    vec![
        wi::Message::OpenCreateAccount,
        wi::Message::CreateUsernameChanged("New Player".into()),
        wi::Message::CreatePasswordChanged(password.into()),
        wi::Message::CreateConfirmPasswordChanged(password.into()),
        wi::Message::CreateEmailChanged(email.into()),
        wi::Message::SubmitCreateAccount,
    ]
}

#[test]
fn create_account_requires_email_then_the_terms_then_creates() {
    let mut l = lobby(signed_out());
    let mut s = screen(&mut l);
    // no email: the form refuses (no birth date is asked for)
    drive(&mut l, &mut s, fill_account("", "long enough"));
    assert_eq!(s.snapshot().sub_view, wi::LobbySubView::CreateAccount);
    assert_eq!(s.create_account_form().error, Some(wi::FormError::Email));
    // the original's 4-character password is short for the service
    drive(&mut l, &mut s, fill_account("max@example.org", "four"));
    assert_eq!(s.create_account_form().error, Some(wi::FormError::PasswordLength));
    assert!(l.backend().sent.is_empty());

    drive(&mut l, &mut s, fill_account("max@example.org", "long enough"));
    assert_eq!(s.snapshot().sub_view, wi::LobbySubView::TermsOfUse);
    assert_eq!(s.snapshot().tou_text, "Be nice.");
    // Accept stays off until the box is ticked
    drive(&mut l, &mut s, vec![wi::Message::AcceptTou]);
    assert!(l.backend().sent.is_empty());
    drive(&mut l, &mut s, vec![wi::Message::ToggleTouAgreeCheck, wi::Message::AcceptTou]);
    let [LobbyAction::CreateAccount(account)] = &l.backend().sent[..] else { panic!("{:?}", l.backend().sent) };
    assert_eq!(
        (account.name.as_str(), account.email.as_str(), account.accept_terms_version),
        ("New Player", "max@example.org", 3)
    );
    assert_eq!(account.password, "long enough");
}

#[test]
fn declining_the_terms_goes_back_to_the_form_and_creates_nothing() {
    let mut l = lobby(signed_out());
    let mut s = screen(&mut l);
    drive(&mut l, &mut s, fill_account("max@example.org", "long enough"));
    drive(&mut l, &mut s, vec![wi::Message::DeclineTou]);
    assert_eq!(s.snapshot().sub_view, wi::LobbySubView::CreateAccount);
    assert!(l.backend().sent.is_empty());
}

#[test]
fn a_refusal_shows_its_message_and_a_refused_account_returns_to_the_form() {
    let mut l = lobby(signed_out());
    let mut s = screen(&mut l);
    drive(&mut l, &mut s, fill_account("max@example.org", "long enough"));
    drive(&mut l, &mut s, vec![wi::Message::ToggleTouAgreeCheck, wi::Message::AcceptTou]);
    l.backend_mut().notices.push(LobbyNotice::Problem { code: ProblemCode::NameTaken, detail: None });
    l.poll();
    assert_eq!(l.internet_snapshot(wi::Texts::default()).sub_view, wi::LobbySubView::CreateAccount);
    let snap = l.dialogs_snapshot(lobby_dialogs::Texts::default()).unwrap();
    let lobby_dialogs::LobbyDialog::Error(e) = snap.dialog else { panic!() };
    assert_eq!((e.title.as_str(), e.details.as_str()), ("Error.", "The name is taken"));
    // OK closes it
    l.dialogs_action(lobby_dialogs::Action::DismissDialog);
    assert!(l.dialog().is_none());
}

#[test]
fn the_lobby_shows_rooms_members_friends_and_games_with_the_relay_ping() {
    let mut b = signed_in();
    let mut ann = user("Ann");
    ann.presence = Presence::InGame;
    b.state.friends = vec![ann];
    let mut l = lobby(b);
    let snap = l.internet_snapshot(wi::Texts::default());
    assert_eq!(snap.sub_view, wi::LobbySubView::InternetLobby);
    assert_eq!(
        snap.rooms.iter().map(|r| (&r.name[..], r.has_password)).collect::<Vec<_>>(),
        [("Lobby", false), ("Locked", true)]
    );
    assert_eq!(snap.current_room, Some(snap.rooms[0].id));
    let names: Vec<_> = snap.players.iter().map(|p| (&p.name[..], p.is_local, p.is_friend)).collect();
    assert_eq!(names, [("Max", true, false), ("Ann", false, true)]);
    assert_eq!(snap.friends[0].status, FriendStatus::InGame);
    let g = &snap.games[1];
    assert_eq!((g.name.as_str(), g.ping_ms, g.skill_level, g.has_password), ("Secret", Some(42), 3, true));
}

#[test]
fn rooms_join_create_and_password_prompt() {
    let mut l = lobby(signed_in());
    let snap = l.internet_snapshot(wi::Texts::default());
    let (open, locked) = (snap.rooms[0].clone(), snap.rooms[1].clone());
    l.internet_action(wi::Action::JoinRoom { room_id: open.id, room_name: open.name });
    l.internet_action(wi::Action::CreateRoom { name: "Mine".into(), password: Some("pw".into()) });
    l.internet_action(wi::Action::JoinRoom { room_id: locked.id, room_name: locked.name });
    assert!(matches!(l.dialog(), Some(Dialog::Password(Joining::Room(_)))));
    l.dialogs_action(lobby_dialogs::Action::SubmitPassword("secret".into()));
    assert_eq!(
        l.backend().sent,
        vec![
            LobbyAction::JoinRoom { room: id("room_0001"), password: None },
            LobbyAction::CreateRoom { name: "Mine".into(), password: Some("pw".into()) },
            LobbyAction::JoinRoom { room: id("room_0002"), password: Some("secret".into()) },
        ]
    );
}

#[test]
fn chat_whispers_friends_and_ignore() {
    let mut b = signed_in();
    let at = OffsetDateTime::UNIX_EPOCH;
    let ann = user("Ann");
    b.state.chat = vec![
        Chat { line: ChatLine { from: ann.clone(), text: "hi".into(), at, scope: ChatScope::Room }, to: None, seq: 0 },
        Chat {
            line: ChatLine { from: ann.clone(), text: "psst".into(), at, scope: ChatScope::Whisper },
            to: None,
            seq: 1,
        },
    ];
    let mut l = lobby(b);
    let snap = l.internet_snapshot(wi::Texts::default());
    assert_eq!(snap.chat.len(), 2);
    assert_eq!((snap.chat[1].channel, snap.chat[1].timestamp.as_str()), (wi::ChatChannel::Whisper, "00:00"));
    let target = snap.reply_target.clone().unwrap();
    assert_eq!(target.name, "Ann");
    let ann_row = users::Target::from(&snap.players[1]);
    l.internet_action(wi::Action::SendRoomChat("hello".into()));
    l.internet_action(wi::Action::Reply { target, text: "yes".into() });
    l.internet_action(wi::Action::AddFriend(ann_row.clone()));
    l.internet_action(wi::Action::ToggleIgnore { target: ann_row, ignored: true });
    assert_eq!(
        l.backend().sent,
        vec![
            LobbyAction::SendChat("hello".into()),
            LobbyAction::Whisper { to: ann.id.clone(), text: "yes".into() },
            LobbyAction::Friend { user: ann.id.clone(), add: true },
            LobbyAction::Ignore { user: ann.id.clone(), ignored: true },
        ]
    );
    // the original's /clear: the lines so far go
    l.internet_action(wi::Action::ClearChat);
    assert!(l.internet_snapshot(wi::Texts::default()).chat.is_empty());
    // Add Friend by name
    l.internet_action(wi::Action::Friend(InternetFriendAction::Add));
    l.dialogs_action(lobby_dialogs::Action::AddFriend("ann".into()));
    l.internet_action(wi::Action::Friend(InternetFriendAction::Add));
    l.dialogs_action(lobby_dialogs::Action::AddFriend("Nobody".into()));
    assert!(matches!(l.dialog(), Some(Dialog::Message { .. })));
    assert_eq!(l.backend().sent.last(), Some(&LobbyAction::Friend { user: ann.id, add: true }));
}

use crate::iced_ui::lobby_internet::users;

#[test]
fn games_host_join_password_and_identity_mismatch() {
    let mut b = signed_in();
    let mut other = game("game_0003", "Modded", false);
    other.identity = Some(identity("other"));
    b.state.games.push(other);
    let mut l = lobby(b);
    let snap = l.internet_snapshot(wi::Texts::default());
    assert!(snap.games[0].join_allowed && !snap.games[2].join_allowed);
    assert_eq!(snap.games[0].mismatch, None);
    assert_eq!(snap.games[2].mismatch, Some(crate::identity::Mismatch::Build));
    l.internet_action(wi::Action::JoinGame { game_id: snap.games[0].id, game_name: String::new() });
    l.internet_action(wi::Action::JoinGame { game_id: snap.games[1].id, game_name: String::new() });
    l.dialogs_action(lobby_dialogs::Action::SubmitPassword("pw".into()));
    l.internet_action(wi::Action::JoinGame { game_id: snap.games[2].id, game_name: String::new() });
    let Some(Dialog::Message { text, .. }) = l.dialog() else { panic!("{:?}", l.dialog()) };
    assert_eq!(text, ProblemCode::IdentityMismatch.title());
    l.dialogs_action(lobby_dialogs::Action::DismissDialog);
    let mut mods = identity("abc");
    mods.mods = Some("m".into());
    l.backend_mut().state.games.last_mut().unwrap().identity = Some(mods);
    l.internet_action(wi::Action::JoinGame { game_id: snap.games[2].id, game_name: String::new() });
    let Some(Dialog::Message { text, .. }) = l.dialog() else { panic!("{:?}", l.dialog()) };
    assert_eq!(text, ProblemCode::ModsMismatch.title());
    l.dialogs_action(lobby_dialogs::Action::DismissDialog);
    // host: the Create Game dialog
    l.internet_action(wi::Action::HostGame);
    let form = crate::lobby::types::CreateGame {
        name: "Mine".into(),
        access: crate::lobby::types::GameAccess::Password,
        password: "pw".into(),
        skill: 2,
        crossplay: None,
        capacity: Some(Default::default()),
    };
    l.dialogs_action(lobby_dialogs::Action::CreateGame(form));
    assert_eq!(
        l.backend().sent,
        vec![
            LobbyAction::JoinGame { game: id("game_0001"), password: None },
            LobbyAction::JoinGame { game: id("game_0002"), password: Some("pw".into()) },
            LobbyAction::HostGame(HostGame {
                name: "Mine".into(),
                password: Some("pw".into()),
                max_players: 16,
                skill: Some(SkillLevel::Intermediate),
            }),
        ]
    );
    // a refusal from the server: the game list's message
    l.backend_mut().notices.push(LobbyNotice::Problem { code: ProblemCode::GameFull, detail: None });
    l.poll();
    assert_eq!(l.dialog(), Some(&Dialog::Message { title: "Error.".into(), text: "The game is full.".into() }));
}

#[test]
fn lobby_navigation_stays_the_lobbys() {
    let mut l = lobby(signed_in());
    for a in [wi::Action::BackToMainMenu, wi::Action::SelectRootTab(wi::RootTab::Lan), wi::Action::OpenOptions] {
        assert_eq!(l.internet_action(a.clone()), Some(a));
    }
    l.internet_action(wi::Action::Logout);
    assert_eq!(l.backend().sent, vec![LobbyAction::SignOut]);
}

fn staging(b: &mut FakeBackend, host: &UserSummary) {
    let me = user("Max");
    let guest = if host.name == "Max" { user("Ann") } else { me.clone() };
    let mut summary = game("game_0001", "Mine", false);
    summary.host = host.clone();
    let human = |index, u: &UserSummary, team, ready| Slot {
        index,
        kind: ApiSlotKind::Human,
        user: Some(u.clone()),
        computer_difficulty: None,
        computer_engine: None,
        team,
        color: Some(index),
        civilization: None,
        ready,
        has_files: true,
        reserved_name: None,
        starting_citizens: None,
    };
    let other = |index, kind| Slot { kind, user: None, ready: false, team: 0, ..human(index, &me, 0, false) };
    let mut settings = ApiSettings { map_type: Some(3), unit_limit: Some(600), ..Default::default() };
    settings.flags.insert("reveal_map".into(), true);
    b.state.staging = Some(Staging {
        game: summary,
        slots: vec![
            human(0, host, 1, true),
            human(1, &guest, 2, false),
            other(2, ApiSlotKind::Computer),
            other(3, ApiSlotKind::Closed),
            other(4, ApiSlotKind::Observer),
        ],
        settings,
        revision: 1,
    });
}

#[test]
fn match_chat_merges_selected_recipients_and_public_lines_once_in_service_order() {
    let mut backend = signed_in();
    staging(&mut backend, &user("Max"));
    let line = |seq, sender, scope, to| Chat {
        seq,
        line: ChatLine {
            from: UserSummary { presence: Presence::InGame, ..user(sender) },
            text: format!("line {seq}"),
            at: OffsetDateTime::UNIX_EPOCH,
            scope,
        },
        to,
    };
    backend.state.staging_chat = vec![line(0, "Ann", ChatScope::Game, None), line(3, "Max", ChatScope::Game, None)];
    backend.state.chat = vec![
        line(1, "Eve", ChatScope::Whisper, None),
        line(2, "Ann", ChatScope::Whisper, None),
        line(4, "Max", ChatScope::Whisper, Some(user("Ann"))),
    ];
    let mut next = 1;
    let mut lines = Vec::new();
    backend.state.match_chat(&mut next, &mut lines);
    backend.state.match_chat(&mut next, &mut lines);
    assert_eq!(lines, [("Ann".into(), "line 2".into(), false), ("Max".into(), "line 3".into(), true)]);
}

#[test]
fn crossplay_joins_sixteen_humans_and_packs_computers_after_the_relay_peers() {
    use crate::iced_ui::{lobby_screens::duel::Profile, random_map as setup};
    use crate::lobby::setup::Seat;
    use ee_data::player::{ComputerEngine, PlayerKind};
    let colors = std::array::from_fn(|i| setup::player_rgb(i as u32));
    let slots = Seat::all()
        .map(|seat| {
            let local = seat.place() == 0;
            setup::PlayerSlot {
                seat,
                is_local: local,
                name: String::new(),
                kind: if local { PlayerKind::Human } else { PlayerKind::Closed },
                type_selected: if local { 0 } else { 2 },
                show_team: local,
                team: 0,
                show_citizens: local,
                citizens: 4,
                show_color: local,
                color_rgb: colors[seat.place()],
                show_engine: false,
                engine: 0,
            }
        })
        .collect();
    let snapshot = setup::Snapshot::from_options(
        |id| id.to_string(),
        slots,
        vec!["Classic".into(), "Age of AI".into()],
        std::array::from_fn(|_| ((0..=100).map(|i| i.to_string()).collect(), 0)),
        [false; 5],
    );
    let defaults = setup::selection::Defaults {
        snapshot,
        colors,
        speeds: vec![1.0; 101],
        engines: vec![Some("classic_lua".into()), Some("ageofai".into())],
        network_ais: vec![(
            1,
            ws::ComputerAi { engine: ComputerEngine::Listed(1), name: "Age of AI".into(), difficulties: vec![2] },
        )],
    };
    let profile = Profile::new(ee_match_api::catalog::Catalog {
        parts: Vec::new(),
        setup: serde_json::to_value(&defaults).unwrap(),
    })
    .unwrap();
    let mut backend = signed_in();
    staging(&mut backend, &user("Max"));
    let room = backend.state.staging.as_mut().unwrap();
    room.settings.mode = Some(ApiMode::RandomMap);
    room.game.identity = Some(profile.identity.clone());
    room.game.max_players = 16;
    room.game.players = 16;
    let template = room.slots[0].clone();
    room.slots = (0u8..16)
        .map(|index| Slot {
            index,
            team: index % 8 + 1,
            color: Some(index),
            user: if index == 0 { template.user.clone() } else { Some(user(&format!("Seat{index}"))) },
            ..template.clone()
        })
        .collect();
    let direct = DirectRoute { host: std::net::Ipv4Addr::LOCALHOST.into(), game_port: 33334, transfer_port: 33335 };
    let mut launch = Launch { game_id: room.game.id.clone(), peer: 0, route: LaunchRoute::Direct { direct } };
    let (start, _) = profile.seat(room, &launch, Some(&room.game.host.id)).unwrap();
    assert_eq!(start.guests.len(), 15);
    assert!(!start.has_computers());
    assert_eq!(start.guests[14].name, "Seat15");
    assert_eq!(start.selection.players[15].team, 8);
    assert!(defaults.apply_network(&start.selection).unwrap().check_start().is_ok());
    launch.peer = 15;
    let last = room.slots[15].user.as_ref().unwrap().id.clone();
    assert_eq!(profile.seat(room, &launch, Some(&last)).unwrap().0, start);
    assert!(profile.seat(room, &launch, Some(&room.game.host.id)).is_err());
    room.slots[1].kind = ApiSlotKind::Computer;
    room.slots[1].user = None;
    room.slots[1].computer_engine = Some(3);
    room.slots[1].computer_difficulty = Some(2);
    room.slots[1].starting_citizens = Some(12);
    launch.peer = 14;
    let (mixed, _) = profile.seat(room, &launch, Some(&last)).unwrap();
    assert!(mixed.has_computers());
    assert_eq!(mixed.guests[13].name, "Seat15");
    assert_eq!(mixed.selection.players[15].engine, 1);
    assert_eq!(mixed.selection.players[15].citizens, 12);
    assert_eq!(mixed.computer_difficulties[15], Some(2));
    assert_eq!(mixed.computer_colors[15], Some(1));
    assert!(mixed.computer_colors[..15].iter().all(Option::is_none));
    assert_eq!(backend.state.match_recipients(1 << 14, 1, 15), [last]);
    assert!(backend.state.match_recipients(1 << 14, 1, 16).is_empty());
    assert!(backend.state.match_recipients(1, 1, 15).is_empty());
    assert!(backend.state.match_recipients(1 << 14, 2, 15).is_empty());
    backend.state.account = None;
    assert!(backend.state.match_recipients(1 << 14, 16, 15).is_empty());
}

#[test]
fn staging_maps_slots_teams_colours_ready_and_settings() {
    let mut b = signed_in();
    staging(&mut b, &user("Max"));
    let mut l = lobby(b);
    assert!(l.in_staging());
    let snap = l.staging_snapshot(ws::Texts::default(), vec!["Continental".into()], vec![[255, 0, 0]]).unwrap();
    assert!(snap.is_host && snap.internet);
    assert_eq!(snap.slots.len(), 8, "a smaller room stays at its advertised capacity");
    assert!(
        matches!(&snap.slots[0].kind, ws::SlotKind::Human { name, is_local: true, is_host: true, .. } if name == "Max")
    );
    assert!(
        matches!(&snap.slots[1].kind, ws::SlotKind::Human { name, is_local: false, is_host: false, .. } if name == "Ann")
    );
    assert_eq!(snap.slots[0].team, ws::TeamChoice::Numbered(1));
    assert!(snap.slots[0].ready && !snap.slots[1].ready);
    assert_eq!(snap.slots[2].kind, ws::SlotKind::Computer(Default::default()), "the classic at the game's difficulty");
    assert_eq!(snap.slots[3].kind, ws::SlotKind::Closed);
    assert_eq!(snap.observers.len(), 1);
    assert_eq!((snap.settings.map_type_idx, snap.settings.unit_limit, snap.settings.reveal_map), (3, 600, true));
}

#[test]
fn the_lobby_stays_usable_behind_a_game_and_leads_back_to_it() {
    let mut b = signed_in();
    staging(&mut b, &user("Max"));
    let mut l = lobby(b);
    let mut s = screen(&mut l);
    assert!(s.snapshot().in_staging);
    // the room's chat goes on, no second game starts
    drive(&mut l, &mut s, vec![wi::Message::ChatInputChanged("hello".into()), wi::Message::SendChat]);
    assert_eq!(l.backend().sent, [LobbyAction::SendChat("hello".into())]);
    drive(&mut l, &mut s, vec![wi::Message::HostGame, wi::Message::JoinSelectedGame]);
    let game = l.state().staging.as_ref().unwrap().game.clone();
    l.backend_mut().state.games = vec![game];
    let id = l.internet_snapshot(wi::Texts::default()).games[0].id;
    assert_eq!(l.internet_action(wi::Action::JoinGame { game_id: id, game_name: String::new() }), None);
    assert!(l.dialog().is_none());
    assert_eq!(l.backend().sent.len(), 1);
    // the Game tab is the shell's to open
    let back: Vec<_> = s.update(wi::Message::ReturnToGame).into_iter().filter_map(|a| l.internet_action(a)).collect();
    assert_eq!(back, [wi::Action::ReturnToGame]);
    assert!(l.in_staging());
    l.backend_mut().state.staging = None;
    s.refresh_snapshot(l.internet_snapshot(wi::Texts::default()));
    assert!(s.update(wi::Message::ReturnToGame).is_empty());
}

#[test]
fn staging_actions_through_the_screen() {
    let mut b = signed_in();
    staging(&mut b, &user("Max"));
    let mut l = lobby(b);
    let snap = l.staging_snapshot(ws::Texts::default(), vec!["A".into(), "B".into()], vec![[1, 2, 3]; 8]).unwrap();
    let mut s = ws::LobbyStagingScreen::new(ws::Assets::synthetic(), snap);
    let mut run = |l: &mut ProtocolLobby<FakeBackend>, m| {
        for a in s.update(m) {
            l.staging_action(a);
        }
    };
    run(&mut l, ws::Message::CycleSlotKind(2));
    run(&mut l, ws::Message::MapTypeSelected(1));
    run(&mut l, ws::Message::ToggleLockTeams);
    run(&mut l, ws::Message::ChatInputChanged("gl hf".into()));
    run(&mut l, ws::Message::SendChat);
    let sent = &l.backend().sent;
    assert!(sent.contains(&LobbyAction::SetSlot {
        index: 2,
        patch: SlotPatch { kind: Some(ApiSlotKind::Closed), ..Default::default() }
    }));
    assert!(sent.contains(&LobbyAction::SetSettings(ApiSettings { map_type: Some(1), ..Default::default() })));
    assert!(sent.iter().any(|a| matches!(a, LobbyAction::SetSettings(s) if s.flags.get("lock_teams") == Some(&true))));
    assert!(sent.contains(&LobbyAction::StagingChat { text: "gl hf".into(), team_only: false }));
    // kick and launch, leave
    let ann_number = l.users.number(&user("Ann").id) as u16;
    l.staging_action(ws::Action::KickPlayer { player_id: ann_number, ban: true });
    l.staging_action(ws::Action::LaunchGame);
    l.staging_action(ws::Action::LeaveGame);
    let tail = &l.backend().sent[l.backend().sent.len() - 3..];
    assert_eq!(
        tail,
        [LobbyAction::Kick { user: user("Ann").id, ban: true }, LobbyAction::Launch, LobbyAction::LeaveGame]
    );
}

/// The host's citizens choice used to be dropped, so the next room update (a guest's Ready, any setting) showed 5 again
/// and the game started with 5. Now it goes to the room and comes back with every update.
#[test]
fn citizens_set_through_the_screen_survive_a_ready_and_a_setting() {
    let mut b = signed_in();
    staging(&mut b, &user("Max"));
    let mut l = lobby(b);
    let snap = l.staging_snapshot(ws::Texts::default(), vec!["A".into()], vec![[1, 2, 3]; 8]).unwrap();
    assert_eq!(snap.slots[1].citizens, 5, "unset: the default");
    let mut s = ws::LobbyStagingScreen::new(ws::Assets::synthetic(), snap);
    for a in s.update(ws::Message::SetSlotCitizens(1, 12)) {
        l.staging_action(a);
    }
    let patch = SlotPatch { starting_citizens: Some(12), ..Default::default() };
    assert_eq!(l.backend().sent, [LobbyAction::SetSlot { index: 1, patch: patch.clone() }]);
    // the room applies it, then the guest readies and the host changes a setting: two more updates
    let staging = l.backend.state.staging.as_mut().unwrap();
    patch.apply(&mut staging.slots[1]);
    staging.slots[1].ready = true;
    staging.settings.map_size = Some(4);
    staging.revision += 2;
    let snap = l.staging_snapshot(ws::Texts::default(), vec!["A".into()], vec![[1, 2, 3]; 8]).unwrap();
    assert!(snap.slots[1].ready);
    assert_eq!((snap.slots[0].citizens, snap.slots[1].citizens), (5, 12));
}

#[test]
fn a_joiner_is_not_host_and_removal_shows_the_lobbys_message() {
    let mut b = signed_in();
    staging(&mut b, &user("Ann"));
    let mut l = lobby(b);
    let snap = l.staging_snapshot(ws::Texts::default(), Vec::new(), Vec::new()).unwrap();
    assert!(!snap.is_host);
    // a joiner readies through the screen
    let mut s = ws::LobbyStagingScreen::new(ws::Assets::synthetic(), snap.clone());
    for a in s.update(ws::Message::ToggleReady) {
        l.staging_action(a);
    }
    assert_eq!(l.backend().sent, [LobbyAction::SetReady(true)]);
    assert_eq!(snap.chat_peers.iter().map(|p| &p.name[..]).collect::<Vec<_>>(), ["Ann"]);
    l.backend_mut().notices.push(LobbyNotice::RemovedFromGame { banned: false });
    l.backend_mut().state.staging = None;
    l.poll();
    assert!(!l.in_staging());
    assert!(matches!(l.dialog(), Some(Dialog::Message { title, .. }) if title == "KickedTitle"));
}

#[test]
fn logout_in_a_game_asks_first_and_then_leaves_the_game_and_the_lobby() {
    use lobby_dialogs::{Action as Answer, ConfirmDialog, LobbyDialog};
    for (host, title, text) in
        [("Max", "DissolveGame", "DissolveGameConfirm"), ("Ann", "LeaveGame", "LeaveGameConfirm")]
    {
        let mut b = signed_in();
        staging(&mut b, &user(host));
        let mut l = lobby(b);
        assert!(l.ask_leave(Leaving::Lobby));
        assert_eq!(shown(&l), Some(LobbyDialog::Confirm(ConfirmDialog::ok_cancel(title, text))));
        assert_eq!(l.dialogs_action(Answer::DismissDialog), DialogCommand::None);
        l.poll();
        assert!(l.dialog().is_none() && l.in_staging() && l.backend().sent.is_empty(), "Cancel stays in the game");
        assert!(l.ask_leave(Leaving::Lobby));
        assert_eq!(l.dialogs_action(Answer::ConfirmAccepted), DialogCommand::Leave(Leaving::Lobby));
        l.log_out();
        assert_eq!(l.backend().sent, [LobbyAction::SignOut]);
        assert_eq!(l.view(), wi::LobbySubView::Login);
        // the question goes with its game
        assert!(l.ask_leave(Leaving::Lobby));
        l.backend_mut().state.staging = None;
        l.poll();
        assert!(l.dialog().is_none());
        assert!(!l.ask_leave(Leaving::Lobby), "nothing to ask outside a game");
    }
}

/// The dialog `l` shows.
fn shown(l: &ProtocolLobby<FakeBackend>) -> Option<lobby_dialogs::LobbyDialog> {
    l.dialogs_snapshot(lobby_dialogs::Texts::default()).map(|snapshot| snapshot.dialog)
}

#[test]
fn leave_game_and_dissolve_game_ask_first() {
    use lobby_dialogs::{Action as Answer, ConfirmDialog, LobbyDialog};
    for (host, title, text) in
        [("Max", "DissolveGame", "DissolveGameConfirm"), ("Ann", "LeaveGame", "LeaveGameConfirm")]
    {
        let mut b = signed_in();
        staging(&mut b, &user(host));
        let mut l = lobby(b);
        assert!(l.ask_leave(Leaving::Game));
        assert_eq!(shown(&l), Some(LobbyDialog::Confirm(ConfirmDialog::ok_cancel(title, text))));
        l.poll();
        assert!(l.dialog().is_some(), "the question stays while the room does");
        assert_eq!(l.dialogs_action(Answer::DismissDialog), DialogCommand::None);
        assert!(l.dialog().is_none() && l.in_staging() && l.backend().sent.is_empty(), "no stays in the game");
        assert!(l.ask_leave(Leaving::Game));
        assert_eq!(l.dialogs_action(Answer::ConfirmAccepted), DialogCommand::Leave(Leaving::Game));
        assert!(l.dialog().is_none());
    }
}

#[test]
fn the_question_about_leaving_goes_with_the_room() {
    let asked = || {
        let mut b = signed_in();
        staging(&mut b, &user("Ann"));
        let mut l = lobby(b);
        assert!(l.ask_leave(Leaving::Game));
        l
    };
    // the host has gone
    let mut l = asked();
    l.backend_mut().state.staging = None;
    l.poll();
    assert!(l.dialog().is_none());
    assert!(!l.ask_leave(Leaving::Game), "nothing to ask outside a game");
    // the host removed this player: its message, not the question
    let mut l = asked();
    l.backend_mut().notices.push(LobbyNotice::RemovedFromGame { banned: false });
    l.backend_mut().state.staging = None;
    l.poll();
    assert!(matches!(l.dialog(), Some(Dialog::Message { title, .. }) if title == "KickedTitle"));
    // the game starts
    let mut l = asked();
    let direct = DirectRoute { host: std::net::Ipv4Addr::LOCALHOST.into(), game_port: 33334, transfer_port: 33335 };
    let launch = Launch { game_id: id("game_0001"), peer: 1, route: LaunchRoute::Direct { direct } };
    l.backend_mut().notices.push(LobbyNotice::Launch(launch));
    assert_eq!(l.poll().len(), 1);
    assert!(l.dialog().is_none() && l.in_staging());
}

#[test]
fn logout_from_the_tabs_of_a_game_leaves_the_screens_to_the_answer() {
    let mut b = signed_in();
    staging(&mut b, &user("Max"));
    let mut l = lobby(b);
    let room = l.staging_snapshot(ws::Texts::default(), Vec::new(), Vec::new()).unwrap();
    let mut game = ws::LobbyStagingScreen::new(ws::Assets::synthetic(), room);
    assert_eq!(game.update(ws::Message::Logout), [ws::Action::Logout]);
    let mut s = screen(&mut l);
    s.update(wi::Message::ChatInputChanged("half a line".into()));
    assert_eq!(s.update(wi::Message::Logout), [wi::Action::Logout]);
    assert!(s.snapshot().is_logged_in, "the question may be answered with Cancel");
    assert_eq!(s.snapshot().sub_view, wi::LobbySubView::InternetLobby);
}

#[test]
fn passwords_stay_out_of_debug() {
    let a = LobbyAction::SignIn { name: "Max".into(), password: "hunter22".into(), remember: false };
    let j = LobbyAction::JoinGame { game: id("game_0001"), password: Some("hunter22".into()) };
    for text in [format!("{a:?}"), format!("{j:?}")] {
        assert!(!text.contains("hunter22"), "{text}");
    }
}

/// `/clear` with the service's chat log at its cap (ee_net's `CHAT_LIMIT`): the log drops its oldest lines as new ones
/// come, and the lines after a clear still show, in the room and in staging.
#[test]
fn clear_at_the_chat_cap_keeps_the_lines_after() {
    use crate::iced_ui::lobby_screens::service_backend::{map_state, Local};
    use ee_net::lobby::{self as service, CHAT_LIMIT};

    let mut b = signed_in();
    staging(&mut b, &user("Max"));
    let account = b.state.account.clone().unwrap();
    let mut log = service::LobbyState::new(service::Connection::SignedIn { account });
    let room = b.state.room.clone().unwrap();
    log.room = Some(service::CurrentRoom { room: room.room.clone(), members: room.members });
    log.staging = b.state.staging.clone();
    let game = log.staging.as_ref().unwrap().game.id.clone();
    let mut l = lobby(b);

    let say = |log: &mut service::LobbyState, place: &service::ChatPlace, text: String| {
        let line = ChatLine { from: user("Ann"), text, at: OffsetDateTime::UNIX_EPOCH, scope: ChatScope::Room };
        log.push_chat(service::ChatEntry::Line { place: place.clone(), line });
    };
    let sync = |l: &mut ProtocolLobby<FakeBackend>, log: &service::LobbyState| {
        let mapped = map_state(log, &Local::default());
        let state = &mut l.backend_mut().state;
        state.chat = mapped.chat;
        state.staging_chat = mapped.staging_chat;
    };
    let room_texts = |l: &mut ProtocolLobby<FakeBackend>| -> Vec<String> {
        l.internet_snapshot(wi::Texts::default()).chat.into_iter().map(|c| c.text).collect()
    };
    let staging_texts = |l: &mut ProtocolLobby<FakeBackend>| -> Vec<String> {
        let snap = l.staging_snapshot(ws::Texts::default(), Vec::new(), Vec::new()).unwrap();
        snap.chat.into_iter().map(|c| c.text).collect()
    };
    let in_room = service::ChatPlace::Room(room.room.id.clone());
    let in_game = service::ChatPlace::Game(game);

    // staging lines, cleared; then the room fills the log to its cap, dropping them
    for n in 0..10 {
        say(&mut log, &in_game, format!("gl {n}"));
    }
    sync(&mut l, &log);
    assert_eq!(staging_texts(&mut l).len(), 10);
    l.staging_action(ws::Action::ClearChat { team: false });
    assert!(staging_texts(&mut l).is_empty());
    for n in 0..CHAT_LIMIT {
        say(&mut log, &in_room, format!("room {n}"));
    }
    sync(&mut l, &log);
    assert_eq!(log.chat.len(), CHAT_LIMIT);
    assert_eq!(room_texts(&mut l).len(), CHAT_LIMIT);

    // the room's /clear at the cap; the next lines still show
    l.internet_action(wi::Action::ClearChat);
    assert!(room_texts(&mut l).is_empty());
    for n in 0..3 {
        say(&mut log, &in_room, format!("after {n}"));
    }
    sync(&mut l, &log);
    assert_eq!(log.chat.len(), CHAT_LIMIT, "still at the cap");
    assert_eq!(room_texts(&mut l), ["after 0", "after 1", "after 2"]);
    // and again
    l.internet_action(wi::Action::ClearChat);
    say(&mut log, &in_room, "later".to_owned());
    sync(&mut l, &log);
    assert_eq!(room_texts(&mut l), ["later"]);

    // staging chat after its cleared lines left the log shows too
    say(&mut log, &in_game, "gg".to_owned());
    sync(&mut l, &log);
    assert_eq!(staging_texts(&mut l), ["gg"]);

    // a clear with nothing new keeps the mark; the next session's lines show
    l.internet_action(wi::Action::ClearChat);
    l.internet_action(wi::Action::ClearChat);
    log.chat_dropped += log.chat.len() as u64;
    log.chat.clear();
    sync(&mut l, &log);
    l.internet_action(wi::Action::ClearChat);
    say(&mut log, &in_room, "new session".to_owned());
    sync(&mut l, &log);
    assert_eq!(room_texts(&mut l), ["new session"]);
}

#[test]
fn a_settings_change_keeps_the_rooms_file_unless_the_game_type_changes() {
    let mut b = signed_in();
    staging(&mut b, &user("Max"));
    let settings = &mut b.state.staging.as_mut().unwrap().settings;
    settings.mode = Some(ee_lobby_api::GameMode::Scenario);
    settings.file = Some("a".repeat(64).parse().unwrap());
    settings.file_name = Some("Island.scn".into());
    let held = settings.clone();
    let mut l = lobby(b);
    l.staging_action(ws::Action::SetMapSize(2));
    let listed = l.staging_action(ws::Action::SetGameMode(ws::GameMode::Scenario));
    assert_eq!(listed, StagingCommand::ListFiles(ApiMode::Scenario), "a file's game type lists its files");
    l.staging_action(ws::Action::SetGameMode(ws::GameMode::RandomMap));
    let patches: Vec<_> = l
        .backend()
        .sent
        .iter()
        .filter_map(|a| match a {
            LobbyAction::SetSettings(patch) => Some(patch.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(patches.len(), 2);
    assert_eq!((&patches[0].file, &patches[0].file_name), (&held.file, &held.file_name), "an option keeps it");
    assert_eq!((&patches[1].file, &patches[1].file_name), (&None, &None), "another game type clears it");
}

#[test]
fn the_host_picks_a_scenario_or_saved_game_and_shares_it() {
    let mut b = signed_in();
    staging(&mut b, &user("Max"));
    let mut l = lobby(b);
    // Game Type -> Scenario or Saved Game lists the files first: the game type changes with the shared file
    let scenario = l.staging_action(ws::Action::SetGameMode(ws::GameMode::Scenario));
    assert_eq!(scenario, StagingCommand::ListFiles(ApiMode::Scenario));
    assert!(l.backend().sent.is_empty());
    l.show_game_files(ApiMode::Scenario, vec!["Island.scn".into(), "Coast.SCN".into()]);
    let shown = l.dialogs_snapshot(lobby_dialogs::Texts::default()).unwrap();
    let lobby_dialogs::LobbyDialog::LobbyFile(list) = shown.dialog else { panic!("the file list") };
    assert_eq!(list.files, ["Island", "Coast"]);
    let chosen = l.dialogs_action(lobby_dialogs::Action::LoadSavedGame { index: Some(1) });
    assert_eq!(chosen, DialogCommand::ShareFile { mode: ApiMode::Scenario, name: "Coast.SCN".into() });
    assert!(l.dialog().is_none());
    // until a file is shared the combo shows the type being picked, so it cycles on from it
    let snap = l.staging_snapshot(ws::Texts::default(), Vec::new(), Vec::new()).unwrap();
    assert_eq!(snap.settings.game_mode, ws::GameMode::Scenario);

    // a scenario for one player refuses the room's two people (the original's start check), one for two takes them
    use crate::lobby::game_files::FileSeats;
    l.share_file(ApiMode::Scenario, "Coast.SCN", b"map".to_vec(), Some(&FileSeats::Scenario(1)));
    assert!(l.backend().sent.is_empty());
    assert!(matches!(l.dialog(), Some(Dialog::Message { title, text })
        if title == "Too Many Players" && text == "too many players: 1"));
    l.dialogs_action(lobby_dialogs::Action::DismissDialog);
    l.share_file(ApiMode::Scenario, "Coast.SCN", b"map".to_vec(), Some(&FileSeats::Scenario(2)));
    let shared = LobbyAction::ShareFile {
        mode: ApiMode::Scenario,
        name: "Coast.SCN".into(),
        bytes: b"map".to_vec(),
        seats: Some(FileSeats::Scenario(2)),
    };
    assert_eq!(l.backend().sent, [shared]);
    let snap = l.staging_snapshot(ws::Texts::default(), Vec::new(), Vec::new()).unwrap();
    assert_eq!(snap.settings.game_mode, ws::GameMode::RandomMap, "the room's own once shared (here: not yet)");

    // the room plays it, then an observer joins: three people for two players, the start refused
    let staged = l.backend_mut().state.staging.as_mut().unwrap();
    staged.settings.mode = Some(ApiMode::Scenario);
    staged.settings.file_name = Some("Coast.SCN".into());
    staged.slots[4].user = Some(user("Obs"));
    l.backend_mut().sent.clear();
    l.staging_action(ws::Action::LaunchGame);
    assert!(l.backend().sent.is_empty(), "no launch");
    assert!(matches!(l.dialog(), Some(Dialog::Message { title, text })
        if title == "EELobbyGame.StartGameError" && text == "too many players: 2"));
    l.dialogs_action(lobby_dialogs::Action::DismissDialog);
    l.backend_mut().state.staging.as_mut().unwrap().slots[4].user = None;
    l.staging_action(ws::Action::LaunchGame);
    assert_eq!(l.backend().sent, [LobbyAction::Launch]);
    l.backend_mut().sent.clear();

    // a saved game without a player seated in the room is refused with the lobby's message, nothing shared
    use crate::lobby::game_files::{SavedPlayer, SavedSeat};
    let saved = FileSeats::Saved(vec![SavedPlayer { kind: SavedSeat::Human, name: "Max".into(), team: 1, color: 0 }]);
    l.share_file(ApiMode::SavedGame, "Old.ees", b"save".to_vec(), Some(&saved));
    assert!(l.backend().sent.is_empty());
    assert!(matches!(l.dialog(), Some(Dialog::Message { title, text })
        if title == "EELobbyInterface.LoadGameError" && text.contains("PlayerNotInGame")));
}

#[test]
fn a_share_the_service_refused_says_why_under_its_own_title() {
    use super::super::backend::ShareRefusal;
    let mut b = signed_in();
    staging(&mut b, &user("Max"));
    let mut l = lobby(b);
    let shown = |l: &mut ProtocolLobby<FakeBackend>, refusal| {
        l.backend_mut().notices.push(LobbyNotice::ShareRefused(refusal));
        l.poll();
        let Some(Dialog::Message { title, text }) = l.dialog().cloned() else { panic!("no message box") };
        l.dialogs_action(lobby_dialogs::Action::DismissDialog);
        (title, text)
    };
    // the room changed under the seats twice (players joined meanwhile)
    assert_eq!(
        shown(&mut l, ShareRefusal::RoomChanged),
        ("File Not Shared".into(), "A player joined while the file was shared; share it again.".into())
    );
    // the server's refusal of the upload: its own text, not a generic one
    assert_eq!(
        shown(&mut l, ShareRefusal::Problem { code: ProblemCode::TooLarge, detail: None }),
        ("File Not Shared".into(), "The file is too large for the server.".into())
    );
    // the seats as the service found the room
    use crate::lobby::game_files::SeatError;
    assert_eq!(
        shown(&mut l, ShareRefusal::Seats(SeatError::TooMany(2))),
        ("Too Many Players".into(), "too many players: 2".into())
    );
    assert_eq!(
        shown(&mut l, ShareRefusal::Seats(SeatError::NotInGame("Bea".into()))),
        ("EELobbyInterface.LoadGameError".into(), "EELobbyInterface.PlayerNotInGame".into())
    );
}

#[test]
fn a_joiner_sees_the_file_and_its_fetch_and_readies_once_it_holds_it() {
    let mut b = signed_in();
    staging(&mut b, &user("Ann"));
    let staged = b.state.staging.as_mut().unwrap();
    staged.settings.mode = Some(ApiMode::SavedGame);
    staged.settings.file = Some("a".repeat(64).parse().unwrap());
    staged.settings.file_name = Some("Old.ees".into());
    staged.slots[1].has_files = false;
    b.state.download =
        Some(ee_net::lobby::Download { file: "a".repeat(64).parse().unwrap(), received: 300, total: Some(1000) });
    let mut l = lobby(b);
    let snap = l.staging_snapshot(ws::Texts::default(), Vec::new(), Vec::new()).unwrap();
    let ft = snap.file_transfer.as_ref().expect("the room's file");
    assert_eq!(ft.file_name, "Old.ees");
    let me = snap.local_player_id;
    assert_eq!(ft.player_percent(me), 30);
    assert!(!snap.local_can_ready(), "no ready before the file is here");
    assert!(!snap.all_transfers_complete());

    let staged = l.backend.state.staging.as_mut().unwrap();
    staged.slots[1].has_files = true;
    l.backend.state.download = None;
    let snap = l.staging_snapshot(ws::Texts::default(), Vec::new(), Vec::new()).unwrap();
    assert!(snap.local_can_ready() && snap.all_transfers_complete());
}

#[test]
fn dropdown_staging_choices_emit_network_lobby_actions() {
    let mut b = signed_in();
    staging(&mut b, &user("Max"));
    let obs_index =
        b.state.staging.as_ref().unwrap().slots.iter().find(|s| s.kind == ApiSlotKind::Observer).unwrap().index;
    let mut l = lobby(b);
    let _ = l.staging_action(ws::Action::SetMapSize(5));
    let _ = l.staging_action(ws::Action::SetGameSpeed(3));
    let _ = l.staging_action(ws::Action::SetSlotKind {
        slot: 2,
        kind: ws::SlotKind::Computer(ws::ComputerChoice {
            engine: ee_sim::ai::seat::ComputerEngine::Listed(0),
            difficulty: Some(2),
        }),
    });
    let _ = l.staging_action(ws::Action::SetSlotTeam { slot: 1, team: ws::TeamChoice::Numbered(4) });
    let _ = l.staging_action(ws::Action::SetObserverKind { slot: 0, kind: ws::ObserverKind::Closed });
    assert_eq!(
        l.backend().sent,
        vec![
            LobbyAction::SetSettings(ApiSettings { map_size: Some(5), ..Default::default() }),
            LobbyAction::SetSettings(ApiSettings { speed: Some(3), ..Default::default() }),
            LobbyAction::SetSlot {
                index: 2,
                patch: SlotPatch {
                    kind: Some(ApiSlotKind::Computer),
                    computer_engine: Some(2),
                    computer_difficulty: Some(2),
                    ..Default::default()
                },
            },
            LobbyAction::SetSlot { index: 1, patch: SlotPatch { team: Some(4), ..Default::default() } },
            LobbyAction::SetSlot {
                index: obs_index,
                patch: SlotPatch { kind: Some(ApiSlotKind::Closed), ..Default::default() },
            },
        ]
    );
}

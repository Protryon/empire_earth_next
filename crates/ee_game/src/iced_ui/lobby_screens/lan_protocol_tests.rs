//! The LAN browser over the lobby protocol: the discovery browser's games and the saved Direct Connect list as rows,
//! joining and hosting through the LAN backend, the Direct Connect dialog.

use std::time::Instant;

use crate::lobby::types::LanTab;
use ee_lobby_api::game::GameMode;
use ee_lobby_api::{GameSummary, Presence, UserSummary};
use ee_net::lobby::discovery::Announce;

use super::*;
use crate::iced_ui::lobby_screens::backend::{FakeBackend, LobbyAction, LobbyNotice, LobbyState};
use crate::iced_ui::lobby_screens::server_details::Target;

/// The screens' fake backend, with the LAN host and join recorded.
#[derive(Default)]
struct FakeLan {
    fake: FakeBackend,
    hosted: Vec<LanHostForm>,
    joined: Vec<(String, String, String)>,
    shared: Vec<(String, Vec<u8>)>,
    password_needed: Option<(ee_net::lobby::lan::Url, String)>,
}

impl LobbyBackend for FakeLan {
    fn state(&self) -> &LobbyState {
        self.fake.state()
    }
    fn send(&mut self, action: LobbyAction) {
        self.fake.send(action)
    }
    fn poll(&mut self) -> Vec<LobbyNotice> {
        self.fake.poll()
    }
}

impl LanSession for FakeLan {
    fn host(&mut self, form: LanHostForm) {
        self.hosted.push(form);
    }
    fn join(&mut self, lobby: ee_net::lobby::lan::Url, player_name: &str, password: &str) {
        self.joined.push((lobby.to_string(), player_name.to_owned(), password.to_owned()));
    }
    fn share_saved_game(&mut self, name: &str, bytes: Vec<u8>) {
        self.shared.push((name.to_owned(), bytes));
    }
    fn password_needed(&mut self) -> Option<(ee_net::lobby::lan::Url, String)> {
        self.password_needed.take()
    }
}

fn lookup(_: &str, _: &str) -> Option<String> {
    None
}

fn lan(direct: Vec<DirectEntry>) -> LanLobby<FakeLan> {
    LanLobby::new(FakeLan::default(), "en", lookup, direct)
}

fn found(name: &str, lobby: &str, players: u8, status: GameStatus) -> FoundGame {
    let game = GameSummary {
        id: "game0001".parse().unwrap(),
        name: name.to_owned(),
        host: UserSummary {
            id: "host0001".parse().unwrap(),
            name: "Max".to_owned(),
            presence: Presence::InStaging,
            room_id: None,
            game_id: None,
        },
        players,
        max_players: 4,
        status,
        password_protected: name.contains("locked"),
        skill: Some(SkillLevel::Advanced),
        room_id: None,
        relay_rtt_ms: None,
        identity: None,
    };
    let options = BrowserOptions { mode: Some(GameMode::RandomMap), map_type: Some(3), start_epoch: Some(2) };
    FoundGame {
        lobby: lobby.parse().unwrap(),
        announce: Announce { game, options, lobby_port: 8888 },
        last_seen: Instant::now(),
    }
}

fn entry(name: &str, address: &str) -> DirectEntry {
    DirectEntry::new(name, address).unwrap()
}

fn target(server: Server, name: &str) -> Target {
    Target { server, name: name.to_owned() }
}

#[test]
fn found_games_become_the_lan_tabs_rows() {
    let games = [
        found("Friday", "192.168.1.20:8888", 1, GameStatus::Open),
        found("locked full", "192.168.1.21:8890", 4, GameStatus::Open),
        found("Started", "192.168.1.22:8888", 2, GameStatus::InProgress),
    ];
    let ping = |lobby: SocketAddr| (lobby.port() == 8888).then_some(12);
    let rows = found_rows(&games, ping, |options| (format!("epoch {:?}", options.start_epoch), "Continental".into()));
    assert_eq!(rows.len(), 3);
    let friday = &rows[0];
    assert_eq!(friday.key, GameKey([192, 168, 1, 20, 0x22, 0xb8]));
    assert_eq!((friday.name.as_str(), friday.address.as_str()), ("Friday", "192.168.1.20"));
    assert_eq!((friday.players, friday.max_players, friday.ping), (1, 4, Some(12)));
    assert!(friday.joinable && !friday.in_progress && !friday.has_password);
    assert_eq!(
        (friday.skill, friday.starting_epoch.as_str(), friday.map_type.as_str()),
        (3, "epoch Some(2)", "Continental")
    );
    assert!(rows[1].has_password && !rows[1].joinable && rows[1].ping.is_none(), "full");
    assert!(rows[2].in_progress && !rows[2].joinable);
    assert_eq!(rows[2].status(), lan_lobby::GameStatus::InProgress);
    // an IPv6 lobby keys apart from every IPv4 one
    assert_eq!(found_key("[fe80::1]:8888".parse().unwrap()).0[0], 0);
}

#[test]
fn the_saved_list_becomes_the_direct_connect_rows() {
    let entries = [entry("Bob", "192.168.1.30"), entry("", "gamebox.lan:8890")];
    let rows = direct_rows(&entries, |lobby| Some(lobby.port()));
    assert_eq!(rows[0].key, direct_key(0));
    assert_eq!((rows[0].name.as_str(), rows[0].address.as_str()), ("Bob", "192.168.1.30"));
    assert_eq!(rows[0].ping, Some(ee_net::lobby::discovery::lan_port(8888)), "an IP address is pinged");
    assert_eq!((rows[1].name.as_str(), rows[1].ping), ("gamebox.lan:8890", None), "a host name is not");
    assert!(rows.iter().all(|row| row.joinable));
    let lan = lan(entries.to_vec());
    assert_eq!(lan.ping_targets().len(), 1);
}

#[test]
fn join_a_found_game_or_a_saved_address_by_the_lan_name() {
    let mut lan = lan(vec![entry("Bob", "192.168.1.30:9000"), entry("bad", "x:y")]);
    lan.set_found(vec![found("Friday", "192.168.1.20:8888", 1, GameStatus::Open)]);
    assert_eq!(lan.found().len(), 1);
    assert!(!lan.lobby().in_staging());
    let key = found_key("192.168.1.20:8888".parse().unwrap());

    let join = |server, password: &str| lan_lobby::Action::JoinGame {
        target: target(server, "Friday"),
        password: password.to_owned(),
    };
    assert_eq!(lan.action(join(Server::Lan(key), ""), "Max"), LanCommand::None);
    assert_eq!(lan.action(join(Server::Direct(direct_key(0)), "pw"), "Max"), LanCommand::None);
    assert_eq!(
        lan.backend().joined,
        [
            ("http://192.168.1.20:8888/".to_owned(), "Max".to_owned(), String::new()),
            ("http://192.168.1.30:9000/".to_owned(), "Max".to_owned(), "pw".to_owned()),
        ]
    );
    assert!(!lan.has_dialog());

    // a bad saved address and a row gone meanwhile are messages
    lan.action(join(Server::Direct(direct_key(1)), ""), "Max");
    assert!(matches!(lan.dialog(), Some(LanDialog::Message { text, .. }) if text.contains("x:y")));
    lan.dialogs_action(lobby_dialogs::Action::DismissDialog);
    lan.set_found(Vec::new());
    lan.action(join(Server::Lan(key), ""), "Max");
    assert!(matches!(lan.dialog(), Some(LanDialog::Message { .. })));
    assert_eq!(lan.backend().joined.len(), 2);
}

#[test]
fn host_from_the_form_and_the_other_actions() {
    let mut lan = lan(Vec::new());
    let host = lan_lobby::Action::HostGame { name: "Friday".into(), password: "pw".into() };
    assert_eq!(lan.action(host, "Max"), LanCommand::None);
    assert_eq!(
        lan.backend().hosted,
        [LanHostForm { game_name: "Friday".into(), password: "pw".into(), player_name: "Max".into() }]
    );
    assert_eq!(lan.action(lan_lobby::Action::RefreshGames, "Max"), LanCommand::Refresh);
    let tab = lan_lobby::Action::SelectTab(LanTab::DirectConnect);
    assert_eq!(lan.action(tab.clone(), "Max"), LanCommand::Forward(tab));
    assert_eq!(lan.action(lan_lobby::Action::ExitLobby, "Max"), LanCommand::Forward(lan_lobby::Action::ExitLobby));
    assert_eq!(lan.action(lan_lobby::Action::StopRefresh, "Max"), LanCommand::None);
}

#[test]
fn the_direct_connect_dialog_adds_renames_and_refuses() {
    let mut lan = lan(Vec::new());
    lan.action(lan_lobby::Action::AddDirectConnect, "Max");
    let texts = lobby_dialogs::Texts::default();
    let shown = lan.dialogs_snapshot(texts.clone()).unwrap();
    assert!(matches!(shown.dialog, lobby_dialogs::LobbyDialog::DirectConnect(_)));
    // a typed action of another dialog keeps it open
    lan.dialogs_action(lobby_dialogs::Action::SubmitPassword("x".into()));
    assert_eq!(lan.dialog(), Some(&LanDialog::DirectConnect));

    let add =
        |name: &str, address: &str| lobby_dialogs::Action::DirectConnect { name: name.into(), address: address.into() };
    lan.dialogs_action(add("Bob", "192.168.1.30"));
    assert_eq!(lan.direct(), [entry("Bob", "192.168.1.30")]);
    assert!(lan.take_direct_changed() && !lan.take_direct_changed());

    // the same address again renames it
    lan.action(lan_lobby::Action::AddDirectConnect, "Max");
    lan.dialogs_action(add("Bobby", "192.168.1.30"));
    assert_eq!(lan.direct(), [entry("Bobby", "192.168.1.30")]);

    // a bad address is a message, and nothing is added
    lan.take_direct_changed();
    lan.action(lan_lobby::Action::AddDirectConnect, "Max");
    lan.dialogs_action(add("x", "not an address"));
    assert!(matches!(lan.dialogs_snapshot(texts).unwrap().dialog, lobby_dialogs::LobbyDialog::Error(_)));
    assert!(!lan.take_direct_changed());
    assert_eq!(lan.direct().len(), 1);

    // Cancel closes it; Remove takes the entry out
    lan.dialogs_action(lobby_dialogs::Action::DismissDialog);
    lan.action(lan_lobby::Action::AddDirectConnect, "Max");
    lan.dialogs_action(lobby_dialogs::Action::DismissDialog);
    assert!(!lan.has_dialog());
    lan.action(lan_lobby::Action::RemoveDirectConnect(direct_key(0)), "Max");
    assert!(lan.direct().is_empty() && lan.take_direct_changed());
}

#[test]
fn a_bad_address_says_so_in_the_lobby_strings() {
    let lookup = |resource: &str, name: &str| {
        (resource == "WONStatus" && name == "InvalidAddress").then(|| "The address is invalid.".to_owned())
    };
    let mut lan = LanLobby::new(FakeLan::default(), "en", lookup, Vec::new());
    lan.action(lan_lobby::Action::AddDirectConnect, "Max");
    lan.dialogs_action(lobby_dialogs::Action::DirectConnect { name: "x".into(), address: "a b".into() });
    assert!(
        matches!(lan.dialog(), Some(LanDialog::Message { text, .. }) if text == "The address is invalid.\na b"),
        "{:?}",
        lan.dialog()
    );
}

#[test]
fn the_hosts_saved_game_is_chosen_from_the_list() {
    let mut lan = lan(Vec::new());
    // Game Type -> Saved Game lists the saved games first; the other staging actions are the room's
    let saved = ws::Action::SetGameMode(ws::GameMode::SavedGame);
    assert_eq!(lan.staging_action(saved), LanCommand::ListSavedGames);
    assert!(lan.backend().fake.sent.is_empty(), "the game type changes with the shared file");
    assert_eq!(lan.staging_action(ws::Action::SetReady(true)), LanCommand::None);
    assert_eq!(lan.backend().fake.sent, [LobbyAction::SetReady(true)]);
    assert!(!lan.has_dialog());

    lan.show_saved_games(vec!["Friday.ees".into(), "Monday.EES".into(), "notes".into()]);
    let shown = lan.dialogs_snapshot(lobby_dialogs::Texts::default()).unwrap();
    let lobby_dialogs::LobbyDialog::LobbyFile(list) = shown.dialog else { panic!("the saved-game list") };
    assert_eq!(list.files, ["Friday", "Monday", "notes"], "shown without .ees");

    // Load with nothing selected and Delete keep the list; Load shares the file by its name
    assert_eq!(lan.dialogs_action(lobby_dialogs::Action::LoadSavedGame { index: None }), DialogCommand::None);
    assert_eq!(lan.dialogs_action(lobby_dialogs::Action::DeleteSavedGame { index: Some(1) }), DialogCommand::None);
    assert!(lan.has_dialog());
    let chosen = lan.dialogs_action(lobby_dialogs::Action::LoadSavedGame { index: None });
    assert_eq!(chosen, DialogCommand::ShareSavedGame("Monday.EES".into()), "the selection Delete made");
    assert!(!lan.has_dialog());

    // Cancel closes it without a choice
    lan.show_saved_games(vec!["Friday.ees".into()]);
    assert_eq!(lan.dialogs_action(lobby_dialogs::Action::DismissDialog), DialogCommand::None);
    assert!(!lan.has_dialog());
    assert_eq!((saved_game_name("a.ees"), saved_game_name(".ees"), saved_game_name("\u{e9}")), ("a", "", "\u{e9}"));
}

#[test]
fn a_game_that_needs_a_password_asks_for_it_and_joins_again() {
    let mut lan = lan(Vec::new());
    let url = lobby_url("192.168.1.30").unwrap();
    lan.lobby().backend_mut().password_needed = Some((url.clone(), "Max".into()));
    assert!(lan.poll().is_empty());
    assert!(matches!(lan.dialog(), Some(LanDialog::Password { name, .. }) if name == "Max"));
    let shown = lan.dialogs_snapshot(lobby_dialogs::Texts::default()).unwrap();
    assert!(matches!(shown.dialog, lobby_dialogs::LobbyDialog::Password(_)));
    // another dialog's typed action keeps it; the password joins again; Cancel would just close it
    lan.dialogs_action(lobby_dialogs::Action::DirectConnect { name: "x".into(), address: "y".into() });
    assert!(lan.has_dialog());
    lan.dialogs_action(lobby_dialogs::Action::SubmitPassword("pw".into()));
    assert!(!lan.has_dialog());
    assert_eq!(lan.backend().joined, [(url.to_string(), "Max".to_owned(), "pw".to_owned())]);
}

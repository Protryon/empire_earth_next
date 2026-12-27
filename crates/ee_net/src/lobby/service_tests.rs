//! What a reload of the lobby's state says while the player leaves the game: the answers are put into the service's
//! queue by hand, so their order is the test's.

use super::*;
use crate::runtime::NetRuntime;
use ee_lobby_api::GameStatus;
use serde_json::json;

fn staging(revision: u64) -> Staging {
    serde_json::from_value(json!({
        "game": {"id": "game_0001", "name": "Game", "host": {"id": "user_host", "name": "Host", "presence": "in_staging"},
                 "players": 2, "maxPlayers": 4, "status": "open", "passwordProtected": false},
        "slots": [], "settings": {}, "revision": revision}))
    .unwrap()
}

/// A service in a game (LAN mode, or signed in on an Internet lobby). Its own requests really run, but what comes of
/// them (a refusal at once, as nobody joined the lobby) goes to `_unread`: only the test's answers arrive.
struct Fixture {
    service: LobbyService,
    answers: mpsc::UnboundedSender<Done>,
    _unread: mpsc::UnboundedReceiver<Done>,
    _lobby: std::net::TcpListener,
    _runtime: NetRuntime,
}

impl Fixture {
    fn new(lan: bool) -> Self {
        let runtime = NetRuntime::new().unwrap();
        let lobby = std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let url = lan::found_lobby_url(lobby.local_addr().unwrap());
        let setup = LanSetup {
            lobby_bind: SocketAddr::new(Ipv4Addr::LOCALHOST.into(), 0),
            discovery: None,
            game_ports: (40334, 40335),
            limits: crate::lobby::pocket::PocketLimits::default(),
        };
        let mut service = LobbyService::lan("0.1.0-test", &runtime.net_handle(), setup);
        let live = service.live.as_mut().unwrap();
        live.begin_lan(LobbyClient::for_lan(url, "0.1.0-test").unwrap());
        if !lan {
            live.lan = None;
        }
        let (own, unread) = mpsc::unbounded_channel();
        let answers = std::mem::replace(&mut live.sender, own);
        service.state.enter_game(staging(1));
        Self { service, answers, _unread: unread, _lobby: lobby, _runtime: runtime }
    }

    /// `action`'s answer arrives and is applied -> the notices it makes.
    fn answer(&mut self, action: ActionKind, result: Result<Outcome, LobbyProblem>) -> Vec<LobbyNotice> {
        let session = self.service.live.as_ref().unwrap().session;
        self.answers.send(Done { session: Some(session), action, result }).unwrap();
        self.service.poll();
        self.service.take_notices()
    }

    fn reload(&mut self, staging: Option<Staging>) -> Vec<LobbyNotice> {
        let game = "game_0001".parse::<Id>().unwrap();
        let lists = Lists {
            info: None,
            rooms: Vec::new(),
            friends: Vec::new(),
            games: vec![self::staging(1).game],
            room: None,
            staging: Some((game, staging)),
        };
        self.answer(ActionKind::Resync, Ok(Outcome::Lists(Box::new(lists))))
    }

    fn revision(&self) -> Option<u64> {
        self.service.state().staging.as_ref().map(|staging| staging.revision)
    }
}

fn unauthorized() -> LobbyProblem {
    LobbyProblem::Refused { code: ProblemCode::Unauthorized, detail: None }
}

fn refused(action: ActionKind) -> LobbyNotice {
    LobbyNotice::Refused { action, problem: unauthorized() }
}

#[test]
fn departure_accepts_only_success_or_a_missing_room() {
    let id = "game_0001".parse::<Id>().unwrap();
    let failure = |code| Err(ClientError::Problem(ee_lobby_api::Problem::new(code)));
    assert!(matches!(departure(id.clone(), failure(ProblemCode::NotFound)), Ok(Outcome::LeftGame(game)) if game == id));
    assert!(departure(id, failure(ProblemCode::Forbidden)).is_err());
}

fn left() -> Result<Outcome, LobbyProblem> {
    Ok(Outcome::LeftGame("game_0001".parse::<Id>().unwrap()))
}

#[test]
fn a_lan_lobby_that_forgot_a_leaving_player_is_no_refusal() {
    for (leave, kind) in
        [(LobbyAction::LeaveGame, ActionKind::LeaveGame), (LobbyAction::Dissolve, ActionKind::Dissolve)]
    {
        let mut game = Fixture::new(true);
        assert_eq!(
            game.answer(ActionKind::Resync, Err(unauthorized())),
            [refused(ActionKind::Resync)],
            "still in the room: the refusal is said"
        );
        game.service.act(leave);
        assert_eq!(game.answer(ActionKind::Resync, Err(unauthorized())), [], "the leave is on its way");
        assert_eq!(game.reload(Some(staging(9))), []);
        assert_eq!(game.revision(), Some(1), "an answer that came too late changes nothing");
        assert_eq!(game.answer(kind, left()), []);
        assert_eq!(game.revision(), None);
        assert_eq!(game.service.state().connection, Connection::SignedOut);
    }
}

#[test]
fn after_a_refused_leave_a_reload_counts_again() {
    let mut game = Fixture::new(true);
    game.service.act(LobbyAction::LeaveGame);
    let problem = LobbyProblem::Network("lost".into());
    let notice = LobbyNotice::Refused { action: ActionKind::LeaveGame, problem: problem.clone() };
    assert_eq!(game.answer(ActionKind::LeaveGame, Err(problem)), [notice]);
    assert_eq!(game.reload(Some(staging(2))), []);
    assert_eq!(game.revision(), Some(2));
    assert_eq!(game.answer(ActionKind::Resync, Err(unauthorized())), [refused(ActionKind::Resync)]);
}

#[test]
fn an_internet_lobbys_reload_still_brings_the_lists_while_the_player_leaves() {
    let mut game = Fixture::new(false);
    game.service.act(LobbyAction::LeaveGame);
    assert_eq!(game.reload(Some(staging(9))), []);
    assert_eq!(game.revision(), Some(1), "nothing about the game that is left");
    assert_eq!(game.service.state().games.len(), 1);
    assert_eq!(game.service.state().games[0].status, GameStatus::Open);
    // an Internet lobby knows the account whether it is in a game or not: this session is lost
    assert_eq!(game.answer(ActionKind::Resync, Err(unauthorized())), [refused(ActionKind::Resync)]);
    assert_eq!(game.answer(ActionKind::LeaveGame, left()), []);
    assert_eq!(game.revision(), None);
}

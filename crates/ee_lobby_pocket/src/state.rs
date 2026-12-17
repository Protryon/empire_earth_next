//! The pocket lobby's shared state: the game (on `ee_lobby_rooms`), the LAN sessions, the files, the event hub.

use std::collections::{HashMap, HashSet};
use std::net::IpAddr;
use std::sync::{Arc, Mutex, MutexGuard};

use bytes::Bytes;
use ee_lobby_api::event::{RemovalReason, SessionEndReason, SessionEndedEvent};
use ee_lobby_api::validate::limits;
use ee_lobby_api::{
    CreateGame, DirectRoute, Event, GameSummary, Id, LanSession, Launch, LaunchRoute, ProblemCode, Sha256, Staging,
    Validate,
};
use ee_lobby_rooms::{Audience, Games, Member, Outbox, Phase, RoomError, SharedGames};
use rand::Rng;
use tokio::runtime::Handle;
use tokio::sync::watch;

use crate::events::EventHub;
use crate::PocketConfig;

/// A player's LAN session.
#[derive(Debug)]
pub(crate) struct Session {
    pub member: Member,
    /// The host's address as this player reached it (the launch's `direct.host`).
    pub local_ip: Option<IpAddr>,
    /// Open event streams.
    pub streams: usize,
    /// Bumped when the streams open or all close: a liveness check made before is stale.
    pub epoch: u64,
}

#[derive(Default)]
pub(crate) struct Sessions {
    pub by_token: HashMap<String, Id>,
    pub members: HashMap<Id, Session>,
    /// Kicked or banned names (lower case): they cannot join again.
    pub banned: HashSet<String>,
}

impl Sessions {
    fn name_taken(&self, name: &str) -> bool {
        let name = name.to_lowercase();
        self.members.values().any(|session| session.member.name.to_lowercase() == name)
    }

    /// Ends member `id`'s session: its token stops working, its name is free.
    fn end(&mut self, id: &Id) -> bool {
        self.by_token.retain(|_, member| member != id);
        self.members.remove(id).is_some()
    }
}

/// Everything a handler needs (cheap to clone).
#[derive(Clone)]
pub(crate) struct Pocket {
    inner: Arc<Inner>,
}

pub(crate) struct Inner {
    pub config: PocketConfig,
    pub runtime: Handle,
    pub game_id: Id,
    pub host: Member,
    host_token: String,
    pub games: SharedGames,
    pub events: EventHub,
    sessions: Mutex<Sessions>,
    pub files: Mutex<HashMap<Sha256, Bytes>>,
    changes: watch::Sender<u64>,
    stopped: watch::Sender<bool>,
}

impl std::ops::Deref for Pocket {
    type Target = Inner;

    fn deref(&self) -> &Inner {
        &self.inner
    }
}

/// A new id: a prefix and random letters and digits (an [`Id`]).
pub(crate) fn new_id(prefix: &str) -> Id {
    let text: String = rand::rng().sample_iter(rand::distr::Alphanumeric).take(16).map(char::from).collect();
    format!("{prefix}{text}").parse().expect("a valid id")
}

/// A session token: 32 random bytes, hex.
fn new_token() -> String {
    let bytes: [u8; 32] = rand::rng().random();
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

impl Pocket {
    pub fn new(config: PocketConfig, runtime: Handle) -> Result<Self, String> {
        ee_lobby_api::lan::check_lan_name("hostName", &config.host_name).map_err(|error| error.to_string())?;
        let create = CreateGame {
            name: config.game_name.clone(),
            password: config.password.clone().filter(|password| !password.is_empty()),
            max_players: config.max_players,
            skill: None,
            room_id: None,
            identity: config.identity.clone(),
            settings: config.settings.clone(),
        };
        create.validate().map_err(|error| error.to_string())?;
        let game_id = new_id("lan_game_");
        let host = Member { id: new_id("lan_"), name: config.host_name.clone() };
        let host_token = new_token();
        let mut sessions = Sessions::default();
        sessions.by_token.insert(host_token.clone(), host.id.clone());
        sessions
            .members
            .insert(host.id.clone(), Session { member: host.clone(), local_ip: None, streams: 0, epoch: 0 });
        let events = EventHub::new(config.limits.backlog.max(1));
        let games = SharedGames::default();
        games.update(|games, out| games.host(game_id.clone(), host.clone(), create, out), |_, _| {});
        Ok(Self {
            inner: Arc::new(Inner {
                config,
                runtime,
                game_id,
                host,
                host_token,
                games,
                events,
                sessions: Mutex::new(sessions),
                files: Mutex::new(HashMap::new()),
                changes: watch::channel(0).0,
                stopped: watch::channel(false).0,
            }),
        })
    }

    pub fn sessions(&self) -> MutexGuard<'_, Sessions> {
        self.sessions.lock().expect("sessions poisoned")
    }

    pub fn host_session(&self) -> LanSession {
        LanSession {
            access_token: self.host_token.clone(),
            id: self.host.id.clone(),
            name: self.host.name.clone(),
            game_id: self.game_id.clone(),
        }
    }

    pub fn summary(&self) -> Option<GameSummary> {
        self.games.read(|games| games.games.get(&self.game_id).map(ee_lobby_rooms::Game::summary))
    }

    pub fn staging(&self) -> Option<Staging> {
        self.games.read(|games| games.games.get(&self.game_id).map(ee_lobby_rooms::Game::staging))
    }

    pub fn is_over(&self) -> bool {
        self.games.read(|games| !games.games.contains_key(&self.game_id))
    }

    pub fn changes(&self) -> watch::Receiver<u64> {
        self.changes.subscribe()
    }

    pub fn stopped(&self) -> watch::Receiver<bool> {
        self.stopped.subscribe()
    }

    /// The member behind a session token.
    pub fn member_of_token(&self, token: &str) -> Option<Member> {
        let sessions = self.sessions();
        let id = sessions.by_token.get(token)?;
        sessions.members.get(id).map(|session| session.member.clone())
    }

    /// Publishes an event; a change to the game list is a change of the summary.
    pub fn publish(&self, audience: Audience, event: Event) {
        let listed = matches!(event, Event::GameListed(_) | Event::GameUnlisted(_));
        self.events.publish(audience, event);
        if listed {
            self.changes.send_modify(|revision| *revision += 1);
        }
    }

    /// Runs a change to the games, publishing its events under the lock; then ends the sessions of whoever it took
    /// out of the game (presence changes to no game) and, when the game is gone, every session.
    pub fn update<R>(&self, change: impl FnOnce(&mut Games, &mut Outbox) -> R) -> R {
        let (result, places) = self.games.update(change, |audience, event| self.publish(audience, event));
        let gone: Vec<Id> =
            places.into_iter().filter(|place| place.place.is_none()).map(|place| place.account).collect();
        if self.is_over() {
            self.end_all(SessionEndReason::ServerShutdown);
        } else {
            for id in gone {
                self.end_session(&id, None);
            }
        }
        result
    }

    /// Ends member `id`'s session; its stream gets `session_ended` and closes.
    pub fn end_session(&self, id: &Id, reason: Option<SessionEndReason>) {
        if self.sessions().end(id) {
            self.publish(Audience::account(id), Event::SessionEnded(SessionEndedEvent { reason }));
        }
    }

    fn end_all(&self, reason: SessionEndReason) {
        let ids: Vec<Id> = {
            let mut sessions = self.sessions();
            let ids = sessions.members.keys().cloned().collect();
            sessions.members.clear();
            sessions.by_token.clear();
            ids
        };
        if !ids.is_empty() {
            self.publish(Audience::Accounts(ids), Event::SessionEnded(SessionEndedEvent { reason: Some(reason) }));
        }
    }

    /// Ends the game and every session, and stops serving.
    pub fn end(&self) {
        let game = self.game_id.clone();
        self.update(|games, out| {
            if games.games.contains_key(&game) {
                games.dissolve(&game, RemovalReason::Dissolved, out);
            }
        });
        self.end_all(SessionEndReason::ServerShutdown);
        self.stopped.send_replace(true);
    }

    /// `POST /v1/lan/join`'s rules, in the order a player can do something about them last: the game is over or
    /// launched, the password, the name (banned, taken), the room. Opens the session.
    pub fn lan_join(&self, name: &str, password: Option<&str>, local_ip: IpAddr) -> Result<LanSession, RoomError> {
        let (password_protected, staging) = self
            .games
            .read(|games| games.games.get(&self.game_id).map(|game| (game.password.clone(), game.phase)))
            .ok_or(ProblemCode::NotFound)?;
        if staging != Phase::Staging {
            return Err(ProblemCode::GameStarted.into());
        }
        if let Some(expected) = password_protected {
            if password != Some(expected.as_str()) {
                return Err(ProblemCode::WrongPassword.into());
            }
        }
        let mut sessions = self.sessions();
        if sessions.banned.contains(&name.to_lowercase()) {
            return Err(ProblemCode::Banned.into());
        }
        if sessions.name_taken(name) {
            return Err(RoomError::with_detail(ProblemCode::NameTaken, "another player in this game has the name"));
        }
        if sessions.members.len() >= self.config.limits.max_members.min(usize::from(limits::SLOTS)) {
            return Err(ProblemCode::GameFull.into());
        }
        let member = Member { id: new_id("lan_"), name: name.to_owned() };
        let token = new_token();
        sessions.by_token.insert(token.clone(), member.id.clone());
        sessions.members.insert(
            member.id.clone(),
            Session { member: member.clone(), local_ip: Some(local_ip), streams: 0, epoch: 0 },
        );
        drop(sessions);
        self.check_alive_later(&member.id, 0);
        Ok(LanSession { access_token: token, id: member.id, name: member.name, game_id: self.game_id.clone() })
    }

    /// Member `id`'s name, while its session lasts.
    pub fn name_of(&self, id: &Id) -> Option<String> {
        self.sessions().members.get(id).map(|session| session.member.name.clone())
    }

    /// A kicked or banned name cannot join again.
    pub fn ban_name(&self, name: &str) {
        self.sessions().banned.insert(name.to_lowercase());
    }

    /// Member `id` opened an event stream reaching the host at `local_ip`.
    pub fn stream_opened(&self, id: &Id, local_ip: IpAddr) {
        if let Some(session) = self.sessions().members.get_mut(id) {
            session.streams += 1;
            session.epoch += 1;
            session.local_ip = Some(local_ip);
        }
    }

    /// One of member `id`'s event streams closed.
    pub fn stream_closed(&self, id: &Id) {
        let epoch = {
            let mut sessions = self.sessions();
            let Some(session) = sessions.members.get_mut(id) else { return };
            session.streams = session.streams.saturating_sub(1);
            if session.streams > 0 {
                return;
            }
            session.epoch += 1;
            session.epoch
        };
        self.check_alive_later(id, epoch);
    }

    /// After the grace, takes member `id` out of the game if it still has no stream since `epoch` and the game is
    /// in staging. The host is never taken out.
    fn check_alive_later(&self, id: &Id, epoch: u64) {
        if *id == self.host.id {
            return;
        }
        let pocket = self.clone();
        let id = id.clone();
        let grace = self.config.limits.stream_grace;
        self.runtime.spawn(async move {
            tokio::time::sleep(grace).await;
            let idle = pocket
                .sessions()
                .members
                .get(&id)
                .is_some_and(|session| session.streams == 0 && session.epoch == epoch);
            let staging = pocket
                .games
                .read(|games| games.games.get(&pocket.game_id).is_some_and(|game| game.phase == Phase::Staging));
            if idle && staging {
                let game = pocket.game_id.clone();
                let _ = pocket.update(|games, out| games.leave_game(&game, &id, out));
                pocket.end_session(&id, None);
            }
        });
    }

    /// The launch of member `id` as peer `peer`: the host's address as the player reached it, the game's ports.
    pub fn direct_launch(&self, id: &Id, peer: u16) -> Launch {
        let reached = self.sessions().members.get(id).and_then(|session| session.local_ip);
        let host = reached.unwrap_or_else(|| match self.config.bind.ip() {
            ip if ip.is_unspecified() => IpAddr::V4(std::net::Ipv4Addr::LOCALHOST),
            ip => ip,
        });
        let (game_port, transfer_port) = self.config.game_ports;
        Launch {
            game_id: self.game_id.clone(),
            peer,
            route: LaunchRoute::Direct { direct: DirectRoute { host, game_port, transfer_port } },
        }
    }
}

//! A headless lobby player (docs/progress/lobby-protocol-plan.md, "Gates"): the Internet game gate's bots
//! (`tools/harness/internet_game.py`) and a smoke test of a deployed server.
//!
//! [`run`] takes the steps [`Options`] asks for, in this order: server info, sign-up or sign-in, the room (join,
//! wait for members, say, expect lines), the game (host or join, wait for the players, ready, launch), the launch
//! event, the relay byte exchange, sign-out. Each step reports one line, `BOT <step> ok [key=value ...]`, or
//! `BOT <step> fail <why>` and the run stops. A free-text value (chat) is always last on its line.

pub mod args;

use std::collections::HashMap;
use std::future::Future;
use std::time::{Duration, Instant};

use ee_lobby_api::game::{GameListQuery, Launch};
use ee_lobby_api::{
    CreateAccount, CreateGame, CreateRoom, Event, GameSettings, Identity, JoinGame, LobbyConfig, ProblemCode, Staging,
};
use ee_lobby_client::client::{ClientError, EventItem, EventStream, LobbyClient};
use ee_lobby_client::relay::{RelayConnection, RelayEvent, RelayOptions, StreamChannel, HOST_PEER};

pub use args::{GameRole, Options};

/// The version the bot signs in with (the server's minimum client version is checked against it).
pub const CLIENT_VERSION: &str = env!("CARGO_PKG_VERSION");

/// How often a waiting step polls the server.
const POLL: Duration = Duration::from_millis(200);

/// A failed step: its name and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure {
    pub step: &'static str,
    pub why: String,
}

/// Where the progress lines go (stdout in the binary).
pub type Report<'a> = &'a (dyn Fn(&str) + Send + Sync);

/// Runs the script; every step's line goes to `report`, the failure (already reported) is returned.
pub async fn run(options: &Options, report: Report<'_>) -> Result<(), Failure> {
    let result = Bot { options, report }.run().await;
    if let Err(failure) = &result {
        report(&format!("BOT {} fail {}", failure.step, failure.why));
    }
    result
}

struct Bot<'a> {
    options: &'a Options,
    report: Report<'a>,
}

fn fail(step: &'static str, why: impl ToString) -> Failure {
    Failure { step, why: why.to_string() }
}

impl Bot<'_> {
    fn ok(&self, step: &str, details: &str) {
        let line = if details.is_empty() { format!("BOT {step} ok") } else { format!("BOT {step} ok {details}") };
        (self.report)(&line);
    }

    async fn run(&self) -> Result<(), Failure> {
        let options = self.options;
        let config = LobbyConfig {
            server: options.server.clone(),
            allow_insecure_loopback: options.insecure_loopback,
            ..Default::default()
        };
        let settings = config.settings().map_err(|error| fail("config", error))?;
        let client = LobbyClient::new(&settings, CLIENT_VERSION).map_err(|error| fail("config", error))?;

        let info = client.server_info().await.map_err(|error| fail("info", error))?;
        self.ok("info", &format!("server={:?} min_version={}", info.name, info.min_client_version));
        self.account(&client, info.terms_version.unwrap_or(0)).await?;
        let mut events = client.events();

        if let Some(room) = &options.room {
            self.room(&client, &mut events, room).await?;
        }
        if let Some(role) = &options.game {
            let launch = self.game(&client, &mut events, role).await?;
            if options.relay {
                self.relay(&launch).await?;
            }
        }
        client.sign_out().await.map_err(|error| fail("signout", error))?;
        self.ok("done", "");
        Ok(())
    }

    /// Creates the account (`--sign-up`; an existing one is signed in to) or signs in.
    async fn account(&self, client: &LobbyClient, terms: u32) -> Result<(), Failure> {
        let options = self.options;
        if options.sign_up {
            let request = CreateAccount {
                name: options.name.clone(),
                password: options.password.clone(),
                email: options.email.clone().unwrap_or_else(|| default_email(&options.name)),
                accept_terms_version: terms,
            };
            match client.create_account(&request).await {
                Ok(account) => {
                    self.ok("signup", &format!("account={:?} id={}", account.name, account.id.as_str()));
                    return Ok(());
                }
                Err(error) if error.code() == Some(ProblemCode::NameTaken) => {}
                Err(error) => return Err(fail("signup", error)),
            }
        }
        let account = client.sign_in(&options.name, &options.password).await.map_err(|error| fail("signin", error))?;
        self.ok("signin", &format!("account={:?} id={}", account.name, account.id.as_str()));
        Ok(())
    }

    async fn room(&self, client: &LobbyClient, events: &mut EventStream, name: &str) -> Result<(), Failure> {
        let options = self.options;
        let (room, created) = self
            .poll("room", || async {
                if let Some(room) = client.rooms().await?.into_iter().find(|room| room.name == name) {
                    client.join_room(&room.id, None).await?;
                    return Ok(Some((room.id, false)));
                }
                if options.create_room {
                    let room = client.create_room(&CreateRoom { name: name.to_owned(), password: None }).await?;
                    return Ok(Some((room.id, true)));
                }
                Ok(None)
            })
            .await?;
        self.ok("room", &format!("room={} created={}", room.as_str(), u8::from(created)));

        if options.room_members > 0 {
            let count = self
                .poll("members", || async {
                    let members = client.room_members(&room).await?;
                    Ok((members.len() >= options.room_members).then_some(members.len()))
                })
                .await?;
            self.ok("members", &format!("count={count}"));
        }
        for text in &options.say {
            client.send_room_message(&room, text).await.map_err(|error| fail("say", error))?;
            self.ok("say", &format!("text={text}"));
        }
        for _ in 0..options.expect_chat {
            let line = self
                .event("chat", events, |event| match event {
                    Event::Chat(chat)
                        if chat.room_id.as_ref() == Some(&room) && chat.line.from.name != options.name =>
                    {
                        Some(chat.line.clone())
                    }
                    _ => None,
                })
                .await?;
            self.ok("chat", &format!("from={:?} text={}", line.from.name, line.text));
        }
        Ok(())
    }

    /// Hosts or joins, waits for the players (host), readies, launches (host), and returns this side's launch.
    async fn game(&self, client: &LobbyClient, events: &mut EventStream, role: &GameRole) -> Result<Launch, Failure> {
        let options = self.options;
        let room_id = match &options.room {
            Some(name) => client
                .rooms()
                .await
                .map_err(|error| fail("game", error))?
                .into_iter()
                .find(|room| &room.name == name)
                .map(|room| room.id),
            None => None,
        };
        let identity = Identity { build: options.build.clone(), data: options.data.clone(), mods: None };
        let game = match role {
            GameRole::Host(name) => {
                let request = CreateGame {
                    name: name.clone(),
                    password: options.game_password.clone(),
                    max_players: options.players,
                    skill: None,
                    room_id,
                    identity,
                    settings: GameSettings::default(),
                };
                let staging = client.host_game(&request).await.map_err(|error| fail("host", error))?;
                self.ok("host", &format!("game={}", staging.game.id.as_str()));
                staging.game.id
            }
            GameRole::Join(name) => {
                let query = GameListQuery { room_id, q: Some(name.clone()), ..Default::default() };
                let game = self
                    .poll("join", || async {
                        let games = client.games(&query).await?;
                        Ok(games.into_iter().find(|game| &game.name == name).map(|game| game.id))
                    })
                    .await?;
                let join = JoinGame { password: options.game_password.clone(), identity, observer: false };
                let staging = client.join_game(&game, &join).await.map_err(|error| fail("join", error))?;
                self.ok("join", &format!("game={} players={}", game.as_str(), staging.game.players));
                game
            }
        };

        if options.is_host() {
            let count = self
                .poll("players", || async {
                    let players = humans(&client.staging(&game).await?).count();
                    Ok((players >= usize::from(options.players)).then_some(players))
                })
                .await?;
            self.ok("players", &format!("count={count}"));
        }
        if options.ready {
            client.set_ready(&game, true).await.map_err(|error| fail("ready", error))?;
            self.ok("ready", "");
        }
        if options.launch {
            self.poll("launch", || async {
                let staging = client.staging(&game).await?;
                let ready = humans(&staging).all(|slot| slot.ready);
                Ok(ready.then_some(()))
            })
            .await?;
            client.launch_game(&game).await.map_err(|error| fail("launch", error))?;
            self.ok("launch", "");
        }
        let launch = self
            .event("launched", events, |event| match event {
                Event::Launch(launch) if launch.launch.game_id == game => Some(launch.launch.clone()),
                _ => None,
            })
            .await?;
        let route = match launch.relay() {
            Some((relay, _)) => format!("relay={relay}"),
            None => "direct".to_owned(),
        };
        self.ok("launched", &format!("peer={} {route}", launch.peer));
        Ok(launch)
    }

    /// The host sends `relay_bytes` to every client on both streams and checks the echo; a client echoes what the
    /// host sends until it has echoed as much, then waits for the host to close.
    async fn relay(&self, launch: &Launch) -> Result<(), Failure> {
        let options = self.options;
        let started = Instant::now();
        let connection =
            RelayConnection::open(launch, RelayOptions::default()).await.map_err(|error| fail("relay", error))?;
        let (sender, mut events) = connection.split();
        let host = launch.is_host();
        let len = options.relay_bytes;
        let clients = usize::from(options.players) - 1;
        let expected = len * 2 * if host { clients } else { 1 };
        // the host: how much of each (peer, stream) echo came back, checked against the pattern sent
        let mut echoed: HashMap<(u16, StreamChannel), usize> = HashMap::new();
        let mut received = 0usize;
        let exchange = async {
            loop {
                let Some(event) = events.recv().await else { return Err("the relay ended".to_owned()) };
                match event {
                    RelayEvent::PeerJoined(peer) if host => {
                        for channel in [StreamChannel::Game, StreamChannel::Transfer] {
                            echoed.insert((peer, channel), 0);
                            let bytes = pattern(peer, channel, len);
                            sender.send(channel, peer, &bytes).await.map_err(|error| error.to_string())?;
                        }
                    }
                    RelayEvent::PeerJoined(_) => {}
                    RelayEvent::Data { channel, peer, bytes } if host => {
                        let offset =
                            echoed.get_mut(&(peer, channel)).ok_or(format!("bytes from unknown peer {peer}"))?;
                        let sent = pattern(peer, channel, len);
                        if sent.get(*offset..*offset + bytes.len()) != Some(&bytes[..]) {
                            return Err(format!("peer {peer} {channel:?} echoed wrong bytes at {offset}"));
                        }
                        *offset += bytes.len();
                        received += bytes.len();
                        if received == expected && echoed.len() == clients * 2 {
                            return Ok(());
                        }
                    }
                    RelayEvent::Data { channel, bytes, .. } => {
                        sender.send(channel, HOST_PEER, &bytes).await.map_err(|error| error.to_string())?;
                        received += bytes.len();
                    }
                    RelayEvent::PeerLeft(HOST_PEER) | RelayEvent::Closed(_) if !host && received >= expected => {
                        return Ok(());
                    }
                    RelayEvent::PeerLeft(peer) => {
                        return Err(format!("peer {peer} left after {received} of {expected} bytes"));
                    }
                    RelayEvent::Closed(reason) => {
                        return Err(format!("closed after {received} of {expected} bytes: {reason:?}"));
                    }
                }
            }
        };
        let outcome = tokio::time::timeout(options.timeout, exchange).await;
        sender.close().await;
        match outcome {
            Ok(Ok(())) => {
                let ms = started.elapsed().as_millis();
                self.ok("relay", &format!("peer={} bytes={received} ms={ms}", launch.peer));
                Ok(())
            }
            Ok(Err(why)) => Err(fail("relay", why)),
            Err(_) => Err(fail("relay", format!("timed out after {received} of {expected} bytes"))),
        }
    }

    /// Calls `check` every [`POLL`] until it finds something, within the timeout.
    async fn poll<T, F, Fut>(&self, step: &'static str, mut check: F) -> Result<T, Failure>
    where
        F: FnMut() -> Fut,
        Fut: Future<Output = Result<Option<T>, ClientError>>,
    {
        let deadline = Instant::now() + self.options.timeout;
        loop {
            if let Some(found) = check().await.map_err(|error| fail(step, error))? {
                return Ok(found);
            }
            if Instant::now() >= deadline {
                return Err(fail(step, format!("nothing after {} s", self.options.timeout.as_secs())));
            }
            tokio::time::sleep(POLL).await;
        }
    }

    /// The next event `wanted` picks, within the timeout.
    async fn event<T>(
        &self,
        step: &'static str,
        events: &mut EventStream,
        mut wanted: impl FnMut(&Event) -> Option<T>,
    ) -> Result<T, Failure> {
        let wait = async {
            loop {
                match events.next().await {
                    Some(EventItem::Event { event, .. }) => {
                        if let Some(found) = wanted(&event) {
                            return Ok(found);
                        }
                    }
                    Some(EventItem::Ended(error)) => return Err(format!("the event stream ended: {error:?}")),
                    None => return Err("the event stream ended".to_owned()),
                    Some(_) => {}
                }
            }
        };
        match tokio::time::timeout(self.options.timeout, wait).await {
            Ok(result) => result.map_err(|why| fail(step, why)),
            Err(_) => Err(fail(step, format!("no event within {} s", self.options.timeout.as_secs()))),
        }
    }
}

/// The staging slots that hold a player.
fn humans(staging: &Staging) -> impl Iterator<Item = &ee_lobby_api::Slot> {
    staging.slots.iter().filter(|slot| slot.user.is_some())
}

/// The bytes the host sends `peer` on `channel`: different per peer and stream, so a crossed stream shows.
pub fn pattern(peer: u16, channel: StreamChannel, len: usize) -> Vec<u8> {
    let salt = peer as usize * 7 + if channel == StreamChannel::Game { 0 } else { 101 };
    (0..len).map(|index| ((index * 31 + salt) % 251) as u8).collect()
}

/// A new account's email when `--email` is not given: `<name>@bot.example.org` (spaces as `_`).
fn default_email(name: &str) -> String {
    format!("{}@bot.example.org", name.replace(' ', "_"))
}

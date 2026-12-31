//! One local EE-SIM session, running off the graphics and lobby threads.
//! Only validated player orders and turn checksums cross the network.
use super::{files, process::Simulation};
use crate::iced_ui::random_map::selection::NewGame;
use ee_lobby_api::{Id, Launch};
use ee_lobby_client::relay::{RelayConnection, RelayEvent, RelayOptions, StreamChannel};
use ee_match_api::{
    duel::{Duel, Turn, Update, TURN_MS},
    Order, Request, Response,
};
use ee_net::runtime::NetHandle;
use ee_play::assets::Assets;
use parking_lot::Mutex;
use reqwest::Url;
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::Duration,
};
use tokio::{
    sync::{mpsc, Notify},
    time::{sleep_until, Instant},
};

const TURN: Duration = Duration::from_millis(TURN_MS as u64);
const WAIT: Duration = Duration::from_secs(120);

use crate::iced_ui::hud::remote::{Presentation, Query};

pub(super) enum Input {
    Interface(Box<Query>),
    Orders(Vec<Order>),
    Pause(bool),
}

/// The last frame wins while the player is minimized. Terrain and geometry
/// are incremental and must survive until the graphics thread takes them.
#[derive(Default)]
pub(super) struct Display {
    pub assets: Option<Assets>,
    pub frame: Option<(Response, Vec<u8>)>,
    pub interface: Option<Presentation>,
    pub paused: bool,
    pub finished: bool,
    pub error: Option<String>,
    pub pt: u32,
    pub checksum: u32,
    pub inputs: u32,
}

impl Display {
    fn push(&mut self, mut state: Response, mut models: Vec<u8>) {
        self.pt = state.frame.pt;
        self.checksum = state.frame.checksum;
        self.inputs = state.frame.inputs;
        if let Some((mut before, mut geometry)) = self.frame.take() {
            state.terrain = state.terrain.or(before.terrain);
            before.models.append(&mut state.models);
            state.models = before.models;
            geometry.append(&mut models);
            models = geometry;
            before.frame.notices.append(&mut state.frame.notices);
            before.frame.notices.truncate(16);
            state.frame.notices = before.frame.notices;
            state.frame.flare = state.frame.flare.or(before.frame.flare);
        }
        self.frame = Some((state, models));
    }
}

#[derive(Default)]
pub(in crate::iced_ui) struct Chat {
    pub received: u64,
    pub incoming: Vec<(String, String, bool)>,
    pub outgoing: Vec<crate::iced_ui::chat_input::MatchLine>,
}

pub(in crate::iced_ui) struct Session {
    pub chat: Mutex<Chat>,
    pub game: Id,
    pub opponent: String,
    pub(super) display: Mutex<Display>,
    input: mpsc::Sender<Input>,
    leave: AtomicBool,
    cancel: Notify,
}

impl Session {
    pub(in crate::iced_ui) fn begin(
        handle: NetHandle,
        server: Url,
        launch: Launch,
        start: NewGame,
        opponent: String,
    ) -> Result<Arc<Self>, String> {
        files::check_launch(&server, &launch)?;
        let (input, rx) = mpsc::channel(64);
        let session = Arc::new(Self {
            chat: Default::default(),
            game: launch.game_id.clone(),
            opponent,
            display: Mutex::default(),
            input,
            leave: AtomicBool::new(false),
            cancel: Notify::new(),
        });
        let owner = session.clone();
        std::thread::Builder::new()
            .name("crossplay".into())
            .spawn(move || {
                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    handle.block_on(async {
                        tokio::select! {
                            _ = owner.cancel.notified() => Ok(()),
                            game = owner.run(&server,launch,start,rx) => game,
                        }
                    })
                }))
                .unwrap_or_else(|_| Err("Could not run the selected game.".to_owned()));
                if let Err(message) = result {
                    eprintln!("lobby: crossplay: {message}");
                    owner.display.lock().error = Some(message);
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(session)
    }

    pub(super) fn send(&self, input: Input) -> Result<(), String> {
        self.input.try_send(input).map_err(|_| "Could not send the game command.".to_owned())
    }

    pub(in crate::iced_ui) fn exit(&self) {
        self.leave.store(true, Ordering::Release);
        self.cancel.notify_one();
    }

    pub(in crate::iced_ui) fn leaving(&self) -> bool {
        self.leave.load(Ordering::Acquire)
    }

    async fn run(
        &self,
        server: &Url,
        launch: Launch,
        start: NewGame,
        mut rx: mpsc::Receiver<Input>,
    ) -> Result<(), String> {
        let seat = launch.peer;
        let peers = (start.guests.len() + 1) as u16;
        let mut duel =
            Duel::new(seat, peers, ee_match_api::duel::fingerprint(&start))?.with_computers(start.has_computers());
        let connect =
            async { RelayConnection::open(&launch, RelayOptions::default()).await.map_err(|e| e.to_string()) };
        let (mut relay, assets) = tokio::try_join!(connect, files::load(server))?;
        let mut game = Simulation::new(start, seat as u8)?;
        self.display.lock().assets = Some(assets);
        let mut turn = None::<Turn>;
        let mut orders = Vec::new();
        let mut paused = false;
        let mut now = Instant::now();
        let mut deadline = now + WAIT;
        loop {
            let due = turn.as_ref().is_some_and(|t| !paused || !t.result.is_empty());
            let update = tokio::select! {
                event=relay.recv() => match event {
                    Some(RelayEvent::PeerJoined(id)) => duel.joined(id)?,
                    Some(RelayEvent::Data {channel:StreamChannel::Game,peer,bytes}) => duel.receive(peer, &bytes)?,
                    Some(RelayEvent::PeerLeft(_)) => return Err("A player disconnected.".into()),
                    Some(RelayEvent::Closed(_)) | None => return Err("Connection to the game closed.".into()),
                    _ => return Err("Unexpected game connection.".into()),
                },
                input=rx.recv() => match input {
                    Some(Input::Interface(query))=>{
                        let shown = game.interface(*query)?;
                        self.display.lock().interface = Some(shown);
                        continue;
                    }
                    Some(Input::Pause(value))=>duel.pause(value)?,
                    Some(Input::Orders(mut batch))=>{
                        if orders.len()+batch.len()>256 {
                            return Err("Too many queued orders.".into());
                        }
                        orders.append(&mut batch);
                        continue;
                    }
                    None=>return Ok(()),
                },
                _=sleep_until(now),if due=>{
                    let mut proposal=turn.take().expect("ready turn");
                    if proposal.result.is_empty(){
                        proposal.orders=orders.drain(..orders.len().min(64)).collect();
                    }
                    now=Instant::now()+TURN;
                    duel.propose(proposal)?
                }
                _=sleep_until(deadline),if !paused=>return Err("Timed out waiting for the other players.".into()),
            };
            let Update { packets, start, advance, pause, finished } = update;
            for (peer, bytes) in packets {
                relay.send(StreamChannel::Game, peer, &bytes).await.map_err(|e| e.to_string())?;
            }
            if let Some(value) = pause {
                paused = value;
                self.display.lock().paused = value;
                deadline = Instant::now() + WAIT;
            }
            if finished {
                self.display.lock().finished = true;
                relay.close().await;
                return Ok(());
            }
            let request = if start {
                Some(Request {
                    players: Some(vec![vec![]; peers as usize]),
                    map: true,
                    draw: true,
                    ..Default::default()
                })
            } else {
                advance
            };
            if let Some(request) = request {
                let (reply, models) = game.step(request)?;
                let frame = &reply.frame;
                if !frame.result.is_empty() {
                    now = Instant::now();
                }
                turn = Some(Turn {
                    pt: frame.pt,
                    checksum: frame.checksum,
                    inputs: frame.inputs,
                    result: frame.result.clone(),
                    orders: Vec::new(),
                });
                self.display.lock().push(reply, models);
                deadline = Instant::now() + WAIT;
            }
        }
    }
}

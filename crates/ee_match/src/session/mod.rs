//! The same local match authority in the browser worker and the desktop game.
pub mod models;
mod orders;
pub use orders::visible as visible_target;
mod presentation;
mod technology;
pub use technology::choice as production_choice;

use crate::catalog::Catalog;
use ee_match_api::{Order, Request, Response};
use ee_sim::{
    ai::{llm::ReplyReplay, manifest::Entry},
    ids::PlayerId,
    netmsg::batch::TickHeader,
    units::{
        physics_tick::CivNotice,
        tick_driver::offline::{Batch, Scripts},
        world_save::NativeSession,
    },
};
#[cfg(target_os = "emscripten")]
use std::fs;
use std::{collections::BTreeMap, path::Path};

pub type Civilizations = BTreeMap<Vec<u8>, ee_sim::tech::civ_file::Civilization>;

// Portable saves restore the simulation rules. The original setup UI and
// its scratch options can be gone by the time this session is opened.
pub fn rules(world: &ee_sim::World) -> &ee_sim::app::options_fields::EeAppOptionsFields {
    world.standalone_options.as_ref().unwrap_or(&world.game_options.fields)
}

/// The game crate owns localization and Iced. Snapshot its report on the
/// simulation thread without introducing a dependency on a windowing system.
pub type ScoreReport = Box<dyn FnOnce(&mut NativeSession, PlayerId, &str) -> Result<serde_json::Value, String>>;

/// The simulation process hosts the regular desktop UI model. The renderer
/// can query it while paused without advancing a tick or recording input.
pub type Interface = Box<
    dyn FnMut(
        &mut NativeSession,
        PlayerId,
        serde_json::Value,
        &mut models::Library,
    ) -> Result<serde_json::Value, String>,
>;

/// A desktop diplomacy message with its optional resolved manifest id.
pub struct Negotiation {
    pub command: ee_sim::controls::Command,
    pub ai: Option<&'static [u8]>,
}

/// Operations that need the live manifest, localization or Iced.
pub struct Host {
    pub engines: &'static [Entry],
    pub interface: Interface,
    pub tables: fn() -> std::sync::Arc<ee_data::tables::SimulationData>,
    pub terrain: fn(&ee_sim::World) -> ee_match_api::Terrain,
    pub civilizations: fn(&ee_sim::World) -> Civilizations,
    pub diplomacy: fn(&ee_sim::World, PlayerId, ee_match_api::Diplomacy) -> Result<Negotiation, &'static str>,
}

pub struct Game {
    host: Host,
    report: Option<ScoreReport>,
    final_frame: Option<Box<ee_match_api::Frame>>,
    civilizations: Civilizations,
    models: models::Library,
    session: NativeSession,
    viewer: PlayerId,
    peers: Option<Vec<PlayerId>>,
    replies: ReplyReplay,
    pending: Vec<CivNotice>,
    flare: Option<[i32; 2]>,
    restore_note: Option<String>,
    sequence: u8,
    result: String,
    history: Vec<(u8, Vec<Order>)>,
    legacy_turns: usize,
}

impl Game {
    /// Local generation is the normal start. A user checkpoint can resume
    /// directly, or reconstruct the same game from its seed and command log.
    pub fn start(
        root: &Path,
        seed: u32,
        checkpoint: Option<&[u8]>,
        seat: Option<u8>,
        report: ScoreReport,
        generate: impl FnOnce() -> Result<ee_sim::World, String>,
        host: Host,
    ) -> Result<Self, String> {
        if seat.is_some_and(|n| u16::from(n) >= ee_match_api::duel::MAX_PEERS || checkpoint.is_some()) {
            return Err("A network match needs a valid seat and a new game".into());
        }
        let saved = checkpoint.map(Save::read).transpose()?;
        let mut restore_note = None;
        let restored = saved.as_ref().and_then(|s| {
            if s.archive.is_empty() {
                return None;
            }
            s.restore(|| {
                let catalog = Catalog::for_game(root, &(host.tables)());
                let mut world = catalog.world();
                world.world_record.unit_improvements_allowed = true;
                catalog.ai.install(&mut world, seed);
                world
            })
            .map_err(|reason| {
                restore_note = Some(format!("Restored from recorded commands ({reason})."));
            })
            .ok()
        });
        let replay = restored.is_none();
        let (session, peers) = if let Some(session) = restored {
            (session, None)
        } else {
            NativeSession::from_generated(generate()?, seat.is_some())?
        };
        // Both peers and restored humans verify presets against the exact
        // catalog used by the AI, including the mod's ordered upgrades.
        let civilizations = session.inspect(host.civilizations);
        let me = match (&peers, seat) {
            (Some(players), Some(index)) => *players.get(usize::from(index)).ok_or("Invalid network player")?,
            _ => session.local_player().ok_or("No local seat")?,
        };
        if !session.inspect(|world| world.player(me).is_some_and(|p| p.is_human() && !p.rts.observer_mode)) {
            return Err("The game has no playable human seat".into());
        }
        let mut game = Self {
            report: Some(report),
            host,
            final_frame: None,
            models: models::Library::new(&root.join("Models"))?,
            civilizations,
            session,
            viewer: me,
            peers,
            replies: ReplyReplay::default(),
            pending: Vec::new(),
            restore_note,
            sequence: 0,
            flare: None,
            history: Vec::new(),
            legacy_turns: saved.as_ref().map_or(0, |s| s.legacy_turns),
            result: String::new(),
        };
        if let Some(saved) = saved {
            if replay {
                // The first locally generated games omitted civilization
                // bonuses and timer messages. Reproduce only that recorded
                // prefix, even after a player continues and saves again.
                let (legacy, current) = saved.history.split_at(game.legacy_turns);
                let choices = std::mem::take(&mut game.civilizations);
                for (ticks, orders) in legacy {
                    game.advance(*ticks, &[(game.viewer, orders)])?;
                    game.pending.clear();
                }
                game.civilizations = choices;
                for (ticks, orders) in current {
                    game.advance(*ticks, &[(game.viewer, orders)])?;
                }
            } else {
                game.sequence = saved.sequence;
            }
            if !saved.matches(&game.session) || game.sequence != saved.sequence {
                return Err("Saved simulation checksum mismatch".into());
            }
            if !replay {
                game.pending = saved.pending;
            }
            game.history = saved.history;
        }
        Ok(game)
    }

    #[cfg(target_os = "emscripten")]
    fn save(&self) -> Result<Option<String>, String> {
        // Not every transient order supports portable serialization. Keep exact
        // tick boundaries and accepted UI requests as an independent recovery path.
        let sample = self.session.sample();
        // Civilization timer events are queued after the simulation step. Keep
        // just those two event types, never an arbitrary privileged host packet.
        let (mut bytes, fallback) = match self.session.portable_checkpoint() {
            Ok(bytes) => (bytes, None),
            Err(_) if self.session.sample() != sample => return Err("The simulation changed during save".into()),
            Err(reason) => (Vec::new(), Some(reason.to_owned())),
        };
        let pending = self.pending.iter().map(|n| *n == CivNotice::Warning).collect::<Vec<_>>();
        let header = serde_json::to_vec(&(
            self.session.transport_counters(),
            self.sequence,
            [sample.completed, sample.oos, sample.rng, sample.ai, self.session.processed_inputs()],
            &self.history,
            self.legacy_turns,
            pending,
        ))
        .map_err(|e| e.to_string())?;
        bytes.extend_from_slice(&header);
        bytes.extend((header.len() as u32).to_le_bytes());
        bytes.extend(b"EEWB4");
        fs::write("/checkpoint.bin", bytes).map_err(|e| e.to_string())?;
        Ok(fallback)
    }

    fn cheats_enabled(&self) -> bool {
        self.peers.is_none() && self.session.inspect(|world| rules(world).cheat_codes)
    }

    fn advance(&mut self, ticks: u8, batches: &[(PlayerId, &[Order])]) -> Result<Vec<String>, String> {
        let mut notes = Vec::new();
        let mut packets = Vec::new();
        let mut next_speed = None;
        self.flare = None;
        let cheats_enabled = self.cheats_enabled();
        // Each copy resolves the same commands against the same pre-turn
        // world. Neither an order nor the viewing perspective can set its sender.
        for &(player, orders) in batches {
            if self.peers.is_some()
                && self.session.inspect(|world| world.player(player).is_none_or(|p| p.saved.game_result != 0))
            {
                continue;
            }
            let mut chose = false;
            for order in orders {
                self.sequence = self.sequence % 254 + 1;
                if order.kind == "diplomacy" {
                    if let Some(action) = order.diplomacy {
                        if self.peers.is_some() && matches!(action, ee_match_api::Diplomacy::Computer { .. }) {
                            continue;
                        }
                        match self.session.inspect(|world| {
                            orders::Packet::diplomacy(world, player, action, &self.host, self.sequence)
                        }) {
                            Ok(commands) => packets.extend(commands),
                            Err(note) if player == self.viewer => notes.push(note.to_owned()),
                            Err(_) => {}
                        }
                    }
                    continue;
                }
                if self.peers.is_some() && matches!(order.kind.as_str(), "attack-all" | "attack-enemies") {
                    continue;
                }
                if order.kind == "cheat" && !cheats_enabled {
                    continue;
                }
                if matches!(order.kind.as_str(), "speed-up" | "speed-down") {
                    // The operating system clock continues at 40 Hz. Only a verified simulation
                    // message changes the game clock. Never accept speed edits from a relay peer.
                    if self.peers.is_none() {
                        self.session.inspect(|world| {
                            use ee_sim::netmsg::bodies::GameSpeed;
                            if rules(world).lock_speed {
                                return;
                            }
                            let speed = next_speed.unwrap_or_else(|| GameSpeed::current(world));
                            let next = GameSpeed::key(world, speed, order.kind == "speed-up");
                            if let Ok(commands) = orders::Packet::speed(world, player, next, self.sequence) {
                                packets.extend(commands);
                                next_speed = Some(next);
                                if next != speed {
                                    notes.push(GameSpeed::notice(next));
                                }
                            }
                        });
                    }
                    continue;
                }
                match self
                    .session
                    .inspect(|world| orders::encode(world, player, order, self.sequence, &self.civilizations))
                {
                    Ok(commands) => {
                        if order.kind == "flare" && self.viewer != player {
                            // Resolve from the live sender's alliance list. The
                            // opponent cannot choose who gets a notification.
                            let allied = self.session.inspect(|world| {
                                world.player(player).zip(world.player(self.viewer)).is_some_and(|(from, to)| {
                                    ee_sim::world::PlayerView::from_player(from).allies().contains(&to.handle())
                                })
                            });
                            if allied {
                                self.flare = Some(order.at.map(|v| v as i32))
                            }
                        }
                        // Grants are validated before this turn is applied. Never
                        // approve multiple purchases against the same balance.
                        if order.kind == "civilization" && std::mem::replace(&mut chose, true) {
                            continue;
                        }
                        packets.extend(commands)
                    }
                    Err(note) if player == self.viewer => notes.push(note.to_string()),
                    Err(_) => {}
                }
            }
        }
        if self.result.is_empty() && (ticks > 0 || !packets.is_empty()) {
            // Desktop puts clock notifications on the next input batch.
            // A redraw or a save alone must not consume a pending message.
            let pending = self.pending.drain(..).map(orders::Packet::civilization_timer).collect::<Vec<_>>();
            let supplements = pending.iter().chain(&packets).map(orders::Packet::supplement).collect::<Vec<_>>();
            let mut messages = pending.iter().chain(&packets).map(orders::Packet::message).collect::<Vec<_>>();
            let header = TickHeader { inputs: messages.len() as u32, ticks, speed_divisor: 40 };
            let mut batch = Some(Batch { header, messages: &mut messages, ticks_per_second: 40, cheats_enabled });
            for _ in 0..ticks.max(1) {
                let scripts = Scripts {
                    catalog: self.host.engines,
                    civilizations: &self.civilizations,
                    replies: &mut self.replies,
                };
                // Supplementary fields belong to the input batch, which runs
                // once even when the host advances several ticks at a time.
                let fields = if batch.is_some() { supplements.as_slice() } else { &[] };
                let step = self.session.step(batch.take(), scripts, Default::default(), fields, None);
                let outcome = step.tick.map_err(|e| format!("Simulation stopped: {e:?}"))?;
                if ticks > 0 && outcome.is_none() {
                    return Err("Unexpected end of simulation batch".into());
                }
                if let Some(notice) = outcome.and_then(|step| step.civilization.notice) {
                    self.pending.push(notice);
                }
                let result = self.session.inspect(|world| {
                    let outcome = |id| world.player(id).map_or(0, |p| p.saved.game_result);
                    let mine = outcome(self.viewer);
                    // An eliminated human keeps running lockstep while the
                    // remaining teams fight. All peers stop on the same tick.
                    if self.peers.as_ref().is_some_and(|peers| peers.iter().any(|&id| outcome(id) == 0)) {
                        return 0;
                    }
                    mine
                });
                if result != 0 {
                    self.result = match result {
                        1 => "Victory",
                        2 => "Defeat",
                        _ => "Draw",
                    }
                    .into();
                    break;
                }
            }
        }
        Ok(notes)
    }

    pub fn step(&mut self, mut request: Request) -> Result<Response, String> {
        // Publishing the desktop scores consumes random draws and updates
        // the statistics. The last playable frame predates those changes.
        if let Some(frame) = &self.final_frame {
            return Ok(Response { frame: (**frame).clone(), ..Default::default() });
        }
        let mut notes = match (&self.peers, request.players) {
            (None, None) => {
                request.orders.truncate(64);
                let notes = self.advance(request.ticks, &[(self.viewer, &request.orders)])?;
                if request.ticks > 0 || !request.orders.is_empty() {
                    self.history.push((request.ticks, request.orders));
                }
                notes
            }
            (Some(seats), Some(players))
                if request.orders.is_empty()
                    && players.len() == seats.len()
                    && players.iter().all(|orders| orders.len() <= 64)
                    && !request.save =>
            {
                let batches = seats.iter().copied().zip(players.iter().map(Vec::as_slice)).collect::<Vec<_>>();
                self.advance(request.ticks, &batches)?
            }
            _ => return Err("Incorrect command batch for this match".into()),
        };
        let mut response = presentation::snapshot(&self.session, self.viewer, request.map.then_some(self.host.terrain));
        if request.draw {
            self.models.visible(&mut response);
        }
        if let Some(note) = self.restore_note.take() {
            notes.push(note);
        }
        #[cfg(target_os = "emscripten")]
        if request.save && self.result.is_empty() {
            match self.save() {
                Ok(reason) => response.frame.save_fallback = reason,
                Err(error) => notes.push(format!("Unable to save: {error}")),
            }
        }
        response.frame.result = self.result.clone();
        response.frame.cheats_enabled = self.cheats_enabled();
        if !self.result.is_empty() {
            self.final_frame = Some(Box::new(response.frame.clone()));
            if let Some(report) = self.report.take() {
                response.frame.summary = Some(report(&mut self.session, self.viewer, &self.result)?);
            }
        }
        response.frame.flare = self.flare.take();
        response.frame.notices = notes;
        Ok(response)
    }

    /// Newly visible geometry belongs to the renderer until the match ends.
    pub fn take_models(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.models.bytes)
    }

    pub fn reply(&mut self, bytes: &[u8]) -> Vec<u8> {
        let dispatch = |mut request: Request| {
            if let Some(input) = request.interface.take() {
                if request.ticks != 0
                    || request.players.is_some()
                    || !request.orders.is_empty()
                    || request.save
                    || request.map
                    || request.draw
                {
                    return Err("A form request cannot carry simulation input".to_owned());
                }
                let output = (self.host.interface)(&mut self.session, self.viewer, input, &mut self.models)?;
                return serde_json::to_vec(&serde_json::json!({"interface":output})).map_err(|e| e.to_string());
            }
            serde_json::to_vec(&self.step(request)?).map_err(|e| e.to_string())
        };
        match serde_json::from_slice(bytes).map_err(|e| e.to_string()).and_then(dispatch) {
            Ok(response) => response,
            Err(error) => serde_json::to_vec(&serde_json::json!({"error":error})).unwrap(),
        }
    }
}

struct Save<'a> {
    counters: [u32; 8],
    sequence: u8,
    sample: [u32; 5],
    history: Vec<(u8, Vec<Order>)>,
    legacy_turns: usize,
    archive: &'a [u8],
    pending: Vec<CivNotice>,
}

impl<'a> Save<'a> {
    fn read(bytes: &'a [u8]) -> Result<Self, String> {
        let (data, version) = bytes.split_last_chunk::<5>().ok_or("Empty save")?;
        let (data, len) = data.split_last_chunk::<4>().ok_or("Empty save")?;
        let header = data.len().checked_sub(u32::from_le_bytes(*len) as usize).ok_or("Truncated save")?;
        let (archive, header) = data.split_at(header);
        let mut pending = vec![];
        let (counters, sequence, sample, history, legacy_turns) = match version {
            b"EEWB2" => {
                let (counters, sequence, sample, history) =
                    serde_json::from_slice::<(_, _, _, Vec<_>)>(header).map_err(|e| e.to_string())?;
                let turns = history.len();
                (counters, sequence, sample, history, turns)
            }
            b"EEWB3" => serde_json::from_slice(header).map_err(|e| e.to_string())?,
            b"EEWB4" => {
                let (counters, sequence, sample, history, turns, warnings) =
                    serde_json::from_slice::<(_, _, _, _, _, Vec<bool>)>(header).map_err(|e| e.to_string())?;
                if !matches!(
                    warnings.as_slice(),
                    [] | [true] | [false] | [true, true] | [true, false] | [true, true, false]
                ) {
                    return Err("Invalid civilization timer queue".into());
                }
                pending.extend(
                    warnings.into_iter().map(|warning| if warning { CivNotice::Warning } else { CivNotice::Expired }),
                );
                (counters, sequence, sample, history, turns)
            }
            _ => return Err("Unknown save format".into()),
        };
        if legacy_turns > history.len() {
            return Err("Invalid save history".into());
        }
        Ok(Self { counters, sequence, sample, history, legacy_turns, archive, pending })
    }

    fn matches(&self, session: &NativeSession) -> bool {
        let n = session.sample();
        self.sample == [n.completed, n.oos, n.rng, n.ai, session.processed_inputs()]
    }

    fn restore(&self, world: impl FnOnce() -> ee_sim::World) -> Result<NativeSession, &'static str> {
        let session = NativeSession::from_portable(world(), self.archive, self.counters)?;
        if !self.matches(&session) {
            return Err("checkpoint checksum mismatch");
        }
        Ok(session)
    }
}

#[cfg(test)]
mod save_tests;

/// The host sends input batches through the worker's private in-memory FS.
#[cfg(target_os = "emscripten")]
pub fn run_browser(mut game: Game) {
    emscripten_functions::emscripten::set_main_loop(
        move || {
            let Ok(bytes) = fs::read("/request.json") else { return };
            fs::remove_file("/request.json").unwrap();
            fs::write("/reply.json", game.reply(&bytes)).unwrap();
            let models = game.take_models();
            if !models.is_empty() {
                fs::write("/models.bin", models).unwrap();
            }
            println!("REPLY");
        },
        60,
        false,
    );
    println!("READY");
}

//! The local match authority for one browser worker.
#[path = "../../ee_sim/examples/support/native_catalog.rs"]
mod native_catalog;

mod models;
mod orders;
mod presentation;
mod technology;

use ee_sim::{
    ai::llm::ReplyReplay,
    netmsg::batch::TickHeader,
    units::{
        tick_driver::offline::Batch,
        world_save::{NativeChunks, NativeSession},
    },
};
use ee_web_api::{Order, Request, Response};
use native_catalog::Catalog;
use std::{fs, path::Path};

struct Game {
    catalog: Catalog,
    models: models::Library,
    session: NativeSession,
    replies: ReplyReplay,
    sequence: u8,
    result: String,
    history: Vec<(u8, Vec<Order>)>,
}

impl Game {
    fn open(root: &Path, save: &Path, checkpoint: Option<&[u8]>) -> Result<Self, String> {
        let bytes = fs::read(save).map_err(|e| e.to_string())?;
        let chunks = NativeChunks::read(&bytes)?;
        let catalog = Catalog::read(root);
        let world = || {
            let mut w = catalog.world();
            // NativeSession carries the simulation. These EE-SIM starts use
            // the normal skirmish UI rule from the desktop world constructor.
            w.world_record.unit_improvements_allowed = true;
            catalog.ai.install(&mut w, chunks.seed);
            w
        };
        let saved = checkpoint.map(Save::read).transpose()?;
        let restored = saved.as_ref().and_then(|s| s.restore(world));
        let replay = restored.is_none();
        let session = if let Some(session) = restored {
            session
        } else {
            let setup = chunks.prepare(world(), &catalog.objects, &catalog.tech, &catalog.engines, false)?;
            setup.into_session(Default::default())?
        };
        let me = session.local_player().ok_or("No local seat")?;
        if !session.inspect(|world| world.player(me).is_some_and(|p| p.is_human() && !p.rts.observer_mode)) {
            return Err("This scenario has no playable human seat".into());
        }
        let mut game = Self {
            models: models::Library::new(&root.join("Models"))?,
            catalog,
            session,
            replies: ReplyReplay::default(),
            sequence: 0,
            history: Vec::new(),
            result: String::new(),
        };
        if let Some(saved) = saved {
            if replay {
                for (ticks, orders) in &saved.history {
                    game.advance(*ticks, orders)?;
                }
            } else {
                game.sequence = saved.sequence;
            }
            if !saved.matches(&game.session) || game.sequence != saved.sequence {
                return Err("Saved simulation checksum mismatch".into());
            }
            game.history = saved.history;
        }
        Ok(game)
    }

    #[cfg(target_os = "emscripten")]
    fn save(&self) -> Result<(), String> {
        // Not every transient order supports portable serialization. Keep exact
        // tick boundaries and accepted UI requests as an independent recovery path.
        let sample = self.session.sample();
        let mut bytes = self.session.portable_checkpoint().unwrap_or_default();
        let header = serde_json::to_vec(&(
            self.session.transport_counters(),
            self.sequence,
            [sample.completed, sample.oos, sample.rng, sample.ai, self.session.processed_inputs()],
            &self.history,
        ))
        .map_err(|e| e.to_string())?;
        bytes.extend_from_slice(&header);
        bytes.extend((header.len() as u32).to_le_bytes());
        bytes.extend(b"EEWB2");
        fs::write("/checkpoint.bin", bytes).map_err(|e| e.to_string())
    }

    fn advance(&mut self, ticks: u8, orders: &[Order]) -> Result<Vec<String>, String> {
        let me = self.session.local_player().ok_or("No local player")?;
        let mut notes = Vec::new();
        let mut packets = Vec::new();
        for order in orders {
            self.sequence = self.sequence % 254 + 1;
            match self.session.inspect(|world| orders::encode(world, me, order, self.sequence)) {
                Ok(commands) => packets.extend(commands),
                Err(note) => notes.push(note.to_string()),
            }
        }
        if self.result.is_empty() && (ticks > 0 || !packets.is_empty()) {
            let mut messages = packets.iter().map(orders::Packet::message).collect::<Vec<_>>();
            let header = TickHeader { inputs: messages.len() as u32, ticks, speed_divisor: 40 };
            let mut batch =
                Some(Batch { header, messages: &mut messages, ticks_per_second: 40, cheats_enabled: false });
            for _ in 0..ticks.max(1) {
                let scripts = self.catalog.ai.scripts(&self.catalog.engines, &mut self.replies);
                let step = self.session.step(batch.take(), scripts, Default::default(), &[], None);
                let outcome = step.tick.map_err(|e| format!("Simulation stopped: {e:?}"))?;
                if ticks > 0 && outcome.is_none() {
                    return Err("Unexpected end of simulation batch".into());
                }
                let result = self.session.inspect(|world| world.player(me).map_or(0, |p| p.saved.game_result));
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

    fn step(&mut self, mut request: Request) -> Result<Response, String> {
        request.orders.truncate(64);
        let notes = self.advance(request.ticks, &request.orders)?;
        if request.ticks > 0 || !request.orders.is_empty() {
            self.history.push((request.ticks, request.orders));
        }
        let mut response = presentation::snapshot(&self.session, request.map);
        if request.draw {
            self.models.visible(&mut response);
        }
        #[cfg(target_os = "emscripten")]
        let mut notes = notes;
        #[cfg(target_os = "emscripten")]
        if request.save && self.result.is_empty() {
            if let Err(error) = self.save() {
                notes.push(format!("Unable to save: {error}"))
            }
        }
        response.frame.result = self.result.clone();
        response.frame.notices = notes;
        Ok(response)
    }

    fn reply(&mut self, bytes: &[u8]) -> Vec<u8> {
        let result = serde_json::from_slice(bytes).map_err(|e| e.to_string()).and_then(|request| self.step(request));
        match result {
            Ok(response) => serde_json::to_vec(&response).unwrap(),
            Err(error) => serde_json::to_vec(&serde_json::json!({"error":error})).unwrap(),
        }
    }
}

struct Save<'a> {
    counters: [u32; 8],
    sequence: u8,
    sample: [u32; 5],
    history: Vec<(u8, Vec<Order>)>,
    archive: &'a [u8],
}

impl<'a> Save<'a> {
    fn read(bytes: &'a [u8]) -> Result<Self, String> {
        let data = bytes.strip_suffix(b"EEWB2").ok_or("Unknown save format")?;
        let (data, len) = data.split_last_chunk::<4>().ok_or("Empty save")?;
        let header = data.len().checked_sub(u32::from_le_bytes(*len) as usize).ok_or("Truncated save")?;
        let (archive, header) = data.split_at(header);
        let (counters, sequence, sample, history) = serde_json::from_slice(header).map_err(|e| e.to_string())?;
        Ok(Self { counters, sequence, sample, history, archive })
    }

    fn matches(&self, session: &NativeSession) -> bool {
        let n = session.sample();
        self.sample == [n.completed, n.oos, n.rng, n.ai, session.processed_inputs()]
    }

    fn restore(&self, world: impl FnOnce() -> ee_sim::World) -> Option<NativeSession> {
        if self.archive.is_empty() {
            return None;
        }
        NativeSession::from_portable(world(), self.archive, self.counters).ok().filter(|s| self.matches(s))
    }
}

#[cfg(target_os = "emscripten")]
fn main() -> Result<(), String> {
    ee_base::plat_core::sim::set_driver_paths("/", "/config.yaml");
    ee_base::util::strings::initialize_language().map_err(|e| e.to_string())?;
    let mut game = {
        let checkpoint = fs::read("/resume.bin").ok();
        let _ = fs::remove_file("/resume.bin");
        Game::open(Path::new("/Data"), Path::new("/game.ees"), checkpoint.as_deref())?
    };
    emscripten_functions::emscripten::set_main_loop(
        move || {
            let Ok(bytes) = fs::read("/request.json") else { return };
            fs::remove_file("/request.json").unwrap();
            fs::write("/reply.json", game.reply(&bytes)).unwrap();
            if !game.models.bytes.is_empty() {
                fs::write("/models.bin", &game.models.bytes).unwrap();
                game.models.bytes.clear();
            }
            println!("REPLY");
        },
        60,
        false,
    );
    println!("READY");
    Ok(())
}

#[cfg(not(target_os = "emscripten"))]
fn main() -> Result<(), String> {
    // Use the same stack reserve as the worker for large native load records.
    std::thread::Builder::new()
        .stack_size(16 << 20)
        .spawn(|| {
            use std::io::{self, BufRead, Write};
            let args = std::env::args_os().skip(1).collect::<Vec<_>>();
            let [data, save] = args.as_slice() else { return Err(String::from("Usage: ee_web_sim DATA SAVE")) };
            let mut game = Game::open(Path::new(data), Path::new(save), None)?;
            let mut out = io::stdout().lock();
            for line in io::stdin().lock().lines() {
                let bytes = game.reply(line.map_err(|e| e.to_string())?.as_bytes());
                out.write_all(&bytes)
                    .and_then(|_| out.write_all(b"\n"))
                    .and_then(|_| out.flush())
                    .map_err(|e| e.to_string())?;
            }
            Ok(())
        })
        .map_err(|e| e.to_string())?
        .join()
        .map_err(|_| "Simulation panicked".to_string())?
}

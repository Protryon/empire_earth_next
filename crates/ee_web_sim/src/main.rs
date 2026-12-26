//! The local match authority for one browser worker.
#[path = "../../ee_sim/examples/support/native_catalog.rs"]
mod native_catalog;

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
use ee_web_api::{Request, Response};
use native_catalog::Catalog;
use std::{fs, path::Path};

struct Game {
    catalog: Catalog,
    session: NativeSession,
    replies: ReplyReplay,
    sequence: u8,
    result: String,
}

impl Game {
    fn open(root: &Path, save: &Path) -> Result<Self, String> {
        let bytes = fs::read(save).map_err(|e| e.to_string())?;
        let chunks = NativeChunks::read(&bytes)?;
        let catalog = Catalog::read(root);
        let mut world = catalog.world();
        catalog.ai.install(&mut world, chunks.seed);
        let setup = chunks.prepare(world, &catalog.objects, &catalog.tech, &catalog.engines, false)?;
        let session = setup.into_session(Default::default())?;
        let me = session.local_player().ok_or("No local seat")?;
        if !session.inspect(|world| world.player(me).is_some_and(|p| p.is_human() && !p.rts.observer_mode)) {
            return Err("This scenario has no playable human seat".into());
        }
        Ok(Self { catalog, session, replies: ReplyReplay::default(), sequence: 0, result: String::new() })
    }

    fn step(&mut self, request: Request) -> Result<Response, String> {
        let me = self.session.local_player().ok_or("No local player")?;
        let mut notes = Vec::new();
        let mut packets = Vec::new();
        for order in request.orders.iter().take(64) {
            self.sequence = self.sequence % 254 + 1;
            match self.session.inspect(|world| orders::encode(world, me, order, self.sequence)) {
                Ok(commands) => packets.extend(commands),
                Err(note) => notes.push(note.to_string()),
            }
        }
        let ticks = request.ticks;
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
        let mut response = presentation::snapshot(&self.session, request.map);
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

#[cfg(target_os = "emscripten")]
fn main() -> Result<(), String> {
    ee_base::plat_core::sim::set_driver_paths("/", "/config.yaml");
    ee_base::util::strings::initialize_language().map_err(|e| e.to_string())?;
    let mut game = Game::open(Path::new("/Data"), Path::new("/game.ees"))?;
    emscripten_functions::emscripten::set_main_loop(
        move || {
            let Ok(bytes) = fs::read("/request.json") else { return };
            fs::remove_file("/request.json").unwrap();
            fs::write("/reply.json", game.reply(&bytes)).unwrap();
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
            let mut game = Game::open(Path::new(data), Path::new(save))?;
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

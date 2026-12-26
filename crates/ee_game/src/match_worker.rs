//! One hosted or local game is an isolated simulation. The browser runs
//! it in a Web Worker and the desktop runs the same code in a child of
//! ee-aoc so neither can change the live menu's globals or preferences.
use crate::{gamecpp::startup::worker, iced_ui::random_map::selection::NewGame};
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Match {
    /// Pre-generator portable saves already contain their entire world.
    #[serde(default)]
    pub start: Option<NewGame>,
    #[serde(default)]
    pub seat: Option<u8>,
    /// The local UI language is independent of the peers' shared game settings.
    #[serde(default)]
    pub language: Option<String>,
}

#[cfg(target_os = "emscripten")]
pub fn browser() -> Result<(), String> {
    use std::{fs, path::Path};
    let data = fs::read("/game.json").map_err(|e| e.to_string())?;
    let input: Match = serde_json::from_slice(&data).map_err(|e| e.to_string())?;
    let checkpoint = fs::read("/resume.bin").ok();
    let _ = fs::remove_file("/resume.bin");
    let game = worker::open(
        Path::new("/"),
        input.start.as_ref(),
        input.seat,
        checkpoint.as_deref(),
        input.language.as_deref(),
    )?;
    ee_web_sim::run_browser(game);
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
pub fn native(binary: bool) -> Result<(), String> {
    // Match the Emscripten stack reserve for large simulation records.
    std::thread::Builder::new()
        .name("match".into())
        .stack_size(16 << 20)
        .spawn(move || serve(binary))
        .map_err(|e| e.to_string())?
        .join()
        .map_err(|_| "The match worker panicked".to_string())?
}

#[cfg(not(target_arch = "wasm32"))]
fn serve(binary: bool) -> Result<(), String> {
    use std::io::{self, BufRead, Write};
    let root = std::env::current_dir().map_err(|e| e.to_string())?;
    let mut commands = io::stdin().lock().lines();
    let header = commands.next().ok_or("Missing match settings")?.map_err(|e| e.to_string())?;
    let input: Match = serde_json::from_str(&header).map_err(|e| e.to_string())?;
    let mut game = worker::open(&root, input.start.as_ref(), input.seat, None, input.language.as_deref())?;
    let mut out = io::stdout().lock();
    for command in commands {
        let response = game.reply(command.map_err(|e| e.to_string())?.as_bytes());
        let models = game.take_models();
        if binary {
            for bytes in [&response, &models] {
                let len = u32::try_from(bytes.len()).map_err(|_| "Match response too large")?;
                out.write_all(&len.to_le_bytes()).and_then(|_| out.write_all(bytes)).map_err(|e| e.to_string())?;
            }
        } else {
            out.write_all(&response).and_then(|_| out.write_all(b"\n")).map_err(|e| e.to_string())?;
        }
        out.flush().map_err(|e| e.to_string())?;
    }
    Ok(())
}

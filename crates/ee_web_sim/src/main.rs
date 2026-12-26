//! Browser worker process and the native JSON replay driver.
use ee_web_sim::Game;
#[cfg(target_os = "emscripten")]
use std::fs;
use std::path::Path;

#[cfg(target_os = "emscripten")]
fn main() -> Result<(), String> {
    ee_base::plat_core::sim::set_driver_paths("/", "/config.yaml");
    ee_base::util::strings::initialize_language().map_err(|e| e.to_string())?;
    let mut game = {
        let checkpoint = fs::read("/resume.bin").ok();
        let _ = fs::remove_file("/resume.bin");
        let seat = fs::read("/seat")
            .ok()
            .map(|bytes| if let [n] = bytes.as_slice() { Ok(*n) } else { Err("Invalid seat") })
            .transpose()?;
        Game::open(Path::new("/Data"), Path::new("/game.ees"), checkpoint.as_deref(), seat)?
    };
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
            let (data, save, seat) = match args.as_slice() {
                [data, save] => (data, save, None),
                [data, save, seat] if seat == "0" || seat == "1" => (data, save, Some(u8::from(seat == "1"))),
                _ => return Err(String::from("Usage: ee_web_sim DATA SAVE [0|1]")),
            };
            let mut game = Game::open(Path::new(data), Path::new(save), None, seat)?;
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

//! `ee-lobby-bot`: a headless lobby player scripted by flags (`--help`). Exit code 0 when every step passed, 1 when
//! one failed, 2 for a bad command line.

use std::io::Write;
use std::process::ExitCode;

fn main() -> ExitCode {
    let options = match ee_lobby_bot::args::parse(std::env::args().skip(1)) {
        Ok(Some(options)) => options,
        Ok(None) => {
            println!("{}", ee_lobby_bot::args::USAGE);
            return ExitCode::SUCCESS;
        }
        Err(why) => {
            eprintln!("ee-lobby-bot: {why}\n\n{}", ee_lobby_bot::args::USAGE);
            return ExitCode::from(2);
        }
    };
    let runtime = match tokio::runtime::Builder::new_multi_thread().enable_all().build() {
        Ok(runtime) => runtime,
        Err(error) => {
            eprintln!("ee-lobby-bot: the runtime: {error}");
            return ExitCode::FAILURE;
        }
    };
    // one line at a time, flushed: the harness reads the lines as they come
    let report = |line: &str| {
        let mut stdout = std::io::stdout().lock();
        let _ = writeln!(stdout, "{line}");
        let _ = stdout.flush();
    };
    match runtime.block_on(ee_lobby_bot::run(&options, &report)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) => ExitCode::FAILURE,
    }
}

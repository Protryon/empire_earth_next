//! The renderer's lines in the game's log, and wgpu's own log sent there.

use std::ffi::CString;
use std::sync::atomic::{AtomicBool, Ordering};

/// The longest line, in bytes.
const LINE_BYTES: usize = 1021;

/// A line in the game's debug output (the harness and the debugger read it) and, with `EE_GX_LOG`, on standard error.
pub fn log_line(line: &str) {
    let mut text = line.replace('\0', " ");
    text.truncate(text.floor_char_boundary(LINE_BYTES));
    text.push('\n');
    if let Ok(text) = CString::new(text) {
        ee_base::plat_core::message::debug_output(&text);
        if std::env::var_os("EE_GX_LOG").is_some() {
            eprint!("{}", text.to_string_lossy());
        }
    }
}

struct WgpuLogger;

impl log::Log for WgpuLogger {
    fn enabled(&self, _: &log::Metadata) -> bool {
        true
    }

    fn log(&self, record: &log::Record) {
        // WGPULogLevel's numbering
        let level = match record.level() {
            log::Level::Error => 1,
            log::Level::Warn => 2,
            log::Level::Info => 3,
            log::Level::Debug => 4,
            log::Level::Trace => 5,
        };
        log_line(&format!("GX: wgpu log {level}: {}", record.args()));
    }

    fn flush(&self) {}
}

static LOGGER: WgpuLogger = WgpuLogger;
static LOGGER_SET: AtomicBool = AtomicBool::new(false);

/// `EE_GX_LOG`: wgpu's log into the game's (backend details of validation errors).
pub(crate) fn install_wgpu_log(level: &str) {
    if !LOGGER_SET.swap(true, Ordering::SeqCst) {
        let _ = log::set_logger(&LOGGER);
    }
    log::set_max_level(match level {
        "debug" => log::LevelFilter::Debug,
        "info" => log::LevelFilter::Info,
        _ => log::LevelFilter::Warn,
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logging_handles_long_and_odd_text() {
        log_line("GX: a short line");
        log_line(&"x".repeat(5000));
        log_line(&"\u{e9}".repeat(5000)); // the cut falls inside a character
        log_line("contains \0 a nul");
    }

    #[test]
    fn the_logger_installs_once() {
        install_wgpu_log("warn");
        install_wgpu_log("debug");
        assert_eq!(log::max_level(), log::LevelFilter::Debug);
        install_wgpu_log("off-ish");
        assert_eq!(log::max_level(), log::LevelFilter::Warn);
    }
}

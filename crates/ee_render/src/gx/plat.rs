//! Renderer access to the winit window, process environment and wgpu log.

use std::ffi::CString;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::gx::gx::Platform;
use crate::gx::modes::DisplayInfo;

use ee_base::plat_winit::{primary_display_logical_size, primary_display_size, GameWindow};

/// `GXLog`: the game's debug output (the harness and the debugger read it) and, with `EE_GX_LOG`, stderr.
pub fn gx_log(line: &str) {
    let mut text = line.replace('\0', " ");
    text.truncate(1021); // the C++'s 1024-byte buffer
    text.push('\n');
    if let Ok(text) = CString::new(text) {
        ee_base::plat_core::message::debug_output(&text);
        if std::env::var_os("EE_GX_LOG").is_some() {
            eprint!("{}", text.to_string_lossy());
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct RealPlatform;

impl Platform for RealPlatform {
    fn env(&self, name: &str) -> Option<String> {
        std::env::var(name).ok()
    }

    fn log(&self, line: &str) {
        gx_log(line);
    }

    fn client_size(&self, window: GameWindow) -> (i32, i32) {
        window.client_size()
    }

    fn display_info(&self) -> DisplayInfo {
        DisplayInfo { logical: primary_display_logical_size(), pixels: primary_display_size() }
    }

    fn now_ms(&self) -> u64 {
        ee_base::plat_core::time::milliseconds64()
    }

    fn now_us(&self) -> u64 {
        static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
        START.get_or_init(std::time::Instant::now).elapsed().as_micros() as u64
    }

    fn sleep_us(&self, microseconds: u64) {
        std::thread::sleep(std::time::Duration::from_micros(microseconds));
    }

    /// `EE_GX_STDERR`: standard error into a file (a bad path leaves it where it was).
    fn redirect_stderr(&self, path: &str) {
        let _ = ee_base::plat_core::message::redirect_stderr(std::path::Path::new(path));
    }

    fn install_wgpu_log(&self, level: &str) {
        install_wgpu_log(level);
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
        gx_log(&format!("GX: wgpu log {level}: {}", record.args()));
    }

    fn flush(&self) {}
}

static LOGGER: WgpuLogger = WgpuLogger;
static LOGGER_SET: AtomicBool = AtomicBool::new(false);

/// `EE_GX_LOG`: wgpu's log into the game's (backend details of validation errors).
fn install_wgpu_log(level: &str) {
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
        gx_log("GX: a short line");
        gx_log(&"x".repeat(5000));
        gx_log("contains \0 a nul");
    }

    #[test]
    fn the_stderr_redirect_tolerates_a_bad_path() {
        RealPlatform.redirect_stderr("/no/such/directory/at/all/here\0"); // a NUL: refused before the OS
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

//! Set Mesa's worker limit for the headless executables before any library
//! can start a thread. Keep the process ID, arguments and inherited streams.
#[cfg(all(unix, not(target_os = "macos")))]
pub fn configure_headless(args: &[String]) {
    use std::os::unix::process::CommandExt;
    if std::env::var_os("LP_NUM_THREADS").is_some()
        || ee_game::gamecpp::posix_main::sim_skip(&args.iter().map(String::as_bytes).collect::<Vec<_>>()) < 0
    {
        return;
    }
    if let Ok(exe) = std::env::current_exe() {
        let error = std::process::Command::new(exe).arg0(&args[0]).args(&args[1..]).env("LP_NUM_THREADS", "1").exec();
        eprintln!("Cannot set Mesa worker limit, continuing with defaults ({error})");
    }
}

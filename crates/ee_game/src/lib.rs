#![recursion_limit = "256"]
//! The game: it joins the other crates into the programs `ee-aoc` and `ee-sim`.

// `c_long`/`c_ulong` are `i32`/`u32` on Windows and `i64`/`u64` on Linux and macOS: a cast or `from` that one data
// model needs is to the same type on the other. The Windows gate keeps both lints; off Windows they would flag
// only those.
#![cfg_attr(not(windows), allow(clippy::unnecessary_cast, clippy::useless_conversion))]
// The unit tests replace game paths with `#[cfg(test)]` stubs, so a parameter the game path passes on (most often
// `sim_world`), or a helper only the game path calls, is unused in the test build only. The game build (`--lib`)
// keeps both lints.
#![cfg_attr(test, allow(unused_variables, dead_code))]

mod graphics_owner;
/// The records that several modules share.
pub mod records;
pub mod rts;
// the Low-Level Engine's network messages
pub mod lle;

/// Installs the panic hook: a Rust panic gives `log` one line, then the process aborts. Call once at startup.
pub fn ee_rust_init(log: impl Fn(&str) + Send + Sync + 'static) -> ee_sim::world::game_hooks::GameSession {
    init_with_owner(log).1
}

/// Initialize a session and return the world that owns its game callbacks.
pub fn init_with_owner(
    log: impl Fn(&str) + Send + Sync + 'static,
) -> (&'static sim_world::WorldCell, ee_sim::world::game_hooks::GameSession) {
    static OWNER: std::sync::OnceLock<sim_world::WorldCell> = std::sync::OnceLock::new();
    let owner = OWNER.get_or_init(|| sim_world::WorldCell::new(graphics_owner::start()));
    let (owner, session) = init_game(owner, log);
    crate::cp_engine::load_manifest(&session.shared.log);
    session.ai.configure_modules(cp_engine::lua_modules());
    (owner, session)
}

/// The game entry keeps the same owner for its startup and shutdown work.
fn init_game(
    owner: &'static sim_world::WorldCell,
    log: impl Fn(&str) + Send + Sync + 'static,
) -> (&'static sim_world::WorldCell, ee_sim::world::game_hooks::GameSession) {
    ee_base::panic::install(log);
    #[cfg(not(test))]
    let session = owner.publish();
    #[cfg(not(test))]
    session.ai.configure(ai_host::inputs());
    owner.update(std::panic::Location::caller(), |sim_world| {
        #[cfg(not(test))]
        if let Some(driver) = sim_driver::driver::driver() {
            session.shared.log.attach_diagnostics(std::io::stderr());
            driver.prepare_recording(owner, &session.shared, sim_world);
        }
        // Rust-owned global objects (was Empire Earth.cpp's EE_CONSTRUCT_GLOBAL; constructed in original link order)
        #[cfg(not(test))]
        gamecpp::global_objects::init_globals(owner, sim_world);
        // The database tree belongs to the active world's technology store.
        ({
            let world = &mut *sim_world;
            let store = world.tech_mut();
            let tree = store.global_tree();
            store.initialize_tree(tree);
        });
    });
    #[cfg(test)]
    let session = Default::default();
    (owner, session)
}

/// The crate ee_app before the restructure.
pub mod app;
pub mod commands;
pub mod editor;
pub mod hud;
pub mod input;
pub mod menu;
mod native_runtime;
pub mod ui_host;
pub mod ui_runtime;
// EE-SIM's driver (TEST ONLY): the headless simulation's options, menus, run, samples and report
pub mod sim_driver;
// the in-process UI fixture (TEST ONLY, EE_TEST_UI): the fixture driver's ui-state file and commands
pub mod fixture;
// the game log (ee/EEGameLog.h): Logs/game-<time>.log's lines
pub mod game_log;
pub mod iced_ui;
pub mod mods;
pub mod restart;
// the computer player's engine per seat and the AI manifest (ee/EECPEngine.h)
pub mod cp_engine;
// port: the computer player menu (the LAN lobby's and Diplomacy's)
pub mod computer_menu;
// startup, saves, sessions and the adapters to the simulation (was the game's own C++ files)...
pub mod gamecpp;
// the tech tree classes' bodies (EETechTree, EETechTreeEpoch and EETechTreeNode)
pub mod tech_tree;

// a player's civilization (EECivilization's bodies) and the wonder victory's countdown (game core round 10, lane D;
// out of gamecpp since the player/tech lane round 1)
pub mod civilization;

// the physics thread's bodies (EEPhysics.cpp's methods; world lane round 1)
pub mod physics;

// the data pre-loading thread's bodies (EEDataPreLoading.cpp; world lane round 1)
pub mod preload;

// the pre-loading thread's media objects' bodies (EEGraphicObject, EEGraphicEffect, EESoundObject, EEMusicObject;
// world lane round 2)
pub mod preload_media;
pub(crate) mod preload_queue;

// a player's campaign progress (EECampaignProgress whole; world lane round 1)
pub mod campaign;
#[cfg(not(test))]
pub(crate) mod campaign_host;
// game-side ownership of the simulation World (Phase 3 WP0)
pub mod sim_world;
// the next engine's host and the seats' engine (was EECPNext.cpp; player/tech round 8)
pub mod ai_host;
// the multiplayer lobby's shell, settings, texts and launched sessions (lobby/mod.rs)
pub mod lobby;
/// The lobby's entry points where the graphics thread's shims name them (rts/graphics.rs).
pub mod won_glue {
    pub use crate::lobby::entry;
}
// direct Rust host ops for the UI test fixture and EE-SIM drivers (TEST ONLY)
pub mod test_fixture;

/// Run `ee-aoc` with process arguments (`argv`, including `argv[0]`).
pub fn run_aoc(args: &[String]) -> i32 {
    restart::remember_start();
    // the session's media (the model cache and the texture library), before any loader or the renderer reaches it
    static OWNER: std::sync::OnceLock<sim_world::WorldCell> = std::sync::OnceLock::new();
    let owner = OWNER.get_or_init(|| sim_world::WorldCell::new(graphics_owner::start()));
    let _driver = owner.graphics_run.driver();
    #[cfg(unix)]
    if gamecpp::posix_main::sim_skip(&args.iter().map(String::as_bytes).collect::<Vec<_>>()) >= 0 {
        return gamecpp::posix_main::run(owner, args);
    }
    install_crash_report();
    let args = args.to_owned();
    ee_base::plat_winit::run(move || run_windowed(owner, &args), rts::graphics::redraw_requested)
}

/// A panic leaves a text file in the game's folder, or beside the user's config.yaml when that folder can't be written.
fn install_crash_report() {
    let folders = [ee_base::plat_core::path::native_data_root().ok(), ee_base::plat_core::config::user_folder()];
    let folders: Vec<_> = folders.into_iter().flatten().collect();
    if ee_game_platform::crash_report::install(gamecpp::entry::ENTRY_COMMIT, &folders).is_none() {
        eprintln!("no folder for crash reports: none will be written");
    }
}

fn run_windowed(owner: &'static sim_world::WorldCell, args: &[String]) -> i32 {
    #[cfg(windows)]
    {
        let cmd = if args.len() > 1 { args[1..].join(" ") } else { String::new() };
        gamecpp::entry::run(owner, &cmd)
    }
    #[cfg(not(windows))]
    {
        gamecpp::posix_main::run(owner, args)
    }
}

/// Run `ee-sim` with process arguments (`argv`, including `argv[0]`).
pub fn run_sim(args: &[String]) -> i32 {
    // the headless session's own media (its model cache; it never draws)
    static OWNER: std::sync::OnceLock<sim_world::WorldCell> = std::sync::OnceLock::new();
    let owner = OWNER.get_or_init(|| sim_world::WorldCell::new(graphics_owner::start()));
    let _driver = owner.graphics_run.driver();
    #[cfg(windows)]
    {
        sim_driver::ffi::sim_main(owner, args)
    }
    #[cfg(not(windows))]
    {
        gamecpp::posix_main::run(owner, args)
    }
}

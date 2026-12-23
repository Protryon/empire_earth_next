#![recursion_limit = "256"]
//! The game's Rust static library. `include/rust/ee_rust.h` is generated from the `extern "C"` items here
//! (`cargo run -p xtask -- cbindgen`).

// `c_long`/`c_ulong` are `i32`/`u32` on Windows and `i64`/`u64` on Linux and macOS: a cast or `from` that one data
// model needs is to the same type on the other. The Windows gate keeps both lints; off Windows they would flag
// only those.
#![cfg_attr(not(windows), allow(clippy::unnecessary_cast, clippy::useless_conversion))]
// The unit tests replace game paths with `#[cfg(test)]` stubs, so a parameter the game path passes on (most often
// `sim_world`), or a helper only the game path calls, is unused in the test build only. The game build (`--lib`)
// keeps both lints.
#![cfg_attr(test, allow(unused_variables, dead_code))]

// the RTS Engine's bodies over one-statement C++ shims (LLE round 8: src/RTS Engine)
mod graphics_owner;
/// The records C++ classes derive from or embed (include/rust/game/records.h, declaring no function).
pub mod records;
pub mod rts;
// the Low-Level Engine's bodies over one-statement C++ shims (LLE round 8)
pub mod lle;

use ee_base as _;
use ee_base as _;
// the Input System's devices (ee_input/src/ffi.rs), called by ISKeyboard and ISMouse and the start-up; its entry
// points import the window layer's PlatMouseSetRelative (absent from a test binary)
#[cfg(not(test))]
use ee_base as _;
// the Error System (ee_error): Filter.txt, ESVerify, the native error, the checksum sets
use ee_base as _;
// the Time Manager (ee_time): TMPoll, TMTimer, the clocks
use ee_base as _;
// the Thread System (ee_ts): the locks, the events, the threads and their registry
use ee_base as _;
// the Utilities (ee_util): UGraph, U2DFractal, the shutdown list
use ee_base as _;
// the string classes' searches and tokenizers (ee_ustring)
use ee_base as _;
// the Graphics Engine's math and the table trigonometry (ee_ge/src/ffi.rs), called by the C++ GE classes and UMath.cpp
use ee_render as _;
// the Graphics Thread's and the camera's math (ee_gfx/src/ffi.rs), called by EECameraControl.cpp
#[cfg(not(test))] // its FFI imports the C++ shim
use ee_audio as _;
#[cfg(not(test))] // its FFI imports the platform layer, absent from a test binary
use ee_net_tcp as _;
use ee_render as _;
#[cfg(not(test))]
use ee_render as _;
#[cfg(not(test))] // its FFI imports the platform layer's window functions (absent from a test binary)
use ee_render as _;
// the Network Engine's whole classes (ee_net/src/ffi.rs), called by NESynchronousServer.cpp
#[cfg(not(test))]
// the sound manager behind SESoundManager.cpp: its FFI imports the C++ trampolines (ee_soundcpp_*)
use ee_audio as _;
use ee_base as _;
#[cfg(not(test))] // its protocol imports the TCP plug-in's C ABI (ee_net_tcp, absent from a test binary)
use ee_net as _;
// the random map generator's `extern "C"` API (ee_rmap/src/ffi.rs) reaches the staticlib through this dependency
use ee_sim as _;
// formations (ee_formations/src/ffi.rs): the geometry the formation classes call
use ee_sim as _;
// the tile A* searches' storage and machine (ee_astar/src/ffi.rs), called by the C++ EEAIAStar* classes
use ee_sim as _;
// the combat and unit formulas (ee_combat/src/ffi.rs) the C++ unit methods call (ee/EECombatFormulas.h)
use ee_sim as _;
// the tech tree's research and prerequisites, the event effects' arithmetic, the calamities' timing (ee_tech/src/ffi.rs),
// called by the C++ tech tree, EEEvent.cpp and the calamity classes
use ee_sim as _;
// the scenario manager's conditions, player choices and triggers (ee_scenario/src/ffi.rs), called by the C++
// EESMCondition, EESMTrigger and EEScenarioManager over their host (Scenario Manager/EEScenarioHost.cpp)
use ee_sim as _;
// the app and world lane's classes (ee_app): the game options, settings, camera and ambient sounds behind their C++ classes
// the data layer's `extern "C"` API (ee_data/src/ffi.rs) reaches the staticlib through this dependency
use ee_data as _;

// glTF -> .cem and PNG -> .sst (ee_openformats/src/ffi.rs): the open-format readers GEOpenFormatsFile.cpp calls
use ee_render as _;

// The platform layer (PlatFile, PlatThread, PlatSocket, PlatWindow on winit, PlatFont).
use ee_base as _;

// the unit registry behind EEUnitHandle<T> and the unit store (ee_units/src/ffi.rs), called by RTSUnit.cpp and
// EEComplexUnit.cpp (EEUnitStoreMoved); its host imports the C++ world calls (EEUnitHost.cpp), absent from a test binary
#[cfg(not(test))]
use ee_sim as _;

// the game messages' wire codec (ee_netmsg/src/ffi.rs), called by EEMessage.cpp's ExportMessage/ImportMessage
use ee_sim as _;
// the game screens' decisions (ee_screens: the settings form's presets and value tables) behind the C++ event classes
// (the menus' FFI imports the C++ host's calls, absent from a test binary)
// the computer player's leaves (ee_ai/src/ffi.rs): the next engine's save blocks, the AI manifest and the seat choice,
// the name tables, called by EECPNextLua.cpp, EECPNextUnits.cpp, EECPEngine.cpp and EECPNext.cpp (the Lua runtime
// imports the vendored Lua the C++ build compiles, absent from a test binary)
#[cfg(not(test))]
use ee_sim as _;

/// Version of the Rust library's C interface; bumped when a seam changes incompatibly.
pub const EE_RUST_ABI_VERSION: u32 = 1;

/// Returns `EE_RUST_ABI_VERSION`.
pub fn ee_rust_abi_version() -> u32 {
    EE_RUST_ABI_VERSION
}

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn abi_version_is_exported_unchanged() {
        assert_eq!(ee_rust_abi_version(), EE_RUST_ABI_VERSION);
    }
}

/// The crate ee_app before the restructure.
pub mod app;
pub mod commands;
pub mod editor;
mod frame;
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
// the game's own bodies over one-statement C++ cases (EEGameOps.cpp): the calamity classes' world steps, ...
pub mod gamecpp;
// the tech tree classes' bodies (EEPlayer.h's EETechTree, EETechTreeEpoch and EETechTreeNode call them inline:
// rust/game/tech_tree.h; were gamecpp tech.rs and tech_load.rs)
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

// The map worker uses game startup and rules without a desktop event loop,
// leaving the desktop handlers that share their modules unreferenced.
#![cfg_attr(target_os = "emscripten", allow(dead_code))]
#![recursion_limit = "256"]
//! The game: it joins the other crates into the programs `ee-aoc` and `ee-sim`.

// The unit tests replace game paths with `#[cfg(test)]` stubs, so a parameter the game path passes on (most often
// `sim_world`), or a helper only the game path calls, is unused in the test build only. The game build (`--lib`)
// keeps both lints.
#![cfg_attr(test, allow(unused_variables, dead_code))]

#[cfg(not(target_os = "unknown"))]
mod graphics_owner;
pub mod identity;
#[cfg(not(any(test, target_os = "unknown")))]
pub mod match_worker;
/// The records that several modules share.
#[cfg(not(target_os = "unknown"))]
pub mod records;
#[cfg(not(target_os = "unknown"))]
pub mod rts;
// the Low-Level Engine's network messages
#[cfg(not(target_os = "unknown"))]
pub mod lle;

/// Initialize a session and return the world that owns its game callbacks. Call once: it installs the panic hook too
/// (a Rust panic gives `log` one line, then the process aborts).
#[cfg(not(target_os = "unknown"))]
pub fn init_with_owner(
    log: impl Fn(&str) + Send + Sync + 'static,
) -> (&'static sim_world::WorldCell, ee_sim::world::game_hooks::GameSession) {
    static OWNER: std::sync::OnceLock<sim_world::WorldCell> = std::sync::OnceLock::new();
    let owner = OWNER.get_or_init(|| sim_world::WorldCell::new(graphics_owner::start()));
    let (owner, session) = init_game(owner, log);
    crate::cp_engine::load_manifest(&session.shared.log);
    let _ = session.shared.ai_name.set(computer_menu::ai_name);
    session.ai.configure_modules(cp_engine::lua_modules());
    (owner, session)
}

/// The game entry keeps the same owner for its startup and shutdown work.
#[cfg(not(target_os = "unknown"))]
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
#[cfg(not(target_os = "unknown"))]
pub mod app;
#[cfg(not(target_os = "unknown"))]
pub mod commands;
#[cfg(not(target_os = "unknown"))]
pub mod editor;
#[cfg(not(target_os = "unknown"))]
pub mod hud;
#[cfg(not(target_os = "unknown"))]
pub mod input;
#[cfg(not(target_os = "unknown"))]
pub mod menu;
#[cfg(not(target_os = "unknown"))]
mod native_runtime;
#[cfg(not(target_os = "unknown"))]
pub mod ui_host;
#[cfg(not(target_os = "unknown"))]
pub mod ui_runtime;
// EE-SIM's driver (TEST ONLY): the headless simulation's options, menus, run, samples and report
#[cfg(not(target_os = "unknown"))]
pub mod sim_driver;
// the in-process UI fixture (TEST ONLY, EE_TEST_UI): the fixture driver's ui-state file and commands
#[cfg(not(target_os = "unknown"))]
pub mod fixture;
// the game log (ee/EEGameLog.h): Logs/game-<time>.log's lines
#[cfg(not(target_os = "unknown"))]
pub mod game_log;
#[cfg(not(target_os = "unknown"))]
pub mod iced_ui;
#[cfg(not(target_os = "unknown"))]
pub mod mods;
#[cfg(not(target_os = "unknown"))]
pub mod restart;
// the computer player's engine per seat and the AI manifest (ee/EECPEngine.h)
#[cfg(not(target_os = "unknown"))]
pub mod cp_engine;
// port: the computer player menu (the LAN lobby's and Diplomacy's)
pub mod computer_menu;
// startup, saves, sessions and the adapters to the simulation (was the game's own C++ files)...
#[cfg(not(target_os = "unknown"))]
pub mod gamecpp;
// the tech tree classes' bodies (EETechTree, EETechTreeEpoch and EETechTreeNode)
#[cfg(not(target_os = "unknown"))]
pub mod tech_tree;

// a player's civilization (EECivilization's bodies) and the wonder victory's countdown (game core round 10, lane D;
// out of gamecpp since the player/tech lane round 1)
#[cfg(not(target_os = "unknown"))]
pub mod civilization;

// the physics thread's bodies (EEPhysics.cpp's methods; world lane round 1)
#[cfg(not(target_os = "unknown"))]
pub mod physics;

// the data pre-loading thread's bodies (EEDataPreLoading.cpp; world lane round 1)
#[cfg(not(target_os = "unknown"))]
pub mod preload;

// the pre-loading thread's media objects' bodies (EEGraphicObject, EEGraphicEffect, EESoundObject, EEMusicObject;
// world lane round 2)
#[cfg(not(target_os = "unknown"))]
pub mod preload_media;
#[cfg(not(target_os = "unknown"))]
pub(crate) mod preload_queue;

// a player's campaign progress (EECampaignProgress whole; world lane round 1)
#[cfg(not(target_os = "unknown"))]
pub mod campaign;
// game-side ownership of the simulation World (Phase 3 WP0)
#[cfg(not(target_os = "unknown"))]
pub mod sim_world;
// the next engine's host and the seats' engine (was EECPNext.cpp; player/tech round 8)
#[cfg(not(target_os = "unknown"))]
pub mod ai_host;
// the multiplayer lobby's shell, settings, texts and launched sessions (lobby/mod.rs)
#[cfg(not(target_os = "unknown"))]
pub mod lobby;
/// The lobby's entry points where the graphics thread's shims name them (rts/graphics.rs).
#[cfg(not(target_os = "unknown"))]
pub mod won_glue {
    pub use crate::lobby::entry;
}
// direct Rust host ops for the UI test fixture and EE-SIM drivers (TEST ONLY)
#[cfg(not(target_os = "unknown"))]
pub mod test_fixture;

/// Run `ee-aoc` with process arguments (`argv`, including `argv[0]`).
#[cfg(not(target_arch = "wasm32"))]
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
    ee_base::plat_winit::run(move || run_windowed(owner, &args), move || owner.graphics_thread.redraw_requested())
}

/// A panic leaves a text file in the game's folder, or beside the user's config.yaml when that folder can't be written.
#[cfg(not(target_arch = "wasm32"))]
fn install_crash_report() {
    let folders = [ee_base::plat_core::path::native_data_root().ok(), ee_base::plat_core::config::user_folder()];
    let folders: Vec<_> = folders.into_iter().flatten().collect();
    if ee_game_platform::crash_report::install(identity::COMMIT, &folders).is_none() {
        eprintln!("no folder for crash reports: none will be written");
    }
}

#[cfg(not(target_arch = "wasm32"))]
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
#[cfg(not(target_arch = "wasm32"))]
pub fn run_sim(args: &[String]) -> i32 {
    // the headless session's own media (its model cache; it never draws)
    static OWNER: std::sync::OnceLock<sim_world::WorldCell> = std::sync::OnceLock::new();
    let owner = OWNER.get_or_init(|| sim_world::WorldCell::new(graphics_owner::start()));
    let _driver = owner.graphics_run.driver();
    #[cfg(windows)]
    {
        sim_driver::ffi::sim_main(owner, args).err().unwrap_or(0)
    }
    #[cfg(not(windows))]
    {
        gamecpp::posix_main::run(owner, args)
    }
}

// Both hosts compile these screens from the same source. The page receives
// assets and world snapshots asynchronously instead of running an OS pump.
#[cfg(target_os = "unknown")]
pub mod hud {
    pub mod icons;
    pub mod panel_layout;
    pub mod resource;
    pub mod types;
}

#[cfg(target_os = "unknown")]
pub mod civilization {
    #[path = "civ_builder/events.rs"]
    pub mod civ_builder;
    #[path = "civ_builder_model/events.rs"]
    pub mod civ_builder_model;
    #[path = "civ_choice/events.rs"]
    pub mod civ_choice;
    #[path = "civ_whole/events.rs"]
    pub mod civ_whole;
}

#[cfg(target_os = "unknown")]
pub mod iced_ui {
    pub mod chat_input;
    pub mod chat_log;
    pub mod civ_builder;
    pub mod civ_choice;
    pub mod diplomacy;
    mod drop_list;
    pub mod file_picker;
    pub mod hud;
    pub mod lan_lobby;
    pub mod lobby_dialogs;
    pub mod lobby_internet;
    pub(crate) mod minimap_flare;
    pub mod lobby_screens {
        pub mod backend;
        pub mod browser;
        pub mod chat;
        pub mod duel;
        pub mod fonts;
        pub mod layout;
        pub mod problem;
        pub mod protocol;
        pub mod server_details;
        pub mod server_list;
        pub mod service_backend;
        pub mod skin;
    }
    pub mod lobby_staging;
    pub mod main_menu;
    pub mod modal_dialog;
    pub mod pause_menu;
    pub mod post_game;
    pub mod random_map;
    pub mod save_game;
    mod screen_ids;
    pub mod settings;
    pub use screen_ids::ScreenId;
    pub mod single_player;
    pub mod theme;
    pub mod toolkit_text;
    pub mod ui_db;
}

#[cfg(target_os = "unknown")]
pub mod menu {
    #[path = "chat/events.rs"]
    pub mod chat;
    pub mod command;
    #[path = "diplomacy/events.rs"]
    pub mod diplomacy;
    pub mod main_game_options;
    pub(crate) mod numbers;
    #[path = "post_game/events.rs"]
    pub mod post_game;
    pub(crate) use numbers as menu_event;
    pub mod save_load;
    pub mod settings;
    pub mod settings_ids;
}

#[cfg(target_os = "unknown")]
pub mod lobby {
    pub mod filters;
    pub mod game_files;
    pub mod strings;
    pub mod types;
    pub mod lobby_form {
        mod controls;
        pub use controls::Control;
    }
    pub mod players;
    pub mod setup;
    pub mod start;
}

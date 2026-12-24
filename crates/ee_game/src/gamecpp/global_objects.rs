//! Storage for the game's process-lifetime objects. The legacy names and member offsets
//! in REFS are checked against the recorded Windows layout in tests. Live code reads
//! settings fields directly instead of keeping a second set of pointers to them.
#![allow(non_upper_case_globals)]

use ee_sim::app::options::GameOptions;
use ee_sim::ids::{HandleKey, MapHandle, TileHandle};
use std::collections::BTreeMap;
use std::sync::LazyLock;

use ee_sim::wide_text::WideText;

use crate::app::settings::{self, EeAppSettingsFields, SettingsTexts};

use super::record::Record;

/// A storage holds this many times its `EE_GAME_SIZE_*` bytes (ee/EEGlobalStorage.h's static_assert reads it).
pub const EE_GAME_STORAGE_FACTOR: usize = 2;

// The objects' sizes on Windows (`sizeof`: build/clang/layout.json; UString 8, UWideString 8, std::vector 24);
// each storage is EE_GAME_STORAGE_FACTOR times its size.
pub const EE_GAME_SIZE_gU530BC8: usize = 8;
pub const EE_GAME_SIZE_gSavedGameExtension: usize = 8;
pub const EE_GAME_SIZE_gScenarioExtension: usize = 8;
pub const EE_GAME_SIZE_gU530B88: usize = 8;
pub const EE_GAME_SIZE_gCampaignExtension: usize = 8;
pub const EE_GAME_SIZE_gGamePreferences: usize = 2096;
pub const EE_GAME_SIZE_gTechTree: usize = 88;
pub const EE_GAME_SIZE_gPathManager: usize = 16;
pub const EE_GAME_SIZE_gGameState: usize = 1680;
pub const EE_GAME_SIZE_gCampaignAOCRoman: usize = 8;
pub const EE_GAME_SIZE_gCampaignAOCPacific: usize = 8;
pub const EE_GAME_SIZE_gCampaignAOCAsian: usize = 8;
pub const EE_GAME_SIZE_gCampaignEEDemo: usize = 8;
pub const EE_GAME_SIZE_gCampaignEELearning: usize = 8;
pub const EE_GAME_SIZE_gU52A280: usize = 8;

// Only the layout tests need the old Windows size and symbol inventory.
#[cfg(test)]
macro_rules! ee_objects {
    ($($(#[$attr:meta])* $name:ident: $size:expr;)*) => {
        /// The objects' names and Windows sizes, for the tests.
        #[cfg(test)]
        pub(crate) const OBJECTS: &[(&str, usize)] = &[$((stringify!($name), $size),)*];
    };
}

#[cfg(test)]
ee_objects! {
    gU530BC8: EE_GAME_SIZE_gU530BC8;
    gSavedGameExtension: EE_GAME_SIZE_gSavedGameExtension;
    gScenarioExtension: EE_GAME_SIZE_gScenarioExtension;
    gU530B88: EE_GAME_SIZE_gU530B88;
    gCampaignExtension: EE_GAME_SIZE_gCampaignExtension;
    gGamePreferences: EE_GAME_SIZE_gGamePreferences;
    gTechTree: EE_GAME_SIZE_gTechTree;
    #[cfg(test)]
    gPathManager: EE_GAME_SIZE_gPathManager;
    gGameState: EE_GAME_SIZE_gGameState;
    gCampaignAOCRoman: EE_GAME_SIZE_gCampaignAOCRoman;
    gCampaignAOCPacific: EE_GAME_SIZE_gCampaignAOCPacific;
    gCampaignAOCAsian: EE_GAME_SIZE_gCampaignAOCAsian;
    gCampaignEEDemo: EE_GAME_SIZE_gCampaignEEDemo;
    gCampaignEELearning: EE_GAME_SIZE_gCampaignEELearning;
    gU52A280: EE_GAME_SIZE_gU52A280;
    // "2002.8.17.v1.00" (was Empire Earth.cpp's UWideString gGameVersion)
    gGameVersion: EE_GAME_SIZE_gU530BC8;
}

/// The default settings have a stable identity distinct from the live preferences.
pub const gSavedGameExtension: &[u8] = b".ees";
pub const gScenarioExtension: &[u8] = b".scn";
pub const gCampaignExtension: &[u8] = b".ssa";
pub const gU530B88: &[u8] = gCampaignExtension;
pub const gU530BC8: &[u8] = b"";
pub const gCampaignAOCRoman: &[u8] = b"AOCRoman";
pub const gCampaignAOCPacific: &[u8] = b"AOCPacific";
pub const gCampaignAOCAsian: &[u8] = b"AOCAsian";
pub const gCampaignEEDemo: &[u8] = b"EEDemo";
pub const gCampaignEELearning: &[u8] = b"EELearningCampaign";
pub const gU52A280: &[u8] = b"een1ve1s_";

/// The save-game version (.rdata 0x4420ac/0x4420b0; the original wrote 0/250). The port's minor versions:
/// 251 the computer slots' engine (EEGameOptionsPlayer, EEPPlayerHelper; docs/Ai/AI_LUA_PLAN.md S0); 252 the next
/// engine's state and its script's memory after each computer player (docs/Ai/AI_LUA_PLAN.md 3.2); 253 the next engine's
/// AI id after each computer player's engine, and the lobby choices' new numbering (ee/EECPEngine.h); 254 the running
/// game's own values (ee/EESaveGameFiles.h EESaveHasLiveState, docs/RUST_PLAN.md R5a.2); 255 the UTF-8 text
/// (EESaveTextIsUtf8); 256 more of the running state (the AI's schedule, timers, targets and path requests, the path
/// manager, the area effects, contacts and tile order: EESaveHasRunningState); 257 the units' order in each map region
/// (EESaveHasRegionOrder); 258 the computer players' experiment timers (EESaveHasExperimentTimers); 259 their count of
/// units in production (EESaveHasProductionCount); 260 the towns' ids, order and counters (EESaveHasTowns); 261 the
/// computer players' gatherer lists as saved (EESaveHasGathererOrder); 262 the dead attackers the units still hold
/// (EESaveHasGhosts); 263 the continent manager as it is, with the herds' and towns' serials
/// (EESaveHasContinentRegions); 264 the attack sub groups' positions (EESaveHasSubGroupPosition); 265 the computer
/// players' claim ranges and danger zones (EESaveHasResourceState); 266 the order of the units their unit managers
/// track (EESaveHasUnitManagerOrder); 267 their repair and site timers (EESaveHasCivilizationTimers); 268 the towns'
/// areas (EESaveHasTownAreas); 269 the computer players' manager timers (EESaveHasManagerTimers); 270 the order of each
/// player's unit list (EESaveHasPlayerUnitOrder); 271 the computer players' intelligence files
/// (EESaveHasIntelligence); 272 the ghosts' resources and the gather goals' dead resources (EESaveHasGhostResources);
/// 273 the contagion manager's last helper id (EESaveHasContagionCounter); 274 the next engine's site walkers
/// (EECPNextState::mExplore: its state block's version 4); 275 the attack goals' dying targets and the goals' units out
/// of the world (EESaveHasGoalGhosts); 276 the units' tile searches in progress (EESaveHasPathSearches); 277 the wall
/// manager's path request (EESaveHasWallRequest); 278 the graph searches in progress (EESaveHasGraphSearches); 279 the
/// players' active groups (EESaveHasActiveGroups); 280 the per-unit Lua interface's state after the next engine's
/// (ee/EECPNextUnits.h, EESaveHasUnitsLuaState); 281 the computer players without the C++ managers' timers and
/// intelligence files, main's next engine state block (EESaveHasLuaOnlyComputers); 282 the players' tech nodes that
/// are not allowed (EESaveHasTechAllowed), the location goals' group path state; 283 every map tile's terrain type
/// (EESaveHasTileTypes); 284 the base goal's path attempt count (EESaveHasGoalPathAttempts),
/// 285 the model scale of complex units retained as ghosts (EESaveHasGhostScale); port: 286 each computer player's own
/// difficulty (EESaveHasComputerDifficulty); port: 287 the game options' Lock Difficulty (EESaveHasLockDifficulty).
/// Version 288 retains each complex unit’s push immunity deadline.
/// Version 289 retains the moving crop geometry used in projectile collision.
/// Version 291 retains the unit blocking a moving unit at save time.
/// Version 292 preserves the sampled AI danger layers between scans.
/// Version 293 preserves existing farm surfaces when the terrain changes.
/// Version 294 holds the ids of the rows whose numbers the file uses.
/// Version 295 retains whether a goal is inactive.
/// Version 296 holds the units that a player's civilization has in the place of others.
/// Version 297 keeps a heal goal's base record and location, and a unit's roll, pack and queued-build marks.
/// Version 298 keeps each player's population bonus, gatherer limit, instant building and technology
/// permissions.
/// Version 299 keeps which groups hold one formation together.
/// Version 300 keeps the exact floating-point stats of improved unit classes.
/// Version 301 keeps what the mods keep in the game.
pub static kSaveGameMajorVersion: u32 = ee_sim::save_versions::CURRENT.0;
/// See [`kSaveGameMajorVersion`].
pub static kSaveGameMinorVersion: u32 = ee_sim::save_versions::CURRENT.1;

// ---- the members' paths: C-layout mirrors of the C++ classes, for the offsets only (never instantiated)

/// `EEPathManager`'s first members: the Rust manager, the region size (no vtable since game core round 25).
#[cfg(test)]
#[repr(C)]
struct PathManagerM {
    rust: Option<Box<()>>,
    lc8: i32,
}

#[cfg(test)]
macro_rules! ee_refs {
    ($($name:ident = $object:ident + $offset:expr, $path:literal;)*) => {
        /// The references: name, object, offset, and the member's path in build/clang/layout.json.
        #[cfg(test)]
        pub(crate) const REFS: &[(&str, &str, usize, &str)] =
            &[$((stringify!($name), stringify!($object), $offset, $path),)*];
    };
}

// data the original placed inside gPathManager (it addressed it as a global)
#[cfg(test)]
ee_refs! {
    gEEAIRegionSize = gPathManager + core::mem::offset_of!(PathManagerM, lc8), "mLC8";
}

// Keys of the loose texts. They are never converted to pointers.
const FIRST_KEY: usize = 1 << (usize::BITS - 2);
const STRIDE: usize = 16384;
fn next_key() -> usize {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static NEXT: AtomicUsize = AtomicUsize::new(FIRST_KEY);
    NEXT.try_update(Ordering::Relaxed, Ordering::Relaxed, |n| {
        n.checked_add(STRIDE).filter(|&k| k <= isize::MAX as usize)
    })
    .expect("record keys exhausted")
}
#[derive(Default)]
struct Settings {
    fields: EeAppSettingsFields,
    texts: SettingsTexts,
    /// The options of the last game that was started.
    game_options: GameOptions,
}
static SETTINGS: LazyLock<Record<Settings>> = LazyLock::new(|| Record::new("the settings", Default::default()));
pub(crate) fn with_map<R>(
    m: impl HandleKey<MapHandle>,
    read: impl FnOnce(&ee_sim::world::Map) -> R,
    world: &ee_sim::World,
) -> R {
    read(world.map_by_handle(m).expect("installed map"))
}
pub(crate) fn edit_map<R>(
    m: impl HandleKey<MapHandle>,
    edit: impl FnOnce(&mut ee_sim::world::Map) -> R,
    world: &mut ee_sim::World,
) -> R {
    edit(world.map_by_handle_mut(m).expect("installed map"))
}
pub(crate) fn with_tile<R>(
    tile: impl HandleKey<TileHandle>,
    read: impl FnOnce(&ee_sim::world::Tile) -> R,
    world: &ee_sim::World,
) -> R {
    read(world.tile_by_handle(tile).expect("installed tile"))
}
pub(crate) fn edit_tile<R>(
    tile: impl HandleKey<TileHandle>,
    edit: impl FnOnce(&mut ee_sim::world::Tile) -> R,
    world: &mut ee_sim::World,
) -> R {
    edit(world.tile_by_handle_mut(tile).expect("installed tile"))
}
/// The texts that are known by a key.
static TEXTS: LazyLock<Record<BTreeMap<usize, WideText>>> =
    LazyLock::new(|| Record::new("the texts", Default::default()));

pub(super) fn new_wide(text: WideText) -> usize {
    let key = next_key();
    TEXTS.edit(|texts| texts.insert(key, text));
    key
}
pub(super) fn delete_wide(key: usize) {
    TEXTS.edit(|texts| texts.remove(&key));
}
pub(super) fn edit_wide<R>(address: usize, f: impl FnOnce(&mut WideText) -> R) -> R {
    assert!(address >= FIRST_KEY, "unregistered string key {address:#x}");
    TEXTS.edit(|texts| f(texts.get_mut(&address).expect("live record key")))
}
/// Read a copy of the live settings' plain members: `f` may change them, and still sees what it was given.
pub fn with_settings<R>(f: impl FnOnce(&EeAppSettingsFields) -> R) -> R {
    f(&settings_snapshot())
}
pub fn with_settings_mut<R>(f: impl FnOnce(&mut EeAppSettingsFields) -> R) -> R {
    SETTINGS.edit(|settings| f(&mut settings.fields))
}

/// A copy of the live settings' plain members.
pub fn settings_snapshot() -> EeAppSettingsFields {
    SETTINGS.read(|settings| settings.fields)
}

/// A copy of one text of the live settings.
pub(crate) fn settings_text(which: impl FnOnce(&SettingsTexts) -> &Vec<u8>) -> Vec<u8> {
    SETTINGS.read(|settings| which(&settings.texts).clone())
}

/// Set one text of the live settings, up to `value`'s first NUL.
pub(crate) fn set_settings_text(which: impl FnOnce(&mut SettingsTexts) -> &mut Vec<u8>, value: &[u8]) {
    SETTINGS.edit(|settings| settings::set_text(which(&mut settings.texts), value));
}

/// A copy of the last game's options.
pub(crate) fn last_options() -> GameOptions {
    SETTINGS.read(|settings| settings.game_options.clone())
}

pub(crate) fn with_last_options<R>(f: impl FnOnce(&mut GameOptions) -> R) -> R {
    SETTINGS.edit(|settings| f(&mut settings.game_options))
}

/// A copy of everything config.yaml stores.
pub(super) fn config_records() -> settings::Records {
    SETTINGS.read(|settings| settings::Records {
        settings: settings.fields,
        texts: settings.texts.clone(),
        options: settings.game_options.fields,
        map_type: settings.game_options.map_type.bytes().to_vec(),
    })
}

/// Publish just the pass that completed, preserving changes to the other record.
pub(super) fn commit_config(records: settings::Records, game_options: bool) {
    if game_options {
        with_last_options(|live| {
            live.fields = records.options;
            live.map_type.assign_bytes(&records.map_type);
        });
    } else {
        SETTINGS.edit(|live| (live.fields, live.texts) = (records.settings, records.texts));
    }
}

#[cfg(not(test))]
pub(crate) const DEFAULT_RASTERIZER_NAME: &str = "Direct3D";

#[cfg(not(test))]
pub(crate) fn init_globals(owner: &crate::sim_world::WorldCell, sim_world: &mut ee_sim::World) {
    let options = super::options::constructed(sim_world.tech().epoch_count());
    set_settings_text(|texts| &mut texts.rasterizer_name, DEFAULT_RASTERIZER_NAME.as_bytes());
    with_last_options(|last| *last = options.clone());
    sim_world.game_options = options.clone();
    sim_world.lobby_options = options.clone();
    super::camera_io::initialize(&owner.camera);
    crate::rts::world::ffi::construct_direct(owner, sim_world);
    super::world::init(sim_world);
    ee_sim::astar::pm::install(sim_world);
    ee_sim::astar::world_view::install_manager(sim_world);
    sim_world.staged_game.options = options;
    super::state::initialize(sim_world);
}

#[cfg(test)]
fn class_of(object: &str) -> &'static str {
    match object {
        "gGamePreferences" => "EEGamePreferences",
        "gPathManager" => "EEPathManager",
        "gGameState" => "EEGameState",
        "gWorld" => "EEWorld",
        "gTechTree" => "EETechTree",
        _ => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn panics(f: impl FnOnce()) -> bool {
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).is_err()
    }

    #[test]
    fn tiles_are_scoped_to_the_installed_map_and_world() {
        let mut first = ee_sim::World::new();
        let second = ee_sim::World::new();
        let mut map = Box::new(ee_sim::world::Map::new(1.0));
        first.name_map(&mut map);
        map.reserve_tiles(1);
        let (_, key) = map.take_next_tile(3.0).unwrap();
        let id = first.install_map(map);
        first.install_map(Box::new(ee_sim::world::Map::new(2.0)));
        edit_tile(key, |t| t.set_height(4.0), &mut first);
        assert_eq!(with_tile(key, |t| t.height(), &first), 4.);
        assert!(second.tile_by_handle(key).is_none());
        let removed = first.remove_map(id).unwrap();
        assert!(first.tile_by_handle(key).is_none());
        assert!(first.tile_by_handle_mut(key).is_none());
        drop(removed);
    }

    #[test]
    fn settings_reads_nest_and_writes_cannot_alias() {
        let zoom = with_settings(|outer| with_settings(|inner| (outer.zoom_enabled, inner.zoom_enabled)));
        assert_eq!(zoom.0, zoom.1);
        // a read has a copy, so a write inside it does not wait for itself
        // (nothing is changed here: other tests read the live settings in parallel)
        with_settings(|_| with_settings_mut(|_| ()));
        // a read or a write inside a write: each would alias the &mut, so each panics
        assert!(panics(|| with_settings_mut(|_| with_settings(|_| ()))));
        assert!(panics(|| with_settings_mut(|_| with_settings_mut(|_| ()))));
        assert!(panics(|| with_settings_mut(|_| {
            settings_snapshot();
        })));
        // the panics released their accesses: both kinds work again
        // (the value is left as it is: other tests read the live settings in parallel)
        let level = with_settings_mut(|s| s.computer_player_difficulty_level);
        assert_eq!(with_settings(|s| s.computer_player_difficulty_level), level);
    }

    #[test]
    fn settings_writers_exclude_other_threads() {
        let (entered, release) = (std::sync::mpsc::channel(), std::sync::mpsc::channel::<()>());
        let writer = std::thread::spawn(move || {
            with_settings_mut(|_| {
                entered.0.send(()).unwrap();
                release.1.recv().unwrap();
            })
        });
        entered.1.recv().unwrap();
        // the writer is inside its closure: a read here would alias it, so it cannot start
        assert!(SETTINGS.is_busy());
        release.0.send(()).unwrap();
        writer.join().unwrap();
        with_settings(|_| ());
    }

    /// Each thread read one record and, with it in hand, the other. With a writer waiting for each of the two, neither
    /// thread got its second one.
    #[test]
    fn a_reader_holds_nothing_while_it_uses_what_it_read() {
        with_settings(|_| std::thread::spawn(|| with_settings_mut(|_| ())).join().unwrap());
        let read = last_options();
        std::thread::spawn(|| with_last_options(|_| ())).join().unwrap();
        drop(read);
    }

    #[test]
    fn the_last_games_options_have_one_writer_at_a_time() {
        // (nothing is changed here: other tests read them in parallel)
        assert!(panics(|| with_last_options(|_| drop(last_options()))));
        let level = with_last_options(|o| o.fields.difficulty);
        assert_eq!(last_options().fields.difficulty, level);
    }

    #[test]
    fn symbols_and_counts() {
        assert_eq!(OBJECTS.len(), 16);
        for retired in ["gAmbientSoundManager", "gGraphicsThreadName", "gDataPreLoadingThreadName"] {
            assert!(!OBJECTS.iter().any(|o| o.0 == retired));
        }
        assert!(!OBJECTS.iter().any(|o| o.0 == "gWorld"));
        assert!(!OBJECTS.iter().any(|o| o.0 == "gMultiplayerString"));
        assert_eq!(REFS.len(), 1);
        assert!(REFS.iter().all(|r| r.0 != "gGameStateIsMultiplayer"));
        let mut names: Vec<_> = OBJECTS.iter().map(|o| o.0).chain(REFS.iter().map(|r| r.0)).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), OBJECTS.len() + REFS.len());
    }

    #[test]
    fn references_point_into_their_objects() {
        assert!(core::mem::size_of::<PathManagerM>() <= EE_GAME_SIZE_gPathManager * EE_GAME_STORAGE_FACTOR);
        for (name, object, offset, _) in REFS {
            let (_, size) = OBJECTS.iter().find(|(key, _)| key == object).unwrap();
            assert!(*offset < *size * EE_GAME_STORAGE_FACTOR, "{name} exceeds {object}");
        }

        assert_eq!(kSaveGameMinorVersion, 303);
    }

    type Layout = std::collections::HashMap<String, (u64, std::collections::HashMap<String, u64>)>;

    /// layout.json (`{"class": {"fields": {"path": offset, ...}, "size": n}, ...}`, one key per line) -> class ->
    /// (size, fields).
    fn parse_layout(text: &str) -> Layout {
        let mut layout = Layout::new();
        let mut class: Option<String> = None;
        let mut fields = std::collections::HashMap::new();
        let key = |line: &str| {
            line.strip_prefix('"').and_then(|l| l.rsplit_once("\": ")).map(|(k, v)| (k.to_string(), v.to_string()))
        };
        for line in text.lines() {
            let Some((k, v)) = key(line.trim()) else { continue };
            if v == "{" && k != "fields" {
                class = Some(k);
                fields = std::collections::HashMap::new();
            } else if k == "size" {
                if let Some(c) = class.take() {
                    layout.insert(c, (v.trim_end_matches(',').parse().unwrap_or(0), std::mem::take(&mut fields)));
                }
            } else if let Ok(n) = v.trim_end_matches(',').parse() {
                fields.insert(k, n);
            }
        }
        layout
    }

    /// The Windows build's record layouts (tools/harness/layout_gen.py: build/clang/layout.json), when a build left
    /// them: every reference's offset, and every object's size within its storage.
    #[test]
    fn offsets_match_the_build_layout() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../build/clang/layout.json");
        let Ok(text) = std::fs::read_to_string(&path) else {
            eprintln!("{}: no build layout, not checked", path.display());
            return;
        };
        let layout = parse_layout(&text);
        let field = |class: &str, path: &str| -> Option<u64> {
            let fields = &layout.get(class)?.1;
            // (an empty member prefixed its successors' names with "(empty)." until layout_gen.py's depth fix, LLE/UI
            // round 2)
            fields.get(path).or_else(|| fields.get(&format!("(empty).{path}"))).copied()
        };
        let size = |class: &str| layout.get(class).map(|r| r.0).unwrap_or_else(|| panic!("{class}: no record"));
        if !cfg!(windows) {
            return; // the layouts are the Windows build's
        }
        for (name, object, offset, path) in REFS {
            let class = class_of(object);
            if !layout.contains_key(class) {
                continue; // class is now 100% Rust-owned (header deleted)
            }
            assert_eq!(field(class, path), Some(*offset as u64), "{name}: {class}.{path}");
        }
        for (name, bytes) in OBJECTS {
            let class = class_of(name);
            // (EE_CONSTRUCT_GLOBAL's static_assert checks every size; the dump sees most of the classes)
            let Some(&(real, _)) = layout.get(class) else { continue };
            assert!(real as usize <= bytes * EE_GAME_STORAGE_FACTOR, "{name}: {class} is {real} bytes");
        }
    }
}

//! Storage for the game's process-lifetime objects. The legacy names and member offsets
//! in REFS are checked against the recorded Windows layout in tests. Live code reads
//! settings fields directly instead of keeping a second set of pointers to them.
#![allow(non_upper_case_globals)]

use core::mem::offset_of;
use ee_sim::app::options::GameOptions;
use ee_sim::ids::{HandleKey, MapHandle, TileHandle};
use std::collections::BTreeMap;
use std::sync::LazyLock;

use ee_base::ustring::ByteText;
use ee_sim::wide_text::WideText;

use crate::app::settings::EeAppSettingsFields;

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

/// `EEGameSettings` (ee/EEGamePreferences.h): the plain members' base, the options, the strings.
#[repr(C)]
struct GameSettingsM {
    base: EeAppSettingsFields,
    game_options: GameOptions,
    host_game_name: WideText,
    load_game_name: WideText,
    last_quick_save: WideText,
    last_auto_save: WideText,
    player_name: WideText,
    sierra_user_id: WideText,
    sierra_game_name: WideText,
    rasterizer_name: ByteText,
    installed_from_volume: ByteText,
    installed_from_directory: ByteText,
    last_game_file: ByteText,
    last_scenario_file: ByteText,
    won_net_password: ByteText,
    scenario_ai: ByteText,
}

/// `EEGamePreferences`: the settings.
#[repr(C)]
struct GamePreferencesM {
    settings: GameSettingsM,
}

/// `EEPathManager`'s first members: the Rust manager, the region size (no vtable since game core round 25).
#[cfg(test)]
#[repr(C)]
struct PathManagerM {
    rust: Option<Box<()>>,
    lc8: i32,
}

/// A member of the settings: its offset in `EEGamePreferences`.
#[cfg(test)]
macro_rules! pref {
    ($($f:tt)+) => { offset_of!(GamePreferencesM, settings.$($f)+) };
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

// data the original placed inside gGamePreferences, gPathManager and gGameState (it addressed
// them as globals); the original's offsets are in the C++ headers' comments
#[cfg(test)]
ee_refs! {
    gDifficultyLevel2 = gGamePreferences + pref!(game_options.fields.difficulty), "mSettings.mGameOptions.mDifficulty";
    gPlayerName = gGamePreferences + pref!(player_name), "mSettings.mPlayerName";
    gHostedGameName = gGamePreferences + pref!(sierra_game_name), "mSettings.mSierraGameName";
    gLoadSavedGameName = gGamePreferences + pref!(last_game_file), "mSettings.mLastGameFile";
    gLoadScenarioName = gGamePreferences + pref!(last_scenario_file), "mSettings.mLastScenarioFile";
    gZoomLock = gGamePreferences + pref!(base.zoom_lock), "mSettings.mZoomLock";
    gDifficultyLevel = gGamePreferences + pref!(base.computer_player_difficulty_level),
        "mSettings.mComputerPlayerDifficultyLevel";
    gGameWindowHeight = gGamePreferences + pref!(base.game_window_height), "mSettings.mGameWindowHeight";
    gGameWindowWidth = gGamePreferences + pref!(base.game_window_width), "mSettings.mGameWindowWidth";
    gEffectDetail = gGamePreferences + pref!(base.effect_detail), "mSettings.mEffectDetail";
    gScreenIndex = gGamePreferences + pref!(base.screen_id), "mSettings.mScreenID";
    gHiddenUnitsMode = gGamePreferences + pref!(base.l5bc), "mSettings.mL5BC";
    gZoomEnabled = gGamePreferences + pref!(base.zoom_enabled), "mSettings.mZoomEnabled";
    gAmbientSoundEnabled = gGamePreferences + pref!(base.ambient_sounds), "mSettings.mAmbientSounds";
    gMusicFollowsBattle = gGamePreferences + pref!(base.music_enabled), "mSettings.mMusicEnabled";
    gOrthographicView = gGamePreferences + pref!(base.b5d6), "mSettings.mB5D6";
    gUnitLighting = gGamePreferences + pref!(base.unit_lighting), "mSettings.mUnitLighting";
    gEEAIRegionSize = gPathManager + offset_of!(PathManagerM, lc8), "mLC8";
}

// ---- the members' addresses, for Rust's direct use (the settings' and options' plain members, strings, lock)

// Layout offsets survive in numeric UI messages and save callbacks. Keys
// occupy disjoint ranges and are never converted back to pointers.
const FIRST_KEY: usize = 1 << (usize::BITS - 2);
const STRIDE: usize = 16384;
const _: () = {
    assert!(size_of::<GameSettingsM>() <= STRIDE);
};
fn next_key() -> usize {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static NEXT: AtomicUsize = AtomicUsize::new(FIRST_KEY + 3 * STRIDE);
    NEXT.try_update(Ordering::Relaxed, Ordering::Relaxed, |n| {
        n.checked_add(STRIDE).filter(|&k| k <= isize::MAX as usize)
    })
    .expect("record keys exhausted")
}
pub fn prefs() -> usize {
    FIRST_KEY + STRIDE
}
pub fn settings_addr() -> usize {
    prefs() + PREFS_SETTINGS
}
pub fn default_settings() -> usize {
    FIRST_KEY + 2 * STRIDE
}

/// gGamePreferences.settings' plain members.
static SETTINGS: LazyLock<Record<EeAppSettingsFields>> =
    LazyLock::new(|| Record::new("the settings", Default::default()));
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
struct Names {
    host_game_name: WideText,
    load_game_name: WideText,
    last_quick_save: WideText,
    last_auto_save: WideText,
    player_name: WideText,
    sierra_user_id: WideText,
    sierra_game_name: WideText,
    rasterizer_name: ByteText,
    installed_from_volume: ByteText,
    installed_from_directory: ByteText,
    last_game_file: ByteText,
    last_scenario_file: ByteText,
    won_net_password: ByteText,
    scenario_ai: ByteText,
}
impl Default for Names {
    /// As the options': every wide text is empty, not null.
    fn default() -> Self {
        Self {
            host_game_name: WideText::new(),
            load_game_name: WideText::new(),
            last_quick_save: WideText::new(),
            last_auto_save: WideText::new(),
            player_name: WideText::new(),
            sierra_user_id: WideText::new(),
            sierra_game_name: WideText::new(),
            rasterizer_name: ByteText::new(),
            installed_from_volume: ByteText::new(),
            installed_from_directory: ByteText::new(),
            last_game_file: ByteText::new(),
            last_scenario_file: ByteText::new(),
            won_net_password: ByteText::new(),
            scenario_ai: ByteText::new(),
        }
    }
}
/// Every text that is known by a key: the settings' and the default settings' names, and the loose ones.
#[derive(Default)]
struct Texts {
    names: Names,
    default_names: Names,
    wide: BTreeMap<usize, WideText>,
    narrow: BTreeMap<usize, ByteText>,
}

static TEXTS: LazyLock<Record<Texts>> = LazyLock::new(|| Record::new("the texts", Default::default()));

impl Texts {
    /// The names whose range `key` is in, and its offset there.
    fn names(&mut self, key: usize) -> Option<(&mut Names, usize)> {
        let offset = |base: usize| key.checked_sub(base).filter(|&d| d < size_of::<GameSettingsM>());
        if let Some(offset) = offset(settings_addr()) {
            return Some((&mut self.names, offset));
        }
        offset(default_settings()).map(|offset| (&mut self.default_names, offset))
    }
}

pub(super) fn new_wide(text: WideText) -> usize {
    let key = next_key();
    TEXTS.edit(|texts| texts.wide.insert(key, text));
    key
}
pub(super) fn delete_wide(key: usize) {
    TEXTS.edit(|texts| texts.wide.remove(&key));
}
pub(super) fn new_narrow() -> usize {
    let key = next_key();
    TEXTS.edit(|texts| texts.narrow.insert(key, ByteText::new()));
    key
}
pub(super) fn delete_narrow(key: usize) {
    TEXTS.edit(|texts| texts.narrow.remove(&key));
}

pub(super) fn edit_wide<R>(address: usize, f: impl FnOnce(&mut WideText) -> R) -> R {
    assert!(address >= FIRST_KEY, "unregistered string key {address:#x}");
    if address.is_multiple_of(STRIDE) {
        return TEXTS.edit(|texts| f(texts.wide.get_mut(&address).expect("live record key")));
    }
    let is_name = |base: usize| (base + SET_HOST_GAME_NAME..base + size_of::<GameSettingsM>()).contains(&address);
    if is_name(settings_addr()) || is_name(default_settings()) {
        return TEXTS.edit(|texts| {
            let (names, offset) = texts.names(address).expect("a settings member");
            f(match offset {
                SET_HOST_GAME_NAME => &mut names.host_game_name,
                o if o == offset_of!(GameSettingsM, load_game_name) => &mut names.load_game_name,
                SET_LAST_QUICK_SAVE => &mut names.last_quick_save,
                SET_LAST_AUTO_SAVE => &mut names.last_auto_save,
                SET_PLAYER_NAME => &mut names.player_name,
                SET_SIERRA_USER_ID => &mut names.sierra_user_id,
                SET_SIERRA_GAME_NAME => &mut names.sierra_game_name,
                _ => panic!("invalid wide settings member"),
            })
        });
    }
    // the last game's map type
    let defaults = address == default_settings() + SET_MAP_TYPE;
    assert!(defaults || address == settings_addr() + SET_MAP_TYPE, "unregistered string key {address:#x}");
    LAST_OPTIONS.edit(|all| f(&mut all[usize::from(defaults)].map_type))
}
pub(super) fn edit_narrow<R>(address: usize, f: impl FnOnce(&mut ByteText) -> R) -> R {
    assert!(address >= FIRST_KEY, "unregistered string key {address:#x}");
    TEXTS.edit(|texts| {
        if address.is_multiple_of(STRIDE) {
            return f(texts.narrow.get_mut(&address).expect("live record key"));
        }
        let (names, offset) = texts.names(address).expect("settings string key");
        f(match offset {
            SET_RASTERIZER_NAME => &mut names.rasterizer_name,
            SET_INSTALLED_VOLUME => &mut names.installed_from_volume,
            SET_INSTALLED_DIRECTORY => &mut names.installed_from_directory,
            SET_LAST_GAME_FILE => &mut names.last_game_file,
            SET_LAST_SCENARIO_FILE => &mut names.last_scenario_file,
            SET_WON_NET_PASSWORD => &mut names.won_net_password,
            SET_SCENARIO_AI => &mut names.scenario_ai,
            _ => panic!("invalid narrow settings member"),
        })
    })
}
pub(super) fn default_fields() -> EeAppSettingsFields {
    Default::default()
}
pub(super) fn set_rasterizer_name(bytes: &[u8]) {
    edit_narrow(settings_addr() + SET_RASTERIZER_NAME, |s| s.assign_bytes(bytes))
}
/// Read a copy of the live settings' plain members: `f` may change them, and still sees what it was given.
pub fn with_settings<R>(f: impl FnOnce(&EeAppSettingsFields) -> R) -> R {
    f(&SETTINGS.get())
}
pub fn with_settings_mut<R>(f: impl FnOnce(&mut EeAppSettingsFields) -> R) -> R {
    SETTINGS.edit(f)
}

/// A copy of the live settings' plain members.
pub fn settings_snapshot() -> EeAppSettingsFields {
    SETTINGS.get()
}

/// The options of the last game that was started, which the settings keep, and those of the default settings.
static LAST_OPTIONS: LazyLock<Record<[GameOptions; 2]>> =
    LazyLock::new(|| Record::new("the last game's options", Default::default()));

/// A copy of the last game's options.
pub(crate) fn last_options() -> GameOptions {
    LAST_OPTIONS.read(|all| all[0].clone())
}

pub(crate) fn with_last_options<R>(f: impl FnOnce(&mut GameOptions) -> R) -> R {
    LAST_OPTIONS.edit(|all| f(&mut all[0]))
}

/// Snapshot the scalar parts before config or string callbacks. The last
/// game's map type and the other string members are managed separately.
pub(super) fn config_records() -> crate::app::settings::Records {
    crate::app::settings::Records { settings: settings_snapshot(), options: with_last_options(|live| live.fields) }
}

/// Publish just the pass that completed, preserving changes to the other record.
pub(super) fn commit_config(records: &crate::app::settings::Records, game_options: bool) {
    if game_options {
        with_last_options(|live| live.fields = records.options);
    } else {
        with_settings_mut(|live| *live = records.settings);
    }
}

/// The two narrow strings used by the load screens. Do not pass addresses from
/// the screens, since other settings slots hold wide strings or scalar values.
#[derive(Clone, Copy)]
pub(crate) enum LoadName {
    SavedGame,
    Scenario,
}

impl LoadName {
    fn slot(self) -> usize {
        let offset = match self {
            Self::SavedGame => SET_LAST_GAME_FILE,
            Self::Scenario => SET_LAST_SCENARIO_FILE,
        };
        settings_addr() + offset
    }

    pub(crate) fn bytes(self) -> Vec<u8> {
        super::wstr::narrow::bytes(self.slot())
    }

    #[cfg(not(test))]
    pub(crate) fn assign_bytes(self, value: &[u8]) {
        super::wstr::narrow::assign(self.slot(), value);
    }
}

pub(crate) enum NetworkName {
    Player,
    Host,
}

/// Change one preference without borrowing the other fields of the live settings.
pub(crate) fn set_network_name(which: NetworkName, value: &[u8]) {
    let offset = match which {
        NetworkName::Player => SET_PLAYER_NAME,
        NetworkName::Host => SET_HOST_GAME_NAME,
    };
    edit_wide(settings_addr() + offset, |name| name.assign_bytes(value));
}

/// `EEGamePreferences::mSettings`.
pub const PREFS_SETTINGS: usize = offset_of!(GamePreferencesM, settings);
// EEGameSettings' members (the plain ones are its base, at 0)
pub const SET_HOST_GAME_NAME: usize = offset_of!(GameSettingsM, host_game_name);
pub const SET_LAST_QUICK_SAVE: usize = offset_of!(GameSettingsM, last_quick_save);
pub const SET_LAST_AUTO_SAVE: usize = offset_of!(GameSettingsM, last_auto_save);
pub const SET_PLAYER_NAME: usize = offset_of!(GameSettingsM, player_name);
pub const SET_SIERRA_USER_ID: usize = offset_of!(GameSettingsM, sierra_user_id);
pub const SET_SIERRA_GAME_NAME: usize = offset_of!(GameSettingsM, sierra_game_name);
pub const SET_RASTERIZER_NAME: usize = offset_of!(GameSettingsM, rasterizer_name);
pub const SET_INSTALLED_VOLUME: usize = offset_of!(GameSettingsM, installed_from_volume);
pub const SET_INSTALLED_DIRECTORY: usize = offset_of!(GameSettingsM, installed_from_directory);
pub const SET_LAST_GAME_FILE: usize = offset_of!(GameSettingsM, last_game_file);
pub const SET_LAST_SCENARIO_FILE: usize = offset_of!(GameSettingsM, last_scenario_file);
pub const SET_WON_NET_PASSWORD: usize = offset_of!(GameSettingsM, won_net_password);
/// `EEGameSettings.scenario_ai` (the `ai.scenario_engine` setting)
pub const SET_SCENARIO_AI: usize = offset_of!(GameSettingsM, scenario_ai);
/// the last game options' map type
pub const SET_MAP_TYPE: usize = offset_of!(GameSettingsM, game_options.map_type);
#[cfg(not(test))]
pub(crate) const DEFAULT_RASTERIZER_NAME: &str = "Direct3D";

#[cfg(not(test))]
pub(crate) fn init_globals(owner: &crate::sim_world::WorldCell, sim_world: &mut ee_sim::World) {
    let options = super::options::constructed(sim_world.tech().epoch_count());
    for key in [default_settings(), settings_addr()] {
        edit_narrow(key + SET_RASTERIZER_NAME, |s| s.assign_bytes(DEFAULT_RASTERIZER_NAME.as_bytes()));
    }
    LAST_OPTIONS.edit(|all| *all = [options.clone(), options.clone()]);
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
        assert_eq!(REFS.len(), 18);
        assert!(REFS.iter().all(|r| r.0 != "gGameStateIsMultiplayer"));
        let mut names: Vec<_> = OBJECTS.iter().map(|o| o.0).chain(REFS.iter().map(|r| r.0)).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), OBJECTS.len() + REFS.len());
    }

    #[test]
    fn references_point_into_their_objects() {
        assert_eq!(PREFS_SETTINGS + SET_PLAYER_NAME, pref!(player_name));
        assert!(core::mem::size_of::<PathManagerM>() <= EE_GAME_SIZE_gPathManager * EE_GAME_STORAGE_FACTOR);
        assert_eq!(LoadName::SavedGame.slot() - prefs(), pref!(last_game_file));
        assert_eq!(LoadName::Scenario.slot() - prefs(), pref!(last_scenario_file));
        assert_ne!(LoadName::SavedGame.slot(), LoadName::Scenario.slot());
        assert_ne!(settings_addr(), default_settings());
        for (name, object, offset, _) in REFS {
            let (_, size) = OBJECTS.iter().find(|(key, _)| key == object).unwrap();
            assert!(*offset < *size * EE_GAME_STORAGE_FACTOR, "{name} exceeds {object}");
        }

        assert_eq!(kSaveGameMinorVersion, 302);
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
        if layout.contains_key("EEGameSettings") {
            assert_eq!(field("EEGameSettings", "mWonNetPassword"), Some(SET_WON_NET_PASSWORD as u64));
            assert_eq!(field("EEGameSettings", "mGameOptions.mMapType"), Some(SET_MAP_TYPE as u64));
            assert_eq!(field("EEGamePreferences", "mSettings"), Some(PREFS_SETTINGS as u64));
            assert_eq!(size("EEGameSettings"), core::mem::size_of::<GameSettingsM>() as u64);
        }
    }
}

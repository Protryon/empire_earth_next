//! The game's options (`EEGameOptions`, `EEGameOptionsPlayer`; ee/EEGameOptions.h) as Rust records the C++ classes
//! derive from, and their bodies: the constructors' defaults, the validating copy (`operator=`), the lobby's
//! defaults (`SetDefaults`) and the saved game's `Load` and `Save`.
//!
//! The C++ classes keep what is not plain data: the player's name, the four option strings, the read/write lock and
//! the sixteen slots as an array. The bodies reach them through the host by operation (the strings' loads and saves,
//! the map type's check), and the file through typed fields (save_io.rs); the rules'
//! limits arrive as one [`EeAppOptionsLimits`] record the C++ fills from gameoptions.yaml and the tables.

use crate::app::save_io::{SaveHost, Text};

/// The records (ee_sim app options_fields.rs: the world's views read them too).
pub use ee_sim::app::options_fields::{EeAppOptionsFields, EeAppOptionsPlayerFields};

/// Stock game-wide population limits for settings and network lobbies that run
/// before the world's rules are loaded. Keep in sync with dbworld rows 26 and 27.
pub const DEFAULT_UNIT_LIMIT: u32 = 2_000;
pub const MAX_UNIT_LIMIT: u32 = 5_000;

/// The colour each lobby slot starts with. Colour 9 appears twice, as in the original's table.
pub const DEFAULT_PLAYER_COLORS: [i32; 16] = [0, 1, 4, 9, 2, 15, 5, 6, 8, 9, 10, 11, 12, 13, 14, 15];

/// The limits and defaults the bodies check against (gameoptions.yaml's lists and numbers, the tables' sizes).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeAppOptionsLimits {
    /// `kLoadTypeCount`
    pub load_types: u32,
    /// `EEGetNumberOfResourceLevels()`
    pub resource_levels: u32,
    /// `EEGetNumberOfGameVariants()`
    pub variants: u32,
    /// `EEEpochCount()`
    pub epochs: i32,
    /// the map sizes' count and default
    pub map_sizes: u32,
    pub map_size_default: u32,
    pub difficulties: u32,
    pub speeds: u32,
    pub speed_default: u32,
    pub wonders_default: u32,
    pub wonders_maximum: u32,
    pub unit_limit_minimum: u32,
    pub unit_limit_maximum: u32,
    pub unit_limit_default: u32,
    /// `EECPEngineChoiceCount()`
    pub engine_choices: u32,
}

/// Campaign, scenario and map name in the options record.
pub const EE_APP_OPTIONS_CAMPAIGN: u32 = 0;
pub const EE_APP_OPTIONS_SCENARIO: u32 = 1;
pub const EE_APP_OPTIONS_MAP_NAME: u32 = 2;

/// The sixteen slots.
pub const EE_APP_OPTIONS_SLOTS: u32 = 16;

const OK: i32 = 0;
const CHOICE_CLASSIC: u32 = 0;
const CHOICE_RANDOM: u32 = 1;
const CHOICE_FIRST_AI: u32 = 2;

/// The slot's constructor (`EEGameOptionsPlayer()`): empty and closed.
pub fn player_default() -> EeAppOptionsPlayerFields {
    EeAppOptionsPlayerFields {
        kind: 3,
        loaded_type: 3,
        ping: 0.0,
        slot: 0,
        color: 0,
        team: 0,
        starting_citizens: 0,
        is_local: false,
        is_ready: false,
        b36: true,
        engine: CHOICE_CLASSIC,
        computer_difficulty: None,
    }
}

/// The options' constructor (`EEGameOptions()`): random epochs, the rules' map size, wonders and speed, unit limit 50.
pub fn options_default(l: &EeAppOptionsLimits) -> EeAppOptionsFields {
    EeAppOptionsFields {
        game_speed: l.speed_default,
        load_type: 0,
        map_size: l.map_size_default,
        epoch_start: l.epochs,
        epoch_end: l.epochs.wrapping_sub(1),
        variant: 0,
        resources: 0,
        unit_limit: 50,
        wonders_for_victory: l.wonders_default,
        difficulty: 0,
        campaign_checksum: 0,
        victory: true,
        lock_teams: false,
        lock_speed: false,
        reveal_map: false,
        cheat_codes: false,
        record_games: false,
        allow_custom_civs: false,
        b407: true,
        is_multiplayer: false,
        // untouched by the original constructor (the C++ member's indeterminate value); false here
        is_scenario_game: false,
        lock_difficulty: false,
    }
}

/// `operator=`'s plain part: each out-of-range setting replaced by its default, the rest copied (`b407` is not
/// copied, as the original). The map type's choice is the C++'s (a string).
pub fn assign(dst: &mut EeAppOptionsFields, src: &EeAppOptionsFields, l: &EeAppOptionsLimits) {
    dst.load_type = if src.load_type < l.load_types { src.load_type } else { 0 };
    dst.resources = if src.resources < l.resource_levels { src.resources } else { 0 };
    dst.variant = if src.variant < l.variants { src.variant } else { 0 };
    dst.epoch_start = if src.epoch_start <= l.epochs { src.epoch_start } else { 0 };
    dst.epoch_end = if src.epoch_end < l.epochs && (src.epoch_start == l.epochs || src.epoch_end >= src.epoch_start) {
        src.epoch_end
    } else {
        dst.epoch_start
    };
    dst.map_size = if src.map_size < l.map_sizes { src.map_size } else { l.map_size_default };
    dst.difficulty = if src.difficulty < l.difficulties { src.difficulty } else { 0 };
    dst.game_speed = if src.game_speed < l.speeds { src.game_speed } else { l.speed_default };
    dst.wonders_for_victory = if src.wonders_for_victory <= l.wonders_maximum { src.wonders_for_victory } else { 0 };
    dst.unit_limit = if src.unit_limit <= l.unit_limit_maximum { src.unit_limit } else { l.unit_limit_minimum };
    dst.campaign_checksum = src.campaign_checksum;
    dst.victory = src.victory;
    dst.lock_teams = src.lock_teams;
    dst.lock_speed = src.lock_speed;
    dst.lock_difficulty = src.lock_difficulty;
    dst.reveal_map = src.reveal_map;
    dst.cheat_codes = src.cheat_codes;
    dst.record_games = src.record_games;
    dst.allow_custom_civs = src.allow_custom_civs;
    dst.is_multiplayer = src.is_multiplayer;
    dst.is_scenario_game = src.is_scenario_game;
}

/// `SetDefaults`' plain part after its copy of the lobby's options: all resources, random epochs, cheats on, victory
/// off, the preferred difficulty when it is a known one.
pub fn set_defaults(o: &mut EeAppOptionsFields, l: &EeAppOptionsLimits, preferred_difficulty: u32) {
    o.load_type = 0;
    o.resources = l.resource_levels.wrapping_sub(1);
    o.variant = 0;
    o.epoch_start = l.epochs;
    o.epoch_end = l.epochs.wrapping_sub(1);
    o.map_size = l.map_size_default;
    o.unit_limit = l.unit_limit_default;
    o.wonders_for_victory = l.wonders_default;
    o.game_speed = l.speed_default;
    o.victory = false;
    o.lock_teams = false;
    o.lock_speed = false;
    o.lock_difficulty = false;
    o.reveal_map = false;
    o.cheat_codes = true;
    o.record_games = false;
    o.allow_custom_civs = false;
    o.is_multiplayer = false;
    o.b407 = true;
    o.is_scenario_game = false;
    o.difficulty = 0;
    if preferred_difficulty < l.difficulties {
        o.difficulty = preferred_difficulty;
    }
}

/// `EEGameOptionsPlayer::Load`: the slot's fields in file order, the engine choice from 0.251 (renumbered in 0.253),
/// the loaded type remembered; the first read error.
pub fn load_player<H: SaveHost + ?Sized>(
    h: &mut H,
    p: &mut EeAppOptionsPlayerFields,
    slot: u32,
    major: u32,
    minor: u32,
    l: &EeAppOptionsLimits,
) -> i32 {
    let mut r = h.read_ulong(&mut p.kind);
    if r == OK {
        r = h.load_text(Text::Slot(slot));
    }
    if r == OK {
        r = h.read_float(&mut p.ping);
    }
    if r == OK {
        r = h.read_ulong(&mut p.slot);
    }
    if r == OK {
        r = h.read_ulong(&mut p.color);
    }
    if r == OK {
        r = h.read_ulong(&mut p.team);
    }
    if r == OK {
        r = h.read_ulong(&mut p.starting_citizens);
    }
    if r == OK {
        r = h.read_bool(&mut p.is_local);
    }
    if r == OK {
        r = h.read_bool(&mut p.is_ready);
    }
    if r == OK {
        r = h.read_bool(&mut p.b36);
    }
    // Lobby choices are transient. A saved computer carries its own difficulty in the player archive.
    p.computer_difficulty = None;
    p.engine = CHOICE_CLASSIC;
    if r == OK && (major > 0 || minor >= 251) {
        r = h.read_ulong(&mut p.engine);
        if major == 0 && minor < 253 {
            p.engine = match p.engine {
                1 => CHOICE_FIRST_AI,
                2 => CHOICE_RANDOM,
                _ => CHOICE_CLASSIC,
            };
        }
        if p.engine >= l.engine_choices {
            p.engine = CHOICE_CLASSIC;
        }
    }
    p.loaded_type = p.kind as i32;
    r
}

/// `EEGameOptionsPlayer::Save`; the first write error.
pub fn save_player<H: SaveHost + ?Sized>(h: &mut H, p: &EeAppOptionsPlayerFields, slot: u32) -> i32 {
    let mut r = h.write_ulong(p.kind);
    if r == OK {
        r = h.save_text(Text::Slot(slot));
    }
    let steps: [&dyn Fn(&mut H) -> i32; 9] = [
        &|h| h.write_float(p.ping),
        &|h| h.write_ulong(p.slot),
        &|h| h.write_ulong(p.color),
        &|h| h.write_ulong(p.team),
        &|h| h.write_ulong(p.starting_citizens),
        &|h| h.write_bool(p.is_local),
        &|h| h.write_bool(p.is_ready),
        &|h| h.write_bool(p.b36),
        &|h| h.write_ulong(p.engine),
    ];
    for step in steps {
        if r == OK {
            r = step(h);
        }
    }
    r
}

/// `EEGameOptions::Load`: the sixteen slots, then the options in file order (saves before 0.200 lack the map name);
/// a resource level out of range is the first, an unknown variant the first; the first read error.
pub fn load<H: SaveHost + ?Sized>(
    h: &mut H,
    o: &mut EeAppOptionsFields,
    players: &mut [EeAppOptionsPlayerFields],
    major: u32,
    minor: u32,
    l: &EeAppOptionsLimits,
) -> i32 {
    let mut r = OK;
    for (i, p) in players.iter_mut().enumerate() {
        if r != OK {
            break;
        }
        r = load_player(h, p, i as u32, major, minor, l);
    }
    if r == OK {
        r = h.read_ulong(&mut o.game_speed);
    }
    if r == OK {
        r = h.read_ulong(&mut o.load_type);
    }
    if r == OK {
        r = h.read_ulong(&mut o.variant);
    }
    if r == OK {
        r = h.read_ulong(&mut o.map_size);
    }
    if r == OK {
        r = h.read_long(&mut o.epoch_start);
    }
    if r == OK {
        r = h.read_long(&mut o.epoch_end);
    }
    if r == OK {
        r = h.read_ulong(&mut o.resources);
        if o.resources >= l.resource_levels {
            o.resources = 0;
        }
    }
    if r == OK {
        r = h.read_ulong(&mut o.unit_limit);
    }
    if r == OK {
        r = h.read_ulong(&mut o.wonders_for_victory);
    }
    if r == OK {
        r = h.read_ulong(&mut o.difficulty);
    }
    for v in [
        &mut o.victory,
        &mut o.lock_teams,
        &mut o.lock_speed,
        &mut o.reveal_map,
        &mut o.cheat_codes,
        &mut o.record_games,
        &mut o.allow_custom_civs,
        &mut o.is_multiplayer,
    ] {
        if r == OK {
            r = h.read_bool(v);
        }
    }
    if r == OK {
        r = h.load_text(Text::Option(EE_APP_OPTIONS_CAMPAIGN));
    }
    if r == OK {
        r = h.load_text(Text::Option(EE_APP_OPTIONS_SCENARIO));
    }
    if r == OK {
        r = h.read_ulong(&mut o.campaign_checksum);
    }
    if r == OK {
        r = h.read_bool(&mut o.is_scenario_game);
    }
    if r == OK && !(major == 0 && minor < 200) {
        r = h.load_text(Text::Option(EE_APP_OPTIONS_MAP_NAME));
    }
    // port: Lock Difficulty from 0.287 (an older save's game had none: off)
    o.lock_difficulty = false;
    if r == OK && ee_sim::save_versions::EESaveHasLockDifficulty(major, minor) {
        r = h.read_bool(&mut o.lock_difficulty);
    }
    #[allow(clippy::unnecessary_cast)] // c_ulong is u64 on LP64
    let variant = o.variant as u32;
    if o.variant >= l.variants || !h.variant_known(variant) {
        o.variant = 0;
    }
    r
}

/// `EEGameOptions::Save`: the sixteen slots, then the options (the port's Lock Difficulty last); the first write error.
pub fn save<H: SaveHost + ?Sized>(h: &mut H, o: &EeAppOptionsFields, players: &[EeAppOptionsPlayerFields]) -> i32 {
    let mut r = OK;
    for (i, p) in players.iter().enumerate() {
        if r != OK {
            break;
        }
        r = save_player(h, p, i as u32);
    }
    let steps: [&dyn Fn(&mut H) -> i32; 24] = [
        &|h| h.write_ulong(o.game_speed),
        &|h| h.write_ulong(o.load_type),
        &|h| h.write_ulong(o.variant),
        &|h| h.write_ulong(o.map_size),
        &|h| h.write_long(o.epoch_start),
        &|h| h.write_long(o.epoch_end),
        &|h| h.write_ulong(o.resources),
        &|h| h.write_ulong(o.unit_limit),
        &|h| h.write_ulong(o.wonders_for_victory),
        &|h| h.write_ulong(o.difficulty),
        &|h| h.write_bool(o.victory),
        &|h| h.write_bool(o.lock_teams),
        &|h| h.write_bool(o.lock_speed),
        &|h| h.write_bool(o.reveal_map),
        &|h| h.write_bool(o.cheat_codes),
        &|h| h.write_bool(o.record_games),
        &|h| h.write_bool(o.allow_custom_civs),
        &|h| h.write_bool(o.is_multiplayer),
        &|h| h.save_text(Text::Option(EE_APP_OPTIONS_CAMPAIGN)),
        &|h| h.save_text(Text::Option(EE_APP_OPTIONS_SCENARIO)),
        &|h| h.write_ulong(o.campaign_checksum),
        &|h| h.write_bool(o.is_scenario_game),
        &|h| h.save_text(Text::Option(EE_APP_OPTIONS_MAP_NAME)),
        // port: from 0.287
        &|h| h.write_bool(o.lock_difficulty),
    ];
    for step in steps {
        if r == OK {
            r = step(h);
        }
    }
    r
}

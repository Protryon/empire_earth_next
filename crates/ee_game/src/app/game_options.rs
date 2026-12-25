//! The game's options (`EEGameOptions`, `EEGameOptionsPlayer`; ee/EEGameOptions.h) as records, and their bodies: the
//! constructors' defaults, the validating copy (`operator=`), the lobby's defaults (`SetDefaults`) and the saved game's
//! `Load` and `Save`.
//!
//! What is not plain data is outside the records: the player's name, the four option strings, the read/write lock and
//! the sixteen slots as an array. The bodies reach them through the host by operation (the strings' loads and saves,
//! the map type's check), and the file through typed fields (save_io.rs); the rules' limits arrive as one
//! [`EeAppOptionsLimits`] record filled from gameoptions.yaml and the tables.

use crate::app::save_io::{LoadHost, SaveHost, Text};
use ee_base::fs;
use ee_sim::ai::seat::ComputerEngine;
use ee_sim::save_versions::{SaveFeature, SaveVersion};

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

/// The slot's fields up to the versioned engine choice.
fn load_slot<H: LoadHost + ?Sized>(h: &mut H, p: &mut EeAppOptionsPlayerFields, slot: usize) -> fs::Result<()> {
    h.read_ulong(&mut p.kind)?;
    h.load_text(Text::Slot(slot))?;
    h.read_float(&mut p.ping)?;
    h.read_ulong(&mut p.slot)?;
    h.read_ulong(&mut p.color)?;
    h.read_ulong(&mut p.team)?;
    h.read_ulong(&mut p.starting_citizens)?;
    h.read_bool(&mut p.is_local)?;
    h.read_bool(&mut p.is_ready)?;
    h.read_bool(&mut p.b36)
}

/// The engine choice follows the slot from 0.251 and changed numbers in 0.253.
/// Set the transient lobby defaults and remember the kind even on a short read.
pub fn load_player<H: LoadHost + ?Sized>(
    h: &mut H,
    p: &mut EeAppOptionsPlayerFields,
    slot: usize,
    major: u32,
    minor: u32,
    l: &EeAppOptionsLimits,
) -> fs::Result<()> {
    let result = load_slot(h, p, slot);
    p.loaded_type = p.kind as i32;
    p.computer_difficulty = None;
    p.engine = ComputerEngine::Classic;
    result?;
    if major > 0 || minor >= 251 {
        let mut number = ComputerEngine::Classic.number();
        let engine = h.read_ulong(&mut number);
        if major == 0 && minor < 253 {
            // the first AI came before Random then
            let renumbered = match number {
                1 => ComputerEngine::Listed(0),
                2 => ComputerEngine::Random,
                _ => ComputerEngine::Classic,
            };
            number = renumbered.number();
        }
        p.engine = ComputerEngine::among(number, l.engine_choices);
        engine?;
    }
    Ok(())
}

pub fn save_player<H: SaveHost + ?Sized>(h: &mut H, p: &EeAppOptionsPlayerFields, slot: usize) -> fs::Result<()> {
    h.write_ulong(p.kind)?;
    h.save_text(Text::Slot(slot))?;
    h.write_float(p.ping)?;
    h.write_ulong(p.slot)?;
    h.write_ulong(p.color)?;
    h.write_ulong(p.team)?;
    h.write_ulong(p.starting_citizens)?;
    h.write_bool(p.is_local)?;
    h.write_bool(p.is_ready)?;
    h.write_bool(p.b36)?;
    h.write_ulong(p.engine.number())
}

/// `EEGameOptions::Load`: the sixteen slots, then the options in file order (saves before 0.200 lack the map name);
/// a resource level out of range is the first, an unknown variant the first; the first read error.
pub fn load<H: LoadHost + ?Sized>(
    h: &mut H,
    o: &mut EeAppOptionsFields,
    players: &mut [EeAppOptionsPlayerFields],
    major: u32,
    minor: u32,
    l: &EeAppOptionsLimits,
) -> fs::Result<()> {
    // Old games have no difficulty lock. The variant is validated after
    // any amount of input, including a failure in an earlier slot.
    o.lock_difficulty = false;
    let result = load_options(h, o, players, major, minor, l);
    if o.variant >= l.variants || !h.variant_known(o.variant) {
        o.variant = 0;
    }
    result
}

fn load_options<H: LoadHost + ?Sized>(
    h: &mut H,
    o: &mut EeAppOptionsFields,
    players: &mut [EeAppOptionsPlayerFields],
    major: u32,
    minor: u32,
    l: &EeAppOptionsLimits,
) -> fs::Result<()> {
    for (i, p) in players.iter_mut().enumerate() {
        load_player(h, p, i, major, minor, l)?;
    }
    h.read_ulong(&mut o.game_speed)?;
    h.read_ulong(&mut o.load_type)?;
    h.read_ulong(&mut o.variant)?;
    h.read_ulong(&mut o.map_size)?;
    h.read_long(&mut o.epoch_start)?;
    h.read_long(&mut o.epoch_end)?;
    let resources = h.read_ulong(&mut o.resources);
    if o.resources >= l.resource_levels {
        o.resources = 0;
    }
    resources?;
    h.read_ulong(&mut o.unit_limit)?;
    h.read_ulong(&mut o.wonders_for_victory)?;
    h.read_ulong(&mut o.difficulty)?;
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
        h.read_bool(v)?;
    }
    h.load_text(Text::Campaign)?;
    h.load_text(Text::Scenario)?;
    h.read_ulong(&mut o.campaign_checksum)?;
    h.read_bool(&mut o.is_scenario_game)?;
    if major > 0 || minor >= 200 {
        h.load_text(Text::MapName)?;
    }
    if SaveVersion::new(major, minor).has(SaveFeature::LockDifficulty) {
        h.read_bool(&mut o.lock_difficulty)?;
    }
    Ok(())
}

/// `EEGameOptions::Save`: the sixteen slots, then the options (the port's Lock Difficulty last); the first write error.
pub fn save<H: SaveHost + ?Sized>(
    h: &mut H,
    o: &EeAppOptionsFields,
    players: &[EeAppOptionsPlayerFields],
) -> fs::Result<()> {
    for (i, p) in players.iter().enumerate() {
        save_player(h, p, i)?;
    }
    h.write_ulong(o.game_speed)?;
    h.write_ulong(o.load_type)?;
    h.write_ulong(o.variant)?;
    h.write_ulong(o.map_size)?;
    h.write_long(o.epoch_start)?;
    h.write_long(o.epoch_end)?;
    h.write_ulong(o.resources)?;
    h.write_ulong(o.unit_limit)?;
    h.write_ulong(o.wonders_for_victory)?;
    h.write_ulong(o.difficulty)?;
    h.write_bool(o.victory)?;
    h.write_bool(o.lock_teams)?;
    h.write_bool(o.lock_speed)?;
    h.write_bool(o.reveal_map)?;
    h.write_bool(o.cheat_codes)?;
    h.write_bool(o.record_games)?;
    h.write_bool(o.allow_custom_civs)?;
    h.write_bool(o.is_multiplayer)?;
    h.save_text(Text::Campaign)?;
    h.save_text(Text::Scenario)?;
    h.write_ulong(o.campaign_checksum)?;
    h.write_bool(o.is_scenario_game)?;
    h.save_text(Text::MapName)?;
    h.write_bool(o.lock_difficulty)
}

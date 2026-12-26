//! The game options' bodies (`EEGameOptions`: the constructors, `operator=`, `SetDefaults`, `Load`, `Save`,
//! `GetMapDimensions`, `CanBuyCivilization` and the limits' reads) over [`GameOptions`]: ee_game app
//! game_options.rs decides the plain members, and the texts and slots are handled here.

use super::global_objects as gobj;
use crate::app::game_options::{self, EeAppOptionsFields, EeAppOptionsLimits, EeAppOptionsPlayerFields};
use crate::app::save_io::{LoadHost, SaveHost, Text};
use ee_base::fs;
use ee_sim::app::options::GameOptions;
use ee_sim::ids::LobbySeat;
use ee_sim::rmap::object::GeneratorCatalog;
use ee_sim::units::save_prim::{Primitive, SaveIo};
use ee_sim::wide_text::WideText;

/// `kLoadTypeCount` (ee/EEGameOptions.h).
const LOAD_TYPES: u32 = 6;

pub(crate) struct OptionRules(std::sync::Arc<ee_data::tables::SimulationData>);

impl std::ops::Deref for OptionRules {
    type Target = ee_data::generated::rules_gen::GameOptionRules;
    fn deref(&self) -> &Self::Target {
        &self.0.rules.game_options
    }
}

/// `EEGetRules().game_options`: gameoptions.yaml's rules.
pub(crate) fn option_rules() -> OptionRules {
    OptionRules(super::database::data())
}

/// `EERuleLong` (ee/EERulesWorld.h): a rule number as an unsigned integer, a constant or a dbworld value.
pub(crate) fn rule_long(n: &ee_data::rules::RuleNumber) -> u32 {
    if n.world_row < 0 {
        return n.long as u32;
    }
    let e = super::database::data().entry(n.world_row as u32);
    match n.world_value {
        0 => e.float_value as i32 as u32,
        1 => e.float_value2 as i32 as u32,
        2 => e.long_value as u32,
        _ => e.long_value2,
    }
}

/// Resolve speed exactly once for both a new game and the setup screen's exported speed list.
pub(crate) fn speed_factor(speed: u32) -> f32 {
    // the speed option's factor (gameoptions.yaml speeds; an unknown option: the default speed's)
    let rules = option_rules();
    let speeds = rules.speeds.len() as u32;
    let speed = if speed < speeds { speed } else { rules.speed_default as u32 };
    {
        let n = crate::gamecpp::database::data().rules.game_options.speeds[speed as usize].factor;
        if n.world_row < 0 {
            n.float
        } else {
            let e = crate::gamecpp::database::data().entry(n.world_row as u32);
            if n.world_value == 0 {
                e.float_value
            } else {
                e.float_value2
            }
        }
    }
}

/// `EEGameOptionsDefaults`: what the constructors read (the rules and the epoch count only: the global options are
/// made before the tables, the variants and the AI manifest exist).
fn defaults(epochs: i32) -> EeAppOptionsLimits {
    let r = option_rules();
    EeAppOptionsLimits {
        epochs,
        map_size_default: r.map_size_default as u32,
        speed_default: r.speed_default as u32,
        wonders_default: r.wonders_default as u32,
        ..Default::default()
    }
}

/// `EEGameOptions()`'s plain members (the constructors' defaults).
pub(crate) fn constructed_fields(epochs: i32) -> EeAppOptionsFields {
    game_options::options_default(&defaults(epochs))
}

/// `EEGameOptionsLimits`: gameoptions.yaml's lists and numbers, the tables' sizes (the engine choices only for a
/// load).
fn limits(epochs: i32, load: bool) -> EeAppOptionsLimits {
    let data = super::database::data();
    let r = &data.rules.game_options;
    EeAppOptionsLimits {
        load_types: LOAD_TYPES,
        resource_levels: data.starting_resources.len() as u32,
        variants: data.variants.len() as u32,
        epochs,
        map_sizes: r.map_sizes.len() as u32,
        map_size_default: r.map_size_default as u32,
        difficulties: r.difficulties.len() as u32,
        speeds: r.speeds.len() as u32,
        speed_default: r.speed_default as u32,
        wonders_default: r.wonders_default as u32,
        wonders_maximum: rule_long(&r.wonders_maximum),
        unit_limit_minimum: rule_long(&r.unit_limit_minimum),
        unit_limit_maximum: rule_long(&r.unit_limit_maximum),
        unit_limit_default: rule_long(&r.unit_limit_default),
        engine_choices: if load { crate::cp_engine::engine_choice_count() } else { 0 },
    }
}

/// `EEGameOptions()`: default options (random epochs, normal speed and map size, unit limit 50, three wonders to
/// win) with sixteen empty slots.
pub(crate) fn constructed(epochs: i32) -> GameOptions {
    GameOptions::new(constructed_fields(epochs))
}

/// `operator=`: each out-of-range setting replaced with a default (game_options.rs assign); the names, flags and
/// the sixteen slots copied as they are. A new game's map type must be a known generator's, else the first one's.
/// `epochs` is the World's count (`world.tech().epoch_count()`).
pub(crate) fn assign(options: &mut GameOptions, from: &GameOptions, epochs: i32) {
    assign_with(options, from, &crate::ui_runtime::ui_objects::map_generators(), &limits(epochs, false))
}

fn assign_with(options: &mut GameOptions, from: &GameOptions, catalog: &GeneratorCatalog, limits: &EeAppOptionsLimits) {
    game_options::assign(&mut options.fields, &from.fields, limits);
    if from.fields.load_type == 0 && catalog.find_index(from.map_type.bytes()).is_none() {
        first_generator(&mut options.map_type, catalog);
    } else {
        options.map_type.assign(&from.map_type);
    }
    options.campaign_name.assign(&from.campaign_name);
    options.scenario_name.assign(&from.scenario_name);
    options.map_name.assign(&from.map_name);
    options.players = from.players.clone();
}

/// The map type the first generator's name ("" with none).
fn first_generator(map_type: &mut WideText, catalog: &GeneratorCatalog) {
    let first = (catalog.count() >= 1).then(|| catalog.text(0, false));
    map_type.assign_bytes(first.as_ref().map_or(&[], |name| name.as_bytes()));
}

/// `SetDefaults`: the lobby's defaults (all resources, random epochs, the first map type, cheats on, victory off,
/// the preferred difficulty) with sixteen empty slots.
pub(crate) fn set_lobby_defaults(options: &mut GameOptions, epochs: i32) {
    set_defaults(options, &crate::ui_runtime::ui_objects::map_generators(), epochs)
}

/// Startup sets the defaults before the UI owning this catalog is installed.
pub(super) fn set_defaults(options: &mut GameOptions, catalog: &GeneratorCatalog, epochs: i32) {
    let l = limits(epochs, false);
    // (what the defaults do not set, `campaign_checksum`, stays as the last game's options have it)
    game_options::assign(&mut options.fields, &gobj::last_options().fields, &l);
    // the settings' computer players' level
    let difficulty = gobj::with_settings(|s| s.computer_player_difficulty_level);
    game_options::set_defaults(&mut options.fields, &l, difficulty as u32);
    *options = GameOptions::new(options.fields);
    first_generator(&mut options.map_type, catalog);
}

/// `GetMapDimensions`: the map's width and height in tiles for the map size (0 x 0 for an unknown size).
pub(crate) fn map_dimensions(size: u32) -> (i32, i32) {
    let rules = option_rules();
    let sizes = &rules.map_sizes;
    let tiles = if (size as usize) < sizes.len() { sizes[size as usize].tiles } else { 0 };
    (tiles, tiles)
}

/// `CanBuyCivilization`: not in the scenario editor and not in a scenario game.
pub(crate) fn can_buy_civilization(options: &EeAppOptionsFields) -> bool {
    !crate::ui_runtime::ui_objects::in_scenario_editor() && !options.is_scenario_game
}

/// One of the options' texts in a saved game's file; none for a slot that the options do not have.
fn text(options: &GameOptions, text: Text) -> Option<&WideText> {
    match text {
        Text::Slot(index) => options.players.get(index).map(|player| &player.name),
        Text::Campaign => Some(&options.campaign_name),
        Text::Scenario => Some(&options.scenario_name),
        Text::MapName => Some(&options.map_name),
    }
}

/// As [`text`], to change it.
fn text_mut(options: &mut GameOptions, text: Text) -> Option<&mut WideText> {
    match text {
        Text::Slot(index) => options.players.get_mut(index).map(|player| &mut player.name),
        Text::Campaign => Some(&mut options.campaign_name),
        Text::Scenario => Some(&mut options.scenario_name),
        Text::MapName => Some(&mut options.map_name),
    }
}

/// A saved game's file with the options it holds: its primitives, the slots' names and the strings.
struct OptionsFile<'f, O> {
    options: O,
    file: &'f mut fs::GameFile,
}

impl<O> SaveIo for OptionsFile<'_, O> {
    fn remaining_bytes(&self) -> Option<usize> {
        self.file.remaining_bytes()
    }

    fn transfer(&mut self, field: Primitive<'_>) -> fs::Result<()> {
        self.file.transfer(field)
    }
}
impl LoadHost for OptionsFile<'_, &mut GameOptions> {
    fn load_text(&mut self, which: Text) -> fs::Result<()> {
        text_mut(self.options, which).ok_or(fs::Error::Failed)?.load(self.file)
    }
    fn variant_known(&mut self, index: u32) -> bool {
        super::database::data().game_variant(index as usize).is_some()
    }
}
impl SaveHost for OptionsFile<'_, &GameOptions> {
    fn save_text(&mut self, which: Text) -> fs::Result<()> {
        text(self.options, which).ok_or(fs::Error::Failed)?.save(self.file)
    }
}

fn slots(options: &GameOptions) -> [EeAppOptionsPlayerFields; LobbySeat::COUNT] {
    options.players.each_ref().map(|player| player.fields)
}

/// `Load`: the saved options and all sixteen slots, stopping at the first read error.
pub(crate) fn load(
    options: &mut GameOptions,
    version: ee_sim::save_versions::SaveVersion,
    file: &mut fs::GameFile,
    epochs: i32,
) -> fs::Result<()> {
    let l = limits(epochs, true);
    let (mut fields, mut players) = (options.fields, slots(options));
    let host = &mut OptionsFile { options: &mut *options, file };
    let result = game_options::load(host, &mut fields, &mut players, version, &l);
    options.fields = fields;
    for (player, fields) in options.players.iter_mut().zip(players) {
        player.fields = fields;
    }
    result
}

/// `Save`: the sixteen slots and the options to a saved game (game_options.rs save) -> the first write error.
pub(crate) fn save(options: &GameOptions, file: &mut fs::GameFile) -> fs::Result<()> {
    game_options::save(&mut OptionsFile { options, file }, &options.fields, &slots(options))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn random_and_final_epoch_follow_the_database_for_each_session() {
        use crate::sim_world::WorldCell;
        let a = WorldCell::isolated();
        let b = WorldCell::isolated();
        a.update(std::panic::Location::caller(), |world| {
            let tech = world.tech_mut();
            let tree = tech.global_tree();
            tech.finish_database(tree, 4);
        });
        let epochs = |owner: &dyn ee_sim::world::game_hooks::GameWorld| {
            let options = constructed_fields(owner.inspect(|world| world.tech().epoch_count()));
            (options.epoch_start, options.epoch_end)
        };
        assert_eq!(epochs(&a), (4, 3));
        assert_eq!(epochs(&b), (15, 14));
    }

    #[test]
    fn a_slot_past_the_last_fails_before_reading_options_or_file() {
        let mut file = crate::gamecpp::persistent::MemFile::new(1, 1);
        let mut options = GameOptions::default();
        let which = Text::Slot(LobbySeat::COUNT);
        let load = OptionsFile { options: &mut options, file: file.file() }.load_text(which);
        let save = OptionsFile { options: &options, file: file.file() }.save_text(which);
        assert_eq!([load, save], [Err(fs::Error::Failed); 2]);
    }

    #[test]
    fn each_string_is_its_own() {
        let mut options = GameOptions::default();
        for (which, name) in [(Text::Campaign, "campaign"), (Text::Scenario, "scenario"), (Text::MapName, "map")] {
            text_mut(&mut options, which).unwrap().assign_str(name);
            assert_eq!(text(&options, which).unwrap().bytes(), name.as_bytes());
        }
        text_mut(&mut options, Text::Slot(15)).unwrap().assign_str("last");
        assert_eq!(options.campaign_name.bytes(), b"campaign");
        assert_eq!(options.scenario_name.bytes(), b"scenario");
        assert_eq!(options.map_name.bytes(), b"map");
        assert_eq!((options.map_type.bytes(), options.players[15].name.bytes()), (&b""[..], &b"last"[..]));
        assert_eq!(LOAD_TYPES, 6);
    }
}

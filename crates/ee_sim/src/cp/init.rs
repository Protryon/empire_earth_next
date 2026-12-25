//! `EEComputerPlayer::Init` (0x2f1c8, both constructors) over the record: the difficulty, the default favourite unit
//! classes, the timers and flags, and every tuning value from the computer player behaviour table (`gCPBehaviors`,
//! db\dbcpbehavior.dat; [`EeCpBehavior`] is its record).
//!
//! The attack frequency's bounds read record 21 (Attack Frequency Boundary), the attack delay's record 19 (Attack
//! Frequency Boundaries). The record is zeroed first:
//! the members `Init` does not set (the original left them as `new` gave them) start at 0. The arithmetic is the
//! C++'s: `int * 60000` wrapping, `(long)float` truncating, `int * 0.01f` in f32, the drop-off distance's square
//! root in f64 rounded by `UMFloatToLong`.

#![allow(clippy::unnecessary_cast)]

use ee_base::random::float_to_long;
use ee_data::known;

use super::fields::EeCpFields;
use crate::ids::PlayerId;

pub use ee_data::tables::{EeDataCpBehavior as EeCpBehavior, EE_DATA_CP_BEHAVIORS as EE_CP_BEHAVIORS};

/// `EEDifficultyAILevel`: the computer players' level (0 easy .. 2 hard) of a difficulty, an index into
/// gameoptions.yaml `difficulties` (the game's, or port: a computer seat's own); past the list, the difficulty itself.
pub fn ai_level(rules: &ee_data::rules::Rules, difficulty: u32) -> i32 {
    rules.game_options.difficulties.get(difficulty as usize).map_or(difficulty as i32, |d| d.ai_level as i32)
}

/// `Init`'s values into `p`: `difficulty` is the lobby's AI level, `cheat_cost` whether the cost cheat is on;
/// `table` is the behaviour table's [`EE_CP_BEHAVIORS`] records.
pub fn init(p: &mut EeCpFields, table: &[EeCpBehavior], difficulty: i32, player: PlayerId, cheat_cost: bool) {
    struct Values {
        i1: i32,
        i2: i32,
        fv: f32,
    }
    let b = |k: usize| {
        let row = &table[k];
        Values { i1: row.int_value1, i2: row.int_value2, fv: row.float_value }
    };
    *p = EeCpFields::default();
    p.difficulty = difficulty as u32; // EEDifficultyAILevel(the lobby's difficulty): gameoptions.yaml ai_level
    p.lbd4 = 0;
    p.favorite_land_type = known::unit::INF01_CLUBMAN;
    p.favorite_sea_type = known::unit::S02_STONE_FRIGATE_WAR_RAFT;
    p.favorite_air_type = known::unit::A_FIGHTER10_SOPWITH_CAMEL_F_1;
    p.favorite_space_type = known::unit::SP15_CAPITAL_SHIP;
    p.seed = i32::from(player.raw() % 10);
    p.next_attack_time = 0;
    p.can_attack = true;
    p.is_started = false;
    p.lf24 = 0;
    p.lcc8 = 0;
    p.lccc = 0;
    p.lcd0 = 0;
    p.lcd4 = 0;
    p.next_enable_time = 0;
    p.is_enable_time_set = false;
    p.last_damaged_time = 0;
    p.building_damaged = false;
    p.citizen_damaged = false;
    p.active = true;
    p.ignore_others = false;
    p.next_population_time = 0;
    p.population_cap = 0;
    p.next_expansion_time = 0;
    p.next_island_expansion_time = 0;
    p.uses_fishing = false;
    p.assist_allies_delay_easy = b(4).i1.wrapping_mul(60000) as i32;
    p.assist_allies_delay_medium = b(4).i2.wrapping_mul(60000) as i32;
    p.assist_allies_delay_hard = (b(4).fv as i32).wrapping_mul(60000) as i32;
    p.naval_unit_weight = b(111).fv;
    p.air_unit_weight = b(112).fv;
    p.max_flame_throwers = b(113).i1 as i32;
    p.unit_cost_medium = b(67).fv;
    p.carrier_max_per_group = b(52).i1 as i32;
    p.carrier_pop_percentage = b(52).fv;
    p.carrier_chance = (b(52).i2 as f32) * 0.01;
    p.num_air_explorers = b(10).i1 as i32;
    p.computer_aggression = b(91).fv;
    p.attack_enemy_chance = b(25).i1 as i32;
    p.attack_to_claim_resource_chance = b(26).i1 as i32;
    p.attack_for_revenge_chance = b(27).i1 as i32;
    p.attack_group_size_max = b(13).i2 as i32;
    p.attack_group_size_min = b(13).i1 as i32;
    p.attack_frequency_per_epoch = b(22).fv;
    p.attack_frequency_modifier_easy = b(7).i1 as i32;
    p.attack_frequency_modifier_hard = b(7).i2 as i32;
    p.attack_frequency_ceiling = b(21).i2 as i32;
    p.attack_frequency_floor = b(21).i1 as i32;
    p.attack_frequency_max = b(6).i2 as i32;
    p.attack_frequency_min = b(6).i1 as i32;
    p.initial_attack_delay_per_epoch = b(18).i1 as i32;
    p.attack_delay_modifier_easy = b(2).i1 as i32;
    p.attack_delay_modifier_hard = b(2).i2 as i32;
    p.attack_delay_ceiling = b(19).i2 as i32;
    p.attack_delay_floor = b(19).i1 as i32;
    p.initial_attack_delay_max = b(1).i2 as i32;
    p.initial_attack_delay_min = b(1).i1 as i32;
    p.specialized_unit_percentage = b(45).fv;
    p.attack_group_modifier_easy = b(11).i1 as i32;
    p.attack_group_modifier_medium = b(11).i2 as i32;
    p.attack_group_modifier_hard = (b(11).fv as i32) as i32;
    p.rps_selection_non_islands = b(53).fv;
    p.rps_selection_islands = b(110).fv;
    p.specialized_unit_chance = b(54).fv;
    p.bonzai_attack_level = b(120).i1 as i32;
    p.dm_early_attack_time = b(105).i2.wrapping_mul(60000) as u32;
    p.dm_early_attack_scale = (b(105).i1 as f32) * 0.01;
    p.town_guard_percentage = b(90).fv;
    p.ld78 = b(17).i1 as i32;
    p.ld7c = b(16).i1 as i32;
    p.citizen_percentage = b(3).fv;
    p.unit_cost_reduction_easy = b(96).i1 as i32;
    p.unit_cost_reduction_hard = b(96).i2 as i32;
    p.defense_group_size_max = b(87).i2 as i32;
    p.defense_group_size_min = b(87).i1 as i32;
    p.epoch_frequency_max = b(28).i2 as i32;
    p.epoch_frequency_min = b(28).i1 as i32;
    p.epoch_catch_up_max = b(102).i2 as i32;
    p.epoch_catch_up_min = b(102).i1 as i32;
    p.epoch_catch_up_easy = (b(107).i1 as f32) * 0.01;
    p.epoch_catch_up_hard = (b(107).i2 as f32) * 0.01;
    p.epoch_catch_up_deathmatch = b(107).fv * 0.01;
    p.epoch_frequency_modifier_easy = b(29).i1 as i32;
    p.epoch_frequency_modifier_hard = b(29).i2 as i32;
    p.expansion_timer_easy = b(97).i1 as i32;
    p.expansion_timer_medium = b(97).i2 as i32;
    p.expansion_timer_hard = (b(97).fv as i32) as i32;
    p.guard_continent_percentage = b(71).fv;
    p.guard_chokepoint_air_percentage = b(77).fv;
    p.guard_chokepoint_percentage = b(70).fv;
    p.guard_high_ground_percentage = b(72).fv;
    p.fc38 = b(79).fv;
    p.fc3c = b(83).fv;
    p.fc40 = b(80).fv;
    p.fc44 = b(74).fv;
    p.fc48 = b(84).fv;
    p.fc4c = b(81).fv;
    p.fc50 = b(75).fv;
    p.fc54 = b(85).fv;
    p.fc58 = b(76).fv;
    p.guard_town_percentage = b(78).fv;
    p.guard_town_land_percentage = b(73).fv;
    p.guard_waterway_percentage = b(82).fv;
    p.hero_max_per_group = b(51).i1 as i32;
    p.hero_pop_percentage = b(51).fv;
    p.hero_chance = (b(51).i2 as f32) * 0.01;
    p.num_improved_unit_types = b(46).i1 as i32;
    p.num_improved_attributes = b(47).i1 as i32;
    p.replenish_delay_max = b(89).i2 as i32;
    p.replenish_delay_min = b(89).i1 as i32;
    p.num_land_explorers = b(8).i1 as i32;
    p.num_choke_points_to_guard = b(86).i1 as i32;
    p.anti_air_max = (b(109).fv as i32) as i32;
    p.airport_max = (b(36).fv as i32) as i32;
    p.archery_range_max = (b(31).fv as i32) as i32;
    p.barracks_max = (b(30).fv as i32) as i32;
    p.dock_max = (b(33).fv as i32) as i32;
    p.granary_max = (b(41).fv as i32) as i32;
    p.hospital_max = (b(40).fv as i32) as i32;
    p.cyber_factory_max = (b(37).fv as i32) as i32;
    p.cyber_lab_max = (b(42).fv as i32) as i32;
    p.naval_yard_max = (b(35).fv as i32) as i32;
    p.university_max = (b(38).fv as i32) as i32;
    p.siege_factory_max = (b(34).fv as i32) as i32;
    p.space_dock_max = (b(117).fv as i32) as i32;
    p.stable_max = (b(32).fv as i32) as i32;
    p.tank_factory_max = (b(108).fv as i32) as i32;
    p.temple_max = (b(39).fv as i32) as i32;
    p.tower_max = b(95).i2 as i32;
    p.defensive_unit_cap = b(20).fv;
    p.siege_weapon_percentage = b(119).fv * 0.01;
    p.max_attack_response_range = b(48).fv;
    p.min_military_buildings_easy = b(103).i1 as i32;
    p.min_military_buildings_easy_dm = b(103).i2 as i32;
    p.min_military_buildings_medium = b(106).i1 as i32;
    p.min_military_buildings_medium_dm = b(106).i2 as i32;
    p.min_military_buildings_hard = b(104).i1 as i32;
    p.min_military_buildings_hard_dm = b(104).i2 as i32;
    p.military_pop_percentage = b(43).fv;
    p.aid_threat_threshold = b(69).fv;
    p.pop_limit_adjustment_easy = b(98).i1 as i32;
    p.pop_limit_adjustment_medium = b(98).i2 as i32;
    p.pop_limit_adjustment_hard = (b(98).fv as i32) as i32;
    p.priest_max_per_group = b(49).i1 as i32;
    p.priest_pop_percentage = b(49).fv;
    p.priest_chance = (b(49).i2 as f32) * 0.01;
    p.prophet_max_per_group = b(50).i1 as i32;
    p.prophet_pop_percentage = b(50).fv;
    p.prophet_chance = (b(50).i2 as f32) * 0.01;
    p.research_frequency = b(15).i1 as i32;
    p.research_frequency_modifier_easy = b(23).i1 as i32;
    p.research_frequency_modifier_hard = b(23).i2 as i32;
    p.drop_off_distance = b(14).i1 as i32;
    p.extra_resources = b(101).i1 as i32;
    p.num_sea_explorers = b(9).i1 as i32;
    p.town_center_upgrade_timer = b(99).i1 as i32;
    p.max_enabled_managers = b(66).i1 as i32;
    p.manager_attack_wait = b(65).i1 as i32;
    p.manager_epoch_advance_wait = b(64).i1 as i32;
    p.enable_stock_production = b(58).i1 as i32;
    p.enable_stock_resource = b(56).i1 as i32;
    p.enable_stock_civilization = b(55).i1 as i32;
    p.enable_stock_exploration = b(62).i1 as i32;
    p.enable_stock_defense = b(61).i1 as i32;
    p.enable_stock_build = b(59).i1 as i32;
    p.le80 = b(60).i1 as i32;
    p.enable_stock_research = b(57).i1 as i32;
    p.enable_stock_combat = b(63).i1 as i32;
    p.enable_interval = b(68).fv;
    p.military_count_weight = (b(12).i1 as f32) * 0.01;
    p.worker_count_weight = (b(12).i2 as f32) * 0.01;
    p.units_per_anti_air_building = b(109).i1 as i32;
    p.units_per_airport = b(36).i1 as i32;
    p.units_per_archery_range = b(31).i1 as i32;
    p.units_per_barracks = b(30).i1 as i32;
    p.units_per_dock = b(33).i1 as i32;
    p.units_per_granary = b(41).i1 as i32;
    p.units_per_hospital = b(40).i1 as i32;
    p.units_per_cyber_factory = b(37).i1 as i32;
    p.units_per_cyber_lab = b(42).i1 as i32;
    p.units_per_naval_yard = b(35).i1 as i32;
    p.units_per_university = b(38).i1 as i32;
    p.units_per_siege_factory = b(34).i1 as i32;
    p.units_per_space_dock = b(117).i1 as i32;
    p.units_per_stable = b(32).i1 as i32;
    p.units_per_tank_factory = b(108).i1 as i32;
    p.units_per_temple = b(39).i1 as i32;
    p.units_per_tower = b(95).i1 as i32;
    p.capitol_upgrade_timer = b(100).i1 as i32;
    p.tower_spacing = b(95).fv;
    p.ships_to_maintain_dm_easy = b(44).i1 as i32;
    p.ships_to_maintain_dm_medium = b(44).i2 as i32;
    p.ships_to_maintain_dm_hard = (b(44).fv as i32) as i32;
    p.ships_to_maintain_easy = b(5).i1 as i32;
    p.ships_to_maintain_medium = b(5).i2 as i32;
    p.ships_to_maintain_hard = (b(5).fv as i32) as i32;
    p.ship_maintenance_timer = b(118).i1 as i32;
    p.defensive_unit_update_easy = b(88).i1.wrapping_mul(60000) as i32;
    p.defensive_unit_update_medium = b(88).i2.wrapping_mul(60000) as i32;
    p.defensive_unit_update_hard = (b(88).fv as i32).wrapping_mul(60000) as i32;
    p.dm_defensive_unit_update_easy = b(116).i1.wrapping_mul(60000) as i32;
    p.dm_defensive_unit_update_medium = b(116).i2.wrapping_mul(60000) as i32;
    p.dm_defensive_unit_update_hard = (b(116).fv as i32).wrapping_mul(60000) as i32;
    p.town_guard_update_easy = b(114).i1.wrapping_mul(60000) as i32;
    p.town_guard_update_medium = b(114).i2.wrapping_mul(60000) as i32;
    p.town_guard_update_hard = (b(114).fv as i32).wrapping_mul(60000) as i32;
    p.dm_town_guard_update_easy = b(115).i1.wrapping_mul(60000) as i32;
    p.dm_town_guard_update_medium = b(115).i2.wrapping_mul(60000) as i32;
    p.dm_town_guard_update_hard = (b(115).fv as i32).wrapping_mul(60000) as i32;
    p.island_expansion_timer_easy = b(121).i1 as i32;
    p.island_expansion_timer_medium = b(121).i2 as i32;
    p.island_expansion_timer_hard = (b(121).fv as i32) as i32;
    p.dm_attack_frequency_modifier_easy = (b(122).i1 as f32) * 0.01;
    p.dm_attack_frequency_modifier_medium = (b(122).i2 as f32) * 0.01;
    p.dm_attack_frequency_modifier_hard = b(122).fv * 0.01;
    p.dm_initial_attack_modifier_easy = (b(123).i1 as f32) * 0.01;
    p.dm_initial_attack_modifier_medium = (b(123).i2 as f32) * 0.01;
    p.dm_initial_attack_modifier_hard = b(123).fv * 0.01;
    p.ld50 = 1;
    p.ld54 = 1;
    p.ld48 = 1;
    p.ld4c = 1;
    p.lf14 = -1;
    p.lf18 = -1;
    p.lf1c = -1;
    p.lf20 = -1;
    p.drop_off_distance = float_to_long((p.drop_off_distance as f64).sqrt() as f32) as i32;
    p.can_build = true;
    p.is_cheating = cheat_cost; // EECPCheatOn(kAICheatCost): EE_AI_CHEATS (the original: always true)
    p.can_defend = true;
    p.bf4e = true;
    p.can_explore = true;
    p.can_gather = true;
    p.is_citizen_percentage_set = true;
    p.replace_on_load = false;
    p.regroup_pending = false;
    p.attack_started = false;
}

#[cfg(test)]
#[path = "init_tests.rs"]
mod tests;

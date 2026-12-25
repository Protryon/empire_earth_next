//! Computer player tuning, timers, flags and owned lists.
//! Save files and the CPEV capture each encode their own sequence of fields.

use super::lists::EeCpLists;
use crate::ids::ClassId;

/// `EEComputerPlayer`'s plain members, `lbd4` (+0xbd4) to `attack_started` (+0xf56), in the class's order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EeCpFields {
    /// (unsigned: Load)
    pub lbd4: u32,
    /// +0xbd8 0 or 2 (GetResearchFrequencyModifier; CheckBuildingCounts picks +0xe14/+0xe24/+0xe1c by it) (provisional name; unsigned: Load)
    pub difficulty: u32,
    pub favorite_land_type: ClassId,
    pub favorite_sea_type: ClassId,
    pub favorite_air_type: ClassId,
    pub favorite_space_type: ClassId,
    pub unit_cost_medium: f32,
    /// +0xbf0 (fld at 0x47346f)
    pub computer_aggression: f32,
    pub carrier_chance: f32,
    pub carrier_pop_percentage: f32,
    pub attack_frequency_per_epoch: f32,
    pub specialized_unit_percentage: f32,
    pub rps_selection_non_islands: f32,
    pub rps_selection_islands: f32,
    pub specialized_unit_chance: f32,
    /// +0xc10 (EECPDefenseCommander 0x783e7: the aid chance)
    pub town_guard_percentage: f32,
    /// +0xc14 (fld at 0x4734d2)
    pub citizen_percentage: f32,
    pub dm_early_attack_scale: f32,
    pub epoch_catch_up_easy: f32,
    pub epoch_catch_up_hard: f32,
    pub epoch_catch_up_deathmatch: f32,
    /// +0xc28
    pub guard_continent_percentage: f32,
    /// +0xc2c
    pub guard_chokepoint_air_percentage: f32,
    /// +0xc30
    pub guard_chokepoint_percentage: f32,
    /// +0xc34
    pub guard_high_ground_percentage: f32,
    pub fc38: f32,
    pub fc3c: f32,
    pub fc40: f32,
    pub fc44: f32,
    pub fc48: f32,
    pub fc4c: f32,
    pub fc50: f32,
    pub fc54: f32,
    pub fc58: f32,
    /// +0xc5c
    pub guard_town_percentage: f32,
    /// +0xc60
    pub guard_town_land_percentage: f32,
    pub guard_waterway_percentage: f32,
    pub hero_chance: f32,
    pub hero_pop_percentage: f32,
    /// +0xc70 (EECPDefenseCommander 0x799fa: the defense share)
    pub defensive_unit_cap: f32,
    /// (float: Load/Init)
    pub siege_weapon_percentage: f32,
    /// (float: Load/Init)
    pub max_attack_response_range: f32,
    /// (float: Load/Init)
    pub military_pop_percentage: f32,
    /// +0xc80 (EECPDefenseCommander 0x785cb: the allies' threat limit)
    pub aid_threat_threshold: f32,
    /// (float: Load/Init)
    pub priest_pop_percentage: f32,
    /// (float: Load/Init)
    pub priest_chance: f32,
    /// (float: Load/Init)
    pub prophet_pop_percentage: f32,
    /// (float: Load/Init)
    pub prophet_chance: f32,
    /// (float: Load/Init)
    pub enable_interval: f32,
    /// +0xc98 (EECPIntelligencePlayerFile::Update: the worker-count weight) (provisional name)
    pub worker_count_weight: f32,
    /// +0xc9c (Update: the military-count weight) (provisional name)
    pub military_count_weight: f32,
    /// (float: Load/Init)
    pub naval_unit_weight: f32,
    /// (float: Load/Init)
    pub air_unit_weight: f32,
    /// +0xca8 (float: EECPResourceCenter::FindBuildSite 0x48bee3 flds it)
    pub tower_spacing: f32,
    /// (float: Load/Init)
    pub dm_attack_frequency_modifier_easy: f32,
    /// (float: Load/Init)
    pub dm_attack_frequency_modifier_medium: f32,
    /// (float: Load/Init)
    pub dm_attack_frequency_modifier_hard: f32,
    /// (float: Load/Init)
    pub dm_initial_attack_modifier_easy: f32,
    /// (float: Load/Init)
    pub dm_initial_attack_modifier_medium: f32,
    /// (float: Load/Init)
    pub dm_initial_attack_modifier_hard: f32,
    pub lcc4: i32,
    pub lcc8: i32,
    pub lccc: i32,
    pub lcd0: i32,
    pub lcd4: i32,
    /// +0xcd8 (EECPPlayerInteractionManager's ctor 0x895de copies it)
    pub seed: i32,
    pub ships_to_maintain_dm_easy: i32,
    pub ships_to_maintain_dm_medium: i32,
    pub ships_to_maintain_dm_hard: i32,
    pub ships_to_maintain_easy: i32,
    pub ships_to_maintain_medium: i32,
    pub ships_to_maintain_hard: i32,
    pub ship_maintenance_timer: i32,
    /// +0xcf8 (EECPMilitaryAidPackage 0x84e42: the aid delay against a human, by difficulty) (provisional name)
    pub assist_allies_delay_easy: i32,
    /// +0xcfc
    pub assist_allies_delay_medium: i32,
    /// +0xd00
    pub assist_allies_delay_hard: i32,
    pub population_cap: i32,
    pub carrier_max_per_group: i32,
    /// +0xd0c (EECPExplorationManager::Update: the wanted explorers of kind 2 when +0xf55)
    pub num_air_explorers: i32,
    pub attack_enemy_chance: i32,
    pub attack_to_claim_resource_chance: i32,
    pub attack_for_revenge_chance: i32,
    pub attack_group_size_max: i32,
    pub attack_group_size_min: i32,
    pub attack_frequency_modifier_easy: i32,
    pub attack_frequency_modifier_hard: i32,
    pub attack_frequency_ceiling: i32,
    pub attack_frequency_floor: i32,
    pub attack_frequency_max: i32,
    pub attack_frequency_min: i32,
    pub initial_attack_delay_per_epoch: i32,
    pub attack_delay_modifier_easy: i32,
    pub attack_delay_modifier_hard: i32,
    pub ld48: i32,
    pub ld4c: i32,
    pub ld50: i32,
    pub ld54: i32,
    pub attack_delay_ceiling: i32,
    pub attack_delay_floor: i32,
    /// +0xd60 (EECPDefenseCommander 0x78866: minutes before the citizens' raid)
    pub initial_attack_delay_max: i32,
    pub initial_attack_delay_min: i32,
    pub attack_group_modifier_easy: i32,
    pub attack_group_modifier_medium: i32,
    pub attack_group_modifier_hard: i32,
    /// +0xd74 (EECPDefenseCommander 0x78866: the building count limit)
    pub bonzai_attack_level: i32,
    pub ld78: i32,
    pub ld7c: i32,
    pub unit_cost_reduction_easy: i32,
    pub unit_cost_reduction_hard: i32,
    pub defense_group_size_max: i32,
    pub defense_group_size_min: i32,
    pub epoch_frequency_max: i32,
    pub epoch_frequency_min: i32,
    pub epoch_frequency_modifier_easy: i32,
    pub epoch_frequency_modifier_hard: i32,
    pub epoch_catch_up_min: i32,
    pub epoch_catch_up_max: i32,
    pub expansion_timer_easy: i32,
    pub expansion_timer_medium: i32,
    pub expansion_timer_hard: i32,
    pub hero_max_per_group: i32,
    pub num_improved_attributes: i32,
    pub num_improved_unit_types: i32,
    pub replenish_delay_max: i32,
    pub replenish_delay_min: i32,
    pub num_land_explorers: i32,
    pub num_choke_points_to_guard: i32,
    pub anti_air_max: i32,
    pub airport_max: i32,
    pub archery_range_max: i32,
    pub barracks_max: i32,
    pub dock_max: i32,
    pub granary_max: i32,
    pub hospital_max: i32,
    pub cyber_factory_max: i32,
    pub cyber_lab_max: i32,
    pub naval_yard_max: i32,
    pub siege_factory_max: i32,
    pub space_dock_max: i32,
    pub stable_max: i32,
    pub tank_factory_max: i32,
    pub temple_max: i32,
    pub tower_max: i32,
    pub university_max: i32,
    pub min_military_buildings_easy: i32,
    pub min_military_buildings_easy_dm: i32,
    pub min_military_buildings_medium: i32,
    pub min_military_buildings_medium_dm: i32,
    pub min_military_buildings_hard: i32,
    pub min_military_buildings_hard_dm: i32,
    pub pop_limit_adjustment_easy: i32,
    pub pop_limit_adjustment_medium: i32,
    pub pop_limit_adjustment_hard: i32,
    pub priest_max_per_group: i32,
    pub prophet_max_per_group: i32,
    /// +0xe40 (EECPResearchManager::SetNextTime 0x8b1fb scales it by GetResearchFrequencyModifier)
    pub research_frequency: i32,
    pub research_frequency_modifier_easy: i32,
    pub research_frequency_modifier_hard: i32,
    pub drop_off_distance: i32,
    pub extra_resources: i32,
    pub num_sea_explorers: i32,
    pub town_center_upgrade_timer: i32,
    pub max_enabled_managers: i32,
    pub manager_attack_wait: i32,
    pub manager_epoch_advance_wait: i32,
    pub enable_stock_production: i32,
    pub enable_stock_resource: i32,
    pub enable_stock_civilization: i32,
    pub enable_stock_exploration: i32,
    pub enable_stock_defense: i32,
    pub enable_stock_build: i32,
    pub le80: i32,
    pub enable_stock_research: i32,
    pub enable_stock_combat: i32,
    pub units_per_anti_air_building: i32,
    pub units_per_airport: i32,
    pub units_per_archery_range: i32,
    pub units_per_barracks: i32,
    pub units_per_dock: i32,
    pub units_per_granary: i32,
    pub units_per_hospital: i32,
    pub units_per_cyber_factory: i32,
    pub units_per_cyber_lab: i32,
    pub units_per_naval_yard: i32,
    pub units_per_siege_factory: i32,
    pub units_per_space_dock: i32,
    pub units_per_stable: i32,
    pub units_per_tank_factory: i32,
    pub units_per_temple: i32,
    pub units_per_tower: i32,
    pub units_per_university: i32,
    pub capitol_upgrade_timer: i32,
    pub max_flame_throwers: i32,
    /// +0xed8
    pub town_guard_update_easy: i32,
    /// +0xedc
    pub town_guard_update_medium: i32,
    /// +0xee0
    pub town_guard_update_hard: i32,
    /// +0xee4
    pub dm_town_guard_update_easy: i32,
    /// +0xee8
    pub dm_town_guard_update_medium: i32,
    /// +0xeec
    pub dm_town_guard_update_hard: i32,
    pub defensive_unit_update_easy: i32,
    pub defensive_unit_update_medium: i32,
    pub defensive_unit_update_hard: i32,
    pub dm_defensive_unit_update_easy: i32,
    pub dm_defensive_unit_update_medium: i32,
    pub dm_defensive_unit_update_hard: i32,
    pub island_expansion_timer_easy: i32,
    pub island_expansion_timer_medium: i32,
    pub island_expansion_timer_hard: i32,
    pub lf14: i32,
    pub lf18: i32,
    pub lf1c: i32,
    pub lf20: i32,
    pub lf24: i32,
    /// (unsigned: Load)
    pub next_attack_time: u32,
    /// (unsigned: Load)
    pub next_enable_time: u32,
    pub last_damaged_time: i32,
    pub next_population_time: i32,
    /// (unsigned: Load)
    pub next_expansion_time: u32,
    /// (unsigned: Load)
    pub dm_early_attack_time: u32,
    /// (unsigned: Load)
    pub next_island_expansion_time: u32,
    pub can_attack: bool,
    /// +0xf45 (set: Update skips the managers)
    pub is_started: bool,
    pub is_enable_time_set: bool,
    pub citizen_damaged: bool,
    pub building_damaged: bool,
    /// +0xf49 (Update is only called while set; provisional name)
    pub active: bool,
    pub uses_fishing: bool,
    pub is_cheating: bool,
    pub can_build: bool,
    pub can_explore: bool,
    pub bf4e: bool,
    pub can_gather: bool,
    pub can_defend: bool,
    pub is_citizen_percentage_set: bool,
    pub ignore_others: bool,
    pub replace_on_load: bool,
    pub regroup_pending: bool,
    pub attack_started: bool,
    /// Runtime lists are initialized separately and excluded from the CPEV fields hash.
    pub lists: Option<Box<EeCpLists>>,
}

impl EeCpFields {
    /// Loading updates tuning and history in a detached snapshot. The host
    /// restores centres on the live player and keeps their handles.
    pub(super) fn apply_load(&mut self, mut loaded: Self) {
        if let (Some(live), Some(saved)) = (&mut self.lists, &mut loaded.lists) {
            live.history = std::mem::take(&mut saved.history);
        }
        loaded.lists = self.lists.take();
        *self = loaded;
    }

    /// The lists (made by `Init`: a computer player's record always has them after it).
    pub fn lists(&self) -> &EeCpLists {
        self.lists.as_deref().expect("ee_sim::cp: the computer player's lists (made by Init)")
    }
    /// The lists, to change.
    pub fn lists_mut(&mut self) -> &mut EeCpLists {
        self.lists.as_deref_mut().expect("ee_sim::cp: the computer player's lists (made by Init)")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cp::lists::new_center;

    #[test]
    fn loading_history_keeps_live_centers_and_callback_changes() {
        let mut live = EeCpFields { lists: Some(Box::default()), ..Default::default() };
        live.lists_mut().centers.push(new_center());
        let first = live.lists().handle_at(0);
        let mut loaded = live.clone();
        loaded.difficulty = 3;
        loaded.lists_mut().history.push((ClassId::new(2), 4));
        live.lists_mut().centers.push(new_center());
        let second = live.lists().handle_at(1);
        live.lists_mut().kill.push(45);
        live.apply_load(loaded);
        assert_eq!(live.difficulty, 3);
        assert_eq!(live.lists().history, [(ClassId::new(2), 4)]);
        assert_eq!(live.lists().kill, [45]);
        assert_eq!(live.lists().handles().collect::<Vec<_>>(), [first, second]);
    }
}

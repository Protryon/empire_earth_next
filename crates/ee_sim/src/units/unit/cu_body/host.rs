//! What a citizen, soldier or building asks of the game: its host's traits.

use super::*;
use crate::units::player_stats::Statistic;

pub trait UnitProperties {
    #[cfg(test)]
    fn research_node(
        &mut self,
        unit: Option<UnitHandle>,
        technology: TechnologyId,
        sim_world: &mut crate::World,
    ) -> Option<TechNodeId>;
    #[cfg(test)]
    fn current_node(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) -> Option<TechNodeId>;
    #[cfg(test)]
    fn unload_research_media(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World);
    #[cfg(test)]
    fn node_unit_class(
        &mut self,
        unit: Option<UnitHandle>,
        node: Option<TechNodeId>,
        sim_world: &mut crate::World,
    ) -> i64;
    #[cfg(test)]
    fn set_node_allowed(
        &mut self,
        unit: Option<UnitHandle>,
        node: Option<TechNodeId>,
        allowed: bool,
        sim_world: &mut crate::World,
    );
    #[cfg(test)]
    fn unit_upgrade(
        &mut self,
        unit: Option<UnitHandle>,
        target: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> u64;
    #[cfg(test)]
    fn upgrade_area_template(
        &mut self,
        unit: Option<UnitHandle>,
        player: Option<PlayerHandle>,
        index: usize,
        sim_world: &mut crate::World,
    ) -> Option<AreaTemplate>;
    #[cfg(test)]
    fn keep_strongest(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World);
    #[cfg(test)]
    fn release_container(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World);
    #[cfg(test)]
    fn held_clear_holder(&mut self, unit: Option<UnitHandle>, index: i64, sim_world: &mut crate::World);
    #[cfg(test)]
    fn held_dereference(&mut self, unit: Option<UnitHandle>, index: i64, sim_world: &mut crate::World);
    #[cfg(test)]
    fn build_target_dereference(&mut self, unit: Option<UnitHandle>, index: i64, sim_world: &mut crate::World);
    #[cfg(test)]
    fn build_queue(
        &mut self,
        unit: Option<UnitHandle>,
        step: crate::units::cu_world::BuildQueueStep,
        sim_world: &crate::World,
    ) -> Option<Option<UnitHandle>>;
    #[cfg(test)]
    fn citizen_front_dereference(
        &mut self,
        unit: Option<UnitHandle>,
        target: Option<UnitHandle>,
        sim_world: &mut crate::World,
    );
    #[cfg(test)]
    fn cargo_dereference_at(&mut self, unit: Option<UnitHandle>, index: i64, sim_world: &mut crate::World);
    #[cfg(test)]
    fn first_queue_len(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) -> usize;
    #[cfg(test)]
    fn queue_front_goal(
        &mut self,
        unit: Option<UnitHandle>,
        queue: usize,
        sim_world: &mut crate::World,
    ) -> Option<GoalId>;
    #[cfg(test)]
    fn queue_goal_count(&mut self, unit: Option<UnitHandle>, queue: usize, sim_world: &mut crate::World) -> usize;
    #[cfg(test)]
    fn unit_goal_count(&mut self, other: Option<UnitHandle>, queue: usize, sim_world: &mut crate::World) -> usize;
    #[cfg(test)]
    fn queue_goal_at(
        &mut self,
        unit: Option<UnitHandle>,
        slot: (usize, usize),
        sim_world: &mut crate::World,
    ) -> Option<GoalId>;
    #[cfg(test)]
    fn unit_goal_at(
        &mut self,
        other: Option<UnitHandle>,
        slot: (usize, usize),
        sim_world: &mut crate::World,
    ) -> Option<GoalId>;
    #[cfg(test)]
    fn goal_changed(
        &mut self,
        unit: Option<UnitHandle>,
        goal: Option<GoalId>,
        slot: (usize, usize),
        sim_world: &mut crate::World,
    ) -> bool;
    #[cfg(test)]
    fn stats_area_template(
        &mut self,
        unit: Option<UnitHandle>,
        index: usize,
        sim_world: &mut crate::World,
    ) -> Option<AreaTemplate>;
    #[cfg(test)]
    fn model_start_frame(&mut self, graphic: &AnimationModel, part: i64, sim_world: &mut crate::World) -> i32;
    #[cfg(test)]
    fn model_last_frame(&mut self, graphic: &AnimationModel, part: i64, sim_world: &mut crate::World) -> i32;
    fn model_sound1_frame(&mut self, graphic: &AnimationModel, part: i64, sim_world: &mut crate::World) -> u32;
    fn model_sound2_frame(&mut self, graphic: &AnimationModel, part: i64, sim_world: &mut crate::World) -> u32;
    fn graphic_start_frame(&mut self, graphic: &AnimationModel, part: i64, sim_world: &mut crate::World) -> u32;
    fn graphic_frame_count(&mut self, graphic: &AnimationModel, part: i64, sim_world: &mut crate::World) -> u32;
    fn graphic_last_frame(&mut self, graphic: &AnimationModel, part: i64, sim_world: &mut crate::World) -> u32;
    #[cfg(test)]
    fn replace_cargo_with_this(
        &mut self,
        unit: Option<UnitHandle>,
        replacement: (Option<UnitHandle>, Option<UnitHandle>),
        sim_world: &mut crate::World,
    );
    fn unit_start_action(&mut self, other: Option<UnitHandle>, action: EEUnitActionID, sim_world: &mut crate::World);
    #[cfg(test)]
    fn cargo_added(
        &mut self,
        unit: Option<UnitHandle>,
        cargo: Option<UnitHandle>,
        flag: bool,
        sim_world: &mut crate::World,
    );
    #[cfg(test)]
    fn cargo_removed(&mut self, unit: Option<UnitHandle>, cargo: Option<UnitHandle>, sim_world: &mut crate::World);
    #[cfg(test)]
    fn cargo_unloaded(&mut self, unit: Option<UnitHandle>, cargo: Option<UnitHandle>, sim_world: &mut crate::World);
    #[cfg(test)]
    fn can_stand_on(&mut self, unit: Option<UnitHandle>, tile: (i64, i64), sim_world: &mut crate::World) -> bool;
    #[cfg(test)]
    fn move_to_tile(&mut self, unit: Option<UnitHandle>, tile: (i32, i32), sim_world: &mut crate::World);
    #[cfg(test)]
    fn move_to_update(
        &mut self,
        unit: Option<UnitHandle>,
        update: bool,
        tile: (i32, i32),
        sim_world: &mut crate::World,
    );
    fn move_to_location(
        &mut self,
        unit: Option<UnitHandle>,
        update: bool,
        point: [f32; 2],
        sim_world: &mut crate::World,
    );

    #[cfg(test)]
    fn unit_tile(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> Option<crate::ids::TileHandle>;
    #[cfg(test)]
    fn goal_queue_count(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) -> usize;
    #[cfg(test)]
    fn hold_peer(&mut self, unit: Option<UnitHandle>, other: Option<UnitHandle>, sim_world: &mut crate::World);
    fn try_spawn_on_death(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World);
    fn start_action(&mut self, unit: Option<UnitHandle>, action: EEUnitActionID, sim_world: &mut crate::World);
    fn play_effect(&mut self, unit: Option<UnitHandle>, technology: Option<TechnologyId>, sim_world: &mut crate::World);
    fn clear_goals(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World);
    fn update_jit(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World);
    #[cfg(test)]
    fn kill_cargo(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World);
    fn cancel_queued_production(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World);
    #[cfg(test)]
    fn release_fire_effect(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World);
    #[cfg(test)]
    fn release_conversion_effect(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World);
    #[cfg(test)]
    fn update_camouflage(&mut self, unit: Option<UnitHandle>, action: EEUnitActionID, sim_world: &mut crate::World);
    #[cfg(test)]
    fn update_camouflage_command(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World);
    fn relink_inactive_part(
        &mut self,
        unit: Option<UnitHandle>,
        part: Option<UnitHandle>,
        sim_world: &mut crate::World,
    );
    fn add_build_target_unit(
        &mut self,
        unit: Option<UnitHandle>,
        target: Option<UnitHandle>,
        sim_world: &mut crate::World,
    );
    fn release_cargo(&mut self, unit: Option<UnitHandle>, cargo: Option<UnitHandle>, sim_world: &mut crate::World);
    #[cfg(test)]
    fn take_off_map(&mut self, unit: Option<UnitHandle>, other: Option<UnitHandle>, sim_world: &mut crate::World);
    fn set_animation_state(&mut self, unit: Option<UnitHandle>, animation: i64, sim_world: &mut crate::World);
    #[cfg(test)]
    fn update_water_state_off(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World);
    fn clear_gathered_resource(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World);
    fn clear_goal_queue(&mut self, unit: Option<UnitHandle>, index: usize, sim_world: &mut crate::World);
    #[cfg(test)]
    fn pay_insurance(&mut self, unit: Option<UnitHandle>, amount: f32, sim_world: &mut crate::World);
    #[cfg(test)]
    fn copy_animation(&mut self, unit: Option<UnitHandle>, other: Option<UnitHandle>, sim_world: &mut crate::World);
    #[cfg(test)]
    fn clear_holder(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World);
    fn set_owner(&mut self, unit: Option<UnitHandle>, owner: Option<UnitHandle>, sim_world: &mut crate::World);
    #[cfg(test)]
    fn release_heal_effect(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World);
    fn release_sound(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World);
    fn copy_sound(&mut self, unit: Option<UnitHandle>, other: Option<UnitHandle>, sim_world: &mut crate::World);
    #[cfg(test)]
    fn set_animation_frame(&mut self, unit: Option<UnitHandle>, frame: i64, sim_world: &mut crate::World);
    #[cfg(test)]
    fn copy_animation_frame(
        &mut self,
        unit: Option<UnitHandle>,
        other: Option<UnitHandle>,
        sim_world: &mut crate::World,
    );
    #[cfg(test)]
    fn patrol_remove(
        &mut self,
        unit: Option<UnitHandle>,
        group: crate::ids::PatrolGroupId,
        sim_world: &mut crate::World,
    );
    #[cfg(test)]
    fn patrol_dereference(
        &mut self,
        unit: Option<UnitHandle>,
        group: crate::ids::PatrolGroupId,
        sim_world: &mut crate::World,
    );

    fn atc_remove_airport(&mut self, unit: Option<UnitHandle>, traffic_type: i64, sim_world: &mut crate::World);
    #[cfg(test)]
    fn atc_remove_cargo(&mut self, unit: Option<UnitHandle>, traffic_type: i64, sim_world: &mut crate::World);
    #[cfg(test)]
    fn atc_add_airport(&mut self, unit: Option<UnitHandle>, traffic_type: i64, sim_world: &mut crate::World);
    fn atc_clear_airport_queue(&mut self, unit: Option<UnitHandle>, queue: i64, sim_world: &mut crate::World);
    fn approach_attach(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World);
    fn model_frame(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> u32;
    #[cfg(test)]
    fn unit_player(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) -> Option<PlayerHandle>;
    #[cfg(test)]
    fn goal_kind_of(
        &mut self,
        unit: Option<UnitHandle>,
        goal: Option<GoalId>,
        sim_world: &mut crate::World,
    ) -> Option<EEUnitGoalKind>;
    #[cfg(test)]
    fn in_reach(&mut self, unit: Option<UnitHandle>, target: Option<UnitHandle>, sim_world: &mut crate::World) -> bool;
    #[cfg(test)]
    fn cloaked_enemy(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) -> bool;
    #[cfg(test)]
    fn not_current_player(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) -> bool;
    #[cfg(test)]
    fn current_player_handle(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World)
        -> Option<PlayerHandle>;
    #[cfg(test)]
    fn drop_path(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World);
    #[cfg(test)]
    fn drop_finished_goals(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World);
    fn is_air_base(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> bool;
    #[cfg(test)]
    fn game_time(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) -> u32;
    #[cfg(test)]
    fn unit_goal_queue_count(
        &mut self,
        unit: Option<UnitHandle>,
        other: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> usize;
    fn queued_goal(&mut self, unit: Option<UnitHandle>, index: i64, sim_world: &crate::World) -> Option<GoalId>;
    fn refresh_goals(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World);
}

#[derive(Clone, Copy)]
pub enum DeathCount {
    Unit { special: bool },
    Cargo { dead: Option<UnitHandle>, special: bool },
    Garrison { dead: Option<UnitHandle> },
}

impl DeathCount {
    pub(in crate::units) fn apply(self, world: &mut crate::World, unit: Option<UnitHandle>) {
        use super::super::player_stats::series;
        use super::super::player_units::Roster;
        let dead = self.target(unit);
        if let Some(index) = self.loss(|q| q.get(world, dead)) {
            series(Roster::OwnerOf(dead), index).raise_in(world, 1);
        }
        if let Some(index) = dead.and_then(|dead| super::super::player_rest::death_series(world, dead)) {
            // Garrison losses belong to the building even when the passenger had another owner.
            let credited = if matches!(self, Self::Cargo { .. }) { dead } else { unit };
            series(Roster::OwnerOf(credited), index).lower_in(world, 1);
        }
    }

    pub(super) fn dying_unit(killed: bool, state: Option<i32>) -> Option<Self> {
        let state = state?;
        let special = (5..=8).contains(&state);
        (state != 1 && (killed || special)).then_some(Self::Unit { special })
    }

    pub(in crate::units) fn target(self, unit: Option<UnitHandle>) -> Option<UnitHandle> {
        match self {
            Self::Unit { .. } => unit,
            Self::Cargo { dead, .. } | Self::Garrison { dead } => dead,
        }
    }
    pub(in crate::units) fn loss(self, mut read: impl FnMut(Query) -> i64) -> Option<Statistic> {
        let special = match self {
            Self::Unit { special } | Self::Cargo { special, .. } => special,
            Self::Garrison { .. } => return None,
        };
        if super::super::cu_records::unit_type_in(read(Query::Class(ClassField::UnitType)))
            == Some(known::unit::PATHPOINT)
            || special
        {
            return None;
        }
        let category = EEUnitCategory::from_id(read(Query::Class(ClassField::Category)) as u32);
        Some(if category.is_some_and(|c| BUILDING_CATEGORIES.contains(&c)) {
            Statistic::BuildingsLost
        } else {
            Statistic::UnitsLost
        })
    }
}

pub trait UnitServices {
    #[cfg(test)]
    fn edit_unit(
        &mut self,
        unit: Option<UnitHandle>,
        edit: crate::units::uc_body::UnitEdit,
        sim_world: &mut crate::World,
    );
    #[cfg(test)]
    fn resolve_action(
        &mut self,
        unit: Option<UnitHandle>,
        action: EEUnitActionID,
        sim_world: &mut crate::World,
    ) -> Option<crate::ids::ActionHandle>;
    #[cfg(test)]
    fn set_land_planet(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World);
    #[cfg(test)]
    fn refund_technology(
        &mut self,
        unit: Option<UnitHandle>,
        node: Option<TechNodeId>,
        fraction: f32,
        sim_world: &mut crate::World,
    );
    fn player_update_selection(&mut self, part: Option<UnitHandle>, player: PlayerHandle, sim_world: &mut crate::World);
    fn player_clear_selected_viewed(
        &mut self,
        part: Option<UnitHandle>,
        player: PlayerHandle,
        sim_world: &mut crate::World,
    );
    #[cfg(test)]
    fn capture_in_reach(
        &mut self,
        unit: Option<UnitHandle>,
        target: Option<UnitHandle>,
        result: (bool, i64),
        sim_world: &mut crate::World,
    );
    #[cfg(test)]
    fn capture_can_reach(
        &mut self,
        unit: Option<UnitHandle>,
        target: Option<UnitHandle>,
        result: bool,
        sim_world: &mut crate::World,
    );
    fn kill_part(&mut self, part: Option<UnitHandle>, killed: bool, sim_world: &mut crate::World);
    fn kill_unit(&mut self, other: Option<UnitHandle>, sim_world: &mut crate::World);
    fn unit_kill(&mut self, unit: Option<UnitHandle>, flags: i64, sim_world: &mut crate::World);
    fn unit_remove(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World);
    #[cfg(test)]
    fn remove_cloak_effect(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World);
    fn random_point_ahead(
        &mut self,
        unit: Option<UnitHandle>,
        point: &mut [f32; 4],
        sim_world: &mut crate::World,
    ) -> bool;
    #[cfg(test)]
    fn part_set_away(&mut self, part: Option<UnitHandle>, sim_world: &mut crate::World);
    fn in_reach_of(
        &mut self,
        unit: Option<UnitHandle>,
        other: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> bool;
    #[cfg(test)]
    fn unit_container_dereference(&mut self, other: Option<UnitHandle>, sim_world: &mut crate::World);
    #[cfg(test)]
    fn holder_release(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World);
    #[cfg(test)]
    fn unit_init(
        &mut self,
        unit: Option<UnitHandle>,
        identity: (Option<UnitClassHandle>, i64),
        sim_world: &mut crate::World,
    );
    #[cfg(test)]
    fn sound_parameters(
        &mut self,
        unit: Option<UnitHandle>,
        sound: crate::ids::SoundObjectHandle,
        parameters: &mut [f32; 4],
        sim_world: &mut crate::World,
    );
    #[cfg(test)]
    fn swim_animation(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> Option<(bool, i64)>;
    #[cfg(test)]
    fn fanaticism_period(&mut self, sim_world: &mut crate::World) -> i32;
    #[cfg(test)]
    fn fanaticism_param(&mut self, index: i64, sim_world: &mut crate::World) -> f32;

    fn reference_other(&mut self, unit: Option<UnitHandle>, other: Option<UnitHandle>, sim_world: &mut crate::World);
    #[cfg(test)]
    fn clear_references(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World);
    #[cfg(test)]
    fn reset_complex(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World);
    #[cfg(test)]
    fn free_node(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World);
    #[cfg(test)]
    fn reset_rts(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World);
    #[cfg(test)]
    fn generated_count(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) -> usize;
    #[cfg(test)]
    fn reset_unit(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World);
    fn action_changed(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World);
    fn unit_action_changed(
        &mut self,
        unit: Option<UnitHandle>,
        other: Option<UnitHandle>,
        sim_world: &mut crate::World,
    );
    #[cfg(test)]
    fn unit_copy_from(&mut self, unit: Option<UnitHandle>, other: Option<UnitHandle>, sim_world: &mut crate::World);

    fn unit_taken(&mut self, unit: Option<UnitHandle>, suppress: bool, sim_world: &mut crate::World);
    fn update_free_unit_power(
        &mut self,
        unit: Option<UnitHandle>,
        player: Option<PlayerHandle>,
        sim_world: &mut crate::World,
    );
    #[cfg(test)]
    fn can_produce(&mut self, unit: Option<UnitHandle>, technology: TechnologyId, sim_world: &mut crate::World)
        -> bool;
    #[cfg(test)]
    fn pay(&mut self, unit: Option<UnitHandle>, node: Option<TechNodeId>, sim_world: &mut crate::World);
    #[cfg(test)]
    fn can_afford(&mut self, unit: Option<UnitHandle>, node: Option<TechNodeId>, sim_world: &mut crate::World) -> bool;
    #[cfg(test)]
    fn hero_count(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) -> i32;
    fn deselect(&mut self, unit: Option<UnitHandle>, part: Option<UnitHandle>, sim_world: &mut crate::World);
    fn is_land_building(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> bool;
    #[cfg(test)]
    fn transport_has_room(
        &mut self,
        unit: Option<UnitHandle>,
        check: crate::units::cu_cargo::RoomCheck,
        sim_world: &mut crate::World,
    ) -> bool;
    #[cfg(test)]
    fn show_local_refund(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) -> Option<u64>;
    #[cfg(test)]
    fn reference_unit(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World);
    fn sight_on_here(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World);
    #[cfg(test)]
    fn record_death(&mut self, unit: Option<UnitHandle>, count: DeathCount, sim_world: &crate::World);
    fn dereference(&mut self, unit: Option<UnitHandle>, other: Option<UnitHandle>, sim_world: &mut crate::World);
    #[cfg(test)]
    fn unit_free_node(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World);
    fn floor_coordinate(&mut self, unit: Option<UnitHandle>, value: f32, sim_world: &mut crate::World) -> i32;
    fn float_to_long(&mut self, unit: Option<UnitHandle>, value: f32, sim_world: &mut crate::World) -> i32;
}

pub trait UnitActions {
    fn set_scaled_model(
        &mut self,
        unit: Option<UnitHandle>,
        model: Option<crate::geom::catalog::ModelId>,
        sim_world: &mut crate::World,
    );
    #[cfg(test)]
    fn dereference_sound(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World);
    #[cfg(test)]
    fn reference_sound(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World);
    #[cfg(test)]
    fn stop_sound(&mut self, unit: Option<UnitHandle>, unless_looping: bool, sim_world: &mut crate::World);
    #[cfg(test)]
    fn play_frame_sound(
        &mut self,
        unit: Option<UnitHandle>,
        sound: crate::ids::SoundObjectHandle,
        parameters: &mut [f32; 4],
        sim_world: &mut crate::World,
    );
    #[cfg(test)]
    fn clear_model(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World);
    #[cfg(test)]
    fn area_effect_radius(&mut self, unit: Option<UnitHandle>, index: usize, sim_world: &mut crate::World) -> f32;
    #[cfg(test)]
    fn take_over_load(&mut self, unit: Option<UnitHandle>, other: Option<UnitHandle>, sim_world: &mut crate::World);
    fn try_create_remains(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World);
    #[cfg(test)]
    fn can_get_to(&mut self, unit: Option<UnitHandle>, tile: (i64, i64), sim_world: &mut crate::World) -> bool;
    #[cfg(test)]
    fn continent_id(&mut self, x: i64, y: i64, sim_world: &mut crate::World) -> u16;
    /// None if no resource was held. Otherwise return the waiting worker, or zero.
    #[cfg(test)]
    fn release_gatherer(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> Option<Option<UnitHandle>>;
    fn append_goal_copy(
        &mut self,
        unit: Option<UnitHandle>,
        entry: crate::units::goals::QueueEntry,
        sim_world: &mut crate::World,
    );
    fn queue_goal(&mut self, unit: Option<UnitHandle>, entry: (Option<GoalId>, i64), sim_world: &mut crate::World);
    fn set_goal(
        &mut self,
        unit: Option<UnitHandle>,
        goal: Option<GoalId>,
        options: (bool, i64),
        sim_world: &mut crate::World,
    );
    fn flee_goal(&mut self, unit: Option<UnitHandle>, point: &mut [f32; 4], sim_world: &mut crate::World);
    #[cfg(test)]
    fn new_location_goal(&mut self, point: [f32; 2], sim_world: &mut crate::World) -> GoalId;
    #[cfg(test)]
    fn goal_replace(
        &mut self,
        unit: Option<UnitHandle>,
        goal: Option<GoalId>,
        replacement: (Option<UnitHandle>, Option<UnitHandle>),
        sim_world: &mut crate::World,
    );
    #[cfg(test)]
    fn show_on_minimap(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World);
    #[cfg(test)]
    fn start_gathering(&mut self, unit: Option<UnitHandle>, resource: Option<UnitHandle>, sim_world: &mut crate::World);
    fn set_animation_model(&mut self, unit: Option<UnitHandle>, frame: u32, sim_world: &mut crate::World);
    #[cfg(test)]
    fn set_part_model(
        &mut self,
        unit: Option<UnitHandle>,
        graphic_part: (Option<GraphicObjectHandle>, i64),
        frame: u32,
        paused: bool,
        sim_world: &mut crate::World,
    );
    fn model_sound1(
        &mut self,
        graphic: &AnimationModel,
        part: i64,
        sim_world: &mut crate::World,
    ) -> Option<crate::ids::SoundObjectHandle>;
    fn model_sound2(
        &mut self,
        graphic: &AnimationModel,
        part: i64,
        sim_world: &mut crate::World,
    ) -> Option<crate::ids::SoundObjectHandle>;
    #[cfg(test)]
    fn set_foundation_model(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World);
    #[cfg(test)]
    fn set_graphic_model(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) -> Option<AnimationModel>;

    #[cfg(test)]
    fn clear_effects(
        &mut self,
        unit: Option<UnitHandle>,
        list: crate::tech::area_effect::UnitEffectList,
        sim_world: &mut crate::World,
    );
    #[cfg(test)]
    fn follow_waypoint(
        &mut self,
        unit: Option<UnitHandle>,
        old_tile: Option<crate::ids::TileHandle>,
        sim_world: &crate::World,
    );
    #[cfg(test)]
    fn initialize_collision(
        &mut self,
        unit: Option<UnitHandle>,
        class: Option<UnitClassHandle>,
        sim_world: &mut crate::World,
    );

    #[cfg(test)]
    fn world_can_reach(
        &mut self,
        unit: Option<UnitHandle>,
        target: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> bool;

    #[cfg(test)]
    fn model(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) -> AnimationModel;
    #[cfg(test)]
    fn notice_if_selected(
        &mut self,
        unit: Option<UnitHandle>,
        passenger: Option<UnitHandle>,
        sim_world: &mut crate::World,
    );
    #[cfg(test)]
    fn post_unload_technology(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World);
    #[cfg(test)]
    fn post_load_technology(
        &mut self,
        unit: Option<UnitHandle>,
        technology: TechnologyId,
        sim_world: &mut crate::World,
    );
    #[cfg(test)]
    fn continent_category(&mut self, unit: Option<UnitHandle>, continent: u64, sim_world: &mut crate::World) -> u8;
    #[cfg(test)]
    fn continent_by_id(&mut self, unit: Option<UnitHandle>, continent: u16, sim_world: &mut crate::World) -> u64;
    #[cfg(test)]
    fn reload_range(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) -> (f32, f32);
    #[cfg(test)]
    fn other_planet(
        &mut self,
        unit: Option<UnitHandle>,
        destination: super::super::cu_world::PlanetDestination,
        sim_world: &mut crate::World,
    ) -> bool;
    #[cfg(test)]
    fn continent_at(
        &mut self,
        unit: Option<UnitHandle>,
        other: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> u64;
    #[cfg(test)]
    fn map_size(&mut self, unit: Option<UnitHandle>, axis: i64, sim_world: &mut crate::World) -> u32;
    #[cfg(test)]
    fn is_space_map(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) -> bool;
    #[cfg(test)]
    fn report_unload_failure(&mut self, unit: Option<UnitHandle>, transport: bool, sim_world: &crate::World);
    fn goal_queue_clear(&mut self, unit: Option<UnitHandle>, index: usize, sim_world: &mut crate::World);
    #[cfg(test)]
    fn queue_pop_front_goal(&mut self, unit: Option<UnitHandle>, index: usize, sim_world: &mut crate::World);
    #[cfg(test)]
    fn gather_goal(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> Option<GoalId>;
    #[cfg(test)]
    fn find_gather_spot(
        &mut self,
        unit: Option<UnitHandle>,
        goal: Option<GoalId>,
        sim_world: &mut crate::World,
    ) -> bool;
    #[cfg(test)]
    fn set_unload_transport(&mut self, unit: Option<UnitHandle>, goal: Option<GoalId>, sim_world: &mut crate::World);
    fn goal_clone(
        &mut self,
        unit: Option<UnitHandle>,
        goal: Option<GoalId>,
        sim_world: &mut crate::World,
    ) -> Option<GoalId>;
    #[cfg(test)]
    fn goal_suits(&mut self, unit: Option<UnitHandle>, goal: Option<GoalId>, sim_world: &mut crate::World) -> bool;
    #[cfg(test)]
    fn goal_start(&mut self, unit: Option<UnitHandle>, goal: Option<GoalId>, sim_world: &mut crate::World);
    #[cfg(test)]
    fn abandon_goal(&mut self, unit: Option<UnitHandle>, index: usize, sim_world: &mut crate::World);
    #[cfg(test)]
    fn queue_abandon_front(&mut self, unit: Option<UnitHandle>, index: usize, sim_world: &mut crate::World);
    #[cfg(test)]
    fn install_area_effect(&mut self, unit: Option<UnitHandle>, template: AreaTemplate, sim_world: &mut crate::World);
    #[cfg(test)]
    fn unit_model_parts(
        &mut self,
        unit: Option<UnitHandle>,
        other: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> usize;
    fn graphic_num_parts(
        &mut self,
        unit: Option<UnitHandle>,
        other: &AnimationModel,
        sim_world: &mut crate::World,
    ) -> usize;
}

/// A production queue changed. The interface hears of it after any intervening
/// payment or technology changes.
pub struct ProductionNotice(pub(super) ());

impl ProductionNotice {
    pub(in crate::units) fn new() -> Self {
        Self(())
    }
}

pub trait CuHost: UnitProperties + UnitServices + UnitActions {
    #[cfg(not(test))]
    fn world_owner(&self) -> &dyn crate::world::game_hooks::GameWorld;

    #[cfg(test)]
    fn production_edit(
        &mut self,
        unit: Option<UnitHandle>,
        edit: Field,
        sim_world: &mut crate::World,
    ) -> ProductionNotice {
        self.write_record(unit, Change::Field(edit), sim_world);
        ProductionNotice::new()
    }

    #[cfg(not(test))]
    fn post_jit(&mut self, _: ProductionNotice, sim_world: &mut crate::World) {
        crate::world::ui_posts::UiPost::RefreshGroup.queue(sim_world);
    }
    #[cfg(test)]
    fn post_jit(&mut self, _: ProductionNotice, _: &mut crate::World) {}

    #[cfg(test)]
    fn cancel_paths(&mut self, _unit: Option<UnitHandle>) {}

    #[cfg(not(test))]
    fn affecting_graphic(
        &mut self,
        unit: Option<UnitHandle>,
        kind: crate::tech_consts::EEAreaEffectKind,
        sim_world: &mut crate::World,
    ) -> Option<Option<crate::world::graphic_effects::GraphicEffectId>> {
        self.read_record(unit, crate::units::cu_records::AffectingGraphic(kind), sim_world)
    }

    #[cfg(test)]
    fn affecting_graphic(
        &mut self,
        _unit: Option<UnitHandle>,
        _kind: crate::tech_consts::EEAreaEffectKind,
        _sim_world: &mut crate::World,
    ) -> Option<Option<crate::world::graphic_effects::GraphicEffectId>> {
        None
    }

    #[cfg(test)]
    fn effect_origin(&mut self, _unit: Option<UnitHandle>) -> Option<[f32; 2]> {
        None
    }

    #[cfg(test)]
    fn update_life(&mut self, _unit: Option<UnitHandle>, _change: crate::units::cu_life::LifeUpdate) {}

    #[cfg(test)]
    fn begin_copy(
        &mut self,
        _unit: Option<UnitHandle>,
        _source: Option<UnitHandle>,
        _: &mut crate::World,
    ) -> Option<Option<UnitHandle>> {
        panic!("unexpected complex unit copy")
    }

    #[cfg(test)]
    fn copy_step(
        &mut self,
        _handles: [Option<UnitHandle>; 2],
        _step: crate::units::cu_life::CopyStep,
        _sim_world: &mut crate::World,
    ) {
    }

    #[cfg(test)]
    fn reset_defaults(
        &mut self,
        _unit: Option<UnitHandle>,
        _has_stats: bool,
    ) -> crate::units::unit_bulk::EeUnitsComplexResetIn {
        Default::default()
    }

    #[cfg(not(test))]
    fn graphic_components(&mut self, graphic: &AnimationModel) -> crate::units::cu_life::GraphicComponents {
        graphic.graphics.components(graphic.handle)
    }

    #[cfg(test)]
    fn graphic_components(&mut self, _graphic: &AnimationModel) -> crate::units::cu_life::GraphicComponents {
        Default::default()
    }

    #[cfg(test)]
    #[allow(clippy::too_many_arguments)]
    fn record(
        &mut self,
        op: crate::units::cu_records::Trace,
        unit: Option<UnitHandle>,
        a: u64,
        b: i64,
        c: i64,
        f: &mut [f32; 4],
        sim_world: &crate::World,
    ) -> i64;
    #[cfg(test)]
    fn unloaded_activity(
        &mut self,
        _unit: Option<UnitHandle>,
        cargo: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) {
        if self.read_peer(_unit, cargo, LinkedUnit::PreviousPart, sim_world).is_none() {
            use crate::units::cu_records::Trace;
            let event = if self.read_peer(_unit, cargo, Query::TileX, sim_world) as i32 != -10000 {
                Trace::ActivateUnit
            } else {
                Trace::DeactivateUnit
            };
            self.record(event, _unit, UnitHandle::opt_u64(cargo), 0, 0, &mut [0.; 4], sim_world);
        }
    }

    fn read_record<Q: RecordQuery>(
        &mut self,
        unit: Option<UnitHandle>,
        query: Q,
        sim_world: &crate::World,
    ) -> Q::Value {
        #[cfg(not(test))]
        {
            query.live_in(self.world_owner(), unit, sim_world)
        }
        #[cfg(test)]
        {
            query.recorded(None, |key, a, b| self.record(key, key.subject(unit), a, b, 0, &mut [0.0; 4], sim_world))
        }
    }
    fn read_peer<Q: RecordQuery>(
        &mut self,
        _unit: Option<UnitHandle>,
        peer: Option<UnitHandle>,
        query: Q,
        sim_world: &crate::World,
    ) -> Q::Value {
        #[cfg(not(test))]
        {
            query.live_in(self.world_owner(), peer, sim_world)
        }
        #[cfg(test)]
        {
            query.recorded(Some(UnitHandle::opt_u64(peer)), |key, a, b| {
                self.record(key, _unit, a, b, 0, &mut [0.0; 4], sim_world)
            })
        }
    }
    #[cfg(not(test))]
    fn write_record(&mut self, unit: Option<UnitHandle>, change: Change, sim_world: &mut crate::World) -> bool {
        self.write_records(unit, [change], sim_world)[0]
    }
    #[cfg(test)]
    fn write_record(&mut self, unit: Option<UnitHandle>, change: Change, sim_world: &crate::World) -> bool {
        use crate::units::cu_records::Trace;
        let (key, a, b, c) = change.trace(None);
        let result = self.record(key, unit, a, b, c, &mut [0.0; 4], sim_world) != 0;
        if matches!(key, Trace::SetPatrolGroup) && a != 0 {
            self.record(Trace::PatrolReference, unit, a, 0, 0, &mut [0.0; 4], sim_world);
        }
        result
    }

    /// Store a fixed group of changes with no intervening callbacks.
    /// Recording fixtures must still observe every write in order.
    fn write_records<const N: usize>(
        &mut self,
        unit: Option<UnitHandle>,
        changes: [Change; N],
        sim_world: &mut crate::World,
    ) -> [bool; N] {
        #[cfg(not(test))]
        {
            self.world_owner().update_in(sim_world, |world| {
                let mut step = super::super::step::UnitStep::for_tick(world, unit);
                changes.map(|change| step.change(change))
            })
        }
        #[cfg(test)]
        {
            changes.map(|change| self.write_record(unit, change, sim_world))
        }
    }

    #[cfg(test)]
    fn write_peer(
        &mut self,
        unit: Option<UnitHandle>,
        peer: Option<UnitHandle>,
        change: Change,
        sim_world: &mut crate::World,
    ) {
        let (key, a, b, c) = change.trace(Some(UnitHandle::opt_u64(peer)));
        self.record(key, unit, a, b, c, &mut [0.0; 4], sim_world);
    }

    #[cfg(test)]
    fn take_contacts(&mut self, _unit: Option<UnitHandle>) -> Vec<UnitHandle> {
        Vec::new()
    }

    #[cfg(test)]
    fn shuffle_tiles(&mut self, unit: Option<UnitHandle>, tiles: &mut [[i32; 2]], sim_world: &mut crate::World) {
        self.record(
            crate::units::cu_records::Trace::ScratchTilesShuffle,
            unit,
            0,
            tiles.len() as i64,
            0,
            &mut [0.0; 4],
            sim_world,
        );
    }

    #[cfg(test)]
    fn insurance_notice(
        &mut self,
        unit: Option<UnitHandle>,
        player: Option<PlayerHandle>,
        _resource: i64,
        _shown: i64,
        sim_world: &mut crate::World,
    ) {
        use crate::units::cu_records::Trace;
        self.record(Trace::SInsuranceChatLine, unit, PlayerHandle::opt_u64(player), 0, 0, &mut [0.0; 4], sim_world);
        let sound = self.record(Trace::InsuranceSound, unit, 0, 0, 0, &mut [0.0; 4], sim_world) as u64;
        if sound != 0 {
            self.record(Trace::PlayAtVolume, unit, sound, 0, 0, &mut [0.0; 4], sim_world);
        }
    }

    /// `unit->mPhysicalModel.SetLocation(*m)`.
    #[cfg(not(test))]
    fn pm_set_location(&mut self, unit: Option<UnitHandle>, m: &[[f32; 4]; 4], sim_world: &mut crate::World) -> bool;
    #[cfg(test)]
    fn pm_set_location(&mut self, unit: Option<UnitHandle>, m: &[[f32; 4]; 4], sim_world: &mut crate::World) -> bool {
        self.record(
            crate::units::cu_records::Trace::TPmSetLocation,
            unit,
            0,
            0,
            0,
            &mut [m[0][3], m[1][3], m[2][3], 0.0],
            sim_world,
        );
        true
    }

    /// `target->SetTransformation(*m, true)`.
    #[cfg(not(test))]
    fn set_unit_transformation(
        &mut self,
        unit: Option<UnitHandle>,
        target: Option<UnitHandle>,
        m: &[[f32; 4]; 4],
        sim_world: &mut crate::World,
    );
    #[cfg(test)]
    fn set_unit_transformation(
        &mut self,
        unit: Option<UnitHandle>,
        target: Option<UnitHandle>,
        m: &[[f32; 4]; 4],
        sim_world: &mut crate::World,
    ) {
        self.record(
            crate::units::cu_records::Trace::UnitSetTransformation,
            unit,
            UnitHandle::opt_u64(target),
            0,
            0,
            &mut [m[0][3], m[1][3], m[2][3], 0.0],
            sim_world,
        );
    }

    /// `EEGetBallisticPitch(unit, unit->mStats, from, to, &pitch) != 0`.
    #[cfg(not(test))]
    fn ballistic_pitch(&mut self, unit: Option<UnitHandle>, to: [f32; 3], sim_world: &crate::World) -> bool;
    #[cfg(test)]
    fn ballistic_pitch(&mut self, unit: Option<UnitHandle>, to: [f32; 3], sim_world: &mut crate::World) -> bool {
        let mut from = [0.; 4];
        self.record(crate::units::cu_records::Trace::GetPosition, unit, 0, 0, 0, &mut from, sim_world);
        self.record(
            crate::units::cu_records::Trace::BallisticPitch,
            unit,
            0,
            0,
            0,
            &mut [to[0], to[1], to[2], 0.0],
            sim_world,
        ) != 0
    }

    /// `EELineBlockedAt(unit->mTileX, unit->mTileY, x, y, ...)`.
    #[cfg(not(test))]
    fn line_blocked(&mut self, unit: Option<UnitHandle>, x: i64, y: i64, sim_world: &crate::World) -> bool;
    #[cfg(test)]
    fn line_blocked(&mut self, unit: Option<UnitHandle>, x: i64, y: i64, sim_world: &mut crate::World) -> bool {
        self.record(crate::units::cu_records::Trace::LineBlocked, unit, 0, x, y, &mut [0.0; 4], sim_world) != 0
    }

    /// `unit->UnloadCargoAt(index, *location)`.
    #[cfg(not(test))]
    fn unload_cargo_at(
        &mut self,
        unit: Option<UnitHandle>,
        index: i64,
        location: &[[f32; 4]; 4],
        sim_world: &mut crate::World,
    ) -> Option<UnitHandle>;
    #[cfg(test)]
    fn unload_cargo_at(
        &mut self,
        unit: Option<UnitHandle>,
        index: i64,
        location: &[[f32; 4]; 4],
        sim_world: &mut crate::World,
    ) -> Option<UnitHandle> {
        UnitHandle::from_u64(self.record(
            crate::units::cu_records::Trace::UnloadCargoAt,
            unit,
            0,
            index,
            0,
            &mut [location[0][3], location[1][3], location[2][3], 0.0],
            sim_world,
        ) as u64)
    }

    /// `unit->UnloadCargoAt(index, *location)` from `UnloadCargoByID`.
    #[cfg(test)]
    fn unload_cargo_at_index(
        &mut self,
        unit: Option<UnitHandle>,
        index: i64,
        location: &[[f32; 4]; 4],
        sim_world: &mut crate::World,
    ) -> Option<UnitHandle> {
        UnitHandle::from_u64(self.record(
            crate::units::cu_records::Trace::UnloadCargoAtIndex,
            unit,
            0,
            index,
            0,
            &mut [location[0][3], location[1][3], location[2][3], 0.0],
            sim_world,
        ) as u64)
    }

    /// `EEIsLineToUnitBlocked(units[1], units[0], ...)`.
    #[cfg(not(test))]
    fn line_from_blocked(&mut self, units: [Option<UnitHandle>; 2], sim_world: &crate::World) -> bool;
    #[cfg(test)]
    fn line_from_blocked(&mut self, units: [Option<UnitHandle>; 2], sim_world: &mut crate::World) -> bool {
        self.record(
            crate::units::cu_records::Trace::LineFromBlocked,
            units[0],
            UnitHandle::opt_u64(units[1]),
            0,
            0,
            &mut [0.0; 4],
            sim_world,
        ) != 0
    }

    /// `square_ring` or `ring_corners` around `unit`'s footprint.
    #[cfg(test)]
    fn scratch_ring(
        &mut self,
        unit: Option<UnitHandle>,
        corners: bool,
        _out: &mut Vec<crate::units::uu_tiles::Tile>,
        sim_world: &mut crate::World,
    ) {
        let op = if corners {
            crate::units::cu_records::Trace::ScratchRingCorners
        } else {
            crate::units::cu_records::Trace::ScratchSquareRing
        };
        self.record(op, unit, 0, 0, 0, &mut [0.0; 4], sim_world);
    }
}

//! `EEComplexUnit`'s bodies over its C++ members (the units' lane, round 6; were EEComplexUnit.cpp): `Kill`,
//! `Invalidate`, `StartProduction`, `SetBuilt`, `SetAnimation`, `PayInsurance`, `FindContacts`, `StartAction`. Every
//! service call runs in the original order. Record reads and changes release the world before any callback.

// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]
#[cfg(not(test))]
use super::cu_world::{ReleasePause, UnitRelease};
use super::tech_cases::{Front, ProductionFront, ProductionTime};
use crate::ids::{GoalId, PlayerHandle, UnitClassHandle, UnitHandle};
use crate::units::cu_records::{
    Change, ClassField, DeathSwap, Field, FloatField, Link, LinkedUnit, Query, RecordQuery,
};
use ee_data::mod_events::{ScriptValue, SimEvent};

/// `kUnitTypePathPoint`, `kUnitTypeFarm`, `kUnitTypeCitizen`, `kUnitTypeFemaleCitizen`, the granaries
const UNIT_TYPE_PATH_POINT: i64 = ee_data::known::unit::PATHPOINT as i64;
const UNIT_TYPE_FARM: i64 = ee_data::known::unit::B_FARM as i64;
const UNIT_TYPE_CITIZEN: i64 = ee_data::known::unit::CITIZEN as i64;

const UNIT_TYPE_FEMALE_CITIZEN: i64 = ee_data::known::unit::FEMALE_CITIZEN as i64;
const UNIT_TYPE_GRANARY: i64 = ee_data::known::unit::B_GRANARY as i64;
const UNIT_TYPE_GRANARY_IMPROVED: i64 = ee_data::known::unit::B_GRANARY_IMPROVED as i64;
/// the building categories of the dead-unit statistics (building, building 19, gate, mining building, fortress)
const BUILDING_CATEGORIES: [i64; 5] = [2, 0x13, 0x19, 0x18, 0x1d];
/// `kUnitCategoryPlanetSpaceship`
const CATEGORY_PLANET_SPACESHIP: i64 = 0x22;
/// `kMovementSpace`
const MOVEMENT_SPACE: i64 = 8;
/// `kTechNone`
const TECH_NONE: i64 = 100000;
/// `kActionDying`, `kActionKill` (the dying actions' range)
const ACTION_DYING: u32 = 6000;
const ACTION_KILL: u32 = 6005;
/// `kResourceRefundThresholds` (PayInsurance's notices)
const REFUND_THRESHOLDS: [i32; 11] = [100, 200, 300, 400, 500, 1000, 2000, 3000, 4000, 5000, 10000];
/// `kMinimumFootprint` (FindContacts)
const MINIMUM_FOOTPRINT: f32 = 1.0;

/// A graphic belongs to the library of the world that resolved its unit.
/// Keep the owner alive across callbacks without keeping the unit borrowed.
pub struct AnimationModel {
    pub(super) handle: u64,
    #[cfg(not(test))]
    pub(super) graphics: std::sync::Arc<crate::geom::graphic_store::GraphicTable>,
}

impl AnimationModel {
    pub(super) fn read(world: &crate::World, handle: Option<UnitHandle>) -> Self {
        let graphic = world.units().get_by_handle(handle).map_or(0, |unit| {
            let class = unit.unit.mUnitClass.and_then(|id| world.class(id));
            super::uu_body::linked_graphic(world, unit, class).raw() as u64
        });
        Self {
            handle: graphic,
            #[cfg(not(test))]
            graphics: world.graphics().clone(),
        }
    }
}

#[cfg(not(test))]
impl AnimationModel {
    pub(super) fn fields(&self) -> Option<ee_data::tables::EeDataGraphicObjectFields> {
        if self.handle == 0 {
            return None;
        }
        self.graphics.fields(self.handle).copied()
    }
}

/// A positive area template index is scoped to the owner's effect table.
/// No arena borrow survives the media callbacks made during construction.
pub struct AreaTemplate {
    pub(super) variant: crate::tech::area_records::AreaVariant,
    #[cfg(test)]
    pub(super) index: u32,
    pub(super) records: std::sync::Arc<crate::tech::area_records::AreaRecords>,
}

impl AreaTemplate {
    pub(super) fn read(world: &crate::World, upgrade: u64, slot: usize) -> Option<Self> {
        let index = *world.upgrade(upgrade)?.fields.mAreaEffectTemplates.get(slot)?;
        (index > 0).then(|| Self {
            variant: crate::tech::area_records::AreaVariant::capture(world, index as u32),
            #[cfg(test)]
            index: index as u32,
            records: world.shared.areas.clone(),
        })
    }
    #[cfg(test)]
    pub(super) fn recorded(index: i64) -> Option<Self> {
        (index > 0).then(|| Self { variant: Default::default(), index: index as u32, records: Default::default() })
    }
}

pub trait UnitProperties {
    #[cfg(test)]
    fn research_node(&mut self, unit: Option<UnitHandle>, technology: i64, sim_world: &mut crate::World) -> u64;
    #[cfg(test)]
    fn current_node(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) -> u64;
    #[cfg(test)]
    fn unload_research_media(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World);
    #[cfg(test)]
    fn node_unit_class(&mut self, unit: Option<UnitHandle>, node: u64, sim_world: &mut crate::World) -> i64;
    #[cfg(test)]
    fn set_node_allowed(&mut self, unit: Option<UnitHandle>, node: u64, allowed: bool, sim_world: &mut crate::World);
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
    fn unit_start_action(&mut self, other: Option<UnitHandle>, action: i64, sim_world: &mut crate::World);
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
    fn unit_tile(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> u64;
    #[cfg(test)]
    fn goal_queue_count(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) -> usize;
    #[cfg(test)]
    fn hold_peer(&mut self, unit: Option<UnitHandle>, other: Option<UnitHandle>, sim_world: &mut crate::World);
    fn try_spawn_on_death(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World);
    fn start_action(&mut self, unit: Option<UnitHandle>, action: i64, sim_world: &mut crate::World);
    fn play_effect(&mut self, unit: Option<UnitHandle>, technology: i64, sim_world: &mut crate::World);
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
    fn update_camouflage(&mut self, unit: Option<UnitHandle>, action: i64, sim_world: &mut crate::World);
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
    fn patrol_remove(&mut self, unit: Option<UnitHandle>, group: u64, sim_world: &mut crate::World);
    #[cfg(test)]
    fn patrol_dereference(&mut self, unit: Option<UnitHandle>, group: u64, sim_world: &mut crate::World);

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
    fn goal_kind_of(&mut self, unit: Option<UnitHandle>, goal: Option<GoalId>, sim_world: &mut crate::World) -> u8;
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
    pub(super) fn apply(self, world: &mut crate::World, unit: Option<UnitHandle>) {
        use super::player_stats::series;
        use super::player_units::Roster;
        let dead = self.target(unit);
        if let Some(index) = self.loss(|q| q.get(world, dead)) {
            series(Roster::OwnerOf(UnitHandle::opt_u64(dead)), index).raise_in(world, 1);
        }
        let index = super::player_rest::death_series(world, UnitHandle::opt_u64(dead));
        if index != 0 {
            // Garrison losses belong to the building even when the passenger had another owner.
            let credited = if matches!(self, Self::Cargo { .. }) { dead } else { unit };
            series(Roster::OwnerOf(UnitHandle::opt_u64(credited)), index).lower_in(world, 1);
        }
    }

    fn dying_unit(killed: bool, state: Option<i32>) -> Option<Self> {
        let state = state?;
        let special = (5..=8).contains(&state);
        (state != 1 && (killed || special)).then_some(Self::Unit { special })
    }

    pub(super) fn target(self, unit: Option<UnitHandle>) -> Option<UnitHandle> {
        match self {
            Self::Unit { .. } => unit,
            Self::Cargo { dead, .. } | Self::Garrison { dead } => dead,
        }
    }
    pub(super) fn loss(self, mut read: impl FnMut(Query) -> i64) -> Option<i32> {
        let special = match self {
            Self::Unit { special } | Self::Cargo { special, .. } => special,
            Self::Garrison { .. } => return None,
        };
        if read(Query::Class(ClassField::UnitType)) == UNIT_TYPE_PATH_POINT || special {
            return None;
        }
        let category = read(Query::Class(ClassField::Category));
        Some(if BUILDING_CATEGORIES.contains(&category) { 1 } else { 4 })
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
        action: i32,
        sim_world: &mut crate::World,
    ) -> Option<crate::ids::ActionHandle>;
    #[cfg(test)]
    fn set_land_planet(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World);
    #[cfg(test)]
    fn refund_technology(&mut self, unit: Option<UnitHandle>, node: u64, fraction: f32, sim_world: &mut crate::World);
    fn player_update_selection(&mut self, part: Option<UnitHandle>, player: i64, sim_world: &mut crate::World);
    fn player_clear_selected_viewed(&mut self, part: Option<UnitHandle>, player: i64, sim_world: &mut crate::World);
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
        sound: u64,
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
    fn can_produce(&mut self, unit: Option<UnitHandle>, technology: i64, sim_world: &mut crate::World) -> bool;
    #[cfg(test)]
    fn pay(&mut self, unit: Option<UnitHandle>, node: u64, sim_world: &mut crate::World);
    #[cfg(test)]
    fn can_afford(&mut self, unit: Option<UnitHandle>, node: u64, sim_world: &mut crate::World) -> bool;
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
    fn set_scaled_model(&mut self, unit: Option<UnitHandle>, model: u64, sim_world: &mut crate::World);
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
        sound: u64,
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
    fn unload_buttons(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World);
    fn load_buttons(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World);
    fn set_animation_model(&mut self, unit: Option<UnitHandle>, frame: u32, sim_world: &mut crate::World);
    #[cfg(test)]
    fn set_part_model(
        &mut self,
        unit: Option<UnitHandle>,
        graphic_part: (u64, i64),
        frame: u32,
        paused: bool,
        sim_world: &mut crate::World,
    );
    fn model_sound1(&mut self, graphic: &AnimationModel, part: i64, sim_world: &mut crate::World) -> u64;
    fn model_sound2(&mut self, graphic: &AnimationModel, part: i64, sim_world: &mut crate::World) -> u64;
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
    fn follow_waypoint(&mut self, unit: Option<UnitHandle>, old_tile: u64, sim_world: &crate::World);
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
    fn post_load_technology(&mut self, unit: Option<UnitHandle>, technology: i64, sim_world: &mut crate::World);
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
        destination: super::cu_world::PlanetDestination,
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
pub struct ProductionNotice(());

impl ProductionNotice {
    pub(super) fn new() -> Self {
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
        kind: i64,
        sim_world: &mut crate::World,
    ) -> Option<usize> {
        self.read_record(unit, crate::units::cu_records::AffectingGraphic(kind), sim_world)
    }

    #[cfg(test)]
    fn affecting_graphic(
        &mut self,
        _unit: Option<UnitHandle>,
        _kind: i64,
        _sim_world: &mut crate::World,
    ) -> Option<usize> {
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
                let mut step = super::step::UnitStep::for_tick(world, unit);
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
    fn take_contacts(&mut self, _unit: Option<UnitHandle>) -> Vec<Option<UnitHandle>> {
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

/// The purchased upgrade and its linked set must belong to the same world.
#[derive(Clone, Copy)]
pub(super) struct CamouflageSet;

impl RecordQuery for CamouflageSet {
    type Value = u64;
    fn resolve(self, world: &crate::World, unit: Option<UnitHandle>) -> u64 {
        let power = crate::tech_consts::EECivPowerID::kCivPowerCamouflage as i32;
        if !super::player_civ::has_power_in(
            world,
            super::player_units::Roster::OwnerOf(UnitHandle::opt_u64(unit)),
            power,
        ) {
            return 0;
        }
        let index = world.tech().civ.power(power).map_or(0, |r| r.mUnitSet as u32 as usize);
        crate::app::unit_sets::set_handle_in(world, index)
    }

    #[cfg(test)]
    fn recorded(self, _: Option<u64>, mut read: impl FnMut(super::cu_records::Trace, u64, i64) -> i64) -> u64 {
        use super::cu_records::Trace;
        if read(Trace::HasCamouflage, 0, 0) != 0 {
            read(Trace::CamouflageSet, 0, 0) as u64
        } else {
            0
        }
    }
}

/// A policy covers only members of its unit set. A farm must also be built.
/// Copy the amount before paying, since the refund can reenter the simulation.
#[derive(Clone, Copy)]
struct Insurance;

impl Insurance {
    const POWER: i32 = crate::tech_consts::EECivPowerID::kCivPowerInsurance as i32;

    fn coverage(power: &crate::tech::civ::EeTechCivPower, mut query: impl FnMut(Query) -> i64) -> Option<f32> {
        (query(Query::InUnitSet(power.mUnitSet as u32)) != 0
            && (query(Query::Class(ClassField::UnitType)) != UNIT_TYPE_FARM || query(Query::Built) != 0))
            .then_some(power.mAmount)
    }
}

impl RecordQuery for Insurance {
    type Value = Option<f32>;
    fn resolve(self, world: &crate::World, unit: Option<UnitHandle>) -> Self::Value {
        if !super::player_civ::has_power_in(
            world,
            super::player_units::Roster::OwnerOf(UnitHandle::opt_u64(unit)),
            Self::POWER,
        ) {
            return None;
        }
        let power = world.tech().civ.power(Self::POWER)?;
        Self::coverage(power, |q| q.get(world, unit))
    }

    #[cfg(test)]
    fn recorded(
        self,
        peer: Option<u64>,
        mut read: impl FnMut(crate::units::cu_records::Trace, u64, i64) -> i64,
    ) -> Self::Value {
        use crate::units::cu_records::Trace;
        if read(Trace::HasInsurance, 0, 0) == 0 || read(Trace::GetInsurance, 0, 0) == 0 {
            return None;
        }
        Self::coverage(&Default::default(), |q| q.recorded(peer, &mut read))
    }
}

#[cfg(test)]
fn bits(value: f32) -> i64 {
    i64::from(value.to_bits())
}

/// `UMFloor`: the nearest integer (`lrintf`), one lower when that is above `value` (compared as a float)
fn floor(value: f32) -> i32 {
    let rounded = ee_base::math::um::lrintf(value);
    if rounded as f32 > value {
        rounded.wrapping_sub(1)
    } else {
        rounded
    }
}

/// A spawn can run scripts, so resolve the two choices independently.
#[derive(Clone, Copy)]
pub(super) enum DeathObject {
    Spawn,
    Remains,
}

impl DeathObject {
    fn eligible(self, mut read: impl FnMut(Query) -> i64) -> bool {
        let class_ok = match self {
            Self::Spawn => read(Query::Class(ClassField::HasDeathSpawn)) != 0,
            Self::Remains => {
                read(Query::Class(ClassField::HasRemains)) != 0 && read(Query::Class(ClassField::IsProjectile)) == 0
            }
        };
        class_ok && read(Query::WorldClearing) == 0
    }
}
impl RecordQuery for DeathObject {
    type Value = bool;
    fn resolve(self, world: &crate::World, unit: Option<UnitHandle>) -> bool {
        self.eligible(|q| q.get(world, unit)) && !world.shared.camera.free()
    }

    #[cfg(test)]
    fn recorded(
        self,
        peer: Option<u64>,
        mut read: impl FnMut(crate::units::cu_records::Trace, u64, i64) -> i64,
    ) -> bool {
        self.eligible(|q| q.recorded(peer, &mut read)) && read(crate::units::cu_records::Trace::FreeCamera, 0, 0) == 0
    }
}

/// The set is checked once. An enemy's free-unit callback can change
/// the remaining roster and diplomacy before we visit the next slot.
#[derive(Default)]
struct DeathPass {
    next: Option<u16>,
}

impl DeathPass {
    fn next_enemy_in(&mut self, world: &crate::World, unit: Option<UnitHandle>, killed: bool) -> Option<PlayerHandle> {
        self.next_enemy(killed, |query| match query {
            // Installed seats can be sparse. Visit the entire slot range
            // only for an admitted match. A published count of zero wins.
            Query::NumPlayers if world.standalone_match() => crate::ids::PlayerId::MAX_SLOTS as i64,
            _ => query.get(world, unit),
        })
    }

    fn next_enemy(&mut self, killed: bool, mut read: impl FnMut(Query) -> i64) -> Option<PlayerHandle> {
        if self.next.is_none() {
            if !killed || read(Query::WorldClearing) != 0 {
                return None;
            }
            let set = read(Query::UnitSet(0x92)) as u64;
            if set == 0 || read(Query::SetHasType(set)) == 0 {
                return None;
            }
        }
        let mut slot = self.next.unwrap_or_default();
        let count = read(Query::NumPlayers);
        while i64::from(slot) < count {
            let player = PlayerHandle::from_u64(read(Query::PlayerAt(slot)) as u64);
            slot = slot.wrapping_add(1);
            if player.is_some() && read(Query::EnemyState(player)) == 1 {
                self.next = Some(slot);
                return player;
            }
        }
        None
    }

    #[cfg(test)]
    fn run(
        mut self,
        h: &mut (impl CuHost + ?Sized),
        unit: Option<UnitHandle>,
        killed: bool,
        suppress: bool,
        sim_world: &mut crate::World,
    ) -> Option<f32> {
        while let Some(enemy) = self.next_enemy(killed, |q| h.read_record(unit, q, sim_world)) {
            h.update_free_unit_power(unit, Some(enemy), sim_world);
        }
        if h.read_record(unit, Query::Class(ClassField::Inactive), sim_world) != 0 {
            h.record(crate::units::cu_records::Trace::Activate, unit, 0, 0, 0, &mut [0.; 4], sim_world);
        }
        if let Some(count) = DeathCount::dying_unit(killed, h.read_record(unit, DeathSwap(None), sim_world)) {
            h.record_death(unit, count, sim_world);
        }
        if killed && !suppress {
            h.read_record(unit, Insurance, sim_world)
        } else {
            None
        }
    }
}

/// Inactive classes still step while dying. Activation, replacement
/// accounting and the insurance decision all precede the refund callback.
fn death_activity(step: &mut super::step::UnitStep<'_>, killed: bool, suppress: bool) -> Option<f32> {
    let unit = step.handle;
    if Query::Class(ClassField::Inactive).get(step.world, unit) != 0 {
        crate::app::active_ffi::queue_unit_in(step.world, UnitHandle::opt_u64(unit), true);
    }
    if let Some(count) = DeathCount::dying_unit(killed, DeathSwap(None).resolve(step.world, unit)) {
        count.apply(step.world, unit);
    }
    if killed && !suppress {
        Insurance.resolve(step.world, unit)
    } else {
        None
    }
}

/// `Kill(killed, keep_research, other)`: the dying unit's world released (the statistics, the insurance, its
/// references, cargo, holder, paths, air traffic, parts, death and remains units, goals and effects), then
/// `EEUnit::Kill`.
pub fn kill<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    killed: bool,
    keep_research: bool,
    other: bool,
    sim_world: &mut crate::World,
) {
    let suppress = keep_research || other;
    if h.read_record(unit, Query::HitPoints, sim_world) == 0 {
        return;
    }
    h.unit_taken(unit, suppress, sim_world);
    let attackers = [LinkSlot::LastAttacker, LinkSlot::Owner];
    #[cfg(not(test))]
    UnitRelease::Links(LinkDrain::default()).run(
        h,
        unit,
        &attackers,
        BeforeDrain::Death { killed, suppress },
        sim_world,
    );
    #[cfg(test)]
    {
        if let Some(amount) = DeathPass::default().run(h, unit, killed, suppress, sim_world) {
            h.pay_insurance(unit, amount, sim_world);
        }
        release_links(h, unit, &attackers, sim_world);
    }
    h.update_jit(unit, sim_world);
    #[cfg(not(test))]
    UnitRelease::Death.run_release(h, unit.into(), sim_world);
    #[cfg(test)]
    {
        crate::units::cu_world::clear_contacts(h, unit, sim_world);
        h.kill_cargo(unit, sim_world);
        h.write_record(unit, Change::Field(Field::ClearGarrison), sim_world);
        if h.read_record(unit, LinkedUnit::Holder, sim_world).is_some() {
            h.holder_release(unit, sim_world);
            release_links(h, unit, &[LinkSlot::Holder], sim_world);
        } else {
            crate::units::cu_world::release_held_units(h, unit, sim_world);
        }
    }
    #[cfg(not(test))]
    super::waypoints::cancel_and_drop(h.world_owner(), UnitHandle::opt_u64(unit), sim_world);
    #[cfg(test)]
    {
        h.cancel_paths(unit);
        h.drop_path(unit, sim_world);
    }
    #[cfg(not(test))]
    super::atc::lose_unit(h.world_owner(), UnitHandle::opt_u64(unit), sim_world);
    #[cfg(test)]
    {
        let traffic = h.read_record(unit, Query::Class(ClassField::AirTrafficType), sim_world);
        if traffic != 0 {
            if h.is_air_base(unit, sim_world) {
                h.atc_remove_airport(unit, traffic, sim_world);
            } else {
                h.atc_remove_cargo(unit, traffic, sim_world);
            }
        }
        h.write_record(unit, Change::Field(Field::ClearCollision), sim_world);
    }
    h.start_action(unit, if killed { 6000 } else { 6003 }, sim_world);
    h.action_changed(unit, sim_world);
    let next = h.read_record(unit, LinkedUnit::NextPart, sim_world);
    if next.is_some() {
        h.kill_part(next, killed, sim_world);
    }
    if !suppress {
        h.try_spawn_on_death(unit, sim_world);
        h.try_create_remains(unit, sim_world);
    }
    #[cfg(not(test))]
    super::cu_cargo::release_passenger(h, None, unit, sim_world);
    #[cfg(test)]
    if h.read_record(unit, LinkedUnit::Container, sim_world).is_some() {
        h.release_container(unit, sim_world);
    }
    h.clear_gathered_resource(unit, sim_world);
    release_links(h, unit, &[LinkSlot::Blocking, LinkSlot::LastResource], sim_world);
    if !keep_research {
        h.cancel_queued_production(unit, sim_world);
    }
    clear_goal_queues(h, unit, sim_world);
    #[cfg(not(test))]
    super::cu_misc::finish_kill_effects(h, unit, sim_world);
    #[cfg(test)]
    {
        h.keep_strongest(unit, sim_world);
        h.clear_effects(unit, crate::tech::area_effect::UnitEffectList::Affecting, sim_world);
        h.clear_effects(unit, crate::tech::area_effect::UnitEffectList::Generated, sim_world);
        h.release_conversion_effect(unit, sim_world);
        h.release_heal_effect(unit, sim_world);
        h.write_record(unit, Change::Field(Field::Tinted(false)), sim_world);
        h.release_fire_effect(unit, sim_world);
        h.write_records(unit, [Change::Field(Field::ClearGoal), Change::Field(Field::ClearActiveGoal)], sim_world);
    }
    let flags = i64::from(killed) | i64::from(keep_research) << 1 | i64::from(other) << 2;
    h.unit_kill(unit, flags, sim_world);
}

/// `for (i = 0; i < mGoalQueues.size(); i++) ClearGoalQueue(i)` (the size asked each pass)
fn clear_goal_queues<H: CuHost + ?Sized>(h: &mut H, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
    #[cfg(not(test))]
    super::cu_small::clear_actor_queues(h, super::goals::QueueActor::Listed { unit, complex_only: false }, sim_world);
    #[cfg(test)]
    super::cu_small::clear_all_goal_queues(h, unit, sim_world);
}

/// Ordered teardown of the reference-counted members. Some fields must be
/// cleared even when the old handle no longer resolves.
#[derive(Clone, Copy)]
pub(super) enum LinkSlot {
    Blocking,
    LastResource,
    Owner,
    LastAttacker,
    Holder,
    Previous,
    Next,
    Home,
    Container,
    Mine,
}

impl LinkSlot {
    fn fields(self) -> (LinkedUnit, Link) {
        match self {
            Self::Blocking => (LinkedUnit::Blocking, Link::BlockingUnit),
            Self::LastResource => (LinkedUnit::LastResource, Link::LastResource),
            Self::Owner => (LinkedUnit::Owner, Link::Owner),
            Self::LastAttacker => (LinkedUnit::LastAttacker, Link::LastAttacker),
            Self::Holder => (LinkedUnit::Holder, Link::Holder),
            Self::Previous => (LinkedUnit::PreviousPart, Link::PreviousPart),
            Self::Next => (LinkedUnit::NextPart, Link::NextPart),
            Self::Home => (LinkedUnit::HomeBase, Link::HomeBase),
            Self::Container => (LinkedUnit::Container, Link::Container),
            Self::Mine => (LinkedUnit::Mine, Link::Mine),
        }
    }

    fn always_clear(self) -> bool {
        matches!(self, Self::Owner | Self::LastAttacker | Self::Holder)
    }
}

#[derive(Default)]
pub(super) struct LinkDrain {
    targets: Option<usize>,
    index: usize,
    resume: Option<crate::ids::UnitId>,
}

impl LinkDrain {
    pub(super) fn advance(
        &mut self,
        mut step: super::step::UnitStep<'_>,
        slots: &[LinkSlot],
    ) -> Option<super::cu_records::FinalRelease> {
        let key = step.key?;
        if let Some(original) = self.resume.take() {
            if key != original {
                return None;
            }
            if self.targets.is_none() {
                step.change(Change::Link(slots[self.index].fields().1, None));
                self.index += 1;
            }
        }
        // Invalidation walks the live citizen queue without popping it:
        // each final release may change the remaining targets.
        while let Some(index) = self.targets {
            let queue = &step.world.units().get(key)?.complex.mCitizenBuildQueue;
            let Some(&entry) = queue.get(index) else {
                step.change(Change::Field(Field::ClearBuildTargets));
                self.targets = None;
                break;
            };
            self.targets = Some(index + 1);
            if let Some(target) = entry.and_then(|id| step.world.units().key_of(id)) {
                if let Some(last) = super::cu_records::FinalRelease::take(step.world, Some(target)) {
                    self.resume = Some(key);
                    return Some(last);
                }
            }
        }
        while let Some(&slot) = slots.get(self.index) {
            let (query, field) = slot.fields();
            let target = query.get(step.world, step.handle);
            if target.is_some() {
                if let Some(last) = super::cu_records::FinalRelease::take(step.world, target) {
                    self.resume = Some(key);
                    return Some(last);
                }
            }
            if target.is_some() || slot.always_clear() {
                step.change(Change::Link(field, None));
            }
            self.index += 1;
        }
        None
    }
}

/// Death accounting precedes the first link release. Each notification may
/// change the next refund total or the links that still need to be released.
#[cfg(not(test))]
enum BeforeDrain {
    Death { killed: bool, suppress: bool },
    Refund(f32),
    Notices(NextNotice),
    Ready,
}

#[cfg(not(test))]
struct DrainPass<'a> {
    release: UnitRelease,
    slots: &'a [LinkSlot],
    before: BeforeDrain,
    death: DeathPass,
}

#[cfg(not(test))]
enum DrainPause {
    Enemy(PlayerHandle),
    Commit,
    Effect(super::uu_cases::Attachment),
    Notice(RefundNotice),
    Release(ReleasePause),
    Done(bool),
}

#[cfg(not(test))]
impl DrainPass<'_> {
    fn advance(&mut self, world: &mut crate::World, source: super::step::StepUnit) -> (Option<UnitHandle>, DrainPause) {
        use std::ops::ControlFlow;
        let mut step = super::step::UnitStep::resolve(world, source);
        loop {
            let unit = step.handle;
            match &mut self.before {
                BeforeDrain::Death { killed, suppress } => {
                    if let Some(enemy) = self.death.next_enemy_in(step.world, unit, *killed) {
                        return (unit, DrainPause::Enemy(enemy));
                    }
                    let killed = *killed;
                    self.before =
                        death_activity(&mut step, killed, *suppress).map_or(BeforeDrain::Ready, BeforeDrain::Refund);
                    if killed && step.world.hears(SimEvent::UnitKilled) {
                        let head = LinkedUnit::PreviousPart.get(step.world, unit).is_none();
                        let killer = LinkedUnit::LastAttacker.get(step.world, unit);
                        let killer = step.world.script_unit(killer);
                        if head {
                            step.world.announce_unit(SimEvent::UnitKilled, unit, &[killer]);
                        }
                    }
                    if step.world.has_outputs() {
                        return (unit, DrainPause::Commit);
                    }
                }
                BeforeDrain::Refund(fraction) => {
                    if let Some((target, notices)) = pay_insurance_in(step.world, unit, *fraction) {
                        self.before = BeforeDrain::Notices(notices);
                        return (unit, DrainPause::Effect(target));
                    }
                    self.before = BeforeDrain::Ready;
                    if step.world.has_outputs() {
                        return (unit, DrainPause::Commit);
                    }
                }
                BeforeDrain::Notices(next) => {
                    if let Some(notice) = next.resolve(step.world, None) {
                        next.start = notice.index + 1;
                        return (unit, DrainPause::Notice(notice));
                    }
                    self.before = BeforeDrain::Ready;
                }
                BeforeDrain::Ready => {
                    return (
                        unit,
                        match self.release.advance(step, self.slots) {
                            ControlFlow::Break(sound) => DrainPause::Done(sound),
                            ControlFlow::Continue(pause) => DrainPause::Release(pause),
                        },
                    )
                }
            }
        }
    }
}

#[cfg(not(test))]
impl UnitRelease {
    pub(super) fn run_release(
        self,
        h: &mut (impl CuHost + ?Sized),
        source: super::step::StepUnit,
        sim_world: &mut crate::World,
    ) {
        self.run(h, source, &[], BeforeDrain::Ready, sim_world);
    }

    fn run(
        self,
        h: &mut (impl CuHost + ?Sized),
        source: impl Into<super::step::StepUnit>,
        slots: &[LinkSlot],
        before: BeforeDrain,
        sim_world: &mut crate::World,
    ) -> bool {
        let mut source = source.into();
        let mut pass = DrainPass { release: self, slots, before, death: DeathPass::default() };
        loop {
            let (unit, call) = h.world_owner().update_in(sim_world, |world| pass.advance(world, source));
            source = unit.into();
            match call {
                DrainPause::Done(sound) => return sound,
                DrainPause::Enemy(enemy) => h.update_free_unit_power(unit, Some(enemy), sim_world),
                DrainPause::Commit | DrainPause::Release(ReleasePause::Commit) => {}
                DrainPause::Effect(target) => target.emit(
                    h.world_owner(),
                    crate::game_ids::EEGraphicEffectID::kGraphicEffectDisbandUnitEmitter,
                    true,
                    sim_world,
                ),
                DrainPause::Notice(notice) => notice.deliver(h.world_owner(), sim_world),
                DrainPause::Release(ReleasePause::Kill(cargo)) => h.kill_unit(cargo, sim_world),
                DrainPause::Release(ReleasePause::Last(next, last)) => {
                    last.finish(h.world_owner(), sim_world);
                    source = next;
                }
            }
        }
    }
}

pub(super) fn release_links<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    slots: &[LinkSlot],
    sim_world: &mut crate::World,
) {
    #[cfg(not(test))]
    UnitRelease::Links(LinkDrain::default()).run(h, unit, slots, BeforeDrain::Ready, sim_world);
    #[cfg(test)]
    for &slot in slots {
        let (get, clear) = slot.fields();
        let object = h.read_record(unit, get, sim_world);
        if object.is_some() {
            h.dereference(unit, object, sim_world);
        }
        if object.is_some() || slot.always_clear() {
            h.write_record(unit, Change::Link(clear, None), sim_world);
        }
    }
}

/// `Invalidate()`: the unit removed from play (its path, goals, queues, sound and every unit reference it holds),
/// then `EEUnit::Remove` and the class's buttons.
pub fn invalidate<H: CuHost + ?Sized>(h: &mut H, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
    if h.read_record(unit, Query::Research, sim_world) != TECH_NONE {
        h.play_effect(unit, 100000, sim_world);
    }
    #[cfg(not(test))]
    super::audio::VoiceChange::Invalidate.apply(h.world_owner(), UnitHandle::opt_u64(unit), sim_world);
    #[cfg(test)]
    {
        h.drop_path(unit, sim_world);
        h.stop_sound(unit, false, sim_world);
        if h.read_record(unit, Query::Sound, sim_world) != 0 {
            h.dereference_sound(unit, sim_world);
        }
        h.write_record(unit, Change::Field(Field::Sound(None)), sim_world);
    }
    clear_goal_queues(h, unit, sim_world);
    let initial = [LinkSlot::Owner, LinkSlot::LastAttacker];
    #[cfg(not(test))]
    UnitRelease::Links(LinkDrain { targets: Some(0), ..Default::default() }).run(
        h,
        unit,
        &initial,
        BeforeDrain::Ready,
        sim_world,
    );
    #[cfg(test)]
    {
        let mut j: i64 = 0;
        while j < h.read_record(unit, Query::TargetCount, sim_world) {
            h.build_target_dereference(unit, j, sim_world);
            j += 1;
        }
        h.write_record(unit, Change::Field(Field::ClearBuildTargets), sim_world);
        release_links(h, unit, &initial, sim_world);
    }
    #[cfg(not(test))]
    if let Some(unit) = unit {
        super::patrol_group::invalidate_point(h.world_owner(), unit, sim_world);
    }
    #[cfg(test)]
    {
        let group = h.read_record(unit, Query::PatrolGroup, sim_world) as u64;
        if group != 0 {
            h.patrol_remove(unit, group, sim_world);
            // Removal may have changed the unit's route through a callback.
            let remaining = h.read_record(unit, Query::PatrolGroup, sim_world) as u64;
            if remaining != 0 {
                h.patrol_dereference(unit, remaining, sim_world);
                h.write_record(unit, Change::PatrolGroup(None), sim_world);
            }
        }
    }
    let links = [
        LinkSlot::Previous,
        LinkSlot::Next,
        LinkSlot::Home,
        LinkSlot::Container,
        LinkSlot::Mine,
        LinkSlot::Owner,
        LinkSlot::LastAttacker,
    ];
    #[cfg(not(test))]
    let sound = UnitRelease::Invalidate(LinkDrain::default()).run(h, unit, &links, BeforeDrain::Ready, sim_world);
    #[cfg(test)]
    let sound = {
        release_links(h, unit, &links, sim_world);
        crate::units::cu_world::clear_contacts(h, unit, sim_world);
        h.write_records(unit, [Change::Field(Field::ClearActiveGoal), Change::Field(Field::ClearGoal)], sim_world);
        if h.read_record(unit, LinkedUnit::Holder, sim_world).is_some() {
            h.holder_release(unit, sim_world);
            h.clear_holder(unit, sim_world);
        } else {
            crate::units::cu_world::release_held_units(h, unit, sim_world);
        }
        h.write_record(unit, Change::Field(Field::ClearIgnored), sim_world);
        h.read_record(unit, Query::Sound, sim_world) != 0
    };
    if sound {
        #[cfg(not(test))]
        super::audio::VoiceChange::StopAndClear { unless_looping: false }.apply(
            h.world_owner(),
            UnitHandle::opt_u64(unit),
            sim_world,
        );
        #[cfg(test)]
        {
            h.stop_sound(unit, false, sim_world);
            h.release_sound(unit, sim_world);
        }
    }
    h.unit_remove(unit, sim_world);
    if h.read_record(unit, UnloadButtons, sim_world) {
        h.unload_buttons(unit, sim_world);
    }
    h.write_record(unit, Change::Field(Field::Foundation(false)), sim_world);
}

#[derive(Clone, Copy)]
struct UnloadButtons;

impl RecordQuery for UnloadButtons {
    type Value = bool;
    fn resolve(self, world: &crate::World, unit: Option<UnitHandle>) -> bool {
        let building = super::rec::unit_and_class_in(world, unit)
            .and_then(|(_, class)| class)
            .is_some_and(|class| super::cls_dispatch::is_land_building(class.fields.mCategory as usize));
        !building
            || Query::Built.get(world, unit) != 0
            || ((Query::WorldClearing.get(world, unit) != 0 || world.shared.shutting_down())
                && Query::Foundation.get(world, unit) != 0)
    }

    #[cfg(test)]
    fn recorded(
        self,
        peer: Option<u64>,
        mut read: impl FnMut(crate::units::cu_records::Trace, u64, i64) -> i64,
    ) -> bool {
        use super::cu_records::Trace;
        read(Trace::IsLandBuilding, 0, 0) == 0
            || Query::Built.recorded(peer, &mut read) != 0
            || ((Query::WorldClearing.recorded(peer, &mut read) != 0 || read(Trace::ShuttingDown, 0, 0) != 0)
                && Query::Foundation.recorded(peer, read) != 0)
    }
}

/// Admission reads no callbacks. Resolve the aircraft capacity and citizen
/// eligibility together before drawing, then reread availability on a hit.
struct Product {
    scale: f32,
    citizen: bool,
}

impl Product {
    fn admit(t: super::unit_queries::Target<'_>, node: u64) -> Option<Self> {
        let Some((_, class, scale)) = super::tech_cases::ProductStats(node).resolve(t.world, t.handle) else {
            return Some(Self { scale: 1., citizen: false });
        };
        Self::admit_class(t, class, scale)
    }

    fn admit_class(t: super::unit_queries::Target<'_>, class: Option<UnitClassHandle>, scale: f32) -> Option<Self> {
        use super::rec::ClassRef;
        let world = t.world;
        let unit = t.handle;
        let selected = if class.is_some() {
            Some(ClassRef::Handle(class))
        } else {
            t.unit().and_then(|u| u.unit.mUnitClass).map(ClassRef::Slot)
        };
        let selected = selected.and_then(|id| id.resolve(world));
        if selected.is_some_and(|aircraft| {
            crate::units::cls_dispatch::is_aircraft(aircraft)
                && aircraft.fields.mWeight > Query::AtcCargoRoom(class).get(world, unit) as i32
        }) {
            return None;
        }
        Some(Self {
            scale,
            citizen: selected.is_some_and(|unit| i64::from(unit.fields.mUnitType) == UNIT_TYPE_CITIZEN),
        })
    }

    #[cfg(test)]
    fn recorded(
        h: &mut (impl CuHost + ?Sized),
        unit: Option<UnitHandle>,
        node: u64,
        sim_world: &mut crate::World,
    ) -> Option<Self> {
        use super::cu_records::Trace;
        let Some((kind, class, scale)) = h.read_record(unit, super::tech_cases::ProductStats(node), sim_world) else {
            return Some(Self { scale: 1., citizen: false });
        };
        if h.record(Trace::ClassIsAircraft, unit, UnitClassHandle::opt_u64(class), 0, 0, &mut [0.; 4], sim_world) != 0 {
            let weight = h.read_record(unit, Query::SelectedClass(class, ClassField::Weight), sim_world) as i32;
            if weight > h.read_record(unit, Query::AtcCargoRoom(class), sim_world) as i32 {
                return None;
            }
        }
        let selected = UnitClassHandle::from_u64(h.read_record(unit, Query::LookupClass(kind), sim_world) as u64);
        let citizen = h.read_record(unit, Query::SelectedClass(selected, ClassField::UnsignedType), sim_world)
            == UNIT_TYPE_CITIZEN;
        Some(Self { scale, citizen })
    }
}

/// A random draw may run a trace observer. Resolve both the replacement
/// citizen and its technology in a fresh borrow after that draw.
#[derive(Clone, Copy)]
struct FemaleCitizen;

impl RecordQuery for FemaleCitizen {
    type Value = Option<i64>;
    fn resolve(self, world: &crate::World, unit: Option<UnitHandle>) -> Self::Value {
        use super::player::PlayerQuery;
        let class = world.class(crate::ids::ClassId::new(UNIT_TYPE_FEMALE_CITIZEN as u16))?;
        let technology = class.fields.mTechnology;
        let node = crate::tech::nodes::PlayerTechnology(technology as i32)
            .query_in(world, super::player_units::Roster::OwnerOf(UnitHandle::opt_u64(unit)))?;
        world.tech_available(node).then_some(i64::from(technology))
    }
    #[cfg(test)]
    fn recorded(
        self,
        peer: Option<u64>,
        mut read: impl FnMut(super::cu_records::Trace, u64, i64) -> i64,
    ) -> Self::Value {
        use super::cu_records::Trace;
        let other = Query::LookupClass(UNIT_TYPE_FEMALE_CITIZEN as i32).recorded(peer, &mut read) as u64;
        let other = UnitClassHandle::from_u64(other)?;
        let field = Query::SelectedClass(Some(other), ClassField::Technology);
        let technology = field.recorded(peer, &mut read);
        if read(Trace::ResearchNode, 0, technology) == 0 {
            return None;
        }
        let technology = field.recorded(peer, &mut read);
        let available = read(Trace::ResearchNode, 0, technology) as u64;
        (read(Trace::NodeAvailable, available, 0) != 0).then(|| field.recorded(peer, read))
    }
}

#[cfg(not(test))]
fn producer(world: &crate::World, handle: Option<UnitHandle>) -> (Option<PlayerHandle>, i32) {
    let Some((unit, class)) = super::rec::unit_and_class_in(world, handle) else { return (None, 0) };
    (unit.rts.mPlayer.and_then(|id| world.player_key(id)), class.map_or(0, |c| c.fields.mUnitType as i32))
}

#[cfg(not(test))]
pub(super) fn refund_order(world: &mut crate::World, unit: Option<UnitHandle>, node: u64, fraction: f32) {
    let (player, kind) = producer(world, unit);
    super::player_econ::game::refund_in(world, player, super::tech_cases::nd(node), kind, fraction);
}

trait ProductionRecords {
    fn read<Q: RecordQuery>(&mut self, query: Q) -> Q::Value;
    fn admit(&mut self, front: &Front) -> Option<Product>;
    fn edit(&mut self, node: u64, field: Field) -> Option<ProductionNotice>;
    fn refund(&mut self, node: u64);
    fn remove_started(&mut self);
}

#[cfg(not(test))]
impl ProductionRecords for super::step::UnitStep<'_> {
    fn read<Q: RecordQuery>(&mut self, query: Q) -> Q::Value {
        query.resolve(self.world, self.handle)
    }
    fn admit(&mut self, front: &Front) -> Option<Product> {
        let (player, kind) = producer(self.world, self.handle);
        let order = (front.tech as i32, kind, 1);
        if !player.is_some_and(|player| super::player_kind::can_produce_in(self.world, player, order, false, 2, None)) {
            return None;
        }
        let target = super::unit_queries::UnitQueries { unit: self.handle, class: None }.resolve(self.world);
        Product::admit(target, front.node)
    }
    fn edit(&mut self, node: u64, field: Field) -> Option<ProductionNotice> {
        self.change(Change::Field(field));
        (super::tech_cases::node_class(self.world, node) <= 0).then(ProductionNotice::new)
    }
    fn refund(&mut self, node: u64) {
        refund_order(self.world, self.handle, node, 1.);
    }
    fn remove_started(&mut self) {
        self.change(Change::Field(Field::RemoveProduction(0)));
    }
}

#[cfg(test)]
impl<H: CuHost + ?Sized> ProductionRecords for (&mut H, Option<UnitHandle>, &mut crate::World) {
    fn read<Q: RecordQuery>(&mut self, query: Q) -> Q::Value {
        self.0.read_record(self.1, query, self.2)
    }
    fn admit(&mut self, front: &Front) -> Option<Product> {
        if !self.0.can_produce(self.1, front.tech, self.2) {
            return None;
        }
        Product::recorded(self.0, self.1, front.node, self.2)
    }
    fn edit(&mut self, node: u64, field: Field) -> Option<ProductionNotice> {
        let notice = self.0.production_edit(self.1, field, self.2);
        (self.0.node_unit_class(self.1, node, self.2) as i32 <= 0).then_some(notice)
    }
    fn refund(&mut self, node: u64) {
        self.0.refund_technology(self.1, node, 1., self.2);
    }
    fn remove_started(&mut self) {
        self.0.write_record(self.1, Change::Field(Field::RemoveProduction(0)), self.2);
    }
}

enum ProductionPhase {
    Start,
    Refund(u64),
    SetTime(ProductionTime),
    RemoveStarted,
}

enum ProductionPause {
    Notice(ProductionNotice, ProductionPhase),
    Play { technology: i64, time: ProductionTime, citizen: bool },
}

impl ProductionPhase {
    /// An unavailable entry is removed before notifying and refunded afterwards,
    /// including the last entry. Only recheck Built once an available item is found.
    fn advance(mut self, records: &mut impl ProductionRecords) -> Option<ProductionPause> {
        loop {
            let front = match self {
                Self::Start => {
                    let front = records.read(ProductionFront::Start)?;
                    if front.available {
                        let product = records.admit(&front)?;
                        return Some(ProductionPause::Play {
                            technology: front.tech,
                            time: ProductionTime { node: front.node, flags: front.flags, scale: product.scale },
                            citizen: product.citizen,
                        });
                    }
                    front
                }
                Self::Refund(node) => {
                    records.refund(node);
                    let next = records.read(ProductionFront::AfterRefund)?;
                    if next.available {
                        self = Self::Start;
                        continue;
                    }
                    next
                }
                Self::SetTime(time) => {
                    let duration = records.read(time);
                    if let Some(notice) = records.edit(time.node, Field::ProductionTime(duration)) {
                        return Some(ProductionPause::Notice(notice, Self::RemoveStarted));
                    }
                    records.remove_started();
                    return None;
                }
                Self::RemoveStarted => {
                    records.remove_started();
                    return None;
                }
            };
            self = Self::Refund(front.node);
            if let Some(notice) = records.edit(front.node, Field::RemoveProduction(0)) {
                return Some(ProductionPause::Notice(notice, self));
            }
        }
    }
}

/// `StartProduction()`: draw the citizen variant when the decision is made.
/// Observers, media and UI notices run outside the borrow and can change the queue.
pub fn start_production<H: CuHost + ?Sized>(h: &mut H, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
    let mut phase = ProductionPhase::Start;
    loop {
        #[cfg(not(test))]
        let action = {
            use crate::world::game_hooks::DrawStep;
            let mut phase = Some(phase);
            h.world_owner().draw_phase(
                |world, resumed: Option<((i64, ProductionTime), f32)>| {
                    let choose = |world: &crate::World, technology, time, draw| {
                        let technology = if draw >= 0.5 {
                            FemaleCitizen.resolve(world, unit).unwrap_or(technology)
                        } else {
                            technology
                        };
                        Some(ProductionPause::Play { technology, time, citizen: false })
                    };
                    if let Some(((technology, time), draw)) = resumed {
                        return DrawStep::Read(choose(world, technology, time, draw));
                    }
                    let mut step = super::step::UnitStep::for_tick(world, unit);
                    match phase.take().expect("production phase").advance(&mut step) {
                        Some(ProductionPause::Play { technology, time, citizen: true }) => {
                            match step.world.try_gameplay_draw() {
                                Ok(draw) => DrawStep::Done(choose(step.world, technology, time, draw)),
                                Err(wait) => DrawStep::Wait((technology, time), wait),
                            }
                        }
                        action => DrawStep::Done(action),
                    }
                },
                sim_world,
            )
        };
        #[cfg(test)]
        let action = phase.advance(&mut (&mut *h, unit, &mut *sim_world));
        phase = match action {
            None => return,
            Some(ProductionPause::Notice(notice, next)) => {
                h.post_jit(notice, sim_world);
                next
            }
            Some(ProductionPause::Play { technology, time, citizen }) => {
                #[cfg(not(test))]
                debug_assert!(!citizen, "citizen choice resolved with the draw");
                #[cfg(test)]
                let technology = if citizen {
                    let draw = f32::from_bits(h.record(
                        super::cu_records::Trace::Random,
                        unit,
                        0,
                        0,
                        0,
                        &mut [0.; 4],
                        sim_world,
                    ) as u32);
                    if draw >= 0.5 {
                        h.read_record(unit, FemaleCitizen, sim_world).unwrap_or(technology)
                    } else {
                        technology
                    }
                } else {
                    technology
                };
                h.play_effect(unit, technology, sim_world);
                ProductionPhase::SetTime(time)
            }
        };
    }
}

impl super::step::UnitStep<'_> {
    /// No callbacks occur while removing a foundation. Follow live
    /// generation keys until the chain ends or a link is stale.
    fn clear_built_parts(self) {
        let mut next = self.key;
        while let Some(key) = next {
            let Some(part) = self.world.units_mut().get_mut(key) else {
                break;
            };
            part.complex.mIsBuilt = false;
            next = part.complex.mNextPart;
        }
    }

    fn pay_part(&mut self) -> Option<crate::ids::UnitId> {
        let record = self.world.units_mut().get_mut(self.key?)?;
        record.complex.mIsPaidFor = true;
        record.complex.mNextPart
    }
}

#[derive(Clone, Copy)]
enum PartPhase {
    ResolveComplex,
    Clear,
    Inspect,
    Build(Option<PlayerHandle>),
    Notify(Option<PlayerHandle>),
    Completed,
    Pay,
    Finished,
}

#[cfg_attr(test, derive(Debug, PartialEq))]
enum PartAction {
    Sight {
        on: bool,
        #[cfg(not(test))]
        source: (super::sight_host::PreparedSight, [u32; 2]),
    },
    Notify {
        player: Option<PlayerHandle>,
        #[cfg(not(test))]
        computer: Option<crate::cp::place_game::EeCpPlaceCtx>,
    },
    Refresh,
    #[cfg(not(test))]
    Site(super::goal_view::SitePhase),
    Done,
}

struct Completion {
    part: Option<UnitHandle>,
    phase: PartPhase,
    update_sight: bool,
    load_buttons: bool,
}

impl Completion {
    /// Sight changes can alter the building. Keep the original player, but
    /// resolve the airport type and controller only after sight is restored.
    fn advance(
        &mut self,
        mut step: super::step::UnitStep<'_>,
        finish: impl FnOnce(&mut crate::World) -> PartAction,
    ) -> PartAction {
        loop {
            match self.phase {
                PartPhase::ResolveComplex => {
                    let Some(key) = step.key.and_then(|id| step.world.units().get(id)?.unit.mComplexUnit) else {
                        return PartAction::Done;
                    };
                    step = super::step::UnitStep::retained(step.world, key);
                    self.part = step.handle;
                    self.phase = PartPhase::Inspect;
                    continue;
                }
                PartPhase::Clear => {
                    step.clear_built_parts();
                    return PartAction::Done;
                }
                PartPhase::Inspect => {
                    let Some(part) = step.key.and_then(|id| step.world.units().get(id)) else {
                        self.phase = PartPhase::Finished;
                        continue;
                    };
                    if !part.complex.mIsBuilt {
                        self.phase = PartPhase::Build(PlayerHandle::from_u64(super::rec::player_handle_in(
                            step.world,
                            part.rts.mPlayer,
                        )));
                        if self.update_sight
                            && part
                                .unit
                                .mUnitClass
                                .and_then(|id| step.world.class(id))
                                .is_some_and(|c| super::cls_dispatch::is_land_building(c.fields.mCategory as usize))
                        {
                            if let Some(action) = Self::sight(&step, false) {
                                return action;
                            }
                        }
                        continue;
                    }
                }
                PartPhase::Build(player) => {
                    step.change(Change::Field(Field::Built(true)));
                    self.phase = PartPhase::Notify(player);
                    if self.update_sight {
                        if let Some(action) = Self::sight(&step, true) {
                            return action;
                        }
                    }
                    continue;
                }
                PartPhase::Notify(player) => {
                    if let Some(player) = player {
                        self.phase = PartPhase::Completed;
                        #[cfg(not(test))]
                        let computer = {
                            let traffic = Query::Class(ClassField::AirTrafficType).get(step.world, self.part);
                            if traffic != 0 {
                                let airport = step.world.units().id_of_handle(self.part);
                                let control = super::uc_view::player_atc(step.world, player.raw_u64(), traffic);
                                if let Some((control, airport)) = control.zip(airport) {
                                    super::atc::add_airport_in(step.world, control, airport);
                                }
                            }
                            crate::cp::player_game::computer_context(step.world, player)
                        };
                        return PartAction::Notify {
                            player: Some(player),
                            #[cfg(not(test))]
                            computer,
                        };
                    }
                    self.phase = PartPhase::Pay;
                    if self.load_buttons {
                        return PartAction::Refresh;
                    }
                    continue;
                }
                PartPhase::Completed => {
                    self.phase = PartPhase::Pay;
                    let kind = Query::Class(ClassField::UnitType).get(step.world, self.part);
                    if matches!(kind, UNIT_TYPE_GRANARY_IMPROVED | UNIT_TYPE_GRANARY) {
                        step.world.request_replant(step.id);
                        return PartAction::Refresh;
                    }
                    if self.load_buttons {
                        return PartAction::Refresh;
                    }
                    continue;
                }
                PartPhase::Pay => {}
                PartPhase::Finished => return finish(step.world),
            }
            let Some(next) = step.pay_part() else {
                self.phase = PartPhase::Finished;
                continue;
            };
            let world = step.world;
            step = super::step::UnitStep::retained(world, next);
            self.part = step.handle;
            self.phase = PartPhase::Inspect;
        }
    }

    fn sight(step: &super::step::UnitStep<'_>, on: bool) -> Option<PartAction> {
        #[cfg(test)]
        if step.world.units().get(step.key?)?.rts.mObjectKind.mValue != super::kinds::EE_OBJECT_COMPLEX_UNIT {
            return None;
        }
        Some(PartAction::Sight {
            on,
            #[cfg(not(test))]
            source: super::sight_host::PreparedSight::complex(step.world, UnitHandle::opt_u64(step.handle), None)?,
        })
    }

    #[cfg(not(test))]
    fn advance_site(
        &mut self,
        world: &mut crate::World,
        media: Option<(Option<PlayerHandle>, i32)>,
        site: Option<(Option<PlayerHandle>, Option<UnitHandle>)>,
        phase: super::goal_view::SitePhase,
    ) -> PartAction {
        let step = super::step::UnitStep::for_tick(world, self.part);
        if let Some((Some(player), target_type)) = media {
            super::player_rest::media_check(step.world, player, target_type, true);
        }
        // The last payment and site inspection share a borrow.
        // A wall callback or queued cue returns to Finished without
        // repaying parts or repeating the class notifications.
        self.advance(step, |world| {
            site.and_then(|(player, building)| {
                phase.advance(world, (PlayerHandle::opt_u64(player), UnitHandle::opt_u64(building)))
            })
            .map_or(PartAction::Done, PartAction::Site)
        })
    }

    #[cfg(not(test))]
    fn run(
        mut self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        mut media: Option<(Option<PlayerHandle>, i32)>,
        sim_world: &mut crate::World,
    ) {
        use super::goal_view::SitePhase;
        let building = self.part;
        let site = media.map(|(player, _)| (player, building));
        let mut phase = SitePhase::Start;
        loop {
            let action = owner.update_in(sim_world, |world| self.advance_site(world, media.take(), site, phase));
            match action {
                PartAction::Site(next) => {
                    if matches!(next, SitePhase::AfterWall) {
                        super::uu_body::space_energy_wall(
                            &mut super::uu_body::game::Game::for_owner(owner),
                            UnitHandle::opt_u64(building),
                            false,
                            sim_world,
                        );
                    }
                    phase = next;
                }
                PartAction::Sight { on, source: (prepared, at) } => prepared.run(owner, at, on, sim_world),
                PartAction::Notify { player, computer } => match computer {
                    Some(ctx) => {
                        crate::cp::player_game::unit_completed_in(owner, ctx, UnitHandle::opt_u64(self.part), sim_world)
                    }
                    None => {
                        if let Some(player) = player {
                            super::player_kind::own_unit_completed(
                                owner,
                                player,
                                UnitHandle::opt_u64(self.part),
                                sim_world,
                            );
                        }
                    }
                },
                PartAction::Refresh => {
                    if self.load_buttons {
                        super::upgrade_media::game::unit_class_media(
                            owner,
                            UnitHandle::opt_u64(self.part),
                            super::upgrade_media::EE_UNITS_UPGRADE_MEDIA_LOAD_BUTTONS,
                            sim_world,
                        );
                    }
                }
                PartAction::Done => return,
            }
        }
    }
}

/// Starting an action skips the dying-command check for land buildings.
#[derive(Clone, Copy)]
pub(super) enum CurrentCommand {
    ForAction,
    ForMovement,
}
impl RecordQuery for CurrentCommand {
    type Value = u32;
    fn resolve(self, w: &crate::World, unit: Option<UnitHandle>) -> u32 {
        let Some((u, class)) = super::rec::unit_and_class_in(w, unit) else { return 0 };
        if u.complex.mCommand.is_none()
            || (matches!(self, Self::ForAction)
                && class.is_some_and(|c| super::cls_dispatch::is_land_building(c.fields.mCategory as usize)))
        {
            return 0;
        }
        crate::world::UnitView::from_world_handle(w, unit).map_or(0, |u| u.command_type())
    }
    #[cfg(test)]
    fn recorded(self, _: Option<u64>, mut read: impl FnMut(super::cu_records::Trace, u64, i64) -> i64) -> u32 {
        use super::cu_records::Trace;
        if Query::HasCommand.recorded(None, &mut read) == 0
            || (matches!(self, Self::ForAction) && read(Trace::IsLandBuilding, 0, 0) != 0)
        {
            return 0;
        }
        read(Trace::CommandType, 0, 0) as u32
    }
}

fn accepts_action(current: u32, wanted: u32) -> bool {
    !(ACTION_DYING..=ACTION_KILL).contains(&current) || (ACTION_DYING..=ACTION_KILL).contains(&wanted)
}

#[derive(Clone, Copy)]
enum ActionRecipient {
    Part(Option<UnitHandle>),
    Saved(u32),
    Order { id: u32, linked: bool },
    Actor(Option<UnitHandle>),
}

impl super::unit_queries::UnitAddress for ActionRecipient {
    fn handle(self, world: &crate::World) -> Option<UnitHandle> {
        match self {
            Self::Saved(id) => super::unit_queries::SavedComplex(id).handle(world),
            Self::Order { id, .. } => UnitHandle::from_raw(super::ffi::UnitLookup::Live.resolve_in(world, id)),
            Self::Part(part) => super::rec::complex_of(world, part),
            Self::Actor(unit) => unit,
        }
    }
}

impl ActionRecipient {
    fn change(self, world: &crate::World) -> Option<super::uck_kinds::ActionChange> {
        use super::unit_queries::UnitAddress;
        let handle = self.handle(world);
        match self {
            Self::Order { .. } if handle.is_none() => None,
            Self::Order { linked: true, .. } => {
                Some(super::uck_kinds::ActionChange::for_part(world, UnitHandle::opt_u64(handle)))
            }
            _ => Some(super::uck_kinds::ActionChange::for_unit(world, handle)),
        }
    }
}

pub(super) enum MovementCommand {
    Prepare,
    Location(super::location::EeUnitsLocationGoal),
    Displaced,
}

impl MovementCommand {
    pub(super) fn request(self, step: &mut super::step::UnitStep<'_>) -> i32 {
        match self {
            Self::Prepare => super::location::ACTION_PREPARE_TO_MOVE as i32,
            Self::Location(destination) => {
                destination.prepare_start(step.world, step.handle.expect("a unit handle")) as i32
            }
            Self::Displaced => {
                // A unit pushed out of a footprint loses the old path even
                // when its dying command prevents installation of idle.
                step.drop_path();
                super::uc_create::ACTION_IDLE as i32
            }
        }
    }
}

#[cfg(not(test))]
pub(crate) fn prepare_to_move_in(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    CommandChange::Movement { unit, command: MovementCommand::Prepare }.run(owner, sim_world);
}

#[cfg(not(test))]
pub(crate) fn special_order_action(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: Option<UnitHandle>,
    attack: bool,
    sim_world: &mut crate::World,
) {
    CommandChange::Special { unit, attack }.run(owner, sim_world);
}

#[cfg(not(test))]
pub(super) enum CommandChange {
    Health { unit: Option<UnitHandle>, points: i64 },
    Created { unit: Option<UnitHandle>, class: Option<UnitClassHandle> },
    Special { unit: Option<UnitHandle>, attack: bool },
    Movement { unit: Option<UnitHandle>, command: MovementCommand },
    Start { unit: Option<UnitHandle>, action: i32 },
    Defend { unit: Option<UnitHandle>, part: Option<UnitHandle> },
    Saved { id: u32, action: i32 },
    Order { id: u32, request: super::uh_body::OrderAction },
    Camouflage { unit: Option<UnitHandle>, command: super::cu_misc::CamouflageCommand },
}

#[cfg(not(test))]
struct CommandPass {
    health: Option<Option<UnitClassHandle>>,
    request: Option<CommandChange>,
    recipient: Option<ActionRecipient>,
    install: Option<i32>,
}

#[cfg(not(test))]
enum CommandPause {
    Health(crate::world::ui_posts::IconRefresh),
    Camouflage(crate::app::minimap::live::UnitDot),
}

#[cfg(not(test))]
impl CommandPass {
    fn advance(
        &mut self,
        world: &mut crate::World,
        source: super::step::StepUnit,
    ) -> std::ops::ControlFlow<Option<super::uck_kinds::ActionChange>, (Option<UnitHandle>, CommandPause)> {
        use super::cu_misc::CamouflageCommand;
        use super::step::UnitStep;
        use super::uh_body::OrderAction;
        use std::ops::ControlFlow;
        let mut step = UnitStep::resolve(world, source);
        // Take the health phase only once. If it posts a panel
        // refresh, keep the creation request for a fresh step.
        if let Some(panel) = self.health.take().and_then(|class| step.initialize_health(class)) {
            return ControlFlow::Continue((step.handle, CommandPause::Health(panel)));
        }
        let mut actor = step.handle;
        let command = match self.request.take() {
            Some(CommandChange::Health { points, .. }) => {
                return match super::eu_body::set_points_in(step.world, UnitHandle::opt_u64(actor), points) {
                    Some(panel) => ControlFlow::Continue((actor, CommandPause::Health(panel))),
                    None => ControlFlow::Break(None),
                }
            }
            Some(CommandChange::Order { id, request }) => {
                if actor.is_none() {
                    return ControlFlow::Break(None);
                }
                let linked = matches!(request, OrderAction::Linked(_));
                self.recipient = Some(ActionRecipient::Order { id, linked });
                let action = request.resolve(|| {
                    let stats = step.key.and_then(|key| step.world.units().get(key)).and_then(|u| u.unit.mStats);
                    step.world
                        .upgrade(crate::ids::StatsHandle::opt_u64(stats))
                        .map_or(0., |stats| stats.fields.mMaxVelocity)
                }) as i32;
                if linked {
                    actor = super::rec::complex_of(step.world, actor);
                }
                self.install = Some(action);
                Some(CamouflageCommand::Requested(action as u32))
            }
            Some(CommandChange::Special { unit, attack }) => {
                use crate::unit_ids::EEUnitActionID;
                // Setting the goal can re-enter the sim. Only mark the attack
                // once the new queue has been installed, before starting it.
                self.recipient = Some(ActionRecipient::Actor(unit));
                let action = if attack {
                    if let Some(u) = super::rec::unit_mut_in(step.world, unit) {
                        u.complex.mIsSpecialAttack = true;
                    }
                    EEUnitActionID::kActionAttackEnemyUnit
                } else {
                    EEUnitActionID::kActionSpecialLocation
                } as i32;
                self.install = Some(action);
                Some(CamouflageCommand::Requested(action as u32))
            }
            Some(CommandChange::Movement { unit, command }) => {
                // Location goals notify only when the class still exists.
                // Their host does that after the minimap callback.
                if !matches!(command, MovementCommand::Location(_)) {
                    self.recipient = Some(ActionRecipient::Actor(unit));
                }
                let action = command.request(&mut step);
                self.install = Some(action);
                Some(CamouflageCommand::Requested(action as u32))
            }
            Some(CommandChange::Saved { id, action }) => {
                self.recipient = Some(ActionRecipient::Saved(id));
                self.install = Some(action);
                Some(CamouflageCommand::Requested(action as u32))
            }
            Some(CommandChange::Created { class, .. }) => {
                // Resolve the unit after the health notification. Loadout
                // applies even when a dying unit refuses the idle action.
                step.initialize_loadout(class);
                self.install = Some(super::uc_create::ACTION_IDLE as i32);
                Some(CamouflageCommand::Requested(super::uc_create::ACTION_IDLE))
            }
            Some(CommandChange::Defend { part, .. }) => {
                // The selected defender starts the command, but after
                // camouflage the hit part may point at a different unit.
                self.recipient = Some(ActionRecipient::Part(part));
                let action = crate::unit_ids::EEUnitActionID::kActionUnderAttack;
                self.install = Some(action as i32);
                Some(CamouflageCommand::Requested(action as u32))
            }
            Some(CommandChange::Start { action, .. }) => {
                self.install = Some(action);
                Some(CamouflageCommand::Requested(action as u32))
            }
            Some(CommandChange::Camouflage { command, .. }) => Some(command),
            None => None,
        };
        let mut step = UnitStep::for_tick(step.world, actor);
        if let Some(command) = command {
            if let Some(action) = self.install {
                let current = CurrentCommand::ForAction.resolve(step.world, actor);
                if !accepts_action(current, action as u32) {
                    // Dying actors refuse the command but an order still notifies them.
                    return ControlFlow::Break(match self.recipient {
                        Some(ActionRecipient::Part(part)) => {
                            Some(super::uck_kinds::ActionChange::for_part(step.world, UnitHandle::opt_u64(part)))
                        }
                        Some(_) => Some(super::uck_kinds::ActionChange::for_unit(step.world, actor)),
                        None => None,
                    });
                }
            }
            if let Some(dot) = step.adjust_camouflage(command) {
                return ControlFlow::Continue((actor, CommandPause::Camouflage(dot)));
            }
        } else {
            // The minimap notification ran first. The original actor
            // still gets the command even if the live ID changed.
            step.clear_camouflage();
        }
        if let Some(action) = self.install {
            step.install_command(action);
        }
        ControlFlow::Break(self.recipient.and_then(|r| r.change(step.world)))
    }
}

#[cfg(not(test))]
impl CommandChange {
    pub(super) fn run(self, owner: &dyn crate::world::game_hooks::GameWorld, sim_world: &mut crate::World) {
        use super::step::StepUnit;
        use std::ops::ControlFlow;
        let health = match self {
            Self::Created { class, .. } => Some(class),
            _ => None,
        };
        let mut source = match self {
            Self::Order { id, .. } => StepUnit::Live(id),
            Self::Saved { id, .. } => StepUnit::SavedComplex(id),
            Self::Created { unit, .. }
            | Self::Health { unit, .. }
            | Self::Special { unit, .. }
            | Self::Movement { unit, .. }
            | Self::Defend { unit, .. }
            | Self::Start { unit, .. }
            | Self::Camouflage { unit, .. } => StepUnit::Handle(unit),
        };
        let mut pass = CommandPass { health, request: Some(self), recipient: None, install: None };
        loop {
            let result = owner.update_in(sim_world, |world| pass.advance(world, source));
            match result {
                ControlFlow::Continue((actor, pause)) => {
                    match pause {
                        CommandPause::Health(panel) => {
                            panel.deliver(sim_world);
                            if pass.request.is_none() {
                                return;
                            }
                        }
                        CommandPause::Camouflage(dot) => {
                            dot.apply(crate::app::minimap::live::Movement::Show, sim_world)
                        }
                    }
                    source = StepUnit::Handle(actor);
                }
                ControlFlow::Break(change) => {
                    if let Some(change) = change {
                        change.deliver(owner, sim_world);
                    }
                    return;
                }
            }
        }
    }
}

#[cfg(not(test))]
pub(crate) fn start_saved_action(
    owner: &dyn crate::world::game_hooks::GameWorld,
    id: u32,
    action: i32,
    sim_world: &mut crate::World,
) {
    CommandChange::Saved { id, action }.run(owner, sim_world);
}

/// `StartAction(action)`: a dying unit (not a land building) refuses any non-dying action; else the camouflage
/// and the class's action.
pub fn start_action<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    action: i64,
    sim_world: &mut crate::World,
) {
    #[cfg(test)]
    {
        let current = h.read_record(unit, CurrentCommand::ForAction, sim_world);
        if !accepts_action(current, action as u32) {
            return;
        }
        h.update_camouflage(unit, action, sim_world);
        let command = h.resolve_action(unit, action as i32, sim_world);
        h.edit_unit(unit, crate::units::uc_body::UnitEdit::Command(command), sim_world);
    }
    #[cfg(not(test))]
    CommandChange::Start { unit, action: action as i32 }.run(h.world_owner(), sim_world);
}

/// Tells the mods that the unit is about to take an action, with the one it has (0 for none).
#[cfg(not(test))]
pub(super) fn announce_action(world: &mut crate::World, unit: impl crate::ids::UnitHandleKey, action: i32) {
    if world.hears(SimEvent::UnitActionChanging) {
        let command = world.units().get_by_handle(unit).and_then(|u| u.complex.mCommand);
        let now = super::script::action_kind_in(&world.scripts, crate::ids::ActionHandle::opt_u64(command));
        let actions = [i64::from(now.unwrap_or(0)), i64::from(action)].map(ScriptValue::Whole);
        world.announce_unit(SimEvent::UnitActionChanging, unit, &actions);
    }
}

impl super::step::UnitStep<'_> {
    fn install_command(&mut self, action: i32) {
        let Some(id) = self.key else { return };
        let command = self.world.units().get(id).and_then(|u| self.world.class(u.unit.mUnitClass?)).and_then(|class| {
            crate::ids::ActionHandle::from_u64(super::script::class_action(self.world, class, action))
        });
        #[cfg(not(test))]
        announce_action(self.world, self.handle, action);
        if let Some(u) = self.world.units_mut().get_mut(id) {
            u.complex.mCommand = command;
        }
        self.world.announce_unit(SimEvent::UnitActionChanged, self.handle, &[ScriptValue::Whole(action.into())]);
    }

    fn switch_part(&mut self, part: i64, paused: bool) -> Option<bool> {
        let Some(unit) = self.key.and_then(|id| self.world.units_mut().get_mut(id)) else { return Some(false) };
        let cx = &mut unit.complex;
        if matches!(part, 2 | 0xd) && i64::from(cx.mAnimation) == part {
            return None;
        }
        cx.mAnimation = part as u32;
        if cx.mIsFoundation {
            cx.mAnimationTime = 0;
            cx.mIsAnimationPaused = paused;
        }
        Some(cx.mIsFoundation)
    }

    fn advance_animation(&mut self, frame: i32) -> bool {
        let Some(unit) = self.key.and_then(|id| self.world.units_mut().get_mut(id)) else { return false };
        unit.complex.mNextFrame = frame;
        unit.complex.mSound.is_some()
    }
}

/// A class action can start the animation while its actor is still borrowed.
/// Keep only the goal handle and look up its target after the model and audio callbacks.
#[derive(Clone, Copy)]
pub(super) enum ActionAnimation {
    Heal,
    Dying,
}

#[derive(Clone, Copy)]
pub(super) enum AfterAnimation {
    Heal(GoalId),
    Dying,
}

impl ActionAnimation {
    pub(super) fn begin(self, step: &mut super::step::UnitStep<'_>) -> Option<AfterAnimation> {
        match self {
            Self::Heal => step.begin_heal().map(AfterAnimation::Heal),
            Self::Dying => {
                super::uc_body::UnitEdit::PhysicsAction(2).apply_in(step.world, step.handle);
                let wall = super::rec::unit_and_class_in(step.world, step.handle)
                    .and_then(|(_, class)| class)
                    .is_some_and(|class| class.fields.mIsWall);
                if wall {
                    step.finish_dying();
                    None
                } else {
                    Some(AfterAnimation::Dying)
                }
            }
        }
    }

    #[cfg(not(test))]
    pub(super) fn play(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) {
        let part = match self {
            Self::Heal => 3,
            Self::Dying => 4,
        };
        AnimationChange { part, requested: -1, paused: false }.switch(
            &mut game::Game::for_owner(owner),
            unit,
            Some(self),
            sim_world,
        );
    }
}

impl super::step::UnitStep<'_> {
    fn finish_dying(&mut self) {
        super::uc_body::UnitEdit::DisableCommands.apply_in(self.world, self.handle);
        self.drop_path();
    }
}

impl AfterAnimation {
    fn finish(self, mut step: super::step::UnitStep<'_>) {
        match self {
            Self::Heal(goal) => step.install_heal_effect(goal),
            Self::Dying => step.finish_dying(),
        }
    }
}

#[derive(Clone, Copy)]
struct AnimationChange {
    part: i64,
    requested: i64,
    paused: bool,
}

impl AnimationChange {
    fn next_frame(self, frame: i64, fields: Option<&ee_data::tables::EeDataGraphicObjectFields>) -> i32 {
        let last = fields.map_or(0, |g| i64::from(g.mLastFrames[self.part as usize] as i32));
        if frame == last {
            fields.map_or(0, |g| g.mStartFrames[self.part as usize] as i32)
        } else {
            frame.wrapping_add(1) as i32
        }
    }

    /// Release the old collision model outside the world. Both the foundation
    /// shortcut and the installed-model path publish the next frame before
    /// stopping the old voice. Its release can change the frame again.
    #[cfg(not(test))]
    fn switch(
        self,
        h: &mut (impl CuHost + ?Sized),
        unit: Option<UnitHandle>,
        action: Option<ActionAnimation>,
        sim_world: &mut crate::World,
    ) {
        let Self { part, requested, paused } = self;
        use super::{cu_small::ModelChange, host_fwd::ModelSource, step::UnitStep};
        use std::ops::ControlFlow;
        enum Phase {
            Begin,
            Install(AnimationModel, i64, (crate::ids::UnitId, super::cu_small::ModelPlacement)),
            Finish(AfterAnimation),
        }
        let advance = |world: &mut crate::World, phase, after: &mut Option<AfterAnimation>| {
            let mut step = UnitStep::for_tick(world, unit);
            let (model, frame) = match phase {
                Phase::Finish(done) => {
                    done.finish(step);
                    return None;
                }
                Phase::Install(model, frame, (id, placement)) => {
                    ModelChange::Animation { frame: frame as u32, paused }.install(&mut step, id, placement);
                    (model, frame)
                }
                Phase::Begin => {
                    if let Some(action) = action {
                        *after = Some(action.begin(&mut step)?);
                    }
                    let model = AnimationModel::read(step.world, unit);
                    let frame = if requested == -1 {
                        model.fields().map_or(0, |g| i64::from(g.mStartFrames[part as usize] as i32))
                    } else {
                        requested
                    };
                    if !step.switch_part(part, paused)? {
                        if let Some(target) = ModelSource::Part(model.handle, part as usize).resolve(step.world, unit) {
                            return Some(ControlFlow::Continue((model, frame, target)));
                        }
                    }
                    (model, frame)
                }
            };
            let next = self.next_frame(frame, model.fields().as_ref());
            let has_sound = step.advance_animation(next);
            if has_sound {
                step.stop_sound(true);
            }
            Some(ControlFlow::Break((model, has_sound)))
        };
        let mut phase = Phase::Begin;
        let mut after = None;
        loop {
            let change = h.world_owner().update_in(sim_world, |world| advance(world, phase, &mut after));
            phase = match change {
                None => return,
                Some(ControlFlow::Continue((model, frame, target))) => Phase::Install(model, frame, target.replace()),
                Some(ControlFlow::Break((model, has_sound))) => {
                    animation_sound(h, unit, part, paused, model, has_sound, sim_world);
                    let Some(done) = after else { return };
                    Phase::Finish(done)
                }
            };
        }
    }
}

/// `SetAnimation(part, frame, paused)`: the animation and frame switched (not twice the same death or idle), the
/// sound stopped, the new frame's sound played.
pub fn set_animation<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    part: i64,
    frame: i64,
    paused: bool,
    sim_world: &mut crate::World,
) {
    #[cfg(test)]
    let (model, has_sound) = {
        let model = h.model(unit, sim_world);
        let frame = if frame == -1 { i64::from(h.model_start_frame(&model, part, sim_world)) } else { frame };
        let animation = h.read_record(unit, Query::Animation, sim_world);
        if matches!(part, 2 | 0xd) && part == animation {
            return;
        }
        h.write_record(unit, Change::Field(Field::Animation(part as u32)), sim_world);
        let foundation = h.read_record(unit, Query::Foundation, sim_world) != 0;
        if foundation {
            h.write_record(unit, Change::Field(Field::ClearAnimationTime), sim_world);
            h.write_record(unit, Change::Field(Field::PauseAnimation(paused)), sim_world);
        } else {
            h.set_part_model(unit, (model.handle, part), frame as u32, paused, sim_world);
        }
        let next = if frame == i64::from(h.model_last_frame(&model, part, sim_world)) {
            i64::from(h.model_start_frame(&model, part, sim_world))
        } else {
            frame.wrapping_add(1)
        };
        h.edit_unit(unit, crate::units::uc_body::UnitEdit::NextFrame(next as i32), sim_world);
        (model, h.read_record(unit, Query::Sound, sim_world) != 0)
    };
    #[cfg(test)]
    animation_sound(h, unit, part, paused, model, has_sound, sim_world);
    #[cfg(not(test))]
    AnimationChange { part, requested: frame, paused }.switch(h, unit, None, sim_world);
}

fn animation_sound(
    h: &mut (impl CuHost + ?Sized),
    unit: Option<UnitHandle>,
    part: i64,
    paused: bool,
    model: AnimationModel,
    has_sound: bool,
    sim_world: &mut crate::World,
) {
    if has_sound {
        #[cfg(test)]
        h.stop_sound(unit, true, sim_world);
        h.release_sound(unit, sim_world);
    }
    if paused {
        return;
    }
    let current = h.model_frame(unit, sim_world);
    let sound = if current == h.model_sound1_frame(&model, part, sim_world) {
        h.model_sound1(&model, part, sim_world)
    } else if current == h.model_sound2_frame(&model, part, sim_world) {
        h.model_sound2(&model, part, sim_world)
    } else {
        return;
    };
    if sound == 0 {
        return;
    }
    #[cfg(not(test))]
    super::audio::VoiceChange::Frame(sound).apply(h.world_owner(), UnitHandle::opt_u64(unit), sim_world);
    #[cfg(test)]
    {
        let mut f = [0.0; 4];
        h.sound_parameters(unit, sound, &mut f, sim_world);
        h.play_frame_sound(unit, sound, &mut f, sim_world);
    }
    #[cfg(test)]
    if h.read_record(unit, Query::Sound, sim_world) != 0 {
        h.dereference_sound(unit, sim_world);
    }
}

/// Snapshot balances before the technology callback. The refund amount
/// is the change to resource caps, added to the totals live after the call.
#[derive(Default)]
struct Balances {
    totals: [i32; 5],
    resources: [i32; 5],
}
#[derive(Clone, Copy)]
struct RefundBalances(Option<PlayerHandle>);
impl RecordQuery for RefundBalances {
    type Value = Balances;
    fn resolve(self, w: &crate::World, _: Option<UnitHandle>) -> Balances {
        super::player::with_player_in(w, super::player::PlayerLookup::SlotOf(self.0), |p| Balances {
            totals: p.saved.mInsuranceRefunds,
            resources: std::array::from_fn(|i| p.saved.mResourceCaps[i + 2]),
        })
        .unwrap_or_default()
    }
    #[cfg(test)]
    fn recorded(self, _: Option<u64>, mut read: impl FnMut(super::cu_records::Trace, u64, i64) -> i64) -> Balances {
        use super::cu_records::Trace;
        Balances {
            totals: std::array::from_fn(|i| read(Trace::RefundTotal, PlayerHandle::opt_u64(self.0), i as i64) as i32),
            resources: std::array::from_fn(|i| {
                read(Trace::Resource, PlayerHandle::opt_u64(self.0), i as i64 + 2) as i32
            }),
        }
    }
}
impl Balances {
    fn resource_gain(&self, i: usize, current: i32) -> i32 {
        current.wrapping_sub(self.resources[i])
    }
    fn credit(&self, w: &mut crate::World, player: Option<PlayerHandle>) {
        super::player::with_player_mut_in(w, super::player::PlayerLookup::SlotOf(player), |p| {
            for (i, total) in p.saved.mInsuranceRefunds.iter_mut().enumerate() {
                *total = total.wrapping_add(self.resource_gain(i, p.saved.mResourceCaps[i + 2]));
            }
        });
    }
}
/// Stop at the next notice. Its audio and chat can reenter and change the
/// totals for the remaining resources.
#[derive(Clone, Copy)]
struct NextNotice {
    player: Option<PlayerHandle>,
    before: [i32; 5],
    start: usize,
}
impl NextNotice {
    fn find(self, mut current: impl FnMut(usize) -> i32) -> Option<(usize, i32)> {
        (self.start..5).find_map(|i| {
            let value = current(i);
            let previous = self.before[i];
            if value == previous {
                return None;
            }
            if value < 20 {
                return Some((i, value));
            }
            REFUND_THRESHOLDS.into_iter().rev().find(|&t| previous < t && t <= value).map(|t| (i, t))
        })
    }
}
/// The colour belongs to the player whose refund triggered this notice.
/// Re-read it for each notice, then release the world before posting chat.
#[cfg_attr(test, derive(Debug, PartialEq))]
struct RefundNotice {
    index: usize,
    shown: i32,
    colour: Option<[f32; 3]>,
    #[cfg(not(test))]
    sounds: std::sync::Arc<super::audio::Sounds>,
}

#[cfg(not(test))]
impl RefundNotice {
    fn deliver(self, owner: &dyn crate::world::game_hooks::GameWorld, sim_world: &mut crate::World) {
        if let Some(colour) = self.colour {
            crate::world::outputs::MediaRequest::insurance(colour, self.index as i64 + 2, self.shown)
                .submit(owner, sim_world);
        }
        let catalog = &self.sounds;
        let sound = catalog.handle(crate::game_ids::EESoundID::kSoundInsuranceCollected as u32);
        if sound != 0 {
            let volume = catalog.volume(sound as u64);
            catalog.one_shot(owner, sound, [volume, 0., 1.], sim_world);
        }
    }
}

impl RecordQuery for NextNotice {
    type Value = Option<RefundNotice>;
    fn resolve(self, w: &crate::World, _: Option<UnitHandle>) -> Self::Value {
        let totals = super::player::with_player_in(w, super::player::PlayerLookup::SlotOf(self.player), |p| {
            p.saved.mInsuranceRefunds
        })
        .unwrap_or_default();
        let (index, shown) = self.find(|i| totals[i])?;
        let colour = w.player_by_handle(self.player).map(|p| crate::world::PlayerView::from_player(p).color());
        Some(RefundNotice {
            index,
            shown,
            colour,
            #[cfg(not(test))]
            sounds: w.shared.sounds.clone(),
        })
    }
    #[cfg(test)]
    fn recorded(self, _: Option<u64>, mut read: impl FnMut(super::cu_records::Trace, u64, i64) -> i64) -> Self::Value {
        let (index, shown) = self.find(|i| {
            read(super::cu_records::Trace::RefundTotal, PlayerHandle::opt_u64(self.player), i as i64) as i32
        })?;
        Some(RefundNotice { index, shown, colour: None })
    }
}

#[derive(Clone, Copy)]
struct InsuranceQuote;
impl RecordQuery for InsuranceQuote {
    type Value = Option<(Option<PlayerHandle>, u64, Balances)>;
    fn resolve(self, world: &crate::World, handle: Option<UnitHandle>) -> Self::Value {
        use super::player::PlayerQuery;
        let (unit, class) = super::rec::unit_and_class_in(world, handle)?;
        let player = super::rec::player_handle_in(world, unit.rts.mPlayer);
        let node = crate::tech::nodes::PlayerTechnology(class?.fields.mTechnology as i32)
            .read(world, PlayerHandle::from_u64(player))?;
        Some((
            PlayerHandle::from_u64(player),
            node.to_raw(),
            RefundBalances(PlayerHandle::from_u64(player)).resolve(world, handle),
        ))
    }
    #[cfg(test)]
    fn recorded(
        self,
        peer: Option<u64>,
        mut read: impl FnMut(super::cu_records::Trace, u64, i64) -> i64,
    ) -> Self::Value {
        use super::cu_records::Trace;
        let player = PlayerHandle::from_u64(read(Trace::UnitPlayer, 0, 0) as u64);
        let node = read(Trace::ClassTechNode, PlayerHandle::opt_u64(player), 0) as u64;
        (node != 0).then(|| (player, node, RefundBalances(player).recorded(peer, read)))
    }
}

#[cfg(not(test))]
fn pay_insurance_in(
    world: &mut crate::World,
    unit: Option<UnitHandle>,
    fraction: f32,
) -> Option<(super::uu_cases::Attachment, NextNotice)> {
    let (player, node, before) = InsuranceQuote.resolve(world, unit)?;
    refund_order(world, unit, node, fraction);
    before.credit(world, player);
    let owner =
        crate::units::rec::player_handle_in(world, world.units().get_by_handle(unit).and_then(|u| u.rts.mPlayer));
    let current = crate::world::WorldView::from_world(world).and_then(|w| w.current_player()).map_or(0, |p| p.handle());
    (owner == current).then(|| {
        (
            super::uu_cases::Attachment::capture(world, UnitHandle::opt_u64(unit)),
            NextNotice { player: PlayerHandle::from_u64(owner), before: before.totals, start: 0 },
        )
    })
}

#[cfg(test)]
fn pay_insurance<H: CuHost + ?Sized>(h: &mut H, unit: Option<UnitHandle>, fraction: f32, sim_world: &mut crate::World) {
    let Some((player, node, before)) = h.read_record(unit, InsuranceQuote, sim_world) else { return };
    h.refund_technology(unit, node, fraction, sim_world);
    for i in 0..5 {
        use super::cu_records::Trace;
        let total =
            h.record(Trace::RefundTotal, None, PlayerHandle::opt_u64(player), i as i64, 0, &mut [0.; 4], sim_world)
                as i32;
        let cap =
            h.record(Trace::Resource, None, PlayerHandle::opt_u64(player), i as i64 + 2, 0, &mut [0.; 4], sim_world)
                as i32;
        h.record(
            Trace::SetRefundTotal,
            None,
            PlayerHandle::opt_u64(player),
            i as i64,
            i64::from(total.wrapping_add(before.resource_gain(i, cap))),
            &mut [0.; 4],
            sim_world,
        );
    }
    let Some(player) = h.show_local_refund(unit, sim_world) else {
        return;
    };
    let mut next = NextNotice { player: PlayerHandle::from_u64(player), before: before.totals, start: 0 };
    while let Some(notice) = h.read_record(None, next, sim_world) {
        next.start = notice.index + 1;
        h.insurance_notice(
            unit,
            PlayerHandle::from_u64(player),
            notice.index as i64 + 2,
            i64::from(notice.shown),
            sim_world,
        );
    }
}

/// Resolve the source once and keep tile and unit order. Adding contacts
/// only retains arena entries and prepends links. Neither can run a callback.
pub(super) fn find_contacts_in(world: &mut crate::World, unit: Option<UnitHandle>) {
    use super::rec;
    let Some(actor) = rec::unit_in(world, unit) else { return };
    let x = actor.physical_model.location.m[0][3];
    let y = actor.physical_model.location.m[1][3];
    let size = FloatField::InnerSphere.resolve(world, unit);
    let mut radius = if size >= MINIMUM_FOOTPRINT { size + size } else { size };
    radius = (f64::from(radius) * 0.5) as f32;
    if f64::from(radius) < 0.5 {
        radius = 0.5;
    }
    let source = Layer::read(world, unit, None);
    for tx in floor(x - radius)..=floor(x + radius) {
        for ty in floor(y - radius)..=floor(y + radius) {
            let Some(tile) = world.map().and_then(|m| m.tile(i64::from(tx as u32), i64::from(ty as u32))) else {
                continue;
            };
            for handle in tile.unit_snapshot() {
                let other = rec::complex_of(world, UnitHandle::from_u64(handle));
                if other.is_none() || other == unit {
                    continue;
                }
                let Some(peer) = rec::unit_in(world, other) else { continue };
                if peer.complex.mIsCollidable == 0
                    || peer.unit.mHitPoints <= 0
                    || (peer.rts.mObjectKind.mValue == super::kinds::EE_OBJECT_COMPLEX_UNIT
                        && peer.complex.mIsFoundation)
                {
                    continue;
                }
                let class = rec::unit_class_handle_in(world, other);
                if source.overlaps(Layer::read(world, unit, class)) {
                    super::cu_cargo::add_contact_in(world, unit, other);
                    super::cu_cargo::add_contact_in(world, other, unit);
                }
            }
        }
    }
}

struct Layer {
    flies: bool,
    air: bool,
    domains: i64,
    category: i64,
}
impl Layer {
    fn read(world: &crate::World, unit: Option<UnitHandle>, selected: Option<UnitClassHandle>) -> Self {
        // A missing peer class falls back to the source, as in SelectedClass.
        let read = |field| Query::SelectedClass(selected, field).get(world, unit);
        let category = read(ClassField::Category);
        let domains = read(ClassField::Domains);
        Self {
            flies: super::cls_dispatch::flies_over(category as usize, domains as u8),
            air: read(ClassField::AirCategory) != 0,
            domains,
            category,
        }
    }
    fn overlaps(&self, peer: Self) -> bool {
        self.flies == peer.flies
            && self.air == peer.air
            && (self.domains ^ peer.domains) & 0xc == 0
            && !(self.domains & MOVEMENT_SPACE != 0
                && (self.category == CATEGORY_PLANET_SPACESHIP || peer.category == CATEGORY_PLANET_SPACESHIP))
    }
}

#[cfg(test)]
pub fn find_contacts<H: CuHost + ?Sized>(h: &mut H, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
    h.record(crate::units::cu_records::Trace::FindContacts, unit, 0, 0, 0, &mut [0.; 4], sim_world);
}

#[cfg(not(test))]
pub mod game {
    use super::*;

    /// Complex unit operations always run against the initiating session.
    pub struct Game<'a> {
        owner: &'a dyn crate::world::game_hooks::GameWorld,
    }

    impl<'a> Game<'a> {
        pub fn for_owner(owner: &'a dyn crate::world::game_hooks::GameWorld) -> Self {
            Self { owner }
        }
    }

    impl crate::units::cu_cargo::CuCargoHost for Game<'_> {
        fn find_placement(
            &mut self,
            p: &crate::units::cu_cargo::Placement,
            m: &mut [[f32; 4]; 4],
            sim_world: &crate::World,
        ) -> bool {
            p.find(self.world_owner(), m, sim_world)
        }
    }

    impl CuHost for Game<'_> {
        fn world_owner(&self) -> &dyn crate::world::game_hooks::GameWorld {
            self.owner
        }

        fn pm_set_location(
            &mut self,
            unit: Option<UnitHandle>,
            m: &[[f32; 4]; 4],
            sim_world: &mut crate::World,
        ) -> bool {
            crate::units::uc_body::EditTarget::Direct(UnitHandle::opt_u64(unit))
                .set_transform_in(self.world_owner(), *m, sim_world)
                .is_some()
        }

        fn set_unit_transformation(
            &mut self,
            _unit: Option<UnitHandle>,
            target: Option<UnitHandle>,
            m: &[[f32; 4]; 4],
            sim_world: &mut crate::World,
        ) {
            crate::units::u12a_small::set_transformation(self, UnitHandle::opt_u64(target), m, true, sim_world);
        }

        fn ballistic_pitch(&mut self, unit: Option<UnitHandle>, to: [f32; 3], sim_world: &crate::World) -> bool {
            let (from, stats) = crate::units::rec::with_unit_in(
                self.world_owner(),
                unit,
                |u| {
                    let m = &u.physical_model.location.m;
                    ([m[0][3], m[1][3], m[2][3]], crate::ids::StatsHandle::opt_u64(u.unit.mStats))
                },
                sim_world,
            )
            .unwrap_or_default();
            crate::units::uu_fill::ballistic_pitch(
                &mut crate::units::uu_line::game::Game::for_owner(self.world_owner()),
                UnitHandle::opt_u64(unit),
                stats,
                from,
                to,
                sim_world,
            )
            .0
        }

        fn line_blocked(&mut self, unit: Option<UnitHandle>, x: i64, y: i64, sim_world: &crate::World) -> bool {
            use crate::units::uu_adapt::{line_blocked_in, LineOrigin};
            line_blocked_in(
                self.world_owner(),
                LineOrigin::Unit(UnitHandle::opt_u64(unit)),
                [x as i32, y as i32],
                sim_world,
            )
        }

        fn unload_cargo_at(
            &mut self,
            unit: Option<UnitHandle>,
            index: i64,
            location: &[[f32; 4]; 4],
            sim_world: &mut crate::World,
        ) -> Option<UnitHandle> {
            crate::units::cu_cargo::unload_cargo_at(self, unit, index as u32 as i64, location, sim_world)
        }

        fn line_from_blocked(&mut self, units: [Option<UnitHandle>; 2], sim_world: &crate::World) -> bool {
            crate::units::uu_line::line_blocked_for(
                self.world_owner(),
                UnitHandle::opt_u64(units[1]),
                UnitHandle::opt_u64(units[0]),
                sim_world,
            )
        }
    }

    /// Safe typed `UnloadCargoAt(index, location)` entry point.
    pub fn unload_cargo_at_matrix(
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: Option<UnitHandle>,
        index: i64,
        location: &[[f32; 4]; 4],
        sim_world: &mut crate::World,
    ) -> Option<UnitHandle> {
        crate::units::cu_cargo::unload_cargo_at(&mut Game { owner }, unit, index as u32 as i64, location, sim_world)
    }

    /// Safe typed `UnloadCargoByID(id, location)` entry point.
    pub fn unload_cargo_by_id_matrix(
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: Option<UnitHandle>,
        id: i64,
        location: &[[f32; 4]; 4],
        sim_world: &mut crate::World,
    ) -> Option<UnitHandle> {
        crate::units::cu_world::unload_cargo_by_id(&mut Game { owner }, unit, id, location, sim_world)
    }

    /// Removing the built flag does not update sight, load buttons or send local input.
    pub fn clear_built(
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) {
        Completion { part: unit, phase: PartPhase::Clear, update_sight: false, load_buttons: false }
            .run(owner, None, sim_world);
    }

    /// The creation or launch visual can replace the complex link. Resolve
    /// that link when starting completion, then follow the built parts list.
    pub(crate) fn complete_spawned(
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) {
        Completion { part: unit, phase: PartPhase::ResolveComplex, update_sight: false, load_buttons: true }
            .run(owner, None, sim_world);
    }

    pub(crate) fn complete_building(
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: Option<UnitHandle>,
        update_sight: bool,
        load_buttons: bool,
        sim_world: &mut crate::World,
    ) {
        Completion { part: unit, phase: PartPhase::Inspect, update_sight, load_buttons }.run(owner, None, sim_world);
    }

    /// Research may change the unit. Check media and start the completed
    /// parts walk against the live building after research has returned.
    pub(in crate::units) fn complete_researched(
        owner: &dyn crate::world::game_hooks::GameWorld,
        site: (Option<PlayerHandle>, Option<UnitHandle>),
        target_type: i32,
        sim_world: &mut crate::World,
    ) {
        let (player, building) = site;
        Completion { part: building, phase: PartPhase::Inspect, update_sight: true, load_buttons: true }.run(
            owner,
            Some((player, target_type)),
            sim_world,
        );
    }

    pub fn set_built(
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: Option<UnitHandle>,
        built: bool,
        update_sight: bool,
        load_buttons: bool,
        sim_world: &mut crate::World,
    ) {
        if built {
            complete_building(owner, unit, update_sight, load_buttons, sim_world);
        } else {
            clear_built(owner, unit, sim_world);
        }
    }
}

#[cfg(test)]
#[path = "cu_recorder.rs"]
mod recorder;

#[cfg(test)]
#[path = "cu_body_tests.rs"]
mod tests;

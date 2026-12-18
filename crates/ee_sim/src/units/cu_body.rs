//! `EEComplexUnit`'s bodies over its C++ members (the units' lane, round 6; were EEComplexUnit.cpp): `Kill`,
//! `Invalidate`, `StartProduction`, `SetBuilt`, `SetAnimation`, `PayInsurance`, `FindContacts`, `StartAction`. Every
//! service call runs in the original order. Record reads and changes release the world before any callback.

// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]
#[cfg(not(test))]
use super::cu_world::{ReleasePause, UnitRelease};
use super::tech_cases::{Front, ProductionFront, ProductionTime};
use crate::units::cu_records::{Change, ClassField, DeathSwap, Field, FloatField, Link, Query, RecordQuery};

/// `kUnitTypePathPoint`, `kUnitTypeFarm`, `kUnitTypeCitizen`, `kUnitTypeFemaleCitizen`, the granaries
const UNIT_TYPE_PATH_POINT: i64 = 0xdf;
const UNIT_TYPE_FARM: i64 = 0x2a;
const UNIT_TYPE_CITIZEN: i64 = 0x20;

const UNIT_TYPE_FEMALE_CITIZEN: i64 = 0x1e0;
const UNIT_TYPE_GRANARY: i64 = 0x34;
const UNIT_TYPE_GRANARY_IMPROVED: i64 = 0x2ba;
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
    pub(super) graphics: std::sync::Arc<crate::geom::graphic_store::GraphicLibrary>,
}

impl AnimationModel {
    pub(super) fn read(world: &crate::World, handle: u64) -> Self {
        let graphic = world.units().get_by_handle(handle).map_or(0, |unit| {
            let class = unit.unit.mUnitClass.and_then(|id| world.class(id));
            super::uu_body::linked_graphic(world, unit, class).raw() as u64
        });
        Self {
            handle: graphic,
            #[cfg(not(test))]
            graphics: world.shared.graphics.clone(),
        }
    }
}

#[cfg(not(test))]
impl AnimationModel {
    pub(super) fn fields(&self) -> Option<ee_data::tables::EeDataGraphicObjectFields> {
        if self.handle == 0 {
            return None;
        }
        self.graphics.fields(self.handle)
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
    fn research_node(&mut self, unit: u64, technology: i64) -> u64;
    #[cfg(test)]
    fn current_node(&mut self, unit: u64) -> u64;
    #[cfg(test)]
    fn unload_research_media(&mut self, unit: u64);
    #[cfg(test)]
    fn node_unit_class(&mut self, unit: u64, node: u64) -> i64;
    #[cfg(test)]
    fn set_node_allowed(&mut self, unit: u64, node: u64, allowed: bool);
    #[cfg(test)]
    fn unit_upgrade(&mut self, unit: u64, target: u64) -> u64;
    #[cfg(test)]
    fn upgrade_area_template(&mut self, unit: u64, player: u64, index: usize) -> Option<AreaTemplate>;
    #[cfg(test)]
    fn keep_strongest(&mut self, unit: u64);
    #[cfg(test)]
    fn release_container(&mut self, unit: u64);
    #[cfg(test)]
    fn held_clear_holder(&mut self, unit: u64, index: i64);
    #[cfg(test)]
    fn held_dereference(&mut self, unit: u64, index: i64);
    #[cfg(test)]
    fn build_target_dereference(&mut self, unit: u64, index: i64);
    #[cfg(test)]
    fn build_queue(&mut self, unit: u64, step: crate::units::cu_world::BuildQueueStep) -> Option<u64>;
    #[cfg(test)]
    fn citizen_front_dereference(&mut self, unit: u64, target: u64);
    #[cfg(test)]
    fn cargo_dereference_at(&mut self, unit: u64, index: i64);
    #[cfg(test)]
    fn first_queue_len(&mut self, unit: u64) -> usize;
    #[cfg(test)]
    fn queue_front_goal(&mut self, unit: u64, queue: usize) -> u64;
    #[cfg(test)]
    fn queue_goal_count(&mut self, unit: u64, queue: usize) -> usize;
    #[cfg(test)]
    fn unit_goal_count(&mut self, other: u64, queue: usize) -> usize;
    #[cfg(test)]
    fn queue_goal_at(&mut self, unit: u64, slot: (usize, usize)) -> u64;
    #[cfg(test)]
    fn unit_goal_at(&mut self, other: u64, slot: (usize, usize)) -> u64;
    #[cfg(test)]
    fn goal_changed(&mut self, unit: u64, goal: u64, slot: (usize, usize)) -> bool;
    #[cfg(test)]
    fn stats_area_template(&mut self, unit: u64, index: usize) -> Option<AreaTemplate>;
    #[cfg(test)]
    fn model_start_frame(&mut self, graphic: &AnimationModel, part: i64) -> i32;
    #[cfg(test)]
    fn model_last_frame(&mut self, graphic: &AnimationModel, part: i64) -> i32;
    fn model_sound1_frame(&mut self, graphic: &AnimationModel, part: i64) -> u32;
    fn model_sound2_frame(&mut self, graphic: &AnimationModel, part: i64) -> u32;
    fn graphic_start_frame(&mut self, graphic: &AnimationModel, part: i64) -> u32;
    fn graphic_frame_count(&mut self, graphic: &AnimationModel, part: i64) -> u32;
    fn graphic_last_frame(&mut self, graphic: &AnimationModel, part: i64) -> u32;
    #[cfg(test)]
    fn replace_cargo_with_this(&mut self, unit: u64, replacement: (u64, u64));
    fn unit_start_action(&mut self, other: u64, action: i64);
    #[cfg(test)]
    fn cargo_added(&mut self, unit: u64, cargo: u64, flag: bool);
    #[cfg(test)]
    fn cargo_removed(&mut self, unit: u64, cargo: u64);
    #[cfg(test)]
    fn cargo_unloaded(&mut self, unit: u64, cargo: u64);
    #[cfg(test)]
    fn can_stand_on(&mut self, unit: u64, tile: (i64, i64)) -> bool;
    #[cfg(test)]
    fn move_to_tile(&mut self, unit: u64, tile: (i32, i32));
    #[cfg(test)]
    fn move_to_update(&mut self, unit: u64, update: bool, tile: (i32, i32));
    fn move_to_location(&mut self, unit: u64, update: bool, point: [f32; 2]);

    #[cfg(test)]
    fn unit_tile(&mut self, unit: u64) -> u64;
    #[cfg(test)]
    fn goal_queue_count(&mut self, unit: u64) -> usize;
    #[cfg(test)]
    fn hold_peer(&mut self, unit: u64, other: u64);
    fn try_spawn_on_death(&mut self, unit: u64);
    fn start_action(&mut self, unit: u64, action: i64);
    fn play_effect(&mut self, unit: u64, technology: i64);
    fn clear_goals(&mut self, unit: u64);
    fn update_jit(&mut self, unit: u64);
    #[cfg(test)]
    fn kill_cargo(&mut self, unit: u64);
    fn cancel_queued_production(&mut self, unit: u64);
    #[cfg(test)]
    fn release_fire_effect(&mut self, unit: u64);
    #[cfg(test)]
    fn release_conversion_effect(&mut self, unit: u64);
    #[cfg(test)]
    fn update_camouflage(&mut self, unit: u64, action: i64);
    #[cfg(test)]
    fn update_camouflage_command(&mut self, unit: u64);
    fn relink_inactive_part(&mut self, unit: u64, part: u64);
    fn add_build_target_unit(&mut self, unit: u64, target: u64);
    fn release_cargo(&mut self, unit: u64, cargo: u64);
    #[cfg(test)]
    fn take_off_map(&mut self, unit: u64, other: u64);
    fn set_animation_state(&mut self, unit: u64, animation: i64);
    #[cfg(test)]
    fn update_water_state_off(&mut self, unit: u64);
    fn clear_gathered_resource(&mut self, unit: u64);
    fn clear_goal_queue(&mut self, unit: u64, index: usize);
    #[cfg(test)]
    fn pay_insurance(&mut self, unit: u64, amount: f32);
    #[cfg(test)]
    fn copy_animation(&mut self, unit: u64, other: u64);
    #[cfg(test)]
    fn clear_holder(&mut self, unit: u64);
    fn set_owner(&mut self, unit: u64, owner: u64);
    #[cfg(test)]
    fn release_heal_effect(&mut self, unit: u64);
    fn release_sound(&mut self, unit: u64);
    fn copy_sound(&mut self, unit: u64, other: u64);
    #[cfg(test)]
    fn set_animation_frame(&mut self, unit: u64, frame: i64);
    #[cfg(test)]
    fn copy_animation_frame(&mut self, unit: u64, other: u64);
    #[cfg(test)]
    fn patrol_remove(&mut self, unit: u64, group: u64);
    #[cfg(test)]
    fn patrol_dereference(&mut self, unit: u64, group: u64);

    fn atc_remove_airport(&mut self, unit: u64, traffic_type: i64);
    #[cfg(test)]
    fn atc_remove_cargo(&mut self, unit: u64, traffic_type: i64);
    #[cfg(test)]
    fn atc_add_airport(&mut self, unit: u64, traffic_type: i64);
    fn atc_clear_airport_queue(&mut self, unit: u64, queue: i64);
    fn approach_attach(&mut self, unit: u64);
    fn model_frame(&mut self, unit: u64) -> u32;
    #[cfg(test)]
    fn unit_player(&mut self, unit: u64) -> u64;
    #[cfg(test)]
    fn goal_kind_of(&mut self, unit: u64, goal: u64) -> u8;
    #[cfg(test)]
    fn in_reach(&mut self, unit: u64, target: u64) -> bool;
    #[cfg(test)]
    fn cloaked_enemy(&mut self, unit: u64) -> bool;
    #[cfg(test)]
    fn not_current_player(&mut self, unit: u64) -> bool;
    #[cfg(test)]
    fn current_player_handle(&mut self, unit: u64) -> u64;
    #[cfg(test)]
    fn drop_path(&mut self, unit: u64);
    #[cfg(test)]
    fn drop_finished_goals(&mut self, unit: u64);
    fn is_air_base(&mut self, unit: u64) -> bool;
    #[cfg(test)]
    fn game_time(&mut self, unit: u64) -> u32;
    #[cfg(test)]
    fn unit_goal_queue_count(&mut self, unit: u64, other: u64) -> usize;
    fn queued_goal(&mut self, unit: u64, index: i64) -> u64;
    fn refresh_goals(&mut self, unit: u64);
}

#[derive(Clone, Copy)]
pub enum DeathCount {
    Unit { special: bool },
    Cargo { dead: u64, special: bool },
    Garrison { dead: u64 },
}

impl DeathCount {
    pub(super) fn apply(self, world: &mut crate::World, unit: u64) {
        use super::player_stats::series;
        use super::player_units::Roster;
        let dead = self.target(unit);
        if let Some(index) = self.loss(|q| q.get(world, dead)) {
            series(Roster::OwnerOf(dead), index).raise_in(world, 1);
        }
        let index = super::player_rest::death_series(world, dead);
        if index != 0 {
            // Garrison losses belong to the building even when the passenger had another owner.
            let credited = if matches!(self, Self::Cargo { .. }) { dead } else { unit };
            series(Roster::OwnerOf(credited), index).lower_in(world, 1);
        }
    }

    fn dying_unit(killed: bool, state: Option<i32>) -> Option<Self> {
        let state = state?;
        let special = (5..=8).contains(&state);
        (state != 1 && (killed || special)).then_some(Self::Unit { special })
    }

    pub(super) fn target(self, unit: u64) -> u64 {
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
    fn edit_unit(&mut self, unit: u64, edit: crate::units::uc_body::UnitEdit);
    #[cfg(test)]
    fn resolve_action(&mut self, unit: u64, action: i32) -> Option<crate::ids::ActionHandle>;
    #[cfg(test)]
    fn set_land_planet(&mut self, unit: u64);
    #[cfg(test)]
    fn refund_technology(&mut self, unit: u64, node: u64, fraction: f32);
    fn player_update_selection(&mut self, part: u64, player: i64);
    fn player_clear_selected_viewed(&mut self, part: u64, player: i64);
    #[cfg(test)]
    fn capture_in_reach(&mut self, unit: u64, target: u64, result: (bool, i64));
    #[cfg(test)]
    fn capture_can_reach(&mut self, unit: u64, target: u64, result: bool);
    fn kill_part(&mut self, part: u64, killed: bool);
    fn kill_unit(&mut self, other: u64);
    fn unit_kill(&mut self, unit: u64, flags: i64);
    fn unit_remove(&mut self, unit: u64);
    #[cfg(test)]
    fn remove_cloak_effect(&mut self, unit: u64);
    fn random_point_ahead(&mut self, unit: u64, point: &mut [f32; 4]) -> bool;
    #[cfg(test)]
    fn part_set_away(&mut self, part: u64);
    fn in_reach_of(&mut self, unit: u64, other: u64) -> bool;
    #[cfg(test)]
    fn unit_container_dereference(&mut self, other: u64);
    #[cfg(test)]
    fn holder_release(&mut self, unit: u64);
    #[cfg(test)]
    fn unit_init(&mut self, unit: u64, identity: (u64, i64));
    #[cfg(test)]
    fn sound_parameters(&mut self, unit: u64, sound: u64, parameters: &mut [f32; 4]);
    #[cfg(test)]
    fn swim_animation(&mut self, unit: u64) -> Option<(bool, i64)>;
    #[cfg(test)]
    fn fanaticism_period(&mut self) -> i32;
    #[cfg(test)]
    fn fanaticism_param(&mut self, index: i64) -> f32;

    fn reference_other(&mut self, unit: u64, other: u64);
    #[cfg(test)]
    fn clear_references(&mut self, unit: u64);
    #[cfg(test)]
    fn reset_complex(&mut self, unit: u64);
    #[cfg(test)]
    fn free_node(&mut self, unit: u64);
    #[cfg(test)]
    fn reset_rts(&mut self, unit: u64);
    #[cfg(test)]
    fn generated_count(&mut self, unit: u64) -> usize;
    #[cfg(test)]
    fn reset_unit(&mut self, unit: u64);
    fn action_changed(&mut self, unit: u64);
    fn unit_action_changed(&mut self, unit: u64, other: u64);
    #[cfg(test)]
    fn unit_copy_from(&mut self, unit: u64, other: u64);

    fn unit_taken(&mut self, unit: u64, suppress: bool);
    fn update_free_unit_power(&mut self, unit: u64, player: u64);
    #[cfg(test)]
    fn can_produce(&mut self, unit: u64, technology: i64) -> bool;
    #[cfg(test)]
    fn pay(&mut self, unit: u64, node: u64);
    #[cfg(test)]
    fn can_afford(&mut self, unit: u64, node: u64) -> bool;
    #[cfg(test)]
    fn hero_count(&mut self, unit: u64) -> i32;
    fn deselect(&mut self, unit: u64, part: u64);
    fn is_land_building(&mut self, unit: u64) -> bool;
    #[cfg(test)]
    fn transport_has_room(&mut self, unit: u64, check: crate::units::cu_cargo::RoomCheck) -> bool;
    #[cfg(test)]
    fn show_local_refund(&mut self, unit: u64) -> Option<u64>;
    #[cfg(test)]
    fn reference_unit(&mut self, unit: u64);
    fn sight_on_here(&mut self, unit: u64);
    #[cfg(test)]
    fn record_death(&mut self, unit: u64, count: DeathCount);
    fn dereference(&mut self, unit: u64, other: u64);
    #[cfg(test)]
    fn unit_free_node(&mut self, unit: u64);
    fn floor_coordinate(&mut self, unit: u64, value: f32) -> i32;
    fn float_to_long(&mut self, unit: u64, value: f32) -> i32;
}

pub trait UnitActions {
    fn set_scaled_model(&mut self, unit: u64, model: u64);
    #[cfg(test)]
    fn dereference_sound(&mut self, unit: u64);
    #[cfg(test)]
    fn reference_sound(&mut self, unit: u64);
    #[cfg(test)]
    fn stop_sound(&mut self, unit: u64, unless_looping: bool);
    #[cfg(test)]
    fn play_frame_sound(&mut self, unit: u64, sound: u64, parameters: &mut [f32; 4]);
    #[cfg(test)]
    fn clear_model(&mut self, unit: u64);
    #[cfg(test)]
    fn area_effect_radius(&mut self, unit: u64, index: usize) -> f32;
    #[cfg(test)]
    fn take_over_load(&mut self, unit: u64, other: u64);
    fn try_create_remains(&mut self, unit: u64);
    fn ignore_target(&mut self, unit: u64, target: u64);
    fn target_ignored(&mut self, unit: u64, target: u64, check_location: bool) -> bool;
    fn can_get_to(&mut self, unit: u64, tile: (i64, i64)) -> bool;
    #[cfg(test)]
    fn continent_id(&mut self, x: i64, y: i64) -> u16;
    /// None if no resource was held. Otherwise return the waiting worker, or zero.
    #[cfg(test)]
    fn release_gatherer(&mut self, unit: u64) -> Option<u64>;
    fn append_goal_copy(&mut self, unit: u64, entry: crate::units::goals::QueueEntry);
    fn queue_goal(&mut self, unit: u64, entry: (u64, i64));
    fn set_goal(&mut self, unit: u64, goal: u64, options: (bool, i64));
    fn flee_goal(&mut self, unit: u64, point: &mut [f32; 4]);
    #[cfg(test)]
    fn new_location_goal(&mut self, point: [f32; 2]) -> u64;
    #[cfg(test)]
    fn goal_replace(&mut self, unit: u64, goal: u64, replacement: (u64, u64));
    #[cfg(test)]
    fn show_on_minimap(&mut self, unit: u64);
    #[cfg(test)]
    fn start_gathering(&mut self, unit: u64, resource: u64);
    fn unload_buttons(&mut self, unit: u64);
    fn load_buttons(&mut self, unit: u64);
    fn set_animation_model(&mut self, unit: u64, frame: u32);
    #[cfg(test)]
    fn set_part_model(&mut self, unit: u64, graphic_part: (u64, i64), frame: u32, paused: bool);
    fn model_sound1(&mut self, graphic: &AnimationModel, part: i64) -> u64;
    fn model_sound2(&mut self, graphic: &AnimationModel, part: i64) -> u64;
    #[cfg(test)]
    fn set_foundation_model(&mut self, unit: u64);
    #[cfg(test)]
    fn set_graphic_model(&mut self, unit: u64) -> Option<AnimationModel>;

    #[cfg(test)]
    fn clear_effects(&mut self, unit: u64, list: crate::tech::area_effect::UnitEffectList);
    #[cfg(test)]
    fn follow_waypoint(&mut self, unit: u64, old_tile: u64);
    #[cfg(test)]
    fn initialize_collision(&mut self, unit: u64, class: u64);

    #[cfg(test)]
    fn world_can_reach(&mut self, unit: u64, target: u64) -> bool;

    #[cfg(test)]
    fn model(&mut self, unit: u64) -> AnimationModel;
    #[cfg(test)]
    fn notice_if_selected(&mut self, unit: u64, passenger: u64);
    #[cfg(test)]
    fn post_unload_technology(&mut self, unit: u64);
    #[cfg(test)]
    fn post_load_technology(&mut self, unit: u64, technology: i64);
    #[cfg(test)]
    fn continent_category(&mut self, unit: u64, continent: u64) -> u8;
    #[cfg(test)]
    fn continent_by_id(&mut self, unit: u64, continent: u16) -> u64;
    #[cfg(test)]
    fn reload_range(&mut self, unit: u64) -> (f32, f32);
    #[cfg(test)]
    fn other_planet(&mut self, unit: u64, destination: super::cu_world::PlanetDestination) -> bool;
    #[cfg(test)]
    fn continent_at(&mut self, unit: u64, other: u64) -> u64;
    #[cfg(test)]
    fn map_size(&mut self, unit: u64, axis: i64) -> u32;
    #[cfg(test)]
    fn is_space_map(&mut self, unit: u64) -> bool;
    #[cfg(test)]
    fn report_unload_failure(&mut self, unit: u64, transport: bool);
    fn goal_queue_clear(&mut self, unit: u64, index: usize);
    #[cfg(test)]
    fn queue_pop_front_goal(&mut self, unit: u64, index: usize);
    #[cfg(test)]
    fn gather_goal(&mut self, unit: u64) -> u64;
    #[cfg(test)]
    fn find_gather_spot(&mut self, unit: u64, goal: u64) -> bool;
    #[cfg(test)]
    fn set_unload_transport(&mut self, unit: u64, goal: u64);
    fn goal_clone(&mut self, unit: u64, goal: u64) -> u64;
    #[cfg(test)]
    fn goal_suits(&mut self, unit: u64, goal: u64) -> bool;
    #[cfg(test)]
    fn goal_start(&mut self, unit: u64, goal: u64);
    #[cfg(test)]
    fn abandon_goal(&mut self, unit: u64, index: usize);
    #[cfg(test)]
    fn queue_abandon_front(&mut self, unit: u64, index: usize);
    #[cfg(test)]
    fn install_area_effect(&mut self, unit: u64, template: AreaTemplate);
    #[cfg(test)]
    fn unit_model_parts(&mut self, unit: u64, other: u64) -> usize;
    fn graphic_num_parts(&mut self, unit: u64, other: &AnimationModel) -> usize;
}

/// Resolve the current UI registration at delivery time, after any intervening
/// payment or technology changes, against the queue owner's world.
pub struct ProductionNotice {
    #[cfg(not(test))]
    target: crate::world::ui_posts::UiTarget,
}

impl ProductionNotice {
    pub(super) fn for_world(_world: &crate::World) -> Self {
        Self {
            #[cfg(not(test))]
            target: _world.shared.ui.target(),
        }
    }
    #[cfg(test)]
    pub(super) fn recorded() -> Self {
        Self {}
    }
}

pub trait CuHost: UnitProperties + UnitServices + UnitActions {
    #[cfg(not(test))]
    fn world_owner(&self) -> &dyn crate::world::game_hooks::GameWorld;

    #[cfg(test)]
    fn production_edit(&mut self, unit: u64, edit: Field) -> ProductionNotice {
        self.write_record(unit, Change::Field(edit));
        ProductionNotice::recorded()
    }

    #[cfg(not(test))]
    fn post_jit(&mut self, notice: ProductionNotice) {
        if let Some(ui) = notice.target.current() {
            ui.refresh_group();
        }
    }
    #[cfg(test)]
    fn post_jit(&mut self, _: ProductionNotice) {}

    #[cfg(test)]
    fn cancel_paths(&mut self, _unit: u64) {}

    #[cfg(not(test))]
    fn affecting_graphic(&mut self, unit: u64, kind: i64) -> Option<usize> {
        self.read_record(unit, crate::units::cu_records::AffectingGraphic(kind))
    }

    #[cfg(test)]
    fn affecting_graphic(&mut self, _unit: u64, _kind: i64) -> Option<usize> {
        None
    }

    #[cfg(test)]
    fn effect_origin(&mut self, _unit: u64) -> Option<[f32; 2]> {
        None
    }

    #[cfg(test)]
    fn update_life(&mut self, _unit: u64, _change: crate::units::cu_life::LifeUpdate) {}

    #[cfg(test)]
    fn begin_copy(&mut self, _unit: u64, _source: u64) -> Option<u64> {
        panic!("unexpected complex unit copy")
    }

    #[cfg(test)]
    fn copy_step(&mut self, _handles: [u64; 2], _step: crate::units::cu_life::CopyStep) {}

    #[cfg(test)]
    fn reset_defaults(&mut self, _unit: u64, _has_stats: bool) -> crate::units::unit_bulk::EeUnitsComplexResetIn {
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
    fn record(
        &mut self,
        op: crate::units::cu_records::Trace,
        unit: u64,
        a: u64,
        b: i64,
        c: i64,
        f: &mut [f32; 4],
    ) -> i64;
    #[cfg(test)]
    fn unloaded_activity(&mut self, _unit: u64, cargo: u64) {
        if self.read_peer(_unit, cargo, Query::PreviousPart) == 0 {
            use crate::units::cu_records::Trace;
            let event = if self.read_peer(_unit, cargo, Query::TileX) as i32 != -10000 {
                Trace::ActivateUnit
            } else {
                Trace::DeactivateUnit
            };
            self.record(event, _unit, cargo, 0, 0, &mut [0.; 4]);
        }
    }

    fn read_record<Q: RecordQuery>(&mut self, unit: u64, query: Q) -> Q::Value {
        #[cfg(not(test))]
        {
            query.live_in(self.world_owner(), unit)
        }
        #[cfg(test)]
        {
            query.recorded(None, |key, a, b| self.record(key, key.subject(unit), a, b, 0, &mut [0.0; 4]))
        }
    }
    fn read_peer<Q: RecordQuery>(&mut self, _unit: u64, peer: u64, query: Q) -> Q::Value {
        #[cfg(not(test))]
        {
            query.live_in(self.world_owner(), peer)
        }
        #[cfg(test)]
        {
            query.recorded(Some(peer), |key, a, b| self.record(key, _unit, a, b, 0, &mut [0.0; 4]))
        }
    }
    #[cfg(not(test))]
    fn write_record(&mut self, unit: u64, change: Change) -> bool {
        self.write_records(unit, [change])[0]
    }
    #[cfg(test)]
    fn write_record(&mut self, unit: u64, change: Change) -> bool {
        use crate::units::cu_records::Trace;
        let (key, a, b, c) = change.trace(None);
        let result = self.record(key, unit, a, b, c, &mut [0.0; 4]) != 0;
        if matches!(key, Trace::SetPatrolGroup) && a != 0 {
            self.record(Trace::PatrolReference, unit, a, 0, 0, &mut [0.0; 4]);
        }
        result
    }

    /// Store a fixed group of changes with no intervening callbacks.
    /// Recording fixtures must still observe every write in order.
    fn write_records<const N: usize>(&mut self, unit: u64, changes: [Change; N]) -> [bool; N] {
        #[cfg(not(test))]
        {
            self.world_owner().update(|world| {
                let mut step = super::step::UnitStep::for_tick(world, unit);
                changes.map(|change| step.change(change))
            })
        }
        #[cfg(test)]
        {
            changes.map(|change| self.write_record(unit, change))
        }
    }

    #[cfg(test)]
    fn write_peer(&mut self, unit: u64, peer: u64, change: Change) {
        let (key, a, b, c) = change.trace(Some(peer));
        self.record(key, unit, a, b, c, &mut [0.0; 4]);
    }

    #[cfg(test)]
    fn take_contacts(&mut self, _unit: u64) -> Vec<u64> {
        Vec::new()
    }

    #[cfg(test)]
    fn shuffle_tiles(&mut self, unit: u64, tiles: &mut [[i32; 2]]) {
        self.record(
            crate::units::cu_records::Trace::ScratchTilesShuffle,
            unit,
            0,
            tiles.len() as i64,
            0,
            &mut [0.0; 4],
        );
    }

    #[cfg(test)]
    fn insurance_notice(&mut self, unit: u64, player: u64, _resource: i64, _shown: i64) {
        use crate::units::cu_records::Trace;
        self.record(Trace::SInsuranceChatLine, unit, player, 0, 0, &mut [0.0; 4]);
        let sound = self.record(Trace::InsuranceSound, unit, 0, 0, 0, &mut [0.0; 4]) as u64;
        if sound != 0 {
            self.record(Trace::PlayAtVolume, unit, sound, 0, 0, &mut [0.0; 4]);
        }
    }

    /// `unit->mPhysicalModel.SetLocation(*m)`.
    #[cfg(not(test))]
    fn pm_set_location(&mut self, unit: u64, m: &[[f32; 4]; 4]) -> bool;
    #[cfg(test)]
    fn pm_set_location(&mut self, unit: u64, m: &[[f32; 4]; 4]) -> bool {
        self.record(
            crate::units::cu_records::Trace::TPmSetLocation,
            unit,
            std::ptr::from_ref(m) as usize as u64,
            0,
            0,
            &mut [0.0; 4],
        );
        true
    }

    /// `target->SetTransformation(*m, true)`.
    #[cfg(not(test))]
    fn set_unit_transformation(&mut self, unit: u64, target: u64, m: &[[f32; 4]; 4]);
    #[cfg(test)]
    fn set_unit_transformation(&mut self, unit: u64, target: u64, m: &[[f32; 4]; 4]) {
        self.record(
            crate::units::cu_records::Trace::UnitSetTransformation,
            unit,
            target,
            std::ptr::from_ref(m) as usize as i64,
            0,
            &mut [0.0; 4],
        );
    }

    /// `EEGetBallisticPitch(unit, unit->mStats, from, to, &pitch) != 0`.
    #[cfg(not(test))]
    fn ballistic_pitch(&mut self, unit: u64, to: [f32; 3]) -> bool;
    #[cfg(test)]
    fn ballistic_pitch(&mut self, unit: u64, to: [f32; 3]) -> bool {
        let mut from = [0.; 4];
        self.record(crate::units::cu_records::Trace::GetPosition, unit, 0, 0, 0, &mut from);
        let points = [[from[0], from[1], from[2]], to];
        self.record(
            crate::units::cu_records::Trace::BallisticPitch,
            unit,
            0,
            0,
            points.as_ptr() as usize as i64,
            &mut [0.0; 4],
        ) != 0
    }

    /// `EELineBlockedAt(unit->mTileX, unit->mTileY, x, y, ...)`.
    #[cfg(not(test))]
    fn line_blocked(&mut self, unit: u64, x: i64, y: i64) -> bool;
    #[cfg(test)]
    fn line_blocked(&mut self, unit: u64, x: i64, y: i64) -> bool {
        let mut out = [0u64; 2];
        self.record(
            crate::units::cu_records::Trace::LineBlocked,
            unit,
            out.as_mut_ptr() as usize as u64,
            x,
            y,
            &mut [0.0; 4],
        ) != 0
    }

    /// `unit->UnloadCargoAt(index, *location)`.
    #[cfg(not(test))]
    fn unload_cargo_at(&mut self, unit: u64, index: i64, location: &[[f32; 4]; 4]) -> u64;
    #[cfg(test)]
    fn unload_cargo_at(&mut self, unit: u64, index: i64, location: &[[f32; 4]; 4]) -> u64 {
        self.record(
            crate::units::cu_records::Trace::UnloadCargoAt,
            unit,
            std::ptr::from_ref(location) as usize as u64,
            index,
            0,
            &mut [0.0; 4],
        ) as u64
    }

    /// `unit->UnloadCargoAt(index, *location)` from `UnloadCargoByID`.
    #[cfg(test)]
    fn unload_cargo_at_index(&mut self, unit: u64, index: i64, location: &[[f32; 4]; 4]) -> u64 {
        self.record(
            crate::units::cu_records::Trace::UnloadCargoAtIndex,
            unit,
            std::ptr::from_ref(location) as usize as u64,
            index,
            0,
            &mut [0.0; 4],
        ) as u64
    }

    /// `EEIsLineToUnitBlocked(units[1], units[0], ...)`.
    #[cfg(not(test))]
    fn line_from_blocked(&mut self, units: [u64; 2]) -> bool;
    #[cfg(test)]
    fn line_from_blocked(&mut self, units: [u64; 2]) -> bool {
        let mut out = [0u64; 2];
        self.record(
            crate::units::cu_records::Trace::LineFromBlocked,
            units[0],
            units[1],
            out.as_mut_ptr() as usize as i64,
            0,
            &mut [0.0; 4],
        ) != 0
    }

    /// `square_ring` or `ring_corners` around `unit`'s footprint.
    #[cfg(test)]
    fn scratch_ring(&mut self, unit: u64, corners: bool, out: &mut Vec<crate::units::uu_tiles::Tile>) {
        let op = if corners {
            crate::units::cu_records::Trace::ScratchRingCorners
        } else {
            crate::units::cu_records::Trace::ScratchSquareRing
        };
        self.record(op, unit, 0, std::ptr::from_mut(out) as usize as i64, 0, &mut [0.0; 4]);
    }
}

/// The purchased upgrade and its linked set must belong to the same world.
#[derive(Clone, Copy)]
pub(super) struct CamouflageSet;

impl RecordQuery for CamouflageSet {
    type Value = u64;
    fn resolve(self, world: &crate::World, unit: u64) -> u64 {
        let power = crate::tech_consts::EECivPowerID::kCivPowerCamouflage as i32;
        if !super::player_civ::has_power_in(world, super::player_units::Roster::OwnerOf(unit), power) {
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
    fn resolve(self, world: &crate::World, unit: u64) -> Self::Value {
        if !super::player_civ::has_power_in(world, super::player_units::Roster::OwnerOf(unit), Self::POWER) {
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
    fn resolve(self, world: &crate::World, unit: u64) -> bool {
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
    fn next_enemy_in(&mut self, world: &crate::World, unit: u64, killed: bool) -> Option<u64> {
        self.next_enemy(killed, |query| match query {
            // Installed seats can be sparse. Visit the entire slot range
            // only for an admitted match. A published count of zero wins.
            Query::NumPlayers if world.standalone_match() => crate::ids::PlayerId::MAX_SLOTS as i64,
            _ => query.get(world, unit),
        })
    }

    fn next_enemy(&mut self, killed: bool, mut read: impl FnMut(Query) -> i64) -> Option<u64> {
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
            let player = read(Query::PlayerAt(slot)) as u64;
            slot = slot.wrapping_add(1);
            if player != 0 && read(Query::EnemyState(player)) == 1 {
                self.next = Some(slot);
                return Some(player);
            }
        }
        None
    }

    #[cfg(test)]
    fn run(mut self, h: &mut (impl CuHost + ?Sized), unit: u64, killed: bool, suppress: bool) -> Option<f32> {
        while let Some(enemy) = self.next_enemy(killed, |q| h.read_record(unit, q)) {
            h.update_free_unit_power(unit, enemy);
        }
        if h.read_record(unit, Query::Class(ClassField::Inactive)) != 0 {
            h.record(crate::units::cu_records::Trace::Activate, unit, 0, 0, 0, &mut [0.; 4]);
        }
        if let Some(count) = DeathCount::dying_unit(killed, h.read_record(unit, DeathSwap(None))) {
            h.record_death(unit, count);
        }
        if killed && !suppress {
            h.read_record(unit, Insurance)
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
        crate::app::active_ffi::queue_unit_in(step.world, unit, true);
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
pub fn kill<H: CuHost + ?Sized>(h: &mut H, unit: u64, killed: bool, keep_research: bool, other: bool) {
    let suppress = keep_research || other;
    if h.read_record(unit, Query::HitPoints) == 0 {
        return;
    }
    h.unit_taken(unit, suppress);
    let attackers = [LinkSlot::LastAttacker, LinkSlot::Owner];
    #[cfg(not(test))]
    UnitRelease::Links(LinkDrain::default()).run(h, unit, &attackers, BeforeDrain::Death { killed, suppress });
    #[cfg(test)]
    {
        if let Some(amount) = DeathPass::default().run(h, unit, killed, suppress) {
            h.pay_insurance(unit, amount);
        }
        release_links(h, unit, &attackers);
    }
    h.update_jit(unit);
    #[cfg(not(test))]
    UnitRelease::Death.run_release(h, unit.into());
    #[cfg(test)]
    {
        crate::units::cu_world::clear_contacts(h, unit);
        h.kill_cargo(unit);
        h.write_record(unit, Change::Field(Field::ClearGarrison));
        if h.read_record(unit, Query::Holder) != 0 {
            h.holder_release(unit);
            release_links(h, unit, &[LinkSlot::Holder]);
        } else {
            crate::units::cu_world::release_held_units(h, unit);
        }
    }
    #[cfg(not(test))]
    super::waypoints::cancel_and_drop(h.world_owner(), unit);
    #[cfg(test)]
    {
        h.cancel_paths(unit);
        h.drop_path(unit);
    }
    #[cfg(not(test))]
    super::atc::lose_unit(h.world_owner(), unit);
    #[cfg(test)]
    {
        let traffic = h.read_record(unit, Query::Class(ClassField::AirTrafficType));
        if traffic != 0 {
            if h.is_air_base(unit) {
                h.atc_remove_airport(unit, traffic);
            } else {
                h.atc_remove_cargo(unit, traffic);
            }
        }
        h.write_record(unit, Change::Field(Field::ClearCollision));
    }
    h.start_action(unit, if killed { 6000 } else { 6003 });
    h.action_changed(unit);
    let next = h.read_record(unit, Query::NextPart) as u64;
    if next != 0 {
        h.kill_part(next, killed);
    }
    if !suppress {
        h.try_spawn_on_death(unit);
        h.try_create_remains(unit);
    }
    #[cfg(not(test))]
    super::cu_cargo::release_passenger(h, None, unit);
    #[cfg(test)]
    if h.read_record(unit, Query::Container) != 0 {
        h.release_container(unit);
    }
    h.clear_gathered_resource(unit);
    release_links(h, unit, &[LinkSlot::Blocking, LinkSlot::LastResource]);
    if !keep_research {
        h.cancel_queued_production(unit);
    }
    clear_goal_queues(h, unit);
    #[cfg(not(test))]
    super::cu_misc::finish_kill_effects(h, unit);
    #[cfg(test)]
    {
        h.keep_strongest(unit);
        h.clear_effects(unit, crate::tech::area_effect::UnitEffectList::Affecting);
        h.clear_effects(unit, crate::tech::area_effect::UnitEffectList::Generated);
        h.release_conversion_effect(unit);
        h.release_heal_effect(unit);
        h.write_record(unit, Change::Field(Field::Tinted(false)));
        h.release_fire_effect(unit);
        h.write_records(unit, [Change::Field(Field::ClearGoal), Change::Field(Field::ClearActiveGoal)]);
    }
    let flags = i64::from(killed) | i64::from(keep_research) << 1 | i64::from(other) << 2;
    h.unit_kill(unit, flags);
}

/// `for (i = 0; i < mGoalQueues.size(); i++) ClearGoalQueue(i)` (the size asked each pass)
fn clear_goal_queues<H: CuHost + ?Sized>(h: &mut H, unit: u64) {
    #[cfg(not(test))]
    super::cu_small::clear_actor_queues(h, super::goals::QueueActor::Listed { unit, complex_only: false });
    #[cfg(test)]
    super::cu_small::clear_all_goal_queues(h, unit);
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
    fn fields(self) -> (Query, Link) {
        match self {
            Self::Blocking => (Query::Blocking, Link::BlockingUnit),
            Self::LastResource => (Query::LastResource, Link::LastResource),
            Self::Owner => (Query::Owner, Link::Owner),
            Self::LastAttacker => (Query::LastAttacker, Link::LastAttacker),
            Self::Holder => (Query::Holder, Link::Holder),
            Self::Previous => (Query::PreviousPart, Link::PreviousPart),
            Self::Next => (Query::NextPart, Link::NextPart),
            Self::Home => (Query::HomeBase, Link::HomeBase),
            Self::Container => (Query::Container, Link::Container),
            Self::Mine => (Query::Mine, Link::Mine),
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
                step.change(Change::Link(slots[self.index].fields().1, 0));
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
            if let Some(target) = entry.and_then(|id| step.world.units().handle_of(id)) {
                if let Some(last) = super::cu_records::FinalRelease::take(step.world, target) {
                    self.resume = Some(key);
                    return Some(last);
                }
            }
        }
        while let Some(&slot) = slots.get(self.index) {
            let (query, field) = slot.fields();
            let target = query.get(step.world, step.handle) as u64;
            if target != 0 {
                if let Some(last) = super::cu_records::FinalRelease::take(step.world, target) {
                    self.resume = Some(key);
                    return Some(last);
                }
            }
            if target != 0 || slot.always_clear() {
                step.change(Change::Link(field, 0));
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
    Enemy(u64),
    Commit,
    Effect(super::uu_cases::Attachment),
    Notice(RefundNotice),
    Release(ReleasePause),
    Done(bool),
}

#[cfg(not(test))]
impl DrainPass<'_> {
    fn advance(&mut self, world: &mut crate::World, source: super::step::StepUnit) -> (u64, DrainPause) {
        use std::ops::ControlFlow;
        super::step::UnitStep::with_world(world, source, |mut step| loop {
            let unit = step.handle;
            match &mut self.before {
                BeforeDrain::Death { killed, suppress } => {
                    if let Some(enemy) = self.death.next_enemy_in(step.world, unit, *killed) {
                        return (unit, DrainPause::Enemy(enemy));
                    }
                    self.before =
                        death_activity(&mut step, *killed, *suppress).map_or(BeforeDrain::Ready, BeforeDrain::Refund);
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
                    if let Some(notice) = next.resolve(step.world, 0) {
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
        })
    }
}

#[cfg(not(test))]
impl UnitRelease {
    pub(super) fn run_release(self, h: &mut (impl CuHost + ?Sized), source: super::step::StepUnit) {
        self.run(h, source, &[], BeforeDrain::Ready);
    }

    fn run(
        self,
        h: &mut (impl CuHost + ?Sized),
        source: impl Into<super::step::StepUnit>,
        slots: &[LinkSlot],
        before: BeforeDrain,
    ) -> bool {
        let mut source = source.into();
        let mut pass = DrainPass { release: self, slots, before, death: DeathPass::default() };
        loop {
            let (unit, call) = h.world_owner().update(|world| pass.advance(world, source));
            source = unit.into();
            match call {
                DrainPause::Done(sound) => return sound,
                DrainPause::Enemy(enemy) => h.update_free_unit_power(unit, enemy),
                DrainPause::Commit | DrainPause::Release(ReleasePause::Commit) => {}
                DrainPause::Effect(target) => target.emit(
                    h.world_owner(),
                    crate::game_ids::EEGraphicEffectID::kGraphicEffectDisbandUnitEmitter,
                    true,
                ),
                DrainPause::Notice(notice) => notice.deliver(h.world_owner()),
                DrainPause::Release(ReleasePause::Kill(cargo)) => h.kill_unit(cargo),
                DrainPause::Release(ReleasePause::Last(next, last)) => {
                    last.finish(h.world_owner());
                    source = next;
                }
            }
        }
    }
}

pub(super) fn release_links<H: CuHost + ?Sized>(h: &mut H, unit: u64, slots: &[LinkSlot]) {
    #[cfg(not(test))]
    UnitRelease::Links(LinkDrain::default()).run(h, unit, slots, BeforeDrain::Ready);
    #[cfg(test)]
    for &slot in slots {
        let (get, clear) = slot.fields();
        let object = h.read_record(unit, get) as u64;
        if object != 0 {
            h.dereference(unit, object);
        }
        if object != 0 || slot.always_clear() {
            h.write_record(unit, Change::Link(clear, 0));
        }
    }
}

/// `Invalidate()`: the unit removed from play (its path, goals, queues, sound and every unit reference it holds),
/// then `EEUnit::Remove` and the class's buttons.
pub fn invalidate<H: CuHost + ?Sized>(h: &mut H, unit: u64) {
    if h.read_record(unit, Query::Research) != TECH_NONE {
        h.play_effect(unit, 100000);
    }
    #[cfg(not(test))]
    super::audio::VoiceChange::Invalidate.apply(h.world_owner(), unit);
    #[cfg(test)]
    {
        h.drop_path(unit);
        h.stop_sound(unit, false);
        if h.read_record(unit, Query::Sound) != 0 {
            h.dereference_sound(unit);
        }
        h.write_record(unit, Change::Field(Field::Sound(None)));
    }
    clear_goal_queues(h, unit);
    let initial = [LinkSlot::Owner, LinkSlot::LastAttacker];
    #[cfg(not(test))]
    UnitRelease::Links(LinkDrain { targets: Some(0), ..Default::default() }).run(h, unit, &initial, BeforeDrain::Ready);
    #[cfg(test)]
    {
        let mut j: i64 = 0;
        while j < h.read_record(unit, Query::TargetCount) {
            h.build_target_dereference(unit, j);
            j += 1;
        }
        h.write_record(unit, Change::Field(Field::ClearBuildTargets));
        release_links(h, unit, &initial);
    }
    #[cfg(not(test))]
    super::patrol_group::invalidate_point(h.world_owner(), unit);
    #[cfg(test)]
    {
        let group = h.read_record(unit, Query::PatrolGroup) as u64;
        if group != 0 {
            h.patrol_remove(unit, group);
            // Removal may have changed the unit's route through a callback.
            let remaining = h.read_record(unit, Query::PatrolGroup) as u64;
            if remaining != 0 {
                h.patrol_dereference(unit, remaining);
                h.write_record(unit, Change::PatrolGroup(0));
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
    let sound = UnitRelease::Invalidate(LinkDrain::default()).run(h, unit, &links, BeforeDrain::Ready);
    #[cfg(test)]
    let sound = {
        release_links(h, unit, &links);
        crate::units::cu_world::clear_contacts(h, unit);
        h.write_records(unit, [Change::Field(Field::ClearActiveGoal), Change::Field(Field::ClearGoal)]);
        if h.read_record(unit, Query::Holder) != 0 {
            h.holder_release(unit);
            h.clear_holder(unit);
        } else {
            crate::units::cu_world::release_held_units(h, unit);
        }
        h.write_record(unit, Change::Field(Field::ClearIgnored));
        h.read_record(unit, Query::Sound) != 0
    };
    if sound {
        #[cfg(not(test))]
        super::audio::VoiceChange::StopAndClear { unless_looping: false }.apply(h.world_owner(), unit);
        #[cfg(test)]
        {
            h.stop_sound(unit, false);
            h.release_sound(unit);
        }
    }
    h.unit_remove(unit);
    if h.read_record(unit, UnloadButtons) {
        h.unload_buttons(unit);
    }
    h.write_record(unit, Change::Field(Field::Foundation(false)));
}

#[derive(Clone, Copy)]
struct UnloadButtons;

impl RecordQuery for UnloadButtons {
    type Value = bool;
    fn resolve(self, world: &crate::World, unit: u64) -> bool {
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

    fn admit_class(t: super::unit_queries::Target<'_>, class: u64, scale: f32) -> Option<Self> {
        use super::rec::ClassRef;
        let world = t.world;
        let unit = t.handle;
        let selected = if class != 0 {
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
    fn recorded(h: &mut (impl CuHost + ?Sized), unit: u64, node: u64) -> Option<Self> {
        use super::cu_records::Trace;
        let Some((kind, class, scale)) = h.read_record(unit, super::tech_cases::ProductStats(node)) else {
            return Some(Self { scale: 1., citizen: false });
        };
        if h.record(Trace::ClassIsAircraft, unit, class, 0, 0, &mut [0.; 4]) != 0 {
            let weight = h.read_record(unit, Query::SelectedClass(class, ClassField::Weight)) as i32;
            if weight > h.read_record(unit, Query::AtcCargoRoom(class)) as i32 {
                return None;
            }
        }
        let selected = h.read_record(unit, Query::LookupClass(kind)) as u64;
        let citizen =
            h.read_record(unit, Query::SelectedClass(selected, ClassField::UnsignedType)) == UNIT_TYPE_CITIZEN;
        Some(Self { scale, citizen })
    }
}

/// A random draw may run a trace observer. Resolve both the replacement
/// citizen and its technology in a fresh borrow after that draw.
#[derive(Clone, Copy)]
struct FemaleCitizen;

impl RecordQuery for FemaleCitizen {
    type Value = Option<i64>;
    fn resolve(self, world: &crate::World, unit: u64) -> Self::Value {
        use super::player::PlayerQuery;
        let class = world.class(crate::ids::ClassId::new(UNIT_TYPE_FEMALE_CITIZEN as u16))?;
        let technology = class.fields.mTechnology;
        let node = crate::tech::nodes::PlayerTechnology(technology as i32)
            .query_in(world, super::player_units::Roster::OwnerOf(unit))?;
        world.tech().is_available(node).then_some(i64::from(technology))
    }
    #[cfg(test)]
    fn recorded(
        self,
        peer: Option<u64>,
        mut read: impl FnMut(super::cu_records::Trace, u64, i64) -> i64,
    ) -> Self::Value {
        use super::cu_records::Trace;
        let other = Query::LookupClass(UNIT_TYPE_FEMALE_CITIZEN as i32).recorded(peer, &mut read) as u64;
        if other == 0 {
            return None;
        }
        let field = Query::SelectedClass(other, ClassField::Technology);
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
fn producer(world: &crate::World, handle: u64) -> (u64, i32) {
    let Some((unit, class)) = super::rec::unit_and_class_in(world, handle) else { return (0, 0) };
    (super::rec::player_handle_in(world, unit.rts.mPlayer), class.map_or(0, |c| c.fields.mUnitType as i32))
}

#[cfg(not(test))]
pub(super) fn refund_order(world: &mut crate::World, unit: u64, node: u64, fraction: f32) {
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
        if !super::player_kind::can_produce_in(self.world, player, (front.tech as i32, kind, 1), false, 2, None) {
            return None;
        }
        let target = super::unit_queries::UnitQueries { unit: self.handle, class: 0 }.resolve(self.world);
        Product::admit(target, front.node)
    }
    fn edit(&mut self, node: u64, field: Field) -> Option<ProductionNotice> {
        self.change(Change::Field(field));
        (super::tech_cases::node_class(self.world, node) <= 0).then(|| ProductionNotice::for_world(self.world))
    }
    fn refund(&mut self, node: u64) {
        refund_order(self.world, self.handle, node, 1.);
    }
    fn remove_started(&mut self) {
        self.change(Change::Field(Field::RemoveProduction(0)));
    }
}

#[cfg(test)]
impl<H: CuHost + ?Sized> ProductionRecords for (&mut H, u64) {
    fn read<Q: RecordQuery>(&mut self, query: Q) -> Q::Value {
        self.0.read_record(self.1, query)
    }
    fn admit(&mut self, front: &Front) -> Option<Product> {
        if !self.0.can_produce(self.1, front.tech) {
            return None;
        }
        Product::recorded(self.0, self.1, front.node)
    }
    fn edit(&mut self, node: u64, field: Field) -> Option<ProductionNotice> {
        let notice = self.0.production_edit(self.1, field);
        (self.0.node_unit_class(self.1, node) as i32 <= 0).then_some(notice)
    }
    fn refund(&mut self, node: u64) {
        self.0.refund_technology(self.1, node, 1.);
    }
    fn remove_started(&mut self) {
        self.0.write_record(self.1, Change::Field(Field::RemoveProduction(0)));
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
pub fn start_production<H: CuHost + ?Sized>(h: &mut H, unit: u64) {
    let mut phase = ProductionPhase::Start;
    loop {
        #[cfg(not(test))]
        let action = {
            use crate::world::game_hooks::DrawStep;
            let mut phase = Some(phase);
            h.world_owner().draw_phase(|world, resumed: Option<((i64, ProductionTime), f32)>| {
                let choose = |world: &crate::World, technology, time, draw| {
                    let technology =
                        if draw >= 0.5 { FemaleCitizen.resolve(world, unit).unwrap_or(technology) } else { technology };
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
            })
        };
        #[cfg(test)]
        let action = phase.advance(&mut (&mut *h, unit));
        phase = match action {
            None => return,
            Some(ProductionPause::Notice(notice, next)) => {
                h.post_jit(notice);
                next
            }
            Some(ProductionPause::Play { technology, time, citizen }) => {
                #[cfg(not(test))]
                debug_assert!(!citizen, "citizen choice resolved with the draw");
                #[cfg(test)]
                let technology = if citizen {
                    let draw =
                        f32::from_bits(h.record(super::cu_records::Trace::Random, unit, 0, 0, 0, &mut [0.; 4]) as u32);
                    if draw >= 0.5 {
                        h.read_record(unit, FemaleCitizen).unwrap_or(technology)
                    } else {
                        technology
                    }
                } else {
                    technology
                };
                h.play_effect(unit, technology);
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
    Build(u64),
    Notify(u64),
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
        player: u64,
        #[cfg(not(test))]
        computer: Option<crate::cp::place_game::EeCpPlaceCtx>,
    },
    Refresh,
    #[cfg(not(test))]
    Site(super::goal_view::SitePhase),
    Done,
}

struct Completion {
    part: u64,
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
                        self.phase = PartPhase::Build(super::rec::player_handle_in(step.world, part.rts.mPlayer));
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
                    if player != 0 {
                        self.phase = PartPhase::Completed;
                        #[cfg(not(test))]
                        let computer = {
                            let traffic = Query::Class(ClassField::AirTrafficType).get(step.world, self.part);
                            if traffic != 0 {
                                if let Some(control) = super::uc_view::player_atc(step.world, player, traffic) {
                                    super::atc::add_airport_in(step.world, control, super::host_fwd::p(self.part));
                                }
                            }
                            crate::cp::player_game::computer_context(step.world, player)
                        };
                        return PartAction::Notify {
                            player,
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
            source: super::sight_host::PreparedSight::complex(step.world, step.handle, None)?,
        })
    }

    #[cfg(not(test))]
    fn advance_site(
        &mut self,
        world: &mut crate::World,
        media: Option<(u64, i32)>,
        site: Option<(u64, u64)>,
        phase: super::goal_view::SitePhase,
    ) -> PartAction {
        let step = super::step::UnitStep::for_tick(world, self.part);
        if let Some((player, target_type)) = media {
            super::player_rest::media_check(step.world, player, target_type, true);
        }
        // The last payment and site inspection share a borrow.
        // A wall callback or queued cue returns to Finished without
        // repaying parts or repeating the class notifications.
        self.advance(step, |world| {
            site.and_then(|site| phase.advance(world, site)).map_or(PartAction::Done, PartAction::Site)
        })
    }

    #[cfg(not(test))]
    fn run(mut self, owner: &dyn crate::world::game_hooks::GameWorld, mut media: Option<(u64, i32)>) {
        use super::goal_view::SitePhase;
        let building = self.part;
        let site = media.map(|(player, _)| (player, building));
        let mut phase = SitePhase::Start;
        loop {
            let action = owner.update(|world| self.advance_site(world, media.take(), site, phase));
            match action {
                PartAction::Site(next) => {
                    if matches!(next, SitePhase::AfterWall) {
                        super::uu_body::space_energy_wall(
                            &mut super::uu_body::game::Game::for_owner(owner),
                            building,
                            false,
                        );
                    }
                    phase = next;
                }
                PartAction::Sight { on, source: (prepared, at) } => prepared.run(owner, at, on),
                PartAction::Notify { player, computer } => match computer {
                    Some(ctx) => crate::cp::player_game::unit_completed_in(owner, ctx, self.part),
                    None => super::player_kind::own_unit_completed(owner, player, self.part),
                },
                PartAction::Refresh => {
                    if self.load_buttons {
                        super::upgrade_media::game::unit_class_media(
                            owner,
                            self.part,
                            super::upgrade_media::EE_UNITS_UPGRADE_MEDIA_LOAD_BUTTONS,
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
    fn resolve(self, w: &crate::World, unit: u64) -> u32 {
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
    Part(u64),
    Saved(u32),
    Order { id: u32, linked: bool },
    Actor(u64),
}

impl super::unit_queries::UnitAddress for ActionRecipient {
    fn handle(self, world: &crate::World) -> u64 {
        match self {
            Self::Saved(id) => super::unit_queries::SavedComplex(id).handle(world),
            Self::Order { id, .. } => super::ffi::UnitLookup::Live.resolve_in(world, id) as u64,
            Self::Part(part) => super::rec::complex_handle_in(world, part),
            Self::Actor(unit) => unit,
        }
    }
}

impl ActionRecipient {
    fn change(self, world: &crate::World) -> Option<super::uck_kinds::ActionChange> {
        use super::unit_queries::UnitAddress;
        let handle = self.handle(world);
        match self {
            Self::Order { .. } if handle == 0 => None,
            Self::Order { linked: true, .. } => Some(super::uck_kinds::ActionChange::for_part(world, handle)),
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
            Self::Location(destination) => destination.prepare_start(step.world, step.handle) as i32,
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
pub(crate) fn prepare_to_move_in(owner: &dyn crate::world::game_hooks::GameWorld, unit: u64) {
    CommandChange::Movement { unit, command: MovementCommand::Prepare }.run(owner);
}

#[cfg(not(test))]
pub(crate) fn special_order_action(owner: &dyn crate::world::game_hooks::GameWorld, unit: u64, attack: bool) {
    CommandChange::Special { unit, attack }.run(owner);
}

#[cfg(not(test))]
pub(super) enum CommandChange {
    Health { unit: u64, points: i64 },
    Created { unit: u64, class: u64 },
    Special { unit: u64, attack: bool },
    Movement { unit: u64, command: MovementCommand },
    Start { unit: u64, action: i32 },
    Defend { unit: u64, part: u64 },
    Saved { id: u32, action: i32 },
    Order { id: u32, request: super::uh_body::OrderAction },
    Camouflage { unit: u64, command: super::cu_misc::CamouflageCommand },
}

#[cfg(not(test))]
struct CommandPass {
    health: Option<u64>,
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
    ) -> std::ops::ControlFlow<Option<super::uck_kinds::ActionChange>, (u64, CommandPause)> {
        use super::cu_misc::CamouflageCommand;
        use super::step::UnitStep;
        use super::uh_body::OrderAction;
        use std::ops::ControlFlow;
        UnitStep::with_world(world, source, |mut step| {
            // Take the health phase only once. If it posts a panel
            // refresh, keep the creation request for a fresh step.
            if let Some(panel) = self.health.take().and_then(|class| step.initialize_health(class)) {
                return ControlFlow::Continue((step.handle, CommandPause::Health(panel)));
            }
            let mut actor = step.handle;
            let command = match self.request.take() {
                Some(CommandChange::Health { points, .. }) => {
                    return match super::eu_body::set_points_in(step.world, actor, points) {
                        Some(panel) => ControlFlow::Continue((actor, CommandPause::Health(panel))),
                        None => ControlFlow::Break(None),
                    }
                }
                Some(CommandChange::Order { id, request }) => {
                    if actor == 0 {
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
                        actor = super::rec::complex_handle_in(step.world, actor);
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
                                Some(super::uck_kinds::ActionChange::for_part(step.world, part))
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
        })
    }
}

#[cfg(not(test))]
impl CommandChange {
    pub(super) fn run(self, owner: &dyn crate::world::game_hooks::GameWorld) {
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
            let result = owner.update(|world| pass.advance(world, source));
            match result {
                ControlFlow::Continue((actor, pause)) => {
                    match pause {
                        CommandPause::Health(panel) => {
                            panel.deliver();
                            if pass.request.is_none() {
                                return;
                            }
                        }
                        CommandPause::Camouflage(dot) => dot.apply(crate::app::minimap::live::Movement::Show),
                    }
                    source = StepUnit::Handle(actor);
                }
                ControlFlow::Break(change) => {
                    if let Some(change) = change {
                        change.deliver(owner);
                    }
                    return;
                }
            }
        }
    }
}

#[cfg(not(test))]
pub(crate) fn start_saved_action(owner: &dyn crate::world::game_hooks::GameWorld, id: u32, action: i32) {
    CommandChange::Saved { id, action }.run(owner);
}

/// `StartAction(action)`: a dying unit (not a land building) refuses any non-dying action; else the camouflage
/// and the class's action.
pub fn start_action<H: CuHost + ?Sized>(h: &mut H, unit: u64, action: i64) {
    #[cfg(test)]
    {
        let current = h.read_record(unit, CurrentCommand::ForAction);
        if !accepts_action(current, action as u32) {
            return;
        }
        h.update_camouflage(unit, action);
        let command = h.resolve_action(unit, action as i32);
        h.edit_unit(unit, crate::units::uc_body::UnitEdit::Command(command));
    }
    #[cfg(not(test))]
    CommandChange::Start { unit, action: action as i32 }.run(h.world_owner());
}

impl super::step::UnitStep<'_> {
    fn install_command(&mut self, action: i32) {
        let Some(id) = self.key else { return };
        let command = self.world.units().get(id).and_then(|u| self.world.class(u.unit.mUnitClass?)).and_then(|class| {
            crate::ids::ActionHandle::from_u64(super::script::class_action(self.world, class, action))
        });
        if let Some(u) = self.world.units_mut().get_mut(id) {
            u.complex.mCommand = command;
        }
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
    Heal(u64),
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
    pub(super) fn play(self, owner: &dyn crate::world::game_hooks::GameWorld, unit: u64) {
        let part = match self {
            Self::Heal => 3,
            Self::Dying => 4,
        };
        AnimationChange { part, requested: -1, paused: false }.switch(
            &mut game::Game::for_owner(owner),
            unit,
            Some(self),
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
    fn switch(self, h: &mut (impl CuHost + ?Sized), unit: u64, action: Option<ActionAnimation>) {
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
            let change = h.world_owner().update(|world| advance(world, phase, &mut after));
            phase = match change {
                None => return,
                Some(ControlFlow::Continue((model, frame, target))) => Phase::Install(model, frame, target.replace()),
                Some(ControlFlow::Break((model, has_sound))) => {
                    animation_sound(h, unit, part, paused, model, has_sound);
                    let Some(done) = after else { return };
                    Phase::Finish(done)
                }
            };
        }
    }
}

/// `SetAnimation(part, frame, paused)`: the animation and frame switched (not twice the same death or idle), the
/// sound stopped, the new frame's sound played.
pub fn set_animation<H: CuHost + ?Sized>(h: &mut H, unit: u64, part: i64, frame: i64, paused: bool) {
    #[cfg(test)]
    let (model, has_sound) = {
        let model = h.model(unit);
        let frame = if frame == -1 { i64::from(h.model_start_frame(&model, part)) } else { frame };
        let animation = h.read_record(unit, Query::Animation);
        if matches!(part, 2 | 0xd) && part == animation {
            return;
        }
        h.write_record(unit, Change::Field(Field::Animation(part as u32)));
        let foundation = h.read_record(unit, Query::Foundation) != 0;
        if foundation {
            h.write_record(unit, Change::Field(Field::ClearAnimationTime));
            h.write_record(unit, Change::Field(Field::PauseAnimation(paused)));
        } else {
            h.set_part_model(unit, (model.handle, part), frame as u32, paused);
        }
        let next = if frame == i64::from(h.model_last_frame(&model, part)) {
            i64::from(h.model_start_frame(&model, part))
        } else {
            frame.wrapping_add(1)
        };
        h.edit_unit(unit, crate::units::uc_body::UnitEdit::NextFrame(next as i32));
        (model, h.read_record(unit, Query::Sound) != 0)
    };
    #[cfg(test)]
    animation_sound(h, unit, part, paused, model, has_sound);
    #[cfg(not(test))]
    AnimationChange { part, requested: frame, paused }.switch(h, unit, None);
}

fn animation_sound(
    h: &mut (impl CuHost + ?Sized),
    unit: u64,
    part: i64,
    paused: bool,
    model: AnimationModel,
    has_sound: bool,
) {
    if has_sound {
        #[cfg(test)]
        h.stop_sound(unit, true);
        h.release_sound(unit);
    }
    if paused {
        return;
    }
    let current = h.model_frame(unit);
    let sound = if current == h.model_sound1_frame(&model, part) {
        h.model_sound1(&model, part)
    } else if current == h.model_sound2_frame(&model, part) {
        h.model_sound2(&model, part)
    } else {
        return;
    };
    if sound == 0 {
        return;
    }
    #[cfg(not(test))]
    super::audio::VoiceChange::Frame(sound).apply(h.world_owner(), unit);
    #[cfg(test)]
    {
        let mut f = [0.0; 4];
        h.sound_parameters(unit, sound, &mut f);
        h.play_frame_sound(unit, sound, &mut f);
    }
    #[cfg(test)]
    if h.read_record(unit, Query::Sound) != 0 {
        h.dereference_sound(unit);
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
struct RefundBalances(u64);
impl RecordQuery for RefundBalances {
    type Value = Balances;
    fn resolve(self, w: &crate::World, _: u64) -> Balances {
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
            totals: std::array::from_fn(|i| read(Trace::RefundTotal, self.0, i as i64) as i32),
            resources: std::array::from_fn(|i| read(Trace::Resource, self.0, i as i64 + 2) as i32),
        }
    }
}
impl Balances {
    fn resource_gain(&self, i: usize, current: i32) -> i32 {
        current.wrapping_sub(self.resources[i])
    }
    fn credit(&self, w: &mut crate::World, player: u64) {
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
    player: u64,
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
    fn deliver(self, owner: &dyn crate::world::game_hooks::GameWorld) {
        if let Some(colour) = self.colour {
            crate::world::outputs::MediaRequest::insurance(colour, self.index as i64 + 2, self.shown).submit(owner);
        }
        let catalog = &self.sounds;
        let sound = catalog.handle(crate::game_ids::EESoundID::kSoundInsuranceCollected as u32);
        if sound != 0 {
            let volume = catalog.volume(sound as u64);
            catalog.one_shot(owner, sound, [volume, 0., 1.]);
        }
    }
}

impl RecordQuery for NextNotice {
    type Value = Option<RefundNotice>;
    fn resolve(self, w: &crate::World, _: u64) -> Self::Value {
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
        let (index, shown) =
            self.find(|i| read(super::cu_records::Trace::RefundTotal, self.player, i as i64) as i32)?;
        Some(RefundNotice { index, shown, colour: None })
    }
}

#[derive(Clone, Copy)]
struct InsuranceQuote;
impl RecordQuery for InsuranceQuote {
    type Value = Option<(u64, u64, Balances)>;
    fn resolve(self, world: &crate::World, handle: u64) -> Self::Value {
        use super::player::PlayerQuery;
        let (unit, class) = super::rec::unit_and_class_in(world, handle)?;
        let player = super::rec::player_handle_in(world, unit.rts.mPlayer);
        let node = crate::tech::nodes::PlayerTechnology(class?.fields.mTechnology as i32).read(world, player)?;
        Some((player, node.to_raw(), RefundBalances(player).resolve(world, handle)))
    }
    #[cfg(test)]
    fn recorded(
        self,
        peer: Option<u64>,
        mut read: impl FnMut(super::cu_records::Trace, u64, i64) -> i64,
    ) -> Self::Value {
        use super::cu_records::Trace;
        let player = read(Trace::UnitPlayer, 0, 0) as u64;
        let node = read(Trace::ClassTechNode, player, 0) as u64;
        (node != 0).then(|| (player, node, RefundBalances(player).recorded(peer, read)))
    }
}

#[cfg(not(test))]
fn pay_insurance_in(
    world: &mut crate::World,
    unit: u64,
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
            super::uu_cases::Attachment::capture(world, unit),
            NextNotice { player: owner, before: before.totals, start: 0 },
        )
    })
}

#[cfg(test)]
fn pay_insurance<H: CuHost + ?Sized>(h: &mut H, unit: u64, fraction: f32) {
    let Some((player, node, before)) = h.read_record(unit, InsuranceQuote) else { return };
    h.refund_technology(unit, node, fraction);
    for i in 0..5 {
        use super::cu_records::Trace;
        let total = h.record(Trace::RefundTotal, 0, player, i as i64, 0, &mut [0.; 4]) as i32;
        let cap = h.record(Trace::Resource, 0, player, i as i64 + 2, 0, &mut [0.; 4]) as i32;
        h.record(
            Trace::SetRefundTotal,
            0,
            player,
            i as i64,
            i64::from(total.wrapping_add(before.resource_gain(i, cap))),
            &mut [0.; 4],
        );
    }
    let Some(player) = h.show_local_refund(unit) else {
        return;
    };
    let mut next = NextNotice { player, before: before.totals, start: 0 };
    while let Some(notice) = h.read_record(0, next) {
        next.start = notice.index + 1;
        h.insurance_notice(unit, player, notice.index as i64 + 2, i64::from(notice.shown));
    }
}

/// Resolve the source once and keep tile and unit order. Adding contacts
/// only retains arena entries and prepends links. Neither can run a callback.
pub(super) fn find_contacts_in(world: &mut crate::World, unit: u64) {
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
    let source = Layer::read(world, unit, 0);
    for tx in floor(x - radius)..=floor(x + radius) {
        for ty in floor(y - radius)..=floor(y + radius) {
            let Some(tile) = world.map().and_then(|m| m.tile(i64::from(tx as u32), i64::from(ty as u32))) else {
                continue;
            };
            for handle in tile.unit_snapshot() {
                let other = rec::complex_handle_in(world, handle);
                if other == 0 || other == unit {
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
    fn read(world: &crate::World, unit: u64, selected: u64) -> Self {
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
pub fn find_contacts<H: CuHost + ?Sized>(h: &mut H, unit: u64) {
    h.record(crate::units::cu_records::Trace::FindContacts, unit, 0, 0, 0, &mut [0.; 4]);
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
        fn find_placement(&mut self, p: &crate::units::cu_cargo::Placement, m: &mut [[f32; 4]; 4]) -> bool {
            p.find(self.world_owner(), m)
        }
    }

    impl CuHost for Game<'_> {
        fn world_owner(&self) -> &dyn crate::world::game_hooks::GameWorld {
            self.owner
        }

        fn pm_set_location(&mut self, unit: u64, m: &[[f32; 4]; 4]) -> bool {
            crate::units::uc_body::EditTarget::Direct(unit).set_transform_in(self.world_owner(), *m).is_some()
        }

        fn set_unit_transformation(&mut self, _unit: u64, target: u64, m: &[[f32; 4]; 4]) {
            crate::units::u12a_small::set_transformation(self, target, m, true);
        }

        fn ballistic_pitch(&mut self, unit: u64, to: [f32; 3]) -> bool {
            let (from, stats) = crate::units::rec::with_unit_in(self.world_owner(), unit, |u| {
                let m = &u.physical_model.location.m;
                ([m[0][3], m[1][3], m[2][3]], crate::ids::StatsHandle::opt_u64(u.unit.mStats))
            })
            .unwrap_or_default();
            crate::units::uu_fill::ballistic_pitch(
                &mut crate::units::uu_line::game::Game::for_owner(self.world_owner()),
                unit,
                stats,
                from,
                to,
            )
            .0
        }

        fn line_blocked(&mut self, unit: u64, x: i64, y: i64) -> bool {
            use crate::units::uu_adapt::{line_blocked_in, LineOrigin};
            line_blocked_in(self.world_owner(), LineOrigin::Unit(unit), [x as i32, y as i32])
        }

        fn unload_cargo_at(&mut self, unit: u64, index: i64, location: &[[f32; 4]; 4]) -> u64 {
            crate::units::cu_cargo::unload_cargo_at(self, unit, index as u32 as i64, location)
        }

        fn line_from_blocked(&mut self, units: [u64; 2]) -> bool {
            crate::units::uu_line::line_blocked_for(self.world_owner(), units[1], units[0])
        }
    }

    /// Safe typed `UnloadCargoAt(index, location)` entry point.
    pub fn unload_cargo_at_matrix(
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: u64,
        index: i64,
        location: &[[f32; 4]; 4],
    ) -> u64 {
        crate::units::cu_cargo::unload_cargo_at(&mut Game { owner }, unit, index as u32 as i64, location)
    }

    /// Safe typed `UnloadCargoByID(id, location)` entry point.
    pub fn unload_cargo_by_id_matrix(
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: u64,
        id: i64,
        location: &[[f32; 4]; 4],
    ) -> u64 {
        crate::units::cu_world::unload_cargo_by_id(&mut Game { owner }, unit, id, location)
    }

    /// Removing the built flag does not update sight, load buttons or send local input.
    pub fn clear_built(owner: &dyn crate::world::game_hooks::GameWorld, unit: u64) {
        Completion { part: unit, phase: PartPhase::Clear, update_sight: false, load_buttons: false }.run(owner, None);
    }

    /// The creation or launch visual can replace the complex link. Resolve
    /// that link when starting completion, then follow the built parts list.
    pub(crate) fn complete_spawned(owner: &dyn crate::world::game_hooks::GameWorld, unit: u64) {
        Completion { part: unit, phase: PartPhase::ResolveComplex, update_sight: false, load_buttons: true }
            .run(owner, None);
    }

    pub(crate) fn complete_building(
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: u64,
        update_sight: bool,
        load_buttons: bool,
    ) {
        Completion { part: unit, phase: PartPhase::Inspect, update_sight, load_buttons }.run(owner, None);
    }

    /// Research may change the unit. Check media and start the completed
    /// parts walk against the live building after research has returned.
    pub(in crate::units) fn complete_researched(
        owner: &dyn crate::world::game_hooks::GameWorld,
        site: (u64, u64),
        target_type: i32,
    ) {
        let (player, building) = site;
        Completion { part: building, phase: PartPhase::Inspect, update_sight: true, load_buttons: true }
            .run(owner, Some((player, target_type)));
    }

    pub fn set_built(
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: u64,
        built: bool,
        update_sight: bool,
        load_buttons: bool,
    ) {
        if built {
            complete_building(owner, unit, update_sight, load_buttons);
        } else {
            clear_built(owner, unit);
        }
    }
}

#[cfg(test)]
#[path = "cu_recorder.rs"]
mod recorder;

#[cfg(test)]
#[path = "cu_body_tests.rs"]
mod tests;

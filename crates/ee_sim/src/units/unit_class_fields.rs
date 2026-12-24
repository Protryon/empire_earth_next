//! `EEUnitClass`'s plain members as a Rust record the C++ class derives from (R5b.4, the twenty-seventh round):
//! `class EEUnitClass : public UReferenceCounter, public EeUnitsUnitClassFields` (ee/EEUnit.h), as the units'
//! records of unit_fields.rs. The fields keep their C++ names and types (`c_long`/`c_ulong` are the C++ `long`/
//! `unsigned long` on every data model) and their order; `air_traffic_type` and `commands` (+0x28, +0x3c in the
//! original, between the names and the research list) come first, then the block from `cruise_altitude` (+0x11c)
//! to `is_paratrooper_bomber` (+0x326). The unused members `mIsMediaLoaded`, `mB329` and
//! `mS32A` are gone.
//!
//! The constructor's copies from the database row (`EEUnitClassRecord`, ee_data's generated record) are [`fill`]:
//! the original's statements in order, with what the C++ looks up elsewhere (the tech tree's epoch, the calamity
//! technology, the animal id) passed in [`EeUnitsUnitClassFillIn`] and the patrol action found in the class's
//! Rust script (script.rs).

use crate::game_ids::ResourceType;
use crate::game_ids::TerrainType;
use crate::unit_ids::EEUnitActionID;
use crate::unit_ids::{AiKind, Domains, EEUnitCategory, UnitKinds};
use ee_data::generated::specs_gen::records::EEUnitClassRecord;

pub use crate::world::unit_class_fields::EeUnitsUnitClassFields;

/// What the constructor looks up outside the row before [`fill`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeUnitsUnitClassFillIn {
    /// the constructor's first argument
    pub is_complex: i32,
    /// the row's technology is in the tech tree: its node's epoch wins over the row's
    pub has_tech_node: bool,
    pub tech_epoch: i32,
    /// one of the research technologies is a kind-5 (calamity) technology
    pub has_calamity_powers: bool,
    /// `EEAnimal::Find(unit type)` found a record: its animal id (else `NO_ANIMAL`)
    pub has_animal: bool,
    pub animal_id: i32,
    /// Whether the AI script provides GetNextPatrolPoint.
    pub has_patrol_action: bool,
}

const UNIT_TYPE_GUARD_TOWER_PALEO: u32 = ee_data::known::unit::B_GUARD_TOWER_PALEO as u32;
const UNIT_TYPE_AMB_STARFISH3: u32 = ee_data::known::unit::AMB_STARFISH3 as u32;
const UNIT_TYPE_GUARD_TOWER_DIGITAL: u32 = ee_data::known::unit::B_GUARD_TOWER_DIGITAL as u32;
const UNIT_TYPE_GUARD_TOWER_SPACE: u32 = ee_data::known::unit::B_GUARD_TOWER_SPACE as u32;
const UNIT_TYPE_SPACE_TURRET: u32 = ee_data::known::unit::B_SPACE_TURRET as u32;
const UNIT_TYPE_GUARD_TOWER_PALISADES: u32 = ee_data::known::unit::B_GUARD_TOWER_PALISADES as u32;
const UNIT_TYPE_GUARD_TOWER_BAMBOO: u32 = ee_data::known::unit::B_GUARD_TOWER_BAMBOO as u32;
const UNIT_TYPE_MISSILE_BASE: u32 = ee_data::known::unit::X_MISSILE_BASE as u32;
const UNIT_TYPE_CP_MISSILE_BASE: u32 = ee_data::known::unit::CP_MISSILE_BASE as u32;
const UNIT_TYPE_RES_SHARK: u32 = ee_data::known::unit::RES_SHARK as u32;
const UNIT_TYPE_RES_DOLPHIN: u32 = ee_data::known::unit::RES_DOLPHIN as u32;
const UNIT_TYPE_PATH_POINT: u32 = ee_data::known::unit::PATHPOINT as u32;
const UNIT_TYPE_AIRPORT: u32 = ee_data::known::unit::B_AIRPORT as u32;
const UNIT_TYPE_PILLBOX: u32 = ee_data::known::unit::X_PILLBOX as u32;
const UNIT_TYPE_PROPHET: u32 = ee_data::known::unit::PROPHET as u32;

/// the command that makes a class change behaviour, and the patrol command
const COMMAND_BEHAVIOR: u32 = 0x1d;
const COMMAND_PATROL: u32 = 0x12;

pub(super) fn has_patrol_action(script: &crate::units::script::Script) -> bool {
    script.actions.contains_key(&EEUnitActionID::kActionGetNextPatrolPoint)
}

/// the largest line of sight (0x447ac8)
const MAX_LINE_OF_SIGHT: f32 = 32.0;
/// the default firing arc (20 degrees)
const DEFAULT_FIRING_ARC: f32 = 0.349_065_87;
/// degrees to radians (the original's constant)
const DEGREES_TO_RADIANS: f32 = 0.017_453_292;

fn flag(b: u8) -> bool {
    b != 0
}

/// A `[u8; 4]` field of the row (the generator's form of a field no table names) as the C++ `int32_t`.
fn raw_i32(b: [u8; 4]) -> i32 {
    i32::from_ne_bytes(b)
}

/// The C++ `(long)` of a float: truncation toward zero (in range; the original's out-of-range conversion is UB).
#[allow(clippy::cast_possible_truncation)]
fn trunc(f: f32) -> i32 {
    f as i32
}

/// Safe byte-backed reader for [`EEUnitClassRecord`] fields using `offset_of!`.
#[derive(Clone, Copy)]
struct ByteRecord<'a>(&'a [u8; ee_data::tables::EE_DATA_OBJECT_RECORD]);

impl ByteRecord<'_> {
    #[inline]
    fn i32_at(self, off: usize) -> i32 {
        i32::from_ne_bytes(self.0[off..off + 4].try_into().unwrap())
    }
    #[inline]
    fn f32_at(self, off: usize) -> f32 {
        f32::from_ne_bytes(self.0[off..off + 4].try_into().unwrap())
    }
    #[inline]
    fn u8_at(self, off: usize) -> u8 {
        self.0[off]
    }
    #[inline]
    fn b4_at(self, off: usize) -> [u8; 4] {
        self.0[off..off + 4].try_into().unwrap()
    }
}

macro_rules! fill_fields_body {
    ($i32:ident, $f32:ident, $u8:ident, $b4:ident, $input:ident) => {{
        let mut f = EeUnitsUnitClassFields {
            is_complex: $input.is_complex,
            category: EEUnitCategory::from_id($i32!(category) as u32)
                .expect("only a row of a category becomes a class"),
            unit_type: $i32!(unit_type) as u32,
            resource_type: ResourceType::new($i32!(resource_type)),
            family: $i32!(family) as u32,
            l208: raw_i32($b4!(unused_unit_group)),
            l294: raw_i32($b4!(unused_selection_value)),
            technology: $i32!(technology),
            min_range: $f32!(min_range),
            range: $f32!(range),
            line_of_sight: $f32!(line_of_sight),
            ..EeUnitsUnitClassFields::default()
        };
        if f.line_of_sight > MAX_LINE_OF_SIGHT {
            f.line_of_sight = MAX_LINE_OF_SIGHT;
        }
        f.area_effect = $f32!(area_effect);
        let scale = $f32!(scale);
        f.scale = if scale > 0.0001 { scale } else { 0.0 };
        f.acceleration = $f32!(acceleration);
        f.max_velocity = $f32!(max_velocity);
        f.f138 = 0.0;
        f.max_angular_velocity = $f32!(max_angular_velocity);
        f.angular_acceleration = $f32!(angular_acceleration);
        f.turret_max_angular_velocity = $f32!(turret_max_angular_velocity);
        f.resource_amount = trunc($f32!(resource_amount));
        f.carry_amount = trunc($f32!(carry_amount));
        f.work_rate = trunc($f32!(work_rate));
        f.gather_times = [
            trunc($f32!(wood_gather_time)),
            trunc($f32!(stone_gather_time)),
            trunc($f32!(gold_gather_time)),
            trunc($f32!(iron_gather_time)),
            trunc($f32!(hunt_gather_time)),
            trunc($f32!(forage_gather_time)),
            trunc($f32!(farm_gather_time)),
        ];
        f.reload_time = trunc($f32!(reload_time) * 1000.0);
        f.facing_offset = $f32!(facing_offset);
        let firing_arc = $f32!(firing_arc);
        f.firing_arc = if firing_arc == 0.0 { DEFAULT_FIRING_ARC } else { firing_arc };
        f.weapon = $i32!(weapon);
        let attack = $i32!(attack);
        f.attack = attack;
        f.armor = [
            $i32!(shock_armor),
            $i32!(arrow_armor),
            $i32!(pierce_armor),
            $i32!(gun_armor),
            $i32!(laser_armor),
            $i32!(missile_armor),
        ];
        // an int32 product (the original's `int` multiply), then widened
        f.flight_time = $i32!(flight_time).wrapping_mul(1000);
        f.leadership = $i32!(leadership);
        f.max_object_carry = $i32!(max_object_carry);
        f.rotting_time = trunc($f32!(rotting_time) * 1000.0);
        f.build_time_scale = 1.0;
        f.cost_scale = 1.0;
        f.area_effect_scale = 1.0;
        f.ammo_type = $i32!(ammo_type);
        f.repair_rate = $i32!(repair_rate);
        f.hit_points = $i32!(hit_points);
        f.combat_reaction = 0;
        f.is_player_placeable = flag($u8!(is_player_placeable));
        f.is_vital = flag($u8!(is_vital));
        f.tile_size = $i32!(tile_size);
        f.water_kind = $i32!(water_kind);
        f.load_range = $f32!(load_range);
        f.unload_range = $f32!(unload_range);
        f.can_cross_forest = flag($u8!(can_cross_forest));
        let t = &mut f.terrain_types;
        t[TerrainType::LAND.index()] = flag($u8!(can_move_on_land));
        t[TerrainType::DEEP_WATER.index()] = flag($u8!(can_move_on_deep_water));
        t[TerrainType::ROCK.index()] = flag($u8!(can_move_on_rock));
        t[3] = flag($u8!(can_move_on_terrain_type_3));
        t[TerrainType::MUD.index()] = flag($u8!(can_move_on_mud));
        t[TerrainType::SNOW.index()] = flag($u8!(can_move_on_land));
        t[TerrainType::ROUGH_GRASS.index()] = flag($u8!(can_move_on_rough_grass));
        t[7] = flag($u8!(can_move_on_terrain_type_7));
        t[TerrainType::PAVEMENT.index()] = flag($u8!(can_move_on_pavement));
        t[TerrainType::CLIFF.index()] = flag($u8!(can_move_on_cliffs));
        t[TerrainType::SHALLOW_WATER.index()] = flag($u8!(can_move_on_shallow_water));
        t[TerrainType::SAND.index()] = flag($u8!(can_move_on_sand));
        t[TerrainType::SPACE.index()] = flag($u8!(can_move_in_space));
        t[TerrainType::FOREST.index()] = flag($u8!(can_cross_forest));
        f.is_decoration = flag($u8!(is_decoration));
        f.fires_broadside = flag($u8!(fires_broadside));
        f.can_fire_over_walls = flag($u8!(can_fire_over_walls));
        f.can_attack_ground = flag($u8!(can_attack_ground));
        f.is_melee = flag($u8!(is_melee));
        f.can_disband = flag($u8!(can_disband));
        f.is_scenario_selectable = flag($u8!(is_scenario_selectable));
        f.is_enabled = flag($u8!(is_enabled));
        f.faces_camera = flag($u8!(faces_camera));
        f.fires_while_moving = flag($u8!(fires_while_moving));
        f.can_fly = flag($u8!(can_fly));
        f.b2fa = flag($u8!(unused_flag_6));
        f.builds_on_elevation = flag($u8!(builds_on_elevation));
        f.transport_capacity = $i32!(transport_capacity);
        f.weight = $i32!(transport_size);
        f.pitches_with_terrain = flag($u8!(pitches_with_terrain));
        f.rolls_with_terrain = flag($u8!(rolls_with_terrain));
        f.upgrades_area_effect = flag($u8!(can_upgrade_area_effect));
        f.upgrades_arrow_armor = flag($u8!(can_upgrade_arrow_armor));
        f.upgrades_gun_armor = flag($u8!(can_upgrade_gun_armor));
        f.upgrades_missile_armor = flag($u8!(can_upgrade_missile_armor));
        f.upgrades_range = flag($u8!(can_upgrade_range));
        f.upgrades_laser_armor = flag($u8!(can_upgrade_laser_armor));
        f.upgrades_pierce_armor = flag($u8!(can_upgrade_pierce_armor));
        f.upgrades_repair = flag($u8!(can_upgrade_repair));
        f.upgrades_shock_armor = flag($u8!(can_upgrade_shock_armor));
        f.f19c = f32::from_ne_bytes($b4!(unused_defaulted_value));
        if f.f19c == 0.0 {
            f.f19c = -20.0;
        }
        f.max_roll = $f32!(max_roll);
        f.cruise_altitude = $f32!(cruise_altitude);
        f.target_search_interval = $i32!(target_search_interval);
        f.name_string_id = $i32!(name_string_id);
        f.healing_points = $i32!(healing_points);
        f.regeneration = $i32!(regeneration);
        f.can_enter_air_transports = flag($u8!(can_enter_air_transports));
        f.can_enter_land_transports = flag($u8!(can_enter_land_transports));
        f.can_enter_sea_transports = flag($u8!(can_enter_sea_transports));
        f.can_enter_space_transports = f.can_enter_sea_transports;
        f.can_enter_fortresses = flag($u8!(can_enter_fortresses));
        f.selection_size = $f32!(selection_size);
        f.l170 = f32::from_ne_bytes($b4!(unused_shadow_offset));
        f.shadow_scale = $f32!(shadow_scale);
        f.outer_collision_sphere = $f32!(outer_collision_sphere);
        f.inner_collision_sphere = $f32!(inner_collision_sphere);
        f.is_collidable = flag($u8!(is_collidable));
        f.ammunition = $i32!(ammunition);
        f.uses_ammunition = flag($u8!(uses_ammunition));
        f.is_affected_by_gravity = flag($u8!(is_affected_by_gravity));
        f.shoots_high = flag($u8!(shoots_high));
        f.l284 = raw_i32($b4!(unused_reference));
        f.l180 = raw_i32($b4!(unused_value));
        f.missile_delay_time = trunc($f32!(missile_delay_time) * 1000.0);
        f.launch_pitch = $f32!(launch_pitch) * DEGREES_TO_RADIANS;
        f.can_set_rally_point = flag($u8!(can_set_rally_point));
        f.ai_kind = AiKind::new($i32!(ai_kind));
        f.counter_kind1 = AiKind::new($i32!(counter_kind_1));
        f.counter_kind2 = AiKind::new($i32!(counter_kind_2));
        f.counter_kind3 = AiKind::new($i32!(counter_kind_3));
        f.b305 = flag($u8!(unused_ground_flag));
        f.is_gaia_placeable = flag($u8!(is_gaia_placeable));
        f.converts_buildings = false;
        f.converts_priests = false;
        f.conversion_resistance = $f32!(conversion_resistance);
        #[allow(clippy::cast_precision_loss)]
        let rate = $i32!(conversion_rate) as f32;
        f.conversion_rate = rate * 0.01;
        f.slope_speed_penalty = $f32!(slope_speed_penalty);
        f.bob_height = $f32!(bob_height);
        f.bob_pitch = $f32!(bob_pitch) * DEGREES_TO_RADIANS;
        f.is_cloakable = flag($u8!(is_cloakable));
        f.cloak_radius = $i32!(cloak_radius);
        f.is_expansion_unit = flag($u8!(is_expansion_unit));
        f.can_enter_carriers = flag($u8!(can_enter_carriers));
        f.can_enter_airports = flag($u8!(can_enter_airports));
        f.mini_map_color = $i32!(mini_map_color);
        f.air_traffic_type = $i32!(air_traffic_type);
        f.is_deletable = flag($u8!(is_deletable));
        f.wonder_bonus = $i32!(wonder_bonus);
        f.wonder_unit_set = $i32!(wonder_unit_set);
        f.is_inactive = flag($u8!(is_inactive));
        f.is_defense_unit = flag($u8!(is_defense_unit));
        f.is_attack_unit = flag($u8!(is_attack_unit));
        f.power_regeneration = $i32!(power_regeneration);
        f.power = $i32!(power);
        f.heal_threshold = $f32!(heal_threshold);
        f.heal_range = $f32!(heal_range);
        f.heal_delay = $f32!(heal_delay);
        f.min_conversion_time = $i32!(min_conversion_time);
        f.skips_line_of_fire_check = false;
        f.has_special_attack = flag($u8!(has_special_attack));
        let ty = f.unit_type;
        f.is_tower = ty == UNIT_TYPE_GUARD_TOWER_PALEO
            || (ty > UNIT_TYPE_AMB_STARFISH3
                && (ty <= UNIT_TYPE_GUARD_TOWER_DIGITAL
                    || ty == UNIT_TYPE_GUARD_TOWER_SPACE
                    || ty == UNIT_TYPE_SPACE_TURRET
                    || ty == UNIT_TYPE_GUARD_TOWER_PALISADES
                    || ty == UNIT_TYPE_GUARD_TOWER_BAMBOO));
        f.domains = domains(f.category, ty, f.is_tower);
        if ty == UNIT_TYPE_RES_SHARK || ty == UNIT_TYPE_RES_DOLPHIN {
            f.is_collidable = false;
        }
        f.animal_id = if $input.has_animal { $input.animal_id } else { $crate::world::unit_class_fields::NO_ANIMAL };
        f.influence = $i32!(influence);
        if f.influence == 0 && attack > 0 {
            f.influence = 1;
        }
        f.can_garrison = flag($u8!(can_garrison));
        f.garrison_capacity = $i32!(garrison_capacity);
        f.initial_garrison_count = $i32!(initial_garrison_count);
        f.garrison_technology = $i32!(garrison_technology);
        f.garrison_bonus = $f32!(garrison_bonus);
        f.epoch = if $input.has_tech_node { $input.tech_epoch } else { $i32!(epoch) };
        f.has_calamity_powers = $input.has_calamity_powers;
        let cat = f.category;
        f.is_projectile = cat == EEUnitCategory::kUnitCategoryProjectile
            || cat == EEUnitCategory::kUnitCategoryBomb
            || cat == EEUnitCategory::kUnitCategoryMissile
            || cat == EEUnitCategory::kUnitCategoryTorpedo;
        f.area_effect_templates = [
            $i32!(area_effect_template_0),
            $i32!(area_effect_template_1),
            $i32!(area_effect_template_2),
            $i32!(area_effect_template_3),
        ];
        f.overlap_unit_set = $i32!(overlap_unit_set);
        f.kind_flags = kind_flags(&f);
        f.friendly_damage_factor = $f32!(friendly_damage_factor);
        f.b2d1 = true;
        f.blocks_tile = flag($u8!(blocks_tile));
        f.commands = [
            $i32!(command_0) as u32,
            $i32!(command_1) as u32,
            $i32!(command_2) as u32,
            $i32!(command_3) as u32,
            $i32!(command_4) as u32,
            $i32!(command_5) as u32,
            $i32!(command_6) as u32,
            $i32!(command_7) as u32,
            $i32!(command_8) as u32,
        ];
        // the first eight commands only, as the original's loops
        f.can_change_behavior = f.commands[..8].contains(&COMMAND_BEHAVIOR);
        f.can_patrol = f.commands[..8].contains(&COMMAND_PATROL) && $input.has_patrol_action;
        f.is_obstacle = flag($u8!(is_obstacle));
        f.is_tree = f.resource_type == ResourceType::WOOD;
        f
    }};
}

/// The constructor's plain stores from `row` (0x22f317), in the original's order where one store reads another.
/// The four flags `CreateUnitClasses` sets afterwards (`is_medic`, `is_flare`, `is_booby_trap`,
/// `is_paratrooper_bomber`) start false here (the original left them unset until then).
#[must_use]
pub fn fill(row: &EEUnitClassRecord, input: &EeUnitsUnitClassFillIn) -> EeUnitsUnitClassFields {
    macro_rules! r_i32 {
        ($field:ident) => {
            row.$field
        };
    }
    macro_rules! r_f32 {
        ($field:ident) => {
            row.$field
        };
    }
    macro_rules! r_u8 {
        (unused_flag_6) => {
            row.unused_flag_6[0]
        };
        (unused_ground_flag) => {
            row.unused_ground_flag[0]
        };
        ($field:ident) => {
            row.$field
        };
    }
    macro_rules! r_b4 {
        ($field:ident) => {
            row.$field
        };
    }
    fill_fields_body!(r_i32, r_f32, r_u8, r_b4, input)
}

/// Safe byte-slice variant of [`fill`] reading from an owned object record.
#[must_use]
pub fn fill_from_bytes(
    bytes: &[u8; ee_data::tables::EE_DATA_OBJECT_RECORD],
    input: &EeUnitsUnitClassFillIn,
) -> EeUnitsUnitClassFields {
    let br = ByteRecord(bytes);
    macro_rules! b_i32 {
        ($field:ident) => {
            br.i32_at(core::mem::offset_of!(EEUnitClassRecord, $field))
        };
    }
    macro_rules! b_f32 {
        ($field:ident) => {
            br.f32_at(core::mem::offset_of!(EEUnitClassRecord, $field))
        };
    }
    macro_rules! b_u8 {
        ($field:ident) => {
            br.u8_at(core::mem::offset_of!(EEUnitClassRecord, $field))
        };
    }
    macro_rules! b_b4 {
        ($field:ident) => {
            br.b4_at(core::mem::offset_of!(EEUnitClassRecord, $field))
        };
    }
    fill_fields_body!(b_i32, b_f32, b_u8, b_b4, input)
}

/// The movement domains by category (towers and the missile bases are land buildings).
fn domains(cat: EEUnitCategory, ty: u32, is_tower: bool) -> Domains {
    let mut d = Domains::NONE;
    if matches!(
        cat,
        EEUnitCategory::kUnitCategoryLand
            | EEUnitCategory::kUnitCategoryLandCitizen
            | EEUnitCategory::kUnitCategoryLandPriest
            | EEUnitCategory::kUnitCategoryLandTransport
            | EEUnitCategory::kUnitCategoryLandMilitaryHero
    ) || (cat == EEUnitCategory::kUnitCategoryBuilding
        && (is_tower || ty == UNIT_TYPE_MISSILE_BASE || ty == UNIT_TYPE_CP_MISSILE_BASE))
    {
        d = Domains::LAND;
    }
    if matches!(
        cat,
        EEUnitCategory::kUnitCategoryAirplane
            | EEUnitCategory::kUnitCategoryHelicopter
            | EEUnitCategory::kUnitCategoryHelicopterTransport
            | EEUnitCategory::kUnitCategoryHelicopterPriest
            | EEUnitCategory::kUnitCategoryAirAnimal
    ) {
        d |= Domains::AIR;
    }
    if matches!(
        cat,
        EEUnitCategory::kUnitCategoryNaval
            | EEUnitCategory::kUnitCategoryNavalCitizen
            | EEUnitCategory::kUnitCategoryLand8
            | EEUnitCategory::kUnitCategorySubmergedNaval
            | EEUnitCategory::kUnitCategoryNavalPriest
            | EEUnitCategory::kUnitCategoryNavalTransport
            | EEUnitCategory::kUnitCategoryNavalBuilding
            | EEUnitCategory::kUnitCategorySeaAnimal
    ) {
        d |= Domains::SEA;
    }
    if matches!(
        cat,
        EEUnitCategory::kUnitCategorySpaceship
            | EEUnitCategory::kUnitCategorySpaceTransport
            | EEUnitCategory::kUnitCategorySpaceBuilding
            | EEUnitCategory::kUnitCategoryPlanetSpaceship
    ) {
        d |= Domains::SPACE;
    }
    d
}

/// The kind flags: the category's kind, then the transports the class may enter.
fn kind_flags(f: &EeUnitsUnitClassFields) -> UnitKinds {
    let ty = f.unit_type;
    let mut k = match f.category {
        EEUnitCategory::kUnitCategoryAmbient => {
            if ty == UNIT_TYPE_PATH_POINT {
                UnitKinds::PATH_POINT
            } else {
                UnitKinds::NONE
            }
        }
        EEUnitCategory::kUnitCategoryLandCitizen => UnitKinds::CITIZEN,
        EEUnitCategory::kUnitCategoryNavalCitizen => UnitKinds::NAVAL_CITIZEN,
        EEUnitCategory::kUnitCategoryBuilding
        | EEUnitCategory::kUnitCategoryBuilding19
        | EEUnitCategory::kUnitCategoryNavalBuilding
        | EEUnitCategory::kUnitCategoryMiningBuilding
        | EEUnitCategory::kUnitCategoryGate
        | EEUnitCategory::kUnitCategorySpaceBuilding => {
            if f.is_tower
                || ty == UNIT_TYPE_MISSILE_BASE
                || ty == UNIT_TYPE_CP_MISSILE_BASE
                || ((f.category == EEUnitCategory::kUnitCategoryNavalBuilding
                    || f.category == EEUnitCategory::kUnitCategorySpaceBuilding)
                    && f.air_traffic_type != 0)
                || ty == UNIT_TYPE_AIRPORT
                || ty == UNIT_TYPE_PILLBOX
            {
                UnitKinds::MILITARY
            } else {
                UnitKinds::BUILDING
            }
        }
        EEUnitCategory::kUnitCategoryAirplane
        | EEUnitCategory::kUnitCategoryNaval
        | EEUnitCategory::kUnitCategoryLand
        | EEUnitCategory::kUnitCategoryHelicopter
        | EEUnitCategory::kUnitCategoryLand8
        | EEUnitCategory::kUnitCategorySubmergedNaval
        | EEUnitCategory::kUnitCategoryLand15
        | EEUnitCategory::kUnitCategoryLandMilitaryHero
        | EEUnitCategory::kUnitCategorySpaceship
        | EEUnitCategory::kUnitCategoryPlanetSpaceship => {
            if f.range > f.line_of_sight {
                UnitKinds::LONG_RANGE | UnitKinds::MILITARY
            } else {
                UnitKinds::MILITARY
            }
        }
        EEUnitCategory::kUnitCategoryLandPriest
        | EEUnitCategory::kUnitCategoryNavalPriest
        | EEUnitCategory::kUnitCategoryHelicopterPriest => {
            if ty == UNIT_TYPE_PROPHET {
                UnitKinds::MILITARY
            } else {
                UnitKinds::PRIEST
            }
        }
        EEUnitCategory::kUnitCategoryBuildingPriest => UnitKinds::BUILDING | UnitKinds::PRIEST,
        EEUnitCategory::kUnitCategoryLandTransport => UnitKinds::LAND_TRANSPORT,
        EEUnitCategory::kUnitCategoryFortress => UnitKinds::FORTRESS,
        EEUnitCategory::kUnitCategoryHelicopterTransport => UnitKinds::HELICOPTER_TRANSPORT,
        EEUnitCategory::kUnitCategoryNavalTransport => UnitKinds::NAVAL_TRANSPORT,
        EEUnitCategory::kUnitCategorySpaceTransport => UnitKinds::SPACE_TRANSPORT,
        EEUnitCategory::kUnitCategoryResource => UnitKinds::RESOURCE,
        _ => UnitKinds::NONE,
    };
    if f.can_enter_air_transports {
        k |= UnitKinds::CAN_ENTER_AIR_TRANSPORTS;
    }
    if f.can_enter_land_transports {
        k |= UnitKinds::CAN_ENTER_LAND_TRANSPORTS;
    }
    if f.can_enter_sea_transports {
        k |= UnitKinds::CAN_ENTER_SEA_TRANSPORTS;
    }
    if f.can_enter_fortresses {
        k |= UnitKinds::CAN_ENTER_FORTRESSES;
    }
    if f.can_enter_space_transports {
        k |= UnitKinds::CAN_ENTER_SPACE_TRANSPORTS;
    }
    k
}

#[cfg(test)]
#[path = "unit_class_fields_tests.rs"]
mod tests;

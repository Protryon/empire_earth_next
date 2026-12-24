use super::*;
use crate::game_ids::TerrainType;
use crate::unit_ids::EEUnitActionID;
use ee_data::known;

/// a zeroed row (every field of the generated record is an integer, float or byte array)
fn row() -> EEUnitClassRecord {
    Default::default()
}

fn input() -> EeUnitsUnitClassFillIn {
    EeUnitsUnitClassFillIn { is_complex: 1, ..EeUnitsUnitClassFillIn::default() }
}

#[test]
fn a_zero_row_takes_the_constructors_defaults() {
    let f = fill(&row(), &input());
    assert_eq!(f.is_complex, 1);
    assert_eq!(f.scale, 0.0);
    assert_eq!(f.firing_arc.to_bits(), 0.349_065_87f32.to_bits());
    assert_eq!(f.f19c, -20.0);
    assert_eq!((f.build_time_scale, f.cost_scale, f.area_effect_scale), (1.0, 1.0, 1.0));
    assert_eq!(f.animal_id, 1000);
    assert!(f.b2d1);
    // category 0 (ambient), type 0: no kind, no domain; resource 0 is not wood
    assert_eq!((f.kind_flags, f.domains, f.is_tree), (UnitKinds::NONE, Domains::NONE, false));
    assert!(!f.is_medic && !f.is_flare && !f.is_booby_trap && !f.is_paratrooper_bomber);
}

#[test]
fn the_rows_numbers_convert_as_the_original() {
    let mut r = row();
    r.line_of_sight = 40.0;
    r.range = 33.0;
    r.scale = 0.0001;
    r.reload_time = 1.5;
    r.flight_time = 3;
    r.rotting_time = 0.0025;
    r.missile_delay_time = 2.9999;
    r.resource_amount = -7.9;
    r.conversion_rate = 35;
    r.launch_pitch = 90.0;
    r.bob_pitch = 180.0;
    r.unused_defaulted_value = 4.5f32.to_ne_bytes();
    r.unused_shadow_offset = 0.25f32.to_ne_bytes();
    r.unused_unit_group = (-2i32).to_ne_bytes();
    r.family = -1;
    r.category = EEUnitCategory::kUnitCategoryLand as i32;
    r.wood_gather_time = 4.9;
    r.forage_gather_time = 6.0;
    r.farm_gather_time = 7.0;
    let f = fill(&r, &input());
    assert_eq!(f.line_of_sight, 32.0);
    // the range against the clamped line of sight
    assert_eq!(f.kind_flags, UnitKinds::LONG_RANGE | UnitKinds::MILITARY);
    assert_eq!(f.scale, 0.0);
    assert_eq!(f.reload_time, 1500);
    assert_eq!(f.flight_time, 3000);
    assert_eq!(f.rotting_time, 2);
    assert_eq!(f.missile_delay_time, 2999);
    assert_eq!(f.resource_amount, -7);
    assert_eq!(f.conversion_rate.to_bits(), (35.0f32 * 0.01).to_bits());
    assert_eq!(f.launch_pitch.to_bits(), (90.0f32 * 0.017_453_292).to_bits());
    assert_eq!(f.bob_pitch.to_bits(), (180.0f32 * 0.017_453_292).to_bits());
    assert_eq!(f.f19c, 4.5);
    assert_eq!(f.l170, 0.25);
    assert_eq!(f.l208, -2);
    // an unsigned long from an int32: sign-extended
    assert_eq!(f.family, u32::MAX);
    assert_eq!(f.domains, Domains::LAND);
    // wood, stone, gold, iron, hunt, forage, farm
    assert_eq!(f.gather_times, [4, 0, 0, 0, 0, 6, 7]);
}

/// A mod's table may name a line of units that the game has no name for: the class keeps its number.
#[test]
fn an_unknown_line_of_units_keeps_its_number() {
    let mut r = row();
    r.ai_kind = 4000;
    r.counter_kind_1 = -3;
    r.counter_kind_3 = i32::MAX;
    let f = fill(&r, &input());
    assert_eq!(f.ai_kind.number(), 4000);
    assert_eq!([f.counter_kind1, f.counter_kind2, f.counter_kind3].map(AiKind::number), [-3, 0, i32::MAX]);
}

#[test]
fn the_terrain_table_copies_land_into_snow() {
    let mut r = row();
    r.can_move_on_land = 1;
    r.can_cross_forest = 1;
    r.can_move_in_space = 2;
    let f = fill(&r, &input());
    assert!(
        f.terrain_types[0] && f.terrain_types[TerrainType::SNOW.index()] && f.terrain_types[14] && f.can_cross_forest
    );
    // a byte other than 0/1 is true
    assert!(f.terrain_types[TerrainType::SPACE.index()]);
    assert_eq!(f.terrain_types.iter().filter(|b| **b).count(), 4);
}

#[test]
fn towers_buildings_and_transports() {
    let mut r = row();
    r.category = EEUnitCategory::kUnitCategoryBuilding as i32;
    r.unit_type = known::unit::B_GUARD_TOWER_DIGITAL.raw().into();
    r.can_enter_sea_transports = 1;
    let f = fill(&r, &input());
    assert!(f.is_tower);
    assert_eq!(f.domains, Domains::LAND);
    // the sea flag also sets the space one
    assert!(f.can_enter_space_transports);
    assert_eq!(
        f.kind_flags,
        UnitKinds::MILITARY | UnitKinds::CAN_ENTER_SEA_TRANSPORTS | UnitKinds::CAN_ENTER_SPACE_TRANSPORTS
    );
    r.unit_type = (known::unit::AMB_STARFISH3).raw() as i32;
    let f = fill(&r, &input());
    assert!(!f.is_tower);
    assert_eq!(f.domains, Domains::NONE);
    // a naval building with air traffic is military
    r.category = EEUnitCategory::kUnitCategoryNavalBuilding as i32;
    r.air_traffic_type = 2;
    r.can_enter_sea_transports = 0;
    let f = fill(&r, &input());
    assert_eq!((f.kind_flags, f.domains, f.air_traffic_type), (UnitKinds::MILITARY, Domains::SEA, 2));
    r.air_traffic_type = 0;
    assert_eq!(fill(&r, &input()).kind_flags, UnitKinds::BUILDING);
    // the prophet is military, other priests are priests
    r.category = EEUnitCategory::kUnitCategoryLandPriest as i32;
    r.unit_type = known::unit::PROPHET.raw().into();
    assert_eq!(fill(&r, &input()).kind_flags, UnitKinds::MILITARY);
    r.unit_type = 1;
    assert_eq!(fill(&r, &input()).kind_flags, UnitKinds::PRIEST);
    r.category = EEUnitCategory::kUnitCategoryTorpedo as i32;
    let f = fill(&r, &input());
    assert!(f.is_projectile);
    assert_eq!(f.kind_flags, UnitKinds::NONE);
    r.category = EEUnitCategory::kUnitCategoryAmbient as i32;
    r.unit_type = known::unit::PATHPOINT.raw().into();
    assert_eq!(fill(&r, &input()).kind_flags, UnitKinds::PATH_POINT);
    r.unit_type = known::unit::RES_DOLPHIN.raw().into();
    r.is_collidable = 1;
    assert!(!fill(&r, &input()).is_collidable);
    r.unit_type = known::unit::A_CATALINA.raw().into();
    assert!(fill(&r, &input()).has_role(ee_data::unit_roles::Role::EntersNavyYards));
}

#[test]
fn the_lookups_passed_in_and_the_influence() {
    let mut r = row();
    r.epoch = 4;
    r.attack = 3;
    // wood
    r.resource_type = 3;
    let mut i = input();
    assert_eq!(fill(&r, &i).epoch, 4);
    i.has_tech_node = true;
    i.tech_epoch = 9;
    i.has_animal = true;
    i.animal_id = 17;
    i.has_calamity_powers = true;
    let f = fill(&r, &i);
    assert_eq!((f.epoch, f.animal_id, f.has_calamity_powers), (9, 17, true));
    // no influence and an attack: 1
    assert_eq!(f.influence, 1);
    assert!(f.is_tree);
    r.influence = 5;
    assert_eq!(fill(&r, &i).influence, 5);
}

struct OneScript;
impl crate::units::script::ScriptSource for OneScript {
    fn read(&mut self, name: &[u8]) -> Option<Vec<u8>> {
        (name == b"ucf_test_patrol").then(|| b"GetNextPatrolPoint\n{\n}\n".to_vec())
    }
}

#[test]
fn behaviour_and_patrol_from_the_first_eight_commands() {
    let mut r = row();
    r.command_8 = COMMAND_BEHAVIOR as i32;
    r.command_7 = COMMAND_PATROL as i32;
    let f = fill(&r, &input());
    // the ninth command is not looked at; patrol needs the script's action
    assert!(!f.can_change_behavior);
    assert!(!f.can_patrol);
    assert_eq!(f.commands[8], COMMAND_BEHAVIOR);
    let mut scripts = crate::units::script::Scripts::default();
    let name = b"ucf_test_patrol";
    let (_, script) =
        scripts.get_or_publish(name, Some(crate::units::script::prepare_script(name, &mut OneScript))).unwrap();
    assert!(script.actions.contains_key(&EEUnitActionID::kActionGetNextPatrolPoint));
    let f = fill(&r, &EeUnitsUnitClassFillIn { has_patrol_action: has_patrol_action(script), ..input() });
    assert!(f.can_patrol);
    r.command_0 = COMMAND_BEHAVIOR as i32;
    assert!(fill(&r, &input()).can_change_behavior);
}

#[test]
fn fill_populates_hit_points_and_fields() {
    let mut r = row();
    r.hit_points = 250;
    let out = fill(&r, &input());
    assert_eq!(out.hit_points, 250);
}

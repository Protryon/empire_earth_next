//! The db table classes' records (`src/Empire Earth/Database`): each on-disk record as the text compiler writes it, and
//! its copy into the class's plain members (`EeData*Fields`).
//!
//! The record structs are the record layouts' source: `tools/eedata` reads them (overlay.py `RUST_STRUCTS`) into
//! specs.json, so their field names are the record members' (the text's column names) and a one-byte flag is a `u8`
//! (any byte the file holds; the C++'s `bool` copies took it as nonzero).
//!
//! The game keeps the objects, their vectors and media (`EEMedia`); a loader reads each record's bytes as its `Db*`
//! record (`from_bytes`, `SIZE` bytes) and copies it with the `*_fields` functions here.
#![allow(non_snake_case)]

/// `kHeightEpsilon`: a percentage's factor.
const PERCENT: f32 = 0.01;

// ---- EEAnimal (db\dbanimals)

/// One record of dbanimals (`EEAnimalRecord`, 272 bytes).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct DbAnimal {
    /// The row name (the game never reads it; the text's label).
    pub label: [u8; 100],
    /// The database row id (not read).
    pub unused_database_id: i32,
    pub animal_id: i32,
    pub unit_type: i32,
    pub min_herd_size: i32,
    pub max_herd_size: i32,
    pub breeds: u8,
    /// Seconds (the class keeps milliseconds), as every interval below.
    pub min_birth_interval: i32,
    pub max_birth_interval: i32,
    pub has_leader: u8,
    pub unused_flag1: u8,
    /// Four values the class lists when positive (nothing reads the list).
    pub unused_list_value1: i32,
    pub unused_list_value2: i32,
    pub unused_list_value3: i32,
    pub unused_list_value4: i32,
    pub unused_is_predator: u8,
    pub unused_factor: f32,
    pub min_hunt_interval: i32,
    pub max_hunt_interval: i32,
    pub min_roam_margin: i32,
    pub max_roam_margin: i32,
    pub min_graze_time: i32,
    pub max_graze_time: i32,
    pub unused_is_flightless: u8,
    pub is_predator: u8,
    pub unused_fights_back: u8,
    pub has_parental_vengeance: u8,
    pub has_group_attack: u8,
    pub has_group_flee: u8,
    pub newborn_growth: f32,
    pub growth_step: f32,
    pub grow_interval: i32,
    pub herd_radius: i32,
    pub min_rest_interval: i32,
    pub max_rest_interval: i32,
    pub unused_predator_flee_chance: i32,
    pub min_follow_interval: i32,
    pub max_follow_interval: i32,
    /// The media table index of the animal's graphics (negative: none).
    pub media: i32,
    /// Up to three sounds' media indices (negative: none).
    pub sound1: i32,
    pub sound2: i32,
    pub sound3: i32,
    pub _gapF4: [u8; 0x1c],
}

const _: () = assert!(core::mem::size_of::<DbAnimal>() == 272);

/// `EEAnimal`'s plain members, in the class's order (`include/ee/EEAnimal.h`: the class's base).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeDataAnimalFields {
    pub f28: f32,
    pub l2c: i32,
    pub newborn_growth: f32,
    pub growth_step: f32,
    pub unit_type: i32,
    pub animal_id: i32,
    pub min_herd_size: i32,
    pub max_herd_size: i32,
    pub min_birth_interval: i32,
    pub max_birth_interval: i32,
    pub min_hunt_interval: i32,
    pub max_hunt_interval: i32,
    pub min_territory_margin: i32,
    pub max_territory_margin: i32,
    pub min_graze_time: i32,
    pub max_graze_time: i32,
    pub herd_radius: i32,
    pub grow_interval: i32,
    pub min_rest_interval: i32,
    pub max_rest_interval: i32,
    pub min_follow_interval: i32,
    pub max_follow_interval: i32,
    pub has_parental_vengeance: bool,
    pub has_group_attack: bool,
    pub has_group_flee: bool,
    pub b83: bool,
    pub b84: bool,
    pub breeds: bool,
    pub is_predator: bool,
    pub has_leader: bool,
    pub b88: bool,
    pub b89: bool,
}

/// The media an animal record names, for the media store to load: negative for none.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeDataAnimalMedia {
    pub media: i32,
    pub sounds: [i32; 3],
    /// The list values (`mL04`: the positive ones go in, in order).
    pub list: [i32; 4],
}

/// Seconds to the class's milliseconds (the C++'s `int` product, wrapping).
fn ms(seconds: i32) -> i32 {
    seconds.wrapping_mul(1000)
}

/// `EEAnimal::Load`'s copy of a record.
pub fn animal_fields(r: &DbAnimal) -> (EeDataAnimalFields, EeDataAnimalMedia) {
    let fields = EeDataAnimalFields {
        f28: r.unused_factor,
        l2c: r.unused_predator_flee_chance,
        newborn_growth: r.newborn_growth,
        growth_step: r.growth_step,
        unit_type: r.unit_type,
        animal_id: r.animal_id,
        min_herd_size: r.min_herd_size,
        max_herd_size: r.max_herd_size,
        min_birth_interval: ms(r.min_birth_interval),
        max_birth_interval: ms(r.max_birth_interval),
        min_hunt_interval: ms(r.min_hunt_interval),
        max_hunt_interval: ms(r.max_hunt_interval),
        min_territory_margin: r.min_roam_margin,
        max_territory_margin: r.max_roam_margin,
        min_graze_time: ms(r.min_graze_time),
        max_graze_time: ms(r.max_graze_time),
        herd_radius: r.herd_radius,
        grow_interval: ms(r.grow_interval),
        min_rest_interval: ms(r.min_rest_interval),
        max_rest_interval: ms(r.max_rest_interval),
        min_follow_interval: ms(r.min_follow_interval),
        max_follow_interval: ms(r.max_follow_interval),
        has_parental_vengeance: r.has_parental_vengeance != 0,
        has_group_attack: r.has_group_attack != 0,
        has_group_flee: r.has_group_flee != 0,
        b83: r.unused_fights_back != 0,
        b84: r.unused_is_flightless != 0,
        breeds: r.breeds != 0,
        is_predator: r.is_predator != 0,
        has_leader: r.has_leader != 0,
        b88: r.unused_flag1 != 0,
        b89: r.unused_is_predator != 0,
    };
    let media = EeDataAnimalMedia {
        media: r.media,
        sounds: [r.sound1, r.sound2, r.sound3],
        list: [r.unused_list_value1, r.unused_list_value2, r.unused_list_value3, r.unused_list_value4],
    };
    (fields, media)
}

// ---- EEUnitBehavior and EEToHitTable (db\dbunitbehavior, db\dbweapontohit)

/// One record of dbunitbehavior (`EEUnitBehaviorRecord`, 124 bytes).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct DbUnitBehavior {
    /// The row name (the game never reads it; the text's label).
    pub label: [u8; 100],
    /// The database row id (not read).
    pub unused_database_id: i32,
    /// Negative: no behaviour in this row.
    pub index: i32,
    pub can_move_freely: u8,
    pub can_pursue_past_initial_contact_los: u8,
    pub can_target_enemies: u8,
    pub returns_to_initial_contact_location: u8,
    pub can_flee: u8,
    pub melee_can_move_freely: u8,
    pub ranged_can_move_freely: u8,
    pub _gap73: [u8; 0x09],
}

const _: () = assert!(core::mem::size_of::<DbUnitBehavior>() == 124);

/// `EEUnitBehavior`'s members, in the class's order (`include/ee/EEUnitBehavior.h`: the class's base).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeDataUnitBehaviorFields {
    pub can_move_freely: bool,
    pub melee_can_move_freely: bool,
    pub ranged_can_move_freely: bool,
    pub can_pursue_past_initial_contact_los: bool,
    pub can_target_enemies: bool,
    pub returns_to_initial_contact_location: bool,
    pub can_flee: bool,
}

/// `EEUnitBehavior::Load`'s copy of a record: `None` for a row with a negative index (the table keeps NULL there).
pub fn unit_behavior_fields(r: &DbUnitBehavior) -> Option<EeDataUnitBehaviorFields> {
    (r.index >= 0).then_some(EeDataUnitBehaviorFields {
        can_move_freely: r.can_move_freely != 0,
        melee_can_move_freely: r.melee_can_move_freely != 0,
        ranged_can_move_freely: r.ranged_can_move_freely != 0,
        can_pursue_past_initial_contact_los: r.can_pursue_past_initial_contact_los != 0,
        can_target_enemies: r.can_target_enemies != 0,
        returns_to_initial_contact_location: r.returns_to_initial_contact_location != 0,
        can_flee: r.can_flee != 0,
    })
}

/// One record of dbweapontohit (`EEToHitRecord`, 132 bytes): one weapon kind's row of the to-hit table.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct DbToHit {
    /// The row name (the game never reads it; the text's label).
    pub label: [u8; 100],
    /// The database row id (not read).
    pub unused_database_id: i32,
    /// The 0-based row index (not read).
    pub unused_index: i32,
    /// Hundredths, per target kind.
    pub percents: [i32; 6],
}

const _: () = assert!(core::mem::size_of::<DbToHit>() == 132);

/// `EEToHitTable::Load`'s row: each percentage times `kHeightEpsilon`.
pub fn to_hit_factors(r: &DbToHit) -> [f32; 6] {
    r.percents.map(|p| p as f32 * PERCENT)
}

// ---- EEStartingResources (db\dbstartingresources)

/// One record of dbstartingresources (`EEStartingResourcesRecord`, 132 bytes).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct DbStartingResources {
    /// The row name (the game never reads it; the text's label).
    pub label: [u8; 100],
    /// The database row id (not read).
    pub unused_database_id: i32,
    /// Negative: the row is skipped.
    pub index: i32,
    pub name_id: i32,
    pub food: i32,
    pub wood: i32,
    pub stone: i32,
    pub gold: i32,
    pub iron: i32,
}

const _: () = assert!(core::mem::size_of::<DbStartingResources>() == 132);

/// `EEStartingResources`' members (`include/ee/EEStartingResources.h`: the class's base).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeDataStartingResourcesFields {
    /// Food, wood, stone, gold, iron.
    pub amounts: [i32; 5],
    /// The preset's name string id.
    pub name_id: i32,
}

/// `EEStartingResources::Load`'s copy of a record: `None` for a skipped row.
pub fn starting_resources_fields(r: &DbStartingResources) -> Option<EeDataStartingResourcesFields> {
    (r.index >= 0).then_some(EeDataStartingResourcesFields {
        amounts: [r.food, r.wood, r.stone, r.gold, r.iron].map(|a| a),
        name_id: r.name_id,
    })
}

// ---- EEUCUpgradeTable (db\dbupgrade)

/// One record of dbupgrade (`EEUCUpgradeRecord`, 240 bytes): a unit class's upgrade steps and costs.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct DbUpgrade {
    /// The row name (the game never reads it; the text's label).
    pub label: [u8; 100],
    pub attack_step: f32,
    pub hit_points_step: f32,
    pub speed_step: f32,
    pub range_step: f32,
    pub shock_armor_step: f32,
    pub arrow_armor_step: f32,
    pub pierce_armor_step: f32,
    pub gun_armor_step: f32,
    pub laser_armor_step: f32,
    pub missile_armor_step: f32,
    pub flight_time_step: f32,
    pub leadership_step: f32,
    pub area_effect_step: f32,
    pub transport_step: f32,
    pub attack_cost: f32,
    pub hit_points_cost: f32,
    pub speed_cost: f32,
    pub range_cost: f32,
    pub shock_armor_cost: f32,
    pub arrow_armor_cost: f32,
    pub pierce_armor_cost: f32,
    pub gun_armor_cost: f32,
    pub laser_armor_cost: f32,
    pub missile_armor_cost: f32,
    pub flight_time_cost: f32,
    pub leadership_cost: f32,
    pub repair_cost: f32,
    pub area_effect_cost: f32,
    pub transport_cost: f32,
    pub max_level: i32,
    pub unused1: i32,
    /// Negative: no entry.
    pub index: i32,
    pub unused2: i32,
    pub unused3: i32,
    pub has_repair_step: u8,
}

const _: () = assert!(core::mem::size_of::<DbUpgrade>() == 240);

/// `EEUCUpgradeFactor`: one upgraded value.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeDataUpgradeFactor {
    pub scale: f32,
    pub offset: f32,
}

/// `EEUCUpgradeTable`'s members (`include/ee/EEUCUpgradeTable.h`: the class's base).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeDataUpgradeFields {
    pub factors: [EeDataUpgradeFactor; 16],
    pub max_level: i32,
}

/// The constructor's entry: every factor of scale 1 and offset 0, max level 0.
pub fn upgrade_default() -> EeDataUpgradeFields {
    EeDataUpgradeFields { factors: [EeDataUpgradeFactor { scale: 1.0, offset: 0.0 }; 16], max_level: 0 }
}

/// `EEUCUpgradeTable::Load`'s copy: each factor's cost as its scale and its step as its offset, in the class's factor
/// order; the repair factor (12) takes 1 or 0 by the record's flag as its offset, and factor 13 keeps the default (the
/// original stored element 12 twice). `None` for a row with a negative index.
pub fn upgrade_fields(r: &DbUpgrade) -> Option<EeDataUpgradeFields> {
    if r.index < 0 {
        return None;
    }
    let mut f = upgrade_default();
    f.max_level = r.max_level;
    let pairs = [
        (0, r.area_effect_cost, r.area_effect_step),
        (1, r.attack_cost, r.attack_step),
        (2, r.arrow_armor_cost, r.arrow_armor_step),
        (3, r.gun_armor_cost, r.gun_armor_step),
        (4, r.laser_armor_cost, r.laser_armor_step),
        (5, r.missile_armor_cost, r.missile_armor_step),
        (6, r.pierce_armor_cost, r.pierce_armor_step),
        (7, r.shock_armor_cost, r.shock_armor_step),
        (8, r.flight_time_cost, r.flight_time_step),
        (9, r.hit_points_cost, r.hit_points_step),
        (10, r.leadership_cost, r.leadership_step),
        (11, r.range_cost, r.range_step),
        (14, r.speed_cost, r.speed_step),
        (15, r.transport_cost, r.transport_step),
    ];
    for (i, scale, offset) in pairs {
        f.factors[i] = EeDataUpgradeFactor { scale, offset };
    }
    // `has_repair_step == true`: the byte compared with 1
    f.factors[12] =
        EeDataUpgradeFactor { scale: r.repair_cost, offset: if r.has_repair_step == 1 { 1.0 } else { 0.0 } };
    Some(f)
}

// ---- EEColorTable (db\dbcolortable)

/// One record of dbcolortable (`EEColorTableRecord`, 168 bytes): a player's colours.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct DbColor {
    /// The row name (the game never reads it; the text's label).
    pub label: [u8; 100],
    /// The database row id (not read).
    pub unused_database_id: i32,
    /// The 0-based row index (not read).
    pub unused_index: i32,
    pub color_red: f32,
    pub color_green: f32,
    pub color_blue: f32,
    pub color2_red: f32,
    pub color2_green: f32,
    pub color2_blue: f32,
    pub color4_red: f32,
    pub color4_green: f32,
    pub color4_blue: f32,
    pub _gap90: [u8; 0x18],
}

const _: () = assert!(core::mem::size_of::<DbColor>() == 168);

/// `EEColorTable`'s four colours (red, green, blue): `color`, `mColor2`, `mDarkColor`, `mColor4`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeDataPlayerColors {
    pub colors: [[f32; 3]; 4],
}

/// The share of the second colour the dark shade keeps.
const DARK_SHADE: f32 = 0.6;

/// `EEColorTable::Load`'s copy: the main, second and fourth colours, and the second at 60% as the dark shade.
pub fn player_colors(r: &DbColor) -> EeDataPlayerColors {
    let second = [r.color2_red, r.color2_green, r.color2_blue];
    EeDataPlayerColors {
        colors: [
            [r.color_red, r.color_green, r.color_blue],
            second,
            second.map(|c| c * DARK_SHADE),
            [r.color4_red, r.color4_green, r.color4_blue],
        ],
    }
}

// ---- EEAIUnitTargetingTable (db\dbaiunittargeting)

/// One record of dbaiunittargeting (`EEAIUnitTargetingRecord`, 160 bytes): one row of the AI's targeting weights.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct DbAiTargeting {
    /// The row name (the game never reads it; the text's label).
    pub label: [u8; 100],
    /// The database row id (not read).
    pub unused_database_id: i32,
    /// The 0-based row index (not read).
    pub unused_index: i32,
    pub attacker_bonus: i32,
    pub unused_weight: i32,
    pub in_range_bonus: i32,
    pub faster_target_bonus: i32,
    pub stronger_target_bonus: i32,
    pub preferred_unit_type: i32,
    pub to_hit_weight: i32,
    pub proximity_weight: i32,
    pub immobile_target_bonus: i32,
    pub unused1: i32,
    pub unused2: i32,
    pub unused3: i32,
    pub max_value: i32,
}

const _: () = assert!(core::mem::size_of::<DbAiTargeting>() == 160);

/// `EEAIUnitTargetingTable::Load`'s row of ten values, in the table's order.
pub fn ai_targeting_row(r: &DbAiTargeting) -> [i32; 10] {
    [
        r.attacker_bonus,
        r.unused_weight,
        r.in_range_bonus,
        r.faster_target_bonus,
        r.stronger_target_bonus,
        r.preferred_unit_type,
        r.to_hit_weight,
        r.proximity_weight,
        r.immobile_target_bonus,
        r.max_value,
    ]
    .map(|v| v)
}

// ---- EETerrainTypeTable (db\dbterraintype)

/// One record of dbterraintype (`EETerrainTypeRecord`, 128 bytes).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct DbTerrainType {
    /// The row name (the game never reads it; the text's label).
    pub label: [u8; 100],
    /// The database row id (not read).
    pub unused_database_id: i32,
    pub id: i32,
    pub first_color: i32,
    pub last_color: i32,
    pub name_id: i32,
    pub unused_palette_index: i32,
    pub is_in_editor: u8,
}

const _: () = assert!(core::mem::size_of::<DbTerrainType>() == 128);

/// `EETerrainTypeTable`'s members from `id` (`include/ee/EEDatabaseTables.h`: the class's base).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeDataTerrainTypeFields {
    /// The map's colour set of the type (EEMap sets it; not from the record).
    pub color_set_id: i32,
    pub id: i32,
    pub first_color: i32,
    pub last_color: i32,
    pub name_id: i32,
    pub l18: i32,
    pub is_in_editor: bool,
}

/// `EETerrainTypeTable::Load`'s copy of a record (the unused palette index is kept as `l18`).
pub fn terrain_type_fields(r: &DbTerrainType) -> EeDataTerrainTypeFields {
    EeDataTerrainTypeFields {
        color_set_id: 0,
        id: r.id,
        first_color: r.first_color,
        last_color: r.last_color,
        name_id: r.name_id,
        l18: r.unused_palette_index,
        is_in_editor: r.is_in_editor != 0,
    }
}

#[test]
fn a_terrain_type_keeps_its_palette_index_as_l18() {
    let mut r = DbTerrainType::zeroed();
    (r.id, r.first_color, r.last_color, r.name_id, r.unused_palette_index, r.is_in_editor) = (3, 10, 20, 900, 7, 1);
    let f = terrain_type_fields(&r);
    assert_eq!((f.id, f.first_color, f.last_color, f.name_id, f.l18, f.is_in_editor), (3, 10, 20, 900, 7, true));
    assert_eq!(core::mem::offset_of!(DbTerrainType, is_in_editor), 0x7c);
}

// ---- EEGameVariant (db\dbgamevariant)

/// One record of dbgamevariant (`EEGameVariantData`, 276 bytes): ten (factor, unit set) pairs and the variant's
/// other factors.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct DbGameVariant {
    /// The row name (the game never reads it; the text's label).
    pub label: [u8; 100],
    /// The database row id (not read).
    pub unused_database_id: i32,
    /// Negative: the row is skipped.
    pub index: i32,
    pub factor0: f32,
    pub set0: i32,
    pub factor1: f32,
    pub set1: i32,
    pub factor2: f32,
    pub set2: i32,
    pub factor3: f32,
    pub set3: i32,
    pub factor4: f32,
    pub set4: i32,
    pub factor5: f32,
    pub set5: i32,
    pub factor6: f32,
    pub set6: i32,
    pub factor7: f32,
    pub set7: i32,
    pub factor8: f32,
    pub set8: i32,
    pub factor9: f32,
    pub set9: i32,
    pub deposit_factor: f32,
    pub epoch_cost_factor: f32,
    pub work_time_factor: f32,
    pub morale_bonus: i32,
    /// The name's string id.
    pub name_id: i32,
    pub first_epoch_cost_factor: f32,
    pub second_epoch_cost_factor: f32,
    pub cost_set_factor: f32,
    pub cost_set: i32,
    pub earthquake_damage_factor: f32,
    /// Zero in every record; not copied.
    pub unused1: i32,
    pub unused2: i32,
    pub unused3: i32,
    pub unused4: i32,
    pub unused5: i32,
    pub unused6: i32,
    pub unused7: i32,
    pub unused8: i32,
    pub unused9: i32,
    pub unused10: i32,
    pub selectable: u8,
    pub unused11: i32,
}

const _: () = assert!(core::mem::size_of::<DbGameVariant>() == 276);

/// `EEGameVariant`'s members (`include/ee/EEGameVariant.h`: the class's base).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeDataGameVariantFields {
    /// The (set, factor) pairs' factors.
    pub factors: [f32; 10],
    pub deposit_factor: f32,
    pub epoch_cost_factor: f32,
    pub work_time_factor: f32,
    pub first_epoch_cost_factor: f32,
    pub second_epoch_cost_factor: f32,
    pub cost_set_factor: f32,
    pub earthquake_damage_factor: f32,
    /// The pairs' unit sets (`gUnitSetManager` ids; > 0: used).
    pub sets: [i32; 10],
    pub index: i32,
    pub morale_bonus: i32,
    pub name_id: i32,
    pub cost_set: i32,
    pub selectable: bool,
}

/// `EEGameVariant::Load`'s copy of a record: `None` for a skipped row.
pub fn game_variant_fields(r: &DbGameVariant) -> Option<EeDataGameVariantFields> {
    (r.index >= 0).then_some(EeDataGameVariantFields {
        factors: [
            r.factor0, r.factor1, r.factor2, r.factor3, r.factor4, r.factor5, r.factor6, r.factor7, r.factor8,
            r.factor9,
        ],
        deposit_factor: r.deposit_factor,
        epoch_cost_factor: r.epoch_cost_factor,
        work_time_factor: r.work_time_factor,
        first_epoch_cost_factor: r.first_epoch_cost_factor,
        second_epoch_cost_factor: r.second_epoch_cost_factor,
        cost_set_factor: r.cost_set_factor,
        earthquake_damage_factor: r.earthquake_damage_factor,
        sets: [r.set0, r.set1, r.set2, r.set3, r.set4, r.set5, r.set6, r.set7, r.set8, r.set9].map(|s| s),
        index: r.index,
        morale_bonus: r.morale_bonus,
        name_id: r.name_id,
        cost_set: r.cost_set,
        selectable: r.selectable != 0,
    })
}

#[test]
fn a_game_variant_splits_its_pairs() {
    let mut r = DbGameVariant::zeroed();
    (r.index, r.factor0, r.set0, r.factor9, r.set9, r.cost_set, r.selectable) = (1, 0.5, 3, 2.0, 7, 12, 1);
    r.earthquake_damage_factor = 0.25;
    let f = game_variant_fields(&r).unwrap();
    assert_eq!((f.factors[0], f.factors[9], f.sets[0], f.sets[9]), (0.5, 2.0, 3, 7));
    assert_eq!((f.index, f.cost_set, f.selectable, f.earthquake_damage_factor), (1, 12, true, 0.25));
    r.index = -1;
    assert_eq!(game_variant_fields(&r), None);
    assert_eq!(core::mem::offset_of!(DbGameVariant, selectable), 0x10c);
}

// ---- Names in records

/// A name read out of a record's fixed byte field (up to its first NUL).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EeDataName(pub Vec<u8>);

impl EeDataName {
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }
}

/// The name in `field`: up to its first NUL, or all of it.
fn name_of_field(field: &[u8]) -> EeDataName {
    let length = field.iter().position(|&b| b == 0).unwrap_or(field.len());
    EeDataName(field[..length].to_vec())
}

// ---- EETerrainTable and EECliffTerrainTable (db\dbterrain, db\dbcliffterrain)

/// One record of dbterrain after its lead string, the texture file name (`EETerrainRecord`, 204 bytes).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct DbTerrain {
    /// The terrain's name (the class's: the random map scripts name a terrain by it, spaces removed).
    pub name: [u8; 0x68],
    /// Negative: an unused row (`EETerrainTable::Get` returns NULL).
    pub id: i32,
    pub texture_id: i32,
    /// The name's string id.
    pub name_id: i32,
    pub texture_tile_coverage: i32,
    pub terrain_type: i32,
    /// The texture grid: columns x rows textures, the file name numbered `_1` .. `_n`.
    pub columns: i32,
    pub rows: i32,
    pub is_water: u8,
    pub has_alpha: u8,
    pub is_in_editor: u8,
    pub color_type: i32,
    /// Three ranges of ambient unit classes, [first, last] (both nonzero: used).
    pub first: [u32; 3],
    pub last: [u32; 3],
    pub ambient_unit_chance: i32,
    pub water_animation_period: i32,
    pub water_depth: i32,
    /// The colour, 0..255 a component.
    pub red: i32,
    pub green: i32,
    pub blue: i32,
    pub _gapBC: [u8; 0x0f],
    pub is_ambients_only: u8,
}

const _: () = assert!(core::mem::size_of::<DbTerrain>() == 204);

/// `EETerrainTable`'s members from the record (`include/ee/EEDatabaseTables.h`: the class's base).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeDataTerrainFields {
    pub water_animation_period: i32,
    pub texture_id: i32,
    pub id: i32,
    pub name_id: i32,
    pub texture_tile_coverage: i32,
    pub terrain_type: i32,
    pub columns: i32,
    pub rows: i32,
    /// -1 in an empty terrain.
    pub color_type: i32,
    pub ambient_unit_chance: i32,
    pub water_depth: i32,
    pub is_water: bool,
    pub is_in_editor: bool,
    pub has_alpha: bool,
    pub is_ambients_only: bool,
}

impl EeDataTerrainFields {
    /// File numbers run from one to this product. Invalid grids have no files.
    pub fn texture_count(&self) -> i32 {
        if self.columns > 0 && self.rows > 0 {
            self.columns.checked_mul(self.rows).unwrap_or(0)
        } else {
            0
        }
    }

    /// The renderer allocates the same grid that the media loader enumerates.
    pub fn texture_size(&self) -> [u32; 2] {
        if self.texture_count() > 0 {
            [self.columns as u32, self.rows as u32]
        } else {
            [0, 0]
        }
    }
}

/// What a terrain record gives the loader besides its plain members.
#[derive(Clone, Debug, Default)]
pub struct EeDataTerrainExtra {
    pub name: EeDataName,
    /// The colour, a component each in 0..1.
    pub color: [f32; 3],
    /// The ambient unit class ranges ([first, last], used when both are nonzero).
    pub first: [u32; 3],
    pub last: [u32; 3],
}

/// The constructor's members: all zero, colour type -1.
pub fn terrain_default() -> EeDataTerrainFields {
    EeDataTerrainFields { color_type: -1, ..Default::default() }
}

/// `EETerrainTable::Load`'s copy of a record's plain members.
pub fn terrain_fields(r: &DbTerrain) -> EeDataTerrainFields {
    EeDataTerrainFields {
        water_animation_period: r.water_animation_period,
        texture_id: r.texture_id,
        id: r.id,
        name_id: r.name_id,
        texture_tile_coverage: r.texture_tile_coverage,
        terrain_type: r.terrain_type,
        columns: r.columns,
        rows: r.rows,
        color_type: r.color_type,
        ambient_unit_chance: r.ambient_unit_chance,
        water_depth: r.water_depth,
        is_water: r.is_water != 0,
        is_in_editor: r.is_in_editor != 0,
        has_alpha: r.has_alpha != 0,
        is_ambients_only: r.is_ambients_only != 0,
    }
}

/// `EETerrainTable::Load`'s copy of a record's other members (beside [`terrain_fields`]): the name, colour and unit
/// class ranges.
pub fn terrain_extra(r: &DbTerrain) -> EeDataTerrainExtra {
    let component = |c: i32| c as f32 / 255.0;
    EeDataTerrainExtra {
        name: name_of_field(&r.name),
        color: [component(r.red), component(r.green), component(r.blue)],
        first: r.first,
        last: r.last,
    }
}

/// A terrain texture's file: `name` numbered `_n` before its extension (the last `.`), or after it without one.
pub fn terrain_texture_file(name: &[u8], n: i32) -> Vec<u8> {
    let number = format!("_{n}");
    match name.iter().rposition(|&b| b == b'.') {
        Some(dot) => [&name[..dot], number.as_bytes(), &name[dot..]].concat(),
        None => [name, number.as_bytes()].concat(),
    }
}

/// One record of dbcliffterrain (`EECliffTerrainRecord`, 124 bytes).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct DbCliffTerrain {
    pub name: [u8; 0x68],
    /// Negative: no cliff terrain in this row (the table keeps NULL).
    pub index: i32,
    /// The terrains of the cliff's faces, first to last.
    pub first_terrain: i32,
    pub last_terrain: i32,
    pub unused_value: i32,
    pub unused_flag: u8,
}

const _: () = assert!(core::mem::size_of::<DbCliffTerrain>() == 124);

/// `EECliffTerrainTable`'s plain members (`include/ee/EEDatabaseTables.h`: the class's base).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeDataCliffTerrainFields {
    pub first_terrain: i32,
    pub last_terrain: i32,
    pub l1c: i32,
    pub b20: bool,
}

/// `EECliffTerrainTable::Load`'s copy of a record: `None` for a row with a negative index.
pub fn cliff_terrain_fields(r: &DbCliffTerrain) -> Option<EeDataCliffTerrainFields> {
    (r.index >= 0).then_some(EeDataCliffTerrainFields {
        first_terrain: r.first_terrain,
        last_terrain: r.last_terrain,
        l1c: r.unused_value,
        b20: r.unused_flag != 0,
    })
}

/// `EECliffTerrainTable::Load`'s name of a record (beside [`cliff_terrain_fields`]).
pub fn cliff_terrain_name(r: &DbCliffTerrain) -> EeDataName {
    name_of_field(&r.name)
}

// ---- EEButtonObject (db\dbbuttons)

/// One record of dbbuttons (`EEButtonRecord`, 224 bytes): a button image's texture and its cell.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct DbButton {
    /// The row name (the game never reads it; the text's label).
    pub label: [u8; 100],
    /// The texture file (the class's name).
    pub file_name: [u8; 0x68],
    /// Below 50: the texture has alpha.
    pub id: i32,
    /// The cell in the texture's grid of 41-texel cells.
    pub row: i32,
    pub column: i32,
    pub position: i32,
    pub hot_key: i32,
}

const _: () = assert!(core::mem::size_of::<DbButton>() == 224);

/// `EEButtonObject`'s members from the record (`include/ee/EEButtonObject.h`: the class's base).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeDataButtonFields {
    pub position: i32,
    pub hot_key_index: i32,
    pub column: i32,
    pub row: i32,
    pub id: i32,
}

/// `EEButtonObject::Load`'s copy of a record.
pub fn button_fields(r: &DbButton) -> EeDataButtonFields {
    EeDataButtonFields { position: r.position, hot_key_index: r.hot_key, column: r.column, row: r.row, id: r.id }
}

/// `EEButtonObject::Load`'s texture file name of a record (beside [`button_fields`]).
pub fn button_file_name(r: &DbButton) -> EeDataName {
    name_of_field(&r.file_name)
}

// ---- the damage tables (db\dbfamily)

/// The damage columns of a dbfamily row (`EE_COMBAT_DAMAGE_COLUMNS`).
const DAMAGE_COLUMNS: usize = 0x44;

/// One record of dbfamily (`EEDamageTableRecord`, 380 bytes): a unit family's damage percentages by attack kind.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct DbDamageTable {
    /// The row name (the game never reads it; the text's label).
    pub label: [u8; 100],
    /// The database row id (not read).
    pub unused_database_id: i32,
    /// The 0-based row index (not read).
    pub unused_index: i32,
    /// Percent, scaled by `kHeightEpsilon` into the damage table's row.
    pub damage: [i32; DAMAGE_COLUMNS],
}

const _: () = assert!(core::mem::size_of::<DbDamageTable>() == 380);

// ---- EESoundObject (db\dbsounds)

/// One record of dbsounds after its lead string, the sample's file (`EESoundRecord`, 132 bytes).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct DbSound {
    /// The row name (the game never reads it; the text's label).
    pub label: [u8; 100],
    /// The database row id (not read).
    pub unused_database_id: i32,
    /// The 0-based row index (not read).
    pub unused_index: i32,
    pub max_instances: i32,
    pub category: i32,
    pub unused_priority: i32,
    pub looping: u8,
    /// Percent (the class keeps a factor).
    pub volume: i32,
    pub _gap80: [u8; 4],
}

const _: () = assert!(core::mem::size_of::<DbSound>() == 132);

/// `EESoundObject`'s members from the record (`include/ee/EESoundObject.h`: the class's base).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeDataSoundFields {
    pub volume: f32,
    pub max_instances: i32,
    pub category: i32,
    pub l24: i32,
    pub looping: bool,
}

/// `EESoundObject::LoadTable`'s copy of a record (the volume's percent times 0.01).
pub fn sound_fields(r: &DbSound) -> EeDataSoundFields {
    EeDataSoundFields {
        volume: r.volume as f32 * PERCENT,
        max_instances: r.max_instances,
        category: r.category,
        l24: r.unused_priority,
        looping: r.looping != 0,
    }
}

// ---- EEGraphicEffect (db\dbgfxeffects)

/// One record of dbgfxeffects (`EEGraphicEffectRecord`, 232 bytes).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct DbGraphicEffect {
    /// The row name (the game never reads it; the text's label).
    pub label: [u8; 100],
    /// The database row id (not read).
    pub unused_database_id: i32,
    /// Above 0: a real record (the table keeps NULL for the others).
    pub id: i32,
    pub kind: i32,
    pub tag_point_kind: i32,
    /// The media table index of the effect's graphic (none: a random one of its kind).
    pub media_index: i32,
    pub start_size: f32,
    pub height: f32,
    pub alpha: f32,
    pub time1: i32,
    pub time2: i32,
    pub duration: i32,
    pub int_param1: i32,
    pub int_param2: i32,
    pub int_param3: i32,
    /// Three follow-on effects, by table index (out of the table: none).
    pub linked_effect_index1: i32,
    pub linked_effect_index2: i32,
    pub linked_effect_index3: i32,
    pub name_string_id: i32,
    pub param1: f32,
    pub param2: f32,
    pub param3: f32,
    pub param4: f32,
    pub param5: f32,
    pub param6: f32,
    pub param7: f32,
    pub param8: f32,
    pub param9: f32,
    pub param10: f32,
    pub param11: f32,
    pub emit_position_spread: f32,
    pub flag1: u8,
    pub flag2: u8,
    pub is_scenario_listed: u8,
    pub is_emit_flat: u8,
    pub ends_with_unit_or_duration: u8,
    pub detail_level: i32,
}

const _: () = assert!(core::mem::size_of::<DbGraphicEffect>() == 232);

/// `EEGraphicEffect`'s members from the record (`include/ee/EEGraphicEffect.h`: the class's third base).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeDataGraphicEffectFields {
    pub size: f32,
    pub start_size: f32,
    pub alpha: f32,
    pub param1: f32,
    pub param2: f32,
    pub param3: f32,
    pub param4: f32,
    pub param5: f32,
    pub param6: f32,
    pub param7: f32,
    pub param8: f32,
    pub param9: f32,
    pub param10: f32,
    pub param11: f32,
    pub emit_position_spread: f32,
    pub kind: i32,
    pub tag_point_kind: i32,
    pub id: u32,
    pub int_param1: i32,
    pub int_param2: i32,
    pub int_param3: i32,
    pub time1: u32,
    pub time2: i32,
    pub duration: u32,
    pub name_string_id: i32,
    pub detail_level: i32,
    pub flag1: bool,
    pub flag2: bool,
    pub ends_with_unit_or_duration: bool,
    pub is_scenario_listed: bool,
    pub is_emit_flat: bool,
}

/// The table indices a graphic effect record names, for the caller to look up.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeDataGraphicEffectLinks {
    /// `EEMedia::Get`'s index (the record's, sign-extended: a negative one is past the table).
    pub media: i32,
    /// The three follow-on effects' indices into the effect table.
    pub linked: [u32; 3],
}

/// `EEGraphicEffect`'s constructor's copy of a record (the record's height is the class's size); `None` for a row
/// whose id is not above 0.
pub fn graphic_effect_fields(r: &DbGraphicEffect) -> Option<(EeDataGraphicEffectFields, EeDataGraphicEffectLinks)> {
    if r.id <= 0 {
        return None;
    }
    let fields = EeDataGraphicEffectFields {
        size: r.height,
        start_size: r.start_size,
        alpha: r.alpha,
        param1: r.param1,
        param2: r.param2,
        param3: r.param3,
        param4: r.param4,
        param5: r.param5,
        param6: r.param6,
        param7: r.param7,
        param8: r.param8,
        param9: r.param9,
        param10: r.param10,
        param11: r.param11,
        emit_position_spread: r.emit_position_spread,
        kind: r.kind,
        tag_point_kind: r.tag_point_kind,
        id: r.id as u32,
        int_param1: r.int_param1,
        int_param2: r.int_param2,
        int_param3: r.int_param3,
        time1: r.time1 as u32,
        time2: r.time2,
        duration: r.duration as u32,
        name_string_id: r.name_string_id,
        detail_level: r.detail_level,
        flag1: r.flag1 != 0,
        flag2: r.flag2 != 0,
        ends_with_unit_or_duration: r.ends_with_unit_or_duration != 0,
        is_scenario_listed: r.is_scenario_listed != 0,
        is_emit_flat: r.is_emit_flat != 0,
    };
    // the original kept each index in the pointer member (sign-extended) and read it back unsigned
    let index = |i: i32| i as u32;
    let links = EeDataGraphicEffectLinks {
        media: r.media_index,
        linked: [index(r.linked_effect_index1), index(r.linked_effect_index2), index(r.linked_effect_index3)],
    };
    Some((fields, links))
}

// ---- EEMusicObject (db\dbmusic)

/// A one-byte flag in a record's array (specgen reads `[DbFlag; N]` as `bool[N]`; any byte, nonzero is set).
pub type DbFlag = u8;

/// One record of dbmusic (`EEMusicRecord`, 196 bytes; also what `Data\Music\New Music.txt` fills).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct DbMusic {
    /// The database row id (not read).
    pub unused_database_id: i32,
    /// The 0-based row index (not read).
    pub unused_index: i32,
    /// The row name (the game never reads it; the text's label).
    pub label: [u8; 100],
    /// A plain name: the song appends ".sgt".
    pub file_name: [u8; 0x34],
    pub reverb_gain: f32,
    pub reverb_high_freq_rt_ratio: f32,
    pub reverb_mix: f32,
    pub reverb_time: f32,
    pub _gapB0: [u8; 5],
    /// The epochs the song plays in (prehistoric .. nano; the space age plays the nano age's).
    pub in_epoch: [DbFlag; 14],
    pub _gapC3: [u8; 1],
}

const _: () = assert!(core::mem::size_of::<DbMusic>() == 196);

/// `EEMusicObject`'s members from the record (`include/ee/EEMusicObject.h`: the class's third base).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeDataMusicFields {
    pub reverb_gain: f32,
    pub reverb_high_freq_rt_ratio: f32,
    pub reverb_mix: f32,
    pub reverb_time: f32,
    /// By epoch; the space age (14) copies the nano age's flag.
    pub in_epoch: [bool; 15],
}

/// `EEMusicObject`'s constructor's copy of a record.
pub fn music_fields(r: &DbMusic) -> EeDataMusicFields {
    let mut in_epoch = [false; 15];
    for (k, flag) in r.in_epoch.iter().enumerate() {
        in_epoch[k] = *flag != 0;
    }
    in_epoch[14] = in_epoch[13];
    EeDataMusicFields {
        reverb_gain: r.reverb_gain,
        reverb_high_freq_rt_ratio: r.reverb_high_freq_rt_ratio,
        reverb_mix: r.reverb_mix,
        reverb_time: r.reverb_time,
        in_epoch,
    }
}

/// `EEMusicObject`'s file name of a record (beside [`music_fields`]; the caller appends ".sgt").
pub fn music_file_name(r: &DbMusic) -> EeDataName {
    name_of_field(&r.file_name)
}

/// `EEMusicObject::ReadNewMusic`'s record: the file name (cut to the field, NUL-terminated as `sprintf` left it
/// when it fits), the four reverb values and every epoch on.
pub fn new_music_record(file: &[u8], reverb: [f32; 4]) -> DbMusic {
    let mut r = DbMusic::zeroed();
    let kept = file.len().min(r.file_name.len() - 1);
    r.file_name[..kept].copy_from_slice(&file[..kept]);
    (r.reverb_gain, r.reverb_high_freq_rt_ratio, r.reverb_mix, r.reverb_time) =
        (reverb[0], reverb[1], reverb[2], reverb[3]);
    r.in_epoch = [1; 14];
    r
}

/// The flags of a record for `EERules::SetMusicFromFlags` (14, prehistoric .. nano).
pub fn music_epochs(r: &DbMusic) -> [bool; 14] {
    r.in_epoch.map(|flag| flag != 0)
}

// ---- EEGraphicObject (db\dbgraphics)

/// One record of dbgraphics after its 32 lead strings (`EEGraphicObjectRecord`, 716 bytes). The 14 animation states
/// are stored in the order 0, 13, 7, 8, 4, 5, 12, 11, 9, 10, 6, 3, 1, 2 (states 4 and 5 without sounds); each state's
/// closing flag shares a dword with the next state's first flag.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct DbGraphicObject {
    /// The row name (the game never reads it; the text's label).
    pub label: [u8; 100],
    /// The database row id (not read).
    pub unused_database_id: i32,
    pub media_index: i32,
    pub is_drawn: u8,
    pub unused_building_value1: i32,
    pub unused_building_value2: i32,
    pub shares_frames0: u8,
    pub first_frame0: u32,
    pub last_frame0: u32,
    pub frame_time0: u32,
    pub loops0: u8,
    /// Not read: the loader sets the hold time of state 0 to 300000.
    pub unused_hold_time0: u32,
    pub sound1_frame0: u32,
    pub sound2_frame0: u32,
    pub sound1_index0: u32,
    pub sound2_index0: u32,
    pub is_speed_scaled0: u8,
    pub shares_frames13: u8,
    pub first_frame13: u32,
    pub last_frame13: u32,
    pub frame_time13: u32,
    pub loops13: u8,
    pub hold_time13: u32,
    pub sound1_frame13: u32,
    pub sound2_frame13: u32,
    pub sound1_index13: u32,
    pub sound2_index13: u32,
    pub is_speed_scaled13: u8,
    pub shares_frames7: u8,
    pub first_frame7: u32,
    pub last_frame7: u32,
    pub frame_time7: u32,
    pub loops7: u8,
    pub hold_time7: u32,
    pub sound1_frame7: u32,
    pub sound2_frame7: u32,
    pub sound1_index7: u32,
    pub sound2_index7: u32,
    pub is_speed_scaled7: u8,
    pub shares_frames8: u8,
    pub first_frame8: u32,
    pub last_frame8: u32,
    pub frame_time8: u32,
    pub loops8: u8,
    pub hold_time8: u32,
    pub sound1_frame8: u32,
    pub sound2_frame8: u32,
    pub sound1_index8: u32,
    pub sound2_index8: u32,
    pub is_speed_scaled8: u8,
    pub shares_frames4: u8,
    pub first_frame4: u32,
    pub last_frame4: u32,
    pub frame_time4: u32,
    pub loops4: u8,
    pub hold_time4: u32,
    pub is_speed_scaled4: u8,
    pub shares_frames5: u8,
    pub first_frame5: u32,
    pub last_frame5: u32,
    pub frame_time5: u32,
    pub loops5: u8,
    pub hold_time5: u32,
    pub is_speed_scaled5: u8,
    pub shares_frames12: u8,
    pub first_frame12: u32,
    pub last_frame12: u32,
    pub frame_time12: u32,
    pub loops12: u8,
    pub hold_time12: u32,
    pub sound1_frame12: u32,
    pub sound2_frame12: u32,
    pub sound1_index12: u32,
    pub sound2_index12: u32,
    pub is_speed_scaled12: u8,
    pub shares_frames11: u8,
    pub first_frame11: u32,
    pub last_frame11: u32,
    pub frame_time11: u32,
    pub loops11: u8,
    pub hold_time11: u32,
    pub sound1_frame11: u32,
    pub sound2_frame11: u32,
    pub sound1_index11: u32,
    pub sound2_index11: u32,
    pub is_speed_scaled11: u8,
    pub shares_frames9: u8,
    pub first_frame9: u32,
    pub last_frame9: u32,
    pub frame_time9: u32,
    pub loops9: u8,
    pub hold_time9: u32,
    pub sound1_frame9: u32,
    pub sound2_frame9: u32,
    pub sound1_index9: u32,
    pub sound2_index9: u32,
    pub is_speed_scaled9: u8,
    pub shares_frames10: u8,
    pub first_frame10: u32,
    pub last_frame10: u32,
    pub frame_time10: u32,
    pub loops10: u8,
    pub hold_time10: u32,
    pub sound1_frame10: u32,
    pub sound2_frame10: u32,
    pub sound1_index10: u32,
    pub sound2_index10: u32,
    pub is_speed_scaled10: u8,
    pub shares_frames6: u8,
    pub first_frame6: u32,
    pub last_frame6: u32,
    pub frame_time6: u32,
    pub loops6: u8,
    pub hold_time6: u32,
    pub sound1_frame6: u32,
    pub sound2_frame6: u32,
    pub sound1_index6: u32,
    pub sound2_index6: u32,
    pub is_speed_scaled6: u8,
    pub shares_frames3: u8,
    pub first_frame3: u32,
    pub last_frame3: u32,
    pub frame_time3: u32,
    pub loops3: u8,
    pub hold_time3: u32,
    pub sound1_frame3: u32,
    pub sound2_frame3: u32,
    pub sound1_index3: u32,
    pub sound2_index3: u32,
    pub is_speed_scaled3: u8,
    pub shares_frames1: u8,
    pub first_frame1: u32,
    pub last_frame1: u32,
    pub frame_time1: u32,
    pub loops1: u8,
    pub hold_time1: u32,
    pub sound1_frame1: u32,
    pub sound2_frame1: u32,
    pub sound1_index1: u32,
    pub sound2_index1: u32,
    pub is_speed_scaled1: u8,
    pub shares_frames2: u8,
    pub first_frame2: u32,
    pub last_frame2: u32,
    pub frame_time2: u32,
    pub loops2: u8,
    pub hold_time2: u32,
    pub sound1_frame2: u32,
    pub sound2_frame2: u32,
    pub sound1_index2: u32,
    pub sound2_index2: u32,
    pub is_speed_scaled2: u8,
    pub unused_is_building: i32,
    pub unused_is_sprite: u8,
    pub _gap291: [u8; 0x7],
    pub unused_dummy_value: i32,
    pub unused_base_graphic: i32,
    pub alpha_reference: i32,
    pub unused_building_index: i32,
    pub _gap2A8: [u8; 0x4],
    pub kind: i32,
    pub has_alpha: u8,
    pub opacity: f32,
    pub _gap2B8: [u8; 0x4],
    pub mip_map_bias: f32,
    pub num_mip_levels_to_drop: i32,
    pub max_mip_levels_to_drop: i32,
    pub create_mip_maps: u8,
}

const _: () = assert!(core::mem::size_of::<DbGraphicObject>() == 716);

/// The animation states of a graphic.
pub const EE_DATA_GRAPHIC_STATES: usize = 14;

/// `EESoundObject::Get`'s index for no sound (past any table).
pub const EE_DATA_NO_SOUND: u32 = u32::MAX;

/// `EEGraphicObject`'s members from the record (`include/ee/EEGraphicObject.h`: the class's second base).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EeDataGraphicObjectFields {
    /// The graphic-effect kind it is filed under (below 0x48; -1 in an empty object).
    pub kind: u32,
    pub mip_map_bias: f32,
    pub opacity: f32,
    /// The alpha-test reference: the record's percent times 0.01.
    pub alpha_reference: f32,
    /// -1 in an empty object; 0: the loader drops the object.
    pub media_index: i32,
    pub l318: i32,
    pub l31c: i32,
    pub l320: i32,
    pub l2fc: i32,
    pub l4b0: i32,
    pub l4b4: i32,
    pub num_mip_levels_to_drop: i32,
    pub max_mip_levels_to_drop: u32,
    /// By state: the hold time (state 0's is 300000).
    pub hold_times: [u32; EE_DATA_GRAPHIC_STATES],
    pub start_frames: [u32; EE_DATA_GRAPHIC_STATES],
    pub last_frames: [u32; EE_DATA_GRAPHIC_STATES],
    pub frame_times: [u32; EE_DATA_GRAPHIC_STATES],
    /// The frames the sounds start at (the record's; the C++ sets -1 where the sound is missing).
    pub sound1_frames: [u32; EE_DATA_GRAPHIC_STATES],
    pub sound2_frames: [u32; EE_DATA_GRAPHIC_STATES],
    /// `last_frames - start_frames + 1`.
    pub frame_counts: [u32; EE_DATA_GRAPHIC_STATES],
    pub is_speed_scaled: [bool; EE_DATA_GRAPHIC_STATES],
    pub loops: [bool; EE_DATA_GRAPHIC_STATES],
    pub shares_frames: [bool; EE_DATA_GRAPHIC_STATES],
    pub b4ce: bool,
    pub is_drawn: bool,
    pub has_alpha: bool,
    pub create_mip_maps: bool,
}

/// The sounds a graphic record names by state, for `EESoundObject::Get` ([`EE_DATA_NO_SOUND`]: none).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EeDataGraphicObjectSounds {
    pub sound1: [u32; EE_DATA_GRAPHIC_STATES],
    pub sound2: [u32; EE_DATA_GRAPHIC_STATES],
}

/// The constructor's members: no media index or kind, drawn, opacity 0.01, mip maps on, at most two levels dropped.
pub fn graphic_object_default() -> EeDataGraphicObjectFields {
    EeDataGraphicObjectFields {
        kind: u32::MAX,
        mip_map_bias: 0.0,
        opacity: 0.01,
        alpha_reference: 0.0,
        media_index: -1,
        l318: 0,
        l31c: 0,
        l320: 0,
        l2fc: 0,
        l4b0: 0,
        l4b4: 0,
        num_mip_levels_to_drop: 0,
        max_mip_levels_to_drop: 2,
        hold_times: [0; EE_DATA_GRAPHIC_STATES],
        start_frames: [0; EE_DATA_GRAPHIC_STATES],
        last_frames: [0; EE_DATA_GRAPHIC_STATES],
        frame_times: [0; EE_DATA_GRAPHIC_STATES],
        sound1_frames: [0; EE_DATA_GRAPHIC_STATES],
        sound2_frames: [0; EE_DATA_GRAPHIC_STATES],
        frame_counts: [0; EE_DATA_GRAPHIC_STATES],
        is_speed_scaled: [false; EE_DATA_GRAPHIC_STATES],
        loops: [false; EE_DATA_GRAPHIC_STATES],
        shares_frames: [false; EE_DATA_GRAPHIC_STATES],
        b4ce: false,
        is_drawn: true,
        has_alpha: false,
        create_mip_maps: true,
    }
}

/// One animation state's block of a graphic record.
struct GraphicState {
    shares: u8,
    first: u32,
    last: u32,
    time: u32,
    loops: u8,
    hold: u32,
    /// (sound 1's frame, sound 2's frame, sound 1, sound 2); states 4 and 5 have none.
    sounds: Option<[u32; 4]>,
    speed: u8,
}

/// The record's state blocks, by state.
fn graphic_states(r: &DbGraphicObject) -> [GraphicState; EE_DATA_GRAPHIC_STATES] {
    #[rustfmt::skip]
    macro_rules! state {
        ($s:ident $f:ident $l:ident $t:ident $o:ident $h:ident $sp:ident) => {
            GraphicState { shares: r.$s, first: r.$f, last: r.$l, time: r.$t, loops: r.$o, hold: r.$h, sounds: None,
                           speed: r.$sp }
        };
        ($s:ident $f:ident $l:ident $t:ident $o:ident $h:ident $sp:ident $f1:ident $f2:ident $i1:ident $i2:ident) => {
            GraphicState { sounds: Some([r.$f1, r.$f2, r.$i1, r.$i2]), ..state!($s $f $l $t $o $h $sp) }
        };
    }
    #[rustfmt::skip]
    let states = [
        GraphicState { hold: 300000, ..state!(shares_frames0 first_frame0 last_frame0 frame_time0 loops0 unused_hold_time0
            is_speed_scaled0 sound1_frame0 sound2_frame0 sound1_index0 sound2_index0) },
        state!(shares_frames1 first_frame1 last_frame1 frame_time1 loops1 hold_time1 is_speed_scaled1
            sound1_frame1 sound2_frame1 sound1_index1 sound2_index1),
        state!(shares_frames2 first_frame2 last_frame2 frame_time2 loops2 hold_time2 is_speed_scaled2
            sound1_frame2 sound2_frame2 sound1_index2 sound2_index2),
        state!(shares_frames3 first_frame3 last_frame3 frame_time3 loops3 hold_time3 is_speed_scaled3
            sound1_frame3 sound2_frame3 sound1_index3 sound2_index3),
        state!(shares_frames4 first_frame4 last_frame4 frame_time4 loops4 hold_time4 is_speed_scaled4),
        state!(shares_frames5 first_frame5 last_frame5 frame_time5 loops5 hold_time5 is_speed_scaled5),
        state!(shares_frames6 first_frame6 last_frame6 frame_time6 loops6 hold_time6 is_speed_scaled6
            sound1_frame6 sound2_frame6 sound1_index6 sound2_index6),
        state!(shares_frames7 first_frame7 last_frame7 frame_time7 loops7 hold_time7 is_speed_scaled7
            sound1_frame7 sound2_frame7 sound1_index7 sound2_index7),
        state!(shares_frames8 first_frame8 last_frame8 frame_time8 loops8 hold_time8 is_speed_scaled8
            sound1_frame8 sound2_frame8 sound1_index8 sound2_index8),
        state!(shares_frames9 first_frame9 last_frame9 frame_time9 loops9 hold_time9 is_speed_scaled9
            sound1_frame9 sound2_frame9 sound1_index9 sound2_index9),
        state!(shares_frames10 first_frame10 last_frame10 frame_time10 loops10 hold_time10 is_speed_scaled10
            sound1_frame10 sound2_frame10 sound1_index10 sound2_index10),
        state!(shares_frames11 first_frame11 last_frame11 frame_time11 loops11 hold_time11 is_speed_scaled11
            sound1_frame11 sound2_frame11 sound1_index11 sound2_index11),
        state!(shares_frames12 first_frame12 last_frame12 frame_time12 loops12 hold_time12 is_speed_scaled12
            sound1_frame12 sound2_frame12 sound1_index12 sound2_index12),
        state!(shares_frames13 first_frame13 last_frame13 frame_time13 loops13 hold_time13 is_speed_scaled13
            sound1_frame13 sound2_frame13 sound1_index13 sound2_index13),
    ];
    states
}

/// The record loader's copy (`EELoadGraphicObjectRecord`): the record's fields over `fields` (an object's
/// constructor values) and the sounds each state names.
pub fn graphic_object_fields(r: &DbGraphicObject, fields: &mut EeDataGraphicObjectFields) -> EeDataGraphicObjectSounds {
    let mut sounds = EeDataGraphicObjectSounds {
        sound1: [EE_DATA_NO_SOUND; EE_DATA_GRAPHIC_STATES],
        sound2: [EE_DATA_NO_SOUND; EE_DATA_GRAPHIC_STATES],
    };
    let f = fields;
    f.media_index = r.media_index;
    f.kind = r.kind as u32;
    f.is_drawn = r.is_drawn != 0;
    f.l318 = r.unused_building_value1;
    f.l31c = r.unused_building_value2;
    for (i, s) in graphic_states(r).iter().enumerate() {
        f.start_frames[i] = s.first;
        f.last_frames[i] = s.last;
        f.frame_times[i] = s.time;
        f.loops[i] = s.loops != 0;
        f.shares_frames[i] = s.shares != 0;
        f.hold_times[i] = s.hold;
        match s.sounds {
            Some([f1, f2, i1, i2]) => {
                f.sound1_frames[i] = f1;
                f.sound2_frames[i] = f2;
                sounds.sound1[i] = i1;
                sounds.sound2[i] = i2;
            }
            None => {
                f.sound1_frames[i] = u32::MAX;
                f.sound2_frames[i] = u32::MAX;
            }
        }
        f.is_speed_scaled[i] = s.speed != 0;
    }
    f.l4b4 = r.unused_is_building;
    f.b4ce = r.unused_is_sprite != 0;
    f.l4b0 = r.unused_dummy_value;
    f.l2fc = r.unused_base_graphic;
    f.l320 = r.unused_building_index;
    f.has_alpha = r.has_alpha != 0;
    f.mip_map_bias = r.mip_map_bias;
    f.opacity = r.opacity;
    f.alpha_reference = r.alpha_reference as f32 * PERCENT;
    f.num_mip_levels_to_drop = r.num_mip_levels_to_drop;
    f.create_mip_maps = r.create_mip_maps != 0;
    f.max_mip_levels_to_drop = r.max_mip_levels_to_drop as u32;
    for i in 0..EE_DATA_GRAPHIC_STATES {
        f.frame_counts[i] = f.last_frames[i].wrapping_sub(f.start_frames[i]).wrapping_add(1);
    }
    sounds
}

/// The tag-point kind names, one per graphic-effect kind (0x48; the last two empty: never matched).
#[rustfmt::skip]
const TAG_POINT_KIND_NAMES: [&str; 0x48] = [
    "damage_trail", "2ddebris", "invalid", "exhaust_trail", "2dexplosion", "2dfire", "impact", "impact",
    "invalid", "weapon_mount", "invalid", "damage_trail", "water_splash", "light", "invalid", "invalid",
    "invalid", "invalid", "blast_wave", "invalid", "invalid", "invalid", "winter_breath", "invalid",
    "2dexplosion", "3ddebris", "invalid", "exhaust_trail", "3dexplosion", "3dfire", "weapon_mount", "weapon_mount",
    "terrain_deformation", "weapon_mount", "water_ripple", "invalid", "invalid", "invalid", "invalid", "invalid",
    "invalid", "invalid", "invalid", "invalid", "invalid", "invalid", "invalid", "invalid",
    "invalid", "invalid", "invalid", "invalid", "invalid", "invalid", "invalid", "end_water_ripple",
    "end_2dfire", "invalid", "invalid", "invalid", "invalid", "invalid", "invalid", "invalid",
    "invalid", "invalid", "invalid", "invalid", "invalid", "invalid", "", "",
];

/// The point kinds a tag point named `name` belongs to (`EEGraphicObject::CollectTagPoints`: each kind whose name
/// the tag point's starts with), in kind order.
pub fn tag_point_kinds(name: &[u8]) -> Vec<i32> {
    (0..TAG_POINT_KIND_NAMES.len())
        .filter(|&k| {
            let kind = TAG_POINT_KIND_NAMES[k].as_bytes();
            !kind.is_empty() && name.starts_with(kind)
        })
        .map(|k| k as i32)
        .collect()
}

/// The model slot of the shared model in the frame maps (the parts' models take 0 .. 13 in first-seen order).
pub const EE_DATA_GRAPHIC_SHARED_MODEL: i32 = 14;

/// One animated part as `EEGraphicObject::LoadMedia` reads it for the texture-frame maps.
#[derive(Clone, Copy, Debug)]
pub struct GraphicFramePart<'a> {
    pub frame_count: u32,
    pub shares: bool,
    pub start: u32,
    pub last: u32,
    /// The part's model name (`None` or empty: the shared model).
    pub model: Option<&'a [u8]>,
}

/// `EEGraphicObject::LoadMedia`'s texture-frame maps: for each part of more than four frames that shares its
/// frames, the model's slot (a part's model names numbered in first-seen order, [`EE_DATA_GRAPHIC_SHARED_MODEL`] without
/// one) and the entries for it, in the order the original inserted them (a map keeps the first value of a frame):
/// every second frame -1; with an even count the last such frame instead gives its previous frame 1. Returns each
/// part's slot (-1: not mapped) and calls `insert(slot, frame, value)`.
pub fn graphic_frame_maps(parts: &[GraphicFramePart<'_>], mut insert: impl FnMut(i32, u32, i32)) -> Vec<i32> {
    let mut names: Vec<&[u8]> = Vec::new();
    let mut slots = vec![-1; parts.len()];
    for (i, p) in parts.iter().enumerate() {
        if !(p.frame_count > 4 && p.shares) {
            continue;
        }
        let slot = match p.model.filter(|m| !m.is_empty()) {
            Some(m) => match names.iter().position(|n| *n == m) {
                Some(k) => k as i32,
                None => {
                    names.push(m);
                    (names.len() - 1) as i32
                }
            },
            None => EE_DATA_GRAPHIC_SHARED_MODEL,
        };
        slots[i] = slot;
        let even = p.frame_count % 2 == 0;
        let mut frame = p.start;
        while frame <= p.last {
            if frame.wrapping_sub(p.start) % 2 == 1 {
                if even && frame == p.last {
                    insert(slot, frame.wrapping_sub(1), 1);
                } else {
                    insert(slot, frame, -1);
                }
            }
            if frame == p.last {
                break;
            }
            frame += 1;
        }
    }
    slots
}

// ---- the tables the game does not read (db\dbrandommap, db\dbterraingraytextures)

/// One record of dbrandommap (`EERandomMapRecord`, 132 bytes; docs/DATA_FORMATS.md 3.38): a terrain band of a random
/// map's terrain group. The game reads no field (the text keeps the retail values; overlay.UNREAD_TABLES).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct DbRandomMap {
    /// 4..71, unique.
    pub id: i32,
    /// 1..10: two or three rows per group.
    pub group: i32,
    /// The terrain's name ("Grass Tufts", "Snow", "StoneWork").
    pub name: [u8; 100],
    /// -10, -2, 0.
    pub elevation_low: i32,
    /// -4, -3, -1, 20.
    pub elevation_high: i32,
    /// Four equal dbterrain ids (2..71).
    pub terrain: [i32; 4],
}

const _: () = assert!(core::mem::size_of::<DbRandomMap>() == 132);

/// One record of dbterraingraytextures after its lead string, the texture file (`EETerrainGrayTextureRecord`, 120
/// bytes; docs/DATA_FORMATS.md 3.39): a terrain's grey texture. No code opens the table (overlay.UNREAD_TABLES).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct DbTerrainGrayTexture {
    /// "Grass Rough (x)" ... "Space".
    pub name: [u8; 100],
    /// 2..60.
    pub id: i32,
    /// -1 (row 0) .. 58.
    pub index: i32,
    /// Red, green, blue (0..255), like dbterrain's colour.
    pub color: [i32; 3],
}

const _: () = assert!(core::mem::size_of::<DbTerrainGrayTexture>() == 120);

// ---- EEUnitClass (db\dbobjects): the unit class record

/// One dbobjects record (`EEUnitClassRecord` in the C++, 0x7a8 bytes: `EEDbObject::mRecord`): the class factory
/// passes each record to the EEUC* constructors and `EEUnitClass`'s constructor copies it field by field
/// (ee_sim units unit_class_fields.rs). Field names provisional; the flags are bytes (`u8`: a C++ `bool`).
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Zeroable)]
pub struct DbUnitClass {
    /// +0x000 the unit name (the ctor copies it)
    pub name: [u8; 100],
    /// +0x064
    pub unused_row_id: i32,
    /// +0x068
    pub family: i32,
    /// +0x06c
    pub unused_unit_group: i32,
    /// +0x070
    pub epoch: i32,
    /// +0x074
    pub unit_type: i32,
    /// +0x078
    pub hit_points: i32,
    /// +0x07c
    pub water_kind: i32,
    /// +0x080
    pub min_range: f32,
    /// +0x084
    pub range: f32,
    /// +0x088
    pub line_of_sight: f32,
    /// +0x08c
    pub reload_time: f32,
    /// +0x090
    pub area_effect: f32,
    /// +0x094
    pub max_velocity: f32,
    /// +0x098 (EEUnitClass +0x13c)
    pub acceleration: f32,
    /// +0x09c
    pub angular_acceleration: f32,
    /// +0x0a0
    pub max_angular_velocity: f32,
    /// +0x0a4
    pub turret_max_angular_velocity: f32,
    /// +0x0a8
    pub can_fly: u8,
    /// +0x0ac
    pub flight_time: i32,
    /// +0x0b0
    pub facing_offset: f32,
    /// +0x0b4
    pub firing_arc: f32,
    /// +0x0b8
    pub fires_broadside: u8,
    /// +0x0bc
    pub weapon: i32,
    /// +0x0c0
    pub attack: i32,
    /// +0x0c4
    pub shock_armor: i32,
    /// +0x0c8
    pub arrow_armor: i32,
    /// +0x0cc
    pub pierce_armor: i32,
    /// +0x0d0
    pub gun_armor: i32,
    /// +0x0d4
    pub laser_armor: i32,
    /// +0x0d8
    pub missile_armor: i32,
    /// +0x0dc
    pub projectile_type: i32,
    /// +0x0e0
    pub ammo_type: i32,
    /// +0x0e4
    pub is_enabled: u8,
    /// +0x0e8
    pub scale: f32,
    /// +0x0ec the name of its script (the ctor copies it)
    pub ai_script_name: [u8; 52],
    /// +0x120
    pub category: i32,
    /// +0x124
    pub unused1: i32,
    /// +0x128
    pub button: i32,
    /// +0x12c
    pub graphic: i32,
    /// +0x130
    pub work_rate: f32,
    /// +0x134
    pub iron_gather_time: f32,
    /// +0x138
    pub farm_gather_time: f32,
    /// +0x13c
    pub gold_gather_time: f32,
    /// +0x140
    pub stone_gather_time: f32,
    /// +0x144
    pub wood_gather_time: f32,
    /// +0x148
    pub hunt_gather_time: f32,
    /// +0x14c
    pub forage_gather_time: f32,
    /// +0x150
    pub creation_sound: i32,
    /// +0x154
    pub acknowledge_sound1: i32,
    /// +0x158
    pub acknowledge_sound2: i32,
    /// +0x15c
    pub selection_sound1: i32,
    /// +0x160
    pub selection_sound2: i32,
    /// +0x164
    pub death_sound: i32,
    /// +0x168
    pub repair_rate: i32,
    /// +0x16c
    pub command0: i32,
    /// +0x170
    pub command1: i32,
    /// +0x174
    pub command2: i32,
    /// +0x178
    pub command3: i32,
    /// +0x17c
    pub command4: i32,
    /// +0x180
    pub command5: i32,
    /// +0x184
    pub command6: i32,
    /// +0x188
    pub command7: i32,
    /// +0x18c
    pub command8: i32,
    /// +0x190
    pub unused2: i32,
    /// +0x194
    pub tile_size: i32,
    /// +0x198
    pub resource_type: i32,
    /// +0x19c
    pub resource_amount: f32,
    /// +0x1a0
    pub faces_camera: u8,
    /// +0x1a4
    pub unused3: i32,
    /// +0x1a8
    pub rotting_time: f32,
    /// +0x1ac
    pub transport_size: i32,
    /// +0x1b0
    pub transport_capacity: i32,
    /// +0x1b4
    pub can_upgrade_area_effect: u8,
    /// +0x1b5
    pub can_upgrade_repair: u8,
    /// +0x1b6
    pub can_upgrade_shock_armor: u8,
    /// +0x1b7
    pub can_upgrade_pierce_armor: u8,
    /// +0x1b8
    pub can_upgrade_arrow_armor: u8,
    /// +0x1b9
    pub can_upgrade_laser_armor: u8,
    /// +0x1ba
    pub can_upgrade_gun_armor: u8,
    /// +0x1bb
    pub can_upgrade_missile_armor: u8,
    /// +0x1bc
    pub can_upgrade_range: u8,
    /// +0x1c0
    pub leadership: i32,
    /// +0x1c4
    pub unused4: i32,
    /// +0x1c8
    pub pitches_with_terrain: u8,
    /// +0x1c9
    pub rolls_with_terrain: u8,
    /// +0x1cc
    pub max_roll: f32,
    /// +0x1d0
    pub unused5: i32,
    /// +0x1d4
    pub cruise_altitude: f32,
    /// +0x1d8
    pub name_string_id: i32,
    /// +0x1dc
    pub target_search_interval: i32,
    /// +0x1e0
    pub healing_points: i32,
    /// +0x1e4
    pub regeneration: i32,
    /// +0x1e8
    pub can_enter_land_transports: u8,
    /// +0x1e9
    pub can_enter_air_transports: u8,
    /// +0x1ea
    pub can_enter_sea_transports: u8,
    /// +0x1ec
    pub unused6: i32,
    /// +0x1f0
    pub fires_while_moving: u8,
    /// +0x1f4 (-> EEUnitClass::mSelectionSize, a mov copy)
    pub selection_size: f32,
    /// +0x1f8 (EEUnitClass mL16C, a float)
    pub shadow_scale: f32,
    /// +0x1fc (EEUnitClass +0x170, a float)
    pub unused_shadow_offset: f32,
    /// +0x200
    pub outer_collision_sphere: f32,
    /// +0x204
    pub inner_collision_sphere: f32,
    /// +0x208
    pub is_collidable: u8,
    /// +0x209
    pub unused_ground_flag: u8,
    /// +0x20c
    pub missile_delay_time: f32,
    /// +0x210
    pub launch_pitch: f32,
    /// +0x214
    pub ammunition: i32,
    /// +0x218
    pub uses_ammunition: u8,
    /// +0x219
    pub can_fire_over_walls: u8,
    /// +0x21a
    pub is_affected_by_gravity: u8,
    /// +0x21b
    pub shoots_high: u8,
    /// +0x21c
    pub unused_reference: i32,
    /// +0x220
    pub unused_value: i32,
    /// +0x224
    pub ai_kind: i32,
    /// +0x228
    pub counter_kind1: i32,
    /// +0x22c
    pub counter_kind2: i32,
    /// +0x230
    pub counter_kind3: i32,
    /// +0x234
    pub can_set_rally_point: u8,
    /// +0x238
    pub upgrade_table_index: i32,
    /// +0x23c
    pub conversion_rate: i32,
    /// +0x240 (a float: EEUnitClass::mConversionResistance's source)
    pub conversion_resistance: f32,
    /// +0x244
    pub is_player_placeable: u8,
    /// +0x245
    pub is_gaia_placeable: u8,
    /// +0x246
    pub is_vital: u8,
    /// +0x247
    pub unused_flag1: i8,
    /// +0x248
    pub is_deletable: u8,
    /// +0x249
    pub is_decoration: u8,
    /// +0x24c
    pub death_effect: i32,
    /// +0x250
    pub damage_effect: i32,
    /// +0x254
    pub muzzle_flash_effect: i32,
    /// +0x258
    pub trail_effect: i32,
    /// +0x25c
    pub ripple_effect: i32,
    /// +0x260
    pub splash_effect: i32,
    /// +0x264
    pub heal_effect: i32,
    /// +0x268
    pub unused_fire_trail_effect: i32,
    /// +0x26c
    pub impact_sparks_effect: i32,
    /// +0x270
    pub impact_blood_effect: i32,
    /// +0x274
    pub attached_effect: i32,
    /// +0x278
    pub unused_effect1: i32,
    /// +0x27c
    pub creation_effect: i32,
    /// +0x280
    pub unused_effect2: i32,
    /// +0x284
    pub unused_effect3: i32,
    /// +0x288
    pub unused_effect4: i32,
    /// +0x28c
    pub unused_effect5: i32,
    /// +0x290
    pub unused_effect6: i32,
    /// +0x294
    pub special_attack_effect: i32,
    /// +0x298
    pub unused_effect7: i32,
    /// +0x29c
    pub shot_effect: i32,
    /// +0x2a0
    pub leprosy_effect: i32,
    /// +0x2a4
    pub plague_effect: i32,
    /// +0x2a8
    pub morale_effect: i32,
    /// +0x2ac
    pub pulse_cannon_effect: i32,
    /// +0x2b0
    pub battle_cry_effect: i32,
    /// +0x2b4
    pub shell_hole_effect: i32,
    /// +0x2b8
    pub unused_effect8: i32,
    /// +0x2bc
    pub blood_stain_effect: i32,
    /// +0x2c0
    pub unused7: i32,
    /// +0x2c4
    pub unused8: i32,
    /// +0x2c8
    pub bob_pitch: f32,
    /// +0x2cc
    pub unused9: i32,
    /// +0x2d0
    pub unused10: i32,
    /// +0x2d4
    pub unused11: i32,
    /// +0x2d8
    pub unused12: i32,
    /// +0x2dc
    pub can_move_on_land: u8,
    /// +0x2dd
    pub can_move_on_deep_water: u8,
    /// +0x2de
    pub can_move_on_rock: u8,
    /// +0x2df
    pub can_move_on_terrain_type3: u8,
    /// +0x2e0
    pub unused_flag2: i8,
    /// +0x2e1
    pub unused_flag3: i8,
    /// +0x2e2
    pub can_move_on_mud: u8,
    /// +0x2e3
    pub can_enter_fortresses: u8,
    /// +0x2e4
    pub can_move_on_rough_grass: u8,
    /// +0x2e5
    pub can_move_on_terrain_type7: u8,
    /// +0x2e6
    pub can_move_on_pavement: u8,
    /// +0x2e7
    pub can_move_on_cliffs: u8,
    /// +0x2e8
    pub can_move_on_shallow_water: u8,
    /// +0x2e9
    pub unused_flag4: i8,
    /// +0x2ea
    pub can_move_on_sand: u8,
    /// +0x2eb
    pub can_move_in_space: u8,
    /// +0x2ec
    pub is_attack_unit: u8,
    /// +0x2ed
    pub is_defense_unit: u8,
    /// +0x2f0
    pub area_effect_template0: i32,
    /// +0x2f4
    pub area_effect_template1: i32,
    /// +0x2f8
    pub area_effect_template2: i32,
    /// +0x2fc
    pub area_effect_template3: i32,
    /// +0x300
    pub unused13: i32,
    /// +0x304
    pub unused14: i32,
    /// +0x308
    pub unused15: i32,
    /// +0x30c
    pub carry_amount: f32,
    /// +0x310
    pub unused16: i32,
    /// +0x314
    pub max_object_carry: i32,
    /// +0x318
    pub is_scenario_selectable: u8,
    /// +0x319
    pub unused_flag6: u8,
    /// +0x31a
    pub builds_on_elevation: u8,
    /// +0x31c
    pub unused17: i32,
    /// +0x320
    pub unused18: i32,
    /// +0x324
    pub scaffolding_type: i32,
    /// +0x328
    pub death_type: i32,
    /// +0x32c
    pub unused_selection_value: i32,
    /// +0x330
    pub cloak_radius: i32,
    /// +0x334
    pub mini_map_color: i32,
    /// +0x338
    pub garrison_capacity: i32,
    /// +0x33c
    pub initial_garrison_count: i32,
    /// +0x340
    pub garrison_technology: i32,
    /// +0x344
    pub air_traffic_type: i32,
    /// +0x348
    pub overlap_unit_set: i32,
    /// +0x34c
    pub wonder_bonus: i32,
    /// +0x350
    pub wonder_unit_set: i32,
    /// +0x354
    pub slope_speed_penalty: f32,
    /// +0x358 (EEUnitClass +0x190)
    pub bob_height: f32,
    /// +0x35c (a float: EEUnitClass::mFriendlyDamageFactor's source)
    pub friendly_damage_factor: f32,
    /// +0x360 (-> EEUnitClass::mGarrisonBonus)
    pub garrison_bonus: f32,
    /// +0x364
    pub unused19: i32,
    /// +0x368
    pub unused_defaulted_value: f32,
    /// +0x36c
    pub is_inactive: u8,
    /// +0x370
    pub influence: i32,
    /// +0x374
    pub num_attributes: i32,
    /// +0x378
    pub technology: i32,
    /// +0x37c
    pub blocks_tile: u8,
    /// +0x37d
    pub is_cloakable: u8,
    /// +0x37e
    pub is_expansion_unit: u8,
    /// +0x37f
    pub can_enter_airports: u8,
    /// +0x380
    pub can_enter_carriers: u8,
    /// +0x381
    pub unused_flag5: i8,
    /// +0x382
    pub can_garrison: u8,
    /// +0x384
    pub death_spawn_type: i32,
    /// +0x388
    pub power: i32,
    /// +0x38c
    pub power_regeneration: i32,
    /// +0x390
    pub behavior: i32,
    /// +0x394
    pub min_conversion_time: i32,
    /// +0x398
    pub heal_delay: f32,
    /// +0x39c
    pub heal_range: f32,
    /// +0x3a0
    pub heal_threshold: f32,
    /// +0x3a4
    pub load_range: f32,
    /// +0x3a8
    pub unload_range: f32,
    /// +0x3ac
    pub can_cross_forest: u8,
    /// +0x3ad
    pub can_disband: u8,
    /// +0x3ae
    pub is_obstacle: u8,
    /// +0x3af
    pub can_attack_ground: u8,
    /// +0x3b0
    pub is_melee: u8,
    /// +0x3b4..+0x47b: not read (stale converter heap values)
    pub unused_converter_scratch: [i32; 50],
    /// +0x47c
    pub packed_type: i32,
    /// +0x480
    pub remains_type: i32,
    /// +0x484 technology ids, as many as the class has attributes (the ctor copies them)
    pub attributes: [u32; 200],
    /// +0x7a4
    pub has_special_attack: u8,
}

impl Default for DbUnitClass {
    fn default() -> Self {
        <Self as bytemuck::Zeroable>::zeroed()
    }
}

const _: () = assert!(core::mem::size_of::<DbUnitClass>() == 0x7a8);
const _: () = assert!(core::mem::size_of::<DbUnitClass>() == EE_DATA_OBJECT_RECORD);

// ---- EEDatabase (db\dbobjects): the unit classes' raw records

/// The size of a dbobjects record (`EEDbObject::mRecord`: the unit class record, [`DbUnitClass`]).
pub const EE_DATA_OBJECT_RECORD: usize = 0x7a8;

// ---- EEWorldTable (db\dbworld): the world constants

/// One row of dbworld (`EEWorldTableEntry`, 28 bytes): a world constant's four values (docs/DATA_FORMATS.md 8.3).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeDataWorldEntry {
    pub float_value: f32,
    pub float_value2: f32,
    pub unused_database_id: i32,
    pub unused_index: i32,
    pub long_value: i32,
    pub long_value2: u32,
    pub unused: i32,
}

const _: () = assert!(core::mem::size_of::<EeDataWorldEntry>() == 28);

/// One row of dbambientsounds (`EEAmbientSoundRecord`, 152 bytes; docs/DATA_FORMATS.md).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct DbAmbientSound {
    pub label: [u8; 100],
    pub unused_database_id: i32,
    pub index: i32,
    pub sound_id: i32,
    pub maximum_volume: f32,
    pub start_volume: f32,
    pub fade_up: f32,
    pub fade_down: f32,
    pub probability: f32,
    pub _u84: [u8; 12],
    pub interval_seconds: i32,
    pub _u94: [u8; 4],
}

const _: () = assert!(core::mem::size_of::<DbAmbientSound>() == 152);

// ---- EECPBehavior (db\dbcpbehavior): the computer player behaviour table

/// One record of dbcpbehavior (`EECPBehavior`, ee/EECPBehavior.h, 56 bytes): an AI attribute's values and the
/// scenario editor's slider ranges.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeDataCpBehavior {
    /// +0x00
    pub unused1: i32,
    /// The slot (records with an index of 0 or less are skipped).
    pub index: i32,
    /// +0x08
    pub int_value1_min: i32,
    /// +0x0c
    pub int_value1_max: i32,
    /// +0x10
    pub int_value1: i32,
    /// +0x14
    pub int_value2_min: i32,
    /// +0x18
    pub int_value2_max: i32,
    /// +0x1c
    pub int_value2: i32,
    /// +0x20
    pub unused2: i32,
    /// +0x24
    pub float_slider_min: i32,
    /// +0x28
    pub float_slider_max: i32,
    /// +0x2c
    pub float_slider_scale: i32,
    /// Squared after loading, for record 48 (the maximum attack response range) only.
    pub float_value: f32,
    /// +0x34
    pub is_settable: bool,
}

const _: () = assert!(core::mem::size_of::<EeDataCpBehavior>() == 56);

/// The slots of the behaviour table.
pub const EE_DATA_CP_BEHAVIORS: usize = 129;
/// Computer player behaviour record ids (the `gCPBehaviors` index = the record's `index`): the one the game reads;
/// every record's name is its `id` in data/db/dbcpbehavior.csv.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(non_camel_case_types, clippy::enum_variant_names)]
pub enum EECPBehaviorID {
    /// Language.rc 28048 "Maximum Attack Response Range": the record whose float value is kept squared
    kCPBehaviorMaximumAttackResponseRange = 48,
}

/// `EECPBehavior::Load`'s copy of one record into its slot of `table`: a record whose index is 0 or less, or past
/// the table (new: the original wrote past the array), is skipped; record 48's float value is squared.
pub fn cp_behavior_store(table: &mut [EeDataCpBehavior; EE_DATA_CP_BEHAVIORS], r: &EeDataCpBehavior) {
    if r.index <= 0 || r.index as usize >= EE_DATA_CP_BEHAVIORS {
        return;
    }
    let i = r.index as usize;
    table[i] = *r;
    if i == EECPBehaviorID::kCPBehaviorMaximumAttackResponseRange as usize {
        table[i].float_value *= table[i].float_value;
    }
}

impl EeDataCpBehavior {
    /// The size of a record.
    pub const SIZE: usize = core::mem::size_of::<Self>();

    /// The record's fields from its little-endian bytes (the bool from its byte at +0x34: non-zero is true).
    pub fn from_bytes(bytes: &[u8; Self::SIZE]) -> Self {
        let w = |k: usize| i32::from_le_bytes(bytes.as_chunks().0[k]);
        EeDataCpBehavior {
            unused1: w(0),
            index: w(1),
            int_value1_min: w(2),
            int_value1_max: w(3),
            int_value1: w(4),
            int_value2_min: w(5),
            int_value2_max: w(6),
            int_value2: w(7),
            unused2: w(8),
            float_slider_min: w(9),
            float_slider_max: w(10),
            float_slider_scale: w(11),
            float_value: f32::from_bits(w(12) as u32),
            is_settable: bytes[0x34] != 0,
        }
    }
}

#[cfg(test)]
mod cp_behavior_tests {
    use super::*;

    #[test]
    fn records_go_to_their_slots_and_48_is_squared() {
        let mut t = [EeDataCpBehavior::default(); EE_DATA_CP_BEHAVIORS];
        let mut b = [0u8; 56];
        b[4..8].copy_from_slice(&48i32.to_le_bytes());
        b[48..52].copy_from_slice(&3.0f32.to_bits().to_le_bytes());
        b[0x34] = 1;
        let r = EeDataCpBehavior::from_bytes(&b);
        assert!(r.is_settable);
        cp_behavior_store(&mut t, &r);
        assert_eq!(t[48].float_value, 9.0);
        assert_eq!(t[48].index, 48);
        b[4..8].copy_from_slice(&5i32.to_le_bytes());
        cp_behavior_store(&mut t, &EeDataCpBehavior::from_bytes(&b));
        assert_eq!(t[5].float_value, 3.0, "only record 48 is squared");
        for skipped in [0i32, -1, 129, 1000] {
            b[4..8].copy_from_slice(&skipped.to_le_bytes());
            let before = t;
            cp_behavior_store(&mut t, &EeDataCpBehavior::from_bytes(&b));
            assert_eq!(t, before);
        }
        assert_eq!(core::mem::offset_of!(EeDataCpBehavior, float_value), 0x30);
        assert_eq!(core::mem::offset_of!(EeDataCpBehavior, is_settable), 0x34);
    }
}

// ---- the songs by epoch (EEMusicObject::sSongs, sShuffled)

/// `GetRandom`'s pick: the epoch's shuffled order, refilled when empty by drawing each next song from the songs not
/// yet drawn (`draw(0, left - 1)`, the music's generator), then taken from its end; `None` for an epoch without songs.
pub fn pick_song(songs: &[usize], shuffled: &mut Vec<usize>, mut draw: impl FnMut(i32, i32) -> i32) -> Option<usize> {
    if shuffled.is_empty() && !songs.is_empty() {
        let mut left = songs.to_vec();
        while !left.is_empty() {
            let index = draw(0, left.len() as i32 - 1) as usize;
            shuffled.push(left.remove(index));
        }
    }
    shuffled.pop()
}

#[cfg(test)]
mod song_tests {
    use super::*;

    #[test]
    fn the_shuffle_draws_from_the_songs_left_and_plays_from_the_end() {
        let mut shuffled = Vec::new();
        let mut draws = Vec::new();
        // always the last song left: the order reversed, then played from the end: the original order
        let mut pick = |shuffled: &mut Vec<usize>| {
            pick_song(&[10, 20, 30], shuffled, |a, b| {
                draws.push((a, b));
                b
            })
        };
        assert_eq!(pick(&mut shuffled), Some(10));
        assert_eq!(pick(&mut shuffled), Some(20));
        assert_eq!(pick(&mut shuffled), Some(30));
        assert_eq!(draws, vec![(0, 2), (0, 1), (0, 0)]);
        assert_eq!(pick_song(&[], &mut shuffled, |_, _| 0), None);
        // always the first: played back to front
        let mut s = Vec::new();
        assert_eq!(pick_song(&[1, 2, 3], &mut s, |a, _| a), Some(3));
        assert_eq!(s, vec![1, 2]);
    }
}

#[cfg(test)]
mod tests_more {
    use super::*;

    #[test]
    fn upgrades_pair_cost_and_step_and_leave_factor_13() {
        let mut r = DbUpgrade::zeroed();
        r.index = 0;
        r.attack_cost = 2.0;
        r.attack_step = 0.5;
        r.transport_cost = 7.0;
        r.repair_cost = 3.0;
        r.has_repair_step = 1;
        r.max_level = 4;
        let f = upgrade_fields(&r).unwrap();
        assert_eq!(f.factors[1], EeDataUpgradeFactor { scale: 2.0, offset: 0.5 });
        assert_eq!(f.factors[15].scale, 7.0);
        assert_eq!(f.factors[12], EeDataUpgradeFactor { scale: 3.0, offset: 1.0 });
        assert_eq!(f.factors[13], EeDataUpgradeFactor { scale: 1.0, offset: 0.0 });
        assert_eq!(f.max_level, 4);
        r.has_repair_step = 2; // not `true`: the C++ compared the byte with 1
        assert_eq!(upgrade_fields(&r).unwrap().factors[12].offset, 0.0);
        r.index = -1;
        assert_eq!(upgrade_fields(&r), None);
        assert_eq!(core::mem::offset_of!(DbUpgrade, has_repair_step), 0xec);
    }

    #[test]
    fn the_dark_colour_is_the_second_at_sixty_percent() {
        let mut r = DbColor::zeroed();
        (r.color_red, r.color2_red, r.color2_blue, r.color4_green) = (0.1, 0.5, 1.0, 0.25);
        let c = player_colors(&r);
        assert_eq!(c.colors[0], [0.1, 0.0, 0.0]);
        assert_eq!(c.colors[2], [0.5 * 0.6, 0.0, 0.6]);
        assert_eq!(c.colors[3], [0.0, 0.25, 0.0]);
        assert_eq!(core::mem::offset_of!(DbColor, color4_blue), 0x8c);
    }

    #[test]
    fn targeting_rows_skip_the_unused_values() {
        let mut r = DbAiTargeting::zeroed();
        (r.attacker_bonus, r.immobile_target_bonus, r.unused1, r.max_value) = (1, 9, 77, 10);
        assert_eq!(ai_targeting_row(&r), [1, 0, 0, 0, 0, 0, 0, 0, 9, 10]);
        assert_eq!(core::mem::offset_of!(DbAiTargeting, max_value), 0x9c);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_records_sit_at_the_offsets_of_the_file() {
        assert_eq!(core::mem::offset_of!(DbAnimal, animal_id), 0x68);
        assert_eq!(core::mem::offset_of!(DbAnimal, min_birth_interval), 0x7c);
        assert_eq!(core::mem::offset_of!(DbAnimal, unused_list_value1), 0x88);
        assert_eq!(core::mem::offset_of!(DbAnimal, unused_factor), 0x9c);
        assert_eq!(core::mem::offset_of!(DbAnimal, newborn_growth), 0xc0);
        assert_eq!(core::mem::offset_of!(DbAnimal, sound3), 0xf0);
        assert_eq!(core::mem::offset_of!(DbUnitBehavior, ranged_can_move_freely), 0x72);
        assert_eq!(core::mem::offset_of!(DbToHit, percents), 0x6c);
        assert_eq!(core::mem::offset_of!(DbStartingResources, iron), 0x80);
    }

    #[test]
    fn an_animal_keeps_milliseconds_and_names_its_media() {
        let mut r = DbAnimal::zeroed();
        r.unit_type = 77;
        r.min_birth_interval = 30;
        r.max_follow_interval = 3_000_000; // past the int range in milliseconds: wraps as the C++'s product
        r.min_roam_margin = 4;
        r.breeds = 2;
        r.unused_is_flightless = 1;
        r.unused_factor = 1.5;
        r.media = 12;
        r.sound1 = -1;
        r.sound2 = 5;
        r.sound3 = 6;
        r.unused_list_value3 = 9;
        let (f, m) = animal_fields(&DbAnimal::from_bytes(&r.to_bytes()));
        assert_eq!(f.unit_type, 77);
        assert_eq!(f.min_birth_interval, 30_000);
        assert_eq!(f.max_follow_interval, 3_000_000i32.wrapping_mul(1000));
        assert_eq!(f.min_territory_margin, 4);
        assert!(f.breeds && f.b84 && !f.is_predator);
        assert_eq!(f.f28, 1.5);
        assert_eq!(m, EeDataAnimalMedia { media: 12, sounds: [-1, 5, 6], list: [0, 0, 9, 0] });
        assert_eq!(DbAnimal::SIZE, 272);
    }

    #[test]
    fn a_behaviour_row_with_a_negative_index_is_none() {
        let mut r = DbUnitBehavior::zeroed();
        r.index = -1;
        r.can_flee = 1;
        assert_eq!(unit_behavior_fields(&r), None);
        r.index = 0;
        r.melee_can_move_freely = 1;
        let f = unit_behavior_fields(&r).unwrap();
        assert!(f.can_flee && f.melee_can_move_freely && !f.can_move_freely);
        assert_eq!(unit_behavior_fields(&DbUnitBehavior::from_bytes(&r.to_bytes())), Some(f));
    }

    #[test]
    fn to_hit_rows_are_fractions() {
        let mut r = DbToHit::zeroed();
        r.percents = [100, 50, 0, 25, 75, 33];
        let out = to_hit_factors(&DbToHit::from_bytes(&r.to_bytes()));
        assert_eq!(out, [100.0 * 0.01, 50.0 * 0.01, 0.0, 25.0 * 0.01, 75.0 * 0.01, 33.0 * 0.01]);
        assert_eq!(out[1].to_bits(), (50.0f32 * 0.01f32).to_bits());
    }

    #[test]
    fn starting_resources_put_the_amounts_in_resource_order() {
        let mut r = DbStartingResources::zeroed();
        r.index = 2;
        (r.food, r.wood, r.stone, r.gold, r.iron, r.name_id) = (1, 2, 3, 4, 5, 900);
        let f = starting_resources_fields(&r).unwrap();
        assert_eq!(f.amounts, [1, 2, 3, 4, 5]);
        assert_eq!(f.name_id, 900);
        r.index = -3;
        assert_eq!(starting_resources_fields(&r), None);
    }
}

#[cfg(test)]
mod tests_round3 {
    use super::*;

    fn name_of(n: &EeDataName) -> Vec<u8> {
        n.as_bytes().to_vec()
    }

    #[test]
    fn the_records_sit_at_the_offsets_of_the_file() {
        use core::mem::offset_of;
        assert_eq!(offset_of!(DbTerrain, is_water), 0x84);
        assert_eq!(offset_of!(DbTerrain, color_type), 0x88);
        assert_eq!(offset_of!(DbTerrain, last), 0x98);
        assert_eq!(offset_of!(DbTerrain, blue), 0xb8);
        assert_eq!(offset_of!(DbTerrain, is_ambients_only), 0xcb);
        assert_eq!(offset_of!(DbCliffTerrain, unused_flag), 0x78);
        assert_eq!(offset_of!(DbButton, id), 0xcc);
        assert_eq!(offset_of!(DbButton, hot_key), 0xdc);
        assert_eq!(offset_of!(DbDamageTable, damage), 0x6c);
        assert_eq!(offset_of!(DbSound, volume), 0x7c);
        assert_eq!(offset_of!(DbGraphicEffect, emit_position_spread), 0xd8);
        assert_eq!(offset_of!(DbGraphicEffect, detail_level), 0xe4);
        assert_eq!(offset_of!(DbMusic, reverb_gain), 0xa0);
        assert_eq!(offset_of!(DbMusic, in_epoch), 0xb5);
        assert_eq!(offset_of!(DbGraphicObject, media_index), 0x68);
        assert_eq!(offset_of!(DbGraphicObject, shares_frames13), 0xa1);
        assert_eq!(offset_of!(DbGraphicObject, first_frame13), 0xa4);
        assert_eq!(offset_of!(DbGraphicObject, is_speed_scaled4), 0x130);
        assert_eq!(offset_of!(DbGraphicObject, is_speed_scaled2), 0x288);
        assert_eq!(offset_of!(DbGraphicObject, kind), 0x2ac);
        assert_eq!(offset_of!(DbGraphicObject, create_mip_maps), 0x2c8);
    }

    #[test]
    fn a_terrain_record_gives_its_members_name_colour_and_ranges() {
        let mut r = DbTerrain::zeroed();
        r.name[..5].copy_from_slice(b"Grass");
        (r.id, r.columns, r.rows, r.color_type, r.is_water, r.is_ambients_only) = (7, 3, 2, 4, 1, 2);
        (r.red, r.green, r.blue) = (255, 0, 51);
        r.first = [10, 0, 5];
        r.last = [12, 9, 5];
        let record = DbTerrain::from_bytes(&r.to_bytes());
        let (f, e) = (terrain_fields(&record), terrain_extra(&record));
        assert_eq!((f.id, f.columns, f.rows, f.texture_count(), f.color_type), (7, 3, 2, 6, 4));
        assert!(f.is_water && f.is_ambients_only && !f.has_alpha);
        assert_eq!(name_of(&e.name), b"Grass");
        assert_eq!(e.color, [1.0, 0.0, 51.0 / 255.0]);
        assert_eq!((e.first, e.last), ([10, 0, 5], [12, 9, 5]));
        assert_eq!(terrain_default().color_type, -1);
        // a name filling the field has no NUL
        r.name = [b'x'; 0x68];
        let e = terrain_extra(&DbTerrain::from_bytes(&r.to_bytes()));
        assert_eq!(e.name.as_bytes().len(), 0x68);
    }

    #[test]
    fn texture_file_numbers_and_grid_dimensions_agree() {
        let mut r = DbTerrain::zeroed();
        for (columns, rows) in [(-1, 4), (3, -5), (-3, -7), (0, 4), (3, 0), (i32::MAX, 2), (65537, 65537)] {
            (r.columns, r.rows) = (columns, rows);
            let terrain = terrain_fields(&r);
            assert_eq!((terrain.texture_count(), terrain.texture_size()), (0, [0, 0]));
        }
        (r.columns, r.rows) = (3, 2);
        let terrain = terrain_fields(&r);
        assert_eq!((terrain.texture_count(), terrain.texture_size()), (6, [3, 2]));
    }

    #[test]
    fn terrain_textures_are_numbered_before_the_extension() {
        assert_eq!(terrain_texture_file(b"textures\\grass.png", 3), b"textures\\grass_3.png");
        assert_eq!(terrain_texture_file(b"a.b.c", 1), b"a.b_1.c");
        assert_eq!(terrain_texture_file(b"grass", 12), b"grass_12");
    }

    #[test]
    fn a_cliff_row_with_a_negative_index_is_empty() {
        let mut r = DbCliffTerrain::zeroed();
        r.name[..4].copy_from_slice(b"Rock");
        (r.index, r.first_terrain, r.last_terrain, r.unused_value, r.unused_flag) = (0, 40, 44, 9, 1);
        let record = DbCliffTerrain::from_bytes(&r.to_bytes());
        let (f, n) = (cliff_terrain_fields(&record).unwrap(), cliff_terrain_name(&record));
        assert_eq!(f, EeDataCliffTerrainFields { first_terrain: 40, last_terrain: 44, l1c: 9, b20: true });
        assert_eq!(name_of(&n), b"Rock");
        r.index = -1;
        assert_eq!(cliff_terrain_fields(&r), None);
    }

    #[test]
    fn a_button_record_names_its_texture() {
        let mut r = DbButton::zeroed();
        r.file_name[..9].copy_from_slice(b"btn01.png");
        (r.id, r.row, r.column, r.position, r.hot_key) = (3, 2, 5, 7, 11);
        let record = DbButton::from_bytes(&r.to_bytes());
        let (f, n) = (button_fields(&record), button_file_name(&record));
        assert_eq!(name_of(&n), b"btn01.png");
        assert_eq!(f, EeDataButtonFields { position: 7, hot_key_index: 11, column: 5, row: 2, id: 3 });
    }

    #[test]
    fn damage_rows_copy_every_column() {
        let mut r = DbDamageTable::zeroed();
        for (k, d) in r.damage.iter_mut().enumerate() {
            *d = k as i32 * 3;
        }
        assert_eq!(DbDamageTable::from_bytes(&r.to_bytes()).damage, r.damage);
    }

    #[test]
    fn a_sound_keeps_its_volume_as_a_factor() {
        let mut r = DbSound::zeroed();
        (r.max_instances, r.category, r.unused_priority, r.looping, r.volume) = (4, 2, 9, 3, 80);
        let f = sound_fields(&r);
        assert_eq!(f, EeDataSoundFields { volume: 80.0 * 0.01, max_instances: 4, category: 2, l24: 9, looping: true });
    }

    #[test]
    fn a_graphic_effect_names_its_media_and_links() {
        let mut r = DbGraphicEffect::zeroed();
        (r.id, r.kind, r.media_index, r.height, r.start_size) = (5, 0x23, -1, 2.5, 1.5);
        (r.linked_effect_index1, r.linked_effect_index2, r.linked_effect_index3) = (3, -1, 0);
        (r.is_scenario_listed, r.ends_with_unit_or_duration, r.detail_level) = (1, 1, 2);
        let (f, l) = graphic_effect_fields(&r).unwrap();
        assert_eq!((f.id, f.kind, f.size, f.start_size, f.detail_level), (5, 0x23, 2.5, 1.5, 2));
        assert!(f.is_scenario_listed && f.ends_with_unit_or_duration && !f.is_emit_flat && !f.flag1);
        assert_eq!(l.media, -1);
        assert_eq!(l.linked, [3, u32::MAX, 0]);
        r.id = 0;
        assert_eq!(graphic_effect_fields(&r), None);
    }

    #[test]
    fn a_song_plays_the_nano_songs_in_space() {
        let mut r = DbMusic::zeroed();
        r.file_name[..4].copy_from_slice(b"song");
        r.in_epoch[13] = 7;
        r.in_epoch[0] = 1;
        r.reverb_mix = 0.5;
        let record = DbMusic::from_bytes(&r.to_bytes());
        let (f, n) = (music_fields(&record), music_file_name(&record));
        assert_eq!(name_of(&n), b"song");
        assert!(f.in_epoch[0] && !f.in_epoch[1] && f.in_epoch[13] && f.in_epoch[14]);
        assert_eq!(f.reverb_mix, 0.5);
        let flags = music_epochs(&record);
        assert_eq!(flags.iter().filter(|f| **f).count(), 2);
        let m = new_music_record(&[b'n'; 80], [1.0, 2.0, 3.0, 4.0]);
        assert_eq!(&m.file_name[..0x33], &[b'n'; 0x33][..]);
        assert_eq!(m.file_name[0x33], 0);
        assert_eq!((m.reverb_gain, m.reverb_time, m.in_epoch), (1.0, 4.0, [1; 14]));
    }

    #[test]
    fn a_graphic_record_fills_its_states_by_the_stored_order() {
        let mut r = DbGraphicObject::zeroed();
        (r.media_index, r.kind, r.is_drawn, r.alpha_reference, r.max_mip_levels_to_drop) = (12, 5, 0, 50, 3);
        (r.first_frame13, r.last_frame13, r.hold_time13, r.sound1_index13, r.sound1_frame13) = (10, 19, 7, 4, 2);
        (r.first_frame0, r.last_frame0, r.unused_hold_time0) = (0, 4, 99);
        (r.first_frame4, r.last_frame4, r.hold_time4, r.is_speed_scaled4) = (5, 3, 8, 1);
        r.shares_frames2 = 1;
        let mut f = graphic_object_default();
        let s = graphic_object_fields(&r, &mut f);
        assert_eq!((f.media_index, f.kind, f.is_drawn, f.max_mip_levels_to_drop), (12, 5, false, 3));
        assert_eq!(f.alpha_reference, 50.0 * 0.01);
        assert_eq!((f.start_frames[13], f.last_frames[13], f.frame_counts[13], f.hold_times[13]), (10, 19, 10, 7));
        assert_eq!((s.sound1[13], f.sound1_frames[13], s.sound2[13]), (4, 2, 0));
        assert_eq!((f.hold_times[0], f.frame_counts[0]), (300000, 5));
        // states 4 and 5 have no sounds; a range backwards wraps its count
        assert_eq!((s.sound1[4], s.sound2[5], f.sound1_frames[4]), (EE_DATA_NO_SOUND, EE_DATA_NO_SOUND, u32::MAX));
        assert_eq!(f.frame_counts[4], 3_u32.wrapping_sub(5).wrapping_add(1));
        assert!(f.is_speed_scaled[4] && f.shares_frames[2] && !f.shares_frames[1]);
        let d = graphic_object_default();
        assert_eq!((d.media_index, d.kind, d.opacity, d.is_drawn, d.create_mip_maps), (-1, u32::MAX, 0.01, true, true));
    }

    #[test]
    fn tag_points_match_every_kind_they_start_with() {
        assert_eq!(tag_point_kinds(b"impact01"), vec![6, 7]);
        assert_eq!(tag_point_kinds(b"weapon_mount_2"), vec![9, 30, 31, 33]);
        assert_eq!(tag_point_kinds(b"attack"), Vec::<i32>::new());
        assert_eq!(tag_point_kinds(b"end_2dfire"), vec![56]);
        assert_eq!(tag_point_kinds(b""), Vec::<i32>::new());
    }

    /// The original loops of `EEGraphicObject::LoadMedia` (the C++ before this round), over a map that keeps the
    /// first value of a key.
    fn frame_maps_by_the_original(parts: &[GraphicFramePart<'_>]) -> Vec<std::collections::BTreeMap<u32, i32>> {
        let mut maps = vec![std::collections::BTreeMap::new(); 15];
        let mut names: Vec<(Vec<u8>, usize)> = Vec::new();
        let mut next = 0;
        for p in parts {
            if !(p.frame_count > 4 && p.shares) {
                continue;
            }
            let index = match p.model {
                Some(m) if !m.is_empty() => match names.iter().find(|(n, _)| n.as_slice() == m) {
                    Some((_, k)) => *k,
                    None => {
                        names.push((m.to_vec(), next));
                        next += 1;
                        next - 1
                    }
                },
                _ => 14,
            };
            let map = &mut maps[index];
            let mut frame = p.start;
            while frame <= p.last {
                if (frame - p.start) % 2 == 1 {
                    if p.frame_count % 2 != 0 || frame != p.last {
                        map.entry(frame).or_insert(-1);
                    } else {
                        map.entry(frame - 1).or_insert(1);
                    }
                }
                frame += 1;
            }
        }
        maps
    }

    #[test]
    fn frame_maps_equal_the_original_loops() {
        let models: [&[u8]; 4] = [b"a.cem", b"b.cem", b"", b"a.cem"];
        let mut seed = 12345u32;
        let mut next = |n: u32| {
            seed = seed.wrapping_mul(1103515245).wrapping_add(12345);
            (seed >> 16) % n
        };
        for _ in 0..2000 {
            let parts: Vec<GraphicFramePart<'_>> = (0..14)
                .map(|_| {
                    let start = next(20);
                    let last = start + next(12);
                    GraphicFramePart {
                        frame_count: last - start + 1,
                        shares: next(3) != 0,
                        start,
                        last,
                        model: match next(5) {
                            4 => None,
                            k => Some(models[k as usize]),
                        },
                    }
                })
                .collect();
            let mut maps = vec![std::collections::BTreeMap::new(); 15];
            let slots = graphic_frame_maps(&parts, |slot, frame, value| {
                maps[slot as usize].entry(frame).or_insert(value);
            });
            assert_eq!(maps, frame_maps_by_the_original(&parts));
            for (p, s) in parts.iter().zip(&slots) {
                assert_eq!(*s >= 0, p.frame_count > 4 && p.shares);
            }
        }
    }
}

#[path = "simulation_data.rs"]
mod simulation_data;
pub use simulation_data::{hit_factors, linked, targeting_weights, ButtonRef, SimulationData};

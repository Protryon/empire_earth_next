//! The rows of dbobjects, dbtechtree, dbcalamity, dbareaeffect, dbfamily and dbcivpowers that the code itself names: each by its id in the
//! data, with the number the game knows it by. A technology's number is its `id`, any other row's its place; neither
//! moves when a mod adds rows.
//!
//! This is the only place that ties the two together. Code names a row as `known::unit::B_DOCK`, never as a number,
//! and `check` compares the list with the data when the game loads it.

use crate::content::Index;
use crate::ids::{CalamityId, CivPower, ClassId, FamilyId, TechnologyId};

/// A row's number that has no type of its own yet.
const fn number(number: i32) -> i32 {
    number
}

const fn class_number(class: ClassId) -> i32 {
    class.raw() as i32
}

const fn calamity_number(calamity: CalamityId) -> i32 {
    calamity.raw() as i32
}

macro_rules! known {
    ($(#[$doc:meta])* $module:ident: $type:ty, $new:expr, $raw:expr; $($name:ident = $number:literal, $id:literal;)*) => {
        $(#[$doc])*
        pub mod $module {
            #[allow(unused_imports)]
            use super::*;
            $(pub const $name: $type = $new($number);)*
            /// Every row above: its number and its id.
            pub const ALL: &[(i32, &str)] = &[$(($raw($name), $id)),*];
            /// Their names here, in the same order.
            pub(super) const NAMES: &[&str] = &[$(stringify!($name)),*];
        }
    };
}

known! {
    /// The units, by their unit type.
    unit: ClassId, ClassId::new, class_number;
    PRIEST = 1, "priest";
    ARCH03_SIMPLE_BOWMAN = 10, "arch03_simple_bowman";
    ARCH06_CAVALRY_ARCHER = 11, "arch06_cavalry_archer";
    ARCH04_CHARIOT_ARCHER = 12, "arch04_chariot_archer";
    GUN_SPEAR04_STONE_THROWER = 14, "gun_spear04_stone_thrower";
    ARCH05_COMPOSITE_BOW = 15, "arch05_composite_bow";
    ARCH05_CROSS_BOW = 16, "arch05_cross_bow";
    ARCH06_LONG_BOW = 17, "arch06_long_bow";
    INF01_CLUBMAN = 20, "inf01_clubman";
    INF04_SHORT_SWORD = 22, "inf04_short_sword";
    INF06_LONGSWORD = 23, "inf06_longsword";
    INF04_PHALANX = 25, "inf04_phalanx";
    CITIZEN = 32, "citizen";
    B_BARRACKS = 34, "b_barracks";
    B_TOWN_CENTER = 35, "b_town_center";
    B_DOCK = 36, "b_dock";
    B_HOUSE = 37, "b_house";
    RES_STONE_MINE = 38, "res_stone_mine";
    B_TEMPLE = 39, "b_temple";
    B_CAPITOL = 41, "b_capitol";
    B_FARM = 42, "b_farm";
    B_SETTLEMENT = 43, "b_settlement";
    B_GUARD_TOWER_PALEO = 47, "b_guard_tower_paleo";
    RES_GOLD_MINE = 50, "res_gold_mine";
    B_GRANARY = 52, "b_granary";
    B_ARCHERY_RANGE = 54, "b_archery_range";
    RES_FORAGE_BUSH = 55, "res_forage_bush";
    W_LIGHTHOUSE_AT_ALEXANDRIA = 59, "w_lighthouse_at_alexandria";
    B_UNIVERSITY = 60, "b_university";
    B_HOSPITAL = 62, "b_hospital";
    B_SIEGE_FACTORY = 63, "b_siege_factory";
    B_STABLE = 64, "b_stable";
    B_NAVY_YARD = 65, "b_navy_yard";
    B_AIRPORT = 66, "b_airport";
    X_MISSILE_BASE = 67, "x_missile_base";
    B_TANK_FACTORY = 68, "b_tank_factory";
    B_CYBER_FACTORY = 69, "b_cyber_factory";
    A_FIGHTER10_SOPWITH_CAMEL_F_1 = 72, "a_fighter10_sopwith_camel_f_1";
    A_CARRIERFIGHTER12_F_14 = 80, "a_carrierfighter12_f_14";
    A_CARRIERFIGHTER11_CORSAIR1 = 85, "a_carrierfighter11_corsair1";
    A_BALLOON10_OBSERVATION_BALLOON = 90, "a_balloon10_observation_balloon";
    INF05_PILUM = 96, "inf05_pilum";
    SIEGE04_TOWER = 103, "siege04_tower";
    GUN_SIEGE06_TREBUCHET = 105, "gun_siege06_trebuchet";
    GUN_SIEGE09_SERPENTINE_CANNON = 107, "gun_siege09_serpentine_cannon";
    S02_FISHING_BOAT_STONE = 108, "s02_fishing_boat_stone";
    S04_FISHING_BOAT_BRONZE = 109, "s04_fishing_boat_bronze";
    S11_ENTERPRISE_AIRCRAFT_CARRIER = 126, "s11_enterprise_aircraft_carrier";
    CAV04_BRONZE_SPEAR_CAVALRY = 137, "cav04_bronze_spear_cavalry";
    CAV06_KNIGHT = 139, "cav06_knight";
    GUN_CANNON09_BRONZE_CANNON = 142, "gun_cannon09_bronze_cannon";
    GUN_SPEAR06_BALISTAE = 144, "gun_spear06_balistae";
    B_AA10_GUN_88MM = 145, "b_aa10_gun_88mm";
    B_AA13_MISSILE_TOWER = 147, "b_aa13_missile_tower";
    S10_CRUISER = 163, "s10_cruiser";
    H2_4_HANNIBAL_MORALE = 165, "h2_4_hannibal_morale";
    HURRICANE = 182, "hurricane";
    X_MECH_ZEUS_PROTOTYPE = 194, "x_mech_zeus_prototype";
    X04_TROJAN_HORSE = 209, "x04_trojan_horse";
    S11_FISHING_BOAT_MODERN = 211, "s11_fishing_boat_modern";
    PARACHUTE_BOMB = 213, "parachute_bomb";
    PROPHET = 216, "prophet";
    PATHPOINT = 223, "pathpoint";
    RES_IRON = 224, "res_iron";
    CAV07_ROYAL_CUIRASSIER_SWORD = 236, "cav07_royal_cuirassier_sword";
    TREE_01_MAPLE = 238, "tree_01_maple";
    TREE_02_MAPLE = 239, "tree_02_maple";
    B_AIRPORT_RUNWAY = 240, "b_airport_runway";
    S02_STONE_FRIGATE_WAR_RAFT = 242, "s02_stone_frigate_war_raft";
    W_TEMPLE_OF_ZEUS = 245, "w_temple_of_zeus";
    WAYPOINT = 260, "waypoint";
    RES_GIRAFFE = 292, "res_giraffe";
    B_GATE_DIGITAL = 294, "b_gate_digital";
    FOUNDATION_2X2 = 306, "foundation_2x2";
    FOUNDATION_3X3 = 307, "foundation_3x3";
    SIEGE06_HEAVY_TOWER = 308, "siege06_heavy_tower";
    S09_ROYAL_GALLEON = 309, "s09_royal_galleon";
    FOUNDATION_1X1 = 310, "foundation_1x1";
    CAV07_CARABINEERS_GUN = 311, "cav07_carabineers_gun";
    CAV09_IMPERIAL_CUIRASSIER_SWORD = 312, "cav09_imperial_cuirassier_sword";
    RES_SHARK = 314, "res_shark";
    RES_FISH = 315, "res_fish";
    RES_GOAT = 326, "res_goat";
    RES_EAGLE = 327, "res_eagle";
    B_TANK_OBSTACLE = 328, "b_tank_obstacle";
    TREE_12_SPRUCE = 337, "tree_12_spruce";
    TREE_03_SPRUCE = 338, "tree_03_spruce";
    TREE_07_SPRUCE = 339, "tree_07_spruce";
    TREE_09_SPRUCE = 340, "tree_09_spruce";
    TREE_10_SPRUCE = 341, "tree_10_spruce";
    TREE_11_SPRUCE = 342, "tree_11_spruce";
    TREE_15_CACTUS = 343, "tree_15_cactus";
    TREE_16_CACTUS = 344, "tree_16_cactus";
    TREE_19 = 345, "tree_19";
    TREE_20 = 346, "tree_20";
    TREE_18 = 350, "tree_18";
    TREE_24 = 351, "tree_24";
    TREE_25 = 352, "tree_25";
    TREE_21_PALM = 353, "tree_21_palm";
    X_CAMERA_OBJECT = 359, "x_camera_object";
    FOUNDATION_6X6 = 360, "foundation_6x6";
    VOLCANO = 366, "volcano";
    VOLCANO_PROJECTILE = 367, "volcano_projectile";
    INF08_HALBERDIER = 368, "inf08_halberdier";
    RES_HORSE = 373, "res_horse";
    S10_NAVAL_MINE = 386, "s10_naval_mine";
    B_GATE_WW1 = 442, "b_gate_ww1";
    B_GATE_IMPERIAL = 443, "b_gate_imperial";
    B_GATE_MIDDLE = 444, "b_gate_middle";
    B_GATE_BRONZE = 454, "b_gate_bronze";
    AMB_STARFISH3 = 460, "amb_starfish3";
    B_GUARD_TOWER_COPPER = 461, "b_guard_tower_copper";
    B_GUARD_TOWER_BRONZE = 462, "b_guard_tower_bronze";
    B_GUARD_TOWER_MIDDLE = 463, "b_guard_tower_middle";
    B_GUARD_TOWER_IMPERIAL = 464, "b_guard_tower_imperial";
    B_GUARD_TOWER_WW1 = 465, "b_guard_tower_ww1";
    B_GUARD_TOWER_DIGITAL = 466, "b_guard_tower_digital";
    B_WALL_COPPER = 467, "b_wall_copper";
    B_WALL_BRONZE = 468, "b_wall_bronze";
    B_WALL_MIDDLE = 469, "b_wall_middle";
    B_WALL_IMPERIAL = 470, "b_wall_imperial";
    B_WALL_WW1 = 471, "b_wall_ww1";
    B_WALL_DIGITAL = 472, "b_wall_digital";
    B_GATE_COPPER = 473, "b_gate_copper";
    X11_HAUPTMANN_DURER_PROPHET = 475, "x11_hauptmann_durer_prophet";
    X_FLARE_2 = 477, "x_flare_2";
    FEMALE_CITIZEN = 480, "female_citizen";
    A_BALLOON09_HOT_AIR_BALLOON = 511, "a_balloon09_hot_air_balloon";
    AMB_CATTAILS_1 = 564, "amb_cattails_1";
    B_CYBER_LABORATORY = 586, "b_cyber_laboratory";
    X_PILLBOX = 606, "x_pillbox";
    ANTI_MATTER_STORM = 660, "anti_matter_storm";
    RES_DOLPHIN = 661, "res_dolphin";
    B_FORTRESS = 672, "b_fortress";
    A_CARRIERFIGHTER13_AVENGER = 680, "a_carrierfighter13_avenger";
    B_GRANARY_IMPROVED = 698, "b_granary_improved";
    FOUNDATION_AIRPORT = 717, "foundation_airport";
    EMISSARY = 724, "emissary";
    FLAMING_ARROW = 725, "flaming_arrow";
    ARCH03_SIMPLE_BOWMAN_FLAMING = 726, "arch03_simple_bowman_flaming";
    B_SPACE_DOCK = 728, "b_space_dock";
    ARCH05_COMPOSITE_BOW_FLAMING = 729, "arch05_composite_bow_flaming";
    SP15_CAPITAL_SHIP = 730, "sp15_capital_ship";
    A_CATALINA = 731, "a_catalina";
    X04_ROMAN_LEGIONNAIRE = 732, "x04_roman_legionnaire";
    ARCH06_LONG_BOW_FLAMING = 733, "arch06_long_bow_flaming";
    A_PARATROOPER_PLANE = 737, "a_paratrooper_plane";
    PILUM = 740, "pilum";
    N14_ANTI_MISSILE_BATTERY = 741, "n14_anti_missile_battery";
    INF04_SHORT_SWORD_CRUSADER = 742, "inf04_short_sword_crusader";
    INF06_LONGSWORD_CRUSADER = 743, "inf06_longsword_crusader";
    CAV04_BRONZE_SPEAR_CAVALRY_CRUSADER = 744, "cav04_bronze_spear_cavalry_crusader";
    CAV06_KNIGHT_CRUSADER = 745, "cav06_knight_crusader";
    INF15_CYBER_NINJA = 748, "inf15_cyber_ninja";
    CP_MISSILE_BASE = 749, "cp_missile_base";
    CP_ICBM = 750, "cp_icbm";
    INF10_RADIO_MAN = 751, "inf10_radio_man";
    B_PRIEST_TOWER = 752, "b_priest_tower";
    SP15_SPACE_CARRIER = 755, "sp15_space_carrier";
    SP15_SPACE_TRANSPORT = 756, "sp15_space_transport";
    SP15_SPACE_FIGHTER = 758, "sp15_space_fighter";
    B_GUARD_TOWER_SPACE = 765, "b_guard_tower_space";
    B_WALL_SPACE = 766, "b_wall_space";
    B_GATE_SPACE = 767, "b_gate_space";
    B_AA15_MISSILE_TOWER = 768, "b_aa15_missile_tower";
    B_SPACE_TURRET = 770, "b_space_turret";
    INF10_SAS_EXPLOSIVE_EXPERT = 771, "inf10_sas_explosive_expert";
    BOMB_FOR_SAS_EXPLOSIVE_EXPERT = 773, "bomb_for_sas_explosive_expert";
    CAPITAL_SHIP_SPECIAL_WEAPON = 777, "capital_ship_special_weapon";
    A_CARRIER_FIGHTER11_DAUNTLESS = 780, "a_carrier_fighter11_dauntless";
    A_CARRIER_FIGHTER11_ZERO = 781, "a_carrier_fighter11_zero";
    B_GATE_PALISADES = 785, "b_gate_palisades";
    B_GUARD_TOWER_PALISADES = 786, "b_guard_tower_palisades";
    B_TELEPORTER = 787, "b_teleporter";
    W_ORBITAL_SPACE_STATION = 799, "w_orbital_space_station";
    B_MARKET_CP = 801, "b_market_cp";
    B_GUARD_TOWER_BAMBOO = 802, "b_guard_tower_bamboo";
    METEOR = 805, "meteor";
    A_FIGHTER15_PLANETARY_FIGHTER = 816, "a_fighter15_planetary_fighter";
    B_ROBOTIC_FARM = 826, "b_robotic_farm";
    SPACE_FALLOW_FARM = 827, "space_fallow_farm";
    X_CAPITAL_SHIP_YAMATO = 828, "x_capital_ship_yamato";
    IWO_JIMA_HILLTOP = 830, "iwo_jima_hilltop";
}

known! {
    /// The technologies, by their `id`. The epochs are not here: their numbers move.
    tech: TechnologyId, TechnologyId::new, TechnologyId::raw;
    ZZZVOLCANO = 1017, "zzzvolcano";
    ZZZHURRICANE = 1022, "zzzhurricane";
    B_TOWN_CENTER = 1025, "b_town_center";
    B_SETTLEMENT = 1028, "b_settlement";
    B_CAPITOL = 1053, "b_capitol";
    CITIZEN = 1074, "citizen";
    CLOAKING_EFFECT = 1085, "cloaking_effect";
    METEOR_STORM = 1089, "meteor_storm";
    FEMALE_CITIZEN = 1451, "female_citizen";
    TELEPORT = 1916, "teleport";
    CONSCRIPTION_SPELL = 1920, "conscription_spell";
    B_DOCK = 2023, "b_dock";
    W_LIGHTHOUSE_OF_ALEXANDRIA = 3047, "w_lighthouse_of_alexandria";
    SIMPLE_BOWMAN_FLAMING_RESEARCH = 3059, "simple_bowman_flaming_research";
    SIMPLE_BOWMAN_RESEARCH = 3060, "simple_bowman_research";
    SHORTSWORD_UPGRADE_CRUSADERS = 4080, "shortsword_upgrade_crusaders";
    SHORTSWORD_UPGRADE = 4081, "shortsword_upgrade";
    CONSCRIPTION_UPGRADE = 5005, "conscription_upgrade";
    COMPOSITE_BOW_UPGRADE = 5080, "composite_bow_upgrade";
    COMPOSITE_BOW_FLAMING_UPGRADE = 5081, "composite_bow_flaming_upgrade";
    LONG_BOW_FLAMING_UPGRADE = 6078, "long_bow_flaming_upgrade";
    LONGSWORD_UPGRADE_CRUSADERS = 6079, "longsword_upgrade_crusaders";
    LONG_BOW_UPGRADE = 6080, "long_bow_upgrade";
    LONGSWORD_UPGRADE = 6081, "longsword_upgrade";
    KNIGHT_UPGRADE = 6087, "knight_upgrade";
    KNIGHT_UPGRADE_CRUSADERS = 6094, "knight_upgrade_crusaders";
    CONQUISTADORS_SPELL = 7020, "conquistadors_spell";
    B_NAVY_YARD = 10007, "b_navy_yard";
    B_AIRPORT = 10008, "b_airport";
    INF13_SENTINEL = 13012, "inf13_sentinel";
    INF14_GUARDIAN = 14101, "inf14_guardian";
    B_SPACE_DOCK = 15000, "b_space_dock";
    B_SPACE_TURRET = 15009, "b_space_turret";
    B_WALL_SPACE = 15013, "b_wall_space";
    B_GATE_SPACE = 15014, "b_gate_space";
    W_FUTURE_RESEARCH_SENTINEL = 15020, "w_future_research_sentinel";
    INF15_WATCHMAN = 15027, "inf15_watchman";
    W_ORBITAL_SPACE_STATION = 15029, "w_orbital_space_station";
    ROBOTIC_FARM_UPGRADE = 15036, "robotic_farm_upgrade";
}

known! {
    /// The calamities and spells, by their row in dbcalamity (a disabled unit's reason, among others).
    calamity: CalamityId, CalamityId::new, calamity_number;
    VOLCANO = 9, "volcano";
    TIME_WARP = 15, "time_warp";
    TELEPORT = 16, "teleport";
    FLAMING_ARROWS = 23, "flaming_arrows";
    FA_FIRE = 24, "fa_fire";
    MIND_CONTROL = 26, "mind_control";
    LOGIC_BOMB = 28, "logic_bomb";
}

known! {
    /// The area effects, by their row in dbareaeffect.
    area_effect: i32, number, number;
    CLOAKING_FROM_CAPITOL = 46, "cloaking_from_capitol";
}

known! {
    /// The unit families, by their row in dbfamily.
    family: FamilyId, FamilyId::new, FamilyId::raw;
    RESOURCE = 1, "resource";
    BUILDING = 3, "building";
    AIRCRAFT = 5, "aircraft";
    HERO = 8, "hero";
    SHIP = 9, "ship";
    HELICOPTER = 16, "helicopter";
    ANIMAL = 17, "animal";
    FISH = 18, "fish";
    BOMBER = 20, "bomber";
    MINES = 22, "mines";
    AMBIENT = 35, "ambient";
    TOWERS = 37, "towers";
    ATOMIC_BOMBER = 42, "atomic_bomber";
    WALLS = 44, "walls";
    AA_BUILDING = 46, "aa_building";
    ICBM = 55, "icbm";
    SPACE_FIGHTER = 57, "space_fighter";
    TOWER_SPACE_TURRET = 59, "tower_space_turret";
}

known! {
    /// The special powers of civilizations, by their row in dbcivpowers.
    civ_power: CivPower, CivPower::of_row, CivPower::row;
    FLAMING_ARROWS = 0, "flaming_arrows";
    SLAVERY = 1, "slavery";
    PRIEST_TOWER = 2, "priest_tower";
    CRUSADERS = 3, "crusaders";
    FANATICISM = 4, "fanaticism";
    EMISSARIES = 5, "emissaries";
    EXPLORATION = 6, "exploration";
    INSURANCE = 7, "insurance";
    METALLURGY = 8, "metallurgy";
    ADVANCED_MINING = 9, "advanced_mining";
    PATHFINDING = 10, "pathfinding";
    CAMOUFLAGE = 11, "camouflage";
    BUNDESWEHR = 12, "bundeswehr";
    PARATROOPERS = 14, "paratroopers";
    ADAPTATION = 19, "adaptation";
    EXPANSIONISM = 20, "expansionism";
    CONQUISTADORS = 21, "conquistadors";
    JUST_IN_TIME_MANUFACTURING = 22, "just_in_time_manufacturing";
}

/// Whether the rows the code names are where it takes them to be. A row that the data does not have is no fault: what
/// the code does with it then never happens.
pub fn check(table: &str, index: &Index) -> Result<(), String> {
    let known = match table {
        "dbobjects" => unit::ALL,
        "dbtechtree" => tech::ALL,
        "dbcalamity" => calamity::ALL,
        "dbareaeffect" => area_effect::ALL,
        "dbfamily" => family::ALL,
        "dbcivpowers" => civ_power::ALL,
        _ => return Ok(()),
    };
    for (number, id) in known {
        let place = index.keys.get(id.as_bytes());
        let there = index.ids.get(&i64::from(*number));
        if place.is_some_and(|p| *p != i64::from(*number)) || (place.is_none() && there.is_some()) {
            let there = there.map_or("nothing".into(), |t| String::from_utf8_lossy(t));
            return Err(format!("{table}: the game takes {id} to be number {number}, and the data has {there} there"));
        }
    }
    Ok(())
}

/// The number of a row by its path in source text, such as `ee_data::known::unit::B_DOCK`, for the tests that compare
/// the constants of the sources.
pub fn number_of_path(path: &str) -> Option<i64> {
    let (rows, names, name) = match path.strip_prefix("ee_data::known::")?.split_once("::")? {
        ("unit", name) => (unit::ALL, unit::NAMES, name),
        ("tech", name) => (tech::ALL, tech::NAMES, name),
        ("calamity", name) => (calamity::ALL, calamity::NAMES, name),
        ("area_effect", name) => (area_effect::ALL, area_effect::NAMES, name),
        ("family", name) => (family::ALL, family::NAMES, name),
        ("civ_power", name) => (civ_power::ALL, civ_power::NAMES, name),
        _ => return None,
    };
    names.iter().position(|known| *known == name).map(|at| i64::from(rows[at].0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::Content;

    fn index(table: &str) -> std::sync::Arc<Index> {
        let db = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/db");
        let read =
            move |name: &str| ["csv", "yaml"].iter().find_map(|e| std::fs::read(db.join(format!("{name}.{e}"))).ok());
        Content::new(Box::new(read)).ids(table).unwrap_or_else(|e| panic!("{}", String::from_utf8_lossy(&e.text)))
    }

    #[test]
    fn every_row_the_code_names_is_in_the_data() {
        for (table, known) in [
            ("dbobjects", unit::ALL),
            ("dbtechtree", tech::ALL),
            ("dbcalamity", calamity::ALL),
            ("dbareaeffect", area_effect::ALL),
            ("dbfamily", family::ALL),
            ("dbcivpowers", civ_power::ALL),
        ] {
            let index = index(table);
            check(table, &index).unwrap();
            for (number, id) in known {
                assert_eq!(index.keys.get(id.as_bytes()), Some(&i64::from(*number)), "{table}: {id}");
            }
        }
    }

    #[test]
    fn a_row_elsewhere_is_told_and_a_row_left_out_is_not() {
        let named = |rows: &[(i64, &str)]| {
            let mut index = Index::default();
            for (number, id) in rows {
                index.keys.insert(id.to_string().into(), *number);
                index.ids.insert(*number, id.to_string().into());
            }
            check("dbobjects", &index)
        };
        let dock = i64::from(unit::B_DOCK.raw());
        assert_eq!(named(&[]), Ok(()));
        assert_eq!(named(&[(dock, "b_dock")]), Ok(()));
        assert!(named(&[(dock + 5000, "b_dock")]).unwrap_err().contains("b_dock to be number 36"));
        assert!(named(&[(dock, "other")]).unwrap_err().contains("has other there"));
    }
}

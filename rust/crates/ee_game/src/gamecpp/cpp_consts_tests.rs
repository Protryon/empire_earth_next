//! The C++ constants the Graphics Thread's and the Map's Rust bodies take as numbers (once `static_assert`s in
//! EERenderObject.cpp, EEEffectHost.cpp, EEMiniMap.cpp, EEMap.cpp and EETile.cpp: render_object.rs, effect_host.rs,
//! minimap.rs, map.rs, tile.rs), read from the headers themselves.

use std::collections::HashMap;
use std::sync::OnceLock;

/// The headers the C++ names come from.
const HEADERS: [&str; 8] = [
    "include/rust/sim/unit_ids.h",
    "include/rust/sim/game_ids.h",
    "include/rust/sim/tech_consts.h",
    "include/rust/render/gestate.h",
    "include/ee/EEMap.h",
    "include/rust/sim/tech_tree_ids.h",
    "include/ee/EEStringIDs.h",
    "include/ee/EETechTreeTechID.h",
];

/// A C++ constant's value: `#define NAME value` or an enumerator `NAME = value,` of the headers.
fn c(name: &str) -> i64 {
    static TABLE: OnceLock<HashMap<String, i64>> = OnceLock::new();
    let table = TABLE.get_or_init(|| {
        let mut t = HashMap::new();
        for h in HEADERS {
            let path = format!("{}/../../../{h}", env!("CARGO_MANIFEST_DIR"));
            let text = std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
            for line in String::from_utf8_lossy(&text).lines() {
                let words: Vec<&str> = line.split_whitespace().collect();
                let (n, v) = match words.as_slice() {
                    ["#define", n, v, ..] => (*n, *v),
                    [n, "=", v, ..] => (*n, v.trim_end_matches(',')),
                    ["const", _, n, "=", v, ..] => (*n, v.trim_end_matches(';')),
                    _ => continue,
                };
                let v = match v.strip_prefix("0x") {
                    Some(h) => i64::from_str_radix(h, 16),
                    None => v.parse(),
                };
                if let Ok(v) = v {
                    t.entry(n.to_string()).or_insert(v);
                }
            }
        }
        t
    });
    *table.get(name).unwrap_or_else(|| panic!("{name} not in the headers"))
}

fn check(pairs: &[(&str, i64)]) {
    for (name, value) in pairs {
        assert_eq!(c(name), *value, "{name}");
    }
}

/// Once EERenderObject.cpp's static_assert "render_object.rs constants".
#[test]
fn render_object_rs_constants() {
    check(&[
        ("kUnitTypeRoboticFarm", 0x33a),
        ("kUnitTypeSpaceTurret", 0x302),
        ("kUnitTypeOrbitalSpaceStation", 0x31f),
        ("kAreaEffectMorale", 2),
        ("kAreaEffectMoraleFromBuildings", 5),
        ("kAreaEffectMoraleFromMilitaryHeroes", 6),
        ("kStageOpModulate", 2),
    ]);
    assert_eq!(ee_render::gfx::lighting::EeGfxLighting::DimUnit as i32, 10);
}

/// Once EEEffectHost.cpp's static_assert "gamecpp effect_host.rs".
#[test]
fn effect_host_rs_constants() {
    check(&[
        ("kTerrainDeepWater", 1),
        ("kTerrainShallowWater", 10),
        ("kUnitCategoryGate", 0x19),
        ("kUnitTypeWallSpace", 0x2fe),
        ("kUnitTypeGateSpace", 0x2ff),
        ("kUnitTypeTownCenter", 0x23),
        ("kUnitTypeCapitol", 0x29),
        ("kUnitTypeResGiraffe", 0x124),
        ("kUnitTypeResHorse", 0x175),
        ("kGoalLocation", 1),
        ("kGoalAttackUnit", 2),
        ("kGoalUnloadTransport", 8),
        ("kGoalLoadGarrison", 12),
        ("kTechEpochAtomicWW2", 10),
        ("kPixelFormatA8R8G8B8", 0),
        ("kSurfaceSystemMemory", 4),
    ]);
}

/// Once EEMiniMap.cpp's "gamecpp minimap.rs", EEMap.cpp's "gamecpp map.rs" and EETile.cpp's "gamecpp tile.rs".
#[test]
fn minimap_map_and_tile_rs_constants() {
    check(&[
        ("kUnitCategoryResource", 1),
        ("kUnitTypeResForageBush", 0x37),
        ("kUnitTypeAirport", 0x42),
        ("kResourceStone", 4),
        ("kResourceGold", 5),
        ("kResourceIron", 6),
        ("kUnitTypeCameraObject", 0x167),
        ("kTerrainSpace", 12),
    ]);
}

/// The save's strings and chunk tags (persist_save.rs; once EESaveLoad.cpp's static_assert "gamecpp persist_save.rs").
#[test]
fn persist_save_rs_constants() {
    use super::persist_save::*;
    check(&[
        ("IDS_FILE_COULDNT_BE_OPENED", PS_IDS_FILE_COULDNT_BE_OPENED),
        ("IDS_SAVE_GAME_INCOMPATIBLE_WITH_THIS_VERSION", PS_IDS_SAVE_GAME_INCOMPATIBLE),
        ("IDS_SAVE_GAME_CONTAINS_INVALID_DATA", PS_IDS_SAVE_GAME_INVALID_DATA),
        ("IDS_SAVE_GAME_IS_MISSING_DATA_AND_CANNOT", PS_IDS_SAVE_GAME_MISSING_DATA),
        ("IDS_THERE_ARE_TOO_MANY_PLAYERS_IN_LOBBY", PS_IDS_TOO_MANY_PLAYERS_IN_LOBBY),
        ("IDS_PLAYER_DOES_NOT_EXIST_IN_SAVED", PS_IDS_PLAYER_NOT_IN_SAVED),
        ("IDS_THIS_SAVED_GAME_REQUIRES_PLAYERS", PS_IDS_SAVED_GAME_REQUIRES_PLAYERS),
        ("IDS_THERE_ARE_TOO_MANY_PLAYERS_TO_PLAY", PS_IDS_TOO_MANY_PLAYERS_TO_PLAY),
        ("IDS_THIS_IS_NOT_VALID_MULTIPLAYER_SCENARIO", PS_IDS_NOT_VALID_MULTIPLAYER_SCENARIO),
        ("IDS_ERROR_CREATING_FILE", PS_IDS_ERROR_CREATING_FILE),
        ("IDS_ERROR_SAVING_FILE", PS_IDS_ERROR_SAVING_FILE),
        ("IDS_INVALID_FILE_NAME", PS_IDS_INVALID_FILE_NAME),
        ("kPersistentChecksum", PS_TAG_CHECKSUM),
        ("kPersistentSeed", PS_TAG_SEED),
        ("kPersistentCamera", PS_TAG_CAMERA),
        ("kPersistentMap", PS_TAG_MAP),
        ("kPersistentPlayers", PS_TAG_PLAYERS),
        ("kPersistentScenario", PS_TAG_SCENARIO),
        ("kPersistentWorld", PS_TAG_WORLD),
        ("kPersistentEffects", PS_TAG_EFFECTS),
        ("kPersistentMultiplayer", PS_TAG_MULTIPLAYER),
        ("kPersistentEnvironment", PS_TAG_ENVIRONMENT),
        ("kPersistentCalamities", PS_TAG_CALAMITIES),
    ]);
}

/// The session's strings (server.rs; once EEServer.cpp's id cases).
#[test]
fn server_rs_strings() {
    use super::server::{SS_IDS_HOST_IS_NOT_RESPONDING, SS_IDS_MSG_GAME, SS_IDS_SECONDS};
    check(&[
        ("IDS_MSG_GAME", SS_IDS_MSG_GAME),
        ("IDS_HOST_IS_NOT_RESPONDING_PLEASE_WAIT", SS_IDS_HOST_IS_NOT_RESPONDING),
        ("IDS_SECONDS", SS_IDS_SECONDS),
    ]);
}

/// Once EEPlayer.cpp's static_assert "ee_game tech_tree load.rs".
#[test]
fn tech_tree_load_rs_constants() {
    check(&[
        ("kTechEpochPrehistoric", 0),
        ("kTechNone", 100000),
        ("kTechFirstNodeID", 1000),
        ("IDS_PREHISTORIC_AGE", 30145),
    ]);
}

/// Once Empire Earth.cpp's static_asserts for calamity.rs, startup.rs, and EEPlayer.cpp's EeCpBehavior check.
#[test]
fn calamity_startup_and_cp_behavior_invariants() {
    check(&[
        ("kActionAttackEnemyUnit", 2001),
        ("kActionCalamityPreCast", 2030),
        ("kActionSpecialLocation", 2032),
        ("kActionIdle", 5000),
        ("kActionOpen", 15000),
        ("kMovementAir", 1),
        ("kMovementSea", 4),
        ("kUnitTypeCapitol", 0x29),
        ("kUnitCategoryGate", 0x19),
        ("kGoalCastCalamity", 11),
        ("kTechConscriptionSpell", 1920),
        ("kEffect2DLightning", 0x8),
        ("kEffect3DDisease", 0x23),
        ("kEffect3DTracerBeam", 0x40),
        ("kCalamityStartSound", 2),
        ("IDS_ARIAL", 1),
        ("IDS_TIMES_NEW_ROMAN", 2),
        ("IDS_COURIER_NEW", 3),
        ("IDS_TAHOMA", 4),
        ("IDS_CIVILIZATIONS", 29783),
        ("IDS_EMPIRE_EARTH_ART_OF_CONQUEST_REQUIRES_SOUND", 5865),
        ("IDS_ERROR_CANT_RUN_16EA", 5866),
        ("kSoundHotKeyAlarm", 0x3c2),
        ("kPixelFormatZPrefer16", 12),
    ]);
    assert_eq!(
        core::mem::size_of::<ee_sim::cp::init::EeCpBehavior>(),
        core::mem::size_of::<ee_data::tables::EeDataCpBehavior>(),
    );
}

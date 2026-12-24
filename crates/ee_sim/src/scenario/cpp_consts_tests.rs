//! The C++ constants the scenario manager's Rust numbers equal (once the Scenario Manager's C++ `static_assert`s): the
//! string ids of the lists' built-ins and of the text import's errors (`ee/EEStringIDs.h`), the effect texts' sound
//! and goal action (`ee/EESoundObject.h`, `ee/EEUnitAction.h`), the object reads' water terrains (`ee/EEMap.h`),
//! read from the headers themselves.

use crate::unit_ids::EEUnitActionID;
use std::collections::HashMap;
use std::sync::OnceLock;

use super::lists::ListText;
use super::text::TextError;
use crate::game_ids::EETerrainType::{kTerrainDeepWater, kTerrainShallowWater};

/// The headers the C++ names come from.
const EE_SCENARIO_CPPC_HEADERS: [&str; 3] =
    ["crates/ee_base/src/string_ids.rs", "crates/ee_sim/src/game_ids.rs", "crates/ee_sim/src/unit_ids.rs"];

/// A C++ constant's value: `#define NAME value` or an enumerator `NAME = value,` of the headers.
fn c(name: &str) -> i64 {
    static TABLE: OnceLock<HashMap<String, i64>> = OnceLock::new();
    let table = TABLE.get_or_init(|| {
        let mut t = HashMap::new();
        for h in EE_SCENARIO_CPPC_HEADERS {
            let path = format!("{}/../../{h}", env!("CARGO_MANIFEST_DIR"));
            let text = std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
            for line in String::from_utf8_lossy(&text).lines() {
                let words: Vec<&str> = line.split_whitespace().collect();
                let (n, v) = match words.as_slice() {
                    ["#define", n, v, ..] => (*n, *v),
                    [n, "=", v, ..] => (*n, v.trim_end_matches(',')),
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

#[test]
fn list_built_in_names_are_the_string_ids() {
    let ids = [
        (ListText::Copy, "IDS_COPY"),
        (ListText::Exists, "IDS_EXISTS"),
        (ListText::AlwaysTrue, "IDS_ALWAYS_TRUE"),
        (ListText::DoNothing, "IDS_DO_NOTHING"),
        (ListText::NoObject, "IDS_NONE"),
        (ListText::OffMap, "IDS_OFF_MAP"),
        (ListText::PreviousLocation, "IDS_PREVIOUS_LOCATION"),
    ];
    for (text, name) in ids {
        assert_eq!(i64::from(text.string_id()), c(name), "{name}");
    }
}

#[test]
fn text_import_errors_are_the_string_ids() {
    let ids = [
        (TextError::Token, "IDS_IS_INVALID_TOKEN"),
        (TextError::EffectId, "IDS_IS_INVALID_EFFECT_ID_FOR_TOKEN"),
        (TextError::EffectType, "IDS_IS_INVALID_EFFECT_TYPE_TO_BE_TOKEN"),
        (TextError::EffectName, "IDS_TEXT_FILE_EFFECT_NAME_DOES_NOT_MATCH_SCENARIOS"),
        (TextError::ConditionId, "IDS_IS_INVALID_CONDITION_ID_FOR_TOKEN"),
        (TextError::ConditionType, "IDS_IS_INVALID_CONDITION_TYPE_TO_BE_TOKEN"),
        (TextError::ConditionName, "IDS_TEXT_FILE_EFFECT_NAME_DOES_NOT_MATCH_SCENARIOS_2747"),
        (TextError::Player, "IDS_INVALID_PLAYER_NUMBER_FOR_THIS_SCENARIO"),
    ];
    for (error, name) in ids {
        assert_eq!(i64::from(error.string_id()), c(name), "{name}");
    }
}

#[test]
fn effect_texts_and_object_reads_use_the_game_numbers() {
    assert_eq!(0x1b7, c("kSoundTrumpets"));
    assert_eq!(EEUnitActionID::kActionWaitForGarrisonCost as i64, c("kActionWaitForGarrisonCost"));
    assert_eq!(kTerrainDeepWater as i64, c("kTerrainDeepWater"));
    assert_eq!(kTerrainShallowWater as i64, c("kTerrainShallowWater"));
}

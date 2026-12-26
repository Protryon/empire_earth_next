//! port: the computer player menu (docs/Ai/AI_LUA_PLAN.md 3.3) the LAN lobby's player menu and Diplomacy's computer
//! rows share: each AI of the manifest with `lobby_difficulties` at each of them, named "<AI> (<difficulty>)".

#[cfg(not(target_os = "unknown"))]
use crate::cp_engine;
use ee_data::player::ComputerEngine;

/// A computer player's AI and difficulty (a lobby slot's options 6 and 7; the default: the classic at the
/// game's difficulty).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ComputerChoice {
    /// the AI: the lobby's engine choice
    pub engine: ComputerEngine,
    /// its own difficulty (an index into gameoptions.yaml `difficulties`); None the game's
    pub difficulty: Option<u8>,
}

/// An AI the menu offers, one line per difficulty.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ComputerAi {
    /// its engine choice ([`ComputerChoice::engine`])
    pub engine: ComputerEngine,
    pub name: String,
    /// its difficulties in the menu's order (indices into gameoptions.yaml `difficulties`)
    pub difficulties: Vec<u8>,
}

/// Whether the running game's Lock Difficulty holds: no computer's AI or difficulty changes. A multiplayer game's
/// only (the LAN lobby's choice; a single player game offers none, so a remembered lock does not hold there). Every
/// machine reads the same world options, so Diplomacy's menu and the change's receivers (gamecpp message.rs) agree.
#[cfg(not(target_os = "unknown"))]
pub fn difficulty_locked(sim_world: &ee_sim::World) -> bool {
    let o = &sim_world.game_options.fields;
    o.is_multiplayer && o.lock_difficulty
}

/// The AIs the menu offers in its order ([`cp_engine::lobby_ais`]), each with the difficulties the rules list.
#[cfg(not(target_os = "unknown"))]
pub fn ais() -> Vec<ComputerAi> {
    let data = crate::gamecpp::database::data();
    // a difficulty id's index in gameoptions.yaml (None: it lists no such difficulty)
    let difficulty = |id: &Vec<u8>| {
        let index = data.rules.game_options.difficulties.iter().position(|d| d.id == *id)?;
        u8::try_from(index).ok()
    };
    cp_engine::lobby_ais()
        .into_iter()
        .map(|(engine, ai)| ComputerAi {
            engine,
            name: ai_name(&ai.id).map(|name| String::from_utf8_lossy(&name).into_owned()).unwrap_or_default(),
            difficulties: ai.lobby_difficulties.iter().filter_map(difficulty).collect(),
        })
        .filter(|ai| !ai.difficulties.is_empty())
        .collect()
}

/// An AI's name by its id, as the AI lists show it: the classic's is a text of the game, another's the manifest's.
/// None for an AI that the manifest does not list.
#[cfg(not(target_os = "unknown"))]
pub fn ai_name(id: &[u8]) -> Option<Vec<u8>> {
    match cp_engine::choice_of(id)? {
        ComputerEngine::Classic => Some(crate::gamecpp::wstr::text(ee_base::string_ids::IDS_AI_CLASSIC)),
        other => cp_engine::choice_name(other),
    }
}

/// The menu's computers: each AI at each of its difficulties, in the menu's order.
pub fn choices(ais: &[ComputerAi]) -> Vec<ComputerChoice> {
    ais.iter()
        .flat_map(|ai| ai.difficulties.iter().map(|&d| ComputerChoice { engine: ai.engine, difficulty: Some(d) }))
        .collect()
}

/// A computer as the menu names it, "<AI> (<difficulty>)": `other` names an AI the menu does not offer, `difficulty` is
/// the difficulty's name.
pub fn label(ais: &[ComputerAi], engine: ComputerEngine, other: &str, difficulty: &str) -> String {
    let ai = ais.iter().find(|ai| ai.engine == engine).map(|ai| ai.name.as_str());
    format!("{} ({difficulty})", ai.unwrap_or(other))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ComputerEngine::{Classic, Listed};

    fn menu() -> Vec<ComputerAi> {
        vec![
            ComputerAi { engine: Classic, name: "Classic".into(), difficulties: vec![0, 1, 2] },
            ComputerAi { engine: Listed(1), name: "Age of AI".into(), difficulties: vec![2] },
            ComputerAi { engine: Listed(0), name: "Boom".into(), difficulties: vec![0] },
        ]
    }

    #[test]
    fn each_ai_at_each_of_its_difficulties_in_the_menu_s_order() {
        let choice = |engine, d| ComputerChoice { engine, difficulty: Some(d) };
        assert_eq!(
            choices(&menu()),
            [choice(Classic, 0), choice(Classic, 1), choice(Classic, 2), choice(Listed(1), 2), choice(Listed(0), 0)]
        );
        assert!(choices(&[]).is_empty());
    }

    #[test]
    fn each_ai_of_the_menu_goes_by_its_name() {
        assert_eq!(label(&menu(), Classic, "Computer", "Hard"), "Classic (Hard)");
        assert_eq!(label(&menu(), Listed(1), "Computer", "Hard"), "Age of AI (Hard)");
        assert_eq!(
            label(&menu(), Listed(7), "Computer", "Medium"),
            "Computer (Medium)",
            "an AI the menu does not offer"
        );
    }
}

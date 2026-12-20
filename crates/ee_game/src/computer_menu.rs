//! port: the computer player menu (docs/AI_LUA_PLAN.md 3.3) the LAN lobby's player menu and Diplomacy's computer
//! rows share: each AI of the manifest with `lobby_difficulties` at each of them, named "<AI> (<difficulty>)".

use crate::cp_engine;

/// A computer player's AI and difficulty (a lobby slot's options 6 and 7; the default: the classic at the game's
/// difficulty).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ComputerChoice {
    /// the AI: the lobby's engine choice (`EEGameOptionsPlayer::mEngine`: 0 the classic, 1 random, 2 + k the AI
    /// manifest's entry k)
    pub engine: u8,
    /// its own difficulty (an index into gameoptions.yaml `difficulties`); None the game's
    pub difficulty: Option<u8>,
}

/// An AI the menu offers, one line per difficulty.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComputerAi {
    /// its engine choice ([`ComputerChoice::engine`])
    pub engine: u8,
    /// its name (None: the classic: [`CLASSIC_NAME`], or Diplomacy's player with a name of its own)
    pub name: Option<String>,
    /// its difficulties in the menu's order (indices into gameoptions.yaml `difficulties`)
    pub difficulties: Vec<u8>,
}

/// Whether the running game's Lock Difficulty holds: no computer's AI or difficulty changes. A multiplayer game's
/// only (the LAN lobby's choice; a single player game offers none, so a remembered lock does not hold there). Every
/// machine reads the same world options, so Diplomacy's menu and the change's receivers (gamecpp message.rs) agree.
pub fn difficulty_locked(sim_world: &ee_sim::World) -> bool {
    let o = crate::gamecpp::records::world_options(crate::gamecpp::records::world_handle(&sim_world.shared));
    o.mIsMultiplayer && o.mLockDifficulty
}

/// The AIs the menu offers in its order ([`cp_engine::lobby_ais`]), each with the difficulties the rules list.
pub fn ais() -> Vec<ComputerAi> {
    let rules = ee_data::ffi::game_rules();
    // a difficulty id's index in gameoptions.yaml (None: it lists no such difficulty)
    let difficulty = |id: &Vec<u8>| {
        let index = rules.game_options.difficulties.iter().position(|d| d.id == *id)?;
        u8::try_from(index).ok()
    };
    cp_engine::lobby_ais()
        .into_iter()
        .filter_map(|(choice, ai)| {
            Some(ComputerAi {
                engine: u8::try_from(choice).ok()?,
                name: (choice != cp_engine::CHOICE_CLASSIC).then(|| String::from_utf8_lossy(&ai.name).into_owned()),
                difficulties: ai.lobby_difficulties.iter().filter_map(difficulty).collect(),
            })
        })
        .filter(|ai| !ai.difficulties.is_empty())
        .collect()
}

/// The menu's computers: each AI at each of its difficulties, in the menu's order.
pub fn choices(ais: &[ComputerAi]) -> Vec<ComputerChoice> {
    ais.iter()
        .flat_map(|ai| ai.difficulties.iter().map(|&d| ComputerChoice { engine: ai.engine, difficulty: Some(d) }))
        .collect()
}

/// A computer as the menu names it, "<AI> (<difficulty>)": `classic` names the classic (and an AI the menu does not
/// offer), `difficulty` is the difficulty's name.
pub fn label(ais: &[ComputerAi], engine: u8, classic: &str, difficulty: &str) -> String {
    let ai = ais.iter().find(|ai| ai.engine == engine).and_then(|ai| ai.name.as_deref());
    format!("{} ({difficulty})", ai.unwrap_or(classic))
}

/// The classic's name wherever computers are told apart by their AI.
pub const CLASSIC_NAME: &str = "Classic";

/// An AI's short name by its id (None: an AI the manifest does not list).
pub fn ai_name(id: &[u8]) -> Option<String> {
    if cp_engine::choice_of(id)? == cp_engine::CHOICE_CLASSIC {
        return Some(CLASSIC_NAME.into());
    }
    cp_engine::entry_by_id(id).map(|ai| String::from_utf8_lossy(&ai.name).into_owned())
}

/// A computer's name in the game's texts ([`ee_sim::world::game_hooks::SharedWorld::shown_name`]): one still called
/// "Computer" by its AI `ai`, None for one with a name of its own or an AI the manifest does not list. The stored name
/// stays: it is in the saves, the checksums and the statistics' numbering.
pub fn shown_name(stored: &[u8], ai: &[u8]) -> Option<Vec<u8>> {
    named_by_ai(stored).then(|| ai_name(ai).map(String::into_bytes)).flatten()
}

/// A computer without a name of its own: still called "Computer" (in the game's language).
fn named_by_ai(stored: &[u8]) -> bool {
    ee_base::util::strings::resource_string(ee_base::string_ids::IDS_COMPUTER as u16)
        .is_some_and(|default| stored == default.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn menu() -> Vec<ComputerAi> {
        vec![
            ComputerAi { engine: 0, name: None, difficulties: vec![0, 1, 2] },
            ComputerAi { engine: 3, name: Some("Age of AI".into()), difficulties: vec![2] },
            ComputerAi { engine: 2, name: Some("Boom".into()), difficulties: vec![0] },
        ]
    }

    #[test]
    fn each_ai_at_each_of_its_difficulties_in_the_menu_s_order() {
        let choice = |engine, d| ComputerChoice { engine, difficulty: Some(d) };
        assert_eq!(choices(&menu()), [choice(0, 0), choice(0, 1), choice(0, 2), choice(3, 2), choice(2, 0)]);
        assert!(choices(&[]).is_empty());
    }

    #[test]
    fn the_classic_is_named_by_the_menu_s_owner() {
        assert_eq!(label(&menu(), 0, CLASSIC_NAME, "Hard"), "Classic (Hard)");
        assert_eq!(label(&menu(), 0, "Napoleon", "Easy"), "Napoleon (Easy)");
        assert_eq!(label(&menu(), 3, "Computer", "Hard"), "Age of AI (Hard)");
        assert_eq!(label(&menu(), 9, "Computer", "Medium"), "Computer (Medium)", "an AI the menu does not offer");
    }

    /// Only a computer still called "Computer" takes its AI's name in the texts.
    #[test]
    fn a_computer_with_a_name_of_its_own_keeps_it() {
        assert!(named_by_ai(b"Computer"));
        assert!(!named_by_ai(b"Computer #2"));
        assert!(!named_by_ai(b"Napoleon"));
        assert!(!named_by_ai(b""));
        assert_eq!(shown_name(b"Napoleon", b"classic_lua"), None);
    }
}

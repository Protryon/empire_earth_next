//! The running game as the mods' handlers see it. The host implements [`Game`] over its world; nothing here knows how.

use crate::editor::Editor;
use ee_data::mod_commands::CommandValue;
use ee_data::mod_events::ScriptValue;
use ee_data::traits::LayerChoice;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameKind {
    RandomMap,
    Scenario,
    Campaign,
}

impl GameKind {
    pub fn word(self) -> &'static str {
        match self {
            GameKind::RandomMap => "random_map",
            GameKind::Scenario => "scenario",
            GameKind::Campaign => "campaign",
        }
    }
}

/// A player's number in the game: 0 is nature.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct PlayerNumber(pub u32);

/// What a script reads of a player (`ee.player(n)`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PlayerFacts {
    /// The premade civilization's file name, or the name that its player gave it.
    pub civilization: String,
    /// The file name of the premade civilization (`None`: the player made it).
    pub premade: Option<String>,
    pub computer: bool,
    pub epoch: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TechnologyFacts {
    pub researched: bool,
    /// Not hidden from the player by a scenario or a mod.
    pub shown: bool,
    /// The player can research it, or build its unit, now.
    pub available: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Resource {
    Food,
    Wood,
    Stone,
    Gold,
    Iron,
}

impl Resource {
    pub const ALL: [Resource; 5] = [Resource::Food, Resource::Wood, Resource::Stone, Resource::Gold, Resource::Iron];

    pub fn word(self) -> &'static str {
        ["food", "wood", "stone", "gold", "iron"][self as usize]
    }
}

/// What a handler changes of a player. Units are named by their unit types, technologies by their ids.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change {
    ShowTechnology {
        technology: i32,
        shown: bool,
    },
    /// A technology, or an epoch by its number.
    Research(i32),
    /// The amounts in [`Resource::ALL`]'s order: all of them or none.
    Spend([i32; 5]),
    ConvertUnits {
        from: i32,
        to: i32,
    },
    AddTag(String),
    /// A declared trait, by its name among all mods' (`<mod's id>/<name>`).
    GiveTrait(String),
    ReplaceUnit {
        from: i32,
        to: i32,
    },
    TextureLayer {
        name: String,
        choice: LayerChoice,
    },
}

/// The game a handler runs in. An event that a change makes calls the handlers again before the change returns.
pub trait Game {
    fn kind(&self) -> GameKind;
    fn player(&self, player: PlayerNumber) -> Option<PlayerFacts>;
    /// The tags of the player's civilization: the premade one's file name, and what mods gave it.
    fn tags(&self, player: PlayerNumber) -> Vec<String>;
    /// None when the player has no technology of that id.
    fn technology(&self, player: PlayerNumber, technology: i32) -> Option<TechnologyFacts>;
    fn resource(&self, player: PlayerNumber, resource: Resource) -> i64;
    /// Whether it was done; false only when the player has too little to spend. An error says why it cannot be.
    fn change(&self, player: PlayerNumber, change: Change) -> Result<bool, String>;
    /// The player whose game this machine shows; None when none is in play.
    fn watching(&self) -> Option<PlayerNumber>;
    /// Which of the 5 sets of pictures the panels of this machine's game have.
    fn panel_age(&self) -> Option<u32>;
    /// The scenario editor, for the handlers of what this machine shows, while it is open.
    fn editor(&self) -> Option<&dyn Editor> {
        None
    }
    /// Sends a command of the mod `owner` (its id) as this machine's player -> false when the game takes no input now.
    fn send(&self, owner: &str, name: &str, values: Vec<CommandValue>) -> Result<bool, String>;
    /// A property's value, by its place in [`crate::Loaded::properties`] and what it belongs to (0 for the game).
    fn property(&self, property: usize, owner: i64) -> ScriptValue;
    fn set_property(&self, property: usize, owner: i64, value: ScriptValue) -> Result<(), String>;
}

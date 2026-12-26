//! `EECheatCodes` (src/Empire Earth/Empire Earth/EECheatCodes.cpp): the cheat table built from the string
//! resources, the chat line's parse ("goto x y", "find [player] id", a code with a trailing number), the lookup,
//! the code list for the chat log and `ApplyCheatCode` dispatch. The game supplies text and camera commands.
//! Accepted actions run against the simulation session.
//!
//! Texts are the game's UTF-8 bytes (D6); lowering and the character steps are ee_plat_core's `PlatMbs*`, as the
//! C++ called them.

use crate::game_ids::ResourceType;
use crate::ids::PlayerId;
use ee_data::cheat_codes::{Codes, Input};
#[cfg(not(test))]
mod actions;
#[cfg(not(test))]
pub use actions::CheatOutput;

/// `all your base`' and `my name is methos`' order.
const ALL: [ResourceType; 5] =
    [ResourceType::STONE, ResourceType::GOLD, ResourceType::WOOD, ResourceType::FOOD, ResourceType::IRON];

/// A decoded action for one player.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheatAction {
    /// `RevealMap`: every unit of the player killed (`all` false: the local player's selection and viewed unit
    /// spared)
    Kill {
        all: bool,
    },
    /// `ExploreMap`, `MakeWorldVisible` (the local player only: a message), `ResearchAll`
    Explore,
    MakeVisible,
    ResearchAll,
    /// `AdvanceEpoch(epoch)` (the epoch's checks are the C++'s)
    AdvanceEpoch(i32),
    RestorePower,
    Heal,
    Refuel,
    /// `ToggleInstantBuild`
    ToggleInstantBuild,
    /// `SetPhysicsFlagForPlayer` (`win`: the game ends as a victory when the player is the local one) and
    /// `ClearPhysicsFlagForPlayer` (as a defeat)
    EndGame {
        win: bool,
    },
    /// `AddResource(resource, amount)`, `ClearResource(resource)`
    AddResource(ResourceType, i32),
    ClearResource(ResourceType),
}

/// Application services used by the cheat decoder.
pub trait CheatHost {
    /// `gResource->GetString(id)`'s bytes
    fn string(&mut self, id: u32) -> Vec<u8>;
    /// `gCommunications->GetIsMultiplayerSession()`
    fn multiplayer(&mut self) -> bool;
    /// `gUserInterface->AddChatLogEntry(line, 0)`
    fn chat(&mut self, line: &[u8]);
    /// "goto": the camera to the map's closest tile of (x, y), when there is a map and a tile
    fn goto(&mut self, x: f32, y: f32, sim_world: &mut crate::World);
    /// "find": the camera to the unit's tile, when there is such a unit
    fn find(&mut self, id: u32, sim_world: &mut crate::World);
}

/// The desktop's localized cheat decoder and camera callbacks.
#[derive(Debug, Default)]
pub struct EeAppCheats(Codes);

impl EeAppCheats {
    pub fn new(h: &mut impl CheatHost) -> Self {
        Self(Codes::new(|id| h.string(id)))
    }

    pub fn look_up(&self, h: &mut impl CheatHost, text: &[u8]) -> i32 {
        self.0.look_up(|| h.multiplayer(), text)
    }

    /// `ParseCheatCode`: "goto x y" and "find [player] id" move the camera (code 0); otherwise a trailing number is
    /// the parameter (`parameter` untouched when none) and the rest, lowered, is looked up.
    pub fn parse(
        &self,
        h: &mut impl CheatHost,
        text: &[u8],
        code: &mut i32,
        parameter: &mut i32,
        sim_world: &mut crate::World,
    ) {
        *code = match self.0.parse(text, parameter, || h.multiplayer()) {
            Input::Code(value) => value,
            Input::Goto([x, y]) => {
                h.goto(x, y, sim_world);
                0
            }
            Input::Find(id) => {
                h.find(id, sim_world);
                0
            }
        };
    }

    pub fn list(&self, h: &mut impl CheatHost) {
        for line in Codes::list(|id| h.string(id)) {
            h.chat(&line);
        }
    }
}

/// A parsed invocation, after resolving the sender's network slot.
/// The kill command can name a different player in its parameter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CheatCall {
    pub code: i32,
    pub player: PlayerId,
    pub parameter: i32,
}

/// An admitted code can issue several actions. Pause at a local output
/// so a visibility message is sent before the next action runs.
pub struct CheatPlan {
    player: PlayerId,
    actions: std::vec::IntoIter<CheatAction>,
    list: bool,
}

impl CheatPlan {
    pub fn decode(call: CheatCall, enabled: bool, count: u32) -> Option<Self> {
        use CheatAction::*;
        let CheatCall { code, mut player, parameter } = call;
        if !enabled || (code != 1 && code != 0x17 && u32::from(player.raw()) >= count) {
            return None;
        }
        let resources = || ALL.map(|r| AddResource(r, 100000));
        let actions = match code {
            1 => {
                // With eleven or more players, a direct slot has priority
                // over the alternate form that adds ten to the slot.
                let target = parameter as u32;
                let all = target < count;
                let slot = if all { target } else { target.checked_sub(10)? };
                if slot >= count {
                    return None;
                }
                player = PlayerId::from_index(slot as usize)?;
                vec![Kill { all }]
            }
            2 => vec![EndGame { win: true }],
            3 => vec![Explore],
            4 => vec![MakeVisible],
            5 => vec![AddResource(ResourceType::GOLD, 1000)],
            7 => vec![AddResource(ResourceType::WOOD, 1000)],
            6 => vec![AddResource(ResourceType::FOOD, 1000)],
            8 => vec![AddResource(ResourceType::STONE, 1000)],
            9 => vec![AddResource(ResourceType::IRON, 1000)],
            0xb => resources().to_vec(),
            0xc => vec![AdvanceEpoch(parameter.wrapping_sub(1))],
            0xd => vec![ToggleInstantBuild],
            0xe => vec![ClearResource(ResourceType::GOLD)],
            0xf => vec![ClearResource(ResourceType::WOOD)],
            0x10 => vec![ClearResource(ResourceType::FOOD)],
            0x11 => vec![ClearResource(ResourceType::STONE)],
            0x12 => vec![ClearResource(ResourceType::IRON)],
            0x14 => ALL.map(ClearResource).to_vec(),
            0x15 => {
                let mut actions = resources().to_vec();
                actions.extend([Explore, MakeVisible, ToggleInstantBuild, ResearchAll]);
                actions
            }
            0x16 => vec![ResearchAll],
            0x17 => Vec::new(),
            0x1a => vec![EndGame { win: false }],
            0x18 => vec![RestorePower],
            0x19 => vec![Heal],
            0x1b => vec![Refuel],
            _ => return None,
        };
        Some(Self { player, actions: actions.into_iter(), list: code == 0x17 })
    }

    #[cfg(test)]
    pub(super) fn into_parts(self) -> (u32, Vec<CheatAction>, bool) {
        (self.player.raw().into(), self.actions.collect(), self.list)
    }

    #[cfg(not(test))]
    pub fn advance(
        &mut self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        sim_world: &mut crate::World,
    ) -> Option<CheatOutput> {
        if std::mem::take(&mut self.list) {
            return Some(CheatOutput::List);
        }
        self.actions.find_map(|action| action.apply(owner, self.player, sim_world))
    }
}

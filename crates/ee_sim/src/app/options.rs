//! The options of a game with its sixteen slots and its texts. The World holds the running game's
//! ([`crate::World::game_options`]), the lobby's ([`crate::World::lobby_options`]) and, in its
//! [`StagedGame`](crate::world::state::StagedGame), those of the game being made. A saved game's header, the last
//! game's options and the lobby's copies are values of their own.

use super::options_fields::{EeAppOptionsFields, EeAppOptionsPlayerFields};
use crate::ids::LobbySeat;
use crate::wide_text::WideText;

/// A slot: who plays it, and the player's name.
#[derive(Clone, Debug, PartialEq)]
pub struct GameOptionsPlayer {
    pub fields: EeAppOptionsPlayerFields,
    pub name: WideText,
}

/// An open slot with no name. (The name is empty, not null: a null [`WideText`] drops what is written to it.)
impl Default for GameOptionsPlayer {
    fn default() -> Self {
        Self { fields: EeAppOptionsPlayerFields::open(), name: WideText::new() }
    }
}

/// A game's options.
#[derive(Clone, Debug, PartialEq)]
pub struct GameOptions {
    pub fields: EeAppOptionsFields,
    /// By [`LobbySeat`]: player 1 has the first.
    pub players: [GameOptionsPlayer; LobbySeat::COUNT],
    pub campaign_name: WideText,
    pub scenario_name: WideText,
    /// A new game's random map generator, else the name of the file to load.
    pub map_type: WideText,
    /// A campaign scenario's map.
    pub map_name: WideText,
}

/// Every text is empty and every slot open.
impl Default for GameOptions {
    fn default() -> Self {
        Self::new(Default::default())
    }
}

impl GameOptions {
    /// These plain members, no texts and sixteen open slots.
    pub fn new(fields: EeAppOptionsFields) -> Self {
        Self {
            fields,
            players: Default::default(),
            campaign_name: WideText::new(),
            scenario_name: WideText::new(),
            map_type: WideText::new(),
            map_name: WideText::new(),
        }
    }

    /// The options name a campaign that has a checksum.
    pub fn is_campaign(&self) -> bool {
        self.fields.campaign_checksum > 0 && !self.campaign_name.bytes().is_empty()
    }

    /// The map of the campaign's scenario.
    pub fn campaign_map(&self) -> Option<&WideText> {
        (self.is_campaign() && !self.map_name.bytes().is_empty()).then_some(&self.map_name)
    }

    /// The slot of this seat.
    pub fn seat(&self, seat: LobbySeat) -> &GameOptionsPlayer {
        &self.players[seat.index()]
    }

    /// As [`Self::seat`], to change it.
    pub fn seat_mut(&mut self, seat: LobbySeat) -> &mut GameOptionsPlayer {
        &mut self.players[seat.index()]
    }

    /// The slot of the player with this id. Player 0, the world's own, has none.
    pub fn player(&self, id: usize) -> Option<&GameOptionsPlayer> {
        self.players.get(id.checked_sub(1)?)
    }

    /// As [`Self::player`], to change it.
    pub fn player_mut(&mut self, id: usize) -> Option<&mut GameOptionsPlayer> {
        self.players.get_mut(id.checked_sub(1)?)
    }

    /// The editor's default scenario as the file to load. The load type changes only once a World is published.
    pub fn select_default_scenario(&mut self, published: bool, name: &[u8]) {
        if published {
            self.fields.load_type = 1;
        }
        self.map_type.assign_bytes(name);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_scenarios_keep_the_load_type_until_a_world_is_published() {
        let mut options = GameOptions::default();
        options.fields.load_type = 3;
        options.select_default_scenario(false, b"ScenDefault.scn");
        assert_eq!(options.fields.load_type, 3);
        assert_eq!(options.map_type.bytes(), b"ScenDefault.scn");
        options.select_default_scenario(true, b"ScenDefault.scx\0ignored");
        assert_eq!(options.fields.load_type, 1);
        assert_eq!(options.map_type.bytes(), b"ScenDefault.scx");
    }

    #[test]
    fn a_player_has_the_slot_before_its_id_and_the_worlds_own_has_none() {
        let mut options = GameOptions::default();
        for id in [0, 17, usize::MAX] {
            assert!(options.player(id).is_none() && options.player_mut(id).is_none());
        }
        options.player_mut(1).unwrap().fields.color = 3;
        options.player_mut(16).unwrap().name.assign_bytes(b"last");
        assert_eq!(options.players[0].fields.color, 3);
        assert_eq!(options.player(16).unwrap().name.bytes(), b"last");
        assert_eq!(options.players[1], GameOptionsPlayer::default());
    }

    #[test]
    fn a_campaign_has_a_name_and_a_checksum_and_its_map_a_name() {
        let mut options = GameOptions::default();
        options.map_name.assign_bytes(b"First");
        options.campaign_name.assign_bytes(b"Greek");
        assert!(!options.is_campaign() && options.campaign_map().is_none());
        options.fields.campaign_checksum = 7;
        assert!(options.is_campaign());
        assert_eq!(options.campaign_map().unwrap().bytes(), b"First");
        options.map_name.clear();
        assert!(options.is_campaign() && options.campaign_map().is_none());
        options.campaign_name.clear();
        assert!(!options.is_campaign());
    }
}

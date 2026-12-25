//! What the players tab asks of the game.

use super::*;
use ee_sim::ai::seat::ComputerEngine;

/// The world's own player.
pub(crate) const GAIA: PlayerId = PlayerId::new(0).unwrap();

/// The resources a player row caps.
pub const CAPPED_RESOURCES: usize = 5;

/// The world and its players as the tab reads and changes them.
pub trait PlayersHost {
    /// Tells the mods of a moment of the game options page.
    fn tell_mods(&mut self, _event: ee_data::mod_events::ViewEvent, _world: &ee_sim::World) {}
    fn civilizations(
        &mut self,
        #[cfg(not(test))] owner: &dyn ee_sim::world::game_hooks::GameWorld,
        sim_world: &mut ee_sim::World,
    ) -> civs::Catalog;
    fn civilization(&mut self, player: PlayerId, sim_world: &ee_sim::World) -> Vec<u8>;
    /// Whether the player's civilization changed. `None` leaves it alone.
    fn apply_civilization(&mut self, player: PlayerId, file: Option<&[u8]>, sim_world: &mut ee_sim::World) -> bool;

    /// The number of AI engines a player can be given.
    fn engine_count(&mut self) -> u32;
    /// The active player changed: the unit and technology tabs follow.
    fn player_changed(&mut self, sim_world: &mut ee_sim::World);

    /// Sort the tech tree into the four lists of the technology page.
    fn collect_technologies(&mut self, sim_world: &mut ee_sim::World);
    fn technology_lists(&mut self, request: tech::Request, sim_world: &mut ee_sim::World) -> tech::Lists;

    fn player_name(&mut self, player: PlayerId, sim_world: &ee_sim::World) -> Vec<u8>;
    fn set_player_name(&mut self, player: PlayerId, name: &[u8], sim_world: &mut ee_sim::World);
    fn diplomacy_name(&mut self, player: PlayerId, sim_world: &ee_sim::World) -> String;

    /// The world's players, Gaia included.
    fn num_players(&mut self, sim_world: &ee_sim::World) -> u32;
    fn max_players(&mut self, sim_world: &ee_sim::World) -> u32;
    fn player_exists(&mut self, player: PlayerId, sim_world: &ee_sim::World) -> bool;
    fn is_computer(&mut self, player: PlayerId, sim_world: &ee_sim::World) -> bool;
    fn player_id(&mut self, player: PlayerId, sim_world: &ee_sim::World) -> Option<PlayerId>;
    /// Whether `player` holds `other` for an enemy. The other way round can differ.
    fn is_enemy(&mut self, player: PlayerId, other: PlayerId, sim_world: &ee_sim::World) -> bool;
    fn set_enemy(&mut self, player: PlayerId, other: PlayerId, enemy: bool, sim_world: &mut ee_sim::World);
    /// Post the action that changes the world's player count (Gaia included).
    fn post_player_count(&mut self, count: u32, sim_world: &mut ee_sim::World);

    fn resource_caps(&mut self, player: PlayerId, sim_world: &ee_sim::World) -> [i32; CAPPED_RESOURCES];
    fn set_resource_caps(&mut self, player: PlayerId, caps: [i32; CAPPED_RESOURCES], sim_world: &mut ee_sim::World);
    fn current_epoch(&mut self, player: PlayerId, sim_world: &ee_sim::World) -> u32;
    fn end_epoch(&mut self, player: PlayerId, sim_world: &ee_sim::World) -> u32;
    fn set_epochs(&mut self, player: PlayerId, epochs: std::ops::RangeInclusive<u32>, sim_world: &mut ee_sim::World);
    fn shared_los(&mut self, player: PlayerId, sim_world: &ee_sim::World) -> bool;
    fn set_shared_los(&mut self, player: PlayerId, shared: bool, sim_world: &mut ee_sim::World);
    /// Give the player a palette colour. Returns whether it had another one.
    fn apply_color(&mut self, player: PlayerId, color: u32, sim_world: &mut ee_sim::World) -> bool;

    /// The player's slot in the game options: palette colour, reserved for a computer, AI engine.
    fn option_color(&mut self, player: PlayerId, sim_world: &ee_sim::World) -> u32;
    fn set_option_color(&mut self, player: PlayerId, color: u32, sim_world: &mut ee_sim::World);
    fn option_cpu_only(&mut self, player: PlayerId, sim_world: &ee_sim::World) -> bool;
    fn set_option_cpu_only(&mut self, player: PlayerId, cpu_only: bool, sim_world: &mut ee_sim::World);
    fn option_engine(&mut self, player: PlayerId, sim_world: &ee_sim::World) -> ComputerEngine;
    fn set_option_engine(&mut self, player: PlayerId, engine: ComputerEngine, sim_world: &mut ee_sim::World);

    /// The computer player's flags, its citizen percentage (0 to 1, set in percent) and its AI engine.
    fn ai_flags(&mut self, player: PlayerId, sim_world: &ee_sim::World) -> [bool; EE_SCREENS_SEPL_AI_COUNT];
    fn set_ai_flags(
        &mut self,
        player: PlayerId,
        flags: [bool; EE_SCREENS_SEPL_AI_COUNT],
        sim_world: &mut ee_sim::World,
    );
    fn citizens(&mut self, player: PlayerId, sim_world: &ee_sim::World) -> f32;
    fn set_citizens(&mut self, player: PlayerId, percent: i32, sim_world: &mut ee_sim::World);
    fn apply_engine(&mut self, player: PlayerId, engine: ComputerEngine, sim_world: &mut ee_sim::World);

    fn unit_limits(&mut self, sim_world: &ee_sim::World) -> UnitLimits;
    fn population_limit(&mut self, sim_world: &ee_sim::World) -> i32;
    fn set_population_limit(&mut self, limit: i32, sim_world: &mut ee_sim::World);
    fn wonders_to_win(&mut self, sim_world: &ee_sim::World) -> i32;
    fn set_wonders_to_win(&mut self, wonders: i32, sim_world: &mut ee_sim::World);
    fn rule(&mut self, rule: Rule, sim_world: &ee_sim::World) -> bool;
    fn set_rule(&mut self, rule: Rule, on: bool, sim_world: &mut ee_sim::World);
    /// The same settings in the scenario's game options.
    fn set_option_unit_limit(&mut self, limit: i32, sim_world: &mut ee_sim::World);
    fn set_option_wonders(&mut self, wonders: i32, sim_world: &mut ee_sim::World);
    fn set_option_rule(&mut self, rule: Rule, on: bool, sim_world: &mut ee_sim::World);

    /// Have the load thread reload the player's tech tree, all of it when `full`.
    fn reload_tech_tree(&mut self, player: PlayerId, full: bool, sim_world: &mut ee_sim::World);
    fn redraw_minimap(&mut self, sim_world: &mut ee_sim::World);
    fn recolor_minimap(&mut self, sim_world: &mut ee_sim::World);
}

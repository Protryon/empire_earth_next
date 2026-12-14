//! The table of the game's functions the simulation calls (ee_sim::host::GameHost), registered at startup.

use ee_sim::host::GameHost;

/// The table (crates/ee_sim/src/host.rs).
pub(crate) static GAME_HOST: GameHost = GameHost {
    ee_units_g_calamity_create: crate::gamecpp::calamity_objects::start_cast,
    ee_units_snd_play: crate::gamecpp::unit_media::ee_units_snd_play,
    ee_units_media_load: crate::gamecpp::unit_media::ee_units_media_load,
    ee_gamecpp_calamity_class_can_cast: crate::gamecpp::calamity_objects::ee_gamecpp_calamity_class_can_cast,
    apply_unit_action: crate::gamecpp::unit_ai_host::apply_unit_action,
};

/// Registers the tables with the simulation (before any simulation call).
pub fn register() {
    ee_sim::host::register(&GAME_HOST);
}

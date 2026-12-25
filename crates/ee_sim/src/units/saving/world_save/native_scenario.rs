//! Install chunk 6 as a fresh scenario manager. Saved games keep pending
//! effects. Only the admitted session may replay those effects at startup.
use super::{NativeSetup, Phase};
use crate::{
    save_versions::LoadSource,
    scenario::{round::OfflineRound, stream::manager_load_version},
    units::game_over::OfflineVictory,
};

impl NativeSetup {
    pub fn stage_scenario(mut self, bytes: &[u8]) -> Result<Self, &'static str> {
        if self.phase != Phase::Units || self.round.is_some() {
            return Err("native scenario requires fresh installed units");
        }
        let world = &mut self.world;
        let options = world.standalone_options.ok_or("missing native scenario rules")?;
        let speed = world.standalone_speed().ok_or("missing native scenario clock")?;
        let manager = manager_load_version(world.scenario_mut(), bytes, self.version.into(), LoadSource::SavedGame)
            .map_err(|_| "invalid native scenario manager")?;
        let fields = &world.scenario().manager(manager).unwrap().fields;
        if !fields.time.is_finite() || !fields.trigger_timer.is_finite() {
            return Err("invalid native scenario time");
        }
        let victory = OfflineVictory {
            manager,
            enabled: options.victory,
            cinematic: false,
            scenario: options.is_scenario_game,
            local: Some(self.pending.seats.local),
            wonders: options.wonders_for_victory,
        };
        world.bind_offline_round(Some(victory));
        self.round =
            Some(OfflineRound { victory, difficulty: options.difficulty as i32, time_of_day: self.time_of_day, speed });
        Ok(self)
    }

    pub fn scenario_round(&self) -> Option<&OfflineRound> {
        self.round.as_ref()
    }
}

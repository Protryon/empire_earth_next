//! Bind the game-over decision to the live match. Defeat changes the team list
//! immediately, before the decision checks how many teams remain.
use ee_sim::units::game_over::{check_game_over, GameOverHost, RecoverUnit};
use ee_sim::world::{PlayerView, WorldRead, WorldView};

struct Game<'t> {
    token: &'t WorldRead,
    world: WorldView<'t>,
}

impl<'t> Game<'t> {
    fn player(&self, i: u64) -> Option<PlayerView<'t>> {
        self.world.player(i as usize)
    }
}
impl GameOverHost for Game<'_> {
    fn victory_enabled(&mut self) -> bool {
        self.world.victory_enabled()
    }
    fn num_players(&mut self) -> u64 {
        self.world.num_players()
    }
    fn scenario(&mut self) -> bool {
        ee_sim::world::view::world_options(false).mIsScenarioGame
    }
    fn defeat_without_recovery(&mut self) -> bool {
        ee_data::ffi::game_rules().game_options.defeat_without_recovery
    }
    fn teams(&mut self) -> usize {
        ee_sim::app::teams_ffi::count()
    }
    fn team_state(&mut self, team: usize) -> i64 {
        i64::from(crate::civilization::ee_gamecpp_wonder_state(team))
    }
    fn team_players(&mut self, team: usize) -> Vec<u64> {
        ee_sim::app::teams_ffi::players(team).into_iter().map(u64::from).collect()
    }
    fn exists(&mut self, player: u64) -> bool {
        self.player(player).is_some()
    }
    fn observer(&mut self, player: u64) -> bool {
        self.player(player).is_some_and(|p| p.observer())
    }
    fn end_of_game_count(&mut self, player: u64) -> i64 {
        self.player(player).map_or(0, |p| p.player().saved.mEndOfGameCount as i64)
    }
    fn game_result(&mut self, player: u64) -> u64 {
        self.player(player).map_or(0, |p| p.player().saved.mGameResult as u64)
    }
    fn is_human(&mut self, player: u64) -> bool {
        self.player(player)
            .is_some_and(|p| p.player().kind.mKind == ee_sim::units::player_kind::EeUnitsPlayerKindTag::Human)
    }
    fn remove(&mut self, won: bool, player: u64) {
        crate::gamecpp::world::ee_gamecpp_world_remove_player(
            crate::gamecpp::records::g_world() as *mut _,
            won,
            player as u32,
        );
    }
    fn set_result(&mut self, player: u64, result: i64) {
        if let Some(p) = self.player(player) {
            use ee_sim::units::player_rest::{game::ee_units_player_rest, EE_UNITS_PLAYER_REST_SET_GAME_RESULT};
            ee_units_player_rest(p.handle() as *mut _, EE_UNITS_PLAYER_REST_SET_GAME_RESULT, 0, result, 0);
        }
    }
    fn can_train(&mut self, player: u64) -> bool {
        use ee_sim::units::{player, player_econ};
        let Some(p) = self.player(player) else { return false };
        let Some(citizen) = p.player().objects.mTechnologies.and_then(|tree| {
            ee_sim::tech::tree_objects::tree_get(
                tree.to_raw() as usize,
                ee_sim::tech_tree_ids::EETechTreeTechID::kTechCitizen as i32,
            )
        }) else {
            return true;
        };
        let Some(refs) = player::refs_of(p.handle()) else { return false };
        player_econ::ee_units_player_virtual(
            &refs,
            player::EE_UNITS_PLAYER_CAN_AFFORD,
            citizen.to_raw() as *mut _,
            ee_sim::unit_ids::EEUnitTypeID::kUnitTypeCitizen as i64,
            1,
            true,
        ) != 0
    }
    fn complex_units(&mut self, player: u64) -> Vec<u64> {
        // `GetNextComplexUnit`'s walk: each unit's complex unit, in list order
        self.player(player).map_or_else(Vec::new, |p| ee_sim::units::player_units::player_unit_handles(p, true))
    }
    fn unit(&mut self, unit: u64) -> RecoverUnit {
        RecoverUnit::read(self.token, unit)
    }
}

pub(crate) fn result<'t>(token: &'t WorldRead, world: WorldView<'t>) -> i64 {
    if world.in_cinematic() {
        return 0;
    }
    check_game_over(&mut Game { token, world })
}

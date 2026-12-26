//! The post-game summary reads statistics and dispatches game effects without a toolkit form.

use crate::menu::post_game::{EeScreensPgsHistory, EeScreensPgsRecord, PostGameEvent, PostGameHost, StatsServer, Tab};
use crate::menu::post_game_calls;
use crate::ui_host::game_cpp::{Cpp, EeScreensShimText, Ffi};
use crate::ui_host::{game_calls, sgvw};
use ee_sim::units::player_stats::Statistic;

/// One dispatch reads a consistent archive even if a nested action starts
/// a new match and replaces the world's history.
pub(crate) struct GameHost {
    archive: std::sync::Arc<ee_sim::app::statistics::StatsHistory>,
}

impl GameHost {
    pub(crate) fn new(world: &ee_sim::World) -> Self {
        Self { archive: world.stats_history.clone() }
    }
}

/// The offline host has no live preferences or published World. Supply its
/// frozen statistics to the same readers as a desktop game.
pub(crate) fn summary(
    archive: ee_sim::app::statistics::StatsHistory,
    levels: [u32; 5],
) -> crate::iced_ui::post_game::Texts {
    let history = post_game_calls::history(&archive, levels);
    let mut host = GameHost { archive: std::sync::Arc::new(archive) };
    crate::iced_ui::post_game::Texts::from_history(&mut host, history)
}

pub(crate) fn opened(sim_world: &mut ee_sim::World) {
    dispatch(PostGameEvent::Open, sim_world);
}
pub(crate) fn closed(sim_world: &mut ee_sim::World) {
    dispatch(PostGameEvent::Close, sim_world);
}

/// One of the summary's events.
pub(crate) fn dispatch(event: PostGameEvent, sim_world: &mut ee_sim::World) {
    crate::menu::post_game::dispatch(&mut GameHost::new(sim_world), event, sim_world);
}

/// A name of the archive, read `which` of the world trace.
impl PostGameHost for GameHost {
    fn page(&mut self) -> u32 {
        sgvw::value("summary_page", 0, || Ffi.gv_pgs_page() as u32)
    }
    fn set_page(&mut self, page: Tab) {
        game_calls::pgs_set_page(&mut Ffi, page.page() as i32);
    }
    fn save_preferences(&mut self) {
        game_calls::save_preferences(&mut Ffi);
    }
    /// There is no service with a room to go back to.
    fn rejoin(&mut self) {}

    fn stats_server(&mut self) -> Option<StatsServer> {
        post_game_calls::stats_server(&mut Ffi)
    }
    fn send_report(&mut self, server: &StatsServer, message: &[u8]) {
        Ffi.pgs_send(EeScreensShimText::of(&server.host), server.port, EeScreensShimText::of(message));
    }

    fn clear_scenario(&mut self) {
        Ffi.intro_forget_scenario();
    }
    fn campaign_name(&mut self) -> Vec<u8> {
        sgvw::text("summary_campaign", 0, || post_game_calls::name(&self.archive.campaign_name))
    }
    fn load_campaign(&mut self, name: &[u8]) -> bool {
        Ffi.tp_pgs_campaign_load(EeScreensShimText::of(name))
    }
    fn set_campaign_name(&mut self, name: &[u8]) {
        Ffi.tp_pgs_campaign_name(EeScreensShimText::of(name));
    }
    fn prepare_campaign(&mut self) {
        game_calls::pgs_campaign_setup(&mut Ffi);
    }
    fn clear_campaign(&mut self) {
        game_calls::pgs_campaign_clear(&mut Ffi);
    }

    fn open_screen(&mut self, screen: crate::iced_ui::ScreenId, world: &mut ee_sim::World) {
        crate::ui_runtime::ui_objects_ffi::open_form(screen, world);
    }
    fn close_screen(&mut self) {
        crate::ui_runtime::ui_objects_ffi::close_form();
    }

    fn string(&mut self, id: u32) -> Vec<u8> {
        game_calls::string(id)
    }
    fn player_name(&mut self, index: u32) -> Vec<u8> {
        let name = self.archive.records.get(index as usize).map_or(&[][..], |r| &r.name);
        sgvw::text("summary_player", index, || post_game_calls::name(name))
    }
    fn history(&mut self, sim_world: &ee_sim::World) -> EeScreensPgsHistory {
        let begun = sgvw::begin();
        let level = crate::ui_runtime::uit_direct::sbt_game_resources(sim_world) as i32 as usize;
        let levels =
            crate::gamecpp::database::data().starting_resources(level).map_or([0; 5], |r| r.amounts.map(|v| v as u32));
        let out = post_game_calls::history(&self.archive, levels);
        if let Some(g) = begun {
            sgvw::record(g, &format!("PH {out:?}"));
        }
        out
    }
    fn record(&mut self, index: u32) -> EeScreensPgsRecord {
        let begun = sgvw::begin();
        let out = post_game_calls::record(&self.archive, index as usize);
        if let Some(g) = begun {
            sgvw::record(g, &format!("PR {index} {out:?}"));
        }
        out
    }
    fn series(&mut self, record: u32, index: Statistic) -> &[ee_sim::units::player_stats::EeUnitsStatPoint] {
        post_game_calls::series(&self.archive, record as usize, index)
    }
}

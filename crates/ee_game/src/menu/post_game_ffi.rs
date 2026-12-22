//! The post-game summary reads statistics and dispatches game effects without a toolkit form.

use crate::menu::post_game::{
    EeScreensPgsHistory, EeScreensPgsRecord, PostGameHost, StatsServer, EE_SCREENS_GAME_PGS_PAGE, EE_SCREENS_PGS_CLOSE,
    EE_SCREENS_PGS_OPEN, EE_SCREENS_TEXT_PGS_CAMPAIGN, EE_SCREENS_TEXT_PGS_NAME,
};
use crate::menu::post_game_calls;
use crate::ui_host::game_cpp::{Cpp, EeScreensShimText, Ffi};
use crate::ui_host::{game_calls, sgvw};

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

pub(crate) fn opened(sim_world: &mut ee_sim::World) {
    dispatch(EE_SCREENS_PGS_OPEN, sim_world);
}
pub(crate) fn closed(sim_world: &mut ee_sim::World) {
    dispatch(EE_SCREENS_PGS_CLOSE, sim_world);
}

/// One of the summary's events and its result; `None` for another screen's.
pub(crate) fn dispatch(event: u32, sim_world: &mut ee_sim::World) -> Option<i32> {
    crate::menu::post_game::dispatch_model(&mut GameHost::new(sim_world), event, sim_world)
}

/// A name of the archive, read `which` of the world trace.
fn recorded_name(which: u32, arg: u32, bytes: &[u8]) -> Vec<u8> {
    let begun = sgvw::begin();
    let text = post_game_calls::name(bytes);
    if let Some(g) = begun {
        sgvw::record(g, &format!("T {which} {arg} -> {}", sgvw::quote(&text)));
    }
    text
}

impl PostGameHost for GameHost {
    fn page(&mut self) -> u32 {
        let begun = sgvw::begin();
        let page = Ffi.gv_pgs_page() as u32;
        if let Some(g) = begun {
            sgvw::record(g, &format!("V {EE_SCREENS_GAME_PGS_PAGE} 0 0 -> {page}"));
        }
        page
    }
    fn set_page(&mut self, page: u32) {
        game_calls::pgs_set_page(&mut Ffi, page as i32);
    }
    fn save_preferences(&mut self) {
        game_calls::pgs_save(&mut Ffi);
    }
    fn rejoin(&mut self) {
        game_calls::pgs_rejoin(&mut Ffi);
    }

    fn stats_server(&mut self) -> Option<StatsServer> {
        post_game_calls::stats_server(&mut Ffi)
    }
    fn start_protocol(&mut self) {
        game_calls::pgs_protocol(&mut Ffi);
    }
    fn send_report(&mut self, server: &StatsServer, message: &[u8]) {
        Ffi.pgs_send(EeScreensShimText::of(&server.host), server.port, EeScreensShimText::of(message));
    }

    fn clear_scenario(&mut self) {
        game_calls::pgs_sci_delete(&mut Ffi);
    }
    fn campaign_name(&mut self) -> Vec<u8> {
        recorded_name(EE_SCREENS_TEXT_PGS_CAMPAIGN, 0, &self.archive.campaign_name)
    }
    fn load_campaign(&mut self, name: &[u8], world: &mut ee_sim::World) -> bool {
        Ffi.tp_pgs_file_name(EeScreensShimText::of(name));
        Ffi.tp_pgs_error_clear();
        Ffi.tp_pgs_campaign_load(world) != 0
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

    fn open_screen(&mut self, id: u32, world: &mut ee_sim::World) {
        crate::ui_runtime::ui_objects_ffi::open_form(id, world);
    }
    fn close_screen(&mut self) {
        crate::ui_runtime::ui_objects_ffi::close_form();
    }

    fn string(&mut self, id: u32) -> Vec<u8> {
        game_calls::string(id)
    }
    fn player_name(&mut self, index: u32) -> Vec<u8> {
        let name = self.archive.records.get(index as usize).map_or(&[][..], |r| &r.name);
        recorded_name(EE_SCREENS_TEXT_PGS_NAME, index, name)
    }
    fn history(&mut self, sim_world: &ee_sim::World) -> EeScreensPgsHistory {
        let begun = sgvw::begin();
        let level = crate::ui_runtime::uit_direct::sbt_game_resources(sim_world) as i32 as usize;
        let levels = ee_data::tables::starting_resources(level).map_or([0; 5], |r| r.mAmounts.map(|v| v as u32));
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
    fn series(&mut self, record: u32, index: u32) -> &[ee_sim::units::player_stats::EeUnitsStatPoint] {
        post_game_calls::series(&self.archive, record as usize, index as usize)
    }
}

//! The post-game summary reads statistics and dispatches game effects without a toolkit form.

use crate::menu::menus::EE_SCREENS_OP_OPEN_FORM;
use crate::menu::post_game::{
    EeScreensPgsHistory, EeScreensPgsRecord, PostGameHost, EE_SCREENS_GAME_PGS_PAGE, EE_SCREENS_PGS_CLOSE,
    EE_SCREENS_PGS_OPEN, EE_SCREENS_TEXT_PGS_CAMPAIGN, EE_SCREENS_TEXT_PGS_NAME,
};
use crate::menu::post_game_calls;
use crate::menu::settings_form::EE_SCREENS_OP_CLOSE_FORM;
use crate::ui_host::game_cpp::{Cpp, Ffi};
use crate::ui_host::{game_calls, game_texts, sgvw, texts_calls};
use crate::ui_runtime::ui_objects_ffi;

pub(crate) struct GameHost;

pub(crate) fn opened(sim_world: &mut ee_sim::World) {
    dispatch(EE_SCREENS_PGS_OPEN, sim_world);
}
pub(crate) fn closed(sim_world: &mut ee_sim::World) {
    dispatch(EE_SCREENS_PGS_CLOSE, sim_world);
}

/// One of the summary's events and its result; `None` for another screen's.
pub(crate) fn dispatch(event: u32, sim_world: &mut ee_sim::World) -> Option<i32> {
    crate::menu::post_game::dispatch_model(&mut GameHost, event, sim_world)
}

impl PostGameHost for GameHost {
    fn call(&mut self, op: u32, a: u32, b: u32, c: u32, d: u32, sim_world: &mut ee_sim::World) -> u32 {
        match op {
            EE_SCREENS_OP_OPEN_FORM | EE_SCREENS_OP_CLOSE_FORM => {
                ui_objects_ffi::screens(op, a, b, sim_world).unwrap_or(0)
            }
            EE_SCREENS_GAME_PGS_PAGE => {
                let begun = sgvw::begin();
                let page = Ffi.gv_pgs_page() as u32;
                if let Some(g) = begun {
                    sgvw::record(g, &format!("V {op} {a} {b} -> {page}"));
                }
                page
            }
            _ => game_calls::call(
                &mut Ffi,
                0,
                op,
                a,
                b,
                c,
                d,
                sim_world,
                crate::ui_runtime::ui_objects::ui().expect("active menu interface").owner,
            )
            .unwrap_or(0),
        }
    }
    fn text(&mut self, which: u32, arg: u32, sim_world: &mut ee_sim::World) -> Option<Vec<u8>> {
        if matches!(which, EE_SCREENS_TEXT_PGS_CAMPAIGN | EE_SCREENS_TEXT_PGS_NAME) {
            let begun = sgvw::begin();
            let text = post_game_calls::history_text(&mut Ffi, which, arg, sim_world);
            if let Some(g) = begun {
                sgvw::record(g, &format!("T {which} {arg} -> {}", sgvw::quote(&text)));
            }
            return Some(text);
        }
        game_texts::text(&mut Ffi, 0, which, arg, sim_world)
            .or_else(|| texts_calls::text(&mut Ffi, 0, which, arg, sim_world))
            .flatten()
    }
    fn put_text(&mut self, which: u32, arg: u32, text: &[u8], sim_world: &mut ee_sim::World) -> u32 {
        game_texts::put(
            &mut Ffi,
            0,
            which,
            arg,
            text,
            sim_world,
            crate::ui_runtime::ui_objects::ui().expect("active menu interface").owner,
        )
        .or_else(|| texts_calls::put(&mut Ffi, 0, which, arg, text, sim_world))
        .unwrap_or(0)
    }
    fn history(&mut self, sim_world: &ee_sim::World) -> EeScreensPgsHistory {
        history(sim_world)
    }
    fn record(&mut self, index: u32) -> EeScreensPgsRecord {
        record(index)
    }
    fn series(&mut self, record: u32, index: u32) -> Vec<ee_sim::units::player_stats::EeUnitsStatPoint> {
        crate::gamecpp::stats_history::with(|history| {
            history
                .records
                .get(record as usize)
                .and_then(|r| r.statistics.series.get(index as usize))
                .map(|series| series.points.clone())
                .unwrap_or_default()
        })
    }
}

/// `gWorld.mStatistics` (traced: SGVW `PH`).
fn history(sim_world: &ee_sim::World) -> EeScreensPgsHistory {
    let begun = sgvw::begin();
    let out = post_game_calls::history(&mut Ffi, sim_world);
    if let Some(g) = begun {
        sgvw::record(g, &format!("PH {out:?}"));
    }
    out
}

/// Record `index` of the statistics (traced: SGVW `PR`).
fn record(index: u32) -> EeScreensPgsRecord {
    let begun = sgvw::begin();
    let out = post_game_calls::record(&mut Ffi, index);
    if let Some(g) = begun {
        sgvw::record(g, &format!("PR {index} {out:?}"));
    }
    out
}

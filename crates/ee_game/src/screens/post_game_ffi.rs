//! The post-game summary's host over the C++ calls (`post_game.rs`; `UI Events/EEScreens.cpp`).

use crate::screens::menus_ffi::Form;
use crate::screens::post_game::{EeScreensPgsHistory, EeScreensPgsRecord, PostGameHost};

pub(crate) fn opened() {
    dispatch(&mut Form(core::ptr::null_mut(), core::ptr::null_mut()), crate::screens::post_game::EE_SCREENS_PGS_OPEN);
}
pub(crate) fn closed() {
    dispatch(&mut Form(core::ptr::null_mut(), core::ptr::null_mut()), crate::screens::post_game::EE_SCREENS_PGS_CLOSE);
}

/// One of the summary's events and its result; `None` for another form's.
pub(crate) fn dispatch(host: &mut Form, event: u32) -> Option<i32> {
    crate::screens::post_game::dispatch_model(host, event)
}

impl PostGameHost for Form {
    fn call(&mut self, op: u32, a: u32, b: u32, c: u32, d: u32) -> u32 {
        self.op(op, a, b, c, d)
    }
    fn text(&mut self, which: u32, arg: u32) -> Option<Vec<u8>> {
        self.get_checked(which, arg)
    }
    fn put_text(&mut self, which: u32, arg: u32, text: &[u8]) -> u32 {
        self.put(which, arg, text)
    }
    fn history(&mut self) -> EeScreensPgsHistory {
        history()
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
fn history() -> EeScreensPgsHistory {
    let begun = crate::screens::sgvw::begin();
    let out = crate::screens::post_game_calls::history(&mut crate::screens::game_cpp::Ffi);
    if let Some(g) = begun {
        crate::screens::sgvw::record(g, &format!("PH {out:?}"));
    }
    out
}

/// Record `index` of the statistics (traced: SGVW `PR`).
fn record(index: u32) -> EeScreensPgsRecord {
    let begun = crate::screens::sgvw::begin();
    let out = crate::screens::post_game_calls::record(&mut crate::screens::game_cpp::Ffi, index);
    if let Some(g) = begun {
        crate::screens::sgvw::record(g, &format!("PR {index} {out:?}"));
    }
    out
}

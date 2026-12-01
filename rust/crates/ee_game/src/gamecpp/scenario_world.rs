//! The scenario manager's world statements on ee_game's exports (scenario/RTS round 5, fork G; were cases of
//! EEScenarioManager.cpp's `ee_scenariocpp_world_*` hosts): ee_sim's host_native.rs asks [`answer`] through the game
//! hooks (ee_sim world game_hooks.rs) after its own statements; None hands the operation on to the C++ host. Each answer
//! is the C++ statement's, with its conversions.
#![allow(clippy::unnecessary_cast)] // c_long and c_ulong are 32 bits on Windows, 64 on LP64

use core::ffi::{c_long, c_ulong, c_void};

use ee_sim::scenario::effect::{EE_SCENARIO_WORLD_SET_STANCE, EE_SCENARIO_WORLD_SET_TIME_OF_DAY};
use ee_sim::scenario::task::EE_SCENARIO_WORLD_UPDATE_ACTIVE;
use ee_sim::scenario::world_compose::{
    EE_SCENARIO_WC_FLUSH, EE_SCENARIO_WC_PLACE_ON_GROUND, EE_SCENARIO_WX_CIV_BLINK, EE_SCENARIO_WX_ENV_SET,
    EE_SCENARIO_WX_MINIMAP_REDRAW,
};

use crate::gamecpp::records::{g_fields, g_world};

/// The answer to world operation `op` (arguments `a`), None for the C++ host's.
pub(crate) fn answer(op: u32, a: &[i64]) -> Option<i64> {
    let world = g_world() as *mut c_void;
    match op {
        EE_SCENARIO_WC_FLUSH => {
            // SAFETY: the live world, on the simulation thread
            unsafe { crate::rts::world::ffi::ee_rts_world_flush_queued_placements(world) };
        }
        // `gWorld.mMap->PlaceUnitOnGround(unit)` (a0 the unit)
        EE_SCENARIO_WC_PLACE_ON_GROUND => super::map::ee_gamecpp_map_place_on_ground(a[0] as usize as *mut c_void),
        EE_SCENARIO_WX_MINIMAP_REDRAW => super::minimap::ee_gamecpp_minimap_redraw(super::globals::get!(gMiniMap)),
        EE_SCENARIO_WX_CIV_BLINK => {
            crate::screens::civ_whole_ffi::ee_screens_cb_set_blinking(true);
        }
        EE_SCENARIO_WX_ENV_SET => {
            super::weather::ee_gamecpp_env_set_enabled(g_fields().mEnvironmentManager as *mut c_void, a[0] != 0)
        }
        EE_SCENARIO_WORLD_UPDATE_ACTIVE => super::world::ee_gamecpp_world_update_active(),
        EE_SCENARIO_WORLD_SET_STANCE => super::world::ee_gamecpp_world_set_stance(
            world,
            a[0] as c_long as c_ulong,
            a[1] as c_long,
            a[2] as c_ulong as c_long,
        ),
        EE_SCENARIO_WORLD_SET_TIME_OF_DAY => super::world::ee_gamecpp_world_set_time_of_day(
            world,
            ee_sim::scenario::world_route::ee_scenario_bits_f32(a[0]),
        ),
        _ => return None,
    }
    Some(0)
}

//! Adapters for game services still used by the UI controllers and their replay tests.

#[cfg(not(test))]
pub(crate) mod cpp_direct;
#[cfg(not(test))]
pub(crate) mod fs_direct;
pub(crate) mod game_calls;
pub(crate) mod game_calls_more;
pub(crate) mod game_cpp;
pub(crate) mod game_texts;
pub mod game_view;
pub(crate) mod game_view_calls;
#[cfg(not(test))]
mod game_view_ffi;
#[cfg(not(test))]
pub(crate) mod gfx_direct;
#[cfg(test)]
pub(crate) mod golden_record;
pub(crate) mod obj_direct;
#[cfg(not(test))]
pub(crate) mod player_direct;
#[cfg(not(test))]
pub(crate) mod scr_direct;
pub(crate) mod scr_rec;
pub mod scratch;
pub(crate) mod screens_calls;
pub(crate) mod screens_more_calls;
pub(crate) mod sgvw;
pub(crate) mod str_direct;
#[cfg(not(test))]
pub(crate) mod tech_direct;
pub(crate) mod texts_calls;
#[cfg(not(test))]
pub(crate) mod tk_direct;
#[cfg(not(test))]
pub(crate) mod ui14a_direct;
#[cfg(not(test))]
pub(crate) mod ui15a_direct;
mod ui15a_values;
pub(crate) mod ui_calls;
#[cfg(not(test))]
pub(crate) mod ui_calls_ffi;
#[cfg(not(test))]
pub(crate) mod ui_direct;

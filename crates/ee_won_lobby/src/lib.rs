//! WONLobby: the lobby's screens, logic and data model, and the Empire Earth lobby glue.

// `c_long`/`c_ulong` are `i32`/`u32` on Windows and `i64`/`u64` on Linux and macOS: a cast or `from` that one data
// model needs is to the same type on the other. The Windows gate keeps both lints; off Windows they would flag
// only those.
#![cfg_attr(not(windows), allow(clippy::unnecessary_cast, clippy::useless_conversion))]

pub(crate) mod account_validation;
#[cfg(test)]
mod chat_golden;
#[cfg(test)]
pub(crate) mod chatctl;
#[cfg(test)]
pub(crate) mod chatlink;
pub(crate) mod chatobj;
#[cfg(test)]
mod ctlgame;
pub(crate) mod dialogs;
pub(crate) mod dirread;
pub(crate) mod dlglogic;
#[cfg(test)]
pub(crate) mod eecolor;
pub mod eegame;
pub mod eeglue;
pub mod eeresource;
pub mod eesound;
pub(crate) mod eexfer;
pub mod evmap;
pub(crate) mod flow;
pub(crate) mod gamelogic;
pub mod gameprv;
pub mod gluesplit;
pub(crate) mod hostops;
pub(crate) mod lan;
pub(crate) mod lanlogic;
pub(crate) mod lanobj;
pub(crate) mod lanown;
pub mod lanview;
mod lobby_data;
mod lobby_options;
#[cfg(test)]
pub(crate) mod lobbycfgrd;
pub(crate) mod lobbyconf;
#[cfg(test)]
pub(crate) mod lobbyctl;
#[cfg(test)]
pub(crate) mod lobbydlg;
pub(crate) mod lobbyevt;
pub(crate) mod lobbyhost;
pub(crate) mod lobbymap;
pub(crate) mod lobbyops;
#[cfg(test)]
pub(crate) mod lobbypopup;
pub mod lobbyprv;
pub(crate) mod lobbyqueue;
pub mod lobbyrun;
#[cfg(test)]
mod lobbyscreens;
pub mod lobbystrings;
pub mod lobbytext;
pub(crate) mod logics;
pub(crate) mod model;
pub(crate) mod modelbuf;
pub mod modelobj;
#[cfg(test)]
pub(crate) mod netctl;
pub(crate) mod netdisp;
pub(crate) mod netlogicops;
pub(crate) mod netops;
pub(crate) mod persist;
pub(crate) mod persistobj;
mod player_colors;
pub(crate) mod prefsobj;
/// The records C++ classes derive from or embed (include/rust/won_lobby/records.h, declaring no function).
pub mod records;
pub mod resource;
#[cfg(test)]
mod rootscreen;
pub(crate) mod routelogic;
pub(crate) mod routing;
#[cfg(test)]
pub(crate) mod rows;
#[cfg(test)]
pub(crate) mod scrolltext;
#[cfg(test)]
pub mod srvlistctl;
pub(crate) mod staging;
pub(crate) mod stagingobj;
pub mod statusstr;
pub(crate) mod widgets;
// Historical replay of the superseded front-end controls.
#[cfg(test)]
pub mod wonfront;
pub mod wonnet;
// R6 WON round 34 (the dialog lane)
pub use ee_won_net::cfgval; // (ee_won_net's since R6 WON lobby and network round 46)
pub(crate) mod dlgsplit;
pub(crate) mod eesplit;
#[cfg(test)]
pub(crate) mod errscreen;
pub(crate) mod lobbyids;
pub(crate) mod logicmgr;
#[cfg(test)]
pub(crate) mod logicsplit;
// R6 WON lobby and network round 36 (the logic fork)
pub(crate) mod logicshell;

/// Bind the lobby runtime before the first network object is created.
/// Model dispatch needs the game marker even without component layouts.
pub fn init_runtime() {
    unsafe extern "C" fn free(object: *mut std::ffi::c_void) {
        // SAFETY: the network passes the final reference of a registered object.
        unsafe { ee_won_gui::guistrobj::ee_won_gstr_free(object.cast()) }
    }
    ee_won_net::rc::ee_won_rc_set_free(Some(free));
    ee_won_core::game::set_game();
    ee_won_net::cfgobject::set_game_base();
}

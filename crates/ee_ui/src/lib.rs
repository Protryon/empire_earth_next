//! Forms, event bindings, and manager state for gameplay and the scenario editor.
//!
//! Test-only modules replay historical form and manager traces against the shared state machines.

// `c_long`/`c_ulong` are `i32`/`u32` on Windows and `i64`/`u64` on Linux and macOS: a cast or `from` that one data
// model needs is to the same type on the other. The Windows gate keeps both lints; off Windows they would flag
// only those.
#![cfg_attr(not(windows), allow(clippy::unnecessary_cast, clippy::useless_conversion))]

pub mod direct;
#[cfg(test)]
pub(crate) mod draw;
#[cfg(test)]
pub(crate) mod form;
pub(crate) mod form_state;
pub mod formobj;
pub(crate) use ee_base::input::hotkey;
pub(crate) use ee_base::input::hotkeyobj;
pub mod ids;
use ee_base::plat_ui::{layout, rect};
pub mod lle_hosts;
pub(crate) mod manager;
#[cfg(test)]
pub(crate) mod manager_media;
pub mod managerobj;
#[cfg(test)]
pub(crate) mod mouse;
pub mod obj;

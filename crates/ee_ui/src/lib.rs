//! The Low-Level Engine's UI toolkit (`src/Low-Level Engine/User Interface`), moving to Rust behind the C++ UI*
//! classes (docs/RUST_PLAN.md R6, a faithful port). The C++ classes keep their members, vtables and exported names
//! (the harness hooks some of them); their bodies forward to the algorithms here (`UITrampolines.cpp`).
//!
//! Text is UTF-8 bytes (`&[u8]`; decision D6, `text.rs`). Each module's behaviour is pinned by golden values
//! that a scratch driver printed from the real C++ unit (the module's tests say how).

// `c_long`/`c_ulong` are `i32`/`u32` on Windows and `i64`/`u64` on Linux and macOS: a cast or `from` that one data
// model needs is to the same type on the other. The Windows gate keeps both lints; off Windows they would flag
// only those.
#![cfg_attr(not(windows), allow(clippy::unnecessary_cast, clippy::useless_conversion))]

#[cfg(test)]
pub(crate) mod button;
#[cfg(test)]
pub(crate) mod button_variants;
#[cfg(test)]
pub mod buttonobj;
#[cfg(test)]
pub mod checkobj;
#[cfg(test)]
mod control_make;
#[cfg(test)]
pub mod controlobj;
#[cfg(test)]
pub(crate) mod controls_table;
#[cfg(test)]
pub mod ctlslots;
pub mod direct;
#[cfg(test)]
pub(crate) mod draw;
#[cfg(test)]
pub(crate) mod entity_group;
#[cfg(test)]
mod event;
#[cfg(test)]
mod eventobj;
#[cfg(test)]
pub(crate) mod font;
#[cfg(test)]
pub mod fonttableobj;
#[cfg(test)]
pub(crate) mod form;
pub(crate) mod form_state;
pub mod formobj;
#[cfg(test)]
mod geometry;
#[cfg(test)]
pub mod groupobj;
#[cfg(test)]
pub(crate) mod replay_file;
pub(crate) use ee_base::input::hotkey;
pub(crate) use ee_base::input::hotkeyobj;
pub mod ids;
#[cfg(test)]
use ee_base::plat_ui::text;
use ee_base::plat_ui::{layout, rect};
#[cfg(test)]
pub mod lle_control;
#[cfg(test)]
mod lle_cpp;
#[cfg(test)]
mod lle_form;
pub mod lle_hosts;
#[cfg(test)]
mod lle_manager;
pub(crate) mod manager;
#[cfg(test)]
pub(crate) mod manager_media;
pub mod managerobj;
#[cfg(test)]
mod mediaobj;
#[cfg(test)]
pub(crate) mod mouse;
pub mod obj;
#[cfg(test)]
mod tableobj;
#[cfg(test)]
pub(crate) mod variantobj;

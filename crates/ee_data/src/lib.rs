//! The data layer (docs/RUST_PLAN.md R2): the db tables' text compiler, the content dump and the rules documents.

// `c_long`/`c_ulong` are `i32`/`u32` on Windows and `i64`/`u64` on Linux and macOS: a cast or `from` that one data
// model needs is to the same type on the other. The Windows gate keeps both lints; off Windows they would flag
// only those.
#![forbid(unsafe_code)]
#![cfg_attr(not(windows), allow(clippy::unnecessary_cast, clippy::useless_conversion))]

pub mod civ_text;
pub mod content;
pub mod db_tables;
pub mod dump;
pub mod era;
pub mod gate;
pub mod ids;
pub mod keys;
pub mod known;
pub mod media;
pub mod mod_commands;
pub mod mod_events;
pub mod msg;
pub mod node;
mod numbered;
pub mod pixel;
pub mod rules;
pub mod saved_rows;
pub mod spec;
pub mod tables;
mod tables_codec;
pub mod text;
pub mod traits;
pub mod unit_category;
pub mod unit_roles;
pub mod value_codecs;
/// The dbworld constants' ids (generated: tools/eedata/cppgen.py; `eedata.py check` keeps it current).
pub mod world_constants;

/// Generated code (tools/eedata/rustgen.py, rulesgen.py): never hand-edited; `eedata.py check` keeps it current.
#[rustfmt::skip]
pub mod generated {
    pub mod specs_gen;
    pub mod rules_gen;
}

//! The data layer (docs/RUST_PLAN.md R2): the db tables' text compiler, the content dump and the rules documents.

#![forbid(unsafe_code)]

pub mod cheat_codes;
pub mod civ_text;
pub mod content;
pub mod db_tables;
pub mod dump;
pub mod era;
pub mod formation;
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
pub mod player;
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

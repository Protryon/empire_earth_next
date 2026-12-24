//! The tech tree classes' bodies (EETechTree, EETechTreeEpoch and EETechTreeNode): the walks' host and the tree's file
//! load, media and cost sums ([`host`], was gamecpp tech.rs), the loads, copies and saved game ([`load`], was gamecpp
//! tech_load.rs).

// the C++'s own casts (`long` is 32-bit here, 64-bit on LP64), kept as written (as gamecpp's)
#![allow(clippy::unnecessary_cast, clippy::too_many_arguments)]

pub mod host;
pub mod load;
pub mod objects;

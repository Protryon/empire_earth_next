//! The Low-Level Engine's bodies: the network messages' record class (netrecord.rs).

// `c_long`/`c_ulong` are the build's `long`: 32 bits on Windows, 64 on LP64, so their casts are needed on one of them
#![allow(clippy::unnecessary_cast)]

pub mod nemsg;
pub mod netrecord;

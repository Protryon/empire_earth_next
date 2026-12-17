//! The base image operations return their actual linked image kind so that
//! callers can continue a complex record without rereading its discriminator.
#![cfg(not(test))]

pub use super::dm_dop::CopyImage;
pub use super::dop_file::game::ImageSave;
pub use super::dop_more::game::repair_pointers_in;

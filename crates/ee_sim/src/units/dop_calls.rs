//! The base image operations return their actual linked image kind so that
//! callers can continue a complex record without rereading its discriminator.
#![cfg(not(test))]

pub(crate) use super::dop_file::game::{initialize, load};
pub use super::dop_file::game::{initialize_copy, save};
pub use super::dop_more::game::repair_pointers;
use super::{dm_body::game::Game, dm_dop};

pub(crate) fn clear(dop: u64) {
    if let Some(model) = dm_dop::clear(&mut Game::default(), dop) {
        super::dop_more::release_model(dop, model, |model| {
            crate::units::upgrade_media::object_media(model.raw(), false);
        });
    }
}

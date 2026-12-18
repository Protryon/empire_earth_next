//! Images retain their unit only once every native player has a roster.
use super::NativeSetup;
pub(super) use crate::units::dop_file::{read_image, NativeImage};

impl NativeSetup {
    pub(super) fn install_images(&mut self) -> Result<(), &'static str> {
        if let Some(terrain) = &mut self.terrain {
            for image in &mut terrain.images {
                image.install(&mut self.world)?;
            }
        }
        Ok(())
    }

    /// Count only surviving images, including after a restored sight reveal.
    pub fn staged_image_count(&self) -> usize {
        self.terrain
            .as_ref()
            .map_or(0, |t| t.images.iter().filter_map(|image| self.world.doppelganger(image.installed?)).count())
    }
}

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

    /// Excludes images discarded because the source unit no longer exists.
    pub fn staged_image_count(&self) -> usize {
        self.terrain.as_ref().map_or(0, |t| t.images.iter().filter(|image| image.installed.is_some()).count())
    }
}

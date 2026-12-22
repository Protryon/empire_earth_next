//! Install active spells without casting them again or playing saved sounds.
use super::{NativeSetup, Phase};
use crate::tech::calamity_record::CalamityCheckpoint;

impl NativeSetup {
    pub fn stage_calamities(mut self, bytes: &[u8]) -> Result<Self, &'static str> {
        if self.phase != Phase::Units || self.calamities_staged {
            return Err("native calamities require newly installed units");
        }
        let checkpoint = CalamityCheckpoint::from_native(&self.world, bytes, self.version)
            .map_err(|_| "invalid native calamity chunk")?;
        for id in checkpoint.held_units() {
            crate::units::world_save::native_target(&mut self.world, id, false)?;
        }
        checkpoint.restore(&mut self.world).map_err(|_| "invalid native calamity links")?;
        self.calamities_staged = true;
        Ok(self)
    }
}

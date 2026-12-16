//! The effects' quad batches (effect_batch.rs, EEEffect.cpp), as `effect_obj.rs` calls them.

use crate::gfx::effect_batch;
use crate::gfx::raster::{EeGfxRaster, EeGfxTexture};

/// `BeginEffectBatches`: both batches empty with `texture`.
pub fn ee_gfx_effect_batches_begin(texture: EeGfxTexture) {
    effect_batch::begin(texture)
}

/// `FlushEffectBatches`: what the ground batch and then the camera batch still hold, drawn.
pub fn ee_gfx_effect_batches_flush(raster: &EeGfxRaster) {
    effect_batch::BatchRecorder::new(raster).flush_all()
}

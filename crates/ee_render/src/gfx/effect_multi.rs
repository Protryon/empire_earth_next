//! The multi-effect (kind 0x3b) whole in Rust (`EEE3DMultiEffect`, deleted): it only starts its graphic effect's linked
//! effects 1 and 2, and 3 when there is one, through the entry point that made it (on its unit, at its point, along its
//! line: the host's `create_linked`, whose results are ignored, as the original's), is never queued (10), draws nothing
//! and is removed at its first step (7). Its unit is never the effect's: the original's unit constructor gave
//! `EEEffect3D` no unit. Load and Save are the base's (its graphic effects are unsaved).

use crate::gfx::effect_host::EffectHost;
use crate::gfx::effect_kinds::EffectKind;
use crate::gfx::effect_rising::{EeGfxEffect3DOp, EeGfxGraphicFacts};
use crate::gfx::effect_state::{EffectOf, OpResult, Stop};

/// `kEffect3DMultiEffect`
pub const EE_GFX_EFFECT_KIND_MULTI_EFFECT: EffectKind = EffectKind(0x3b);

/// What the multi-effect asks.
pub trait MultiHost: EffectHost {
    fn create_linked(&mut self, index: u32);
}

/// The multi-effect's virtuals.
pub fn multi<H: MultiHost>(
    op: EeGfxEffect3DOp,
    _r: &mut EffectOf<'_, ()>,
    g: &EeGfxGraphicFacts,
    h: &mut H,
) -> OpResult {
    match op {
        EeGfxEffect3DOp::Create(_) | EeGfxEffect3DOp::CreateAt(_) | EeGfxEffect3DOp::CreateLine(_) => {
            h.create_linked(1);
            h.create_linked(2);
            if g.has_linked3 {
                h.create_linked(3);
            }
            Ok(())
        }
        EeGfxEffect3DOp::Queue => Err(Stop::Unseen),
        EeGfxEffect3DOp::Step => Err(Stop::Ended),
        _ => Ok(()),
    }
}

#[cfg(test)]
#[path = "effect_multi_tests.rs"]
mod tests;

//! The multi-effect (kind 0x3b): it only starts its graphic effect's linked effects 1 and 2, and 3 when there is one,
//! in the way it was made itself (on its unit, at its point, along its line), whatever comes of them. It draws nothing
//! and is removed at its first step. It never has a unit of its own, and its save is the base's (the graphic effects of
//! this kind are not saved).

use crate::gfx::effect_host::EffectHost;
use crate::gfx::effect_op::{EeGfxGraphicFacts, EffectOp, EffectStart};
use crate::gfx::effect_state::{EffectOf, OpResult, Stop};

/// What the multi-effect asks.
pub trait MultiHost: EffectHost {
    fn create_linked(&mut self, index: u32);
}

/// The multi-effect's virtuals.
pub fn multi<H: MultiHost>(op: EffectOp, _r: &mut EffectOf<'_, ()>, g: &EeGfxGraphicFacts, h: &mut H) -> OpResult {
    match op {
        EffectOp::Start(EffectStart::OnUnit(_))
        | EffectOp::Start(EffectStart::At(_))
        | EffectOp::Start(EffectStart::Along(_)) => {
            h.create_linked(1);
            h.create_linked(2);
            if g.has_linked3 {
                h.create_linked(3);
            }
            Ok(())
        }
        EffectOp::Queue => Err(Stop::Unseen),
        EffectOp::Step => Err(Stop::Ended),
        EffectOp::Start(_) | EffectOp::SetUp | EffectOp::Repair | EffectOp::Rebuild => Ok(()),
    }
}

#[cfg(test)]
#[path = "effect_multi_tests.rs"]
mod tests;

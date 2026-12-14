//! Each unit-class body owns its intermediate results until the body returns.
//! Nested calls create their own host, so callbacks cannot overwrite an outer body's results.

#![cfg(not(test))]
// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use crate::units::uc_anim::*;
use crate::units::uc_body::*;
use crate::units::uc_view::Ctx;

#[derive(Default)]
pub(crate) struct Scratch {
    pub(crate) capture: crate::combat::cg_query::CaptureScope,
    // Only the current operation uses this list. A reentrant dispatch has its own Scratch.
    pub(super) tags: Vec<crate::geom::graphic::Tag>,
}

/// Executes a typed [`UcTypedOp`] directly against owned Rust state (zero raw pointer derefs).
pub(crate) fn run_typed(op: UcTypedOp<'_>) -> i64 {
    match op {
        UcTypedOp::TickStart { unit, remember, out } => {
            *out = if remember {
                crate::units::rec::with_unit_mut(unit, UnitTick::read_and_remember)
            } else {
                crate::units::rec::with_unit(unit, UnitTick::read)
            };
            0
        }
        UcTypedOp::SetPhysical { target, matrix, .. } => {
            crate::units::host_fwd::set_unit_transform(target, *matrix);
            0
        }
    }
}

/// The statement `op` when it is one of the scratch values'.
pub(crate) fn scratch_view(x: &Ctx<'_>, op: i32, f: &mut [f32; 4]) -> Option<i64> {
    Some(match op {
        // `gPhysics->GetRandom()`
        // `gWorld.mTimeOfDay`
        // effect a's `static_cast<unsigned long>(mKind)` (its record); sound a's `mSampleID`
        // tile a's `GetHeight()`
        // `gUIManager->mInScenarioEditor && !gWorld.mGameScreenActive`
        // A direct passenger transfer never converts ownership.
        _ => return None,
    })
}

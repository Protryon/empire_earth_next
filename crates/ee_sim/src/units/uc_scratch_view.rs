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
    pub(super) surrounding: Vec<Tile>,
    // Only the current operation uses this list. A reentrant dispatch has its own Scratch.
    pub(super) tags: Vec<crate::geom::graphic::Tag>,
}

type Tile = [i32; 2];

/// Executes a typed [`UcTypedOp`] directly against owned Rust state (zero raw pointer derefs).
pub(crate) fn run_typed(scratch: &Scratch, op: UcTypedOp<'_>) -> i64 {
    match op {
        UcTypedOp::TickStart { unit, remember, out } => {
            *out = if remember {
                crate::units::rec::with_unit_mut(unit, UnitTick::read_and_remember)
            } else {
                crate::units::rec::with_unit(unit, UnitTick::read)
            };
            0
        }
        UcTypedOp::AnimationInput { class, unit, out } => {
            // Reading graphics is a host call. Release the world before asking for the model.
            let snapshot = crate::units::host_fwd::with_world_unit(unit, |w, u| {
                let tick = crate::world::WorldView::from_world(w)?.tick_ms() as u32;
                crate::units::uc_anim::AnimationSnapshot::read(w, u, class, tick)
            })
            .flatten();
            *out = snapshot.and_then(|s| crate::units::rec::with_graphic_fields(s.model, |g| s.input(g)));
            0
        }
        UcTypedOp::SetPhysical { target, matrix, .. } => {
            crate::units::host_fwd::set_unit_transform(target, *matrix);
            0
        }
        UcTypedOp::Ripple { class, matrix, .. } => {
            use crate::world::effects::{effects, EffectPlace, EffectRequest};
            if let Some(links) = crate::units::uc_host_fwd::class_links(class) {
                effects().create(&EffectRequest {
                    graphic_effect: links.mRippleEffect.raw() as u64,
                    place: EffectPlace::Transformation(ee_base::math::types::GeTransformation { m: *matrix }),
                });
            }
            0
        }
        UcTypedOp::TurretTransform { unit, index, out, .. } => {
            let model = crate::units::host_fwd::unit_model(unit);
            if let Some(part) = crate::world::game_hooks::shared().graphics.turret(model, index) {
                *out = part.transform;
            }
            0
        }
        UcTypedOp::ScaleTags { unit, matrix, .. } => {
            let scale = crate::units::host_fwd::unit_scale(unit);
            crate::geom::graphic::scale(matrix, scale);
            0
        }
        UcTypedOp::ProjectedTag { unit, list, index, matrix, out, .. } => {
            let point = scratch
                .tags
                .get(index)
                .copied()
                .filter(|_| list != 0)
                .map(|tag| {
                    let frame = crate::units::host_fwd::unit_frame(unit);
                    matrix.apply_point(crate::world::game_hooks::shared().models.tag_chain(tag, frame).offset())
                })
                .unwrap_or_default();
            *out = [point.x, point.y, point.z];
            0
        }
    }
}

/// The statement `op` when it is one of the scratch values'.
pub(crate) fn scratch_view(scratch: &mut Scratch, x: &Ctx<'_>, op: i32, f: &mut [f32; 4]) -> Option<i64> {
    Some(match op {
        EE_UNITS_UC_RIPPLE_TAGS => {
            let model = crate::units::host_fwd::unit_model_state(x.unit);
            let part = crate::world::game_hooks::shared().graphics.part(
                model.handle,
                model.animation as u8 as usize,
                crate::geom::graphic::Tags::Kind(0x22),
            );
            scratch.tags = part.points;
            i64::from(part.tag_count.is_some())
        }
        EE_UNITS_UC_TAGS_SIZE => {
            if x.a == 0 {
                0
            } else {
                scratch.tags.len() as i64
            }
        }
        // `gPhysics->GetRandom()`
        EE_UNITS_UC_RANDOM => {
            f[0] = crate::units::uc_view::physics_generate();
            0
        }
        // `gWorld.mTimeOfDay`
        EE_UNITS_UC_TIME_OF_DAY => {
            f[0] = x.world()?.fields().get().mTimeOfDay;
            0
        }
        // effect a's `static_cast<unsigned long>(mKind)` (its record); sound a's `mSampleID`
        // tile a's `GetHeight()`
        // `gUIManager->mInScenarioEditor && !gWorld.mGameScreenActive`
        // A direct passenger transfer never converts ownership.
        _ => return None,
    })
}

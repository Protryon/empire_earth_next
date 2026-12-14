//! The people host's statements, using the current unit-class call's scratch buffers.

#![cfg(not(test))]
// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use crate::units::uc_body::UnitEdit;
use crate::units::uc_view::Ctx;
use crate::units::ucp_people::*;
use crate::world::unit_fields::EeUnitsEffectHandle;
use crate::world::view::UnitView;

/// `kWorldAreaConversionRadius` (rust/data/world_constants.h)
const WORLD_AREA_CONVERSION_RADIUS: u32 = 35;
/// A unit's player pointer (0: none), compared as the C++ compares `mPlayer`s.
fn player_of(u: &UnitView<'_>) -> u64 {
    u.player().map_or(0, |p| p.handle())
}

/// The people's statement `op` when it is one of these.
pub(crate) fn people_view(
    scratch: &mut super::uc_scratch_view::Scratch,
    x: &Ctx<'_>,
    op: i32,
    b: i64,
    c: i64,
    f: &mut [f32; 4],
) -> Option<i64> {
    let _ = c;
    // Decode plain unit writes before entering the World. Other operations may call the host.
    let edit = match op {
        EE_UNITS_UCP_CLEAR_RESOURCE_AMOUNT => Some(UnitEdit::ClearResourceAmount),
        EE_UNITS_UCP_SET_WORK_TIMER => Some(UnitEdit::WorkTimer(b as i32)),
        EE_UNITS_UCP_KEEP_HANDLE => Some(UnitEdit::ConversionEffect(scratch.conversion.mValue)),
        EE_UNITS_UCP_CLOAKED_HANDLE => Some(UnitEdit::Cloaked(scratch.conversion.mValue)),
        EE_UNITS_UCP_GROW_HANDLE => Some(UnitEdit::GrowTime(scratch.conversion.mValue)),
        EE_UNITS_UCP_CLEAR_GROW_TIME => Some(UnitEdit::GrowTime(0)),
        _ => None,
    };
    if let Some(edit) = edit {
        return crate::units::uc_body::apply_unit_edit(x.unit, edit).map(|()| 0);
    }
    let (u, o) = (|| x.u(), || x.o());
    Some(match op {
        EE_UNITS_UCP_WORK_TIMER_INT => i64::from(u()?.complex_fields().mWorkTimer as i32),
        // the tech node a's record's `mMakesUnit`, `mKind`
        EE_UNITS_UCP_NODE_MAKES_UNIT | EE_UNITS_UCP_NODE_KIND => {
            let data = crate::units::rec::node_view(x.t, x.a)?.data()?;
            if op == EE_UNITS_UCP_NODE_MAKES_UNIT {
                i64::from(data.mMakesUnit)
            } else {
                data.mKind as i64
            }
        }
        // Keep only the handle produced by a successful creation.
        EE_UNITS_UCP_RESET_HANDLE => {
            scratch.conversion = EeUnitsEffectHandle { mValue: 0 };
            0
        }
        EE_UNITS_UCP_REMOVAL_EFFECT => {
            use crate::world::effects::{effects, EffectPlace, EffectRequest};
            let epoch = crate::units::uc_scratch_view::unit_epoch_media(x)?;
            let id = *epoch.removal_effects.get(b as usize)?;
            let at = ee_base::math::types::Ge3DPoint { x: f[0], y: f[1], z: f[2] };
            let created = effects().create(&EffectRequest {
                graphic_effect: crate::units::host_fwd::graphic_effect(id as u32),
                place: EffectPlace::Placed { at },
            });
            if !created.handle.is_none() {
                scratch.conversion = EeUnitsEffectHandle { mValue: created.handle.0 };
            }
            0
        }
        EE_UNITS_UCP_CREATE_INDICATOR | EE_UNITS_UCP_CREATE_EFFECT => {
            use crate::world::effects::{effects, EffectPlace, EffectRequest};
            let (unit, id) = if op == EE_UNITS_UCP_CREATE_INDICATOR {
                (x.a, crate::game_ids::EEGraphicEffectID::kGraphicEffectPriestConversionIndiator as u32)
            } else {
                (x.unit, b as i32 as u32)
            };
            let fx = crate::units::host_fwd::graphic_effect(id);
            let place = EffectPlace::Unit { unit, keeps_unit: false, tag_point: 0, goal_index: 0 };
            let created = effects().create(&EffectRequest { graphic_effect: fx, place });
            if !created.handle.is_none() {
                scratch.conversion = EeUnitsEffectHandle { mValue: created.handle.0 };
            }
            i64::from(created.result)
        }
        EE_UNITS_UCP_HANDLE_DIFFERS => i64::from(u()?.conversion_effect() != scratch.conversion.mValue),
        EE_UNITS_UCP_NO_CONVERSION_EFFECT => i64::from(u()?.conversion_effect() == 0xffff_ffff),
        EE_UNITS_UCP_SAME_PLAYER => i64::from(player_of(&o()?) == player_of(&u()?)),
        // `gPhysics->mGameTime - mConversionStartTime < (unsigned long)theClass->mMinConversionTime`
        EE_UNITS_UCP_TOO_SOON => {
            let now = x.world()?.game_time() as i32 as u32;
            let start: u32 = u()?.complex_fields().mConversionStartTime;
            let min: i32 = x.cls()?.unit_class().fields.mMinConversionTime;
            i64::from(now.wrapping_sub(start) < min as u32)
        }
        EE_UNITS_UCP_IS_CRUSADER => {
            let class = u()?.class()?.handle();
            i64::from(crate::units::uc_is::ee_units_uc_is(class, crate::units::uc_is::EE_UNITS_UC_IS_CRUSADER))
        }
        EE_UNITS_UCP_UNIT_PLAYER_CURRENT => i64::from(player_of(&u()?) == x.current_player()?),
        EE_UNITS_UCP_PLAYER_CURRENT => i64::from(x.a == x.current_player()?),
        EE_UNITS_UCP_AREA_CONVERSION => i64::from(u()?.player()?.player().fields.mAreaConversion),
        // the area conversion's units around f (`ee_units_uu_units_near` with the world table's radius)
        EE_UNITS_UCP_UNITS_CLEAR => {
            scratch.nearby.clear();
            0
        }
        EE_UNITS_UCP_UNITS_NEAR => {
            let radius = ee_data::tables::ee_data_world_entry(WORLD_AREA_CONVERSION_RADIUS).mFloatValue;
            let near = crate::units::uu_ffi::units_near([f[0], f[1], f[2]], radius);
            scratch.nearby = near;
            0
        }
        EE_UNITS_UCP_UNITS_LEN => scratch.nearby.len() as i64,
        EE_UNITS_UCP_UNITS_AT => scratch.nearby[b as usize] as i64,
        EE_UNITS_UCP_HAS_CLOAKED_EFFECT => i64::from(u()?.complex_fields().mCloaked as i32 > 0),
        EE_UNITS_UCP_HAS_GROW_EFFECT => i64::from(u()?.complex_fields().mGrowTime > 0),
        _ => return None,
    })
}

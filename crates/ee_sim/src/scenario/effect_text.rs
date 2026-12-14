//! Compose message, sound, camera, calamity, and text operations on
//! the current effect run. Pending effects copy their source before changes.

// the records keep the C++ member names; c_long/c_ulong are 32 bits on Windows
#![allow(non_snake_case, clippy::unnecessary_cast)]

use crate::scenario::fields::EeScenarioEffectFields;
use crate::scenario::unit_change::{EE_SCENARIO_CU_GARRISON_WAIT, EE_SCENARIO_CU_KILL};
use crate::scenario::world_route::WorldOp;

// ---- the statements (handles are the objects' addresses; "the run" is the context's effect run)

/// `kSoundTrumpets`
pub(crate) const SOUND_TRUMPETS: i64 = 0x1b7;
/// `kActionWaitForGarrisonCost`
pub(crate) const ACTION_WAIT_FOR_GARRISON_COST: i64 = 12008;
/// Change Text's sections by action: hints, instructions, history (`GetSection`'s slots).
const SECTIONS: [i64; 3] = [0, 3, 2];

fn bits(v: f32) -> i64 {
    v.to_bits() as i64
}

/// The world operation `op` composed of the C++ statements `cpp` runs, or `None` for the others.
pub fn compose(cpp: &mut dyn FnMut(WorldOp, [i64; 6]) -> i64, op: WorldOp, a: [i64; 6]) -> Option<i64> {
    let mut w = |op: WorldOp, args: &[i64]| -> i64 {
        let mut v = [0i64; 6];
        v[..args.len()].copy_from_slice(args);
        cpp(op, v)
    };
    // the context effect's numbers, read at once
    let effect = |w: &mut dyn FnMut(WorldOp, &[i64]) -> i64| -> EeScenarioEffectFields {
        let id =
            crate::ids::ScenarioElementId::from_raw(w(WorldOp::TextEffectFields, &[]) as u64).expect("live effect id");
        crate::scenario::store::with_effect(id, |e| e.mFields).expect("live effect")
    };
    Some(match op {
        WorldOp::Flare => {
            let player = w(WorldOp::Player, &[a[0]]);
            w(WorldOp::TextFlare, &[player, a[1], a[2]]);
            0
        }
        WorldOp::PlaySound => {
            let packed = w(WorldOp::SoundLoad, &[]) as u64;
            let sample = packed as u32;
            let instance = (packed >> 32) as u32;
            // UIsNone32: the low 32 bits all set
            if instance != u32::MAX {
                w(WorldOp::SoundRegister, &[sample as i64, instance as i64]);
            }
            0
        }
        WorldOp::ChangeText => {
            let form = w(WorldOp::SciForm, &[]);
            if (0..3).contains(&a[0]) {
                let slot = SECTIONS[a[0] as usize];
                if a[1] != 0 {
                    w(WorldOp::SectionClear, &[slot]);
                } else {
                    w(WorldOp::SectionAppend, &[slot]);
                }
            }
            // SMEPlayTrumpets
            let sound = w(WorldOp::SoundObject, &[SOUND_TRUMPETS]);
            if sound != 0 {
                w(WorldOp::SoundPlay, &[sound]);
            }
            w(WorldOp::FormBlink, &[form]);
            0
        }
        WorldOp::Dialogue => {
            let e = effect(&mut w);
            let m = w(WorldOp::MsgNew, &[]);
            w(WorldOp::MsgText, &[m]);
            w(WorldOp::MsgDuration, &[m, e.mDuration.wrapping_mul(1000) as i64]);
            w(WorldOp::MsgCinematic, &[m, (a[0] != 0) as i64]);
            let object = w(WorldOp::Object, &[e.mObject as i64]);
            w(WorldOp::ReadObjectEvaluate, &[object]);
            let unit = if w(WorldOp::ObjectUnitCount, &[object]) > 0 {
                let id = w(WorldOp::ObjectUnitAt, &[object, 0]);
                w(WorldOp::ReadUnit, &[id])
            } else {
                0
            };
            if unit != 0 {
                let unit_type = w(WorldOp::UnitType, &[unit]);
                w(WorldOp::MsgUnitType, &[m, unit_type]);
                w(WorldOp::MsgScroll, &[m, e.mIntValue1 as i64]);
                let id = w(WorldOp::UnitId, &[unit]);
                w(WorldOp::MsgUnitId, &[m, id]);
            } else {
                w(WorldOp::MsgUnitType, &[m, 0]);
            }
            w(WorldOp::MsgSound, &[m]);
            w(WorldOp::MsgAdd, &[m]);
            w(WorldOp::MsgFree, &[m]);
            0
        }
        WorldOp::ChatLog => {
            let e = effect(&mut w);
            w(WorldOp::TextChatLog, &[e.mDuration.wrapping_mul(1000) as i64]);
            0
        }
        WorldOp::ChatBox => {
            w(WorldOp::ChatText, &[]);
            w(WorldOp::TextChatBox, &[]);
            0
        }
        WorldOp::CalClass => w(WorldOp::TextCalClass, &[a[0]]),
        WorldOp::CalType => w(WorldOp::TextCalType, &[a[0]]),
        WorldOp::CalTargetKind => {
            if w(WorldOp::TextCalClass, &[a[0]]) != 0 {
                w(WorldOp::TextCalTargetKind, &[])
            } else {
                -1
            }
        }
        WorldOp::AddPendingPlayer => {
            let copy = w(WorldOp::EffectNew, &[]);
            w(WorldOp::EffectCopy, &[copy]);
            let eid = crate::ids::ScenarioElementId::from_raw(w(WorldOp::AttributeEffectFields, &[copy]) as u64)
                .expect("live effect id");
            crate::scenario::store::with_effect_mut(eid, |ef| ef.mFields.mPlayer = a[0] as u32);
            w(WorldOp::EffectAdd, &[copy]);
            w(WorldOp::EffectFree, &[copy]);
            0
        }
        WorldOp::CameraKey => {
            // the camera APIs take the original base-unit pointer, its optional complex-unit link included
            let duration = a[1] as i32;
            let unit = w(WorldOp::ReadUnit, &[a[0]]);
            let key = w(WorldOp::KeyNew, &[]);
            w(WorldOp::KeyOffset, &[key]);
            w(WorldOp::KeyFocus, &[key, unit]);
            w(WorldOp::KeyTurn, &[key, unit]);
            w(WorldOp::KeyWait, &[key, bits(0.0)]);
            w(WorldOp::KeyChanged, &[key, (duration == 0) as i64]);
            let rate = if duration == 0 { 0.0 } else { 1.0f32 / duration as f32 };
            w(WorldOp::KeyRate, &[key, bits(rate)]);
            w(WorldOp::KeyAdd, &[key]);
            w(WorldOp::KeyFree, &[key]);
            0
        }
        WorldOp::CuSet if a[0] == EE_SCENARIO_CU_GARRISON_WAIT => {
            w(WorldOp::CuUnitsClear, &[]);
            w(WorldOp::CuQueueGarrison, &[]);
            // SMEAction
            w(WorldOp::CuStartAction, &[ACTION_WAIT_FOR_GARRISON_COST]);
            w(WorldOp::CuActionChanged, &[]);
            0
        }
        WorldOp::CuSet if a[0] == EE_SCENARIO_CU_KILL => {
            if a[1] == 0 {
                w(WorldOp::CuKill, &[]);
            } else {
                w(WorldOp::CuResourceZero, &[]);
                w(WorldOp::CuTaken, &[]);
                w(WorldOp::CuKillUnit, &[]);
            }
            0
        }
        _ => return None,
    })
}

#[cfg(test)]
#[path = "effect_text_tests.rs"]
mod tests;

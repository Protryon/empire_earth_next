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
const SECTIONS: [usize; 3] = [0, 3, 2];

fn bits(v: f32) -> i64 {
    v.to_bits() as i64
}

/// The world operation `op` composed of the C++ statements `cpp` runs, or `None` for the others.
pub fn compose(cpp: &mut dyn FnMut(WorldOp) -> i64, op: WorldOp) -> Option<i64> {
    let w = cpp;
    // the context effect's numbers, read at once
    let effect = |w: &mut dyn FnMut(WorldOp) -> i64| -> EeScenarioEffectFields {
        let id = crate::ids::ScenarioElementId::from_raw(w(WorldOp::TextEffectFields) as u64).expect("live effect id");
        crate::scenario::store::with_effect(id, |e| e.mFields).expect("live effect")
    };
    Some(match op {
        WorldOp::Flare(arg0, arg1, arg2) => {
            let player = w(WorldOp::Player(i64::from(arg0)));
            w(WorldOp::TextFlare(player as u64, arg1, arg2));
            0
        }
        WorldOp::PlaySound => {
            let packed = w(WorldOp::SoundLoad) as u64;
            let sample = packed as u32;
            let instance = (packed >> 32) as u32;
            // UIsNone32: the low 32 bits all set
            if instance != u32::MAX {
                w(WorldOp::SoundRegister(sample, instance));
            }
            0
        }
        WorldOp::ChangeText(arg0, arg1) => {
            let form = w(WorldOp::SciForm);
            if let Some(&slot) = SECTIONS.get(arg0 as usize) {
                if arg1 {
                    w(WorldOp::SectionClear(slot));
                } else {
                    w(WorldOp::SectionAppend(slot));
                }
            }
            // SMEPlayTrumpets
            let sound = w(WorldOp::SoundObject(SOUND_TRUMPETS as u32));
            if sound != 0 {
                w(WorldOp::SoundPlay(sound as usize));
            }
            w(WorldOp::FormBlink(form as usize));
            0
        }
        WorldOp::Dialogue(arg0) => {
            let e = effect(w);
            let m = crate::ids::ScenarioMessageId::from_raw(w(WorldOp::MsgNew) as u64).expect("new dialogue message");
            w(WorldOp::MsgText(m));
            w(WorldOp::MsgDuration(m, e.mDuration.wrapping_mul(1000)));
            w(WorldOp::MsgCinematic(m, arg0));
            let object = w(WorldOp::Object(e.mObject as i32)) as u64;
            w(WorldOp::ReadObjectEvaluate(object));
            let unit = if w(WorldOp::ObjectUnitCount(object)) > 0 {
                let id = w(WorldOp::ObjectUnitAt(object, 0));
                w(WorldOp::ReadUnit(id as u32))
            } else {
                0
            };
            if unit != 0 {
                let unit_type = w(WorldOp::UnitType(unit as u64));
                w(WorldOp::MsgUnitType(m, unit_type as u32));
                w(WorldOp::MsgScroll(m, e.mIntValue1));
                let id = w(WorldOp::UnitId(unit));
                w(WorldOp::MsgUnitId(m, id as u32));
            } else {
                w(WorldOp::MsgUnitType(m, 0));
            }
            w(WorldOp::MsgSound(m));
            w(WorldOp::MsgAdd(m));
            w(WorldOp::MsgFree(m));
            0
        }
        WorldOp::ChatLog => {
            let e = effect(w);
            w(WorldOp::TextChatLog(e.mDuration.wrapping_mul(1000)));
            0
        }
        WorldOp::ChatBox => {
            w(WorldOp::ChatText);
            w(WorldOp::TextChatBox);
            0
        }
        WorldOp::CalClass(arg0) => w(WorldOp::TextCalClass(arg0 as u32)),
        WorldOp::CalType(arg0) => w(WorldOp::TextCalType(arg0 as u32)),
        WorldOp::CalTargetKind(arg0) => {
            if w(WorldOp::TextCalClass(arg0 as u32)) != 0 {
                w(WorldOp::TextCalTargetKind)
            } else {
                -1
            }
        }
        WorldOp::AddPendingPlayer(arg0) => {
            let copy = w(WorldOp::EffectNew) as u64;
            w(WorldOp::EffectCopy(copy));
            let eid = crate::ids::ScenarioElementId::from_raw(w(WorldOp::AttributeEffectFields(copy)) as u64)
                .expect("live effect id");
            crate::scenario::store::with_effect_mut(eid, |ef| ef.mFields.mPlayer = arg0);
            w(WorldOp::EffectAdd(copy));
            w(WorldOp::EffectFree(copy));
            0
        }
        WorldOp::CameraKey(arg0, arg1) => {
            // the camera APIs take the original base-unit pointer, its optional complex-unit link included
            let duration = arg1 as i32;
            let unit = w(WorldOp::ReadUnit(arg0 as u32));
            let key = w(WorldOp::KeyNew);
            w(WorldOp::KeyOffset(key));
            w(WorldOp::KeyFocus(key, unit));
            w(WorldOp::KeyTurn(key, unit));
            w(WorldOp::KeyWait(key, bits(0.0)));
            w(WorldOp::KeyChanged(key, (duration == 0) as i64));
            let rate = if duration == 0 { 0.0 } else { 1.0f32 / duration as f32 };
            w(WorldOp::KeyRate(key, bits(rate)));
            w(WorldOp::KeyAdd(key));
            w(WorldOp::KeyFree(key));
            0
        }
        WorldOp::CuSet(arg0, _) if arg0 == EE_SCENARIO_CU_GARRISON_WAIT => {
            w(WorldOp::CuUnitsClear);
            w(WorldOp::CuQueueGarrison);
            // SMEAction
            w(WorldOp::CuStartAction(ACTION_WAIT_FOR_GARRISON_COST));
            w(WorldOp::CuActionChanged);
            0
        }
        WorldOp::CuSet(arg0, arg1) if arg0 == EE_SCENARIO_CU_KILL => {
            if arg1 == 0 {
                w(WorldOp::CuKill);
            } else {
                w(WorldOp::CuResourceZero);
                w(WorldOp::CuTaken);
                w(WorldOp::CuKillUnit);
            }
            0
        }
        _ => return None,
    })
}

#[cfg(test)]
#[path = "effect_text_tests.rs"]
mod tests;

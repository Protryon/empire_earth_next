//! Scenario manager teardown, timed effects, camera control and round capture.
//! The save format and record filtering live in `stream`.

// c_long/c_ulong are 32 bits on Windows
#![allow(clippy::unnecessary_cast)]

use std::ffi::c_void;

use crate::scenario::round::{camera_step, EeScenarioRoundHost, Round, EE_SCENARIO_ROUND_CAPTURE};

// ---- the round host's statements (on the manager `m`)
/// TEST ONLY: `EESMCaptureUpdate(m, a != 0)`.
pub const EE_SCENARIO_ROUND_CAPTURE_RECORD: u32 = 76;
/// `DeleteVectorContents` of `m->mTriggers`, `mConditions`, `mEffects`, `mObjects`, `mAreas`, `mPendingEffects`.
pub const EE_SCENARIO_ROUND_DELETE_TRIGGERS: u32 = 77;
pub const EE_SCENARIO_ROUND_DELETE_CONDITIONS: u32 = 78;
pub const EE_SCENARIO_ROUND_DELETE_EFFECTS: u32 = 79;
pub const EE_SCENARIO_ROUND_DELETE_OBJECTS: u32 = 80;
pub const EE_SCENARIO_ROUND_DELETE_AREAS: u32 = 81;
pub const EE_SCENARIO_ROUND_DELETE_PENDING: u32 = 82;
/// `ee_scenario_timed_free(m->mTimedEffects)`, `m->mTimedEffects = NULL`.
pub const EE_SCENARIO_ROUND_TIMED_FREE: u32 = 83;
pub const EE_SCENARIO_ROUND_TIMED_FORGET: u32 = 84;

/// `m->mEffects.size()`, `m->mEffects[a]` (a handle).
pub const EE_SCENARIO_ROUND_EFFECTS: u32 = 88;
pub const EE_SCENARIO_ROUND_EFFECT_AT: u32 = 89;
/// The held point (the original's local) set to `gWorld.mLine.GetStart()`: its address (a `GE3DPoint*`, x, y, z
/// `f32`s); `gWorld.mCameraControl.mZoom`, `gSideScrollSpeed` (an `f32`'s bits each);
/// `gWorld.mCameraControl.SetLocation(the held point, false, true)`.
pub const EE_SCENARIO_ROUND_LINE_START: u32 = 90;
pub const EE_SCENARIO_ROUND_CAMERA_ZOOM_FIELD: u32 = 92;
pub const EE_SCENARIO_ROUND_SIDE_SCROLL_SPEED: u32 = 93;
pub const EE_SCENARIO_ROUND_CAMERA_SET_START: u32 = 94;

/// `EEScenarioManager::~EEScenarioManager`: the media unloaded, the element lists deleted, the timed queue freed.
pub fn destroy<H: Round>(h: &mut H) {
    crate::scenario::cinematic::unload_media(h, false);
    for op in EE_SCENARIO_ROUND_DELETE_TRIGGERS..=EE_SCENARIO_ROUND_DELETE_AREAS {
        h.op(op, 0, 0, 0.0);
    }
    h.op(EE_SCENARIO_ROUND_TIMED_FREE, 0, 0, 0.0);
    h.op(EE_SCENARIO_ROUND_TIMED_FORGET, 0, 0, 0.0);
    h.op(EE_SCENARIO_ROUND_DELETE_PENDING, 0, 0, 0.0);
}

/// `SetTimedEffectHasRun`: the effect's `mEffects` index (the first holding it), its timed entries' flag.
pub fn set_timed_has_run<H: Round>(h: &mut H, effect: i64, flag: bool) {
    let count = h.op(EE_SCENARIO_ROUND_EFFECTS, 0, 0, 0.0) as u32;
    let mut index: u32 = 0;
    while index < count && h.op(EE_SCENARIO_ROUND_EFFECT_AT, index as i64, 0, 0.0) != effect {
        index += 1;
    }
    let found = effect != 0 && index < count;
    h.queue(|q| q.set_has_run(found.then_some(index), flag));
}

fn float(v: i64) -> f32 {
    f32::from_bits(v as u32)
}

/// `MoveCameraToStart`: the camera one step from the line's start towards the scenario's start (`mStartX`,
/// `mStartY`), the step `(mZoom + 0.5) * gSideScrollSpeed`.
pub fn move_camera_to_start<H: Round>(h: &mut H) {
    let packed = h.op(EE_SCENARIO_ROUND_LINE_START, 0, 0, 0.0) as u64;
    let mut at = [f32::from_bits(packed as u32), f32::from_bits((packed >> 32) as u32)];
    let zoom = float(h.op(EE_SCENARIO_ROUND_CAMERA_ZOOM_FIELD, 0, 0, 0.0));
    let speed = float(h.op(EE_SCENARIO_ROUND_SIDE_SCROLL_SPEED, 0, 0, 0.0));
    if !h.fields(|f| camera_step(f, &mut at, (zoom + 0.5) * speed)) {
        return;
    }
    h.op(EE_SCENARIO_ROUND_CAMERA_SET_START, at[0].to_bits() as i64, at[1].to_bits() as i64, 0.0);
}

/// The round host's operations composed here, or `None` for the others (the capture: only while recording).
pub fn compose<H: Round>(h: &mut H, op: u32, a: i64) -> Option<i64> {
    if op != EE_SCENARIO_ROUND_CAPTURE {
        return None;
    }
    if crate::app::capture_record::active() {
        h.op(EE_SCENARIO_ROUND_CAPTURE_RECORD, a, 0, 0.0);
    }
    Some(0)
}

// ---- the C ABI (the C++ members forward here with their round host, `EESMRoundHost(this)`)

/// `EEScenarioManager::~EEScenarioManager`.
pub fn ee_scenario_manager_destroy(mut host: EeScenarioRoundHost) {
    destroy(&mut host);
}

/// `EEScenarioManager::SetTimedEffectHasRun` (`effect` the `EESMEffect*`).
pub fn ee_scenario_set_timed_has_run(mut host: EeScenarioRoundHost, effect: *const c_void, flag: bool) {
    set_timed_has_run(&mut host, effect as usize as i64, flag);
}

/// `EEScenarioManager::MoveCameraToStart`.
pub fn ee_scenario_move_camera_to_start(mut host: EeScenarioRoundHost) {
    move_camera_to_start(&mut host);
}

#[cfg(test)]
#[path = "manager_compose_tests.rs"]
mod tests;

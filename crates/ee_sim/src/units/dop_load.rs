//! The sections of `EEComplexUnit::Load` that were C++ loops (the units' lane, round 7; were
//! EEComplexDoppelganger.cpp's `EEComplexUnitLoadSection`): the build queue, the citizen queue, the cargo, the held
//! units, the unit variables and the port's live state. The reads go through the saves' host primitives with the
//! overload the original called; each container statement is one `EE_UNITS_UNIT_LOAD_SET` case of the host
//! (`EEUnitSaveOperation`), asked in the original's order. The waypoints (the Paths lane's list) and the goal
//! queues (each queue's own `Load`) stay host sections.
//!
//! The first tick restores saved counters and contacts only on the original live unit.

#![allow(clippy::unnecessary_cast)]

use crate::units::unit_load::*;
use crate::units::unit_save::{EeUnitsUnitSaveIo, SaveHost};
use crate::world::unit_fields::{EeUnitsIgnoredTarget, EeUnitsTilePoint};

/// a value of the unit being loaded (`index`: `EE_UNITS_UNIT_LOAD_GET_*`; io.i in an argument, the answer in io)
pub const EE_UNITS_UNIT_LOAD_GET: i32 = 114;
/// `mTurretAngles != NULL ? mNumTurretAngles : 0` (io.i)
pub const EE_UNITS_UNIT_LOAD_GET_TURRET_COUNT: u32 = 0;
/// `mTurretAngles[io.i]` (io.f)
pub const EE_UNITS_UNIT_LOAD_GET_TURRET_ANGLE: u32 = 1;
/// `sLoadedContacts.empty()` (io.i)
pub const EE_UNITS_UNIT_LOAD_GET_CONTACTS_EMPTY: u32 = 2;

// ---- the sections' statements (`EE_UNITS_UNIT_LOAD_SET`'s index; io.i the value)
/// `mBuildQueue.clear()`
pub const EE_UNITS_UNIT_LOAD_SET_BUILD_QUEUE_CLEAR: u32 = 24;
/// the build queue entry's second (`theSecond = io.i`)
pub const EE_UNITS_UNIT_LOAD_SET_BUILD_QUEUE_SECOND: u32 = 25;
/// `mBuildQueue.push_back({io.i, theSecond})`
pub const EE_UNITS_UNIT_LOAD_SET_BUILD_QUEUE_PUSH: u32 = 26;
/// `mCitizenBuildQueue.clear()`
pub const EE_UNITS_UNIT_LOAD_SET_CITIZEN_QUEUE_CLEAR: u32 = 27;
/// `mCitizenBuildQueue.push_back(reinterpret_cast<EEUnit*>(io.i))`
pub const EE_UNITS_UNIT_LOAD_SET_CITIZEN_QUEUE_PUSH: u32 = 28;
/// `mCargo.clear()`
pub const EE_UNITS_UNIT_LOAD_SET_CARGO_CLEAR: u32 = 29;
/// `mCargo.push_back(reinterpret_cast<EEComplexUnit*>(io.i))`
pub const EE_UNITS_UNIT_LOAD_SET_CARGO_PUSH: u32 = 30;
/// `mHeldUnits.resize(io.i, NULL)`
pub const EE_UNITS_UNIT_LOAD_SET_HELD_RESIZE: u32 = 31;
/// the slot of the next element set (`theSlot = io.i`)
pub const EE_UNITS_UNIT_LOAD_SET_SLOT: u32 = 32;
/// `mHeldUnits[theSlot] = reinterpret_cast<EEComplexUnit*>(io.i)`
pub const EE_UNITS_UNIT_LOAD_SET_HELD_UNIT: u32 = 33;
/// `mUnitVariables[theSlot] = io.i`
pub const EE_UNITS_UNIT_LOAD_SET_UNIT_VARIABLE: u32 = 34;
/// `EEAfterLoad` of the live state io.i (its apply at the first tick, its free with the fix-up)
pub const EE_UNITS_UNIT_LOAD_SET_LIVE_REGISTER: u32 = 35;
/// `EEAfterLoad(RestoreLoadedContacts)`
pub const EE_UNITS_UNIT_LOAD_SET_CONTACTS_REGISTER: u32 = 36;
/// `sLoadedContacts.push_back(((this, mUnitID), {}))`
pub const EE_UNITS_UNIT_LOAD_SET_CONTACTS_BEGIN: u32 = 37;
/// `sLoadedContacts.back().second.push_back(io.i)`
pub const EE_UNITS_UNIT_LOAD_SET_CONTACT_ID: u32 = 38;

fn read<H: SaveHost + ?Sized>(h: &mut H, op: i32, old: i64) -> (i32, i64) {
    let mut io = EeUnitsUnitSaveIo { i: old, ..Default::default() };
    let r = h.op(op, 0, &mut io);
    (r, io.i)
}

fn read_float<H: SaveHost + ?Sized>(h: &mut H, old: f32) -> (i32, f32) {
    let mut io = EeUnitsUnitSaveIo { f: old, ..Default::default() };
    let r = h.op(EE_UNITS_UNIT_LOAD_READ_FLOAT, 0, &mut io);
    (r, io.f)
}

fn set<H: SaveHost + ?Sized>(h: &mut H, index: u32, i: i64) {
    h.op(EE_UNITS_UNIT_LOAD_SET, index, &mut EeUnitsUnitSaveIo { i, ..Default::default() });
}

fn get<H: SaveHost + ?Sized>(h: &mut H, index: u32, i: i64) -> EeUnitsUnitSaveIo {
    let mut io = EeUnitsUnitSaveIo { i, ..Default::default() };
    h.op(EE_UNITS_UNIT_LOAD_GET, index, &mut io);
    io
}

/// The build queue: a `long` count, then (`long` technology, `unsigned long` flag from 0xf8 on, else 0); each
/// entry pushed when its reads succeed. The result.
pub fn build_queue<H: SaveHost + ?Sized>(h: &mut H, minor: u32) -> i32 {
    set(h, EE_UNITS_UNIT_LOAD_SET_BUILD_QUEUE_CLEAR, 0);
    let (mut r, count) = read(h, EE_UNITS_UNIT_LOAD_READ_LONG, 0);
    let (mut first, mut second) = (0i64, 0i64);
    let mut i = 0i64;
    while i < count && r == 0 {
        (r, first) = read(h, EE_UNITS_UNIT_LOAD_READ_LONG, first);
        if r == 0 {
            if minor < 0xf8 {
                second = 0;
            } else {
                (r, second) = read(h, EE_UNITS_UNIT_LOAD_READ_ULONG, second);
            }
            if r == 0 {
                set(h, EE_UNITS_UNIT_LOAD_SET_BUILD_QUEUE_SECOND, second);
                set(h, EE_UNITS_UNIT_LOAD_SET_BUILD_QUEUE_PUSH, first);
            }
        }
        i += 1;
    }
    r
}

/// The citizen queue or the cargo (`clear`, `push`): a `long` count, then the `unsigned long` ids read into the
/// original's `theValue` (`value`, carried in and out). The result.
pub fn ids<H: SaveHost + ?Sized>(h: &mut H, clear: u32, push: u32, value: &mut i64) -> i32 {
    set(h, clear, 0);
    let (mut r, count) = read(h, EE_UNITS_UNIT_LOAD_READ_LONG, 0);
    let mut j = 0i64;
    while j < count && r == 0 {
        (r, *value) = read(h, EE_UNITS_UNIT_LOAD_READ_ULONG, *value);
        if r == 0 {
            set(h, push, *value);
        }
        j += 1;
    }
    r
}

/// The held units: a `long` count (the vector resized to it), then the ids into `theValue`; a failed read with
/// elements left leaves for `LoadLateVersions` (the bool). The result.
pub fn held_units<H: SaveHost + ?Sized>(h: &mut H, value: &mut i64) -> (i32, bool) {
    let (mut r, count) = read(h, EE_UNITS_UNIT_LOAD_READ_LONG, 0);
    set(h, EE_UNITS_UNIT_LOAD_SET_HELD_RESIZE, count);
    for n in 0..count.max(0) {
        if r != 0 {
            return (r, true);
        }
        (r, *value) = read(h, EE_UNITS_UNIT_LOAD_READ_ULONG, *value);
        set(h, EE_UNITS_UNIT_LOAD_SET_SLOT, n);
        set(h, EE_UNITS_UNIT_LOAD_SET_HELD_UNIT, *value);
    }
    (r, false)
}

/// The unit variables: a `long` count, then `long`s read into the original's `theState` (`state`). The result.
pub fn unit_variables<H: SaveHost + ?Sized>(h: &mut H, state: &mut i64) -> i32 {
    let (mut r, count) = read(h, EE_UNITS_UNIT_LOAD_READ_LONG, 0);
    let mut k = 0i64;
    while k < count && r == 0 {
        (r, *state) = read(h, EE_UNITS_UNIT_LOAD_READ_LONG, *state);
        if r == 0 {
            set(h, EE_UNITS_UNIT_LOAD_SET_SLOT, k);
            set(h, EE_UNITS_UNIT_LOAD_SET_UNIT_VARIABLE, *state);
        }
        k += 1;
    }
    r
}

/// The live state read at the load, put back at the first tick.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EeUnitsLiveState {
    animation_fraction: f32,
    next_frame: i64,
    collision_radius: f32,
    push_velocity_x: f32,
    push_velocity_y: f32,
    f24c: f32,
    ai_state: i64,
    next_trigger_time: i64,
    /// (tile x, tile y, from x, from y, unit id, time)
    ignored_targets: Vec<[i64; 6]>,
    bounded_path_tiles: Vec<(i64, i64)>,
    running: bool,
    frame: i64,
    flight_time: i64,
    rotting_away_time: i64,
    current_research: i64,
    last_hit_points: i64,
    garrison_count: i64,
    power: i64,
    /// the turret angles as they were before the reads (the load's LoadMedia zeroes them after Load)
    turret_angles: Vec<f32>,
}

/// The port's live state (0.254; 0.256's running state when `running`): the floats and counters, the ignored
/// targets, the bounded path tiles, then the running counters and the contacts' ids; on success the contacts go to
/// `sLoadedContacts` and the state to `EEAfterLoad`. The result.
pub fn live_state<H: SaveHost + ?Sized>(h: &mut H, running: bool) -> i32 {
    let mut s = EeUnitsLiveState::default();
    let turrets = get(h, EE_UNITS_UNIT_LOAD_GET_TURRET_COUNT, 0).i;
    for q in 0..turrets.max(0) {
        let angle = get(h, EE_UNITS_UNIT_LOAD_GET_TURRET_ANGLE, q).f;
        s.turret_angles.push(angle);
    }
    let mut live_count = 0i64;
    let mut r;
    macro_rules! long {
        ($op:expr, $f:expr) => {{
            let (res, v) = read(h, $op, $f);
            $f = v;
            res
        }};
    }
    macro_rules! float {
        ($f:expr) => {{
            let (res, v) = read_float(h, $f);
            $f = v;
            res
        }};
    }
    r = float!(s.animation_fraction);
    if r == 0 {
        r = long!(EE_UNITS_UNIT_LOAD_READ_LONG, s.next_frame);
    }
    if r == 0 {
        r = float!(s.collision_radius);
    }
    if r == 0 {
        r = float!(s.push_velocity_x);
    }
    if r == 0 {
        r = float!(s.push_velocity_y);
    }
    if r == 0 {
        r = float!(s.f24c);
    }
    if r == 0 {
        r = long!(EE_UNITS_UNIT_LOAD_READ_LONG, s.ai_state);
    }
    if r == 0 {
        r = long!(EE_UNITS_UNIT_LOAD_READ_ULONG, s.next_trigger_time);
    }
    if r == 0 {
        r = long!(EE_UNITS_UNIT_LOAD_READ_ULONG, live_count);
    }
    let mut k = 0i64;
    while k < live_count && r == 0 {
        let mut a = [0i64; 6];
        for (n, v) in a.iter_mut().enumerate() {
            let op = if n < 4 { EE_UNITS_UNIT_LOAD_READ_LONG } else { EE_UNITS_UNIT_LOAD_READ_ULONG };
            r = long!(op, *v);
            if r != 0 {
                break;
            }
        }
        if r == 0 {
            s.ignored_targets.push(a);
        }
        k += 1;
    }
    live_count = 0;
    if r == 0 {
        r = long!(EE_UNITS_UNIT_LOAD_READ_ULONG, live_count);
    }
    let mut k = 0i64;
    while k < live_count && r == 0 {
        let (mut x, mut y) = (0i64, 0i64);
        r = long!(EE_UNITS_UNIT_LOAD_READ_LONG, x);
        if r == 0 {
            r = long!(EE_UNITS_UNIT_LOAD_READ_LONG, y);
        }
        if r == 0 {
            s.bounded_path_tiles.push((x, y));
        }
        k += 1;
    }
    if r == 0 && running {
        s.running = true;
        r = long!(EE_UNITS_UNIT_LOAD_READ_ULONG, s.frame);
        for f in [
            &mut s.flight_time,
            &mut s.rotting_away_time,
            &mut s.current_research,
            &mut s.last_hit_points,
            &mut s.garrison_count,
            &mut s.power,
        ] {
            if r == 0 {
                let (res, v) = read(h, EE_UNITS_UNIT_LOAD_READ_LONG, *f);
                *f = v;
                r = res;
            }
        }
        if r == 0 {
            r = long!(EE_UNITS_UNIT_LOAD_READ_ULONG, live_count);
        }
        let mut contacts = Vec::new();
        let mut k = 0i64;
        while k < live_count && r == 0 {
            let mut id = 0i64;
            r = long!(EE_UNITS_UNIT_LOAD_READ_ULONG, id);
            if r == 0 {
                contacts.push(id);
            }
            k += 1;
        }
        if r == 0 {
            // once per load (the first unit read registers it; it runs at the first tick)
            if get(h, EE_UNITS_UNIT_LOAD_GET_CONTACTS_EMPTY, 0).i != 0 {
                set(h, EE_UNITS_UNIT_LOAD_SET_CONTACTS_REGISTER, 0);
            }
            set(h, EE_UNITS_UNIT_LOAD_SET_CONTACTS_BEGIN, 0);
            for id in contacts {
                set(h, EE_UNITS_UNIT_LOAD_SET_CONTACT_ID, id);
            }
        }
    }
    if r == 0 {
        h.register_live_state(s);
    }
    r
}

/// The unit saved by the loader may have been removed or its ID reused.
fn live_apply(unit: u64, current: u64, s: &EeUnitsLiveState, model_parts: impl FnOnce() -> usize) {
    use crate::units::rec::with_unit_mut;
    if unit != current {
        return;
    }
    let restored = with_unit_mut(unit, |u| {
        let x = &mut u.complex;
        x.mAnimationFraction = s.animation_fraction;
        x.mNextFrame = s.next_frame as i32;
        x.mCollisionRadius = s.collision_radius;
        x.mPushVelocityX = s.push_velocity_x;
        x.mPushVelocityY = s.push_velocity_y;
        x.mF24C = s.f24c;
        x.mAIState = s.ai_state as i32;
        x.mNextTriggerTime = s.next_trigger_time as u32;
        x.mIgnoredTargets.clear();
        x.mIgnoredTargets.extend(s.ignored_targets.iter().map(|entry| EeUnitsIgnoredTarget {
            mTileX: entry[0] as i32,
            mTileY: entry[1] as i32,
            mFromX: entry[2] as i32,
            mFromY: entry[3] as i32,
            mUnitID: entry[4] as u32,
            mTime: entry[5] as u32,
        }));
        x.mBoundedPathTiles.clear();
        x.mBoundedPathTiles
            .extend(s.bounded_path_tiles.iter().map(|&(x, y)| EeUnitsTilePoint { mX: x as i32, mY: y as i32 }));
        if s.running {
            u.physical_model.frame = s.frame as u32;
            x.mFlightTime = s.flight_time as i32;
            x.mRottingAwayTime = s.rotting_away_time as i32;
            x.mCurrentResearch = s.current_research as i32;
            x.mLastHitPoints = s.last_hit_points as i32;
            x.mGarrisonCount = s.garrison_count as i32;
            x.mPower = s.power as i32;
        }
    });
    if restored.is_none() {
        return;
    }
    // Looking up a foundation's player-specific graphic can re-enter simulation.
    // Resolve the target again afterwards and respect the surviving angle storage.
    let parts = model_parts().min(s.turret_angles.len());
    if parts != 0 {
        with_unit_mut(unit, |u| {
            let angles = &mut u.complex.mTurretAngles;
            let n = angles.len().min(parts);
            angles[..n].copy_from_slice(&s.turret_angles[..n]);
        });
    }
}

#[cfg(not(test))]
pub(crate) mod game {
    use super::*;
    pub(crate) fn apply(unit: u64, id: u32, s: &EeUnitsLiveState) {
        live_apply(unit, crate::world::game_hooks::world_unit(id), s, || {
            crate::units::dop_repair::game::model_parts(unit) as usize
        });
    }
}

#[cfg(test)]
#[path = "dop_load_tests.rs"]
mod tests;

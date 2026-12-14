//! Write complex unit sections in the original stream order.

// `c_long` and `c_ulong` are 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use crate::units::unit_save::*;

// ---- the statements (`op` of the callback; `index` an element; the value in io)
/// `io.i = mCitizenBuildQueue.size()`
pub const EE_UNITS_DOPS_CITIZEN_QUEUE_SIZE: i32 = 400;
/// `io.i = mCitizenBuildQueue[index]->mIsValid`
pub const EE_UNITS_DOPS_CITIZEN_VALID: i32 = 401;
/// `io.i = mCitizenBuildQueue[index]->mUnitID`
pub const EE_UNITS_DOPS_CITIZEN_ID: i32 = 402;
/// `io.i = mWaypoints.size()`
pub const EE_UNITS_DOPS_WAYPOINT_COUNT: i32 = 403;
/// `mWaypoints[index].mLocation.Save(file)` (the result)
pub const EE_UNITS_DOPS_WAYPOINT_SAVE_LOCATION: i32 = 404;
/// `io.f = mWaypoints[index].mDistance`
pub const EE_UNITS_DOPS_WAYPOINT_DISTANCE: i32 = 405;
/// `io.f = mWaypoints[index].mStartDistance`
pub const EE_UNITS_DOPS_WAYPOINT_START_DISTANCE: i32 = 406;
/// `io.i = GetModel()->GetNumParts()`
pub const EE_UNITS_DOPS_MODEL_PARTS: i32 = 407;
/// `io.f = mTurretAngles[index]`
pub const EE_UNITS_DOPS_TURRET_ANGLE: i32 = 408;
/// `io.i = mGoalQueues.size()`
pub const EE_UNITS_DOPS_GOAL_QUEUE_COUNT: i32 = 409;
/// `mGoalQueues[index].Save(major, minor, file)` (the result)
pub const EE_UNITS_DOPS_GOAL_QUEUE_SAVE: i32 = 410;
/// `io.i = mIgnoredTargets.size()`
pub const EE_UNITS_DOPS_IGNORED_COUNT: i32 = 411;
/// `io.i = mIgnoredTargets[index]`'s `mTileX`, `mTileY`, `mFromX`, `mFromY` (`long`s), `mUnitID`, `mTime`
/// (`unsigned long`s): the six operations from here
pub const EE_UNITS_DOPS_IGNORED_TILE_X: i32 = 412;
pub const EE_UNITS_DOPS_IGNORED_TILE_Y: i32 = 413;
pub const EE_UNITS_DOPS_IGNORED_FROM_X: i32 = 414;
pub const EE_UNITS_DOPS_IGNORED_FROM_Y: i32 = 415;
pub const EE_UNITS_DOPS_IGNORED_UNIT_ID: i32 = 416;
pub const EE_UNITS_DOPS_IGNORED_TIME: i32 = 417;
/// `io.b = gPathManager.GetPathGoal(unit, the tile)`
pub const EE_UNITS_DOPS_PATH_GOAL: i32 = 418;
/// the tile's `Save(file)` (the result)
pub const EE_UNITS_DOPS_TILE_SAVE: i32 = 419;
/// the tile `= U2DPoint<long>()`
pub const EE_UNITS_DOPS_TILE_RESET: i32 = 420;
/// `io.i = mHerd != NULL`
pub const EE_UNITS_DOPS_HAS_HERD: i32 = 421;
/// `mHerd->HasUnit(unit)`
pub const EE_UNITS_DOPS_HERD_HAS_UNIT: i32 = 422;
/// The callback with the composite operations answered in front of it.
pub(crate) struct DopSaveHost<'a, H: SaveHost> {
    pub(crate) inner: &'a mut H,
}

impl<H: SaveHost> DopSaveHost<'_, H> {
    fn ask(&mut self, op: i32, index: u32) -> EeUnitsUnitSaveIo {
        let mut io = EeUnitsUnitSaveIo::default();
        self.inner.op(op, index, &mut io);
        io
    }
    fn i(&mut self, op: i32, index: u32) -> i64 {
        self.ask(op, index).i
    }
    fn f(&mut self, op: i32, index: u32) -> f32 {
        self.ask(op, index).f
    }
    fn yes(&mut self, op: i32) -> bool {
        self.i(op, 0) != 0
    }
    fn result(&mut self, op: i32, index: u32) -> i32 {
        self.inner.op(op, index, &mut EeUnitsUnitSaveIo::default())
    }
    fn long(&mut self, v: i64) -> i32 {
        self.inner.write_long(v as i32)
    }
    fn ulong(&mut self, v: i64) -> i32 {
        self.inner.write_ulong(v as u32)
    }
    fn float(&mut self, v: f32) -> i32 {
        self.inner.write_float(v)
    }
    fn bool(&mut self, v: u8) -> i32 {
        self.inner.write_bool(v != 0)
    }
    /// The save sections (`EE_UNITS_UNIT_SAVE_SECTION_*`) this host writes; None for the others.
    fn save_section(&mut self, index: u32) -> Option<i32> {
        Some(match index {
            EE_UNITS_UNIT_SAVE_SECTION_CITIZEN_QUEUE => {
                let queued = self.i(EE_UNITS_DOPS_CITIZEN_QUEUE_SIZE, 0) as i32;
                let mut length: i32 = 0;
                for j in 0..queued {
                    if self.i(EE_UNITS_DOPS_CITIZEN_VALID, j as u32) != 0 {
                        length += 1;
                    }
                }
                let mut r = self.long(i64::from(length));
                let mut j = 0;
                while j < queued && r == 0 {
                    if self.i(EE_UNITS_DOPS_CITIZEN_VALID, j as u32) != 0 {
                        let id = self.i(EE_UNITS_DOPS_CITIZEN_ID, j as u32) as u32;
                        r = self.ulong(id as i64);
                    }
                    j += 1;
                }
                r
            }
            EE_UNITS_UNIT_SAVE_SECTION_WAYPOINTS => {
                let length = self.i(EE_UNITS_DOPS_WAYPOINT_COUNT, 0) as i32;
                let mut r = self.long(i64::from(length));
                let mut p = 0;
                while p < length && r == 0 {
                    let distance = self.f(EE_UNITS_DOPS_WAYPOINT_DISTANCE, p as u32);
                    let start = self.f(EE_UNITS_DOPS_WAYPOINT_START_DISTANCE, p as u32);
                    r = self.result(EE_UNITS_DOPS_WAYPOINT_SAVE_LOCATION, p as u32);
                    if r == 0 {
                        r = self.float(distance);
                        if r == 0 {
                            r = self.float(start);
                        }
                    }
                    p += 1;
                }
                r
            }
            EE_UNITS_UNIT_SAVE_SECTION_TURRET_ANGLES => {
                let length = self.i(EE_UNITS_DOPS_MODEL_PARTS, 0) as i32;
                let mut r = self.long(i64::from(length));
                let mut q = 0;
                while q < length && r == 0 {
                    let angle = self.f(EE_UNITS_DOPS_TURRET_ANGLE, q as u32);
                    r = self.float(angle);
                    q += 1;
                }
                r
            }
            EE_UNITS_UNIT_SAVE_SECTION_GOAL_QUEUES => {
                let count = self.i(EE_UNITS_DOPS_GOAL_QUEUE_COUNT, 0) as u32;
                let mut r = self.ulong(count as i64);
                for item in 0..count {
                    if r == 0 {
                        r = self.result(EE_UNITS_DOPS_GOAL_QUEUE_SAVE, item as u32);
                    }
                }
                r
            }
            EE_UNITS_UNIT_SAVE_SECTION_IGNORED_TARGETS => {
                let count = self.i(EE_UNITS_DOPS_IGNORED_COUNT, 0) as u32;
                let mut r = self.ulong(count as i64);
                let mut k = 0;
                while (k as u64) < count as u64 && r == 0 {
                    let at = k as u32;
                    let v = self.i(EE_UNITS_DOPS_IGNORED_TILE_X, at);
                    r = self.long(v);
                    if r == 0 {
                        let v = self.i(EE_UNITS_DOPS_IGNORED_TILE_Y, at);
                        r = self.long(v);
                    }
                    if r == 0 {
                        let v = self.i(EE_UNITS_DOPS_IGNORED_FROM_X, at);
                        r = self.long(v);
                    }
                    if r == 0 {
                        let v = self.i(EE_UNITS_DOPS_IGNORED_FROM_Y, at);
                        r = self.long(v);
                    }
                    if r == 0 {
                        let v = self.i(EE_UNITS_DOPS_IGNORED_UNIT_ID, at);
                        r = self.ulong(v);
                    }
                    if r == 0 {
                        let v = self.i(EE_UNITS_DOPS_IGNORED_TIME, at);
                        r = self.ulong(v);
                    }
                    k += 1;
                }
                r
            }
            _ => return None,
        })
    }

    /// The save parts (`EE_UNITS_UNIT_SAVE_PART_*`) this host writes; None for the others.
    fn save_part(&mut self, index: u32) -> Option<i32> {
        Some(match index {
            EE_UNITS_UNIT_SAVE_PART_PATH => {
                self.result(EE_UNITS_DOPS_TILE_RESET, 0);
                let has_path = self.ask(EE_UNITS_DOPS_PATH_GOAL, 0).b;
                let mut r = self.bool(u8::from(has_path != 0));
                if r == 0 {
                    r = self.result(EE_UNITS_DOPS_TILE_SAVE, 0);
                }
                r
            }
            EE_UNITS_UNIT_SAVE_PART_HERD_HAS_UNIT => {
                if self.yes(EE_UNITS_DOPS_HAS_HERD) {
                    self.result(EE_UNITS_DOPS_HERD_HAS_UNIT, 0);
                }
                0
            }
            _ => return None,
        })
    }
}
impl<H: SaveHost> crate::units::save_prim::SaveIo for DopSaveHost<'_, H> {
    fn transfer(&mut self, field: crate::units::save_prim::Primitive<'_>) -> i32 {
        self.inner.transfer(field)
    }
}
impl<H: SaveHost> SaveHost for DopSaveHost<'_, H> {
    fn op(&mut self, op: i32, index: u32, io: &mut EeUnitsUnitSaveIo) -> i32 {
        let answer = match op {
            EE_UNITS_UNIT_SAVE_SECTION => self.save_section(index),
            EE_UNITS_UNIT_SAVE_PART => self.save_part(index),
            _ => None,
        };
        match answer {
            Some(r) => r,
            None => self.inner.op(op, index, io),
        }
    }
}

#[cfg(test)]
#[path = "dop_save_tests.rs"]
mod tests;

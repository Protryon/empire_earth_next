//! Compound sections that may read a different live record after each write.
use crate::units::save_prim::SaveIo;
use crate::units::waypoints::EeUnitsWaypoint;
use crate::world::unit_fields::EeUnitsIgnoredTarget;

pub(super) fn citizen_id(w: &crate::World, handle: u64, slot: usize) -> Option<u32> {
    let unit = crate::units::rec::unit_in(w, handle)?;
    let citizen = w.units().get(unit.complex.mCitizenBuildQueue[slot]?)?;
    citizen.rts.mIsValid.then_some(citizen.rts.mUnitID)
}

/// Count valid citizens first. Recheck each slot on the second pass since
/// writing the count and each individual ID can re-enter simulation.
pub(super) fn citizens(file: &mut impl SaveIo, n: usize, mut get: impl FnMut(usize) -> Option<u32>) -> i32 {
    let count = (0..n).filter(|&i| get(i).is_some()).count();
    let mut r = file.write_long(count as i32);
    for i in 0..n {
        if r != 0 {
            break;
        }
        if let Some(id) = get(i) {
            r = file.write_ulong(id);
        }
    }
    r
}
pub(super) fn waypoints<H: SaveIo>(
    file: &mut H,
    n: usize,
    mut next: impl FnMut(&mut H, usize) -> (i32, EeUnitsWaypoint),
) -> i32 {
    let mut r = file.write_long(n as i32);
    for i in 0..n {
        if r != 0 {
            break;
        }
        let (res, p) = next(file, i);
        r = res;
        if r == 0 {
            r = file.write_float(p.distance);
        }
        if r == 0 {
            r = file.write_float(p.start_distance);
        }
    }
    r
}
pub(super) fn turrets(file: &mut impl SaveIo, n: i32, mut angle: impl FnMut(usize) -> f32) -> i32 {
    let mut r = file.write_long(n);
    for i in 0..n {
        if r != 0 {
            break;
        }
        r = file.write_float(angle(i as usize));
    }
    r
}
pub(super) fn queues<H: SaveIo>(file: &mut H, n: usize, mut save: impl FnMut(&mut H, usize) -> i32) -> i32 {
    let mut r = file.write_ulong(n as u32);
    for i in 0..n {
        if r != 0 {
            break;
        }
        r = save(file, i);
    }
    r
}

pub(super) fn ignored(file: &mut impl SaveIo, n: usize, mut target: impl FnMut(usize) -> EeUnitsIgnoredTarget) -> i32 {
    let mut r = file.write_ulong(n as u32);
    for i in 0..n {
        if r != 0 {
            break;
        }
        r = file.write_long(target(i).mTileX);
        if r == 0 {
            r = file.write_long(target(i).mTileY)
        }
        if r == 0 {
            r = file.write_long(target(i).mFromX)
        }
        if r == 0 {
            r = file.write_long(target(i).mFromY)
        }
        if r == 0 {
            r = file.write_ulong(target(i).mUnitID)
        }
        if r == 0 {
            r = file.write_ulong(target(i).mTime)
        }
    }
    r
}

#[cfg(test)]
#[path = "dop_save_tests.rs"]
mod tests;

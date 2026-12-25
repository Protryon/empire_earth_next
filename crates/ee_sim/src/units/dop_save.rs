//! Compound sections that may read a different live record after each write.
use crate::units::save_prim::SaveIo;
use crate::units::waypoints::EeUnitsWaypoint;
use crate::world::unit_fields::EeUnitsIgnoredTarget;
use ee_base::fs;

pub(super) fn citizen_id(w: &crate::World, id: Option<crate::ids::UnitId>) -> Option<u32> {
    let citizen = w.units().get(id?)?;
    citizen.rts.is_valid.then_some(citizen.rts.unit_id)
}

#[derive(Default)]
pub(super) struct CitizenCount {
    slots: usize,
    valid: usize,
}

pub(super) fn citizen_count(w: &crate::World, queue: &[Option<crate::ids::UnitId>]) -> CitizenCount {
    CitizenCount { slots: queue.len(), valid: queue.iter().filter(|&&id| citizen_id(w, id).is_some()).count() }
}

/// Recheck each slot since writing the count and each individual ID can re-enter simulation.
pub(super) fn citizens<H: SaveIo>(
    file: &mut H,
    count: CitizenCount,
    mut get: impl FnMut(&H, usize) -> Option<u32>,
) -> fs::Result<()> {
    file.write_long(count.valid as i32)?;
    for i in 0..count.slots {
        if let Some(id) = get(file, i) {
            file.write_ulong(id)?;
        }
    }
    Ok(())
}

pub(super) fn waypoints<H: SaveIo>(
    file: &mut H,
    n: usize,
    mut next: impl FnMut(&mut H, usize) -> fs::Result<EeUnitsWaypoint>,
) -> fs::Result<()> {
    file.write_long(n as i32)?;
    for i in 0..n {
        let point = next(file, i)?;
        file.write_float(point.distance)?;
        file.write_float(point.start_distance)?;
    }
    Ok(())
}

pub(super) fn turrets(file: &mut impl SaveIo, n: i32, mut angle: impl FnMut(usize) -> f32) -> fs::Result<()> {
    file.write_long(n)?;
    for i in 0..n {
        file.write_float(angle(i as usize))?;
    }
    Ok(())
}

pub(super) fn queues(file: &mut impl SaveIo, n: usize) -> fs::Result<super::goals::QueueSave> {
    file.write_ulong(n as u32)?;
    Ok(super::goals::QueueSave::new(n))
}

pub(super) fn ignored(
    file: &mut impl SaveIo,
    n: usize,
    mut target: impl FnMut(usize) -> EeUnitsIgnoredTarget,
) -> fs::Result<()> {
    file.write_ulong(n as u32)?;
    for i in 0..n {
        file.write_long(target(i).tile_x)?;
        file.write_long(target(i).tile_y)?;
        file.write_long(target(i).from_x)?;
        file.write_long(target(i).from_y)?;
        file.write_ulong(target(i).unit_id)?;
        file.write_ulong(target(i).time)?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "dop_save_tests.rs"]
mod tests;

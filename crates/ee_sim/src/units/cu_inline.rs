//! Two of `EEComplexUnit`'s inline members over its Rust records (units round 10; ee/EEUnit.h): the outermost
//! carrier (the `previous_part` chain) and the velocity setter (`velocity`, `f21c` against the stats' `bc`). Both
//! read only record fields, so they are Rust's whole; the C++ members are one call each.

use crate::world::unit_fields::EeUnitsComplexUnitFields;

/// `SetVelocity(value)`: the velocity (written only when it changes) and `f21c`, at least the stats' `bc`
/// (the original's `max(value, bc)`: `value` unless `bc` is greater).
pub fn set_velocity(cx: &mut EeUnitsComplexUnitFields, bc: f32, value: f32) {
    if value != cx.velocity {
        cx.velocity = value;
    }
    cx.f21c = if value > bc { value } else { bc };
}

/// A stale predecessor invalidates the walk. Return the original unit, not the
/// last predecessor that happened to resolve before the broken link.
pub fn outermost_carrier<'a>(
    units: &'a crate::world::unit::Units,
    unit: &'a crate::world::Unit,
) -> &'a crate::world::Unit {
    let mut head = unit;
    while let Some(id) = head.complex.previous_part {
        let Some(previous) = units.get(id) else { return unit };
        head = previous;
    }
    head
}

/// Sample the velocity floor before taking the mutable unit borrow.
pub(crate) fn velocity_floor(world: &crate::World, id: crate::ids::UnitId) -> f32 {
    world.units().get(id).and_then(|u| world.upgrade(u.unit.stats)).map_or(0., |s| s.fields.bc)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_velocity_keeps_f21c_at_least_the_stats_minimum() {
        let mut cx = EeUnitsComplexUnitFields { velocity: 1.0, ..Default::default() };
        set_velocity(&mut cx, 2.0, 3.0);
        assert_eq!((cx.velocity, cx.f21c), (3.0, 3.0));
        set_velocity(&mut cx, 2.0, 0.5);
        assert_eq!((cx.velocity, cx.f21c), (0.5, 2.0));
        // a NaN value: `value > bc` is false, so f21c takes bc (as the C++ max macro)
        set_velocity(&mut cx, 2.0, f32::NAN);
        assert!(cx.velocity.is_nan());
        assert_eq!(cx.f21c, 2.0);
    }
}

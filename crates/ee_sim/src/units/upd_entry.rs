//! Entry points for class updates and action changes. Callers snapshot the unit
//! identity before entering either sequence. Only the update may defer a conversion.
/// The unit identity copied before dispatch. Updates and notes can re-enter the World.
#[derive(Clone, Copy)]
pub struct UpdateTarget {
    pub unit: u64,
    pub id: u32,
    /// The physical model frame before the first update operation.
    pub frame: u32,
}

impl UpdateTarget {
    pub(crate) fn from_unit(unit: &crate::world::Unit) -> Self {
        Self { unit: unit.as_handle(), id: unit.rts.mUnitID, frame: unit.physical_model.frame }
    }

    #[cfg(not(test))]
    pub(crate) fn of(unit: u64) -> Self {
        crate::units::rec::with_unit(unit, Self::from_unit).expect("a live unit")
    }
}

#[cfg(not(test))]
pub fn ee_units_class_update(kind: i32, class: u64, target: UpdateTarget) -> bool {
    use crate::units::{unit_queries::UnitQueries, update_steps::LiveUpdate};
    let UpdateTarget { unit, id, frame } = target;
    let mut run = LiveUpdate { queries: UnitQueries { unit, class }, conversion_due: false };
    let mut record = || crate::units::store::with_store(|s| crate::units::step::record_of(s, id, unit).copied());
    crate::units::update::update(kind, frame, &mut run, &mut record);
    run.conversion_due
}

/// Begin and end the USST scope even when a class has no action implementation.
fn action_scope<R>(
    target: UpdateTarget,
    begin: impl FnOnce(u32),
    action: impl FnOnce(u32, u64) -> R,
    end: impl FnOnce(),
) -> R {
    begin(target.id);
    let outcome = action(target.id, target.unit);
    end();
    outcome
}

#[cfg(not(test))]
pub fn ee_units_class_action_changed(kind: i32, class: u64, target: UpdateTarget) {
    action_scope(
        target,
        crate::units::notes::ee_units_note_action_begin,
        |id, unit| crate::units::actions::ee_units_action_changed(kind, id, unit, class),
        crate::units::notes::ee_units_note_action_end,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn target_retains_the_original_unit_id_and_pre_animation_frame() {
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.rts.mUnitID = 33;
        unit.physical_model.frame = u32::MAX;
        let target = UpdateTarget::from_unit(&unit);
        unit.rts.mUnitID = 88;
        unit.physical_model.frame = 7;
        assert_eq!(target.id, 33);
        assert_eq!(target.unit, unit.as_handle());
        assert_eq!(target.frame, u32::MAX);
    }
    #[test]
    fn action_changed_is_bracketed_by_its_notes() {
        let events = std::cell::RefCell::new(Vec::new());
        let target = UpdateTarget { unit: 32, id: 33, frame: 17 };
        let handled = action_scope(
            target,
            |id| events.borrow_mut().push(format!("begin {id}")),
            |id, unit| {
                events.borrow_mut().push(format!("action {id} {unit}"));
                false
            },
            || events.borrow_mut().push("end".to_owned()),
        );
        assert!(!handled);
        assert_eq!(events.into_inner(), ["begin 33", "action 33 32", "end"]);
    }
}

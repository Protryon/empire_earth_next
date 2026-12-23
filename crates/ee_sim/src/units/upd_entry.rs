//! Entry points for class updates and action changes. Callers snapshot the unit
//! identity before entering either sequence. Only the update may defer a conversion.

use super::rec::UnitRef;
/// The unit identity copied before dispatch. Updates and notes can re-enter the World.

#[derive(Clone, Copy)]
pub struct UpdateTarget {
    pub unit: UnitRef,
    pub id: u32,
    /// The physical model frame before the first update operation.
    pub frame: u32,
}

impl UpdateTarget {
    pub(crate) fn from_unit(unit: &crate::world::Unit) -> Self {
        Self { unit: unit.as_handle().into(), id: unit.rts.mUnitID, frame: unit.physical_model.frame }
    }
}

/// The action and its notes use the identity and session that selected the
/// class. Retain only a weak session identity across action callbacks.
#[cfg(not(test))]
pub(crate) struct ActionEntry {
    target: Option<UpdateTarget>,
    session: std::sync::Weak<crate::world::game_hooks::SharedWorld>,
    pub(crate) capture: bool,
}

#[cfg(not(test))]
impl ActionEntry {
    pub(super) fn read(source: &super::unit_queries::Target<'_>) -> Self {
        let shared = &source.world.shared;
        Self {
            target: source.unit().map(UpdateTarget::from_unit),
            session: std::sync::Arc::downgrade(shared),
            capture: shared.recording.active(),
        }
    }

    pub(crate) fn run(
        &self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        class: Option<crate::ids::UnitClassHandle>,
        sequence: crate::units::actions::ActionSequence,
        sim_world: &mut crate::World,
    ) {
        let target = self.target.expect("a live unit");
        let host = crate::units::unit_queries::ActionQueries {
            unit: crate::ids::UnitHandle::from_u64(target.unit.handle),
            class,
            owner,
        };
        let Some(session) = self.session.upgrade() else { return };
        let capture = self.capture;
        action_scope(
            target,
            sim_world,
            |id, world| {
                if capture {
                    world.unit_notes().action_begin(id);
                }
            },
            |_, world| sequence.run(host, owner, &session, capture, world),
            |world| {
                if capture {
                    world.unit_notes().action_end();
                }
            },
        );
    }
}

/// Keep both notes around the entire action, including any early return.
fn action_scope<R>(
    target: UpdateTarget,
    world: &mut crate::World,
    begin: impl FnOnce(u32, &crate::World),
    action: impl FnOnce(UpdateTarget, &mut crate::World) -> R,
    end: impl FnOnce(&crate::World),
) -> R {
    begin(target.id, world);
    let outcome = action(target, world);
    end(world);
    outcome
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn target_retains_the_original_unit_id_and_pre_animation_frame() {
        let mut unit = Box::new(crate::world::Unit::new(true));
        let handle = crate::world::unit::Units::new().name(&mut unit);
        unit.rts.mUnitID = 33;
        unit.physical_model.frame = u32::MAX;
        let target = UpdateTarget::from_unit(&unit);
        unit.rts.mUnitID = 88;
        unit.physical_model.frame = 7;
        assert_eq!(target.id, 33);
        assert_eq!(target.unit.handle, handle);
        assert_eq!(target.frame, u32::MAX);
    }
    #[test]
    fn action_changed_is_bracketed_by_its_notes() {
        let events = std::cell::RefCell::new(Vec::new());
        let target = UpdateTarget { unit: 32.into(), id: 33, frame: 17 };
        let handled = action_scope(
            target,
            &mut crate::World::new(),
            |id, _| events.borrow_mut().push(format!("begin {id}")),
            |UpdateTarget { id, unit, .. }, _| {
                events.borrow_mut().push(format!("action {id} {}", unit.handle));
                false
            },
            |_| events.borrow_mut().push("end".to_owned()),
        );
        assert!(!handled);
        assert_eq!(events.into_inner(), ["begin 33", "action 33 32", "end"]);
    }
}

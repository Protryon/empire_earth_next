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
}

#[cfg(not(test))]
impl UpdateTarget {
    pub(crate) fn action_changed(
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: u64,
        class: u64,
        sequence: crate::units::actions::ActionSequence,
    ) {
        let host = crate::units::unit_queries::ActionQueries { unit, class, owner };
        // Installed owners lend the stream for the entire action. A script
        // enters through a weak owner and needs to pin its initiating stream.
        let installed = owner.tick_session().map(|s| s.random.as_ref());
        let snapshot = |t: crate::units::unit_queries::Target<'_>| {
            (
                Self::from_unit(t.unit().expect("a live unit")),
                installed.is_none().then(|| t.world.shared.random.clone()),
                t.world.shared.recording.active().then(|| t.world.shared.recording.clone()),
            )
        };
        let (target, pinned, capture) = host.inspect_target(snapshot);
        let random = installed.or(pinned.as_deref()).expect("action stream");
        action_scope(
            target,
            |id| {
                if let Some(owner) = &capture {
                    owner.unit_notes().action_begin(id);
                }
            },
            |target| {
                sequence.run(host, owner, random, capture.as_deref(), target.id);
            },
            || {
                if let Some(owner) = &capture {
                    owner.unit_notes().action_end();
                }
            },
        );
    }
}

/// Keep both notes around the entire action, including any early return.
fn action_scope<R>(
    target: UpdateTarget,
    begin: impl FnOnce(u32),
    action: impl FnOnce(UpdateTarget) -> R,
    end: impl FnOnce(),
) -> R {
    begin(target.id);
    let outcome = action(target);
    end();
    outcome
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
            |UpdateTarget { id, unit, .. }| {
                events.borrow_mut().push(format!("action {id} {unit}"));
                false
            },
            || events.borrow_mut().push("end".to_owned()),
        );
        assert!(!handled);
        assert_eq!(events.into_inner(), ["begin 33", "action 33 32", "end"]);
    }
}

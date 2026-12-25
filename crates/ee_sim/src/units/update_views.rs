//! World-backed class operations and atomic edits to unit fields.

use crate::ids::UnitClassHandle;
use crate::units::actions::*;
use crate::units::notes::{StoreNote, UpdateNote};
use crate::units::rec::UnitRef;
use crate::world::unit_fields::TurnOrder;

use crate::world::view::UnitView;

/// `kUnitAINoHeading`: no initial contact heading
const NO_HEADING: f32 = -10000.0;

fn halt_unit(unit: &mut crate::world::unit::Unit, bc: f32, action: Option<u32>) {
    let cx = &mut unit.complex;
    if let Some(a) = action {
        cx.current_physics_action = a;
    }
    // (the setter's "when it differs" test keeps a -0.0)
    if cx.velocity != 0.0 {
        cx.velocity = 0.0;
    }
    cx.f21c = if 0.0 > bc { 0.0 } else { bc };
    cx.angular_velocity = ee_base::math::types::GeOrientation { yaw: 0.0, pitch: 0.0, roll: 0.0 };
}

impl crate::units::step::UnitStep<'_> {
    /// Resolve the unit's stats and stop the same generation before releasing
    /// the arena. Goal halts also set the current physics action.
    pub(super) fn halt_goal(self, action: u32) {
        let id = self.key.expect("a unit handle");
        let view = UnitView::from_world_id(self.world, id).expect("a unit handle");
        let bc = view.stats().map_or(0.0, |s| s.upgrade().fields.bc);
        let unit = self.world.units_mut().get_mut(id).expect("validated unit");
        halt_unit(unit, bc, Some(action));
    }
}

/// The values needed for a store are resolved before writing the capture note.
/// No game callbacks run while the destination or related parts are borrowed.
#[derive(Clone, Copy)]
pub(super) enum UnitStore {
    Halt(f32),
    Gate(f32),
    PartsRotting(i32),
    HealDelay(f32),
    Ammunition(u32),
    LastHitPoints,
    ConversionStart(u32),
    FlightTime(i32),
    PhysicsOrder(TurnOrder),
    GrazeTime(u32),
    WorkTimer(i32),
    PhysicsAction(u32),
    SearchTimer(i32),
    NextTrigger(u32),
    Pause,
    ClearHeading,
    Rotting(i32),
    ClearArrived,
    ResourceAmount(i32),
    ProductionTime(i32),
    ClearShiftQueued,
    ExitingUnit(i32),
    ClearF220,
    Commandable(bool),
}

/// USST event emitted immediately before the corresponding unit store.
pub(super) struct UpdateTrace {
    pub code: UpdateNote,
    pub value: i64,
}

impl UnitStore {
    pub(super) fn commit_update(self, world: &mut crate::World, unit: impl Into<UnitRef>, trace: UpdateTrace) {
        let note = world.shared.recording.active().then_some(StoreNote::Update(trace.code, trace.value, 0));
        PendingStore::Ready(self).commit_in(world, unit.into(), None, note);
    }

    pub(super) fn apply_in(self, world: &mut crate::World, unit: impl Into<UnitRef>) -> bool {
        let Some(id) = unit.into().id_in(world.units()) else { return false };
        let Some(entry) = world.units_mut().get_mut(id) else { return false };
        if !entry.rts.object_kind.is_complex() {
            return false;
        }
        let c = &mut entry.complex;
        match self {
            Self::Halt(bc) => halt_unit(entry, bc, None),
            Self::Gate(fraction) => {
                use super::update::GatePart;
                let units = world.units_mut();
                let mut tail = id;
                while let Some(next) = units.get(tail).and_then(|u| u.complex.next_part) {
                    if units.get(next).is_none() {
                        break;
                    }
                    tail = next;
                }
                let carrier = units.get(tail).and_then(|u| u.complex.previous_part);
                super::update::open_gate(fraction, |part, value| {
                    let target = match part {
                        GatePart::Gate => Some(id),
                        GatePart::Carrier => carrier,
                        GatePart::Linked => Some(tail),
                    };
                    if let Some(unit) = target.and_then(|id| units.get_mut(id)) {
                        if unit.complex.open_fraction != value {
                            unit.complex.open_fraction = value;
                        }
                    }
                });
            }
            Self::PartsRotting(time) => {
                let mut next = c.next_part;
                while let Some(part) = next.and_then(|id| world.units_mut().get_mut(id)) {
                    part.complex.rotting_away_time = time;
                    next = part.complex.next_part;
                }
            }
            Self::HealDelay(delay) => {
                if c.heal_search_timer != delay {
                    c.heal_search_timer = delay;
                }
            }
            Self::Ammunition(v) => c.ammunition = v,
            Self::LastHitPoints => c.last_hit_points = entry.unit.hit_points,
            Self::ConversionStart(v) => c.conversion_start_time = v,
            Self::FlightTime(v) => c.flight_time = v,
            Self::PhysicsOrder(v) => c.current_physics_order = v,
            Self::GrazeTime(v) => c.graze_time = v,
            Self::WorkTimer(v) => c.work_timer = v,
            Self::PhysicsAction(v) => c.current_physics_action = v,
            Self::SearchTimer(v) => c.target_search_timer = v,
            Self::NextTrigger(v) => c.next_trigger_time = v,
            Self::Pause => c.is_animation_paused = true,
            Self::ClearHeading => c.initial_contact_heading = NO_HEADING,
            Self::Rotting(v) => c.rotting_away_time = v,
            Self::ClearArrived => c.has_arrived = false,
            Self::ResourceAmount(v) => entry.unit.resource_amount = v,
            Self::ProductionTime(v) => c.production_time = v,
            Self::ClearShiftQueued => c.has_shift_queued_build = false,
            Self::ExitingUnit(v) => c.exiting_unit_id = v,
            Self::ClearF220 => {
                if c.f220 != 0.0 {
                    c.f220 = 0.0;
                }
            }
            Self::Commandable(v) => c.is_commandable = v,
        }
        true
    }
}

/// Operations that read the dispatching class or live stats resolve their
/// arguments under the same borrow as the store.
pub(super) enum PendingStore {
    Ready(UnitStore),
    HealDelay,
    Ammunition,
    FlightTime,
    ConversionStart,
    Halt,
}

impl PendingStore {
    /// An action can make several consecutive writes. Resolve each store against the
    /// previous one's result and issue its note immediately before changing the unit.
    pub(super) fn commit_action(
        self,
        step: &mut super::step::UnitStep<'_>,
        class: Option<UnitClassHandle>,
        (op, a, b): (ActionNote, i64, i64),
    ) {
        self.commit_in(step.world, step.unit(), class, step.capture.then_some(StoreNote::Action(op, a, b)));
    }

    #[cfg(test)]
    fn commit(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: crate::ids::UnitHandle,
        class_handle: Option<UnitClassHandle>,
        (op, a, b): (ActionNote, i64, i64),
    ) {
        owner.update(|world| {
            self.commit_action(&mut super::step::UnitStep::for_tick(world, unit), class_handle, (op, a, b))
        });
    }

    fn commit_in(
        self,
        world: &mut crate::World,
        unit: UnitRef,
        class: Option<UnitClassHandle>,
        note: Option<StoreNote>,
    ) {
        let edit = self.resolve(world, unit, class);
        // An attempted store was recorded even if an earlier callback removed
        // its unit or class. Avoid reacquiring World just for that fallback.
        match note {
            Some(StoreNote::Update(op, a, b)) => world.unit_notes().update(op, a, b),
            Some(StoreNote::Action(op, a, b)) => world.unit_notes().action(op, a, b),
            None => {}
        }
        if let Some(edit) = edit {
            edit.apply_in(world, unit);
        }
    }

    fn resolve(self, world: &crate::World, unit: UnitRef, class: Option<UnitClassHandle>) -> Option<UnitStore> {
        let host = || crate::world::ClassView::from_world_handle(world, class);
        let stats = || {
            let u = UnitView::from_world_id(world, unit.id_in(world.units())?)?;
            if !u.is_complex() {
                return None;
            }
            u.stats()
        };
        Some(match self {
            Self::Ready(edit) => edit,
            Self::HealDelay => UnitStore::HealDelay(host()?.unit_class().fields.heal_delay),
            Self::Ammunition => UnitStore::Ammunition(host()?.unit_class().fields.ammunition as u32),
            Self::FlightTime => UnitStore::FlightTime(stats()?.upgrade().fields.flight_time),
            Self::ConversionStart => UnitStore::ConversionStart(world.game_time_ms()),
            Self::Halt => UnitStore::Halt(stats().map_or(0.0, |s| s.upgrade().fields.bc)),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn goal_halt_sets_action_and_preserves_negative_zero_without_stats() {
        let mut world = crate::World::new();
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
        unit.complex.velocity = -0.0;
        unit.complex.angular_velocity.yaw = 1.0;
        unit.complex.f21c = 2.0;
        let (id, handle) = world.units_mut().insert(unit, true);
        crate::units::step::UnitStep::new(&mut world, handle, false).halt_goal(u32::MAX);
        let cx = &world.units().get(id).unwrap().complex;
        assert_eq!(cx.current_physics_action, u32::MAX);
        assert_eq!(cx.velocity.to_bits(), (-0.0_f32).to_bits());
        assert_eq!(cx.angular_velocity.yaw, 0.0);
        assert_eq!(cx.f21c, 0.0);
    }

    #[test]
    fn plain_stores_preserve_action_and_update_digests() {
        use crate::world::unit::Unit;
        let mut world = crate::World::new();
        let mut target = Box::new(Unit::new(true));
        target.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
        target.unit.hit_points = 37;
        target.complex.f220 = -0.0;
        let (id, handle) = world.units_mut().insert(target, true);
        let (_, plain) = world.units_mut().insert(Box::new(Unit::new(false)), false);

        let mut expected = crate::units::notes::Notes::default();
        expected.action_begin(47);
        world.unit_notes().action_begin(47);
        for (edit, note) in [
            (UnitStore::LastHitPoints, StoreNote::Update(UpdateNote::LastHitPoints, 0, 1)),
            (UnitStore::WorkTimer(-3), StoreNote::Action(ActionNote::SetWorkTimer, -3, 0)),
            (UnitStore::WorkTimer(77), StoreNote::Update(UpdateNote::SetWorkTimer, 77, 8)),
            (UnitStore::ClearF220, StoreNote::Action(ActionNote::ClearF220, 5, -1)),
        ] {
            assert!(!edit.apply_in(&mut world, plain));
            PendingStore::Ready(edit).commit_in(&mut world, handle.into(), None, Some(note));
        }
        expected.update(UpdateNote::LastHitPoints, 0, 1);
        expected.action(ActionNote::SetWorkTimer, -3, 0);
        expected.update(UpdateNote::SetWorkTimer, 77, 8);
        expected.action(ActionNote::ClearF220, 5, -1);
        let target = &world.units().get(id).unwrap().complex;
        assert_eq!(target.last_hit_points, 37);
        assert_eq!(target.work_timer, 77);
        assert!(target.f220.is_sign_negative());
        world.units_mut().remove(id);
        assert!(!UnitStore::LastHitPoints.apply_in(&mut world, handle));
        PendingStore::Ready(UnitStore::LastHitPoints).commit_in(
            &mut world,
            handle.into(),
            None,
            Some(StoreNote::Update(UpdateNote::LastHitPoints, 0, 1)),
        );
        expected.update(UpdateNote::LastHitPoints, 0, 1);
        PendingStore::HealDelay.commit_in(
            &mut world,
            handle.into(),
            None,
            Some(StoreNote::Action(ActionNote::ResetHealSearch, 0, 0)),
        );
        expected.action(ActionNote::ResetHealSearch, 0, 0);
        let mut actual = world.unit_notes();
        actual.action_end();
        actual.update_commit(47);
        expected.action_end();
        expected.update_commit(47);
        assert_eq!(actual.commit(11), expected.commit(11));
    }

    #[test]
    fn linked_stores_use_the_host_class_and_only_visit_following_parts() {
        let mut world = crate::World::new();
        let mut class = crate::world::UnitClass::new();
        class.fields.ammunition = -1;
        class.fields.heal_delay = 0.0;
        let class = world.unit_classes_mut().insert(crate::ids::ClassId::new(7), class);
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
        unit.complex.heal_search_timer = -0.0;
        unit.complex.rotting_away_time = 11;
        let (root, handle) = world.units_mut().insert(unit, true);
        let (first, _) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
        let (last, _) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
        world.units_mut().get_mut(root).unwrap().complex.next_part = Some(first);
        world.units_mut().get_mut(first).unwrap().complex.next_part = Some(last);
        assert!(PendingStore::Ammunition.resolve(&world, handle.into(), None).is_none());
        assert!(PendingStore::FlightTime.resolve(&world, handle.into(), Some(class)).is_none());
        let parts = UnitStore::PartsRotting(-42);
        for pending in [PendingStore::HealDelay, PendingStore::Ammunition, PendingStore::Ready(parts)] {
            let edit = pending.resolve(&world, handle.into(), Some(class)).unwrap();
            assert!(edit.apply_in(&mut world, handle));
        }
        let cx = &world.units().get(root).unwrap().complex;
        assert_eq!(cx.ammunition, u32::MAX);
        assert!(cx.heal_search_timer.is_sign_negative());
        assert_eq!(cx.rotting_away_time, 11);
        for part in [first, last] {
            assert_eq!(world.units().get(part).unwrap().complex.rotting_away_time, -42);
        }
    }

    #[test]
    fn gate_updates_revalidate_generations_and_preserve_signed_zero() {
        let mut world = crate::World::new();
        let mut root = Box::new(crate::world::Unit::new(true));
        root.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
        root.complex.open_fraction = -0.0;
        let (root, handle) = world.units_mut().insert(root, true);
        let mut part = || world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true).0;
        let (skipped, carrier, last, stale) = (part(), part(), part(), part());
        for (prev, next) in [(root, skipped), (skipped, carrier), (carrier, last), (last, stale)] {
            world.units_mut().get_mut(prev).unwrap().complex.next_part = Some(next);
            world.units_mut().get_mut(next).unwrap().complex.previous_part = Some(prev);
        }
        world.units_mut().remove(stale);
        let replacement = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true).0;
        assert!(UnitStore::Gate(0.0).apply_in(&mut world, handle));
        assert!(world.units().get(root).unwrap().complex.open_fraction.is_sign_negative());
        assert!(UnitStore::Gate(0.5).apply_in(&mut world, handle));
        for id in [root, carrier, last] {
            assert_eq!(world.units().get(id).unwrap().complex.open_fraction, 0.5);
        }
        for id in [skipped, replacement] {
            assert_eq!(world.units().get(id).unwrap().complex.open_fraction, 0.0);
        }
    }

    #[test]
    fn update_store_rechecks_the_tick_owners_unit_after_callbacks() {
        struct Owner(std::sync::Mutex<crate::World>);
        impl crate::world::game_hooks::GameWorld for Owner {
            fn read(&self, _: &'static std::panic::Location<'static>, f: &mut dyn FnMut(&crate::World)) {
                f(&self.0.try_lock().unwrap());
            }
            fn write(&self, _: &'static std::panic::Location<'static>, f: &mut dyn FnMut(&mut crate::World)) {
                f(&mut self.0.try_lock().unwrap());
            }
        }
        let mut world = crate::World::new();
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
        unit.unit.hit_points = 17;
        let (id, handle) = world.units_mut().insert(unit, true);
        let owner = Owner(std::sync::Mutex::new(world));
        UnitStore::LastHitPoints.commit_update(
            &mut owner.0.try_lock().unwrap(),
            handle,
            UpdateTrace { code: UpdateNote::LastHitPoints, value: 0 },
        );
        {
            let mut w = owner.0.try_lock().unwrap();
            let unit = w.units_mut().get_mut(id).unwrap();
            assert_eq!(unit.complex.last_hit_points, 17);
            unit.unit.hit_points = 29;
        }
        UnitStore::LastHitPoints.commit_update(
            &mut owner.0.try_lock().unwrap(),
            handle,
            UpdateTrace { code: UpdateNote::LastHitPoints, value: 0 },
        );
        PendingStore::Ready(UnitStore::PhysicsOrder(TurnOrder::Ahead)).commit(
            &owner,
            handle,
            None,
            (ActionNote::SetPhysicsOrder, 5, 0),
        );
        assert_eq!(
            owner.0.try_lock().unwrap().units().get(id).unwrap().complex.current_physics_order,
            TurnOrder::Ahead
        );
        assert_eq!(owner.0.try_lock().unwrap().units().get(id).unwrap().complex.last_hit_points, 29);
    }

    #[test]
    fn graze_time_preserves_unsigned_time_and_ignores_missing_units() {
        let mut world = crate::World::new();
        assert!(!UnitStore::GrazeTime(100).apply_in(&mut world, None::<crate::ids::UnitHandle>));
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
        let (id, handle) = world.units_mut().insert(unit, true);
        assert!(UnitStore::GrazeTime(u32::MAX).apply_in(&mut world, handle));
        assert_eq!(world.units().get(id).unwrap().complex.graze_time, u32::MAX);
    }

    #[test]
    fn independent_owners_with_matching_ids_isolate_stores_notes_and_reentry() {
        use crate::ids::{ClassId, SavedUnitId};
        use crate::world::game_hooks::GameWorld;

        struct Owner(std::sync::Mutex<crate::World>);
        impl Owner {
            fn lock(&self) -> std::sync::MutexGuard<'_, crate::World> {
                match self.0.try_lock() {
                    Ok(guard) => guard,
                    Err(std::sync::TryLockError::Poisoned(poisoned)) => poisoned.into_inner(),
                    Err(std::sync::TryLockError::WouldBlock) => panic!("reentrant borrow of World"),
                }
            }
        }
        impl GameWorld for Owner {
            fn read(&self, _: &'static std::panic::Location<'static>, f: &mut dyn FnMut(&crate::World)) {
                f(&self.lock());
            }
            fn write(&self, _: &'static std::panic::Location<'static>, f: &mut dyn FnMut(&mut crate::World)) {
                f(&mut self.lock());
            }
        }

        let setup = |ammunition: i32, heal_delay: f32, hp: i32| {
            let mut world = crate::World::new();
            world.skip_handles(ammunition as u32);
            let class_slot = ClassId::new(7);
            let mut class = crate::world::UnitClass::new();
            class.fields.ammunition = ammunition;
            class.fields.heal_delay = heal_delay;
            let class_handle = world.unit_classes_mut().insert(class_slot, class);

            let mut unit = Box::new(crate::world::Unit::new(true));
            unit.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
            unit.rts.unit_id = 77;
            unit.unit.unit_class = Some(class_slot);
            unit.unit.hit_points = hp;
            let (id, handle) = world.units_mut().insert(unit, true);
            world.units_mut().register_saved_id(SavedUnitId::new(77), id);
            world.unit_ids.register(77, Some(handle));
            world.shared.recording.attach(std::io::sink(), &[]).unwrap();
            (Owner(std::sync::Mutex::new(world)), id, handle, class_handle)
        };

        let (first, id_a, handle_a, class_a) = setup(12, 3.5, 40);
        let (second, id_b, handle_b, class_b) = setup(99, 8.25, 85);
        assert_eq!(id_a, id_b);
        let owner_a: &dyn GameWorld = &first;
        let owner_b: &dyn GameWorld = &second;

        owner_a.inspect(|world| world.unit_notes().action_begin(77));
        owner_b.inspect(|world| world.unit_notes().action_begin(77));

        // Interleave commits across both owners, including cross-world commits while borrowing `first`.
        owner_a.inspect(|w_a| {
            assert_eq!(w_a.units().get(id_a).unwrap().unit.hit_points, 40);
            PendingStore::Ammunition.commit(owner_b, handle_b, Some(class_b), (ActionNote::SetAmmunition, 0, 0));
            owner_b.update(|world| {
                UnitStore::LastHitPoints.commit_update(
                    world,
                    handle_b,
                    UpdateTrace { code: UpdateNote::LastHitPoints, value: 0 },
                )
            });
        });

        // Re-entering the same owner while borrowed is rejected and releases cleanly afterwards.
        let nested = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            owner_a.inspect(|_| {
                PendingStore::HealDelay.commit(owner_a, handle_a, Some(class_a), (ActionNote::ResetHealSearch, 0, 0));
            });
        }));
        assert!(nested.is_err());

        PendingStore::Ammunition.commit(owner_a, handle_a, Some(class_a), (ActionNote::SetAmmunition, 0, 0));
        PendingStore::HealDelay.commit(owner_a, handle_a, Some(class_a), (ActionNote::ResetHealSearch, 0, 0));
        PendingStore::Ready(UnitStore::WorkTimer(61)).commit(
            owner_a,
            handle_a,
            Some(class_a),
            (ActionNote::SetWorkTimer, 61, 0),
        );

        // Retire `first`'s unit in a callback; a follow-up store still records its note on `first` only
        // and leaves `second`'s live unit with the same generational UnitId untouched.
        owner_a.update(|w| {
            w.units_mut().remove(id_a);
        });
        PendingStore::Ready(UnitStore::WorkTimer(19)).commit(
            owner_a,
            handle_a,
            Some(class_a),
            (ActionNote::SetWorkTimer, 19, 0),
        );
        // Cross-applying `first`'s stale handle to `second` never matches `second`'s arena entry.
        PendingStore::Ready(UnitStore::PhysicsOrder(TurnOrder::Ahead)).commit(
            owner_b,
            handle_a,
            Some(class_b),
            (ActionNote::SetPhysicsOrder, 5, 0),
        );

        owner_a.inspect(|w_a| assert!(w_a.units().get(id_a).is_none()));
        owner_b.inspect(|w_b| {
            let cx = &w_b.units().get(id_b).unwrap().complex;
            assert_eq!(cx.ammunition, 99);
            assert_eq!(cx.last_hit_points, 85);
            assert_eq!(cx.heal_search_timer, 0.0);
            assert_eq!(cx.work_timer, 0);
            assert_eq!(cx.current_physics_order, TurnOrder::Left);
        });

        let mut expected_a = crate::units::notes::Notes::default();
        expected_a.action_begin(77);
        expected_a.action(ActionNote::SetAmmunition, 0, 0);
        expected_a.action(ActionNote::ResetHealSearch, 0, 0);
        expected_a.action(ActionNote::SetWorkTimer, 61, 0);
        expected_a.action(ActionNote::SetWorkTimer, 19, 0);
        expected_a.action_end();
        expected_a.update_commit(77);

        let mut expected_b = crate::units::notes::Notes::default();
        expected_b.action_begin(77);
        expected_b.action(ActionNote::SetAmmunition, 0, 0);
        expected_b.update(UpdateNote::LastHitPoints, 0, 0);
        expected_b.action(ActionNote::SetPhysicsOrder, 5, 0);
        expected_b.action_end();
        expected_b.update_commit(77);

        let digest_a = owner_a.inspect(|world| {
            let mut notes = world.unit_notes();
            notes.action_end();
            notes.update_commit(77);
            notes.commit(5)
        });
        let digest_b = owner_b.inspect(|world| {
            let mut notes = world.unit_notes();
            notes.action_end();
            notes.update_commit(77);
            notes.commit(5)
        });
        assert_eq!(digest_a, expected_a.commit(5));
        assert_eq!(digest_b, expected_b.commit(5));
        assert_ne!(digest_a, digest_b);
    }

    #[test]
    fn two_owners_commit_stats_and_ready_stores_without_cross_world_bleed() {
        use crate::ids::ClassId;
        use crate::world::game_hooks::GameWorld;

        struct StandaloneOwner(std::sync::Mutex<crate::World>);
        impl GameWorld for StandaloneOwner {
            fn read(&self, _: &'static std::panic::Location<'static>, f: &mut dyn FnMut(&crate::World)) {
                f(&self.0.try_lock().expect("non-reentrant World read"));
            }
            fn write(&self, _: &'static std::panic::Location<'static>, f: &mut dyn FnMut(&mut crate::World)) {
                f(&mut self.0.try_lock().expect("non-reentrant World write"));
            }
        }

        let build = |(flight_time, halt_bc): (i32, f32), (ammo, velocity): (i32, f32)| {
            let mut world = crate::World::new();
            let class_slot = ClassId::new(3);
            let mut class = crate::world::UnitClass::new();
            class.fields.ammunition = ammo;
            let class_handle = world.unit_classes_mut().insert(class_slot, class);

            let mut stats = crate::world::UnitClassUpgrade::new(Some(class_slot));
            stats.fields.flight_time = flight_time;
            stats.fields.bc = halt_bc;
            let stats_handle = Some(world.register_upgrade(stats));

            let mut unit = Box::new(crate::world::Unit::new(true));
            unit.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
            unit.rts.unit_id = 101;
            unit.unit.unit_class = Some(class_slot);
            unit.unit.stats = stats_handle;
            unit.complex.velocity = velocity;
            unit.complex.angular_velocity.yaw = 2.5;
            unit.complex.is_commandable = true;
            let (id, handle) = world.units_mut().insert(unit, true);
            world.shared.recording.attach(std::io::sink(), &[]).unwrap();
            (StandaloneOwner(std::sync::Mutex::new(world)), id, handle, class_handle)
        };

        let (first, id_a, handle_a, class_a) = build((120, 4.5), (15, 7.0));
        let (second, id_b, handle_b, class_b) = build((340, 9.25), (42, 13.0));
        assert_eq!(id_a, id_b);
        let owner_a: &dyn GameWorld = &first;
        let owner_b: &dyn GameWorld = &second;

        owner_a.inspect(|world| world.unit_notes().action_begin(101));
        owner_b.inspect(|world| world.unit_notes().action_begin(101));

        // One action phase can resolve several consecutive writes without
        // releasing its owner's borrow between capture notes.
        owner_a.update(|world| {
            let mut step = crate::units::step::UnitStep::for_tick(world, handle_a);
            for (edit, code, value) in [
                (PendingStore::FlightTime, ActionNote::SetFlightTimeStats, 0),
                (PendingStore::Halt, ActionNote::Stop, 0),
                (PendingStore::ConversionStart, ActionNote::SetConversionStart, 500),
                (PendingStore::Ready(UnitStore::Commandable(false)), ActionNote::SetCommandable, 0),
            ] {
                edit.commit_action(&mut step, Some(class_a), (code, value, 0));
            }
        });

        owner_a.inspect(|w_a| {
            let cx = &w_a.units().get(id_a).unwrap().complex;
            assert_eq!(cx.flight_time, 120);
            assert_eq!(cx.velocity, 0.0);
            assert_eq!(cx.angular_velocity.yaw, 0.0);
            assert_eq!(cx.f21c, 4.5);
            assert!(!cx.is_commandable);
        });
        owner_b.inspect(|w_b| {
            let cx = &w_b.units().get(id_b).unwrap().complex;
            assert_eq!(cx.flight_time, 0);
            assert_eq!(cx.velocity, 13.0);
            assert_eq!(cx.angular_velocity.yaw, 2.5);
            assert_eq!(cx.f21c, 0.0);
            assert!(cx.is_commandable);
        });

        // Now commit distinct stores to owner_b and verify owner_a stays untouched.
        PendingStore::FlightTime.commit(owner_b, handle_b, Some(class_b), (ActionNote::SetFlightTimeStats, 0, 0));
        PendingStore::Ammunition.commit(owner_b, handle_b, Some(class_b), (ActionNote::SetAmmunition, 0, 0));

        owner_a.inspect(|w_a| {
            let cx = &w_a.units().get(id_a).unwrap().complex;
            assert_eq!(cx.flight_time, 120);
            assert_eq!(cx.ammunition, 0);
        });
        owner_b.inspect(|w_b| {
            let cx = &w_b.units().get(id_b).unwrap().complex;
            assert_eq!(cx.flight_time, 340);
            assert_eq!(cx.ammunition, 42);
            assert_eq!(cx.velocity, 13.0);
        });

        let mut expected_a = crate::units::notes::Notes::default();
        expected_a.action_begin(101);
        expected_a.action(ActionNote::SetFlightTimeStats, 0, 0);
        expected_a.action(ActionNote::Stop, 0, 0);
        expected_a.action(ActionNote::SetConversionStart, 500, 0);
        expected_a.action(ActionNote::SetCommandable, 0, 0);
        expected_a.action_end();
        expected_a.update_commit(101);

        let mut expected_b = crate::units::notes::Notes::default();
        expected_b.action_begin(101);
        expected_b.action(ActionNote::SetFlightTimeStats, 0, 0);
        expected_b.action(ActionNote::SetAmmunition, 0, 0);
        expected_b.action_end();
        expected_b.update_commit(101);

        let digest_a = owner_a.inspect(|world| {
            let mut notes = world.unit_notes();
            notes.action_end();
            notes.update_commit(101);
            notes.commit(3)
        });
        let digest_b = owner_b.inspect(|world| {
            let mut notes = world.unit_notes();
            notes.action_end();
            notes.update_commit(101);
            notes.commit(3)
        });
        assert_eq!(digest_a, expected_a.commit(3));
        assert_eq!(digest_b, expected_b.commit(3));
        assert_ne!(digest_a, digest_b);
    }
}

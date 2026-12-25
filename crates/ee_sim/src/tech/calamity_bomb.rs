//! Logic bomb gameplay. The target is a part, and its current complex unit
//! receives the disable flag, halt or gate action.

use super::calamity_orders::RetiringEffect;
#[cfg(test)]
use crate::ids::ClassId;
use crate::ids::UnitHandle;
use crate::unit_ids::EEUnitCategory;
use crate::units::player_units::wonders;
use crate::units::rec::{self, UnitKey};
use crate::units::step::UnitStep;
#[cfg(not(test))]
use crate::units::{
    cu_body::{self, game::Game},
    cu_misc, uck_kinds,
};
use crate::world::game_hooks::GameWorld;
use ee_data::known::calamity;

pub(super) fn protected(world: &crate::World, target: Option<UnitHandle>) -> bool {
    UnitKey::ComplexOf(target).resolve(world).is_some_and(|(_, unit)| unit.complex.is_in_a_spell())
}

pub(super) fn dead(world: &crate::World, target: Option<UnitHandle>) -> bool {
    UnitKey::ComplexOf(target).resolve(world).is_some_and(|(_, unit)| unit.unit.hit_points <= 0)
}

/// Only the initial disable requires a living unit. Even if the flag was
/// already set, the caller must still perform the wonder and action work.
#[derive(Clone, Copy)]
pub(super) struct Head {
    key: crate::ids::UnitId,
    unit: UnitHandle,
}
pub(super) enum Disable {
    Begin,
    Remove(Head),
    Resume(Head, wonders::Pending),
    Open(Head),
}
pub(super) enum Callback {
    Disabled(Head, (Option<UnitHandle>, i64)),
    Wonder(Head, wonders::Pause),
    Action(Head, bool),
}
impl Disable {
    pub(super) fn advance(self, world: &mut crate::World, target: Option<UnitHandle>) -> Option<Callback> {
        let (head, pending) = match self {
            Disable::Begin => {
                let (key, complex) = UnitKey::ComplexOf(target).resolve(world)?;
                if complex.unit.hit_points <= 0 {
                    return None;
                }
                let head = Head { key, unit: complex.key()? };
                if let Some(change) = UnitStep::retained(world, key).disable(Some(calamity::LOGIC_BOMB)) {
                    return Some(Callback::Disabled(head, change));
                }
                (head, wonders::Pending::disabled(world, head.unit))
            }
            Disable::Remove(head) => (head, wonders::Pending::disabled(world, head.unit)),
            Disable::Resume(head, pending) => (head, Some(pending)),
            Disable::Open(head) => {
                // The gate action can relink both moving sections.
                world.units_mut().get_mut(head.key)?.complex.open_fraction = 1.;
                let [carrier, _, _, _, last] = crate::units::uc_rest::gate_parts(world, Some(head.unit));
                for handle in [carrier, last] {
                    if let Some(part) = rec::unit_mut_in(world, handle) {
                        part.complex.open_fraction = 1.;
                    }
                }
                return None;
            }
        };
        if let Some(call) = pending.and_then(|p| p.advance(world)) {
            return Some(Callback::Wonder(head, call));
        }
        // Resolve the original target's class after the last power callback.
        let part = rec::unit_in(world, target)?;
        let gate = part
            .unit
            .unit_class
            .and_then(|id| world.class(id))
            .is_some_and(|class| class.fields.category == EEUnitCategory::kUnitCategoryGate);
        Some(Callback::Action(head, gate))
    }
}
impl Callback {
    pub(super) fn resume(self, owner: &dyn GameWorld, sim_world: &mut crate::World) -> Option<Disable> {
        Some(match self {
            Callback::Disabled(head, change) => {
                #[cfg(not(test))]
                cu_misc::finish_disabled(&mut Game::for_owner(owner), change, Some(calamity::LOGIC_BOMB), sim_world);
                #[cfg(test)]
                let _ = change;
                Disable::Remove(head)
            }
            Callback::Wonder(head, call) => Disable::Resume(head, call.resume(owner, sim_world)),
            Callback::Action(head, gate) => {
                if !gate {
                    #[cfg(not(test))]
                    cu_misc::halt(&mut Game::for_owner(owner), Some(head.unit), sim_world);
                    return None;
                }
                #[cfg(not(test))]
                {
                    cu_body::start_action(
                        &mut Game::for_owner(owner),
                        Some(head.unit),
                        crate::unit_ids::EEUnitActionID::kActionOpen,
                        sim_world,
                    );
                    uck_kinds::game::current_action(owner, Some(head.unit), false, sim_world);
                }
                Disable::Open(head)
            }
        })
    }
}

pub(super) enum Restore {
    Enable,
    Wonder,
    Resume(wonders::Pending),
}
pub(super) enum RestorePause {
    Action(Option<crate::ids::UnitClassHandle>, Option<UnitHandle>),
    Wonder(wonders::Pause),
}
impl Restore {
    pub(super) fn advance(self, world: &mut crate::World, target: UnitHandle) -> Option<RestorePause> {
        let pending = match self {
            Restore::Enable => {
                let key = rec::unit_in(world, target)?.unit.complex_unit?;
                world.units().get(key)?;
                UnitStep::retained(world, key).enable();
                let part = rec::unit_in(world, target)?;
                let class = rec::unit_class_handle_in(world, target);
                let unit = part.unit.complex_unit.and_then(|id| world.units().key_of(id));
                return Some(RestorePause::Action(class, unit));
            }
            Restore::Wonder => wonders::Pending::restored(world, target)?,
            Restore::Resume(pending) => pending,
        };
        pending.advance(world).map(RestorePause::Wonder)
    }
}

impl RestorePause {
    pub(super) fn resume(self, owner: &dyn GameWorld, sim_world: &mut crate::World) -> Restore {
        match self {
            Self::Action(class, unit) => {
                #[cfg(test)]
                owner.observe_phase(sim_world);
                #[cfg(not(test))]
                uck_kinds::game::action_changed_in(owner, class, unit, sim_world);
                #[cfg(test)]
                let _ = (owner, class, unit);
                Restore::Wonder
            }
            Self::Wonder(call) => Restore::Resume(call.resume(owner, sim_world)),
        }
    }
}

pub(super) fn restore(
    owner: &dyn GameWorld,
    target: UnitHandle,
    end: RetiringEffect,
    recording: &crate::app::capture::Recording,
    sim_world: &mut crate::World,
) {
    end.finish_after(owner, || recording.active(), Some((target, Restore::Enable)), sim_world);
}

#[cfg(test)]
mod tests {
    use super::super::calamity_orders::EffectEnd;
    use super::*;
    use crate::game_ids::EECalamityEnum as Calamity;
    use crate::ids::CalamityClassHandle;
    use crate::ids::TechnologyId;
    use crate::tech_tree_ids::EETechKind;
    use crate::world::{game_hooks::TestOwner, Unit, UnitClass};

    fn disable(owner: &dyn GameWorld, target: u64, sim_world: &mut crate::World) {
        let mut action = Disable::Begin;
        while let Some(callback) = {
            let world = &mut *sim_world;
            action.advance(world, UnitHandle::from_u64(target))
        } {
            let Some(next) = callback.resume(owner, sim_world) else {
                return;
            };
            action = next;
        }
    }

    #[test]
    fn gate_uses_the_target_class_and_opens_only_the_head_carrier_and_tail() {
        let mut world = crate::World::new();
        let id = crate::ids::ClassId::new(3);
        let mut gate = UnitClass::new();
        gate.fields.category = EEUnitCategory::kUnitCategoryGate;
        world.unit_classes_mut().insert(id, gate);
        let pieces = [(); 5].map(|_| world.units_mut().insert(Box::new(Unit::new(true)), false).0);
        for (a, b) in pieces.into_iter().zip(pieces.into_iter().skip(1)) {
            world.units_mut().get_mut(a).unwrap().complex.next_part = Some(b);
            world.units_mut().get_mut(b).unwrap().complex.previous_part = Some(a);
        }
        let head = pieces[0];
        world.units_mut().get_mut(head).unwrap().unit.hit_points = 1;
        let mut part = Box::new(Unit::new(false));
        part.unit.unit_class = Some(id);
        part.unit.complex_unit = Some(head);
        let (_, target) = world.units_mut().insert(part, false);
        let owner: &dyn GameWorld = &TestOwner(std::sync::Mutex::new(world));
        assert!(!owner.inspect(|w| dead(w, Some(target))));
        owner.update(|sim_world| disable(owner, target.raw_u64(), sim_world));
        assert!(owner.inspect(|world| protected(world, Some(target))));
        let fractions = owner.inspect(|w| pieces.map(|id| w.units().get(id).unwrap().complex.open_fraction));
        assert_eq!(fractions, [1., 0., 0., 1., 1.]);
        owner.update(|w| w.units_mut().get_mut(head).unwrap().unit.hit_points = 0);
        assert!(owner.inspect(|w| dead(w, Some(target))));
        owner.update(|sim_world| {
            restore(owner, target, EffectEnd::Visual(0).retire(None), &Default::default(), sim_world)
        });
        assert!(!owner.inspect(|world| protected(world, Some(target))));
        owner.update(|sim_world| disable(owner, target.raw_u64(), sim_world));
        assert!(!owner.inspect(|world| protected(world, Some(target))));
    }

    #[test]
    fn restoration_registers_the_relinked_wonder_and_disable_releases_only_its_holder() {
        use crate::world::Player;

        let mut world = crate::World::new();
        let tree = world.tech_mut().new_tree();
        let epoch = world.tech_mut().new_node(true);
        let data = world.tech_mut().new_data();
        let fields = &mut world.tech_mut().data_mut(data).unwrap().fields;
        fields.id = TechnologyId::new(0);
        fields.kind = EETechKind::kTechKindWonder as i32;
        world.tech_mut().fields_mut(epoch).data = Some(data);
        world.tech_mut().tree_fields_mut(tree).epochs_mut().push(epoch);
        let seat = crate::ids::PlayerId::new(1).unwrap();
        let mut player = Box::new(Player::new());
        player.rts.player_id = crate::ids::PlayerId::new(1).unwrap();
        player.objects.technologies = Some(tree);
        player.lists = Some(Box::default());
        world.set_player(seat, player);
        let class = crate::ids::ClassId::new(7);
        let mut definition = UnitClass::new();
        definition.fields.technology = Some(TechnologyId::new(0));
        definition.fields.unit_type = ClassId::new(77);
        definition.fields.wonder_power = Some(crate::unit_ids::WonderPower::AreaConversion);
        world.unit_classes_mut().insert(class, definition);
        let [(original, _), (replacement, handle)] = [(); 2].map(|_| {
            let mut unit = Box::new(Unit::new(true));
            unit.rts.player = Some(seat);
            unit.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
            unit.unit.unit_class = Some(class);
            unit.unit.hit_points = 10;
            let (id, handle) = world.units_mut().insert(unit, false);
            world.units_mut().get_mut(id).unwrap().unit.complex_unit = Some(id);
            (id, handle)
        });
        let mut part = Box::new(Unit::new(false));
        part.unit.complex_unit = Some(original);
        part.unit.unit_class = Some(class);
        part.rts.player = Some(seat);
        let (part, target) = world.units_mut().insert(part, false);

        // The fixture changes the target link at the action dispatch boundary.
        // The original is already enabled so no airport callback precedes it.
        struct Relink {
            world: std::sync::Mutex<crate::World>,
            part: crate::ids::UnitId,
            replacement: crate::ids::UnitId,
        }
        impl GameWorld for Relink {
            fn write(&self, _: &'static std::panic::Location<'static>, edit: &mut dyn FnMut(&mut crate::World)) {
                let mut world = self.world.try_lock().expect("no borrow through a callback");
                edit(&mut world);
            }
            fn observe_phase(&self, world: &mut crate::World) {
                world.units_mut().get_mut(self.part).unwrap().unit.complex_unit = Some(self.replacement);
            }
        }
        let owner = Relink { world: std::sync::Mutex::new(world), part, replacement };
        (&owner as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
            restore(&owner, target, EffectEnd::Visual(0).retire(None), &Default::default(), sim_world)
        });
        {
            let world = owner.world.lock().unwrap();
            assert_eq!(world.units().holders(original), Some(1));
            assert_eq!(world.units().holders(replacement), Some(2));
            let player = world.player(seat).unwrap();
            assert_eq!(player.lists.as_ref().unwrap().wonders, [handle]);
            assert!(player.fields.area_conversion);
            assert_eq!(player.fields.wonder_state.counts[&ClassId::new(77)], 1);
        }
        (&owner as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| disable(&owner, target.raw_u64(), sim_world));
        let world = owner.world.lock().unwrap();
        assert_eq!(world.units().holders(original), Some(1));
        assert_eq!(world.units().holders(replacement), Some(1));
        let player = world.player(seat).unwrap();
        assert!(player.lists.as_ref().unwrap().wonders.is_empty());
        assert!(!player.fields.area_conversion);
        assert!(player.fields.wonder_state.counts.is_empty());
    }

    #[test]
    fn final_restore_combines_a_quiet_release_but_waits_for_pending_outputs_and_capture() {
        use crate::{
            app::capture::tests::recorded_on,
            tech::calamity_record::OrderObservation,
            world::{
                effects::EffectHandle,
                game_hooks::{Access, LocalHost, WorldStore},
                outputs::Output,
            },
        };
        use std::sync::{
            atomic::{AtomicUsize, Ordering},
            Mutex,
        };
        struct Session {
            store: WorldStore,
            accesses: AtomicUsize,
            events: Mutex<Vec<Vec<Output>>>,
        }
        impl GameWorld for Session {
            fn access(&self, _: &'static std::panic::Location<'static>) -> Access<'_> {
                self.accesses.fetch_add(1, Ordering::SeqCst);
                Access::Connected(self)
            }
        }
        impl LocalHost for Session {
            fn store(&self) -> &WorldStore {
                &self.store
            }
            fn deliver_in(&self, batch: Vec<Output>, sim_world: &mut crate::World) {
                {
                    let world = &mut *sim_world;
                    {
                        assert!(!world.has_outputs());
                        if let Some((_, _, _, links)) = world.active_casts.order(0) {
                            assert_eq!(links.effect_handle.value, 74);
                        }
                    }
                };
                self.events.lock().unwrap().push(batch);
            }
        }
        let mut world = crate::World::new();
        // The part no longer has a complex link. Cleanup must still release
        // the effect, without producing an enable or wonder callback.
        let (_, target) = world.units_mut().insert(Box::new(Unit::new(false)), false);
        let recording = world.shared.recording.clone();
        let owner = Session { store: WorldStore::new(world), accesses: Default::default(), events: Default::default() };
        (&owner as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| restore(&owner, target, EffectEnd::Visual(71).retire(None), &recording, sim_world));
        assert_eq!(owner.accesses.load(Ordering::SeqCst), 1);
        owner.store.update(|world| world.destroy_effect(EffectHandle(72)));
        (&owner as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| restore(&owner, target, EffectEnd::Visual(73).retire(None), &recording, sim_world));
        let cast = owner.store.update(|world| {
            use crate::{tech::calamity_class::ClassSnapshot, world::heads::CalamityHead};
            let class = ClassSnapshot {
                kind: Some(Calamity::kCalamityLogicBomb),
                handle: Some(CalamityClassHandle::fixture(4)),
                ..Default::default()
            };
            let mut head = Box::new(CalamityHead::empty());
            head.links.class = Some(CalamityClassHandle::fixture(4));
            head.links.effect_handle.value = 74;
            let (handle, slot) = world.active_casts.activate_order(head, &class);
            (slot as usize, handle)
        });
        recorded_on("bomb retirement", recording, |capture| {
            (&owner as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
                restore(&owner, target, EffectEnd::Visual(74).retire(Some(cast)), capture, sim_world)
            })
        });
        assert_eq!(owner.store.inspect(|w| w.active_casts.order(0).unwrap().3.effect_handle.value), 0);
        assert_eq!(
            owner.events.into_inner().unwrap(),
            [
                vec![Output::DestroyEffect(EffectHandle(71))],
                vec![Output::DestroyEffect(EffectHandle(72))],
                vec![Output::DestroyEffect(EffectHandle(73))],
                vec![Output::ObserveOrder(OrderObservation::DestroyEffect(74))],
                vec![Output::DestroyEffect(EffectHandle(74))],
            ]
        );
    }

    #[test]
    fn only_disabled_time_warp_and_bomb_targets_are_protected() {
        let owner: &dyn GameWorld = &TestOwner::default();
        let (id, target) = owner.update(|w| w.units_mut().insert(Box::new(Unit::new(true)), false));
        for (disabled, reason, expected) in [
            (false, calamity::MIND_CONTROL, false),
            (true, calamity::MIND_CONTROL, true),
            (true, calamity::LOGIC_BOMB, true),
            (true, calamity::TIME_WARP, false),
        ] {
            owner.update(|w| {
                let u = w.units_mut().get_mut(id).unwrap();
                u.unit.complex_unit = Some(id);
                u.complex.is_disabled = disabled;
                u.complex.disabled_reason = Some(reason);
            });
            assert_eq!(owner.inspect(|world| protected(world, Some(target))), expected);
        }
        owner.update(|w| w.units_mut().get_mut(id).unwrap().unit.complex_unit = None);
        assert!(!owner.inspect(|world| protected(world, Some(target))));
        assert!(!owner.inspect(|w| dead(w, Some(target))));
    }
}
